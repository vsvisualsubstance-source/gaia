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
//!   --standalone  Regia Standalone: niente MQTT, orologio locale, audio sulla scheda locale
//!   --audio-out [IP:]PORTA  audio delle sorgenti NDI in VBAN al motore audio (default 127.0.0.1:6981,
//!                 "off" = si scarta); --audio-name NOME del flusso (default "Video"). audio.rs
//!                 "local" o "local:SCHEDA" (default con --standalone): il motore suona lui, con
//!                 l'audio dei video, i cue audio e le tracce audio della timeline
//! Esc chiude solo in finestra o nella prova: a schermo intero durante lo show una tastiera non lo ferma.
// lo stato di un canale (engine.rs) ha piu' voci di quante ne regga json! col limite normale
#![recursion_limit = "256"]

// Scritte che non fanno mai cadere il motore (come gaia-audio): riavviato l'agent, il motore resta
// acceso (adottato) ma il suo stdout e' la pipe del vecchio agent, che non c'e' piu'. Con i println!
// di std la prima riga dopo (stato ogni 60 s, un collegamento) faceva uscire il motore: proiettore
// nero e watchdog che lo rilanciava (4/12/2026). Valgono in tutti i moduli dichiarati qui sotto.
macro_rules! println {
    ($($t:tt)*) => {{ use std::io::Write as _; let _ = writeln!(std::io::stdout(), $($t)*); }};
}
macro_rules! eprintln {
    ($($t:tt)*) => {{ use std::io::Write as _; let _ = writeln!(std::io::stderr(), $($t)*); }};
}

mod aplayer;
mod audio;
mod audio_in;
mod text;
mod tessuto;
mod spectra;
mod corde;
mod corde2;
mod creste2;
mod rilievo;
mod linee;
mod rette;
mod dati;
mod processi;
mod griglie;
mod trio;
mod fluido;
mod blob_vede;
mod chiusa;
mod coda;
mod plexus;
mod wireframe;
mod cristalli;
mod micelio;
mod tavole;
mod blob;
mod spectra2;
mod disegno;
mod tavole_geo;
mod lente;
mod catena;
mod creste;
mod lava;
mod pagina;
mod programma;
mod cellule;
mod lettere;
mod testi;
mod veli;
mod check;
mod clock;
mod engine;
mod giro;
mod player;
mod rec;
mod rtx;
mod comp;
mod curtain;
mod devices;
mod mapping;
mod monitors;
mod ndi_preview;
mod protezione;
mod rampe;
mod ws;

use serde_json::{Value, json};
use std::io::Write;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::WindowId;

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
    /// Regia Standalone (docs/regia-standalone.md): niente MQTT, orologio locale, niente VBAN
    standalone: bool,
}

/// cartella del repo dall'eseguibile (target/release/gaia-video.exe del workspace), se c'e'
fn repo_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find(|d| d.join("video-engine").is_dir()).map(|d| d.to_path_buf())
}

