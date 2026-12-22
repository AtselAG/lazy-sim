//! Instruments for coursework: circuit theory answers, step response and logic minimisation.
//! The maths lives in `cs_core::{theory, control, boolean}`; this module runs it and lays out the answers.
use crate::{
    instruments::{Chart, Figure, Line, Table},
    sim::Tag,
    state::App,
};
use cs_core::{
    boolean::{self, Kmap},
    control,
    doc::Doc,
    parts,
    res::Res,
    theory::{self, Arrow, Ask},
    util::*,
};
use cs_mcu::cosim::Cosim;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Topic {
    #[default]
    Point,
    Thevenin,
    Superposition,
    Phasors,
}
pub const TOPICS: [(Topic, parts::L2); 4] = [
    (Topic::Point, ("Nodos y potencia", "Nodes and power")),
    (Topic::Thevenin, ("Thévenin y Norton", "Thévenin and Norton")),
    (Topic::Superposition, ("Superposición", "Superposition")),
    (Topic::Phasors, ("Fasores", "Phasors")),
];

#[derive(Default)]
pub struct Study {
    pub topic: Topic,
    /// Load for Thévenin, or the part being watched for superposition.
    pub part: String,
    /// Frequency for phasors, in hertz.
    pub freq: String,
    /// Boolean expression to turn into a circuit.
    pub expr: String,
    doc: Doc,
    got: Vec<Option<Rc<Res>>>,
    answer: Option<Table>,
}

impl Study {
    pub fn new(topic: Topic) -> Study {
        Study { topic, ..Default::default() }
    }
}

/// Karnaugh map of one output, with the groups of the minimal form.
#[derive(Clone, PartialEq)]
pub struct Karnaugh {
    pub map: Kmap,
    /// Names on the left and on top.
    pub rows: String,
    pub cols: String,
    pub ones: Vec<usize>,
    /// Cells of each group.
    pub groups: Vec<Vec<(usize, usize)>>,
}

fn row<const N: usize>(x: [&str; N]) -> Vec<String> {
    x.iter().map(|s| s.to_string()).collect()
}
fn size(v: f64, u: &str) -> String {
    if v.is_infinite() || v.abs() > 1e10 {
        "∞".into()
    } else {
        fmt(v, u)
    }
}

impl App {
    /// Two-pin parts a theory question can be about.
    pub fn theory_parts(&self) -> Vec<String> {
        let load = self.study.topic == Topic::Thevenin;
        let fits = |ty: &str| parts::get(ty).map_or(false, |d| d.two && !d.no_sim && !(load && d.source));
        self.doc.comps.iter().filter(|p| fits(&p.ty)).map(|p| p.id.clone()).collect()
    }
    pub fn theory_freqs(&self) -> Vec<f64> {
        theory::frequencies(&self.doc)
    }
    pub fn set_topic(&mut self, x: Topic) {
        self.study.topic = x;
        self.study.answer = None;
        self.inst.err.clear();
        self.rev += 1
    }
    pub(crate) fn theory_start(&mut self) -> Result<(), String> {
        let d = self.doc.clone();
        if matches!(self.study.topic, Topic::Thevenin | Topic::Superposition) {
            let all = self.theory_parts();
            if let Some(id) = self.one().map(|p| p.id.clone()).filter(|id| all.contains(id)) {
                self.study.part = id
            }
            if !all.contains(&self.study.part) {
                self.study.part = all.last().cloned().unwrap_or_default()
            }
        }
        let runs: Vec<Ask> = match self.study.topic {
            Topic::Point => vec![theory::op_run(&d)],
            Topic::Thevenin => theory::thevenin_runs(&d, &self.study.part)?,
            Topic::Superposition => theory::superposition_runs(&d, &self.study.part)?,
            Topic::Phasors => {
                let all = self.theory_freqs();
                let f = self.study.freq.parse().ok().filter(|f| all.contains(f)).or(all.first().copied());
                let none = t("Este circuito no tiene ninguna fuente de AC", "This circuit has no AC source");
                let f = f.ok_or(none)?;
                self.study.freq = f.to_string();
                vec![theory::phasor_run(&d, f)]
            }
        };
        self.sim.stop_jobs();
        self.study.answer = None;
        self.study.doc = d;
        self.study.got = vec![None; runs.len()];
        let n = runs.len();
        for (i, a) in runs.into_iter().enumerate() {
            self.sim
                .add(Tag::Theory(i), Cosim::new(a.doc, a.kind, None, Default::default(), Default::default()))
        }
        self.sim.total = n;
        Ok(())
    }
    pub(crate) fn theory_got(&mut self, i: usize, r: Rc<Res>) {
        if let Some(g) = self.study.got.get_mut(i) {
            *g = Some(r)
        }
        if self.study.got.iter().any(|g| g.is_none()) {
            return;
        }
        let all: Vec<Rc<Res>> = self.study.got.iter().flatten().cloned().collect();
        let v: Vec<&Res> = all.iter().map(|r| &**r).collect();
        let (d, id) = (&self.study.doc, self.study.part.as_str());
        let ans = match self.study.topic {
            Topic::Point => Ok(point(d, v[0])),
            Topic::Thevenin => theory::thevenin(d, id, &v).map(|h| thevenin(id, h)),
            Topic::Superposition => theory::superposition(d, id, &v).map(|h| superposition(id, h)),
            Topic::Phasors => Ok(phasors(d, v[0])),
        };
        match ans {
            Ok(a) => self.study.answer = Some(a),
            Err(e) => self.inst.err = e,
        }
    }
    pub(crate) fn theory_figure(&self) -> Figure {
        if let Some(a) = &self.study.answer {
            return Figure::Table(a.clone());
        }
        let s = match self.study.topic {
            Topic::Point => t(
                "Voltaje, corriente y potencia de cada pieza en reposo, con las ecuaciones de cada nodo. Presiona Medir.",
                "Settled voltage, current and power of every part, with the equations of every node. Press Measure.",
            ),
            Topic::Thevenin => t(
                "Selecciona la pieza que será la carga y presiona Medir: lo demás se reduce a una fuente y una resistencia.",
                "Select the part that is the load and press Measure: the rest becomes one source and one resistor.",
            ),
            Topic::Superposition => t(
                "Deja encendida una fuente a la vez y suma lo que cada una aporta a la pieza que elijas.",
                "Leaves one source on at a time and adds what each contributes to the part you choose.",
            ),
            Topic::Phasors => t(
                "Magnitud y ángulo de cada voltaje y corriente, impedancias y factor de potencia.",
                "Magnitude and angle of every voltage and current, impedances and power factor.",
            ),
        };
        Figure::Hint(s.into())
    }

