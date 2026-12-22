//! Program editor (colours, completion, the line with the error), serial monitor and pins of a chip.
use super::{
    inspector::table,
    steps::Steps,
    window::{change, frame, pop_out, Bar, Edges, Split},
    Chip, Grip, Tool,
};
use crate::cx::Cx;
use cs_core::{
    parts::{self, Drive, Rows},
    util::*,
};
use cs_editor::{
    code::{complete, find, indent, replace_all, tint, word_start, Tint},
    state::Under,
    App,
};
use leptos::{ev, html, prelude::*};
use std::{sync::Arc, time::Duration};
use web_sys::HtmlTextAreaElement;

/// Height of a line and width of a letter, for letters of this size. The style sheet gets the same numbers.
fn metrics(px: f32) -> (f64, f64) {
    ((px as f64 * 20.0 / 13.0).round(), px as f64 * 0.6)
}
/// Space above the first line.
const TOP: f64 = 12.0;

#[component]
pub fn Code(cx: Cx, id: String) -> impl IntoView {
    let Some((title, sketches)) = cx.peek(|a| {
        let d = parts::get(&a.part(&id)?.ty)?;
        Some((d.title().to_string(), (d.chip.as_ref()?.sketches)()))
    }) else {
        return ().into_any();
    };
    let tab = RwSignal::new(0usize);
    let id: Arc<str> = id.into();
    let (i1, i2) = (id.clone(), id.clone());
    let trouble = Memo::new(move |_| {
        cx.see(|a| {
            let o = a.sim.chips.get(&*i1)?;
            match &o.error {
                Some((m, l)) if *l > 0 => Some((format!("{} {l}: {m}", t("Línea", "Line")), true, *l)),
                Some((m, _)) => Some((m.clone(), true, 0)),
                None if !o.power.is_empty() => Some((format!("{i1} {}", o.power), false, 0)),
                None => None,
            }
        })
    });
    // half a line is always wrong: what is new waits until the writing stops, what got fixed goes at once
    let writing = RwSignal::new(false);
    let shown = RwSignal::new(None::<(String, bool, u32)>);
    Effect::new(move |_| {
        let now = trouble.get();
        if (now.is_none() || !writing.get()) && shown.with_untracked(|s| *s != now) {
            shown.set(now)
        }
    });
    let bad = Memo::new(move |_| shown.with(|s| s.as_ref().map_or(0, |x| x.2)));
    let jump = RwSignal::new(0u32);
    let win = Memo::new(move |_| cx.see(|a| (a.prefs.code_win.float, a.prefs.code_win.full)));
    let names: Vec<String> = sketches.iter().map(|s| s.0.clone()).collect();
    let pick = move |e: ev::Event| {
        let i = event_target_value(&e).parse::<usize>();
        if let Some(s) = i.ok().and_then(|i| sketches.get(i)) {
            cx.act(|a| a.set_param(&i2, "code", s.1.clone().into(), true))
        }
        event_target::<web_sys::HtmlSelectElement>(&e).set_selected_index(0)
    };
    let head = format!("{id}  {title}");
    let tabs = [t("Programa", "Program"), t("Pines", "Pins")];
    let under = Memo::new(move |_| cx.see(|a| a.prefs.under));
    let toggle = {
        let id = id.clone();
        move |u: Under| {
            tab.set(0);
            cx.act(|a| {
                a.prefs.under = if a.prefs.under == u { Under::Nothing } else { u };
                a.save_prefs();
                let walking = a.debug.as_ref().map_or(false, |d| *d.chip == *id);
                if (a.prefs.under == Under::Steps) != walking && (walking || a.sim.asks.contains_key(&*id)) {
                    a.debug(&id)
                }
            })
        }
    };
    let (g1, g2) = (toggle.clone(), toggle);
    let zoom = move |d: f32| {
        cx.act(|a| {
            a.prefs.code_px = if d == 0.0 { 13.0 } else { (a.prefs.code_px + d).clamp(9.0, 28.0) };
            a.save_prefs()
        })
    };
    let search = RwSignal::new(false);
    view! {
        <aside class="panel code" class:loose=move || win.get() == (true, false) class:full=move || win.get().1
            style=move || frame(cx) aria-label=t("Programa", "Program")>
            <Show when=move || win.get() == (false, false)>
                <Grip cx left=true size=|p| &mut p.code_w min=360.0 normal=536.0 />
            </Show>
            <Show when=move || win.get() == (true, false)><Edges cx /></Show>
            <Bar cx>
                <b>{head}</b>
                <span class="only-wide">
                    <Tool
                        icon=Signal::derive(move || if win.get().0 { "snap" } else { "pop" })
                        name=Signal::derive(move || if win.get().0 {
                            t("Pegar a la derecha", "Dock to the right")
                        } else {
                            t("Soltar la ventana", "Float the window")
                        }.to_string())
                        run=move |_| if win.get_untracked().0 {
                            change(cx, |w| (w.float, w.full) = (false, false))
                        } else {
                            pop_out(cx)
                        }
                    />
                    <Tool
                        icon=Signal::derive(move || if win.get().1 { "shrink" } else { "grow" })
                        name=Signal::derive(move || if win.get().1 {
                            t("Tamaño normal", "Normal size")
                        } else {
                            t("Agrandar", "Enlarge")
                        }.to_string())
                        run=move |_| change(cx, |w| w.full = !w.full)
                    />
                </span>
                <Tool icon="close" name=t("Cerrar", "Close") run=move |_| cx.act(|a| a.code_for = None) />
            </Bar>
            <div class="chips">
                {tabs.into_iter().enumerate().map(|(i, n)| view! {
                    <Chip name=n on=Signal::derive(move || tab.get() == i) run=move |_| tab.set(i) />
                }).collect_view()}
                <Chip name=t("Consola", "Console") on=Signal::derive(move || tab.get() == 0 && under.get() == Under::Serial) run=move |_| g1(Under::Serial) />
                <Chip name=t("Paso a paso", "Step by step") on=Signal::derive(move || tab.get() == 0 && under.get() == Under::Steps) run=move |_| g2(Under::Steps) />
                <select aria-label=t("Programas de ejemplo", "Starter programs") on:change=pick>
                    <option value="">{t("Ejemplos", "Examples")}</option>
                    {names.into_iter().enumerate().map(|(i, n)| view! { <option value=i.to_string()>{n}</option> }).collect_view()}
                </select>
            </div>
            {
                let id = id.clone();
                move || match tab.get() {
                    0 => view! { <Editor cx id=id.clone() bad writing jump search zoom=Callback::new(zoom) /> }.into_any(),
                    _ => view! { <Pins cx id=id.clone() /> }.into_any(),
                }
            }
            // below the program, so a message never moves the line being written
            <div class="verdict" aria-live="polite">
                {move || match shown.get() {
                    Some((s, bad, line)) if line > 0 => view! {
                        <button class:bad=bad title=t("Ir a la línea", "Go to the line") on:click=move |_| { tab.set(0); jump.set(line) }>{s}</button>
                    }.into_any(),
                    Some((s, bad, _)) => view! { <span class=if bad { "bad" } else { "warn" }>{s}</span> }.into_any(),
                    None => view! { <span>{t("Sin errores", "No errors")}</span> }.into_any(),
                }}
                <div>
                    <Tool icon="search" name=t("Buscar y reemplazar (Ctrl F)", "Find and replace (Ctrl F)") on=search run=move |_| { tab.set(0); search.update(|s| *s = !*s) } />
                    <Tool icon="minus" name=t("Letra más chica (Ctrl −)", "Smaller letters (Ctrl −)") run=move |_| zoom(-1.0) />
                    <Tool icon="plus" name=t("Letra más grande (Ctrl +)", "Larger letters (Ctrl +)") run=move |_| zoom(1.0) />
                </div>
            </div>
            {move || (tab.get() == 0 && under.get() != Under::Nothing).then(|| {
                let id = id.clone();
                view! {
                    <div class="under" style:height=move || cx.see(|a| format!("{}px", a.prefs.under_h))>
                        <Split cx />
                        {match under.get() {
                            Under::Serial => view! { <Serial cx id /> }.into_any(),
                            _ => view! { <Steps cx id /> }.into_any(),
                        }}
                    </div>
                }
            })}
        </aside>
    }
    .into_any()
}

