//! Logic levels between parts of different supplies, and what the review says about them.
use cs_cli::Engine;
use cs_core::{
    check,
    compile::Kind,
    doc::*,
    examples::{add, make},
    export,
    parts::{self, Events},
    res::{At, Res},
};
use std::collections::HashMap;

const HC: &str = "hc";
const HCT: &str = "hct";
struct Bench {
    d: Doc,
    n: i32,
}
impl Bench {
    /// One part under test with its pins tied to named nets.
    fn new(ty: &str, kv: &[(&str, &str)], ties: &[(&str, &str)]) -> Bench {
        let mut b = Bench { d: Doc::default(), n: 1 };
        add(&mut b.d, make(ty, 0, 0, 0, kv));
        let (u, def) = (b.d.comps[0].clone(), parts::get(ty).unwrap());
        for (pin, net) in ties {
            let k = (0..def.pins.len()).find(|k| def.pin_name(*k) == *pin).unwrap();
            b.tie(def.pin(&u, k), net)
        }
        b
    }
    fn tie(&mut self, q: Pt, net: &str) {
        add(&mut self.d, make("label", q.0, q.1, 0, &[("name", net)]));
    }
    /// Another part whose first pin goes to `net` and the second, if it has one, to ground.
    fn with(mut self, ty: &str, kv: &[(&str, &str)], net: &str) -> Bench {
        let y = 40 * self.n;
        self.n += 1;
        let i = add(&mut self.d, make(ty, 40, y, 0, kv));
        let (p, def) = (self.d.comps[i].clone(), parts::get(ty).unwrap());
        self.tie(def.pin(&p, 0), net);
        if def.pins.len() > 1 {
            let q = def.pin(&p, 1);
            add(&mut self.d, make("ground", q.0, q.1, 0, &[]));
        }
        self
    }
    fn solve(&self, end: f64) -> Res {
        let o = Engine::new().solve(&self.d, Kind::Tran, Some(end), Events::new(), HashMap::new());
        o.res.unwrap_or_else(|| panic!("{} {:?}", o.err, o.log))
    }
    /// Voltage of a pin at the end, and what the review says.
    fn ask(&self, pin: &str, end: f64) -> (f64, Vec<String>) {
        let (u, r) = (&self.d.comps[0], self.solve(end));
        let a = At::new(&r, u, end * 0.999).unwrap();
        let k = (0..a.d.pins.len()).find(|k| a.d.pin_name(*k) == pin).unwrap();
        let say = check::after(&self.d, &r).into_iter().filter(|i| i.id == u.id).map(|i| i.text).collect();
        (a.v(k), say)
    }
}
fn not(vdd: &str, fam: &str, input: &str) -> (f64, Vec<String>) {
    Bench::new("not", &[("vdd", vdd), ("fam", fam)], &[("IN", "a"), ("OUT", "q")])
        .with("rail", &[("v", input)], "a")
        .ask("OUT", 1e-3)
}

