//! Chips added after the first seven. Same recipe as in `micros.rs`: the pins in the order of the real
//! package, then the data of the `Chip`.
use super::*;

/// Pins of one 8-bit port, `n` of them from gpio `a`.
fn port(a: i32, n: i32) -> [i32; 8] {
    std::array::from_fn(|i| if (i as i32) < n { a + i as i32 } else { -1 })
}
/// What the PICs share.
fn pic(c: &mut Chip) {
    c.core = "pic";
    c.int_bits = 16;
    c.iq = 4e-3;
    c.ipin = 0.025;
    c.mhz = 4.0;
}
fn analog(c: &mut Chip, pins: &[u16]) {
    c.adc = pins.to_vec();
    for (i, p) in pins.iter().enumerate() {
        c.consts.insert(format!("A{i}"), i as i64);
        c.adc_map.insert(i as i64, *p);
    }
}
fn esp(c: &mut Chip) {
    c.core = "esp32";
    c.vnom = 3.3;
    c.vmin = 3.0;
    c.vmax = 3.6;
    c.iq = 0.04;
    for o in &c.io {
        c.consts.insert(format!("GPIO_NUM_{}", o.0), o.0 as i64);
    }
    c.adc_bits = 12;
    c.adc_hw = 12;
    c.pwm_all = 1000.0;
    c.i2c = (8, 9);
}

pub(super) fn defs() -> Vec<Def> {
    vec![
        mega(),
        m32("atmega32", "ATmega32"),
        m32("atmega16", "ATmega16"),
        pic887(),
        pic628(),
        pic4550(),
        s3(),
        c3(),
        f411(),
    ]
}

