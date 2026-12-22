//! The instruments at the bottom. The editor decides what they show; here it is drawn.
use super::{Chip, Tool};
use crate::{browser, cx::Cx, plot, stage::ready};
use cs_core::{export, res::stats, theory::Arrow, util::*};
use cs_editor::{
    instruments::{Chart, Figure, Kind, Line, Table, Zoom, KINDS},
    study::{Karnaugh, TOPICS},
    App,
};
use leptos::{ev, html, prelude::*};

pub fn name_of(k: Kind) -> &'static str {
    KINDS.iter().find(|x| x.0 == k).map_or("", |x| t(x.1 .0, x.1 .1))
}

#[component]
pub fn Dock(cx: Cx) -> impl IntoView {
    let fig = RwSignal::new_local(Figure::Hint(String::new()));
    let kind = Memo::new(move |_| cx.see(|a| a.inst.kind));
    Effect::new(move |_| fig.set(cx.see(|a| a.figure())));
    // the table of the multimeter has a column that follows the playhead
    Effect::new(move |_| {
        cx.tick.track();
        if cx.peek(|a| a.inst.kind) == Kind::Meter {
            fig.set(cx.peek(|a| a.figure()))
        }
    });
    let grip = RwSignal::new(None::<(f32, f32)>);
    let pull = move |e: ev::PointerEvent| {
        if let Some((y, h)) = grip.get_untracked() {
            let top = cx.peek(|a| a.size.1) - 180.0;
            cx.act(|a| a.prefs.dock_h = (h + y - e.client_y() as f32).clamp(150.0, top.max(160.0)))
        }
    };
    let progress = Memo::new(move |_| {
        cx.live(|a| {
            let p = a.sim.pending();
            (p > 0).then(|| (100.0 * (1.0 - p as f64 / a.sim.total.max(p) as f64)) as u32)
        })
    });
    let err = Memo::new(move |_| cx.see(|a| a.inst.err.clone()));
    view! {
        <section
            class="panel dock"
            aria-label=t("Instrumentos", "Instruments")
            style:height=move || cx.see(|a| if a.narrow { String::new() } else { format!("{}px", a.prefs.dock_h) })
            class:aside=move || cx.see(|a| a.code_for.is_some() && a.prefs.code_win.docked())
        >
            <div class="grip" aria-hidden="true"
                on:pointerdown=move |e| {
                    let el = event_target::<web_sys::Element>(&e);
                    let _ = el.set_pointer_capture(e.pointer_id());
                    grip.set(Some((e.client_y() as f32, cx.peek(|a| a.prefs.dock_h))))
                }
                on:pointermove=pull
                on:pointerup=move |_| { grip.set(None); cx.act(|a| a.save_prefs()) }
                on:pointercancel=move |_| grip.set(None)
            ></div>
            <div class="head">
                <select aria-label=t("Instrumento", "Instrument")
                    prop:value=move || KINDS.iter().position(|k| k.0 == kind.get()).unwrap_or(0).to_string()
                    on:change=move |e| {
                        let i: usize = event_target_value(&e).parse().unwrap_or(0);
                        cx.act(|a| a.inst.set(KINDS[i].0))
                    }>
                    {KINDS.iter().enumerate().map(|(i, k)| view! { <option value=i.to_string()>{t(k.1.0, k.1.1)}</option> }).collect_view()}
                </select>
                <div class="controls">{move || controls(cx, kind.get())}</div>
                <Tool icon="close" name=t("Cerrar", "Close") run=move |_| cx.act(|a| a.open.dock = false) />
            </div>
            {move || progress.get().map(|p| view! { <div class="progress"><i style=format!("width:{p}%")></i></div> })}
            {move || Some(err.get()).filter(|e| !e.is_empty()).map(|e| view! { <p class="issue bad">{e}</p> })}
            <div class="figure">
                {move || match fig.get() {
                    Figure::Hint(s) => view! { <p class="hint">{s}</p> }.into_any(),
                    Figure::Table(x) => view! { <Sheet cx x /> }.into_any(),
                    Figure::Chart(_) => ().into_any(),
                }}
                <Plot cx fig />
            </div>
        </section>
    }
}

