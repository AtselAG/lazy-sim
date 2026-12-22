//! Real parts: SPICE models derived from datasheet figures (data/real_parts.txt, written by tools/derive_models.py),
//! models a person imports from their own library file, and ICs with typical datasheet values.
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    rc::Rc,
};
pub struct Real {
    pub name: &'static str,
    pub mfr: &'static str,
    pub kind: &'static str,
    pub model: &'static str,
    pub rate: Vec<(&'static str, f64)>,
}
pub struct Db {
    pub list: Vec<Real>,
    pub ix: HashMap<&'static str, usize>,
    pub mfrs: Vec<(&'static str, usize)>,
}
const BUILT_IN: &str = include_str!("../data/real_parts.txt");
thread_local! {
    static DB: RefCell<Option<Rc<Db>>> = const { RefCell::new(None) };
    /// Imported parts: name -> line in the compact format of real_parts.txt.
    static OWN: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
}
pub fn db() -> Rc<Db> {
    DB.with(|d| d.borrow_mut().get_or_insert_with(|| Rc::new(build())).clone())
}
fn build() -> Db {
    // The rest of the program holds part names as &'static str, so the text of the imported parts is leaked. That
    // happens once per import, restore or forget, not per lookup.
    let own = imported();
    let own: &'static str = if own.is_empty() { "" } else { Box::leak(own.into_boxed_str()) };
    let mut list: Vec<Real> = own.lines().filter_map(parse_line).collect();
    let taken: HashSet<&str> = list.iter().map(|r| r.name).collect();
    list.extend(BUILT_IN.lines().filter_map(parse_line).filter(|r| !taken.contains(r.name)));
    list.sort_by_key(|r| r.name);
    let mut c: HashMap<&'static str, usize> = HashMap::new();
    for r in &list {
        *c.entry(r.mfr).or_default() += 1;
    }
    let mut mfrs: Vec<_> = c.into_iter().collect();
    mfrs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let ix = list.iter().enumerate().map(|(i, r)| (r.name, i)).collect();
    Db { list, ix, mfrs }
}
/// One line of the compact format: NAME|maker|kind|parameters|ratings.
fn parse_line(l: &'static str) -> Option<Real> {
    let f: Vec<&'static str> = l.split('|').collect();
    if f.len() != 5 || f[0].is_empty() {
        return None;
    }
    let keep = params_of(f[2])?;
    if !f[3].split(' ').all(|p| {
        p.split_once('=')
            .is_some_and(|(k, v)| keep.split(' ').any(|x| x == k) && number(v).as_deref() == Some(v))
    }) {
        return None;
    }
    let rate = f[4]
        .split(';')
        .filter_map(|r| {
            let (a, b) = r.split_once('=')?;
            Some((a, crate::util::parse_si(b)?))
        })
        .collect();
    Some(Real { name: f[0], mfr: f[1], kind: f[2], model: f[3], rate })
}

// ---------- importing a person's own library ----------
/// Parameters of ngspice's model for each kind; anything else in a library file is dropped.
fn params_of(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "d" | "schottky" | "zener" | "led" => "is rs n tt cjo vj m eg xti kf af fc bv ibv nbv ikf ikr isr nr",
        "npn" | "pnp" => "is ibc ibe bf nf vaf ikf ise ne br nr var ikr isc nc rb irb rbm re rc cje vje mje tf xtf vtf itf ptf cjc vjc mjc xcjc tr cjs vjs mjs xtb eg xti kf af fc",
        "njf" | "pjf" => "vto beta lambda rd rs cgs cgd pb is b kf af fc n",
        "nmos" | "pmos" => "vto kp phi lambda theta rd rs rg rds rb cjo vj m fc eg xti is n tt bv ibv nbv cgdmin cgdmax a cgs ksubthres mtriode tksubthres1",
        _ => return None,
    })
}
/// Descriptive fields of a library file -> rating names.
const RATINGS: &[(&str, &str)] = &[
    ("vceo", "Vce"),
    ("icrating", "Ic"),
    ("iave", "I"),
    ("vpk", "V"),
    ("vds", "Vds"),
    ("id", "Id"),
    ("ron", "Ron"),
    ("qg", "Qg"),
];
/// Spellings of the same maker.
const MAKERS: &[(&str, &str)] = &[
    ("diodesinc", "Diodes Inc."),
    ("diodes_inc.", "Diodes Inc."),
    ("diodes", "Diodes Inc."),
    ("on_semi", "onsemi"),
    ("onsemi", "onsemi"),
    ("ir", "International Rectifier"),
    ("nsc", "National Semiconductor"),
    ("gi", "General Instrument"),
    ("tfk", "Telefunken"),
    ("st", "STMicroelectronics"),
    ("aos", "Alpha & Omega"),
    ("ti", "Texas Instruments"),
    ("texas", "Texas Instruments"),
];
/// Length of the number at the start of `s`, exponent included.
fn digits(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = matches!(b.first(), Some(b'+' | b'-')) as usize;
    let mut any = false;
    while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
        any |= b[i].is_ascii_digit();
        i += 1
    }
    if !any {
        return 0;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1
        }
        let k = j;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1
        }
        if j > k {
            i = j
        }
    }
    i
}
/// A SPICE number without its unit ("4.7pF" -> "4.7p"), or None if it is not a number.
fn number(s: &str) -> Option<String> {
    let s = s.to_lowercase().replace(['µ', 'μ'], "u");
    let n = digits(&s);
    if n == 0 || s[..n].parse::<f64>().is_err() {
        return None;
    }
    let r = &s[n..];
    if !r.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let p = if r.starts_with("meg") {
        "meg"
    } else {
        r.get(..1).filter(|c| "pnumkgtf".contains(c)).unwrap_or("")
    };
    Some(format!("{}{p}", &s[..n]))
}
/// Replace {expressions}: "{0.9-2.1m*(TEMP-25)}" becomes its value at room temperature, others become a non-number.
fn flatten(s: &str) -> String {
    let mut o = String::new();
    let mut r = s;
    while let Some(a) = r.find('{') {
        let Some(b) = r[a..].find('}') else { break };
        o.push_str(&r[..a]);
        let q: String = r[a + 1..a + b].to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
        let n = digits(&q);
        let n = n + q[n..].chars().take_while(|c| c.is_ascii_alphabetic()).count();
        let temp = q.contains("temp-25") || q.contains("temp-27");
        o.push_str(if n > 0 && temp && q[n..].starts_with(['+', '-']) { &q[..n] } else { "?" });
        r = &r[a + b + 1..]
    }
    o + r
}
/// One `.model` statement as a compact line, or None if the app cannot use it.
fn model_line(l: &str) -> Option<(String, String)> {
    if !l.get(..6)?.eq_ignore_ascii_case(".model") || !l[6..].starts_with(char::is_whitespace) {
        return None;
    }
    let s = flatten(&l[6..]).replace(['(', ')', ','], " ").replace('=', " = ");
    let w: Vec<&str> = s.split_whitespace().collect();
    let name = w.first()?.to_uppercase().replace('|', "/");
    let ty = w.get(1)?.to_lowercase();
    let has = |x: &str| w[2..].iter().any(|y| y.eq_ignore_ascii_case(x));
    let mut kv: Vec<(String, &str)> = vec![];
    for i in 2..w.len().saturating_sub(2) {
        if w[i + 1] == "=" && w[i + 2] != "=" {
            let k = w[i].to_lowercase();
            let k = match k.as_str() {
                "vt0" => "vto".into(),
                "cj0" => "cjo".into(),
                "cj" if ty == "d" => "cjo".into(),
                _ => k,
            };
            match kv.iter_mut().find(|x| x.0 == k) {
                Some(x) => x.1 = w[i + 2],
                None => kv.push((k, w[i + 2])),
            }
        }
    }
    let get = |k: &str| kv.iter().find(|x| x.0 == k).map(|x| x.1);
    let kind = match ty.as_str() {
        "d" => {
            let t = get("type").unwrap_or("").to_lowercase();
            ["led", "zener", "schottky"].into_iter().find(|k| t.contains(k)).unwrap_or("d")
        }
        "npn" => "npn",
        "pnp" => "pnp",
        "njf" => "njf",
        "pjf" => "pjf",
        "vdmos" => {
            if has("pchan") {
                "pmos"
            } else {
                "nmos"
            }
        }
        _ => return None,
    };
    let keep = params_of(kind)?;
    let ps: Vec<String> = kv
        .iter()
        .filter(|x| keep.split(' ').any(|k| k == x.0))
        .filter_map(|(k, v)| Some(format!("{k}={}", number(v)?)))
        .collect();
    if ps.len() < 3 {
        return None;
    }
    let rate: Vec<String> =
        RATINGS.iter().filter_map(|(k, n)| Some(format!("{n}={}", number(get(k)?)?))).collect();
    let m = get("mfg").unwrap_or("").trim_matches('"').replace('|', "/");
    let mfr = MAKERS
        .iter()
        .find(|x| x.0.eq_ignore_ascii_case(&m))
        .map_or_else(|| if m.is_empty() { "—".into() } else { m.replace('_', " ") }, |x| x.1.to_string());
    let line = format!("{name}|{mfr}|{kind}|{}|{}", ps.join(" "), rate.join(";"));
    Some((name, line))
}
/// Add the diodes and transistors of a library file (LTspice standard.dio, .bjt, .mos, .jft, or a .lib). Returns how many
/// were usable. An imported part replaces the built-in one with the same name; inside a file the first definition wins.
/// Left out: `ako:` variants, level 1 to 3 MOSFETs, subcircuits and models with fewer than three known parameters.
pub fn import(text: &str) -> usize {
    let mut st: Vec<String> = vec![];
    for l in text.trim_start_matches('\u{feff}').lines() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('*') {
            continue;
        }
        let l = l.split([';', '$']).next().unwrap_or("").trim_end();
        match l.strip_prefix('+') {
            Some(r) => {
                if let Some(p) = st.last_mut() {
                    p.push(' ');
                    p.push_str(r)
                }
            }
            None => st.push(l.into()),
        }
    }
    let mut new: BTreeMap<String, String> = BTreeMap::new();
    for (n, l) in st.iter().filter_map(|l| model_line(l)) {
        new.entry(n).or_insert(l);
    }
    let n = new.len();
    if n > 0 {
        OWN.with(|o| o.borrow_mut().extend(new));
        reset()
    }
    n
}
/// The imported parts in the compact format, to be saved and given back to `restore`.
pub fn imported() -> String {
    OWN.with(|o| o.borrow().values().cloned().collect::<Vec<_>>().join("\n"))
}
/// Load what `imported` returned, in place of whatever was imported before. Damaged lines are skipped.
pub fn restore(compact: &str) {
    let m = compact
        .lines()
        .filter_map(|l| Some((l.split_once('|')?.0.to_string(), l.trim_end().to_string())))
        .collect();
    OWN.with(|o| *o.borrow_mut() = m);
    reset()
}
/// Drop the imported parts and go back to the built-in ones.
pub fn forget() {
    OWN.with(|o| o.borrow_mut().clear());
    reset()
}
fn reset() {
    DB.with(|d| *d.borrow_mut() = None)
}

