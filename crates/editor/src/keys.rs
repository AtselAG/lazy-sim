//! Keyboard shortcuts. To add one: a variant in `Act`, a row in `ACTS` and what it does in `App::run`.
//! A shortcut is written as `Ctrl+Shift+Z`; the ones the person changes are kept in `Prefs::keys`.
use crate::{
    debug::Move,
    state::{App, Screen, Section, Tool, Under},
};
use cs_core::util::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    Duplicate,
    All,
    Delete,
    Rotate,
    Flip,
    Save,
    Wire,
    Area,
    Pan,
    Play,
    Restart,
    Fit,
    In,
    Out,
    Find,
    Micros,
    Scope,
    Code,
    Sheet,
    Real,
    Examples,
    Keys,
    Debug,
    Step(Move),
    Put(&'static str),
}
use Act::*;

pub struct Row {
    pub act: Act,
    /// Name in the saved preferences. Never change it.
    pub id: &'static str,
    pub name: (&'static str, &'static str),
    pub keys: &'static [&'static str],
}
type Group = ((&'static str, &'static str), &'static [Row]);
const fn r(
    act: Act,
    id: &'static str,
    es: &'static str,
    en: &'static str,
    keys: &'static [&'static str],
) -> Row {
    Row { act, id, name: (es, en), keys }
}
pub const ACTS: &[Group] = &[
    (
        ("Editar", "Edit"),
        &[
            r(Undo, "undo", "Deshacer", "Undo", &["Ctrl+Z"]),
            r(Redo, "redo", "Rehacer", "Redo", &["Ctrl+Y", "Ctrl+Shift+Z"]),
            r(Copy, "copy", "Copiar", "Copy", &["Ctrl+C"]),
            r(Cut, "cut", "Cortar", "Cut", &["Ctrl+X"]),
            r(Paste, "paste", "Pegar", "Paste", &["Ctrl+V"]),
            r(Duplicate, "duplicate", "Duplicar", "Duplicate", &["Ctrl+D"]),
            r(All, "all", "Seleccionar todo", "Select all", &["Ctrl+A"]),
            r(Delete, "delete", "Borrar", "Delete", &["Delete", "Backspace"]),
            r(Rotate, "rotate", "Girar", "Rotate", &["R"]),
            r(Flip, "flip", "Voltear", "Flip", &["F"]),
            r(Save, "save", "Guardar en tus proyectos", "Save in your projects", &["Ctrl+S"]),
        ],
    ),
    (
        ("Herramientas", "Tools"),
        &[
            r(Wire, "wire", "Cable", "Wire", &["W"]),
            r(Area, "area", "Seleccionar por área", "Select an area", &["A"]),
            r(Pan, "pan", "Mover la hoja", "Move the sheet", &["H"]),
        ],
    ),
    (
        ("Simulación y vista", "Simulation and view"),
        &[
            r(Play, "play", "Pausar o seguir", "Pause or run", &["P"]),
            r(Restart, "restart", "Volver al inicio", "Back to the start", &["Shift+P"]),
            r(Fit, "fit", "Ver todo", "Fit", &["0"]),
            r(In, "in", "Acercar", "Zoom in", &["+", "="]),
            r(Out, "out", "Alejar", "Zoom out", &["-"]),
        ],
    ),
    (
        ("Ventanas", "Windows"),
        &[
            r(Find, "find", "Buscar componente", "Find a part", &["/"]),
            r(Micros, "micros", "Microcontroladores", "Microcontrollers", &["M"]),
            r(Scope, "scope", "Instrumentos", "Instruments", &["I"]),
            r(Code, "code", "Programa del micro seleccionado", "Program of the selected chip", &["C"]),
            r(Sheet, "sheet", "Opciones de la hoja", "Sheet options", &["O"]),
            r(Real, "real", "Simulación real", "Real parts", &[]),
            r(Examples, "examples", "Ejemplos", "Examples", &["E"]),
            r(Keys, "keys", "Atajos de teclado", "Keyboard shortcuts", &["?"]),
        ],
    ),
    (
        ("Programa paso a paso", "Program step by step"),
        &[
            r(Debug, "debug", "Entrar o salir del paso a paso", "Start or leave step by step", &["F9"]),
            r(Step(Move::Over), "over", "Siguiente línea", "Next line", &["F10"]),
            r(Step(Move::Into), "into", "Entrar a la función", "Into the function", &["F7"]),
            r(Step(Move::Out), "out-of", "Salir de la función", "Out of the function", &["Shift+F7"]),
            r(Step(Move::Back), "back", "Línea anterior", "Previous line", &["Shift+F10"]),
            r(Step(Move::Mark), "to-mark", "Hasta la siguiente marca", "To the next mark", &["F8"]),
        ],
    ),
    (
        ("Poner una pieza", "Place a part"),
        &[
            r(Put("resistor"), "put-r", "Resistencia", "Resistor", &["1"]),
            r(Put("capacitor"), "put-c", "Capacitor", "Capacitor", &["2"]),
            r(Put("inductor"), "put-l", "Inductor", "Inductor", &["3"]),
            r(Put("led"), "put-led", "LED", "LED", &["4"]),
            r(Put("vdc"), "put-v", "Fuente DC", "DC source", &["5"]),
            r(Put("ground"), "put-gnd", "Tierra", "Ground", &["G"]),
            r(Put("rail"), "put-vcc", "Riel de voltaje", "Supply rail", &["V"]),
            r(Put("label"), "put-label", "Etiqueta de nodo", "Net label", &["N"]),
        ],
    ),
];
fn rows() -> impl Iterator<Item = &'static Row> {
    ACTS.iter().flat_map(|g| g.1)
}
fn row(id: &str) -> Option<&'static Row> {
    rows().find(|r| r.id == id)
}

