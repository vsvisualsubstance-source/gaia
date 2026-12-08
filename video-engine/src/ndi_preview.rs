//! Anteprime delle sorgenti NDI (8/12/2026): la Plancia (proiettori e LED wall del Palco, Mapping)
//! chiede `ndi:<nome>` col comando "preview" e il motore apre un ricevitore NDI solo per lei, anche
//! se la sorgente non e' in nessun canale. Prima passava dal Video Service (ops/video-gateway), che
//! nelle installazioni Gaia Show non c'e'.
//!
//! Ogni ricevitore chiede al mittente il flusso ridotto (`bandwidth=0`, il "proxy" NDI), lo porta a
//! RGBA della larghezza chiesta e al ritmo chiesto, e manda i fotogrammi alla stessa coda JPEG delle
//! anteprime dei canali (chiave `ndi:<nome>`). Niente GPU, niente thread di render: tutto nel thread
//! di GStreamer. Un ricevitore non piu' chiesto da 5 s si chiude; uno caduto si riapre dopo 5 s.

use anyhow::{anyhow, Context};
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use std::collections::HashMap;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type Frame = (String, u32, u32, Vec<u8>);

const KEEP: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_secs(5);
pub const PREFIX: &str = "ndi:";

struct Rx {
    pipeline: gst::Pipeline,
    fmt: (u32, u32), // (al secondo, larghezza) con cui e' aperto
    wanted: Instant,
    got: Arc<Mutex<Option<Instant>>>,
}

pub struct NdiPreviews {
    tx: SyncSender<Frame>,
    on: HashMap<String, Rx>,
    failed: HashMap<String, (Instant, String)>,
}

/// le due parti del ricevitore, come in player.rs (sorgente con il demux, poi il resto): `name` e'
/// "MACCHINA (Sorgente)" oppure "ip:porta". Scritta come pipeline unica non riceveva niente se nel
/// motore non c'era gia' un canale NDI aperto (collegamento ritardato del demux bloccato)
pub fn describe(name: &str, url: Option<&str>, fps: u32, width: u32) -> (String, String) {
    let n = name.replace('"', "\\\"");
    let is_addr = name.contains(':') && !name.contains('(');
    let target = match (is_addr, url) {
        (true, _) => format!("url-address=\"{n}\""),
        (false, Some(u)) if !u.is_empty() => format!("ndi-name=\"{n}\" url-address=\"{}\"", u.replace('"', "")),
        _ => format!("ndi-name=\"{n}\""),
    };
    (
        format!("ndisrc {target} bandwidth=0 ! ndisrcdemux name=d d.video ! queue name=vq max-size-buffers=2 leaky=downstream d.audio ! queue ! fakesink sync=false async=false"),
        format!("videoconvert ! videoscale ! video/x-raw,format=RGBA,width={width},pixel-aspect-ratio=1/1 ! videorate drop-only=true ! video/x-raw,framerate={fps}/1 ! appsink name=sink sync=false max-buffers=1 drop=true"),
    )
}

impl NdiPreviews {
    pub fn new(tx: SyncSender<Frame>) -> Self { Self { tx, on: HashMap::new(), failed: HashMap::new() } }

    /// c'e' qualcosa da tenere d'occhio (ricevitori aperti o da riprovare)
    pub fn busy(&self) -> bool { !self.on.is_empty() || !self.failed.is_empty() }

    /// `want`: le anteprime chieste adesso (si usano solo le chiavi `ndi:`); `sources`: nome -> indirizzo
    /// dalla ricerca (devices.rs), per collegarsi senza aspettare. Torna le righe da scrivere nel log.
    pub fn sync(&mut self, want: &HashMap<String, (f64, u32)>, sources: &[(String, String)]) -> Vec<String> {
        let now = Instant::now();
        let mut log = Vec::new();
        // ricevitori caduti (sorgente sparita, rete): si chiudono e si riprova piu' tardi
        let dead: Vec<String> = self.on.iter().filter_map(|(k, r)| {
            let bus = r.pipeline.bus()?;
            let m = bus.pop_filtered(&[gst::MessageType::Error, gst::MessageType::Eos])?;
            let why = match m.view() { gst::MessageView::Error(e) => e.error().to_string(), _ => "flusso finito".into() };
            Some((k.clone(), why))
        }).map(|(k, why)| { log.push(format!("anteprima {k}: {why}")); self.failed.insert(k.clone(), (now, why)); k }).collect();
        for k in dead { if let Some(r) = self.on.remove(&k) { close(r.pipeline); } }

        for (k, (fps, w)) in want {
            let Some(name) = k.strip_prefix(PREFIX) else { continue };
            if name.is_empty() { continue; }
            let fmt = ((fps.round() as u32).clamp(1, 30), (*w).clamp(64, 1280) & !1);
            if let Some(r) = self.on.get_mut(k) {
                r.wanted = now;
                if r.fmt == fmt { continue; }
                // ritmo o larghezza cambiati: si riapre
                if let Some(r) = self.on.remove(k) { close(r.pipeline); }
            }
            if self.failed.get(k).is_some_and(|(t, _)| now.duration_since(*t) < RETRY) { continue; }
            let url = sources.iter().find(|(n, _)| n == name).map(|(_, u)| u.as_str());
            match self.open(k, name, url, fmt) {
                Ok(r) => { self.failed.remove(k); log.push(format!("anteprima {k}: aperta ({} al secondo, {} px)", fmt.0, fmt.1)); self.on.insert(k.clone(), r); }
                Err(e) => { log.push(format!("anteprima {k}: {e}")); self.failed.insert(k.clone(), (now, e.to_string())); }
            }
        }
        let old: Vec<String> = self.on.iter().filter(|(_, r)| now.duration_since(r.wanted) > KEEP).map(|(k, _)| k.clone()).collect();
        for k in old { if let Some(r) = self.on.remove(&k) { close(r.pipeline); log.push(format!("anteprima {k}: chiusa")); } }
        self.failed.retain(|k, (t, _)| want.contains_key(k) || now.duration_since(*t) < KEEP);
        log
    }

