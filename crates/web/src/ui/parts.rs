//! The parts panel: tabs, groups and search. Drag a symbol to the sheet, or click it and then click the sheet.
use super::{Grip, Tool};
use crate::{cx::Cx, symbol};
use cs_core::{
    parts::{self, micros::Chip as Micro},
    util::*,
};
use cs_editor::state::{Screen, Section};
use leptos::{ev, prelude::*};
use std::{rc::Rc, time::Duration};

pub fn fold(s: &str) -> String {
    let plain = |c| match c {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' | 'ü' => 'u',
        c => c,
    };
    s.to_lowercase().chars().map(plain).collect()
}

/// Parts whose name or tags contain every word, best matches first.
pub fn found(q: &str) -> Vec<String> {
    let q = fold(q.trim());
    let mut v: Vec<(bool, String)> = parts::with(|r| {
        let hit = |d: &Rc<parts::Def>| {
            let (a, b) = (fold(d.title()), fold(&d.name.1));
            let all = format!("{a} {b} {} {} {}", d.id, fold(d.tags), fold(&d.name.0));
            let ok = q.split_whitespace().all(|w| all.contains(w));
            ok.then(|| (!(a.starts_with(&q) || b.starts_with(&q)), d.id.clone()))
        };
        r.defs.values().filter_map(hit).collect()
    });
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

/// Groups of a tab: name and part types.
pub fn groups(tab: &str, mine: Vec<String>) -> Vec<(String, Vec<String>)> {
    if tab == "mine" {
        return vec![(t("Creados por ti", "Made by you").into(), mine)];
    }
    parts::with(|r| {
        let tab = r.tabs.iter().find(|x| x.id == tab).or(r.tabs.first());
        let one = |g: &(parts::L2, Vec<&'static str>)| {
            (t(g.0 .0, g.0 .1).to_string(), g.1.iter().map(|s| s.to_string()).collect())
        };
        tab.map_or(vec![], |x| x.groups.iter().map(one).collect())
    })
}

/// One part. `small` leaves out nothing but room.
#[component]
pub fn Card(cx: Cx, ty: String) -> impl IntoView {
    let title = parts::get(&ty).map_or(String::new(), |d| d.title().to_string());
    let tip = cs_editor::learn::about(&ty).map_or(title.clone(), |s| format!("{title}: {s}"));
    let art = symbol::part(&ty);
    let kind = StoredValue::new(ty);
    let on = move || cx.see(|a| a.armed.as_ref().map_or(false, |p| kind.with_value(|t| *t == p.ty)));
    let arm = move || {
        let ty = kind.get_value();
        cx.act(|a| if a.armed.as_ref().map_or(false, |p| p.ty == ty) { a.armed = None } else { a.arm(&ty) })
    };
    let press = move |e: ev::PointerEvent| {
        if e.button() != 0 {
            return;
        }
        let from = (e.client_x() as f64, e.client_y() as f64);
        cx.extra.update_value(|x| x.grab = Some((kind.get_value(), from, false)));
        if e.pointer_type() == "touch" {
            // hold still for a moment to lift the part; moving earlier scrolls the list
            set_timeout(
                move || {
                    let mut go = None;
                    cx.extra.update_value(|x| {
                        if let Some((ty, at, going)) = x.grab.as_mut().filter(|g| g.1 == from && !g.2) {
                            let _ = at;
                            *going = true;
                            go = Some(ty.clone())
                        }
                    });
                    if let Some(ty) = go {
                        cx.act(|a| a.take(&ty))
                    }
                },
                Duration::from_millis(260),
            )
        } else if let Some(el) =
            e.target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok())
        {
            // let the sheet see where the part is dropped
            let _ = el.release_pointer_capture(e.pointer_id());
        }
    };
    let scroll = move |e: ev::TouchEvent| {
        if cx.peek(|a| a.carry) {
            e.prevent_default()
        } else {
            cx.extra.update_value(|x| x.grab = None)
        }
    };
    view! {
        <button
            class="part"
            class:on=on
            title=tip
            on:pointerdown=press
            on:touchmove=scroll
            on:contextmenu=move |e| e.prevent_default()
            on:click=move |_| arm()
        >
            <span class="art" inner_html=art />
            <span>{title}</span>
        </button>
    }
}

#[component]
pub fn Grid(cx: Cx, ids: Vec<String>) -> impl IntoView {
    view! { <div class="grid">{ids.into_iter().map(|ty| view! { <Card cx ty /> }).collect_view()}</div> }
}

