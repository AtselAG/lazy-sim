//! Example block diagrams for Signals and Systems and Control.
use crate::{
    doc::*,
    examples::{Example, B},
    parts::control::tf,
};
/// Wire through the given corner points.
fn path(b: &mut B, q: &[Pt]) {
    for w in q.windows(2) {
        b.w(w[0], w[1]);
    }
}
pub fn list() -> Vec<Example> {
    let mut v = vec![];
    let g = "control";
    let probe = |b: &mut B, x: i32, y: i32, n: &str| {
        b.p("testpoint", x, y, 0, &[("name", n)]);
    };
    let mut b = B::new("");
    b.p("cstep", 4, 8, 0, &[]);
    b.p("ctf1", 12, 8, 0, &[("k", "2"), ("tau", "0.5")]);
    probe(&mut b, 18, 8, "y");
    path(&mut b, &[(6, 8), (9, 8)]);
    path(&mut b, &[(15, 8), (18, 8)]);
    v.push(b.done(
        "cfirst",
        g,
        ("Escalón de primer orden", "En t = τ la salida va al 63.2 % de su valor final"),
        ("First-order step response", "At t = τ the output is at 63.2 % of its final value"),
    ));
    let mut b = B::new("");
    b.p("cstep", 4, 8, 0, &[]);
    b.p("ctf2", 12, 8, 0, &[("z", "0.3"), ("wn", "10")]);
    probe(&mut b, 18, 8, "y");
    path(&mut b, &[(6, 8), (9, 8)]);
    path(&mut b, &[(15, 8), (18, 8)]);
    v.push(b.done(
        "csecond",
        g,
        ("Escalón de segundo orden", "Con ζ = 0.3 se pasa 37 % y oscila; sube ζ y mira cómo se calma"),
        ("Second-order step response", "With ζ = 0.3 it overshoots 37 % and rings; raise ζ to calm it down"),
    ));
    let mut b = B::new("5");
    b.p("cstep", 4, 8, 0, &[]);
    b.p("csum", 10, 8, 0, &[]);
    b.p("cpid", 17, 8, 0, &[("kp", "3"), ("ki", "4"), ("kd", "1")]);
    b.p("ctf2", 26, 8, 0, &[("z", "0.5"), ("wn", "2")]);
    probe(&mut b, 32, 8, "y");
    path(&mut b, &[(6, 8), (8, 8)]);
    path(&mut b, &[(12, 8), (14, 8)]);
    path(&mut b, &[(20, 8), (23, 8)]);
    path(&mut b, &[(29, 8), (32, 8)]);
    path(&mut b, &[(32, 8), (32, 13), (10, 13), (10, 10)]);
    v.push(b.done(
        "cpid",
        g,
        (
            "Lazo cerrado con PID",
            "La parte integral lleva el error a cero; quita Ki y verás que ya no llega a la referencia",
        ),
        (
            "Closed loop with a PID",
            "The integral term drives the error to zero; remove Ki and it no longer reaches the reference",
        ),
    ));
    let mut b = B::new("4");
    b.p("cstep", 4, 8, 0, &[("v1", "50")]);
    b.p("csum", 10, 8, 0, &[]);
    b.p("cpid", 17, 8, 0, &[("kp", "2"), ("ki", "5"), ("hi", "24"), ("lo", "-24")]);
    b.p("csum", 24, 8, 0, &[]);
    b.p("ctf1", 31, 8, 0, &[("k", "1"), ("tau", "10m")]);
    b.p("cgain", 38, 8, 0, &[("k", "0.1")]);
    b.p("ctf1", 45, 8, 0, &[("k", "100"), ("tau", "1")]);
    b.p("cgain", 34, 13, 2, &[("k", "0.1")]);
    probe(&mut b, 52, 8, "ω");
    probe(&mut b, 35, 8, "i");
    for (p, q) in [
        ((6, 8), (8, 8)),
        ((12, 8), (14, 8)),
        ((20, 8), (22, 8)),
        ((26, 8), (28, 8)),
        ((34, 8), (35, 8)),
        ((35, 8), (36, 8)),
        ((40, 8), (42, 8)),
        ((48, 8), (52, 8)),
    ] {
        path(&mut b, &[p, q])
    }
    path(&mut b, &[(50, 8), (50, 13), (36, 13)]);
    path(&mut b, &[(32, 13), (24, 13), (24, 10)]);
    path(&mut b, &[(52, 8), (52, 17), (10, 17), (10, 10)]);
    v.push(b.done(
        "cmotor",
        g,
        (
            "Velocidad de un motor DC",
            "1/(Ls+R), Kt, 1/(Js+b) y la contraelectromotriz Ke, con un PI de ±24 V. 1 V equivale a 1 rad/s",
        ),
        (
            "DC motor speed control",
            "1/(Ls+R), Kt, 1/(Js+b) and the back EMF Ke, with a ±24 V PI. 1 V stands for 1 rad/s",
        ),
    ));
    let mut b = B::new("");
    b.p("cstep", 4, 8, 0, &[("v1", "5")]);
    b.p("resistor", 13, 8, 0, &[("r", "1k")]);
    let c = b.p("capacitor", 18, 10, 1, &[("c", "1u")]);
    probe(&mut b, 18, 8, "RC");
    b.p("ctf", 14, 16, 0, &[("num", "1"), ("den", "1m 1")]);
    probe(&mut b, 20, 16, "H");
    path(&mut b, &[(6, 8), (11, 8)]);
    path(&mut b, &[(15, 8), (18, 8)]);
    path(&mut b, &[(8, 8), (8, 16), (10, 16)]);
    path(&mut b, &[(18, 16), (20, 16)]);
    b.tie(c, "−", "GND");
    v.push(b.done(
        "crc",
        g,
        (
            "Filtro RC contra su H(s)",
            "1/(RCs+1) con RC = 1 ms da la misma curva que el circuito real; compáralos también en Bode",
        ),
        (
            "RC filter against its H(s)",
            "1/(RCs+1) with RC = 1 ms gives the same curve as the real circuit; compare them in Bode too",
        ),
    ));
    let mut b = B::new("100m");
    let s = b.p("vpulse", 4, 10, 1, &[("lo", "-1"), ("hi", "1"), ("f", "100"), ("duty", "50")]);
    b.p("ctf2", 12, 8, 0, &[("z", "0.1"), ("wn", "628.3185")]);
    probe(&mut b, 18, 8, "y");
    probe(&mut b, 6, 8, "x");
    path(&mut b, &[(4, 8), (6, 8), (9, 8)]);
    path(&mut b, &[(15, 8), (18, 8)]);
    b.tie(s, "−", "GND");
    v.push(b.done("cfourier", g, ("Fourier: cuadrada a senoidal", "El sistema resuena en 100 Hz: la fundamental (4/π) sale 5 veces mayor y las armónicas casi desaparecen. Compara ambos en Espectro"), ("Fourier: square to sine", "The system resonates at 100 Hz: the fundamental (4/π) comes out 5 times larger and the harmonics nearly vanish. Compare both in Spectrum")));
    debug_assert!(v.iter().flat_map(|e| &e.doc.comps).filter(|p| p.ty == "ctf").all(|p| tf(p).is_ok()));
    v
}
