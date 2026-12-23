//! Lessons that check what the person did, and the explanations of parts, examples and ideas.
//!
//! The explanations are plain text in `data/`, one entry per `@`, first in Spanish and then in English.
//! A lesson is a row in [`LESSONS`]: where it starts and its steps. A step is done when its `ok` says so.
use crate::{
    instruments::Kind,
    state::{App, Screen, Under},
};
use cs_core::{
    doc::{Doc, Part},
    examples,
    parts::{self, L2},
    util::*,
};
use std::{collections::HashMap, sync::OnceLock};

/// What the sheet is explaining.
#[derive(Clone, PartialEq, Debug)]
pub enum Guide {
    /// Lesson, step, and whether that step is already done. One step past the end is the farewell.
    Lesson(usize, usize, bool),
    Example(String),
}

/// What a step points at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Point {
    Nothing,
    Parts,
    Instruments,
    Menu,
    /// A part on the sheet, by its reference.
    Part(&'static str),
}

pub struct Step {
    pub say: L2,
    pub point: Point,
    pub ok: fn(&App) -> bool,
    /// Why it happened. Without it the lesson goes straight on.
    pub why: Option<L2>,
}
pub struct Lesson {
    /// Kept in the preferences, so it must not change.
    pub id: &'static str,
    pub name: L2,
    pub what: L2,
    /// Example it starts from; empty for a blank sheet.
    pub from: &'static str,
    pub steps: &'static [Step],
}

fn has(a: &App, tys: &[&str]) -> bool {
    a.doc.comps.iter().any(|p| tys.contains(&p.ty.as_str()))
}
fn is_on(a: &App, id: &str, k: &str) -> bool {
    a.part(id).map_or(false, |p| p.b(k))
}
fn value(a: &App, id: &str, k: &str) -> f64 {
    a.part(id).map_or(0.0, |p| p.n(k))
}
fn code(a: &App, id: &str) -> String {
    a.part(id).map_or(String::new(), |p| p.s("code").split_whitespace().collect())
}
/// On a phone the details open on request.
fn looking(a: &App, id: &str) -> bool {
    a.one().map_or(false, |p| p.id == id) && (!a.narrow || a.open.info || a.open.dock)
}
fn using(a: &App, k: Kind) -> bool {
    a.open.dock && a.inst.kind == k
}
fn near(x: f64, y: f64) -> bool {
    (x - y).abs() <= y.abs() * 1e-3
}
fn led(a: &App) -> f64 {
    let now = |p: &Part| a.part_at(p).map_or(0.0, |at| at.i(0));
    a.doc.comps.iter().filter(|p| p.ty == "led").map(now).fold(0.0, f64::max)
}

/// Whether a ground touches a wire or the pin of another part.
fn grounded(a: &App) -> bool {
    let pins = |p: &Part| {
        parts::get(&p.ty).map_or(vec![], |d| (0..d.pins.len()).map(|k| d.pin(p, k)).collect::<Vec<_>>())
    };
    let (earth, rest): (Vec<&Part>, Vec<&Part>) = a.doc.comps.iter().partition(|p| p.ty == "ground");
    earth.into_iter().flat_map(pins).any(|q| {
        a.doc.wires.iter().any(|w| w.a() == q || w.b() == q) || rest.iter().any(|p| pins(p).contains(&q))
    })
}

const fn step(say: L2, point: Point, ok: fn(&App) -> bool, why: Option<L2>) -> Step {
    Step { say, point, ok, why }
}

