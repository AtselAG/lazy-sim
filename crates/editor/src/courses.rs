//! "Materias": the simulator arranged by university course. Each one points at examples, instruments and a
//! parts tab that already exist. To add a course, add a row to [`COURSES`].
use crate::instruments::Kind::{self, *};
use cs_core::parts::L2;

pub struct Course {
    pub name: L2,
    pub what: L2,
    /// Example ids.
    pub examples: &'static [&'static str],
    pub tools: &'static [Kind],
    /// Parts tab.
    pub tab: &'static str,
}

pub const COURSES: &[Course] = &[
    Course {
        name: ("Circuitos Eléctricos", "Electric Circuits"),
        what: (
            "Mallas y nodos, Thévenin, superposición, fasores y potencia. Arma el circuito del problema y compáralo con tu resultado a mano.",
            "Meshes and nodes, Thévenin, superposition, phasors and power. Build the problem and compare it with your own result.",
        ),
        examples: &["divider", "mesh2", "thevenin", "wheatstone", "rc", "resonance", "pfactor"],
        tools: &[Theory, Meter, Param],
        tab: "passive",
    },
    Course {
        name: ("Mediciones Eléctricas y Electrónicas", "Electrical Measurements"),
        what: (
            "Los mismos instrumentos del laboratorio, y cuánto cambian las lecturas con piezas reales.",
            "The lab's instruments, and how much readings change with real parts.",
        ),
        examples: &["wheatstone", "divider", "rc", "pfactor"],
        tools: &[Scope, Meter, Monte, Spectrum],
        tab: "output",
    },
    Course {
        name: ("Electrónica Aplicada", "Applied Electronics"),
        what: (
            "Diodos, transistores, fuentes y reguladores con piezas de fabricante.",
            "Diodes, transistors, supplies and regulators with manufacturer parts.",
        ),
        examples: &["rect", "supply", "bjt", "ceamp", "mosfet", "555"],
        tools: &[Scope, Dc, Theory],
        tab: "semis",
    },
    Course {
        name: ("Electrónica Avanzada", "Advanced Electronics"),
        what: (
            "Amplificadores operacionales, respuesta en frecuencia, filtros, distorsión y tolerancias.",
            "Op-amps, frequency response, filters, distortion and tolerances.",
        ),
        examples: &["opamp", "lowpass", "ceamp", "hbridge", "mosfet"],
        tools: &[Bode, Spectrum, Monte, Xy],
        tab: "ics",
    },
    Course {
        name: ("Circuitos Digitales", "Digital Circuits"),
        what: (
            "Tabla de verdad, mapa de Karnaugh y el circuito a partir de una expresión.",
            "Truth table, Karnaugh map and the circuit of an expression.",
        ),
        examples: &["logic3", "adder", "latch", "counter"],
        tools: &[Truth, Logic],
        tab: "digital",
    },
    Course {
        name: ("Diseño Digital", "Digital Design"),
        what: (
            "Máquinas de estado, contadores, registros y bloques MSI.",
            "State machines, counters, registers and MSI blocks.",
        ),
        examples: &["traffic", "count16", "addsub", "counter"],
        tools: &[Logic, Truth],
        tab: "digital",
    },
    Course {
        name: ("Organización y Arquitectura de Computadoras", "Computer Organization and Architecture"),
        what: (
            "ALU, registros, RAM y ROM: arma el camino de datos y mira cómo se mueven los bits.",
            "ALU, registers, RAM and ROM: build the data path and watch the bits move.",
        ),
        examples: &["alu", "regbank", "ram"],
        tools: &[Logic, Truth],
        tab: "digital",
    },
    Course {
        name: ("Microcontroladores", "Microcontrollers"),
        what: (
            "Siete chips sin placa, en C, con registros, temporizadores e interrupciones.",
            "Seven bare chips, in C, with registers, timers and interrupts.",
        ),
        examples: &["mblink", "mtiny", "pic", "mstm", "keypad", "lcd", "mfade"],
        tools: &[Logic, Scope],
        tab: "micros",
    },
    Course {
        name: ("Sistemas Embebidos", "Embedded Systems"),
        what: (
            "El programa y el circuito se simulan juntos: sensores, motores y pantallas.",
            "Program and circuit are simulated together: sensors, motors and displays.",
        ),
        examples: &["mknob", "msonar", "hbridge", "stepper", "oled", "neopixel"],
        tools: &[Logic, Scope],
        tab: "sensors",
    },
    Course {
        name: ("Internet de las Cosas", "Internet of Things"),
        what: (
            "La parte de hardware: ESP32 y ESP8266 leyendo sensores. La red no se simula.",
            "The hardware side: ESP32 and ESP8266 reading sensors. Networking is not simulated.",
        ),
        examples: &["mesp", "oled"],
        tools: &[Scope, Meter],
        tab: "sensors",
    },
    Course {
        name: ("Señales y Sistemas", "Signals and Systems"),
        what: (
            "Espectros, filtros y bloques H(s) contra el circuito real.",
            "Spectra, filters and H(s) blocks against the real circuit.",
        ),
        examples: &["cfirst", "crc", "cfourier", "lowpass", "rc"],
        tools: &[Spectrum, Bode, Step, Scope],
        tab: "control",
    },
    Course {
        name: ("Sistemas de Control", "Control Systems"),
        what: (
            "Lazo cerrado, PID, sobreimpulso, márgenes de estabilidad y polos.",
            "Closed loops, PID, overshoot, stability margins and poles.",
        ),
        examples: &["csecond", "cpid", "cmotor"],
        tools: &[Step, Bode, Param],
        tab: "control",
    },
    Course {
        name: ("Automatización", "Automation"),
        what: (
            "Arranque y paro, enclavamientos, temporizadores y contactores.",
            "Start and stop, interlocks, timers and contactors.",
        ),
        examples: &["startstop", "delaystart", "star3", "relay"],
        tools: &[Logic, Scope],
        tab: "auto",
    },
];

#[cfg(test)]
mod tests {
    #[test]
    fn every_course_points_at_things_that_exist() {
        let ex = cs_core::examples::all();
        for c in super::COURSES {
            for id in c.examples {
                assert!(ex.iter().any(|e| e.id == *id), "{}: {id}", c.name.0)
            }
            assert!(cs_core::parts::with(|r| r.tabs.iter().any(|t| t.id == c.tab)), "{}", c.tab)
        }
    }
}
