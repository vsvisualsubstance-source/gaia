//! Registrazione dal motore (docs/motore-video.md): frame NV12 gia' convertiti dalla GPU
//! (comp.rs) -> appsrc -> encoder H.264 hardware (AMD, poi Media Foundation, poi x264) -> MP4
//! frammentato (leggibile anche se il motore cade a meta') nella cartella video, sotto
//! `registrazioni/` (o nella cartella scelta dalla Regia Standalone). Audio facoltativo: quello che suona
//! la scheda predefinita di Windows (loopback, motore di show) oppure, nella Standalone, il mix del
//! motore (clip e cue audio, prima del volume e dell'ascolto) con o senza un ingresso (microfono).

use anyhow::{Context, anyhow};
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use std::path::PathBuf;
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub enum Msg {
    Frame { data: Vec<u8>, pts: f64 },
    Stop,
}

#[derive(Clone, Default)]
pub struct Info {
    pub file: String,
    pub path: PathBuf,
    pub encoder: String,
    pub audio: bool,
    pub frames: u64,
    pub dropped: u64,
    pub error: Option<String>,
    pub audio_error: Option<String>, // la cattura audio e' caduta: la registrazione continua col silenzio
    pub done: bool,
}

/// audio della registrazione
pub enum RecAudio {
    None,
    /// quello che suona la scheda predefinita di Windows (loopback)
    Windows,
    /// il mix del motore (`clip`) e/o un ingresso (Some("") = quello predefinito)
    Mix { clip: Option<std::sync::mpsc::Receiver<Vec<f32>>>, input: Option<String> },
}

/// ingresso audio per nome (come in audio_in.rs), o il predefinito
fn input_element(name: &str) -> anyhow::Result<gst::Element> {
    if name.is_empty() {
        return gst::ElementFactory::make("wasapi2src").property("provide-clock", false).build().map_err(|_| anyhow!("ingresso predefinito non disponibile"));
    }
    let mon = gst::DeviceMonitor::new();
    mon.add_filter(Some("Audio/Source"), None);
    let _ = mon.start();
    let d = mon.devices().into_iter().find(|d| d.display_name() == name);
    mon.stop();
    let e = d.and_then(|d| d.create_element(None).ok()).ok_or_else(|| anyhow!("ingresso \"{name}\" non trovato"))?;
    if e.has_property("provide-clock") { e.set_property("provide-clock", false); }
    Ok(e)
}

fn aac() -> Option<&'static str> {
    if gst::ElementFactory::find("avenc_aac").is_some() { return Some("avenc_aac bitrate=256000"); }
    if gst::ElementFactory::find("mfaacenc").is_some() { return Some("mfaacenc bitrate=256000"); }
    None
}

pub struct Recorder {
    tx: SyncSender<Msg>,
    pub info: Arc<Mutex<Info>>,
    pub started: Instant,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
    pub src: String,
}

/// primo encoder H.264 disponibile, con la sua impostazione di bitrate (kbit/s)
fn encoder(kbps: u32) -> (String, String) {
    let has = |n: &str| gst::ElementFactory::find(n).is_some();
    if has("amfh264enc") { return ("amfh264enc".into(), format!("amfh264enc bitrate={kbps} max-bitrate={}", kbps * 3 / 2)); }
    if has("nvh264enc") { return ("nvh264enc".into(), format!("nvh264enc bitrate={kbps}")); }
    if has("qsvh264enc") { return ("qsvh264enc".into(), format!("qsvh264enc bitrate={kbps}")); }
    if has("mfh264enc") { return ("mfh264enc".into(), format!("mfh264enc bitrate={kbps}")); }
    ("x264enc".into(), format!("x264enc bitrate={kbps} speed-preset=veryfast tune=zerolatency"))
}