pub const LESSONS: &[Lesson] = &[
    Lesson {
        id: "tour",
        name: ("Conoce la hoja", "Get to know the sheet"),
        what: ("Corriente, voltaje y cómo cambiar un valor", "Current, voltage and how to change a value"),
        from: "led",
        steps: &[
            step(
                ("Haz clic en el interruptor SW1 para abrirlo.", "Click switch SW1 to open it."),
                Point::Part("SW1"),
                |a| a.part("SW1").is_some() && !is_on(a, "SW1", "closed"),
                Some((
                    "Sin un camino completo no hay corriente: los puntos se detienen y el LED se apaga.",
                    "Without a complete path there is no current: the dots stop and the LED goes out.",
                )),
            ),
            step(
                ("Ciérralo otra vez.", "Close it again."),
                Point::Part("SW1"),
                |a| is_on(a, "SW1", "closed"),
                Some((
                    "Los puntos que se mueven son la corriente. El color de cada cable es su voltaje, y cambia al cruzar una pieza.",
                    "The moving dots are the current. Each wire's colour is its voltage, and it changes across a part.",
                )),
            ),
            step(
                (
                    "Haz clic en la resistencia R1. En el celular, toca después el engrane.",
                    "Click resistor R1. On a phone, then tap the gear.",
                ),
                Point::Part("R1"),
                |a| looking(a, "R1"),
                Some((
                    "Ahí está todo lo de esa pieza: qué hace, cuánto mide en este instante y su valor.",
                    "Here is everything about that part: what it does, its readings right now and its value.",
                )),
            ),
            step(
                ("Cambia su resistencia de 330 a 1k.", "Change its resistance from 330 to 1k."),
                Point::Nothing,
                |a| near(value(a, "R1", "r"), 1000.0),
                Some((
                    "Con el triple de resistencia pasa la tercera parte de la corriente, y el LED alumbra menos. Es la ley de Ohm: I = V / R.",
                    "With three times the resistance a third of the current flows, and the LED is dimmer. That is Ohm's law: I = V / R.",
                )),
            ),
            step(
                ("Abre los instrumentos.", "Open the instruments."),
                Point::Instruments,
                |a| a.open.dock,
                Some((
                    "El osciloscopio dibuja las señales contra el tiempo. Aquí nada cambia, por eso las líneas son rectas.",
                    "The oscilloscope draws signals against time. Nothing changes here, so the lines are flat.",
                )),
            ),
        ],
    },
    Lesson {
        id: "build",
        name: ("Arma tu primer circuito", "Build your first circuit"),
        what: ("Prende un LED desde una hoja en blanco", "Light an LED starting from a blank sheet"),
        from: "",
        steps: &[
            step(
                ("Abre la lista de piezas.", "Open the list of parts."),
                Point::Parts,
                |a| a.open.parts.is_some() || has(a, &["vdc", "battery"]),
                None,
            ),
            step(
                (
                    "Pon una Fuente DC en la hoja. Arrástrala, o tócala y luego toca la hoja.",
                    "Put a DC source on the sheet. Drag it, or tap it and then tap the sheet.",
                ),
                Point::Nothing,
                |a| has(a, &["vdc", "battery"]),
                Some((
                    "La fuente empuja la corriente. Sale por el + y regresa por el −.",
                    "The source pushes the current. It leaves through + and comes back through −.",
                )),
            ),
            step(
                (
                    "Ahora una Resistencia (en Pasivos) y un LED (en Semiconductores).",
                    "Now a Resistor (in Passive) and an LED (in Semiconductors).",
                ),
                Point::Parts,
                |a| has(a, &["resistor"]) && has(a, &["led"]),
                Some((
                    "El LED no limita su propia corriente. Sin la resistencia se quemaría.",
                    "The LED does not limit its own current. Without the resistor it would burn out.",
                )),
            ),
            step(
                ("Falta la Tierra, que está en Fuentes.", "Now the Ground, which is in Sources."),
                Point::Parts,
                |a| has(a, &["ground"]),
                Some((
                    "Tierra es el punto de 0 V. Todos los voltajes se miden contra ella.",
                    "Ground is the 0 V point. Every voltage is measured against it.",
                )),
            ),
            step(
                (
                    "Une los puntos arrastrando de uno a otro: + de la fuente con la resistencia, la resistencia con el LED, y el otro lado del LED con el − y con tierra. Si no prende, voltea el LED.",
                    "Join the dots by dragging from one to another: the source's + to the resistor, the resistor to the LED, and the LED's other side to − and to ground. If it stays dark, flip the LED.",
                ),
                Point::Nothing,
                |a| led(a) > 2e-4 && grounded(a),
                Some((
                    "Prendió. La corriente sale del +, cruza la resistencia y el LED, y vuelve a la fuente.",
                    "It lights up. Current leaves +, crosses the resistor and the LED, and returns to the source.",
                )),
            ),
            step(
                (
                    "Guárdalo: abre el menú, entra a Proyectos y elige Guardar este circuito.",
                    "Save it: open the menu, go to Projects and choose Save this circuit.",
                ),
                Point::Menu,
                |a| a.screen == Screen::Edit && !a.proj.edited && a.list.iter().any(|p| p.id == a.proj.id),
                Some((
                    "Desde Proyectos lo vuelves a abrir cuando quieras.",
                    "You can open it again from Projects whenever you want.",
                )),
            ),
        ],
    },
    Lesson {
        id: "divider",
        name: ("Reparte un voltaje", "Split a voltage"),
        what: ("El divisor, y qué le pasa cuando lo cargas", "The divider, and what loading does to it"),
        from: "divider",
        steps: &[
            step(
                (
                    "Selecciona R2 y busca su voltaje. En el celular, toca después el engrane.",
                    "Select R2 and find its voltage. On a phone, then tap the gear.",
                ),
                Point::Part("R2"),
                |a| looking(a, "R2"),
                Some((
                    "R1 y R2 están en serie y se reparten los 12 V. A R2 le tocan unos 7.2 V.",
                    "R1 and R2 are in series and share the 12 V. R2 gets about 7.2 V.",
                )),
            ),
            step(
                ("Borra R3 y vuelve a ver el voltaje de R2.", "Delete R3 and look at R2's voltage again."),
                Point::Part("R3"),
                |a| a.part("R3").is_none() && a.part("R2").is_some(),
                Some((
                    "Subió a 8.25 V, lo que da la fórmula: 12 × 2.2 / (1 + 2.2). R3 tomaba corriente de ese punto y lo bajaba.",
                    "It rose to 8.25 V, just what the formula gives: 12 × 2.2 / (1 + 2.2). R3 was taking current from that point and pulling it down.",
                )),
            ),
            step(
                ("Cambia R2 a 1k, igual que R1.", "Change R2 to 1k, the same as R1."),
                Point::Part("R2"),
                |a| near(value(a, "R2", "r"), 1000.0),
                Some((
                    "Con dos resistencias iguales queda justo la mitad: 6 V.",
                    "Two equal resistors leave exactly half: 6 V.",
                )),
            ),
        ],
    },
    Lesson {
        id: "scope",
        name: ("Usa el osciloscopio", "Use the oscilloscope"),
        what: ("Mira cómo se carga un capacitor", "Watch a capacitor charge"),
        from: "rc",
        steps: &[
            step(
                ("Abre los instrumentos.", "Open the instruments."),
                Point::Instruments,
                |a| a.open.dock,
                None,
            ),
            step(
                ("Haz clic en el capacitor C1.", "Click capacitor C1."),
                Point::Part("C1"),
                |a| a.open.dock && a.one().map_or(false, |p| p.id == "C1"),
                Some((
                    "Su voltaje sube rápido al principio y cada vez más lento. En un tiempo τ = R · C = 1 ms llega al 63 %.",
                    "Its voltage rises fast at first and then ever more slowly. In a time τ = R · C = 1 ms it reaches 63 %.",
                )),
            ),
            step(
                (
                    "Cambia C1 a 4.7u. En el celular, toca el engrane para ver su valor.",
                    "Change C1 to 4.7u. On a phone, tap the gear to see its value.",
                ),
                Point::Part("C1"),
                |a| near(value(a, "C1", "c"), 4.7e-6),
                Some((
                    "Ahora τ dura 4.7 ms, casi lo mismo que cada mitad de la onda. Ya no alcanza a cargarse por completo.",
                    "Now τ is 4.7 ms, almost as long as each half of the wave. It no longer has time to charge fully.",
                )),
            ),
            step(
                (
                    "En la lista de instrumentos elige Multímetro.",
                    "Choose Multimeter in the list of instruments.",
                ),
                Point::Instruments,
                |a| using(a, Kind::Meter),
                Some((
                    "Da en números lo que el osciloscopio dibuja: mínimo, máximo, promedio y frecuencia.",
                    "It gives in numbers what the oscilloscope draws: minimum, maximum, mean and frequency.",
                )),
            ),
        ],
    },
    Lesson {
        id: "filter",
        name: ("Mide un filtro", "Measure a filter"),
        what: ("Qué frecuencias pasan, con Bode", "Which frequencies get through, with Bode"),
        from: "lowpass",
        steps: &[
            step(
                ("Abre los instrumentos, elige Bode y presiona Medir.", "Open the instruments, choose Bode and press Measure."),
                Point::Instruments,
                |a| using(a, Kind::Bode) && a.inst.ac.is_some(),
                Some((
                    "Las frecuencias bajas pasan completas (0 dB). Desde 1 kHz la señal cae: 10 veces más frecuencia, 10 veces menos señal.",
                    "Low frequencies get through whole (0 dB). From 1 kHz on the signal falls: 10 times the frequency, a tenth of the signal.",
                )),
            ),
            step(
                ("Cambia C1 de 100n a 1u.", "Change C1 from 100n to 1u."),
                Point::Part("C1"),
                |a| near(value(a, "C1", "c"), 1e-6),
                Some((
                    "Con 10 veces más capacitancia el corte baja a 100 Hz: f = 1 / (2πRC). Presiona Medir otra vez para comprobarlo.",
                    "With 10 times the capacitance the cut-off drops to 100 Hz: f = 1 / (2πRC). Press Measure again to check.",
                )),
            ),
        ],
    },
    Lesson {
        id: "gates",
        name: ("Suma con compuertas", "Add with gates"),
        what: ("Bits, acarreo y tabla de verdad", "Bits, carry and truth tables"),
        from: "adder",
        steps: &[
            step(
                (
                    "Haz clic en la entrada B para ponerla en 1, junto con A.",
                    "Click input B to set it to 1, along with A.",
                ),
                Point::Part("IN2"),
                |a| is_on(a, "IN1", "on") && is_on(a, "IN2", "on"),
                Some((
                    "1 + 1 son 2, que en binario se escribe 10. Por eso la suma queda en 0 y el acarreo en 1.",
                    "1 + 1 is 2, written 10 in binary. That is why the sum is 0 and the carry is 1.",
                )),
            ),
            step(
                (
                    "Abre los instrumentos, elige Tabla de verdad y presiona Medir.",
                    "Open the instruments, choose Truth table and press Measure.",
                ),
                Point::Instruments,
                |a| using(a, Kind::Truth) && a.inst.truth.is_some(),
                Some((
                    "Son todas las combinaciones de una vez. La columna de la suma es un XOR y la del acarreo un AND.",
                    "These are all the combinations at once. The sum column is an XOR and the carry column an AND.",
                )),
            ),
        ],
    },
    Lesson {
        id: "blink",
        name: ("Tu primer programa", "Your first program"),
        what: ("Un microcontrolador que hace parpadear un LED", "A microcontroller blinking an LED"),
        from: "mblink",
        steps: &[
            step(
                (
                    "Haz clic en el chip U1 y elige Abrir el programa. En el celular es el botón </>.",
                    "Click chip U1 and choose Open the program. On a phone it is the </> button.",
                ),
                Point::Part("U1"),
                |a| a.code_for.as_deref() == Some("U1"),
                Some((
                    "setup() corre una vez al encender. loop() se repite para siempre: prende, espera, apaga, espera.",
                    "setup() runs once at power-on. loop() repeats forever: on, wait, off, wait.",
                )),
            ),
            step(
                (
                    "Cambia los dos delay(500) por delay(100).",
                    "Change both delay(500) to delay(100).",
                ),
                Point::Nothing,
                |a| {
                    let c = code(a, "U1");
                    c.matches("delay(100);").count() == 2 && !c.contains("delay(500)")
                },
                Some((
                    "Parpadea 5 veces más rápido. El programa se vuelve a compilar solo, y si algo está mal lo dice debajo del código.",
                    "It blinks 5 times faster. The program compiles again by itself, and any mistake shows below the code.",
                )),
            ),
            step(
                ("Elige Paso a paso, arriba del código.", "Choose Step by step, above the code."),
                Point::Nothing,
                |a| a.code_for.is_some() && a.prefs.under == Under::Steps,
                None,
            ),
            step(
                (
                    "Avanza tres o más líneas con las flechas de abajo.",
                    "Go forward three lines or more with the arrows below.",
                ),
                Point::Nothing,
                |a| a.debug.as_ref().map_or(false, |d| d.at >= 3),
                Some((
                    "La línea marcada es la que sigue. Debajo se ve cuánto vale cada variable en ese momento, y también puedes regresar.",
                    "The marked line is the next one. Below you see what each variable is worth at that moment, and you can go back too.",
                )),
            ),
        ],
    },
    Lesson {
        id: "knob",
        name: ("Lee una perilla", "Read a knob"),
        what: ("Entrada analógica, consola y un servo", "Analog input, console and a servo"),
        from: "mknob",
        steps: &[
            step(
                (
                    "Selecciona el potenciómetro RV1 y mueve su posición. En el celular, toca el engrane.",
                    "Select potentiometer RV1 and move its position. On a phone, tap the gear.",
                ),
                Point::Part("RV1"),
                |a| a.part("RV1").is_some() && (value(a, "RV1", "pos") - 25.0).abs() > 4.0,
                Some((
                    "El servo sigue a la perilla. analogRead convierte de 0 a 5 V en un número de 0 a 1023.",
                    "The servo follows the knob. analogRead turns 0 to 5 V into a number from 0 to 1023.",
                )),
            ),
            step(
                (
                    "Abre el programa de U1 y elige Consola.",
                    "Open U1's program and choose Console.",
                ),
                Point::Part("U1"),
                |a| a.code_for.is_some() && a.prefs.under == Under::Serial,
                Some((
                    "Serial.print escribe aquí. Es la forma más fácil de saber qué está pasando dentro del programa.",
                    "Serial.print writes here. It is the easiest way to know what is going on inside the program.",
                )),
            ),
            step(
                (
                    "En map(), cambia el 180 por 90.",
                    "In map(), change 180 to 90.",
                ),
                Point::Nothing,
                |a| code(a, "U1").contains("map(reading,0,1023,0,90)"),
                Some((
                    "Ahora toda la vuelta de la perilla mueve el servo solo 90°.",
                    "Now a full turn of the knob moves the servo only 90°.",
                )),
            ),
        ],
    },
];

