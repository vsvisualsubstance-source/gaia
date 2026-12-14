//! Timecode in uscita dall'orologio dello show (14/12/2026): MTC e MIDI clock su una porta MIDI,
//! LTC su un canale di un'uscita audio. Seguono la posizione dello show (+ offset), anche
//! quando l'orologio insegue un timecode in ingresso. Spenti di default; la scelta si salva in
//! <cache>/clock-output.json (azione "output" sul topic dei comandi dell'orologio).
//!
//!   - MTC: 4 quarter frame per frame mentre corre (la sequenza di 8 parte su un frame pari),
//!     full frame (locate) quando la posizione cambia da fermo o salta;
//!   - MIDI clock: 24 impulsi per quarto dal BPM della timeline, Song Position + Continue al play,
//!     Stop alla pausa;
//!   - LTC: segnale biphase a -12 dBFS, frame consecutivi, risalta se lo show salta.

use crate::timecode::{mtc_full_frame, mtc_quarter_frames, Fps, LtcEncoder, Offset, Tc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const RETRY_S: u64 = 2;
const LTC_AMP: f32 = 0.25;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutCfg {
    /// porta MIDI per MTC (parte del nome; vuoto = spento)
    pub mtc_port: String,
    /// MIDI clock sulla stessa porta
    pub midi_clock: bool,
    /// uscita audio per LTC (parte del nome; vuoto = spento)
    pub ltc_device: String,
    /// canale dell'LTC (1 = sinistro, ...; 0 = tutti)
    pub ltc_channel: u16,
    /// 24 | 25 | 29.97df | 30
    pub fps: String,
    /// timecode che corrisponde all'inizio dello show
    pub offset: String,
}

impl Default for OutCfg {
    fn default() -> Self {
        OutCfg { mtc_port: String::new(), midi_clock: false, ltc_device: String::new(), ltc_channel: 1, fps: "25".into(), offset: String::new() }
    }
}

impl OutCfg {
    pub fn fps(&self) -> Fps {
        Fps::parse(&self.fps).unwrap_or(Fps::F25)
    }
    pub fn offset_s(&self) -> f64 {
        Offset::parse(&self.offset).unwrap_or_default().at(self.fps())
    }
    pub fn apply(&self, v: &Value) -> Result<OutCfg, String> {
        let mut c = self.clone();
        let Some(m) = v.as_object() else { return Err("uscita: un oggetto".into()) };
        let st = |k: &str| m.get(k).and_then(Value::as_str).map(|s| s.trim().to_string());
        if let Some(x) = st("mtc_port") {
            c.mtc_port = x;
        }
        if let Some(x) = m.get("midi_clock").and_then(Value::as_bool) {
            c.midi_clock = x;
        }
        if let Some(x) = st("ltc_device") {
            c.ltc_device = x;
        }
        if let Some(x) = m.get("ltc_channel").and_then(Value::as_u64) {
            c.ltc_channel = x.min(64) as u16;
        }
        if let Some(x) = m.get("fps") {
            c.fps = match x {
                Value::String(s) => s.trim().to_string(),
                Value::Number(n) => n.to_string(),
                _ => c.fps,
            };
        }
        if let Some(x) = m.get("offset") {
            c.offset = match x {
                Value::String(s) => s.trim().to_string(),
                Value::Number(n) => n.to_string(),
                _ => String::new(),
            };
        }
        let f = Fps::parse(&c.fps).ok_or_else(|| format!("fps {:?} non valido (24, 25, 29.97df, 30)", c.fps))?;
        c.fps = f.label().to_string();
        if Offset::parse(&c.offset).is_none() {
            return Err(format!("offset {:?} non valido (hh:mm:ss:ff o secondi)", c.offset));
        }
        Ok(c)
    }
}

pub fn default_file(cache: &Path) -> PathBuf {
    cache.join("clock-output.json")
}

pub fn load(path: &Path) -> OutCfg {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<OutCfg>(&t).ok()).filter(|c| c.apply(&json!({})).is_ok()).unwrap_or_default()
}

pub fn save(path: &Path, c: &OutCfg) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(c).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// posizione dello show, aggiornata dal thread del tempo dell'orologio
#[derive(Clone, Copy, Debug, Default)]
pub struct Play {
    pub playing: bool,
    pub pos: f64,
    /// istante (mono) di `pos`
    pub at: f64,
    pub rate: f64,
    pub bpm: f64,
}

impl Play {
    pub fn pos_at(&self, now: f64) -> f64 {
        if self.playing {
            self.pos + (now - self.at).max(0.0) * self.rate
        } else {
            self.pos
        }
    }
}

