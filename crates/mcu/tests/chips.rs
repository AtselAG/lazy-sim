//! The chips added in 5.1: pins, registers and timers that differ from the first seven.
use cs_core::parts::{self, Drive};
use cs_mcu::{run, Input, Output};
use std::rc::Rc;

fn with(chip: &str, code: &str, end: f64, high: &[u16]) -> Output {
    let c = parts::get(chip).unwrap().chip.clone().unwrap();
    let pv = high.iter().map(|g| (*g, Rc::new(vec![c.vnom, c.vnom]))).collect();
    run(&c, &Input { code: code.into(), end, t: Some(Rc::new(vec![0.0, end])), pv, ..Default::default() })
}
fn go(chip: &str, code: &str, end: f64) -> Output {
    let o = with(chip, code, end, &[]);
    assert!(o.error.is_none(), "{chip}: {:?}\n{code}", o.error);
    o
}
fn ups(o: &Output, g: u16) -> usize {
    o.pins.get(&g).map_or(0, |l| l.iter().filter(|x| x.1 == Drive::High).count())
}
fn pwm(o: &Output, g: u16) -> (f64, f64) {
    match o.pins.get(&g).and_then(|l| l.last()) {
        Some((_, Drive::Pwm(d, f))) => (*d, *f),
        x => panic!("pin {g}: {x:?}"),
    }
}

