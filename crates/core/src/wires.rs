//! Cable management. A cable is the run of segments between two nodes (pins, ends or junctions); people
//! select, recolour, delete and drag cables, never loose segments.
use crate::{
    compile::{normalize, on_seg},
    doc::*,
    parts, route,
};
use std::collections::{HashMap, HashSet};
/// Points where a cable ends: part pins, loose ends and places where three or more segments meet.
pub fn nodes(doc: &Doc) -> HashSet<Pt> {
    let mut deg: HashMap<Pt, usize> = HashMap::new();
    for w in &doc.wires {
        *deg.entry(w.a()).or_default() += 1;
        *deg.entry(w.b()).or_default() += 1
    }
    let mut s: HashSet<Pt> = deg.into_iter().filter(|x| x.1 != 2).map(|x| x.0).collect();
    s.extend(pins(doc));
    s
}
pub fn pins(doc: &Doc) -> HashSet<Pt> {
    let mut s = HashSet::new();
    for p in &doc.comps {
        if let Some(d) = parts::get(&p.ty) {
            for k in 0..d.pins.len() {
                s.insert(d.pin(p, k));
            }
        }
    }
    s
}
fn walk(doc: &Doc, id: u32, stop: &HashSet<Pt>) -> HashSet<u32> {
    let mut at: HashMap<Pt, Vec<&Wire>> = HashMap::new();
    for w in &doc.wires {
        at.entry(w.a()).or_default().push(w);
        at.entry(w.b()).or_default().push(w)
    }
    let mut out = HashSet::from([id]);
    let mut todo: Vec<Pt> = doc.wires.iter().filter(|w| w.id == id).flat_map(|w| [w.a(), w.b()]).collect();
    while let Some(q) = todo.pop() {
        if stop.contains(&q) {
            continue;
        }
        for w in at.get(&q).into_iter().flatten() {
            if out.insert(w.id) {
                todo.push(if w.a() == q { w.b() } else { w.a() })
            }
        }
    }
    out
}
/// The whole cable a segment belongs to.
pub fn cable(doc: &Doc, id: u32) -> HashSet<u32> {
    walk(doc, id, &nodes(doc))
}
/// Every segment electrically joined by wires to this one.
pub fn net(doc: &Doc, id: u32) -> HashSet<u32> {
    walk(doc, id, &HashSet::new())
}
/// Both ends of a cable, in order.
fn ends(doc: &Doc, ids: &HashSet<u32>) -> Option<(Pt, Pt)> {
    let mut d: HashMap<Pt, usize> = HashMap::new();
    for w in doc.wires.iter().filter(|w| ids.contains(&w.id)) {
        *d.entry(w.a()).or_default() += 1;
        *d.entry(w.b()).or_default() += 1
    }
    let mut v: Vec<Pt> = d.into_iter().filter(|x| x.1 == 1).map(|x| x.0).collect();
    v.sort();
    if v.len() == 2 {
        Some((v[0], v[1]))
    } else {
        None
    }
}
/// Join straight runs that a deleted branch or a drag left cut in two.
pub fn merge(doc: &mut Doc) {
    let keep = pins(doc);
    loop {
        let mut at: HashMap<Pt, Vec<usize>> = HashMap::new();
        for (i, w) in doc.wires.iter().enumerate() {
            at.entry(w.a()).or_default().push(i);
            at.entry(w.b()).or_default().push(i)
        }
        let mut hit = None;
        for (q, v) in &at {
            if v.len() == 2 && v[0] != v[1] && !keep.contains(q) {
                let (a, b) = (doc.wires[v[0]], doc.wires[v[1]]);
                let far = |w: &Wire| if w.a() == *q { w.b() } else { w.a() };
                let n = Wire { x1: far(&a).0, y1: far(&a).1, x2: far(&b).0, y2: far(&b).1, ..a };
                if on_seg(*q, &n) {
                    hit = Some((v[0].min(v[1]), v[0].max(v[1]), n));
                    break;
                }
            }
        }
        match hit {
            Some((i, j, n)) => {
                doc.wires[i] = n;
                doc.wires.remove(j);
            }
            None => return,
        }
    }
}
pub fn clean(doc: &mut Doc) {
    normalize(doc);
    merge(doc);
}
fn next_id(doc: &Doc) -> u32 {
    doc.wires.iter().map(|w| w.id).max().unwrap_or(0)
}
/// Draw a cable between two points along a clean path.
pub fn connect(doc: &mut Doc, a: Pt, b: Pt, c: u8) {
    let mut n = next_id(doc);
    let w = route::to_wires(&route::route(doc, a, b, &HashSet::new()), c, &mut n);
    doc.wires.extend(w);
    clean(doc)
}
/// Result of moving parts and cables by (dx, dy) from a snapshot: cables that leave the group are routed again.
pub fn moved(src: &Doc, parts_sel: &HashSet<String>, wires_sel: &HashSet<u32>, dx: i32, dy: i32) -> Doc {
    if dx == 0 && dy == 0 {
        return src.clone();
    }
    let mut d = src.clone();
    for p in &mut d.comps {
        if parts_sel.contains(&p.id) {
            p.x += dx;
            p.y += dy
        }
    }
    reattach(src, d, parts_sel, wires_sel, &|q| (q.0 + dx, q.1 + dy))
}
/// `d` is `src` with some parts changed (moved, rotated, flipped). Bring the cables along.
pub fn reattach(
    src: &Doc,
    mut d: Doc,
    sel: &HashSet<String>,
    wires_sel: &HashSet<u32>,
    shift: &dyn Fn(Pt) -> Pt,
) -> Doc {
    let mut map: HashMap<Pt, Pt> = HashMap::new();
    let mut held: HashSet<Pt> = HashSet::new();
    for (p, q) in src.comps.iter().zip(&d.comps) {
        let Some(def) = parts::get(&p.ty) else { continue };
        for k in 0..def.pins.len() {
            let a = def.pin(p, k);
            if sel.contains(&p.id) {
                map.insert(a, def.pin(q, k));
            } else {
                held.insert(a);
            }
        }
    }
    let stop = nodes(src);
    let mut done: HashSet<u32> = HashSet::new();
    let mut keep: Vec<Wire> = vec![];
    let mut todo: Vec<(Pt, Pt, u8)> = vec![];
    for w in &src.wires {
        if done.contains(&w.id) {
            continue;
        }
        let ids = walk(src, w.id, &stop);
        done.extend(&ids);
        let segs: Vec<&Wire> = src.wires.iter().filter(|x| ids.contains(&x.id)).collect();
        let shifted = |x: &Wire| {
            let (a, b) = (shift(x.a()), shift(x.b()));
            Wire { x1: a.0, y1: a.1, x2: b.0, y2: b.1, ..*x }
        };
        match ends(src, &ids) {
            None => {
                let all = segs.iter().all(|x| wires_sel.contains(&x.id));
                keep.extend(segs.iter().map(|x| if all { shifted(x) } else { **x }))
            }
            Some((a, b)) => {
                let picked = segs.iter().all(|x| wires_sel.contains(&x.id));
                let end = |q: Pt| {
                    if let Some(m) = map.get(&q).filter(|_| !held.contains(&q)) {
                        (*m, true)
                    } else if picked
                        && !held.contains(&q)
                        && src.wires.iter().all(|x| (x.a() != q && x.b() != q) || wires_sel.contains(&x.id))
                    {
                        (shift(q), true)
                    } else {
                        (q, false)
                    }
                };
                let (na, ma) = end(a);
                let (nb, mb) = end(b);
                if !ma && !mb {
                    keep.extend(segs.into_iter().copied())
                } else if na == shift(a) && nb == shift(b) && ma && mb {
                    keep.extend(segs.iter().map(|x| shifted(x)))
                } else {
                    todo.push((na, nb, w.c))
                }
            }
        }
    }
    for (a, b) in &map {
        if a != b && held.contains(a) {
            todo.push((*a, *b, 0))
        }
    }
    d.wires = keep;
    let mut n = next_id(src);
    todo.sort_by_key(|(a, b, _)| (a.0 - b.0).abs() + (a.1 - b.1).abs());
    for (a, b, c) in todo {
        if a != b {
            let p = route::route(&d, a, b, &HashSet::new());
            d.wires.extend(route::to_wires(&p, c, &mut n))
        }
    }
    clean(&mut d);
    d
}
/// Slide one straight segment sideways; its neighbours stretch and stay at right angles.
/// None when the move would change what is connected.
pub fn slide(src: &Doc, id: u32, dx: i32, dy: i32) -> Option<Doc> {
    let d = slid(src, id, dx, dy);
    same_nets(src, &d).then_some(d)
}
/// Whether the pins of two versions of a circuit are joined in the same groups.
pub fn same_nets(a: &Doc, b: &Doc) -> bool {
    let (m, n) = (crate::compile::nets_of(&a.comps, &a.wires), crate::compile::nets_of(&b.comps, &b.wires));
    let mut there: HashMap<&String, &String> = HashMap::new();
    let mut back: HashMap<&String, &String> = HashMap::new();
    a.comps.iter().zip(&b.comps).all(|(p, q)| {
        let Some(d) = parts::get(&p.ty) else { return true };
        (0..d.pins.len()).all(|k| match (m.of.get(&d.pin(p, k)), n.of.get(&d.pin(q, k))) {
            (Some(x), Some(y)) => *there.entry(x).or_insert(y) == y && *back.entry(y).or_insert(x) == x,
            (None, None) => true,
            _ => false,
        })
    })
}
fn slid(src: &Doc, id: u32, dx: i32, dy: i32) -> Doc {
    let mut d = src.clone();
    let Some(i) = d.wires.iter().position(|w| w.id == id) else { return d };
    let w = d.wires[i];
    let (dx, dy) = if w.y1 == w.y2 {
        (0, dy)
    } else if w.x1 == w.x2 {
        (dx, 0)
    } else {
        return d;
    };
    if dx == 0 && dy == 0 {
        return d;
    }
    let pin = pins(src);
    let mut n = next_id(src);
    let mut add = vec![];
    let mut short = [(0, 0); 2];
    let long = (w.x1 - w.x2).abs() + (w.y1 - w.y2).abs();
    for (first, q) in [(true, w.a()), (false, w.b())] {
        let to = (q.0 + dx, q.1 + dy);
        let near: Vec<usize> = d
            .wires
            .iter()
            .enumerate()
            .filter(|(j, x)| *j != i && (x.a() == q || x.b() == q))
            .map(|x| x.0)
            .collect();
        let x = near.first().map(|j| d.wires[*j]);
        let ok = near.len() == 1
            && !pin.contains(&q)
            && x.map_or(false, |x| if dx == 0 { x.x1 == x.x2 } else { x.y1 == x.y2 });
        if near.is_empty() && !pin.contains(&q) {
            continue;
        }
        if ok {
            let x = &mut d.wires[near[0]];
            if x.a() == q {
                x.x1 = to.0;
                x.y1 = to.1
            } else {
                x.x2 = to.0;
                x.y2 = to.1
            }
        } else {
            // leave a pin straight out before turning, so the new piece never runs down a row of pins
            let far = if first { w.b() } else { w.a() };
            let out = if pin.contains(&q) && long >= 3 { 1 } else { 0 };
            let turn = (q.0 + (far.0 - q.0).signum() * out, q.1 + (far.1 - q.1).signum() * out);
            let end = (turn.0 + dx, turn.1 + dy);
            for (a, b) in [(q, turn), (turn, end)] {
                if a != b {
                    n += 1;
                    add.push(Wire { id: n, x1: a.0, y1: a.1, x2: b.0, y2: b.1, c: w.c })
                }
            }
            short[!first as usize] = (turn.0 - q.0, turn.1 - q.1)
        }
    }
    let m = &mut d.wires[i];
    m.x1 += dx + short[0].0;
    m.y1 += dy + short[0].1;
    m.x2 += dx + short[1].0;
    m.y2 += dy + short[1].1;
    d.wires.extend(add);
    clean(&mut d);
    d
}
/// Route the chosen cables again, shortest first, so tangles drawn by hand become straight.
pub fn tidy(src: &Doc, pick: Option<&HashSet<u32>>) -> Doc {
    let mut d = src.clone();
    let stop = nodes(src);
    let mut done: HashSet<u32> = HashSet::new();
    let mut todo = vec![];
    let mut gone: HashSet<u32> = HashSet::new();
    for w in &src.wires {
        if done.contains(&w.id) || pick.map_or(false, |p| !p.contains(&w.id)) {
            continue;
        }
        let ids = walk(src, w.id, &stop);
        done.extend(&ids);
        if let Some((a, b)) = ends(src, &ids) {
            gone.extend(ids);
            todo.push((a, b, w.c))
        }
    }
    d.wires.retain(|w| !gone.contains(&w.id));
    todo.sort_by_key(|(a, b, _)| (a.0 - b.0).abs() + (a.1 - b.1).abs());
    let mut n = next_id(src);
    for (a, b, c) in todo {
        let p = route::route(&d, a, b, &HashSet::new());
        d.wires.extend(route::to_wires(&p, c, &mut n))
    }
    clean(&mut d);
    d
}
