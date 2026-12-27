//! Audio del motore video.
//!
//! Due modi, scelti all'avvio (`--audio-out`):
//! - **VBAN** (Gaia Show, docs/motore-video.md "Audio NDI"): il motore non suona niente; l'audio dei
//!   canali NDI si mescola qui e parte come flusso VBAN (default "Video" su 127.0.0.1:6981) verso
//!   gaia-audio, che lo mette nella Console come striscia VIDEO. Fader a legge quadratica, come le
//!   strisce della Console. Dal 27/12/2026 ci entra anche l'audio dei file, se lo si accende dalla Regia
//!   (`aout` con `con`): **clip** (audio dei video, come nella Standalone) e **tracks** (cue audio e
//!   tracce audio della timeline). Spenti di base: la musica la suona di solito la Console, e lo
//!   stesso brano si sentirebbe due volte.
//! - **Locale** (Regia Standalone, 10/12/2026, docs/regia-standalone.md): il motore suona lui sulla
//!   scheda scelta (WASAPI): audio dei video (segue fader, bus, crossfader, master, volume e muto del
//!   canale, come la v8: legge lineare), cue audio e tracce audio della timeline (aplayer.rs), NDI.
//!   Volume generale, ascolto si'/no, picco in uscita; copia mono del mix per l'analisi ("clip").
//!
//! Ogni sorgente ha un `Feed`. Quelli dal vivo (NDI) sono una coda: GStreamer ci mette i campioni
//! (48 kHz stereo float), la deriva fra gli orologi si corregge togliendo o ripetendo un frame per
//! pacchetto. Quelli **a tempo** (file) sanno a che punto del file sono i campioni e seguono il
//! tempo che il motore scrive a ogni frame (`set_clock`): pausa = silenzio, seek = salto, velocita'
//! = lettura piu' veloce o piu' lenta.

use std::collections::VecDeque;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

pub const RATE: u32 = 48000;
/// frame per pacchetto: 128 float stereo = 1052 byte con l'intestazione
const FRAMES: usize = 128;
/// coda di ogni feed: si tende a TARGET, oltre MAX si scarta il vecchio
const TARGET: usize = RATE as usize / 25; // 40 ms
const BAND: usize = RATE as usize / 100; // +-10 ms prima di correggere
const MAX: usize = RATE as usize / 4;
/// feed a tempo: quanto audio decodificato si tiene (secondi)
const TMAX: f64 = 4.0;
/// feed a tempo: anticipo sull'immagine (l'uscita audio ha il suo ritardo)
const LEAD: f64 = 0.03;
/// lo stesso verso la Console: la coda della striscia VIDEO nel motore audio (~40 ms) piu' la scheda
const LEAD_CON: f64 = 0.06;

/// quanto la scheda va piu' in fretta dell'orologio del PC (0,001 = 0,1 %): ogni scheda ha il suo
/// quarzo. La imparano i feed a tempo e vale per tutti
static CARD: AtomicU32 = AtomicU32::new(0);
fn card() -> f64 { f32::from_bits(CARD.load(Ordering::Relaxed)) as f64 }

/// verso la Console (VBAN): audio dei video e audio di cue e tracce, accesi dalla Regia
static CON_CLIPS: AtomicBool = AtomicBool::new(false);
static CON_TRACKS: AtomicBool = AtomicBool::new(false);

/// da dove viene un feed: dal vivo (NDI), audio di un video, cue audio o traccia audio
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum From {
    Live,
    Clip,
    Track,
}

#[derive(Default)]
struct Tm {
    /// tempo nel file (srotolato) del primo campione in coda
    head: f64,
    /// dal motore: tempo, quando, velocita', pausa
    clock: Option<(f64, Instant, f64, bool)>,
    /// lettura frazionaria (velocita' diversa da 1)
    frac: f64,
    /// scarto medio dal punto voluto (secondi)
    err: f64,
}

pub struct Feed {
    ring: Mutex<VecDeque<f32>>,
    gain: AtomicU32,
    primed: AtomicBool,
    peak: AtomicU32,
    timed: Option<Mutex<Tm>>,
    from: From,
    lead: f64,
}

impl Feed {
    fn new() -> Self {
        Feed { ring: Mutex::new(VecDeque::with_capacity(MAX * 2)), gain: AtomicU32::new(0f32.to_bits()), primed: AtomicBool::new(false), peak: AtomicU32::new(0), timed: None, from: From::Live, lead: LEAD }
    }

    fn new_timed(from: From, lead: f64) -> Self {
        Feed { timed: Some(Mutex::new(Tm::default())), from, lead, ..Self::new() }
    }

    /// campioni stereo interleaved a 48 kHz (dal thread di GStreamer)
    pub fn push(&self, s: &[f32]) {
        let Ok(mut r) = self.ring.lock() else { return };
        r.extend(s.iter().copied());
        let over = r.len().saturating_sub(MAX * 2);
        if over > 0 { r.drain(..over + over % 2); }
    }

    /// feed a tempo: campioni che cominciano al tempo `t` del file. Un salto (seek, loop) svuota la coda
    pub fn push_at(&self, t: f64, s: &[f32]) {
        let Some(tm) = &self.timed else { return self.push(s) };
        let (Ok(mut r), Ok(mut tm)) = (self.ring.lock(), tm.lock()) else { return };
        let end = tm.head + (r.len() / 2) as f64 / RATE as f64;
        if r.is_empty() {
            tm.head = t;
            tm.frac = 0.0;
        } else if (t - end).abs() > 0.03 {
            if t > end && t - end < 0.5 {
                // buco piccolo: silenzio
                let n = ((t - end) * RATE as f64) as usize * 2;
                r.extend(std::iter::repeat_n(0.0, n));
            } else {
                r.clear();
                tm.head = t;
                tm.frac = 0.0;
            }
        }
        r.extend(s.iter().copied());
        let max = (TMAX * RATE as f64) as usize * 2;
        let over = r.len().saturating_sub(max);
        if over > 0 {
            let over = over + over % 2;
            r.drain(..over);
            tm.head += (over / 2) as f64 / RATE as f64;
        }
    }

    /// feed a tempo: svuota (seek del lettore audio)
    pub fn reset(&self) {
        if let Ok(mut r) = self.ring.lock() { r.clear(); }
    }

