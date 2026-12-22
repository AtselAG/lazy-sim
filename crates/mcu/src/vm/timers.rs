//! Hardware that keeps running beside the program (timers and the pins they own, pin edges, ADC, serial port)
//! and the interrupts it raises. Nothing is stepped: `sync` works out what happened since the last look, and
//! `wake` is the next moment that needs attention, so a program without interrupts pays one comparison.
use super::*;
pub(super) const NEVER: f64 = f64::INFINITY;
/// Most compare channels a timer has.
const CH: usize = 3;
/// Where the flag of a channel sits in `Tim::bits`.
const FLAG: [usize; CH] = [1, 2, 4];
/// No pin.
const NP: u16 = u16::MAX;
/// Bits of a register: (register index, mask).
type Bit = (usize, u32);
/// What touching a register sets off.
#[derive(Clone, Copy)]
pub(super) enum Role {
    Plain,
    Timer(usize),
    Count(usize),
    Clear,
    Edges,
    Sreg,
    Data,
    Send,
    UartA,
    Adc,
    Conv,
    PicAdc,
    Option,
    Ccp,
}
pub(super) enum To {
    Call(usize),
    Flag(Bit),
}
/// A pin being watched. Modes: 0 low level, 1 change, 2 falling, 3 rising. `hit` waits for its turn to run.
pub(super) struct Irq {
    pub pin: u16,
    pub mode: i64,
    pub to: To,
    next: f64,
    hit: Option<f64>,
}
/// An interrupt of the chip: runs `f` when `on` and `flag` are set (and `gate`, on a PIC). `keep`: the flag stays until the cause goes away.
struct Int {
    name: &'static str,
    f: Option<usize>,
    on: Bit,
    flag: Bit,
    gate: Bit,
    keep: bool,
}
/// Something a timer does every lap, `at` ticks after the lap starts (0 = when it wraps). `out`: channel and 0 toggle, 1 clear, 2 set.
struct Ev {
    at: u64,
    flag: Bit,
    out: Option<(usize, u8)>,
}
/// Counts `p0, p0 + 1, …` from `t0`. The first lap has `lap` ticks, the rest `per`; `n` ticks are already accounted for.
#[derive(Default)]
struct Tim {
    hz: f64,
    t0: f64,
    p0: u64,
    lap: u64,
    per: u64,
    top: u64,
    dual: bool,
    n: u64,
    laps: u64,
    post: u64,
    ev: Vec<Ev>,
    cnt: usize,
    /// Two control registers and the compare values of channels A, B and C.
    r: [usize; 5],
    icr: usize,
    wide: bool,
    flag: usize,
    /// Flags: overflow, compare A, compare B, capture, compare C.
    bits: [u32; 5],
    pins: [u16; CH],
    lv: [bool; CH],
    tone: [Option<u64>; CH],
}
impl Tim {
    fn ticks(&self, t: f64) -> u64 {
        ((t - self.t0) * self.hz + 1e-6).max(0.0) as u64
    }
    fn time(&self, n: u64) -> f64 {
        self.t0 + n as f64 / self.hz
    }
    fn wraps(&self, n: u64) -> u64 {
        if n < self.lap {
            0
        } else {
            1 + (n - self.lap) / self.per
        }
    }
    fn phase(&self) -> u64 {
        if self.n < self.lap {
            self.p0 + self.n
        } else {
            (self.n - self.lap) % self.per
        }
    }
    fn value(&self) -> u64 {
        let p = self.phase();
        if self.dual && p > self.top {
            2 * self.top - p
        } else {
            p
        }
    }
    /// First tick after `n` when an event happens.
    fn next(&self, e: &Ev, n: u64) -> Option<u64> {
        if e.at == 0 {
            let done = self.laps + self.wraps(n);
            let k = (done / self.post + 1) * self.post - self.laps;
            return Some(self.lap + (k - 1) * self.per);
        }
        if self.p0 + n < e.at && e.at <= self.p0 + self.lap {
            return Some(e.at - self.p0);
        }
        if e.at > self.per {
            return None;
        }
        let first = self.lap + e.at;
        Some(if n < first { first } else { first + ((n - first) / self.per + 1) * self.per })
    }
}
/// `hw_timer_t` of an ESP32.
struct Esp {
    hz: f64,
    t0: f64,
    held: f64,
    alarm: f64,
    reload: bool,
    left: i64,
    on: bool,
    run: bool,
    f: Option<usize>,
    hit: bool,
}
impl Esp {
    fn count(&self, now: f64) -> f64 {
        if self.run {
            ((now - self.t0) * self.hz + 1e-6).floor()
        } else {
            self.held
        }
    }
    fn due(&self) -> f64 {
        if self.on && self.run {
            self.t0 + self.alarm / self.hz
        } else {
            NEVER
        }
    }
}
pub(super) struct Hw {
    pub role: Vec<Role>,
    tims: Vec<Tim>,
    ints: Vec<Int>,
    esp: Vec<Esp>,
    adc: usize,
    adcsra: usize,
    adc_at: f64,
    ua: usize,
    tx_free: f64,
    tx_end: f64,
    sent: bool,
    again: u32,
}
impl Default for Hw {
    fn default() -> Hw {
        Hw {
            role: vec![],
            tims: vec![],
            ints: vec![],
            esp: vec![],
            adc: usize::MAX,
            adcsra: usize::MAX,
            adc_at: NEVER,
            ua: usize::MAX,
            tx_free: 0.0,
            tx_end: 0.0,
            sent: false,
            again: 0,
        }
    }
}
enum Src {
    Pin(usize),
    Esp(usize),
    Int(usize),
}

