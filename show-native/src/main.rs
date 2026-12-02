//! gaia-show: lo show dal vivo (Slint, 2/12/2026; docs/show-nativo.md). La timeline dello show del
//! progetto aperto nella Plancia, con tutte le tracce, la testina che segue l'orologio dello show,
//! trasporto (play, pausa, stop, inizio, salto), GO / BACK e LIVE / TIMELINE per traccia.
//!
//! Le cue si preparano nella Plancia (web, progettazione); qui si fa andare lo show.
//!   - orologio: stato in UDP dal master (motore audio, 50 al secondo, porta 47810, anche multicast
//!     239.255.42.99); se tace, lo stato MQTT `gaia/show/clock/state` (docs/show-clock.md)
//!   - comandi all'orologio: MQTT `gaia/show/clock/command` {action, value}, come la Plancia
//!   - tracce: layout condiviso del bridge della Plancia (ws, hello / shared_patch); LIVE/TIMELINE
//!     delle tracce video, audio, laser, teste = flag `active` mandato come shared_patch (il bridge
//!     lo segue e lo gira ai tablet); luci, sequenze ed effetti = servizi di DMX Master via MQTT
//!
//!   gaia-show [--bridge 127.0.0.1:8080] [--mqtt 127.0.0.1:11883] [--finestra]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod timeline;

use serde_json::{Value, json};
use slint::{Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use timeline::{Show, Toggle};

slint::include_modules!();

const CLOCK_STATE: &str = "gaia/show/clock/state";
const CLOCK_COMMAND: &str = "gaia/show/clock/command";
const UDP_PORT: u16 = 47810;
const UDP_GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 42, 99);

/// ultimo stato dell'orologio e quando e' arrivato
#[derive(Clone)]
struct Clock {
    st: Value,
    at: Instant,
    via: &'static str,
}

impl Clock {
    fn f(&self, k: &str) -> f64 {
        self.st[k].as_f64().unwrap_or(0.0)
    }
    fn playing(&self) -> bool {
        self.st["playing"].as_bool().unwrap_or(false)
    }
    /// posizione adesso: dall'ultimo stato, avanti col tempo passato se suona
    fn pos(&self) -> f64 {
        let (len, mut p) = (self.f("length"), self.f("pos"));
        if self.playing() {
            p += self.at.elapsed().as_secs_f64() * self.st["rate"].as_f64().unwrap_or(1.0);
        }
        if len > 0.0 {
            p = if self.st["loop"].as_bool().unwrap_or(false) { p.rem_euclid(len) } else { p.clamp(0.0, len) };
        }
        p
    }
    fn fresh(&self) -> bool {
        self.at.elapsed() < Duration::from_secs(if self.via == "UDP" { 2 } else { 4 })
    }
}

type ClockCell = Arc<Mutex<Option<Clock>>>;

/// una DMX Master vista sul broker
struct Td {
    services: Value,
    params: usize,
    seen: Instant,
}

#[derive(Default)]
struct App {
    layout: Value,
    show: Show,
    layout_rev: u64,
    built_rev: u64,
    built_len: f64,
    built_td: String,
    td: HashMap<String, Td>,
    bridge_ok: bool,
    mqtt_ok: bool,
    bridge_tx: Option<Sender<String>>,
    mqtt: Option<rumqttc::Client>,
    client_rev: i64,
    note: String,
    note_at: Option<Instant>,
    // stato mostrato, per cambiare i modelli solo quando serve
    shown_now: Vec<Option<usize>>,
    shown_cue: i64,
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::default());
    static LANES: Rc<VecModel<LaneRow>> = Rc::new(VecModel::default());
    static BLOCKS: Rc<VecModel<BlockRow>> = Rc::new(VecModel::default());
    static CUES: Rc<VecModel<CueRow>> = Rc::new(VecModel::default());
}

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
}

