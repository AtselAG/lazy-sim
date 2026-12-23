//! Logic: gates, flip-flops, blocks and displays, solved by ngspice as behavioural sources.
//! They work from 0 to 5 V inside; `levels` takes care of the voltages at their pins.
use super::*;
pub(super) fn chip(id: &str, es: &str, en: &str, pins: &[(i32, i32, &str)], body: [f32; 4]) -> Def {
    Def::chip(id, es, en, "U", pins, body).with(|d| d.gnd_ref = true)
}
fn io_box(g: &mut dyn Pen, on: bool, s: &str) {
    g.line(&[1.0, 0.0, 2.0, 0.0]);
    g.rect(-1.0, -0.9, 1.0, 0.9, if on { Ink::Accent } else { Ink::Panel });
    if on {
        g.set(Ink::Panel, 1.0)
    }
    g.text(s, 0.0, 0.0, 17.0);
    g.norm()
}
#[derive(Clone, Copy, PartialEq)]
enum Sh {
    Tri,
    And,
    Or,
    Xor,
}
fn gate_kind(id: &str) -> (usize, Sh, bool) {
    match id {
        "buf" | "schmitt" => (1, Sh::Tri, false),
        "not" => (1, Sh::Tri, true),
        "and" => (2, Sh::And, false),
        "nand" => (2, Sh::And, true),
        "or" => (2, Sh::Or, false),
        "nor" => (2, Sh::Or, true),
        "xor" => (2, Sh::Xor, false),
        "xnor" => (2, Sh::Xor, true),
        "and3" => (3, Sh::And, false),
        "nand3" => (3, Sh::And, true),
        _ => (3, Sh::Or, false),
    }
}
fn gate_draw(g: &mut dyn Pen, l: &Look) {
    let (n, sh, bub) = gate_kind(&l.p.ty);
    let ys: &[f32] = match n {
        1 => &[0.0],
        2 => &[-1.0, 1.0],
        _ => &[-1.0, 0.0, 1.0],
    };
    let tip = if sh == Sh::Tri { 0.7 } else { 1.3 };
    for y in ys {
        let b = match sh {
            Sh::Tri => -1.0,
            Sh::And => -1.1,
            Sh::Xor => -1.35,
            _ => -1.05,
        } + if *y == 0.0 && (sh == Sh::Or || sh == Sh::Xor) { 0.2 } else { 0.0 };
        g.line(&[-2.0, *y, b, *y])
    }
    match sh {
        Sh::Tri => g.poly(&[-1.0, -0.9, -1.0, 0.9, 0.7, 0.0], Ink::None),
        Sh::And => {
            g.line(&[0.0, -1.3, -1.1, -1.3, -1.1, 1.3, 0.0, 1.3]);
            let h = std::f32::consts::FRAC_PI_2;
            g.arc(0.0, 0.0, 1.3, -h, h)
        }
        _ => {
            g.curve((-1.2, -1.3), (0.6, -1.3), (1.3, 0.0));
            g.curve((1.3, 0.0), (0.6, 1.3), (-1.2, 1.3));
            g.curve((-1.2, 1.3), (-0.5, 0.0), (-1.2, -1.3));
            if sh == Sh::Xor {
                g.curve((-1.5, -1.3), (-0.8, 0.0), (-1.5, 1.3))
            }
        }
    }
    if l.p.ty == "schmitt" {
        g.line(&[-0.8, 0.25, -0.45, 0.25, -0.45, -0.25, -0.1, -0.25]);
        g.line(&[-0.62, 0.25, -0.62, -0.25, -0.45, -0.25])
    }
    let end = if bub {
        g.circle(tip + 0.2, 0.0, 0.2, Ink::None);
        tip + 0.4
    } else {
        tip
    };
    g.line(&[end, 0.0, 2.0, 0.0]);
}
fn gate(id: &str, es: &str, en: &str) -> Def {
    let (n, _, _) = gate_kind(id);
    let mut pins: Vec<(i32, i32)> = match n {
        1 => vec![(-2, 0)],
        2 => vec![(-2, -1), (-2, 1)],
        _ => vec![(-2, -1), (-2, 0), (-2, 1)],
    };
    pins.push((2, 0));
    let mut d = Def::multi(id, es, en, "U", &pins, [-2.0, -1.45, 2.0, 1.45]).logic(n);
    d.logic.as_mut().unwrap().raw = id == "schmitt";
    d.gnd_ref = true;
    d.leads = pins.iter().map(|p| vec![p.0 as f32, p.1 as f32, p.0.signum() as f32, p.1 as f32]).collect();
    d.pn = (0..n)
        .map(|k| if n == 1 { "IN".to_string() } else { "ABC"[k..k + 1].to_string() })
        .chain(["OUT".to_string()])
        .collect();
    d.draw(gate_draw)
        .label(|p| get(&p.ty).map_or(String::new(), |d| d.name.1.clone()))
        .net(|c| {
            let (n, sh, inv) = gate_kind(&c.p.ty);
            let a: Vec<String> = c.n[..n].iter().map(|x| lv(x)).collect();
            let not = |x: &String| format!("(1-{x})");
            if c.p.ty == "schmitt" {
                let o = c.n[1].clone();
                let x = c.lev.trigger(&c.n[0], &format!("(v(g_{})/{})", c.id, c.lev.vdd));
                c.gate("", &x, &o);
                return;
            }
            let x = match sh {
                Sh::Tri => a[0].clone(),
                Sh::And => a.join("*"),
                Sh::Or => format!("1-{}", a.iter().map(not).collect::<Vec<_>>().join("*")),
                Sh::Xor => format!("{0}+{1}-2*{0}*{1}", a[0], a[1]),
            };
            let o = c.n[n].clone();
            c.gate("", &if inv { format!("1-({x})") } else { x }, &o)
        })
        .info(|p, a| {
            let n = gate_kind(&p.ty).0;
            let d = get(&p.ty).unwrap();
            (0..=n)
                .map(|k| (d.pin_name(k), format!("{}  ({})", a.hl(k), fmt(a.v(k), "V"))))
                .chain([row("I salida", "Output current", fmt(-a.i(n), "A"))])
                .collect()
        })
        .scope(s_pins)
}
/// Rising-edge flip-flop: the master latch follows while the clock is low, the slave while it is high.
pub fn ff(c: &mut Net, tag: &str, d: &str, clk: &str, q: Option<&str>, qn: Option<&str>, rst: Option<&str>) {
    c.model(".model swh sw(vt=3 vh=0.1 ron=100 roff=1e12)");
    c.model(".model swl sw(vt=-2 vh=0.1 ron=100 roff=1e12)");
    let id = format!("{}{tag}", c.id);
    let cs = e(c.tau / 100.0);
    let mut v = vec![
        format!("s_{id}a {d} m_{id} 0 {clk} swl"),
        format!("c_{id}a m_{id} 0 {cs}"),
        format!("b_{id}a mb_{id} 0 v = 5*{}", lv(&format!("m_{id}"))),
        format!("s_{id}b mb_{id} s_{id} {clk} 0 swh"),
        format!("c_{id}b s_{id} 0 {cs}"),
    ];
    if let Some(r) = rst {
        c.model(".model swr sw(vt=2.5 vh=0.1 ron=1 roff=1e12)");
        v.push(format!("s_{id}r s_{id} 0 {r} 0 swr"));
        v.push(format!("s_{id}m m_{id} 0 {r} 0 swr"))
    }
    c.out.extend(v);
    let s = lv(&format!("s_{id}"));
    if let Some(q) = q {
        c.gate(&format!("{tag}q"), &s, q)
    }
    if let Some(q) = qn {
        c.gate(&format!("{tag}n"), &format!("1-{s}"), q)
    }
}
pub const SEGS: [[f32; 4]; 7] = [
    [-0.6, -1.5, 0.6, -1.5],
    [0.8, -1.3, 0.8, -0.2],
    [0.8, 0.2, 0.8, 1.3],
    [-0.6, 1.5, 0.6, 1.5],
    [-0.8, 0.2, -0.8, 1.3],
    [-0.8, -1.3, -0.8, -0.2],
    [-0.6, 0.0, 0.6, 0.0],
];
pub const HEX: [&str; 16] = [
    "abcdef", "bc", "abdeg", "abcdg", "bcfg", "acdfg", "acdefg", "abc", "abcdefg", "abcdfg", "abcefg",
    "cdefg", "adef", "bcdeg", "adefg", "aefg",
];
fn segs(g: &mut dyn Pen, b: &[f32], c: (u8, u8, u8), k: f32, dx: f32) {
    for (i, s) in SEGS.iter().enumerate() {
        let v = b.get(i).copied().unwrap_or(0.0);
        g.set(
            if v > 0.02 {
                Ink::Rgba(c.0, c.1, c.2, (76.0 + 179.0 * v) as u8)
            } else {
                Ink::Rgba(128, 128, 128, 45)
            },
            2.6 * k,
        );
        g.line(&[s[0] * k + dx, s[1] * k, s[2] * k + dx, s[3] * k])
    }
    g.norm()
}
pub(super) fn bits(a: &At, from: usize, n: usize) -> usize {
    (0..n).filter(|k| a.high(from + k)).map(|k| 1 << k).sum()
}
pub(super) fn window(x: &str, d: usize) -> String {
    format!("0.5*(tanh((v({x})-{})*14)-tanh((v({x})-{})*14))", d as f64 - 0.5, d as f64 + 0.5)
}
pub(super) fn weigh(c: &mut Net, name: &str, pins: &[(usize, u32)]) {
    let x = pins.iter().map(|(k, w)| format!("{w}*{}", lv(&c.n[*k]))).collect::<Vec<_>>().join("+");
    let s = format!("b_{0}{name} {name}_{0} 0 v = {x}", c.id);
    c.l(s)
}
pub fn defs() -> Vec<Def> {
    let mut v = vec![
        Def::multi("logicin", "Entrada lógica", "Logic input", "IN", &[(2, 0)], [-1.1, -1.0, 2.0, 1.0])
            .leads(&[&[2.0, 0.0, 1.0, 0.0]])
            .par("on", "Nivel", "Level", PK::Toggle(("1", "1"), ("0", "0")), false)
            .par("name", "Etiqueta", "Label", PK::Text(10), "")
            .supply("Voltaje del 1", "Voltage of a 1")
            .label(|p| p.s("name"))
            .with(|d| {
                d.gnd_ref = true;
                d.toggle = Some("on");
                d.live = &["on"];
                d.vsrc = Some((0, usize::MAX))
            })
            .draw(|g, l| io_box(g, l.p.b("on"), if l.p.b("on") { "1" } else { "0" }))
            .net(|c| {
                let s = format!("v_{} {} 0 {}", c.id, c.n[0], c.follow("on", |x| x * c.lev.vdd));
                c.l(s)
            })
            .info(|p, a| {
                vec![
                    row("Nivel", "Level", if p.b("on") { "1" } else { "0" }),
                    row("Voltaje", "Voltage", fmt(a.v(0), "V")),
                    row("Corriente", "Current out", fmt(-a.i(0), "A")),
                ]
            })
            .scope(|_| vec![tr("Voltaje", "Voltage", "V", Sig::V(0))]),
        Def::multi("clock", "Reloj", "Clock", "CLK", &[(2, 0)], [-1.1, -1.0, 2.0, 1.0])
            .leads(&[&[2.0, 0.0, 1.0, 0.0]])
            .num("f", "Frecuencia", "Frequency", "Hz", "100")
            .supply("Voltaje del 1", "Voltage of a 1")
            .label(|p| fmt(p.n("f"), "Hz"))
            .with(|d| {
                d.gnd_ref = true;
                d.freq = Some(|p| p.q("f", 1e-3));
                d.cycles = 4.0;
                d.vsrc = Some((0, usize::MAX))
            })
            .draw(|g, _| {
                io_box(g, false, "");
                g.line(&[-0.6, 0.35, -0.3, 0.35, -0.3, -0.35, 0.1, -0.35, 0.1, 0.35, 0.5, 0.35, 0.5, -0.35])
            })
            .net(|c| {
                let per = 1.0 / c.p.q("f", 1e-3);
                let tr = c.tau.min(per / 100.0);
                let s = format!(
                    "v_{} {} 0 pulse(0 {} {} {} {} {} {})",
                    c.id,
                    c.n[0],
                    c.lev.vdd,
                    e(per / 2.0),
                    e(tr),
                    e(tr),
                    e(per / 2.0 - tr),
                    e(per)
                );
                c.l(s)
            })
            .info(|p, a| {
                vec![row("Nivel", "Level", a.hl(0)), row("Periodo", "Period", fmt(1.0 / p.q("f", 1e-3), "s"))]
            })
            .scope(|_| vec![tr("Voltaje", "Voltage", "V", Sig::V(0))]),
        chip(
            "hexin",
            "Entrada hexadecimal",
            "Hex input",
            &[(3, -3, "1"), (3, -1, "2"), (3, 1, "4"), (3, 3, "8")],
            [-2.0, -3.8, 2.0, 3.8],
        )
        .par("val", "Valor (0–15)", "Value (0–15)", PK::Range(0.0, 15.0), 5)
        .supply("Voltaje del 1", "Voltage of a 1")
        .with(|d| d.live = &["val"])
        .draw(|g, l| segs(g, &hexb(l.p.n("val") as usize), (120, 200, 180), 1.4, -0.3))
        .net(|c| {
            for k in 0..4 {
                let s = format!(
                    "v_{}x{k} {} 0 {}",
                    c.id,
                    c.n[k],
                    c.follow("val", |x| if (x.round() as i64 >> k) & 1 == 1 { c.lev.vdd } else { 0.0 })
                );
                c.l(s)
            }
        }),
        Def::multi("probe", "Sonda lógica", "Logic probe", "P", &[(-2, 0)], [-2.0, -1.0, 1.0, 1.0])
            .leads(&[&[-2.0, 0.0, -0.85, 0.0]])
            .par("name", "Etiqueta", "Label", PK::Text(10), "")
            .supply("Voltaje del 1", "Voltage of a 1")
            .label(|p| p.s("name"))
            .with(|d| d.gnd_ref = true)
            .draw(|g, l| {
                let on = l.hi(0);
                if on {
                    g.glow(0.0, 0.0, 1.8, (80, 200, 170), 0.7)
                }
                g.line(&[-2.0, 0.0, -0.85, 0.0]);
                g.circle(0.0, 0.0, 0.85, if on { Ink::Accent } else { Ink::Panel });
                if on {
                    g.set(Ink::Panel, 1.0)
                }
                g.text(
                    if l.at.is_none() {
                        "?"
                    } else if on {
                        "1"
                    } else {
                        "0"
                    },
                    0.0,
                    0.0,
                    15.0,
                )
            })
            .net(|c| {
                let s = format!("r_{} {} 0 10meg", c.id, c.n[0]);
                c.l(s)
            })
            .info(|_, a| vec![row("Lee", "Reads", a.hl(0)), row("Voltaje", "Voltage", fmt(a.v(0), "V"))])
            .scope(|_| vec![tr("Voltaje", "Voltage", "V", Sig::V(0))]),
        chip(
            "dff",
            "Flip-flop D",
            "D flip-flop",
            &[(-2, -1, "D"), (-2, 1, ">CK"), (2, -1, "Q"), (2, 1, "Q̄")],
            [-1.2, -1.8, 1.2, 1.8],
        )
        .logic(2)
        .net(|c| {
            let n = c.n.clone();
            ff(c, "", &n[0], &n[1], Some(&n[2]), Some(&n[3]), None)
        }),
        chip(
            "tff",
            "Flip-flop T",
            "T flip-flop",
            &[(-2, -1, "T"), (-2, 1, ">CK"), (2, -1, "Q"), (2, 1, "Q̄")],
            [-1.2, -1.8, 1.2, 1.8],
        )
        .logic(2)
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let (s, x) = (lv(&format!("s_{id}")), lv(&n[0]));
            c.l(format!("b_{id}d d_{id} 0 v = 5*({s}+{x}-2*{s}*{x})"));
            ff(c, "", &format!("d_{id}"), &n[1], Some(&n[2]), Some(&n[3]), None)
        }),
        chip(
            "jkff",
            "Flip-flop JK",
            "JK flip-flop",
            &[(-2, -1, "J"), (-2, 0, ">CK"), (-2, 1, "K"), (2, -1, "Q"), (2, 1, "Q̄")],
            [-1.2, -1.8, 1.2, 1.8],
        )
        .logic(3)
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let s = lv(&format!("s_{id}"));
            c.l(format!("b_{id}d d_{id} 0 v = 5*({}*(1-{s})+(1-{})*{s})", lv(&n[0]), lv(&n[2])));
            ff(c, "", &format!("d_{id}"), &n[1], Some(&n[3]), Some(&n[4]), None)
        }),
        chip(
            "srlatch",
            "Latch SR",
            "SR latch",
            &[(-2, -1, "S"), (-2, 1, "R"), (2, -1, "Q"), (2, 1, "Q̄")],
            [-1.2, -1.8, 1.2, 1.8],
        )
        .logic(2)
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let q = lv(&format!("q_{id}"));
            let tau = c.tau;
            let s = [
                format!("b_{id}x x_{id} 0 v = 5*({s}+(1-{s})*{q})*(1-{r})", s = lv(&n[0]), r = lv(&n[1])),
                format!("r_{id}x x_{id} q_{id} 50"),
                format!("c_{id}x q_{id} 0 {}", e(tau / 50.0)),
            ];
            c.out.extend(s);
            c.gate("q", &q, &n[2]);
            c.gate("n", &format!("1-{q}"), &n[3])
        }),
        chip(
            "counter4",
            "Contador 4 bits",
            "4-bit counter",
            &[(-3, -1, ">CK"), (-3, 1, "RST"), (3, -3, "Q0"), (3, -1, "Q1"), (3, 1, "Q2"), (3, 3, "Q3")],
            [-2.0, -3.8, 2.0, 3.8],
        )
        .logic(2)
        .draw(|g, l| g.text(&l.at.map_or("0–15".into(), |a| bits(a, 2, 4).to_string()), 0.0, 2.9, 12.0))
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let s = |k: usize| lv(&format!("s_{id}x{k}"));
            let carry =
                ["1".to_string(), s(0), format!("{}*{}", s(0), s(1)), format!("{}*{}*{}", s(0), s(1), s(2))];
            for k in 0..4 {
                let (a, q) = (s(k), &carry[k]);
                let x = if k == 0 { format!("1-{a}") } else { format!("{a}+{q}-2*{a}*{q}") };
                c.l(format!("b_{id}d{k} d_{id}x{k} 0 v = 5*({x})"));
                ff(c, &format!("x{k}"), &format!("d_{id}x{k}"), &n[0], Some(&n[2 + k]), None, Some(&n[1]))
            }
        })
        .info(|_, a| {
            let v = bits(a, 2, 4);
            vec![
                row("Cuenta", "Count", format!("{v}  ({v:04b})")),
                row("Reloj", "Clock", a.hl(0)),
                row("Reset", "Reset", a.hl(1)),
            ]
        }),
        Def::dip(
            "hc595",
            "74HC595 (registro)",
            "74HC595 (shift register)",
            &["QB", "QC", "QD", "QE", "QF", "QG", "QH", "GND"],
            &["VCC", "QA", "SER", "OE", "RCLK", "SRCLK", "SRCLR", "QH'"],
            3,
        )
        // it has supply pins, so its levels come from them. Its inputs switch at 1.6 V, below what an HC does at 5 V:
        // a 3.3 V chip drives it with room to spare, and the review says when that is out of the data sheet
        .with(|d| {
            d.gnd_ref = true;
            d.logic = Some(levels::Logic { ins: vec![10, 11, 12, 13, 14], rails: Some((8, 7)), raw: true })
        })
        .label(|_| "74HC595".into())
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let sup = format!("(0.5+0.5*tanh((v({})-v({})-2)*4))", n[8], n[7]);
            let high = format!("(v({})-v({}))", n[8], n[7]);
            c.l(format!("b_{id}clr clr_{id} 0 v = 5*(1-(0.5+0.5*tanh((v({})-1.6)*8)))", n[14]));
            c.l(format!("r_{id}clr {} {} 100k", n[14], n[8]));
            for (t, k) in [("ck", 13usize), ("rk", 12), ("sd", 10)] {
                c.l(format!("b_{id}{t} {t}_{id} 0 v = 5*(0.5+0.5*tanh((v({})-1.6)*8))", n[k]))
            }
            for k in 0..8 {
                let d = if k == 0 { format!("sd_{id}") } else { format!("dl_{id}x{k}") };
                if k > 0 {
                    c.l(format!("b_{id}w{k} dl_{id}x{k} 0 v = 5*{}", lv(&format!("s_{id}x{}", k - 1))))
                }
                ff(c, &format!("x{k}"), &d, &format!("ck_{id}"), None, None, Some(&format!("clr_{id}")));
                c.l(format!("b_{id}v{k} dr_{id}x{k} 0 v = 5*{}", lv(&format!("s_{id}x{k}"))));
                ff(c, &format!("y{k}"), &format!("dr_{id}x{k}"), &format!("rk_{id}"), None, None, None);
                let o = if k == 0 { &n[9] } else { &n[k - 1] };
                c.push_pull(
                    &format!("o{k}"),
                    &format!("{}*{sup}*(1-{})", lv(&format!("s_{id}y{k}")), lv(&n[11])),
                    o,
                    &high,
                )
            }
            c.push_pull("ov", &lv(&format!("s_{id}x7")), &n[15], &high)
        }),
        chip(
            "mux2",
            "Multiplexor 2:1",
            "Multiplexer 2:1",
            &[(-2, -1, "0"), (-2, 1, "1"), (0, 2, "S"), (2, 0, "Y")],
            [-1.0, -1.7, 1.0, 1.4],
        )
        .logic(3)
        .net(|c| {
            let n = c.n.clone();
            let s = lv(&n[2]);
            c.gate("", &format!("{}*(1-{s})+{}*{s}", lv(&n[0]), lv(&n[1])), &n[3])
        }),
        chip(
            "adder4",
            "Sumador 4 bits",
            "4-bit adder",
            &[
                (-3, -5, "A0"),
                (-3, -4, "A1"),
                (-3, -3, "A2"),
                (-3, -2, "A3"),
                (-3, 0, "B0"),
                (-3, 1, "B1"),
                (-3, 2, "B2"),
                (-3, 3, "B3"),
                (-3, 5, "CI"),
                (3, -3, "S0"),
                (3, -2, "S1"),
                (3, -1, "S2"),
                (3, 0, "S3"),
                (3, 3, "CO"),
            ],
            [-2.0, -5.6, 2.0, 5.6],
        )
        .logic(9)
        .draw(|g, _| g.text("Σ", 0.4, 1.4, 18.0))
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            weigh(c, "x4", &[(0, 1), (1, 2), (2, 4), (3, 8), (4, 1), (5, 2), (6, 4), (7, 8), (8, 1)]);
            for (j, k) in (0..5).rev().enumerate() {
                let w = 1 << k;
                let x = format!("(0.5+0.5*tanh((v(x{k}_{id})-{})*10))", w as f64 - 0.5);
                if k > 0 {
                    c.l(format!("b_{id}m{k} x{}_{id} 0 v = v(x{k}_{id})-{w}*{x}", k - 1))
                }
                c.gate(&format!("s{j}"), &x, &n[if k == 4 { 13 } else { 9 + k }])
            }
        }),
        chip(
            "dec38",
            "Decodificador 3 a 8",
            "3-to-8 decoder",
            &[
                (-3, -2, "A"),
                (-3, 0, "B"),
                (-3, 2, "C"),
                (3, -4, "Y0"),
                (3, -3, "Y1"),
                (3, -2, "Y2"),
                (3, -1, "Y3"),
                (3, 0, "Y4"),
                (3, 1, "Y5"),
                (3, 2, "Y6"),
                (3, 3, "Y7"),
            ],
            [-2.0, -4.6, 2.0, 3.6],
        )
        .logic(3)
        .net(|c| {
            let n = c.n.clone();
            let x = format!("x_{}", c.id);
            weigh(c, "x", &[(0, 1), (1, 2), (2, 4)]);
            for k in 0..8 {
                c.gate(&format!("y{k}"), &window(&x, k), &n[3 + k])
            }
        }),
        chip(
            "bcd7",
            "BCD a 7 segmentos",
            "BCD to 7-segment",
            &[
                (-3, -3, "A"),
                (-3, -1, "B"),
                (-3, 1, "C"),
                (-3, 3, "D"),
                (3, -3, "a"),
                (3, -2, "b"),
                (3, -1, "c"),
                (3, 0, "d"),
                (3, 1, "e"),
                (3, 2, "f"),
                (3, 3, "g"),
            ],
            [-2.0, -3.8, 2.0, 3.8],
        )
        .logic(4)
        .net(|c| {
            let n = c.n.clone();
            let x = format!("x_{}", c.id);
            weigh(c, "x", &[(0, 1), (1, 2), (2, 4), (3, 8)]);
            for k in 0..7 {
                let ch = (b'a' + k as u8) as char;
                let on: Vec<String> =
                    (0..10).filter(|d| HEX[*d].contains(ch)).map(|d| window(&x, d)).collect();
                c.gate(&format!("s{k}"), &on.join("+"), &n[4 + k])
            }
        }),
        chip(
            "dac4",
            "DAC 4 bits",
            "4-bit DAC",
            &[(-3, -3, "D0"), (-3, -1, "D1"), (-3, 1, "D2"), (-3, 3, "D3"), (3, 0, "OUT")],
            [-2.0, -3.8, 2.0, 3.8],
        )
        .logic(4)
        .num("vref", "V de referencia", "Reference V", "V", "5")
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            weigh(c, "x", &[(0, 1), (1, 2), (2, 4), (3, 8)]);
            let r = c.p.n("vref");
            c.l(format!("b_{id}o o_{id} 0 v = v(x_{id})*{}", r / 16.0));
            c.l(format!("r_{id}o o_{id} {} 100", n[4]))
        }),
        chip(
            "hexdisp",
            "Display hexadecimal",
            "Hex display",
            &[(-3, -3, "1"), (-3, -1, "2"), (-3, 1, "4"), (-3, 3, "8")],
            [-2.0, -3.8, 2.0, 3.8],
        )
        .with(|d| d.pre = "DS")
        .supply("Voltaje del 1", "Voltage of a 1")
        .draw(|g, l| segs(g, &l.at.map_or(vec![], |a| hexb(bits(a, 0, 4))), (60, 200, 160), 1.5, 0.25))
        .net(|c| {
            for k in 0..4 {
                let s = format!("r_{}b{k} {} 0 10meg", c.id, c.n[k]);
                c.l(s)
            }
        })
        .info(|_, a| {
            let v = bits(a, 0, 4);
            vec![row("Muestra", "Shows", format!("{v:X}  ({v})")), row("Bits", "Bits", format!("{v:04b}"))]
        }),
        Def::chip(
            "seg7",
            "Display 7 segmentos",
            "7-segment display",
            "DS",
            &[
                (-3, -3, "a"),
                (-3, -1, "b"),
                (-3, 1, "c"),
                (-3, 3, "d"),
                (3, -3, "e"),
                (3, -1, "f"),
                (3, 1, "g"),
                (3, 3, "K"),
            ],
            [-2.0, -3.8, 2.0, 3.8],
        )
        .label(|_| t("cátodo común", "common cathode").into())
        .draw(|g, l| {
            segs(
                g,
                &l.at.map_or(vec![], |a| {
                    (0..7).map(|k| (a.ia(k, 0.02) / 0.015).clamp(0.0, 1.0) as f32).collect()
                }),
                (255, 59, 48),
                1.25,
                0.0,
            )
        })
        .net(|c| {
            c.model(super::semis::led_model("red"));
            for k in 0..7 {
                let s = format!("d_{}s{k} {} {} led_red", c.id, c.n[k], c.n[7]);
                c.l(s)
            }
        })
        .info(|_, a| {
            (0..7)
                .map(|k| {
                    (format!("{} {}", t("Segmento", "Segment"), (b'a' + k as u8) as char), fmt(a.i(k), "A"))
                })
                .collect()
        })
        .scope(|_| vec![tr("I segmento a", "Segment a current", "A", Sig::I(0))]),
    ];
    for (id, es, en) in [
        ("buf", "BUFFER", "BUF"),
        ("not", "NOT", "NOT"),
        ("and", "AND", "AND"),
        ("or", "OR", "OR"),
        ("nand", "NAND", "NAND"),
        ("nor", "NOR", "NOR"),
        ("xor", "XOR", "XOR"),
        ("xnor", "XNOR", "XNOR"),
        ("and3", "AND de 3", "AND3"),
        ("or3", "OR de 3", "OR3"),
        ("nand3", "NAND de 3", "NAND3"),
        ("schmitt", "Schmitt trigger", "SCHMITT"),
    ] {
        v.push(gate(id, es, en))
    }
    v
}
fn hexb(v: usize) -> Vec<f32> {
    (0..7).map(|k| HEX[v & 15].contains((b'a' + k as u8) as char) as u8 as f32).collect()
}
