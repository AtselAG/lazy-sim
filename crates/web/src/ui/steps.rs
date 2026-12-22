//! The program step by step: the buttons to move and the variables of that moment.
use super::Tool;
use crate::cx::Cx;
use cs_core::util::*;
use cs_editor::debug::Move;
use leptos::prelude::*;
use std::sync::Arc;

#[derive(Clone, PartialEq)]
struct Now {
    at: usize,
    of: usize,
    more: bool,
    t: f64,
    func: String,
    vars: Vec<(String, String, bool)>,
}

#[component]
pub fn Steps(cx: Cx, id: Arc<str>) -> impl IntoView {
    let i2 = id.clone();
    let now = Memo::new(move |_| {
        cx.live(|a| {
            let d = a.debug.as_ref().filter(|d| *d.chip == *i2)?;
            let at = a.step_at()?;
            let s = d.tr.steps[at];
            Some(Now {
                at,
                of: d.tr.steps.len(),
                more: d.tr.cut,
                t: s.t,
                func: d.tr.funcs.get(s.func as usize).cloned().unwrap_or_default(),
                vars: d.tr.vars(at),
            })
        })
    });
    let go = move |icon: &'static str, es: &'static str, en: &'static str, key: &'static str, m: Move| {
        view! {
            <Tool icon name=Signal::derive(move || cx.see(|a| a.tip(t(es, en), key))) run=move |_| cx.act(|a| a.step(m)) />
        }
    };
    let begin = {
        let id = id.clone();
        move |_| cx.act(|a| a.debug(&id))
    };
    view! {
        <Show
            when=move || now.with(|n| n.is_some())
            fallback=move || view! {
                <div class="body">
                    <button class="btn main" on:click=begin.clone()>{t("Empezar aquí", "Start here")}</button>
                    <p class="quiet">{t(
                        "Detiene el programa en este instante y lo recorre línea por línea, hacia adelante o hacia atrás. El circuito se queda en el momento de cada línea.",
                        "Stops the program at this moment and walks through it line by line, forwards or backwards. The circuit stays at the moment of each line.",
                    )}</p>
                </div>
            }
        >
            <div class="steps">
                {go("step-back", "Línea anterior", "Previous line", "back", Move::Back)}
                {go("step-over", "Siguiente línea", "Next line", "over", Move::Over)}
                {go("step-into", "Entrar a la función", "Into the function", "into", Move::Into)}
                {go("step-out", "Salir de la función", "Out of the function", "out-of", Move::Out)}
                {go("step-mark", "Hasta la siguiente marca", "To the next mark", "to-mark", Move::Mark)}
                <span>{move || now.get().map(|n| {
                    let f = if n.func.starts_with("ISR") { n.func.clone() } else { format!("{}()", n.func) };
                    format!("{f}  {}  {} {} {}{}", fmt(n.t, "s"), n.at + 1, t("de", "of"), n.of, if n.more { "+" } else { "" })
                })}</span>
                {
                    let id = id.clone();
                    view! { <Tool icon="close" name=Signal::derive(move || cx.see(|a| a.tip(t("Terminar", "Finish"), "debug"))) run=move |_| cx.act(|a| a.debug(&id)) /> }
                }
            </div>
            <div class="vars">
                {move || now.get().map(|n| if n.vars.is_empty() {
                    view! { <p class="quiet">{t("Todavía no hay variables", "There are no variables yet")}</p> }.into_any()
                } else {
                    n.vars.into_iter().map(|(k, v, new)| view! {
                        <div class:new=new><b>{k}</b><span>{v}</span></div>
                    }).collect_view().into_any()
                })}
            </div>
        </Show>
    }
}
