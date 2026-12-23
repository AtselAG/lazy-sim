//! Digital design and computer organization examples. Buses are named with labels; control inputs carry their name.
use crate::examples::{Example, B};
/// Four pins named `pins` tied to `net`0..3.
fn bus(b: &mut B, i: usize, pins: [&str; 4], net: &str) {
    for (k, p) in pins.iter().enumerate() {
        b.tie(i, p, &format!("{net}{k}"));
    }
}
fn hex(b: &mut B, ty: &str, x: i32, y: i32, val: &str, net: &str) {
    let kv = [("val", val)];
    let i = b.p(ty, x, y, 0, if ty == "hexin" { &kv } else { &[] });
    bus(b, i, ["1", "2", "4", "8"], net)
}
/// A logic input or probe with its label on the wire.
fn pin(b: &mut B, ty: &str, x: i32, y: i32, net: &str, kv: &[(&str, &str)]) {
    let i = b.p(ty, x, y, 0, kv);
    b.tie(i, "1", net);
}
const Q: [&str; 4] = ["Q0", "Q1", "Q2", "Q3"];
const D: [&str; 4] = ["D0", "D1", "D2", "D3"];
const A: [&str; 4] = ["A0", "A1", "A2", "A3"];
pub fn list() -> Vec<Example> {
    let mut v = vec![];
    let mut b = B::new("10m");
    hex(&mut b, "hexin", 6, 7, "9", "A");
    hex(&mut b, "hexin", 6, 18, "4", "B");
    let u = b.p("alu4", 20, 12, 0, &[]);
    bus(&mut b, u, A, "A");
    bus(&mut b, u, ["B0", "B1", "B2", "B3"], "B");
    bus(&mut b, u, ["F0", "F1", "F2", "F3"], "F");
    hex(&mut b, "hexdisp", 34, 8, "", "F");
    for (x, n) in [(14, "OP2"), (20, "OP1"), (26, "OP0")] {
        b.p("logicin", x, 23, 3, &[("name", n)]);
    }
    b.w((18, 18), (14, 21)).w((20, 18), (20, 21)).w((22, 18), (26, 21));
    b.p("probe", 34, 15, 0, &[("name", "C")]);
    b.p("probe", 34, 19, 0, &[("name", "Z")]);
    b.w((24, 13), (32, 15)).w((24, 15), (32, 19));
    v.push(b.done("alu", "computer", ("ALU de 4 bits", "Cambia OP2 OP1 OP0: 000 suma, 001 resta, 010 AND, 011 OR, 100 XOR, 101 NOT A, 110 A<<1, 111 pasa B"), ("4-bit ALU", "Change OP2 OP1 OP0: 000 add, 001 subtract, 010 AND, 011 OR, 100 XOR, 101 NOT A, 110 A<<1, 111 pass B")));

    let mut b = B::new("40m");
    hex(&mut b, "hexin", 6, 7, "10", "D");
    for (k, (n, on)) in [("WE", "true"), ("W1", "false"), ("W0", "false"), ("R1", "false"), ("R0", "false")]
        .iter()
        .enumerate()
    {
        pin(&mut b, "logicin", 5, 15 + 4 * k as i32, n, &[("name", n), ("on", on)])
    }
    pin(&mut b, "clock", 5, 35, "CK", &[("f", "100")]);
    let x = b.p("demux4", 17, 18, 0, &[]);
    b.ties(
        x,
        &[("E", "WE"), ("S1", "W1"), ("S0", "W0"), ("Y0", "L0"), ("Y1", "L1"), ("Y2", "L2"), ("Y3", "L3")],
    );
    for r in 0..4 {
        let u = b.p("reg4", 30, 7 + 11 * r, 0, &[]);
        bus(&mut b, u, D, "D");
        b.ties(u, &[("LD", &format!("L{r}")), (">CK", "CK"), ("RST", "GND")]);
        bus(&mut b, u, Q, &format!("R{r}Q"));
    }
    for k in 0..4 {
        let m = b.p("mux4", 45, 7 + 12 * k, 0, &[]);
        for r in 0..4 {
            b.tie(m, &r.to_string(), &format!("R{r}Q{k}"));
        }
        b.ties(m, &[("S1", "R1"), ("S0", "R0"), ("Y", &format!("Y{k}"))]);
    }
    hex(&mut b, "hexdisp", 60, 14, "", "Y");
    v.push(b.done(
        "regbank",
        "computer",
        (
            "Banco de 4 registros",
            "W1 W0 elige dónde escribir, WE lo permite; R1 R0 elige cuál se lee, como en un procesador",
        ),
        (
            "Bank of 4 registers",
            "W1 W0 picks where to write, WE allows it; R1 R0 picks which one is read, as in a processor",
        ),
    ));

    let mut b = B::new("40m");
    hex(&mut b, "hexin", 6, 7, "3", "A");
    hex(&mut b, "hexin", 6, 18, "10", "D");
    b.p("logicin", 6, 26, 0, &[("name", "WE")]);
    b.p("clock", 6, 30, 0, &[("f", "100")]);
    let u = b.p("ram16x4", 20, 14, 0, &[("data", "0123456789ABCDEF")]);
    bus(&mut b, u, A, "A");
    bus(&mut b, u, D, "D");
    bus(&mut b, u, Q, "Q");
    b.w((8, 26), (16, 18)).w((8, 30), (16, 19));
    hex(&mut b, "hexdisp", 34, 10, "", "Q");
    v.push(b.done("ram", "computer", ("RAM: escribir y leer", "Con WE en 1, cada flanco de subida guarda D en la dirección A. Pon WE en 0 y recorre las direcciones para leer"), ("RAM: write and read", "With WE at 1, each rising edge stores D at address A. Set WE to 0 and step through the addresses to read")));

    // Q1 Q0: 00 green, 01 yellow, 10 and 11 red. D0 = Q0', D1 = Q1 xor Q0
    let mut b = B::new("4");
    pin(&mut b, "clock", 5, 20, "CK", &[("f", "2")]);
    let g = b.p("xor", 14, 8, 0, &[]);
    b.ties(g, &[("A", "Q1"), ("B", "Q0"), ("OUT", "D1")]);
    let f1 = b.p("dff", 26, 8, 0, &[]);
    b.ties(f1, &[("D", "D1"), (">CK", "CK"), ("Q", "Q1"), ("Q̄", "NQ1")]);
    let f0 = b.p("dff", 26, 17, 0, &[]);
    b.ties(f0, &[("D", "NQ0"), (">CK", "CK"), ("Q", "Q0"), ("Q̄", "NQ0")]);
    let ys = [7, 13, 19];
    let y = b.p("and", 40, ys[1], 0, &[]);
    b.ties(y, &[("A", "NQ1"), ("B", "Q0")]);
    let g = b.p("and", 40, ys[2], 0, &[]);
    b.ties(g, &[("A", "NQ1"), ("B", "NQ0")]);
    b.p("label", 42, ys[0], 2, &[("name", "Q1")]);
    for (y, c) in ys.iter().zip(["red", "yellow", "green"]) {
        b.p("resistor", 47, *y, 0, &[("r", "330")]);
        let l = b.p("led", 53, *y, 0, &[("color", c)]);
        b.w((42, *y), (45, *y)).w((49, *y), (51, *y));
        b.tie(l, "−", "GND");
    }
    v.push(b.done(
        "traffic",
        "digital",
        (
            "Semáforo con flip-flops",
            "Máquina de Moore: 00 verde, 01 amarillo, 10 y 11 rojo. D1 = Q1 ⊕ Q0, D0 = Q0'",
        ),
        (
            "Traffic light with flip-flops",
            "Moore machine: 00 green, 01 yellow, 10 and 11 red. D1 = Q1 ⊕ Q0, D0 = Q0'",
        ),
    ));

    let mut b = B::new("10m");
    hex(&mut b, "hexin", 6, 7, "9", "A");
    hex(&mut b, "hexin", 6, 18, "4", "B");
    pin(&mut b, "logicin", 5, 26, "M", &[("name", "M")]);
    for k in 0..4 {
        let g = b.p("xor", 20, 6 + 5 * k, 0, &[]);
        b.ties(g, &[("A", &format!("B{k}")), ("B", "M"), ("OUT", &format!("X{k}"))]);
    }
    let u = b.p("adder4", 34, 13, 0, &[]);
    bus(&mut b, u, A, "A");
    bus(&mut b, u, ["B0", "B1", "B2", "B3"], "X");
    bus(&mut b, u, ["S0", "S1", "S2", "S3"], "S");
    b.tie(u, "CI", "M");
    b.p("probe", 48, 20, 0, &[("name", "CO")]);
    b.w((37, 16), (46, 20));
    hex(&mut b, "hexdisp", 48, 11, "", "S");
    v.push(b.done(
        "addsub",
        "computer",
        (
            "Sumador y restador",
            "M = 0 suma. M = 1 invierte B y mete un 1 de acarreo: A + B' + 1 = A − B en complemento a 2",
        ),
        (
            "Adder and subtractor",
            "M = 0 adds. M = 1 inverts B and carries in a 1: A + B' + 1 = A − B in two's complement",
        ),
    ));
    v
}