#[test]
fn mega_ports_and_timers() {
    let o = go("atmega2560", "int main(void) { DDRB = 0xFF; DDRL = 0xFF; DDRK = 1; while (1) { PORTB ^= (1 << PB7); PORTL ^= 1; PORTK ^= 1; _delay_ms(100); } }", 1.0);
    assert_eq!((ups(&o, 13), ups(&o, 49), ups(&o, 62)), (5, 5, 5));
    // 100 ms with timer 3
    let o = go("atmega2560", "ISR(TIMER3_COMPA_vect) { PORTB ^= (1 << PB7); } int main(void) { DDRB = 0x80; TCCR3B = (1 << WGM32) | (1 << CS32); OCR3A = 6249; TIMSK3 = (1 << OCIE3A); sei(); while (1); }", 1.01);
    assert_eq!(ups(&o, 13), 5);
    // the third channel: timer 4 C is pin 8, timer 5 C is pin 44, timer 1 C is pin 13
    let o = go("atmega2560", "int main(void) { DDRH = 0xFF; DDRL = 0xFF; DDRB = 0xFF; TCCR4A = (1 << COM4C1) | (1 << WGM41); TCCR4B = (1 << WGM43) | (1 << WGM42) | (1 << CS41); ICR4 = 1999; OCR4C = 499; TCCR5A = (1 << COM5C1) | (1 << WGM50); TCCR5B = (1 << WGM52) | (1 << CS50); OCR5C = 63; TCCR1A = (1 << COM1C1) | (1 << WGM10); TCCR1B = (1 << WGM12) | (1 << CS10); OCR1C = 127; while (1); }", 0.01);
    let near = |a: (f64, f64), d: f64, f: f64| {
        assert!((a.0 - d).abs() < 1e-6 && (a.1 / f - 1.0).abs() < 1e-6, "{a:?}")
    };
    near(pwm(&o, 8), 0.25, 1000.0);
    near(pwm(&o, 44), 0.25, 62500.0);
    near(pwm(&o, 13), 0.5, 62500.0);
}
#[test]
fn mega_arduino_side() {
    let o = go("atmega2560", "void setup() { for (int p = 2; p < 14; p++) analogWrite(p, 64); analogWrite(44, 64); analogWrite(46, 64); } void loop() {}", 0.01);
    for p in (2..14).chain([44, 46]) {
        let (d, f) = pwm(&o, p);
        assert!((d - 0.25).abs() < 0.01 && (400.0..1100.0).contains(&f), "{p} {d} {f}")
    }
    let o = with("atmega2560", "void setup() { Serial.begin(9600); Serial.println(analogRead(A8)); Serial.println(analogRead(A1)); Serial.println(digitalPinToInterrupt(18)); ADMUX = 0; ADCSRB = (1 << MUX5); ADCSRA = 0xC7; while (ADCSRA & (1 << ADSC)); Serial.println(ADC); } void loop() {}", 1.0, &[62]);
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(o.serial.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["1023", "0", "5", "1023"]);
    assert!(with("atmega2560", "void setup() { digitalPinToInterrupt(4); } void loop() {}", 0.1, &[])
        .error
        .is_some());
}
#[test]
fn pic_analog_pins_read_zero_until_made_digital() {
    for (chip, pin, port, fix) in [
        ("pic16f887", 8, "PORTBbits.RB0", "ANSEL = 0; ANSELH = 0;"),
        ("pic18f4550", 8, "PORTBbits.RB0", "ADCON1 = 0x0F;"),
        ("pic16f628a", 0, "PORTAbits.RA0", "CMCON = 0x07;"),
    ] {
        let code = |fix: &str| {
            format!("void main(void) {{ {fix} TRISA = 0xFF; TRISB = 0x01; while (1) {{ RB7 = {port}; __delay_ms(1); }} }}")
        };
        let o = with(chip, &code(""), 0.05, &[pin]);
        assert!(o.error.is_none(), "{chip} {:?}", o.error);
        assert_eq!(ups(&o, 15), 0, "{chip}");
        assert!(o.notes.iter().any(|n| n.1.contains(fix.split(';').next().unwrap())), "{chip} {:?}", o.notes);
        let o = with(chip, &code(fix), 0.05, &[pin]);
        assert_eq!(ups(&o, 15), 1, "{chip}");
        assert!(o.notes.is_empty(), "{chip} {:?}", o.notes)
    }
}
#[test]
fn pic_converters() {
    // AN9 is RB3 on both; the F887 keeps ADFM in ADCON1 and the 4550 in ADCON2
    let o = with("pic16f887", "void main(void) { ADCON1 = 0x80; ADCON0 = 0x65; __delay_us(20); GO = 1; while (GO); printf(\"%d\\n\", ADRES); ADCON0bits.CHS = 0; GO_nDONE = 1; while (GO_nDONE); printf(\"%d\\n\", (ADRESH << 8) | ADRESL); while (1); }", 0.1, &[11]);
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(o.serial.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["1023", "0"]);
    let o = with("pic18f4550", "void main(void) { ADCON1 = 0; ADCON2bits.ADFM = 1; ADCON0 = 0x25; ADCON0bits.GO = 1; while (ADCON0bits.GO); printf(\"%d\\n\", ADRES); while (1); }", 0.1, &[11]);
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(o.serial[0].1, "1023")
}
#[test]
fn pic_timers_and_pwm() {
    // CCP1 of the 628A is RB3
    let o = go("pic16f628a", "#define _XTAL_FREQ 4000000\nvoid main(void) { TRISB = 0; PR2 = 249; CCPR1L = 125; CCP1CON = 0x0C; T2CON = 0x05; while (1); }", 0.01);
    let (d, f) = pwm(&o, 11);
    assert!((d - 0.5).abs() < 1e-9 && (f - 1000.0).abs() < 1.0, "{d} {f}");
    // the clock follows _XTAL_FREQ
    let o = go("pic18f4550", "#define _XTAL_FREQ 20000000\nvoid main(void) { TRISC = 0; PR2 = 249; CCPR1L = 125; CCP1CON = 0x0C; T2CON = 0x05; while (1); }", 0.01);
    assert!((pwm(&o, 18).1 - 5000.0).abs() < 5.0);
    // 16-bit timer 0 of the PIC18: 50000 counts of 2 us
    let o = go("pic18f4550", "#define _XTAL_FREQ 8000000\nvoid __interrupt(high_priority) alta(void) { if (TMR0IF) { TMR0IF = 0; TMR0H = 0x3C; TMR0L = 0xB0; LATD0 ^= 1; } } void main(void) { TRISD = 0; T0CON = 0x81; TMR0H = 0x3C; TMR0L = 0xB0; TMR0IE = 1; GIE = 1; while (1); }", 1.01);
    assert_eq!(ups(&o, 24), 5);
    let o = go("pic16f887", "#define _XTAL_FREQ 4000000\nvoid __interrupt() isr(void) { if (T0IF) { T0IF = 0; TMR0 = 6; RD0 = !RD0; } } void main(void) { TRISD = 0; OPTION_REG = 0x03; TMR0 = 6; T0IE = 1; GIE = 1; while (1); }", 0.1);
    assert!((11..=13).contains(&ups(&o, 24)), "{}", ups(&o, 24))
}
#[test]
fn f411_registers() {
    let o = go("stm32f411", "int main(void) { RCC->AHB1ENR |= RCC_AHB1ENR_GPIOAEN; GPIOA->MODER &= ~GPIO_MODER_MODER5; GPIOA->MODER |= GPIO_MODER_MODER5_0; while (1) { GPIOA->ODR ^= GPIO_ODR_OD5; HAL_Delay(100); } }", 1.0);
    assert_eq!(ups(&o, 5), 5);
    let o = with("stm32f411", "int main(void) { RCC->AHB1ENR = 3; GPIOB->MODER |= 1 << (2 * 1); while (1) { if (GPIOA->IDR & 1) GPIOB->BSRR = 2; else GPIOB->BSRR = 2 << 16; HAL_Delay(1); } }", 0.1, &[0]);
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(ups(&o, 17), 1, "{:?} {:?}", o.pins, o.notes);
    // without its clock the port does nothing, and the advice names the right register
    let o = with("stm32f411", "int main(void) { GPIOA->MODER = 1; GPIOA->ODR = 1; while (1); }", 0.1, &[]);
    assert_eq!(ups(&o, 0), 0);
    assert!(o.notes.iter().any(|n| n.1.contains("RCC_AHB1ENR_GPIOAEN")), "{:?}", o.notes);
    // registers of the other family are explained as an error, not ignored
    assert!(with("stm32f411", "int main(void) { GPIOA->CRL = 0; while (1); }", 0.1, &[]).error.is_some());
    assert!(with("stm32f103", "int main(void) { GPIOA->MODER = 0; while (1); }", 0.1, &[]).error.is_some())
}
#[test]
fn new_esp_chips() {
    for chip in ["esp32s3", "esp32c3"] {
        let o = with(chip, "void setup() { Serial.begin(115200); Serial.println(analogRead(4)); ledcAttach(5, 1000, 8); ledcWrite(5, 64);\n#ifdef ESP32\nSerial.println(\"esp\");\n#endif\n#if CONFIG_IDF_TARGET_ESP32C3\nSerial.println(\"c3\");\n#endif\n} void loop() { delay(10); }", 0.1, &[4]);
        assert!(o.error.is_none(), "{chip} {:?}", o.error);
        assert_eq!(o.serial[0].1, "4095");
        assert_eq!(o.serial.len(), if chip == "esp32c3" { 3 } else { 2 });
        assert!((pwm(&o, 5).0 - 0.25).abs() < 0.01);
        assert!(with(chip, "void setup() { pinMode(34, OUTPUT); } void loop() {}", 0.1, &[]).error.is_some())
    }
}
#[test]
fn pins_are_unique_and_known() {
    parts::with(|r| {
        for d in r.defs.values() {
            let Some(c) = &d.chip else { continue };
            let mut g: Vec<u16> = c.io.iter().map(|o| o.0).collect();
            let n = g.len();
            g.sort();
            g.dedup();
            assert_eq!(g.len(), n, "{}", c.id);
            assert!(g.iter().all(|x| (*x as usize) < cs_mcu::vm::PINS));
            for p in c.ports.iter().flat_map(|p| p.1).filter(|p| *p >= 0) {
                assert!(g.contains(&(p as u16)), "{} {p}", c.id)
            }
            for p in c.adc.iter().chain(c.pwm.keys()).chain(c.adc_map.values()) {
                assert!(g.contains(p), "{} {p}", c.id)
            }
        }
    })
}

