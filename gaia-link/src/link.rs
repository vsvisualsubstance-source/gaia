//! Collegamenti dello show per le app native (2/12/2026): orologio dello show, broker MQTT e bridge
//! della Plancia. Lo usano l'app Show e la vista TIMELINE della Regia video (che lo include con
//! `#[path]`). I thread aggiornano lo stato condiviso; l'interfaccia lo legge col suo timer.
//!
//!   - orologio: UDP 47810 dal master (motore audio, 50 al secondo, anche multicast 239.255.42.99);
//!     se tace, `gaia/show/clock/state` su MQTT (solo se di adesso). docs/show-clock.md
//!   - comandi all'orologio: MQTT `gaia/show/clock/command` {action, value}, come la Plancia
//!   - DMX Master: `gaia/device/td-dmx-*/status` (servizi), comandi su `gaia/device/<id>/command`
//!   - tracce: layout condiviso del bridge (ws, `hello` / `shared_patch` / `shared_update`)

use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const CLOCK_STATE: &str = "gaia/show/clock/state";
pub const CLOCK_COMMAND: &str = "gaia/show/clock/command";
/// porte MIDI e schede audio del motore dell'orologio (risposta all'azione "inputs")
pub const CLOCK_INPUTS: &str = "gaia/show/clock/inputs";
const UDP_PORT: u16 = 47810;
const UDP_GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 42, 99);

/// ultimo stato dell'orologio e quando e' arrivato
#[derive(Clone)]
pub struct Clock {
    pub st: Value,
    pub at: Instant,
    pub via: &'static str,
}

impl Clock {
    pub fn f(&self, k: &str) -> f64 {
        self.st[k].as_f64().unwrap_or(0.0)
    }
    pub fn playing(&self) -> bool {
        self.st["playing"].as_bool().unwrap_or(false)
    }
    pub fn looping(&self) -> bool {
        self.st["loop"].as_bool().unwrap_or(false)
    }
    /// posizione adesso: dall'ultimo stato, avanti col tempo passato se suona
    pub fn pos(&self) -> f64 {
        let (len, mut p) = (self.f("length"), self.f("pos"));
        if self.playing() {
            p += self.at.elapsed().as_secs_f64() * self.st["rate"].as_f64().unwrap_or(1.0);
        }
        if len > 0.0 {
            p = if self.looping() { p.rem_euclid(len) } else { p.clamp(0.0, len) };
        }
        p
    }
    pub fn fresh(&self) -> bool {
        self.at.elapsed() < Duration::from_secs(if self.via == "UDP" { 2 } else { 4 })
    }
}

/// una DMX Master vista sul broker
pub struct Td {
    pub services: Value,
    pub params: usize,
    pub seen: Instant,
    /// scena attiva: `show_active_scene` (indice o {index, scene})
    pub active_scene: Value,
    /// IP per l'OSC (status `ip`, se no `tailscale_ip`; "" = non noto)
    pub ip: String,
}

