//! Audio delle sorgenti NDI verso il motore audio (docs/motore-video.md, "Audio NDI").
//!
//! Il motore video non suona niente: l'audio dei canali NDI si mescola qui e parte come flusso
//! VBAN (default "Video" su 127.0.0.1:6981) verso gaia-audio, che lo mette nella Console come
//! striscia VIDEO con fader suo. Cosi' l'audio passa sempre dal motore audio (master, limitatore,
//! copia per le luci), come dice il contratto.
//!
//! Ogni player NDI ha un `Feed`: GStreamer ci mette i campioni (48 kHz stereo float) e il motore
//! ci scrive il guadagno, che segue l'immagine (fader del canale, bus A/B col crossfader, master,
//! blackout): si sente cio' che si vede. Il thread di invio va a orologio (48 kHz di tempo reale),
//! prende 128 frame da ogni feed, li somma col guadagno (rampa lungo il pacchetto: niente click)
//! e manda un pacchetto. Senza feed vivi non manda niente: nel motore audio la striscia tace.
//! La deriva fra l'orologio della sorgente NDI e quello del PC si corregge togliendo o
//! ripetendo un frame per pacchetto quando la coda esce dalla sua fascia.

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

pub struct Feed {
    ring: Mutex<VecDeque<f32>>,
    gain: AtomicU32,
    primed: AtomicBool,
    peak: AtomicU32,
}

impl Feed {
    fn new() -> Self {
        Feed { ring: Mutex::new(VecDeque::with_capacity(MAX * 2)), gain: AtomicU32::new(0f32.to_bits()), primed: AtomicBool::new(false), peak: AtomicU32::new(0) }
    }

    /// campioni stereo interleaved a 48 kHz (dal thread di GStreamer)
    pub fn push(&self, s: &[f32]) {
        let Ok(mut r) = self.ring.lock() else { return };
        r.extend(s.iter().copied());
        let over = r.len().saturating_sub(MAX * 2);
        if over > 0 { r.drain(..over + over % 2); }
    }

    /// guadagno 0..1 (dal motore, a ogni frame video)
    pub fn set_gain(&self, g: f32) { self.gain.store(g.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed); }
    pub fn gain(&self) -> f32 { f32::from_bits(self.gain.load(Ordering::Relaxed)) }

    /// picco dall'ultima lettura (prima del guadagno)
    pub fn take_peak(&self) -> f32 { f32::from_bits(self.peak.swap(0, Ordering::Relaxed)) }

    /// FRAMES frame in `out` (stereo); silenzio finche' la coda non arriva al livello giusto
    fn take(&self, out: &mut [f32]) {
        out.fill(0.0);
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
}

struct Mixer {
    feeds: Mutex<Vec<(Weak<Feed>, f32)>>,
    sent: AtomicU64,
    target: SocketAddr,
    name: String,
}

static MIXER: OnceLock<Arc<Mixer>> = OnceLock::new();

/// un feed nuovo per un player NDI (None = audio verso il motore audio spento)
pub fn new_feed() -> Option<Arc<Feed>> {
    let m = MIXER.get()?;
    let f = Arc::new(Feed::new());
    if let Ok(mut v) = m.feeds.lock() { v.push((Arc::downgrade(&f), 0.0)); }
    Some(f)
}

/// stato per /state: destinazione, nome, pacchetti mandati, feed vivi, picco dei feed (prima del guadagno)
pub fn status() -> Option<(String, String, u64, usize, f32)> {
    let m = MIXER.get()?;
    let (live, peak) = m.feeds.lock().map(|v| v.iter().filter_map(|(w, _)| w.upgrade()).fold((0, 0f32), |(n, p), f| (n + 1, p.max(f.take_peak())))).unwrap_or((0, 0.0));
    Some((m.target.to_string(), m.name.clone(), m.sent.load(Ordering::Relaxed), live, peak))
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

/// mescola un pacchetto: somma dei feed col guadagno in rampa dal pacchetto prima. None = nessun feed vivo
fn mix(feeds: &mut Vec<(Weak<Feed>, f32)>, out: &mut [f32], tmp: &mut [f32]) -> Option<()> {
    feeds.retain(|(w, _)| w.strong_count() > 0);
    if feeds.is_empty() { return None; }
    out.fill(0.0);
    for (w, last) in feeds.iter_mut() {
        let Some(f) = w.upgrade() else { continue };
        f.take(tmp);
        let g = f.gain();
        for i in 0..FRAMES {
            let k = *last + (g - *last) * (i + 1) as f32 / FRAMES as f32;
            out[i * 2] += tmp[i * 2] * k * k;
            out[i * 2 + 1] += tmp[i * 2 + 1] * k * k;
        }
        *last = g;
    }
    Some(())
}

/// "127.0.0.1:6981" o "6981" -> indirizzo
pub fn parse_target(s: &str) -> anyhow::Result<SocketAddr> {
    let s = s.trim();
    if let Ok(p) = s.parse::<u16>() { return Ok(SocketAddr::from(([127, 0, 0, 1], p))); }
    s.to_socket_addrs()?.next().ok_or_else(|| anyhow::anyhow!("indirizzo non valido: {s}"))
}

/// accende l'invio (una volta, all'avvio)
pub fn start(target: SocketAddr, name: &str) -> anyhow::Result<()> {
    let sock = UdpSocket::bind(("0.0.0.0", 0))?;
    let m = Arc::new(Mixer { feeds: Mutex::new(Vec::new()), sent: AtomicU64::new(0), target, name: name.chars().take(16).collect() });
    MIXER.set(m.clone()).map_err(|_| anyhow::anyhow!("audio gia' avviato"))?;
    std::thread::Builder::new().name("audio NDI".into()).spawn(move || {
        let mut out = vec![0f32; FRAMES * 2];
        let mut tmp = vec![0f32; FRAMES * 2];
        let mut counter = 0u32;
        let mut t0 = Instant::now();
        let mut done = 0u64;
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
                let has = { let Ok(mut f) = m.feeds.lock() else { break }; mix(&mut f, &mut out, &mut tmp).is_some() };
                if !has { continue; }
                let _ = sock.send_to(&packet(&m.name, counter, &out), m.target);
                counter = counter.wrapping_add(1);
                m.sent.fetch_add(1, Ordering::Relaxed);
            }
        }
    })?;
    Ok(())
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
        mix(&mut feeds, &mut out, &mut tmp).unwrap();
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
        assert!(mix(&mut feeds, &mut out, &mut tmp).is_none());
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
    fn indirizzo() {
        assert_eq!(parse_target("6981").unwrap().to_string(), "127.0.0.1:6981");
        assert_eq!(parse_target("192.168.1.10:6990").unwrap().to_string(), "192.168.1.10:6990");
    }
}
