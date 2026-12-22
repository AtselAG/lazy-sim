//! What a press, a drag, a tap or a wheel turn means on the sheet.
//! Positions come in pixels from the corner of the sheet.
use crate::state::*;
use cs_core::{doc::*, export, parts, wires};
use std::{collections::HashSet, rc::Rc};

type W = (f32, f32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Primary,
    /// Middle or right button, or the space bar held down: moves the sheet.
    Other,
}

/// Shape the mouse pointer should take.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cursor {
    Arrow,
    Cross,
    Hand,
    Grab,
    Rows,
    Columns,
}

impl App {
    pub fn node_at(&self, w: W, r: f32) -> Option<Pt> {
        let mut b: Option<(f32, Pt)> = None;
        let mut see = |p: Pt| {
            let d = (p.0 as f32 - w.0).hypot(p.1 as f32 - w.1);
            if d < r && b.map_or(true, |x| d < x.0) {
                b = Some((d, p))
            }
        };
        for p in &self.doc.comps {
            if let Some(d) = parts::get(&p.ty) {
                for k in 0..d.pins.len() {
                    see(d.pin(p, k))
                }
            }
        }
        for q in &self.doc.wires {
            see(q.a());
            see(q.b())
        }
        b.map(|x| x.1)
    }
    /// Topmost part under a point.
    pub fn part_hit(&self, w: W) -> Option<&Part> {
        let pad = if self.touch { 0.35 } else { 0.12 };
        self.doc.comps.iter().rev().find(|p| {
            let Some(d) = parts::get(&p.ty) else { return false };
            let q = p.inv(w.0 - p.x as f32, w.1 - p.y as f32);
            let mut b = d.bbox;
            if d.plain {
                let n = p.s("text").chars().count() as f32 * 0.24 + 0.4;
                b = [-n, -0.6, n, 0.6]
            } else if let Some(x) = d.body {
                b = x
            }
            q.0 >= b[0] - pad && q.0 <= b[2] + pad && q.1 >= b[1] - pad && q.1 <= b[3] + pad
        })
    }
    /// Cables within reach, nearest first.
    pub fn wires_at(&self, w: W, r: f32) -> Vec<(f32, u32)> {
        let mut v: Vec<(f32, u32)> = self
            .doc
            .wires
            .iter()
            .filter_map(|s| {
                let (dx, dy) = ((s.x2 - s.x1) as f32, (s.y2 - s.y1) as f32);
                let k = (((w.0 - s.x1 as f32) * dx + (w.1 - s.y1 as f32) * dy) / (dx * dx + dy * dy))
                    .clamp(0.0, 1.0);
                let d = (w.0 - s.x1 as f32 - k * dx).hypot(w.1 - s.y1 as f32 - k * dy);
                if d < r {
                    Some((d, s.id))
                } else {
                    None
                }
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    }
    fn reach(&self) -> f32 {
        if self.touch {
            0.75
        } else {
            0.5
        }
    }
    fn grid(w: W) -> Pt {
        (w.0.round() as i32, w.1.round() as i32)
    }
    /// Show the whole circuit in the part of the sheet that no panel covers.
    pub fn fit_view(&mut self) {
        if self.size.0 < 10.0 {
            return;
        }
        let mut b = export::bounds(&self.doc).unwrap_or([0.0, 0.0, 20.0, 14.0]);
        for p in &self.doc.comps {
            if let Some((x, _, true, s)) = export::label_of(p) {
                b[2] = b[2].max(x + 0.36 * s.chars().count() as f32)
            }
        }
        let m = if self.narrow { 1.2 } else { 2.0 };
        let b = [b[0] - m, b[1] - m, b[2] + m, b[3] + m];
        self.view = crate::view::View::fit(b, self.size, self.edge);
        self.fit = false
    }
    /// Whether part of the circuit lies under the edge `m` that panels cover.
    pub fn under(&self, m: [f32; 4]) -> bool {
        let Some(b) = export::bounds(&self.doc) else { return false };
        let (p, q) = (self.view.to(b[0], b[1]), self.view.to(b[2], b[3]));
        p.0 < m[0] || q.0 > self.size.0 - m[2] || q.1 > self.size.1 - m[3]
    }
    /// Slide the sheet just enough for the selected part to come out from under the panels.
    pub fn reveal(&mut self, m: [f32; 4]) {
        let Some(b) = self.one().map(export::part_box) else { return };
        let (p, q) = (self.view.to(b[0], b[1]), self.view.to(b[2], b[3]));
        let slide = |lo: f32, hi: f32, from: f32, to: f32| {
            let pad = 16.0;
            if hi + pad > to {
                to - pad - hi
            } else if lo - pad < from {
                from + pad - lo
            } else {
                0.0
            }
        };
        self.view.x += slide(p.0, q.0, m[0], self.size.0 - m[2]);
        self.view.y += slide(p.1, q.1, m[1], self.size.1 - m[3])
    }
    pub fn zoom(&mut self, k: f32) {
        let m = self.edge;
        let mid = ((m[0] + self.size.0 - m[2]) / 2.0, (m[1] + self.size.1 - m[3]) / 2.0);
        self.view.zoom(k, mid)
    }
    /// Scroll wheel or trackpad. `zoom` is true for the wheel alone or a pinch on a trackpad.
    pub fn wheel(&mut self, p: W, dx: f32, dy: f32, zoom: bool) {
        if zoom {
            self.view.zoom((-dy * 0.0022).exp().clamp(0.5, 2.0), p)
        } else {
            self.view.x -= dx;
            self.view.y -= dy
        }
    }
    /// Two fingers moved: `d` is how far their middle went and `k` how much they opened.
    pub fn pinch(&mut self, mid: W, d: W, k: f32) {
        self.cancel();
        self.view.x += d.0;
        self.view.y += d.1;
        self.view.zoom(k, mid)
    }

    pub fn press(&mut self, p: W, b: Button, add: bool, keep: bool) {
        self.rev += 1;
        self.press = Some(p);
        self.moved = false;
        self.last = p;
        self.hover = Some(p);
        let w = self.view.from(p);
        let at = Self::grid(w);
        if b == Button::Other || self.tool == Tool::Pan {
            if b == Button::Other && self.armed.is_some() {
                self.armed = None;
                self.spent = true
            } else {
                self.drag = Drag::Pan
            }
        } else if self.armed.is_some() {
            self.place(at.0, at.1);
            if !keep {
                self.armed = None
            }
        } else {
            self.down(w, at, self.reach(), add)
        }
    }
    /// The pointer moved, pressed or not.
    pub fn motion(&mut self, p: W) {
        let d = (p.0 - self.last.0, p.1 - self.last.1);
        self.last = p;
        self.hover = Some(p);
        let w = self.view.from(p);
        let at = Self::grid(w);
        if let Some(a) = &mut self.armed {
            (a.x, a.y) = at
        }
        let Some(from) = self.press else { return };
        let slack = if self.touch { 12.0 } else { 5.0 };
        self.moved |= (p.0 - from.0).hypot(p.1 - from.1) > slack;
        match self.drag.clone() {
            Drag::Pan => {
                self.view.x += d.0;
                self.view.y += d.1
            }
            Drag::Move { src, from, last, tap } if self.moved => {
                let q = Self::grid((w.0 - from.0, w.1 - from.1));
                if q != last {
                    self.doc = wires::moved(&src, &self.sel, &self.wsel, q.0, q.1);
                    self.drag = Drag::Move { src, from, last: q, tap }
                }
            }
            Drag::Slide { src, id, from, last } if self.moved => {
                let q = Self::grid((w.0 - from.0, w.1 - from.1));
                if q != last {
                    // where it would join something else, the cable waits at the last good place
                    if let Some(d) = wires::slide(&src, id, q.0, q.1) {
                        self.doc = d;
                        self.drag = Drag::Slide { src, id, from, last: q }
                    }
                }
            }
            // dragging a push button well away moves it instead of pressing it
            Drag::Press(id) if (p.0 - from.0).hypot(p.1 - from.1) > 16.0 => {
                self.release(&id);
                let src = Rc::new(self.doc.clone());
                self.drag = Drag::Move { src, from: self.view.from(from), last: (0, 0), tap: String::new() }
            }
            _ => {}
        }
    }
    pub fn lift(&mut self, p: W, add: bool) {
        self.rev += 1;
        if self.press.take().is_none() {
            return;
        }
        let w = self.view.from(p);
        self.up(w, Self::grid(w), self.reach(), !self.moved, add);
        if self.touch {
            self.hover = None
        }
    }
    /// The part dragged out of the panel was let go. `p` is None when it fell outside the sheet.
    pub fn drop_part(&mut self, p: Option<W>) {
        self.carry = false;
        if let Some(p) = p {
            let at = Self::grid(self.view.from(p));
            self.place(at.0, at.1)
        }
        self.armed = None;
        self.rev += 1
    }
    pub fn cursor(&self) -> Cursor {
        let Some(p) = self.hover else { return Cursor::Arrow };
        let w = self.view.from(p);
        if self.tool == Tool::Pan || self.drag == Drag::Pan {
            return Cursor::Grab;
        }
        if self.armed.is_some() || self.tool != Tool::Select || self.node_at(w, 0.4).is_some() {
            return Cursor::Cross;
        }
        if let Some(p) = self.part_hit(w) {
            let press = parts::get(&p.ty).map_or(false, |d| d.toggle.is_some() || d.momentary);
            return if press { Cursor::Hand } else { Cursor::Grab };
        }
        let near = self.wires_at(w, 0.35).first().map(|x| x.1);
        match self.doc.wires.iter().find(|q| Some(q.id) == near) {
            Some(s) if s.y1 == s.y2 => Cursor::Rows,
            Some(_) => Cursor::Columns,
            None => Cursor::Arrow,
        }
    }
    /// Drop what the pointer was doing and undo its preview.
    pub fn cancel(&mut self) {
        self.press = None;
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::Move { src, .. } | Drag::Slide { src, .. } => self.doc = (*src).clone(),
            Drag::Press(id) => self.release(&id),
            _ => {}
        }
    }
    fn release(&mut self, id: &str) {
        let Some(d) = self.part(id).and_then(|p| parts::get(&p.ty)) else { return };
        if d.momentary {
            self.set_param(id, "closed", false.into(), true)
        } else if d.press.is_some() {
            self.set_param(id, "key", "".into(), true)
        }
    }
    fn down(&mut self, w: W, gp: Pt, reach: f32, add: bool) {
        let node = self.node_at(w, reach);
        if let Some(a) = self.sticky.take() {
            let to = node.unwrap_or(gp);
            if a != to {
                wires::connect(&mut self.doc, a, to, 0);
                self.commit();
                if node.is_none() {
                    self.sticky = Some(to)
                }
            }
            return;
        }
        if self.tool == Tool::Box {
            self.drag = Drag::Box { from: w, add };
            return;
        }
        if self.tool == Tool::Wire {
            self.drag = Drag::Wire { from: node.unwrap_or(gp) };
            return;
        }
        let hit = self.part_hit(w).map(|p| p.id.clone());
        if let Some(id) = &hit {
            let p = self.part(id).unwrap().clone();
            let d = parts::get(&p.ty).unwrap();
            let far = node.map_or(true, |n| (n.0 as f32 - w.0).hypot(n.1 as f32 - w.1) > 0.3);
            if let (Some(f), true) = (d.press, far) {
                let q = p.inv(w.0 - p.x as f32, w.1 - p.y as f32);
                if let Some(k) = f(q.0, q.1) {
                    self.sel = [id.clone()].into();
                    self.wsel.clear();
                    self.set_param(id, "key", k.into(), false);
                    self.drag = Drag::Press(id.clone());
                    return;
                }
            }
            if d.momentary && far {
                self.sel = [id.clone()].into();
                self.wsel.clear();
                self.set_param(id, "closed", true.into(), false);
                self.drag = Drag::Press(id.clone());
                return;
            }
        }
        if let Some(n) = node {
            self.drag = Drag::Wire { from: n };
            return;
        }
        let src = Rc::new(self.doc.clone());
        if let Some(id) = hit {
            if add {
                if !self.sel.remove(&id) {
                    self.sel.insert(id.clone());
                }
            } else if !self.sel.contains(&id) {
                self.clear_sel();
                self.sel.insert(id.clone());
            }
            self.drag = Drag::Move { src, from: w, last: (0, 0), tap: if add { String::new() } else { id } };
            return;
        }
        if let Some((_, id)) = self.wires_at(w, if self.touch { 0.6 } else { 0.35 }).first().copied() {
            if self.wsel.contains(&id)
                && (!self.sel.is_empty() || self.wsel.len() > wires::cable(&self.doc, id).len())
                && !add
            {
                self.drag = Drag::Move { src, from: w, last: (0, 0), tap: String::new() };
                return;
            }
            self.pick_cable(id, add, w);
            self.drag = Drag::Slide { src, id, from: w, last: (0, 0) };
            return;
        }
        if self.touch {
            self.drag = Drag::Pan
        } else {
            self.drag = Drag::Box { from: w, add }
        }
    }
    fn pick_cable(&mut self, id: u32, add: bool, w: W) {
        let double = self.time - self.last_tap.0 < 0.4
            && (self.last_tap.1 .0 - w.0).hypot(self.last_tap.1 .1 - w.1) < 0.6;
        self.last_tap = (self.time, w);
        let c = if double { wires::net(&self.doc, id) } else { wires::cable(&self.doc, id) };
        if add {
            if c.iter().all(|x| self.wsel.contains(x)) {
                self.wsel.retain(|x| !c.contains(x))
            } else {
                self.wsel.extend(c)
            }
        } else {
            self.clear_sel();
            self.wsel = c
        }
    }
    fn up(&mut self, w: W, gp: Pt, reach: f32, tapped: bool, add: bool) {
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::Press(id) => self.release(&id),
            Drag::Pan => {
                if tapped && self.touch && self.tool == Tool::Select {
                    self.clear_sel()
                }
            }
            Drag::Move { src, last, tap, .. } => {
                if last != (0, 0) {
                    // a loose part let go over a cable goes in series, as when it comes from the panel
                    if let (1, Some(id)) = (self.sel.len(), self.sel.iter().next().cloned()) {
                        let p = src.comps.iter().find(|p| p.id == id);
                        let loose = p.and_then(|p| Some((p, parts::get(&p.ty)?))).map_or(false, |(p, d)| {
                            let at = |q: Pt| (0..d.pins.len()).any(|k| d.pin(p, k) == q);
                            !src.wires.iter().any(|w| at(w.a()) || at(w.b()))
                        });
                        if loose {
                            self.splice(&id)
                        }
                    }
                    self.commit()
                } else if !tap.is_empty() {
                    if self.sel.len() > 1 {
                        self.clear_sel();
                        self.sel.insert(tap.clone());
                    }
                    self.toggle(&tap)
                }
            }
            Drag::Slide { last, .. } => {
                if last != (0, 0) {
                    self.commit()
                }
            }
            Drag::Box { from, add } => {
                if !add {
                    self.clear_sel()
                }
                let (x0, x1, y0, y1) = (from.0.min(w.0), from.0.max(w.0), from.1.min(w.1), from.1.max(w.1));
                if x1 - x0 > 0.2 || y1 - y0 > 0.2 {
                    let cross = w.0 < from.0;
                    for p in &self.doc.comps {
                        let b = export::part_box(p);
                        let hit = if cross {
                            b[0] <= x1 && b[2] >= x0 && b[1] <= y1 && b[3] >= y0
                        } else {
                            let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
                            cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1
                        };
                        if hit {
                            self.sel.insert(p.id.clone());
                        }
                    }
                    for q in &self.doc.wires {
                        let (a, b, c, d) = (
                            q.x1.min(q.x2) as f32,
                            q.x1.max(q.x2) as f32,
                            q.y1.min(q.y2) as f32,
                            q.y1.max(q.y2) as f32,
                        );
                        if if cross {
                            a <= x1 && b >= x0 && c <= y1 && d >= y0
                        } else {
                            a >= x0 && b <= x1 && c >= y0 && d <= y1
                        } {
                            self.wsel.insert(q.id);
                        }
                    }
                }
                if self.tool == Tool::Box {
                    self.tool = Tool::Select
                }
            }
            Drag::Wire { from } => {
                let to = self.node_at(w, reach).unwrap_or(gp);
                if to != from {
                    wires::connect(&mut self.doc, from, to, 0);
                    self.commit();
                    return;
                }
                if !tapped {
                    return;
                }
                // a tap on a node picks what is there: a one-pin part, then each cable in turn; an empty pin starts a cable
                let mut c: Vec<Result<String, u32>> = vec![];
                if self.tool == Tool::Select {
                    if let Some(p) =
                        self.part_hit(w).filter(|p| parts::get(&p.ty).map_or(false, |d| d.pins.len() == 1))
                    {
                        c.push(Ok(p.id.clone()))
                    }
                    let mut seen = HashSet::new();
                    for (_, id) in self.wires_at(w, reach) {
                        if seen.insert(id) {
                            let k = wires::cable(&self.doc, id);
                            seen.extend(k);
                            c.push(Err(id))
                        }
                    }
                }
                if c.is_empty() {
                    self.sticky = Some(from);
                    return;
                }
                let cur = c.iter().position(|x| match x {
                    Ok(p) => self.sel.contains(p) && self.sel.len() == 1 && self.wsel.is_empty(),
                    Err(i) => self.wsel.contains(i) && self.sel.is_empty(),
                });
                let n = cur.map_or(0, |i| (i + 1) % c.len());
                if !add {
                    self.clear_sel()
                }
                match &c[n] {
                    Ok(p) => {
                        self.sel.insert(p.clone());
                    }
                    Err(i) => {
                        let k = wires::cable(&self.doc, *i);
                        self.wsel.extend(k)
                    }
                }
            }
            Drag::None => {}
        }
    }
}