fn mega() -> Def {
    build(
        Spec {
            id: "atmega2560",
            name: "ATmega2560",
            hw: 0,
            l: vec![
                ("PG5 4", Io(4)),
                ("PE0 0", Io(0)),
                ("PE1 1", Io(1)),
                ("PE2", Io(70)),
                ("PE3 5", Io(5)),
                ("PE4 2", Io(2)),
                ("PE5 3", Io(3)),
                ("PE6", Io(71)),
                ("PE7", Io(72)),
                ("VCC", Vcc),
                ("GND", Gnd),
                ("PH0 17", Io(17)),
                ("PH1 16", Io(16)),
                ("PH2", Io(73)),
                ("PH3 6", Io(6)),
                ("PH4 7", Io(7)),
                ("PH5 8", Io(8)),
                ("PH6 9", Io(9)),
                ("PB0 53", Io(53)),
                ("PB1 52", Io(52)),
                ("PB2 51", Io(51)),
                ("PB3 50", Io(50)),
                ("PB4 10", Io(10)),
                ("PB5 11", Io(11)),
                ("PB6 12", Io(12)),
            ],
            b: vec![
                ("13", Io(13)),
                ("PH7", Io(74)),
                ("PG3", Io(75)),
                ("PG4", Io(76)),
                ("RST", Rst),
                ("VCC", Vcc),
                ("GND", Gnd),
                ("XT2", Nc),
                ("XT1", Nc),
                ("49", Io(49)),
                ("48", Io(48)),
                ("47", Io(47)),
                ("46", Io(46)),
                ("45", Io(45)),
                ("44", Io(44)),
                ("43", Io(43)),
                ("42", Io(42)),
                ("21", Io(21)),
                ("20", Io(20)),
                ("19", Io(19)),
                ("18", Io(18)),
                ("PD4", Io(77)),
                ("PD5", Io(78)),
                ("PD6", Io(79)),
                ("38", Io(38)),
            ],
            // from the top down
            r: vec![
                ("PA3 25", Io(25)),
                ("PA4 26", Io(26)),
                ("PA5 27", Io(27)),
                ("PA6 28", Io(28)),
                ("PA7 29", Io(29)),
                ("PG2 39", Io(39)),
                ("PJ6", Io(84)),
                ("PJ5", Io(83)),
                ("PJ4", Io(82)),
                ("PJ3", Io(81)),
                ("PJ2", Io(80)),
                ("PJ1 14", Io(14)),
                ("PJ0 15", Io(15)),
                ("GND", Gnd),
                ("VCC", Vcc),
                ("PC7 30", Io(30)),
                ("PC6 31", Io(31)),
                ("PC5 32", Io(32)),
                ("PC4 33", Io(33)),
                ("PC3 34", Io(34)),
                ("PC2 35", Io(35)),
                ("PC1 36", Io(36)),
                ("PC0 37", Io(37)),
                ("PG1 40", Io(40)),
                ("PG0 41", Io(41)),
            ],
            t: vec![
                ("AVC", Vcc),
                ("GND", Gnd),
                ("ARF", Nc),
                ("A0", Io(54)),
                ("A1", Io(55)),
                ("A2", Io(56)),
                ("A3", Io(57)),
                ("A4", Io(58)),
                ("A5", Io(59)),
                ("A6", Io(60)),
                ("A7", Io(61)),
                ("A8", Io(62)),
                ("A9", Io(63)),
                ("A10", Io(64)),
                ("A11", Io(65)),
                ("A12", Io(66)),
                ("A13", Io(67)),
                ("A14", Io(68)),
                ("A15", Io(69)),
                ("GND", Gnd),
                ("VCC", Vcc),
                ("PJ7", Io(85)),
                ("22", Io(22)),
                ("23", Io(23)),
                ("24", Io(24)),
            ],
        },
        |c| {
            c.ports = vec![
                ('A', port(22, 8)),
                ('B', [53, 52, 51, 50, 10, 11, 12, 13]),
                ('C', [37, 36, 35, 34, 33, 32, 31, 30]),
                ('D', [21, 20, 19, 18, 77, 78, 79, 38]),
                ('E', [0, 1, 70, 5, 2, 3, 71, 72]),
                ('F', port(54, 8)),
                ('G', [41, 40, 39, 75, 76, 4, -1, -1]),
                ('H', [17, 16, 73, 6, 7, 8, 9, 74]),
                ('J', [15, 14, 80, 81, 82, 83, 84, 85]),
                ('K', port(62, 8)),
                ('L', [49, 48, 47, 46, 45, 44, 43, 42]),
            ];
            avr(c);
            c.vmin = 4.5;
            c.iq = 0.02;
            for i in 0..16 {
                c.consts.insert(format!("A{i}"), 54 + i);
                c.adc_map.insert(i, 54 + i as u16);
            }
            c.consts.insert("LED_BUILTIN".into(), 13);
            c.adc = seq(54..70);
            c.adc_hint = "A0–A15";
            for p in (2..14).chain(44..47) {
                c.pwm.insert(p, if p == 4 || p == 13 { 980.0 } else { 490.0 });
            }
            c.i2c = (20, 21);
            c.sketches = || {
                vec![
                    blink("13", 500),
                    button("2", "13"),
                    fade("9"),
                    knob("A0", "9", 1023, "Servo.h"),
                    sweep("9", "Servo.h"),
                    sonar("13", "11", "7"),
                    sensor("A8", "5.0", 1023),
                    lcd(),
                    i2c_lcd(),
                    dht("2"),
                    neo("6"),
                    interrupt("18", "13"),
                    avr_c('B', 7),
                    mega_timer(),
                    avr_uart(),
                ]
            }
        },
    )
}