type Pair = [String; 2];
/// What happens in an example, and something to try. Spanish first.
pub struct Story {
    pub why: Pair,
    pub try_it: Pair,
}
/// A short explanation of one idea: title and two paragraphs.
pub struct Idea {
    pub name: Pair,
    pub text: [Pair; 2],
}

/// The entries of a data file: what follows the `@`, and its lines.
fn entries(s: &'static str) -> impl Iterator<Item = (&'static str, Vec<String>)> {
    s.split('@').skip(1).map(|e| {
        let mut l = e.lines();
        let head = l.next().unwrap_or("").trim();
        (head, l.filter(|x| !x.trim().is_empty()).map(|x| x.trim().to_string()).collect())
    })
}
fn pick(p: &Pair) -> &str {
    &p[!is_es() as usize]
}

/// What a part does, in one or two sentences.
pub fn about(ty: &str) -> Option<&'static str> {
    static ALL: OnceLock<HashMap<&'static str, Pair>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let mut m = HashMap::new();
        for (ids, l) in entries(include_str!("../data/parts.txt")) {
            for id in ids.split(',') {
                m.insert(id, [l[0].clone(), l[1].clone()]);
            }
        }
        m
    });
    all.get(ty).map(pick)
}
/// What happens in an example and what to try with it.
pub fn story(id: &str) -> Option<(&'static str, &'static str)> {
    static ALL: OnceLock<HashMap<&'static str, Story>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let one = |(id, l): (&'static str, Vec<String>)| {
            (id, Story { why: [l[0].clone(), l[2].clone()], try_it: [l[1].clone(), l[3].clone()] })
        };
        entries(include_str!("../data/examples.txt")).map(one).collect()
    });
    all.get(id).map(|s| (pick(&s.why), pick(&s.try_it)))
}
/// The basic ideas, in the order they are best read. Title and paragraphs.
pub fn ideas() -> Vec<(&'static str, [&'static str; 2])> {
    static ALL: OnceLock<Vec<Idea>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let one = |(n, l): (&'static str, Vec<String>)| {
            let (es, en) = n.split_once(" | ").expect("ideas.txt: a title in both languages");
            Idea {
                name: [es.into(), en.into()],
                text: [[l[0].clone(), l[2].clone()], [l[1].clone(), l[3].clone()]],
            }
        };
        entries(include_str!("../data/ideas.txt")).map(one).collect()
    });
    all.iter().map(|i| (pick(&i.name), [pick(&i.text[0]), pick(&i.text[1])])).collect()
}

