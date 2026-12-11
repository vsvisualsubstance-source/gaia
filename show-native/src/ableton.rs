//! Ableton Link nell'app Show (11/12/2026): l'orologio dello show nella sessione Link della rete
//! (Ableton Live, Resolume, TouchDesigner, la Regia Standalone...), con la sincronia di start/stop.
//!
//! Un thread lega la sessione Link all'orologio dello show (gaia-audio --clock, via MQTT):
//! - start da un altro -> PLAY dell'orologio quando parte la sessione;
//! - stop da un altro -> PAUSA dell'orologio (lo show resta dov'e');
//! - l'orologio parte o si ferma da qualunque parte (Show, Plancia, TD) -> la sessione fa lo stesso;
//! - PLAY dell'app Show con altri collegati -> la sessione parte e l'orologio con lei al prossimo
//!   inizio di battuta (quanto 4); da soli subito;
//! - BPM dello show -> tempo della sessione, quando cambia (lo show e' scritto in secondi: il suo
//!   tempo non si stira su quello degli altri).
//!
//! Acceso o spento resta in %LOCALAPPDATA%\GaiaShow\show-app.json. Licenza: Ableton Link e'
//! GPL-2.0+ (o licenza Ableton, da chiedere prima di distribuire fuori casa).

use gaia_link::link::Link;
use rusty_link::{AblLink, SessionState};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const QUANTUM: f64 = 4.0;

/// Link dell'app (main lo avvia): lo usano i tasti e l'aggiornamento dello schermo
pub static ABL: std::sync::OnceLock<Abl> = std::sync::OnceLock::new();

/// cosa mostra l'interfaccia
#[derive(Clone, Default)]
pub struct View {
    pub on: bool,
    pub peers: u64,
    pub bpm: f64,
    pub beat: f64,
    pub wait: bool,
}

pub struct Abl {
    on: Arc<AtomicBool>,
    play_req: Arc<AtomicBool>,
    view: Arc<Mutex<View>>,
}

fn prefs_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| std::path::Path::new(&d).join("GaiaShow").join("show-app.json"))
}

fn prefs() -> Value {
    prefs_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}))
}

fn save_on(on: bool) {
    let Some(p) = prefs_path() else { return };
    let mut v = prefs();
    v["link"] = json!(on);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, v.to_string());
}