    /// feed a tempo: tempo voluto adesso (None = fermo o senza tempo), inizio e fine di quello che c'e'
    pub fn timing(&self) -> (Option<f64>, f64, f64, bool) {
        let Some(tm) = &self.timed else { return (None, 0.0, 0.0, true) };
        let (Ok(r), Ok(tm)) = (self.ring.lock(), tm.lock()) else { return (None, 0.0, 0.0, true) };
        // con l'anticipo dell'uscita: senza, chi riempie la coda la vedeva avanti e rifaceva il seek
        let want = tm.clock.map(|(t, at, sp, p)| if p { t } else { t + (at.elapsed().as_secs_f64() + self.lead) * sp });
        (want, tm.head, tm.head + (r.len() / 2) as f64 / RATE as f64, r.is_empty())
    }

    /// feed a tempo: il tempo del canale (dal motore, a ogni frame)
    pub fn set_clock(&self, t: f64, speed: f64, paused: bool) {
        if let Some(tm) = &self.timed {
            if let Ok(mut tm) = tm.lock() { tm.clock = Some((t, Instant::now(), speed, paused)); }
        }
    }

    /// guadagno 0..2 (dal motore, a ogni frame video)
    pub fn set_gain(&self, g: f32) { self.gain.store(g.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed); }
    pub fn gain(&self) -> f32 { f32::from_bits(self.gain.load(Ordering::Relaxed)) }
    pub fn is_timed(&self) -> bool { self.timed.is_some() }
    /// si sente: sempre sulla scheda (Standalone) e dal vivo; i file verso la Console solo se accesi
    pub fn enabled(&self) -> bool { is_local() || self.con_on() }
    fn con_on(&self) -> bool {
        match self.from {
            From::Live => true,
            From::Clip => CON_CLIPS.load(Ordering::Relaxed),
            From::Track => CON_TRACKS.load(Ordering::Relaxed),
        }
    }

    /// picco dall'ultima lettura (prima del guadagno)
    pub fn take_peak(&self) -> f32 { f32::from_bits(self.peak.swap(0, Ordering::Relaxed)) }

    /// FRAMES frame in `out` (stereo); silenzio finche' la coda non arriva al livello giusto
    fn take(&self, out: &mut [f32]) {
        out.fill(0.0);
        if self.timed.is_some() { return self.take_timed(out); }
        let Ok(mut r) = self.ring.lock() else { return };
        let fill = r.len() / 2;
        if !self.primed.load(Ordering::Relaxed) {
            if fill < TARGET { return; }
            self.primed.store(true, Ordering::Relaxed);
        }
        if fill < FRAMES + 1 {
            // la sorgente e' in ritardo: silenzio e si riaspetta il livello
            self.primed.store(false, Ordering::Relaxed);
            return;
        }
        // deriva: un frame in meno o in piu' quando la coda esce dalla fascia
        let n = if fill > TARGET + BAND { FRAMES + 1 } else if fill < TARGET - BAND { FRAMES - 1 } else { FRAMES };
        let mut pk = 0f32;
        for i in 0..FRAMES {
            // ricampionamento a passi interi: n frame letti stesi su FRAMES
            let j = if n == FRAMES { i } else { i * (n - 1) / (FRAMES - 1) };
            for c in 0..2 {
                let v = r[j * 2 + c];
                pk = pk.max(v.abs());
                out[i * 2 + c] = v;
            }
        }
        r.drain(..n * 2);
        self.peak.fetch_max(pk.min(1.0).to_bits(), Ordering::Relaxed);
    }

    /// lettura a tempo: i campioni del punto del file in cui e' il canale
    fn take_timed(&self, out: &mut [f32]) {
        let Some(tm) = &self.timed else { return };
        let (Ok(mut r), Ok(mut tm)) = (self.ring.lock(), tm.lock()) else { return };
        let was = self.primed.swap(false, Ordering::Relaxed);
        let Some((t, at, speed, paused)) = tm.clock else { return };
        // tempo fermo da piu' di mezzo secondo (canale tolto, motore bloccato): silenzio
        if paused || at.elapsed().as_secs_f64() > 0.5 || speed <= 0.0 { return; }
        let want = t + (at.elapsed().as_secs_f64() + self.lead) * speed;
        if r.is_empty() { return; }
        let d = tm.head - want;
        // la scheda chiede i blocchi a gruppi e il tempo del motore va a frame: lo scarto di un blocco
        // balla di decine di ms senza che ci sia un salto. Conta quello medio (~0,4 s); da solo decide
        // soltanto uno scarto grande (seek)
        if was { tm.err += (d - tm.err) * 0.007; }
        let run = was && d.abs() <= 0.2 && tm.err.abs() <= 0.05;
        if !run {
            if d > 0.004 { return; }
            let n = (((-d).max(0.0) * RATE as f64) as usize).min(r.len() / 2);
            r.drain(..n * 2);
            tm.head += n as f64 / RATE as f64;
            tm.frac = 0.0;
            tm.err = 0.0;
            if r.len() / 2 < FRAMES { return; }
        }
        // si legge alla velocita' che compensa la scheda (imparata) piu' un ritocco per lo scarto rimasto
        if run { CARD.store(((card() + tm.err * 0.04 * FRAMES as f64 / RATE as f64).clamp(-0.02, 0.02) as f32).to_bits(), Ordering::Relaxed); }
        let step = speed * (1.0 - (card() + tm.err * 0.4).clamp(-0.025, 0.025));
        let have = r.len() / 2;
        let mut pk = 0f32;
        let mut pos = tm.frac;
        for i in 0..FRAMES {
            let j = pos as usize;
            if j + 1 >= have { break; }
            // fra un campione e l'altro si interpola: saltarne o ripeterne uno gratta
            let x = (pos - j as f64) as f32;
            let k = if run { 1.0 } else { (i + 1) as f32 / FRAMES as f32 };
            for c in 0..2 {
                let v = (r[j * 2 + c] + (r[j * 2 + 2 + c] - r[j * 2 + c]) * x) * k;
                pk = pk.max(v.abs());
                out[i * 2 + c] = v;
            }
            pos += step;
        }
        self.primed.store(true, Ordering::Relaxed);
        let used = (pos as usize).min(have);
        r.drain(..used * 2);
        tm.head += used as f64 / RATE as f64;
        tm.frac = pos - used as f64;
        self.peak.fetch_max(pk.min(1.0).to_bits(), Ordering::Relaxed);
    }
}

enum Out {
    Vban { target: SocketAddr, name: String },
    Local,
}

