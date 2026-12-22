//! Diodes and transistors. Each takes either an ideal model or a real part from the manufacturer database (`part`).
use super::*;
use crate::real;
pub const LEDS: [(&str, (u8, u8, u8), f64); 5] = [
    ("red", (255, 59, 48), 3.73),
    ("green", (47, 212, 90), 4.4),
    ("blue", (59, 140, 255), 6.2),
    ("yellow", (255, 194, 26), 4.05),
    ("white", (242, 246, 255), 6.2),
];
pub fn led(c: &str) -> (&'static str, (u8, u8, u8), f64) {
    *LEDS.iter().find(|l| l.0 == c).unwrap_or(&LEDS[0])
}
pub fn led_model(c: &str) -> String {
    let l = led(c);
    format!(".model led_{} d(is=93.2p rs=0.5 n={} bv=5 ibv=10u cjo=3p tt=5n)", l.0, l.2)
}
/// SPICE model name for this part: the real one when chosen, otherwise the ideal text.
fn model(c: &mut Net, ideal: &str) -> String {
    let db = real::db();
    if let Some(i) = real::find(&c.p.s("part")) {
        let n = format!("rm_{i}");
        c.model(db.list[i].spice(&n));
        n
    } else {
        let n = format!("im_{}", c.id);
        c.model(format!(".model {n} {ideal}"));
        n
    }
}
fn rating(p: &Part, k: &str) -> Option<f64> {
    real::find(&p.s("part")).and_then(|i| real::db().list[i].r(k))
}
fn name(p: &Part, alt: String) -> String {
    let s = p.s("part");
    if s.is_empty() {
        alt
    } else {
        s
    }
}
fn dio(id: &str, es: &str, en: &str, kinds: &'static [&'static str]) -> Def {
    Def::two(id, es, en, "D")
        .bb([-2.0, -0.8, 2.0, 0.8])
        .par("part", "Pieza real", "Real part", PK::Real(kinds), "")
        .info(|p, a| {
            let mut r = rows_vip(p, a, false);
            r.insert(
                0,
                row(
                    "Estado",
                    "State",
                    if a.i(0) > 1e-5 {
                        t("conduce", "conducting")
                    } else if a.i(0) < -1e-5 {
                        t("conduce en inversa", "reverse conducting")
                    } else {
                        t("bloquea", "blocking")
                    },
                ),
            );
            r
        })
        .check(|p, a| {
            let mut f = vec![];
            let i = if p.ty == "zener" { a.mean_i(0).abs() } else { a.mean_i(0) };
            if let Some(m) = rating(p, "I") {
                if i > m * 1.05 {
                    f.push(Fault {
                        text: format!(
                            "{} {} ({} {})",
                            t("conduce en promedio", "carries on average"),
                            fmt(i, "A"),
                            t("y su máximo es", "but its limit is"),
                            fmt(m, "A")
                        ),
                        hurt: true,
                    })
                }
            }
            if p.ty != "zener" {
                if let Some(m) = rating(p, "V") {
                    let v = -a.peak_v(0, 1).1;
                    if v > m * 1.02 {
                        f.push(Fault {
                            text: format!(
                                "{} {} ({} {})",
                                t("recibe en inversa", "sees a reverse voltage of"),
                                fmt(v, "V"),
                                t("y su máximo es", "but its limit is"),
                                fmt(m, "V")
                            ),
                            hurt: true,
                        })
                    }
                }
            }
            f
        })
}
fn tri(g: &mut dyn Pen, fill: Ink) {
    g.line(&[-2.0, 0.0, -0.5, 0.0]);
    g.line(&[0.5, 0.0, 2.0, 0.0]);
    g.poly(&[-0.5, -0.6, -0.5, 0.6, 0.5, 0.0], fill)
}
fn d_net(c: &mut Net, ideal: &str) {
    let m = model(c, ideal);
    let s = format!("d_{} {} {} {m}", c.id, c.n[0], c.n[1]);
    c.l(s)
}
fn three(id: &str, es: &str, en: &str, pre: &'static str, kinds: &'static [&'static str]) -> Def {
    let mut d = Def::multi(id, es, en, pre, &[(-2, 0), (1, -2), (1, 2)], [-2.0, -2.0, 1.4, 2.0])
        .at(1.7, 0.0)
        .par("part", "Pieza real", "Real part", PK::Real(kinds), "");
    d.pn = match pre {
        "Q" => {
            if id == "npn" {
                vec!["B", "C", "E"]
            } else {
                vec!["B", "E", "C"]
            }
        }
        "J" => vec!["G", "D", "S"],
        _ => {
            if id == "nmos" {
                vec!["G", "D", "S"]
            } else {
                vec!["G", "S", "D"]
            }
        }
    }
    .into_iter()
    .map(String::from)
    .collect();
    d
}
fn power_check(p: &Part, a: &At, c: usize, em: usize, vk: &str, ik: &str) -> Vec<Fault> {
    let mut f = vec![];
    let v = a.peak_v(c, em);
    let v = v.0.abs().max(v.1.abs());
    if let Some(m) = rating(p, vk) {
        if v > m * 1.02 {
            f.push(Fault {
                text: format!(
                    "{} {} ({} {})",
                    t("soporta", "holds off"),
                    fmt(v, "V"),
                    t("y su máximo es", "but its limit is"),
                    fmt(m, "V")
                ),
                hurt: true,
            })
        }
    }
    if let Some(m) = rating(p, ik) {
        let i = a.peak_i(c);
        if i > m * 1.05 {
            f.push(Fault {
                text: format!(
                    "{} {} ({} {})",
                    t("conduce", "carries"),
                    fmt(i, "A"),
                    t("y su máximo es", "but its limit is"),
                    fmt(m, "A")
                ),
                hurt: true,
            })
        }
    }
    f
}
fn bjt(npn: bool) -> Def {
    let d = if npn {
        three("npn", "Transistor NPN", "NPN transistor", "Q", &["npn"])
    } else {
        three("pnp", "Transistor PNP", "PNP transistor", "Q", &["pnp"])
    };
    let d = d
        .num("beta", "Ganancia β", "Gain β", "", "200")
        .label(|p| name(p, format!("β {}", p.s("beta"))))
        .leads(&[
            &[-2.0, 0.0, -0.4, 0.0],
            &[1.0, -2.0, 1.0, -1.1, -0.4, -0.3],
            &[1.0, 2.0, 1.0, 1.1, -0.4, 0.3],
        ])
        .draw(|g, l| {
            g.line(&[-2.0, 0.0, -0.4, 0.0]);
            g.set(Ink::Line, 1.8);
            g.line(&[-0.4, -0.8, -0.4, 0.8]);
            g.norm();
            g.line(&[-0.4, -0.3, 1.0, -1.1, 1.0, -2.0]);
            g.line(&[-0.4, 0.3, 1.0, 1.1, 1.0, 2.0]);
            g.circle(0.2, 0.0, 1.3, Ink::None);
            if l.p.ty == "npn" {
                g.arrow(0.86, 1.02, 1.4, 0.8, 0.42)
            } else {
                g.arrow(-0.26, -0.38, -1.4, 0.8, 0.42)
            }
        });
    fn ce(p: &Part) -> (usize, usize, f64) {
        if p.ty == "npn" {
            (1, 2, 1.0)
        } else {
            (2, 1, -1.0)
        }
    }
    d.net(|c| {
        let (k, m, _) = ce(c.p);
        let b = c.p.q("beta", 1.0);
        let md = model(c, &format!("{}(is=1e-14 bf={b} vaf=100 rb=10 cje=20p cjc=8p tf=0.4n)", c.p.ty));
        let s = format!("q_{} {} {} {} {md}", c.id, c.n[k], c.n[0], c.n[m]);
        c.l(s)
    })
    .info(|p, a| {
        let (k, m, s) = ce(p);
        let (vbe, vce) = (a.v(0) - a.v(m), a.v(k) - a.v(m));
        let st = if s * vbe < 0.45 {
            t("corte", "cut-off")
        } else if s * vce < 0.3 {
            t("saturación", "saturation")
        } else {
            t("activa", "active")
        };
        vec![
            row("Estado", "State", st),
            row("V base-emisor", "V base–emitter", fmt(vbe, "V")),
            row("V colector-emisor", "V collector–emitter", fmt(vce, "V")),
            row("I base", "I base", fmt(a.i(0), "A")),
            row("I colector", "I collector", fmt(a.i(k), "A")),
            row("I emisor", "I emitter", fmt(a.i(m), "A")),
            row("Potencia", "Power", fmt(vce * a.i(k) + vbe * a.i(0), "W")),
        ]
    })
    .scope(|p| {
        let (k, m, _) = ce(p);
        vec![
            tr("V colector-emisor", "V collector–emitter", "V", Sig::Vd(k, m)),
            tr("I colector", "I collector", "A", Sig::I(k)),
        ]
    })
    .check(|p, a| {
        let (k, m, _) = ce(p);
        power_check(p, a, k, m, "Vce", "Ic")
    })
}
fn mos(n: bool) -> Def {
    let d = if n {
        three("nmos", "MOSFET canal N", "N-MOSFET", "M", &["nmos"])
    } else {
        three("pmos", "MOSFET canal P", "P-MOSFET", "M", &["pmos"])
    };
    fn ds(p: &Part) -> (usize, usize, f64) {
        if p.ty == "nmos" {
            (1, 2, 1.0)
        } else {
            (2, 1, -1.0)
        }
    }
    fn vth(p: &Part) -> f64 {
        real::find(&p.s("part"))
            .and_then(|i| real::db().list[i].param("vto"))
            .unwrap_or_else(|| p.n("vt"))
            .abs()
    }
    d.num("vt", "Voltaje umbral", "Threshold", "V", "2")
        .num("kp", "K (A/V²)", "K (A/V²)", "", "0.5")
        .label(|p| name(p, format!("Vth {} V", p.s("vt"))))
        .leads(&[
            &[-2.0, 0.0, -0.55, 0.0],
            &[1.0, -2.0, 1.0, -0.6, -0.25, -0.6],
            &[1.0, 2.0, 1.0, 0.6, -0.25, 0.6],
        ])
        .draw(|g, l| {
            if l.p.ty == "nmos" {
                g.line(&[-2.0, 0.0, -0.55, 0.0])
            } else {
                g.line(&[-2.0, 0.0, -0.95, 0.0]);
                g.circle(-0.75, 0.0, 0.2, Ink::None)
            }
            g.line(&[-0.55, -0.7, -0.55, 0.7]);
            g.set(Ink::Line, 1.8);
            g.line(&[-0.25, -0.9, -0.25, 0.9]);
            g.norm();
            g.line(&[-0.25, -0.6, 1.0, -0.6, 1.0, -2.0]);
            g.line(&[-0.25, 0.6, 1.0, 0.6, 1.0, 2.0]);
            if l.p.ty == "nmos" {
                g.arrow(0.7, 0.6, 1.0, 0.0, 0.42)
            } else {
                g.arrow(0.05, -0.6, -1.0, 0.0, 0.42)
            }
        })
        .net(|c| {
            let (k, m, s) = ds(c.p);
            if real::find(&c.p.s("part")).is_some() {
                let md = model(c, "");
                let l = format!("m_{} {} {} {} {md}", c.id, c.n[k], c.n[0], c.n[m]);
                c.l(l)
            } else {
                let md = model(
                    c,
                    &format!(
                        "{}(level=1 vto={} kp={} lambda=0.01)",
                        c.p.ty,
                        e(s * c.p.n("vt").abs()),
                        e(c.p.q("kp", 1e-9))
                    ),
                );
                let l = format!("m_{} {} {} {} {} {md} w=100u l=100u", c.id, c.n[k], c.n[0], c.n[m], c.n[m]);
                c.l(l)
            }
        })
        .info(|p, a| {
            let (k, m, s) = ds(p);
            let (vgs, vds) = (a.v(0) - a.v(m), a.v(k) - a.v(m));
            let vt = vth(p);
            let st = if s * vgs < vt {
                t("apagado", "off")
            } else if s * vds < s * vgs - vt {
                t("encendido (lineal)", "on (linear)")
            } else {
                t("encendido (saturación)", "on (saturation)")
            };
            vec![
                row("Estado", "State", st),
                row("V compuerta-fuente", "V gate–source", fmt(vgs, "V")),
                row("V drenador-fuente", "V drain–source", fmt(vds, "V")),
                row("I drenador", "I drain", fmt(a.i(k), "A")),
                row("Potencia", "Power", fmt(vds * a.i(k), "W")),
            ]
        })
        .scope(|p| {
            let (k, m, _) = ds(p);
            vec![
                tr("V drenador-fuente", "V drain–source", "V", Sig::Vd(k, m)),
                tr("I drenador", "I drain", "A", Sig::I(k)),
                tr("V compuerta-fuente", "V gate–source", "V", Sig::Vd(0, m)),
            ]
        })
        .check(|p, a| {
            let (k, m, _) = ds(p);
            power_check(p, a, k, m, "Vds", "Id")
        })
}
fn jfet(n: bool) -> Def {
    let d = if n {
        three("njf", "JFET canal N", "N-JFET", "J", &["njf"])
    } else {
        three("pjf", "JFET canal P", "P-JFET", "J", &["pjf"])
    };
    d.num("vp", "Voltaje de estrangulamiento", "Pinch-off voltage", "V", "-2")
        .num("idss", "Idss", "Idss", "A", "5m")
        .check(|p, a| {
            // pins: gate, drain, source
            let v = a.peak_v(1, 2);
            let (v, m) = (v.0.max(-v.1), rating(p, "Vds").unwrap_or(f64::INFINITY));
            if v <= m * 1.02 {
                return vec![];
            }
            let text = format!("Vds {} ({} {})", fmt(v, "V"), t("su máximo es", "its limit is"), fmt(m, "V"));
            vec![Fault { text, hurt: true }]
        })
        .label(|p| name(p, format!("Vp {} V", p.s("vp"))))
        .leads(&[
            &[-2.0, 0.0, -0.25, 0.0],
            &[1.0, -2.0, 1.0, -0.6, -0.25, -0.6],
            &[1.0, 2.0, 1.0, 0.6, -0.25, 0.6],
        ])
        .draw(|g, l| {
            g.line(&[-2.0, 0.0, -0.6, 0.0]);
            if l.p.ty == "njf" {
                g.arrow(-0.3, 0.0, 1.0, 0.0, 0.42)
            } else {
                g.arrow(-0.75, 0.0, -1.0, 0.0, 0.42);
                g.line(&[-0.6, 0.0, -0.25, 0.0])
            }
            g.set(Ink::Line, 1.8);
            g.line(&[-0.25, -0.9, -0.25, 0.9]);
            g.norm();
            g.line(&[-0.25, -0.6, 1.0, -0.6, 1.0, -2.0]);
            g.line(&[-0.25, 0.6, 1.0, 0.6, 1.0, 2.0])
        })
        .net(|c| {
            let vp = c.p.q("vp", 0.05);
            let md = model(
                c,
                &format!(
                    "{}(vto={} beta={} lambda=0.01)",
                    c.p.ty,
                    e(-vp),
                    e(c.p.q("idss", 1e-9) / (vp * vp))
                ),
            );
            let s = format!("j_{} {} {} {} {md}", c.id, c.n[1], c.n[0], c.n[2]);
            c.l(s)
        })
        .info(|_, a| {
            vec![
                row("V compuerta-fuente", "V gate–source", fmt(a.v(0) - a.v(2), "V")),
                row("V drenador-fuente", "V drain–source", fmt(a.v(1) - a.v(2), "V")),
                row("I drenador", "I drain", fmt(a.i(1), "A")),
            ]
        })
        .scope(|_| {
            vec![
                tr("V drenador-fuente", "V drain–source", "V", Sig::Vd(1, 2)),
                tr("I drenador", "I drain", "A", Sig::I(1)),
            ]
        })
}
/// SCR and TRIAC: a switch that latches while its current stays above the holding current.
fn thyristor(id: &str, es: &str, en: &str) -> Def {
    let mut d = Def::multi(id, es, en, "Q", &[(-2, 0), (2, 0), (1, 2)], [-2.0, -1.1, 2.0, 2.0])
        .num("ig", "Corriente de disparo", "Gate trigger current", "A", "5m")
        .num("ih", "Corriente de sostenimiento", "Holding current", "A", "10m")
        .leads(&[&[-2.0, 0.0, 0.0, 0.0], &[2.0, 0.0, 0.0, 0.0], &[1.0, 2.0, 1.0, 1.0, 0.5, 0.4]]);
    d.pn = if id == "scr" {
        vec!["A".into(), "K".into(), "G".into()]
    } else {
        vec!["MT2".into(), "MT1".into(), "G".into()]
    };
    d.draw(|g, l| {
        g.line(&[-2.0, 0.0, -0.5, 0.0]);
        g.line(&[0.5, 0.0, 2.0, 0.0]);
        if l.p.ty == "scr" {
            g.poly(&[-0.5, -0.6, -0.5, 0.6, 0.5, 0.0], Ink::None)
        } else {
            g.poly(&[-0.5, 0.0, -0.5, 0.9, 0.5, 0.45], Ink::None);
            g.poly(&[0.5, 0.0, 0.5, -0.9, -0.5, -0.45], Ink::None);
            g.line(&[-0.5, -0.9, -0.5, 0.9])
        }
        g.line(&[0.5, -0.9, 0.5, 0.9]);
        g.line(&[0.5, 0.4, 1.0, 1.0, 1.0, 2.0])
    })
    .net(|c| {
        let id = &c.id;
        let n = &c.n;
        let (ig, ih) = (c.p.q("ig", 1e-6), c.p.q("ih", 1e-6));
        c.models.insert(".model thysw sw(vt=0.5 vh=0.1 ron=0.03 roff=1e8)".into());
        let ab = |x: String| if c.p.ty == "scr" { x } else { format!("abs({x})") };
        let mut v = vec![
            format!("d_{id}g gx_{id} {} thyg", n[1]),
            format!("v_{id}g {} gy_{id} 0", n[2]),
            format!("r_{id}g gy_{id} gx_{id} 30"),
            format!("r_{id}gg gy_{id} {} 1k", n[1]),
            format!("v_{id}s a_{id} {} 0", n[1]),
            format!(
                "b_{id}q qi_{id} 0 v = 0.5+0.5*tanh(({}/{} + {}/{} - 1)*6)",
                ab(format!("i(v_{id}g)")),
                e(ig),
                ab(format!("i(v_{id}s)")),
                e(ih)
            ),
            format!("r_{id}q qi_{id} q_{id} 1k"),
            format!("c_{id}q q_{id} 0 2n"),
        ];
        c.models.insert(".model thyg d(is=1e-14 n=1)".into());
        c.models.insert(".model thyd d(is=1e-13 n=1.2 rs=0.01)".into());
        if c.p.ty == "scr" {
            v.push(format!("d_{id} {} m_{id} thyd", n[0]))
        } else {
            v.push(format!("d_{id}g2 {} gx_{id} thyg", n[1]));
            v.push(format!("d_{id} {} m_{id} thyd", n[0]));
            v.push(format!("d_{id}r m_{id} {} thyd", n[0]))
        }
        v.push(format!("s_{id} m_{id} a_{id} q_{id} 0 thysw"));
        c.out.extend(v)
    })
    .info(|p, a| {
        vec![
            row(
                "Estado",
                "State",
                if a.x(&format!("v(q_{})", p.id.to_lowercase())) > 0.5 {
                    t("enganchado", "latched on")
                } else {
                    t("apagado", "off")
                },
            ),
            row("Voltaje", "Voltage", fmt(a.v(0) - a.v(1), "V")),
            row("Corriente", "Current", fmt(a.i(0), "A")),
            row("I compuerta", "Gate current", fmt(a.i(2), "A")),
        ]
    })
    .scope(|_| vec![tr("Voltaje", "Voltage", "V", Sig::Vd(0, 1)), tr("Corriente", "Current", "A", Sig::I(0))])
}
pub fn defs() -> Vec<Def> {
    vec![
        dio("diode", "Diodo", "Diode", &["d", "schottky"])
            .label(|p| name(p, "1N4148".into()))
            .draw(|g, _| {
                tri(g, Ink::None);
                g.line(&[0.5, -0.6, 0.5, 0.6])
            })
            .net(|c| d_net(c, "d(is=2.52n rs=0.568 n=1.752 cjo=4p m=0.4 tt=20n bv=100 ibv=100u)")),
        dio("schottky", "Diodo Schottky", "Schottky diode", &["schottky"])
            .label(|p| name(p, "1N5819".into()))
            .draw(|g, _| {
                tri(g, Ink::None);
                g.line(&[0.25, -0.4, 0.25, -0.6, 0.5, -0.6, 0.5, 0.6, 0.75, 0.6, 0.75, 0.4])
            })
            .net(|c| d_net(c, "d(is=31.7u rs=0.051 n=1.373 cjo=110p m=0.35 eg=0.69 xti=2 bv=40 ibv=1m)")),
        dio("zener", "Diodo Zener", "Zener diode", &["zener"])
            .num("vz", "Voltaje Zener", "Zener voltage", "V", "5.1")
            .label(|p| name(p, fmt(p.n("vz"), "V")))
            .draw(|g, _| {
                tri(g, Ink::None);
                g.line(&[0.25, -0.8, 0.5, -0.6, 0.5, 0.6, 0.75, 0.8])
            })
            .net(|c| {
                let v = c.p.q("vz", 0.5);
                d_net(c, &format!("d(is=1e-14 rs=2 n=1 bv={v} ibv=1m cjo=20p)"))
            }),
        dio("led", "LED", "LED", &["led"])
            .bb([-2.0, -1.2, 2.0, 0.8])
            .par(
                "color",
                "Color",
                "Color",
                PK::Select(
                    LEDS.iter()
                        .zip([
                            "Rojo / Red",
                            "Verde / Green",
                            "Azul / Blue",
                            "Amarillo / Yellow",
                            "Blanco / White",
                        ])
                        .map(|(l, n)| (l.0.to_string(), n.to_string()))
                        .collect(),
                ),
                "red",
            )
            .label(|p| {
                name(
                    p,
                    match led(&p.s("color")).0 {
                        "green" => t("verde", "green"),
                        "blue" => t("azul", "blue"),
                        "yellow" => t("amarillo", "yellow"),
                        "white" => t("blanco", "white"),
                        _ => t("rojo", "red"),
                    }
                    .into(),
                )
            })
            .draw(|g, l| {
                let c = led(&l.p.s("color")).1;
                let b = l.at.map_or(0.0, |a| (a.ia(0, 0.02) / 0.02).clamp(0.0, 1.0) as f32);
                if b > 0.002 {
                    g.glow(0.0, 0.0, 2.2, c, b.powf(0.6))
                }
                let k = if l.at.is_some() { 0.25 + 0.75 * b.sqrt() } else { 0.55 };
                tri(g, Ink::Rgba(c.0, c.1, c.2, (k * 255.0) as u8));
                g.line(&[0.5, -0.6, 0.5, 0.6]);
                g.line(&[-0.1, -0.75, 0.25, -1.1]);
                g.arrow(0.32, -1.17, 1.0, -1.0, 0.26);
                g.line(&[0.4, -0.75, 0.75, -1.1]);
                g.arrow(0.82, -1.17, 1.0, -1.0, 0.26)
            })
            .net(|c| {
                if real::find(&c.p.s("part")).is_some() {
                    d_net(c, "")
                } else {
                    let k = led(&c.p.s("color")).0;
                    c.model(led_model(k));
                    let s = format!("d_{} {} {} led_{k}", c.id, c.n[0], c.n[1]);
                    c.l(s)
                }
            })
            .check(|p, a| {
                let i = a.mean_i(0);
                let m = rating(p, "I").unwrap_or(0.03);
                if i > m * 1.05 {
                    vec![Fault {
                        text: format!(
                            "{} {} ({} {}). {}",
                            t("lleva", "carries"),
                            fmt(i, "A"),
                            t("máximo", "limit"),
                            fmt(m, "A"),
                            t("Sube la resistencia en serie.", "Use a larger series resistor.")
                        ),
                        hurt: true,
                    }]
                } else {
                    vec![]
                }
            }),
        Def::multi(
            "bridge",
            "Puente rectificador",
            "Bridge rectifier",
            "BR",
            &[(-2, 0), (2, 0), (0, -2), (0, 2)],
            [-2.0, -2.0, 2.0, 2.0],
        )
        .at(1.2, -1.2)
        .leads(&[
            &[-2.0, 0.0, -1.0, 0.0],
            &[2.0, 0.0, 1.0, 0.0],
            &[0.0, -2.0, 0.0, -1.0],
            &[0.0, 2.0, 0.0, 1.0],
        ])
        .draw(|g, _| {
            for l in [
                [-2.0f32, 0.0, -1.0, 0.0],
                [2.0, 0.0, 1.0, 0.0],
                [0.0, -2.0, 0.0, -1.0],
                [0.0, 2.0, 0.0, 1.0],
            ] {
                g.line(&l)
            }
            g.poly(&[-1.0, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0, 1.0], Ink::None);
            g.poly(&[-0.3, 0.25, 0.3, 0.25, 0.0, -0.25], Ink::None);
            g.line(&[-0.3, -0.25, 0.3, -0.25]);
            g.text("~", -1.35, -0.4, 11.0);
            g.text("~", 1.35, -0.4, 11.0);
            g.text("+", 0.4, -1.4, 11.0);
            g.text("−", 0.4, 1.4, 11.0)
        })
        .net(|c| {
            c.model(".model dbr d(is=7n rs=0.034 n=1.8 cjo=10p bv=1000 ibv=5u)");
            let (id, n) = (&c.id, &c.n);
            let s = [
                format!("d_{id}a {} {} dbr", n[0], n[2]),
                format!("d_{id}b {} {} dbr", n[1], n[2]),
                format!("d_{id}c {} {} dbr", n[3], n[0]),
                format!("d_{id}d {} {} dbr", n[3], n[1]),
            ];
            c.out.extend(s)
        })
        .info(|_, a| {
            vec![
                row("Entrada AC", "AC input", fmt(a.v(0) - a.v(1), "V")),
                row("Salida DC", "DC output", fmt(a.v(2) - a.v(3), "V")),
                row("Corriente de salida", "Output current", fmt(-a.i(2), "A")),
            ]
        })
        .scope(|_| {
            vec![
                tr("Entrada AC", "AC input", "V", Sig::Vd(0, 1)),
                tr("Salida DC", "DC output", "V", Sig::Vd(2, 3)),
            ]
        }),
        bjt(true),
        bjt(false),
        mos(true),
        mos(false),
        jfet(true),
        jfet(false),
        thyristor("scr", "SCR", "SCR"),
        thyristor("triac", "TRIAC", "TRIAC"),
    ]
}
