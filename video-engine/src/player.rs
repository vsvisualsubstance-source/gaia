//! Decodifica con GStreamer in una coda corta di frame NV12, in anticipo sul tempo del canale.
//! Il render sceglie il frame giusto per l'istante del canale: niente correzioni di velocita',
//! seek solo quando il tempo salta (seek dello show, cue che riparte).
//!
//! Tempo "srotolato": un file di durata D in loop, al giro k, ha i frame a k*D + pts. Cosi' la coda
//! resta ordinata anche a cavallo del loop e il render confronta direttamente con il tempo del canale.
//! Senza loop il file si ferma sull'ultimo frame (`ended`). Un'immagine e' un frame solo (`still`).

use anyhow::{Context, anyhow};
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Un frame NV12. Tiene il buffer di GStreamer mappato in lettura: i piani si caricano sulla GPU
/// direttamente da li', senza copiarli prima in memoria nostra (1/12: una copia in meno per frame).
pub struct Frame {
    pub t: f64, // tempo srotolato, secondi
    pub width: u32,
    pub height: u32,
    pub y_stride: u32,
    pub uv_stride: u32,
    vf: gst_video::VideoFrame<gst_video::video_frame::Readable>,
}

impl Frame {
    pub fn y(&self) -> &[u8] {
        let n = (self.y_stride * self.height) as usize;
        self.vf.plane_data(0).map(|d| &d[..n.min(d.len())]).unwrap_or(&[])
    }
    pub fn uv(&self) -> &[u8] {
        let n = (self.uv_stride * self.height.div_ceil(2)) as usize;
        self.vf.plane_data(1).map(|d| &d[..n.min(d.len())]).unwrap_or(&[])
    }
}

#[derive(Default)]
struct Shared {
    queue: VecDeque<Frame>,
    seek_to: Option<f64>, // richiesta dal render: tempo srotolato
    looping: bool,
    ended: bool, // senza loop: fine del file raggiunta
    stop: bool,  // il player e' stato chiuso: il thread esce
    pace: Pace,
    photo: Option<f64>, // Pace::Photo: il render vuole un fotogramma vicino a questo tempo
    resync: bool,       // finite le foto: si torna al tempo giusto con un seek
    clk: Option<(f64, Instant)>, // ultimo tempo chiesto dal render, per sapere quanto corre
    rate: f64,                   // secondi di canale per secondo vero (0 = in pausa)
    land: Option<(f64, Instant)>, // seek in corso: dove atterra, quando e' stato chiesto
    lat: f64,                     // quanto ci ha messo l'ultimo seek a dare il primo frame, secondi
    err: Option<String>, // sorgente dal vivo caduta (webcam staccata, NDI sparito)
    decoded: u64,
    seeks: u64,
    eos_loops: u64,
}

pub struct Player {
    shared: Arc<(Mutex<Shared>, Condvar)>,
    pub duration: f64, // 0 per le immagini
    pub fps: f64,
    pub decoder: String,
    pub width: u32,
    pub height: u32,
    still: Mutex<Option<Frame>>,
    /// fuori onda: la pipeline lascia passare solo SLOW_FPS frame al secondo (rada)
    slow: Arc<AtomicBool>,
    sink: Option<gst_app::AppSink>,
    pub live: bool, // webcam, NDI: niente tempo ne' seek, si mostra l'ultimo frame arrivato
    /// audio NDI verso il motore audio (audio.rs); il motore ci scrive il guadagno
    pub audio: Option<Arc<crate::audio::Feed>>,
}

/// sorgenti dal vivo
pub enum LiveSrc {
    /// webcam o scheda di acquisizione: parte del nome (vuoto = la prima)
    Cam(String),
    /// sorgente NDI: nome completo ("MACCHINA (Sorgente)") e, se si conosce, indirizzo "ip:porta"
    Ndi(String, Option<String>),
    /// prova: generatore dal vivo di GStreamer
    Test,
}

impl LiveSrc {
    pub fn parse(src: &str) -> Option<Self> {
        if let Some(n) = src.strip_prefix("cam:") { return Some(Self::Cam(n.to_string())); }
        if let Some(n) = src.strip_prefix("ndi:") { return Some(Self::Ndi(n.to_string(), None)); }
        if src == "live:test" { return Some(Self::Test); }
        None
    }
}

