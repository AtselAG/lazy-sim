//! The other end of the I2C bus: what each sensor answers when its registers are read.
use super::*;

/// State a device keeps while a program runs.
#[derive(Default, Clone)]
pub(super) struct Slave {
    /// Register the next read starts at.
    ptr: u8,
    /// What the program wrote.
    set: HashMap<u8, u8>,
    /// Moment the clock was set.
    from: f64,
}
/// Coefficients of the example in the BMP280 datasheet.
const T: [i64; 3] = [27504, 26435, -1000];
const P: [i64; 9] = [36477, -10685, 3024, 2855, 140, -7, 15500, -14600, 6000];

fn bmp_t(raw: i64) -> (f64, f64) {
    let r = raw as f64;
    let a = (r / 16384.0 - T[0] as f64 / 1024.0) * T[1] as f64;
    let d = r / 131072.0 - T[0] as f64 / 8192.0;
    let fine = a + d * d * T[2] as f64;
    (fine / 5120.0, fine)
}
fn bmp_p(raw: i64, fine: f64) -> f64 {
    let p: Vec<f64> = P.iter().map(|x| *x as f64).collect();
    let mut a = fine / 2.0 - 64000.0;
    let mut b = a * a * p[5] / 32768.0 + a * p[4] * 2.0;
    b = b / 4.0 + p[3] * 65536.0;
    a = (p[2] * a * a / 524288.0 + p[1] * a) / 524288.0;
    a = (1.0 + a / 32768.0) * p[0];
    let mut x = 1048576.0 - raw as f64;
    x = (x - b / 4096.0) * 6250.0 / a;
    let c = p[8] * x * x / 2147483648.0;
    let d = x * p[7] / 32768.0;
    x + (c + d + p[6]) / 16.0
}
/// Raw reading whose compensated value is `want`, for a function that only goes one way.
fn solve(want: f64, up: bool, f: impl Fn(i64) -> f64) -> i64 {
    let (mut lo, mut hi) = (0i64, 0xF_FFFF);
    while lo < hi {
        let m = (lo + hi) / 2;
        if (f(m) < want) == up {
            lo = m + 1
        } else {
            hi = m
        }
    }
    lo
}
fn bcd(x: i64) -> u8 {
    ((x / 10 % 10) << 4 | x % 10) as u8
}
fn unbcd(x: u8) -> i64 {
    (x >> 4) as i64 * 10 + (x & 15) as i64
}
/// Days since 2000-01-01, and back. The DS1307 only knows this century.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let (y, m) = if m <= 2 { (y + 1999, m + 12) } else { (y + 2000, m) };
    365 * y + y / 4 - y / 100 + y / 400 + (153 * (m - 3) + 2) / 5 + d - 1 - 730425
}
fn date(n: i64) -> (i64, i64, i64) {
    let z = n + 730425;
    let e = (4 * z + 3) / 146097;
    let r = z - 146097 * e / 4;
    let y = (4 * r + 3) / 1461;
    let d = r - 1461 * y / 4;
    let m = (5 * d + 2) / 153;
    let (mo, da) = (if m < 10 { m + 3 } else { m - 9 }, d - (153 * m + 2) / 5 + 1);
    (100 * e + y + (mo <= 2) as i64 - 2000, mo, da)
}

