//! Themes. The panels read them as CSS variables and the canvas reads the same values directly.
//! To add one, add a row to [`all`].
use cs_core::util::t;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grid {
    Dots,
    /// Ruled like an engineering pad, with a stronger line every five steps.
    Quad,
}

pub type Rgb = u32;

#[derive(Clone, PartialEq)]
pub struct Theme {
    pub id: &'static str,
    pub name: (&'static str, &'static str),
    pub dark: bool,
    pub grid: Grid,
    /// Sheet: background, fine and strong grid.
    pub sheet: Rgb,
    pub minor: Rgb,
    pub major: Rgb,
    /// Panels: background, raised controls, lines, text, quiet text.
    pub panel: Rgb,
    pub raised: Rgb,
    pub rule: Rgb,
    pub ink: Rgb,
    pub dim: Rgb,
    pub accent: Rgb,
    pub on: Rgb,
    /// Circuit: symbols, their fill, cables, labels.
    pub part: Rgb,
    pub fill: Rgb,
    pub wire: Rgb,
    pub note: Rgb,
    /// Cable colours from negative to positive voltage, and the moving current.
    pub neg: Rgb,
    pub zero: Rgb,
    pub pos: Rgb,
    pub flow: Rgb,
    pub bad: Rgb,
    pub warn: Rgb,
    pub ok: Rgb,
    pub trace: [Rgb; 8],
}

/// Colours a cable can take. The first one means "by voltage".
pub const CABLES: [Rgb; 8] = [0, 0xe5484d, 0x3e63dd, 0x30a46c, 0xf2b01e, 0xe8792b, 0x8e4ec6, 0x7a828e];

const ON_DARK: [Rgb; 8] = [0xffd166, 0x7fb4ff, 0xff8fa3, 0x8fe3a1, 0xc9a7ff, 0xffab6b, 0x6fe3d0, 0xe6e6e6];
const ON_LIGHT: [Rgb; 8] = [0xc2255c, 0x1f5fd0, 0x2b8a3e, 0xb35c00, 0x7048c8, 0x0b7285, 0xa61e4d, 0x495057];

pub fn all() -> Vec<Theme> {
    vec![
        Theme {
            id: "graphite",
            name: ("Grafito", "Graphite"),
            dark: true,
            grid: Grid::Dots,
            sheet: 0x16181d,
            minor: 0x2a2e37,
            major: 0x3a404c,
            panel: 0x20242c,
            raised: 0x2b303a,
            rule: 0x363c48,
            ink: 0xeef1f6,
            dim: 0x9aa3b3,
            accent: 0x7fb4ff,
            on: 0x10131a,
            part: 0xe8ecf3,
            fill: 0x20242c,
            wire: 0x7fb4ff,
            note: 0x9aa3b3,
            neg: 0xb59cff,
            zero: 0x7c879a,
            pos: 0x7fb4ff,
            flow: 0xffc46b,
            bad: 0xff8b8b,
            warn: 0xffc46b,
            ok: 0x8fe3a1,
            trace: ON_DARK,
        },
        Theme {
            id: "light",
            name: ("Claro", "Light"),
            dark: false,
            grid: Grid::Dots,
            sheet: 0xf5f6f9,
            minor: 0xdfe3ea,
            major: 0xc5ccd8,
            panel: 0xffffff,
            raised: 0xf0f2f6,
            rule: 0xdfe3ea,
            ink: 0x1b1f27,
            dim: 0x616a79,
            accent: 0x3451d1,
            on: 0xffffff,
            part: 0x1b1f27,
            fill: 0xffffff,
            wire: 0x3d5afe,
            note: 0x616a79,
            neg: 0x7a3fd0,
            zero: 0x8a93a3,
            pos: 0x2f55e8,
            flow: 0xf06a0a,
            bad: 0xc0262d,
            warn: 0x945700,
            ok: 0x1f7a3a,
            trace: ON_LIGHT,
        },
        Theme {
            id: "board",
            name: ("Placa morada", "Purple board"),
            dark: true,
            grid: Grid::Dots,
            sheet: 0x24153b,
            minor: 0x3d2a5c,
            major: 0x523b78,
            panel: 0x301e4c,
            raised: 0x3d2a5c,
            rule: 0x4b3670,
            ink: 0xf3edfa,
            dim: 0xb9a9d1,
            accent: 0xe9be62,
            on: 0x24153b,
            part: 0xf5f1fb,
            fill: 0x301e4c,
            wire: 0xe0ab4c,
            note: 0xb9a9d1,
            neg: 0x7cc4ff,
            zero: 0x9d8bb8,
            pos: 0xf0b04a,
            flow: 0xfff3c4,
            bad: 0xff9a9a,
            warn: 0xffcf70,
            ok: 0x9be38a,
            trace: ON_DARK,
        },
        Theme {
            id: "pad",
            name: ("Cuaderno", "Engineering pad"),
            dark: false,
            grid: Grid::Quad,
            sheet: 0xf4f9ec,
            minor: 0xe2edd4,
            major: 0xc9dcb4,
            panel: 0xffffff,
            raised: 0xf1f6e9,
            rule: 0xd5decb,
            ink: 0x17263a,
            dim: 0x566468,
            accent: 0x1f4e9e,
            on: 0xffffff,
            part: 0x17263a,
            fill: 0xfcfef8,
            wire: 0xb3262e,
            note: 0x566468,
            neg: 0x1f5fa8,
            zero: 0x7b8878,
            pos: 0xb3262e,
            flow: 0xd96a00,
            bad: 0xb3262e,
            warn: 0x8a5a00,
            ok: 0x2e6b34,
            trace: ON_LIGHT,
        },
        Theme {
            id: "contrast",
            name: ("Alto contraste", "High contrast"),
            dark: true,
            grid: Grid::Dots,
            sheet: 0x000000,
            minor: 0x333333,
            major: 0x555555,
            panel: 0x0c0c0c,
            raised: 0x1e1e1e,
            rule: 0x8a8a8a,
            ink: 0xffffff,
            dim: 0xd0d0d0,
            accent: 0xffe14d,
            on: 0x000000,
            part: 0xffffff,
            fill: 0x000000,
            wire: 0xffffff,
            note: 0xe0e0e0,
            neg: 0x5cc8ff,
            zero: 0xbdbdbd,
            pos: 0xff9d4d,
            flow: 0xffe14d,
            bad: 0xff8080,
            warn: 0xffd040,
            ok: 0x80ff9a,
            trace: ON_DARK,
        },
    ]
}

