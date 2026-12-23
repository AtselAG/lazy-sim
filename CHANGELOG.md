# Cambios

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/). Las versiones siguen [SemVer](https://semver.org/lang/es/).

## [5.3.0] - 2026-12-22

- Sección Aprender: 8 lecciones sobre la hoja que revisan cada paso, y 14 ideas básicas explicadas.
- Cada pieza explica qué hace, y cada ejemplo dice qué pasa y qué probar.
- Las materias se quitaron: los 52 ejemplos ahora se ordenan en 10 temas, con buscador.
- Distribución nueva para el celular horizontal.
- Pellizcar acerca toda la página. En Ajustes se puede elegir que acerque solo el circuito, y en el celular hay botones para acercarlo.

## [5.2.0] - 2026-12-22

- Programas paso a paso, en las dos direcciones, con variables y marcas en las líneas.
- Consola serie debajo del código, buscar y reemplazar, y tamaño de letra.
- Sensores MPU6050, BMP280 y reloj DS1307 por I²C.
- ATmega32 y ATmega16.
- Menú de clic derecho en piezas, cables y hoja.
- Links que abren el circuito completo.
- Recorrido corto la primera vez.

## [5.1.0] - 2026-12-22

- Se llama Lazy Sim. Hay página pública y una versión de un solo archivo.
- Siete micros más: ATmega2560, PIC16F887, PIC16F628A, PIC18F4550, ESP32-S3, ESP32-C3 y STM32F411. Los PIC corren al reloj que el programa declara en `_XTAL_FREQ`.
- Los paneles cambian de tamaño. La ventana del programa se puede soltar, mover, agrandar y volver a pegar.
- Atajos de teclado en el menú, con teclas que se pueden cambiar.
- Los errores del programa salen debajo del editor y esperan a que dejes de escribir, así que el texto ya no se mueve.
- ngspice arranca en Firefox 102 o más nuevo y en marcos aislados.
- La gráfica y el brillo de los LED van al mismo tiempo que la hoja.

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
