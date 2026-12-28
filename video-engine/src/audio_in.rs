//! Reattivita' audio (2/12/2026, Regia nativa): il suono che muove gli effetti dei canali.
//!
//! Due sorgenti, scelte per show (comando `audio.in`, src):
//!   - "motore": il mix della Console dal motore audio, in VBAN (gaia-audio `--vban 127.0.0.1:6982`,
//!     la stessa copia che va alle luci). Si accetta qualunque flusso su quella porta.
//!   - "in:NOME": un ingresso della scheda (microfono, linea) aperto qui con GStreamer; "in:" = quello
//!     predefinito di Windows. I nomi sono quelli che il motore trova (stato `sources.mics`).
//!
//! L'analisi e' quella della Regia web (AnalyserNode): FFT di 2048 campioni con finestra di
//! Blackman, ampiezze smussate (0,35), in dB tra -90 e -20, media sulle bande bassi 30-150 Hz,
//! medi 150-2000, alti 2000-12000. Qui si producono solo le tre bande grezze; guadagno, rilascio,
//! livello e colpo li fa il motore a ogni frame (engine.rs, come audioTick della Regia web).

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const VBAN_PORT: u16 = 6982;
const N: usize = 2048;
const HOP: usize = 1024;
/// bande dopo questo tempo senza suono: zero (sorgente ferma)
const STALE: Duration = Duration::from_millis(500);

/// spettro e forma d'onda dell'ultima analisi, per il generatore Spectra (spectra.rs, 22/12)
pub struct Spec {
    /// dB per riga di frequenza (N/2 righe, come getFloatFrequencyData)
    pub db: Vec<f32>,
    /// ultimi N campioni in ordine (getFloatTimeDomainData)
    pub wave: Vec<f32>,
    pub rate: f32,
}

/// ultimi campioni stereo, per il Tessuto Spectra (spectra2.rs, 28/12): anello, `n` = campioni passati
#[derive(Clone)]
pub struct Suono {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
    pub n: usize,
    pub rate: f32,
}
/// campioni tenuti: la finestra lunga dell'analisi
pub const LUNGO: usize = 8192;
impl Default for Suono { fn default() -> Self { Suono { l: vec![0.0; LUNGO], r: vec![0.0; LUNGO], n: 0, rate: 48000.0 } } }
impl Suono {
    pub fn metti(&mut self, l: f32, r: f32) {
        (self.l[self.n % LUNGO], self.r[self.n % LUNGO]) = (l, r);
        self.n += 1;
    }
    /// gli ultimi `k` campioni in ordine, i due canali
    pub fn ultimi(&self, k: usize) -> [Vec<f32>; 2] {
        [&self.l, &self.r].map(|v| (0..k).map(|i| v[(self.n + LUNGO - k + i) % LUNGO]).collect())
    }
}

#[derive(Default)]
pub struct Raw {
    pub suono: Suono,
    pub bands: [f32; 3],
    pub spec: Option<Arc<Spec>>,
    pub at: Option<Instant>,
    /// errore della sorgente (ingresso che non si apre)
    pub err: String,
    /// da dove arriva: nome del flusso VBAN e mittente, o nome dell'ingresso
    pub from: String,
}

pub struct AudioIn {
    raw: Arc<Mutex<Raw>>,
    gen_: Arc<AtomicU64>,
    cur: String,
    port: u16,
}

impl AudioIn {
    pub fn new(port: u16) -> Self {
        AudioIn { raw: Arc::new(Mutex::new(Raw::default())), gen_: Arc::new(AtomicU64::new(0)), cur: String::new(), port }
    }

    /// sorgente voluta: se cambia, si ferma quella di prima e parte la nuova
    pub fn set(&mut self, src: &str) {
        if src == self.cur {
            return;
        }
        self.cur = src.to_string();
        let g = self.gen_.fetch_add(1, Ordering::SeqCst) + 1;
        *self.raw.lock().unwrap() = Raw::default();
        let (raw, gen_) = (self.raw.clone(), self.gen_.clone());
        if src == "motore" {
            let port = self.port;
            let _ = std::thread::Builder::new().name("audio vban".into()).spawn(move || vban_loop(port, raw, gen_, g));
        } else if let Some(name) = src.strip_prefix("in:") {
            let name = name.to_string();
            let _ = std::thread::Builder::new().name("audio ingresso".into()).spawn(move || device_loop(&name, raw, gen_, g, false));
        } else if let Some(name) = src.strip_prefix("both:") {
            // ingresso + audio delle clip (Regia Standalone, "Analizza: ingresso + audio clip" della v8)
            let name = name.to_string();
            let _ = std::thread::Builder::new().name("audio ingresso".into()).spawn(move || device_loop(&name, raw, gen_, g, true));
        } else if src == "clip" {
            let _ = std::thread::Builder::new().name("audio clip".into()).spawn(move || clip_loop(raw, gen_, g));
        }
    }

