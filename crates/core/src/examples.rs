//! Example circuits: the ones saved as documents in data/examples.json, plus newer ones built here.
use crate::{
    doc::*,
    parts::{self, micros},
    util::*,
    wires,
};
use serde::Deserialize;
use serde_json::Value;
#[derive(Deserialize, Clone)]
pub struct Example {
    pub id: String,
    pub es: (String, String),
    pub en: (String, String),
    pub g: String,
    pub doc: Doc,
}
impl Example {
    pub fn name(&self) -> &str {
        t(&self.es.0, &self.en.0)
    }
    pub fn note(&self) -> &str {
        t(&self.es.1, &self.en.1)
    }
}
pub fn make(ty: &str, x: i32, y: i32, rot: u8, kv: &[(&str, &str)]) -> Part {
    let mut p = Part { id: String::new(), ty: ty.into(), x, y, rot, flip: false, p: Default::default() };
    if let Some(d) = parts::get(ty) {
        for q in &d.params {
            p.p.insert(q.k.into(), q.def.clone());
        }
        if let Some(c) = &d.chip {
            if let Some(s) = (c.sketches)().first() {
                p.p.insert("code".into(), s.1.clone().into());
            }
        }
    }
    for (k, v) in kv {
        let v = match (p.p.get(*k), *v) {
            (Some(Value::Bool(_)), v) => Value::Bool(v == "true"),
            (Some(Value::Number(_)), v) => v.parse::<f64>().map_or(Value::Null, Value::from),
            (_, v) => v.into(),
        };
        p.p.insert((*k).into(), v);
    }
    p
}
pub fn fresh_id(doc: &Doc, ty: &str) -> String {
    let pre = parts::get(ty).map_or("X", |d| d.pre);
    (1..).map(|n| format!("{pre}{n}")).find(|s| !doc.comps.iter().any(|c| c.id == *s)).unwrap()
}
pub fn add(doc: &mut Doc, mut p: Part) -> usize {
    p.id = fresh_id(doc, &p.ty);
    doc.comps.push(p);
    doc.comps.len() - 1
}
pub(crate) struct B {
    pub d: Doc,
}
impl B {
    pub fn new(win: &str) -> B {
        B { d: Doc { opts: Opts { win: win.into(), ..Default::default() }, ..Default::default() } }
    }
    pub fn p(&mut self, ty: &str, x: i32, y: i32, rot: u8, kv: &[(&str, &str)]) -> usize {
        add(&mut self.d, make(ty, x, y, rot, kv))
    }
    /// Tie a pin to a named node; "GND" and values like "5V" place the matching symbol.
    pub fn tie(&mut self, i: usize, pin: &str, name: &str) -> &mut B {
        let p = self.d.comps[i].clone();
        let d = parts::get(&p.ty).unwrap();
        let k = (0..d.pins.len())
            .find(|k| d.pin_name(*k) == pin)
            .unwrap_or_else(|| panic!("{} has no pin {pin}", p.ty));
        let q = d.pin(&p, k);
        let bb = d.body.unwrap_or(d.bbox);
        let r = d.pins[k];
        let (cx, cy) = ((bb[0] + bb[2]) / 2.0, (bb[1] + bb[3]) / 2.0);
        let (hw, hh) = ((bb[2] - bb[0]) / 2.0, (bb[3] - bb[1]) / 2.0);
        let (ox, oy) = ((r.0 as f32 - cx) / hw.max(0.1), (r.1 as f32 - cy) / hh.max(0.1));
        let o = if ox.abs() >= oy.abs() { (ox.signum(), 0.0) } else { (0.0, oy.signum()) };
        let o = p.off(o.0, o.1);
        let dir = if o.0 > 0.5 {
            0u8
        } else if o.1 > 0.5 {
            1
        } else if o.0 < -0.5 {
            2
        } else {
            3
        };
        if name == "GND" {
            self.p("ground", q.0, q.1, (dir + 3) % 4, &[]);
        } else if let Some(v) = name.strip_suffix('V').filter(|v| v.parse::<f64>().is_ok()) {
            self.p("rail", q.0, q.1, (dir + 1) % 4, &[("v", v)]);
        } else {
            self.p("label", q.0, q.1, dir, &[("name", name)]);
        }
        self
    }
    pub fn ties(&mut self, i: usize, l: &[(&str, &str)]) -> &mut B {
        for (a, b) in l {
            self.tie(i, a, b);
        }
        self
    }
    pub fn w(&mut self, a: Pt, b: Pt) -> &mut B {
        wires::connect(&mut self.d, a, b, 0);
        self
    }
    pub fn done(mut self, id: &str, g: &str, es: (&str, &str), en: (&str, &str)) -> Example {
        wires::clean(&mut self.d);
        let s = |x: (&str, &str)| (x.0.to_string(), x.1.to_string());
        Example { id: id.into(), es: s(es), en: s(en), g: g.into(), doc: self.d }
    }
}
fn code(ty: &str, es: &str, en: &str) -> String {
    let d = parts::get(ty).unwrap();
    let c = d.chip.clone().unwrap();
    let v = (c.sketches)();
    v.iter().find(|s| s.0 == t(es, en)).unwrap_or_else(|| panic!("{ty} {es}")).1.clone()
}
pub fn all() -> Vec<Example> {
    let mut v: Vec<Example> =
        serde_json::from_str(include_str!("../data/examples.json")).expect("examples.json");
    for e in &mut v {
        if e.g == "analog" && matches!(e.id.as_str(), "555" | "supply" | "relay") {
            e.g = "power".into()
        }
    }
    let mut b = B::new("20m");
    let s = b.p("vac", 4, 8, 1, &[("amp", "1"), ("f", "1k"), ("ph", "0")]);
    b.p("resistor", 9, 6, 0, &[("r", "1.6k")]);
    let c = b.p("capacitor", 14, 8, 1, &[("c", "100n"), ("vmax", "50")]);
    let tp = b.p("testpoint", 14, 6, 0, &[("name", "salida")]);
    let _ = tp;
    b.w((4, 6), (7, 6)).w((11, 6), (14, 6));
    b.tie(s, "−", "GND");
    b.tie(c, "−", "GND");
    b.d.opts.win = "5m".into();
    v.push(b.done(
        "lowpass",
        "analog",
        ("Filtro pasabajas RC", "Mídelo con el instrumento Bode: corta en 1 kHz"),
        ("RC low-pass filter", "Measure it with the Bode instrument: it cuts at 1 kHz"),
    ));
    let mut b = B::new("4m");
    for (ty, x, y, r, kv) in [
        ("npn", 18, 9, 0u8, vec![("part", "2N3904")]),
        ("resistor", 12, 6, 1, vec![("r", "47k")]),
        ("resistor", 12, 12, 1, vec![("r", "10k")]),
        ("resistor", 19, 5, 1, vec![("r", "4.7k")]),
        ("resistor", 19, 13, 1, vec![("r", "1k")]),
        ("cpol", 23, 13, 1, vec![("c", "100u")]),
        ("capacitor", 8, 9, 0, vec![("c", "10u")]),
        ("vac", 4, 12, 1, vec![("amp", "10m"), ("f", "1k"), ("ph", "0")]),
        ("capacitor", 23, 7, 0, vec![("c", "10u")]),
        ("resistor", 27, 9, 1, vec![("r", "100k")]),
        ("rail", 15, 2, 0, vec![("v", "12")]),
        ("ground", 4, 14, 0, vec![]),
        ("ground", 12, 14, 0, vec![]),
        ("ground", 19, 15, 0, vec![]),
        ("ground", 23, 15, 0, vec![]),
        ("ground", 27, 11, 0, vec![]),
        ("testpoint", 27, 7, 0, vec![("name", "salida")]),
    ] {
        b.p(ty, x, y, r, &kv);
    }
    b.w((12, 8), (12, 10))
        .w((12, 9), (16, 9))
        .w((10, 9), (12, 9))
        .w((4, 10), (6, 9))
        .w((19, 7), (21, 7))
        .w((25, 7), (27, 7))
        .w((19, 11), (23, 11))
        .w((12, 4), (12, 2))
        .w((12, 2), (15, 2))
        .w((15, 2), (19, 2))
        .w((19, 2), (19, 3));
    b.d.opts.start = "steady".into();
    v.push(b.done(
        "ceamp",
        "analog",
        ("Amplificador emisor común", "Un 2N3904 real amplifica 10 mV más de 100 veces"),
        ("Common-emitter amplifier", "A real 2N3904 amplifies 10 mV more than 100 times"),
    ));
    let mut b = B::new("20m");
    for (ty, x, y, r, kv) in [
        ("nmos", 16, 12, 0u8, vec![("part", "IRF540N")]),
        ("motor", 17, 6, 1, vec![]),
        ("schottky", 22, 6, 3, vec![("part", "1N5819")]),
        ("vpulse", 9, 14, 1, vec![("hi", "10"), ("f", "500"), ("duty", "60")]),
        ("rail", 17, 4, 0, vec![("v", "12")]),
        ("ground", 9, 16, 0, vec![]),
        ("ground", 17, 14, 0, vec![]),
    ] {
        b.p(ty, x, y, r, &kv);
    }
    b.w((9, 12), (14, 12)).w((17, 8), (17, 10)).w((22, 8), (17, 8)).w((22, 4), (17, 4));
    v.push(b.done(
        "mosfet",
        "power",
        (
            "Motor con MOSFET y PWM",
            "Un IRF540N y un 1N5819 reales; baja el ciclo de trabajo y el motor frena",
        ),
        ("Motor with a MOSFET and PWM", "A real IRF540N and 1N5819; lower the duty cycle to slow the motor"),
    ));
    let avr = |b: &mut B, code: String| {
        let u = b.p("atmega328p", 12, 12, 0, &[("code", &code)]);
        b.ties(u, &[("VCC", "5V"), ("GND", "GND")]);
        u
    };
    let mut b = B::new("1.5");
    let u = avr(&mut b, micros::lcd().1);
    b.ties(
        u,
        &[
            ("12 PB4", "RS"),
            ("~11 PB3", "E"),
            ("~5".replace("~5", "PD5 ~5").as_str(), "D4"),
            ("PD4 4", "D5"),
            ("PD3 ~3", "D6"),
            ("PD2 2", "D7"),
        ],
    );
    let l = b.p("lcd1602", 32, 9, 0, &[]);
    b.ties(
        l,
        &[
            ("VSS", "GND"),
            ("VDD", "5V"),
            ("V0", "GND"),
            ("RS", "RS"),
            ("RW", "GND"),
            ("E", "E"),
            ("D4", "D4"),
            ("D5", "D5"),
            ("D6", "D6"),
            ("D7", "D7"),
            ("K", "GND"),
        ],
    );
    let r = b.p("resistor", 46, 11, 1, &[("r", "220")]);
    b.tie(l, "A", "luz").tie(r, "+", "5V").tie(r, "−", "luz");
    v.push(b.done(
        "lcd",
        "mcu",
        ("ATmega328P y LCD 16×2", "El LCD se decodifica de los voltajes reales de sus pines"),
        ("ATmega328P and a 16×2 LCD", "The LCD is decoded from the real voltages on its pins"),
    ));
    let mut b = B::new("1.5");
    let c = "const int M1 = 5, M2 = 6, EN = 9;\n\nvoid setup() {\n  pinMode(M1, OUTPUT);\n  pinMode(M2, OUTPUT);\n  pinMode(EN, OUTPUT);\n  digitalWrite(EN, HIGH);\n}\n\nvoid loop() {\n  digitalWrite(M1, HIGH); digitalWrite(M2, LOW);\n  delay(500);\n  digitalWrite(M1, LOW); digitalWrite(M2, HIGH);\n  delay(500);\n}\n";
    let u = avr(&mut b, c.into());
    b.ties(u, &[("PD5 ~5", "A1"), ("PD6 ~6", "A2"), ("~9 PB1", "EN")]);
    let h = b.p("l293d", 28, 12, 0, &[]);
    b.ties(
        h,
        &[
            ("1,2EN", "EN"),
            ("1A", "A1"),
            ("2A", "A2"),
            ("1Y", "Y1"),
            ("2Y", "Y2"),
            ("GND", "GND"),
            ("VS", "9V"),
            ("VSS", "5V"),
        ],
    );
    let m = b.p("motor", 40, 12, 1, &[]);
    b.tie(m, "+", "Y1").tie(m, "−", "Y2");
    v.push(b.done(
        "hbridge",
        "mcu",
        ("Puente H con L293D", "El motor cambia de sentido cada medio segundo"),
        ("H-bridge with an L293D", "The motor reverses every half second"),
    ));
    let mut b = B::new("4");
    let u = b.p(
        "atmega328p",
        12,
        12,
        0,
        &[("code", &code("atmega328p", "Reloj con DS1307 y LCD", "Clock with DS1307 and LCD"))],
    );
    let l = b.p("lcdi2c", 36, 8, 0, &[]);
    let r = b.p("ds1307", 30, 18, 0, &[]);
    b.ties(u, &[("VCC", "5V"), ("GND", "GND"), ("A4 PC4", "SDA"), ("A5 PC5", "SCL")]);
    b.ties(l, &[("VCC", "5V"), ("GND", "GND"), ("SDA", "SDA"), ("SCL", "SCL")]);
    b.ties(r, &[("VCC", "5V"), ("GND", "GND"), ("SDA", "SDA"), ("SCL", "SCL")]);
    v.push(b.done(
        "clock",
        "mcu",
        ("Reloj con DS1307 y LCD", "Los dos comparten el bus I²C"),
        ("Clock with DS1307 and LCD", "Both share the I²C bus"),
    ));
    let mut b = B::new("4");
    let u = b.p(
        "atmega328p",
        12,
        12,
        0,
        &[("code", &code("atmega328p", "Inclinación (MPU6050)", "Tilt (MPU6050)"))],
    );
    let m = b.p("mpu6050", 32, 12, 0, &[]);
    b.ties(u, &[("VCC", "5V"), ("GND", "GND"), ("A4 PC4", "SDA"), ("A5 PC5", "SCL")]);
    b.ties(m, &[("VCC", "5V"), ("GND", "GND"), ("SDA", "SDA"), ("SCL", "SCL")]);
    v.push(b.done(
        "tilt",
        "mcu",
        ("Inclinación con MPU6050", "Cambia su aceleración y mira la consola"),
        ("Tilt with MPU6050", "Change its acceleration and watch the console"),
    ));
    let mut b = B::new("2");
    let u = b.p("esp32", 12, 12, 0, &[("code", &code("esp32", "Pantalla OLED", "OLED display"))]);
    b.ties(u, &[("3V3", "3.3V"), ("IO21", "SDA"), ("IO22", "SCL")]);
    let g = parts::get("esp32").unwrap();
    let q = g.pin(&b.d.comps[u], 14);
    b.p("ground", q.0, q.1, 1, &[]);
    let o = b.p("oled", 32, 11, 0, &[]);
    b.ties(o, &[("GND", "GND"), ("VCC", "3.3V"), ("SDA", "SDA"), ("SCL", "SCL")]);
    v.push(b.done(
        "oled",
        "mcu",
        ("ESP32 y pantalla OLED", "Dibuja texto y una bola que se mueve"),
        ("ESP32 and an OLED display", "Draws text and a moving ball"),
    ));
    let mut b = B::new("2");
    let u = b.p("rp2040", 14, 14, 0, &[("code", &micros::neo("6").1)]);
    b.ties(u, &[("IOVDD", "3.3V"), ("GND", "GND"), ("GP6", "tira")]);
    let n = b.p("neopixel", 38, 12, 0, &[]);
    b.ties(n, &[("5V", "5V"), ("DIN", "tira"), ("GND", "GND")]);
    v.push(b.done(
        "neopixel",
        "mcu",
        ("RP2040 y tira NeoPixel", "Un arcoíris que avanza"),
        ("RP2040 and a NeoPixel strip", "A moving rainbow"),
    ));
    let mut b = B::new("2");
    let u = b.p("pic16f877a", 12, 14, 0, &[]);
    b.ties(u, &[("VDD", "5V"), ("VSS", "GND"), ("INT RB0", "RB0")]);
    let r = b.p("resistor", 24, 8, 1, &[("r", "330")]);
    let l = b.p("led", 24, 12, 1, &[("color", "green")]);
    b.tie(r, "+", "RB0").tie(l, "−", "GND");
    v.push(b.done(
        "pic",
        "mcu",
        ("PIC16F877A: parpadeo", "C de XC8 con TRISB y PORTB"),
        ("PIC16F877A: blink", "XC8 C with TRISB and PORTB"),
    ));
    let mut b = B::new("2");
    let c = "#include <Stepper.h>\n\nStepper motor(2048, 8, 10, 9, 11);\n\nvoid setup() {\n  motor.setSpeed(12);\n}\n\nvoid loop() {\n  motor.step(256);\n  delay(300);\n  motor.step(-256);\n  delay(300);\n}\n";
    let u = avr(&mut b, c.into());
    b.ties(u, &[("PB0 8", "I1"), ("~9 PB1", "I2"), ("~10 PB2", "I3"), ("~11 PB3", "I4")]);
    let h = b.p("uln2003", 28, 12, 0, &[]);
    b.ties(
        h,
        &[
            ("1B", "I1"),
            ("2B", "I2"),
            ("3B", "I3"),
            ("4B", "I4"),
            ("GND", "GND"),
            ("1C", "F1"),
            ("2C", "F2"),
            ("3C", "F3"),
            ("4C", "F4"),
            ("COM", "5V"),
        ],
    );
    let m = b.p("byj48", 42, 12, 0, &[]);
    b.ties(m, &[("COM", "5V"), ("1", "F1"), ("2", "F2"), ("3", "F3"), ("4", "F4")]);
    v.push(b.done(
        "stepper",
        "mcu",
        ("Motor a pasos 28BYJ-48", "Un ULN2003 mueve las cuatro fases"),
        ("28BYJ-48 stepper motor", "A ULN2003 drives the four phases"),
    ));
    let mut b = B::new("1");
    let c = "#include <Keypad.h>\n\nchar teclas[4][4] = {\n  {'1','2','3','A'},\n  {'4','5','6','B'},\n  {'7','8','9','C'},\n  {'*','0','#','D'}\n};\nbyte filas[4] = {2, 3, 4, 5};\nbyte cols[4] = {6, 7, 8, 9};\nKeypad pad = Keypad(makeKeymap(teclas), filas, cols, 4, 4);\n\nvoid setup() {\n  Serial.begin(9600);\n}\n\nvoid loop() {\n  char k = pad.getKey();\n  if (k) Serial.println(k);\n  delay(5);\n}\n";
    let u = avr(&mut b, c.into());
    b.ties(
        u,
        &[
            ("PD2 2", "F1"),
            ("PD3 ~3", "F2"),
            ("PD4 4", "F3"),
            ("PD5 ~5", "F4"),
            ("PD6 ~6", "C1"),
            ("PD7 7", "C2"),
            ("PB0 8", "C3"),
            ("~9 PB1", "C4"),
        ],
    );
    let k = b.p("keypad", 30, 10, 0, &[]);
    let d = parts::get("keypad").unwrap();
    for (i, n) in ["F1", "F2", "F3", "F4", "C1", "C2", "C3", "C4"].iter().enumerate() {
        let nm = d.pin_name(i);
        b.tie(k, &nm, n);
    }
    v.push(b.done(
        "keypad",
        "mcu",
        ("Teclado 4×4", "Presiona una tecla y sale en el puerto serie"),
        ("4×4 keypad", "Press a key and it appears on the serial port"),
    ));
    let mut b = B::new("");
    for (i, n) in ["A", "B", "C"].iter().enumerate() {
        let q = b.p("logicin", 4, 4 + 4 * i as i32, 0, &[("name", n)]);
        let _ = q;
    }
    b.p("and", 12, 5, 0, &[]);
    b.p("not", 12, 12, 0, &[]);
    b.p("or", 20, 8, 0, &[]);
    b.p("probe", 26, 8, 0, &[("name", "F")]);
    b.w((6, 4), (10, 4))
        .w((6, 8), (10, 6))
        .w((6, 12), (10, 12))
        .w((14, 5), (18, 7))
        .w((14, 12), (18, 9))
        .w((22, 8), (24, 8));
    v.push(b.done(
        "logic3",
        "digital",
        ("Lógica combinacional", "F = A·B + C̄. Pide su tabla de verdad en Instrumentos"),
        ("Combinational logic", "F = A·B + C̄. Get its truth table in Instruments"),
    ));
    v.extend(crate::examples_control::list());
    v.extend(crate::examples_theory::list());
    v.extend(crate::examples_logic::list());
    v
}
