//! Draws the sheet on a Canvas 2D: grid, cables, moving current, parts and the marks of the tools.
use crate::{
    cx::Extra,
    theme::{css, mix, Grid, Theme, CABLES},
};
use cs_core::{
    check::Level,
    doc::*,
    export,
    parts::{self, Look},
    pen::{Ink, Pen},
    res::At,
    route,
    util::*,
    wires,
};
use cs_editor::{
    state::{App, Drag, Tool},
    view::View,
};
use std::{collections::HashSet, f64::consts::TAU};
use web_sys::CanvasRenderingContext2d as Ctx;

type P2 = (f32, f32);

pub fn font(size: f32, bold: bool) -> String {
    format!(
        "{} {size:.1}px 'JetBrains Mono', 'PingFang SC', 'Microsoft YaHei', 'Noto Sans SC', monospace",
        if bold { 600 } else { 400 }
    )
}
fn path(g: &Ctx, pts: &[P2]) {
    g.begin_path();
    for (i, p) in pts.iter().enumerate() {
        if i == 0 {
            g.move_to(p.0 as f64, p.1 as f64)
        } else {
            g.line_to(p.0 as f64, p.1 as f64)
        }
    }
}
pub fn stroke(g: &Ctx, pts: &[P2], c: &str, w: f32) {
    g.set_stroke_style_str(c);
    g.set_line_width(w as f64);
    path(g, pts);
    g.stroke()
}
pub fn disc(g: &Ctx, p: P2, r: f32, c: &str) {
    g.set_fill_style_str(c);
    g.begin_path();
    let _ = g.arc(p.0 as f64, p.1 as f64, r as f64, 0.0, TAU);
    g.fill()
}
pub fn ring(g: &Ctx, p: P2, r: f32, c: &str, w: f32) {
    g.set_stroke_style_str(c);
    g.set_line_width(w as f64);
    g.begin_path();
    let _ = g.arc(p.0 as f64, p.1 as f64, r as f64, 0.0, TAU);
    g.stroke()
}
pub fn write(g: &Ctx, s: &str, p: P2, c: &str, align: &str) {
    g.set_fill_style_str(c);
    g.set_text_align(align);
    let _ = g.fill_text(s, p.0 as f64, p.1 as f64);
}
pub fn round_rect(g: &Ctx, x: f32, y: f32, w: f32, h: f32, r: f32) {
    g.begin_path();
    let _ = g.round_rect_with_f64(x as f64, y as f64, w as f64, h as f64, r as f64);
}

