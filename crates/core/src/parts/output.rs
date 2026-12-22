//! Lights, displays, motors, sound, meters and notes.
use super::*;
pub fn frame_text(l: &Look, cols: usize, rows: usize) -> (Vec<String>, bool) {
    match l.frame {
        Some(Frame::Text(v, b)) => (v.clone(), *b),
        _ => (vec![" ".repeat(cols); rows], false),
    }
}
fn lcd_draw(g: &mut dyn Pen, l: &Look, x0: f32, y0: f32, powered: bool) {
    let (rows, bl) = frame_text(l, 16, 2);
    let on = powered && bl;
    g.rect(x0, y0, x0 + 13.6, y0 + 3.6, if on { Ink::Rgb(158, 200, 46) } else { Ink::Rgb(92, 112, 60) });
    g.set(Ink::Rgb(24, 38, 12), 1.0);
    for (r, s) in rows.iter().take(2).enumerate() {
        for (c, ch) in s.chars().take(16).enumerate() {
            if ch != ' ' && powered {
                g.text(&ch.to_string(), x0 + 0.62 + c as f32 * 0.825, y0 + 1.0 + r as f32 * 1.6, 13.0)
            }
        }
    }
    g.norm();
}
/// Decode an HD44780 from its real pin waveforms, so any driver code works, library or not.
fn lcd_post(_: &Part, w: &Post) -> PostOut {
    let (rs, en, d) =
        (&w.v[3], &w.v[5], [&w.v[6], &w.v[7], &w.v[8], &w.v[9], &w.v[10], &w.v[11], &w.v[12], &w.v[13]]);
    let gnd = &w.v[0];
    let mut o = PostOut::default();
    let mut four = false;
    let mut hi: Option<u8> = None;
    let mut ram = [b' '; 128];
    let mut ac = 0usize;
    let mut cg = false;
    let mut on = false;
    let mut shift = 0i32;
    let mut inc = 1i32;
    let half = |i: usize| (0.5 * (w.v[1][i] - gnd[i])).clamp(1.2, 2.5);
    for i in 1..w.t.len() {
        if !(en[i - 1] - gnd[i - 1] > half(i - 1) && en[i] - gnd[i] <= half(i)) {
            continue;
        }
        let j = i - 1;
        let b = |k: usize| (d[k][j] - gnd[j] > half(j)) as u8;
        let r = rs[j] - gnd[j] > half(j);
        let nib = b(4) | b(5) << 1 | b(6) << 2 | b(7) << 3;
        let byte = if four {
            match hi.take() {
                None => {
                    hi = Some(nib);
                    continue;
                }
                Some(h) => h << 4 | nib,
            }
        } else {
            nib << 4 | b(0) | b(1) << 1 | b(2) << 2 | b(3) << 3
        };
        if r {
            if !cg {
                ram[ac & 127] = byte;
                ac = (ac as i32 + inc).rem_euclid(128) as usize;
                if inc > 0 {
                    if ac == 0x28 {
                        ac = 0x40
                    } else if ac == 0x68 {
                        ac = 0
                    }
                }
            }
        } else if byte & 0x80 != 0 {
            ac = (byte & 0x7f) as usize;
            cg = false
        } else if byte & 0x40 != 0 {
            cg = true
        } else if byte & 0x20 != 0 {
            let f = byte & 0x10 == 0;
            if f && !four {
                hi = None
            }
            four = f
        } else if byte & 0x10 != 0 {
            if byte & 8 != 0 {
                shift += if byte & 4 != 0 { -1 } else { 1 }
            }
        } else if byte & 8 != 0 {
            on = byte & 4 != 0
        } else if byte & 4 != 0 {
            inc = if byte & 2 != 0 { 1 } else { -1 }
        } else if byte & 2 != 0 {
            ac = 0;
            shift = 0;
            cg = false
        } else if byte == 1 {
            ram = [b' '; 128];
            ac = 0;
            shift = 0;
            cg = false;
            inc = 1
        }
        let line = |a: i32| {
            (0..16)
                .map(|c| {
                    let q = (c + shift).rem_euclid(40);
                    let ch = ram[(a + q) as usize & 127];
                    if !on {
                        ' '
                    } else if (32..127).contains(&ch) {
                        ch as char
                    } else if ch == 0xdf {
                        '°'
                    } else {
                        '█'
                    }
                })
                .collect::<String>()
        };
        let f = Frame::Text(vec![line(0), line(0x40)], true);
        if o.frames.last().map_or(true, |x| x.1 != f) && o.frames.len() < 4000 {
            o.frames.push((w.t[i], f))
        }
    }
    o
}
fn servo_post(p: &Part, w: &Post) -> PostOut {
    let n = w.t.len();
    let (g, vp, s) = (&w.v[0], &w.v[1], &w.v[2]);
    let rate = p.q("speed", 1.0);
    let mut a = p.n("start").clamp(0.0, 180.0);
    let mut target = a;
    let (mut rise, mut last) = (-1.0, -1.0);
    let mut high = false;
    let (mut ang, mut tg) = (vec![0.0; n], vec![0.0; n]);
    for i in 0..n {
        let thr = 1.5;
        let v1 = s[i] - g[i];
        let up = v1 > thr;
        if i == 0 {
            if up {
                rise = w.t[0]
            }
        } else {
            let v0 = s[i - 1] - g[i - 1];
            let dv = v1 - v0;
            let dt = w.t[i] - w.t[i - 1];
            let tc = if dv.abs() > 1e-9 { w.t[i - 1] + (thr - v0) / dv * dt } else { w.t[i] };
            if up && !high {
                rise = tc
            } else if !up && high && rise >= 0.0 {
                let us = (tc - rise) * 1e6;
                if us > 400.0 && us < 2700.0 {
                    target = ((us - 544.0) / 1856.0 * 180.0).clamp(0.0, 180.0);
                    last = tc
                }
            }
            if vp[i] - g[i] > 3.5 && last >= 0.0 && w.t[i] - last < 0.1 {
                let d: f64 = target - a;
                let m = rate * dt;
                a += d.clamp(-m, m)
            }
        }
        high = up;
        ang[i] = a;
        tg[i] = target;
    }
    PostOut { vec: vec![("angle", ang), ("target", tg)], frames: vec![] }
}
/// Rotor of a stepper: the shaft follows the electrical angle of the two coil currents.
fn step_track(
    t: &[f64],
    ia: impl Fn(usize) -> f64,
    ib: impl Fn(usize) -> f64,
    min: f64,
    deg_per_cycle: f64,
) -> PostOut {
    let mut pos = 0.0f64;
    let mut el: Option<f64> = None;
    let mut v = vec![0.0; t.len()];
    for i in 0..t.len() {
        let (a, b) = (ia(i), ib(i));
        if a.hypot(b) > min {
            let e = b.atan2(a);
            if let Some(q) = el {
                let mut d = e - q;
                while d > std::f64::consts::PI {
                    d -= std::f64::consts::TAU
                }
                while d < -std::f64::consts::PI {
                    d += std::f64::consts::TAU
                }
                if d.abs() < 2.6 {
                    pos += d
                }
            }
            el = Some(e)
        }
        v[i] = pos / std::f64::consts::TAU * deg_per_cycle
    }
    PostOut { vec: vec![("angle", v)], frames: vec![] }
}
fn hand(g: &mut dyn Pen, a: f32, cx: f32, cy: f32, r: f32) {
    let (s, c) = a.sin_cos();
    g.line(&[cx, cy, cx + c * r, cy + s * r]);
    g.circle(cx + c * r, cy + s * r, 0.12, Ink::Line)
}
fn angle(l: &Look) -> f64 {
    l.at.map_or(0.0, |a| a.x(&format!("d({}.angle)", l.p.id.to_lowercase())))
}
fn x(p: &Part, k: &str) -> Sig {
    Sig::X(format!("d({}.{k})", p.id.to_lowercase()))
}
fn meter(id: &str, es: &str, en: &str, pre: &'static str) -> Def {
    Def::two(id, es, en, pre).bb([-2.0, -1.0, 2.0, 1.0]).draw(|g, l| {
        g.line(&[-2.0, 0.0, -0.9, 0.0]);
        g.line(&[0.9, 0.0, 2.0, 0.0]);
        g.circle(0.0, 0.0, 0.9, Ink::None);
        g.text(if l.p.ty == "voltmeter" { "V" } else { "A" }, 0.0, 0.0, 13.0);
        g.text("+", -1.45, -0.5, 12.0)
    })
}
/// LEDs inside a display that carry more than 30 mA on average.
fn too_bright(a: &At, pins: std::ops::Range<usize>) -> Vec<Fault> {
    let i = pins.map(|k| a.mean_i(k).abs()).fold(0.0, f64::max);
    if i <= 0.0315 {
        return vec![];
    }
    let s = t(
        "por un LED: aguanta 30 mA. Le falta una resistencia en cada uno",
        "through one LED: it takes 30 mA. Each one needs a resistor",
    );
    vec![Fault { text: format!("{} {s}", fmt(i, "A")), hurt: true }]
}
pub fn defs() -> Vec<Def> {
    vec![
        Def::two("lamp", "Foco", "Lamp", "LP")
            .bb([-2.0, -0.95, 2.0, 0.95])
            .num("r", "Resistencia", "Resistance", "Ω", "100")
            .num("w", "Potencia nominal", "Rated power", "W", "1")
            .label(|p| fmt(p.n("r"), "Ω"))
            .draw(|g, l| {
                if let Some(a) = l.at {
                    g.glow(
                        0.0,
                        0.0,
                        1.9,
                        (255, 215, 94),
                        ((a.v(0) - a.v(1)) * a.i(0) / l.p.q("w", 1e-6)).abs().clamp(0.0, 1.0) as f32,
                    )
                }
                g.line(&[-2.0, 0.0, -0.8, 0.0]);
                g.line(&[0.8, 0.0, 2.0, 0.0]);
                g.circle(0.0, 0.0, 0.8, Ink::None);
                g.line(&[-0.57, -0.57, 0.57, 0.57]);
                g.line(&[-0.57, 0.57, 0.57, -0.57])
            })
            .net(|c| {
                let s = format!("r_{} {} {} {}", c.id, c.n[0], c.n[1], e(c.p.q("r", 1e-6)));
                c.l(s)
            })
            .check(|p, a| {
                let w = a.mean_p();
                if w > p.q("w", 1e-6) * 1.3 {
                    vec![Fault {
                        text: format!(
                            "{} {} ({} {})",
                            t("recibe", "gets"),
                            fmt(w, "W"),
                            t("y es de", "but is rated"),
                            fmt(p.n("w"), "W")
                        ),
                        hurt: true,
                    }]
                } else {
                    vec![]
                }
            }),
        Def::multi(
            "rgbled",
            "LED RGB",
            "RGB LED",
            "D",
            &[(-2, -1), (-2, 0), (-2, 1), (2, 0)],
            [-2.0, -1.4, 2.0, 1.4],
        )
        .at(0.3, -1.6)
        .leads(&[
            &[-2.0, -1.0, -0.5, -1.0, -0.2, -0.55],
            &[-2.0, 0.0, -0.6, 0.0],
            &[-2.0, 1.0, -0.5, 1.0, -0.2, 0.55],
            &[2.0, 0.0, 1.2, 0.0],
        ])
        .label(|_| t("cátodo común", "common cathode").into())
        .draw(|g, l| {
            let v: Vec<f32> =
                (0..3).map(|k| l.at.map_or(0.0, |a| (a.ia(k, 0.02) / 0.02).clamp(0.0, 1.0) as f32)).collect();
            let m = v.iter().cloned().fold(0.0, f32::max);
            let q = |x: f32| if m > 0.0 { (255.0 * (x / m).powf(0.6)) as u8 } else { 0 };
            let c = (q(v[0]), q(v[1]), q(v[2]));
            if m > 0.01 {
                g.glow(0.3, 0.0, 2.3, c, m.powf(0.6))
            }
            g.line(&[-2.0, -1.0, -0.5, -1.0, -0.2, -0.55]);
            g.line(&[-2.0, 0.0, -0.6, 0.0]);
            g.line(&[-2.0, 1.0, -0.5, 1.0, -0.2, 0.55]);
            g.line(&[2.0, 0.0, 1.2, 0.0]);
            g.circle(
                0.3,
                0.0,
                0.9,
                if m > 0.01 {
                    Ink::Rgba(c.0, c.1, c.2, (76.0 + 179.0 * m.sqrt()) as u8)
                } else {
                    Ink::Rgba(128, 128, 128, 40)
                },
            );
            for (k, s) in ["R", "G", "B"].iter().enumerate() {
                g.text(s, -1.45, -1.42 + k as f32, 7.0)
            }
        })
        .net(|c| {
            for (k, n) in ["red", "green", "blue"].iter().enumerate() {
                c.model(super::semis::led_model(n));
                let s = format!("d_{}x{k} {} {} led_{n}", c.id, c.n[k], c.n[3]);
                c.l(s)
            }
        })
        .info(|_, a| {
            vec![
                row("Rojo", "Red", fmt(a.i(0), "A")),
                row("Verde", "Green", fmt(a.i(1), "A")),
                row("Azul", "Blue", fmt(a.i(2), "A")),
            ]
        })
        .scope(|_| {
            vec![
                tr("Rojo", "Red", "A", Sig::I(0)),
                tr("Verde", "Green", "A", Sig::I(1)),
                tr("Azul", "Blue", "A", Sig::I(2)),
            ]
        })
        .check(|_, a| too_bright(a, 0..3)),
        Def::chip(
            "bargraph",
            "Barra de 8 LEDs",
            "8-LED bar",
            "D",
            &[
                (-2, -4, "1"),
                (-2, -3, "2"),
                (-2, -2, "3"),
                (-2, -1, "4"),
                (-2, 0, "5"),
                (-2, 1, "6"),
                (-2, 2, "7"),
                (-2, 3, "8"),
                (2, 3, "K"),
            ],
            [-1.0, -4.6, 1.0, 3.6],
        )
        .label(|_| t("cátodo común", "common cathode").into())
        .draw(|g, l| {
            for k in 0..8 {
                let b = l.at.map_or(0.0, |a| (a.ia(k, 0.02) / 0.015).clamp(0.0, 1.0) as f32);
                let y = -4.0 + k as f32;
                g.rect(-0.3, y - 0.3, 0.75, y + 0.3, Ink::Rgba(47, 212, 90, (40.0 + 215.0 * b.sqrt()) as u8))
            }
        })
        .net(|c| {
            c.model(super::semis::led_model("green"));
            for k in 0..8 {
                let s = format!("d_{}x{k} {} {} led_green", c.id, c.n[k], c.n[8]);
                c.l(s)
            }
        })
        .check(|_, a| too_bright(a, 0..8)),
        Def::chip(
            "neopixel",
            "Tira NeoPixel (WS2812)",
            "NeoPixel strip (WS2812)",
            "LS",
            &[(-9, -1, "5V"), (-9, 0, "DIN"), (-9, 1, "GND")],
            [-8.0, -1.4, 8.6, 1.4],
        )
        .par("n", "Número de LEDs", "Number of LEDs", PK::Range(1.0, 16.0), 8)
        .with(|d| d.periph = Some("neo"))
        .draw(|g, l| {
            let n = l.p.n("n").clamp(1.0, 16.0) as usize;
            let on = l.at.map_or(false, |a| a.v(0) - a.v(2) > 3.0);
            let px: Vec<u32> = if let Some(Frame::Leds(v)) = l.frame { v.clone() } else { vec![] };
            for k in 0..n {
                let xx = -6.0 + 14.0 * (k as f32 + 0.5) / n as f32;
                let c = if on { px.get(k).copied().unwrap_or(0) } else { 0 };
                let c = ((c >> 16) as u8, (c >> 8) as u8, c as u8);
                let m = c.0.max(c.1).max(c.2) as f32 / 255.0;
                if m > 0.02 {
                    let u = |v: u8| (v as f32 / m) as u8;
                    g.glow(xx, 0.0, 1.6, (u(c.0), u(c.1), u(c.2)), m.powf(0.5));
                    g.rect(
                        xx - 0.36,
                        -0.36,
                        xx + 0.36,
                        0.36,
                        Ink::Rgba(u(c.0), u(c.1), u(c.2), (90.0 + 165.0 * m) as u8),
                    )
                } else {
                    g.rect(xx - 0.36, -0.36, xx + 0.36, 0.36, Ink::None)
                }
            }
        })
        .net(|c| {
            let s = [
                format!("r_{} {} {} 1meg", c.id, c.n[1], c.n[2]),
                format!("r_{}s {} {} {}", c.id, c.n[0], c.n[2], e(5.0 / (0.001 * c.p.n("n").max(1.0)))),
            ];
            c.out.extend(s)
        }),
        Def::chip(
            "lcd1602",
            "LCD 16×2 (paralelo)",
            "LCD 16×2 (parallel)",
            "LCD",
            &[
                (-7, 5, "VSS"),
                (-6, 5, "VDD"),
                (-5, 5, "V0"),
                (-4, 5, "RS"),
                (-3, 5, "RW"),
                (-2, 5, "E"),
                (-1, 5, "D0"),
                (0, 5, "D1"),
                (1, 5, "D2"),
                (2, 5, "D3"),
                (3, 5, "D4"),
                (4, 5, "D5"),
                (5, 5, "D6"),
                (6, 5, "D7"),
                (7, 5, "A"),
                (8, 5, "K"),
            ],
            [-7.6, -2.6, 8.6, 4.0],
        )
        .draw(|g, l| lcd_draw(g, l, -6.3, -2.0, l.at.map_or(false, |a| a.v(1) - a.v(0) > 2.7)))
        .net(|c| {
            let id = c.id.clone();
            let n = c.n.clone();
            c.l(format!("r_{id}s {} {} 3k", n[1], n[0]));
            for k in 2..14 {
                c.l(format!("r_{id}x{k} {} {} 1meg", n[k], n[0]))
            }
            c.model(".model lcdbl d(is=1e-15 n=2.6 rs=5)");
            c.l(format!("d_{id} {} {} lcdbl", n[14], n[15]))
        })
        .with(|d| d.post = Some(lcd_post)),
        Def::chip(
            "lcdi2c",
            "LCD 16×2 (I²C)",
            "LCD 16×2 (I²C)",
            "LCD",
            &[(-9, -2, "GND"), (-9, -1, "VCC"), (-9, 0, "SDA"), (-9, 1, "SCL")],
            [-8.0, -2.8, 8.0, 2.8],
        )
        .par("addr", "Dirección I²C", "I²C address", PK::Text(6), "0x27")
        .label(|p| p.s("addr"))
        .with(|d| d.periph = Some("lcdi2c"))
        .draw(|g, l| lcd_draw(g, l, -6.0, -1.8, l.at.map_or(false, |a| a.v(1) - a.v(0) > 2.7)))
        .net(i2c_net),
        Def::chip(
            "oled",
            "OLED 128×64 (SSD1306)",
            "OLED 128×64 (SSD1306)",
            "OL",
            &[(-6, -2, "GND"), (-6, -1, "VCC"), (-6, 0, "SCL"), (-6, 1, "SDA")],
            [-5.0, -3.6, 6.6, 3.0],
        )
        .par("addr", "Dirección I²C", "I²C address", PK::Text(6), "0x3C")
        .label(|p| p.s("addr"))
        .with(|d| d.periph = Some("oled"))
        .draw(|g, l| {
            let (x0, y0, k) = (-3.6f32, -3.0f32, 0.0765f32);
            g.rect(x0 - 0.1, y0 - 0.1, x0 + 128.0 * k + 0.1, y0 + 64.0 * k + 0.1, Ink::Rgb(5, 8, 14));
            if !l.at.map_or(false, |a| a.v(1) - a.v(0) > 2.7) {
                return;
            }
            let Some(Frame::Oled(ops)) = l.frame else { return };
            let w = Ink::Rgb(190, 230, 255);
            let bk = Ink::Rgb(5, 8, 14);
            let m = |x: i32, y: i32| (x0 + x.clamp(0, 128) as f32 * k, y0 + y.clamp(0, 64) as f32 * k);
            for o in ops {
                match o {
                    Op::Txt(x, y, s, c, on) => {
                        g.set(if *on { w } else { bk }, 1.0);
                        if *x < 128 && *y < 64 {
                            let p = m(*x, *y);
                            g.text(
                                c,
                                p.0 + 3.0 * *s as f32 * k,
                                p.1 + 4.0 * *s as f32 * k,
                                9.4 * *s as f32 * 1.14,
                            )
                        }
                    }
                    Op::Line(a, b, c, d, on) => {
                        g.set(if *on { w } else { bk }, 0.8);
                        let (p, q) = (m(*a, *b), m(*c, *d));
                        g.line(&[p.0, p.1, q.0, q.1])
                    }
                    Op::Rect(x, y, a, b, fill, on) => {
                        let c = if *on { w } else { bk };
                        g.set(c, 0.6);
                        let (p, q) = (m(*x, *y), m(x + a, y + b));
                        g.rect(p.0, p.1, q.0, q.1, if *fill { c } else { Ink::None })
                    }
                    Op::Circ(x, y, r, fill, on) => {
                        let c = if *on { w } else { bk };
                        g.set(c, 0.8);
                        let p = m(*x, *y);
                        g.circle(p.0, p.1, *r as f32 * k, if *fill { c } else { Ink::None })
                    }
                }
            }
        })
        .net(i2c_net),
        Def::multi(
            "servo",
            "Servomotor",
            "Servo motor",
            "SV",
            &[(-3, -1), (-3, 0), (-3, 1)],
            [-3.0, -2.1, 2.7, 2.1],
        )
        .leads(&[&[-3.0, -1.0, -2.0, -1.0], &[-3.0, 0.0, -2.0, 0.0], &[-3.0, 1.0, -2.0, 1.0]])
        .num("speed", "Velocidad (°/s)", "Speed (°/s)", "", "500")
        .num("start", "Ángulo inicial (°)", "Start angle (°)", "", "90")
        .with(|d| {
            d.post = Some(servo_post);
            d.pn = ["−", "+", "S"].map(String::from).to_vec();
            d.live_label = Some(|p, a| format!("{:.0}°", a.x(&format!("d({}.angle)", p.id.to_lowercase()))))
        })
        .draw(|g, l| {
            for (y, c) in [(-1.0f32, (138u8, 90u8, 43u8)), (0.0, (212, 61, 61)), (1.0, (240, 140, 26))] {
                g.set(Ink::Rgb(c.0, c.1, c.2), 1.2);
                g.line(&[-3.0, y, -2.0, y])
            }
            g.norm();
            let b = Ink::Rgb(47, 111, 222);
            g.rect(-2.0, -1.5, 1.6, 1.5, b);
            g.rect(-0.9, -2.0, 0.5, -1.5, b);
            g.rect(-0.9, 1.5, 0.5, 2.0, b);
            let a = ((if l.at.is_some() { angle(l) } else { l.p.n("start") }) as f32 - 90.0).to_radians();
            let (s, c) = a.sin_cos();
            let q = |u: f32, v: f32| (0.3 + u * c - v * s, u * s + v * c);
            let mut p = vec![];
            for (u, v) in [(-0.28f32, -0.28f32), (2.1, -0.2), (2.1, 0.2), (-0.28, 0.28)] {
                let r = q(u, v);
                p.push(r.0);
                p.push(r.1)
            }
            g.poly(&p, Ink::Rgb(244, 246, 248));
            g.circle(0.3, 0.0, 0.2, Ink::Rgb(198, 203, 210));
            g.set(Ink::Rgb(255, 255, 255), 1.0);
            g.text("−", -1.6, -1.0, 8.0);
            g.text("+", -1.6, 0.0, 8.0);
            g.text("S", -1.6, 1.0, 8.0)
        })
        .net(|c| {
            let (id, n) = (&c.id, &c.n);
            let s = [
                format!("r_{id} {} {} 100k", n[2], n[0]),
                format!("b_{id} {p} {m} i = 8m*(0.5+0.5*tanh((v({p})-v({m})-3)*2))", p = n[1], m = n[0]),
            ];
            c.out.extend(s)
        })
        .info(|p, a| {
            let id = p.id.to_lowercase();
            let v = a.v(1) - a.v(0);
            vec![
                row(
                    "Estado",
                    "State",
                    if v < 3.5 {
                        t("sin alimentación en +", "no power on +")
                    } else {
                        t("encendido", "powered")
                    },
                ),
                row("Ángulo", "Angle", format!("{:.1}°", a.x(&format!("d({id}.angle)")))),
                row("Ordenado", "Commanded", format!("{:.1}°", a.x(&format!("d({id}.target)")))),
                row("Alimentación", "Supply", fmt(v, "V")),
            ]
        })
        .scope(|p| {
            vec![tr("Ángulo", "Angle", "°", x(p, "angle")), tr("Señal", "Signal", "V", Sig::Vd(2, 0))]
        }),
        Def::two("motor", "Motor DC", "DC motor", "MOT")
            .bb([-2.0, -1.0, 2.0, 1.0])
            .num("r", "Resistencia", "Winding resistance", "Ω", "5")
            .num("l", "Inductancia", "Winding inductance", "H", "1m")
            .num("ke", "Constante (V·s/rad)", "Motor constant (V·s/rad)", "", "0.01")
            .num("j", "Inercia (kg·m²)", "Rotor inertia (kg·m²)", "", "2u")
            .num("b", "Fricción (N·m·s)", "Friction (N·m·s)", "", "10u")
            .draw(|g, l| {
                g.line(&[-2.0, 0.0, -0.9, 0.0]);
                g.line(&[0.9, 0.0, 2.0, 0.0]);
                g.circle(0.0, 0.0, 0.9, Ink::None);
                g.text("M", 0.0, 0.0, 12.0);
                let (s, c) = l.spin.sin_cos();
                g.circle(0.65 * c, 0.65 * s, 0.11, Ink::Accent)
            })
            .net(|c| {
                let id = &c.id;
                let ke = e(c.p.q("ke", 1e-9));
                let s = [
                    format!("r_{id} {} ma_{id} {}", c.n[0], e(c.p.q("r", 1e-3))),
                    format!("l_{id} ma_{id} mb_{id} {}", e(c.p.q("l", 1e-9))),
                    format!("v_{id}s mb_{id} mc_{id} 0"),
                    format!("b_{id}e mc_{id} {} v = {ke}*v(w_{id})", c.n[1]),
                    format!("b_{id}t 0 w_{id} i = {ke}*i(v_{id}s)"),
                    format!("c_{id}j w_{id} 0 {}", e(c.p.q("j", 1e-12))),
                    format!("r_{id}f w_{id} 0 {}", e(1.0 / c.p.q("b", 1e-12))),
                ];
                c.out.extend(s)
            })
            .info(|p, a| {
                let w = a.x(&format!("v(w_{})", p.id.to_lowercase()));
                let mut r = rows_vip(p, a, false);
                r.insert(
                    0,
                    row("Velocidad", "Speed", format!("{:.0} rpm", w * 60.0 / std::f64::consts::TAU)),
                );
                r.push(row("Par", "Torque", fmt(p.q("ke", 1e-9) * a.i(0), "N·m")));
                r
            })
            .scope(|p| {
                vec![
                    tr("Velocidad", "Speed", "rad/s", Sig::X(format!("v(w_{})", p.id.to_lowercase()))),
                    tr("Corriente", "Current", "A", Sig::I(0)),
                ]
            }),
        Def::chip(
            "stepper",
            "Motor a pasos (bipolar)",
            "Stepper motor (bipolar)",
            "SM",
            &[(-3, -2, "A+"), (-3, -1, "A−"), (-3, 1, "B+"), (-3, 2, "B−")],
            [-2.0, -2.6, 3.0, 2.6],
        )
        .num("r", "R por bobina", "Coil resistance", "Ω", "10")
        .num("l", "L por bobina", "Coil inductance", "H", "5m")
        .num("steps", "Pasos por vuelta", "Steps per turn", "", "200")
        .draw(|g, l| {
            g.circle(1.0, 0.0, 1.6, Ink::None);
            hand(g, (angle(l) as f32 - 90.0).to_radians(), 1.0, 0.0, 1.2)
        })
        .net(|c| {
            for (k, (a, b)) in [(0, 1), (2, 3)].into_iter().enumerate() {
                let s = [
                    format!("r_{0}x{k} {1} m_{0}x{k} {2}", c.id, c.n[a], e(c.p.q("r", 1e-3))),
                    format!("l_{0}x{k} m_{0}x{k} {1} {2}", c.id, c.n[b], e(c.p.q("l", 1e-9))),
                ];
                c.out.extend(s)
            }
        })
        .with(|d| {
            d.post =
                Some(|p, w| step_track(w.t, |i| w.i[0][i], |i| w.i[2][i], 0.02, 1440.0 / p.q("steps", 4.0)));
            d.live_label = Some(|p, a| format!("{:.0}°", a.x(&format!("d({}.angle)", p.id.to_lowercase()))))
        })
        .info(|p, a| {
            vec![
                row("Ángulo", "Angle", format!("{:.1}°", a.x(&format!("d({}.angle)", p.id.to_lowercase())))),
                row("I bobina A", "Coil A current", fmt(a.i(0), "A")),
                row("I bobina B", "Coil B current", fmt(a.i(2), "A")),
            ]
        })
        .scope(|p| {
            vec![
                tr("Ángulo", "Angle", "°", x(p, "angle")),
                tr("I bobina A", "Coil A current", "A", Sig::I(0)),
                tr("I bobina B", "Coil B current", "A", Sig::I(2)),
            ]
        }),
        Def::chip(
            "byj48",
            "28BYJ-48 (unipolar)",
            "28BYJ-48 (unipolar)",
            "SM",
            &[(-3, -2, "COM"), (-3, -1, "1"), (-3, 0, "2"), (-3, 1, "3"), (-3, 2, "4")],
            [-2.0, -2.6, 3.0, 2.6],
        )
        .draw(|g, l| {
            g.circle(1.0, 0.0, 1.6, Ink::None);
            hand(g, (angle(l) as f32 - 90.0).to_radians(), 1.0, 0.0, 1.2)
        })
        .net(|c| {
            for k in 1..5 {
                let s = [
                    format!("r_{0}x{k} {1} m_{0}x{k} 50", c.id, c.n[0]),
                    format!("l_{0}x{k} m_{0}x{k} {1} 5m", c.id, c.n[k]),
                ];
                c.out.extend(s)
            }
        })
        .with(|d| {
            d.post = Some(|_, w| {
                step_track(w.t, |i| w.i[3][i] - w.i[1][i], |i| w.i[4][i] - w.i[2][i], 0.015, 360.0 / 512.0)
            });
            d.live_label = Some(|p, a| format!("{:.1}°", a.x(&format!("d({}.angle)", p.id.to_lowercase()))))
        })
        .info(|p, a| {
            vec![
                row("Ángulo", "Angle", format!("{:.1}°", a.x(&format!("d({}.angle)", p.id.to_lowercase())))),
                row("I total", "Total current", fmt(a.i(0), "A")),
            ]
        })
        .scope(|p| vec![tr("Ángulo", "Angle", "°", x(p, "angle"))]),
        Def::two("buzzer", "Zumbador", "Buzzer", "BZ")
            .bb([-2.0, -1.2, 2.0, 0.9])
            .num("r", "Resistencia", "Resistance", "Ω", "250")
            .num("von", "Suena desde", "Sounds above", "V", "2")
            .draw(|g, l| {
                g.line(&[-2.0, 0.0, -0.8, 0.0]);
                g.line(&[0.8, 0.0, 2.0, 0.0]);
                g.arc(0.0, 0.2, 0.8, std::f32::consts::PI, std::f32::consts::TAU);
                g.line(&[-0.8, 0.2, 0.8, 0.2]);
                if l.at.map_or(false, |a| (a.v(0) - a.v(1)).abs() >= l.p.q("von", 0.01)) {
                    g.set(Ink::Accent, 1.2);
                    for r in [0.75f32, 1.0] {
                        g.arc(0.0, -0.2, r, -2.3, -0.85)
                    }
                }
            })
            .net(|c| {
                let s = format!("r_{} {} {} {}", c.id, c.n[0], c.n[1], e(c.p.q("r", 1e-3)));
                c.l(s)
            }),
        Def::two("speaker", "Bocina", "Speaker", "SP")
            .bb([-2.0, -1.2, 2.0, 1.0])
            .num("r", "Impedancia", "Impedance", "Ω", "8")
            .num("l", "Inductancia", "Inductance", "H", "0.1m")
            .draw(|g, _| {
                g.line(&[-2.0, 0.0, -0.6, 0.0]);
                g.line(&[0.6, 0.0, 2.0, 0.0]);
                g.rect(-0.6, -0.25, 0.6, 0.35, Ink::None);
                g.poly(&[-0.6, -0.25, -1.1, -1.0, 1.1, -1.0, 0.6, -0.25], Ink::None)
            })
            .net(|c| {
                let s = [
                    format!("r_{0} {1} m_{0} {2}", c.id, c.n[0], e(c.p.q("r", 1e-3))),
                    format!("l_{0} m_{0} {1} {2}", c.id, c.n[1], e(c.p.q("l", 1e-9))),
                ];
                c.out.extend(s)
            })
            .tags("audio sonido bocina speaker"),
        meter("voltmeter", "Voltímetro", "Voltmeter", "VM")
            .net(|c| {
                let s = format!("r_{} {} {} 10meg", c.id, c.n[0], c.n[1]);
                c.l(s)
            })
            .info(|_, a| {
                vec![
                    row("Lee", "Reads", fmt(a.v(0) - a.v(1), "V")),
                    row("Resistencia de entrada", "Input resistance", "10 MΩ"),
                ]
            })
            .scope(|_| vec![tr("Voltaje", "Voltage", "V", Sig::Vd(0, 1))])
            .with(|d| d.live_label = Some(|_, a| fmt(a.v(0) - a.v(1), "V"))),
        meter("ammeter", "Amperímetro", "Ammeter", "AM")
            .net(|c| {
                let s = format!("v_{} {} {} dc 0", c.id, c.n[0], c.n[1]);
                c.l(s)
            })
            .info(|_, a| vec![row("Lee", "Reads", fmt(a.i(0), "A"))])
            .scope(|_| vec![tr("Corriente", "Current", "A", Sig::I(0))])
            .with(|d| {
                d.live_label = Some(|_, a| fmt(a.i(0), "A"));
                d.vsrc = Some((0, 1))
            }),
        Def::multi(
            "wattmeter",
            "Wattímetro",
            "Wattmeter",
            "WM",
            &[(-2, 0), (2, 0), (0, 2)],
            [-2.0, -1.0, 2.0, 2.0],
        )
        .leads(&[&[-2.0, 0.0, -0.9, 0.0], &[2.0, 0.0, 0.9, 0.0], &[0.0, 2.0, 0.0, 0.9]])
        .draw(|g, _| {
            g.line(&[-2.0, 0.0, -0.9, 0.0]);
            g.line(&[0.9, 0.0, 2.0, 0.0]);
            g.line(&[0.0, 0.9, 0.0, 2.0]);
            g.circle(0.0, 0.0, 0.9, Ink::None);
            g.text("W", 0.0, 0.0, 13.0);
            g.text("−", 0.4, 1.4, 11.0)
        })
        .net(|c| {
            let id = &c.id;
            let s = [
                format!("v_{id} {} {} dc 0", c.n[0], c.n[1]),
                format!("r_{id} {} {} 10meg", c.n[1], c.n[2]),
                format!("b_{id}p p_{id} 0 v = i(v_{id})*(v({})-v({}))", c.n[1], c.n[2]),
            ];
            c.out.extend(s)
        })
        .info(|_, a| {
            vec![
                row("Potencia ahora", "Power now", fmt(a.i(0) * (a.v(1) - a.v(2)), "W")),
                row("Promedio", "Average", fmt(a.mean_x(), "W")),
            ]
        })
        .scope(|p| vec![tr("Potencia", "Power", "W", Sig::X(format!("v(p_{})", p.id.to_lowercase())))])
        .with(|d| {
            d.live_label = Some(|_, a| fmt(a.mean_x(), "W"));
            d.vsrc = Some((0, 1))
        }),
        Def::multi("note", "Nota de texto", "Text note", "TXT", &[], [-1.6, -0.5, 1.6, 0.5])
            .at(0.0, 0.0)
            .par("text", "Texto", "Text", PK::Text(60), "Nota")
            .label(|p| p.s("text"))
            .with(|d| {
                d.no_sim = true;
                d.plain = true
            }),
    ]
}
fn i2c_net(c: &mut Net) {
    let (g, v) = (c.n[0].clone(), c.n[1].clone());
    let id = &c.id;
    let s = [
        format!("r_{id}s {v} {g} 400"),
        format!("r_{id}a {v} {} 4.7k", c.n[2]),
        format!("r_{id}b {v} {} 4.7k", c.n[3]),
    ];
    c.out.extend(s)
}