fn opts() -> anyhow::Result<Opts> {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let repo = repo_dir().unwrap_or_else(|| PathBuf::from("."));
    let file = get("--file");
    Ok(Opts {
        // "esterno" = il primo monitor che non e' il principale: mai a schermo intero sul desktop della regia
        monitor: get("--monitor").unwrap_or_else(|| "esterno".into()),
        windowed: a.iter().any(|x| x == "--windowed"),
        free: a.iter().any(|x| x == "--free" || x == "--standalone"),
        standalone: a.iter().any(|x| x == "--standalone"),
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
    persi: u64,        // fotogrammi davvero persi (giro.rs): il ritardo non e' stato recuperato
    cause: [u64; 7],   // ritardi per tappa cresciuta (giro::TAPPE)
}

impl Stats {
    fn add(&mut self, o: &Stats) {
        self.redraws += o.redraws;
        self.new_frames += o.new_frames;
        self.skipped += o.skipped;
        self.gap_max = self.gap_max.max(o.gap_max);
        self.late_redraws += o.late_redraws;
        self.persi += o.persi;
        for (a, b) in self.cause.iter_mut().zip(o.cause) { *a += b; }
    }
}

type Loaded = (usize, u64, anyhow::Result<player::Player>);

struct App {
    o: Opts,
    clock: clock::ShowClock,
    engine: engine::Engine,
    comp: Option<comp::Comp>,
    monitors: Vec<Value>,             // per lo stato: device, nome vero, codice, dimensioni, principale
    wins_rev: u64,                    // outputs_rev applicato alle finestre
    forced_window: bool,
    /// misura esatta delle uscite senza bordi: Windows non la deve cambiare con lo zoom (vedi make_window)
    fixed: HashMap<WindowId, winit::dpi::PhysicalSize<u32>>,
    pv_want: HashMap<String, (f64, u32)>, // anteprime chieste: chiave -> (al secondo, larghezza)
    // chi le chiede ("from" del comando: Regia nativa, Regia web, Plancia...): ognuno ha le sue e
    // pv_want e' l'unione di quelle non scadute, cosi' una Plancia che guarda il programma sul LED
    // wall non toglie le anteprime alla Regia (3/12/2026)
    pv_req: HashMap<String, (HashMap<String, (f64, u32)>, Instant)>,
    pv_until: Instant,                     // valgono fino a qui (le interfacce le richiedono ogni secondo)
    pv_last: HashMap<String, Instant>,
    jpeg_tx: mpsc::SyncSender<(String, u32, u32, Vec<u8>)>,
    ndi_pv: ndi_preview::NdiPreviews, // anteprime "ndi:<nome>" (ndi_preview.rs)
    canvas_tx: mpsc::SyncSender<(usize, Vec<u8>)>,
    recorder: Option<rec::Recorder>, // registrazione in corso (o in chiusura)
    export: Option<Export>,          // Esporta sequenza / Esporta timeline (Regia Standalone)
    rec_stopping: bool,
    rec_next: Instant,               // prossimo frame da registrare
    rec_last: Option<rec::Info>,     // ultima registrazione finita (per lo stato)
    audio_in: audio_in::AudioIn,
    // testo disegnato qui (sorgente "text"): richieste al thread che disegna, ultima per canale
    text_tx: mpsc::SyncSender<(usize, text::Txt, f64, u32, u32)>,
    /// Spectra (spectra.rs): canale, parametri, spettro, colpo, risoluzione
    spx_tx: mpsc::SyncSender<(usize, spectra::Spx, Option<std::sync::Arc<audio_in::Spec>>, f32, u32, u32)>,
    spx_last: HashMap<usize, Instant>,
    text_last: HashMap<usize, (String, Instant)>,     // reattivita' audio: suono dal motore audio o da un ingresso
    ndi_ips: String,                 // PC in cui si cercano le sorgenti NDI (oltre alla ricerca automatica)
    sources: devices::Shared,        // sorgenti NDI e webcam trovate           // WebP della Regia da decodificare
    canvas_rx: Receiver<(usize, u32, u32, Vec<u8>)>,          // decodificate: canale, larghezza, altezza, RGBA              // monitor delle uscite assente: finestre normali finche' non torna
    last_mon_check: Instant,
    monitor: String,
    ws_rx: Receiver<ws::In>,
    clients: ws::Clients,
    load_tx: Sender<Loaded>,
    load_rx: Receiver<Loaded>,
    load_queue: Vec<engine::Load>,               // sorgenti che aspettano di aprirsi (open_next)
    load_calm: Instant, // ultima richiesta o apertura finita: prima della prossima fuori onda si aspetta un attimo
    load_slow: Option<(usize, u64, Instant)>,    // file fuori onda in apertura: canale, serie, da quando
    /// l'ultimo giro in ritardo: per un po' le anteprime pesanti si fanno da parte
    late_at: Option<Instant>,
    lates: Vec<Instant>,          // ritardi dell'ultimo secondo
    prot: protezione::Protezione,
    prot_giu: Vec<usize>,         // i ridotti che il pubblico vede
    tight: (Instant, u64),        // in affanno fino a, durata dell'ultima volta (s)
    /// salvataggio del modello: ultimo scritto su disco ed eventuale errore da riportare
    saved: Arc<std::sync::Mutex<(u64, Option<String>)>>,
    save_no: u64,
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
    /// {cmd:"quit"} (solo --standalone): la Regia Standalone si chiude e chiude il suo motore
    quit: bool,
    health_packets: u64,
    last_redraw: Option<Instant>,
    persi: Option<giro::Persi>,
    cause: giro::Cause,
    tappe: giro::Tempi,           // tempi del giro in corso
    fine_giro: Option<Instant>,
    righe_rit: u32,               // ritardi gia' scritti uno per uno in questo minuto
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
        // tempo della scheda video per frame, per tappa (comp.rs, Timer)
        let gpu = self.comp.as_mut().and_then(|c| c.take_gpu_ms()).map(|g| format!(" | GPU {:.1} ms (generatori {:.1} canali {:.1} mix {:.1} anteprime {:.1} uscite {:.1})",
            g.iter().sum::<f64>(), g[0], g[1], g[2], g[3], g[4])).unwrap_or_default();
        let mut cause: Vec<(u64, &str)> = st.cause.iter().copied().zip(giro::TAPPE).filter(|x| x.0 > 0).collect();
        cause.sort_by_key(|c| std::cmp::Reverse(c.0));
        let cause = if cause.is_empty() { String::new() } else { format!("; {}", cause.iter().map(|(n, t)| format!("{t} {n}")).collect::<Vec<_>>().join(", ")) };
        self.righe_rit = 0;
        let s = format!(
            "{}{:>7.1}s | orologio {} {:.2}s {} | refresh {:.1}/s ritardi {} (max {:.1} ms{cause}) persi {} | frame nuovi {:.1}/s saltati {}{err}{chs}{gpu} | client {}",
            if final_ { "RIEPILOGO " } else { "" },
            self.started.elapsed().as_secs_f64(), src, pos, if playing { "play" } else { "fermo" },
            st.redraws as f64 / secs, st.late_redraws, st.gap_max * 1000.0, st.persi,
            st.new_frames as f64 / secs, st.skipped, self.clients.count()
        );
        self.line(&s);
        self.win = Stats::default();
        self.err_win = (0, 0.0, 0.0);
        self.last_report = Instant::now();
    }

    /// testo disegnato dal motore: fermo = solo quando cambia (o il canale non l'ha ancora),
    /// animato = 30 volte al secondo, come la Regia web. Il disegno e' nel thread "testo"
    fn text_jobs(&mut self) {
        let (w, h) = self.engine.res;
        for (i, c) in self.engine.chans.iter().enumerate() {
            if c.cfg.src != "text" { continue; }
            let sig = format!("{:?}|{w}x{h}", c.cfg.txt);
            let due = match self.text_last.get(&i) {
                None => true,
                Some((s, at)) => if c.cfg.txt.animated() { at.elapsed() >= Duration::from_millis(33) }
                                 else { *s != sig || (!c.has_frame && at.elapsed() >= Duration::from_millis(500)) },
            };
            if due && self.text_tx.try_send((i, c.cfg.txt.clone(), c.time, w, h)).is_ok() {
                self.text_last.insert(i, (sig, Instant::now()));
            }
        }
    }

    /// Spectra: un frame ogni 33 ms per canale, con lo spettro di adesso (None = nessun audio)
    fn spectra_jobs(&mut self) {
        let (w, h) = self.engine.res;
        let mut spec = None;
        for (i, c) in self.engine.chans.iter().enumerate() {
            if c.cfg.src != "spectra" { continue; }
            if self.spx_last.get(&i).is_some_and(|at| at.elapsed() < Duration::from_millis(33)) { continue; }
            let s = spec.get_or_insert_with(|| self.audio_in.spec()).clone();
            if self.spx_tx.try_send((i, c.cfg.spx.clone(), s, self.engine.aenv[4], w, h)).is_ok() {
                self.spx_last.insert(i, Instant::now());
            }
        }
    }

    /// sorgenti da aprire: in coda, le apre `open_next`
    fn spawn_loads(&mut self, loads: Vec<engine::Load>) {
        if !loads.is_empty() { self.load_calm = Instant::now(); }
        self.load_queue.extend(loads);
        self.open_next();
    }

    /// chi ha bisogno dell'immagine piena oltre al programma: uscite e registrazione
    fn need(&self) -> engine::Need {
        let mut need = engine::Need::default();
        for o in &self.engine.outputs { need.add(&o.src); }
        if let Some(r) = &self.recorder { need.add(&r.src); } // un'uscita registrata e' gia' fra quelle sopra
        self.engine.guardati(&mut need, &mut Vec::new());
        need
    }

    /// priorita' a chi e' in onda: le sorgenti in onda (e quelle dal vivo, che aspettano la rete) si
    /// aprono subito; i file fuori onda uno alla volta e con priorita' bassa, il cue in standby per
    /// primo. Un canale che va in onda mentre aspetta passa davanti; chi ha gia' cambiato sorgente si
    /// salta. Un file che non si decide ad aprirsi non tiene fermi gli altri oltre 2 secondi
    fn open_next(&mut self) {
        if self.load_queue.is_empty() { return; }
        let need = self.need();
        let q = std::mem::take(&mut self.load_queue);
        let (now, mut later): (Vec<_>, Vec<_>) = q.into_iter().filter(|l| self.engine.load_wanted(l))
            .partition(|l| l.live || if l.ch == engine::PRE_ID { self.engine.pre_urgent() } else { self.engine.on_air(l.ch, &need) });
        for l in now { self.open(l, false); }
        let busy = self.load_slow.is_some_and(|(_, _, t)| t.elapsed().as_secs_f64() < 2.0);
        // un quarto di secondo di calma: scorrendo i file si apre solo quello su cui ci si ferma
        if !busy && !later.is_empty() && self.load_calm.elapsed().as_millis() >= 250 {
            let k = later.iter().position(|l| l.ch == engine::PRE_ID).unwrap_or(0);
            let l = later.remove(k);
            self.load_slow = Some((l.ch, l.serial, Instant::now()));
            self.open(l, true);
        }
        self.load_queue = later;
    }

    fn open(&mut self, l: engine::Load, slow: bool) {
        {
            let tx = self.load_tx.clone();
            // NDI: indirizzo dalla ricerca, se c'e'
            let url = l.path.strip_prefix("ndi:").and_then(|n| self.sources.lock().unwrap().ndi.iter().find(|x| x.0 == n).map(|x| x.1.clone()));
            let _ = std::thread::Builder::new().name("apertura".into()).spawn(move || {
                if slow { thread_priority(-1); }
                let r = if l.live {
                    player::LiveSrc::parse(&l.path).ok_or_else(|| anyhow::anyhow!("sorgente sconosciuta"))
                        .map(|s| match s { player::LiveSrc::Ndi(n, _) => player::LiveSrc::Ndi(n, url), o => o })
                        .and_then(player::Player::open_live)
                } else {
                    player::Player::open(&l.path, l.looping, l.start, slow)
                };
                let _ = tx.send((l.ch, l.serial, r));
            });
        }
    }

    fn state(&self) -> Value {
        let mut s = self.engine.state();
        let (master, via, age, _) = self.clock.info();
        let (pos, playing, _) = self.clock.now();
        let (w, h) = self.comp.as_ref().and_then(|c| c.wins.first()).map(|x| x.size()).unwrap_or((0, 0));
        s["type"] = json!("state");
        s["v"] = json!(1);
        s["id"] = json!(self.o.id);
        s["ts"] = json!(unix_ms());
        s["out"] = json!({
            "monitor": self.monitor, "res": format!("{w}x{h}"), "refresh": (self.refresh * 100.0).round() / 100.0,
            "fps": (self.sec_view.0 * 10.0).round() / 10.0, "late": self.sec_view.1, "gap_max_ms": (self.sec_view.2 * 10.0).round() / 10.0,
            "late_total": self.total.late_redraws + self.win.late_redraws, "lost_total": self.total.persi + self.win.persi, "skipped_total": self.total.skipped + self.win.skipped,
            "gpu": self.comp.as_ref().map(|c| c.adapter_name.clone()),
            "rtx": self.comp.as_ref().and_then(|c| c.rtx_status()),
            "rtx_ch": self.comp.as_ref().map(|c| c.rtx_chans()).unwrap_or_default(),
            "windows": self.comp.as_ref().map(|c| c.wins.iter().map(|x| json!({ "id": x.id, "mon": x.mon, "res": format!("{}x{}", x.size().0, x.size().1) })).collect::<Vec<_>>()),
        });
        s["prot"] = json!({ "on": self.engine.prot, "giu": self.prot_giu });
        let e = self.engine.clock_err;
        s["clock"] = json!({
            "master": master, "via": via, "age_ms": age.map(|a| a.round()), "pos": (pos * 100.0).round() / 100.0, "playing": playing,
            "err_ms": if e.0 > 0 { Some((e.1 / e.0 as f64 * 100.0).round() / 100.0) } else { None },
        });
        s["uptime"] = json!(self.started.elapsed().as_secs());
        s["rec"] = self.rec_state();
        s["exp"] = self.export_state();
        s["audio"] = match audio::status() {
            Some((to, name, sent, feeds, level)) => json!({ "to": to, "name": name, "packets": sent, "feeds": feeds, "level": (level * 1000.0).round() / 1000.0 }),
            None => Value::Null,
        };
        {
            let src = self.sources.lock().unwrap();
            s["sources"] = json!({ "ndi": src.ndi.iter().map(|(n, u)| json!({ "name": n, "url": u })).collect::<Vec<_>>(), "cams": src.cams, "mics": src.mics, "ndi_ips": self.ndi_ips });
        }
        // anteprime NDI (ndi_preview.rs): la Plancia le chiede al motore se c'e' questo campo
        s["ndi_previews"] = self.ndi_pv.status();
        {
            let (ok, err, from) = self.audio_in.status();
            s["audio_in"]["ok"] = json!(ok);
            s["audio_in"]["err"] = json!(err);
            s["audio_in"]["from"] = json!(from);
        }
        s["monitors"] = json!(self.monitors);
        s["default_monitor"] = json!(self.o.monitor);
        s["res"] = json!(format!("{}x{}", self.engine.res.0, self.engine.res.1));
        s["regia"] = json!(self.engine.regia_at.map(|t| self.started.elapsed().as_secs_f64() - t < 2.0).unwrap_or(false));
        s
    }

    fn command(&mut self, m: ws::In) {
        if let Some(b) = m.bin {
            // [b'C'][canale][WebP]: immagine di un canale disegnato dalla Regia (testo)
            if b.len() > 2 && b[0] == b'C' { let _ = self.canvas_tx.try_send((b[1] as usize, b[2..].to_vec())); }
            return;
        }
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
        if cmd == "quit" && self.o.standalone {
            self.save(true);
            self.quit = true;
            let _ = m.reply.send(json!({ "type": "ok", "cmd": cmd }).to_string());
            return;
        }
        if cmd == "preview" {
            // {cmd:"preview", want:{pgm:15, A:[6,320], c0:5, ...}}: chiave -> al secondo, o [al secondo, larghezza]
            let mut mine = HashMap::new();
            if let Some(w) = v["want"].as_object() {
                for (k, x) in w {
                    let (fps, pw) = match x { Value::Array(a) => (a.first().and_then(|f| f.as_f64()).unwrap_or(5.0), a.get(1).and_then(|f| f.as_u64()).unwrap_or(320) as u32), _ => (x.as_f64().unwrap_or(5.0), 320) };
                    let ndi = k.strip_prefix(ndi_preview::PREFIX).is_some_and(|n| !n.is_empty() && k.len() <= 200);
                    if ndi || k == "pgm" || k == "A" || k == "B" || k.strip_prefix('c').is_some_and(|n| n.parse::<usize>().is_ok()) { mine.insert(k.clone(), (fps.clamp(0.5, 30.0), pw.clamp(32, 1920))); }
                }
            }
            let until = Instant::now() + Duration::from_secs(3);
            self.pv_req.insert(v["from"].as_str().unwrap_or("").chars().take(64).collect(), (mine, until));
            self.pv_until = self.pv_until.max(until);
            return;
        }
        if cmd == "exp.seq" || cmd == "exp.tl" || cmd == "exp.stop" {
            let r = self.export_cmd(&cmd, &v);
            let _ = m.reply.send(match r {
                Ok(()) => json!({ "type": "ok", "cmd": cmd }),
                Err(e) => { self.line(&format!("export: {e}")); json!({ "type": "error", "cmd": cmd, "error": e.to_string() }) }
            }.to_string());
            self.last_state = Instant::now() - Duration::from_secs(1);
            return;
        }
        if cmd == "rec.start" {
            let r = self.rec_start(&v);
            let _ = m.reply.send(match r {
                Ok(file) => json!({ "type": "ok", "cmd": cmd, "file": file }),
                Err(e) => { self.line(&format!("registrazione: {e}")); json!({ "type": "error", "cmd": cmd, "error": e.to_string() }) }
            }.to_string());
            self.last_state = Instant::now() - Duration::from_secs(1);
            return;
        }
        if cmd == "rec.stop" {
            if let Some(r) = &self.recorder { if !self.rec_stopping { r.stop(); self.rec_stopping = true; self.line("registrazione: fermo, chiudo il file"); } }
            let _ = m.reply.send(json!({ "type": "ok", "cmd": cmd }).to_string());
            self.last_state = Instant::now() - Duration::from_secs(1);
            return;
        }
        if cmd == "show.check" {
            // Verifica show (check.rs): apre una volta i file di scaletta e timeline, risponde a chi l'ha chiesta
            let items = self.engine.check_items();
            let r = match crate::check::start(items, m.reply.clone()) {
                Ok(()) => json!({ "type": "ok", "cmd": cmd }),
                Err(e) => json!({ "type": "error", "cmd": cmd, "error": e }),
            };
            let _ = m.reply.send(r.to_string());
            return;
        }
        if cmd == "peaks" {
            // {cmd:"peaks", path}: forma d'onda di un file audio, risposta {type:"peaks"} a chi l'ha chiesta
            if let Some(p) = v["path"].as_str() {
                let r = m.reply.clone();
                crate::aplayer::peaks(p, move |s| { let _ = r.send(s); });
            }
            return;
        }
        // {cmd:"ndi.ips", ips:"a,b"}: PC in cui cercare le sorgenti NDI, dal prossimo avvio del motore
        // (la libreria NDI legge la configurazione una volta sola)
        if cmd == "ndi.ips" {
            let ips = v["ips"].as_str().unwrap_or("");
            let ok = ips.len() < 500 && ips.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, '.' | ',' | ':'));
            let r = if ok { devices::save_ips(&ndi_dir(&self.o), ips).map_err(|e| e.to_string()) } else { Err("indirizzi IP non validi".into()) };
            match r {
                Ok(()) => { self.ndi_ips = ips.to_string(); self.line(&format!("NDI: dal prossimo avvio cerco anche in {ips:?}")); }
                Err(e) => self.line(&format!("NDI: indirizzi non salvati: {e}")),
            }
            return;
        }
        if cmd == "model.get" {
            let _ = m.reply.send(json!({ "type": "model", "model": self.engine.model() }).to_string());
            return;
        }
        match self.engine.handle(&v) {
            Ok(loads) => {
                if !matches!(cmd.as_str(), "ping" | "ch.set" | "vj" | "master" | "xf" | "regia.frame") || v["log"].as_bool() == Some(true) {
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

    /// {cmd:"rec.start", src: pgm|A|B|c<n>|o<id uscita>, fps, br (Mbit/s), audio, name, dir?,
    /// asrc?: clip|in|both|none (Standalone: il mix del motore e/o l'ingresso `adev`, "" = predefinito)}
    fn rec_start(&mut self, v: &Value) -> anyhow::Result<String> {
        if self.recorder.is_some() { anyhow::bail!("c'e' gia' una registrazione in corso"); }
        let src = v["src"].as_str().unwrap_or("pgm").to_string();
        let fps = v["fps"].as_f64().unwrap_or(30.0).clamp(1.0, 60.0).round() as u32;
        let br = v["br"].as_f64().unwrap_or(16.0);
        let adev = v["adev"].as_str().unwrap_or("").to_string();
        let audio = match v["asrc"].as_str() {
            Some("none") => rec::RecAudio::None,
            Some(a @ ("clip" | "in" | "both")) => {
                let clip = if a != "in" { audio::rec_tap() } else { None };
                // senza il mix del motore (in show) l'audio delle clip e' quello che suona Windows
                if a == "clip" && clip.is_none() { rec::RecAudio::Windows } else { rec::RecAudio::Mix { clip, input: (a != "clip").then_some(adev) } }
            }
            _ => if v["audio"].as_bool().unwrap_or(false) { rec::RecAudio::Windows } else { rec::RecAudio::None },
        };
        let what = match &audio { rec::RecAudio::None => "", rec::RecAudio::Windows => " | audio di Windows", rec::RecAudio::Mix { clip: Some(_), input: Some(_) } => " | audio del motore + ingresso", rec::RecAudio::Mix { clip: Some(_), .. } => " | audio del motore", _ => " | audio dall'ingresso" };
        let name = v["name"].as_str().unwrap_or("regia");
        // dimensioni: un'uscita come la sua finestra (al massimo 3840), il resto come la scena
        let (mut w, mut h) = self.engine.res;
        if let Some(id) = src.strip_prefix('o').and_then(|n| n.parse::<i64>().ok()) {
            if let Some((ww, wh)) = self.comp.as_ref().and_then(|c| c.wins.iter().find(|x| x.id == id)).map(|x| x.size()) { (w, h) = (ww, wh); }
            if w > 3840 { h = (h as u64 * 3840 / w as u64) as u32; w = 3840; }
        }
        let (w, h) = (w.max(2) & !1, h.max(2) & !1);
        let dir = match v["dir"].as_str().filter(|d| !d.is_empty()) { Some(d) => PathBuf::from(d), None => self.o.video_dir.join("registrazioni") };
        // frame riletti per la registrazione di prima: non sono di questa
        if let Some(c) = self.comp.as_mut() { let _ = c.take_rec(); }
        let r = rec::Recorder::start(dir, name, &src, w, h, fps, br, audio)?;
        let i = r.info.lock().unwrap().clone();
        let s = format!("registrazione: {} | {src} {w}x{h} {fps} fps {br} Mbit/s | {}{}", i.path.display(), i.encoder, if i.audio { what } else { "" });
        self.line(&s);
        self.rec_next = Instant::now();
        self.recorder = Some(r);
        self.rec_stopping = false;
        Ok(i.path.to_string_lossy().replace('\\', "/"))
    }

    /// {cmd:"exp.seq", list:[k...], lens:[s...], tail, rec:{...}}: i cue lanciati in ordine con le
    /// loro transizioni e registrati in tempo reale (Esporta sequenza della v8). La durata di ogni cue
    /// e' quella vera appena si sa (file in onda, cue audio), se no quella stimata dalla Regia.
    /// {cmd:"exp.tl", rec:{...}}: la timeline dall'inizio (o dal loop) alla fine, registrata.
    /// {cmd:"exp.stop"}: ferma l'export e chiude il file
    fn export_cmd(&mut self, cmd: &str, v: &Value) -> anyhow::Result<()> {
        if cmd == "exp.stop" {
            if self.export.take().is_some() { self.rec_stop(); self.line("export: fermato"); }
            return Ok(());
        }
        if self.recorder.is_some() || self.export.is_some() { anyhow::bail!("c'e' gia' una registrazione in corso"); }
        let rec = if v["rec"].is_object() { v["rec"].clone() } else { json!({}) };
        if cmd == "exp.seq" {
            let list: Vec<usize> = v["list"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|k| k as usize)).collect()).unwrap_or_default();
            if list.is_empty() { anyhow::bail!("nessun cue da esportare: spunta la colonna Exp"); }
            let lens: Vec<f64> = v["lens"].as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(8.0)).collect()).unwrap_or_default();
            let tail = v["tail"].as_f64().unwrap_or(1.0).clamp(0.0, 60.0);
            // da nero: timeline ferma, canali a zero, niente in onda, cue audio via
            let _ = self.engine.handle(&json!({ "cmd": "panic", "t": 0 }));
            let tot = lens.iter().sum::<f64>() + tail;
            self.rec_start(&rec)?;
            let n = list.len();
            self.export = Some(Export { kind: ExpKind::Seq { list, lens, pos: None, at: Instant::now() + Duration::from_millis(150), tail, stop_at: None }, t0: Instant::now(), tot, n });
            self.line(&format!("export della sequenza: {n} cue, circa {tot:.0} s"));
        } else {
            let (_, _, a, b) = self.engine.vtl_info();
            if b - a < 0.1 { anyhow::bail!("la timeline e' vuota"); }
            let _ = self.engine.handle(&json!({ "cmd": "vtl.play", "on": false, "internal": true }));
            let _ = self.engine.handle(&json!({ "cmd": "vtl.seek", "t": a }));
            self.rec_start(&rec)?;
            let l = self.engine.handle(&json!({ "cmd": "vtl.play", "on": true, "internal": true })).unwrap_or_default();
            self.spawn_loads(l);
            self.export = Some(Export { kind: ExpKind::Tl { end: b, last: a }, t0: Instant::now(), tot: b - a, n: 0 });
            self.line(&format!("export della timeline: {a:.1} - {b:.1} s"));
        }
        Ok(())
    }

    fn rec_stop(&mut self) {
        if let Some(r) = &self.recorder { if !self.rec_stopping { r.stop(); self.rec_stopping = true; self.line("registrazione: fermo, chiudo il file"); } }
    }

    fn export_tick(&mut self) {
        let Some(e) = self.export.as_mut() else { return };
        // la registrazione e' caduta (o fermata a mano): l'export finisce
        if self.recorder.is_none() || self.rec_stopping {
            self.export = None;
            self.line("export interrotto: la registrazione si e' fermata");
            return;
        }
        let now = Instant::now();
        let mut fire = None;
        let mut tail = None;
        let mut done = false;
        match &mut e.kind {
            ExpKind::Seq { list, lens, pos, at, tail: tl, stop_at } => {
                if let Some(s) = stop_at {
                    done = now >= *s;
                } else {
                    // il cue in corso finisce alla sua durata vera, appena si sa (file aperto, audio)
                    let due = match *pos {
                        None => *at,
                        Some(p) => {
                            let span = self.engine.cue_span_now(list[p]).unwrap_or(lens.get(p).copied().unwrap_or(8.0));
                            *at + Duration::from_secs_f64(span.clamp(0.05, 86400.0))
                        }
                    };
                    if now >= due {
                        let p = pos.map(|p| p + 1).unwrap_or(0);
                        *pos = Some(p);
                        *at = now;
                        if p >= list.len() {
                            tail = Some(*tl);
                            *stop_at = Some(now + Duration::from_secs_f64(*tl + 0.25));
                        } else {
                            fire = Some(list[p]);
                        }
                    }
                }
            }
            ExpKind::Tl { end, last } => {
                let (t, playing, ..) = self.engine.vtl_info();
                // fine, o la timeline e' ripartita da capo (loop) o si e' fermata
                done = t >= *end - 0.02 || t + 0.5 < *last || !playing;
                *last = t;
            }
        }
        if let Some(k) = fire {
            self.engine.sb = k;
            match self.engine.handle(&json!({ "cmd": "cue.go", "i": k })) {
                Ok(l) => self.spawn_loads(l),
                Err(err) => self.line(&format!("export: cue {}: {err}", k + 1)),
            }
        }
        if let Some(d) = tail { let _ = self.engine.handle(&json!({ "cmd": "panic", "t": d })); }
        if done {
            if matches!(self.export.as_ref().map(|e| &e.kind), Some(ExpKind::Tl { .. })) { let _ = self.engine.handle(&json!({ "cmd": "vtl.stop", "internal": true })); }
            self.export = None;
            self.rec_stop();
            self.line("export finito");
        }
    }

    fn export_state(&self) -> Value {
        let Some(e) = &self.export else { return Value::Null };
        let el = e.t0.elapsed().as_secs_f64();
        match &e.kind {
            ExpKind::Seq { pos, stop_at, .. } => json!({ "kind": "seq", "pos": pos.map(|p| (p + 1).min(e.n)).unwrap_or(0), "n": e.n, "el": (el * 10.0).round() / 10.0, "tot": (e.tot * 10.0).round() / 10.0, "tail": stop_at.is_some() }),
            ExpKind::Tl { .. } => json!({ "kind": "tl", "el": (el * 10.0).round() / 10.0, "tot": (e.tot * 10.0).round() / 10.0 }),
        }
    }

    fn rec_state(&self) -> Value {
        let (i, on, secs) = match (&self.recorder, &self.rec_last) {
            (Some(r), _) => (r.info.lock().unwrap().clone(), !self.rec_stopping, r.started.elapsed().as_secs_f64()),
            (None, Some(l)) => (l.clone(), false, 0.0),
            _ => return Value::Null,
        };
        let mb = std::fs::metadata(&i.path).map(|m| m.len() as f64 / 1048576.0).unwrap_or(0.0);
        json!({ "on": on, "closing": self.rec_stopping, "done": i.done, "file": format!("registrazioni/{}", i.file), "path": i.path.to_string_lossy().replace('\\', "/"), "secs": (secs * 10.0).round() / 10.0,
                "frames": i.frames, "dropped": i.dropped, "mb": (mb * 10.0).round() / 10.0, "encoder": i.encoder, "audio": i.audio, "audio_error": i.audio_error, "error": i.error })
    }

    fn save(&mut self, wait: bool) {
        if self.o.file.is_some() { return; }
        let doc = json!({ "saved_ms": unix_ms(), "model": self.engine.model() });
        let (path, saved) = (self.o.state.clone(), self.saved.clone());
        self.save_no += 1;
        let no = self.save_no;
        let write = move || {
            let mut g = saved.lock().unwrap_or_else(|e| e.into_inner());
            if no < g.0 { return; } // ne e' gia' stato scritto uno piu' nuovo
            let tmp = path.with_extension("json.tmp");
            let r = (|| -> std::io::Result<()> {
                if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
                std::fs::write(&tmp, serde_json::to_vec_pretty(&doc)?)?;
                std::fs::rename(&tmp, &path)
            })();
            *g = (no, r.err().map(|e| format!("modello non salvato in {}: {e}", path.display())));
        };
        // il disco puo' far aspettare: durante lo show si scrive in un thread a parte, in chiusura qui
        if wait { write(); } else { let _ = std::thread::Builder::new().name("salvataggio".into()).spawn(write); }
        let err = self.saved.try_lock().ok().and_then(|mut g| g.1.take());
        if let Some(e) = err { self.line(&e); }
        self.engine.dirty = false;
        self.last_save = Instant::now();
    }

    /// Protezione fps (protezione.rs), una volta al secondo. Durante un'esportazione decide solo l'utente
    fn proteggi(&mut self) {
        if let Some(c) = self.comp.as_mut() { c.misura = self.engine.prot; }
        if !self.engine.prot { self.prot.spegni(); self.prot_giu.clear(); return; }
        let Some((tot, chi)) = self.comp.as_mut().map(|c| (c.take_prot_ms(), c.wins.is_empty())) else { return };
        if chi || self.export.is_some() { return; }
        let need = self.need();
        let mut tes = self.engine.scene(&self.prot.canali()).tessuti(&need);
        if let Some((_, m)) = &tot { for t in &mut tes { t.ms = m.get(&t.ch).copied(); } }
        let hz = self.refresh.clamp(1.0, 60.0);
        let ora = self.started.elapsed().as_secs_f64();
        if let Some(m) = self.prot.secondo(ora, self.sec_view.0 / hz, tot.as_ref().map(|t| t.0), 1000.0 / hz, &tes) {
            let s = match m {
                protezione::Mossa::Giu(c, l) => format!("protezione fps: {:.0} fps, CH{} a {} righe", self.sec_view.0, c + 1, protezione::righe(l)),
                protezione::Mossa::Su(c, 0) => format!("protezione fps: CH{} torna alla sua qualita'", c + 1),
                protezione::Mossa::Su(c, l) => format!("protezione fps: CH{} torna a {} righe", c + 1, protezione::righe(l)),
            };
            // chi c'era e quanto pesava: dal registro si capisce quali composizioni sono troppo
            let chi: Vec<String> = tes.iter().filter(|t| t.onda).map(|t| {
                let l = self.prot.livello(t.ch, t.gk);
                format!("CH{} {}{}{}", t.ch + 1, self.engine.chans.get(t.ch).map_or("", |c| c.cfg.src.as_str()), t.ms.map_or(String::new(), |m| format!(" {m:.1} ms")), if l > 0 { format!(" ({})", protezione::righe(l)) } else { String::new() })
            }).collect();
            let s = format!("{s} | GPU {:.1} ms | in onda: {}", tot.as_ref().map_or(0.0, |t| t.0), chi.join(", "));
            self.line(&s);
        }
        self.prot_giu = tes.iter().filter(|t| t.onda && self.prot.livello(t.ch, t.gk) > 0).map(|t| t.ch).collect();
    }

    fn periodic(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_sec).as_secs_f64() >= 1.0 {
            let secs = now.duration_since(self.last_sec).as_secs_f64();
            self.sec_view = (self.sec.redraws as f64 / secs, self.sec.late_redraws, self.sec.gap_max * 1000.0);
            self.sec = Stats::default();
            self.last_sec = now;
            self.proteggi();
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
        if (self.engine.dirty && since >= 1.0) || (since >= 5.0 && self.engine.is_live()) { self.save(false); }
    }

    fn frame(&mut self) {
        let now_i = Instant::now();
        let t = now_i.duration_since(self.started).as_secs_f64();
        let hz = self.refresh;
        let persi = self.persi.get_or_insert_with(|| giro::Persi::new(hz, t)).giro(t);
        self.win.persi += persi;
        if let Some(l) = self.last_redraw {
            let gap = now_i.duration_since(l).as_secs_f64();
            let late = gap > 1.5 / self.refresh;
            if late {
                self.late_at = Some(now_i);
                self.lates.retain(|t| now_i.duration_since(*t).as_secs_f64() < 1.0);
                self.lates.push(now_i);
                // tre ritardi in un secondo: macchina in affanno, chi e' fuori onda si ferma alle foto per
                // 5 s; se appena riprende ci si ricade, il doppio ogni volta (fino a un minuto)
                if self.lates.len() >= 3 && now_i >= self.tight.0 {
                    let again = now_i.duration_since(self.tight.0).as_secs() < 20 && self.tight.1 > 0;
                    self.tight.1 = if again { (self.tight.1 * 2).min(60) } else { 5 };
                    self.tight.0 = now_i + Duration::from_secs(self.tight.1);
                    self.line(&format!("in affanno: per {} s le anteprime fuori onda vanno a foto", self.tight.1));
                }
            }
            if let Some(f) = self.fine_giro { self.tappe[giro::WINDOWS] = now_i.duration_since(f).as_secs_f64(); }
            // dove e' andato il tempo del giro appena finito: la tappa cresciuta rispetto al solito
            if let Some((k, piu)) = self.cause.giro(&self.tappe, late) {
                self.win.cause[k] += 1;
                self.righe_rit += 1;
                if self.righe_rit <= 10 {
                    let tt: Vec<String> = giro::TAPPE.iter().zip(self.tappe).map(|(n, x)| format!("{n} {:.1}", x * 1000.0)).collect();
                    self.line(&format!("ritardo {:.1} ms: {} +{:.1} ({})", gap * 1000.0, giro::TAPPE[k], piu * 1000.0, tt.join(", ")));
                }
            }
            for s in [&mut self.win, &mut self.sec] {
                s.gap_max = s.gap_max.max(gap);
                if late { s.late_redraws += 1; }
            }
        }
        self.last_redraw = Some(now_i);
        self.win.redraws += 1;
        self.sec.redraws += 1;

        while let Ok(m) = self.ws_rx.try_recv() { self.command(m); }
        while let Ok((ch, w, h, rgba)) = self.canvas_rx.try_recv() {
            if self.engine.canvas_ready(ch) { if let Some(c) = self.comp.as_mut() { c.upload_canvas(ch, w, h, &rgba); } }
        }
        while let Ok((ch, serial, r)) = self.load_rx.try_recv() {
            if self.load_slow.is_some_and(|x| (x.0, x.1) == (ch, serial)) { self.load_slow = None; self.load_calm = Instant::now(); }
            if let Some(s) = self.engine.loaded(ch, serial, r) { self.line(&s); }
        }
        for s in std::mem::take(&mut self.engine.notes) { self.line(&s); }
        let t_scena = Instant::now();
        self.tappe[giro::COMANDI] = t_scena.duration_since(now_i).as_secs_f64();
        let now = self.started.elapsed().as_secs_f64();
        let dt = (now - self.t_prev).clamp(0.0, 0.25);
        self.t_prev = now;
        let (pos, playing, _) = self.clock.now();
        self.text_jobs();
        self.spectra_jobs();
        self.audio_in.set(&self.engine.audio_cfg.src);
        self.engine.audio_raw = self.audio_in.bands();
        let loads = self.engine.tick(now, dt, (pos, playing));
        self.spawn_loads(loads);
        self.open_next();
        self.export_tick();

        // anteprime da preparare in questo frame (ognuna col suo ritmo)
        let now_i = Instant::now();
        let mut pv: Vec<(String, u32)> = Vec::new();
        self.pv_req.retain(|_, (_, u)| now_i < *u);
        self.pv_want = merge_wants(self.pv_req.values().map(|(w, _)| w));
        // NDI: ricevitori solo per l'anteprima, i fotogrammi li manda GStreamer al suo ritmo
        let ndi_want: HashMap<String, (f64, u32)> = if now_i < self.pv_until {
            self.pv_want.iter().filter(|(k, _)| k.starts_with(ndi_preview::PREFIX)).map(|(k, v)| (k.clone(), *v)).collect()
        } else { HashMap::new() };
        if !ndi_want.is_empty() || self.ndi_pv.busy() {
            let srcs = self.sources.lock().unwrap().ndi.clone();
            for l in self.ndi_pv.sync(&ndi_want, &srcs) { self.line(&l); }
        }
        // canali che servono anche a fader giu': uscite che mostrano un canale, anteprime dei canali
        let mut used: Vec<usize> = self.engine.outputs.iter().filter_map(|o| o.src.strip_prefix('c').and_then(|n| n.parse().ok())).collect();
        if now_i < self.pv_until { used.extend(self.pv_want.keys().filter_map(|k| k.strip_prefix('c').and_then(|n| n.parse::<usize>().ok()))); }

        let mut need = self.need();
        self.engine.guardati(&mut need, &mut used);
        self.engine.pace_off_air(&need, &used, now_i < self.tight.0);
        let skipped = if self.comp.is_some() { self.engine.pull_frames(&used) } else { 0 };
        self.win.skipped += skipped;
        self.sec.skipped += skipped;
        let mut scene = self.engine.scene(&used);
        // anteprime scadute. Quelle di canali e bus che il pubblico non vede fanno lavorare la scheda
        // video apposta: al massimo una per frame, la piu' vecchia, cosi' non fanno scatti sull'uscita
        if now_i < self.pv_until {
            let mut heavy: Option<(Option<Instant>, String, u32)> = None;
            // il programma e' appena stato in ritardo: le pesanti aspettano (al piu' un secondo)
            let hold = self.late_at.is_some_and(|t| now_i.duration_since(t).as_millis() < 250);
            for (k, (fps, pw)) in &self.pv_want {
                if k.starts_with(ndi_preview::PREFIX) { continue; }
                let last = self.pv_last.get(k).copied();
                if !last.is_none_or(|t| now_i.duration_since(t).as_secs_f64() >= 1.0 / fps) { continue; }
                if !scene.costs(k, &need) { pv.push((k.clone(), *pw)); }
                else if heavy.as_ref().is_none_or(|h| last < h.0) { heavy = Some((last, k.clone(), *pw)); }
            }
            if let Some((last, k, pw)) = heavy {
                if !hold || last.is_none_or(|t| now_i.duration_since(t).as_secs_f64() >= 1.0) { pv.push((k, pw)); }
            }
            for (k, _) in &pv { self.pv_last.insert(k.clone(), now_i); }
        }
        scene.lighten(&need, &pv);
        if self.engine.prot {
            for d in &mut scene.chans { d.lite = self.prot.livello(d.ch, d.gk); }
            scene.due_micelio(&need);
        }
        // sulla GPU salgono solo i frame dei canali che si disegnano in questo giro
        if let Some(c) = self.comp.as_mut() {
            for d in scene.chans.iter().filter(|d| d.gk == 0) {
                if let Some(f) = self.engine.take_frame(d.ch) { c.upload(d.ch, &f); self.win.new_frames += 1; }
            }
        }
        // registrazione: un frame ogni 1/fps; se il giro e' rimasto indietro si riparte da adesso
        let mut rq = None;
        if let (Some(r), false) = (&self.recorder, self.rec_stopping) {
            if now_i >= self.rec_next {
                let fd = Duration::from_secs_f64(1.0 / r.fps.max(1) as f64);
                self.rec_next += fd;
                if self.rec_next < now_i { self.rec_next = now_i + fd; }
                rq = Some(comp::RecReq { src: r.src.clone(), w: r.w, h: r.h, pts: now_i.duration_since(r.started).as_secs_f64() });
            }
        }
        // Cellule, Testi e Veli: lo spettro "nelle celle", "nei caratteri", "nel velo", solo se un canale lo usa
        if let Some(c) = self.comp.as_mut() {
            let usa = scene.chans.iter().any(|d| d.gk == engine::GK_CELLULE && d.cel.punta(cellule::SPE));
            let usat = scene.chans.iter().any(|d| d.gk == engine::GK_TESTI && d.tst.p.punta(testi::SPE));
            let usav = scene.chans.iter().any(|d| d.gk == engine::GK_VELI && d.vel.punta(veli::SPE));
            let usac = scene.chans.iter().any(|d| d.gk == engine::GK_CORDE2 && d.cd2.punta(corde2::SPE));
            let usan = scene.chans.iter().any(|d| d.gk == engine::GK_LINEE && d.lne.punta(linee::SPE));
            let usae = scene.chans.iter().any(|d| d.gk == engine::GK_DATI || d.gk == engine::GK_PROCESSI || d.gk == engine::GK_GRIGLIE || (d.gk == engine::GK_RETTE && d.rtt.punta(rette::SPE)) || (d.gk == engine::GK_FLUIDO && d.flu.spettro()) || (d.gk == engine::GK_MICELIO && d.mic.punta(crate::micelio::SPE)) || (d.gk == engine::GK_TAVOLE && d.tav.punta(tavole::SPE)) || (d.gk == engine::GK_WIREFRAME && (d.wfr.g("spet") > 0.0 || d.wfr.punta(2))));
            let usal = scene.chans.iter().any(|d| d.gk == engine::GK_RILIEVO && d.ril.punta(rilievo::SPE));
            let usar = scene.chans.iter().any(|d| d.gk == engine::GK_CRESTE2 && d.cr2.punta(creste2::SPE));
            let x = if usa || usat || usav || usac || usar || usal || usan || usae { self.audio_in.spec().map(|s| pagina::spettro64(&s.db, s.rate / (2 * s.db.len().max(1)) as f32)) } else { None };
            c.cel.spettro = x;
            c.tst.spettro = x;
            c.vel.spettro = x;
            c.cd2.spettro = x;
            c.cr2.spettro = x;
            c.ril.spettro = x;
            c.lne.spettro = x;
            c.rtt.spettro = x;
            c.flu.spettro = x;
            c.dat.spettro = x;
            c.prc.spettro = x;
            c.gri.spettro = x;
            c.wfr.spettro = x;
            c.mic.spettro = x; c.tav.spettro = x;
            c.sp2.suono = if scene.chans.iter().any(|d| d.gk == engine::GK_SPECTRA2) { self.audio_in.suono() } else { None };
        }
        let t_dis = Instant::now();
        self.tappe[giro::SCENA] = t_dis.duration_since(t_scena).as_secs_f64();
        let drawn = match self.comp.as_mut() { Some(c) => c.render(&scene, &self.engine.outputs, &pv, rq.as_ref()), None => false };
        self.engine.prog_giu = self.comp.as_ref().map_or(0.0, |c| 1.0 - c.prg.guad);
        let t_resto = Instant::now();
        let (attesa, invio) = self.comp.as_ref().map(|c| (c.attesa, c.invio)).unwrap_or_default();
        self.tappe[giro::DISEGNO] = (t_resto.duration_since(t_dis).as_secs_f64() - attesa - invio).max(0.0);
        self.tappe[giro::SCHERMO] = attesa;
        self.tappe[giro::INVIO] = invio;
        if let (Some(c), Some(r)) = (self.comp.as_mut(), &self.recorder) {
            for (data, pts) in c.take_rec() { r.push(data, pts); }
            let d = std::mem::take(&mut c.rec_drops);
            if d > 0 { r.info.lock().unwrap().dropped += d; }
        }
        // registrazione chiusa (o caduta per un errore dell'encoder)
        if let Some(r) = &self.recorder {
            let i = r.info.lock().unwrap().clone();
            if i.done || (i.error.is_some() && !self.rec_stopping) {
                if !i.done { r.stop(); self.rec_stopping = true; }
                else {
                    let mb = std::fs::metadata(&i.path).map(|m| m.len() as f64 / 1048576.0).unwrap_or(0.0);
                    let s = format!("registrazione chiusa: {} | {} frame, {} persi | {:.1} MB{}", i.file, i.frames, i.dropped, mb, i.error.as_ref().map(|e| format!(" | errore: {e}")).unwrap_or_default()) + &i.audio_error.as_ref().map(|e| format!(" | audio caduto: {e}")).unwrap_or_default();
                    self.line(&s);
                    self.rec_last = Some(i);
                    self.recorder = None;
                    self.rec_stopping = false;
                }
            }
        }
        let mut msgs = Vec::new();
        if let Some(c) = self.comp.as_mut() {
            for p in c.take_previews() { let _ = self.jpeg_tx.try_send(p); } // coda piena: si salta, ne arriva un'altra
            msgs = c.take_msgs();
        }
        for l in msgs { self.line(&l); }
        if !drawn {
            std::thread::sleep(Duration::from_millis(5)); // finestra ridotta: niente vsync che rallenti il giro
            self.persi = None; // e niente schermo su cui perdere fotogrammi
        }
        self.periodic();
        let fine = Instant::now();
        self.tappe[giro::RESTO] = fine.duration_since(t_resto).as_secs_f64();
        self.fine_giro = Some(fine);
    }
}

