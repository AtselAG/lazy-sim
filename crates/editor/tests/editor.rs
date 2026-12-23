//! The editor driven like a person would, with a fake browser behind it.
use cs_core::{doc::*, examples, res::Raw};
use cs_editor::{
    file,
    host::{Engine, Host, Saved},
    instruments::{Figure, Kind},
    pointer::Button,
    state::{App, Tool},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Default)]
struct Fake {
    store: RefCell<HashMap<String, String>>,
    cloud: RefCell<Vec<Saved>>,
}
impl Host for Fake {
    fn now_ms(&self) -> f64 {
        1e12
    }
    fn get(&self, k: &str) -> Option<String> {
        self.store.borrow().get(k).cloned()
    }
    fn set(&self, k: &str, v: &str) -> bool {
        self.store.borrow_mut().insert(k.into(), v.into());
        true
    }
    fn engine(&self) -> Engine {
        Engine::Loading
    }
    fn run(&self, _: u32, _: &str) {}
    fn poll(&self) -> Option<(u32, Raw)> {
        None
    }
    fn cloud(&self) -> Option<Vec<Saved>> {
        Some(self.cloud.borrow().clone())
    }
    fn cloud_put(&self, id: &str, name: &str, doc: &str) {
        self.cloud.borrow_mut().push(Saved { id: id.into(), name: name.into(), at: 1e12, doc: doc.into() })
    }
    fn cloud_delete(&self, id: &str) {
        self.cloud.borrow_mut().retain(|s| s.id != id)
    }
}

fn app() -> App {
    let mut a = App::new(Rc::new(Fake::default()), false, "");
    a.load(Doc::default(), "Prueba", None);
    a.size = (1000.0, 700.0);
    a.fit = false;
    a
}
fn put(a: &mut App, ty: &str, x: i32, y: i32) -> String {
    a.arm(ty);
    a.place(x, y);
    a.armed = None;
    a.one().unwrap().id.clone()
}
/// Press, move in steps and let go. Coordinates in grid steps.
fn drag(a: &mut App, from: (f32, f32), to: (f32, f32), add: bool) {
    let (p, q) = (a.view.to(from.0, from.1), a.view.to(to.0, to.1));
    a.press(p, Button::Primary, add, false);
    for i in 1..=8 {
        let k = i as f32 / 8.0;
        a.motion((p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k))
    }
    a.lift(q, add)
}
fn tap(a: &mut App, at: (f32, f32)) {
    drag(a, at, at, false)
}
fn pin(a: &App, id: &str, k: usize) -> (f32, f32) {
    let p = a.part(id).unwrap();
    let q = cs_core::parts::get(&p.ty).unwrap().pin(p, k);
    (q.0 as f32, q.1 as f32)
}

#[test]
fn wires_two_parts_moves_one_and_undoes() {
    let mut a = app();
    let r = put(&mut a, "resistor", 6, 4);
    let c = put(&mut a, "resistor", 16, 8);
    let (p, q) = (pin(&a, &r, 1), pin(&a, &c, 0));
    drag(&mut a, p, q, false);
    assert!(!a.doc.wires.is_empty());
    let before = a.doc.clone();
    let body = a.part(&c).map(|p| (p.x as f32, p.y as f32)).unwrap();
    drag(&mut a, body, (body.0 + 3.0, body.1 + 2.0), false);
    assert_eq!(a.part(&c).unwrap().x, 19);
    // the cable still joins the same two pins
    let nets = cs_core::compile::nets_of(&a.doc.comps, &a.doc.wires);
    let at = |p: (f32, f32)| nets.of[&(p.0 as i32, p.1 as i32)].clone();
    assert_eq!(at(pin(&a, &r, 1)), at(pin(&a, &c, 0)));
    a.undo(-1);
    assert_eq!(a.doc, before);
    a.undo(1);
    assert_ne!(a.doc, before);
}