impl Abl {
    pub fn start(link: Arc<Link>) -> Abl {
        let on = Arc::new(AtomicBool::new(prefs()["link"].as_bool() == Some(true)));
        let play_req = Arc::new(AtomicBool::new(false));
        let view = Arc::new(Mutex::new(View::default()));
        let (o, p, v) = (on.clone(), play_req.clone(), view.clone());
        let _ = std::thread::Builder::new().name("ableton link".into()).spawn(move || run(&link, &o, &p, &v));
        Abl { on, play_req, view }
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    pub fn toggle(&self) {
        let on = !self.is_on();
        self.on.store(on, Ordering::Relaxed);
        save_on(on);
    }

    /// PLAY / PAUSA dell'app Show con Link acceso (il thread decide: subito o a inizio battuta)
    pub fn play_toggle(&self) {
        self.play_req.store(true, Ordering::Relaxed);
    }

    pub fn view(&self) -> View {
        self.view.lock().map(|v| v.clone()).unwrap_or_default()
    }
}

struct St {
    link: AblLink,
    ss: SessionState,
    /// ultimo stato visto della sessione e dell'orologio (per capire chi ha cambiato)
    last_s: bool,
    last_c: bool,
    /// partenza dell'orologio in attesa: all'ora Link indicata (micro secondi)
    pending: Option<i64>,
    /// ultimo BPM dello show dato alla sessione
    bpm_sent: f64,
}

/// orologio dello show: (vivo, suona, bpm)
fn clock(l: &Link) -> (bool, bool, f64) {
    let sh = l.sh.lock().unwrap_or_else(|e| e.into_inner());
    match sh.clock.as_ref() {
        Some(c) if c.fresh() => (true, c.playing(), c.f("bpm")),
        _ => (false, false, 0.0),
    }
}

fn run(l: &Link, on: &AtomicBool, play_req: &AtomicBool, view: &Mutex<View>) {
    let mut st: Option<St> = None;
    loop {
        if !on.load(Ordering::Relaxed) {
            if let Some(s) = st.take() {
                s.link.enable(false);
            }
            play_req.store(false, Ordering::Relaxed);
            if let Ok(mut v) = view.lock() {
                *v = View::default();
            }
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let (alive, c_play, bpm) = clock(l);
        let s = st.get_or_insert_with(|| {
            let link = AblLink::new(if bpm > 0.0 { bpm.clamp(20.0, 999.0) } else { 120.0 });
            link.enable_start_stop_sync(true);
            link.enable(true);
            let mut ss = SessionState::new();
            link.capture_app_session_state(&mut ss);
            let last_s = ss.is_playing();
            St { link, ss, last_s, last_c: c_play, pending: None, bpm_sent: bpm }
        });
        step(l, s, alive, c_play, bpm, play_req.swap(false, Ordering::Relaxed));
        let now = s.link.clock_micros();
        s.link.capture_app_session_state(&mut s.ss);
        if let Ok(mut v) = view.lock() {
            *v = View { on: true, peers: s.link.num_peers(), bpm: s.ss.tempo(), beat: s.ss.beat_at_time(now, QUANTUM), wait: s.pending.is_some() };
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn cmd(l: &Link, action: &str) {
    let _ = l.clock_cmd(action, None);
}

fn step(l: &Link, s: &mut St, alive: bool, c_play: bool, bpm: f64, play_req: bool) {
    let now = s.link.clock_micros();
    s.link.capture_app_session_state(&mut s.ss);
    // quello che la sessione fa adesso (aggiornato anche dai nostri cambi qui sotto, se no il
    // nostro start sembrerebbe venire dagli altri e annullerebbe l'attesa della battuta)
    let mut s_play = s.ss.is_playing();

    // tempo: il BPM dello show quando cambia
    if bpm > 0.0 && (bpm - s.bpm_sent).abs() > 0.01 {
        s.bpm_sent = bpm;
        s.ss.set_tempo(bpm.clamp(20.0, 999.0), now);
        s.link.commit_app_session_state(&s.ss);
    }

    // PLAY / PAUSA dell'app Show
    if play_req {
        if s.pending.is_some() {
            // durante l'attesa della battuta: annulla
            s.pending = None;
            if s_play {
                s.ss.set_is_playing(false, now);
                s.link.commit_app_session_state(&s.ss);
                s.last_s = false;
                s_play = false;
            }
        } else if c_play {
            cmd(l, "pause");
        } else if s.link.num_peers() == 0 {
            cmd(l, "play");
        } else if s_play {
            // la sessione suona gia': si entra al prossimo inizio di battuta
            let b = s.ss.beat_at_time(now, QUANTUM);
            s.pending = Some(s.ss.time_at_beat((b / QUANTUM).floor() * QUANTUM + QUANTUM, QUANTUM));
        } else {
            s.ss.set_is_playing_and_request_beat_at_time(true, now, 0.0, QUANTUM);
            s.link.commit_app_session_state(&s.ss);
            s.last_s = true;
            s_play = true;
            s.pending = Some(s.ss.time_at_beat(0.0, QUANTUM).max(now));
        }
    }

    // la sessione cambiata dagli altri
    if s_play != s.last_s {
        s.last_s = s_play;
        if s_play {
            s.pending = Some(s.ss.time_for_is_playing().max(now));
        } else {
            s.pending = None;
            if c_play {
                cmd(l, "pause");
            }
        }
    }

    // l'orologio cambiato (Show, Plancia, TD, o il nostro comando che torna): la sessione segue
    if alive && c_play != s.last_c {
        s.last_c = c_play;
        if c_play {
            s.pending = None;
        }
        if c_play != s.last_s {
            s.ss.set_is_playing(c_play, now);
            s.link.commit_app_session_state(&s.ss);
            s.last_s = c_play;
        }
    }

    // partenza in attesa
    if let Some(at) = s.pending {
        if now >= at {
            s.pending = None;
            if !c_play {
                cmd(l, "play");
            }
        }
    }
}
