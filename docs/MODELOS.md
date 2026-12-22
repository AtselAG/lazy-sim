# Modelos de piezas reales

Las piezas con número de parte salen de tres lugares:

1. **Incluidas:** 140 diodos, LEDs y transistores muy comunes, con modelos calculados en este proyecto.
2. **Tuyas:** las que importas de un archivo de librería que ya tienes.
3. **Integrados:** op-amps y reguladores con datos típicos, sobre modelos de comportamiento.

## Piezas incluidas

| Tipo | Cantidad | Ejemplos |
| --- | --- | --- |
| Diodos | 15 | 1N4148, 1N4001 a 1N4007, UF4007 |
| Schottky | 8 | 1N5817 a 1N5822, BAT54, BAT85 |
| Zener | 42 | 1N4728A a 1N4752A, BZX79-C2V7 a C24 |
| LED | 9 | Rojo, amarillo, ámbar, verde, azul, blanco e infrarrojo |
| BJT | 31 | 2N2222A, 2N3904, 2N3906, BC547B, TIP31C, BD139, 2N3055 |
| MOSFET | 22 | 2N7000, BS170, IRF540N, IRLZ44N, AO3400A, IRF9540N |
| JFET | 13 | J201, 2N5457, 2N3819, J112, 2N5460 |

### De dónde salen

`tools/data/*.csv` guarda cifras de hojas de datos: caída directa a cierta corriente, ganancia, RDS(on), capacitancias, límites. `tools/derive_models.py` las convierte en parámetros SPICE con las ecuaciones de cada dispositivo y escribe `crates/core/data/real_parts.txt`. **Ningún parámetro viene de un modelo SPICE ajeno.**

```bash
python3 tools/derive_models.py          # escribe el archivo
python3 tools/derive_models.py --check  # comprueba que esté al día
node tools/validate_models.mjs          # polariza cada modelo en ngspice
```

Son valores **típicos**, no garantizados. Si la hoja solo publica un rango, la celda dice `100..300` y se usa la media geométrica. Si solo publica un límite, se usa el límite.

De las 140 filas, 108 tienen `source`, con el documento que se consultó, y `checked`, con las columnas que se compararon contra él. Las demás columnas, y las 32 filas sin `source`, son valores típicos de uso común que **no se cotejaron** con un documento. Las consultas fueron sobre el texto extraído del PDF; si un número es crítico para tu diseño, míralo en el original.

### Cómo se calculan

| Pieza | De la hoja de datos | Sale |
| --- | --- | --- |
| Diodo, Schottky | Dos puntos de VF | `IS`, `RS` (con `N` supuesto) |
| | Capacitancia a un voltaje; trr | `CJO`; `TT` |
| Zener | VZ, IZT y ZZT; un punto de VF | `BV`, `IBV`, `NBV`; `IS` |
| LED | Un punto de VF | `IS`, `RS` (10 % de VF/IF, supuesto) |
| BJT | hFE y su caída a corriente alta; VBE | `BF`, `IKF`; `IS`, `RB` |
| | VCE(sat); Cob y Cib; fT | `RC`; `CJC` y `CJE`; `TF` |
| MOSFET | VGS(th), gfs y RDS(on) | `VTO`, `KP`, `RD`, `RS` |
| | Ciss, Coss y Crss; VSD; trr | `CGS`, `CGDMIN`, `CJO`; `IS`; `TT` |
| JFET | VGS(off) con IDSS o rDS(on) | `VTO`, `BETA` |

Lo que la hoja no da se supone, y está comentado en el script: el voltaje Early (100 V en NPN, 60 V en PNP), `BR`, el potencial de unión, la resistencia de compuerta y una ruptura 10 % arriba del límite.

### Qué está probado

`crates/cli/tests/models.rs` lee las mismas tablas y revisa **todas** las piezas en ngspice, 278 puntos: VF y VZ con 5 % de tolerancia; ZZT, hFE, VCE(sat), RDS(on), IDSS y rDS(on) con 15 %. Otra prueba pone cada MOSFET canal N a conmutar un motor con tres diodos distintos.

Esto comprueba que el modelo reproduce los puntos de la tabla, no que la tabla sea correcta. No se comparan las curvas completas, los tiempos de conmutación, el ruido ni la temperatura. No hay Darlington: necesitan un subcircuito.

### Agregar una pieza

1. Una fila en el CSV de su tipo, con cifras de la hoja de datos, su enlace en `source` y las columnas cotejadas en `checked`. Deja vacío lo que no sepas.
2. `python3 tools/derive_models.py` y `cargo test --release -p cs-cli --test models`.

No copies números de un `.model` ajeno, aunque sea para ajustar el resultado.

## Tu propia librería

`real::import` lee los diodos y transistores de un archivo que ya tengas, como `standard.dio`, `standard.bjt`, `standard.mos` y `standard.jft` de tu instalación de LTspice, o el `.lib` de un fabricante. En la app está en **Simulación real**. Lo importado se guarda en el navegador.

Se une lo que está partido en varias líneas, se quitan comentarios y parámetros que ngspice no conoce, y se toman los límites (`Vceo`, `Icrating`, `Iave`, `Vpk`, `Vds`, `Ron`, `Qg`). Se omiten las variantes `ako:`, los MOSFET de nivel 1 a 3, los subcircuitos y los modelos con menos de tres parámetros conocidos. No se simula cada modelo al importarlo, así que alguno puede no converger.

Una pieza importada reemplaza a la incluida del mismo nombre. Si abres un proyecto que usa una que no está cargada, se simula con el modelo ideal y la revisión lo avisa.

| Función | Qué hace |
| --- | --- |
| `import(texto)` | Agrega las piezas y regresa cuántas entraron. El texto ya debe venir decodificado; `web/host.js` se encarga del UTF-16 de LTspice |
| `imported()` | Las piezas importadas, en texto compacto para guardar |
| `restore(texto)` | Carga ese texto y reemplaza lo importado antes |
| `forget()` | Quita todo lo importado |

Esos modelos conservan la licencia de su dueño. Úsalos tú, pero no los agregues al repositorio ni los publiques.

## Formato

Una pieza por línea, cinco campos separados por `|`:

```text
1N4007|onsemi|d|is=1.743e-08 n=1.9 rs=0.05205 cjo=3.139e-11 vj=0.75 m=0.4 tt=4.933e-06 bv=1100 ibv=1e-05|I=1;V=1000
```

Son nombre, fabricante, tipo, parámetros de `.model` y límites. El tipo es `d`, `schottky`, `zener`, `led`, `npn`, `pnp`, `nmos`, `pmos`, `njf` o `pjf`. Los límites pueden ser `I`, `V`, `Vce`, `Ic`, `Vds`, `Id`, `Ron` y `Qg`. Los MOSFET usan el modelo VDMOS de ngspice.

## Integrados con datos típicos

Están escritos a mano en `crates/core/src/real.rs`. Alimentan modelos de comportamiento de este proyecto (`crates/core/src/parts/ics.rs`).

- **`OPAMPS`** (13): LM741, LM358, LM324, TL072, TL082, NE5532, OP07, OP27, LF356, OPA2134, CA3140, MCP6002 y LMV358. No se modelan offset, ruido ni corriente de polarización.
- **`REGS`** (8): LM7805, L7809, LM7812, L78L05, LM1117-3.3, AMS1117-3.3, LD1117V50 y MCP1700-3302E.
- **`CELLS`** (7): AA y AAA alcalinas, 9 V, CR2032, 18650, AA NiMH y plomo-ácido de 12 V.
