//! gaia-video, fase 1 (docs/motore-video.md): un'uscita a schermo intero, canali, scaletta con GO,
//! comandi WebSocket su 127.0.0.1:8791, stato su WebSocket e MQTT. Il modello si salva su disco e
//! dopo un riavvio il motore riprende da li' (cue in onda compreso).
//!
//!   gaia-video [--monitor DISPLAY2] [--windowed] [--port 8791] [--id ops-touring]
//!              [--video-dir C:\gaia\media\video] [--state cache\model.json] [--log video-engine.log] [--report 60]
//!
//! Prova della fase 0 (un file sul canale 1, agganciato all'orologio dello show, niente modello salvato):
//!   gaia-video --file C:\video\x.mp4 [--free] [--offset 0] [--test 1800] [--report 10]
//!
//!   --monitor N   monitor (0 = il primo) o parte del nome (DISPLAY2); --windowed: finestra 1280x720
//!   --free        orologio locale invece di quello dello show
//!   --offset S    il video parte quando l'orologio vale S secondi
//!   --test S      esce dopo S secondi con il riepilogo
//! Esc chiude solo in finestra o nella prova: a schermo intero durante lo show una tastiera non lo ferma.

mod clock;
mod engine;
mod player;
mod render;
mod ws;

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, WindowId};

struct Opts {
    file: Option<String>,
    monitor: String,
    windowed: bool,
    free: bool,
    offset: f64,
    test: Option<f64>,
    report: f64,
    log: String,
    port: u16,
    id: String,
    video_dir: PathBuf,
    state: PathBuf,
}

/// cartella del repo dall'eseguibile (video-engine/target/release/gaia-video.exe), se c'e'
fn repo_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let d = exe.parent()?.parent()?.parent()?.parent()?.to_path_buf();
    d.join("video-engine").is_dir().then_some(d)
}

fn opts() -> anyhow::Result<Opts> {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let repo = repo_dir().unwrap_or_else(|| PathBuf::from("."));
    let file = get("--file");
    Ok(Opts {
        monitor: get("--monitor").unwrap_or_else(|| "0".into()),
        windowed: a.iter().any(|x| x == "--windowed"),
        free: a.iter().any(|x| x == "--free"),
        offset: get("--offset").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        test: get("--test").and_then(|v| v.parse().ok()),
        report: get("--report").and_then(|v| v.parse().ok()).unwrap_or(if file.is_some() { 10.0 } else { 60.0 }),
        log: get("--log").unwrap_or_else(|| "video-engine.log".into()),
        port: get("--port").and_then(|v| v.parse().ok()).unwrap_or(8791),
        id: get("--id").or_else(|| std::env::var("GAIA_DEVICE_ID").ok()).unwrap_or_else(|| "gaia-video".into()),
        video_dir: get("--video-dir").or_else(|| std::env::var("VIDEO_DIR").ok()).map(PathBuf::from).unwrap_or_else(|| repo.join("media").join("video")),
        state: get("--state").map(PathBuf::from).unwrap_or_else(|| repo.join("video-engine").join("cache").join("model.json")),
        file,
    })
}

/// misure di una finestra di tempo (e del totale)
#[derive(Default, Clone)]
struct Stats {
    redraws: u64,
    new_frames: u64,
    skipped: u64,
    gap_max: f64,
    late_redraws: u64, // refresh arrivati con piu' di 1,5 intervalli di ritardo
}

impl Stats {
    fn add(&mut self, o: &Stats) {
        self.redraws += o.redraws;
        self.new_frames += o.new_frames;
        self.skipped += o.skipped;
        self.gap_max = self.gap_max.max(o.gap_max);
        self.late_redraws += o.late_redraws;
    }
}

type Loaded = (usize, u64, anyhow::Result<player::Player>);

