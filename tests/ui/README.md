# Interface tests

They use the page as a person would, in Chromium, with a desktop window and with a phone upright and sideways.

```bash
node tools/build.mjs        # from the root of the repository
cd tests/ui
npm ci
npx playwright install chromium
npm test                    # everything
npm test -- --project=phone-portrait program.spec.ts
npm run check               # types
```

| File | What it covers |
| --- | --- |
| `place.spec.ts` | Dragging a part from the panel, choosing it and then its place, moving, turning, putting it in series on a cable, zoom with the wheel |
| `wire.spec.ts` | Joining pins by dragging and with the tool, selecting and deleting a cable |
| `simulate.spec.ts` | A circuit drawn by hand, pause and choosing a moment, a switch, a knob turned while it runs |
| `undo.spec.ts` | Buttons and shortcuts, what a new change drops, values typed in the details |
| `program.spec.ts` | Running a new program, the line with the error, the cursor while typing, suggestions, find and replace, step by step, undo from the sheet |
| `files.spec.ts` | Reload, projects, `Ctrl S`, `.csim` files, shared links, the single HTML file |

## Any interface has to pass them

The tests don't know which framework draws the page. `app.ts` finds controls by their role and visible name, and reads the circuit from what the page saves in the browser. They rely only on what has to stay the same: those names, the format of saved circuits, the keys of the browser storage and `canvas#sheet`. The program editor can be a text box or an editable page, as in CodeMirror.

`LAZY_SIM_DIST` chooses which build to test: a folder with `site/` and `Lazy-Sim.html`. `LAZY_SIM_CHANNEL=chrome` uses the Chrome already installed.

## Points on the sheet

The sheet is a drawing, so it has no elements to look for. `App.locate` puts two resistors, reads where they were saved, undoes them and then finds two pins exactly, because the mouse pointer turns into a cross over a pin. After that, `App.at(x, y)` gives the point of the page for a point of the grid.

An error in the browser's console makes a test fail even if everything looks right.
