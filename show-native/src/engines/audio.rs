//! Traccia AUDIO eseguita dall'app Show (3/12/2026, fase 2). Stessi calcoli di
//! plancia/audio-timeline.js: le cue (brano, playlist, stop) diventano segmenti sui deck A e B,
//! 29/12: con `bpm` nel documento i brani vanno ai BPM dello show e con `mix` i passaggi seguono le
//! curve di fader e manopole (plancia/song-mix.js); stessi numeri nei test delle due versioni.
//! A ogni passo (10 al secondo) si confronta cosa dovrebbe suonare adesso con lo stato del motore
//! gaia-audio (ws 8790, `audio_state`) e si corregge: carica, riposiziona, play/pausa, fader, tempo
//! naturale, crossfader al centro. Durate e playlist dalla cache dell'analisi (audio-engine/cache),
//! solo per i brani che lo show usa. Il bridge, finche' l'app Show ha il permesso per
//! `audioTimeline`, non manda niente al motore.

use gaia_link::link::Link;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime};

const DECKS: [&str; 2] = ["A", "B"];
const PRELOAD_S: f64 = 30.0;
const SEEK_TOL_S: f64 = 0.3;
/// 29/12: il brano che entra (ancora muto) si mette sul battito di quello che esce
const MIX_TOL_S: f64 = 0.012;
const LOAD_WAIT_MS: f64 = 4000.0;
const MAX_FADE: f64 = 128.0;
/// quanto si puo' accelerare o rallentare un brano per i BPM dello show
const RITMO_MAX: f64 = 0.25;
/// corse del fader del tempo nel motore
const RANGE: [f64; 3] = [0.08, 0.16, 0.5];
/// manopole: [nel motore, nello stile]
const EQ: [(&str, &str); 4] = [("hi", "hi"), ("mid", "mid"), ("lo", "lo"), ("filter", "fi")];
const EQ_TOL: f64 = 0.005;
const MANO_TOL: f64 = 0.03;
const MANO_MS: f64 = 1000.0;
const PRESA_MS: f64 = 1500.0;

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).filter(|x| x.is_finite())
}

/// velocita' di un brano ai BPM dello show, anche a meta' o doppio; None = niente griglia o troppo lontano
fn ritmo(show: f64, bpm: f64) -> Option<f64> {
    if !(show > 0.0 && bpm > 0.0) {
        return None;
    }
    let mut r = f64::INFINITY;
    for m in [1.0, 0.5, 2.0] {
        let x = show / (bpm * m);
        if (x - 1.0).abs() < (r - 1.0).abs() - 1e-9 {
            r = x;
        }
    }
    ((r - 1.0).abs() <= RITMO_MAX + 1e-9).then_some(r)
}

/// curve di un canale nel passaggio: fader e le quattro manopole nell'ordine di EQ
#[derive(Clone, Debug, PartialEq)]
pub struct Lato {
    f: Vec<f64>,
    eq: [Vec<f64>; 4],
}
#[derive(Clone, Debug, PartialEq)]
pub struct Stile {
    entra: Lato,
    esce: Lato,
}
fn stile(v: &Value) -> Option<Arc<Stile>> {
    let curva = |c: &Value| -> Option<Vec<f64>> { c.as_array().filter(|a| a.len() > 1)?.iter().map(|x| x.as_f64().filter(|x| x.is_finite())).collect() };
    let lato = |l: &Value| Some(Lato { f: curva(&l["f"])?, eq: [curva(&l["hi"])?, curva(&l["mid"])?, curva(&l["lo"])?, curva(&l["fi"])?] });
    Some(Arc::new(Stile { entra: lato(&v["in"])?, esce: lato(&v["out"])? }))
}
fn valore(c: &[f64], x: f64) -> f64 {
    let n = c.len() - 1;
    let p = x.clamp(0.0, 1.0) * n as f64;
    let i = (p.floor() as usize).min(n - 1);
    c[i] + (c[i + 1] - c[i]) * (p - i as f64)
}

/// BPM dello show, stile dei passaggi e BPM dei brani (senza bpm: velocita' naturale)
#[derive(Clone, Default)]
pub struct Ritmi {
    pub bpm: f64,
    pub mix: Value,
    pub bpms: HashMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    pub start: f64,
    pub end: f64,
    pub track: String,
    /// secondi del brano da cui parte (Ingresso, 29/12); len = secondi di show da li'
    pub da: f64,
    pub len: f64,
    pub fade: f64,
    /// "" per uno stop
    pub deck: &'static str,
    pub cue: usize,
    pub stop: bool,
    /// velocita' del brano, e se va ai BPM dello show
    pub rate: f64,
    pub tempo: bool,
    /// curve del passaggio dal brano prima
    pub stile: Option<Arc<Stile>>,
}

/// punti validi di un brano lungo `len`: (ingresso, uscita), come cuePunti di audio-timeline.js
fn punti(c: &Value, id: &str, len: f64) -> (f64, f64) {
    let (a, b) = if c["src"]["kind"] == "playlist" { let p = &c["src"]["punti"][id]; (num(&p[0]), num(&p[1])) } else { (num(&c["in"]), None) };
    let a = a.filter(|a| *a > 0.0 && *a < len - 1.0).unwrap_or(0.0);
    (a, b.filter(|b| *b > a + 1.0 && *b < len).unwrap_or(len))
}

