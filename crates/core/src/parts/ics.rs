//! Analog and power integrated circuits (behavioural macromodels).
use super::*;
use crate::real;
fn amp_draw(g: &mut dyn Pen, l: &Look) {
    g.line(&[-2.0, -1.0, -1.2, -1.0]);
    g.line(&[-2.0, 1.0, -1.2, 1.0]);
    g.line(&[1.3, 0.0, 2.0, 0.0]);
    g.poly(&[-1.2, -1.7, -1.2, 1.7, 1.3, 0.0], Ink::None);
    g.text("−", -0.75, -1.0, 13.0);
    g.text("+", -0.75, 1.0, 13.0);
    if l.p.ty == "comparator" {
        g.line(&[-0.15, 0.3, 0.1, 0.3, 0.1, -0.3, 0.4, -0.3])
    }
}
struct Amp {
    gbw: f64,
    sr: f64,
    a: f64,
    hi: f64,
    lo: f64,
    vmax: f64,
}
fn amp(p: &Part) -> Amp {
    let (hi, lo) = (p.n("hi"), p.n("lo"));
    match real::OPAMPS.iter().find(|o| o.0 == p.s("part")) {
        Some(o) => Amp { gbw: o.2, sr: o.3, a: o.4, hi: hi - o.5, lo: lo + o.6, vmax: o.7 },
        None => Amp {
            gbw: p.q("gbw", 1.0),
            sr: p.q("sr", 1.0) * 1e6,
            a: p.q("a", 1.0),
            hi,
            lo,
            vmax: f64::INFINITY,
        },
    }
}
fn amp_def(id: &str, es: &str, en: &str) -> Def {
    Def::multi(id, es, en, "U", &[(-2, -1), (-2, 1), (2, 0)], [-2.0, -1.8, 2.0, 1.8])
        .at(0.3, -1.95)
        .leads(&[&[-2.0, -1.0, -1.2, -1.0], &[-2.0, 1.0, -1.2, 1.0], &[2.0, 0.0, 1.3, 0.0]])
        .with(|d| {
            d.gnd_ref = true;
            d.pn = vec!["V−".into(), "V+".into(), "OUT".into()]
        })
        .draw(amp_draw)
        .scope(|_| {
            vec![tr("Salida", "Output", "V", Sig::V(2)), tr("V+ menos V−", "V+ minus V−", "V", Sig::Vd(1, 0))]
        })
        .info(|p, a| {
            let m = if p.ty == "opamp" {
                amp(p)
            } else {
                Amp { gbw: 0.0, sr: 0.0, a: 0.0, hi: p.n("hi"), lo: p.n("lo"), vmax: 0.0 }
            };
            let v = a.v(2);
            vec![
                row(
                    "Estado",
                    "State",
                    if v > m.hi - 0.2 {
                        t("saturado arriba", "saturated high")
                    } else if v < m.lo + 0.2 {
                        t("saturado abajo", "saturated low")
                    } else {
                        t("lineal", "linear")
                    },
                ),
                row("Entrada V+", "V+ input", fmt(a.v(1), "V")),
                row("Entrada V−", "V− input", fmt(a.v(0), "V")),
                row("Salida", "Output", fmt(v, "V")),
                row("I salida", "Output current", fmt(-a.i(2), "A")),
            ]
        })
}
pub fn dip16(id: &str, es: &str, en: &str, l: &[&str], r: &[&str]) -> Def {
    Def::dip(id, es, en, l, r, 3)
}
fn reg(p: &Part) -> (f64, f64, f64, f64) {
    match real::REGS.iter().find(|o| o.0 == p.s("part")) {
        Some(o) => (o.2, o.3, o.4, o.5),
        None => (p.n("vout").abs(), p.n("drop").abs(), f64::INFINITY, f64::INFINITY),
    }
}
fn opts(v: impl Iterator<Item = String>) -> PK {
    PK::Select(std::iter::once((String::new(), "Ideal".into())).chain(v.map(|s| (s.clone(), s))).collect())
}
pub fn defs() -> Vec<Def> {
    vec![
    amp_def("opamp", "Amplificador operacional", "Op-amp").par("part", "Pieza real", "Real part", opts(real::OPAMPS.iter().map(|o| o.0.to_string())), "").num("hi", "Alimentación +", "Supply +", "V", "12").num("lo", "Alimentación −", "Supply −", "V", "-12").num("a", "Ganancia abierta", "Open-loop gain", "", "100k").num("gbw", "Producto ganancia-ancho", "Gain-bandwidth", "Hz", "10M").num("sr", "Slew rate (V/µs)", "Slew rate (V/µs)", "", "10").label(|p| p.s("part"))
        .net(|c| { let m = amp(c.p); let id = &c.id; let (inn, inp, out) = (&c.n[0], &c.n[1], &c.n[2]); let cc = 1e-9; let gm = std::f64::consts::TAU * m.gbw * cc; let im = m.sr * cc; let mid = (m.hi + m.lo) / 2.0;
            let s = [format!("r_{id}i {inp} {inn} 10meg"), format!("b_{id}g 0 a_{id} i = {}*tanh({}*(v({inp})-v({inn}))) - {clamp}*(max(v(a_{id})-{hi},0)+min(v(a_{id})-({lo}),0))", e(im), e(gm / im), hi = m.hi, lo = m.lo, clamp = e((im * 100.0).max(0.05))), format!("v_{id}m mid_{id} 0 dc {mid}"), format!("r_{id}a a_{id} mid_{id} {}", e(m.a / gm)), format!("c_{id}a a_{id} mid_{id} {}", e(cc)), format!("e_{id} b_{id} 0 a_{id} 0 1"), format!("r_{id}o b_{id} {out} 50")]; c.out.extend(s) })
        .check(|p, _| { let m = amp(p); let s = p.n("hi") - p.n("lo"); if s > m.vmax { vec![Fault { text: format!("{} {} ({} {})", t("está alimentado con", "is powered with"), fmt(s, "V"), t("y su máximo es", "but its limit is"), fmt(m.vmax, "V")), hurt: true }] } else { vec![] } }),
    amp_def("comparator", "Comparador", "Comparator").num("hi", "Salida alta", "Output high", "V", "5").num("lo", "Salida baja", "Output low", "V", "0").num("a", "Ganancia", "Gain", "", "100k")
        .net(|c| { let (hi, lo) = (c.p.n("hi"), c.p.n("lo")); let half = ((hi - lo).abs() / 2.0).max(0.01); let id = &c.id; let s = [format!("r_{id}i {} {} 10meg", c.n[1], c.n[0]), format!("b_{id} ai_{id} 0 v = {}+{}*tanh({}*(v({})-v({})+1e-5))", (hi + lo) / 2.0, half, e(c.p.q("a", 1.0) / half), c.n[1], c.n[0]), format!("r_{id}p ai_{id} a_{id} 1k"), format!("c_{id}p a_{id} 0 200p"), format!("e_{id} b_{id} 0 a_{id} 0 1"), format!("r_{id}o b_{id} {} 50", c.n[2])]; c.out.extend(s) }),
    Def::chip("ne555", "Temporizador 555", "555 timer", "U", &[(-1, -4, "VCC"), (0, 4, "GND"), (-3, -2, "DIS"), (-3, 0, "THR"), (-3, 2, "TRG"), (3, -1, "OUT"), (3, 2, "CTL"), (1, -4, "RST")], [-2.0, -3.0, 2.0, 3.0]).draw(|g, _| g.text("555", 0.0, -0.9, 13.0))
        .net(|c| { let id = &c.id; let [vcc, gnd, dis, thr, trg, out, ctl, rst] = [0, 1, 2, 3, 4, 5, 6, 7].map(|k| c.n[k].as_str()); let set = format!("(0.5+0.5*tanh((v(tp_{id})-v({trg}))*40))"); let thi = format!("(0.5+0.5*tanh((v({thr})-v({ctl}))*40))"); let ren = format!("(0.5+0.5*tanh((v({rst})-v({gnd})-0.7)*20))"); let qs = format!("(0.5+0.5*tanh((v(q_{id})-0.5)*12))"); c.models.insert(".model sw555 sw(vt=0.5 vh=0.1 ron=1e12 roff=8)".into());
            let s = [format!("r_{id}a {vcc} {ctl} 5k"), format!("r_{id}b {ctl} tp_{id} 5k"), format!("r_{id}c tp_{id} {gnd} 5k"), format!("r_{id}r {rst} {vcc} 100k"), format!("b_{id}l l_{id} 0 v = {ren}*({set}+(1-{set})*(1-{thi})*{qs})"), format!("r_{id}l l_{id} q_{id} 1k"), format!("c_{id}l q_{id} 0 {}", e((c.tau / 2.0).max(1e-8) / 1e3)), format!("s_{id}d {dis} {gnd} q_{id} 0 sw555"), format!("b_{id}o o_{id} {gnd} v = {qs}*max(v({vcc})-v({gnd})-1.3, 0)"), format!("v_{id}s o_{id} p_{id} 0"), format!("r_{id}o p_{id} {out} 10"), format!("b_{id}p {vcc} {gnd} i = 3m*(0.5+0.5*tanh(v({vcc})-v({gnd})-2)) + 0.5*(i(v_{id}s)+abs(i(v_{id}s)))")]; c.out.extend(s) })
        .info(|p, a| { let g = a.v(1); vec![row("Salida", "Output", if a.x(&format!("v(q_{})", p.id.to_lowercase())) > 0.5 { t("alta", "high") } else { t("baja", "low") }), row("V salida", "V output", fmt(a.v(5) - g, "V")), row("V umbral", "V threshold", fmt(a.v(3) - g, "V")), row("V disparo", "V trigger", fmt(a.v(4) - g, "V")), row("Alimentación", "Supply", fmt(a.v(0) - g, "V")), row("I alimentación", "Supply current", fmt(a.i(0), "A"))] }).scope(|_| vec![tr("Salida", "Output", "V", Sig::Vd(5, 1)), tr("Pin umbral", "Threshold pin", "V", Sig::Vd(3, 1))]),
    Def::chip("vreg", "Regulador de voltaje", "Voltage regulator", "U", &[(-2, 0, "IN"), (2, 0, "OUT"), (0, 2, "GND")], [-1.3, -0.9, 1.3, 1.0]).par("part", "Pieza real", "Real part", opts(real::REGS.iter().map(|o| o.0.to_string())), "").num("vout", "Voltaje de salida", "Output voltage", "V", "5").num("drop", "Dropout", "Dropout", "V", "2").label(|p| if p.s("part").is_empty() { format!("{} reg", fmt(p.n("vout"), "V")) } else { p.s("part") })
        .net(|c| {
            let (v, d, im, _) = reg(c.p);
            let (id, n) = (&c.id, &c.n);
            // a current that follows the missing voltage and levels off at the limit: smooth, so ngspice always gets there
            let top = if im.is_finite() { im * 1.2 } else { 100.0 };
            let soft = |x: String| format!("(0.5*(({x})+sqrt(({x})*({x})+1e-4)))");
            let want = format!("min({v}, {})", soft(format!("v({})-v({})-{d}", n[0], n[2])));
            let lack = soft(format!("v(w1_{id})-(v({})-v({}))", n[1], n[2]));
            let s = [
                format!("b_{id}w w0_{id} 0 v = {want}"),
                format!("r_{id}w w0_{id} w1_{id} 1k"),
                format!("c_{id}w w1_{id} 0 1n"),
                format!("b_{id} {} {} i = {top}*tanh({lack}/{})", n[0], n[1], e(0.05 * top)),
                format!("b_{id}i {} {} i = 4m*(0.5+0.5*tanh(v({0})-v({1})-1.5))", n[0], n[2]),
            ];
            c.out.extend(s)
        })
        .info(|p, a| { let (vin, vo, io) = (a.v(0) - a.v(2), a.v(1) - a.v(2), -a.i(1)); vec![row("Estado", "State", if vo > reg(p).0 - 0.1 { t("regulando", "regulating") } else { t("sin regular", "out of regulation") }), row("V entrada", "V in", fmt(vin, "V")), row("V salida", "V out", fmt(vo, "V")), row("I salida", "I out", fmt(io, "A")), row("Calor", "Heat", fmt(((vin - vo) * io).max(0.0), "W"))] }).scope(|_| vec![tr("V entrada", "V in", "V", Sig::Vd(0, 2)), tr("V salida", "V out", "V", Sig::Vd(1, 2))])
        .check(|p, a| { let r = reg(p); let mut f = vec![]; let v = a.peak_v(0, 2).0; if v > r.3 * 1.02 { f.push(Fault { text: format!("{} {} ({} {})", t("recibe", "is fed"), fmt(v, "V"), t("y su máximo es", "but its limit is"), fmt(r.3, "V")), hurt: true }) } if a.peak_i(1) > r.2 * 1.05 { f.push(Fault { text: t("entrega más corriente de la que puede", "delivers more current than it can").into(), hurt: true }) } f }),
    Def::chip("lm317", "Regulador ajustable LM317", "LM317 adjustable regulator", "U", &[(-2, 0, "IN"), (2, 0, "OUT"), (0, 2, "ADJ")], [-1.3, -0.9, 1.3, 1.0]).label(|_| "LM317".into()).net(|c| { let id = &c.id; let n = &c.n; let s = [format!("b_{id} r_{id} 0 v = min(v({a})+1.25, max(v({i})-1.7, 0))", a = n[2], i = n[0]), format!("v_{id}s r_{id} s_{id} 0"), format!("r_{id}o s_{id} {} 0.05", n[1]), format!("b_{id}i {} 0 i = max(i(v_{id}s),0)", n[0]), format!("i_{id} {} {} 50u", n[0], n[2])]; c.out.extend(s) }).with(|d| d.gnd_ref = true),
    Def::multi("opto", "Optoacoplador", "Optocoupler", "U", &[(-2, -1), (-2, 1), (2, -1), (2, 1)], [-2.0, -1.7, 2.0, 1.7]).leads(&[&[-2.0, -1.0, -0.5, -1.0, -0.5, -0.4], &[-2.0, 1.0, -0.5, 1.0, -0.5, 0.4], &[2.0, -1.0, 0.85, -1.0, 0.85, -0.6, 0.35, -0.25], &[2.0, 1.0, 0.85, 1.0, 0.85, 0.6, 0.35, 0.25]]).num("ctr", "Transferencia %", "Transfer ratio %", "", "100").with(|d| d.pn = ["A", "K", "C", "E"].map(String::from).to_vec())
        .draw(|g, _| { g.rect(-1.2, -1.6, 1.2, 1.6, Ink::None); g.line(&[-2.0, -1.0, -0.5, -1.0, -0.5, -0.4]); g.line(&[-2.0, 1.0, -0.5, 1.0, -0.5, 0.4]); g.poly(&[-0.9, -0.4, -0.1, -0.4, -0.5, 0.3], Ink::None); g.line(&[-0.9, 0.35, -0.1, 0.35]); g.line(&[2.0, -1.0, 0.85, -1.0, 0.85, -0.6, 0.35, -0.25]); g.line(&[2.0, 1.0, 0.85, 1.0, 0.85, 0.6, 0.35, 0.25]); g.set(Ink::Line, 1.7); g.line(&[0.35, -0.5, 0.35, 0.5]); g.norm(); g.arrow(0.24, -0.05, 1.0, 0.0, 0.3) })
        .net(|c| { c.model(".model dopto d(is=1e-14 n=1.6 rs=2 cjo=20p)"); let (id, n) = (&c.id, &c.n); let s = [format!("d_{id} {} m_{id} dopto", n[0]), format!("v_{id}s m_{id} {} 0", n[1]), format!("b_{id}k ki_{id} 0 v = i(v_{id}s)"), format!("r_{id}k ki_{id} k_{id} 1k"), format!("c_{id}k k_{id} 0 3n"), format!("b_{id} {c} {e} i = {}*v(k_{id})*tanh((v({c})-v({e}))*8)", c.p.q("ctr", 0.01) / 100.0, c = n[2], e = n[3]), format!("r_{id} {} {} 100meg", n[2], n[3]), format!("c_{id} {} {} 50p", n[2], n[3])]; c.out.extend(s) })
        .info(|_, a| vec![row("I del LED", "LED current", fmt(a.i(0), "A")), row("I colector", "Collector current", fmt(a.i(2), "A")), row("V colector-emisor", "V collector–emitter", fmt(a.v(2) - a.v(3), "V"))]).scope(|_| vec![tr("I del LED", "LED current", "A", Sig::I(0)), tr("I colector", "Collector current", "A", Sig::I(2))]),
    dip16("uln2003", "ULN2003 (7 Darlington)", "ULN2003 (7 Darlingtons)", &["1B", "2B", "3B", "4B", "5B", "6B", "7B", "GND"], &["1C", "2C", "3C", "4C", "5C", "6C", "7C", "COM"]).net(|c| { c.model(".model uln npn(is=1e-14 bf=1000 vaf=100 rc=2 cje=20p cjc=10p tf=1n)"); c.model(".model ulnd d(is=1n rs=0.5 n=1.5)"); let id = c.id.clone(); let n = c.n.clone(); for k in 0..7 { let s = [format!("r_{id}x{k} {} bx_{id}x{k} 2.7k", n[k]), format!("d_{id}y{k} bx_{id}x{k} by_{id}x{k} ulnd"), format!("q_{id}x{k} cx_{id}x{k} by_{id}x{k} {} uln", n[7]), format!("d_{id}z{k} cxx_{id}x{k} cx_{id}x{k} ulnd"), format!("v_{id}x{k} {} cxx_{id}x{k} 0", n[8 + k]), format!("d_{id}x{k} {} {} ulnd", n[8 + k], n[15])]; c.out.extend(s) } }).label(|_| "ULN2003".into()),
    dip16("l293d", "L293D (puente H doble)", "L293D (dual H-bridge)", &["1,2EN", "1A", "1Y", "GND", "GND ", "2Y", "2A", "VS"], &["VSS", "4A", "4Y", "GND  ", "GND   ", "3Y", "3A", "3,4EN"]).label(|_| "L293D".into())
        .net(|c| { c.model(".model l293s sw(vt=2.5 vh=0.4 ron=2 roff=1e9)"); c.model(".model l293d d(is=1n rs=0.3 n=1.5)"); let id = c.id.clone(); let n = c.n.clone(); let g = n[3].clone(); for k in [4usize, 11, 12] { let s = format!("r_{id}g{k} {} {g} 0.05", n[k]); c.l(s) } let s = format!("r_{id}q {} {g} 500", n[8]); c.l(s);
            for (j, (en, a, y)) in [(0usize, 1usize, 2usize), (0, 6, 5), (15, 14, 13), (15, 9, 10)].into_iter().enumerate() { let l = |x: &str| format!("(0.5+0.5*tanh((v({x})-v({g})-1.8)*6))"); let s = [format!("b_{id}h{j} hi_{id}{j} 0 v = 5*{}*{}", l(&n[en]), l(&n[a])), format!("r_{id}h{j} hi_{id}{j} h_{id}{j} 1k"), format!("c_{id}h{j} h_{id}{j} 0 1n"), format!("b_{id}l{j} li_{id}{j} 0 v = 5*{}*(1-{})", l(&n[en]), l(&n[a])), format!("r_{id}l{j} li_{id}{j} l_{id}{j} 1k"), format!("c_{id}l{j} l_{id}{j} 0 1n"), format!("s_{id}h{j} {} {} h_{id}{j} 0 l293s", n[7], n[y]), format!("s_{id}l{j} {} {g} l_{id}{j} 0 l293s", n[y]), format!("d_{id}h{j} {} {} l293d", n[y], n[7]), format!("d_{id}l{j} {g} {} l293d", n[y])]; c.out.extend(s) } }),
]
}
