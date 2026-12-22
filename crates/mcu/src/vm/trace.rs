//! Recording of a run, line by line, so the editor can walk through it in either direction.
//! The program is run again with `Input::trace` set: the result is the same, and nothing is paid otherwise.
use super::*;
use crate::comp::{Show, Sym};

/// One stop: the moment just before a line runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop1 {
    pub t: f64,
    pub line: u32,
    /// How many calls deep, to step over a function.
    pub depth: u16,
    pub func: u16,
}
#[derive(Clone, Default, Debug)]
pub struct Trace {
    pub steps: Vec<Stop1>,
    /// Name of each variable and the function it lives in, None for the global ones.
    pub names: Vec<(String, Option<u16>)>,
    pub funcs: Vec<String>,
    /// Every time a variable was seen with another value: (stop, variable, value).
    pub seen: Vec<(u32, u32, String)>,
    /// The recording filled up before the run ended.
    pub cut: bool,
    last: Vec<Option<Vec<u8>>>,
    /// Call and line of the last stop.
    here: (u64, u32),
}
/// Most characters shown of a value.
const WIDE: usize = 90;

impl Trace {
    /// Drop what only the recording needed.
    pub(super) fn done(&mut self) {
        self.last = vec![]
    }
    /// Variables a stop can see: name, value, and whether it just changed.
    pub fn vars(&self, i: usize) -> Vec<(String, String, bool)> {
        let Some(s) = self.steps.get(i) else { return vec![] };
        let mut now: Vec<Option<(u32, &str)>> = vec![None; self.names.len()];
        for (at, v, x) in self.seen.iter().take_while(|x| x.0 as usize <= i) {
            now[*v as usize] = Some((*at, x))
        }
        let mut out: Vec<_> = (0..self.names.len())
            .filter(|v| self.names[*v].1.map_or(true, |f| f == s.func))
            .filter_map(|v| now[v].map(|(at, x)| (v, x.to_string(), at as usize == i && i > 0)))
            .collect();
        // the ones of this function first
        // and long ones, such as structures, after the plain values
        out.sort_by_key(|x| (self.names[x.0].1.is_none(), x.1.chars().count() > 40));
        out.into_iter().filter(|x| !x.1.is_empty()).map(|x| (self.names[x.0].0.clone(), x.1, x.2)).collect()
    }
    /// Last stop at or before a moment.
    pub fn at(&self, t: f64) -> usize {
        self.steps.partition_point(|s| s.t <= t + 1e-12).saturating_sub(1)
    }
}

impl<'a> Vm<'a> {
    /// A line is about to run. What shares a line with the last stop of the same call is part of it,
    /// unless `lap` says a loop came around.
    pub(super) fn mark(&mut self, line: u32, lap: bool) {
        let Some((from, most)) = self.q.trace else { return };
        if line == 0 || self.now < from || self.trace.cut {
            return;
        }
        if !lap && self.trace.here == (self.calls, line) {
            return;
        }
        let mut tr = std::mem::take(&mut self.trace);
        if tr.steps.len() >= most {
            tr.cut = true;
            self.trace = tr;
            return;
        }
        if tr.names.is_empty() {
            tr.names = self.p.syms.iter().map(|s| (s.name.clone(), s.func.map(|f| f as u16))).collect();
            tr.funcs = self.p.funcs.iter().map(|f| f.name.clone()).collect();
            tr.last = vec![None; tr.names.len()]
        }
        tr.here = (self.calls, line);
        let i = tr.steps.len() as u32;
        tr.steps.push(Stop1 { t: self.now, line, depth: self.depth as u16, func: self.fun as u16 });
        for (k, s) in self.p.syms.iter().enumerate() {
            let here = match s.func {
                None => true,
                Some(f) if f != self.fun => continue,
                Some(_) => s.from < line && line <= s.to,
            };
            if !here {
                // out of its block: nothing to show
                if tr.last[k].take().is_some() {
                    tr.seen.push((i, k as u32, String::new()))
                }
                continue;
            }
            let a = if s.stat || s.func.is_none() { s.at } else { self.fb + s.at };
            let raw = self.raw(a, s);
            if tr.last[k].as_ref() != Some(&raw) {
                let mut o = String::new();
                self.value(a, &s.show, &mut o);
                if o.chars().count() > WIDE {
                    o = o.chars().take(WIDE).chain("…".chars()).collect()
                }
                tr.seen.push((i, k as u32, o));
                tr.last[k] = Some(raw)
            }
        }
        self.trace = tr
    }
    /// What the memory of a variable holds, texts included, to notice a change.
    fn raw(&self, a: usize, s: &Sym) -> Vec<u8> {
        let mut v = self.mem.get(a..a + s.size).map_or(vec![], |m| m.to_vec());
        if s.text {
            for (_, t) in self.strs.range(a..a + s.size.max(1)) {
                v.extend(t.as_bytes());
                v.push(0)
            }
        }
        v
    }
    fn value(&self, a: usize, s: &Show, o: &mut String) {
        if o.len() > 4 * WIDE {
            return;
        }
        match s {
            Show::Val(k) => match self.get(a, *k) {
                Ok(Val::I(i)) if *k == Ck::B => *o += if i != 0 { "true" } else { "false" },
                Ok(Val::I(i)) => *o += &i.to_string(),
                Ok(Val::F(f)) => *o += &number(f),
                Ok(Val::S(s)) => *o += &format!("\"{s}\""),
                Ok(Val::P(0)) => *o += "NULL",
                Ok(Val::P(p)) => *o += &format!("→ 0x{p:X}"),
                Err(_) => *o += "?",
            },
            Show::Chr(k) => {
                let Ok(Val::I(i)) = self.get(a, *k) else { return };
                *o += &i.to_string();
                if (32..127).contains(&i) {
                    *o += &format!(" '{}'", i as u8 as char)
                }
            }
            Show::Text(n) => {
                let m = self.mem.get(a..a + n).unwrap_or(&[]);
                let end = m.iter().position(|b| *b == 0).unwrap_or(m.len());
                *o += &format!("\"{}\"", String::from_utf8_lossy(&m[..end]))
            }
            Show::Arr(e, step, n) => {
                *o += "{";
                for i in 0..(*n).min(16) {
                    if i > 0 {
                        *o += ", "
                    }
                    self.value(a + i * step, e, o)
                }
                *o += if *n > 16 { ", …}" } else { "}" }
            }
            Show::Struct(f) => {
                *o += "{";
                for (i, (n, at, e)) in f.iter().enumerate() {
                    if i > 0 {
                        *o += ", "
                    }
                    *o += n;
                    *o += ": ";
                    self.value(a + at, e, o)
                }
                *o += "}"
            }
            Show::Other(s) => *o += s,
        }
    }
}
fn number(f: f64) -> String {
    let s = format!("{f:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if f != 0.0 && f.abs() < 1e-3 || f.abs() >= 1e9 {
        format!("{f:.3e}")
    } else {
        s.into()
    }
}