/// cue -> segmenti in ordine (lens: durata per brano, lists: brani per playlist)
pub fn segments(cues: &[Value], lens: &HashMap<String, f64>, lists: &HashMap<String, Vec<String>>, ritmi: &Ritmi) -> Vec<Seg> {
    let mut sorted: Vec<(usize, f64, &Value)> = cues
        .iter()
        .enumerate()
        .filter(|(_, c)| c["src"]["kind"].as_str().is_some_and(|k| !k.is_empty()))
        .filter_map(|(i, c)| num(&c["time"]).map(|t| (i, t, c)))
        .collect();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut segs: Vec<Seg> = Vec::new();
    let di_tutti = if ritmi.bpm > 0.0 { stile(&ritmi.mix) } else { None };
    for (ci, &(i, time, c)) in sorted.iter().enumerate() {
        let until = sorted.get(ci + 1).map(|n| n.1).unwrap_or(f64::INFINITY);
        let fade = num(&c["fade"]).unwrap_or(0.0).clamp(0.0, MAX_FADE);
        let st = if ritmi.bpm > 0.0 { stile(&c["mix"]).or_else(|| di_tutti.clone()) } else { None };
        let kind = c["src"]["kind"].as_str().unwrap_or("");
        if kind == "stop" {
            segs.push(Seg { start: time, end: 0.0, track: String::new(), da: 0.0, len: 0.0, fade, deck: "", cue: i, stop: true, rate: 1.0, tempo: false, stile: None });
            continue;
        }
        let id = c["src"]["id"].as_str().unwrap_or("").to_string();
        let ids = if kind == "playlist" { lists.get(&id).cloned().unwrap_or_default() } else { vec![id] };
        let (mut at, mut coda) = (time, 0.0f64);
        for (k, id) in ids.into_iter().enumerate() {
            let tot = lens.get(&id).copied().unwrap_or(0.0);
            if !(tot > 0.0) || at >= until {
                continue;
            }
            let (da, a) = punti(c, &id, tot);
            let r = ritmo(ritmi.bpm, ritmi.bpms.get(&id).copied().unwrap_or(0.0));
            let rate = r.unwrap_or(1.0);
            let len = (tot - da) / rate;
            // dentro una playlist la dissolvenza tra i brani non supera meta' brano
            let f = if k == 0 { fade } else { fade.min(len / 2.0) };
            if k > 0 {
                at -= f.max(coda);
            }
            segs.push(Seg { start: at, end: 0.0, track: id, da, len, fade: f, deck: "", cue: i, stop: false, rate, tempo: r.is_some(), stile: st.clone() });
            at += len;
            coda = (tot - a) / rate;
        }
    }
    let mut d = 0;
    for i in 0..segs.len() {
        let next = segs.get(i + 1).map(|n| n.start + n.fade).unwrap_or(f64::INFINITY);
        segs[i].end = (segs[i].start + segs[i].len).min(next);
        if !segs[i].stop {
            segs[i].deck = DECKS[d % 2];
            d += 1;
        }
        // le curve valgono fra due brani a tempo e da 4 battute in su
        if segs[i].stile.is_some() && !(segs[i].tempo && i > 0 && segs[i - 1].tempo && segs[i].fade >= 960.0 / ritmi.bpm - 0.01) {
            segs[i].stile = None;
        }
    }
    segs
}

#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub track: String,
    pub pos: f64,
    pub playing: bool,
    pub fader: f64,
    pub rate: f64,
    /// manopole nell'ordine di EQ, solo in un passaggio
    pub eq: Option<[f64; 4]>,
}

fn di(deck: &str) -> usize {
    if deck == "B" { 1 } else { 0 }
}

/// cosa deve suonare al tempo t: per deck A e B, e il segmento in corso (-1 = nessuno)
pub fn desired(segs: &[Seg], t: f64, running: bool) -> ([Option<Want>; 2], i64) {
    let mut want: [Option<Want>; 2] = [None, None];
    let mut cur: i64 = -1;
    for (i, s) in segs.iter().enumerate() {
        if s.start <= t {
            cur = i as i64;
        }
    }
    let eq = |l: &Lato, x: f64| [0, 1, 2, 3].map(|i| valore(&l.eq[i], x));
    let set = |want: &mut [Option<Want>; 2], s: &Seg, fader: f64, c: Option<&Lato>, x: f64| {
        let fader = c.map(|c| valore(&c.f, x)).unwrap_or(fader);
        want[di(s.deck)] = Some(Want { track: s.track.clone(), pos: (t - s.start) * s.rate + s.da, playing: running, fader: fader.clamp(0.0, 1.0), rate: s.rate, eq: c.map(|c| eq(c, x)) });
    };
    if cur >= 0 {
        let s = &segs[cur as usize];
        let x = if s.fade > 0.0 { (t - s.start) / s.fade } else { 1.0 };
        if !s.stop && t < s.start + s.len {
            set(&mut want, s, if x < 1.0 { x } else { 1.0 }, s.stile.as_ref().filter(|_| x < 1.0).map(|c| &c.entra), x);
        }
        if cur > 0 {
            let p = &segs[cur as usize - 1];
            if !p.stop && x < 1.0 && t < p.start + p.len && (s.stop || p.deck != s.deck) {
                set(&mut want, p, 1.0 - x, s.stile.as_ref().map(|c| &c.esce), x);
            }
        }
    }
    let next = segs[(cur + 1) as usize..].iter().find(|s| !s.stop);
    if let Some(n) = next {
        if n.start - t < PRELOAD_S && want[di(n.deck)].is_none() {
            want[di(n.deck)] = Some(Want { track: n.track.clone(), pos: n.da, playing: false, fader: 0.0, rate: n.rate, eq: n.stile.as_ref().map(|c| eq(&c.entra, 0.0)) });
        }
    }
    (want, cur)
}

