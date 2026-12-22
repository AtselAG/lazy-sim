//! Microcontrollers as bare chips. Everything a chip needs (pinout, registers, ADC, PWM, limits, starter
//! programs) is data in one [`Chip`]; the drawing, the netlist and the program runtime are shared.
use super::*;
mod more;
pub struct Chip {
    pub id: &'static str,
    pub core: &'static str,
    pub vnom: f64,
    pub vmin: f64,
    pub vmax: f64,
    pub iq: f64,
    pub ipin: f64,
    /// (gpio number, pin index, name)
    pub io: Vec<(u16, usize, String)>,
    pub vcc: Vec<usize>,
    pub gnd: Vec<usize>,
    pub rst: Vec<usize>,
    pub in_only: Vec<u16>,
    pub consts: HashMap<String, i64>,
    pub ports: Vec<(char, [i32; 8])>,
    pub adc: Vec<u16>,
    pub adc_map: HashMap<i64, u16>,
    /// Bits analogRead() gives unless the program asks for others, and bits of the converter itself.
    pub adc_bits: u32,
    pub adc_hw: u32,
    pub adc_ref: Option<f64>,
    pub adc_hint: &'static str,
    pub pwm: HashMap<u16, f64>,
    pub pwm_all: f64,
    pub int_bits: u32,
    pub i2c: (u16, u16),
    pub tol5: Vec<u16>,
    pub mhz: f64,
    pub sketches: fn() -> Vec<(String, String)>,
}
impl Chip {
    pub fn name_of(&self, g: u16) -> String {
        self.io.iter().find(|o| o.0 == g).map_or(format!("pin {g}"), |o| o.2.clone())
    }
    pub fn pin_of(&self, g: u16) -> Option<usize> {
        self.io.iter().find(|o| o.0 == g).map(|o| o.1)
    }
}
#[derive(Clone, Copy)]
enum R {
    Io(u16),
    Vcc,
    Gnd,
    Rst,
    Nc,
}
type P = (&'static str, R);
use R::*;
struct Spec {
    id: &'static str,
    name: &'static str,
    l: Vec<P>,
    r: Vec<P>,
    t: Vec<P>,
    b: Vec<P>,
    hw: i32,
}
fn build(s: Spec, f: impl FnOnce(&mut Chip)) -> Def {
    let (nl, nt) = (s.l.len().max(s.r.len()) as i32, s.t.len().max(s.b.len()) as i32);
    let y0 = -(nl / 2);
    let quad = nt > 0;
    let hw = if quad { nt / 2 + 2 } else { s.hw };
    let x0 = -(nt / 2);
    let (yt, yb) = (y0 - 2, y0 + nl + 1);
    let mut pins = vec![];
    for (k, p) in s.l.iter().enumerate() {
        pins.push((-hw, y0 + k as i32, p))
    }
    for (k, p) in s.r.iter().enumerate() {
        pins.push((hw, y0 + k as i32, p))
    }
    for (k, p) in s.t.iter().enumerate() {
        pins.push((x0 + k as i32, yt, p))
    }
    for (k, p) in s.b.iter().enumerate() {
        pins.push((x0 + k as i32, yb, p))
    }
    let body = if quad {
        [-(hw as f32) + 1.0, yt as f32 + 1.0, hw as f32 - 1.0, yb as f32 - 1.0]
    } else {
        [-(hw as f32) + 1.0, y0 as f32 - 0.6, hw as f32 - 1.0, (y0 + nl) as f32 - 0.4]
    };
    let mut c = Chip {
        id: s.id,
        core: "",
        vnom: 5.0,
        vmin: 2.7,
        vmax: 5.5,
        iq: 5e-3,
        ipin: 0.04,
        io: vec![],
        vcc: vec![],
        gnd: vec![],
        rst: vec![],
        in_only: vec![],
        consts: HashMap::new(),
        ports: vec![],
        adc: vec![],
        adc_map: HashMap::new(),
        adc_bits: 10,
        adc_hw: 10,
        adc_ref: None,
        adc_hint: "",
        pwm: HashMap::new(),
        pwm_all: 0.0,
        int_bits: 32,
        i2c: (0, 0),
        tol5: vec![],
        mhz: 16.0,
        sketches: || vec![],
    };
    for (k, p) in pins.iter().enumerate() {
        match p.2 .1 {
            Io(g) => c.io.push((g, k, p.2 .0.to_string())),
            Vcc => c.vcc.push(k),
            Gnd => c.gnd.push(k),
            Rst => c.rst.push(k),
            Nc => {}
        }
    }
    f(&mut c);
    let v: Vec<(i32, i32, &str)> = pins.iter().map(|p| (p.0, p.1, p.2 .0)).collect();
    let mut d = Def::chip(s.id, s.name, s.name, "U", &v, body);
    d.ink = Ink::Rgb(35, 39, 46);
    d.no_label = true;
    d.chip = Some(Rc::new(c));
    d.draw = chip_draw;
    d.net = chip_net;
    d.info = |_, _| vec![];
    d.scope = |_| vec![];
    d.check = Some(chip_check);
    d.tags = "micro controlador codigo code chip arduino mcu";
    d.par("code", "Código", "Code", PK::Code, "")
}
fn chip_draw(g: &mut dyn Pen, l: &Look) {
    let Some(d) = get(&l.p.ty) else { return };
    let b = d.body.unwrap();
    g.set(Ink::Rgb(241, 243, 245), 1.0);
    let y = (b[1] + b[3]) / 2.0;
    let n = &d.name.0;
    g.text(n, 0.0, y - 0.45, if n.len() > 11 { 7.6 } else { 9.0 });
    g.set(Ink::Rgb(154, 163, 174), 1.0);
    g.text(&l.p.id, 0.0, y + 0.55, 8.0);
    if b[2] - b[0] < 9.0 {
        g.arc(0.0, b[1], 0.35, 0.0, std::f32::consts::PI)
    } else {
        g.circle(b[0] + 3.0, b[1] + 2.0, 0.2, Ink::None)
    }
}
/// Edges (time, level) of a pin that is driven by the chip.
pub fn edges(tl: &Timeline, end: f64) -> Vec<(f64, f64)> {
    let mut ch: Vec<(f64, f64)> = vec![];
    let mut set = |t: f64, v: f64| {
        if ch.last().map_or(true, |c| c.1 != v) && ch.len() < 40000 {
            ch.push((t, v))
        }
    };
    let mut i = 0;
    while i < tl.len() {
        let ts = tl[i].0;
        let te = tl.get(i + 1).map_or(end, |x| x.0);
        if te <= ts {
            i += 1;
            continue;
        }
        match tl[i].1 {
            Drive::Low => set(ts, 0.0),
            Drive::High => set(ts, 1.0),
            Drive::Pwm(d, f) => {
                let per = 1.0 / f;
                let hi = d * per;
                let mut k = (ts / per).floor();
                set(ts, if ts - k * per < hi { 1.0 } else { 0.0 });
                loop {
                    let p0 = k * per;
                    if p0 >= te {
                        break;
                    }
                    if p0 > ts {
                        set(p0, 1.0)
                    }
                    let f = p0 + hi;
                    if f > ts && f < te {
                        set(f, 0.0)
                    }
                    k += 1.0
                }
            }
            Drive::Servo(_) => {
                let mut j = i;
                while j + 1 < tl.len() && matches!(tl[j + 1].1, Drive::Servo(_)) {
                    j += 1
                }
                let stop = tl.get(j + 1).map_or(end, |x| x.0);
                let mut s = i;
                let mut k = 0.0;
                loop {
                    let p0 = ts + k * 0.02;
                    if p0 >= stop {
                        break;
                    }
                    while s < j && tl[s + 1].0 <= p0 {
                        s += 1
                    }
                    let us = if let Drive::Servo(u) = tl[s].1 { u } else { 0.0 };
                    set(p0, 1.0);
                    set((p0 + us * 1e-6).min(stop), 0.0);
                    k += 1.0
                }
                i = j
            }
            Drive::Tone(f, until) => {
                let stop = if until > 0.0 { until.min(te) } else { te };
                let half = 0.5 / f;
                let mut k = 0u64;
                loop {
                    let p0 = ts + k as f64 * half;
                    if p0 >= stop {
                        break;
                    }
                    set(p0, if k % 2 == 1 { 0.0 } else { 1.0 });
                    k += 1
                }
                set(stop, 0.0)
            }
            _ => {}
        }
        i += 1
    }
    ch
}
fn when(tl: &Timeline, f: impl Fn(&Drive) -> bool) -> Vec<(f64, f64)> {
    let mut ch = vec![];
    if tl.first().map_or(false, |x| x.0 > 1e-9) {
        ch.push((0.0, 0.0))
    }
    for (t, d) in tl {
        let v = f(d) as u8 as f64;
        if ch.last().map_or(true, |c: &(f64, f64)| c.1 != v) {
            ch.push((*t, v))
        }
    }
    ch
}
fn drives(d: &Drive) -> bool {
    !matches!(d, Drive::In | Drive::Pull)
}
fn chip_net(c: &mut Net) {
    let Some(d) = get(&c.p.ty) else { return };
    let Some(ch) = d.chip.clone() else { return };
    let id = c.id.clone();
    let n = c.n.clone();
    let (vp, gp) = (n[ch.vcc[0]].clone(), n[ch.gnd[0]].clone());
    let sup = format!("(v({vp})-v({gp}))");
    for (i, k) in ch.vcc.iter().skip(1).enumerate() {
        c.l(format!("r_{id}v{i} {} {vp} 0.1", n[*k]))
    }
    for (i, k) in ch.gnd.iter().skip(1).enumerate() {
        c.l(format!("r_{id}g{i} {} {gp} 0.1", n[*k]))
    }
    for (i, k) in ch.rst.iter().enumerate() {
        c.l(format!("r_{id}r{i} {} {vp} 30k", n[*k]))
    }
    c.l(format!("b_{id}q {vp} {gp} i = {}*(0.5+0.5*tanh(({sup}-{})*4))", e(ch.iq), e(ch.vmin)));
    c.l(format!("r_{id}dc {vp} dc_{id} 1"));
    c.l(format!("c_{id}dc dc_{id} {gp} 10n"));
    let Some(pins) = c.pins else { return };
    let mut gs: Vec<_> = pins.keys().copied().collect();
    gs.sort();
    for g in gs {
        let tl = &pins[&g];
        let Some(k) = ch.pin_of(g) else { continue };
        if tl.is_empty() {
            continue;
        }
        let (dr, fl, pu, np) = (
            tl.iter().any(|x| drives(&x.1)),
            tl.iter().any(|x| !drives(&x.1)),
            tl.iter().any(|x| x.1 == Drive::Pull),
            tl.iter().any(|x| x.1 != Drive::Pull),
        );
        let late = tl[0].0 > 1e-9;
        let (fl, np) = (fl || late, np || late);
        let q = format!("{id}_{g}");
        if (dr && fl) || (pu && np) {
            c.model(".model mcusw sw(vt=0.5 vh=0 ron=1 roff=1e11)")
        }
        if dr {
            c.l(format!("v_{id}l{g} lv_{q} 0 {}", pwl(&edges(tl, c.t_end), 1.0)));
            c.l(format!("b_{id}d{g} pa_{q} {gp} v = v(lv_{q})*{sup}"));
            c.l(format!("v_{id}s{g} pa_{q} pb_{q} 0"));
            c.l(format!("b_{id}c{g} {vp} {gp} i = 0.5*(i(v_{id}s{g})+abs(i(v_{id}s{g})))"));
            if !fl {
                c.l(format!("r_{id}p{g} pb_{q} {} 25", n[k]))
            } else {
                c.l(format!("r_{id}p{g} pb_{q} pc_{q} 24"));
                c.l(format!("s_{id}p{g} pc_{q} {} en_{q} 0 mcusw", n[k]));
                c.l(format!("v_{id}e{g} en_{q} 0 {}", pwl(&when(tl, drives), 1.0)))
            }
        }
        if pu {
            if !np {
                c.l(format!("r_{id}u{g} {vp} {} 35k", n[k]))
            } else {
                c.l(format!("r_{id}u{g} {vp} pu_{q} 35k"));
                c.l(format!("s_{id}u{g} pu_{q} {} eu_{q} 0 mcusw", n[k]));
                c.l(format!("v_{id}f{g} eu_{q} 0 {}", pwl(&when(tl, |d| *d == Drive::Pull), 1.0)))
            }
        }
    }
}
fn chip_check(p: &Part, a: &At) -> Vec<Fault> {
    let Some(ch) = get(&p.ty).and_then(|d| d.chip.clone()) else { return vec![] };
    let mut f = vec![];
    let g = ch.gnd[0];
    let vs = a.peak_v(ch.vcc[0], g).0;
    if vs > ch.vmax + 0.05 {
        f.push(Fault {
            text: format!(
                "{} {} ({} {})",
                t("recibe", "is fed"),
                fmt(vs, "V"),
                t("y su máximo es", "but its limit is"),
                fmt(ch.vmax, "V")
            ),
            hurt: true,
        })
    }
    for (gp, k, name) in &ch.io {
        let i = a.peak_i(*k);
        if i > ch.ipin * 1.1 {
            f.push(Fault {
                text: format!(
                    "{} {name} {} {} ({} {})",
                    t("su pin", "pin"),
                    t("lleva", "carries"),
                    fmt(i, "A"),
                    t("y aguanta", "but handles"),
                    fmt(ch.ipin, "A")
                ),
                hurt: true,
            })
        }
        let v = a.peak_v(*k, g).0;
        if vs > 1.0 && v > vs + 0.6 && !(ch.tol5.contains(gp) && v < 5.6) {
            f.push(Fault {
                text: format!(
                    "{} {name} {} {}, {} {}",
                    t("su pin", "pin"),
                    t("recibe", "gets"),
                    fmt(v, "V"),
                    t("más que su alimentación de", "above its supply of"),
                    fmt(vs, "V")
                ),
                hurt: true,
            })
        }
    }
    f.truncate(3);
    f
}
fn seq(n: std::ops::Range<u16>) -> Vec<u16> {
    n.collect()
}
fn avr(c: &mut Chip) {
    c.core = "avr";
    c.int_bits = 16;
    for (l, bits) in c.ports.clone() {
        for i in 0..8 {
            let _ = bits;
            for p in ["P", "DD", "PORT", "PIN"] {
                c.consts.insert(format!("{p}{l}{i}"), i as i64);
            }
        }
    }
}
pub fn defs() -> Vec<Def> {
    let mut v = vec![
        build(
            Spec {
                id: "atmega328p",
                name: "ATmega328P",
                hw: 4,
                t: vec![],
                b: vec![],
                l: vec![
                    ("RST", Rst),
                    ("PD0 0", Io(0)),
                    ("PD1 1", Io(1)),
                    ("PD2 2", Io(2)),
                    ("PD3 ~3", Io(3)),
                    ("PD4 4", Io(4)),
                    ("VCC", Vcc),
                    ("GND", Gnd),
                    ("XTAL1", Nc),
                    ("XTAL2", Nc),
                    ("PD5 ~5", Io(5)),
                    ("PD6 ~6", Io(6)),
                    ("PD7 7", Io(7)),
                    ("PB0 8", Io(8)),
                ],
                r: vec![
                    ("A5 PC5", Io(19)),
                    ("A4 PC4", Io(18)),
                    ("A3 PC3", Io(17)),
                    ("A2 PC2", Io(16)),
                    ("A1 PC1", Io(15)),
                    ("A0 PC0", Io(14)),
                    ("GND", Gnd),
                    ("AREF", Nc),
                    ("AVCC", Vcc),
                    ("13 PB5", Io(13)),
                    ("12 PB4", Io(12)),
                    ("~11 PB3", Io(11)),
                    ("~10 PB2", Io(10)),
                    ("~9 PB1", Io(9)),
                ],
            },
            |c| {
                c.ports = vec![
                    ('B', [8, 9, 10, 11, 12, 13, -1, -1]),
                    ('C', [14, 15, 16, 17, 18, 19, -1, -1]),
                    ('D', [0, 1, 2, 3, 4, 5, 6, 7]),
                ];
                avr(c);
                for i in 0..6 {
                    c.consts.insert(format!("A{i}"), 14 + i);
                    c.adc_map.insert(i, 14 + i as u16);
                }
                c.consts.insert("LED_BUILTIN".into(), 13);
                c.adc = seq(14..20);
                c.adc_hint = "A0–A5";
                for (p, f) in [(3, 490.0), (5, 980.0), (6, 980.0), (9, 490.0), (10, 490.0), (11, 490.0)] {
                    c.pwm.insert(p, f);
                }
                c.i2c = (18, 19);
                c.sketches = || {
                    vec![
                        blink("13", 500),
                        button("2", "13"),
                        fade("9"),
                        knob("A0", "9", 1023, "Servo.h"),
                        sweep("9", "Servo.h"),
                        sonar("13", "11", "7"),
                        sensor("A0", "5.0", 1023),
                        lcd(),
                        i2c_lcd(),
                        clock(),
                        motion(),
                        weather(),
                        dht("2"),
                        neo("6"),
                        interrupt("2", "13"),
                        avr_c('B', 5),
                        avr_ctc(),
                        avr_pwm(),
                        avr_int(),
                        avr_uart(),
                    ]
                }
            },
        ),
        build(
            Spec {
                id: "attiny85",
                name: "ATtiny85",
                hw: 4,
                t: vec![],
                b: vec![],
                l: vec![("RST", Rst), ("PB3 3", Io(3)), ("PB4 ~4", Io(4)), ("GND", Gnd)],
                r: vec![("VCC", Vcc), ("2 PB2", Io(2)), ("~1 PB1", Io(1)), ("~0 PB0", Io(0))],
            },
            |c| {
                c.ports = vec![('B', [0, 1, 2, 3, 4, -1, -1, -1])];
                avr(c);
                c.vmin = 1.8;
                c.iq = 2e-3;
                c.mhz = 8.0;
                for (a, p) in [(1, 2), (2, 4), (3, 3)] {
                    c.consts.insert(format!("A{a}"), a);
                    c.adc_map.insert(a, p);
                }
                c.consts.insert("LED_BUILTIN".into(), 1);
                c.adc = vec![2, 3, 4];
                c.adc_hint = "A1 (PB2), A2 (PB4), A3 (PB3)";
                for p in [0, 1, 4] {
                    c.pwm.insert(p, 490.0);
                }
                c.i2c = (0, 2);
                c.sketches = || {
                    vec![
                        avr_c('B', 0),
                        tiny_ctc(),
                        blink("0", 500),
                        fade("0"),
                        button("3", "0"),
                        sensor("A1", "5.0", 1023),
                    ]
                }
            },
        ),
        build(
            Spec {
                id: "pic16f877a",
                name: "PIC16F877A",
                hw: 4,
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
                    ("OSC2", Nc),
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
                    ("RB5", Io(13)),
                    ("RB4", Io(12)),
                    ("RB3", Io(11)),
                    ("RB2", Io(10)),
                    ("RB1", Io(9)),
                    ("INT RB0", Io(8)),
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
                c.core = "pic";
                c.int_bits = 16;
                c.vmin = 4.0;
                c.iq = 4e-3;
                c.ipin = 0.025;
                c.mhz = 4.0;
                let pb = |a: i32, n: i32| {
                    let mut v = [-1; 8];
                    for i in 0..n {
                        v[i as usize] = a + i
                    }
                    v
                };
                c.ports = vec![
                    ('A', pb(0, 6)),
                    ('B', pb(8, 8)),
                    ('C', pb(16, 8)),
                    ('D', pb(24, 8)),
                    ('E', pb(32, 3)),
                ];
                c.adc = vec![0, 1, 2, 3, 5, 32, 33, 34];
                for (i, p) in c.adc.clone().iter().enumerate() {
                    c.consts.insert(format!("A{i}"), i as i64);
                    c.adc_map.insert(i as i64, *p);
                }
                c.adc_hint = "AN0–AN7";
                c.pwm = HashMap::from([(17, 1000.0), (18, 1000.0)]);
                c.i2c = (20, 19);
                c.sketches = || vec![pic_blink(), pic_adc(), pic_timer()]
            },
        ),
        build(
            Spec {
                id: "esp32",
                name: "ESP32-WROOM",
                hw: 5,
                t: vec![],
                b: vec![],
                l: vec![
                    ("3V3", Vcc),
                    ("EN", Rst),
                    ("VP 36", Io(36)),
                    ("VN 39", Io(39)),
                    ("IO34", Io(34)),
                    ("IO35", Io(35)),
                    ("IO32", Io(32)),
                    ("IO33", Io(33)),
                    ("IO25", Io(25)),
                    ("IO26", Io(26)),
                    ("IO27", Io(27)),
                    ("IO14", Io(14)),
                    ("IO12", Io(12)),
                    ("IO13", Io(13)),
                    ("GND", Gnd),
                ],
                r: vec![
                    ("GND", Gnd),
                    ("IO23", Io(23)),
                    ("IO22", Io(22)),
                    ("TX 1", Io(1)),
                    ("RX 3", Io(3)),
                    ("IO21", Io(21)),
                    ("IO19", Io(19)),
                    ("IO18", Io(18)),
                    ("IO5", Io(5)),
                    ("IO17", Io(17)),
                    ("IO16", Io(16)),
                    ("IO4", Io(4)),
                    ("IO0", Io(0)),
                    ("IO2", Io(2)),
                    ("IO15", Io(15)),
                ],
            },
            |c| {
                c.core = "esp32";
                c.vnom = 3.3;
                c.vmin = 2.3;
                c.vmax = 3.6;
                c.iq = 0.04;
                c.mhz = 240.0;
                c.in_only = vec![34, 35, 36, 39];
                for o in &c.io {
                    c.consts.insert(format!("GPIO_NUM_{}", o.0), o.0 as i64);
                }
                c.consts.insert("LED_BUILTIN".into(), 2);
                for (k, g) in [36, 39, 34, 35, 32, 33].iter().zip([0, 3, 6, 7, 4, 5]).map(|(g, k)| (k, *g)) {
                    c.consts.insert(format!("A{k}"), g);
                }
                c.adc = vec![0, 2, 4, 12, 13, 14, 15, 25, 26, 27, 32, 33, 34, 35, 36, 39];
                c.adc_bits = 12;
                c.adc_hw = 12;
                c.adc_hint = "GPIO 32–39";
                c.pwm_all = 1000.0;
                c.i2c = (21, 22);
                c.sketches = || {
                    vec![
                        blink("2", 300),
                        esp_temp(),
                        esp_idf(),
                        button("4", "2"),
                        fade("2"),
                        knob("34", "18", 4095, "ESP32Servo.h"),
                        sensor("34", "3.3", 4095),
                        oled(),
                        motion(),
                        weather(),
                        dht("4"),
                        neo("5"),
                        interrupt("4", "2"),
                        esp_timer(),
                        esp_tasks(),
                    ]
                }
            },
        ),
        build(
            Spec {
                id: "esp8266",
                name: "ESP8266",
                hw: 4,
                t: vec![],
                b: vec![],
                l: vec![
                    ("RST", Rst),
                    ("ADC 0–1V", Io(17)),
                    ("EN", Rst),
                    ("IO16 D0", Io(16)),
                    ("IO14 D5", Io(14)),
                    ("IO12 D6", Io(12)),
                    ("IO13 D7", Io(13)),
                    ("VCC", Vcc),
                ],
                r: vec![
                    ("TX 1", Io(1)),
                    ("RX 3", Io(3)),
                    ("D1 IO5", Io(5)),
                    ("D2 IO4", Io(4)),
                    ("D3 IO0", Io(0)),
                    ("D4 IO2", Io(2)),
                    ("D8 IO15", Io(15)),
                    ("GND", Gnd),
                ],
            },
            |c| {
                c.core = "esp8266";
                c.vnom = 3.3;
                c.vmin = 2.5;
                c.vmax = 3.6;
                c.iq = 0.07;
                c.ipin = 0.012;
                c.mhz = 80.0;
                c.in_only = vec![17];
                for (d, g) in [(0, 16), (1, 5), (2, 4), (3, 0), (4, 2), (5, 14), (6, 12), (7, 13), (8, 15)] {
                    c.consts.insert(format!("D{d}"), g);
                }
                c.consts.insert("A0".into(), 17);
                c.adc_map.insert(0, 17);
                c.consts.insert("LED_BUILTIN".into(), 2);
                c.adc = vec![17];
                c.adc_ref = Some(1.0);
                c.adc_hint = "A0 (0–1 V)";
                c.pwm_all = 1000.0;
                c.i2c = (4, 5);
                c.sketches = || {
                    vec![
                        blink("5", 300),
                        button("4", "5"),
                        fade("5"),
                        sensor("A0", "1.0", 1023),
                        dht("4"),
                        neo("14"),
                    ]
                }
            },
        ),
        build(
            Spec {
                id: "stm32f103",
                name: "STM32F103C8",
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
                    ("PB11", Io(27)),
                    ("VSS", Gnd),
                    ("VDD", Vcc),
                ],
            },
            |c| {
                c.core = "stm32";
                c.vnom = 3.3;
                c.vmin = 2.0;
                c.vmax = 3.6;
                c.iq = 0.02;
                c.ipin = 0.025;
                c.mhz = 72.0;
                for i in 0..16 {
                    c.consts.insert(format!("PA{i}"), i);
                    c.consts.insert(format!("PB{i}"), 16 + i);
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
                for p in [0, 1, 2, 3, 6, 7, 8, 9, 10, 11, 16, 17, 22, 23, 24, 25] {
                    c.pwm.insert(p, 1000.0);
                }
                c.i2c = (23, 22);
                c.tol5 = [8, 9, 10, 11, 12, 13, 14, 15].into_iter().chain(18..32).collect();
                c.sketches = || {
                    vec![
                        blink("PC13", 300),
                        button("PB12", "PC13"),
                        fade("PA8"),
                        knob("PA0", "PA8", 1023, "Servo.h"),
                        sensor("PA0", "3.3", 1023),
                        hal(),
                        stm_regs(),
                        oled(),
                        interrupt("PB12", "PC13"),
                    ]
                }
            },
        )
        .with(|d| legacy_stm(d)),
        build(
            Spec {
                id: "rp2040",
                name: "RP2040",
                hw: 0,
                l: vec![
                    ("IOVDD", Vcc),
                    ("GP0", Io(0)),
                    ("GP1", Io(1)),
                    ("GP2", Io(2)),
                    ("GP3", Io(3)),
                    ("GP4", Io(4)),
                    ("GP5", Io(5)),
                    ("GP6", Io(6)),
                    ("GP7", Io(7)),
                    ("IOVDD", Vcc),
                    ("GP8", Io(8)),
                    ("GP9", Io(9)),
                    ("GP10", Io(10)),
                    ("GP11", Io(11)),
                ],
                r: vec![
                    ("IOVDD", Vcc),
                    ("GP29", Io(29)),
                    ("GP28", Io(28)),
                    ("GP27", Io(27)),
                    ("GP26", Io(26)),
                    ("GP25", Io(25)),
                    ("GP24", Io(24)),
                    ("GP23", Io(23)),
                    ("GP22", Io(22)),
                    ("IOVDD", Vcc),
                    ("GP21", Io(21)),
                    ("GP20", Io(20)),
                    ("GP19", Io(19)),
                    ("GP18", Io(18)),
                ],
                t: vec![
                    ("QSS", Nc),
                    ("QD1", Nc),
                    ("QD2", Nc),
                    ("QD0", Nc),
                    ("QCK", Nc),
                    ("QD3", Nc),
                    ("DVD", Nc),
                    ("IOV", Vcc),
                    ("USBV", Vcc),
                    ("D+", Nc),
                    ("D−", Nc),
                    ("VOU", Nc),
                    ("VRG", Vcc),
                    ("AVD", Vcc),
                ],
                b: vec![
                    ("GP12", Io(12)),
                    ("GP13", Io(13)),
                    ("GP14", Io(14)),
                    ("GP15", Io(15)),
                    ("TST", Nc),
                    ("XIN", Nc),
                    ("XOUT", Nc),
                    ("IOV", Vcc),
                    ("DVD", Nc),
                    ("SWC", Nc),
                    ("SWD", Nc),
                    ("RUN", Rst),
                    ("GP16", Io(16)),
                    ("GP17", Io(17)),
                    ("GND", Gnd),
                ],
            },
            |c| {
                c.core = "rp2040";
                c.vnom = 3.3;
                c.vmin = 1.8;
                c.vmax = 3.63;
                c.iq = 0.025;
                c.ipin = 0.016;
                c.mhz = 125.0;
                c.consts.insert("LED_BUILTIN".into(), 25);
                c.consts.insert("PICO_DEFAULT_LED_PIN".into(), 25);
                for i in 0..4 {
                    c.consts.insert(format!("A{i}"), 26 + i);
                    c.adc_map.insert(i, 26 + i as u16);
                }
                c.adc = vec![26, 27, 28, 29];
                c.adc_hw = 12;
                c.adc_hint = "GP26–GP29";
                c.pwm_all = 1000.0;
                c.i2c = (4, 5);
                c.sketches = || {
                    vec![
                        pico(),
                        blink("25", 300),
                        button("2", "25"),
                        fade("25"),
                        knob("A0", "15", 1023, "Servo.h"),
                        sensor("A0", "3.3", 1023),
                        oled(),
                        neo("6"),
                    ]
                }
            },
        ),
    ];
    v.extend(more::defs());
    v
}
/// Pin positions of the published version, so circuits saved with it still open correctly.
fn legacy_stm(d: &mut Def) {
    let mut k = 0;
    let mut put = |d: &mut Def, x: i32, y: i32| {
        d.pins[k] = (x, y);
        k += 1
    };
    for i in 0..12 {
        put(d, -8, -6 + i)
    }
    for i in 0..12 {
        put(d, 7, -6 + i)
    }
    for i in 0..12 {
        put(d, -6 + i, -8)
    }
    for i in 0..12 {
        put(d, -6 + i, 7)
    }
    let b = [-7.0, -7.0, 6.0, 6.0];
    d.body = Some(b);
    d.bbox = [-8.0, -8.0, 7.0, 7.0];
    d.leads = d
        .pins
        .iter()
        .map(|p| {
            let (x, y) = (p.0 as f32, p.1 as f32);
            vec![x, y, x.clamp(b[0], b[2]), y.clamp(b[1], b[3])]
        })
        .collect();
}

// ---------- starter programs ----------
type Sk = (String, String);
fn sk(es: &str, en: &str, code: String) -> Sk {
    (t(es, en).into(), code)
}
fn blink(pin: &str, ms: u32) -> Sk {
    sk("Parpadeo", "Blink", format!("// {}\nconst int LED = {pin};\n\nvoid setup() {{\n  pinMode(LED, OUTPUT);\n}}\n\nvoid loop() {{\n  digitalWrite(LED, HIGH);\n  delay({ms});\n  digitalWrite(LED, LOW);\n  delay({ms});\n}}\n", t("Parpadea un LED", "Blink an LED")))
}
fn button(b: &str, l: &str) -> Sk {
    sk("Botón y LED", "Button and LED", format!("// {}\nconst int BOTON = {b};\nconst int LED = {l};\n\nvoid setup() {{\n  pinMode(BOTON, INPUT_PULLUP);\n  pinMode(LED, OUTPUT);\n  Serial.begin(9600);\n}}\n\nvoid loop() {{\n  bool pressed = digitalRead(BOTON) == LOW;\n  digitalWrite(LED, pressed ? HIGH : LOW);\n  Serial.println(pressed ? \"1\" : \"0\");\n  delay(50);\n}}\n", t("El LED sigue a un botón conectado a GND", "The LED follows a button wired to GND")))
}
fn fade(p: &str) -> Sk {
    sk("Brillo con PWM", "Fade (PWM)", format!("// {}\nconst int LED = {p};\nint brillo = 0;\nint paso = 15;\n\nvoid setup() {{\n  pinMode(LED, OUTPUT);\n}}\n\nvoid loop() {{\n  analogWrite(LED, brillo);\n  brillo += paso;\n  if (brillo <= 0 || brillo >= 255) paso = -paso;\n  delay(10);\n}}\n", t("Sube y baja el brillo de un LED", "Fade an LED in and out")))
}
fn knob(a: &str, p: &str, top: i32, lib: &str) -> Sk {
    sk("Perilla y servo", "Knob and servo", format!("// {}\n#include <{lib}>\n\nServo brazo;\n\nvoid setup() {{\n  brazo.attach({p});\n  Serial.begin(9600);\n}}\n\nvoid loop() {{\n  int lectura = analogRead({a});   // 0 - {top}\n  int angulo = map(lectura, 0, {top}, 0, 180);\n  brazo.write(angulo);\n  Serial.println(angulo);\n  delay(100);\n}}\n", t("Un potenciómetro mueve el servo", "A potentiometer moves the servo")))
}
fn sweep(p: &str, lib: &str) -> Sk {
    sk("Barrido de servo", "Servo sweep", format!("#include <{lib}>\n\nServo brazo;\n\nvoid setup() {{\n  brazo.attach({p});\n}}\n\nvoid loop() {{\n  for (int a = 0; a <= 180; a += 5) {{ brazo.write(a); delay(25); }}\n  for (int a = 180; a >= 0; a -= 5) {{ brazo.write(a); delay(25); }}\n}}\n"))
}
fn sonar(tr: &str, ec: &str, l: &str) -> Sk {
    sk("Alarma de distancia (HC-SR04)", "Distance alarm (HC-SR04)", format!("// {}\nconst int TRIG = {tr};\nconst int ECHO = {ec};\nconst int LED = {l};\n\nvoid setup() {{\n  pinMode(TRIG, OUTPUT);\n  pinMode(ECHO, INPUT);\n  pinMode(LED, OUTPUT);\n  Serial.begin(9600);\n}}\n\nvoid loop() {{\n  digitalWrite(TRIG, LOW);\n  delayMicroseconds(2);\n  digitalWrite(TRIG, HIGH);\n  delayMicroseconds(10);\n  digitalWrite(TRIG, LOW);\n  long t = pulseIn(ECHO, HIGH, 30000);\n  float cm = t * 0.0343 / 2;\n  digitalWrite(LED, cm > 0 && cm < 30);\n  Serial.println(cm);\n  delay(100);\n}}\n", t("Prende el LED si hay algo a menos de 30 cm", "Light the LED when something is closer than 30 cm")))
}
fn sensor(a: &str, vr: &str, top: i32) -> Sk {
    sk("Leer un sensor", "Read a sensor", format!("// {}\nvoid setup() {{\n  Serial.begin(9600);\n}}\n\nvoid loop() {{\n  int lectura = analogRead({a});\n  float volts = lectura * {vr} / {top};\n  Serial.println(volts, 3);\n  delay(50);\n}}\n", t("Manda el voltaje por el puerto serie", "Print the voltage on the serial port")))
}
pub fn lcd() -> Sk {
    sk("LCD 16×2 paralelo", "Parallel LCD 16×2", "#include <LiquidCrystal.h>\n\n// RS, E, D4, D5, D6, D7\nLiquidCrystal lcd(12, 11, 5, 4, 3, 2);\n\nvoid setup() {\n  lcd.begin(16, 2);\n  lcd.print(\"Hola Mexicali!\");\n}\n\nvoid loop() {\n  lcd.setCursor(0, 1);\n  lcd.print(millis() / 1000.0, 1);\n  lcd.print(\" s\");\n  delay(200);\n}\n".into())
}
pub fn i2c_lcd() -> Sk {
    sk("LCD 16×2 por I²C", "I²C LCD 16×2", "#include <Wire.h>\n#include <LiquidCrystal_I2C.h>\n\nLiquidCrystal_I2C lcd(0x27, 16, 2);\n\nvoid setup() {\n  lcd.init();\n  lcd.backlight();\n  lcd.print(\"Hola!\");\n}\n\nvoid loop() {\n  lcd.setCursor(0, 1);\n  lcd.print(millis() / 1000);\n  lcd.print(\" s\");\n  delay(500);\n}\n".into())
}
fn dht(p: &str) -> Sk {
    sk("Temperatura y humedad (DHT22)", "Temperature and humidity (DHT22)", format!("#include <DHT.h>\n\nDHT dht({p}, DHT22);\n\nvoid setup() {{\n  Serial.begin(9600);\n  dht.begin();\n}}\n\nvoid loop() {{\n  float t = dht.readTemperature();\n  float h = dht.readHumidity();\n  Serial.print(t, 1);\n  Serial.print(\" C  \");\n  Serial.print(h, 0);\n  Serial.println(\" %\");\n  delay(500);\n}}\n"))
}
pub fn neo(p: &str) -> Sk {
    sk("Tira NeoPixel", "NeoPixel strip", format!("#include <Adafruit_NeoPixel.h>\n\nAdafruit_NeoPixel tira(8, {p}, NEO_GRB + NEO_KHZ800);\n\nvoid setup() {{\n  tira.begin();\n}}\n\nvoid loop() {{\n  static uint16_t tono = 0;\n  for (int i = 0; i < tira.numPixels(); i++) {{\n    tira.setPixelColor(i, tira.ColorHSV(tono + i * 8192, 255, 180));\n  }}\n  tira.show();\n  tono += 1024;\n  delay(30);\n}}\n"))
}
fn interrupt(b: &str, l: &str) -> Sk {
    sk("Interrupción con botón", "Button interrupt", format!("// {}\nconst int BOTON = {b};\nconst int LED = {l};\nvolatile int cuenta = 0;\n\nvoid contar() {{\n  cuenta++;\n}}\n\nvoid setup() {{\n  pinMode(BOTON, INPUT_PULLUP);\n  pinMode(LED, OUTPUT);\n  attachInterrupt(digitalPinToInterrupt(BOTON), contar, FALLING);\n  Serial.begin(9600);\n}}\n\nvoid loop() {{\n  digitalWrite(LED, cuenta % 2);\n  Serial.println(cuenta);\n  delay(50);\n}}\n", t("Cada pulsación dispara una interrupción", "Every press fires an interrupt")))
}
fn avr_c(p: char, b: u32) -> Sk {
    sk("C con registros", "Plain C with registers", format!("#include <avr/io.h>\n#include <util/delay.h>\n\nint main(void) {{\n  DDR{p} |= (1 << P{p}{b});\n  while (1) {{\n    PORT{p} ^= (1 << P{p}{b});\n    _delay_ms(250);\n  }}\n}}\n"))
}
fn avr_ctc() -> Sk {
    sk("Timer 1 en CTC (registros)", "Timer 1 in CTC (registers)", format!("// {}\n#include <avr/io.h>\n#include <avr/interrupt.h>\n\nISR(TIMER1_COMPA_vect) {{\n  PORTB ^= (1 << PB5);\n}}\n\nint main(void) {{\n  DDRB |= (1 << DDB5);\n  TCCR1A = 0;\n  TCCR1B = (1 << WGM12) | (1 << CS11) | (1 << CS10);  // CTC, clk/64\n  OCR1A = 24999;            // 16 MHz / 64 / 25000 = 10 Hz\n  TIMSK1 = (1 << OCIE1A);\n  sei();\n  while (1) {{ }}\n}}\n", t("El timer 1 interrumpe cada 100 ms y cambia PB5 (pin 13)", "Timer 1 interrupts every 100 ms and toggles PB5 (pin 13)")))
}
fn avr_pwm() -> Sk {
    sk("PWM con registros", "PWM with registers", format!("// {}\n#include <avr/io.h>\n#include <util/delay.h>\n\nint main(void) {{\n  DDRD |= (1 << DDD6);\n  TCCR0A = (1 << COM0A1) | (1 << WGM01) | (1 << WGM00);  // fast PWM\n  TCCR0B = (1 << CS01) | (1 << CS00);                    // clk/64: 976 Hz\n  uint8_t brillo = 0;\n  while (1) {{\n    OCR0A = brillo;\n    brillo += 15;\n    _delay_ms(20);\n  }}\n}}\n", t("Brillo de un LED en PD6 (pin 6) con el timer 0", "LED brightness on PD6 (pin 6) with timer 0")))
}
fn avr_int() -> Sk {
    sk("Interrupción externa INT0 (registros)", "External interrupt INT0 (registers)", format!("// {}\n#include <avr/io.h>\n#include <avr/interrupt.h>\n\nISR(INT0_vect) {{\n  PORTB ^= (1 << PB5);\n}}\n\nint main(void) {{\n  DDRB |= (1 << DDB5);\n  PORTD |= (1 << PD2);       // pull-up\n  EICRA = (1 << ISC01);      // {}\n  EIMSK = (1 << INT0);\n  sei();\n  while (1) {{ }}\n}}\n", t("Un botón de PD2 (pin 2) a GND cambia PB5", "A button from PD2 (pin 2) to GND toggles PB5"), t("flanco de bajada", "falling edge")))
}
fn avr_uart() -> Sk {
    sk("UART con registros", "UART with registers", "#include <avr/io.h>\n#include <util/delay.h>\n#define UBRR_9600 (F_CPU / 16 / 9600 - 1)\n\nvoid enviar(char c) {\n  while (!(UCSR0A & (1 << UDRE0)));\n  UDR0 = c;\n}\n\nvoid texto(const char *s) {\n  while (*s) enviar(*s++);\n}\n\nint main(void) {\n  UBRR0H = UBRR_9600 >> 8;\n  UBRR0L = UBRR_9600;\n  UCSR0B = (1 << RXEN0) | (1 << TXEN0);\n  UCSR0C = (1 << UCSZ01) | (1 << UCSZ00);  // 8N1\n  while (1) {\n    texto(\"Hola\\n\");\n    _delay_ms(100);\n  }\n}\n".into())
}
fn tiny_ctc() -> Sk {
    sk("Timer 1 con interrupción", "Timer 1 with interrupt", format!("// {}\n#include <avr/io.h>\n#include <avr/interrupt.h>\n\nISR(TIMER1_COMPA_vect) {{\n  PORTB ^= (1 << PB0);\n}}\n\nint main(void) {{\n  DDRB |= (1 << PB0);\n  TCCR1 = (1 << CTC1) | (1 << CS13) | (1 << CS12);  // clk/2048\n  OCR1C = 194;               // 8 MHz / 2048 / 195 = 20 Hz\n  OCR1A = 194;\n  TIMSK = (1 << OCIE1A);\n  sei();\n  while (1) {{ }}\n}}\n", t("Cambia PB0 cada 50 ms", "Toggles PB0 every 50 ms")))
}
fn pic_timer() -> Sk {
    sk("Interrupción de TMR0 (XC8)", "TMR0 interrupt (XC8)", format!("// {}\n#include <xc.h>\n#define _XTAL_FREQ 4000000\n\nvolatile unsigned char cuenta = 0;\n\nvoid __interrupt() isr(void) {{\n  if (INTCONbits.TMR0IF) {{\n    INTCONbits.TMR0IF = 0;\n    TMR0 = 6;                 // 250 x 16 us = 4 ms\n    if (++cuenta == 25) {{\n      cuenta = 0;\n      PORTBbits.RB0 = !PORTBbits.RB0;\n    }}\n  }}\n}}\n\nvoid main(void) {{\n  TRISBbits.TRISB0 = 0;\n  OPTION_REG = 0x83;          // {}\n  TMR0 = 6;\n  INTCONbits.TMR0IE = 1;\n  INTCONbits.GIE = 1;\n  while (1) {{ }}\n}}\n", t("RB0 cambia cada 100 ms", "RB0 toggles every 100 ms"), t("reloj interno, prescaler 1:16", "internal clock, prescaler 1:16")))
}
fn stm_regs() -> Sk {
    sk("GPIO con registros", "GPIO with registers", format!("// {}\n#include \"stm32f1xx_hal.h\"\n\nint main(void) {{\n  HAL_Init();\n  RCC->APB2ENR |= RCC_APB2ENR_IOPCEN;   // {}\n  GPIOC->CRH &= ~(0xF << 20);\n  GPIOC->CRH |= (0x2 << 20);            // {}\n  while (1) {{\n    GPIOC->BSRR = (1 << 13);\n    HAL_Delay(200);\n    GPIOC->BRR = (1 << 13);\n    HAL_Delay(200);\n  }}\n}}\n", t("Parpadea PC13 con registros; HAL solo mide el tiempo", "Blink PC13 with registers; HAL only keeps time"), t("reloj del puerto C", "port C clock"), t("PC13: salida push-pull, 2 MHz", "PC13: push-pull output, 2 MHz")))
}
fn esp_timer() -> Sk {
    sk("Timer de hardware", "Hardware timer", format!("// {}\nconst int LED = 2;\nhw_timer_t *timer = NULL;\nvolatile bool estado = false;\n\nvoid IRAM_ATTR alTiempo() {{\n  estado = !estado;\n  digitalWrite(LED, estado);\n}}\n\nvoid setup() {{\n  pinMode(LED, OUTPUT);\n  timer = timerBegin(1000000);            // 1 MHz\n  timerAttachInterrupt(timer, &alTiempo);\n  timerAlarm(timer, 100000, true, 0);     // {}\n}}\n\nvoid loop() {{\n}}\n", t("Un timer cambia el LED sin usar delay (núcleo Arduino 3.x)", "A timer toggles the LED without delay (Arduino core 3.x)"), t("cada 100 ms, se repite", "every 100 ms, repeating")))
}
fn esp_tasks() -> Sk {
    sk("Dos tareas de FreeRTOS", "Two FreeRTOS tasks", format!("// {}\nvoid tareaLed(void *p) {{\n  pinMode(2, OUTPUT);\n  while (1) {{\n    digitalWrite(2, !digitalRead(2));\n    vTaskDelay(pdMS_TO_TICKS(100));\n  }}\n}}\n\nvoid tareaTexto(void *p) {{\n  int n = 0;\n  for (;;) {{\n    Serial.println(n++);\n    vTaskDelay(pdMS_TO_TICKS(150));\n  }}\n}}\n\nvoid setup() {{\n  Serial.begin(115200);\n  xTaskCreatePinnedToCore(tareaLed, \"led\", 2048, NULL, 1, NULL, 0);\n  xTaskCreatePinnedToCore(tareaTexto, \"texto\", 2048, NULL, 1, NULL, 1);\n}}\n\nvoid loop() {{\n  vTaskDelay(1000);\n}}\n", t("Cada tarea tiene su propio ritmo", "Each task keeps its own pace")))
}
fn pic_blink() -> Sk {
    sk("C para XC8", "XC8 C", "#include <xc.h>\n#define _XTAL_FREQ 4000000\n\nvoid main(void) {\n  TRISBbits.TRISB0 = 0;   // RB0: salida\n  while (1) {\n    PORTBbits.RB0 = 1;\n    __delay_ms(250);\n    PORTBbits.RB0 = 0;\n    __delay_ms(250);\n  }\n}\n".into())
}
fn pic_adc() -> Sk {
    sk("Lectura analógica (XC8)", "Analog reading (XC8)", "#include <xc.h>\n#define _XTAL_FREQ 4000000\n\nvoid main(void) {\n  TRISB = 0x00;\n  TRISA = 0x01;\n  ADCON1 = 0x80;          // AN0 analogica, justificado a la derecha\n  ADCON0 = 0x41;          // canal 0, ADC encendido\n  while (1) {\n    __delay_us(20);\n    GO_nDONE = 1;\n    while (GO_nDONE);\n    unsigned int x = (ADRESH << 8) | ADRESL;\n    PORTB = x >> 2;       // 8 bits altos en el puerto B\n    __delay_ms(20);\n  }\n}\n".into())
}
fn esp_temp() -> Sk {
    sk("Temperatura (TMP36)", "Temperature (TMP36)", format!("// {}\nconst int SENSOR = 34;\nconst int LED = 2;\n\nvoid setup() {{\n  pinMode(LED, OUTPUT);\n  Serial.begin(115200);\n}}\n\nvoid loop() {{\n  float volts = analogRead(SENSOR) * 3.3 / 4095;\n  float celsius = (volts - 0.5) * 100;\n  Serial.println(celsius, 1);\n  digitalWrite(LED, celsius > 30);\n  delay(100);\n}}\n", t("TMP36 en GPIO34; el LED prende arriba de 30 °C", "TMP36 on GPIO34; the LED lights above 30 °C")))
}
fn esp_idf() -> Sk {
    sk("Estilo ESP-IDF", "ESP-IDF style", "#include \"driver/gpio.h\"\n#include \"freertos/FreeRTOS.h\"\n#include \"freertos/task.h\"\n#include \"esp_log.h\"\n\n#define LED GPIO_NUM_2\n\nvoid app_main(void) {\n  int nivel = 0;\n  gpio_set_direction(LED, GPIO_MODE_OUTPUT);\n  while (1) {\n    gpio_set_level(LED, nivel);\n    ESP_LOGI(\"blink\", \"nivel = %d\", nivel);\n    nivel = !nivel;\n    vTaskDelay(pdMS_TO_TICKS(250));\n  }\n}\n".into())
}
fn hal() -> Sk {
    sk("Estilo STM32 HAL", "STM32 HAL style", "#include \"stm32f1xx_hal.h\"\n\nint main(void) {\n  HAL_Init();\n  __HAL_RCC_GPIOC_CLK_ENABLE();\n\n  GPIO_InitTypeDef io = {0};\n  io.Pin = GPIO_PIN_13;\n  io.Mode = GPIO_MODE_OUTPUT_PP;\n  io.Speed = GPIO_SPEED_FREQ_LOW;\n  HAL_GPIO_Init(GPIOC, &io);\n\n  while (1) {\n    HAL_GPIO_TogglePin(GPIOC, GPIO_PIN_13);\n    HAL_Delay(250);\n  }\n}\n".into())
}
fn pico() -> Sk {
    sk("Pico SDK", "Pico SDK", "#include \"pico/stdlib.h\"\n\nint main() {\n  const uint LED = PICO_DEFAULT_LED_PIN;\n  gpio_init(LED);\n  gpio_set_dir(LED, GPIO_OUT);\n  while (true) {\n    gpio_put(LED, 1);\n    sleep_ms(250);\n    gpio_put(LED, 0);\n    sleep_ms(250);\n  }\n}\n".into())
}
pub fn oled() -> Sk {
    sk("Pantalla OLED", "OLED display", "#include <Wire.h>\n#include <Adafruit_GFX.h>\n#include <Adafruit_SSD1306.h>\n\nAdafruit_SSD1306 oled(128, 64, &Wire, -1);\nint x = 0;\n\nvoid setup() {\n  oled.begin(SSD1306_SWITCHCAPVCC, 0x3C);\n}\n\nvoid loop() {\n  oled.clearDisplay();\n  oled.setTextColor(SSD1306_WHITE);\n  oled.setTextSize(2);\n  oled.setCursor(10, 6);\n  oled.print(\"Circuit\");\n  oled.setTextSize(1);\n  oled.setCursor(10, 28);\n  oled.print(millis());\n  oled.print(\" ms\");\n  oled.drawRect(0, 0, 128, 64, SSD1306_WHITE);\n  oled.fillCircle(10 + x, 50, 6, SSD1306_WHITE);\n  oled.display();\n  x = (x + 6) % 108;\n  delay(20);\n}\n".into())
}
pub fn motion() -> Sk {
    sk("Inclinación (MPU6050)", "Tilt (MPU6050)", format!("// {}\n#include <Wire.h>\n#include <Adafruit_MPU6050.h>\n#include <Adafruit_Sensor.h>\n\nAdafruit_MPU6050 mpu;\n\nvoid setup() {{\n  Serial.begin(115200);\n  if (!mpu.begin()) {{\n    Serial.println(\"{}\");\n    while (1) delay(10);\n  }}\n}}\n\nvoid loop() {{\n  sensors_event_t a, g, temp;\n  mpu.getEvent(&a, &g, &temp);\n  float angulo = atan2(a.acceleration.x, a.acceleration.z) * 57.3;\n  Serial.print(\"X: \");\n  Serial.print(a.acceleration.x);\n  Serial.print(\"  {}: \");\n  Serial.println(angulo, 1);\n  delay(200);\n}}\n", t("Mueve la aceleración del sensor y mira el ángulo", "Move the acceleration of the sensor and watch the angle"), t("No encuentro el MPU6050", "MPU6050 not found"), t("Angulo", "Angle")))
}
pub fn weather() -> Sk {
    sk("Presión y altitud (BMP280)", "Pressure and altitude (BMP280)", format!("// {}\n#include <Wire.h>\n#include <Adafruit_BMP280.h>\n\nAdafruit_BMP280 bmp;\n\nvoid setup() {{\n  Serial.begin(115200);\n  if (!bmp.begin(0x76)) {{\n    Serial.println(\"{}\");\n    while (1) delay(10);\n  }}\n}}\n\nvoid loop() {{\n  Serial.print(bmp.readTemperature(), 1);\n  Serial.print(\" C  \");\n  Serial.print(bmp.readPressure() / 100, 1);\n  Serial.print(\" hPa  \");\n  Serial.print(bmp.readAltitude(1013.25), 0);\n  Serial.println(\" m\");\n  delay(500);\n}}\n", t("Lee el sensor cada medio segundo", "Reads the sensor twice a second"), t("No encuentro el BMP280", "BMP280 not found")))
}
pub fn clock() -> Sk {
    sk("Reloj con DS1307 y LCD", "Clock with DS1307 and LCD", "#include <Wire.h>\n#include <RTClib.h>\n#include <LiquidCrystal_I2C.h>\n\nRTC_DS1307 rtc;\nLiquidCrystal_I2C lcd(0x27, 16, 2);\nchar texto[17];\n\nvoid setup() {\n  rtc.begin();\n  lcd.init();\n  lcd.backlight();\n}\n\nvoid loop() {\n  DateTime n = rtc.now();\n  sprintf(texto, \"%02d/%02d/%04d\", n.day(), n.month(), n.year());\n  lcd.setCursor(3, 0);\n  lcd.print(texto);\n  sprintf(texto, \"%02d:%02d:%02d\", n.hour(), n.minute(), n.second());\n  lcd.setCursor(4, 1);\n  lcd.print(texto);\n  delay(250);\n}\n".into())
}