#[test]
fn atmega32_keeps_its_old_registers() {
    // timer 0 in fast PWM from its single control register: 64/256 at 16 MHz / 64 / 256
    let o = go("atmega32", "int main(void) { DDRB = 0xFF; TCCR0 = (1 << WGM00) | (1 << WGM01) | (1 << COM01) | (1 << CS01) | (1 << CS00); OCR0 = 63; while (1); }", 0.01);
    let (d, f) = pwm(&o, 3);
    assert!((d - 0.25).abs() < 1e-6 && (f - 976.5625).abs() < 0.01, "{d} {f}");
    let o = go("atmega32", "ISR(TIMER1_COMPA_vect) { PORTB ^= 1; } ISR(TIMER2_COMP_vect) { PORTB ^= 2; } int main(void) { DDRB = 3; TCCR1B = (1 << WGM12) | (1 << CS12); OCR1A = 6249; TCCR2 = (1 << WGM21) | (1 << CS22) | (1 << CS21) | (1 << CS20); OCR2 = 155; TIMSK = (1 << OCIE1A) | (1 << OCIE2); sei(); while (1); }", 1.01);
    assert_eq!(ups(&o, 0), 5);
    // 156 counts of 64 us are 9.984 ms
    assert_eq!(ups(&o, 1), 51);
    let o = go("atmega32", "void enviar(char c) { while (!(UCSRA & (1 << UDRE))); UDR = c; } int main(void) { UBRRH = 0; UBRRL = 103; UCSRB = (1 << TXEN) | (1 << RXEN); UCSRC = (1 << URSEL) | (3 << UCSZ0); enviar('o'); enviar('k'); enviar('\\n'); while (1); }", 0.1);
    assert_eq!(o.serial[0].1, "ok");
    let o = with("atmega16", "int main(void) { DDRC = 0xFF; ADMUX = (1 << REFS0) | 2; ADCSRA = (1 << ADEN) | 7; ADCSRA |= (1 << ADSC); while (ADCSRA & (1 << ADSC)); PORTC = ADC >> 2; while (1); }", 0.05, &[26]);
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(ups(&o, 16), 1);
    // Arduino side: every PWM pin of the package
    let o = go(
        "atmega32",
        "void setup() { analogWrite(3, 64); analogWrite(12, 64); analogWrite(13, 64); analogWrite(15, 64); } void loop() {}",
        0.01,
    );
    for p in [3, 12, 13, 15] {
        assert!((pwm(&o, p).0 - 0.25).abs() < 0.01, "{p}")
    }
}
#[test]
fn atmega32_interrupts() {
    let c = parts::get("atmega32").unwrap().chip.clone().unwrap();
    let t: Vec<f64> = (0..=1000).map(|i| i as f64 * 1e-3).collect();
    let v: Vec<f64> = t.iter().map(|t| if (t * 10.0).fract() < 0.5 { 5.0 } else { 0.0 }).collect();
    let (t, v) = (Rc::new(t), Rc::new(v));
    for (pin, set, vect) in [
        (10, "MCUCR |= (1 << ISC01); GICR |= (1 << INT0);", "INT0_vect"),
        (11, "MCUCR |= (1 << ISC11) | (1 << ISC10); GICR |= (1 << INT1);", "INT1_vect"),
        (2, "GICR |= (1 << INT2);", "INT2_vect"),
    ] {
        let code = format!("volatile int n = 0; ISR({vect}) {{ n++; PORTC ^= 1; }} int main(void) {{ DDRC = 1; {set} sei(); while (1); }}");
        let o = run(
            &c,
            &Input {
                code,
                end: 1.0,
                t: Some(t.clone()),
                pv: [(pin, v.clone())].into(),
                ..Default::default()
            },
        );
        assert!(o.error.is_none(), "{:?}", o.error);
        assert!((4..=5).contains(&ups(&o, 16)), "{vect} {}", ups(&o, 16))
    }
}
