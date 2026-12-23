# Adding parts and other pieces

The example is a **photodiode**, which does not exist yet. The code was compiled and passed its test in version 5.0.0. Paths are relative to `crates/`.

## 1. Understand `Def`

A part is a `Def` value (`core/src/parts/mod.rs`): data and a few stateless functions.

| Field | What for |
| --- | --- |
| `pins`, `pn`, `bbox`, `lab` | Pins on the grid, names, box and place of the label |
| `params` | Editable values. The panel builds itself from them |
| `draw` | Drawing with a `Pen` (`core/src/pen.rs`). The same drawing serves the screen and SVG |
| `net` | SPICE lines |
| `info`, `scope` | Panel measurements and oscilloscope signals |
| `check` | Warnings of exceeded limits |
| `live` | Parameters that can be moved while it runs |
| `post` | Decodes waveforms after the run (LCD, servo) |

There are four starting points: `Def::two` (two pins at (-2,0) and (2,0)), `Def::multi` (free pins), `Def::chip` (box with named pins) and `Def::dip`.

## 2. Write the part

It goes in the file of its family. Here that is `core/src/parts/semis.rs`, because it reuses `tri`, the triangle of the diodes. Put it before `pub fn defs()`:

```rust
/// Photocurrent in amperes for a light level of 0 to 100 %.
fn photo_i(p: &Part, lux: f64) -> f64 { p.q("sens", 0.0) * lux.clamp(0.0, 100.0) / 100.0 }
fn photodiode() -> Def {
    Def::two("photodiode", "Fotodiodo", "Photodiode", "D")
        .bb([-2.0, -1.2, 2.0, 0.8])
        .num("sens", "Corriente con luz plena", "Current in full light", "A", "50u")
        .num("vmax", "Voltaje inverso máximo", "Reverse voltage rating", "V", "30")
        .par("lux", "Luz", "Light", PK::Range(0.0, 100.0), 50)
        .label(|p| format!("{:.0}%", p.n("lux")))
        .tags("fotodiodo luz light sensor")
        .with(|d| d.live = &["lux"])
        .draw(|g, _| {
            tri(g, Ink::None);
            g.line(&[0.5, -0.6, 0.5, 0.6]);
            for x in [-0.4f32, 0.1] { g.line(&[x, -1.15, x + 0.25, -0.85]); g.arrow(x + 0.32, -0.77, 1.0, 1.2, 0.24) }
        })
        .net(|c| {
            c.model(".model photod d(is=1e-11 n=1.1 rs=10 cjo=15p)");
            let p = c.p;
            let light = c.follow("lux", |x| photo_i(p, x));
            let (id, a, k) = (c.id.clone(), c.n[0].clone(), c.n[1].clone());
            c.l(format!("d_{id} {a} {k} photod"));
            c.l(format!("i_{id} {k} {a} {light}"));
        })
        .info(|p, a| {
            let mut r = rows_vip(p, a, false);
            r.insert(0, row("Fotocorriente", "Photocurrent", fmt(photo_i(p, p.n("lux")), "A")));
            r
        })
        .check(|p, a| {
            let (v, m) = (-a.peak_v(0, 1).1, p.n("vmax"));
            if m > 0.0 && v > m * 1.02 {
                vec![Fault { text: format!("{} {} ({} {})", t("recibe en inversa", "sees a reverse voltage of"), fmt(v, "V"), t("y su máximo es", "but its limit is"), fmt(m, "V")), hurt: true }]
            } else { vec![] }
        })
}
```

What you need to know about `net`:

- `c.id` is the identifier in lowercase and `c.n` are the nodes of the pins. **Every** name must carry the `id`, or two photodiodes will clash.
- Use `c.n[k]` as is. It already goes through the pin's ammeter, which is where `a.i(k)` and the current animation come from.
- `c.model(...)` stores the model only once even if there are ten identical parts.
- `c.follow("lux", ...)` gives `dc value`, or a PWL source if the control was moved. For resistances there is `c.res`; for contacts, `c.contact`.
- `p.q("r", min)` reads a positive number with a minimum. It avoids divisions by zero when someone types 0.
- If you need to read an internal node, call it `q_<id>`, `w_<id>`, `p_<id>` or `k_<id>`. Those are the only internal ones that `compile` saves.
- If the part references node `0` internally, set `d.gnd_ref = true`. If it is an ideal voltage source, fill in `d.vsrc` so that loops are detected.
- Smooth the jumps with `tanh` or with an RC. An ideal step is the typical cause of "timestep too small".

