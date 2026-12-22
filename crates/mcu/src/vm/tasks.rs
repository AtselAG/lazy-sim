//! FreeRTOS tasks. The interpreter normally recurses, and a task has to stop in the middle of its loop, so a
//! task's statements run from an explicit stack (`Fr`) that can be put away. A delay written as a statement, at
//! any call depth, lets other tasks in; one buried inside an expression just holds its core.
use super::*;
/// Bytes of memory for the variables of each task, and for the main one.
const ROOM: usize = 64_000;
const MAIN: usize = 400_000;
const SLICE: f64 = 1e-3;
enum Fr<'a> {
    Body(&'a [(u32, St)], usize),
    While(&'a N, &'a St),
    Do(&'a St, &'a N, bool),
    For(Option<&'a N>, Option<&'a N>, &'a St, bool),
    Switch,
    Call(Back),
    Again(usize),
}
struct Task<'a> {
    fr: Vec<Fr<'a>>,
    fun: usize,
    fb: usize,
    top: usize,
    lim: usize,
    depth: usize,
    line: u32,
    wake: f64,
    prio: i64,
    core: i64,
    ran: u64,
    held: bool,
}
/// `lim`: end of the memory the running task may use. `yielding`: let the scheduler choose again. `gone`: the running task deleted itself.
pub(super) struct Sched<'a> {
    all: Vec<Task<'a>>,
    cur: usize,
    pub lim: usize,
    turn: u64,
    yielding: bool,
    gone: bool,
}
impl Default for Sched<'_> {
    fn default() -> Self {
        Sched { all: vec![], cur: 0, lim: usize::MAX, turn: 0, yielding: false, gone: false }
    }
}
impl Sched<'_> {
    /// Each core runs its most important ready task; the two cores take turns.
    fn pick(&self, now: f64) -> Option<usize> {
        let ok = |t: &Task| !t.held && !t.fr.is_empty() && t.wake <= now + 1e-12;
        (0..self.all.len())
            .filter(|k| {
                let t = &self.all[*k];
                ok(t) && !self.all.iter().any(|o| ok(o) && o.core == t.core && o.prio > t.prio)
            })
            .min_by_key(|k| self.all[*k].ran)
    }
    fn next(&self) -> f64 {
        self.all.iter().filter(|t| !t.held && !t.fr.is_empty()).map(|t| t.wake).fold(f64::INFINITY, f64::min)
    }
}
impl<'a> Vm<'a> {
    pub(super) fn run_tasks(&mut self, first: usize, again: Option<usize>) -> R<()> {
        let top = self.top;
        let (b, back) = self.enter(first, vec![])?;
        let mut fr = vec![];
        if let Some(l) = again {
            fr.push(Fr::Again(l))
        }
        fr.push(Fr::Call(back));
        if let St::Block(v) = b {
            fr.push(Fr::Body(v, 0))
        }
        let (fb, end) = (self.fb, self.top);
        self.sched.all.push(Task {
            fr,
            fun: self.fun,
            fb,
            top: end,
            lim: top + MAIN,
            depth: 1,
            line: 0,
            wake: 0.0,
            prio: 1,
            core: 1,
            ran: 0,
            held: false,
        });
        loop {
            let Some(k) = self.sched.pick(self.now) else {
                let w = self.sched.next().min(self.end);
                let d = (w - self.now).max(self.cost);
                self.steps += 1;
                self.advance(d)?;
                continue;
            };
            let mut fr = std::mem::take(&mut self.sched.all[k].fr);
            {
                let s = &mut self.sched;
                s.cur = k;
                s.turn += 1;
                s.yielding = false;
                s.gone = false;
                let t = &mut s.all[k];
                t.ran = s.turn;
                s.lim = t.lim;
                self.fun = t.fun;
                self.fb = t.fb;
                self.top = t.top;
                self.depth = t.depth;
                self.line = t.line
            }
            let mut stop = (self.now + SLICE).min(self.sched.next()).max(self.now);
            let mut wake = 0.0;
            loop {
                match self.step(&mut fr)? {
                    Some(w) => {
                        wake = w;
                        break;
                    }
                    None if self.sched.gone => {
                        fr.clear();
                        break;
                    }
                    None if fr.is_empty() || self.sched.yielding => break,
                    None => {}
                }
                if self.now >= stop {
                    if self
                        .sched
                        .all
                        .iter()
                        .enumerate()
                        .any(|(i, t)| i != k && !t.held && !t.fr.is_empty() && t.wake <= self.now)
                    {
                        break;
                    }
                    stop = (self.now + SLICE).min(self.sched.next()).max(self.now)
                }
            }
            let (fb, top, depth, line) = (self.fb, self.top, self.depth, self.line);
            let t = &mut self.sched.all[k];
            t.fr = fr;
            t.fun = self.fun;
            t.fb = fb;
            t.top = top;
            t.depth = depth;
            t.line = line;
            t.wake = wake;
        }
    }
    /// One statement, or one round of a loop. Some(t) = the task sleeps until t.
    fn step(&mut self, fr: &mut Vec<Fr<'a>>) -> R<Option<f64>> {
        let cost = self.cost;
        let Some(f) = fr.last_mut() else { return Ok(None) };
        match f {
            Fr::Body(v, i) => {
                let v: &'a [(u32, St)] = *v;
                if let Some((l, s)) = v.get(*i) {
                    *i += 1;
                    if *l > 0 {
                        self.line = *l;
                        if !matches!(s, St::Block(_) | St::Label(_) | St::Nop | St::Do(..)) {
                            self.mark(*l, false)
                        }
                    }
                    return self.begin(fr, s);
                }
                fr.pop();
            }
            Fr::While(c, b) => {
                let (c, b) = (*c, *b);
                self.tick(cost)?;
                if truth(&self.eval(c)?) {
                    return self.begin(fr, b);
                }
                fr.pop();
            }
            Fr::Do(b, c, ran) => {
                let (b, c) = (*b, *c);
                if !std::mem::replace(ran, true) {
                    return self.begin(fr, b);
                }
                self.tick(cost)?;
                if truth(&self.eval(c)?) {
                    return self.begin(fr, b);
                }
                fr.pop();
            }
            Fr::For(c, s, b, ran) => {
                let (c, s, b) = (*c, *s, *b);
                if std::mem::replace(ran, true) {
                    if let Some(s) = s {
                        self.eval(s)?;
                    }
                }
                self.tick(cost)?;
                if let Some(c) = c {
                    if !truth(&self.eval(c)?) {
                        fr.pop();
                        return Ok(None);
                    }
                }
                return self.begin(fr, b);
            }
            Fr::Switch => {
                fr.pop();
            }
            Fr::Call(b) => {
                let b = *b;
                fr.pop();
                self.leave(b)
            }
            Fr::Again(f) => {
                let f = *f;
                self.tick(1e-6)?;
                self.into(fr, f, vec![])?
            }
        }
        Ok(None)
    }
    fn into(&mut self, fr: &mut Vec<Fr<'a>>, f: usize, a: Vec<Val>) -> R<()> {
        let (b, back) = self.enter(f, a)?;
        fr.push(Fr::Call(back));
        if let St::Block(v) = b {
            fr.push(Fr::Body(v, 0))
        }
        Ok(())
    }
    fn begin(&mut self, fr: &mut Vec<Fr<'a>>, s: &'a St) -> R<Option<f64>> {
        let cost = self.cost;
        match s {
            St::Block(v) => fr.push(Fr::Body(v, 0)),
            St::If(c, a, z) => {
                self.tick(cost)?;
                if truth(&self.eval(c)?) {
                    return self.begin(fr, a);
                }
                if let Some(z) = z {
                    return self.begin(fr, z);
                }
            }
            St::While(c, b) => fr.push(Fr::While(c, b)),
            St::Do(b, c) => fr.push(Fr::Do(b, c, false)),
            St::For(a, c, s, b) => {
                self.exec(a)?;
                fr.push(Fr::For(c.as_ref(), s.as_ref(), b, false))
            }
            St::Switch(e, cs, v) => {
                self.tick(cost)?;
                let x = int(&self.eval(e)?);
                if let Some(c) = case(cs, x) {
                    fr.push(Fr::Switch);
                    fr.push(Fr::Body(v, c))
                }
            }
            St::Goto(k) => {
                self.tick(cost)?;
                while let Some(f) = fr.last_mut() {
                    if let Fr::Body(v, i) = f {
                        if let Some(at) = mark(v, *k) {
                            *i = at;
                            break;
                        }
                    }
                    fr.pop();
                }
            }
            St::Break => {
                while let Some(f) = fr.pop() {
                    if matches!(f, Fr::While(..) | Fr::Do(..) | Fr::For(..) | Fr::Switch) {
                        break;
                    }
                }
            }
            St::Cont => {
                while !matches!(fr.last(), None | Some(Fr::While(..) | Fr::Do(..) | Fr::For(..))) {
                    fr.pop();
                }
            }
            St::Ret(e) => {
                if let Some(e) = e {
                    self.eval(e)?;
                }
                while let Some(f) = fr.pop() {
                    if let Fr::Call(b) = f {
                        self.leave(b);
                        break;
                    }
                }
            }
            St::Ex(N::Call(f, a)) => {
                let v = self.evs(a)?;
                self.tick(cost)?;
                self.into(fr, *f, v)?
            }
            St::Ex(N::Api(B::delay, a)) => {
                let ms = num(&self.eval(&a[0])?);
                self.tick(cost)?;
                return Ok(Some(self.now + ms.max(0.0) * 1e-3));
            }
            s => {
                self.exec(s)?;
            }
        }
        Ok(None)
    }
    pub(super) fn task_api(&mut self, b: B, a: &[Val]) -> R<Val> {
        self.tick(4e-6)?;
        let n = |i: usize| a.get(i).map_or(0, int);
        let cur = self.sched.cur;
        let who = |vm: &Self| -> R<usize> {
            match n(0) {
                0 => Ok(cur),
                h if h as usize <= vm.sched.all.len() => Ok(h as usize - 1),
                _ => vm.err(t("Esa tarea no existe", "That task does not exist")),
            }
        };
        match b {
            B::xTaskGetCurrentTaskHandle => return Ok(Val::I(cur as i64 + 1)),
            B::xPortGetCoreID => return Ok(Val::I(self.sched.all[cur].core)),
            B::vTaskDelete => {
                let k = who(self)?;
                if k == cur {
                    self.sched.gone = true
                } else {
                    self.sched.all[k].fr.clear()
                }
            }
            B::vTaskSuspend => {
                let k = who(self)?;
                self.sched.all[k].held = true;
                self.sched.yielding = true
            }
            B::vTaskResume => {
                let k = who(self)?;
                self.sched.all[k].held = false;
                self.sched.yielding = true
            }
            _ => {
                let id = self.sched.all.len();
                let p = self.p;
                let Some(f) = (n(0) as usize).checked_sub(1).and_then(|f| p.funcs.get(f)) else {
                    return self.err(t(
                        "xTaskCreate necesita el nombre de una función",
                        "xTaskCreate needs the name of a function",
                    ));
                };
                let Some(St::Block(v)) = &f.body else {
                    return self.err(format!(
                        "{}() {}",
                        f.name,
                        t("está declarada pero no tiene cuerpo", "is declared but has no body")
                    ));
                };
                if id > 16 {
                    return self.err(t(
                        "Demasiadas tareas: el simulador acepta 16",
                        "Too many tasks: the simulator takes 16",
                    ));
                }
                let fb = self.sched.all[0].lim + (id - 1) * ROOM;
                let top = fb + f.size;
                if f.size > ROOM {
                    return self.err(t(
                        "Las variables de la tarea no caben en su pila",
                        "The task's variables do not fit in its stack",
                    ));
                }
                if self.mem.len() < fb + ROOM {
                    self.mem.resize(fb + ROOM, 0)
                }
                if let Some((o, _, Some(k))) = f.cells.first() {
                    self.set(fb + o, *k, a[3].clone())?
                }
                let fun = n(0) as usize - 1;
                let core = if b == B::xTaskCreatePinnedToCore { n(6) & 1 } else { 0 };
                self.sched.all.push(Task {
                    fr: vec![Fr::Call((fb, fb, f.line, fun, 0)), Fr::Body(v, 0)],
                    fun,
                    fb,
                    top,
                    lim: fb + ROOM,
                    depth: 1,
                    line: f.line,
                    wake: 0.0,
                    prio: n(4),
                    core,
                    ran: 0,
                    held: false,
                });
                let h = n(5) as usize;
                if h != 0 {
                    self.set(h, Ck::I(4, true), Val::I(id as i64 + 1))?
                }
                self.sched.yielding = true;
                return Ok(Val::I(1));
            }
        }
        Ok(Val::I(0))
    }
}
