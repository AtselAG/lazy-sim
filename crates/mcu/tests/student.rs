//! Programs a student writes in class, and the slips they make. Each one failed before.
use cs_core::{
    parts::{self, micros::edges, Drive},
    util::{set_lang, Lang},
};
use cs_mcu::{run, Input, Output};
fn go(chip: &str, code: &str, end: f64) -> Output {
    let c = parts::get(chip).unwrap().chip.clone().unwrap();
    run(&c, &Input { code: code.into(), end, ..Default::default() })
}
fn out(chip: &str, code: &str) -> String {
    let o = go(chip, code, 1.0);
    assert!(o.error.is_none(), "{:?}\n{code}", o.error);
    o.serial.iter().map(|s| s.1.clone()).collect::<Vec<_>>().join("|")
}
/// What the statements of setup() print, after some global code.
fn set(chip: &str, before: &str, stm: &str) -> String {
    out(chip, &format!("{before}\nvoid setup() {{ {stm} }} void loop() {{}}"))
}
fn is(chip: &str, before: &str, stm: &str, want: &str) {
    assert_eq!(set(chip, before, stm), want, "{before}\n{stm}")
}
fn fails(chip: &str, code: &str, line: u32, has: &str) {
    let e = go(chip, code, 1.0).error.expect(code);
    assert!(e.0.contains(has) && e.1 == line, "{e:?} instead of line {line}: {has}\n{code}")
}
fn notes(chip: &str, code: &str) -> Vec<(u32, String)> {
    let o = go(chip, code, 1.0);
    assert!(o.error.is_none(), "{:?}\n{code}", o.error);
    o.notes
}
fn hints(chip: &str, code: &str, line: u32, has: &str) {
    let n = notes(chip, code);
    assert!(n.iter().any(|n| n.0 == line && n.1.contains(has)), "{n:?} lacks line {line}: {has}\n{code}")
}
const UNO: &str = "atmega328p";