/// Interrupts in order of priority: name, enable register and bit, flag register and bit.
type Row = (&'static str, &'static str, u8, &'static str, u8);
const MEGA: &[Row] = &[
    ("INT0", "EIMSK", 0, "EIFR", 0),
    ("INT1", "EIMSK", 1, "EIFR", 1),
    ("PCINT0", "PCICR", 0, "PCIFR", 0),
    ("PCINT1", "PCICR", 1, "PCIFR", 1),
    ("PCINT2", "PCICR", 2, "PCIFR", 2),
    ("TIMER2_COMPA", "TIMSK2", 1, "TIFR2", 1),
    ("TIMER2_COMPB", "TIMSK2", 2, "TIFR2", 2),
    ("TIMER2_OVF", "TIMSK2", 0, "TIFR2", 0),
    ("TIMER1_CAPT", "TIMSK1", 5, "TIFR1", 5),
    ("TIMER1_COMPA", "TIMSK1", 1, "TIFR1", 1),
    ("TIMER1_COMPB", "TIMSK1", 2, "TIFR1", 2),
    ("TIMER1_OVF", "TIMSK1", 0, "TIFR1", 0),
    ("TIMER0_COMPA", "TIMSK0", 1, "TIFR0", 1),
    ("TIMER0_COMPB", "TIMSK0", 2, "TIFR0", 2),
    ("TIMER0_OVF", "TIMSK0", 0, "TIFR0", 0),
    ("USART_RX", "UCSR0B", 7, "UCSR0A", 7),
    ("USART_UDRE", "UCSR0B", 5, "UCSR0A", 5),
    ("USART_TX", "UCSR0B", 6, "UCSR0A", 6),
    ("ADC", "ADCSRA", 3, "ADCSRA", 4),
];
const M2560: &[Row] = &[
    ("INT0", "EIMSK", 0, "EIFR", 0),
    ("INT1", "EIMSK", 1, "EIFR", 1),
    ("INT2", "EIMSK", 2, "EIFR", 2),
    ("INT3", "EIMSK", 3, "EIFR", 3),
    ("INT4", "EIMSK", 4, "EIFR", 4),
    ("INT5", "EIMSK", 5, "EIFR", 5),
    ("INT6", "EIMSK", 6, "EIFR", 6),
    ("INT7", "EIMSK", 7, "EIFR", 7),
    ("PCINT0", "PCICR", 0, "PCIFR", 0),
    ("PCINT1", "PCICR", 1, "PCIFR", 1),
    ("PCINT2", "PCICR", 2, "PCIFR", 2),
    ("TIMER2_COMPA", "TIMSK2", 1, "TIFR2", 1),
    ("TIMER2_COMPB", "TIMSK2", 2, "TIFR2", 2),
    ("TIMER2_OVF", "TIMSK2", 0, "TIFR2", 0),
    ("TIMER1_CAPT", "TIMSK1", 5, "TIFR1", 5),
    ("TIMER1_COMPA", "TIMSK1", 1, "TIFR1", 1),
    ("TIMER1_COMPB", "TIMSK1", 2, "TIFR1", 2),
    ("TIMER1_COMPC", "TIMSK1", 3, "TIFR1", 3),
    ("TIMER1_OVF", "TIMSK1", 0, "TIFR1", 0),
    ("TIMER0_COMPA", "TIMSK0", 1, "TIFR0", 1),
    ("TIMER0_COMPB", "TIMSK0", 2, "TIFR0", 2),
    ("TIMER0_OVF", "TIMSK0", 0, "TIFR0", 0),
    ("USART0_RX", "UCSR0B", 7, "UCSR0A", 7),
    ("USART0_UDRE", "UCSR0B", 5, "UCSR0A", 5),
    ("USART0_TX", "UCSR0B", 6, "UCSR0A", 6),
    ("ADC", "ADCSRA", 3, "ADCSRA", 4),
    ("TIMER3_CAPT", "TIMSK3", 5, "TIFR3", 5),
    ("TIMER3_COMPA", "TIMSK3", 1, "TIFR3", 1),
    ("TIMER3_COMPB", "TIMSK3", 2, "TIFR3", 2),
    ("TIMER3_COMPC", "TIMSK3", 3, "TIFR3", 3),
    ("TIMER3_OVF", "TIMSK3", 0, "TIFR3", 0),
    ("TIMER4_CAPT", "TIMSK4", 5, "TIFR4", 5),
    ("TIMER4_COMPA", "TIMSK4", 1, "TIFR4", 1),
    ("TIMER4_COMPB", "TIMSK4", 2, "TIFR4", 2),
    ("TIMER4_COMPC", "TIMSK4", 3, "TIFR4", 3),
    ("TIMER4_OVF", "TIMSK4", 0, "TIFR4", 0),
    ("TIMER5_CAPT", "TIMSK5", 5, "TIFR5", 5),
    ("TIMER5_COMPA", "TIMSK5", 1, "TIFR5", 1),
    ("TIMER5_COMPB", "TIMSK5", 2, "TIFR5", 2),
    ("TIMER5_COMPC", "TIMSK5", 3, "TIFR5", 3),
    ("TIMER5_OVF", "TIMSK5", 0, "TIFR5", 0),
];
const M32: &[Row] = &[
    ("INT0", "GICR", 6, "GIFR", 6),
    ("INT1", "GICR", 7, "GIFR", 7),
    ("INT2", "GICR", 5, "GIFR", 5),
    ("TIMER2_COMP", "TIMSK", 7, "TIFR", 7),
    ("TIMER2_OVF", "TIMSK", 6, "TIFR", 6),
    ("TIMER1_CAPT", "TIMSK", 5, "TIFR", 5),
    ("TIMER1_COMPA", "TIMSK", 4, "TIFR", 4),
    ("TIMER1_COMPB", "TIMSK", 3, "TIFR", 3),
    ("TIMER1_OVF", "TIMSK", 2, "TIFR", 2),
    ("TIMER0_COMP", "TIMSK", 1, "TIFR", 1),
    ("TIMER0_OVF", "TIMSK", 0, "TIFR", 0),
    ("USART_RXC", "UCSR0B", 7, "UCSR0A", 7),
    ("USART_UDRE", "UCSR0B", 5, "UCSR0A", 5),
    ("USART_TXC", "UCSR0B", 6, "UCSR0A", 6),
    ("ADC", "ADCSRA", 3, "ADCSRA", 4),
];
const TINY: &[Row] = &[
    ("INT0", "GIMSK", 6, "GIFR", 6),
    ("PCINT0", "GIMSK", 5, "GIFR", 5),
    ("TIMER1_COMPA", "TIMSK", 6, "TIFR", 6),
    ("TIMER1_OVF", "TIMSK", 2, "TIFR", 2),
    ("TIMER0_OVF", "TIMSK", 1, "TIFR", 1),
    ("ADC", "ADCSRA", 3, "ADCSRA", 4),
    ("TIMER1_COMPB", "TIMSK", 5, "TIFR", 5),
    ("TIMER0_COMPA", "TIMSK", 4, "TIFR", 4),
    ("TIMER0_COMPB", "TIMSK", 3, "TIFR", 3),
];
const PIC: &[Row] = &[
    ("INTF", "INTCON", 4, "INTCON", 1),
    ("TMR0IF", "INTCON", 5, "INTCON", 2),
    ("RBIF", "INTCON", 3, "INTCON", 0),
    ("TMR1IF", "PIE1", 0, "PIR1", 0),
    ("TMR2IF", "PIE1", 1, "PIR1", 1),
    ("TXIF", "PIE1", 4, "PIR1", 4),
    ("RCIF", "PIE1", 5, "PIR1", 5),
    ("ADIF", "PIE1", 6, "PIR1", 6),
];
/// Real vectors whose peripheral is not simulated.
const OTHER: &[&str] = &[
    "WDT",
    "SPI_STC",
    "EE_READY",
    "EE_RDY",
    "ANALOG_COMP",
    "ANA_COMP",
    "TWI",
    "SPM_READY",
    "USI_START",
    "USI_OVF",
    "USART1_RX",
    "USART1_UDRE",
    "USART1_TX",
];
fn rows(c: &Chip) -> &'static [Row] {
    match c.core {
        "avr" if regs::tiny(c) => TINY,
        "avr" if regs::big(c) => M2560,
        "avr" if regs::m32(c) => M32,
        "avr" => MEGA,
        "pic" => PIC,
        _ => &[],
    }
}
fn plain(v: &str) -> String {
    v.strip_suffix("_vect").unwrap_or(v).replace("TIM0_", "TIMER0_").replace("TIM1_", "TIMER1_")
}
/// Name of an interrupt as `ISR(...)` gives it: Some(true) works, Some(false) exists but never fires, None is a mistake.
pub fn vector(c: &Chip, v: &str) -> Option<bool> {
    if c.core != "avr" || !v.ends_with("_vect") {
        return None;
    }
    let n = plain(v);
    if rows(c).iter().any(|r| r.0 == n) {
        Some(true)
    } else if OTHER.contains(&n.as_str()) {
        Some(false)
    } else {
        None
    }
}