struct Mixer {
    feeds: Mutex<Vec<(Weak<Feed>, f32)>>,
    sent: AtomicU64,
    out: Out,
    /// uscita locale: volume generale (0..2), ascolto, picco dopo il volume, scheda voluta e aperta
    vol: AtomicU32,
    mon: AtomicBool,
    peak_out: AtomicU32,
    device: Mutex<String>,
    dev_gen: AtomicU64,
    dev_open: Mutex<String>,
    dev_err: Mutex<String>,
    /// perche' non si suona sul driver ASIO scelto
    asio_note: Mutex<String>,
    devices: Mutex<Vec<String>>,
    /// copia mono del mix (prima del volume generale) per l'analisi della reattivita' ("clip")
    tap: Mutex<VecDeque<f32>>,
    /// registrazione (uscita locale): il mix stereo, prima del volume e dell'ascolto
    rec: Mutex<Option<std::sync::mpsc::SyncSender<Vec<f32>>>>,
}

static MIXER: OnceLock<Arc<Mixer>> = OnceLock::new();

fn mixer_new(out: Out) -> Arc<Mixer> {
    Arc::new(Mixer {
        feeds: Mutex::new(Vec::new()), sent: AtomicU64::new(0), out, vol: AtomicU32::new(1f32.to_bits()), mon: AtomicBool::new(true), peak_out: AtomicU32::new(0),
        device: Mutex::new(String::new()), dev_gen: AtomicU64::new(0), dev_open: Mutex::new(String::new()), dev_err: Mutex::new(String::new()), asio_note: Mutex::new(String::new()),
        devices: Mutex::new(Vec::new()), tap: Mutex::new(VecDeque::new()), rec: Mutex::new(None),
    })
}

fn register(f: Arc<Feed>) -> Option<Arc<Feed>> {
    let m = MIXER.get()?;
    if let Ok(mut v) = m.feeds.lock() { v.push((Arc::downgrade(&f), 0.0)); }
    Some(f)
}

/// un feed nuovo per un player NDI (None = audio spento)
pub fn new_feed() -> Option<Arc<Feed>> {
    MIXER.get()?;
    register(Arc::new(Feed::new()))
}

/// un feed a tempo per l'audio di un video. Verso la Console c'e' sempre, anche da spento: cosi'
/// accenderlo si sente subito, senza riaprire il video
pub fn new_clip_feed() -> Option<Arc<Feed>> {
    MIXER.get()?;
    register(Arc::new(Feed::new_timed(From::Clip, if is_local() { LEAD } else { LEAD_CON })))
}

/// un feed a tempo per un cue audio o una traccia audio (None = spenti verso la Console: il file non si apre)
pub fn new_track_feed() -> Option<Arc<Feed>> {
    MIXER.get()?;
    if !tracks_on() { return None; }
    register(Arc::new(Feed::new_timed(From::Track, if is_local() { LEAD } else { LEAD_CON })))
}

/// cue audio e tracce audio si sentono
pub fn tracks_on() -> bool { is_local() || CON_TRACKS.load(Ordering::Relaxed) }

/// audio dei file verso la Console: cosa passa
pub fn set_console(clips: Option<bool>, tracks: Option<bool>) {
    if let Some(b) = clips { CON_CLIPS.store(b, Ordering::Relaxed); }
    if let Some(b) = tracks { CON_TRACKS.store(b, Ordering::Relaxed); }
}

/// audio dei file verso la Console: stato per la Regia (None = il motore suona lui, o audio spento)
pub fn console_state() -> Option<serde_json::Value> {
    let m = MIXER.get().filter(|m| matches!(m.out, Out::Vban { .. }))?;
    let pk = f32::from_bits(m.peak_out.load(Ordering::Relaxed));
    Some(serde_json::json!({ "clips": CON_CLIPS.load(Ordering::Relaxed), "tracks": CON_TRACKS.load(Ordering::Relaxed), "peak": (pk * 1000.0).round() / 1000.0 }))
}

/// il motore suona lui (uscita locale)
pub fn is_local() -> bool {
    MIXER.get().is_some_and(|m| matches!(m.out, Out::Local))
}

/// stato per /state: destinazione, nome, pacchetti mandati, feed vivi, picco dei feed (prima del guadagno)
pub fn status() -> Option<(String, String, u64, usize, f32)> {
    let m = MIXER.get()?;
    let (live, peak) = m.feeds.lock().map(|v| v.iter().filter_map(|(w, _)| w.upgrade()).fold((0, 0f32), |(n, p), f| (n + 1, p.max(f.take_peak())))).unwrap_or((0, 0.0));
    let (to, name) = match &m.out {
        Out::Vban { target, name } => (target.to_string(), name.clone()),
        Out::Local => ("locale".to_string(), m.dev_open.lock().map(|d| d.clone()).unwrap_or_default()),
    };
    Some((to, name, m.sent.load(Ordering::Relaxed), live, peak))
}

/// uscita locale: stato per l'interfaccia (schede, scheda voluta e aperta, errore, volume, ascolto, picco)
pub fn local_state() -> Option<serde_json::Value> {
    let m = MIXER.get().filter(|m| matches!(m.out, Out::Local))?;
    let pk = f32::from_bits(m.peak_out.load(Ordering::Relaxed));
    Some(serde_json::json!({
        "devices": *m.devices.lock().ok()?, "device": *m.device.lock().ok()?, "open": *m.dev_open.lock().ok()?, "err": *m.dev_err.lock().ok()?,
        "vol": (f32::from_bits(m.vol.load(Ordering::Relaxed)) * 100.0).round() / 100.0, "mon": m.mon.load(Ordering::Relaxed), "peak": (pk * 1000.0).round() / 1000.0,
        "feeds": m.feeds.lock().map(|v| v.iter().filter(|(w, _)| w.strong_count() > 0).count()).unwrap_or(0), "blocks": m.sent.load(Ordering::Relaxed),
    }))
}

/// uscita locale: scheda ("" = predefinita), volume, ascolto
pub fn set_local(device: Option<&str>, vol: Option<f64>, mon: Option<bool>) {
    let Some(m) = MIXER.get().filter(|m| matches!(m.out, Out::Local)) else { return };
    if let Some(d) = device {
        let mut cur = m.device.lock().unwrap();
        if *cur != d {
            *cur = d.to_string();
            m.dev_gen.fetch_add(1, Ordering::SeqCst);
        }
    }
    if let Some(v) = vol { m.vol.store((v.clamp(0.0, 2.0) as f32).to_bits(), Ordering::Relaxed); }
    if let Some(b) = mon { m.mon.store(b, Ordering::Relaxed); }
}

/// uscita locale: rilegge l'elenco delle schede (in un thread)
pub fn scan_devices() {
    let Some(m) = MIXER.get().filter(|m| matches!(m.out, Out::Local)).cloned() else { return };
    let _ = std::thread::Builder::new().name("schede audio".into()).spawn(move || {
        let l = list_devices();
        if let Ok(mut d) = m.devices.lock() { *d = l; }
    });
}

