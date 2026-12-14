//! Ingressi del timecode per l'orologio dello show (14/12/2026): MTC da una porta MIDI,
//! LTC da un ingresso audio, Art-Net timecode dalla UDP 6454. La decodifica e la logica
//! d'inseguimento stanno in timecode.rs; qui solo i thread che leggono e la scelta salvata.
//!
//! Ogni ingresso gira nel suo thread (lo stream cpal non e' Send) e scrive l'ultima lettura
//! in un `Feed` condiviso; il thread del tempo dell'orologio la legge a ogni giro.
//! Un ingresso che non si apre (porta MIDI o scheda assente) riprova ogni 2 s: si puo'
//! collegare l'interfaccia dopo.

use crate::timecode::{artnet_timecode, LtcDecoder, MtcDecoder, Reading};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const ARTNET_PORT: u16 = 6454;
const RETRY_S: u64 = 2;

/// sorgente scelta per l'orologio (salvata in <cache>/clock-source.json)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceCfg {
    /// internal | mtc | ltc | artnet
    pub kind: String,
    /// MTC: parte del nome della porta MIDI (vuoto = la prima)
    pub port: String,
    /// LTC: parte del nome dell'ingresso audio (vuoto = quello di Windows)
    pub device: String,
    /// LTC: canale (1 = sinistro, 2 = destro, ...; 0 = somma)
    pub channel: u16,
    /// timecode che corrisponde all'inizio dello show ("01:00:00:00" o secondi)
    pub offset: String,
    /// secondi in cui si continua a correre se il segnale cade
    pub freewheel: f64,
}

impl Default for SourceCfg {
    fn default() -> Self {
        SourceCfg { kind: "internal".into(), port: String::new(), device: String::new(), channel: 1, offset: String::new(), freewheel: 1.0 }
    }
}

pub const KINDS: [&str; 4] = ["internal", "mtc", "ltc", "artnet"];

impl SourceCfg {
    pub fn chasing(&self) -> bool {
        self.kind != "internal"
    }

    /// cambio da un comando: una stringa ("mtc") o un oggetto con i soli campi da cambiare
    pub fn apply(&self, v: &Value) -> Result<SourceCfg, String> {
        let mut c = self.clone();
        match v {
            Value::String(s) => c.kind = s.trim().to_lowercase(),
            Value::Object(m) => {
                if let Some(k) = m.get("kind").and_then(Value::as_str) {
                    c.kind = k.trim().to_lowercase();
                }
                if let Some(x) = m.get("port").and_then(Value::as_str) {
                    c.port = x.trim().to_string();
                }
                if let Some(x) = m.get("device").and_then(Value::as_str) {
                    c.device = x.trim().to_string();
                }
                if let Some(x) = m.get("channel").and_then(Value::as_u64) {
                    c.channel = x.min(64) as u16;
                }
                if let Some(x) = m.get("offset") {
                    c.offset = match x {
                        Value::String(s) => s.trim().to_string(),
                        Value::Number(n) => n.to_string(),
                        _ => String::new(),
                    };
                }
                if let Some(x) = m.get("freewheel").and_then(Value::as_f64) {
                    c.freewheel = x.clamp(0.0, 60.0);
                }
            }
            Value::Null => {}
            _ => return Err("sorgente: stringa o oggetto".into()),
        }
        if !KINDS.contains(&c.kind.as_str()) {
            return Err(format!("sorgente {:?} sconosciuta (internal, mtc, ltc, artnet)", c.kind));
        }
        if crate::timecode::Offset::parse(&c.offset).is_none() {
            return Err(format!("offset {:?} non valido (hh:mm:ss:ff o secondi)", c.offset));
        }
        Ok(c)
    }

    /// dove legge, in breve, per lo stato
    pub fn label(&self) -> String {
        match self.kind.as_str() {
            "mtc" => format!("MIDI {}", if self.port.is_empty() { "(prima porta)" } else { &self.port }),
            "ltc" => format!(
                "{} {}",
                if self.device.is_empty() { "ingresso di Windows" } else { &self.device },
                if self.channel == 0 { "somma".to_string() } else { format!("ch {}", self.channel) }
            ),
            "artnet" => format!("Art-Net UDP {ARTNET_PORT}"),
            _ => "interno".into(),
        }
    }
}

pub fn load(path: &Path) -> SourceCfg {
    let Ok(t) = std::fs::read_to_string(path) else { return SourceCfg::default() };
    match serde_json::from_str::<SourceCfg>(&t) {
        Ok(c) if KINDS.contains(&c.kind.as_str()) => c,
        Ok(_) | Err(_) => {
            eprintln!("{}: non valido, orologio interno", path.display());
            SourceCfg::default()
        }
    }
}

