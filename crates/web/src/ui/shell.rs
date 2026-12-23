//! What floats over the sheet: title, transport, tools, zoom, messages and the phone bars.
use super::{code::Code, dock::Dock, inspector::Inspector, parts::Parts, Icon, Tool};
use crate::cx::Cx;
use cs_core::{check::Level, parts, util::*};
use cs_editor::{
    host::Engine,
    state::{App, Open, Screen, Section, Tool as Hand},
};
use leptos::prelude::*;

#[component]
pub fn Shell(cx: Cx) -> impl IntoView {
    let phone = Memo::new(move |_| cx.see(|a| a.narrow));
    let code = Memo::new(move |_| cx.see(|a| a.code_for.clone()));
    let side = Memo::new(move |_| {
        cx.see(
            |a| if a.narrow { a.open.info } else { a.open.sheet || !a.sel.is_empty() || !a.wsel.is_empty() },
        )
    });
    let loose = Memo::new(move |_| cx.see(|a| a.prefs.code_win.float && !a.narrow));
    let dock = Memo::new(move |_| cx.see(|a| a.open.dock));
    view! {
        <header class="top">
            <Title cx />
            <Transport cx />
            <Show when=move || !phone.get()>
                <Actions cx />
            </Show>
        </header>
        <Show when=move || phone.get() fallback=move || view! { <Rail cx /> <Status cx /> }>
            <PhoneBar cx />
        </Show>
        <Parts cx />
        // a floating program leaves the right side free for the details
        <Show when=move || side.get() && (code.get().is_none() || loose.get())>
            <Inspector cx />
        </Show>
        {move || code.get().map(|id| view! { <Code cx id /> })}
        <Show when=move || dock.get()>
            <Dock cx />
        </Show>
        <Banner cx />
    }
}

#[component]
fn Title(cx: Cx) -> impl IntoView {
    view! {
        <div class="pill">
            <Tool
                id="open-menu"
                icon="menu"
                name=t("Menú", "Menu")
                run=move |_| cx.act(|a| a.screen = Screen::Menu(Section::Start))
            />
            <input
                class="name"
                aria-label=t("Nombre del circuito", "Circuit name")
                maxlength="48"
                prop:value=move || cx.see(|a| a.proj.name.clone())
                on:change=move |e| cx.act(|a| a.set_name(&event_target_value(&e)))
            />
            <Tool
                icon="undo"
                name=Signal::derive(move || cx.see(|a| a.tip(t("Deshacer", "Undo"), "undo")))
                off=Signal::derive(move || cx.see(|a| a.hi == 0))
                run=move |_| cx.act(|a| a.undo(-1))
            />
            <Tool
                icon="redo"
                name=Signal::derive(move || cx.see(|a| a.tip(t("Rehacer", "Redo"), "redo")))
                off=Signal::derive(move || cx.see(|a| a.hi + 1 >= a.hist.len()))
                run=move |_| cx.act(|a| a.undo(1))
            />
            <Show when=move || cx.see(|a| a.narrow)>
                <Count cx />
            </Show>
        </div>
    }
}

#[component]
fn Transport(cx: Cx) -> impl IntoView {
    let playing = Signal::derive(move || cx.see(|a| a.sim.playing));
    let share = move || {
        cx.live(|a| a.sim.res.as_ref().filter(|r| r.end > 0.0).map_or(0.0, |r| a.sim.now / r.end * 1000.0))
    };
    let clock = move || {
        cx.live(|a| match &a.sim.res {
            Some(r) => format!("{} / {}", fmt(a.sim.now, "s"), fmt(r.end, "s")),
            None => "—".into(),
        })
    };
    view! {
        <div class="pill transport">
            <Tool
                icon=Signal::derive(move || if playing.get() { "pause" } else { "play" })
                name=Signal::derive(move || {
                    let n = if playing.get() { t("Pausa", "Pause") } else { t("Correr", "Run") };
                    cx.see(|a| a.tip(n, "play"))
                })
                run=move |_| cx.act(|a| a.sim.playing = !a.sim.playing)
            />
            <Tool icon="restart" name=Signal::derive(move || cx.see(|a| a.tip(t("Volver al inicio", "Back to the start"), "restart"))) run=move |_| cx.act(|a| a.restart()) />
            <input
                type="range"
                min="0"
                max="1000"
                step="1"
                aria-label=t("Instante de la simulación", "Moment of the simulation")
                prop:value=move || share().to_string()
                style=move || format!("--at:{:.1}%", share() / 10.0)
                on:input=move |e| {
                    let k: f64 = event_target_value(&e).parse().unwrap_or(0.0);
                    cx.act(|a| {
                        a.sim.playing = false;
                        a.sim.now = a.sim.res.as_ref().map_or(0.0, |r| r.end) * k / 1000.0
                    })
                }
            />
            <span class="clock">{clock}</span>
        </div>
    }
}