#[test]
fn a_cable_can_be_picked_at_its_node_and_deleted() {
    let mut a = app();
    let r = put(&mut a, "resistor", 6, 4);
    let c = put(&mut a, "resistor", 16, 4);
    let (p, q) = (pin(&a, &r, 1), pin(&a, &c, 0));
    drag(&mut a, p, q, false);
    a.clear_sel();
    tap(&mut a, p);
    assert_eq!(a.wsel.len(), a.doc.wires.len());
    a.delete();
    assert!(a.doc.wires.is_empty());
    assert_eq!(a.doc.comps.len(), 2);
}

#[test]
fn area_select_takes_parts_and_cables() {
    let mut a = app();
    for i in 0..3 {
        put(&mut a, "resistor", 6 + 8 * i, 6);
    }
    a.clear_sel();
    a.tool = Tool::Box;
    drag(&mut a, (1.0, 2.0), (18.0, 10.0), false);
    assert_eq!(a.sel.len(), 2);
    assert_eq!(a.tool, Tool::Select);
    a.copy();
    a.hover = None;
    a.paste();
    assert_eq!(a.doc.comps.len(), 5);
}

#[test]
fn a_cancelled_drag_leaves_nothing_behind() {
    let mut a = app();
    let r = put(&mut a, "resistor", 6, 4);
    let before = a.doc.clone();
    let p = a.view.to(6.0, 4.0);
    a.press(p, Button::Primary, false, false);
    a.motion((p.0 + 90.0, p.1 + 60.0));
    assert_ne!(a.doc, before);
    a.cancel();
    assert_eq!(a.doc, before);
    a.lift((p.0 + 90.0, p.1 + 60.0), false);
    assert_eq!(a.doc, before);
    assert!(a.part(&r).is_some());
}

#[test]
fn files_go_out_and_come_back() {
    let mut a = app();
    for e in examples::all() {
        a.load(e.doc.clone(), e.name(), None);
        let doc = a.doc.clone();
        let text = file::write("Uno", &doc);
        let (n, d) = file::read(&text).unwrap();
        assert_eq!((n.as_deref(), &d), (Some("Uno"), &doc), "{}", e.id);
        assert_eq!(file::unshare(&file::share(&doc)).unwrap(), doc, "{}", e.id);
        // files of versions 1 to 4
        let bare = serde_json::to_string(&doc).unwrap();
        assert_eq!(file::read(&bare).unwrap().1, doc);
        assert_eq!(file::read(&format!("{{\"name\":\"x\",\"doc\":{bare}}}")).unwrap().1, doc);
    }
    assert_eq!(file::read("hola"), Err(file::Fail::Unknown));
    assert_eq!(file::read("{\"format\":\"circuit-sim\",\"version\":99}"), Err(file::Fail::Newer(99)));
}

#[test]
fn a_kept_project_reaches_the_account_and_comes_back_on_another_device() {
    let host = Rc::new(Fake::default());
    let mut a = App::new(host.clone(), false, "");
    a.load(examples::all()[0].doc.clone(), "Mío", None);
    a.keep();
    let saved = host.cloud.borrow().clone();
    let other = Rc::new(Fake { cloud: RefCell::new(saved), ..Default::default() });
    let mut b = App::new(other, false, "");
    b.sync();
    assert_eq!(b.list.len(), 1);
    assert_eq!(b.list[0].name, "Mío");
    assert_eq!(b.list[0].doc, a.doc);
}

#[test]
fn names_stay_unique() {
    let mut a = app();
    let r = put(&mut a, "resistor", 6, 4);
    let s = put(&mut a, "resistor", 6, 9);
    assert!(a.rename(&r, &s.to_lowercase()).is_err());
    a.watch(&r, 0);
    a.rename(&r, "Rx").unwrap();
    assert_eq!(a.doc.scope[0].id, "Rx");
}