struct App {
    o: Opts,
    clock: clock::ShowClock,
    engine: engine::Engine,
    out: Option<render::Output>,
    monitor: String,
    ws_rx: Receiver<ws::In>,
    clients: ws::Clients,
    load_tx: Sender<Loaded>,
    load_rx: Receiver<Loaded>,
    mqtt: Option<rumqttc::Client>,
    win: Stats,            // dall'ultimo rapporto nel log
    total: Stats,          // da quando e' partito
    sec: Stats,            // ultimo secondo, per lo stato
    sec_view: (f64, u64, f64), // refresh/s, ritardi, ritardo max (ms) dell'ultimo secondo
    err_win: (u64, f64, f64),  // scarto dall'orologio dall'ultimo rapporto nel log
    err_total: (u64, f64, f64),
    started: Instant,
    t_prev: f64,
    last_report: Instant,
    last_sec: Instant,
    last_state: Instant,
    last_mqtt: Instant,
    last_health: Instant,
    last_save: Instant,
    health_packets: u64,
    last_redraw: Option<Instant>,
    refresh: f64,
    log: std::fs::File,
}

impl App {
    fn line(&mut self, s: &str) {
        let s = format!("{} {s}", hms());
        println!("{s}");
        let _ = writeln!(self.log, "{s}");
    }

    fn report(&mut self, final_: bool) {
        self.total.add(&self.win);
        let st = if final_ { self.total.clone() } else { self.win.clone() };
        let secs = if final_ { self.started.elapsed().as_secs_f64() } else { self.last_report.elapsed().as_secs_f64() }.max(0.001);
        let (pos, playing, src) = self.clock.now();
        let e = if final_ { self.err_total } else { self.err_win };
        let err = if e.0 > 0 { format!(" | scarto medio {:.2} ms max {:.2} ms", e.1 / e.0 as f64, e.2) } else { String::new() };
        let mut chs = String::new();
        for (i, c) in self.engine.chans.iter().enumerate() {
            if let Some(p) = &c.player {
                let (decoded, seeks, loops, q) = p.stats();
                chs += &format!(" | CH{} decodificati {decoded} seek {seeks} loop {loops} coda {q}", i + 1);
            }
        }
        let s = format!(
            "{}{:>7.1}s | orologio {} {:.2}s {} | refresh {:.1}/s ritardi {} (max {:.1} ms) | frame nuovi {:.1}/s saltati {}{err}{chs} | client {}",
            if final_ { "RIEPILOGO " } else { "" },
            self.started.elapsed().as_secs_f64(), src, pos, if playing { "play" } else { "fermo" },
            st.redraws as f64 / secs, st.late_redraws, st.gap_max * 1000.0,
            st.new_frames as f64 / secs, st.skipped, self.clients.count()
        );
        self.line(&s);
        self.win = Stats::default();
        self.err_win = (0, 0.0, 0.0);
        self.last_report = Instant::now();
    }

    fn spawn_loads(&mut self, loads: Vec<engine::Load>) {
        for l in loads {
            let tx = self.load_tx.clone();
            let _ = std::thread::Builder::new().name("apertura".into()).spawn(move || {
                let r = player::Player::open(&l.path, l.looping, l.start);
                let _ = tx.send((l.ch, l.serial, r));
            });
        }
    }

    fn state(&self) -> Value {
        let mut s = self.engine.state();
        let (master, via, age, _) = self.clock.info();
        let (pos, playing, _) = self.clock.now();
        let (w, h) = self.out.as_ref().map(|o| o.size()).unwrap_or((0, 0));
        s["type"] = json!("state");
        s["v"] = json!(1);
        s["id"] = json!(self.o.id);
        s["ts"] = json!(unix_ms());
        s["out"] = json!({
            "monitor": self.monitor, "res": format!("{w}x{h}"), "refresh": (self.refresh * 100.0).round() / 100.0,
            "fps": (self.sec_view.0 * 10.0).round() / 10.0, "late": self.sec_view.1, "gap_max_ms": (self.sec_view.2 * 10.0).round() / 10.0,
            "late_total": self.total.late_redraws + self.win.late_redraws, "skipped_total": self.total.skipped + self.win.skipped,
            "gpu": self.out.as_ref().map(|o| o.adapter_name.clone()),
        });
        let e = self.engine.clock_err;
        s["clock"] = json!({
            "master": master, "via": via, "age_ms": age.map(|a| a.round()), "pos": (pos * 100.0).round() / 100.0, "playing": playing,
            "err_ms": if e.0 > 0 { Some((e.1 / e.0 as f64 * 100.0).round() / 100.0) } else { None },
        });
        s["uptime"] = json!(self.started.elapsed().as_secs());
        s
    }

