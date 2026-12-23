//! Supplies, signal sources and references.
use super::*;
fn plus(g: &mut dyn Pen, x: f32) {
    g.text("+", x, -0.55, 13.0)
}
fn src(id: &str, es: &str, en: &str) -> Def {
    Def::two(id, es, en, "V").bb([-2.0, -1.0, 2.0, 1.0]).info(|p, a| rows_vip(p, a, true)).with(|d| {
        d.source = true;
        d.rot0 = 1;
        d.vsrc = Some((0, 1))
    })
}
fn round(g: &mut dyn Pen) {
    g.line(&[-2.0, 0.0, -0.9, 0.0]);
    g.line(&[0.9, 0.0, 2.0, 0.0]);
    g.circle(0.0, 0.0, 0.9, Ink::None);
    plus(g, -1.45)
}
fn hz(p: &Part) -> f64 {
    p.q("f", 1e-3)
}
fn cell(g: &mut dyn Pen, _: &Look) {
    g.line(&[-2.0, 0.0, -0.25, 0.0]);
    g.line(&[0.25, 0.0, 2.0, 0.0]);
    g.line(&[-0.25, -0.85, -0.25, 0.85]);
    g.set(Ink::Line, 2.2);
    g.line(&[0.25, -0.42, 0.25, 0.42]);
    g.norm();
    plus(g, -0.95)
}
fn ctl(id: &str, es: &str, en: &str, pre: &'static str) -> Def {
    Def::multi(id, es, en, pre, &[(-2, -1), (-2, 1), (2, -1), (2, 1)], [-2.0, -1.4, 2.0, 1.4]).leads(&[
        &[-2.0, -1.0, -1.2, -1.0],
        &[-2.0, 1.0, -1.2, 1.0],
        &[2.0, -1.0, 1.0, -1.0, 1.0, 0.0],
        &[2.0, 1.0, 1.0, 1.0, 1.0, 0.0],
    ])
}
fn ctl_draw(g: &mut dyn Pen) {
    for y in [-1.0f32, 1.0] {
        g.line(&[-2.0, y, -1.2, y]);
        g.line(&[2.0, y, 1.0, y, 1.0, 0.7 * y]);
        g.text(if y < 0.0 { "+" } else { "−" }, -0.85, y, 11.0)
    }
    g.poly(&[1.0, -0.7, 1.6, 0.0, 1.0, 0.7, 0.4, 0.0], Ink::None)
}
/// Functions ngspice knows in a formula, with how many values they take.
const FUNCS: &[(&str, usize)] = &[
    ("abs", 1),
    ("acos", 1),
    ("acosh", 1),
    ("asin", 1),
    ("asinh", 1),
    ("atan", 1),
    ("atanh", 1),
    ("ceil", 1),
    ("cos", 1),
    ("cosh", 1),
    ("exp", 1),
    ("floor", 1),
    ("ln", 1),
    ("log", 1),
    ("log10", 1),
    ("max", 2),
    ("min", 2),
    ("nint", 1),
    ("pow", 2),
    ("pwr", 2),
    ("sgn", 1),
    ("sin", 1),
    ("sinh", 1),
    ("sqrt", 1),
    ("tan", 1),
    ("tanh", 1),
    ("u", 1),
    ("uramp", 1),
    ("ternary_fcn", 3),
];
/// Check a formula of `time` and write it the way ngspice reads it.
pub fn formula(s: &str) -> Result<String, String> {
    struct F<'a> {
        b: &'a [u8],
        i: usize,
        o: String,
        deep: usize,
    }
    type R = Result<(), String>;
    impl F<'_> {
        fn see(&mut self) -> u8 {
            while self.b.get(self.i).map_or(false, |c| c.is_ascii_whitespace()) {
                self.i += 1
            }
            self.b.get(self.i).copied().unwrap_or(0)
        }
        fn eat(&mut self, c: u8) -> R {
            if self.see() != c {
                return Err(format!("{} {}", t("falta", "missing"), c as char));
            }
            self.i += 1;
            self.o.push(c as char);
            Ok(())
        }
        fn word(&mut self, ok: fn(u8) -> bool) -> String {
            let a = self.i;
            while self.b.get(self.i).map_or(false, |c| ok(*c)) {
                self.i += 1
            }
            String::from_utf8_lossy(&self.b[a..self.i]).to_lowercase()
        }
        fn all(&mut self) -> R {
            self.deep += 1;
            if self.deep > 40 {
                return Err(t("tiene demasiados paréntesis", "it has too many brackets").into());
            }
            self.one()?;
            loop {
                match self.see() {
                    c @ (b'+' | b'-' | b'*' | b'/' | b'^') => self.eat(c)?,
                    c @ (b'<' | b'>') => {
                        self.eat(c)?;
                        if self.b.get(self.i) == Some(&b'=') {
                            self.eat(b'=')?
                        }
                    }
                    b'?' => {
                        self.eat(b'?')?;
                        self.all()?;
                        self.eat(b':')?
                    }
                    _ => break,
                }
                self.one()?
            }
            self.deep -= 1;
            Ok(())
        }
        fn one(&mut self) -> R {
            match self.see() {
                c @ (b'+' | b'-') => {
                    self.eat(c)?;
                    self.one()
                }
                b'(' => {
                    self.eat(b'(')?;
                    self.all()?;
                    self.eat(b')')
                }
                c if c.is_ascii_digit() || c == b'.' => {
                    let mut w = self.word(|c| c.is_ascii_alphanumeric() || c == b'.');
                    if w.ends_with('e') && matches!(self.b.get(self.i), Some(b'-' | b'+')) {
                        w.push(self.b[self.i] as char);
                        self.i += 1;
                        w += &self.word(|c| c.is_ascii_digit())
                    }
                    let v = w.parse::<f64>().ok().or(parse_si(&w)).filter(|v| v.is_finite());
                    let v = v.ok_or(format!("{} {w}", t("no es un número:", "not a number:")))?;
                    self.o += &format!("{v:e}");
                    Ok(())
                }
                c if c.is_ascii_alphabetic() => {
                    let w = self.word(|c| c.is_ascii_alphanumeric() || c == b'_');
                    if w == "pi" || w == "time" || w == "t" {
                        self.o += if w == "pi" { "3.14159265358979" } else { "time" };
                        return Ok(());
                    }
                    let Some(f) = FUNCS.iter().find(|f| f.0 == w) else {
                        return Err(format!("{} {w}", t("no conozco", "unknown name")));
                    };
                    self.o += &w;
                    self.eat(b'(')?;
                    for k in 0..f.1 {
                        if k > 0 {
                            self.eat(b',')?
                        }
                        self.all()?
                    }
                    self.eat(b')')
                }
                0 => Err(t("está incompleta", "it is incomplete").into()),
                c => Err(format!("{} {}", t("no va aquí:", "unexpected:"), c as char)),
            }
        }
    }
    if s.trim().is_empty() {
        return Ok("0".into());
    }
    let mut f = F { b: s.as_bytes(), i: 0, o: String::new(), deep: 0 };
    f.all()?;
    match f.see() {
        0 => Ok(f.o),
        c => Err(format!("{} {}", t("no va aquí:", "unexpected:"), c as char)),
    }
}
pub fn defs() -> Vec<Def> {
    vec![
        src("vdc", "Fuente DC", "DC source")
            .num("v", "Voltaje", "Voltage", "V", "9")
            .label(|p| fmt(p.n("v"), "V"))
            .draw(cell)
            .net(|c| {
                let s = format!("v_{} {} {} dc {}", c.id, c.n[0], c.n[1], e(c.p.n("v")));
                c.l(s)
            }),
        src("battery", "Batería", "Battery")
            .par(
                "cell",
                "Tipo de celda",
                "Cell type",
                PK::Select(
                    std::iter::once(("".to_string(), both(("Otra", "Custom"))))
                        .chain(crate::real::CELLS.iter().map(|c| (c.0.to_string(), c.0.to_string())))
                        .collect(),
                ),
                "",
            )
            .num("v", "Voltaje", "Voltage", "V", "9")
            .num("rs", "Resistencia interna", "Internal resistance", "Ω", "0.5")
            .num("mah", "Capacidad (mAh)", "Capacity (mAh)", "", "550")
            .label(|p| fmt(p.n("v"), "V"))
            .draw(|g, l| {
                cell(g, l);
                g.line(&[0.0, -0.5, 0.0, 0.5])
            })
            .net(|c| {
                let s = [
                    format!("v_{0} e_{0} {1} dc {2}", c.id, c.n[1], e(c.p.n("v"))),
                    format!("r_{0} e_{0} {1} {2}", c.id, c.n[0], e(c.p.q("rs", 1e-4))),
                ];
                c.out.extend(s)
            })
            .with(|d| d.vsrc = None)
            .info(|p, a| {
                let i = -a.i(0);
                let mut r = rows_vip(p, a, true);
                r.push(row(
                    "Duración a esta corriente",
                    "Life at this current",
                    if i > 1e-6 {
                        let h = p.n("mah") / (i * 1000.0);
                        if h > 48.0 {
                            format!("{:.0} {}", h / 24.0, t("días", "days"))
                        } else {
                            format!("{h:.1} h")
                        }
                    } else {
                        "—".into()
                    },
                ));
                r
            })
            .check(|p, a| {
                let (i, v) = (-a.i(0), p.n("v"));
                if v > 0.0 && i * p.n("rs") > 0.25 * v {
                    vec![Fault {
                        text: format!(
                            "{} {}",
                            t(
                                "entrega demasiada corriente y su voltaje se cae:",
                                "is overloaded and its voltage sags:"
                            ),
                            fmt(i, "A")
                        ),
                        hurt: false,
                    }]
                } else {
                    vec![]
                }
            }),
        src("vac", "Fuente AC", "AC source")
            .num("amp", "Amplitud", "Amplitude", "V", "5")
            .num("f", "Frecuencia", "Frequency", "Hz", "50")
            .num("off", "Offset DC", "DC offset", "V", "0")
            .num("ph", "Fase (°)", "Phase (°)", "", "0")
            .label(|p| format!("{} {}", fmt(p.n("amp"), "V"), fmt(p.n("f"), "Hz")))
            .draw(|g, _| {
                round(g);
                g.arc(-0.25, 0.0, 0.25, std::f32::consts::PI, std::f32::consts::TAU);
                g.arc(0.25, 0.0, 0.25, std::f32::consts::PI, 0.0)
            })
            .with(|d| {
                d.freq = Some(hz);
                // enough points per cycle for a right RMS even in a long window
                d.tmax = Some(|p| 1.0 / (40.0 * p.q("f", 1e-3)))
            })
            .net(|c| {
                let p = c.p;
                let s = format!(
                    "v_{} {} {} dc {} sin({} {} {} 0 0 {})",
                    c.id,
                    c.n[0],
                    c.n[1],
                    e(p.n("off")),
                    e(p.n("off")),
                    e(p.n("amp")),
                    e(hz(p)),
                    e(p.n("ph"))
                );
                c.l(s)
            }),
        src("vpulse", "Onda cuadrada", "Square wave")
            .num("lo", "Nivel bajo", "Low level", "V", "0")
            .num("hi", "Nivel alto", "High level", "V", "5")
            .num("f", "Frecuencia", "Frequency", "Hz", "100")
            .num("duty", "Ciclo de trabajo %", "Duty cycle %", "", "50")
            .label(|p| format!("{} {}", fmt(p.n("hi"), "V"), fmt(p.n("f"), "Hz")))
            .draw(|g, _| {
                round(g);
                g.line(&[-0.55, 0.3, -0.3, 0.3, -0.3, -0.3, 0.1, -0.3, 0.1, 0.3, 0.5, 0.3, 0.5, -0.3])
            })
            .with(|d| d.freq = Some(hz))
            .net(|c| {
                let p = c.p;
                let per = 1.0 / hz(p);
                let tr = per / 500.0;
                let d = p.n("duty").clamp(1.0, 99.0) / 100.0;
                let s = format!(
                    "v_{} {} {} pulse({} {} 0 {} {} {} {})",
                    c.id,
                    c.n[0],
                    c.n[1],
                    e(p.n("lo")),
                    e(p.n("hi")),
                    e(tr),
                    e(tr),
                    e((per * d - tr).max(tr)),
                    e(per)
                );
                c.l(s)
            }),
        src("vtri", "Onda triangular", "Triangle wave")
            .num("lo", "Nivel bajo", "Low level", "V", "-5")
            .num("hi", "Nivel alto", "High level", "V", "5")
            .num("f", "Frecuencia", "Frequency", "Hz", "100")
            .num("sym", "Subida %", "Rise share %", "", "50")
            .label(|p| format!("{} {}", fmt(p.n("hi"), "V"), fmt(p.n("f"), "Hz")))
            .draw(|g, _| {
                round(g);
                g.line(&[-0.6, 0.3, -0.3, -0.35, 0.05, 0.3, 0.35, -0.35, 0.6, 0.15])
            })
            .with(|d| d.freq = Some(hz))
            .net(|c| {
                let p = c.p;
                let per = 1.0 / hz(p);
                let pw = per * 1e-6;
                let k = p.n("sym").clamp(1.0, 99.0) / 100.0;
                let s = format!(
                    "v_{} {} {} pulse({} {} 0 {} {} {} {})",
                    c.id,
                    c.n[0],
                    c.n[1],
                    e(p.n("lo")),
                    e(p.n("hi")),
                    e((per - pw) * k),
                    e((per - pw) * (1.0 - k)),
                    e(pw),
                    e(per)
                );
                c.l(s)
            }),
        src("bsrc", "Fuente por fórmula", "Formula source")
            .par("expr", "V(t) =", "V(t) =", PK::Text(80), "5*sin(2*pi*50*time)*exp(-20*time)")
            .label(|p| p.s("expr"))
            .draw(|g, _| {
                round(g);
                g.text("f(t)", 0.0, 0.0, 9.0)
            })
            .net(|c| {
                // a formula ngspice can't read would stop the engine itself, so it never gets there
                let x = formula(&c.p.s("expr")).unwrap_or("0".into());
                let s = format!("b_{} {} {} v = {}", c.id, c.n[0], c.n[1], x);
                c.l(s)
            })
            .check(|p, _| match formula(&p.s("expr")) {
                Ok(_) => vec![],
                Err(e) => vec![Fault {
                    text: format!(
                        "{}: {e}",
                        t("la fórmula no se entiende y vale 0", "the formula can't be read and counts as 0")
                    ),
                    hurt: false,
                }],
            }),
        src("isrc", "Fuente de corriente", "Current source")
            .num("i", "Corriente", "Current", "A", "10m")
            .label(|p| fmt(p.n("i"), "A"))
            .with(|d| {
                d.pre = "I";
                d.rot0 = 3;
                d.vsrc = None
            })
            .draw(|g, _| {
                g.line(&[-2.0, 0.0, -0.9, 0.0]);
                g.line(&[0.9, 0.0, 2.0, 0.0]);
                g.circle(0.0, 0.0, 0.9, Ink::None);
                g.line(&[-0.5, 0.0, 0.3, 0.0]);
                g.arrow(0.6, 0.0, 1.0, 0.0, 0.45)
            })
            .net(|c| {
                let s = format!("i_{} {} {} dc {}", c.id, c.n[0], c.n[1], e(c.p.n("i")));
                c.l(s)
            }),
        Def::multi("ground", "Tierra", "Ground", "GND", &[(0, 0)], [-0.8, -0.3, 0.8, 1.3])
            .with(|d| {
                d.no_sim = true;
                d.no_label = true
            })
            .draw(|g, _| {
                g.line(&[0.0, 0.0, 0.0, 0.6]);
                for (w, y) in [(0.7f32, 0.6f32), (0.45, 0.85), (0.2, 1.1)] {
                    g.line(&[-w, y, w, y])
                }
            }),
        Def::multi("rail", "Riel de voltaje", "Supply rail", "VCC", &[(0, 0)], [-0.7, -1.0, 0.7, 0.3])
            .at(0.0, -0.95)
            .leads(&[&[0.0, 0.0, 0.0, -0.7]])
            .num("v", "Voltaje", "Voltage", "V", "5")
            .label(|p| fmt(p.n("v"), "V"))
            .with(|d| {
                d.gnd_ref = true;
                d.vsrc = Some((0, usize::MAX))
            })
            .draw(|g, _| {
                g.line(&[0.0, 0.0, 0.0, -0.7]);
                g.line(&[-0.6, -0.7, 0.6, -0.7])
            })
            .net(|c| {
                let s = format!("v_{} {} 0 dc {}", c.id, c.n[0], e(c.p.n("v")));
                c.l(s)
            })
            .info(|_, a| {
                vec![
                    row("Voltaje", "Voltage", fmt(a.v(0), "V")),
                    row("Corriente entregada", "Current out", fmt(-a.i(0), "A")),
                    row("Potencia entregada", "Power out", fmt(-a.v(0) * a.i(0), "W")),
                ]
            })
            .scope(|_| vec![tr("Corriente entregada", "Current out", "A", Sig::Ni(0))]),
        Def::multi("label", "Etiqueta de nodo", "Net label", "N", &[(0, 0)], [0.0, -0.55, 2.8, 0.55])
            .par("name", "Nombre", "Name", PK::Text(10), "A")
            .with(|d| {
                d.no_sim = true;
                d.no_label = true
            })
            .draw(|g, l| {
                let s = l.p.s("name");
                if l.p.rot % 2 == 1 {
                    let h = (0.14 * s.chars().count() as f32 + 0.12).max(0.44);
                    g.poly(&[0.0, 0.0, 0.45, -h, 1.4, -h, 1.4, h, 0.45, h], Ink::None);
                    g.text(&s, 0.92, 0.0, 10.0);
                    return;
                }
                let w = (0.22 * s.chars().count() as f32 + 0.9).max(1.5);
                g.poly(&[0.0, 0.0, 0.45, -0.5, w + 0.45, -0.5, w + 0.45, 0.5, 0.45, 0.5], Ink::None);
                g.text(&s, 0.45 + w / 2.0, 0.0, 11.0)
            }),
        Def::multi("testpoint", "Punto de prueba", "Test point", "TP", &[(0, 0)], [-0.5, -1.2, 0.5, 0.3])
            .at(0.0, -1.3)
            .leads(&[&[0.0, 0.0, 0.0, -0.5]])
            .par("name", "Nombre", "Name", PK::Text(10), "")
            .label(|p| p.s("name"))
            .draw(|g, _| {
                g.line(&[0.0, 0.0, 0.0, -0.5]);
                g.circle(0.0, -0.8, 0.3, Ink::Accent)
            })
            .net(|c| {
                let s = format!("r_{} {} 0 1e11", c.id, c.n[0]);
                c.l(s)
            })
            .info(|_, a| vec![row("Voltaje", "Voltage", fmt(a.v(0), "V"))])
            .scope(|p| {
                vec![(
                    if p.s("name").is_empty() { t("Voltaje", "Voltage").into() } else { p.s("name") },
                    "V",
                    Sig::V(0),
                )]
            })
            .with(|d| d.live_label = Some(|_, a| fmt(a.v(0), "V"))),
        ctl("vcvs", "V controlada por V", "Voltage-controlled V", "E")
            .num("gain", "Ganancia (V/V)", "Gain (V/V)", "", "10")
            .label(|p| format!("×{}", p.s("gain")))
            .draw(|g, _| {
                ctl_draw(g);
                g.text("+", 1.0, -0.28, 9.0);
                g.text("−", 1.0, 0.3, 9.0)
            })
            .with(|d| d.vsrc = Some((2, 3)))
            .net(|c| {
                let s =
                    format!("e_{} {} {} {} {} {}", c.id, c.n[2], c.n[3], c.n[0], c.n[1], e(c.p.n("gain")));
                c.l(s)
            })
            .info(|_, a| {
                vec![
                    row("Control", "Control voltage", fmt(a.v(0) - a.v(1), "V")),
                    row("Salida", "Output voltage", fmt(a.v(2) - a.v(3), "V")),
                    row("Corriente de salida", "Output current", fmt(-a.i(2), "A")),
                ]
            })
            .scope(|_| {
                vec![tr("Control", "Control", "V", Sig::Vd(0, 1)), tr("Salida", "Output", "V", Sig::Vd(2, 3))]
            }),
        ctl("vccs", "I controlada por V", "Voltage-controlled I", "G")
            .num("gm", "Ganancia (A/V)", "Gain (A/V)", "", "1m")
            .label(|p| format!("{} A/V", p.s("gm")))
            .draw(|g, _| {
                ctl_draw(g);
                g.line(&[1.0, -0.4, 1.0, 0.1]);
                g.arrow(1.0, 0.42, 0.0, 1.0, 0.36)
            })
            .net(|c| {
                let s = format!("g_{} {} {} {} {} {}", c.id, c.n[2], c.n[3], c.n[0], c.n[1], e(c.p.n("gm")));
                c.l(s)
            })
            .info(|_, a| {
                vec![
                    row("Control", "Control voltage", fmt(a.v(0) - a.v(1), "V")),
                    row("Corriente de salida", "Output current", fmt(a.i(2), "A")),
                ]
            })
            .scope(|_| {
                vec![
                    tr("Control", "Control", "V", Sig::Vd(0, 1)),
                    tr("Corriente de salida", "Output current", "A", Sig::I(2)),
                ]
            }),
    ]
}
