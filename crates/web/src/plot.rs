//! Draws any [`Chart`]: one lane per unit (or per signal in the logic analyzer), zoom and two cursors.
//! [`draw`] returns the [`Scale`] it used, so the pointer can be turned back into values.
use crate::{
    paint::{disc, font, round_rect, stroke, write},
    theme::{css, mix, Theme},
};
use cs_core::util::{fmt, interp};
use cs_editor::instruments::{Chart, Line, Zoom};
use web_sys::CanvasRenderingContext2d as Ctx;

/// Where the plotted area is and which values it spans.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Scale {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    pub x0: f64,
    pub x1: f64,
    pub log: bool,
}
impl Scale {
    fn f(&self, x: f64) -> f64 {
        if self.log {
            x.max(1e-30).log10()
        } else {
            x
        }
    }
    pub fn px(&self, x: f64) -> f32 {
        let (a, b) = (self.f(self.x0), self.f(self.x1));
        self.left + ((self.f(x) - a) / (b - a)) as f32 * (self.right - self.left)
    }
    /// Value under a pixel, kept inside the plot.
    pub fn value(&self, p: f32) -> f64 {
        let (a, b) = (self.f(self.x0), self.f(self.x1));
        let k = ((p - self.left) / (self.right - self.left)).clamp(0.0, 1.0) as f64;
        let u = a + k * (b - a);
        if self.log {
            10f64.powf(u)
        } else {
            u
        }
    }
}

/// What the pointer is doing over the plot, in pixels.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub hover: Option<(f32, f32)>,
    pub from: Option<f32>,
}

/// A round step that gives about `n` divisions.
fn step(span: f64, n: f64) -> f64 {
    let r = span / n;
    if !(r > 0.0) || !r.is_finite() {
        return 1.0;
    }
    let p = 10f64.powf(r.log10().floor());
    let m = r / p;
    p * [(1.5, 1.0), (3.5, 2.0), (7.5, 5.0)].iter().find(|x| m < x.0).map_or(10.0, |x| x.1)
}

fn span(ch: &Chart) -> (f64, f64) {
    let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in &ch.lines {
        for x in l.x.iter() {
            a = a.min(*x);
            b = b.max(*x)
        }
    }
    if ch.log {
        a = a.max(b * 1e-9).max(1e-12)
    }
    if b > a {
        (a, b)
    } else {
        (a, a + 1.0)
    }
}

/// Lowest and highest value seen between `x0` and `x1`, with some air.
fn reach(lines: &[&Line], x0: f64, x1: f64) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in lines {
        for (x, y) in l.x.iter().zip(l.y.iter()) {
            if *x >= x0 && *x <= x1 && y.is_finite() {
                lo = lo.min(*y);
                hi = hi.max(*y)
            }
        }
    }
    if lo > hi {
        return (0.0, 1.0);
    }
    let top = hi.abs().max(lo.abs());
    // a flat line sits in the middle instead of showing its rounding noise
    let air = if hi - lo < 1e-12 + 2e-3 * top {
        if top < 1e-9 {
            1.0
        } else {
            top * 0.5
        }
    } else {
        (hi - lo) * 0.07
    };
    (lo - air, hi + air)
}

/// Points of a line, at most four per pixel column so peaks never disappear.
fn thin(l: &Line, s: &Scale, py: &dyn Fn(f64) -> f32) -> Vec<(f32, f32)> {
    let rising = l.x.windows(2).all(|w| w[1] >= w[0]);
    if !rising {
        return l.x.iter().zip(l.y.iter()).map(|(x, y)| (s.px(*x), py(*y))).collect();
    }
    let a = l.x.partition_point(|x| *x < s.x0).saturating_sub(1);
    let b = (l.x.partition_point(|x| *x <= s.x1) + 1).min(l.x.len());
    if b - a <= ((s.right - s.left).max(10.0) * 4.0) as usize {
        return (a..b).map(|i| (s.px(l.x[i]), py(l.y[i]))).collect();
    }
    let mut out = vec![];
    let mut i = a;
    while i < b {
        let col = s.px(l.x[i]).floor();
        let (first, mut lo, mut hi, mut last) = (l.y[i], l.y[i], l.y[i], l.y[i]);
        while i < b && s.px(l.x[i]).floor() <= col {
            last = l.y[i];
            lo = lo.min(last);
            hi = hi.max(last);
            i += 1
        }
        out.push((col, py(first)));
        if hi > lo {
            out.extend([(col, py(lo)), (col, py(hi)), (col, py(last))])
        }
    }
    out
}