pub type PlayRef = Arc<Mutex<Play>>;

/// stato delle uscite per lo stato dell'orologio
#[derive(Clone, Debug, Default)]
pub struct OutStatus {
    pub mtc_open: Option<String>,
    pub mtc_err: Option<String>,
    pub ltc_open: Option<String>,
    pub ltc_err: Option<String>,
}

pub type StatusRef = Arc<Mutex<OutStatus>>;

pub fn state(c: &OutCfg, st: &StatusRef) -> Value {
    let s = st.lock().map(|s| s.clone()).unwrap_or_default();
    json!({
        "mtc_port": c.mtc_port, "midi_clock": c.midi_clock, "ltc_device": c.ltc_device, "ltc_channel": c.ltc_channel,
        "fps": c.fps, "offset": c.offset,
        "mtc": {"on": !c.mtc_port.is_empty(), "open": s.mtc_open, "err": s.mtc_err},
        "ltc": {"on": !c.ltc_device.is_empty(), "open": s.ltc_open, "err": s.ltc_err},
    })
}

/* ---------------------------------------------------------------- MTC e MIDI clock (puri) */

/// quarter frame da mandare man mano che lo show avanza
pub struct MtcGen {
    fps: Fps,
    last_q: Option<i64>,
    last_locate: Option<u64>,
}

impl MtcGen {
    pub fn new(fps: Fps) -> Self {
        MtcGen { fps, last_q: None, last_locate: None }
    }

    /// show in corsa al timecode `s` (secondi): i messaggi da mandare adesso
    pub fn run(&mut self, s: f64) -> Vec<Vec<u8>> {
        let q = (s.max(0.0) * self.fps.rate() * 4.0).floor() as i64;
        let mut out = Vec::new();
        match self.last_q {
            Some(l) if q >= l && q - l <= 8 => {
                for k in l + 1..=q {
                    let piece = k.rem_euclid(8);
                    let tc = Tc::from_frames(((k - piece) / 4) as u64, self.fps);
                    out.push(mtc_quarter_frames(&tc)[piece as usize].to_vec());
                }
            }
            _ => {
                // primo giro o salto: locate e si riparte dal quarto attuale
                out.push(mtc_full_frame(&Tc::from_frames((q / 4) as u64, self.fps)).to_vec());
            }
        }
        self.last_q = Some(q);
        self.last_locate = None;
        out
    }

    /// show fermo al timecode `s`: un full frame se e' cambiato il frame
    pub fn stopped(&mut self, s: f64) -> Option<Vec<u8>> {
        self.last_q = None;
        let n = (s.max(0.0) * self.fps.rate() + 1e-6).floor() as u64;
        if self.last_locate == Some(n) {
            return None;
        }
        self.last_locate = Some(n);
        Some(mtc_full_frame(&Tc::from_frames(n, self.fps)).to_vec())
    }
}

/// MIDI clock a 24 ppqn agganciato alla posizione dello show
#[derive(Default)]
pub struct ClockGen {
    last_tick: Option<i64>,
    running: bool,
}

/// Song Position Pointer (in sedicesimi)
fn spp(beats: f64) -> Vec<u8> {
    let n = ((beats * 4.0).floor().max(0.0) as u32).min(0x3FFF);
    vec![0xF2, (n & 0x7F) as u8, (n >> 7) as u8]
}

impl ClockGen {
    /// show in corsa a `pos` secondi con `bpm`
    pub fn run(&mut self, pos: f64, bpm: f64) -> Vec<Vec<u8>> {
        if bpm <= 0.0 {
            return self.stop();
        }
        let beats = pos.max(0.0) * bpm / 60.0;
        let tick = (beats * 24.0).floor() as i64;
        let mut out = Vec::new();
        match self.last_tick {
            Some(l) if self.running && tick >= l && tick - l <= 24 => {
                for _ in l..tick {
                    out.push(vec![0xF8]);
                }
            }
            _ => {
                // partenza o salto: posizione e Continue (Start se dall'inizio)
                if self.running {
                    out.push(vec![0xFC]);
                }
                out.push(spp(beats));
                out.push(vec![if tick == 0 { 0xFA } else { 0xFB }]);
                self.running = true;
            }
        }
        self.last_tick = Some(tick);
        out
    }

    pub fn stop(&mut self) -> Vec<Vec<u8>> {
        self.last_tick = None;
        if std::mem::take(&mut self.running) {
            vec![vec![0xFC]]
        } else {
            Vec::new()
        }
    }
}

/* ---------------------------------------------------------------- thread */

pub struct Output {
    stop: Arc<AtomicBool>,
    th: Vec<JoinHandle<()>>,
}

