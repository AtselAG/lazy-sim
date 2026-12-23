//! The part registry. A part is one [`Def`]: its pins, its parameters and a few plain functions
//! (how to draw it, its SPICE lines, its readings). To add a part, write one more `Def` in a family
//! file and list it in that file's `defs()`. See docs/ADDING_PARTS.md.
use crate::{doc::*, pen::*, res::At, util::*};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    rc::Rc,
};
pub mod automation;
pub mod control;
pub mod custom;
pub mod digital;
pub mod ics;
pub mod levels;
pub mod logic;
pub mod micros;
pub mod output;
pub mod passive;
pub mod semis;
pub mod sensors;
pub mod sources;

pub type L2 = (&'static str, &'static str); // Spanish, English
/// Text of an option in a `PK::Select`, which holds both languages in one string.
pub fn both(x: L2) -> String {
    format!("{} / {}", x.0, x.1)
}
#[derive(Clone, Debug)]
pub enum PK {
    Num,
    Text(usize),
    Range(f64, f64),
    Toggle(L2, L2),
    Select(Vec<(String, String)>),
    Code,
    Key,
    Real(&'static [&'static str]),
}
#[derive(Clone, Debug)]
pub struct Param {
    pub k: &'static str,
    pub name: L2,
    pub unit: &'static str,
    pub kind: PK,
    pub def: Value,
}
/// What a trace on the scope shows. Linear in the raw vectors, so it also works on AC results.
#[derive(Clone, Debug, PartialEq)]
pub enum Sig {
    V(usize),
    Vd(usize, usize),
    I(usize),
    Ni(usize),
    X(String),
}
pub type Rows = Vec<(String, String)>;
pub type Traces = Vec<(String, &'static str, Sig)>;
/// Time steps of a parameter that was changed while the simulation was running.
pub type Events = HashMap<String, Vec<(f64, f64)>>;
/// Pin activity of a programmed chip, as produced by cs-mcu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drive {
    In,
    Pull,
    Low,
    High,
    Pwm(f64, f64),
    Servo(f64),
    Tone(f64, f64),
}
pub type Timeline = Vec<(f64, Drive)>;
/// Netlist context handed to each part.
pub struct Net<'a> {
    pub p: &'a Part,
    pub id: String,
    pub n: Vec<String>,
    pub tau: f64,
    pub t_end: f64,
    pub win: f64,
    pub ev: &'a Events,
    pub pins: Option<&'a HashMap<u16, Timeline>>,
    pub models: &'a mut BTreeSet<String>,
    pub out: &'a mut Vec<String>,
    pub idx: usize,
    /// Levels at its pins, set by `levels::emit`.
    pub lev: levels::Levels,
}
impl Net<'_> {
    pub fn l(&mut self, s: String) {
        self.out.push(s)
    }
    pub fn model(&mut self, s: impl Into<String>) {
        self.models.insert(s.into());
    }
    /// Steps of a live parameter, or None when it never changed during this run.
    pub fn steps(&self, k: &str) -> Option<Vec<(f64, f64)>> {
        self.ev.get(&format!("{}.{k}", self.id)).filter(|v| v.len() > 1).cloned()
    }
    /// Resistor between two nodes whose value may follow a live parameter.
    pub fn res(&mut self, tag: &str, a: &str, b: &str, k: &str, f: impl Fn(f64) -> f64) {
        let id = self.id.clone();
        match self.steps(k) {
            None => {
                let r = f(self.p.n(k));
                self.l(format!("r_{id}{tag} {a} {b} {}", e(r.max(1e-3))));
            }
            Some(s) => {
                let g: Vec<_> = s.iter().map(|x| (x.0, 1.0 / f(x.1).max(1e-3))).collect();
                self.l(format!("v_{id}{tag}g g_{id}{tag} 0 {}", pwl(&g, 1.0)));
                self.l(format!("b_{id}{tag} {a} {b} i = (v({a})-v({b}))*v(g_{id}{tag})"));
            }
        }
    }
    /// Contact between two nodes that is closed while f(parameter) is true.
    pub fn contact(&mut self, tag: &str, a: &str, b: &str, k: &str, f: impl Fn(f64) -> bool) {
        let id = self.id.clone();
        match self.steps(k) {
            None => {
                if f(self.p.n(k)) {
                    self.l(format!("r_{id}{tag} {a} {b} 1e-3"))
                }
            }
            Some(s) => {
                let g: Vec<_> = s.iter().map(|x| (x.0, f(x.1) as u8 as f64)).collect();
                self.model(".model swlive sw(vt=0.5 vh=0.05 ron=1e-3 roff=1e12)");
                self.l(format!("v_{id}{tag}g g_{id}{tag} 0 {}", pwl(&g, 1.0)));
                self.l(format!("s_{id}{tag} {a} {b} g_{id}{tag} 0 swlive"));
            }
        }
    }
    /// A source value that follows a live parameter.
    pub fn follow(&self, k: &str, f: impl Fn(f64) -> f64) -> String {
        match self.steps(k) {
            None => format!("dc {}", f(self.p.n(k))),
            Some(s) => pwl(&s.iter().map(|x| (x.0, f(x.1))).collect::<Vec<_>>(), 1.0),
        }
    }
    /// Logic output pin: behavioural level at the part's supply, 50 ohm, with the gate delay as an RC.
    pub fn gate(&mut self, tag: &str, expr: &str, out: &str) {
        self.push_pull(tag, expr, out, &self.lev.vdd.to_string())
    }
    /// The same for a node inside the part, always from 0 to 5 V.
    pub fn cell(&mut self, tag: &str, expr: &str, out: &str) {
        self.push_pull(tag, expr, out, "5")
    }
    /// `high` is the voltage of a 1: a number or an expression.
    pub fn push_pull(&mut self, tag: &str, expr: &str, out: &str, high: &str) {
        let id = &self.id;
        let tau = self.tau * (1.0 + 0.07 * (self.idx % 5) as f64);
        let v = [
            format!("b_{id}{tag} g_{id}{tag} 0 v = {high}*({expr})"),
            format!("r_{id}{tag} g_{id}{tag} {out} 50"),
            format!("c_{id}{tag} {out} 0 {}", e(tau / 50.0)),
        ];
        self.out.extend(v);
    }
}
/// Smooth logic level (0..1) of a node inside a part, which goes from 0 to 5 V. Pins go through `levels`.
pub fn lv(n: &str) -> String {
    format!("(0.5+0.5*tanh((v({n})-2.5)*8))")
}
/// Peripheral data a chip's program can read (sensors with a digital protocol).
#[derive(Clone, Debug, PartialEq)]
pub enum Dev {
    Sonar {
        trig: u16,
        echo: u16,
        d: f64,
    },
    Dht {
        pin: u16,
        t: f64,
        h: f64,
    },
    /// A sensor on the I2C bus: what it measures goes in `v`, in the order its model expects.
    I2c {
        kind: &'static str,
        sda: u16,
        scl: u16,
        addr: i64,
        v: [f64; 7],
    },
}
/// Raw waveforms for parts that decode them after the run (servo, stepper, LCD).
pub struct Post<'a> {
    pub t: &'a [f64],
    pub v: Vec<Rc<Vec<f64>>>,
    pub i: Vec<Rc<Vec<f64>>>,
}
#[derive(Default)]
pub struct PostOut {
    pub vec: Vec<(&'static str, Vec<f64>)>,
    pub frames: Vec<(f64, Frame)>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Frame {
    Text(Vec<String>, bool),
    Oled(Vec<Op>),
    Leds(Vec<u32>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Txt(i32, i32, i32, String, bool),
    Line(i32, i32, i32, i32, bool),
    Rect(i32, i32, i32, i32, bool, bool),
    Circ(i32, i32, i32, bool, bool),
}
pub struct Look<'a> {
    pub p: &'a Part,
    pub at: Option<&'a At<'a>>,
    pub frame: Option<&'a Frame>,
    pub spin: f32,
}
impl Look<'_> {
    pub fn hi(&self, k: usize) -> bool {
        self.at.map_or(false, |a| a.high(k))
    }
}
/// A check rule's finding for one part.
pub struct Fault {
    pub text: String,
    pub hurt: bool,
}

type FDraw = fn(&mut dyn Pen, &Look);
type FNet = fn(&mut Net);
type FInfo = fn(&Part, &At) -> Rows;
type FScope = fn(&Part) -> Traces;
type FLabel = fn(&Part) -> String;
#[derive(Clone)]
pub struct Def {
    pub id: String,
    pub name: (String, String),
    pub pre: &'static str,
    pub pins: Vec<(i32, i32)>,
    pub pn: Vec<String>,
    pub bbox: [f32; 4],
    pub lab: (f32, f32),
    pub params: Vec<Param>,
    pub two: bool,
    pub source: bool,
    pub gnd_ref: bool,
    pub no_sim: bool,
    pub no_label: bool,
    pub plain: bool,
    pub rot0: u8,
    /// (pin a, pin b or usize::MAX for ground) of an ideal voltage source, used to break source loops
    pub vsrc: Option<(usize, usize)>,
    pub toggle: Option<&'static str>,
    pub momentary: bool,
    pub live: &'static [&'static str],
    pub leads: Vec<Vec<f32>>,
    pub body: Option<[f32; 4]>,
    pub ink: Ink,
    pub draw: FDraw,
    pub net: FNet,
    pub info: FInfo,
    pub scope: FScope,
    pub label: FLabel,
    pub live_label: Option<fn(&Part, &At) -> String>,
    pub post: Option<fn(&Part, &Post) -> PostOut>,
    pub check: Option<fn(&Part, &At) -> Vec<Fault>>,
    pub freq: Option<fn(&Part) -> f64>,
    pub cycles: f64,
    pub tmax: Option<fn(&Part) -> f64>,
    pub press: Option<fn(f32, f32) -> Option<String>>,
    pub periph: Option<&'static str>,
    pub bus: Option<fn(&Part, &dyn Fn(usize) -> Option<u16>) -> Option<Dev>>,
    pub chip: Option<Rc<micros::Chip>>,
    /// Set for digital parts: which pins are inputs and where the supply comes from.
    pub logic: Option<levels::Logic>,
    pub custom: Option<Rc<Custom>>,
    pub tags: &'static str,
}
pub fn rows_vip(p: &Part, a: &At, src: bool) -> Rows {
    let _ = p;
    let (v, i) = (a.v(0) - a.v(1), a.i(0));
    vec![
        (t("Voltaje", "Voltage").into(), fmt(v, "V")),
        (t("Corriente", "Current").into(), fmt(i, "A")),
        if src {
            (t("Potencia entregada", "Power out").into(), fmt(-v * i, "W"))
        } else {
            (t("Potencia", "Power").into(), fmt(v * i, "W"))
        },
    ]
}
fn i_vip(p: &Part, a: &At) -> Rows {
    rows_vip(p, a, false)
}
pub fn s_vi(_: &Part) -> Traces {
    vec![
        (t("Voltaje", "Voltage").into(), "V", Sig::Vd(0, 1)),
        (t("Corriente", "Current").into(), "A", Sig::I(0)),
    ]
}
fn no_draw(_: &mut dyn Pen, _: &Look) {}
fn no_net(_: &mut Net) {}
fn no_scope(_: &Part) -> Traces {
    vec![]
}
fn no_label(_: &Part) -> String {
    String::new()
}
impl Def {
    /// Two-terminal part with pins at (-2,0) and (2,0).
    pub fn two(id: &str, es: &str, en: &str, pre: &'static str) -> Def {
        Def {
            id: id.into(),
            name: (es.into(), en.into()),
            pre,
            pins: vec![(-2, 0), (2, 0)],
            pn: vec![],
            bbox: [-2.0, -0.9, 2.0, 0.9],
            lab: (0.0, -1.15),
            params: vec![],
            two: true,
            source: false,
            gnd_ref: false,
            no_sim: false,
            no_label: false,
            plain: false,
            rot0: 0,
            vsrc: None,
            toggle: None,
            momentary: false,
            live: &[],
            leads: vec![],
            body: None,
            ink: Ink::Line,
            draw: no_draw,
            net: no_net,
            info: i_vip,
            scope: s_vi,
            label: no_label,
            live_label: None,
            post: None,
            check: None,
            freq: None,
            cycles: 3.0,
            tmax: None,
            press: None,
            periph: None,
            bus: None,
            chip: None,
            logic: None,
            custom: None,
            tags: "",
        }
    }
    pub fn multi(
        id: &str,
        es: &str,
        en: &str,
        pre: &'static str,
        pins: &[(i32, i32)],
        bbox: [f32; 4],
    ) -> Def {
        let mut d = Def::two(id, es, en, pre);
        d.two = false;
        d.pins = pins.to_vec();
        d.bbox = bbox;
        d.lab = (0.0, bbox[1] - 0.25);
        d.scope = no_scope;
        d.info = |_, _| vec![];
        d
    }
    /// Rectangular part: pins with names, drawn as a labelled box.
    pub fn chip(
        id: &str,
        es: &str,
        en: &str,
        pre: &'static str,
        pins: &[(i32, i32, &str)],
        body: [f32; 4],
    ) -> Def {
        let mut bb = body;
        for p in pins {
            bb = [bb[0].min(p.0 as f32), bb[1].min(p.1 as f32), bb[2].max(p.0 as f32), bb[3].max(p.1 as f32)];
        }
        let mut d = Def::multi(id, es, en, pre, &pins.iter().map(|p| (p.0, p.1)).collect::<Vec<_>>(), bb);
        d.pn = pins.iter().map(|p| p.2.to_string()).collect();
        d.body = Some(body);
        d.leads = pins
            .iter()
            .map(|p| {
                let (x, y) = (p.0 as f32, p.1 as f32);
                vec![x, y, x.clamp(body[0], body[2]), y.clamp(body[1], body[3])]
            })
            .collect();
        d.info = i_pins;
        d.scope = s_pins;
        d
    }
    /// Dual in-line package: left pins top to bottom, right pins top to bottom.
    pub fn dip(id: &str, es: &str, en: &str, left: &[&str], right: &[&str], hw: i32) -> Def {
        let (pins, body) = dip_pins(left, right, hw);
        Def::chip(id, es, en, "U", &pins, body)
    }
    pub fn num(
        mut self,
        k: &'static str,
        es: &'static str,
        en: &'static str,
        unit: &'static str,
        def: &str,
    ) -> Def {
        self.params.push(Param { k, name: (es, en), unit, kind: PK::Num, def: def.into() });
        self
    }
    pub fn par(
        mut self,
        k: &'static str,
        es: &'static str,
        en: &'static str,
        kind: PK,
        def: impl Into<Value>,
    ) -> Def {
        self.params.push(Param { k, name: (es, en), unit: "", kind, def: def.into() });
        self
    }
    pub fn draw(mut self, f: FDraw) -> Def {
        self.draw = f;
        self
    }
    pub fn net(mut self, f: FNet) -> Def {
        self.net = f;
        self
    }
    pub fn info(mut self, f: FInfo) -> Def {
        self.info = f;
        self
    }
    pub fn scope(mut self, f: FScope) -> Def {
        self.scope = f;
        self
    }
    pub fn label(mut self, f: FLabel) -> Def {
        self.label = f;
        self
    }
    pub fn check(mut self, f: fn(&Part, &At) -> Vec<Fault>) -> Def {
        self.check = Some(f);
        self
    }
    pub fn bb(mut self, b: [f32; 4]) -> Def {
        self.bbox = b;
        self.lab = (0.0, b[1] - 0.25);
        self
    }
    pub fn at(mut self, x: f32, y: f32) -> Def {
        self.lab = (x, y);
        self
    }
    pub fn leads(mut self, l: &[&[f32]]) -> Def {
        self.leads = l.iter().map(|x| x.to_vec()).collect();
        self
    }
    pub fn tags(mut self, s: &'static str) -> Def {
        self.tags = s;
        self
    }
    pub fn with(mut self, f: impl FnOnce(&mut Def)) -> Def {
        f(&mut self);
        self
    }
    pub fn title(&self) -> &str {
        t(&self.name.0, &self.name.1)
    }
    pub fn param(&self, k: &str) -> Option<&Param> {
        self.params.iter().find(|q| q.k == k)
    }
    pub fn pin_name(&self, k: usize) -> String {
        self.pn.get(k).cloned().unwrap_or_else(|| {
            if self.two {
                ["+", "−"][k.min(1)].into()
            } else {
                (k + 1).to_string()
            }
        })
    }
    /// Absolute sheet position of pin k.
    pub fn pin(&self, p: &Part, k: usize) -> Pt {
        let q = self.pins[k];
        let o = p.off(q.0 as f32, q.1 as f32);
        (p.x + o.0.round() as i32, p.y + o.1.round() as i32)
    }
    /// Outline, leads and pin names of box-shaped parts, then the part's own drawing.
    pub fn paint(&self, g: &mut dyn Pen, l: &Look) {
        if let Some(b) = self.body {
            for x in &self.leads {
                g.line(x)
            }
            g.rect(b[0], b[1], b[2], b[3], if self.ink == Ink::Line { Ink::Panel } else { self.ink });
            if self.ink != Ink::Line {
                g.set(Ink::Rgb(225, 230, 236), 1.0)
            }
            for (k, q) in self.pins.iter().enumerate() {
                let n = &self.pn[k];
                let (x, y) = (q.0 as f32, q.1 as f32);
                let w = n.chars().count() as f32 * 0.105 + 0.2;
                if x < b[0] {
                    g.text(n, b[0] + w, y, 7.0)
                } else if x > b[2] {
                    g.text(n, b[2] - w, y, 7.0)
                } else if y < b[1] {
                    g.text(n, x, b[1] + 0.42, 7.0)
                } else if y > b[3] {
                    g.text(n, x, b[3] - 0.42, 7.0)
                }
            }
            g.norm();
        }
        (self.draw)(g, l);
        g.norm();
    }
}
pub fn dip_pins<'a>(left: &[&'a str], right: &[&'a str], hw: i32) -> (Vec<(i32, i32, &'a str)>, [f32; 4]) {
    let n = left.len() as i32;
    let y0 = -(n / 2);
    let mut v: Vec<_> = left.iter().enumerate().map(|(k, s)| (-hw, y0 + k as i32, *s)).collect();
    v.extend(right.iter().enumerate().map(|(k, s)| (hw, y0 + k as i32, *s)));
    (v, [-(hw as f32) + 1.0, y0 as f32 - 0.6, hw as f32 - 1.0, (y0 + n) as f32 - 0.4])
}
pub fn i_pins(p: &Part, a: &At) -> Rows {
    let d = get(&p.ty);
    (0..d.map_or(0, |d| d.pins.len()).min(16))
        .map(|k| (get(&p.ty).unwrap().pin_name(k), fmt(a.v(k), "V")))
        .collect()
}
pub fn s_pins(p: &Part) -> Traces {
    let Some(d) = get(&p.ty) else { return vec![] };
    (0..d.pins.len().min(16))
        .filter(|k| !matches!(d.pin_name(*k).as_str(), "GND" | "VCC" | "VDD" | "VSS" | "5V"))
        .map(|k| (d.pin_name(k), "V", Sig::V(k)))
        .collect()
}
pub fn row(es: &str, en: &str, v: impl Into<String>) -> (String, String) {
    (t(es, en).into(), v.into())
}
pub fn tr(es: &str, en: &str, u: &'static str, s: Sig) -> (String, &'static str, Sig) {
    (t(es, en).into(), u, s)
}

