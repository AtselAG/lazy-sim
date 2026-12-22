//! The menu of the right button (or of holding a finger still), for whatever it was pressed on.
use super::Icon;
use crate::{browser, cx::Cx, theme::css};
use cs_core::{parts, util::*, wires};
use cs_editor::{
    file,
    keys::{shown, Act},
    state::App,
};
use leptos::{ev, html, prelude::*};
use std::sync::Arc;

#[derive(Clone)]
struct Item {
    icon: &'static str,
    name: String,
    key: String,
    run: Arc<dyn Fn(&mut App) + Send + Sync>,
}
#[derive(Clone)]
enum Row {
    Do(Item),
    Line,
    Colours,
}

/// Copy a link that opens this circuit anywhere.
pub fn copy_link(a: &mut App) {
    let l = file::link(&a.doc);
    browser::copy(&l);
    a.say(t("Link copiado", "Link copied"))
}

fn rows(a: &App) -> Vec<Row> {
    let mut v = vec![];
    let act = |icon, es, en, id: &str, k: Act| {
        let key = a.keys_of(id).first().map_or(String::new(), |k| shown(k, a.prefs.es));
        Row::Do(Item { icon, name: t(es, en).into(), key, run: Arc::new(move |a| a.run(k)) })
    };
    let own = |icon, name: String, f: Arc<dyn Fn(&mut App) + Send + Sync>| {
        Row::Do(Item { icon, name, key: String::new(), run: f })
    };
    if !a.sel.is_empty() {
        if let Some((p, d)) = a.one().and_then(|p| Some((p, parts::get(&p.ty)?))) {
            if d.chip.is_some() {
                let id = p.id.clone();
                v.push(own(
                    "code",
                    t("Abrir el programa", "Open the program").into(),
                    Arc::new(move |a| a.code_for = Some(id.clone())),
                ))
            }
            for (k, s) in (d.scope)(p).into_iter().enumerate().take(3) {
                let id = p.id.clone();
                v.push(own(
                    "scope",
                    format!("{} {}", t("Medir", "Measure"), s.0.to_lowercase()),
                    Arc::new(move |a| {
                        if !a.doc.scope.iter().any(|q| q.id == id && q.k == k) {
                            a.watch(&id, k)
                        }
                        a.open.dock = true
                    }),
                ))
            }
            if !v.is_empty() {
                v.push(Row::Line)
            }
        }
        v.push(act("rotate", "Girar", "Rotate", "rotate", Act::Rotate));
        v.push(act("flip", "Voltear", "Flip", "flip", Act::Flip));
        v.push(act("copy", "Duplicar", "Duplicate", "duplicate", Act::Duplicate));
        v.push(Row::Line);
        v.push(act("copy", "Copiar", "Copy", "copy", Act::Copy));
        v.push(act("cut", "Cortar", "Cut", "cut", Act::Cut));
        v.push(act("trash", "Borrar", "Delete", "delete", Act::Delete))
    } else if !a.wsel.is_empty() {
        v.push(Row::Colours);
        v.push(own("wire", t("Trazar de nuevo", "Route again").into(), Arc::new(|a| a.tidy(true))));
        v.push(own(
            "area",
            t("Seleccionar todo el nodo", "Select the whole node").into(),
            Arc::new(|a| {
                let all: Vec<u32> = a.wsel.iter().copied().collect();
                for w in all {
                    let n = wires::net(&a.doc, w);
                    a.wsel.extend(n)
                }
            }),
        ));
        v.push(act("trash", "Borrar", "Delete", "delete", Act::Delete))
    } else {
        if a.clip.is_some() {
            v.push(act("save", "Pegar aquí", "Paste here", "paste", Act::Paste));
            v.push(Row::Line)
        }
        let used: [(&str, &str, &str); 5] = [
            ("resistor", "Resistencia", "Resistor"),
            ("capacitor", "Capacitor", "Capacitor"),
            ("led", "LED", "LED"),
            ("vdc", "Fuente DC", "DC source"),
            ("ground", "Tierra", "Ground"),
        ];
        for (ty, es, en) in used {
            v.push(own(
                "plus",
                t(es, en).into(),
                Arc::new(move |a| {
                    if let Some(p) = a.hover {
                        a.arm(ty);
                        a.drop_part(Some(p))
                    }
                }),
            ))
        }
        v.push(act("search", "Otra pieza…", "Another part…", "find", Act::Find));
        v.push(Row::Line);
        v.push(act("area", "Seleccionar todo", "Select all", "all", Act::All));
        v.push(act("fit", "Ver todo", "Fit", "fit", Act::Fit));
        v.push(own("link", t("Copiar un link", "Copy a link").into(), Arc::new(copy_link)))
    }
    v
}