/// Draws one part. Coordinates come in grid steps around the part's own origin.
pub struct SheetPen<'a> {
    g: &'a Ctx,
    th: &'a Theme,
    v: View,
    p: &'a Part,
    base: u32,
    ink: String,
    w: f32,
}
impl<'a> SheetPen<'a> {
    pub fn new(g: &'a Ctx, th: &'a Theme, v: View, p: &'a Part, base: u32) -> Self {
        SheetPen { g, th, v, p, base, ink: css(base), w: (1.8 * v.z).clamp(1.0, 5.0) }
    }
    fn at(&self, x: f32, y: f32) -> P2 {
        let q = self.p.off(x, y);
        self.v.to(self.p.x as f32 + q.0, self.p.y as f32 + q.1)
    }
    fn all(&self, p: &[f32]) -> Vec<P2> {
        p.chunks(2).map(|c| self.at(c[0], c[1])).collect()
    }
    fn colour(&self, i: Ink) -> Option<String> {
        Some(match i {
            Ink::Line => css(self.base),
            Ink::Panel => css(self.th.fill),
            Ink::Accent => css(self.th.flow),
            Ink::Dim => css(self.th.note),
            Ink::None => return None,
            Ink::Rgb(r, g, b) => format!("rgb({r},{g},{b})"),
            Ink::Rgba(r, g, b, a) => format!("rgba({r},{g},{b},{:.3})", a as f32 / 255.0),
        })
    }
}
impl Pen for SheetPen<'_> {
    fn line(&mut self, p: &[f32]) {
        stroke(self.g, &self.all(p), &self.ink, self.w)
    }
    fn set(&mut self, i: Ink, w: f32) {
        self.ink = self.colour(i).unwrap_or("transparent".into());
        self.w = (1.8 * w * self.v.z).clamp(0.8, 9.0)
    }
    fn circle(&mut self, x: f32, y: f32, r: f32, f: Ink) {
        let (c, r) = (self.at(x, y), r * self.v.px());
        if let Some(f) = self.colour(f) {
            disc(self.g, c, r, &f)
        }
        ring(self.g, c, r, &self.ink, self.w)
    }
    fn poly(&mut self, p: &[f32], f: Ink) {
        path(self.g, &self.all(p));
        self.g.close_path();
        if let Some(f) = self.colour(f) {
            self.g.set_fill_style_str(&f);
            self.g.fill()
        }
        self.g.set_stroke_style_str(&self.ink);
        self.g.set_line_width(self.w as f64);
        self.g.stroke()
    }
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32) {
        let z = size * self.v.z * 1.1;
        if z < 4.5 {
            return;
        }
        self.g.set_font(&font(z, false));
        write(self.g, s, self.at(x, y), &self.ink, "center")
    }
    fn glow(&mut self, x: f32, y: f32, r: f32, c: (u8, u8, u8), a: f32) {
        let (q, r) = (self.at(x, y), r * self.v.px());
        let (qx, qy) = (q.0 as f64, q.1 as f64);
        let Ok(f) = self.g.create_radial_gradient(qx, qy, 0.0, qx, qy, r as f64) else { return };
        let _ =
            f.add_color_stop(0.0, &format!("rgba({},{},{},{:.3})", c.0, c.1, c.2, a.clamp(0.0, 1.0) * 0.55));
        let _ = f.add_color_stop(1.0, &format!("rgba({},{},{},0)", c.0, c.1, c.2));
        self.g.set_fill_style_canvas_gradient(&f);
        self.g.begin_path();
        let _ = self.g.arc(qx, qy, r as f64, 0.0, TAU);
        self.g.fill()
    }
}

/// Everything on the sheet. `dt` moves the current.
pub fn sheet(g: &Ctx, a: &App, x: &mut Extra, th: &Theme, size: P2, dt: f32) {
    draw(g, a, x, th, a.view, size, dt, false)
}
#[allow(clippy::too_many_arguments)]
fn draw(g: &Ctx, a: &App, x: &mut Extra, th: &Theme, v: View, size: P2, dt: f32, clean: bool) {
    g.set_line_cap("round");
    g.set_line_join("round");
    g.set_text_baseline("middle");
    g.set_fill_style_str(&css(th.sheet));
    g.fill_rect(0.0, 0.0, size.0 as f64, size.1 as f64);
    if !clean {
        grid(g, th, v, size)
    }
    let seen = |a: P2, b: P2| {
        let m = 60.0;
        a.0.max(b.0) > -m && a.0.min(b.0) < size.0 + m && a.1.max(b.1) > -m && a.1.min(b.1) < size.1 + m
    };
    cables(g, a, x, th, v, &seen, dt, clean);
    components(g, a, x, th, v, &seen, dt, clean);
    if !clean {
        tools(g, a, th)
    }
}

/// The circuit alone, from another point of view. Used for images.
pub fn sheet_at(g: &Ctx, a: &App, th: &Theme, view: View, size: P2) {
    draw(g, a, &mut Extra::default(), th, view, size, 0.0, true)
}

