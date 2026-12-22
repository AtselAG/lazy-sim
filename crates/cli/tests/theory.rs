//! Circuit-theory analyses and industrial parts against numbers worked out by hand.
use cs_cli::Engine;
use cs_core::{
    analysis::set,
    compile::Kind,
    doc::*,
    examples::{self, add, make},
    parts::Events,
    res::{stats, At, Res},
    theory::*,
};
use std::{
    collections::HashMap,
    f64::consts::{SQRT_2, TAU},
};
fn ex(id: &str) -> Doc {
    examples::all().into_iter().find(|e| e.id == id).unwrap().doc
}
fn ask(e: &mut Engine, a: &Ask) -> Res {
    let o = e.solve(&a.doc, a.kind.clone(), None, Events::new(), HashMap::new());
    o.res.unwrap_or_else(|| panic!("{} {:?}\n{}", o.err, o.log, o.netlist))
}
fn all(e: &mut Engine, a: &[Ask]) -> Vec<Res> {
    a.iter().map(|a| ask(e, a)).collect()
}
fn tran(e: &mut Engine, d: &Doc, end: f64, ev: &[(&str, &[(f64, f64)])]) -> Res {
    let ev: Events = ev.iter().map(|x| (x.0.to_string(), x.1.to_vec())).collect();
    let o = e.solve(d, Kind::Tran, Some(end), ev, HashMap::new());
    o.res.unwrap_or_else(|| panic!("{} {:?}\n{}", o.err, o.log, o.netlist))
}
fn p<'a>(d: &'a Doc, id: &str) -> &'a Part {
    d.comps.iter().find(|p| p.id == id).unwrap()
}
fn v(r: &Res, d: &Doc, id: &str, t: f64) -> f64 {
    let a = At::new(r, p(d, id), t).unwrap();
    a.v(0) - a.v(1)
}
#[track_caller]
fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs() + 1e-9, "{a} is not {b}")
}
/// Parts side by side, joined by labels: (type, id, parameters, net of each pin).
fn net(l: &[(&str, &str, &[(&str, &str)], &[&str])]) -> Doc {
    let mut d = Doc::default();
    for (n, (ty, id, kv, nets)) in l.iter().enumerate() {
        let i = add(&mut d, make(ty, 0, 20 * n as i32, 0, kv));
        d.comps[i].id = id.to_string();
        let q = d.comps[i].clone();
        let def = cs_core::parts::get(ty).unwrap();
        assert_eq!(def.pins.len(), nets.len());
        for (k, s) in nets.iter().enumerate() {
            let at = def.pin(&q, k);
            add(&mut d, make("label", at.0, at.1, 0, &[("name", s)]));
        }
    }
    d
}