impl App {
    /// la DMX Master accesa: tra quelle vive (2 minuti) quella con piu' parametri (dmx-master.js)
    fn dmx(&self) -> Option<(&String, &Td)> {
        let live = |t: &Td| t.seen.elapsed() < Duration::from_secs(120);
        self.td.iter().filter(|(_, t)| live(t)).max_by_key(|(_, t)| t.params).or_else(|| self.td.iter().max_by_key(|(_, t)| t.seen))
    }
    fn td_service(&self, svc: &str) -> Option<bool> {
        self.dmx().and_then(|(_, t)| t.services[svc].as_str()).and_then(|s| match s {
            "active" => Some(true),
            "inactive" => Some(false),
            _ => None,
        })
    }
    fn say(&mut self, s: impl Into<String>) {
        self.note = s.into();
        self.note_at = Some(Instant::now());
    }
    fn publish(&mut self, topic: &str, v: Value) -> bool {
        let ok = self.mqtt.as_ref().is_some_and(|c| c.try_publish(topic, rumqttc::QoS::AtLeastOnce, false, v.to_string()).is_ok());
        if !ok {
            self.say("Broker non collegato: comando non inviato");
        }
        ok
    }
    fn clock_cmd(&mut self, action: &str, value: Option<Value>) {
        let mut c = json!({ "action": action, "from": "gaia-show" });
        if let Some(v) = value {
            c["value"] = v;
        }
        self.publish(CLOCK_COMMAND, c);
    }
}

/// orologio in UDP: stesso JSON di MQTT, 50 al secondo; sulla stessa macchina arriva due volte
/// (unicast e multicast), si tiene il primo `u`
fn udp_clock(cell: ClockCell) {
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
                *cell.lock().unwrap() = Some(Clock { st: v, at: Instant::now(), via: "UDP" });
            }
        })
        .expect("thread orologio");
}

/// broker: comandi in uscita, stato dell'orologio (se l'UDP tace) e stato di DMX Master
fn mqtt_link(host: String, port: u16, cell: ClockCell, ui: slint::Weak<AppWindow>) -> rumqttc::Client {
    let mut o = rumqttc::MqttOptions::new(format!("gaia-show-{}", std::process::id()), host, port);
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
                        let _ = sub.try_subscribe("gaia/device/+/status", rumqttc::QoS::AtMostOnce);
                        let _ = ui.upgrade_in_event_loop(|_| APP.with(|a| a.borrow_mut().mqtt_ok = true));
                    }
                    Ok(rumqttc::Event::Incoming(rumqttc::Packet::Publish(p))) => {
                        if p.topic == CLOCK_STATE {
                            let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                            // lo stato retained puo' essere vecchio di ore: vale solo se e' di adesso
                            if (now_ms() - v["sent_ms"].as_f64().unwrap_or(0.0)).abs() > 5000.0 {
                                continue;
                            }
                            let mut c = cell.lock().unwrap();
                            if c.as_ref().is_none_or(|c| c.via != "UDP" || !c.fresh()) {
                                *c = Some(Clock { st: v, at: Instant::now(), via: "MQTT" });
                            }
                        } else if let Some(id) = p.topic.strip_prefix("gaia/device/").and_then(|t| t.strip_suffix("/status")) {
                            if !id.starts_with("td-dmx-") {
                                continue;
                            }
                            let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                            let id = id.to_string();
                            let params = v["params"].as_object().map(|o| o.len()).unwrap_or(0);
                            let services = v["services"].clone();
                            let _ = ui.upgrade_in_event_loop(move |_| {
                                APP.with(|a| {
                                    a.borrow_mut().td.insert(id, Td { services, params, seen: Instant::now() });
                                })
                            });
                        }
                    }
                    Ok(_) => {}
                    Err(_) => {
                        let _ = ui.upgrade_in_event_loop(|_| APP.with(|a| a.borrow_mut().mqtt_ok = false));
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            }
        })
        .expect("thread broker");
    client
}

/// bridge della Plancia: layout del progetto aperto e le sue modifiche
fn bridge_link(addr: String, ui: slint::Weak<AppWindow>, rx: Receiver<String>) {
    std::thread::Builder::new()
        .name("plancia".into())
        .spawn(move || loop {
            let url = format!("ws://{addr}/");
            if let Ok((mut ws, _)) = tungstenite::connect(&url) {
                if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_mut() {
                    let _ = s.set_read_timeout(Some(Duration::from_millis(50)));
                }
                let _ = ui.upgrade_in_event_loop(|_| APP.with(|a| a.borrow_mut().bridge_ok = true));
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
                            if !(t.contains("\"type\":\"hello\"") || t.contains("\"type\":\"shared_")) {
                                continue;
                            }
                            let Ok(v) = serde_json::from_str::<Value>(t) else { continue };
                            let _ = ui.upgrade_in_event_loop(move |_| APP.with(|a| on_bridge(&mut a.borrow_mut(), v)));
                        }
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                        Err(_) => break,
                    }
                }
            }
            let _ = ui.upgrade_in_event_loop(|_| APP.with(|a| a.borrow_mut().bridge_ok = false));
            std::thread::sleep(Duration::from_secs(2));
        })
        .expect("thread plancia");
}