/// stato condiviso tra i thread e l'interfaccia
#[derive(Default)]
pub struct Shared {
    pub clock: Option<Clock>,
    /// elenco porte e schede per il timecode (CLOCK_INPUTS) e quante volte e' arrivato
    pub clock_io: Value,
    pub clock_io_rev: u64,
    pub layout: Value,
    /// cresce a ogni cambio del layout
    pub layout_rev: u64,
    pub bridge_ok: bool,
    pub mqtt_ok: bool,
    pub td: HashMap<String, Td>,
    /// catalogo delle scene per DMX Master: `show_scene_catalog` dal topic
    /// `gaia/devices/<id>/show_scenes` (non sta nello status)
    pub catalogs: HashMap<String, Value>,
    /// miniature delle patch di PatchDeck (gaia/devices/<id>/patch_thumb/<n>): JPEG per patch, e quante
    /// ne sono arrivate (cresce: chi le mostra rilegge quelle che mancavano)
    pub pd_thumbs: HashMap<u64, Vec<u8>>,
    pub pd_rev: u64,
    /// SHOW IN CORSO (3/12/2026): il pacchetto caricato nel bridge (/api/show/run). Se c'e', si mostra
    /// lui e non il progetto aperto nella Plancia: le timeline del bridge eseguono lui
    pub run: Option<Value>,
    pub run_name: String,
    pub run_rev: u64,
    /// PatchDeck (motore della traccia VIDEO, patchdeck.rs): matrice (nomi delle patch, deck_mix) e
    /// rapporto delle patch precaricate, per device
    pub pd_matrix: HashMap<String, Value>,
    pub pd_preload: HashMap<String, Value>,
    /// cubi del laser gateway (status `laser.cubes`), per device (motore della traccia LASER)
    pub laser_cubes: HashMap<String, Vec<String>>,
    /// deck accesi di PatchDeck ("a", "b"), per device: mano.rs li ricorda prima del PANIC
    pub pd_deck: HashMap<String, Vec<String>>,
    /// MANO MIA e PANIC (plancia/mano-mia.js): {mano: {reparto: ..}, panic: null | {esito: ..}}
    pub mano: Value,
}

impl Shared {
    /// il layout dello show da mostrare: lo show caricato, se c'e', se no il progetto aperto
    pub fn show_layout(&self) -> &Value {
        self.run.as_ref().unwrap_or(&self.layout)
    }
    /// la DMX Master accesa: tra quelle vive (2 minuti) quella con piu' parametri (dmx-master.js)
    pub fn dmx(&self) -> Option<(&String, &Td)> {
        let live = |t: &Td| t.seen.elapsed() < Duration::from_secs(120);
        self.td.iter().filter(|(_, t)| live(t)).max_by_key(|(_, t)| t.params).or_else(|| self.td.iter().max_by_key(|(_, t)| t.seen))
    }
    /// servizio di DMX Master: Some(acceso) o None se non lo dice
    pub fn td_service(&self, svc: &str) -> Option<bool> {
        self.dmx().and_then(|(_, t)| t.services[svc].as_str()).and_then(|s| match s {
            "active" => Some(true),
            "inactive" => Some(false),
            _ => None,
        })
    }
    /// scene di DMX Master in ordine di indice, e l'indice della scena attiva
    pub fn scenes(&self) -> (Vec<crate::timeline::Scene>, Option<i64>) {
        let Some((id, t)) = self.dmx() else { return (Vec::new(), None) };
        let a = &t.active_scene;
        let active = a["index"].as_f64().or(a.as_f64()).map(|x| x.round() as i64);
        (self.catalogs.get(id).map(crate::timeline::scene_catalog).unwrap_or_default(), active)
    }

    /// messaggio del bridge: layout intero (hello, shared_update) o solo le chiavi cambiate
    pub fn on_bridge(&mut self, v: &Value) {
        if v["type"] == "hello" && v["mano"].is_object() {
            self.mano = v["mano"].clone();
        }
        match v["type"].as_str() {
            Some("mano") => self.mano = v["state"].clone(),
            Some("hello") if v["sharedState"]["layout"].is_object() => {
                self.layout = v["sharedState"]["layout"].clone();
                self.layout_rev += 1;
            }
            Some("shared_update") if v["state"]["layout"].is_object() => {
                self.layout = v["state"]["layout"].clone();
                self.layout_rev += 1;
            }
            Some("shared_patch") => {
                let p = &v["patch"]["layout"];
                if !p.is_object() || !self.layout.is_object() {
                    return;
                }
                if let Some(del) = p["del"].as_array() {
                    for k in del.iter().filter_map(|k| k.as_str()) {
                        self.layout.as_object_mut().unwrap().remove(k);
                    }
                }
                if let Some(set) = p["set"].as_object() {
                    for (k, x) in set {
                        self.layout[k] = x.clone();
                    }
                }
                self.layout_rev += 1;
            }
            _ => {}
        }
    }
}