impl<'a> Vm<'a> {
    /// Registers after reset. `arduino`: also what its core sets up before setup().
    pub(super) fn hw_start(&mut self, arduino: bool) {
        let c = self.chip;
        self.regs = vec![0; regs::count(c)];
        let names = regs::mem_regs(c);
        if regs::f4(c) {
            // the debug pins start in their alternate function
            self.regs[0] = 0xA800_0000;
            self.regs[16] = 0x280;
            self.regs[3 * 16] = 0x83
        } else if c.core == "stm32" {
            for b in 0..3 {
                self.regs[b * 16] = 0x4444_4444;
                self.regs[b * 16 + 1] = 0x4444_4444
            }
            self.regs[3 * 16] = 0x83
        }
        if names.is_empty() {
            return;
        }
        let at = |n: &str| names.iter().position(|x| *x == n).unwrap_or(usize::MAX);
        let mut init = |v: &[(&str, u32)]| {
            for (n, x) in v {
                if let Some(r) = self.regs.get_mut(at(n)) {
                    *r = *x
                }
            }
        };
        let mut tims: Vec<Tim> = vec![];
        let mut tim = |r: [&str; 4], cnt: &str, flag: &str, bits: [u32; 4], pins: [u16; 2]| {
            tims.push(Tim {
                r: [at(r[0]), at(r[1]), at(r[2]), at(r[3]), usize::MAX],
                icr: at("ICR1"),
                wide: cnt == "TCNT1" && !regs::tiny(c),
                cnt: at(cnt),
                flag: at(flag),
                bits: [bits[0], bits[1], bits[2], bits[3], 0],
                pins: [pins[0], pins[1], NP],
                per: 256,
                lap: 256,
                top: 255,
                post: 1,
                ..Default::default()
            })
        };
        if c.core == "pic" {
            init(&[("OPTION_REG", 255), ("PR2", 255), ("TXSTA", 2), ("ANSEL", 255), ("ANSELH", 63)]);
            init(&[("T0CON", 255), ("INTCON2", 0xF5), ("CMCON", 7 * regs::p18(c) as u32)]);
            tim(
                [if regs::p18(c) { "T0CON" } else { "OPTION_REG" }, "", "", ""],
                "TMR0",
                "INTCON",
                [4, 0, 0, 0],
                [0; 2],
            );
            tim(["T1CON", "", "", ""], "TMR1", "PIR1", [1, 0, 0, 0], [0; 2]);
            tim(["T2CON", "PR2", "", ""], "TMR2", "PIR1", [2, 0, 0, 0], [0; 2])
        } else if regs::tiny(c) {
            init(&[("OCR1C", 255)]);
            if arduino {
                init(&[("TCCR0A", 3), ("TCCR0B", 3), ("TCCR1", 7), ("TIMSK", 2), ("ADCSRA", 0x86)])
            }
            tim(["TCCR0A", "TCCR0B", "OCR0A", "OCR0B"], "TCNT0", "TIFR", [2, 16, 8, 0], [0, 1]);
            tim(["TCCR1", "GTCCR", "OCR1A", "OCR1B"], "TCNT1", "TIFR", [4, 64, 32, 0], [1, 4])
        } else if regs::m32(c) {
            init(&[("UCSR0A", 0x20), ("UCSR0C", 0x86)]);
            if arduino {
                let on = [
                    ("TCCR0", 0x4B),
                    ("TIMSK", 1),
                    ("TCCR1A", 1),
                    ("TCCR1B", 3),
                    ("TCCR2", 0x44),
                    ("ADCSRA", 0x87),
                ];
                init(&on)
            }
            tim(["TCCR0", "", "OCR0", ""], "TCNT0", "TIFR", [1, 2, 0, 0], [3, NP]);
            tim(["TCCR1A", "TCCR1B", "OCR1A", "OCR1B"], "TCNT1", "TIFR", [4, 16, 8, 32], [13, 12]);
            tim(["TCCR2", "", "OCR2", ""], "TCNT2", "TIFR", [64, 128, 0, 0], [15, NP])
        } else {
            init(&[("UCSR0A", 0x20), ("UCSR0C", 6)]);
            if arduino {
                init(&[
                    ("TCCR0A", 3),
                    ("TCCR0B", 3),
                    ("TIMSK0", 1),
                    ("TCCR1A", 1),
                    ("TCCR1B", 3),
                    ("TCCR2A", 1),
                    ("TCCR2B", 4),
                    ("ADCSRA", 0x87),
                ])
            }
            tim(["TCCR0A", "TCCR0B", "OCR0A", "OCR0B"], "TCNT0", "TIFR0", [1, 2, 4, 0], [6, 5]);
            tim(["TCCR1A", "TCCR1B", "OCR1A", "OCR1B"], "TCNT1", "TIFR1", [1, 2, 4, 32], [9, 10]);
            tim(["TCCR2A", "TCCR2B", "OCR2A", "OCR2B"], "TCNT2", "TIFR2", [1, 2, 4, 0], [11, 3]);
            if regs::big(c) {
                if arduino {
                    for (a, b) in [("TCCR3A", "TCCR3B"), ("TCCR4A", "TCCR4B"), ("TCCR5A", "TCCR5B")] {
                        init(&[(a, 1), (b, 3)])
                    }
                }
                let more = [(3, [5, 2, 3]), (4, [6, 7, 8]), (5, [46, 45, 44])];
                for (n, pins) in more {
                    let r = |s: &str| at(&s.replace('n', &n.to_string()));
                    tims.push(Tim {
                        r: ["TCCRnA", "TCCRnB", "OCRnA", "OCRnB", "OCRnC"].map(r),
                        icr: r("ICRn"),
                        wide: true,
                        cnt: r("TCNTn"),
                        flag: r("TIFRn"),
                        bits: [1, 2, 4, 32, 8],
                        pins,
                        per: 256,
                        lap: 256,
                        top: 255,
                        post: 1,
                        ..Default::default()
                    })
                }
                // the first three sit on other pins, and timer 1 has a third channel
                tims[0].pins = [13, 4, NP];
                tims[1].pins = [11, 12, 13];
                tims[1].r[4] = at("OCR1C");
                tims[1].bits[4] = 8;
                tims[2].pins = [10, 9, NP]
            }
        }
        let role = |n: &str| match n {
            "TIFR0" | "TIFR1" | "TIFR2" | "TIFR3" | "TIFR4" | "TIFR5" | "TIFR" | "EIFR" | "PCIFR"
            | "GIFR" => Role::Clear,
            "GICR" | "MCUCSR" | "EICRA" | "EICRB" | "EIMSK" | "PCICR" | "PCMSK0" | "PCMSK1" | "PCMSK2"
            | "PCMSK" | "GIMSK" | "MCUCR" | "INTCON" => Role::Edges,
            "SREG" => Role::Sreg,
            "UDR0" | "RCREG" => Role::Data,
            "TXREG" => Role::Send,
            "UCSR0A" => Role::UartA,
            "ADCSRA" => Role::Adc,
            "ADC" => Role::Conv,
            "ADCON0" => Role::PicAdc,
            "OPTION_REG" | "INTCON2" => Role::Option,
            "T1CON" => Role::Timer(1),
            "PR2" | "T2CON" | "CCPR1" | "CCPR2" | "CCP1CON" | "CCP2CON" => Role::Ccp,
            "ICR1" => Role::Timer(1),
            "OCR1C" if regs::tiny(c) => Role::Timer(1),
            _ => {
                let i = at(n);
                if let Some(k) = tims.iter().position(|t| t.cnt == i) {
                    Role::Count(k)
                } else if let Some(k) = tims.iter().position(|t| t.r.contains(&i) || t.wide && t.icr == i) {
                    Role::Timer(k)
                } else {
                    Role::Plain
                }
            }
        };
        let role = names.iter().map(|n| role(n)).collect();
        let gate = |r: &Row| if r.1 == "PIE1" { (at("INTCON"), 0x40) } else { (0, 0) };
        let ints = rows(c)
            .iter()
            .map(|r| Int {
                name: r.0,
                f: self.p.vectors.iter().find(|v| c.core == "pic" || plain(v.0) == r.0).map(|v| *v.1),
                on: (at(r.1), 1 << r.2),
                flag: (at(r.3), 1 << r.4),
                gate: gate(r),
                keep: c.core == "pic"
                    || matches!(r.0, "USART_RX" | "USART_RXC" | "USART_UDRE" | "USART0_RX" | "USART0_UDRE"),
            })
            .collect();
        self.hw = Hw {
            role,
            ints,
            adc: at("ADC"),
            adcsra: at("ADCSRA"),
            ua: at(if c.core == "pic" { "PIR1" } else { "UCSR0A" }),
            ..Default::default()
        };
        self.hw.tims = tims;
        self.masked = c.core == "avr" && !arduino;
        for k in 0..self.hw.tims.len() {
            let _ = self.tim_set(k, None);
        }
        self.plan()
    }
    pub(super) fn note(&mut self, s: String) {
        let l = self.line;
        if !self.out.notes.iter().any(|n| n.1 == s) {
            self.out.notes.push((l, s))
        }
    }
    // ---- time ----
    fn open(&self) -> bool {
        !self.busy && if self.chip.core == "pic" { self.reg("INTCON") & 0x80 != 0 } else { !self.masked }
    }
    fn armed(&self, i: &Int) -> bool {
        i.f.is_some() && self.regs[i.on.0] & i.on.1 != 0 && self.regs[i.gate.0] & i.gate.1 == i.gate.1
    }
    fn ready(&self) -> Option<Src> {
        if !self.open() {
            return None;
        }
        let mut best: Option<(f64, usize)> = None;
        for (k, q) in self.irq.iter().enumerate() {
            if let Some(t) = q.hit {
                if best.map_or(true, |b| t < b.0) {
                    best = Some((t, k))
                }
            }
        }
        if let Some(b) = best {
            return Some(Src::Pin(b.1));
        }
        if let Some(k) = self.hw.esp.iter().position(|h| h.hit) {
            return Some(Src::Esp(k));
        }
        self.hw.ints.iter().position(|i| self.regs[i.flag.0] & i.flag.1 != 0 && self.armed(i)).map(Src::Int)
    }
    /// Next moment something has to be done on time: an interrupt that can run, or a pin a timer moves.
    fn event(&self) -> f64 {
        let open = self.open();
        let hw = &self.hw;
        let mut w = hw.adc_at;
        let on = |b: Bit| open && hw.ints.iter().any(|i| i.flag == b && self.armed(i));
        for t in &hw.tims {
            if t.hz <= 0.0 {
                continue;
            }
            for e in &t.ev {
                let out = e
                    .out
                    .map_or(false, |(c, how)| t.tone[c].is_none() && (how == 0 || t.lv[c] != (how == 2)));
                if out || on(e.flag) {
                    if let Some(n) = t.next(e, t.n) {
                        w = w.min(t.time(n))
                    }
                }
            }
        }
        if open {
            for q in &self.irq {
                match q.to {
                    To::Call(_) => w = w.min(q.next),
                    To::Flag(b) => {
                        if on(b) {
                            w = w.min(if q.mode == 0 {
                                self.cross(q.pin, self.now, false, self.end).map_or(NEVER, |t| t + 1e-7)
                            } else {
                                q.next
                            })
                        }
                    }
                }
            }
            for h in &hw.esp {
                if h.f.is_some() {
                    w = w.min(h.due())
                }
            }
            for i in &hw.ints {
                if i.flag.0 == hw.ua && self.armed(i) {
                    let t = match i.name {
                        "USART_RX" | "USART_RXC" | "USART0_RX" | "RCIF" => {
                            self.q.rx.get(self.rx).map_or(NEVER, |x| x.0)
                        }
                        "USART_UDRE" | "USART0_UDRE" | "TXIF" => hw.tx_free,
                        "USART_TX" | "USART_TXC" | "USART0_TX" if hw.sent => hw.tx_end,
                        _ => NEVER,
                    };
                    if t > self.now {
                        w = w.min(t)
                    }
                }
            }
        }
        w
    }
    pub(super) fn plan(&mut self) {
        self.wake = if self.ready().is_some() { 0.0 } else { self.event().min(self.end) }
    }
    /// Move to `to`, stopping at everything that happens on the way.
    pub(super) fn service(&mut self, to: f64) -> R<()> {
        loop {
            if self.now >= self.end {
                return Err(Stop::End);
            }
            self.sync()?;
            if let Some(s) = self.ready() {
                self.fire(s)?;
                if self.now >= to {
                    break;
                }
                continue;
            }
            self.hw.again = 0;
            let e = self.event();
            if e > to || e >= self.end {
                break;
            }
            self.now = self.now.max(e)
        }
        self.now = self.now.max(to);
        self.plan();
        if self.now >= self.end {
            Err(Stop::End)
        } else {
            Ok(())
        }
    }
    fn fire(&mut self, s: Src) -> R<()> {
        let mut left = None;
        let f = match s {
            Src::Pin(k) => {
                self.irq[k].hit = None;
                match self.irq[k].to {
                    To::Call(f) => f,
                    _ => return Ok(()),
                }
            }
            Src::Esp(k) => {
                self.hw.esp[k].hit = false;
                self.hw.esp[k].f.unwrap_or(0)
            }
            Src::Int(k) => {
                let i = &self.hw.ints[k];
                let (b, f) = (i.flag, i.f.unwrap_or(0));
                if i.keep {
                    left = Some((b, i.name))
                } else {
                    self.regs[b.0] &= !b.1
                }
                f
            }
        };
        let pic = self.chip.core == "pic";
        let ic = if pic { self.at("INTCON") } else { 0 };
        if pic {
            self.regs[ic] &= !0x80
        }
        self.busy = true;
        self.plan();
        let r = self.call(f, vec![]);
        self.busy = false;
        r?;
        if pic {
            self.regs[ic] |= 0x80
        }
        if self.chip.core == "avr" {
            self.masked = false
        }
        self.now += 50e-6 / self.mhz;
        if let Some((b, n)) = left {
            self.hw.again += 1;
            if self.hw.again > 50 && self.regs[b.0] & b.1 != 0 {
                self.note(format!("{n} {}", t("sigue en 1 al salir de la interrupción, así que se repite sin parar. Atiéndela o ponla en 0", "is still 1 when the interrupt ends, so it repeats forever. Serve it or set it to 0")))
            }
        }
        Ok(())
    }
    /// Nothing left to run but interrupts.
    pub(super) fn idle(&mut self) -> R<()> {
        loop {
            let d = (self.wake.min(self.end) - self.now).max(self.cost);
            self.steps += 1;
            self.advance(d)?
        }
    }
    pub(super) fn mask(&mut self, on: bool) -> R<()> {
        self.sync()?;
        self.masked = on;
        self.plan();
        Ok(())
    }
    /// Bring counters and flags up to the present.
    pub(super) fn sync(&mut self) -> R<()> {
        let now = self.now;
        for k in 0..self.hw.tims.len() {
            self.tim_sync(k)?
        }
        for k in 0..self.irq.len() {
            let (g, m) = (self.irq[k].pin, self.irq[k].mode);
            if m == 0 {
                if let To::Flag(b) = self.irq[k].to {
                    let low = self.volts(g, now) <= 0.5 * self.supply(now);
                    self.regs[b.0] = self.regs[b.0] & !b.1 | if low { b.1 } else { 0 }
                }
                continue;
            }
            while self.irq[k].next <= now {
                let e = self.irq[k].next;
                match self.irq[k].to {
                    To::Call(_) => {
                        let _ = self.irq[k].hit.get_or_insert(e);
                    }
                    To::Flag(b) => self.regs[b.0] |= b.1,
                }
                self.irq[k].next = self.edge(g, m, e + 2e-6, self.end).unwrap_or(NEVER)
            }
        }
        for h in &mut self.hw.esp {
            let d = h.due();
            if d <= now + 1e-12 {
                h.hit = h.f.is_some();
                if h.reload {
                    let per = h.alarm / h.hz;
                    let k = ((now - d) / per).max(0.0).floor() + 1.0;
                    h.t0 += k * per;
                    if h.left > 0 {
                        h.left -= k as i64;
                        if h.left <= 0 {
                            h.on = false
                        }
                    }
                } else {
                    h.on = false
                }
            }
        }
        if self.hw.adc_at <= now {
            self.adc_done()
        }
        let u = self.hw.ua;
        if u != usize::MAX {
            let rx = self.q.rx.get(self.rx).map_or(false, |x| x.0 <= now);
            let (free, done) = (now >= self.hw.tx_free, now >= self.hw.tx_end);
            if self.chip.core == "pic" {
                let on = |v: u32, b: u32, x: bool| if x { v | b } else { v & !b };
                let s = self.at("TXSTA");
                let tx = self.regs[s] & 0x20 != 0;
                self.regs[u] =
                    on(on(self.regs[u], 0x20, rx && self.reg("RCSTA") & 0x90 == 0x90), 0x10, free && tx);
                self.regs[s] = on(self.regs[s], 2, done)
            } else {
                let en = self.reg("UCSR0B") & 0x10 != 0;
                let mut v = self.regs[u] & 0x5f | ((rx && en) as u32) << 7 | (free as u32) << 5;
                if self.hw.sent && done {
                    v |= 0x40;
                    self.hw.sent = false
                }
                self.regs[u] = v
            }
        }
        Ok(())
    }
    // ---- timers ----
    fn tim_sync(&mut self, k: usize) -> R<()> {
        let t = &self.hw.tims[k];
        if t.hz <= 0.0 {
            return Ok(());
        }
        let n = t.ticks(self.now);
        if n <= t.n {
            return Ok(());
        }
        for e in 0..t.ev.len() {
            let mut from = self.hw.tims[k].n;
            loop {
                let t = &self.hw.tims[k];
                let ev = &t.ev[e];
                let Some(x) = t.next(ev, from).filter(|x| *x <= n) else { break };
                let (flag, out) = (ev.flag, ev.out);
                self.regs[flag.0] |= flag.1;
                match out {
                    Some((c, how)) if t.tone[c].is_none() && (how == 0 || t.lv[c] != (how == 2)) => {
                        self.tim_out(k, c, how, x)?
                    }
                    _ => break,
                }
                from = x
            }
        }
        let t = &mut self.hw.tims[k];
        t.n = n;
        self.regs[t.cnt] = t.value() as u32;
        Ok(())
    }
    /// A compare output changes at tick `x`. A fast square wave becomes one `Tone` instead of thousands of edges.
    fn tim_out(&mut self, k: usize, c: usize, how: u8, x: u64) -> R<()> {
        let t = &mut self.hw.tims[k];
        let on = match how {
            0 => !t.lv[c],
            h => h == 2,
        };
        t.lv[c] = on;
        let (at, g, f) = (t.time(x), t.pins[c], t.hz / (2 * t.per) as f64);
        let mut d = if on { Drive::High } else { Drive::Low };
        if how == 0 && on && f > 500.0 && x >= t.lap {
            t.tone[c] = Some(x);
            d = Drive::Tone(f, 0.0)
        }
        if self.mode[g as usize] != 1 {
            return Ok(());
        }
        let now = std::mem::replace(&mut self.now, at);
        let r = self.put(g, d);
        self.now = now;
        r
    }
    /// Read a timer's registers again. The count goes on from where it was, or from `load`.
    pub(super) fn tim_set(&mut self, k: usize, load: Option<u32>) -> R<()> {
        self.tim_sync(k)?;
        let pic = self.chip.core == "pic";
        let clk = self.mhz * 1e6;
        let (r, flag, bits, wide, icr) = {
            let t = &self.hw.tims[k];
            (t.r, t.flag, t.bits, t.wide, self.regs.get(t.icr).copied().unwrap_or(0))
        };
        let p18 = regs::p18(self.chip);
        let v = r.map(|i| self.regs.get(i).copied().unwrap_or(0));
        let (a, b) = (v[0], v[1]);
        let mut ext = false;
        // top: last count of a lap; max: where it would wrap if the count is already past top; com: what each output does
        let (hz, top, max, dual, pwm, over, com, post) = if pic {
            let q = clk / 4.0;
            match k {
                0 if p18 => {
                    ext = a & 0x20 != 0;
                    let max = if a & 0x40 != 0 { 255 } else { 65535 };
                    let div = if a & 8 != 0 { 1.0 } else { (2 << (a & 7)) as f64 };
                    (
                        if ext || a & 0x80 == 0 { 0.0 } else { q / div },
                        max,
                        max,
                        false,
                        false,
                        true,
                        [0; CH],
                        1,
                    )
                }
                0 => {
                    ext = a & 0x20 != 0;
                    (
                        if ext { 0.0 } else { q / if a & 8 != 0 { 1.0 } else { (2 << (a & 7)) as f64 } },
                        255,
                        255,
                        false,
                        false,
                        true,
                        [0; CH],
                        1,
                    )
                }
                1 => {
                    ext = a & 3 == 3;
                    (
                        if a & 3 != 1 { 0.0 } else { q / (1 << (a >> 4 & 3)) as f64 },
                        65535,
                        65535,
                        false,
                        false,
                        true,
                        [0; CH],
                        1,
                    )
                }
                _ => (
                    if a & 4 == 0 { 0.0 } else { q / [1.0, 4.0, 16.0, 16.0][(a & 3) as usize] },
                    b,
                    255,
                    false,
                    false,
                    true,
                    [0; CH],
                    (a >> 3 & 15) as u64 + 1,
                ),
            }
        } else if regs::tiny(self.chip) && k == 1 {
            let cs = a & 15;
            let (pa, pb) = (a & 0x40 != 0, b & 0x40 != 0);
            let top = if pa || pb || a & 0x80 != 0 { self.reg("OCR1C") } else { 255 };
            (
                if cs == 0 { 0.0 } else { clk / (1u32 << (cs - 1)) as f64 },
                top,
                255,
                false,
                pa || pb,
                pa || pb || top == 255,
                [a >> 4 & 3, b >> 4 & 3, 0],
                1,
            )
        } else {
            // the ATmega32 packs mode, output and clock in one register: spread them as in the others
            let (a, b) = if regs::m32(self.chip) && !wide {
                ((a >> 4 & 3) << 6 | (a >> 3 & 1) << 1 | a >> 6 & 1, a & 7)
            } else {
                (a, b)
            };
            let cs = (b & 7) as usize;
            ext = k != 2 && cs > 5;
            let div = if k == 2 {
                [0.0, 1.0, 8.0, 32.0, 64.0, 128.0, 256.0, 1024.0]
            } else {
                [0.0, 1.0, 8.0, 64.0, 256.0, 1024.0, 0.0, 0.0]
            }[cs];
            let hz = if div > 0.0 { clk / div } else { 0.0 };
            let max = if wide { 65535 } else { 255 };
            let w = if wide { a & 3 | (b >> 3 & 3) << 2 } else { (a & 3) | (b >> 3 & 1) << 2 };
            let oa = v[2];
            let (top, kind) = if wide {
                let ic = icr;
                match w {
                    1 => (255, 3),
                    2 => (511, 3),
                    3 => (1023, 3),
                    4 => (oa, 1),
                    5 => (255, 2),
                    6 => (511, 2),
                    7 => (1023, 2),
                    8 | 10 => (ic, 3),
                    9 | 11 => (oa, 3),
                    12 => (ic, 1),
                    14 => (ic, 2),
                    15 => (oa, 2),
                    _ => (max, 0),
                }
            } else {
                match w {
                    1 => (255, 3),
                    2 => (oa, 1),
                    3 => (255, 2),
                    5 => (oa, 3),
                    7 => (oa, 2),
                    _ => (max, 0),
                }
            };
            let by_a = if wide { matches!(w, 9 | 11 | 15) } else { w == 5 || w == 7 };
            let mut com = [a >> 6 & 3, a >> 4 & 3, if wide { a >> 2 & 3 } else { 0 }];
            if kind > 1 {
                if com[0] == 1 && !by_a {
                    com[0] = 0
                }
                for c in &mut com[1..] {
                    if *c == 1 {
                        *c = 0
                    }
                }
            }
            (hz, top, max, kind == 3, kind > 1, kind != 1 || top == max, com, 1)
        };
        if ext && (!pic || k == 1 || self.reg("INTCON") & 0x20 != 0) {
            self.note(t("El temporizador quedó contando pulsos externos, y eso no se simula: elige el reloj interno", "The timer is set to count outside pulses, which is not simulated: choose the internal clock").into())
        }
        let cmp = [v[2] as u64, v[3] as u64, v[4] as u64];
        let cap = if wide && bits[3] != 0 { icr as u64 } else { u64::MAX };
        let (top, max) = (top as u64, max as u64);
        let per = if dual { (2 * top).max(1) } else { top + 1 };
        let now = self.now;
        let t = &mut self.hw.tims[k];
        t.laps = if pic && load.is_some() { 0 } else { t.laps + t.wraps(t.n) };
        for c in 0..CH {
            if let Some(s) = t.tone[c].take() {
                t.lv[c] = (t.n - s) / t.per % 2 == 0
            }
        }
        let down = t.dual && t.phase() > t.top && load.is_none();
        let cnt = load.map_or(t.value(), |x| x as u64);
        t.t0 = if hz != t.hz || pic && load.is_some() {
            now
        } else if hz > 0.0 {
            t.time(t.n)
        } else {
            now
        };
        t.n = 0;
        t.hz = hz;
        t.top = top;
        t.per = per;
        t.dual = dual;
        t.post = post;
        t.p0 = if !dual {
            cnt
        } else if down && cnt < top {
            2 * top - cnt
        } else {
            cnt.min(top)
        };
        t.lap =
            if !dual && cnt > top { (max + 1).saturating_sub(cnt).max(1) } else { per - t.p0.min(per - 1) };
        self.regs[t.cnt] = cnt as u32;
        t.ev.clear();
        if over || cnt > top {
            t.ev.push(Ev { at: 0, flag: (flag, bits[0]), out: None })
        }
        if cap == top {
            t.ev.push(Ev { at: top + 1, flag: (flag, bits[3]), out: None })
        }
        for c in 0..CH {
            if bits[FLAG[c]] == 0 {
                continue;
            }
            let x = cmp[c];
            let act = |c: usize| match com[c] {
                1 => Some((c, 0)),
                2 if !pwm => Some((c, 1)),
                3 if !pwm => Some((c, 2)),
                _ => None,
            };
            let flag = (flag, bits[FLAG[c]]);
            if dual && x > top {
                continue;
            }
            t.ev.push(Ev { at: x + 1, flag, out: act(c) });
            if dual && x > 0 && x < top {
                t.ev.push(Ev { at: 2 * top + 1 - x, flag, out: None })
            }
        }
        for c in 0..CH {
            if bits[FLAG[c]] == 0 {
                continue;
            }
            let t = &self.hw.tims[k];
            let g = t.pins[c];
            let q = g as usize;
            let id = (k * CH + c + 1) as u8;
            if com[c] == 0 {
                if self.own[q] == id {
                    self.own[q] = 0;
                    if self.mode[q] == 1 {
                        let v = self.lvl[q];
                        self.drive(g, v)?
                    }
                }
                continue;
            }
            if self.own[q] != 0 && self.own[q] < id && self.own[q] != id {
                continue;
            }
            self.own[q] = id;
            let d = if pwm && com[c] > 1 && hz > 0.0 {
                let (x, top) = (cmp[c].min(top) as f64, top as f64);
                let d = if dual {
                    if top > 0.0 {
                        x / top
                    } else {
                        0.0
                    }
                } else if regs::tiny(self.chip) && k == 1 {
                    if x >= top {
                        1.0
                    } else {
                        x / (top + 1.0)
                    }
                } else {
                    (x + 1.0) / (top + 1.0)
                };
                let d = if com[c] == 3 { 1.0 - d } else { d };
                if d <= 0.0 {
                    Drive::Low
                } else if d >= 1.0 {
                    Drive::High
                } else {
                    Drive::Pwm(d, hz / per as f64)
                }
            } else if t.lv[c] {
                Drive::High
            } else {
                Drive::Low
            };
            if self.mode[q] == 1 {
                self.put(g, d)?
            }
        }
        Ok(())
    }
    /// Timer channel wired to a pin: (timer, channel).
    fn channel(&self, g: u16) -> Option<(usize, usize)> {
        if self.chip.core != "avr" {
            return None;
        }
        self.hw.tims.iter().enumerate().rev().find_map(|(k, t)| {
            t.pins
                .iter()
                .position(|p| *p == g)
                .map(|c| (k, c))
                // pins two timers share go to the other one, as in the Arduino core
                .filter(|x| !(regs::tiny(self.chip) && *x == (1, 0) || regs::big(self.chip) && *x == (1, 2)))
        })
    }
    fn com(&self, k: usize, c: usize) -> (usize, u32) {
        let r = self.hw.tims[k].r;
        if regs::tiny(self.chip) && k == 1 {
            (r[c], 4)
        } else if regs::m32(self.chip) && k != 1 {
            (r[0], 4)
        } else {
            (r[0], 6 - 2 * c as u32)
        }
    }
    /// Take a pin back from its timer, as digitalWrite does.
    pub(super) fn free(&mut self, g: u16) -> R<()> {
        let o = self.own[g as usize] as usize;
        if o == 0 {
            return Ok(());
        }
        let (k, c) = ((o - 1) / CH, (o - 1) % CH);
        let (r, s) = self.com(k, c);
        self.regs[r] &= !(3 << s);
        self.tim_set(k, None)?;
        self.plan();
        Ok(())
    }
    /// analogWrite on an AVR: the timer the pin belongs to, set up however the program left it.
    pub(super) fn oc_write(&mut self, g: u16, v: i64) -> R<bool> {
        let Some((k, c)) = self.channel(g).filter(|x| self.hw.tims[x.0].hz > 0.0) else { return Ok(false) };
        if v <= 0 || v >= 255 {
            self.free(g)?;
            self.set_mode(g, 1)?;
            self.wr(g, v > 0)?;
            return Ok(true);
        }
        let (r, s) = self.com(k, c);
        self.regs[r] |= 2 << s;
        if regs::tiny(self.chip) && k == 1 {
            self.regs[r] |= 0x40
        }
        let o = self.hw.tims[k].r[2 + c];
        self.regs[o] = v as u32;
        self.mode[g as usize] = 1;
        self.tim_set(k, None)?;
        self.plan();
        Ok(true)
    }
    /// The pin became an output while a timer owns it.
    pub(super) fn oc_show(&mut self, g: u16) -> R<()> {
        let k = (self.own[g as usize] as usize - 1) / CH;
        self.tim_set(k, None)?;
        self.plan();
        Ok(())
    }
    pub(super) fn oc_level(&self, g: u16) -> bool {
        let o = self.own[g as usize] as usize - 1;
        let t = &self.hw.tims[o / CH];
        match t.tone[o % CH] {
            Some(s) => (t.ticks(self.now).max(s) - s) / t.per % 2 == 0,
            None => t.lv[o % CH],
        }
    }
    // ---- pin edges ----
    pub(super) fn irq_on(&mut self, g: u16, f: usize, mode: i64) -> R<()> {
        self.sync()?;
        self.irq_off(g);
        let next = self.edge(g, mode, self.now, self.end).unwrap_or(NEVER);
        self.irq.push(Irq { pin: g, mode, to: To::Call(f), next, hit: None });
        self.plan();
        Ok(())
    }
    pub(super) fn irq_off(&mut self, g: u16) {
        self.irq.retain(|q| q.pin != g || matches!(q.to, To::Flag(_)));
        self.plan()
    }
    /// Watch the pins the registers ask for. `int`: the program looks at INTF of a PIC, so RB0 counts even without INTE.
    pub(super) fn edges_set(&mut self, int: bool) {
        let mut want: Vec<(u16, i64, Bit)> = vec![];
        if self.chip.core == "pic" {
            let i = self.at("INTCON");
            let seen = self.irq.iter().any(|q| q.pin == 8);
            if int || seen || self.regs[i] & 0x10 != 0 {
                want.push((8, if self.popt() & 0x40 != 0 { 3 } else { 2 }, (i, 2)))
            }
            if self.regs[i] & 8 != 0 {
                for g in 12..16 {
                    want.push((g, 1, (i, 1)))
                }
            }
        } else {
            let small = regs::tiny(self.chip);
            let big = regs::big(self.chip);
            let (en, isc) = if big {
                (self.reg("EIMSK"), self.reg("EICRB") << 8 | self.reg("EICRA"))
            } else if regs::m32(self.chip) {
                // INT2 only knows edges: 0 falling, 1 rising
                let two = 2 | self.reg("MCUCSR") >> 6 & 1;
                let g = self.reg("GICR");
                (g >> 6 & 3 | (g >> 5 & 1) << 2, self.reg("MCUCR") & 15 | two << 4)
            } else if small {
                (self.reg("GIMSK") >> 6, self.reg("MCUCR"))
            } else {
                (self.reg("EIMSK"), self.reg("EICRA"))
            };
            let outs = [(0, 21u16), (1, 20), (2, 19), (3, 18), (4, 2), (5, 3), (6, 71), (7, 72)];
            let old = regs::m32(self.chip);
            for (n, g) in if big {
                &outs[..]
            } else if small {
                &[(0, 2)][..]
            } else if old {
                &[(0, 10), (1, 11), (2, 2)][..]
            } else {
                &[(0, 2), (1, 3)][..]
            } {
                let m = (isc >> (2 * n) & 3) as i64;
                // INT2 always has an edge chosen, so only its own switch turns it on
                if en >> n & 1 != 0 || m != 0 && !(old && *n == 2) {
                    let flag = if small {
                        (self.at("GIFR"), 64)
                    } else if old {
                        (self.at("GIFR"), [64, 128, 32][*n as usize])
                    } else {
                        (self.at("EIFR"), 1 << n)
                    };
                    want.push((*g, m, flag))
                }
            }
            for (k, l, m) in
                [(0, 'B', if small { "PCMSK" } else { "PCMSK0" }), (1, 'C', "PCMSK1"), (2, 'D', "PCMSK2")]
            {
                let v = self.reg(m);
                if v == 0 {
                    continue;
                }
                let own = self.chip.ports.iter().find(|p| p.0 == l).map(|p| p.1);
                let bits = match k {
                    1 if big => Some([0, 15, 14, 80, 81, 82, 83, 84]),
                    2 if big => Some(std::array::from_fn(|i| 62 + i as i32)),
                    _ => own,
                };
                if let Some(p) = bits {
                    for i in 0..8 {
                        if v >> i & 1 == 1 && p[i] >= 0 {
                            want.push((
                                p[i] as u16,
                                1,
                                if small { (self.at("GIFR"), 32) } else { (self.at("PCIFR"), 1 << k) },
                            ))
                        }
                    }
                }
            }
        }
        self.irq.retain(|q| match q.to {
            To::Call(_) => true,
            To::Flag(b) => want.contains(&(q.pin, q.mode, b)),
        });
        for (pin, mode, b) in want {
            if self.irq.iter().any(|q| q.pin == pin && matches!(q.to, To::Flag(x) if x == b)) {
                continue;
            }
            self.out.reads += 1;
            let next =
                if mode == 0 { NEVER } else { self.edge(pin, mode, self.now, self.end).unwrap_or(NEVER) };
            self.irq.push(Irq { pin, mode, to: To::Flag(b), next, hit: None })
        }
    }
    /// An interrupt was turned on but the program has nothing to run for it.
    pub(super) fn no_vector(&mut self, r: usize, new: u32) {
        if self.chip.core != "avr" || new == 0 {
            return;
        }
        if let Some(i) = self.hw.ints.iter().find(|i| i.on.0 == r && i.on.1 & new != 0 && i.f.is_none()) {
            let n = i.name;
            self.note(format!(
                "{} ISR({n}_vect); {}",
                t("Activaste una interrupción y falta", "An interrupt is on but there is no"),
                t("el chip real se reiniciaría", "the real chip would restart")
            ))
        }
    }
    // ---- ADC ----
    pub(super) fn adc_ctl(&mut self, old: u32, v: u32) -> R<()> {
        let i = self.hw.adcsra;
        self.regs[i] = v & !0x10 | if v & 0x10 != 0 { 0 } else { old & 0x10 };
        if v & 0x80 == 0 {
            self.regs[i] &= !0x40;
            self.hw.adc_at = NEVER;
            return Ok(());
        }
        if v & 0x40 == 0 {
            if self.hw.adc_at < NEVER {
                self.regs[i] |= 0x40
            }
            return Ok(());
        }
        if v & 0x20 != 0 && self.reg("ADCSRB") & 7 != 0 {
            self.note(
                t(
                    "El ADC solo se dispara solo en modo libre (ADTS = 0) en el simulador",
                    "In the simulator the ADC only triggers itself in free-running mode (ADTS = 0)",
                )
                .into(),
            )
        }
        if self.hw.adc_at < NEVER {
            return Ok(());
        }
        let d = self.adc_time();
        if v & 8 != 0 {
            self.hw.adc_at = self.now + d;
            Ok(())
        } else {
            self.advance(d)?;
            self.adc_done();
            Ok(())
        }
    }
    fn adc_time(&self) -> f64 {
        13e-6 * (1 << (self.regs[self.hw.adcsra] & 7).max(1)) as f64 / self.mhz
    }
    fn adc_take(&mut self) {
        let m = self.reg("ADMUX");
        let ch = if regs::big(self.chip) { m & 7 | self.reg("ADCSRB") & 8 } else { m & 15 };
        let g = self.chip.adc_map.get(&(ch as i64)).copied();
        let v = g.map_or(0, |g| self.adc(g, 10)) as u32;
        let i = self.hw.adc;
        self.regs[i] = if m & 0x20 != 0 { v << 6 } else { v }
    }
    fn adc_done(&mut self) {
        self.adc_take();
        let i = self.hw.adcsra;
        let free = self.regs[i] & 0x20 != 0;
        self.regs[i] |= 0x10;
        if !free {
            self.regs[i] &= !0x40
        }
        self.hw.adc_at = if free && self.regs[i] & 8 != 0 { self.now + self.adc_time() } else { NEVER }
    }
    /// Free-running without its interrupt: every look at ADC finds a fresh conversion.
    pub(super) fn adc_live(&mut self) {
        if self.regs[self.hw.adcsra] & 0xE8 == 0xE0 {
            self.adc_take()
        }
    }
    // ---- serial port ----
    pub(super) fn uart_put(&mut self, c: u8) {
        let pic = self.chip.core == "pic";
        let clk = self.mhz * 1e6;
        let (on, dt) = if pic {
            let s = self.reg("TXSTA");
            (
                s & 0x20 != 0 && self.reg("RCSTA") & 0x80 != 0,
                if s & 4 != 0 { 160.0 } else { 640.0 } * (self.reg("SPBRG") + 1) as f64 / clk,
            )
        } else {
            (
                self.reg("UCSR0B") & 8 != 0,
                if self.reg("UCSR0A") & 2 != 0 { 80.0 } else { 160.0 } * (self.reg("UBRR0") + 1) as f64 / clk,
            )
        };
        if !on {
            return self.note(
                if pic {
                    t("TXREG no transmite: faltan TXEN y SPEN", "TXREG does not send: TXEN and SPEN are off")
                } else {
                    t(
                        "UDR0 no transmite: falta TXEN0 en UCSR0B",
                        "UDR0 does not send: TXEN0 is off in UCSR0B",
                    )
                }
                .into(),
            );
        }
        if self.now < self.hw.tx_free {
            return self.note(t("Se perdió un carácter: espera a que el transmisor esté libre (UDRE0 o TXIF) antes de escribir otro", "A character was lost: wait for the transmitter to be free (UDRE0 or TXIF) before writing the next").into());
        }
        let s = self.now.max(self.hw.tx_end);
        self.hw.tx_free = s;
        self.hw.tx_end = s + dt;
        self.hw.sent = true;
        self.say(&(c as char).to_string())
    }
    pub(super) fn uart_get(&mut self) {
        let on = if self.chip.core == "pic" {
            self.reg("RCSTA") & 0x90 == 0x90
        } else {
            self.reg("UCSR0B") & 0x10 != 0
        };
        if let Some(c) = self.q.rx.get(self.rx).filter(|x| on && x.0 <= self.now) {
            self.rx += 1;
            let i = self.at(if self.chip.core == "pic" { "RCREG" } else { "UDR0" });
            self.regs[i] = c.1 as u32;
            self.plan()
        }
    }
    // ---- ESP32 timers ----
    pub(super) fn esp_timer(&mut self, b: B, a: &[Val]) -> R<Val> {
        self.tick(1e-6)?;
        self.sync()?;
        let now = self.now;
        let n = |i: usize| a.get(i).map_or(0, int);
        if b == B::timerBegin {
            let hz = if a.len() > 1 { 80e6 / n(1).clamp(1, 65536) as f64 } else { num(&a[0]) };
            if !(hz >= 1.0 && hz <= 80e6) {
                return self.err(t(
                    "timerBegin necesita una frecuencia entre 1 Hz y 80 MHz",
                    "timerBegin needs a frequency from 1 Hz to 80 MHz",
                ));
            }
            let most = if self.chip.id == "esp32c3" { 2 } else { 4 };
            if self.hw.esp.len() >= most {
                return self.err(format!(
                    "{} {most} {}",
                    t("Este chip solo tiene", "This chip only has"),
                    t("temporizadores", "timers")
                ));
            }
            self.hw.esp.push(Esp {
                hz,
                t0: now,
                held: 0.0,
                alarm: 0.0,
                reload: false,
                left: 0,
                on: false,
                run: true,
                f: None,
                hit: false,
            });
            return Ok(Val::I(self.hw.esp.len() as i64));
        }
        let k = n(0) - 1;
        if k < 0 || k as usize >= self.hw.esp.len() {
            return self.err(t(
                "Ese temporizador no existe: llama primero a timerBegin()",
                "That timer does not exist: call timerBegin() first",
            ));
        }
        let h = &mut self.hw.esp[k as usize];
        let c = h.count(now);
        let put = |h: &mut Esp, c: f64| {
            h.held = c;
            h.t0 = now - c / h.hz
        };
        let mut r = 0;
        match b {
            B::timerAttachInterrupt => {
                let Val::P(q) = a[1] else {
                    return self.err(t(
                        "timerAttachInterrupt necesita el nombre de una función",
                        "timerAttachInterrupt needs the name of a function",
                    ));
                };
                h.f = q.checked_sub(1)
            }
            B::timerDetachInterrupt => h.f = None,
            B::timerAlarm | B::timerAlarmWrite => {
                h.alarm = (n(1).max(1)) as f64;
                h.reload = n(2) != 0;
                h.left = n(3);
                if b == B::timerAlarm {
                    h.on = true
                }
            }
            B::timerAlarmEnable => h.on = h.alarm > 0.0,
            B::timerAlarmDisable => h.on = false,
            B::timerStop => {
                h.held = c;
                h.run = false
            }
            B::timerStart => {
                if !h.run {
                    put(h, c);
                    h.run = true
                }
            }
            B::timerRestart => put(h, 0.0),
            B::timerWrite => put(h, n(1) as f64),
            B::timerEnd => {
                h.on = false;
                h.run = false;
                h.f = None
            }
            B::timerReadMicros => r = (c / h.hz * 1e6 + 1e-6) as i64,
            B::timerReadMillis => r = (c / h.hz * 1e3 + 1e-6) as i64,
            _ => r = c as i64,
        }
        // an alarm set behind the count goes off at once
        let h = &mut self.hw.esp[k as usize];
        if h.on && h.run && h.due() < now {
            h.t0 = now - h.alarm / h.hz
        }
        self.plan();
        Ok(Val::I(r))
    }
}