    fn command(&mut self, m: ws::In) {
        let v: Value = match serde_json::from_str(&m.text) {
            Ok(v) => v,
            Err(e) => {
                let _ = m.reply.send(json!({ "type": "error", "error": format!("JSON non valido: {e}") }).to_string());
                return;
            }
        };
        let cmd = v["cmd"].as_str().unwrap_or("").to_string();
        if cmd == "state" {
            let _ = m.reply.send(self.state().to_string());
            return;
        }
        if cmd == "model.get" {
            let _ = m.reply.send(json!({ "type": "model", "model": self.engine.model() }).to_string());
            return;
        }
        match self.engine.handle(&v) {
            Ok(loads) => {
                if !matches!(cmd.as_str(), "ping" | "ch.set" | "master") || v["log"].as_bool() == Some(true) {
                    let short: String = m.text.chars().take(160).collect();
                    self.line(&format!("comando {short}"));
                }
                self.spawn_loads(loads);
                let _ = m.reply.send(json!({ "type": "ok", "cmd": cmd, "id": v["id"] }).to_string());
                self.last_state = Instant::now() - Duration::from_secs(1); // stato nuovo subito
            }
            Err(e) => {
                self.line(&format!("comando {cmd}: {e}"));
                let _ = m.reply.send(json!({ "type": "error", "cmd": cmd, "id": v["id"], "error": e }).to_string());
            }
        }
    }

    fn save(&mut self) {
        if self.o.file.is_some() { return; }
        let doc = json!({ "saved_ms": unix_ms(), "model": self.engine.model() });
        let tmp = self.o.state.with_extension("json.tmp");
        let r = (|| -> std::io::Result<()> {
            if let Some(d) = self.o.state.parent() { std::fs::create_dir_all(d)?; }
            std::fs::write(&tmp, serde_json::to_vec_pretty(&doc)?)?;
            std::fs::rename(&tmp, &self.o.state)
        })();
        if let Err(e) = r { self.line(&format!("modello non salvato in {}: {e}", self.o.state.display())); }
        self.engine.dirty = false;
        self.last_save = Instant::now();
    }

