# Lazy Sim

### [Open Lazy Sim in the browser](https://atselag.github.io/lazy-sim/)

There is nothing to install and no account to create. It works in Chrome, Edge and Firefox. The first time, it downloads about 18 MB.

A circuit simulator that runs entirely in the browser: you draw on a sheet, ngspice solves the circuit, and you see currents, voltages and waveforms on the drawing itself. It also runs C programs on microcontrollers connected to the circuit.

It is written in Rust and compiled to WebAssembly. The interface is HTML and CSS with [Leptos](https://github.com/leptos-rs/leptos) 0.8; the sheet is drawn on a 2D canvas with its own code. The engine is [ngspice](https://ngspice.sourceforge.io/), through the npm package `eecircuit-engine`. It does not need a server of its own: the result is a static web page.

## What it does

- **Drawing.** 154 parts: passives, semiconductors, integrated circuits, logic, sensors, outputs, control blocks and three-phase automation. Drag and drop, wires that go around parts, area selection, undo and custom blocks. It works with a mouse and on a phone, in portrait or landscape.
- **Simulation.** It runs again every time you change something. Knobs, switches and sensors can be moved while it runs. Current is animated along the wires, and their color follows the voltage.
- **12 instruments.** Oscilloscope, multimeter, Bode, spectrum and THD, logic analyzer, XY mode, value sweep, tolerances (Monte Carlo), DC sweep, truth table with Karnaugh map, circuit theory (nodes, Thévenin, superposition, phasors and power) and step response.
- **Microcontrollers.** 16, as bare chips, without a board: ATmega328P, ATmega2560, ATmega32, ATmega16, ATtiny85, PIC16F877A, PIC16F887, PIC16F628A, PIC18F4550, ESP32, ESP32-S3, ESP32-C3, ESP8266, STM32F103, STM32F411 and RP2040. Editor, serial port, timers, interrupts and 146 starter programs. You can go through them line by line, forward and backward, with the value of every variable and the circuit stopped at that moment. The MPU6050, BMP280 and DS1307 sensors answer over I²C, through their libraries or by reading registers.
- **Learn.** 8 lessons on the sheet that check every step, 15 basic ideas and an explanation of each part.
- **Examples.** 52 in 10 topics, from an LED to a register file. Each one explains what happens and suggests something to try.
- **Real parts.** 140 common diodes, LEDs and transistors, 13 op-amps and 8 regulators. You can load your own LTspice library or paste a `.model` or `.subckt`. Details in [docs/MODELS.md](docs/MODELS.md).
- **Windows and keyboard.** Panels can be resized, and the program editor can be floated, moved and enlarged. All shortcuts are shown in the menu and can be changed there.
- **Review.** It warns about loose wires, exceeded limits and program errors, with their line.
- **Files.** Projects in `.csim` (JSON with a version), links that open the complete circuit, and export to PNG, SVG, SPICE netlist and bill of materials. The interface is in English, Spanish, German, French, Russian and Chinese, with five themes.

## Limits

- Programs **are interpreted** from the C source. The machine code is not executed, so the time per instruction is approximate. The language is a subset of C and C++: [`crates/mcu/tests/student.rs`](crates/mcu/tests/student.rs) shows what runs and what gives an error with an explanation.
- Timers and interrupts work on AVR, PIC and ESP32. The STM32 chips only have pins and their registers. The ESP32 runs FreeRTOS tasks, but not queues or semaphores. There is no WiFi or Bluetooth.
- Integrated circuits are **behavioral** models, not transistor by transistor.
- Each digital part has its supply and its family (ideal, 74HC or 74HCT), and the review warns when an input stays between the guaranteed levels. The 74HC595 always switches its inputs at 1.6 V. There are no other families (LS, AHC, LVC), and gates do not draw supply current.
- There is no PCB design.
- Menus and panels are HTML, but the sheet is a `<canvas>`: a screen reader **cannot read the circuit**.
- It is only a web page. There is no desktop app or PWA.
- Saving to the account and the assistant depend on opening the page inside Claude. Elsewhere, projects stay in the browser.

## Build the web app

You need:

- Rust 1.88 or newer, with the WebAssembly target. That is the minimum for Leptos 0.8.23.
- `wasm-bindgen-cli` in **the same version** as `wasm-bindgen` in `Cargo.lock` (0.2.130 today).
- Node 18 or newer.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
(cd tools && npm i)
node tools/build.mjs
```

This produces two things:

- `dist/Lazy-Sim.html`: everything in one 18 MB file (12 of them are ngspice). It opens with a double click, without a server or internet. This is the one to give to someone.
- `dist/site/`: the page in separate files, to put on a server. This one has to be opened over HTTP:

```bash
python3 -m http.server 8000 -d dist/site
```

To update the public page, build and run `sh tools/pages.sh`: it pushes `dist/site/` to the `gh-pages` branch.

`node tools/build.mjs --debug` builds faster and skips `wasm-opt`. The variables `CARGO`, `CARGO_TARGET_DIR` and `WASM_BINDGEN` change which executables and which folder are used.

## Tests

```bash
(cd tools && npm i)     # the regression tests use ngspice in Node
cargo test --release
cargo test -p cs-web     # contrast of the themes
```

They run every example, each part on its own, circuits with a known answer, the models against their datasheets, the C interpreter and the editor without an interface.

## Command line

`cs-cli` uses the same core as the app. The argument is the name of an example or a `.csim` file.

```bash
cargo run --release -p cs-cli -- examples          # lists the examples
cargo run --release -p cs-cli -- run divider       # simulates and shows the measurements
cargo run --release -p cs-cli -- netlist divider   # SPICE netlist
cargo run --release -p cs-cli -- svg divider > divider.svg
cargo run --release -p cs-cli -- json divider      # the document
cargo run --release -p cs-cli -- deck mknob        # final netlist, with the program's pins
```

`run` and `deck` execute ngspice and need Node. `CS_LANG` chooses the language: `en`, `es`, `de`, `fr`, `ru` or `zh`.

## Repository map

| Path | Contents |
| --- | --- |
| `crates/core` | Document, parts, netlist, wires, review and math. No interface |
| `crates/mcu` | C interpreter and co-simulation with ngspice |
| `crates/editor` | State, actions, history, instruments and the `.csim` format. No interface |
| `crates/web` | Interface with Leptos, drawing on a 2D canvas and bridge to the browser |
| `crates/cli` | `cs-cli` and the regression tests |
| `web` | Page, styles, ngspice worker, bridge to the browser and license texts |
| `tools` | Build, ngspice in Node, datasheet tables and model calculation |
| `docs` | [Architecture](docs/ARCHITECTURE.md), [adding parts](docs/ADDING_PARTS.md), [models](docs/MODELS.md), [decisions](docs/DECISIONS.md) and [what is next](docs/ROADMAP.md) |

To contribute, start with [CONTRIBUTING.md](CONTRIBUTING.md).

## License

The code and the part models are GPL-3.0-or-later ([LICENSE](LICENSE)). The dependencies and the font keep their own licenses ([THIRD_PARTY.md](THIRD_PARTY.md), full texts in [web/licenses.txt](web/licenses.txt)).
