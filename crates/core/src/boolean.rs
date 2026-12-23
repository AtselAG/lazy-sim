//! Boolean algebra for the classroom: minimal forms, Karnaugh maps, typed expressions and the circuit they describe.
//! Inputs are listed most significant first, as in `analysis::Truth`: with A, B, C the minterm 4 is A=1 B=0 C=0.
use crate::{
    doc::*,
    examples::{add, make},
    util::t,
    wires,
};
use std::collections::{BTreeSet, HashMap};
pub const MAX: usize = 6;
/// A product of literals: the bits set in `care` must equal those of `val`. Bit 0 is the last input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Implicant {
    pub care: u32,
    pub val: u32,
}
impl Implicant {
    pub fn covers(&self, m: usize) -> bool {
        m as u32 & self.care == self.val
    }
    pub fn literals(&self) -> u32 {
        self.care.count_ones()
    }
}
/// Minimal sum of products (Quine–McCluskey, then an exact cover): fewest terms, then fewest literals. Up to 6 inputs.
/// For a product of sums, minimize the [`maxterms`] and print them with [`pos_text`].
pub fn minimize(n: usize, minterms: &[usize], dont_cares: &[usize]) -> Vec<Implicant> {
    debug_assert!(n <= MAX);
    let n = n.min(MAX);
    let full = (1u32 << n) - 1;
    let ones: BTreeSet<usize> = minterms.iter().copied().filter(|m| m >> n == 0).collect();
    let mut level: BTreeSet<Implicant> = ones
        .iter()
        .chain(dont_cares.iter().filter(|m| *m >> n == 0))
        .map(|m| Implicant { care: full, val: *m as u32 })
        .collect();
    let mut primes: Vec<(Implicant, u64)> = vec![];
    while !level.is_empty() {
        let mut next = BTreeSet::new();
        for i in &level {
            let mut prime = true;
            for b in (0..n).map(|b| 1u32 << b).filter(|b| i.care & b > 0) {
                if level.contains(&Implicant { val: i.val ^ b, ..*i }) {
                    prime = false;
                    next.insert(Implicant { care: i.care & !b, val: i.val & !b });
                }
            }
            if prime {
                let set = ones.iter().filter(|m| i.covers(**m)).fold(0u64, |a, m| a | 1 << m);
                if set > 0 {
                    primes.push((*i, set))
                }
            }
        }
        level = next
    }
    primes.sort_by_key(|p| (p.0.literals(), p.0));
    let mut s = Search { primes: &primes, best: vec![], cost: u32::MAX, left: 200_000 };
    s.go(ones.iter().fold(0, |a, m| a | 1 << m), &mut vec![], 0);
    let mut o: Vec<Implicant> = s.best.iter().map(|k| primes[*k].0).collect();
    o.sort_by_key(|i| {
        (0..n).rev().map(|b| if i.care >> b & 1 == 0 { 2 } else { 1 - (i.val >> b & 1) }).collect::<Vec<_>>()
    });
    o
}
/// Branch and bound over the prime implicants. `left` caps the work; the best cover so far is kept if it runs out.
struct Search<'a> {
    primes: &'a [(Implicant, u64)],
    best: Vec<usize>,
    cost: u32,
    left: u32,
}
impl Search<'_> {
    fn go(&mut self, todo: u64, pick: &mut Vec<usize>, cost: u32) {
        if todo == 0 {
            if cost < self.cost {
                self.cost = cost;
                self.best = pick.clone()
            }
            return;
        }
        if self.left == 0 && self.cost < u32::MAX {
            return;
        }
        self.left = self.left.saturating_sub(1);
        // minterms that share no prime need one term each: a lower bound. Branch on the minterm with fewest primes.
        let (mut seen, mut bound, mut m) = (0u64, 0, (usize::MAX, 0));
        let mut rows: Vec<(usize, usize, u64)> = (0..64)
            .filter(|m| todo >> m & 1 == 1)
            .map(|m| {
                let on = self.primes.iter().filter(|p| p.1 >> m & 1 == 1);
                let (k, r) = on.fold((0, 0), |a, p| (a.0 + 1, a.1 | p.1));
                (k, m, r)
            })
            .collect();
        rows.sort();
        for (k, b, reach) in rows {
            if k < m.0 {
                m = (k, b)
            }
            if seen >> b & 1 == 0 {
                bound += 1;
                seen |= reach
            }
        }
        if cost + bound * 1000 >= self.cost {
            return;
        }
        let mut opts: Vec<usize> =
            (0..self.primes.len()).filter(|k| self.primes[*k].1 >> m.1 & 1 == 1).collect();
        opts.sort_by_key(|k| (std::cmp::Reverse((self.primes[*k].1 & todo).count_ones()), *k));
        for k in opts {
            let p = &self.primes[k];
            pick.push(k);
            self.go(todo & !p.1, pick, cost + 1000 + p.0.literals());
            pick.pop();
        }
    }
}
/// The rows where the function is 0.
pub fn maxterms(n: usize, minterms: &[usize], dont_cares: &[usize]) -> Vec<usize> {
    (0..1 << n).filter(|m| !minterms.contains(m) && !dont_cares.contains(m)).collect()
}
fn literals(names: &[String], i: &Implicant, flip: bool) -> Vec<String> {
    let n = names.len();
    (0..n)
        .filter(|k| i.care >> (n - 1 - k) & 1 == 1)
        .map(|k| format!("{}{}", names[k], if (i.val >> (n - 1 - k) & 1 == 1) != flip { "" } else { "'" }))
        .collect()
}
/// "A·B + C'"
pub fn sop_text(names: &[String], terms: &[Implicant]) -> String {
    if terms.is_empty() {
        return "0".into();
    }
    if terms.iter().any(|i| i.care == 0) {
        return "1".into();
    }
    terms.iter().map(|i| literals(names, i, false).join("·")).collect::<Vec<_>>().join(" + ")
}
/// "(A + C')·(B + C')", from the minimal implicants of the zeros.
pub fn pos_text(names: &[String], zeros: &[Implicant]) -> String {
    if zeros.is_empty() {
        return "1".into();
    }
    if zeros.iter().any(|i| i.care == 0) {
        return "0".into();
    }
    zeros
        .iter()
        .map(|i| {
            let l = literals(names, i, true);
            if l.len() > 1 && zeros.len() > 1 {
                format!("({})", l.join(" + "))
            } else {
                l.join(" + ")
            }
        })
        .collect::<Vec<_>>()
        .join("·")
}
/// "Σm(0,1,4)", with "+ d(2,3)" when there are don't-cares.
pub fn canonical(minterms: &[usize], dont_cares: &[usize]) -> String {
    let l = |v: &[usize]| {
        let s: BTreeSet<_> = v.iter().collect();
        s.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
    };
    let mut s = format!("Σm({})", l(minterms));
    if !dont_cares.is_empty() {
        s += &format!(" + d({})", l(dont_cares))
    }
    s
}
/// Karnaugh map: the first `row_bits` inputs label the rows and the rest the columns, both in Gray code.
#[derive(Clone, Debug, PartialEq)]
pub struct Kmap {
    pub row_bits: usize,
    pub col_bits: usize,
    pub rows: Vec<String>,
    pub cols: Vec<String>,
    pub cell: Vec<Vec<usize>>,
}
impl Kmap {
    /// (row, column) of every cell an implicant covers.
    pub fn covered(&self, i: &Implicant) -> Vec<(usize, usize)> {
        self.cell
            .iter()
            .enumerate()
            .flat_map(|(r, c)| c.iter().enumerate().filter(|(_, m)| i.covers(**m)).map(move |(c, _)| (r, c)))
            .collect()
    }
}
/// Layout for 2 to 4 inputs; None for any other number.
pub fn karnaugh(n: usize) -> Option<Kmap> {
    if !(2..=4).contains(&n) {
        return None;
    }
    let (r, c) = (n / 2, n - n / 2);
    let gray = |b: usize| (0..1usize << b).map(|k| k ^ k >> 1).collect::<Vec<_>>();
    let names = |b: usize| gray(b).iter().map(|g| format!("{g:0b$b}")).collect();
    Some(Kmap {
        row_bits: r,
        col_bits: c,
        rows: names(r),
        cols: names(c),
        cell: gray(r).iter().map(|x| gray(c).iter().map(|y| x << c | y).collect()).collect(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Op {
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Xnor,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Ex {
    Var(usize),
    Const(bool),
    Not(Box<Ex>),
    Bin(Op, Vec<Ex>),
}
impl Ex {
    fn eval(&self, v: &dyn Fn(usize) -> bool) -> bool {
        match self {
            Ex::Var(k) => v(*k),
            Ex::Const(b) => *b,
            Ex::Not(x) => !x.eval(v),
            Ex::Bin(o, x) => {
                let mut i = x.iter().map(|x| x.eval(v));
                match o {
                    Op::And => i.all(|b| b),
                    Op::Nand => !i.all(|b| b),
                    Op::Or => i.any(|b| b),
                    Op::Nor => !i.any(|b| b),
                    Op::Xor => i.fold(false, |a, b| a ^ b),
                    Op::Xnor => !i.fold(false, |a, b| a ^ b),
                }
            }
        }
    }
    fn each(&mut self, f: &mut dyn FnMut(&mut usize)) {
        match self {
            Ex::Var(k) => f(k),
            Ex::Const(_) => {}
            Ex::Not(x) => x.each(f),
            Ex::Bin(_, x) => {
                for x in x {
                    x.each(f)
                }
            }
        }
    }
    /// Remove typed constants, so that only gates with real inputs are drawn.
    fn fold(self) -> Ex {
        match self {
            Ex::Not(x) => match x.fold() {
                Ex::Const(b) => Ex::Const(!b),
                x => Ex::Not(x.into()),
            },
            Ex::Bin(o, x) => {
                let mut x: Vec<Ex> = x.into_iter().map(Ex::fold).collect();
                let had = x.iter().filter(|x| **x == Ex::Const(true)).count();
                let zero = x.contains(&Ex::Const(false));
                let inv = matches!(o, Op::Nand | Op::Nor | Op::Xnor);
                let n = x.len();
                x.retain(|x| !matches!(x, Ex::Const(_)));
                let forced = match o {
                    Op::And | Op::Nand if zero => Some(false),
                    Op::Or | Op::Nor if had > 0 => Some(true),
                    _ => None,
                };
                if let Some(b) = forced {
                    return Ex::Const(b != inv);
                }
                if x.len() == n {
                    return Ex::Bin(o, x);
                }
                let base = matches!(o, Op::And | Op::Nand);
                let odd = matches!(o, Op::Xor | Op::Xnor) && had % 2 == 1;
                let not = inv != odd;
                let y = match x.len() {
                    0 => Ex::Const(base),
                    1 => x.remove(0),
                    _ => Ex::Bin(
                        match o {
                            Op::Nand => Op::And,
                            Op::Nor => Op::Or,
                            Op::Xnor => Op::Xor,
                            o => o,
                        },
                        x,
                    ),
                };
                if not {
                    Ex::Not(y.into()).fold()
                } else {
                    y
                }
            }
            x => x,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Var(String),
    Const(bool),
    Op(Op),
    Not,
    Prime,
    Open,
    Close,
}
struct Parsed {
    out: String,
    names: Vec<String>,
    ex: Ex,
}
fn tokens(s: &str) -> Result<Vec<(Tok, usize)>, String> {
    let c: Vec<char> = s.chars().collect();
    let mut o = vec![];
    let mut i = 0;
    while i < c.len() {
        let at = i + 1;
        let twice = c.get(i + 1) == Some(&c[i]);
        let k = match c[i] {
            x if x.is_whitespace() => {
                i += 1;
                continue;
            }
            '+' | '∨' => Tok::Op(Op::Or),
            '|' => {
                i += twice as usize;
                Tok::Op(Op::Or)
            }
            '&' => {
                i += twice as usize;
                Tok::Op(Op::And)
            }
            '·' | '*' | '.' | '∧' | '∙' | '⋅' | '•' => Tok::Op(Op::And),
            '^' | '⊕' => Tok::Op(Op::Xor),
            '⊙' => Tok::Op(Op::Xnor),
            '!' | '~' | '¬' | '/' => Tok::Not,
            '\'' | '’' | '‘' | '′' | '´' | '`' | '\u{304}' | '\u{305}' => Tok::Prime,
            '(' | '[' | '{' => Tok::Open,
            ')' | ']' | '}' => Tok::Close,
            '0' => Tok::Const(false),
            '1' => Tok::Const(true),
            x if x.is_alphabetic() => {
                let mut j = i;
                while j < c.len() && (c[j].is_alphanumeric() || c[j] == '_') {
                    j += 1
                }
                let w: String = c[i..j].iter().collect();
                i = j;
                match w.to_lowercase().as_str() {
                    "and" => o.push((Tok::Op(Op::And), at)),
                    "or" => o.push((Tok::Op(Op::Or), at)),
                    "xor" => o.push((Tok::Op(Op::Xor), at)),
                    "nand" => o.push((Tok::Op(Op::Nand), at)),
                    "nor" => o.push((Tok::Op(Op::Nor), at)),
                    "xnor" => o.push((Tok::Op(Op::Xnor), at)),
                    "not" => o.push((Tok::Not, at)),
                    // each capital starts a new input: AB is A·B, S1S0 is S1·S0, Cin is one input
                    _ => {
                        let mut v: Vec<String> = vec![];
                        for x in w.chars() {
                            if v.is_empty() || x.is_uppercase() {
                                v.push(String::new())
                            }
                            v.last_mut().unwrap().push(x)
                        }
                        o.extend(v.into_iter().map(|v| (Tok::Var(v), at)))
                    }
                }
                continue;
            }
            x => {
                return Err(format!(
                    "{} «{x}» ({} {at})",
                    t("No entiendo el símbolo", "I don't understand the symbol"),
                    t("posición", "position")
                ))
            }
        };
        o.push((k, at));
        i += 1
    }
    Ok(o)
}
struct Parser {
    t: Vec<(Tok, usize)>,
    i: usize,
    names: Vec<String>,
    deep: usize,
}
impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i).map(|x| &x.0)
    }
    /// 0: or, nor · 1: xor, xnor · 2: and, nand and factors written side by side
    fn level(&mut self, l: usize) -> Result<Ex, String> {
        if l == 3 {
            return self.factor();
        }
        let mut a = self.level(l + 1)?;
        loop {
            let o = match self.peek() {
                Some(Tok::Op(o))
                    if matches!(
                        (l, o),
                        (0, Op::Or | Op::Nor) | (1, Op::Xor | Op::Xnor) | (2, Op::And | Op::Nand)
                    ) =>
                {
                    let o = *o;
                    self.i += 1;
                    o
                }
                Some(Tok::Var(_) | Tok::Const(_) | Tok::Not | Tok::Open) if l == 2 => Op::And,
                _ => return Ok(a),
            };
            let b = self.level(l + 1)?;
            a = match a {
                Ex::Bin(p, mut v) if p == o && matches!(o, Op::And | Op::Or) => {
                    v.push(b);
                    Ex::Bin(o, v)
                }
                a => Ex::Bin(o, vec![a, b]),
            }
        }
    }
    fn factor(&mut self) -> Result<Ex, String> {
        self.deep += 1;
        let x = if self.deep > 50 {
            Err(t(
                "Hay demasiados paréntesis o negaciones anidados",
                "Too many nested parentheses or negations",
            )
            .into())
        } else {
            self.factor_in()
        };
        self.deep -= 1;
        x
    }
    fn factor_in(&mut self) -> Result<Ex, String> {
        let here = self.t.get(self.i).cloned();
        self.i += 1;
        let mut x = match here {
            Some((Tok::Not, _)) => return Ok(Ex::Not(self.factor()?.into())),
            Some((Tok::Const(b), _)) => Ex::Const(b),
            Some((Tok::Var(n), _)) => {
                let k = self.names.iter().position(|q| q.to_lowercase() == n.to_lowercase()).unwrap_or_else(
                    || {
                        self.names.push(n);
                        self.names.len() - 1
                    },
                );
                Ex::Var(k)
            }
            Some((Tok::Open, at)) => {
                let x = self.level(0)?;
                if self.peek() != Some(&Tok::Close) {
                    return Err(format!(
                        "{} {at}",
                        t(
                            "Falta cerrar el paréntesis de la posición",
                            "Missing the closing parenthesis for position"
                        )
                    ));
                }
                self.i += 1;
                x
            }
            Some((_, at)) => {
                return Err(format!(
                    "{} {at}",
                    t("Falta una entrada antes de la posición", "An input is missing before position")
                ))
            }
            None => {
                return Err(t(
                    "La expresión termina antes de tiempo: falta una entrada",
                    "The expression ends too soon: an input is missing",
                )
                .into())
            }
        };
        let from = self.i;
        while self.peek() == Some(&Tok::Prime) && self.i - from < 50 {
            self.i += 1;
            x = Ex::Not(x.into())
        }
        Ok(x)
    }
}
fn parse(s: &str) -> Result<Parsed, String> {
    let (out, body) = match s.split_once('=') {
        Some((a, b)) => (a.trim().to_string(), b),
        None => ("F".into(), s),
    };
    if out.is_empty()
        || !out.chars().all(|c| c.is_alphanumeric() || "_'(), ".contains(c))
        || body.contains('=')
    {
        return Err(t(
            "Antes del = va solo el nombre de la salida, por ejemplo F = A·B",
            "Only the output name goes before the =, for example F = A·B",
        )
        .into());
    }
    if body.trim().is_empty() {
        return Err(t(
            "Escribe una expresión, por ejemplo A·B + C'",
            "Type an expression, for example A·B + C'",
        )
        .into());
    }
    if body.chars().count() > 1000 {
        return Err(t(
            "La expresión es demasiado larga (máximo 1000 caracteres)",
            "The expression is too long (1000 characters at most)",
        )
        .into());
    }
    let mut p = Parser { t: tokens(body)?, i: 0, names: vec![], deep: 0 };
    let mut ex = p.level(0)?;
    if let Some((k, at)) = p.t.get(p.i) {
        return Err(if *k == Tok::Close {
            format!("{} {at}", t("Sobra el paréntesis de la posición", "Extra parenthesis at position"))
        } else {
            format!("{} {at}", t("No se entiende lo que sigue en la posición", "Unexpected text at position"))
        });
    }
    if p.names.len() > MAX {
        return Err(format!(
            "{} {MAX} {} ({})",
            t("Se aceptan hasta", "At most"),
            t("entradas", "inputs are accepted"),
            p.names.join(", ")
        ));
    }
    // alphabetical, with numbers in order: A, B, S0, S1, S10
    let key = |s: &String| {
        let k = s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        (s[..k].to_lowercase(), s[k..].parse::<u64>().unwrap_or(0), s.clone())
    };
    let mut names = p.names.clone();
    names.sort_by_key(key);
    let to: Vec<usize> = p.names.iter().map(|n| names.iter().position(|q| q == n).unwrap()).collect();
    ex.each(&mut |k| *k = to[*k]);
    Ok(Parsed { out, names, ex })
}
/// Input names (alphabetical, the first is the most significant) and minterms of an expression as students type it:
/// `A·B + C'`, `A*B+!C`, `(A xor B) & C`, `F = AB + ~C`. Upper and lower case are the same input.
pub fn parse_expr(s: &str) -> Result<(Vec<String>, Vec<usize>), String> {
    let p = parse(s)?;
    let n = p.names.len();
    let m = (0..1usize << n).filter(|r| p.ex.eval(&|k| r >> (n - 1 - k) & 1 == 1)).collect();
    Ok((p.names, m))
}

/// One gate of the drawing; `from` holds signal numbers (inputs first, then gates).
struct Gate {
    ty: &'static str,
    from: Vec<usize>,
    level: usize,
    row: i32,
}
struct Draw {
    n: usize,
    g: Vec<Gate>,
    seen: HashMap<(&'static str, Vec<usize>), usize>,
    rows: i32,
}
impl Draw {
    fn level(&self, s: usize) -> usize {
        if s < self.n {
            0
        } else {
            self.g[s - self.n].level
        }
    }
    /// Gates are numbered as they are placed; equal ones are drawn once. Each takes its own row, between its operands.
    fn gate(&mut self, ty: &'static str, args: &[&dyn Fn(&mut Draw) -> usize]) -> usize {
        let half = args.len().div_ceil(2);
        let mut from = vec![];
        let mut row = 0;
        for (k, a) in args.iter().enumerate() {
            from.push(a(self));
            if k + 1 == half {
                row = self.rows;
                self.rows += 1
            }
        }
        let key = (ty, from.clone());
        let old = self.seen.get(&key).copied();
        let follows = ty == "not" && from[0] >= self.n;
        if (old.is_some() || follows) && row == self.rows - 1 {
            self.rows -= 1
        }
        if let Some(s) = old {
            return s;
        }
        // an inverter after a gate sits on the same row
        if follows {
            row = self.g[from[0] - self.n].row
        }
        let level = 1 + from.iter().map(|s| self.level(*s)).max().unwrap_or(0);
        self.g.push(Gate { ty, from, level, row });
        let s = self.n + self.g.len() - 1;
        self.seen.insert(key, s);
        s
    }
    /// AND or OR of any number of operands, as a tree of 2 and 3 input gates.
    fn wide(&mut self, two: &'static str, three: &'static str, x: &[Ex]) -> usize {
        if x.len() == 1 {
            return self.put(&x[0]);
        }
        let parts = if x.len() == 3 || x.len() > 6 { 3 } else { 2 };
        let c: Vec<_> =
            x.chunks(x.len().div_ceil(parts)).map(|x| move |d: &mut Draw| d.wide(two, three, x)).collect();
        self.gate(
            if parts == 3 { three } else { two },
            &c.iter().map(|f| f as &dyn Fn(&mut Draw) -> usize).collect::<Vec<_>>(),
        )
    }
    fn put(&mut self, e: &Ex) -> usize {
        match e {
            Ex::Var(k) => *k,
            Ex::Const(_) => unreachable!("removed by fold"),
            Ex::Not(x) => self.gate("not", &[&|d| d.put(x)]),
            Ex::Bin(Op::And, x) => self.wide("and", "and3", x),
            Ex::Bin(Op::Or, x) => self.wide("or", "or3", x),
            Ex::Bin(o, x) => self.gate(
                match o {
                    Op::Nand => "nand",
                    Op::Nor => "nor",
                    Op::Xor => "xor",
                    _ => "xnor",
                },
                &[&|d| d.put(&x[0]), &|d| d.put(&x[1])],
            ),
        }
    }
}
/// Draw an expression as written: inputs on the left, one gate per operation, a probe on the right.
/// Every signal gets its own vertical track after its driver and no two horizontal runs share a row, so nothing touches by accident.
pub fn build_circuit(expr: &str) -> Result<Doc, String> {
    let p = parse(expr)?;
    let ex = p.ex.fold();
    if let Ex::Const(b) = ex {
        return Err(format!(
            "{} {}: {}",
            t("La expresión siempre vale", "The expression is always"),
            b as u8,
            t("no hay circuito que dibujar", "there is no circuit to draw")
        ));
    }
    let n = p.names.len();
    let mut d = Draw { n, g: vec![], seen: HashMap::new(), rows: 0 };
    let root = d.put(&ex);
    let (gates, rows) = (d.g.len() as i32, d.rows);
    let levels = d.level(root);
    let top = 6 + 4 * ((n as i32 - rows) / 2).max(0);
    let first = 6 + 2 + 4 * ((rows - n as i32) / 2).max(0);
    let row = |s: usize| if s < n { first + 4 * s as i32 } else { top + 4 * d.g[s - n].row };
    let mut sinks: Vec<Vec<(usize, i32)>> = vec![vec![]; n + gates as usize];
    for g in &d.g {
        for (k, s) in g.from.iter().enumerate() {
            sinks[*s].push((
                g.level,
                top + 4 * g.row
                    + match g.from.len() {
                        1 => 0,
                        2 => 2 * k as i32 - 1,
                        _ => k as i32 - 1,
                    },
            ))
        }
    }
    sinks[root].push((levels + 1, row(root)));
    let bent = |s: usize| sinks[s].iter().any(|q| q.1 != row(s));
    let mut track: HashMap<usize, i32> = HashMap::new();
    let mut x = vec![4i32];
    for l in 0..=levels {
        let mut at = x[l] + 2;
        for s in (0..sinks.len()).filter(|s| d.level(*s) == l && bent(*s)) {
            at += 1;
            track.insert(s, at);
        }
        x.push(at + 2 + 2)
    } // pins are 2 away from a part's centre
    let mut doc = Doc::default();
    for (k, name) in p.names.iter().enumerate() {
        add(&mut doc, make("logicin", x[0], row(k), 0, &[("name", name)]));
    }
    for g in &d.g {
        add(&mut doc, make(g.ty, x[g.level], top + 4 * g.row, 0, &[]));
    }
    add(&mut doc, make("probe", x[levels + 1], row(root), 0, &[("name", &p.out)]));
    let mut w = |a: Pt, b: Pt| {
        if a != b {
            doc.wires.push(Wire { id: 0, x1: a.0, y1: a.1, x2: b.0, y2: b.1, c: 0 })
        }
    };
    for (s, to) in sinks.iter().enumerate().filter(|x| !x.1.is_empty()) {
        let (x0, y0) = (x[d.level(s)] + 2, row(s));
        let tx = track.get(&s).copied().unwrap_or(x0);
        w((x0, y0), (tx, y0));
        let ys = to.iter().map(|q| q.1).chain([y0]);
        w((tx, ys.clone().min().unwrap()), (tx, ys.max().unwrap()));
        for (l, y) in to {
            w((tx, *y), (x[*l] - 2, *y))
        }
    }
    wires::clean(&mut doc);
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{analysis::Rng, compile::nets_of, parts};
    fn names(n: usize) -> Vec<String> {
        ["A", "B", "C", "D", "E", "F"][..n].iter().map(|s| s.to_string()).collect()
    }
    fn ms(e: &str) -> Vec<usize> {
        parse_expr(e).unwrap_or_else(|x| panic!("{e}: {x}")).1
    }
    #[test]
    fn textbook_minimizations() {
        assert_eq!(sop_text(&names(3), &minimize(3, &[0, 2, 4, 6, 7], &[])), "A·B + C'");
        let z = maxterms(3, &[0, 2, 4, 6, 7], &[]);
        assert_eq!(z, [1, 3, 5]);
        assert_eq!(pos_text(&names(3), &minimize(3, &z, &[])), "(A + C')·(B + C')");
        assert_eq!(
            sop_text(&names(4), &minimize(4, &[4, 8, 10, 11, 12, 15], &[9, 14])).matches('+').count(),
            2
        );
        assert_eq!(sop_text(&names(2), &minimize(2, &[1, 2], &[])), "A·B' + A'·B");
        assert_eq!(minimize(3, &[0, 1, 2, 5, 6, 7], &[]).len(), 3, "cyclic cover");
        assert_eq!(sop_text(&names(2), &minimize(2, &[], &[])), "0");
        assert_eq!(sop_text(&names(2), &minimize(2, &[0, 1, 2, 3], &[])), "1");
        assert_eq!(sop_text(&names(2), &minimize(2, &[0], &[1, 2, 3])), "1");
        assert_eq!(pos_text(&names(2), &[]), "1");
        assert_eq!(pos_text(&names(2), &minimize(2, &[0, 1, 2, 3], &[])), "0");
        assert_eq!(pos_text(&names(2), &minimize(2, &[0], &[])), "A + B");
        assert_eq!(canonical(&[4, 0, 1], &[]), "Σm(0,1,4)");
        assert_eq!(canonical(&[1], &[3, 2]), "Σm(1) + d(2,3)");
    }
    /// All functions of 3 inputs and a sample of 4: the cover is right and no smaller one exists.
    #[test]
    fn covers_are_minimal() {
        let best = |n: usize, f: usize| -> u32 {
            let all: Vec<(u64, u32)> = (0..1u32 << n)
                .flat_map(|c| {
                    (0..1u32 << n).filter(move |v| v & !c == 0).map(move |v| Implicant { care: c, val: v })
                })
                .map(|i| {
                    (
                        (0..1usize << n).filter(|m| i.covers(*m)).fold(0u64, |a, m| a | 1 << m),
                        1000 + i.literals(),
                    )
                })
                .filter(|x| x.0 & !(f as u64) == 0)
                .collect();
            let mut dp = vec![u32::MAX; f + 1];
            dp[0] = 0;
            for s in 1..=f {
                if s & !f > 0 {
                    continue;
                }
                let low = 1u64 << s.trailing_zeros();
                dp[s] =
                    all.iter().filter(|x| x.0 & low > 0).map(|x| dp[s & !(x.0 as usize)] + x.1).min().unwrap()
            }
            dp[f]
        };
        let mut r = Rng(7);
        let mut list: Vec<(usize, usize)> = (0..256).map(|f| (3, f)).collect();
        list.extend((0..60).map(|_| (4, (r.f() * 65536.0) as usize)));
        for (n, f) in list {
            let on: Vec<usize> = (0..1 << n).filter(|m| f >> m & 1 == 1).collect();
            let c = minimize(n, &on, &[]);
            for m in 0..1 << n {
                assert_eq!(c.iter().any(|i| i.covers(m)), on.contains(&m), "f {f:x} m {m}")
            }
            assert_eq!(c.iter().map(|i| 1000 + i.literals()).sum::<u32>(), best(n, f), "f {f:x}")
        }
    }
    #[test]
    fn six_inputs_stay_fast() {
        let mut r = Rng(99);
        let mut worst = 0;
        for k in 0..60 {
            let (mut on, mut dc) = (vec![], vec![]);
            let p = 0.2 + 0.01 * k as f64;
            for m in 0..64 {
                let x = r.f();
                if x < p {
                    on.push(m)
                } else if x < p + 0.1 {
                    dc.push(m)
                }
            }
            let t = std::time::Instant::now();
            let c = minimize(6, &on, &dc);
            worst = worst.max(t.elapsed().as_millis());
            for m in 0..64 {
                let v = c.iter().any(|i| i.covers(m));
                assert!(dc.contains(&m) || v == on.contains(&m))
            }
        }
        let t = std::time::Instant::now();
        let c = minimize(6, &(1..63).collect::<Vec<_>>(), &[]);
        assert_eq!(c.len(), 6);
        println!("6 inputs: worst {worst} ms, cyclic {} ms", t.elapsed().as_millis());
        assert!(worst < 3000);
    }
    #[test]
    fn karnaugh_layout() {
        let k = karnaugh(4).unwrap();
        assert_eq!(k.rows, ["00", "01", "11", "10"]);
        assert_eq!(k.cell[2], [12, 13, 15, 14]);
        assert_eq!(k.cell[3], [8, 9, 11, 10]);
        let k3 = karnaugh(3).unwrap();
        assert_eq!((k3.rows.len(), k3.cols.len(), k3.cell[1].clone()), (2, 4, vec![4, 5, 7, 6]));
        assert_eq!(karnaugh(2).unwrap().cell, [[0, 1], [2, 3]]);
        assert!(karnaugh(1).is_none() && karnaugh(5).is_none());
        assert_eq!(
            k.covered(&Implicant { care: 0b0101, val: 0 }),
            [(0, 0), (0, 3), (3, 0), (3, 3)],
            "the four corners"
        );
    }
    #[test]
    fn expressions_as_students_type_them() {
        for e in [
            "A·B + C'",
            "A*B+!C",
            "AB+~C",
            "F = A.B | ¬C",
            "(a & b) || not c",
            "((AB)' C)'",
            "A and B or /C",
            "A B + C’",
        ] {
            let (n, m) = parse_expr(e).unwrap();
            assert_eq!(n.iter().map(|x| x.to_uppercase()).collect::<Vec<_>>(), ["A", "B", "C"]);
            assert_eq!(m, [0, 2, 4, 6, 7], "{e}")
        }
        assert_eq!(ms("(A xor B) & C"), [3, 5]);
        assert_eq!(ms("A ⊕ B"), ms("AB' + A'B"));
        assert_eq!(ms("A xor B C"), ms("A xor (B·C)"));
        assert_eq!(ms("A nand B"), [0, 1, 2]);
        assert_eq!(ms("A nor B"), [0]);
        assert_eq!(ms("A xnor B"), [0, 3]);
        assert_eq!(ms("A''"), [1]);
        assert_eq!(ms("C + B·0"), [1, 3]);
        assert_eq!(parse_expr("Cin(S1 + S0)' + S10").unwrap().0, ["Cin", "S0", "S1", "S10"]);
        assert_eq!(parse_expr("1").unwrap(), (vec![], vec![0]));
        crate::util::set_lang(crate::util::Lang::Es);
        for (e, m) in [
            ("", "Escribe"),
            ("A +", "termina"),
            ("(A·B", "cerrar"),
            ("A)", "Sobra"),
            ("A + · B", "antes de la posición 5"),
            ("A # B", "«#»"),
            ("A+B+C+D+E+G+H", "hasta 6"),
            ("A = B = C", "antes del ="),
            ("+A", "posición 1"),
            ("A 2", "«2»"),
        ] {
            let x = parse_expr(e).unwrap_err();
            assert!(x.to_lowercase().contains(&m.to_lowercase()), "{e}: {x}")
        }
        assert!(build_circuit("A·0").is_err());
        for bad in
            ["(".repeat(5000), "(".repeat(900), "!".repeat(900) + "A", "A".to_string() + &"'".repeat(900)]
        {
            assert!(parse_expr(&bad).is_err())
        }
        assert!(build_circuit(&vec!["A"; 400].join("^")).is_ok());
        let mut r = Rng(5);
        for _ in 0..200 {
            let n = 2 + (r.f() * 5.0) as usize;
            let on: Vec<usize> = (0..1 << n).filter(|_| r.f() < 0.5).collect();
            let nm = names(n);
            let z = minimize(n, &maxterms(n, &on, &[]), &[]);
            for s in [sop_text(&nm, &minimize(n, &on, &[])), pos_text(&nm, &z)] {
                let (got, m) = parse_expr(&s).unwrap_or_else(|e| panic!("{s}: {e}"));
                if got == nm {
                    assert_eq!(m, on, "{s}")
                }
            }
        }
    }
    /// Evaluate the drawing gate by gate from its nets, without the engine.
    pub fn solve(d: &Doc, bit: &dyn Fn(usize) -> bool) -> bool {
        let m = nets_of(&d.comps, &d.wires);
        let net = |p: &Part, k: usize| m.of[&parts::get(&p.ty).unwrap().pin(p, k)].clone();
        let mut v: HashMap<String, bool> = HashMap::new();
        for (k, p) in d.comps.iter().filter(|p| p.ty == "logicin").enumerate() {
            assert!(v.insert(net(p, 0), bit(k)).is_none(), "two inputs joined")
        }
        for p in &d.comps {
            let i = |k: usize| {
                v.get(&net(p, k)).copied().unwrap_or_else(|| panic!("{} pin {k} has no driver", p.id))
            };
            let (o, x) = match p.ty.as_str() {
                "logicin" => continue,
                "probe" => return i(0),
                "not" => (1, !i(0)),
                "and" => (2, i(0) && i(1)),
                "or" => (2, i(0) || i(1)),
                "nand" => (2, !(i(0) && i(1))),
                "nor" => (2, !(i(0) || i(1))),
                "xor" => (2, i(0) ^ i(1)),
                "xnor" => (2, i(0) == i(1)),
                "and3" => (3, i(0) && i(1) && i(2)),
                "or3" => (3, i(0) || i(1) || i(2)),
                t => panic!("{t}"),
            };
            assert!(v.insert(net(p, o), x).is_none(), "{} output joined to another", p.id)
        }
        panic!("no probe")
    }
    fn random(r: &mut Rng, depth: usize) -> String {
        if depth == 0 || r.f() < 0.15 {
            return ["A", "B", "C", "D", "E", "G"][(r.f() * 6.0) as usize].into();
        }
        let (a, b) = (random(r, depth - 1), random(r, depth - 1));
        match (r.f() * 10.0) as usize {
            0..=2 => format!("({a}·{b})"),
            3..=5 => format!("({a}+{b})"),
            6 => format!("({a})'"),
            7 => format!("({a} xor {b})"),
            8 => format!("({a} nand {b})"),
            _ => format!("({a}·{b}·{}+{a}')", random(r, depth - 1)),
        }
    }
    #[test]
    fn drawings_match_their_expression() {
        let mut r = Rng(3);
        let mut list: Vec<String> =
            ["A", "A'", "A''", "A + B·0", "A·A", "ABCDEG", "A+B+C+D+E+G+A'+B'", "(ABCD)' + (ABCD)'·E"]
                .map(String::from)
                .to_vec();
        list.extend((0..300).map(|_| random(&mut r, 4)));
        for e in list {
            let (n, m) = parse_expr(&e).unwrap();
            let d = build_circuit(&e).unwrap();
            for k in 0..1usize << n.len() {
                assert_eq!(solve(&d, &|i| k >> (n.len() - 1 - i) & 1 == 1), m.contains(&k), "{e} row {k}")
            }
            for w in &d.wires {
                assert!(w.x1 == w.x2 || w.y1 == w.y2)
            }
            for (i, a) in d.comps.iter().enumerate() {
                for b in &d.comps[i + 1..] {
                    assert!((a.x - b.x).abs() >= 4 || (a.y - b.y).abs() >= 4, "{e}: {} over {}", a.id, b.id)
                }
            }
        }
    }
}
