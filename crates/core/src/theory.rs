//! Circuit-theory answers: operating point, Thévenin/Norton, superposition, phasors and Kirchhoff equations.
//! Each analysis is a list of [`Ask`]s to run in any way (one `Cosim` each) plus a function that turns the results,
//! in the same order, into numbers. No UI here. AC magnitudes are peak values, like the `amp` of the sources.
use crate::{
    compile::{nets_of, Kind},
    doc::*,
    examples, parts,
    res::{At, Res},
    util::*,
};
use std::collections::HashMap;
/// One run to do.
#[derive(Clone, Debug)]
pub struct Ask {
    pub doc: Doc,
    pub kind: Kind,
}
fn at<'a>(r: &'a Res, p: &'a Part) -> Option<At<'a>> {
    At::new(r, p, 0.0)
}
fn part<'a>(doc: &'a Doc, id: &str) -> Result<&'a Part, String> {
    doc.comps
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("{} {id}", t("No existe la pieza", "There is no part")))
}
fn two(p: &Part) -> bool {
    parts::get(&p.ty).map_or(false, |d| d.two && !d.no_sim)
}
fn vi(r: &Res, p: &Part) -> Option<(f64, f64)> {
    let a = at(r, p)?;
    Some((a.v(0) - a.v(1), a.i(0)))
}
/// What to call each net: the name on a label or test point, "tierra", or its number.
pub fn node_names(doc: &Doc) -> HashMap<String, String> {
    let m = nets_of(&doc.comps, &doc.wires).of;
    let mut o: HashMap<String, String> = m.values().map(|n| (n.clone(), n.clone())).collect();
    for p in doc.comps.iter().filter(|p| matches!(p.ty.as_str(), "testpoint" | "label")) {
        let (s, n) =
            (p.s("name").trim().to_string(), parts::get(&p.ty).and_then(|d| m.get(&d.pin(p, 0)).cloned()));
        if let (false, Some(n)) = (s.is_empty(), n) {
            o.insert(n, s);
        }
    }
    o.insert("0".into(), t("tierra", "ground").into());
    o
}

/// Current goes in at the first pin and power is absorbed, so sources that deliver show a negative `p`.
/// Parts with more than two pins have no single V and I; their power still counts in the balance.
#[derive(Clone, Debug)]
pub struct OpRow {
    pub id: String,
    pub vi: Option<(f64, f64)>,
    pub p: f64,
}
#[derive(Clone, Debug)]
pub struct OpTable {
    pub nodes: Vec<(String, f64)>,
    pub rows: Vec<OpRow>,
    pub delivered: f64,
    pub absorbed: f64,
}
impl OpTable {
    pub fn balanced(&self) -> bool {
        (self.delivered - self.absorbed).abs() <= 1e-3 * self.delivered.max(self.absorbed) + 1e-9
    }
}
pub fn op_run(doc: &Doc) -> Ask {
    Ask { doc: doc.clone(), kind: Kind::Op }
}
pub fn op_table(doc: &Doc, r: &Res) -> OpTable {
    let names = node_names(doc);
    let mut nets: Vec<&String> = r.pin_net.values().filter(|n| *n != "0").collect();
    nets.sort_by_key(|n| (n.len(), n.to_string()));
    nets.dedup();
    let nodes = nets
        .iter()
        .map(|n| {
            (
                names.get(*n).cloned().unwrap_or_else(|| n.to_string()),
                r.get(&format!("v({n})")).first().copied().unwrap_or(0.0),
            )
        })
        .collect();
    let mut rows = vec![];
    for p in &doc.comps {
        let Some(a) = at(r, p) else { continue };
        if a.d.no_sim || a.d.pins.is_empty() {
            continue;
        }
        rows.push(if a.d.two {
            let (v, i) = (a.v(0) - a.v(1), a.i(0));
            OpRow { id: p.id.clone(), vi: Some((v, i)), p: v * i }
        } else {
            OpRow { id: p.id.clone(), vi: None, p: (0..a.d.pins.len()).map(|k| a.v(k) * a.i(k)).sum() }
        })
    }
    let sum = |s: f64| rows.iter().map(|x| (s * x.p).max(0.0)).sum::<f64>();
    let (delivered, absorbed) = (sum(-1.0), sum(1.0));
    OpTable { nodes, rows, delivered, absorbed }
}