fn on_bridge(a: &mut App, v: Value) {
    match v["type"].as_str() {
        Some("hello") => {
            if v["sharedState"]["layout"].is_object() {
                a.layout = v["sharedState"]["layout"].clone();
                a.layout_rev += 1;
            }
        }
        Some("shared_update") => {
            if v["state"]["layout"].is_object() {
                a.layout = v["state"]["layout"].clone();
                a.layout_rev += 1;
            }
        }
        Some("shared_patch") => {
            let p = &v["patch"]["layout"];
            if p.is_object() && a.layout.is_object() {
                if let Some(del) = p["del"].as_array() {
                    for k in del.iter().filter_map(|k| k.as_str()) {
                        a.layout.as_object_mut().unwrap().remove(k);
                    }
                }
                if let Some(set) = p["set"].as_object() {
                    for (k, x) in set {
                        a.layout[k] = x.clone();
                    }
                }
                a.layout_rev += 1;
            }
        }
        _ => {}
    }
}

/// righello: un segno ogni 5/10/15/30/60/120/300 s, al massimo 12
fn ticks(d: f64) -> Vec<Tick> {
    let step = [5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0].into_iter().find(|s| d / s <= 12.0).unwrap_or(600.0);
    let mut out = Vec::new();
    let mut t = 0.0;
    while t < d {
        out.push(Tick { x: (t / d) as f32, label: format!("{}:{:02}", (t / 60.0) as u64, (t % 60.0) as u64).into() });
        t += step;
    }
    out
}

/// stato di un interruttore: testo, la traccia segue la timeline, domanda di conferma
fn lane_state(a: &App, l: &timeline::Lane) -> (String, bool, bool, String) {
    match l.toggle {
        Toggle::None => (String::new(), true, false, String::new()),
        Toggle::Td(svc, mute) => match a.td_service(svc) {
            None => ("?".into(), false, false, String::new()),
            Some(on) if mute => {
                if on { ("MUTO".into(), false, true, "→ TIMELINE?".into()) } else { ("TIMELINE".into(), true, true, "MUTO?".into()) }
            }
            Some(on) => {
                if on { ("TIMELINE".into(), true, true, "→ LIVE?".into()) } else { ("LIVE".into(), false, true, "→ TIMELINE?".into()) }
            }
        },
        Toggle::Doc(_) => {
            if l.doc_active == Some(true) { ("TIMELINE".into(), true, true, "→ LIVE?".into()) } else { ("LIVE".into(), false, true, "→ TIMELINE?".into()) }
        }
    }
}

fn sync<T: Clone + PartialEq + 'static>(m: &VecModel<T>, rows: Vec<T>) {
    while m.row_count() > rows.len() {
        m.remove(m.row_count() - 1);
    }
    for (i, r) in rows.into_iter().enumerate() {
        if i < m.row_count() {
            if m.row_data(i).as_ref() != Some(&r) {
                m.set_row_data(i, r);
            }
        } else {
            m.push(r);
        }
    }
}

