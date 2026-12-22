//! Results that were once wrong, each against a hand calculation.
use cs_cli::Engine;
use cs_core::{analysis, doc::*, examples::make, parts, res::*, theory};

/// A part whose pins are joined to named nodes through net labels, so tests need no geometry.
fn circuit(list: &[(&str, &[(&str, &str)], &[&str])]) -> Doc {
    let mut d = Doc::default();
    for (n, (ty, p, nets)) in list.iter().enumerate() {
        let x = make(ty, 20 + 40 * n as i32, 20, 0, p);
        let def = parts::get(ty).unwrap();
        let mut x = x;
        x.id = format!("{}{}", def.pre, n + 1);
        for (k, net) in nets.iter().enumerate().filter(|q| !q.1.is_empty()) {
            let at = def.pin(&x, k);
            let mut l = if *net == "0" {
                make("ground", at.0, at.1, 0, &[])
            } else {
                make("label", at.0, at.1, 0, &[("name", net)])
            };
            l.id = format!("L{n}x{k}");
            d.comps.push(l)
        }
        d.comps.push(x)
    }
    d
}
fn last(r: &Res, d: &Doc, i: usize, a: usize, b: usize) -> f64 {
    let p: Vec<&Part> = d.comps.iter().filter(|p| !p.id.starts_with('L')).collect();
    At::new(r, p[i], r.end).map(|x| x.v(a) - x.v(b)).unwrap()
}
fn real(d: &Doc, i: usize) -> &Part {
    d.comps.iter().filter(|p| !p.id.starts_with('L')).nth(i).unwrap()
}

#[test]
fn a_dc_sweep_has_its_whole_scale() {
    let d = circuit(&[("vdc", &[("v", "5")], &["a", "0"]), ("resistor", &[("r", "1k")], &["a", "0"])]);
    let o = Engine::new().dc(&d, &real(&d, 0).id, 0.0, 5.0);
    let r = o.res.unwrap();
    assert!(r.t.len() > 100);
    assert!((r.t.last().unwrap() - 5.0).abs() < 1e-6 && r.t[0].abs() < 1e-9);
}

#[test]
fn rms_holds_in_a_long_window() {
    let mut d = circuit(&[
        ("vac", &[("amp", "5"), ("f", "50")], &["a", "0"]),
        ("resistor", &[("r", "1k")], &["a", "0"]),
    ]);
    for w in ["", "1", "5"] {
        d.opts.win = w.into();
        let r = Engine::new().tran(&d).res.unwrap();
        let s = stats(&r.t, &r.pin_v(real(&d, 1), 0));
        assert!((s.rms / 3.5355 - 1.0).abs() < 0.01, "{w}: {}", s.rms);
        assert!((s.freq.unwrap() / 50.0 - 1.0).abs() < 0.005, "{w}: {:?}", s.freq);
        assert!((s.duty.unwrap() - 0.5).abs() < 0.02)
    }
}

#[test]
fn square_wave_distortion() {
    let d = circuit(&[
        ("vpulse", &[("lo", "0"), ("hi", "5"), ("f", "1k"), ("duty", "50")], &["a", "0"]),
        ("resistor", &[("r", "1k")], &["a", "0"]),
    ]);
    let r = Engine::new().tran(&d).res.unwrap();
    let k = analysis::thd(&r.t, &r.pin_v(real(&d, 1), 0), 1000.0).unwrap();
    assert!((k - 0.473).abs() < 0.01, "{k}")
}

#[test]
fn a_regulator_limits_its_current() {
    for (r, v) in [("4", 4.94), ("2", 3.6), ("1m", 0.0018)] {
        let d = circuit(&[
            ("vdc", &[("v", "12")], &["a", "0"]),
            ("vreg", &[("part", "LM7805")], &["a", "o", "0"]),
            ("resistor", &[("r", r)], &["o", "0"]),
        ]);
        let o = Engine::new().tran(&d);
        let got = last(&o.res.unwrap_or_else(|| panic!("{r}: {}", o.err)), &d, 2, 0, 1);
        assert!((got / v - 1.0).abs() < 0.03, "{r}: {got}")
    }
}

