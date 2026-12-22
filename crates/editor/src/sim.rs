//! Schedules runs on the engine: the live simulation first, then the queued analyses.
use crate::{
    host::{Engine, Host},
    state::App,
};
use cs_core::{
    check::Issue,
    compile::{self, Kind},
    doc::*,
    parts::Events,
    res::Res,
};
use cs_mcu::{
    cosim::{Cosim, Outcome, Step},
    Input, Output,
};
use std::{
    collections::{HashMap, VecDeque},
    rc::Rc,
};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tag {
    Live,
    Ac,
    Dc,
    Param(usize),
    Monte(usize),
    Truth,
    Theory(usize),
}
pub struct Sim {
    pub res: Option<Rc<Res>>,
    pub err: String,
    pub note: String,
    pub log: Vec<String>,
    pub issues: Vec<Issue>,
    pub chips: HashMap<String, Output>,
    /// What each program was given in the last run.
    pub asks: HashMap<String, Input>,
    pub ms: f64,
    pub passes: usize,
    pub now: f64,
    pub playing: bool,
    pub speed: f64,
    pub ev: Events,
    pub end: f64,
    pub base: f64,
    due: Option<f64>,
    pub rx: HashMap<String, Vec<(f64, u8)>>,
    queue: VecDeque<(Tag, Cosim)>,
    cur: Option<(u32, Tag, Cosim)>,
    next: u32,
    pub total: usize,
    stale: bool,
    dead: String,
}
impl Default for Sim {
    fn default() -> Self {
        Sim {
            res: None,
            err: String::new(),
            note: String::new(),
            log: vec![],
            issues: vec![],
            chips: HashMap::new(),
            asks: HashMap::new(),
            ms: 0.0,
            passes: 0,
            now: 0.0,
            playing: true,
            speed: 1.0,
            ev: HashMap::new(),
            end: 0.0,
            base: 0.0,
            due: Some(0.0),
            rx: HashMap::new(),
            queue: VecDeque::new(),
            cur: None,
            next: 0,
            total: 0,
            stale: true,
            dead: String::new(),
        }
    }
}
impl Sim {
    pub fn reset(&mut self) {
        let (p, s, n) = (self.playing, self.speed, self.next);
        let cur = self.cur.take();
        *self = Sim { playing: p, speed: s, next: n, ..Default::default() };
        if let Some((id, tag, c)) = cur {
            self.cur = Some((id, tag, c));
            self.stale = true
        }
    }
    pub fn edited(&mut self, t: f64) {
        self.ev.clear();
        self.rx.clear();
        self.end = 0.0;
        self.due = Some(t + 0.09);
        self.queue.clear()
    }
    /// A live control moved: keep the past, change the future.
    pub fn event(&mut self, key: &str, was: f64, now: f64, t: f64) {
        let x = self.now;
        let v = self.ev.entry(key.into()).or_insert_with(|| vec![(0.0, was)]);
        while v.len() > 1 && v.last().unwrap().0 >= x {
            v.pop();
        }
        if x <= 0.0 && v.len() == 1 {
            v[0].1 = now
        } else {
            v.push((x.max(1e-9), now))
        }
        for (k, w) in self.ev.iter_mut() {
            if k != key {
                while w.len() > 1 && w.last().unwrap().0 > x {
                    w.pop();
                }
            }
        }
        if self.due.is_none() {
            self.due = Some(t + 0.02)
        }
    }
    pub fn busy(&self) -> bool {
        self.cur.is_some() || self.due.is_some()
    }
    pub fn pending(&self) -> usize {
        self.queue.len() + self.cur.as_ref().map_or(0, |c| (c.1 != Tag::Live) as usize)
    }
    pub fn stop_jobs(&mut self) {
        self.queue.clear()
    }
    pub fn add(&mut self, t: Tag, c: Cosim) {
        self.queue.push_back((t, c));
        self.total = self.pending()
    }
    pub fn status(&self) -> &str {
        &self.dead
    }
    fn begin(&mut self, host: &dyn Host, tag: Tag, mut c: Cosim) -> Option<(Tag, Box<Outcome>)> {
        self.next += 1;
        match c.start() {
            Step::Run(d) => {
                host.run(self.next, &d);
                self.cur = Some((self.next, tag, c));
                None
            }
            Step::Done(o) => Some((tag, o)),
        }
    }
}
impl App {
    pub fn drive(&mut self, dt: f64) {
        let host = self.host.clone();
        let engine = host.engine();
        self.sim.dead = match &engine {
            Engine::Failed(e) => e.clone(),
            _ => String::new(),
        };
        let mut done: Vec<(Tag, Box<Outcome>)> = vec![];
        while let Some((id, raw)) = host.poll() {
            if self.sim.cur.as_ref().map_or(true, |c| c.0 != id) {
                continue;
            }
            let (id, tag, mut c) = self.sim.cur.take().unwrap();
            if self.sim.stale && tag == Tag::Live && self.sim.due.is_some() {
                continue;
            }
            match c.feed(raw) {
                Step::Run(d) => {
                    host.run(id, &d);
                    self.sim.cur = Some((id, tag, c))
                }
                Step::Done(o) => done.push((tag, o)),
            }
        }
        if engine == Engine::Ready && self.sim.cur.is_none() {
            if self.sim.due.map_or(false, |d| self.time >= d) {
                self.sim.due = None;
                self.sim.stale = false;
                if self.sim.base == 0.0 || self.sim.end == 0.0 {
                    self.sim.base = compile::window(&self.doc);
                    self.sim.end = self.sim.base
                }
                let c = Cosim::new(
                    self.doc.clone(),
                    Kind::Tran,
                    Some(self.sim.end),
                    self.sim.ev.clone(),
                    self.sim.rx.clone(),
                );
                if let Some(x) = self.sim.begin(&*host, Tag::Live, c) {
                    done.push(x)
                }
            } else if self.sim.due.is_none() {
                if let Some((t, c)) = self.sim.queue.pop_front() {
                    if let Some(x) = self.sim.begin(&*host, t, c) {
                        done.push(x)
                    }
                }
            }
        }
        for (t, o) in done {
            self.rev += 1;
            if t == Tag::Live {
                self.deliver(*o)
            } else {
                self.instrument_result(t, *o)
            }
        }
        self.play(dt)
    }
    fn deliver(&mut self, o: Outcome) {
        let s = &mut self.sim;
        s.issues = o.issues;
        s.chips = o.chips;
        s.asks = o.asks;
        s.ms = o.ms;
        s.passes = o.passes;
        s.log = o.log;
        s.note = o.note;
        s.err = o.err;
        if let Some(r) = o.res {
            s.now = s.now.min(r.end);
            s.res = Some(Rc::new(r))
        } else {
            s.res = None
        }
        self.redebug()
    }
    fn play(&mut self, dt: f64) {
        let s = &mut self.sim;
        let Some(r) = &s.res else { return };
        if !s.playing || r.end <= 0.0 {
            return;
        }
        let rate = if r.end >= 1.0 { 1.0 } else { s.base.min(r.end) / 6.0 } * s.speed;
        s.now += dt.min(0.1) * rate;
        if s.now < r.end {
            return;
        }
        // reached the end: programs and touched circuits go on, periodic ones start over
        let goes_on = !s.ev.is_empty() || !s.chips.is_empty();
        if s.busy() {
            s.now = r.end;
            return;
        }
        if goes_on && s.end < s.base * 10.0 && s.ms < 1400.0 {
            s.now = r.end;
            s.end = (s.end * 2.0).min(s.base * 10.0);
            s.due = Some(self.time)
        } else {
            s.now = 0.0;
            if goes_on && (!s.ev.is_empty() || !s.rx.is_empty()) {
                s.ev.clear();
                s.rx.clear();
                s.end = s.base;
                s.due = Some(self.time)
            }
        }
    }
    pub fn restart(&mut self) {
        self.sim.now = 0.0;
        self.sim.edited(self.time)
    }
    /// Text typed into the serial monitor reaches the program at the playhead.
    pub fn send_serial(&mut self, id: &str, s: &str) {
        let x = self.sim.now;
        let v = self.sim.rx.entry(id.into()).or_default();
        v.retain(|q| q.0 <= x);
        for (i, b) in s.bytes().enumerate() {
            v.push((x + i as f64 * 1e-3, b))
        }
        self.sim.due = Some(self.time)
    }
    pub fn part_at<'a>(&'a self, p: &'a Part) -> Option<cs_core::res::At<'a>> {
        cs_core::res::At::new(self.sim.res.as_deref()?, p, self.sim.now)
    }
}
