//! The link between the editor and the interface.
//!
//! There is one [`App`]. Panels read it with [`Cx::see`], which makes them follow every change, or with
//! [`Cx::live`], which also follows the running simulation about 15 times a second. They change it with
//! [`Cx::act`]. Inside those closures use only the `App` they give: asking [`Cx`] again would find it taken.
use crate::{
    browser::{self, Browser},
    theme::{self, Theme},
};
use cs_core::util::{lang, set_lang, Lang};
use cs_editor::App;
use leptos::prelude::*;
use std::{cell::Cell, collections::HashMap, rc::Rc};

/// What only the interface needs to remember.
#[derive(Default)]
pub struct Extra {
    /// Position of the moving current on each path, and the angle of each motor.
    pub phase: HashMap<String, f32>,
    /// Fingers on the sheet.
    pub touches: HashMap<i32, (f32, f32)>,
    /// A part pressed in the panel: type, where, and whether it is already being dragged.
    pub grab: Option<(String, (f64, f64), bool)>,
    /// Space is held down: dragging moves the sheet.
    pub space: bool,
    /// Keys held down that work a button of the circuit.
    pub keys: Vec<String>,
}

#[derive(Clone, Copy)]
pub struct Cx {
    app: StoredValue<App, LocalStorage>,
    pub extra: StoredValue<Extra, LocalStorage>,
    dirty: StoredValue<Rc<Cell<bool>>, LocalStorage>,
    /// Grows with every change of the circuit or the panels.
    pub rev: RwSignal<u64>,
    /// Grows while the simulation plays.
    pub tick: RwSignal<u64>,
    /// Grows on every screen refresh while the simulation plays, so the chart moves with the sheet.
    pub beat: RwSignal<u64>,
    pub theme: RwSignal<Theme>,
    /// The whole interface is rebuilt when it changes.
    pub lang: RwSignal<Lang>,
}

/// Tell the browser which language the page is in: for screen readers, hyphens and its own translator.
fn name_page(l: Lang) {
    if let Some(e) = document().document_element() {
        let _ = e.set_attribute("lang", l.code());
    }
}

impl Cx {
    pub fn new() -> Cx {
        let app = App::new(Rc::new(Browser), browser::touch(), &browser::hash());
        let (th, lang) = (theme::find(&app.prefs.theme), lang());
        name_page(lang);
        Cx {
            app: StoredValue::new_local(app),
            extra: StoredValue::new_local(Extra::default()),
            dirty: StoredValue::new_local(Rc::new(Cell::new(true))),
            rev: RwSignal::new(0),
            tick: RwSignal::new(0),
            beat: RwSignal::new(0),
            theme: RwSignal::new(th),
            lang: RwSignal::new(lang),
        }
    }
    /// Read without following changes.
    pub fn peek<T>(&self, f: impl FnOnce(&App) -> T) -> T {
        self.app.with_value(f)
    }
    pub fn see<T>(&self, f: impl FnOnce(&App) -> T) -> T {
        self.rev.track();
        self.app.with_value(f)
    }
    pub fn live<T>(&self, f: impl FnOnce(&App) -> T) -> T {
        self.rev.track();
        self.tick.track();
        self.app.with_value(f)
    }
    pub fn act<T>(&self, f: impl FnOnce(&mut App) -> T) -> T {
        let mut out = None;
        self.app.update_value(|a| out = Some(f(a)));
        self.repaint();
        self.rev.update(|r| *r += 1);
        out.unwrap()
    }
    /// Change something the panels don't show, such as the view. Panels follow only if the editor says so.
    pub fn quiet<T>(&self, f: impl FnOnce(&mut App) -> T) -> T {
        let mut out = None;
        let mut told = false;
        self.app.update_value(|a| {
            let before = a.rev;
            out = Some(f(a));
            told = a.rev != before
        });
        self.repaint();
        if told {
            self.rev.update(|r| *r += 1)
        }
        out.unwrap()
    }
    /// One step of the frame loop. Unlike [`Cx::quiet`] it repaints only when the editor changed.
    pub fn quiet_frame(&self, f: impl FnOnce(&mut App)) {
        let mut told = false;
        self.app.update_value(|a| {
            let before = a.rev;
            f(a);
            told = a.rev != before
        });
        if told {
            self.repaint();
            self.rev.update(|r| *r += 1)
        }
    }
    pub fn repaint(&self) {
        self.dirty.with_value(|d| d.set(true))
    }
    pub fn take_dirty(&self) -> bool {
        self.dirty.with_value(|d| d.replace(false))
    }
    pub fn set_theme(&self, id: &str) {
        self.theme.set(theme::find(id));
        self.act(|a| {
            a.prefs.theme = id.into();
            a.save_prefs()
        })
    }
    pub fn set_lang(&self, l: Lang) {
        set_lang(l);
        self.act(|a| {
            a.prefs.lang = l.code().into();
            a.save_prefs();
            // messages from the last run are in the other language
            let now = a.time;
            a.sim.edited(now)
        });
        name_page(l);
        self.lang.set(l)
    }
}