pub struct Link {
    pub sh: Arc<Mutex<Shared>>,
    /// indirizzo del bridge della Plancia (ip:porta), per le richieste http (miniature)
    pub bridge: String,
    mqtt: rumqttc::Client,
    bridge_tx: Mutex<Sender<String>>,
    client_rev: AtomicI64,
}

pub fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
}

impl Link {
    /// avvia i tre collegamenti; `who` = nome del client MQTT e "from" dei comandi
    pub fn start(bridge: &str, mqtt: &str, who: &str) -> Arc<Link> {
        let sh = Arc::new(Mutex::new(Shared::default()));
        // GAIA_CLOCK_UDP=off: solo l'orologio via MQTT (prove con un orologio finto)
        if std::env::var("GAIA_CLOCK_UDP").as_deref() != Ok("off") {
            udp_clock(sh.clone());
        }
        let (host, port) = mqtt.rsplit_once(':').map(|(h, p)| (h.to_string(), p.parse().unwrap_or(11883))).unwrap_or((mqtt.to_string(), 11883));
        let client = mqtt_link(host, port, who, sh.clone());
        let (tx, rx) = mpsc::channel::<String>();
        bridge_link(bridge.to_string(), sh.clone(), rx);
        Arc::new(Link { sh, bridge: bridge.to_string(), mqtt: client, bridge_tx: Mutex::new(tx), client_rev: AtomicI64::new(0) })
    }

    /// GET http verso il bridge: il corpo (immagini); None se non risponde o non e' 200
    pub fn get_bytes(&self, path: &str) -> Option<Vec<u8>> {
        self.http("GET", path, None, 15).filter(|(code, _)| *code == 200).map(|(_, b)| b)
    }

    /// richiesta JSON al bridge (GET senza corpo, POST con): la risposta, anche se e' un errore
    pub fn json(&self, path: &str, body: Option<&Value>, timeout_s: u64) -> Option<Value> {
        bridge_json(&self.bridge, path, body, timeout_s)
    }

    fn http(&self, method: &str, path: &str, body: Option<&[u8]>, timeout_s: u64) -> Option<(u16, Vec<u8>)> {
        bridge_http(&self.bridge, method, path, body, timeout_s)
    }

    pub fn publish_retained(&self, topic: &str, v: &Value) -> bool {
        self.sh.lock().unwrap().mqtt_ok && self.mqtt.try_publish(topic, rumqttc::QoS::AtLeastOnce, true, v.to_string()).is_ok()
    }

    pub fn publish(&self, topic: &str, v: &Value) -> bool {
        self.sh.lock().unwrap().mqtt_ok && self.mqtt.try_publish(topic, rumqttc::QoS::AtLeastOnce, false, v.to_string()).is_ok()
    }

    /// comando all'orologio dello show: toggle, play, pause, stop, seek, go, back, cue
    pub fn clock_cmd(&self, action: &str, value: Option<Value>) -> bool {
        let mut c = json!({ "action": action, "from": "gaia-native" });
        if let Some(v) = value {
            c["value"] = v;
        }
        self.publish(CLOCK_COMMAND, &c)
    }

