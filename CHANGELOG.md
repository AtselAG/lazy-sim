# Cambios

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/). Las versiones siguen [SemVer](https://semver.org/lang/es/).

## [5.0.0] - 2026-12-21

Reescritura completa en Rust de la versión anterior, que estaba en JavaScript. ngspice sigue siendo el motor.

### Interfaz

- Hecha con Leptos (HTML y CSS), con la hoja en Canvas 2D. Paneles flotantes que se abren cuando los pides y cinco temas; Grafito es el inicial.
- Menú con 13 materias que reúnen ejemplos, instrumentos y piezas.
- Editor de programas propio, con colores y autocompletado.

### Componentes e instrumentos

- 142 componentes, 50 ejemplos y 12 instrumentos.
- Bloques de control: funciones de transferencia, integradores, controladores y su respuesta al escalón.
- Automatización: botones, contactor, relés de tiempo, lámparas piloto y piezas trifásicas.
- Lógica de tamaño medio: multiplexores, comparador, ALU, registros, RAM y ROM.
- Teoría de circuitos: nodos, Thévenin, superposición, fasores y potencia.
- Mapa de Karnaugh, forma mínima y circuito a partir de una expresión.

### Microcontroladores

- Siete chips que se co-simulan con el circuito y 62 programas de inicio.
- Temporizadores e interrupciones en AVR, PIC y ESP32; registros de pines en STM32; tareas de FreeRTOS en ESP32.

### Piezas reales y archivos

- 140 modelos propios, calculados a partir de hojas de datos.
- Puedes importar los diodos y transistores de tu librería de LTspice o de un fabricante.
- Formato `.csim`: JSON con versión.

### Compatibilidad

- Abre los `.json` de las versiones 1 a 4 y el circuito que tenías guardado en el navegador. El STM32F103 conserva sus posiciones de pines.
- Las preferencias empiezan de cero.

### Limitaciones conocidas

- Sin colas ni semáforos de FreeRTOS, temporizadores del STM32, captura y comparación del PIC, WiFi ni Bluetooth.
- `Wire` solo habla con las pantallas; no hay sensores I2C.
- El circuito no se puede leer con un lector de pantalla.