/// ATmega16 and ATmega32: the same package and registers, with different memory.
/// Pins are numbered as in MightyCore, which is how the Arduino environment programs them.
fn m32(id: &'static str, name: &'static str) -> Def {
    build(
        Spec {
            id,
            name,
            hw: 5,
            t: vec![],
            b: vec![],
            l: vec![
                ("PB0 0", Io(0)),
                ("PB1 1", Io(1)),
                ("PB2 INT2", Io(2)),
                ("PB3 ~3", Io(3)),
                ("PB4 4", Io(4)),
                ("PB5 5", Io(5)),
                ("PB6 6", Io(6)),
                ("PB7 7", Io(7)),
                ("RST", Rst),
                ("VCC", Vcc),
                ("GND", Gnd),
                ("XTAL2", Nc),
                ("XTAL1", Nc),
                ("PD0 RX", Io(8)),
                ("PD1 TX", Io(9)),
                ("PD2 INT0", Io(10)),
                ("PD3 INT1", Io(11)),
                ("PD4 ~12", Io(12)),
                ("PD5 ~13", Io(13)),
                ("PD6 14", Io(14)),
            ],
            r: vec![
                ("A0 PA0", Io(24)),
                ("A1 PA1", Io(25)),
                ("A2 PA2", Io(26)),
                ("A3 PA3", Io(27)),
                ("A4 PA4", Io(28)),
                ("A5 PA5", Io(29)),
                ("A6 PA6", Io(30)),
                ("A7 PA7", Io(31)),
                ("AREF", Nc),
                ("GND", Gnd),
                ("AVCC", Vcc),
                ("23 PC7", Io(23)),
                ("22 PC6", Io(22)),
                ("21 PC5", Io(21)),
                ("20 PC4", Io(20)),
                ("19 PC3", Io(19)),
                ("18 PC2", Io(18)),
                ("SDA PC1", Io(17)),
                ("SCL PC0", Io(16)),
                ("~15 PD7", Io(15)),
            ],
        },
        |c| {
            c.ports = vec![('A', port(24, 8)), ('B', port(0, 8)), ('C', port(16, 8)), ('D', port(8, 8))];
            avr(c);
            c.vmin = 4.5;
            c.iq = 0.012;
            for i in 0..8 {
                c.consts.insert(format!("A{i}"), 24 + i);
                c.adc_map.insert(i, 24 + i as u16);
            }
            c.consts.insert("LED_BUILTIN".into(), 0);
            c.adc = seq(24..32);
            c.adc_hint = "PA0–PA7";
            for (p, f) in [(3, 980.0), (12, 490.0), (13, 490.0), (15, 490.0)] {
                c.pwm.insert(p, f);
            }
            c.i2c = (17, 16);
            c.sketches = || {
                vec![
                    avr_c('B', 0),
                    m32_ctc(),
                    m32_pwm(),
                    m32_adc(),
                    m32_int(),
                    m32_uart(),
                    blink("0", 500),
                    button("10", "0"),
                    fade("13"),
                    i2c_lcd(),
                ]
            }
        },
    )
}

fn pic887() -> Def {
    build(
        Spec {
            id: "pic16f887",
            name: "PIC16F887",
            hw: 5,
            t: vec![],
            b: vec![],
            l: vec![
                ("MCLR", Rst),
                ("RA0 AN0", Io(0)),
                ("RA1 AN1", Io(1)),
                ("RA2 AN2", Io(2)),
                ("RA3 AN3", Io(3)),
                ("RA4", Io(4)),
                ("RA5 AN4", Io(5)),
                ("RE0 AN5", Io(32)),
                ("RE1 AN6", Io(33)),
                ("RE2 AN7", Io(34)),
                ("VDD", Vcc),
                ("VSS", Gnd),
                ("RA7", Io(7)),
                ("RA6", Io(6)),
                ("RC0", Io(16)),
                ("RC1 ~", Io(17)),
                ("RC2 ~", Io(18)),
                ("RC3 SCL", Io(19)),
                ("RD0", Io(24)),
                ("RD1", Io(25)),
            ],
            r: vec![
                ("RB7", Io(15)),
                ("RB6", Io(14)),
                ("AN13 RB5", Io(13)),
                ("AN11 RB4", Io(12)),
                ("AN9 RB3", Io(11)),
                ("AN8 RB2", Io(10)),
                ("AN10 RB1", Io(9)),
                ("AN12 RB0", Io(8)),
                ("VDD", Vcc),
                ("VSS", Gnd),
                ("RD7", Io(31)),
                ("RD6", Io(30)),
                ("RD5", Io(29)),
                ("RD4", Io(28)),
                ("RX RC7", Io(23)),
                ("TX RC6", Io(22)),
                ("RC5", Io(21)),
                ("SDA RC4", Io(20)),
                ("RD3", Io(27)),
                ("RD2", Io(26)),
            ],
        },
        |c| {
            pic(c);
            c.vmin = 2.0;
            c.ports = vec![
                ('A', port(0, 8)),
                ('B', port(8, 8)),
                ('C', port(16, 8)),
                ('D', port(24, 8)),
                ('E', port(32, 3)),
            ];
            analog(c, &[0, 1, 2, 3, 5, 32, 33, 34, 10, 11, 9, 12, 8, 13]);
            c.adc_hint = "AN0–AN13";
            c.pwm = HashMap::from([(17, 1000.0), (18, 1000.0)]);
            c.i2c = (20, 19);
            c.sketches = || vec![pic_blink(), pic887_adc(), pic887_button(), pic_timer()]
        },
    )
}