    fn periodic(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_sec).as_secs_f64() >= 1.0 {
            let secs = now.duration_since(self.last_sec).as_secs_f64();
            self.sec_view = (self.sec.redraws as f64 / secs, self.sec.late_redraws, self.sec.gap_max * 1000.0);
            self.sec = Stats::default();
            self.last_sec = now;
        }
        // stato alle interfacce: 4 volte al secondo (e subito dopo un comando)
        if now.duration_since(self.last_state).as_millis() >= 250 {
            self.last_state = now;
            if self.clients.count() > 0 { self.clients.broadcast(&self.state().to_string()); }
        }
        if now.duration_since(self.last_mqtt).as_secs_f64() >= 1.0 {
            self.last_mqtt = now;
            if let Some(c) = &self.mqtt {
                let topic = format!("gaia/devices/{}/video_state", self.o.id);
                let _ = c.try_publish(topic, rumqttc::QoS::AtMostOnce, true, self.state().to_string());
            }
        }
        // salute dell'orologio (docs/show-clock.md, report/<id>): pannello ⏱ della Plancia
        if now.duration_since(self.last_health).as_secs_f64() >= 2.0 {
            let secs = now.duration_since(self.last_health).as_secs_f64();
            self.last_health = now;
            let (master, _via, age, packets) = self.clock.info();
            let rate = packets.saturating_sub(self.health_packets) as f64 / secs;
            self.health_packets = packets;
            let (pos, playing, _) = self.clock.now();
            let e = std::mem::take(&mut self.engine.clock_err);
            self.err_win.0 += e.0;
            self.err_win.1 += e.1;
            self.err_win.2 = self.err_win.2.max(e.2);
            self.err_total.0 += e.0;
            self.err_total.1 += e.1;
            self.err_total.2 = self.err_total.2.max(e.2);
            if let (Some(c), Some(_)) = (&self.mqtt, &master) {
                let r = json!({
                    "v": 1, "id": format!("{}-video", self.o.id), "name": format!("Video {}", self.o.id), "kind": "video", "ts": unix_ms(),
                    "master": master, "playing": playing, "pos": (pos * 10.0).round() / 10.0, "age_ms": age.map(|a| a.round()),
                    "err_ms": if e.0 > 0 { Some((e.1 / e.0 as f64 * 10.0).round() / 10.0) } else { None },
                    "err_max_ms": if e.0 > 0 { Some((e.2 * 10.0).round() / 10.0) } else { None }, "n": e.0,
                    "gap_max_ms": (self.sec_view.2).round(), "rate_hz": (rate * 10.0).round() / 10.0,
                });
                let _ = c.try_publish(format!("gaia/show/clock/report/{}-video", self.o.id), rumqttc::QoS::AtMostOnce, false, r.to_string());
            }
        }
        // modello su disco: a ogni cambio (al massimo 1 al secondo) e ogni 5 s con un cue in onda
        let since = now.duration_since(self.last_save).as_secs_f64();
        if (self.engine.dirty && since >= 1.0) || (since >= 5.0 && self.engine.is_live()) { self.save(); }
    }

    fn frame(&mut self) {
        let now_i = Instant::now();
        if let Some(l) = self.last_redraw {
            let gap = now_i.duration_since(l).as_secs_f64();
            let late = gap > 1.5 / self.refresh;
            for s in [&mut self.win, &mut self.sec] {
                s.gap_max = s.gap_max.max(gap);
                if late { s.late_redraws += 1; }
            }
        }
        self.last_redraw = Some(now_i);
        self.win.redraws += 1;
        self.sec.redraws += 1;

        while let Ok(m) = self.ws_rx.try_recv() { self.command(m); }
        while let Ok((ch, serial, r)) = self.load_rx.try_recv() {
            if let Some(s) = self.engine.loaded(ch, serial, r) { self.line(&s); }
        }
        let now = self.started.elapsed().as_secs_f64();
        let dt = (now - self.t_prev).clamp(0.0, 0.25);
        self.t_prev = now;
        let (pos, playing, _) = self.clock.now();
        let loads = self.engine.tick(now, dt, (pos, playing));
        self.spawn_loads(loads);

        let mut new_frames = 0;
        let skipped = match self.out.as_mut() {
            Some(out) => self.engine.pull_frames(|i, f| { out.upload(i, f); new_frames += 1; }),
            None => 0,
        };
        self.win.skipped += skipped;
        self.win.new_frames += new_frames;
        self.sec.skipped += skipped;
        let layers = self.engine.layers();
        let drawn = self.out.as_mut().map(|o| o.present(&layers)).unwrap_or(false);
        if !drawn { std::thread::sleep(Duration::from_millis(5)); } // finestra ridotta: niente vsync che rallenti il giro
        self.periodic();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.out.is_some() { return; }
        let mut attrs = winit::window::Window::default_attributes().with_title("gaia-video");
        if self.o.windowed {
            attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));
            self.monitor = "finestra".into();
        } else {
            // --monitor N (ordine di winit) oppure parte del nome (DISPLAY2): l'ordine puo' non essere quello di Windows
            let all: Vec<_> = el.available_monitors().collect();
            for (i, m) in all.iter().enumerate() {
                let s = m.size();
                self.line(&format!("monitor {i}: {} {}x{} @ {:?}", m.name().unwrap_or_default(), s.width, s.height, m.position()));
            }
            let m = match self.o.monitor.parse::<usize>() {
                Ok(i) => all.get(i).cloned(),
                Err(_) => all.iter().find(|m| m.name().unwrap_or_default().to_lowercase().contains(&self.o.monitor.to_lowercase())).cloned(),
            };
            if m.is_none() { self.line(&format!("monitor \"{}\" non trovato: uso il principale", self.o.monitor)); }
            let m = m.or_else(|| el.primary_monitor());
            if let Some(m) = &m {
                self.monitor = m.name().unwrap_or_default();
                self.line(&format!("uscita su {}", self.monitor));
                self.refresh = m.refresh_rate_millihertz().map(|r| r as f64 / 1000.0).unwrap_or(60.0);
            }
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(m)));
        }
        let window = Arc::new(el.create_window(attrs).expect("finestra"));
        window.set_cursor_visible(false);
        match render::Output::new(window) {
            Ok(o) => {
                let s = format!("GPU {} | refresh monitor {:.2} Hz | orologio {}", o.adapter_name, self.refresh, self.clock.master());
                self.out = Some(o);
                self.line(&s);
            }
            Err(e) => {
                self.line(&format!("uscita: {e}"));
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key: Key::Named(NamedKey::Escape), state: ElementState::Pressed, .. }, .. } => {
                if self.o.windowed || self.o.file.is_some() { el.exit(); }
            }
            WindowEvent::Resized(s) => { if let Some(o) = self.out.as_mut() { o.resize(s.width, s.height); } }
            WindowEvent::RedrawRequested => {
                self.frame();
                if self.last_report.elapsed().as_secs_f64() >= self.o.report { self.report(false); }
                if self.o.test.is_some_and(|t| self.started.elapsed().as_secs_f64() >= t) { el.exit(); }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(o) = &self.out { o.window.request_redraw(); }
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.report(false);
        self.report(true);
        if self.engine.dirty { self.save(); }
    }
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn hms() -> String {
    let s = (unix_ms() / 1000) % 86400;
    // ora UTC: il log serve a contare, non a leggere l'ora locale
    format!("{:02}:{:02}:{:02}Z", s / 3600, (s / 60) % 60, s % 60)
}

