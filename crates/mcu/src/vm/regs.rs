//! Registers by name: which ones each chip has, their bits, and what reading or writing them does.
use super::*;
/// ATmega328P. A 16-bit register is one entry; its H and L halves are found from it.
const MEGA: &[&str] = &[
    "ADMUX", "ADCSRA", "ADCSRB", "ADC", "DIDR0", "DIDR1", "TCCR0A", "TCCR0B", "OCR0A", "OCR0B", "TCNT0",
    "TIMSK0", "TIFR0", "TCCR1A", "TCCR1B", "TCCR1C", "OCR1A", "OCR1B", "ICR1", "TCNT1", "TIMSK1", "TIFR1",
    "TCCR2A", "TCCR2B", "OCR2A", "OCR2B", "TCNT2", "TIMSK2", "TIFR2", "GTCCR", "ASSR", "EICRA", "EIMSK",
    "EIFR", "PCICR", "PCIFR", "PCMSK0", "PCMSK1", "PCMSK2", "UBRR0", "UCSR0A", "UCSR0B", "UCSR0C", "UDR0",
    "MCUCR", "MCUSR", "SREG", "SPCR", "SPSR", "SPDR", "TWBR", "TWSR", "TWAR", "TWDR", "TWCR", "ACSR",
    "WDTCSR", "SMCR", "PRR", "CLKPR",
];
const TINY: &[&str] = &[
    "ADMUX", "ADCSRA", "ADCSRB", "ADC", "DIDR0", "TCCR0A", "TCCR0B", "OCR0A", "OCR0B", "TCNT0", "TCCR1",
    "GTCCR", "OCR1A", "OCR1B", "OCR1C", "TCNT1", "TIMSK", "TIFR", "GIMSK", "GIFR", "PCMSK", "MCUCR", "MCUSR",
    "SREG", "USICR", "USISR", "USIDR", "PLLCSR", "ACSR", "WDTCR", "PRR", "CLKPR",
];
const PIC: &[&str] = &[
    "ADCON0",
    "ADCON1",
    "ADRES",
    "CCPR1",
    "CCP1CON",
    "CCPR2",
    "CCP2CON",
    "PR2",
    "T2CON",
    "INTCON",
    "OPTION_REG",
    "PIE1",
    "PIR1",
    "T1CON",
    "TMR0",
    "TMR1",
    "TMR2",
    "RCSTA",
    "TXSTA",
    "SPBRG",
    "TXREG",
    "RCREG",
    "CMCON",
    "CVRCON",
    "PIR2",
    "PIE2",
];
/// STM32F103 blocks: address of the first one, how many, fields in order. A register is 100 + block * 16 + field.
const STM: &[(objs::Class, i64, i64, &[&str])] = &[
    (objs::GPIO, 0x4001_0800, 3, &["CRL", "CRH", "IDR", "ODR", "BSRR", "BRR", "LCKR"]),
    (
        objs::RCC,
        0x4002_1000,
        1,
        &["CR", "CFGR", "CIR", "APB2RSTR", "APB1RSTR", "AHBENR", "APB2ENR", "APB1ENR", "BDCR", "CSR"],
    ),
    (objs::FLASH, 0x4002_2000, 1, &["ACR", "KEYR", "OPTKEYR", "SR", "CR", "AR"]),
];
const RCC: usize = 3 * 16;
const APB2ENR: usize = RCC + 6;
const PIC_BITS: &[(&str, &str, u8, u8)] = &[
    ("ADCON0", "GO", 2, 1),
    ("ADCON0", "GO_nDONE", 2, 1),
    ("ADCON0", "GO_DONE", 2, 1),
    ("ADCON0", "nDONE", 2, 1),
    ("ADCON0", "ADON", 0, 1),
    ("ADCON0", "CHS", 3, 3),
    ("ADCON0", "CHS0", 3, 1),
    ("ADCON0", "CHS1", 4, 1),
    ("ADCON0", "CHS2", 5, 1),
    ("ADCON1", "ADFM", 7, 1),
    ("ADCON1", "PCFG", 0, 4),
    ("T2CON", "TMR2ON", 2, 1),
    ("T2CON", "T2CKPS", 0, 2),
    ("T2CON", "T2CKPS0", 0, 1),
    ("T2CON", "T2CKPS1", 1, 1),
    ("CCP1CON", "CCP1M", 0, 4),
    ("CCP1CON", "DC1B", 4, 2),
    ("CCP2CON", "CCP2M", 0, 4),
    ("CCP2CON", "DC2B", 4, 2),
    ("INTCON", "GIE", 7, 1),
    ("INTCON", "PEIE", 6, 1),
    ("INTCON", "INTE", 4, 1),
    ("INTCON", "INTF", 1, 1),
    ("INTCON", "TMR0IE", 5, 1),
    ("INTCON", "TMR0IF", 2, 1),
    ("INTCON", "RBIE", 3, 1),
    ("INTCON", "RBIF", 0, 1),
    ("INTCON", "T0IE", 5, 1),
    ("INTCON", "T0IF", 2, 1),
    ("OPTION_REG", "nRBPU", 7, 1),
    ("OPTION_REG", "INTEDG", 6, 1),
    ("OPTION_REG", "T0CS", 5, 1),
    ("OPTION_REG", "T0SE", 4, 1),
    ("OPTION_REG", "PSA", 3, 1),
    ("OPTION_REG", "PS", 0, 3),
    ("OPTION_REG", "PS0", 0, 1),
    ("OPTION_REG", "PS1", 1, 1),
    ("OPTION_REG", "PS2", 2, 1),
    ("T1CON", "TMR1ON", 0, 1),
    ("T1CON", "TMR1CS", 1, 1),
    ("T1CON", "nT1SYNC", 2, 1),
    ("T1CON", "T1OSCEN", 3, 1),
    ("T1CON", "T1CKPS", 4, 2),
    ("T1CON", "T1CKPS0", 4, 1),
    ("T1CON", "T1CKPS1", 5, 1),
    ("T2CON", "TOUTPS", 3, 4),
    ("T2CON", "TOUTPS0", 3, 1),
    ("T2CON", "TOUTPS1", 4, 1),
    ("T2CON", "TOUTPS2", 5, 1),
    ("T2CON", "TOUTPS3", 6, 1),
    ("PIE1", "TMR1IE", 0, 1),
    ("PIE1", "TMR2IE", 1, 1),
    ("PIE1", "CCP1IE", 2, 1),
    ("PIE1", "SSPIE", 3, 1),
    ("PIE1", "TXIE", 4, 1),
    ("PIE1", "RCIE", 5, 1),
    ("PIE1", "ADIE", 6, 1),
    ("PIR1", "TMR1IF", 0, 1),
    ("PIR1", "TMR2IF", 1, 1),
    ("PIR1", "CCP1IF", 2, 1),
    ("PIR1", "SSPIF", 3, 1),
    ("PIR1", "TXIF", 4, 1),
    ("PIR1", "RCIF", 5, 1),
    ("PIR1", "ADIF", 6, 1),
    ("TXSTA", "TX9", 6, 1),
    ("TXSTA", "TXEN", 5, 1),
    ("TXSTA", "SYNC", 4, 1),
    ("TXSTA", "BRGH", 2, 1),
    ("TXSTA", "TRMT", 1, 1),
    ("RCSTA", "SPEN", 7, 1),
    ("RCSTA", "RX9", 6, 1),
    ("RCSTA", "SREN", 5, 1),
    ("RCSTA", "CREN", 4, 1),
    ("RCSTA", "FERR", 2, 1),
    ("RCSTA", "OERR", 1, 1),
];
/// Bit numbers a program may use, as name=bit.
const AVR_BITS: &str = "ADEN=7 ADSC=6 ADATE=5 ADIF=4 ADIE=3 ADPS2=2 ADPS1=1 ADPS0=0 ADTS2=2 ADTS1=1 ADTS0=0 ADLAR=5 MUX3=3 MUX2=2 MUX1=1 MUX0=0 COM0A1=7 COM0A0=6 COM0B1=5 COM0B0=4 WGM00=0 WGM01=1 WGM02=3 CS00=0 CS01=1 CS02=2 SREG_I=7 ISC00=0 ISC01=1 PCIF=5";
const MEGA_BITS: &str = "REFS1=7 REFS0=6 COM1A1=7 COM1A0=6 COM1B1=5 COM1B0=4 WGM10=0 WGM11=1 WGM12=3 WGM13=4 ICNC1=7 ICES1=6 CS10=0 CS11=1 CS12=2 COM2A1=7 COM2A0=6 COM2B1=5 COM2B0=4 WGM20=0 WGM21=1 WGM22=3 CS20=0 CS21=1 CS22=2 TOIE0=0 OCIE0A=1 OCIE0B=2 TOIE1=0 OCIE1A=1 OCIE1B=2 ICIE1=5 TOIE2=0 OCIE2A=1 OCIE2B=2 TOV0=0 OCF0A=1 OCF0B=2 TOV1=0 OCF1A=1 OCF1B=2 ICF1=5 TOV2=0 OCF2A=1 OCF2B=2 INT0=0 INT1=1 INTF0=0 INTF1=1 ISC10=2 ISC11=3 PCIE0=0 PCIE1=1 PCIE2=2 PCIF0=0 PCIF1=1 PCIF2=2 PCINT0=0 PCINT1=1 PCINT2=2 PCINT3=3 PCINT4=4 PCINT5=5 PCINT6=6 PCINT7=7 PCINT8=0 PCINT9=1 PCINT10=2 PCINT11=3 PCINT12=4 PCINT13=5 PCINT14=6 PCINT16=0 PCINT17=1 PCINT18=2 PCINT19=3 PCINT20=4 PCINT21=5 PCINT22=6 PCINT23=7 RXCIE0=7 TXCIE0=6 UDRIE0=5 RXEN0=4 TXEN0=3 UCSZ02=2 RXC0=7 TXC0=6 UDRE0=5 FE0=4 DOR0=3 UPE0=2 U2X0=1 UPM01=5 UPM00=4 USBS0=3 UCSZ01=2 UCSZ00=1";
const TINY_BITS: &str = "REFS1=7 REFS0=6 REFS2=4 CTC1=7 PWM1A=6 COM1A1=5 COM1A0=4 CS13=3 CS12=2 CS11=1 CS10=0 TSM=7 PWM1B=6 COM1B1=5 COM1B0=4 FOC1B=3 FOC1A=2 PSR1=1 PSR0=0 OCIE1A=6 OCIE1B=5 OCIE0A=4 OCIE0B=3 TOIE1=2 TOIE0=1 OCF1A=6 OCF1B=5 OCF0A=4 OCF0B=3 TOV1=2 TOV0=1 INT0=6 PCIE=5 INTF0=6 PCINT0=0 PCINT1=1 PCINT2=2 PCINT3=3 PCINT4=4 PCINT5=5";
pub(super) fn tiny(c: &Chip) -> bool {
    c.id == "attiny85"
}
pub(super) fn mem_regs(c: &Chip) -> &'static [&'static str] {
    match c.core {
        "avr" if tiny(c) => TINY,
        "avr" => MEGA,
        "pic" => PIC,
        _ => &[],
    }
}
pub(super) fn count(c: &Chip) -> usize {
    if c.core == "stm32" {
        5 * 16
    } else {
        mem_regs(c).len()
    }
}
fn wide(c: &Chip, n: &str) -> bool {
    match n {
        "ADC" | "ADRES" | "TMR1" | "CCPR1" | "CCPR2" | "UBRR0" | "ICR1" => true,
        "OCR1A" | "OCR1B" | "TCNT1" => !tiny(c),
        _ => false,
    }
}
pub fn core_macro(c: &Chip) -> &'static str {
    match c.core {
        "avr" => "__AVR__",
        "esp32" => "ESP32",
        "esp8266" => "ESP8266",
        "stm32" => "ARDUINO_ARCH_STM32",
        "rp2040" => "ARDUINO_ARCH_RP2040",
        _ => "__XC8",
    }
}
pub fn reg_consts(c: &Chip) -> Vec<(String, i64)> {
    let list = |s: &str| {
        s.split_whitespace()
            .filter_map(|x| x.split_once('='))
            .map(|(n, v)| (n.to_string(), v.parse().unwrap()))
            .collect::<Vec<_>>()
    };
    match c.core {
        "avr" => {
            let mut v = list(AVR_BITS);
            v.extend(list(if tiny(c) { TINY_BITS } else { MEGA_BITS }));
            v
        }
        "stm32" => {
            let mut v = vec![];
            for (n, b) in [
                ("CR_HSION", 0),
                ("CR_HSIRDY", 1),
                ("CR_HSEON", 16),
                ("CR_HSERDY", 17),
                ("CR_PLLON", 24),
                ("CR_PLLRDY", 25),
                ("CFGR_SW_HSE", 0),
                ("CFGR_SW_PLL", 1),
                ("CFGR_SWS_HSE", 2),
                ("CFGR_SWS_PLL", 3),
                ("APB2ENR_AFIOEN", 0),
                ("APB2ENR_IOPAEN", 2),
                ("APB2ENR_IOPBEN", 3),
                ("APB2ENR_IOPCEN", 4),
            ] {
                v.push((format!("RCC_{n}"), 1i64 << b))
            }
            for i in 0..16 {
                let n = 4 * (i % 8);
                let r = if i < 8 { "CRL" } else { "CRH" };
                for (k, x) in [
                    (format!("ODR_ODR{i}"), 1i64 << i),
                    (format!("IDR_IDR{i}"), 1 << i),
                    (format!("BSRR_BS{i}"), 1 << i),
                    (format!("BSRR_BR{i}"), 1 << (16 + i)),
                    (format!("BRR_BR{i}"), 1 << i),
                    (format!("{r}_MODE{i}"), 3 << n),
                    (format!("{r}_MODE{i}_0"), 1 << n),
                    (format!("{r}_MODE{i}_1"), 2 << n),
                    (format!("{r}_CNF{i}"), 12 << n),
                    (format!("{r}_CNF{i}_0"), 4 << n),
                    (format!("{r}_CNF{i}_1"), 8 << n),
                ] {
                    v.push((format!("GPIO_{k}"), x))
                }
            }
            v
        }
        _ => vec![],
    }
}
/// Register by name: (register, 0 = 8 bits, 1 = 16 bits, 2 = structure of bits).
pub fn register(c: &Chip, n: &str) -> Option<(Reg, u8)> {
    let port = |l: char| c.ports.iter().position(|p| p.0 == l);
    let mut ch = n.chars().rev();
    let last = ch.next()?;
    if c.ports.is_empty() {
        return None;
    }
    let idx = |n: &str| mem_regs(c).iter().position(|r| *r == n).map(|i| 100 + i as u16);
    if c.core == "avr" {
        for (k, p) in [("DDR", 0u16), ("PORT", 1), ("PIN", 2)] {
            if n.len() == k.len() + 1 && n.starts_with(k) {
                if let Some(i) = port(last) {
                    return Some(((i as u16 * 4 + p, 0, 8), 0));
                }
            }
        }
    }
    if c.core == "pic" {
        let (base, bits) = match n.strip_suffix("bits") {
            Some(b) => (b, true),
            None => (n, false),
        };
        for (k, p) in [("TRIS", 0u16), ("PORT", 2), ("LAT", 1)] {
            if let Some(r) = base.strip_prefix(k) {
                let mut q = r.chars();
                if let Some(i) = q.next().and_then(port) {
                    match q.next() {
                        None => return Some(((i as u16 * 4 + p, 0, 8), if bits { 2 } else { 0 })),
                        Some(d) if d.is_ascii_digit() && !bits => {
                            return Some(((i as u16 * 4 + p, d as u8 - b'0', 1), 0))
                        }
                        _ => {}
                    }
                }
            }
        }
        if n.len() == 3 && n.starts_with('R') && last.is_ascii_digit() {
            if let Some(i) = port(n.chars().nth(1)?) {
                return Some(((i as u16 * 4 + 2, last as u8 - b'0', 1), 0));
            }
        }
        if bits {
            return idx(base).map(|i| ((i, 0, 8), 2));
        }
        if let Some(b) = PIC_BITS.iter().find(|b| b.1 == n) {
            return Some(((idx(b.0)?, b.2, b.3), 0));
        }
    }
    let n = if n == "ADCW" { "ADC" } else { n };
    if let Some(i) = idx(n) {
        let w = wide(c, n);
        return Some(((i, 0, if w { 16 } else { 8 }), w as u8));
    }
    let (b, s) = if let Some(b) = n.strip_suffix('H') { (b, 8) } else { (n.strip_suffix('L')?, 0) };
    if wide(c, b) {
        idx(b).map(|i| ((i, s, 8), 0))
    } else {
        None
    }
}
pub fn bit_field(c: &Chip, r: Reg, f: &str) -> Option<Reg> {
    if r.0 < 100 {
        let d = f.chars().last()?;
        if d.is_ascii_digit() && d < '8' {
            return Some((r.0, d as u8 - b'0', 1));
        }
        return None;
    }
    let n = mem_regs(c)[r.0 as usize - 100];
    PIC_BITS.iter().find(|b| b.0 == n && b.1 == f).map(|b| (r.0, b.2, b.3))
}
/// Whether something happens beyond storing the value.
pub fn modeled(c: &Chip, r: u16) -> bool {
    if r < 100 || c.core == "stm32" {
        return true;
    }
    !matches!(
        mem_regs(c)[r as usize - 100],
        "SPCR"
            | "SPSR"
            | "SPDR"
            | "TWBR"
            | "TWSR"
            | "TWAR"
            | "TWDR"
            | "TWCR"
            | "ACSR"
            | "WDTCSR"
            | "WDTCR"
            | "ASSR"
            | "USICR"
            | "USISR"
            | "USIDR"
            | "PLLCSR"
            | "CVRCON"
            | "PIR2"
            | "PIE2"
    )
}
/// Field of an STM32 peripheral, for `GPIOA->ODR`.
pub fn field(c: objs::Class, n: &str) -> Option<u8> {
    STM.iter().find(|b| b.0 == c)?.3.iter().position(|f| *f == n).map(|i| i as u8)
}
/// Register behind a pointer to a peripheral and one of its fields.
pub fn mmio(addr: i64, f: u8) -> Option<Reg> {
    let mut k = 0;
    for (_, base, n, _) in STM {
        let d = addr - base;
        if d >= 0 && d < n * 0x400 && d % 0x400 == 0 {
            return Some((100 + (k + d as u16 / 0x400) * 16 + f as u16, 0, 32));
        }
        k += *n as u16
    }
    None
}

