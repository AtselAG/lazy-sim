# Agregar componentes y otras piezas

El ejemplo es un **fotodiodo**, que no existe todavía. El código se compiló y pasó su prueba en la versión 5.0.0. Las rutas son relativas a `crates/`.

## 1. Entender `Def`

Un componente es un valor `Def` (`core/src/parts/mod.rs`): datos y unas cuantas funciones sin estado.

| Campo | Para qué |
| --- | --- |
| `pins`, `pn`, `bbox`, `lab` | Pines en la rejilla, nombres, caja y lugar de la etiqueta |
| `params` | Valores editables. El panel se arma solo a partir de ellos |
| `draw` | Dibujo con un `Pen` (`core/src/pen.rs`). El mismo dibujo sirve para la pantalla y para SVG |
| `net` | Líneas SPICE |
| `info`, `scope` | Mediciones del panel y señales del osciloscopio |
| `check` | Avisos de límites excedidos |
| `live` | Parámetros que se mueven mientras corre |
| `post` | Decodifica formas de onda después de la corrida (LCD, servo) |

Hay cuatro puntos de partida: `Def::two` (dos pines en (-2,0) y (2,0)), `Def::multi` (pines libres), `Def::chip` (caja con pines nombrados) y `Def::dip`.

## 2. Escribir la pieza

Va en el archivo de su familia. Aquí es `core/src/parts/semis.rs`, porque reutiliza `tri`, el triángulo de los diodos. Ponlo antes de `pub fn defs()`:

```rust
/// Photocurrent in amperes for a light level of 0 to 100 %.
fn photo_i(p: &Part, lux: f64) -> f64 { p.q("sens", 0.0) * lux.clamp(0.0, 100.0) / 100.0 }
fn photodiode() -> Def {
    Def::two("photodiode", "Fotodiodo", "Photodiode", "D")
        .bb([-2.0, -1.2, 2.0, 0.8])
        .num("sens", "Corriente con luz plena", "Current in full light", "A", "50u")
        .num("vmax", "Voltaje inverso máximo", "Reverse voltage rating", "V", "30")
        .par("lux", "Luz", "Light", PK::Range(0.0, 100.0), 50)
        .label(|p| format!("{:.0}%", p.n("lux")))
        .tags("fotodiodo luz light sensor")
        .with(|d| d.live = &["lux"])
        .draw(|g, _| {
            tri(g, Ink::None);
            g.line(&[0.5, -0.6, 0.5, 0.6]);
            for x in [-0.4f32, 0.1] { g.line(&[x, -1.15, x + 0.25, -0.85]); g.arrow(x + 0.32, -0.77, 1.0, 1.2, 0.24) }
        })
        .net(|c| {
            c.model(".model photod d(is=1e-11 n=1.1 rs=10 cjo=15p)");
            let p = c.p;
            let light = c.follow("lux", |x| photo_i(p, x));
            let (id, a, k) = (c.id.clone(), c.n[0].clone(), c.n[1].clone());
            c.l(format!("d_{id} {a} {k} photod"));
            c.l(format!("i_{id} {k} {a} {light}"));
        })
        .info(|p, a| {
            let mut r = rows_vip(p, a, false);
            r.insert(0, row("Fotocorriente", "Photocurrent", fmt(photo_i(p, p.n("lux")), "A")));
            r
        })
        .check(|p, a| {
            let (v, m) = (-a.peak_v(0, 1).1, p.n("vmax"));
            if m > 0.0 && v > m * 1.02 {
                vec![Fault { text: format!("{} {} ({} {})", t("recibe en inversa", "sees a reverse voltage of"), fmt(v, "V"), t("y su máximo es", "but its limit is"), fmt(m, "V")), hurt: true }]
            } else { vec![] }
        })
}
```

Lo que hay que saber de `net`:

- `c.id` es el identificador en minúsculas y `c.n` son los nodos de los pines. **Todo** nombre debe llevar el `id`, o dos fotodiodos chocan.
- Usa `c.n[k]` tal cual. Ya pasa por el amperímetro del pin, y de ahí salen `a.i(k)` y la animación de corriente.
- `c.model(...)` guarda el modelo una sola vez aunque haya diez piezas iguales.
- `c.follow("lux", ...)` da `dc valor`, o una fuente PWL si el control se movió. Para resistencias está `c.res`; para contactos, `c.contact`.
- `p.q("r", min)` lee un número positivo con un mínimo. Evita divisiones entre cero cuando alguien escribe 0.
- Si necesitas leer un nodo interno, llámalo `q_<id>`, `w_<id>`, `p_<id>` o `k_<id>`. Son los únicos internos que `compile` guarda.
- Si la pieza referencia el nodo `0` por dentro, pon `d.gnd_ref = true`. Si es una fuente de voltaje ideal, llena `d.vsrc` para que se detecten los lazos.
- Suaviza los saltos con `tanh` o con un RC. Un escalón ideal es la causa típica de «timestep too small».