pub struct Registry {
    pub defs: HashMap<String, Rc<Def>>,
    pub tabs: Vec<Tab>,
}
pub struct Tab {
    pub id: &'static str,
    pub name: L2,
    pub groups: Vec<(L2, Vec<&'static str>)>,
}
thread_local! { static REG: RefCell<Option<Registry>> = const { RefCell::new(None) }; }
pub fn with<R>(f: impl FnOnce(&mut Registry) -> R) -> R {
    REG.with(|r| {
        let mut r = r.borrow_mut();
        let g = r.get_or_insert_with(build);
        f(g)
    })
}
pub fn get(ty: &str) -> Option<Rc<Def>> {
    with(|r| r.defs.get(ty).cloned())
}
fn build() -> Registry {
    let mut defs = HashMap::new();
    for d in [
        sources::defs(),
        passive::defs(),
        semis::defs(),
        ics::defs(),
        digital::defs(),
        logic::defs(),
        output::defs(),
        sensors::defs(),
        micros::defs(),
        control::defs(),
        automation::defs(),
    ]
    .into_iter()
    .flatten()
    {
        let mut d = d;
        if d.toggle.is_some() || d.momentary {
            d.params.push(Param {
                k: "key",
                name: ("Tecla", "Keyboard key"),
                unit: "",
                kind: PK::Key,
                def: "".into(),
            })
        }
        debug_assert!(!defs.contains_key(&d.id), "duplicate part {}", d.id);
        defs.insert(d.id.clone(), Rc::new(d));
    }
    Registry { defs, tabs: tabs() }
}
/// Library layout: tabs, groups and the order of the parts in them.
pub fn tabs() -> Vec<Tab> {
    let g = |es, en, v: &[&'static str]| ((es, en), v.to_vec());
    vec![
        Tab {
            id: "sources",
            name: ("Fuentes", "Sources"),
            groups: vec![
                g("Alimentación", "Supplies", &["vdc", "battery", "rail", "isrc"]),
                g("Señales", "Signals", &["vac", "vpulse", "vtri", "bsrc"]),
                g("Referencias", "References", &["ground", "label", "testpoint"]),
                g("Controladas", "Controlled", &["vcvs", "vccs"]),
            ],
        },
        Tab {
            id: "passive",
            name: ("Pasivos", "Passive"),
            groups: vec![
                g("Básicos", "Basic", &["resistor", "capacitor", "cpol", "inductor"]),
                g("Variables", "Variable", &["pot", "ntc", "ldr"]),
                g("Otros", "Other", &["xfmr", "crystal", "fuse"]),
            ],
        },
        Tab {
            id: "switches",
            name: ("Interruptores", "Switches"),
            groups: vec![
                g("Manuales", "By hand", &["switch", "button", "spdt", "keypad"]),
                g("Automáticos", "Automatic", &["tswitch", "relay"]),
            ],
        },
        Tab {
            id: "semis",
            name: ("Semiconductores", "Semiconductors"),
            groups: vec![
                g("Diodos", "Diodes", &["diode", "schottky", "zener", "led", "bridge"]),
                g("Transistores", "Transistors", &["npn", "pnp", "nmos", "pmos", "njf", "pjf"]),
                g("Potencia", "Power", &["scr", "triac"]),
            ],
        },
        Tab {
            id: "ics",
            name: ("Integrados", "ICs"),
            groups: vec![
                g("Analógicos", "Analog", &["opamp", "comparator", "ne555"]),
                g("Potencia", "Power", &["vreg", "lm317", "opto", "uln2003", "l293d"]),
            ],
        },
        Tab {
            id: "digital",
            name: ("Digital", "Digital"),
            groups: vec![
                g("Entradas", "Inputs", &["logicin", "clock", "hexin", "ground"]),
                g(
                    "Compuertas",
                    "Gates",
                    &[
                        "buf", "not", "and", "or", "nand", "nor", "xor", "xnor", "and3", "or3", "nand3",
                        "schmitt",
                    ],
                ),
                g(
                    "Memoria",
                    "Memory",
                    &["dff", "jkff", "tff", "srlatch", "counter4", "updown4", "reg4", "shift4", "hc595"],
                ),
                g(
                    "Bloques",
                    "Blocks",
                    &["mux2", "mux4", "demux4", "adder4", "cmp4", "dec38", "bcd7", "tribuf", "dac4"],
                ),
                g("Computadora", "Computer", &["alu4", "ram16x4", "rom16x8"]),
                g("Pantallas", "Displays", &["probe", "hexdisp", "seg7"]),
            ],
        },
        Tab {
            id: "control",
            name: ("Control", "Control"),
            groups: vec![
                g(
                    "Bloques",
                    "Blocks",
                    &["csum", "cgain", "cint", "ctf1", "ctf2", "ctf", "cpid", "csat", "cdelay"],
                ),
                g("Señales", "Signals", &["cstep", "vac", "vpulse", "vtri", "testpoint", "label", "ground"]),
            ],
        },
        Tab {
            id: "micros",
            name: ("Micros", "Micros"),
            groups: vec![
                g("AVR", "AVR", &["atmega328p", "atmega2560", "atmega32", "atmega16", "attiny85"]),
                g("PIC", "PIC", &["pic16f877a", "pic16f887", "pic16f628a", "pic18f4550"]),
                g("ESP", "ESP", &["esp32", "esp32s3", "esp32c3", "esp8266"]),
                g("ARM", "ARM", &["stm32f103", "stm32f411", "rp2040"]),
            ],
        },
        Tab {
            id: "sensors",
            name: ("Sensores", "Sensors"),
            groups: vec![
                g("Por I²C", "On I²C", &["mpu6050", "bmp280", "ds1307"]),
                g("Ambiente", "Environment", &["tmp36", "dht22", "ldr", "ntc", "soil", "gas"]),
                g("Presencia", "Presence", &["hcsr04", "pir", "irobst", "touch"]),
                g("Mando", "Controls", &["joystick", "pot", "keypad", "button"]),
            ],
        },
        Tab {
            id: "auto",
            name: ("Automatización", "Automation"),
            groups: vec![
                g(
                    "Mando",
                    "Control",
                    &["pbno", "pbnc", "estop", "limitsw", "tonrelay", "toffrelay", "pilot"],
                ),
                g("Potencia", "Power", &["contactor", "src3", "motor3"]),
            ],
        },
        Tab {
            id: "output",
            name: ("Salidas", "Outputs"),
            groups: vec![
                g("Luz", "Lights", &["led", "rgbled", "lamp", "bargraph", "neopixel"]),
                g("Pantallas", "Displays", &["lcd1602", "lcdi2c", "oled", "seg7"]),
                g("Movimiento", "Motion", &["servo", "motor", "stepper", "byj48"]),
                g("Sonido", "Sound", &["buzzer", "speaker"]),
                g("Medidores", "Meters", &["voltmeter", "ammeter", "wattmeter", "testpoint"]),
                g("Notas", "Notes", &["note", "label"]),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    /// A part in no tab can only be found by accident.
    #[test]
    fn every_part_is_in_a_tab() {
        super::with(|r| {
            for id in r.defs.keys() {
                let on = r.tabs.iter().flat_map(|t| &t.groups).any(|g| g.1.iter().any(|x| x == id));
                assert!(on, "{id} is in no tab")
            }
            for g in r.tabs.iter().flat_map(|t| &t.groups) {
                for x in &g.1 {
                    assert!(r.defs.contains_key(*x), "{x} does not exist")
                }
            }
        })
    }
}
