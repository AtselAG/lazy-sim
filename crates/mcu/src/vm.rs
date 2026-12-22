//! Executes a program in virtual time against the pin voltages of the previous circuit solution.
use crate::{api::B, comp::*, objs};
use cs_core::{
    parts::{micros::Chip, Dev, Drive, Frame, Op as Dr, Timeline},
    res::V,
    util::{interp, locate, t},
};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    rc::Rc,
};
mod i2c;
mod regs;
mod tasks;
mod timers;
mod trace;
pub use regs::{bit_field, core_macro, field, mmio, modeled, reg_consts, register};
pub use timers::vector;
pub use trace::{Stop1, Trace};
use {tasks::*, timers::*};
#[derive(Clone, Default)]
pub struct Input {
    pub code: String,
    pub end: f64,
    pub boot: f64,
    pub off: Option<f64>,
    pub power: String,
    pub t: Option<V>,
    pub pv: HashMap<u16, V>,
    pub vdd: Option<V>,
    pub grounded: Vec<u16>,
    pub devs: Vec<Dev>,
    pub rx: Vec<(f64, u8)>,
    pub i2c: Vec<i64>,
    /// Record the run line by line from this moment on, up to so many lines.
    pub trace: Option<(f64, usize)>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Log {
    pub kind: &'static str,
    pub addr: i64,
    pub a: u16,
    pub b: u16,
    pub frames: Vec<(f64, Frame)>,
}
#[derive(Clone, Default, Debug)]
pub struct Output {
    pub pins: HashMap<u16, Timeline>,
    pub serial: Vec<(f64, String)>,
    pub error: Option<(String, u32)>,
    pub power: String,
    pub reads: usize,
    pub logs: Vec<Log>,
    pub notes: Vec<(u32, String)>,
    pub steps: u64,
    pub trace: Trace,
}
pub enum Stop {
    End,
    Err(String, u32),
}
type R<T> = Result<T, Stop>;
/// Frame, top of the stack, line and function to go back to.
type Back = (usize, usize, u32, usize, u64);
enum Flow {
    Go,
    Break,
    Cont,
    Ret(Val),
    Goto(usize),
}
enum Lv {
    M(usize),
    /// Bits of a field: byte, shift, width, signed.
    B(usize, u8, u8, bool),
    /// A byte of the EEPROM.
    E(i64),
    R(Reg),
}
enum Obj {
    Serial,
    Servo { p: i32, us: f64 },
    Lcd { rs: u16, en: u16, rw: i32, d: [u16; 4], dc: u8 },
    LcdI2c { log: usize, g: Vec<Vec<char>>, x: i64, y: i64, bl: bool, w: usize, sh: i64 },
    Oled { log: usize, w: i32, h: i32, ops: Vec<Dr>, x: i32, y: i32, s: i32, c: bool, inv: bool },
    Neo { log: usize, p: u16, a: Vec<u32>, b: u32 },
    Dht { p: u16 },
    Stepper { p: Vec<u16>, n: f64, w: f64, k: i64 },
    Keypad { m: usize, r: Vec<u16>, c: Vec<u16>, last: i64, t: f64, init: bool },
    Eeprom,
    Wire { to: i64, buf: Vec<u8>, got: std::collections::VecDeque<u8> },
    Spi,
    Accel { mode: i64, p: Vec<u16>, pos: i64, tgt: i64, v: f64, vmax: f64, a: f64, next: f64 },
}
/// A pin that changes too fast to draw every edge: it is turned into a PWM with the same average.
#[derive(Clone, Copy, Default)]
struct Fast {
    /// edges in a row without a pause, and when they began
    n: u32,
    from: f64,
    last: f64,
    /// time in high since `mark`, and edges since then
    mark: f64,
    hi: f64,
    k: u32,
    on: bool,
    /// drawn frequency for each real one
    slow: f64,
    seen: (f64, f64),
}
/// A pause longer than this ends a burst.
/// Room for every pin number a chip may use.
pub const PINS: usize = 96;
const REST: f64 = 1e-3;
/// Edges of one pin that ngspice still solves quickly.
const EDGES: f64 = 2000.0;
pub struct Vm<'a> {
    p: &'a Prog,
    chip: &'a Chip,
    q: &'a Input,
    mem: Vec<u8>,
    /// Text of each String variable, by its address.
    strs: BTreeMap<usize, Rc<str>>,
    ring: usize,
    heap: Vec<(usize, usize)>,
    fb: usize,
    /// The function that is running.
    fun: usize,
    /// Which call is running: a number that never repeats.
    calls: u64,
    serial: u64,
    trace: Trace,
    slaves: HashMap<i64, i2c::Slave>,
    top: usize,
    depth: usize,
    /// Statements inside statements that are running, in all the calls.
    nest: usize,
    now: f64,
    end: f64,
    line: u32,
    steps: u64,
    cost: f64,
    mode: [u8; PINS],
    lvl: [bool; PINS],
    ok: [bool; PINS],
    out: Output,
    objs: Vec<Obj>,
    cur: String,
    rx: usize,
    irq: Vec<Irq>,
    busy: bool,
    masked: bool,
    regs: Vec<u32>,
    hw: Hw,
    wake: f64,
    own: [u8; PINS],
    /// Clock of the chip, in MHz.
    mhz: f64,
    od: [bool; PINS],
    sched: Sched<'a>,
    seed: u64,
    echo: Vec<(u16, u16, f64, f64, bool)>,
    adc_bits: u32,
    pwm_max: f64,
    ch: HashMap<i64, (u16, f64, u32)>,
    ee: HashMap<i64, u8>,
    sda: u16,
    scl: u16,
    wait: f64,
    fast: [Fast; PINS],
    /// A library is moving the pins.
    lib: bool,
    /// Pins the program gave a mode to, and the line of the first digitalWrite to one it did not.
    modes: u64,
    /// Pins already reported as too fast.
    told: u64,
    bare: Vec<(u16, u32)>,
    talk: (bool, u32),
}

