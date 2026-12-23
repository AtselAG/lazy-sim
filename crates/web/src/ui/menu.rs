//! The central menu. To add a page: a variant in `Section` and a row in `SECTIONS` (cs-editor), an icon in
//! [`icon`] and an arm in [`page`].
use super::{
    context::copy_link,
    inspector::{issue, view_options},
    keys::Keys,
    learn::{pending, Learn},
    parts::{fold, groups, Browse, Grid, MicroTable},
    real::Real,
    Chip, Icon, Thumb, Tool,
};
use crate::{browser, cx::Cx, paint, symbol, theme};
use cs_core::{
    check::Level,
    doc::Doc,
    examples::{self, Example},
    export, parts,
    util::*,
};
use cs_editor::{
    file,
    instruments::{Kind, KINDS},
    learn::{LESSONS, TOPICS},
    state::{Screen, Section, SECTIONS},
    App,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

fn icon(s: Section) -> &'static str {
    match s {
        Section::Start => "home",
        Section::Learn => "book",
        Section::Projects => "folder",
        Section::Examples => "example",
        Section::Library => "parts",
        Section::Real => "real",
        Section::Micros => "chip",
        Section::Tools => "scope",
        Section::Review => "alert",
        Section::Assistant => "ask",
        Section::Export => "save",
        Section::Settings => "settings",
        Section::Keys => "keyboard",
        Section::Help => "help",
    }
}

fn page(cx: Cx, s: Section) -> AnyView {
    match s {
        Section::Start => view! { <Start cx /> }.into_any(),
        Section::Learn => view! { <Learn cx /> }.into_any(),
        Section::Projects => view! { <Projects cx /> }.into_any(),
        Section::Examples => view! { <Examples cx /> }.into_any(),
        Section::Library => {
            let tab = RwSignal::new("sources".to_string());
            view! { <div class="library"><Browse cx tab field="find-library" /></div> }.into_any()
        }
        Section::Real => view! { <Real cx /> }.into_any(),
        Section::Micros => view! {
            {groups("micros", vec![]).into_iter().map(|(_, ids)| view! { <Grid cx ids /> }).collect_view()}
            <MicroTable />
        }
        .into_any(),
        Section::Tools => view! { <Tools cx /> }.into_any(),
        Section::Review => view! { <Review cx /> }.into_any(),
        Section::Assistant => view! { <Assistant cx /> }.into_any(),
        Section::Export => view! { <Export cx /> }.into_any(),
        Section::Settings => view! { <Settings cx /> }.into_any(),
        Section::Keys => view! { <Keys cx /> }.into_any(),
        Section::Help => view! { <Help cx /> }.into_any(),
    }
}

fn blurb(s: Section) -> &'static str {
    match s {
        Section::Learn => t(
            "Lecciones cortas en la hoja, que revisan cada paso, y las ideas que hacen falta",
            "Short lessons on the sheet that check every step, and the ideas behind them",
        ),
        Section::Examples => t(
            "Corren al abrirlos, explican qué pasa y los puedes modificar",
            "They run as soon as they open, explain what happens, and you can change them",
        ),
        Section::Library => t("Haz clic en una pieza y luego en la hoja", "Click a part and then the sheet"),
        Section::Real => t(
            "Piezas con número de parte, modelo SPICE y límites",
            "Parts with a part number, a SPICE model and limits",
        ),
        Section::Micros => t(
            "El chip solo, sin placa: tú le pones alimentación, tierra y programa",
            "The bare chip, no board: you give it power, ground and a program",
        ),
        Section::Tools => t(
            "Miden la pieza seleccionada o las señales que marques",
            "They measure the selected part or the signals you tick",
        ),
        Section::Keys => t(
            "Haz clic en una tecla y presiona la nueva. Se guardan en este navegador",
            "Click a key and press the new one. They are kept in this browser",
        ),
        Section::Review => t(
            "Cableado, límites de cada pieza y errores del programa",
            "Wiring, the limits of each part and program errors",
        ),
        Section::Assistant => t(
            "Claude ve tu circuito, sus mediciones y su programa",
            "Claude sees your circuit, its readings and its program",
        ),
        _ => "",
    }
}