pub fn draw(
    g: &Ctx,
    th: &Theme,
    size: (f32, f32),
    ch: &Chart,
    zoom: &Zoom,
    head: Option<f64>,
    pt: Point,
) -> Scale {
    g.set_line_cap("round");
    g.set_line_join("round");
    g.set_text_baseline("middle");
    g.clear_rect(0.0, 0.0, size.0 as f64, size.1 as f64);
    if ch.lines.iter().all(|l| l.x.len() < 2) {
        return Scale::default();
    }
    let (x0, x1) = zoom.x.unwrap_or_else(|| span(ch));
    let left = 62.0f32.min(size.0 * 0.22);
    let s = Scale { left, right: size.0 - 12.0, top: 8.0, bottom: size.1 - 20.0, x0, x1, log: ch.log };
    let mut units: Vec<&str> = vec![];
    for l in &ch.lines {
        if !units.contains(&l.unit.as_str()) {
            units.push(&l.unit)
        }
    }
    let lanes = if ch.digital { ch.lines.len() } else { units.len() };
    let (grid, note) = (css(th.rule), css(th.dim));
    let small = font(10.5, false);
    g.set_font(&small);
    vertical(g, &s, ch, &grid, &note);
    let h = (s.bottom - s.top) / lanes as f32;
    let hover = pt.hover.filter(|p| p.0 >= s.left && p.0 <= s.right && p.1 >= s.top && p.1 <= s.bottom);
    let mut tips: Vec<(u32, String)> = vec![];
    for i in 0..lanes {
        let (top, bottom) = (s.top + h * i as f32 + 3.0, s.top + h * (i + 1) as f32 - 3.0);
        let mine: Vec<&Line> = if ch.digital {
            vec![&ch.lines[i]]
        } else {
            ch.lines.iter().filter(|l| l.unit == units[i]).collect()
        };
        let (lo, hi) = reach(&mine, x0, x1);
        let py = |y: f64| bottom - ((y - lo) / (hi - lo)) as f32 * (bottom - top);
        if i > 0 {
            stroke(g, &[(s.left, top - 3.0), (s.right, top - 3.0)], &css(mix(th.rule, th.dim, 0.35)), 1.0)
        }
        g.set_font(&small);
        if ch.digital {
            let c = css(th.trace[mine[0].tone % 8]);
            write(g, &mine[0].name, (8.0, (top + bottom) / 2.0), &c, "left")
        } else {
            let d = step(hi - lo, ((bottom - top) / 26.0).clamp(1.0, 6.0) as f64);
            let mut y = (lo / d).ceil() * d;
            while y <= hi {
                let q = py(y);
                stroke(g, &[(s.left, q), (s.right, q)], &grid, 1.0);
                let v = if y.abs() < d * 1e-6 { 0.0 } else { y };
                if q > top + 4.0 && q < bottom - 2.0 {
                    let plain = ch.raw || matches!(units[i], "°" | "%");
                    let n = if plain { format!("{v:.0} {}", units[i]) } else { fmt(v, units[i]) };
                    write(g, &n, (s.left - 7.0, q), &note, "right")
                }
                y += d
            }
        }
        g.save();
        g.begin_path();
        g.rect(s.left as f64, top as f64 - 2.0, (s.right - s.left) as f64, (bottom - top) as f64 + 4.0);
        g.clip();
        for l in &mine {
            let c = css(th.trace[l.tone % 8]);
            if l.faint {
                g.set_global_alpha(0.45)
            }
            stroke(g, &thin(l, &s, &py), &c, if l.faint { 1.0 } else { 1.8 });
            g.set_global_alpha(1.0);
            if let (Some(p), false) = (hover, l.faint) {
                let rising = l.x.windows(2).take(400).all(|w| w[1] >= w[0]);
                if rising && tips.len() < 9 {
                    let y = interp(&l.x, &l.y, s.value(p.0));
                    disc(g, (p.0, py(y)), 3.2, &c);
                    let v = if ch.raw { format!("{y:.1} {}", l.unit) } else { fmt(y, &l.unit) };
                    tips.push((th.trace[l.tone % 8], format!("{}  {v}", l.name)))
                }
            }
        }
        g.restore()
    }
    let line = |x: f64, c: u32, w: f32| {
        if x >= x0 && x <= x1 {
            stroke(g, &[(s.px(x), s.top), (s.px(x), s.bottom)], &css(c), w)
        }
    };
    if let (Some(h), true) = (head, ch.live) {
        line(h, th.flow, 1.4)
    }
    for (n, c) in [("A", zoom.a), ("B", zoom.b)] {
        if let Some(x) = c {
            line(x, th.accent, 1.0);
            g.set_font(&font(11.0, true));
            write(g, n, (s.px(x) + 4.0, s.top + 7.0), &css(th.accent), "left")
        }
    }
    if let (Some(a), Some(b)) = (zoom.a, zoom.b) {
        let d = (b - a).abs();
        let mut n = format!("Δ {}", fmt(d, ch.xunit));
        if ch.xunit == "s" && d > 0.0 {
            n += &format!("   1/Δ {}", fmt(1.0 / d, "Hz"))
        }
        g.set_font(&font(11.0, true));
        write(g, &n, (s.right - 4.0, s.top + 7.0), &css(th.ink), "right")
    }
    if let (Some(a), Some(p)) = (pt.from, pt.hover) {
        if (a - p.0).abs() > 4.0 {
            let (a, b) = (a.min(p.0).max(s.left), a.max(p.0).min(s.right));
            g.set_global_alpha(0.18);
            g.set_fill_style_str(&css(th.accent));
            g.fill_rect(a as f64, s.top as f64, (b - a) as f64, (s.bottom - s.top) as f64);
            g.set_global_alpha(1.0);
            return s;
        }
    }
    if let (Some(p), false) = (hover, tips.is_empty()) {
        tip(g, th, size, p, &fmt(s.value(p.0), ch.xunit), &tips)
    }
    s
}

