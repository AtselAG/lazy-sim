//! Walking through a chip's program. The run is recorded once and then read in either direction, so going
//! back is as cheap as going on, and the sheet shows the circuit at the moment of each line.
use crate::state::App;
use cs_core::util::t;
use cs_mcu::{vm::Trace, Input};
use std::collections::BTreeSet;

/// Most lines one recording keeps.
const MOST: usize = 30_000;

pub struct Debug {
    pub chip: String,
    pub tr: Trace,
    pub at: usize,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    /// The line that ran before this one.
    Back,
    /// The next line, going into the functions it calls.
    Into,
    /// The next line of this function.
    Over,
    /// Until this function returns.
    Out,
    /// Until a marked line.
    Mark,
}

impl App {
    fn record(&self, chip: &str, from: f64) -> Option<Trace> {
        let q = self.sim.asks.get(chip)?;
        let c = cs_core::parts::get(&self.part(chip)?.ty)?.chip.clone()?;
        let q = Input { trace: Some((from, MOST)), ..q.clone() };
        Some(cs_mcu::run(&c, &q).trace).filter(|t| !t.steps.is_empty())
    }
    /// Stop the program where the sheet is, or leave the step-by-step view if it was open.
    pub fn debug(&mut self, chip: &str) {
        if self.debug.take().map_or(false, |d| d.chip == chip) {
            self.rev += 1;
            return;
        }
        self.trace(chip, self.sim.now)
    }
    fn trace(&mut self, chip: &str, now: f64) {
        self.rev += 1;
        // from the start if it fits, so there is a past to go back to
        let whole = self.record(chip, 0.0);
        let tr = match whole {
            Some(t) if t.cut && t.steps.last().map_or(true, |s| s.t < now) => self.record(chip, now),
            x => x,
        };
        let Some(tr) = tr else {
            let bad = self.sim.chips.get(chip).map_or(false, |o| o.error.is_some() || !o.power.is_empty());
            self.debug = None;
            self.say(if bad {
                t(
                    "El programa no está corriendo: mira el aviso",
                    "The program is not running: see the message",
                )
            } else {
                t("Espera a que termine el cálculo", "Wait for the calculation to finish")
            });
            return;
        };
        self.sim.playing = false;
        let at = tr.at(now);
        self.debug = Some(Debug { chip: chip.into(), tr, at });
        self.show_step()
    }
    /// The circuit was solved again: record again and stay at the same moment.
    pub(crate) fn redebug(&mut self) {
        let Some(d) = self.debug.take() else { return };
        let ok = self.sim.chips.get(&d.chip).map_or(false, |o| o.error.is_none() && o.power.is_empty());
        if ok && self.part(&d.chip).is_some() {
            let play = self.sim.playing;
            self.trace(&d.chip, self.sim.now);
            self.sim.playing = play
        }
    }
    fn show_step(&mut self) {
        if let Some(s) = self.debug.as_ref().and_then(|d| d.tr.steps.get(d.at)) {
            let end = self.sim.res.as_ref().map_or(0.0, |r| r.end);
            self.sim.now = s.t.clamp(0.0, end)
        }
        self.rev += 1
    }
    /// Where the program is: while the simulation plays, the line of that moment.
    pub fn step_at(&self) -> Option<usize> {
        let d = self.debug.as_ref()?;
        let here = d.tr.steps.get(d.at)?;
        Some(if self.sim.playing || (here.t - self.sim.now).abs() > 1e-9 {
            d.tr.at(self.sim.now)
        } else {
            d.at
        })
    }
    pub fn step(&mut self, m: Move) {
        let Some(at) = self.step_at() else { return };
        self.sim.playing = false;
        let d = self.debug.as_mut().unwrap();
        let s = &d.tr.steps;
        let deep = s[at].depth;
        let marks = self.breaks.get(&d.chip);
        let next = match m {
            Move::Back => at.checked_sub(1),
            Move::Into => Some(at + 1),
            Move::Over => (at + 1..s.len()).find(|i| s[*i].depth <= deep),
            Move::Out => (at + 1..s.len()).find(|i| s[*i].depth < deep),
            Move::Mark => (at + 1..s.len()).find(|i| marks.map_or(false, |m| m.contains(&s[*i].line))),
        };
        match next.filter(|i| *i < s.len()) {
            Some(i) => d.at = i,
            None => {
                d.at = at;
                let (cut, chip, last) = (d.tr.cut, d.chip.clone(), s.last().map_or(0.0, |s| s.t));
                if cut && m != Move::Back && at + 1 >= s.len() {
                    // the recording filled up: take another stretch from here
                    return self.trace(&chip, last);
                }
                self.say(match m {
                    Move::Back => t("Es la primera línea que se grabó", "This is the first recorded line"),
                    Move::Mark if marks.map_or(true, |m| m.is_empty()) => {
                        t("Marca una línea haciendo clic en su número", "Mark a line by clicking its number")
                    }
                    _ => t("Ya no hay más dentro de este tiempo", "Nothing else runs within this time"),
                })
            }
        }
        self.show_step()
    }
    /// Mark a line to stop at, or take the mark away.
    pub fn mark(&mut self, chip: &str, line: u32) {
        let m: &mut BTreeSet<u32> = self.breaks.entry(chip.into()).or_default();
        // a mark on a blank line or a brace goes to the next line that runs
        let runs = self.debug.as_ref().filter(|d| d.chip == chip && !d.tr.cut).map(|d| &d.tr.steps);
        let line = match runs {
            Some(s) if !m.contains(&line) && !s.iter().any(|s| s.line == line) => {
                s.iter().map(|s| s.line).filter(|l| *l > line).min().unwrap_or(line)
            }
            _ => line,
        };
        if !m.remove(&line) {
            m.insert(line);
        }
        self.rev += 1
    }
}
