//! Decodifica con GStreamer in una coda corta di frame NV12, in anticipo sull'orologio.
//! Il render sceglie il frame giusto per l'istante dell'orologio: niente correzioni di velocita',
//! seek solo quando l'orologio salta (seek o loop dello show).
//!
//! Tempo "srotolato": un file di durata D in loop, al giro k, ha i frame a k*D + pts. Cosi' la coda
//! resta ordinata anche a cavallo del loop e il render confronta direttamente con l'orologio.

use anyhow::{Context, anyhow};
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

pub struct Frame {
    pub t: f64, // tempo srotolato, secondi
    pub width: u32,
    pub height: u32,
    pub y: Vec<u8>,
    pub y_stride: u32,
    pub uv: Vec<u8>,
    pub uv_stride: u32,
}

#[derive(Default)]
struct Shared {
    queue: VecDeque<Frame>,
    seek_to: Option<f64>, // richiesta dal render: tempo srotolato
    decoded: u64,
    seeks: u64,
    eos_loops: u64,
}

pub struct Player {
    shared: Arc<(Mutex<Shared>, Condvar)>,
    pub duration: f64,
    pub fps: f64,
    pub decoder: String,
}

const QUEUE: usize = 6;

impl Player {
    pub fn open(path: &str) -> anyhow::Result<Self> {
        gst::init()?;
        let loc = path.replace('\\', "/");
        // d3d11download: dal decoder hardware (memoria D3D11) alla memoria normale; con un decoder
        // software passa i buffer cosi' come sono
        let desc = format!(
            "filesrc location=\"{loc}\" ! decodebin3 name=dec ! d3d11download ! videoconvert ! video/x-raw,format=NV12 ! appsink name=sink sync=false max-buffers=4 drop=false"
        );
        let pipeline = gst::parse::launch(&desc)?.downcast::<gst::Pipeline>().map_err(|_| anyhow!("non e' una pipeline"))?;
        let sink = pipeline.by_name("sink").context("appsink")?.downcast::<gst_app::AppSink>().map_err(|_| anyhow!("appsink"))?;

        pipeline.set_state(gst::State::Paused)?;
        let bus = pipeline.bus().context("bus")?;
        // preroll: aspetta il primo frame per sapere durata e fps
        loop {
            let msg = bus.timed_pop(gst::ClockTime::from_seconds(10)).context("preroll: nessun messaggio in 10 s")?;
            match msg.view() {
                gst::MessageView::AsyncDone(_) => break,
                gst::MessageView::Error(e) => return Err(anyhow!("GStreamer: {} ({:?})", e.error(), e.debug())),
                _ => {}
            }
        }
        let duration = pipeline.query_duration::<gst::ClockTime>().map(|d| d.seconds_f64()).context("durata del file")?;
        let caps = sink.static_pad("sink").and_then(|p| p.current_caps()).context("caps")?;
        let info = gst_video::VideoInfo::from_caps(&caps)?;
        let fps = if info.fps().denom() > 0 && info.fps().numer() > 0 { info.fps().numer() as f64 / info.fps().denom() as f64 } else { 30.0 };
        // quale decoder ha scelto decodebin3
        let mut decoder = String::from("?");
        if let Some(dec) = pipeline.by_name("dec").and_then(|d| d.downcast::<gst::Bin>().ok()) {
            for e in dec.iterate_recurse().into_iter().flatten() {
                if let Some(f) = e.factory() {
                    if f.metadata(gst::ELEMENT_METADATA_KLASS).is_some_and(|k| k.contains("Decoder")) {
                        decoder = f.name().to_string();
                    }
                }
            }
        }

        let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        pipeline.set_state(gst::State::Playing)?;
        let sh = shared.clone();
        std::thread::Builder::new().name("decodifica".into()).spawn(move || decode_loop(pipeline, sink, info, duration, sh))?;
        Ok(Self { shared, duration, fps, decoder })
    }

