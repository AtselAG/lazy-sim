//! Part symbols and small pictures of circuits as SVG. They use the CSS variables of the theme.
use crate::theme::{css, CABLES};
use cs_core::{
    doc::*,
    examples,
    export::{self, esc},
    parts::{self, Look},
    pen::{Ink, Pen},
};
use std::fmt::Write;

const K: f32 = 10.0;

struct SvgPen<'a> {
    s: String,
    p: &'a Part,
    ink: String,
    /// Outline width before the part changes it.
    unit: f32,
    w: f32,
}
fn colour(i: Ink) -> String {
    match i {
        Ink::Line => "currentColor".into(),
        Ink::Panel => "var(--fill)".into(),
        Ink::Accent => "var(--flow)".into(),
        Ink::Dim => "var(--note)".into(),
        Ink::None => "none".into(),
        Ink::Rgb(r, g, b) => format!("rgb({r},{g},{b})"),
        Ink::Rgba(r, g, b, a) => format!("rgba({r},{g},{b},{:.2})", a as f32 / 255.0),
    }
}
impl SvgPen<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let o = self.p.off(x, y);
        ((self.p.x as f32 + o.0) * K, (self.p.y as f32 + o.1) * K)
    }
    fn pts(&self, p: &[f32]) -> String {
        let one = |c: &[f32]| {
            let q = self.at(c[0], c[1]);
            format!("{:.1},{:.1}", q.0, q.1)
        };
        p.chunks(2).map(one).collect::<Vec<_>>().join(" ")
    }
}
impl Pen for SvgPen<'_> {
    fn line(&mut self, p: &[f32]) {
        let q = self.pts(p);
        let _ = write!(
            self.s,
            r#"<polyline points="{q}" fill="none" stroke="{}" stroke-width="{:.2}"/>"#,
            self.ink, self.w
        );
    }
    fn set(&mut self, i: Ink, w: f32) {
        self.ink = colour(i);
        self.w = self.unit * w
    }
    fn circle(&mut self, x: f32, y: f32, r: f32, f: Ink) {
        let q = self.at(x, y);
        let _ = write!(
            self.s,
            r#"<circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="{:.2}"/>"#,
            q.0,
            q.1,
            r * K,
            colour(f),
            self.ink,
            self.w
        );
    }
    fn poly(&mut self, p: &[f32], f: Ink) {
        let q = self.pts(p);
        let _ = write!(
            self.s,
            r#"<polygon points="{q}" fill="{}" stroke="{}" stroke-width="{:.2}"/>"#,
            colour(f),
            self.ink,
            self.w
        );
    }
    fn text(&mut self, s: &str, x: f32, y: f32, z: f32) {
        let q = self.at(x, y);
        let _ = write!(
            self.s,
            r#"<text x="{:.1}" y="{:.1}" font-size="{:.1}" fill="{}" text-anchor="middle" dominant-baseline="central">{}</text>"#,
            q.0,
            q.1,
            z * K / 18.0,
            self.ink,
            esc(s)
        );
    }
    fn glow(&mut self, _: f32, _: f32, _: f32, _: (u8, u8, u8), _: f32) {}
}
fn draw(s: String, p: &Part, unit: f32) -> String {
    let Some(d) = parts::get(&p.ty) else { return s };
    let mut g = SvgPen { s, p, ink: "currentColor".into(), unit, w: unit };
    if d.plain {
        g.text(&p.s("text"), 0.0, 0.0, 14.0)
    } else {
        d.paint(&mut g, &Look { p, at: None, frame: None, spin: 0.0 })
    }
    g.s
}
fn open(b: [f32; 4], m: f32) -> String {
    let (x, y) = ((b[0] - m) * K, (b[1] - m) * K);
    let (w, h) = ((b[2] - b[0] + 2.0 * m) * K, (b[3] - b[1] + 2.0 * m) * K);
    format!(
        r#"<svg viewBox="{x:.0} {y:.0} {w:.0} {h:.0}" aria-hidden="true" stroke-linecap="round" stroke-linejoin="round">"#
    )
}

/// Symbol of a part for lists. The line keeps the same weight whatever the size of the part.
pub fn part(ty: &str) -> String {
    let Some(d) = parts::get(ty) else { return String::new() };
    if d.plain {
        return r#"<svg viewBox="0 0 60 36" aria-hidden="true"><text x="30" y="19" font-size="18" text-anchor="middle" dominant-baseline="central" fill="currentColor">Aa</text></svg>"#.into();
    }
    let p = examples::make(ty, 0, 0, 0, &[]);
    let b = export::part_box(&p);
    // about 60 by 36 pixels on screen
    let scale = (60.0 / ((b[2] - b[0] + 0.6) * K)).min(36.0 / ((b[3] - b[1] + 0.6) * K));
    draw(open(b, 0.3), &p, 1.4 / scale.min(1.6)) + "</svg>"
}

/// Small picture of a circuit.
pub fn circuit(doc: &Doc) -> String {
    let b = export::bounds(doc).unwrap_or([0.0, 0.0, 16.0, 9.0]);
    let unit = ((b[2] - b[0]).max((b[3] - b[1]) * 1.7) / 26.0).clamp(1.0, 4.0);
    let mut s = open(b, 1.2);
    for w in &doc.wires {
        let c = if w.c > 0 { css(CABLES[w.c as usize % 8]) } else { "var(--wire)".into() };
        let at = [w.x1, w.y1, w.x2, w.y2].map(|v| v as f32 * K);
        let _ = write!(
            s,
            r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{c}" stroke-width="{:.2}"/>"#,
            at[0],
            at[1],
            at[2],
            at[3],
            unit * 1.1
        );
    }
    for p in &doc.comps {
        s = draw(s, p, unit)
    }
    s + "</svg>"
}
