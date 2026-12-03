//! Stato dell'app: cosa si sta mostrando (per rifare solo quello che cambia), scaletta delle scene e
//! la scelta della PROSSIMA, avvisi; e i motori dello show. Niente Slint: lo stato vive nel thread
//! dell'interfaccia (thread_local), le funzioni qui sotto lo prestano a chi ne ha bisogno.

use crate::engines::Engines;
use gaia_link::timeline::{self, Scene, Show};
use std::cell::RefCell;
use std::time::{Duration, Instant};

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::new());
    static ENGINES: RefCell<Option<Engines>> = const { RefCell::new(None) };
}

/// lo stato dell'app, in prestito
pub fn app<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| f(&mut a.borrow_mut()))
}

/// avviso in basso (sparisce dopo 6 s)
pub fn say(s: impl Into<String>) {
    app(|a| a.say(s));
}

pub fn set_engines(e: Engines) {
    ENGINES.with(|x| *x.borrow_mut() = Some(e));
}

/// i motori, in prestito (None prima dell'avvio)
pub fn engines<R>(f: impl FnOnce(&mut Engines) -> R) -> Option<R> {
    ENGINES.with(|x| x.borrow_mut().as_mut().map(f))
}

#[derive(Default)]
pub struct App {
    pub show: Show,
    // da cosa e' stata costruita la timeline mostrata
    pub built_rev: u64,
    pub built_len: f64,
    pub built_td: String,
    // avviso in basso, sparisce da solo
    note: String,
    note_at: Option<Instant>,
    // ultime cose mostrate
    pub shown_now: Vec<Option<usize>>,
    pub shown_cue: i64,
    pub shown_scene: String,
    // scene: quella preparata come PROSSIMA (indice di DMX Master), fade scelto qui (-1 = di DMX Master)
    pub scene_sel: Option<i64>,
    pub scene_fade: f64,
    pub scene_list: Vec<Scene>,
    pub scene_active: Option<i64>,
}

impl App {
    pub fn new() -> App {
        App { scene_fade: -1.0, ..Default::default() }
    }

    /// prossima scena: quella scelta a mano se e' ancora in scaletta, se no quella dopo l'attiva
    pub fn scene_next(&self) -> Option<usize> {
        self.scene_sel.and_then(|x| self.scene_list.iter().position(|s| s.index == x)).or_else(|| timeline::scene_next(&self.scene_list, self.scene_active))
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.note = s.into();
        self.note_at = Some(Instant::now());
    }

    /// l'avviso in corso (dopo 6 s si toglie)
    pub fn note(&mut self) -> &str {
        if self.note_at.is_some_and(|n| n.elapsed() > Duration::from_secs(6)) {
            self.note.clear();
            self.note_at = None;
        }
        &self.note
    }

    /// le righe della scaletta vanno rifatte
    pub fn scenes_dirty(&mut self) {
        self.shown_scene.clear();
    }
}