/// copia mono del mix locale per l'analisi: prende fino a `n` campioni (48 kHz)
/// il mix per la registrazione: blocchi stereo (48 kHz, interleaved) finche' il ricevitore vive.
/// None se il motore non suona lui (in show l'audio si registra dalla scheda di Windows)
pub fn rec_tap() -> Option<std::sync::mpsc::Receiver<Vec<f32>>> {
    let m = MIXER.get().filter(|m| matches!(m.out, Out::Local))?;
    // ~2 s di coda: se chi registra resta indietro si perdono blocchi, il mix non si ferma
    let (tx, rx) = std::sync::mpsc::sync_channel(750);
    *m.rec.lock().unwrap() = Some(tx);
    Some(rx)
}

fn rec_feed(m: &Mixer, out: &[f32]) {
    if let Ok(mut r) = m.rec.lock() {
        if let Some(tx) = r.as_ref() {
            if let Err(std::sync::mpsc::TrySendError::Disconnected(_)) = tx.try_send(out.to_vec()) { *r = None; }
        }
    }
}

pub fn tap_take(n: usize) -> Vec<f32> {
    let Some(m) = MIXER.get() else { return Vec::new() };
    let Ok(mut t) = m.tap.lock() else { return Vec::new() };
    let k = n.min(t.len());
    t.drain(..k).collect()
}

/// pacchetto VBAN: PCM float 32, 48 kHz, stereo
pub fn packet(name: &str, counter: u32, s: &[f32]) -> Vec<u8> {
    let frames = s.len() / 2;
    let mut p = Vec::with_capacity(28 + s.len() * 4);
    p.extend_from_slice(b"VBAN");
    p.push(3); // 48000 nella tabella delle frequenze VBAN
    p.push((frames - 1) as u8);
    p.push(1); // 2 canali
    p.push(0x04); // float 32, codec PCM
    let mut n = [0u8; 16];
    for (d, b) in n.iter_mut().zip(name.bytes().filter(|b| b.is_ascii_graphic() || *b == b' ')) { *d = b; }
    p.extend_from_slice(&n);
    p.extend_from_slice(&counter.to_le_bytes());
    for v in s { p.extend_from_slice(&v.clamp(-1.0, 1.0).to_le_bytes()); }
    p
}

/// mescola un pacchetto: somma dei feed col guadagno in rampa dal pacchetto prima. `con` = verso la
/// Console: NDI a legge quadratica come le sue strisce, i file lineari (un set suona uguale nella
/// Standalone) e solo se accesi. None = niente da mandare
fn mix(feeds: &mut Vec<(Weak<Feed>, f32)>, out: &mut [f32], tmp: &mut [f32], con: bool) -> Option<()> {
    feeds.retain(|(w, _)| w.strong_count() > 0);
    out.fill(0.0);
    if feeds.is_empty() { return None; }
    let mut any = false;
    for (w, last) in feeds.iter_mut() {
        let Some(f) = w.upgrade() else { continue };
        let on = !con || f.con_on();
        let g = if on { f.gain() } else { 0.0 };
        any |= on || *last > 0.0;
        let sq = con && !f.is_timed();
        if g <= 0.0 && *last <= 0.0 && !f.is_timed() {
            // muto: la coda si consuma lo stesso (niente ritardo che si accumula)
            f.take(tmp);
            continue;
        }
        f.take(tmp);
        for i in 0..FRAMES {
            let k = *last + (g - *last) * (i + 1) as f32 / FRAMES as f32;
            let k = if sq { k * k } else { k };
            out[i * 2] += tmp[i * 2] * k;
            out[i * 2 + 1] += tmp[i * 2 + 1] * k;
        }
        *last = g;
    }
    any.then_some(())
}

/// un blocco stereo steso su `n` frame (interpolazione lineare)
pub fn stretch(b: &[f32], n: usize) -> Vec<f32> {
    let m = b.len() / 2;
    if n == m || m < 2 || n < 2 { return b.to_vec(); }
    let mut o = Vec::with_capacity(n * 2);
    for i in 0..n {
        let p = i as f64 * (m - 1) as f64 / (n - 1) as f64;
        let j = (p as usize).min(m - 2);
        let x = (p - j as f64) as f32;
        for c in 0..2 { o.push(b[j * 2 + c] + (b[j * 2 + 2 + c] - b[j * 2 + c]) * x); }
    }
    o
}

/// "127.0.0.1:6981" o "6981" -> indirizzo
pub fn parse_target(s: &str) -> anyhow::Result<SocketAddr> {
    let s = s.trim();
    if let Ok(p) = s.parse::<u16>() { return Ok(SocketAddr::from(([127, 0, 0, 1], p))); }
    s.to_socket_addrs()?.next().ok_or_else(|| anyhow::anyhow!("indirizzo non valido: {s}"))
}

/// accende l'invio VBAN (una volta, all'avvio)
pub fn start(target: SocketAddr, name: &str) -> anyhow::Result<()> {
    let sock = UdpSocket::bind(("0.0.0.0", 0))?;
    let m = mixer_new(Out::Vban { target, name: name.chars().take(16).collect() });
    MIXER.set(m.clone()).map_err(|_| anyhow::anyhow!("audio gia' avviato"))?;
    std::thread::Builder::new().name("audio NDI".into()).spawn(move || {
        let Out::Vban { target, name } = &m.out else { return };
        let mut out = vec![0f32; FRAMES * 2];
        let mut tmp = vec![0f32; FRAMES * 2];
        let mut counter = 0u32;
        let mut t0 = Instant::now();
        let mut done = 0u64;
        // picco in uscita, che scende piano come nell'uscita locale
        let mut hold = 0f32;
        loop {
            std::thread::sleep(Duration::from_millis(2));
            let due = (t0.elapsed().as_secs_f64() * RATE as f64) as u64;
            if due > done + RATE as u64 / 5 {
                // fermo per piu' di 200 ms (PC sospeso, debugger): si riparte da adesso
                t0 = Instant::now();
                done = 0;
                continue;
            }
            while done + FRAMES as u64 <= due {
                done += FRAMES as u64;
                let has = { let Ok(mut f) = m.feeds.lock() else { break }; mix(&mut f, &mut out, &mut tmp, true).is_some() };
                hold = out.iter().fold(0f32, |p, x| p.max(x.abs())).min(2.0).max(hold * 0.995);
                m.peak_out.store(if hold < 1e-4 { 0f32 } else { hold }.to_bits(), Ordering::Relaxed);
                if !has { continue; }
                let _ = sock.send_to(&packet(name, counter, &out), *target);
                counter = counter.wrapping_add(1);
                m.sent.fetch_add(1, Ordering::Relaxed);
            }
        }
    })?;
    Ok(())
}

