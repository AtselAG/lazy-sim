//! What is selected: its readings, its values and what the review says about it.
use super::{Grip, Icon, Tool};
use crate::{
    cx::Cx,
    stage::key_name,
    theme::{css, CABLES},
};
use cs_core::{
    check::{Issue, Level},
    parts::{self, Param, Rows, PK},
    real,
    util::*,
    wires,
};
use cs_editor::{
    learn,
    state::{App, Screen, Section},
};
use leptos::{ev, prelude::*};
use std::sync::Arc;

#[derive(Clone, PartialEq)]
enum What {
    Part(String, String),
    Cable,
    Group(usize),
    Sheet,
}

#[component]
pub fn Inspector(cx: Cx) -> impl IntoView {
    let what = Memo::new(move |_| {
        cx.see(|a| match a.one() {
            Some(p) => What::Part(p.id.clone(), p.ty.clone()),
            None if !a.sel.is_empty() => What::Group(a.sel.len()),
            None if !a.wsel.is_empty() => What::Cable,
            None => What::Sheet,
        })
    });
    view! {
        <aside class="panel side" aria-label=t("Detalles", "Details")>
            <Grip cx left=true size=|p| &mut p.side_w min=250.0 normal=302.0 />
            {move || match what.get() {
                What::Part(id, _) => view! { <PartPanel cx id /> }.into_any(),
                What::Cable => view! { <CablePanel cx /> }.into_any(),
                What::Group(n) => view! { <GroupPanel cx n /> }.into_any(),
                What::Sheet => view! { <SheetPanel cx /> }.into_any(),
            }}
        </aside>
    }
}

fn close(cx: Cx) -> impl IntoView {
    view! {
        <Tool icon="close" name=t("Cerrar", "Close") run=move |_| cx.act(|a| {
            a.clear_sel();
            a.open.sheet = false;
            a.open.info = false
        }) />
    }
}

/// Name and value in two columns.
pub fn table(rows: Rows) -> impl IntoView {
    view! { <dl>{rows.into_iter().map(|(k, v)| view! { <dt>{k}</dt> <dd>{v}</dd> }).collect_view()}</dl> }
}

pub fn issue(cx: Cx, i: Issue, link: bool) -> impl IntoView {
    let class = match i.level {
        Level::Bad => "issue bad",
        Level::Warn => "issue warn",
        Level::Tip => "issue",
    };
    let id = i.id.clone();
    let go = move |_| {
        cx.act(|a| {
            a.clear_sel();
            a.sel.insert(id.clone());
            a.screen = Screen::Edit
        })
    };
    view! {
        <p class=class>
            {(link && !i.id.is_empty()).then(|| view! { <button class="link" on:click=go>{i.id.clone()}</button> })}
            {i.text.clone()}
        </p>
    }
}

fn readings(a: &App, id: &str) -> Option<Rows> {
    let p = a.part(id)?;
    let d = parts::get(&p.ty)?;
    let at = a.part_at(p)?;
    let mut rows = (d.info)(p, &at);
    if let (Some(ch), Some(o)) = (&d.chip, a.sim.chips.get(id)) {
        let state = if o.error.is_some() {
            t("detenido por un error", "stopped by an error")
        } else if !o.power.is_empty() {
            t("apagado", "off")
        } else {
            t("corriendo", "running")
        };
        rows.push((t("Estado", "State").into(), state.into()));
        rows.push((t("Alimentación", "Supply").into(), fmt(at.v(ch.vcc[0]) - at.v(ch.gnd[0]), "V")));
        rows.push((t("Consumo", "Supply current").into(), fmt(ch.vcc.iter().map(|k| at.i(*k)).sum(), "A")))
    }
    Some(rows)
}