/// The shortcut a key press spells. `key` is what the browser calls it.
pub fn combo(ctrl: bool, alt: bool, shift: bool, key: &str) -> String {
    let one = key.chars().count() == 1;
    let letter = one && key.chars().all(char::is_alphabetic);
    let mut s = String::new();
    if ctrl {
        s += "Ctrl+"
    }
    if alt {
        s += "Alt+"
    }
    // a symbol already says whether it needed Shift
    if shift && (letter || !one) {
        s += "Shift+"
    }
    s + &match key {
        " " => "Space".into(),
        _ if one => key.to_uppercase(),
        _ => key.to_string(),
    }
}
/// How to show it: `Ctrl Z`, `Supr`.
pub fn shown(c: &str) -> String {
    let (mut head, mut key) = (vec![], c);
    while let Some((m, rest)) = key.split_once('+').filter(|x| !x.0.is_empty() && !x.1.is_empty()) {
        head.push(m);
        key = rest
    }
    let key = match key {
        "Delete" => t("Supr", "Del"),
        "Backspace" => t("Retroceso", "Backspace"),
        "Space" => t("Espacio", "Space"),
        "Insert" => t("Ins", "Ins"),
        "PageUp" => t("RePág", "PageUp"),
        "PageDown" => t("AvPág", "PageDown"),
        "Home" => t("Inicio", "Home"),
        "End" => t("Fin", "End"),
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "-" => "−",
        k => k,
    };
    head.push(key);
    head.join(" ")
}
/// Keys that stay as they are: the sheet needs them, or the browser never hands them over.
pub fn taken(c: &str) -> bool {
    let key = c.rsplit('+').next().unwrap_or("");
    matches!(
        key,
        "Escape" | "Enter" | "Tab" | "Space" | "Shift" | "Control" | "Alt" | "Meta" | "AltGraph" | "Dead"
    ) || matches!(key, "CapsLock" | "Unidentified" | "Process" | "ContextMenu" | "F5" | "F11" | "F12")
        || key.starts_with("Arrow")
        || matches!(
            c,
            "Ctrl+W" | "Ctrl+T" | "Ctrl+N" | "Ctrl+Shift+T" | "Ctrl+Shift+N" | "Ctrl+Shift+W" | "Ctrl+Q"
        )
        || matches!(c, "Ctrl+R" | "Ctrl+L" | "Alt+F4")
}

