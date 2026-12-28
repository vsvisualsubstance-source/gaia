//! Regia Standalone (docs/regia-standalone.md): la stessa Regia nativa che fa tutto da sola. Avvia il
//! suo motore video (`gaia-video --standalone`, porta privata 8792, modello e log nella cartella
//! dell'utente) e lo chiude quando si esce. Niente Plancia (local.rs), MQTT o orologio dello show.
//!
//! Si accende con `--standalone` o se l'eseguibile si chiama `regia-standalone.exe` (setup a parte).
//! Prove: `--engine-monitor principale --engine-windowed` (mai sul proiettore), `--ws` per un motore
//! gia' acceso.

use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PORT: u16 = 8792;
/// versione della Regia Standalone (Informazioni e nome del setup: installer/stage-standalone.ps1 la legge da qui)
pub const VERSION: &str = "0.9.12";

/// NDI: indirizzi dei PC in cui cercare le sorgenti (come `--ndi-ips` del motore dello show: su una
/// macchina con molte schede di rete la ricerca da sola puo' non vederli). Sono di questa macchina,
/// non del set: `ndi.json` nella cartella dei dati.
fn ndi_file() -> PathBuf {
    crate::local::data_dir().join("ndi.json")
}

pub fn ndi_ips() -> String {
    std::fs::read(ndi_file()).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v["ips"].as_str().map(String::from)).unwrap_or_default()
}

/// indirizzi scritti dall'utente: separati da virgole, spazi o punto e virgola
pub fn clean_ips(s: &str) -> String {
    s.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(",")
}

/// argomenti con cui e' partita la Regia (per riavviare il motore uguale)
static ARGS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// nuovi indirizzi NDI: salvati, e il motore riparte per usarli (riprende il suo modello)
pub fn set_ndi_ips(ips: &str, url: String, done: impl FnOnce(String) + Send + 'static) {
    let ips = clean_ips(ips);
    let _ = std::fs::write(ndi_file(), serde_json::json!({ "ips": ips }).to_string());
    let args = ARGS.get().cloned().unwrap_or_default();
    std::thread::spawn(move || {
        quit_engine(&url);
        let port = url_port(&url);
        wait_closed(port);
        std::thread::sleep(Duration::from_millis(300));
        done(ensure_engine(port, &args));
    });
}

