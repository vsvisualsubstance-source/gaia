//! Lettore di file audio (Regia Standalone, 10/12/2026): cue audio della scaletta e tracce audio
//! della timeline. Apre il file in un thread suo (il motore non aspetta) e decodifica in un feed a
//! tempo (audio.rs) che segue il tempo scritto dal motore: tiene ~1,5 s pronti davanti al punto
//! voluto, e se il punto salta (seek, loop tra inizio e fine, timeline spostata) fa un seek.
//! Chiuso l'`APlayer`, il thread si ferma e il feed esce dal mix.

use crate::audio::{self, Feed, RATE};
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const AHEAD: f64 = 1.5;

pub struct APlayer {
    pub feed: Arc<Feed>,
    pub path: String,
    dur: Arc<AtomicU64>,
    err: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
}

impl APlayer {
    /// None se l'audio del motore e' spento, o in show se le tracce verso la Console sono spente
    pub fn open(path: &str) -> Option<Self> {
        let feed = audio::new_track_feed()?;
        let p = APlayer { feed: feed.clone(), path: path.to_string(), dur: Arc::new(AtomicU64::new(0f64.to_bits())), err: Arc::new(Mutex::new(None)), stop: Arc::new(AtomicBool::new(false)) };
        let (dur, err, stop, path) = (p.dur.clone(), p.err.clone(), p.stop.clone(), path.to_string());
        let w = Arc::downgrade(&feed);
        let _ = std::thread::Builder::new().name("audio file".into()).spawn(move || {
            if let Err(e) = run(&path, w, &dur, &stop) {
                *err.lock().unwrap() = Some(e.to_string());
            }
        });
        Some(p)
    }

    /// durata del file (0 finche' non e' aperto)
    pub fn duration(&self) -> f64 { f64::from_bits(self.dur.load(Ordering::Relaxed)) }
    pub fn error(&self) -> Option<String> { self.err.lock().unwrap().clone() }
}

impl Drop for APlayer {
    fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); }
}

/// durate dei file chiesti dalla Regia (`probe`): percorso -> secondi (0 = non si apre)
static PROBES: Mutex<std::collections::BTreeMap<String, f64>> = Mutex::new(std::collections::BTreeMap::new());

/// durata di un file audio, in un thread: il risultato arriva nello stato (`au.durs`)
pub fn probe(path: &str) {
    {
        let mut p = PROBES.lock().unwrap();
        if p.contains_key(path) || p.len() > 500 { return; }
        p.insert(path.to_string(), -1.0); // in corso
    }
    let path = path.to_string();
    let _ = std::thread::Builder::new().name("durata audio".into()).spawn(move || {
        let d = duration_of(&path).unwrap_or(0.0);
        PROBES.lock().unwrap().insert(path, d);
    });
}

/// forma d'onda di un file audio (Regia: clip audio della timeline), in un thread: picchi a
/// `PEAK_PPS` al secondo, 0-255, in esadecimale. `reply` riceve `{type:"peaks", path, pps, hex}`.
pub const PEAK_PPS: u32 = 50;
pub fn peaks(path: &str, reply: impl FnOnce(String) + Send + 'static) {
    let path = path.to_string();
    let _ = std::thread::Builder::new().name("forma d'onda".into()).spawn(move || {
        let r = peaks_of(&path);
        let msg = match r {
            Ok(p) => {
                let hex: String = p.iter().map(|b| format!("{b:02x}")).collect();
                serde_json::json!({ "type": "peaks", "path": path, "pps": PEAK_PPS, "hex": hex })
            }
            Err(e) => serde_json::json!({ "type": "peaks", "path": path, "pps": PEAK_PPS, "hex": "", "error": e.to_string() }),
        };
        reply(msg.to_string());
    });
}

fn peaks_of(path: &str) -> anyhow::Result<Vec<u8>> {
    gst::init()?;
    if !std::path::Path::new(path).is_file() { anyhow::bail!("file non trovato"); }
    const SR: u32 = 8000;
    let loc = path.replace('\\', "/").replace('"', "\\\"");
    let desc = format!("filesrc location=\"{loc}\" ! decodebin3 ! audioconvert ! audioresample ! audio/x-raw,format=F32LE,channels=1,rate={SR} ! appsink name=s sync=false");
    let pipeline = gst::parse::launch(&desc)?.downcast::<gst::Pipeline>().map_err(|_| anyhow::anyhow!("pipeline"))?;
    let sink = pipeline.by_name("s").and_then(|e| e.downcast::<gst_app::AppSink>().ok()).ok_or_else(|| anyhow::anyhow!("appsink"))?;
    pipeline.set_state(gst::State::Playing)?;
    let per = (SR / PEAK_PPS) as usize;
    let (mut out, mut cur, mut n) = (Vec::new(), 0f32, 0usize);
    let t0 = Instant::now();
    let r = loop {
        if t0.elapsed() > Duration::from_secs(120) || out.len() > 400_000 { break Ok(()); }
        match sink.try_pull_sample(gst::ClockTime::from_seconds(10)) {
            Some(s) => {
                let Some(b) = s.buffer() else { continue };
                let Ok(m) = b.map_readable() else { continue };
                for c in m.as_slice().chunks_exact(4) {
                    cur = cur.max(f32::from_le_bytes([c[0], c[1], c[2], c[3]]).abs());
                    n += 1;
                    if n == per {
                        out.push((cur.min(1.0) * 255.0).round() as u8);
                        cur = 0.0;
                        n = 0;
                    }
                }
            }
            None if sink.is_eos() => break Ok(()),
            None => break Err(anyhow::anyhow!("il file non si decodifica")),
        }
    };
    if n > 0 { out.push((cur.min(1.0) * 255.0).round() as u8); }
    let _ = pipeline.set_state(gst::State::Null);
    r.map(|_| out)
}