fn vertical(g: &Ctx, s: &Scale, ch: &Chart, grid: &str, note: &str) {
    let mark = |x: f64, text: bool, w: f32| {
        let q = s.px(x);
        stroke(g, &[(q, s.top), (q, s.bottom)], grid, w);
        if text && q < s.right - 14.0 {
            write(g, &fmt(x, ch.xunit), (q, s.bottom + 11.0), note, "center")
        }
    };
    if s.log {
        let mut d = s.x0.log10().floor();
        while d <= s.x1.log10() {
            for m in 1..10 {
                let x = 10f64.powf(d) * m as f64;
                if x >= s.x0 && x <= s.x1 {
                    mark(x, m == 1, if m == 1 { 1.4 } else { 0.5 })
                }
            }
            d += 1.0
        }
    } else {
        let d = step(s.x1 - s.x0, ((s.right - s.left) / 95.0).max(2.0) as f64);
        let mut x = (s.x0 / d).ceil() * d;
        while x <= s.x1 + d * 1e-6 {
            mark(if x.abs() < d * 1e-6 { 0.0 } else { x }, true, 1.0);
            x += d
        }
    }
}

fn tip(g: &Ctx, th: &Theme, size: (f32, f32), p: (f32, f32), x: &str, rows: &[(u32, String)]) {
    g.set_font(&font(11.0, false));
    let wide = rows.iter().map(|r| r.1.chars().count()).chain([x.chars().count()]).max().unwrap_or(0);
    let (w, h) = (wide as f32 * 6.7 + 20.0, (rows.len() + 1) as f32 * 16.0 + 10.0);
    let at = (
        if p.0 + w + 14.0 > size.0 { p.0 - w - 12.0 } else { p.0 + 12.0 },
        (p.1 - h / 2.0).clamp(0.0, (size.1 - h).max(0.0)),
    );
    round_rect(g, at.0, at.1, w, h, 8.0);
    g.set_fill_style_str(&css(th.raised));
    g.fill();
    g.set_stroke_style_str(&css(th.rule));
    g.set_line_width(1.0);
    g.stroke();
    write(g, x, (at.0 + 10.0, at.1 + 13.0), &css(th.dim), "left");
    for (i, r) in rows.iter().enumerate() {
        write(g, &r.1, (at.0 + 10.0, at.1 + 29.0 + i as f32 * 16.0), &css(r.0), "left")
    }
}