fn worries(a: &App) -> usize {
    a.sim.issues.iter().filter(|i| i.level != Level::Tip).count() + !a.sim.err.is_empty() as usize
}

/// How many things the review found; opens them.
#[component]
fn Count(cx: Cx) -> impl IntoView {
    let n = Memo::new(move |_| cx.see(worries));
    view! {
        <Show when=move || { n.get() > 0 }>
            <button
                class="count"
                title=t("Hay cosas que revisar", "Some things need a look")
                on:click=move |_| cx.act(|a| a.screen = Screen::Menu(Section::Review))
            >
                <Icon name="alert" />
                {move || n.get()}
            </button>
        </Show>
    }
}

#[component]
fn Actions(cx: Cx) -> impl IntoView {
    let go = move |s| cx.act(|a| a.screen = Screen::Menu(s));
    view! {
        <div class="pill">
            <Count cx />
            <Tool icon="save" name=t("Exportar y descargar", "Export and download") run=move |_| go(Section::Export) />
            <Tool icon="ask" name=t("Preguntar al asistente", "Ask the assistant") run=move |_| go(Section::Assistant) />
            <Tool
                icon="settings"
                name=Signal::derive(move || cx.see(|a| a.tip(t("Opciones de la hoja", "Sheet options"), "sheet")))
                on=Signal::derive(move || cx.see(|a| a.open.sheet && a.sel.is_empty() && a.wsel.is_empty()))
                run=move |_| cx.act(|a| {
                    let here = a.sel.is_empty() && a.wsel.is_empty();
                    a.open.sheet = !(a.open.sheet && here);
                    a.code_for = None;
                    a.clear_sel()
                })
            />
        </div>
    }
}

/// Tools and panels, down the left side.
#[component]
fn Rail(cx: Cx) -> impl IntoView {
    let hand = move |k: Hand| {
        let on = Signal::derive(move || cx.see(|a| a.tool == k));
        let run = Callback::new(move |_: ()| cx.act(|a| a.pick(k)));
        (on, run)
    };
    let named = move |es: &'static str, en: &'static str, id: &'static str| {
        Signal::derive(move || {
            cx.see(|a| if id.is_empty() { t(es, en).to_string() } else { a.tip(t(es, en), id) })
        })
    };
    let one = |k, icon: &'static str, es, en, id| {
        let (on, run) = hand(k);
        view! { <Tool icon name=named(es, en, id) on run /> }
    };
    let tab = move |id: &'static str, icon: &'static str, es, en, key| {
        let tag = if id == "sources" { "open-parts" } else { "open-micros" };
        let on = Signal::derive(move || {
            cx.see(|a| a.open.parts.as_deref().map_or(false, |p| (p == "micros") == (id == "micros")))
        });
        let run = move |_| {
            let was = on.get_untracked();
            cx.act(|a| a.open.parts = if was { None } else { Some(id.into()) });
        };
        view! { <Tool id=tag icon name=named(es, en, key) on run /> }
    };
    view! {
        <nav class="rail" aria-label=t("Herramientas", "Tools")>
            {one(Hand::Select, "select", "Elegir (Esc)", "Select (Esc)", "")}
            {one(Hand::Wire, "wire", "Cable", "Wire", "wire")}
            {one(Hand::Box, "area", "Seleccionar por área", "Select an area", "area")}
            {one(Hand::Pan, "pan", "Mover la hoja, o Espacio y arrastrar", "Move the sheet, or Space and drag", "pan")}
            <hr />
            {tab("sources", "parts", "Componentes", "Parts", "find")}
            {tab("micros", "chip", "Microcontroladores", "Microcontrollers", "micros")}
            <Tool
                icon="real"
                name=t("Simulación real: piezas de fabricante", "Real parts from manufacturers")
                run=move |_| cx.act(|a| a.screen = Screen::Menu(Section::Real))
            />
            <hr />
            <Tool
                id="open-scope"
                icon="scope"
                name=Signal::derive(move || cx.see(|a| a.tip(t("Instrumentos", "Instruments"), "scope")))
                on=Signal::derive(move || cx.see(|a| a.open.dock))
                run=move |_| cx.act(|a| a.open.dock = !a.open.dock)
            />
        </nav>
    }
}