#[component]
pub fn Menu(cx: Cx) -> impl IntoView {
    let now = Memo::new(move |_| cx.see(|a| if let Screen::Menu(s) = a.screen { s } else { Section::Start }));
    // on a phone the list is the first page and each section opens on top of it
    let deep = RwSignal::new(cx.peek(|a| a.screen != Screen::Menu(Section::Start)));
    let back = move || {
        cx.act(|a| {
            a.real_for = None;
            a.screen = Screen::Edit
        })
    };
    super::focus_soon("menu-now");
    on_cleanup(|| super::focus_soon("open-menu"));
    let row = move |(s, n): (Section, parts::L2)| {
        let bad = move || {
            s == Section::Review
                && cx.see(|a| a.sim.issues.iter().any(|i| i.level == Level::Bad) || !a.sim.err.is_empty())
        };
        view! {
            <button class="row" id=move || (now.get() == s).then_some("menu-now") class:on=move || now.get() == s on:click=move |_| {
                deep.set(true);
                cx.act(|a| a.screen = Screen::Menu(s))
            }>
                <Icon name=icon(s) />
                {t(n.0, n.1)}
                {move || bad().then(|| view! { <span class="dot" title=t("Hay problemas", "There are problems")></span> })}
            </button>
        }
    };
    let title = move || SECTIONS.iter().find(|x| x.0 == now.get()).map_or("", |x| t(x.1 .0, x.1 .1));
    view! {
        <div class="veil" on:click=move |_| back()></div>
        <div class="menu" class:deep=move || deep.get() role="dialog" aria-modal="true" aria-label=t("Menú", "Menu")>
            <nav>
                <div class="brand">
                    <b>"Lazy Sim"</b>
                    <Tool icon="close" name=t("Ir a la hoja (Esc)", "Go to the sheet (Esc)") run=move |_| back() />
                </div>
                {SECTIONS.into_iter().map(row).collect_view()}
            </nav>
            <main>
                <header>
                    <span class="only-phone"><Tool icon="back" name=t("Atrás", "Back") run=move |_| deep.set(false) /></span>
                    <h2>{title}</h2>
                    <Tool icon="close" name=t("Ir a la hoja (Esc)", "Go to the sheet (Esc)") run=move |_| back() />
                </header>
                {move || Some(blurb(now.get())).filter(|b| !b.is_empty()).map(|b| view! { <p class="quiet">{b}</p> })}
                {move || page(cx, now.get())}
            </main>
        </div>
    }
}

fn card(cx: Cx, e: &Example, note: bool) -> impl IntoView {
    let id = e.id.clone();
    view! {
        <div class="card">
            <Thumb doc=e.doc.clone() name=e.name().to_string() run=move |_| cx.act(|a| a.open_example(&id)) />
            <b>{e.name().to_string()}</b>
            {note.then(|| view! { <p>{e.note().to_string()}</p> })}
        </div>
    }
}
fn cards(cx: Cx, ids: &[&str]) -> impl IntoView {
    let all = examples::all();
    let pick = ids.iter().filter_map(|id| all.iter().find(|e| e.id == *id));
    view! { <div class="cards">{pick.map(|e| card(cx, e, false)).collect_view()}</div> }
}

/// The circuit's name, for screens where the title bar doesn't show it.
#[component]
fn NameField(cx: Cx) -> impl IntoView {
    view! {
        <input
            class="title-field"
            aria-label=t("Nombre del circuito", "Circuit name")
            maxlength="48"
            prop:value=move || cx.see(|a| a.proj.name.clone())
            on:change=move |e| cx.act(|a| a.set_name(&event_target_value(&e)))
        />
    }
}

