# Arquitectura

La idea central: el documento (piezas y cables) es la única fuente de verdad. De ahí se genera un netlist, ngspice lo resuelve y el resultado se dibuja encima del mismo documento. La interfaz no calcula electrónica y el núcleo no sabe que existe un navegador.

Los motivos de cada decisión están en [DECISIONES.md](DECISIONES.md).

```mermaid
flowchart LR
  Doc["Doc<br/>piezas y cables"] --> Compile["compile()<br/>netlist"]
  Compile --> Spice["ngspice<br/>worker o Node"]
  Spice --> Feed["Cosim::feed"]
  Feed -->|"cambiaron los pines"| VM["cs-mcu<br/>corre los programas"]
  VM --> Compile
  Feed -->|"estable"| Res["Res<br/>formas de onda"]
  Res --> UI["cs-web<br/>hoja, paneles, instrumentos"]
  UI -->|"acción"| Editor["cs-editor<br/>estado e historial"]
  Editor --> Doc
```

## Crates

| Crate | Depende de | Qué hace |
| --- | --- | --- |
| `cs-core` | serde | Documento, registro de componentes, netlist, cables, resultados, revisión, exportación |
| `cs-mcu` | `cs-core` | Intérprete de C y ciclo de co-simulación |
| `cs-cli` | `cs-core`, `cs-mcu`, `cs-editor` | Línea de comandos y pruebas; habla con ngspice en un proceso de Node |
| `cs-editor` | `cs-core`, `cs-mcu` | Estado del editor, acciones, historial y programación de corridas |
| `cs-web` | `cs-editor` y los anteriores, Leptos 0.8 | Interfaz HTML y CSS, dibujo en Canvas 2D y puente con el navegador |

Solo `cs-web` toca el navegador. `cs-editor` recibe lo que necesita de afuera (correr un netlist, guardar, saber la hora) por un trait `Host`. Así deshacer, seleccionar o mover un control en vivo se prueba con `cargo test` y un `Host` de mentira (`editor/tests/editor.rs`), sin abrir una página.

El lugar de cada cosa:

- ¿Es electrónica o geometría del circuito? `cs-core`.
- ¿Es lo que pasa cuando alguien hace algo? `cs-editor`.
- ¿Es cómo se ve, o una API del navegador? `cs-web`.

## Del dibujo al resultado

1. **Documento** (`core/src/doc.rs`). `Doc` guarda piezas (`Part`: tipo, posición en la rejilla, giro y parámetros), cables (`Wire`), opciones, señales marcadas y piezas propias. Es lo mismo que se guarda en JSON.
2. **Nodos** (`compile::nets_of`). Un union-find junta los puntos unidos por cables y las etiquetas con el mismo nombre. Las tierras son el nodo `0`. Si no hay tierra, se toma el negativo de una fuente y se avisa.
3. **Netlist** (`compile::compile`). Cada pieza escribe sus líneas con su función `net`. Además se agrega:
   - Una fuente de 0 V por pin (`va_<id>_<pin>`) que sirve de amperímetro. Las piezas de dos pines solo llevan la del primero.
   - Una resistencia de 1 TΩ de cada nodo a tierra, para que nada quede flotando.
   - 1 mΩ en serie cuando dos fuentes de voltaje quedan en paralelo. La revisión lo reporta.
   - Líneas `.save` con solo lo que la pantalla puede mostrar: voltajes de nodo, corrientes de pin y el estado interno de cada pieza.
4. **ngspice** devuelve vectores (`res::Raw`). El título del netlist lleva un hash para reconocer que la respuesta es de esa corrida.
5. **Resultado** (`res::Res`). Relaciona vectores con pines y cables. `Res::finish` corre los decodificadores (`Def::post`): por ejemplo, el LCD y el servo se leen de los voltajes de sus pines, no de la llamada del programa.
6. **Uso.** `At` da las lecturas de una pieza en un instante. La usan el dibujo, el panel, la revisión y el asistente. Los instrumentos piden formas de onda con `Res::trace`.

Las piezas reales salen de `real::db()`: las incluidas más las que la persona importe de su propia librería ([MODELOS.md](MODELOS.md)).

A cada nodo se le agregan 0.1 pF a tierra (`cshunt`). Sin eso, los MOSFET que conmutan bobinas se quedan a menudo sin converger.

La ventana de tiempo sale de `opts.win` o, si está vacía, de `auto_window`: unos ciclos de la fuente más lenta, 5 constantes RC, 1 s con motores o 2 s con microcontroladores.

## Co-simulación

El programa y el circuito dependen uno del otro. En lugar de avanzar los dos paso a paso, se turnan sobre la ventana completa (`mcu/src/cosim.rs`):

