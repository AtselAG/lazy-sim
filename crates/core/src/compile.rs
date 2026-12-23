//! From the drawing to a SPICE deck: node numbering, analysis cards, and the wire-current solution that
//! ngspice does not give (it has no notion of wires).
use crate::{
    doc::*,
    parts::{self, Dev, Events, Net, Timeline},
    util::*,
};
use std::collections::{BTreeSet, HashMap, HashSet};
#[derive(Default)]
struct Uf {
    ix: HashMap<Pt, usize>,
    p: Vec<usize>,
}
impl Uf {
    fn id(&mut self, a: Pt) -> usize {
        let n = self.p.len();
        let i = *self.ix.entry(a).or_insert(n);
        if i == n {
            self.p.push(n)
        }
        i
    }
    fn root(&mut self, mut a: usize) -> usize {
        while self.p[a] != a {
            self.p[a] = self.p[self.p[a]];
            a = self.p[a]
        }
        a
    }
    fn find(&mut self, a: Pt) -> usize {
        let i = self.id(a);
        self.root(i)
    }
    fn join(&mut self, a: Pt, b: Pt) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.p[a] = b
        }
    }
}
/// Node name of every pin and wire end ("0" is ground).
#[derive(Default, Clone)]
pub struct NetMap {
    pub of: HashMap<Pt, String>,
    pub grounds: HashSet<Pt>,
    pub note: String,
}
pub fn nets_of(comps: &[Part], wires: &[Wire]) -> NetMap {
    let mut u = Uf::default();
    for w in wires {
        u.join(w.a(), w.b())
    }
    let mut named: HashMap<String, Pt> = HashMap::new();
    let mut m = NetMap::default();
    let mut gnd = vec![];
    let mut any_ref = false;
    let mut order = vec![];
    let mut first: Option<(bool, Pt, String)> = None;
    for w in wires {
        order.push(w.a());
        order.push(w.b())
    }
    for p in comps {
        let Some(d) = parts::get(&p.ty) else { continue };
        for k in 0..d.pins.len() {
            let q = d.pin(p, k);
            u.id(q);
            order.push(q)
        }
        if p.ty == "label" {
            let n = p.s("name").trim().to_lowercase();
            let q = d.pin(p, 0);
            m.grounds.insert(q);
            if !n.is_empty() {
                if matches!(n.as_str(), "gnd" | "0") {
                    gnd.push(q)
                }
                if let Some(o) = named.get(&n) {
                    u.join(*o, q)
                } else {
                    named.insert(n, q);
                }
            }
        }
        if p.ty == "ground" {
            let q = d.pin(p, 0);
            gnd.push(q);
            m.grounds.insert(q);
        }
        any_ref |= d.gnd_ref;
        if !d.no_sim && !d.pins.is_empty() && (first.is_none() || (d.source && !first.as_ref().unwrap().0)) {
            first = Some((d.source, d.pin(p, if d.pins.len() > 1 { 1 } else { 0 }), p.id.clone()))
        }
    }
    if gnd.is_empty() && !any_ref {
        if let Some((src, q, id)) = first {
            gnd.push(q);
            m.note = format!(
                "{} {} {id}. {}",
                t("No hay tierra, así que 0 V es", "There is no ground, so 0 V is"),
                if src {
                    t("el negativo de", "the negative terminal of")
                } else {
                    t("el segundo pin de", "the second pin of")
                },
                t(
                    "Agrega una tierra para elegir tu referencia.",
                    "Add a ground to choose your own reference."
                )
            )
        }
    }
    let roots: HashSet<usize> = gnd.iter().map(|q| u.find(*q)).collect();
    let mut names: HashMap<usize, String> = HashMap::new();
    for q in order {
        let r = u.find(q);
        let n = names.len() + 1;
        let s = if roots.contains(&r) {
            "0".into()
        } else {
            names.entry(r).or_insert_with(|| format!("n{n}")).clone()
        };
        m.of.insert(q, s);
    }
    m
}
/// Split wires wherever a pin or another wire end touches them, and drop duplicates.
pub fn normalize(doc: &mut Doc) -> HashMap<u32, Vec<u32>> {
    let mut next = doc.wires.iter().map(|w| w.id).max().unwrap_or(0) + 1;
    let mut seen_id = HashSet::new();
    for w in &mut doc.wires {
        if w.id == 0 || !seen_id.insert(w.id) {
            w.id = next;
            next += 1;
            seen_id.insert(w.id);
        }
    }
    let mut pts: HashSet<Pt> = HashSet::new();
    for w in &doc.wires {
        pts.insert(w.a());
        pts.insert(w.b());
    }
    for p in &doc.comps {
        if let Some(d) = parts::get(&p.ty) {
            for k in 0..d.pins.len() {
                pts.insert(d.pin(p, k));
            }
        }
    }
    let mut out: Vec<Wire> = vec![];
    let mut from: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut seen = HashSet::new();
    for w in &doc.wires {
        if w.a() == w.b() {
            continue;
        }
        let mut cuts: Vec<Pt> = pts.iter().copied().filter(|p| on_seg(*p, w)).collect();
        let d = |p: &Pt| (p.0 - w.x1).pow(2) + (p.1 - w.y1).pow(2);
        cuts.sort_by_key(d);
        cuts.push(w.b());
        let mut a = w.a();
        for (i, b) in cuts.into_iter().enumerate() {
            let id = if i == 0 {
                w.id
            } else {
                next += 1;
                next - 1
            };
            let k = if a < b { (a, b) } else { (b, a) };
            if seen.insert(k) {
                out.push(Wire { id, x1: a.0, y1: a.1, x2: b.0, y2: b.1, c: w.c });
                from.entry(w.id).or_default().push(id)
            }
            a = b
        }
    }
    doc.wires = out;
    from
}
/// Is p strictly inside the segment?
pub fn on_seg(p: Pt, w: &Wire) -> bool {
    let c = (w.x2 - w.x1) as i64 * (p.1 - w.y1) as i64 - (w.y2 - w.y1) as i64 * (p.0 - w.x1) as i64;
    if c != 0 {
        return false;
    }
    let d = (p.0 - w.x1) as i64 * (w.x2 - w.x1) as i64 + (p.1 - w.y1) as i64 * (w.y2 - w.y1) as i64;
    let l = ((w.x2 - w.x1) as i64).pow(2) + ((w.y2 - w.y1) as i64).pow(2);
    d > 0 && d < l
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Tran,
    Op,
    Ac {
        src: String,
        f0: f64,
        f1: f64,
    },
    /// One frequency, with every sine source of that frequency on at its own amplitude and phase
    Phasor {
        f: f64,
    },
    Dc {
        id: String,
        from: f64,
        to: f64,
    },
}
/// What a chip's program needs to know about the circuit around it.
#[derive(Clone, Debug, Default)]
pub struct ChipCtx {
    pub id: String,
    pub ty: String,
    pub code: String,
    pub nets: HashMap<u16, String>,
    pub vcc: String,
    pub gnd: String,
    pub rst: Vec<String>,
    pub devs: Vec<Dev>,
    pub periph: Vec<Periph>,
}
/// A bus device that shows what the program sent to it.
#[derive(Clone, Debug)]
pub struct Periph {
    pub part: String,
    pub kind: &'static str,
    pub addr: i64,
    pub a: Option<u16>,
    pub b: Option<u16>,
}
#[derive(Default, Clone)]
pub struct Job {
    pub netlist: String,
    pub title: String,
    pub end: f64,
    pub pin_net: HashMap<(String, usize), String>,
    pub wire_net: HashMap<u32, String>,
    pub note: String,
    pub chips: Vec<ChipCtx>,
    pub loops: Vec<String>,
    pub empty: bool,
    pub missing: Vec<String>,
}
pub type Pins = HashMap<String, HashMap<u16, Timeline>>;
pub struct Run<'a> {
    pub kind: Kind,
    pub end: Option<f64>,
    pub ev: &'a Events,
    pub pins: &'a Pins,
}
thread_local! { static NO_EV: Events = HashMap::new(); }
/// Time window that shows a few cycles or time constants of this circuit.
pub fn auto_window(doc: &Doc) -> f64 {
    let ds: Vec<_> = doc.comps.iter().filter_map(|p| parts::get(&p.ty).map(|d| (p, d))).collect();
    if ds.iter().any(|x| x.1.chip.is_some()) {
        return 2.0;
    }
    if ds
        .iter()
        .any(|x| matches!(x.0.ty.as_str(), "motor" | "servo" | "contactor" | "tonrelay" | "toffrelay"))
    {
        return ds
            .iter()
            .filter(|x| matches!(x.0.ty.as_str(), "tonrelay" | "toffrelay"))
            .fold(1.0, |m: f64, x| m.max(2.5 * x.0.q("t", 1e-3)));
    }
    let mut f = f64::INFINITY;
    let mut cyc = 5.0f64;
    for (p, d) in &ds {
        if let Some(q) = d.freq {
            f = f.min(q(p));
            cyc = cyc.max(d.cycles)
        }
    }
    if f.is_finite() {
        return cyc / f;
    }
    let rs: Vec<f64> = doc
        .comps
        .iter()
        .filter(|p| matches!(p.ty.as_str(), "resistor" | "lamp" | "pot" | "buzzer"))
        .map(|p| p.q("r", 1e-3).ln())
        .collect();
    let r = if rs.is_empty() { 1000.0 } else { (rs.iter().sum::<f64>() / rs.len() as f64).exp() };
    let mut tau = 0.0f64;
    for p in &doc.comps {
        match p.ty.as_str() {
            "capacitor" | "cpol" => tau = tau.max(p.q("c", 1e-15) * r),
            "inductor" => tau = tau.max(p.q("l", 1e-12) / r),
            _ => {}
        }
    }
    let slow = ds.iter().filter_map(|x| parts::control::tau(x.0)).fold(0.0, f64::max);
    let t0 = ds.iter().map(|x| parts::control::start(x.0)).fold(0.0, f64::max);
    if slow > 0.0 || t0 > 0.0 {
        return (t0 + (7.0 * slow).max(5.0 * tau)).max(2.0 * t0).clamp(1e-6, 1e4);
    }
    if tau > 0.0 {
        (5.0 * tau).clamp(1e-6, 100.0)
    } else {
        10e-3
    }
}
pub fn window(doc: &Doc) -> f64 {
    match parse_si(&doc.opts.win) {
        Some(x) if x > 0.0 => x.clamp(1e-9, 1e4),
        _ => auto_window(doc),
    }
}
pub fn compile(doc: &Doc, run: &Run) -> Job {
    let mut j = Job::default();
    let simmed = |p: &Part| parts::get(&p.ty).map_or(false, |d| !d.no_sim);
    if !doc.comps.iter().any(simmed) {
        j.empty = true;
        return j;
    }
    let nm = nets_of(&doc.comps, &doc.wires);
    j.note = nm.note.clone();
    for w in &doc.wires {
        j.wire_net.insert(w.id, nm.of[&w.a()].clone());
    }
    let end = run.end.unwrap_or_else(|| window(doc));
    j.end = end;
    let mut tau = (end / 4000.0).clamp(2e-8, 5e-5);
    if doc.comps.iter().any(|p| parts::get(&p.ty).map_or(false, |d| d.chip.is_some())) {
        tau = tau.min(3e-7)
    }
    let mut models = BTreeSet::new();
    let mut lines: Vec<String> = vec![];
    let mut step = end / 500.0;
    let mut srcs = Uf::default();
    let mut nid: HashMap<String, i32> = HashMap::new();
    let mut idx = 0;
    for p in &doc.comps {
        let Some(d) = parts::get(&p.ty) else {
            j.missing.push(p.ty.clone());
            continue;
        };
        if d.no_sim {
            continue;
        }
        let id = p.id.to_lowercase();
        let nets: Vec<String> = (0..d.pins.len()).map(|k| nm.of[&d.pin(p, k)].clone()).collect();
        for (k, n) in nets.iter().enumerate() {
            j.pin_net.insert((p.id.clone(), k), n.clone());
        }
        let mut n = vec![];
        for (k, net) in nets.iter().enumerate() {
            if d.two && k == 1 {
                n.push(net.clone());
                continue;
            }
            let x = format!("x_{id}_{k}");
            lines.push(format!("va_{id}_{k} {net} {x} 0"));
            n.push(x)
        }
        if let Some((a, b)) = d.vsrc {
            let mut key = |s: &str| {
                let q = nid.len() as i32;
                (*nid.entry(s.to_string()).or_insert(q), 0)
            };
            let (ka, kb) = (key(&nets[a]), key(if b == usize::MAX { "0" } else { &nets[b] }));
            if srcs.find(ka) == srcs.find(kb) {
                let x = format!("xl_{id}");
                lines.push(format!("r_{id}loop {} {x} 1e-3", n[a]));
                n[a] = x;
                j.loops.push(p.id.clone())
            } else {
                srcs.join(ka, kb)
            }
        }
        let mut c = Net {
            p,
            id: id.clone(),
            n,
            tau,
            t_end: end,
            win: end,
            ev: run.ev,
            pins: run.pins.get(&p.id),
            models: &mut models,
            out: &mut lines,
            idx,
            lev: parts::levels::Levels::of(p),
        };
        parts::levels::emit(&d, &mut c);
        idx += 1;
        if let Some(f) = d.tmax {
            step = step.min(f(p))
        }
        if let Some(ch) = &d.chip {
            j.chips.push(ChipCtx {
                id: p.id.clone(),
                ty: p.ty.clone(),
                code: p.s("code"),
                nets: ch.io.iter().map(|o| (o.0, nets[o.1].clone())).collect(),
                vcc: nets[ch.vcc[0]].clone(),
                gnd: nets[ch.gnd[0]].clone(),
                rst: ch.rst.iter().map(|k| nets[*k].clone()).collect(),
                devs: vec![],
                periph: vec![],
            })
        }
    }
    for c in &mut j.chips {
        let near = |net: &str| {
            if net == "0" {
                None
            } else {
                c.nets.iter().filter(|x| x.1 == net).map(|x| *x.0).min()
            }
        };
        let (mut devs, mut per) = (vec![], vec![]);
        for p in &doc.comps {
            let Some(d) = parts::get(&p.ty) else { continue };
            let g = |k: usize| near(&j.pin_net[&(p.id.clone(), k)]);
            if let Some(f) = d.bus {
                if let Some(x) = f(p, &g) {
                    devs.push(x)
                }
            }
            if let Some(k) = d.periph {
                let (a, b) = match k {
                    "neo" => (g(1), None),
                    "oled" => (g(3), g(2)),
                    _ => (g(2), g(3)),
                };
                if a.is_some() {
                    let s = p.s("addr");
                    let s = s.trim().to_lowercase();
                    per.push(Periph {
                        part: p.id.clone(),
                        kind: k,
                        addr: s.strip_prefix("0x").map_or_else(
                            || s.parse().unwrap_or(0),
                            |h| i64::from_str_radix(h, 16).unwrap_or(0),
                        ),
                        a,
                        b,
                    })
                }
            }
        }
        c.devs = devs;
        c.periph = per
    }
    let mut nets: Vec<&String> = nm.of.values().filter(|n| *n != "0").collect();
    nets.sort();
    nets.dedup();
    for n in nets {
        lines.push(format!("r_sh_{n} {n} 0 1e12"))
    }
    let step = step.max(end / 40000.0);
    // Keep only what the screen can show: node voltages, pin currents and each part's own state (halves the run time of big circuits).
    let mut keep: Vec<String> = j.pin_net.values().filter(|n| *n != "0").map(|n| format!("v({n})")).collect();
    keep.sort();
    keep.dedup();
    keep.extend(
        lines.iter().filter(|l| l.starts_with("va_")).map(|l| format!("i({})", l.split(' ').next().unwrap())),
    );
    for p in &doc.comps {
        let id = p.id.to_lowercase();
        for pre in ["q", "w", "p", "k", "h"] {
            let n = format!("{pre}_{id}");
            if lines.iter().any(|l| l.split(' ').skip(1).take(4).any(|t| t == n)) {
                keep.push(format!("v({n})"))
            }
        }
    }
    for c in keep.chunks(12) {
        lines.push(format!(".save {}", c.join(" ")))
    }
    if let Kind::Ac { src, .. } = &run.kind {
        let (a, b) = (format!("v_{} ", src.to_lowercase()), format!("i_{} ", src.to_lowercase()));
        for l in &mut lines {
            if l.starts_with(&a) || l.starts_with(&b) {
                l.push_str(" ac 1")
            }
        }
    }
    if let Kind::Phasor { f } = &run.kind {
        for l in &mut lines {
            if let Some(s) = own_phasor(l, *f) {
                l.push_str(&s)
            }
        }
    }
    let card = match &run.kind {
        Kind::Tran => format!(
            ".tran {} {} 0 {}{}",
            e(step),
            e(end),
            e(step),
            if doc.opts.start == "steady" { "" } else { " uic" }
        ),
        Kind::Op => ".op".into(),
        Kind::Ac { f0, f1, .. } => format!(".ac dec 60 {} {}", e(*f0), e(*f1)),
        Kind::Phasor { f } => format!(".ac lin 1 {0} {0}", e(*f)),
        Kind::Dc { id, from, to } => {
            let l = id.to_lowercase();
            let el = ["v_", "i_", "r_"]
                .iter()
                .map(|p| format!("{p}{l}"))
                .find(|n| lines.iter().any(|x| x.starts_with(&format!("{n} "))))
                .unwrap_or_else(|| format!("v_{l}"));
            let (a, b) = if from <= to { (*from, *to) } else { (*to, *from) };
            format!(".dc {el} {} {} {}", e(a), e(b), e(((b - a) / 200.0).max(1e-9)))
        }
    };
    let h = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        lines.hash(&mut h);
        card.hash(&mut h);
        h.finish() as u32
    };
    j.title = format!("simrun{h}");
    let mut s = vec![j.title.clone()];
    s.extend(models);
    s.extend(lines.iter().filter(|l| l.starts_with('.')).cloned());
    // cshunt: 0.1 pF from every node to ground. Without it a MOSFET that switches a coil often ends in "timestep
    // too small". With logic it does the opposite: ideal gates then fight the tiny capacitors at every edge.
    let shunt = lines.iter().any(|l| l.starts_with("l_")) && !lines.iter().any(|l| l.contains(" g_"));
    s.extend(lines.into_iter().filter(|l| !l.starts_with('.')));
    let mut o = String::from(".option method=gear");
    if shunt {
        o += " cshunt=1e-13"
    }
    if !j.chips.is_empty() {
        o += " reltol=0.002 itl4=40"
    }
    s.push(o);
    s.push(card);
    s.push(".end".into());
    j.netlist = s.join("\n").to_lowercase();
    j
}
/// The `ac` value of a source line written as `sin(offset amplitude frequency 0 0 phase)`, if it runs at `f`.
fn own_phasor(l: &str, f: f64) -> Option<String> {
    if !l.starts_with("v_") {
        return None;
    }
    let i = l.find(" sin(")?;
    let v: Vec<f64> =
        l[i + 5..].trim_end_matches(')').split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if v.len() == 6 && (v[2] - f).abs() <= 1e-5 * f {
        Some(format!(" ac {} {}", e(v[1]), e(v[5])))
    } else {
        None
    }
}
/// Current in every wire as a combination of pin currents: Kirchhoff on each island, wires as equal resistors per length.
pub fn wire_currents(doc: &Doc) -> HashMap<u32, Vec<(String, f64)>> {
    let mut out = HashMap::new();
    let nm = nets_of(&doc.comps, &doc.wires);
    let mut u = Uf::default();
    for w in &doc.wires {
        u.join(w.a(), w.b())
    }
    let mut groups: HashMap<usize, Vec<Wire>> = HashMap::new();
    for w in &doc.wires {
        let r = u.find(w.a());
        groups.entry(r).or_default().push(*w)
    }
    let mut at: HashMap<Pt, Vec<(String, f64)>> = HashMap::new();
    for p in &doc.comps {
        let Some(d) = parts::get(&p.ty) else { continue };
        if d.no_sim {
            continue;
        }
        for k in 0..d.pins.len() {
            at.entry(d.pin(p, k)).or_default().push((
                format!("i(va_{}_{})", p.id.to_lowercase(), if d.two { 0 } else { k }),
                if d.two && k == 1 { 1.0 } else { -1.0 },
            ))
        }
    }
    for ws in groups.values() {
        let mut keys: Vec<Pt> = vec![];
        for w in ws {
            for q in [w.a(), w.b()] {
                if !keys.contains(&q) {
                    keys.push(q)
                }
            }
        }
        let mut fixed: HashSet<Pt> = keys.iter().copied().filter(|k| nm.grounds.contains(k)).collect();
        if fixed.is_empty() {
            fixed.insert(keys[0]);
        }
        let free: Vec<Pt> = keys.into_iter().filter(|k| !fixed.contains(k)).collect();
        let fi: HashMap<Pt, usize> = free.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let m = free.len();
        if m == 0 || m > 600 {
            continue;
        }
        let mut a = vec![vec![0.0f64; 2 * m]; m];
        for (i, r) in a.iter_mut().enumerate() {
            r[m + i] = 1.0
        }
        let len = |w: &Wire| ((w.x2 - w.x1) as f64).hypot((w.y2 - w.y1) as f64);
        for w in ws {
            let g = 1.0 / len(w);
            let (i, k) = (fi.get(&w.a()).copied(), fi.get(&w.b()).copied());
            if let Some(i) = i {
                a[i][i] += g
            }
            if let Some(k) = k {
                a[k][k] += g
            }
            if let (Some(i), Some(k)) = (i, k) {
                a[i][k] -= g;
                a[k][i] -= g
            }
        }
        let mut ok = true;
        for c in 0..m {
            let piv = (c..m).max_by(|x, y| a[*x][c].abs().total_cmp(&a[*y][c].abs())).unwrap();
            if a[piv][c].abs() < 1e-12 {
                ok = false;
                break;
            }
            a.swap(c, piv);
            let d = a[c][c];
            for v in a[c].iter_mut() {
                *v /= d
            }
            let row = a[c].clone();
            for (r, line) in a.iter_mut().enumerate() {
                if r != c {
                    let f = line[c];
                    if f != 0.0 {
                        for (x, y) in line.iter_mut().zip(&row) {
                            *x -= f * y
                        }
                    }
                }
            }
        }
        if !ok {
            continue;
        }
        for w in ws {
            let (ia, ib) = (fi.get(&w.a()), fi.get(&w.b()));
            let mut t = vec![];
            for (u, k) in free.iter().enumerate() {
                let Some(pl) = at.get(k) else { continue };
                let c = (ia.map_or(0.0, |i| a[*i][m + u]) - ib.map_or(0.0, |i| a[*i][m + u])) / len(w);
                if c.abs() > 1e-9 {
                    for (n, s) in pl {
                        t.push((n.clone(), c * s))
                    }
                }
            }
            out.insert(w.id, t);
        }
    }
    out
}