impl App {
    /// Shortcuts of an action, the person's own if they changed them.
    pub fn keys_of(&self, id: &str) -> Vec<String> {
        match self.prefs.keys.get(id) {
            Some(k) => k.clone(),
            None => row(id).map_or(vec![], |r| r.keys.iter().map(|k| k.to_string()).collect()),
        }
    }
    pub fn act_for(&self, combo: &str) -> Option<Act> {
        rows().find(|r| self.keys_of(r.id).iter().any(|k| k == combo)).map(|r| r.act)
    }
    /// Name of a button with its shortcut: `Cable (W)`.
    pub fn tip(&self, name: &str, id: &str) -> String {
        match self.keys_of(id).first() {
            Some(k) => format!("{name} ({})", shown(k)),
            None => name.into(),
        }
    }
    /// Give an action this shortcut, taking it from whoever had it. Tells who that was.
    pub fn bind(&mut self, id: &str, combo: &str) -> Option<(&'static str, &'static str)> {
        let old = rows().find(|r| r.id != id && self.keys_of(r.id).iter().any(|k| k == combo));
        if let Some(o) = old {
            let left = self.keys_of(o.id).into_iter().filter(|k| k != combo).collect();
            self.set_keys(o.id, left)
        }
        self.set_keys(id, vec![combo.into()]);
        self.save_prefs();
        old.map(|o| o.name)
    }
    /// Leave an action without a shortcut.
    pub fn unbind(&mut self, id: &str) {
        self.set_keys(id, vec![]);
        self.save_prefs()
    }
    fn set_keys(&mut self, id: &str, k: Vec<String>) {
        if row(id).map_or(false, |r| k.iter().map(String::as_str).eq(r.keys.iter().copied())) {
            self.prefs.keys.remove(id);
        } else {
            self.prefs.keys.insert(id.into(), k);
        }
    }
    pub fn reset_keys(&mut self) {
        self.prefs.keys.clear();
        self.save_prefs()
    }
    /// Do what a shortcut asks. Moving the keyboard to the search box is left to the page.
    pub fn run(&mut self, a: Act) {
        match a {
            Undo => self.undo(-1),
            Redo => self.undo(1),
            Copy => self.copy(),
            Cut => {
                self.copy();
                self.delete()
            }
            Paste => self.paste(),
            Duplicate => self.duplicate(),
            All => self.select_all(),
            Delete => self.delete(),
            Rotate => self.turn(false),
            Flip => self.turn(true),
            Save => self.keep(),
            Wire => self.pick(Tool::Wire),
            Area => self.pick(Tool::Box),
            Pan => self.pick(Tool::Pan),
            Play => self.sim.playing = !self.sim.playing,
            Restart => self.restart(),
            Fit => self.fit = true,
            In => self.zoom(1.25),
            Out => self.zoom(0.8),
            Find => {
                self.open.parts.get_or_insert_with(|| "sources".into());
            }
            Micros => {
                let on = self.open.parts.as_deref() == Some("micros");
                self.open.parts = (!on).then(|| "micros".into())
            }
            Scope => self.open.dock = !self.open.dock,
            Code => self.show_code(),
            Sheet => {
                self.clear_sel();
                self.open.sheet = !self.open.sheet
            }
            Real => self.screen = Screen::Menu(Section::Real),
            Examples => self.screen = Screen::Menu(Section::Examples),
            Debug => self.walk(),
            Step(m) => self.step(m),
            Keys => self.screen = Screen::Menu(Section::Keys),
            Put(ty) => self.arm(ty),
        }
    }
    /// Step by step in the open program, or in the one that would open.
    pub fn walk(&mut self) {
        if self.code_for.is_none() {
            self.show_code()
        }
        let Some(id) = self.code_for.clone() else { return };
        self.debug(&id);
        self.prefs.under = if self.debug.is_some() { Under::Steps } else { Under::Nothing };
        self.save_prefs()
    }
    /// Open the program of the selected chip, or of the only one there is; close it if it was open.
    pub fn show_code(&mut self) {
        let chip = |p: &&cs_core::doc::Part| cs_core::parts::get(&p.ty).map_or(false, |d| d.chip.is_some());
        let all: Vec<String> = self.doc.comps.iter().filter(chip).map(|p| p.id.clone()).collect();
        let one = self.one().map(|p| p.id.clone()).filter(|p| all.contains(p));
        let want = one.or_else(|| if all.len() == 1 { all.first().cloned() } else { None });
        match want {
            Some(w) if self.code_for.as_ref() != Some(&w) => self.code_for = Some(w),
            Some(_) => self.code_for = None,
            None if self.code_for.is_some() => self.code_for = None,
            None => self.say(cs_core::util::t("Selecciona un microcontrolador", "Select a microcontroller")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spelling() {
        assert_eq!(combo(true, false, true, "z"), "Ctrl+Shift+Z");
        assert_eq!(combo(false, false, true, "?"), "?");
        assert_eq!(combo(false, false, true, "P"), "Shift+P");
        assert_eq!(shown("Ctrl+Shift+Z"), "Ctrl Shift Z");
        assert_eq!(shown("+"), "+");
        assert_eq!(shown("Ctrl++"), "Ctrl +");
        assert_eq!(shown("Delete"), "Supr");
        assert!(taken("Ctrl+W") && taken("Escape") && !taken("W"))
    }
    #[test]
    fn no_shortcut_is_used_twice() {
        let mut all: Vec<&str> = rows().flat_map(|r| r.keys).copied().collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
        assert!(all.iter().all(|k| !taken(k)));
        for r in rows() {
            if let Put(ty) = r.act {
                assert!(cs_core::parts::get(ty).is_some(), "{ty}")
            }
        }
    }
}