    /// accende o spegne un servizio di DMX Master; Err = perche' non si e' potuto
    pub fn td_set(&self, svc: &str, on: bool) -> Result<(), &'static str> {
        let id = self.sh.lock().unwrap().dmx().map(|(id, _)| id.clone()).ok_or("DMX Master non trovata sul broker")?;
        let cmd = json!({ "action": if on { "enable" } else { "disable" }, "service": svc });
        if self.publish(&format!("gaia/device/{id}/command"), &cmd) { Ok(()) } else { Err("Broker non collegato: comando non inviato") }
    }

    /// OSC verso DMX Master attraverso il bridge, come la Plancia (`/dmx/scene`, `/dmx/fade`)
    pub fn osc(&self, address: &str, args: Value) -> Result<(), &'static str> {
        if !self.sh.lock().unwrap().bridge_ok {
            return Err("Plancia non collegata: comando non inviato");
        }
        let msg = json!({ "type": "osc", "address": address, "args": args, "channel": "default" }).to_string();
        self.bridge_tx.lock().unwrap().send(msg).map_err(|_| "Plancia non collegata: comando non inviato")
    }

    /// modifica del layout condiviso (shared_patch) mandata al bridge; il bridge la gira agli altri,
    /// non a chi l'ha mandata, quindi si applica anche qui
    pub fn patch_layout(&self, patch: Value) -> Result<(), &'static str> {
        if !self.sh.lock().unwrap().bridge_ok {
            return Err("Plancia non collegata: traccia non cambiata");
        }
        let n = self.client_rev.fetch_add(1, Ordering::Relaxed) + 1;
        let msg = json!({ "type": "shared_patch", "patch": patch, "clientRevision": n }).to_string();
        self.bridge_tx.lock().unwrap().send(msg).map_err(|_| "Plancia non collegata: traccia non cambiata")?;
        self.sh.lock().unwrap().on_bridge(&json!({ "type": "shared_patch", "patch": patch }));
        Ok(())
    }
}

/// orologio in UDP: sulla stessa macchina arriva due volte (unicast e multicast), si tiene il primo `u`
fn udp_clock(sh: Arc<Mutex<Shared>>) {
    std::thread::Builder::new()
        .name("orologio udp".into())
        .spawn(move || loop {
            let sock = (|| -> std::io::Result<std::net::UdpSocket> {
                let s = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, Some(socket2::Protocol::UDP))?;
                s.set_reuse_address(true)?;
                s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, UDP_PORT)).into())?;
                let _ = s.join_multicast_v4(&UDP_GROUP, &Ipv4Addr::UNSPECIFIED);
                s.set_read_timeout(Some(Duration::from_millis(500)))?;
                Ok(s.into())
            })();
            let Ok(sock) = sock else {
                std::thread::sleep(Duration::from_secs(3));
                continue;
            };
            let mut buf = vec![0u8; 65536];
            let mut last_u = 0u64;
            loop {
                let Ok((n, _)) = sock.recv_from(&mut buf) else { continue };
                let Ok(v) = serde_json::from_slice::<Value>(&buf[..n]) else { continue };
                let u = v["u"].as_u64().unwrap_or(0);
                if u != 0 && u <= last_u && last_u - u < 1000 {
                    continue;
                }
                last_u = u;
                sh.lock().unwrap().clock = Some(Clock { st: v, at: Instant::now(), via: "UDP" });
            }
        })
        .expect("thread orologio");
}

/// immagine decodificata: larghezza, altezza, RGBA
pub type Rgba = (u32, u32, Vec<u8>);

/// JPEG -> RGBA (miniature)
pub fn jpeg_rgba(b: &[u8]) -> Option<Rgba> {
    let mut d = jpeg_decoder::Decoder::new(b);
    let px = d.decode().ok()?;
    let info = d.info()?;
    let rgba: Vec<u8> = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => px.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|&l| [l, l, l, 255]).collect(),
        _ => return None,
    };
    Some((info.width as u32, info.height as u32, rgba))
}

/// miniature dei blocchi delle timeline (3/12, app Show e vista SHOW della Regia). Chiavi di
/// timeline.rs (Block.thumb): "src:" clip e generatori del motore video (Plancia, /api/video/thumb),
/// "scene:" / "laser:" anteprime che la Plancia consegna al bridge (/api/thumbs), "pd:" patch di
/// PatchDeck (broker). Ogni chiave si chiede una volta, in un thread a parte; una che non c'e' ancora
/// si richiede al prossimo ask (cambio del progetto, patch nuove dal broker).
pub struct Thumbs {
    asked: std::collections::HashSet<String>,
    done: std::collections::HashSet<String>,
    tx: mpsc::Sender<(String, Option<Rgba>)>,
    rx: mpsc::Receiver<(String, Option<Rgba>)>,
    pd_rev: u64,
}

