//! Instruments: which signals they show, the analyses behind them, and the [`Figure`] each one gives.
//!
//! To add an instrument: a variant in [`Kind`], a row in [`KINDS`], an arm in [`App::measure`] if it needs
//! its own run, and an arm in [`App::figure`]. The interface draws any `Figure` without changes.
use crate::{
    sim::Tag,
    state::App,
    study::{minimal, Karnaugh},
};
use cs_core::{
    analysis::{self, Rng, Truth},
    compile::Kind as Run,
    control,
    doc::*,
    parts::{self, levels::Levels, Sig, L2},
    res::{stats, Res, V},
    theory::Arrow,
    util::*,
};
use cs_mcu::cosim::{Cosim, Outcome};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Scope,
    Meter,
    Spectrum,
    Bode,
    Xy,
    Logic,
    Param,
    Monte,
    Dc,
    Truth,
    Theory,
    Step,
}

/// Instrument, name, what it is for.
pub const KINDS: &[(Kind, L2, L2)] = &[
    (
        Kind::Scope,
        ("Osciloscopio", "Oscilloscope"),
        (
            "Señales contra el tiempo, con zoom y dos cursores",
            "Signals against time, with zoom and two cursors",
        ),
    ),
    (
        Kind::Meter,
        ("Multímetro", "Multimeter"),
        (
            "Mínimo, máximo, promedio, RMS, frecuencia, ciclo y subida",
            "Minimum, maximum, mean, RMS, frequency, duty and rise time",
        ),
    ),
    (
        Kind::Bode,
        ("Bode", "Bode plotter"),
        ("Ganancia y fase contra la frecuencia", "Gain and phase against frequency"),
    ),
    (
        Kind::Spectrum,
        ("Espectro", "Spectrum"),
        ("Transformada de Fourier y distorsión (THD)", "Fourier transform and distortion (THD)"),
    ),
    (
        Kind::Logic,
        ("Analizador lógico", "Logic analyzer"),
        ("Señales digitales, una por renglón", "Digital signals, one per row"),
    ),
    (
        Kind::Xy,
        ("Modo XY", "XY mode"),
        ("Una señal contra otra: curvas y Lissajous", "One signal against another: curves and Lissajous"),
    ),
    (
        Kind::Param,
        ("Barrido de un valor", "Value sweep"),
        (
            "Repite la corrida con distintos valores de una pieza",
            "Repeats the run with different values of one part",
        ),
    ),
    (
        Kind::Monte,
        ("Tolerancias", "Tolerances"),
        (
            "Monte Carlo: qué tanto cambia todo con piezas reales",
            "Monte Carlo: how much things move with real-world parts",
        ),
    ),
    (
        Kind::Dc,
        ("Barrido DC", "DC sweep"),
        ("Curvas de transferencia y de transistor", "Transfer and transistor curves"),
    ),
    (
        Kind::Truth,
        ("Tabla de verdad", "Truth table"),
        (
            "Todas las combinaciones, mapa de Karnaugh y forma mínima",
            "Every combination, Karnaugh map and minimal form",
        ),
    ),
    (
        Kind::Theory,
        ("Teoría de circuitos", "Circuit theory"),
        (
            "Nodos, Thévenin, superposición, fasores y potencia",
            "Nodes, Thévenin, superposition, phasors and power",
        ),
    ),
    (
        Kind::Step,
        ("Respuesta al escalón", "Step response"),
        ("Sobreimpulso, subida, asentamiento y error", "Overshoot, rise, settling and error"),
    ),
];

/// Zoom and the two cursors of a chart.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Zoom {
    pub x: Option<(f64, f64)>,
    pub a: Option<f64>,
    pub b: Option<f64>,
}