## 3. Measurements, signals and review

- `info` receives the part and an `At`: `a.v(k)` voltage, `a.i(k)` current entering the pin. `rows_vip` gives voltage, current and power.
- `scope` was not written because `Def::two` already offers voltage and current. For anything else, return `tr("Nombre", "Name", "V", Sig::V(k))`.
- `check` runs when the simulation ends. `hurt: true` means that the part would be damaged, and it is shown in red. `peak_v`, `peak_i`, `mean_i` and `mean_p` summarize the run.
- Every visible text goes in Spanish and English with `t("es", "en")`.

## 4. Register it and give it a tab

In `defs()` of `semis.rs`, add it at the end of the list:

```rust
thyristor("triac", "TRIAC", "TRIAC"), photodiode(),
```

In `tabs()` of `core/src/parts/mod.rs`, put it in a group. It can be in several:

```rust
g("Ambiente", "Environment", &["tmp36", "dht22", "ldr", "photodiode", "ntc", "soil", "gas"])
```

If it is missing from `defs()`, the tab skips it without a warning. If it is missing from `tabs()`, it only appears when searching. The `id` is saved in projects: do not change it later.

## 5. Test it

`every_part_is_valid_spice` (`cli/tests/regression.rs`) already takes it from the registry and checks that ngspice accepts it. What remains is checking that the number is correct. In that same file:

```rust
#[test] fn photodiode_current_follows_the_light() {
    let mut d = Doc { opts: Opts { win: "10m".into(), ..Default::default() }, ..Default::default() };
    // 5 V -> cathode, anode -> 10 k -> ground: reverse biased, so V(R) = photocurrent x R
    let v = examples::add(&mut d, examples::make("vdc", 4, 8, 1, &[("v", "5")]));
    let f = examples::add(&mut d, examples::make("photodiode", 10, 4, 2, &[("lux", "100")]));
    let r = examples::add(&mut d, examples::make("resistor", 16, 8, 1, &[("r", "10k")]));
    let g = examples::add(&mut d, examples::make("ground", 4, 12, 0, &[]));
    let pin = |d: &Doc, i: usize, k: usize| { let p = &d.comps[i]; parts::get(&p.ty).unwrap().pin(p, k) };
    for (a, b) in [((v, 0), (f, 1)), ((f, 0), (r, 0)), ((r, 1), (g, 0)), ((v, 1), (g, 0))] {
        let (a, b) = (pin(&d, a.0, a.1), pin(&d, b.0, b.1));
        wires::connect(&mut d, a, b, 0);
    }
    let volts = |o: cs_mcu::cosim::Outcome, d: &Doc, t: f64| { let x = o.res.expect("solves"); At::new(&x, &d.comps[r], t).unwrap().v(0) };
    let mut e = Engine::new();
    let full = volts(e.tran(&d), &d, 5e-3);
    assert!((full - 0.5).abs() < 0.01, "{full}");
    // the slider moves from 100 % to 20 % at 5 ms, while the simulation runs
    let id = d.comps[f].id.to_lowercase();
    let ev = HashMap::from([(format!("{id}.lux"), vec![(0.0, 100.0), (5e-3, 20.0)])]);
    let after = volts(e.solve(&d, Kind::Tran, None, ev, HashMap::new()), &d, 9e-3);
    assert!((after - 0.1).abs() < 0.01, "{after}");
    // too much reverse voltage must show up in the review
    d.comps[v].p.insert("v".into(), "60".into());
    assert!(e.tran(&d).issues.iter().any(|i| i.id == d.comps[f].id && i.level == cs_core::check::Level::Bad));
}
```

```bash
cargo test --release -p cs-cli photodiode
cargo test --release -p cs-cli every_part
```

Then check it in the app: rotated, flipped and on a dark background. Use the inks of `Ink` (`Line`, `Panel`, `Accent`, `Dim`) instead of fixed colors, so that it follows the theme.

