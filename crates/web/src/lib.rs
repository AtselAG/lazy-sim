//! The Circuit Sim interface.
//!
//! - [`cx`]: how panels read and change the editor.
//! - [`stage`]: the sheet, its pointer events and the frame loop.
//! - [`paint`], [`plot`], [`symbol`]: drawing.
//! - [`ui`]: the panels, written in Leptos.
//! - [`browser`]: the doors to web/host.js. Nothing else calls the browser's storage, files or engine.
mod browser;
mod cx;
mod paint;
mod plot;
mod stage;
mod symbol;
mod theme;
mod ui;

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = csFatal)]
    fn fatal(s: &str);
}

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|i| fatal(&i.to_string())));
    leptos::mount::mount_to_body(ui::Root)
}
