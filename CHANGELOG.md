# Changelog

Format based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow [SemVer](https://semver.org/).

## [5.4.0] - 2026-12-22

- The interface is also in German, French, Russian and Chinese. The first visit uses the browser's language.
- Digital parts have a supply and a family: ideal, 74HC or 74HCT. The review warns when a voltage is not a guaranteed 0 or 1, or is above the supply.
- Fixed: a flip-flop with signals of 3.1 V or less did not change, and a 74HC595 at 3.3 V gave 5 V.
- The repository is in English.

## [5.3.0] - 2026-12-22

- Learn section: 8 lessons on the sheet that check every step, and 14 basic ideas explained.
- Each part explains what it does, and each example says what happens and what to try.
- School subjects were removed: the 52 examples are now sorted into 10 topics, with a search box.
- New layout for phones in landscape.
- Pinching zooms the whole page. In Settings you can choose to zoom only the circuit, and on a phone there are buttons to zoom it.

## [5.2.0] - 2026-12-22

- Programs step by step, in both directions, with variables and marks on the lines.
- Serial console below the code, find and replace, and font size.
- MPU6050 and BMP280 sensors and DS1307 clock over I²C.
- ATmega32 and ATmega16.
- Right-click menu on parts, wires and the sheet.
- Links that open the complete circuit.
- Short tour the first time.

## [5.1.0] - 2026-12-22

- It is now called Lazy Sim. There is a public page and a single-file version.
- Seven more micros: ATmega2560, PIC16F887, PIC16F628A, PIC18F4550, ESP32-S3, ESP32-C3 and STM32F411. The PICs run at the clock that the program declares in `_XTAL_FREQ`.
- Panels can be resized. The program window can be floated, moved, enlarged and docked again.
- Keyboard shortcuts in the menu, with keys that can be changed.
- Program errors appear below the editor and wait until you stop typing, so the text no longer moves.
- ngspice starts in Firefox 102 or newer and in isolated frames.
- The chart and the brightness of the LEDs keep the same time as the sheet.

## [5.0.0] - 2026-12-21

Complete rewrite in Rust of the previous version, which was in JavaScript. ngspice is still the engine.

### Interface

- Made with Leptos (HTML and CSS), with the sheet on a 2D canvas. Floating panels that open when you ask for them and five themes; Graphite is the initial one.
- Menu with 13 school subjects that gather examples, instruments and parts.
- Its own program editor, with colors and autocomplete.

### Parts and instruments

- 142 parts, 50 examples and 12 instruments.
- Control blocks: transfer functions, integrators, controllers and their step response.
- Automation: push buttons, contactor, timing relays, pilot lamps and three-phase parts.
- Medium-scale logic: multiplexers, comparator, ALU, registers, RAM and ROM.
- Circuit theory: nodes, Thévenin, superposition, phasors and power.
- Karnaugh map, minimal form and circuit from an expression.

### Microcontrollers

- Seven chips that are co-simulated with the circuit and 62 starter programs.
- Timers and interrupts on AVR, PIC and ESP32; pin registers on STM32; FreeRTOS tasks on ESP32.

### Real parts and files

- 140 original models, calculated from datasheets.
- You can import the diodes and transistors from your LTspice library or from a manufacturer.
- `.csim` format: JSON with a version.

### Compatibility

- Opens the `.json` files of versions 1 to 4 and the circuit you had saved in the browser. The STM32F103 keeps its pin positions.
- Preferences start from scratch.

### Known limitations

- No FreeRTOS queues or semaphores, STM32 timers, PIC capture and compare, WiFi or Bluetooth.
- `Wire` only talks to the displays; there are no I2C sensors.
- The circuit cannot be read with a screen reader.
