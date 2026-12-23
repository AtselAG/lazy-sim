# Models of real parts

Parts with a part number come from three places:

1. **Included:** 140 very common diodes, LEDs and transistors, with models calculated in this project.
2. **Yours:** the ones you import from a library file you already have.
3. **Integrated circuits:** op-amps and regulators with typical data, on top of behavioral models.

## Included parts

| Type | Count | Examples |
| --- | --- | --- |
| Diodes | 15 | 1N4148, 1N4001 to 1N4007, UF4007 |
| Schottky | 8 | 1N5817 to 1N5822, BAT54, BAT85 |
| Zener | 42 | 1N4728A to 1N4752A, BZX79-C2V7 to C24 |
| LED | 9 | Red, yellow, amber, green, blue, white and infrared |
| BJT | 31 | 2N2222A, 2N3904, 2N3906, BC547B, TIP31C, BD139, 2N3055 |
| MOSFET | 22 | 2N7000, BS170, IRF540N, IRLZ44N, AO3400A, IRF9540N |
| JFET | 13 | J201, 2N5457, 2N3819, J112, 2N5460 |

### Where they come from

`tools/data/*.csv` holds datasheet figures: forward drop at a given current, gain, RDS(on), capacitances, limits. `tools/derive_models.py` turns them into SPICE parameters with the equations of each device and writes `crates/core/data/real_parts.txt`. **No parameter comes from someone else's SPICE model.**

```bash
python3 tools/derive_models.py          # writes the file
python3 tools/derive_models.py --check  # checks that it is up to date
node tools/validate_models.mjs          # biases each model in ngspice
```

They are **typical** values, not guaranteed ones. If the datasheet only publishes a range, the cell says `100..300` and the geometric mean is used. If it only publishes a limit, the limit is used.

Of the 140 rows, 108 have `source`, with the document that was consulted, and `checked`, with the columns that were compared against it. The other columns, and the 32 rows without `source`, are typical values in common use that **were not checked** against a document. The text extracted from the PDF is what was consulted; if a number is critical for your design, look at it in the original.

### How they are calculated

| Part | From the datasheet | Gives |
| --- | --- | --- |
| Diode, Schottky | Two VF points | `IS`, `RS` (with an assumed `N`) |
| | Capacitance at one voltage; trr | `CJO`; `TT` |
| Zener | VZ, IZT and ZZT; one VF point | `BV`, `IBV`, `NBV`; `IS` |
| LED | One VF point | `IS`, `RS` (10% of VF/IF, assumed) |
| BJT | hFE and its drop at high current; VBE | `BF`, `IKF`; `IS`, `RB` |
| | VCE(sat); Cob and Cib; fT | `RC`; `CJC` and `CJE`; `TF` |
| MOSFET | VGS(th), gfs and RDS(on) | `VTO`, `KP`, `RD`, `RS` |
| | Ciss, Coss and Crss; VSD; trr | `CGS`, `CGDMIN`, `CJO`; `IS`; `TT` |
| JFET | VGS(off) with IDSS or rDS(on) | `VTO`, `BETA` |

What the datasheet does not give is assumed, and it is commented in the script: the Early voltage (100 V for NPN, 60 V for PNP), `BR`, the junction potential, the gate resistance and a breakdown 10% above the limit.

### What is tested

`crates/cli/tests/models.rs` reads the same tables and checks **all** the parts in ngspice, 278 points: VF and VZ with a 5% tolerance; ZZT, hFE, VCE(sat), RDS(on), IDSS and rDS(on) with 15%. Another test has each N-channel MOSFET switch a motor with three different diodes.

This checks that the model reproduces the points of the table, not that the table is correct. Complete curves, switching times, noise and temperature are not compared. There are no Darlingtons: they need a subcircuit.

### Adding a part

1. A row in the CSV of its type, with datasheet figures, its link in `source` and the checked columns in `checked`. Leave empty what you do not know.
2. `python3 tools/derive_models.py` and `cargo test --release -p cs-cli --test models`.

Do not copy numbers from someone else's `.model`, not even to adjust the result.

## Your own library

`real::import` reads the diodes and transistors from a file you already have, such as `standard.dio`, `standard.bjt`, `standard.mos` and `standard.jft` from your LTspice installation, or a manufacturer's `.lib`. In the app it is under **Real parts**. What you import is saved in the browser.

Entries split across several lines are joined, comments and parameters that ngspice does not know are removed, and the limits are taken (`Vceo`, `Icrating`, `Iave`, `Vpk`, `Vds`, `Ron`, `Qg`). `ako:` variants, level 1 to 3 MOSFETs, subcircuits and models with fewer than three known parameters are skipped. Models are not simulated one by one on import, so some may not converge.

An imported part replaces the included one of the same name. If you open a project that uses one that is not loaded, it is simulated with the ideal model and the review says so.

| Function | What it does |
| --- | --- |
| `import(text)` | Adds the parts and returns how many went in. The text must already be decoded; `web/host.js` takes care of LTspice's UTF-16 |
| `imported()` | The imported parts, as compact text for saving |
| `restore(text)` | Loads that text and replaces what was imported before |
| `forget()` | Removes everything imported |

Those models keep their owner's license. Use them yourself, but do not add them to the repository or publish them.

## Format

One part per line, five fields separated by `|`:

```text
1N4007|onsemi|d|is=1.743e-08 n=1.9 rs=0.05205 cjo=3.139e-11 vj=0.75 m=0.4 tt=4.933e-06 bv=1100 ibv=1e-05|I=1;V=1000
```

They are name, manufacturer, type, `.model` parameters and limits. The type is `d`, `schottky`, `zener`, `led`, `npn`, `pnp`, `nmos`, `pmos`, `njf` or `pjf`. The limits can be `I`, `V`, `Vce`, `Ic`, `Vds`, `Id`, `Ron` and `Qg`. MOSFETs use the VDMOS model of ngspice.

## Integrated circuits with typical data

They are written by hand in `crates/core/src/real.rs`. They feed behavioral models of this project (`crates/core/src/parts/ics.rs`).

- **`OPAMPS`** (13): LM741, LM358, LM324, TL072, TL082, NE5532, OP07, OP27, LF356, OPA2134, CA3140, MCP6002 and LMV358. Offset, noise and bias current are not modeled.
- **`REGS`** (8): LM7805, L7809, LM7812, L78L05, LM1117-3.3, AMS1117-3.3, LD1117V50 and MCP1700-3302E.
- **`CELLS`** (7): alkaline AA and AAA, 9 V, CR2032, 18650, NiMH AA and 12 V lead-acid.