/// The chart. It stays on the page and only repaints, so zooming and dragging never flicker.
#[component]
fn Plot(cx: Cx, fig: RwSignal<Figure, LocalStorage>) -> impl IntoView {
    let canvas = NodeRef::<html::Canvas>::new();
    let pt = RwSignal::new(plot::Point::default());
    let scale = StoredValue::new(plot::Scale::default());
    let again = RwSignal::new(0u32);
    let on = move || fig.with(|f| matches!(f, Figure::Chart(_)));
    Effect::new(move |_| {
        cx.beat.track();
        cx.rev.track();
        again.track();
        let (Some(c), p, th) = (canvas.get(), pt.get(), cx.theme.get()) else { return };
        // the canvas was hidden until this very change: draw as soon as it has a size
        if on() && c.client_width() == 0 {
            request_animation_frame(move || again.update(|n| *n += 1));
            return;
        }
        fig.with(|f| {
            if let (Figure::Chart(ch), Some((g, size))) = (f, ready(&c)) {
                let s = cx.peek(|a| plot::draw(&g, &th, size, ch, &a.inst.zoom, Some(a.sim.now), p));
                scale.set_value(s)
            }
        })
    });
    let at = |e: &ev::PointerEvent| (e.offset_x() as f32, e.offset_y() as f32);
    let mark = move |x: f64| {
        cx.act(|a| {
            let z = &mut a.inst.zoom;
            if z.a.is_none() || z.b.is_some() {
                (z.a, z.b) = (Some(x), None)
            } else {
                z.b = Some(x)
            }
        })
    };
    let up = move |e: ev::PointerEvent| {
        let p = at(&e);
        let from = pt.get_untracked().from;
        pt.update(|q| q.from = None);
        let (Some(from), s) = (from, scale.get_value()) else { return };
        if (from - p.0).abs() > 8.0 {
            let (a0, b) = (s.value(from.min(p.0)), s.value(from.max(p.0)));
            cx.act(|a| a.inst.zoom.x = Some((a0, b)))
        } else if fig.with_untracked(|f| matches!(f, Figure::Chart(c) if c.live)) {
            cx.act(|a| {
                a.sim.now = s.value(p.0).clamp(0.0, a.sim.res.as_ref().map_or(0.0, |r| r.end));
                a.sim.playing = false
            })
        }
    };
    let notes = move || fig.with(|f| if let Figure::Chart(c) = f { c.notes.clone() } else { vec![] });
    let legend = move || {
        let now = cx.live(|a| a.sim.now);
        fig.with(|f| match f {
            Figure::Chart(c) => names(c, now),
            _ => vec![],
        })
    };
    view! {
        <div class="chart" class:shut=move || !on()>
            <canvas
                node_ref=canvas
                role="img"
                aria-label=t("Gráfica. Arrastra para acercar; clic derecho pone un cursor", "Chart. Drag to zoom; right click sets a cursor")
                on:pointerdown=move |e| {
                    if e.button() == 0 {
                        let _ = event_target::<web_sys::Element>(&e).set_pointer_capture(e.pointer_id());
                        pt.set(plot::Point { hover: Some(at(&e)), from: Some(e.offset_x() as f32) })
                    }
                }
                on:pointermove=move |e| pt.update(|q| q.hover = Some(at(&e)))
                on:pointerup=up
                on:pointerleave=move |_| pt.update(|q| if q.from.is_none() { q.hover = None })
                on:pointercancel=move |_| pt.set(Default::default())
                on:dblclick=move |_| cx.act(|a| a.inst.zoom = Zoom::default())
                on:contextmenu=move |e| {
                    e.prevent_default();
                    mark(scale.get_value().value(e.offset_x() as f32))
                }
            />
            <div class="legend">
                {move || legend().into_iter().map(|(c, s)| {
                    let col = crate::theme::css(cx.theme.get().trace[c % 8]);
                    view! { <span><i style=format!("background:{col}")></i>{s}</span> }
                }).collect_view()}
                {move || notes().into_iter().map(|n| view! { <span>{n}</span> }).collect_view()}
            </div>
        </div>
    }
}