fn pic628() -> Def {
    build(
        Spec {
            id: "pic16f628a",
            name: "PIC16F628A",
            hw: 4,
            t: vec![],
            b: vec![],
            l: vec![
                ("RA2", Io(2)),
                ("RA3", Io(3)),
                ("RA4", Io(4)),
                ("MCLR", Rst),
                ("VSS", Gnd),
                ("RB0 INT", Io(8)),
                ("RB1 RX", Io(9)),
                ("RB2 TX", Io(10)),
                ("RB3 ~", Io(11)),
            ],
            r: vec![
                ("RA1", Io(1)),
                ("RA0", Io(0)),
                ("RA7", Io(7)),
                ("RA6", Io(6)),
                ("VDD", Vcc),
                ("RB7", Io(15)),
                ("RB6", Io(14)),
                ("RB5", Io(13)),
                ("RB4", Io(12)),
            ],
        },
        |c| {
            pic(c);
            c.vmin = 3.0;
            c.ports = vec![('A', [0, 1, 2, 3, 4, -1, 6, 7]), ('B', port(8, 8))];
            c.adc_hw = 0;
            c.adc_hint = "—";
            c.pwm = HashMap::from([(11, 1000.0)]);
            c.sketches = || vec![pic_blink(), pic628_button(), pic_timer()]
        },
    )
}

fn pic4550() -> Def {
    build(
        Spec {
            id: "pic18f4550",
            name: "PIC18F4550",
            hw: 5,
            t: vec![],
            b: vec![],
            l: vec![
                ("MCLR", Rst),
                ("RA0 AN0", Io(0)),
                ("RA1 AN1", Io(1)),
                ("RA2 AN2", Io(2)),
                ("RA3 AN3", Io(3)),
                ("RA4", Io(4)),
                ("RA5 AN4", Io(5)),
                ("RE0 AN5", Io(32)),
                ("RE1 AN6", Io(33)),
                ("RE2 AN7", Io(34)),
                ("VDD", Vcc),
                ("VSS", Gnd),
                ("OSC1", Nc),
                ("RA6", Io(6)),
                ("RC0", Io(16)),
                ("RC1 ~", Io(17)),
                ("RC2 ~", Io(18)),
                ("VUSB", Nc),
                ("RD0", Io(24)),
                ("RD1", Io(25)),
            ],
            r: vec![
                ("RB7", Io(15)),
                ("RB6", Io(14)),
                ("RB5", Io(13)),
                ("AN11 RB4", Io(12)),
                ("AN9 RB3", Io(11)),
                ("AN8 RB2", Io(10)),
                ("SCL RB1", Io(9)),
                ("SDA RB0", Io(8)),
                ("VDD", Vcc),
                ("VSS", Gnd),
                ("RD7", Io(31)),
                ("RD6", Io(30)),
                ("RD5", Io(29)),
                ("RD4", Io(28)),
                ("RX RC7", Io(23)),
                ("TX RC6", Io(22)),
                ("D+ RC5", Io(21)),
                ("D− RC4", Io(20)),
                ("RD3", Io(27)),
                ("RD2", Io(26)),
            ],
        },
        |c| {
            pic(c);
            c.vmin = 4.2;
            c.iq = 0.01;
            c.mhz = 8.0;
            c.in_only = vec![20, 21];
            c.ports = vec![
                ('A', port(0, 7)),
                ('B', port(8, 8)),
                ('C', [16, 17, 18, -1, 20, 21, 22, 23]),
                ('D', port(24, 8)),
                ('E', port(32, 3)),
            ];
            analog(c, &[0, 1, 2, 3, 5, 32, 33, 34, 10, 11, 9, 12, 8]);
            c.adc_hint = "AN0–AN12";
            c.pwm = HashMap::from([(17, 1000.0), (18, 1000.0)]);
            c.i2c = (8, 9);
            c.sketches = || vec![pic18_blink(), pic18_adc(), pic18_button(), pic18_timer()]
        },
    )
}

