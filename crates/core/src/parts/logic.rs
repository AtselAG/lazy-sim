//! MSI blocks and the pieces of a small computer: selectors, comparator, ALU, registers, RAM, ROM and bus driver.
//! Words travel inside a part as one node worth 0..15 (see `weigh`); `split` turns it back into bits.
use super::{
    digital::{bits, chip, ff, weigh, window},
    *,
};
/// Bits (least significant first) of the whole number at node `{name}{n-1}_{id}`, by successive subtraction.
fn split(c: &mut Net, name: &str, n: usize) -> Vec<String> {
    let id = c.id.clone();
    let bit = |k: usize| format!("(0.5+0.5*tanh((v({name}{k}_{id})-{})*10))", (1u32 << k) as f64 - 0.5);
    for k in (1..n).rev() {
        c.l(format!(
            "b_{id}{name}{} {name}{}_{id} 0 v = v({name}{k}_{id})-{}*{}",
            k - 1,
            k - 1,
            1 << k,
            bit(k)
        ))
    }
    (0..n).map(bit).collect()
}
fn node(c: &mut Net, name: &str, x: &str) {
    let s = format!("b_{0}{name} {name}_{0} 0 v = {x}", c.id);
    c.l(s)
}
fn nib(c: &mut Net, name: &str, from: usize) {
    weigh(c, name, &[(from, 1), (from + 1, 2), (from + 2, 4), (from + 3, 8)])
}
/// The value a part holds, large, or a hint of its range before the first run.
fn big(g: &mut dyn Pen, l: &Look, idle: &str, y: f32, f: impl Fn(&At) -> String) {
    g.text(&l.at.map_or(idle.into(), f), 0.0, y, 13.0)
}
fn word(v: usize) -> String {
    format!("{v:X}  ({v:04b} = {v})")
}
/// Light up the path between the selected pin and the common one.
fn path(g: &mut dyn Pen, a: (f32, f32), b: (f32, f32)) {
    g.set(Ink::Accent, 1.6);
    g.line(&[a.0, a.1, a.0.signum() * 0.5, a.1, b.0.signum() * 0.5, b.1, b.0, b.1]);
    g.norm()
}
pub const OPS: [(L2, &str); 8] = [
    (("SUMA", "ADD"), "A + B"),
    (("RESTA", "SUB"), "A − B"),
    (("AND", "AND"), "A · B"),
    (("OR", "OR"), "A | B"),
    (("XOR", "XOR"), "A ⊕ B"),
    (("NOT A", "NOT A"), "A'"),
    (("A << 1", "A << 1"), "2·A"),
    (("PASA B", "PASS B"), "B"),
];
/// Memory contents typed as hexadecimal: words of `dig` digits, together or separated. False when something does not fit.
pub fn contents(s: &str, dig: usize) -> ([u32; 16], bool) {
    let mut o = [0; 16];
    let (mut n, mut ok) = (0, true);
    for w in s.split(|c: char| c.is_whitespace() || ",;-_".contains(c)) {
        let w: Vec<char> = w.strip_prefix("0x").or(w.strip_prefix("0X")).unwrap_or(w).chars().collect();
        for d in w.chunks(dig) {
            ok &= n < 16 && d.iter().all(|c| c.is_ascii_hexdigit()) && (d.len() == dig || w.len() < dig);
            if n < 16 {
                o[n] = d.iter().fold(0, |a, c| a * 16 + c.to_digit(16).unwrap_or(0))
            }
            n += 1
        }
    }
    (o, ok)
}
fn bad_text(p: &Part, dig: usize) -> Vec<Fault> {
    if contents(&p.s("data"), dig).1 {
        vec![]
    } else {
        vec![Fault {
            text: format!(
                "{} {dig} {}",
                t("el contenido debe ser de hasta 16 palabras de", "the contents must be up to 16 words of"),
                t(
                    "dígito(s) hexadecimal(es); lo que no se entiende vale 0",
                    "hexadecimal digit(s); anything else counts as 0"
                )
            ),
            hurt: false,
        }]
    }
}
pub fn defs() -> Vec<Def> {
    vec![
        chip(
            "mux4",
            "Multiplexor 4:1",
            "Multiplexer 4:1",
            &[
                (-3, -3, "0"),
                (-3, -1, "1"),
                (-3, 1, "2"),
                (-3, 3, "3"),
                (-1, 5, "S1"),
                (1, 5, "S0"),
                (3, 0, "Y"),
            ],
            [-2.0, -3.8, 2.0, 4.2],
        )
        .logic(6)
        .draw(|g, l| {
            if let Some(a) = l.at {
                let k = bits(a, 5, 1) + 2 * bits(a, 4, 1);
                path(g, (-1.4, -3.0 + 2.0 * k as f32), (1.4, 0.0))
            }
        })
        .net(|c| {
            let n = c.n.clone();
            let (s1, s0) = (lv(&n[4]), lv(&n[5]));
            c.gate(
                "",
                &format!(
                    "(1-{s1})*({}*(1-{s0})+{}*{s0})+{s1}*({}*(1-{s0})+{}*{s0})",
                    lv(&n[0]),
                    lv(&n[1]),
                    lv(&n[2]),
                    lv(&n[3])
                ),
                &n[6],
            )
        })
        .info(|_, a| {
            let k = bits(a, 5, 1) + 2 * bits(a, 4, 1);
            vec![
                row("Selección", "Selected", format!("{k}  ({k:02b})")),
                row("Salida Y", "Output Y", a.hl(6)),
            ]
        }),
        chip(
            "demux4",
            "Demux 1:4 / deco 2 a 4",
            "Demux 1:4 / 2-to-4 decoder",
            &[
                (-3, 0, "E"),
                (-1, 5, "S1"),
                (1, 5, "S0"),
                (3, -3, "Y0"),
                (3, -1, "Y1"),
                (3, 1, "Y2"),
                (3, 3, "Y3"),
            ],
            [-2.0, -3.8, 2.0, 4.2],
        )
        .logic(3)
        .draw(|g, l| {
            if let Some(a) = l.at {
                let k = bits(a, 2, 1) + 2 * bits(a, 1, 1);
                path(g, (-1.4, 0.0), (1.2, -3.0 + 2.0 * k as f32))
            }
        })
        .net(|c| {
            let n = c.n.clone();
            let (en, s1, s0) = (lv(&n[0]), lv(&n[1]), lv(&n[2]));
            for k in 0..4 {
                let f = |s: &str, on: bool| if on { s.to_string() } else { format!("(1-{s})") };
                c.gate(
                    &format!("y{k}"),
                    &format!("{en}*{}*{}", f(&s1, k & 2 > 0), f(&s0, k & 1 > 0)),
                    &n[3 + k],
                )
            }
        })
        .info(|_, a| {
            let k = bits(a, 2, 1) + 2 * bits(a, 1, 1);
            vec![
                row("Dato / habilitar", "Data / enable", a.hl(0)),
                row("Salida elegida", "Selected output", format!("Y{k}  ({k:02b})")),
            ]
        }),
        chip(
            "cmp4",
            "Comparador 4 bits",
            "4-bit comparator",
            &[
                (-3, -4, "A0"),
                (-3, -3, "A1"),
                (-3, -2, "A2"),
                (-3, -1, "A3"),
                (-3, 1, "B0"),
                (-3, 2, "B1"),
                (-3, 3, "B2"),
                (-3, 4, "B3"),
                (3, -2, "A>B"),
                (3, 0, "A=B"),
                (3, 2, "A<B"),
            ],
            [-2.0, -4.6, 2.0, 4.6],
        )
        .logic(8)
        .draw(|g, l| {
            if let Some(a) = l.at {
                let (x, y) = (bits(a, 0, 4), bits(a, 4, 4));
                g.text(
                    &format!(
                        "{x} {} {y}",
                        if x > y {
                            ">"
                        } else if x < y {
                            "<"
                        } else {
                            "="
                        }
                    ),
                    0.0,
                    -3.6,
                    10.0,
                )
            }
        })
        .net(|c| {
            let n = c.n.clone();
            nib(c, "a", 0);
            nib(c, "b", 4);
            let d = format!("d_{}", c.id);
            node(c, "d", &format!("v(a_{0})-v(b_{0})", c.id.clone()));
            let gt = |s: &str| format!("(0.5+0.5*tanh(({s}v({d})-0.5)*10))");
            c.gate("g", &gt(""), &n[8]);
            c.gate("e", &window(&d, 0), &n[9]);
            c.gate("l", &gt("-"), &n[10])
        })
        .info(|_, a| {
            let (x, y) = (bits(a, 0, 4), bits(a, 4, 4));
            vec![
                row("A", "A", word(x)),
                row("B", "B", word(y)),
                row(
                    "Resultado",
                    "Result",
                    format!(
                        "A {} B",
                        if x > y {
                            ">"
                        } else if x < y {
                            "<"
                        } else {
                            "="
                        }
                    ),
                ),
            ]
        }),
        // the bitwise operations come from N = sum of w·a·b: OR = A+B-N, XOR = A+B-2N
        chip(
            "alu4",
            "ALU 4 bits",
            "4-bit ALU",
            &[
                (-4, -5, "A0"),
                (-4, -4, "A1"),
                (-4, -3, "A2"),
                (-4, -2, "A3"),
                (-4, 0, "B0"),
                (-4, 1, "B1"),
                (-4, 2, "B2"),
                (-4, 3, "B3"),
                (-2, 6, "OP2"),
                (0, 6, "OP1"),
                (2, 6, "OP0"),
                (4, -5, "F0"),
                (4, -4, "F1"),
                (4, -3, "F2"),
                (4, -2, "F3"),
                (4, 1, "C"),
                (4, 3, "Z"),
            ],
            [-3.0, -5.6, 3.0, 5.0],
        )
        .logic(11)
        .draw(|g, l| match l.at {
            None => g.text("ALU", 0.0, 0.0, 15.0),
            Some(a) => {
                let o = OPS[op(a)];
                g.text(t(o.0 .0, o.0 .1), 0.0, -1.2, 13.0);
                g.text(&format!("F = {}", o.1), 0.0, 0.4, 9.0);
                g.text(&format!("{:X}", bits(a, 11, 4)), 0.0, 2.0, 15.0)
            }
        })
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            nib(c, "a", 0);
            nib(c, "b", 4);
            weigh(c, "o", &[(10, 1), (9, 2), (8, 4)]);
            let and = (0..4)
                .map(|k| format!("{}*{}*{}", 1 << k, lv(&n[k]), lv(&n[4 + k])))
                .collect::<Vec<_>>()
                .join("+");
            node(c, "n", &and);
            let (a, b, m, o) =
                (format!("v(a_{id})"), format!("v(b_{id})"), format!("v(n_{id})"), format!("o_{id}"));
            let f = [
                format!("{a}+{b}"),
                format!("{a}+16-{b}"),
                m.clone(),
                format!("{a}+{b}-{m}"),
                format!("{a}+{b}-2*{m}"),
                format!("15-{a}"),
                format!("2*{a}"),
                b.clone(),
            ];
            let sum = f
                .iter()
                .enumerate()
                .map(|(k, x)| format!("{}*({x})", window(&o, k)))
                .collect::<Vec<_>>()
                .join("+");
            node(c, "x4", &sum);
            let q = split(c, "x", 5);
            for k in 0..4 {
                c.gate(&format!("f{k}"), &q[k], &n[11 + k])
            }
            c.gate("c", &q[4], &n[15]);
            c.gate("z", &format!("0.5-0.5*tanh((v(x3_{id})-0.5)*10)"), &n[16])
        })
        .info(|_, a| {
            let o = OPS[op(a)];
            let c = a.hl(15);
            vec![
                row("Operación", "Operation", format!("{:03b}  {}  F = {}", op(a), t(o.0 .0, o.0 .1), o.1)),
                row("A", "A", word(bits(a, 0, 4))),
                row("B", "B", word(bits(a, 4, 4))),
                row("F", "F", word(bits(a, 11, 4))),
                row(
                    "Acarreo C",
                    "Carry C",
                    if op(a) == 1 {
                        format!(
                            "{c}  ({})",
                            if c == "1" {
                                t("A ≥ B, no pide prestado", "A ≥ B, no borrow")
                            } else {
                                t("A < B, pide prestado", "A < B, borrow")
                            }
                        )
                    } else {
                        c.into()
                    },
                ),
                row("Cero Z", "Zero Z", a.hl(16)),
            ]
        }),
        chip(
            "reg4",
            "Registro 4 bits",
            "4-bit register",
            &[
                (-3, -4, "D0"),
                (-3, -3, "D1"),
                (-3, -2, "D2"),
                (-3, -1, "D3"),
                (-3, 1, "LD"),
                (-3, 2, ">CK"),
                (-3, 3, "RST"),
                (3, -4, "Q0"),
                (3, -3, "Q1"),
                (3, -2, "Q2"),
                (3, -1, "Q3"),
            ],
            [-2.0, -4.6, 2.0, 3.6],
        )
        .logic(7)
        .draw(|g, l| big(g, l, "REG", 0.9, |a| format!("{:X}", bits(a, 7, 4))))
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let ld = lv(&n[4]);
            for k in 0..4 {
                node(
                    c,
                    &format!("d{k}"),
                    &format!("5*({ld}*{}+(1-{ld})*{})", lv(&n[k]), lv(&format!("s_{id}x{k}"))),
                );
                ff(c, &format!("x{k}"), &format!("d{k}_{id}"), &n[5], Some(&n[7 + k]), None, Some(&n[6]))
            }
        })
        .info(|_, a| {
            vec![
                row("Guarda", "Holds", word(bits(a, 7, 4))),
                row("Entrada D", "Input D", word(bits(a, 0, 4))),
                row(
                    "Próximo flanco",
                    "Next clock edge",
                    if a.high(6) {
                        t("en reset", "in reset")
                    } else if a.high(4) {
                        t("carga D", "loads D")
                    } else {
                        t("conserva", "keeps its value")
                    },
                ),
            ]
        }),
        chip(
            "shift4",
            "Registro de corrimiento",
            "Shift register",
            &[
                (-3, -3, "SI"),
                (-3, -1, ">CK"),
                (-3, 1, "RST"),
                (3, -3, "Q0"),
                (3, -1, "Q1"),
                (3, 1, "Q2"),
                (3, 3, "Q3"),
            ],
            [-2.0, -3.8, 2.0, 3.8],
        )
        .logic(3)
        .draw(|g, l| {
            big(g, l, "SI → Q", 2.0, |a| {
                let v = bits(a, 3, 4);
                (0..4).map(|k| if v >> k & 1 == 1 { "1" } else { "0" }).collect::<Vec<_>>().join("→")
            })
        })
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            for k in 0..4 {
                let d = if k == 0 {
                    n[0].clone()
                } else {
                    node(c, &format!("d{k}"), &format!("5*{}", lv(&format!("s_{id}x{}", k - 1))));
                    format!("d{k}_{id}")
                };
                ff(c, &format!("x{k}"), &d, &n[1], Some(&n[3 + k]), None, Some(&n[2]))
            }
        })
        .info(|_, a| {
            vec![
                row("Q3 Q2 Q1 Q0", "Q3 Q2 Q1 Q0", format!("{:04b}", bits(a, 3, 4))),
                row("Entra después", "Next bit in", a.hl(0)),
                row("Reset", "Reset", a.hl(2)),
            ]
        }),
        // a bit toggles when every lower bit is 1 (counting up) or 0 (counting down)
        chip(
            "updown4",
            "Contador arriba/abajo",
            "Up/down counter",
            &[
                (-3, -3, "UP"),
                (-3, -1, "EN"),
                (-3, 1, ">CK"),
                (-3, 3, "RST"),
                (3, -3, "Q0"),
                (3, -1, "Q1"),
                (3, 1, "Q2"),
                (3, 3, "Q3"),
            ],
            [-2.0, -3.8, 2.0, 3.8],
        )
        .logic(4)
        .draw(|g, l| {
            big(g, l, "0–15", 0.0, |a| {
                format!(
                    "{} {}",
                    if !a.high(1) {
                        "="
                    } else if a.high(0) {
                        "↑"
                    } else {
                        "↓"
                    },
                    bits(a, 4, 4)
                )
            })
        })
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let u = lv(&n[0]);
            for k in 0..4 {
                let s = lv(&format!("s_{id}x{k}"));
                let g = if k == 0 {
                    lv(&n[1])
                } else {
                    let p = lv(&format!("s_{id}x{}", k - 1));
                    format!("v(t{}_{id})*({u}*{p}+(1-{u})*(1-{p}))", k - 1)
                };
                node(c, &format!("t{k}"), &g);
                let g = format!("v(t{k}_{id})");
                node(c, &format!("d{k}"), &format!("5*({s}+{g}-2*{s}*{g})"));
                ff(c, &format!("x{k}"), &format!("d{k}_{id}"), &n[2], Some(&n[4 + k]), None, Some(&n[3]))
            }
        })
        .info(|_, a| {
            let v = bits(a, 4, 4);
            vec![
                row("Cuenta", "Count", format!("{v}  ({v:04b})")),
                row("Sentido", "Direction", if a.high(0) { t("arriba", "up") } else { t("abajo", "down") }),
                row("Habilitado", "Enabled", a.hl(1)),
                row("Reset", "Reset", a.hl(3)),
            ]
        }),
        // one capacitor per word: address, data and WE are sampled while the clock is low, the word line closes while it is high.
        // The read decoder has a node per word: 35 % faster in ngspice than one long expression.
        chip(
            "ram16x4",
            "RAM 16×4",
            "16×4 RAM",
            &[
                (-4, -6, "A0"),
                (-4, -5, "A1"),
                (-4, -4, "A2"),
                (-4, -3, "A3"),
                (-4, -1, "D0"),
                (-4, 0, "D1"),
                (-4, 1, "D2"),
                (-4, 2, "D3"),
                (-4, 4, "WE"),
                (-4, 5, ">CK"),
                (4, -6, "Q0"),
                (4, -5, "Q1"),
                (4, -4, "Q2"),
                (4, -3, "Q3"),
            ],
            [-3.0, -6.6, 3.0, 5.6],
        )
        .logic(10)
        .par(
            "data",
            "Contenido inicial (16 hex)",
            "Initial contents (16 hex)",
            PK::Text(40),
            "0000000000000000",
        )
        .draw(|g, l| match l.at {
            None => g.text("RAM", 0.0, 0.5, 15.0),
            Some(a) => {
                g.text(&format!("[{:X}]", bits(a, 0, 4)), 0.0, -1.2, 11.0);
                g.text(&format!("{:X}", bits(a, 10, 4)), 0.0, 0.8, 18.0);
                g.text(if a.high(8) { t("ESCRIBE", "WRITE") } else { t("LEE", "READ") }, 0.0, 3.0, 9.0)
            }
        })
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let cs = e(c.tau / 100.0);
            let data = contents(&c.p.s("data"), 1).0;
            nib(c, "a", 0);
            nib(c, "d", 4);
            c.model(".model swh sw(vt=3 vh=0.1 ron=100 roff=1e12)");
            c.model(".model swl sw(vt=-2 vh=0.1 ron=100 roff=1e12)");
            for (x, y) in [("am", format!("a_{id}")), ("dm", format!("d_{id}")), ("em", n[8].clone())] {
                c.l(format!("s_{id}{x} {y} {x}_{id} 0 {} swl", n[9]));
                c.l(format!("c_{id}{x} {x}_{id} 0 {cs}"))
            }
            node(c, "db", &format!("v(dm_{id})"));
            node(c, "en", &format!("5*{}*(0.5+0.5*tanh((v({})-3.2)*8))", lv(&format!("em_{id}")), n[9]));
            for (k, w) in data.iter().enumerate() {
                let cell = format!("m{k}_{id}");
                node(c, &format!("w{k}"), &format!("v(en_{id})*{}", window(&format!("am_{id}"), k)));
                c.l(format!("s_{id}m{k} db_{id} {cell} w{k}_{id} 0 swh"));
                c.l(format!("c_{id}m{k} {cell} 0 {cs}"));
                c.l(format!(".ic v({cell})={w}"));
                node(c, &format!("r{k}"), &window(&format!("a_{id}"), k))
            }
            let read = (0..16).map(|k| format!("v(m{k}_{id})*v(r{k}_{id})")).collect::<Vec<_>>().join("+");
            node(c, "x3", &read);
            for (k, x) in split(c, "x", 4).iter().enumerate() {
                c.gate(&format!("q{k}"), x, &n[10 + k])
            }
        })
        .info(|_, a| {
            vec![
                row("Dirección", "Address", word(bits(a, 0, 4))),
                row("Palabra guardada", "Stored word", word(bits(a, 10, 4))),
                row("Entrada D", "Input D", word(bits(a, 4, 4))),
                row(
                    "Próximo flanco",
                    "Next clock edge",
                    if a.high(8) {
                        t("escribe D en la dirección", "writes D at the address")
                    } else {
                        t("no cambia nada", "changes nothing")
                    },
                ),
            ]
        })
        .check(|p, _| bad_text(p, 1)),
        chip(
            "rom16x8",
            "ROM 16×8",
            "16×8 ROM",
            &[
                (-4, -4, "A0"),
                (-4, -3, "A1"),
                (-4, -2, "A2"),
                (-4, -1, "A3"),
                (4, -4, "D0"),
                (4, -3, "D1"),
                (4, -2, "D2"),
                (4, -1, "D3"),
                (4, 0, "D4"),
                (4, 1, "D5"),
                (4, 2, "D6"),
                (4, 3, "D7"),
            ],
            [-3.0, -4.6, 3.0, 3.6],
        )
        .logic(4)
        .par(
            "data",
            "Contenido (16 bytes hex)",
            "Contents (16 hex bytes)",
            PK::Text(80),
            "3F 06 5B 4F 66 6D 7D 07 7F 6F 77 7C 39 5E 79 71",
        )
        .draw(|g, l| match l.at {
            None => g.text("ROM", 0.0, 0.0, 15.0),
            Some(a) => {
                g.text(&format!("[{:X}]", bits(a, 0, 4)), 0.0, -1.4, 11.0);
                g.text(&format!("{:02X}", bits(a, 4, 8)), 0.0, 0.6, 18.0)
            }
        })
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let data = contents(&c.p.s("data"), 2).0;
            nib(c, "a", 0);
            for (k, w) in data.iter().enumerate() {
                if *w > 0 {
                    node(c, &format!("w{k}"), &window(&format!("a_{id}"), k))
                }
            }
            for b in 0..8 {
                let on: Vec<String> =
                    (0..16).filter(|k| data[*k] >> b & 1 == 1).map(|k| format!("v(w{k}_{id})")).collect();
                c.gate(&format!("d{b}"), &if on.is_empty() { "0".into() } else { on.join("+") }, &n[4 + b])
            }
        })
        .info(|_, a| {
            let v = bits(a, 4, 8);
            vec![
                row("Dirección", "Address", word(bits(a, 0, 4))),
                row("Dato", "Data", format!("{v:02X}  ({v:08b} = {v})")),
            ]
        })
        .check(|p, _| bad_text(p, 2)),
        Def::multi(
            "tribuf",
            "Buffer de 3 estados",
            "Tri-state buffer",
            "U",
            &[(-2, 0), (0, -2), (2, 0)],
            [-2.0, -2.0, 2.0, 1.1],
        )
        .logic(2)
        .leads(&[&[-2.0, 0.0, -1.0, 0.0], &[0.0, -2.0, 0.0, -0.45], &[2.0, 0.0, 0.9, 0.0]])
        .at(0.0, 1.5)
        .label(|_| "TRI".into())
        .with(|d| {
            d.gnd_ref = true;
            d.pn = ["A", "EN", "OUT"].map(String::from).to_vec()
        })
        .draw(|g, l| {
            g.line(&[-2.0, 0.0, -1.0, 0.0]);
            g.line(&[0.0, -2.0, 0.0, -0.45]);
            g.line(&[0.9, 0.0, 2.0, 0.0]);
            g.poly(&[-1.0, -1.0, -1.0, 1.0, 0.9, 0.0], Ink::None);
            if let Some(a) = l.at {
                g.text(if l.hi(1) { a.hl(0) } else { "Z" }, -0.5, 0.0, 9.0)
            }
        })
        // the switch is a smooth conductance after the usual gate delay, so an open output leaves the bus to others
        .net(|c| {
            let n = c.n.clone();
            let id = c.id.clone();
            let (g, en) = (format!("q_{id}"), format!("en_{id}"));
            c.gate("a", &lv(&n[0]), &g);
            c.cell("e", &lv(&n[1]), &en);
            c.l(format!("b_{id}o {g} {} i = (v({g})-v({}))*(1e-12+0.02*{})", n[2], n[2], lv(&en)))
        })
        .info(|_, a| {
            vec![
                row("Entrada A", "Input A", a.hl(0)),
                row(
                    "Salida",
                    "Output",
                    if a.high(1) {
                        t("conectada", "connected")
                    } else {
                        t("alta impedancia (Z)", "high impedance (Z)")
                    },
                ),
                row("Voltaje en el bus", "Bus voltage", fmt(a.v(2), "V")),
                row("Corriente de salida", "Output current", fmt(-a.i(2), "A")),
            ]
        })
        .scope(s_pins),
    ]
}
fn op(a: &At) -> usize {
    bits(a, 10, 1) + 2 * bits(a, 9, 1) + 4 * bits(a, 8, 1)
}