#[test]
fn every_instrument_says_something_without_a_run() {
    let mut a = app();
    for (k, ..) in cs_editor::instruments::KINDS {
        a.inst.set(*k);
        assert!(matches!(a.figure(), Figure::Hint(_)), "{k:?}");
        a.measure()
    }
    a.inst.set(Kind::Truth);
    a.measure();
    assert!(!a.inst.err.is_empty());
}

#[test]
fn no_edited_circuit_is_ever_lost() {
    let host = Rc::new(Fake::default());
    let open = || App::new(host.clone(), false, "");
    let divider = examples::all().into_iter().find(|e| e.id == "divider").unwrap();
    // what was opened is still there after a reload, edited or not
    open().load(divider.doc.clone(), "Divisor", None);
    assert_eq!(open().proj.name, "Divisor");
    // edited, reloaded, then another one takes the sheet
    let mut a = open();
    put(&mut a, "resistor", 40, 40);
    let mut a = open();
    let kept = a.doc.clone();
    a.new_doc();
    assert_eq!(a.list.len(), 1);
    assert_eq!(a.list[0].doc, kept);
    assert!(open().doc.comps.is_empty(), "a new sheet stays new after a reload");
    // opening a file does the same
    put(&mut a, "led", 5, 5);
    a.import("x.csim", &file::write("X", &divider.doc));
    assert_eq!((a.list.len(), a.proj.name.as_str()), (2, "X"));
    // deleting the project on the sheet leaves its circuit there, and it counts as unsaved
    a.keep();
    let id = a.proj.id.clone();
    a.remove_project(&id);
    a.new_doc();
    assert!(a.list.iter().any(|p| p.name == "X"));
    // an example that nobody touched is not kept
    let n = a.list.len();
    a.load(divider.doc.clone(), "Divisor", None);
    a.new_doc();
    assert_eq!(a.list.len(), n)
}

/// Every cable segment of every example, slid a few steps each way, keeps its connections.
#[test]
fn sliding_never_changes_what_is_connected() {
    use cs_core::wires;
    let (mut all, mut stuck) = (0, 0);
    for e in examples::all() {
        for w in &e.doc.wires {
            for d in [-4, -2, -1, 1, 2, 4] {
                all += 1;
                match wires::slide(&e.doc, w.id, d, d) {
                    Some(d) => assert!(wires::same_nets(&e.doc, &d), "{} {}", e.id, w.id),
                    None => stuck += 1,
                }
            }
        }
    }
    assert!(stuck * 4 < all, "{stuck} of {all} slides refused")
}

#[test]
fn sliding_a_cable_away_from_a_chip_leaves_the_pin_first() {
    let mut a = app();
    let u = put(&mut a, "atmega328p", 30, 20);
    let d = cs_core::parts::get("atmega328p").unwrap();
    let vcc = d.chip.as_ref().unwrap().vcc[0];
    let p = pin(&a, &u, vcc);
    drag(&mut a, p, (p.0 - 8.0, p.1), false);
    let before = a.doc.clone();
    drag(&mut a, (p.0 - 4.0, p.1), (p.0 - 4.0, p.1 - 3.0), false);
    assert!(a.doc != before && cs_core::wires::same_nets(&before, &a.doc));
    assert!(a.doc.wires.iter().any(|w| w.y1 as f32 == p.1 - 3.0));
}

#[test]
fn a_loose_part_moved_onto_a_cable_goes_in_series() {
    let mut a = app();
    let r = put(&mut a, "resistor", 6, 4);
    let s = put(&mut a, "resistor", 26, 4);
    let (p, q) = (pin(&a, &r, 1), pin(&a, &s, 0));
    drag(&mut a, p, q, false);
    let m = put(&mut a, "resistor", 16, 12);
    drag(&mut a, (16.0, 12.0), (16.0, 4.0), false);
    let n = cs_core::compile::nets_of(&a.doc.comps, &a.doc.wires);
    let net = |id: &str, k| {
        let p = pin(&a, id, k);
        n.of[&(p.0 as i32, p.1 as i32)].clone()
    };
    assert_ne!(net(&m, 0), net(&m, 1));
    assert_eq!(net(&r, 1), net(&m, 0));
    assert_eq!(net(&m, 1), net(&s, 0));
}