pub fn find(id: &str) -> Theme {
    let v = all();
    let i = v.iter().position(|x| x.id == id).unwrap_or(0);
    v.into_iter().nth(i).unwrap()
}

pub fn css(c: Rgb) -> String {
    format!("#{c:06x}")
}
/// Blend of two colours, `k` from 0 (all `a`) to 1 (all `b`).
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * k).round() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

impl Theme {
    pub fn title(&self) -> &'static str {
        t(self.name.0, self.name.1)
    }
    /// Colour of a cable at voltage `v`, where `max` is the largest in the circuit.
    pub fn volt(&self, v: f64, max: f64) -> Rgb {
        let k = (v / max.max(1e-9)).clamp(-1.0, 1.0) as f32;
        let to = if k < 0.0 { self.neg } else { self.pos };
        mix(self.zero, to, k.abs().powf(0.6))
    }
    /// The variables the style sheet uses.
    pub fn vars(&self) -> String {
        let v: [(&str, Rgb); 21] = [
            ("sheet", self.sheet),
            ("minor", self.minor),
            ("major", self.major),
            ("panel", self.panel),
            ("raised", self.raised),
            ("rule", self.rule),
            ("ink", self.ink),
            ("dim", self.dim),
            ("accent", self.accent),
            ("on", self.on),
            ("part", self.part),
            ("fill", self.fill),
            ("wire", self.wire),
            ("note", self.note),
            ("flow", self.flow),
            ("bad", self.bad),
            ("warn", self.warn),
            ("ok", self.ok),
            ("neg", self.neg),
            ("pos", self.pos),
            ("wash", mix(self.panel, self.accent, 0.16)),
        ];
        let mut s: String = v.iter().map(|(k, c)| format!("--{k}:{};", css(*c))).collect();
        s += if self.dark {
            "color-scheme:dark;--shade:0 10px 30px rgb(0 0 0/.38);"
        } else {
            "color-scheme:light;--shade:0 8px 26px rgb(30 40 60/.13);"
        };
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lum(c: Rgb) -> f64 {
        let f = |s: u32| {
            let x = ((c >> s) & 255) as f64 / 255.0;
            if x <= 0.03928 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
    }
    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
    /// Text must be readable in every theme (WCAG AA).
    #[test]
    fn text_is_readable() {
        for th in all() {
            for (n, a, b) in [
                ("ink", th.ink, th.panel),
                ("ink on raised", th.ink, th.raised),
                ("dim", th.dim, th.panel),
                ("dim on raised", th.dim, th.raised),
                ("note", th.note, th.sheet),
                ("on accent", th.on, th.accent),
                ("accent", th.accent, th.panel),
                ("bad", th.bad, th.panel),
                ("warn", th.warn, th.panel),
                ("ok", th.ok, th.panel),
            ] {
                assert!(contrast(a, b) >= 4.5, "{} {n}: {:.2}", th.id, contrast(a, b))
            }
            for c in th.trace {
                assert!(contrast(c, th.sheet) >= 3.0, "{} trace {c:06x}", th.id)
            }
        }
    }
}
