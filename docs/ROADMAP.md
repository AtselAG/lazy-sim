# Qué sigue

Ordenado por valor para quien usa el simulador. Dificultad: **baja** (una tarde, un archivo), **media** (varios archivos), **alta** (cambia el diseño). Las rutas son relativas a `crates/`, salvo `tools/`.

## Primero

1. **Sensores I2C con registros** (MPU6050, BMP280, DS1307). Hoy `Wire` solo confirma si hay un dispositivo: `requestFrom` regresa 0 y `read` regresa -1. *Se toca:* un `Dev` nuevo en `core/src/parts/mod.rs`, la pieza en `sensors.rs`, su paso por `ChipCtx` en `compile.rs` y el caso `Obj::Wire` en `mcu/src/vm.rs`. *Dificultad:* media.
2. **Colas, semáforos y avisos de FreeRTOS.** Las tareas del ESP32 ya corren (`mcu/src/vm/tasks.rs`), pero hoy se comunican solo con variables `volatile`. *Se toca:* `tasks.rs` y `mcu/src/api.rs`. *Dificultad:* media.
3. **Temporizadores del STM32.** Hoy tiene pines, `RCC` y `HAL_GPIO`; los `TIM`, el ADC y el UART del HAL dan un error que lo explica. En el PIC faltan captura y comparación, y ningún temporizador cuenta pulsos externos. *Se toca:* `mcu/src/vm/regs.rs` y `timers.rs`. *Dificultad:* alta.
4. **Descripción de la hoja para lectores de pantalla.** Menús y paneles son HTML; el circuito no se puede leer. Una lista de piezas, conexiones y mediciones puede salir de `Def::info`. *Se toca:* una función en `core` y `web/src/stage.rs`. *Dificultad:* media. Editar sin ver la hoja sería otro proyecto.

## Después

5. **Cotejar y ampliar las piezas reales.** Faltan por comparar con un documento las filas sin `source` en `tools/data/`, y no hay Darlington (TIP120) ni IGBT. *Se toca:* `tools/data/*.csv` y `tools/derive_models.py`. *Dificultad:* baja por pieza.
6. **Más componentes.** La [guía](AGREGAR_COMPONENTES.md) trae un fotodiodo completo. Otros candidatos: varistor, sensor Hall, INA219, 74HC165. *Dificultad:* baja.
7. **Familias lógicas y 3.3 V.** El umbral es fijo en 2.5 V y la salida en 5 V. *Se toca:* `lv` y `Net::gate` en `core/src/parts/mod.rs`, y `digital.rs`. *Dificultad:* media.
8. **Más del lenguaje.** `mcu/tests/student.rs` muestra lo que corre y lo que se rechaza. *Se toca:* `mcu/src/comp.rs` y `vm.rs`. *Dificultad:* depende de la función; las plantillas son lo más difícil.
9. **Un tercer idioma.** Pasos en la [guía](AGREGAR_COMPONENTES.md#un-idioma). *Dificultad:* media.

## Fuera a propósito

- **PCB.** Es otro programa: huellas, capas, reglas y ruteo. Lo razonable es exportar a KiCad. Hoy se exporta un netlist SPICE; faltaría un `.net` con huellas en `core/src/export.rs`. *Dificultad:* alta para PCB, media para el exportador.
- **WiFi y MQTT.** El tiempo del programa es virtual y se repite en cada pasada; una red real no se puede repetir. Se podría simular un broker dentro del documento, con mensajes fijados en el tiempo como los del puerto serie (`Input::rx`). *Dificultad:* alta.
- **Emular el chip con un `.hex`.** Daría temporización exacta, pero pide un emulador por arquitectura. Se decidió usar solo el intérprete.
- **App de escritorio y PWA.** La entrega es solo la página web. Con el trait `Host`, una versión nativa sería otra implementación más otra forma de mostrar el HTML. *Dificultad:* alta.

Los motivos completos están en [DECISIONES.md](DECISIONES.md).