impl App {
    /// finestre che servono: una per uscita della Regia con un monitor; senza uscite, una sola col programma
    fn wanted(&self) -> Vec<(i64, String)> {
        let tag = |m: &str| if self.forced_window { format!("~{m}") } else { m.to_string() };
        let w: Vec<(i64, String)> = self.engine.outputs.iter().filter(|o| !o.mon.is_empty()).map(|o| (o.id, tag(&o.mon))).collect();
        // almeno una finestra: il giro di disegno (e quindi tutto il motore) parte da li'
        if w.is_empty() { vec![(0, tag("*"))] } else { w }
    }

    fn make_window(&mut self, el: &ActiveEventLoop, mon: &str, title: &str) -> Option<Arc<winit::window::Window>> {
        self.persi = None; // lo schermo puo' avere un altro refresh: il conto dei persi riparte
        let mut attrs = winit::window::Window::default_attributes().with_title(format!("gaia-video {title}"));
        let mut fisso = None;
        if self.o.windowed || mon.starts_with('~') {
            attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(960.0, 540.0));
        } else {
            let want = if mon == "*" { self.o.monitor.clone() } else { mon.to_string() };
            let Some(m) = self.pick_monitor(el, &want) else {
                self.line(&format!("{title}: monitor \"{want}\" non trovato, uscita non aperta"));
                return None;
            };
            self.line(&format!("{title} su {} ({want})", self.mon_label(&m)));
            if self.comp.as_ref().is_none_or(|c| c.wins.is_empty()) {
                self.monitor = m.name().unwrap_or_default();
                self.refresh = m.refresh_rate_millihertz().map(|r| r as f64 / 1000.0).unwrap_or(60.0);
            }
            let (z, p) = (m.size(), m.position());
            // fino a 1920x1200 il tutto schermo normale non perde refresh (prova del 28/12): resta quello
            if z.width * z.height <= 1920 * 1200 || monitors::taskbar_on(p.x, p.y, z.width, z.height) {
                attrs = attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(Some(m))));
            } else {
                // senza bordi e un pixel piu' alta dello schermo, non "schermo intero": vedi comp::SBORDO
                let z = winit::dpi::PhysicalSize::new(z.width, z.height + comp::SBORDO);
                fisso = Some((p, z));
                attrs = attrs.with_decorations(false).with_resizable(false).with_position(p).with_inner_size(z);
                #[cfg(windows)]
                {
                    use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
                    attrs = attrs.with_corner_preference(CornerPreference::DoNotRound).with_border_color(None);
                }
            }
        }
        let w = Arc::new(el.create_window(attrs).ok()?);
        w.set_cursor_visible(false);
        // la finestra nasce con lo zoom dello schermo principale: se quello delle uscite ne ha un altro,
        // Windows la ingrandisce (msi 28/12: 100 % -> 225 %, 8640x4862, oltre il massimo della scheda e il
        // motore cadeva). Qui si rimette la misura giusta, e ScaleFactorChanged la tiene
        self.fixed.remove(&w.id());
        if let Some((p, z)) = fisso {
            self.fixed.insert(w.id(), z);
            if w.inner_size() != z {
                self.line(&format!("{title}: zoom di Windows diverso fra gli schermi, da {}x{} a {}x{}", w.inner_size().width, w.inner_size().height, z.width, z.height));
                let _ = w.request_inner_size(z);
                w.set_outer_position(p);
            }
            if w.inner_size() != z || w.current_monitor().is_none_or(|m| m.position() != p) {
                self.line(&format!("{title}: misura non accettata da Windows, uso il tutto schermo normale"));
                self.fixed.remove(&w.id());
                let m = el.available_monitors().find(|m| m.position() == p);
                w.set_fullscreen(Some(winit::window::Fullscreen::Borderless(m)));
            }
        }
        Some(w)
    }

    /// monitor scelto: "esterno" (il primo non principale), "principale", un numero (ordine di winit),
    /// il nome vero (EDID, es. "PC Monitor"), il codice (es. IWB0000) o \\.\DISPLAYn. Il nome vero e
    /// il codice restano uguali quando Windows rinumera gli schermi; DISPLAYn no.
    fn pick_monitor(&self, el: &ActiveEventLoop, want: &str) -> Option<winit::monitor::MonitorHandle> { monitors::pick(el, want) }

    /// "PC Monitor (\\.\DISPLAY1)"
    fn mon_label(&self, m: &winit::monitor::MonitorHandle) -> String {
        let d = m.name().unwrap_or_default();
        let n = monitors::list().into_iter().find(|x| x.device.eq_ignore_ascii_case(&d)).map(|x| if x.name.is_empty() { x.code } else { x.name }).unwrap_or_default();
        if n.is_empty() { d } else { format!("{n} ({d})") }
    }

    /// elenco dei monitor per lo stato (e per la scelta nella Regia)
    fn scan_monitors(&mut self, el: &ActiveEventLoop) {
        let info = monitors::list();
        let primary = el.primary_monitor();
        self.monitors = el.available_monitors().map(|m| {
            let d = m.name().unwrap_or_default();
            let x = info.iter().find(|x| x.device.eq_ignore_ascii_case(&d)).cloned().unwrap_or_default();
            json!({ "name": d, "label": if x.name.is_empty() { x.code.clone() } else { x.name.clone() }, "code": x.code,
                    "w": m.size().width, "h": m.size().height, "primary": primary.as_ref() == Some(&m) })
        }).collect();
    }

    /// rifa' tutte le finestre (monitor cambiato sotto i piedi): prima le nuove, poi via le vecchie
    fn rebuild_windows(&mut self, el: &ActiveEventLoop) {
        let Some(old) = self.comp.as_ref().map(|c| c.wins.len()) else { return };
        let mut made = 0;
        for (id, mon) in self.wanted() {
            let title = self.engine.outputs.iter().find(|o| o.id == id).map(|o| o.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "uscita".into());
            if let Some(w) = self.make_window(el, &mon, &title) {
                if self.comp.as_mut().unwrap().add_window(w, id, &mon).is_ok() { made += 1; }
            }
        }
        if made == 0 { return; }
        let c = self.comp.as_mut().unwrap();
        for _ in 0..old { c.remove_window(0); }
        self.wins_rev = self.engine.outputs_rev;
    }

    /// apre e chiude le finestre secondo le uscite della Regia
    fn sync_windows(&mut self, el: &ActiveEventLoop) {
        self.wins_rev = self.engine.outputs_rev;
        let wanted = self.wanted();
        if let Some(c) = self.comp.as_mut() {
            // via quelle che non servono piu' (tenendone sempre almeno una: il giro di disegno parte da li')
            let mut k = c.wins.len();
            while k > 0 {
                k -= 1;
                let keep = wanted.iter().any(|(id, mon)| *id == c.wins[k].id && *mon == c.wins[k].mon);
                if !keep && c.wins.len() > 1 { c.remove_window(k); }
            }
        }
        for (id, mon) in wanted {
            if self.comp.as_ref().is_some_and(|c| c.wins.iter().any(|x| x.id == id && x.mon == mon)) { continue; }
            let title = self.engine.outputs.iter().find(|o| o.id == id).map(|o| o.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "uscita".into());
            let Some(w) = self.make_window(el, &mon, &title) else { continue };
            match self.comp.as_mut() {
                None => match comp::Comp::new(w, id, &mon) {
                    Ok(c) => {
                        let s = format!("GPU {} | refresh monitor {:.2} Hz | orologio {} | avvio {} ms (GPU {} ms, shader {} ms)", c.adapter_name, self.refresh, self.clock.master(),
                            self.started.elapsed().as_millis(), c.init_ms.0, c.init_ms.1);
                        self.comp = Some(c);
                        self.line(&s);
                    }
                    Err(e) => { self.line(&format!("uscita: {e}")); el.exit(); return; }
                },
                Some(c) => { if let Err(e) = c.add_window(w, id, &mon) { self.line(&format!("{title}: {e}")); } }
            }
        }
        // la finestra tenuta per forza che non serve piu' (se ora ce ne sono altre)
        let wanted = self.wanted();
        if let Some(c) = self.comp.as_mut() {
            if c.wins.len() > 1 {
                if let Some(k) = c.wins.iter().position(|x| !wanted.iter().any(|(id, mon)| *id == x.id && *mon == x.mon)) { c.remove_window(k); }
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.comp.is_some() { return; }
        self.scan_monitors(el);
        for (i, m) in self.monitors.clone().iter().enumerate() {
            self.line(&format!("monitor {i}: {} {} {}x{}{}", m["name"].as_str().unwrap_or(""), m["label"].as_str().unwrap_or(""), m["w"], m["h"], if m["primary"] == true { " principale" } else { "" }));
        }
        if self.o.windowed { self.monitor = "finestra".into(); }
        self.sync_windows(el);
        if self.comp.is_none() {
            // nessun monitor delle uscite trovato: una finestra normale (mai a schermo intero sul
            // monitor principale, coprirebbe il desktop della regia), per non restare senza giro
            self.line("monitor delle uscite assente: apro una finestra normale e riprovo ogni 5 s");
            self.forced_window = true;
            self.sync_windows(el);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => { if self.o.windowed || self.o.file.is_some() { el.exit(); } }
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key: Key::Named(NamedKey::Escape), state: ElementState::Pressed, .. }, .. } => {
                if self.o.windowed || self.o.file.is_some() { el.exit(); }
            }
            WindowEvent::Resized(_) => { if let Some(c) = self.comp.as_mut() { c.resize(id); } }
            WindowEvent::ScaleFactorChanged { mut inner_size_writer, .. } => {
                if let Some(z) = self.fixed.get(&id) { let _ = inner_size_writer.request_inner_size(*z); }
            }
            WindowEvent::RedrawRequested => {
                // il giro parte dalla prima finestra: le altre si disegnano insieme
                if self.comp.as_ref().and_then(|c| c.wins.first()).map(|x| x.window.id()) != Some(id) { return; }
                self.frame();
                if self.last_report.elapsed().as_secs_f64() >= self.o.report { self.report(false); }
                if self.o.test.is_some_and(|t| self.started.elapsed().as_secs_f64() >= t) { el.exit(); }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.quit { el.exit(); return; }
        if self.last_mon_check.elapsed().as_secs_f64() >= 5.0 {
            // monitor collegati o scollegati: elenco aggiornato per la Regia; se mancava quello delle
            // uscite e ora c'e', si torna a schermo intero
            self.last_mon_check = Instant::now();
            self.scan_monitors(el);
            let dm = self.o.monitor.clone();
            let resolve = move |m: &str| { let m = m.trim_start_matches('~'); if m == "*" { dm.clone() } else { m.to_string() } };
            if !self.forced_window && !self.o.windowed {
                // monitor sparito, o Windows ha rinumerato gli schermi e la finestra non e' piu' su quello giusto
                let mut gone = false;
                let mut moved = false;
                if let Some(c) = self.comp.as_ref() {
                    for x in &c.wins {
                        match self.pick_monitor(el, &resolve(&x.mon)) {
                            None => gone = true,
                            // 19/12: anche risoluzione cambiata (es. 1080p -> 4K in Windows): la finestra a
                            // schermo intero restava grande quanto all'apertura, un quarto dello schermo
                            Some(t) => {
                                let (z, t_) = (x.window.inner_size(), t.size());
                                let fits = z.width == t_.width && (z.height == t_.height || z.height == t_.height + comp::SBORDO);
                                if x.window.current_monitor().as_ref() != Some(&t) || !fits { moved = true; }
                            },
                        }
                    }
                }
                if gone {
                    self.line("monitor delle uscite scollegato: finestra normale finche' non torna");
                    self.forced_window = true;
                    self.engine.outputs_rev += 1;
                } else if moved {
                    self.line("i monitor sono cambiati (schermo o risoluzione): rimetto le uscite sui monitor giusti");
                    self.rebuild_windows(el);
                }
            }
            if self.forced_window && !self.o.windowed {
                let all_ok = self.wanted().iter().all(|(_, m)| self.pick_monitor(el, &resolve(m)).is_some());
                if all_ok {
                    self.line("monitor delle uscite tornato: schermo intero");
                    self.forced_window = false;
                    self.engine.outputs_rev += 1;
                }
            }
        }
        if self.comp.is_some() && self.engine.outputs_rev != self.wins_rev { self.sync_windows(el); }
        if let Some(x) = self.comp.as_ref().and_then(|c| c.wins.first()) { x.window.request_redraw(); }
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        // registrazione in corso: si chiude il file (al massimo 8 s) prima di uscire
        if let Some(r) = self.recorder.take() {
            r.stop();
            let t = Instant::now();
            while !r.info.lock().unwrap().done && t.elapsed().as_secs() < 9 { std::thread::sleep(Duration::from_millis(50)); }
        }
        self.report(false);
        self.report(true);
        if self.engine.dirty || self.save_no > 0 { self.save(true); }
    }
}

/// anteprime di piu' richiedenti: per chiave il ritmo e la larghezza piu' alti
fn merge_wants<'a>(reqs: impl Iterator<Item = &'a HashMap<String, (f64, u32)>>) -> HashMap<String, (f64, u32)> {
    let mut out: HashMap<String, (f64, u32)> = HashMap::new();
    for w in reqs {
        for (k, (fps, pw)) in w {
            let e = out.entry(k.clone()).or_insert((*fps, *pw));
            *e = (e.0.max(*fps), e.1.max(*pw));
        }
    }
    out
}

