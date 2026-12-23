//! The panels. Each file is one area of the screen; [`Root`] puts them together.
mod code;
mod context;
mod dock;
mod icons;
mod inspector;
mod keys;
mod learn;
mod menu;
mod parts;
mod real;
mod shell;
mod steps;
mod tour;
mod window;

use crate::{cx::Cx, stage::Stage, symbol};
use cs_core::doc::Doc;
use cs_editor::state::Screen;
use icons::Icon;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use window::Grip;

/// The whole page. It is rebuilt when the language changes, so plain texts need no signals.
#[component]
pub fn Root() -> impl IntoView {
    let cx = Cx::new();
    view! {
        <div
            id="app"
            style=move || {
                let dock = cx.see(|a| if a.open.dock && !a.narrow { a.prefs.dock_h + 12.0 } else { 0.0 });
                let [parts, side, code] = cx.see(|a| [a.prefs.parts_w, a.prefs.side_w, a.prefs.code_w]);
                format!(
                    "{}--dock:{dock}px;--parts:{parts}px;--side:{side}px;--code:{code}px;--guide:{}px;",
                    cx.theme.get().vars(),
                    cx.see(|a| if a.guide.is_some() { a.guide_h + 8.0 } else { 0.0 })
                )
            }
            class:phone=move || cx.see(|a| a.narrow)
            class:flat=move || cx.see(|a| a.flat)
            class:busy=move || cx.see(|a| a.open != Default::default() || a.code_for.is_some())
            class:touch=move || cx.see(|a| a.touch)
            class:docked=move || cx.see(|a| a.open.dock)
        >
            <Stage cx />
            {move || {
                cx.lang.track();
                view! {
                    <div class="shell" prop:inert=move || cx.see(|a| a.screen != Screen::Edit)>
                        <shell::Shell cx />
                    </div>
                    <Show when=move || cx.see(|a| a.screen != Screen::Edit)>
                        <menu::Menu cx />
                    </Show>
                    <Show when=move || cx.see(|a| a.guide.is_some() && a.screen == Screen::Edit)>
                        <learn::Card cx />
                    </Show>
                    <Show when=move || cx.see(|a| a.tour.is_some() && a.screen == Screen::Edit)>
                        <tour::Tour cx />
                    </Show>
                    <context::Context cx />
                    <shell::Toast cx />
                }
            }}
        </div>
    }
}

/// Move the keyboard to a field once it is on the page.
pub fn focus_soon(id: &'static str) {
    set_timeout(
        move || {
            let el = document().get_element_by_id(id);
            if let Some(e) = el.and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
                let _ = e.focus();
                if let Some(i) = e.dyn_ref::<web_sys::HtmlInputElement>() {
                    i.select()
                }
            }
        },
        std::time::Duration::from_millis(60),
    )
}

/// A round icon button with its name as tooltip.
#[component]
fn Tool(
    #[prop(optional)] id: Option<&'static str>,
    #[prop(into)] icon: Signal<&'static str>,
    #[prop(into)] name: Signal<String>,
    #[prop(optional, into)] on: Signal<bool>,
    #[prop(optional, into)] off: Signal<bool>,
    #[prop(into)] run: Callback<()>,
) -> impl IntoView {
    view! {
        <button
            id=id
            class="tool"
            class:on=on
            title=name
            aria-label=name
            aria-pressed=move || on.get().then_some("true")
            disabled=off
            on:click=move |_| run.run(())
        >
            <Icon name=icon />
        </button>
    }
}

/// One option out of several, such as a tab or a filter.
#[component]
fn Chip(
    #[prop(into)] name: String,
    #[prop(into)] on: Signal<bool>,
    #[prop(into)] run: Callback<()>,
) -> impl IntoView {
    view! {
        <button class="chip" class:on=on aria-pressed=move || on.get().to_string() on:click=move |_| run.run(())>
            {name}
        </button>
    }
}

/// Small picture of a circuit that opens it.
#[component]
fn Thumb(doc: Doc, #[prop(into)] name: String, #[prop(into)] run: Callback<()>) -> impl IntoView {
    view! {
        <button class="thumb" aria-label=name inner_html=symbol::circuit(&doc) on:click=move |_| run.run(()) />
    }
}