pub struct Inst {
    pub kind: Kind,
    pub zoom: Zoom,
    /// Source for Bode and DC sweeps.
    pub src: String,
    pub f0: String,
    pub f1: String,
    /// `part|parameter` of the value sweep.
    pub param: String,
    pub from: String,
    pub to: String,
    pub steps: usize,
    pub runs: usize,
    /// Signal used as the X axis in XY mode.
    pub x: usize,
    pub err: String,
    pub ac: Option<Rc<Res>>,
    pub dc: Option<Rc<Res>>,
    pub sweep: Vec<(String, Rc<Res>)>,
    pub monte: Vec<Rc<Res>>,
    pub truth: Option<(Truth, Vec<Vec<bool>>)>,
    vals: Vec<f64>,
}

impl Default for Inst {
    fn default() -> Self {
        Inst {
            kind: Kind::Scope,
            zoom: Zoom::default(),
            src: String::new(),
            f0: "1".into(),
            f1: "1M".into(),
            param: String::new(),
            from: "0".into(),
            to: "5".into(),
            steps: 5,
            runs: 25,
            x: 0,
            err: String::new(),
            ac: None,
            dc: None,
            sweep: vec![],
            monte: vec![],
            truth: None,
            vals: vec![],
        }
    }
}

impl Inst {
    /// Forget every measurement but keep the instrument that is open.
    pub fn clear(&mut self) {
        *self = Inst { kind: self.kind, ..Default::default() }
    }
    pub fn set(&mut self, k: Kind) {
        if self.kind != k {
            self.kind = k;
            self.zoom = Zoom::default();
            self.err.clear()
        }
    }
}

/// A signal that goes to the instruments.
#[derive(Clone)]
pub struct Channel {
    pub name: String,
    pub unit: &'static str,
    pub part: Part,
    pub sig: Sig,
}

/// A curve. `tone` picks one of the theme's trace colours.
#[derive(Clone, PartialEq)]
pub struct Line {
    pub name: String,
    pub unit: String,
    pub tone: usize,
    pub x: V,
    pub y: V,
    pub faint: bool,
}

#[derive(Clone, PartialEq, Default)]
pub struct Chart {
    pub lines: Vec<Line>,
    pub xunit: &'static str,
    pub log: bool,
    /// Units are already dB or degrees: no k or m prefixes.
    pub raw: bool,
    pub digital: bool,
    /// Follows the playhead, and a click moves it.
    pub live: bool,
    pub notes: Vec<String>,
}

#[derive(Clone, PartialEq, Default)]
pub struct Table {
    pub head: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub notes: Vec<String>,
    /// Phasor diagram next to the table.
    pub arrows: Vec<Arrow>,
    pub karnaugh: Option<Karnaugh>,
}

/// What an instrument shows.
#[derive(Clone, PartialEq)]
pub enum Figure {
    /// Nothing yet, and what to do about it.
    Hint(String),
    Chart(Chart),
    Table(Table),
}

fn hint(es: &'static str, en: &'static str) -> Figure {
    Figure::Hint(t(es, en).into())
}
fn plain(v: f64) -> String {
    fmt(v, "").replace('µ', "u").replace(' ', "")
}

impl App {
    /// Signals on the instruments: the ticked ones, or those of the selected part, or a sensible first guess.
    pub fn channels(&self) -> Vec<Channel> {
        let of = |p: &Part, n: usize| -> Vec<Channel> {
            let Some(d) = parts::get(&p.ty) else { return vec![] };
            let all = (d.scope)(p).into_iter().take(n);
            all.map(|(s, unit, sig)| Channel { name: format!("{} {s}", p.id), unit, part: p.clone(), sig })
                .collect()
        };
        let ticked: Vec<Channel> = self
            .doc
            .scope
            .iter()
            .filter_map(|q| of(self.part(&q.id)?, usize::MAX).into_iter().nth(q.k))
            .collect();
        if !ticked.is_empty() {
            return ticked;
        }
        let one = self.one().map_or(vec![], |p| of(p, 4));
        if !one.is_empty() {
            return one;
        }
        const FIRST: [&str; 9] =
            ["testpoint", "capacitor", "cpol", "motor", "servo", "probe", "led", "clock", "resistor"];
        let rank = |p: &&Part| FIRST.iter().position(|x| *x == p.ty);
        self.doc.comps.iter().filter(|p| rank(p).is_some()).min_by_key(rank).map_or(vec![], |p| of(p, 2))
    }