#[component]
fn Start(cx: Cx) -> impl IntoView {
    let (doc, name) = cx.peek(|a| (a.doc.clone(), a.proj.name.clone()));
    let go = move |_: ()| cx.act(|a| a.screen = Screen::Edit);
    let next = cx.peek(pending);
    view! {
        <div class="resume">
            <Thumb doc name=name.clone() run=go />
            <div>
                <NameField cx />
                <button class="btn main" on:click=move |_| go(())>{t("Seguir editando", "Continue editing")}</button>
                <button class="btn" on:click=move |_| cx.act(|a| a.new_doc())>{t("Circuito nuevo", "New circuit")}</button>
                <button class="btn" on:click=move |_| browser::open()>{t("Abrir un archivo", "Open a file")}</button>
            </div>
        </div>
        {next.map(|i| {
            let l = &LESSONS[i];
            view! {
                <div class="nudge">
                    <div>
                        <b>{if i == 0 { t("¿Primera vez aquí?", "First time here?") } else { t("Sigue aprendiendo", "Keep learning") }}</b>
                        <span>{format!("{}: {}", t(l.name.0, l.name.1), t(l.what.0, l.what.1).to_lowercase())}</span>
                    </div>
                    <button class="btn" on:click=move |_| cx.act(|a| a.screen = Screen::Menu(Section::Learn))>{t("Ver lecciones", "See lessons")}</button>
                    <button class="btn main" on:click=move |_| cx.act(|a| a.start_lesson(i))>{t("Empezar", "Start")}</button>
                </div>
            }
        })}
        <h3>{t("Empieza con uno de estos", "Start from one of these")}</h3>
        {cards(cx, &["555", "ceamp", "mosfet", "oled", "cpid", "alu", "startstop", "hbridge"])}
    }
}

fn use_tool(cx: Cx, k: Kind) {
    cx.act(|a| {
        a.inst.set(k);
        a.screen = Screen::Edit;
        if a.narrow {
            a.open = Default::default()
        }
        a.open.dock = true
    })
}

#[component]
fn Projects(cx: Cx) -> impl IntoView {
    let cloud = Memo::new(move |_| cx.live(|a| a.host.cloud().is_some()));
    let sure = RwSignal::new(None::<String>);
    let list = Memo::new(move |_| {
        cx.see(|a| a.list.iter().map(|p| (p.id.clone(), p.at as u64, p.name.clone())).collect::<Vec<_>>())
    });
    let one = move |(id, _, name): (String, u64, String)| {
        let doc = cx.peek(|a| a.list.iter().find(|p| p.id == id).map_or(Doc::default(), |p| p.doc.clone()));
        let n = doc.comps.len();
        let (i1, i2, i3) = (id.clone(), id.clone(), id);
        let open = move || {
            cx.act(|a| {
                if a.proj.id != i1 {
                    a.keep_edited()
                }
                if let Some(p) = a.list.iter().find(|p| p.id == i1).cloned() {
                    a.load(p.doc, &p.name, Some(p.id))
                }
            })
        };
        let asked = move || sure.with(|s| s.as_deref() == Some(i2.as_str()));
        let asked2 = asked.clone();
        let erase = move |_| {
            if asked2() {
                sure.set(None);
                cx.act(|a| a.remove_project(&i3))
            } else {
                sure.set(Some(i3.clone()))
            }
        };
        let open2 = open.clone();
        view! {
            <div class="card">
                <Thumb doc name=name.clone() run=move |_| open2() />
                <b>{name}</b>
                <p>{format!("{n} {}", if n == 1 { t("componente", "part") } else { t("componentes", "parts") })}</p>
                <div class="chips">
                    <button class="btn" on:click=move |_| open()>{t("Abrir", "Open")}</button>
                    <button class="btn danger" on:click=erase>
                        {move || if asked() { t("Sí, borrar", "Yes, delete") } else { t("Borrar", "Delete") }}
                    </button>
                </div>
            </div>
        }
    };
    view! {
        <p class="quiet">{move || if cloud.get() {
            t("Se guardan en tu cuenta y aparecen en tus otros dispositivos.", "Saved in your account, so they show up on your other devices.")
        } else {
            t("Aquí solo se guardan en este navegador. Descarga los importantes.", "Here they are saved in this browser only. Download the important ones.")
        }}</p>
        <div class="chips">
            <NameField cx />
            <button class="btn main" on:click=move |_| cx.act(|a| a.keep())>{t("Guardar este circuito", "Save this circuit")}</button>
            <button class="btn" on:click=move |_| download(cx)>{t("Descargar .csim", "Download .csim")}</button>
            <button class="btn" on:click=move |_| browser::open()>{t("Abrir un archivo", "Open a file")}</button>
            <button class="btn" on:click=move |_| cx.act(|a| a.new_doc())>{t("Circuito nuevo", "New circuit")}</button>
        </div>
        {move || {
            let l = list.get();
            if l.is_empty() {
                view! { <p class="quiet">{t("Todavía no guardas ninguno.", "Nothing saved yet.")}</p> }.into_any()
            } else {
                view! { <div class="cards">{l.into_iter().map(one).collect_view()}</div> }.into_any()
            }
        }}
    }
}