#[test]
fn constants_size_global_arrays() {
    is(UNO, "const byte ROWS = 4; const byte COLS = 3;\nchar k[ROWS][COLS] = {{'1','2','3'},{'4','5','6'},{'7','8','9'},{'*','0','#'}};\nconst int M = sizeof(k) / sizeof(k[0]); int w[M]; struct Q { int d[COLS]; }; Q q;", "Serial.println(k[1][1]); Serial.println(sizeof(w)); Serial.println(sizeof(q));", "5|8|6");
    is(UNO, "", "const int N = 3; int a[N] = {1, 2, 3}; Serial.println(a[2]);", "3");
    is(UNO, "int dos(); int x = dos(); int dos() { return 2; }", "Serial.println(x);", "2");
}
#[test]
fn single_bits() {
    is(UNO, "", "byte x = 0; bitSet(x, 3); Serial.println(x); bitWrite(x, 0, 1); Serial.println(x, BIN); bitClear(x, 3); bitToggle(x, 1); Serial.println(x); bitSet(PORTB, 5); Serial.println(PORTB); Serial.println(B1010); Serial.println(word(1, 2));", "8|1001|3|32|10|258");
}
#[test]
fn a_loop_without_delay_stays_light() {
    for code in [
        "void setup() { pinMode(13, OUTPUT); } void loop() { digitalWrite(13, HIGH); digitalWrite(13, LOW); }",
        "int c = 0; void setup() { pinMode(13, OUTPUT); } void loop() { digitalWrite(13, c++ % 5 < 2); if (c % 7 == 0) digitalWrite(13, LOW); }",
        "int main() { DDRB = 32; while (1) { PORTB ^= 32; _delay_us(50); } }",
    ] {
        let o = go(UNO, code, 3.0);
        assert!(o.error.is_none(), "{:?}", o.error);
        assert!(edges(&o.pins[&13], 3.0).len() < 4000, "{}", edges(&o.pins[&13], 3.0).len());
        assert!(o.notes.iter().filter(|n| n.1.contains("delay()")).count() == 1, "{:?}", o.notes)
    }
    // the share of time in high is kept, and the pin rests where the program leaves it
    let o = go(UNO, "void setup() { pinMode(13, OUTPUT); for (long i = 0; i < 100000; i++) digitalWrite(13, i & 1); digitalWrite(13, HIGH); } void loop() { delay(100); }", 3.0);
    let p = &o.pins[&13];
    assert!(p.iter().any(|x| matches!(x.1, Drive::Pwm(d, _) if (d - 0.5).abs() < 0.05)), "{p:?}");
    assert_eq!(p.last().unwrap().1, Drive::High);
    assert!(p.windows(2).all(|w| w[0].0 <= w[1].0));
    // a short burst is drawn edge by edge
    let o = go(UNO, "void setup() { pinMode(13, OUTPUT); for (int i = 0; i < 500; i++) { digitalWrite(13, HIGH); digitalWrite(13, LOW); } } void loop() { delay(100); }", 0.007);
    assert_eq!(o.pins[&13].iter().filter(|x| x.1 == Drive::High).count(), 500)
}
#[test]
fn pointers_to_functions() {
    is(UNO, "int suma(int a, int b) { return a + b; } int resta(int a, int b) { return a - b; } int (*op)(int, int) = suma; int usa(int (*f)(int, int), int v) { return f(v, 1); }\nvoid a1() { Serial.println(\"a\"); } void b1() { Serial.println(\"b\"); } void (*t[2])() = {a1, b1}; typedef void (*Fn)(); Fn g = b1;", "Serial.println(op(5, 3)); op = &resta; Serial.println((*op)(5, 3)); Serial.println(usa(suma, 9)); for (int i = 0; i < 2; i++) (*t[i])(); t[0](); g();", "8|2|10|a|b|a|b");
    is(
        UNO,
        "int cmp(const void *a, const void *b) { return *(int *)a - *(int *)b; }",
        "int (*f)(const void *, const void *) = cmp; int m[2][3] = {{1, 2, 3}, {4, 5, 6}}; int (*fila)[3] = &m[1]; Serial.println((*fila)[2]); int q[] = {1, 2}; Serial.println(f(&q[1], &q[0])); int v[] = {3, 1, 2}; qsort(v, 3, sizeof(int), cmp); Serial.println(v[0] * 100 + v[1] * 10 + v[2]);",
        "6|1|123",
    );
}
#[test]
fn memory_is_made_of_bytes() {
    is(UNO, "int a[5] = {1, 2, 3, 4, 5}; int b = 77;", "memset(a, 0, sizeof(a)); Serial.println(a[4]); Serial.println(b); unsigned u; memset(&u, 0xFF, 2); Serial.println(u);", "0|77|65535");
    is("esp32", "int a[3] = {1, 2, 3}; int b[3]; int c = 88;", "memcpy(b, a, sizeof(a)); Serial.println(b[2]); Serial.println(c); uint32_t x = 0x11223344; uint8_t *p = (uint8_t *)&x; Serial.println(p[0], HEX); Serial.println(p[3], HEX); float f = 1.0; Serial.println(*(uint32_t *)&f, HEX);", "3|88|44|11|3F800000");
    is(
        "esp32",
        "struct S { char a; int b; char c; };",
        "Serial.println(sizeof(S)); Serial.println(sizeof(\"hola\"));",
        "12|5",
    );
    is(UNO, "struct S { char a; int b; char c; };", "Serial.println(sizeof(S));", "4");
    is(UNO, "struct R { unsigned a : 3; unsigned b : 7; int c : 4; bool d : 1; };", "R r = {9, 100, -3, 1}; Serial.println(r.a); r.b += 30; Serial.println(r.b); Serial.println(r.c); Serial.println(sizeof(R));", "1|2|-3|2");
    is(UNO, "#include <EEPROM.h>", "EEPROM.put(10, 1234); Serial.println(EEPROM.read(10)); Serial.println(EEPROM.read(11)); EEPROM[3] = 7; Serial.println(EEPROM[3]); int y; EEPROM.get(10, y); Serial.println(y);", "210|4|7|1234");
    is(UNO, "", "byte v[] = {72, 0, 73}; Serial.write(v, 3); Serial.println();", "H\0I");
    is(UNO, "", "int m[2][2] = {1, 2, 3, 4}; Serial.println(m[1][0]);", "3");
}
#[test]
fn small_integers_print_as_numbers() {
    is(UNO, "", "int8_t t = -5; Serial.println(t); Serial.println(String(t)); char c = 65; Serial.println(c); Serial.println(-5, HEX); char b[20]; itoa(-5, b, 2); Serial.println(b);", "-5|-5|A|FFFFFFFB|1111111111111011");
    is("esp32", "", "char c = 200; Serial.println(c > 100); uint64_t a = 0xFFFFFFFFFFFFFFFFULL; Serial.println(a); Serial.println(a >= 1); Serial.println(1LL << 40);", "1|18446744073709551615|1|1099511627776");
    is(UNO, "", "char c = 200; Serial.println(c > 100);", "0");
}
#[test]
fn versions_of_a_function() {
    is(UNO, "int maxi(int a, int b) { return a > b ? a : b; } float maxi(float a, float b) { return a > b ? a : b; } void p(int x) { Serial.println(\"int\"); } void p(const char *s) { Serial.println(s); } void p(int a, int b) { Serial.println(a + b); }", "Serial.println(maxi(2, 3)); Serial.println(maxi(2.5f, 1.0f)); p(1); p(\"z\"); p(1, 2); p('a');", "3|2.50|int|z|3|int");
}
#[test]
fn text_library() {
    is(UNO, "", "char s[] = \"a,b;c\"; for (char *p = strtok(s, \",;\"); p != NULL; p = strtok(NULL, \",;\")) Serial.print(p); Serial.println(); char d[10] = \"ab\"; strncat(d, \"cdef\", 2); Serial.println(d); Serial.println(strrchr(d, 'c') - d); Serial.println(memcmp(\"ab\", \"ac\", 2) < 0); Serial.println(strcasecmp(\"Hola\", \"hOLA\")); Serial.println(strtol(\"ff\", NULL, 16)); ltoa(123456L, d, 10); Serial.println(d); Serial.println(isDigit('5'));", "abc|abcd|2|1|0|255|123456|1");
    is(UNO, "", "String s = \"hola\"; s[0] = 'H'; char b[10]; s.toCharArray(b, 10); Serial.println(b); const char *p = s.c_str(); while (*p) Serial.print(*p++); Serial.println(); for (char c : s) Serial.print(c); Serial.println(); Serial.println(String(\"2.5\").toDouble()); s.setCharAt(1, 'O'); Serial.println(s);", "Hola|Hola|Hola|2.50|HOla");
    is(
        UNO,
        "",
        "Serial.println(INT_MAX); Serial.println(UINT_MAX); Serial.println(LONG_MAX);",
        "32767|65535|2147483647",
    );
}
#[test]
fn structs_that_come_back_and_unions() {
    is("esp32", "struct V { float x, y; }; V suma(V a, V b) { V r = {a.x + b.x, a.y + b.y}; return r; } V par(float a) { return {a, a}; }", "V a = {1, 2}, b = {3, 4}; V c = suma(a, b); Serial.println(c.y); Serial.println(suma(suma(a, b), b).x); a = suma(a, par(1)); Serial.println(a.y);", "6.00|7.00|3.00");
    is("esp32", "struct P { char n[8]; String s; }; P hace(const char *n) { P p; strcpy(p.n, n); p.s = String(n) + \"!\"; return p; }", "P a = hace(\"ana\"); P b = hace(\"leo\"); Serial.println(a.s); Serial.println(b.n); a = b; Serial.println(a.s);", "ana!|leo|leo!");
    is(
        "esp32",
        "union D { float f; uint32_t u; uint8_t b[4]; };",
        "D d; d.f = 1.0; Serial.println(d.u, HEX); Serial.println(d.b[3], HEX); Serial.println(sizeof(D));",
        "3F800000|3F|4",
    );
}
#[test]
fn memory_on_demand() {
    is(UNO, "struct N { int v; struct N *sig; }; N *cab = NULL; void mete(int v) { N *n = (N *)malloc(sizeof(N)); n->v = v; n->sig = cab; cab = n; }", "for (int i = 0; i < 4; i++) mete(i); for (N *p = cab; p; p = p->sig) Serial.print(p->v); Serial.println(); int *a = new int[5]; a[4] = 9; Serial.println(a[4]); delete[] a; Serial.println(malloc(30000) == NULL);", "3210|9|1");
    fails(
        UNO,
        "void setup() {\n  int *p = (int *)malloc(4);\n  free(p);\n  free(p);\n}\nvoid loop() {}",
        4,
        "free()",
    );
}
#[test]
fn jumps() {
    is(UNO, "", "for (int i = 0; i < 3; i++) for (int j = 0; j < 3; j++) { if (i == 1 && j == 1) goto fin; Serial.print(i * 10 + j); Serial.print(' '); } fin: Serial.println(\"fin\"); int k = 0; sig: if (k < 3) { k++; goto sig; } Serial.println(k);", "0 1 2 10 fin|3");
    let t = out("esp32", "void t(void *p) { int n = 0; otra: n++; Serial.println(n); vTaskDelay(100); if (n < 3) goto otra; vTaskDelete(NULL); } void setup() { xTaskCreate(t, \"t\", 2000, NULL, 1, NULL); } void loop() { delay(10); }");
    assert_eq!(t, "1|2|3");
    fails(UNO, "void setup() {\n  goto x;\n}\nvoid loop() {}", 2, "etiqueta");
    fails(UNO, "void setup() {\n  goto x;\n  { x: ; }\n}\nvoid loop() {}", 2, "otro bloque")
}
#[test]
fn classes() {
    let led = "class Led { int pin; bool st = false; public: Led(int p) : pin(p) {} void begin() { pinMode(pin, OUTPUT); } void toggle(); bool on() const { return st; } int suma(int a, int b = 2) { return a + b + pin; } };\nvoid Led::toggle() { st = !st; digitalWrite(pin, st); }\nLed a(13), b(12); Led v[2] = {Led(3), Led(4)};";
    is(UNO, led, "a.begin(); a.toggle(); Serial.println(a.on()); Serial.println(b.on()); Led *p = &b; Serial.println(p->suma(1)); Serial.println(v[1].suma(0, 0)); Led c(7); Serial.println(c.suma(1, 1)); Serial.println(Led(5).suma(0, 0));", "1|0|15|4|9|5");
    is(UNO, "class A { public: int x; A() { x = 5; } A(int v) { x = v; } int doble() { return x * 2; } }; class B : public A { public: int y; B(int q) : A(q + 1), y(q) {} int todo() { return doble() + y; } }; A g;", "Serial.println(g.x); B b(3); Serial.println(b.todo()); A *p = new A(8); Serial.println(p->doble()); delete p; A arr[3]; Serial.println(arr[2].x);", "5|11|16|5");
    let o = go(UNO, "#include <Servo.h>\nclass Puerta { Servo s; String n; public: Puerta(String x) { n = x; } void begin(int p) { s.attach(p); s.write(180); } String dime() { return n + \":\" + s.read(); } }; Puerta p(\"casa\"); void setup() { Serial.begin(9600); p.begin(9); Serial.println(p.dime()); } void loop() {}", 1.0);
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(o.serial[0].1, "casa:180");
    assert_eq!(o.pins[&9].last().unwrap().1, Drive::Servo(2400.0));
    fails(UNO, "class A { int x; };\nA a;\nvoid setup() {\n  a.x = 5;\n}\nvoid loop() {}", 4, "privado");
    fails(
        UNO,
        "template<typename T> T m(T a) { return a; }\nvoid setup() {} void loop() {}",
        1,
        "plantillas",
    );
    fails(UNO, "void setup() {\n  attachInterrupt(0, [](){}, RISING);\n}\nvoid loop() {}", 2, "lambda")
}
#[test]
fn printf_like_c() {
    let f = |s: &str| set("esp32", "", s);
    assert_eq!(f("Serial.printf(\"[%e][%g][%g][%.3d][%#x][% d][%*d][%-4s][%8.3f][%05d][%x]\\n\", 12345.678, 3.14159265, 1e10, 5, 255, 7, 5, 42, \"ab\", 3.14159, -42, -1);"), "[1.234568e+04][3.14159][1e+10][005][0xff][ 7][   42][ab  ][   3.142][-0042][ffffffff]");
    is(UNO, "", "char b[40]; int x = -1; sprintf(b, \"%u %x\", x, x); Serial.println(b); unsigned y = 40000; sprintf(b, \"%d\", y); Serial.println(b); sprintf(b, \"%f\", 3.5); Serial.println(b); sprintf(b, \"%ld\", 70000L); Serial.println(b);", "65535 ffff|-25536|?|70000");
    for (code, has) in [
        ("Serial.printf(\"%d\\n\", 2.5);", "%f"),
        ("Serial.printf(\"%f\\n\", 3);", "%d"),
        ("Serial.printf(\"%d %d\\n\", 1);", "2 valores"),
    ] {
        hints("esp32", &format!("void setup() {{\n  {code}\n}}\nvoid loop() {{}}"), 2, has)
    }
    hints(
        UNO,
        "void setup() {\n  char b[9]; long n = 70000; sprintf(b, \"%d\", n);\n}\nvoid loop() {}",
        2,
        "%ld",
    );
    hints(UNO, "void setup() {\n  char b[9]; sprintf(b, \"%f\", 2.5);\n}\nvoid loop() {}", 2, "dtostrf")
}
#[test]
fn decimals_as_arduino_writes_them() {
    is(UNO, "", "Serial.println(2.5, 0); Serial.println(5e9); Serial.println(1.0 / 3, 8); float f = 0.1; Serial.println(f == 0.1); Serial.println(sizeof(double));", "3|ovf|0.33333334|1|4");
    is("esp32", "", "float f = 0.1; Serial.println(f == 0.1); Serial.println(2.675, 3);", "0|2.675")
}
#[test]
fn preprocessor() {
    is(UNO, "#define DEBUG 1\n#define V 3\n#if (DEBUG == 1) && (V > 2)\n#define A 1\n#else\n#define A 0\n#endif\n#if defined(DEBUG) && V + 1 == 4\n#define B 1\n#endif\n#define NOM(x) #x\n#define PEGA(a, b) a##b\n#define PRINT(...) Serial.println(__VA_ARGS__)\n#define MAX(a, b) ((a) > (b) ? (a) : (b))\nint x1 = 4;", "Serial.println(A); Serial.println(B); Serial.println(NOM(hola)); Serial.println(PEGA(x, 1)); PRINT(5, BIN); Serial.println(MAX(1, MAX(5, 3)));", "1|1|hola|4|101|5")
}
#[test]
fn deep_calls() {
    let sum = "long s(int n) { return n == 0 ? 0 : n + s(n - 1); }";
    is(UNO, sum, "Serial.println(s(300));", "45150");
    fails(
        UNO,
        "int f(int n) {\n  return f(n + 1);\n}\nvoid setup() { f(1); }\nvoid loop() {}",
        2,
        "caso base",
    );
    for code in [
        format!("void setup() {{ {}{} }} void loop() {{}}", "{".repeat(5000), "}".repeat(5000)),
        format!("int y; void setup() {{ y = 1{}; }} void loop() {{}}", " + y".repeat(30000)),
        format!("int y; void setup() {{ {} 1; }} void loop() {{}}", "y = ".repeat(30000)),
    ] {
        assert!(go(UNO, &code, 1.0).error.is_some())
    }
}
#[test]
fn hints_for_common_slips() {
    for (chip, code, line, has) in [
        (UNO, "int x;\nvoid setup() {\n  if (x = 5) x++;\n}\nvoid loop() {}", 3, "=="),
        (UNO, "int x;\nvoid setup() {\n  if (x == 5);\n  { x = 1; }\n}\nvoid loop() {}", 3, "; justo"),
        (
            UNO,
            "int x;\nvoid setup() {\n  for (int i = 0; i < 3; i++);\n  { x++; }\n}\nvoid loop() {}",
            1 + 2,
            "; justo",
        ),
        (UNO, "void setup() {}\nvoid loop() {\n  digitalWrite(7, HIGH);\n}", 3, "pinMode"),
        ("esp32", "void setup() {}\nvoid loop() {\n  digitalWrite(2, HIGH);\n}", 3, "pinMode"),
        (UNO, "void setup() {\n  Serial.println(1);\n}\nvoid loop() {}", 2, "Serial.begin"),
        (UNO, "int f(int a) { if (a > 0) return 1; }\nvoid setup() { f(1); }\nvoid loop() {}", 1, "return"),
        (UNO, "void setup() {}\nvoid setup() {}\nvoid loop() {}", 2, "ya estaba definida"),
        (UNO, "int a = 1;\nint a = 2;\nvoid setup() {}\nvoid loop() {}", 2, "ya estaba declarada"),
        (UNO, "void setup() {}", 1, "loop()"),
        (UNO, "void setup() {\n}\n}\nvoid loop() {}", 3, "sobra"),
        (UNO, "#include <Raro.h>\nvoid setup() {}\nvoid loop() {}", 1, "Raro.h"),
        (
            UNO,
            "int v[3];\nvoid setup() {\n  for (int i = 0; i <= 3; i++) v[i] = i;\n}\nvoid loop() {}",
            3,
            "de 0 a 2",
        ),
        (UNO, "int big[1500];\nvoid setup() {}\nvoid loop() {}", 1, "2048"),
        (
            UNO,
            "void f() {}\nvoid setup() {\n  attachInterrupt(2, f, RISING);\n}\nvoid loop() {}",
            3,
            "digitalPinToInterrupt",
        ),
    ] {
        hints(chip, code, line, has)
    }
    // and none for a program that is right
    for (chip, code) in [
        (UNO, "#include <Servo.h>\nconst int N = 3; int v[N]; int f(int a) { if (a) return 1; else return 2; } int g(int a) { switch (a) { case 1: return 1; default: return 3; } } int h() { while (1) { if (v[0]) return 1; } } void setup() { Serial.begin(9600); digitalWrite(8, LOW); pinMode(8, OUTPUT); char c; while ((c = Serial.read()) > 0); int *e = &v[N]; Serial.println(e - v); Serial.println(f(1) + g(1)); } void loop() { digitalWrite(8, HIGH); delay(1); digitalWrite(8, LOW); delay(1); }"),
        ("esp32", "void setup() { Serial.begin(9600); Serial.printf(\"%d %s %.2f %c %lu\\n\", 1, \"a\", 2.5, 'x', millis()); } void loop() {}"),
    ] {
        let n = notes(chip, code);
        assert!(n.is_empty(), "{n:?}\n{code}")
    }
    set_lang(Lang::En);
    hints(UNO, "int x;\nvoid setup() {\n  if (x = 5) x++;\n}\nvoid loop() {}", 3, "compare");
    set_lang(Lang::Es)
}
#[test]
fn errors_say_what_to_do() {
    for (chip, code, line, has) in [
        (
            UNO,
            "void setup() {\n  int x = 1;\n  if (x == 1) {} elseif (x == 2) {}\n}\nvoid loop() {}",
            3,
            "else if",
        ),
        (
            UNO,
            "void setup() {\n  if (digitalRead(2 == HIGH) {\n    delay(1);\n  }\n}\nvoid loop() {}",
            2,
            "(",
        ),
        (UNO, "void setup() {\n  delay(1);\n\nvoid loop() {\n}", 1, "loop"),
        (UNO, "void setup() {\n  Serial.printn(1);\n}\nvoid loop() {}", 2, "print"),
        (UNO, "void setup() {\n  delay;\n}\nvoid loop() {}", 2, "paréntesis"),
        (UNO, "void setup() {\n  int f(int a) { return a; }\n}\nvoid loop() {}", 2, "dentro de otra"),
        (UNO, "#define LED 13;\nvoid setup() {\n  digitalWrite(LED, HIGH);\n}\nvoid loop() {}", 1, "sobra ;"),
        (
            UNO,
            "#define LED = 13\nvoid setup() {\n  digitalWrite(LED, HIGH);\n}\nvoid loop() {}",
            1,
            "sobra =",
        ),
        ("esp32", "void setup() {\n  cout << 1;\n}\nvoid loop() {}", 2, "Serial.print"),
        (UNO, "const int a = 1;\nvoid setup() {\n  a = 2;\n}\nvoid loop() {}", 3, "constante"),
        (UNO, "void setup() {\n  const int a = analogRead(0);\n  a++;\n}\nvoid loop() {}", 3, "constante"),
        (UNO, "void setup() {\n  Serial.println(“a”);\n}\nvoid loop() {}", 2, "comillas rectas"),
        ("esp32", "QueueHandle_t q;\nvoid setup() {}\nvoid loop() {}", 1, "FreeRTOS"),
        ("stm32f103", "ADC_HandleTypeDef hadc1;\nint main() {}", 1, "HAL"),
        ("pic16f877a", "__CONFIG(FOSC_XT & WDTE_OFF);\nvoid main() {}", 1, "#pragma config"),
        ("pic16f877a", "#use delay(clock=4000000)\nvoid main() {}", 1, "CCS"),
    ] {
        fails(chip, code, line, has)
    }
}
#[test]
fn libraries_and_chips() {
    let c = parts::get(UNO).unwrap().chip.clone().unwrap();
    let rx: Vec<(f64, u8)> =
        b"hola\n5".iter().enumerate().map(|(i, c)| (0.001 + i as f64 * 1e-3, *c)).collect();
    let o = run(&c, &Input { code: "void setup() { Serial.begin(9600); Serial.setTimeout(10); delay(20); char b[10]; int n = Serial.readBytesUntil('\\n', b, 9); b[n] = 0; Serial.println(b); unsigned long t = millis(); Serial.println(Serial.parseInt()); Serial.println(millis() - t < 15); } void loop() {}".into(), end: 1.0, rx, ..Default::default() });
    assert_eq!(
        o.serial.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(),
        ["hola", "5", "1"],
        "{:?}",
        o.error
    );
    is(
        UNO,
        "#include <DHT.h>\nDHT dht(2, DHT11);",
        "Serial.println(dht.computeHeatIndex(30.0, 70.0, false), 1);",
        "35.0",
    );
    is(UNO, "#include <LiquidCrystal_I2C.h>\n#include <LiquidCrystal.h>\n#include <Adafruit_SSD1306.h>\nLiquidCrystal_I2C l(0x27, 16, 2); LiquidCrystal m(12, 11, 5, 4, 3, 2); Adafruit_SSD1306 d(128, 64, &Wire, -1); const unsigned char bm[] PROGMEM = {0xF0, 0x0F};", "l.init(); l.print(\"hola\"); l.scrollDisplayLeft(); m.begin(16, 2); m.autoscroll(); d.begin(2, 0x3C); d.fillTriangle(1, 1, 5, 5, 1, 5, 1); d.drawBitmap(0, 0, bm, 8, 2, 1); d.invertDisplay(true); d.display(); Serial.println(\"ok\");", "ok");
    let o = go("stm32f103", "ADC_TypeDef_no_usado: ;\nint main() {}", 0.1);
    assert!(o.error.is_some());
    let o = go("stm32f103", "void SystemClock_Config(void);\nint main(void) { HAL_Init(); SystemClock_Config(); __HAL_RCC_GPIOA_CLK_ENABLE(); GPIO_InitTypeDef g = {0}; g.Pin = GPIO_PIN_0; g.Pull = GPIO_PULLUP; HAL_GPIO_Init(GPIOA, &g); GPIO_PinState s = HAL_GPIO_ReadPin(GPIOA, GPIO_PIN_0); if (s == GPIO_PIN_SET) printf(\"alto\\n\"); while (1) {} }\nvoid SystemClock_Config(void) { RCC_OscInitTypeDef o = {0}; o.OscillatorType = RCC_OSCILLATORTYPE_HSI; }", 0.1);
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(o.serial[0].1, "alto");
    for (id, bits) in [(UNO, 10), ("esp32", 12), ("stm32f103", 12), ("rp2040", 12)] {
        assert_eq!(parts::get(id).unwrap().chip.clone().unwrap().adc_hw, bits, "{id}")
    }
}
