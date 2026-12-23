# Decisions

What was chosen, why, and what was ruled out. Unless they carry another date, they are from December 21, 2026. To change one, add a new entry that replaces it; do not delete the old one.

## 1. Interface with Leptos 0.8, client side only

**Decision.** Menus, panels and forms are HTML and CSS made with Leptos 0.8. There is no server-side rendering.

**Why.** It looks and behaves like a modern web page, and it works better on a phone. The browser takes care of text, focus and the keyboard.

**egui was ruled out**; a first prototype was made with it. It draws the whole interface on a canvas: a screen reader cannot read the panels, and every visual detail is painted by hand.

**A JavaScript framework was ruled out.** It would mean maintaining a border between two languages for every piece of data.

## 2. The sheet is drawn on a 2D canvas with its own code

**Decision.** The schematic is a 2D `<canvas>`. The rest of the interface stays outside it.

**Why.** Speed with the animated current: the sheet is repainted on every frame, with hundreds of moving dots. Parts are already drawn against a trait, `Pen`, so one new implementation is enough.

**SVG in the DOM was ruled out.** One node per stroke and per animated dot is a lot of work for the browser in large circuits. SVG remains as an export format.

**WebGL was ruled out.** It complicates text and lines, and the amount of drawing does not call for it.

**Cost.** The circuit is not readable by a screen reader. A separate text description is needed.

## 3. Five crates, with the editor separate from the interface

**Decision.** `core` (parts, netlist and analysis), `mcu` (interpreter and co-simulation), `editor` (state, actions, history and runs), `web` (Leptos, canvas and browser) and `cli`. `cs-editor` does not call the browser: it receives a `Host` trait.

**Why.** Each crate is tested on its own. History, selection and the run queue are tested without opening a page.

**Ruled out:** keeping the state inside the Leptos components. It is shorter at first, but it could only be tested in the browser.

## 4. ngspice as the only engine

**Decision.** All electrical analysis goes through ngspice.

**Why.** The results have a single source. Anyone can export the netlist and check them in another ngspice.

**An engine of our own was ruled out**, even as a fast mode. It would have to be validated against ngspice, and every difference explained.

**Cost.** It is about 12 MB of download, and every change repeats the whole run.

## 5. Microcontrollers with a C interpreter only

**Decision.** The source code is interpreted. `.hex` files are not loaded.

**Why.** No compiler is needed: you write the program and it runs. It can also point to the line of the error.

**Emulating the machine code was ruled out.** It needs an emulator per architecture, and people would have to compile elsewhere.

**Cost.** The time per instruction is approximate, and only what was programmed exists: no WiFi and no third-party binaries.

## 6. Our own code editor, in Rust

**Decision.** The program editor is part of the project.

**Why.** It shares the interpreter's list of functions for completion and marks errors with the same messages. It adds no third-party JavaScript and no different look.

**CodeMirror and Monaco were ruled out.** They have more features, but they add a JavaScript dependency, weight and a bridge to maintain.

**Cost.** Selection, undo, the phone keyboard and large text are up to us and have to be tested well.

## 7. `.csim` files: JSON with a version

**Decision.** A project is a `.csim`, JSON with a version number. It is also saved in the person's account.

**Why.** The files carry a version and can be read and compared in Git.

**A binary format was ruled out.** It takes less space, but a circuit weighs a few kilobytes and all of the above would be lost.

**Cost.** Every incompatible change needs its upgrade step. The `.json` files from before version 5 can still be opened.

## 8. Public repository, GPL-3.0-or-later code

**Decision.** The code lives in `AtselAG/lazy-sim`, public, under the GPL-3.0-or-later license.

**Why.** The GPL asks whoever distributes a modified version to share its code. Publishing the page distributes the WebAssembly, and with it comes the obligation to offer the source code: the page links to this repository from Help.

**MIT and Apache-2.0 were ruled out**, because they allow closed versions.

## 9. Delivered only as a web page

**Decision.** There is one page. There is no desktop app or PWA.

**Why.** It works on computers and phones without installing anything, and there is only one version to test and update.

**The desktop app was ruled out**, because it adds installers and signatures for each system. **The PWA was ruled out**, because it adds caching and updates in exchange for little.

**Cost.** The page cannot be opened without a connection.

## 10. Initial look: dark floating panels

**Decision.** Graphite and ice blue, clean, with floating panels that open on request. JetBrains Mono in the whole interface.

**Why.** The sheet is what matters, and it keeps almost the whole screen. Colored currents and voltages stand out on a dark background. A single monospaced font aligns values, code and tables.

**The fixed panels** of the prototype **were ruled out**, with parts, data and instruments always in view: they take up space even when they are not used.

**Cost.** Closed panels are harder to discover. The buttons that open each panel have to be clear, and a test measures the contrast of the texts in each theme.

## 11. Only our own models; each person loads other libraries

**Decision.** The app includes 140 common parts with models calculated from datasheet figures. Whoever wants more loads the file from their own LTspice installation or a manufacturer's `.lib`. That stays in their data, not in the repository.

**Why.** The files of the LTspice library say "All rights reserved". Publishing the page would have redistributed them inside the WebAssembly. A datasheet figure is a fact, and the model that comes from it is ours and can go under the GPL.

**Including thousands of models extracted** from public libraries **was ruled out**: being able to download a file does not give permission to redistribute it. **Having no real parts was ruled out**: the examples and the limit review need them.

**Cost.** Fewer parts are included, and they are approximations: they reproduce points of the datasheet, not the complete curve.

## 12. Logic levels per part, new parts are 74HC

*December 22, 2026.*

**Decision.** Every digital part has a supply (`vdd`) and a family: ideal, 74HC or 74HCT. A part picked from the panel is a 74HC at 5 V. One that comes in a file without those values is ideal at 5 V, which is how all of them worked before. `core/src/parts/levels.rs` owns the figures and is the only place where a pin's voltage becomes a 0 or a 1.

**Why.** Gates have no VCC pin, and adding one would change the position of their pins, which is part of the file format. Starting as 74HC makes the review say what a real one would: 3.3 V is not a guaranteed 1 at 5 V.

**How.** Parts keep their own scale of 0 to 5 V inside. When a pin does not match it, one source brings the input to that scale. At 5 V nothing is added, and the netlist of every older circuit is the same line by line.

**One supply for the whole sheet was ruled out** by the owner, who prefers it per part.

**Cost.** A circuit with many gates at 3.3 V has to be changed part by part. The 74HC595 takes its levels from its VCC pin, but its inputs still switch at 1.6 V: that value was already there, no reason for it was written down, and changing it could change saved circuits.

**Source.** 74HC04/74HCT04 and 74HC14/74HCT14 data sheets by Nexperia, at 25 °C.

## 13. Other languages as tables

*December 22, 2026.*

**Decision.** The code keeps writing each text in Spanish and English, `t("es", "en")`. The other languages are tables from the English text to theirs, `core/data/lang/*.tsv`, compiled into the app.

**Why.** Hundreds of calls stay as they were, a translator only opens one file, and a missing text comes out in English instead of failing. `tools/i18n.py` and a test say what is missing.

**Identifiers for each text were ruled out**: the code would stop saying what is on screen.

**Cost.** Changing an English text orphans its four translations. JetBrains Mono has no Chinese characters, so those use the system's font.
