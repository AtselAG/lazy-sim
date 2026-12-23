# Contributing

## Set up the environment

Follow "Build the web app" in the [README](README.md). To work only on the core, Rust, Node and `npm i` inside `tools` are enough.

Before a large change, read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/DECISIONS.md](docs/DECISIONS.md). If your change contradicts a decision, the decision is discussed first. For parts, libraries, instruments or themes, use [docs/ADDING_PARTS.md](docs/ADDING_PARTS.md).

## Code rules

- Identifiers and comments in English. Visible texts in Spanish and English, with `t("es", "en")`.
- `cs-core`, `cs-mcu` and `cs-editor` do not depend on the interface or the browser. Anything that touches the browser goes in `cs-web`, behind the `Host` trait.
- In `cs-web`, do not call `cx` inside another `cx` closure ([why](docs/ARCHITECTURE.md#cx-read-and-change)).
- `cargo fmt` decides the formatting.
- Part `id`s, parameter names and pin positions are file format. Changing them breaks saved projects.
- If you add a field to the document, give it `#[serde(default)]`.
- An error must say what happened and what to do, with the name of the part or the line of the program.
- Comment the why, not what the code already says.

## Tests

```bash
cargo fmt --check
cargo test --release
cargo test -p cs-web
node tools/build.mjs
(cd tests/ui && npm ci && npx playwright install chromium && npm test)
```

- New part: a test with a value you can work out by hand, in `crates/cli/tests/regression.rs`.
- Editor action (undo, move, queue runs): `crates/editor/tests/editor.rs`, with its test `Host`.
- Function or library for programs: `crates/mcu/tests/lang.rs`; common classroom mistakes, `student.rs`; registers and timers, `timers.rs`.
- What a person does on the page (place, wire, simulate, undo, edit a program, save and open): `tests/ui`, on a desktop and on a phone upright and sideways ([how](tests/ui/README.md)).
- Fixed bug: a test that fails without the fix.

The rest of the interface has no tests besides the contrast of the themes. Check your changes on a desktop, on a phone or in a narrow window, with the keyboard only and in the initial dark theme.

## Send the change

The repository is `AtselAG/lazy-sim`: fork it and send a pull request.

1. One branch per topic, with commits that explain the reason.
2. Update `CHANGELOG.md` if people who use the app will notice the change.
3. In the pull request, say what changes, how you tested it and what was left out. Add a screenshot if it is visible.

## Data and licenses

Your code is published under GPL-3.0-or-later. Do not add fonts, images or code without a license that allows redistribution, and list them in `THIRD_PARTY.md` and `web/licenses.txt`.

To add a real part, put its figures in `tools/data/` and run `python3 tools/derive_models.py`. Do not copy parameters from someone else's SPICE model, even if it is public. The steps are in [docs/MODELS.md](docs/MODELS.md).
