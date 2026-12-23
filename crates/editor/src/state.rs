//! The open circuit, its history, the selection, the projects and the preferences, with every action on them.
use crate::{
    debug::Debug,
    file,
    host::Host,
    instruments::{Inst, Kind},
    learn::Guide,
    sim::Sim,
    study::Study,
    view::View,
};
use cs_core::{
    compile,
    doc::*,
    examples, export,
    parts::{self, custom},
    util::*,
    wires,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    rc::Rc,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Wire,
    Pan,
    Box,
}

/// Pages of the central menu.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Section {
    Start,
    Learn,
    Projects,
    Examples,
    Library,
    Real,
    Micros,
    Tools,
    Review,
    Assistant,
    Export,
    Settings,
    Keys,
    Help,
}
pub const SECTIONS: [(Section, (&str, &str)); 14] = [
    (Section::Start, ("Inicio", "Start")),
    (Section::Learn, ("Aprender", "Learn")),
    (Section::Projects, ("Proyectos", "Projects")),
    (Section::Examples, ("Ejemplos", "Examples")),
    (Section::Library, ("Componentes", "Parts")),
    (Section::Real, ("Simulación real", "Real parts")),
    (Section::Micros, ("Microcontroladores", "Microcontrollers")),
    (Section::Tools, ("Instrumentos y análisis", "Instruments and analysis")),
    (Section::Review, ("Revisión del circuito", "Circuit review")),
    (Section::Assistant, ("Asistente", "Assistant")),
    (Section::Export, ("Exportar", "Export")),
    (Section::Settings, ("Ajustes", "Settings")),
    (Section::Keys, ("Atajos de teclado", "Keyboard shortcuts")),
    (Section::Help, ("Ayuda", "Help")),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Menu(Section),
    Edit,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub theme: String,
    /// Code of the language (see `LANGS`); empty until the first visit chooses one.
    pub lang: String,
    /// How versions before 5.4 kept the language: true for Spanish.
    #[serde(skip_serializing)]
    pub es: Option<bool>,
    pub flow: bool,
    pub volts: bool,
    pub values: bool,
    pub names: bool,
    pub speed: f64,
    pub dock_h: f32,
    /// Shortcuts the person changed (see `keys`).
    pub keys: BTreeMap<String, Vec<String>>,
    /// Width of the parts panel, the details panel and the program window.
    pub parts_w: f32,
    pub side_w: f32,
    pub code_w: f32,
    pub code_win: Win,
    /// Size of the letters of the program, in pixels.
    pub code_px: f32,
    /// What shows under the program, and how tall it is.
    pub under: Under,
    pub under_h: f32,
    /// Explain each part in its details.
    pub about: bool,
    /// Two fingers zoom the drawing instead of the whole page.
    pub pinch_sheet: bool,
    /// Lessons finished.
    pub learned: BTreeSet<String>,
}

/// The lower half of the program window.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum Under {
    #[default]
    Nothing,
    Serial,
    Steps,
}