    /// bande grezze di adesso; None se la sorgente tace o e' spenta
    pub fn bands(&self) -> Option<[f32; 3]> {
        let r = self.raw.lock().unwrap();
        r.at.filter(|t| t.elapsed() < STALE).map(|_| r.bands)
    }

    /// spettro di adesso; None se la sorgente tace o e' spenta
    pub fn spec(&self) -> Option<Arc<Spec>> {
        let r = self.raw.lock().unwrap();
        r.at.filter(|t| t.elapsed() < STALE).and(r.spec.clone())
    }

    /// ultimi campioni stereo; None se la sorgente tace o e' spenta
    pub fn suono(&self) -> Option<Suono> {
        let r = self.raw.lock().unwrap();
        r.at.filter(|t| t.elapsed() < STALE).map(|_| r.suono.clone())
    }

    pub fn status(&self) -> (bool, String, String) {
        let r = self.raw.lock().unwrap();
        (r.at.is_some_and(|t| t.elapsed() < STALE), r.err.clone(), r.from.clone())
    }
}

/// analisi come AnalyserNode della Regia web
pub struct Analyzer {
    rate: f32,
    buf: Vec<f32>,
    fill: usize,
    since: usize,
    smooth: Vec<f32>,
    win: Vec<f32>,
    last: Option<Arc<Spec>>,
}

impl Analyzer {
    pub fn new(rate: f32) -> Self {
        // finestra di Blackman (quella di AnalyserNode)
        let win = (0..N).map(|i| {
            let x = i as f32 / N as f32 * std::f32::consts::TAU;
            0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos()
        }).collect();
        Analyzer { rate, buf: vec![0.0; N], fill: 0, since: 0, smooth: vec![0.0; N / 2], win, last: None }
    }

    /// campioni mono; ogni HOP campioni nuovi torna le bande [bassi, medi, alti] 0..1
    pub fn push(&mut self, samples: &[f32]) -> Option<[f32; 3]> {
        let mut out = None;
        for &s in samples {
            self.buf[self.fill % N] = s;
            self.fill += 1;
            self.since += 1;
            if self.since >= HOP && self.fill >= N {
                self.since = 0;
                out = Some(self.analyze());
            }
        }
        out
    }

    fn analyze(&mut self) -> [f32; 3] {
        let start = self.fill % N;
        let mut re: Vec<f32> = (0..N).map(|i| self.buf[(start + i) % N] * self.win[i]).collect();
        let mut im = vec![0.0f32; N];
        fft(&mut re, &mut im);
        for k in 0..N / 2 {
            let mag = (re[k] * re[k] + im[k] * im[k]).sqrt() / N as f32;
            self.smooth[k] = 0.35 * self.smooth[k] + 0.65 * mag;
        }
        let wave: Vec<f32> = (0..N).map(|i| self.buf[(start + i) % N]).collect();
        let db = self.smooth.iter().map(|m| 20.0 * m.max(1e-12).log10()).collect();
        self.last = Some(Arc::new(Spec { db, wave, rate: self.rate }));
        let bin = self.rate / N as f32;
        let band = |f0: f32, f1: f32| {
            let a = ((f0 / bin).floor() as usize).max(1);
            let z = ((f1 / bin).ceil() as usize).min(N / 2 - 1);
            let mut s = 0.0;
            for k in a..=z {
                let db = 20.0 * self.smooth[k].max(1e-12).log10();
                s += ((db + 90.0) / 70.0).clamp(0.0, 1.0);
            }
            s / (z - a + 1) as f32
        };
        [band(30.0, 150.0), band(150.0, 2000.0), band(2000.0, 12000.0)]
    }
}

impl Analyzer {
    /// spettro dell'ultima analisi
    pub fn spec(&self) -> Option<Arc<Spec>> {
        self.last.clone()
    }
}

/// FFT complessa radix-2 sul posto (N potenza di 2)
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (ar, ai) = (re[i + k], im[i + k]);
                let (br, bi) = (re[i + k + len / 2], im[i + k + len / 2]);
                let (tr, ti) = (br * cr - bi * ci, br * ci + bi * cr);
                re[i + k] = ar + tr;
                im[i + k] = ai + ti;
                re[i + k + len / 2] = ar - tr;
                im[i + k + len / 2] = ai - ti;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
        }
        len <<= 1;
    }
}

