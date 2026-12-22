//! Files: SVG drawing, CSV data, bill of materials, KiCad-friendly netlist text.
use crate::{
    compile,
    doc::*,
    parts::{self, Look},
    pen::*,
    real,
    res::Res,
    util::*,
};
use std::{collections::BTreeMap, fmt::Write};
struct Svg<'a> {
    s: String,
    p: &'a Part,
    k: f32,
    ink: String,
    w: f32,
}
fn col(i: Ink) -> String {
    match i {
        Ink::Line => "#1d232b".into(),
        Ink::Panel => "#ffffff".into(),
        Ink::Accent => "#0f766e".into(),
        Ink::Dim => "#6b7480".into(),
        Ink::None => "none".into(),
        Ink::Rgb(r, g, b) => format!("rgb({r},{g},{b})"),
        Ink::Rgba(r, g, b, a) => format!("rgba({r},{g},{b},{:.2})", a as f32 / 255.0),
    }
}
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
impl Svg<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let o = self.p.off(x, y);
        ((self.p.x as f32 + o.0) * self.k, (self.p.y as f32 + o.1) * self.k)
    }
    fn pts(&self, p: &[f32]) -> String {
        p.chunks(2)
            .map(|c| {
                let q = self.at(c[0], c[1]);
                format!("{:.1},{:.1}", q.0, q.1)
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}
impl Pen for Svg<'_> {
    fn line(&mut self, p: &[f32]) {
        let q = self.pts(p);
        let _ = write!(
            self.s,
            "<polyline points=\"{q}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\"/>",
            self.ink, self.w
        );
    }
    fn set(&mut self, i: Ink, w: f32) {
        self.ink = col(i);
        self.w = 2.0 * w
    }
    fn circle(&mut self, x: f32, y: f32, r: f32, f: Ink) {
        let q = self.at(x, y);
        let _ = write!(self.s, "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.1}\"/>", q.0, q.1, r * self.k, col(f), self.ink, self.w);
    }
    fn poly(&mut self, p: &[f32], f: Ink) {
        let q = self.pts(p);
        let _ = write!(
            self.s,
            "<polygon points=\"{q}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{:.1}\"/>",
            col(f),
            self.ink,
            self.w
        );
    }
    fn text(&mut self, s: &str, x: f32, y: f32, z: f32) {
        let q = self.at(x, y);
        let _ = write!(self.s, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"{z}\" fill=\"{}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>", q.0, q.1, self.ink, esc(s));
    }
    fn glow(&mut self, _: f32, _: f32, _: f32, _: (u8, u8, u8), _: f32) {}
}
/// Sheet-space box of a part, label included.
pub fn part_box(p: &Part) -> [f32; 4] {
    let Some(d) = parts::get(&p.ty) else { return [p.x as f32, p.y as f32, p.x as f32, p.y as f32] };
    let b = d.bbox;
    let (q, r) = (p.off(b[0], b[1]), p.off(b[2], b[3]));
    let (x, y) = (p.x as f32, p.y as f32);
    [x + q.0.min(r.0), y + q.1.min(r.1), x + q.0.max(r.0), y + q.1.max(r.1)]
}
pub fn bounds(doc: &Doc) -> Option<[f32; 4]> {
    let mut b: Option<[f32; 4]> = None;
    let mut add = |q: [f32; 4]| {
        b = Some(b.map_or(q, |b| [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[2]), b[3].max(q[3])]))
    };
    for p in &doc.comps {
        add(part_box(p))
    }
    for w in &doc.wires {
        let (a, b, c, d) = (w.x1 as f32, w.y1 as f32, w.x2 as f32, w.y2 as f32);
        add([a.min(c), b.min(d), a.max(c), b.max(d)])
    }
    b
}
/// Where and what to write next to a part: x, y, whether the text starts there (or is centred), and the text.
pub fn label_of(p: &Part) -> Option<(f32, f32, bool, String)> {
    let d = parts::get(&p.ty)?;
    if d.no_label {
        return None;
    }
    let v = (d.label)(p);
    let (x, y) = (p.x as f32, p.y as f32);
    let b = part_box(p);
    if d.plain {
        return Some((x, y, false, v));
    }
    if p.ty == "rail" {
        let o = p.off(0.0, -1.0);
        return Some(match p.rot % 4 {
            1 => (x + 1.0, y, true, v),
            3 => (x - 1.05 - 0.27 * v.chars().count() as f32, y, true, v),
            _ => (x + o.0, y + o.1 * 1.25, false, v),
        });
    }
    let s = if v.is_empty() { p.id.clone() } else { format!("{}  {v}", p.id) };
    if (d.two && p.rot % 2 == 1) || (!d.two && d.lab.1 > -0.5) {
        return Some((b[2] + 0.35, y, true, s));
    }
    Some(((b[0] + b[2]) / 2.0, b[1] - 0.35, false, s))
}
pub fn svg(doc: &Doc) -> String {
    let k = 18.0;
    let b = bounds(doc).unwrap_or([0.0, 0.0, 10.0, 10.0]);
    let m = 2.5;
    let (x, y, w, h) =
        ((b[0] - m) * k, (b[1] - m) * k, (b[2] - b[0] + 2.0 * m) * k, (b[3] - b[1] + 2.0 * m) * k);
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x:.0} {y:.0} {w:.0} {h:.0}\" width=\"{w:.0}\" height=\"{h:.0}\" font-family=\"JetBrains Mono, monospace\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><rect x=\"{x:.0}\" y=\"{y:.0}\" width=\"{w:.0}\" height=\"{h:.0}\" fill=\"#ffffff\"/>");
    for w in &doc.wires {
        let _ = write!(
            s,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#1d232b\" stroke-width=\"2\"/>",
            w.x1 as f32 * k,
            w.y1 as f32 * k,
            w.x2 as f32 * k,
            w.y2 as f32 * k
        );
    }
    for p in &doc.comps {
        let Some(d) = parts::get(&p.ty) else { continue };
        let mut g = Svg { s, p, k, ink: "#1d232b".into(), w: 2.0 };
        d.paint(&mut g, &Look { p, at: None, frame: None, spin: 0.0 });
        s = g.s;
        if let Some((x, y, left, l)) = label_of(p) {
            let a = if left { "start" } else { "middle" };
            let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"11\" fill=\"#1d232b\" text-anchor=\"{a}\" dominant-baseline=\"central\">{}</text>", x * k, y * k, esc(&l));
        }
    }
    for (q, n) in junctions(doc) {
        if n > 2 {
            let _ = write!(
                s,
                "<circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"#1d232b\"/>",
                q.0 as f32 * k,
                q.1 as f32 * k
            );
        }
    }
    s.push_str("</svg>");
    s
}
/// How many wire ends and pins meet at each point.
pub fn junctions(doc: &Doc) -> BTreeMap<Pt, usize> {
    let mut m = BTreeMap::new();
    for w in &doc.wires {
        *m.entry(w.a()).or_default() += 1;
        *m.entry(w.b()).or_default() += 1
    }
    for p in &doc.comps {
        if let Some(d) = parts::get(&p.ty) {
            for k in 0..d.pins.len() {
                *m.entry(d.pin(p, k)).or_default() += 1
            }
        }
    }
    m
}
pub fn csv(r: &Res, cols: &[(String, res::V)]) -> String {
    let mut s = String::from("t");
    for c in cols {
        let _ = write!(s, ",\"{}\"", c.0.replace('"', "'"));
    }
    s.push('\n');
    for i in 0..r.t.len() {
        let _ = write!(s, "{:e}", r.t[i]);
        for c in cols {
            let _ = write!(s, ",{:e}", c.1.get(i).copied().unwrap_or(0.0));
        }
        s.push('\n')
    }
    s
}
use crate::res;
pub fn bom(doc: &Doc) -> String {
    let mut m: BTreeMap<(String, String, String), Vec<String>> = BTreeMap::new();
    for p in &doc.comps {
        let Some(d) = parts::get(&p.ty) else { continue };
        if d.no_sim || matches!(p.ty.as_str(), "rail" | "testpoint" | "probe" | "logicin" | "label") {
            continue;
        }
        let mk = real::find(&p.s("part")).map_or(String::new(), |i| real::db().list[i].mfr.to_string());
        m.entry((d.title().into(), (d.label)(p), mk)).or_default().push(p.id.clone())
    }
    let mut s = format!(
        "{},{},{},{},{}\n",
        t("Cantidad", "Qty"),
        t("Componente", "Part"),
        t("Valor", "Value"),
        t("Fabricante", "Maker"),
        t("Referencias", "References")
    );
    for (k, v) in m {
        let _ = writeln!(s, "{},\"{}\",\"{}\",\"{}\",\"{}\"", v.len(), k.0, k.1, k.2, v.join(" "));
    }
    s
}
pub fn netlist(doc: &Doc) -> String {
    let ev = Default::default();
    let pins = Default::default();
    compile::compile(doc, &compile::Run { kind: compile::Kind::Tran, end: None, ev: &ev, pins: &pins })
        .netlist
}