1. Se corre cada programa en tiempo virtual (`vm::run`). Sale una línea de tiempo por pin: `(instante, Drive)`, donde `Drive` es alto, bajo, entrada, pull-up, PWM, servo o tono.
2. `micros::chip_net` convierte esas líneas en fuentes PWL con resistencia de salida. ngspice resuelve.
3. Se vuelve a correr el programa, ahora leyendo los voltajes de la solución anterior.
4. Si algún pin cambió, se repite. Si no, terminó. El límite es `MAX_PASS = 8`; si no se estabiliza, la revisión lo dice.

Un programa que no lee entradas y recibe la alimentación esperada queda listo en una pasada. `Cosim::power` revisa en cada solución cuándo arranca el chip, si se apaga y si su reset está en bajo.

`Cosim` es una máquina de estados sin entrada ni salida: devuelve `Step::Run(netlist)` y espera el resultado en `feed`. Por eso el mismo código sirve con el worker del navegador y con el proceso de Node.

El intérprete va por etapas: `lex.rs` (tokens y preprocesador), `comp.rs` (árbol con tipos), `vm.rs` (ejecución, pines y tiempo). En `vm/` están los registros por nombre (`regs.rs`), los temporizadores e interrupciones (`timers.rs`) y las tareas de FreeRTOS (`tasks.rs`). Los temporizadores no avanzan paso a paso: se calcula qué pasó desde la última vez y cuándo hay que volver a mirar. `api.rs` lista las funciones, `objs.rs` las librerías y `prelude/` lo que se puede escribir en C.

## Controles en vivo

Mover un control mientras corre no reinicia el tiempo. Los parámetros listados en `Def::live` se guardan como eventos (`parts::Events`): `rv1.pos` pasó de 50 a 80 en t = 0.4 s. La corrida se resuelve completa otra vez con ese cambio escrito como fuente PWL. Como el pasado es igual, en pantalla solo cambia el futuro. `Net::res`, `Net::contact` y `Net::follow` hacen esa traducción por cada pieza.

Cualquier otro cambio borra los eventos y repite la simulación. El cursor de reproducción conserva su lugar si cabe en la nueva corrida.

Todo esto lo decide `editor/src/sim.rs`. Al llegar al final, los circuitos con programa o con controles movidos alargan la ventana al doble, hasta 10 veces la base y mientras la corrida tarde menos de 1.4 s. Los demás vuelven a empezar.

## Cables

- Todo vive en una rejilla de enteros. Un `Wire` es un tramo recto entre dos puntos.
- `compile::normalize` corta los tramos donde los toca un pin u otro extremo. `wires::merge` une los tramos rectos que ya no necesitan corte.
- Un **cable** es la cadena de tramos entre dos nodos: pines, extremos sueltos o uniones de tres o más (`wires::cable`). Eso es lo que se selecciona y se borra.
- El trazado es A* sobre la rejilla (`route.rs`). Pisar un pin ajeno o encimarse sobre otro cable está prohibido; doblar, cruzar y pasar sobre una pieza cuesta. Si no hay camino, usa una L.
- Al mover piezas, `wires::reattach` traza de nuevo los cables que salen del grupo.

**Corriente en cada cable.** SPICE solo conoce nodos, no cables. `compile::wire_currents` toma cada isla de cables, trata cada tramo como una resistencia proporcional a su largo y resuelve Kirchhoff. El resultado son coeficientes: la corriente del cable es una suma de corrientes de pin. Se calculan una vez y sirven para todos los instantes. En un lazo cerrado de cable el reparto depende de esa suposición; en un árbol es exacto. Las islas de más de 600 puntos libres se omiten.

## El editor: `cs-editor`

| Módulo | Qué contiene |
| --- | --- |
| `state` | `App`: circuito abierto, historial, selección, proyectos y las acciones sobre ellos. `commit` cierra un cambio, lo guarda para deshacer y pide simular |
| `pointer` | Qué significa presionar, arrastrar o tocar la hoja |
| `sim` | Cuándo correr ngspice y qué hacer con la respuesta (`App::drive`) |
| `instruments` | Los instrumentos, sus análisis y lo que muestra cada uno |
| `study` | Teoría de circuitos, respuesta al escalón y minimización lógica. La matemática está en `cs-core` (`theory`, `control`, `boolean`) |
| `learn` | Lecciones que revisan cada paso, y las explicaciones de piezas, ejemplos e ideas (textos en `editor/data/`) |
| `file` | Formato `.csim` y enlaces compartidos |
| `code` | Colores, sangría y autocompletado del editor de programas |
| `host` | El trait `Host`: hora, almacenamiento, motor y cuenta |
| `view` | Posición y zoom de la hoja |

**`Figure` es el contrato entre instrumentos e interfaz.** `App::figure` regresa un `Hint` (qué falta para medir), un `Chart` (curvas, unidades y ejes) o un `Table` (tabla, con fasores o mapa de Karnaugh si aplica). `cs-web` dibuja cualquier `Figure` sin saber de qué instrumento vino.