    fn lines(&self, r: &Res) -> Vec<Line> {
        self.channels()
            .into_iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let y = r.trace(&c.part, &c.sig)?;
                Some(Line { name: c.name, unit: c.unit.into(), tone: i % 8, x: r.t.clone(), y, faint: false })
            })
            .collect()
    }
    /// The signals of the running simulation.
    pub fn time_lines(&self) -> Vec<Line> {
        self.sim.res.as_ref().map_or(vec![], |r| self.lines(r))
    }
    /// Sources an analysis can drive.
    pub fn sources(&self) -> Vec<String> {
        let ok = |p: &&Part| {
            matches!(p.ty.as_str(), "vac" | "vdc" | "vpulse" | "vtri" | "isrc" | "rail" | "cstep")
        };
        self.doc.comps.iter().filter(ok).map(|p| p.id.clone()).collect()
    }
    pub fn sweepable(&self) -> Vec<(String, String)> {
        analysis::sweepable(&self.doc).into_iter().map(|(id, k, n)| (format!("{id}|{k}"), n)).collect()
    }
    /// Choose the value to sweep and suggest limits around the present one.
    pub fn sweep_of(&mut self, key: &str) {
        self.inst.param = key.into();
        if let Some((id, k)) = key.split_once('|') {
            let v = self.part(id).map_or(1.0, |p| p.n(k));
            let v = if v == 0.0 { 1.0 } else { v };
            self.inst.from = plain(v * 0.25);
            self.inst.to = plain(v * 4.0)
        }
        self.rev += 1
    }

    /// Start the analysis of the open instrument.
    pub fn measure(&mut self) {
        self.inst.err.clear();
        if let Err(e) = self.try_measure() {
            self.inst.err = e
        }
        self.rev += 1
    }
    fn queue(&mut self, tag: Tag, doc: Doc, run: Run, end: Option<f64>) {
        self.sim.add(tag, Cosim::new(doc, run, end, Default::default(), Default::default()))
    }
    fn try_measure(&mut self) -> Result<(), String> {
        let limits = |a: &str, b: &str| match (parse_si(a), parse_si(b)) {
            (Some(a), Some(b)) if a != b => Some((a, b)),
            _ => None,
        };
        if matches!(self.inst.kind, Kind::Bode | Kind::Dc) {
            let all = self.sources();
            if !all.contains(&self.inst.src) {
                self.inst.src = all.first().cloned().unwrap_or_default()
            }
            if self.inst.src.is_empty() {
                return Err(t("Este circuito no tiene ninguna fuente", "This circuit has no source").into());
            }
        }
        let doc = self.doc.clone();
        let bad = t("Escribe límites como 1k y 10k", "Type limits like 1k and 10k");
        match self.inst.kind {
            Kind::Bode => {
                let (f0, f1) =
                    limits(&self.inst.f0, &self.inst.f1).filter(|x| x.0 > 0.0 && x.1 > x.0).ok_or(bad)?;
                self.queue(Tag::Ac, doc, Run::Ac { src: self.inst.src.clone(), f0, f1 }, None)
            }
            Kind::Dc => {
                let (from, to) = limits(&self.inst.from, &self.inst.to).ok_or(bad)?;
                self.queue(Tag::Dc, doc, Run::Dc { id: self.inst.src.clone(), from, to }, None)
            }
            Kind::Param => {
                let all = self.sweepable();
                if !all.iter().any(|x| x.0 == self.inst.param) {
                    let first = all.first().map(|x| x.0.clone());
                    self.sweep_of(
                        &first.ok_or(t("No hay valores que cambiar", "There are no values to change"))?,
                    )
                }
                let (a, b) = limits(&self.inst.from, &self.inst.to).ok_or(bad)?;
                let key = self.inst.param.clone();
                let (id, k) = key.split_once('|').ok_or(bad)?;
                let n = self.inst.steps.clamp(2, 12);
                // wide ranges step by ratio, narrow ones by difference
                let geo = a > 0.0 && b / a > 8.0;
                let at = |i: usize| {
                    let u = i as f64 / (n - 1) as f64;
                    if geo {
                        a * (b / a).powf(u)
                    } else {
                        a + (b - a) * u
                    }
                };
                self.inst.vals = (0..n).map(at).collect();
                self.inst.sweep.clear();
                self.sim.stop_jobs();
                for (i, v) in self.inst.vals.clone().into_iter().enumerate() {
                    self.queue(Tag::Param(i), analysis::set(&doc, id, k, v), Run::Tran, Some(self.sim.base))
                }
                self.sim.total = n
            }
            Kind::Monte => {
                self.inst.monte.clear();
                self.sim.stop_jobs();
                let n = self.inst.runs.clamp(5, 100);
                let mut r = Rng(0x9E3779B97F4A7C15 ^ self.host.now_ms() as u64);
                for i in 0..n {
                    self.queue(Tag::Monte(i), analysis::vary(&doc, &mut r), Run::Tran, Some(self.sim.base))
                }
                self.sim.total = n
            }
            Kind::Truth => {
                let need = t(
                    "Pon de 1 a 6 entradas lógicas y al menos una sonda lógica",
                    "Place 1 to 6 logic inputs and at least one logic probe",
                );
                let tt = analysis::truth(&doc).ok_or(need)?;
                let end = tt.slot * tt.rows as f64;
                let c = Cosim::new(doc, Run::Tran, Some(end), tt.ev.clone(), Default::default());
                self.inst.truth = Some((tt, vec![]));
                self.sim.add(Tag::Truth, c)
            }
            Kind::Theory => self.theory_start()?,
            Kind::Scope | Kind::Meter | Kind::Spectrum | Kind::Xy | Kind::Logic | Kind::Step => {}
        }
        Ok(())
    }

    /// Keep the answer of a finished analysis.
    pub(crate) fn instrument_result(&mut self, tag: Tag, o: Outcome) {
        let Some(r) = o.res.map(Rc::new) else {
            if !o.err.is_empty() {
                self.inst.err = o.err
            }
            return;
        };
        let i = &mut self.inst;
        match tag {
            Tag::Ac => i.ac = Some(r),
            Tag::Dc => i.dc = Some(r),
            Tag::Param(k) => i.sweep.push((fmt(i.vals.get(k).copied().unwrap_or(0.0), ""), r)),
            Tag::Monte(_) => i.monte.push(r),
            Tag::Truth => {
                if let Some((tt, rows)) = &mut i.truth {
                    let high = |k: usize, p: &Part| {
                        Levels::of(p).high(r.at_time(&r.pin_v(p, 0), (k as f64 + 0.92) * tt.slot))
                    };
                    *rows = (0..tt.rows).map(|k| tt.outs.iter().map(|p| high(k, p)).collect()).collect()
                }
            }
            Tag::Theory(k) => self.theory_got(k, r),
            Tag::Live => {}
        }
    }

    /// Whether the open instrument runs its own analysis when asked.
    pub fn needs_measure(&self) -> bool {
        matches!(
            self.inst.kind,
            Kind::Bode | Kind::Dc | Kind::Param | Kind::Monte | Kind::Truth | Kind::Theory
        )
    }

    /// What the open instrument shows now.
    pub fn figure(&self) -> Figure {
        let none = hint(
            "Selecciona un componente para ver sus señales, y márcalas en su panel para dejarlas fijas aquí",
            "Select a part to see its signals, and tick them in its panel to keep them here",
        );
        let i = &self.inst;
        match i.kind {
            Kind::Scope | Kind::Logic => {
                let digital = i.kind == Kind::Logic;
                let mut lines = self.time_lines();
                lines.retain(|l| !digital || l.unit == "V");
                if lines.is_empty() {
                    return none;
                }
                Figure::Chart(Chart { lines, xunit: "s", digital, live: true, ..Default::default() })
            }
            Kind::Meter => self.meter().map_or(none, Figure::Table),
            Kind::Spectrum => self.spectrum().map_or(none, Figure::Chart),
            Kind::Bode => self.bode(),
            Kind::Xy => {
                let ls = self.time_lines();
                if ls.len() < 2 {
                    return hint(
                        "Marca dos señales en el panel de sus componentes",
                        "Tick two signals in the panel of their parts",
                    );
                }
                let ix = i.x.min(ls.len() - 1);
                let x = ls[ix].clone();
                let xunit = self.channels().iter().find(|c| c.name == x.name).map_or("", |c| c.unit);
                let rest = ls.into_iter().enumerate().filter(|l| l.0 != ix);
                let lines = rest.map(|(_, l)| Line { x: x.y.clone(), ..l }).collect();
                Figure::Chart(Chart {
                    lines,
                    xunit,
                    notes: vec![format!("X: {}", x.name)],
                    ..Default::default()
                })
            }
            Kind::Param => {
                if i.sweep.is_empty() {
                    return hint(
                        "Elige qué valor cambia y entre qué límites, y presiona Medir",
                        "Choose which value changes and its limits, then press Measure",
                    );
                }
                let mut lines = vec![];
                for (j, (v, r)) in i.sweep.iter().enumerate() {
                    if let Some(l) = self.lines(r).into_iter().next() {
                        lines.push(Line { name: format!("{} @ {v}", l.name), tone: j % 8, ..l })
                    }
                }
                Figure::Chart(Chart { lines, xunit: "s", ..Default::default() })
            }
            Kind::Monte => self.tolerances(),
            Kind::Dc => {
                let Some(r) = &i.dc else {
                    return hint(
                        "Una fuente recorre un rango y se mide el resultado en reposo",
                        "A source sweeps a range and the settled result is measured",
                    );
                };
                let current = self.part(&i.src).map_or(false, |p| p.ty == "isrc");
                let lines = self.lines(r);
                Figure::Chart(Chart { lines, xunit: if current { "A" } else { "V" }, ..Default::default() })
            }
            Kind::Truth => self.truth_table(),
            Kind::Theory => self.theory_figure(),
            Kind::Step => self.step_figure().map_or(none, Figure::Chart),
        }
    }

    fn meter(&self) -> Option<Table> {
        let ls = self.time_lines();
        if ls.is_empty() {
            return None;
        }
        let head = [
            t("Señal", "Signal"),
            t("Ahora", "Now"),
            t("Mín", "Min"),
            t("Máx", "Max"),
            t("Pico a pico", "Peak-peak"),
            t("Promedio", "Mean"),
            "RMS",
            t("Frecuencia", "Frequency"),
            t("Ciclo", "Duty"),
            t("Subida", "Rise"),
        ];
        let or = |v: Option<String>| v.unwrap_or("—".into());
        let row = |l: &Line| {
            let s = stats(&l.x, &l.y);
            let now = interp(&l.x, &l.y, self.sim.now);
            let mut r = vec![l.name.clone()];
            r.extend([now, s.min, s.max, s.max - s.min, s.avg, s.rms].map(|v| fmt(v, &l.unit)));
            r.push(or(s.freq.map(|f| fmt(f, "Hz"))));
            r.push(or(s.duty.map(|d| format!("{:.0}%", d * 100.0))));
            r.push(or(s.rise.map(|d| fmt(d, "s"))));
            r
        };
        Some(Table {
            head: head.map(String::from).to_vec(),
            rows: ls.iter().map(row).collect(),
            ..Default::default()
        })
    }

    fn spectrum(&self) -> Option<Chart> {
        let r = self.sim.res.clone()?;
        let (mut lines, mut notes) = (vec![], vec![]);
        for l in self.time_lines() {
            let sp = analysis::spectrum(&l.x, &l.y, r.t[0], r.end, 13);
            let h = l.x.partition_point(|x| *x < r.end * 0.4);
            let f0 = stats(&l.x[h..], &l.y[h..]).freq.or(stats(&l.x, &l.y).freq);
            if let Some(d) = f0.and_then(|f| analysis::thd(&l.x, &l.y, f)) {
                notes.push(format!("{}: {}  THD {:.2}%", l.name, fmt(f0.unwrap(), "Hz"), d * 100.0))
            }
            let top = f0.map_or(f64::MAX, |f| f * 40.0);
            let keep: Vec<(f64, f64)> = sp.into_iter().take_while(|q| q.0 <= top).collect();
            let x = Rc::new(keep.iter().map(|q| q.0).collect());
            let y = Rc::new(keep.iter().map(|q| q.1).collect());
            lines.push(Line { x, y, ..l })
        }
        if lines.is_empty() {
            return None;
        }
        Some(Chart { lines, xunit: "Hz", notes, ..Default::default() })
    }

    fn bode(&self) -> Figure {
        let Some(r) = &self.inst.ac else {
            return hint(
                "Elige la fuente de entrada y presiona Medir. La salida es lo que tengas seleccionado o marcado.",
                "Pick the input source and press Measure. The output is whatever is selected or ticked.",
            );
        };
        let mut lines = vec![];
        for (i, c) in self.channels().into_iter().enumerate() {
            if let Some((m, phase)) = r.trace_ac(&c.part, &c.sig) {
                let db: Vec<f64> = m.iter().map(|v| 20.0 * v.max(1e-15).log10()).collect();
                for (unit, y) in [("dB", db), ("°", phase)] {
                    lines.push(Line {
                        name: c.name.clone(),
                        unit: unit.into(),
                        tone: i % 8,
                        x: r.t.clone(),
                        y: Rc::new(y),
                        faint: false,
                    })
                }
            }
        }
        if lines.is_empty() {
            return hint(
                "Selecciona la pieza donde quieres medir la salida",
                "Select the part where the output is",
            );
        }
        let mut notes = vec![cutoff(&lines[0])];
        notes.extend(margins(&lines[0], &lines[1]));
        Figure::Chart(Chart { lines, xunit: "Hz", log: true, raw: true, notes, ..Default::default() })
    }

    fn tolerances(&self) -> Figure {
        let runs = &self.inst.monte;
        if runs.is_empty() {
            return hint(
                "Cada corrida cambia las resistencias, capacitores y bobinas dentro de su tolerancia. Presiona Medir.",
                "Each run changes resistors, capacitors and inductors within tolerance. Press Measure.",
            );
        }
        let mut lines = vec![];
        let mut peaks = vec![];
        for r in runs {
            let ls = self.lines(r);
            if let Some(l) = ls.first() {
                peaks.push(l.y.iter().fold(f64::NEG_INFINITY, |m, x| m.max(*x)))
            }
            lines.extend(ls.into_iter().take(4).map(|l| Line { faint: true, ..l }))
        }
        let Some(first) = lines.first() else {
            return hint("Selecciona la pieza que quieres observar", "Select the part to watch");
        };
        let n = peaks.len() as f64;
        let mean = peaks.iter().sum::<f64>() / n;
        let sd = (peaks.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
        let note = format!(
            "{}: {} {} ± {} ({} {})",
            first.name,
            t("máximo", "maximum"),
            fmt(mean, &first.unit),
            fmt(sd, &first.unit),
            peaks.len(),
            t("corridas", "runs")
        );
        Figure::Chart(Chart { lines, xunit: "s", notes: vec![note], ..Default::default() })
    }

    fn truth_table(&self) -> Figure {
        let Some((tt, rows)) = &self.inst.truth else {
            return hint(
                "Necesita entradas lógicas y sondas lógicas en la hoja. Presiona Medir.",
                "Needs logic inputs and logic probes on the sheet. Press Measure.",
            );
        };
        let name = |p: &Part| Some(p.s("name")).filter(|n| !n.is_empty()).unwrap_or(p.id.clone());
        let bit = |b: bool| if b { "1" } else { "0" }.to_string();
        let n = tt.ins.len();
        let row = |(k, r): (usize, &Vec<bool>)| {
            let ins = (0..n).map(|i| bit((k >> (n - 1 - i)) & 1 == 1));
            ins.chain(r.iter().map(|b| bit(*b))).collect()
        };
        let head: Vec<String> = tt.ins.iter().chain(&tt.outs).map(name).collect();
        let out = self.inst.x.min(tt.outs.len().saturating_sub(1));
        let (mut notes, mut karnaugh) = (vec![], None);
        if !rows.is_empty() {
            let ones: Vec<usize> = (0..rows.len()).filter(|k| rows[*k].get(out) == Some(&true)).collect();
            (notes, karnaugh) = minimal(&head[..n], &ones);
            notes[0].insert_str(0, &format!("{}: ", head[n + out]))
        }
        let rows = rows.iter().enumerate().map(row).collect();
        Figure::Table(Table { head, rows, notes, karnaugh, ..Default::default() })
    }
    /// Outputs of the last truth table, to choose which one to minimise.
    pub fn truth_outs(&self) -> Vec<String> {
        let name = |p: &Part| Some(p.s("name")).filter(|n| !n.is_empty()).unwrap_or(p.id.clone());
        self.inst.truth.as_ref().map_or(vec![], |x| x.0.outs.iter().map(name).collect())
    }
}

