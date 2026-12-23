//! Timers, interrupts and serial ports programmed through registers: periods, counts and pins are checked against the datasheets.
use cs_core::parts::{self, micros::edges, Drive};
use cs_mcu::{run, Input, Output};
use std::rc::Rc;
fn with(chip: &str, code: &str, end: f64, f: impl FnOnce(&mut Input)) -> Output {
    let c = parts::get(chip).unwrap().chip.clone().unwrap();
    let mut q = Input { code: code.into(), end, ..Default::default() };
    f(&mut q);
    let o = run(&c, &q);
    assert!(o.error.is_none(), "{:?}\n{code}", o.error);
    o
}
fn go(chip: &str, code: &str, end: f64) -> Output {
    with(chip, code, end, |_| {})
}
/// A square wave on one pin.
fn wave(pin: u16, period: f64, end: f64) -> impl FnOnce(&mut Input) {
    move |q| {
        let n = (end / period * 40.0) as usize;
        let t: Vec<f64> = (0..=n).map(|i| i as f64 * period / 40.0).collect();
        let v = (0..=n).map(|i| if i % 40 < 20 { 5.0 } else { 0.0 }).collect();
        q.t = Some(Rc::new(t));
        q.pv = [(pin, Rc::new(v))].into()
    }
}
/// Moments a pin changes, leaving out what the program does to it while it starts.
fn flips(o: &Output, pin: u16, end: f64) -> Vec<f64> {
    edges(&o.pins[&pin], end).iter().map(|e| e.0).filter(|t| *t > 4e-5).collect()
}
fn every(t: &[f64], dt: f64, tol: f64) {
    for w in t.windows(2) {
        assert!((w[1] - w[0] - dt).abs() < tol, "{} instead of {dt}: {t:?}", w[1] - w[0])
    }
}
fn text(o: &Output) -> String {
    o.serial.iter().map(|s| s.1.clone()).collect::<Vec<_>>().join("|")
}
fn pwm(o: &Output, pin: u16) -> (f64, f64) {
    match o.pins[&pin].last().unwrap().1 {
        Drive::Pwm(d, f) => (d, f),
        ref d => panic!("{d:?}"),
    }
}
/// AVR main() around some register setup.
fn avr(set: &str) -> String {
    format!("int main(void) {{ {set} while (1) {{ }} }}")
}