impl Drop for Output {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for t in self.th.drain(..) {
            let _ = t.join();
        }
    }
}

pub fn start(c: &OutCfg, play: PlayRef, st: StatusRef) -> Option<Output> {
    if let Ok(mut s) = st.lock() {
        *s = OutStatus::default();
    }
    let stop = Arc::new(AtomicBool::new(false));
    let mut th = Vec::new();
    if !c.mtc_port.is_empty() {
        let (c, p, s, x) = (c.clone(), play.clone(), st.clone(), stop.clone());
        th.extend(thread::Builder::new().name("clock-mtc-out".into()).spawn(move || run_mtc(&c, &p, &s, &x)).ok());
    }
    if !c.ltc_device.is_empty() {
        let (c, p, s, x) = (c.clone(), play.clone(), st.clone(), stop.clone());
        th.extend(thread::Builder::new().name("clock-ltc-out".into()).spawn(move || run_ltc(&c, &p, &s, &x)).ok());
    }
    (!th.is_empty()).then_some(Output { stop, th })
}

fn wait(stop: &AtomicBool, secs: u64) {
    for _ in 0..secs * 10 {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn status(st: &StatusRef, ltc: bool, open: Option<String>, err: Option<String>) {
    if let Ok(mut g) = st.lock() {
        let s = &mut *g;
        let (o, e) =if ltc { (&mut s.ltc_open, &mut s.ltc_err) } else { (&mut s.mtc_open, &mut s.mtc_err) };
        if *e != err || *o != open {
            match (&err, &open) {
                (Some(x), _) => eprintln!("timecode in uscita: {x}"),
                (None, Some(x)) => println!("timecode in uscita su {x}"),
                _ => {}
            }
        }
        *o = open;
        *e = err;
    }
}

fn run_mtc(c: &OutCfg, play: &PlayRef, st: &StatusRef, stop: &AtomicBool) {
    let (fps, off) = (c.fps(), c.offset_s());
    while !stop.load(Ordering::Relaxed) {
        let mo = match midir::MidiOutput::new("gaia-clock-out") {
            Ok(m) => m,
            Err(e) => {
                status(st, false, None, Some(format!("MIDI non disponibile: {e}")));
                wait(stop, RETRY_S);
                continue;
            }
        };
        let ports = mo.ports();
        let names: Vec<String> = ports.iter().map(|p| mo.port_name(p).unwrap_or_default()).collect();
        let Some(i) = crate::tc_io::pick(&names, &c.mtc_port) else {
            status(st, false, None, Some(format!("porta MIDI in uscita {:?} non trovata ({})", c.mtc_port, if names.is_empty() { "nessuna porta".into() } else { names.join(", ") })));
            wait(stop, RETRY_S);
            continue;
        };
        let name = names[i].clone();
        let mut conn = match mo.connect(&ports[i], "gaia-clock-mtc-out") {
            Ok(x) => x,
            Err(e) => {
                status(st, false, None, Some(format!("MIDI {name}: {e}")));
                wait(stop, RETRY_S);
                continue;
            }
        };
        status(st, false, Some(format!("MIDI {name}{}", if c.midi_clock { " (MTC + clock)" } else { " (MTC)" })), None);
        let mut mtc = MtcGen::new(fps);
        let mut clk = ClockGen::default();
        let mut failed = None;
        while !stop.load(Ordering::Relaxed) && failed.is_none() {
            thread::sleep(Duration::from_millis(1));
            let p = play.lock().map(|p| *p).unwrap_or_default();
            let now = crate::engine::mono();
            let pos = p.pos_at(now);
            let mut msgs = if p.playing { mtc.run(pos + off) } else { mtc.stopped(pos + off).into_iter().collect() };
            if c.midi_clock {
                msgs.extend(if p.playing { clk.run(pos, p.bpm) } else { clk.stop() });
            }
            for m in msgs {
                if let Err(e) = conn.send(&m) {
                    failed = Some(e.to_string());
                    break;
                }
            }
        }
        if c.midi_clock {
            let _ = conn.send(&[0xFC]);
        }
        conn.close();
        if let Some(e) = failed {
            status(st, false, None, Some(format!("MIDI {name}: {e}, riprovo")));
            wait(stop, RETRY_S);
        }
    }
}

/// LTC: un frame alla volta, consecutivi finche' lo show non salta
struct LtcGen {
    enc: LtcEncoder,
    fps: Fps,
    off: f64,
    sr: f64,
    q: VecDeque<f32>,
    next: Option<u64>,
}

impl LtcGen {
    /// un campione; `t` = istante (mono) del campione, `p` = posizione dello show
    fn sample(&mut self, p: &Play, t: f64) -> f32 {
        if self.q.is_empty() {
            if p.playing {
                let s = (p.pos_at(t) + self.off).max(0.0);
                let target = (s * self.fps.rate()).floor() as i64;
                let n = match self.next {
                    Some(n) if (target - n as i64).abs() <= 1 => n,
                    _ => target.max(0) as u64,
                };
                self.q.extend(self.enc.frame(&Tc::from_frames(n, self.fps)));
                self.next = Some(n + 1);
            } else {
                // fermo: silenzio (come un registratore fermo)
                self.next = None;
                self.q.extend(std::iter::repeat_n(0.0, (self.sr / self.fps.rate()) as usize));
            }
        }
        self.q.pop_front().unwrap_or(0.0)
    }
}

fn run_ltc(c: &OutCfg, play: &PlayRef, st: &StatusRef, stop: &AtomicBool) {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    while !stop.load(Ordering::Relaxed) {
        let host = cpal::default_host();
        let devs: Vec<cpal::Device> = host.output_devices().map(|d| d.collect()).unwrap_or_default();
        let names: Vec<String> = devs.iter().map(|d| d.description().map(|n| n.to_string()).unwrap_or_default()).collect();
        let Some(i) = crate::tc_io::pick(&names, &c.ltc_device) else {
            status(st, true, None, Some(format!("uscita audio {:?} non trovata ({})", c.ltc_device, names.join(", "))));
            wait(stop, RETRY_S);
            continue;
        };
        let (dev, name) = (devs[i].clone(), names[i].clone());
        let sup = match dev.default_output_config() {
            Ok(s) if s.sample_format() == cpal::SampleFormat::F32 => s,
            Ok(s) => {
                status(st, true, None, Some(format!("{name}: formato {:?} non gestito (serve f32)", s.sample_format())));
                wait(stop, RETRY_S);
                continue;
            }
            Err(e) => {
                status(st, true, None, Some(format!("{name}: {e}")));
                wait(stop, RETRY_S);
                continue;
            }
        };
        let cfg = sup.config();
        let (chs, sr) = (cfg.channels as usize, cfg.sample_rate as f64);
        let ch = c.ltc_channel as usize;
        if ch > chs {
            status(st, true, None, Some(format!("{name}: canale {ch} non c'e' ({chs} canali)")));
            wait(stop, RETRY_S);
            continue;
        }
        let failed = Arc::new(AtomicBool::new(false));
        let fl = failed.clone();
        let p2 = play.clone();
        let mut g = LtcGen { enc: LtcEncoder::new(sr, LTC_AMP), fps: c.fps(), off: c.offset_s(), sr, q: VecDeque::new(), next: None };
        let stream = dev.build_output_stream(
            cfg,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let p = p2.lock().map(|p| *p).unwrap_or_default();
                let now = crate::engine::mono();
                for (k, fr) in data.chunks_mut(chs.max(1)).enumerate() {
                    let v = g.sample(&p, now + k as f64 / sr);
                    for (j, x) in fr.iter_mut().enumerate() {
                        *x = if ch == 0 || j + 1 == ch { v } else { 0.0 };
                    }
                }
            },
            move |e| {
                eprintln!("timecode LTC in uscita: {e}");
                fl.store(true, Ordering::Relaxed);
            },
            None,
        );
        let stream = match stream.and_then(|s| s.play().map(|_| s)) {
            Ok(s) => s,
            Err(e) => {
                status(st, true, None, Some(format!("{name}: {e}")));
                wait(stop, RETRY_S);
                continue;
            }
        };
        status(st, true, Some(format!("{name} {}", if ch == 0 { "tutti i canali".into() } else { format!("ch {ch}") })), None);
        while !stop.load(Ordering::Relaxed) && !failed.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(100));
        }
        drop(stream);
        if failed.load(Ordering::Relaxed) {
            status(st, true, None, Some(format!("{name}: uscita persa, riprovo")));
            wait(stop, RETRY_S);
        }
    }
}

