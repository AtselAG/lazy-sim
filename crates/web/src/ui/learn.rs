//! The card that walks through a lesson or explains an example, and the Learn page of the menu.
use super::{Icon, Tool};
use crate::{cx::Cx, stage};
use cs_core::{export, util::*};
use cs_editor::{
    learn::{ideas, story, Guide, Point, LESSONS},
    App,
};
use leptos::prelude::*;

/// Where to draw the ring, in pixels of the page.
fn target(a: &App) -> Result<[f32; 4], &'static str> {
    const NONE: Result<[f32; 4], &str> = Err("");
    let Some(Guide::Lesson(i, n, false)) = a.guide else { return NONE };
    let Some(s) = LESSONS[i].steps.get(n) else { return NONE };
    match s.point {
        Point::Nothing => NONE,
        Point::Parts if a.open.parts.is_some() => NONE,
        Point::Parts => Err(if a.narrow { ".bar button:nth-child(1)" } else { "#open-parts" }),
        Point::Instruments if a.open.dock => Err(".dock .head > select"),
        Point::Instruments => Err(if a.narrow { ".bar button:nth-child(4)" } else { "#open-scope" }),
        Point::Menu => Err("#open-menu"),
        // once it is selected, what to touch next is in its panel; switches are touched on the sheet
        Point::Part(id)
            if a.one().map_or(false, |p| p.id == id && !matches!(&*p.ty, "switch" | "logicin")) =>
        {
            NONE
        }
        Point::Part(id) => a.part(id).map_or(NONE, |p| {
            let b = export::part_box(p);
            let (p, q) = (a.view.to(b[0], b[1]), a.view.to(b[2], b[3]));
            Ok([p.0, p.1, q.0 - p.0, q.1 - p.1])
        }),
    }
}