#[component]
fn Examples(cx: Cx) -> impl IntoView {
    let topic = RwSignal::new("");
    let find = RwSignal::new(String::new());
    let chip = move |g: &'static str, n: &'static str| {
        view! { <Chip name=n on=Signal::derive(move || topic.get() == g) run=move |_| topic.set(g) /> }
    };
    let list = move || {
        let (g, q) = (topic.get(), fold(&find.get()));
        let all = examples::all();
        let hit = |e: &&Example| {
            let s = fold(&format!("{} {}", e.name(), e.note()));
            q.split_whitespace().all(|w| s.contains(w))
        };
        let groups = TOPICS.iter().filter(|x| g.is_empty() || x.0 == g).filter_map(|(g, n)| {
            let mine: Vec<_> =
                all.iter().filter(|e| e.g == *g).filter(hit).map(|e| card(cx, e, true)).collect();
            (!mine.is_empty()).then(|| view! { <h3>{t(n.0, n.1)}</h3> <div class="cards">{mine}</div> })
        });
        let groups: Vec<_> = groups.collect();
        if groups.is_empty() {
            return view! { <p class="quiet after">{t("Ningún ejemplo con esas palabras en este tema.", "No example with those words in this topic.")}</p> }.into_any();
        }
        groups.into_any()
    };
    view! {
        <input class="find" type="search" placeholder=t("Buscar un ejemplo", "Find an example") aria-label=t("Buscar un ejemplo", "Find an example")
            on:input=move |e| find.set(event_target_value(&e)) />
        <div class="chips topics">
            {chip("", t("Todos", "All"))}
            {TOPICS.iter().map(|(g, n)| chip(g, t(n.0, n.1))).collect_view()}
        </div>
        {list}
    }
}

#[component]
fn Tools(cx: Cx) -> impl IntoView {
    let row = |x: &(Kind, parts::L2, parts::L2)| {
        let k = x.0;
        view! {
            <button class="line" on:click=move |_| use_tool(cx, k)>
                <b>{t(x.1 .0, x.1 .1)}</b>
                <span>{t(x.2 .0, x.2 .1)}</span>
            </button>
        }
    };
    KINDS.iter().map(row).collect_view()
}

#[component]
fn Review(cx: Cx) -> impl IntoView {
    move || {
        let (err, log, note, all) =
            cx.see(|a| (a.sim.err.clone(), a.sim.log.join("\n"), a.sim.note.clone(), a.sim.issues.clone()));
        let fine = err.is_empty() && all.is_empty();
        view! {
            {(!err.is_empty()).then(|| view! {
                <p class="issue bad">{err}</p>
                {(!log.is_empty()).then(|| view! { <details><summary>{t("Mensaje de ngspice", "ngspice message")}</summary><pre class="log">{log}</pre></details> })}
            })}
            {fine.then(|| view! { <p class="ok">{t("Todo en orden", "All good")}</p> })}
            {all.into_iter().map(|i| issue(cx, i, true)).collect_view()}
            {(!note.is_empty()).then(|| view! { <p class="quiet">{note}</p> })}
        }
    }
}