impl Default for Thumbs {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Thumbs { asked: Default::default(), done: Default::default(), tx, rx, pd_rev: 0 }
    }
}

impl Thumbs {
    pub fn ask(&mut self, link: &Arc<Link>, keys: impl IntoIterator<Item = String>) {
        for k in keys {
            if k.is_empty() || !self.asked.insert(k.clone()) {
                continue;
            }
            let (l, tx) = (link.clone(), self.tx.clone());
            std::thread::spawn(move || {
                let enc = |s: &str| -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() };
                let bytes = if let Some(src) = k.strip_prefix("src:") {
                    l.get_bytes(&format!("/api/video/thumb?src={}", enc(src)))
                } else if k.starts_with("scene:") || k.starts_with("laser:") {
                    l.get_bytes(&format!("/api/thumbs?key={}", enc(&k)))
                } else if let Some(n) = k.strip_prefix("pd:").and_then(|n| n.parse::<u64>().ok()) {
                    l.sh.lock().unwrap().pd_thumbs.get(&n).cloned()
                } else {
                    None
                };
                let _ = tx.send((k, bytes.as_deref().and_then(jpeg_rgba)));
            });
        }
    }

    /// miniature arrivate; true in `.1` se vale la pena richiedere quelle mancate (patch nuove)
    pub fn poll(&mut self, pd_rev: u64) -> (Vec<(String, Rgba)>, bool) {
        let mut out = Vec::new();
        while let Ok((k, px)) = self.rx.try_recv() {
            match px {
                Some(p) => {
                    self.done.insert(k.clone());
                    out.push((k, p));
                }
                // non ancora fatta o arrivata: si potra' richiedere
                None => {
                    self.asked.remove(&k);
                }
            }
        }
        let mut retry = false;
        if pd_rev != self.pd_rev {
            self.pd_rev = pd_rev;
            retry = true;
        }
        (out, retry)
    }
}

/// base64 standard (le miniature di PatchDeck); None se non e' valido
pub fn b64(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        acc = (acc << 6) | val(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// il contrario di `b64`
pub fn in_b64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 { o.push(if k <= c.len() { T[(n >> (18 - 6 * k)) as usize & 63] as char } else { '=' }); }
    }
    o
}