pub fn save(path: &Path, c: &SourceCfg) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(c).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn default_file(cache: &Path) -> PathBuf {
    cache.join("clock-source.json")
}

/// ultima lettura di un ingresso
#[derive(Default)]
pub struct Feed {
    /// tipo dell'ingresso che scrive (per scartare letture di quello di prima)
    pub kind: String,
    pub latest: Option<(Reading, f64)>,
    /// letture arrivate (il thread del tempo guarda se e' cambiato)
    pub n: u64,
    /// ingresso aperto: nome vero della porta o della scheda
    pub open: Option<String>,
    pub err: Option<String>,
}

pub type FeedRef = Arc<Mutex<Feed>>;

fn push(feed: &FeedRef, r: Reading, at: f64) {
    if let Ok(mut f) = feed.lock() {
        f.latest = Some((r, at));
        f.n += 1;
    }
}

fn set_status(feed: &FeedRef, open: Option<String>, err: Option<String>) {
    if let Ok(mut f) = feed.lock() {
        if f.err != err {
            match (&err, &open) {
                (Some(e), _) => eprintln!("timecode: {e}"),
                (None, Some(o)) => println!("timecode: in ascolto su {o}"),
                _ => {}
            }
        }
        f.open = open;
        f.err = err;
    }
}

/// un ingresso in corsa: si ferma quando lo si lascia
pub struct Input {
    stop: Arc<AtomicBool>,
    th: Option<JoinHandle<()>>,
}