/// Tabs down the side and the parts of the open one, or the results of a search.
#[component]
pub fn Browse(cx: Cx, tab: RwSignal<String>, #[prop(into)] field: String) -> impl IntoView {
    let find = RwSignal::new(String::new());
    let mine = Memo::new(move |_| cx.see(|a| a.doc.custom.iter().map(|c| c.key.clone()).collect::<Vec<_>>()));
    let tabs: Vec<(String, String)> = parts::with(|r| {
        r.tabs.iter().map(|x| (x.id.to_string(), t(x.name.0, x.name.1).to_string())).collect()
    });
    let one = move |(id, name): (String, String)| {
        let key = id.clone();
        let on = move || find.with(|f| f.trim().is_empty()) && tab.with(|t| *t == key);
        view! {
            <button class="tab" class:on=on on:click=move |_| {
                find.set(String::new());
                tab.set(id.clone())
            }>{name}</button>
        }
    };
    let body = move || {
        let q = find.get();
        if q.trim().is_empty() {
            let all = groups(&tab.get(), mine.get());
            let micros = tab.with(|t| t == "micros");
            return view! {
                {all.into_iter().map(|(n, ids)| view! { <h4>{n}</h4> <Grid cx ids /> }).collect_view()}
                {micros.then(|| view! { <MicroTable /> })}
            }
            .into_any();
        }
        let ids = found(&q);
        if !ids.is_empty() {
            return view! { <Grid cx ids /> }.into_any();
        }
        view! {
            <p class="quiet">
                {t(
                    "Nada con ese nombre. Si es un número de parte, búscalo en Simulación real.",
                    "Nothing by that name. If it is a part number, look in Real parts.",
                )}
            </p>
            <button class="btn" on:click=move |_| cx.act(|a| a.screen = Screen::Menu(Section::Real))>
                {t("Ir a Simulación real", "Go to Real parts")}
            </button>
        }
        .into_any()
    };
    view! {
        <input
            id=field
            class="find"
            type="search"
            placeholder=t("Buscar componente", "Find a part")
            aria-label=t("Buscar componente", "Find a part")
            prop:value=move || find.get()
            on:input=move |e| find.set(event_target_value(&e))
        />
        <div class="browse">
            <div class="tabs">
                {tabs.into_iter().map(one).collect_view()}
                <Show when=move || !mine.get().is_empty()>
                    {one(("mine".into(), t("Míos", "Mine").into()))}
                </Show>
            </div>
            <div class="list">{body}</div>
        </div>
    }
}

/// The panel over the sheet. It stays on the page while closed, so a part can be dragged out as it hides.
#[component]
pub fn Parts(cx: Cx) -> impl IntoView {
    let tab = RwSignal::new("sources".to_string());
    let open = Memo::new(move |_| cx.see(|a| a.open.parts.clone()));
    Effect::new(move |_| {
        if let Some(x) = open.get() {
            tab.set(x)
        }
    });
    view! {
        <aside class="panel parts" class:shut=move || open.get().is_none() aria-label=t("Componentes", "Parts")>
            <Grip cx left=false size=|p| &mut p.parts_w min=300.0 normal=376.0 />
            <div class="head">
                <b>{t("Componentes", "Parts")}</b>
                <Tool icon="close" name=t("Cerrar", "Close") run=move |_| cx.act(|a| a.open.parts = None) />
            </div>
            <Browse cx tab field="find-part" />
        </aside>
    }
}

/// The chips side by side.
#[component]
pub fn MicroTable() -> impl IntoView {
    let row = |id: &str| {
        let d = parts::get(id)?;
        let c: Rc<Micro> = d.chip.clone()?;
        let pwm = if c.pwm_all > 0.0 { t("todos", "all").into() } else { c.pwm.len().to_string() };
        Some(view! {
            <tr>
                <th>{d.title().to_string()}</th>
                <td>{format!("{}–{} V", c.vmin, c.vmax)}</td>
                <td>{format!("{} bits", c.int_bits)}</td>
                <td>{if c.adc.is_empty() { "—".into() } else { format!("{} × {} bits", c.adc.len(), c.adc_hw) }}</td>
                <td>{pwm}</td>
                <td>{if c.i2c.0 == c.i2c.1 { "—".into() } else { format!("{}, {}", c.name_of(c.i2c.0), c.name_of(c.i2c.1)) }}</td>
                <td>{format!("{:.0} mA", c.ipin * 1000.0)}</td>
            </tr>
        })
    };
    let ids: Vec<&str> = parts::tabs()
        .into_iter()
        .filter(|t| t.id == "micros")
        .flat_map(|t| t.groups)
        .flat_map(|g| g.1)
        .collect();
    view! {
        <h4>{t("Comparación", "Comparison")}</h4>
        <div class="scroll-x">
            <table>
                <thead>
                    <tr>
                        <th>{t("Chip", "Chip")}</th>
                        <th>{t("Alimentación", "Supply")}</th>
                        <th>"int"</th>
                        <th>"ADC"</th>
                        <th>"PWM"</th>
                        <th>"SDA, SCL"</th>
                        <th>{t("Por pin", "Per pin")}</th>
                    </tr>
                </thead>
                <tbody>{ids.into_iter().map(row).collect_view()}</tbody>
            </table>
        </div>
    }
}