/// priorita' alta per il processo (CPU) e per la GPU (scheduler di Windows): con TouchDesigner sulla
/// stessa GPU integrata il motore video perdeva refresh (prova del 30/11)
#[cfg(windows)]
fn high_priority() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetPriorityClass(h: isize, class: u32) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn D3DKMTSetProcessSchedulingPriorityClass(h: isize, class: i32) -> i32;
    }
    const HIGH_PRIORITY_CLASS: u32 = 0x80;
    const D3DKMT_SCHEDULINGPRIORITYCLASS_HIGH: i32 = 4;
    unsafe {
        let h = GetCurrentProcess();
        let cpu = SetPriorityClass(h, HIGH_PRIORITY_CLASS) != 0;
        let gpu = D3DKMTSetProcessSchedulingPriorityClass(h, D3DKMT_SCHEDULINGPRIORITYCLASS_HIGH);
        format!("priorita' CPU {} | priorita' GPU {}", if cpu { "alta" } else { "normale (non concessa)" }, if gpu == 0 { "alta".to_string() } else { format!("normale (0x{gpu:08x})") })
    }
}

#[cfg(not(windows))]
fn high_priority() -> String { "priorita' normale".into() }

fn mqtt_publisher(id: &str) -> rumqttc::Client {
    let v = std::env::var("GAIA_MQTT").unwrap_or_else(|_| "127.0.0.1:11883".into());
    let mut it = v.rsplitn(2, ':');
    let port = it.next().and_then(|p| p.parse().ok()).unwrap_or(11883);
    let host = it.next().unwrap_or("127.0.0.1").to_string();
    let mut mo = rumqttc::MqttOptions::new(format!("gaia-video-pub-{id}-{}", std::process::id()), host, port);
    mo.set_keep_alive(Duration::from_secs(5));
    let (client, mut conn) = rumqttc::Client::new(mo, 32);
    let _ = std::thread::Builder::new().name("mqtt".into()).spawn(move || {
        for ev in conn.iter() {
            if ev.is_err() { std::thread::sleep(Duration::from_secs(1)); }
        }
    });
    client
}