/// What the assistant gets: the netlist, the readings, the programs, the review and the question.
fn prompt(a: &App, ask: &str) -> String {
    let role = if is_es() {
        "Eres un profesor de electrónica paciente y directo. Responde en español, en texto simple sin markdown, breve y concreto, usando los nombres de los componentes. Basa todo en los datos de abajo; si algo no se puede saber con ellos, dilo."
    } else {
        "You are a patient, direct electronics tutor. Answer in English, in plain text without markdown, short and concrete, using the part names. Base everything on the data below; if something cannot be known from it, say so."
    };
    let net: String = export::netlist(&a.doc).chars().take(9000).collect();
    let mut s = format!("{role}\n\nNETLIST (ngspice):\n{net}\n\nREADINGS NOW:\n");
    for p in &a.doc.comps {
        if let Some(at) = a.part_at(p) {
            let r: Vec<String> = (at.d.info)(p, &at).iter().map(|x| format!("{}={}", x.0, x.1)).collect();
            s += &format!("{} ({}): {}\n", p.id, p.ty, r.join(", "))
        }
        if parts::get(&p.ty).map_or(false, |d| d.chip.is_some()) {
            s += &format!("PROGRAM OF {}:\n{}\n", p.id, p.s("code"))
        }
    }
    s += "\nREVIEW:\n";
    for i in &a.sim.issues {
        s += &format!("{} {}\n", i.id, i.text)
    }
    if !a.sim.err.is_empty() {
        s += &format!("ERROR: {}\n", a.sim.err)
    }
    s + "\nQUESTION: " + ask
}

#[component]
fn Assistant(cx: Cx) -> impl IntoView {
    if !browser::can_ask() {
        let s = t(
            "El asistente solo funciona cuando abres el simulador dentro de Claude con tu sesión iniciada.",
            "The assistant only works when you open the simulator inside Claude while signed in.",
        );
        return view! { <p>{s}</p> }.into_any();
    }
    let ask = RwSignal::new(String::new());
    let answer = RwSignal::new(browser::answer());
    let poll = set_interval_with_handle(
        move || answer.set(browser::answer()),
        std::time::Duration::from_millis(200),
    )
    .ok();
    on_cleanup(move || {
        if let Some(p) = poll {
            p.clear()
        }
    });
    let busy = Memo::new(move |_| answer.with(|a| a.as_ref().map_or(false, |a| !a.1)));
    let starts = [
        t("¿Por qué no funciona como espero?", "Why doesn't it work as I expect?"),
        t("Explícame este circuito paso a paso", "Explain this circuit step by step"),
        t("¿Qué le mejorarías?", "What would you improve?"),
    ];
    let send = move |_| {
        let q = ask.get_untracked();
        if !q.trim().is_empty() && !busy.get_untracked() {
            browser::ask(&cx.peek(|a| prompt(a, &q)))
        }
    };
    view! {
        <div class="chips">{starts.map(|s| view! { <button class="btn" on:click=move |_| ask.set(s.into())>{s}</button> }).collect_view()}</div>
        <textarea class="ask" rows="3" aria-label=t("Tu pregunta", "Your question") placeholder=t("Escribe tu pregunta", "Type your question")
            prop:value=move || ask.get() on:input=move |e| ask.set(event_target_value(&e))></textarea>
        <button class="btn main" on:click=send>{move || if busy.get() { t("Pensando…", "Thinking…") } else { t("Preguntar", "Ask") }}</button>
        <div class="answer" aria-live="polite">{move || answer.get().map(|a| a.0.replace("**", "").replace("##", ""))}</div>
    }
    .into_any()
}

fn download(cx: Cx) {
    let (n, s) = cx.peek(|a| (format!("{}.csim", a.file_name()), file::write(&a.proj.name, &a.doc)));
    browser::save(&n, s.as_bytes(), "application/json")
}