impl Real {
    pub fn r(&self, k: &str) -> Option<f64> {
        self.rate.iter().find(|x| x.0 == k).map(|x| x.1.abs())
    }
    pub fn param(&self, k: &str) -> Option<f64> {
        self.model.split(' ').find_map(|p| {
            let (a, b) = p.split_once('=')?;
            if a == k {
                crate::util::parse_si(b)
            } else {
                None
            }
        })
    }
    pub fn part_type(&self) -> &'static str {
        match self.kind {
            "d" | "schottky" => "diode",
            "led" => "led",
            "zener" => "zener",
            "npn" => "npn",
            "pnp" => "pnp",
            "nmos" => "nmos",
            "pmos" => "pmos",
            "njf" => "njf",
            _ => "pjf",
        }
    }
    pub fn spice(&self, name: &str) -> String {
        let ty = match self.kind {
            "npn" => "npn",
            "pnp" => "pnp",
            "njf" => "njf",
            "pjf" => "pjf",
            "nmos" => "vdmos nchan",
            "pmos" => "vdmos pchan",
            _ => "d",
        };
        let (a, b) = ty.split_once(' ').unwrap_or((ty, ""));
        format!(".model {name} {a}({b} {})", self.model)
    }
    pub fn ratings(&self) -> String {
        let mut o: Vec<String> = self
            .rate
            .iter()
            .map(|(k, v)| match *k {
                "Vce" => format!("Vce {}", crate::util::fmt(v.abs(), "V")),
                "Ic" => format!("Ic {}", crate::util::fmt(v.abs(), "A")),
                "I" => format!("I {}", crate::util::fmt(v.abs(), "A")),
                "V" => format!("V {}", crate::util::fmt(v.abs(), "V")),
                "Vds" => format!("Vds {}", crate::util::fmt(v.abs(), "V")),
                "Id" => format!("Id {}", crate::util::fmt(v.abs(), "A")),
                "Ron" => format!("Ron {}", crate::util::fmt(v.abs(), "Ω")),
                "Qg" => format!("Qg {}", crate::util::fmt(v.abs(), "C")),
                _ => String::new(),
            })
            .filter(|s| !s.is_empty())
            .collect();
        if self.kind == "npn" || self.kind == "pnp" {
            if let Some(b) = self.param("bf") {
                o.push(format!("β {b:.0}"));
            }
        }
        if self.kind == "zener" && self.r("V").is_none() {
            if let Some(v) = self.param("bv") {
                o.insert(0, format!("Vz {v:.1} V"));
            }
        }
        o.join("   ")
    }
}
pub fn find(name: &str) -> Option<usize> {
    db().ix.get(name.to_uppercase().as_str()).copied()
}
/// name, maker, GBW Hz, slew V/s, open-loop gain, headroom to + rail, headroom to - rail, max total supply
pub const OPAMPS: &[(&str, &str, f64, f64, f64, f64, f64, f64)] = &[
    ("LM741", "Texas Instruments", 1e6, 0.5e6, 2e5, 1.5, 1.5, 44.0),
    ("LM358", "Texas Instruments", 0.7e6, 0.3e6, 1e5, 1.5, 0.02, 32.0),
    ("LM324", "Texas Instruments", 1.2e6, 0.5e6, 1e5, 1.5, 0.02, 32.0),
    ("TL072", "Texas Instruments", 3e6, 13e6, 2e5, 1.5, 1.5, 36.0),
    ("TL082", "Texas Instruments", 3e6, 13e6, 2e5, 1.5, 1.5, 36.0),
    ("NE5532", "Texas Instruments", 10e6, 9e6, 1e5, 1.0, 1.0, 44.0),
    ("OP07", "Analog Devices", 0.6e6, 0.3e6, 4e5, 1.5, 1.5, 44.0),
    ("OP27", "Analog Devices", 8e6, 2.8e6, 1.8e6, 1.2, 1.2, 44.0),
    ("LF356", "Texas Instruments", 5e6, 12e6, 2e5, 2.0, 2.0, 36.0),
    ("OPA2134", "Texas Instruments", 8e6, 20e6, 1e6, 1.0, 0.7, 36.0),
    ("CA3140", "Renesas", 4.5e6, 9e6, 1e5, 2.0, 0.13, 36.0),
    ("MCP6002", "Microchip", 1e6, 0.6e6, 4e5, 0.025, 0.025, 6.0),
    ("LMV358", "Texas Instruments", 1e6, 1e6, 1e5, 0.04, 0.03, 5.5),
];
/// name, maker, output V (0 = adjustable), dropout V, max current A, max input V
pub const REGS: &[(&str, &str, f64, f64, f64, f64)] = &[
    ("LM7805", "Texas Instruments", 5.0, 2.0, 1.5, 35.0),
    ("L7809", "STMicroelectronics", 9.0, 2.0, 1.5, 35.0),
    ("LM7812", "Texas Instruments", 12.0, 2.0, 1.5, 35.0),
    ("L78L05", "STMicroelectronics", 5.0, 1.7, 0.1, 30.0),
    ("LM1117-3.3", "Texas Instruments", 3.3, 1.2, 0.8, 15.0),
    ("AMS1117-3.3", "Advanced Monolithic", 3.3, 1.1, 1.0, 15.0),
    ("LD1117V50", "STMicroelectronics", 5.0, 1.1, 0.8, 15.0),
    ("MCP1700-3302E", "Microchip", 3.3, 0.18, 0.25, 6.0),
];
/// name, V, internal ohms, mAh
pub const CELLS: &[(&str, f64, f64, f64)] = &[
    ("AA alkaline", 1.5, 0.15, 2500.0),
    ("AAA alkaline", 1.5, 0.25, 1100.0),
    ("9 V (PP3)", 9.0, 1.7, 550.0),
    ("CR2032", 3.0, 15.0, 225.0),
    ("18650 Li-ion", 3.7, 0.05, 2600.0),
    ("AA NiMH", 1.2, 0.03, 2000.0),
    ("12 V 7 Ah SLA", 12.6, 0.025, 7000.0),
];

