//! Logic levels: what a digital part reads as 1, what voltage it gives, and what its data sheet guarantees.
//!
//! The parts work inside on a 0 to 5 V scale of their own (`lv`, `Net::cell`). Only the pins know about the
//! supply: [`emit`] brings the inputs to that scale and `Net::gate` takes the outputs back out.
//! At 5 V with the threshold in the middle both scales are the same, and nothing is added to the netlist.
use super::*;

/// Voltage of a part that does not say otherwise.
pub const USUAL: f64 = 5.0;
/// Share of the run an input may spend between its two guaranteed levels. An edge takes far less.
const LINGER: f64 = 0.03;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Family {
    /// Switches at half its supply and never complains.
    Ideal,
    Hc,
    Hct,
}
impl Family {
    /// The value kept in circuit files, so it must not change.
    pub fn id(self) -> &'static str {
        match self {
            Family::Ideal => "ideal",
            Family::Hc => "hc",
            Family::Hct => "hct",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Family::Ideal => "Ideal",
            Family::Hc => "74HC",
            Family::Hct => "74HCT",
        }
    }
    /// Lowest and highest supply it is made for.
    fn supply(self) -> (f64, f64) {
        match self {
            Family::Ideal => (0.0, f64::INFINITY),
            Family::Hc => (2.0, 6.0),
            Family::Hct => (4.5, 5.5),
        }
    }
}

/// What the levels module needs to know about a part.
#[derive(Clone, Default)]
pub struct Logic {
    /// Pins it reads.
    pub ins: Vec<usize>,
    /// Supply and ground pins, for the parts that have them. The rest take `vdd` from their panel.
    pub rails: Option<(usize, usize)>,
    /// It reads its inputs by itself: a Schmitt trigger, or a chip with its own thresholds.
    pub raw: bool,
}

/// Figures from the Nexperia 74HC04/74HCT04 and 74HC14/74HCT14 data sheets, at 25 °C.
#[derive(Clone, Copy, Debug)]
pub struct Levels {
    pub family: Family,
    /// Supply, which is also the output high.
    pub vdd: f64,
    /// Where the model switches.
    pub vth: f64,
    /// Highest input guaranteed to read 0, and lowest guaranteed to read 1.
    pub vil: f64,
    pub vih: f64,
    /// Thresholds of a Schmitt trigger, going up and going down.
    pub trip: (f64, f64),
}
impl Levels {
    pub fn new(family: Family, vdd: f64) -> Levels {
        let (vth, vil, vih, trip) = match family {
            Family::Ideal => (0.5, 0.5, 0.5, (0.66, 0.34)),
            Family::Hc => (0.5, 0.3, 0.7, (0.53, 0.31)),
            // made to read TTL levels, whatever its supply
            Family::Hct => {
                return Levels { family, vdd, vth: 1.4, vil: 0.8, vih: 2.0, trip: (1.5, 0.92) };
            }
        };
        Levels {
            family,
            vdd,
            vth: vth * vdd,
            vil: vil * vdd,
            vih: vih * vdd,
            trip: (trip.0 * vdd, trip.1 * vdd),
        }
    }
    /// From the part's own values. One saved before they existed is ideal and works at 5 V.
    pub fn of(p: &Part) -> Levels {
        let family = match p.s("fam").as_str() {
            "hc" => Family::Hc,
            "hct" => Family::Hct,
            _ => Family::Ideal,
        };
        let v = p.n("vdd");
        Levels::new(family, if v > 0.0 { v } else { USUAL })
    }
    pub fn high(&self, v: f64) -> bool {
        v > self.vth
    }
    /// The pins already are on the scale the part uses inside.
    fn plain(&self) -> bool {
        self.vdd == USUAL && self.vth == USUAL / 2.0
    }
    /// Smooth level (0..1) of a pin.
    fn read(&self, node: &str) -> String {
        format!("(0.5+0.5*tanh((v({node})-{})*8))", self.vth)
    }
    /// The same for a Schmitt trigger, whose threshold follows its own output, `out` (0..1).
    pub fn trigger(&self, node: &str, out: &str) -> String {
        let (up, down) = self.trip;
        format!("(0.5+0.5*tanh((v({node})-{}+{}*{out})*12))", e(up), e(up - down))
    }
}

/// The families a part can be, for its panel.
pub fn choices() -> PK {
    PK::Select([Family::Ideal, Family::Hc, Family::Hct].map(|f| (f.id().into(), f.name().into())).to_vec())
}
/// A part someone has just picked behaves like the real ones; the default keeps older files as they were.
pub fn brand_new(p: &mut Part) {
    if get(&p.ty).map_or(false, |d| d.param("fam").is_some()) {
        p.p.insert("fam".into(), Family::Hc.id().into());
    }
}

/// Write a part's lines, with its logic inputs brought to the scale it works in.
pub fn emit(d: &Def, c: &mut Net) {
    let l = Levels::of(c.p);
    c.lev = l;
    if let Some(g) = d.logic.as_ref().filter(|g| !g.raw && !l.plain()) {
        for k in &g.ins {
            let (inner, s) = (format!("i{k}_{}", c.id), l.read(&c.n[*k]));
            c.l(format!("b_{}i{k} {inner} 0 v = 5*{s}", c.id));
            c.n[*k] = inner
        }
    }
    (d.net)(c)
}

