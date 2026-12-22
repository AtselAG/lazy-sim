//! The `.csim` file: JSON with a format name and a version, so old files keep opening.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use cs_core::doc::Doc;
use serde::{Deserialize, Serialize};

/// The old name of the program. It stays, so the files people already saved still open.
pub const FORMAT: &str = "circuit-sim";
/// Raise this when a change needs a step in [`upgrade`].
pub const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    name: String,
    doc: Doc,
}

#[derive(Debug, PartialEq)]
pub enum Fail {
    /// Not a circuit at all.
    Unknown,
    /// Written by a newer Lazy Sim.
    Newer(u32),
}

/// Contents of a `.csim` file.
pub fn write(name: &str, doc: &Doc) -> String {
    let f = File { format: FORMAT.into(), version: VERSION, name: name.into(), doc: doc.clone() };
    serde_json::to_string_pretty(&f).unwrap_or_default()
}

/// Read a `.csim` file, or the JSON that versions 1 to 4 exported. The name is None in those.
pub fn read(text: &str) -> Result<(Option<String>, Doc), Fail> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| Fail::Unknown)?;
    if v.get("format").and_then(|f| f.as_str()) == Some(FORMAT) {
        let ver = v.get("version").and_then(|n| n.as_u64()).unwrap_or(1) as u32;
        if ver > VERSION {
            return Err(Fail::Newer(ver));
        }
        let f: File = serde_json::from_value(upgrade(v, ver)).map_err(|_| Fail::Unknown)?;
        return Ok((Some(f.name), f.doc));
    }
    // before version 5: the bare document, or a project with the document inside
    let name = v.get("name").and_then(|n| n.as_str()).map(String::from);
    let inner = v.get("doc").cloned().unwrap_or(v);
    if !inner.get("comps").map_or(false, |c| c.is_array()) {
        return Err(Fail::Unknown);
    }
    serde_json::from_value(inner).map(|d| (name, d)).map_err(|_| Fail::Unknown)
}

/// Bring an older file up to [`VERSION`], one step at a time.
fn upgrade(v: serde_json::Value, _from: u32) -> serde_json::Value {
    v
}

/// Page that opens shared links.
pub const PAGE: &str = "https://atselag.github.io/lazy-sim/";

/// The circuit as text for a link: compressed, with every value written so a later version reads the same.
pub fn share(doc: &Doc) -> String {
    let s = serde_json::to_string(doc).unwrap_or_default();
    let z = miniz_oxide::deflate::compress_to_vec(s.as_bytes(), 9);
    format!("z{}", URL_SAFE_NO_PAD.encode(z))
}
pub fn link(doc: &Doc) -> String {
    format!("{PAGE}#c={}", share(doc))
}

/// The circuit of a link. Versions before 5.2 wrote it without compressing.
pub fn unshare(s: &str) -> Option<Doc> {
    if let Some(z) = s.strip_prefix('z') {
        let b = URL_SAFE_NO_PAD.decode(z).ok()?;
        let b = miniz_oxide::inflate::decompress_to_vec_with_limit(&b, 8 << 20).ok()?;
        return serde_json::from_slice(&b).ok();
    }
    let b = s.as_bytes();
    let (mut o, mut i) = (vec![], 0);
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            o.push(u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).ok()?, 16).ok()?);
            i += 3
        } else {
            o.push(b[i]);
            i += 1
        }
    }
    serde_json::from_slice(&o).ok()
}