/// Stability margins, when the curve is an open loop that crosses 0 dB or −180°.
fn margins(db: &Line, phase: &Line) -> Vec<String> {
    let m = control::margins(&db.x, &db.y, &phase.y);
    let mut out = vec![];
    if let (Some(g), Some(f)) = (m.gain_db, m.f180) {
        out.push(format!("{} {g:.1} dB @ {}", t("Margen de ganancia", "Gain margin"), fmt(f, "Hz")))
    }
    if let (Some(p), Some(f)) = (m.phase_deg, m.fc) {
        out.push(format!("{} {p:.1}° @ {}", t("Margen de fase", "Phase margin"), fmt(f, "Hz")))
    }
    out
}

/// Peak gain and the frequencies where it has fallen 3 dB.
fn cutoff(l: &Line) -> String {
    let m = l.y.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let i = l.y.iter().position(|v| *v == m).unwrap_or(0);
    let edge = m - 3.0103;
    let between = |a: usize, b: usize| {
        let k = (edge - l.y[a]) / (l.y[b] - l.y[a]);
        fmt((l.x[a].ln() + k * (l.x[b].ln() - l.x[a].ln())).exp(), "Hz")
    };
    let high = (i + 1..l.y.len()).find(|j| l.y[*j] < edge).map(|j| between(j - 1, j));
    let low = (0..i).rev().find(|j| l.y[*j] < edge).map(|j| between(j, j + 1));
    // adding zero turns a rounded "-0.0" into "0.0"
    let top = (m * 10.0).round() / 10.0 + 0.0;
    let mut s = format!("{} {top:.1} dB", t("Ganancia máxima", "Peak gain"));
    if let Some(f) = low {
        s += &format!("   −3 dB {} {f}", t("abajo", "low"))
    }
    if let Some(f) = high {
        s += &format!("   −3 dB {} {f}", t("arriba", "high"))
    }
    s
}
