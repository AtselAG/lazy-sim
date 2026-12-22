void __delay_ms(unsigned long ms) { delay(ms); }
void __delay_us(unsigned long us) { delayMicroseconds(us); }
void NOP() { delayMicroseconds(1); }
void CLRWDT() {}
void ei() { INTCONbits.GIE = 1; }
void di() { INTCONbits.GIE = 0; }