/// Names for the legend, each once, with the value at the playhead when it follows the simulation.
fn names(c: &Chart, now: f64) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = vec![];
    for l in &c.lines {
        if out.len() > 11 || out.iter().any(|o| o.0 == l.tone && o.1.starts_with(&l.name)) {
            continue;
        }
        let v = if c.live {
            format!("{} {}", l.name, fmt(interp(&l.x, &l.y, now), &l.unit))
        } else {
            l.name.clone()
        };
        out.push((l.tone, v))
    }
    out
}

#[component]
fn Sheet(cx: Cx, x: Table) -> impl IntoView {
    let head = x.head.iter().map(|h| view! { <th>{h.clone()}</th> }).collect_view();
    let rows = x
        .rows
        .iter()
        .map(|r| view! { <tr>{r.iter().map(|c| view! { <td>{c.clone()}</td> }).collect_view()}</tr> });
    let rows = rows.collect_view();
    // the minimal forms matter more than the rows of a truth table
    let early = x.karnaugh.is_some();
    let notes = x.notes.clone();
    let arrows = (!x.arrows.is_empty()).then(|| view! { <Phasors cx arrows=x.arrows.clone() /> });
    view! {
        <div class="sheet-table">
            {x.karnaugh.map(karnaugh)}
            {arrows}
            <div>
                {early.then(|| notes.clone().into_iter().map(|n| view! { <p>{n}</p> }).collect_view())}
                <table><thead><tr>{head}</tr></thead><tbody>{rows}</tbody></table>
                {(!early).then(|| notes.into_iter().map(|n| view! { <p>{n}</p> }).collect_view())}
            </div>
        </div>
    }
}

fn karnaugh(k: Karnaugh) -> impl IntoView {
    let cols = k.map.cols.iter().map(|c| view! { <th>{c.clone()}</th> }).collect_view();
    let row = |(r, name): (usize, &String)| {
        let cell = |(c, m): (usize, &usize)| {
            let one = k.ones.contains(m);
            // a coloured bar for each group the cell belongs to
            let bars = k.groups.iter().enumerate().filter(|g| g.1.contains(&(r, c)));
            let bars = bars.map(|(i, _)| view! { <i class=format!("g{}", i % 6)></i> }).collect_view();
            view! { <td class:one=one>{if one { "1" } else { "0" }}<span>{bars}</span></td> }
        };
        view! { <tr><th>{name.clone()}</th>{k.map.cell[r].iter().enumerate().map(cell).collect_view()}</tr> }
    };
    view! {
        <table class="kmap">
            <caption>{t("Mapa de Karnaugh", "Karnaugh map")}</caption>
            <thead><tr><th>{format!("{} \\ {}", k.rows, k.cols)}</th>{cols}</tr></thead>
            <tbody>{k.map.rows.iter().enumerate().map(row).collect_view()}</tbody>
        </table>
    }
}

#[component]
fn Phasors(cx: Cx, arrows: Vec<Arrow>) -> impl IntoView {
    let canvas = NodeRef::<html::Canvas>::new();
    let arrows = StoredValue::new_local(arrows);
    Effect::new(move |_| {
        let Some(c) = canvas.get() else { return };
        let th = cx.theme.get();
        // wait until the table has a size
        request_animation_frame(move || {
            if let Some((g, size)) = ready(&c) {
                arrows.with_value(|a| plot::phasors(&g, &th, size, a))
            }
        })
    });
    view! { <canvas class="phasors" node_ref=canvas role="img" aria-label=t("Diagrama fasorial", "Phasor diagram") /> }
}