#[cfg(test)]
mod pv_tests {
    use super::*;
    #[test]
    fn anteprime_di_piu_richiedenti() {
        let a: HashMap<String, (f64, u32)> = [("pgm".to_string(), (12.0, 640)), ("c0".to_string(), (2.0, 256))].into();
        let b: HashMap<String, (f64, u32)> = [("pgm".to_string(), (8.0, 960))].into();
        let m = merge_wants([&a, &b].into_iter());
        assert_eq!(m["pgm"], (12.0, 960));
        assert_eq!(m["c0"], (2.0, 256));
        assert_eq!(m.len(), 2);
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

/// priorita' del thread che chiama: 1 sopra il normale, -1 sotto
#[cfg(windows)]
fn thread_priority(p: i32) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(h: isize, p: i32) -> i32;
    }
    unsafe { SetThreadPriority(GetCurrentThread(), p); }
}
#[cfg(not(windows))]
fn thread_priority(_: i32) {}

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

/// configurazione NDI di questo motore: accanto al suo modello
fn ndi_dir(o: &Opts) -> PathBuf { o.state.parent().map(|p| p.join("ndi")).unwrap_or_else(|| PathBuf::from("ndi")) }

fn main() -> anyhow::Result<()> {
    let o = opts()?;
    // --curtain: solo il sipario nero sotto le uscite (curtain.rs), nient'altro
    if std::env::args().any(|a| a == "--curtain") { return curtain::run(&o.monitor); }
    // NDI: indirizzi in cui cercare le sorgenti (--ndi-ips o GAIA_NDI_IPS), prima di ogni thread
    let ndi_ips = std::env::args().collect::<Vec<_>>().windows(2).find(|w| w[0] == "--ndi-ips").map(|w| w[1].clone()).or_else(|| std::env::var("GAIA_NDI_IPS").ok());
    // quelli scelti dalla Regia App (ndi.ips) vincono; la Standalone li passa lei con --ndi-ips
    let ndi_dir = ndi_dir(&o);
    let ndi_ips = devices::saved_ips(&ndi_dir).filter(|_| !o.standalone).or(ndi_ips).filter(|s| !s.is_empty());
    if let Some(ips) = &ndi_ips {
        let dir = ndi_dir;
        if let Err(e) = devices::ndi_config(&dir, ips) { eprintln!("configurazione NDI: {e}"); }
    }
    let log = std::fs::OpenOptions::new().create(true).append(true).open(&o.log)?;
    // se il motore cade, il motivo resta nel log (nella Standalone lo stderr non lo vede nessuno)
    if let Ok(f) = log.try_clone() {
        let prima = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |i| {
            let _ = writeln!(&f, "{} CADUTO: {}", hms(), i.to_string().replace('\n', " "));
            prima(i);
        }));
    }
    let free = o.free;
    let clock = clock::ShowClock::start(47810, std::net::Ipv4Addr::new(239, 255, 42, 99), free)?;
    let addr = format!("127.0.0.1:{}", o.port);
    let (ws_rx, clients) = ws::start(&addr).map_err(|e| anyhow::anyhow!("porta {addr} occupata ({e}): c'e' gia' un motore video acceso?"))?;
    let (load_tx, load_rx) = mpsc::channel();
    // anteprime: JPEG in un thread a parte, poi a chi le ha chieste. Messaggio binario:
    // [lunghezza della chiave][chiave][JPEG]
    let (jpeg_tx, jpeg_rx) = mpsc::sync_channel::<(String, u32, u32, Vec<u8>)>(6);
    // immagini della Regia (WebP con trasparenza): decodifica fuori dal thread di render
    let (canvas_tx, canvas_in) = mpsc::sync_channel::<(usize, Vec<u8>)>(4);
    let (canvas_out, canvas_rx) = mpsc::channel::<(usize, u32, u32, Vec<u8>)>();
    // testo disegnato dal motore: stesso arrivo delle immagini della Regia
    let (text_tx, text_in) = mpsc::sync_channel::<(usize, text::Txt, f64, u32, u32)>(2);
    {
        let out = canvas_out.clone();
        std::thread::Builder::new().name("testo".into()).spawn(move || {
            let fonts = text::Fonts::load();
            for (ch, t, time, w, h) in text_in {
                let px = text::render(&fonts, &t, time, w, h);
                if out.send((ch, w, h, px)).is_err() { break; }
            }
        })?;
    }
    // Spectra: disegno su CPU (tiny-skia) nel suo thread, 30 volte al secondo
    let (spx_tx, spx_in) = mpsc::sync_channel::<(usize, spectra::Spx, Option<std::sync::Arc<audio_in::Spec>>, f32, u32, u32)>(2);
    {
        let out = canvas_out.clone();
        std::thread::Builder::new().name("spectra".into()).spawn(move || {
            let fonts = text::Fonts::load();
            let mut st: HashMap<usize, spectra::State> = HashMap::new();
            for (ch, o, spec, beat, w, h) in spx_in {
                let (w, h, px) = spectra::render(st.entry(ch).or_default(), &fonts, &o, spec.as_ref(), beat, w, h);
                if out.send((ch, w, h, px)).is_err() { break; }
            }
        })?;
    }
    std::thread::Builder::new().name("immagini regia".into()).spawn(move || {
        for (ch, webp) in canvas_in {
            let Ok(mut d) = image_webp::WebPDecoder::new(std::io::Cursor::new(&webp[..])) else { continue };
            let (w, h) = d.dimensions();
            let Some(n) = d.output_buffer_size() else { continue };
            let mut buf = vec![0u8; n];
            if d.read_image(&mut buf).is_err() { continue; }
            let rgba = if d.has_alpha() { buf } else { buf.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect() };
            if canvas_out.send((ch, w, h, rgba)).is_err() { break; }
        }
    })?;
    {
        let clients = clients.clone();
        std::thread::Builder::new().name("anteprime".into()).spawn(move || {
            for (k, w, h, rgba) in jpeg_rx {
                let mut out = vec![k.len() as u8];
                out.extend_from_slice(k.as_bytes());
                let enc = jpeg_encoder::Encoder::new(&mut out, 72);
                if enc.encode(&rgba, w as u16, h as u16, jpeg_encoder::ColorType::Rgba).is_ok() { clients.broadcast_bin(out); }
            }
        })?;
    }
    let mqtt = (!o.standalone).then(|| mqtt_publisher(&o.id));
    // audio NDI verso il motore audio (audio.rs): --audio-out [ip:]porta (default 127.0.0.1:6981,
    // "off" = si scarta), --audio-name NOME del flusso VBAN (default "Video"). Prima del motore: i
    // canali NDI riaperti dal modello salvato devono gia' trovare l'invio acceso
    let arg = |k: &str| std::env::args().collect::<Vec<_>>().windows(2).find(|w| w[0] == k).map(|w| w[1].clone());
    // Regia Standalone: "local" (o "local:NOME SCHEDA"), il motore suona lui sulla scheda (audio.rs)
    let aout = arg("--audio-out").unwrap_or_else(|| if o.standalone { "local".into() } else { "127.0.0.1:6981".into() });
    let audio_line = if let Some(dev) = aout.strip_prefix("local").map(|d| d.trim_start_matches(':').to_string()) {
        Some(match audio::start_local(&dev) {
            Ok(()) => format!("audio: uscita locale ({})", if dev.is_empty() { "predefinita" } else { &dev }),
            Err(e) => format!("audio spento: {e}"),
        })
    } else { (aout != "off").then(|| {
        let name = arg("--audio-name").unwrap_or_else(|| "Video".into());
        match audio::parse_target(&aout).and_then(|t| audio::start(t, &name).map(|_| t)) {
            Ok(t) => format!("audio NDI: VBAN \"{name}\" verso {t} (motore audio)"),
            Err(e) => format!("audio NDI spento: {e}"),
        }
    }) };
    let engine = engine::Engine::new(o.video_dir.clone(), 4);
    let el = EventLoop::new()?;
    el.set_control_flow(ControlFlow::Poll);
    let now = Instant::now();
    let mut app = App {
        o, clock, engine, comp: None, monitors: Vec::new(), wins_rev: 0, forced_window: false, fixed: HashMap::new(), last_mon_check: now, pv_want: HashMap::new(), pv_req: HashMap::new(), pv_until: now, pv_last: HashMap::new(), ndi_pv: ndi_preview::NdiPreviews::new(jpeg_tx.clone()), jpeg_tx, canvas_tx, canvas_rx,
        recorder: None, export: None, rec_stopping: false, rec_next: now, rec_last: None, ndi_ips: ndi_ips.clone().unwrap_or_default(), sources: devices::start(),
        text_tx, text_last: HashMap::new(), spx_tx, spx_last: HashMap::new(),
        audio_in: audio_in::AudioIn::new(arg("--audio-in-port").and_then(|p| p.parse().ok()).unwrap_or(audio_in::VBAN_PORT)), monitor: String::new(), ws_rx, clients, load_tx, load_rx, load_queue: Vec::new(), load_calm: now, load_slow: None, late_at: None, lates: Vec::new(), prot: Default::default(), prot_giu: Vec::new(), tight: (now, 0), saved: Default::default(), save_no: 0, mqtt,
        win: Stats::default(), total: Stats::default(), sec: Stats::default(), sec_view: (0.0, 0, 0.0), err_win: (0, 0.0, 0.0), err_total: (0, 0.0, 0.0),
        started: now, t_prev: 0.0, last_report: now, last_sec: now, last_state: now, last_mqtt: now, last_health: now, last_save: now, quit: false,
        health_packets: 0, last_redraw: None, persi: None, cause: Default::default(), tappe: [0.0; 7], fine_giro: None, righe_rit: 0, refresh: 60.0, log,
    };
    app.line(&format!("--- gaia-video {} | ws://{addr} | id {} | cartella video {}", env!("CARGO_PKG_VERSION"), app.o.id, app.o.video_dir.display()));
    let pr = high_priority();
    thread_priority(1); // questo thread disegna le uscite
    app.line(&pr);
    if let Some(ips) = &ndi_ips { app.line(&format!("NDI: cerco le sorgenti anche in {ips}")); }
    if let Some(a) = &audio_line { app.line(a); }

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

/// export in corso (Regia Standalone)
struct Export {
    kind: ExpKind,
    t0: Instant,
    tot: f64,
    n: usize,
}

enum ExpKind {
    /// cue della scaletta in ordine: `pos` = quello lanciato, `at` = quando e' partito (prima: quando parte il primo)
    Seq { list: Vec<usize>, lens: Vec<f64>, pos: Option<usize>, at: Instant, tail: f64, stop_at: Option<Instant> },
    Tl { end: f64, last: f64 },
}
