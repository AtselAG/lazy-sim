//! Every built-in model must give back, in ngspice, the datasheet point it was derived from (tools/data/*.csv).
use cs_cli::Engine;
use cs_core::real;
use std::collections::HashMap;
type Row = HashMap<String, String>;
fn table(name: &str) -> Vec<Row> {
    let s = std::fs::read_to_string(format!("{}/../../tools/data/{name}.csv", env!("CARGO_MANIFEST_DIR")))
        .unwrap();
    let mut l = s.lines();
    let head: Vec<&str> = l.next().unwrap().split(',').collect();
    l.map(|l| head.iter().zip(l.split(',')).map(|(a, b)| (a.to_string(), b.to_string())).collect()).collect()
}
/// A cell as a number; "a..b" is a range and stands for its geometric mean.
fn n(r: &Row, k: &str) -> f64 {
    let s = &r[k];
    match s.split_once("..") {
        Some((a, b)) => (a.parse::<f64>().unwrap() * b.parse::<f64>().unwrap()).sqrt(),
        None => s.parse().unwrap_or_else(|_| panic!("{} {k}: '{s}'", r["name"])),
    }
}
fn has(r: &Row, k: &str) -> bool {
    !r[k].is_empty()
}
struct Bench {
    e: Engine,
    bad: Vec<String>,
    count: usize,
}
impl Bench {
    /// Solve the operating point of `body` with the part's model as `mx` and return one node or current.
    fn op(&mut self, r: &Row, body: &str, out: &str) -> f64 {
        let db = real::db();
        let p = &db.list[real::find(&r["name"]).expect(&r["name"])];
        let raw = self.e.run(&format!("point\n{body}\n{}\n.option reltol=1e-6\n.op\n.end", p.spice("mx")));
        raw.names
            .iter()
            .position(|x| x == out)
            .map_or_else(|| panic!("{}: {:?}", r["name"], raw.errors), |i| raw.re[i][0])
    }
    fn near(&mut self, r: &Row, what: &str, got: f64, want: f64, tol: f64) {
        self.count += 1;
        if !((got / want - 1.0).abs() <= tol) {
            self.bad.push(format!("{} {what}: {got:.4} instead of {want:.4}", r["name"]))
        }
    }
}
#[test]
fn models_match_their_datasheet_point() {
    let mut b = Bench { e: Engine::new(), bad: vec![], count: 0 };
    for r in table("diodes") {
        for k in ["1", "2"] {
            let v = b.op(&r, &format!("i1 0 a {}\nd1 a 0 mx", n(&r, &format!("if{k}"))), "v(a)");
            b.near(&r, "VF", v, n(&r, &format!("vf{k}")), 0.05)
        }
    }
    for r in table("leds") {
        let v = b.op(&r, &format!("i1 0 a {}\nd1 a 0 mx", n(&r, "if")), "v(a)");
        b.near(&r, "VF", v, n(&r, "vf"), 0.05)
    }
    for r in table("zeners") {
        let izt = n(&r, "izt_ma") * 1e-3;
        let at = |b: &mut Bench, i: f64| b.op(&r, &format!("i1 0 a {i}\nd1 0 a mx"), "v(a)");
        let (v, lo, hi) = (at(&mut b, izt), at(&mut b, izt * 0.95), at(&mut b, izt * 1.05));
        b.near(&r, "VZ", v, n(&r, "vz"), 0.05);
        b.near(&r, "ZZT", (hi - lo) / (0.1 * izt), n(&r, "zzt"), 0.15);
        let v = b.op(&r, &format!("i1 0 a {}\nd1 a 0 mx", n(&r, "if")), "v(a)");
        b.near(&r, "VF", v, n(&r, "vf"), 0.05);
    }
    for r in table("bjts") {
        let s = if r["type"] == "pnp" { -1.0 } else { 1.0 };
        let (ic, vce) = (n(&r, "ic"), n(&r, "vce"));
        // the base current of the datasheet point, then read the collector current it gives
        let i =
            b.op(&r, &format!("vc c 0 {}\nib 0 b {}\nq1 c b 0 mx", s * vce, s * ic / n(&r, "hfe")), "i(vc)");
        b.near(&r, "hFE", i.abs(), ic, 0.15);
        let v = b.op(
            &r,
            &format!("ic 0 c {}\nib 0 b {}\nq1 c b 0 mx", s * n(&r, "ic_sat"), s * n(&r, "ib_sat")),
            "v(c)",
        );
        b.near(&r, "VCE(sat)", v.abs(), n(&r, "vcesat"), 0.15);
    }
    for r in table("mosfets") {
        let s = if r["type"] == "pmos" { -1.0 } else { 1.0 };
        let i = n(&r, "id_rds");
        let v = b.op(&r, &format!("i1 0 d {}\nvg g 0 {}\nm1 d g 0 mx", s * i, s * n(&r, "vgs")), "v(d)");
        b.near(&r, "RDS(on)", v.abs() / i, n(&r, "rds"), 0.15)
    }
    for r in table("jfets") {
        let s = if r["type"] == "pjf" { -1.0 } else { 1.0 };
        if has(&r, "idss") {
            let i = b.op(&r, &format!("vd d 0 {}\nj1 d 0 0 mx", s * 15.0), "i(vd)");
            b.near(&r, "IDSS", i.abs(), n(&r, "idss"), 0.15)
        }
        if has(&r, "rds") {
            let i = b.op(&r, &format!("vd d 0 {}\nj1 d 0 0 mx", s * 0.05), "i(vd)");
            b.near(&r, "rDS(on)", 0.05 / i.abs(), n(&r, "rds"), 0.15)
        }
    }
    println!("{} datasheet points checked", b.count);
    assert!(b.bad.is_empty(), "{} of {}\n{}", b.bad.len(), b.count, b.bad.join("\n"));
}
/// Ratings of the built-in parts reach the review.
#[test]
fn exceeding_a_mosfet_or_zener_current_is_reported() {
    use cs_core::{
        check::Level,
        doc::*,
        examples::{add, make},
        parts, wires,
    };
    let mut e = Engine::new();
    let mut bad = |ty: &str, part: &str, r: &str, gate: bool| -> Vec<String> {
        // supply -> resistor -> part -> ground
        let mut d = Doc { opts: Opts { win: "1m".into(), ..Default::default() }, ..Default::default() };
        let v = add(&mut d, make("vdc", 0, 10, 1, &[("v", "24")]));
        let rr = add(&mut d, make("resistor", 10, 4, 0, &[("r", r), ("pw", "1000")]));
        let x = add(&mut d, make(ty, 20, 12, 0, &[("part", part)]));
        let g = add(&mut d, make("ground", 0, 20, 0, &[]));
        let mut j = vec![((v, 0), (rr, 0)), ((v, 1), (g, 0))];
        if gate {
            let h = add(&mut d, make("vdc", 14, 16, 1, &[("v", "10")]));
            let g2 = add(&mut d, make("ground", 14, 24, 0, &[]));
            j.extend([((rr, 1), (x, 1)), ((x, 2), (g, 0)), ((h, 0), (x, 0)), ((h, 1), (g2, 0))])
        } else {
            j.extend([((rr, 1), (x, 1)), ((x, 0), (g, 0))])
        }
        for (a, b) in j {
            let q = |c: (usize, usize)| {
                let p = &d.comps[c.0];
                parts::get(&p.ty).unwrap().pin(p, c.1)
            };
            let (a, b) = (q(a), q(b));
            wires::connect(&mut d, a, b, 0)
        }
        let o = e.tran(&d);
        assert!(o.res.is_some(), "{}", o.err);
        let id = d.comps[x].id.clone();
        o.issues.iter().filter(|i| i.id == id && i.level != Level::Tip).map(|i| i.text.clone()).collect()
    };
    assert_eq!(bad("nmos", "2N7000", "1k", true), Vec::<String>::new());
    let m = bad("nmos", "2N7000", "20", true);
    assert!(m.iter().any(|s| s.contains("200 mA")), "{m:?}");
    assert_eq!(bad("zener", "1N4733A", "1k", false), Vec::<String>::new());
    let z = bad("zener", "1N4733A", "47", false);
    assert!(z.iter().any(|s| s.contains("196 mA")), "{z:?}");
    let u = bad("nmos", "NOPE123", "1k", true);
    assert!(u.iter().any(|s| s.contains("NOPE123")), "{u:?}");
}
/// A coil switched by PWM is where MOSFET models tend to fail: try each one with several flyback diodes.
#[test]
fn every_n_mosfet_can_switch_a_motor() {
    let mut e = Engine::new();
    let d = cs_core::examples::all().into_iter().find(|x| x.id == "mosfet").unwrap().doc;
    let mut bad = vec![];
    let names: Vec<&str> = real::db().list.iter().filter(|r| r.kind == "nmos").map(|r| r.name).collect();
    assert!(names.len() > 10);
    for m in names {
        for k in ["1N5819", "1N5822", "1N4007"] {
            let mut d = d.clone();
            for p in &mut d.comps {
                let n = match p.ty.as_str() {
                    "nmos" => m,
                    "schottky" => k,
                    _ => continue,
                };
                p.p.insert("part".into(), n.into());
            }
            let o = e.tran(&d);
            if o.res.is_none() {
                bad.push(format!("{m} with {k}: {}", o.err))
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