fn mqtt_link(host: String, port: u16, who: &str, sh: Arc<Mutex<Shared>>) -> rumqttc::Client {
    let mut o = rumqttc::MqttOptions::new(format!("{who}-{}", std::process::id()), host, port);
    o.set_keep_alive(Duration::from_secs(10));
    o.set_max_packet_size(4 * 1024 * 1024, 64 * 1024);
    let (client, mut conn) = rumqttc::Client::new(o, 64);
    let sub = client.clone();
    std::thread::Builder::new()
        .name("broker".into())
        .spawn(move || {
            for ev in conn.iter() {
                match ev {
                    Ok(rumqttc::Event::Incoming(rumqttc::Packet::ConnAck(_))) => {
                        let _ = sub.try_subscribe(CLOCK_STATE, rumqttc::QoS::AtMostOnce);
                        let _ = sub.try_subscribe(CLOCK_INPUTS, rumqttc::QoS::AtMostOnce);
                        let _ = sub.try_subscribe("gaia/device/+/status", rumqttc::QoS::AtMostOnce);
                        let _ = sub.try_subscribe("gaia/devices/+/show_scenes", rumqttc::QoS::AtMostOnce);
                        let _ = sub.try_subscribe("gaia/devices/+/patch_thumb/+", rumqttc::QoS::AtMostOnce);
                        let _ = sub.try_subscribe("gaia/devices/+/patchdeck_matrix", rumqttc::QoS::AtMostOnce);
                        let _ = sub.try_subscribe("gaia/devices/+/patch_preload", rumqttc::QoS::AtMostOnce);
                        sh.lock().unwrap().mqtt_ok = true;
                    }
                    Ok(rumqttc::Event::Incoming(rumqttc::Packet::Publish(p))) => {
                        if p.topic == CLOCK_INPUTS {
                            let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                            let mut s = sh.lock().unwrap();
                            s.clock_io = v;
                            s.clock_io_rev += 1;
                        } else if p.topic == CLOCK_STATE {
                            let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                            // lo stato retained puo' essere vecchio di ore: vale solo se e' di adesso
                            if (now_ms() - v["sent_ms"].as_f64().unwrap_or(0.0)).abs() > 5000.0 {
                                continue;
                            }
                            let mut s = sh.lock().unwrap();
                            if s.clock.as_ref().is_none_or(|c| c.via != "UDP" || !c.fresh()) {
                                s.clock = Some(Clock { st: v, at: Instant::now(), via: "MQTT" });
                            }
                        } else if p.topic.starts_with("gaia/devices/") && p.topic.contains("/patch_thumb/") {
                            // {patch, label, mime, data: base64}
                            let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                            let n = v["patch"].as_u64().or_else(|| p.topic.rsplit('/').next().and_then(|x| x.parse().ok()));
                            if let (Some(n), Some(b)) = (n, v["data"].as_str().and_then(b64)) {
                                let mut s = sh.lock().unwrap();
                                s.pd_thumbs.insert(n, b);
                                s.pd_rev += 1;
                            }
                        } else if let Some(id) = p.topic.strip_prefix("gaia/devices/").and_then(|t| t.strip_suffix("/patchdeck_matrix")) {
                            let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                            let mut s = sh.lock().unwrap();
                            // i nomi delle patch restano quelli di prima se il messaggio non li porta
                            let labels = if v["patch_labels"].is_null() { s.pd_matrix.get(id).map(|m| m["patch_labels"].clone()).unwrap_or_default() } else { v["patch_labels"].clone() };
                            let mut m = v;
                            m["patch_labels"] = labels;
                            s.pd_matrix.insert(id.to_string(), m);
                        } else if let Some(id) = p.topic.strip_prefix("gaia/devices/").and_then(|t| t.strip_suffix("/patch_preload")) {
                            let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                            sh.lock().unwrap().pd_preload.insert(id.to_string(), v);
                        } else if let Some(id) = p.topic.strip_prefix("gaia/devices/").and_then(|t| t.strip_suffix("/show_scenes")) {
                            let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                            sh.lock().unwrap().catalogs.insert(id.to_string(), v["params"]["show_scene_catalog"].clone());
                        } else if let Some(id) = p.topic.strip_prefix("gaia/device/").and_then(|t| t.strip_suffix("/status")) {
                            let td = id.starts_with("td-dmx-");
                            if !td && !id.starts_with("laser") && !id.starts_with("td-pd") {
                                continue;
                            }
                            let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                            if let Some(cubes) = v["laser"]["cubes"].as_array() {
                                let ids = cubes.iter().filter_map(|c| c["id"].as_str().map(String::from)).collect();
                                sh.lock().unwrap().laser_cubes.insert(id.to_string(), ids);
                            }
                            if id.starts_with("td-pd") {
                                let on = ["a", "b"].into_iter().filter(|d| v["services"][format!("deck_{d}")] == "active").map(String::from).collect();
                                sh.lock().unwrap().pd_deck.insert(id.to_string(), on);
                            }
                            if !td {
                                continue;
                            }
                            let params = v["params"].as_object().map(|o| o.len()).unwrap_or(0);
                            let td = Td {
                                services: v["services"].clone(),
                                params,
                                seen: Instant::now(),
                                active_scene: v["params"]["show_active_scene"].clone(),
                                ip: v["ip"].as_str().filter(|s| s.parse::<std::net::Ipv4Addr>().is_ok()).or(v["tailscale_ip"].as_str()).unwrap_or("").to_string(),
                            };
                            sh.lock().unwrap().td.insert(id.to_string(), td);
                        }
                    }
                    Ok(_) => {}
                    Err(_) => {
                        sh.lock().unwrap().mqtt_ok = false;
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            }
        })
        .expect("thread broker");
    client
}

/// collegamento websocket con tempi massimi: 2 s per la connessione e 3 s per il saluto iniziale.
/// Con tungstenite::connect un motore che accetta la connessione mentre riparte ma non risponde
/// lasciava la Regia ferma per sempre su "Collegamento..." (2/12/2026)
pub fn ws_connect(url: &str) -> Option<tungstenite::WebSocket<crate::attesa::Attesa>> {
    use std::net::ToSocketAddrs;
    let host = url.split("://").nth(1)?.split('/').next()?;
    let addr = host.to_socket_addrs().ok()?.next()?;
    let tcp = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2)).ok()?;
    tcp.set_write_timeout(Some(std::time::Duration::from_secs(3))).ok()?;
    let (ws, _) = tungstenite::client::client(url, crate::attesa::Attesa::new(tcp, Some(std::time::Duration::from_secs(3))).ok()?).ok()?;
    Some(ws)
}