    /// per lo stato: nome -> "ok" / "in attesa" / errore
    pub fn status(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        for (k, r) in &self.on {
            let ok = r.got.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(3));
            m.insert(k[PREFIX.len()..].to_string(), serde_json::json!(if ok { "ok" } else { "in attesa" }));
        }
        for (k, (_, e)) in &self.failed { m.entry(k[PREFIX.len()..].to_string()).or_insert(serde_json::json!(e)); }
        serde_json::Value::Object(m)
    }

    fn open(&self, key: &str, name: &str, url: Option<&str>, (fps, width): (u32, u32)) -> anyhow::Result<Rx> {
        if key.len() > 255 { return Err(anyhow!("nome troppo lungo")); }
        gst::init()?;
        let (src_d, rest_d) = describe(name, url, fps, width);
        let srcb = gst::parse::bin_from_description(&src_d, false)?;
        let vq = srcb.by_name("vq").and_then(|q| q.static_pad("src")).context("coda video")?;
        srcb.add_pad(&gst::GhostPad::with_target(&vq)?)?;
        let rest = gst::parse::bin_from_description(&rest_d, true)?;
        let pipeline = gst::Pipeline::new();
        pipeline.add_many([srcb.upcast_ref::<gst::Element>(), rest.upcast_ref()])?;
        srcb.link(&rest)?;
        let sink = rest.by_name("sink").context("appsink")?.downcast::<gst_app::AppSink>().map_err(|_| anyhow!("appsink"))?;
        let (tx, k, got) = (self.tx.clone(), key.to_string(), Arc::new(Mutex::new(None)));
        let got2 = got.clone();
        sink.set_callbacks(gst_app::AppSinkCallbacks::builder().new_sample(move |s| {
            let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
            let (Some(buf), Some(caps)) = (sample.buffer(), sample.caps()) else { return Ok(gst::FlowSuccess::Ok) };
            let Ok(info) = gst_video::VideoInfo::from_caps(caps) else { return Ok(gst::FlowSuccess::Ok) };
            let Ok(m) = buf.map_readable() else { return Ok(gst::FlowSuccess::Ok) };
            let (w, h) = (info.width(), info.height());
            let (row, stride) = (w as usize * 4, info.stride()[0] as usize);
            let px = if stride == row { m.as_slice().get(..row * h as usize).map(|s| s.to_vec()) } else {
                (0..h as usize).map(|y| m.as_slice().get(y * stride..y * stride + row)).collect::<Option<Vec<_>>>().map(|r| r.concat())
            };
            if let Some(px) = px {
                *got2.lock().unwrap() = Some(Instant::now());
                let _ = tx.try_send((k.clone(), w, h, px)); // coda piena: si salta, ne arriva un altro
            }
            Ok(gst::FlowSuccess::Ok)
        }).build());
        pipeline.set_state(gst::State::Playing)?;
        Ok(Rx { pipeline, fmt: (fps, width), wanted: Instant::now(), got })
    }
}

impl Drop for NdiPreviews {
    fn drop(&mut self) { for (_, r) in self.on.drain() { let _ = r.pipeline.set_state(gst::State::Null); } }
}

/// chiusura fuori dal thread di render: con NDI puo' metterci un attimo
fn close(p: gst::Pipeline) {
    let _ = std::thread::Builder::new().name("chiude anteprima".into()).spawn(move || { let _ = p.set_state(gst::State::Null); });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline() {
        let (s, r) = describe("PC (PatchDeck)", Some("192.168.1.73:5961"), 12, 640);
        assert!(s.starts_with("ndisrc ndi-name=\"PC (PatchDeck)\" url-address=\"192.168.1.73:5961\" bandwidth=0"));
        assert!(r.contains("width=640") && r.contains("framerate=12/1"));
        assert!(describe("127.0.0.1:5961", None, 5, 320).0.starts_with("ndisrc url-address=\"127.0.0.1:5961\" bandwidth=0"));
        assert!(describe("X (\"q\")", None, 5, 320).0.contains("ndi-name=\"X (\\\"q\\\")\""));
    }
}
