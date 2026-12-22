//! Drawing surface used by the parts. The app implements it with egui; `export.rs` implements it for SVG.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ink {
    Line,
    Panel,
    Accent,
    Dim,
    None,
    Rgb(u8, u8, u8),
    Rgba(u8, u8, u8, u8),
}
pub trait Pen {
    /// Polyline in part units: x0,y0,x1,y1,...
    fn line(&mut self, p: &[f32]);
    fn set(&mut self, stroke: Ink, width: f32);
    fn circle(&mut self, x: f32, y: f32, r: f32, fill: Ink);
    fn poly(&mut self, p: &[f32], fill: Ink);
    /// Text stays upright whatever the rotation of the part.
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32);
    fn glow(&mut self, x: f32, y: f32, r: f32, c: (u8, u8, u8), a: f32);
    fn arc(&mut self, x: f32, y: f32, r: f32, a0: f32, a1: f32) {
        let n = 14;
        let mut v = vec![];
        for i in 0..=n {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            v.push(x + r * a.cos());
            v.push(y + r * a.sin());
        }
        self.line(&v);
    }
    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, fill: Ink) {
        self.poly(&[x0, y0, x1, y0, x1, y1, x0, y1], fill)
    }
    fn arrow(&mut self, x: f32, y: f32, dx: f32, dy: f32, s: f32) {
        let l = dx.hypot(dy).max(1e-6);
        let (dx, dy) = (dx / l, dy / l);
        let (bx, by) = (x - dx * s, y - dy * s);
        let (nx, ny) = (-dy * s * 0.5, dx * s * 0.5);
        self.poly(&[x, y, bx + nx, by + ny, bx - nx, by - ny], Ink::Line);
    }
    fn curve(&mut self, a: (f32, f32), c: (f32, f32), b: (f32, f32)) {
        let mut v = vec![];
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let u = 1.0 - t;
            v.push(u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0);
            v.push(u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1);
        }
        self.line(&v);
    }
    /// Reset to the normal outline.
    fn norm(&mut self) {
        self.set(Ink::Line, 1.0)
    }
}
