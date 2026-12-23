//! Plain-language review of a circuit: wiring mistakes before the run, ratings and program errors after it.
use crate::{
    compile::Job,
    doc::*,
    parts,
    res::{At, Res},
    util::*,
};
use std::collections::HashMap;
#[derive(Clone, Copy, PartialEq, Debug, PartialOrd, Eq, Ord)]
pub enum Level {
    Bad,
    Warn,
    Tip,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub level: Level,
    pub id: String,
    pub text: String,
}
fn is(level: Level, id: &str, text: String) -> Issue {
    Issue { level, id: id.into(), text }
}
pub fn wiring(doc: &Doc, j: &Job) -> Vec<Issue> {
    let mut o = vec![];
    let mut uses: HashMap<&String, usize> = HashMap::new();
    for n in j.pin_net.values() {
        *uses.entry(n).or_default() += 1
    }
    for id in &j.loops {
        o.push(is(Level::Warn, id, t("está en paralelo con otra fuente de voltaje, o en corto. Le puse 1 mΩ en serie para poder calcular.", "is in parallel with another voltage source, or shorted. I added 1 mΩ in series so it can be solved.").into()))
    }
    for m in &j.missing {
        o.push(is(Level::Bad, m, t("ya no existe como componente", "no longer exists as a part").into()))
    }
    for p in &doc.comps {
        let Some(d) = parts::get(&p.ty) else { continue };
        if d.no_sim || d.pins.is_empty() || matches!(p.ty.as_str(), "testpoint" | "probe" | "rail") {
            continue;
        }
        if d.params.iter().any(|q| matches!(q.kind, parts::PK::Real(_))) {
            let n = p.s("part");
            if !n.is_empty() && crate::real::find(&n).is_none() {
                o.push(is(Level::Warn, &p.id, format!("{} {n}, {}", t("pide la pieza", "asks for part"), t("que no está cargada: se simula con el modelo ideal. Carga tu librería para usarla.", "which is not loaded: the ideal model is used instead. Load your library to use it."))))
            }
        }
        let net = |k: usize| j.pin_net.get(&(p.id.clone(), k));
        let open: Vec<usize> = (0..d.pins.len())
            .filter(|k| net(*k).map_or(true, |n| n != "0" && uses[n] < 2) && !parts::control::unused(p, *k))
            .collect();
        if open.len() == d.pins.len() {
            o.push(is(
                Level::Tip,
                &p.id,
                t("no está conectado a nada", "is not connected to anything").into(),
            ))
        } else if d.two && !open.is_empty() {
            o.push(is(
                Level::Warn,
                &p.id,
                t(
                    "tiene un extremo suelto, no puede pasar corriente",
                    "has one loose end, so no current can flow",
                )
                .into(),
            ))
        } else if d.pins.len() <= 5 && d.chip.is_none() {
            for k in open {
                let n = d.pin_name(k);
                if n != "OUT" && !n.starts_with('Q') && n != "DIS" {
                    o.push(is(
                        Level::Tip,
                        &p.id,
                        format!("{} {n} {}", t("tiene el pin", "has pin"), t("suelto", "unconnected")),
                    ))
                }
            }
        }
        if d.two && net(0).is_some() && net(0) == net(1) && !j.loops.contains(&p.id) {
            o.push(is(
                Level::Tip,
                &p.id,
                t("tiene sus dos extremos en el mismo cable", "has both ends on the same wire").into(),
            ))
        }
    }
    o
}
pub fn after(doc: &Doc, r: &Res) -> Vec<Issue> {
    let mut o = vec![];
    for p in &doc.comps {
        let Some(at) = At::new(r, p, r.end) else { continue };
        let own = at.d.check.map_or(vec![], |f| f(p, &at));
        for q in own.into_iter().chain(parts::levels::check(&at)) {
            o.push(is(if q.hurt { Level::Bad } else { Level::Warn }, &p.id, q.text))
        }
    }
    if r.imax > 100.0 {
        o.push(is(
            Level::Bad,
            "",
            format!(
                "{} ({}). {}",
                t("Hay una corriente enorme", "There is a huge current"),
                fmt(r.imax, "A"),
                t("Casi seguro es un corto.", "Almost certainly a short.")
            ),
        ))
    }
    o
}
/// Turn ngspice's messages into something a person can act on.
pub fn friendly(err: &[String]) -> String {
    let all = err.join("\n").to_lowercase();
    if all.contains("singular matrix") {
        return t(
            "El circuito no tiene solución única: revisa fuentes en corto o partes sin referencia a tierra.",
            "The circuit has no unique solution: look for shorted sources or parts with no path to ground.",
        )
        .into();
    }
    if all.contains("timestep too small") || all.contains("time step too small") {
        return t("ngspice no pudo avanzar: algo cambia demasiado rápido. Revisa valores extremos, o ponle una resistencia pequeña a los capacitores e inductores que conmutan.", "ngspice could not advance: something changes too fast. Check extreme values, or add a small resistance to switched capacitors and inductors.").into();
    }
    if all.contains("timed out") {
        return t(
            "La simulación tardó demasiado. Usa una ventana de tiempo más corta.",
            "The run took too long. Use a shorter time window.",
        )
        .into();
    }
    let last = err
        .iter()
        .rev()
        .find(|x| !x.trim().is_empty() && !x.to_lowercase().starts_with("warning"))
        .or(err.last());
    format!("ngspice: {}", last.map_or(t("no devolvió resultado", "no result returned"), |s| s.trim()))
}
