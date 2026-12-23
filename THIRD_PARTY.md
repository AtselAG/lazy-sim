# Third-party components

Lazy Sim's own code is GPL-3.0-or-later. This is what it uses from others, which keeps its own license. "Verified" says where the information came from.

| Component | Use | License | Verified |
| --- | --- | --- | --- |
| [ngspice](https://ngspice.sourceforge.io/) | Simulation engine, compiled to WebAssembly inside `eecircuit-engine` | Mostly 3-clause BSD; KLU and numparam, LGPL-2; other parts vary | Debian copyright files for ngspice 42 and 47. The npm package does not include that text |
| [eecircuit-engine](https://github.com/eelab-dev/EEcircuit-engine) 1.9.0 | Packages ngspice for JavaScript | MIT, © 2024 EElab.dev | The package's `LICENSE` |
| [Leptos](https://github.com/leptos-rs/leptos) 0.8.23 | Interface | MIT | The crate's `Cargo.toml` |
| [wasm-bindgen, js-sys, web-sys](https://github.com/wasm-bindgen/wasm-bindgen) | Bridge between Rust and JavaScript | MIT or Apache-2.0 | The crate's `Cargo.toml` |
| [serde, serde_json](https://github.com/serde-rs) | File format | MIT or Apache-2.0 | The crate's `Cargo.toml` |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide), [base64](https://github.com/marshallpierce/rust-base64) | Circuits inside a link | MIT, Zlib or Apache-2.0 | The crate's `Cargo.toml` |
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) 2.242 | Font, in `crates/web/assets/` | SIL Open Font License 1.1 | Its repository |
| [binaryen](https://github.com/WebAssembly/binaryen) | `wasm-opt`, only when building | Apache-2.0 | The package's `package.json` |

`web/licenses.txt` has the full texts for everything that ships with the page, including the indirect Rust dependencies. It has to be updated when `Cargo.lock`, `eecircuit-engine` or the font change.

For 29 crates that declare MIT but do not include their license file, Leptos among them, the standard MIT text was used with their authors.

## Part models

`crates/core/data/real_parts.txt` is original work: `tools/derive_models.py` calculates it from datasheet figures (`tools/data/`). It contains no SPICE models from manufacturers or from other libraries. The names of parts and manufacturers only identify the part; trademarks belong to their owners.

The library that each person loads keeps its own license and is not part of this project. See [docs/MODELS.md](docs/MODELS.md).

## When publishing the page

The page is a copy of Lazy Sim and of ngspice. Whoever receives it has a right to the notices in `licenses.txt` and to the corresponding source code: the page links to both from Help.