/// `vth` is infinite behind an ideal current source and `isc` behind an ideal voltage source.
#[derive(Clone, Debug)]
pub struct Thevenin {
    pub vth: f64,
    pub rth: f64,
    pub isc: f64,
    /// Load for maximum power and that power; None when Rth is zero, negative or infinite
    pub best: Option<(f64, f64)>,
    /// Voltage of the terminals with the load removed (equals `vth` in a linear circuit)
    pub voc: f64,
    /// V and I of the load as it is now
    pub load: (f64, f64),
    /// False: the numbers are the tangent at the present operating point
    pub linear: bool,
    pub note: String,
}
/// Parts whose equations are straight lines at DC.
fn linear(doc: &Doc) -> bool {
    doc.comps.iter().all(|p| {
        parts::get(&p.ty).map_or(true, |d| d.no_sim)
            || matches!(
                p.ty.as_str(),
                "resistor"
                    | "capacitor"
                    | "cpol"
                    | "inductor"
                    | "pot"
                    | "ntc"
                    | "ldr"
                    | "xfmr"
                    | "crystal"
                    | "fuse"
                    | "switch"
                    | "button"
                    | "spdt"
                    | "tswitch"
                    | "keypad"
                    | "vdc"
                    | "battery"
                    | "rail"
                    | "isrc"
                    | "vac"
                    | "vpulse"
                    | "vtri"
                    | "vcvs"
                    | "vccs"
                    | "testpoint"
                    | "voltmeter"
                    | "ammeter"
                    | "wattmeter"
                    | "lamp"
                    | "motor"
                    | "speaker"
                    | "buzzer"
                    | "pbno"
                    | "pbnc"
                    | "estop"
                    | "limitsw"
                    | "pilot"
                    | "src3"
                    | "motor3"
            )
    })
}
const PROBE: &str = "IzTest";
/// Three runs: the circuit as it is, with the load removed, and a small-signal test current at the terminals with everything
/// else alive (so dependent sources count and semiconductors act as their tangent). DC only.
pub fn thevenin_runs(doc: &Doc, load: &str) -> Result<Vec<Ask>, String> {
    let l = part(doc, load)?;
    let d = parts::get(&l.ty).ok_or("?")?;
    if !two(l) || d.source || d.vsrc.is_some() {
        return Err(t(
            "Elige como carga una pieza de dos terminales que no sea una fuente ni un amperímetro.",
            "Choose a two-terminal part as the load, not a source or an ammeter.",
        )
        .into());
    }
    let mut probe = examples::make("isrc", l.x, l.y, l.rot, &[("i", "0")]);
    probe.flip = l.flip;
    let mut open = doc.clone();
    probe.id = l.id.clone();
    *open.comps.iter_mut().find(|p| p.id == load).unwrap() = probe.clone();
    let mut test = doc.clone();
    probe.id = PROBE.into();
    test.comps.push(probe);
    Ok(vec![
        op_run(doc),
        Ask { doc: open, kind: Kind::Op },
        Ask { doc: test, kind: Kind::Ac { src: PROBE.into(), f0: 1e-6, f1: 1e-6 } },
    ])
}
pub fn thevenin(doc: &Doc, load: &str, r: &[&Res]) -> Result<Thevenin, String> {
    let l = part(doc, load)?;
    let bad = || {
        t(
            "Faltan resultados para calcular el equivalente.",
            "Some results are missing, so the equivalent cannot be found.",
        )
        .to_string()
    };
    let [full, open, test] = r else { return Err(bad()) };
    let (v, i) = vi(full, l).ok_or_else(bad)?;
    let voc = vi(open, l).ok_or_else(bad)?.0;
    let (dv, di) = vi(test, l).ok_or_else(bad)?;
    // the test source draws 1 A and the load draws di, so the network supplies both
    let rth = -dv / (1.0 + di);
    if !rth.is_finite() {
        return Err(t(
            "La carga es un corto: ponle algo de resistencia.",
            "The load is a short: give it some resistance.",
        )
        .into());
    }
    let tangent = v + rth * i;
    let lin = linear(doc) && (tangent - voc).abs() <= 1e-3 * voc.abs().max(v.abs()) + 1e-6;
    let raw = if lin { voc } else { tangent };
    let isc = if rth.abs() < 1e-6 { f64::INFINITY * raw.signum() } else { raw / rth };
    let vth = if rth > 1e10 { f64::INFINITY * raw.signum() } else { raw };
    let best = if rth > 1e-6 && rth < 1e10 { Some((rth, vth * vth / (4.0 * rth))) } else { None };
    let note = if !lin { t("El circuito no es lineal: este equivalente es la recta tangente en el punto de operación actual de la carga, y solo vale cerca de él.", "The circuit is not linear: this equivalent is the tangent at the present operating point of the load, and holds only near it.") } else if rth < -1e-6 { t("Rth es negativa: las fuentes dependientes entregan energía, así que no hay carga de máxima potencia.", "Rth is negative: the dependent sources deliver energy, so there is no maximum-power load.") } else { "" }.into();
    Ok(Thevenin { vth, rth, isc, best, voc, load: (v, i), linear: lin, note })
}

