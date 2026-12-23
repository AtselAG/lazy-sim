# What is next

Sorted by value for the people who use the simulator. Difficulty: **low** (one afternoon, one file), **medium** (several files), **high** (changes the design). Paths are relative to `crates/`, except `tools/`.

## First

1. **More I2C devices.** MPU6050, BMP280 and DS1307 already answer, but only through `Wire`: not through the TWI registers of the AVR or through `HAL_I2C`. *Touches:* a case in `register` (`mcu/src/vm/i2c.rs`), the part in `core/src/parts/sensors.rs` and its library in `mcu/src/prelude/i2c_libs.h`. *Difficulty:* low per device.
2. **FreeRTOS queues, semaphores and notifications.** ESP32 tasks already run (`mcu/src/vm/tasks.rs`), but today they communicate only through `volatile` variables. *Touches:* `tasks.rs` and `mcu/src/api.rs`. *Difficulty:* medium.
3. **STM32 timers.** Today it has pins, `RCC` and `HAL_GPIO`; the `TIM`s, the ADC and the UART of the HAL give an error that explains it. The PIC lacks capture and compare, and no timer counts external pulses. *Touches:* `mcu/src/vm/regs.rs` and `timers.rs`. *Difficulty:* high.
4. **A description of the sheet for screen readers.** Menus and panels are HTML; the circuit cannot be read. A list of parts, connections and measurements can come from `Def::info`. *Touches:* a function in `core` and `web/src/stage.rs`. *Difficulty:* medium. Editing without seeing the sheet would be another project.

## Later

5. **Check and extend the real parts.** The rows without `source` in `tools/data/` still have to be compared with a document, and there are no Darlingtons (TIP120) or IGBTs. *Touches:* `tools/data/*.csv` and `tools/derive_models.py`. *Difficulty:* low per part.
6. **More parts.** The [guide](ADDING_PARTS.md) has a complete photodiode. Other candidates: varistor, Hall sensor, INA219, 74HC165. *Difficulty:* low.
7. **Set the supply of several gates at once.** Each part has its own, so a sheet at 3.3 V means changing them one by one. *Touches:* `GroupPanel` in `web/src/ui/inspector.rs`. *Difficulty:* low.
8. **More of the language.** `mcu/tests/student.rs` shows what runs and what is rejected. *Touches:* `mcu/src/comp.rs` and `vm.rs`. *Difficulty:* depends on the feature; templates are the hardest.

## Left out on purpose

- **PCB.** It is another program: footprints, layers, rules and routing. The reasonable thing is to export to KiCad. Today a SPICE netlist is exported; a `.net` with footprints in `core/src/export.rs` is missing. *Difficulty:* high for PCB, medium for the exporter.
- **WiFi and MQTT.** Program time is virtual and repeats on every pass; a real network cannot be repeated. A broker could be simulated inside the document, with messages fixed in time like those of the serial port (`Input::rx`). *Difficulty:* high.
- **Emulating the chip with a `.hex`.** It would give exact timing, but it needs an emulator per architecture. The decision was to use only the interpreter.
- **Desktop app and PWA.** Only the web page is delivered. With the `Host` trait, a native version would be another implementation plus another way to show the HTML. *Difficulty:* high.

The full reasons are in [DECISIONS.md](DECISIONS.md).
