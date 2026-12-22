//! Automatic wire routing: A* on the grid that avoids bodies, never touches foreign pins and prefers few bends.
use crate::{doc::*, parts};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
};
/// Corner points from a to b (both included). Falls back to an L when no clean path exists.
pub fn route(doc: &Doc, a: Pt, b: Pt, skip: &HashSet<u32>) -> Vec<Pt> {
    if a == b {
        return vec![a];
    }
    let l = if (b.0 - a.0).abs() >= (b.1 - a.1).abs() { (b.0, a.1) } else { (a.0, b.1) };
    let lshape = if l == a || l == b { vec![a, b] } else { vec![a, l, b] };
    // a wider search when the straight neighbourhood has no clean way through
    [10, 40].into_iter().find_map(|m| search(doc, a, b, skip, m)).unwrap_or(lshape)
}
fn search(doc: &Doc, a: Pt, b: Pt, skip: &HashSet<u32>, mg: i32) -> Option<Vec<Pt>> {
    let (x0, x1, y0, y1) = (a.0.min(b.0) - mg, a.0.max(b.0) + mg, a.1.min(b.1) - mg, a.1.max(b.1) + mg);
    let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
    if w * h > 90_000 {
        return None;
    }
    let ix = |x: i32, y: i32| (y - y0) as usize * w + (x - x0) as usize;
    let inside = |x: i32, y: i32| x >= x0 && x <= x1 && y >= y0 && y <= y1;
    let mut body = vec![0u8; w * h];
    let mut stop: HashSet<Pt> = HashSet::new();
    for p in &doc.comps {
        let Some(d) = parts::get(&p.ty) else { continue };
        for k in 0..d.pins.len() {
            stop.insert(d.pin(p, k));
        }
        let bb = d.bbox;
        let (q, r) = (p.off(bb[0], bb[1]), p.off(bb[2], bb[3]));
        let (ax, bx, ay, by) = (q.0.min(r.0), q.0.max(r.0), q.1.min(r.1), q.1.max(r.1));
        for y in (ay.floor() as i32 + p.y)..=(by.ceil() as i32 + p.y) {
            for x in (ax.floor() as i32 + p.x)..=(bx.ceil() as i32 + p.x) {
                let (fx, fy) = ((x - p.x) as f32, (y - p.y) as f32);
                if inside(x, y) && fx >= ax - 0.01 && fx <= bx + 0.01 && fy > ay - 0.3 && fy < by + 0.3 {
                    body[ix(x, y)] = 1
                }
            }
        }
    }
    let (mut hz, mut vt) = (vec![false; w * h], vec![false; w * h]);
    for q in &doc.wires {
        if skip.contains(&q.id) {
            continue;
        }
        stop.insert(q.a());
        stop.insert(q.b());
        if q.y1 == q.y2 {
            for x in q.x1.min(q.x2)..q.x1.max(q.x2) {
                if inside(x, q.y1) {
                    hz[ix(x, q.y1)] = true
                }
            }
        } else if q.x1 == q.x2 {
            for y in q.y1.min(q.y2)..q.y1.max(q.y2) {
                if inside(q.x1, y) {
                    vt[ix(q.x1, y)] = true
                }
            }
        }
    }
    const D: [Pt; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let est = |x: i32, y: i32| ((x - b.0).abs() + (y - b.1).abs()) * 10;
    let mut best: HashMap<(i32, i32, u8), i32> = HashMap::new();
    let mut from: HashMap<(i32, i32, u8), (i32, i32, u8)> = HashMap::new();
    let mut q = BinaryHeap::new();
    for d in 0..4u8 {
        best.insert((a.0, a.1, d), 0);
        q.push(Reverse((est(a.0, a.1), 0, (a.0, a.1, d))))
    }
    while let Some(Reverse((_, c, s))) = q.pop() {
        if (s.0, s.1) == b {
            let mut pts = vec![b];
            let mut k = s;
            while let Some(p) = from.get(&k) {
                pts.push((p.0, p.1));
                k = *p
            }
            pts.reverse();
            pts.dedup();
            let mut o: Vec<Pt> = vec![];
            for p in pts {
                if o.len() >= 2 {
                    let (u, v) = (o[o.len() - 2], o[o.len() - 1]);
                    if (u.0 == v.0 && v.0 == p.0) || (u.1 == v.1 && v.1 == p.1) {
                        o.pop();
                    }
                }
                o.push(p)
            }
            return Some(o);
        }
        if best.get(&s).map_or(false, |b| *b < c) {
            continue;
        }
        for d in 0..4u8 {
            if d == (s.2 + 2) % 4 && (s.0, s.1) != a {
                continue;
            }
            let (dx, dy) = D[d as usize];
            let (x, y) = (s.0 + dx, s.1 + dy);
            if !inside(x, y) || (stop.contains(&(x, y)) && (x, y) != b) {
                continue;
            }
            let seg = if dx != 0 { hz[ix(x.min(s.0), y)] } else { vt[ix(x, y.min(s.1))] };
            if seg {
                continue;
            }
            let turn = d != s.2 && (s.0, s.1) != a;
            if turn && (hz[ix(s.0, s.1)] || vt[ix(s.0, s.1)]) {
                continue;
            }
            let mut n = c + 10;
            if turn {
                n += 28
            }
            if (x, y) != b {
                if body[ix(x, y)] > 0 {
                    n += 90
                }
                if hz[ix(x, y)] || vt[ix(x, y)] {
                    n += 14
                }
            }
            let k = (x, y, d);
            if best.get(&k).map_or(true, |b| n < *b) {
                best.insert(k, n);
                from.insert(k, s);
                q.push(Reverse((n + est(x, y), n, k)))
            }
        }
    }
    None
}
pub fn to_wires(p: &[Pt], c: u8, next: &mut u32) -> Vec<Wire> {
    p.windows(2)
        .filter(|w| w[0] != w[1])
        .map(|w| {
            *next += 1;
            Wire { id: *next, x1: w[0].0, y1: w[0].1, x2: w[1].0, y2: w[1].1, c }
        })
        .collect()
}