/// richiesta JSON al bridge (GET senza corpo, POST con)
pub fn bridge_json(bridge: &str, path: &str, body: Option<&Value>, timeout_s: u64) -> Option<Value> {
    let b = body.map(|v| v.to_string().into_bytes());
    let (_, out) = bridge_http(bridge, if b.is_some() { "POST" } else { "GET" }, path, b.as_deref(), timeout_s)?;
    serde_json::from_slice(&out).ok()
}

/// http/1.1 minimo verso il bridge: (codice, corpo)
fn bridge_http(bridge: &str, method: &str, path: &str, body: Option<&[u8]>, timeout_s: u64) -> Option<(u16, Vec<u8>)> {
    use std::io::{Read, Write};
    use std::net::ToSocketAddrs;
    let addr = bridge.to_socket_addrs().ok()?.next()?;

    let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(timeout_s))).ok()?;
    let b = body.unwrap_or(&[]);
    let ct = if body.is_some() { "Content-Type: application/json\r\n" } else { "" };
    write!(s, "{method} {path} HTTP/1.1\r\nHost: {}\r\n{ct}Content-Length: {}\r\nConnection: close\r\n\r\n", bridge, b.len()).ok()?;
    s.write_all(b).ok()?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).ok()?;
    let i = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
    let code: u16 = head.split_whitespace().nth(1)?.parse().ok()?;
    let body = buf[i + 4..].to_vec();
    if !head.contains("transfer-encoding: chunked") {
        return Some((code, body));
    }
    let (mut out, mut p) = (Vec::new(), 0);
    while let Some(e) = body[p..].windows(2).position(|w| w == b"\r\n") {
        let n = usize::from_str_radix(String::from_utf8_lossy(&body[p..p + e]).trim(), 16).ok()?;
        if n == 0 {
            break;
        }
        let a = p + e + 2;
        out.extend_from_slice(body.get(a..a + n)?);
        p = a + n + 2;
    }
    Some((code, out))
}

/// lo show caricato salvato dal bridge (plancia/data/show-run.json, o GAIA_SHOW_RUN), se c'e'
pub fn local_show_run() -> Option<Value> {
    let file = std::env::var_os("GAIA_SHOW_RUN").map(std::path::PathBuf::from).or_else(|| {
        let exe = std::env::current_exe().ok()?;
        exe.ancestors().map(|d| d.join("plancia").join("data").join("show-run.json")).find(|f| f.is_file())
    })?;
    let v: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    v["layout"].is_object().then_some(v)
}

