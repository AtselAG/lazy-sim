//! The sheet: a full-window canvas behind the panels, its pointer events, the keyboard and the frame loop.
use crate::{browser, cx::Cx, paint};
use cs_editor::{
    keys::{combo, Act},
    pointer::{Button, Cursor},
    state::{App, Open, Screen},
};
use leptos::{ev, html, prelude::*};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d as Ctx, HtmlCanvasElement, HtmlElement};

/// Drawing dots per CSS pixel: those of the screen, and more while the page is zoomed with two fingers.
fn sharpness() -> f64 {
    let near = window().visual_viewport().map_or(1.0, |v| v.scale());
    // whole steps, so a pinch doesn't resize the drawing on every frame
    let near = (near - 0.15).ceil().clamp(1.0, 4.0);
    let own = window().device_pixel_ratio().clamp(1.0, 3.0);
    (own * near).min(own.max(5.0))
}
/// Get a canvas ready to draw in CSS pixels at the screen's sharpness. None while it has no size.
pub fn ready(c: &HtmlCanvasElement) -> Option<(Ctx, (f32, f32))> {
    let (w, h) = (c.client_width(), c.client_height());
    if w < 2 || h < 2 {
        return None;
    }
    let k = sharpness();
    let (pw, ph) = ((w as f64 * k) as u32, (h as f64 * k) as u32);
    if c.width() != pw || c.height() != ph {
        c.set_width(pw);
        c.set_height(ph)
    }
    let g: Ctx = c.get_context("2d").ok()??.dyn_into().ok()?;
    let _ = g.set_transform(k, 0.0, 0.0, k, 0.0, 0.0);
    Some((g, (w as f32, h as f32)))
}

/// The edge of the sheet that panels cover, so a circuit is fitted where it can be seen.
fn covered(a: &App) -> [f32; 4] {
    let mut c = panels(a);
    if beside(a) {
        c[2] = a.size.0 * 0.42
    } else if a.guide.is_some() {
        c[1] += a.guide_h + 8.0
    }
    c
}
/// On a phone on its side the lesson goes next to the circuit, unless a panel is already there.
pub fn beside(a: &App) -> bool {
    a.guide.is_some() && a.flat && a.unfold && a.open == Open::default() && a.code_for.is_none()
}
/// The same without the lesson card, which goes in the room they leave.
pub fn panels(a: &App) -> [f32; 4] {
    if a.narrow {
        let open = a.open.parts.is_some() || a.open.dock || a.open.info;
        if a.flat {
            // the shares of the width are the ones in style.css
            let right = if a.code_for.is_some() {
                a.size.0 * 0.54 + 12.0
            } else if open {
                a.size.0 * 0.46 + 12.0
            } else {
                58.0
            };
            let picked = !a.open.info && a.code_for.is_none();
            let picked = picked && (a.armed.is_some() || !a.sel.is_empty() || !a.wsel.is_empty());
            return [66.0, 60.0, right, if picked { 60.0 } else { 8.0 }];
        }
        let sheet = if open { a.size.1 * 0.46 } else { 0.0 };
        return [6.0, 62.0, 6.0, 74.0 + sheet];
    }
    let left = if a.open.parts.is_some() { a.prefs.parts_w + 84.0 } else { 74.0 };
    let side = a.open.sheet || !a.sel.is_empty() || !a.wsel.is_empty();
    let right = if a.code_for.is_some() && a.prefs.code_win.docked() {
        a.prefs.code_w + 24.0
    } else if side {
        a.prefs.side_w + 28.0
    } else {
        16.0
    };
    let bottom = if a.open.dock { a.prefs.dock_h + 24.0 } else { 20.0 };
    [left, 70.0, right, bottom]
}