fn grid(g: &Ctx, th: &Theme, v: View, size: P2) {
    let px = v.px();
    let (x0, y0) = v.from((0.0, 0.0));
    let (x1, y1) = v.from(size);
    let (x0, x1, y0, y1) = (x0.ceil() as i32, x1 as i32, y0.ceil() as i32, y1 as i32);
    let step = if px < 5.0 {
        10
    } else if px < 11.0 {
        5
    } else {
        1
    };
    let fifth = |n: i32| n.rem_euclid(5) == 0;
    match th.grid {
        Grid::Quad => {
            for strong in [false, true] {
                g.set_stroke_style_str(&css(if strong { th.major } else { th.minor }));
                g.set_line_width(1.0);
                g.begin_path();
                for x in (x0..=x1).filter(|x| x.rem_euclid(step) == 0 && fifth(*x) == strong) {
                    let q = v.to(x as f32, 0.0).0.round() as f64 + 0.5;
                    g.move_to(q, 0.0);
                    g.line_to(q, size.1 as f64)
                }
                for y in (y0..=y1).filter(|y| y.rem_euclid(step) == 0 && fifth(*y) == strong) {
                    let q = v.to(0.0, y as f32).1.round() as f64 + 0.5;
                    g.move_to(0.0, q);
                    g.line_to(size.0 as f64, q)
                }
                g.stroke()
            }
        }
        Grid::Dots => {
            let r = (0.05 * px).clamp(0.7, 1.4) as f64;
            g.set_fill_style_str(&css(th.major));
            for y in (y0..=y1).filter(|y| y.rem_euclid(step) == 0) {
                for x in (x0..=x1).filter(|x| x.rem_euclid(step) == 0) {
                    let q = v.to(x as f32, y as f32);
                    g.fill_rect(q.0 as f64 - r, q.1 as f64 - r, 2.0 * r, 2.0 * r)
                }
            }
        }
    }
}

/// Dots that move along a path at a pace that follows the current `i`.
fn flow(g: &Ctx, a: &App, x: &mut Extra, th: &Theme, key: String, pts: &[P2], i: f64, dt: f32) {
    let big = a.sim.res.as_ref().map_or(1.0, |r| r.iref);
    let k = (i.abs() / big).min(1.6) as f32;
    if k < 1e-4 || i.abs() < 1e-11 {
        return;
    }
    let pace = if a.sim.playing { i.signum() as f32 * (0.4 + 2.4 * k.powf(0.6)) } else { 0.0 };
    let phase = x.phase.entry(key).or_insert(0.0);
    *phase = (*phase + pace * dt / 1.5).rem_euclid(1.0);
    let gap = a.view.px() * 1.5;
    let r = (1.7 + 1.2 * k.min(1.0)) * a.view.z.clamp(0.6, 1.5);
    let c = css(th.flow);
    let mut at = *phase * gap;
    for w in pts.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let l = dx.hypot(dy);
        if l < 0.1 {
            continue;
        }
        while at < l {
            disc(g, (w[0].0 + dx * at / l, w[0].1 + dy * at / l), r, &c);
            at += gap
        }
        at -= l
    }
}