If you add a part to a tab, also run `cargo fmt`.

## An example

It goes in `core/src/examples.rs`, or in `examples_control.rs`, `examples_theory.rs` or `examples_logic.rs` depending on the topic. The helper `B` places (`p`), connects (`w`), labels (`tie`) and finishes with `done(id, group, Spanish, English)`:

```rust
let mut b = B::new("5m");                       // time window; "" is automatic
b.p("vdc", 4, 8, 1, &[("v", "5")]);             // type, x, y, rotation, values
b.p("resistor", 9, 6, 0, &[("r", "1k")]);
b.w((4, 6), (7, 6));                            // wire between two points
v.push(b.done("mio", "analog", ("Nombre", "Qué observar"), ("Name", "What to look at")));
```

The groups are those of `TOPICS` in `editor/src/learn.rs`: `basic`, `ac`, `semis`, `power`, `digital`, `computer`, `mcu`, `io`, `control` and `auto`. `all_examples_solve` tests it by itself.

Its explanation goes in `editor/data/examples.txt`: `@id` and four lines, what happens and what to try, first in Spanish and then in English. The test `everything_is_explained` tells you if it is missing.

## A lesson

A row in `LESSONS` (`editor/src/learn.rs`): `id`, name, description, `from` with the example where it starts (empty for a blank sheet) and its steps. Each step is `step(what to do, what to point at, when it is done, why)`. The condition is a function of `App`, so it can look at values, the selection, the panels or the result of the simulation. The `id` is saved in the preferences and must not change.

## The explanation of a part or an idea

- Part: `@id` and two lines (Spanish and English) in `editor/data/parts.txt`. Several parts can share it: `@and,and3`.
- Idea: `@Título | Title` and four lines in `editor/data/ideas.txt`.

## A microcontroller

A chip is a row of data in `core/src/parts/micros/more.rs`, inside `defs()` (the first seven are in `micros.rs`):

1. A `Spec` with the pins per side: `("PB0 8", Io(8))`, `("VCC", Vcc)`, `("GND", Gnd)`, `("RST", Rst)` or `Nc`. The number in `Io` is the one the program uses, and it must be less than `PINS` (96, in `mcu/src/vm.rs`).
2. In the function that follows, the data of the `Chip`: `core`, voltages (`vnom`, `vmin`, `vmax`), consumption (`iq`), current per pin (`ipin`), `int_bits`, `adc`, `adc_map`, `pwm` or `pwm_all`, `i2c`, `mhz` and `sketches`.
3. Its `id` in the `micros` tab of `tabs()`. The tests `every_starter_program_runs` and `every_chip_drives_a_real_load` pick it up by themselves.

If it shares a core with an existing one (`avr`, `pic`, `esp32`, `esp8266`, `stm32`, `rp2040`), nothing else is needed. For a new core:

- A file in `mcu/src/prelude/` with the functions of its SDK, and its line in `Comp::build` (`mcu/src/comp.rs`). Without it, `avr.h` is used.
- Its macro in `core_macro` (`mcu/src/vm/regs.rs`).
- If it is programmed through registers, `ports` in the chip and their names in `mcu/src/vm/regs.rs`. What they do on their own goes in `mcu/src/vm/timers.rs`.

## A keyboard shortcut

Everything is in `editor/src/keys.rs`: a variant in `Act`, its row in `ACTS` (identifier, name in two languages and keys) and what it does in `App::run`. The shortcuts page and the help texts of the buttons come from there. The identifier is saved in the preferences, so it must not change.

## Functions and libraries for programs

From least to most work:

**In C.** If it can be written with functions that already exist, add it to a file in `mcu/src/prelude/`. `common.h` is loaded on all chips. `map`, `HAL_Delay` and `gpio_put` are made this way.

**Native function.** An entry in `builtins!` of `mcu/src/api.rs` (name, minimum and maximum number of arguments, return type) and its case in `Vm::api` (`mcu/src/vm.rs`). Use `self.tick` or `self.advance` so that it costs time.

**Class.** An example with `NewPing`, for the HC-SR04. In `mcu/src/objs.rs`:

