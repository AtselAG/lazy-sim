//! Sensors on the I2C bus, read with their usual libraries and register by register.
use cs_core::parts::{self, Dev};
use cs_mcu::{run, Input, Output};

fn go(chip: &str, dev: Dev, code: &str) -> Output {
    let c = parts::get(chip).unwrap().chip.clone().unwrap();
    let o = run(&c, &Input { code: code.into(), end: 3.0, devs: vec![dev], ..Default::default() });
    assert!(o.error.is_none(), "{:?}", o.error);
    o
}
fn lines(o: &Output) -> Vec<&str> {
    o.serial.iter().map(|s| s.1.as_str()).collect()
}
fn dev(chip: &str, kind: &'static str, addr: i64, v: [f64; 7]) -> Dev {
    let (sda, scl) = parts::get(chip).unwrap().chip.clone().unwrap().i2c;
    Dev::I2c { kind, sda, scl, addr, v }
}
const MOVE: [f64; 7] = [0.5, -1.0, 0.25, 90.0, -45.0, 10.0, 31.0];

#[test]
fn mpu6050_by_registers() {
    let code = "#include <Wire.h>
void setup() {
  Serial.begin(9600); Wire.begin();
  Wire.beginTransmission(0x68); Wire.write(0x3B); Serial.println(Wire.endTransmission(false));
  Wire.requestFrom(0x68, 2, true); Serial.println(Wire.read() << 8 | Wire.read());
  Wire.beginTransmission(0x68); Wire.write(0x6B); Wire.write(0); Wire.endTransmission(true);
  Wire.beginTransmission(0x68); Wire.write(0x3B); Wire.endTransmission(false);
  Serial.println(Wire.requestFrom(0x68, 14, true));
  for (int i = 0; i < 7; i++) { int16_t v = Wire.read() << 8 | Wire.read(); Serial.println(v); }
  Serial.println(Wire.read());
  Wire.beginTransmission(0x50); Serial.println(Wire.endTransmission());
}
void loop() {}";
    let o = go("atmega328p", dev("atmega328p", "mpu6050", 0x68, MOVE), code);
    let l = lines(&o);
    assert_eq!(l, ["0", "0", "14", "8192", "-16384", "4096", "-1880", "11790", "-5895", "1310", "-1", "2"]);
    assert!(o.notes.iter().any(|n| n.1.contains("0x6B")))
}
#[test]
fn mpu6050_libraries() {
    let code = "#include <Adafruit_MPU6050.h>
#include <Adafruit_Sensor.h>
#include <Wire.h>
Adafruit_MPU6050 mpu;
void setup() {
  Serial.begin(115200);
  if (!mpu.begin()) { Serial.println(\"no\"); while (1) delay(10); }
  mpu.setAccelerometerRange(MPU6050_RANGE_8_G); mpu.setGyroRange(MPU6050_RANGE_500_DEG); mpu.setFilterBandwidth(MPU6050_BAND_21_HZ);
  sensors_event_t a, g, temp; mpu.getEvent(&a, &g, &temp);
  Serial.println(a.acceleration.x, 2); Serial.println(a.acceleration.y, 2); Serial.println(g.gyro.x, 2); Serial.println(temp.temperature, 1);
}
void loop() {}";
    for chip in ["atmega328p", "esp32"] {
        let o = go(chip, dev(chip, "mpu6050", 0x68, MOVE), code);
        assert_eq!(lines(&o), ["4.90", "-9.81", "1.57", "31.0"], "{chip}")
    }
    let code = "#include \"I2Cdev.h\"
#include \"MPU6050.h\"
MPU6050 acc; int16_t ax, ay, az, gx, gy, gz;
void setup() { Wire.begin(); Serial.begin(9600); acc.initialize(); Serial.println(acc.testConnection() ? \"ok\" : \"mal\"); acc.getMotion6(&ax, &ay, &az, &gx, &gy, &gz); Serial.print(ax); Serial.print(' '); Serial.println(gz); }
void loop() {}";
    let o = go("atmega328p", dev("atmega328p", "mpu6050", 0x68, MOVE), code);
    assert_eq!(lines(&o), ["ok", "8192 1310"])
}
#[test]
fn bmp280_library() {
    let code = "#include <Adafruit_BMP280.h>
Adafruit_BMP280 bmp;
void setup() { Serial.begin(9600); if (!bmp.begin(0x76)) { Serial.println(\"no\"); return; }
  Serial.println(bmp.readTemperature(), 1); Serial.println(bmp.readPressure() / 100, 0); Serial.println(bmp.readAltitude(1013.25), 0); }
void loop() {}";
    for chip in ["atmega328p", "esp32"] {
        let o = go(chip, dev(chip, "bmp280", 0x76, [24.0, 900.0, 0.0, 0.0, 0.0, 0.0, 0.0]), code);
        let n: Vec<f64> = lines(&o).iter().map(|s| s.parse().unwrap()).collect();
        assert!(
            (n[0] - 24.0).abs() <= 0.1 && (n[1] - 900.0).abs() <= 1.0 && (n[2] - 989.0).abs() < 10.0,
            "{chip} {n:?}"
        )
    }
    // on another address nobody answers
    let o = go("atmega328p", dev("atmega328p", "bmp280", 0x77, [0.0; 7]), code);
    assert_eq!(lines(&o), ["no"])
}
#[test]
fn ds1307_clock() {
    let v = [58.0, 59.0, 23.0, 28.0, 2.0, 28.0, 0.0];
    let code = "#include <RTClib.h>
RTC_DS1307 rtc;
void setup() { Serial.begin(9600); rtc.begin(); }
void loop() { DateTime n = rtc.now(); char b[24]; sprintf(b, \"%04d-%02d-%02d %02d:%02d:%02d %d\", n.year(), n.month(), n.day(), n.hour(), n.minute(), n.second(), n.dayOfTheWeek()); Serial.println(b); delay(1000); }";
    let o = go("atmega328p", dev("atmega328p", "ds1307", 0x68, v), code);
    // 2028 is a leap year, and the 29th of February was a Tuesday
    assert_eq!(lines(&o)[..3], ["2028-02-28 23:59:58 1", "2028-02-28 23:59:59 1", "2028-02-29 00:00:00 2"]);
    let code = "#include <RTClib.h>
RTC_DS1307 rtc;
void setup() { Serial.begin(9600); rtc.begin(); rtc.adjust(DateTime(2026, 12, 31, 23, 59, 59)); delay(1500); DateTime n = rtc.now(); Serial.println(n.year()); Serial.println(n.unixtime()); }
void loop() {}";
    let o = go("atmega328p", dev("atmega328p", "ds1307", 0x68, v), code);
    assert_eq!(lines(&o), ["2027", "1798761600"])
}