const VBAN_RATES: [u32; 21] = [6000, 12000, 24000, 48000, 96000, 192000, 384000, 8000, 16000, 32000, 64000, 128000, 256000, 512000, 11025, 22050, 44100, 88200, 176400, 352800, 705600];

/// pacchetto VBAN audio -> (frequenza, campioni [sinistra, destra, media di tutti i canali], nome del flusso); solo
/// interi 16 bit e float 32
pub fn vban(p: &[u8]) -> Option<(u32, Vec<[f32; 3]>, String)> {
    if p.len() < 28 || &p[0..4] != b"VBAN" || p[4] & 0xE0 != 0 {
        return None;
    }
    let rate = *VBAN_RATES.get((p[4] & 0x1F) as usize)?;
    let (frames, ch) = (p[5] as usize + 1, p[6] as usize + 1);
    let name = String::from_utf8_lossy(&p[8..24]).trim_end_matches('\0').to_string();
    let data = &p[28..];
    let giu = |s: Vec<f32>| -> Vec<[f32; 3]> { s.chunks_exact(ch).take(frames).map(|f| [f[0], f[if ch > 1 { 1 } else { 0 }], f.iter().sum::<f32>() / ch as f32]).collect() };
    let campioni = match p[7] & 0x07 {
        1 => giu(data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()),
        4 => giu(data.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()),
        _ => return None,
    };
    Some((rate, campioni, name))
}

fn vban_loop(port: u16, raw: Arc<Mutex<Raw>>, gen_: Arc<AtomicU64>, g: u64) {
    let sock = match UdpSocket::bind(("0.0.0.0", port)) {
        Ok(s) => s,
        Err(e) => {
            raw.lock().unwrap().err = format!("porta UDP {port} occupata: {e}");
            return;
        }
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(300)));
    let mut buf = [0u8; 2048];
    let mut an: Option<Analyzer> = None;
    while gen_.load(Ordering::SeqCst) == g {
        let Ok((n, from)) = sock.recv_from(&mut buf) else { continue };
        let Some((rate, campioni, name)) = vban(&buf[..n]) else { continue };
        let mono: Vec<f32> = campioni.iter().map(|c| c[2]).collect();
        {
            let mut r = raw.lock().unwrap();
            r.suono.rate = rate as f32;
            for c in &campioni { r.suono.metti(c[0], c[1]); }
        }
        if an.as_ref().is_none_or(|a| a.rate != rate as f32) {
            an = Some(Analyzer::new(rate as f32));
        }
        if let Some(b) = an.as_mut().unwrap().push(&mono) {
            let mut r = raw.lock().unwrap();
            r.bands = b;
            r.spec = an.as_ref().unwrap().spec();
            r.at = Some(Instant::now());
            r.from = format!("VBAN \"{name}\" da {}", from.ip());
        }
    }
}

/// solo l'audio delle clip (copia del mix locale, audio.rs)
fn clip_loop(raw: Arc<Mutex<Raw>>, gen_: Arc<AtomicU64>, g: u64) {
    let mut an = Analyzer::new(48000.0);
    raw.lock().unwrap().from = "audio delle clip".into();
    while gen_.load(Ordering::SeqCst) == g {
        std::thread::sleep(Duration::from_millis(10));
        let s = crate::audio::tap_take(4096);
        if s.is_empty() { continue; }
        { let mut r = raw.lock().unwrap(); for x in &s { r.suono.metti(*x, *x); } }
        if let Some(b) = an.push(&s) {
            let mut r = raw.lock().unwrap();
            r.bands = b;
            r.spec = an.spec();
            r.at = Some(Instant::now());
        }
    }
}