impl<'a> Vm<'a> {
    pub(super) fn at(&self, n: &str) -> usize {
        mem_regs(self.chip).iter().position(|x| *x == n).unwrap_or(usize::MAX)
    }
    /// Value of a register, 0 on a chip that does not have it.
    pub(super) fn reg(&self, n: &str) -> u32 {
        self.regs.get(self.at(n)).copied().unwrap_or(0)
    }
    fn pulls_b(&self) -> bool {
        self.reg("OPTION_REG") & 0x80 == 0
    }
    pub(super) fn rget(&mut self, r: Reg) -> R<i64> {
        if self.chip.core == "stm32" {
            return Ok(self.stm_get(r.0 as usize - 100));
        }
        let v = if r.0 < 100 {
            let b = self.chip.ports[r.0 as usize / 4].1;
            let mut v = 0i64;
            for i in 0..8 {
                if b[i] < 0 {
                    continue;
                }
                let g = b[i] as u16;
                if r.2 < 8 && i as u8 != r.1 {
                    continue;
                }
                let on = match r.0 % 4 {
                    0 => (self.mode[g as usize] == 1) != (self.chip.core == "pic"),
                    1 => self.lvl[g as usize],
                    _ => self.rd(g),
                };
                if on {
                    v |= 1 << i
                }
            }
            v
        } else {
            let i = r.0 as usize - 100;
            self.sync()?;
            match self.hw.role[i] {
                Role::Data => self.uart_get(),
                Role::Conv => self.adc_live(),
                Role::Sreg => self.regs[i] = self.regs[i] & 0x7f | ((!self.masked && !self.busy) as u32) << 7,
                Role::Edges => {
                    if r.1 == 1 && r.2 == 1 {
                        self.edges_set(true)
                    }
                }
                _ => {}
            }
            self.regs[i] as i64
        };
        Ok(if r.2 >= 16 { v } else { (v >> r.1) & ((1 << r.2) - 1) })
    }
    pub(super) fn rset(&mut self, r: Reg, x: i64) -> R<()> {
        if self.chip.core == "stm32" {
            return self.stm_set(r.0 as usize - 100, x as u32);
        }
        let pic = self.chip.core == "pic";
        if r.0 < 100 {
            let b = self.chip.ports[r.0 as usize / 4].1;
            for i in 0..8u8 {
                if b[i as usize] < 0 || i < r.1 || i >= r.1 + r.2 {
                    continue;
                }
                let g = b[i as usize] as u16;
                let on = (x >> (i - r.1)) & 1 == 1;
                match r.0 % 4 {
                    0 => {
                        let out = on != pic;
                        if out && self.mode[g as usize] != 1 {
                            self.set_mode(g, 1)?
                        } else if !out && (self.mode[g as usize] == 1 || !self.out.pins.contains_key(&g)) {
                            let pull = if pic {
                                self.chip.ports[r.0 as usize / 4].0 == 'B' && self.pulls_b()
                            } else {
                                self.lvl[g as usize]
                            };
                            self.set_mode(g, if pull { 2 } else { 0 })?
                        }
                    }
                    2 if !pic => {
                        if on {
                            let v = !self.lvl[g as usize];
                            self.wr(g, v)?
                        }
                    }
                    _ => {
                        if self.lvl[g as usize] != on
                            || matches!(
                                self.out.pins.get(&g).and_then(|l| l.last()),
                                Some((_, Drive::Pwm(..)))
                            )
                        {
                            self.wr(g, on)?
                        }
                    }
                }
            }
            return Ok(());
        }
        self.sync()?;
        let i = r.0 as usize - 100;
        let m = if r.2 >= 16 { 0xffff } else { ((1u32 << r.2) - 1) << r.1 };
        let (old, put) = (self.regs[i], (x as u32) << r.1 & m);
        let v = old & !m | put;
        self.regs[i] = v;
        match self.hw.role[i] {
            Role::Timer(k) => self.tim_set(k, None)?,
            Role::Count(k) => self.tim_set(k, Some(v))?,
            Role::Clear => self.regs[i] = old & !put,
            Role::Edges => self.edges_set(false),
            Role::Sreg => self.masked = v & 0x80 == 0,
            Role::Data | Role::Send => self.uart_put(v as u8),
            Role::Plain | Role::Conv => {}
            Role::UartA => self.regs[i] = old & !2 & !(v & 0x40) | v & 2,
            Role::Adc => self.adc_ctl(old, v)?,
            Role::PicAdc => {
                if v & 5 == 5 {
                    let g = self.chip.adc_map.get(&((v >> 3 & 7) as i64)).copied();
                    self.advance(20e-6)?;
                    let w = g.map_or(0, |g| self.adc(g, 10)) as u32;
                    let (h, f) = (self.at("ADRES"), self.at("PIR1"));
                    self.regs[h] = if self.reg("ADCON1") & 0x80 != 0 { w } else { w << 6 };
                    self.regs[f] |= 0x40;
                    self.regs[i] &= !4
                }
            }
            Role::Option => {
                self.tim_set(0, None)?;
                self.edges_set(false);
                if (old ^ v) & 0x80 != 0 {
                    let up = self.pulls_b();
                    for g in 8..16 {
                        if self.mode[g as usize] != 1 {
                            self.set_mode(g, if up { 2 } else { 0 })?
                        }
                    }
                }
            }
            Role::Ccp => {
                if self.chip.core == "pic" && matches!(mem_regs(self.chip)[i], "PR2" | "T2CON") {
                    self.tim_set(2, None)?
                }
                self.ccp()?
            }
        }
        self.no_vector(i, v & !old);
        self.plan();
        Ok(())
    }
    /// PWM of the PIC's two CCP modules, clocked by timer 2.
    fn ccp(&mut self) -> R<()> {
        let (t2, per) = (self.reg("T2CON"), self.reg("PR2") as f64 + 1.0);
        let f = self.chip.mhz * 1e6 / (4.0 * per * [1.0, 4.0, 16.0, 16.0][(t2 & 3) as usize]);
        for (con, l, g) in [("CCP1CON", "CCPR1", 18u16), ("CCP2CON", "CCPR2", 17)] {
            let c = self.reg(con);
            if c & 15 != 0 && c & 12 != 12 {
                self.note(format!(
                    "{con}: {}",
                    t(
                        "captura y comparación no se simulan; PWM sí",
                        "capture and compare are not simulated; PWM is"
                    )
                ))
            }
            if t2 & 4 != 0 && c & 12 == 12 && self.mode[g as usize] == 1 {
                let d = ((self.reg(l) & 255) as f64 * 4.0 + (c >> 4 & 3) as f64) / (4.0 * per);
                self.pwm(g, d, f)?
            }
        }
        Ok(())
    }
    // ---- STM32 ----
    pub(super) fn stm_clock(&mut self, g: u16) {
        if self.chip.core == "stm32" {
            self.regs[APB2ENR] |= 4 << (g / 16)
        }
    }
    fn clocked(&mut self, b: usize) -> bool {
        let on = self.regs[APB2ENR] >> (2 + b) & 1 == 1;
        if !on {
            let p = [b'A', b'B', b'C'][b] as char;
            self.note(format!(
                "GPIO{p} {} RCC->APB2ENR |= RCC_APB2ENR_IOP{p}EN;",
                t(
                    "no tiene reloj, así que sus registros no responden. Enciéndelo con",
                    "has no clock, so its registers do not respond. Turn it on with"
                )
            ))
        }
        on
    }
    fn stm_get(&mut self, i: usize) -> i64 {
        let (b, f) = (i / 16, i % 16);
        let mut v = self.regs[i];
        if b < 3 {
            if !self.clocked(b) {
                return 0;
            }
            if f == 2 {
                v = 0
            }
            if f == 2 || f == 3 {
                for k in 0..16 {
                    let g = (b * 16 + k) as u16;
                    if self.ok[g as usize] {
                        let on = if f == 2 { self.rd(g) } else { self.lvl[g as usize] };
                        v = v & !(1 << k) | (on as u32) << k
                    }
                }
            }
            if f == 4 || f == 5 {
                v = 0
            }
        } else if i == RCC {
            v |= (v & 0x0101_0001) << 1
        } else if i == RCC + 1 {
            v = v & !12 | (v & 3) << 2
        }
        v as i64
    }
    fn stm_set(&mut self, i: usize, x: u32) -> R<()> {
        let (b, f) = (i / 16, i % 16);
        if b > 2 {
            self.regs[i] = x;
            return Ok(());
        }
        if !self.clocked(b) {
            return Ok(());
        }
        let pin = |k: usize| (b * 16 + k) as u16;
        match f {
            0 | 1 => {
                let old = std::mem::replace(&mut self.regs[i], x);
                for k in 0..8 {
                    let (n, o) = (x >> (4 * k) & 15, old >> (4 * k) & 15);
                    let g = pin(f * 8 + k);
                    let q = g as usize;
                    if n == o || !self.ok[q] {
                        continue;
                    }
                    let od = n & 3 != 0 && n & 4 != 0;
                    let redo = od != self.od[q];
                    self.od[q] = od;
                    if n & 3 != 0 {
                        self.set_mode(g, 1)?;
                        if redo {
                            let v = self.lvl[q];
                            self.drive(g, v)?
                        }
                    } else {
                        self.set_mode(g, if n == 8 && self.lvl[q] { 2 } else { 0 })?
                    }
                }
            }
            2 => {}
            _ => {
                let odr = b * 16 + 3;
                let cur = self.stm_get(odr) as u32;
                let new = match f {
                    3 => x & 0xffff,
                    4 => cur & !(x >> 16) | x & 0xffff,
                    5 => cur & !(x & 0xffff),
                    _ => cur,
                };
                self.regs[odr] = new;
                for k in 0..16 {
                    let g = pin(k);
                    let q = g as usize;
                    let on = new >> k & 1 == 1;
                    if !self.ok[q] || self.lvl[q] == on {
                        continue;
                    }
                    self.wr(g, on)?;
                    if self.mode[q] != 1 && self.regs[b * 16 + k / 8] >> (4 * (k % 8)) & 15 == 8 {
                        self.set_mode(g, if on { 2 } else { 0 })?
                    }
                }
            }
        }
        Ok(())
    }
}