#[component]
fn PartPanel(cx: Cx, id: String) -> impl IntoView {
    let Some(p) = cx.peek(|a| a.part(&id).cloned()) else { return ().into_any() };
    let Some(d) = parts::get(&p.ty) else {
        return view! { <p>{t("Este componente ya no existe", "This part no longer exists")}</p> }.into_any();
    };
    let key: Arc<str> = id.as_str().into();
    let (k1, k2, k3) = (key.clone(), key.clone(), key.clone());
    let issues = Memo::new(move |_| {
        cx.see(|a| a.sim.issues.iter().filter(|i| *i.id == *k1).cloned().map(Same).collect::<Vec<_>>())
    });
    let live = move || cx.live(|a| readings(a, &k2));
    let rename = move |e: ev::Event| {
        let to = event_target_value(&e);
        // what the part ended up being called, whatever was typed
        event_target::<web_sys::HtmlInputElement>(&e).set_value(&k3);
        cx.act(|a| {
            if let Err(m) = a.rename(&k3, &to) {
                a.say(m)
            }
        })
    };
    // live controls first: they can be moved while the circuit runs
    let is_live = |q: &Param| d.live.contains(&q.k) && !d.momentary && !matches!(q.kind, PK::Key);
    let (now, rest): (Vec<Param>, Vec<Param>) = d.params.iter().cloned().partition(is_live);
    let hidden =
        |q: &Param| q.k == "code" || (q.k == "closed" && d.momentary) || matches!(q.kind, PK::Text(0));
    let rest: Vec<Param> = rest.into_iter().filter(|q| !hidden(q)).collect();
    let field = |q: Param| view! { <Field cx id=key.clone() q /> };
    let signals = (d.scope)(&p);
    let sig = |(k, x): (usize, &(String, &'static str, parts::Sig))| {
        let (a1, a2) = (key.clone(), key.clone());
        let on = move || cx.see(|a| a.doc.scope.iter().any(|q| *q.id == *a1 && q.k == k));
        let run = move |_| cx.act(|a| a.watch(&a2, k));
        view! { <button class="chip" class:on=on.clone() aria-pressed=move || on().to_string() on:click=run>{x.0.clone()}</button> }
    };
    let chip = d.chip.is_some().then(|| {
        let id = id.clone();
        let run = move |_| cx.act(|a| {
            a.open.info = false;
            a.code_for = Some(id.clone())
        });
        view! { <button class="btn main wide" on:click=run>{t("Abrir el programa", "Open the program")}</button> }
    });
    let ty = p.ty.clone();
    let phone = cx.peek(|a| a.narrow);
    let about = move || {
        learn::about(&ty).map(|s| {
            let open = Memo::new(move |_| cx.see(|a| a.prefs.about));
            view! {
                <div class="about" class:on=open>
                    <button class="fold" aria-expanded=move || open.get().to_string() on:click=move |_| cx.act(|a| { a.prefs.about = !a.prefs.about; a.save_prefs() })>
                        {t("Qué hace", "What it does")}<Icon name="down" />
                    </button>
                    <Show when=move || open.get()><p>{s}</p></Show>
                </div>
            }
        })
    };
    view! {
        <div class="head">
            <input class="ref" aria-label=t("Referencia", "Reference") maxlength="8" value=id.clone() on:change=rename />
            <b>{d.title().to_string()}</b>
            {close(cx)}
        </div>
        <div class="body">
            {move || issues.get().into_iter().map(|i| issue(cx, i.0, false)).collect_view()}
            {chip}
            {(!phone).then(&about)}
            {(!now.is_empty()).then(|| view! {
                <h4>{t("Muévelo mientras corre", "Move it while it runs")}</h4>
                {now.into_iter().map(field).collect_view()}
            })}
            {move || match live() {
                Some(r) if !r.is_empty() => view! {
                    <h4>{t("En este instante", "Right now")}</h4>
                    {table(r)}
                }.into_any(),
                _ => ().into_any(),
            }}
            {(!signals.is_empty()).then(|| view! {
                <h4>{t("Ver en los instrumentos", "Show on the instruments")}</h4>
                <div class="chips">{signals.iter().enumerate().map(sig).collect_view()}</div>
            })}
            {(!rest.is_empty()).then(|| view! {
                <h4>{t("Valores", "Values")}</h4>
                {rest.into_iter().map(field).collect_view()}
            })}
            {phone.then(&about)}
        </div>
        <Edit cx />
    }
    .into_any()
}

/// `Issue` compared by content, so the panel only changes when the review does.
#[derive(Clone, PartialEq)]
struct Same(Issue);

#[component]
fn Edit(cx: Cx) -> impl IntoView {
    view! {
        <div class="foot">
            <Tool icon="rotate" name=Signal::derive(move || cx.see(|a| a.tip(t("Girar", "Rotate"), "rotate"))) run=move |_| cx.act(|a| a.turn(false)) />
            <Tool icon="flip" name=Signal::derive(move || cx.see(|a| a.tip(t("Voltear", "Flip"), "flip"))) run=move |_| cx.act(|a| a.turn(true)) />
            <Tool icon="copy" name=Signal::derive(move || cx.see(|a| a.tip(t("Duplicar", "Duplicate"), "duplicate"))) run=move |_| cx.act(|a| a.duplicate()) />
            <Tool icon="trash" name=Signal::derive(move || cx.see(|a| a.tip(t("Borrar", "Delete"), "delete"))) run=move |_| cx.act(|a| a.delete()) />
        </div>
    }
}

fn text_of(cx: Cx, id: &str, k: &str) -> String {
    cx.see(|a| a.part(id).map_or(String::new(), |p| p.s(k)))
}

/// One parameter of a part, with the control its kind needs.
#[component]
fn Field(cx: Cx, id: Arc<str>, q: Param) -> impl IntoView {
    let k = q.k;
    let name = t(q.name.0, q.name.1);
    let set = {
        let id = id.clone();
        move |v: serde_json::Value, done: bool| cx.act(|a| a.set_param(&id, k, v, done))
    };
    let get = {
        let id = id.clone();
        move || text_of(cx, &id, k)
    };
    match q.kind {
        PK::Num | PK::Text(_) => {
            let free = matches!(q.kind, PK::Text(_));
            let max = if let PK::Text(n) = q.kind { n as i32 } else { 24 };
            let wrong = RwSignal::new(false);
            // the browser doesn't report values set with the arrows, so they are saved on leaving the field
            let stepped = StoredValue::new(false);
            let (s1, s2, s3, s4, g2, g3) =
                (set.clone(), set.clone(), set.clone(), set, get.clone(), get.clone());
            let leave = move |_| {
                if stepped.try_get_value().unwrap_or(false) {
                    stepped.set_value(false);
                    s4(g3().into(), true)
                }
            };
            let typed = move |e: ev::Event| {
                let v = event_target_value(&e);
                let ok = free || parse_si(&v).is_some();
                wrong.set(!ok);
                if ok {
                    s1(v.into(), false)
                }
            };
            let done = move |e: ev::Event| {
                let v = event_target_value(&e);
                wrong.set(false);
                stepped.set_value(false);
                if free || parse_si(&v).is_some() {
                    s2(v.into(), true)
                } else {
                    let how =
                        t("escribe un número como 4.7k, 100n o 12", "type a number like 4.7k, 100n or 12");
                    cx.act(|a| {
                        a.say(format!("{name}: {how}"));
                        a.commit()
                    })
                }
            };
            let arrows = move |e: ev::KeyboardEvent| {
                let d = match e.key().as_str() {
                    "ArrowUp" => 1,
                    "ArrowDown" => -1,
                    _ => return,
                };
                if let (false, Some(v)) = (free, parse_si(&g2())) {
                    e.prevent_default();
                    stepped.set_value(true);
                    s3(e12(v, d).into(), false)
                }
            };
            view! {
                <label class="field">
                    <span>{name}</span>
                    <span class="unit" class:bad=wrong>
                        <input maxlength=max inputmode=if free { "text" } else { "decimal" } autocomplete="off" spellcheck="false"
                            prop:value=get on:input=typed on:change=done on:keydown=arrows on:blur=leave />
                        <i>{q.unit}</i>
                    </span>
                </label>
            }
            .into_any()
        }
        PK::Range(lo, hi) => {
            let step = if hi - lo > 20.0 { 1.0 } else { (hi - lo) / 100.0 };
            let num = {
                let id = id.clone();
                move || cx.see(|a| a.part(&id).map_or(lo, |p| p.n(k)))
            };
            let (n1, n2, s1, s2) = (num.clone(), num.clone(), set.clone(), set);
            let val =
                |e: &ev::Event| (event_target_value(e).parse::<f64>().unwrap_or(0.0) * 100.0).round() / 100.0;
            view! {
                <label class="field slide">
                    <span>{name}</span>
                    <b>{move || { let v = n1(); if v.abs() >= 100.0 || v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.2}") } }}</b>
                    <input type="range" min=lo max=hi step=step
                        style=move || format!("--at:{:.1}%", (n2() - lo) / (hi - lo) * 100.0)
                        prop:value=move || num().to_string()
                        on:input=move |e| s1(val(&e).into(), false)
                        on:change=move |e| s2(val(&e).into(), true) />
                </label>
            }
            .into_any()
        }
        PK::Toggle(on, off) => {
            let is = {
                let id = id.clone();
                move || cx.see(|a| a.part(&id).map_or(false, |p| p.b(k)))
            };
            let (i1, i2) = (is.clone(), is.clone());
            view! {
                <label class="field">
                    <span>{name}</span>
                    <button class="switch" role="switch" aria-checked=move || i1().to_string() on:click=move |_| set((!is()).into(), true)>
                        <i></i>
                        {move || if i2() { t(on.0, on.1) } else { t(off.0, off.1) }}
                    </button>
                </label>
            }
            .into_any()
        }
        PK::Select(all) => {
            let show = |s: &str| {
                let (a, b) = s.split_once(" / ").unwrap_or((s, s));
                t(a, b).to_string()
            };
            let opts =
                all.iter().map(|x| view! { <option value=x.0.clone()>{show(&x.1)}</option> }).collect_view();
            let pick = move |e: ev::Event| {
                let v = event_target_value(&e);
                set(v.clone().into(), true);
                // give the keyboard back to the sheet
                let _ = event_target::<web_sys::HtmlElement>(&e).blur();
                // choosing a battery fills in its voltage, resistance and charge
                if k == "cell" {
                    if let Some(c) = real::CELLS.iter().find(|c| c.0 == v) {
                        cx.act(|a| {
                            for (p, v) in [("v", c.1), ("rs", c.2), ("mah", c.3)] {
                                a.set_param(&id, p, v.to_string().into(), true)
                            }
                        })
                    }
                }
            };
            view! {
                <label class="field">
                    <span>{name}</span>
                    <select prop:value=get on:change=pick>{opts}</select>
                </label>
            }
            .into_any()
        }
        PK::Real(kinds) => {
            let (g1, g2, g3) = (get.clone(), get.clone(), get);
            let choose = move |_| {
                cx.act(|a| {
                    a.real_for = Some((id.to_string(), kinds.to_vec()));
                    a.screen = Screen::Menu(Section::Real)
                })
            };
            let about = move || {
                let n = g2();
                if n.is_empty() {
                    return None;
                }
                Some(match real::find(&n) {
                    Some(i) => {
                        let db = real::db();
                        (format!("{}  {}", db.list[i].mfr, db.list[i].ratings()), false)
                    }
                    None => (
                        t(
                            "Ese número de parte no está en la base",
                            "That part number is not in the database",
                        )
                        .into(),
                        true,
                    ),
                })
            };
            let set = StoredValue::new_local(set);
            view! {
                <div class="field">
                    <span>{name}</span>
                    <span class="pair">
                        <button class="btn" on:click=choose>
                            {move || { let n = g1(); if n.is_empty() { t("Ideal. Elegir…", "Ideal. Choose…").into() } else { n } }}
                        </button>
                        {move || (!g3().is_empty()).then(|| view! {
                            <Tool icon="close" name=t("Volver al modelo ideal", "Back to the ideal model")
                                run=move |_| set.with_value(|s| s("".into(), true)) />
                        })}
                    </span>
                </div>
                {move || about().map(|(s, bad)| view! { <p class="quiet" class:bad=bad>{s}</p> })}
            }
            .into_any()
        }
        PK::Key => {
            let wait = RwSignal::new(false);
            let press = move |e: ev::KeyboardEvent| {
                if !wait.get_untracked()
                    || matches!(e.key().as_str(), "Tab" | "Shift" | "Control" | "Alt" | "Meta")
                {
                    return;
                }
                e.prevent_default();
                e.stop_propagation();
                wait.set(false);
                let n = if e.key() == "Escape" { String::new() } else { key_name(&e.key()) };
                set(n.into(), true)
            };
            view! {
                <div class="field">
                    <span>{name}</span>
                    <button class="btn" on:click=move |_| wait.set(true) on:blur=move |_| wait.set(false) on:keydown=press>
                        {move || {
                            let n = get();
                            if wait.get() { t("Presiona una tecla…", "Press a key…").into() }
                            else if n.is_empty() { t("Ninguna", "None").into() } else { n }
                        }}
                    </button>
                </div>
            }
            .into_any()
        }
        PK::Code => ().into_any(),
    }
}

/// Next standard value up or down (E12 series).
fn e12(v: f64, d: i32) -> String {
    const E: [f64; 12] = [1.0, 1.2, 1.5, 1.8, 2.2, 2.7, 3.3, 3.9, 4.7, 5.6, 6.8, 8.2];
    if v <= 0.0 {
        return (v + d as f64).to_string();
    }
    let p = (v.log10() + 1e-9).floor();
    let m = v / 10f64.powf(p);
    let i = E.iter().rposition(|e| *e <= m * 1.001).unwrap_or(0);
    let exact = (E[i] - m).abs() < 0.01 * m;
    let j = p as i32 * 12
        + i as i32
        + if d > 0 {
            1
        } else if exact {
            -1
        } else {
            0
        };
    let r = E[j.rem_euclid(12) as usize] * 10f64.powi(j.div_euclid(12));
    fmt(r, "").replace('µ', "u").replace(' ', "")
}

#[component]
fn CablePanel(cx: Cx) -> impl IntoView {
    let rows = move || {
        cx.live(|a| {
            let first = *a.wsel.iter().min()?;
            let r = a.sim.res.as_ref()?;
            let i = a.wsel.iter().map(|w| r.wire_i(*w, a.sim.now).abs()).fold(0.0, f64::max);
            let mut rows: Rows = vec![
                (t("Voltaje a tierra", "Voltage to ground").into(), fmt(r.wire_v(first, a.sim.now), "V")),
                (t("Corriente", "Current").into(), fmt(i, "A")),
            ];
            if let Some(n) = r.wire_net.get(&first) {
                let mut on: Vec<String> =
                    r.pin_net.iter().filter(|x| x.1 == n).map(|x| x.0 .0.clone()).collect();
                on.sort();
                on.dedup();
                rows.push((t("Nodo", "Node").into(), n.clone()));
                rows.push((t("Une a", "Joins").into(), on.join(", ")))
            }
            Some(rows)
        })
    };
    let swatch = |i: usize| {
        let on = move || {
            cx.see(|a| {
                a.wsel
                    .iter()
                    .min()
                    .map_or(false, |f| a.doc.wires.iter().any(|w| w.id == *f && w.c as usize == i))
            })
        };
        let paint = if i == 0 { "var(--wire)".into() } else { css(CABLES[i]) };
        let name = if i == 0 {
            t("Según su voltaje", "By voltage").into()
        } else {
            format!("{} {i}", t("Color", "Colour"))
        };
        view! {
            <button class="swatch" class:on=on class:auto=i == 0 title=name.clone() aria-label=name style=format!("--c:{paint}")
                on:click=move |_| cx.act(|a| a.colour_cables(i as u8))></button>
        }
    };
    view! {
        <div class="head"><b>{t("Cable", "Cable")}</b>{close(cx)}</div>
        <div class="body">
            {move || rows().map(table)}
            <h4>{t("Color", "Colour")}</h4>
            <div class="chips">{(0..CABLES.len()).map(swatch).collect_view()}</div>
            <h4>{t("Acomodar", "Arrange")}</h4>
            <button class="btn wide" on:click=move |_| cx.act(|a| a.tidy(true))>{t("Trazar de nuevo", "Route again")}</button>
            <button class="btn wide" on:click=move |_| cx.act(|a| {
                let all: Vec<u32> = a.wsel.iter().copied().collect();
                for w in all { let n = wires::net(&a.doc, w); a.wsel.extend(n) }
            })>{t("Seleccionar todo el nodo", "Select the whole node")}</button>
            <p class="quiet">{t("Arrastra un tramo para moverlo. Doble clic toma todo el nodo.", "Drag a segment to move it. Double click takes the whole node.")}</p>
        </div>
        <div class="foot">
            <Tool icon="trash" name=Signal::derive(move || cx.see(|a| a.tip(t("Borrar", "Delete"), "delete"))) run=move |_| cx.act(|a| a.delete()) />
        </div>
    }
}

#[component]
fn GroupPanel(cx: Cx, n: usize) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let make = move |_| {
        cx.act(|a| {
            if let Err(e) = a.make_block(&name.get_untracked()) {
                a.say(e)
            }
        })
    };
    view! {
        <div class="head"><b>{format!("{n} {}", t("componentes", "parts"))}</b>{close(cx)}</div>
        <div class="body">
            <h4>{t("Convertir en un bloque", "Turn into a block")}</h4>
            <p class="quiet">{t(
                "Las etiquetas de nodo de la selección serán sus pines. El bloque queda en la pestaña Míos.",
                "The net labels in the selection become its pins. The block goes to the Mine tab.",
            )}</p>
            <label class="field">
                <span>{t("Nombre", "Name")}</span>
                <input maxlength="14" on:input=move |e| name.set(event_target_value(&e)) />
            </label>
            <button class="btn wide" on:click=make>{t("Crear bloque", "Create block")}</button>
        </div>
        <Edit cx />
    }
}

/// A setting that is on or off.
pub fn check(
    cx: Cx,
    name: &'static str,
    get: impl Fn(&App) -> bool + Copy + Send + Sync + 'static,
    set: impl Fn(&mut App) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <label class="field">
            <span>{name}</span>
            <button class="switch" role="switch" aria-checked=move || cx.see(get).to_string() on:click=move |_| cx.act(set)><i></i></button>
        </label>
    }
}