fn device_loop(name: &str, raw: Arc<Mutex<Raw>>, gen_: Arc<AtomicU64>, g: u64, clip: bool) {
    let fail = |e: String| raw.lock().unwrap().err = e;
    if gst::init().is_err() {
        return fail("GStreamer non parte".into());
    }
    // ingresso per nome (DeviceMonitor), o quello predefinito
    let src = if name.is_empty() {
        gst::ElementFactory::make("autoaudiosrc").build().ok()
    } else {
        let mon = gst::DeviceMonitor::new();
        mon.add_filter(Some("Audio/Source"), None);
        let _ = mon.start();
        let d = mon.devices().into_iter().find(|d| d.display_name() == name);
        mon.stop();
        d.and_then(|d| d.create_element(None).ok())
    };
    let Some(src) = src else { return fail(format!("ingresso \"{name}\" non trovato")) };
    let build = || -> Result<(gst::Pipeline, gst_app::AppSink), gst::glib::BoolError> {
        let p = gst::Pipeline::new();
        let conv = gst::ElementFactory::make("audioconvert").build()?;
        let res = gst::ElementFactory::make("audioresample").build()?;
        let caps = gst::Caps::builder("audio/x-raw").field("format", "F32LE").field("channels", 2i32).field("rate", 48000i32).build();
        let sink = gst_app::AppSink::builder().caps(&caps).max_buffers(8).drop(true).sync(false).build();
        p.add_many([&src, &conv, &res, sink.upcast_ref()])?;
        gst::Element::link_many([&src, &conv, &res, sink.upcast_ref()])?;
        Ok((p, sink))
    };
    let Ok((pipe, sink)) = build() else { return fail("pipeline audio non costruita".into()) };
    if pipe.set_state(gst::State::Playing).is_err() {
        return fail(format!("ingresso \"{name}\" non si apre"));
    }
    let mut an = Analyzer::new(48000.0);
    let label = if name.is_empty() { "ingresso predefinito".to_string() } else { name.to_string() };
    while gen_.load(Ordering::SeqCst) == g {
        let Some(s) = sink.try_pull_sample(gst::ClockTime::from_mseconds(300)) else { continue };
        let Some(buf) = s.buffer() else { continue };
        let Ok(map) = buf.map_readable() else { continue };
        let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let mut lr: Vec<[f32; 2]> = map.chunks_exact(8).map(|b| [f(b), f(&b[4..])]).collect();
        if clip {
            for (x, c) in lr.iter_mut().zip(crate::audio::tap_take(map.len() / 8)) { *x = x.map(|v| v + c); }
        }
        { let mut r = raw.lock().unwrap(); for x in &lr { r.suono.metti(x[0], x[1]); } }
        let mono: Vec<f32> = lr.iter().map(|x| (x[0] + x[1]) * 0.5).collect();
        if let Some(b) = an.push(&mono) {
            let mut r = raw.lock().unwrap();
            r.bands = b;
            r.spec = an.spec();
            r.at = Some(Instant::now());
            r.from = label.clone();
        }
    }
    let _ = pipe.set_state(gst::State::Null);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(f: f32, rate: f32, n: usize, amp: f32) -> Vec<f32> {
        (0..n).map(|i| amp * (i as f32 / rate * f * std::f32::consts::TAU).sin()).collect()
    }

    #[test]
    fn bande() {
        // 80 Hz: bassi alti, alti bassi; 5 kHz: il contrario; silenzio: zero
        let mut a = Analyzer::new(48000.0);
        let mut b = [0.0; 3];
        for _ in 0..8 { if let Some(x) = a.push(&tone(80.0, 48000.0, 1024, 0.5)) { b = x; } }
        assert!(b[0] > 0.5 && b[0] > b[2] + 0.3, "{b:?}");
        let mut a = Analyzer::new(48000.0);
        for _ in 0..8 { if let Some(x) = a.push(&tone(5000.0, 48000.0, 1024, 0.5)) { b = x; } }
        assert!(b[2] > b[0], "{b:?}");
        let mut a = Analyzer::new(48000.0);
        for _ in 0..8 { if let Some(x) = a.push(&vec![0.0; 1024]) { b = x; } }
        assert_eq!(b, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn pacchetto_vban() {
        // 2 frame stereo int16, 48 kHz (indice 3), nome "Gaia"
        let mut p = b"VBAN".to_vec();
        p.extend_from_slice(&[3, 1, 1, 1]);
        let mut name = [0u8; 16];
        name[..4].copy_from_slice(b"Gaia");
        p.extend_from_slice(&name);
        p.extend_from_slice(&[0, 0, 0, 0]);
        for s in [16384i16, 0, -16384, -16384] { p.extend_from_slice(&s.to_le_bytes()); }
        let (rate, c, n) = vban(&p).unwrap();
        assert_eq!((rate, n.as_str()), (48000, "Gaia"));
        assert_eq!(c, vec![[0.5, 0.0, 0.25], [-0.5, -0.5, -0.5]]);
        let mut s = Suono::default();
        for i in 0..LUNGO + 3 { s.metti(i as f32, -(i as f32)); }
        assert_eq!(s.ultimi(2), [vec![8193.0, 8194.0], vec![-8193.0, -8194.0]]);
        assert!(vban(b"VBAN").is_none());
    }
}