pub fn run(chip: &Chip, q: &Input) -> Output {
    let mut o = Output { power: q.power.clone(), ..Default::default() };
    let p = match Comp::build(chip, &q.code) {
        Ok(p) => p,
        Err(e) => {
            o.error = Some((e.msg, e.line));
            return o;
        }
    };
    o.notes = p.notes.clone();
    if !q.power.is_empty() {
        return o;
    }
    let mhz = clock(chip, &q.code);
    let mut ok = [false; PINS];
    for i in &chip.io {
        ok[i.0 as usize] = true
    }
    let end = q.off.unwrap_or(q.end).min(q.end);
    let mut vm = Vm {
        mem: p.data.clone(),
        strs: BTreeMap::new(),
        ring: 0,
        heap: vec![],
        p: &p,
        chip,
        q,
        fb: 0,
        fun: 0,
        calls: 0,
        serial: 0,
        trace: Trace::default(),
        slaves: HashMap::new(),
        top: 0,
        depth: 0,
        nest: 0,
        now: q.boot,
        end,
        line: 0,
        steps: 0,
        mhz,
        cost: (4.0 / mhz).max(0.25) * 1e-6,
        mode: [0; PINS],
        lvl: [false; PINS],
        ok,
        out: o,
        objs: vec![],
        cur: String::new(),
        rx: 0,
        irq: vec![],
        busy: false,
        masked: false,
        regs: vec![],
        hw: Hw::default(),
        wake: end,
        own: [0; PINS],
        od: [false; PINS],
        sched: Sched::default(),
        seed: 12345,
        echo: q
            .devs
            .iter()
            .filter_map(|d| {
                if let Dev::Sonar { trig, echo, d } = d {
                    Some((*trig, *echo, *d, -1.0, false))
                } else {
                    None
                }
            })
            .collect(),
        adc_bits: chip.adc_bits,
        pwm_max: 255.0,
        ch: HashMap::new(),
        ee: HashMap::new(),
        sda: chip.i2c.0,
        scl: chip.i2c.1,
        wait: 1.0,
        fast: [Fast::default(); PINS],
        lib: false,
        modes: 0,
        told: 0,
        bare: vec![],
        talk: (false, 0),
    };
    vm.sched.lim = if p.ptr == 2 { 65_000 } else { p.data.len() + 4_000_000 };
    vm.top = vm.mem.len();
    let r = vm.main(&p);
    if !vm.cur.is_empty() {
        vm.newline()
    }
    if let Err(Stop::Err(m, l)) = r {
        vm.out.error = Some((m, l))
    }
    vm.settle();
    vm.remarks();
    if end < q.end {
        let ps: Vec<u16> = vm.out.pins.keys().copied().collect();
        for g in ps {
            vm.out.pins.get_mut(&g).unwrap().push((end, Drive::In))
        }
    }
    vm.out.steps = vm.steps;
    vm.trace.done();
    vm.out.trace = std::mem::take(&mut vm.trace);
    vm.out
}
fn num(v: &Val) -> f64 {
    match v {
        Val::I(i) => *i as f64,
        Val::F(f) => *f,
        Val::P(p) => *p as f64,
        Val::S(s) => s.trim().parse().unwrap_or(0.0),
    }
}
/// Most calls inside calls. Each one also takes stack from the interpreter itself.
const DEEP: usize = 400;
/// Where a `case` starts, or `default`.
fn case(cs: &[(Option<(i64, i64)>, usize)], x: i64) -> Option<usize> {
    let hit = |c: &&(Option<(i64, i64)>, usize)| c.0.map_or(false, |(a, b)| (a..=b).contains(&x));
    cs.iter().find(hit).or(cs.iter().find(|c| c.0.is_none())).map(|c| c.1)
}
/// Place of a label in a list of statements.
fn mark(v: &[(u32, St)], k: usize) -> Option<usize> {
    v.iter().position(|x| matches!(x.1, St::Label(i) if i == k))
}
/// A decimal number the way Serial.print writes it, digit by digit.
fn printed(x: f64, digits: i64, small: bool) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return "inf".into();
    }
    if x.abs() > 4294967040.0 {
        return "ovf".into();
    }
    // a small chip works with 32 bits
    let r = |v: f64| if small { v as f32 as f64 } else { v };
    let n = digits.clamp(0, 40);
    let mut half = 0.5;
    for _ in 0..n {
        half = r(half / 10.0)
    }
    let v = r(x.abs() + half);
    let mut s = format!("{}{}", if x < 0.0 { "-" } else { "" }, v as u32);
    if n > 0 {
        s.push('.')
    }
    let mut v = r(v - (v as u32) as f64);
    for _ in 0..n {
        v = r(v * 10.0);
        let d = v as u32;
        s.push((b'0' + d.min(9) as u8) as char);
        v = r(v - d as f64)
    }
    s
}
/// Heat index of the DHT library (Rothfusz), in the unit of the temperature it gets.
fn heat(t: f64, h: f64, fahrenheit: bool) -> f64 {
    let t = if fahrenheit { t } else { t * 1.8 + 32.0 };
    let mut i = 0.5 * (t + 61.0 + (t - 68.0) * 1.2 + h * 0.094);
    if i > 79.0 {
        i = -42.379 + 2.04901523 * t + 10.14333127 * h
            - 0.22475541 * t * h
            - 0.00683783 * t * t
            - 0.05481717 * h * h
            + 0.00122874 * t * t * h
            + 0.00085282 * t * h * h
            - 0.00000199 * t * t * h * h;
        if h < 13.0 && (80.0..=112.0).contains(&t) {
            i -= (13.0 - h) * 0.25 * ((17.0 - (t - 95.0).abs()) * 0.05882).max(0.0).sqrt()
        } else if h > 85.0 && (80.0..=87.0).contains(&t) {
            i += (h - 85.0) * 0.1 * ((87.0 - t) * 0.2)
        }
    }
    if fahrenheit {
        i
    } else {
        (i - 32.0) / 1.8
    }
}
/// A body with nothing to do.
fn empty(s: &St) -> bool {
    match s {
        St::Nop | St::Label(_) => true,
        St::Block(v) => v.iter().all(|x| empty(&x.1)),
        _ => false,
    }
}
fn int(v: &Val) -> i64 {
    match v {
        Val::I(i) => *i,
        Val::F(f) => *f as i64,
        Val::P(p) => *p as i64,
        Val::S(s) => s.trim().parse().unwrap_or(0),
    }
}
impl<'a> Vm<'a> {
    fn err<T>(&self, m: impl Into<String>) -> R<T> {
        Err(Stop::Err(m.into(), self.line))
    }
    fn main(&mut self, p: &'a Prog) -> R<()> {
        let f = |n: &str| p.funcs.iter().position(|f| f.name == n && f.body.is_some());
        let (setup, again) = (f("setup"), f("loop"));
        let arduino = setup.is_some() || again.is_some();
        self.hw_start(arduino);
        let top = self.top;
        self.fb = top;
        self.top += p.room.next_multiple_of(8);
        self.mem.resize(self.top, 0);
        for (l, s) in &p.init {
            self.line = *l;
            self.exec(s)?;
        }
        self.top = top;
        let Some(first) = setup.or(again).or(f("main")).or(f("app_main")) else {
            return Err(Stop::Err(
                t(
                    "El programa necesita setup() y loop(), o una función main()",
                    "The program needs setup() and loop(), or a main() function",
                )
                .into(),
                0,
            ));
        };
        if p.tasks {
            return self.run_tasks(first, if arduino { again } else { None });
        }
        if arduino {
            if setup.is_some() {
                self.call(first, vec![])?;
            }
            if let Some(l) = again {
                if p.funcs[l].body.as_ref().map_or(false, empty) {
                    return self.idle();
                }
                loop {
                    self.call(l, vec![])?;
                    self.tick(1e-6)?
                }
            }
        } else {
            self.call(first, vec![])?;
            if self.chip.core == "avr" {
                self.mask(true)?
            }
        }
        // main() is over, but timers go on
        if !self.cur.is_empty() {
            self.newline()
        }
        self.idle()
    }
    // ---- time ----
    fn tick(&mut self, s: f64) -> R<()> {
        self.steps += 1;
        if self.steps % 1_500_000 == 0 {
            self.cost *= 2.0
        }
        let to = self.now + s;
        if to < self.wake {
            self.now = to;
            Ok(())
        } else {
            self.service(to)
        }
    }
    /// Let time pass; interrupts run at the moment of their cause.
    fn advance(&mut self, s: f64) -> R<()> {
        let to = self.now + s.max(0.0);
        if to < self.wake {
            self.now = to;
            Ok(())
        } else {
            self.service(to)
        }
    }
    fn supply(&self, x: f64) -> f64 {
        match (&self.q.vdd, &self.q.t) {
            (Some(v), Some(t)) => interp(t, v, x).max(0.1),
            _ => self.chip.vnom,
        }
    }
    fn volts(&self, g: u16, x: f64) -> f64 {
        if self.q.grounded.contains(&g) {
            return 0.0;
        }
        match (self.q.pv.get(&g), &self.q.t) {
            (Some(a), Some(t)) => interp(t, a, x),
            _ => {
                if self.mode[g as usize] == 2 {
                    self.chip.vnom
                } else {
                    0.0
                }
            }
        }
    }
    /// First moment in [from, to] when the pin is at the wanted level.
    fn cross(&self, g: u16, from: f64, hi: bool, to: f64) -> Option<f64> {
        let thr = 0.5 * self.supply(from);
        if (self.volts(g, from) > thr) == hi {
            return Some(from);
        }
        let (a, t) = (self.q.pv.get(&g)?, self.q.t.as_ref()?);
        for i in locate(t, from) + 1..t.len() {
            if t[i] < from {
                continue;
            }
            if t[i - 1] > to {
                return None;
            }
            if (a[i] > thr) == hi {
                let d = a[i] - a[i - 1];
                let x =
                    if d.abs() > 1e-12 { t[i - 1] + (thr - a[i - 1]) / d * (t[i] - t[i - 1]) } else { t[i] };
                let x = x.max(from).min(t[i]);
                return if x > to { None } else { Some(x) };
            }
        }
        None
    }
    fn edge(&self, g: u16, m: i64, from: f64, to: f64) -> Option<f64> {
        let hi = self.volts(g, from) > 0.5 * self.supply(from);
        let e = self.cross(g, from, !hi, to)?;
        if m == 1 || (m == 3) == !hi {
            return Some(e);
        }
        let e2 = self.cross(g, e + 1e-7, hi, to)?;
        Some(e2)
    }
    // ---- pins ----
    /// Pins of an AVR with an external interrupt, in the order attachInterrupt numbers them.
    fn ext(&self) -> &'static [i64] {
        if self.chip.id == "atmega2560" {
            &[2, 3, 21, 20, 19, 18]
        } else if regs::m32(self.chip) {
            &[10, 11, 2]
        } else {
            &[2, 3]
        }
    }
    fn int_pin(&self, p: i64) -> i64 {
        if self.chip.core == "avr" {
            self.ext().get(p as usize).copied().unwrap_or(p)
        } else {
            p
        }
    }
    fn pin(&self, v: &Val) -> R<u16> {
        let p = int(v);
        if (0..PINS as i64).contains(&p) && self.ok[p as usize] {
            Ok(p as u16)
        } else {
            self.err(format!("{} {p}", t("Este chip no tiene el pin", "This chip has no pin")))
        }
    }
    fn put(&mut self, g: u16, d: Drive) -> R<()> {
        self.fast[g as usize].on = false;
        self.fast[g as usize].n = 0;
        self.push(g, d)
    }
    fn push(&mut self, g: u16, d: Drive) -> R<()> {
        let now = self.now;
        let l = self.out.pins.entry(g).or_default();
        if l.last().map_or(false, |x| x.1 == d) {
            return Ok(());
        }
        if l.len() > 30000 {
            let n = self.chip.name_of(g);
            return self.err(format!(
                "{n} {}",
                t(
                    "cambia demasiadas veces para esta ventana de tiempo. Pon un delay() en el ciclo o acorta la ventana.",
                    "changes too many times for this time window. Put a delay() in the loop or shorten the window."
                )
            ));
        }
        if let Some(x) = l.last_mut() {
            if x.0 >= now {
                x.1 = d;
                return Ok(());
            }
        }
        l.push((now, d));
        Ok(())
    }
    fn drive(&mut self, g: u16, v: bool) -> R<()> {
        let was = std::mem::replace(&mut self.lvl[g as usize], v);
        let d = if !v {
            Drive::Low
        } else if self.od[g as usize] {
            Drive::In
        } else {
            Drive::High
        };
        if self.lib || self.od[g as usize] {
            self.put(g, d)?
        } else if was == v || !self.blur(g, was)? {
            if self.fast[g as usize].on {
                if was != v {
                    self.push(g, d)?
                }
            } else {
                self.push(g, d)?
            }
        }
        let now = self.now;
        for e in &mut self.echo {
            if e.0 == g {
                if v {
                    e.4 = true
                } else if e.4 {
                    e.4 = false;
                    e.3 = now
                }
            }
        }
        Ok(())
    }
    /// Count an edge of a pin. True = it is too fast to draw, and its average already says it.
    fn blur(&mut self, g: u16, was: bool) -> R<bool> {
        let (now, end) = (self.now, self.end);
        let i = g as usize;
        let mut f = self.fast[i];
        let gap = now - f.last;
        if f.n == 0 || gap > REST {
            if f.on {
                let at = f.last;
                self.hold(g, at, was)?
            }
            self.fast[i] = Fast { n: 1, from: now, last: now, mark: now, ..Default::default() };
            return Ok(false);
        }
        f.n += 1;
        f.k += 1;
        f.last = now;
        if was {
            f.hi += gap
        }
        if f.k >= 64 {
            let span = now - f.mark;
            let (duty, fr) = (f.hi / span, f.k as f64 / 2.0 / span);
            let done = self.out.pins.get(&g).map_or(0, |v| v.len()) as f64;
            if !f.on && f.n >= 200 && done + 2.0 * fr * (end - now) > EDGES {
                f.on = true;
                f.slow = (EDGES / 4.0 / (fr * (end - f.from))).min(1.0);
                f.seen = (-1.0, 0.0);
                if self.told >> g & 1 == 0 {
                    self.told |= 1 << g;
                    let n = self.chip.name_of(g);
                    self.note(format!(
                    "{n} {} {:.0} µs. {}",
                    t("cambia cada", "changes every"),
                    1e6 / (2.0 * fr),
                    t(
                        "¿Falta un delay() en el ciclo? Se dibuja más lento, con el mismo tiempo en alto",
                        "Is a delay() missing in the loop? It is drawn slower, with the same share of time high"
                    )
                ))
                }
            }
            if f.on && ((duty - f.seen.0).abs() > 0.03 || (fr / f.seen.1 - 1.0).abs() > 0.2) {
                f.seen = (duty, fr);
                self.push(g, Drive::Pwm(duty.clamp(0.001, 0.999), fr * f.slow))?
            }
            f.mark = now;
            f.hi = 0.0;
            f.k = 0
        }
        self.fast[i] = f;
        Ok(f.on)
    }
    /// The burst of a pin ended at `at` and it stayed at a level.
    fn hold(&mut self, g: u16, at: f64, hi: bool) -> R<()> {
        let now = std::mem::replace(&mut self.now, at);
        let r = self.push(g, if hi { Drive::High } else { Drive::Low });
        self.now = now;
        r
    }
    fn settle(&mut self) {
        for g in 0..64 {
            let f = self.fast[g as usize];
            if f.on && self.end - f.last > REST {
                let _ = self.hold(g, f.last, self.lvl[g as usize]);
            }
        }
    }
    /// Slips that do not stop a program but keep it from doing what the person wants.
    fn remarks(&mut self) {
        let mut v = vec![];
        for (g, l) in &self.bare {
            if self.modes >> g & 1 == 0 {
                v.push((
                    *l,
                    format!(
                        "{} {}: {}",
                        t("el pin", "pin"),
                        self.chip.name_of(*g),
                        t(
                            "falta pinMode(pin, OUTPUT), así que digitalWrite no lo mueve",
                            "pinMode(pin, OUTPUT) is missing, so digitalWrite does not drive it"
                        )
                    ),
                ))
            }
        }
        if !self.talk.0 && self.talk.1 > 0 && self.chip.core != "pic" {
            v.push((
                self.talk.1,
                t(
                    "falta Serial.begin(9600) en setup(); sin eso el chip real no manda nada",
                    "Serial.begin(9600) is missing in setup(); a real chip sends nothing without it",
                )
                .into(),
            ))
        }
        self.out.notes.extend(v);
        self.out.notes.sort_by_key(|n| n.0)
    }
    fn set_mode(&mut self, g: u16, m: i64) -> R<()> {
        let k = g as usize;
        if m == 1 {
            if self.chip.in_only.contains(&g) {
                let n = self.chip.name_of(g);
                return self.err(format!(
                    "{n} {}",
                    t("solo puede ser entrada en este chip", "can only be an input on this chip")
                ));
            }
            if self.mode[k] == 1 {
                return Ok(());
            }
            self.mode[k] = 1;
            if self.own[k] != 0 {
                return self.oc_show(g);
            }
            let v = self.lvl[k];
            self.drive(g, v)
        } else if m == 2 {
            self.mode[k] = 2;
            self.put(g, Drive::Pull)
        } else {
            self.mode[k] = 0;
            self.put(g, Drive::In)
        }
    }
    fn wr(&mut self, g: u16, v: bool) -> R<()> {
        let k = g as usize;
        if self.mode[k] == 1 {
            if self.own[k] != 0 {
                self.lvl[k] = v;
                return Ok(());
            }
            return self.drive(g, v);
        }
        self.lvl[k] = v;
        if self.chip.core == "avr" {
            self.mode[k] = if v { 2 } else { 0 };
            return self.put(g, if v { Drive::Pull } else { Drive::In });
        }
        Ok(())
    }
    fn rd(&mut self, g: u16) -> bool {
        if self.mode[g as usize] == 1 && !(self.od[g as usize] && self.lvl[g as usize]) {
            return if self.own[g as usize] != 0 { self.oc_level(g) } else { self.lvl[g as usize] };
        }
        if let Some(e) = self.echo.iter().find(|e| e.1 == g) {
            let s = e.3 + 450e-6;
            return e.3 >= 0.0 && self.now >= s && self.now < s + e.2;
        }
        self.out.reads += 1;
        self.volts(g, self.now) > 0.5 * self.supply(self.now)
    }
    fn adc(&mut self, g: u16, bits: u32) -> i64 {
        self.out.reads += 1;
        let full = (1u64 << bits) as f64;
        let vr = self.chip.adc_ref.unwrap_or_else(|| self.supply(self.now));
        (self.volts(g, self.now) / vr * full).floor().clamp(0.0, full - 1.0) as i64
    }
    fn pwm(&mut self, g: u16, d: f64, f: f64) -> R<()> {
        if self.chip.in_only.contains(&g) {
            let n = self.chip.name_of(g);
            return self.err(format!(
                "{n} {}",
                t("solo puede ser entrada en este chip", "can only be an input on this chip")
            ));
        }
        self.mode[g as usize] = 1;
        if d <= 0.0 {
            self.drive(g, false)
        } else if d >= 1.0 {
            self.drive(g, true)
        } else if f <= 0.0 {
            self.drive(g, d >= 0.5)
        } else {
            self.lvl[g as usize] = true;
            self.put(g, Drive::Pwm(d, f))
        }
    }
    // ---- memory ----
    fn lost<T>(&self, a: usize, w: bool) -> R<T> {
        self.err(if a < 8 {
            t("Se usó un apuntador nulo", "A null pointer was used")
        } else if w {
            t(
                "Se escribió fuera de la memoria: revisa un índice de arreglo",
                "Wrote outside memory: check an array index",
            )
        } else {
            t(
                "Se leyó fuera de la memoria: revisa un índice de arreglo",
                "Read outside memory: check an array index",
            )
        })
    }
    fn get(&self, a: usize, k: Ck) -> R<Val> {
        let n = match k {
            Ck::B => 1,
            Ck::I(n, _) | Ck::P(n) => n as usize,
            Ck::F4 => 4,
            Ck::F8 => 8,
            Ck::S => {
                return Ok(Val::S(match self.strs.get(&a) {
                    Some(s) => s.clone(),
                    None if a < 8 => return self.lost(a, false),
                    None => "".into(),
                }))
            }
        };
        let Some(m) = self.mem.get(a..a.saturating_add(n)).filter(|_| a >= 8) else {
            return self.lost(a, false);
        };
        let mut w = [0; 8];
        w[..n].copy_from_slice(m);
        let i = i64::from_le_bytes(w);
        Ok(match k {
            Ck::B => Val::I((i != 0) as i64),
            Ck::I(n, s) => Val::I(wrap(i, n * 8, s)),
            Ck::P(_) => Val::P(i as usize),
            Ck::F4 => Val::F(f32::from_bits(i as u32) as f64),
            _ => Val::F(f64::from_bits(i as u64)),
        })
    }
    fn set(&mut self, a: usize, k: Ck, v: Val) -> R<()> {
        let n = match k {
            Ck::B => 1,
            Ck::I(n, _) | Ck::P(n) => n as usize,
            Ck::F4 => 4,
            Ck::F8 => 8,
            Ck::S => {
                if a < 8 {
                    return self.lost(a, true);
                }
                let s = match v {
                    Val::S(s) => s,
                    v => self.cstr(&v)?.into(),
                };
                if s.is_empty() {
                    self.strs.remove(&a);
                } else {
                    self.strs.insert(a, s);
                }
                return Ok(());
            }
        };
        if a < 8 || a.saturating_add(n) > self.mem.len() {
            return self.lost(a, true);
        }
        write(&mut self.mem, a, k, &v);
        Ok(())
    }
    fn byte(&self, a: usize) -> R<u8> {
        match self.mem.get(a).filter(|_| a >= 8) {
            Some(b) => Ok(*b),
            None => self.lost(a, false),
        }
    }
    fn copy(&mut self, d: usize, s: usize, n: usize) -> R<()> {
        if n == 0 {
            return Ok(());
        }
        if s < 8 || s.saturating_add(n) > self.mem.len() {
            return self.lost(s, false);
        }
        if d < 8 || d.saturating_add(n) > self.mem.len() {
            return self.lost(d, true);
        }
        self.mem.copy_within(s..s + n, d);
        if !self.strs.is_empty() {
            let v: Vec<_> = self.strs.range(s..s + n).map(|(a, x)| (a - s + d, x.clone())).collect();
            self.wipe(d, n);
            self.strs.extend(v)
        }
        Ok(())
    }
    /// Forget the String variables of a piece of memory.
    fn wipe(&mut self, a: usize, n: usize) {
        if !self.strs.is_empty() {
            let v: Vec<usize> = self.strs.range(a..a + n).map(|x| *x.0).collect();
            for k in v {
                self.strs.remove(&k);
            }
        }
    }
    /// Put a text where the program can point at it for a while.
    fn lend(&mut self, s: &str) -> R<usize> {
        let (at, room) = self.p.ring;
        let n = s.len() + 1;
        if n > room {
            return self.err(t("Ese texto es demasiado largo", "That text is too long"));
        }
        if self.ring + n > room {
            self.ring = 0
        }
        let a = at + self.ring;
        self.ring += n;
        self.store_str(a, s, usize::MAX)?;
        Ok(a)
    }
    fn malloc(&mut self, n: usize) -> usize {
        let (at, room) = self.p.heap;
        let n = n.max(1).next_multiple_of(8);
        let mut a = at;
        let mut k = 0;
        while k < self.heap.len() && self.heap[k].0 < a + n {
            a = self.heap[k].0 + self.heap[k].1;
            k += 1
        }
        if a + n > at + room {
            return 0;
        }
        self.heap.insert(k, (a, n));
        a
    }
    fn free_mem(&mut self, a: usize) -> R<()> {
        if a == 0 {
            return Ok(());
        }
        match self.heap.iter().position(|h| h.0 == a) {
            Some(k) => {
                let (a, n) = self.heap.remove(k);
                self.wipe(a, n);
                Ok(())
            }
            None => self.err(t(
                "free() recibió algo que no salió de malloc(), o que ya se había liberado",
                "free() got something that did not come from malloc(), or that was already freed",
            )),
        }
    }
    fn cstr(&self, v: &Val) -> R<String> {
        match v {
            Val::S(s) => Ok(s.to_string()),
            Val::P(a) => {
                let Some(m) = self.mem.get(*a..).filter(|_| *a >= 8) else { return self.lost(*a, false) };
                let Some(n) = m.iter().take(4097).position(|c| *c == 0) else {
                    return self
                        .err(t("A un texto le falta su cero final", "A text is missing its final zero"));
                };
                Ok(String::from_utf8(m[..n].to_vec())
                    .unwrap_or_else(|e| e.into_bytes().iter().map(|c| *c as char).collect()))
            }
            v => Ok(int(v).to_string()),
        }
    }
    fn store_str(&mut self, a: usize, s: &str, max: usize) -> R<()> {
        let n = s.len().min(max.saturating_sub(1));
        if a < 8 || a + n + 1 > self.mem.len() {
            return self.lost(a, true);
        }
        self.mem[a..a + n].copy_from_slice(&s.as_bytes()[..n]);
        self.mem[a + n] = 0;
        Ok(())
    }
    fn place(&mut self, n: &N) -> R<Lv> {
        Ok(Lv::M(match n {
            N::Local(o) => self.fb + o,
            N::Global(a) => *a,
            N::Fld(p, o) => match self.place(p)? {
                Lv::M(a) if a < 8 => return self.lost(a, false),
                Lv::M(a) => a + o,
                r => return Ok(r),
            },
            N::Idx(p, i, s) => {
                let base = match self.eval(p)? {
                    Val::P(a) => a,
                    v => int(&v).max(0) as usize,
                };
                if base < 8 {
                    return self.lost(base, false);
                }
                let k = int(&self.eval(i)?);
                let a = base as i64 + k * *s as i64;
                if a <= 0 {
                    return self.err(t(
                        "El índice queda antes del inicio del arreglo",
                        "The index is before the start of the array",
                    ));
                }
                a as usize
            }
            N::Reg(r) => return Ok(Lv::R(*r)),
            N::RegAt(p, f) => {
                let a = int(&self.eval(p)?);
                return match mmio(self.chip, a, *f) {
                    Some(r) => Ok(Lv::R(r)),
                    None => self.err(t(
                        "Ese apuntador no apunta a un puerto GPIO",
                        "That pointer does not point to a GPIO port",
                    )),
                };
            }
            N::Bits(p, s, w, g) => {
                return match self.place(p)? {
                    Lv::M(a) => Ok(Lv::B(a, *s, *w, *g)),
                    r => Ok(r),
                }
            }
            N::Ee(i) => return Ok(Lv::E(int(&self.eval(i)?))),
            N::CallS(f, o, n) => {
                let s = int(&self.eval(f)?) as usize;
                let d = self.fb + o;
                self.copy(d, s, *n)?;
                d
            }
            N::Copy(..) => int(&self.eval(n)?) as usize,
            N::Load(p, _) => return self.place(p),
            N::LdL(o, _) => self.fb + o,
            N::LdG(a, _) => *a,
            N::Seq(a, p) => {
                self.eval(a)?;
                return self.place(p);
            }
            N::If(c, a, z) => {
                let c = truth(&self.eval(c)?);
                return self.place(if c { a } else { z });
            }
            _ => return self.err("place?"),
        }))
    }
    fn load(&mut self, l: &Lv, k: Ck) -> R<Val> {
        match l {
            Lv::M(a) => self.get(*a, k),
            Lv::R(r) => {
                self.tick(self.cost)?;
                Ok(Val::I(self.rget(*r)?))
            }
            Lv::B(a, s, w, g) => {
                let Val::I(v) = self.get(*a, Ck::I((s + w).div_ceil(8), false))? else {
                    return self.err("bits?");
                };
                Ok(Val::I(wrap((v as u64 >> s) as i64, *w, *g)))
            }
            Lv::E(a) => Ok(Val::I(self.ee.get(a).copied().unwrap_or(255) as i64)),
        }
    }
    fn save(&mut self, l: Lv, k: Ck, v: Val) -> R<()> {
        match l {
            Lv::M(a) => self.set(a, k, v),
            Lv::R(r) => {
                self.tick(self.cost)?;
                self.rset(r, int(&v))
            }
            Lv::B(a, s, w, _) => {
                let k = Ck::I((s + w).div_ceil(8), false);
                let m = if w >= 64 { -1 } else { ((1i64 << w) - 1) << s };
                let old = int(&self.get(a, k)?);
                self.set(a, k, Val::I(old & !m | int(&v) << s & m))
            }
            Lv::E(a) => {
                self.advance(0.0033)?;
                self.ee.insert(a, int(&v) as u8);
                Ok(())
            }
        }
    }
    // ---- running ----
    fn call(&mut self, f: usize, a: Vec<Val>) -> R<Val> {
        let (b, back) = self.enter(f, a)?;
        let r = self.exec(b);
        self.leave(back);
        match r? {
            Flow::Ret(v) => Ok(v),
            _ => Ok(Val::I(0)),
        }
    }
    /// Make room for a function and copy its arguments. Returns its body and what `leave` needs to go back.
    fn enter(&mut self, f: usize, a: Vec<Val>) -> R<(&'a St, Back)> {
        let p = self.p;
        let fun = &p.funcs[f];
        let Some(b) = &fun.body else {
            return self.err(format!(
                "{}() {}",
                fun.name,
                t("está declarada pero no tiene cuerpo", "is declared but has no body")
            ));
        };
        if self.depth > DEEP || self.nest > 1800 || self.top + fun.size > self.sched.lim {
            return self.err(t(
                "Demasiadas llamadas anidadas: ¿una función se llama a sí misma sin parar? Su caso base debe detenerla",
                "Too many nested calls: does a function call itself forever? Its base case has to stop it",
            ));
        }
        self.depth += 1;
        let back = (self.fb, self.top, self.line, self.fun, self.calls);
        let top = self.top;
        self.fb = top;
        self.fun = f;
        self.serial += 1;
        self.calls = self.serial;
        self.top = top + fun.size;
        if self.mem.len() < self.top {
            self.mem.resize(self.top, 0)
        }
        for (v, (o, n, k)) in a.into_iter().zip(&fun.cells) {
            match k {
                Some(k) => self.set(top + o, *k, v)?,
                None => self.copy(top + o, int(&v) as usize, *n)?,
            }
        }
        Ok((b, back))
    }
    fn leave(&mut self, b: Back) {
        self.fun = b.3;
        self.calls = b.4;
        self.fb = b.0;
        self.top = b.1;
        self.line = b.2;
        self.depth -= 1
    }
    fn body(&mut self, v: &[(u32, St)], from: usize) -> R<Flow> {
        let mut i = from;
        while let Some((l, s)) = v.get(i) {
            if *l > 0 {
                self.line = *l;
                if self.q.trace.is_some() && !matches!(s, St::Block(_) | St::Label(_) | St::Nop | St::Do(..))
                {
                    self.mark(*l, false)
                }
            }
            i += 1;
            match self.exec(s)? {
                Flow::Go => {}
                Flow::Goto(k) => match mark(v, k) {
                    Some(at) => i = at,
                    None => return Ok(Flow::Goto(k)),
                },
                f => return Ok(f),
            }
        }
        Ok(Flow::Go)
    }
    /// Back at the top of a loop. One that only waits is a single stop, however long it takes.
    fn lap(&mut self, l: u32, b: &St) {
        self.line = l;
        if self.q.trace.is_some() && !empty(b) {
            self.mark(l, true)
        }
    }
    fn exec(&mut self, s: &St) -> R<Flow> {
        self.nest += 1;
        let r = self.exec2(s);
        self.nest -= 1;
        r
    }
    fn exec2(&mut self, s: &St) -> R<Flow> {
        match s {
            St::Ex(e) => {
                self.tick(self.cost)?;
                self.eval(e)?;
            }
            St::Block(v) => return self.body(v, 0),
            St::Nop | St::Label(_) => {}
            St::Goto(k) => {
                self.tick(self.cost)?;
                return Ok(Flow::Goto(*k));
            }
            St::If(c, a, z) => {
                self.tick(self.cost)?;
                if truth(&self.eval(c)?) {
                    return self.exec(a);
                }
                if let Some(z) = z {
                    return self.exec(z);
                }
            }
            St::While(N::C(v), b) if truth(v) && empty(b) => self.idle()?,
            St::While(c, b) => {
                let l = self.line;
                loop {
                    self.tick(self.cost)?;
                    if !truth(&self.eval(c)?) {
                        break;
                    }
                    match self.exec(b)? {
                        Flow::Break => break,
                        f @ (Flow::Ret(_) | Flow::Goto(_)) => return Ok(f),
                        _ => {}
                    }
                    self.lap(l, b)
                }
            }
            St::Do(b, c) => loop {
                match self.exec(b)? {
                    Flow::Break => break,
                    f @ (Flow::Ret(_) | Flow::Goto(_)) => return Ok(f),
                    _ => {}
                }
                self.tick(self.cost)?;
                if !truth(&self.eval(c)?) {
                    break;
                }
            },
            St::For(a, None, None, b) if empty(b) => {
                self.exec(a)?;
                self.idle()?
            }
            St::For(a, c, st, b) => {
                let l = self.line;
                self.exec(a)?;
                loop {
                    self.tick(self.cost)?;
                    if let Some(c) = c {
                        if !truth(&self.eval(c)?) {
                            break;
                        }
                    }
                    match self.exec(b)? {
                        Flow::Break => break,
                        f @ (Flow::Ret(_) | Flow::Goto(_)) => return Ok(f),
                        _ => {}
                    }
                    if let Some(s) = st {
                        self.eval(s)?;
                    }
                    self.lap(l, b)
                }
            }
            St::Switch(e, cs, v) => {
                self.tick(self.cost)?;
                let x = int(&self.eval(e)?);
                if let Some(c) = case(cs, x) {
                    match self.body(v, c)? {
                        Flow::Break | Flow::Go => {}
                        f => return Ok(f),
                    }
                }
            }
            St::Break => return Ok(Flow::Break),
            St::Cont => return Ok(Flow::Cont),
            St::Ret(e) => {
                return Ok(Flow::Ret(match e {
                    Some(e) => self.eval(e)?,
                    None => Val::I(0),
                }))
            }
            St::Once(f, b) => {
                if self.mem[*f] == 0 {
                    self.mem[*f] = 1;
                    return self.exec(b);
                }
            }
            St::Zero(o, z) => {
                let a = self.fb + o;
                self.mem[a..a + z].fill(0);
                self.wipe(a, *z)
            }
        }
        Ok(Flow::Go)
    }
    fn evs(&mut self, a: &[N]) -> R<Vec<Val>> {
        a.iter().map(|x| self.eval(x)).collect()
    }
    fn eval(&mut self, n: &N) -> R<Val> {
        Ok(match n {
            N::C(v) => v.clone(),
            N::LdL(o, k) => self.get(self.fb + o, *k)?,
            N::LdG(a, k) => self.get(*a, *k)?,
            N::Load(p, k) => {
                let l = self.place(p)?;
                self.load(&l, *k)?
            }
            N::Local(_)
            | N::Global(_)
            | N::Fld(..)
            | N::Idx(..)
            | N::Reg(_)
            | N::RegAt(..)
            | N::Bits(..)
            | N::Ee(_)
            | N::CallS(..) => match self.place(n)? {
                Lv::M(a) => Val::P(a),
                l => self.load(&l, Ck::B)?,
            },
            N::Clear(o, n) => {
                let a = self.fb + o;
                self.mem[a..a + n].fill(0);
                self.wipe(a, *n);
                Val::I(0)
            }
            N::Within(i, n) => {
                let v = self.eval(i)?;
                let k = int(&v);
                if k < 0 || k >= *n as i64 {
                    self.note(format!(
                        "{} {k} {} {}",
                        t("el índice", "index"),
                        t("se sale del arreglo, que va de 0 a", "is outside the array, which goes from 0 to"),
                        *n as i64 - 1
                    ))
                }
                v
            }
            N::Wide(a) => Val::F(int(&self.eval(a)?) as u64 as f64),
            N::Addr(p) => match self.place(p)? {
                Lv::M(a) => Val::P(a),
                _ => Val::P(0),
            },
            N::Set(p, v, k) => {
                let v = self.eval(v)?;
                let l = self.place(p)?;
                self.save(l, *k, v.clone())?;
                v
            }
            N::Copy(d, s, k) => {
                let (Lv::M(s), Lv::M(d)) = (self.place(s)?, self.place(d)?) else { return self.err("copy?") };
                self.copy(d, s, *k)?;
                Val::P(d)
            }
            N::Conv(a, y) => cast(self.eval(a)?, y),
            N::Bin(o, a, c, y) => {
                let a = self.eval(a)?;
                let c = self.eval(c)?;
                match arith(*o, a, c, y) {
                    Some(v) => v,
                    None => return self.err(t("División entre cero", "Division by zero")),
                }
            }
            N::PtrAdd(p, i, s) => {
                let p = int(&self.eval(p)?);
                let i = int(&self.eval(i)?);
                Val::P((p + i * s).max(0) as usize)
            }
            N::PtrSub(a, c, s) => {
                let a = int(&self.eval(a)?);
                Val::I((a - int(&self.eval(c)?)) / s)
            }
            N::AndAnd(a, c) => Val::I((truth(&self.eval(a)?) && truth(&self.eval(c)?)) as i64),
            N::OrOr(a, c) => Val::I((truth(&self.eval(a)?) || truth(&self.eval(c)?)) as i64),
            N::Not(a) => Val::I(!truth(&self.eval(a)?) as i64),
            N::If(c, a, z) => {
                if truth(&self.eval(c)?) {
                    self.eval(a)?
                } else {
                    self.eval(z)?
                }
            }
            N::Seq(a, c) => {
                self.eval(a)?;
                self.eval(c)?
            }
            N::Op2(p, o, r, y, py) => {
                let r = self.eval(r)?;
                let l = self.place(p)?;
                let k = ck(py, self.p.ptr);
                let old = self.load(&l, k)?;
                let v = match arith(*o, old, r, y) {
                    Some(v) => cast(v, py),
                    None => return self.err(t("División entre cero", "Division by zero")),
                };
                self.save(l, k, v.clone())?;
                v
            }
            N::Inc(p, k, post, y) => {
                let l = self.place(p)?;
                let c = ck(y, self.p.ptr);
                let old = self.load(&l, c)?;
                let v = match &old {
                    Val::P(a) => Val::P((*a as i64 + k).max(0) as usize),
                    Val::F(f) => Val::F(f + *k as f64),
                    v => cast(Val::I(int(v).wrapping_add(*k)), y),
                };
                self.save(l, c, v.clone())?;
                if *post {
                    old
                } else {
                    v
                }
            }
            N::PtrOp(p, r, s) => {
                let r = int(&self.eval(r)?);
                let l = self.place(p)?;
                let k = Ck::P(self.p.ptr);
                let v = Val::P((int(&self.load(&l, k)?) + r * s).max(0) as usize);
                self.save(l, k, v.clone())?;
                v
            }
            N::Call(f, a) => {
                let v = self.evs(a)?;
                self.tick(self.cost)?;
                self.call(*f, v)?
            }
            N::CallP(f, a) => {
                let f = int(&self.eval(f)?);
                let v = self.evs(a)?;
                self.tick(self.cost)?;
                if f < 1 || f as usize > self.p.funcs.len() {
                    return self.err(t(
                        "El apuntador no apunta a una función",
                        "The pointer does not point to a function",
                    ));
                }
                self.call(f as usize - 1, v)?
            }
            N::Api(x, a) => {
                let v = self.evs(a)?;
                self.api(*x, v)?
            }
            N::New(c, a) => {
                let v = self.evs(a)?;
                let o = self.make(*c, v)?;
                self.objs.push(o);
                Val::I(self.objs.len() as i64)
            }
            N::Meth(c, m, o, a) => {
                let i = int(&self.eval(o)?);
                let v = self.evs(a)?;
                if i < 1 {
                    return self.err(format!(
                        "{} {}",
                        objs::name(*c),
                        t("se usó antes de crearse", "was used before it was created")
                    ));
                }
                self.method(*c, objs::method_name(*m), i as usize - 1, v)?
            }
            N::Concat(a, c) => {
                let a = self.eval(a)?;
                let c = self.eval(c)?;
                let s = self.cstr(&a)? + &self.cstr(&c)?;
                if s.len() > 60_000 {
                    return self.err(t("Un String creció demasiado", "A String grew too large"));
                }
                Val::S(s.into())
            }
            N::StrCmp(o, a, c) => {
                let a = self.eval(a)?;
                let c = self.eval(c)?;
                let r = self.cstr(&a)?.cmp(&self.cstr(&c)?) as i64;
                arith(*o, Val::I(r), Val::I(0), &Ty::Int(32, true)).unwrap()
            }
            N::StrAt(s, i) => {
                let s = self.eval(s)?;
                let i = int(&self.eval(i)?);
                Val::I(self.cstr(&s)?.bytes().nth(i.max(0) as usize).unwrap_or(0) as i8 as i64)
            }
            N::StrM(m, p, a) => {
                let a = self.evs(a)?;
                self.strm(objs::str_name(*m), p, a)?
            }
            N::Fmt(a, y, f, print) => {
                let v = self.eval(a)?;
                let f = match f {
                    Some(f) => Some(int(&self.eval(f)?)),
                    None => None,
                };
                Val::S(match &v {
                    Val::F(x) if *print => printed(*x, f.unwrap_or(2), self.p.ptr == 2).into(),
                    _ => self.show(&v, y, f)?.into(),
                })
            }
        })
    }
    /// Text of a value the way Serial.print writes it.
    fn show(&self, v: &Val, y: &Ty, f: Option<i64>) -> R<String> {
        Ok(match (v, y) {
            (Val::I(c), Ty::Char(_)) if f.is_none() => (*c as u8 as char).to_string(),
            (Val::I(i), _) => {
                let u = if *i < 0 {
                    // print() takes anything smaller as a long
                    if matches!(y, Ty::Int(64, _)) {
                        *i as u64
                    } else {
                        *i as u32 as u64
                    }
                } else {
                    *i as u64
                };
                match f {
                    Some(16) => format!("{u:X}"),
                    Some(2) => format!("{u:b}"),
                    Some(8) => format!("{u:o}"),
                    _ if matches!(y, Ty::Int(64, false)) => u.to_string(),
                    _ => i.to_string(),
                }
            }
            (Val::F(x), _) => {
                if x.is_nan() {
                    "nan".into()
                } else if x.is_infinite() {
                    "inf".into()
                } else {
                    format!("{:.*}", f.unwrap_or(2).clamp(0, 12) as usize, x)
                }
            }
            (v, _) => self.cstr(v)?,
        })
    }
    /// printf. `a` ends with a text that has a letter for the size of each value (see `Comp::formatted`).
    fn cformat(&self, f: &str, a: &[Val]) -> R<String> {
        let Some((Val::S(kinds), a)) = a.split_last() else { return Ok(f.into()) };
        let mut left: VecDeque<(Val, char)> = a.iter().cloned().zip(kinds.chars()).collect();
        let small = self.p.ptr == 2;
        let c: Vec<char> = f.chars().collect();
        // a whole number of `n` bytes; a small chip leaves the rest of a longer one for the next %
        let whole = |left: &mut VecDeque<(Val, char)>, n: u32| -> i64 {
            let Some((v, k)) = left.pop_front() else { return 0 };
            let v = int(&v);
            let has = match k {
                '2' => 2,
                '4' => 4,
                '8' => 8,
                _ => n,
            };
            if small && has > n {
                let rest = v >> (8 * n);
                left.push_front((Val::I(rest), if has - n == 2 { '2' } else { '4' }))
            }
            v
        };
        let mut o = String::new();
        let mut i = 0;
        while i < c.len() {
            if c[i] != '%' {
                o.push(c[i]);
                i += 1;
                continue;
            }
            i += 1;
            let (mut lj, mut zero, mut plus, mut space, mut alt) = (false, false, false, false, false);
            while i < c.len() && matches!(c[i], '-' | '0' | '+' | ' ' | '#') {
                match c[i] {
                    '-' => lj = true,
                    '0' => zero = true,
                    '+' => plus = true,
                    ' ' => space = true,
                    _ => alt = true,
                }
                i += 1
            }
            let mut size = |i: &mut usize| -> Option<i64> {
                if c.get(*i) == Some(&'*') {
                    *i += 1;
                    return Some(wrap(
                        whole(&mut left, if small { 2 } else { 4 }),
                        if small { 16 } else { 32 },
                        true,
                    ));
                }
                let mut v = None;
                while *i < c.len() && c[*i].is_ascii_digit() {
                    v = Some((v.unwrap_or(0) * 10 + c[*i] as i64 - 48).min(9999));
                    *i += 1
                }
                v
            };
            let w = size(&mut i).unwrap_or(0);
            lj |= w < 0;
            let w = w.unsigned_abs().min(300) as usize;
            let pr = if i < c.len() && c[i] == '.' {
                i += 1;
                Some(size(&mut i).unwrap_or(0)).filter(|p| *p >= 0).map(|p| p.min(60) as usize)
            } else {
                None
            };
            let mut n = if small { 2 } else { 4 };
            while i < c.len() && matches!(c[i], 'l' | 'h' | 'z' | 'j' | 't') {
                n = match (c[i], n) {
                    ('l', _) if c.get(i + 1) == Some(&'l') => 8,
                    ('l', 8) => 8,
                    ('l', _) => 4,
                    ('h', 1 | 3) => 1,
                    ('h', _) if c.get(i + 1) == Some(&'h') => 1,
                    ('h', _) if n != 1 => 2,
                    (_, n) => n,
                };
                i += 1
            }
            let Some(x) = c.get(i).copied() else { break };
            i += 1;
            // sign and digits apart, so that zeros go between them
            let mut sign = "";
            let mut num0 = true;
            let digits = |s: String| match pr {
                Some(p) if s.len() < p => "0".repeat(p - s.len()) + &s,
                Some(0) if s == "0" => String::new(),
                _ => s,
            };
            let up = |neg: bool| {
                if neg {
                    "-"
                } else if plus {
                    "+"
                } else if space {
                    " "
                } else {
                    ""
                }
            };
            let take = if small { n.max(2) } else { n.max(4) };
            let mut s = match x {
                '%' => {
                    o.push('%');
                    continue;
                }
                'd' | 'i' => {
                    let v = wrap(whole(&mut left, take), n as u8 * 8, true);
                    sign = up(v < 0);
                    zero &= pr.is_none();
                    digits(v.unsigned_abs().to_string())
                }
                'u' | 'x' | 'X' | 'o' => {
                    let v = wrap(whole(&mut left, take), n as u8 * 8, false) as u64;
                    zero &= pr.is_none();
                    if alt && v != 0 {
                        sign = match x {
                            'x' => "0x",
                            'X' => "0X",
                            'o' => "0",
                            _ => "",
                        }
                    }
                    digits(match x {
                        'u' => v.to_string(),
                        'x' => format!("{v:x}"),
                        'X' => format!("{v:X}"),
                        _ => format!("{v:o}"),
                    })
                }
                'f' | 'F' | 'e' | 'E' | 'g' | 'G' => {
                    let v = left.pop_front().map_or(0.0, |v| num(&v.0));
                    if self.chip.core == "avr" {
                        num0 = false;
                        "?".into()
                    } else if !v.is_finite() {
                        num0 = false;
                        sign = up(v < 0.0);
                        if v.is_nan() { "nan" } else { "inf" }.into()
                    } else {
                        sign = up(v.is_sign_negative());
                        let v = v.abs();
                        let e = |p: usize| {
                            let s = format!("{v:.p$e}");
                            let (m, x) = s.split_once('e').unwrap();
                            let x: i32 = x.parse().unwrap();
                            (m.to_string(), x)
                        };
                        let exp = |m: String, x: i32| {
                            format!("{m}e{}{:02}", if x < 0 { '-' } else { '+' }, x.abs())
                        };
                        let s = match x {
                            'f' | 'F' => format!("{v:.*}", pr.unwrap_or(6)),
                            'e' | 'E' => {
                                let (m, x) = e(pr.unwrap_or(6));
                                exp(m, x)
                            }
                            _ => {
                                let p = pr.unwrap_or(6).max(1);
                                let (m, k) = e(p - 1);
                                let cut = |s: String| {
                                    if s.contains('.') && !alt {
                                        s.trim_end_matches('0').trim_end_matches('.').to_string()
                                    } else {
                                        s
                                    }
                                };
                                if k < -4 || k >= p as i32 {
                                    exp(cut(m), k)
                                } else {
                                    cut(format!("{v:.*}", (p as i32 - 1 - k) as usize))
                                }
                            }
                        };
                        if x.is_uppercase() {
                            s.to_uppercase()
                        } else {
                            s
                        }
                    }
                }
                'c' => {
                    num0 = false;
                    (whole(&mut left, if small { 2 } else { 4 }) as u8 as char).to_string()
                }
                's' => {
                    num0 = false;
                    let s = match left.pop_front() {
                        Some((v, _)) if int(&v) == 0 && !matches!(v, Val::S(_)) => "(null)".into(),
                        Some((v, _)) => self.cstr(&v)?,
                        None => String::new(),
                    };
                    match pr {
                        Some(p) => s.chars().take(p).collect(),
                        None => s,
                    }
                }
                'p' => {
                    num0 = false;
                    format!("0x{:x}", left.pop_front().map_or(0, |v| int(&v.0)))
                }
                _ => format!("%{x}"),
            };
            let l = s.chars().count() + sign.len();
            let pad = w.saturating_sub(l);
            if zero && !lj && num0 {
                s = "0".repeat(pad) + &s
            }
            let s = format!("{sign}{s}");
            let pad = w.saturating_sub(s.chars().count());
            if lj {
                o.push_str(&s);
                o.push_str(&" ".repeat(pad))
            } else {
                o.push_str(&" ".repeat(pad));
                o.push_str(&s)
            }
        }
        Ok(o)
    }
    fn newline(&mut self) {
        let s = std::mem::take(&mut self.cur);
        if self.out.serial.len() < 5000 {
            self.out.serial.push((self.now, s))
        }
    }
    fn say(&mut self, s: &str) {
        for (i, l) in s.split('\n').enumerate() {
            if i > 0 {
                self.newline()
            }
            if self.cur.len() < 2000 {
                self.cur.push_str(l.trim_end_matches('\r'))
            }
        }
    }
    fn rnd(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.seed >> 33) as f64 / (1u64 << 31) as f64
    }
    fn strm(&mut self, m: &str, p: &N, a: Vec<Val>) -> R<Val> {
        let (l, v) = match p {
            N::Local(_) | N::Global(_) | N::Fld(..) | N::Idx(..) => {
                let l = self.place(p)?;
                let v = self.load(&l, Ck::S)?;
                (Some(l), v)
            }
            _ => (None, self.eval(p)?),
        };
        let s = self.cstr(&v)?;
        let n = s.len() as i64;
        let cut = |a: i64, b: i64| -> String {
            let (a, b) = (a.clamp(0, n) as usize, b.clamp(0, n) as usize);
            String::from_utf8_lossy(&s.as_bytes()[a.min(b)..b]).into_owned()
        };
        let x = |i: usize| a.get(i).map_or(0, int);
        let arg = |vm: &Self, i: usize| -> R<String> {
            match a.get(i) {
                Some(Val::I(c)) => Ok((*c as u8 as char).to_string()),
                Some(v) => vm.cstr(v),
                None => Ok(String::new()),
            }
        };
        let new = match m {
            "length" => return Ok(Val::I(n)),
            "isEmpty" => return Ok(Val::I((n == 0) as i64)),
            "charAt" => return Ok(Val::I(s.bytes().nth(x(0).max(0) as usize).unwrap_or(0) as i8 as i64)),
            "substring" => return Ok(Val::S(cut(x(0), if a.len() > 1 { x(1) } else { n }).into())),
            "indexOf" => {
                let q = arg(self, 0)?;
                let f = x(1).clamp(0, n) as usize;
                return Ok(Val::I(s.get(f..).and_then(|r| r.find(&q)).map_or(-1, |i| (i + f) as i64)));
            }
            "lastIndexOf" => {
                let q = arg(self, 0)?;
                return Ok(Val::I(s.rfind(&q).map_or(-1, |i| i as i64)));
            }
            "toInt" => return Ok(Val::I(lead(&s) as i64)),
            "toFloat" | "toDouble" => return Ok(Val::F(lead(&s))),
            "startsWith" => {
                let q = arg(self, 0)?;
                return Ok(Val::I(s.starts_with(&q) as i64));
            }
            "endsWith" => {
                let q = arg(self, 0)?;
                return Ok(Val::I(s.ends_with(&q) as i64));
            }
            "equals" => {
                let q = arg(self, 0)?;
                return Ok(Val::I((s == q) as i64));
            }
            "equalsIgnoreCase" => {
                let q = arg(self, 0)?;
                return Ok(Val::I(s.eq_ignore_ascii_case(&q) as i64));
            }
            "compareTo" => {
                let q = arg(self, 0)?;
                return Ok(Val::I(s.cmp(&q) as i64));
            }
            "c_str" => return Ok(Val::P(self.lend(&s)?)),
            "toCharArray" | "getBytes" => {
                self.store_str(
                    x(0) as usize,
                    s.get(x(2).clamp(0, n) as usize..).unwrap_or(""),
                    x(1).max(1) as usize,
                )?;
                return Ok(Val::I(0));
            }
            "toUpperCase" => s.to_uppercase(),
            "toLowerCase" => s.to_lowercase(),
            "trim" => s.trim().into(),
            "replace" => {
                let q = arg(self, 0)?;
                s.replace(&q, &arg(self, 1)?)
            }
            "concat" => {
                let v = match &a[0] {
                    Val::I(i) => i.to_string(),
                    v => self.cstr(v)?,
                };
                if s.len() > 60_000 {
                    return self.err(t("Un String creció demasiado", "A String grew too large"));
                }
                s.clone() + &v
            }
            "remove" => {
                let c = if a.len() > 1 { x(1) } else { n };
                cut(0, x(0)) + &cut(x(0) + c, n)
            }
            "setCharAt" => {
                let mut b = s.clone().into_bytes();
                if let Some(q) = b.get_mut(x(0).max(0) as usize) {
                    *q = x(1) as u8
                }
                String::from_utf8_lossy(&b).into_owned()
            }
            _ => s.clone(),
        };
        let v = Val::S(new.into());
        if let Some(l) = l {
            self.save(l, Ck::S, v.clone())?
        }
        Ok(v)
    }
    fn api(&mut self, b: B, a: Vec<Val>) -> R<Val> {
        let z = Val::I(0);
        let us = 1e-6;
        let f = |i: usize| num(&a[i]);
        let n = |i: usize| int(&a[i]);
        let fl = |x: f64| Ok(Val::F(x));
        let is = |c: bool| Ok(Val::I(c as i64));
        match b {
            B::pinMode => {
                let g = self.pin(&a[0])?;
                self.tick(3.0 * us)?;
                self.stm_clock(g);
                self.modes |= 1 << g;
                self.set_mode(g, n(1))?;
            }
            B::digitalWrite => {
                let g = self.pin(&a[0])?;
                self.tick(4.0 * us)?;
                self.free(g)?;
                if self.mode[g as usize] != 1
                    && self.modes >> g & 1 == 0
                    && !self.bare.iter().any(|b| b.0 == g)
                {
                    self.bare.push((g, self.line))
                }
                self.wr(g, truth(&a[1]))?
            }
            B::digitalRead => {
                let g = self.pin(&a[0])?;
                self.tick(4.0 * us)?;
                return is(self.rd(g));
            }
            B::analogRead | B::analogReadMilliVolts => {
                let p = n(0);
                let g = self.chip.adc_map.get(&p).copied().unwrap_or(p.clamp(0, 63) as u16);
                if !self.chip.adc.contains(&g) {
                    return self.err(format!(
                        "{} {}",
                        t("analogRead necesita un pin analógico:", "analogRead needs an analog pin:"),
                        self.chip.adc_hint
                    ));
                }
                self.tick(if self.chip.core == "avr" { 112.0 } else { 10.0 } * us)?;
                let bits = self.adc_bits;
                let v = self.adc(g, bits);
                return Ok(Val::I(if b == B::analogRead {
                    v
                } else {
                    (self.volts(g, self.now) * 1000.0) as i64
                }));
            }
            B::analogWrite => {
                let g = self.pin(&a[0])?;
                self.tick(8.0 * us)?;
                if self.oc_write(g, n(1))? {
                    return Ok(z);
                }
                let fr = self.chip.pwm.get(&g).copied().unwrap_or(self.chip.pwm_all);
                let d = f(1) / self.pwm_max;
                self.pwm(g, d, fr)?
            }
            B::analogReadResolution => self.adc_bits = n(0).clamp(1, 16) as u32,
            B::analogWriteResolution => self.pwm_max = (1u64 << n(0).clamp(1, 16)) as f64 - 1.0,
            B::analogReference => {}
            B::delay => self.advance(f(0) * 1e-3)?,
            B::delayMicroseconds => self.advance(f(0) * us)?,
            B::millis => {
                self.tick(us)?;
                return Ok(Val::I((self.now * 1e3 + 1e-6) as i64));
            }
            B::micros => {
                self.tick(us)?;
                return Ok(Val::I(((self.now * 1e6 + 1e-3) / 4.0) as i64 * 4));
            }
            B::tone => {
                let g = self.pin(&a[0])?;
                self.tick(8.0 * us)?;
                self.free(g)?;
                self.mode[g as usize] = 1;
                if f(1) <= 0.0 {
                    self.drive(g, false)?
                } else {
                    let u = if a.len() > 2 && f(2) > 0.0 { self.now + f(2) * 1e-3 } else { 0.0 };
                    self.put(g, Drive::Tone(f(1).min(20000.0), u))?
                }
            }
            B::noTone => {
                let g = self.pin(&a[0])?;
                self.tick(4.0 * us)?;
                self.drive(g, false)?
            }
            B::pulseIn => {
                let g = self.pin(&a[0])?;
                self.tick(10.0 * us)?;
                let want = truth(&a[1]);
                let to = a.get(2).map_or(1.0, |x| num(x) * us);
                if let Some(e) = self.echo.iter().find(|e| e.1 == g).copied() {
                    let s = e.3 + 450.0 * us;
                    if want && e.3 >= 0.0 && self.now <= s && s - self.now <= to {
                        self.now = s;
                        self.advance(e.2)?;
                        return Ok(Val::I((e.2 * 1e6).round() as i64));
                    }
                    self.advance(to)?;
                    return Ok(z);
                }
                self.out.reads += 1;
                if !self.q.pv.contains_key(&g) {
                    self.advance(50.0 * us)?;
                    return Ok(z);
                }
                let lim = self.now + to;
                let mut t0 = Some(self.now);
                if (self.volts(g, self.now) > 0.5 * self.supply(self.now)) == want {
                    t0 = self.cross(g, self.now, !want, lim)
                }
                let r = t0
                    .and_then(|x| self.cross(g, x, want, lim))
                    .and_then(|s| self.cross(g, s, !want, s + to).map(|e| (s, e)));
                match r {
                    Some((s, e)) => {
                        self.now = self.now.max(e);
                        self.tick(0.0)?;
                        return Ok(Val::I(((e - s) * 1e6).round() as i64));
                    }
                    None => {
                        self.advance(to)?;
                        return Ok(z);
                    }
                }
            }
            B::shiftOut => {
                let (d, c) = (self.pin(&a[0])?, self.pin(&a[1])?);
                let v = n(3);
                self.lib = true;
                for i in 0..8 {
                    let k = if n(2) == 1 { 7 - i } else { i };
                    self.wr(d, v >> k & 1 == 1)?;
                    self.advance(3.0 * us)?;
                    self.wr(c, true)?;
                    self.advance(4.0 * us)?;
                    self.wr(c, false)?;
                    self.advance(3.0 * us)?
                }
                self.lib = false
            }
            B::shiftIn => {
                let (d, c) = (self.pin(&a[0])?, self.pin(&a[1])?);
                let mut v = 0;
                for i in 0..8 {
                    let k = if n(2) == 1 { 7 - i } else { i };
                    self.wr(c, true)?;
                    self.advance(4.0 * us)?;
                    if self.rd(d) {
                        v |= 1 << k
                    }
                    self.wr(c, false)?;
                    self.advance(4.0 * us)?
                }
                return Ok(Val::I(v));
            }
            B::attachInterrupt => {
                let p = n(0);
                if self.chip.core == "avr" && p as usize >= self.ext().len() {
                    // the number of an interrupt, not of a pin
                    self.note(format!(
                        "attachInterrupt({p}, …) {} attachInterrupt(digitalPinToInterrupt({p}), …)",
                        t("no hace nada en este chip; se escribe", "does nothing on this chip; write")
                    ));
                    return Ok(z);
                }
                let g = self.pin(&Val::I(self.int_pin(p)))?;
                let Val::P(q) = a[1] else {
                    return self.err(t(
                        "attachInterrupt necesita el nombre de una función",
                        "attachInterrupt needs the name of a function",
                    ));
                };
                if q == 0 {
                    return self.err(t(
                        "attachInterrupt necesita el nombre de una función",
                        "attachInterrupt needs the name of a function",
                    ));
                }
                self.irq_on(g, q - 1, n(2))?;
                self.out.reads += 1
            }
            B::detachInterrupt => {
                let p = n(0);
                let g = self.int_pin(p) as u16;
                self.irq_off(g)
            }
            B::digitalPinToInterrupt => {
                return Ok(Val::I(if self.chip.core == "avr" {
                    let e = self.ext();
                    match e.iter().position(|p| *p == n(0)) {
                        Some(k) => k as i64,
                        None => {
                            let l: Vec<String> = e.iter().map(|p| p.to_string()).collect();
                            return self.err(format!(
                                "{} {}",
                                t(
                                    "En este chip solo tienen interrupción los pines",
                                    "On this chip only these pins have interrupts:"
                                ),
                                l.join(", ")
                            ));
                        }
                    }
                } else {
                    n(0)
                }))
            }
            B::interrupts | B::sei => self.mask(false)?,
            B::noInterrupts | B::cli => self.mask(true)?,
            B::random => {
                let (lo, hi) = if a.len() > 1 { (n(0), n(1)) } else { (0, n(0)) };
                let r = self.rnd();
                return Ok(Val::I(if hi > lo { lo + (r * (hi - lo) as f64) as i64 } else { lo }));
            }
            B::rand => {
                let r = self.rnd();
                return Ok(Val::I((r * 32767.0) as i64));
            }
            B::randomSeed | B::srand => self.seed = n(0) as u64 ^ 0x5DEECE66D,
            B::min => return Ok(if f(0) <= f(1) { a[0].clone() } else { a[1].clone() }),
            B::max => return Ok(if f(0) >= f(1) { a[0].clone() } else { a[1].clone() }),
            B::constrain => {
                return Ok(if f(0) < f(1) {
                    a[1].clone()
                } else if f(0) > f(2) {
                    a[2].clone()
                } else {
                    a[0].clone()
                })
            }
            B::abs => {
                return Ok(match &a[0] {
                    Val::I(i) => Val::I(i.abs()),
                    v => Val::F(num(v).abs()),
                })
            }
            B::sq => {
                return Ok(match &a[0] {
                    Val::I(i) => Val::I(i.wrapping_mul(*i)),
                    v => Val::F(num(v).powi(2)),
                })
            }
            B::fabs => return fl(f(0).abs()),
            B::sqrt => return fl(f(0).sqrt()),
            B::pow => return fl(f(0).powf(f(1))),
            B::sin => return fl(f(0).sin()),
            B::cos => return fl(f(0).cos()),
            B::tan => return fl(f(0).tan()),
            B::asin => return fl(f(0).asin()),
            B::acos => return fl(f(0).acos()),
            B::atan => return fl(f(0).atan()),
            B::atan2 => return fl(f(0).atan2(f(1))),
            B::exp => return fl(f(0).exp()),
            B::log => return fl(f(0).ln()),
            B::log10 => return fl(f(0).log10()),
            B::log2 => return fl(f(0).log2()),
            B::floor => return fl(f(0).floor()),
            B::ceil => return fl(f(0).ceil()),
            B::round => return Ok(Val::I(f(0).round() as i64)),
            B::trunc => return fl(f(0).trunc()),
            B::fmod => return fl(f(0) % f(1)),
            B::hypot => return fl(f(0).hypot(f(1))),
            B::isnan => return is(f(0).is_nan()),
            B::isinf => return is(f(0).is_infinite()),
            B::printf => {
                self.tick(20.0 * us)?;
                let s = self.cstr(&a[0])?;
                let s = self.cformat(&s, &a[1..])?;
                self.say(&s);
                return Ok(Val::I(s.len() as i64));
            }
            B::puts => {
                self.tick(20.0 * us)?;
                let s = self.cstr(&a[0])?;
                self.say(&s);
                self.newline()
            }
            B::ESP_LOGI | B::ESP_LOGW | B::ESP_LOGE => {
                self.tick(20.0 * us)?;
                let tag = self.cstr(&a[0])?;
                let s = self.cstr(&a[1])?;
                let s = self.cformat(&s, &a[2..])?;
                let l = match b {
                    B::ESP_LOGI => 'I',
                    B::ESP_LOGW => 'W',
                    _ => 'E',
                };
                let m = (self.now * 1e3) as i64;
                self.say(&format!("{l} ({m}) {tag}: {s}\n"))
            }
            B::sprintf | B::snprintf => {
                let k = (b == B::snprintf) as usize;
                let s = self.cstr(&a[1 + k])?;
                let s = self.cformat(&s, &a[2 + k..])?;
                let m = if k == 1 { n(1).max(1) as usize } else { usize::MAX };
                self.store_str(n(0) as usize, &s, m)?;
                return Ok(Val::I(s.len() as i64));
            }
            B::strlen => return Ok(Val::I(self.cstr(&a[0])?.len() as i64)),
            B::strcpy => {
                let s = self.cstr(&a[1])?;
                self.store_str(n(0) as usize, &s, usize::MAX)?;
                return Ok(a[0].clone());
            }
            B::strncpy => {
                let s = self.cstr(&a[1])?;
                let k = n(2).max(0) as usize;
                for i in 0..k {
                    // the rest is filled with zeros
                    let c = s.as_bytes().get(i).copied().unwrap_or(0);
                    self.set(n(0) as usize + i, Ck::I(1, false), Val::I(c as i64))?
                }
                return Ok(a[0].clone());
            }
            B::strcat => {
                let l = self.cstr(&a[0])?.len();
                let s = self.cstr(&a[1])?;
                self.store_str(n(0) as usize + l, &s, usize::MAX)?;
                return Ok(a[0].clone());
            }
            B::strcmp => return Ok(Val::I(self.cstr(&a[0])?.cmp(&self.cstr(&a[1])?) as i64)),
            B::strncmp => {
                let k = n(2).max(0) as usize;
                let c = |s: String| s.bytes().take(k).collect::<Vec<_>>();
                return Ok(Val::I(c(self.cstr(&a[0])?).cmp(&c(self.cstr(&a[1])?)) as i64));
            }
            B::strchr => {
                let s = self.cstr(&a[0])?;
                return Ok(Val::P(
                    s.bytes().position(|c| c as i64 == n(1) & 255).map_or(0, |i| n(0) as usize + i),
                ));
            }
            B::strstr => {
                let s = self.cstr(&a[0])?;
                let q = self.cstr(&a[1])?;
                return Ok(Val::P(s.find(&q).map_or(0, |i| n(0) as usize + i)));
            }
            B::atoi | B::atol => return Ok(Val::I(lead(&self.cstr(&a[0])?) as i64)),
            B::atof => return fl(lead(&self.cstr(&a[0])?)),
            B::dtostrf => {
                let s = format!("{:>1$.2$}", f(0), n(1).unsigned_abs() as usize, n(2).clamp(0, 20) as usize);
                self.store_str(n(3) as usize, &s, usize::MAX)?;
                return Ok(a[3].clone());
            }
            B::itoa => {
                let s = self.show(&a[0], &Ty::Int(32, true), Some(n(2)))?;
                self.store_str(n(1) as usize, &s, usize::MAX)?;
                return Ok(a[1].clone());
            }
            B::memset => {
                let (d, k) = (n(0) as usize, n(2).max(0) as usize);
                if d < 8 || d.saturating_add(k) > self.mem.len() {
                    return self.lost(d, true);
                }
                self.mem[d..d + k].fill(n(1) as u8);
                self.wipe(d, k)
            }
            B::memcpy | B::memmove => self.copy(n(0) as usize, n(1) as usize, n(2).max(0) as usize)?,
            B::malloc => return Ok(Val::P(self.malloc(n(0).max(0) as usize))),
            B::calloc => {
                let k = n(0).max(0).saturating_mul(n(1).max(0)) as usize;
                let p = self.malloc(k);
                if p > 0 {
                    self.mem[p..p + k].fill(0)
                }
                return Ok(Val::P(p));
            }
            B::realloc => {
                let (old, k) = (n(0) as usize, n(1).max(0) as usize);
                let had = self.heap.iter().find(|h| h.0 == old).map_or(0, |h| h.1);
                let p = self.malloc(k);
                if p > 0 {
                    self.copy(p, old, had.min(k))?;
                    self.free_mem(old)?
                }
                return Ok(Val::P(p));
            }
            B::free => self.free_mem(n(0) as usize)?,
            B::isPrintable => return is((32..127).contains(&n(0))),
            B::dacWrite => {
                let g = self.pin(&a[0])?;
                if ![25, 26].contains(&g) {
                    return self.err(t(
                        "dacWrite solo funciona en GPIO 25 y 26",
                        "dacWrite only works on GPIO 25 and 26",
                    ));
                }
                self.note(
                    t(
                        "la salida del DAC se simula como un PWM con ese promedio",
                        "the DAC output is simulated as a PWM with that average",
                    )
                    .into(),
                );
                self.pwm(g, n(1).clamp(0, 255) as f64 / 255.0, 1000.0)?
            }
            B::isdigit => return is((n(0) as u8).is_ascii_digit()),
            B::isalpha => return is((n(0) as u8).is_ascii_alphabetic()),
            B::isalnum => return is((n(0) as u8).is_ascii_alphanumeric()),
            B::isspace => return is((n(0) as u8).is_ascii_whitespace()),
            B::isupper => return is((n(0) as u8).is_ascii_uppercase()),
            B::islower => return is((n(0) as u8).is_ascii_lowercase()),
            B::toupper => return Ok(Val::I((n(0) as u8).to_ascii_uppercase() as i64)),
            B::tolower => return Ok(Val::I((n(0) as u8).to_ascii_lowercase() as i64)),
            B::pgm_read_byte => return self.get(n(0) as usize, Ck::I(1, false)),
            B::pgm_read_word => return self.get(n(0) as usize, Ck::I(2, false)),
            B::pgm_read_dword => return self.get(n(0) as usize, Ck::I(4, false)),
            B::pgm_read_float => return self.get(n(0) as usize, Ck::F4),
            B::ledcAttach => {
                let g = self.pin(&a[0])?;
                self.ch.insert(1000 + g as i64, (g, f(1), n(2) as u32));
                self.pwm(g, 0.0, f(1))?;
                return is(true);
            }
            B::ledcSetup => {
                let g = self.ch.get(&n(0)).map_or(u16::MAX, |c| c.0);
                self.ch.insert(n(0), (g, f(1), n(2) as u32));
                return fl(f(1));
            }
            B::ledcAttachPin => {
                let g = self.pin(&a[0])?;
                let c = self.ch.entry(n(1)).or_insert((g, 1000.0, 8));
                c.0 = g;
                let q = c.1;
                self.pwm(g, 0.0, q)?
            }
            B::ledcWrite | B::ledcWriteTone => {
                self.tick(4.0 * us)?;
                let Some(c) =
                    self.ch.get(&(1000 + n(0))).or(self.ch.get(&n(0))).copied().filter(|c| c.0 != u16::MAX)
                else {
                    return self.err(t(
                        "Llama primero a ledcAttach(pin, frecuencia, bits)",
                        "Call ledcAttach(pin, frequency, bits) first",
                    ));
                };
                if b == B::ledcWrite {
                    self.pwm(c.0, f(1) / (1u64 << c.2.min(20)) as f64, c.1)?
                } else {
                    self.pwm(c.0, if f(1) > 0.0 { 0.5 } else { 0.0 }, f(1).max(1.0))?
                }
            }
            B::timerBegin
            | B::timerAttachInterrupt
            | B::timerDetachInterrupt
            | B::timerAlarm
            | B::timerAlarmWrite
            | B::timerAlarmEnable
            | B::timerAlarmDisable
            | B::timerStart
            | B::timerStop
            | B::timerRestart
            | B::timerWrite
            | B::timerRead
            | B::timerReadMicros
            | B::timerReadMillis
            | B::timerEnd => return self.esp_timer(b, &a),
            B::xTaskCreate
            | B::xTaskCreatePinnedToCore
            | B::vTaskDelete
            | B::vTaskSuspend
            | B::vTaskResume
            | B::xTaskGetCurrentTaskHandle
            | B::xPortGetCoreID => return self.task_api(b, &a),
        }
        Ok(z)
    }
    // ---- libraries ----
    fn log(&mut self, kind: &'static str, addr: i64, a: u16, b: u16) -> usize {
        self.out.logs.push(Log { kind, addr, a, b, frames: vec![] });
        self.out.logs.len() - 1
    }
    fn frame(&mut self, l: usize, f: Frame) {
        let now = self.now;
        let v = &mut self.out.logs[l].frames;
        if v.len() < 2500 && v.last().map_or(true, |x| x.1 != f) {
            v.push((now, f))
        }
    }
    fn ptrs(&self, v: &Val, n: i64) -> R<Vec<u16>> {
        let a = int(v) as usize;
        (0..n.clamp(0, 16) as usize)
            .map(|i| self.byte(a + i).and_then(|x| self.pin(&Val::I(x as i64))))
            .collect()
    }
    fn make(&mut self, c: objs::Class, a: Vec<Val>) -> R<Obj> {
        let n = |i: usize| a.get(i).map_or(0, int);
        Ok(match c {
            objs::SERVO => Obj::Servo { p: -1, us: 1472.0 },
            objs::LCD => {
                if a.len() != 6 && a.len() != 7 {
                    return self.err(t(
                        "LiquidCrystal necesita 6 pines: (rs, en, d4, d5, d6, d7)",
                        "LiquidCrystal needs 6 pins: (rs, en, d4, d5, d6, d7)",
                    ));
                }
                let p: Vec<u16> = a.iter().map(|v| self.pin(v)).collect::<R<_>>()?;
                let k = p.len();
                Obj::Lcd {
                    rs: p[0],
                    en: p[k - 5],
                    rw: if k == 7 { p[1] as i32 } else { -1 },
                    d: [p[k - 4], p[k - 3], p[k - 2], p[k - 1]],
                    dc: 4,
                }
            }
            objs::LCDI2C => {
                let l = self.log("lcdi2c", n(0), 0, 0);
                Obj::LcdI2c {
                    log: l,
                    // two-line displays keep 40 columns and show a part of them
                    g: vec![
                        vec![' '; if n(2) < 3 { 40 } else { n(1).clamp(1, 40) as usize }];
                        n(2).clamp(1, 4) as usize
                    ],
                    w: n(1).clamp(1, 40) as usize,
                    sh: 0,
                    x: 0,
                    y: 0,
                    bl: false,
                }
            }
            objs::OLED => {
                let l = self.log("oled", 0x3c, 0, 0);
                Obj::Oled {
                    log: l,
                    w: if a.is_empty() { 128 } else { n(0) as i32 },
                    h: if a.len() < 2 { 64 } else { n(1) as i32 },
                    ops: vec![],
                    x: 0,
                    y: 0,
                    s: 1,
                    c: true,
                    inv: false,
                }
            }
            objs::NEO => {
                let p = self.pin(&a[1])?;
                let l = self.log("neo", 0, p, 0);
                Obj::Neo { log: l, p, a: vec![0; n(0).clamp(0, 300) as usize], b: 255 }
            }
            objs::DHT => Obj::Dht { p: self.pin(&a[0])? },
            objs::STEPPER => {
                if a.len() != 5 {
                    return self.err(t(
                        "Stepper necesita 4 pines: Stepper(pasos, p1, p2, p3, p4)",
                        "Stepper needs 4 pins: Stepper(steps, p1, p2, p3, p4)",
                    ));
                }
                let p: Vec<u16> = a[1..].iter().map(|v| self.pin(v)).collect::<R<_>>()?;
                for g in &p {
                    self.set_mode(*g, 1)?
                }
                let s = n(0).max(1) as f64;
                Obj::Stepper { p, n: s, w: 1.0 / s, k: 0 }
            }
            objs::KEYPAD => Obj::Keypad {
                m: n(0) as usize,
                r: self.ptrs(&a[1], n(3))?,
                c: self.ptrs(&a[2], n(4))?,
                last: 0,
                t: -1.0,
                init: false,
            },
            objs::EEPROM => Obj::Eeprom,
            objs::WIRE => Obj::Wire { to: 0, buf: vec![], got: Default::default() },
            objs::SPI => Obj::Spi,
            objs::ACCEL => {
                let mode = n(0);
                let k = match mode {
                    1 | 2 => 2,
                    4 | 8 => 4,
                    _ => {
                        return self.err(t(
                            "AccelStepper acepta DRIVER, FULL2WIRE, FULL4WIRE o HALF4WIRE",
                            "AccelStepper takes DRIVER, FULL2WIRE, FULL4WIRE or HALF4WIRE",
                        ))
                    }
                };
                if a.len() < k + 1 {
                    return self.err(t("AccelStepper necesita sus pines", "AccelStepper needs its pins"));
                }
                let p: Vec<u16> = a[1..=k].iter().map(|v| self.pin(v)).collect::<R<_>>()?;
                for g in &p {
                    self.set_mode(*g, 1)?
                }
                Obj::Accel { mode, p, pos: 0, tgt: 0, v: 0.0, vmax: 1.0, a: 1.0, next: 0.0 }
            }
            _ => Obj::Serial,
        })
    }
    fn lcd_out(&mut self, g: u16, v: bool) -> R<()> {
        self.wr(g, v)?;
        self.advance(3e-6)
    }
    fn lcd_send(&mut self, rs: u16, en: u16, d: [u16; 4], b: u8, data: bool) -> R<()> {
        self.lcd_out(rs, data)?;
        for h in [b >> 4, b & 15] {
            self.lcd_nib(en, d, h)?
        }
        if !data && b < 4 {
            self.advance(1.6e-3)?
        }
        Ok(())
    }
    fn lcd_nib(&mut self, en: u16, d: [u16; 4], h: u8) -> R<()> {
        for (i, g) in d.iter().enumerate() {
            self.lcd_out(*g, h >> i & 1 == 1)?
        }
        self.lcd_out(en, true)?;
        self.lcd_out(en, false)?;
        self.advance(40e-6)
    }
    fn method(&mut self, c: objs::Class, m: &str, i: usize, a: Vec<Val>) -> R<Val> {
        let mut o = std::mem::replace(&mut self.objs[i], Obj::Spi);
        if matches!(o, Obj::Serial) && c == objs::SERIAL {
            match m {
                "begin" => self.talk.0 = true,
                "print" | "println" | "write" | "printf" if self.talk.1 == 0 => self.talk.1 = self.line,
                _ => {}
            }
        }
        self.lib = !matches!(o, Obj::Serial);
        let r = self.method2(c, m, &mut o, a);
        self.lib = false;
        self.objs[i] = o;
        r
    }
    fn method2(&mut self, _c: objs::Class, m: &str, o: &mut Obj, a: Vec<Val>) -> R<Val> {
        let us = 1e-6;
        let z = Val::I(0);
        let n = |i: usize| a.get(i).map_or(0, int);
        let k = |i: usize| n(i) as i32;
        let f = |i: usize| a.get(i).map_or(0.0, num);
        // anything that prints: turn it into text first
        let text: Option<String> = match m {
            "print" | "println" => {
                let mut s = match a.first() {
                    Some(v) => self.cstr(v)?,
                    None => String::new(),
                };
                if m == "println" {
                    s.push('\n')
                }
                Some(s)
            }
            "write" if matches!(o, Obj::Serial | Obj::Lcd { .. } | Obj::LcdI2c { .. } | Obj::Oled { .. }) => {
                Some(match &a[0] {
                    Val::I(c) => (*c as u8 as char).to_string(),
                    Val::P(p) if a.len() > 1 => (0..n(1).max(0) as usize)
                        .map(|i| Ok(self.byte(p + i)? as char))
                        .collect::<R<String>>()?,
                    v => {
                        let s = self.cstr(v)?;
                        if a.len() > 1 {
                            s.chars().take(n(1).max(0) as usize).collect()
                        } else {
                            s
                        }
                    }
                })
            }
            "printf" => {
                let s = self.cstr(&a[0])?;
                Some(self.cformat(&s, &a[1..])?)
            }
            _ => None,
        };
        match o {
            Obj::Serial => {
                if let Some(s) = text {
                    self.tick(20.0 * us)?;
                    self.say(&s);
                    return Ok(Val::I(s.len() as i64));
                }
                let rx = &self.q.rx;
                let ready = |vm: &Self| rx[vm.rx..].iter().take_while(|x| x.0 <= vm.now).count();
                match m {
                    "available" => {
                        self.tick(us)?;
                        self.out.reads += 0;
                        return Ok(Val::I(ready(self) as i64));
                    }
                    "read" | "peek" => {
                        self.tick(us)?;
                        if ready(self) == 0 {
                            return Ok(Val::I(-1));
                        }
                        let c = rx[self.rx].1;
                        if m == "read" {
                            self.rx += 1
                        }
                        return Ok(Val::I(c as i64));
                    }
                    "availableForWrite" => return Ok(Val::I(63)),
                    "setTimeout" => self.wait = f(0).max(0.0) * 1e-3,
                    "readString" | "readStringUntil" | "parseInt" | "parseFloat" | "readBytes"
                    | "readBytesUntil" => {
                        let stop = if m.ends_with("Until") { Some(n(0) as u8) } else { None };
                        let at = (m == "readBytesUntil") as usize;
                        let most =
                            if m.starts_with("readBytes") { n(at + 1).max(0) as usize } else { usize::MAX };
                        let mut b = vec![];
                        let mut idle = self.now + self.wait;
                        while b.len() < most {
                            if ready(self) > 0 {
                                let c = rx[self.rx].1;
                                if m.starts_with("parse") {
                                    let good = c.is_ascii_digit()
                                        || (c == b'-' && b.is_empty())
                                        || (c == b'.' && m == "parseFloat");
                                    if !good && !b.is_empty() {
                                        break;
                                    }
                                    self.rx += 1;
                                    if good {
                                        b.push(c)
                                    }
                                } else {
                                    self.rx += 1;
                                    if Some(c) == stop {
                                        break;
                                    }
                                    b.push(c)
                                }
                                idle = self.now + self.wait
                            } else if self.now > idle {
                                break;
                            } else {
                                self.advance(200.0 * us)?
                            }
                        }
                        if most != usize::MAX {
                            for (i, c) in b.iter().enumerate() {
                                self.set(n(at) as usize + i, Ck::I(1, false), Val::I(*c as i64))?
                            }
                            return Ok(Val::I(b.len() as i64));
                        }
                        let s = String::from_utf8_lossy(&b).into_owned();
                        return Ok(match m {
                            "parseInt" => Val::I(lead(&s) as i64),
                            "parseFloat" => Val::F(lead(&s)),
                            _ => Val::S(s.into()),
                        });
                    }
                    _ => {}
                }
            }
            Obj::Servo { p, us: w } => {
                self.tick(6.0 * us)?;
                match m {
                    "attach" => {
                        let g = self.pin(&a[0])?;
                        self.free(g)?;
                        *p = g as i32;
                        self.mode[g as usize] = 1;
                        if self.chip.in_only.contains(&g) {
                            return self
                                .err(t("Ese pin solo puede ser entrada", "That pin can only be an input"));
                        }
                        self.put(g, Drive::Servo(*w))?;
                        return Ok(Val::I(g as i64));
                    }
                    "write" | "writeMicroseconds" => {
                        let v = f(0);
                        *w = (if m == "write" && v < 200.0 {
                            544.0 + v.clamp(0.0, 180.0) / 180.0 * 1856.0
                        } else {
                            v.clamp(544.0, 2400.0)
                        })
                        .round();
                        if *p >= 0 {
                            self.put(*p as u16, Drive::Servo(*w))?
                        }
                    }
                    "read" => return Ok(Val::I(((*w - 544.0) / 1856.0 * 180.0).round() as i64)),
                    "readMicroseconds" => return Ok(Val::I(*w as i64)),
                    "attached" => return Ok(Val::I((*p >= 0) as i64)),
                    "detach" => {
                        if *p >= 0 {
                            self.put(*p as u16, Drive::Low)?
                        }
                        *p = -1
                    }
                    _ => {}
                }
            }
            Obj::Lcd { rs, en, rw, d, dc } => {
                let (rs, en, d) = (*rs, *en, *d);
                if let Some(s) = text {
                    for ch in s.chars() {
                        if ch != '\n' && ch != '\r' {
                            self.lcd_send(rs, en, d, if ch == '°' { 0xdf } else { ch as u32 as u8 }, true)?
                        }
                    }
                    return Ok(Val::I(s.len() as i64));
                }
                let mut ctl = |b: u8, on: bool| {
                    if on {
                        *dc |= b
                    } else {
                        *dc &= !b
                    }
                    8 | *dc
                };
                let cmd = match m {
                    "begin" => {
                        for g in [rs, en].into_iter().chain(d) {
                            self.set_mode(g, 1)?
                        }
                        if *rw >= 0 {
                            self.set_mode(*rw as u16, 1)?;
                            self.wr(*rw as u16, false)?
                        }
                        self.advance(0.04)?;
                        self.lcd_out(rs, false)?;
                        for h in [3, 3, 3, 2] {
                            self.lcd_nib(en, d, h)?;
                            self.advance(1e-3)?
                        }
                        for b in [0x28, 0x0c, 1, 6] {
                            self.lcd_send(rs, en, d, b, false)?
                        }
                        *dc = 4;
                        return Ok(z);
                    }
                    "clear" => 1,
                    "home" => 2,
                    "setCursor" => 0x80 | ([0u8, 0x40, 0x14, 0x54][(n(1) & 3) as usize] + (n(0) & 63) as u8),
                    "display" => ctl(4, true),
                    "noDisplay" => ctl(4, false),
                    "cursor" => ctl(2, true),
                    "noCursor" => ctl(2, false),
                    "blink" => ctl(1, true),
                    "noBlink" => ctl(1, false),
                    "scrollDisplayLeft" => 0x18,
                    "scrollDisplayRight" => 0x1c,
                    "autoscroll" => 7,
                    "noAutoscroll" | "leftToRight" => 6,
                    "rightToLeft" => 4,
                    _ => return Ok(z),
                };
                self.lcd_send(rs, en, d, cmd, false)?
            }
            Obj::LcdI2c { log, g, x, y, bl, w, sh } => {
                if let Some(s) = &text {
                    for ch in s.chars() {
                        if ch == '\n' || ch == '\r' {
                            continue;
                        }
                        if let Some(q) = g.get_mut(*y as usize).and_then(|r| r.get_mut(*x as usize)) {
                            *q = ch
                        }
                        *x += 1
                    }
                } else {
                    match m {
                        "backlight" => *bl = true,
                        "noBacklight" => *bl = false,
                        "setBacklight" => *bl = n(0) != 0,
                        "clear" => {
                            for r in g.iter_mut() {
                                r.fill(' ')
                            }
                            *sh = 0;
                            *x = 0;
                            *y = 0
                        }
                        "scrollDisplayLeft" => *sh += 1,
                        "scrollDisplayRight" => *sh -= 1,
                        "home" => {
                            *sh = 0;
                            *x = 0;
                            *y = 0
                        }
                        "setCursor" => {
                            *x = n(0);
                            *y = n(1);
                            self.tick(100.0 * us)?;
                            return Ok(z);
                        }
                        "init" | "begin" => {}
                        _ => return Ok(z),
                    }
                }
                self.advance(500.0 * us)?;
                let (sd, sc) = (self.sda, self.scl);
                let q = &mut self.out.logs[*log];
                q.a = sd;
                q.b = sc;
                let seen = |r: &Vec<char>| {
                    (0..*w).map(|i| r[(i as i64 + *sh).rem_euclid(r.len() as i64) as usize]).collect()
                };
                let fr = Frame::Text(g.iter().map(seen).collect(), *bl);
                self.frame(*log, fr)
            }
            Obj::Oled { log, w, h, ops, x, y, s, c, inv } => {
                let (cw, ch) = (6 * *s, 8 * *s);
                let col = |i: usize| n(i) != 0;
                if let Some(q) = text {
                    for e in q.chars() {
                        if e == '\n' {
                            *x = 0;
                            *y += ch;
                            continue;
                        }
                        if e == '\r' {
                            continue;
                        }
                        if *x + cw > *w {
                            *x = 0;
                            *y += ch
                        }
                        if e != ' ' && ops.len() < 1500 {
                            ops.push(Dr::Txt(*x, *y, *s, e.to_string(), *c))
                        }
                        *x += cw
                    }
                    self.tick(30.0 * us)?;
                    return Ok(z);
                }
                let mut add = |d: Dr| {
                    if ops.len() < 1500 {
                        ops.push(d)
                    }
                };
                match m {
                    "begin" => {
                        let adr = if a.len() > 1 { n(1) } else { 0x3c };
                        let (sd, sc) = (self.sda, self.scl);
                        let q = &mut self.out.logs[*log];
                        q.addr = adr;
                        q.a = sd;
                        q.b = sc;
                        self.advance(1e-3)?;
                        return Ok(Val::I(1));
                    }
                    "display" => {
                        self.advance(0.012)?;
                        let mut v = ops.clone();
                        if *inv {
                            for d in &mut v {
                                match d {
                                    Dr::Txt(.., c) | Dr::Line(.., c) | Dr::Rect(.., c) | Dr::Circ(.., c) => {
                                        *c = !*c
                                    }
                                }
                            }
                            v.insert(0, Dr::Rect(0, 0, *w, *h, true, true))
                        }
                        let fr = Frame::Oled(v);
                        self.frame(*log, fr);
                        return Ok(z);
                    }
                    "clearDisplay" => ops.clear(),
                    "fillScreen" => {
                        ops.clear();
                        if n(0) != 0 {
                            ops.push(Dr::Rect(0, 0, *w, *h, true, true))
                        }
                    }
                    "setCursor" => {
                        *x = k(0);
                        *y = k(1)
                    }
                    "setTextSize" => *s = k(0).clamp(1, 8),
                    "setTextColor" => *c = n(0) != 0,
                    "width" => return Ok(Val::I(*w as i64)),
                    "height" => return Ok(Val::I(*h as i64)),
                    "getCursorX" => return Ok(Val::I(*x as i64)),
                    "getCursorY" => return Ok(Val::I(*y as i64)),
                    "drawPixel" => add(Dr::Rect(k(0), k(1), 1, 1, true, col(2))),
                    "drawLine" => add(Dr::Line(k(0), k(1), k(2), k(3), col(4))),
                    "drawFastHLine" => add(Dr::Rect(k(0), k(1), k(2), 1, true, col(3))),
                    "drawFastVLine" => add(Dr::Rect(k(0), k(1), 1, k(2), true, col(3))),
                    "drawRect" => add(Dr::Rect(k(0), k(1), k(2), k(3), false, col(4))),
                    "fillRect" => add(Dr::Rect(k(0), k(1), k(2), k(3), true, col(4))),
                    "drawRoundRect" => add(Dr::Rect(k(0), k(1), k(2), k(3), false, col(5))),
                    "fillRoundRect" => add(Dr::Rect(k(0), k(1), k(2), k(3), true, col(5))),
                    "drawCircle" => add(Dr::Circ(k(0), k(1), k(2), false, col(3))),
                    "fillCircle" => add(Dr::Circ(k(0), k(1), k(2), true, col(3))),
                    "invertDisplay" => *inv = n(0) != 0,
                    "drawBitmap" => {
                        // one bit per pixel, each row in whole bytes; joined pixels make one stroke
                        let (bw, bh) = (k(3).clamp(0, 256), k(4).clamp(0, 256));
                        if a.len() > 6 {
                            add(Dr::Rect(k(0), k(1), bw, bh, true, col(6)))
                        }
                        for j in 0..bh {
                            let mut from = None;
                            for i in 0..=bw {
                                let at = n(2) as usize + (j * ((bw + 7) / 8) + i / 8) as usize;
                                let on = i < bw && self.byte(at)? >> (7 - i % 8) & 1 == 1;
                                match (on, from) {
                                    (true, None) => from = Some(i),
                                    (false, Some(q)) => {
                                        add(Dr::Rect(k(0) + q, k(1) + j, i - q, 1, true, col(5)));
                                        from = None
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    "fillTriangle" => {
                        let p = [(k(0), k(1)), (k(2), k(3)), (k(4), k(5))];
                        let (lo, hi) =
                            (p.iter().map(|q| q.1).min().unwrap(), p.iter().map(|q| q.1).max().unwrap());
                        for y in lo.max(0)..=hi.min(*h) {
                            let mut xs = vec![];
                            for i in 0..3 {
                                let (a, b) = (p[i], p[(i + 1) % 3]);
                                if a.1 == b.1 {
                                    if a.1 == y {
                                        xs.extend([a.0, b.0])
                                    }
                                } else if (a.1.min(b.1)..=a.1.max(b.1)).contains(&y) {
                                    xs.push(a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
                                }
                            }
                            if let (Some(l), Some(r)) = (xs.iter().min(), xs.iter().max()) {
                                add(Dr::Rect(*l, y, r - l + 1, 1, true, col(6)))
                            }
                        }
                    }
                    "drawTriangle" => {
                        add(Dr::Line(k(0), k(1), k(2), k(3), col(6)));
                        add(Dr::Line(k(2), k(3), k(4), k(5), col(6)));
                        add(Dr::Line(k(4), k(5), k(0), k(1), col(6)))
                    }
                    _ => {}
                }
                self.tick(20.0 * us)?
            }
            Obj::Neo { log, p, a: px, b } => {
                let rgb = |r: i64, g: i64, b: i64| ((r & 255) << 16 | (g & 255) << 8 | (b & 255)) as u32;
                match m {
                    "begin" => {
                        let g = *p;
                        self.set_mode(g, 1)?
                    }
                    "show" => {
                        let d = px.len() as f64 * 30e-6 + 5e-5;
                        let q = *b;
                        let fr = Frame::Leds(
                            px.iter()
                                .map(|c| {
                                    let s = |v: u32| (v & 255) * q / 255;
                                    s(c >> 16) << 16 | s(c >> 8) << 8 | s(*c)
                                })
                                .collect(),
                        );
                        self.frame(*log, fr);
                        self.advance(d)?
                    }
                    "setPixelColor" => {
                        let v = if a.len() > 2 { rgb(n(1), n(2), n(3)) } else { n(1) as u32 & 0xffffff };
                        if let Some(q) = px.get_mut(n(0).max(0) as usize) {
                            *q = v
                        }
                        self.tick(2.0 * us)?
                    }
                    "getPixelColor" => {
                        return Ok(Val::I(px.get(n(0).max(0) as usize).copied().unwrap_or(0) as i64))
                    }
                    "setBrightness" => *b = n(0) as u32 & 255,
                    "clear" => px.fill(0),
                    "numPixels" => return Ok(Val::I(px.len() as i64)),
                    "Color" => return Ok(Val::I(rgb(n(0), n(1), n(2)) as i64)),
                    "gamma32" => return Ok(a[0].clone()),
                    "updateLength" => px.resize(n(0).clamp(0, 300) as usize, 0),
                    "fill" => {
                        let s = n(1).max(0) as usize;
                        let e = if a.len() > 2 && n(2) > 0 { s + n(2) as usize } else { px.len() };
                        let l = px.len();
                        for q in &mut px[s.min(l)..e.min(l)] {
                            *q = n(0) as u32
                        }
                    }
                    "ColorHSV" => {
                        let s = if a.len() > 1 { f(1) / 255.0 } else { 1.0 };
                        let v = if a.len() > 2 { f(2) } else { 255.0 };
                        let h = n(0).rem_euclid(65536) as f64 / 65536.0 * 6.0;
                        let q = |j: f64| {
                            let k = (j + h) % 6.0;
                            (v * (1.0 - s * k.min(4.0 - k).clamp(0.0, 1.0))).round() as i64
                        };
                        return Ok(Val::I(rgb(q(5.0), q(3.0), q(1.0)) as i64));
                    }
                    _ => {}
                }
            }
            Obj::Dht { p } => match m {
                "readTemperature" | "readHumidity" => {
                    self.advance(0.005)?;
                    let g = *p;
                    let d = self.q.devs.iter().find_map(|d| {
                        if let Dev::Dht { pin, t, h } = d {
                            if *pin == g {
                                Some((*t, *h))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    });
                    return Ok(Val::F(match d {
                        None => f64::NAN,
                        Some((t, h)) => {
                            if m == "readHumidity" {
                                h
                            } else if n(0) != 0 {
                                t * 1.8 + 32.0
                            } else {
                                t
                            }
                        }
                    }));
                }
                "computeHeatIndex" => return Ok(Val::F(heat(f(0), f(1), a.len() < 3 || n(2) != 0))),
                _ => {}
            },
            Obj::Stepper { p, n: st, w, k } => match m {
                "setSpeed" => *w = 60.0 / *st / f(0).abs().max(0.01),
                "step" => {
                    const SQ: [[u8; 4]; 4] = [[1, 0, 1, 0], [0, 1, 1, 0], [0, 1, 0, 1], [1, 0, 0, 1]];
                    let c = n(0);
                    for _ in 0..c.abs() {
                        *k += c.signum();
                        let s = SQ[k.rem_euclid(4) as usize];
                        for (g, v) in p.iter().zip(s) {
                            self.wr(*g, v == 1)?
                        }
                        self.advance(*w)?
                    }
                }
                _ => {}
            },
            Obj::Keypad { m: map, r, c, last, t, init } => {
                if m == "isPressed" {
                    return Ok(Val::I((*last != 0 && *last == n(0) & 255) as i64));
                }
                if m == "getKey" || m == "waitForKey" {
                    loop {
                        self.tick(2.0 * us)?;
                        if self.now - *t >= 0.01 {
                            *t = self.now;
                            if !*init {
                                *init = true;
                                for g in r.iter() {
                                    self.set_mode(*g, 2)?
                                }
                                for g in c.iter() {
                                    self.set_mode(*g, 0)?
                                }
                            }
                            let mut key = 0;
                            for (j, g) in c.iter().enumerate() {
                                self.lvl[*g as usize] = false;
                                self.set_mode(*g, 1)?;
                                self.advance(6.0 * us)?;
                                for (i, q) in r.iter().enumerate() {
                                    if !self.rd(*q) {
                                        key = self.byte(*map + i * c.len() + j)? as i64
                                    }
                                }
                                self.set_mode(*g, 0)?;
                                self.advance(2.0 * us)?
                            }
                            let new = key != 0 && key != *last;
                            *last = key;
                            if new {
                                return Ok(Val::I(key));
                            }
                        }
                        if m == "getKey" {
                            return Ok(z);
                        }
                        self.advance(0.01)?
                    }
                }
            }
            Obj::Eeprom => match m {
                "read" => return self.load(&Lv::E(n(0)), Ck::B),
                "write" | "update" => self.save(Lv::E(n(0)), Ck::B, Val::I(n(1)))?,
                "length" => return Ok(Val::I(1024)),
                "put" => {
                    for i in 0..n(2) {
                        let v = self.byte((n(1) + i) as usize)?;
                        self.ee.insert(n(0) + i, v);
                    }
                }
                "get" => {
                    for i in 0..n(2) {
                        let v = self.load(&Lv::E(n(0) + i), Ck::B)?;
                        self.set((n(1) + i) as usize, Ck::I(1, false), v)?
                    }
                }
                "begin" | "commit" => return Ok(Val::I(1)),
                _ => {}
            },
            Obj::Wire { to, buf, got } => match m {
                "begin" => {
                    if a.len() > 1 {
                        self.sda = self.pin(&a[0])?;
                        self.scl = self.pin(&a[1])?
                    }
                    return Ok(Val::I(1));
                }
                "setSDA" => self.sda = self.pin(&a[0])?,
                "setSCL" => self.scl = self.pin(&a[0])?,
                "available" => return Ok(Val::I(got.len() as i64)),
                "read" => return Ok(Val::I(got.pop_front().map_or(-1, |b| b as i64))),
                "beginTransmission" => {
                    *to = n(0);
                    buf.clear()
                }
                "write" => {
                    // a buffer and its length, or one byte
                    let mut many = vec![n(0) as u8];
                    if let (Some(Val::P(p)), true) = (a.first(), a.len() > 1) {
                        let end = p.saturating_add(n(1).max(0) as usize).min(self.mem.len());
                        many = self.mem.get(*p..end).map_or(vec![], |m| m.to_vec())
                    }
                    self.tick(25.0 * us * many.len() as f64)?;
                    let k = many.len() as i64;
                    buf.extend(many);
                    return Ok(Val::I(k));
                }
                "endTransmission" => {
                    self.tick(100.0 * us)?;
                    self.i2c_put(*to, buf);
                    buf.clear();
                    return Ok(Val::I(if self.i2c_ok(*to) { 0 } else { 2 }));
                }
                "requestFrom" => {
                    let k = n(1).clamp(0, 128);
                    self.tick((50 + 25 * k) as f64 * us)?;
                    *got = self.i2c_get(n(0), k as usize).unwrap_or_default().into();
                    return Ok(Val::I(got.len() as i64));
                }
                _ => {}
            },
            Obj::Spi => {
                if m == "transfer" {
                    self.tick(us)?;
                    return Ok(z);
                }
            }
            Obj::Accel { mode, p, pos, tgt, v, vmax, a: ac, next } => {
                let mut go = false;
                match m {
                    "setMaxSpeed" => *vmax = f(0).abs().max(0.01),
                    "setAcceleration" => *ac = f(0).abs().max(0.01),
                    "setSpeed" => *v = f(0).clamp(-*vmax, *vmax),
                    "moveTo" => *tgt = n(0),
                    "move" => *tgt = *pos + n(0),
                    "distanceToGo" => return Ok(Val::I(*tgt - *pos)),
                    "currentPosition" => return Ok(Val::I(*pos)),
                    "targetPosition" => return Ok(Val::I(*tgt)),
                    "setCurrentPosition" => {
                        *pos = n(0);
                        *tgt = n(0);
                        *v = 0.0
                    }
                    "stop" => {
                        let s = (*v * *v / (2.0 * *ac)).ceil() as i64;
                        *tgt = *pos + if *v < 0.0 { -s } else { s }
                    }
                    "speed" => return Ok(Val::F(*v)),
                    "isRunning" => return Ok(Val::I((*tgt != *pos) as i64)),
                    "run" | "runSpeed" | "runToPosition" => go = true,
                    "runToNewPosition" => {
                        *tgt = n(0);
                        go = true
                    }
                    "disableOutputs" => {
                        for g in p.iter() {
                            self.wr(*g, false)?
                        }
                    }
                    _ => {}
                }
                if go {
                    let all = m.starts_with("runTo");
                    loop {
                        self.tick(2.0 * us)?;
                        let dist = *tgt - *pos;
                        if m != "runSpeed" && dist == 0 {
                            *v = 0.0;
                            return Ok(z);
                        }
                        if m == "runSpeed" && *v == 0.0 {
                            return Ok(z);
                        }
                        if self.now < *next {
                            if !all {
                                return Ok(Val::I(1));
                            }
                            let d = *next - self.now;
                            self.advance(d)?;
                        }
                        let dir = if m == "runSpeed" { v.signum() } else { (dist as f64).signum() };
                        if m != "runSpeed" {
                            let brake = (2.0 * *ac * dist.abs() as f64).sqrt();
                            let sp = if *v * dir < 0.0 { 0.0 } else { v.abs() };
                            *v = dir * (sp * sp + 2.0 * *ac).sqrt().min(*vmax).min(brake).max(1.0)
                        }
                        *pos += dir as i64;
                        let q = *pos;
                        match *mode {
                            1 => {
                                self.wr(p[1], dir > 0.0)?;
                                self.advance(2.0 * us)?;
                                self.wr(p[0], true)?;
                                self.advance(3.0 * us)?;
                                self.wr(p[0], false)?
                            }
                            md => {
                                const H: [[u8; 4]; 8] = [
                                    [1, 0, 0, 0],
                                    [1, 0, 1, 0],
                                    [0, 0, 1, 0],
                                    [0, 1, 1, 0],
                                    [0, 1, 0, 0],
                                    [0, 1, 0, 1],
                                    [0, 0, 0, 1],
                                    [1, 0, 0, 1],
                                ];
                                const F: [[u8; 4]; 4] =
                                    [[1, 0, 1, 0], [0, 1, 1, 0], [0, 1, 0, 1], [1, 0, 0, 1]];
                                let s = if md == 8 {
                                    H[q.rem_euclid(8) as usize]
                                } else {
                                    F[q.rem_euclid(4) as usize]
                                };
                                for (g, x) in p.iter().zip(s) {
                                    self.wr(*g, x == 1)?
                                }
                            }
                        }
                        *next = self.now + 1.0 / v.abs();
                        if !all {
                            return Ok(Val::I(1));
                        }
                    }
                }
            }
        }
        Ok(z)
    }
}
/// Number at the start of a text, like atof.
fn lead(s: &str) -> f64 {
    let s = s.trim_start();
    let mut e = 0;
    let mut dot = false;
    for (i, c) in s.char_indices() {
        if c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+')) {
            e = i + 1
        } else if c == '.' && !dot {
            dot = true;
            e = i + 1
        } else {
            break;
        }
    }
    s[..e].parse().unwrap_or(0.0)
}

/// A PIC runs at the crystal its program declares in `_XTAL_FREQ`; the other chips, at their usual clock.
fn clock(c: &Chip, code: &str) -> f64 {
    let asked = || {
        let l = code.lines().map(str::trim).find(|l| l.starts_with("#define") && l.contains("_XTAL_FREQ"))?;
        let n: String = l
            .split_once("_XTAL_FREQ")?
            .1
            .trim_start_matches([' ', '\t', '('])
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        n.parse::<f64>().ok().map(|f| f / 1e6).filter(|f| (0.03..=64.0).contains(f))
    };
    (c.core == "pic").then(asked).flatten().unwrap_or(c.mhz)
}