/// accende l'uscita locale (Regia Standalone): `device` = nome della scheda, "" = predefinita
pub fn start_local(device: &str) -> anyhow::Result<()> {
    use gstreamer as gst;
    gst::init()?;
    let m = mixer_new(Out::Local);
    *m.device.lock().unwrap() = device.to_string();
    MIXER.set(m.clone()).map_err(|_| anyhow::anyhow!("audio gia' avviato"))?;
    scan_devices();
    std::thread::Builder::new().name("audio uscita".into()).spawn(move || local_loop(m))?;
    Ok(())
}

/// nome di una scheda in cpal e in GStreamer (elenco della Regia): possono avere in piu' il driver
#[cfg(windows)]
fn same_card(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_lowercase(), b.trim().to_lowercase());
    !a.is_empty() && !b.is_empty() && (a == b || a.starts_with(&b) || b.starts_with(&a))
}

/// schede di uscita (WASAPI se ci sono, senza doppioni)
fn list_devices() -> Vec<String> {
    use gstreamer as gst;
    use gstreamer::prelude::*;
    let mon = gst::DeviceMonitor::new();
    mon.add_filter(Some("Audio/Sink"), None);
    if mon.start().is_err() { return Vec::new(); }
    let devs = mon.devices();
    mon.stop();
    let api = |d: &gst::Device| d.properties().and_then(|p| p.get::<String>("device.api").ok()).unwrap_or_default();
    let has2 = devs.iter().any(|d| api(d) == "wasapi2");
    let mut out: Vec<String> = Vec::new();
    for d in devs.iter().filter(|d| !has2 || api(d) == "wasapi2") {
        let n = d.display_name().to_string();
        if !out.contains(&n) { out.push(n); }
    }
    // driver ASIO dal registro (caricarli per elencarli disturberebbe quello in uso)
    for n in asio_drivers() { out.push(format!("asio:{n}")); }
    out
}

#[cfg(windows)]
fn asio_drivers() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    let mut names = Vec::new();
    for key in ["HKLM\\SOFTWARE\\ASIO", "HKLM\\SOFTWARE\\WOW6432Node\\ASIO"] {
        // CREATE_NO_WINDOW: niente console che lampeggia
        let Ok(o) = std::process::Command::new("reg").args(["query", key]).creation_flags(0x0800_0000).output() else { continue };
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some(i) = line.to_uppercase().find("\\ASIO\\") {
                let n = line[i + 6..].trim().to_string();
                if !n.is_empty() && !names.contains(&n) { names.push(n); }
            }
        }
    }
    names
}
#[cfg(not(windows))]
fn asio_drivers() -> Vec<String> { Vec::new() }

/// un blocco del mix per l'uscita locale: analisi, registrazione, volume, picco, ascolto
fn local_block(m: &Mixer, out: &mut [f32], tmp: &mut [f32], hold: &mut f32) {
    if let Ok(mut f) = m.feeds.lock() { mix(&mut f, out, tmp, false); } else { out.fill(0.0); }
    rec_feed(m, out);
    // copia per l'analisi (mono, prima del volume generale), al massimo 1 s
    if let Ok(mut t) = m.tap.lock() {
        for i in 0..FRAMES { t.push_back((out[i * 2] + out[i * 2 + 1]) * 0.5); }
        let over = t.len().saturating_sub(RATE as usize);
        if over > 0 { t.drain(..over); }
    }
    let v = f32::from_bits(m.vol.load(Ordering::Relaxed));
    let mut pk = 0f32;
    for x in out.iter_mut() {
        *x *= v;
        pk = pk.max(x.abs());
    }
    *hold = pk.min(2.0).max(*hold * 0.995);
    m.peak_out.store(hold.to_bits(), Ordering::Relaxed);
    if !m.mon.load(Ordering::Relaxed) { out.fill(0.0); }
    m.sent.fetch_add(1, Ordering::Relaxed);
}

