//! One finished analysis: raw vectors from ngspice plus the maps that relate them to parts and wires.
use crate::{
    doc::*,
    parts::{self, Def, Frame, Post, Sig},
    util::*,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
pub type V = Rc<Vec<f64>>;
/// What the engine returns. `im` is filled only by AC analysis.
#[derive(Clone, Default, Debug)]
pub struct Raw {
    pub names: Vec<String>,
    pub re: Vec<Vec<f64>>,
    pub im: Vec<Vec<f64>>,
    pub errors: Vec<String>,
    pub ms: f64,
    pub title: String,
}
#[derive(Default, Clone)]
pub struct Res {
    pub t: V,
    pub vec: HashMap<String, V>,
    pub im: HashMap<String, V>,
    pub pin_net: HashMap<(String, usize), String>,
    pub wire_net: HashMap<u32, String>,
    pub wire_coef: HashMap<u32, Vec<(String, f64)>>,
    pub frames: HashMap<String, Vec<(f64, Frame)>>,
    pub end: f64,
    pub imax: f64,
    pub iref: f64,
    pub vmax: f64,
    zero: V,
    cum: RefCell<HashMap<String, V>>,
}
impl Res {
    pub fn new(mut raw: Raw, end: f64) -> Res {
        // a DC sweep names its scale v(v-sweep) or i(i-sweep); an operating point has no scale vector, so the first name is already a result
        if raw
            .names
            .first()
            .map_or(false, |n| (n.starts_with("v(") || n.starts_with("i(")) && !n.ends_with("-sweep)"))
        {
            raw.names.insert(0, "op".into());
            raw.re.insert(0, vec![0.0])
        }
        let mut it = raw.re.into_iter();
        let t: V = Rc::new(it.next().unwrap_or_default());
        let n = t.len();
        let names: Vec<String> = raw.names.iter().map(|s| s.to_lowercase()).collect();
        let vec = names.iter().skip(1).cloned().zip(it.map(Rc::new)).collect();
        let im = names.iter().skip(1).cloned().zip(raw.im.into_iter().skip(1).map(Rc::new)).collect();
        let end = t.last().copied().unwrap_or(end).min(end.max(1e-12));
        Res { t, vec, im, zero: Rc::new(vec![0.0; n]), end, ..Default::default() }
    }
    pub fn get(&self, name: &str) -> V {
        self.vec.get(name).cloned().unwrap_or_else(|| self.zero.clone())
    }
    pub fn net_of(&self, p: &Part, k: usize) -> Option<&String> {
        self.pin_net.get(&(p.id.clone(), k))
    }
    pub fn pin_v(&self, p: &Part, k: usize) -> V {
        match self.net_of(p, k) {
            Some(n) if n != "0" => self.get(&format!("v({n})")),
            _ => self.zero.clone(),
        }
    }
    pub fn pin_i_name(p: &Part, d: &Def, k: usize) -> String {
        format!("i(va_{}_{})", p.id.to_lowercase(), if d.two { 0 } else { k })
    }
    /// Waveform of a signal of a part, or None when the part is not in this result.
    pub fn trace(&self, p: &Part, s: &Sig) -> Option<V> {
        let d = parts::get(&p.ty)?;
        if let Sig::X(n) = s {
            return self.vec.get(n).cloned();
        }
        self.net_of(p, 0)?;
        let sub = |a: V, b: V| {
            if Rc::ptr_eq(&b, &self.zero) {
                a
            } else {
                Rc::new(a.iter().zip(b.iter()).map(|(x, y)| x - y).collect())
            }
        };
        let neg = |a: V| -> V { Rc::new(a.iter().map(|x| -x).collect()) };
        Some(match s {
            Sig::V(k) => self.pin_v(p, *k),
            Sig::Vd(a, b) => sub(self.pin_v(p, *a), self.pin_v(p, *b)),
            Sig::I(k) => {
                let v = self.get(&Self::pin_i_name(p, &d, *k));
                if d.two && *k == 1 {
                    neg(v)
                } else {
                    v
                }
            }
            Sig::Ni(k) => neg(self.get(&Self::pin_i_name(p, &d, *k))),
            Sig::X(_) => return None,
        })
    }
    /// Magnitude and phase (degrees) of a signal, for AC results.
    pub fn trace_ac(&self, p: &Part, s: &Sig) -> Option<(Vec<f64>, Vec<f64>)> {
        let mut o = Res {
            t: self.t.clone(),
            vec: self.im.clone(),
            pin_net: HashMap::new(),
            zero: self.zero.clone(),
            ..Default::default()
        };
        for ((id, k), n) in &self.pin_net {
            if *id == p.id {
                o.pin_net.insert((id.clone(), *k), n.clone());
            }
        }
        let (a, b) = (self.trace(p, s)?, o.trace(p, s)?);
        let mut last = 0.0f64;
        Some((
            a.iter().zip(b.iter()).map(|(x, y)| x.hypot(*y)).collect(),
            a.iter()
                .zip(b.iter())
                .enumerate()
                .map(|(i, (x, y))| {
                    let mut d = y.atan2(*x).to_degrees();
                    if i > 0 {
                        while d - last > 180.0 {
                            d -= 360.0
                        }
                        while d - last < -180.0 {
                            d += 360.0
                        }
                    }
                    last = d;
                    d
                })
                .collect(),
        ))
    }
    pub fn at_time(&self, a: &[f64], x: f64) -> f64 {
        interp(&self.t, a, x)
    }
    pub fn wire_i(&self, w: u32, x: f64) -> f64 {
        self.wire_coef.get(&w).map_or(0.0, |c| {
            c.iter().filter_map(|(n, k)| self.vec.get(n).map(|v| k * self.at_time(v, x))).sum()
        })
    }
    pub fn wire_v(&self, w: u32, x: f64) -> f64 {
        match self.wire_net.get(&w) {
            Some(n) if n != "0" => self.vec.get(&format!("v({n})")).map_or(0.0, |v| self.at_time(v, x)),
            _ => 0.0,
        }
    }
    fn cumulative(&self, key: &str, a: &[f64]) -> V {
        if let Some(c) = self.cum.borrow().get(key) {
            return c.clone();
        }
        let t = &self.t;
        let mut c = vec![0.0; a.len()];
        for i in 1..a.len() {
            c[i] = c[i - 1] + 0.5 * (a[i] + a[i - 1]) * (t[i] - t[i - 1])
        }
        let c: V = Rc::new(c);
        self.cum.borrow_mut().insert(key.into(), c.clone());
        c
    }
    /// Mean over the last `win` seconds before `x`.
    pub fn mean(&self, key: &str, a: &V, x: f64, win: f64) -> f64 {
        let t0 = (x - win).max(0.0);
        if x - t0 < 1e-9 || a.len() < 2 {
            return self.at_time(a, x);
        }
        let c = self.cumulative(key, a);
        let f = |q: f64| {
            let i = locate(&self.t, q);
            let j = (i + 1).min(a.len() - 1);
            let h = self.t[j] - self.t[i];
            let d = (q - self.t[i]).clamp(0.0, h.max(0.0));
            c[i] + if h > 0.0 { 0.5 * (2.0 * a[i] + (a[j] - a[i]) * d / h) * d } else { 0.0 }
        };
        (f(x) - f(t0)) / (x - t0)
    }
    pub fn frame(&self, id: &str, x: f64) -> Option<&Frame> {
        let f = self.frames.get(id)?;
        let i = f.partition_point(|q| q.0 <= x);
        if i == 0 {
            None
        } else {
            Some(&f[i - 1].1)
        }
    }
    /// Run part decoders and find the overall ranges once the maps are filled in.
    pub fn finish(&mut self, doc: &Doc) {
        for p in &doc.comps {
            let Some(d) = parts::get(&p.ty) else { continue };
            let Some(f) = d.post else { continue };
            if self.net_of(p, 0).is_none() || self.t.len() < 2 {
                continue;
            }
            let post = Post {
                t: &self.t,
                v: (0..d.pins.len()).map(|k| self.pin_v(p, k)).collect(),
                i: (0..d.pins.len()).map(|k| self.get(&Self::pin_i_name(p, &d, k))).collect(),
            };
            let o = f(p, &post);
            let id = p.id.to_lowercase();
            for (k, v) in o.vec {
                self.vec.insert(format!("d({id}.{k})"), Rc::new(v));
            }
            if !o.frames.is_empty() {
                self.frames.insert(p.id.clone(), o.frames);
            }
        }
        let (mut im, mut ir, mut vm) = (0.0f64, 0.0f64, 0.0f64);
        for (n, a) in &self.vec {
            if n.starts_with("i(va_") {
                let pk = a.iter().fold(0.0f64, |m, x| m.max(x.abs()));
                im = im.max(pk);
                let rms = stats(&self.t, a).rms;
                ir = ir.max(pk.min(1.5 * rms))
            }
        }
        for n in self.pin_net.values().collect::<std::collections::HashSet<_>>() {
            if let Some(a) = self.vec.get(&format!("v({n})")) {
                vm = a.iter().fold(vm, |m, x| m.max(x.abs()))
            }
        }
        self.imax = im.max(1e-12);
        self.iref = ir.max(1e-12);
        self.vmax = vm.max(1e-6);
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub min: f64,
    pub max: f64,
    pub avg: f64,
    pub rms: f64,
    pub freq: Option<f64>,
    pub duty: Option<f64>,
    pub rise: Option<f64>,
}
/// Measurements of a waveform, weighted by the uneven time steps.
pub fn stats(t: &[f64], a: &[f64]) -> Stats {
    let n = a.len().min(t.len());
    if n == 0 {
        return Stats::default();
    }
    let (mut mn, mut mx, mut s, mut q) = (f64::INFINITY, f64::NEG_INFINITY, 0.0, 0.0);
    for i in 0..n {
        mn = mn.min(a[i]);
        mx = mx.max(a[i]);
        if i > 0 {
            let d = t[i] - t[i - 1];
            s += 0.5 * (a[i] + a[i - 1]) * d;
            q += (a[i] * a[i] + a[i] * a[i - 1] + a[i - 1] * a[i - 1]) / 3.0 * d
        }
    }
    let d = t[n - 1] - t[0];
    let (avg, rms) = if d > 0.0 { (s / d, (q / d).max(0.0).sqrt()) } else { (a[0], a[0].abs()) };
    let mut o = Stats { min: mn, max: mx, avg, rms, ..Default::default() };
    let pp = mx - mn;
    if pp > 1e-9 && pp > 1e-4 * mx.abs().max(mn.abs()) {
        let (hi, lo) = (mn + 0.6 * pp, mn + 0.4 * pp);
        let mid = mn + 0.5 * pp;
        let mut up = a[0] > mid;
        let (mut r, mut f) = (vec![], vec![]);
        for i in 1..n {
            let x = |l: f64| t[i - 1] + (l - a[i - 1]) / (a[i] - a[i - 1]) * (t[i] - t[i - 1]);
            if !up && a[i] > hi {
                up = true;
                r.push(if a[i - 1] < mid { x(mid) } else { t[i] })
            } else if up && a[i] < lo {
                up = false;
                f.push(if a[i - 1] > mid { x(mid) } else { t[i] })
            }
        }
        if r.len() >= 2 {
            let per = (r[r.len() - 1] - r[0]) / (r.len() - 1) as f64;
            if per > 0.0 {
                o.freq = Some(1.0 / per);
                let (r0, r1) = (r[0], r[r.len() - 1]);
                let mut on = 0.0;
                for w in r.windows(2) {
                    if let Some(x) = f.iter().find(|x| **x > w[0] && **x <= w[1]) {
                        on += x - w[0]
                    }
                }
                o.duty = Some(on / (r1 - r0))
            }
        }
        let (l10, l90) = (mn + 0.1 * pp, mn + 0.9 * pp);
        let mut st = None;
        for i in 1..n {
            if a[i - 1] <= l10 && a[i] > l10 {
                st = Some(t[i - 1])
            }
            if a[i - 1] < l90 && a[i] >= l90 {
                if let Some(q) = st {
                    o.rise = Some(t[i] - q);
                    break;
                }
            }
        }
    }
    o
}
/// Readings of one part at one moment.
pub struct At<'a> {
    pub r: &'a Res,
    pub p: &'a Part,
    pub d: Rc<Def>,
    pub t: f64,
}
impl<'a> At<'a> {
    /// Whether a contact between two pins conducts at this instant. None when nothing tells.
    pub fn conducts(&self, a: usize, b: usize) -> Option<bool> {
        let (v, i) = ((self.v(a) - self.v(b)).abs(), self.i(a).abs());
        if i > 1e-8 && v < i {
            Some(true)
        } else if v > 1e-3 && i < v * 1e-6 {
            Some(false)
        } else {
            None
        }
    }
    /// State of a coil with hysteresis: on above `up`, off below `down`, and in between as it was.
    pub fn latched(&self, signal: &str, up: f64, down: f64) -> bool {
        let v = self.r.get(signal);
        let n = self.r.t.partition_point(|t| *t <= self.t).clamp(1, v.len().max(1));
        let last = v[..n.min(v.len())].iter().rev().find(|x| **x > up || **x < down);
        last.map_or(false, |x| *x > up)
    }
    pub fn new(r: &'a Res, p: &'a Part, t: f64) -> Option<At<'a>> {
        let d = parts::get(&p.ty)?;
        if !d.pins.is_empty() && !d.no_sim {
            r.net_of(p, 0)?;
        }
        Some(At { r, p, d, t })
    }
    fn iv(&self, k: usize) -> (V, f64) {
        (self.r.get(&Res::pin_i_name(self.p, &self.d, k)), if self.d.two && k == 1 { -1.0 } else { 1.0 })
    }
    pub fn v(&self, k: usize) -> f64 {
        match self.r.net_of(self.p, k) {
            Some(n) if n != "0" => self.x(&format!("v({n})")),
            _ => 0.0,
        }
    }
    pub fn i(&self, k: usize) -> f64 {
        let (v, s) = self.iv(k);
        s * self.r.at_time(&v, self.t)
    }
    pub fn x(&self, n: &str) -> f64 {
        self.r.vec.get(n).map_or(0.0, |v| self.r.at_time(v, self.t))
    }
    /// Current averaged over the last `w` seconds, for things the eye integrates.
    pub fn ia(&self, k: usize, w: f64) -> f64 {
        // runs shorter than a second play in slow motion (about six seconds), and so does the glow
        let w = if self.r.end < 1.0 { w.min(self.r.end / 150.0) } else { w };
        let (v, s) = self.iv(k);
        s * self.r.mean(&Res::pin_i_name(self.p, &self.d, k), &v, self.t, w)
    }
    /// (max, min) of the voltage from pin a to pin b over the run
    pub fn peak_v(&self, a: usize, b: usize) -> (f64, f64) {
        let (x, y) = (self.r.pin_v(self.p, a), self.r.pin_v(self.p, b));
        x.iter()
            .zip(y.iter())
            .fold((f64::NEG_INFINITY, f64::INFINITY), |m, (p, q)| (m.0.max(p - q), m.1.min(p - q)))
    }
    /// Peak current, ignoring spikes that last less than 0.5 % of the run
    pub fn peak_i(&self, k: usize) -> f64 {
        let (v, _) = self.iv(k);
        let t = &self.r.t;
        let pk = v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        let (mut lo, mut hi) = (0.0, pk);
        if pk < 1e-9 {
            return pk;
        }
        for _ in 0..14 {
            let m = 0.5 * (lo + hi);
            let on: f64 = (1..v.len())
                .filter(|i| v[*i].abs() > m && v[*i - 1].abs() > m)
                .map(|i| t[i] - t[i - 1])
                .sum();
            if on > 0.005 * self.r.end {
                lo = m
            } else {
                hi = m
            }
        }
        hi
    }
    pub fn mean_i(&self, k: usize) -> f64 {
        let (v, s) = self.iv(k);
        s * stats(&self.r.t, &v).avg
    }
    pub fn mean_p(&self) -> f64 {
        let (a, b, (i, s)) = (self.r.pin_v(self.p, 0), self.r.pin_v(self.p, 1), self.iv(0));
        let w: Vec<f64> = (0..i.len()).map(|k| s * (a[k] - b[k]) * i[k]).collect();
        stats(&self.r.t, &w).avg
    }
    pub fn mean_x(&self) -> f64 {
        let n = format!("v(p_{})", self.p.id.to_lowercase());
        let v = self.r.get(&n);
        self.r.mean(&n, &v, self.r.end, self.r.end)
    }
}