/// Position in characters, as the text box counts them (UTF-16), to a byte index and back.
fn byte_at(s: &str, units: usize) -> usize {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        if n >= units {
            return i;
        }
        n += c.len_utf16()
    }
    s.len()
}
fn units_at(s: &str, byte: usize) -> u32 {
    s[..byte].encode_utf16().count() as u32
}

#[derive(Clone, PartialEq, Default)]
struct Popup {
    words: Vec<String>,
    at: usize,
    left: f64,
    top: f64,
}

#[component]
fn Editor(
    cx: Cx,
    id: Arc<str>,
    /// Line with the error, 0 for none.
    bad: Memo<u32>,
    /// True until a moment after the last key.
    writing: RwSignal<bool>,
    /// Line to go to; back to 0 once there.
    jump: RwSignal<u32>,
    /// The search bar is open.
    search: RwSignal<bool>,
    /// Make the letters bigger or smaller; 0 for the normal size.
    zoom: Callback<f32>,
) -> impl IntoView {
    let (i1, i3, i4, i5, i6) = (id.clone(), id.clone(), id.clone(), id.clone(), id);
    let px = Memo::new(move |_| cx.see(|a| a.prefs.code_px));
    let size = move || metrics(px.get_untracked());
    let text = Memo::new(move |_| cx.see(|a| a.part(&i1).map_or(String::new(), |p| p.s("code"))));
    let area = NodeRef::<html::Textarea>::new();
    let pop = RwSignal::new(Popup::default());
    let pause = StoredValue::new(None::<TimeoutHandle>);
    let write = StoredValue::new_local(move |s: String, done: bool| {
        writing.set(true);
        if let Some(h) = pause.get_value() {
            h.clear()
        }
        pause.set_value(set_timeout_with_handle(move || writing.set(false), Duration::from_millis(900)).ok());
        cx.act(|a| a.set_param(&i3, "code", s.into(), done))
    });
    on_cleanup(move || {
        if let Some(h) = pause.try_get_value().flatten() {
            h.clear()
        }
        writing.set(false)
    });
    let dirty = StoredValue::new(false);
    let caret = move |el: &HtmlTextAreaElement| {
        let s = el.value();
        let at = byte_at(&s, el.selection_start().ok().flatten().unwrap_or(0) as usize);
        (s, at)
    };
    // replace `from..to` and leave the caret after the new text
    let replace = move |el: &HtmlTextAreaElement, from: usize, to: usize, new: &str| {
        let mut s = el.value();
        s.replace_range(from..to, new);
        el.set_value(&s);
        let at = units_at(&s, from + new.len());
        let _ = el.set_selection_range(at, at);
        write.with_value(|w| w(s, false));
        dirty.set_value(true)
    };
    Effect::new(move |_| {
        let (l, Some(el)) = (jump.get(), area.get()) else { return };
        if l == 0 {
            return;
        }
        jump.set(0);
        let s = el.value();
        let from: usize = s.split_inclusive('\n').take(l as usize - 1).map(str::len).sum();
        let to = from + s[from..].find('\n').unwrap_or(s.len() - from);
        let _ = el.focus();
        let at = units_at(&s, to);
        let _ = el.set_selection_range(at, at);
        if let Ok(Some(view)) = el.closest(".editor") {
            view.set_scroll_top(
                ((l as f64 - 1.0) * size().0 - view.client_height() as f64 / 2.0).max(0.0) as i32
            )
        }
    });
    let suggest = move |el: &HtmlTextAreaElement| {
        let (s, at) = caret(el);
        let words = complete(&s, at);
        if words.is_empty() {
            return pop.set(Popup::default());
        }
        let start = word_start(&s, at);
        let line = s[..at].matches('\n').count() as f64;
        let col = s[..start].rsplit('\n').next().unwrap_or("").chars().count() as f64;
        let (tall, wide) = size();
        let mut top = TOP + (line + 1.0) * tall;
        // near the bottom edge the list opens upwards
        let high = words.len() as f64 * if cx.peek(|a| a.touch) { 38.0 } else { 24.0 } + 12.0;
        if let Ok(Some(view)) = el.closest(".editor") {
            let end = (view.scroll_top() + view.client_height()) as f64;
            let above = top - tall - high;
            if top + high > end && above > view.scroll_top() as f64 {
                top = above
            }
        }
        pop.set(Popup { words, at: 0, left: 52.0 + col * wide, top })
    };
    let accept = move |el: &HtmlTextAreaElement, w: &str| {
        let (s, at) = caret(el);
        replace(el, word_start(&s, at), at, w);
        pop.set(Popup::default())
    };
    // ---- find and replace ----
    let what = RwSignal::new(String::new());
    let new = RwSignal::new(String::new());
    let exact = RwSignal::new(false);
    let pick = RwSignal::new(0usize);
    let hits = Memo::new(move |_| {
        if !search.get() {
            return vec![];
        }
        text.with(|s| what.with(|w| find(s, w, exact.get())))
    });
    // line and column of a position, to draw over the text
    let place = move |i: usize| {
        text.with(|s| {
            let head = &s[..i.min(s.len())];
            (head.matches('\n').count(), head.rsplit('\n').next().unwrap_or("").chars().count())
        })
    };
    let show_hit = move |k: usize| {
        pick.set(k);
        let at = hits.with_untracked(|h| h.get(k).copied());
        if let (Some(i), Some(el)) = (at, area.get_untracked()) {
            let l = untrack(|| place(i)).0 as f64;
            if let Ok(Some(view)) = el.closest(".editor") {
                view.set_scroll_top((l * size().0 - view.client_height() as f64 / 2.0).max(0.0) as i32)
            }
        }
    };
    Effect::new(move |old: Option<(String, bool)>| {
        let now = (what.get(), exact.get());
        if old.as_ref() != Some(&now) && !now.0.is_empty() {
            show_hit(0)
        }
        now
    });
    let turn = move |d: i32| {
        let n = hits.with_untracked(|h| h.len()) as i32;
        if n > 0 {
            show_hit((pick.get_untracked() as i32 + d).rem_euclid(n) as usize)
        }
    };
    let one = move |_| {
        let at = hits.with_untracked(|h| h.get(pick.get_untracked()).copied());
        if let (Some(i), Some(el)) = (at, area.get_untracked()) {
            let n = what.with_untracked(|w| w.len());
            let s = new.get_untracked();
            replace(&el, i, i + n, &s);
            cx.act(|a| a.commit());
            // the one replaced is gone, so the same number is now the next one
            let left = hits.with_untracked(|h| h.len());
            show_hit(if left == 0 { 0 } else { pick.get_untracked().min(left - 1) })
        }
    };
    let every = move |_| {
        let (s, n) = text.with_untracked(|s| {
            replace_all(s, &what.get_untracked(), &new.get_untracked(), exact.get_untracked())
        });
        if n > 0 {
            write.with_value(|w| w(s, true))
        }
        cx.act(|a| a.say(format!("{n} {}", t("cambios", "changes"))))
    };
    let shut = move || {
        search.set(false);
        if let Some(el) = area.get_untracked() {
            let _ = el.focus();
        }
    };
    let bar_key = move |e: ev::KeyboardEvent| {
        match e.key().as_str() {
            "Escape" => shut(),
            "Enter" => turn(if e.shift_key() { -1 } else { 1 }),
            _ => return,
        }
        e.prevent_default();
        e.stop_propagation()
    };
    // ---- step by step ----
    let here = Memo::new(move |_| {
        cx.live(|a| {
            let d = a.debug.as_ref().filter(|d| *d.chip == *i4)?;
            Some(d.tr.steps[a.step_at()?].line)
        })
    });
    Effect::new(move |_| {
        let (Some(l), Some(el)) = (here.get(), area.get()) else { return };
        if let Ok(Some(view)) = el.closest(".editor") {
            // only when it would be out of sight
            let (y, tall) = (TOP + (l as f64 - 1.0) * size().0, size().0);
            let (top, high) = (view.scroll_top() as f64, view.client_height() as f64);
            if y < top || y + 2.0 * tall > top + high {
                view.set_scroll_top((y - high / 2.0).max(0.0) as i32)
            }
        }
    });
    let marks = Memo::new(move |_| cx.see(|a| a.breaks.get(&*i5).cloned().unwrap_or_default()));
    let mark = StoredValue::new_local(move |l: u32| cx.act(|a| a.mark(&i6, l)));
    let key = move |e: ev::KeyboardEvent| {
        let Some(el) = area.get_untracked() else { return };
        let p = pop.get_untracked();
        let n = p.words.len();
        if (e.ctrl_key() || e.meta_key()) && !e.alt_key() {
            match e.key().to_lowercase().as_str() {
                "f" | "h" => {
                    // what is selected is what will be looked for
                    let (s, from) = caret(&el);
                    let to = byte_at(&s, el.selection_end().ok().flatten().unwrap_or(0) as usize);
                    if to > from && !s[from..to].contains('\n') {
                        what.set(s[from..to].into())
                    }
                    search.set(true);
                    super::focus_soon("find-text")
                }
                "+" | "=" => zoom.run(1.0),
                "-" => zoom.run(-1.0),
                "0" => zoom.run(0.0),
                _ => return,
            }
            e.prevent_default();
            e.stop_propagation();
            return;
        }
        match e.key().as_str() {
            "ArrowDown" if n > 0 => pop.update(|p| p.at = (p.at + 1) % n),
            "ArrowUp" if n > 0 => pop.update(|p| p.at = (p.at + n - 1) % n),
            "Escape" if n > 0 => pop.set(Popup::default()),
            "Tab" | "Enter" if n > 0 && !e.shift_key() => accept(&el, &p.words[p.at]),
            "Tab" if !e.shift_key() => {
                let (_, at) = caret(&el);
                replace(&el, at, at, "  ")
            }
            "Enter" => {
                let (s, at) = caret(&el);
                let to = byte_at(&s, el.selection_end().ok().flatten().unwrap_or(0) as usize);
                replace(&el, at, to, &format!("\n{}", indent(&s, at)))
            }
            _ => return,
        }
        e.prevent_default()
    };
    let paint = move || {
        text.with(|s| {
            let one = |(k, x): (Tint, &str)| {
                let c = match k {
                    Tint::Plain => return x.to_string().into_any(),
                    Tint::Type => "c-type",
                    Tint::Flow => "c-flow",
                    Tint::Text => "c-text",
                    Tint::Number => "c-num",
                    Tint::Note => "c-note",
                    Tint::Call => "c-call",
                };
                view! { <span class=c>{x.to_string()}</span> }.into_any()
            };
            tint(s).into_iter().map(one).collect_view()
        })
    };
    let lines = Memo::new(move |_| text.with(|s| s.matches('\n').count() + 1));
    let numbers = move || {
        (1..=lines.get())
            .map(|i| {
                let l = i as u32;
                view! {
                    <i class:bad=move || bad.get() == l class:mark=move || marks.with(|m| m.contains(&l))
                        on:click=move |_| mark.with_value(|m| m(l))>{i}</i>
                }
            })
            .collect_view()
    };
    let leave = move |_| {
        // a moment later, so a click on a suggestion still counts
        set_timeout(move || pop.set(Popup::default()), Duration::from_millis(150));
        if dirty.try_get_value().unwrap_or(false) {
            dirty.set_value(false);
            cx.act(|a| a.commit())
        }
    };
    view! {
        <Show when=move || search.get()>
            <div class="find-bar" on:keydown=bar_key>
                <input id="find-text" placeholder=t("Buscar", "Find") aria-label=t("Buscar", "Find") prop:value=move || what.get() on:input=move |e| what.set(event_target_value(&e)) />
                <span>{move || { let n = hits.with(|h| h.len()); if n == 0 { "0".into() } else { format!("{}/{n}", pick.get().min(n - 1) + 1) } }}</span>
                <button class="chip" class:on=exact title=t("Distinguir mayúsculas", "Match case") aria-pressed=move || exact.get().to_string() on:click=move |_| exact.update(|x| *x = !*x)>"Aa"</button>
                <Tool icon="up" name=t("Anterior (Shift Enter)", "Previous (Shift Enter)") run=move |_| turn(-1) />
                <Tool icon="down" name=t("Siguiente (Enter)", "Next (Enter)") run=move |_| turn(1) />
                <Tool icon="close" name=t("Cerrar", "Close") run=move |_| shut() />
                <input placeholder=t("Reemplazar con", "Replace with") aria-label=t("Reemplazar con", "Replace with") prop:value=move || new.get() on:input=move |e| new.set(event_target_value(&e)) />
                <button class="btn" on:click=one>{t("Cambiar", "Replace")}</button>
                <button class="btn" on:click=every>{t("Todos", "All")}</button>
            </div>
        </Show>
        <div class="editor" style=move || { let p = px.get(); format!("--px:{p}px;--line:{}px", metrics(p).0) }
            on:wheel=move |e| if e.ctrl_key() { e.prevent_default(); zoom.run(if e.delta_y() < 0.0 { 1.0 } else { -1.0 }) }>
            <div class="paper" style:height=move || format!("{}px", lines.get() as f64 * metrics(px.get()).0 + 40.0)>
                <div class="numbers">{numbers}</div>
                {move || (bad.get() > 0).then(|| view! { <div class="oops" style=format!("top:{}px", TOP + (bad.get() as f64 - 1.0) * metrics(px.get()).0)></div> })}
                {move || here.get().map(|l| view! { <div class="here" style=format!("top:{}px", TOP + (l as f64 - 1.0) * metrics(px.get()).0)></div> })}
                {move || {
                    let (tall, wide) = metrics(px.get());
                    let n = what.with(|w| w.chars().count()) as f64;
                    hits.get().into_iter().take(400).enumerate().map(|(k, i)| {
                        let (l, c) = place(i);
                        view! { <div class="hit" class:on=move || pick.get() == k style=format!("top:{}px;left:{}px;width:{}px", TOP + l as f64 * tall, 52.0 + c as f64 * wide, n * wide)></div> }
                    }).collect_view()
                }}
                <pre aria-hidden="true">{paint}"\n"</pre>
                <textarea
                    node_ref=area
                    aria-label=t("Programa en C", "Program in C")
                    spellcheck="false"
                    autocapitalize="off"
                    autocomplete="off"
                    wrap="off"
                    prop:value=move || text.get()
                    on:input=move |e| {
                        let el = event_target::<HtmlTextAreaElement>(&e);
                        dirty.set_value(true);
                        write.with_value(|w| w(el.value(), false));
                        suggest(&el)
                    }
                    on:keydown=key
                    on:blur=leave
                    on:click=move |_| pop.set(Popup::default())
                ></textarea>
                {move || {
                    let p = pop.get();
                    (!p.words.is_empty()).then(|| view! {
                        <ul class="pop" style=format!("left:{}px;top:{}px", p.left, p.top)>
                            {p.words.into_iter().enumerate().map(|(i, w)| {
                                let word = w.clone();
                                view! {
                                    <li class:on=i == p.at on:pointerdown=move |e| {
                                        e.prevent_default();
                                        if let Some(el) = area.get_untracked() { accept(&el, &word) }
                                    }>{w}</li>
                                }
                            }).collect_view()}
                        </ul>
                    })
                }}
            </div>
        </div>
    }
}