#[test]
fn deleting_during_a_drag_sticks() {
    let mut a = app();
    put(&mut a, "resistor", 6, 4);
    let p = a.view.to(6.0, 4.0);
    a.press(p, Button::Primary, false, false);
    a.motion((p.0 + 60.0, p.1));
    a.delete();
    a.motion((p.0 + 90.0, p.1));
    a.lift((p.0 + 90.0, p.1), false);
    assert!(a.doc.comps.is_empty());
}

#[test]
fn push_buttons_press_and_also_move() {
    let mut a = app();
    let b = put(&mut a, "button", 10, 10);
    let p = a.view.to(10.0, 10.0);
    a.press(p, Button::Primary, false, false);
    assert!(a.part(&b).unwrap().b("closed"));
    a.motion((p.0 + 80.0, p.1));
    a.motion((p.0 + 100.0, p.1));
    a.lift((p.0 + 100.0, p.1), false);
    assert_eq!(a.part(&b).unwrap().x, 15);
    assert!(!a.part(&b).unwrap().b("closed"));
}

#[test]
fn values_as_people_write_them() {
    use cs_core::util::parse_si;
    for (s, v) in [("4k7", 4700.0), ("2R2", 2.2), ("1M5", 1.5e6), ("4.7k", 4700.0), ("10", 10.0)] {
        assert!((parse_si(s).unwrap() / v - 1.0).abs() < 1e-9, "{s}")
    }
    for s in ["1e400", "4k7k", "4.7k5", "abc", ""] {
        assert_eq!(parse_si(s), None, "{s}")
    }
}