/// Phasor diagram: every voltage scaled to the largest voltage, and the same for currents.
pub fn phasors(g: &Ctx, th: &Theme, size: (f32, f32), arrows: &[cs_core::theory::Arrow]) {
    g.set_line_cap("round");
    g.set_text_baseline("middle");
    g.clear_rect(0.0, 0.0, size.0 as f64, size.1 as f64);
    let c = (size.0 / 2.0, size.1 / 2.0);
    let r = (c.0.min(c.1) - 26.0).max(20.0);
    crate::paint::ring(g, c, r, &css(th.rule), 1.0);
    stroke(g, &[(c.0 - r, c.1), (c.0 + r, c.1)], &css(th.rule), 1.0);
    stroke(g, &[(c.0, c.1 - r), (c.0, c.1 + r)], &css(th.rule), 1.0);
    g.set_font(&font(10.5, false));
    for unit in ["V", "A"] {
        // arrows that fall on top of each other share one label
        let mut mine: Vec<cs_core::theory::Arrow> = vec![];
        for a in arrows.iter().filter(|a| a.unit == unit) {
            let turn = |b: &cs_core::theory::Arrow| ((a.deg - b.deg + 540.0).rem_euclid(360.0) - 180.0).abs();
            match mine.iter_mut().find(|b| (b.mag - a.mag).abs() <= 0.03 * a.mag.max(b.mag) && turn(b) < 2.0)
            {
                Some(b) => b.label += &format!(", {}", a.label),
                None => mine.push(a.clone()),
            }
        }
        let max = mine.iter().map(|a| a.mag).fold(1e-15, f64::max);
        for (i, a) in mine.iter().enumerate().filter(|a| a.1.mag > max * 1e-3) {
            let k = (a.mag / max) as f32 * r * if unit == "V" { 1.0 } else { 0.72 };
            let (s, co) = (a.deg.to_radians().sin() as f32, a.deg.to_radians().cos() as f32);
            let e = (c.0 + k * co, c.1 - k * s);
            let ink = css(th.trace[(i + if unit == "V" { 0 } else { 3 }) % 8]);
            if unit == "A" {
                let _ = g.set_line_dash(&js_sys::Array::of2(&5.0.into(), &4.0.into()));
            }
            stroke(g, &[c, e], &ink, 1.8);
            let _ = g.set_line_dash(&js_sys::Array::new());
            let side =
                |t: f32| (e.0 - 8.0 * (co * t.cos() - s * t.sin()), e.1 + 8.0 * (s * t.cos() + co * t.sin()));
            stroke(g, &[side(0.45), e, side(-0.45)], &ink, 1.8);
            let out = (e.0 + 12.0 * co, e.1 - 12.0 * s);
            write(
                g,
                &a.label,
                out,
                &ink,
                if co < -0.3 {
                    "right"
                } else if co > 0.3 {
                    "left"
                } else {
                    "center"
                },
            )
        }
    }
}