/// Runs once per screen refresh: moves the simulation, then repaints if anything changed.
fn frame(cx: Cx, canvas: NodeRef<html::Canvas>, now: f64, last: f64) {
    let dt = (now - last).clamp(0.0, 0.1);
    let second = (now as u64) != (last as u64);
    cx.quiet_frame(|a| {
        a.time = now;
        a.check_lesson();
        if let Some((name, text)) = browser::opened() {
            a.import(&name, &text)
        }
        if second {
            a.sync()
        }
        if a.toast.as_ref().map_or(false, |x| now > x.1) {
            a.toast = None;
            a.rev += 1
        }
        a.drive(dt)
    });
    let moving = cx.peek(|a| a.sim.playing && a.sim.res.is_some());
    if (moving || cx.peek(|a| a.sim.busy() || a.sim.pending() > 0))
        && (now * 15.0) as u64 != (last * 15.0) as u64
    {
        cx.tick.update(|t| *t += 1)
    }
    if moving && cx.peek(|a| a.open.dock) {
        cx.beat.update(|t| *t += 1)
    }
    if cx.peek(|a| a.guide.is_some()) {
        let h = document()
            .get_element_by_id("guide")
            .map_or(0.0, |e| e.get_bounding_client_rect().height() as f32);
        if cx.peek(|a| (a.guide_h - h).abs() > 1.0) {
            cx.act(|a| a.guide_h = h)
        }
    }
    let Some(c) = canvas.get_untracked() else { return };
    let size = (c.client_width() as f32, c.client_height() as f32);
    if cx.peek(|a| a.size != size) {
        cx.act(|a| {
            // a turned phone or a resized window shows the whole circuit again
            a.fit |= (a.size.0 - size.0).abs() + (a.size.1 - size.1).abs() > 120.0;
            a.size = size;
            a.narrow = size.0 < 820.0 || size.1 < 500.0;
            a.flat = size.1 < 500.0 && size.0 >= 560.0
        })
    }
    let hides = cx.peek(|a| {
        let cover = covered(a);
        // a panel that just opened over the circuit: move the circuit to where it can be seen
        // on a wide screen the side panel only makes the selected part move (see `reveal`)
        let grew = |k: usize| a.edge[k] < cover[k] - 60.0;
        let code = a.code_for.is_some() && a.prefs.code_win.docked();
        let opened = grew(0) || a.edge[1] < cover[1] - 6.0 || grew(3) || ((a.narrow || code) && grew(2));
        opened && a.press.is_none() && !a.carry && a.under(cover)
    });
    if hides {
        cx.quiet(|a| a.fit = true)
    }
    if cx.peek(|a| a.fit) {
        cx.quiet(|a| {
            a.edge = covered(a);
            a.fit_view()
        })
    } else if cx.peek(|a| a.edge != covered(a) && a.press.is_none()) {
        cx.quiet(|a| {
            let more = covered(a)[2] > a.edge[2];
            a.edge = covered(a);
            if more {
                a.reveal(a.edge)
            }
        })
    }
    let coarse = c.width() != (size.0 as f64 * sharpness()) as u32;
    if cx.take_dirty() || coarse || (moving && cx.peek(|a| a.screen == Screen::Edit)) {
        if let Some((g, size)) = ready(&c) {
            let th = cx.theme.get_untracked();
            cx.extra.update_value(|x| cx.peek(|a| paint::sheet(&g, a, x, &th, size, dt as f32)))
        }
    }
}
fn spin(cx: Cx, canvas: NodeRef<html::Canvas>, last: f64) {
    request_animation_frame(move || {
        let now = window().performance().map_or(0.0, |p| p.now()) / 1000.0;
        frame(cx, canvas, now, last);
        spin(cx, canvas, now)
    })
}