/// The circuit as a PNG with the colours of the present theme.
fn image(cx: Cx) -> Option<Vec<u8>> {
    let c: web_sys::HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
    let th = cx.theme.get_untracked();
    cx.peek(|a| {
        let b = export::bounds(&a.doc)?;
        // about 2400 pixels on the long side
        let (w, h) = (b[2] - b[0] + 5.0, b[3] - b[1] + 5.0);
        let z = (2400.0 / (w.max(h) * 20.0)).clamp(1.0, 4.0);
        let size = (w * 20.0 * z, h * 20.0 * z);
        c.set_width(size.0 as u32);
        c.set_height(size.1 as u32);
        let g: web_sys::CanvasRenderingContext2d = c.get_context("2d").ok()??.dyn_into().ok()?;
        let view = cs_editor::view::View { z, x: (2.5 - b[0]) * 20.0 * z, y: (2.5 - b[1]) * 20.0 * z };
        paint::sheet_at(&g, a, &th, view, size);
        let url = c.to_data_url_with_type("image/png").ok()?;
        let raw = window().atob(url.split_once(',')?.1).ok()?;
        Some(raw.chars().map(|c| c as u8).collect())
    })
}

#[component]
fn Export(cx: Cx) -> impl IntoView {
    let row = |n: &'static str, d: &'static str, run: Callback<()>| {
        view! { <button class="line" on:click=move |_| run.run(())><b>{n}</b><span>{d}</span></button> }
    };
    let text = move |ext: &'static str, mime: &'static str, f: fn(&App) -> String| {
        Callback::new(move |_| {
            let (n, s) = cx.peek(|a| (format!("{}.{ext}", a.file_name()), f(a)));
            browser::save(&n, s.as_bytes(), mime)
        })
    };
    let png = Callback::new(move |_| match image(cx) {
        Some(b) => browser::save(&format!("{}.png", cx.peek(|a| a.file_name())), &b, "image/png"),
        None => cx.act(|a| a.say(t("La hoja está vacía", "The sheet is empty"))),
    });
    let copy = Callback::new(move |_| {
        browser::copy(&cx.peek(|a| file::write(&a.proj.name, &a.doc)));
        cx.act(|a| a.say(t("Copiado", "Copied")))
    });
    let keep = Callback::new(move |_| cx.act(|a| a.keep()));
    let cloud = cx.peek(|a| a.host.cloud().is_some());
    let shown = RwSignal::new(false);
    let pick = |e: leptos::ev::FocusEvent| event_target::<web_sys::HtmlInputElement>(&e).select();
    view! {
        {row(t("Circuito (.csim)", "Circuit (.csim)"), t("Para abrirlo aquí otra vez, en cualquier dispositivo", "To open it here again, on any device"), Callback::new(move |_| download(cx)))}
        {row(t("Copiar un link", "Copy a link"), t("Quien lo abra ve tu circuito y lo puede editar por su cuenta", "Whoever opens it sees your circuit and can edit their own copy"), Callback::new(move |_| { cx.act(copy_link); shown.set(true) }))}
        {move || shown.get().then(|| {
            let l = cx.see(|a| file::link(&a.doc));
            let long = l.len() > 8000;
            view! {
                <input class="share" readonly aria-label=t("Link del circuito", "Link of the circuit") prop:value=l on:focus=pick />
                {long.then(|| view! { <p class="quiet">{t("Es largo: algunos chats lo cortan. Si pasa, manda el archivo .csim.", "It is long: some chats cut it. If that happens, send the .csim file.")}</p> })}
            }
        })}
        {row(t("Guardar en Proyectos", "Save in Projects"), if cloud { t("Queda en tu cuenta y en tus otros dispositivos", "It stays in your account and on your other devices") } else { t("Queda en este navegador", "It stays in this browser") }, keep)}
        {row(t("Imagen PNG", "PNG image"), t("Para un reporte o una presentación, con el tema actual", "For a report or a deck, in the present theme"), png)}
        {row(t("Dibujo SVG", "SVG drawing"), t("Fondo blanco y sin perder calidad al ampliar", "White background, sharp at any size"), text("svg", "image/svg+xml", |a| export::svg(&a.doc)))}
        {row(t("Netlist SPICE", "SPICE netlist"), t("Para LTspice, ngspice o KiCad", "For LTspice, ngspice or KiCad"), text("cir", "text/plain", |a| export::netlist(&a.doc)))}
        {row(t("Lista de materiales", "Bill of materials"), t("Tabla CSV con cantidades y valores", "CSV table with quantities and values"), text("csv", "text/csv", |a| export::bom(&a.doc)))}
        {row(t("Copiar como texto", "Copy as text"), t("El circuito completo en el portapapeles", "The whole circuit on the clipboard"), copy)}
    }
}