/// nome di una webcam senza la parte "(vid:pid)" che aggiunge il browser
fn cam_key(s: &str) -> String {
    let s = s.trim();
    let s = match s.rfind(" (") { Some(i) if s.ends_with(')') => &s[..i], _ => s };
    s.to_lowercase()
}

/// quanto lavora il player: tutto per chi e' in onda, meno per chi si vede solo in anteprima
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Pace {
    #[default]
    Full,
    /// aperto fuori onda e mai mostrato: un frame pronto e il decoder fermo
    Ready,
    /// passa un frame ogni 1/SLOW_FPS: la decodifica resta, copie e conversioni no
    Thin,
    /// un fotogramma chiave al secondo, niente decodifica continua: per chi non ci sta nel decoder
    /// della GPU (engine::pace_off_air) e per tutti quando la macchina e' in affanno
    Photo,
}
const PHOTO_EVERY: Duration = Duration::from_millis(1000);
const QUEUE: usize = 6;
/// frame al secondo e coda di un canale fuori onda, che si vede solo in anteprima
const SLOW_FPS: f64 = 15.0;
const SLOW_QUEUE: usize = 1;

/// sul pad prima dello scaricamento dalla GPU e della conversione: con `slow` acceso passa un frame
/// ogni 1/SLOW_FPS, gli altri si buttano li', senza copiarli. Dopo un seek (tempo indietro) si riparte
fn thin(pad: &gst::Pad, slow: Arc<AtomicBool>) {
    let last = Mutex::new(None::<f64>);
    pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
        let Some(t) = info.buffer().and_then(|b| b.pts()).map(|p| p.seconds_f64()) else { return gst::PadProbeReturn::Ok };
        let mut l = last.lock().unwrap();
        if slow.load(Ordering::Relaxed) && l.is_some_and(|x| t > x && t < x + 0.95 / SLOW_FPS) { return gst::PadProbeReturn::Drop; }
        *l = Some(t);
        gst::PadProbeReturn::Ok
    });
}
const IMAGES: [&str; 7] = ["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif"];

pub fn is_image(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    IMAGES.contains(&ext.as_str())
}

impl Shared {
    /// Seek verso `t`. Il primo frame arriva dopo `lat` (con un 4K lontano dal fotogramma chiave anche
    /// piu' di mezzo secondo) e intanto il canale va avanti: si mira li', cosi' quando arriva e' gia' il
    /// suo momento. Fino al 27/12 si mirava a `t` e lo si richiedeva a ogni frame finche' non arrivava
    /// niente: se ci voleva piu' di 100 ms si ricominciava sempre da capo e il canale restava fermo
    fn ask_seek(&mut self, t: f64, last: f64) {
        let aim = t + self.lat.clamp(0.0, 2.0) * self.rate;
        let aim = if self.looping { aim } else { aim.min(last) }.max(0.0);
        self.seek_to = Some(aim);
        self.land = Some((aim, Instant::now()));
        self.ended = false;
        self.queue.clear();
    }

    /// quanto corre il tempo del canale (pausa, velocita'); un salto non conta
    fn track(&mut self, t: f64) {
        let now = Instant::now();
        if let Some((t0, i0)) = self.clk {
            let dt = now.duration_since(i0).as_secs_f64();
            if dt < 0.002 { return; }
            let r = (t - t0) / dt;
            if r.abs() < 0.01 { self.rate = 0.0; } else if (0.0..6.0).contains(&r) && dt < 0.5 { self.rate = if self.rate == 0.0 { r } else { self.rate + 0.2 * (r - self.rate) }; }
        }
        self.clk = Some((t, now));
    }
}