#[component]
fn Serial(cx: Cx, id: Arc<str>) -> impl IntoView {
    let draft = RwSignal::new(String::new());
    let (i1, i2) = (id.clone(), id);
    let list = NodeRef::<html::Div>::new();
    let lines = Memo::new(move |_| {
        cx.live(|a| {
            let Some(o) = a.sim.chips.get(&*i1) else { return vec![] };
            let n = o.serial.partition_point(|s| s.0 <= a.sim.now);
            o.serial[n.saturating_sub(300)..n]
                .iter()
                .map(|(x, s)| (format!("{x:.3}"), s.clone()))
                .collect::<Vec<_>>()
        })
    });
    Effect::new(move |_| {
        lines.track();
        if let Some(el) = list.get() {
            request_animation_frame(move || el.set_scroll_top(el.scroll_height()))
        }
    });
    let send = move || {
        let s = draft.get_untracked();
        if !s.is_empty() {
            draft.set(String::new());
            cx.act(|a| a.send_serial(&i2, &(s + "\n")))
        }
    };
    let send2 = send.clone();
    view! {
        <div class="send">
            <input placeholder=t("Mandar al programa", "Send to the program") aria-label=t("Mandar al programa", "Send to the program")
                prop:value=move || draft.get() on:input=move |e| draft.set(event_target_value(&e))
                on:keydown=move |e| if e.key() == "Enter" { send() } />
            <button class="btn" on:click=move |_| send2()>{t("Enviar", "Send")}</button>
        </div>
        <div class="serial" node_ref=list>
            {move || {
                let l = lines.get();
                if l.is_empty() {
                    let s = t("Aquí sale lo que el programa mande con Serial.println", "What the program sends with Serial.println shows up here");
                    return view! { <p class="quiet">{s}</p> }.into_any();
                }
                l.into_iter().map(|(x, s)| view! { <p><i>{x}</i>{s}</p> }).collect_view().into_any()
            }}
        </div>
    }
}

