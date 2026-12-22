enum { GPIO_IN = 0, GPIO_OUT = 1, GPIO_FUNC_PWM = 4, GPIO_FUNC_SIO = 5, GPIO_IRQ_EDGE_FALL = 4, GPIO_IRQ_EDGE_RISE = 8 };
int cs_adc = 0; int cs_wrap[40]; 
bool stdio_init_all() { return true; }
void gpio_init(uint p) { pinMode(p, 0); }
void gpio_set_dir(uint p, bool o) { pinMode(p, o ? 1 : 0); }
void gpio_put(uint p, bool v) { digitalWrite(p, v); }
bool gpio_get(uint p) { return digitalRead(p); }
void gpio_pull_up(uint p) { pinMode(p, 2); }
void gpio_pull_down(uint p) {}
void gpio_disable_pulls(uint p) { pinMode(p, 0); }
void sleep_ms(uint ms) { delay(ms); }
void sleep_us(uint us) { delayMicroseconds(us); }
void busy_wait_us(uint us) { delayMicroseconds(us); }
void tight_loop_contents() { delayMicroseconds(1); }
uint64_t time_us_64() { return micros(); }
uint time_us_32() { return micros(); }
void adc_init() {}
void adc_gpio_init(uint p) {}
void adc_select_input(uint n) { cs_adc = n; }
uint16_t adc_read() { analogReadResolution(12); int v = analogRead(26 + cs_adc); analogReadResolution(10); return v; }
void gpio_set_function(uint p, uint f) {}
uint pwm_gpio_to_slice_num(uint p) { return p / 2; }
void pwm_set_wrap(uint s, uint w) { cs_wrap[s * 2] = w; cs_wrap[s * 2 + 1] = w; }
void pwm_set_enabled(uint s, bool e) {}
void pwm_set_gpio_level(uint p, uint l) { analogWrite(p, cs_wrap[p] ? l * 255 / cs_wrap[p] : l); }
