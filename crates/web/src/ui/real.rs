//! "Simulación real": parts with a part number, ICs, the person's own library and pasted SPICE models.
use super::Chip;
use crate::{browser, cx::Cx};
use cs_core::{parts::L2, real, util::*};
use cs_editor::state::Screen;
use leptos::prelude::*;

/// Filter, name, kinds in the database.
const FILTERS: [(&str, L2, &[&str]); 8] = [
    ("", ("Todos", "All"), &[]),
    ("d", ("Diodos", "Diodes"), &["d"]),
    ("schottky", ("Schottky", "Schottky"), &["schottky"]),
    ("zener", ("Zener", "Zener"), &["zener"]),
    ("led", ("LEDs", "LEDs"), &["led"]),
    ("bjt", ("BJT", "BJT"), &["npn", "pnp"]),
    ("mos", ("MOSFET", "MOSFET"), &["nmos", "pmos"]),
    ("jfet", ("JFET", "JFET"), &["njf", "pjf"]),
];
/// Rows shown at once; a longer list asks for a better search.
const MAX: usize = 150;

fn kind_name(k: &str) -> &'static str {
    match k {
        "d" => t("Diodo", "Diode"),
        "schottky" => "Schottky",
        "led" => "LED",
        "zener" => "Zener",
        "npn" => "NPN",
        "pnp" => "PNP",
        "nmos" => "MOSFET N",
        "pmos" => "MOSFET P",
        "njf" => "JFET N",
        _ => "JFET P",
    }
}

fn row(name: String, maker: String, about: String, run: impl Fn(&str) + 'static) -> impl IntoView {
    let n = name.clone();
    view! { <button class="line real" on:click=move |_| run(&n)><b>{name}</b><i>{maker}</i><span>{about}</span></button> }
}

#[component]
pub fn Real(cx: Cx) -> impl IntoView {
    let wanted = cx.peek(|a| a.real_for.clone());
    let kinds = StoredValue::new(wanted.as_ref().map(|w| w.1.clone()));
    let forced = kinds.with_value(|k| k.is_some());
    let kind = RwSignal::new(if cx.peek(|a| !a.spice.is_empty()) { "spice" } else { "" });
    let find = RwSignal::new(String::new());
    let maker = RwSignal::new(String::new());
    let chip = move |k: &'static str, n: &'static str| {
        view! { <Chip name=n on=Signal::derive(move || kind.get() == k) run=move |_| kind.set(k) /> }
    };
    let makers = move || {
        cx.rev.track();
        let db = real::db();
        let all = db
            .mfrs
            .iter()
            .map(|(m, n)| view! { <option value=m.to_string()>{format!("{m} ({n})")}</option> });
        all.collect_view()
    };
    let list = move || {
        cx.rev.track();
        let db = real::db();
        let q = find.get().trim().to_uppercase();
        let who = maker.get();
        let some: Vec<&str> = kinds
            .with_value(|k| k.clone())
            .unwrap_or_else(|| FILTERS.iter().find(|f| f.0 == kind.get()).map_or(vec![], |f| f.2.to_vec()));
        let mut v: Vec<&real::Real> = db
            .list
            .iter()
            .filter(|r| some.is_empty() || some.contains(&r.kind))
            .filter(|r| (who.is_empty() || r.mfr == who) && r.name.to_uppercase().contains(&q))
            .collect();
        if !q.is_empty() {
            v.sort_by_key(|r| (!r.name.to_uppercase().starts_with(&q), r.name.len()))
        }
        let n = v.len();
        let count = if n > MAX {
            format!(
                "{n} {}",
                t(
                    "piezas; escribe parte del número para afinar",
                    "parts; type part of the number to narrow it down"
                )
            )
        } else {
            format!("{n} {}", t("piezas", "parts"))
        };
        let rows = v.into_iter().take(MAX).map(|r| {
            let about = format!("{}  {}", kind_name(r.kind), r.ratings());
            row(r.name.to_string(), r.mfr.to_string(), about, move |n| cx.act(|a| a.assign_real(n)))
        });
        let none = (n == 0).then(|| {
            let s = t(
                "¿No está? Pega su modelo SPICE o carga una biblioteca en las pestañas de arriba.",
                "Not here? Paste its SPICE model or load a library in the tabs above.",
            );
            view! { <p>{s}</p> }
        });
        view! { <p class="quiet">{count}</p> {none} {rows.collect_view()} }
    };
    view! {
        {wanted.map(|w| view! {
            <p class="issue">
                {format!("{} {}", t("Eligiendo pieza para", "Choosing a part for"), w.0)}
                <button class="btn" on:click=move |_| cx.act(|a| { a.real_for = None; a.screen = Screen::Edit })>{t("Cancelar", "Cancel")}</button>
            </p>
        })}
        {(!forced).then(|| view! {
            <div class="chips">
                {FILTERS.map(|f| chip(f.0, t(f.1.0, f.1.1))).collect_view()}
                {chip("ic", t("Integrados", "ICs"))}
                {chip("spice", t("Pegar un modelo", "Paste a model"))}
                {chip("library", t("Mi biblioteca", "My library"))}
            </div>
        })}
        {move || match kind.get() {
            "ic" => view! { <Ics cx /> }.into_any(),
            "spice" => view! { <Paste cx /> }.into_any(),
            "library" => view! { <Library cx /> }.into_any(),
            _ => view! {
                <div class="chips">
                    <input class="find" type="search" placeholder=t("Número de parte: 2N2222, IRF540…", "Part number: 2N2222, IRF540…")
                        aria-label=t("Número de parte", "Part number")
                        prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) />
                    <select aria-label=t("Fabricante", "Maker") on:change=move |e| maker.set(event_target_value(&e))>
                        <option value="">{t("Todos los fabricantes", "Every maker")}</option>
                        {makers}
                    </select>
                </div>
                {list}
            }.into_any(),
        }}
    }
}

