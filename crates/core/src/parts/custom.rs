//! Parts made by the person: a block built from a circuit, or a pasted .model / .subckt.
use super::*;
use crate::compile::{nets_of, NetMap};
/// Register (or replace) a custom part so it can be placed like any other.
pub fn register(cu: &Custom) {
    let d = def(cu);
    with(|r| {
        r.defs.insert(cu.key.clone(), Rc::new(d));
    })
}
fn def(cu: &Custom) -> Def {
    if cu.kind == "model" {
        // a device model reuses the drawing of the matching part
        let base = cu.sub.as_str();
        if let Some(b) = with_base(base) {
            let mut d = b;
            d.id = cu.key.clone();
            d.name = (cu.name.clone(), cu.name.clone());
            d.params.clear();
            d.custom = Some(Rc::new(cu.clone()));
            d.net = model_net;
            d.label = |p| get(&p.ty).map_or(String::new(), |d| d.name.0.clone());
            d.check = None;
            if matches!(base, "npn" | "pnp" | "nmos" | "pmos" | "njf" | "pjf") {
                d.info = i_pins;
                d.draw = match base {
                    "npn" => |g, l| proxy(g, l, "npn"),
                    "pnp" => |g, l| proxy(g, l, "pnp"),
                    "nmos" => |g, l| proxy(g, l, "nmos"),
                    "pmos" => |g, l| proxy(g, l, "pmos"),
                    "njf" => |g, l| proxy(g, l, "njf"),
                    _ => |g, l| proxy(g, l, "pjf"),
                };
            }
            return d;
        }
    }
    let n = cu.pins.len();
    let l = n.div_ceil(2);
    let names: Vec<&str> = cu.pins.iter().map(|s| s.as_str()).collect();
    let w = names.iter().map(|s| s.chars().count()).max().unwrap_or(1).max(cu.name.chars().count() / 2);
    let hw = 3 + (w as i32) / 4;
    let mut d = Def::dip(&cu.key, &cu.name, &cu.name, &names[..l], &names[l..], hw);
    d.custom = Some(Rc::new(cu.clone()));
    d.net = if cu.kind == "block" { block_net } else { sub_net };
    d.label = |p| get(&p.ty).map_or(String::new(), |d| d.name.0.clone());
    d.scope = s_pins;
    d
}
fn with_base(id: &str) -> Option<Def> {
    [semis::defs()].into_iter().flatten().find(|d| d.id == id)
}
fn proxy(g: &mut dyn Pen, l: &Look, ty: &str) {
    if let Some(d) = get(ty) {
        let mut p = l.p.clone();
        p.ty = ty.into();
        (d.draw)(g, &Look { p: &p, at: l.at, frame: None, spin: 0.0 })
    }
}
fn cu(c: &Net) -> Rc<Custom> {
    get(&c.p.ty).and_then(|d| d.custom.clone()).unwrap_or_default()
}
fn first_word(code: &str, key: &str) -> String {
    code.lines()
        .find_map(|l| {
            let l = l.trim();
            if l.to_lowercase().starts_with(key) {
                l[key.len()..].split_whitespace().next().map(|s| s.trim_end_matches('(').to_string())
            } else {
                None
            }
        })
        .unwrap_or_default()
}
fn model_net(c: &mut Net) {
    let u = cu(c);
    c.model(u.code.trim());
    let m = first_word(&u.code, ".model");
    let n = &c.n;
    let id = &c.id;
    let vd = u.code.to_lowercase().contains("vdmos");
    let s = match u.sub.as_str() {
        "npn" => format!("q_{id} {} {} {} {m}", n[1], n[0], n[2]),
        "pnp" => format!("q_{id} {} {} {} {m}", n[2], n[0], n[1]),
        "nmos" => format!(
            "m_{id} {} {} {}{} {m}",
            n[1],
            n[0],
            n[2],
            if vd { String::new() } else { format!(" {}", n[2]) }
        ),
        "pmos" => format!(
            "m_{id} {} {} {}{} {m}",
            n[2],
            n[0],
            n[1],
            if vd { String::new() } else { format!(" {}", n[1]) }
        ),
        "njf" | "pjf" => format!("j_{id} {} {} {} {m}", n[1], n[0], n[2]),
        _ => format!("d_{id} {} {} {m}", n[0], n[1]),
    };
    c.l(s)
}
fn sub_net(c: &mut Net) {
    let u = cu(c);
    c.model(u.code.trim());
    let s = format!("x_{} {} {}", c.id, c.n.join(" "), first_word(&u.code, ".subckt"));
    c.l(s)
}
/// Flatten the inner circuit: labels named like a pin connect to it, everything else gets private nodes.
fn block_net(c: &mut Net) {
    let u = cu(c);
    let NetMap { of, .. } = nets_of(&u.comps, &u.wires);
    let mut map: HashMap<String, String> = HashMap::new();
    map.insert("0".into(), "0".into());
    for p in &u.comps {
        if p.ty == "label" {
            if let Some(k) = u.pins.iter().position(|n| n.eq_ignore_ascii_case(p.s("name").trim())) {
                if let Some(net) = of.get(&(p.x, p.y)) {
                    if net == "0" {
                        let s = format!("r_{}z{k} {} 0 1e-3", c.id, c.n[k]);
                        c.l(s)
                    } else if let Some(o) = map.get(net).cloned() {
                        if o != c.n[k] {
                            let s = format!("r_{}z{k} {} {o} 1e-3", c.id, c.n[k]);
                            c.l(s)
                        }
                    } else {
                        map.insert(net.clone(), c.n[k].clone());
                    }
                }
            }
        }
    }
    let id = c.id.clone();
    let mut fresh = vec![];
    for (j, p) in u.comps.iter().enumerate() {
        let Some(d) = get(&p.ty) else { continue };
        if d.no_sim || d.chip.is_some() {
            continue;
        }
        let n: Vec<String> = (0..d.pins.len())
            .map(|k| {
                let q = of.get(&d.pin(p, k)).cloned().unwrap_or_else(|| "0".into());
                map.entry(q.clone())
                    .or_insert_with(|| {
                        let s = format!("bn_{id}_{q}");
                        fresh.push(s.clone());
                        s
                    })
                    .clone()
            })
            .collect();
        let mut q = Net {
            p,
            id: format!("{id}q{}", p.id.to_lowercase()),
            n,
            tau: c.tau,
            t_end: c.t_end,
            win: c.win,
            ev: c.ev,
            pins: None,
            models: c.models,
            out: c.out,
            idx: c.idx + j,
            lev: levels::Levels::of(p),
        };
        levels::emit(&d, &mut q)
    }
    for f in fresh {
        c.l(format!("r_sh_{f} {f} 0 1e12"))
    }
}
/// Read a pasted manufacturer model. Returns the part ready to register, or why it cannot be used.
pub fn from_spice(code: &str, key: String) -> Result<Custom, String> {
    let text: String = code
        .lines()
        .map(|l| l.trim_end())
        .filter(|l| !l.trim_start().starts_with('*') && !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let low = text.to_lowercase();
    let mut c = Custom { key, code: text.clone(), ..Default::default() };
    if low.contains(".subckt") {
        if !low.contains(".ends") {
            return Err(t("El .subckt no termina en .ends", "The .subckt has no .ends line").into());
        }
        let i = low.find(".subckt").unwrap();
        let joined = text[i..].replace("\n+", " ");
        let head = joined.lines().next().unwrap_or("");
        let w: Vec<&str> = head
            .split_whitespace()
            .skip(1)
            .take_while(|x| !x.contains('=') && !x.eq_ignore_ascii_case("params:"))
            .collect();
        if w.len() < 3 {
            return Err(t(
                "El .subckt necesita nombre y al menos dos nodos",
                "The .subckt needs a name and at least two nodes",
            )
            .into());
        }
        c.kind = "spice".into();
        c.name = w[0].into();
        c.pins = w[1..].iter().map(|s| s.to_string()).collect();
        return Ok(c);
    }
    if low.contains(".model") {
        let name = first_word(&text, ".model");
        let i = low.find(".model").unwrap();
        let rest = low[i + 6..].trim_start();
        let ty = rest
            .split(|c: char| c.is_whitespace() || c == '(')
            .filter(|s| !s.is_empty())
            .nth(1)
            .unwrap_or("");
        let p = rest.contains("pchan");
        c.sub = match ty {
            "d" => "diode",
            "npn" => "npn",
            "pnp" => "pnp",
            "nmos" => "nmos",
            "pmos" => "pmos",
            "vdmos" => {
                if p {
                    "pmos"
                } else {
                    "nmos"
                }
            }
            "njf" => "njf",
            "pjf" => "pjf",
            _ => return Err(format!("{} '{ty}'", t("No conozco el tipo de modelo", "Unknown model type"))),
        }
        .into();
        c.kind = "model".into();
        c.name = name;
        return Ok(c);
    }
    Err(t("Pega un texto que tenga .model o .subckt", "Paste text that has a .model or a .subckt").into())
}
