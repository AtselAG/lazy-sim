//! Every example must solve, every part must be accepted by ngspice, and known circuits must give known answers.
use cs_cli::Engine;
use cs_core::{
    compile::Kind,
    doc::*,
    examples,
    parts::{self, Sig},
    res::{stats, At},
    wires,
};
use std::collections::HashMap;
#[test]
fn all_examples_solve() {
    let mut e = Engine::new();
    let mut bad = vec![];
    for x in examples::all() {
        let t = std::time::Instant::now();
        let o = e.tran(&x.doc);
        let ce: Vec<_> = o.chips.values().filter_map(|c| c.error.clone()).collect();
        println!(
            "{:10} {:5.0} ms spice, {:5} ms total, {} passes, {:?}",
            x.id,
            o.ms,
            t.elapsed().as_millis(),
            o.passes,
            o.issues.iter().map(|i| format!("{} {}", i.id, i.text)).collect::<Vec<_>>()
        );
        if o.res.is_none() || !ce.is_empty() || !o.settled {
            bad.push(format!("{}: {} {:?} settled {} {:?}", x.id, o.err, ce, o.settled, o.log))
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
/// Each part alone, with every pin tied to ground through 1 kΩ and the first one driven.
#[test]
fn every_part_is_valid_spice() {
    let mut e = Engine::new();
    let mut bad = vec![];
    let ids: Vec<String> = parts::with(|r| r.defs.keys().cloned().collect());
    for id in ids {
        let d = parts::get(&id).unwrap();
        if d.no_sim {
            continue;
        }
        for sel in variants(&id) {
            let mut doc = Doc { opts: Opts { win: "2m".into(), ..Default::default() }, ..Default::default() };
            examples::add(
                &mut doc,
                examples::make(
                    &id,
                    0,
                    0,
                    0,
                    &sel.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect::<Vec<_>>(),
                ),
            );
            let p = doc.comps[0].clone();
            for k in 0..d.pins.len() {
                let q = d.pin(&p, k);
                let r = examples::add(
                    &mut doc,
                    examples::make("resistor", q.0 + 2 + 40, q.1 + 40 * (k as i32 + 1), 0, &[]),
                );
                let (x, y) = {
                    let r = &doc.comps[r];
                    (r.x, r.y)
                };
                doc.wires.push(Wire { id: 0, x1: q.0, y1: q.1, x2: x - 2, y2: y, c: 0 });
                let g = if k == 0 { ("vac", x + 4) } else { ("ground", x + 2) };
                examples::add(&mut doc, examples::make(g.0, g.1, y, 0, &[]));
                if k == 0 {
                    examples::add(&mut doc, examples::make("ground", x + 6, y, 0, &[]));
                }
            }
            let o = e.tran(&doc);
            if o.res.is_none() {
                bad.push(format!("{id} {sel:?}: {} {:?}", o.err, o.log.iter().take(3).collect::<Vec<_>>()))
            }
        }
    }
    assert!(bad.is_empty(), "{} fail\n{}", bad.len(), bad.join("\n"));
}
fn variants(id: &str) -> Vec<Vec<(String, String)>> {
    let mut v = vec![vec![]];
    let one = |n: &str| vec![("part".to_string(), n.to_string())];
    match id {
        "diode" => v.push(one("1N4007")),
        "npn" => v.push(one("2N3904")),
        "pnp" => v.push(one("2N3906")),
        "nmos" => v.push(one("IRF540N")),
        "opamp" => v.push(one("LM741")),
        "vreg" => v.push(one("LM7805")),
        _ => {}
    }
    v
}
fn ex(id: &str) -> Doc {
    examples::all().into_iter().find(|e| e.id == id).unwrap().doc
}
fn by<'a>(d: &'a Doc, ty: &str, n: usize) -> &'a Part {
    d.comps.iter().filter(|p| p.ty == ty).nth(n).unwrap()
}
#[test]
fn known_answers() {
    let mut e = Engine::new();
    let d = ex("divider");
    let o = e.tran(&d);
    let r = o.res.unwrap();
    let v = At::new(&r, by(&d, "resistor", 1), r.end).unwrap();
    let par = 1.0 / (1.0 / 2200.0 + 1.0 / 4700.0);
    assert!((v.v(0) - 12.0 * par / (1000.0 + par)).abs() < 1e-3);
    // wire currents obey Kirchhoff: what leaves the source equals the total through both resistors
    let i = At::new(&r, by(&d, "vdc", 0), r.end).unwrap().i(0).abs();
    let w = d.wires.iter().map(|w| r.wire_i(w.id, r.end).abs()).fold(0.0, f64::max);
    assert!((i - w).abs() < 1e-9 + 1e-3 * i, "{i} {w}");
    let d = ex("rc");
    let o = e.tran(&d);
    let r = o.res.unwrap();
    let c = by(&d, "capacitor", 0);
    let v = r.trace(c, &Sig::Vd(0, 1)).unwrap();
    let at = r.at_time(&v, 1e-3);
    assert!((at - 5.0 * (1.0 - (-1.0f64).exp())).abs() < 0.05, "{at}");
    let d = ex("ceamp");
    let o = e.tran(&d);
    let r = o.res.unwrap();
    let tp = by(&d, "testpoint", 0);
    let s = stats(&r.t, &r.trace(tp, &Sig::V(0)).unwrap());
    let g = (s.max - s.min) / 0.02;
    assert!(g > 80.0 && g < 250.0, "gain {g}");
    assert!((s.freq.unwrap() - 1000.0).abs() < 20.0);
}
#[test]
fn bode_of_the_rc_filter() {
    let mut e = Engine::new();
    let d = ex("lowpass");
    let src = by(&d, "vac", 0).id.clone();
    let o = e.solve(&d, Kind::Ac { src, f0: 1.0, f1: 1e6 }, None, HashMap::new(), HashMap::new());
    let r = o.res.expect("ac");
    let (m, ph) = r.trace_ac(by(&d, "testpoint", 0), &Sig::V(0)).unwrap();
    let k = r.t.iter().position(|f| *f >= 994.7).unwrap();
    assert!((m[k] - 0.7071).abs() < 0.02, "{}", m[k]);
    assert!((ph[k] + 45.0).abs() < 2.0, "{}", ph[k]);
    assert!(m[0] > 0.999 && *m.last().unwrap() < 2e-3);
}
#[test]
fn programs_drive_the_circuit() {
    let mut e = Engine::new();
    let d = ex("mknob");
    let o = e.tran(&d);
    let r = o.res.unwrap();
    let a = At::new(&r, by(&d, "servo", 0), r.end).unwrap();
    let pos = by(&d, "pot", 0).n("pos");
    let ang = a.x(&format!("d({}.angle)", a.p.id.to_lowercase()));
    println!("pot {pos} angle {ang}");
    assert!((ang - pos * 1.8).abs() < 5.0 || (ang - (180.0 - pos * 1.8)).abs() < 5.0, "{ang}");
    let d = ex("lcd");
    let o = e.tran(&d);
    let r = o.res.unwrap();
    let f = r.frame(&by(&d, "lcd1602", 0).id, r.end);
    println!("{f:?}");
    assert!(format!("{f:?}").contains("Hola Mexicali!"));
    let d = ex("oled");
    let o = e.tran(&d);
    assert!(o.res.unwrap().frames.contains_key(&by(&d, "oled", 0).id));
    let d = ex("neopixel");
    let o = e.tran(&d);
    assert!(o.res.unwrap().frames.contains_key(&by(&d, "neopixel", 0).id));
    let d = ex("hbridge");
    let o = e.tran(&d);
    let r = o.res.unwrap();
    let m = by(&d, "motor", 0);
    let i = r.trace(m, &Sig::X(format!("v(w_{})", m.id.to_lowercase()))).unwrap();
    let s = stats(&r.t, &i);
    assert!(s.max > 50.0 && s.min < -50.0, "{s:?}");
    let d = ex("stepper");
    let o = e.tran(&d);
    let r = o.res.unwrap();
    let m = by(&d, "byj48", 0);
    let i = r.trace(m, &Sig::X(format!("d({}.angle)", m.id.to_lowercase()))).unwrap();
    let s = stats(&r.t, &i);
    println!("byj {s:?}");
    assert!(s.max.abs().max(s.min.abs()) > 20.0);
}
/// The truth table machinery: a full sweep of the inputs in one run.
#[test]
fn truth_table() {
    let mut e = Engine::new();
    let d = ex("logic3");
    let t = cs_core::analysis::truth(&d).unwrap();
    let o = e.solve(&d, Kind::Tran, Some(t.slot * t.rows as f64), t.ev.clone(), HashMap::new());
    let r = o.res.unwrap();
    for k in 0..t.rows {
        let x = (k as f64 + 0.9) * t.slot;
        let v = At::new(&r, &t.outs[0], x).unwrap().v(0) > 2.5;
        let (a, b, c) = (k >> 2 & 1, k >> 1 & 1, k & 1);
        assert_eq!(v, (a & b) == 1 || c == 0, "row {k}")
    }
}
#[test]
fn moving_a_part_keeps_its_nets() {
    for x in examples::all() {
        let d = &x.doc;
        let nets = |d: &Doc| {
            let m = cs_core::compile::nets_of(&d.comps, &d.wires);
            let mut g: HashMap<String, Vec<(String, usize)>> = HashMap::new();
            for p in &d.comps {
                let q = parts::get(&p.ty).unwrap();
                if q.pins.is_empty() {
                    continue;
                }
                for k in 0..q.pins.len() {
                    g.entry(m.of[&q.pin(p, k)].clone()).or_default().push((p.id.clone(), k))
                }
            }
            let mut v: Vec<_> = g
                .into_values()
                .map(|mut v| {
                    v.sort();
                    v
                })
                .collect();
            v.sort();
            v
        };
        let was = nets(d);
        for p in &d.comps {
            for (dx, dy) in [(1, 0), (0, 3), (-2, -1)] {
                let m = wires::moved(d, &[p.id.clone()].into(), &Default::default(), dx, dy);
                let now = nets(&m);
                let lost = was.iter().any(|g| !now.iter().any(|n| g.iter().all(|a| n.contains(a))));
                assert!(!lost, "{}: moving {} by {dx},{dy} breaks a net", x.id, p.id)
            }
        }
        let t = nets(&wires::tidy(d, None));
        assert_eq!(was, t, "{}: tidy changed the nets", x.id)
    }
}

/// The glow of the LED must go with its current: a 200 ms run plays in about six seconds.
#[test]
fn the_glow_follows_the_current() {
    let e = cs_core::examples::all().into_iter().find(|e| e.id == "555").unwrap();
    let r = Engine::new().tran(&e.doc).res.unwrap();
    let led = e.doc.comps.iter().find(|p| p.id == "D1").unwrap();
    let at = |t: f64| cs_core::res::At::new(&r, led, t).unwrap();
    let (mut on, mut off) = (0, 0);
    for k in 60..195 {
        let t = k as f64 * 1e-3;
        // skip the two milliseconds around a change of the output
        if (at(t - 2e-3).i(0) > 5e-3) != (at(t).i(0) > 5e-3) {
            continue;
        }
        let (i, seen) = (at(t).i(0), at(t).ia(0, 0.02));
        assert!((i - seen).abs() < 1e-3, "{t}: {i} {seen}");
        if i > 5e-3 {
            on += 1
        } else {
            off += 1
        }
    }
    assert!(on > 30 && off > 30, "{on} {off}")
}

/// Every chip, fed at its voltage and with a load on the pin its first program moves, swings that pin.
#[test]
fn every_chip_drives_a_real_load() {
    let ids: Vec<String> =
        parts::with(|r| r.defs.values().filter(|d| d.chip.is_some()).map(|d| d.id.to_string()).collect());
    let mut e = Engine::new();
    for id in ids {
        let d = parts::get(&id).unwrap();
        let c = d.chip.clone().unwrap();
        let mut b = Doc { opts: Opts { win: "1".into(), ..Default::default() }, ..Default::default() };
        let tie = |b: &mut Doc, i: usize, k: usize, name: &str| {
            let q = parts::get(&b.comps[i].ty).unwrap().pin(&b.comps[i], k);
            let p = match name {
                "GND" => examples::make("ground", q.0, q.1, 0, &[]),
                _ => examples::make("label", q.0, q.1, 0, &[("name", name)]),
            };
            examples::add(b, p);
        };
        let code = (c.sketches)()[0].1.clone();
        let u = examples::add(&mut b, examples::make(&id, 40, 40, 0, &[("code", &code)]));
        let v = examples::add(&mut b, examples::make("vdc", 0, 0, 1, &[("v", &c.vnom.to_string())]));
        tie(&mut b, v, 0, "alim");
        tie(&mut b, v, 1, "GND");
        for k in c.vcc.iter().chain(&c.rst) {
            tie(&mut b, u, *k, "alim")
        }
        for k in &c.gnd {
            tie(&mut b, u, *k, "GND")
        }
        // find the pin, then load it
        let o = e.tran(&b);
        let out = |l: &parts::Timeline| l.iter().any(|x| x.1 == parts::Drive::High);
        let moved = o.chips.values().next().and_then(|c| c.pins.iter().find(|p| out(p.1)).map(|p| *p.0));
        let g = moved
            .unwrap_or_else(|| panic!("{id}: {:?}", o.chips.values().map(|c| &c.error).collect::<Vec<_>>()));
        let r = examples::add(&mut b, examples::make("resistor", 0, 20, 1, &[("r", "1k")]));
        tie(&mut b, u, c.pin_of(g).unwrap(), "carga");
        tie(&mut b, r, 0, "carga");
        tie(&mut b, r, 1, "GND");
        let o = e.tran(&b);
        let r = o.res.unwrap_or_else(|| panic!("{id}: {} {:?}", o.err, o.log));
        let p = &b.comps[u];
        let (hi, lo) = At::new(&r, p, 0.0).unwrap().peak_v(c.pin_of(g).unwrap(), c.gnd[0]);
        assert!(hi > 0.9 * c.vnom && lo < 0.1, "{id} {}: {lo} {hi}", c.name_of(g))
    }
}

/// The clock example, on the display and over the same bus.
#[test]
fn the_clock_shows_its_time() {
    let e = examples::all().into_iter().find(|e| e.id == "clock").unwrap();
    let r = Engine::new().tran(&e.doc).res.unwrap();
    let l = e.doc.comps.iter().find(|p| p.ty == "lcdi2c").unwrap();
    match r.frame(&l.id, 2.6) {
        Some(parts::Frame::Text(t, _)) => {
            assert_eq!(t[0].trim(), "01/01/2027");
            assert_eq!(t[1].trim(), "12:00:02")
        }
        x => panic!("{x:?}"),
    }
}