/// Shortcuts can move from one action to another, and the change survives a reload.
#[test]
fn shortcuts_can_be_changed() {
    use cs_editor::keys::Act;
    let h: Rc<Fake> = Rc::new(Fake::default());
    let mut a = App::new(h.clone(), false, "");
    assert_eq!(a.act_for("W"), Some(Act::Wire));
    assert_eq!(a.bind("wire", "R").map(|n| n.1), Some("Rotate"));
    assert_eq!((a.act_for("R"), a.act_for("W")), (Some(Act::Wire), None));
    assert!(a.keys_of("rotate").is_empty());
    let mut b = App::new(h.clone(), false, "");
    assert_eq!(b.act_for("R"), Some(Act::Wire));
    b.run(Act::Wire);
    assert!(b.tool == Tool::Wire);
    b.run(Act::Put("resistor"));
    assert_eq!(b.armed.as_ref().map(|p| p.ty.as_str()), Some("resistor"));
    // taking one of two shortcuts leaves the other
    b.bind("fit", "Backspace");
    assert_eq!(b.keys_of("delete"), ["Delete"]);
    // back to the original by hand is the same as never having changed it
    b.bind("rotate", "R");
    b.bind("wire", "W");
    assert!(!b.prefs.keys.contains_key("rotate") && !b.prefs.keys.contains_key("wire"));
    b.reset_keys();
    assert!(b.prefs.keys.is_empty())
}
/// Preferences written by an older version keep working with the new fields.
#[test]
fn old_preferences_still_load() {
    let h = Rc::new(Fake::default());
    h.set("circuitsim.prefs6", r#"{"theme":"paper","es":true,"dock_h":300.0}"#);
    let a = App::new(h, false, "");
    assert_eq!((a.prefs.dock_h, a.prefs.parts_w), (300.0, 376.0));
    assert!(a.prefs.code_win.docked() && a.prefs.keys.is_empty())
}

/// A link holds the whole circuit, stays short, and old links still open.
#[test]
fn links_go_both_ways() {
    for e in examples::all() {
        let s = file::share(&e.doc);
        assert!(s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'), "{}", e.id);
        assert!(s.len() < 6000, "{} {}", e.id, s.len());
        let h = Rc::new(Fake::default());
        let mut a = App::new(h.clone(), false, "");
        a.load(e.doc.clone(), "x", None);
        let b = App::new(Rc::new(Fake::default()), false, &s);
        assert_eq!(serde_json::to_value(&a.doc).unwrap(), serde_json::to_value(&b.doc).unwrap(), "{}", e.id);
        assert!(b.tour.is_none(), "who opens a link came to see that circuit")
    }
    let d = examples::all().remove(0).doc;
    let old: String = serde_json::to_string(&d).unwrap().bytes().map(|b| format!("%{b:02X}")).collect();
    assert_eq!(file::unshare(&old), Some(d));
    assert_eq!(file::unshare("zzzz"), None);
}
#[test]
fn the_right_button_selects_what_it_points_at() {
    let h = Rc::new(Fake::default());
    let mut a = App::new(h.clone(), false, "");
    assert_eq!(a.tour, Some(0));
    a.size = (1200.0, 800.0);
    let r = a.doc.comps.iter().find(|p| p.id == "R1").unwrap().clone();
    a.context(a.view.to(r.x as f32, r.y as f32));
    assert!(a.menu.is_some() && a.one().map(|p| p.id.as_str()) == Some("R1"));
    a.context(a.view.to(-30.0, -30.0));
    assert!(a.sel.is_empty() && a.wsel.is_empty());
    a.save_prefs();
    assert_eq!(App::new(h, false, "").tour, None, "the tour is only for the first time")
}

/// Every part, example and idea is explained in both languages, and the texts name things that exist.
#[test]
fn everything_is_explained() {
    use cs_editor::learn::*;
    for t in cs_core::parts::tabs() {
        for id in t.groups.iter().flat_map(|g| &g.1) {
            assert!(about(id).map_or(0, |s| s.len()) > 20, "no explanation for the part {id}")
        }
    }
    for e in examples::all() {
        assert!(story(&e.id).is_some(), "no explanation for the example {}", e.id);
        assert!(TOPICS.iter().any(|x| x.0 == e.g), "{} has the unknown topic {}", e.id, e.g);
    }
    for (id, _) in TOPICS {
        assert!(examples::all().iter().any(|e| e.g == id), "{id} is empty")
    }
    assert!(ideas().iter().all(|i| i.1.iter().all(|p| p.len() > 40)))
}

/// Lessons start with their first step undone, point at parts that exist, and tick when it is done.
#[test]
fn lessons_follow_what_the_person_does() {
    use cs_editor::learn::*;
    let mut a = app();
    let at = |a: &App| match a.guide {
        Some(Guide::Lesson(_, n, ok)) => (n, ok),
        _ => panic!("no lesson"),
    };
    for (i, l) in LESSONS.iter().enumerate() {
        a.start_lesson(i);
        assert_eq!(a.doc.comps.is_empty(), l.from.is_empty(), "{}", l.id);
        a.check_lesson();
        assert_eq!(at(&a), (0, false), "{} starts already done", l.id);
        for s in l.steps {
            if let Point::Part(id) = s.point {
                assert!(a.part(id).is_some(), "{}: there is no {id}", l.id)
            }
        }
    }
    a.start_lesson(0);
    a.set_param("SW1", "closed", false.into(), true);
    a.check_lesson();
    assert_eq!(at(&a), (0, true));
    a.next_step();
    a.set_param("SW1", "closed", true.into(), true);
    a.check_lesson();
    a.next_step();
    a.sel.insert("R1".into());
    a.check_lesson();
    a.next_step();
    a.set_param("R1", "r", "1k".into(), true);
    a.check_lesson();
    a.next_step();
    a.open.dock = true;
    a.check_lesson();
    assert_eq!(at(&a), (4, true));
    a.next_step();
    assert!(a.prefs.learned.contains("tour") && at(&a).0 == LESSONS[0].steps.len());
    a.check_lesson();
    a.next_step();

    // the editing steps of the others
    let id = |s: &str| LESSONS.iter().position(|l| l.id == s).unwrap();
    a.start_lesson(id("blink"));
    a.code_for = Some("U1".into());
    a.check_lesson();
    a.next_step();
    let c = a.part("U1").unwrap().s("code").replace("500", "100");
    a.set_param("U1", "code", c.into(), true);
    a.check_lesson();
    assert_eq!(at(&a), (1, true));
    a.start_lesson(id("knob"));
    a.set_param("RV1", "pos", 60.into(), true);
    a.check_lesson();
    assert_eq!(at(&a), (0, true));
    a.next_step();
    a.next_step();
    let c = a.part("U1").unwrap().s("code").replace("180", "90");
    a.set_param("U1", "code", c.into(), true);
    a.check_lesson();
    assert_eq!(at(&a), (2, true));
    a.open_example("555");
    assert_eq!(a.guide, Some(Guide::Example("555".into())));
    a.new_doc();
    assert!(a.guide.is_none())
}

/// The first visit takes the browser's language; after that, the one the person chose.
#[test]
fn the_language_is_the_persons() {
    use cs_core::util::{lang, set_lang, t, Lang};
    struct Abroad(Fake, &'static str);
    impl Host for Abroad {
        fn now_ms(&self) -> f64 {
            1e12
        }
        fn language(&self) -> String {
            self.1.into()
        }
        fn get(&self, k: &str) -> Option<String> {
            self.0.get(k)
        }
        fn set(&self, k: &str, v: &str) -> bool {
            self.0.set(k, v)
        }
        fn engine(&self) -> Engine {
            Engine::Loading
        }
        fn run(&self, _: u32, _: &str) {}
        fn poll(&self) -> Option<(u32, Raw)> {
            None
        }
        fn cloud(&self) -> Option<Vec<Saved>> {
            None
        }
        fn cloud_put(&self, _: &str, _: &str, _: &str) {}
        fn cloud_delete(&self, _: &str) {}
    }
    for (code, l) in [("de-AT", Lang::De), ("zh-Hans-CN", Lang::Zh), ("pt-BR", Lang::En), ("es-MX", Lang::Es)]
    {
        let h = Rc::new(Abroad(Fake::default(), code));
        let mut a = App::new(h.clone(), false, "");
        assert_eq!(lang(), l, "{code}");
        a.prefs.lang = "fr".into();
        a.save_prefs();
        App::new(h, false, "");
        assert_eq!(lang(), Lang::Fr);
    }
    // the choice kept by versions with two languages
    let h = Rc::new(Abroad(Fake::default(), "de"));
    h.set("circuitsim.prefs6", r#"{"es":false}"#);
    App::new(h, false, "");
    assert_eq!(lang(), Lang::En);
    // a text nobody has translated comes out in English
    set_lang(Lang::Ru);
    assert_eq!(t("algo sin traducir", "something untranslated"), "something untranslated");
    set_lang(Lang::Es)
}
/// A part picked now is an HC; one that comes in a file says nothing about it and stays ideal.
#[test]
fn new_gates_are_like_the_real_ones() {
    let mut a = app();
    let id = put(&mut a, "nand", 10, 10);
    assert_eq!((a.part(&id).unwrap().s("fam"), a.part(&id).unwrap().s("vdd")), ("hc".into(), "5".into()));
    let mut d = a.doc.clone();
    d.comps[0].p.clear();
    a.load(d, "old", None);
    assert_eq!(a.part(&id).unwrap().s("fam"), "ideal")
}
