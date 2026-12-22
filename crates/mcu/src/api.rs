//! Functions a program can call directly. To add one: list it here and give it an arm in `Vm::api`.
//! Return codes: v void, b bool, i int, l 32-bit, u unsigned 32-bit, f float, p char*, n same type as the arguments.
use cs_core::util::t;
macro_rules! builtins { ($($n:ident $lo:literal $hi:literal $r:literal,)*) => {
    #[allow(non_camel_case_types)] #[derive(Clone, Copy, Debug, PartialEq)] pub enum B { $($n),* }
    const TABLE: &[(&str, B, usize, usize, char)] = &[$((stringify!($n), B::$n, $lo, $hi, $r)),*];
} }
builtins! {
    pinMode 2 2 'v', digitalWrite 2 2 'v', digitalRead 1 1 'i', analogRead 1 1 'i', analogWrite 2 2 'v', analogReadResolution 1 1 'v', analogWriteResolution 1 1 'v', analogReference 1 1 'v', analogReadMilliVolts 1 1 'u',
    delay 1 1 'v', delayMicroseconds 1 1 'v', millis 0 0 'u', micros 0 0 'u', tone 2 3 'v', noTone 1 1 'v', pulseIn 2 3 'u', shiftOut 4 4 'v', shiftIn 3 3 'i', attachInterrupt 3 3 'v', detachInterrupt 1 1 'v', interrupts 0 0 'v', noInterrupts 0 0 'v', sei 0 0 'v', cli 0 0 'v',
    random 1 2 'l', randomSeed 1 1 'v', rand 0 0 'i', srand 1 1 'v', min 2 2 'n', max 2 2 'n', abs 1 1 'n', fabs 1 1 'f', sqrt 1 1 'f', pow 2 2 'f', sin 1 1 'f', cos 1 1 'f', tan 1 1 'f', asin 1 1 'f', acos 1 1 'f', atan 1 1 'f', atan2 2 2 'f', exp 1 1 'f', log 1 1 'f', log10 1 1 'f', log2 1 1 'f', floor 1 1 'f', ceil 1 1 'f', round 1 1 'l', trunc 1 1 'f', fmod 2 2 'f', hypot 2 2 'f', isnan 1 1 'b', isinf 1 1 'b',
    printf 1 20 'i', puts 1 1 'i', sprintf 2 20 'i', snprintf 3 20 'i', strlen 1 1 'i', strcpy 2 2 'p', strncpy 3 3 'p', strcat 2 2 'p', strcmp 2 2 'i', strncmp 3 3 'i', strchr 2 2 'p', strstr 2 2 'p', atoi 1 1 'i', atol 1 1 'l', atof 1 1 'f', dtostrf 4 4 'p', itoa 3 3 'p', memset 3 3 'v', memcpy 3 3 'v', isdigit 1 1 'b', isalpha 1 1 'b', isalnum 1 1 'b', isspace 1 1 'b', isupper 1 1 'b', islower 1 1 'b', toupper 1 1 'i', tolower 1 1 'i',
    malloc 1 1 'q', calloc 2 2 'q', realloc 2 2 'q', free 1 1 'v', memmove 3 3 'v', isPrintable 1 1 'b', dacWrite 2 2 'v',
    pgm_read_byte 1 1 'i', pgm_read_word 1 1 'u', pgm_read_dword 1 1 'u', pgm_read_float 1 1 'f', ledcAttach 3 3 'b', ledcSetup 3 3 'f', ledcAttachPin 2 2 'v', ledcWrite 2 2 'v', ledcWriteTone 2 2 'v', digitalPinToInterrupt 1 1 'i', constrain 3 3 'n', sq 1 1 'n', ESP_LOGI 2 20 'i', ESP_LOGW 2 20 'i', ESP_LOGE 2 20 'i',
    timerBegin 1 3 'u', timerAttachInterrupt 2 3 'v', timerDetachInterrupt 1 1 'v', timerAlarm 4 4 'v', timerAlarmWrite 3 3 'v', timerAlarmEnable 1 1 'v', timerAlarmDisable 1 1 'v', timerStart 1 1 'v', timerStop 1 1 'v', timerRestart 1 1 'v', timerWrite 2 2 'v', timerRead 1 1 'u', timerReadMicros 1 1 'u', timerReadMillis 1 1 'u', timerEnd 1 1 'v',
    xTaskCreate 6 6 'i', xTaskCreatePinnedToCore 7 7 'i', vTaskDelete 1 1 'v', vTaskSuspend 1 1 'v', vTaskResume 1 1 'v', xTaskGetCurrentTaskHandle 0 0 'i', xPortGetCoreID 0 0 'i',
}
pub fn find(n: &str) -> Option<(B, usize, usize, char)> {
    TABLE.iter().find(|x| x.0 == n).map(|x| (x.1, x.2, x.3, x.4))
}
pub fn names() -> impl Iterator<Item = &'static str> {
    TABLE.iter().map(|x| x.0)
}
/// Functions that only an ESP32 has.
pub fn esp_only(n: &str) -> bool {
    n.starts_with("timer") || n.starts_with("xTask") || n.starts_with("vTask") || n.starts_with("xPort")
}
/// Names people try that need hardware the simulator does not have.
pub fn missing(n: &str) -> Option<&'static str> {
    let any = |p: &[&str]| p.iter().any(|p| n.starts_with(p));
    if any(&["WiFi", "BLE", "Bluetooth", "ble", "esp_wifi"]) {
        Some(t(
            "la red y Bluetooth no existen en el simulador",
            "networking and Bluetooth do not exist in the simulator",
        ))
    } else if any(&[
        "xQueue",
        "uxQueue",
        "QueueHandle",
        "SemaphoreHandle",
        "EventGroup",
        "xSemaphore",
        "vSemaphore",
        "xEventGroup",
        "ulTaskNotify",
        "xTaskNotify",
        "vTaskNotify",
    ]) {
        Some(t("las colas, semáforos y avisos de FreeRTOS no están soportados todavía; usa una variable volatile", "FreeRTOS queues, semaphores and notifications are not supported yet; use a volatile variable"))
    } else if any(&[
        "ADC_",
        "TIM_",
        "UART_",
        "USART_",
        "I2C_Handle",
        "SPI_Handle",
        "RTC_Handle",
        "DMA_",
        "HAL_ADC",
        "HAL_TIM",
        "HAL_UART",
        "HAL_I2C",
        "HAL_SPI",
    ]) {
        Some(t(
            "del HAL de STM32 solo se simulan los pines (HAL_GPIO_…) y HAL_Delay; usa analogRead(), analogWrite() y Serial",
            "of the STM32 HAL only pins (HAL_GPIO_…) and HAL_Delay are simulated; use analogRead(), analogWrite() and Serial",
        ))
    } else if any(&["xTask", "vTask", "xPort"]) {
        Some(t(
            "las tareas de FreeRTOS solo se simulan en el ESP32, y no todas sus funciones",
            "FreeRTOS tasks are only simulated on the ESP32, and not every function",
        ))
    } else if n.starts_with("timer") {
        Some(t(
            "ese temporizador de hardware no se simula aquí; en AVR, PIC y ESP32 sí hay",
            "that hardware timer is not simulated here; AVR, PIC and ESP32 have theirs",
        ))
    } else {
        None
    }
}
pub const CONSTS: &[(&str, i64)] = &[
    ("HIGH", 1),
    ("LOW", 0),
    ("INPUT", 0),
    ("OUTPUT", 1),
    ("INPUT_PULLUP", 2),
    ("INPUT_ANALOG", 0),
    ("LSBFIRST", 0),
    ("MSBFIRST", 1),
    ("CHANGE", 1),
    ("FALLING", 2),
    ("RISING", 3),
    ("DEC", 10),
    ("HEX", 16),
    ("OCT", 8),
    ("BIN", 2),
    ("DEFAULT", 1),
    ("INTERNAL", 3),
    ("EXTERNAL", 0),
    ("A_NULL", 0),
    ("DHT11", 11),
    ("DHT21", 21),
    ("DHT22", 22),
    ("AM2302", 22),
    ("SSD1306_WHITE", 1),
    ("SSD1306_BLACK", 0),
    ("SSD1306_INVERSE", 2),
    ("WHITE", 1),
    ("BLACK", 0),
    ("SSD1306_SWITCHCAPVCC", 2),
    ("SSD1306_EXTERNALVCC", 1),
    ("NEO_GRB", 82),
    ("NEO_RGB", 6),
    ("NEO_GRBW", 210),
    ("NEO_KHZ800", 0),
    ("NEO_KHZ400", 256),
    ("SERIAL_8N1", 6),
    ("NO_KEY", 0),
    ("RAND_MAX", 32767),
    ("DRIVER", 1),
    ("FULL2WIRE", 2),
    ("FULL4WIRE", 4),
    ("HALF4WIRE", 8),
];