#[test]
fn superposition_counts_logic_inputs_and_steps() {
    let d = circuit(&[
        ("rail", &[("v", "5")], &["a"]),
        ("cstep", &[("v0", "2"), ("v1", "3")], &["b"]),
        ("logicin", &[("on", "true")], &["c"]),
        ("resistor", &[("r", "1k")], &["a", "n"]),
        ("resistor", &[("r", "1k")], &["b", "n"]),
        ("resistor", &[("r", "1k")], &["c", "n"]),
        ("resistor", &[("r", "1k")], &["n", "0"]),
    ]);
    let id = real(&d, 6).id.clone();
    let mut e = Engine::new();
    let runs: Vec<_> =
        theory::superposition_runs(&d, &id).unwrap().into_iter().map(|a| e.ask(a.doc, a.kind)).collect();
    let s = theory::superposition(&d, &id, &runs.iter().collect::<Vec<_>>()).unwrap();
    assert_eq!(s.parts.len(), 3);
    assert!(
        (s.parts[0].1 - 1.25).abs() < 0.03 && (s.sum.0 - 3.0).abs() < 0.05 && s.holds,
        "{:?} {:?}",
        s.parts,
        s.sum
    )
}

#[test]
fn a_relay_says_what_its_contacts_do() {
    // 3 V is inside the band: it never pulled in, so it rests
    for (v, on) in [("3", false), ("5", true)] {
        let d = circuit(&[
            ("vdc", &[("v", v)], &["a", "0"]),
            ("relay", &[], &["a", "0", "c", "nc", "no"]),
            ("vdc", &[("v", "5")], &["c", "0"]),
            ("resistor", &[("r", "1k")], &["nc", "0"]),
            ("resistor", &[("r", "1k")], &["no", "0"]),
        ]);
        let r = Engine::new().tran(&d).res.unwrap();
        let p = real(&d, 1);
        let says =
            (parts::get("relay").unwrap().info)(p, &At::new(&r, p, r.end).unwrap())[0].1.contains("NO");
        let flows = last(&r, &d, 4, 0, 1) > 4.0 || last(&r, &d, 3, 0, 1) < 1.0;
        assert_eq!((says, flows), (on, on), "{v} V")
    }
}

#[test]
fn a_blown_fuse_says_so() {
    let mut d = circuit(&[
        ("vdc", &[("v", "10")], &["a", "0"]),
        ("fuse", &[], &["a", "b"]),
        ("resistor", &[("r", "10")], &["b", "0"]),
    ]);
    d.opts.win = "2".into();
    let r = Engine::new().tran(&d).res.unwrap();
    let p = real(&d, 1);
    let at = At::new(&r, p, r.end).unwrap();
    let s = (parts::get("fuse").unwrap().info)(p, &at);
    assert!(at.i(0) < 1e-3, "{}", at.i(0));
    assert!(s[0].1 != "bien", "{s:?}")
}

#[test]
fn formulas_are_checked_before_the_engine_sees_them() {
    use parts::sources::formula;
    for s in
        ["5*sin(2*pi*50*time)*exp(-20*time)", "time < 1m ? 5 : -2.5e-3", "max(0, -t)^2", "", "3k*u(time-1u)"]
    {
        assert!(formula(s).is_ok(), "{s}: {:?}", formula(s))
    }
    for s in ["5*foo(", "sin(", "2+", "foo", "(1", "1)", "max(1)", "1 2", "5*\u{e1}"] {
        assert!(formula(s).is_err(), "{s}")
    }
    let d = circuit(&[("bsrc", &[("expr", "5*foo(")], &["a", "0"]), ("resistor", &[], &["a", "0"])]);
    let o = Engine::new().tran(&d);
    assert!(o.res.is_some(), "{}", o.err)
}