/// Zoom and the state of the engine, bottom right.
#[component]
fn Status(cx: Cx) -> impl IntoView {
    let engine = move || {
        cx.live(|a| {
            let s = &a.sim;
            if !s.status().is_empty() {
                t("motor no disponible", "engine unavailable").to_string()
            } else if s.busy() || s.pending() > 0 {
                t("calculando…", "solving…").into()
            } else if s.res.is_some() {
                format!("ngspice {:.0} ms", s.ms)
            } else {
                t("sin resultado", "no result").into()
            }
        })
    };
    view! {
        <div class="pill status" class:lift=move || cx.see(|a| a.open.dock)>
            <span>{engine}</span>
            <Tool icon="minus" name=Signal::derive(move || cx.see(|a| a.tip(t("Alejar", "Zoom out"), "out"))) run=move |_| cx.act(|a| a.zoom(0.8)) />
            <Tool icon="plus" name=Signal::derive(move || cx.see(|a| a.tip(t("Acercar", "Zoom in"), "in"))) run=move |_| cx.act(|a| a.zoom(1.25)) />
            <Tool icon="fit" name=Signal::derive(move || cx.see(|a| a.tip(t("Ver todo", "Fit"), "fit"))) run=move |_| cx.act(|a| a.fit = true) />
        </div>
    }
}