fn s3() -> Def {
    build(
        Spec {
            id: "esp32s3",
            name: "ESP32-S3",
            hw: 0,
            l: vec![
                ("GND", Gnd),
                ("3V3", Vcc),
                ("EN", Rst),
                ("IO4", Io(4)),
                ("IO5", Io(5)),
                ("IO6", Io(6)),
                ("IO7", Io(7)),
                ("IO15", Io(15)),
                ("IO16", Io(16)),
                ("IO17", Io(17)),
                ("IO18", Io(18)),
                ("IO8", Io(8)),
                ("IO19", Io(19)),
                ("IO20", Io(20)),
            ],
            b: vec![
                ("3", Io(3)),
                ("46", Io(46)),
                ("9", Io(9)),
                ("10", Io(10)),
                ("11", Io(11)),
                ("12", Io(12)),
                ("13", Io(13)),
                ("14", Io(14)),
                ("21", Io(21)),
                ("47", Io(47)),
                ("48", Io(48)),
                ("45", Io(45)),
            ],
            r: vec![
                ("GND", Gnd),
                ("IO1", Io(1)),
                ("IO2", Io(2)),
                ("TX 43", Io(43)),
                ("RX 44", Io(44)),
                ("IO42", Io(42)),
                ("IO41", Io(41)),
                ("IO40", Io(40)),
                ("IO39", Io(39)),
                ("IO38", Io(38)),
                ("IO37", Io(37)),
                ("IO36", Io(36)),
                ("IO35", Io(35)),
                ("IO0", Io(0)),
            ],
            t: vec![],
        },
        |c| {
            esp(c);
            c.mhz = 240.0;
            for i in 0..20 {
                c.consts.insert(format!("A{i}"), 1 + i);
            }
            c.adc = seq(1..21);
            c.adc_hint = "GPIO 1–20";
            c.sketches = || {
                vec![
                    blink("2", 300),
                    esp_idf(),
                    button("4", "2"),
                    fade("2"),
                    knob("5", "18", 4095, "ESP32Servo.h"),
                    sensor("5", "3.3", 4095),
                    oled(),
                    dht("4"),
                    neo("48"),
                    interrupt("4", "2"),
                    esp_timer(),
                    esp_tasks(),
                ]
            }
        },
    )
}

fn c3() -> Def {
    build(
        Spec {
            id: "esp32c3",
            name: "ESP32-C3",
            hw: 4,
            t: vec![],
            b: vec![],
            l: vec![
                ("3V3", Vcc),
                ("EN", Rst),
                ("IO4", Io(4)),
                ("IO5", Io(5)),
                ("IO6", Io(6)),
                ("IO7", Io(7)),
                ("IO8 SDA", Io(8)),
                ("IO9 SCL", Io(9)),
                ("GND", Gnd),
            ],
            r: vec![
                ("IO0", Io(0)),
                ("IO1", Io(1)),
                ("IO2", Io(2)),
                ("IO3", Io(3)),
                ("IO19", Io(19)),
                ("IO18", Io(18)),
                ("TX 21", Io(21)),
                ("RX 20", Io(20)),
                ("IO10", Io(10)),
            ],
        },
        |c| {
            esp(c);
            c.iq = 0.03;
            c.mhz = 160.0;
            for i in 0..6 {
                c.consts.insert(format!("A{i}"), i);
            }
            c.adc = seq(0..6);
            c.adc_hint = "GPIO 0–5";
            c.sketches = || {
                vec![
                    blink("2", 300),
                    esp_idf(),
                    button("4", "2"),
                    fade("2"),
                    knob("3", "5", 4095, "ESP32Servo.h"),
                    sensor("3", "3.3", 4095),
                    oled(),
                    dht("4"),
                    neo("10"),
                    interrupt("4", "2"),
                    esp_timer(),
                    esp_tasks(),
                ]
            }
        },
    )
}