/// caricamento e riposizionamento in corso per deck (modificato dai comandi)
#[derive(Clone, Debug, Default)]
pub struct Pend {
    owned: bool,
    track: String,
    load_at: Option<f64>,
    seek_at: f64,
    eq: [Banda; 4],
}

/// una manopola: libera, nostra (presa a `da`, coi valori mandati nell'ultimo secondo) o mossa da una persona
#[derive(Clone, Debug, Default)]
enum Banda {
    #[default]
    Libera,
    Nostra { da: f64, log: VecDeque<(f64, f64)> },
    Mano,
}

/// manopole del canale k: si toccano solo nei passaggi e poi tornano a zero (audioEq di audio-timeline.js)
fn manopole(k: &str, want: Option<&[f64; 4]>, m: &Value, bande: &mut [Banda; 4], now: f64, out: &mut Vec<Value>) {
    let mut vals = serde_json::Map::new();
    for (i, (b, _)) in EQ.iter().enumerate() {
        let cur = num(&m[*b]).unwrap_or(0.0);
        let v = want.map(|w| w[i]).unwrap_or(0.0);
        match &mut bande[i] {
            Banda::Mano => continue,
            Banda::Libera if want.is_none() => continue,
            Banda::Libera => bande[i] = Banda::Nostra { da: now, log: VecDeque::from([(now, cur)]) },
            Banda::Nostra { da, log } => {
                while log.len() > 1 && log[1].0 < now - MANO_MS {
                    log.pop_front();
                }
                let (lo, hi) = log.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x.1), b.max(x.1)));
                if now - *da > PRESA_MS && (cur < lo - MANO_TOL || cur > hi + MANO_TOL) {
                    bande[i] = Banda::Mano;
                    continue;
                }
                if want.is_none() && cur.abs() <= EQ_TOL {
                    bande[i] = Banda::Libera;
                    continue;
                }
            }
        }
        if (cur - v).abs() > EQ_TOL {
            vals.insert(b.to_string(), json!((v * 1000.0).round() / 1000.0));
        }
        if let Banda::Nostra { log, .. } = &mut bande[i] {
            log.push_back((now, v));
        }
    }
    if !vals.is_empty() {
        out.push(json!({ "cmd": "mix.set", "ch": k, "values": vals }));
    }
}

/// la timeline lascia i deck: le manopole che teneva tornano a zero
fn rilascia(pend: &[Pend; 2]) -> Vec<Value> {
    DECKS
        .iter()
        .zip(pend)
        .filter_map(|(k, p)| {
            let v: serde_json::Map<String, Value> = EQ.iter().zip(&p.eq).filter(|(_, b)| matches!(b, Banda::Nostra { .. })).map(|((n, _), _)| (n.to_string(), json!(0))).collect();
            (!v.is_empty()).then(|| json!({ "cmd": "mix.set", "ch": k, "values": v }))
        })
        .collect()
}

/// tempo del deck per la velocita' voluta: 0 (naturale) o corsa e posizione del fader del tempo
fn tempo(k: &str, e: &Value, rate: f64, out: &mut Vec<Value>) {
    let d = rate - 1.0;
    let r = if d.abs() < 1e-9 { None } else { RANGE.into_iter().find(|x| *x >= d.abs() - 1e-9) };
    if e["sync"] == true {
        out.push(json!({ "cmd": "deck.sync", "deck": k, "value": false }));
    }
    if let Some(r) = r.filter(|r| (num(&e["range"]).unwrap_or(0.0) - r).abs() > 1e-6) {
        out.push(json!({ "cmd": "deck.range", "deck": k, "value": r }));
    }
    let v = r.map(|r| d / r).unwrap_or(0.0);
    if (num(&e["tempo"]).unwrap_or(0.0) - v).abs() > 1e-6 {
        out.push(json!({ "cmd": "deck.tempo", "deck": k, "value": v }));
    }
}