/// What each source alone puts on a part, the sum of those, and the value with all of them on.
#[derive(Clone, Debug)]
pub struct Superposition {
    pub parts: Vec<(String, f64, f64)>,
    pub sum: (f64, f64),
    pub full: (f64, f64),
    pub holds: bool,
    pub note: String,
}
/// Parameters that set an independent source to zero.
fn zeros(ty: &str) -> &'static [(&'static str, &'static str)] {
    match ty {
        "vdc" | "battery" | "rail" => &[("v", "0")],
        "isrc" => &[("i", "0")],
        "vac" => &[("amp", "0"), ("off", "0")],
        "vpulse" | "vtri" => &[("lo", "0"), ("hi", "0")],
        "src3" => &[("amp", "0")],
        "bsrc" => &[("expr", "0")],
        "logicin" => &[("on", "false")],
        "hexin" => &[("val", "0")],
        "cstep" => &[("v0", "0"), ("v1", "0")],
        _ => &[],
    }
}
/// Sources with a DC value, in document order.
pub fn dc_sources(doc: &Doc) -> Vec<String> {
    doc.comps
        .iter()
        .filter(|p| match p.ty.as_str() {
            "vdc" | "battery" | "rail" => p.n("v") != 0.0,
            "isrc" => p.n("i") != 0.0,
            "vac" => p.n("off") != 0.0,
            "vpulse" | "vtri" => p.n("lo") != 0.0,
            "bsrc" => true,
            "logicin" => p.b("on"),
            "hexin" => p.n("val") >= 1.0,
            "cstep" => p.n("v0") != 0.0,
            _ => false,
        })
        .map(|p| p.id.clone())
        .collect()
}
/// The full circuit first, then one run per source of [`dc_sources`]. DC only.
pub fn superposition_runs(doc: &Doc, id: &str) -> Result<Vec<Ask>, String> {
    if !two(part(doc, id)?) {
        return Err(t("Elige una pieza de dos terminales.", "Choose a two-terminal part.").into());
    }
    let src = dc_sources(doc);
    if src.is_empty() {
        return Err(t("No hay fuentes de corriente directa.", "There are no DC sources.").into());
    }
    let mut o = vec![op_run(doc)];
    for s in &src {
        let mut d = doc.clone();
        for p in d.comps.iter_mut().filter(|p| p.id != *s) {
            for (k, v) in zeros(&p.ty) {
                p.p.insert((*k).into(), (*v).into());
            }
        }
        o.push(op_run(&d))
    }
    Ok(o)
}
pub fn superposition(doc: &Doc, id: &str, r: &[&Res]) -> Result<Superposition, String> {
    let p = part(doc, id)?;
    let src = dc_sources(doc);
    let bad = || {
        t(
            "Faltan resultados para sumar las fuentes.",
            "Some results are missing, so the sources cannot be added.",
        )
        .to_string()
    };
    if r.len() != src.len() + 1 {
        return Err(bad());
    }
    let full = vi(r[0], p).ok_or_else(bad)?;
    let mut list = vec![];
    for (s, r) in src.into_iter().zip(&r[1..]) {
        let (v, i) = vi(r, p).ok_or_else(bad)?;
        list.push((s, v, i))
    }
    let sum = list.iter().fold((0.0, 0.0), |m, x| (m.0 + x.1, m.1 + x.2));
    let near = |a: f64, b: f64, big: f64, tiny: f64| (a - b).abs() <= 1e-3 * big + tiny;
    let big = |f: fn(&(String, f64, f64)) -> f64| list.iter().map(|x| f(x).abs()).fold(0.0, f64::max);
    let holds = near(sum.0, full.0, big(|x| x.1), 1e-6) && near(sum.1, full.1, big(|x| x.2), 1e-9);
    Ok(Superposition { parts: list, sum, full, holds, note: if holds { "" } else { t("La suma no coincide con el resultado completo: el circuito no es lineal y la superposición no aplica.", "The sum differs from the full result: the circuit is not linear, so superposition does not apply.") }.into() })
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Cx {
    pub re: f64,
    pub im: f64,
}
impl Cx {
    pub fn mag(self) -> f64 {
        self.re.hypot(self.im)
    }
    /// Angle in degrees
    pub fn deg(self) -> f64 {
        self.im.atan2(self.re).to_degrees()
    }
    pub fn sub(self, o: Cx) -> Cx {
        Cx { re: self.re - o.re, im: self.im - o.im }
    }
    pub fn add(self, o: Cx) -> Cx {
        Cx { re: self.re + o.re, im: self.im + o.im }
    }
    pub fn mul(self, o: Cx) -> Cx {
        Cx { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }
    pub fn conj(self) -> Cx {
        Cx { re: self.re, im: -self.im }
    }
    pub fn scale(self, k: f64) -> Cx {
        Cx { re: self.re * k, im: self.im * k }
    }
    pub fn div(self, o: Cx) -> Cx {
        self.mul(o.conj()).scale(1.0 / (o.re * o.re + o.im * o.im))
    }
    /// "10 V ∠ 30°"
    pub fn polar(self, unit: &str) -> String {
        format!("{} ∠ {:.1}°", fmt(self.mag(), unit), self.deg())
    }
}
/// Phasors of a two-terminal part: peak V, peak I into the first pin, and Z = V/I (None when no current flows).
#[derive(Clone, Debug)]
pub struct Phasor {
    pub id: String,
    pub v: Cx,
    pub i: Cx,
    pub z: Option<Cx>,
}
/// Power a source delivers. `q` > 0 and `lag` when the load is inductive.
#[derive(Clone, Debug)]
pub struct AcPower {
    pub p: f64,
    pub q: f64,
    pub s: f64,
    pub pf: f64,
    pub lag: bool,
    /// Capacitor across the source (one per phase to neutral for `src3`) that brings the factor to 0.95 lagging; None when it is not needed or would not help
    pub fix: Option<f64>,
}
pub const PF_GOAL: f64 = 0.95;
/// Frequencies present in the circuit.
pub fn frequencies(doc: &Doc) -> Vec<f64> {
    let mut v: Vec<f64> = doc
        .comps
        .iter()
        .filter(|p| matches!(p.ty.as_str(), "vac" | "src3"))
        .map(|p| p.q("f", 1e-3))
        .collect();
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() <= 1e-5 * *b);
    v
}
/// All sine sources of that frequency on, each with its own amplitude and phase; the rest are off.
pub fn phasor_run(doc: &Doc, f: f64) -> Ask {
    Ask { doc: doc.clone(), kind: Kind::Phasor { f } }
}
fn cx(r: &Res, n: &str) -> Cx {
    let g = |m: &HashMap<String, crate::res::V>| m.get(n).and_then(|v| v.first().copied()).unwrap_or(0.0);
    Cx { re: g(&r.vec), im: g(&r.im) }
}
fn pin_v(r: &Res, p: &Part, k: usize) -> Cx {
    match r.net_of(p, k) {
        Some(n) if n != "0" => cx(r, &format!("v({n})")),
        _ => Cx::default(),
    }
}
fn pin_i(r: &Res, p: &Part, k: usize) -> Cx {
    parts::get(&p.ty).map_or(Cx::default(), |d| cx(r, &Res::pin_i_name(p, &d, k)))
}
pub fn phasors(doc: &Doc, r: &Res) -> Vec<Phasor> {
    doc.comps
        .iter()
        .filter(|p| two(p) && r.net_of(p, 0).is_some())
        .map(|p| {
            let (v, i) = (pin_v(r, p, 0).sub(pin_v(r, p, 1)), pin_i(r, p, 0));
            // a source shows the current it delivers, so its Z is the load it sees
            let source = parts::get(&p.ty).map_or(false, |d| d.source) && p.ty != "isrc";
            let i = if source { i.scale(-1.0) } else { i };
            Phasor { id: p.id.clone(), v, i, z: if i.mag() > 1e-15 { Some(v.div(i)) } else { None } }
        })
        .collect()
}
/// One arrow of a phasor diagram: peak magnitude, angle in degrees (sine reference) and unit, "V" or "A".
#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    pub part: String,
    pub label: String,
    pub mag: f64,
    pub deg: f64,
    pub unit: &'static str,
}
/// V and I of every two-terminal part, and of each phase of three-phase parts. Source currents are the ones they deliver.
pub fn phasor_arrows(doc: &Doc, r: &Res) -> Vec<Arrow> {
    let mut o = vec![];
    for p in &doc.comps {
        let Some(d) = parts::get(&p.ty) else { continue };
        if d.no_sim || r.net_of(p, 0).is_none() {
            continue;
        }
        let mut add = |name: String, v: Option<Cx>, i: Cx| {
            let i = if d.source && p.ty != "isrc" { i.scale(-1.0) } else { i };
            for (k, x, unit) in [("V", v, "V"), ("I", Some(i), "A")] {
                if let Some(x) = x {
                    o.push(Arrow {
                        part: p.id.clone(),
                        label: format!("{k}({name})"),
                        mag: x.mag(),
                        deg: x.deg(),
                        unit,
                    })
                }
            }
        };
        if d.two {
            add(p.id.clone(), Some(pin_v(r, p, 0).sub(pin_v(r, p, 1))), pin_i(r, p, 0))
        } else if p.ty == "src3" || p.ty == "motor3" {
            for k in 0..3 {
                add(
                    format!("{}.{}", p.id, d.pin_name(k)),
                    if p.ty == "src3" { Some(pin_v(r, p, k).sub(pin_v(r, p, 3))) } else { None },
                    pin_i(r, p, k),
                )
            }
        }
    }
    o
}
pub fn ac_power(doc: &Doc, r: &Res, src: &str) -> Result<AcPower, String> {
    let p = part(doc, src)?;
    let f = r.t.first().copied().unwrap_or(0.0);
    if !matches!(p.ty.as_str(), "vac" | "src3") || f <= 0.0 {
        return Err(t("Elige una fuente de AC o trifásica.", "Choose an AC or three-phase source.").into());
    }
    let last = if p.ty == "src3" { 3 } else { 1 };
    let (mut s, mut v2) = (Cx::default(), 0.0);
    for k in 0..last {
        let v = pin_v(r, p, k).sub(pin_v(r, p, last));
        s = s.sub(v.mul(pin_i(r, p, k).conj()).scale(0.5));
        v2 += 0.5 * v.mag().powi(2)
    } // delivered = −V·I*/2 with peak phasors
    let (ap, lag) = (s.mag(), s.im > 1e-9 * s.mag());
    let pf = if ap > 0.0 { s.re.abs() / ap } else { 1.0 };
    let fix = if lag && pf < PF_GOAL && s.re > 0.0 && v2 > 0.0 {
        Some((s.im - s.re * PF_GOAL.acos().tan()) / (std::f64::consts::TAU * f * v2))
    } else {
        None
    };
    Ok(AcPower { p: s.re, q: s.im, s: ap, pf, lag, fix })
}

