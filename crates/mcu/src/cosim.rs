//! Programs and ngspice take turns until the pins stop changing. This is a state machine: the caller runs
//! each deck however it can (a web worker, a Node process) and feeds the result back.
use crate::vm::{run, Input, Output};
use cs_core::{
    check,
    compile::*,
    doc::*,
    parts::{self, Events},
    res::*,
    util::{fmt, t},
};
use std::{collections::HashMap, rc::Rc};
pub const MAX_PASS: usize = 8;
pub enum Step {
    Run(String),
    Done(Box<Outcome>),
}
#[derive(Default)]
pub struct Outcome {
    pub res: Option<Res>,
    pub err: String,
    pub log: Vec<String>,
    pub issues: Vec<check::Issue>,
    pub chips: HashMap<String, Output>,
    pub note: String,
    pub passes: usize,
    pub ms: f64,
    pub settled: bool,
    pub netlist: String,
    /// What each program was given in the last pass, to run it again and record it.
    pub asks: HashMap<String, Input>,
}
#[derive(Clone, PartialEq, Default)]
struct Power {
    boot: f64,
    off: Option<f64>,
    why: String,
    peak: f64,
}
pub struct Cosim {
    pub doc: Doc,
    kind: Kind,
    end: Option<f64>,
    ev: Events,
    rx: HashMap<String, Vec<(f64, u8)>>,
    job: Job,
    outs: HashMap<String, Output>,
    used: HashMap<String, Power>,
    pass: usize,
    ms: f64,
    prev: Option<(V, HashMap<String, V>)>,
    reads: usize,
    asks: HashMap<String, Input>,
}
impl Cosim {
    pub fn new(
        doc: Doc,
        kind: Kind,
        end: Option<f64>,
        ev: Events,
        rx: HashMap<String, Vec<(f64, u8)>>,
    ) -> Cosim {
        Cosim {
            doc,
            kind,
            end,
            ev,
            rx,
            job: Job::default(),
            outs: HashMap::new(),
            used: HashMap::new(),
            pass: 0,
            ms: 0.0,
            prev: None,
            reads: 0,
            asks: HashMap::new(),
        }
    }
    fn deck(&mut self) {
        let pins: Pins = self.outs.iter().map(|(k, o)| (k.clone(), o.pins.clone())).collect();
        self.job =
            compile(&self.doc, &Run { kind: self.kind.clone(), end: self.end, ev: &self.ev, pins: &pins })
    }
    pub fn start(&mut self) -> Step {
        self.deck();
        if self.job.empty {
            return Step::Done(Box::new(Outcome { settled: true, ..Default::default() }));
        }
        if !self.job.chips.is_empty() && self.kind == Kind::Tran {
            self.programs();
            self.deck()
        }
        self.pass = 1;
        Step::Run(self.job.netlist.clone())
    }
    fn vec(&self, net: &str) -> Option<V> {
        if net == "0" {
            return None;
        }
        self.prev.as_ref()?.1.get(&format!("v({net})")).cloned()
    }
    fn power(&self, c: &ChipCtx) -> Power {
        let Some((t, _)) = &self.prev else { return Power::default() };
        let ch = parts::get(&c.ty).and_then(|d| d.chip.clone()).unwrap();
        let (vp, vg) = (self.vec(&c.vcc), self.vec(&c.gnd));
        let rs: Vec<Option<V>> = c.rst.iter().map(|n| self.vec(n)).collect();
        let at = |v: &Option<V>, i: usize| v.as_ref().map_or(0.0, |v| v[i]);
        let q = |x: f64| (x * 1e5).round() / 1e5;
        let mut p = Power::default();
        let mut on = false;
        for i in 0..t.len() {
            let g = at(&vg, i);
            let v = at(&vp, i) - g;
            let r = rs.iter().map(|r| at(r, i) - g).fold(v, f64::min);
            p.peak = p.peak.max(v);
            if !on {
                if v >= ch.vmin && r > 0.5 * v {
                    on = true;
                    p.boot = if i > 0 { q(t[i]) } else { 0.0 }
                }
            } else if p.off.is_none() && (v < 0.9 * ch.vmin || r < 0.3 * v) {
                p.off = Some(q(t[i]))
            }
        }
        if !on {
            p.why = if p.peak < ch.vmin {
                format!(
                    "{} {}, {} {}",
                    cs_core::util::t("no tiene alimentación: recibe", "has no power: it gets"),
                    fmt(p.peak, "V"),
                    cs_core::util::t("y necesita al menos", "and needs at least"),
                    fmt(ch.vmin, "V")
                )
            } else {
                cs_core::util::t(
                    "está detenido: su pin de reset está en bajo",
                    "is stopped: its reset pin is held low",
                )
                .into()
            };
            p.peak = q(p.peak)
        } else {
            p.peak = (p.peak * 100.0).round() / 100.0
        }
        p
    }
    fn programs(&mut self) {
        let mut next = HashMap::new();
        self.reads = 0;
        self.used.clear();
        for c in &self.job.chips {
            let ch = parts::get(&c.ty).and_then(|d| d.chip.clone()).unwrap();
            let pw = self.power(c);
            let g = self.vec(&c.gnd);
            let rel = |v: Option<V>| -> Option<V> {
                match (&v, &g) {
                    (Some(_), None) => v,
                    (None, Some(g)) => Some(Rc::new(g.iter().map(|x| -x).collect())),
                    (Some(a), Some(g)) => Some(Rc::new(a.iter().zip(g.iter()).map(|(a, b)| a - b).collect())),
                    _ => None,
                }
            };
            let mut pv = HashMap::new();
            let mut grounded = vec![];
            for (io, net) in &c.nets {
                if net == &c.gnd {
                    grounded.push(*io)
                } else if let Some(v) = rel(self.vec(net)) {
                    pv.insert(*io, v);
                }
            }
            let q = Input {
                code: c.code.clone(),
                end: self.job.end,
                boot: pw.boot,
                off: pw.off,
                power: pw.why.clone(),
                t: self.prev.as_ref().map(|p| p.0.clone()),
                pv,
                vdd: rel(self.vec(&c.vcc)),
                grounded,
                devs: c.devs.clone(),
                rx: self.rx.get(&c.id).cloned().unwrap_or_default(),
                i2c: c.periph.iter().map(|p| p.addr).collect(),
                trace: None,
            };
            let o = run(&ch, &q);
            self.reads += o.reads;
            self.asks.insert(c.id.clone(), q);
            next.insert(c.id.clone(), o);
            self.used.insert(c.id.clone(), pw);
        }
        self.outs = next
    }
    pub fn feed(&mut self, raw: Raw) -> Step {
        self.ms += raw.ms;
        let mut out = Outcome {
            log: raw.errors.clone(),
            note: self.job.note.clone(),
            passes: self.pass,
            ms: self.ms,
            netlist: self.job.netlist.clone(),
            settled: true,
            issues: check::wiring(&self.doc, &self.job),
            ..Default::default()
        };
        let tran = self.kind == Kind::Tran;
        let ok = raw.title == self.job.title
            && raw.re.len() > 1
            && !raw.re[0].is_empty()
            && (!tran || (raw.re[0].len() > 1 && *raw.re[0].last().unwrap() >= self.job.end * 0.98));
        if !ok {
            out.err = check::friendly(&raw.errors);
            out.chips = std::mem::take(&mut self.outs);
            out.asks = std::mem::take(&mut self.asks);
            return Step::Done(Box::new(out));
        }
        let mut res = Res::new(raw, if tran { self.job.end } else { f64::MAX });
        if tran && !self.job.chips.is_empty() {
            self.prev = Some((res.t.clone(), res.vec.clone()));
            let same = self.job.chips.iter().all(|c| self.used.get(&c.id) == Some(&self.power(c)))
                || (self.pass > 1
                    && self.job.chips.iter().all(|c| {
                        let (a, b) = (self.used.get(&c.id).cloned().unwrap_or_default(), self.power(c));
                        a.boot == b.boot && a.off == b.off && a.why == b.why
                    }));
            if self.reads > 0 || !same {
                let old: Vec<_> = self
                    .job
                    .chips
                    .iter()
                    .map(|c| self.outs.get(&c.id).map(|o| (o.pins.clone(), o.power.clone())))
                    .collect();
                self.programs();
                let new: Vec<_> = self
                    .job
                    .chips
                    .iter()
                    .map(|c| self.outs.get(&c.id).map(|o| (o.pins.clone(), o.power.clone())))
                    .collect();
                if old != new {
                    if self.pass < MAX_PASS {
                        self.deck();
                        self.pass += 1;
                        return Step::Run(self.job.netlist.clone());
                    }
                    out.settled = false
                }
            }
        }
        res.pin_net = self.job.pin_net.clone();
        res.wire_net = self.job.wire_net.clone();
        if tran {
            res.wire_coef = wire_currents(&self.doc);
            res.finish(&self.doc);
            out.issues.extend(check::after(&self.doc, &res))
        }
        for c in &self.job.chips {
            let Some(o) = self.outs.get(&c.id) else { continue };
            for l in &o.logs {
                if let Some(p) = c.periph.iter().find(|p| {
                    p.kind == l.kind
                        && (l.kind == "neo" && p.a == Some(l.a)
                            || l.kind != "neo" && p.addr == l.addr && p.a == Some(l.a) && p.b == Some(l.b))
                }) {
                    res.frames.insert(p.part.clone(), l.frames.clone());
                } else if tran && !l.frames.is_empty() {
                    out.issues.push(check::Issue {
                        level: check::Level::Warn,
                        id: c.id.clone(),
                        text: format!(
                            "{} {}",
                            t(
                                "su programa usa una pantalla o tira que no está conectada a esos pines:",
                                "its program drives a display or strip that is not wired to those pins:"
                            ),
                            if l.kind == "neo" {
                                ch_name(c, l.a)
                            } else {
                                format!("SDA {}, SCL {}, 0x{:02X}", ch_name(c, l.a), ch_name(c, l.b), l.addr)
                            }
                        ),
                    })
                }
            }
            let mut say =
                |lv, s: String| out.issues.insert(0, check::Issue { level: lv, id: c.id.clone(), text: s });
            if let Some((m, l)) = &o.error {
                say(
                    check::Level::Bad,
                    if *l > 0 {
                        format!("{} {l}: {m}", t("tiene un error en la línea", "has an error on line"))
                    } else {
                        format!("{}: {m}", t("tiene un error en su programa", "has an error in its program"))
                    },
                )
            } else if !o.power.is_empty() {
                say(check::Level::Bad, o.power.clone())
            }
            for (l, n) in &o.notes {
                say(check::Level::Tip, format!("{} {l}: {n}", t("línea", "line")))
            }
        }
        if !out.settled {
            out.issues.push(check::Issue { level: check::Level::Warn, id: String::new(), text: t("El programa y el circuito no se pusieron de acuerdo después de 8 pasadas; el final de la corrida puede ser impreciso.", "Program and circuit did not settle after 8 passes; the end of the run may be off.").into() })
        }
        out.issues.sort_by_key(|i| i.level);
        out.res = Some(res);
        out.chips = std::mem::take(&mut self.outs);
        out.asks = std::mem::take(&mut self.asks);
        Step::Done(Box::new(out))
    }
}
fn ch_name(c: &ChipCtx, g: u16) -> String {
    parts::get(&c.ty).and_then(|d| d.chip.clone()).map_or(String::new(), |x| x.name_of(g))
}