#[component]
pub fn Card(cx: Cx) -> impl IntoView {
    let guide = Memo::new(move |_| cx.see(|a| a.guide.clone()));
    let open = Memo::new(move |_| cx.see(|a| a.unfold));
    let ring = move || {
        let b = match cx.live(target) {
            Ok(b) => b,
            Err("") => return None,
            Err(css) => {
                let r = document().query_selector(css).ok()??.get_bounding_client_rect();
                [r.x() as f32, r.y() as f32, r.width() as f32, r.height() as f32]
            }
        };
        Some(format!(
            "left:{}px;top:{}px;width:{}px;height:{}px",
            b[0] - 5.0,
            b[1] - 5.0,
            b[2] + 10.0,
            b[3] + 10.0
        ))
    };
    let place = move || {
        cx.see(|a| {
            // in the middle of what the panels leave free
            let c = stage::panels(a);
            if stage::beside(a) {
                let w = a.size.0 * 0.42;
                return format!("left:{}px;top:{}px;width:{}px", a.size.0 - w, c[1], w - 62.0);
            }
            let room = (a.size.0 - c[0] - c[2] - 8.0).max(200.0);
            let w = room.min(470.0);
            format!("left:{}px;top:{}px;width:{w}px", c[0] + (room - w) / 2.0 + 4.0, c[1])
        })
    };
    let fold = move || {
        view! {
            <Tool
                icon=Signal::derive(move || if open.get() { "up" } else { "down" })
                name=Signal::derive(move || if open.get() { t("Doblar", "Fold") } else { t("Desdoblar", "Unfold") }.to_string())
                run=move |_| cx.act(|a| a.unfold = !a.unfold)
            />
            <Tool icon="close" name=t("Cerrar", "Close") run=move |_| cx.act(|a| a.guide = None) />
        }
    };
    let next = move |_| cx.act(|a| a.next_step());
    view! {
        {move || ring().map(|s| view! { <div class="ring" style=s></div> })}
        <section id="guide" class="guide" style=place aria-label=t("Guía", "Guide") aria-live="polite">
            {move || guide.get().map(|g| match g {
                Guide::Example(id) => {
                    let name = cx.peek(|a| a.proj.name.clone());
                    view! {
                        <header>
                            <b>{move || if open.get() { name.clone() } else { t("¿Qué pasa en este circuito?", "What happens in this circuit?").into() }}</b>
                            {fold()}
                        </header>
                        {move || open.get().then(|| story(&id)).flatten().map(|(why, tip)| view! {
                            <p>{why}</p>
                            <p class="tip"><b>{t("Prueba", "Try")}</b> {tip}</p>
                        })}
                    }.into_any()
                }
                Guide::Lesson(i, n, done) => {
                    let l = &LESSONS[i];
                    let all = l.steps.len();
                    let bar = (0..all).map(|k| view! { <i class:on=k < n || (k == n && done)></i> }).collect_view();
                    let body = move || match l.steps.get(n) {
                        Some(s) => view! {
                            <p class:did=done>{done.then(|| view! { <Icon name="check" /> })} {t(s.say.0, s.say.1)}</p>
                            {done.then(|| s.why).flatten().map(|w| view! { <p class="tip">{t(w.0, w.1)}</p> })}
                            <footer>
                                <span>{format!("{} {} {all}", n + 1, t("de", "of"))}</span>
                                {if done {
                                    view! { <button class="btn main" on:click=next>{if n + 1 == all { t("Terminar", "Finish") } else { t("Siguiente", "Next") }}</button> }.into_any()
                                } else {
                                    view! { <button class="btn" on:click=next>{t("Saltar este paso", "Skip this step")}</button> }.into_any()
                                }}
                            </footer>
                        }.into_any(),
                        None => {
                            let more = LESSONS.get(i + 1);
                            view! {
                                <p>{t("Terminaste esta lección. El circuito es tuyo: cámbialo y mira qué pasa.", "You finished this lesson. The circuit is yours: change it and see what happens.")}</p>
                                <footer>
                                    <span></span>
                                    <button class="btn" on:click=move |_| cx.act(|a| a.guide = None)>{t("Seguir aquí", "Stay here")}</button>
                                    {more.map(|m| view! {
                                        <button class="btn main" on:click=move |_| cx.act(|a| a.start_lesson(i + 1))>{format!("{}: {}", t("Sigue", "Up next"), t(m.name.0, m.name.1))}</button>
                                    })}
                                </footer>
                            }.into_any()
                        }
                    };
                    view! {
                        <header><b>{t(l.name.0, l.name.1)}</b> {fold()}</header>
                        <div class="steps-bar" aria-hidden="true">{bar}</div>
                        {move || open.get().then(body)}
                    }.into_any()
                }
            })}
        </section>
    }
}

/// The first lesson not finished yet.
pub fn pending(a: &App) -> Option<usize> {
    LESSONS.iter().position(|l| !a.prefs.learned.contains(l.id))
}

#[component]
pub fn Learn(cx: Cx) -> impl IntoView {
    let next = cx.peek(pending);
    let lesson = |(i, l): (usize, &'static cs_editor::learn::Lesson)| {
        let done = cx.peek(|a| a.prefs.learned.contains(l.id));
        view! {
            <button class="lesson" class:done=done class:next=next == Some(i) on:click=move |_| cx.act(|a| a.start_lesson(i))>
                <span class="mark">{if done { view! { <Icon name="check" /> }.into_any() } else { view! { {i + 1} }.into_any() }}</span>
                <b>{t(l.name.0, l.name.1)}</b>
                <span>{t(l.what.0, l.what.1)}</span>
            </button>
        }
    };
    let idea = |(name, text): (&'static str, [&'static str; 2])| {
        view! {
            <details class="idea">
                <summary>{name}<Icon name="down" /></summary>
                <p>{text[0]}</p>
                <p>{text[1]}</p>
            </details>
        }
    };
    view! {
        <h3>{t("Lecciones", "Lessons")}</h3>
        <div class="lessons">{LESSONS.iter().enumerate().map(lesson).collect_view()}</div>
        <h3>{t("Ideas básicas", "Basic ideas")}</h3>
        {ideas().into_iter().map(idea).collect_view()}
        <p class="quiet after">{t(
            "Al seleccionar una pieza, su panel también explica qué hace. Cada ejemplo trae su explicación y algo para probar.",
            "When you select a part, its panel also explains what it does. Every example comes with an explanation and something to try.",
        )}</p>
    }
}
