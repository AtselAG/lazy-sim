//! Tokens and a small C preprocessor (macros with and without arguments, conditionals).
use cs_core::util::t;
use std::collections::{HashMap, HashSet};
#[derive(Clone, Debug, PartialEq)]
pub enum K {
    Id(String),
    /// Value, unsigned, and how many L it has.
    Int(u64, bool, u8),
    Flt(f64),
    Str(String),
    Chr(u8),
    Op(&'static str),
    End,
}
#[derive(Clone, Debug)]
pub struct Tok {
    pub k: K,
    pub line: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bad {
    pub msg: String,
    pub line: u32,
}
pub type Res<T> = Result<T, Bad>;
pub fn bad<T>(line: u32, m: impl Into<String>) -> Res<T> {
    Err(Bad { msg: m.into(), line })
}
const OPS: [&str; 49] = [
    "##", "#", "<<=", ">>=", "...", "==", "!=", "<=", ">=", "&&", "||", "++", "--", "+=", "-=", "*=", "/=",
    "%=", "&=", "|=", "^=", "->", "<<", ">>", "::", "+", "-", "*", "/", "%", "=", "<", ">", "!", "~", "&",
    "|", "^", "?", ":", ";", ",", ".", "(", ")", "[", "]", "{", "}",
];
fn esc(c: &[u8], i: &mut usize) -> u8 {
    let x = c.get(*i).copied().unwrap_or(0);
    *i += 1;
    match x {
        b'n' => 10,
        b't' => 9,
        b'r' => 13,
        b'a' => 7,
        b'b' => 8,
        b'0'..=b'7' => {
            let mut v = (x - b'0') as u32;
            while v < 32 && c.get(*i).map_or(false, |d| (b'0'..=b'7').contains(d)) {
                v = v * 8 + (c[*i] - b'0') as u32;
                *i += 1
            }
            v as u8
        }
        b'x' => {
            let mut v = 0u32;
            let mut n = 0;
            while n < 2 && c.get(*i).map_or(false, |d| d.is_ascii_hexdigit()) {
                v = v * 16 + (c[*i] as char).to_digit(16).unwrap();
                *i += 1;
                n += 1
            }
            v as u8
        }
        o => o,
    }
}
fn tokens(s: &str, line: u32) -> Res<Vec<Tok>> {
    let c = s.as_bytes();
    let mut i = 0;
    let mut o = vec![];
    while i < c.len() {
        let x = c[i];
        if x.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if x.is_ascii_alphabetic() || x == b'_' {
            let a = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == b'_') {
                i += 1
            }
            o.push(Tok { k: K::Id(s[a..i].into()), line });
            continue;
        }
        if x.is_ascii_digit() || (x == b'.' && c.get(i + 1).map_or(false, |d| d.is_ascii_digit())) {
            let a = i;
            let radix = if x == b'0' && matches!(c.get(i + 1), Some(b'x' | b'X')) {
                i += 2;
                16
            } else if x == b'0' && matches!(c.get(i + 1), Some(b'b' | b'B')) {
                i += 2;
                2
            } else {
                10
            };
            let st = i;
            let mut fl = false;
            while i < c.len() {
                let d = c[i];
                if d == b'\'' && c.get(i + 1).map_or(false, |q| q.is_ascii_hexdigit())
                    || d.is_ascii_digit()
                    || (radix == 16 && d.is_ascii_hexdigit())
                {
                    i += 1
                } else if radix == 10 && d == b'.' {
                    fl = true;
                    i += 1
                } else if radix == 10
                    && matches!(d, b'e' | b'E')
                    && c.get(i + 1).map_or(false, |q| {
                        q.is_ascii_digit()
                            || ((*q == b'-' || *q == b'+')
                                && c.get(i + 2).map_or(false, |r| r.is_ascii_digit()))
                    })
                {
                    fl = true;
                    i += 2
                } else {
                    break;
                }
            }
            let body = s[if radix == 10 { a } else { st }..i].replace('\'', "");
            let (mut u, mut l) = (false, 0u8);
            while i < c.len() && c[i].is_ascii_alphabetic() {
                match c[i] {
                    b'u' | b'U' => u = true,
                    b'l' | b'L' => l = l.saturating_add(1),
                    b'f' | b'F' => fl = true,
                    _ => {
                        return bad(
                            line,
                            format!(
                                "{} '{}'",
                                t("Número mal escrito cerca de", "Malformed number near"),
                                &s[a..=i]
                            ),
                        )
                    }
                }
                i += 1
            }
            let k = if fl {
                K::Flt(body.parse().unwrap_or(0.0))
            } else {
                let oct = radix == 10
                    && body.len() > 1
                    && body.starts_with('0')
                    && body.bytes().all(|b| (b'0'..=b'7').contains(&b));
                match u64::from_str_radix(&body, if oct { 8 } else { radix }) {
                    Ok(v) => K::Int(v, u, l),
                    Err(_) => {
                        return bad(
                            line,
                            format!("{} '{}'", t("Número mal escrito:", "Malformed number:"), &s[a..i]),
                        )
                    }
                }
            };
            o.push(Tok { k, line });
            continue;
        }
        if x == b'"' {
            i += 1;
            let mut v = vec![];
            loop {
                match c.get(i) {
                    None => return bad(line, t("Falta cerrar unas comillas", "A string is never closed")),
                    Some(b'"') => {
                        i += 1;
                        break;
                    }
                    Some(b'\\') => {
                        i += 1;
                        v.push(esc(c, &mut i))
                    }
                    Some(q) => {
                        v.push(*q);
                        i += 1
                    }
                }
            }
            let txt = String::from_utf8(v.clone()).unwrap_or_else(|_| v.iter().map(|b| *b as char).collect());
            if let Some(Tok { k: K::Str(p), .. }) = o.last_mut() {
                p.push_str(&txt)
            } else {
                o.push(Tok { k: K::Str(txt), line })
            }
            continue;
        }
        if x == b'\'' {
            i += 1;
            let v = if c.get(i) == Some(&b'\\') {
                i += 1;
                esc(c, &mut i)
            } else {
                let ch = s[i..].chars().next().unwrap_or(' ');
                i += ch.len_utf8();
                ch as u32 as u8
            };
            if c.get(i) != Some(&b'\'') {
                return bad(
                    line,
                    t("Las comillas simples llevan un solo carácter", "Single quotes hold one character"),
                );
            }
            i += 1;
            o.push(Tok { k: K::Chr(v), line });
            continue;
        }
        match OPS.iter().find(|p| s[i..].starts_with(**p)) {
            Some(p) => {
                o.push(Tok { k: K::Op(p), line });
                i += p.len()
            }
            None => {
                let ch = s[i..].chars().next().unwrap();
                let why = match ch {
                    '“' | '”' | '‘' | '’' | '«' | '»' => {
                        t(". Usa comillas rectas, como \" o '", ". Use straight quotes, like \" or '")
                    }
                    c if c.is_alphabetic() => t(
                        ". Los nombres solo llevan letras sin acento ni ñ, números y _",
                        ". Names only take plain letters, digits and _",
                    ),
                    _ => "",
                };
                return bad(
                    line,
                    format!(
                        "{} '{ch}'{why}",
                        t("No entiendo el carácter", "I don't understand the character")
                    ),
                );
            }
        }
    }
    Ok(o)
}
/// Remove comments but keep the line count.
fn strip(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut o = String::with_capacity(s.len());
    let mut i = 0;
    let mut q: Option<char> = None;
    while i < c.len() {
        let x = c[i];
        if let Some(e) = q {
            o.push(x);
            if x == '\\' && i + 1 < c.len() {
                o.push(c[i + 1]);
                i += 1
            } else if x == e || x == '\n' {
                q = None
            }
            i += 1;
            continue;
        }
        if x == '"' || (x == '\'' && !(i > 0 && c[i - 1].is_ascii_hexdigit())) {
            q = Some(x);
            o.push(x);
            i += 1
        } else if x == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1
            }
        } else if x == '/' && c.get(i + 1) == Some(&'*') {
            i += 2;
            while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                if c[i] == '\n' {
                    o.push('\n')
                }
                i += 1
            }
            i += 2;
            o.push(' ')
        } else {
            o.push(x);
            i += 1
        }
    }
    o
}
#[derive(Clone)]
struct Mac {
    args: Option<Vec<String>>,
    /// The last argument takes all the remaining values.
    rest: bool,
    body: Vec<Tok>,
}
#[derive(Default)]
pub struct Pre {
    macs: HashMap<String, Mac>,
    pub libs: HashSet<String>,
    /// Headers the program asks for, with their line.
    pub asked: Vec<(String, u32)>,
    /// Macros of the program that end in `;` or start with `=`, a common slip.
    pub odd: Vec<(String, u32, &'static str)>,
}
impl Pre {
    pub fn define(&mut self, n: &str, v: &str) {
        self.macs.insert(n.into(), Mac { args: None, rest: false, body: tokens(v, 0).unwrap_or_default() });
    }
    /// Tokens of a source file with macros applied. `user` keeps real line numbers; library text reports line 0.
    pub fn run(&mut self, src: &str, user: bool) -> Res<Vec<Tok>> {
        let s = strip(src);
        let mut out = vec![];
        let mut on: Vec<(bool, bool)> = vec![];
        let mut it = s.split('\n').enumerate();
        let mut run: Vec<Tok> = vec![];
        while let Some((n, l)) = it.next() {
            let ln = if user { n as u32 + 1 } else { 0 };
            let mut l = l.trim_end_matches('\r').to_string();
            while l.ends_with('\\') {
                l.pop();
                if let Some((_, m)) = it.next() {
                    l.push_str(m.trim_end_matches('\r'))
                } else {
                    break;
                }
            }
            let tr = l.trim();
            let live = on.iter().all(|x| x.0);
            if let Some(d) = tr.strip_prefix('#') {
                let d = d.trim();
                let (w, rest) = d.split_at(d.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(d.len()));
                let rest = rest.trim();
                match w {
                    "include" => {
                        if live {
                            let e = rest
                                .char_indices()
                                .skip(1)
                                .find(|c| matches!(c.1, '>' | '"'))
                                .map_or(rest.len(), |c| c.0);
                            let n = rest[..e].trim_matches(|c| "<>\" ".contains(c)).to_string();
                            if user {
                                self.asked.push((n.clone(), ln))
                            }
                            self.libs.insert(n);
                        }
                    }
                    "define" if live => {
                        let e = rest
                            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                            .unwrap_or(rest.len());
                        let name = &rest[..e];
                        let after = &rest[e..];
                        if name.is_empty() {
                            return bad(ln, t("A #define le falta el nombre", "#define needs a name"));
                        }
                        let m = if let Some(r) = after.strip_prefix('(') {
                            let z = r.find(')').ok_or(Bad {
                                msg: t("Falta ) en el #define", "Missing ) in #define").into(),
                                line: ln,
                            })?;
                            let mut ps: Vec<String> = r[..z]
                                .split(',')
                                .map(|x| x.trim().to_string())
                                .filter(|x| !x.is_empty())
                                .collect();
                            let mut more = false;
                            if let Some(p) = ps.last_mut() {
                                if let Some(q) = p.strip_suffix("...") {
                                    *p = if q.trim().is_empty() { "__VA_ARGS__".into() } else { q.trim().into() };
                                    more = true
                                }
                            }
                            Mac { args: Some(ps), rest: more, body: tokens(&r[z + 1..], ln)? }
                        } else {
                            {
                            let body = tokens(after, ln)?;
                            if user {
                                if body.len() > 1 && body.last().map(|x| &x.k) == Some(&K::Op(";")) {
                                    self.odd.push((name.into(), ln, ";"))
                                } else if body.first().map(|x| &x.k) == Some(&K::Op("=")) {
                                    self.odd.push((name.into(), ln, "="))
                                }
                            }
                            Mac { args: None, rest: false, body }
                        }
                        };
                        self.macs.insert(name.into(), m);
                    }
                    "undef" if live => {
                        self.macs.remove(rest);
                    }
                    "ifdef" | "ifndef" => {
                        let v = self.macs.contains_key(rest) == (w == "ifdef");
                        on.push((v, v))
                    }
                    "if" => {
                        let v = live && self.truth(rest, ln)?;
                        on.push((v, v))
                    }
                    "elif" => {
                        let o = on.iter().rev().skip(1).all(|x| x.0);
                        let Some(x) = on.last().copied() else { return bad(ln, "#elif?") };
                        let v = !x.1 && o && self.truth(rest, ln)?;
                        *on.last_mut().unwrap() = (v, x.1 || v)
                    }
                    "else" => {
                        let Some(x) = on.last_mut() else { return bad(ln, "#else?") };
                        *x = (!x.1, true)
                    }
                    "endif" => {
                        if on.pop().is_none() {
                            return bad(ln, "#endif?");
                        }
                    }
                    "error" if live => return bad(ln, rest),
                    "use" | "fuses" if live => {
                        return bad(
                            ln,
                            format!(
                                "#{w}: {}",
                                t(
                                    "es del compilador CCS y aquí se usa el C de XC8: #pragma config, TRISB, PORTBbits.RB0 y __delay_ms()",
                                    "belongs to the CCS compiler and this one takes XC8 C: #pragma config, TRISB, PORTBbits.RB0 and __delay_ms()"
                                )
                            ),
                        )
                    }
                    _ => {}
                }
                continue;
            }
            if live {
                run.extend(tokens(&l, ln)?)
            }
            if tr.is_empty() || tr.ends_with(';') || tr.ends_with('}') || tr.ends_with('{') {
                let r = std::mem::take(&mut run);
                self.expand(r, &mut out, &mut vec![])?
            }
        }
        self.expand(run, &mut out, &mut vec![])?;
        if !on.is_empty() {
            return bad(0, t("Falta un #endif", "Missing #endif"));
        }
        Ok(out)
    }
    /// Value of an #if line.
    fn truth(&self, s: &str, ln: u32) -> Res<bool> {
        let raw = tokens(s, ln)?;
        let mut v = vec![];
        let mut i = 0;
        while let Some(q) = raw.get(i) {
            i += 1;
            if q.k != K::Id("defined".into()) {
                v.push(q.clone());
                continue;
            }
            let par = matches!(raw.get(i), Some(Tok { k: K::Op("("), .. }));
            i += par as usize;
            let on = matches!(raw.get(i), Some(Tok { k: K::Id(n), .. }) if self.macs.contains_key(n));
            i += 1 + par as usize;
            v.push(Tok { k: K::Int(on as u64, false, 0), line: ln })
        }
        let mut o = vec![];
        self.expand(v, &mut o, &mut vec![])?;
        let mut at = 0;
        Ok(value(&o, &mut at, 0) != 0)
    }
    /// Text a macro argument was written with, for # and ##.
    fn spelled(v: &[Tok]) -> String {
        let mut s = String::new();
        for (i, q) in v.iter().enumerate() {
            let w = |k: &K| matches!(k, K::Id(_) | K::Int(..) | K::Flt(_));
            if i > 0 && (w(&v[i - 1].k) && w(&q.k) || matches!(q.k, K::Op(o) if !"()[],;.".contains(o))) {
                s.push(' ')
            }
            match &q.k {
                K::Id(x) => s.push_str(x),
                K::Int(x, u, l) => {
                    s.push_str(&x.to_string());
                    s.push_str(if *u { "U" } else { "" });
                    s.push_str(&"L".repeat(*l as usize))
                }
                K::Flt(x) => s.push_str(&x.to_string()),
                K::Str(x) => s.push_str(&format!("\"{x}\"")),
                K::Chr(x) => s.push_str(&format!("'{}'", *x as char)),
                K::Op(x) => s.push_str(x),
                K::End => {}
            }
        }
        s
    }
    fn expand(&self, v: Vec<Tok>, out: &mut Vec<Tok>, busy: &mut Vec<String>) -> Res<()> {
        let mut i = 0;
        while i < v.len() {
            let K::Id(n) = &v[i].k else {
                if let (K::Str(b), Some(Tok { k: K::Str(a), .. })) = (&v[i].k, out.last_mut()) {
                    a.push_str(b)
                } else {
                    out.push(v[i].clone())
                }
                i += 1;
                continue;
            };
            let Some(m) = self.macs.get(n).filter(|_| !busy.contains(n)) else {
                out.push(v[i].clone());
                i += 1;
                continue;
            };
            let ln = v[i].line;
            let mut body = m.body.clone();
            if let Some(ps) = &m.args {
                if v.get(i + 1).map(|t| &t.k) != Some(&K::Op("(")) {
                    out.push(v[i].clone());
                    i += 1;
                    continue;
                }
                let mut j = i + 2;
                let mut dep = 0;
                let mut args: Vec<Vec<Tok>> = vec![vec![]];
                loop {
                    let Some(q) = v.get(j) else {
                        return bad(ln, format!("{} {n}", t("Falta ) en la macro", "Missing ) in macro")));
                    };
                    match &q.k {
                        K::Op("(") | K::Op("[") | K::Op("{") => {
                            dep += 1;
                            args.last_mut().unwrap().push(q.clone())
                        }
                        K::Op(")") if dep == 0 => break,
                        K::Op(")") | K::Op("]") | K::Op("}") => {
                            dep -= 1;
                            args.last_mut().unwrap().push(q.clone())
                        }
                        K::Op(",") if dep == 0 && !(m.rest && args.len() == ps.len()) => args.push(vec![]),
                        _ => args.last_mut().unwrap().push(q.clone()),
                    }
                    j += 1
                }
                body = self.fill(&m.body, ps, &args, ln, busy)?;
                i = j
            }
            i += 1;
            for q in &mut body {
                q.line = ln
            }
            busy.push(n.clone());
            if busy.len() > 40 {
                return bad(ln, format!("{} {n}", t("La macro se repite sin fin:", "Endless macro:")));
            }
            self.expand(body, out, busy)?;
            busy.pop();
        }
        Ok(())
    }
    /// Put the arguments of a macro in its body, with # (text) and ## (join).
    fn fill(
        &self,
        m: &[Tok],
        ps: &[String],
        args: &[Vec<Tok>],
        ln: u32,
        busy: &mut Vec<String>,
    ) -> Res<Vec<Tok>> {
        let arg = |k: &K| match k {
            K::Id(x) => ps.iter().position(|p| p == x).map(|p| args.get(p).cloned().unwrap_or_default()),
            _ => None,
        };
        let mut b: Vec<Tok> = vec![];
        let mut i = 0;
        while let Some(q) = m.get(i) {
            i += 1;
            match (&q.k, m.get(i)) {
                (K::Op("#"), Some(p)) => {
                    let Some(a) = arg(&p.k) else {
                        return bad(
                            ln,
                            t("# va antes de un argumento de la macro", "# goes before a macro argument"),
                        );
                    };
                    b.push(Tok { k: K::Str(Self::spelled(&a)), line: ln });
                    i += 1
                }
                (K::Op("##"), Some(p)) => {
                    i += 1;
                    let mut r = arg(&p.k).unwrap_or_else(|| vec![p.clone()]);
                    if b.last().map(|x| &x.k) == Some(&K::Op(",")) {
                        // the GNU form `, ##__VA_ARGS__` drops the comma when there is nothing left
                        if r.is_empty() {
                            b.pop();
                        }
                    } else if let (Some(x), false) = (b.pop(), r.is_empty()) {
                        let s = Self::spelled(&[x]) + &Self::spelled(&[r.remove(0)]);
                        b.extend(tokens(&s, ln)?)
                    }
                    b.extend(r)
                }
                (k, next) => match arg(k) {
                    Some(a) if matches!(next, Some(Tok { k: K::Op("##"), .. })) => b.extend(a),
                    Some(a) => self.expand(a, &mut b, busy)?,
                    None => b.push(q.clone()),
                },
            }
        }
        Ok(b)
    }
}
/// Whole-number expression of an #if line; unknown names are 0.
fn value(o: &[Tok], i: &mut usize, min: u8) -> i64 {
    let k = o.get(*i).map(|x| &x.k);
    *i += 1;
    let mut a = match k {
        Some(K::Int(v, ..)) => *v as i64,
        Some(K::Chr(c)) => *c as i64,
        Some(K::Op("!")) => (value(o, i, 20) == 0) as i64,
        Some(K::Op("-")) => value(o, i, 20).wrapping_neg(),
        Some(K::Op("+")) => value(o, i, 20),
        Some(K::Op("~")) => !value(o, i, 20),
        Some(K::Op("(")) => {
            let v = value(o, i, 0);
            *i += 1;
            v
        }
        Some(K::Id(n)) => (n == "true") as i64,
        _ => return 0,
    };
    while let Some(K::Op(p)) = o.get(*i).map(|x| &x.k) {
        let r = match *p {
            "||" => 1,
            "&&" => 2,
            "|" => 3,
            "^" => 4,
            "&" => 5,
            "==" | "!=" => 6,
            "<" | "<=" | ">" | ">=" => 7,
            "<<" | ">>" => 8,
            "+" | "-" => 9,
            "*" | "/" | "%" => 10,
            _ => break,
        };
        if r <= min {
            break;
        }
        *i += 1;
        let c = value(o, i, r);
        a = match *p {
            "||" => (a != 0 || c != 0) as i64,
            "&&" => (a != 0 && c != 0) as i64,
            "|" => a | c,
            "^" => a ^ c,
            "&" => a & c,
            "==" => (a == c) as i64,
            "!=" => (a != c) as i64,
            "<" => (a < c) as i64,
            "<=" => (a <= c) as i64,
            ">" => (a > c) as i64,
            ">=" => (a >= c) as i64,
            "<<" => a.wrapping_shl(c as u32),
            ">>" => a.wrapping_shr(c as u32),
            "+" => a.wrapping_add(c),
            "-" => a.wrapping_sub(c),
            "*" => a.wrapping_mul(c),
            "/" => a.checked_div(c).unwrap_or(0),
            _ => a.checked_rem(c).unwrap_or(0),
        }
    }
    a
}