/// stato del motore (audio_state) -> comandi per arrivare a `want`; now e age in ms
pub fn commands(want: &[Option<Want>; 2], eng: &Value, now: f64, pend: &mut [Pend; 2], age_ms: f64) -> Vec<Value> {
    let mut out = Vec::new();
    for (i, k) in DECKS.iter().enumerate() {
        let (e, m, p) = (&eng["decks"][k], &eng["mix"][k], &mut pend[i]);
        let Some(w) = &want[i] else {
            // deck non usato dalla timeline: si ferma (era un brano della timeline finito o interrotto)
            if e["playing"] == true && p.owned {
                out.push(json!({ "cmd": "deck.play", "deck": k, "value": false }));
            }
            if m.is_object() {
                manopole(k, None, m, &mut p.eq, now, &mut out);
            }
            continue;
        };
        p.owned = true;
        if !e.is_object() {
            continue;
        }
        if e["track"].as_str() != Some(w.track.as_str()) {
            if p.track == w.track && p.load_at.is_some_and(|l| now - l < LOAD_WAIT_MS) {
                continue; // caricamento in corso
            }
            p.track = w.track.clone();
            p.load_at = Some(now);
            p.seek_at = now;
            if w.rate != 1.0 {
                tempo(k, e, w.rate, &mut out);
            }
            for b in &mut p.eq {
                if matches!(b, Banda::Mano) {
                    *b = Banda::Libera; // brano nuovo: la mano non vale piu'
                }
            }
            out.push(json!({ "cmd": "deck.load", "deck": k, "track": w.track, "pos": w.pos + if w.playing { 0.25 * w.rate } else { 0.0 }, "play": w.playing, "force": true }));
            out.push(json!({ "cmd": "mix.ramp", "ch": k, "fader": w.fader, "seconds": 0.05 }));
            if m.is_object() {
                manopole(k, w.eq.as_ref(), m, &mut p.eq, now, &mut out);
            }
            continue;
        }
        // velocita' esatta e non SYNC: la posizione nel brano segue l'orologio dello show, come luci e video
        tempo(k, e, w.rate, &mut out);
        if num(&e["nudge"]).unwrap_or(0.0).abs() > 1e-6 {
            out.push(json!({ "cmd": "deck.nudge", "deck": k, "value": 0 }));
        }
        let playing = e["playing"] == true;
        let rate = num(&e["rate"]).filter(|r| *r != 0.0).unwrap_or(1.0);
        let epos = num(&e["pos"]).unwrap_or(f64::NAN) + if playing { age_ms / 1000.0 * rate } else { 0.0 };
        // in un passaggio contano i battiti: finche' il fader e' basso si corregge anche uno scarto piccolo,
        // misurato sull'altro deck (che puo' essere qualche centesimo avanti o indietro sullo show)
        let (ow, oe) = (&want[1 - i], &eng["decks"][DECKS[1 - i]]);
        let mut mixed = false;
        if let Some(ow) = ow
            && w.playing && playing && w.fader < 0.15 && ow.playing && ow.fader > 0.85
            && oe["playing"] == true && oe["track"].as_str() == Some(ow.track.as_str())
        {
            let orate = num(&oe["rate"]).filter(|r| *r != 0.0).unwrap_or(1.0);
            let off = (num(&oe["pos"]).unwrap_or(f64::NAN) + age_ms / 1000.0 * orate - ow.pos) / ow.rate * w.rate;
            if off.abs() <= SEEK_TOL_S && (epos - w.pos - off).abs() > MIX_TOL_S && now - p.seek_at > 500.0 {
                p.seek_at = now;
                mixed = true;
                out.push(json!({ "cmd": "deck.seek", "deck": k, "pos": (w.pos + off).max(0.0) }));
            }
        }
        if !mixed && (epos - w.pos).abs() > SEEK_TOL_S && now - p.seek_at > 500.0 {
            p.seek_at = now;
            out.push(json!({ "cmd": "deck.seek", "deck": k, "pos": w.pos }));
        }
        if playing != w.playing {
            out.push(json!({ "cmd": "deck.play", "deck": k, "value": w.playing }));
        }
        if m.is_object() && (num(&m["fader"]).unwrap_or(1.0) - w.fader).abs() > 0.005 {
            out.push(json!({ "cmd": "mix.ramp", "ch": k, "fader": w.fader, "seconds": 0.12 }));
        }
        if m.is_object() {
            manopole(k, w.eq.as_ref(), m, &mut p.eq, now, &mut out);
        }
    }
    if eng["mix"].is_object() && num(&eng["mix"]["xfader"]).unwrap_or(0.0).abs() > 0.005 && (want[0].is_some() || want[1].is_some()) {
        out.push(json!({ "cmd": "mix.set", "values": { "xfader": 0 } }));
    }
    out
}

/// brani e playlist usati dallo show: durate, titoli, brani delle playlist
#[derive(Clone, Default)]
pub struct Lib {
    pub lens: HashMap<String, f64>,
    pub bpms: HashMap<String, f64>,
    pub titles: HashMap<String, String>,
    pub lists: HashMap<String, Vec<String>>,
}

fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// cartella della cache dell'analisi: --audio-cache, se no audio-engine/cache sopra l'eseguibile
pub fn default_cache() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.ancestors().map(|d| d.join("audio-engine").join("cache")).find(|d| d.is_dir()))
        .unwrap_or_else(|| PathBuf::from(r"C:\gaia\audio-engine\cache"))
}