#[allow(clippy::too_many_arguments)]
fn cables(
    g: &Ctx,
    a: &App,
    x: &mut Extra,
    th: &Theme,
    v: View,
    seen: &dyn Fn(P2, P2) -> bool,
    dt: f32,
    clean: bool,
) {
    let res = a.sim.res.clone();
    let now = a.sim.now;
    let w = (2.1 * v.z).clamp(1.2, 5.0);
    let idle = !clean && a.drag == Drag::None && a.armed.is_none() && !a.touch;
    let hot: HashSet<u32> = match a.hover {
        Some(p) if idle => {
            a.wires_at(v.from(p), 0.35).first().map(|x| wires::cable(&a.doc, x.1)).unwrap_or_default()
        }
        _ => HashSet::new(),
    };
    let ends = |w: &Wire| (v.to(w.x1 as f32, w.y1 as f32), v.to(w.x2 as f32, w.y2 as f32));
    for c in &a.doc.wires {
        let (p, q) = ends(c);
        if !seen(p, q) {
            continue;
        }
        let ink = match &res {
            _ if c.c > 0 => CABLES[c.c as usize % 8],
            Some(r) if a.prefs.volts && r.wire_net.contains_key(&c.id) => {
                th.volt(r.wire_v(c.id, now), r.vmax)
            }
            _ => th.wire,
        };
        if !clean && a.wsel.contains(&c.id) {
            stroke(g, &[p, q], &css(mix(th.sheet, th.accent, 0.42)), w + 8.0)
        } else if hot.contains(&c.id) {
            stroke(g, &[p, q], &css(mix(th.sheet, th.ink, 0.16)), w + 6.0)
        }
        stroke(g, &[p, q], &css(ink), w)
    }
    let joined: HashSet<Pt> = a.doc.wires.iter().flat_map(|w| [w.a(), w.b()]).collect();
    for (p, n) in export::junctions(&a.doc) {
        let q = v.to(p.0 as f32, p.1 as f32);
        if !seen(q, q) {
            continue;
        }
        if n > 2 {
            disc(g, q, (3.6 * v.z).clamp(2.0, 8.0), &css(th.part))
        } else if n == 1 && !clean && v.z > 0.35 {
            let loose = joined.contains(&p);
            let r = (if loose { 3.4 } else { 2.7 } * v.z).clamp(1.9, 6.0);
            disc(g, q, r, &css(th.sheet));
            ring(g, q, r, &css(if loose { th.warn } else { th.part }), 1.3)
        }
    }
    if let (true, Some(r)) = (a.prefs.flow, &res) {
        for c in a.doc.wires.iter().filter(|c| r.wire_coef.contains_key(&c.id)) {
            let (p, q) = ends(c);
            if seen(p, q) {
                flow(g, a, x, th, format!("w{}", c.id), &[p, q], r.wire_i(c.id, now), dt)
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn components(
    g: &Ctx,
    a: &App,
    x: &mut Extra,
    th: &Theme,
    v: View,
    seen: &dyn Fn(P2, P2) -> bool,
    dt: f32,
    clean: bool,
) {
    let res = a.sim.res.clone();
    let now = a.sim.now;
    for p in &a.doc.comps {
        let Some(d) = parts::get(&p.ty) else { continue };
        let b = export::part_box(p);
        let (lo, hi) = (v.to(b[0], b[1]), v.to(b[2], b[3]));
        if !seen(lo, hi) {
            continue;
        }
        if !clean && a.sel.contains(&p.id) {
            round_rect(g, lo.0 - 6.0, lo.1 - 6.0, hi.0 - lo.0 + 12.0, hi.1 - lo.1 + 12.0, 8.0);
            g.set_fill_style_str(&css(mix(th.sheet, th.accent, 0.12)));
            g.fill();
            g.set_stroke_style_str(&css(th.accent));
            g.set_line_width(1.4);
            g.stroke()
        }
        if d.plain {
            g.set_font(&font(14.0 * v.z, false));
            write(g, &p.s("text"), v.to(p.x as f32, p.y as f32), &css(th.part), "center");
            continue;
        }
        let at = res.as_ref().and_then(|r| At::new(r, p, now));
        let speed = at
            .as_ref()
            .filter(|_| d.id.contains("motor"))
            .map_or(0.0, |a| a.x(&format!("v(w_{})", p.id.to_lowercase())));
        let spin = if speed != 0.0 {
            let k = x.phase.entry(format!("spin{}", p.id)).or_insert(0.0);
            if a.sim.playing {
                *k = (*k + (speed.signum() * speed.abs().sqrt() * 0.7) as f32 * dt).rem_euclid(TAU as f32)
            }
            *k
        } else {
            0.0
        };
        let frame = res.as_ref().and_then(|r| r.frame(&p.id, now));
        d.paint(&mut SheetPen::new(g, th, v, p, th.part), &Look { p, at: at.as_ref(), frame, spin });
        if let (true, Some(at)) = (a.prefs.flow, &at) {
            for (k, l) in flow_paths(p, &d) {
                let on = |c: &[f32]| {
                    let q = p.off(c[0], c[1]);
                    v.to(p.x as f32 + q.0, p.y as f32 + q.1)
                };
                let pts: Vec<P2> = l.chunks(2).map(on).collect();
                flow(g, a, x, th, format!("{}:{k}", p.id), &pts, at.i(k), dt)
            }
        }
        if v.z > 0.42 {
            label(g, a, th, v, p, &d, at.as_ref())
        }
        let worst =
            a.sim.issues.iter().filter(|i| i.id == p.id && i.level != Level::Tip).map(|i| i.level).min();
        if let (Some(l), false) = (worst, clean) {
            let c = (hi.0 + 6.0, lo.1 - 6.0);
            disc(g, c, 8.5, &css(th.sheet));
            disc(g, c, 7.0, &css(if l == Level::Bad { th.bad } else { th.warn }));
            g.set_font(&font(10.5, true));
            write(g, "!", (c.0, c.1 + 0.5), &css(th.sheet), "center")
        }
    }
}

/// Where the current runs inside a part: (pin, points in part units).
fn flow_paths(p: &Part, d: &parts::Def) -> Vec<(usize, Vec<f32>)> {
    if !d.two {
        return d.leads.iter().cloned().enumerate().collect();
    }
    if matches!(p.ty.as_str(), "capacitor" | "cpol") {
        return vec![(0, vec![-2.0, 0.0, -0.2, 0.0]), (1, vec![2.0, 0.0, 0.2, 0.0])];
    }
    vec![(0, vec![-2.0, 0.0, 2.0, 0.0])]
}

fn label(g: &Ctx, a: &App, th: &Theme, v: View, p: &Part, d: &parts::Def, at: Option<&At>) {
    let Some((x, y, left, mut s)) = export::label_of(p) else { return };
    if a.prefs.names {
        s = s.split("  ").next().unwrap_or("").into()
    }
    if let Some(at) = at {
        if let Some(f) = d.live_label {
            s = format!("{}  {}", p.id, f(p, at))
        } else if a.prefs.values && d.two {
            s = format!("{}  {}  {}", p.id, fmt(at.v(0) - at.v(1), "V"), fmt(at.i(0), "A"))
        }
    }
    g.set_font(&font((11.0 * v.z).clamp(7.0, 20.0), false));
    write(g, &s, v.to(x, y), &css(th.note), if left { "left" } else { "center" })
}

fn tools(g: &Ctx, a: &App, th: &Theme) {
    let v = a.view;
    let ink = css(th.accent);
    let node = |p: Pt| ring(g, v.to(p.0 as f32, p.1 as f32), 7.0, &ink, 2.0);
    if let (Drag::Box { from, .. }, Some(h)) = (&a.drag, a.hover) {
        let p = v.to(from.0, from.1);
        round_rect(g, p.0.min(h.0), p.1.min(h.1), (p.0 - h.0).abs(), (p.1 - h.1).abs(), 4.0);
        g.set_global_alpha(0.14);
        g.set_fill_style_str(&ink);
        g.fill();
        g.set_global_alpha(1.0);
        g.set_stroke_style_str(&ink);
        g.set_line_width(1.2);
        g.stroke()
    }
    let reach = if a.touch { 0.75 } else { 0.5 };
    let from = match &a.drag {
        Drag::Wire { from } => Some(*from),
        _ => a.sticky,
    };
    match (from, a.hover) {
        (Some(p), Some(h)) => {
            let w = v.from(h);
            let to = a.node_at(w, reach).unwrap_or((w.0.round() as i32, w.1.round() as i32));
            if (to.0 - p.0).abs() + (to.1 - p.1).abs() < 400 {
                let r = route::route(&a.doc, p, to, &HashSet::new());
                let pts: Vec<P2> = r.iter().map(|q| v.to(q.0 as f32, q.1 as f32)).collect();
                stroke(g, &pts, &ink, (2.6 * v.z).max(1.6))
            }
            node(p);
            node(to)
        }
        (Some(p), None) => node(p),
        (None, Some(h)) if a.drag == Drag::None && a.armed.is_none() => {
            if !matches!(a.tool, Tool::Pan | Tool::Box) {
                if let Some(n) = a.node_at(v.from(h), 0.5) {
                    node(n)
                }
            }
        }
        _ => {}
    }
    if let (Some(p), Some(_)) = (&a.armed, a.hover) {
        if let Some(d) = parts::get(&p.ty) {
            g.set_global_alpha(0.85);
            if d.plain {
                g.set_font(&font(14.0 * v.z, false));
                write(g, &p.s("text"), v.to(p.x as f32, p.y as f32), &ink, "center")
            } else {
                d.paint(
                    &mut SheetPen::new(g, th, v, p, th.accent),
                    &Look { p, at: None, frame: None, spin: 0.0 },
                )
            }
            for k in 0..d.pins.len() {
                let q = d.pin(p, k);
                disc(g, v.to(q.0 as f32, q.1 as f32), 3.5, &ink)
            }
            g.set_global_alpha(1.0)
        }
    }
}
