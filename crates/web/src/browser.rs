//! The browser behind the [`Host`] trait. Everything goes through the small `csHost` object of web/host.js.
use cs_core::res::Raw;
use cs_editor::host::{Engine, Host, Saved};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = csHost, js_name = status)]
    fn js_status() -> String;
    #[wasm_bindgen(js_namespace = csHost, js_name = run)]
    fn js_run(id: u32, deck: &str);
    #[wasm_bindgen(js_namespace = csHost, js_name = poll)]
    fn js_poll() -> JsValue;
    #[wasm_bindgen(js_namespace = csHost, js_name = get)]
    fn js_get(k: &str) -> Option<String>;
    #[wasm_bindgen(js_namespace = csHost, js_name = set)]
    fn js_set(k: &str, v: &str) -> bool;
    #[wasm_bindgen(js_namespace = csHost, js_name = save)]
    fn js_save(name: &str, data: &js_sys::Uint8Array, mime: &str);
    #[wasm_bindgen(js_namespace = csHost, js_name = opened)]
    fn js_opened() -> JsValue;
    #[wasm_bindgen(js_namespace = csHost, js_name = answer)]
    fn js_answer() -> JsValue;
    #[wasm_bindgen(js_namespace = csHost, js_name = cloud)]
    fn js_cloud() -> JsValue;
    #[wasm_bindgen(js_namespace = csHost, js_name = cloudPut)]
    fn js_cloud_put(id: &str, name: &str, doc: &str);
    #[wasm_bindgen(js_namespace = csHost, js_name = cloudDelete)]
    fn js_cloud_delete(id: &str);
    #[wasm_bindgen(js_namespace = csHost, js_name = play)]
    fn js_play(s: &js_sys::Float32Array) -> bool;
    #[wasm_bindgen(js_namespace = csHost, js_name = now)]
    fn js_now() -> f64;

    /// Show the file picker. The file arrives later through [`opened`].
    #[wasm_bindgen(js_namespace = csHost)]
    pub fn open();
    /// Whether the assistant is available on this page.
    #[wasm_bindgen(js_namespace = csHost, js_name = canAsk)]
    pub fn can_ask() -> bool;
    #[wasm_bindgen(js_namespace = csHost)]
    pub fn ask(prompt: &str);
    /// Stop the sound.
    #[wasm_bindgen(js_namespace = csHost)]
    pub fn hush();
    #[wasm_bindgen(js_namespace = csHost)]
    pub fn copy(text: &str);
    /// Circuit in the address of a shared link.
    #[wasm_bindgen(js_namespace = csHost)]
    pub fn hash() -> String;
    #[wasm_bindgen(js_namespace = csHost)]
    pub fn touch() -> bool;
}

fn at(o: &JsValue, k: &str) -> JsValue {
    js_sys::Reflect::get(o, &k.into()).unwrap_or(JsValue::NULL)
}
fn text(o: &JsValue, k: &str) -> String {
    at(o, k).as_string().unwrap_or_default()
}
fn num(o: &JsValue, k: &str) -> f64 {
    at(o, k).as_f64().unwrap_or(0.0)
}
fn list(o: &JsValue, k: &str) -> Vec<String> {
    js_sys::Array::from(&at(o, k)).iter().filter_map(|x| x.as_string()).collect()
}

pub struct Browser;

impl Host for Browser {
    fn now_ms(&self) -> f64 {
        js_now()
    }
    fn language(&self) -> String {
        web_sys::window().and_then(|w| w.navigator().language()).unwrap_or_default()
    }
    fn get(&self, key: &str) -> Option<String> {
        js_get(key)
    }
    fn set(&self, key: &str, value: &str) -> bool {
        js_set(key, value)
    }
    fn engine(&self) -> Engine {
        match js_status().as_str() {
            "ready" => Engine::Ready,
            "loading" => Engine::Loading,
            s => Engine::Failed(s.trim_start_matches("failed").trim_start_matches(": ").into()),
        }
    }
    fn run(&self, id: u32, deck: &str) {
        js_run(id, deck)
    }
    fn poll(&self) -> Option<(u32, Raw)> {
        let o = js_poll();
        if o.is_null() {
            return None;
        }
        let names = list(&o, "names");
        let n = (num(&o, "n") as usize).max(1);
        let cols = js_sys::Float64Array::new(&at(&o, "cols")).to_vec();
        let mut it = cols.chunks(n).map(|c| c.to_vec());
        let re = it.by_ref().take(names.len()).collect();
        let im = if at(&o, "complex").is_truthy() { it.take(names.len()).collect() } else { vec![] };
        let raw =
            Raw { re, im, names, errors: list(&o, "errors"), ms: num(&o, "ms"), title: text(&o, "title") };
        Some((num(&o, "id") as u32, raw))
    }
    fn cloud(&self) -> Option<Vec<Saved>> {
        let o = js_cloud();
        if !js_sys::Array::is_array(&o) {
            return None;
        }
        let item = |x: JsValue| Saved {
            id: text(&x, "id"),
            name: text(&x, "name"),
            at: num(&x, "at"),
            doc: text(&x, "doc"),
        };
        Some(js_sys::Array::from(&o).iter().map(item).collect())
    }
    fn cloud_put(&self, id: &str, name: &str, doc: &str) {
        js_cloud_put(id, name, doc)
    }
    fn cloud_delete(&self, id: &str) {
        js_cloud_delete(id)
    }
}

/// Offer a file for download.
pub fn save(name: &str, data: &[u8], mime: &str) {
    js_save(name, &js_sys::Uint8Array::from(data), mime)
}
/// The file the person picked: name and contents.
pub fn opened() -> Option<(String, String)> {
    let o = js_opened();
    if o.is_null() {
        None
    } else {
        Some((text(&o, "name"), text(&o, "text")))
    }
}
/// The assistant's answer so far, and whether it finished.
pub fn answer() -> Option<(String, bool)> {
    let o = js_answer();
    if o.is_null() {
        None
    } else {
        Some((text(&o, "text"), at(&o, "done").is_truthy()))
    }
}
/// Play samples (44.1 kHz, −1 to 1) in a loop.
pub fn play(s: &[f32]) -> bool {
    js_play(&js_sys::Float32Array::from(s))
}