    /// Overshoot, rise, settling and error of the first signal after the step.
    pub(crate) fn step_figure(&self) -> Option<Chart> {
        let l = self.time_lines().into_iter().next()?;
        let step = self.doc.comps.iter().find(|p| p.ty == "cstep").map(|p| (p.n("t0"), p.n("v0"), p.n("v1")));
        let (t0, base, goal) = step.unwrap_or((0.0, 0.0, f64::NAN));
        let i = l.x.partition_point(|x| *x < t0).min(l.x.len().saturating_sub(4));
        let s = control::step_info(&l.x[i..], &l.y[i..], goal)?;
        let when = |v: Option<f64>| {
            v.map_or(t("no alcanza en esta ventana", "not within this window").into(), |v| fmt(v, "s"))
        };
        let mut notes = vec![
            format!("{} {}", t("Valor final", "Final value"), fmt(s.final_v, &l.unit)),
            format!("{} {:.1}%", t("Sobreimpulso", "Overshoot"), s.overshoot_pct),
            format!("{} {}", t("Subida 10–90%", "Rise 10–90%"), when(s.rise_t)),
            format!("{} {}", t("Asentamiento 2%", "Settling 2%"), when(s.settle_t)),
        ];
        if s.steady_err.is_finite() {
            notes.push(format!("{} {}", t("Error final", "Final error"), fmt(s.steady_err, &l.unit)))
        }
        let goal = goal.is_finite().then(|| Line {
            name: t("Referencia", "Reference").into(),
            unit: l.unit.clone(),
            tone: 7,
            x: Rc::new(vec![l.x[0], t0, t0, *l.x.last().unwrap()]),
            y: Rc::new(vec![base, base, goal, goal]),
            faint: true,
        });
        let lines = std::iter::once(l).chain(goal).collect();
        Some(Chart { lines, xunit: "s", live: true, notes, ..Default::default() })
    }

    /// Draw the circuit of a boolean expression such as `A·B + C'` on a new sheet.
    pub fn build_expr(&mut self) {
        let e = self.study.expr.trim().to_string();
        match boolean::build_circuit(&e) {
            Err(e) => self.inst.err = e,
            Ok(d) => {
                self.keep_edited();
                let k = self.inst.kind;
                self.load(d, &e, None);
                self.inst.set(k);
                self.study.expr = e;
                self.measure()
            }
        }
        self.rev += 1
    }
}

/// Minimal forms and the map of one output of a truth table.
pub fn minimal(names: &[String], ones: &[usize]) -> (Vec<String>, Option<Karnaugh>) {
    let n = names.len();
    let sop = boolean::minimize(n, ones, &[]);
    let zeros = boolean::minimize(n, &boolean::maxterms(n, ones, &[]), &[]);
    let text = vec![
        format!("{}  {}", t("Suma de productos:", "Sum of products:"), boolean::sop_text(names, &sop)),
        format!("{}  {}", t("Producto de sumas:", "Product of sums:"), boolean::pos_text(names, &zeros)),
        boolean::canonical(ones, &[]),
    ];
    let map = boolean::karnaugh(n).map(|map| Karnaugh {
        rows: names[..map.row_bits].join(""),
        cols: names[map.row_bits..].join(""),
        groups: sop.iter().map(|i| map.covered(i)).collect(),
        ones: ones.to_vec(),
        map,
    });
    (text, map)
}