fn main() -> anyhow::Result<()> {
    let o = opts()?;
    let log = std::fs::OpenOptions::new().create(true).append(true).open(&o.log)?;
    let free = o.free;
    let clock = clock::ShowClock::start(47810, std::net::Ipv4Addr::new(239, 255, 42, 99), free)?;
    let addr = format!("127.0.0.1:{}", o.port);
    let (ws_rx, clients) = ws::start(&addr).map_err(|e| anyhow::anyhow!("porta {addr} occupata ({e}): c'e' gia' un motore video acceso?"))?;
    let (load_tx, load_rx) = mpsc::channel();
    let mqtt = Some(mqtt_publisher(&o.id));
    let engine = engine::Engine::new(o.video_dir.clone(), 4);
    let el = EventLoop::new()?;
    el.set_control_flow(ControlFlow::Poll);
    let now = Instant::now();
    let mut app = App {
        o, clock, engine, out: None, monitor: String::new(), ws_rx, clients, load_tx, load_rx, mqtt,
        win: Stats::default(), total: Stats::default(), sec: Stats::default(), sec_view: (0.0, 0, 0.0), err_win: (0, 0.0, 0.0), err_total: (0, 0.0, 0.0),
        started: now, t_prev: 0.0, last_report: now, last_sec: now, last_state: now, last_mqtt: now, last_health: now, last_save: now,
        health_packets: 0, last_redraw: None, refresh: 60.0, log,
    };
    app.line(&format!("--- gaia-video {} | ws://{addr} | id {} | cartella video {}", env!("CARGO_PKG_VERSION"), app.o.id, app.o.video_dir.display()));
    let pr = high_priority();
    app.line(&pr);

    if let Some(f) = app.o.file.clone() {
        // prova della fase 0: canale 1 agganciato all'orologio (o locale con --free), in loop
        let sync = if free { "free" } else { "clock" };
        let loads = app.engine.handle(&json!({ "cmd": "ch.load", "ch": 0, "src": f, "loop": true, "fader": 1, "sync": sync, "t": app.o.offset })).map_err(|e| anyhow::anyhow!(e))?;
        app.spawn_loads(loads);
        app.line(&format!("prova: file {f}"));
    } else if let Ok(b) = std::fs::read(&app.o.state) {
        // riprende il modello salvato; dopo un'ora ferma il cue in onda e riparte dai canali come erano
        match serde_json::from_slice::<Value>(&b) {
            Ok(doc) => {
                let elapsed = doc["saved_ms"].as_u64().map(|s| unix_ms().saturating_sub(s) as f64 / 1000.0).unwrap_or(0.0);
                let mut m = doc["model"].clone();
                let el2 = if elapsed > 3600.0 { m["live"] = Value::Null; 0.0 } else { elapsed };
                let loads = app.engine.restore(&m, el2);
                app.spawn_loads(loads);
                let s = format!("modello ripreso da {} (salvato {:.1} s fa): {} canali, {} cue{}", app.o.state.display(), elapsed, app.engine.chans.len(), app.engine.cues.len(),
                    if app.engine.is_live() { ", cue in onda ripreso" } else { "" });
                app.line(&s);
            }
            Err(e) => { let s = format!("modello in {} non leggibile ({e}): parto vuoto", app.o.state.display()); app.line(&s); }
        }
    }
    el.run_app(&mut app)?;
    Ok(())
}
