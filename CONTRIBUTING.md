# Contribuir

## Preparar el entorno

Sigue «Compilar la app web» del [README](README.md). Para trabajar solo en el núcleo bastan Rust, Node y `npm i` dentro de `tools`.

Antes de un cambio grande, lee [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md) y [docs/DECISIONES.md](docs/DECISIONES.md). Si tu cambio contradice una decisión, primero se discute la decisión. Para piezas, librerías, instrumentos o temas, usa [docs/AGREGAR_COMPONENTES.md](docs/AGREGAR_COMPONENTES.md).

## Reglas del código

- Identificadores y comentarios en inglés. Textos visibles en español e inglés, con `t("es", "en")`.
- `cs-core`, `cs-mcu` y `cs-editor` no dependen de la interfaz ni del navegador. Lo que toque al navegador va en `cs-web`, detrás del trait `Host`.
- En `cs-web`, no llames a `cx` dentro de otro cierre de `cx` ([por qué](docs/ARQUITECTURA.md#cx-leer-y-cambiar)).
- El formato lo decide `cargo fmt`.
- Los `id` de componentes, los nombres de parámetros y las posiciones de pines son formato de archivo. Cambiarlos rompe proyectos guardados.
- Si agregas un campo al documento, ponle `#[serde(default)]`.
- Un error debe decir qué pasó y qué hacer, con el nombre de la pieza o la línea del programa.
- Comenta el porqué, no lo que ya dice el código.

## Pruebas

```bash
cargo fmt --check
cargo test --release
cargo test -p cs-web
node tools/build.mjs
```

- Pieza nueva: una prueba con un valor que puedas calcular a mano, en `crates/cli/tests/regression.rs`.
- Acción del editor (deshacer, mover, encolar corridas): `crates/editor/tests/editor.rs`, con su `Host` de prueba.
- Función o librería para programas: `crates/mcu/tests/lang.rs`; errores comunes de clase, `student.rs`; registros y temporizadores, `timers.rs`.
- Error corregido: una prueba que falle sin el arreglo.

De la interfaz solo se prueba el contraste de los temas. Revísalos en escritorio, en un teléfono o ventana angosta, solo con teclado y en el tema inicial oscuro.

## Enviar el cambio

El repositorio es `AtselAG/circuit-sim`: haz un fork y manda un pull request.

1. Una rama por tema, con commits que expliquen el motivo.
2. Actualiza `CHANGELOG.md` si quien usa la app lo va a notar.
3. En el pull request di qué cambia, cómo lo probaste y qué quedó fuera. Con captura si se ve.

## Datos y licencias

Tu código se publica bajo GPL-3.0-or-later. No agregues fuentes, imágenes ni código sin una licencia que permita redistribuirlos, y anótalos en `THIRD_PARTY.md` y `web/licenses.txt`.

Para agregar una pieza real, pon sus cifras en `tools/data/` y corre `python3 tools/derive_models.py`. No copies parámetros de un modelo SPICE ajeno, aunque sea público. Los pasos están en [docs/MODELOS.md](docs/MODELOS.md).