/// What the sheet shows. Used here and in the settings page.
pub fn view_options(cx: Cx) -> impl IntoView {
    view! {
        {check(cx, t("Flujo de corriente", "Current flow"), |a| a.prefs.flow, |a| { a.prefs.flow = !a.prefs.flow; a.save_prefs() })}
        {check(cx, t("Color según voltaje", "Colour by voltage"), |a| a.prefs.volts, |a| { a.prefs.volts = !a.prefs.volts; a.save_prefs() })}
        {check(cx, t("Voltaje y corriente en cada pieza", "Voltage and current on every part"), |a| a.prefs.values, |a| { a.prefs.values = !a.prefs.values; a.save_prefs() })}
        {check(cx, t("Solo nombres, sin valores", "Names only, no values"), |a| a.prefs.names, |a| { a.prefs.names = !a.prefs.names; a.save_prefs() })}
    }
}

#[component]
fn SheetPanel(cx: Cx) -> impl IntoView {
    let window = move |e: ev::Event| {
        let s = event_target_value(&e).trim().to_string();
        cx.act(|a| {
            if s.is_empty() || parse_si(&s).map_or(false, |v| v > 0.0) {
                a.doc.opts.win = s;
                a.sim.now = 0.0;
                a.commit()
            } else {
                a.say(t("Escribe un tiempo como 20m o 1.5", "Type a time like 20m or 1.5"))
            }
        })
    };
    let issues =
        Memo::new(move |_| cx.see(|a| a.sim.issues.iter().take(6).cloned().map(Same).collect::<Vec<_>>()));
    view! {
        <div class="head"><b>{t("Hoja", "Sheet")}</b>{close(cx)}</div>
        <div class="body">
            <h4>{t("Simulación", "Simulation")}</h4>
            <label class="field">
                <span>{t("Tiempo simulado", "Simulated time")}</span>
                <span class="unit">
                    <input placeholder=move || cx.see(|a| fmt(a.sim.base, "s"))
                        prop:value=move || cx.see(|a| a.doc.opts.win.clone()) on:change=window />
                    <i>{move || cx.see(|a| if a.doc.opts.win.is_empty() { "" } else { "s" })}</i>
                </span>
            </label>
            {check(cx, t("Arrancar ya estabilizado", "Start already settled"), |a| a.doc.opts.start == "steady", |a| {
                a.doc.opts.start = if a.doc.opts.start == "steady" { "rest" } else { "steady" }.into();
                a.commit()
            })}
            <h4>{t("Qué se ve", "What to show")}</h4>
            {view_options(cx)}
            <h4>{t("Cables", "Cables")}</h4>
            <button class="btn wide" on:click=move |_| cx.act(|a| a.tidy(false))>{t("Ordenar todos los cables", "Tidy every cable")}</button>
            <h4>{t("Revisión", "Review")}</h4>
            {move || {
                let l = issues.get();
                if l.is_empty() {
                    view! { <p class="ok">{t("Sin problemas en este circuito", "No problems in this circuit")}</p> }.into_any()
                } else {
                    l.into_iter().map(|i| issue(cx, i.0, true)).collect_view().into_any()
                }
            }}
        </div>
    }
}
