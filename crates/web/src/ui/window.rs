//! Panels that change size, and the frame of the program window: beside the sheet, floating or full.
use crate::cx::Cx;
use cs_core::util::*;
use cs_editor::state::{Prefs, Win};
use leptos::{ev, prelude::*};
use wasm_bindgen::JsCast;

fn hold(e: &ev::PointerEvent) {
    e.prevent_default();
    let _ = event_target::<web_sys::Element>(e).set_pointer_capture(e.pointer_id());
}

/// The edge that makes a panel wider. Arrows move it too, and a double click puts it back.
#[component]
pub fn Grip(
    cx: Cx,
    /// It sits on the left edge, so dragging to the left makes the panel wider.
    left: bool,
    size: fn(&mut Prefs) -> &mut f32,
    min: f32,
    normal: f32,
) -> impl IntoView {
    let from = RwSignal::new(None::<(f32, f32)>);
    let put = move |w: f32| {
        cx.act(|a| {
            let most = (a.size.0 - 260.0).max(min);
            *size(&mut a.prefs) = w.clamp(min, most)
        })
    };
    let now = move || cx.peek(|a| *size(&mut a.prefs.clone()));
    let end = move || {
        if from.get_untracked().is_some() {
            from.set(None);
            cx.act(|a| a.save_prefs())
        }
    };
    view! {
        <div
            class="grip-x"
            class:left=left
            role="separator"
            tabindex="0"
            aria-orientation="vertical"
            aria-label=t("Ancho de la ventana", "Width of the window")
            title=t("Arrastra para cambiar el ancho; doble clic para volver al normal", "Drag to change the width; double click to restore it")
            on:pointerdown=move |e| {
                hold(&e);
                from.set(Some((e.client_x() as f32, now())))
            }
            on:pointermove=move |e| {
                if let Some((x, w)) = from.get_untracked() {
                    let d = e.client_x() as f32 - x;
                    put(if left { w - d } else { w + d })
                }
            }
            on:pointerup=move |_| end()
            on:pointercancel=move |_| end()
            on:dblclick=move |_| { put(normal); cx.act(|a| a.save_prefs()) }
            on:keydown=move |e| {
                let d = match e.key().as_str() { "ArrowLeft" => -20.0, "ArrowRight" => 20.0, _ => return };
                e.prevent_default();
                e.stop_propagation();
                put(now() + if left { -d } else { d });
                cx.act(|a| a.save_prefs())
            }
        ></div>
    }
}

/// The line between the program and what shows under it.
#[component]
pub fn Split(cx: Cx) -> impl IntoView {
    let from = RwSignal::new(None::<(f32, f32)>);
    let put = move |h: f32| cx.act(|a| a.prefs.under_h = h.clamp(90.0, (a.size.1 - 300.0).max(100.0)));
    let end = move || {
        if from.get_untracked().is_some() {
            from.set(None);
            cx.act(|a| a.save_prefs())
        }
    };
    view! {
        <div class="split" role="separator" tabindex="0" aria-orientation="horizontal" aria-label=t("Alto de esta parte", "Height of this part")
            on:pointerdown=move |e| { hold(&e); from.set(Some((e.client_y() as f32, cx.peek(|a| a.prefs.under_h)))) }
            on:pointermove=move |e| if let Some((y, h)) = from.get_untracked() { put(h + y - e.client_y() as f32) }
            on:pointerup=move |_| end()
            on:pointercancel=move |_| end()
            on:keydown=move |e| {
                let d = match e.key().as_str() { "ArrowUp" => 20.0, "ArrowDown" => -20.0, _ => return };
                e.prevent_default();
                e.stop_propagation();
                put(cx.peek(|a| a.prefs.under_h) + d);
                cx.act(|a| a.save_prefs())
            }
        ></div>
    }
}

/// Smallest program window that still shows its buttons and some code.
const SMALL: (f32, f32) = (360.0, 240.0);

/// Keep a floating window inside the page, whatever its size was when it was saved.
pub fn inside(w: [f32; 4], page: (f32, f32)) -> [f32; 4] {
    let (bw, bh) = (w[2].clamp(SMALL.0, page.0.max(SMALL.0)), w[3].clamp(SMALL.1, page.1.max(SMALL.1)));
    [w[0].clamp(0.0, (page.0 - bw).max(0.0)), w[1].clamp(0.0, (page.1 - bh).max(0.0)), bw, bh]
}

