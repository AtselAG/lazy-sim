# Architecture

The central idea: the document (parts and wires) is the only source of truth. A netlist is generated from it, ngspice solves it, and the result is drawn on top of the same document. The interface does not calculate electronics, and the core does not know that a browser exists.

The reasons for each decision are in [DECISIONS.md](DECISIONS.md).

```mermaid
flowchart LR
  Doc["Doc<br/>parts and wires"] --> Compile["compile()<br/>netlist"]
  Compile --> Spice["ngspice<br/>worker or Node"]
  Spice --> Feed["Cosim::feed"]
  Feed -->|"the pins changed"| VM["cs-mcu<br/>runs the programs"]
  VM --> Compile
  Feed -->|"stable"| Res["Res<br/>waveforms"]
  Res --> UI["cs-web<br/>sheet, panels, instruments"]
  UI -->|"action"| Editor["cs-editor<br/>state and history"]
  Editor --> Doc
```

## Crates

| Crate | Depends on | What it does |
| --- | --- | --- |
| `cs-core` | serde | Document, part registry, netlist, wires, results, review, export |
| `cs-mcu` | `cs-core` | C interpreter and co-simulation loop |
| `cs-cli` | `cs-core`, `cs-mcu`, `cs-editor` | Command line and tests; talks to ngspice in a Node process |
| `cs-editor` | `cs-core`, `cs-mcu` | Editor state, actions, history and scheduling of runs |
| `cs-web` | `cs-editor` and the ones above, Leptos 0.8 | HTML and CSS interface, drawing on a 2D canvas and bridge to the browser |

Only `cs-web` touches the browser. `cs-editor` receives what it needs from outside (running a netlist, saving, knowing the time) through a `Host` trait. That way, undoing, selecting or moving a live control is tested with `cargo test` and a fake `Host` (`editor/tests/editor.rs`), without opening a page.

Where each thing goes:

- Is it electronics or circuit geometry? `cs-core`.
- Is it what happens when someone does something? `cs-editor`.
- Is it how it looks, or a browser API? `cs-web`.

## From the drawing to the result

1. **Document** (`core/src/doc.rs`). `Doc` holds parts (`Part`: type, position on the grid, rotation and parameters), wires (`Wire`), options, marked signals and custom parts. It is the same thing that is saved as JSON.
2. **Nodes** (`compile::nets_of`). A union-find joins the points connected by wires and the labels with the same name. Grounds are node `0`. If there is no ground, the negative side of a source is used and a warning is given.
3. **Netlist** (`compile::compile`). Each part writes its lines with its `net` function. The following is also added:
   - A 0 V source per pin (`va_<id>_<pin>`) that serves as an ammeter. Two-pin parts only have the one on the first pin.
   - A 1 TΩ resistor from each node to ground, so that nothing is left floating.
   - 1 mΩ in series when two voltage sources end up in parallel. The review reports it.
   - `.save` lines with only what the screen can show: node voltages, pin currents and the internal state of each part.
4. **ngspice** returns vectors (`res::Raw`). The netlist title carries a hash to recognize that the answer belongs to that run.
5. **Result** (`res::Res`). It relates vectors to pins and wires. `Res::finish` runs the decoders (`Def::post`): for example, the LCD and the servo are read from the voltages of their pins, not from the program's call.
6. **Use.** `At` gives the readings of a part at one instant. The drawing, the panel, the review and the assistant use it. The instruments ask for waveforms with `Res::trace`.

Real parts come from `real::db()`: the included ones plus those the person imports from their own library ([MODELS.md](MODELS.md)).

Each node gets 0.1 pF to ground (`cshunt`). Without it, MOSFETs that switch coils often fail to converge.

Digital parts work inside from 0 to 5 V. `parts/levels.rs` is the only place that knows the supply and the family: `levels::emit` brings each input pin to that scale before the part writes its lines, `Net::gate` gives the output at the supply, and `At::high` reads a pin. `Net::cell` is for nodes that never leave the part.

The time window comes from `opts.win` or, if that is empty, from `auto_window`: a few cycles of the slowest source, 5 RC time constants, 1 s with motors or 2 s with microcontrollers.

## Languages

`core/src/lang.rs` has the current language and `t("es", "en")`. English and Spanish are in the code; the rest are tables in `core/data/lang/`, from the English text to theirs. The whole interface is rebuilt when the language changes. `tools/i18n.py` says what each table is missing, and the test `nothing_is_left_untranslated` checks it.

## Co-simulation

The program and the circuit depend on each other. Instead of advancing both step by step, they take turns over the whole window (`mcu/src/cosim.rs`):