## 3. Mediciones, señales y revisión

- `info` recibe la pieza y un `At`: `a.v(k)` voltaje, `a.i(k)` corriente que entra al pin. `rows_vip` da voltaje, corriente y potencia.
- `scope` no se escribió porque `Def::two` ya ofrece voltaje y corriente. Para otra cosa, devuelve `tr("Nombre", "Name", "V", Sig::V(k))`.
- `check` corre al terminar la simulación. `hurt: true` significa que la pieza se dañaría y sale en rojo. `peak_v`, `peak_i`, `mean_i` y `mean_p` resumen la corrida.
- Cada texto visible va en español e inglés con `t("es", "en")`.

## 4. Registrarla y darle pestaña

En `defs()` de `semis.rs`, agrégala al final de la lista:

```rust
thyristor("triac", "TRIAC", "TRIAC"), photodiode(),
```

En `tabs()` de `core/src/parts/mod.rs`, ponla en un grupo. Puede estar en varios:

```rust
g("Ambiente", "Environment", &["tmp36", "dht22", "ldr", "photodiode", "ntc", "soil", "gas"])
```

Si falta en `defs()`, la pestaña la omite sin avisar. Si falta en `tabs()` solo aparece al buscar. El `id` se guarda en los proyectos: no lo cambies después.

## 5. Probarla

`every_part_is_valid_spice` (`cli/tests/regression.rs`) ya la toma del registro y comprueba que ngspice la acepte. Falta comprobar que el número sea correcto. En ese mismo archivo:

```rust
#[test] fn photodiode_current_follows_the_light() {
    let mut d = Doc { opts: Opts { win: "10m".into(), ..Default::default() }, ..Default::default() };
    // 5 V -> cathode, anode -> 10 k -> ground: reverse biased, so V(R) = photocurrent x R
    let v = examples::add(&mut d, examples::make("vdc", 4, 8, 1, &[("v", "5")]));
    let f = examples::add(&mut d, examples::make("photodiode", 10, 4, 2, &[("lux", "100")]));
    let r = examples::add(&mut d, examples::make("resistor", 16, 8, 1, &[("r", "10k")]));
    let g = examples::add(&mut d, examples::make("ground", 4, 12, 0, &[]));
    let pin = |d: &Doc, i: usize, k: usize| { let p = &d.comps[i]; parts::get(&p.ty).unwrap().pin(p, k) };
    for (a, b) in [((v, 0), (f, 1)), ((f, 0), (r, 0)), ((r, 1), (g, 0)), ((v, 1), (g, 0))] {
        let (a, b) = (pin(&d, a.0, a.1), pin(&d, b.0, b.1));
        wires::connect(&mut d, a, b, 0);
    }
    let volts = |o: cs_mcu::cosim::Outcome, d: &Doc, t: f64| { let x = o.res.expect("solves"); At::new(&x, &d.comps[r], t).unwrap().v(0) };
    let mut e = Engine::new();
    let full = volts(e.tran(&d), &d, 5e-3);
    assert!((full - 0.5).abs() < 0.01, "{full}");
    // the slider moves from 100 % to 20 % at 5 ms, while the simulation runs
    let id = d.comps[f].id.to_lowercase();
    let ev = HashMap::from([(format!("{id}.lux"), vec![(0.0, 100.0), (5e-3, 20.0)])]);
    let after = volts(e.solve(&d, Kind::Tran, None, ev, HashMap::new()), &d, 9e-3);
    assert!((after - 0.1).abs() < 0.01, "{after}");
    // too much reverse voltage must show up in the review
    d.comps[v].p.insert("v".into(), "60".into());
    assert!(e.tran(&d).issues.iter().any(|i| i.id == d.comps[f].id && i.level == cs_core::check::Level::Bad));
}
```

```bash
cargo test --release -p cs-cli photodiode
cargo test --release -p cs-cli every_part
```

Después revísala en la app: girada, volteada y sobre fondo oscuro. Usa las tintas de `Ink` (`Line`, `Panel`, `Accent`, `Dim`) en lugar de colores fijos, para que siga al tema.

Si agregas un componente a una pestaña, corre también `cargo fmt`.

## Un ejemplo

Va en `core/src/examples.rs`, o en `examples_control.rs`, `examples_theory.rs` o `examples_logic.rs` según el tema. El ayudante `B` coloca (`p`), conecta (`w`), etiqueta (`tie`) y termina con `done(id, grupo, español, inglés)`:

```rust
let mut b = B::new("5m");                       // ventana de tiempo; "" es automática
b.p("vdc", 4, 8, 1, &[("v", "5")]);             // tipo, x, y, giro, valores
b.p("resistor", 9, 6, 0, &[("r", "1k")]);
b.w((4, 6), (7, 6));                            // cable entre dos puntos
v.push(b.done("mio", "analog", ("Nombre", "Qué observar"), ("Name", "What to look at")));
```

Los grupos son los de `TOPICS` en `editor/src/learn.rs`: `basic`, `ac`, `semis`, `power`, `digital`, `computer`, `mcu`, `io`, `control` y `auto`. `all_examples_solve` lo prueba solo.

Su explicación va en `editor/data/examples.txt`: `@id` y cuatro líneas, qué pasa y qué probar, primero en español y luego en inglés. La prueba `everything_is_explained` avisa si falta.

## Una lección

Una fila en `LESSONS` (`editor/src/learn.rs`): `id`, nombre, descripción, `from` con el ejemplo donde empieza (vacío para una hoja en blanco) y sus pasos. Cada paso es `step(qué hacer, qué señalar, cuándo está hecho, por qué)`. La condición es una función de `App`, así que puede mirar valores, la selección, los paneles o el resultado de la simulación. El `id` se guarda en las preferencias y no debe cambiar.

## La explicación de una pieza o de una idea

- Pieza: `@id` y dos líneas (español e inglés) en `editor/data/parts.txt`. Varias piezas pueden compartirla: `@and,and3`.
- Idea: `@Título | Title` y cuatro líneas en `editor/data/ideas.txt`.

## Un microcontrolador

Un chip es una fila de datos en `core/src/parts/micros/more.rs`, dentro de `defs()` (los siete primeros están en `micros.rs`):

1. Un `Spec` con los pines por lado: `("PB0 8", Io(8))`, `("VCC", Vcc)`, `("GND", Gnd)`, `("RST", Rst)` o `Nc`. El número de `Io` es el que usa el programa y debe ser menor que `PINS` (96, en `mcu/src/vm.rs`).
2. En la función que sigue, los datos del `Chip`: `core`, voltajes (`vnom`, `vmin`, `vmax`), consumo (`iq`), corriente por pin (`ipin`), `int_bits`, `adc`, `adc_map`, `pwm` o `pwm_all`, `i2c`, `mhz` y `sketches`.
3. Su `id` en la pestaña `micros` de `tabs()`. Las pruebas `every_starter_program_runs` y `every_chip_drives_a_real_load` lo toman solas.

Si comparte núcleo con uno existente (`avr`, `pic`, `esp32`, `esp8266`, `stm32`, `rp2040`) no hace falta más. Para un núcleo nuevo:

- Un archivo en `mcu/src/prelude/` con las funciones de su SDK, y su línea en `Comp::build` (`mcu/src/comp.rs`). Sin ella se usa `avr.h`.
- Su macro en `core_macro` (`mcu/src/vm/regs.rs`).
- Si se programa por registros, `ports` en el chip y sus nombres en `mcu/src/vm/regs.rs`. Lo que hacen por su cuenta va en `mcu/src/vm/timers.rs`.

## Un atajo de teclado

Todo está en `editor/src/keys.rs`: una variante en `Act`, su fila en `ACTS` (identificador, nombre en dos idiomas y teclas) y lo que hace en `App::run`. La página de atajos y los textos de ayuda de los botones salen de ahí. El identificador se guarda en las preferencias, así que no debe cambiar.

## Funciones y librerías para los programas

De menos a más trabajo:

**En C.** Si se puede escribir con funciones que ya existen, agrégala a un archivo de `mcu/src/prelude/`. `common.h` se carga en todos los chips. Así están hechas `map`, `HAL_Delay` y `gpio_put`.

**Función nativa.** Una entrada en `builtins!` de `mcu/src/api.rs` (nombre, mínimo y máximo de argumentos, tipo que regresa) y su caso en `Vm::api` (`mcu/src/vm.rs`). Usa `self.tick` o `self.advance` para que cueste tiempo.

**Clase.** Ejemplo con `NewPing`, para el HC-SR04. En `mcu/src/objs.rs`:

```rust
pub const PING: Class = 17;                  // el siguiente libre: su posición en CLASSES
("NewPing", 2, 3, "(trig, echo, cm)")        // al final de CLASSES
(PING, "ping", 0, 0, 'u'), (PING, "ping_cm", 0, 0, 'u'),   // en METHODS
```

En `mcu/src/vm.rs`, una variante de `Obj`, su constructor en `Vm::make` y sus métodos en `Vm::method2`:

```rust
Ping { trig: u16, echo: u16, max: f64 },     // en enum Obj

objs::PING => {                              // en make
    let (trig, echo) = (self.pin(&a[0])?, self.pin(&a[1])?);
    Obj::Ping { trig, echo, max: a.get(2).map_or(500.0, num) }
}

Obj::Ping { trig, echo, max } => {           // en method2
    self.set_mode(*trig, 1)?; self.set_mode(*echo, 0)?;
    self.wr(*trig, true)?; self.advance(10.0 * us)?; self.wr(*trig, false)?;
    let limit = Val::F(*max * 58.0 + 1000.0);
    let t = int(&self.api(B::pulseIn, vec![Val::I(*echo as i64), Val::I(1), limit])?);
    return Ok(Val::I(if m == "ping_cm" { t / 57 } else { t }));
}
```

La constante tiene que coincidir con la posición en `CLASSES`; agrega siempre al final. Los objetos globales ya creados, como `Serial`, van en `SINGLETONS`. Cierra con una prueba en `mcu/tests/lang.rs`, parecida a `libraries`.

Un sensor que entrega datos por protocolo usa `Def::bus`, que produce un `Dev` (`core/src/parts/mod.rs`). Mira `hcsr04` y `dht22` en `sensors.rs`.

## Un instrumento

En `editor/src/instruments.rs`:

1. Una variante en `Kind` y una fila en `KINDS` (nombre y para qué sirve).
2. Un caso en `App::figure` que regrese un `Figure`. Si faltan datos, regresa un `Hint` que diga qué hacer.
3. Si necesita su propia corrida: un `Tag` en `sim.rs`, un caso en `try_measure` que la encole con `self.sim.add` y otro en `instrument_result` que guarde el resultado.

La matemática va en `core/src/analysis.rs` o en su propio módulo, con su prueba. `every_instrument_says_something_without_a_run` (`editor/tests/editor.rs`) revisa el paso 2.

En `web/src/ui/dock.rs` solo falta un caso en `controls` con sus campos. Los ayudantes `choose` y `limit` hacen listas y cajas de texto. La gráfica o la tabla ya salen solas.

## Un tema

Una entrada `Theme` en `all()` (`web/src/theme.rs`). Los mismos colores van al CSS, como variables, y al canvas. Aparece solo en Ajustes.

```bash
cargo test -p cs-web
```

`text_is_readable` falla si un texto queda debajo de 4.5:1 de contraste, o una señal debajo de 3:1.

## Una página del menú

1. Una variante en `Section` y una fila en `SECTIONS` (`editor/src/state.rs`; sube el tamaño del arreglo).
2. En `web/src/ui/menu.rs`, un caso en `icon` y otro en `page` con su componente de Leptos. `blurb` es la descripción corta, opcional.

Si la página cambia algo, la acción va en `cs-editor` y se llama con `cx.act`. Antes de escribirla, lee la regla de no anidar `Cx` en [ARQUITECTURA.md](ARQUITECTURA.md#cx-leer-y-cambiar).

## Un icono

Una línea en `paths` (`web/src/ui/icons.rs`): nombre y trazo SVG en una caja de 20 por 20, sin relleno. Un nombre que no existe queda en blanco, sin error.

## Un cambio en el formato de archivo

Un campo nuevo con `#[serde(default)]` no necesita nada más. Si cambias el nombre o el significado de algo que ya existe, en `editor/src/file.rs`:

1. Sube `VERSION`.
2. En `upgrade`, agrega el paso para archivos con `from` menor: recibe el JSON completo y regresa el JSON corregido. Un paso por versión, en orden.
3. Agrega una prueba con un archivo viejo escrito a mano, como en `files_go_out_and_come_back`.

Los `.json` anteriores a la versión 5 no pasan por `upgrade`. Lo guardado en el navegador tampoco: ahí van el documento y los proyectos sin ese encabezado.

## Un idioma

Hoy hay dos y están escritos en el código: `t("es", "en")` elige uno según `is_es()` (`core/src/util.rs`). Hay cientos de llamadas, más los pares `L2` de nombres. Para un tercero conviene:

1. Cambiar el `bool` de `util.rs` por un enum de idioma.
2. Hacer que `t` busque la traducción en una tabla con el texto en inglés como llave, y que regrese el inglés si falta. Así no se tocan las llamadas.
3. Revisar los usos directos de `is_es()`, los nombres de `Def` (`Def::title`) y las opciones de `PK::Select` como «Rojo / Red», que llevan los dos idiomas en un texto.
4. Cambiar `Prefs::es`, `Cx::set_lang` y el selector de Ajustes.