/// Place and size of the window as a style, empty when the style sheet decides.
pub fn frame(cx: Cx) -> String {
    cx.see(|a| match a.prefs.code_win {
        w if w.float && !w.full && !a.narrow => {
            let [x, y, bw, bh] = inside(w.at, a.size);
            format!("left:{x}px;top:{y}px;width:{bw}px;height:{bh}px;right:auto;bottom:auto")
        }
        _ => String::new(),
    })
}
pub fn change(cx: Cx, f: impl FnOnce(&mut Win)) {
    cx.act(|a| {
        f(&mut a.prefs.code_win);
        a.save_prefs()
    })
}
/// Where the panel around `e` is now.
fn rect(e: &ev::PointerEvent) -> Option<[f32; 4]> {
    let el = event_target::<web_sys::Element>(e).closest(".panel").ok()??;
    let r = el.get_bounding_client_rect();
    Some([r.x() as f32, r.y() as f32, r.width() as f32, r.height() as f32])
}
/// Float the window where it is, a little smaller than the whole side so it is clear that it moves.
pub fn pop_out(cx: Cx) {
    let el = document().query_selector(".panel.code").ok().flatten();
    let r = el.map(|e| e.get_bounding_client_rect());
    change(cx, |w| {
        if w.at[2] < 1.0 {
            if let Some(r) = r {
                w.at = [
                    r.x() as f32 - 40.0,
                    r.y() as f32 + 20.0,
                    r.width() as f32,
                    (r.height() as f32 * 0.75).max(SMALL.1),
                ]
            }
        }
        (w.float, w.full) = (true, false)
    })
}

/// Title bar of the program window: drag it to move the window, double click to fill the page.
#[component]
pub fn Bar(cx: Cx, children: Children) -> impl IntoView {
    let from = RwSignal::new(None::<((f32, f32), [f32; 4])>);
    let end = move || {
        if from.get_untracked().is_some() {
            from.set(None);
            cx.act(|a| a.save_prefs())
        }
    };
    let on_button = |e: &web_sys::Event| {
        let el = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
        el.and_then(|e| e.closest("button").ok().flatten()).is_some()
    };
    view! {
        <div
            class="head bar-x"
            on:pointerdown=move |e| {
                if on_button(&e) || e.button() != 0 || cx.peek(|a| a.narrow || a.prefs.code_win.full) {
                    return;
                }
                let Some(r) = rect(&e) else { return };
                let el = event_target::<web_sys::Element>(&e);
                let bar = el.closest(".bar-x").ok().flatten().unwrap_or(el);
                let _ = bar.set_pointer_capture(e.pointer_id());
                from.set(Some(((e.client_x() as f32, e.client_y() as f32), r)))
            }
            on:pointermove=move |e| {
                let Some((p, r)) = from.get_untracked() else { return };
                let (dx, dy) = (e.client_x() as f32 - p.0, e.client_y() as f32 - p.1);
                // a click on the title is not a move
                if !cx.peek(|a| a.prefs.code_win.float) && dx.hypot(dy) < 12.0 {
                    return;
                }
                cx.act(|a| {
                    a.prefs.code_win.float = true;
                    a.prefs.code_win.at = inside([r[0] + dx, r[1] + dy, r[2], r[3]], a.size)
                })
            }
            on:pointerup=move |_| end()
            on:pointercancel=move |_| end()
            on:dblclick=move |e| if !on_button(&e) { change(cx, |w| w.full = !w.full) }
        >
            {children()}
        </div>
    }
}

/// Edges and corners of the floating window.
#[component]
pub fn Edges(cx: Cx) -> impl IntoView {
    let from = RwSignal::new(None::<((f32, f32), [f32; 4])>);
    let one = move |name: &'static str| {
        let has = move |c: char| name.contains(c);
        let end = move || {
            if from.get_untracked().is_some() {
                from.set(None);
                cx.act(|a| a.save_prefs())
            }
        };
        view! {
            <div
                class=format!("edge {name}")
                on:pointerdown=move |e| {
                    hold(&e);
                    from.set(rect(&e).map(|r| ((e.client_x() as f32, e.client_y() as f32), r)))
                }
                on:pointermove=move |e| {
                    let Some((p, mut r)) = from.get_untracked() else { return };
                    let (dx, dy) = (e.client_x() as f32 - p.0, e.client_y() as f32 - p.1);
                    if has('e') { r[2] = (r[2] + dx).max(SMALL.0) }
                    if has('s') { r[3] = (r[3] + dy).max(SMALL.1) }
                    if has('w') {
                        let d = dx.min(r[2] - SMALL.0).max(-r[0]);
                        r[0] += d;
                        r[2] -= d
                    }
                    if has('n') {
                        let d = dy.min(r[3] - SMALL.1).max(-r[1]);
                        r[1] += d;
                        r[3] -= d
                    }
                    cx.act(|a| {
                        r[2] = r[2].min(a.size.0 - r[0]);
                        r[3] = r[3].min(a.size.1 - r[1]);
                        a.prefs.code_win.at = r
                    })
                }
                on:pointerup=move |_| end()
                on:pointercancel=move |_| end()
            ></div>
        }
    };
    ["n", "s", "e", "w", "nw", "ne", "sw", "se"].map(one).collect_view()
}