/// A labelled text box in the instrument bar.
fn limit(
    cx: Cx,
    name: &'static str,
    get: impl Fn(&App) -> String + Copy + Send + Sync + 'static,
    set: impl Fn(&mut App, String) + Copy + 'static,
) -> impl IntoView {
    view! {
        <label class="mini">
            {name}
            <input autocomplete="off" prop:value=move || cx.see(get) on:change=move |e| {
                let v = event_target_value(&e);
                cx.act(|a| set(a, v))
            } />
        </label>
    }
}
/// A list to choose from in the instrument bar.
fn choose(
    cx: Cx,
    name: &'static str,
    all: impl Fn(&App) -> Vec<(String, String)> + Copy + Send + Sync + 'static,
    get: impl Fn(&App) -> String + Copy + Send + Sync + 'static,
    set: impl Fn(&mut App, &str) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let list = Memo::new(move |_| cx.see(all));
    view! {
        <label class="mini">
            {name}
            {move || view! {
                <select on:change=move |e| { let v = event_target_value(&e); cx.act(|a| set(a, &v)) }>
                    {list.get().into_iter().map(|(k, n)| {
                        let key = k.clone();
                        view! { <option value=k selected=move || cx.see(get) == key>{n}</option> }
                    }).collect_view()}
                </select>
            }}
        </label>
    }
}
fn same(v: Vec<String>) -> Vec<(String, String)> {
    v.into_iter().map(|x| (x.clone(), x)).collect()
}

fn controls(cx: Cx, k: Kind) -> AnyView {
    let measure = view! { <button class="btn main" on:click=move |_| cx.act(|a| a.measure())>{t("Medir", "Measure")}</button> };
    let source = move || {
        choose(
            cx,
            t("Entrada", "Input"),
            |a| same(a.sources()),
            |a| a.inst.src.clone(),
            |a, v| a.inst.src = v.into(),
        )
    };
    let from = move || limit(cx, t("de", "from"), |a| a.inst.from.clone(), |a, v| a.inst.from = v);
    let to = move || limit(cx, t("a", "to"), |a| a.inst.to.clone(), |a, v| a.inst.to = v);
    match k {
        Kind::Scope | Kind::Logic | Kind::Meter | Kind::Spectrum | Kind::Step => view! {
            <Signals cx k />
        }.into_any(),
        Kind::Bode => view! {
            {source()}
            {limit(cx, t("de", "from"), |a| a.inst.f0.clone(), |a, v| a.inst.f0 = v)}
            {limit(cx, t("a", "to"), |a| a.inst.f1.clone(), |a, v| a.inst.f1 = v)}
            <span class="quiet">"Hz"</span>
            {measure}
        }.into_any(),
        Kind::Xy => view! {
            {choose(cx, t("Eje X", "X axis"),
                |a| a.channels().iter().enumerate().map(|(i, c)| (i.to_string(), c.name.clone())).collect(),
                |a| a.inst.x.to_string(), |a, v| a.inst.x = v.parse().unwrap_or(0))}
        }.into_any(),
        Kind::Param => view! {
            {choose(cx, t("Valor", "Value"), |a| a.sweepable(), |a| a.inst.param.clone(), |a, v| a.sweep_of(v))}
            {from()} {to()}
            {limit(cx, t("pasos", "steps"), |a| a.inst.steps.to_string(), |a, v| a.inst.steps = v.parse().unwrap_or(5).clamp(2, 12))}
            {measure}
        }.into_any(),
        Kind::Monte => view! {
            {limit(cx, t("corridas", "runs"), |a| a.inst.runs.to_string(), |a, v| a.inst.runs = v.parse().unwrap_or(25).clamp(5, 100))}
            {measure}
        }.into_any(),
        Kind::Dc => view! { {source()} {from()} {to()} {measure} }.into_any(),
        Kind::Truth => view! { <Logic cx /> {measure} }.into_any(),
        Kind::Theory => view! { <Theory cx /> {measure} }.into_any(),
    }
}

