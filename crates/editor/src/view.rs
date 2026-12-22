//! Position and zoom of the sheet.
/// Size of one grid step at zoom 1, in pixels.
pub const G: f32 = 20.0;

/// `x`, `y` are the pixel position of the sheet's origin; `z` is the zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl View {
    /// Pixels per grid step.
    pub fn px(&self) -> f32 {
        G * self.z
    }
    /// Sheet to pixels.
    pub fn to(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.px(), self.y + y * self.px())
    }
    /// Pixels to sheet.
    pub fn from(&self, p: (f32, f32)) -> (f32, f32) {
        ((p.0 - self.x) / self.px(), (p.1 - self.y) / self.px())
    }
    /// Zoom by `k` while the point under `at` stays put.
    pub fn zoom(&mut self, k: f32, at: (f32, f32)) {
        let (x, y) = self.from(at);
        self.z = (self.z * k).clamp(0.2, 5.0);
        self.x = at.0 - x * self.px();
        self.y = at.1 - y * self.px();
    }
    /// The view that shows the box `b` inside `size`, leaving `m` pixels free on each side
    /// (left, top, right, bottom).
    pub fn fit(b: [f32; 4], size: (f32, f32), m: [f32; 4]) -> View {
        let (w, h) = ((size.0 - m[0] - m[2]).max(40.0), (size.1 - m[1] - m[3]).max(40.0));
        let z = (w / ((b[2] - b[0]).max(1.0) * G)).min(h / ((b[3] - b[1]).max(1.0) * G)).clamp(0.2, 1.7);
        let (cx, cy) = (m[0] + w / 2.0, m[1] + h / 2.0);
        View { z, x: cx - (b[0] + b[2]) / 2.0 * G * z, y: cy - (b[1] + b[3]) / 2.0 * G * z }
    }
}
