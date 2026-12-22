//! Maths on top of the raw results: spectrum, distortion, tolerance runs, truth tables, live events.
use crate::{
    doc::*,
    parts::{self, Events, PK},
    util::*,
};
use serde_json::Value;
/// Amplitude spectrum with a Hann window: (frequency, amplitude) up to half the sample rate.
pub fn spectrum(t: &[f64], a: &[f64], t0: f64, t1: f64, bits: u32) -> Vec<(f64, f64)> {
    let n = 1usize << bits;
    let d = t1 - t0;
    if d <= 0.0 || t.len() < 4 {
        return vec![];
    }
    let mut re: Vec<f64> = Vec::with_capacity(n);
    let mut i = locate(t, t0);
    for k in 0..n {
        let x = t0 + d * k as f64 / n as f64;
        while i + 2 < t.len() && t[i + 1] <= x {
            i += 1
        }
        let h = t[i + 1] - t[i];
        re.push(if h > 0.0 { a[i] + (a[i + 1] - a[i]) * ((x - t[i]) / h).clamp(0.0, 1.0) } else { a[i] })
    }
    let mean = re.iter().sum::<f64>() / n as f64;
    for (k, v) in re.iter_mut().enumerate() {
        *v = (*v - mean) * (0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / n as f64).cos())
    }
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let mut o = vec![(0.0, mean.abs())];
    o.extend((1..n / 2).map(|k| (k as f64 / d, re[k].hypot(im[k]) * 4.0 / n as f64)));
    o
}
pub fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n >> 1;
        while j & b != 0 {
            j ^= b;
            b >>= 1
        }
        j |= b;
        if i < j {
            re.swap(i, j);
            im.swap(i, j)
        }
    }
    let mut l = 2;
    while l <= n {
        let w = -std::f64::consts::TAU / l as f64;
        let (wr, wi) = (w.cos(), w.sin());
        let mut i = 0;
        while i < n {
            let (mut r, mut s) = (1.0, 0.0);
            for k in 0..l / 2 {
                let (p, q) = (i + k, i + k + l / 2);
                let (x, y) = (re[q] * r - im[q] * s, re[q] * s + im[q] * r);
                re[q] = re[p] - x;
                im[q] = im[p] - y;
                re[p] += x;
                im[p] += y;
                let z = r * wr - s * wi;
                s = r * wi + s * wr;
                r = z
            }
            i += l
        }
        l <<= 1
    }
}
/// Total harmonic distortion (0..1) from harmonics 2 to 10 of f0, by direct correlation over whole periods.
pub fn thd(t: &[f64], a: &[f64], f0: f64) -> Option<f64> {
    let end = *t.last()?;
    let n = ((end - t[0]) * f0).floor();
    if n < 1.0 {
        return None;
    }
    let n = (n / 2.0).floor().max(1.0);
    let t0 = end - n / f0;
    let amp = |h: f64| {
        let m = 4096;
        let (mut c, mut s) = (0.0, 0.0);
        for k in 0..m {
            let x = t0 + (end - t0) * k as f64 / m as f64;
            let v = interp(t, a, x);
            let w = std::f64::consts::TAU * f0 * h * x;
            c += v * w.cos();
            s += v * w.sin()
        }
        c.hypot(s) * 2.0 / m as f64
    };
    let f = amp(1.0);
    if f < 1e-12 {
        return None;
    }
    Some((2..=50).map(|h| amp(h as f64).powi(2)).sum::<f64>().sqrt() / f)
}
pub struct Rng(pub u64);
impl Rng {
    pub fn f(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn gauss(&mut self) -> f64 {
        (-2.0 * self.f().max(1e-12).ln()).sqrt() * (std::f64::consts::TAU * self.f()).cos()
    }
}
/// A copy of the circuit where each toleranced part takes a random value (3 sigma = its tolerance).
pub fn vary(doc: &Doc, r: &mut Rng) -> Doc {
    let mut d = doc.clone();
    for p in &mut d.comps {
        let k = match p.ty.as_str() {
            "resistor" => "r",
            "capacitor" | "cpol" => "c",
            "inductor" => "l",
            _ => continue,
        };
        let tol = p.n("tol").abs() / 100.0;
        if tol > 0.0 {
            let v = p.n(k) * (1.0 + (r.gauss() / 3.0).clamp(-1.0, 1.0) * tol);
            p.p.insert(k.into(), Value::String(format!("{v:e}")));
        }
    }
    d
}
pub fn set(doc: &Doc, id: &str, k: &str, v: f64) -> Doc {
    let mut d = doc.clone();
    if let Some(p) = d.comps.iter_mut().find(|p| p.id == id) {
        p.p.insert(k.into(), Value::String(format!("{v:e}")));
    }
    d
}
/// Parameters worth sweeping: every number of every part.
pub fn sweepable(doc: &Doc) -> Vec<(String, &'static str, String)> {
    let mut o = vec![];
    for p in &doc.comps {
        if let Some(d) = parts::get(&p.ty) {
            for q in &d.params {
                if matches!(q.kind, PK::Num | PK::Range(..)) && !matches!(q.k, "tol" | "vmax" | "pw" | "mah")
                {
                    o.push((p.id.clone(), q.k, format!("{} · {}", p.id, t(q.name.0, q.name.1))))
                }
            }
        }
    }
    o
}
/// Step every logic input through all combinations inside one run. Returns the events, inputs, outputs and slot time.
pub struct Truth {
    pub ev: Events,
    pub ins: Vec<Part>,
    pub outs: Vec<Part>,
    pub slot: f64,
    pub rows: usize,
}
pub fn truth(doc: &Doc) -> Option<Truth> {
    let mut ins: Vec<Part> = doc.comps.iter().filter(|p| p.ty == "logicin").cloned().collect();
    let mut outs: Vec<Part> = doc.comps.iter().filter(|p| p.ty == "probe").cloned().collect();
    if ins.is_empty() || outs.is_empty() || ins.len() > 6 {
        return None;
    }
    ins.sort_by_key(|p| (p.y, p.x));
    outs.sort_by_key(|p| (p.y, p.x));
    let n = ins.len();
    let rows = 1 << n;
    let slot = 1e-3;
    let mut ev = Events::new();
    for (i, p) in ins.iter().enumerate() {
        ev.insert(
            format!("{}.on", p.id.to_lowercase()),
            (0..rows).map(|r| (r as f64 * slot, ((r >> (n - 1 - i)) & 1) as f64)).collect(),
        );
    }
    Some(Truth { ev, ins, outs, slot, rows })
}