#[component]
fn Signals(cx: Cx, k: Kind) -> impl IntoView {
    let ticked = Memo::new(move |_| cx.see(|a| !a.doc.scope.is_empty()));
    let zoomed = Memo::new(move |_| cx.see(|a| a.inst.zoom != Zoom::default()));
    let sound = RwSignal::new(false);
    on_cleanup(browser::hush);
    let listen = move |_| {
        if sound.get_untracked() {
            browser::hush();
            sound.set(false);
            return;
        }
        let first = cx.peek(|a| a.time_lines().into_iter().next());
        match first.map(|l| samples(&l)) {
            Some(Some(s)) => sound.set(browser::play(&s)),
            Some(None) => cx.act(|a| {
                a.say(t(
                    "Dura muy poco para oírse: usa una ventana de al menos 100 ms",
                    "Too short to hear: use a window of at least 100 ms",
                ))
            }),
            None => {}
        }
    };
    let csv = move |_| {
        let file = cx.peek(|a| {
            let r = a.sim.res.as_ref()?;
            let cols: Vec<_> =
                a.time_lines().iter().map(|l| (format!("{} [{}]", l.name, l.unit), l.y.clone())).collect();
            Some((format!("{}.csv", a.file_name()), export::csv(r, &cols)))
        });
        if let Some((n, s)) = file {
            browser::save(&n, s.as_bytes(), "text/csv")
        }
    };
    view! {
        <Show when=move || ticked.get()>
            <button class="btn" on:click=move |_| cx.act(|a| { a.doc.scope.clear(); a.save_now() })>{t("Quitar señales", "Clear signals")}</button>
        </Show>
        <Show when=move || zoomed.get()>
            <button class="btn" on:click=move |_| cx.act(|a| a.inst.zoom = Zoom::default())>{t("Ver todo", "Show all")}</button>
        </Show>
        {(k == Kind::Scope).then(|| view! {
            <Tool icon="sound" name=t("Oír la primera señal", "Hear the first signal") on=sound run=listen />
        })}
        <Tool icon="save" name=t("Guardar los datos (CSV)", "Save the data (CSV)") run=csv />
    }
}

/// A signal as sound: its whole window at normal speed, repeated.
fn samples(l: &Line) -> Option<Vec<f32>> {
    let (a, b) = (*l.x.first()?, *l.x.last()?);
    if b - a < 0.02 {
        return None;
    }
    let n = (((b - a) * 44100.0) as usize).min(44100 * 20);
    let s = stats(&l.x, &l.y);
    let mid = (s.max + s.min) / 2.0;
    let k = 0.5 / ((s.max - s.min) / 2.0).max(1e-12);
    Some((0..n).map(|i| ((interp(&l.x, &l.y, a + i as f64 / 44100.0) - mid) * k) as f32).collect())
}

#[component]
fn Logic(cx: Cx) -> impl IntoView {
    let outs = Memo::new(move |_| cx.see(|a| a.truth_outs()));
    let build = move || cx.act(|a| a.build_expr());
    view! {
        <label class="mini wide">
            {t("Expresión", "Expression")}
            <input placeholder="A·B + C'" autocomplete="off" spellcheck="false"
                prop:value=move || cx.see(|a| a.study.expr.clone())
                on:input=move |e| { let v = event_target_value(&e); cx.quiet(|a| a.study.expr = v) }
                on:keydown=move |e| if e.key() == "Enter" { build() } />
        </label>
        <button class="btn" on:click=move |_| build()>{t("Dibujar", "Draw")}</button>
        {move || {
            let l = outs.get();
            (l.len() > 1).then(|| l.into_iter().enumerate().map(|(i, n)| view! {
                <Chip name=n on=Signal::derive(move || cx.see(|a| a.inst.x == i)) run=move |_| cx.act(|a| a.inst.x = i) />
            }).collect_view())
        }}
    }
}

#[component]
fn Theory(cx: Cx) -> impl IntoView {
    use cs_editor::study::Topic;
    let topic = Memo::new(move |_| cx.see(|a| a.study.topic as usize));
    view! {
        {TOPICS.iter().map(|(k, n)| {
            let k = *k;
            view! { <Chip name=t(n.0, n.1) on=Signal::derive(move || topic.get() == k as usize) run=move |_| cx.act(|a| a.set_topic(k)) /> }
        }).collect_view()}
        {move || match topic.get() {
            x if x == Topic::Thevenin as usize || x == Topic::Superposition as usize => choose(cx, t("Pieza", "Part"),
                |a| same(a.theory_parts()), |a| a.one().map_or(a.study.part.clone(), |p| p.id.clone()),
                |a, v| { a.study.part = v.into(); a.clear_sel() }).into_any(),
            x if x == Topic::Phasors as usize => choose(cx, t("Frecuencia", "Frequency"),
                |a| a.theory_freqs().iter().map(|f| (f.to_string(), fmt(*f, "Hz"))).collect(),
                |a| a.study.freq.clone(), |a, v| a.study.freq = v.into()).into_any(),
            _ => ().into_any(),
        }}
    }
}