1. Each program runs in virtual time (`vm::run`). This gives one timeline per pin: `(instant, Drive)`, where `Drive` is high, low, input, pull-up, PWM, servo or tone.
2. `micros::chip_net` turns those lines into PWL sources with an output resistance. ngspice solves.
3. The program runs again, now reading the voltages of the previous solution.
4. If any pin changed, it repeats. If not, it is done. The limit is `MAX_PASS = 8`; if it does not settle, the review says so.

A program that does not read inputs and gets the expected supply is ready in one pass. `Cosim::power` checks in each solution when the chip starts, whether it shuts down and whether its reset is low.

### Why this converges: waveform relaxation

This is waveform relaxation, a known way to simulate two coupled systems with separate solvers. Each side solves the whole time window with the other side's waveforms held fixed, and they repeat until the waveforms stop changing.

- **The iteration is of the Gauss-Seidel type.** ngspice always gets the pin lines the programs have just produced, not those of the previous pass. In a Jacobi iteration both sides would use the previous pass, and it would usually take more passes.
- **Between chips it is Jacobi.** All the programs of a pass read the same ngspice solution, so what one chip writes reaches another one in the next pass. A chain of chips that answer each other needs about one pass per link.
- **The stopping test is exact.** Pin lines are lists of `(instant, Drive)`, so they are compared for equality, without a tolerance. The voltages are not compared: if the pins are the same, so is the netlist and therefore its solution.
- **Why it usually takes few passes.** A program only affects what comes after its reads. Once the lines agree up to an instant, the next pass reads the same values up to there and the agreement moves forward.
- **When it does not converge.** Fast feedback, such as a pin that reads its own output through a short RC, advances only one change per pass and can reach `MAX_PASS`. The result is still shown, with a warning that the end of the run may be off. Splitting the window into shorter ones would help, but it is not done today.

`Cosim` is a state machine without input or output: it returns `Step::Run(netlist)` and waits for the result in `feed`. That is why the same code works with the browser's worker and with the Node process.

The interpreter works in stages: `lex.rs` (tokens and preprocessor), `comp.rs` (typed tree), `vm.rs` (execution, pins and time). `vm/` has the registers by name (`regs.rs`), the timers and interrupts (`timers.rs`) and the FreeRTOS tasks (`tasks.rs`). The timers do not advance step by step: what happened since the last time is calculated, and also when to look again. `api.rs` lists the functions, `objs.rs` the libraries, and `prelude/` what can be written in C.

## Live controls

Moving a control while it runs does not restart time. The parameters listed in `Def::live` are saved as events (`parts::Events`): `rv1.pos` went from 50 to 80 at t = 0.4 s. The whole run is solved again with that change written as a PWL source. Since the past is the same, only the future changes on screen. `Net::res`, `Net::contact` and `Net::follow` do that translation for each part.

Any other change clears the events and repeats the simulation. The playback cursor keeps its place if it fits in the new run.

`editor/src/sim.rs` decides all this. On reaching the end, circuits with a program or with moved controls double the window, up to 10 times the base and as long as the run takes less than 1.4 s. The others start over.

## Wires

- Everything lives on an integer grid. A `Wire` is a straight segment between two points.
- `compile::normalize` cuts the segments where a pin or another end touches them. `wires::merge` joins the straight segments that no longer need a cut.
- A **wire** is the chain of segments between two nodes: pins, loose ends or junctions of three or more (`wires::cable`). That is what gets selected and deleted.
- Routing is A* on the grid (`route.rs`). Stepping on another part's pin or lying on top of another wire is forbidden; turning, crossing and passing over a part have a cost. If there is no path, it uses an L.
- When parts are moved, `wires::reattach` routes the wires that leave the group again.

**Current in each wire.** SPICE only knows nodes, not wires. `compile::wire_currents` takes each island of wires, treats each segment as a resistance proportional to its length and solves Kirchhoff. The result is a set of coefficients: the current in the wire is a sum of pin currents. They are calculated once and serve for all instants. In a closed loop of wire, the split depends on that assumption; in a tree it is exact. Islands with more than 600 free points are skipped.

## The editor: `cs-editor`

| Module | What it contains |
| --- | --- |
| `state` | `App`: open circuit, history, selection, projects and the actions on them. `commit` closes a change, saves it for undo and asks for a simulation |
| `pointer` | What pressing, dragging or tapping the sheet means |
| `sim` | When to run ngspice and what to do with the answer (`App::drive`) |
| `instruments` | The instruments, their analyses and what each one shows |
| `study` | Circuit theory, step response and logic minimization. The math is in `cs-core` (`theory`, `control`, `boolean`) |
| `learn` | Lessons that check every step, and the explanations of parts, examples and ideas (texts in `editor/data/`) |
| `file` | `.csim` format and shared links |
| `code` | Colors, indentation and autocomplete of the program editor |
| `host` | The `Host` trait: time, storage, engine and account |
| `view` | Position and zoom of the sheet |

