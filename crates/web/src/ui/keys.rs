//! The page where shortcuts are seen and changed.
use crate::cx::Cx;
use cs_core::util::*;
use cs_editor::keys::{combo, shown, taken, Row, ACTS};
use leptos::{ev, prelude::*};

#[component]
pub fn Keys(cx: Cx) -> impl IntoView {
    // the action waiting for its new key
    let wait = RwSignal::new(None::<&'static str>);
    let say = RwSignal::new(String::new());
    let press = move |e: ev::KeyboardEvent, r: &'static Row| {
        if wait.get_untracked() != Some(r.id) {
            return;
        }
        e.prevent_default();
        e.stop_propagation();
        let key = e.key();
        if key == "Escape" {
            return wait.set(None);
        }
        if matches!(key.as_str(), "Shift" | "Control" | "Alt" | "Meta" | "AltGraph") {
            return;
        }
        let c = combo(e.ctrl_key() || e.meta_key(), e.alt_key(), e.shift_key(), &key);
        let es = is_es();
        if taken(&c) {
            say.set(format!(
                "{} {}",
                shown(&c, es),
                t(
                    "ya la usan el navegador o la hoja. Prueba otra",
                    "is used by the browser or the sheet. Try another"
                )
            ));
            return;
        }
        let lost = cx.act(|a| a.bind(r.id, &c));
        say.set(lost.map_or(String::new(), |n| {
            format!("{} {} «{}»", shown(&c, es), t("se le quitó a", "was taken from"), t(n.0, n.1))
        }));
        wait.set(None)
    };
    let line = move |r: &'static Row| {
        let mine = move || cx.see(|a| a.prefs.keys.contains_key(r.id));
        let now = move || {
            if wait.get() == Some(r.id) {
                return t("Presiona una tecla…", "Press a key…").to_string();
            }
            let k = cx.see(|a| a.keys_of(r.id));
            if k.is_empty() {
                t("Sin tecla", "None").into()
            } else {
                k.iter().map(|k| shown(k, is_es())).collect::<Vec<_>>().join(t(" o ", " or "))
            }
        };
        view! {
            <div class="bind">
                <span>{t(r.name.0, r.name.1)}</span>
                <button
                    class="key"
                    class:on=move || wait.get() == Some(r.id)
                    class:mine=mine
                    class:none=move || cx.see(|a| a.keys_of(r.id).is_empty())
                    aria-label=move || format!("{}: {}", t(r.name.0, r.name.1), now())
                    on:click=move |e| {
                        // Safari does not focus a button when it is clicked
                        let _ = event_target::<web_sys::HtmlElement>(&e).focus();
                        say.set(String::new());
                        wait.set(Some(r.id))
                    }
                    on:keydown=move |e| press(e, r)
                    // closing the page takes the focus away after its state is gone
                    on:blur=move |_| if wait.try_get_untracked().flatten() == Some(r.id) { wait.set(None) }
                >{now}</button>
                <button class="link" disabled=move || cx.see(|a| a.keys_of(r.id).is_empty())
                    on:click=move |_| cx.act(|a| a.unbind(r.id))>{t("Quitar", "Remove")}</button>
            </div>
        }
    };
    let fixed = [
        ("Esc", t("cancelar y volver a elegir", "cancel and go back to selecting")),
        ("↑ ↓ ← →", t("mover lo seleccionado", "move the selection")),
        (t("Espacio", "Space"), t("con el mouse, mover la hoja", "with the mouse, move the sheet")),
    ];
    view! {
        <p class="said" aria-live="polite">{say}</p>
        <div class="binds">
            {ACTS.iter().map(|(n, rows)| view! {
                <section>
                    <h3>{t(n.0, n.1)}</h3>
                    {rows.iter().map(line).collect_view()}
                </section>
            }).collect_view()}
            <section>
                <h3>{t("Fijas", "Fixed")}</h3>
                {super::inspector::table(fixed.iter().map(|r| (r.0.into(), r.1.into())).collect())}
            </section>
        </div>
        <button class="btn" disabled=move || cx.see(|a| a.prefs.keys.is_empty()) on:click=move |_| {
            say.set(String::new());
            cx.act(|a| a.reset_keys())
        }>{t("Volver a las teclas de fábrica", "Restore the original keys")}</button>
        <p class="quiet">{t(
            "Una tecla asignada a un interruptor o botón de tu circuito gana sobre estos atajos.",
            "A key tied to a switch or button of your circuit wins over these shortcuts.",
        )}</p>
    }
}
