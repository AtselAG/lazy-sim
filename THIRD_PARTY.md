# Componentes de terceros

El código propio de Lazy Sim es GPL-3.0-or-later. Esto es lo que usa de otros y conserva su licencia. «Verificado» dice de dónde salió el dato.

| Componente | Uso | Licencia | Verificado |
| --- | --- | --- | --- |
| [ngspice](https://ngspice.sourceforge.io/) | Motor de simulación, compilado a WebAssembly dentro de `eecircuit-engine` | BSD de 3 cláusulas en su mayoría; KLU y numparam, LGPL-2; otras partes varían | Fichas de copyright de Debian para ngspice 42 y 47. El paquete de npm no incluye ese texto |
| [eecircuit-engine](https://github.com/eelab-dev/EEcircuit-engine) 1.9.0 | Empaqueta ngspice para JavaScript | MIT, © 2024 EElab.dev | `LICENSE` del paquete |
| [Leptos](https://github.com/leptos-rs/leptos) 0.8.23 | Interfaz | MIT | `Cargo.toml` del crate |
| [wasm-bindgen, js-sys, web-sys](https://github.com/wasm-bindgen/wasm-bindgen) | Puente entre Rust y JavaScript | MIT o Apache-2.0 | `Cargo.toml` del crate |
| [serde, serde_json](https://github.com/serde-rs) | Formato de archivo | MIT o Apache-2.0 | `Cargo.toml` del crate |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide), [base64](https://github.com/marshallpierce/rust-base64) | Circuitos dentro de un link | MIT, Zlib o Apache-2.0 | `Cargo.toml` del crate |
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) 2.242 | Fuente, en `crates/web/assets/` | SIL Open Font License 1.1 | Su repositorio |
| [binaryen](https://github.com/WebAssembly/binaryen) | `wasm-opt`, solo al compilar | Apache-2.0 | `package.json` del paquete |

`web/licenses.txt` tiene los textos completos de todo lo que viaja con la página, incluidas las dependencias indirectas de Rust. Hay que actualizarlo cuando cambien `Cargo.lock`, `eecircuit-engine` o la fuente.

De 29 crates que declaran MIT pero no incluyen su archivo de licencia, entre ellos Leptos, se puso el texto estándar de la MIT con sus autores.

## Modelos de piezas

`crates/core/data/real_parts.txt` es trabajo propio: lo calcula `tools/derive_models.py` con cifras de hojas de datos (`tools/data/`). No contiene modelos SPICE de fabricantes ni de otras librerías. Los nombres de piezas y fabricantes solo identifican la pieza; las marcas son de sus dueños.

La librería que cada persona carga conserva su propia licencia y no forma parte de este proyecto. Ver [docs/MODELOS.md](docs/MODELOS.md).

## Al publicar la página

La página es una copia de Lazy Sim y de ngspice. Quien la reciba tiene derecho a los avisos de `licenses.txt` y al código fuente correspondiente: la página enlaza a los dos desde Ayuda.