fn pins(a: &App, id: &str) -> Option<Rows> {
    let p = a.part(id)?;
    let ch = parts::get(&p.ty)?.chip.clone()?;
    let o = a.sim.chips.get(id)?;
    let at = a.part_at(p)?;
    let zero = at.v(ch.gnd[0]);
    let one = |(g, k, n): &(u16, usize, String)| {
        let now = o.pins.get(g).and_then(|l| {
            let i = l.partition_point(|x| x.0 <= a.sim.now);
            i.checked_sub(1).map(|i| l[i].1)
        });
        let s = match now {
            None => t("sin usar", "unused").to_string(),
            Some(Drive::In) => t("entrada", "input").into(),
            Some(Drive::Pull) => "INPUT_PULLUP".into(),
            Some(Drive::Low) => t("salida baja", "output low").into(),
            Some(Drive::High) => t("salida alta", "output high").into(),
            Some(Drive::Pwm(d, f)) => format!("PWM {:.0}% {}", d * 100.0, fmt(f, "Hz")),
            Some(Drive::Servo(u)) => format!("servo {u:.0} µs"),
            Some(Drive::Tone(f, _)) => format!("tone {}", fmt(f, "Hz")),
        };
        (n.clone(), format!("{}   {s}", fmt(at.v(*k) - zero, "V")))
    };
    Some(ch.io.iter().map(one).collect())
}

#[component]
fn Pins(cx: Cx, id: Arc<str>) -> impl IntoView {
    let rows = move || cx.live(|a| pins(a, &id));
    view! {
        <div class="body">
            {move || match rows() {
                Some(r) => table(r).into_any(),
                None => view! { <p class="quiet">{t("Conecta el chip y corre la simulación", "Connect the chip and run the simulation")}</p> }.into_any(),
            }}
        </div>
    }
}
