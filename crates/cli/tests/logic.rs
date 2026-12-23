//! Every logic block against a model in Rust, solved by ngspice with its inputs driven step by step.
use cs_cli::Engine;
use cs_core::{
    boolean::{build_circuit, parse_expr},
    compile::Kind,
    doc::*,
    examples,
    parts::{self, logic::OPS, Events},
    res::At,
};
use std::{cell::Cell, collections::HashMap};
const SLOT: f64 = 1e-3;
// supply and family of the part under test; its inputs come at the same voltage
thread_local! { static AT: Cell<(&'static str, &'static str)> = const { Cell::new(("5", "ideal")) }; }
fn vdd() -> f64 {
    AT.with(|a| a.get().0.parse().unwrap())
}
/// Drive the named pins of one part with a row of levels per slot; the levels of `outs` near the end of each slot come back.
fn run(ty: &str, kv: &[(&str, &str)], ins: &[&str], outs: &[&str], rows: &[Vec<u32>]) -> Vec<Vec<f64>> {
    let mut d = Doc::default();
    let (v, fam) = AT.with(|a| a.get());
    examples::add(&mut d, examples::make(ty, 0, 0, 0, &[kv, &[("vdd", v), ("fam", fam)]].concat()));
    let u = d.comps[0].clone();
    let def = parts::get(ty).unwrap();
    let pin =
        |n: &str| (0..def.pins.len()).find(|k| def.pin_name(*k) == n).unwrap_or_else(|| panic!("{ty} {n}"));
    let mut ev = Events::new();
    for (k, n) in ins.iter().enumerate() {
        let y = 100 + 4 * k as i32;
        let i = examples::add(&mut d, examples::make("logicin", 0, y, 0, &[("vdd", v)]));
        let q = def.pin(&u, pin(n));
        for (x, y) in [(2, y), q] {
            examples::add(&mut d, examples::make("label", x, y, 0, &[("name", &format!("n_{n}"))]));
        }
        let mut s: Vec<(f64, f64)> = vec![];
        for (r, row) in rows.iter().enumerate() {
            if s.last().map_or(true, |l| l.1 != row[k] as f64) {
                s.push((r as f64 * SLOT, row[k] as f64))
            }
        }
        d.comps[i].p.insert("on".into(), (rows[0][k] == 1).into());
        ev.insert(format!("{}.on", d.comps[i].id.to_lowercase()), s);
    }
    let o = Engine::new().solve(&d, Kind::Tran, Some(rows.len() as f64 * SLOT), ev, HashMap::new());
    let r = o.res.unwrap_or_else(|| panic!("{ty}: {} {:?}", o.err, o.log));
    println!("{ty}: {} rows in {:.0} ms", rows.len(), o.ms);
    (0..rows.len())
        .map(|k| {
            let a = At::new(&r, &u, (k as f64 + 0.9) * SLOT).unwrap();
            outs.iter().map(|n| a.v(pin(n))).collect()
        })
        .collect()
}
/// Outputs must be clean: 0 V or the supply.
fn logic(v: &[f64]) -> Vec<u32> {
    v.iter()
        .map(|x| {
            assert!(*x < 0.2 || (*x > 0.96 * vdd() && *x < 1.01 * vdd()), "{x} V is not a logic level");
            (*x > 0.5 * vdd()) as u32
        })
        .collect()
}
fn num(b: &[u32]) -> u32 {
    b.iter().enumerate().map(|(k, b)| b << k).sum()
}
fn bits(v: u32, n: usize) -> Vec<u32> {
    (0..n).map(|k| v >> k & 1).collect()
}
fn cat(v: &[&[u32]]) -> Vec<u32> {
    v.concat()
}
/// Each step becomes two slots, clock low and clock high; the result is what the outputs say after the edge.
fn clocked(ty: &str, kv: &[(&str, &str)], ins: &[&str], outs: &[&str], steps: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let mut i = ins.to_vec();
    i.push(">CK");
    let rows: Vec<Vec<u32>> = steps.iter().flat_map(|s| [cat(&[s, &[0]]), cat(&[s, &[1]])]).collect();
    run(ty, kv, &i, outs, &rows).chunks(2).map(|c| logic(&c[1])).collect()
}
fn rnd() -> impl Fn(u32) -> u32 {
    let s = Cell::new(12345u32);
    move |n| {
        s.set(s.get().wrapping_mul(1103515245).wrapping_add(12345));
        (s.get() >> 16) % n
    }
}