impl Drop for Input {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

/// apre l'ingresso della sorgente (None per l'orologio interno)
pub fn start(c: &SourceCfg, feed: FeedRef) -> Option<Input> {
    start_at(c, feed, ARTNET_PORT)
}

fn start_at(c: &SourceCfg, feed: FeedRef, artnet_port: u16) -> Option<Input> {
    if let Ok(mut f) = feed.lock() {
        *f = Feed { kind: c.kind.clone(), ..Feed::default() };
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (c2, st) = (c.clone(), stop.clone());
    let body: Box<dyn FnOnce() + Send> = match c.kind.as_str() {
        "mtc" => Box::new(move || run_mtc(&c2, &feed, &st)),
        "ltc" => Box::new(move || run_ltc(&c2, &feed, &st)),
        "artnet" => Box::new(move || run_artnet(&feed, &st, artnet_port)),
        _ => return None,
    };
    let th = thread::Builder::new().name(format!("clock-tc-{}", c.kind)).spawn(body).ok()?;
    Some(Input { stop, th: Some(th) })
}

/// attesa interrompibile
fn wait(stop: &AtomicBool, secs: u64) {
    for _ in 0..secs * 10 {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

pub(crate) fn pick<'a>(names: &'a [String], want: &str) -> Option<usize> {
    let w = want.trim().to_lowercase();
    if w.is_empty() {
        return (!names.is_empty()).then_some(0);
    }
    names.iter().position(|n| n.to_lowercase() == w).or_else(|| names.iter().position(|n: &'a String| n.to_lowercase().contains(&w)))
}

/* ---------------------------------------------------------------- MTC */

fn run_mtc(c: &SourceCfg, feed: &FeedRef, stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        let mut mi = match midir::MidiInput::new("gaia-clock") {
            Ok(m) => m,
            Err(e) => {
                set_status(feed, None, Some(format!("MIDI non disponibile: {e}")));
                wait(stop, RETRY_S);
                continue;
            }
        };
        mi.ignore(midir::Ignore::ActiveSense);
        let ports = mi.ports();
        let names: Vec<String> = ports.iter().map(|p| mi.port_name(p).unwrap_or_default()).collect();
        let Some(i) = pick(&names, &c.port) else {
            set_status(feed, None, Some(format!("porta MIDI {:?} non trovata ({})", c.port, if names.is_empty() { "nessuna porta".into() } else { names.join(", ") })));
            wait(stop, RETRY_S);
            continue;
        };
        let name = names[i].clone();
        let f2 = feed.clone();
        let mut dec = MtcDecoder::new();
        let conn = mi.connect(&ports[i], "gaia-clock-mtc", move |_, msg, _| {
            if let Some(r) = dec.feed(msg) {
                push(&f2, r, crate::engine::mono());
            }
        }, ());
        match conn {
            Ok(conn) => {
                set_status(feed, Some(format!("MIDI {name}")), None);
                // la porta resta aperta finche' c'e' la connessione; se il dispositivo sparisce
                // la porta non e' piu' nell'elenco: si chiude e si riprova
                while !stop.load(Ordering::Relaxed) {
                    wait(stop, RETRY_S);
                    let still = midir::MidiInput::new("gaia-clock-check")
                        .map(|m| m.ports().iter().any(|p| m.port_name(p).ok().as_deref() == Some(name.as_str())))
                        .unwrap_or(true);
                    if !still {
                        set_status(feed, None, Some(format!("porta MIDI {name} sparita")));
                        break;
                    }
                }
                conn.close();
            }
            Err(e) => {
                set_status(feed, None, Some(format!("MIDI {name}: {e}")));
                wait(stop, RETRY_S);
            }
        }
    }
}

/* ---------------------------------------------------------------- LTC */

fn run_ltc(c: &SourceCfg, feed: &FeedRef, stop: &AtomicBool) {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    while !stop.load(Ordering::Relaxed) {
        let host = cpal::default_host();
        let devs: Vec<cpal::Device> = host.input_devices().map(|d| d.collect()).unwrap_or_default();
        let names: Vec<String> = devs.iter().map(|d| d.description().map(|n| n.to_string()).unwrap_or_default()).collect();
        let dev = if c.device.trim().is_empty() {
            host.default_input_device()
        } else {
            pick(&names, &c.device).map(|i| devs[i].clone())
        };
        let Some(dev) = dev else {
            set_status(feed, None, Some(format!("ingresso audio {:?} non trovato ({})", c.device, if names.is_empty() { "nessun ingresso".into() } else { names.join(", ") })));
            wait(stop, RETRY_S);
            continue;
        };
        let name = dev.description().map(|n| n.to_string()).unwrap_or_else(|_| "?".into());
        let sup = match dev.default_input_config() {
            Ok(s) => s,
            Err(e) => {
                set_status(feed, None, Some(format!("{name}: {e}")));
                wait(stop, RETRY_S);
                continue;
            }
        };
        if sup.sample_format() != cpal::SampleFormat::F32 {
            set_status(feed, None, Some(format!("{name}: formato {:?} non gestito (serve f32)", sup.sample_format())));
            wait(stop, RETRY_S);
            continue;
        }
        let cfg = sup.config();
        let (chs, sr) = (cfg.channels as usize, cfg.sample_rate as f64);
        let ch = c.channel as usize;
        if ch > chs {
            set_status(feed, None, Some(format!("{name}: canale {ch} non c'e' ({chs} canali)")));
            wait(stop, RETRY_S);
            continue;
        }
        let failed = Arc::new(AtomicBool::new(false));
        let f2 = feed.clone();
        let fl = failed.clone();
        let mut dec = LtcDecoder::new(sr);
        let mut mono = Vec::<f32>::new();
        let stream = dev.build_input_stream(
            cfg,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                let now = crate::engine::mono();
                mono.clear();
                mono.extend(data.chunks(chs.max(1)).map(|fr| if ch == 0 { fr.iter().sum::<f32>() / chs as f32 } else { fr[ch - 1] }));
                let n = mono.len();
                for (r, i) in dec.feed(&mono) {
                    // istante del campione in cui finisce il frame (latenza della scheda esclusa)
                    push(&f2, r, now - (n - i) as f64 / sr);
                }
            },
            move |e| {
                eprintln!("timecode LTC: {e}");
                fl.store(true, Ordering::Relaxed);
            },
            None,
        );
        let stream = match stream.and_then(|s| s.play().map(|_| s)) {
            Ok(s) => s,
            Err(e) => {
                set_status(feed, None, Some(format!("{name}: {e}")));
                wait(stop, RETRY_S);
                continue;
            }
        };
        set_status(feed, Some(format!("{name} {}", if ch == 0 { "somma".into() } else { format!("ch {ch}") })), None);
        while !stop.load(Ordering::Relaxed) && !failed.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(100));
        }
        drop(stream);
        if failed.load(Ordering::Relaxed) {
            set_status(feed, None, Some(format!("{name}: ingresso perso, riprovo")));
            wait(stop, RETRY_S);
        }
    }
}

/* ---------------------------------------------------------------- Art-Net */

fn run_artnet(feed: &FeedRef, stop: &AtomicBool, port: u16) {
    use socket2::{Domain, Protocol, Socket, Type};
    while !stop.load(Ordering::Relaxed) {
        // SO_REUSEADDR: la 6454 la usa anche TD (Art-Net DMX); il timecode arriva in broadcast
        let sock = (|| -> std::io::Result<std::net::UdpSocket> {
            let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
            s.set_reuse_address(true)?;
            s.set_broadcast(true)?;
            s.bind(&std::net::SocketAddr::from(([0, 0, 0, 0], port)).into())?;
            let u: std::net::UdpSocket = s.into();
            u.set_read_timeout(Some(Duration::from_millis(200)))?;
            Ok(u)
        })();
        let u = match sock {
            Ok(u) => u,
            Err(e) => {
                set_status(feed, None, Some(format!("UDP {port}: {e}")));
                wait(stop, RETRY_S);
                continue;
            }
        };
        set_status(feed, Some(format!("Art-Net UDP {port}")), None);
        let mut buf = [0u8; 1500];
        while !stop.load(Ordering::Relaxed) {
            if let Ok((n, _)) = u.recv_from(&mut buf) {
                if let Some(r) = artnet_timecode(&buf[..n]) {
                    push(feed, r, crate::engine::mono());
                }
            }
        }
    }
}

/* ---------------------------------------------------------------- elenco */

/// porte MIDI e ingressi audio, per scegliere la sorgente
pub fn list_inputs() -> Value {
    use cpal::traits::{DeviceTrait, HostTrait};
    let midi: Vec<String> = midir::MidiInput::new("gaia-clock-list")
        .map(|m| m.ports().iter().filter_map(|p| m.port_name(p).ok()).collect())
        .unwrap_or_default();
    let host = cpal::default_host();
    let def = host.default_input_device().and_then(|d| d.description().ok().map(|n| n.to_string()));
    let audio: Vec<Value> = host
        .input_devices()
        .map(|ds| {
            ds.map(|d| {
                let name = d.description().map(|n| n.to_string()).unwrap_or_default();
                let ch = d.default_input_config().map(|c| c.channels()).unwrap_or(0);
                json!({"name": name, "channels": ch, "default": def.as_deref() == Some(name.as_str())})
            })
            .collect()
        })
        .unwrap_or_default();
    json!({"midi_in": midi, "audio_in": audio, "kinds": KINDS})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scelta_e_salvataggio() {
        let c = SourceCfg::default();
        assert!(!c.chasing());
        let m = c.apply(&json!("MTC")).unwrap();
        assert_eq!(m.kind, "mtc");
        let l = m.apply(&json!({"kind": "ltc", "device": "Z1", "channel": 2, "offset": "01:00:00:00", "freewheel": 0.5})).unwrap();
        assert_eq!((l.kind.as_str(), l.device.as_str(), l.channel, l.freewheel), ("ltc", "Z1", 2, 0.5));
        assert_eq!(l.label(), "Z1 ch 2");
        assert!(c.apply(&json!("smpte")).is_err());
        assert!(c.apply(&json!({"offset": "1:2"})).is_err());
        assert_eq!(c.apply(&json!({"offset": 3600})).unwrap().offset, "3600");
        let dir = std::env::temp_dir().join(format!("gaia-tc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = default_file(&dir);
        assert_eq!(load(&p), SourceCfg::default(), "senza file: interno");
        save(&p, &l).unwrap();
        assert_eq!(load(&p), l);
        std::fs::write(&p, "{\"kind\":\"boh\"}").unwrap();
        assert_eq!(load(&p), SourceCfg::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scelta_porta() {
        let n = vec!["loopMIDI Port".to_string(), "MTC In".to_string(), "mtc".to_string()];
        assert_eq!(pick(&n, ""), Some(0));
        assert_eq!(pick(&n, "MTC"), Some(2), "prima il nome esatto");
        assert_eq!(pick(&n, "loop"), Some(0));
        assert_eq!(pick(&n, "x"), None);
        assert_eq!(pick(&[], ""), None);
    }

    #[test]
    fn artnet_in_ascolto() {
        // un pacchetto ArtTimeCode arriva nella lettura (porta di prova: la 6454 e' di TD)
        const PORT: u16 = 36454;
        let feed: FeedRef = Arc::new(Mutex::new(Feed::default()));
        let c = SourceCfg { kind: "artnet".into(), ..SourceCfg::default() };
        let inp = start_at(&c, feed.clone(), PORT).unwrap();
        let tc = crate::timecode::Tc { h: 1, m: 2, s: 3, f: 4, fps: crate::timecode::Fps::F25 };
        let tx = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut got = None;
        for _ in 0..30 {
            let _ = tx.send_to(&crate::timecode::artnet_packet(&tc), ("127.0.0.1", PORT));
            thread::sleep(Duration::from_millis(50));
            if let Some((r, _)) = feed.lock().unwrap().latest {
                got = Some(r);
                break;
            }
        }
        drop(inp);
        let open = feed.lock().unwrap().err.clone();
        assert_eq!(got.map(|r| r.tc), Some(tc), "errore: {open:?}");
    }
}
