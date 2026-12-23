# Lazy Sim

### [Abrir Lazy Sim en el navegador](https://atselag.github.io/lazy-sim/)

No hay que instalar nada ni crear una cuenta. Funciona en Chrome, Edge y Firefox. La primera vez descarga unos 18 MB.

Simulador de circuitos que corre completo en el navegador: dibujas en una hoja, ngspice resuelve el circuito y ves corrientes, voltajes y formas de onda sobre el mismo dibujo. También corre programas en C de microcontroladores conectados al circuito.

Está escrito en Rust y compilado a WebAssembly. La interfaz es HTML y CSS con [Leptos](https://github.com/leptos-rs/leptos) 0.8; la hoja se dibuja en un Canvas 2D con código propio. El motor es [ngspice](https://ngspice.sourceforge.io/), a través del paquete de npm `eecircuit-engine`. No necesita servidor propio: el resultado es una página web estática.

## Qué hace

- **Dibujo.** 154 componentes: pasivos, semiconductores, integrados, lógica, sensores, salidas, bloques de control y automatización trifásica. Arrastrar y soltar, cables que rodean las piezas, selección por área, deshacer y bloques propios. Funciona con mouse y en el celular, vertical u horizontal.
- **Simulación.** Se repite cada vez que cambias algo. Perillas, interruptores y sensores se mueven mientras corre. La corriente se anima sobre los cables y su color sigue al voltaje.
- **12 instrumentos.** Osciloscopio, multímetro, Bode, espectro y THD, analizador lógico, modo XY, barrido de un valor, tolerancias (Monte Carlo), barrido DC, tabla de verdad con mapa de Karnaugh, teoría de circuitos (nodos, Thévenin, superposición, fasores y potencia) y respuesta al escalón.
- **Microcontroladores.** 16, como chip solo, sin placa: ATmega328P, ATmega2560, ATmega32, ATmega16, ATtiny85, PIC16F877A, PIC16F887, PIC16F628A, PIC18F4550, ESP32, ESP32-S3, ESP32-C3, ESP8266, STM32F103, STM32F411 y RP2040. Editor, puerto serie, temporizadores, interrupciones y 146 programas de inicio. Se recorren línea por línea, hacia adelante y hacia atrás, con el valor de cada variable y el circuito detenido en ese momento. Los sensores MPU6050, BMP280 y DS1307 contestan por I²C con sus librerías o leyendo registros.
- **Aprender.** 8 lecciones sobre la hoja que revisan cada paso, 14 ideas básicas y una explicación de cada pieza.
- **Ejemplos.** 52 en 10 temas, de un LED a un banco de registros. Cada uno explica qué pasa y propone algo para probar.
- **Piezas reales.** 140 diodos, LEDs y transistores comunes, 13 op-amps y 8 reguladores. Puedes cargar tu propia librería de LTspice o pegar un `.model` o `.subckt`. Detalles en [docs/MODELOS.md](docs/MODELOS.md).
- **Ventanas y teclado.** Los paneles cambian de tamaño y el editor de programas se puede soltar, mover y agrandar. Todos los atajos se ven y se cambian en el menú.
- **Revisión.** Avisa de cables sueltos, límites excedidos y errores del programa con su línea.
- **Archivos.** Proyectos en `.csim` (JSON con versión), links que abren el circuito completo, y exportación a PNG, SVG, netlist SPICE y lista de materiales. Interfaz en español e inglés, con cinco temas.

## Hasta dónde llega

- Los programas **se interpretan** a partir del código en C. No se ejecuta el código máquina, así que el tiempo por instrucción es aproximado. El lenguaje es un subconjunto de C y C++: [`crates/mcu/tests/student.rs`](crates/mcu/tests/student.rs) muestra lo que corre y lo que da un error explicado.
- Los temporizadores y las interrupciones funcionan en AVR, PIC y ESP32. En los STM32 solo hay pines y sus registros. El ESP32 corre tareas de FreeRTOS, pero no colas ni semáforos. No hay WiFi ni Bluetooth.
- Los integrados son modelos **de comportamiento**, no transistor por transistor.
- La lógica usa 0 y 5 V con umbral en 2.5 V. No distingue familias (HC, HCT, LS).
- No hay diseño de PCB.
- Menús y paneles son HTML, pero la hoja es un `<canvas>`: un lector de pantalla **no puede leer el circuito**.
- Es solo página web. No hay app de escritorio ni PWA.
- El guardado en la cuenta y el asistente dependen de abrir la página dentro de Claude. Fuera de ahí, los proyectos se quedan en el navegador.

## Compilar la app web

Necesitas:

- Rust 1.88 o más nuevo, con el target de WebAssembly. Es el mínimo de Leptos 0.8.23.
- `wasm-bindgen-cli` en **la misma versión** que `wasm-bindgen` en `Cargo.lock` (hoy 0.2.130).
- Node 18 o más nuevo.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
(cd tools && npm i)
node tools/build.mjs
```

Salen dos cosas:

- `dist/Lazy-Sim.html`: todo en un archivo de 18 MB (12 son ngspice). Se abre con doble clic, sin servidor ni internet. Es el que conviene pasarle a alguien.
- `dist/site/`: la página en partes, para ponerla en un servidor. Esta sí se abre por HTTP:

```bash
python3 -m http.server 8000 -d dist/site
```

Para actualizar la página pública, compila y corre `sh tools/pages.sh`: sube `dist/site/` a la rama `gh-pages`.

`node tools/build.mjs --debug` compila más rápido y se salta `wasm-opt`. Las variables `CARGO`, `CARGO_TARGET_DIR` y `WASM_BINDGEN` cambian qué ejecutables y qué carpeta se usan.

## Pruebas

```bash
(cd tools && npm i)     # las pruebas de regresión usan ngspice en Node
cargo test --release
cargo test -p cs-web     # contraste de los temas
```

Corren todos los ejemplos, cada componente por separado, circuitos con respuesta conocida, los modelos contra su hoja de datos, el intérprete de C y el editor sin interfaz.

## Línea de comandos

`cs-cli` usa el mismo núcleo que la app. El argumento es el nombre de un ejemplo o un archivo `.csim`.

```bash
cargo run --release -p cs-cli -- examples          # lista los ejemplos
cargo run --release -p cs-cli -- run divider       # simula y muestra las mediciones
cargo run --release -p cs-cli -- netlist divider   # netlist SPICE
cargo run --release -p cs-cli -- svg divider > divider.svg
cargo run --release -p cs-cli -- json divider      # el documento
cargo run --release -p cs-cli -- deck mknob        # netlist final, ya con los pines del programa
```

`run` y `deck` ejecutan ngspice y necesitan Node. Con `CS_LANG=en` responde en inglés.

## Mapa del repositorio

| Ruta | Contenido |
| --- | --- |
| `crates/core` | Documento, componentes, netlist, cables, revisión y matemáticas. Sin interfaz |
| `crates/mcu` | Intérprete de C y co-simulación con ngspice |
| `crates/editor` | Estado, acciones, historial, instrumentos y formato `.csim`. Sin interfaz |
| `crates/web` | Interfaz con Leptos, dibujo en Canvas 2D y puente con el navegador |
| `crates/cli` | `cs-cli` y las pruebas de regresión |
| `web` | Página, estilos, worker de ngspice, puente con el navegador y textos de licencias |
| `tools` | Compilación, ngspice en Node, tablas de hojas de datos y cálculo de modelos |
| `docs` | [Arquitectura](docs/ARQUITECTURA.md), [agregar componentes](docs/AGREGAR_COMPONENTES.md), [modelos](docs/MODELOS.md), [decisiones](docs/DECISIONES.md) y [qué sigue](docs/ROADMAP.md) |

Para contribuir, empieza por [CONTRIBUTING.md](CONTRIBUTING.md).

## Licencia

El código y los modelos de piezas son GPL-3.0-or-later ([LICENSE](LICENSE)). Las dependencias y la fuente conservan su licencia ([THIRD_PARTY.md](THIRD_PARTY.md), textos completos en [web/licenses.txt](web/licenses.txt)).
