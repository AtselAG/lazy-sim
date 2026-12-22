#define GPIOA ((GPIO_TypeDef *)0x40010800)
#define GPIOB ((GPIO_TypeDef *)0x40010C00)
#define GPIOC ((GPIO_TypeDef *)0x40011000)
#define RCC ((RCC_TypeDef *)0x40021000)
#define FLASH ((FLASH_TypeDef *)0x40022000)
int cs_port(GPIO_TypeDef *p) { return ((int)p - 0x40010800) / 0x400 * 16; }
enum { GPIO_PIN_RESET = 0, GPIO_PIN_SET = 1, GPIO_MODE_INPUT = 0, GPIO_MODE_OUTPUT_PP = 1, GPIO_MODE_OUTPUT_OD = 17, GPIO_MODE_AF_PP = 2, GPIO_MODE_ANALOG = 3, GPIO_NOPULL = 0, GPIO_PULLUP = 1, GPIO_PULLDOWN = 2, GPIO_SPEED_FREQ_LOW = 2, GPIO_SPEED_FREQ_MEDIUM = 1, GPIO_SPEED_FREQ_HIGH = 3, HAL_OK = 0 };
typedef int GPIO_PinState; typedef int HAL_StatusTypeDef;
typedef struct { uint32_t Pin; uint32_t Mode; uint32_t Pull; uint32_t Speed; } GPIO_InitTypeDef;
const uint32_t GPIO_PIN_0 = 1, GPIO_PIN_1 = 2, GPIO_PIN_2 = 4, GPIO_PIN_3 = 8, GPIO_PIN_4 = 16, GPIO_PIN_5 = 32, GPIO_PIN_6 = 64, GPIO_PIN_7 = 128, GPIO_PIN_8 = 256, GPIO_PIN_9 = 512, GPIO_PIN_10 = 1024, GPIO_PIN_11 = 2048, GPIO_PIN_12 = 4096, GPIO_PIN_13 = 8192, GPIO_PIN_14 = 16384, GPIO_PIN_15 = 32768;
void HAL_Init() {}
void SystemClock_Config() {}
void __HAL_RCC_GPIOA_CLK_ENABLE() { RCC->APB2ENR |= 4; }
void __HAL_RCC_GPIOB_CLK_ENABLE() { RCC->APB2ENR |= 8; }
void __HAL_RCC_GPIOC_CLK_ENABLE() { RCC->APB2ENR |= 16; }
void __HAL_RCC_GPIOD_CLK_ENABLE() {}
void HAL_Delay(uint32_t ms) { delay(ms); }
uint32_t HAL_GetTick() { return millis(); }
void HAL_GPIO_Init(GPIO_TypeDef *port, GPIO_InitTypeDef *c) { int p = cs_port(port); for (int i = 0; i < 16; i++) if ((c->Pin >> i) & 1) pinMode(p + i, (c->Mode & 15) == 1 || (c->Mode & 15) == 2 ? 1 : c->Pull == 1 ? 2 : 0); }
void HAL_GPIO_WritePin(GPIO_TypeDef *port, uint32_t pin, int v) { int p = cs_port(port); for (int i = 0; i < 16; i++) if ((pin >> i) & 1) digitalWrite(p + i, v); }
int HAL_GPIO_ReadPin(GPIO_TypeDef *port, uint32_t pin) { int p = cs_port(port); for (int i = 0; i < 16; i++) if ((pin >> i) & 1) return digitalRead(p + i); return 0; }
void HAL_GPIO_TogglePin(GPIO_TypeDef *port, uint32_t pin) { int p = cs_port(port); for (int i = 0; i < 16; i++) if ((pin >> i) & 1) digitalWrite(p + i, !digitalRead(p + i)); }
void Error_Handler() { while (1); }
void __disable_irq() { noInterrupts(); }
void __enable_irq() { interrupts(); }