fn f411() -> Def {
    build(
        Spec {
            id: "stm32f411",
            name: "STM32F411CE",
            hw: 0,
            l: vec![
                ("VBAT", Vcc),
                ("PC13", Io(45)),
                ("PC14", Io(46)),
                ("PC15", Io(47)),
                ("OSCI", Nc),
                ("OSCO", Nc),
                ("NRST", Rst),
                ("VSSA", Gnd),
                ("VDDA", Vcc),
                ("PA0", Io(0)),
                ("PA1", Io(1)),
                ("PA2", Io(2)),
            ],
            r: vec![
                ("VDD", Vcc),
                ("VSS", Gnd),
                ("PA13", Io(13)),
                ("PA12", Io(12)),
                ("PA11", Io(11)),
                ("PA10", Io(10)),
                ("PA9", Io(9)),
                ("PA8", Io(8)),
                ("PB15", Io(31)),
                ("PB14", Io(30)),
                ("PB13", Io(29)),
                ("PB12", Io(28)),
            ],
            t: vec![
                ("VDD", Vcc),
                ("VSS", Gnd),
                ("PB9", Io(25)),
                ("PB8", Io(24)),
                ("BT0", Nc),
                ("PB7", Io(23)),
                ("PB6", Io(22)),
                ("PB5", Io(21)),
                ("PB4", Io(20)),
                ("PB3", Io(19)),
                ("PA15", Io(15)),
                ("PA14", Io(14)),
            ],
            b: vec![
                ("PA3", Io(3)),
                ("PA4", Io(4)),
                ("PA5", Io(5)),
                ("PA6", Io(6)),
                ("PA7", Io(7)),
                ("PB0", Io(16)),
                ("PB1", Io(17)),
                ("PB2", Io(18)),
                ("PB10", Io(26)),
                ("VCAP", Nc),
                ("VSS", Gnd),
                ("VDD", Vcc),
            ],
        },
        |c| {
            c.core = "stm32";
            c.vnom = 3.3;
            c.vmin = 1.7;
            c.vmax = 3.6;
            c.iq = 0.02;
            c.ipin = 0.025;
            c.mhz = 100.0;
            for i in 0..16 {
                c.consts.insert(format!("PA{i}"), i);
                if i != 11 {
                    c.consts.insert(format!("PB{i}"), 16 + i);
                }
            }
            for i in 13..16 {
                c.consts.insert(format!("PC{i}"), 32 + i);
            }
            for i in 0..8 {
                c.consts.insert(format!("A{i}"), i);
            }
            c.consts.insert("LED_BUILTIN".into(), 45);
            c.adc = vec![0, 1, 2, 3, 4, 5, 6, 7, 16, 17];
            c.adc_hw = 12;
            c.adc_hint = "PA0–PA7, PB0, PB1";
            for p in [0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 15, 16, 17, 19, 20, 21, 22, 23, 24, 25, 26] {
                c.pwm.insert(p, 1000.0);
            }
            c.i2c = (23, 22);
            c.tol5 = (8..16).chain(18..32).collect();
            c.sketches = || {
                let mut h = hal();
                h.1 = h.1.replace("stm32f1xx", "stm32f4xx");
                vec![
                    blink("PC13", 300),
                    button("PB12", "PC13"),
                    fade("PA8"),
                    knob("PA0", "PA8", 1023, "Servo.h"),
                    sensor("PA0", "3.3", 1023),
                    h,
                    f4_regs(),
                    oled(),
                    interrupt("PB12", "PC13"),
                ]
            }
        },
    )
}