fn bridge_link(addr: String, sh: Arc<Mutex<Shared>>, rx: mpsc::Receiver<String>) {
    std::thread::Builder::new()
        .name("plancia".into())
        .spawn(move || loop {
            if let Some(mut ws) = ws_connect(&format!("ws://{addr}/")) {
                let _ = ws.get_mut().set_read_timeout(Some(Duration::from_millis(50)));
                sh.lock().unwrap().bridge_ok = true;
                loop {
                    let mut dead = false;
                    while let Ok(c) = rx.try_recv() {
                        if ws.send(tungstenite::Message::text(c)).is_err() {
                            dead = true;
                        }
                    }
                    if dead {
                        break;
                    }
                    match ws.read() {
                        Ok(tungstenite::Message::Text(t)) => {
                            let t = t.as_str();
                            // il bridge manda molto altro (audio, osc...): qui solo lo stato condiviso
                            // e lo show caricato
                            if t.contains("\"type\":\"show_run\"") {
                                let Ok(v) = serde_json::from_str::<Value>(t) else { continue };
                                let rev = v["rev"].as_u64().unwrap_or(0);
                                if v["name"].is_null() {
                                    let mut g = sh.lock().unwrap();
                                    if g.run.is_some() {
                                        g.run = None;
                                        g.run_name.clear();
                                        g.run_rev = 0;
                                        g.layout_rev += 1;
                                    }
                                } else if rev != sh.lock().unwrap().run_rev {
                                    // il layout dello show (qualche MB) per http, non nel canale
                                    if let Some(r) = bridge_json(&addr, "/api/show/run", None, 20).filter(|r| r["layout"].is_object()) {
                                        let mut g = sh.lock().unwrap();
                                        g.run = Some(r["layout"].clone());
                                        g.run_name = r["name"].as_str().unwrap_or("").to_string();
                                        g.run_rev = r["rev"].as_u64().unwrap_or(rev);
                                        g.layout_rev += 1;
                                    }
                                }
                                continue;
                            }
                            if !(t.contains("\"type\":\"hello\"") || t.contains("\"type\":\"mano\"") || t.contains("\"type\":\"shared_")) {
                                continue;
                            }
                            let Ok(v) = serde_json::from_str::<Value>(t) else { continue };
                            sh.lock().unwrap().on_bridge(&v);
                        }
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                        Err(_) => break,
                    }
                }
            }
            {
                let mut g = sh.lock().unwrap();
                g.bridge_ok = false;
                // bridge spento: lo show caricato dal file che il bridge tiene (stessa macchina), cosi'
                // i motori dell'app Show continuano anche senza Plancia
                if g.run.is_none() {
                    if let Some(r) = local_show_run() {
                        g.run = Some(r["layout"].clone());
                        g.run_name = r["name"].as_str().unwrap_or("").to_string();
                        g.run_rev = r["rev"].as_u64().unwrap_or(0);
                        g.layout_rev += 1;
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        })
        .expect("thread plancia");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_dal_bridge() {
        let mut s = Shared::default();
        s.on_bridge(&json!({ "type": "hello", "sharedState": { "layout": { "a": 1, "b": 2 } } }));
        s.on_bridge(&json!({ "type": "shared_patch", "patch": { "layout": { "set": { "b": 3, "c": 4 }, "del": ["a"] } } }));
        assert_eq!(s.layout, json!({ "b": 3, "c": 4 }));
        assert_eq!(s.layout_rev, 2);
        // solo progetti: il layout non cambia
        s.on_bridge(&json!({ "type": "shared_patch", "patch": { "projects": [] } }));
        assert_eq!(s.layout_rev, 2);
    }

    #[test]
    fn base64() {
        assert_eq!(b64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(b64("YQ==").unwrap(), b"a");
        assert!(b64("a$b").is_none());
    }

    #[test]
    fn posizione_dell_orologio() {
        let c = Clock { st: json!({ "pos": 59.5, "length": 60, "loop": true, "playing": false }), at: Instant::now(), via: "UDP" };
        assert!((c.pos() - 59.5).abs() < 1e-9);
        let c = Clock { st: json!({ "pos": 70, "length": 60, "loop": false, "playing": false }), at: Instant::now(), via: "UDP" };
        assert_eq!(c.pos(), 60.0);
    }
}
