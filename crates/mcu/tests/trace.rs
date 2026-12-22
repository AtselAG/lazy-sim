//! The recording the step-by-step view walks through.
use cs_core::parts;
use cs_mcu::{run, vm::Trace, Input};

fn rec(chip: &str, code: &str, from: f64, most: usize) -> Trace {
    let c = parts::get(chip).unwrap().chip.clone().unwrap();
    let q = Input { code: code.into(), end: 1.0, ..Default::default() };
    let plain = run(&c, &q);
    let o = run(&c, &Input { trace: Some((from, most)), ..q });
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!((plain.pins, plain.serial), (o.pins, o.serial), "recording changed the run");
    o.trace
}
fn at(t: &Trace, i: usize, n: &str) -> Option<String> {
    t.vars(i).into_iter().find(|v| v.0 == n).map(|v| v.1)
}
#[test]
fn lines_and_values() {
    let t = rec(
        "atmega328p",
        "int total = 0;
float media;
char letra = 'A';
void suma(int n) {
  total += n;
}
void setup() {
  for (int i = 1; i <= 3; i++) {
    suma(i * 2);
  }
  media = total / 3.0;
  String s = \"hola\";
  int v[3] = {4, 5, 6};
  v[1] = 9;
  letra++;
}
void loop() { delay(100); }",
        0.0,
        500,
    );
    let l: Vec<u32> = t.steps.iter().map(|s| s.line).take(16).collect();
    assert_eq!(l, [8, 9, 5, 8, 9, 5, 8, 9, 5, 8, 11, 12, 13, 14, 15, 17]);
    // before line 5 runs the second time: total is 2 and n is 4, one call deeper
    assert_eq!((at(&t, 5, "total"), at(&t, 5, "n")), (Some("2".into()), Some("4".into())));
    assert_eq!(t.steps[5].depth, t.steps[4].depth + 1);
    assert_eq!(at(&t, 5, "i"), None);
    assert_eq!(at(&t, 4, "i"), Some("2".into()));
    // after its loop, i no longer exists
    assert_eq!(at(&t, 11, "i"), None);
    assert_eq!(at(&t, 11, "media"), Some("4".into()));
    assert_eq!(at(&t, 12, "s"), Some("\"hola\"".into()));
    assert_eq!(at(&t, 14, "v"), Some("{4, 9, 6}".into()));
    assert_eq!(at(&t, 15, "letra"), Some("66 'B'".into()));
    assert!(t.vars(14).iter().any(|v| v.0 == "v" && v.2), "a value that just changed is marked");
    assert!(t.names.iter().all(|n| !n.0.starts_with("cs_")), "{:?}", t.names)
}
#[test]
fn windows_and_interrupts() {
    let blink = "void loop() {\n  digitalWrite(13, HIGH);\n  delay(100);\n}\nvoid setup() {\n  pinMode(13, OUTPUT);\n}";
    let t = rec("atmega328p", blink, 0.45, 5);
    assert!(t.cut && t.steps.len() == 5 && t.steps[0].t >= 0.45);
    assert_eq!(t.at(0.55), t.steps.iter().rposition(|s| s.t <= 0.55).unwrap());
    let t = rec("atmega328p", "volatile int n = 0;\nISR(TIMER1_COMPA_vect) {\n  n++;\n}\nint main(void) {\n  TCCR1B = (1 << WGM12) | (1 << CS12);\n  OCR1A = 6249;\n  TIMSK1 = (1 << OCIE1A);\n  sei();\n  while (1) { }\n}", 0.0, 500);
    assert_eq!(t.steps.iter().filter(|s| s.line == 3).count(), 9);
    assert_eq!(t.funcs[t.steps.last().unwrap().func as usize], "ISR(TIMER1_COMPA_vect)");
}
#[test]
fn structs_statics_and_tasks() {
    let t = rec("esp32", "struct P { int x; bool ok; };\nP p;\nvoid f() {\n  static int k = 5;\n  k++;\n  p.x = k;\n  p.ok = true;\n  p.x++;\n}\nvoid setup() {\n  f();\n  f();\n}\nvoid loop() { delay(1000); }", 0.0, 100);
    let last = t.steps.iter().rposition(|s| s.line == 8).unwrap();
    assert_eq!((at(&t, last, "k"), at(&t, last, "p")), (Some("7".into()), Some("{x: 7, ok: true}".into())));
    let t = rec("esp32", "int a = 0;\nvoid uno(void *q) {\n  int m = 0;\n  while (1) {\n    m += 2;\n    a = m;\n    vTaskDelay(100);\n  }\n}\nvoid setup() {\n  xTaskCreate(uno, \"uno\", 2048, NULL, 1, NULL);\n}\nvoid loop() {\n  delay(300);\n}", 0.0, 500);
    let i = t.steps.iter().rposition(|s| s.line == 7).unwrap();
    assert_eq!(at(&t, i, "m"), at(&t, i, "a"));
    assert!(at(&t, i, "a").unwrap().parse::<i32>().unwrap() >= 18)
}