/// uscita diretta sulla scheda (cpal): la callback chiede i campioni e il mix si fa li', a blocchi da
/// FRAMES, sui primi due canali; gli altri restano muti. A 48 kHz. `asio`: driver ASIO; se no una
/// scheda di Windows (WASAPI), "" = la predefinita (se cambia, si riapre su quella nuova).
/// Dal 27/12/2026 anche per WASAPI: wasapi2sink teneva una coda di ~0,5 s che cresceva, e il suono
/// usciva in ritardo sull'immagine.
/// Ok quando cambia la scheda scelta o il driver si ferma (si riprova); Err se non si apre.
#[cfg(windows)]
fn card_run(m: &Arc<Mixer>, name: &str, g: u64, asio: bool) -> Result<(), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let api = if asio { "ASIO" } else { "WASAPI" };
    let host = cpal::host_from_id(if asio { cpal::HostId::Asio } else { cpal::HostId::Wasapi }).map_err(|e| format!("{api}: {e}"))?;
    let dname = |d: &cpal::Device| d.description().map(|n| n.to_string()).unwrap_or_default();
    let want = name.to_lowercase();
    // devices() e non output_devices(): alcuni driver (Realtek ASIO) non dicono le frequenze finche'
    // non suonano e cpal li toglie dalle uscite. Si caricano in fila fino a quello voluto
    let dev = if !asio {
        let d = if name.is_empty() { host.default_output_device() } else { host.output_devices().map_err(|e| format!("{api}: {e}"))?.find(|d| same_card(&dname(d), name)) };
        d.ok_or_else(|| if name.is_empty() { "nessuna uscita audio".to_string() } else { format!("scheda \"{name}\" non trovata") })?
    } else { host.devices().map_err(|e| format!("{api}: {e}"))?
        .find(|d| d.description().map(|n| n.to_string().to_lowercase().contains(&want)).unwrap_or(false))
        .ok_or_else(|| {
            // installato ma non si avvia: di solito la scheda non e' collegata (il driver resta nel
            // registro anche senza scheda) oppure la usa gia' un'altra app
            if asio_drivers().iter().any(|n| n.to_lowercase() == want) {
                format!("il driver ASIO \"{name}\" non si avvia: la scheda e' collegata e accesa? Non deve usarla un'altra app")
            } else {
                format!("driver ASIO \"{name}\" non installato")
            }
        })? };
    let opened = dname(&dev);
    let label = if asio { format!("ASIO {}", if opened.is_empty() { name } else { &opened }) } else if name.is_empty() { "uscita predefinita".into() } else { name.to_string() };
    // 48 kHz: dalle configurazioni dichiarate, se no dalla predefinita del driver (cpal imposta la
    // frequenza all'apertura)
    // il primo formato che sappiamo scrivere (float, 32 bit, 16 bit), se si puo' stereo
    let rank = |c: &cpal::SupportedStreamConfigRange| {
        let f = match c.sample_format() { cpal::SampleFormat::F32 => 0, cpal::SampleFormat::I32 => 1, cpal::SampleFormat::I16 => 2, _ => return None };
        (c.min_sample_rate() <= RATE && RATE <= c.max_sample_rate() && c.channels() >= 1).then_some((!asio && c.channels() != 2, f))
    };
    let (format, cfg) = match dev.supported_output_configs().ok().and_then(|it| it.filter_map(|c| rank(&c).map(|r| (r, c))).min_by_key(|x| x.0).map(|x| x.1)) {
        Some(c) => (c.sample_format(), c.with_sample_rate(RATE).config()),
        // una scheda di Windows a un'altra frequenza: la converte GStreamer (open_out)
        None if !asio => return Err(format!("{label}: non va a 48 kHz")),
        None => {
            let d = dev.default_output_config().map_err(|e| format!("{label}: nessuna uscita ({e})"))?;
            if d.channels() == 0 { return Err(format!("{label}: nessuna uscita")); }
            (d.sample_format(), cpal::StreamConfig { channels: d.channels(), sample_rate: RATE, buffer_size: cpal::BufferSize::Default })
        }
    };
    let ch = (cfg.channels as usize).max(1);
    let mm = m.clone();
    let mut pend: VecDeque<f32> = VecDeque::with_capacity(8192);
    let (mut out, mut tmp, mut hold) = (vec![0f32; FRAMES * 2], vec![0f32; FRAMES * 2], 0f32);
    let mut body = move |data: &mut [f32]| {
        let frames = data.len() / ch;
        while pend.len() < frames * 2 {
            local_block(&mm, &mut out, &mut tmp, &mut hold);
            pend.extend(out.iter().map(|x| x.clamp(-1.0, 1.0)));
        }
        for f in data.chunks_mut(ch) {
            let (l, r) = (pend.pop_front().unwrap_or(0.0), pend.pop_front().unwrap_or(0.0));
            f.fill(0.0);
            f[0] = l;
            if f.len() > 1 { f[1] = r; }
        }
    };
    let failed = Arc::new(AtomicBool::new(false));
    let fl = failed.clone();
    let on_err = move |_e: cpal::Error| fl.store(true, Ordering::Relaxed);
    fn conv<T: cpal::SizedSample + cpal::FromSample<f32>>(dev: &cpal::Device, cfg: cpal::StreamConfig, mut body: impl FnMut(&mut [f32]) + Send + 'static, on_err: impl FnMut(cpal::Error) + Send + 'static) -> Result<cpal::Stream, cpal::Error> {
        let mut scratch: Vec<f32> = Vec::with_capacity(16384);
        dev.build_output_stream(cfg, move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            scratch.resize(data.len(), 0.0);
            body(&mut scratch);
            for (d, s) in data.iter_mut().zip(scratch.iter()) { *d = T::from_sample(*s); }
        }, on_err, None)
    }
    let stream = match format {
        cpal::SampleFormat::F32 => dev.build_output_stream(cfg, move |data: &mut [f32], _: &cpal::OutputCallbackInfo| body(data), on_err, None),
        cpal::SampleFormat::I32 => conv::<i32>(&dev, cfg, body, on_err),
        cpal::SampleFormat::I16 => conv::<i16>(&dev, cfg, body, on_err),
        f => return Err(format!("{label}: formato {f:?} non gestito")),
    }.map_err(|e| format!("{label}: {e}"))?;
    stream.play().map_err(|e| format!("{label}: {e}"))?;
    // su una scheda di Windows al posto di un driver ASIO che non parte: il motivo resta scritto
    *m.dev_err.lock().unwrap() = m.asio_note.lock().unwrap().clone();
    *m.dev_open.lock().unwrap() = label;
    let mut look = Instant::now();
    while m.dev_gen.load(Ordering::SeqCst) == g && !failed.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(20));
        // la predefinita di Windows e' cambiata: si va su quella nuova
        if !asio && name.is_empty() && look.elapsed() > Duration::from_secs(2) {
            look = Instant::now();
            if host.default_output_device().map(|d| dname(&d)).is_some_and(|n| n != opened) { break; }
        }
    }
    drop(stream);
    if failed.load(Ordering::Relaxed) {
        *m.dev_err.lock().unwrap() = if asio { "il driver ASIO si e' fermato: riprovo" } else { "la scheda audio si e' fermata: riprovo" }.into();
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(())
}
#[cfg(not(windows))]
fn card_run(_m: &Arc<Mixer>, _name: &str, _g: u64, _asio: bool) -> Result<(), String> { Err("solo su Windows".into()) }

/// la pipeline d'uscita per una scheda: appsrc (il nostro mix) -> scheda
fn open_out(device: &str) -> anyhow::Result<(gstreamer::Pipeline, gstreamer_app::AppSrc, String)> {
    use gstreamer as gst;
    use gstreamer::prelude::*;
    use gstreamer_app as gst_app;
    let (sink, label) = if device.is_empty() {
        let s = gst::ElementFactory::make("wasapi2sink").build().or_else(|_| gst::ElementFactory::make("autoaudiosink").build())?;
        (s, "uscita predefinita".to_string())
    } else {
        let mon = gst::DeviceMonitor::new();
        mon.add_filter(Some("Audio/Sink"), None);
        mon.start()?;
        let devs = mon.devices();
        mon.stop();
        let api = |d: &gst::Device| d.properties().and_then(|p| p.get::<String>("device.api").ok()).unwrap_or_default();
        let d = devs.iter().filter(|d| d.display_name() == device).max_by_key(|d| api(d) == "wasapi2").ok_or_else(|| anyhow::anyhow!("scheda \"{device}\" non trovata"))?;
        (d.create_element(None)?, device.to_string())
    };
    // poco anticipo: 40 ms di buffer nella scheda
    for (k, v) in [("low-latency", "true"), ("buffer-time", "40000"), ("latency-time", "10000"), ("sync", "false")] {
        if sink.find_property(k).is_some() { sink.set_property_from_str(k, v); }
    }
    let caps = gst::Caps::builder("audio/x-raw").field("format", "F32LE").field("layout", "interleaved").field("rate", RATE as i32).field("channels", 2i32).build();
    // niente tempi sui blocchi: il mix e' gia' continuo. Col tempo d'arrivo la scheda si riallineava
    // da sola ogni ~5 s buttando ~60 ms di suono (visto sulla touring il 27/12/2026)
    let src = gst_app::AppSrc::builder().caps(&caps).format(gst::Format::Time).is_live(true).do_timestamp(false).block(true).max_bytes((FRAMES * 8 * 6) as u64).build();
    let conv = gst::ElementFactory::make("audioconvert").build()?;
    let res = gst::ElementFactory::make("audioresample").build()?;
    let p = gst::Pipeline::new();
    p.add_many([src.upcast_ref(), &conv, &res, &sink])?;
    gst::Element::link_many([src.upcast_ref(), &conv, &res, &sink])?;
    p.set_state(gst::State::Playing)?;
    Ok((p, src, label))
}

