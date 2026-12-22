//! Control blocks against textbook answers.
use cs_cli::Engine;
use cs_core::{
    compile::Kind,
    control::{freq_resp, margins, step_info},
    doc::*,
    examples::{self, add, make},
    parts::Sig,
    res::{At, Res},
};
use std::{collections::HashMap, f64::consts::PI};
fn ex(id: &str) -> Doc {
    examples::all().into_iter().find(|e| e.id == id).unwrap().doc
}
fn by<'a>(d: &'a Doc, ty: &str, n: usize) -> &'a Part {
    d.comps.iter().filter(|p| p.ty == ty).nth(n).unwrap()
}
fn near(a: f64, b: f64, e: f64) {
    assert!((a - b).abs() <= e, "{a} is not {b} (±{e})")
}
/// Blocks in a row, each output wired to the next input. `kv` sets their parameters.
fn chain(win: &str, l: &[(&str, &[(&str, &str)])]) -> Doc {
    let mut d = Doc { opts: Opts { win: win.into(), ..Default::default() }, ..Default::default() };
    for (i, (ty, kv)) in l.iter().enumerate() {
        let x = 20 * i as i32;
        add(&mut d, make(ty, x, 0, 0, kv));
        if i > 0 {
            let q = |k: usize, pin: usize| cs_core::parts::get(&d.comps[k].ty).unwrap().pin(&d.comps[k], pin);
            let out = if i == 1 { 0 } else { 1 };
            let (a, b) = (q(i - 1, out), q(i, 0));
            d.wires.push(Wire { id: 0, x1: a.0, y1: a.1, x2: b.0, y2: b.1, c: 0 })
        }
    }
    d
}
fn run(e: &mut Engine, d: &Doc) -> Res {
    let o = e.tran(d);
    o.res.unwrap_or_else(|| panic!("{} {:?}\n{}", o.err, o.log, o.netlist))
}
fn out(r: &Res, p: &Part) -> Vec<f64> {
    r.trace(p, &Sig::V(1)).unwrap().to_vec()
}
fn bode(e: &mut Engine, d: &Doc, p: &Part, f0: f64, f1: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let o = e.solve(
        d,
        Kind::Ac { src: by(d, "cstep", 0).id.clone(), f0, f1 },
        None,
        HashMap::new(),
        HashMap::new(),
    );
    let r = o.res.unwrap_or_else(|| panic!("{} {:?}", o.err, o.log));
    let (m, ph) = r.trace_ac(p, &Sig::V(1)).unwrap();
    (r.t.to_vec(), m, ph)
}
/// Simulated Bode against num/den evaluated directly.
fn same_bode(e: &mut Engine, d: &Doc, ty: &str, num: &[f64], den: &[f64], f0: f64, f1: f64) {
    let (f, m, ph) = bode(e, d, by(d, ty, 0), f0, f1);
    assert!(f.len() > 100);
    for i in 0..f.len() {
        let (a, b) = freq_resp(num, den, f[i]);
        assert!((m[i] / a - 1.0).abs() < 1e-3, "{} Hz: {} vs {a}", f[i], m[i]);
        let x = (ph[i] - b + 180.0).rem_euclid(360.0) - 180.0;
        assert!(x.abs() < 0.1, "{} Hz: {}° vs {b}°", f[i], ph[i])
    }
}

