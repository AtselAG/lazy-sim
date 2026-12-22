void _delay_ms(double ms) { delayMicroseconds(ms * 1000); }
void _delay_us(double us) { delayMicroseconds(us); }
int _BV(int n) { return 1 << n; }
void wdt_reset() {}
void wdt_disable() {}
unsigned long bit(int n) { return 1UL << n; }
#define bit_is_set(r, b) ((r) & (1 << (b)))
#define bit_is_clear(r, b) (!((r) & (1 << (b))))
#define loop_until_bit_is_set(r, b) while (bit_is_clear(r, b))
#define loop_until_bit_is_clear(r, b) while (bit_is_set(r, b))
