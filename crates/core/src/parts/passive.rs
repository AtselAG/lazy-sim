//! Resistors, capacitors, inductors, switches and relays.
use super::*;
pub fn zig(g: &mut dyn Pen) {
    let mut v = vec![-2.0, 0.0, -1.2, 0.0];
    for i in 0..6 {
        v.push(-1.2 + (i as f32 + 0.5) * 0.4);
        v.push(if i % 2 == 1 { 0.4 } else { -0.4 })
    }
    v.extend([1.2, 0.0, 2.0, 0.0]);
    g.line(&v)
}
fn ntc_r(p: &Part, temp: f64) -> f64 {
    p.q("r", 1e-3) * (p.q("b", 1.0) * (1.0 / (temp.clamp(-200.0, 800.0) + 273.15) - 1.0 / 298.15)).exp()
}
fn ldr_r(p: &Part, lux: f64) -> f64 {
    let (d, l) = (p.q("dark", 1e-3), p.q("lit", 1e-3));
    d * (l / d).powf(lux.clamp(0.0, 100.0) / 100.0)
}
fn cap_info(p: &Part, a: &At) -> Rows {
    let (all, c) = (a.v(0) - a.v(1), p.q("c", 1e-15));
    // what the plates hold, without the drop in the series resistance
    let v = all - a.i(0) * p.q("esr", 0.0);
    vec![
        row("Voltaje", "Voltage", fmt(all, "V")),
        row("Corriente", "Current", fmt(a.i(0), "A")),
        row("Carga", "Charge", fmt(c * v, "C")),
        row("Energía", "Stored energy", fmt(0.5 * c * v * v, "J")),
    ]
}
fn cap_net(c: &mut Net) {
    let esr = c.p.q("esr", 0.0);
    if esr > 1e-6 {
        let s = [
            format!("c_{0} {1} s_{0} {2}", c.id, c.n[0], e(c.p.q("c", 1e-15))),
            format!("r_{0} s_{0} {1} {2}", c.id, c.n[1], e(esr)),
        ];
        c.out.extend(s)
    } else {
        let s = format!("c_{} {} {} {}", c.id, c.n[0], c.n[1], e(c.p.q("c", 1e-15)));
        c.l(s)
    }
}
fn cap_check(p: &Part, a: &At) -> Vec<Fault> {
    let v = a.peak_v(0, 1);
    let m = p.n("vmax");
    if m > 0.0 && v.0.max(-v.1) > m * 1.02 {
        vec![Fault {
            text: format!(
                "{} {} ({} {})",
                t("ve", "sees"),
                fmt(v.0.max(-v.1), "V"),
                t("y su máximo es", "but its limit is"),
                fmt(m, "V")
            ),
            hurt: true,
        }]
    } else {
        vec![]
    }
}
pub const OPEN: L2 = ("Abierto", "Open");
pub const CLOSED: L2 = ("Cerrado", "Closed");
pub const YES: L2 = ("Sí", "Yes");
pub const NO: L2 = ("No", "No");
fn sw_info(p: &Part, a: &At) -> Rows {
    vec![
        row(
            "Estado",
            "State",
            if a.conducts(0, 1).unwrap_or(p.b("closed")) {
                t("cerrado", "closed")
            } else {
                t("abierto", "open")
            },
        ),
        row("Voltaje", "Voltage across", fmt(a.v(0) - a.v(1), "V")),
        row("Corriente", "Current", fmt(a.i(0), "A")),
    ]
}
fn relay_on(p: &Part, a: &At) -> bool {
    let on = p.q("von", 0.01) / p.q("r", 1e-3);
    a.latched(&format!("v(k_{})", p.id.to_lowercase()), on, 0.4 * on)
}
pub fn t_closed(p: &Part, now: f64) -> bool {
    (now >= p.n("t").max(0.0)) == (p.s("act") != "opens")
}
pub const KEYS: &str = "123A456B789C*0#D";
pub fn defs() -> Vec<Def> {
    vec![
        Def::two("resistor", "Resistencia", "Resistor", "R")
            .bb([-2.0, -0.7, 2.0, 0.7])
            .num("r", "Resistencia", "Resistance", "Ω", "1k")
            .num("pw", "Potencia máxima", "Power rating", "W", "0.25")
            .num("tol", "Tolerancia %", "Tolerance %", "", "5")
            .label(|p| fmt(p.n("r"), "Ω"))
            .draw(|g, _| zig(g))
            .net(|c| {
                let s = format!("r_{} {} {} {}", c.id, c.n[0], c.n[1], e(c.p.q("r", 1e-6)));
                c.l(s)
            })
            .check(|p, a| {
                let w = a.mean_p();
                let m = p.n("pw");
                if m > 0.0 && w > m * 1.05 {
                    vec![Fault {
                        text: format!(
                            "{} {} ({} {})",
                            t("disipa", "dissipates"),
                            fmt(w, "W"),
                            t("y aguanta", "but is rated for"),
                            fmt(m, "W")
                        ),
                        hurt: true,
                    }]
                } else {
                    vec![]
                }
            })
            .tags("resistor resistencia ohm"),
        Def::two("capacitor", "Capacitor", "Capacitor", "C")
            .num("c", "Capacitancia", "Capacitance", "F", "1u")
            .num("esr", "ESR", "ESR", "Ω", "0")
            .num("vmax", "Voltaje máximo", "Voltage rating", "V", "50")
            .num("tol", "Tolerancia %", "Tolerance %", "", "10")
            .label(|p| fmt(p.n("c"), "F"))
            .draw(|g, _| {
                for s in [-1.0f32, 1.0] {
                    g.line(&[2.0 * s, 0.0, 0.2 * s, 0.0]);
                    g.line(&[0.2 * s, -0.75, 0.2 * s, 0.75])
                }
            })
            .net(cap_net)
            .info(cap_info)
            .check(cap_check),
        Def::two("cpol", "Capacitor electrolítico", "Electrolytic cap", "C")
            .num("c", "Capacitancia", "Capacitance", "F", "100u")
            .num("esr", "ESR", "ESR", "Ω", "0")
            .num("vmax", "Voltaje máximo", "Voltage rating", "V", "50")
            .num("tol", "Tolerancia %", "Tolerance %", "", "20")
            .label(|p| fmt(p.n("c"), "F"))
            .draw(|g, _| {
                g.line(&[-2.0, 0.0, -0.2, 0.0]);
                g.line(&[0.3, 0.0, 2.0, 0.0]);
                g.line(&[-0.2, -0.75, -0.2, 0.75]);
                let a = std::f32::consts::PI;
                g.arc(1.25, 0.0, 1.0, a - 0.85, a + 0.85);
                g.text("+", -0.75, -0.55, 12.0)
            })
            .net(cap_net)
            .info(cap_info)
            .check(|p, a| {
                let mut f = cap_check(p, a);
                if a.peak_v(0, 1).1 < -0.5 {
                    f.push(Fault {
                        text: t(
                            "está al revés: recibe voltaje negativo",
                            "is backwards: it sees reverse voltage",
                        )
                        .into(),
                        hurt: true,
                    })
                }
                f
            }),
        Def::two("inductor", "Inductor", "Inductor", "L")
            .bb([-2.0, -0.7, 2.0, 0.5])
            .num("l", "Inductancia", "Inductance", "H", "10m")
            .num("dcr", "Resistencia del cable", "Winding resistance", "Ω", "0")
            .num("tol", "Tolerancia %", "Tolerance %", "", "10")
            .label(|p| fmt(p.n("l"), "H"))
            .draw(|g, _| {
                g.line(&[-2.0, 0.0, -1.2, 0.0]);
                g.line(&[1.2, 0.0, 2.0, 0.0]);
                for i in 0..4 {
                    g.arc(-0.9 + i as f32 * 0.6, 0.0, 0.3, std::f32::consts::PI, std::f32::consts::TAU)
                }
            })
            .net(|c| {
                let s = [
                    format!("l_{0} {1} s_{0} {2}", c.id, c.n[0], e(c.p.q("l", 1e-12))),
                    format!("r_{0} s_{0} {1} {2}", c.id, c.n[1], e(c.p.q("dcr", 1e-3))),
                ];
                c.out.extend(s)
            })
            .info(|p, a| {
                let i = a.i(0);
                vec![
                    row("Voltaje", "Voltage", fmt(a.v(0) - a.v(1), "V")),
                    row("Corriente", "Current", fmt(i, "A")),
                    row("Energía", "Stored energy", fmt(0.5 * p.q("l", 1e-12) * i * i, "J")),
                ]
            }),
        Def::multi(
            "pot",
            "Potenciómetro",
            "Potentiometer",
            "RV",
            &[(-2, 0), (2, 0), (0, -2)],
            [-2.0, -2.0, 2.0, 0.7],
        )
        .at(0.0, 1.35)
        .leads(&[&[-2.0, 0.0, 0.0, 0.0], &[2.0, 0.0, 0.0, 0.0], &[0.0, -2.0, 0.0, -1.3]])
        .num("r", "Resistencia", "Resistance", "Ω", "10k")
        .par("pos", "Cursor", "Wiper", PK::Range(0.0, 100.0), 50)
        .label(|p| format!("{} {:.0}%", fmt(p.n("r"), "Ω"), p.n("pos")))
        .draw(|g, l| {
            zig(g);
            let x = (l.p.n("pos").clamp(0.0, 100.0) as f32 / 100.0 - 0.5) * 2.0;
            g.line(&[0.0, -2.0, 0.0, -1.3, x, -1.3, x, -0.6]);
            g.arrow(x, -0.42, 0.0, 1.0, 0.4)
        })
        .with(|d| d.live = &["pos"])
        .net(|c| {
            let r = c.p.q("r", 1e-3);
            let n = c.n.clone();
            c.res("a", &n[0], &n[2], "pos", |x| r * x.clamp(0.0, 100.0) / 100.0);
            c.res("b", &n[2], &n[1], "pos", |x| r * (1.0 - x.clamp(0.0, 100.0) / 100.0))
        })
        .info(|_, a| {
            vec![
                row("V extremo A", "V end A", fmt(a.v(0), "V")),
                row("V cursor", "V wiper", fmt(a.v(2), "V")),
                row("V extremo B", "V end B", fmt(a.v(1), "V")),
                row("I cursor", "I wiper", fmt(a.i(2), "A")),
            ]
        })
        .scope(|_| {
            vec![tr("V cursor", "V wiper", "V", Sig::V(2)), tr("I extremo A", "I end A", "A", Sig::I(0))]
        }),
        Def::two("ntc", "Termistor NTC", "Thermistor (NTC)", "RT")
            .num("r", "R a 25 °C", "R at 25 °C", "Ω", "10k")
            .num("b", "Beta (K)", "Beta (K)", "", "3950")
            .par("t", "Temperatura °C", "Temperature °C", PK::Range(-40.0, 150.0), 25)
            .label(|p| format!("{} {:.0}°C", fmt(ntc_r(p, p.n("t")), "Ω"), p.n("t")))
            .draw(|g, _| {
                zig(g);
                g.line(&[-1.0, 0.75, -0.6, 0.75, 0.7, -0.75]);
                g.text("t°", -0.95, -0.6, 9.0)
            })
            .with(|d| d.live = &["t"])
            .net(|c| {
                let p = c.p;
                let n = c.n.clone();
                c.res("", &n[0], &n[1], "t", |x| ntc_r(p, x))
            })
            .info(|p, a| {
                let mut r = rows_vip(p, a, false);
                r.insert(0, row("Resistencia ahora", "Resistance now", fmt(ntc_r(p, p.n("t")), "Ω")));
                r
            }),
        Def::two("ldr", "Fotorresistencia", "Photoresistor", "LDR")
            .bb([-2.0, -1.2, 2.0, 0.9])
            .num("dark", "R en oscuridad", "Dark resistance", "Ω", "1M")
            .num("lit", "R con luz", "Lit resistance", "Ω", "400")
            .par("lux", "Luz", "Light", PK::Range(0.0, 100.0), 50)
            .label(|p| format!("{} {:.0}%", fmt(ldr_r(p, p.n("lux")), "Ω"), p.n("lux")))
            .draw(|g, _| {
                zig(g);
                for x in [-0.75f32, -0.25] {
                    g.line(&[x, -1.15, x + 0.35, -0.8]);
                    g.arrow(x + 0.42, -0.73, 1.0, 1.0, 0.26)
                }
            })
            .with(|d| d.live = &["lux"])
            .net(|c| {
                let p = c.p;
                let n = c.n.clone();
                c.res("", &n[0], &n[1], "lux", |x| ldr_r(p, x))
            })
            .info(|p, a| {
                let mut r = rows_vip(p, a, false);
                r.insert(0, row("Resistencia ahora", "Resistance now", fmt(ldr_r(p, p.n("lux")), "Ω")));
                r
            }),
        Def::multi(
            "xfmr",
            "Transformador",
            "Transformer",
            "T",
            &[(-2, -1), (-2, 1), (2, -1), (2, 1)],
            [-2.0, -1.5, 2.0, 1.5],
        )
        .leads(&[
            &[-2.0, -1.0, -0.6, -1.0],
            &[-2.0, 1.0, -0.6, 1.0],
            &[2.0, -1.0, 0.6, -1.0],
            &[2.0, 1.0, 0.6, 1.0],
        ])
        .num("n", "Relación Np:Ns", "Turns ratio Np:Ns", "", "2")
        .num("lp", "Inductancia primaria", "Primary inductance", "H", "1")
        .num("k", "Acoplamiento", "Coupling", "", "0.999")
        .label(|p| format!("{} : 1", p.s("n")))
        .draw(|g, _| {
            let h = std::f32::consts::FRAC_PI_2;
            for s in [-1.0f32, 1.0] {
                g.line(&[2.0 * s, -1.0, 0.6 * s, -1.0]);
                g.line(&[2.0 * s, 1.0, 0.6 * s, 1.0]);
                for i in 0..4 {
                    g.arc(0.6 * s, -0.75 + i as f32 * 0.5, 0.25, -h, -h - s * std::f32::consts::PI)
                }
                g.line(&[0.1 * s, -1.0, 0.1 * s, 1.0]);
                g.circle(0.95 * s, -1.3, 0.08, Ink::Line)
            }
        })
        .net(|c| {
            let r = c.p.q("n", 1e-3);
            let lp = c.p.q("lp", 1e-9);
            let k = c.p.n("k").abs().clamp(0.01, 0.99999);
            let id = &c.id;
            let n = &c.n;
            let s = [
                format!("r_{id}a {} pa_{id} 0.5", n[0]),
                format!("l_{id}a pa_{id} {} {}", n[1], e(lp)),
                format!("r_{id}b {} sa_{id} {}", n[2], e((0.5 / (r * r)).max(1e-3))),
                format!("l_{id}b sa_{id} {} {}", n[3], e(lp / (r * r))),
                format!("k_{id} l_{id}a l_{id}b {k}"),
            ];
            c.out.extend(s)
        })
        .info(|_, a| {
            vec![
                row("V primario", "Primary voltage", fmt(a.v(0) - a.v(1), "V")),
                row("I primario", "Primary current", fmt(a.i(0), "A")),
                row("V secundario", "Secondary voltage", fmt(a.v(2) - a.v(3), "V")),
                row("I secundario", "Secondary current", fmt(-a.i(2), "A")),
            ]
        })
        .scope(|_| {
            vec![
                tr("Primario", "Primary", "V", Sig::Vd(0, 1)),
                tr("Secundario", "Secondary", "V", Sig::Vd(2, 3)),
            ]
        }),
        Def::two("crystal", "Cristal", "Crystal", "Y")
            .num("f", "Frecuencia", "Frequency", "Hz", "32.768k")
            .num("q", "Factor Q", "Q factor", "", "20k")
            .label(|p| fmt(p.n("f"), "Hz"))
            .draw(|g, _| {
                for s in [-1.0f32, 1.0] {
                    g.line(&[2.0 * s, 0.0, 0.5 * s, 0.0]);
                    g.line(&[0.5 * s, -0.6, 0.5 * s, 0.6])
                }
                g.rect(-0.25, -0.75, 0.25, 0.75, Ink::None)
            })
            .net(|c| {
                let w = c.p.q("f", 1.0) * std::f64::consts::TAU;
                let cm = 5e-15;
                let l = 1.0 / (w * w * cm);
                let s = [
                    format!("l_{0} {1} a_{0} {2}", c.id, c.n[0], e(l)),
                    format!("c_{0} a_{0} b_{0} {1}", c.id, e(cm)),
                    format!("r_{0} b_{0} {1} {2}", c.id, c.n[1], e(w * l / c.p.q("q", 1.0))),
                    format!("c_{0}p {1} {2} 3p", c.id, c.n[0], c.n[1]),
                ];
                c.out.extend(s)
            }),
        Def::two("fuse", "Fusible", "Fuse", "F")
            .bb([-2.0, -0.6, 2.0, 0.6])
            .num("i", "Corriente nominal", "Rated current", "A", "500m")
            .num("ms", "Tiempo a 2× (ms)", "Time at 2× (ms)", "", "20")
            .label(|p| fmt(p.n("i"), "A"))
            .draw(|g, l| {
                g.rect(-1.2, -0.45, 1.2, 0.45, Ink::None);
                let open = l.at.map_or(false, |a| a.x(&format!("v(h_{})", l.p.id.to_lowercase())) > 0.99);
                if open {
                    g.line(&[-2.0, 0.0, -0.4, 0.0, -0.2, 0.25]);
                    g.line(&[2.0, 0.0, 0.4, 0.0, 0.2, -0.25])
                } else {
                    g.line(&[-2.0, 0.0, 2.0, 0.0])
                }
            })
            .net(|c| {
                let i = c.p.q("i", 1e-9);
                let tm = c.p.q("ms", 1e-3) * 1e-3;
                let id = &c.id;
                let (a, b) = (&c.n[0], &c.n[1]);
                let v = [
                    format!(".model fuse_{id} sw(vt=0.995 vh=0.004 ron=1e9 roff=0.05)"),
                    format!("s_{id} {a} f_{id} h_{id} 0 fuse_{id}"),
                    format!("v_{id}s f_{id} {b} 0"),
                    format!(
                        "b_{id} 0 h_{id} i = 3u*max((i(v_{id}s)/{})^2-1, 0)*(v(h_{id})<1.2 ? 1 : 0)",
                        e(i)
                    ),
                    format!("c_{id} h_{id} 0 {}", e(9e-6 * tm)),
                    format!("r_{id} h_{id} 0 1e12"),
                ];
                c.out.extend(v)
            })
            .info(|p, a| {
                let h = a.x(&format!("v(h_{})", p.id.to_lowercase()));
                let mut r = rows_vip(p, a, false);
                r.insert(
                    0,
                    row(
                        "Estado",
                        "State",
                        if h > 0.99 { t("quemado", "blown") } else { t("bien", "intact") },
                    ),
                );
                r
            }),
        Def::two("switch", "Interruptor", "Switch", "SW")
            .bb([-2.0, -1.0, 2.0, 0.5])
            .par("closed", "Estado", "State", PK::Toggle(CLOSED, OPEN), true)
            .label(|p| if p.b("closed") { t("cerrado", "closed") } else { t("abierto", "open") }.into())
            .with(|d| {
                d.toggle = Some("closed");
                d.live = &["closed"]
            })
            .draw(|g, l| {
                g.line(&[-2.0, 0.0, -0.8, 0.0]);
                g.line(&[0.8, 0.0, 2.0, 0.0]);
                g.circle(-0.8, 0.0, 0.13, Ink::Line);
                g.circle(0.8, 0.0, 0.13, Ink::Line);
                if l.p.b("closed") {
                    g.line(&[-0.8, 0.0, 0.8, 0.0])
                } else {
                    g.line(&[-0.8, 0.0, 0.6, -0.8])
                }
            })
            .net(|c| {
                let n = c.n.clone();
                c.contact("", &n[0], &n[1], "closed", |x| x > 0.5)
            })
            .info(sw_info),
        Def::two("button", "Botón", "Push button", "PB")
            .bb([-2.0, -1.1, 2.0, 0.5])
            .par("closed", "Presionado", "Held down", PK::Toggle(YES, NO), false)
            .label(|p| if p.b("closed") { t("presionado", "pressed").into() } else { String::new() })
            .with(|d| {
                d.momentary = true;
                d.live = &["closed"]
            })
            .draw(|g, l| {
                g.line(&[-2.0, 0.0, -0.8, 0.0]);
                g.line(&[0.8, 0.0, 2.0, 0.0]);
                g.circle(-0.8, 0.0, 0.13, Ink::Line);
                g.circle(0.8, 0.0, 0.13, Ink::Line);
                let y = if l.p.b("closed") { -0.16 } else { -0.55 };
                g.line(&[-0.85, y, 0.85, y]);
                g.line(&[0.0, y, 0.0, y - 0.45])
            })
            .net(|c| {
                let n = c.n.clone();
                c.contact("", &n[0], &n[1], "closed", |x| x > 0.5)
            })
            .info(sw_info),
        Def::multi(
            "spdt",
            "Conmutador",
            "Changeover switch",
            "SW",
            &[(-2, 0), (2, -1), (2, 1)],
            [-2.0, -1.4, 2.0, 1.4],
        )
        .leads(&[&[-2.0, 0.0, -0.8, 0.0], &[2.0, -1.0, 0.8, -1.0], &[2.0, 1.0, 0.8, 1.0]])
        .par(
            "up",
            "Posición",
            "Position",
            PK::Toggle(("Contacto de arriba", "Upper contact"), ("Contacto de abajo", "Lower contact")),
            true,
        )
        .with(|d| {
            d.toggle = Some("up");
            d.live = &["up"]
        })
        .draw(|g, l| {
            g.line(&[-2.0, 0.0, -0.8, 0.0]);
            g.line(&[0.8, -1.0, 2.0, -1.0]);
            g.line(&[0.8, 1.0, 2.0, 1.0]);
            for q in [(-0.8f32, 0.0f32), (0.8, -1.0), (0.8, 1.0)] {
                g.circle(q.0, q.1, 0.13, Ink::Line)
            }
            g.line(&[-0.8, 0.0, 0.72, if l.p.b("up") { -0.93 } else { 0.93 }])
        })
        .net(|c| {
            let n = c.n.clone();
            c.contact("a", &n[0], &n[1], "up", |x| x > 0.5);
            c.contact("b", &n[0], &n[2], "up", |x| x < 0.5)
        })
        .info(|p, a| {
            vec![
                row(
                    "Conectado a",
                    "Connected to",
                    if p.b("up") { t("arriba", "upper contact") } else { t("abajo", "lower contact") },
                ),
                row("Corriente", "Current", fmt(a.i(0), "A")),
            ]
        })
        .scope(|_| {
            vec![tr("V común", "V common", "V", Sig::V(0)), tr("Corriente", "Current", "A", Sig::I(0))]
        }),
        Def::two("tswitch", "Interruptor con tiempo", "Timed switch", "SW")
            .bb([-2.0, -1.0, 2.0, 0.6])
            .num("t", "Tiempo", "Switch time", "s", "1m")
            .par(
                "act",
                "Acción",
                "Action",
                PK::Select(vec![
                    ("closes".into(), both(("Cierra", "Closes"))),
                    ("opens".into(), both(("Abre", "Opens"))),
                ]),
                "closes",
            )
            .label(|p| {
                format!(
                    "{} {}",
                    if p.s("act") == "opens" { t("abre a", "opens at") } else { t("cierra a", "closes at") },
                    fmt(p.n("t"), "s")
                )
            })
            .draw(|g, l| {
                let on = t_closed(l.p, l.at.map_or(-1.0, |a| a.t));
                g.line(&[-2.0, 0.0, -0.8, 0.0]);
                g.line(&[0.8, 0.0, 2.0, 0.0]);
                g.circle(-0.8, 0.0, 0.13, Ink::Line);
                g.circle(0.8, 0.0, 0.13, Ink::Line);
                if on {
                    g.line(&[-0.8, 0.0, 0.8, 0.0])
                } else {
                    g.line(&[-0.8, 0.0, 0.6, -0.8])
                }
                g.text("t", 0.0, 0.42, 10.0)
            })
            .net(|c| {
                c.model(".model tswc sw(vt=0.5 vh=0.05 ron=1e-3 roff=1e12)");
                c.model(".model tswo sw(vt=0.5 vh=0.05 ron=1e12 roff=1e-3)");
                let tr = c.win / 2000.0;
                let s = [
                    format!(
                        "v_{0}k k_{0} 0 pulse(0 1 {1} {2} {2} 1e6 2e6)",
                        c.id,
                        e(c.p.n("t").max(0.0)),
                        e(tr)
                    ),
                    format!(
                        "s_{0} {1} {2} k_{0} 0 {3}",
                        c.id,
                        c.n[0],
                        c.n[1],
                        if c.p.s("act") == "opens" { "tswo" } else { "tswc" }
                    ),
                ];
                c.out.extend(s)
            })
            .info(|p, a| {
                let mut r = rows_vip(p, a, false);
                r.insert(
                    0,
                    row(
                        "Estado",
                        "State",
                        if t_closed(p, a.t) { t("cerrado", "closed") } else { t("abierto", "open") },
                    ),
                );
                r
            }),
        Def::multi(
            "relay",
            "Relevador",
            "Relay",
            "K",
            &[(-2, -1), (-2, 1), (2, 0), (2, -2), (2, 2)],
            [-2.0, -2.3, 2.0, 2.3],
        )
        .at(-0.6, -1.55)
        .leads(&[
            &[-2.0, -1.0, -0.65, -1.0, -0.65, -0.7],
            &[-2.0, 1.0, -0.65, 1.0, -0.65, 0.7],
            &[2.0, 0.0, 1.2, 0.0],
            &[2.0, -2.0, 0.3, -2.0, 0.3, -0.6],
            &[2.0, 2.0, 0.3, 2.0, 0.3, 0.6],
        ])
        .num("r", "R de la bobina", "Coil resistance", "Ω", "100")
        .num("von", "Voltaje de activación", "Pull-in voltage", "V", "3.5")
        .num("l", "L de la bobina", "Coil inductance", "H", "20m")
        .draw(|g, l| {
            let on = l.at.map_or(false, |a| relay_on(l.p, a));
            g.line(&[-2.0, -1.0, -0.65, -1.0, -0.65, -0.7]);
            g.line(&[-2.0, 1.0, -0.65, 1.0, -0.65, 0.7]);
            g.rect(-1.0, -0.7, -0.3, 0.7, Ink::None);
            g.line(&[-1.0, 0.7, -0.3, -0.7]);
            g.line(&[2.0, 0.0, 1.2, 0.0]);
            g.line(&[2.0, -2.0, 0.3, -2.0, 0.3, -0.6]);
            g.line(&[2.0, 2.0, 0.3, 2.0, 0.3, 0.6]);
            g.circle(1.2, 0.0, 0.12, Ink::Line);
            g.circle(0.3, -0.6, 0.12, Ink::Line);
            g.circle(0.3, 0.6, 0.12, Ink::Line);
            g.line(&[1.2, 0.0, 0.36, if on { 0.52 } else { -0.52 }]);
            g.text("NC", 1.1, -1.65, 8.0);
            g.text("NO", 1.1, 1.65, 8.0)
        })
        .net(|c| {
            let id = &c.id;
            let r = c.p.q("r", 1e-3);
            let ion = c.p.q("von", 0.01) / r;
            let ioff = 0.4 * ion;
            let (vt, vh) = (e((ion + ioff) / 2.0), e((ion - ioff) / 2.0));
            let n = &c.n;
            let s = [
                format!(".model rla_{id} sw(vt={vt} vh={vh} ron=0.02 roff=1e9)"),
                format!(".model rlb_{id} sw(vt={vt} vh={vh} ron=1e9 roff=0.02)"),
                format!("v_{id}m {} cm_{id} 0", n[0]),
                format!("r_{id}c cm_{id} ca_{id} {}", e(r)),
                format!("l_{id}c ca_{id} {} {}", n[1], e(c.p.q("l", 1e-9))),
                format!("b_{id}k ki_{id} 0 v = abs(i(v_{id}m))"),
                format!("r_{id}k ki_{id} k_{id} 1k"),
                format!("c_{id}k k_{id} 0 1u"),
                format!("s_{id}a {} {} k_{id} 0 rla_{id}", n[2], n[4]),
                format!("s_{id}b {} {} k_{id} 0 rlb_{id}", n[2], n[3]),
            ];
            c.out.extend(s)
        })
        .info(|p, a| {
            vec![
                row(
                    "Estado",
                    "State",
                    if relay_on(p, a) {
                        t("activado (COM a NO)", "energized (COM to NO)")
                    } else {
                        t("en reposo (COM a NC)", "released (COM to NC)")
                    },
                ),
                row("V bobina", "Coil voltage", fmt(a.v(0) - a.v(1), "V")),
                row("I bobina", "Coil current", fmt(a.i(0), "A")),
                row("I contacto", "Contact current", fmt(a.i(2), "A")),
            ]
        })
        .scope(|_| {
            vec![
                tr("I bobina", "Coil current", "A", Sig::I(0)),
                tr("I contacto", "Contact current", "A", Sig::I(2)),
            ]
        }),
        Def::chip(
            "keypad",
            "Teclado 4×4",
            "Keypad 4×4",
            "KP",
            &[
                (-3, 5, "R1"),
                (-2, 5, "R2"),
                (-1, 5, "R3"),
                (0, 5, "R4"),
                (1, 5, "C1"),
                (2, 5, "C2"),
                (3, 5, "C3"),
                (4, 5, "C4"),
            ],
            [-3.6, -4.6, 4.6, 4.0],
        )
        .par(
            "key",
            "Tecla presionada",
            "Key held",
            PK::Select(
                std::iter::once(("".to_string(), "—".to_string()))
                    .chain(KEYS.chars().map(|c| (c.to_string(), c.to_string())))
                    .collect(),
            ),
            "",
        )
        .draw(|g, l| {
            for (i, ch) in KEYS.chars().enumerate() {
                let (x, y) = (-2.5 + (i % 4) as f32 * 2.0, -3.7 + (i / 4) as f32 * 1.9);
                g.rect(
                    x - 0.85,
                    y - 0.75,
                    x + 0.85,
                    y + 0.75,
                    if l.p.s("key") == ch.to_string() { Ink::Accent } else { Ink::None },
                );
                g.text(&ch.to_string(), x, y, 12.0)
            }
        })
        .with(|d| {
            d.live = &["key"];
            d.press = Some(|x, y| {
                let (c, r) = (((x + 3.5) / 2.0).floor() as i32, ((y + 4.65) / 1.9).floor() as i32);
                if (0..4).contains(&c) && (0..4).contains(&r) {
                    KEYS.chars().nth((r * 4 + c) as usize).map(|c| c.to_string())
                } else {
                    None
                }
            })
        })
        .net(|c| {
            let n = c.n.clone();
            let sel = |p: &Part| KEYS.find(&p.s("key")).filter(|_| !p.s("key").is_empty());
            if let Some(s) = c.steps("key") {
                let mut seen: Vec<i32> = s.iter().map(|x| x.1 as i32).filter(|k| *k > 0).collect();
                seen.sort();
                seen.dedup();
                for k in seen {
                    let i = (k - 1) as usize;
                    c.contact(&format!("k{i}"), &n[i / 4], &n[4 + i % 4], "key", |x| x as i32 == k)
                }
            } else if let Some(i) = sel(c.p) {
                let s = format!("r_{} {} {} 1e-3", c.id, n[i / 4], n[4 + i % 4]);
                c.l(s)
            }
        }),
    ]
}