#[cfg(test)]
mod tests {
    use super::*;
    const LIB: &str = "* my parts\n.MODEL qtest NPN(Is=2f Bf=150 Vaf=80\n* a note in the middle\n+ Cjc=4.7pF Vceo=45 Icrating=200m mfg=my_lab)\n.model Dz D (Is=1e-14, Rs=2 ; a comment\n+ BV=5.6 Ibv=5m type=Zener Iave=80m Vpk=5.6 mfg=TI)\n.model MP VDMOS(pchan Vt0=-3 Kp=5 Rd=50m Vds=-60 Ron=80m)\n.model warm D(Is=1n Rs={0.9-2.1m*(TEMP-25)} N={1+2*x} Cj0=10p)\n.model qtest NPN(Is=9f Bf=9 Vaf=9)\n.model old ako:qtest NPN(Bf=300 Vaf=1 Is=1f)\n.model m1 NMOS(Vto=1 Kp=2 Lambda=0)\n.model tiny D(Is=1n)\n.subckt x 1 2\n.ends";
    fn part(n: &str) -> (String, String, String, String) {
        let d = db();
        let r = &d.list[find(n).expect(n)];
        (r.mfr.into(), r.kind.into(), r.model.into(), r.ratings())
    }
    #[test]
    fn a_library_file_is_cleaned_up() {
        let before = db().list.len();
        assert_eq!(import(LIB), 4);
        assert_eq!(db().list.len(), before + 4);
        assert_eq!(
            part("QTEST"),
            (
                "my lab".into(),
                "npn".into(),
                "is=2f bf=150 vaf=80 cjc=4.7p".into(),
                "Vce 45 V   Ic 200 mA   β 150".into()
            )
        );
        assert_eq!(
            part("dz"),
            (
                "Texas Instruments".into(),
                "zener".into(),
                "is=1e-14 rs=2 bv=5.6 ibv=5m".into(),
                "I 80 mA   V 5.6 V".into()
            )
        );
        let d = db();
        let m = &d.list[find("MP").unwrap()];
        assert_eq!(m.part_type(), "pmos");
        assert_eq!(m.spice("x"), ".model x vdmos(pchan vto=-3 kp=5 rd=50m)");
        assert_eq!(m.r("Vds"), Some(60.0));
        assert_eq!(part("WARM").2, "is=1n rs=0.9 cjo=10p");
        for n in ["OLD", "M1", "TINY"] {
            assert!(find(n).is_none(), "{n}")
        }
    }
    #[test]
    fn imported_parts_can_be_saved_restored_and_dropped() {
        let (n, own) = (db().list.len(), part("2N3904"));
        assert_eq!(import(".model 2n3904 npn(is=1f bf=123 vaf=50)"), 1);
        assert_eq!(db().list.len(), n);
        assert!(part("2N3904").2.contains("bf=123"));
        let saved = imported();
        forget();
        assert_eq!(part("2N3904"), own);
        assert_eq!(imported(), "");
        restore(&format!("{saved}\nbroken line\nBAD|x|npn|is=1 evil=.include|"));
        assert!(part("2N3904").2.contains("bf=123"));
        assert!(find("BAD").is_none());
        assert_eq!(db().list.len(), n);
        forget();
        assert_eq!(import("nothing here\n+ at all"), 0);
        assert_eq!(import(""), 0);
    }
    #[test]
    fn windows_line_ends_and_a_byte_order_mark() {
        assert_eq!(import("\u{feff}.model A1 D(Is=1n Rs=1\r\n+ N=1.5)\r\n"), 1);
        assert_eq!(part("A1").0, "—");
    }
    #[test]
    fn every_built_in_line_is_read() {
        let d = db();
        assert_eq!(d.list.len(), BUILT_IN.lines().count());
        assert!((80..=150).contains(&d.list.len()));
        for r in &d.list {
            assert!(!r.rate.is_empty() && !r.ratings().is_empty(), "{}", r.name);
            if matches!(r.kind, "nmos" | "pmos") {
                assert!(r.r("Id").is_some(), "{}", r.name)
            }
        }
    }
}