#[test]
fn mux_and_demux() {
    let rows: Vec<Vec<u32>> = (0..64).map(|r| bits(r, 6)).collect();
    for (r, o) in rows.iter().zip(run("mux4", &[], &["0", "1", "2", "3", "S0", "S1"], &["Y"], &rows)) {
        assert_eq!(logic(&o)[0], r[num(&r[4..]) as usize], "{r:?}")
    }
    let rows: Vec<Vec<u32>> = (0..8).map(|r| bits(r, 3)).collect();
    for (r, o) in rows.iter().zip(run("demux4", &[], &["S0", "S1", "E"], &["Y0", "Y1", "Y2", "Y3"], &rows)) {
        assert_eq!(num(&logic(&o)), r[2] << num(&r[..2]), "{r:?}")
    }
}
const AB: [&str; 8] = ["A0", "A1", "A2", "A3", "B0", "B1", "B2", "B3"];
#[test]
fn comparator_every_pair() {
    let rows: Vec<Vec<u32>> = (0..256).map(|r| bits(r, 8)).collect();
    for (r, o) in run("cmp4", &[], &AB, &["A>B", "A=B", "A<B"], &rows).iter().enumerate() {
        let (a, b) = (r & 15, r >> 4);
        assert_eq!(logic(o), [(a > b) as u32, (a == b) as u32, (a < b) as u32], "{a} {b}")
    }
}
#[test]
fn alu_all_operations() {
    let mut ops = vec![];
    let r = rnd();
    for op in 0..OPS.len() as u32 {
        for (a, b) in [(0, 0), (15, 15), (15, 1), (0, 1), (8, 8), (5, 10), (9, 4), (4, 9)]
            .into_iter()
            .chain((0..24).map(|_| (r(16), r(16))))
        {
            ops.push((op, a, b))
        }
    }
    let rows: Vec<Vec<u32>> =
        ops.iter().map(|(o, a, b)| cat(&[&bits(*a, 4), &bits(*b, 4), &bits(*o, 3)])).collect();
    let mut ins = AB.to_vec();
    ins.extend(["OP0", "OP1", "OP2"]);
    for ((op, a, b), o) in ops.iter().zip(run("alu4", &[], &ins, &["F0", "F1", "F2", "F3", "C", "Z"], &rows))
    {
        let o = logic(&o);
        let x = match op {
            0 => a + b,
            1 => a + 16 - b,
            2 => a & b,
            3 => a | b,
            4 => a ^ b,
            5 => 15 - a,
            6 => a << 1,
            _ => *b,
        };
        assert_eq!((num(&o[..4]), o[4], o[5]), (x & 15, x >> 4, (x & 15 == 0) as u32), "op {op} a {a} b {b}")
    }
}
const Q: [&str; 4] = ["Q0", "Q1", "Q2", "Q3"];
#[test]
fn register_loads_holds_and_resets() {
    let r = rnd();
    let steps: Vec<Vec<u32>> =
        (0..40).map(|_| cat(&[&bits(r(16), 4), &[r(2), (r(6) == 0) as u32]])).collect();
    let mut q = 0;
    for (s, o) in steps.iter().zip(clocked("reg4", &[], &["D0", "D1", "D2", "D3", "LD", "RST"], &Q, &steps)) {
        if s[5] == 1 {
            q = 0
        } else if s[4] == 1 {
            q = num(&s[..4])
        }
        assert_eq!(num(&o), q, "{s:?}")
    }
}
#[test]
fn register_ignores_the_input_while_the_clock_is_high() {
    let rows =
        [[0, 0], [1, 0], [1, 1], [0, 1], [0, 0], [0, 1], [1, 1]].map(|r| cat(&[&[r[0]; 4], &[1, r[1]]]));
    let o = run("reg4", &[], &["D0", "D1", "D2", "D3", "LD", ">CK"], &Q, &rows);
    assert_eq!(o.iter().map(|o| num(&logic(o))).collect::<Vec<_>>(), [0, 0, 15, 15, 15, 0, 0])
}
#[test]
fn shift_register() {
    let r = rnd();
    let steps: Vec<Vec<u32>> = (0..32).map(|_| vec![r(2), (r(10) == 0) as u32]).collect();
    let mut q = 0;
    for (s, o) in steps.iter().zip(clocked("shift4", &[], &["SI", "RST"], &Q, &steps)) {
        q = if s[1] == 1 { 0 } else { (q << 1 | s[0]) & 15 };
        assert_eq!(num(&o), q, "{s:?}")
    }
}
#[test]
fn up_down_counter() {
    let r = rnd();
    let mut steps = vec![vec![1, 1, 0]; 18];
    steps.extend(vec![vec![0, 1, 0]; 20]);
    steps.extend((0..30).map(|_| vec![r(2), (r(4) > 0) as u32, (r(10) == 0) as u32]));
    let mut q = 0;
    for (s, o) in steps.iter().zip(clocked("updown4", &[], &["UP", "EN", "RST"], &Q, &steps)) {
        if s[2] == 1 {
            q = 0
        } else if s[1] == 1 {
            q = (q + if s[0] == 1 { 1 } else { 15 }) & 15
        }
        assert_eq!(num(&o), q, "{s:?}")
    }
}
const RAM: [&str; 9] = ["A0", "A1", "A2", "A3", "D0", "D1", "D2", "D3", "WE"];
#[test]
fn ram_writes_and_reads_back() {
    // initial contents, then a write to every address, then a full read, then random traffic
    let init = "FEDCBA9876543210";
    let r = rnd();
    let mut st: Vec<(u32, u32, u32)> = (0..16).map(|a| (a, 5, 0)).collect();
    st.extend((0..16).map(|a| (a, (a * 7 + 3) & 15, 1)));
    st.extend((0..16).rev().map(|a| (a, 9, 0)));
    st.extend((0..60).map(|_| (r(16), r(16), r(2))));
    let steps: Vec<Vec<u32>> = st.iter().map(|(a, d, w)| cat(&[&bits(*a, 4), &bits(*d, 4), &[*w]])).collect();
    let mut m: Vec<u32> = (0..16).map(|k| 15 - k).collect();
    for (k, ((a, d, w), o)) in
        st.iter().zip(clocked("ram16x4", &[("data", init)], &RAM, &Q, &steps)).enumerate()
    {
        if *w == 1 {
            m[*a as usize] = *d
        }
        assert_eq!(num(&o), m[*a as usize], "step {k}: a {a} d {d} we {w}")
    }
}
#[test]
fn ram_only_writes_on_the_edge() {
    // address, data and WE move while the clock is high: nothing else may change
    let row = |a: u32, d: u32, we: u32, ck: u32| cat(&[&bits(a, 4), &bits(d, 4), &[we, ck]]);
    let rows = vec![
        row(2, 7, 1, 0),
        row(2, 7, 1, 1),
        row(3, 7, 1, 1),
        row(3, 9, 1, 1),
        row(3, 9, 0, 1),
        row(3, 9, 0, 0),
        row(3, 9, 0, 1),
        row(3, 9, 1, 1),
        row(3, 9, 0, 0),
        row(2, 9, 0, 0),
        row(3, 0, 0, 0),
    ];
    let mut ins = RAM.to_vec();
    ins.push(">CK");
    let o: Vec<u32> = run("ram16x4", &[], &ins, &Q, &rows).iter().map(|o| num(&logic(o))).collect();
    assert_eq!(o, [0, 7, 0, 0, 0, 0, 0, 0, 0, 7, 0]);
}
#[test]
fn rom_reads_its_text() {
    let rows: Vec<Vec<u32>> = (0..16).map(|r| bits(r, 4)).collect();
    let outs = ["D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7"];
    for (txt, want) in [
        (
            "3F 06 5B 4F 66 6D 7D 07 7F 6F 77 7C 39 5E 79 71",
            vec![0x3f, 6, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 7, 0x7f, 0x6f, 0x77, 0x7c, 0x39, 0x5e, 0x79, 0x71],
        ),
        ("FF00a5", vec![0xff, 0, 0xa5]),
        ("0x1, 0x80", vec![1, 0x80]),
    ] {
        for (k, o) in
            run("rom16x8", &[("data", txt)], &["A0", "A1", "A2", "A3"], &outs, &rows).iter().enumerate()
        {
            assert_eq!(num(&logic(o)), want.get(k).copied().unwrap_or(0), "{txt} at {k}")
        }
    }
    use parts::logic::contents;
    assert!(contents("0123456789ABCDEF", 1).1 && contents("", 2).1 && contents("1 2 3", 2).1);
    assert!(!contents("0123456789ABCDEF0", 1).1 && !contents("G1", 2).1 && !contents("123", 2).1);
}
/// Two buffers share a wire: the enabled one wins, and with none enabled a pull-down does.
#[test]
fn tristate_bus() {
    let mut d = Doc::default();
    let mut ev = Events::new();
    let put = |d: &mut Doc, ty: &str, x: i32, y: i32, l: &[((i32, i32), &str)], kv: &[(&str, &str)]| {
        let i = examples::add(d, examples::make(ty, x, y, 0, kv));
        for (q, n) in l {
            examples::add(d, examples::make("label", x + q.0, y + q.1, 0, &[("name", n)]));
        }
        i
    };
    for (k, n) in ["a", "ea", "b", "eb"].iter().enumerate() {
        let i = put(&mut d, "logicin", 0, 8 * k as i32, &[((2, 0), n)], &[]);
        ev.insert(
            format!("{}.on", d.comps[i].id.to_lowercase()),
            (0..16).map(|r| (r as f64 * SLOT, (r >> k & 1) as f64)).collect(),
        );
    }
    put(&mut d, "tribuf", 20, 10, &[((-2, 0), "a"), ((0, -2), "ea"), ((2, 0), "bus")], &[]);
    put(&mut d, "tribuf", 20, 30, &[((-2, 0), "b"), ((0, -2), "eb"), ((2, 0), "bus")], &[]);
    put(&mut d, "resistor", 40, 0, &[((-2, 0), "bus"), ((2, 0), "gnd")], &[("r", "10k")]);
    let p = put(&mut d, "probe", 40, 10, &[((-2, 0), "bus")], &[]);
    let r = Engine::new().solve(&d, Kind::Tran, Some(16.0 * SLOT), ev, HashMap::new()).res.unwrap();
    for k in 0..16 {
        let v = At::new(&r, &d.comps[p], (k as f64 + 0.9) * SLOT).unwrap().v(0);
        let (a, ea, b, eb) = (k & 1, k >> 1 & 1, k >> 2 & 1, k >> 3 & 1);
        let want = match (ea, eb) {
            (0, 0) => 0.0,
            (1, 0) => 5.0 * a as f64,
            (0, 1) => 5.0 * b as f64,
            _ => 2.5 * (a + b) as f64,
        };
        assert!((v - want).abs() < 0.15, "row {k}: {v} V, expected {want}")
    }
}
const GATES: [(&str, fn(u32, u32) -> u32); 6] = [
    ("and", |a, b| a & b),
    ("or", |a, b| a | b),
    ("nand", |a, b| 1 - (a & b)),
    ("nor", |a, b| 1 - (a | b)),
    ("xor", |a, b| a ^ b),
    ("xnor", |a, b| 1 - (a ^ b)),
];
/// Every digital part does the same job at other supplies, and gives the voltage of its own.
#[test]
fn every_block_works_at_other_supplies() {
    for at in [("3.3", "ideal"), ("3.3", "hc"), ("2", "hc"), ("5", "hct")] {
        AT.with(|a| a.set(at));
        let rows: Vec<Vec<u32>> = (0..4).map(|r| bits(r, 2)).collect();
        for (ty, f) in GATES {
            for (r, o) in rows.iter().zip(run(ty, &[], &["A", "B"], &["OUT"], &rows)) {
                assert_eq!(logic(&o)[0], f(r[0], r[1]), "{ty} {r:?} {at:?}")
            }
        }
        for (ty, want) in [("buf", [0, 1, 0]), ("not", [1, 0, 1]), ("schmitt", [0, 1, 0])] {
            let o = run(ty, &[], &["IN"], &["OUT"], &[vec![0], vec![1], vec![0]]);
            assert_eq!(o.iter().map(|o| logic(o)[0]).collect::<Vec<_>>(), want, "{ty} {at:?}")
        }
        for (ty, pins) in [("dff", vec!["D"]), ("tff", vec!["T"]), ("jkff", vec!["J", "K"])] {
            let steps: Vec<Vec<u32>> = [1, 0, 1, 1].map(|x| vec![x; pins.len()]).to_vec();
            let want = if ty == "dff" { [1, 0, 1, 1] } else { [1, 1, 0, 1] };
            let o = clocked(ty, &[], &pins, &["Q", "Q̄"], &steps);
            assert_eq!(o, want.map(|q| vec![q, 1 - q]), "{ty} {at:?}")
        }
        let count = clocked("counter4", &[], &["RST"], &Q, &vec![vec![0]; 18]);
        assert_eq!(
            count.iter().map(|o| num(o)).collect::<Vec<_>>(),
            (1..19).map(|k| k & 15).collect::<Vec<_>>()
        );
        mux_and_demux();
        register_loads_holds_and_resets();
        register_ignores_the_input_while_the_clock_is_high();
        shift_register();
        up_down_counter();
        ram_only_writes_on_the_edge();
        rom_reads_its_text()
    }
    // the slow ones, once each
    AT.with(|a| a.set(("3.3", "hc")));
    comparator_every_pair();
    alu_all_operations();
    ram_writes_and_reads_back()
}
#[test]
fn generated_circuits_match_their_expression() {
    let mut e = Engine::new();
    for x in [
        "A·B + C'",
        "A*B+!C",
        "(A xor B) & C",
        "F = (A nand B) nor C",
        "A",
        "A'",
        "ABCD + A'B'C'D' + (A xnor C)",
        "(A + B')(B + C')(C + D')(D + A')",
        "S1'S0'A + S1'S0 B + S1 S0'C + S1 S0 D",
    ] {
        let (n, m) = parse_expr(x).unwrap();
        let d = build_circuit(x).unwrap();
        let t = cs_core::analysis::truth(&d).unwrap();
        assert_eq!(t.ins.iter().map(|p| p.s("name")).collect::<Vec<_>>(), n);
        let r = e
            .solve(&d, Kind::Tran, Some(t.slot * t.rows as f64), t.ev.clone(), HashMap::new())
            .res
            .unwrap_or_else(|| panic!("{x}"));
        let got: Vec<usize> = (0..t.rows)
            .filter(|k| logic(&[At::new(&r, &t.outs[0], (*k as f64 + 0.9) * t.slot).unwrap().v(0)])[0] == 1)
            .collect();
        assert_eq!(got, m, "{x}")
    }
}
fn ex(id: &str) -> Doc {
    examples::all().into_iter().find(|e| e.id == id).unwrap().doc
}
fn id(d: &Doc, name: &str) -> String {
    d.comps.iter().find(|p| p.ty == "logicin" && p.s("name") == name).unwrap().id.to_lowercase()
}
fn value(r: &cs_core::res::Res, d: &Doc, ty: &str, k: usize, from: usize, n: usize, t: f64) -> u32 {
    let p = d.comps.iter().filter(|p| p.ty == ty).nth(k).unwrap();
    let a = At::new(r, p, t).unwrap();
    num(&logic(&(from..from + n).map(|k| a.v(k)).collect::<Vec<_>>()))
}
#[test]
fn examples_do_what_they_say() {
    let mut e = Engine::new();
    let none = HashMap::new;
    let d = ex("alu");
    let ev = Events::from([(format!("{}.on", id(&d, "OP0")), vec![(0.0, 0.0), (5e-3, 1.0)])]);
    let r = e.solve(&d, Kind::Tran, None, ev, none()).res.unwrap();
    assert_eq!((value(&r, &d, "hexdisp", 0, 0, 4, 4e-3), value(&r, &d, "hexdisp", 0, 0, 4, 9e-3)), (13, 5));
    let d = ex("addsub");
    let ev = Events::from([(format!("{}.on", id(&d, "M")), vec![(0.0, 0.0), (5e-3, 1.0)])]);
    let r = e.solve(&d, Kind::Tran, None, ev, none()).res.unwrap();
    assert_eq!((value(&r, &d, "hexdisp", 0, 0, 4, 4e-3), value(&r, &d, "hexdisp", 0, 0, 4, 9e-3)), (13, 5));
    // 100 Hz clock with edges at 5, 15, 25 ms: write between 10 and 20 ms only
    let d = ex("ram");
    let ev = Events::from([(format!("{}.on", id(&d, "WE")), vec![(0.0, 0.0), (10e-3, 1.0), (20e-3, 0.0)])]);
    let o = e.solve(&d, Kind::Tran, None, ev, none());
    println!("ram example: {:.0} ms", o.ms);
    let r = o.res.unwrap();
    assert_eq!([9e-3, 14e-3, 19e-3, 39e-3].map(|t| value(&r, &d, "hexdisp", 0, 0, 4, t)), [3, 3, 10, 10]);
    let d = ex("regbank");
    let on = |n: &str, t: f64| (format!("{}.on", id(&d, n)), vec![(0.0, 0.0), (t, 1.0)]);
    let o = e.solve(&d, Kind::Tran, None, Events::from([on("W1", 10e-3), on("R1", 30e-3)]), none());
    println!("regbank example: {:.0} ms", o.ms);
    let r = o.res.unwrap();
    assert_eq!([0, 1, 2, 3].map(|k| value(&r, &d, "reg4", k, 7, 4, 9e-3)), [10, 0, 0, 0]);
    assert_eq!([0, 1, 2, 3].map(|k| value(&r, &d, "reg4", k, 7, 4, 29e-3)), [10, 0, 10, 0]);
    assert_eq!(value(&r, &d, "hexdisp", 0, 0, 4, 39e-3), 10);
    // edges at 0.25, 0.75, 1.25 s...: green, yellow, red, red, green
    let d = ex("traffic");
    let r = e.tran(&d).res.unwrap();
    let lit = |t: f64| {
        d.comps
            .iter()
            .filter(|p| p.ty == "led")
            .filter(|p| At::new(&r, p, t).unwrap().i(0) > 3e-3)
            .map(|p| p.s("color"))
            .collect::<Vec<_>>()
    };
    assert_eq!([0.2, 0.6, 1.1, 1.6, 2.1].map(lit), [["green"], ["yellow"], ["red"], ["red"], ["green"]]);
}
/// What the parts write on their bodies while the simulation runs.
struct Words(Vec<String>);
impl cs_core::pen::Pen for Words {
    fn line(&mut self, _: &[f32]) {}
    fn set(&mut self, _: cs_core::pen::Ink, _: f32) {}
    fn circle(&mut self, _: f32, _: f32, _: f32, _: cs_core::pen::Ink) {}
    fn poly(&mut self, _: &[f32], _: cs_core::pen::Ink) {}
    fn text(&mut self, s: &str, _: f32, _: f32, _: f32) {
        self.0.push(s.into())
    }
    fn glow(&mut self, _: f32, _: f32, _: f32, _: (u8, u8, u8), _: f32) {}
}
#[test]
fn bodies_teach() {
    let mut e = Engine::new();
    for (x, ty, k, want) in [
        ("alu", "alu4", 0, vec!["SUMA", "F = A + B", "D"]),
        ("ram", "ram16x4", 0, vec!["[3]", "3", "LEE"]),
        ("regbank", "reg4", 0, vec!["A"]),
    ] {
        let d = ex(x);
        let r = e.tran(&d).res.unwrap();
        let p = d.comps.iter().filter(|p| p.ty == ty).nth(k).unwrap();
        let at = At::new(&r, p, r.end).unwrap();
        let mut w = Words(vec![]);
        (at.d.draw)(&mut w, &parts::Look { p, at: Some(&at), frame: None, spin: 0.0 });
        assert_eq!(w.0, want);
        println!("{x}: {:?}", (at.d.info)(p, &at));
    }
}