/// How the program window is shown: beside the sheet, floating at `at` (x, y, width, height), or over everything.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Win {
    pub float: bool,
    pub full: bool,
    pub at: [f32; 4],
}
impl Win {
    /// It takes the right side, so the rest makes room for it.
    pub fn docked(&self) -> bool {
        !self.float && !self.full
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            theme: "graphite".into(),
            lang: String::new(),
            es: None,
            flow: true,
            volts: true,
            values: false,
            names: false,
            speed: 1.0,
            dock_h: 270.0,
            keys: BTreeMap::new(),
            parts_w: 376.0,
            side_w: 302.0,
            code_w: 536.0,
            code_win: Win::default(),
            code_px: 13.0,
            under: Under::Nothing,
            under_h: 190.0,
            about: true,
            pinch_sheet: false,
            learned: BTreeSet::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Proj {
    pub id: String,
    pub name: String,
    pub at: f64,
    /// Changed since it was opened or saved, and not among the projects yet.
    #[serde(default)]
    pub edited: bool,
    pub doc: Doc,
}

/// What the pointer is doing since it was pressed.
#[derive(Clone, PartialEq)]
pub enum Drag {
    None,
    Pan,
    Box {
        from: (f32, f32),
        add: bool,
    },
    Move {
        src: Rc<Doc>,
        from: (f32, f32),
        last: Pt,
        tap: String,
    },
    Slide {
        src: Rc<Doc>,
        id: u32,
        from: (f32, f32),
        last: Pt,
    },
    Wire {
        from: Pt,
    },
    /// Holding down a push button or a keypad key.
    Press(String),
}

/// Panels over the sheet. They stay closed until they are needed.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Open {
    /// Tab of the parts panel.
    pub parts: Option<String>,
    pub sheet: bool,
    pub dock: bool,
    /// On a phone the details of a part open on request.
    pub info: bool,
}

// These keys keep the old name of the program, so nobody loses saved circuits.
const NOW: &str = "circuitsim.now";
const PROJECTS: &str = "circuitsim.projects";
/// Models the person imported.
const LIBRARY: &str = "circuitsim.library";
const PREFS: &str = "circuitsim.prefs6";

pub struct App {
    pub host: Rc<dyn Host>,
    pub prefs: Prefs,
    pub doc: Doc,
    pub proj: Proj,
    pub list: Vec<Proj>,
    pub hist: Vec<Rc<Doc>>,
    pub hi: usize,
    pub sel: HashSet<String>,
    pub wsel: HashSet<u32>,
    pub screen: Screen,
    pub open: Open,
    pub tool: Tool,
    /// Part waiting to be placed.
    pub armed: Option<Part>,
    /// The armed part is being dragged out of the parts panel.
    pub carry: bool,
    pub view: View,
    /// Size of the sheet on screen, and the edge that panels cover (left, top, right, bottom).
    pub size: (f32, f32),
    pub edge: [f32; 4],
    pub fit: bool,
    pub drag: Drag,
    /// Node where a tapped cable starts.
    pub sticky: Option<Pt>,
    pub clip: Option<Doc>,
    pub sim: Sim,
    pub touch: bool,
    pub narrow: bool,
    /// A phone on its side: tools down the left and panels on the right.
    pub flat: bool,
    pub real_for: Option<(String, Vec<&'static str>)>,
    pub toast: Option<(String, f64)>,
    pub time: f64,
    pub code_for: Option<String>,
    /// The program being walked through, and the lines marked in each chip.
    pub debug: Option<Debug>,
    pub breaks: HashMap<String, BTreeSet<u32>>,
    /// This press of the right button already did something: it dropped the part being placed.
    pub spent: bool,
    /// Where the right-click menu is open.
    pub menu: Option<(f32, f32)>,
    /// Page of the first tour, if it is on screen.
    pub tour: Option<usize>,
    /// The lesson or explanation over the sheet, whether it is unfolded, and how tall it is on screen.
    pub guide: Option<Guide>,
    pub unfold: bool,
    pub guide_h: f32,
    pub inst: Inst,
    pub study: Study,
    pub spice: String,
    pub spice_err: String,
    pub cloud_at: HashMap<String, f64>,
    /// When a saved project last changed without reaching the account.
    pub unsent: Option<f64>,
    pub hover: Option<(f32, f32)>,
    pub press: Option<(f32, f32)>,
    pub(crate) moved: bool,
    pub(crate) last: (f32, f32),
    pub(crate) last_tap: (f64, (f32, f32)),
    /// Grows with every change a panel could show.
    pub rev: u64,
}

impl App {
    /// `shared` is the text after `#` in the address, when the page was opened from a link.
    pub fn new(host: Rc<dyn Host>, touch: bool, shared: &str) -> App {
        let read = |k: &str| host.get(k);
        let mut prefs: Prefs = read(PREFS).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        if prefs.lang.is_empty() {
            let l = prefs
                .es
                .map_or_else(|| Lang::from(&host.language()), |es| if es { Lang::Es } else { Lang::En });
            prefs.lang = l.code().into()
        }
        set_lang(Lang::from(&prefs.lang));
        if let Some(s) = read(LIBRARY).filter(|s| !s.is_empty()) {
            cs_core::real::restore(&s)
        }
        // someone who never opened the program here, and did not come to see a shared circuit
        let first = read(PREFS).is_none() && read(NOW).is_none() && shared.is_empty();
        let list = read(PROJECTS).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let now = read(NOW).and_then(|s| serde_json::from_str::<Proj>(&s).ok());
        let old = read("circuitsim.doc").and_then(|s| serde_json::from_str::<Doc>(&s).ok());
        let mut a = App {
            host,
            prefs,
            doc: Doc::default(),
            proj: Proj::default(),
            list,
            hist: vec![],
            hi: 0,
            sel: HashSet::new(),
            wsel: HashSet::new(),
            screen: Screen::Edit,
            open: Open::default(),
            tool: Tool::Select,
            armed: None,
            carry: false,
            view: View { x: 40.0, y: 40.0, z: 1.0 },
            size: (0.0, 0.0),
            edge: [0.0; 4],
            fit: true,
            drag: Drag::None,
            sticky: None,
            clip: None,
            sim: Sim::default(),
            touch,
            narrow: false,
            flat: false,
            real_for: None,
            toast: None,
            time: 0.0,
            code_for: None,
            debug: None,
            breaks: HashMap::new(),
            spent: false,
            menu: None,
            tour: None,
            guide: None,
            unfold: true,
            guide_h: 0.0,
            inst: Inst::default(),
            study: Study::default(),
            spice: String::new(),
            spice_err: String::new(),
            cloud_at: HashMap::new(),
            unsent: None,
            hover: None,
            press: None,
            moved: false,
            last: (0.0, 0.0),
            last_tap: (0.0, (0.0, 0.0)),
            rev: 0,
        };
        a.sim.speed = a.prefs.speed;
        if let Some(d) = file::unshare(shared).filter(|d| !d.comps.is_empty()) {
            // a link must not cost anyone the circuit they were editing
            if let Some(p) = now.filter(|p| p.edited && !p.doc.comps.is_empty()) {
                a.list.retain(|q| q.id != p.id);
                a.list.insert(0, p);
                a.save_list()
            }
            a.load(d, t("Circuito compartido", "Shared circuit"), None)
        } else if let Some(p) = now {
            a.load(p.doc, &p.name, Some(p.id));
            a.proj.edited = p.edited;
            a.save_now()
        } else if let Some(d) = old.filter(|d| !d.comps.is_empty()) {
            a.load(d, t("Mi circuito", "My circuit"), None)
        } else {
            let e = examples::all().remove(0);
            a.load(e.doc.clone(), e.name(), None)
        }
        a.tour = first.then_some(0);
        a
    }
    pub fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), self.time + 3.5));
        self.rev += 1
    }
    fn new_id(&self) -> String {
        let mut n = self.host.now_ms() as u64;
        while self.proj.id == format!("p{n}") || self.list.iter().any(|q| q.id == format!("p{n}")) {
            n += 1
        }
        format!("p{n}")
    }
    pub fn load(&mut self, mut d: Doc, name: &str, id: Option<String>) {
        for c in &d.custom {
            custom::register(c)
        }
        for p in &mut d.comps {
            if let Some(def) = parts::get(&p.ty) {
                for q in &def.params {
                    p.p.entry(q.k.into()).or_insert_with(|| q.def.clone());
                }
            }
        }
        wires::clean(&mut d);
        self.doc = d;
        self.proj = Proj {
            id: id.unwrap_or_else(|| self.new_id()),
            name: name.into(),
            at: self.host.now_ms(),
            edited: false,
            doc: Doc::default(),
        };
        self.hist = vec![Rc::new(self.doc.clone())];
        self.hi = 0;
        self.clear_sel();
        self.fit = true;
        self.sim.reset();
        self.code_for = None;
        self.debug = None;
        self.breaks.clear();
        self.menu = None;
        self.guide = None;
        self.inst.clear();
        self.study = Study::new(self.study.topic);
        self.armed = None;
        self.sticky = None;
        self.drag = Drag::None;
        self.screen = Screen::Edit;
        self.save_now();
        self.rev += 1
    }
    pub fn clear_sel(&mut self) {
        self.sel.clear();
        self.wsel.clear()
    }
    /// Close an edit: clean the wiring, remember it for undo, save it and simulate again.
    pub fn commit(&mut self) {
        wires::clean(&mut self.doc);
        self.wsel.retain(|w| self.doc.wires.iter().any(|x| x.id == *w));
        if self.hist.get(self.hi).map_or(false, |h| **h == self.doc) {
            return;
        }
        self.hist.truncate(self.hi + 1);
        self.hist.push(Rc::new(self.doc.clone()));
        if self.hist.len() > 200 {
            self.hist.remove(0);
        }
        self.hi = self.hist.len() - 1;
        self.changed()
    }
    fn changed(&mut self) {
        self.rev += 1;
        self.proj.edited = true;
        self.save_now();
        self.sim.edited(self.time)
    }
    pub fn save_now(&mut self) {
        self.proj.at = self.host.now_ms();
        let p = Proj { doc: self.doc.clone(), ..self.proj.clone() };
        if let Ok(s) = serde_json::to_string(&p) {
            self.host.set(NOW, &s);
        }
        if let Some(q) = self.list.iter_mut().find(|q| q.id == p.id) {
            let new = q.doc != p.doc || q.name != p.name;
            if new {
                *q = Proj { edited: false, ..p };
                self.save_list();
                // the account gets it a little later, once the changes pause
                self.unsent = Some(self.time)
            }
        }
    }
    pub fn save_list(&mut self) {
        match serde_json::to_string(&self.list) {
            Ok(s) => {
                if !self.host.set(PROJECTS, &s) {
                    self.say(t(
                        "Este navegador no deja guardar. Usa Exportar para no perder tu trabajo.",
                        "This browser blocks saving. Use Export so you don't lose your work.",
                    ))
                }
            }
            Err(_) => {}
        }
    }
    fn send(&mut self) {
        self.unsent = None;
        let s = file::write(&self.proj.name, &self.doc);
        if s.len() < 900_000 {
            self.host.cloud_put(&self.proj.id, &self.proj.name, &s)
        } else {
            self.say(t(
                "Es muy grande para tu cuenta: se queda en este navegador. Descárgalo.",
                "Too large for your account: it stays in this browser. Download it.",
            ))
        }
    }
    /// Before another circuit takes the sheet: keep this one if it was edited.
    pub fn keep_edited(&mut self) {
        if self.proj.edited && !self.doc.comps.is_empty() {
            self.keep()
        } else if self.unsent.is_some() {
            self.send()
        }
    }
    pub fn keep(&mut self) {
        self.proj.edited = false;
        let p = Proj { doc: self.doc.clone(), ..self.proj.clone() };
        match self.list.iter_mut().find(|q| q.id == p.id) {
            Some(q) => *q = p,
            None => self.list.insert(0, p),
        }
        self.save_list();
        self.save_now();
        self.say(t("Proyecto guardado", "Project saved"));
        self.send()
    }
    /// Bring projects saved on another device, newest version wins.
    pub fn sync(&mut self) {
        if self.unsent.map_or(false, |x| self.time > x + 3.0) {
            self.send()
        }
        let Some(v) = self.host.cloud() else { return };
        let mut ch = false;
        for s in v {
            if self.cloud_at.get(&s.id) == Some(&s.at) {
                continue;
            }
            self.cloud_at.insert(s.id.clone(), s.at);
            let Ok((_, doc)) = file::read(&s.doc) else { continue };
            match self.list.iter_mut().find(|p| p.id == s.id) {
                Some(p) => {
                    if s.at > p.at + 2000.0 && p.id != self.proj.id {
                        *p = Proj { id: s.id, name: s.name, at: s.at, edited: false, doc };
                        ch = true
                    }
                }
                None => {
                    self.list.push(Proj { id: s.id, name: s.name, at: s.at, edited: false, doc });
                    ch = true
                }
            }
        }
        if ch {
            self.list.sort_by(|a, b| b.at.total_cmp(&a.at));
            self.rev += 1;
            self.save_list()
        }
    }
    pub fn save_prefs(&self) {
        if let Ok(s) = serde_json::to_string(&self.prefs) {
            self.host.set(PREFS, &s);
        }
    }
    pub fn undo(&mut self, d: i32) {
        let j = self.hi as i32 + d;
        if j < 0 || j as usize >= self.hist.len() {
            return;
        }
        self.hi = j as usize;
        self.doc = (*self.hist[self.hi]).clone();
        self.sel.retain(|s| self.doc.comps.iter().any(|c| c.id == *s));
        self.wsel.clear();
        self.drag = Drag::None;
        self.sticky = None;
        self.changed()
    }
    pub fn part(&self, id: &str) -> Option<&Part> {
        self.doc.comps.iter().find(|p| p.id == id)
    }
    pub fn part_mut(&mut self, id: &str) -> Option<&mut Part> {
        self.doc.comps.iter_mut().find(|p| p.id == id)
    }
    pub fn one(&self) -> Option<&Part> {
        if self.sel.len() == 1 && self.wsel.is_empty() {
            self.part(self.sel.iter().next().unwrap())
        } else {
            None
        }
    }
    /// Open the menu of what is under the pointer, selecting it unless it was already.
    pub fn context(&mut self, p: (f32, f32)) {
        self.cancel();
        self.armed = None;
        self.sticky = None;
        let w = self.view.from(p);
        let part = self.part_hit(w).map(|p| p.id.clone());
        let wire = self.wires_at(w, if self.touch { 0.6 } else { 0.35 }).first().map(|x| x.1);
        match (part, wire) {
            (Some(id), _) if self.sel.contains(&id) => {}
            (Some(id), _) => {
                self.clear_sel();
                self.sel.insert(id);
            }
            (_, Some(w)) if self.wsel.contains(&w) => {}
            (_, Some(w)) => {
                self.clear_sel();
                self.wsel = wires::cable(&self.doc, w)
            }
            _ => self.clear_sel(),
        }
        self.hover = Some(p);
        self.menu = Some(p);
        self.rev += 1
    }
    pub fn delete(&mut self) {
        self.settle();
        if self.sel.is_empty() && self.wsel.is_empty() {
            return;
        }
        let (s, w) = (std::mem::take(&mut self.sel), std::mem::take(&mut self.wsel));
        self.doc.comps.retain(|p| !s.contains(&p.id));
        self.doc.wires.retain(|x| !w.contains(&x.id));
        self.doc.scope.retain(|x| !s.contains(&x.id));
        self.commit()
    }
    /// Turn or mirror the selection around its centre; cables follow.
    /// Stop a drag that is under way, so an action from the keyboard doesn't fight with it.
    fn settle(&mut self) {
        if matches!(self.drag, Drag::Move { .. } | Drag::Slide { .. }) {
            self.cancel()
        }
    }
    /// Take a tool, dropping the part or the cable that was half placed.
    pub fn pick(&mut self, k: Tool) {
        self.armed = None;
        self.sticky = None;
        self.tool = if self.tool == k { Tool::Select } else { k }
    }
    pub fn turn(&mut self, flip: bool) {
        self.settle();
        if self.armed.is_some() {
            let p = self.armed.as_mut().unwrap();
            if flip {
                p.flip = !p.flip
            } else {
                p.rot = (p.rot + 1) % 4
            }
            return;
        }
        let ps: Vec<Pt> =
            self.doc.comps.iter().filter(|p| self.sel.contains(&p.id)).map(|p| (p.x, p.y)).collect();
        if ps.is_empty() {
            return;
        }
        let n = ps.len();
        let c = if n == 1 {
            ps[0]
        } else {
            let (a, b) = (ps.iter().map(|p| p.0), ps.iter().map(|p| p.1));
            (
                (a.clone().min().unwrap() + a.max().unwrap()).div_euclid(2),
                (b.clone().min().unwrap() + b.max().unwrap()).div_euclid(2),
            )
        };
        let mv = move |q: Pt| {
            let (x, y) = (q.0 - c.0, q.1 - c.1);
            if flip {
                (c.0 + x, c.1 - y)
            } else {
                (c.0 - y, c.1 + x)
            }
        };
        let src = self.doc.clone();
        let mut d = src.clone();
        for p in d.comps.iter_mut().filter(|p| self.sel.contains(&p.id)) {
            let q = mv((p.x, p.y));
            p.x = q.0;
            p.y = q.1;
            if flip {
                p.flip = !p.flip;
                p.rot = (4 - p.rot) % 4
            } else {
                p.rot = (p.rot + 1) % 4
            }
        }
        self.doc = wires::reattach(&src, d, &self.sel, &self.wsel, &mv);
        self.commit()
    }
    pub fn nudge(&mut self, dx: i32, dy: i32) {
        self.settle();
        if self.sel.is_empty() && self.wsel.is_empty() {
            return;
        }
        self.doc = wires::moved(&self.doc, &self.sel, &self.wsel, dx, dy);
        self.commit()
    }
    pub fn copy(&mut self) {
        let comps: Vec<Part> = self.doc.comps.iter().filter(|p| self.sel.contains(&p.id)).cloned().collect();
        let wires: Vec<Wire> = self.doc.wires.iter().filter(|w| self.wsel.contains(&w.id)).copied().collect();
        if comps.is_empty() && wires.is_empty() {
            return;
        }
        self.clip = Some(Doc { comps, wires, ..Default::default() })
    }
    pub fn paste(&mut self) {
        self.settle();
        let Some(c) = self.clip.clone() else { return };
        let b = export::bounds(&c).unwrap_or([0.0; 4]);
        let (dx, dy) = match self.hover {
            Some(p) => {
                let w = self.view.from(p);
                ((w.0 - (b[0] + b[2]) / 2.0).round() as i32, (w.1 - (b[1] + b[3]) / 2.0).round() as i32)
            }
            _ => (0, (b[3] - b[1]).ceil() as i32 + 2),
        };
        self.insert(c, dx, dy)
    }
    pub fn insert(&mut self, c: Doc, dx: i32, dy: i32) {
        self.clear_sel();
        let mut n = self.doc.wires.iter().map(|w| w.id).max().unwrap_or(0);
        for mut p in c.comps {
            p.x += dx;
            p.y += dy;
            let i = examples::add(&mut self.doc, p);
            self.sel.insert(self.doc.comps[i].id.clone());
        }
        for mut w in c.wires {
            n += 1;
            w.id = n;
            w.x1 += dx;
            w.x2 += dx;
            w.y1 += dy;
            w.y2 += dy;
            self.wsel.insert(n);
            self.doc.wires.push(w)
        }
        self.commit()
    }
    pub fn duplicate(&mut self) {
        self.settle();
        let keep = self.clip.take();
        self.copy();
        if let Some(c) = self.clip.take() {
            let b = export::bounds(&c).unwrap_or([0.0; 4]);
            self.insert(c, 0, (b[3] - b[1]).ceil() as i32 + 2)
        }
        self.clip = keep
    }
    pub fn select_all(&mut self) {
        self.sel = self.doc.comps.iter().map(|p| p.id.clone()).collect();
        self.wsel = self.doc.wires.iter().map(|w| w.id).collect()
    }
    pub fn arm(&mut self, ty: &str) {
        self.armed = Some(self.fresh(ty));
        self.tool = Tool::Select;
        self.sticky = None;
        self.screen = Screen::Edit;
        self.rev += 1;
        if self.narrow {
            self.open = Open::default()
        }
    }
    /// Arm a part that is being dragged out of the parts panel.
    pub fn take(&mut self, ty: &str) {
        self.arm(ty);
        self.carry = true
    }
    /// Whether some switch or button is tied to this keyboard key.
    pub fn has_key(&self, k: &str) -> bool {
        self.doc.comps.iter().any(|p| p.ty != "keypad" && p.s("key") == k)
    }
    /// A keyboard key went down or up: work the switches and buttons tied to it.
    pub fn key(&mut self, k: &str, down: bool) {
        let tied = self.doc.comps.iter().filter(|p| p.ty != "keypad" && p.s("key") == k);
        let tied: Vec<(String, bool)> =
            tied.filter_map(|p| parts::get(&p.ty).map(|d| (p.id.clone(), d.momentary))).collect();
        for (id, momentary) in tied {
            if momentary {
                self.set_param(&id, "closed", down.into(), true)
            } else if down {
                self.toggle(&id)
            }
        }
    }
    pub fn fresh(&self, ty: &str) -> Part {
        let mut p = examples::make(ty, 0, 0, 0, &[]);
        if let Some(d) = parts::get(ty) {
            p.rot = d.rot0
        }
        parts::levels::brand_new(&mut p);
        p
    }
    pub fn place(&mut self, x: i32, y: i32) {
        let Some(mut p) = self.armed.clone() else { return };
        p.x = x;
        p.y = y;
        // labels with the same name are joined, so a new one gets a name nobody uses
        if p.ty == "label" {
            let free = |n: &String| !self.doc.comps.iter().any(|q| q.ty == "label" && q.s("name") == *n);
            if let Some(n) = ('A'..='Z').map(String::from).find(free) {
                p.p.insert("name".into(), n.into());
            }
        }
        let i = examples::add(&mut self.doc, p);
        let id = self.doc.comps[i].id.clone();
        self.clear_sel();
        self.sel.insert(id.clone());
        self.splice(&id);
        self.commit()
    }
    /// A two-pin part dropped on a straight cable opens the cable and goes in series.
    pub(crate) fn splice(&mut self, id: &str) {
        let Some(p) = self.part(id).cloned() else { return };
        let Some(d) = parts::get(&p.ty) else { return };
        if !d.two {
            return;
        }
        let (a, b) = (d.pin(&p, 0), d.pin(&p, 1));
        let hit = self.doc.wires.iter().position(|w| {
            let on = |q: Pt| q == w.a() || q == w.b() || compile::on_seg(q, w);
            on(a) && on(b)
        });
        if let Some(i) = hit {
            let w = self.doc.wires.remove(i);
            let far = |q: Pt, r: Pt| (q.0 - r.0).abs() + (q.1 - r.1).abs();
            let (s, e) = if far(w.a(), a) <= far(w.a(), b) { (a, b) } else { (b, a) };
            let n = self.doc.wires.iter().map(|w| w.id).max().unwrap_or(0).max(w.id) + 1;
            if w.a() != s {
                self.doc.wires.push(Wire { x2: s.0, y2: s.1, ..w })
            }
            if w.b() != e {
                self.doc.wires.push(Wire { id: n, x1: e.0, y1: e.1, ..w })
            }
        }
    }
    /// Change a parameter. Live ones become an event at the playhead; the rest restart the run.
    pub fn set_param(&mut self, id: &str, k: &str, v: serde_json::Value, done: bool) {
        let live = self.part(id).and_then(|p| parts::get(&p.ty)).map_or(false, |d| d.live.contains(&k));
        // the keypad sends the position of its key; everything else its number
        let value = |a: &App| {
            a.part(id).map_or(0.0, |p| match p.ty.as_str() {
                "keypad" => parts::passive::KEYS
                    .find(&p.s(k))
                    .filter(|_| !p.s(k).is_empty())
                    .map_or(0.0, |i| i as f64 + 1.0),
                _ => p.n(k),
            })
        };
        let before = value(self);
        if let Some(p) = self.part_mut(id) {
            p.p.insert(k.into(), v);
        }
        let after = value(self);
        if live {
            if before != after {
                let key = format!("{}.{k}", id.to_lowercase());
                self.sim.event(&key, before, after, self.time)
            }
            if done {
                if let Some(h) = self.hist.get(self.hi).cloned() {
                    if *h != self.doc {
                        self.hist.truncate(self.hi + 1);
                        self.hist.push(Rc::new(self.doc.clone()));
                        self.hi = self.hist.len() - 1;
                        self.save_now()
                    }
                }
            }
        } else if done {
            self.commit()
        } else {
            self.sim.edited(self.time)
        }
    }
    pub fn toggle(&mut self, id: &str) {
        let Some(k) = self.part(id).and_then(|p| parts::get(&p.ty)).and_then(|d| d.toggle) else { return };
        let v = !self.part(id).unwrap().b(k);
        self.set_param(id, k, v.into(), true)
    }
    pub fn assign_real(&mut self, name: &str) {
        let Some(i) = cs_core::real::find(name) else { return };
        let ty = cs_core::real::db().list[i].part_type();
        if let Some((id, _)) = self.real_for.take() {
            self.set_param(&id, "part", name.into(), true);
            self.screen = Screen::Edit;
            self.sel = [id].into()
        } else {
            self.arm(ty);
            if let Some(p) = &mut self.armed {
                p.p.insert("part".into(), name.into());
            }
        }
    }
    pub fn make_block(&mut self, name: &str) -> Result<(), String> {
        let comps: Vec<Part> = self.doc.comps.iter().filter(|p| self.sel.contains(&p.id)).cloned().collect();
        let mut pins: Vec<String> = vec![];
        for p in &comps {
            if p.ty == "label" {
                let n = p.s("name").trim().to_string();
                if !n.is_empty() && !pins.iter().any(|q| q.eq_ignore_ascii_case(&n)) {
                    pins.push(n)
                }
            }
        }
        if pins.is_empty() {
            return Err(t(
                "Pon una etiqueta de nodo en cada punto que quieras como pin del bloque",
                "Put a net label on each point that should become a pin",
            )
            .into());
        }
        if comps.iter().any(|p| {
            parts::get(&p.ty)
                .map_or(false, |d| d.chip.is_some() || d.custom.as_ref().map_or(false, |c| c.kind == "block"))
        }) {
            return Err(t(
                "Un bloque no puede llevar adentro un microcontrolador ni otro bloque",
                "A block cannot contain a microcontroller or another block",
            )
            .into());
        }
        let nm = compile::nets_of(&self.doc.comps, &self.doc.wires);
        let mine: HashSet<&String> = comps
            .iter()
            .flat_map(|p| {
                let d = parts::get(&p.ty).unwrap();
                (0..d.pins.len()).map(|k| d.pin(p, k)).collect::<Vec<_>>()
            })
            .filter_map(|q| nm.of.get(&q))
            .collect();
        let wires = self
            .doc
            .wires
            .iter()
            .filter(|w| nm.of.get(&w.a()).map_or(false, |n| mine.contains(n)))
            .copied()
            .collect();
        let name =
            if name.trim().is_empty() { t("Bloque", "Block").to_string() } else { name.trim().to_string() };
        let c = Custom {
            key: format!("u{:.0}", self.host.now_ms()),
            name,
            kind: "block".into(),
            pins,
            comps,
            wires,
            ..Default::default()
        };
        custom::register(&c);
        let key = c.key.clone();
        self.doc.custom.push(c);
        self.commit();
        self.arm(&key);
        Ok(())
    }
    /// Open a file: a circuit of any version, or a manufacturer's SPICE model.
    pub fn import(&mut self, name: &str, text: &str) {
        let base = name.rsplit_once('.').map_or(name, |x| x.0);
        if text.is_empty() {
            return self
                .say(t("Ese archivo está vacío o pasa de 5 MB", "That file is empty or larger than 5 MB"));
        }
        match file::read(text) {
            Ok((n, d)) => {
                self.keep_edited();
                self.load(d, n.as_deref().filter(|n| !n.is_empty()).unwrap_or(base), None);
                self.screen = Screen::Edit
            }
            Err(file::Fail::Newer(_)) => self.say(t(
                "Ese archivo es de una versión más nueva. Actualiza la página.",
                "That file comes from a newer version. Reload the page.",
            )),
            _ => {
                let low = text.to_lowercase();
                if low.matches(".model").count() > 1 {
                    return self.add_library(text);
                }
                if low.contains(".model") || low.contains(".subckt") {
                    self.spice = text.chars().take(60_000).collect();
                    self.screen = Screen::Menu(Section::Real);
                    self.rev += 1
                } else {
                    self.say(t(
                        "Ese archivo no es un circuito ni un modelo SPICE",
                        "That file is neither a circuit nor a SPICE model",
                    ))
                }
            }
        }
    }
    /// Add the models of a library file, such as LTspice's standard.bjt, to Real parts. They stay in this
    /// browser only: they belong to whoever published them, so they never go into files or the account.
    pub fn add_library(&mut self, text: &str) {
        let n = cs_core::real::import(text);
        self.screen = Screen::Menu(Section::Real);
        if n == 0 {
            return self.say(t(
                "Ese archivo no trae diodos ni transistores que se puedan usar",
                "That file has no usable diodes or transistors",
            ));
        }
        let kept = self.host.set(LIBRARY, &cs_core::real::imported());
        let s = if kept {
            t("piezas agregadas", "parts added")
        } else {
            t(
                "piezas agregadas solo por esta vez: el navegador no tiene espacio",
                "parts added for now only: the browser has no room",
            )
        };
        self.say(format!("{n} {s}"));
        // a circuit that was waiting for one of these parts can use it now
        let now = self.time;
        self.sim.edited(now)
    }
    pub fn forget_library(&mut self) {
        cs_core::real::forget();
        self.host.set(LIBRARY, "");
        let now = self.time;
        self.sim.edited(now);
        self.rev += 1
    }
    /// Turn the pasted SPICE model into a part and arm it.
    pub fn add_spice(&mut self) {
        match custom::from_spice(&self.spice, format!("u{:.0}", self.host.now_ms())) {
            Ok(c) => {
                custom::register(&c);
                let k = c.key.clone();
                self.doc.custom.push(c);
                self.spice.clear();
                self.spice_err.clear();
                self.commit();
                self.arm(&k)
            }
            Err(e) => {
                self.spice_err = e;
                self.rev += 1
            }
        }
    }
    /// Start an empty sheet. The circuit that was open is kept among the projects if it was edited.
    pub fn new_doc(&mut self) {
        self.keep_edited();
        self.load(Doc::default(), t("Sin nombre", "Untitled"), None);
        self.screen = Screen::Edit
    }
    pub fn set_name(&mut self, n: &str) {
        if !n.trim().is_empty() {
            self.proj.name = n.trim().into();
            self.save_now()
        }
    }
    pub fn remove_project(&mut self, id: &str) {
        self.list.retain(|q| q.id != id);
        self.host.cloud_delete(id);
        if self.proj.id == id {
            // still on the sheet: from here on it counts as unsaved work
            self.unsent = None;
            self.proj.edited = true;
            self.save_now()
        }
        self.save_list();
        self.rev += 1
    }
    /// Change the reference of a part. Fails when it is empty or taken.
    pub fn rename(&mut self, id: &str, to: &str) -> Result<(), &'static str> {
        let n: String = to.trim().chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
        if n.is_empty() || n == id {
            return Ok(());
        }
        if self.doc.comps.iter().any(|q| q.id != id && q.id.eq_ignore_ascii_case(&n)) {
            return Err(t("Ya hay otro componente con ese nombre", "Another part already has that name"));
        }
        for q in self.doc.scope.iter_mut().filter(|q| q.id == id) {
            q.id = n.clone()
        }
        if self.code_for.as_deref() == Some(id) {
            self.code_for = Some(n.clone())
        }
        if let Some(p) = self.part_mut(id) {
            p.id = n.clone()
        }
        self.sel = [n].into();
        self.commit();
        Ok(())
    }
    /// Show a signal of a part on the instruments, or take it away.
    pub fn watch(&mut self, id: &str, k: usize) {
        if self.doc.scope.iter().any(|q| q.id == id && q.k == k) {
            self.doc.scope.retain(|q| !(q.id == id && q.k == k))
        } else {
            self.doc.scope.push(Pin { id: id.into(), k });
            if self.narrow {
                self.say(t("Míralo en Medir", "See it in Measure"))
            } else {
                self.open.dock = true
            }
            if !matches!(self.inst.kind, Kind::Scope | Kind::Logic | Kind::Meter) {
                self.inst.set(Kind::Scope)
            }
        }
        self.save_now();
        self.rev += 1
    }
    pub fn colour_cables(&mut self, c: u8) {
        for w in self.doc.wires.iter_mut().filter(|w| self.wsel.contains(&w.id)) {
            w.c = c
        }
        self.commit()
    }
    pub fn tidy(&mut self, only_selected: bool) {
        self.doc = wires::tidy(&self.doc, if only_selected { Some(&self.wsel) } else { None });
        self.wsel.clear();
        self.commit()
    }
    /// Back to plain selecting. A second press also drops the selection.
    pub fn escape(&mut self) {
        if self.armed.is_none() && self.sticky.is_none() && self.tool == Tool::Select {
            self.clear_sel()
        }
        self.armed = None;
        self.sticky = None;
        self.carry = false;
        self.tool = Tool::Select;
        self.rev += 1
    }
    pub fn file_name(&self) -> String {
        let ok = |c: char| if c.is_alphanumeric() || c == '-' { c } else { '_' };
        let s: String = self.proj.name.chars().map(ok).collect();
        if s.is_empty() {
            "circuito".into()
        } else {
            s
        }
    }
}