/// Topics the examples are sorted by: the group written in each example and its name.
pub const TOPICS: [(&str, L2); 10] = [
    ("basic", ("Primeros circuitos", "First circuits")),
    ("ac", ("Alterna, RC y filtros", "AC, RC and filters")),
    ("semis", ("Diodos, transistores y 555", "Diodes, transistors and 555")),
    ("power", ("Fuentes, relevadores y motores", "Supplies, relays and motors")),
    ("digital", ("Compuertas y memoria", "Gates and memory")),
    ("computer", ("Por dentro de un procesador", "Inside a processor")),
    ("mcu", ("Microcontroladores", "Microcontrollers")),
    ("io", ("Sensores, pantallas y actuadores", "Sensors, displays and actuators")),
    ("control", ("Control", "Control")),
    ("auto", ("Automatización", "Automation")),
];

impl App {
    /// Open an example, with its explanation.
    pub fn open_example(&mut self, id: &str) {
        if let Some(e) = examples::all().into_iter().find(|e| e.id == id) {
            self.keep_edited();
            self.load(e.doc.clone(), e.name(), None);
            self.sim.playing = true;
            self.guide = Some(Guide::Example(e.id));
            self.unfold = !self.narrow
        }
    }
    pub fn start_lesson(&mut self, i: usize) {
        let Some(l) = LESSONS.get(i) else { return };
        self.keep_edited();
        let from = examples::all().into_iter().find(|e| e.id == l.from);
        self.load(from.map_or(Doc::default(), |e| e.doc), t(l.name.0, l.name.1), None);
        self.open = Default::default();
        self.tour = None;
        self.sim.playing = true;
        self.guide = Some(Guide::Lesson(i, 0, false));
        self.unfold = true
    }
    /// Tick the current step as soon as it is done. Runs once per frame.
    pub fn check_lesson(&mut self) {
        let Some(Guide::Lesson(i, n, false)) = self.guide else { return };
        let Some(s) = LESSONS[i].steps.get(n) else { return };
        if !(s.ok)(self) {
            return;
        }
        self.guide = Some(Guide::Lesson(i, n, true));
        self.rev += 1;
        if s.why.is_none() {
            self.next_step()
        }
    }
    pub fn next_step(&mut self) {
        let Some(Guide::Lesson(i, n, _)) = self.guide else { return };
        self.guide = Some(Guide::Lesson(i, n + 1, false));
        if n + 1 == LESSONS[i].steps.len() {
            self.prefs.learned.insert(LESSONS[i].id.into());
            self.save_prefs()
        }
        self.rev += 1
    }
}