fn local_loop(m: Arc<Mixer>) {
    use gstreamer as gst;
    use gstreamer::prelude::*;
    let mut out = vec![0f32; FRAMES * 2];
    let mut tmp = vec![0f32; FRAMES * 2];
    // picco in uscita che scende piano (~ -16 dB al secondo): chi legge lo stato non lo azzera
    let mut hold = 0f32;
    loop {
        let g = m.dev_gen.load(Ordering::SeqCst);
        let mut dev = m.device.lock().unwrap().clone();
        // driver ASIO: "asio:NOME"; se non si apre, la predefinita di Windows con l'errore
        let mut asio_err = None;
        if let Some(name) = dev.strip_prefix("asio:").map(|n| n.trim().to_string()) {
            // in un thread nuovo: i driver ASIO vogliono COM in un appartamento a thread singolo,
            // questo thread l'ha gia' avviato GStreamer (wasapi2) in multithread
            let mm = m.clone();
            let r = std::thread::Builder::new().name("audio asio".into()).spawn(move || card_run(&mm, &name, g, true))
                .map_err(|e| e.to_string()).and_then(|h| h.join().unwrap_or_else(|_| Err("ASIO: errore nel driver".into())));
            match r {
                Ok(()) => continue,
                Err(e) => { asio_err = Some(e); dev = String::new(); }
            }
        }
        // scheda di Windows: diretta. Se non si puo' (non va a 48 kHz, non c'e') resta la via di prima
        let (mm, name) = (m.clone(), dev.clone());
        let keep = asio_err.clone();
        let r = std::thread::Builder::new().name("audio scheda".into()).spawn(move || {
            if let Some(e) = keep { *mm.asio_note.lock().unwrap() = e; }
            let r = card_run(&mm, &name, g, false);
            mm.asio_note.lock().unwrap().clear();
            r
        }).map_err(|e| e.to_string()).and_then(|h| h.join().unwrap_or_else(|_| Err("errore nella scheda".into())));
        match r {
            Ok(()) => continue,
            Err(e) => eprintln!("audio: {e}, passo da GStreamer"),
        }
        let opened = open_out(&dev).or_else(|e| {
            // scheda scelta che non c'e' (staccata): si va sulla predefinita, con l'errore
            if dev.is_empty() { Err(e) } else { *m.dev_err.lock().unwrap() = e.to_string(); open_out("") }
        });
        let (p, src, label) = match opened {
            Ok(x) => x,
            Err(e) => {
                *m.dev_err.lock().unwrap() = e.to_string();
                *m.dev_open.lock().unwrap() = String::new();
                // senza scheda il mix gira lo stesso (le code non si riempiono)
                let t0 = Instant::now();
                while t0.elapsed() < Duration::from_secs(2) && m.dev_gen.load(Ordering::SeqCst) == g {
                    std::thread::sleep(Duration::from_millis(3));
                    if let Ok(mut f) = m.feeds.lock() { mix(&mut f, &mut out, &mut tmp, false); }
                    rec_feed(&m, &out);
                }
                continue;
            }
        };
        match asio_err.take() {
            Some(e) => *m.dev_err.lock().unwrap() = e,
            None => if label == dev || dev.is_empty() { m.dev_err.lock().unwrap().clear(); },
        }
        *m.dev_open.lock().unwrap() = label;
        let bus = p.bus();
        while m.dev_gen.load(Ordering::SeqCst) == g {
            local_block(&m, &mut out, &mut tmp, &mut hold);
            let bytes: Vec<u8> = out.iter().flat_map(|x| x.clamp(-1.0, 1.0).to_le_bytes()).collect();
            if src.push_buffer(gst::Buffer::from_slice(bytes)).is_err() { break; }
            if bus.as_ref().and_then(|b| b.pop_filtered(&[gst::MessageType::Error])).is_some() {
                *m.dev_err.lock().unwrap() = "la scheda audio si e' fermata".into();
                std::thread::sleep(Duration::from_secs(1));
                break;
            }
        }
        let _ = p.set_state(gst::State::Null);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pacchetto_vban_float() {
        let s: Vec<f32> = (0..FRAMES * 2).map(|i| i as f32 / 1000.0 - 0.1).collect();
        let p = packet("Video", 7, &s);
        assert_eq!(p.len(), 28 + FRAMES * 8);
        assert_eq!((&p[0..4], p[4], p[5], p[6], p[7]), (&b"VBAN"[..], 3, 127, 1, 4));
        assert_eq!(&p[8..13], b"Video");
        assert_eq!(u32::from_le_bytes([p[24], p[25], p[26], p[27]]), 7);
        assert_eq!(f32::from_le_bytes([p[28], p[29], p[30], p[31]]), -0.1);
    }

    #[test]
    fn mescola_col_guadagno_e_tiene_la_coda() {
        let a = Arc::new(Feed::new());
        let b = Arc::new(Feed::new());
        let mut feeds = vec![(Arc::downgrade(&a), 1.0), (Arc::downgrade(&b), 0.5)];
        a.set_gain(1.0);
        b.set_gain(0.5);
        a.push(&vec![0.5; TARGET * 2]);
        b.push(&vec![0.4; TARGET * 2]);
        let (mut out, mut tmp) = (vec![0f32; FRAMES * 2], vec![0f32; FRAMES * 2]);
        mix(&mut feeds, &mut out, &mut tmp, true).unwrap();
        // 0.5 * 1^2 + 0.4 * 0.5^2 = 0.6 (fader a legge quadratica, come le strisce della Console)
        assert!(out.iter().all(|v| (v - 0.6).abs() < 1e-5), "{}", out[0]);
        assert!((a.take_peak() - 0.5).abs() < 1e-6);
        // sorgente piu' veloce del PC: la coda sale oltre la fascia e si legge un frame in piu'
        a.push(&vec![0.5; (TARGET + BAND * 2) * 2]);
        let before = a.ring.lock().unwrap().len() / 2;
        a.take(&mut tmp);
        assert_eq!(before - a.ring.lock().unwrap().len() / 2, FRAMES + 1);
        // feed chiuso (player fermato): esce dal mix; nessun feed = niente pacchetti
        drop(a);
        drop(b);
        assert!(mix(&mut feeds, &mut out, &mut tmp, true).is_none());
        assert!(feeds.is_empty());
    }

    #[test]
    fn aspetta_il_livello_prima_di_suonare() {
        let f = Feed::new();
        f.push(&vec![0.3; FRAMES * 4]);
        let mut tmp = vec![1f32; FRAMES * 2];
        f.take(&mut tmp);
        assert!(tmp.iter().all(|v| *v == 0.0), "sotto il livello: silenzio");
        f.push(&vec![0.3; TARGET * 2]);
        f.take(&mut tmp);
        assert!(tmp.iter().all(|v| (*v - 0.3).abs() < 1e-6));
    }

    #[test]
    fn feed_a_tempo_segue_il_canale() {
        let f = Feed::new_timed(From::Track, LEAD);
        // 2 s di audio: il campione vale il suo tempo nel file
        let s: Vec<f32> = (0..RATE as usize * 2).flat_map(|i| { let v = i as f32 / RATE as f32; [v, v] }).collect();
        f.push_at(10.0, &s);
        let mut tmp = vec![0f32; FRAMES * 2];
        // senza tempo o in pausa: silenzio e niente consumato
        f.take(&mut tmp);
        assert!(tmp.iter().all(|v| *v == 0.0));
        f.set_clock(10.5, 1.0, true);
        f.take(&mut tmp);
        assert!(tmp.iter().all(|v| *v == 0.0));
        // in corsa a 10,5 s: salta al punto giusto (piu' l'anticipo dell'uscita)
        f.set_clock(10.5, 1.0, false);
        f.take(&mut tmp);
        let z = FRAMES * 2 - 1; // il primo blocco entra in rampa
        assert!((tmp[z] - (0.5 + LEAD as f32)).abs() < 0.01, "{}", tmp[z]);
        // seek indietro nel file: i campioni nuovi rimpiazzano la coda
        f.push_at(3.0, &s[..RATE as usize]);
        let (_, head, end, _) = f.timing();
        assert!((head - 3.0).abs() < 1e-9 && (end - 3.5).abs() < 1e-6);
        // campioni ancora avanti rispetto al canale: si aspetta
        f.set_clock(2.0, 1.0, false);
        f.take(&mut tmp);
        assert!(tmp.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn feed_a_tempo_non_stona() {
        // 440 Hz: dalla partenza in poi l'altezza e' giusta e l'onda non ha scatti
        let f = Feed::new_timed(From::Track, LEAD_CON);
        let w = std::f64::consts::TAU * 440.0 / RATE as f64;
        f.push_at(0.0, &(0..RATE as usize).flat_map(|i| { let v = (i as f64 * w).sin() as f32; [v, v] }).collect::<Vec<_>>());
        let mut tmp = vec![0f32; FRAMES * 2];
        let mut all = Vec::new();
        for k in 0..60 {
            // il tempo del motore, come se il pacchetto k partisse adesso
            // con le irregolarita' di una scheda vera: blocchi a gruppi, +-40 ms
            let balla = if k == 0 { 0.0 } else { [0.0, 0.04, -0.03, 0.06, -0.04][k % 5] };
            f.set_clock(k as f64 * FRAMES as f64 / RATE as f64 + balla, 1.0, false);
            f.take(&mut tmp);
            all.extend(tmp.iter().step_by(2).copied());
        }
        let zeri: Vec<usize> = (1..all.len()).filter(|&i| all[i - 1] < 0.0 && all[i] >= 0.0).collect();
        let hz = (zeri.len() - 1) as f64 * RATE as f64 / (zeri[zeri.len() - 1] - zeri[0]) as f64;
        assert!((hz - 440.0).abs() < 2.5, "{hz}");
        assert!(all.windows(2).all(|p| (p[1] - p[0]).abs() < 0.07), "scatti nell'onda");
    }

    #[test]
    fn allunga_un_blocco() {
        let b: Vec<f32> = (0..FRAMES).flat_map(|i| [i as f32, -(i as f32)]).collect();
        for n in [FRAMES - 3, FRAMES, FRAMES + 3] {
            let o = stretch(&b, n);
            assert_eq!(o.len(), n * 2);
            assert_eq!((o[0], o[n * 2 - 2], o[n * 2 - 1]), (0.0, FRAMES as f32 - 1.0, 1.0 - FRAMES as f32));
        }
    }

    #[test]
    fn file_verso_la_console_solo_se_accesi() {
        let clip = Arc::new(Feed::new_timed(From::Clip, LEAD));
        let mut feeds = vec![(Arc::downgrade(&clip), 0.0)];
        clip.push_at(0.0, &vec![0.8; RATE as usize * 2]);
        clip.set_clock(0.2, 1.0, false);
        clip.set_gain(0.5);
        let (mut out, mut tmp) = (vec![0f32; FRAMES * 2], vec![0f32; FRAMES * 2]);
        // spento: niente pacchetti alla Console
        set_console(Some(false), Some(true));
        assert!(mix(&mut feeds, &mut out, &mut tmp, true).is_none());
        // acceso: si sente subito, a legge lineare (0,8 x 0,5) come nella Standalone
        set_console(Some(true), None);
        mix(&mut feeds, &mut out, &mut tmp, true).unwrap();
        mix(&mut feeds, &mut out, &mut tmp, true).unwrap();
        assert!((out[0] - 0.4).abs() < 1e-5, "{}", out[0]);
        // rispento: un ultimo pacchetto in discesa (niente scatto), poi piu' niente
        set_console(Some(false), Some(false));
        mix(&mut feeds, &mut out, &mut tmp, true).unwrap();
        assert!(out[FRAMES * 2 - 1].abs() < 1e-5);
        assert!(mix(&mut feeds, &mut out, &mut tmp, true).is_none());
        // sulla scheda (Standalone) gli interruttori non contano
        assert!(mix(&mut feeds, &mut out, &mut tmp, false).is_some());
    }

    #[test]
    fn indirizzo() {
        assert_eq!(parse_target("6981").unwrap().to_string(), "127.0.0.1:6981");
        assert_eq!(parse_target("192.168.1.10:6990").unwrap().to_string(), "192.168.1.10:6990");
    }
}