#[test]
fn a_gate_gives_the_voltage_of_its_supply() {
    for (vdd, want) in [("5", 5.0), ("3.3", 3.3), ("2", 2.0)] {
        for fam in ["ideal", HC] {
            let v = not(vdd, fam, "0").0;
            assert!((v - want).abs() < 0.02, "{fam} at {vdd} V gives {v} V")
        }
    }
}
/// The case of a 3.3 V chip driving a gate: fine for an HCT, not guaranteed for an HC at 5 V.
#[test]
fn the_review_knows_what_each_family_needs() {
    let (v, say) = not("5", HC, "3.3");
    assert!(v < 0.1, "it usually works, which is the trap: {v}");
    assert!(
        say.len() == 1 && say[0].contains("3.3 V") && say[0].contains("3.5 V") && say[0].contains("HCT"),
        "{say:?}"
    );
    let (v, say) = not("5", HCT, "3.3");
    assert!(v < 0.1 && say.is_empty(), "{v} {say:?}");
    let (v, say) = not("3.3", HC, "3.3");
    assert!(v < 0.1 && say.is_empty(), "{v} {say:?}");
    let (_, say) = not("5", "ideal", "3.3");
    assert!(say.is_empty(), "ideal gates do not complain: {say:?}");
    // 5 V into a gate at 3.3 V, and supplies the family is not made for
    assert!(not("3.3", HC, "5").1[0].contains("más que su alimentación"));
    assert!(not("3.3", HCT, "3.3").1[0].contains("4.5 V"));
    assert!(not("9", HC, "9").1[0].contains("6 V"));
}
/// A signal that only passes through the forbidden zone on its edges is a good signal.
#[test]
fn edges_are_not_a_problem() {
    for f in ["100", "10k"] {
        let b =
            Bench::new("not", &[("fam", HC)], &[("IN", "a"), ("OUT", "q")]).with("clock", &[("f", f)], "a");
        assert_eq!(
            b.ask("OUT", 20.0 / f.replace('k', "000").parse::<f64>().unwrap()).1,
            Vec::<String>::new(),
            "{f} Hz"
        )
    }
}
/// Before these levels existed a 3.0 V clock did nothing to a flip-flop, and a 74HC595 at 3.3 V gave 5 V.
#[test]
fn low_supplies_that_used_to_fail() {
    for v in ["3", "2.5"] {
        let b = Bench::new("dff", &[("vdd", v), ("fam", HC)], &[("D", "d"), (">CK", "c"), ("Q", "q")])
            .with("rail", &[("v", v)], "d")
            .with("clock", &[("f", "1k"), ("vdd", v)], "c");
        let q = b.ask("Q", 5.9e-3).0;
        assert!((q - v.parse::<f64>().unwrap()).abs() < 0.05, "{v} V: Q = {q}")
    }
    let b = |vcc: &str, sig: &str| {
        Bench::new(
            "hc595",
            &[],
            &[
                ("VCC", "p"),
                ("GND", "0v"),
                ("SER", "h"),
                ("SRCLR", "h"),
                ("OE", "0v"),
                ("SRCLK", "c"),
                ("RCLK", "c"),
                ("QA", "a"),
            ],
        )
        .with("rail", &[("v", vcc)], "p")
        .with("rail", &[("v", sig)], "h")
        .with("rail", &[("v", "0")], "0v")
        .with("clock", &[("f", "1k"), ("vdd", sig)], "c")
        .ask("QA", 5.9e-3)
    };
    let (v, say) = b("3.3", "3.3");
    assert!((v - 3.3).abs() < 0.05 && say.is_empty(), "{v} {say:?}");
    let (v, say) = b("5", "3.3");
    assert!((v - 5.0).abs() < 0.05 && say.len() == 1, "works, with a warning: {v} {say:?}")
}
/// A file from before has neither supply nor family: it must simulate line for line like an ideal part at 5 V.
#[test]
fn older_files_stay_the_same() {
    let ids: Vec<String> =
        parts::with(|r| r.defs.values().filter(|d| d.param("vdd").is_some()).map(|d| d.id.clone()).collect());
    assert!(ids.len() > 30, "{}", ids.len());
    let body = |d: &Doc| export::netlist(d).lines().skip(1).map(String::from).collect::<Vec<_>>();
    for id in ids {
        let d = parts::get(&id).unwrap();
        let mut b = Bench::new(&id, &[], &[]);
        let u = b.d.comps[0].clone();
        for k in 0..d.pins.len() {
            b.tie(d.pin(&u, k), &format!("n{k}"))
        }
        let new = body(&b.d);
        b.d.comps[0].p.remove("vdd");
        b.d.comps[0].p.remove("fam");
        assert_eq!(new, body(&b.d), "{id}");
        assert!(
            !new.iter().any(|l| l.contains("5*(0.5+0.5*tanh((v(")
                && l.starts_with(&format!("b_{}i", u.id.to_lowercase()))),
            "{id} adds nodes at 5 V"
        )
    }
}