## La interfaz: `cs-web`

| Módulo | Qué contiene |
| --- | --- |
| `cx` | Cómo leen y cambian el editor los paneles |
| `stage` | El canvas de la hoja, puntero, teclado y ciclo de cuadros |
| `paint` | Dibujo de la hoja; implementa `Pen` sobre Canvas 2D |
| `plot` | Dibujo de cualquier `Chart`, y los fasores |
| `symbol` | Símbolos y miniaturas en SVG |
| `theme` | Temas, para CSS y para el canvas |
| `browser` | `Host` para el navegador, sobre `web/host.js` |
| `ui/` | Paneles: `shell` (barras), `parts`, `inspector`, `dock` (instrumentos), `code`, `menu`, `real`, `icons` |

### `Cx`: leer y cambiar

Hay un solo `App`, guardado en `Cx`.

| Método | Para qué |
| --- | --- |
| `see` | Leer y seguir cada cambio del circuito o los paneles |
| `live` | Como `see`, y además unas 15 veces por segundo mientras corre |
| `peek` | Leer una vez, sin seguir cambios |
| `act` | Cambiar algo y avisar a los paneles |
| `quiet` | Cambiar algo que los paneles no muestran, como la vista. Avisa solo si el editor lo pide con `App::rev` |

**No los anides.** Dentro de esos cierres usa solo el `App` que te dan. Llamar otra vez a `cx` ahí adentro lo encuentra ocupado y la app se detiene. Lee primero, guarda el valor y luego actúa.

Usa `live` solo donde el número cambia con el tiempo. Lo demás va con `see`.

### Un cuadro

`stage::frame` corre en cada cuadro del navegador:

1. Actualiza la hora, recibe archivos abiertos y llama a `App::drive`, que recoge respuestas de ngspice, manda la siguiente corrida y avanza la reproducción.
2. Si algo corre, sube `tick` unas 15 veces por segundo para los lectores de `live`.
3. Si cambió el tamaño o un panel tapó el circuito, lo reacomoda.
4. Repinta la hoja si hubo cambios o si la corriente se mueve. En reposo no dibuja.

### El dibujo de una pieza

Cada componente se pinta con la función `draw` de su `Def`, que recibe un `Pen` (`core/src/pen.rs`). Hay tres implementaciones: el canvas (`paint.rs`), los símbolos de los paneles (`symbol.rs`) y el SVG exportado (`core/src/export.rs`). Una pieza se dibuja una vez y sale en todos lados.

## El lado web

- `web/engine-worker.js` corre ngspice en un worker, así la interfaz no se congela. Recibe `{id, deck}` y devuelve columnas de `f64`.
- `web/host.js` junta lo que se necesita del navegador: worker, almacenamiento, archivos, audio y portapapeles. Si una corrida pasa de 30 s, mata el worker y arranca otro. `browser.rs` es el único que lo llama.
- `tools/build.mjs` mete el WebAssembly en base64 dentro del JavaScript, para no depender de los tipos MIME del servidor.
- Se manda una corrida a la vez: primero la simulación en vivo y luego la cola de análisis.

## Archivos

Un `.csim` es JSON con `format`, `version`, `name` y `doc` (`editor/src/file.rs`). Se siguen abriendo los `.json` de las versiones 1 a 4, que no llevaban versión. Un archivo de una versión más nueva se rechaza con un aviso.

## Por qué estas tecnologías

El detalle y las alternativas están en [DECISIONES.md](DECISIONES.md). En corto:

- **ngspice, en C.** Es un motor maduro. Reescribirlo daría algo peor; el proyecto genera netlists y lee resultados.
- **Rust.** El mismo núcleo corre en el navegador y en las pruebas.
- **Leptos con HTML y CSS.** El navegador ya resuelve texto, foco, selección, teclado del teléfono y accesibilidad.
- **Canvas 2D para la hoja.** Se repinta entera en cada cuadro, con cientos de puntos de corriente en movimiento.
- **Interpretar C.** Un solo intérprete cubre dieciséis micros y puede explicar errores con su línea. A cambio, no sirve para probar temporización fina.

## Paso a paso

El programa no se detiene: se graba. `Cosim` guarda lo que recibió cada chip en la última pasada (`Outcome::asks`). Al entrar al paso a paso, `editor/src/debug.rs` vuelve a correr ese programa con `Input::trace`, y `mcu/src/vm/trace.rs` anota cada línea con su tiempo y las variables que cambiaron. Moverse es cambiar de índice en esa lista, así que retroceder cuesta lo mismo que avanzar, y la hoja solo tiene que mostrar el tiempo de esa línea. La grabación no cambia el resultado (`mcu/tests/trace.rs` lo revisa) y guarda hasta 30 000 líneas; si se llena, sigue desde donde quedó.