**`Figure` is the contract between instruments and interface.** `App::figure` returns a `Hint` (what is missing to measure), a `Chart` (curves, units and axes) or a `Table` (a table, with phasors or a Karnaugh map if applicable). `cs-web` draws any `Figure` without knowing which instrument it came from.

## The interface: `cs-web`

| Module | What it contains |
| --- | --- |
| `cx` | How the panels read and change the editor |
| `stage` | The canvas of the sheet, pointer, keyboard and frame loop |
| `paint` | Drawing of the sheet; implements `Pen` on a 2D canvas |
| `plot` | Drawing of any `Chart`, and the phasors |
| `symbol` | Symbols and thumbnails in SVG |
| `theme` | Themes, for CSS and for the canvas |
| `browser` | `Host` for the browser, on top of `web/host.js` |
| `ui/` | Panels: `shell` (bars), `parts`, `inspector`, `dock` (instruments), `code`, `menu`, `real`, `icons` |

### `Cx`: read and change

There is a single `App`, kept in `Cx`.

| Method | What for |
| --- | --- |
| `see` | Read and follow every change of the circuit or the panels |
| `live` | Like `see`, and also about 15 times per second while it runs |
| `peek` | Read once, without following changes |
| `act` | Change something and notify the panels |
| `quiet` | Change something the panels do not show, such as the view. It notifies only if the editor asks for it with `App::rev` |

**Do not nest them.** Inside those closures, use only the `App` you are given. Calling `cx` again in there finds it busy and the app stops. Read first, keep the value and then act.

Use `live` only where the number changes with time. Everything else goes with `see`.

### A frame

`stage::frame` runs on every browser frame:

1. It updates the time, receives opened files and calls `App::drive`, which collects answers from ngspice, sends the next run and advances the playback.
2. If something is running, it raises `tick` about 15 times per second for the readers of `live`.
3. If the size changed or a panel covered the circuit, it repositions it.
4. It repaints the sheet if there were changes or if current is moving. At rest it does not draw.

### The drawing of a part

Each part is painted with the `draw` function of its `Def`, which receives a `Pen` (`core/src/pen.rs`). There are three implementations: the canvas (`paint.rs`), the symbols of the panels (`symbol.rs`) and the exported SVG (`core/src/export.rs`). A part is drawn once and appears everywhere.

## The web side

- `web/engine-worker.js` runs ngspice in a worker, so the interface does not freeze. It receives `{id, deck}` and returns columns of `f64`.
- `web/host.js` gathers what is needed from the browser: worker, storage, files, audio and clipboard. If a run takes more than 30 s, it kills the worker and starts another. `browser.rs` is the only one that calls it.
- `tools/build.mjs` puts the WebAssembly in base64 inside the JavaScript, so as not to depend on the server's MIME types.
- One run is sent at a time: first the live simulation and then the queue of analyses.

## Files

A `.csim` is JSON with `format`, `version`, `name` and `doc` (`editor/src/file.rs`). The `.json` files of versions 1 to 4, which had no version, can still be opened. A file from a newer version is rejected with a message.

## Why these technologies

The detail and the alternatives are in [DECISIONS.md](DECISIONS.md). In short:

- **ngspice, in C.** It is a mature engine. Rewriting it would give something worse; the project generates netlists and reads results.
- **Rust.** The same core runs in the browser and in the tests.
- **Leptos with HTML and CSS.** The browser already handles text, focus, selection, the phone keyboard and accessibility.
- **2D canvas for the sheet.** It is repainted whole on every frame, with hundreds of moving current dots.
- **Interpreting C.** A single interpreter covers sixteen micros and can explain errors with their line. In exchange, it is not suitable for testing fine timing.

## Step by step

The program does not stop: it is recorded. `Cosim` keeps what each chip received in the last pass (`Outcome::asks`). On entering step by step, `editor/src/debug.rs` runs that program again with `Input::trace`, and `mcu/src/vm/trace.rs` notes each line with its time and the variables that changed. Moving means changing the index in that list, so going back costs the same as going forward, and the sheet only has to show the time of that line. Recording does not change the result (`mcu/tests/trace.rs` checks it) and keeps up to 30,000 lines; if it fills up, it continues from where it left off.