/// 30 volte al secondo: testina, tempo, cosa sta andando; tracce rifatte se cambia il progetto
fn tick(ui: &AppWindow, cell: &ClockCell) {
    let clock = cell.lock().unwrap().clone();
    APP.with(|a| {
        let mut a = a.borrow_mut();
        let len = clock.as_ref().map(|c| c.f("length")).unwrap_or(0.0);
        let td_sig = format!("{:?}", ["show_active", "show_mute_chases", "show_mute_effects"].map(|s| a.td_service(s)));
        let rebuild = a.built_rev != a.layout_rev || (a.built_len - len).abs() > 1e-6 || a.built_td != td_sig;
        if rebuild {
            a.show = timeline::from_layout(&a.layout, len);
            a.built_rev = a.layout_rev;
            a.built_len = len;
            a.built_td = td_sig;
            a.shown_now.clear();
            a.shown_cue = -2;
            ui.set_ticks(ModelRc::new(VecModel::from(ticks(a.show.duration))));
            ui.set_project(a.show.project.clone().into());
        }
        let ok = clock.as_ref().is_some_and(|c| c.fresh());
        let t = clock.as_ref().map(|c| c.pos()).unwrap_or(0.0);
        let d = a.show.duration.max(0.001);
        ui.set_clock_ok(ok);
        ui.set_clock_via(clock.as_ref().map(|c| c.via).unwrap_or("").into());
        ui.set_master(clock.as_ref().and_then(|c| c.st["master"].as_str()).unwrap_or("").into());
        ui.set_playing(ok && clock.as_ref().is_some_and(|c| c.playing()));
        ui.set_looping(clock.as_ref().is_some_and(|c| c.st["loop"].as_bool().unwrap_or(false)));
        ui.set_time_text(timeline::mmss(t).into());
        ui.set_len_text(timeline::mmss(a.show.duration).into());
        let bpm = clock.as_ref().map(|c| c.f("bpm")).filter(|b| *b > 0.0).unwrap_or(a.show.bpm);
        ui.set_bpm_text(if bpm > 0.0 { format!("{bpm:.0} BPM") } else { String::new() }.into());
        ui.set_pos((t / d).clamp(0.0, 1.0) as f32);
        ui.set_bridge_ok(a.bridge_ok);
        ui.set_mqtt_ok(a.mqtt_ok);
        if a.note_at.is_some_and(|n| n.elapsed() > Duration::from_secs(6)) {
            a.note.clear();
            a.note_at = None;
        }
        let note = if !a.bridge_ok { "Plancia (bridge) non raggiungibile: niente tracce".to_string() } else { a.note.clone() };
        ui.set_note(note.into());

        // in onda per traccia
        let now: Vec<Option<usize>> = (0..a.show.lanes.len()).map(|i| a.show.now(i, t)).collect();
        if rebuild || now != a.shown_now {
            let lanes: Vec<LaneRow> = a
                .show
                .lanes
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let (state, running, can, ask) = lane_state(&a, l);
                    let cur = now[i].and_then(|k| l.blocks.get(k)).map(|b| b.label.clone()).unwrap_or_else(|| if l.blocks.is_empty() { "nessuna cue".into() } else { "—".into() });
                    LaneRow { name: l.name.into(), state: state.into(), running, can_toggle: can, ask: ask.into(), now: cur.into(), empty: l.blocks.is_empty() }
                })
                .collect();
            let blocks: Vec<BlockRow> = a
                .show
                .lanes
                .iter()
                .enumerate()
                .flat_map(|(i, l)| {
                    let on = now[i];
                    l.blocks.iter().enumerate().map(move |(k, b)| BlockRow {
                        lane: i as i32,
                        x: (b.t0 / d) as f32,
                        w: ((b.t1 - b.t0) / d) as f32,
                        label: b.label.clone().into(),
                        on: on == Some(k),
                    })
                })
                .collect();
            LANES.with(|m| sync(m, lanes));
            BLOCKS.with(|m| sync(m, blocks));
            a.shown_now = now;
        }

        // cue delle luci: quella in onda la dice l'orologio (cue.index, da 1)
        let cur = clock.as_ref().filter(|_| ok).and_then(|c| c.st["cue"]["index"].as_i64()).unwrap_or(0);
        if rebuild || cur != a.shown_cue {
            let n = a.show.cues.len() as i64;
            let rows: Vec<CueRow> = a
                .show
                .cues
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let k = i as i64 + 1;
                    CueRow {
                        n: k as i32,
                        time: timeline::mmss(c.t).into(),
                        name: c.name.clone().into(),
                        scene: if c.scene == c.name { String::new() } else { c.scene.clone() }.into(),
                        current: k == cur,
                        next: k == cur + 1 || (cur == n && k == 1 && n > 1 && clock.as_ref().is_some_and(|c| c.st["loop"].as_bool().unwrap_or(false))),
                    }
                })
                .collect();
            let name = |k: i64| a.show.cues.get((k - 1).max(0) as usize).filter(|_| k >= 1).map(|c| c.name.clone());
            ui.set_cue_text(match name(cur) {
                Some(s) => format!("Cue {cur}/{n} · {s}"),
                None => if n > 0 { format!("{n} cue · nessuna in onda") } else { "Nessuna cue luci nel progetto".into() },
            }.into());
            ui.set_next_text(name(cur + 1).map(|s| format!("Dopo: {} · {s}", cur + 1)).unwrap_or_default().into());
            CUES.with(|m| sync(m, rows));
            a.shown_cue = cur;
        }
    });
}