#[test]
fn examples_solve_without_complaints() {
    let mut e = Engine::new();
    let l: Vec<_> = examples::all().into_iter().filter(|x| x.g == "control").collect();
    assert!(l.len() >= 6);
    for x in l {
        let o = e.tran(&x.doc);
        let r = o.res.unwrap_or_else(|| panic!("{}: {} {:?}", x.id, o.err, o.log));
        println!("{} {:.0} ms, {} points, end {}", x.id, o.ms, r.t.len(), r.end);
        assert!(o.issues.is_empty(), "{}: {:?}", x.id, o.issues);
        for p in x.doc.comps.iter().filter(|p| p.ty == "testpoint") {
            let n = &r.pin_net[&(p.id.clone(), 0)];
            assert!(r.pin_net.values().filter(|m| *m == n).count() > 1, "{}: {} is not wired", x.id, p.id)
        }
    }
}
#[test]
fn first_order_reaches_63_percent_at_tau() {
    let mut e = Engine::new();
    let d = ex("cfirst");
    let r = run(&mut e, &d);
    let y = out(&r, by(&d, "ctf1", 0));
    near(r.at_time(&y, 0.5) / 2.0, 1.0 - (-1.0f64).exp(), 2e-3);
    near(r.end, 3.5, 1e-6)
}
#[test]
fn second_order_overshoot() {
    let mut e = Engine::new();
    let d = ex("csecond");
    let r = run(&mut e, &d);
    let y = out(&r, by(&d, "ctf2", 0));
    let s = step_info(&r.t, &y, 1.0).unwrap();
    println!("{s:?}");
    let k = (1.0f64 - 0.09).sqrt();
    near(s.overshoot_pct, 100.0 * (-PI * 0.3 / k).exp(), 0.5);
    near(s.peak_t, PI / (10.0 * k), 5e-3)
}
#[test]
fn bode_of_ctf_matches_theory() {
    let mut e = Engine::new();
    let d = chain("", &[("cstep", &[]), ("ctf", &[("num", "1 2"), ("den", "1 3 20")])]);
    same_bode(&mut e, &d, "ctf", &[1.0, 2.0], &[1.0, 3.0, 20.0], 1e-3, 1e3);
    let d = chain("", &[("cstep", &[]), ("ctf", &[("num", "2 0 5k"), ("den", "1 2k 1meg")])]);
    same_bode(&mut e, &d, "ctf", &[2.0, 0.0, 5e3], &[1.0, 2e3, 1e6], 1.0, 1e5)
}
#[test]
fn pid_loop_has_no_steady_error() {
    let mut e = Engine::new();
    let d = ex("cpid");
    let r = run(&mut e, &d);
    let s = step_info(&r.t, &out(&r, by(&d, "ctf2", 0)), 1.0).unwrap();
    println!("{s:?}");
    near(s.steady_err, 0.0, 2e-3);
    let d2 = analysis_p_only(&d);
    let r = run(&mut e, &d2);
    let s = step_info(&r.t, &out(&r, by(&d2, "ctf2", 0)), 1.0).unwrap();
    near(s.steady_err, 0.25, 5e-3); // P only: 1/(1+Kp)
    let d = ex("cmotor");
    let r = run(&mut e, &d);
    let s = step_info(&r.t, &out(&r, by(&d, "ctf1", 1)), 50.0).unwrap();
    println!("{s:?}");
    near(s.steady_err, 0.0, 0.2);
    assert!(s.overshoot_pct < 15.0);
    let u = out(&r, by(&d, "cpid", 0));
    assert!(u.iter().all(|x| *x <= 24.0 + 1e-6));
    near(u.iter().copied().fold(0.0, f64::max), 24.0, 1e-3);
    near(*u.last().unwrap(), 10.0, 0.1)
}
fn analysis_p_only(d: &Doc) -> Doc {
    let id = by(d, "cpid", 0).id.clone();
    cs_core::analysis::set(d, &id, "ki", 0.0)
}
#[test]
fn third_and_fifth_order() {
    let mut e = Engine::new();
    let d = chain("10", &[("cstep", &[]), ("ctf", &[("num", "6"), ("den", "1 6 11 6")])]);
    let r = run(&mut e, &d);
    let y = out(&r, by(&d, "ctf", 0));
    for t in [0.5f64, 1.0, 2.0, 5.0] {
        near(r.at_time(&y, t), (1.0 - (-t).exp()).powi(3), 3e-3)
    } // poles -1, -2, -3
    same_bode(&mut e, &d, "ctf", &[6.0], &[1.0, 6.0, 11.0, 6.0], 1e-3, 1e2);
    let d = chain("", &[("cstep", &[]), ("ctf", &[("num", "1 0 3 1"), ("den", "1 5 12 17 13 4")])]);
    same_bode(&mut e, &d, "ctf", &[1.0, 0.0, 3.0, 1.0], &[1.0, 5.0, 12.0, 17.0, 13.0, 4.0], 1e-3, 1e2);
    run(&mut e, &d);
}
#[test]
fn integrator_starts_and_stops_where_told() {
    let mut e = Engine::new();
    let d = chain("5", &[("cstep", &[]), ("cint", &[("k", "2"), ("ic", "1")])]);
    let r = run(&mut e, &d);
    let y = out(&r, by(&d, "cint", 0));
    near(r.at_time(&y, 3.0), 7.0, 1e-2);
    let d = chain("10", &[("cstep", &[]), ("cint", &[("k", "2"), ("lim", "true"), ("hi", "4")])]);
    let r = run(&mut e, &d);
    let y = out(&r, by(&d, "cint", 0));
    near(r.at_time(&y, 1.0), 2.0, 1e-2);
    near(r.at_time(&y, 9.0), 4.0, 1e-2);
    let d = chain("", &[("cstep", &[]), ("cint", &[("k", "2"), ("lim", "true")])]);
    let (f, m, ph) = bode(&mut e, &d, by(&d, "cint", 0), 0.1, 10.0);
    near(m[0], 2.0 / (2.0 * PI * f[0]), 1e-3);
    near(ph[0], -90.0, 0.1)
}
#[test]
fn saturation_gain_and_late_step() {
    let mut e = Engine::new();
    let d = chain(
        "",
        &[
            ("cstep", &[("t0", "1"), ("v0", "-1"), ("v1", "3")]),
            ("cgain", &[("k", "-2.5")]),
            ("csat", &[("hi", "2"), ("lo", "-4")]),
        ],
    );
    let r = run(&mut e, &d);
    near(r.end, 2.0, 1e-6);
    let (g, s) = (out(&r, by(&d, "cgain", 0)), out(&r, by(&d, "csat", 0)));
    near(r.at_time(&g, 0.5), 2.5, 1e-6);
    near(r.at_time(&s, 0.5), 2.0, 1e-6);
    near(r.at_time(&g, 1.5), -7.5, 1e-6);
    near(r.at_time(&s, 1.5), -4.0, 1e-6)
}
#[test]
fn delay_shifts_time_and_phase() {
    let mut e = Engine::new();
    for (td, win) in [("100m", "1"), ("100u", "1")] {
        let d = chain(win, &[("cstep", &[("t0", "0.2")]), ("cdelay", &[("td", td)])]);
        let r = run(&mut e, &d);
        let x = cs_core::util::parse_si(td).unwrap();
        let y = out(&r, by(&d, "cdelay", 0));
        println!("td {td}: {} points", r.t.len());
        if x > 0.01 {
            near(r.at_time(&y, 0.2 + 0.9 * x), 0.0, 1e-3)
        }
        near(r.at_time(&y, 0.2 - 1e-3), 0.0, 1e-6);
        near(r.at_time(&y, 0.2 + x + 0.01), 1.0, 1e-3);
        let (f, m, ph) = bode(&mut e, &d, by(&d, "cdelay", 0), 0.1 / x, 1.0 / x);
        for i in 0..f.len() {
            near(m[i], 1.0, 1e-6);
            let q = (ph[i] + 360.0 * f[i] * x + 180.0).rem_euclid(360.0) - 180.0;
            near(q, 0.0, 0.01)
        }
    }
    // integrator with delayed feedback: a delay far below the time step must not disturb the loop, a long one makes it ring
    let mut lp = |td: &str| {
        let mut d =
            chain("2", &[("cstep", &[]), ("csum", &[]), ("cint", &[("k", "10")]), ("cdelay", &[("td", td)])]);
        d.wires.retain(|w| w.x1 < 20);
        for (a, b) in [
            ((22, 0), (37, 0)),
            ((43, 0), (57, 0)),
            ((63, 0), (63, 30)),
            ((63, 30), (20, 30)),
            ((20, 30), (20, 2)),
        ] {
            d.wires.push(Wire { id: 0, x1: a.0, y1: a.1, x2: b.0, y2: b.1, c: 0 })
        }
        let r = run(&mut e, &d);
        let y = out(&r, by(&d, "cint", 0));
        (r, y)
    };
    let (r, y) = lp("200u");
    for t in [0.05f64, 0.1, 0.2, 0.5] {
        near(r.at_time(&y, t), 1.0 - (-10.0 * t).exp(), 6e-3)
    }
    let (r, y) = lp("100m");
    near(r.at_time(&y, 0.1), 1.0, 5e-3);
    near(r.at_time(&y, 0.2), 1.5, 1e-2);
    near(r.at_time(&y, 0.3), 1.0 + 1.0 / 6.0, 1e-2)
}
#[test]
fn pid_blocks_and_anti_windup() {
    let mut e = Engine::new(); // PI + filtered D of a step: P + I t + Kd N exp(-N t)
    let d = chain(
        "1",
        &[
            ("cstep", &[]),
            ("cpid", &[("kp", "2"), ("ki", "3"), ("kd", "0.5"), ("n", "10"), ("lim", "false")]),
        ],
    );
    let r = run(&mut e, &d);
    let y = out(&r, by(&d, "cpid", 0));
    for t in [0.05f64, 0.2, 0.8] {
        near(r.at_time(&y, t), 2.0 + 3.0 * t + 5.0 * (-10.0 * t).exp(), 1e-2)
    }
    let p = by(&d, "cpid", 0);
    let at = At::new(&r, p, 0.8).unwrap();
    near(at.x(&format!("v(q_{})", p.id.to_lowercase())), 2.4, 1e-2);
    let f: &[f64] = &[2.0 + 0.5 * 10.0, 2.0 * 10.0 + 3.0, 30.0];
    same_bode(&mut e, &d, "cpid", f, &[1.0, 10.0, 0.0], 1e-2, 1e2);
    let l = cs_core::analysis::set(&d, &p.id.clone(), "lim", 1.0);
    same_bode(&mut e, &l, "cpid", f, &[1.0, 10.0, 0.0], 1e-2, 1e2);
    // a motor that saturates for a while: held back, the integral overshoots far less than one computed past the limits
    let d = ex("cmotor");
    let r = run(&mut e, &d);
    let os = |r: &Res, d: &Doc| step_info(&r.t, &out(r, by(d, "ctf1", 1)), 50.0).unwrap().overshoot_pct;
    let good = os(&r, &d);
    let mut w = d.clone();
    let i = w.comps.iter().position(|c| c.ty == "cpid").unwrap();
    w.comps[i].p.insert("lim".into(), false.into());
    let (o, q) = ((w.comps[i].x + 3, w.comps[i].y), (w.comps[i].x + 3, w.comps[i].y + 300));
    let s = add(&mut w, make("csat", q.0 + 100, q.1, 0, &[("hi", "24"), ("lo", "-24")]));
    let k = w.wires.iter().position(|x| x.a() == o || x.b() == o).unwrap();
    let far = if w.wires[k].a() == o { w.wires[k].b() } else { w.wires[k].a() };
    w.wires.remove(k);
    let sx = w.comps[s].x;
    w.wires.push(Wire { id: 900, x1: o.0, y1: o.1, x2: sx - 2, y2: q.1, c: 0 });
    w.wires.push(Wire { id: 901, x1: sx + 2, y1: q.1, x2: far.0, y2: far.1, c: 0 });
    let r = run(&mut e, &w);
    let bad = os(&r, &w);
    println!("overshoot {good:.2} % held, {bad:.2} % wound up");
    assert!(good + 5.0 < bad)
}
#[test]
fn rc_equals_its_transfer_function() {
    let mut e = Engine::new();
    let d = ex("crc");
    let r = run(&mut e, &d);
    let (a, b) = (
        r.trace(by(&d, "testpoint", 0), &Sig::V(0)).unwrap(),
        r.trace(by(&d, "testpoint", 1), &Sig::V(0)).unwrap(),
    );
    let m = a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    println!("largest difference {m:.2e} V");
    assert!(m < 5e-3);
    near(r.end, 7e-3, 1e-9)
}
#[test]
fn fourier_keeps_the_fundamental() {
    let mut e = Engine::new();
    let d = ex("cfourier");
    let r = run(&mut e, &d);
    let y = out(&r, by(&d, "ctf2", 0));
    let s = cs_core::analysis::spectrum(&r.t, &y, 0.05, 0.1, 13);
    let k = s.iter().position(|x| (x.0 - 100.0).abs() < 1.0).unwrap();
    let h = s.iter().position(|x| (x.0 - 300.0).abs() < 1.0).unwrap();
    println!("100 Hz {:.3}, 300 Hz {:.4}", s[k].1, s[h].1);
    near(s[k].1, 4.0 / PI / 0.2, 0.15);
    near(s[h].1, 4.0 / PI / 3.0 / 8.0, 0.01)
}
#[test]
fn margins_from_a_simulated_loop() {
    let mut e = Engine::new();
    let d = chain("", &[("cstep", &[]), ("ctf", &[("num", "4"), ("den", "1 3 2 0")])]);
    let (f, m, ph) = bode(&mut e, &d, by(&d, "ctf", 0), 1e-2, 1e2);
    let db: Vec<f64> = m.iter().map(|x| 20.0 * x.log10()).collect();
    let q = margins(&f, &db, &ph);
    println!("{q:?}");
    near(q.gain_db.unwrap(), 3.522, 0.02);
    near(q.phase_deg.unwrap(), 11.4, 0.2)
}
#[test]
fn a_bad_transfer_function_is_explained() {
    let mut e = Engine::new();
    for (n, d) in [("1 2 3", "1 1"), ("1", "x"), ("1", "0"), ("1", "1 1 1 1 1 1 1")] {
        let d = chain("1", &[("cstep", &[]), ("ctf", &[("num", n), ("den", d)])]);
        let o = e.tran(&d);
        assert!(o.res.is_some());
        assert!(o.issues.iter().any(|i| i.id == by(&d, "ctf", 0).id && i.text.len() > 10), "{:?}", o.issues)
    }
}