/// Kirchhoff's current law at one node. Terms are (part, enters the node?, value). Currents of two-terminal parts run from the
/// first pin to the second; those of voltage sources are the current they deliver.
#[derive(Clone, Debug)]
pub struct Kcl {
    pub node: String,
    pub terms: Vec<(String, bool, f64)>,
    pub sum: f64,
    pub text: String,
}
impl Kcl {
    pub fn holds(&self) -> bool {
        self.sum.abs() <= 1e-6 * self.terms.iter().map(|x| x.2.abs()).fold(0.0, f64::max) + 1e-9
    }
}
/// One equation per node except ground, from an operating point.
pub fn kcl(doc: &Doc, r: &Res) -> Vec<Kcl> {
    let names = node_names(doc);
    let mut by: HashMap<String, Vec<(String, bool, f64)>> = HashMap::new();
    for p in &doc.comps {
        let Some(a) = at(r, p) else { continue };
        if a.d.no_sim || p.ty == "testpoint" || (a.d.two && r.net_of(p, 0) == r.net_of(p, 1)) {
            continue;
        }
        let out = (a.d.source && p.ty != "isrc") || p.ty == "rail";
        for k in 0..a.d.pins.len() {
            let Some(n) = r.net_of(p, k) else { continue };
            let name = if a.d.two || a.d.pins.len() == 1 {
                p.id.clone()
            } else {
                format!("{}.{}", p.id, a.d.pin_name(k))
            };
            let i = if a.d.two { a.i(0) } else { a.i(k) };
            by.entry(n.clone()).or_default().push((
                name,
                (a.d.two && k == 1) != out,
                if out { -i } else { i },
            ))
        }
    }
    let mut v: Vec<(String, Vec<(String, bool, f64)>)> =
        by.into_iter().filter(|x| x.0 != "0" && x.1.len() > 1).collect();
    v.sort_by_key(|x| (x.0.len(), x.0.clone()));
    v.into_iter()
        .map(|(n, mut terms)| {
            terms.sort_by_key(|x| !x.1);
            let join = |f: &dyn Fn(&(String, bool, f64)) -> String| {
                terms
                    .iter()
                    .enumerate()
                    .map(|(i, x)| {
                        format!(
                            "{}{}",
                            match (i, x.1) {
                                (0, true) => "",
                                (0, false) => "−",
                                (_, true) => " + ",
                                _ => " − ",
                            },
                            f(x)
                        )
                    })
                    .collect::<String>()
            };
            let node = names.get(&n).cloned().unwrap_or(n);
            let text = format!(
                "{} {node}: {} = 0  →  {}",
                t("Nodo", "Node"),
                join(&|x| format!("I({})", x.0)),
                join(&|x| {
                    let s = fmt(x.2, "A").replace('-', "−");
                    if x.2 < 0.0 {
                        format!("({s})")
                    } else {
                        s
                    }
                })
            );
            Kcl { sum: terms.iter().map(|x| if x.1 { x.2 } else { -x.2 }).sum(), node, terms, text }
        })
        .collect()
}