    /// Frame da mostrare all'istante `t` (srotolato). Toglie dalla coda quelli superati.
    /// Torna (frame, frame saltati) oppure None se la coda non copre `t` (chiede un seek).
    pub fn frame_for(&self, t: f64, current: Option<f64>) -> (Option<Frame>, u64) {
        let half = 0.5 / self.fps;
        let (lock, cv) = &*self.shared;
        let mut s = lock.lock().unwrap();
        let mut skipped = 0;
        // orologio indietro rispetto a quello che c'e' (seek all'indietro): ricomincia da t
        let behind = s.queue.front().map(|f| f.t > t + 2.0 / self.fps).unwrap_or(false)
            || current.map(|c| c > t + 2.0 / self.fps).unwrap_or(false);
        // orologio molto avanti (seek in avanti, ritorno dopo una pausa lunga)
        let ahead = s.queue.back().map(|f| t > f.t + 0.5).unwrap_or(false)
            || (s.queue.is_empty() && current.map(|c| t > c + 0.5).unwrap_or(false));
        if (behind || ahead) && s.seek_to.is_none() {
            s.seek_to = Some(t.max(0.0));
            s.queue.clear();
            cv.notify_all();
            return (None, 0);
        }
        let fd = 1.0 / self.fps;
        // frame gia' superati da quello a schermo (arrivati dopo un seek, doppioni)
        while s.queue.front().is_some_and(|f| current.is_some_and(|c| f.t <= c + 1e-6)) { s.queue.pop_front(); }
        let mut pick: Option<Frame> = None;
        if s.queue.front().is_some_and(|f| f.t <= t + half) {
            pick = s.queue.pop_front();
            // Cadenza: un frame per refresh. Con video e schermo alla stessa frequenza e fase vicina a
            // mezzo frame, "il piu' recente <= t" oscillerebbe tra saltare e ripetere: si salta solo
            // se si e' indietro di oltre 3/4 di frame. Dopo un seek (current None) si va al piu' vicino.
            while let Some(n) = s.queue.front() {
                let lag = t - pick.as_ref().unwrap().t;
                if n.t <= t + half && (current.is_none() || lag > 0.75 * fd) {
                    pick = s.queue.pop_front();
                    if current.is_some() { skipped += 1; }
                } else {
                    break;
                }
            }
        }
        cv.notify_all();
        (pick, skipped)
    }

    pub fn stats(&self) -> (u64, u64, u64, usize) {
        let s = self.shared.0.lock().unwrap();
        (s.decoded, s.seeks, s.eos_loops, s.queue.len())
    }
}

fn decode_loop(pipeline: gst::Pipeline, sink: gst_app::AppSink, info: gst_video::VideoInfo, duration: f64, shared: Arc<(Mutex<Shared>, Condvar)>) {
    let (lock, cv) = &*shared;
    let mut lap: f64 = 0.0; // giri del loop, per il tempo srotolato
    loop {
        // seek richiesto dal render
        let want = {
            let mut s = lock.lock().unwrap();
            // coda piena: aspetta che il render consumi (o che chieda un seek)
            while s.queue.len() >= QUEUE && s.seek_to.is_none() {
                s = cv.wait_timeout(s, Duration::from_millis(50)).unwrap().0;
            }
            s.seek_to.take()
        };
        if let Some(t) = want {
            lap = (t / duration).floor();
            let inner = (t - lap * duration).clamp(0.0, duration);
            let ok = pipeline.seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE, gst::ClockTime::from_seconds_f64(inner)).is_ok();
            let mut s = lock.lock().unwrap();
            s.queue.clear();
            s.seeks += 1;
            if !ok { eprintln!("seek a {inner:.3} s non riuscito"); }
        }
        let sample = match sink.try_pull_sample(gst::ClockTime::from_mseconds(100)) {
            Some(s) => s,
            None => {
                if sink.is_eos() {
                    // fine del file: il giro dopo riparte da 0, tempo srotolato avanti di una durata
                    lap += 1.0;
                    let _ = pipeline.seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE, gst::ClockTime::ZERO);
                    lock.lock().unwrap().eos_loops += 1;
                }
                continue;
            }
        };
        let Some(buffer) = sample.buffer_owned() else { continue };
        let pts = buffer.pts().map(|p| p.seconds_f64()).unwrap_or(0.0);
        let Ok(frame) = gst_video::VideoFrame::from_buffer_readable(buffer, &info) else { continue };
        let (w, h) = (info.width(), info.height());
        let ys = frame.plane_stride()[0] as u32;
        let uvs = frame.plane_stride()[1] as u32;
        let y = frame.plane_data(0).map(|d| d[..(ys * h) as usize].to_vec()).unwrap_or_default();
        let uv = frame.plane_data(1).map(|d| d[..(uvs * h.div_ceil(2)) as usize].to_vec()).unwrap_or_default();
        let f = Frame { t: lap * duration + pts, width: w, height: h, y, y_stride: ys, uv, uv_stride: uvs };
        let mut s = lock.lock().unwrap();
        if s.seek_to.is_some() { continue; } // frame vecchio: e' arrivato un seek nel frattempo
        s.queue.push_back(f);
        s.decoded += 1;
    }
}
