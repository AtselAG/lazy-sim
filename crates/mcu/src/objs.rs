//! Libraries. A class is a row in `CLASSES`, its methods are rows in `METHODS`, and its behaviour is an arm
//! in `Vm::method`. Return codes as in `api`, plus t = prints its argument, s String, c char, k constant.
pub type Class = u8;
pub const SERIAL: Class = 0;
pub const SERVO: Class = 1;
pub const LCD: Class = 2;
pub const LCDI2C: Class = 3;
pub const OLED: Class = 4;
pub const NEO: Class = 5;
pub const DHT: Class = 6;
pub const STEPPER: Class = 7;
pub const KEYPAD: Class = 8;
pub const EEPROM: Class = 9;
pub const WIRE: Class = 10;
pub const SPI: Class = 11;
pub const ACCEL: Class = 12;
pub const BITS: Class = 13;
/// Register blocks of an STM32, only used through a pointer.
pub const GPIO: Class = 14;
pub const RCC: Class = 15;
pub const FLASH: Class = 16;
/// name, fewest and most constructor values, reminder
const CLASSES: &[(&str, usize, usize, &str)] = &[
    ("SoftwareSerial", 0, 3, "(rx, tx)"),
    ("Servo", 0, 0, ""),
    ("LiquidCrystal", 6, 11, "(rs, en, d4, d5, d6, d7)"),
    ("LiquidCrystal_I2C", 3, 3, "(0x27, 16, 2)"),
    ("Adafruit_SSD1306", 0, 6, "(128, 64, &Wire, -1)"),
    ("Adafruit_NeoPixel", 2, 3, "(n, pin, NEO_GRB + NEO_KHZ800)"),
    ("DHT", 2, 3, "(pin, DHT22)"),
    ("Stepper", 3, 5, "(pasos, p1, p2, p3, p4)"),
    ("Keypad", 5, 5, "(makeKeymap(k), filas, cols, 4, 4)"),
    ("EEPROMClass", 0, 0, ""),
    ("TwoWire", 0, 1, ""),
    ("SPIClass", 0, 1, ""),
    ("AccelStepper", 1, 6, "(AccelStepper::DRIVER, step, dir)"),
    ("(bits)", 0, 0, ""),
    ("GPIO_TypeDef", 0, 0, ""),
    ("RCC_TypeDef", 0, 0, ""),
    ("FLASH_TypeDef", 0, 0, ""),
];
pub const SINGLETONS: &[(&str, Class)] = &[
    ("Serial", SERIAL),
    ("Serial1", SERIAL),
    ("Serial2", SERIAL),
    ("EEPROM", EEPROM),
    ("Wire", WIRE),
    ("SPI", SPI),
];
pub fn class(n: &str) -> Option<Class> {
    if n == "HardwareSerial" {
        return Some(SERIAL);
    }
    CLASSES.iter().position(|c| c.0 == n).map(|x| x as Class)
}
pub fn name(c: Class) -> &'static str {
    CLASSES[c as usize].0
}
pub fn ctor(c: Class) -> (usize, usize) {
    let x = CLASSES[c as usize];
    (x.1, x.2)
}
pub fn ctor_help(c: Class) -> &'static str {
    CLASSES[c as usize].3
}
type M = (Class, &'static str, usize, usize, char);
const TEXT: &[(&str, usize, usize, char)] =
    &[("print", 1, 2, 't'), ("println", 0, 2, 't'), ("write", 1, 2, 'i'), ("printf", 1, 20, 'i')];
const METHODS: &[M] = &[
    (SERIAL, "begin", 0, 4, 'v'),
    (SERIAL, "end", 0, 0, 'v'),
    (SERIAL, "flush", 0, 0, 'v'),
    (SERIAL, "available", 0, 0, 'i'),
    (SERIAL, "read", 0, 0, 'i'),
    (SERIAL, "peek", 0, 0, 'i'),
    (SERIAL, "parseInt", 0, 0, 'l'),
    (SERIAL, "parseFloat", 0, 0, 'f'),
    (SERIAL, "readString", 0, 0, 's'),
    (SERIAL, "readStringUntil", 1, 1, 's'),
    (SERIAL, "readBytes", 2, 2, 'i'),
    (SERIAL, "readBytesUntil", 3, 3, 'i'),
    (SERIAL, "setTimeout", 1, 1, 'v'),
    (SERIAL, "listen", 0, 0, 'v'),
    (SERIAL, "availableForWrite", 0, 0, 'i'),
    (SERVO, "attach", 1, 3, 'i'),
    (SERVO, "write", 1, 1, 'v'),
    (SERVO, "writeMicroseconds", 1, 1, 'v'),
    (SERVO, "read", 0, 0, 'i'),
    (SERVO, "readMicroseconds", 0, 0, 'i'),
    (SERVO, "attached", 0, 0, 'b'),
    (SERVO, "detach", 0, 0, 'v'),
    (SERVO, "setPeriodHertz", 1, 1, 'v'),
    (LCD, "begin", 2, 3, 'v'),
    (LCD, "clear", 0, 0, 'v'),
    (LCD, "home", 0, 0, 'v'),
    (LCD, "setCursor", 2, 2, 'v'),
    (LCD, "display", 0, 0, 'v'),
    (LCD, "noDisplay", 0, 0, 'v'),
    (LCD, "cursor", 0, 0, 'v'),
    (LCD, "noCursor", 0, 0, 'v'),
    (LCD, "blink", 0, 0, 'v'),
    (LCD, "noBlink", 0, 0, 'v'),
    (LCD, "scrollDisplayLeft", 0, 0, 'v'),
    (LCD, "scrollDisplayRight", 0, 0, 'v'),
    (LCD, "autoscroll", 0, 0, 'v'),
    (LCD, "noAutoscroll", 0, 0, 'v'),
    (LCD, "leftToRight", 0, 0, 'v'),
    (LCD, "rightToLeft", 0, 0, 'v'),
    (LCD, "createChar", 2, 2, 'v'),
    (LCDI2C, "init", 0, 2, 'v'),
    (LCDI2C, "begin", 0, 3, 'v'),
    (LCDI2C, "backlight", 0, 0, 'v'),
    (LCDI2C, "noBacklight", 0, 0, 'v'),
    (LCDI2C, "setBacklight", 1, 1, 'v'),
    (LCDI2C, "clear", 0, 0, 'v'),
    (LCDI2C, "home", 0, 0, 'v'),
    (LCDI2C, "setCursor", 2, 2, 'v'),
    (LCDI2C, "display", 0, 0, 'v'),
    (LCDI2C, "noDisplay", 0, 0, 'v'),
    (LCDI2C, "cursor", 0, 0, 'v'),
    (LCDI2C, "noCursor", 0, 0, 'v'),
    (LCDI2C, "blink", 0, 0, 'v'),
    (LCDI2C, "noBlink", 0, 0, 'v'),
    (LCDI2C, "scrollDisplayLeft", 0, 0, 'v'),
    (LCDI2C, "scrollDisplayRight", 0, 0, 'v'),
    (LCDI2C, "createChar", 2, 2, 'v'),
    (OLED, "begin", 0, 4, 'b'),
    (OLED, "clearDisplay", 0, 0, 'v'),
    (OLED, "display", 0, 0, 'v'),
    (OLED, "setCursor", 2, 2, 'v'),
    (OLED, "setTextSize", 1, 2, 'v'),
    (OLED, "setTextColor", 1, 2, 'v'),
    (OLED, "setTextWrap", 1, 1, 'v'),
    (OLED, "cp437", 1, 1, 'v'),
    (OLED, "setRotation", 1, 1, 'v'),
    (OLED, "dim", 1, 1, 'v'),
    (OLED, "fillScreen", 1, 1, 'v'),
    (OLED, "width", 0, 0, 'i'),
    (OLED, "height", 0, 0, 'i'),
    (OLED, "getCursorX", 0, 0, 'i'),
    (OLED, "getCursorY", 0, 0, 'i'),
    (OLED, "drawPixel", 3, 3, 'v'),
    (OLED, "drawLine", 5, 5, 'v'),
    (OLED, "drawFastHLine", 4, 4, 'v'),
    (OLED, "drawFastVLine", 4, 4, 'v'),
    (OLED, "drawRect", 5, 5, 'v'),
    (OLED, "fillRect", 5, 5, 'v'),
    (OLED, "drawRoundRect", 6, 6, 'v'),
    (OLED, "fillRoundRect", 6, 6, 'v'),
    (OLED, "drawCircle", 4, 4, 'v'),
    (OLED, "fillCircle", 4, 4, 'v'),
    (OLED, "drawTriangle", 7, 7, 'v'),
    (OLED, "fillTriangle", 7, 7, 'v'),
    (OLED, "drawBitmap", 6, 7, 'v'),
    (OLED, "invertDisplay", 1, 1, 'v'),
    (NEO, "begin", 0, 0, 'v'),
    (NEO, "show", 0, 0, 'v'),
    (NEO, "setPixelColor", 2, 4, 'v'),
    (NEO, "getPixelColor", 1, 1, 'u'),
    (NEO, "setBrightness", 1, 1, 'v'),
    (NEO, "clear", 0, 0, 'v'),
    (NEO, "numPixels", 0, 0, 'i'),
    (NEO, "Color", 3, 4, 'u'),
    (NEO, "ColorHSV", 1, 3, 'u'),
    (NEO, "gamma32", 1, 1, 'u'),
    (NEO, "fill", 0, 3, 'v'),
    (NEO, "updateLength", 1, 1, 'v'),
    (DHT, "begin", 0, 1, 'v'),
    (DHT, "readTemperature", 0, 2, 'f'),
    (DHT, "readHumidity", 0, 1, 'f'),
    (DHT, "computeHeatIndex", 2, 3, 'f'),
    (STEPPER, "setSpeed", 1, 1, 'v'),
    (STEPPER, "step", 1, 1, 'v'),
    (KEYPAD, "getKey", 0, 0, 'c'),
    (KEYPAD, "waitForKey", 0, 0, 'c'),
    (KEYPAD, "isPressed", 1, 1, 'b'),
    (KEYPAD, "setDebounceTime", 1, 1, 'v'),
    (KEYPAD, "setHoldTime", 1, 1, 'v'),
    (EEPROM, "begin", 0, 1, 'b'),
    (EEPROM, "commit", 0, 0, 'b'),
    (EEPROM, "end", 0, 0, 'v'),
    (EEPROM, "read", 1, 1, 'i'),
    (EEPROM, "write", 2, 2, 'v'),
    (EEPROM, "update", 2, 2, 'v'),
    (EEPROM, "length", 0, 0, 'i'),
    (EEPROM, "put", 2, 2, 'v'),
    (EEPROM, "get", 2, 2, 'v'),
    (WIRE, "begin", 0, 4, 'b'),
    (WIRE, "setSDA", 1, 1, 'v'),
    (WIRE, "setSCL", 1, 1, 'v'),
    (WIRE, "setClock", 1, 1, 'v'),
    (WIRE, "beginTransmission", 1, 1, 'v'),
    (WIRE, "write", 1, 2, 'i'),
    (WIRE, "endTransmission", 0, 1, 'i'),
    (WIRE, "requestFrom", 2, 3, 'i'),
    (WIRE, "available", 0, 0, 'i'),
    (WIRE, "read", 0, 0, 'i'),
    (SPI, "begin", 0, 4, 'v'),
    (SPI, "end", 0, 0, 'v'),
    (SPI, "transfer", 1, 1, 'i'),
    (SPI, "setClockDivider", 1, 1, 'v'),
    (SPI, "setBitOrder", 1, 1, 'v'),
    (SPI, "setDataMode", 1, 1, 'v'),
    (ACCEL, "setMaxSpeed", 1, 1, 'v'),
    (ACCEL, "setAcceleration", 1, 1, 'v'),
    (ACCEL, "setSpeed", 1, 1, 'v'),
    (ACCEL, "moveTo", 1, 1, 'v'),
    (ACCEL, "move", 1, 1, 'v'),
    (ACCEL, "run", 0, 0, 'b'),
    (ACCEL, "runSpeed", 0, 0, 'b'),
    (ACCEL, "runToPosition", 0, 0, 'v'),
    (ACCEL, "runToNewPosition", 1, 1, 'v'),
    (ACCEL, "distanceToGo", 0, 0, 'l'),
    (ACCEL, "currentPosition", 0, 0, 'l'),
    (ACCEL, "targetPosition", 0, 0, 'l'),
    (ACCEL, "setCurrentPosition", 1, 1, 'v'),
    (ACCEL, "stop", 0, 0, 'v'),
    (ACCEL, "speed", 0, 0, 'f'),
    (ACCEL, "isRunning", 0, 0, 'b'),
    (ACCEL, "enableOutputs", 0, 0, 'v'),
    (ACCEL, "disableOutputs", 0, 0, 'v'),
    (ACCEL, "setPinsInverted", 1, 5, 'v'),
    (ACCEL, "setEnablePin", 0, 1, 'v'),
];
/// (method number, fewest values, most values, return code)
pub fn method(c: Class, n: &str) -> Option<(u16, usize, usize, char)> {
    if matches!(c, SERIAL | LCD | LCDI2C | OLED) {
        if let Some((i, m)) = TEXT.iter().enumerate().find(|m| m.1 .0 == n) {
            return Some((i as u16, m.1, m.2, m.3));
        }
    }
    METHODS
        .iter()
        .enumerate()
        .find(|m| m.1 .0 == c && m.1 .1 == n)
        .map(|(i, m)| (100 + i as u16, m.2, m.3, m.4))
}
/// Names of the methods of a class, to suggest one.
pub fn names(c: Class) -> impl Iterator<Item = &'static str> {
    let print = matches!(c, SERIAL | LCD | LCDI2C | OLED);
    let text = TEXT.iter().map(|m| m.0).filter(move |_| print);
    text.chain(METHODS.iter().filter(move |m| m.0 == c).map(|m| m.1))
}
pub fn method_name(m: u16) -> &'static str {
    if m < 100 {
        TEXT[m as usize].0
    } else {
        METHODS[m as usize - 100].1
    }
}
const STRS: &[(&str, usize, usize, char)] = &[
    ("length", 0, 0, 'i'),
    ("charAt", 1, 1, 'c'),
    ("substring", 1, 2, 's'),
    ("indexOf", 1, 2, 'i'),
    ("lastIndexOf", 1, 1, 'i'),
    ("toInt", 0, 0, 'l'),
    ("toFloat", 0, 0, 'f'),
    ("toUpperCase", 0, 0, 'v'),
    ("toLowerCase", 0, 0, 'v'),
    ("trim", 0, 0, 'v'),
    ("startsWith", 1, 1, 'b'),
    ("endsWith", 1, 1, 'b'),
    ("replace", 2, 2, 'v'),
    ("equals", 1, 1, 'b'),
    ("equalsIgnoreCase", 1, 1, 'b'),
    ("c_str", 0, 0, 'p'),
    ("concat", 1, 1, 'v'),
    ("remove", 1, 2, 'v'),
    ("setCharAt", 2, 2, 'v'),
    ("reserve", 1, 1, 'v'),
    ("isEmpty", 0, 0, 'b'),
    ("compareTo", 1, 1, 'i'),
    ("toDouble", 0, 0, 'f'),
    ("toCharArray", 2, 3, 'v'),
    ("getBytes", 2, 3, 'v'),
];
pub fn str_method(n: &str) -> Option<(u16, usize, usize, char)> {
    STRS.iter().enumerate().find(|m| m.1 .0 == n).map(|(i, m)| (i as u16, m.1, m.2, m.3))
}
pub fn str_name(m: u16) -> &'static str {
    STRS[m as usize].0
}