#[test]
fn ctc_toggles_its_pin_every_second() {
    let o = go("atmega328p", &avr("DDRB |= (1 << PB1); TCCR1A = (1 << COM1A0); TCCR1B = (1 << WGM12) | (1 << CS12) | (1 << CS10); OCR1A = 15624;"), 5.5);
    let t = flips(&o, 9, 5.5);
    assert_eq!(t.len(), 5, "{t:?}");
    assert!((t[0] - 1.0).abs() < 2e-5, "{t:?}");
    every(&t, 1.0, 1e-9);
    // a fast one is a single tone, not thousands of edges: 16 MHz / 8 / 100 / 2 = 10 kHz
    let o = go(
        "atmega328p",
        &avr("DDRD |= (1 << PD6); TCCR0A = (1 << COM0A0) | (1 << WGM01); TCCR0B = (1 << CS01); OCR0A = 99;"),
        0.1,
    );
    assert!(o.pins[&6].len() < 10);
    let t = flips(&o, 6, 0.1);
    every(&t, 50e-6, 1e-9);
    assert!((t.len() as i64 - 2000).abs() < 3, "{}", t.len());
    // changing OCR keeps the level and the new half period: 16 MHz / 8 / 200 / 2
    let o = go("atmega328p", "int main(void) { DDRD |= (1 << PD6); TCCR0A = (1 << COM0A0) | (1 << WGM01); TCCR0B = (1 << CS01); OCR0A = 99; _delay_ms(5); OCR0A = 199; while (1); }", 0.01);
    let t = flips(&o, 6, 0.01);
    every(&t[t.len() - 20..], 100e-6, 1e-9);
    assert!(t.windows(2).all(|w| w[1] - w[0] < 151e-6), "{t:?}")
}
#[test]
fn pwm_modes_have_their_frequency_and_duty() {
    let near = |(d, f): (f64, f64), d2: f64, f2: f64| {
        assert!((d - d2).abs() < 1e-9 && (f - f2).abs() < f2 * 1e-9, "{d} {f} instead of {d2} {f2}")
    };
    let p = |s: &str, pin| pwm(&go("atmega328p", &avr(s), 0.01), pin);
    near(p("DDRD |= (1 << PD6); TCCR0A = (1 << COM0A1) | (1 << WGM01) | (1 << WGM00); TCCR0B = (1 << CS01) | (1 << CS00); OCR0A = 127;", 6), 0.5, 976.5625);
    near(p("TCCR0A = 0x23; TCCR0B = 0x0A; OCR0A = 199; OCR0B = 49; DDRD |= (1 << 5);", 5), 0.25, 1e4); // top = OCR0A, and DDR after the timer
    near(p("DDRB = 0x02; ICR1 = 39999; OCR1A = 2999; TCCR1A = (1 << COM1A1) | (1 << WGM11); TCCR1B = (1 << WGM13) | (1 << WGM12) | (1 << CS11);", 9), 0.075, 50.0);
    near(p("DDRB = 0x04; TCCR1A = (1 << COM1B1) | (1 << WGM11) | (1 << WGM10); TCCR1B = (1 << WGM12) | (1 << CS10); OCR1BH = 0x01; OCR1BL = 0xFF;", 10), 0.5, 15625.0);
    near(
        p("DDRB = 0x02; TCCR1A = (1 << COM1A1) | (1 << WGM11); TCCR1B = (1 << CS10); OCR1A = 511 / 7;", 9),
        73.0 / 511.0,
        16e6 / 1022.0,
    );
    near(
        p("DDRB = 0x08; TCCR2A = (1 << COM2A1) | (1 << WGM20); TCCR2B = (1 << CS22); OCR2A = 51;", 11),
        0.2,
        16e6 / 64.0 / 510.0,
    ); // timer 2: CS22 alone is /64
    near(p("DDRD = 0x08; TCCR2A = (1 << COM2B1) | (1 << COM2B0) | 3; TCCR2B = (1 << CS21) | (1 << CS20); OCR2B = 63;", 3), 0.75, 16e6 / 32.0 / 256.0); // inverted, /32
    near(
        pwm(&go("attiny85", &avr("DDRB = 0x03; TCCR0A = 0x83; TCCR0B = 1; OCR0A = 63;"), 0.01), 0),
        0.25,
        31250.0,
    );
    near(pwm(&go("attiny85", &avr("DDRB = (1 << PB4); GTCCR = (1 << PWM1B) | (1 << COM1B1); OCR1C = 99; OCR1B = 25; TCCR1 = (1 << CS12);"), 0.01), 4), 0.25, 1e4);
    let o = go("atmega328p", "void setup() { pinMode(9, OUTPUT); analogWrite(9, 64); TCCR1B = (TCCR1B & 0b11111000) | 0x01; } void loop() {}", 0.01);
    near(pwm(&o, 9), 64.0 / 255.0, 16e6 / 510.0); // the usual trick to raise analogWrite's frequency
    let o = go("atmega328p", "void setup() { pinMode(9, OUTPUT); analogWrite(9, 64); delay(1); digitalWrite(9, HIGH); } void loop() {}", 0.01);
    assert_eq!(o.pins[&9].last().unwrap().1, Drive::High)
}
#[test]
fn timer_interrupts_run_at_their_rate() {
    let isr = |v: &str, set: &str| {
        format!("volatile long n = 0; ISR({v}) {{ n++; PORTB ^= (1 << PB5); }} int main(void) {{ DDRB |= (1 << PB5); {set} sei(); while (1); }}")
    };
    for (v, set, dt) in [("TIMER1_COMPA_vect", "TCCR1B = (1 << WGM12) | (1 << CS11) | (1 << CS10); OCR1A = 2499; TIMSK1 = (1 << OCIE1A);", 0.01), ("TIMER1_OVF_vect", "TCCR1B = (1 << CS10); TIMSK1 |= (1 << TOIE1);", 65536.0 / 16e6), ("TIMER1_COMPB_vect", "OCR1A = 31999; OCR1B = 1000; TCCR1B = (1 << WGM12) | (1 << CS10); TIMSK1 = (1 << OCIE1B);", 0.002), ("TIMER0_OVF_vect", "TCCR0B = 5; TIMSK0 = 1;", 262144.0 / 16e6), ("TIMER2_COMPA_vect", "TCCR2A = (1 << WGM21); TCCR2B = (1 << CS22) | (1 << CS21) | (1 << CS20); OCR2A = 155; TIMSK2 = (1 << OCIE2A);", 156.0 * 1024.0 / 16e6), ("TIMER1_CAPT_vect", "ICR1 = 19999; TCCR1B = (1 << WGM13) | (1 << WGM12) | (1 << CS11); TIMSK1 = (1 << ICIE1);", 0.01), ("TIMER2_OVF_vect", "TCCR2A = 1; TCCR2B = 4; TIMSK2 = 1;", 510.0 * 64.0 / 16e6)] { let o = go("atmega328p", &isr(v, set), 0.5); let t = flips(&o, 13, 0.5); assert_eq!(t.len(), if v.contains("COMPB") { 250 } else { (0.5 / dt - 1e-3) as usize }, "{v}"); every(&t, dt, 2e-6) }
    // reloading TCNT1 in the overflow: 65536 - 3036 = 62500 ticks of 16 us = 1 s
    let o = go("atmega328p", "ISR(TIMER1_OVF_vect) { TCNT1 = 3036; PORTB ^= (1 << PB5); } int main(void) { DDRB |= (1 << PB5); TCNT1 = 3036; TCCR1B = (1 << CS12); TIMSK1 = (1 << TOIE1); sei(); while (1) { } }", 3.5);
    let t = flips(&o, 13, 3.5);
    assert_eq!(t.len(), 3);
    every(&t, 1.0, 2e-6);
    // the ATtiny85 keeps both timers in TIMSK
    let o = go("attiny85", "ISR(TIMER0_COMPA_vect) { PORTB ^= 1; } ISR(TIM1_OVF_vect) { PORTB ^= 2; } int main(void) { DDRB = 3; TCCR0A = (1 << WGM01); TCCR0B = (1 << CS02); OCR0A = 249; TCCR1 = (1 << CS13); TIMSK = (1 << OCIE0A) | (1 << TOIE1); sei(); while (1) { } }", 0.1);
    let t = flips(&o, 0, 0.1);
    assert_eq!(t.len(), 12);
    every(&t, 0.008, 5e-6);
    let t = flips(&o, 1, 0.1);
    assert_eq!(t.len(), 24);
    every(&t, 256.0 * 128.0 / 8e6, 2e-5)
}
#[test]
fn flags_counters_and_masking() {
    // polling: the flag is set by the timer and cleared by writing a one
    let o = go("atmega328p", "int main(void) { DDRB |= (1 << PB5); OCR1A = 1999; TCCR1B = (1 << WGM12) | (1 << CS11); while (1) { while (!(TIFR1 & (1 << OCF1A))); TIFR1 = (1 << OCF1A); PORTB ^= (1 << PB5); } }", 0.05);
    let t = flips(&o, 13, 0.05);
    assert_eq!(t.len(), 49, "{t:?}");
    every(&t, 1e-3, 3e-6);
    let o = go("atmega328p", "void setup() { TCCR1A = 0; TCCR1B = (1 << CS11); TCNT1 = 0; delay(5); unsigned int n = TCNT1; Serial.println(n > 10000 && n < 10020); TCCR1B = 0; TCNT1 = 0x1234; delay(1); Serial.println(TCNT1, HEX); Serial.println(TCNT1H, HEX); Serial.println(millis()); } void loop() {}", 0.1);
    assert_eq!(text(&o), "1|1234|12|6");
    // without sei() nothing runs, and what happened under cli() runs once afterwards
    let o = go("atmega328p", "ISR(TIMER0_OVF_vect) { PORTB ^= 1; } int main(void) { DDRB = 1; TCCR0B = 1; TIMSK0 = 1; while (1); }", 0.01);
    assert!(flips(&o, 8, 0.01).is_empty());
    let o = go("atmega328p", "volatile int n = 0; ISR(TIMER2_COMPA_vect) { n++; } void setup() { TCCR2A = 2; TCCR2B = 4; OCR2A = 249; TIMSK2 = 2; cli(); delay(10); int a = n; uint8_t s = SREG; sei(); delayMicroseconds(100); int b = n; SREG = s; delay(3); Serial.println(a); Serial.println(b); Serial.println(n); } void loop() {}", 0.1);
    assert_eq!(text(&o), "0|1|1");
    // Arduino's own time is untouched by a busy timer, and an ISR without its vector is pointed out
    let o = go("atmega328p", "volatile long n = 0; ISR(TIMER1_COMPA_vect) { n++; } void setup() { noInterrupts(); TCCR1A = 0; TCCR1B = 0; TCNT1 = 0; OCR1A = 1999; TCCR1B |= (1 << WGM12) | (1 << CS11); TIMSK1 |= (1 << OCIE1A); interrupts(); delay(500); Serial.println(n); Serial.println(millis()); TIMSK0 |= (1 << OCIE0A); } void loop() {}", 1.0);
    assert_eq!(text(&o), "500|500");
    assert!(o.notes.iter().any(|n| n.1.contains("TIMER0_COMPA_vect")), "{:?}", o.notes)
}
#[test]
fn external_and_pin_change_interrupts() {
    let c = |set: &str, v: &str| {
        format!("volatile int n = 0; ISR({v}) {{ n++; }} void setup() {{ {set} delay(995); Serial.println(n); }} void loop() {{}}")
    };
    let n = |set: &str, v: &str, pin| text(&with("atmega328p", &c(set, v), 1.0, wave(pin, 0.1, 1.0)));
    assert_eq!(n("EICRA = (1 << ISC01); EIMSK = (1 << INT0);", "INT0_vect", 2), "10");
    assert_eq!(n("EICRA |= (1 << ISC11) | (1 << ISC10); EIMSK |= (1 << INT1);", "INT1_vect", 3), "9");
    assert_eq!(n("EICRA = (1 << ISC00); EIMSK = 1;", "INT0_vect", 2), "19");
    assert_eq!(n("PCICR = (1 << PCIE0); PCMSK0 = (1 << PCINT3);", "PCINT0_vect", 11), "19");
    assert_eq!(n("PCICR = (1 << PCIE1); PCMSK1 = (1 << PCINT10);", "PCINT1_vect", 16), "19");
    assert_eq!(n("PCICR = (1 << PCIE2); PCMSK2 = (1 << PCINT20);", "PCINT2_vect", 4), "19");
    assert_eq!(n("PCICR = (1 << PCIE2); PCMSK2 = (1 << PCINT21);", "PCINT2_vect", 4), "0");
    // low level: again and again while the pin is low
    let k: i32 = n("EIMSK = 1;", "INT0_vect", 2).parse().unwrap();
    assert!(k.abs() > 1000, "{k}");
    let o = with("atmega328p", "int main(void) { DDRB = 1; EICRA = 2; while (1) { if (EIFR & (1 << INTF0)) { EIFR = (1 << INTF0); PORTB ^= 1; } } }", 1.0, wave(2, 0.1, 1.0));
    let t = flips(&o, 8, 1.0);
    assert_eq!(t.len(), 10);
    every(&t, 0.1, 2e-5);
    let o = with("attiny85", "ISR(PCINT0_vect) { PORTB ^= 1; } ISR(INT0_vect) { PORTB ^= 2; } int main(void) { DDRB = 3; GIMSK = (1 << PCIE) | (1 << INT0); MCUCR = (1 << ISC01); PCMSK = (1 << PCINT2); sei(); while (1) { } }", 1.0, wave(2, 0.1, 1.0));
    assert_eq!((flips(&o, 0, 1.0).len(), flips(&o, 1, 1.0).len()), (20, 10))
}
#[test]
fn avr_adc_and_uart() {
    let o = with("atmega328p", "volatile int x = -1, n = 0; ISR(ADC_vect) { x = ADC; n++; } void setup() { ADMUX = (1 << REFS0) | 1; ADCSRA = (1 << ADEN) | (1 << ADIE) | (1 << ADATE) | (1 << ADPS2) | (1 << ADPS1) | (1 << ADPS0); ADCSRA |= (1 << ADSC); Serial.println(n); delay(100); Serial.println(x); Serial.println(n); } void loop() {}", 0.2, |q| { q.t = Some(Rc::new(vec![0.0, 1.0])); q.pv = [(15u16, Rc::new(vec![2.5, 2.5]))].into(); q.vdd = Some(Rc::new(vec![5.0, 5.0])) });
    assert_eq!(text(&o), "0|512|961");
    let uart = "void put(char c) { while (!(UCSR0A & (1 << UDRE0))); UDR0 = c; } void puts2(const char *s) { while (*s) put(*s++); }";
    let set = "UBRR0H = 0; UBRR0L = 103; UCSR0B = (1 << RXEN0) | (1 << TXEN0); UCSR0C = (1 << UCSZ01) | (1 << UCSZ00);";
    let o = go("atmega328p", &format!("{uart} int main(void) {{ {set} for (int i = 0; i < 10; i++) puts2(\"0123456789012345678\\n\"); while (1); }}"), 1.0);
    assert_eq!(o.serial.len(), 10);
    every(&o.serial.iter().map(|s| s.0).collect::<Vec<_>>(), 200.0 * 104.0 / 1e6 * 1.0, 1e-4);
    let rx = |q: &mut Input| {
        q.rx = b"abc\n".iter().enumerate().map(|(i, c)| (0.1 + i as f64 * 1e-3, *c)).collect()
    };
    let o = with("atmega328p", &format!("{uart} int main(void) {{ {set} while (1) {{ while (!(UCSR0A & (1 << RXC0))); char c = UDR0; put(c == '\\n' ? c : c - 32); }} }}"), 0.3, rx);
    assert_eq!(text(&o), "ABC");
    let o = with("atmega328p", &format!("{uart} ISR(USART_RX_vect) {{ UDR0 = UDR0 + 1; }} int main(void) {{ {set} UCSR0B |= (1 << RXCIE0); sei(); while (1); }}"), 0.3, rx);
    assert_eq!(o.serial.len(), 1);
    assert_eq!(text(&o), "bcd\u{b}");
    let o = go("atmega328p", "const char *m = \"hola\\n\"; volatile int i = 0; ISR(USART_UDRE_vect) { if (m[i]) UDR0 = m[i++]; else UCSR0B &= ~(1 << UDRIE0); } int main(void) { UBRR0 = 103; UCSR0B = (1 << TXEN0) | (1 << UDRIE0); sei(); while (1); }", 0.3);
    assert_eq!(text(&o), "hola");
    let o = go("atmega328p", "int main(void) { UCSR0B = (1 << TXEN0); UBRR0 = 103; UDR0 = 'a'; UDR0 = 'b'; UDR0 = 'c'; while (1); }", 0.1);
    assert_eq!(text(&o), "ab");
    assert_eq!(o.notes.len(), 1)
}
#[test]
fn pic_timers_and_interrupts() {
    // TMR0 1:256 at 1 MHz: 65.536 ms per overflow
    let o = go("pic16f877a", "volatile int n = 0; void __interrupt() isr(void) { if (TMR0IF) { TMR0IF = 0; n++; RB1 = !RB1; } } void main(void) { TRISB = 0; OPTION_REG = 0x07; INTCON = 0xA0; while (1); }", 1.0);
    let t = flips(&o, 9, 1.0);
    assert_eq!(t.len(), 15);
    every(&t, 0.065536, 2e-5);
    let o = go("pic16f877a", "void interrupt isr(void) { if (PIR1bits.TMR1IF) { PIR1bits.TMR1IF = 0; RB1 = !RB1; } if (PIR1bits.TMR2IF) { PIR1bits.TMR2IF = 0; RB2 = !RB2; } } void main(void) { TRISB = 0; T1CON = 0x31; PR2 = 249; T2CON = 0b01001101; PIE1bits.TMR1IE = 1; PIE1bits.TMR2IE = 1; PEIE = 1; GIE = 1; while (1) { } }", 2.0);
    let t = flips(&o, 9, 2.0);
    assert_eq!(t.len(), 3);
    every(&t, 0.524288, 1e-4);
    let t = flips(&o, 10, 2.0);
    assert_eq!(t.len(), 199);
    every(&t, 0.01, 1e-4); // 250 * 4 us * postscaler 10
    let o = go("pic16f877a", "void main(void) { TRISB = 0; OPTION_REG = 0x03; while (1) { TMR0 = 6; TMR0IF = 0; while (!TMR0IF); RB0 = !RB0; } }", 0.1);
    let t = flips(&o, 8, 0.1);
    assert_eq!(t.len(), 24, "{t:?}");
    every(&t, 0.004, 5e-5);
    let o = go("pic16f877a", "void __interrupt() isr(void) { TMR1IF = 0; RB1 = !RB1; } void main(void) { TRISB = 0; T1CON = 1; PIE1 = 1; GIE = 1; while (1); }", 0.5);
    assert!(flips(&o, 9, 0.5).is_empty(), "PEIE is off");
    for (opt, k) in [("0", 10), ("1", 9)] {
        let o = with("pic16f877a", &format!("volatile int n = 0; void __interrupt() isr(void) {{ if (INTF) {{ INTF = 0; n++; }} }} void main(void) {{ TRISB = 1; INTEDG = {opt}; INTE = 1; ei(); __delay_ms(995); printf(\"%d\\n\", n); while (1); }}"), 1.0, wave(8, 0.1, 1.0));
        assert_eq!(text(&o), k.to_string())
    }
    let o = with("pic16f877a", "void put(char c) { while (!TXIF); TXREG = c; } void main(void) { SPBRG = 25; TXSTA = 0x24; RCSTA = 0x90; const char *s = \"hola\\n\"; while (*s) put(*s++); while (1) { while (!RCIF); put(RCREG); } }", 0.3, |q| q.rx = vec![(0.1, b'x'), (0.11, b'\n')]);
    assert_eq!(text(&o), "hola|x");
    let o = go("pic16f877a", "void main(void) { TRISB = 3; OPTION_REG = 0x7F; T1CON = 0x01; TMR1H = 0xF0; TMR1L = 0; __delay_ms(1); printf(\"%d %d\\n\", RB0, TMR1H); while (1); }", 0.1);
    assert_eq!(text(&o), "1 243");
    assert_eq!(o.pins[&8].last().unwrap().1, Drive::Pull); // weak pull-ups; 0xF000 + 1000 = 0xF3E8
    let o = go("pic16f877a", "void __interrupt() isr(void) { RB1 = 1; } void main(void) { TRISB = 0; OPTION_REG = 0; INTCON = 0xA0; while (1); }", 0.05);
    assert!(o.notes.iter().any(|n| n.1.contains("TMR0IF")), "{:?}", o.notes)
}
#[test]
fn stm32_registers() {
    let o = go("stm32f103", "#include \"stm32f1xx.h\"\nint main(void) { RCC->APB2ENR |= RCC_APB2ENR_IOPCEN; GPIOC->CRH &= ~(GPIO_CRH_MODE13 | GPIO_CRH_CNF13); GPIOC->CRH |= GPIO_CRH_MODE13_1; while (1) { GPIOC->BSRR = GPIO_BSRR_BS13; HAL_Delay(100); GPIOC->BSRR = (1 << (13 + 16)); HAL_Delay(100); } }", 1.05);
    let t = flips(&o, 45, 1.05);
    assert_eq!(t.len(), 10, "{t:?}");
    every(&t, 0.1, 1e-5);
    assert!(o.notes.is_empty(), "{:?}", o.notes);
    // ODR, BRR, IDR, a pointer to a port, pull-up input and HAL on the same pins
    let o = go("stm32f103", "void flip(GPIO_TypeDef *p, int n) { p->ODR ^= 1 << n; } GPIO_TypeDef *ports[] = {GPIOA, GPIOB}; void setup() { RCC->APB2ENR |= 0xC; GPIOA->CRL = 0x44444433; GPIOB->CRL = 0x44444448; GPIOB->ODR = 1; flip(GPIOA, 0); flip(ports[0], 1); Serial.println(GPIOA->ODR); GPIOA->BRR = 1; Serial.println(GPIOA->ODR & 3); Serial.println(GPIOB->IDR & 1); Serial.println(GPIOA->IDR & 3); HAL_GPIO_WritePin(GPIOA, GPIO_PIN_0, GPIO_PIN_SET); Serial.println(GPIOA->ODR & 3); Serial.println(HAL_GPIO_ReadPin(ports[0], GPIO_PIN_1)); Serial.println(GPIOA->CRL, HEX); } void loop() {}", 0.1);
    assert_eq!(text(&o), "3|2|1|2|3|1|44444433");
    assert_eq!(o.pins[&16].last().unwrap().1, Drive::Pull);
    // open drain lets go of the pin; a port without its clock does nothing and says so
    let o = go("stm32f103", "int main(void) { RCC->APB2ENR = 4; GPIOA->CRL = 0x44444446; GPIOA->ODR = 1; GPIOB->CRL = 0x3; GPIOB->ODR = 1; while (1); }", 0.1);
    assert_eq!(o.pins[&0].last().unwrap().1, Drive::In);
    assert!(!o.pins.contains_key(&16));
    assert!(o.notes.iter().any(|n| n.1.contains("IOPBEN")), "{:?}", o.notes);
    let c = parts::get("stm32f103").unwrap().chip.clone().unwrap();
    for (s, has) in [("TIM2->CR1 = 1;", "TIM2"), ("GPIOA->MODER = 1;", "MODER")] {
        let e = run(&c, &Input { code: format!("int main(void) {{ {s} }}"), end: 0.1, ..Default::default() })
            .error
            .unwrap();
        assert!(e.0.contains(has), "{e:?}")
    }
}
#[test]
fn esp32_hardware_timers() {
    let f = "hw_timer_t *t = NULL; portMUX_TYPE m = portMUX_INITIALIZER_UNLOCKED; volatile int n = 0; void ARDUINO_ISR_ATTR f() { portENTER_CRITICAL_ISR(&m); n++; portEXIT_CRITICAL_ISR(&m); digitalWrite(2, !digitalRead(2)); }";
    for set in ["t = timerBegin(1000000); timerAttachInterrupt(t, &f); timerAlarm(t, 50000, true, 0);", "t = timerBegin(0, 80, true); timerAttachInterrupt(t, &f, true); timerAlarmWrite(t, 50000, true); timerAlarmEnable(t);"] { let o = go("esp32", &format!("{f} void setup() {{ pinMode(2, OUTPUT); {set} }} void loop() {{ delay(10); }}"), 1.0); let t = flips(&o, 2, 1.0); assert_eq!(t.len(), 19); every(&t, 0.05, 1e-6) }
    let o = go("esp32", &format!("{f} void setup() {{ t = timerBegin(10000); timerAttachInterrupt(t, f); timerAlarm(t, 100, false, 0); delay(100); Serial.println(n); Serial.println((int)timerRead(t)); timerAlarm(t, 100, true, 3); timerRestart(t); delay(200); Serial.println(n); timerStop(t); int a = timerRead(t); delay(5); Serial.println(a == timerRead(t)); }} void loop() {{}}"), 1.0);
    assert_eq!(text(&o), "1|1000|4|1")
}
#[test]
fn freertos_tasks_take_turns() {
    let o = go("esp32", "TaskHandle_t h; int pausa(int ms) { vTaskDelay(pdMS_TO_TICKS(ms)); return 1; }\nvoid led(void *p) { int pin = (int)p; pinMode(pin, OUTPUT); while (1) { for (int i = 0; i < 2; i++) { digitalWrite(pin, i == 0); if (i == 0) { pausa(100); continue; } vTaskDelay(100 / portTICK_PERIOD_MS); } } }\nvoid una(void *p) { delay(250); Serial.println(\"una\"); vTaskDelete(NULL); }\nvoid ocupada(void *p) { while (1) { } }\nvoid setup() { xTaskCreate(led, \"a\", 2048, (void *)2, 1, &h); xTaskCreatePinnedToCore(led, \"b\", 2048, (void *)4, 2, NULL, 1); xTaskCreatePinnedToCore(una, \"c\", 2048, NULL, 1, NULL, 0); xTaskCreatePinnedToCore(ocupada, \"d\", 2048, NULL, 0, NULL, 0); }\nvoid loop() { static int k = 0; delay(300); Serial.println(++k); if (k == 2) vTaskSuspend(h); }", 1.0);
    assert_eq!(text(&o), "una|1|2|3");
    let t = flips(&o, 4, 1.0);
    assert_eq!(t.len(), 9, "{t:?}");
    every(&t, 0.1, 2e-4);
    assert_eq!(flips(&o, 2, 1.0).len(), 5);
    let o = go("esp32", "void a(void *p) { TickType_t w = xTaskGetTickCount(); while (1) { gpio_set_level(2, !gpio_get_level(2)); ets_delay_us(3000); vTaskDelayUntil(&w, pdMS_TO_TICKS(50)); } } void app_main(void) { gpio_set_direction(2, GPIO_MODE_OUTPUT); xTaskCreate(a, \"a\", 2048, NULL, 5, NULL); }", 1.0);
    let t = flips(&o, 2, 1.0);
    assert_eq!(t.len(), 19);
    every(&t, 0.05, 1e-3)
}
#[test]
fn wrong_vectors_and_notes() {
    let c = parts::get("atmega328p").unwrap().chip.clone().unwrap();
    let q = |s: &str| run(&c, &Input { code: s.into(), end: 0.01, ..Default::default() });
    let e = q("ISR(TIMER1_COMPA) { }\nint main(void) { }").error.unwrap();
    assert!(e.0.contains("TIMER1_COMPA") && e.1 == 1, "{e:?}");
    let o = q("int main(void) { TCCR1B = 1; TIMSK1 = 0; OCR0A = 3; EIMSK = 0; UBRR0 = 1; SPCR = 0x50; }");
    assert_eq!(o.notes.len(), 1, "{:?}", o.notes);
    assert!(o.notes[0].1.contains("SPCR"))
}
#[test]
fn heavy_programs_stay_fast() {
    let t0 = std::time::Instant::now();
    for (chip, code) in [("atmega328p", "volatile long n; ISR(TIMER2_COMPA_vect) { n++; } int main(void) { TCCR2A = 2; TCCR2B = 1; OCR2A = 199; TIMSK2 = 2; sei(); while (1) { if (n > 1000) n = 0; } }"), ("atmega328p", "int main(void) { TCCR1B = 5; while (1) { while (!(TIFR1 & 1)); TIFR1 = 1; } }"), ("atmega328p", "void setup() { EIMSK = 1; EICRA = 2; PCICR = 4; PCMSK2 = 255; } ISR(INT0_vect) {} ISR(PCINT2_vect) {} void loop() { PORTB = PIND; }"), ("pic16f877a", "void __interrupt() isr(void) { TMR0IF = 0; } void main(void) { OPTION_REG = 8; INTCON = 0xA0; while (1); }"), ("esp32", "void a(void *p) { while (1) {} } void setup() { xTaskCreate(a, \"a\", 999, NULL, 1, NULL); } void loop() {}"), ("stm32f103", "int main(void) { RCC->APB2ENR = 16; while (1) { while (GPIOC->IDR & 1) ; } }")] { let t = std::time::Instant::now(); with(chip, code, 2.0, wave(2, 0.01, 2.0)); println!("{chip}: {:.2} s  {}", t.elapsed().as_secs_f64(), &code[..60]); assert!(t.elapsed().as_secs() < 8, "{code}") }
    assert!(t0.elapsed().as_secs() < 30)
}
#[test]
fn starter_programs_do_what_they_say() {
    cs_core::util::set_lang(cs_core::util::Lang::Es);
    let code = |chip: &str, name: &str| {
        let c = parts::get(chip).unwrap().chip.clone().unwrap();
        (c.sketches)().into_iter().find(|s| s.0.contains(name)).unwrap_or_else(|| panic!("{chip} {name}")).1
    };
    for (chip, name, pin, dt, tol) in [
        ("atmega328p", "CTC", 13, 0.1, 1e-6),
        ("attiny85", "Timer 1", 0, 0.04992, 1e-6),
        ("pic16f877a", "TMR0", 8, 0.1, 2e-3),
        ("stm32f103", "GPIO", 45, 0.2, 1e-5),
        ("esp32", "hardware", 2, 0.1, 1e-6),
        ("esp32", "FreeRTOS", 2, 0.1, 2e-4),
    ] {
        let o = go(chip, &code(chip, name), 1.0);
        let t = flips(&o, pin, 1.0);
        assert!(t.len() > 3 && o.notes.is_empty(), "{chip} {name}: {t:?} {:?}", o.notes);
        every(&t, dt, tol)
    }
    let o = go("atmega328p", &code("atmega328p", "PWM con"), 0.1);
    assert!(o.pins[&6].iter().any(|x| matches!(x.1, Drive::Pwm(d, f) if f == 976.5625 && d == 16.0 / 256.0)));
    let o = go("atmega328p", &code("atmega328p", "UART"), 0.35);
    assert_eq!(text(&o), "Hola|Hola|Hola|Hola");
    let o = with("atmega328p", &code("atmega328p", "INT0"), 1.0, wave(2, 0.1, 1.0));
    assert_eq!(flips(&o, 13, 1.0).len(), 10)
}