fn act(f: impl FnOnce(&mut App)) {
    APP.with(|a| f(&mut a.borrow_mut()));
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    let bridge = get("--bridge").unwrap_or_else(|| "127.0.0.1:8080".into());
    let mqtt = get("--mqtt").unwrap_or_else(|| "127.0.0.1:11883".into());
    let (mhost, mport) = mqtt.rsplit_once(':').map(|(h, p)| (h.to_string(), p.parse().unwrap_or(11883))).unwrap_or((mqtt.clone(), 11883));
    if std::env::var_os("SLINT_BACKEND").is_none() {
        // SAFETY: all'avvio, prima di ogni altro thread
        unsafe { std::env::set_var("SLINT_BACKEND", "winit-software") };
    }
    let ui = AppWindow::new()?;
    ui.set_lanes(LANES.with(|m| ModelRc::from(m.clone())));
    ui.set_blocks(BLOCKS.with(|m| ModelRc::from(m.clone())));
    ui.set_cues(CUES.with(|m| ModelRc::from(m.clone())));

    let cell: ClockCell = Arc::new(Mutex::new(None));
    udp_clock(cell.clone());
    let client = mqtt_link(mhost, mport, cell.clone(), ui.as_weak());
    let (tx, rx) = mpsc::channel();
    act(|a| {
        a.mqtt = Some(client);
        a.bridge_tx = Some(tx);
    });
    bridge_link(bridge, ui.as_weak(), rx);

    ui.on_play_toggle(|| act(|a| a.clock_cmd("toggle", None)));
    ui.on_stop(|| act(|a| a.clock_cmd("stop", None)));
    ui.on_rewind(|| act(|a| a.clock_cmd("seek", Some(json!(0)))));
    ui.on_go(|| act(|a| a.clock_cmd("go", None)));
    ui.on_back(|| act(|a| a.clock_cmd("back", None)));
    ui.on_seek(|f| {
        act(|a| {
            let t = (f as f64 * a.show.duration * 100.0).round() / 100.0;
            a.clock_cmd("seek", Some(json!(t)));
        })
    });
    ui.on_cue(|n| act(|a| a.clock_cmd("cue", Some(json!(n)))));
    ui.on_toggle_lane(|i| {
        act(|a| {
            let Some(l) = a.show.lanes.get(i as usize).cloned() else { return };
            match l.toggle {
                Toggle::None => {}
                Toggle::Td(svc, _) => {
                    let Some(on) = a.td_service(svc) else { return };
                    let Some(id) = a.dmx().map(|(id, _)| id.clone()) else {
                        a.say("DMX Master non trovata sul broker");
                        return;
                    };
                    a.publish(&format!("gaia/device/{id}/command"), json!({ "action": if on { "disable" } else { "enable" }, "service": svc }));
                }
                Toggle::Doc(key) => {
                    let on = l.doc_active != Some(true);
                    let patch = a.show.doc_patch(&a.layout, key, on);
                    a.client_rev += 1;
                    let msg = json!({ "type": "shared_patch", "patch": patch, "clientRevision": a.client_rev }).to_string();
                    if a.bridge_tx.as_ref().is_some_and(|t| t.send(msg).is_ok()) && a.bridge_ok {
                        // il bridge gira la patch agli altri, non a chi l'ha mandata: si applica qui
                        on_bridge(a, json!({ "type": "shared_patch", "patch": patch }));
                    } else {
                        a.say("Plancia non collegata: traccia non cambiata");
                    }
                }
            }
        })
    });

    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(33), {
        let w = ui.as_weak();
        move || {
            if let Some(ui) = w.upgrade() {
                tick(&ui, &cell);
            }
        }
    });
    if !args.iter().any(|a| a == "--finestra") {
        let w = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(150), move || {
            if let Some(ui) = w.upgrade() {
                ui.window().set_maximized(true);
            }
        });
    }
    ui.run()
}
