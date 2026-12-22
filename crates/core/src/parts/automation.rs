//! Industrial control: push buttons, emergency stop, contactor, timer relays, pilot lamps and three-phase parts.
use super::passive::{NO, YES};
use super::*;
use crate::res::{stats, Res};
const RED: Ink = Ink::Rgb(214, 48, 49);
const GREEN: Ink = Ink::Rgb(39, 174, 96);
/// One contact drawn along the x axis (IEC style). `nc`: closed at rest; `act`: being operated.
fn blade(g: &mut dyn Pen, nc: bool, act: bool) {
    g.line(&[-2.0, 0.0, -0.8, 0.0]);
    g.line(&[0.8, 0.0, 2.0, 0.0]);
    if nc {
        g.line(&[0.8, 0.0, 0.8, -0.55])
    }
    let y = match (nc, act) {
        (false, false) => -0.7,
        (false, true) => 0.0,
        (true, false) => -0.45,
        (true, true) => 0.5,
    };
    g.line(&[-0.8, 0.0, if nc && !act { 0.95 } else { 0.75 }, y])
}
fn mid(nc: bool, act: bool) -> f32 {
    match (nc, act) {
        (false, false) => -0.36,
        (false, true) => 0.0,
        (true, false) => -0.24,
        (true, true) => 0.25,
    }
}
fn push(g: &mut dyn Pen, l: &Look, nc: bool, cap: Ink) {
    let act = l.p.b("closed");
    blade(g, nc, act);
    let y = mid(nc, act);
    g.line(&[0.0, y, 0.0, y - 0.7]);
    g.rect(-0.45, y - 0.9, 0.45, y - 0.7, cap)
}
fn contact_info(on: bool, a: &At) -> Rows {
    vec![
        row(
            "Contacto",
            "Contact",
            if a.conducts(0, 1).unwrap_or(on) { t("cerrado", "closed") } else { t("abierto", "open") },
        ),
        row("Voltaje", "Voltage across", fmt(a.v(0) - a.v(1), "V")),
        row("Corriente", "Current", fmt(a.i(0), "A")),
    ]
}
/// The same contact for parts drawn upright: pins above and below, moving end on top.
fn upright(g: &mut dyn Pen, x: f32, nc: bool, on: bool) {
    g.line(&[x, -3.0, x, -0.8]);
    g.line(&[x, 3.0, x, 0.8]);
    if nc {
        g.line(&[x, -0.8, x + 0.4, -0.8])
    }
    let (dx, y) = match (nc, on) {
        (false, false) => (-0.6, -0.6),
        (false, true) => (0.0, -0.8),
        (true, false) => (0.32, -0.95),
        (true, true) => (0.85, -0.5),
    };
    g.line(&[x, 0.8, x + dx, y])
}
fn coil(g: &mut dyn Pen, x: f32, on: bool) {
    g.line(&[x, -3.0, x, -0.7]);
    g.line(&[x, 3.0, x, 0.7]);
    g.rect(x - 0.8, -0.7, x + 0.8, 0.7, if on { Ink::Rgba(47, 212, 90, 90) } else { Ink::None });
    g.text("A1", x + 0.5, -2.4, 7.0);
    g.text("A2", x + 0.5, 2.4, 7.0)
}
fn state(p: &Part, a: &At) -> f64 {
    a.x(&format!("v(k_{})", p.id.to_lowercase()))
}
fn on(l: &Look) -> bool {
    l.at.map_or(false, |a| state(l.p, a) > 0.5)
}
/// Coil between A1 and A2 as a resistance, and node s_<id> = 1 while its RMS voltage holds: picks up at `von`, drops at 40 % of it.
/// Works the same on DC and on AC; no inductance, so opening a push button makes no voltage spike.
fn pickup(c: &mut Net, tau: f64) {
    let (id, a, b) = (c.id.clone(), c.n[0].clone(), c.n[1].clone());
    let von = c.p.q("von", 0.01);
    let s = [
        format!("r_{id}c {a} {b} {}", e(c.p.q("r", 1e-3))),
        format!("b_{id}u u_{id} 0 v = min(((v({a})-v({b}))/{})^2, 4)", e(von)),
        format!("r_{id}u u_{id} f_{id} 1k"),
        format!("c_{id}u f_{id} 0 {}", e(tau / 1e3)),
    ];
    c.out.extend(s);
    latch(c, "s", "f", 1.0, 0.16)
}
/// Node `out` goes to 1 when `x` rises above `hi` and back to 0 when it falls below `lo`. Continuous, so ngspice never meets a jump.
fn latch(c: &mut Net, out: &str, x: &str, hi: f64, lo: f64) {
    let id = c.id.clone();
    let s = [
        format!(
            "b_{id}{out} g{out}_{id} 0 v = 0.5+0.5*tanh(400*(v({x}_{id})-{hi}+{}*v({out}_{id})))",
            hi - lo
        ),
        format!("r_{id}{out} g{out}_{id} {out}_{id} 1k"),
        format!("c_{id}{out} {out}_{id} 0 0.1u"),
    ];
    c.out.extend(s)
}
/// Armature: k_<id> follows the logic node `from` with a 2 ms travel time.
fn armature(c: &mut Net, from: &str) {
    let id = c.id.clone();
    c.l(format!("r_{id}k {from}_{id} k_{id} 1k"));
    c.l(format!("c_{id}k k_{id} 0 2u"))
}
/// Contact moved by the armature. Its resistance sweeps from closed to open during the travel, like an arc, so inductive loads can be cut.
fn moved(c: &mut Net, tag: &str, a: usize, b: usize, nc: bool) {
    let (id, a, b) = (c.id.clone(), c.n[a].clone(), c.n[b].clone());
    let x = format!("min(max((v(k_{id})-0.1)/0.8, 0), 1)");
    let x = if nc { x } else { format!("(1-{x})") };
    c.l(format!("b_{id}{tag} {a} {b} i = (v({a})-v({b}))*100*exp(-25.3*{x})"))
}
/// Pin order of both timers: A1, A2, common, closed at rest, open at rest.
fn timer(id: &str, es: &str, en: &str, off: bool) -> Def {
    let d =
        Def::multi(id, es, en, "KT", &[(-3, -3), (-3, 3), (1, 3), (0, -3), (2, -3)], [-4.0, -3.0, 2.6, 3.0])
            .at(0.0, 0.0)
            .leads(&[
                &[-3.0, -3.0, -3.0, -0.7],
                &[-3.0, 3.0, -3.0, 0.7],
                &[1.0, 3.0, 1.0, 0.8],
                &[0.0, -3.0, 0.0, -0.8],
                &[2.0, -3.0, 2.0, -0.8],
            ])
            .num("t", "Tiempo", "Delay", "s", "1")
            .num("r", "R de la bobina", "Coil resistance", "Ω", "1k")
            .num("von", "Voltaje de activación", "Pull-in voltage", "V", "17")
            .label(|p| fmt(p.n("t"), "s"))
            .with(|d| {
                d.pn = ["A1", "A2", "15", "16", "18"].map(String::from).to_vec();
                d.live_label = Some(|p, a| {
                    let q = timed(p, a);
                    if q > 0.0 && q < 1.0 {
                        fmt(q * p.q("t", 1e-3), "s")
                    } else {
                        String::new()
                    }
                })
            })
            .info(|p, a| {
                vec![
                    row(
                        "Contacto",
                        "Contact",
                        if state(p, a) > 0.5 {
                            t("activado (15 a 18)", "operated (15 to 18)")
                        } else {
                            t("en reposo (15 a 16)", "at rest (15 to 16)")
                        },
                    ),
                    row("Bobina", "Coil", fmt(a.v(0) - a.v(1), "V")),
                    row("Tiempo contado", "Time counted", fmt(timed(p, a) * p.q("t", 1e-3), "s")),
                    row("I contacto", "Contact current", fmt(-a.i(2), "A")),
                ]
            })
            .scope(|p| {
                vec![
                    tr("V bobina", "Coil voltage", "V", Sig::Vd(0, 1)),
                    tr("Contacto", "Contact", "", Sig::X(format!("v(k_{})", p.id.to_lowercase()))),
                    tr("I contacto", "Contact current", "A", Sig::Ni(2)),
                ]
            });
    let d = d.tags("temporizador timer delay ton tof automatizacion");
    if off {
        d.draw(|g, l| { timer_draw(g, l); g.rect(-3.8, 0.7, -2.2, 1.15, Ink::Line) }).net(|c| { pickup(c, 3e-3); let id = c.id.clone(); let t = e(1e-6 / c.p.q("t", 1e-3));
            // q_ is full while the coil is on, then empties at a constant rate; the contact lets go when it reaches zero
            let s = [format!("c_{id}q q_{id} 0 1u"), format!("b_{id}q q_{id} 0 i = {t}*min(max((v(q_{id})+0.1)*50, 0), 1)*(1-v(s_{id}))-1m*(1-v(q_{id}))*v(s_{id})")]; c.out.extend(s); latch(c, "h", "q", 0.5, 0.0); armature(c, "h"); moved(c, "a", 2, 4, false); moved(c, "b", 2, 3, true) })
    } else {
        d.draw(|g, l| { timer_draw(g, l); g.rect(-3.8, 0.7, -2.2, 1.15, Ink::None); g.line(&[-3.8, 0.7, -2.2, 1.15]); g.line(&[-3.8, 1.15, -2.2, 0.7]) }).net(|c| { pickup(c, 3e-3); let id = c.id.clone(); let t = e(1e-6 / c.p.q("t", 1e-3));
            // q_ fills at a constant rate while the coil is on and is emptied at once when it is not
            let s = [format!("c_{id}q q_{id} 0 1u"), format!("b_{id}q 0 q_{id} i = {t}*min(max((1.1-v(q_{id}))*50, 0), 1)*v(s_{id})-1m*v(q_{id})*(1-v(s_{id}))")]; c.out.extend(s); latch(c, "h", "q", 1.0, 0.8); armature(c, "h"); moved(c, "a", 2, 4, false); moved(c, "b", 2, 3, true) })
    }
}
/// Share of the delay already counted, 0..1.
fn timed(p: &Part, a: &At) -> f64 {
    let q = a.x(&format!("v(q_{})", p.id.to_lowercase())).clamp(0.0, 1.0);
    if p.ty == "tonrelay" {
        q
    } else if state(p, a) > 0.5 {
        1.0 - q
    } else {
        0.0
    }
}
fn timer_draw(g: &mut dyn Pen, l: &Look) {
    coil(g, -3.0, l.at.map_or(false, |a| (a.v(0) - a.v(1)).abs() > l.p.q("von", 0.01) * 0.4));
    g.line(&[1.0, 3.0, 1.0, 0.8]);
    g.line(&[0.0, -3.0, 0.0, -0.8]);
    g.line(&[2.0, -3.0, 2.0, -0.8]);
    g.line(&[1.0, 0.8, if on(l) { 1.93 } else { 0.07 }, -0.8]);
    g.text("16", -0.45, -2.4, 7.0);
    g.text("18", 1.55, -2.4, 7.0);
    g.text("15", 0.55, 2.4, 7.0)
}
/// RMS over the last 50 ms (whole half-cycles at both 50 and 60 Hz).
fn rms(a: &At, k: usize) -> f64 {
    let v = a.r.get(&Res::pin_i_name(a.p, &a.d, k));
    let j = a.r.t.partition_point(|x| *x <= a.t).max(1).min(v.len());
    let i = a.r.t.partition_point(|x| *x < a.t - 0.05).min(j.saturating_sub(1));
    if v.is_empty() {
        0.0
    } else {
        stats(&a.r.t[i..j], &v[i..j]).rms
    }
}
fn phase_v(p: &Part) -> f64 {
    p.n("amp").abs() / std::f64::consts::SQRT_2
}
pub fn defs() -> Vec<Def> {
    vec![
        Def::two("pbno", "Pulsador NA", "Push button NO", "S")
            .bb([-2.0, -1.3, 2.0, 0.5])
            .par("closed", "Presionado", "Held down", PK::Toggle(YES, NO), false)
            .label(|p| if p.b("closed") { t("presionado", "pressed") } else { t("NA", "NO") }.into())
            .with(|d| {
                d.momentary = true;
                d.live = &["closed"]
            })
            .draw(|g, l| push(g, l, false, GREEN))
            .net(|c| {
                let n = c.n.clone();
                c.contact("", &n[0], &n[1], "closed", |x| x > 0.5)
            })
            .info(|p, a| contact_info(p.b("closed"), a))
            .tags("boton arranque marcha start pushbutton automatizacion"),
        Def::two("pbnc", "Pulsador NC", "Push button NC", "S")
            .bb([-2.0, -1.2, 2.0, 0.6])
            .par("closed", "Presionado", "Held down", PK::Toggle(YES, NO), false)
            .label(|p| if p.b("closed") { t("presionado", "pressed") } else { "NC" }.into())
            .with(|d| {
                d.momentary = true;
                d.live = &["closed"]
            })
            .draw(|g, l| push(g, l, true, RED))
            .net(|c| {
                let n = c.n.clone();
                c.contact("", &n[0], &n[1], "closed", |x| x < 0.5)
            })
            .info(|p, a| contact_info(!p.b("closed"), a))
            .tags("boton paro stop pushbutton automatizacion"),
        Def::two("estop", "Paro de emergencia", "Emergency stop", "S")
            .bb([-2.0, -1.4, 2.0, 0.6])
            .par(
                "hit",
                "Estado",
                "State",
                PK::Toggle(("Enclavado", "Latched"), ("Liberado", "Released")),
                false,
            )
            .label(|p| if p.b("hit") { t("enclavado", "latched").into() } else { String::new() })
            .with(|d| {
                d.toggle = Some("hit");
                d.live = &["hit"]
            })
            .draw(|g, l| {
                let act = l.p.b("hit");
                blade(g, true, act);
                let y = mid(true, act);
                g.line(&[0.0, y, 0.0, y - 0.65]);
                g.poly(
                    &[
                        -0.75,
                        y - 0.65,
                        -0.55,
                        y - 0.95,
                        -0.2,
                        y - 1.1,
                        0.2,
                        y - 1.1,
                        0.55,
                        y - 0.95,
                        0.75,
                        y - 0.65,
                    ],
                    RED,
                )
            })
            .net(|c| {
                let n = c.n.clone();
                c.contact("", &n[0], &n[1], "hit", |x| x < 0.5)
            })
            .info(|p, a| contact_info(!p.b("hit"), a))
            .tags("hongo emergencia emergency stop automatizacion"),
        Def::two("limitsw", "Final de carrera", "Limit switch", "SQ")
            .bb([-2.0, -1.3, 2.0, 0.6])
            .par("hit", "Leva", "Cam", PK::Toggle(("Accionado", "Operated"), ("Libre", "Free")), false)
            .par(
                "nc",
                "Contacto",
                "Contact",
                PK::Toggle(
                    ("Normalmente cerrado", "Normally closed"),
                    ("Normalmente abierto", "Normally open"),
                ),
                false,
            )
            .label(|p| if p.b("nc") { "NC" } else { t("NA", "NO") }.into())
            .with(|d| {
                d.toggle = Some("hit");
                d.live = &["hit"]
            })
            .draw(|g, l| {
                let (nc, act) = (l.p.b("nc"), l.p.b("hit"));
                blade(g, nc, act);
                let y = mid(nc, act);
                g.line(&[0.0, y, 0.0, y - 0.45]);
                g.circle(0.0, y - 0.65, 0.2, if act { Ink::Accent } else { Ink::None })
            })
            .net(|c| {
                let n = c.n.clone();
                let nc = c.p.b("nc");
                c.contact("", &n[0], &n[1], "hit", if nc { |x| x < 0.5 } else { |x| x > 0.5 })
            })
            .info(|p, a| contact_info(p.b("nc") != p.b("hit"), a))
            .tags("fin de carrera limite sensor automatizacion"),
        Def::multi(
            "contactor",
            "Contactor",
            "Contactor",
            "KM",
            &[
                (-5, -3),
                (-5, 3),
                (-2, -3),
                (-2, 3),
                (0, -3),
                (0, 3),
                (2, -3),
                (2, 3),
                (4, -3),
                (4, 3),
                (6, -3),
                (6, 3),
            ],
            [-6.0, -3.0, 7.0, 3.0],
        )
        .at(0.0, 0.0)
        .leads(&[
            &[-5.0, -3.0, -5.0, -0.7],
            &[-5.0, 3.0, -5.0, 0.7],
            &[-2.0, -3.0, -2.0, -0.8],
            &[-2.0, 3.0, -2.0, 0.8],
            &[0.0, -3.0, 0.0, -0.8],
            &[0.0, 3.0, 0.0, 0.8],
            &[2.0, -3.0, 2.0, -0.8],
            &[2.0, 3.0, 2.0, 0.8],
            &[4.0, -3.0, 4.0, -0.8],
            &[4.0, 3.0, 4.0, 0.8],
            &[6.0, -3.0, 6.0, -0.8],
            &[6.0, 3.0, 6.0, 0.8],
        ])
        .num("r", "R de la bobina", "Coil resistance", "Ω", "240")
        .num("von", "Voltaje de activación", "Pull-in voltage", "V", "17")
        .with(|d| {
            d.pn =
                ["A1", "A2", "1", "2", "3", "4", "5", "6", "13", "14", "21", "22"].map(String::from).to_vec()
        })
        .draw(|g, l| {
            let on = on(l);
            coil(g, -5.0, on);
            for (k, x) in [-2.0f32, 0.0, 2.0, 4.0, 6.0].into_iter().enumerate() {
                upright(g, x, k == 4, on);
                let n = [("1", "2"), ("3", "4"), ("5", "6"), ("13", "14"), ("21", "22")][k];
                g.text(n.0, x + 0.5, -2.4, 7.0);
                g.text(n.1, x + 0.5, 2.4, 7.0);
                if k < 3 {
                    g.arc(x, -1.0, 0.2, 1.571, 4.712)
                }
            }
            g.set(Ink::Dim, 0.6);
            let mut x = -4.2;
            while x < 6.2 {
                g.line(&[x, 0.0, x + 0.3, 0.0]);
                x += 0.6
            }
        })
        .net(|c| {
            pickup(c, 0.01);
            armature(c, "s");
            for (k, tag) in ["a", "b", "d", "e", "g"].into_iter().enumerate() {
                moved(c, tag, 2 + 2 * k, 3 + 2 * k, k == 4)
            }
        })
        .info(|p, a| {
            vec![
                row(
                    "Estado",
                    "State",
                    if state(p, a) > 0.5 { t("activado", "energized") } else { t("en reposo", "released") },
                ),
                row("V bobina", "Coil voltage", fmt(a.v(0) - a.v(1), "V")),
                row("I bobina", "Coil current", fmt(a.i(0), "A")),
                row("I polo 1-2", "Pole 1-2 current", fmt(a.i(2), "A")),
                row("I polo 3-4", "Pole 3-4 current", fmt(a.i(4), "A")),
                row("I polo 5-6", "Pole 5-6 current", fmt(a.i(6), "A")),
            ]
        })
        .scope(|p| {
            vec![
                tr("V bobina", "Coil voltage", "V", Sig::Vd(0, 1)),
                tr("Contactos", "Contacts", "", Sig::X(format!("v(k_{})", p.id.to_lowercase()))),
                tr("I polo 1-2", "Pole 1-2 current", "A", Sig::I(2)),
                tr("I polo 3-4", "Pole 3-4 current", "A", Sig::I(4)),
                tr("I polo 5-6", "Pole 5-6 current", "A", Sig::I(6)),
            ]
        })
        .tags("contactor arrancador bobina motor starter automatizacion"),
        timer("tonrelay", "Temporizador a la conexión (TON)", "On-delay timer relay (TON)", false),
        timer("toffrelay", "Temporizador a la desconexión (TOF)", "Off-delay timer relay (TOF)", true),
        Def::two("pilot", "Lámpara piloto", "Pilot lamp", "HL")
            .bb([-2.0, -0.95, 2.0, 0.95])
            .par(
                "color",
                "Color",
                "Color",
                PK::Select(
                    semis::LEDS
                        .iter()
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
                "green",
            )
            .num("v", "Voltaje nominal", "Rated voltage", "V", "24")
            .num("i", "Corriente nominal", "Rated current", "A", "20m")
            .label(|p| fmt(p.n("v"), "V"))
            .draw(|g, l| {
                let c = semis::led(&l.p.s("color")).1;
                let b = l.at.map_or(0.0, |a| ((a.v(0) - a.v(1)) / l.p.q("v", 1e-3)).powi(2).min(1.0) as f32);
                if b > 0.01 {
                    g.glow(0.0, 0.0, 2.0, c, b)
                }
                g.line(&[-2.0, 0.0, -0.8, 0.0]);
                g.line(&[0.8, 0.0, 2.0, 0.0]);
                g.circle(0.0, 0.0, 0.8, Ink::Rgba(c.0, c.1, c.2, (70.0 + 185.0 * b) as u8));
                g.line(&[-0.57, -0.57, 0.57, 0.57]);
                g.line(&[-0.57, 0.57, 0.57, -0.57])
            })
            .net(|c| {
                let s =
                    format!("r_{} {} {} {}", c.id, c.n[0], c.n[1], e(c.p.q("v", 1e-3) / c.p.q("i", 1e-6)));
                c.l(s)
            })
            .check(|p, a| {
                let (hi, lo) = a.peak_v(0, 1);
                let v = hi.max(-lo);
                let m = p.q("v", 1e-3);
                if v > 1.6 * m {
                    vec![Fault {
                        text: format!(
                            "{} {} ({} {})",
                            t("recibe", "gets"),
                            fmt(v, "V"),
                            t("y es de", "but is rated"),
                            fmt(m, "V")
                        ),
                        hurt: true,
                    }]
                } else {
                    vec![]
                }
            })
            .tags("indicador luz señal pilot light automatizacion"),
        Def::chip(
            "src3",
            "Fuente trifásica",
            "Three-phase source",
            "G",
            &[(3, -3, "R"), (3, -1, "S"), (3, 1, "T"), (3, 3, "N")],
            [-2.0, -3.6, 2.0, 3.6],
        )
        .at(0.0, -3.85)
        .num("amp", "Amplitud de fase (pico)", "Phase amplitude (peak)", "V", "179.6")
        .num("f", "Frecuencia", "Frequency", "Hz", "60")
        .label(|p| format!("{:.0}/{:.0} V {}", phase_v(p) * 3f64.sqrt(), phase_v(p), fmt(p.n("f"), "Hz")))
        .with(|d| {
            d.source = true;
            d.freq = Some(|p| p.q("f", 1e-3));
            d.tmax = Some(|p| 1.0 / (40.0 * p.q("f", 1e-3)))
        })
        .draw(|g, _| {
            g.circle(-0.5, 0.0, 1.0, Ink::None);
            g.text("3", -0.5, -0.45, 11.0);
            g.arc(-0.75, 0.25, 0.25, std::f32::consts::PI, std::f32::consts::TAU);
            g.arc(-0.25, 0.25, 0.25, std::f32::consts::PI, 0.0)
        })
        // 10 mΩ of line in each phase, so a short gives a number instead of an error
        .net(|c| {
            for (k, (x, ph)) in [("r", 0), ("s", -120), ("t", 120)].into_iter().enumerate() {
                let s = [
                    format!(
                        "v_{0}{x} e_{0}{x} {1} dc 0 sin(0 {2} {3} 0 0 {ph})",
                        c.id,
                        c.n[3],
                        e(c.p.n("amp")),
                        e(c.p.q("f", 1e-3))
                    ),
                    format!("r_{0}{x} e_{0}{x} {1} 0.01", c.id, c.n[k]),
                ];
                c.out.extend(s)
            }
        })
        .info(|p, a| {
            let mut r = vec![
                row("V de línea (RMS)", "Line voltage (RMS)", fmt(phase_v(p) * 3f64.sqrt(), "V")),
                row("V de fase (RMS)", "Phase voltage (RMS)", fmt(phase_v(p), "V")),
            ];
            for (k, n) in ["R", "S", "T"].iter().enumerate() {
                r.push((format!("I {n} (RMS)"), fmt(rms(a, k), "A")))
            }
            r.push(row(
                "Potencia ahora",
                "Power now",
                fmt(-(0..4).map(|k| a.v(k) * a.i(k)).sum::<f64>(), "W"),
            ));
            r
        })
        .scope(|_| {
            let mut v: Traces = ["R", "S", "T"]
                .iter()
                .enumerate()
                .map(|(k, n)| (format!("V {n}-N"), "V", Sig::Vd(k, 3)))
                .collect();
            v.push(("V R-S".into(), "V", Sig::Vd(0, 1)));
            v.extend(["R", "S", "T"].iter().enumerate().map(|(k, n)| (format!("I {n}"), "A", Sig::Ni(k))));
            v
        })
        .tags("trifasica fases three phase 220 automatizacion"),
        Def::multi(
            "motor3",
            "Motor trifásico (carga R-L)",
            "Three-phase motor (R-L load)",
            "M",
            &[(-2, -3), (0, -3), (2, -3)],
            [-2.0, -3.0, 2.0, 1.6],
        )
        .at(0.0, 0.0)
        .leads(&[
            &[-2.0, -3.0, -2.0, -2.0, -1.1, -1.1],
            &[0.0, -3.0, 0.0, -1.6],
            &[2.0, -3.0, 2.0, -2.0, 1.1, -1.1],
        ])
        .num("r", "R por fase", "R per phase", "Ω", "20")
        .num("l", "L por fase", "L per phase", "H", "50m")
        .label(|_| t("estrella", "star").into())
        .with(|d| {
            d.pn = ["U", "V", "W"].map(String::from).to_vec();
            d.live_label = Some(|_, a| fmt(rms(a, 0), "A"))
        })
        .draw(|g, _| {
            g.line(&[-2.0, -3.0, -2.0, -2.0, -1.1, -1.1]);
            g.line(&[0.0, -3.0, 0.0, -1.6]);
            g.line(&[2.0, -3.0, 2.0, -2.0, 1.1, -1.1]);
            g.circle(0.0, 0.0, 1.6, Ink::None);
            g.text("M", 0.0, -0.4, 14.0);
            g.text("3~", 0.0, 0.6, 11.0);
            for (n, x) in [("U", -1.6f32), ("V", 0.4), ("W", 2.4)] {
                g.text(n, x, -2.5, 7.0)
            }
        })
        // the resistor across each inductance stands for the iron loss (about 0.5 % of its current) and bounds the kick when a contact opens
        .net(|c| {
            for (k, x) in ["u", "v", "w"].into_iter().enumerate() {
                let l = c.p.q("l", 1e-9);
                let s = [
                    format!("r_{0}{x} {1} m_{0}{x} {2}", c.id, c.n[k], e(c.p.q("r", 1e-3))),
                    format!("l_{0}{x} m_{0}{x} y_{0} {1}", c.id, e(l)),
                    format!("r_{0}{x}f m_{0}{x} y_{0} {1}", c.id, e(200.0 * 377.0 * l)),
                ];
                c.out.extend(s)
            }
        })
        .info(|_, a| {
            let mut r: Rows = ["U", "V", "W"]
                .iter()
                .enumerate()
                .map(|(k, n)| (format!("I {n} (RMS)"), fmt(rms(a, k), "A")))
                .collect();
            r.push(row("V entre U y V", "V from U to V", fmt(a.v(0) - a.v(1), "V")));
            r.push(row(
                "Potencia ahora",
                "Power now",
                fmt((0..3).map(|k| a.v(k) * a.i(k)).sum::<f64>(), "W"),
            ));
            r
        })
        .scope(|_| {
            let mut v: Traces =
                ["U", "V", "W"].iter().enumerate().map(|(k, n)| (format!("I {n}"), "A", Sig::I(k))).collect();
            v.push(("V U-V".into(), "V", Sig::Vd(0, 1)));
            v
        })
        .tags("induccion estrella three phase induction automatizacion"),
    ]
}