/// riavvia il motore video dello show (Regia App): lo fa chi lo gestisce, l'agente (8796) o
/// l'avviatore di Gaia Show (8797), quello che lo tiene acceso adesso
pub fn restart_show_engine() -> bool {
    ["127.0.0.1:8796", "127.0.0.1:8797"].iter().any(|h| {
        let on = crate::bridge::http_get(h, "/status").is_some_and(|s| video_on(&s));
        on && crate::bridge::http_req(h, "POST", "/service", Some(r#"{"action":"restart","name":"video"}"#)).is_some_and(|r| r["ok"].as_bool() != Some(false))
    })
}

fn video_on(s: &serde_json::Value) -> bool {
    s["services"].as_array().into_iter().flatten().any(|x| x["name"] == "video" && x["running"].as_bool() == Some(true))
}

/// aspetta che la porta del motore si chiuda (al massimo 5 s)
fn wait_closed(port: u16) -> bool {
    for _ in 0..50 {
        if !port_open(port) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// aspetta che il motore risponda (al massimo 15 s: GStreamer e shader al primo avvio)
fn wait_open(port: u16) -> bool {
    for _ in 0..75 {
        if port_open(port) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    false
}

fn url_port(url: &str) -> u16 {
    url.rsplit(':').next().and_then(|p| p.parse().ok()).unwrap_or(PORT)
}

/// pulsante della barra in alto: accende o spegne il motore video; `done` riceve la riga di stato
pub fn power(on: bool, url: String, done: impl FnOnce(String) + Send + 'static) {
    let args = ARGS.get().cloned().unwrap_or_default();
    std::thread::spawn(move || {
        let port = url_port(&url);
        let msg = if on {
            let st = ensure_engine(port, &args);
            if st.starts_with("Avvio") && !wait_open(port) { "Il motore video non risponde: guarda motore.log nella cartella dei dati".into() } else if st.starts_with("Avvio") { "Motore video acceso".into() } else { st }
        } else {
            quit_engine(&url);
            if wait_closed(port) { "Motore video spento: uscita chiusa".into() } else { "Il motore video non si e' spento".into() }
        };
        done(msg);
    });
}

pub fn detect(args: &[String]) -> bool {
    args.iter().any(|a| a == "--standalone")
        || std::env::current_exe().ok().and_then(|e| e.file_stem().map(|s| s.to_string_lossy().to_lowercase().contains("standalone"))).unwrap_or(false)
}

/// cartella bin di GStreamer: quella dell'installazione, poi quelle dell'installatore ufficiale
/// (come host.js di Gaia Show)
fn gstreamer_bin(root: &Path) -> Option<PathBuf> {
    let mut c = vec![root.join("gstreamer").join("bin")];
    if let Some(r) = std::env::var_os("GSTREAMER_1_0_ROOT_MSVC_X86_64") {
        c.push(PathBuf::from(r).join("bin"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        c.push(PathBuf::from(l).join("Programs").join("gstreamer").join("1.0").join("msvc_x86_64").join("bin"));
    }
    c.push(PathBuf::from(r"C:\Program Files\gstreamer\1.0\msvc_x86_64\bin"));
    c.into_iter().find(|d| d.join("gstreamer-1.0-0.dll").exists())
}

fn port_open(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(300)).is_ok()
}

/// avvia il motore privato se non c'e' gia' (l'interfaccia caduta e riaperta lo ritrova acceso).
/// Ritorna una riga per la barra di stato.
pub fn ensure_engine(port: u16, args: &[String]) -> String {
    let _ = ARGS.set(args.to_vec());
    if port_open(port) {
        return "Motore video gia' acceso".into();
    }
    let get = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) else { return "Cartella del programma sconosciuta".into() };
    let exe = dir.join("gaia-video.exe");
    if !exe.exists() {
        return format!("Manca il motore video: {}", exe.display());
    }
    let data = crate::local::data_dir().join("motore");
    let _ = std::fs::create_dir_all(&data);
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(["--standalone", "--id", "regia-standalone", "--port", &port.to_string()])
        .arg("--state")
        .arg(data.join("model.json"))
        .arg("--log")
        .arg(data.join("motore.log"))
        .arg("--video-dir")
        .arg(&data)
        .args(["--monitor", &get("--engine-monitor").unwrap_or_else(|| "esterno".into())])
        .current_dir(&data)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if args.iter().any(|a| a == "--engine-windowed") {
        cmd.arg("--windowed");
    }
    let ndi = ndi_ips();
    if !ndi.is_empty() {
        cmd.args(["--ndi-ips", &ndi]);
    }
    // installazione: GStreamer nella sua cartella o in quella dell'installatore ufficiale
    let root = if dir.join("gstreamer").is_dir() { dir.clone() } else { dir.parent().map(Path::to_path_buf).unwrap_or(dir.clone()) };
    if let Some(gst) = gstreamer_bin(&root) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut p = std::ffi::OsString::from(gst.as_os_str());
        p.push(";");
        p.push(path);
        cmd.env("PATH", p);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // niente finestra della console; il motore sopravvive all'interfaccia (riaperta, lo ritrova)
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
    }
    match cmd.spawn() {
        Ok(_) => "Avvio il motore video...".into(),
        Err(e) => format!("Il motore video non parte: {e}"),
    }
}

/// all'uscita: il motore salva il modello e si chiude
pub fn quit_engine(url: &str) {
    if let Some(mut ws) = gaia_link::link::ws_connect(url) {
        let _ = ws.send(tungstenite::Message::text(r#"{"cmd":"quit"}"#));
        let _ = ws.flush();
        std::thread::sleep(Duration::from_millis(300));
    }
}
