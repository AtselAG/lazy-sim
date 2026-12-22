//! Control-systems maths: polynomials, poles and zeros, step-response figures and stability margins. Pure functions, no circuit code.
use crate::util::*;
pub type Cx = (f64, f64);
/// Coefficients, highest power first, split by spaces, commas or semicolons; brackets and SI suffixes ("10k") are fine. Leading zeros are dropped.
pub fn parse_poly(s: &str) -> Option<Vec<f64>> {
    let mut v = vec![];
    for w in s.split(|c: char| c.is_whitespace() || ",;[]()".contains(c)).filter(|w| !w.is_empty()) {
        v.push(parse_si(w).filter(|x| x.is_finite())?)
    }
    if v.is_empty() {
        None
    } else {
        Some(trim(&v))
    }
}
/// Drop leading zeros; the zero polynomial is [0].
fn trim(p: &[f64]) -> Vec<f64> {
    let i = p.iter().position(|x| *x != 0.0).unwrap_or(p.len().saturating_sub(1));
    p[i..].to_vec()
}
/// A number with up to 4 significant digits, short enough for a block.
pub fn num_s(v: f64) -> String {
    let a = v.abs();
    if a == 0.0 {
        return "0".into();
    }
    let cut = |s: String| {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    };
    if !(1e-3..1e5).contains(&a) {
        let s = format!("{v:.2e}");
        let (m, x) = s.split_once('e').unwrap();
        return format!("{}e{x}", cut(m.into()));
    }
    cut(format!("{v:.*}", (3 - a.log10().floor() as i32).max(0) as usize))
}
/// Readable polynomial in s: [1, 3, 2] is "s²+3s+2".
pub fn poly_s(p: &[f64]) -> String {
    let n = p.len();
    let mut o = String::new();
    for (i, c) in p.iter().enumerate() {
        if *c == 0.0 {
            continue;
        }
        let k = n - 1 - i;
        if *c < 0.0 {
            o.push('−')
        } else if !o.is_empty() {
            o.push('+')
        }
        let m = num_s(c.abs());
        if k == 0 || m != "1" {
            o.push_str(&m)
        }
        if k > 0 {
            o.push('s')
        }
        if k > 1 {
            if let Some(x) = ["²", "³", "⁴", "⁵"].get(k - 2) {
                o.push_str(x)
            } else {
                o.push_str(&format!("^{k}"))
            }
        }
    }
    if o.is_empty() {
        "0".into()
    } else {
        o
    }
}
fn mul(a: Cx, b: Cx) -> Cx {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}
fn div(a: Cx, b: Cx) -> Cx {
    let d = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
}
fn abs(a: Cx) -> f64 {
    a.0.hypot(a.1)
}
/// Value of a real polynomial at a complex point (Horner).
pub fn eval(p: &[f64], s: Cx) -> Cx {
    p.iter().fold((0.0, 0.0), |a, c| {
        let m = mul(a, s);
        (m.0 + c, m.1)
    })
}
/// H(j2πf) of num/den, as (magnitude, phase in degrees from -180 to 180).
pub fn freq_resp(num: &[f64], den: &[f64], f: f64) -> (f64, f64) {
    let s = (0.0, std::f64::consts::TAU * f);
    let h = div(eval(num, s), eval(den, s));
    (abs(h), h.1.atan2(h.0).to_degrees())
}
/// All roots of a real polynomial: exact for order 1 and 2, Durand–Kerner on a scaled polynomial above that.
pub fn roots(p: &[f64]) -> Vec<Cx> {
    let mut p = trim(p);
    if p.iter().any(|x| !x.is_finite()) || p.first().map_or(true, |x| *x == 0.0) {
        return vec![];
    }
    let mut out = vec![];
    while p.len() > 1 && *p.last().unwrap() == 0.0 {
        p.pop();
        out.push((0.0, 0.0))
    }
    let n = p.len() - 1;
    if n == 0 {
        return out;
    }
    let w = (p[n] / p[0]).abs().powf(1.0 / n as f64);
    let q: Vec<f64> = p.iter().enumerate().map(|(i, c)| c / p[0] / w.powi(i as i32)).collect();
    let mut z: Vec<Cx> = match n {
        1 => vec![(-q[1], 0.0)],
        2 => {
            let (h, c) = (-q[1] / 2.0, q[2]);
            let d = h * h - c;
            if d >= 0.0 {
                let a = h + d.sqrt().copysign(h);
                vec![(a, 0.0), (if a != 0.0 { c / a } else { 0.0 }, 0.0)]
            } else {
                let y = (-d).sqrt();
                vec![(h, y), (h, -y)]
            }
        }
        _ => {
            let mut z: Vec<Cx> = (0..n)
                .map(|k| {
                    let a = std::f64::consts::TAU * k as f64 / n as f64 + 0.4;
                    (a.cos(), a.sin())
                })
                .collect();
            for _ in 0..2000 {
                let mut big = 0.0f64;
                for i in 0..n {
                    let d = (0..n)
                        .filter(|j| *j != i)
                        .fold((1.0, 0.0), |a, j| mul(a, (z[i].0 - z[j].0, z[i].1 - z[j].1)));
                    if abs(d) == 0.0 {
                        z[i].0 += 1e-9;
                        big = 1.0;
                        continue;
                    }
                    let s = div(eval(&q, z[i]), d);
                    z[i] = (z[i].0 - s.0, z[i].1 - s.1);
                    big = big.max(abs(s))
                }
                if big < 1e-15 {
                    break;
                }
            }
            z
        }
    };
    if n > 2 {
        // rounding leaves crumbs: put a root on the axis when it fits the polynomial there just as well, and pair the rest exactly
        let fits = |x: Cx| {
            let r = abs(x);
            let m = q.iter().fold(0.0, |a, c| a * r + c.abs());
            abs(eval(&q, x)) <= 1e-13 * m
        };
        for r in &mut z {
            if r.1.abs() < 1e-2 * abs(*r) && fits((r.0, 0.0)) {
                r.1 = 0.0
            } else if r.0.abs() < 1e-2 * abs(*r) && fits((0.0, r.1)) {
                r.0 = 0.0
            }
        }
        let mut up: Vec<Cx> = z.iter().copied().filter(|r| r.1 > 0.0).collect();
        let mut dn: Vec<Cx> = z.iter().copied().filter(|r| r.1 < 0.0).collect();
        if up.len() == dn.len() {
            z.retain(|r| r.1 == 0.0);
            while let Some(a) = up.pop() {
                let k = (0..dn.len())
                    .min_by(|i, j| {
                        abs((dn[*i].0 - a.0, dn[*i].1 + a.1))
                            .total_cmp(&abs((dn[*j].0 - a.0, dn[*j].1 + a.1)))
                    })
                    .unwrap();
                let b = dn.remove(k);
                let (x, y) = ((a.0 + b.0) / 2.0, (a.1 - b.1) / 2.0);
                z.push((x, y));
                z.push((x, -y))
            }
        }
    }
    out.extend(z.into_iter().map(|r| (r.0 * w, r.1 * w)));
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.total_cmp(&a.1)));
    out
}
/// Roots of the denominator as (re, im), slowest first.
pub fn poles(den: &[f64]) -> Vec<Cx> {
    roots(den)
}
pub fn zeros(num: &[f64]) -> Vec<Cx> {
    roots(num)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stab {
    Stable,
    Marginal,
    Unstable,
}
/// What a set of poles means. `pairs` holds (ζ, ωn in rad/s) of each complex pair; `text` says it in the current language.
#[derive(Clone, Debug, PartialEq)]
pub struct Desc {
    pub stab: Stab,
    pub pairs: Vec<(f64, f64)>,
    pub text: String,
}
pub fn describe(p: &[Cx]) -> Desc {
    let big = p.iter().fold(0.0f64, |m, r| m.max(abs(*r)));
    let axis = |r: &Cx| r.0.abs() <= 1e-9 * big;
    let twice = p
        .iter()
        .enumerate()
        .any(|(i, a)| axis(a) && p[..i].iter().any(|b| axis(b) && (a.1 - b.1).abs() <= 1e-5 * big));
    let stab = if twice || p.iter().any(|r| r.0 > 0.0 && !axis(r)) {
        Stab::Unstable
    } else if p.iter().any(axis) {
        Stab::Marginal
    } else {
        Stab::Stable
    };
    let pairs: Vec<(f64, f64)> = p
        .iter()
        .filter(|r| r.1 > 0.0)
        .map(|r| {
            let w = abs(*r);
            (if axis(r) { 0.0 } else { -r.0 / w }, w)
        })
        .collect();
    let mut text: String = match stab {
        Stab::Stable => t("Estable", "Stable"),
        Stab::Marginal => t(
            "Marginalmente estable: polos sobre el eje imaginario",
            "Marginally stable: poles on the imaginary axis",
        ),
        Stab::Unstable if twice && !p.iter().any(|r| r.0 > 0.0 && !axis(r)) => t(
            "Inestable: polos repetidos sobre el eje imaginario",
            "Unstable: repeated poles on the imaginary axis",
        ),
        Stab::Unstable => t(
            "Inestable: hay polos en el semiplano derecho",
            "Unstable: there are poles in the right half-plane",
        ),
    }
    .into();
    for (z, w) in &pairs {
        text.push_str(&format!(" · ζ = {}, ωn = {} rad/s", num_s(*z), num_s(*w)))
    }
    Desc { stab, pairs, text }
}
/// Figures of a step response. `rise_t` is 10 to 90 %. `rise_t` and `settle_t` are None when the run is too short to tell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepInfo {
    pub final_v: f64,
    pub overshoot_pct: f64,
    pub peak_t: f64,
    pub rise_t: Option<f64>,
    pub settle_t: Option<f64>,
    pub steady_err: f64,
}
/// `t[0]` is taken as the moment of the step and `y[0]` as the value before it; the final value is the mean of the last 5 % of the run.
pub fn step_info(t: &[f64], y: &[f64], reference: f64) -> Option<StepInfo> {
    let n = t.len().min(y.len());
    if n < 4 {
        return None;
    }
    let (t, y) = (&t[..n], &y[..n]);
    let (t0, end) = (t[0], t[n - 1]);
    if !(end > t0) {
        return None;
    }
    let from = end - 0.05 * (end - t0);
    let (mut a, mut last) = (0.0, (from, interp(t, y, from)));
    for i in 0..n {
        if t[i] > from {
            a += 0.5 * (last.1 + y[i]) * (t[i] - last.0);
            last = (t[i], y[i])
        }
    }
    let fin = a / (end - from);
    let steady_err = reference - fin;
    let d = fin - y[0];
    let flat =
        StepInfo { final_v: fin, overshoot_pct: 0.0, peak_t: 0.0, rise_t: None, settle_t: None, steady_err };
    if d.abs() < 1e-12 {
        return Some(flat);
    }
    let u: Vec<f64> = y.iter().map(|v| (v - y[0]) / d).collect();
    let k = (0..n).fold(0, |m, i| if u[i] > u[m] { i } else { m });
    let cross = |i: usize, l: f64| t[i - 1] + (l - u[i - 1]) / (u[i] - u[i - 1]) * (t[i] - t[i - 1]);
    let first = |l: f64| (1..n).find(|i| u[i - 1] < l && u[*i] >= l).map(|i| cross(i, l));
    let rise_t = first(0.1).zip(first(0.9)).map(|(a, b)| b - a);
    let settle_t = (0..n)
        .rev()
        .find(|i| (u[*i] - 1.0).abs() > 0.02)
        .filter(|i| i + 1 < n)
        .map(|i| cross(i + 1, if u[i] > 1.0 { 1.02 } else { 0.98 }) - t0)
        .filter(|s| *s < 0.9 * (end - t0));
    Some(StepInfo {
        overshoot_pct: ((u[k] - 1.0) * 100.0).max(0.0),
        peak_t: t[k] - t0,
        rise_t,
        settle_t,
        ..flat
    })
}
/// Stability margins of an open loop. A field is None when the curve never crosses −180° or 0 dB inside the range.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Margins {
    pub gain_db: Option<f64>,
    pub f180: Option<f64>,
    pub phase_deg: Option<f64>,
    pub fc: Option<f64>,
}
/// From Bode arrays: frequency (Hz), magnitude (dB) and unwrapped phase (degrees). With several crossings, the smallest margin wins.
pub fn margins(f: &[f64], db: &[f64], ph: &[f64]) -> Margins {
    let n = f.len().min(db.len()).min(ph.len());
    let mut m = Margins::default();
    let mix = |i: usize, k: f64, a: &[f64]| a[i - 1] + (a[i] - a[i - 1]) * k;
    let fr =
        |i: usize, k: f64| if f[i - 1] > 0.0 { f[i - 1] * (f[i] / f[i - 1]).powf(k) } else { mix(i, k, f) };
    // The phase must really go past the line: a curve that only tends to −180° touches it through rounding.
    let side = |i: usize, l: f64, back: bool| {
        let past = |j: &usize| (ph[*j] - l).abs() > 0.02;
        let j = if back { (0..i).rev().find(past) } else { (i..n).find(past) };
        j.map(|j| ph[j] > l)
    };
    for i in 1..n {
        if (db[i - 1] > 0.0) != (db[i] > 0.0) {
            let k = db[i - 1] / (db[i - 1] - db[i]);
            let p = (mix(i, k, ph) + 180.0).rem_euclid(360.0);
            let p = if p > 180.0 { p - 360.0 } else { p };
            if m.phase_deg.map_or(true, |q| p.abs() < q.abs()) {
                m.phase_deg = Some(p);
                m.fc = Some(fr(i, k))
            }
        }
        let turn = |x: f64| ((x + 180.0) / 360.0).floor();
        let (a, b) = (turn(ph[i - 1]), turn(ph[i]));
        if a != b {
            let l = a.max(b) * 360.0 - 180.0;
            if let (Some(x), Some(y)) = (side(i, l, true), side(i, l, false)) {
                if x != y {
                    let k = (l - ph[i - 1]) / (ph[i] - ph[i - 1]);
                    let g = -mix(i, k, db);
                    if m.gain_db.map_or(true, |q| g.abs() < q.abs()) {
                        m.gain_db = Some(g);
                        m.f180 = Some(fr(i, k))
                    }
                }
            }
        }
    }
    m
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{PI, TAU};
    fn near(a: f64, b: f64, e: f64) {
        assert!((a - b).abs() <= e, "{a} is not {b}")
    }
    #[test]
    fn polynomials() {
        assert_eq!(parse_poly("1 3 2"), Some(vec![1.0, 3.0, 2.0]));
        assert_eq!(parse_poly("[0, 0; 10k -1m]"), Some(vec![1e4, -1e-3]));
        assert_eq!(parse_poly("0 0"), Some(vec![0.0]));
        assert_eq!(parse_poly(""), None);
        assert_eq!(parse_poly("1 x"), None);
        assert_eq!(poly_s(&[1.0, 3.0, 2.0]), "s²+3s+2");
        assert_eq!(poly_s(&[-1.0, 0.0, 0.5, 0.0]), "−s³+0.5s");
        assert_eq!(poly_s(&[0.0]), "0");
        assert_eq!(num_s(394784.2), "3.95e5");
        assert_eq!(num_s(12345.0), "12345");
        assert_eq!(num_s(0.0012), "0.0012")
    }
    #[test]
    fn finds_roots() {
        let r = poles(&[1.0, 3.0, 2.0]);
        near(r[0].0, -1.0, 1e-12);
        near(r[1].0, -2.0, 1e-12);
        assert!(roots(&[5.0]).is_empty() && roots(&[0.0]).is_empty());
        assert_eq!(roots(&[2.0, 0.0, 0.0]), vec![(0.0, 0.0); 2]);
        let r = poles(&[1.0, 6.0, 16.0, 16.0]);
        near(r[0].0, -2.0, 1e-9);
        assert!(r
            .iter()
            .filter(|x| x.1 != 0.0)
            .all(|x| (x.0 + 2.0).abs() < 1e-9 && (x.1.abs() - 2.0).abs() < 1e-9));
        assert_eq!(r.iter().filter(|x| x.1 != 0.0).count(), 2);
        let r = poles(&[1.0, 111e3, 1.11e9, 1e12]);
        for (a, b) in r.iter().zip([-1e3, -1e4, -1e5]) {
            near(a.0 / b, 1.0, 1e-9)
        } // decades apart
        for x in poles(&[1.0, 5.0, 10.0, 10.0, 5.0, 1.0]) {
            near(x.0, -1.0, 5e-3);
            near(x.1, 0.0, 5e-3)
        } // fivefold root
        for x in poles(&[1.0, 0.0, 0.0, 0.0, -1.0]) {
            near(abs(x), 1.0, 1e-12)
        }
    }
    #[test]
    fn describes_stability() {
        let d = describe(&poles(&[1.0, 6.0, 100.0]));
        assert_eq!(d.stab, Stab::Stable);
        near(d.pairs[0].0, 0.3, 1e-12);
        near(d.pairs[0].1, 10.0, 1e-12);
        assert!(d.text.contains("ζ = 0.3"));
        let s = |p: &[f64]| describe(&poles(p)).stab;
        assert_eq!(s(&[1.0, 0.0, 4.0]), Stab::Marginal);
        assert_eq!(s(&[1.0, 2.0, 1.0, 2.0]), Stab::Marginal);
        assert_eq!(s(&[1.0, 1.0, 0.0]), Stab::Marginal);
        assert_eq!(s(&[1.0, 0.0, 0.0]), Stab::Unstable);
        assert_eq!(s(&[1.0, 0.0, 2.0, 0.0, 1.0]), Stab::Unstable);
        assert_eq!(s(&[1.0, -1.0]), Stab::Unstable);
        assert_eq!(s(&[3.0]), Stab::Stable)
    }
    #[test]
    fn measures_a_step() {
        let (z, w) = (0.3f64, 10.0);
        let wd = w * (1.0 - z * z).sqrt();
        let t: Vec<f64> = (0..=20000).map(|i| i as f64 * 2e-4).collect();
        let y: Vec<f64> = t
            .iter()
            .map(|t| 2.0 * (1.0 - (-z * w * t).exp() * ((wd * t).cos() + z * w / wd * (wd * t).sin())))
            .collect();
        let s = step_info(&t, &y, 2.5).unwrap();
        near(s.final_v, 2.0, 1e-4);
        near(s.steady_err, 0.5, 1e-4);
        near(s.overshoot_pct, 100.0 * (-PI * z / (1.0 - z * z).sqrt()).exp(), 0.05);
        near(s.peak_t, PI / wd, 1e-3);
        let ts = s.settle_t.unwrap();
        assert!(ts > 1.0 && ts < 1.4, "{ts}");
        let y: Vec<f64> = t.iter().map(|t| 5.0 - 3.0 * (1.0 - (-t / 0.2).exp())).collect();
        let s = step_info(&t, &y, 2.0).unwrap();
        near(s.rise_t.unwrap(), 0.2 * 9f64.ln(), 1e-4);
        near(s.settle_t.unwrap(), 0.2 * 50f64.ln(), 1e-4);
        near(s.overshoot_pct, 0.0, 1e-3); // a step down
        let s = step_info(&t[..500], &y[..500], 2.0).unwrap();
        assert!(s.settle_t.is_none());
        assert!(step_info(&t[..2], &y[..2], 1.0).is_none())
    }
    #[test]
    fn finds_margins() {
        let bode = |n: &[f64], d: &[f64]| {
            let f: Vec<f64> = (0..=600).map(|i| 1e-3 * 10f64.powf(i as f64 / 100.0)).collect();
            let (mut db, mut ph): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
            for x in &f {
                let (m, mut p) = freq_resp(n, d, *x);
                if let Some(l) = ph.last() {
                    while p - l > 180.0 {
                        p -= 360.0
                    }
                    while p - l < -180.0 {
                        p += 360.0
                    }
                }
                db.push(20.0 * m.log10());
                ph.push(p)
            }
            margins(&f, &db, &ph)
        };
        let m = bode(&[4.0], &[1.0, 3.0, 2.0, 0.0]);
        near(m.gain_db.unwrap(), 20.0 * 1.5f64.log10(), 0.01);
        near(m.f180.unwrap(), 2f64.sqrt() / TAU, 1e-4);
        near(m.phase_deg.unwrap(), 11.4, 0.1); // 4/(s(s+1)(s+2)): Ku = 6
        let m = bode(&[1.0], &[1.0, 1.0, 0.0]);
        assert!(m.gain_db.is_none());
        near(m.phase_deg.unwrap(), 51.83, 0.05);
        near(m.fc.unwrap() * TAU, 0.7862, 1e-3);
        assert_eq!(bode(&[0.5], &[1.0, 1.0]), Margins::default())
    }
}