impl<'a> Vm<'a> {
    /// The device that answers at an address on the pins the bus uses.
    fn slave(&self, addr: i64) -> Option<(&'a str, [f64; 7])> {
        let q = self.q;
        q.devs.iter().find_map(|d| match d {
            Dev::I2c { kind, sda, scl, addr: x, v } if *x == addr && *sda == self.sda && *scl == self.scl => {
                Some((*kind, *v))
            }
            _ => None,
        })
    }
    pub(super) fn i2c_ok(&self, addr: i64) -> bool {
        self.q.i2c.contains(&addr) || self.slave(addr).is_some()
    }
    /// The program sent bytes: the first picks a register, the rest are written from there.
    pub(super) fn i2c_put(&mut self, addr: i64, buf: &[u8]) {
        let Some((kind, _)) = self.slave(addr) else { return };
        let now = self.now;
        let s = self.slaves.entry(addr).or_default();
        let Some((first, rest)) = buf.split_first() else { return };
        s.ptr = *first;
        for b in rest {
            if kind == "ds1307" && s.ptr < 7 {
                s.from = now
            }
            s.set.insert(s.ptr, *b);
            s.ptr = s.ptr.wrapping_add(1)
        }
    }
    pub(super) fn i2c_get(&mut self, addr: i64, n: usize) -> Option<Vec<u8>> {
        let (kind, v) = self.slave(addr)?;
        let mut s = self.slaves.remove(&addr).unwrap_or_default();
        let out = (0..n)
            .map(|_| {
                let b = self.register(kind, &v, &s);
                s.ptr = s.ptr.wrapping_add(1);
                if kind == "ds1307" {
                    s.ptr &= 63
                }
                b
            })
            .collect();
        self.slaves.insert(addr, s);
        Some(out)
    }
    fn register(&mut self, kind: &str, v: &[f64; 7], s: &Slave) -> u8 {
        let r = s.ptr;
        let set = |r: u8, d: u8| s.set.get(&r).copied().unwrap_or(d);
        match kind {
            "mpu6050" => {
                let part = |x: f64, i: u8| {
                    let w = x.round().clamp(-32768.0, 32767.0) as i16;
                    w.to_be_bytes()[i as usize]
                };
                if set(0x6B, 0x40) & 0x40 != 0 && (0x3B..0x49).contains(&r) {
                    self.note(
                        t(
                            "el MPU6050 arranca dormido y contesta 0: escribe 0 en su registro 0x6B para despertarlo",
                            "the MPU6050 starts asleep and answers 0: write 0 to its register 0x6B to wake it",
                        )
                        .into(),
                    );
                    return 0;
                }
                let (g, w) =
                    (16384 >> (set(0x1C, 0) >> 3 & 3), 131.0 / (1 << (set(0x1B, 0) >> 3 & 3)) as f64);
                match r {
                    0x75 => 0x68,
                    0x3B..=0x40 => part(v[(r - 0x3B) as usize / 2] * g as f64, (r - 0x3B) % 2),
                    0x41 | 0x42 => part((v[6] - 36.53) * 340.0, r - 0x41),
                    0x43..=0x48 => part(v[3 + (r - 0x43) as usize / 2] * w, (r - 0x43) % 2),
                    0x6B => set(r, 0x40),
                    0x3A => 1,
                    _ => set(r, 0),
                }
            }
            "bmp280" => {
                let cal = |i: usize| {
                    let x = if i < 3 { T[i] } else { P[i - 3] };
                    (x as i16 as u16).to_le_bytes()
                };
                let on = set(0xF4, 0) & 3 != 0;
                match r {
                    0x88..=0x9F => cal((r - 0x88) as usize / 2)[(r % 2) as usize],
                    0xD0 => 0x58,
                    0xF7..=0xFC => {
                        let raw = if !on {
                            0x80000
                        } else {
                            let rt = solve(v[0], true, |x| bmp_t(x).0);
                            if r >= 0xFA {
                                rt
                            } else {
                                let fine = bmp_t(rt).1;
                                solve(v[1] * 100.0, false, |x| bmp_p(x, fine))
                            }
                        };
                        match (r - 0xF7) % 3 {
                            0 => (raw >> 12) as u8,
                            1 => (raw >> 4) as u8,
                            _ => (raw << 4) as u8,
                        }
                    }
                    _ => set(r, 0),
                }
            }
            _ => {
                // DS1307: seconds, minutes, hours, weekday, day, month, year; then its own memory
                if r >= 7 {
                    return set(r, 0);
                }
                let start = (0..3).fold(0, |a, i| {
                    let x = s.set.get(&(2 - i)).map_or(v[2 - i as usize] as i64, |b| {
                        unbcd(
                            b & if i == 2 {
                                0x7F
                            } else if i == 0 {
                                0x3F
                            } else {
                                0x7F
                            },
                        )
                    });
                    a * 60 + x
                });
                let of = |r: u8, k: usize| s.set.get(&r).map_or(v[k] as i64, |b| unbcd(*b));
                let n = days(of(6, 5), of(5, 4).clamp(1, 12), of(4, 3).clamp(1, 31));
                let stopped = set(0, 0) & 0x80 != 0;
                let gone = if stopped { 0.0 } else { (self.now - s.from).max(0.0) };
                let secs = start + gone as i64;
                let (n, secs) = (n + secs / 86400, secs % 86400);
                let (y, m, d) = date(n);
                match r {
                    0 => bcd(secs % 60) | if stopped { 0x80 } else { 0 },
                    1 => bcd(secs / 60 % 60),
                    2 => bcd(secs / 3600),
                    // Sunday is 1
                    3 => ((n + 6).rem_euclid(7) + 1) as u8,
                    4 => bcd(d),
                    5 => bcd(m),
                    _ => bcd(y.rem_euclid(100)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar() {
        assert_eq!(days(0, 1, 1), 0);
        assert_eq!(date(0), (0, 1, 1));
        for n in [58, 59, 60, 365, 366, 9000, 9855, 36000] {
            let (y, m, d) = date(n);
            assert_eq!(days(y, m, d), n)
        }
        assert_eq!(date(days(24, 2, 29) + 1), (24, 3, 1));
        assert_eq!(bcd(59), 0x59);
    }
    #[test]
    fn bmp280_matches_the_datasheet() {
        // the worked example of its data sheet: 519888 and 415148 give 25.08 °C and 100653 Pa
        let (t, fine) = bmp_t(519888);
        assert!((t - 25.08).abs() < 0.01, "{t}");
        assert!((bmp_p(415148, fine) - 100653.27).abs() < 1.0, "{}", bmp_p(415148, fine));
    }
}