#[component]
fn Settings(cx: Cx) -> impl IntoView {
    let sample = examples::all()
        .into_iter()
        .find(|e| e.id == "led")
        .map(|e| symbol::circuit(&e.doc))
        .unwrap_or_default();
    let look = theme::all().into_iter().map(|th| {
        let id = th.id;
        let on = move || cx.theme.with(|t| t.id == id);
        view! {
            <button class="look" class:on=on aria-pressed=move || on().to_string() style=th.vars() on:click=move |_| cx.set_theme(id)>
                <span inner_html=sample.clone()></span>
                {th.title()}
            </button>
        }
    });
    let look = look.collect_view();
    let lang = move |es: bool, n: &'static str| {
        view! {
            <button class="chip" class:on=move || cx.es.get() == es on:click=move |_| cx.set_lang(es)>{n}</button>
        }
    };
    let speed = move |k: f64| {
        view! {
            <button class="chip" class:on=move || cx.see(|a| a.prefs.speed == k) on:click=move |_| cx.act(|a| {
                a.prefs.speed = k;
                a.sim.speed = k;
                a.save_prefs()
            })>{format!("{k}×")}</button>
        }
    };
    let pinch = move |on: bool, name: &'static str| {
        let now = Signal::derive(move || cx.see(|a| a.prefs.pinch_sheet == on));
        view! { <Chip name on=now run=move |_| cx.act(|a| { a.prefs.pinch_sheet = on; a.save_prefs() }) /> }
    };
    view! {
        <h3>{t("Tema", "Theme")}</h3>
        <div class="looks">{look}</div>
        <h3>{t("Idioma", "Language")}</h3>
        <div class="chips">{lang(true, "Español")}{lang(false, "English")}</div>
        <h3>{t("Velocidad de la animación", "Animation speed")}</h3>
        <div class="chips">{[0.1, 0.25, 0.5, 1.0, 2.0, 4.0].map(speed).collect_view()}</div>
        <h3>{t("Al pellizcar la pantalla", "When pinching the screen")}</h3>
        <div class="chips">
            {pinch(false, t("Acercar toda la página", "Zoom the whole page"))}
            {pinch(true, t("Acercar solo el circuito", "Zoom only the circuit"))}
        </div>
        <h3>{t("Qué se ve en la hoja", "What the sheet shows")}</h3>
        <div class="narrow">{view_options(cx)}</div>
    }
}