/// On a phone: panels at the bottom, or what to do with the selection.
#[component]
fn PhoneBar(cx: Cx) -> impl IntoView {
    let picked = Memo::new(move |_| {
        cx.see(|a| {
            if a.armed.is_some() {
                return Some((t("Toca la hoja", "Tap the sheet").to_string(), true, false, false));
            }
            if a.sel.is_empty() && a.wsel.is_empty() {
                return None;
            }
            let chip = a.one().and_then(|p| parts::get(&p.ty)).map_or(false, |d| d.chip.is_some());
            let name = match a.one() {
                Some(p) => p.id.clone(),
                None if a.sel.is_empty() => t("Cable", "Cable").into(),
                None => a.sel.len().to_string(),
            };
            Some((name, false, !a.sel.is_empty(), chip))
        })
    });
    let panel = move |f: fn(&mut Open)| {
        cx.act(|a| {
            let was = a.open.clone();
            a.open = Open::default();
            a.code_for = None;
            let mut now = Open::default();
            f(&mut now);
            if now != was {
                a.open = now
            }
        })
    };
    view! {
        {move || picked.get().map(|(name, armed, part, chip)| view! {
            <div class="pill picked">
                <b>{name}</b>
                {(part || armed).then(|| view! { <Tool icon="rotate" name=t("Girar", "Rotate") run=move |_| cx.act(|a| a.turn(false)) /> })}
                {part.then(|| view! {
                    <Tool icon="flip" name=t("Voltear", "Flip") run=move |_| cx.act(|a| a.turn(true)) />
                    <Tool icon="copy" name=t("Duplicar", "Duplicate") run=move |_| cx.act(|a| a.duplicate()) />
                })}
                {chip.then(|| view! {
                    <Tool icon="code" name=t("Programa", "Program") run=move |_| cx.act(|a| a.code_for = a.one().map(|p| p.id.clone())) />
                })}
                {if armed {
                    view! { <Tool icon="close" name=t("Cancelar", "Cancel") run=move |_| cx.act(|a| a.armed = None) /> }.into_any()
                } else {
                    view! {
                        <Tool icon="settings" name=t("Datos y valores", "Readings and values") run=move |_| panel(|o| o.info = true) />
                        <Tool icon="trash" name=t("Borrar", "Delete") run=move |_| cx.act(|a| a.delete()) />
                    }.into_any()
                }}
            </div>
        })}
        <nav class="pill bar" aria-label=t("Paneles", "Panels")>
            <button class:on=move || cx.see(|a| a.open.parts.is_some()) on:click=move |_| panel(|o| o.parts = Some("sources".into()))>
                <Icon name="parts" />{t("Piezas", "Parts")}
            </button>
            <button class:on=move || cx.see(|a| a.tool == Hand::Wire) on:click=move |_| cx.act(|a| a.tool = if a.tool == Hand::Wire { Hand::Select } else { Hand::Wire })>
                <Icon name="wire" />{t("Cable", "Wire")}
            </button>
            <button class:on=move || cx.see(|a| a.tool == Hand::Box) on:click=move |_| cx.act(|a| a.tool = if a.tool == Hand::Box { Hand::Select } else { Hand::Box })>
                <Icon name="area" />{t("Área", "Area")}
            </button>
            <button class:on=move || cx.see(|a| a.open.dock) on:click=move |_| panel(|o| o.dock = true)>
                <Icon name="scope" />{t("Medir", "Measure")}
            </button>
            <button on:click=move |_| { cx.act(|a| a.clear_sel()); panel(|o| o.info = true) }>
                <Icon name="settings" />{t("Hoja", "Sheet")}
            </button>
        </nav>
        <div class="pill zoom">
            <Tool icon="plus" name=t("Acercar", "Zoom in") run=move |_| cx.act(|a| a.zoom(1.25)) />
            <Tool icon="minus" name=t("Alejar", "Zoom out") run=move |_| cx.act(|a| a.zoom(0.8)) />
            <Tool icon="fit" name=t("Ver todo", "Fit") run=move |_| cx.act(|a| a.fit = true) />
        </div>
    }
}

/// Why there is no simulation, or how to begin.
#[component]
fn Banner(cx: Cx) -> impl IntoView {
    let say = Memo::new(move |_| {
        cx.live(|a| {
            if let Engine::Failed(e) = a.host.engine() {
                let s = t(
                    "ngspice no pudo arrancar en este navegador. Puedes dibujar, pero no simular.",
                    "ngspice could not start in this browser. You can draw but not simulate.",
                );
                return Some((format!("{s} ({e})"), true));
            }
            if !a.sim.err.is_empty() {
                return Some((a.sim.err.clone(), true));
            }
            if a.doc.comps.is_empty() && a.armed.is_none() && a.guide.is_none() {
                let s = if a.narrow {
                    t(
                        "Abre Piezas, toca una y luego toca la hoja",
                        "Open Parts, tap one and then tap the sheet",
                    )
                } else {
                    t(
                        "Abre Componentes y arrastra uno a la hoja para empezar",
                        "Open Parts and drag one onto the sheet to begin",
                    )
                };
                return Some((s.to_string(), false));
            }
            if a.sim.res.is_none() && a.host.engine() == Engine::Loading {
                return Some((t("Arrancando ngspice…", "Starting ngspice…").into(), false));
            }
            None
        })
    });
    view! {
        <div class="banner-row" aria-live="polite">
            {move || say.get().map(|(s, bad)| view! { <p class="banner" class:bad=bad>{s}</p> })}
        </div>
    }
}

#[component]
pub fn Toast(cx: Cx) -> impl IntoView {
    let say = Memo::new(move |_| cx.see(|a| a.toast.as_ref().map(|x| x.0.clone())));
    view! {
        <div class="toast-row" aria-live="polite">
            {move || say.get().map(|s| view! { <p class="toast">{s}</p> })}
        </div>
    }
}