```rust
pub const PING: Class = 17;                  // the next free one: its position in CLASSES
("NewPing", 2, 3, "(trig, echo, cm)")        // at the end of CLASSES
(PING, "ping", 0, 0, 'u'), (PING, "ping_cm", 0, 0, 'u'),   // in METHODS
```

In `mcu/src/vm.rs`, a variant of `Obj`, its constructor in `Vm::make` and its methods in `Vm::method2`:

```rust
Ping { trig: u16, echo: u16, max: f64 },     // in enum Obj

objs::PING => {                              // in make
    let (trig, echo) = (self.pin(&a[0])?, self.pin(&a[1])?);
    Obj::Ping { trig, echo, max: a.get(2).map_or(500.0, num) }
}

Obj::Ping { trig, echo, max } => {           // in method2
    self.set_mode(*trig, 1)?; self.set_mode(*echo, 0)?;
    self.wr(*trig, true)?; self.advance(10.0 * us)?; self.wr(*trig, false)?;
    let limit = Val::F(*max * 58.0 + 1000.0);
    let t = int(&self.api(B::pulseIn, vec![Val::I(*echo as i64), Val::I(1), limit])?);
    return Ok(Val::I(if m == "ping_cm" { t / 57 } else { t }));
}
```

The constant has to match the position in `CLASSES`; always add at the end. Global objects that already exist, such as `Serial`, go in `SINGLETONS`. Finish with a test in `mcu/tests/lang.rs`, similar to `libraries`.

A sensor that delivers data through a protocol uses `Def::bus`, which produces a `Dev` (`core/src/parts/mod.rs`). Look at `hcsr04` and `dht22` in `sensors.rs`.

## An instrument

In `editor/src/instruments.rs`:

1. A variant in `Kind` and a row in `KINDS` (name and what it is for).
2. A case in `App::figure` that returns a `Figure`. If data is missing, return a `Hint` that says what to do.
3. If it needs its own run: a `Tag` in `sim.rs`, a case in `try_measure` that queues it with `self.sim.add` and another in `instrument_result` that saves the result.

The math goes in `core/src/analysis.rs` or in its own module, with its test. `every_instrument_says_something_without_a_run` (`editor/tests/editor.rs`) checks step 2.

In `web/src/ui/dock.rs`, only a case in `controls` with its fields is missing. The helpers `choose` and `limit` make lists and text boxes. The chart or the table already appears by itself.

## A theme

A `Theme` entry in `all()` (`web/src/theme.rs`). The same colors go to the CSS, as variables, and to the canvas. It appears in Settings by itself.

```bash
cargo test -p cs-web
```

`text_is_readable` fails if a text falls below a contrast of 4.5:1, or a signal below 3:1.

## A menu page

1. A variant in `Section` and a row in `SECTIONS` (`editor/src/state.rs`; raise the size of the array).
2. In `web/src/ui/menu.rs`, a case in `icon` and another in `page` with its Leptos component. `blurb` is the short description, optional.

If the page changes something, the action goes in `cs-editor` and is called with `cx.act`. Before writing it, read the rule about not nesting `Cx` in [ARCHITECTURE.md](ARCHITECTURE.md#cx-read-and-change).

## An icon

A line in `paths` (`web/src/ui/icons.rs`): name and SVG path in a 20 by 20 box, without fill. A name that does not exist is left blank, without an error.

## A change in the file format

A new field with `#[serde(default)]` needs nothing else. If you change the name or the meaning of something that already exists, in `editor/src/file.rs`:

1. Raise `VERSION`.
2. In `upgrade`, add the step for files with a lower `from`: it receives the complete JSON and returns the corrected JSON. One step per version, in order.
3. Add a test with an old file written by hand, as in `files_go_out_and_come_back`.

The `.json` files from before version 5 do not go through `upgrade`. Neither does what is saved in the browser: the document and the projects are stored there without that header.

## A language

The texts are pairs, `t("es", "en")`. Other languages live in `crates/core/data/lang/<code>.tsv`: English, tab, translation, with `\n` for a line break. Missing text falls back to English. To add one:

1. A file there.
2. A variant in `Lang` and its row in `LANGS` (`crates/core/src/lang.rs`).

`python3 tools/i18n.py` says what is missing or unused.
