//! Sensors and controls. Most follow a slider that can move while the simulation runs.
use super::*;
fn ana(id: &str, es: &'static str, en: &'static str, q: L2, tag: &'static str) -> Def {
    Def::chip(id, es, en, "SN", &[(-1, 2, "+"), (0, 2, "OUT"), (1, 2, "−")], [-1.7, -1.8, 1.7, 1.0])
        .par("x", q.0, q.1, PK::Range(0.0, 100.0), 40)
        .label(|p| format!("{:.0}%", p.n("x")))
        .with(|d| {
            d.live = &["x"];
            d.tags = tag
        })
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let f = c.follow("x", |x| x.clamp(0.0, 100.0) / 100.0);
            c.l(format!("v_{id}x x_{id} 0 {f}"));
            c.l(format!("r_{id}s {} {} 2k", n[0], n[2]));
            c.l(format!("b_{id} o_{id} {} v = v(x_{id})*max(v({})-v({}),0)", n[2], n[0], n[2]));
            c.l(format!("r_{id}o o_{id} {} 1k", n[1]))
        })
        .info(|p, a| {
            vec![
                row("Nivel", "Level", format!("{:.0}%", p.n("x"))),
                row("Salida", "Output", fmt(a.v(1) - a.v(2), "V")),
            ]
        })
        .scope(|_| vec![tr("Salida", "Output", "V", Sig::Vd(1, 2))])
        .draw(|g, l| {
            g.text(
                match l.p.ty.as_str() {
                    "soil" => "SOIL",
                    _ => "MQ-2",
                },
                0.0,
                -0.8,
                9.0,
            )
        })
}
fn digi(id: &str, es: &'static str, en: &'static str, on: L2, off: L2, active_low: bool) -> Def {
    Def::chip(id, es, en, "SN", &[(-1, 2, "+"), (0, 2, "OUT"), (1, 2, "−")], [-1.7, -1.9, 1.7, 1.0])
        .par("on", "Estado", "State", PK::Toggle(on, off), false)
        .with(|d| {
            d.live = &["on"];
            d.toggle = Some("on");
            if active_low {
                d.tags = "activelow"
            }
        })
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let low = c.p.ty == "irobst";
            let f = c.follow("on", move |x| if (x > 0.5) != low { 1.0 } else { 0.0 });
            let top = if c.p.ty == "pir" { 3.3 } else { 5.5 };
            c.l(format!("v_{id}x x_{id} 0 {f}"));
            c.l(format!("r_{id}s {} {} 50k", n[0], n[2]));
            c.l(format!(
                "b_{id} o_{id} {g} v = v(x_{id})*min({top}, max(v({v})-v({g}),0))",
                g = n[2],
                v = n[0]
            ));
            c.l(format!("r_{id}o o_{id} {} 1k", n[1]))
        })
        .info(|p, a| {
            vec![
                row("Detecta", "Detecting", if p.b("on") { t("sí", "yes") } else { t("no", "no") }),
                row("Salida", "Output", fmt(a.v(1) - a.v(2), "V")),
            ]
        })
        .scope(|_| vec![tr("Salida", "Output", "V", Sig::Vd(1, 2))])
        .draw(|g, l| {
            if l.p.b("on") {
                g.glow(0.0, -0.7, 2.2, (255, 90, 60), 0.5)
            }
            match l.p.ty.as_str() {
                "pir" => {
                    g.circle(0.0, -0.8, 0.9, Ink::Rgb(241, 243, 245));
                    g.set(Ink::Rgb(120, 128, 138), 0.7);
                    g.line(&[-0.6, -0.8, 0.6, -0.8]);
                    g.line(&[0.0, -1.4, 0.0, -0.2])
                }
                "touch" => g.circle(0.0, -0.8, 0.8, if l.p.b("on") { Ink::Accent } else { Ink::None }),
                _ => {
                    g.circle(-0.6, -1.1, 0.4, Ink::Rgb(40, 44, 52));
                    g.circle(0.6, -1.1, 0.4, Ink::Rgb(230, 234, 240))
                }
            }
        })
}
fn dist(p: &Part) -> f64 {
    p.n("dist").clamp(2.0, 400.0)
}
const US_CM: f64 = 58.31e-6;
pub fn defs() -> Vec<Def> {
    vec![
    Def::chip("hcsr04", "Ultrasónico HC-SR04", "Ultrasonic HC-SR04", "US", &[(-3, 3, "VCC"), (-1, 3, "TRIG"), (1, 3, "ECHO"), (3, 3, "GND")], [-4.0, -2.0, 4.0, 2.0]).par("dist", "Distancia (cm)", "Distance (cm)", PK::Range(2.0, 400.0), 20).label(|p| format!("{:.0} cm", dist(p))).with(|d| { d.ink = Ink::Rgb(31, 102, 176); d.tmax = Some(|p| dist(p) * US_CM / 3.0); d.bus = Some(|p, f| Some(Dev::Sonar { trig: f(1)?, echo: f(2)?, d: dist(p) * US_CM })) })
        .draw(|g, _| for x in [-2.0f32, 2.0] { g.circle(x, -0.5, 1.2, Ink::Rgb(198, 203, 210)); g.circle(x, -0.5, 0.75, Ink::Rgb(107, 116, 128)) })
        .net(|c| { let id = &c.id; let n = &c.n; let d = dist(c.p) * US_CM; c.models.insert(".model swus sw(vt=1.6 vh=0.2 ron=10 roff=1e12)".into()); let vc = format!("v(c_{id})"); let tg = format!("(0.5-0.5*tanh((v({})-v({})-1.6)*8))", n[1], n[3]);
            let s = [format!("r_{id}s {} {} 330", n[0], n[3]), format!("r_{id}t {} {} 100k", n[1], n[3]), format!("s_{id} c_{id} 0 {} {} swus", n[1], n[3]), format!("c_{id} c_{id} 0 5n ic=9.3"), format!("r_{id}l c_{id} 0 1e11"), format!("b_{id}i 0 c_{id} i = 1u*{tg}*(0.5-0.5*tanh(({vc}-9)*5))"), format!("b_{id}o e_{id} {} v = (v({})-v({}))*(0.5+0.5*tanh(({vc}-0.09)*4000))*(0.5-0.5*tanh(({vc}-{})*4000))", n[3], n[0], n[3], e(0.09 + d * 200.0)), format!("r_{id}o e_{id} {} 100", n[2])]; c.out.extend(s) })
        .info(|p, a| vec![row("Distancia", "Distance", format!("{:.0} cm", dist(p))), row("Eco", "Echo length", fmt(dist(p) * US_CM, "s")), row("Alimentación", "Supply", fmt(a.v(0) - a.v(3), "V"))]).scope(|_| vec![tr("Disparo", "Trigger", "V", Sig::Vd(1, 3)), tr("Eco", "Echo", "V", Sig::Vd(2, 3))]),
    Def::chip("tmp36", "Temperatura TMP36", "Temperature TMP36", "TS", &[(-1, 2, "+"), (0, 2, "OUT"), (1, 2, "−")], [-1.4, -1.3, 1.4, 0.9]).par("temp", "Temperatura (°C)", "Temperature (°C)", PK::Range(-40.0, 125.0), 25).label(|p| format!("{:.0} °C", p.n("temp"))).with(|d| d.live = &["temp"]).draw(|g, _| g.text("TMP36", 0.0, -0.6, 8.0))
        .net(|c| { let n = c.n.clone(); let id = c.id.clone(); let f = c.follow("temp", |x| 0.5 + 0.01 * x.clamp(-40.0, 125.0)); c.l(format!("v_{id}x x_{id} 0 {f}")); c.l(format!("r_{id}s {} {} 100k", n[0], n[2])); c.l(format!("b_{id} o_{id} {g} v = min(v(x_{id}), max(v({})-v({g})-0.3, 0))", n[0], g = n[2])); c.l(format!("r_{id}o o_{id} {} 100", n[1])) }).info(|p, a| vec![row("Temperatura", "Temperature", format!("{:.0} °C", p.n("temp"))), row("Salida", "Output", fmt(a.v(1) - a.v(2), "V")), row("Regla", "Law", "0.5 V + 10 mV/°C")]).scope(|_| vec![tr("Salida", "Output", "V", Sig::Vd(1, 2))]),
    Def::chip("dht22", "DHT22 (temp. y humedad)", "DHT22 (temp. and humidity)", "SN", &[(-2, 2, "VCC"), (0, 2, "DATA"), (2, 2, "GND")], [-2.6, -2.4, 2.6, 1.0]).par("temp", "Temperatura (°C)", "Temperature (°C)", PK::Range(-40.0, 80.0), 24).par("hum", "Humedad (%)", "Humidity (%)", PK::Range(0.0, 100.0), 45).label(|p| format!("{:.0} °C  {:.0}%", p.n("temp"), p.n("hum"))).with(|d| d.bus = Some(|p, f| Some(Dev::Dht { pin: f(1)?, t: p.n("temp"), h: p.n("hum") }))).draw(|g, _| { for y in 0..4 { let v = -1.9 + y as f32 * 0.45; g.line(&[-1.8, v, 1.8, v]) } })
        .net(|c| { let s = [format!("r_{}s {} {} 3k", c.id, c.n[0], c.n[2]), format!("r_{}p {} {} 10k", c.id, c.n[0], c.n[1])]; c.out.extend(s) }).info(|p, a| vec![row("Temperatura", "Temperature", format!("{:.0} °C", p.n("temp"))), row("Humedad", "Humidity", format!("{:.0}%", p.n("hum"))), row("Alimentación", "Supply", fmt(a.v(0) - a.v(2), "V"))]),
    ana("soil", "Humedad de suelo", "Soil moisture", ("Humedad (%)", "Moisture (%)"), "suelo planta soil"), ana("gas", "Gas MQ-2", "Gas MQ-2", ("Gas (%)", "Gas (%)"), "humo smoke"),
    digi("pir", "Movimiento PIR", "Motion sensor (PIR)", ("Hay movimiento", "Motion"), ("Sin movimiento", "No motion"), false), digi("irobst", "Obstáculo infrarrojo", "IR obstacle", ("Obstáculo", "Obstacle"), ("Libre", "Clear"), true), digi("touch", "Botón táctil", "Touch button", ("Tocado", "Touched"), ("Libre", "Idle"), false),
    Def::chip("joystick", "Joystick", "Joystick", "JS", &[(-2, 3, "+"), (-1, 3, "X"), (0, 3, "Y"), (1, 3, "SW"), (2, 3, "−")], [-2.6, -2.6, 2.6, 2.0]).par("x", "Izquierda a derecha", "Left to right", PK::Range(0.0, 100.0), 50).par("y", "Abajo a arriba", "Down to up", PK::Range(0.0, 100.0), 50).par("sw", "Botón", "Button", PK::Toggle(super::passive::YES, super::passive::NO), false).with(|d| { d.toggle = Some("sw"); d.live = &["x", "y", "sw"] })
        .draw(|g, l| { g.circle(0.0, -0.7, 1.6, Ink::Rgb(74, 81, 92)); g.circle((l.p.n("x") as f32 - 50.0) / 50.0 * 0.75, -0.7 - (l.p.n("y") as f32 - 50.0) / 50.0 * 0.75, 0.85, if l.p.b("sw") { Ink::Accent } else { Ink::Rgb(17, 20, 26) }) })
        .net(|c| { let n = c.n.clone(); for (k, j) in [("x", 1usize), ("y", 2)] { c.res(&format!("{k}a"), &n[0], &n[j], k, |v| 1e4 * (1.0 - v.clamp(0.0, 100.0) / 100.0)); c.res(&format!("{k}b"), &n[j], &n[4], k, |v| 1e4 * v.clamp(0.0, 100.0) / 100.0) } c.contact("s", &n[3], &n[4], "sw", |v| v > 0.5) }).scope(|_| vec![tr("X", "X", "V", Sig::Vd(1, 4)), tr("Y", "Y", "V", Sig::Vd(2, 4))]),
]
}