/// porte MIDI e uscite audio, per scegliere dove mandare il timecode
pub fn list_outputs() -> Value {
    use cpal::traits::{DeviceTrait, HostTrait};
    let midi: Vec<String> = midir::MidiOutput::new("gaia-clock-list").map(|m| m.ports().iter().filter_map(|p| m.port_name(p).ok()).collect()).unwrap_or_default();
    let audio: Vec<Value> = cpal::default_host()
        .output_devices()
        .map(|ds| {
            ds.map(|d| {
                let ch = d.default_output_config().map(|c| c.channels()).unwrap_or(0);
                json!({"name": d.description().map(|n| n.to_string()).unwrap_or_default(), "channels": ch})
            })
            .collect()
        })
        .unwrap_or_default();
    json!({"midi_out": midi, "audio_out": audio})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timecode::{LtcDecoder, MtcDecoder};

    #[test]
    fn mtc_in_uscita_si_rilegge() {
        // 2 secondi di show a 25 fps da 01:00:00:00, generati a passi di 1 ms e riletti
        let mut g = MtcGen::new(Fps::F25);
        let mut d = MtcDecoder::new();
        let mut got = Vec::new();
        let mut first = None;
        for ms in 0..2000 {
            let s = 3600.0 + ms as f64 / 1000.0;
            for m in g.run(s) {
                if first.is_none() {
                    first = Some(m.clone());
                }
                if let Some(r) = d.feed(&m) {
                    got.push((s, r));
                }
            }
        }
        assert_eq!(first.unwrap()[0], 0xF0, "si parte con un locate");
        assert!(got.len() >= 23, "{} letture", got.len());
        for (s, r) in &got[1..] {
            // la lettura (fine dell'ottavo quarto) e' l'istante in cui l'ho mandata, entro un quarto
            assert!((r.secs - s).abs() < 0.011, "{s} {:?} {}", r.tc, r.secs);
        }
        // fermo: un solo locate per frame
        assert!(g.stopped(3700.0).is_some());
        assert!(g.stopped(3700.01).is_none());
        let full = g.stopped(3700.05).unwrap();
        assert_eq!(MtcDecoder::new().feed(&full).unwrap().tc, Tc { h: 1, m: 1, s: 40, f: 1, fps: Fps::F25 });
        // salto mentre corre: locate
        g.run(3600.0);
        assert_eq!(g.run(3610.0)[0][0], 0xF0);
    }

    #[test]
    fn midi_clock() {
        let mut c = ClockGen::default();
        let m = c.run(0.0, 120.0);
        assert_eq!(m, vec![vec![0xF2, 0, 0], vec![0xFA]], "start dall'inizio");
        // 1 s a 120 bpm = 2 battiti = 48 impulsi
        let mut n = 0;
        for ms in 1..=1000 {
            n += c.run(ms as f64 / 1000.0, 120.0).iter().filter(|x| x[0] == 0xF8).count();
        }
        assert_eq!(n, 48);
        assert_eq!(c.stop(), vec![vec![0xFC]]);
        assert!(c.stop().is_empty());
        // ripartenza a 10 s: posizione (80 sedicesimi) e continue
        assert_eq!(c.run(10.0, 120.0), vec![vec![0xF2, 80, 0], vec![0xFB]]);
        // senza bpm: niente
        assert_eq!(c.run(11.0, 0.0), vec![vec![0xFC]]);
    }

    #[test]
    fn ltc_in_uscita_si_rilegge() {
        let sr = 48000.0;
        let mut g = LtcGen { enc: LtcEncoder::new(sr, LTC_AMP), fps: Fps::F25, off: 3600.0, sr, q: VecDeque::new(), next: None };
        let p = Play { playing: true, pos: 10.0, at: 0.0, rate: 1.0, bpm: 0.0 };
        let x: Vec<f32> = (0..(sr as usize * 2)).map(|i| g.sample(&p, i as f64 / sr)).collect();
        let mut d = LtcDecoder::new(sr);
        let got: Vec<_> = d.feed(&x).into_iter().map(|(r, _)| r).collect();
        assert!(got.len() >= 45, "{}", got.len());
        assert_eq!(got[0].tc.h, 1);
        for w in got.windows(2) {
            assert_eq!(w[1].tc.frame_number(), w[0].tc.frame_number() + 1);
        }
        // il primo frame letto e' quello della posizione dello show (il primo serve a misurare il fps)
        assert!((got[0].tc.seconds() - 3610.04).abs() < 0.05, "{:?}", got[0].tc);
    }

    #[test]
    fn scelta_uscita() {
        let c = OutCfg::default();
        let m = c.apply(&json!({"mtc_port": "loop", "midi_clock": true, "fps": 30, "offset": "01:00:00:00"})).unwrap();
        assert_eq!((m.mtc_port.as_str(), m.midi_clock, m.fps.as_str()), ("loop", true, "30"));
        assert_eq!(m.offset_s(), 3600.0);
        assert_eq!(c.apply(&json!({"fps": "29.97"})).unwrap().fps, "29.97df");
        assert!(c.apply(&json!({"fps": "60"})).is_err());
        assert!(c.apply(&json!("x")).is_err());
    }
}