/// Whether the keyboard belongs to a text field.
fn typing() -> bool {
    let el = document().active_element();
    el.map_or(false, |e| matches!(e.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT") && !slider(&e))
}
fn slider(e: &web_sys::Element) -> bool {
    e.get_attribute("type").as_deref() == Some("range")
}
/// Whether the focused control uses this key itself: arrows on a slider, space or Enter on a button.
fn taken(key: &str) -> bool {
    let el = document().active_element();
    el.map_or(false, |e| {
        slider(&e) && (key.starts_with("Arrow") || matches!(key, "Home" | "End" | "PageUp" | "PageDown"))
            || e.tag_name() == "BUTTON" && matches!(key, " " | "Enter")
    })
}
/// Name of a key for switches tied to the keyboard, as older files store it.
pub fn key_name(k: &str) -> String {
    match k {
        " " => "Space".into(),
        k if k.chars().count() == 1 => k.to_uppercase(),
        k => k.into(),
    }
}

fn blur() {
    if let Some(el) = document().active_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let _ = el.blur();
    }
}
/// Let go of the keys tied to buttons: the one that went up, or all of them when the window loses focus.
fn release(cx: Cx, one: Option<&str>) {
    let mut up = vec![];
    cx.extra.update_value(|x| {
        x.keys.retain(|k| {
            let go = one.map_or(true, |o| o == k);
            if go {
                up.push(k.clone())
            }
            !go
        })
    });
    for k in up {
        cx.act(|a| a.key(&k, false))
    }
}

fn key_down(cx: Cx, e: ev::KeyboardEvent) {
    let (ctrl, shift, key) = (e.ctrl_key() || e.meta_key(), e.shift_key(), e.key());
    let editing = cx.peek(|a| a.screen == Screen::Edit);
    if !editing {
        if key == "Escape" {
            cx.act(|a| {
                a.real_for = None;
                a.screen = Screen::Edit
            })
        }
        return;
    }
    if key == "Escape" && typing() {
        blur();
        return;
    }
    let spelled = combo(ctrl, e.alt_key(), shift, &key);
    if typing() && ctrl && cx.peek(|a| a.act_for(&spelled)) == Some(Act::Save) {
        // saving works while writing too, and the browser doesn't offer to save the page
        e.prevent_default();
        cx.act(|a| a.keep());
        return;
    }
    let act = cx.peek(|a| a.act_for(&spelled));
    if let (true, Some(k @ (Act::Debug | Act::Step(_)))) = (typing(), act) {
        // stepping works from inside the program
        e.prevent_default();
        cx.act(|a| a.run(k));
        return;
    }
    if typing() || taken(&key) {
        return;
    }
    if !ctrl && !e.alt_key() && cx.peek(|a| a.has_key(&key_name(&key))) {
        e.prevent_default();
        if !e.repeat() {
            cx.extra.update_value(|x| x.keys.push(key_name(&key)));
            cx.act(|a| a.key(&key_name(&key), true))
        }
        return;
    }
    let step = |dx, dy| cx.act(|a| a.nudge(dx, dy));
    if !ctrl && !e.alt_key() {
        match key.as_str() {
            "Escape" => cx.act(|a| a.escape()),
            "ArrowLeft" => step(-1, 0),
            "ArrowRight" => step(1, 0),
            "ArrowUp" => step(0, -1),
            "ArrowDown" => step(0, 1),
            " " => cx.extra.update_value(|x| x.space = true),
            _ => return shortcut(cx, &e, &spelled),
        }
        return e.prevent_default();
    }
    shortcut(cx, &e, &spelled)
}
fn shortcut(cx: Cx, e: &ev::KeyboardEvent, spelled: &str) {
    let Some(act) = cx.peek(|a| a.act_for(spelled)) else { return };
    e.prevent_default();
    // holding a key repeats what makes sense to repeat
    if e.repeat() && !matches!(act, Act::Undo | Act::Redo | Act::In | Act::Out) {
        return;
    }
    cx.act(|a| a.run(act));
    if act == Act::Find {
        crate::ui::focus_soon("find-part")
    }
}

#[component]
pub fn Stage(cx: Cx) -> impl IntoView {
    let canvas = NodeRef::<html::Canvas>::new();
    spin(cx, canvas, 0.0);
    let local = move |x: i32, y: i32| (x as f32, y as f32);
    let at = move |e: &ev::PointerEvent| local(e.client_x(), e.client_y());
    let cursor = RwSignal::new("default");
    let add = |e: &ev::PointerEvent| e.shift_key() || e.ctrl_key() || e.meta_key();

    let down = move |e: ev::PointerEvent| {
        blur();
        if let Some(c) = canvas.get_untracked() {
            let _ = c.set_pointer_capture(e.pointer_id());
        }
        let p = at(&e);
        let touch = e.pointer_type() == "touch";
        let mut fingers = 1;
        let mut space = false;
        cx.extra.update_value(|x| {
            space = x.space;
            if touch {
                x.touches.insert(e.pointer_id(), p);
                fingers = x.touches.len()
            }
        });
        let button = if e.button() == 0 && !space { Button::Primary } else { Button::Other };
        cx.act(|a| {
            a.touch = touch;
            if a.narrow {
                // the instruments stay, so a switch can be flipped while watching them
                a.open = Open { dock: a.open.dock, ..Default::default() }
            }
            if fingers > 1 {
                a.cancel()
            } else {
                a.press(p, button, add(&e), e.shift_key())
            }
        })
    };
    let moved = move |e: ev::PointerEvent| {
        let p = at(&e);
        let mut pinch = None;
        let zooms = cx.peek(|a| a.prefs.pinch_sheet);
        cx.extra.update_value(|x| {
            if x.touches.len() == 2 && x.touches.contains_key(&e.pointer_id()) && zooms {
                let other = x.touches.iter().find(|t| *t.0 != e.pointer_id()).map(|t| *t.1).unwrap_or(p);
                let old = x.touches.insert(e.pointer_id(), p).unwrap_or(p);
                let far = |a: (f32, f32)| (a.0 - other.0).hypot(a.1 - other.1).max(10.0);
                let mid = ((p.0 + other.0) / 2.0, (p.1 + other.1) / 2.0);
                pinch = Some((mid, ((p.0 - old.0) / 2.0, (p.1 - old.1) / 2.0), far(p) / far(old)))
            } else if let Some(t) = x.touches.get_mut(&e.pointer_id()) {
                *t = p
            }
        });
        cx.quiet(|a| match pinch {
            Some((mid, d, k)) => a.pinch(mid, d, k),
            None => a.motion(p),
        });
        cursor.set(cx.peek(|a| match a.cursor() {
            Cursor::Arrow => "default",
            Cursor::Cross => "crosshair",
            Cursor::Hand => "pointer",
            Cursor::Grab if a.drag != cs_editor::state::Drag::None => "grabbing",
            Cursor::Grab => "grab",
            Cursor::Rows => "row-resize",
            Cursor::Columns => "col-resize",
        }))
    };
    let up = move |e: ev::PointerEvent| {
        cx.extra.update_value(|x| {
            x.touches.remove(&e.pointer_id());
        });
        cx.act(|a| {
            // the right button drags the sheet, or opens the menu if it did not move
            let still = a.press.map_or(false, |f| (f.0 - at(&e).0).hypot(f.1 - at(&e).1) < 5.0);
            let armed = std::mem::take(&mut a.spent);
            a.lift(at(&e), add(&e));
            if e.button() == 2 && still && !armed {
                a.context(at(&e))
            }
        })
    };
    let wheel = move |e: ev::WheelEvent| {
        e.prevent_default();
        let unit = if e.delta_mode() == 1 { 18.0 } else { 1.0 };
        let (dx, dy) = (e.delta_x() as f32 * unit, e.delta_y() as f32 * unit);
        // a mouse wheel zooms; a trackpad sends sideways or fine steps, which move the sheet
        let zoom = e.ctrl_key() || (!e.shift_key() && dx == 0.0 && dy.abs() >= 40.0);
        let (dx, dy) = if e.shift_key() && dx == 0.0 { (dy, 0.0) } else { (dx, dy) };
        let dy = if e.ctrl_key() { dy * 4.0 } else { dy };
        cx.quiet(|a| a.wheel(local(e.client_x(), e.client_y()), dx, dy, zoom))
    };

    // a part dragged out of the panel follows the pointer anywhere on the page
    let inside = move |e: &ev::PointerEvent| {
        let el = document().element_from_point(e.client_x() as f32, e.client_y() as f32);
        el.map_or(false, |x| x.tag_name() == "CANVAS" && x.id() == "sheet")
    };
    let _ = window_event_listener(ev::pointermove, move |e| {
        let mut start = None;
        cx.extra.update_value(|x| {
            if let Some((ty, from, going)) = &mut x.grab {
                let d = (e.client_x() as f64 - from.0).hypot(e.client_y() as f64 - from.1);
                if !*going && d > 6.0 && e.pointer_type() != "touch" {
                    *going = true;
                    start = Some(ty.clone())
                }
            }
        });
        if let Some(ty) = start {
            cx.act(|a| a.take(&ty))
        }
        if cx.peek(|a| a.carry) {
            let p = at(&e);
            cx.quiet(|a| a.motion(p))
        }
    });
    let finish = move |e: ev::PointerEvent, ok: bool| {
        let mut from = None;
        cx.extra.update_value(|x| from = x.grab.take().map(|g| g.1));
        let still =
            from.map_or(false, |f| (e.client_x() as f64 - f.0).hypot(e.client_y() as f64 - f.1) < 14.0);
        if cx.peek(|a| a.carry) && still && ok {
            // held but never dragged: same as a tap, so the next tap on the sheet places it
            cx.act(|a| a.carry = false)
        } else if cx.peek(|a| a.carry) {
            let p = (ok && inside(&e)).then(|| at(&e));
            cx.act(|a| a.drop_part(p))
        }
    };
    let _ = window_event_listener(ev::pointerup, move |e| finish(e, true));
    let _ = window_event_listener(ev::pointercancel, move |e| finish(e, false));
    let _ = window_event_listener(ev::keydown, move |e| key_down(cx, e));
    let _ = window_event_listener(ev::keyup, move |e| {
        if e.key() == " " {
            cx.extra.update_value(|x| x.space = false)
        }
        release(cx, Some(&key_name(&e.key())))
    });
    let _ = window_event_listener(ev::blur, move |_| {
        cx.extra.update_value(|x| x.space = false);
        release(cx, None)
    });

    view! {
        <canvas
            id="sheet"
            node_ref=canvas
            tabindex="-1"
            role="img"
            aria-label=move || cx.see(|a| format!("{}: {}", cs_core::util::t("Hoja del circuito", "Circuit sheet"), a.proj.name))
            style:cursor=move || cursor.get()
            // otherwise two fingers belong to the browser, which zooms the page
            style:touch-action=move || cx.see(|a| if a.prefs.pinch_sheet { "none" } else { "pinch-zoom" })
            on:pointerdown=down
            on:pointermove=moved
            on:pointerup=up
            on:pointercancel=move |e| {
                cx.extra.update_value(|x| { x.touches.remove(&e.pointer_id()); });
                cx.act(|a| a.cancel())
            }
            on:pointerleave=move |_| cx.quiet(|a| if !a.carry { a.hover = None })
            on:wheel=wheel
            on:contextmenu=move |e| {
                e.prevent_default();
                // a finger held still on the sheet
                if cx.peek(|a| a.touch && a.press.is_some()) {
                    cx.act(|a| a.context((e.client_x() as f32, e.client_y() as f32)))
                }
            }
        />
    }
}
