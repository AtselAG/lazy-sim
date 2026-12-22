enum { GPIO_MODE_DISABLE = 0, GPIO_MODE_INPUT = 1, GPIO_MODE_OUTPUT = 2, GPIO_MODE_INPUT_OUTPUT = 3, GPIO_PULLUP_ONLY = 0, GPIO_PULLDOWN_ONLY = 1, GPIO_PULLUP_PULLDOWN = 2, GPIO_FLOATING = 3, GPIO_PULLUP_DISABLE = 0, GPIO_PULLUP_ENABLE = 1, GPIO_PULLDOWN_DISABLE = 0, GPIO_PULLDOWN_ENABLE = 1, GPIO_INTR_DISABLE = 0, ESP_OK = 0, pdTRUE = 1, pdFALSE = 0, portMAX_DELAY = 0x7fffffff, pdPASS = 1, pdFAIL = 0, configTICK_RATE_HZ = 1000 / CS_TICK, portTICK_PERIOD_MS = CS_TICK, portTICK_RATE_MS = CS_TICK, tskIDLE_PRIORITY = 0, configMINIMAL_STACK_SIZE = 768, tskNO_AFFINITY = 0, ADC_11db = 3, ADC_0db = 0 };
typedef int gpio_num_t; typedef int esp_err_t; typedef unsigned long TickType_t; typedef int gpio_mode_t; typedef int hw_timer_t; typedef int TaskHandle_t; typedef int BaseType_t; typedef unsigned int UBaseType_t; typedef int portMUX_TYPE;
#define ARDUINO_ISR_ATTR
#define portMUX_INITIALIZER_UNLOCKED 0
void portENTER_CRITICAL(portMUX_TYPE *m) { noInterrupts(); }
void portEXIT_CRITICAL(portMUX_TYPE *m) { interrupts(); }
void portENTER_CRITICAL_ISR(portMUX_TYPE *m) {}
void portEXIT_CRITICAL_ISR(portMUX_TYPE *m) {}
typedef struct { uint64_t pin_bit_mask; int mode; int pull_up_en; int pull_down_en; int intr_type; } gpio_config_t;
int gpio_reset_pin(int p) { return 0; }
void gpio_pad_select_gpio(int p) {}
int gpio_set_direction(int p, int m) { pinMode(p, m >= 2 ? 1 : 0); return 0; }
int gpio_set_pull_mode(int p, int m) { pinMode(p, m == 0 ? 2 : 0); return 0; }
int gpio_config(gpio_config_t *c) { for (int i = 0; i < 40; i++) if ((c->pin_bit_mask >> i) & 1) pinMode(i, c->mode >= 2 ? 1 : c->pull_up_en ? 2 : 0); return 0; }
int gpio_set_level(int p, int v) { digitalWrite(p, v); return 0; }
int gpio_get_level(int p) { return digitalRead(p); }
void vTaskDelay(unsigned long k) { delay(k * CS_TICK); }
void vTaskDelayUntil(TickType_t *last, TickType_t k) { *last += k; long d = *last * CS_TICK - millis(); delay(d > 0 ? d : 0); }
TickType_t xTaskGetTickCount() { return millis() / CS_TICK; }
void taskYIELD() { delay(0); }
unsigned long pdMS_TO_TICKS(unsigned long ms) { return ms / CS_TICK; }
int64_t esp_timer_get_time() { return micros(); }
void ets_delay_us(unsigned long us) { delayMicroseconds(us); }
void esp_rom_delay_us(unsigned long us) { delayMicroseconds(us); }
void analogSetAttenuation(int a) {}
void analogSetPinAttenuation(int p, int a) {}
void ledcDetachPin(int p) { noTone(p); }
int touchRead(int p) { return 70; }
struct EspClass { uint32_t getFreeHeap() { return 290000; } uint32_t getCpuFreqMHz() { return 240; } uint32_t getHeapSize() { return 327680; } uint32_t getFlashChipSize() { return 4194304; } int getChipRevision() { return 3; } const char *getChipModel() { return "ESP32"; } uint32_t getChipId() { return 0x123456; } void wdtFeed() {} };
EspClass ESP;