fn point(d: &Doc, r: &Res) -> Table {
    let tb = theory::op_table(d, r);
    let one = |r: &theory::OpRow| {
        let (v, i) = r.vi.map_or(("—".into(), "—".into()), |x| (fmt(x.0, "V"), fmt(x.1, "A")));
        vec![r.id.clone(), v, i, fmt(r.p, "W")]
    };
    let nodes: Vec<String> = tb.nodes.iter().map(|n| format!("V({}) = {}", n.0, fmt(n.1, "V"))).collect();
    let mut notes = vec![
        format!(
            "{} {}, {} {}",
            t("Potencia entregada", "Power delivered"),
            fmt(tb.delivered, "W"),
            t("absorbida", "absorbed"),
            fmt(tb.absorbed, "W")
        ),
        nodes.join("   "),
    ];
    notes.extend(theory::kcl(d, r).into_iter().map(|k| k.text));
    Table {
        head: row([
            t("Pieza", "Part"),
            t("Voltaje", "Voltage"),
            t("Corriente", "Current"),
            t("Potencia", "Power"),
        ]),
        rows: tb.rows.iter().map(one).collect(),
        notes,
        ..Default::default()
    }
}
fn thevenin(id: &str, h: theory::Thevenin) -> Table {
    let mut rows = vec![
        vec!["Vth".into(), size(h.vth, "V")],
        vec!["Rth".into(), size(h.rth, "Ω")],
        vec!["In (Norton)".into(), size(h.isc, "A")],
    ];
    if let Some((r, p)) = h.best {
        rows.push(vec![t("Carga para máxima potencia", "Load for maximum power").into(), fmt(r, "Ω")]);
        rows.push(vec![t("Potencia máxima", "Maximum power").into(), fmt(p, "W")])
    }
    let now = format!("{}, {}", fmt(h.load.0, "V"), fmt(h.load.1, "A"));
    rows.push(vec![t("Con la carga actual", "With the present load").into(), now]);
    Table {
        head: row([t("Equivalente visto por", "Equivalent seen by"), id]),
        rows,
        notes: Some(h.note).into_iter().filter(|n| !n.is_empty()).collect(),
        ..Default::default()
    }
}
fn superposition(id: &str, h: theory::Superposition) -> Table {
    let line = |n: &str, v: (f64, f64)| vec![n.to_string(), fmt(v.0, "V"), fmt(v.1, "A")];
    let mut rows: Vec<Vec<String>> = h.parts.iter().map(|(n, v, i)| line(n, (*v, *i))).collect();
    rows.push(line(t("Suma", "Sum"), h.sum));
    rows.push(line(t("Todas juntas", "All together"), h.full));
    Table {
        head: row([t("Fuente encendida", "Source on"), &format!("V({id})"), &format!("I({id})")]),
        rows,
        notes: Some(h.note).into_iter().filter(|n| !n.is_empty()).collect(),
        ..Default::default()
    }
}
fn phasors(d: &Doc, r: &Res) -> Table {
    let one = |p: theory::Phasor| {
        vec![p.id, p.v.polar("V"), p.i.polar("A"), p.z.map_or("—".into(), |z| z.polar("Ω"))]
    };
    let mut notes = vec![];
    for p in d.comps.iter().filter(|p| matches!(p.ty.as_str(), "vac" | "src3")) {
        let Ok(w) = theory::ac_power(d, r, &p.id) else { continue };
        let side = match (w.pf > 0.9999, w.lag) {
            (true, _) => "",
            (_, true) => t("atrasado (inductivo)", "lagging (inductive)"),
            _ => t("adelantado (capacitivo)", "leading (capacitive)"),
        };
        notes.push(format!(
            "{}: P {}, Q {}, S {}, {} {:.3} {side}",
            p.id,
            fmt(w.p, "W"),
            fmt(w.q, "VAR"),
            fmt(w.s, "VA"),
            t("factor de potencia", "power factor"),
            w.pf
        ));
        if let Some(c) = w.fix {
            let each = if p.ty == "src3" { t("por fase", "per phase") } else { "" };
            let say = t("Para subirlo a 0.95 pon en paralelo", "To raise it to 0.95 add in parallel");
            notes.push(format!("{say} {} {each}", fmt(c, "F")))
        }
    }
    notes.push(t("Las magnitudes son valores pico.", "Magnitudes are peak values.").into());
    let arrows: Vec<Arrow> = theory::phasor_arrows(d, r);
    Table {
        head: row([t("Pieza", "Part"), "V", "I", "Z"]),
        rows: theory::phasors(d, r).into_iter().map(one).collect(),
        notes,
        arrows,
        ..Default::default()
    }
}
