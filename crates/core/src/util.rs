use std::cell::Cell;
thread_local! { static ES: Cell<bool> = const { Cell::new(true) }; }
pub fn set_es(v: bool) {
    ES.with(|e| e.set(v))
}
pub fn is_es() -> bool {
    ES.with(|e| e.get())
}
/// Pick the text for the current language.
pub fn t<'a>(es: &'a str, en: &'a str) -> &'a str {
    if is_es() {
        es
    } else {
        en
    }
}

pub fn parse_si(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len()
        && (b[i].is_ascii_digit()
            || b[i] == b'.'
            || ((b[i] == b'-' || b[i] == b'+') && (i == 0 || matches!(b[i - 1], b'e' | b'E')))
            || (matches!(b[i], b'e' | b'E')
                && i > 0
                && b.get(i + 1).map_or(false, |c| c.is_ascii_digit() || *c == b'-' || *c == b'+')))
    {
        i += 1;
    }
    let v: f64 = s[..i].parse().ok().filter(|v: &f64| v.is_finite())?;
    let r = s[i..].trim();
    if r.is_empty() {
        return Some(v);
    }
    let low = r.to_lowercase();
    if low.starts_with("meg") {
        return Some(v * 1e6);
    }
    let c = r.chars().next()?;
    let rest = &r[c.len_utf8()..];
    let unit = |u: &str| {
        matches!(
            u.trim().to_lowercase().as_str(),
            "" | "ω" | "Ω" | "ohm" | "ohms" | "hz" | "v" | "a" | "f" | "h" | "w" | "s" | "%"
        )
    };
    let k = match c {
        'p' | 'P' => 1e-12,
        'n' | 'N' => 1e-9,
        'u' | 'U' | 'µ' | 'μ' => 1e-6,
        'm' => 1e-3,
        'k' | 'K' => 1e3,
        'M' => 1e6,
        'G' | 'g' => 1e9,
        'T' => 1e12,
        _ => 0.0,
    };
    if k != 0.0 && unit(rest) {
        return Some(v * k);
    }
    // the way values are printed on parts: 4k7 is 4.7 k and 2R2 is 2.2
    let tail = rest.trim_end_matches(['Ω', 'ω']);
    if (k != 0.0 || matches!(c, 'R' | 'r')) && !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
        let whole = &s[..i];
        if whole.bytes().all(|b| b.is_ascii_digit()) {
            return format!("{whole}.{tail}").parse::<f64>().ok().map(|x| x * if k == 0.0 { 1.0 } else { k });
        }
    }
    if unit(r) {
        Some(v)
    } else {
        None
    }
}
pub fn fmt(v: f64, unit: &str) -> String {
    fmtd(v, unit, 3)
}
pub fn fmtd(v: f64, unit: &str, dig: i32) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let a = v.abs();
    if a < 1e-13 {
        return format!("0 {unit}");
    }
    let mut e = ((a.log10() / 3.0).floor() as i32 * 3).clamp(-12, 9);
    let sig = |x: f64| {
        let d = (dig - 1 - x.abs().log10().floor() as i32).clamp(0, 12);
        let p = 10f64.powi(d);
        ((x * p).round() / p, d)
    };
    let (mut m, _) = sig(v / 10f64.powi(e));
    if m.abs() >= 1000.0 && e < 9 {
        e += 3;
        m = sig(m / 1000.0).0;
    }
    let p = match e {
        -12 => "p",
        -9 => "n",
        -6 => "µ",
        -3 => "m",
        3 => "k",
        6 => "M",
        9 => "G",
        _ => "",
    };
    let mut s = format!("{:.6}", m);
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    format!("{s} {p}{unit}")
}
pub fn e(v: f64) -> String {
    format!("{:.6e}", v)
}
/// Piecewise-constant steps as a SPICE PWL source value.
pub fn pwl(ch: &[(f64, f64)], scale: f64) -> String {
    if ch.is_empty() {
        return "dc 0".into();
    }
    let mut gap = f64::INFINITY;
    for w in ch.windows(2) {
        gap = gap.min(w[1].0 - w[0].0);
    }
    let tr = (gap / 4.0).min(5e-6).max(2e-7);
    let mut last = 0.0;
    let mut v = ch[0].1 * scale;
    let mut s = format!("pwl(0 {v}");
    let mut n = 1;
    if ch.len() == 1 {
        return format!("dc {v}");
    }
    for c in &ch[1..] {
        let t = c.0.max(last + 1e-9);
        let nv = c.1 * scale;
        s.push_str(&format!("{}{:.10e} {v} {:.10e} {nv}", if n % 4 == 0 { "\n+ " } else { " " }, t, t + tr));
        n += 1;
        last = t + tr;
        v = nv;
    }
    s.push(')');
    s
}
pub fn interp(t: &[f64], a: &[f64], x: f64) -> f64 {
    if t.is_empty() || a.is_empty() {
        return 0.0;
    }
    let i = locate(t, x);
    let j = (i + 1).min(t.len() - 1);
    let d = t[j] - t[i];
    if d > 0.0 {
        a[i] + (a[j] - a[i]) * ((x - t[i]) / d).clamp(0.0, 1.0)
    } else {
        a[i]
    }
}
pub fn locate(t: &[f64], x: f64) -> usize {
    let (mut lo, mut hi) = (0, t.len().saturating_sub(1));
    while hi - lo > 1 && hi > lo {
        let m = (lo + hi) / 2;
        if t[m] <= x {
            lo = m
        } else {
            hi = m
        }
    }
    if hi > 0 && t[hi] <= x {
        hi.saturating_sub(1).max(lo)
    } else {
        lo
    }
}