pub fn probes() -> serde_json::Value {
    let p = PROBES.lock().unwrap();
    serde_json::Value::Object(p.iter().filter(|(_, d)| **d >= 0.0).map(|(k, d)| (k.clone(), serde_json::json!((d * 100.0).round() / 100.0))).collect())
}

fn duration_of(path: &str) -> anyhow::Result<f64> {
    gst::init()?;
    if !std::path::Path::new(path).is_file() { anyhow::bail!("file non trovato"); }
    let loc = path.replace('\\', "/").replace('"', "\\\"");
    let pipeline = gst::parse::launch(&format!("filesrc location=\"{loc}\" ! decodebin3 ! audioconvert ! fakesink"))?.downcast::<gst::Pipeline>().map_err(|_| anyhow::anyhow!("pipeline"))?;
    pipeline.set_state(gst::State::Paused)?;
    let bus = pipeline.bus().ok_or_else(|| anyhow::anyhow!("bus"))?;
    let mut r = Err(anyhow::anyhow!("il file non si apre in 10 s"));
    while let Some(msg) = bus.timed_pop(gst::ClockTime::from_seconds(10)) {
        match msg.view() {
            gst::MessageView::AsyncDone(_) => {
                r = pipeline.query_duration::<gst::ClockTime>().map(|d| d.seconds_f64()).ok_or_else(|| anyhow::anyhow!("durata"));
                break;
            }
            gst::MessageView::Error(e) => {
                r = Err(anyhow::anyhow!("{}", e.error()));
                break;
            }
            _ => {}
        }
    }
    let _ = pipeline.set_state(gst::State::Null);
    r
}

fn run(path: &str, feed: std::sync::Weak<Feed>, dur: &AtomicU64, stop: &AtomicBool) -> anyhow::Result<()> {
    gst::init()?;
    if !std::path::Path::new(path).is_file() { anyhow::bail!("file non trovato"); }
    let loc = path.replace('\\', "/").replace('"', "\\\"");
    let desc = format!("filesrc location=\"{loc}\" ! decodebin3 ! audioconvert ! audioresample ! audio/x-raw,format=F32LE,layout=interleaved,rate={RATE},channels=2 ! appsink name=sink sync=false max-buffers=8 drop=false");
    let pipeline = gst::parse::launch(&desc)?.downcast::<gst::Pipeline>().map_err(|_| anyhow::anyhow!("non e' una pipeline"))?;
    let sink = pipeline.by_name("sink").and_then(|e| e.downcast::<gst_app::AppSink>().ok()).ok_or_else(|| anyhow::anyhow!("appsink"))?;
    pipeline.set_state(gst::State::Paused)?;
    let bus = pipeline.bus().ok_or_else(|| anyhow::anyhow!("bus"))?;
    loop {
        let msg = bus.timed_pop(gst::ClockTime::from_seconds(10)).ok_or_else(|| anyhow::anyhow!("il file non si apre in 10 s"))?;
        match msg.view() {
            gst::MessageView::AsyncDone(_) => break,
            gst::MessageView::Error(e) => {
                let _ = pipeline.set_state(gst::State::Null);
                anyhow::bail!("{}", e.error());
            }
            _ => {}
        }
    }
    let d = pipeline.query_duration::<gst::ClockTime>().map(|d| d.seconds_f64()).unwrap_or(0.0);
    dur.store(d.to_bits(), Ordering::Relaxed);
    pipeline.set_state(gst::State::Playing)?;
    let mut seeked: Option<Instant> = None;
    let mut eos = false;
    while !stop.load(Ordering::Relaxed) {
        let Some(f) = feed.upgrade() else { break };
        let (want, head, end, empty) = f.timing();
        let Some(want) = want else {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        let want = want.max(0.0);
        // il punto voluto e' fuori da quello che c'e': seek (non piu' di uno ogni 300 ms)
        let out = empty || want < head - 0.05 || want > end + 0.3;
        if out && seeked.is_none_or(|t| t.elapsed() > Duration::from_millis(300)) && (d <= 0.0 || want < d) {
            f.reset();
            let _ = pipeline.seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE, gst::ClockTime::from_seconds_f64(want));
            seeked = Some(Instant::now());
            eos = false;
            continue;
        }
        if eos || (!empty && end - want > AHEAD) {
            std::thread::sleep(Duration::from_millis(15));
            continue;
        }
        drop(f);
        match sink.try_pull_sample(gst::ClockTime::from_mseconds(50)) {
            Some(s) => {
                let (Some(f), Some(buf)) = (feed.upgrade(), s.buffer()) else { continue };
                let t = buf.pts().map(|p| p.seconds_f64()).unwrap_or(0.0);
                if let Ok(m) = buf.map_readable() {
                    let v: Vec<f32> = m.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                    f.push_at(t, &v);
                }
                seeked = None;
            }
            None => {
                if sink.is_eos() { eos = true; }
            }
        }
    }
    let _ = pipeline.set_state(gst::State::Null);
    Ok(())
}
