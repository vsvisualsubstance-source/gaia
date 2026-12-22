//! Dallo stato del motore (JSON) ai dati pronti per l'interfaccia: deck, canali, testi. Gira nel
//! thread del collegamento, niente tipi di Slint.

use crate::*;
use serde_json::Value;
use std::sync::Arc;

pub(crate) const WAVE_W: usize = 800;
pub(crate) const WAVE_H: usize = 40;
pub(crate) const LETTERS: [&str; 2] = ["A", "B"];
/// escursione del fader del tempo (come la Plancia, AU_RANGES)
pub(crate) const RANGES: [f64; 3] = [0.08, 0.16, 0.5];
/// zoom del dettaglio: secondi VERI visibili (come la Plancia, AU_ZOOMS)
pub(crate) const ZOOMS: [f64; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
pub(crate) const ZOOM_HOME: usize = 3;
pub(crate) const HEAD: [[u8; 3]; 2] = [[62, 166, 255], [255, 122, 62]];

pub(crate) fn deck_index(d: &str) -> usize {
    if d == "B" { 1 } else { 0 }
}

/// stato di un deck pronto per l'interfaccia (passa fra thread: niente tipi di Slint)
#[derive(Default)]
pub(crate) struct Deck {
    /// id della traccia caricata e BPM a tempo attuale (per la libreria: deck e BPM vicini)
    pub(crate) id: String,
    pub(crate) bpm_now: f64,
    pub(crate) loaded: bool,
    pub(crate) title: String,
    pub(crate) artist: String,
    pub(crate) bpm: String,
    pub(crate) time: String,
    pub(crate) remain: String,
    pub(crate) frac: f32,
    pub(crate) cue_frac: f32,
    pub(crate) playing: bool,
    pub(crate) sync: bool,
    pub(crate) master: bool,
    pub(crate) keylock: bool,
    pub(crate) snap: bool,
    pub(crate) tempo: f32,
    pub(crate) tempo_text: String,
    pub(crate) range: f64,
    pub(crate) trim_ms: f64,
    pub(crate) hot: Vec<bool>,
    pub(crate) hot_frac: Vec<f32>,
    pub(crate) ending: bool,
    pub(crate) grid_ok: bool,
    pub(crate) track_bpm: String,
    /// tonalita' ("8A · Am"), ruota Camelot sola (per l'altro deck), sicurezza bassa, volume e AUTO GAIN
    pub(crate) key_text: String,
    pub(crate) camelot: String,
    pub(crate) key_weak: bool,
    pub(crate) lufs_text: String,
    /// traccia cambiata: Some(None) = deck vuoto, Some(Some(..)) = forme d'onda e griglia nuove
    pub(crate) data: Option<Option<Arc<library::Loaded>>>,
    /// per il dettaglio che scorre: posizione e velocita' del motore, cue e hot cue in secondi
    pub(crate) pos: f64,
    pub(crate) rate: f64,
    pub(crate) cue: f64,
    pub(crate) hot_t: Vec<f64>,
    pub(crate) scrub: bool,
}

#[derive(Default)]
pub(crate) struct Strip {
    pub(crate) gain: f32,
    pub(crate) hi: f32,
    pub(crate) mid: f32,
    pub(crate) lo: f32,
    pub(crate) filter: f32,
    pub(crate) fader: f32,
    pub(crate) cue: bool,
    pub(crate) meter: f32,
}

#[derive(Default)]
pub(crate) struct View {
    pub(crate) decks: [Deck; 2],
    pub(crate) strips: [Strip; 2],
    pub(crate) xfader: f32,
    pub(crate) xf_curve: i32,
    pub(crate) autogain: bool,
    pub(crate) master: f32,
    pub(crate) cue_mix: f32,
    pub(crate) cue_level: f32,
    pub(crate) meter_l: f32,
    pub(crate) meter_r: f32,
    pub(crate) limiter: String,
    pub(crate) line: Option<(f32, bool, f32)>,
    /// copia del mix in rete: acceso, senza errori, livello
    pub(crate) net: Option<(bool, bool, f32)>,
    /// sorgente delle luci: rete scelta, rete in uso (viva), livello
    pub(crate) lights: Option<(bool, bool, f32)>,
    pub(crate) status: String,
}

pub(crate) fn mmss(s: f64) -> String {
    let s = s.max(0.0);
    format!("{}:{:02}.{}", (s / 60.0) as u64, (s % 60.0) as u64, ((s * 10.0) % 10.0) as u64)
}

/// traccia caricata su un deck: dati della cache (si rilegge solo quando cambia)
pub(crate) struct Cur {
    pub(crate) id: String,
    pub(crate) data: Arc<library::Loaded>,
}

pub(crate) fn deck_view(s: &Value, master: bool, cache: &std::path::Path, loaded: &mut Option<Cur>, seconds: &mut f64) -> Deck {
    let mut d = Deck { master, hot: vec![false; 8], hot_frac: vec![-1.0; 8], ..Default::default() };
    let id = s["track"].as_str().unwrap_or("");
    if loaded.as_ref().map(|l| l.id.as_str()) != Some(id) {
        // traccia cambiata (o griglia corretta): titolo, forme d'onda e griglia dalla cache
        *loaded = library::read(cache, id).map(|l| Cur { id: id.to_string(), data: Arc::new(l) });
        d.data = Some(loaded.as_ref().map(|c| c.data.clone()));
    }
    let pos = s["pos"].as_f64().unwrap_or(0.0);
    let rate = s["rate"].as_f64().unwrap_or(1.0);
    d.pos = pos;
    d.rate = rate;
    d.cue = s["cue"].as_f64().unwrap_or(0.0);
    d.hot_t = s["hot"].as_array().map(|h| h.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    d.playing = s["playing"].as_bool().unwrap_or(false);
    d.sync = s["sync"].as_bool().unwrap_or(false);
    d.keylock = s["keylock"].as_bool().unwrap_or(false);
    d.snap = s["snap"].as_bool().unwrap_or(true);
    d.scrub = s["scrub"].as_bool().unwrap_or(false);
    d.tempo = s["tempo"].as_f64().unwrap_or(0.0) as f32;
    d.range = s["range"].as_f64().unwrap_or(0.08);
    d.trim_ms = s["trim_ms"].as_f64().unwrap_or(0.0);
    d.tempo_text = format!("{:+.2} %", (rate - 1.0) * 100.0);
    *seconds = 0.0;
    if let Some(l) = loaded.as_ref().map(|c| &c.data) {
        let secs = l.track.seconds.max(0.001);
        *seconds = secs;
        d.loaded = true;
        d.id = l.track.id.clone();
        d.bpm_now = l.track.bpm * rate;
        d.title = l.track.title.clone();
        d.artist = l.track.artist.clone();
        d.grid_ok = l.grid_ok;
        d.bpm = if l.track.bpm > 0.0 { format!("{:.1}", l.track.bpm * rate) } else { "—".into() };
        d.track_bpm = if l.track.bpm > 0.0 { format!("{:.2}", l.track.bpm) } else { String::new() };
        d.camelot = l.track.camelot.clone();
        d.key_text = if l.track.camelot.is_empty() { String::new() } else { format!("{} · {}", l.track.camelot, l.track.key) };
        d.key_weak = !l.track.camelot.is_empty() && l.track.key_conf < 0.25;
        d.lufs_text = match (l.track.lufs, s["auto_db"].as_f64()) {
            (Some(v), Some(a)) => format!("{v:.1} LUFS · AUTO {}{:.1} dB", if a >= 0.0 { "+" } else { "−" }, a.abs()),
            (Some(v), None) => format!("{v:.1} LUFS"),
            _ => String::new(),
        };
        d.time = mmss(pos);
        // tempo che manca, alla velocita' attuale (come la Plancia)
        d.remain = format!("-{}", mmss((secs - pos) / rate.max(0.1)));
        d.ending = (secs - pos) / rate.max(0.1) < 30.0;
        d.frac = (pos / secs).clamp(0.0, 1.0) as f32;
        d.cue_frac = (d.cue / secs).clamp(0.0, 1.0) as f32;
        if let Some(h) = s["hot"].as_array() {
            for (i, x) in h.iter().take(8).enumerate() {
                if let Some(t) = x.as_f64() {
                    d.hot[i] = true;
                    d.hot_frac[i] = (t / secs).clamp(0.0, 1.0) as f32;
                }
            }
        }
    }
    d
}

pub(crate) fn strip_view(s: &Value) -> Strip {
    let f = |k: &str, d: f64| s[k].as_f64().unwrap_or(d) as f32;
    Strip { gain: f("gain", 1.0), hi: f("hi", 0.0), mid: f("mid", 0.0), lo: f("lo", 0.0), filter: f("filter", 0.0), fader: f("fader", 1.0), cue: s["cue"].as_bool().unwrap_or(false), meter: f("meter", 0.0) }
}

pub(crate) fn view_of(s: &Value, cache: &std::path::Path, loaded: &mut [Option<Cur>; 2], seconds: &mut [f64; 2]) -> View {
    let m = s["master"].as_str().unwrap_or("A");
    let mix = &s["mix"];
    let f = |v: &Value, d: f64| v.as_f64().unwrap_or(d) as f32;
    let out = s["outputs"].get(0);
    let status = match out {
        Some(o) => format!("Motore audio · {} · {:.0} kHz{}", o["device"].as_str().unwrap_or("?"), o["rate"].as_f64().unwrap_or(0.0) / 1000.0,
            if o["ok"].as_bool() == Some(false) { format!(" · {}", o["error"].as_str().unwrap_or("uscita in errore")) } else { String::new() }),
        None => "Motore audio collegato".into(),
    };
    let [la, lb] = loaded;
    let [sa, sb] = seconds;
    View {
        decks: [deck_view(&s["decks"]["A"], m == "A", cache, la, sa), deck_view(&s["decks"]["B"], m == "B", cache, lb, sb)],
        strips: [strip_view(&mix["A"]), strip_view(&mix["B"])],
        xfader: f(&mix["xfader"], 0.0),
        xf_curve: mix["xf_curve"].as_i64().unwrap_or(2) as i32,
        autogain: mix["autogain"].as_bool().unwrap_or(false),
        master: f(&mix["master"], 0.9),
        cue_mix: f(&mix["cue_mix"], 0.5),
        cue_level: f(&mix["cue_level"], 0.8),
        meter_l: f(&s["meters"]["master_l"], 0.0),
        meter_r: f(&s["meters"]["master_r"], 0.0),
        limiter: match s["meters"]["limiter_db"].as_f64() {
            Some(db) if db < -0.1 => format!("LIM {db:.1} dB"),
            _ => String::new(),
        },
        line: mix["line"].is_object().then(|| (f(&mix["line"]["fader"], 0.8), mix["line"]["on"].as_bool().unwrap_or(true), f(&mix["line"]["meter"], 0.0))),
        net: s["outputs"].as_array().and_then(|a| a.iter().find(|o| o["role"] == "network")).map(|o| (o["on"].as_bool().unwrap_or(false), o["ok"].as_bool() != Some(false), f(&o["level"], 0.0))),
        lights: s["inputs"].as_array().and_then(|a| a.iter().find(|o| o["role"] == "lights_in")).map(|o| (o["source"] == "net", o["using"] == "net", f(&o["level"], 0.0))),
        status,
    }
}