// ---------- starter programs ----------
fn mega_timer() -> Sk {
    sk("Timer 3 en CTC (registros)", "Timer 3 in CTC (registers)", format!("// {}\n#include <avr/io.h>\n#include <avr/interrupt.h>\n\nISR(TIMER3_COMPA_vect) {{\n  PORTB ^= (1 << PB7);\n}}\n\nint main(void) {{\n  DDRB |= (1 << DDB7);\n  TCCR3A = 0;\n  TCCR3B = (1 << WGM32) | (1 << CS32);   // CTC, 16 MHz / 256\n  OCR3A = 6249;                          // 100 ms\n  TIMSK3 = (1 << OCIE3A);\n  sei();\n  while (1) {{ }}\n}}\n", t("Un LED en PB7 (pin 13) cambia cada 100 ms sin usar delay", "An LED on PB7 (pin 13) toggles every 100 ms without delay")))
}
const XC8: &str = "#include <xc.h>\n#define _XTAL_FREQ 4000000\n\n";
const XC18: &str = "#include <xc.h>\n#define _XTAL_FREQ 8000000\n\n";
fn pic887_adc() -> Sk {
    sk("Lectura analógica (XC8)", "Analog reading (XC8)", format!("{XC8}void main(void) {{\n  ANSEL = 0x01;           // {}\n  ANSELH = 0x00;\n  TRISA = 0x01;\n  TRISD = 0x00;\n  ADCON1 = 0x80;          // {}\n  ADCON0 = 0x41;          // {}\n  while (1) {{\n    __delay_us(20);\n    ADCON0bits.GO = 1;\n    while (ADCON0bits.GO);\n    int lectura = (ADRESH << 8) | ADRESL;\n    PORTD = lectura >> 2;\n    __delay_ms(20);\n  }}\n}}\n", t("solo AN0 analógica", "only AN0 is analog"), t("justificado a la derecha", "right justified"), t("canal 0, ADC encendido", "channel 0, ADC on")))
}
fn pic887_button() -> Sk {
    sk("Botón y LED (XC8)", "Button and LED (XC8)", format!("{XC8}void main(void) {{\n  ANSEL = 0;               // {}\n  ANSELH = 0;\n  TRISBbits.TRISB0 = 1;\n  OPTION_REGbits.nRBPU = 0;  // {}\n  TRISCbits.TRISC0 = 0;\n  while (1) {{\n    PORTCbits.RC0 = !PORTBbits.RB0;\n    __delay_ms(5);\n  }}\n}}\n", t("todos los pines digitales", "every pin digital"), t("resistencias internas de RB", "pull-ups of port B")))
}
fn pic628_button() -> Sk {
    sk("Botón y LED (XC8)", "Button and LED (XC8)", format!("{XC8}void main(void) {{\n  CMCON = 0x07;            // {}\n  TRISAbits.TRISA0 = 1;\n  TRISBbits.TRISB0 = 0;\n  while (1) {{\n    PORTBbits.RB0 = PORTAbits.RA0;\n    __delay_ms(5);\n  }}\n}}\n", t("apaga los comparadores: RA0 a RA3 digitales", "comparators off: RA0 to RA3 digital")))
}
fn pic18_blink() -> Sk {
    sk("C para XC8", "XC8 C", format!("{XC18}void main(void) {{\n  TRISDbits.TRISD0 = 0;   // {}\n  while (1) {{\n    LATDbits.LATD0 = 1;\n    __delay_ms(250);\n    LATDbits.LATD0 = 0;\n    __delay_ms(250);\n  }}\n}}\n", t("RD0: salida", "RD0: output")))
}
fn pic18_adc() -> Sk {
    sk("Lectura analógica (XC8)", "Analog reading (XC8)", format!("{XC18}void main(void) {{\n  ADCON1 = 0x0E;          // {}\n  ADCON2 = 0x92;          // {}\n  ADCON0 = 0x01;          // {}\n  TRISAbits.TRISA0 = 1;\n  TRISD = 0x00;\n  while (1) {{\n    ADCON0bits.GO = 1;\n    while (ADCON0bits.GO);\n    int lectura = (ADRESH << 8) | ADRESL;\n    LATD = lectura >> 2;\n    __delay_ms(20);\n  }}\n}}\n", t("solo AN0 analógica", "only AN0 is analog"), t("justificado a la derecha, Fosc/32", "right justified, Fosc/32"), t("canal 0, ADC encendido", "channel 0, ADC on")))
}
fn pic18_button() -> Sk {
    sk("Botón y LED (XC8)", "Button and LED (XC8)", format!("{XC18}void main(void) {{\n  ADCON1 = 0x0F;           // {}\n  TRISBbits.TRISB0 = 1;\n  INTCON2bits.RBPU = 0;    // {}\n  TRISDbits.TRISD0 = 0;\n  while (1) {{\n    LATDbits.LATD0 = !PORTBbits.RB0;\n    __delay_ms(5);\n  }}\n}}\n", t("todos los pines digitales", "every pin digital"), t("resistencias internas de RB", "pull-ups of port B")))
}
fn pic18_timer() -> Sk {
    sk("Interrupción de TMR0 (XC8)", "TMR0 interrupt (XC8)", format!("// {}\n{XC18}void __interrupt() isr(void) {{\n  if (INTCONbits.TMR0IF) {{\n    INTCONbits.TMR0IF = 0;\n    TMR0H = 0x3C;            // 65536 - 50000\n    TMR0L = 0xB0;\n    LATDbits.LATD0 ^= 1;\n  }}\n}}\n\nvoid main(void) {{\n  TRISDbits.TRISD0 = 0;\n  T0CON = 0x81;              // 16 bits, Fosc/4, 1:4\n  TMR0H = 0x3C;\n  TMR0L = 0xB0;\n  INTCONbits.TMR0IE = 1;\n  INTCONbits.GIE = 1;\n  while (1) {{ }}\n}}\n", t("RD0 cambia cada 100 ms", "RD0 toggles every 100 ms")))
}
fn f4_regs() -> Sk {
    sk("GPIO con registros", "GPIO with registers", format!("// {}\n#include \"stm32f4xx_hal.h\"\n\nint main(void) {{\n  HAL_Init();\n  RCC->AHB1ENR |= RCC_AHB1ENR_GPIOCEN;   // {}\n  GPIOC->MODER &= ~(3 << 26);\n  GPIOC->MODER |= (1 << 26);             // {}\n  while (1) {{\n    GPIOC->BSRR = 1 << 13;\n    HAL_Delay(200);\n    GPIOC->BSRR = 1 << (13 + 16);\n    HAL_Delay(200);\n  }}\n}}\n", t("LED en PC13, sin HAL_GPIO", "LED on PC13, without HAL_GPIO"), t("reloj del puerto C", "clock of port C"), t("PC13 como salida", "PC13 as output")))
}
fn m32_ctc() -> Sk {
    sk("Timer 1 en CTC (registros)", "Timer 1 in CTC (registers)", format!("// {}\n#include <avr/io.h>\n#include <avr/interrupt.h>\n\nISR(TIMER1_COMPA_vect) {{\n  PORTB ^= (1 << PB0);\n}}\n\nint main(void) {{\n  DDRB |= (1 << PB0);\n  TCCR1B = (1 << WGM12) | (1 << CS12);   // CTC, 16 MHz / 256\n  OCR1A = 6249;                          // 100 ms\n  TIMSK |= (1 << OCIE1A);\n  sei();\n  while (1) {{ }}\n}}\n", t("PB0 cambia cada 100 ms sin usar delay", "PB0 toggles every 100 ms without delay")))
}
fn m32_pwm() -> Sk {
    sk("PWM con registros", "PWM with registers", format!("// {}\n#include <avr/io.h>\n#include <util/delay.h>\n\nint main(void) {{\n  DDRB |= (1 << PB3);\n  TCCR0 = (1 << WGM00) | (1 << WGM01) | (1 << COM01) | (1 << CS01);\n  while (1) {{\n    for (int i = 0; i < 256; i += 5) {{\n      OCR0 = i;\n      _delay_ms(10);\n    }}\n  }}\n}}\n", t("Sube el brillo de un LED en PB3 (OC0)", "Fades up an LED on PB3 (OC0)")))
}
fn m32_adc() -> Sk {
    sk("ADC con registros", "ADC with registers", format!("// {}\n#include <avr/io.h>\n#include <util/delay.h>\n\nint main(void) {{\n  DDRC = 0xFF;\n  ADMUX = (1 << REFS0);                  // AVCC, {} 0\n  ADCSRA = (1 << ADEN) | (1 << ADPS2) | (1 << ADPS1) | (1 << ADPS0);\n  while (1) {{\n    ADCSRA |= (1 << ADSC);\n    while (ADCSRA & (1 << ADSC));\n    PORTC = ADC >> 2;\n    _delay_ms(20);\n  }}\n}}\n", t("Muestra en PORTC los 8 bits altos de PA0", "Shows the top 8 bits of PA0 on PORTC"), t("canal", "channel")))
}
fn m32_int() -> Sk {
    sk("Interrupción externa INT0 (registros)", "External interrupt INT0 (registers)", format!("// {}\n#include <avr/io.h>\n#include <avr/interrupt.h>\n\nISR(INT0_vect) {{\n  PORTB ^= (1 << PB0);\n}}\n\nint main(void) {{\n  DDRB |= (1 << PB0);\n  PORTD |= (1 << PD2);       // {}\n  MCUCR |= (1 << ISC01);     // {}\n  GICR |= (1 << INT0);\n  sei();\n  while (1) {{ }}\n}}\n", t("Un botón entre PD2 y tierra cambia el LED de PB0", "A button between PD2 and ground toggles the LED on PB0"), t("resistencia interna", "pull-up"), t("al bajar", "falling edge")))
}
fn m32_uart() -> Sk {
    sk("UART con registros", "UART with registers", "#include <avr/io.h>\n#include <util/delay.h>\n#define UBRR_9600 (F_CPU / 16 / 9600 - 1)\n\nvoid enviar(char c) {\n  while (!(UCSRA & (1 << UDRE)));\n  UDR = c;\n}\n\nvoid texto(const char *s) {\n  while (*s) enviar(*s++);\n}\n\nint main(void) {\n  UBRRH = UBRR_9600 >> 8;\n  UBRRL = UBRR_9600;\n  UCSRB = (1 << TXEN);\n  UCSRC = (1 << URSEL) | (1 << UCSZ1) | (1 << UCSZ0);\n  while (1) {\n    texto(\"Hola\\n\");\n    _delay_ms(500);\n  }\n}\n".into())
}