#[component]
fn Ics(cx: Cx) -> impl IntoView {
    let put = move |ty: &'static str| {
        move |n: &str| {
            let n = n.to_string();
            cx.act(|a| {
                a.arm(ty);
                if let Some(p) = &mut a.armed {
                    p.p.insert("part".into(), n.into());
                }
            })
        }
    };
    let amps = real::OPAMPS.iter().map(|o| {
        let s = format!("GBW {}  slew {} V/µs  {} {} V", fmt(o.2, "Hz"), o.3 / 1e6, t("hasta", "up to"), o.7);
        row(o.0.to_string(), o.1.to_string(), s, put("opamp"))
    });
    let regs = real::REGS.iter().map(|o| {
        let s = format!(
            "{} V  dropout {} V  {}  {} {} V",
            o.2,
            o.3,
            fmt(o.4, "A"),
            t("entrada hasta", "input up to"),
            o.5
        );
        row(o.0.to_string(), o.1.to_string(), s, put("vreg"))
    });
    view! {
        <h3>{t("Amplificadores operacionales", "Op-amps")}</h3>
        {amps.collect_view()}
        <h3>{t("Reguladores", "Regulators")}</h3>
        {regs.collect_view()}
    }
}

#[component]
fn Paste(cx: Cx) -> impl IntoView {
    view! {
        <p>{t("Pega el .model o .subckt que publica el fabricante, o abre su archivo.", "Paste the maker's .model or .subckt, or open its file.")}</p>
        <textarea class="ask" rows="10" spellcheck="false" aria-label=t("Modelo SPICE", "SPICE model")
            prop:value=move || cx.see(|a| a.spice.clone())
            on:input=move |e| { let v = event_target_value(&e); cx.quiet(|a| a.spice = v) }></textarea>
        {move || Some(cx.see(|a| a.spice_err.clone())).filter(|e| !e.is_empty()).map(|e| view! { <p class="issue bad">{e}</p> })}
        <div class="chips">
            <button class="btn main" on:click=move |_| cx.act(|a| a.add_spice())>{t("Crear componente", "Create part")}</button>
            <button class="btn" on:click=move |_| browser::open()>{t("Abrir archivo", "Open file")}</button>
        </div>
    }
}

#[component]
fn Library(cx: Cx) -> impl IntoView {
    let count = move || {
        cx.rev.track();
        real::imported().lines().filter(|l| !l.is_empty()).count()
    };
    let sure = RwSignal::new(false);
    let clear = move |_| {
        if sure.get_untracked() {
            cx.act(|a| a.forget_library())
        }
        sure.update(|s| *s = !*s)
    };
    view! {
        <p>{t(
            "Si tienes LTspice instalado, carga sus archivos standard.dio, standard.bjt, standard.mos y standard.jft (carpeta lib/cmp). También sirve cualquier .lib con varios .model.",
            "If you have LTspice installed, load its files standard.dio, standard.bjt, standard.mos and standard.jft (lib/cmp folder). Any .lib with several .model lines works too.",
        )}</p>
        <p class="quiet">{t(
            "Esos modelos son de quien los publica: se quedan en este navegador y no viajan en tus archivos ni en tu cuenta.",
            "Those models belong to whoever publishes them: they stay in this browser and never go into your files or your account.",
        )}</p>
        <p><b>{count}</b>{t(" piezas cargadas", " parts loaded")}</p>
        <div class="chips">
            <button class="btn main" on:click=move |_| browser::open()>{t("Cargar archivo", "Load a file")}</button>
            <button class="btn danger" on:click=clear>{move || if sure.get() { t("Sí, quitar todas", "Yes, remove all") } else { t("Quitar todas", "Remove all") }}</button>
        </div>
    }
}