#[component]
pub fn Context(cx: Cx) -> impl IntoView {
    let at = Memo::new(move |_| cx.see(|a| a.menu));
    let shut = move || cx.act(|a| a.menu = None);
    let list = NodeRef::<html::Div>::new();
    // the keyboard goes to the menu when it opens
    Effect::new(move |_| {
        if let (Some(_), Some(el)) = (at.get(), list.get()) {
            if let Ok(Some(b)) = el.query_selector("button") {
                use wasm_bindgen::JsCast;
                let _ = b.unchecked_into::<web_sys::HtmlElement>().focus();
            }
        }
    });
    let keys = move |e: ev::KeyboardEvent| {
        let d = match e.key().as_str() {
            "ArrowDown" => 1i32,
            "ArrowUp" => -1,
            "Escape" | "Tab" => {
                e.prevent_default();
                e.stop_propagation();
                return shut();
            }
            _ => return e.stop_propagation(),
        };
        e.prevent_default();
        e.stop_propagation();
        use wasm_bindgen::JsCast;
        let Some(el) = list.get_untracked() else { return };
        let all = el.get_elements_by_tag_name("button");
        let n = all.length() as i32;
        let now = document().active_element();
        let i = (0..n).find(|i| all.item(*i as u32) == now).unwrap_or(0);
        if let Some(b) = all.item((i + d).rem_euclid(n) as u32) {
            let _ = b.unchecked_into::<web_sys::HtmlElement>().focus();
        }
    };
    view! {
        {move || at.get().map(|p| {
            let (v, size) = cx.peek(|a| (rows(a), a.size));
            let tall: f32 = v.iter().map(|r| match r { Row::Do(_) => 32.0, Row::Line => 9.0, Row::Colours => 44.0 }).sum::<f32>() + 14.0;
            let (x, y) = (p.0.min(size.0 - 244.0).max(8.0), p.1.min(size.1 - tall - 8.0).max(8.0));
            let one = move |r: Row| match r {
                Row::Line => view! { <hr /> }.into_any(),
                Row::Colours => {
                    let c = |i: usize| {
                        let paint = if i == 0 { "var(--wire)".into() } else { css(crate::theme::CABLES[i]) };
                        let name = if i == 0 { t("Según su voltaje", "By voltage").into() } else { format!("{} {i}", t("Color", "Colour")) };
                        view! {
                            <button class="swatch" class:auto=i == 0 title=name.clone() aria-label=name style=format!("--c:{paint}")
                                on:click=move |_| { cx.act(|a| a.colour_cables(i as u8)); shut() }></button>
                        }
                    };
                    view! { <div class="tints">{(0..crate::theme::CABLES.len()).map(c).collect_view()}</div> }.into_any()
                }
                Row::Do(i) => {
                    let run = i.run.clone();
                    view! {
                        <button role="menuitem" on:click=move |_| {
                            shut();
                            cx.act(|a| {
                                // the pointer left the sheet to come here: act where the menu was opened
                                a.hover = Some(p);
                                run(a)
                            });
                            if i.icon == "search" { super::focus_soon("find-part") }
                        }>
                            <Icon name=i.icon /><span>{i.name.clone()}</span><kbd>{i.key.clone()}</kbd>
                        </button>
                    }.into_any()
                }
            };
            view! {
                <div class="away" on:pointerdown=move |_| shut() on:contextmenu=move |e| { e.prevent_default(); shut() }></div>
                <div class="context" role="menu" node_ref=list style=format!("left:{x}px;top:{y}px") on:keydown=keys
                    on:contextmenu=move |e| e.prevent_default()>
                    {v.into_iter().map(one).collect_view()}
                </div>
            }
        })}
    }
}
