//! Ableton Link per la timeline della Regia Standalone (11/12/2026).
//!
//! Con Link acceso il motore entra nella sessione Link della rete (Ableton Live, Resolume,
//! TouchDesigner...) con la sincronia di start/stop:
//! - start da un altro (Live preme play) -> la timeline parte quando parte la sessione;
//! - stop da un altro -> la timeline va in pausa (resta dov'e', l'immagine non salta);
//! - PLAY della timeline (dalla Regia) -> parte la sessione: da soli subito, con altri al
//!   prossimo inizio di battuta (quanto 4); PAUSA e STOP della timeline fermano la sessione.
//! Le fermate interne (GO della scaletta, panico) non fermano gli altri.
//! Il tempo (BPM), la battuta e la fase vanno nello stato `vtl.link` per i controlli futuri.
//!
//! Comando: `link {on}`. Stato: `vtl.link {on, peers, bpm, beat, phase, playing, wait}`.
//! Licenza: Ableton Link e' GPL-2.0+ (o licenza Ableton da chiedere prima di distribuire).

use super::*;
use rusty_link::{AblLink, SessionState};

/// battute da 4: la partenza con altri si allinea al prossimo inizio di battuta
const QUANTUM: f64 = 4.0;

pub struct LinkSt {
    link: AblLink,
    ss: SessionState,
    /// la sessione suonava al passo prima (per vedere i cambi fatti dagli altri)
    was_playing: bool,
    /// partenza della timeline in attesa: all'ora Link indicata (micro secondi)
    pending: Option<i64>,
}

impl LinkSt {
    fn new(bpm: f64) -> Self {
        let link = AblLink::new(bpm.clamp(20.0, 999.0));
        link.enable_start_stop_sync(true);
        link.enable(true);
        let mut ss = SessionState::new();
        link.capture_app_session_state(&mut ss);
        let was_playing = ss.is_playing();
        Self { link, ss, was_playing, pending: None }
    }
}

impl Drop for LinkSt {
    fn drop(&mut self) {
        self.link.enable(false);
    }
}

impl Engine {
    pub(super) fn link_cmd(&mut self, v: &Value) {
        let on = v["on"].as_bool().unwrap_or(self.link.is_none());
        if on && self.link.is_none() {
            self.link = Some(LinkSt::new(v["bpm"].as_f64().unwrap_or(120.0)));
        } else if !on {
            self.link = None;
        }
        self.dirty = true;
    }

    pub(super) fn link_on(&self) -> bool {
        self.link.is_some()
    }

    /// la timeline aspetta l'inizio di battuta per partire
    pub(super) fn link_waiting(&self) -> bool {
        self.link.as_ref().is_some_and(|l| l.pending.is_some())
    }

    /// PLAY della timeline dalla Regia con Link acceso: chiede la partenza alla sessione.
    /// Torna true se la partenza e' rimandata (si aspetta l'inizio di battuta).
    pub(super) fn link_request_start(&mut self) -> bool {
        let Some(lk) = self.link.as_mut() else { return false };
        let now = lk.link.clock_micros();
        lk.link.capture_app_session_state(&mut lk.ss);
        let at = if lk.ss.is_playing() {
            // la sessione suona gia': si entra al prossimo inizio di battuta
            let b = lk.ss.beat_at_time(now, QUANTUM);
            lk.ss.time_at_beat((b / QUANTUM).floor() * QUANTUM + QUANTUM, QUANTUM)
        } else {
            // si fa partire la sessione: battuta 0 adesso (da soli) o al prossimo inizio di
            // battuta della sessione (con altri, ci pensa Link)
            lk.ss.set_is_playing_and_request_beat_at_time(true, now, 0.0, QUANTUM);
            lk.link.commit_app_session_state(&lk.ss);
            lk.was_playing = true;
            lk.ss.time_at_beat(0.0, QUANTUM)
        };
        if at <= now + 2_000 {
            lk.pending = None;
            return false;
        }
        lk.pending = Some(at);
        true
    }

    /// pausa o stop della timeline dalla Regia: si ferma anche la sessione
    pub(super) fn link_request_stop(&mut self) {
        let Some(lk) = self.link.as_mut() else { return };
        lk.pending = None;
        let now = lk.link.clock_micros();
        lk.link.capture_app_session_state(&mut lk.ss);
        if lk.ss.is_playing() {
            lk.ss.set_is_playing(false, now);
            lk.link.commit_app_session_state(&lk.ss);
        }
        lk.was_playing = false;
    }

    /// ogni passo: start/stop arrivati dagli altri, partenza in attesa
    pub(super) fn link_tick(&mut self) {
        let Some(lk) = self.link.as_mut() else { return };
        let now = lk.link.clock_micros();
        lk.link.capture_app_session_state(&mut lk.ss);
        let playing = lk.ss.is_playing();
        let mut go: Option<bool> = None;
        if playing != lk.was_playing {
            lk.was_playing = playing;
            if playing {
                // start da un altro: si parte quando parte la sessione
                lk.pending = Some(lk.ss.time_for_is_playing().max(now));
            } else {
                lk.pending = None;
                go = Some(false);
            }
        }
        if let Some(at) = lk.pending {
            if now >= at {
                lk.pending = None;
                go = Some(true);
            }
        }
        match go {
            Some(true) if !self.vtl.playing => { let _ = self.vtl_cmd("vtl.play", &json!({ "on": true, "link": true })); }
            Some(false) if self.vtl.playing => { let _ = self.vtl_cmd("vtl.play", &json!({ "on": false, "link": true })); }
            _ => {}
        }
    }

    pub(super) fn link_state(&self) -> Value {
        let Some(lk) = self.link.as_ref() else { return json!({ "on": false }) };
        let now = lk.link.clock_micros();
        let mut ss = SessionState::new();
        lk.link.capture_app_session_state(&mut ss);
        let r = |x: f64, k: f64| (x * k).round() / k;
        json!({
            "on": true,
            "peers": lk.link.num_peers(),
            "bpm": r(ss.tempo(), 10.0),
            "beat": r(ss.beat_at_time(now, QUANTUM), 100.0),
            "phase": r(ss.phase_at_time(now, QUANTUM), 100.0),
            "playing": ss.is_playing(),
            "wait": lk.pending.is_some(),
        })
    }
}