impl At<'_> {
    /// Levels of this part at this moment.
    pub fn levels(&self) -> Levels {
        match self.d.logic.as_ref().and_then(|g| g.rails) {
            Some((vcc, gnd)) => Levels::new(Family::Hc, self.v(vcc) - self.v(gnd)),
            None => Levels::of(self.p),
        }
    }
    /// Whether the part reads pin `k` as 1.
    pub fn high(&self, k: usize) -> bool {
        self.levels().high(self.v(k))
    }
    pub fn hl(&self, k: usize) -> &'static str {
        if self.high(k) {
            "1"
        } else {
            "0"
        }
    }
    /// Share of the run that pin `k` spends between `lo` and `hi`, and its mean voltage there.
    fn within(&self, k: usize, lo: f64, hi: f64) -> (f64, f64) {
        let (t, v) = (&self.r.t, self.r.pin_v(self.p, k));
        let (mut time, mut sum) = (0.0, 0.0);
        for i in 1..v.len().min(t.len()) {
            let (m, dt) = (0.5 * (v[i] + v[i - 1]), t[i] - t[i - 1]);
            if [v[i], v[i - 1]].iter().all(|x| *x > lo && *x < hi) {
                time += dt;
                sum += m * dt
            }
        }
        (time / self.r.end.max(1e-30), sum / time.max(1e-30))
    }
}

/// Inputs in the same trouble, as one sentence: their names and the worst voltage.
fn gather(a: &At, ins: &[usize], lo: f64, hi: f64) -> Option<(String, f64)> {
    let bad: Vec<(usize, f64)> = ins
        .iter()
        .map(|k| (*k, a.within(*k, lo, hi)))
        .filter(|x| x.1 .0 > LINGER)
        .map(|x| (x.0, x.1 .1))
        .collect();
    let v = bad.iter().map(|x| x.1).fold(f64::NEG_INFINITY, f64::max);
    let names: Vec<String> =
        bad.iter().map(|x| a.d.pin_name(x.0).trim_start_matches('>').to_string()).collect();
    let word = if names.len() == 1 { t("su entrada", "its input") } else { t("sus entradas", "its inputs") };
    (!bad.is_empty()).then(|| (format!("{word} {}", names.join(", ")), v))
}
/// What the review says about a part's supply and inputs.
pub fn check(a: &At) -> Vec<Fault> {
    let Some(g) = &a.d.logic else { return vec![] };
    let l = a.levels();
    if l.family == Family::Ideal {
        return vec![];
    }
    let (min, max) = l.family.supply();
    let (name, vdd) = (l.family.name(), fmt(l.vdd, "V"));
    let mut f = vec![];
    if l.vdd < min * 0.99 || l.vdd > max * 1.01 {
        f.push(Fault {
            text: format!(
                "{} {vdd} {} {name} {} {} {} {}",
                t("trabaja a", "runs at"),
                t("y una", "and a"),
                t("es de", "is made for"),
                fmt(min, "V"),
                t("a", "to"),
                fmt(max, "V")
            ),
            hurt: l.vdd > max,
        });
        return f;
    }
    if let Some((who, v)) = gather(a, &g.ins, l.vdd + 0.5, f64::INFINITY) {
        f.push(Fault {
            text: format!(
                "{who}: {} {}, {} ({vdd})",
                t("recibe", "gets"),
                fmt(v, "V"),
                t("más que su alimentación", "more than its supply")
            ),
            hurt: true,
        })
    }
    if a.p.ty != "schmitt" {
        if let Some((who, v)) = gather(a, &g.ins, l.vil, l.vih) {
            // an HCT reads this voltage as a 1, as long as its own supply is 5 V
            let swap = l.family == Family::Hc && v >= 2.0 && (4.5..=5.5).contains(&l.vdd);
            f.push(Fault {
                text: format!(
                    "{who}: {} {}. {name} {} {vdd} {} {} {} {} {}. {}",
                    t("se queda en", "stays at"),
                    fmt(v, "V"),
                    t("a", "at"),
                    t("pide más de", "needs more than"),
                    fmt(l.vih, "V"),
                    t("para leer 1 y menos de", "to read 1 and less than"),
                    fmt(l.vil, "V"),
                    t("para leer 0", "to read 0"),
                    if swap {
                        t(
                            "Cámbiala por una HCT o usa un convertidor de nivel",
                            "Swap it for an HCT or use a level shifter",
                        )
                    } else {
                        t("Usa un convertidor de nivel", "Use a level shifter")
                    }
                ),
                hurt: false,
            })
        }
    }
    f
}

impl Def {
    /// A digital part whose first `n` pins are inputs, with its supply and family in the panel.
    pub fn logic(mut self, n: usize) -> Def {
        self.logic = Some(Logic { ins: (0..n).collect(), ..Default::default() });
        self.supply("Alimentación", "Supply").par("fam", "Familia", "Family", choices(), Family::Ideal.id())
    }
    /// The voltage of a 1, for the parts that give or show levels but are not a chip.
    pub fn supply(self, es: &'static str, en: &'static str) -> Def {
        self.num("vdd", es, en, "V", "5")
    }
}