impl Player {
    /// Apre una sorgente dal vivo e aspetta il primo frame (bloccante: fuori dal thread di render).
    pub fn open_live(src: LiveSrc) -> anyhow::Result<Self> {
        gst::init()?;
        let pipeline = gst::Pipeline::new();
        let mut feed = None;
        let (srcel, decoder): (gst::Element, String) = match &src {
            LiveSrc::Cam(name) => {
                let mon = gst::DeviceMonitor::new();
                mon.add_filter(Some("Video/Source"), None);
                mon.start()?;
                let devs = mon.devices();
                mon.stop();
                let want = cam_key(name);
                let dev = devs.iter().find(|d| { let k = cam_key(&d.display_name()); want.is_empty() || k.contains(&want) || want.contains(&k) })
                    .ok_or_else(|| anyhow!(if devs.is_empty() { "nessuna webcam collegata".to_string() } else { format!("webcam \"{name}\" non trovata") }))?;
                let label = dev.display_name().to_string();
                (dev.create_element(None)?, label)
            }
            LiveSrc::Ndi(name, url) => {
                // l'audio NDI va in un sink che non aspetta di prepararsi (async=false): senza audio
                // dalla sorgente, un sink normale bloccherebbe tutta la pipeline. Con l'invio acceso
                // (audio.rs) e' un appsink a 48 kHz stereo float che riempie il feed, altrimenti si scarta
                let n = name.replace('"', "\\\"");
                // "ip:porta" al posto del nome: collegamento diretto; con il nome si aggiunge l'indirizzo
                // trovato dalla ricerca (devices.rs), cosi' non si aspetta la ricerca NDI
                let is_addr = name.contains(':') && !name.contains('(');
                let target = match (is_addr, url) {
                    (true, _) => format!("url-address=\"{n}\""),
                    (false, Some(u)) if !u.is_empty() => format!("ndi-name=\"{n}\" url-address=\"{u}\""),
                    _ => format!("ndi-name=\"{n}\""),
                };
                feed = crate::audio::new_feed();
                let asink = if feed.is_some() {
                    format!("audioconvert ! audioresample ! audio/x-raw,format=F32LE,layout=interleaved,rate={},channels=2 ! appsink name=asink sync=false async=false max-buffers=50 drop=true", crate::audio::RATE)
                } else { "fakesink sync=false async=false".to_string() };
                // ritardo minimo (8/12/2026): coda di ndisrc a 2 (default 10, 333 ms a 30 fps dopo un
                // intoppo) e una sola immagine nella coda video
                // ghost pad solo per l'uscita video, a mano: quelle automatiche agganciavano anche
                // l'ingresso della coda audio (ancora scollegato) e l'audio NDI poi non si collegava
                let b = gst::parse::bin_from_description(&format!("ndisrc {target} max-queue-length=2 ! ndisrcdemux name=d d.video ! queue name=vq max-size-buffers=1 leaky=downstream d.audio ! queue ! {asink}"), false)?;
                let vsrc = b.by_name("vq").and_then(|q| q.static_pad("src")).context("coda video")?;
                b.add_pad(&gst::GhostPad::with_target(&vsrc)?)?;
                if let (Some(f), Some(a)) = (&feed, b.by_name("asink").and_then(|e| e.downcast::<gst_app::AppSink>().ok())) {
                    // il callback tiene il feed debole: chiuso il player, il feed esce dal mix
                    let w = Arc::downgrade(f);
                    a.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| {
                        let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                        if let (Some(f), Some(buf)) = (w.upgrade(), sample.buffer()) {
                            if let Ok(m) = buf.map_readable() {
                                let v: Vec<f32> = m.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                                f.push(&v);
                            }
                        }
                        Ok(gst::FlowSuccess::Ok)
                    }).build());
                }
                (b.upcast(), format!("NDI {name}"))
            }
            LiveSrc::Test => (gst::parse::bin_from_description("videotestsrc is-live=true pattern=ball ! video/x-raw,width=1280,height=720,framerate=30/1 ! queue", true)?.upcast(), "prova dal vivo".into()),
        };
        let rest = gst::parse::bin_from_description("videoconvert name=dl ! video/x-raw,format=NV12 ! appsink name=sink sync=false max-buffers=2 drop=true", true)?;
        let slow = Arc::new(AtomicBool::new(false));
        if let Some(p) = rest.by_name("dl").and_then(|e| e.static_pad("sink")) { thin(&p, slow.clone()); }
        pipeline.add_many([&srcel, rest.upcast_ref()])?;
        srcel.link(&rest)?;
        let sink = rest.by_name("sink").context("appsink")?.downcast::<gst_app::AppSink>().map_err(|_| anyhow!("appsink"))?;
        pipeline.set_state(gst::State::Playing)?;
        let bus = pipeline.bus().context("bus")?;
        // il primo frame: per NDI ci vuole qualche secondo (ricerca della sorgente in rete)
        let started = std::time::Instant::now();
        let first = loop {
            if let Some(s) = sink.try_pull_sample(gst::ClockTime::from_mseconds(100)) { break s; }
            if let Some(m) = bus.pop_filtered(&[gst::MessageType::Error]) {
                let _ = pipeline.set_state(gst::State::Null);
                if let gst::MessageView::Error(e) = m.view() { return Err(anyhow!("{}", e.error())); }
            }
            if started.elapsed().as_secs() >= 15 {
                let _ = pipeline.set_state(gst::State::Null);
                return Err(anyhow!("nessuna immagine in 15 s"));
            }
        };
        let caps = first.caps().context("caps")?.to_owned();
        let info = gst_video::VideoInfo::from_caps(&caps)?;
        let fps = if info.fps().denom() > 0 && info.fps().numer() > 0 { info.fps().numer() as f64 / info.fps().denom() as f64 } else { 30.0 };
        let (width, height) = (info.width(), info.height());
        let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        if let Some(f) = first.buffer_owned().and_then(|b| to_frame(b, &info, 1.0)) { shared.0.lock().unwrap().queue.push_back(f); }
        let sh = shared.clone();
        std::thread::Builder::new().name("dal vivo".into()).spawn(move || live_loop(pipeline, sink, bus, sh))?;
        Ok(Self { shared, duration: 0.0, fps, decoder, width, height, still: Mutex::new(None), slow, sink: None, live: true, audio: feed })
    }

    /// sorgente dal vivo caduta: il motore la riapre
    pub fn live_error(&self) -> Option<String> { self.shared.0.lock().unwrap().err.clone() }

    /// Apre il file e prepara il primo frame (bloccante: va chiamata fuori dal thread di render).
    /// `start`: tempo del canale da cui parte (secondi, oltre la durata = giri del loop).
    /// `ready`: fuori onda, si prepara il minimo (Pace::Ready): dieci frame 4K decodificati di corsa a
    /// ogni apertura disturbavano il programma sul proiettore (28/12)
    pub fn open(path: &str, looping: bool, start: f64, ready: bool) -> anyhow::Result<Self> {
        gst::init()?;
        if !std::path::Path::new(path).is_file() {
            return Err(anyhow!("file non trovato"));
        }
        let loc = path.replace('\\', "/").replace('"', "\\\"");
        let image = is_image(path);
        // scaricamento dalla memoria della GPU: d3d12download (il decoder hardware sulla touring e'
        // d3d12h264dec), d3d11download come riserva; GAIA_VIDEO_DOWNLOAD lo sceglie a mano. Con un
        // decoder software (o un'immagine) passa i buffer cosi' come sono
        let dl = std::env::var("GAIA_VIDEO_DOWNLOAD").ok().filter(|e| gst::ElementFactory::find(e).is_some())
            .unwrap_or_else(|| if gst::ElementFactory::find("d3d12download").is_some() { "d3d12download".into() } else { "d3d11download".into() });
        // audio del file (sulla scheda nella Standalone, verso la Console in show): ramo a parte verso un feed a tempo. Sink che
        // non aspetta di prepararsi (async=false): un file senza audio non blocca l'apertura
        let afeed = if image { None } else { crate::audio::new_clip_feed() };
        let abranch = if afeed.is_some() {
            format!(" dec. ! queue max-size-time=2000000000 ! audioconvert ! audioresample ! audio/x-raw,format=F32LE,layout=interleaved,rate={},channels=2 ! appsink name=asink sync=false async=false", crate::audio::RATE)
        } else { String::new() };
        let desc = if image {
            format!("filesrc location=\"{loc}\" ! decodebin3 name=dec ! videoconvert ! video/x-raw,format=NV12 ! appsink name=sink sync=false max-buffers=1 drop=false")
        } else {
            format!("filesrc location=\"{loc}\" ! decodebin3 name=dec ! {dl} name=dl ! videoconvert ! video/x-raw,format=NV12 ! appsink name=sink sync=false max-buffers={} drop=false{abranch}", if ready { 1 } else { 4 })
        };
        let pipeline = gst::parse::launch(&desc)?.downcast::<gst::Pipeline>().map_err(|_| anyhow!("non e' una pipeline"))?;
        let sink = pipeline.by_name("sink").context("appsink")?.downcast::<gst_app::AppSink>().map_err(|_| anyhow!("appsink"))?;
        let slow = Arc::new(AtomicBool::new(false));
        if let Some(p) = pipeline.by_name("dl").and_then(|e| e.static_pad("sink")) { thin(&p, slow.clone()); }
        // tempo srotolato dell'audio: giro del loop * durata, aggiornato da decode_loop
        let offset = Arc::new(std::sync::atomic::AtomicU64::new(0f64.to_bits()));
        if let (Some(f), Some(a)) = (&afeed, pipeline.by_name("asink").and_then(|e| e.downcast::<gst_app::AppSink>().ok())) {
            let w = Arc::downgrade(f);
            let off = offset.clone();
            a.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| {
                let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if let (Some(f), Some(buf)) = (w.upgrade(), sample.buffer()) {
                    let t = f64::from_bits(off.load(std::sync::atomic::Ordering::Relaxed)) + buf.pts().map(|p| p.seconds_f64()).unwrap_or(0.0);
                    if let Ok(m) = buf.map_readable() {
                        let v: Vec<f32> = m.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                        f.push_at(t, &v);
                    }
                }
                Ok(gst::FlowSuccess::Ok)
            }).build());
        }

        pipeline.set_state(gst::State::Paused)?;
        let bus = pipeline.bus().context("bus")?;
        // preroll: aspetta il primo frame per sapere durata e fps
        let pre = (|| {
            loop {
                let msg = bus.timed_pop(gst::ClockTime::from_seconds(10)).context("il file non si apre in 10 s")?;
                match msg.view() {
                    gst::MessageView::AsyncDone(_) => return Ok(()),
                    gst::MessageView::Error(e) => return Err(anyhow!("{}", e.error())),
                    _ => {}
                }
            }
        })();
        if let Err(e) = pre {
            let _ = pipeline.set_state(gst::State::Null);
            return Err(e);
        }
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
        let (width, height) = (info.width(), info.height());

        if image {
            // un frame solo: si prende e la pipeline si chiude
            let sample = sink.pull_preroll().map_err(|_| anyhow!("immagine vuota"))?;
            let f = sample.buffer_owned().and_then(|b| to_frame(b, &info, 0.0)).context("immagine non leggibile")?;
            let _ = pipeline.set_state(gst::State::Null);
            let shared = Arc::new((Mutex::new(Shared { ended: true, ..Default::default() }), Condvar::new()));
            return Ok(Self { shared, duration: 0.0, fps, decoder, width, height, still: Mutex::new(Some(f)), slow: Default::default(), sink: None, live: false, audio: None });
        }

        let duration = pipeline.query_duration::<gst::ClockTime>().map(|d| d.seconds_f64()).filter(|d| *d > 0.0).context("durata del file")?;
        let mut lap = 0.0;
        if start > 0.0 {
            lap = if looping { (start / duration).floor() } else { 0.0 };
            let inner = (start - lap * duration).clamp(0.0, duration);
            offset.store((lap * duration).to_bits(), std::sync::atomic::Ordering::Relaxed);
            let _ = pipeline.seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE, gst::ClockTime::from_seconds_f64(inner));
        }
        let shared = Arc::new((Mutex::new(Shared { looping, pace: if ready { Pace::Ready } else { Pace::Full }, ..Default::default() }), Condvar::new()));
        pipeline.set_state(gst::State::Playing)?;
        let keep = sink.clone();
        let sh = shared.clone();
        std::thread::Builder::new().name("decodifica".into()).spawn(move || decode_loop(pipeline, sink, info, duration, lap, sh, offset))?;
        Ok(Self { shared, duration, fps, decoder, width, height, still: Mutex::new(None), slow, sink: Some(keep), live: false, audio: afeed })
    }

    pub fn set_looping(&self, on: bool) {
        let (lock, cv) = &*self.shared;
        let mut s = lock.lock().unwrap();
        if s.looping != on {
            s.looping = on;
            cv.notify_all();
        }
    }

    /// pixel al secondo da decodificare quando suona (0 per immagini e sorgenti dal vivo)
    pub fn decode_load(&self) -> f64 { if self.live || self.is_still() { 0.0 } else { self.width as f64 * self.height as f64 * self.fps } }
    pub fn pace(&self) -> Pace { self.shared.0.lock().unwrap().pace }

    pub fn set_pace(&self, p: Pace) {
        if self.is_still() { return; }
        let p = if self.live && p == Pace::Photo { Pace::Thin } else { p };
        let (lock, cv) = &*self.shared;
        let mut s = lock.lock().unwrap();
        if s.pace == p { return; }
        self.slow.store(p == Pace::Thin, Ordering::Relaxed);
        if let Some(k) = &self.sink { k.set_max_buffers(if p == Pace::Full { 4 } else { 1 }); }
        if s.pace == Pace::Photo { s.resync = true; s.photo = None; }
        s.pace = p;
        cv.notify_all();
    }

    pub fn ended(&self) -> bool {
        self.shared.0.lock().unwrap().ended
    }

    pub fn is_still(&self) -> bool {
        self.duration == 0.0 && !self.live
    }

    /// Frame da mostrare all'istante `t` (srotolato). Toglie dalla coda quelli superati.
    /// Torna (frame, frame saltati) oppure None se non c'e' niente di nuovo (o se ha chiesto un seek).
    pub fn frame_for(&self, t: f64, current: Option<f64>) -> (Option<Frame>, u64) {
        if self.is_still() {
            return (if current.is_none() { self.still.lock().unwrap().take() } else { None }, 0);
        }
        if self.live {
            // dal vivo: c'e' solo l'ultimo frame arrivato (il tempo del canale non conta)
            return (self.shared.0.lock().unwrap().queue.pop_front(), 0);
        }
        let half = 0.5 / self.fps;
        let (lock, cv) = &*self.shared;
        let mut s = lock.lock().unwrap();
        let mut skipped = 0;
        // senza loop il tempo oltre la fine resta sull'ultimo frame
        let t = if s.looping { t } else { t.min(self.duration) };
        if s.pace == Pace::Photo {
            s.photo = Some(t.max(0.0));
            let f = s.queue.pop_back();
            s.queue.clear();
            cv.notify_all();
            return (f, 0);
        }
        s.track(t);
        let last = self.duration - 1.5 / self.fps;
        if s.resync {
            s.resync = false;
            // dalla foto (un fotogramma chiave) al tempo giusto: tanti frame da decodificare di corsa
            let far = current.map(|c| (t - c).clamp(0.0, 10.0)).unwrap_or(0.0);
            s.lat = s.lat.max(0.1 + far * self.decode_load() / 1.2e9);
            s.ask_seek(t, last);
            cv.notify_all();
            return (None, 0);
        }
        // seek in corso: si aspetta che atterri, senza chiederne altri
        let mut current = current;
        if let Some((aim, asked)) = s.land {
            let waited = asked.elapsed().as_secs_f64();
            let jumped = t < aim - s.lat.max(0.1) * s.rate.max(1.0) - 0.5 || t > aim + 1.5;
            match s.queue.front().map(|f| f.t) {
                None if !jumped && !s.ended && waited < 3.0 => return (None, 0),
                Some(f) if f > t + half && !jumped && s.rate > 0.0 && waited < 4.0 => return (None, 0),
                None if !s.ended => {
                    s.lat = s.lat.max(waited.min(2.0));
                    s.ask_seek(t, last);
                    cv.notify_all();
                    return (None, 0);
                }
                _ => { s.land = None; current = None; } // atterrato: quello a schermo e' di prima del salto
            }
        }
        // tempo indietro rispetto a quello che c'e' (seek all'indietro): ricomincia da t
        // anche un file finito senza nessun frame a schermo (aperto oltre la fine, poi l'orologio e'
        // tornato indietro): senza questo restava fermo e nero
        // (0.2: con i frame radi del fuori onda il prossimo e' normalmente un po' avanti)
        let behind = s.queue.front().map(|f| f.t > t + (2.0 / self.fps).max(0.2)).unwrap_or(false)
            || current.map(|c| c > t + 2.0 / self.fps).unwrap_or(false)
            || (s.ended && current.is_none() && s.queue.is_empty() && t + 2.0 / self.fps < self.duration);
        // tempo molto avanti (seek in avanti, ritorno dopo una pausa lunga); non oltre la fine senza loop
        let ahead = !s.ended
            && (s.queue.back().map(|f| t > f.t + 0.5).unwrap_or(false)
                || (s.queue.is_empty() && current.map(|c| t > c + 0.5).unwrap_or(false)));
        if (behind || ahead) && s.seek_to.is_none() {
            s.ask_seek(t, self.duration);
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

    /// (decodificati, seek, loop, frame in coda)
    pub fn stats(&self) -> (u64, u64, u64, usize) {
        let s = self.shared.0.lock().unwrap();
        (s.decoded, s.seeks, s.eos_loops, s.queue.len())
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().stop = true;
        cv.notify_all();
    }
}

fn to_frame(buffer: gst::Buffer, info: &gst_video::VideoInfo, t: f64) -> Option<Frame> {
    let frame = gst_video::VideoFrame::from_buffer_readable(buffer, info).ok()?;
    let (w, h) = (info.width(), info.height());
    let ys = frame.plane_stride()[0] as u32;
    let uvs = frame.plane_stride()[1] as u32;
    // controllo che i piani ci siano tutti, poi il frame tiene il buffer mappato
    if frame.plane_data(0).ok()?.len() < (ys * h) as usize || frame.plane_data(1).ok()?.len() < (uvs * h.div_ceil(2)) as usize { return None; }
    Some(Frame { t, width: w, height: h, y_stride: ys, uv_stride: uvs, vf: frame })
}

fn live_loop(pipeline: gst::Pipeline, sink: gst_app::AppSink, bus: gst::Bus, shared: Arc<(Mutex<Shared>, Condvar)>) {
    let (lock, _) = &*shared;
    let mut n = 1.0;
    loop {
        if lock.lock().unwrap().stop { break; }
        match sink.try_pull_sample(gst::ClockTime::from_mseconds(100)) {
            Some(sample) => {
                let Some(caps) = sample.caps() else { continue };
                let Ok(info) = gst_video::VideoInfo::from_caps(caps) else { continue };
                n += 1.0;
                let Some(f) = sample.buffer_owned().and_then(|b| to_frame(b, &info, n)) else { continue };
                let mut s = lock.lock().unwrap();
                s.queue.clear(); // solo l'ultimo: niente ritardo che si accumula
                s.queue.push_back(f);
                s.decoded += 1;
            }
            None => {
                let err = if sink.is_eos() { Some("la sorgente si e' fermata".to_string()) } else {
                    bus.pop_filtered(&[gst::MessageType::Error]).and_then(|m| match m.view() { gst::MessageView::Error(e) => Some(e.error().to_string()), _ => None })
                };
                if let Some(e) = err {
                    lock.lock().unwrap().err = Some(e);
                    break;
                }
            }
        }
    }
    let _ = pipeline.set_state(gst::State::Null);
}

fn decode_loop(pipeline: gst::Pipeline, sink: gst_app::AppSink, info: gst_video::VideoInfo, duration: f64, mut lap: f64, shared: Arc<(Mutex<Shared>, Condvar)>, offset: Arc<std::sync::atomic::AtomicU64>) {
    let (lock, cv) = &*shared;
    let mut last_photo: Option<Instant> = None;
    let mut fresh = false; // il prossimo frame e' il primo dopo un seek
    let set_off = |lap: f64| offset.store((lap * duration).to_bits(), std::sync::atomic::Ordering::Relaxed);
    loop {
        // seek richiesto dal render
        let (want, looping) = {
            let mut s = lock.lock().unwrap();
            // solo foto: una al secondo dal fotogramma chiave piu' vicino, poi il decoder resta fermo
            while s.pace == Pace::Photo && !s.stop {
                let due = last_photo.is_none_or(|x| x.elapsed() >= PHOTO_EVERY);
                let Some(t) = s.photo.filter(|_| due) else { s = cv.wait_timeout(s, Duration::from_millis(50)).unwrap().0; continue };
                s.photo = None;
                s.seek_to = None;
                s.land = None;
                s.ended = false;
                let looping = s.looping;
                drop(s);
                last_photo = Some(Instant::now());
                lap = if looping { (t / duration).floor() } else { 0.0 };
                set_off(lap);
                let inner = (t - lap * duration).clamp(0.0, duration);
                let _ = pipeline.seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT | gst::SeekFlags::SNAP_BEFORE, gst::ClockTime::from_seconds_f64(inner));
                let f = sink.try_pull_sample(gst::ClockTime::from_mseconds(1000)).and_then(|x| x.buffer_owned())
                    .and_then(|b| { let p = b.pts().map(|p| p.seconds_f64()).unwrap_or(0.0); to_frame(b, &info, lap * duration + p) });
                s = lock.lock().unwrap();
                if let (Some(f), Pace::Photo) = (f, s.pace) { s.queue.clear(); s.queue.push_back(f); s.decoded += 1; }
            }
            // coda piena o file finito: aspetta che il render consumi (o chieda un seek)
            while (s.queue.len() >= if matches!(s.pace, Pace::Thin | Pace::Ready) { SLOW_QUEUE } else { QUEUE } || (s.ended && !s.looping)) && s.seek_to.is_none() && !s.stop {
                s = cv.wait_timeout(s, Duration::from_millis(50)).unwrap().0;
            }
            if s.stop { break; }
            if s.ended && s.looping && s.seek_to.is_none() {
                // il loop e' stato riacceso a file finito: si riparte dal giro dopo
                s.ended = false;
                s.seek_to = Some((lap + 1.0) * duration);
            }
            (s.seek_to.take(), s.looping)
        };
        if let Some(t) = want {
            lap = if looping { (t / duration).floor() } else { 0.0 };
            set_off(lap);
            let inner = (t - lap * duration).clamp(0.0, duration);
            let ok = pipeline.seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE, gst::ClockTime::from_seconds_f64(inner)).is_ok();
            let mut s = lock.lock().unwrap();
            s.queue.clear();
            s.seeks += 1;
            fresh = true;
            if !ok { eprintln!("seek a {inner:.3} s non riuscito"); }
        }
        let sample = match sink.try_pull_sample(gst::ClockTime::from_mseconds(100)) {
            Some(s) => s,
            None => {
                if sink.is_eos() {
                    let mut s = lock.lock().unwrap();
                    if s.looping {
                        // fine del file: il giro dopo riparte da 0, tempo srotolato avanti di una durata
                        drop(s);
                        lap += 1.0;
                        set_off(lap);
                        let _ = pipeline.seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE, gst::ClockTime::ZERO);
                        lock.lock().unwrap().eos_loops += 1;
                    } else {
                        s.ended = true;
                    }
                }
                continue;
            }
        };
        let Some(buffer) = sample.buffer_owned() else { continue };
        let pts = buffer.pts().map(|p| p.seconds_f64()).unwrap_or(0.0);
        let Some(f) = to_frame(buffer, &info, lap * duration + pts) else { continue };
        let mut s = lock.lock().unwrap();
        if s.seek_to.is_some() || s.resync || s.pace == Pace::Photo { continue; } // frame vecchio: e' arrivato un seek nel frattempo
        // primo frame dopo un seek: quanto ci ha messo serve a mirare il prossimo
        if let (Some((_, asked)), true) = (s.land, fresh) { s.lat = asked.elapsed().as_secs_f64() * 1.1; }
        fresh = false;
        s.queue.push_back(f);
        s.decoded += 1;
    }
    let _ = pipeline.set_state(gst::State::Null);
}