#[component]
fn Help(cx: Cx) -> impl IntoView {
    let es = is_es();
    let sheet = [
        ("Arrastrar desde Componentes", "coloca una pieza", "Drag from Parts", "places a part"),
        (
            "Arrastrar desde un punto",
            "traza un cable que rodea las piezas",
            "Drag from a node",
            "draws a cable that goes around parts",
        ),
        (
            "Clic en un cable",
            "lo selecciona completo; Supr lo borra",
            "Click a cable",
            "selects all of it; Delete removes it",
        ),
        (
            "Clic otra vez en un nodo",
            "pasa al siguiente cable que llega ahí",
            "Click a node again",
            "goes to the next cable that meets there",
        ),
        (
            "Arrastrar un tramo",
            "lo mueve y mantiene los ángulos rectos",
            "Drag a segment",
            "moves it and keeps right angles",
        ),
        (
            "Soltar una pieza sobre un cable",
            "la mete en serie",
            "Drop a part on a cable",
            "puts it in series",
        ),
        (
            "Arrastrar en vacío",
            "selecciona por área; hacia la izquierda toma lo que toque",
            "Drag on empty space",
            "selects an area; to the left it takes whatever it touches",
        ),
        ("Rueda", "acerca y aleja el circuito", "Wheel", "zooms the circuit"),
        ("Espacio y arrastrar", "mueve la hoja", "Space and drag", "moves the sheet"),
        ("Clic derecho", "abre el menú de lo que esté ahí", "Right click", "opens the menu of what is there"),
    ];
    let touch = [
        ("Tocar una pieza y luego la hoja", "la coloca", "Tap a part, then the sheet", "places it"),
        (
            "Dejar el dedo en una pieza y arrastrar",
            "la lleva a la hoja",
            "Hold a part and drag",
            "takes it to the sheet",
        ),
        ("Arrastrar desde un punto", "traza un cable", "Drag from a node", "draws a cable"),
        ("Un dedo en vacío", "mueve la hoja", "One finger on empty space", "moves the sheet"),
        (
            "Pellizcar",
            "acerca toda la página, o solo el circuito si lo eliges en Ajustes",
            "Pinch",
            "zooms the whole page, or only the circuit if you choose so in Settings",
        ),
        ("+ y −", "acercan y alejan el circuito", "+ and −", "zoom the circuit"),
        ("Tocar un interruptor", "lo cambia", "Tap a switch", "flips it"),
    ];
    let keys = [
        (
            "4.7k, 100n, 2.2M",
            "k mil, M millón, m mili, u micro, n nano, p pico",
            "k thousand, M million, m milli, u micro, n nano, p pico",
        ),
        (
            "↑ ↓",
            "en un valor: el siguiente valor comercial (E12)",
            "in a value: the next standard value (E12)",
        ),
    ];
    let limits = if es {
        "Los programas se interpretan; no se ejecuta el código máquina del chip. No se simulan WiFi, Bluetooth ni la red. Los integrados usan modelos de comportamiento con datos típicos. No hay diseño de PCB."
    } else {
        "Programs are interpreted; the chip's machine code is not run. WiFi, Bluetooth and networking are not simulated. ICs use behavioural models with typical data. There is no PCB design."
    };
    view! {
        <div class="chips">
            <button class="btn main" on:click=move |_| cx.act(|a| a.screen = Screen::Menu(Section::Learn))>{t("Ver las lecciones", "See the lessons")}</button>
            <button class="btn" on:click=move |_| cx.act(|a| { a.screen = Screen::Edit; a.tour = Some(0) })>{t("Ver el recorrido", "Take the tour")}</button>
        </div>
        <h3>{t("Hoja", "Sheet")}</h3>
        {super::inspector::table(sheet.iter().map(|r| if es { (r.0.into(), r.1.into()) } else { (r.2.into(), r.3.into()) }).collect())}
        <h3>{t("En el celular", "On a phone")}</h3>
        {super::inspector::table(touch.iter().map(|r| if es { (r.0.into(), r.1.into()) } else { (r.2.into(), r.3.into()) }).collect())}
        <h3>{t("Al escribir un valor", "When writing a value")}</h3>
        {super::inspector::table(keys.iter().map(|r| (r.0.into(), if es { r.1 } else { r.2 }.into())).collect())}
        <h3>{t("Hasta dónde llega", "Limits")}</h3>
        <p>{limits}</p>
        <h3>{t("Hecho con", "Made with")}</h3>
        <p>{t("Rust, Leptos y ngspice (EEcircuit). Letra JetBrains Mono. Licencia GPL-3.0.", "Rust, Leptos and ngspice (EEcircuit). JetBrains Mono typeface. GPL-3.0 licence.")}</p>
        <p>
            <a href="https://github.com/AtselAG/lazy-sim" target="_blank" rel="noopener">{t("Código fuente en GitHub", "Source code on GitHub")}</a>
            {t(" y ", " and ")}
            <a href="./licenses.txt" target="_blank" rel="noopener">{t("licencias", "licences")}</a>
        </p>
    }
}
