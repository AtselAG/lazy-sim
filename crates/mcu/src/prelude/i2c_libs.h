struct cs_xyz { float x; float y; float z; float roll; float pitch; float heading; };
struct sensors_event_t { cs_xyz acceleration; cs_xyz gyro; float temperature; float pressure; };
void cs_w(int a, int r, int v) { Wire.beginTransmission(a); Wire.write(r); Wire.write(v); Wire.endTransmission(); }
int cs_ask(int a, int r, int n) { Wire.beginTransmission(a); Wire.write(r); if (Wire.endTransmission() != 0) return 0; return Wire.requestFrom(a, n); }
long cs_be() { long h = Wire.read(); long l = Wire.read(); h = (h << 8) | l; return h > 32767 ? h - 65536 : h; }
long cs_le(bool s) { long l = Wire.read(); long h = Wire.read(); h = (h << 8) | l; return s && h > 32767 ? h - 65536 : h; }
enum mpu6050_accel_range_t { MPU6050_RANGE_2_G, MPU6050_RANGE_4_G, MPU6050_RANGE_8_G, MPU6050_RANGE_16_G };
enum mpu6050_gyro_range_t { MPU6050_RANGE_250_DEG, MPU6050_RANGE_500_DEG, MPU6050_RANGE_1000_DEG, MPU6050_RANGE_2000_DEG };
enum mpu6050_bandwidth_t { MPU6050_BAND_260_HZ, MPU6050_BAND_184_HZ, MPU6050_BAND_94_HZ, MPU6050_BAND_44_HZ, MPU6050_BAND_21_HZ, MPU6050_BAND_10_HZ, MPU6050_BAND_5_HZ };
class Adafruit_MPU6050 {
public:
  int a; int ra; int rg;
  bool begin(int addr = 0x68) { a = addr; ra = 0; rg = 0; Wire.begin(); if (cs_ask(a, 0x75, 1) != 1) return false; if (Wire.read() != 0x68) return false; cs_w(a, 0x6B, 0); return true; }
  void setAccelerometerRange(int r) { ra = r; cs_w(a, 0x1C, r << 3); }
  void setGyroRange(int r) { rg = r; cs_w(a, 0x1B, r << 3); }
  void setFilterBandwidth(int b) { cs_w(a, 0x1A, b); }
  int getAccelerometerRange() { return ra; }
  int getGyroRange() { return rg; }
  bool getEvent(sensors_event_t *ac, sensors_event_t *gy, sensors_event_t *te) {
    if (cs_ask(a, 0x3B, 14) != 14) return false;
    float ka = 9.80665 * (1 << ra) / 16384.0;
    float kg = 0.017453293 * (1 << rg) / 131.0;
    ac->acceleration.x = cs_be() * ka; ac->acceleration.y = cs_be() * ka; ac->acceleration.z = cs_be() * ka;
    te->temperature = cs_be() / 340.0 + 36.53;
    gy->gyro.x = cs_be() * kg; gy->gyro.y = cs_be() * kg; gy->gyro.z = cs_be() * kg;
    return true;
  }
};
class MPU6050 {
public:
  int a;
  MPU6050(int addr = 0x68) { a = addr; }
  void initialize() { cs_w(a, 0x6B, 1); cs_w(a, 0x1B, 0); cs_w(a, 0x1C, 0); }
  bool testConnection() { if (cs_ask(a, 0x75, 1) != 1) return false; return Wire.read() == 0x68; }
  int getDeviceID() { cs_ask(a, 0x75, 1); return Wire.read() >> 1; }
  void getMotion6(int16_t *ax, int16_t *ay, int16_t *az, int16_t *gx, int16_t *gy, int16_t *gz) { if (cs_ask(a, 0x3B, 14) != 14) return; *ax = cs_be(); *ay = cs_be(); *az = cs_be(); cs_be(); *gx = cs_be(); *gy = cs_be(); *gz = cs_be(); }
  void getAcceleration(int16_t *x, int16_t *y, int16_t *z) { if (cs_ask(a, 0x3B, 6) != 6) return; *x = cs_be(); *y = cs_be(); *z = cs_be(); }
  void getRotation(int16_t *x, int16_t *y, int16_t *z) { if (cs_ask(a, 0x43, 6) != 6) return; *x = cs_be(); *y = cs_be(); *z = cs_be(); }
  int getTemperature() { cs_ask(a, 0x41, 2); return cs_be(); }
};
class Adafruit_BMP280 {
public:
  enum sensor_mode { MODE_SLEEP = 0, MODE_FORCED = 1, MODE_NORMAL = 3 };
  enum sensor_sampling { SAMPLING_NONE, SAMPLING_X1, SAMPLING_X2, SAMPLING_X4, SAMPLING_X8, SAMPLING_X16 };
  enum sensor_filter { FILTER_OFF, FILTER_X2, FILTER_X4, FILTER_X8, FILTER_X16 };
  enum standby_duration { STANDBY_MS_1, STANDBY_MS_63, STANDBY_MS_125, STANDBY_MS_250, STANDBY_MS_500, STANDBY_MS_1000, STANDBY_MS_2000, STANDBY_MS_4000 };
  int a; float t1; float t2; float t3; float p1; float p2; float p3; float p4; float p5; float p6; float p7; float p8; float p9; float fine;
  bool begin(int addr = 0x77, int id = 0x58) {
    a = addr; Wire.begin();
    if (cs_ask(a, 0xD0, 1) != 1) return false;
    if (Wire.read() != id) return false;
    cs_ask(a, 0x88, 24);
    t1 = cs_le(false); t2 = cs_le(true); t3 = cs_le(true);
    p1 = cs_le(false); p2 = cs_le(true); p3 = cs_le(true); p4 = cs_le(true); p5 = cs_le(true); p6 = cs_le(true); p7 = cs_le(true); p8 = cs_le(true); p9 = cs_le(true);
    cs_w(a, 0xF4, 0x3F);
    return true;
  }
  void setSampling(int m = 3, int ts = 5, int ps = 5, int f = 0, int s = 0) { cs_w(a, 0xF5, (s << 5) | (f << 2)); cs_w(a, 0xF4, (ts << 5) | (ps << 2) | m); }
  long cs_raw(int r) { cs_ask(a, r, 3); long h = Wire.read(); long m = Wire.read(); long l = Wire.read(); return (h << 12) | (m << 4) | (l >> 4); }
  float readTemperature() {
    double r = cs_raw(0xFA);
    double x = (r / 16384.0 - t1 / 1024.0) * t2;
    double y = r / 131072.0 - t1 / 8192.0;
    fine = x + y * y * t3;
    return fine / 5120.0;
  }
  float readPressure() {
    readTemperature();
    double x = fine / 2.0 - 64000.0;
    double y = x * x * p6 / 32768.0 + x * p5 * 2.0;
    y = y / 4.0 + p4 * 65536.0;
    x = (p3 * x * x / 524288.0 + p2 * x) / 524288.0;
    x = (1.0 + x / 32768.0) * p1;
    if (x == 0) return 0;
    double q = 1048576.0 - cs_raw(0xF7);
    q = (q - y / 4096.0) * 6250.0 / x;
    x = p9 * q * q / 2147483648.0;
    y = q * p8 / 32768.0;
    return q + (x + y + p7) / 16.0;
  }
  float readAltitude(float sea = 1013.25) { return 44330.0 * (1.0 - pow(readPressure() / 100.0 / sea, 0.1903)); }
};
int cs_two(const char *s) { return (s[0] == ' ' ? 0 : s[0] - '0') * 10 + s[1] - '0'; }
class DateTime {
public:
  int yy; int mm; int dd; int h; int mi; int ss;
  DateTime() { yy = 2000; mm = 1; dd = 1; h = 0; mi = 0; ss = 0; }
  DateTime(int y, int m, int d, int hh = 0, int mn = 0, int s = 0) { yy = y < 100 ? y + 2000 : y; mm = m; dd = d; h = hh; mi = mn; ss = s; }
  int year() { return yy; }
  int month() { return mm; }
  int day() { return dd; }
  int hour() { return h; }
  int minute() { return mi; }
  int second() { return ss; }
  int twelveHour() { return h % 12 == 0 ? 12 : h % 12; }
  bool isPM() { return h >= 12; }
  long cs_days() { long y = yy - 2000; long n = dd; int len[12] = {31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31}; for (int i = 1; i < mm; i++) n += len[i - 1]; if (mm > 2 && y % 4 == 0) n++; return n + 365L * y + (y + 3) / 4 - 1; }
  int dayOfTheWeek() { return (cs_days() + 6) % 7; }
  uint32_t secondstime() { return ((cs_days() * 24UL + h) * 60 + mi) * 60 + ss; }
  uint32_t unixtime() { return secondstime() + 946684800UL; }
};
class RTC_DS1307 {
public:
  bool begin() { Wire.begin(); return cs_ask(0x68, 0, 1) == 1; }
  bool isrunning() { cs_ask(0x68, 0, 1); return (Wire.read() >> 7) == 0; }
  int cs_bcd(int v) { return v / 10 * 16 + v % 10; }
  int cs_bin(int v) { return v / 16 * 10 + v % 16; }
  void adjust(DateTime d) {
    Wire.beginTransmission(0x68); Wire.write(0);
    Wire.write(cs_bcd(d.second())); Wire.write(cs_bcd(d.minute())); Wire.write(cs_bcd(d.hour()));
    Wire.write(d.dayOfTheWeek() + 1); Wire.write(cs_bcd(d.day())); Wire.write(cs_bcd(d.month())); Wire.write(cs_bcd(d.year() - 2000));
    Wire.endTransmission();
  }
  DateTime now() {
    cs_ask(0x68, 0, 7);
    int s = cs_bin(Wire.read() & 127); int m = cs_bin(Wire.read()); int h = cs_bin(Wire.read() & 63); Wire.read();
    int d = cs_bin(Wire.read()); int mo = cs_bin(Wire.read()); int y = cs_bin(Wire.read()) + 2000;
    DateTime r(y, mo, d, h, m, s);
    return r;
  }
  int readnvram(int i) { cs_ask(0x68, 8 + i, 1); return Wire.read(); }
  void writenvram(int i, int v) { cs_w(0x68, 8 + i, v); }
};
