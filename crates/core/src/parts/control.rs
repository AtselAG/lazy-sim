//! Block diagrams for Signals and Systems and Control: every signal is a node voltage against ground.
//! Dynamics are integrators made of a 1 F capacitor fed by a linear G source, so .tran and .ac both work.
use super::*;
use crate::control::{describe, num_s, parse_poly, poles, poly_s};
const GND: usize = usize::MAX;
const ORDER: usize = 5;
// ---- netlist helpers
/// v(node) = sum of gain * v(input), linear.
fn sum(c: &mut Net, tag: &str, node: &str, terms: &[(&str, f64)]) {
    let id = c.id.clone();
    for (i, (n, k)) in terms.iter().enumerate() {
        if *k != 0.0 {
            c.l(format!("g_{id}{tag}{i} 0 {node} {n} 0 {}", e(*k)))
        }
    }
    c.l(format!("r_{id}{tag} {node} 0 1"))
}
/// Integrator state: d v(node)/dt = sum of gain * v(input), starting from v0.
fn state(c: &mut Net, tag: &str, node: &str, v0: f64, terms: &[(&str, f64)]) {
    let id = c.id.clone();
    for (i, (n, k)) in terms.iter().enumerate() {
        if *k != 0.0 {
            c.l(format!("g_{id}{tag}{i} 0 {node} {n} 0 {}", e(*k)))
        }
    }
    c.l(format!("c_{id}{tag} {node} 0 1 ic={}", e(v0)));
    c.l(format!("r_{id}{tag} {node} 0 1e12"))
}
fn buffer(c: &mut Net, node: &str) {
    let s = format!("e_{} {} 0 {node} 0 1", c.id, c.n[1]);
    c.l(s)
}
/// num/den (highest power first, already proper) from pin 0 to pin 1 in controllable canonical form, with time scaled so that the states stay near 1.
fn tf_net(c: &mut Net, num: &[f64], den: &[f64]) {
    let n = den.len() - 1;
    let id = c.id.clone();
    let u = c.n[0].clone();
    let a = |k: usize| den[n - k] / den[0];
    let b = |k: usize| if k < num.len() { num[num.len() - 1 - k] / den[0] } else { 0.0 };
    let w = match (0..n).find(|k| a(*k) != 0.0) {
        Some(m) => a(m).abs().powf(1.0 / (n - m) as f64),
        None => (0..n).find(|k| b(*k) != 0.0).map_or(1.0, |m| b(m).abs().powf(1.0 / (n - m) as f64)),
    };
    let sc = |x: f64, k: usize| x * w.powi(k as i32 - n as i32);
    let x: Vec<String> = (1..=n).map(|k| format!("s{k}_{id}")).collect();
    for k in 0..n {
        let l = format!("s{k}");
        if k + 1 < n {
            state(c, &l, &x[k], 0.0, &[(&x[k + 1], w)])
        } else {
            let mut v = vec![(u.as_str(), w)];
            v.extend((0..n).map(|j| (x[j].as_str(), -w * sc(a(j), j))));
            state(c, &l, &x[k], 0.0, &v)
        }
    }
    let d = b(n);
    let mut v = vec![(u.as_str(), d)];
    v.extend((0..n).map(|j| (x[j].as_str(), sc(b(j), j) - d * sc(a(j), j))));
    sum(c, "o", &format!("q_{id}"), &v);
    buffer(c, &format!("q_{id}"));
}
// ---- parameters
fn lims(p: &Part) -> (f64, f64) {
    let (a, b) = (p.n("lo"), p.n("hi"));
    (a.min(b), a.max(b))
}
fn clip(x: &str, (lo, hi): (f64, f64)) -> String {
    format!("min(max({x},{}),{})", e(lo), e(hi))
}
fn sign(p: &Part, k: &str) -> f64 {
    match p.s(k).as_str() {
        "+" => 1.0,
        "-" => -1.0,
        _ => 0.0,
    }
}
/// Does this input of a summing point take part? Inputs that are off may stay unwired.
pub fn unused(p: &Part, k: usize) -> bool {
    p.ty == "csum" && ["a", "b", "c"].get(k).map_or(false, |s| sign(p, s) == 0.0)
}
fn tau1(p: &Part) -> f64 {
    p.q("tau", 1e-12)
}
fn wn(p: &Part) -> f64 {
    p.q("wn", 1e-9)
}
/// Coefficients of H(s) of a transfer-function block, or why they cannot be used.
pub fn tf(p: &Part) -> Result<(Vec<f64>, Vec<f64>), &'static str> {
    Ok(match p.ty.as_str() {
        "cint" => (vec![p.n("k")], vec![1.0, 0.0]),
        "ctf1" => (vec![p.n("k")], vec![tau1(p), 1.0]),
        "ctf2" => {
            let w = wn(p);
            (vec![p.n("k") * w * w], vec![1.0, 2.0 * p.n("z") * w, w * w])
        }
        "ctf" => {
            let (Some(n), Some(d)) = (parse_poly(&p.s("num")), parse_poly(&p.s("den"))) else {
                return Err(t("tiene coeficientes que no se entienden; escribe números separados por espacios, como 1 3 2", "has coefficients that cannot be read; write numbers split by spaces, like 1 3 2"));
            };
            if d[0] == 0.0 {
                return Err(t("tiene un denominador igual a cero", "has a denominator equal to zero"));
            }
            if d.len() > ORDER + 1 {
                return Err(t("pasa del orden 5, que es el máximo", "is above order 5, the maximum"));
            }
            if n.len() > d.len() {
                return Err(t(
                    "es impropia: el numerador no puede tener más grado que el denominador",
                    "is improper: the numerator cannot have a higher degree than the denominator",
                ));
            }
            (n, d)
        }
        _ => return Err(""),
    })
}
/// Slowest time constant of a block, for the automatic time window.
pub fn tau(p: &Part) -> Option<f64> {
    match p.ty.as_str() {
        "cint" => Some(1.0 / p.q("k", 1e-6)),
        "cdelay" => Some(p.q("td", 0.0)),
        "ctf1" | "ctf2" | "ctf" => {
            let (_, d) = tf(p).ok()?;
            let r = poles(&d);
            if r.is_empty() {
                return None;
            }
            let s = r
                .iter()
                .filter(|r| **r != (0.0, 0.0))
                .map(|r| (1.0 / r.0.abs()).min(10.0 / r.0.hypot(r.1)))
                .fold(0.0, f64::max);
            Some(if s > 0.0 { s } else { 1.0 })
        }
        _ => None,
    }
}
/// When a step source fires.
pub fn start(p: &Part) -> f64 {
    if p.ty == "cstep" {
        p.n("t0").max(0.0)
    } else {
        0.0
    }
}
// ---- drawing: text and icons are placed as seen on the sheet, so they stay readable when the block is rotated
fn seen(g: &mut dyn Pen, l: &Look, v: &[f32]) {
    let q: Vec<f32> = v
        .chunks(2)
        .flat_map(|c| {
            let o = l.p.inv(c[0], c[1]);
            [o.0, o.1]
        })
        .collect();
    g.line(&q)
}
fn say(g: &mut dyn Pen, l: &Look, s: &str, x: f32, y: f32, w: f32, max: f32) {
    let q = l.p.inv(x, y);
    g.text(s, q.0, q.1, (w / (0.034 * s.chars().count().max(1) as f32)).min(max))
}
/// Box with leads and an arrow at the input. Returns the width available for text.
fn frame(g: &mut dyn Pen, l: &Look, hw: f32) -> f32 {
    let b = hw - 0.8;
    g.line(&[-hw, 0.0, -b, 0.0]);
    g.line(&[b, 0.0, hw, 0.0]);
    g.rect(-b, -1.3, b, 1.3, Ink::Panel);
    g.arrow(-b, 0.0, 1.0, 0.0, 0.32);
    if l.p.rot % 2 == 1 {
        2.4
    } else {
        2.0 * b - 0.3
    }
}
fn frac(g: &mut dyn Pen, l: &Look, num: &str, den: &str, hw: f32) {
    let w = frame(g, l, hw);
    let n = num.chars().count().max(den.chars().count()) as f32;
    let k = (n * 0.34).clamp(0.8, w) / 2.0;
    seen(g, l, &[-k, 0.0, k, 0.0]);
    say(g, l, num, 0.0, -0.58, w, 10.0);
    say(g, l, den, 0.0, 0.62, w, 10.0)
}
fn tf_draw(g: &mut dyn Pen, l: &Look) {
    let hw = if l.p.ty == "ctf" { 4.0 } else { 3.0 };
    match tf(l.p) {
        Ok((n, d)) => frac(g, l, &poly_s(&n), &poly_s(&d), hw),
        Err(_) => {
            let w = frame(g, l, hw);
            say(g, l, "H(s) = ?", 0.0, 0.0, w, 10.0)
        }
    }
}
fn axes(g: &mut dyn Pen, l: &Look) {
    g.set(Ink::Dim, 0.6);
    seen(g, l, &[-0.95, 0.0, 0.95, 0.0]);
    seen(g, l, &[0.0, -0.95, 0.0, 0.95]);
    g.set(Ink::Accent, 1.2)
}
// ---- definitions
fn io(a: &At) -> Rows {
    vec![row("Entrada", "Input", fmt(a.v(0), "V")), row("Salida", "Output", fmt(a.v(1), "V"))]
}
fn block(id: &str, es: &str, en: &str, hw: i32) -> Def {
    let h = hw as f32;
    Def::multi(id, es, en, "B", &[(-hw, 0), (hw, 0)], [-h, -1.3, h, 1.3])
        .leads(&[&[-h, 0.0, -h + 0.8, 0.0], &[h, 0.0, h - 0.8, 0.0]])
        .with(|d| {
            d.gnd_ref = true;
            d.vsrc = Some((1, GND));
            d.pn = vec!["IN".into(), "OUT".into()];
            d.tags = "control bloque block diagrama laplace"
        })
        .info(|_, a| io(a))
        .scope(|_| vec![tr("Salida", "Output", "V", Sig::V(1)), tr("Entrada", "Input", "V", Sig::V(0))])
}
fn tf_info(p: &Part, a: &At) -> Rows {
    let mut r = io(a);
    match tf(p) {
        Err(x) => r.push(row("Error", "Error", x)),
        Ok((n, d)) => {
            let z = poles(&d);
            if *d.last().unwrap() != 0.0 {
                r.push(row("Ganancia DC", "DC gain", num_s(n.last().unwrap() / d.last().unwrap())))
            }
            let mut i = 0;
            while i < z.len() {
                let q = z[i];
                let pair = q.1 > 0.0;
                r.push(row(
                    "Polo",
                    "Pole",
                    if pair { format!("{} ± {}j", num_s(q.0), num_s(q.1)) } else { num_s(q.0) },
                ));
                i += if pair { 2 } else { 1 }
            }
            r.push(row("Estabilidad", "Stability", describe(&z).text))
        }
    }
    r
}
fn tf_part(d: Def) -> Def {
    d.draw(tf_draw).info(tf_info).net(|c| {
        let (n, d) = tf(c.p).unwrap_or((vec![0.0], vec![1.0]));
        tf_net(c, &n, &d)
    })
}
fn signs() -> PK {
    PK::Select([("+", "+"), ("-", "−"), ("off", "off")].map(|x| (x.0.to_string(), x.1.to_string())).to_vec())
}
const LIM: PK = PK::Toggle(("Con límites", "Limited"), ("Sin límites", "Unlimited"));
fn sat_row(p: &Part, v: f64) -> (String, String) {
    let (lo, hi) = lims(p);
    let m = 1e-3 * (hi - lo);
    row(
        "Estado",
        "State",
        if v >= hi - m {
            t("saturado arriba", "saturated high")
        } else if v <= lo + m {
            t("saturado abajo", "saturated low")
        } else {
            t("lineal", "linear")
        },
    )
}
pub fn defs() -> Vec<Def> {
    vec![
        block("cgain", "Ganancia K", "Gain K", 2)
            .num("k", "Ganancia K", "Gain K", "", "2")
            .with(|d| d.leads = vec![vec![-2.0, 0.0, -1.2, 0.0], vec![2.0, 0.0, 1.3, 0.0]])
            .draw(|g, l| {
                g.line(&[-2.0, 0.0, -1.2, 0.0]);
                g.line(&[1.3, 0.0, 2.0, 0.0]);
                g.poly(&[-1.2, -1.25, -1.2, 1.25, 1.3, 0.0], Ink::Panel);
                let s = num_s(l.p.n("k"));
                let n = s.chars().count().max(1) as f32;
                g.text(&s, -0.5, 0.0, (1.5 / (0.034 * n)).min(11.0))
            })
            .net(|c| {
                let s = format!("e_{} {} 0 {} 0 {}", c.id, c.n[1], c.n[0], e(c.p.n("k")));
                c.l(s)
            }),
        Def::multi(
            "csum",
            "Punto de suma",
            "Summing point",
            "S",
            &[(-2, 0), (0, 2), (0, -2), (2, 0)],
            [-2.0, -2.0, 2.0, 2.0],
        )
        .leads(&[
            &[-2.0, 0.0, -0.9, 0.0],
            &[0.0, 2.0, 0.0, 0.9],
            &[0.0, -2.0, 0.0, -0.9],
            &[2.0, 0.0, 0.9, 0.0],
        ])
        .par("a", "Entrada izquierda", "Left input", signs(), "+")
        .par("b", "Entrada de abajo", "Bottom input", signs(), "-")
        .par("c", "Entrada de arriba", "Top input", signs(), "off")
        .with(|d| {
            d.gnd_ref = true;
            d.vsrc = Some((3, GND));
            d.pn = ["A", "B", "C", "OUT"].map(String::from).to_vec();
            d.tags = "control bloque block suma resta error sumador"
        })
        .draw(|g, l| {
            g.circle(0.0, 0.0, 0.9, Ink::Panel);
            g.text("Σ", 0.0, 0.0, 12.0);
            g.line(&[0.9, 0.0, 2.0, 0.0]);
            for (k, x, y) in [("a", -1.0f32, 0.0f32), ("b", 0.0, 1.0), ("c", 0.0, -1.0)] {
                let s = sign(l.p, k);
                if s == 0.0 {
                    continue;
                }
                g.line(&[2.0 * x, 2.0 * y, 0.9 * x, 0.9 * y]);
                g.arrow(0.9 * x, 0.9 * y, -x, -y, 0.32);
                g.text(
                    if s > 0.0 { "+" } else { "−" },
                    1.55 * x - 0.42 * y.abs(),
                    1.55 * y - 0.42 * x.abs(),
                    12.0,
                )
            }
        })
        .net(|c| {
            let n = c.n.clone();
            let q = format!("q_{}", c.id);
            let g = ["a", "b", "c"].map(|k| sign(c.p, k));
            sum(c, "o", &q, &[(&n[0], g[0]), (&n[1], g[1]), (&n[2], g[2])]);
            let s = format!("e_{} {} 0 {q} 0 1", c.id, n[3]);
            c.l(s)
        })
        .info(|p, a| {
            let mut r: Rows = (0..3)
                .filter(|k| !unused(p, *k))
                .map(|k| {
                    let s = if sign(p, ["a", "b", "c"][k]) > 0.0 { "+" } else { "−" };
                    (format!("{} {} ({s})", t("Entrada", "Input"), ["A", "B", "C"][k]), fmt(a.v(k), "V"))
                })
                .collect();
            r.push(row("Salida", "Output", fmt(a.v(3), "V")));
            r
        })
        .scope(|p| {
            let mut v = vec![tr("Salida", "Output", "V", Sig::V(3))];
            v.extend(
                (0..3)
                    .filter(|k| !unused(p, *k))
                    .map(|k| (format!("{} {}", t("Entrada", "Input"), ["A", "B", "C"][k]), "V", Sig::V(k))),
            );
            v
        }),
        block("cint", "Integrador K/s", "Integrator K/s", 3)
            .num("k", "Ganancia K", "Gain K", "", "1")
            .num("ic", "Valor inicial", "Initial value", "V", "0")
            .par("lim", "Salida", "Output", LIM, false)
            .num("hi", "Límite alto", "High limit", "V", "10")
            .num("lo", "Límite bajo", "Low limit", "V", "-10")
            .draw(tf_draw)
            .label(|p| {
                if p.b("lim") {
                    let (a, b) = lims(p);
                    format!("{}…{} V", num_s(a), num_s(b))
                } else {
                    String::new()
                }
            })
            .net(|c| {
                let p = c.p;
                let (k, (lo, hi)) = (p.n("k"), lims(p));
                let lim = p.b("lim");
                let u = c.n[0].clone();
                let q = format!("q_{}", c.id);
                state(c, "s", &q, if lim { p.n("ic").clamp(lo, hi) } else { p.n("ic") }, &[(&u, k)]); // a stiff clamp on the state itself, so it never winds up
                if lim {
                    let s = format!(
                        "b_{}l {q} 0 i = {}*(max(v({q})-({}),0)+min(v({q})-({}),0))",
                        c.id,
                        e(1e4 * k.abs().max(1e-6)),
                        e(hi),
                        e(lo)
                    );
                    c.l(s)
                }
                buffer(c, &q)
            })
            .info(|p, a| {
                let mut r = io(a);
                if p.b("lim") {
                    r.push(sat_row(p, a.v(1)))
                }
                r
            }),
        tf_part(block("ctf1", "Primer orden K/(τs+1)", "First order K/(τs+1)", 3))
            .num("k", "Ganancia K", "Gain K", "", "1")
            .num("tau", "Constante de tiempo τ", "Time constant τ", "s", "1")
            .label(|p| format!("τ = {}", fmt(tau1(p), "s"))),
        tf_part(block("ctf2", "Segundo orden (ζ, ωn)", "Second order (ζ, ωn)", 3))
            .num("k", "Ganancia K", "Gain K", "", "1")
            .num("z", "Amortiguamiento ζ", "Damping ζ", "", "0.5")
            .num("wn", "Frecuencia natural ωn (rad/s)", "Natural frequency ωn (rad/s)", "", "10")
            .label(|p| format!("ζ = {}, ωn = {}", num_s(p.n("z")), num_s(wn(p)))),
        tf_part(block("ctf", "Función de transferencia H(s)", "Transfer function H(s)", 4))
            .par(
                "num",
                "Numerador (mayor potencia primero)",
                "Numerator (highest power first)",
                PK::Text(60),
                "1 2",
            )
            .par(
                "den",
                "Denominador (mayor potencia primero)",
                "Denominator (highest power first)",
                PK::Text(60),
                "1 3 2",
            )
            .check(|p, _| tf(p).err().map(|x| Fault { text: x.into(), hurt: true }).into_iter().collect()),
        block("cpid", "Controlador PID", "PID controller", 3)
            .num("kp", "Proporcional Kp", "Proportional Kp", "", "2")
            .num("ki", "Integral Ki (1/s)", "Integral Ki (1/s)", "", "1")
            .num("kd", "Derivativo Kd (s)", "Derivative Kd (s)", "", "0")
            .num("n", "Filtro derivativo N (rad/s)", "Derivative filter N (rad/s)", "", "100")
            .par("lim", "Salida", "Output", LIM, true)
            .num("hi", "Límite alto", "High limit", "V", "10")
            .num("lo", "Límite bajo", "Low limit", "V", "-10")
            .with(|d| d.pre = "PID")
            .label(|p| format!("Kp={} Ki={} Kd={}", num_s(p.n("kp")), num_s(p.n("ki")), num_s(p.n("kd"))))
            .draw(|g, l| {
                let w = frame(g, l, 3.0);
                say(g, l, "PID", 0.0, -0.45, w, 13.0);
                say(g, l, "Kp+Ki/s+Kd·s", 0.0, 0.62, w, 8.0)
            })
            .net(|c| {
                let p = c.p;
                let id = c.id.clone();
                let (kp, ki, kd, n) = (p.n("kp"), p.n("ki"), p.n("kd"), p.q("n", 1e-3));
                let u = c.n[0].clone();
                let (i, d, x) = (format!("q_{id}"), format!("w_{id}"), format!("s_{id}"));
                state(c, "i", &i, 0.0, &[(&u, ki)]);
                state(c, "d", &x, 0.0, &[(&u, n), (&x, -n)]);
                sum(c, "w", &d, &[(&u, kd * n), (&x, -kd * n)]);
                if p.b("lim") {
                    let m = lims(p);
                    let pi = format!("({}*v({u})+v({i}))", e(kp)); // back-calculation: the integral gives way by whatever P+I exceeds the limits (the derivative kick is left out on purpose)
                    if ki != 0.0 {
                        let kb = if kp != 0.0 {
                            (4.0 * ki / kp).abs().min(1e4 * ki.abs())
                        } else {
                            1e4 * ki.abs()
                        };
                        c.l(format!("b_{id}a 0 {i} i = {}*({}-{pi})", e(kb), clip(&pi, m)))
                    }
                    let s = format!("b_{id} {} 0 v = {}", c.n[1], clip(&format!("{pi}+v({d})"), m));
                    c.l(s)
                } else {
                    let o = format!("p_{id}");
                    sum(c, "o", &o, &[(&u, kp), (&i, 1.0), (&d, 1.0)]);
                    buffer(c, &o)
                }
            })
            .info(|p, a| {
                let id = p.id.to_lowercase();
                let mut r = vec![
                    row("Error (entrada)", "Error (input)", fmt(a.v(0), "V")),
                    row("Parte P", "P term", fmt(p.n("kp") * a.v(0), "V")),
                    row("Parte I", "I term", fmt(a.x(&format!("v(q_{id})")), "V")),
                    row("Parte D", "D term", fmt(a.x(&format!("v(w_{id})")), "V")),
                    row("Salida", "Output", fmt(a.v(1), "V")),
                ];
                if p.b("lim") {
                    r.push(sat_row(p, a.v(1)))
                }
                r
            })
            .scope(|p| {
                let id = p.id.to_lowercase();
                vec![
                    tr("Salida", "Output", "V", Sig::V(1)),
                    tr("Error", "Error", "V", Sig::V(0)),
                    tr("Parte I", "I term", "V", Sig::X(format!("v(q_{id})"))),
                    tr("Parte D", "D term", "V", Sig::X(format!("v(w_{id})"))),
                ]
            }),
        block("csat", "Saturación", "Saturation", 2)
            .num("hi", "Límite alto", "High limit", "V", "5")
            .num("lo", "Límite bajo", "Low limit", "V", "-5")
            .label(|p| {
                let (a, b) = lims(p);
                format!("{}…{} V", num_s(a), num_s(b))
            })
            .draw(|g, l| {
                frame(g, l, 2.0);
                axes(g, l);
                seen(g, l, &[-0.95, 0.6, -0.4, 0.6, 0.4, -0.6, 0.95, -0.6])
            })
            .net(|c| {
                let s = format!("b_{} {} 0 v = {}", c.id, c.n[1], clip(&format!("v({})", c.n[0]), lims(c.p)));
                c.l(s)
            })
            .info(|p, a| {
                let mut r = io(a);
                r.push(sat_row(p, a.v(1)));
                r
            }),
        block("cdelay", "Retardo de transporte", "Transport delay", 3)
            .num("td", "Retardo T", "Delay T", "s", "100m")
            .label(|p| format!("T = {}", fmt(p.q("td", 0.0), "s")))
            .draw(|g, l| {
                let w = frame(g, l, 3.0);
                say(g, l, "e", -0.75, 0.2, w, 15.0);
                say(g, l, &format!("−{}s", num_s(l.p.q("td", 0.0))), 0.45, -0.35, 0.55 * w, 9.0)
            })
            .net(|c| {
                let td = c.p.q("td", 0.0);
                let id = &c.id;
                let (i, o) = (&c.n[0], &c.n[1]);
                let s = if td > 0.0 {
                    vec![
                        format!("e_{id}i a_{id} 0 {i} 0 1"),
                        format!("t_{id} a_{id} 0 q_{id} 0 z0=1 td={}", e(td)),
                        format!("r_{id} q_{id} 0 1"),
                        format!("e_{id} {o} 0 q_{id} 0 1"),
                    ]
                } else {
                    vec![format!("e_{id} {o} 0 {i} 0 1")]
                };
                c.out.extend(s)
            }),
        Def::multi("cstep", "Escalón", "Step", "V", &[(2, 0)], [-1.2, -1.2, 2.0, 1.2])
            .leads(&[&[2.0, 0.0, 1.2, 0.0]])
            .num("v0", "Valor inicial", "Initial value", "V", "0")
            .num("v1", "Valor final", "Final value", "V", "1")
            .num("t0", "Empieza en", "Starts at", "s", "0")
            .label(|p| format!("{}→{} V", num_s(p.n("v0")), num_s(p.n("v1"))))
            .with(|d| {
                d.gnd_ref = true;
                d.source = true;
                d.vsrc = Some((0, GND));
                d.pn = vec!["OUT".into()];
                d.tags = "control escalon step entrada referencia setpoint"
            })
            .draw(|g, l| {
                g.line(&[1.2, 0.0, 2.0, 0.0]);
                g.rect(-1.2, -1.2, 1.2, 1.2, Ink::Panel);
                g.set(Ink::Accent, 1.3);
                seen(g, l, &[-0.8, 0.55, -0.15, 0.55, -0.15, -0.55, 0.8, -0.55])
            })
            .net(|c| {
                let p = c.p;
                let (a, b, t0) = (e(p.n("v0")), e(p.n("v1")), start(p));
                let tr = c.t_end * 1e-6;
                let s = format!(
                    "v_{} {} 0 dc {a} pwl(0 {a} {}{} {b})",
                    c.id,
                    c.n[0],
                    if t0 > 0.0 { format!("{} {a} ", e(t0)) } else { String::new() },
                    format!("{:.12e}", t0 + tr)
                );
                c.l(s)
            })
            .info(|_, a| vec![row("Salida", "Output", fmt(a.v(0), "V"))])
            .scope(|_| vec![tr("Salida", "Output", "V", Sig::V(0))]),
    ]
}
