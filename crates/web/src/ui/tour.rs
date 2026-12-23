//! Five short cards for the first visit. Nothing is blocked: the circuit behind them can be used.
use crate::cx::Cx;
use cs_core::util::*;
use leptos::prelude::*;

/// What each card says and what it points at, on a wide screen and on a phone.
const PAGES: [(&str, &str, &str, &str, &str, &str); 5] = [
    (
        "",
        "",
        "Este circuito ya está corriendo",
        "This circuit is already running",
        "Haz clic en el interruptor SW1 y mira cómo se corta la corriente y se apaga el LED. Los puntos que se mueven son la corriente.",
        "Click the switch SW1 and watch the current stop and the LED go out. The moving dots are the current.",
    ),
    (
        "#open-parts",
        ".bar button:nth-child(1)",
        "Agrega piezas",
        "Add parts",
        "Abre Componentes y arrastra una pieza a la hoja. Haz clic en ella para cambiar su valor.",
        "Open Parts and drag one onto the sheet. Click it to change its value.",
    ),
    (
        "",
        "",
        "Únelas con cables",
        "Join them with wires",
        "Arrastra desde el punto de un pin hasta otro. El cable rodea las piezas solo, y todo se vuelve a calcular.",
        "Drag from the dot of a pin to another one. The wire goes around the parts by itself, and everything is solved again.",
    ),
    (
        "#open-scope",
        ".bar button:nth-child(4)",
        "Mide",
        "Measure",
        "Selecciona una pieza y abre Instrumentos: osciloscopio, multímetro, Bode y otros nueve.",
        "Select a part and open Instruments: oscilloscope, multimeter, Bode and nine more.",
    ),
    (
        "#open-menu",
        "#open-menu",
        "Lo demás está en el menú",
        "The rest is in the menu",
        "Ejemplos explicados, microcontroladores con su programa y tus proyectos. En Aprender hay lecciones cortas que revisan cada paso.",
        "Explained examples, microcontrollers with their programs and your projects. Learn has short lessons that check every step.",
    ),
];

#[component]
pub fn Tour(cx: Cx) -> impl IntoView {
    let page = Memo::new(move |_| cx.see(|a| a.tour));
    let go = move |n: Option<usize>| cx.act(|a| a.tour = n);
    view! {
        {move || page.get().filter(|i| *i < PAGES.len()).map(|i| {
            let p = PAGES[i];
            let last = i + 1 == PAGES.len();
            let ring = move || {
                let (narrow, _) = cx.see(|a| (a.narrow, a.size.0 as i32));
                let what = if narrow { p.1 } else { p.0 };
                if what.is_empty() {
                    return None;
                }
                let r = document().query_selector(what).ok()??.get_bounding_client_rect();
                Some(format!("left:{}px;top:{}px;width:{}px;height:{}px", r.x() - 5.0, r.y() - 5.0, r.width() + 10.0, r.height() + 10.0))
            };
            view! {
                {move || ring().map(|s| view! { <div class="ring" style=s></div> })}
                <section class="tour" aria-label=t("Recorrido", "Tour")>
                    <b>{t(p.2, p.3)}</b>
                    <p>{t(p.4, p.5)}</p>
                    <div>
                        <span>{format!("{} {} {}", i + 1, t("de", "of"), PAGES.len())}</span>
                        <button class="btn" on:click=move |_| go(None)>{if last { t("Cerrar", "Close") } else { t("Saltar", "Skip") }}</button>
                        <button class="btn main" on:click=move |_| if last { cx.act(|a| a.start_lesson(0)) } else { go(Some(i + 1)) }>
                            {if last { t("Ir a la primera lección", "Go to the first lesson") } else { t("Siguiente", "Next") }}
                        </button>
                    </div>
                </section>
            }
        })}
    }
}
