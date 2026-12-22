//! Language behaviour of the interpreter, checked through what a program prints.
use cs_core::{
    parts,
    parts::{Dev, Drive},
};
use cs_mcu::{run, Input, Output};
use std::rc::Rc;
fn go(chip: &str, code: &str) -> Output {
    let c = parts::get(chip).unwrap().chip.clone().unwrap();
    run(&c, &Input { code: code.into(), end: 1.0, ..Default::default() })
}
fn out(chip: &str, body: &str) -> String {
    let o = go(chip, body);
    assert!(o.error.is_none(), "{:?}\n{body}", o.error);
    o.serial.iter().map(|s| s.1.clone()).collect::<Vec<_>>().join("|")
}
fn one(chip: &str, stm: &str) -> String {
    out(chip, &format!("void setup() {{ {stm} while (1) delay(1000); }} void loop() {{}}"))
}
#[test]
fn integers_have_the_width_of_the_chip() {
    assert_eq!(one("atmega328p", "int a = 32767; a++; Serial.println(a);"), "-32768");
    assert_eq!(one("esp32", "int a = 32767; a++; Serial.println(a);"), "32768");
    assert_eq!(one("atmega328p", "long a = 300 * 300; Serial.println(a);"), "24464");
    assert_eq!(one("atmega328p", "long a = 300L * 300; Serial.println(a);"), "90000");
    assert_eq!(one("atmega328p", "byte b = 250; b += 10; Serial.println(b);"), "4");
    assert_eq!(one("atmega328p", "unsigned int u = 0; u--; Serial.println(u);"), "65535");
    assert_eq!(
        one(
            "atmega328p",
            "Serial.println(7 / 2); Serial.println(7 / 2.0); Serial.println(-7 % 3); Serial.println(7.9);"
        ),
        "3|3.50|-1|7.90"
    );
    assert_eq!(one("esp32", "uint8_t x = 200; int8_t y = x; Serial.println(y + 0); Serial.println(x >> 3); Serial.println(1UL << 31);"), "-56|25|2147483648")
}
#[test]
fn structs_enums_pointers_arrays() {
    assert_eq!(out("esp32", "struct P { int x; float y; }; enum Color { ROJO, VERDE = 5, AZUL }; P ps[2] = {{1, 2.5}, {3, 4.5}}; int g[2][3] = {{1,2,3},{4,5,6}}; void mv(P &p, int d) { p.x += d; } void mp(P *p) { p->y *= 2; } int total(int *a, int n) { int s = 0; for (int i = 0; i < n; i++) s += a[i]; return s; } void setup() { mv(ps[1], 10); mp(&ps[0]); Serial.println(ps[1].x); Serial.println(ps[0].y); Serial.println(AZUL); Serial.println(g[1][2]); int v[] = {1,2,3,4}; Serial.println(total(v, sizeof(v) / sizeof(v[0]))); int *q = v + 1; Serial.println(*q++); Serial.println(*q); Serial.println(q - v); } void loop() { delay(500); }"), "13|5.00|6|6|10|2|3|2");
    assert_eq!(out("atmega328p", "typedef struct { byte a; int b[3]; } T; T t = { .a = 7, .b = {1, 2, 3} }; int cuenta() { static int n = 0; n++; return n; } void byval(T x) { x.a = 1; Serial.println(x.b[2]); } void setup() { cuenta(); cuenta(); Serial.println(cuenta()); T u = t; u.b[1] = 9; Serial.println(t.b[1]); Serial.println(u.b[1]); byval(t); Serial.println(t.a); } void loop() { delay(500); }"), "3|2|9|3|7");
}
#[test]
fn control_flow_and_macros() {
    assert_eq!(out("atmega328p", "#define CUADRADO(x) ((x) * (x))\n#define N 3\n#ifdef __AVR__\n#define M 1\n#else\n#define M 2\n#endif\nvoid setup() { for (int i = 0; i < N; i++) { if (i == 1) continue; Serial.print(CUADRADO(i + 1)); Serial.print(','); } int k = 2; switch (k) { case 1: Serial.print(\"uno\"); break; case 2: Serial.print(\"dos\"); case 3: Serial.print(\"tres\"); break; default: Serial.print(\"x\"); } do { k--; } while (k > 0); Serial.println(k); Serial.println(M); int s = 0; int v[] = {5, 6}; for (int x : v) s += x; Serial.println(s); Serial.println(true ? 'a' : 'b'); }\nvoid loop() { delay(100); }"), "1,9,dostres0|1|11|a")
}
#[test]
fn text_functions() {
    assert_eq!(one("esp32", "String s = \"Hola\"; s += \" \"; s += 42; Serial.println(s); Serial.println(s.length()); Serial.println(s.substring(0, 4).indexOf('l')); char b[32]; sprintf(b, \"%05.2f|%-4d|%04X|%s|%c\", 3.14159, 7, 0xAB, \"ok\", 'z'); Serial.println(b); Serial.println(strlen(b)); Serial.println(String(3.14159, 3)); Serial.println(255, HEX); Serial.println(5, BIN); Serial.println(\"12abc\" + String(1)); Serial.println(atoi(\"99x\") + 1); s.toUpperCase(); Serial.println(s == \"HOLA 42\"); Serial.printf(\"%d%%\\n\", 50);"), "Hola 42|7|2|03.14|7   |00AB|ok|z|20|3.142|FF|101|12abc1|100|1|50%")
}
#[test]
fn mistakes_are_explained_with_their_line() {
    for (code, line, has) in [
        ("void setup() {\n  int a = 5\n  a++;\n}\nvoid loop(){}", 2, ";"),
        ("void setup() {\n  pinMod(13, OUTPUT);\n}\nvoid loop(){}", 2, "pinMode"),
        ("void setup() {\n  x = 5;\n}\nvoid loop(){}", 2, "x"),
        ("void setup() {\n  if (1) {\n}\nvoid loop(){}", 1, "cierra"),
        ("void setup() {\n\n  int a[2];\n  int z = 0;\n  a[0] = 5 / z;\n}\nvoid loop(){}", 5, "cero"),
        ("int f(int n) { return f(n + 1); }\nvoid setup() {\n  f(1);\n}\nvoid loop(){}", 1, "anidadas"),
        ("void setup() {\n  WiFi.begin(1);\n}\nvoid loop(){}", 2, "red y Bluetooth"),
        ("WiFiClient red;\nvoid setup() {}\nvoid loop(){}", 1, "red y Bluetooth"),
        ("void setup() {\n  digitalWrite(99, HIGH);\n}\nvoid loop(){}", 2, "99"),
    ] {
        let e = go("atmega328p", code).error.expect(code);
        println!("{e:?}");
        assert!(e.0.contains(has), "{e:?}");
        assert_eq!(e.1, line, "{e:?}")
    }
}
#[test]
fn loops_without_delay_still_end() {
    let t = std::time::Instant::now();
    let o = go(
        "esp32",
        "volatile bool x = false; void setup() { pinMode(2, OUTPUT); while (!x) {} } void loop() {}",
    );
    assert!(o.error.is_none());
    assert!(t.elapsed().as_secs() < 8);
    let o = go(
        "atmega328p",
        "void setup() { pinMode(13, OUTPUT); } void loop() { digitalWrite(13, millis() % 200 < 100); }",
    );
    assert!(o.error.is_none());
    assert_eq!(o.pins[&13].iter().filter(|x| x.1 == Drive::High).count(), 5)
}
#[test]
fn registers() {
    let o = go("attiny85", "#include <avr/io.h>\nint main(void) { DDRB |= (1 << PB0); while (1) { PORTB ^= _BV(PB0); _delay_ms(100); } }");
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(o.pins[&0].iter().filter(|x| x.1 == Drive::High).count(), 5);
    let o = go("pic16f877a", "void main(void) { TRISB = 0; TRISCbits.TRISC2 = 0; PR2 = 249; CCPR1L = 125; CCP1CON = 0x0C; T2CON = 0x05; while (1) { RB3 = !RB3; __delay_ms(100); } }");
    assert!(o.error.is_none(), "{:?}", o.error);
    assert!(
        matches!(o.pins[&18].last().unwrap().1, Drive::Pwm(d, f) if (d - 0.5).abs() < 1e-9 && (f - 1000.0).abs() < 1.0),
        "{:?}",
        o.pins[&18]
    );
    assert_eq!(o.pins[&11].iter().filter(|x| x.1 == Drive::High).count(), 5)
}
#[test]
fn serial_input_and_interrupts() {
    let c = parts::get("atmega328p").unwrap().chip.clone().unwrap();
    let q = Input { code: "void setup() { Serial.begin(9600); } void loop() { if (Serial.available()) { String s = Serial.readStringUntil('\\n'); Serial.print('['); Serial.print(s); Serial.println(']'); } }".into(), end: 1.0, rx: b"hola\n".iter().enumerate().map(|(i, c)| (0.1 + i as f64 * 1e-3, *c)).collect(), ..Default::default() };
    let o = run(&c, &q);
    assert_eq!(o.serial[0].1, "[hola]");
    let t: Vec<f64> = (0..=1000).map(|i| i as f64 * 1e-3).collect();
    let v: Vec<f64> = t.iter().map(|t| if (t * 10.0).fract() < 0.5 { 5.0 } else { 0.0 }).collect();
    let q = Input { code: "volatile int n = 0; void f() { n++; } void setup() { pinMode(2, INPUT); attachInterrupt(digitalPinToInterrupt(2), f, FALLING); delay(995); Serial.println(n); } void loop() { delay(1); }".into(), end: 1.0, t: Some(Rc::new(t)), pv: [(2u16, Rc::new(v))].into(), ..Default::default() };
    let o = run(&c, &q);
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(o.serial[0].1, "10")
}
#[test]
fn libraries() {
    let c = parts::get("esp32").unwrap().chip.clone().unwrap();
    let q = Input { code: "#include <DHT.h>\n#include <AccelStepper.h>\n#include <EEPROM.h>\nDHT d(4, DHT22); AccelStepper m(AccelStepper::DRIVER, 16, 17); struct C { int a; float b; };\nvoid setup() { d.begin(); Serial.println(d.readTemperature(), 1); m.setMaxSpeed(400); m.setAcceleration(2000); m.moveTo(50); m.runToPosition(); Serial.println(m.currentPosition()); C c = {4, 2.5}; EEPROM.put(0, c); C e; EEPROM.get(0, e); Serial.println(e.b); ledcAttach(18, 5000, 10); ledcWrite(18, 256); while (1) delay(100); } void loop() {}".into(), end: 1.0, devs: vec![Dev::Dht { pin: 4, t: 21.5, h: 40.0 }], ..Default::default() };
    let o = run(&c, &q);
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(o.serial.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["21.5", "50", "2.50"]);
    assert_eq!(o.pins[&16].iter().filter(|x| x.1 == Drive::High).count(), 50);
    assert!(matches!(o.pins[&18].last().unwrap().1, Drive::Pwm(d, _) if (d - 0.25).abs() < 1e-9))
}
#[test]
fn every_starter_program_runs() {
    let ids: Vec<String> =
        parts::with(|r| r.defs.values().filter(|d| d.chip.is_some()).map(|d| d.id.to_string()).collect());
    assert!(ids.len() >= 14);
    for id in &ids {
        let c = parts::get(id).unwrap().chip.clone().unwrap();
        for (n, code) in (c.sketches)() {
            let o = go(id, &code);
            assert!(o.error.is_none(), "{id} / {n}: {:?}", o.error)
        }
    }
}