#[test]
fn operating_point_and_kirchhoff() {
    // 12 V behind 1 kΩ and 9 V behind 3 kΩ into 1.5 kΩ: V = (12 + 3) mA / (1 + 1/3 + 2/3) mS = 7.5 V
    let mut e = Engine::new();
    let d = ex("mesh2");
    let r = ask(&mut e, &op_run(&d));
    let o = op_table(&d, &r);
    assert_eq!(o.nodes.len(), 3);
    for want in [12.0, 9.0, 7.5] {
        assert!(o.nodes.iter().any(|n| (n.1 - want).abs() < 1e-6), "{:?}", o.nodes)
    }
    let row = |id: &str| o.rows.iter().find(|x| x.id == id).unwrap();
    near(row("R2").vi.unwrap().1, 5e-3, 1e-6);
    near(row("R2").p, 37.5e-3, 1e-6);
    near(row("V1").p, -54e-3, 1e-6);
    near(row("V2").p, -4.5e-3, 1e-6);
    near(o.delivered, 58.5e-3, 1e-6);
    near(o.absorbed, 58.5e-3, 1e-6);
    assert!(o.balanced());
    let k = kcl(&d, &r);
    assert_eq!(k.len(), 3);
    assert!(k.iter().all(|x| x.holds()), "{k:?}");
    let n = k.iter().find(|x| x.terms.len() == 3).unwrap();
    assert_eq!(n.text, format!("Nodo {}: I(R1) − I(R2) − I(R3) = 0  →  4.5 mA − 5 mA − (−500 µA)", n.node));
    // a transistor stage: parts with three pins and rails also enter the balance
    let d = ex("ceamp");
    let r = ask(&mut e, &op_run(&d));
    let o = op_table(&d, &r);
    assert!(o.balanced() && o.delivered > 1e-3, "{o:?}");
    assert!(kcl(&d, &r).iter().all(|x| x.holds()), "{:?}", kcl(&d, &r));
    assert!(o.nodes.iter().any(|n| n.0 == "salida"));
}
#[test]
fn thevenin_equivalents() {
    let mut e = Engine::new();
    let mut run = |d: &Doc, id: &str| {
        let a = thevenin_runs(d, id).unwrap();
        let r = all(&mut e, &a);
        thevenin(d, id, &r.iter().collect::<Vec<_>>()).unwrap()
    };
    let t = run(&ex("thevenin"), "R4");
    near(t.vth, 8.0, 1e-6);
    near(t.rth, 3000.0, 1e-6);
    near(t.isc, 8.0 / 3000.0, 1e-6);
    near(t.best.unwrap().1, 64.0 / 12000.0, 1e-6);
    near(t.load.0, 2.0, 1e-6);
    assert!(t.linear && t.note.is_empty());
    // dependent source: 10 V, 1 kΩ, then 1 kΩ to ground with a 1 mS source drawing gm·v at the same node: Rth = 1/(3 mS), Vth = 10/3 V
    let dep = |gm: &str| {
        net(&[
            ("vdc", "V1", &[("v", "10")], &["a", "gnd"]),
            ("resistor", "R1", &[("r", "1k")], &["a", "b"]),
            ("resistor", "R2", &[("r", "1k")], &["b", "gnd"]),
            ("vccs", "G1", &[("gm", gm)], &["b", "gnd", "b", "gnd"]),
            ("resistor", "RL", &[("r", "500")], &["b", "gnd"]),
        ])
    };
    let t = run(&dep("1m"), "RL");
    near(t.vth, 10.0 / 3.0, 1e-6);
    near(t.rth, 1000.0 / 3.0, 1e-6);
    assert!(t.linear);
    let t = run(&dep("-3m"), "RL");
    near(t.rth, -1000.0, 1e-6);
    near(t.vth, -10.0, 1e-6);
    assert!(t.best.is_none() && t.linear);
    // only dependent sources: Vth = 0 but Rth is still found
    let t = run(
        &net(&[
            ("resistor", "R1", &[("r", "1k")], &["b", "gnd"]),
            ("vccs", "G1", &[("gm", "1m")], &["b", "gnd", "b", "gnd"]),
            ("resistor", "RL", &[], &["b", "gnd"]),
        ]),
        "RL",
    );
    near(t.rth, 500.0, 1e-6);
    near(t.vth, 0.0, 1e-6);
    // a diode in series: tangent at the present point, so Rth = 1 kΩ + n·Vt/I and the line passes through the real load point
    let d = net(&[
        ("vdc", "V1", &[("v", "10")], &["a", "gnd"]),
        ("resistor", "R1", &[("r", "1k")], &["a", "b"]),
        ("diode", "D1", &[], &["b", "c"]),
        ("resistor", "RL", &[("r", "1k")], &["c", "gnd"]),
    ]);
    let t = run(&d, "RL");
    assert!(!t.linear && !t.note.is_empty());
    assert!(t.rth > 1002.0 && t.rth < 1030.0, "{t:?}");
    near(t.vth - t.rth * t.load.1, t.load.0, 1e-6);
    near(t.vth, 9.35, 0.03);
    // ideal sources have no finite partner; sources are refused as loads
    let d = net(&[("vdc", "V1", &[("v", "5")], &["a", "gnd"]), ("resistor", "RL", &[], &["a", "gnd"])]);
    let t = run(&d, "RL");
    near(t.vth, 5.0, 1e-6);
    assert!(t.rth.abs() < 1e-6 && t.isc.is_infinite() && t.best.is_none());
    assert!(thevenin_runs(&d, "V1").is_err());
    let t = run(
        &net(&[("isrc", "I1", &[("i", "2m")], &["gnd", "a"]), ("resistor", "RL", &[], &["a", "gnd"])]),
        "RL",
    );
    near(t.isc, 2e-3, 1e-3);
    assert!(t.vth.is_infinite() && t.best.is_none());
}
#[test]
fn superposition_of_sources() {
    let mut e = Engine::new();
    let mut run = |d: &Doc, id: &str| {
        let a = superposition_runs(d, id).unwrap();
        let r = all(&mut e, &a);
        superposition(d, id, &r.iter().collect::<Vec<_>>()).unwrap()
    };
    let s = run(&ex("mesh2"), "R2");
    assert_eq!(s.parts.len(), 2);
    near(s.parts[0].1, 6.0, 1e-6);
    near(s.parts[1].1, 1.5, 1e-6);
    near(s.parts[0].2, 4e-3, 1e-6);
    near(s.parts[1].2, 1e-3, 1e-6);
    near(s.sum.0, 7.5, 1e-6);
    near(s.full.1, 5e-3, 1e-6);
    assert!(s.holds);
    // 10 V through 2 kΩ and 6 mA into 3 kΩ: 10·3/5 = 6 V and 6 mA·1.2 kΩ = 7.2 V
    let s = run(
        &net(&[
            ("vdc", "V1", &[("v", "10")], &["a", "gnd"]),
            ("resistor", "R1", &[("r", "2k")], &["a", "b"]),
            ("resistor", "R2", &[("r", "3k")], &["b", "gnd"]),
            ("isrc", "I1", &[("i", "6m")], &["gnd", "b"]),
        ]),
        "R2",
    );
    near(s.parts[0].1, 6.0, 1e-6);
    near(s.parts[1].1, 7.2, 1e-6);
    near(s.full.0, 13.2, 1e-6);
    assert!(s.holds);
    let s = run(
        &net(&[
            ("vdc", "V1", &[("v", "10")], &["a", "gnd"]),
            ("vdc", "V2", &[("v", "5")], &["a", "b"]),
            ("diode", "D1", &[], &["b", "c"]),
            ("resistor", "R1", &[], &["c", "gnd"]),
        ]),
        "R1",
    );
    assert!(!s.holds && !s.note.is_empty());
}
#[test]
fn phasors_and_power_factor() {
    // 179.6 V peak on 30 Ω + j40 Ω: Z = 50∠53.13°, I = 3.592 A∠−53.13°, S = 322.6 VA, P = 193.5 W, Q = 258.1 var
    let mut e = Engine::new();
    let d = ex("pfactor");
    let r = ask(&mut e, &phasor_run(&d, 60.0));
    let ph = phasors(&d, &r);
    let f = |id: &str| ph.iter().find(|x| x.id == id).unwrap();
    let i = f("R1").i;
    near(i.mag(), 3.592, 1e-3);
    near(i.deg(), -53.13, 1e-3);
    near(f("L1").z.unwrap().deg(), 90.0, 1e-3);
    near(f("L1").z.unwrap().mag(), 40.0, 1e-3);
    near(f("R1").v.mag(), 107.76, 1e-3);
    let w = ac_power(&d, &r, "V1").unwrap();
    near(w.p, 193.5, 1e-3);
    near(w.q, 258.06, 1e-3);
    near(w.s, 322.56, 1e-3);
    near(w.pf, 0.6, 1e-3);
    assert!(w.lag);
    let c = (w.q - w.p * 0.95f64.acos().tan()) / (TAU * 60.0 * 127.0f64.powi(2));
    near(w.fix.unwrap(), c, 1e-3);
    near(c, 32e-6, 0.01);
    // put that capacitor in and the factor becomes 0.95 with nothing left to correct
    let mut q = set(&set(&d, "C1", "c", w.fix.unwrap()), "C1", "esr", 0.0);
    q.comps.iter_mut().find(|p| p.id == "SW1").unwrap().p.insert("closed".into(), true.into());
    let r = ask(&mut e, &phasor_run(&q, 60.0));
    let w = ac_power(&q, &r, "V1").unwrap();
    near(w.pf, 0.95, 1e-4);
    assert!(w.lag);
    near(w.p, 193.5, 1e-3);
    // two sources with their own amplitude and phase: 10∠0° and 10∠90° through equal resistors give 7.07∠45° between them; a third at another frequency stays off
    let d = net(&[
        ("vac", "V1", &[("amp", "10"), ("f", "50")], &["a", "gnd"]),
        ("vac", "V2", &[("amp", "10"), ("f", "50"), ("ph", "90")], &["b", "gnd"]),
        ("resistor", "R1", &[], &["a", "c"]),
        ("resistor", "R2", &[], &["b", "d"]),
        ("vac", "V3", &[("amp", "7"), ("f", "400")], &["c", "d"]),
        ("resistor", "R3", &[("r", "1g")], &["c", "gnd"]),
    ]);
    let r = ask(&mut e, &phasor_run(&d, 50.0));
    let ph = phasors(&d, &r);
    let m = &ph.iter().find(|x| x.id == "R3").unwrap().v;
    near(m.mag(), 50f64.sqrt(), 1e-4);
    near(m.deg(), 45.0, 1e-4);
    assert_eq!(frequencies(&d), vec![50.0, 400.0]);
    // series RLC: at resonance Z = R and the capacitor has Q times the source; a leading load needs no capacitor
    let d = ex("resonance");
    let r = ask(&mut e, &phasor_run(&d, 1591.5));
    let ph = phasors(&d, &r);
    let g = |id: &str| ph.iter().find(|x| x.id == id).unwrap();
    near(g("R1").i.mag(), 0.1, 1e-3);
    near(g("C1").v.mag(), 10.0, 2e-3);
    let r = ask(&mut e, &phasor_run(&set(&d, "V1", "f", 1000.0), 1000.0));
    let w = ac_power(&d, &r, "V1").unwrap();
    assert!(!w.lag && w.fix.is_none() && w.q < 0.0);
    // Bode still measures with a unit source, whatever the amplitude
    let r =
        ask(&mut e, &Ask { doc: ex("pfactor"), kind: Kind::Ac { src: "V1".into(), f0: 10.0, f1: 100.0 } });
    near(r.trace_ac(p(&ex("pfactor"), "V1"), &cs_core::parts::Sig::Vd(0, 1)).unwrap().0[0], 1.0, 1e-9);
}
#[test]
fn contactor_holds_itself() {
    let mut e = Engine::new();
    let d = ex("startstop");
    let (start, stop) = ("s2.closed", "s1.closed");
    let r = tran(
        &mut e,
        &d,
        1.0,
        &[(start, &[(0.0, 0.0), (0.2, 1.0), (0.25, 0.0)]), (stop, &[(0.0, 0.0), (0.6, 1.0), (0.65, 0.0)])],
    );
    let (green, red) = ("HL1", "HL2");
    assert!(v(&r, &d, green, 0.19).abs() < 0.01 && v(&r, &d, red, 0.19) > 23.9);
    assert!(v(&r, &d, green, 0.24) > 23.9, "pulls in while pressed");
    assert!(v(&r, &d, green, 0.59) > 23.9 && v(&r, &d, red, 0.59).abs() < 0.01, "stays in");
    assert!(v(&r, &d, green, 0.99).abs() < 0.01 && v(&r, &d, red, 0.99) > 23.9, "dropped and stays out");
    let a = At::new(&r, p(&d, "KM1"), 0.5).unwrap();
    near(a.i(0), 0.1, 1e-3);
    near(a.i(2), 20e-3, 2e-3);
    let o = e.tran(&d);
    assert!(o.issues.iter().all(|i| i.level == cs_core::check::Level::Tip), "{:?}", o.issues);
    // the same coil on 24 V AC stays in without chatter and cuts an inductive three-phase load
    let d = net(&[
        ("vac", "V1", &[("amp", "33.94"), ("f", "60")], &["l", "gnd"]),
        ("pbno", "S1", &[], &["l", "c"]),
        ("contactor", "KM1", &[], &["c", "gnd", "r", "u", "s", "v", "t", "w", "x", "gnd", "y", "gnd"]),
        ("src3", "G1", &[], &["r", "s", "t", "gnd"]),
        ("motor3", "M1", &[], &["u", "v", "w"]),
    ]);
    let r = tran(&mut e, &d, 0.5, &[("s1.closed", &[(0.0, 0.0), (0.1, 1.0), (0.3, 0.0)])]);
    let k = r.get("v(k_km1)");
    for (t, x) in r.t.iter().zip(k.iter()) {
        if (0.14..0.3).contains(t) {
            assert!(*x > 0.99, "{t} {x}")
        }
        if *t > 0.36 {
            assert!(*x < 0.01, "{t} {x}")
        }
    }
    assert!(r.vmax < 2000.0, "opening kick {}", r.vmax);
    assert!(r.at_time(&r.get("i(va_m1_0)"), 0.49).abs() < 1e-3);
}
/// A coil through a switch S that closes at 0.1 s and opens at `off`; two lamps on the changeover contact.
fn timer(ty: &str, t: &str) -> Doc {
    net(&[
        ("vdc", "V1", &[("v", "24")], &["l", "gnd"]),
        ("switch", "SW1", &[("closed", "false")], &["l", "c"]),
        (ty, "KT1", &[("t", t)], &["c", "gnd", "l", "nc", "no"]),
        ("pilot", "HL1", &[], &["nc", "gnd"]),
        ("pilot", "HL2", &[], &["no", "gnd"]),
    ])
}
#[test]
fn timer_relays() {
    let mut e = Engine::new();
    let cross = |r: &Res, d: &Doc, up: bool| -> f64 {
        let a = r.trace(p(d, "HL2"), &cs_core::parts::Sig::Vd(0, 1)).unwrap();
        (1..a.len())
            .find(|i| if up { a[i - 1] < 12.0 && a[*i] >= 12.0 } else { a[i - 1] > 12.0 && a[*i] <= 12.0 })
            .map_or(-1.0, |i| r.t[i])
    };
    let d = timer("tonrelay", "0.5");
    let r = tran(&mut e, &d, 1.0, &[("sw1.closed", &[(0.0, 0.0), (0.1, 1.0), (0.8, 0.0)])]);
    near(cross(&r, &d, true), 0.6, 0.015);
    near(cross(&r, &d, false), 0.8, 0.02);
    assert!(
        v(&r, &d, "HL1", 0.5) > 23.9 && v(&r, &d, "HL1", 0.7).abs() < 0.01 && v(&r, &d, "HL1", 0.99) > 23.9
    );
    // released before the time is up: never operates, and the count starts again from zero
    let r = tran(&mut e, &d, 1.0, &[("sw1.closed", &[(0.0, 0.0), (0.1, 1.0), (0.5, 0.0), (0.55, 1.0)])]);
    assert_eq!(cross(&r, &d, true), -1.0);
    let d = timer("toffrelay", "0.5");
    let r = tran(&mut e, &d, 1.2, &[("sw1.closed", &[(0.0, 0.0), (0.1, 1.0), (0.4, 0.0)])]);
    near(cross(&r, &d, true), 0.1, 0.1);
    near(cross(&r, &d, false), 0.9, 0.015);
    assert!(v(&r, &d, "HL2", 0.85) > 23.9 && v(&r, &d, "HL1", 1.1) > 23.9);
    let d = ex("delaystart");
    let r = tran(&mut e, &d, 1.5, &[]);
    assert!(v(&r, &d, "HL1", 0.9) > 23.9 && v(&r, &d, "HL2", 0.9).abs() < 0.01);
    assert!(v(&r, &d, "HL1", 1.4).abs() < 0.01 && v(&r, &d, "HL2", 1.4) > 23.9);
    let r = tran(&mut e, &d, 1.5, &[("s1.hit", &[(0.0, 0.0), (1.2, 1.0)])]);
    assert!(v(&r, &d, "HL2", 1.45).abs() < 0.01, "emergency stop drops everything");
}
#[test]
fn contacts_at_rest_and_operated() {
    let mut e = Engine::new();
    for (ty, k, nc, on) in [
        ("pbno", "closed", "", false),
        ("pbnc", "closed", "", true),
        ("estop", "hit", "", true),
        ("limitsw", "hit", "false", false),
        ("limitsw", "hit", "true", true),
    ] {
        let mk = |act: &str| {
            net(&[
                ("vdc", "V1", &[("v", "24")], &["l", "gnd"]),
                (
                    ty,
                    "S1",
                    &if nc.is_empty() { vec![(k, act)] } else { vec![(k, act), ("nc", nc)] },
                    &["l", "a"],
                ),
                ("pilot", "HL1", &[], &["a", "gnd"]),
            ])
        };
        for act in [false, true] {
            let d = mk(if act { "true" } else { "false" });
            let r = ask(&mut e, &op_run(&d));
            let lit = on != act;
            near(1.0 + v(&r, &d, "HL1", 0.0), if lit { 25.0 } else { 1.0 }, 1e-4);
            if lit {
                near(op_table(&d, &r).rows.iter().find(|x| x.id == "HL1").unwrap().p, 0.48, 1e-4)
            }
        }
        let d = mk("false");
        let r = tran(&mut e, &d, 0.1, &[(&format!("s1.{k}"), &[(0.0, 0.0), (0.05, 1.0)])]);
        assert_eq!(v(&r, &d, "HL1", 0.04) > 23.0, on);
        assert_eq!(v(&r, &d, "HL1", 0.09) > 23.0, !on);
    }
}
#[test]
fn three_phase_star() {
    // 127 V per phase on 20 Ω + j18.85 Ω: |Z| = 27.48 Ω, 4.621 A, factor 0.7277, P = 3·I²·R = 1281 W, line voltage 220 V
    let mut e = Engine::new();
    let d = ex("star3");
    let (z, vp) = (20f64.hypot(TAU * 60.0 * 0.05), 179.6 / SQRT_2);
    let r = ask(&mut e, &phasor_run(&d, 60.0));
    let a = phasors(&d, &r);
    near(a.iter().find(|x| x.id == "AM1").unwrap().i.mag() / SQRT_2, vp / z, 5e-3);
    let w = ac_power(&d, &r, "G1").unwrap();
    near(w.p, 3.0 * (vp / z).powi(2) * 20.0, 1e-2);
    near(w.pf, 20.0 / z, 1e-2);
    assert!(w.lag && w.fix.is_some());
    // diagram: phase voltages at 0, −120 and 120°, each delivered current 43.3° behind its voltage and equal to what the motor takes
    let g3 = phasor_arrows(&d, &r);
    let ar = |l: &str| g3.iter().find(|x| x.label == l).unwrap_or_else(|| panic!("{l} {g3:?}"));
    for (s, m, deg) in [("R", "U", 0.0), ("S", "V", -120.0), ("T", "W", 120.0)] {
        let (a, i, j) = (ar(&format!("V(G1.{s})")), ar(&format!("I(G1.{s})")), ar(&format!("I(M1.{m})")));
        assert!(a.unit == "V" && i.unit == "A" && (a.deg - deg).abs() < 0.1);
        near(a.mag, 179.6, 2e-3);
        assert!(((a.deg - i.deg).rem_euclid(360.0) - 43.3).abs() < 0.5, "{i:?}");
        near(i.mag, j.mag, 1e-6);
        near(i.deg, j.deg, 1e-6)
    }
    let r = tran(&mut e, &d, 0.1, &[]);
    let i = r.t.partition_point(|t| *t < 0.05);
    let rms = |x: &[f64]| stats(&r.t[i..], &x[i..]).rms;
    let (g, m) = (p(&d, "G1"), p(&d, "M1"));
    for k in 0..3 {
        near(rms(&r.pin_v(g, k)), 127.0, 5e-3);
        near(rms(&r.get(&format!("i(va_m1_{k})"))), vp / z, 1e-2)
    }
    let uv: Vec<f64> = r.pin_v(m, 0).iter().zip(r.pin_v(m, 1).iter()).map(|x| x.0 - x.1).collect();
    near(rms(&uv), 220.0, 5e-3);
    // R leads S by 120°, and with a neutral wire nothing flows in it
    let ph = |k: usize| r.at_time(&r.pin_v(g, k), 0.05 + 1.0 / 240.0);
    near(ph(1) / ph(0), -0.5, 0.02);
    assert!(r.get("i(va_g1_3)").iter().fold(0.0f64, |m, x| m.max(x.abs())) < 0.05);
}