/// thread della libreria: ogni 2 s rilegge le playlist e i brani dello show cambiati
fn lib_thread(cache: PathBuf, need: Arc<Mutex<Value>>, lib: Arc<Mutex<Lib>>) {
    std::thread::Builder::new()
        .name("libreria-audio".into())
        .spawn(move || {
            let mut files: HashMap<String, (SystemTime, f64, String, f64)> = HashMap::new();
            loop {
                let cues = need.lock().unwrap().clone();
                let mut out = Lib::default();
                let pls: Value = std::fs::read(cache.join("playlists.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                let mut ids: Vec<String> = Vec::new();
                for c in cues.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
                    let id = c["src"]["id"].as_str().unwrap_or("");
                    match c["src"]["kind"].as_str() {
                        Some("track") => ids.push(id.to_string()),
                        Some("playlist") => {
                            if let Some(p) = pls["playlists"].as_array().and_then(|a| a.iter().find(|p| p["id"].as_str() == Some(id))) {
                                let tracks: Vec<String> = p["tracks"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default();
                                ids.extend(tracks.iter().cloned());
                                out.lists.insert(id.to_string(), tracks);
                            }
                        }
                        _ => {}
                    }
                }
                for id in ids.into_iter().filter(|id| valid_id(id)) {
                    let f = cache.join(format!("{id}.json"));
                    let Some(mt) = std::fs::metadata(&f).and_then(|m| m.modified()).ok() else { continue };
                    if files.get(&id).is_none_or(|c| c.0 != mt) {
                        let Some(v) = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
                        files.insert(id.clone(), (mt, num(&v["seconds"]).unwrap_or(0.0), v["title"].as_str().unwrap_or("").to_string(), num(&v["grid"]["bpm"]).unwrap_or(0.0)));
                    }
                    let (_, len, title, bpm) = &files[&id];
                    out.bpms.insert(id.clone(), *bpm);
                    out.lens.insert(id.clone(), *len);
                    out.titles.insert(id, title.clone());
                }
                *lib.lock().unwrap() = out;
                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .expect("thread libreria audio");
}

/// ultimo stato del motore e quando e' arrivato
#[derive(Default)]
struct EngState {
    connected: bool,
    last: Option<(Value, Instant)>,
}

/// thread del motore: manda i comandi in ordine, tiene l'ultimo audio_state
fn engine_thread(url: String, rx: mpsc::Receiver<Vec<Value>>, st: Arc<Mutex<EngState>>) {
    std::thread::Builder::new()
        .name("motore-audio".into())
        .spawn(move || {
            let mut ws = None;
            let mut next_try = Instant::now();
            loop {
                let mut batch: Vec<Value> = Vec::new();
                match rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(b) => batch.extend(b),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
                if ws.is_none() {
                    batch.clear(); // senza motore i comandi non valgono: si ricalcolano dal suo stato
                    if Instant::now() >= next_try {
                        ws = gaia_link::link::ws_connect(&url);
                        if let Some(w) = ws.as_mut() {
                            let _ = w.get_mut().set_read_timeout(Some(Duration::from_millis(5)));
                        } else {
                            next_try = Instant::now() + Duration::from_secs(3);
                        }
                        let mut s = st.lock().unwrap();
                        s.connected = ws.is_some();
                        s.last = None;
                    }
                }
                let Some(w) = ws.as_mut() else { continue };
                let mut dead = false;
                for c in batch {
                    if w.send(tungstenite::Message::text(c.to_string())).is_err() {
                        dead = true;
                        break;
                    }
                }
                while !dead {
                    match w.read() {
                        Ok(tungstenite::Message::Text(t)) => {
                            if t.contains("\"audio_state\"") {
                                if let Ok(v) = serde_json::from_str::<Value>(&t) {
                                    if v["type"] == "audio_state" {
                                        st.lock().unwrap().last = Some((v, Instant::now()));
                                    }
                                }
                            }
                        }
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => break,
                        Err(_) => dead = true,
                    }
                }
                if dead {
                    ws = None;
                    next_try = Instant::now() + Duration::from_secs(3);
                    let mut s = st.lock().unwrap();
                    s.connected = false;
                    s.last = None;
                }
            }
        })
        .expect("thread motore audio");
}

#[derive(Clone, Default)]
pub struct Status {
    pub connected: bool,
    /// "A · titolo", "stop" o ""
    pub label: String,
    pub segments: usize,
}

/// esecutore: 10 volte al secondo come il bridge
pub struct Audio {
    tx: mpsc::Sender<Vec<Value>>,
    eng: Arc<Mutex<EngState>>,
    need: Arc<Mutex<Value>>,
    lib: Arc<Mutex<Lib>>,
    pend: [Pend; 2],
    was_active: bool,
    last: Option<Instant>,
    t0: Instant,
    pub status: Status,
}

impl Audio {
    pub fn start(url: String, cache: PathBuf) -> Audio {
        let (tx, rx) = mpsc::channel();
        let eng = Arc::new(Mutex::new(EngState::default()));
        let need = Arc::new(Mutex::new(Value::Null));
        let lib = Arc::new(Mutex::new(Lib::default()));
        engine_thread(url, rx, eng.clone());
        lib_thread(cache, need.clone(), lib.clone());
        Audio { tx, eng, need, lib, pend: Default::default(), was_active: false, last: None, t0: Instant::now(), status: Status::default() }
    }

    /// la traccia torna al bridge: alla ripresa qui si ricomincia da capo
    pub fn release(&mut self) {
        self.lascia();
        self.was_active = false;
        self.status.label.clear();
        self.status.connected = self.eng.lock().unwrap().connected;
    }

    fn lascia(&mut self) {
        let cmds = rilascia(&self.pend);
        if !cmds.is_empty() {
            let _ = self.tx.send(cmds);
        }
        self.pend = Default::default();
    }

    pub fn tick(&mut self, l: &Link) {
        if self.last.is_some_and(|t| t.elapsed() < Duration::from_millis(100)) {
            return;
        }
        self.last = Some(Instant::now());
        let (doc, clock) = {
            let sh = l.sh.lock().unwrap();
            let Some(run) = sh.run.as_ref() else { return };
            (run["audioTimeline"].clone(), sh.clock.clone())
        };
        let cues = doc["cues"].as_array().cloned().unwrap_or_default();
        *self.need.lock().unwrap() = Value::Array(cues.clone());
        let active = doc["active"] == true;
        let clock = clock.filter(|c| c.at.elapsed() < Duration::from_secs(600));
        let (eng, age, connected) = {
            let s = self.eng.lock().unwrap();
            let fresh = s.last.as_ref().filter(|(_, at)| at.elapsed() < Duration::from_secs(2));
            (fresh.map(|(v, _)| v.clone()), fresh.map(|(_, at)| at.elapsed().as_secs_f64() * 1000.0).unwrap_or(0.0), s.connected)
        };
        self.status.connected = connected;
        self.status.label.clear();
        self.status.segments = 0;
        let ok = active && clock.is_some() && eng.is_some();
        if let (true, Some(c), Some(e)) = (ok, clock.as_ref(), eng.as_ref()) {
            if !self.was_active {
                self.pend = Default::default();
            }
            let lib = self.lib.lock().unwrap().clone();
            let segs = segments(&cues, &lib.lens, &lib.lists, &Ritmi { bpm: num(&doc["bpm"]).unwrap_or(0.0), mix: doc["mix"].clone(), bpms: lib.bpms.clone() });
            let (want, cur) = desired(&segs, c.pos(), c.playing());
            let now = self.t0.elapsed().as_secs_f64() * 1000.0;
            let cmds = commands(&want, e, now, &mut self.pend, age);
            if !cmds.is_empty() {
                let _ = self.tx.send(cmds);
            }
            self.status.segments = segs.len();
            if cur >= 0 {
                let s = &segs[cur as usize];
                self.status.label = if s.stop { "stop".into() } else { format!("{} · {}", s.deck, lib.titles.get(&s.track).filter(|t| !t.is_empty()).unwrap_or(&s.track)) };
            }
        }
        if self.was_active && !active {
            self.lascia();
        }
        self.was_active = ok;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx() -> (HashMap<String, f64>, HashMap<String, Vec<String>>, [String; 3]) {
        let [a, b, c] = ["a", "b", "c"].map(|x| x.repeat(16));
        let lens = HashMap::from([(a.clone(), 100.0), (b.clone(), 60.0), (c.clone(), 80.0)]);
        let lists = HashMap::from([("pl-x".to_string(), vec![a.clone(), b.clone(), c.clone()])]);
        (lens, lists, [a, b, c])
    }

    #[test]
    fn playlist_in_fila_con_dissolvenza() {
        let (lens, lists, [a, b, c]) = fx();
        let s = segments(&[json!({ "time": 10, "fade": 4, "src": { "kind": "playlist", "id": "pl-x" } })], &lens, &lists, &Ritmi::default());
        let got: Vec<(String, f64, &str, f64)> = s.iter().map(|x| (x.track.clone(), x.start, x.deck, x.fade)).collect();
        assert_eq!(got, vec![(a, 10.0, "A", 4.0), (b, 106.0, "B", 4.0), (c, 162.0, "A", 4.0)]);
        assert_eq!(s.iter().map(|x| x.end).collect::<Vec<_>>(), vec![110.0, 166.0, 242.0]);
    }

    #[test]
    fn cue_nuova_taglia_e_stop_sfuma() {
        let (lens, lists, [a, b, c]) = fx();
        let s = segments(
            &[
                json!({ "time": 0, "fade": 0, "src": { "kind": "playlist", "id": "pl-x" } }),
                json!({ "time": 120, "fade": 8, "src": { "kind": "track", "id": c } }),
                json!({ "time": 150, "fade": 5, "src": { "kind": "stop" } }),
            ],
            &lens,
            &lists,
            &Ritmi::default(),
        );
        assert_eq!(s.iter().map(|x| if x.stop { "stop".to_string() } else { x.track.clone() }).collect::<Vec<_>>(), vec![a.clone(), b.clone(), c.clone(), "stop".into()]);
        assert_eq!(s[1].start, 100.0);
        assert_eq!(s[1].end, 128.0);
        assert_eq!(s[2].deck, "A");
        let at = |t: f64| desired(&s, t, true).0;
        assert_eq!(at(50.0)[0], Some(Want { track: a, pos: 50.0, playing: true, fader: 1.0, rate: 1.0, eq: None }));
        let mid = at(124.0);
        let (ma, mb) = (mid[0].clone().unwrap(), mid[1].clone().unwrap());
        assert_eq!((ma.track, ma.fader), (c.clone(), 0.5));
        assert_eq!((mb.track, mb.fader, mb.pos), (b, 0.5, 24.0));
        let stop = at(152.0)[0].clone().unwrap();
        assert_eq!(stop.track, c);
        assert!((stop.fader - 0.6).abs() < 1e-9);
        assert_eq!(at(160.0)[0], None);
    }

    #[test]
    fn brano_dopo_pronto_sull_altro_deck() {
        let (lens, lists, [a, b, _]) = fx();
        let s = segments(&[json!({ "time": 0, "src": { "kind": "track", "id": a } }), json!({ "time": 90, "src": { "kind": "track", "id": b } })], &lens, &lists, &Ritmi::default());
        let w = desired(&s, 70.0, true).0;
        assert_eq!(w[0].as_ref().unwrap().track, a);
        assert_eq!(w[1], Some(Want { track: b, pos: 0.0, playing: false, fader: 0.0, rate: 1.0, eq: None }));
    }

    #[test]
    fn comandi_carica_riposiziona_play_fader_tempo() {
        let (_, _, [a, _, _]) = fx();
        let mut pend: [Pend; 2] = Default::default();
        let want = [Some(Want { track: a.clone(), pos: 30.0, playing: true, fader: 1.0, rate: 1.0, eq: None }), None];
        let mut eng = json!({ "decks": { "A": { "track": null, "pos": 0, "playing": false }, "B": { "track": null } }, "mix": { "A": { "fader": 1 }, "B": { "fader": 1 }, "xfader": 0 } });
        let c = commands(&want, &eng, 1000.0, &mut pend, 0.0);
        assert_eq!((c[0]["cmd"].as_str(), c[0]["force"].as_bool(), c[0]["play"].as_bool()), (Some("deck.load"), Some(true), Some(true)));
        assert!(commands(&want, &eng, 1500.0, &mut pend, 0.0).is_empty());
        eng["decks"]["A"] = json!({ "track": a, "pos": 28, "playing": true, "sync": true, "tempo": 0.5, "rate": 1.04 });
        eng["mix"]["xfader"] = json!(-1);
        let mut got: Vec<String> = commands(&want, &eng, 9000.0, &mut pend, 0.0).iter().map(|x| x["cmd"].as_str().unwrap().to_string()).collect();
        got.sort();
        assert_eq!(got, ["deck.seek", "deck.sync", "deck.tempo", "mix.set"]);
        let paused = [Some(Want { playing: false, ..want[0].clone().unwrap() }), None];
        let eng2 = json!({ "decks": { "A": { "track": a, "pos": 30, "playing": true } }, "mix": { "A": { "fader": 1 }, "xfader": 0 } });
        assert_eq!(commands(&paused, &eng2, 9600.0, &mut pend, 0.0), vec![json!({ "cmd": "deck.play", "deck": "A", "value": false })]);
    }

    /// stessi numeri di plancia/test/song-points.test.js
    #[test]
    fn ingresso_e_uscita() {
        let lens: HashMap<String, f64> = [("x".to_string(), 200.0), ("y".to_string(), 300.0)].into();
        let lists: HashMap<String, Vec<String>> = [("pl".to_string(), vec!["x".to_string(), "y".to_string()])].into();
        let s = segments(&[json!({ "time": 10, "in": 30, "fade": 0, "src": { "kind": "track", "id": "x" } }), json!({ "time": 100, "in": 16.5, "fade": 8, "src": { "kind": "track", "id": "y" } })], &lens, &lists, &Ritmi::default());
        assert_eq!(s.iter().map(|x| (x.start, x.da, x.len, x.end)).collect::<Vec<_>>(), vec![(10.0, 30.0, 170.0, 108.0), (100.0, 16.5, 283.5, 383.5)]);
        let (w, _) = desired(&s, 90.0, true);
        assert_eq!((w[0].as_ref().unwrap().pos, w[1].as_ref().unwrap().pos, w[1].as_ref().unwrap().playing), (110.0, 16.5, false));
        let pl = |p: Value| segments(&[json!({ "time": 0, "fade": 4, "src": { "kind": "playlist", "id": "pl", "punti": p } })], &lens, &lists, &Ritmi::default()).iter().map(|x| (x.start, x.da, x.end)).collect::<Vec<_>>();
        assert_eq!(pl(json!({ "x": [20, 150] })), vec![(0.0, 20.0, 134.0), (130.0, 0.0, 430.0)]);
        assert_eq!(pl(Value::Null), vec![(0.0, 0.0, 200.0), (196.0, 0.0, 496.0)]);
        assert_eq!(pl(json!({ "x": [500, 700], "y": "z" })), pl(Value::Null));
    }

    #[test]
    fn il_brano_che_entra_si_mette_sul_battito() {
        let (_, _, [a, b, _]) = fx();
        let w = |fb: f64| [Some(Want { track: a.clone(), pos: 90.0, playing: true, fader: 1.0 - fb, rate: 1.0, eq: None }), Some(Want { track: b.clone(), pos: 1.0, playing: true, fader: fb, rate: 1.0, eq: None })];
        // A e' avanti di 0,1 s sullo show, B parte 0,08 s in ritardo: B va a 1,1 (stesso scarto di A)
        let eng = json!({ "decks": { "A": { "track": a, "pos": 90.1, "playing": true }, "B": { "track": b, "pos": 0.92, "playing": true } }, "mix": { "A": { "fader": 0.95 }, "B": { "fader": 0.05 }, "xfader": 0 } });
        let mut pend: [Pend; 2] = Default::default();
        let c = commands(&w(0.05), &eng, 9000.0, &mut pend, 0.0);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0]["cmd"].as_str(), c[0]["deck"].as_str()), (Some("deck.seek"), Some("B")));
        assert!((c[0]["pos"].as_f64().unwrap() - 1.1).abs() < 1e-9);
        // non subito un altro, e mai a brano gia' sentito
        assert!(commands(&w(0.05), &eng, 9200.0, &mut pend, 0.0).is_empty());
        let c = commands(&w(0.5), &eng, 19000.0, &mut pend, 0.0);
        assert!(c.iter().all(|x| x["cmd"] == "mix.ramp"), "{c:?}");
    }

    /// stessi numeri di plancia/test/song-mix.test.js
    #[test]
    fn bpm_dello_show_e_curve() {
        assert_eq!([(125.0, 125.0), (120.0, 100.0), (126.0, 63.0), (75.0, 150.0), (125.0, 100.0), (130.0, 95.0), (0.0, 120.0), (120.0, 0.0)].map(|(s, b)| ritmo(s, b)), [Some(1.0), Some(1.2), Some(1.0), Some(1.0), Some(1.25), None, None, None]);
        // schema di partenza: alti scambiati fra le battute 4 e 8, bassi alla 8, fader di chi esce dalla 12
        let c = |f: &dyn Fn(f64) -> f64| (0..17).map(|i| f(i as f64)).collect::<Vec<f64>>();
        let su = |b: f64, da: f64, a: f64| ((b - da) / (a - da)).clamp(0.0, 1.0);
        let zero = c(&|_| 0.0);
        let mix = json!({ "in": { "f": c(&|b| su(b, 0.0, 4.0)), "hi": c(&|b| su(b, 4.0, 8.0) - 1.0), "mid": zero, "lo": c(&|b| su(b, 8.0, 9.0) - 1.0), "fi": zero },
            "out": { "f": c(&|b| 1.0 - su(b, 12.0, 16.0)), "hi": c(&|b| -su(b, 4.0, 8.0)), "mid": zero, "lo": c(&|b| -su(b, 8.0, 9.0)), "fi": zero } });
        let m = |l: &[(&str, f64)]| l.iter().map(|(k, v)| (k.to_string(), *v)).collect::<HashMap<_, _>>();
        let r = Ritmi { bpm: 120.0, mix, bpms: m(&[("x", 120.0), ("y", 100.0), ("z", 85.0)]) };
        let lens = m(&[("x", 240.0), ("y", 200.0), ("z", 200.0)]);
        let cue = |id: &str, fade: f64| vec![json!({ "time": 0, "fade": 0, "src": { "kind": "track", "id": "x" } }), json!({ "time": 100, "in": 12, "fade": fade, "src": { "kind": "track", "id": id } })];
        let s = segments(&cue("y", 32.0), &lens, &HashMap::new(), &r);
        assert_eq!(s.iter().map(|x| (x.start, x.rate, x.tempo, x.stile.is_some())).collect::<Vec<_>>(), vec![(0.0, 1.0, true, false), (100.0, 1.2, true, true)]);
        assert!((s[1].len - 188.0 / 1.2).abs() < 1e-9);
        let at = |t: f64| desired(&s, t, true).0;
        let w = at(80.0);
        assert_eq!((w[1].as_ref().unwrap().pos, w[1].as_ref().unwrap().eq, w[0].as_ref().unwrap().eq), (12.0, Some([-1.0, 0.0, -1.0, 0.0]), None));
        let w = at(112.0);
        let (a, b) = (w[0].clone().unwrap(), w[1].clone().unwrap());
        assert!((b.pos - 26.4).abs() < 1e-9);
        assert_eq!((a.fader, b.fader, a.eq, b.eq), (1.0, 1.0, Some([-0.5, 0.0, 0.0, 0.0]), Some([-0.5, 0.0, -1.0, 0.0])));
        assert_eq!((at(140.0)[0].clone(), at(140.0)[1].clone().unwrap().eq), (None, None));
        for (c, r) in [(cue("z", 32.0), r.clone()), (cue("y", 7.0), r.clone()), (cue("y", 32.0), Ritmi { mix: Value::Null, ..r.clone() }), (cue("y", 32.0), Ritmi::default())] {
            let f = num(&c[1]["fade"]).unwrap();
            let w = desired(&segments(&c, &lens, &HashMap::new(), &r), 100.0 + f / 2.0, true).0[1].clone().unwrap();
            assert_eq!((w.fader, w.eq), (0.5, None));
        }
        let lists = HashMap::from([("p".to_string(), vec!["y".to_string(), "x".to_string()])]);
        let pl = segments(&[json!({ "time": 0, "fade": 8, "src": { "kind": "playlist", "id": "p", "punti": { "y": [0, 164] } } })], &lens, &lists, &r);
        assert!((pl[1].start - 164.0 / 1.2).abs() < 1e-9);

        // comandi: tempo, manopole nel passaggio e a zero alla fine; i bassi di B li prende una persona
        let mut e = json!({ "decks": { "A": { "track": "x", "playing": true, "tempo": 0, "range": 0.08, "rate": 1 }, "B": { "track": "y", "playing": true, "tempo": 0, "range": 0.5, "rate": 1.2 } },
            "mix": { "xfader": 0, "A": { "fader": 1, "hi": 0, "mid": 0, "lo": 0, "filter": 0 }, "B": { "fader": 1, "hi": -1, "mid": 0, "lo": -1, "filter": 0 } } });
        let mut pend: [Pend; 2] = Default::default();
        let mut gira = |e: &mut Value, t: f64| {
            let w = desired(&s, t, true).0;
            for (i, k) in DECKS.iter().enumerate() {
                if let Some(w) = &w[i] {
                    e["decks"][k]["pos"] = json!(w.pos);
                }
            }
            let l = commands(&w, e, t * 1000.0, &mut pend, 0.0);
            for c in l.iter().filter(|c| c["cmd"] == "mix.set") {
                for (b, v) in c["values"].as_object().unwrap() {
                    e["mix"][c["ch"].as_str().unwrap()][b] = v.clone();
                }
            }
            l
        };
        let l = gira(&mut e, 112.0);
        let q: Vec<f64> = l.iter().filter(|c| c["cmd"] == "deck.tempo").map(|c| c["value"].as_f64().unwrap()).collect();
        assert!(q.len() == 1 && (q[0] - 0.4).abs() < 1e-9 && l.iter().all(|c| c["cmd"] != "deck.range"), "{l:?}");
        e["decks"]["B"]["tempo"] = json!(0.2 / 0.5);
        for i in 1..=230 {
            if i == 30 {
                e["mix"]["B"]["lo"] = json!(0.4);
            }
            gira(&mut e, 112.0 + i as f64 * 0.1);
        }
        let v = |e: &Value, d: &str, b: &str| e["mix"][d][b].as_f64().unwrap();
        assert_eq!([v(&e, "A", "hi"), v(&e, "A", "lo"), v(&e, "B", "hi"), v(&e, "B", "lo")], [0.0, 0.0, 0.0, 0.4]);
        e["mix"]["B"]["hi"] = json!(0.3);
        gira(&mut e, 136.0);
        assert_eq!(v(&e, "B", "hi"), 0.3);
        let mut p: [Pend; 2] = Default::default();
        commands(&desired(&s, 112.0, true).0, &e, 0.0, &mut p, 0.0);
        assert_eq!(rilascia(&p).len(), 2);
    }
}
