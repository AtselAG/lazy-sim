# Decisiones

Qué se eligió, por qué y qué se descartó. Todas son del 21 de diciembre de 2026. Para cambiar una, agrega una entrada nueva que la reemplace; no borres la anterior.

## 1. Interfaz con Leptos 0.8, solo en el cliente

**Decisión.** Menús, paneles y formularios son HTML y CSS hechos con Leptos 0.8. No hay render en el servidor.

**Por qué.** Se ve y se comporta como una página web moderna, y funciona mejor en el teléfono. Texto, foco y teclado los resuelve el navegador.

**Se descartó egui**, con el que se hizo un primer prototipo. Dibuja toda la interfaz en un canvas: un lector de pantalla no puede leer los paneles y cada detalle visual se pinta a mano.

**Se descartó un framework de JavaScript.** Obligaría a mantener una frontera entre dos lenguajes para cada dato.

## 2. La hoja se dibuja en Canvas 2D con código propio

**Decisión.** El esquema es un `<canvas>` 2D. El resto de la interfaz queda fuera de él.

**Por qué.** Velocidad con la corriente animada: la hoja se repinta en cada cuadro, con cientos de puntos en movimiento. Los componentes ya se dibujan contra un trait, `Pen`, así que basta una implementación nueva.

**Se descartó SVG en el DOM.** Un nodo por trazo y por punto animado es mucho trabajo para el navegador en circuitos grandes. SVG sigue como formato de exportación.

**Se descartó WebGL.** Complica el texto y las líneas, y el volumen de dibujo no lo pide.

**Costo.** El circuito no es legible para un lector de pantalla. Hace falta una descripción en texto aparte.

## 3. Cinco crates, con el editor separado de la interfaz

**Decisión.** `core` (piezas, netlist y análisis), `mcu` (intérprete y co-simulación), `editor` (estado, acciones, historial y corridas), `web` (Leptos, canvas y navegador) y `cli`. `cs-editor` no llama al navegador: recibe un trait `Host`.

**Por qué.** Cada crate se prueba solo. El historial, la selección y la cola de corridas se prueban sin abrir una página.

**Se descartó** dejar el estado dentro de los componentes de Leptos. Es más corto al principio, pero solo se podría probar en el navegador.

## 4. ngspice como único motor

**Decisión.** Todo análisis eléctrico pasa por ngspice.

**Por qué.** Los resultados tienen una sola fuente. Cualquiera puede exportar el netlist y comprobarlos en otro ngspice.

**Se descartó un motor propio**, incluso como modo rápido. Habría que validarlo contra ngspice y explicar cada diferencia.

**Costo.** Son unos 12 MB de descarga y cada cambio repite la corrida completa.

## 5. Microcontroladores solo con intérprete de C

**Decisión.** Se interpreta el código fuente. No se cargan archivos `.hex`.

**Por qué.** No hace falta compilador: se escribe el programa y corre. Además puede señalar la línea del error.

**Se descartó emular el código máquina.** Pide un emulador por arquitectura y que la persona compile por fuera.

**Costo.** El tiempo por instrucción es aproximado y solo existe lo que se programó: ni WiFi, ni binarios de terceros.

## 6. Editor de código propio, en Rust

**Decisión.** El editor de programas es parte del proyecto.

**Por qué.** Comparte la lista de funciones del intérprete para completar y marca errores con sus mismos mensajes. No agrega JavaScript de terceros ni otra apariencia.

**Se descartaron CodeMirror y Monaco.** Traen más funciones, pero suman una dependencia de JavaScript, peso y un puente que mantener.

**Costo.** Selección, deshacer, teclado del teléfono y texto grande corren por nuestra cuenta y hay que probarlos bien.

## 7. Archivos `.csim`: JSON con versión

**Decisión.** Un proyecto es un `.csim`, JSON con número de versión. También se guarda en la cuenta de la persona.

**Por qué.** Los archivos llevan versión y se pueden leer y comparar en Git.

**Se descartó un formato binario.** Ocupa menos, pero un circuito pesa pocos kilobytes y se perdería todo lo anterior.

**Costo.** Cada cambio incompatible necesita su paso de actualización. Los `.json` de antes de la versión 5 se siguen abriendo.

## 8. Repositorio público, código GPL-3.0-or-later

**Decisión.** El código vive en `AtselAG/circuit-sim`, público, con licencia GPL-3.0-or-later.

**Por qué.** La GPL pide que quien distribuya una versión modificada comparta su código. Al publicar la página se distribuye el WebAssembly, y con él la obligación de ofrecer el código fuente: la página enlaza a este repositorio desde Ayuda.

**Se descartaron MIT y Apache-2.0**, que permiten versiones cerradas.

## 9. Se entrega solo como página web

**Decisión.** Hay una página. No hay app de escritorio ni PWA.

**Por qué.** Funciona en computadora y teléfono sin instalar nada, y solo hay una versión que probar y actualizar.

**Se descartó la app de escritorio**, que suma instaladores y firmas por sistema. **Se descartó la PWA**, que suma caché y actualizaciones a cambio de poco.

**Costo.** Sin conexión no se puede abrir la página.

## 10. Apariencia inicial: paneles oscuros flotantes

**Decisión.** Grafito y azul hielo, limpio, con paneles flotantes que se abren cuando se piden. JetBrains Mono en toda la interfaz.

**Por qué.** La hoja es lo importante y conserva casi toda la pantalla. Sobre fondo oscuro resaltan las corrientes y los voltajes en color. Una sola fuente monoespaciada alinea valores, código y tablas.

**Se descartaron los paneles fijos** del prototipo, con piezas, datos e instrumentos siempre a la vista: ocupan espacio aunque no se usen.

**Costo.** Lo que está cerrado se descubre menos. Los botones que abren cada panel tienen que ser claros, y una prueba mide el contraste de los textos en cada tema.

## 11. Solo modelos propios; la librería ajena la carga cada quien

**Decisión.** La app incluye 140 piezas comunes con modelos calculados a partir de cifras de hojas de datos. Quien quiera más carga el archivo de su propia instalación de LTspice o el `.lib` de un fabricante. Eso se queda en sus datos, no en el repositorio.

**Por qué.** Los archivos de la librería de LTspice dicen «All rights reserved». Publicar la página los habría redistribuido dentro del WebAssembly. Una cifra de hoja de datos es un hecho, y el modelo que sale de ella es nuestro y puede ir con la GPL.

**Se descartó incluir miles de modelos extraídos** de librerías públicas: que un archivo se pueda descargar no da permiso de redistribuirlo. **Se descartó quedarse sin piezas reales**: los ejemplos y la revisión de límites las necesitan.

**Costo.** Hay menos piezas incluidas, y son aproximaciones: reproducen puntos de la hoja de datos, no la curva completa.