impl Recorder {
    pub fn start(dir: PathBuf, name: &str, src: &str, w: u32, h: u32, fps: u32, mbps: f64, audio: RecAudio) -> anyhow::Result<Self> {
        gst::init()?;
        std::fs::create_dir_all(&dir).with_context(|| format!("cartella {}", dir.display()))?;
        let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || "_-.".contains(*c)).collect();
        let name = if name.is_empty() { "regia".to_string() } else { name };
        // un file che c'e' gia' non si sovrascrive: nome_2, nome_3...
        let base = name.clone();
        let mut name = name;
        let mut k = 2;
        while dir.join(format!("{name}.mp4")).exists() {
            name = format!("{base}_{k}");
            k += 1;
        }
        let path = dir.join(format!("{name}.mp4"));
        let loc = path.to_string_lossy().replace('\\', "/");
        let kbps = ((mbps * 1000.0) as u32).clamp(1000, 80000);
        let (enc_name, enc) = encoder(kbps);
        // formato completo (progressivo, BT.709, pixel quadrati): l'encoder AMD rifiuta caps incomplete;
        // videoconvert passa tutto cosi' com'e' se i formati coincidono
        let mut desc = format!(
            "appsrc name=src is-live=true format=time caps=\"video/x-raw,format=NV12,width={w},height={h},framerate={fps}/1,interlace-mode=progressive,pixel-aspect-ratio=1/1,colorimetry=bt709\" ! queue max-size-buffers=0 max-size-time=2000000000 ! videoconvert ! {enc} ! h264parse ! queue ! mp4mux name=mux fragment-duration=1000 ! filesink location=\"{loc}\""
        );
        let enc_a = aac();
        let (audio_ok, mut clip_rx, input) = match audio {
            RecAudio::None => (false, None, None),
            RecAudio::Windows => (gst::ElementFactory::find("wasapi2src").is_some() && enc_a.is_some(), None, None),
            RecAudio::Mix { clip, input } => (enc_a.is_some() && (clip.is_some() || input.is_some()), clip, input),
        };
        let windows = audio_ok && clip_rx.is_none() && input.is_none();
        if audio_ok && !windows {
            // mix del motore (appsrc, tempi dall'orologio della pipeline come i frame) e ingresso
            // (aggiunto sotto); il silenzio continuo tiene viva la traccia
            desc += " audiotestsrc wave=silence is-live=true ! audio/x-raw,rate=48000,channels=2 ! amix.";
            if clip_rx.is_some() {
                desc += " appsrc name=asrc is-live=true format=time caps=\"audio/x-raw,format=F32LE,layout=interleaved,rate=48000,channels=2\" ! audioconvert ! queue max-size-time=2000000000 ! amix.";
            }
            desc += &format!(" audiomixer name=amix latency=100000000 ! audioconvert ! queue ! {} ! queue ! mux.", enc_a.unwrap_or("avenc_aac"));
        }
        if windows {
            // l'audio di Windows in loopback non manda niente quando non suona nulla: mescolato a un
            // silenzio continuo, la traccia audio scorre sempre e il muxer non resta ad aspettare.
            // provide-clock=false: in silenzio l'orologio della scheda non avanza e fermerebbe tutto;
            // si usa l'orologio di sistema, lo stesso dei tempi dei frame del motore
            desc += &(" audiotestsrc wave=silence is-live=true ! audio/x-raw,rate=48000,channels=2 ! amix.                      wasapi2src name=loop loopback=true provide-clock=false ! audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2 ! queue name=lq ! amix.                      audiomixer name=amix ! audioconvert ! queue ! ".to_string() + enc_a.unwrap_or("avenc_aac") + " ! queue ! mux.");
        }
        let pipeline = gst::parse::launch(&desc)?.downcast::<gst::Pipeline>().map_err(|_| anyhow!("non e' una pipeline"))?;
        // ingresso (microfono): sorgente -> conversione -> mixer
        let mut input_err = None;
        if let (true, Some(name)) = (audio_ok && !windows, input.as_deref()) {
            let r = (|| -> anyhow::Result<()> {
                let src = input_element(name)?;
                src.set_property("name", "loop");
                let conv = gst::ElementFactory::make("audioconvert").build()?;
                let res = gst::ElementFactory::make("audioresample").build()?;
                let caps = gst::ElementFactory::make("capsfilter").property("caps", gst::Caps::builder("audio/x-raw").field("rate", 48000i32).field("channels", 2i32).build()).build()?;
                let q = gst::ElementFactory::make("queue").name("lq").build()?;
                pipeline.add_many([&src, &conv, &res, &caps, &q])?;
                gst::Element::link_many([&src, &conv, &res, &caps, &q])?;
                let amix = pipeline.by_name("amix").context("amix")?;
                q.link(&amix)?;
                Ok(())
            })();
            if let Err(e) = r { input_err = Some(e.to_string()); }
        }
        let asrc = pipeline.by_name("asrc").and_then(|e| e.downcast::<gst_app::AppSrc>().ok());
        let appsrc = pipeline.by_name("src").context("appsrc")?.downcast::<gst_app::AppSrc>().map_err(|_| anyhow!("appsrc"))?;
        pipeline.set_state(gst::State::Playing).map_err(|_| anyhow!("la registrazione non parte (encoder {enc_name})"))?;
        let bus = pipeline.bus().context("bus")?;
        let info = Arc::new(Mutex::new(Info { file: format!("{name}.mp4"), path: path.clone(), encoder: enc_name, audio: audio_ok, audio_error: input_err, ..Default::default() }));
        // il mix del motore entra nella registrazione da un thread suo, finche' la pipeline vive
        if let (Some(asrc), Some(rx)) = (asrc, clip_rx.take()) {
            let _ = std::thread::Builder::new().name("registrazione audio".into()).spawn(move || {
                // tempi continui, contati sui campioni: i blocchi arrivano a gruppi e al passo della scheda,
                // e col tempo d'arrivo il mixer lasciava buchi (scatti nel file). La deriva dall'orologio
                // si toglie stendendo i blocchi su qualche frame in piu' o in meno
                let rate = crate::audio::RATE as f64;
                let (mut pos, mut err, mut rest) = (None::<f64>, 0.0f64, 0.0f64);
                while let Ok(b) = rx.recv() {
                    let Some(now) = asrc.current_running_time().map(|t| t.seconds_f64()) else { continue };
                    let t = pos.unwrap_or(now);
                    err += (now - t - err) * 0.007;
                    let t = if (now - t).abs() > 0.3 { err = 0.0; now } else { t };
                    let want = (b.len() / 2) as f64 * (1.0 + (err * 0.5).clamp(-0.03, 0.03)) + rest;
                    let n = want.round().max(2.0);
                    rest = want - n;
                    pos = Some(t + n / rate);
                    let b = crate::audio::stretch(&b, n as usize);
                    let bytes: Vec<u8> = b.iter().flat_map(|x| x.clamp(-1.0, 1.0).to_le_bytes()).collect();
                    let mut buf = gst::Buffer::from_slice(bytes);
                    if let Some(m) = buf.get_mut() {
                        m.set_pts(gst::ClockTime::from_nseconds((t * 1e9) as u64));
                        m.set_duration(gst::ClockTime::from_nseconds((n / rate * 1e9) as u64));
                    }
                    if asrc.push_buffer(buf).is_err() { break; }
                }
                let _ = asrc.end_of_stream();
            });
        }
        // la coda e' corta: se l'encoder non sta al passo si perde un frame invece di accumulare memoria
        let (tx, rx) = mpsc::sync_channel::<Msg>(8);
        let inf = info.clone();
        let fd = gst::ClockTime::from_nseconds(1_000_000_000 / fps.max(1) as u64);
        // frame rimasti dalla registrazione prima (letture della GPU ancora in volo) hanno il tempo di
        // quella: arriverebbero "dal futuro" e poi i tempi tornerebbero indietro, e mp4mux scriverebbe
        // la traccia video senza tempi (DTS tutti a 0). Si scartano, come quelli fuori ordine.
        let t0 = Instant::now();
        std::thread::Builder::new().name("registrazione".into()).spawn(move || {
            let mut last_pts = -1.0f64;
            let fail = |e: String| { let mut i = inf.lock().unwrap(); if i.error.is_none() { i.error = Some(e); } };
            // errore della cattura audio di Windows (scheda cambiata, invalidata): si chiude solo quel
            // ramo e si continua con il video e il silenzio. Torna true se l'errore era quello.
            let audio_err = |m: &gst::Message| -> bool {
                let gst::MessageView::Error(e) = m.view() else { return false };
                if m.src().map(|s| s.name() != "loop").unwrap_or(true) { return false; }
                inf.lock().unwrap().audio_error = Some(e.error().to_string());
                if let Some(peer) = pipeline.by_name("lq").and_then(|q| q.static_pad("src")).and_then(|p| p.peer()) { let _ = peer.send_event(gst::event::Eos::new()); }
                true
            };
            let describe = |m: &gst::Message| match m.view() {
                gst::MessageView::Error(e) => format!("{} ({})", e.error(), m.src().map(|s| s.name().to_string()).unwrap_or_default()),
                _ => String::new(),
            };
            for m in rx {
                let mut fatal = false;
                while let Some(msg) = bus.pop_filtered(&[gst::MessageType::Error]) {
                    if !audio_err(&msg) { fail(describe(&msg)); fatal = true; }
                }
                if fatal { break; }
                match m {
                    Msg::Frame { data, pts } => {
                        if pts <= last_pts || pts > t0.elapsed().as_secs_f64() + 0.05 { continue; }
                        last_pts = pts;
                        let mut b = gst::Buffer::from_mut_slice(data);
                        {
                            let b = b.get_mut().unwrap();
                            b.set_pts(gst::ClockTime::from_nseconds((pts.max(0.0) * 1e9) as u64));
                            b.set_duration(fd);
                        }
                        if appsrc.push_buffer(b).is_err() { fail("l'encoder non accetta i frame".into()); break; }
                        inf.lock().unwrap().frames += 1;
                    }
                    Msg::Stop => break,
                }
            }
            // chiusura: fine flusso a tutte le sorgenti (video e audio) e attesa che il file sia completo
            let _ = appsrc.end_of_stream();
            // audio: la cattura di Windows in silenzio resta ferma ad aspettare dati e non vedrebbe mai
            // la fine; la fine si manda direttamente agli ingressi del mixer
            if let Some(amix) = pipeline.by_name("amix") {
                for pad in amix.sink_pads() { let _ = pad.send_event(gst::event::Eos::new()); }
            }
            let deadline = Instant::now() + Duration::from_secs(8);
            while Instant::now() < deadline {
                match bus.timed_pop_filtered(gst::ClockTime::from_mseconds(200), &[gst::MessageType::Eos, gst::MessageType::Error]) {
                    Some(m) => {
                        if matches!(m.view(), gst::MessageView::Error(_)) {
                            if audio_err(&m) { continue; }
                            fail(describe(&m));
                        }
                        break;
                    }
                    None => continue,
                }
            }
            let _ = pipeline.set_state(gst::State::Null);
            inf.lock().unwrap().done = true;
        })?;
        Ok(Self { tx, info, started: Instant::now(), w, h, fps, src: src.to_string() })
    }

    /// un frame NV12 (w*h*3/2) catturato a `pts` secondi dall'inizio; false se e' stato perso
    pub fn push(&self, data: Vec<u8>, pts: f64) -> bool {
        let ok = self.tx.try_send(Msg::Frame { data, pts }).is_ok();
        if !ok { self.info.lock().unwrap().dropped += 1; }
        ok
    }

    pub fn stop(&self) { let _ = self.tx.send(Msg::Stop); }
}
