//! Program editor (colours, completion, the line with the error), serial monitor and pins of a chip.
use super::{inspector::table, Chip, Tool};
use crate::cx::Cx;
use cs_core::{
    parts::{self, Drive, Rows},
    util::*,
};
use cs_editor::{
    code::{complete, indent, tint, word_start, Tint},
    App,
};
use leptos::{ev, html, prelude::*};
use std::{sync::Arc, time::Duration};
use web_sys::HtmlTextAreaElement;

/// Text metrics of the editor, matching the style sheet.
const LINE: f64 = 20.0;
const CHAR: f64 = 7.8;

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
                Some((m, l)) if *l > 0 => Some((format!("{} {l}: {m}", t("Línea", "Line")), true)),
                Some((m, _)) => Some((m.clone(), true)),
                None if !o.power.is_empty() => Some((format!("{i1} {}", o.power), false)),
                None => None,
            }
        })
    });
    let names: Vec<String> = sketches.iter().map(|s| s.0.clone()).collect();
    let pick = move |e: ev::Event| {
        let i = event_target_value(&e).parse::<usize>();
        if let Some(s) = i.ok().and_then(|i| sketches.get(i)) {
            cx.act(|a| a.set_param(&i2, "code", s.1.clone().into(), true))
        }
        event_target::<web_sys::HtmlSelectElement>(&e).set_selected_index(0)
    };
    let tabs = [t("Programa", "Program"), t("Puerto serie", "Serial"), t("Pines", "Pins")];
    view! {
        <aside class="panel code" aria-label=t("Programa", "Program")>
            <div class="head">
                <b>{format!("{id}  {title}")}</b>
                <Tool icon="close" name=t("Cerrar", "Close") run=move |_| cx.act(|a| a.code_for = None) />
            </div>
            <div class="chips">
                {tabs.into_iter().enumerate().map(|(i, n)| view! {
                    <Chip name=n on=Signal::derive(move || tab.get() == i) run=move |_| tab.set(i) />
                }).collect_view()}
                <select aria-label=t("Programas de ejemplo", "Starter programs") on:change=pick>
                    <option value="">{t("Programas de ejemplo", "Starter programs")}</option>
                    {names.into_iter().enumerate().map(|(i, n)| view! { <option value=i.to_string()>{n}</option> }).collect_view()}
                </select>
            </div>
            {move || trouble.get().map(|(s, bad)| view! { <p class="issue" class:bad=bad class:warn=!bad>{s}</p> })}
            {move || match tab.get() {
                0 => view! { <Editor cx id=id.clone() /> }.into_any(),
                1 => view! { <Serial cx id=id.clone() /> }.into_any(),
                _ => view! { <Pins cx id=id.clone() /> }.into_any(),
            }}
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
fn Editor(cx: Cx, id: Arc<str>) -> impl IntoView {
    let (i1, i2, i3) = (id.clone(), id.clone(), id.clone());
    let text = Memo::new(move |_| cx.see(|a| a.part(&i1).map_or(String::new(), |p| p.s("code"))));
    let bad = Memo::new(move |_| {
        cx.see(|a| a.sim.chips.get(&*i2).and_then(|o| o.error.as_ref().map(|e| e.1)).unwrap_or(0))
    });
    let area = NodeRef::<html::Textarea>::new();
    let pop = RwSignal::new(Popup::default());
    let write = StoredValue::new_local(move |s: String, done: bool| {
        cx.act(|a| a.set_param(&i3, "code", s.into(), done))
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
    let suggest = move |el: &HtmlTextAreaElement| {
        let (s, at) = caret(el);
        let words = complete(&s, at);
        if words.is_empty() {
            return pop.set(Popup::default());
        }
        let start = word_start(&s, at);
        let line = s[..at].matches('\n').count() as f64;
        let col = s[..start].rsplit('\n').next().unwrap_or("").chars().count() as f64;
        let mut top = 12.0 + (line + 1.0) * LINE;
        // near the bottom edge the list opens upwards
        let high = words.len() as f64 * if cx.peek(|a| a.touch) { 38.0 } else { 24.0 } + 12.0;
        if let Ok(Some(view)) = el.closest(".editor") {
            let end = (view.scroll_top() + view.client_height()) as f64;
            let above = top - LINE - high;
            if top + high > end && above > view.scroll_top() as f64 {
                top = above
            }
        }
        pop.set(Popup { words, at: 0, left: 52.0 + col * CHAR, top })
    };
    let accept = move |el: &HtmlTextAreaElement, w: &str| {
        let (s, at) = caret(el);
        replace(el, word_start(&s, at), at, w);
        pop.set(Popup::default())
    };
    let key = move |e: ev::KeyboardEvent| {
        let Some(el) = area.get_untracked() else { return };
        let p = pop.get_untracked();
        let n = p.words.len();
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
            .map(|i| view! { <i class:bad=move || bad.get() as usize == i>{i}</i> })
            .collect_view()
    };
    let leave = move |_| {
        // a moment later, so a click on a suggestion still counts
        set_timeout(move || pop.set(Popup::default()), Duration::from_millis(150));
        if dirty.get_value() {
            dirty.set_value(false);
            cx.act(|a| a.commit())
        }
    };
    view! {
        <div class="editor">
            <div class="paper" style:height=move || format!("{}px", lines.get() as f64 * LINE + 40.0)>
                <div class="numbers" aria-hidden="true">{numbers}</div>
                {move || (bad.get() > 0).then(|| view! { <div class="oops" style=format!("top:{}px", 12.0 + (bad.get() as f64 - 1.0) * LINE)></div> })}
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
