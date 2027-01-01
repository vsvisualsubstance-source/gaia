//! `gaia-audio serve`: il motore in esercizio. Uscita audio (WASAPI con
//! cpal), WebSocket di controllo su 127.0.0.1 (il bridge della Plancia e'
//! l'unico client previsto), caricamento delle tracce e salvataggio di cue e
//! hot cue accanto all'analisi (`<cache>/<id>.cues.json`, stesso formato di
//! plancia/audio-lib.js).
//!
//! Se la scheda non c'e' o sparisce, il motore continua con un clock interno
//! (niente suono, stato e comandi funzionano) e riprova ad aprirla ogni 5 s.

use crate::decode;
use crate::engine::{Cmd, Engine, GridOp, HOT, HotOp, Msg, MixVals, Out, TrackData};
use crate::library::{self, GridEdit};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::{Value, json};
use std::net::{TcpListener, TcpStream};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tungstenite::Message;

pub struct ServeOpts {
    pub root: PathBuf,
    pub cache: PathBuf,
    pub port: u16,
    /// parte del nome della scheda; None = uscita predefinita di Windows
    pub device: Option<String>,
    pub no_audio: bool,
    /// uscita separata per la cuffia (parte del nome), es. "Headphone"
    pub cue_device: Option<String>,
    /// copia del mix per le luci (parte del nome), es. "CABLE Input" (VB-Cable)
    pub tap_device: Option<String>,
    /// copia del mix in rete (VBAN, vban.rs): indirizzi "IP[:porta],..." e nome del flusso
    pub vban: Option<String>,
    pub vban_name: String,
    /// ingresso VBAN per le luci (vban_in.rs): "NOME[:porta]" ("*" = qualsiasi nome)
    pub vban_in: Option<String>,
    /// all'avvio luci dalla rete invece che dalla Console
    pub lights_net: bool,
    /// striscia VIDEO (audio NDI dal motore video): "NOME[:porta]", "off" = niente
    pub video_in: String,
    /// orologio dello show (clock.rs): nome del master e broker MQTT
    pub clock: Option<String>,
    pub clock_broker: String,
    pub clock_topic: String,
    /// stato anche in UDP, 50 al secondo (clock.rs, UDP_DEFAULT): "none" = no
    pub clock_udp: String,
}

/// secondi senza callback dalla scheda prima di riaprirla (lo stato arriva 15 volte al secondo)
const STALL_S: f64 = 3.0;

type Clients = Arc<Mutex<Vec<Sender<String>>>>;

fn broadcast(clients: &Clients, s: &str) {
    if let Ok(mut c) = clients.lock() {
        c.retain(|tx| tx.send(s.to_string()).is_ok());
    }
}

fn error_msg(clients: &Clients, m: &str) {
    eprintln!("errore: {m}");
    broadcast(clients, &json!({"type": "audio_error", "message": m}).to_string());
}

// ---------- comandi dal WebSocket ----------

fn deck(v: &Value) -> Option<usize> {
    match v.get("deck")?.as_str()? {
        "A" => Some(0),
        "B" => Some(1),
        _ => None,
    }
}

fn mix_vals(v: &Value) -> MixVals {
    let n = |k: &str| v.get(k).and_then(Value::as_f64);
    MixVals {
        gain: n("gain"),
        hi: n("hi"),
        mid: n("mid"),
        lo: n("lo"),
        filter: n("filter"),
        fader: n("fader"),
        cue: v.get("cue").and_then(Value::as_bool),
        xfader: n("xfader"),
        xf_curve: n("xf_curve"),
        master: n("master"),
        cue_mix: n("cue_mix"),
        cue_level: n("cue_level"),
        autogain: v.get("autogain").and_then(Value::as_bool),
        line: n("line"),
        line_on: v.get("line_on").and_then(Value::as_bool),
    }
}

/// comando JSON -> Cmd; `deck.load` e' a parte (decodifica fuori dalla callback)
pub fn parse_cmd(v: &Value) -> Result<Option<Cmd>, String> {
    let cmd = v.get("cmd").and_then(Value::as_str).ok_or("comando senza cmd")?;
    let num = |k: &str| v.get(k).and_then(Value::as_f64).ok_or_else(|| format!("{cmd}: manca {k}"));
    let d = || deck(v).ok_or_else(|| format!("{cmd}: deck A o B"));
    Ok(Some(match cmd {
        "deck.play" => Cmd::Play(d()?, v.get("value").and_then(Value::as_bool)),
        "deck.cue_down" => Cmd::CueDown(d()?),
        "deck.cue_up" => Cmd::CueUp(d()?),
        "deck.scrub" => Cmd::Scrub(d()?, v.get("active").and_then(Value::as_bool).unwrap_or(false), num("pos")?),
        "deck.jump" => Cmd::Jump(d()?, if num("dir")? < 0.0 { -1 } else { 1 }),
        "deck.snap" => Cmd::Snap(d()?),
        "deck.seek" => Cmd::Seek(d()?, num("pos")?),
        "deck.hotcue" => {
            let n = num("n")?;
            if !(0.0..HOT as f64).contains(&n) {
                return Err("deck.hotcue: n 0-7".into());
            }
            let op = if v.get("op").and_then(Value::as_str) == Some("clear") { HotOp::Clear } else { HotOp::Go };
            Cmd::HotCue(d()?, n as usize, op)
        }
        "deck.tempo" => Cmd::Tempo(d()?, num("value")?),
        "deck.range" => Cmd::Range(d()?, num("value")?),
        "deck.nudge" => Cmd::Nudge(d()?, num("value")?),
        "deck.trim" => Cmd::Trim(d()?, num("ms")?),
        "deck.sync" => Cmd::Sync(d()?, v.get("value").and_then(Value::as_bool)),
        "deck.master" => Cmd::Master(d()?),
        "deck.keylock" => Cmd::Keylock(d()?),
        "deck.eject" => Cmd::Eject(d()?),
        // griglia: bpm (value), move (value in s), double, half, anchor (qui), lock, unlock
        "grid.edit" => {
            let op = match v.get("op").and_then(Value::as_str).unwrap_or("") {
                "bpm" => GridOp::Bpm(num("value")?),
                "move" => GridOp::Move(num("value")?.clamp(-1.0, 1.0)),
                "double" => GridOp::Double,
                "half" => GridOp::Half,
                "anchor" => GridOp::AnchorHere,
                "lock" => GridOp::Lock(true),
                "unlock" => GridOp::Lock(false),
                o => return Err(format!("grid.edit: operazione sconosciuta {o}")),
            };
            Cmd::Grid(d()?, op)
        }
        "mix.ramp" => {
            let k = match v.get("ch").and_then(Value::as_str) {
                Some("A") => 0,
                Some("B") => 1,
                _ => return Err("mix.ramp: ch A o B".into()),
            };
            Cmd::Ramp(k, num("fader")?, num("seconds")?, v.get("pause").and_then(Value::as_bool).unwrap_or(false))
        }
        "mix.set" => {
            let vals = mix_vals(v.get("values").unwrap_or(&Value::Null));
            match v.get("ch").and_then(Value::as_str) {
                Some("A") => Cmd::MixCh(0, vals),
                Some("B") => Cmd::MixCh(1, vals),
                Some(_) => return Err("mix.set: ch A o B".into()),
                None => Cmd::Mix(vals),
            }
        }
        // solo della pagina (zoom della forma d'onda) o richieste senza effetto
        "deck.zoom" | "hello" => return Ok(None),
        _ => return Err(format!("comando sconosciuto: {cmd}")),
    }))
}

fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// traccia analizzata -> decodificata, stereo, con griglia e punti salvati
fn load_track(root: &Path, cache: &Path, id: &str) -> Result<(TrackData, f64, [Option<f64>; HOT]), String> {
    if !valid_id(id) {
        return Err("id traccia non valido".into());
    }
    let info: Value = serde_json::from_str(&std::fs::read_to_string(cache.join(format!("{id}.json"))).map_err(|_| "traccia non analizzata")?).map_err(|e| e.to_string())?;
    let rel = info.get("path").and_then(Value::as_str).ok_or("analisi senza percorso")?;
    let g = |k: &str| info.get("grid").and_then(|x| x.get(k)).and_then(Value::as_f64).unwrap_or(0.0);
    let d = decode::decode(&root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    let samples: Vec<f32> = match d.channels {
        1 => d.samples.iter().flat_map(|s| [*s, *s]).collect(),
        2 => d.samples,
        n => d.samples.chunks_exact(n).flat_map(|f| [f[0], f[1]]).collect(),
    };
    let seconds = samples.len() as f64 / 2.0 / d.rate as f64;
    let track = TrackData {
        id: id.to_string(),
        rel: rel.to_string(),
        samples: Arc::new(samples),
        rate: d.rate as f64,
        seconds,
        bpm: g("bpm"),
        first_beat: g("first_beat"),
        confidence: g("confidence"),
        locked: info.get("locked").and_then(Value::as_bool).unwrap_or(false),
        lufs: info.get("lufs").and_then(Value::as_f64),
    };
    // cue di partenza: il primo battito 1 con la cassa (analisi 2), altrimenti il primo battito
    let mut cue = info.get("grid").and_then(|x| x.get("first_kick")).and_then(Value::as_f64).unwrap_or(track.first_beat);
    let mut hot = [None; HOT];
    if let Ok(s) = std::fs::read_to_string(cache.join(format!("{id}.cues.json"))) {
        if let Ok(c) = serde_json::from_str::<Value>(&s) {
            if let Some(x) = c.get("cue").and_then(Value::as_f64) {
                cue = x;
            }
            if let Some(a) = c.get("hot").and_then(Value::as_array) {
                for (i, x) in a.iter().take(HOT).enumerate() {
                    hot[i] = x.as_f64();
                }
            }
        }
    }
    Ok((track, cue, hot))
}

/// data UTC ISO 8601 senza dipendenze (algoritmo dei giorni civili di H. Hinnant)
fn iso_now() -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let (secs, ms) = (d.as_secs() as i64, d.subsec_millis());
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{ms:03}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn save_cues(cache: &Path, id: &str, cue: f64, hot: &[Option<f64>; HOT]) -> Result<(), String> {
    if !valid_id(id) || !cache.join(format!("{id}.json")).exists() {
        return Err("solo tracce analizzate".into());
    }
    let r = |x: f64| (x.max(0.0) * 10000.0).round() / 10000.0;
    let body = json!({"cue": r(cue), "hot": hot.iter().map(|h| h.map(r)).collect::<Vec<_>>(), "updated": iso_now()});
    let p = cache.join(format!("{id}.cues.json"));
    let tmp = cache.join(format!("{id}.cues.json.tmp"));
    std::fs::write(&tmp, body.to_string()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

struct Ctx {
    root: PathBuf,
    cache: PathBuf,
    tx: Sender<Msg>,
    clients: Clients,
    /// uscita VBAN (None = non configurata): si accende e spegne con net.vban
    vban: Option<crate::vban::Queue>,
    /// ingresso VBAN (None = non configurato): sorgente delle luci con lights.source
    vin: Option<crate::vban_in::Shared>,
    /// cambio delle schede dalla Plancia (out.set), eseguito dal giro principale
    dev_tx: Sender<Value>,
    /// schede scelte adesso (per out.list)
    wants: Arc<Mutex<Wants>>,
}

/// schede del motore: master (anche con riserve "a|b"), cuffia separata, copia per le luci.
/// Scelte dalla Plancia (out.set) e salvate in <cache>/devices.json, che vale piu' delle opzioni
/// di avvio (--device, --cue-device, --tap-device). 17/11.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wants {
    pub device: Option<String>,
    pub cue_device: Option<String>,
    pub tap_device: Option<String>,
}

const WANT_KEYS: [&str; 3] = ["device", "cue_device", "tap_device"];

impl Wants {
    fn slot(&mut self, k: &str) -> &mut Option<String> {
        match k {
            "device" => &mut self.device,
            "cue_device" => &mut self.cue_device,
            _ => &mut self.tap_device,
        }
    }
    /// chiavi presenti in v: stringa = scheda, null o "" = nessuna (master: predefinita di Windows)
    pub fn apply(&mut self, v: &Value) -> bool {
        let before = self.clone();
        for k in WANT_KEYS {
            if let Some(x) = v.get(k) {
                *self.slot(k) = x.as_str().map(str::trim).filter(|t| !t.is_empty()).map(String::from);
            }
        }
        *self != before
    }
    pub fn to_json(&self) -> Value {
        json!({"device": self.device, "cue_device": self.cue_device, "tap_device": self.tap_device})
    }
}

/// impostazioni del mixer che restano fra i riavvii: <cache>/mixer.json = {"autogain": bool}
fn mixer_file(cache: &Path) -> PathBuf {
    cache.join("mixer.json")
}

fn load_autogain(cache: &Path) -> bool {
    std::fs::read_to_string(mixer_file(cache)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.get("autogain").and_then(Value::as_bool)).unwrap_or(false)
}

fn save_autogain(cache: &Path, on: bool) -> Result<(), String> {
    let p = mixer_file(cache);
    let mut v = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    v["autogain"] = json!(on);
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

fn devices_file(cache: &Path) -> PathBuf {
    cache.join("devices.json")
}

fn load_wants(cache: &Path, base: Wants) -> Wants {
    let mut w = base;
    if let Ok(t) = std::fs::read_to_string(devices_file(cache)) {
        match serde_json::from_str::<Value>(&t) {
            Ok(v) => {
                w.apply(&v);
                println!("schede da {}", devices_file(cache).display());
            }
            Err(e) => eprintln!("{}: {e} (uso le opzioni di avvio)", devices_file(cache).display()),
        }
    }
    w
}

fn save_wants(cache: &Path, w: &Wants) -> Result<(), String> {
    let p = devices_file(cache);
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&w.to_json()).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// elenco delle uscite per la Plancia: Windows (WASAPI) dal motore, ASIO dal registro
/// (caricare i driver ASIO per elencarli disturberebbe quello in uso)
fn list_outputs() -> Value {
    let mut out = Vec::new();
    let host = cpal::default_host();
    let def = host.default_output_device().and_then(|d| d.description().ok().map(|n| n.to_string()));
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            let name = d.description().map(|n| n.to_string()).unwrap_or_default();
            let cfg = d.default_output_config().ok();
            out.push(json!({"name": name, "kind": "windows", "channels": cfg.as_ref().map(|c| c.channels()), "rate": cfg.as_ref().map(|c| c.sample_rate()), "default": Some(&name) == def.as_ref()}));
        }
    }
    for name in asio_drivers() {
        out.push(json!({"name": format!("asio:{name}"), "kind": "asio"}));
    }
    Value::Array(out)
}

#[cfg(windows)]
fn asio_drivers() -> Vec<String> {
    let mut names = Vec::new();
    for key in ["HKLM\\SOFTWARE\\ASIO", "HKLM\\SOFTWARE\\WOW6432Node\\ASIO"] {
        let Ok(o) = std::process::Command::new("reg").args(["query", key]).output() else { continue };
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some(i) = line.to_uppercase().find("\\ASIO\\") {
                let n = line[i + 6..].trim().to_string();
                if !n.is_empty() && !names.contains(&n) {
                    names.push(n);
                }
            }
        }
    }
    names
}
#[cfg(not(windows))]
fn asio_drivers() -> Vec<String> {
    Vec::new()
}

fn handle_text(ctx: &Arc<Ctx>, text: &str) {
    let v: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return,
    };
    if v.get("cmd").and_then(Value::as_str) == Some("net.vban") {
        // copia del mix in rete: accesa o spenta dalla Plancia, in qualunque modo (live, playlist, timeline)
        match (&ctx.vban, v.get("value").and_then(Value::as_bool)) {
            (Some(q), Some(on)) => {
                q.set_on(on);
                println!("rete: VBAN {}", if on { "acceso" } else { "spento" });
            }
            (None, _) => error_msg(&ctx.clients, "VBAN non configurato nel motore (opzione --vban)."),
            (_, None) => error_msg(&ctx.clients, "net.vban: serve value true/false"),
        }
        return;
    }
    if v.get("cmd").and_then(Value::as_str) == Some("net.rtt") {
        // giro VBAN Console -> Controller -> qui (rtt.rs): risultato nello stato (inputs[lights_in].rtt) e nel log
        let dump = v.get("dump").and_then(Value::as_bool).unwrap_or(false).then(|| std::env::temp_dir().join("gaia-rtt.json"));
        let r = crate::rtt::PROBE.measure(dump.as_deref());
        println!("rete: giro VBAN {r}");
        broadcast(&ctx.clients, &json!({"type": "net_rtt", "result": r}).to_string());
        return;
    }
    if v.get("cmd").and_then(Value::as_str) == Some("lights.buffer") {
        // riserva dell'ingresso VBAN delle luci in ms (default 40): al volo, senza riavvio
        match (&ctx.vin, v.get("ms").and_then(Value::as_u64)) {
            (Some(i), Some(ms)) => {
                i.set_target_ms(ms as u32);
                println!("luci: riserva ingresso VBAN {} ms", i.target_ms());
            }
            (None, _) => error_msg(&ctx.clients, "Ingresso VBAN non configurato nel motore (opzione --vban-in)."),
            (_, None) => error_msg(&ctx.clients, "lights.buffer: serve ms (numero)"),
        }
        return;
    }
    if v.get("cmd").and_then(Value::as_str) == Some("lights.source") {
        // sorgente della copia per le luci: mix della Console o audio dalla rete (VBAN in)
        match (&ctx.vin, v.get("value").and_then(Value::as_str)) {
            (Some(i), Some(s @ ("net" | "console"))) => {
                i.set_net(s == "net");
                println!("luci: sorgente {}", if s == "net" { "rete (VBAN)" } else { "Console" });
            }
            (None, _) => error_msg(&ctx.clients, "Ingresso VBAN non configurato nel motore (opzione --vban-in)."),
            (_, _) => error_msg(&ctx.clients, "lights.source: serve value \"net\" o \"console\""),
        }
        return;
    }
    if v.get("cmd").and_then(Value::as_str) == Some("out.list") {
        // schede disponibili e scelte adesso; l'elenco puo' richiedere un attimo: thread a parte
        let ctx = ctx.clone();
        thread::spawn(move || {
            let cur = ctx.wants.lock().map(|w| w.to_json()).unwrap_or(Value::Null);
            broadcast(&ctx.clients, &json!({"type": "audio_devices", "outputs": list_outputs(), "current": cur}).to_string());
        });
        return;
    }
    if v.get("cmd").and_then(Value::as_str) == Some("out.set") {
        let _ = ctx.dev_tx.send(v);
        return;
    }
    if v.get("cmd").and_then(Value::as_str) == Some("deck.load") {
        let (Some(k), Some(id)) = (deck(&v), v.get("track").or(v.get("id")).and_then(Value::as_str)) else {
            error_msg(&ctx.clients, "deck.load: servono deck e track");
            return;
        };
        let start = v.get("pos").and_then(Value::as_f64);
        let play = v.get("play").and_then(Value::as_bool).unwrap_or(false);
        let force = v.get("force").and_then(Value::as_bool).unwrap_or(false);
        let (ctx, id) = (ctx.clone(), id.to_string());
        thread::spawn(move || match load_track(&ctx.root, &ctx.cache, &id) {
            Ok((track, cue, hot)) => {
                let _ = ctx.tx.send(Msg::Loaded { deck: k, track: Arc::new(track), cue, hot, start, play, force });
            }
            Err(e) => error_msg(&ctx.clients, &format!("Deck {}: traccia non caricata ({e}).", if k == 0 { "A" } else { "B" })),
        });
        return;
    }
    match parse_cmd(&v) {
        Ok(Some(c)) => {
            // AUTO GAIN resta anche dopo un riavvio del motore
            if let Cmd::Mix(MixVals { autogain: Some(a), .. }) = &c {
                if let Err(e) = save_autogain(&ctx.cache, *a) {
                    eprintln!("mixer.json: {e}");
                }
            }
            let _ = ctx.tx.send(Msg::Cmd(c));
        }
        Ok(None) => {}
        Err(e) => error_msg(&ctx.clients, &e),
    }
}

fn client(ctx: Arc<Ctx>, stream: TcpStream) {
    let peer = stream.peer_addr().map(|a| a.to_string()).unwrap_or_default();
    // Attesa invece di set_read_timeout: su Windows chiudeva i collegamenti da solo (gaia-link/src/attesa.rs)
    let Ok(stream) = gaia_link::attesa::Attesa::new(stream, None) else { return };
    let mut ws = match tungstenite::accept(stream) {
        Ok(ws) => ws,
        Err(e) => {
            eprintln!("WebSocket {peer}: {e}");
            return;
        }
    };
    let _ = ws.get_mut().set_read_timeout(Some(Duration::from_millis(10)));
    let (otx, orx) = mpsc::channel::<String>();
    if let Ok(mut c) = ctx.clients.lock() {
        c.push(otx);
    }
    println!("collegato: {peer}");
    loop {
        match ws.read() {
            Ok(Message::Text(t)) => handle_text(&ctx, t.as_str()),
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
        while let Ok(s) = orx.try_recv() {
            if ws.send(Message::text(s)).is_err() {
                println!("scollegato: {peer}");
                return;
            }
        }
    }
    println!("scollegato: {peer}");
}

// ---------- uscita audio ----------

#[derive(Clone)]
struct OutputInfo {
    device: String,
    rate: f64,
    ok: bool,
    error: Option<String>,
}

/// "Main (Traktor Kontrol Z1|MOTU": schede in ordine di preferenza, separate da |,
/// ognuna come parte del nome. Vale la prima che c'e' (e che non e' in avoid,
/// cioe' gia' usata da un'altra uscita del motore). "predefinita" (o "default") =
/// l'uscita predefinita di Windows, indice def. Restituisce l'indice in names.
fn pick_device(names: &[String], want: &str, avoid: Option<&str>, def: Option<usize>) -> Option<usize> {
    for alt in want.split('|').map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()) {
        if alt == "predefinita" || alt == "default" {
            // mai il cavo virtuale delle luci: Windows a volte lo mette come predefinito dopo l'installazione
            if let Some(i) = def.filter(|&i| Some(names[i].as_str()) != avoid && !names[i].to_lowercase().contains("vb-audio")) {
                return Some(i);
            }
            continue;
        }
        if let Some(i) = names.iter().position(|n| n.to_lowercase().contains(&alt) && Some(n.as_str()) != avoid) {
            return Some(i);
        }
    }
    None
}

fn find_device(want: &Option<String>) -> Result<cpal::Device, String> {
    find_device_avoid(want, None)
}

fn find_device_avoid(want: &Option<String>, avoid: Option<&str>) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    match want {
        None => host.default_output_device().ok_or_else(|| "nessuna uscita audio predefinita".to_string()),
        Some(w) => {
            let devs: Vec<cpal::Device> = host.output_devices().map_err(|e| e.to_string())?.collect();
            let names: Vec<String> = devs.iter().map(|d| d.description().map(|n| n.to_string()).unwrap_or_default()).collect();
            let def_name = host.default_output_device().and_then(|d| d.description().ok().map(|n| n.to_string()));
            let def = def_name.and_then(|dn| names.iter().position(|n| *n == dn));
            // in ordine di preferenza; "asio:NOME" = driver ASIO (16/11: Z1 a 4 canali, cuffia nello
            // stesso giro del master), le altre come prima sulle uscite di Windows
            for alt in w.split('|').map(str::trim).filter(|a| !a.is_empty()) {
                if let Some(name) = alt.strip_prefix("asio:").or_else(|| alt.strip_prefix("ASIO:")) {
                    match asio_device(name.trim()) {
                        Ok(d) => return Ok(d),
                        Err(e) => eprintln!("ASIO \"{}\": {e}", name.trim()),
                    }
                    continue;
                }
                if let Some(i) = pick_device(&names, alt, avoid, def) {
                    return Ok(devs[i].clone());
                }
            }
            Err(format!("uscita \"{}\" non trovata", w.replace('|', "\" o \"")))
        }
    }
}

/// driver ASIO per nome (parte del nome, maiuscole non contano)
#[cfg(all(windows, feature = "asio"))]
fn asio_device(name: &str) -> Result<cpal::Device, String> {
    let host = cpal::host_from_id(cpal::HostId::Asio).map_err(|e| e.to_string())?;
    let want = name.to_lowercase();
    let mut seen = Vec::new();
    for d in host.output_devices().map_err(|e| e.to_string())? {
        let n = d.description().map(|n| n.to_string()).unwrap_or_default();
        if n.to_lowercase().contains(&want) {
            return Ok(d);
        }
        seen.push(n);
    }
    Err(format!("driver non trovato (ci sono: {})", seen.join(", ")))
}
#[cfg(not(all(windows, feature = "asio")))]
fn asio_device(_name: &str) -> Result<cpal::Device, String> {
    Err("motore compilato senza ASIO".into())
}

/// cuffia tra la callback del master e quella dell'uscita cuffia (e copia per le luci):
/// piccolo buffer tenuto al livello giusto. 16/11: senza controllo il livello saliva
/// (le due uscite non consumano esattamente allo stesso ritmo) fino a HP_MAX, ~190 ms:
/// cuffia in ritardo sul master. Ora la lettura accelera o rallenta di poco (al massimo
/// HP_ADJ) finche' il buffer torna intorno a HP_TARGET.
struct HpRing {
    q: VecDeque<f32>,
    primed: bool,
    /// frame del motore per ogni frame dell'uscita (1 = stessa frequenza, cuffia);
    /// il cavo virtuale delle luci puo' andare a 48 kHz col motore a 44.1
    step: f64,
    frac: f64,
    /// livello voluto (campioni, oltre al blocco della callback): cuffia minimo, luci piu' largo
    target: usize,
}
type Hp = Arc<Mutex<HpRing>>;
/// luci (cavo virtuale, altro dispositivo e altra frequenza): margine largo, il ritardo non conta
const HP_TARGET: usize = 2 * 768;
/// cuffia (16/11, "come il direct monitor"): il minimo sopra il blocco della callback
const HP_TARGET_CUE: usize = 2 * 256;
const HP_MAX: usize = 2 * 8192;
/// correzione massima della velocita' di lettura (0,5%: non si sente in cuffia)
const HP_ADJ: f64 = 0.005;
/// frame di scarto per arrivare alla correzione massima
const HP_GAIN_FRAMES: f64 = 400.0;

impl HpRing {
    fn new() -> Self {
        HpRing { q: VecDeque::with_capacity(HP_MAX + 4096), primed: false, step: 1.0, frac: 0.0, target: HP_TARGET }
    }
    fn cue() -> Self {
        HpRing { target: HP_TARGET_CUE, ..HpRing::new() }
    }
    fn set_step(&mut self, step: f64) {
        self.step = if step.is_finite() && step > 0.0 { step } else { 1.0 };
        self.frac = 0.0;
        self.primed = false;
        self.q.clear();
    }
    fn push(&mut self, s: &[f32]) {
        self.q.extend(s.iter().copied());
        while self.q.len() > HP_MAX {
            self.q.pop_front();
        }
    }
    /// riempie l'uscita cuffia (stereo sui primi due canali); a vuoto silenzio e si riparte dal livello giusto
    /// riempie l'uscita, con interpolazione lineare a passo step (frequenze diverse) corretto
    /// di poco per tenere il buffer intorno a HP_TARGET (orologi che non coincidono)
    fn pull(&mut self, out: &mut [f32], ch: usize) {
        let frames = out.len() / ch.max(1);
        out.fill(0.0);
        let base = (frames as f64 * self.step).ceil() as usize + 2;
        let over = (self.q.len() / 2) as f64 - (self.target / 2 + base) as f64;
        let step = if self.primed { self.step * (1.0 + (over / HP_GAIN_FRAMES).clamp(-1.0, 1.0) * HP_ADJ) } else { self.step };
        let need = (frames as f64 * step + self.frac).ceil() as usize + 2;
        if !self.primed {
            if self.q.len() < self.target + 2 * need {
                return;
            }
            self.primed = true;
        }
        if self.q.len() < 2 * need {
            self.primed = false;
            return;
        }
        for f in 0..frames {
            let i = self.frac as usize;
            let t = (self.frac - i as f64) as f32;
            let (l0, r0, l1, r1) = (self.q[2 * i], self.q[2 * i + 1], self.q[2 * i + 2], self.q[2 * i + 3]);
            out[f * ch] = l0 + (l1 - l0) * t;
            if ch > 1 {
                out[f * ch + 1] = r0 + (r1 - r0) * t;
            }
            self.frac += step;
        }
        let used = self.frac as usize;
        self.q.drain(..2 * used);
        self.frac -= used as f64;
    }
}

fn f32_config(dev: &cpal::Device, rate: Option<u32>) -> Result<cpal::StreamConfig, String> {
    let sup = dev.default_output_config().map_err(|e| e.to_string())?;
    if sup.sample_format() == cpal::SampleFormat::F32 && rate.is_none_or(|r| r == sup.sample_rate()) {
        return Ok(sup.config());
    }
    let r = rate.unwrap_or(sup.sample_rate());
    dev.supported_output_configs()
        .map_err(|e| e.to_string())?
        .find(|c| c.sample_format() == cpal::SampleFormat::F32 && c.min_sample_rate() <= r && r <= c.max_sample_rate())
        .map(|c| c.with_sample_rate(r).config())
        .ok_or_else(|| format!("nessun formato F32 a {r} Hz"))
}

/// uscita cuffia separata alla stessa frequenza del master
fn open_cue(want: &str, rate: f64, hp: Hp, err_tx: Sender<String>, master: &str) -> Result<(cpal::Stream, OutputInfo), String> {
    let dev = find_device_avoid(&Some(want.to_string()), Some(master))?;
    let name = dev.description().map(|n| n.to_string()).unwrap_or_else(|_| "?".into());
    let cfg = f32_config(&dev, Some(rate as u32)).map_err(|e| format!("{name}: {e}"))?;
    let ch = cfg.channels as usize;
    let stream = dev
        .build_output_stream(
            cfg,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| match hp.lock() {
                Ok(mut q) => q.pull(data, ch),
                Err(_) => data.fill(0.0),
            },
            move |e| {
                let _ = err_tx.send(e.to_string());
            },
            None,
        )
        .map_err(|e| format!("{name}: {e}"))?;
    stream.play().map_err(|e| format!("{name}: {e}"))?;
    Ok((stream, OutputInfo { device: name, rate, ok: true, error: None }))
}

/// uscita per le luci (cavo virtuale): alla frequenza del dispositivo, il buffer adatta
fn open_tap(want: &str, rate: f64, tap: Hp, err_tx: Sender<String>, master: &str, giri: Arc<AtomicU64>, cavo: Arc<crate::luci::Cavo>) -> Result<(cpal::Stream, OutputInfo), String> {
    let dev = find_device_avoid(&Some(want.to_string()), Some(master))?;
    let name = dev.description().map(|n| n.to_string()).unwrap_or_else(|_| "?".into());
    let cfg = f32_config(&dev, Some(rate as u32)).or_else(|_| f32_config(&dev, None)).map_err(|e| format!("{name}: {e}"))?;
    let (ch, fs) = (cfg.channels as usize, cfg.sample_rate as f64);
    if let Ok(mut q) = tap.lock() {
        q.set_step(rate / fs);
    }
    let sente = cavo.clone();
    let mut lp = 0.0f32;
    let stream = dev
        .build_output_stream(
            cfg,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                giri.fetch_add(1, Ordering::Relaxed);
                match tap.lock() {
                    Ok(mut q) => q.pull(data, ch),
                    Err(_) => data.fill(0.0),
                }
                sente.ascolta(data, ch, fs, &mut lp);
            },
            move |e| {
                let _ = err_tx.send(e.to_string());
            },
            None,
        )
        .map_err(|e| format!("{name}: {e}"))?;
    stream.play().map_err(|e| format!("{name}: {e}"))?;
    cavo.aperta();
    Ok((stream, OutputInfo { device: name, rate: fs, ok: true, error: None }))
}

/// uscita con campioni interi: il motore rende in f32 in un buffer gia' pronto, poi si converte
fn build_converted<T, B, E>(dev: &cpal::Device, cfg: cpal::StreamConfig, mut body: B, on_err: E) -> Result<cpal::Stream, cpal::Error>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
    B: FnMut(&mut [f32]) + Send + 'static,
    E: FnMut(cpal::Error) + Send + 'static,
{
    let mut scratch: Vec<f32> = Vec::with_capacity(65536);
    dev.build_output_stream(
        cfg,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            scratch.resize(data.len(), 0.0);
            body(&mut scratch);
            for (d, s) in data.iter_mut().zip(scratch.iter()) {
                *d = T::from_sample(*s);
            }
        },
        on_err,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn open_output(want: &Option<String>, engine: &Arc<Mutex<Engine>>, err_tx: Sender<String>, hp: Hp, tap: Hp, vban: Option<crate::vban::Queue>, vban_rate: Arc<Mutex<f64>>, vin: Option<crate::vban_in::Shared>, master_ch: Arc<std::sync::atomic::AtomicUsize>) -> Result<(cpal::Stream, OutputInfo), String> {
    let dev = find_device(want)?;
    let name = dev.description().map(|n| n.to_string()).unwrap_or_else(|_| "?".into());
    let sup = dev.default_output_config().map_err(|e| e.to_string())?;
    let format = sup.sample_format();
    let cfg = sup.config();
    master_ch.store(cfg.channels as usize, Ordering::Relaxed);
    let (ch, fs) = (cfg.channels as usize, cfg.sample_rate as f64);
    if let Ok(mut e) = engine.lock() {
        e.set_rate(fs);
    }
    if let Ok(mut r) = vban_rate.lock() {
        *r = fs;
    }
    let eng = engine.clone();
    let mut net_buf: Vec<f32> = Vec::with_capacity(8192);
    let body = move |data: &mut [f32]| match eng.try_lock() {
                Ok(mut e) => {
                    e.render(data, ch);
                    if e.hp_ext() {
                        if let Ok(mut q) = hp.lock() {
                            q.push(&e.hp_buf);
                        }
                    }
                    if e.tap_ext() {
                        // luci: dalla rete se scelta e viva, altrimenti il mix della Console
                        let frames = e.tap_buf.len() / 2;
                        let from_net = vin.as_ref().is_some_and(|i| i.pull(&mut net_buf, frames, fs, Instant::now()));
                        if let Ok(mut q) = tap.lock() {
                            q.push(if from_net { &net_buf } else { &e.tap_buf });
                        }
                        if let Some(v) = &vban {
                            crate::vban::push(v, &e.tap_buf);
                        }
                    }
                }
                Err(_) => data.fill(0.0),
            };
    let on_err = move |e: cpal::Error| {
        let _ = err_tx.send(e.to_string());
    };
    // F32 diretto; i driver ASIO spesso vogliono interi: si rende in f32 e si converte
    let stream = match format {
        cpal::SampleFormat::F32 => {
            let mut body = body;
            dev.build_output_stream(cfg, move |data: &mut [f32], _: &cpal::OutputCallbackInfo| body(data), on_err, None)
        }
        cpal::SampleFormat::I32 => build_converted::<i32, _, _>(&dev, cfg, body, on_err),
        cpal::SampleFormat::I16 => build_converted::<i16, _, _>(&dev, cfg, body, on_err),
        f => return Err(format!("{name}: formato {f:?} non gestito")),
    }
        .map_err(|e| format!("{name}: {e}"))?;
    stream.play().map_err(|e| format!("{name}: {e}"))?;
    Ok((stream, OutputInfo { device: name, rate: fs, ok: true, error: None }))
}

/// clock interno senza scheda: blocchi da 10 ms in tempo reale
fn null_clock(engine: Arc<Mutex<Engine>>, run: Arc<AtomicBool>, vban: Option<crate::vban::Queue>, vban_rate: Arc<Mutex<f64>>) {
    let fs = 48000.0;
    if let Ok(mut e) = engine.lock() {
        e.set_rate(fs);
    }
    if let Ok(mut r) = vban_rate.lock() {
        *r = fs;
    }
    thread::spawn(move || {
        let mut buf = vec![0f32; 480 * 2];
        let t0 = Instant::now();
        let mut done: u64 = 0;
        while run.load(Ordering::Relaxed) {
            let due = (t0.elapsed().as_secs_f64() * fs) as u64;
            while done + 480 <= due {
                if let Ok(mut e) = engine.lock() {
                    e.render(&mut buf, 2);
                    // senza scheda il VBAN continua: la rete non dipende dall'uscita locale
                    if let (true, Some(v)) = (e.tap_ext(), &vban) {
                        crate::vban::push(v, &e.tap_buf);
                    }
                }
                done += 480;
            }
            thread::sleep(Duration::from_millis(5));
        }
    });
}

fn state_json(s: crate::engine::Snapshot, out: &OutputInfo, cue: &Option<OutputInfo>, tap: &Option<OutputInfo>, vban: &Option<OutputInfo>, net: Option<&crate::vban::Queue>, vin: Option<&crate::vban_in::Shared>, video_in: Option<&crate::vban_in::Shared>) -> String {
    let input = vin.map(|i| {
        let st = i.status(Instant::now());
        let name = if i.filter.is_empty() { "*".to_string() } else { i.filter.clone() };
        json!({"kind": "vban", "role": "lights_in", "device": format!("VBAN \"{name}\" :{}", i.port),
            "ok": st.fresh, "from": st.from.map(|a| a.ip().to_string()), "other": st.other.map(|a| a.ip().to_string()), "stream": st.name, "rate": st.rate,
            "level": (st.level * 1000.0).round() / 1000.0, "lost": st.lost, "underruns": st.underruns,
            "source": if st.net { "net" } else { "console" }, "using": if st.net && st.fresh { "net" } else { "console" },
            "buffer_ms": i.target_ms(), "rtt": crate::rtt::PROBE.last.lock().ok().and_then(|l| l.clone())})
    });
    let video = video_in.map(|i| {
        let st = i.status(Instant::now());
        json!({"kind": "vban", "role": "video_in", "device": format!("VBAN \"{}\" :{}", i.filter, i.port),
            "ok": st.fresh, "from": st.from.map(|a| a.ip().to_string()), "stream": st.name, "rate": st.rate,
            "level": (st.level * 1000.0).round() / 1000.0, "lost": st.lost, "underruns": st.underruns})
    });
    let [da, db] = s.decks;
    let [ma, mb] = s.mix;
    json!({
        "type": "audio_state", "t": s.t, "master": s.master,
        "decks": {"A": da, "B": db},
        "mix": {"A": ma, "B": mb, "xfader": s.xfader, "xf_curve": s.xf_curve, "autogain": s.autogain, "master": s.master_level, "cue_mix": s.cue_mix, "cue_level": s.cue_level, "line": s.line},
        "meters": {"master": s.master_meter, "master_l": s.master_l, "master_r": s.master_r, "limiter_db": s.limiter_db, "headphones": s.headphones_meter},
        "headphones": s.headphones,
        "outputs": std::iter::once(json!({"kind": if out.ok { "wasapi" } else { "none" }, "role": "master", "device": out.device, "rate": out.rate, "ok": out.ok, "error": out.error}))
            .chain(cue.iter().map(|c| json!({"kind": "wasapi", "role": "cue", "device": c.device, "rate": c.rate, "ok": c.ok, "error": c.error})))
            .chain(tap.iter().map(|c| json!({"kind": "wasapi", "role": "lights", "device": c.device, "rate": c.rate, "ok": c.ok, "error": c.error})))
            .chain(vban.iter().map(|c| json!({"kind": "vban", "role": "network", "device": c.device, "rate": c.rate, "ok": c.ok, "error": c.error,
                "on": net.map(|q| q.is_on()).unwrap_or(false), "level": net.map(|q| (q.take_peak() * 1000.0).round() / 1000.0).unwrap_or(0.0)})))
            .collect::<Vec<_>>(),
        "inputs": input.into_iter().chain(video).collect::<Vec<_>>(),
    })
    .to_string()
}

pub fn serve(o: ServeOpts) -> Result<(), String> {
    let (tx, rx): (Sender<Msg>, Receiver<Msg>) = mpsc::channel();
    let (otx, orx) = mpsc::sync_channel::<Out>(256);
    let engine = Arc::new(Mutex::new(Engine::new(48000.0, rx, otx)));
    let clients: Clients = Arc::new(Mutex::new(Vec::new()));
    if let Some(id) = &o.clock {
        let (host, port) = crate::clock::parse_broker(&o.clock_broker)?;
        let counter = engine.lock().map_err(|_| "motore")?.counter.clone();
        crate::clock::start(crate::clock::ClockOpts { id: id.clone(), topic: o.clock_topic.clone(), host, port, udp: crate::clock::parse_udp(&o.clock_udp), source_file: Some(crate::tc_io::default_file(&o.cache)), output_file: Some(crate::tc_gen::default_file(&o.cache)) }, counter);
    }

    let listener = TcpListener::bind(("127.0.0.1", o.port)).map_err(|e| format!("porta {}: {e}", o.port))?;
    // coda VBAN creata qui: la usano sia i comandi (net.vban) sia l'uscita
    let vban_early = o.vban.as_ref().map(|_| crate::vban::new_queue(true));
    // ingresso VBAN per le luci: il thread riceve subito, la callback audio legge se scelto
    let vin: Option<crate::vban_in::Shared> = match &o.vban_in {
        None => None,
        Some(spec) => {
            let (name, port) = crate::vban_in::parse_spec(spec)?;
            let i = crate::vban_in::Input::new(&name, port, o.lights_net);
            i.set_probe(true);
            match crate::vban_in::start(i.clone()) {
                Ok(()) => {
                    println!("rete: ingresso VBAN \"{}\" sulla porta {port}, luci da {}", if name.is_empty() { "*" } else { &name }, if o.lights_net { "rete" } else { "Console" });
                    Some(i)
                }
                Err(e) => {
                    eprintln!("{e}");
                    None
                }
            }
        }
    };
    // striscia VIDEO: audio delle sorgenti NDI dal motore video (video-engine/src/audio.rs)
    let video_in: Option<crate::vban_in::Shared> = if o.video_in == "off" { None } else {
        let (name, port) = crate::vban_in::parse_spec(&o.video_in)?;
        let i = crate::vban_in::Input::new(&name, port, true);
        match crate::vban_in::start(i.clone()) {
            Ok(()) => {
                println!("rete: striscia VIDEO dal flusso VBAN \"{name}\" sulla porta {port}");
                if let Ok(mut e) = engine.lock() {
                    e.set_line(i.clone());
                }
                Some(i)
            }
            Err(e) => {
                eprintln!("striscia VIDEO: {e}");
                None
            }
        }
    };
    if load_autogain(&o.cache) {
        let _ = tx.send(Msg::Cmd(Cmd::Mix(MixVals { autogain: Some(true), ..Default::default() })));
    }
    let mut wants = load_wants(&o.cache, Wants { device: o.device.clone(), cue_device: o.cue_device.clone(), tap_device: o.tap_device.clone() });
    let wants_shared = Arc::new(Mutex::new(wants.clone()));
    let (dev_tx, dev_rx) = mpsc::channel::<Value>();
    let ctx = Arc::new(Ctx { root: o.root.clone(), cache: o.cache.clone(), tx, clients: clients.clone(), vban: vban_early.clone(), vin: vin.clone(), dev_tx, wants: wants_shared.clone() });
    {
        let ctx = ctx.clone();
        thread::spawn(move || {
            for s in listener.incoming().flatten() {
                let ctx = ctx.clone();
                thread::spawn(move || client(ctx, s));
            }
        });
    }

    // uscita: la scheda, altrimenti clock interno e nuovo tentativo ogni 5 s
    let (err_tx, err_rx) = mpsc::channel::<String>();
    let mut stream: Option<cpal::Stream> = None;
    let mut info = OutputInfo { device: String::new(), rate: 48000.0, ok: false, error: None };
    let null_run = Arc::new(AtomicBool::new(false));
    let mut retry_at = Instant::now();
    let hp: Hp = Arc::new(Mutex::new(HpRing::cue()));
    // canali dell'uscita master: con 4 o piu' (Z1 in ASIO) la cuffia e' sui canali 3-4, niente uscita a parte
    let master_ch = Arc::new(std::sync::atomic::AtomicUsize::new(2));
    // cuffia separata: errori a parte, si riapre da sola
    let (cue_err_tx, cue_err_rx) = mpsc::channel::<String>();
    let mut cue_stream: Option<cpal::Stream> = None;
    let mut cue_info: Option<OutputInfo> = wants.cue_device.as_ref().map(|d| OutputInfo { device: d.clone(), rate: 0.0, ok: false, error: Some("non aperta".into()) });
    let mut cue_retry_at = Instant::now();
    // uscita per le luci (cavo virtuale verso DMX Master): come la cuffia, a parte
    let tap: Hp = Arc::new(Mutex::new(HpRing::new()));
    let (tap_err_tx, tap_err_rx) = mpsc::channel::<String>();
    let mut tap_stream: Option<cpal::Stream> = None;
    let mut tap_info: Option<OutputInfo> = wants.tap_device.as_ref().map(|d| OutputInfo { device: d.clone(), rate: 0.0, ok: false, error: Some("non aperta".into()) });
    let mut tap_retry_at = Instant::now();
    // giri della scheda delle luci: se si fermano senza errori l'uscita e' muta e si riapre (vedi STALL_S)
    let tap_giri = Arc::new(AtomicU64::new(0));
    let mut tap_visto = (0u64, Instant::now());
    // DMX Master va riagganciato quando questa uscita si riapre (luci.rs)
    let cavo = Arc::new(crate::luci::Cavo::default());
    let tap_nome = Arc::new(Mutex::new(wants.tap_device.clone()));
    if let (Some(id), false) = (&o.clock, o.no_audio) {
        let (host, port) = crate::clock::parse_broker(&o.clock_broker)?;
        crate::luci::start(id, host, port, tap_nome.clone(), cavo.clone());
    }
    // copia del mix in rete (VBAN): stessa sorgente del tap, spedita da un thread a parte
    let vban_rate = Arc::new(Mutex::new(48000.0f64));
    let (vban_q, vban_info): (Option<crate::vban::Queue>, Option<OutputInfo>) = match &o.vban {
        None => (None, None),
        Some(spec) => match crate::vban::parse_targets(spec) {
            Err(e) => {
                eprintln!("VBAN: {e}");
                (None, Some(OutputInfo { device: spec.clone(), rate: 0.0, ok: false, error: Some(e) }))
            }
            Ok(targets) => {
                let q = vban_early.clone().unwrap_or_else(|| crate::vban::new_queue(true));
                let label = format!("VBAN \"{}\" -> {}", o.vban_name, targets.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", "));
                match crate::vban::start(q.clone(), targets, o.vban_name.clone(), vban_rate.clone(), Arc::new(AtomicBool::new(true))) {
                    Ok(()) => {
                        println!("rete: {label}");
                        if let Ok(mut e) = engine.lock() {
                            e.set_tap_ext(true);   // il mix per le luci serve anche al VBAN
                        }
                        (Some(q), Some(OutputInfo { device: label, rate: 0.0, ok: true, error: None }))
                    }
                    Err(e) => (None, Some(OutputInfo { device: label, rate: 0.0, ok: false, error: Some(e) })),
                }
            }
        },
    };
    let try_open = |stream: &mut Option<cpal::Stream>, info: &mut OutputInfo, device: &Option<String>| {
        if o.no_audio {
            info.error = Some("senza audio (--no-audio)".into());
            return;
        }
        match open_output(device, &engine, err_tx.clone(), hp.clone(), tap.clone(), vban_q.clone(), vban_rate.clone(), vin.clone(), master_ch.clone()) {
            Ok((s, i)) => {
                null_run.store(false, Ordering::Relaxed);
                println!("uscita: {} ({} Hz)", i.device, i.rate);
                *stream = Some(s);
                *info = i;
            }
            Err(e) => {
                if info.error.as_deref() != Some(e.as_str()) {
                    eprintln!("uscita audio: {e} (continuo senza suono, riprovo ogni 5 s)");
                }
                info.ok = false;
                info.error = Some(e);
            }
        }
    };
    try_open(&mut stream, &mut info, &wants.device);
    let open_cue_now = |cue_stream: &mut Option<cpal::Stream>, cue_info: &mut Option<OutputInfo>, rate: f64, master: &str, cue_device: &Option<String>| {
        let Some(want) = cue_device else { return };
        if master_ch.load(Ordering::Relaxed) >= 4 {
            if let Ok(mut e) = engine.lock() {
                e.set_hp_ext(false);
            }
            *cue_stream = None;
            *cue_info = Some(OutputInfo { device: format!("{master} · canali 3-4"), rate, ok: true, error: None });
            return;
        }
        match open_cue(want, rate, hp.clone(), cue_err_tx.clone(), master) {
            Ok((s, i)) => {
                println!("cuffia: {} ({} Hz)", i.device, i.rate);
                if let Ok(mut e) = engine.lock() {
                    e.set_hp_ext(true);
                }
                *cue_stream = Some(s);
                *cue_info = Some(i);
            }
            Err(e) => {
                if cue_info.as_ref().and_then(|c| c.error.as_deref()) != Some(e.as_str()) {
                    eprintln!("cuffia: {e} (riprovo ogni 5 s)");
                }
                *cue_info = Some(OutputInfo { device: want.clone(), rate, ok: false, error: Some(e) });
            }
        }
    };
    let open_tap_now = |tap_stream: &mut Option<cpal::Stream>, tap_info: &mut Option<OutputInfo>, rate: f64, master: &str, tap_device: &Option<String>| {
        let Some(want) = tap_device else { return };
        match open_tap(want, rate, tap.clone(), tap_err_tx.clone(), master, tap_giri.clone(), cavo.clone()) {
            Ok((s, i)) => {
                println!("luci: {} ({} Hz)", i.device, i.rate);
                if let Ok(mut e) = engine.lock() {
                    e.set_tap_ext(true);
                }
                *tap_stream = Some(s);
                *tap_info = Some(i);
            }
            Err(e) => {
                if tap_info.as_ref().and_then(|c| c.error.as_deref()) != Some(e.as_str()) {
                    eprintln!("luci: {e} (riprovo ogni 5 s)");
                }
                *tap_info = Some(OutputInfo { device: want.clone(), rate, ok: false, error: Some(e) });
            }
        }
    };
    if stream.is_some() {
        open_cue_now(&mut cue_stream, &mut cue_info, info.rate, &info.device, &wants.cue_device);
        open_tap_now(&mut tap_stream, &mut tap_info, info.rate, &info.device, &wants.tap_device);
    }
    if stream.is_none() {
        null_run.store(true, Ordering::Relaxed);
        null_clock(engine.clone(), null_run.clone(), vban_q.clone(), vban_rate.clone());
    }
    println!("gaia-audio in ascolto su ws://127.0.0.1:{} (musica {}, cache {})", o.port, o.root.display(), o.cache.display());

    // ultimo stato arrivato dal motore: lo manda solo render(), cioe' il callback della scheda (o il
    // clock interno). Vedi "scheda muta" qui sotto
    let mut last_state = Instant::now();
    loop {
        match orx.recv_timeout(Duration::from_millis(200)) {
            Ok(Out::State(s)) => {
                last_state = Instant::now();
                broadcast(&clients, &state_json(s, &info, &cue_info, &tap_info, &vban_info, vban_q.as_ref(), vin.as_ref(), video_in.as_ref()))
            }
            Ok(Out::SaveCues { id, cue, hot }) => {
                if let Err(e) = save_cues(&o.cache, &id, cue, &hot) {
                    error_msg(&clients, &format!("punti della traccia non salvati: {e}"));
                }
            }
            Ok(Out::Drop(t)) => drop(t),
            Ok(Out::Grid { id, rel, op, pos }) => {
                let edit = match op {
                    GridOp::Bpm(b) => GridEdit::SetBpm(b),
                    GridOp::Move(s) => GridEdit::Move(s),
                    GridOp::Double => GridEdit::Double,
                    GridOp::Half => GridEdit::Half,
                    GridOp::AnchorHere => GridEdit::Anchor(pos),
                    GridOp::Lock(l) => GridEdit::Lock(l),
                };
                match library::edit_grid(&o.cache, &rel, edit) {
                    Ok(t) => {
                        let _ = ctx.tx.send(Msg::GridSet { id: id.clone(), bpm: t.grid.bpm, first_beat: t.grid.first_beat, confidence: t.grid.confidence, locked: t.locked });
                        broadcast(&clients, &json!({"type": "audio_grid", "id": id, "bpm": t.grid.bpm, "first_beat": t.grid.first_beat, "confidence": t.grid.confidence, "locked": t.locked}).to_string());
                    }
                    Err(e) => error_msg(&clients, &format!("griglia non corretta: {e}")),
                }
            }
            Ok(Out::Error(e)) => error_msg(&clients, &e),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("motore fermo".into()),
        }
        // schede cambiate dalla Plancia: si chiudono tutte e si riaprono dal giro qui sotto (clock interno nel frattempo)
        if let Ok(v) = dev_rx.try_recv() {
            let mut nw = wants.clone();
            if nw.apply(&v) {
                wants = nw;
                if let Ok(mut w) = wants_shared.lock() {
                    *w = wants.clone();
                }
                match save_wants(&o.cache, &wants) {
                    Ok(()) => println!("schede: master {:?}, cuffia {:?}, luci {:?}", wants.device, wants.cue_device, wants.tap_device),
                    Err(e) => error_msg(&clients, &format!("schede cambiate ma non salvate: {e}")),
                }
                if let Ok(mut t) = tap_nome.lock() {
                    *t = wants.tap_device.clone();
                }
                tap_stream = None;
                cue_stream = None;
                stream = None;
                if let Ok(mut en) = engine.lock() {
                    en.set_hp_ext(false);
                    en.set_tap_ext(vban_q.is_some());
                }
                master_ch.store(2, Ordering::Relaxed);
                info.ok = false;
                info.error = Some("cambio scheda".into());
                cue_info = wants.cue_device.as_ref().map(|d| OutputInfo { device: d.clone(), rate: 0.0, ok: false, error: Some("non aperta".into()) });
                tap_info = wants.tap_device.as_ref().map(|d| OutputInfo { device: d.clone(), rate: 0.0, ok: false, error: Some("non aperta".into()) });
                retry_at = Instant::now();
                if !null_run.swap(true, Ordering::Relaxed) {
                    null_clock(engine.clone(), null_run.clone(), vban_q.clone(), vban_rate.clone());
                }
            }
            let cur = wants.to_json();
            broadcast(&clients, &json!({"type": "audio_devices_set", "current": cur}).to_string());
        }
        if let Ok(e) = err_rx.try_recv() {
            eprintln!("uscita audio: {e}");
            stream = None;
            info.ok = false;
            info.error = Some(e);
            retry_at = Instant::now() + Duration::from_secs(5);
            if !null_run.swap(true, Ordering::Relaxed) {
                null_clock(engine.clone(), null_run.clone(), vban_q.clone(), vban_rate.clone());
            }
        }
        // scheda muta (4/12/2026, due volte): Windows smette di chiamare il callback senza dare errore
        // (un attimo di USB della Z1 mentre si puliva attorno al PC). Il motore restava acceso ma
        // senza suono ne' stato, Console ferma, fino al riavvio a mano. Se dalla scheda non arriva
        // niente da STALL_S si chiude e si riapre come per un errore, col clock interno nel frattempo:
        // i deck restano carichi
        if stream.is_some() && !null_run.load(Ordering::Relaxed) && last_state.elapsed() > Duration::from_secs_f64(STALL_S) {
            eprintln!("uscita audio: la scheda non chiede audio da {:.1} s (nessun errore da Windows): la riapro", last_state.elapsed().as_secs_f64());
            stream = None;
            info.ok = false;
            info.error = Some("scheda muta, riapro".into());
            retry_at = Instant::now() + Duration::from_secs(1);
            last_state = Instant::now();
            if !null_run.swap(true, Ordering::Relaxed) {
                null_clock(engine.clone(), null_run.clone(), vban_q.clone(), vban_rate.clone());
            }
        }
        if stream.is_none() && !o.no_audio && Instant::now() >= retry_at {
            retry_at = Instant::now() + Duration::from_secs(5);
            try_open(&mut stream, &mut info, &wants.device);
            if stream.is_some() {
                cue_stream = None;
                cue_retry_at = Instant::now();
                tap_stream = None;
                tap_retry_at = Instant::now();
            }
        }
        if let Ok(e) = cue_err_rx.try_recv() {
            eprintln!("cuffia: {e}");
            cue_stream = None;
            if let Ok(mut en) = engine.lock() {
                en.set_hp_ext(false);
            }
            if let Some(c) = cue_info.as_mut() {
                c.ok = false;
                c.error = Some(e);
            }
            cue_retry_at = Instant::now() + Duration::from_secs(5);
        }
        if wants.cue_device.is_some() && cue_stream.is_none() && stream.is_some() && Instant::now() >= cue_retry_at {
            cue_retry_at = Instant::now() + Duration::from_secs(5);
            open_cue_now(&mut cue_stream, &mut cue_info, info.rate, &info.device, &wants.cue_device);
        }
        if let Ok(e) = tap_err_rx.try_recv() {
            eprintln!("luci: {e}");
            tap_stream = None;
            if let Ok(mut en) = engine.lock() {
                en.set_tap_ext(vban_q.is_some());   // il VBAN non dipende dalla scheda delle luci
            }
            if let Some(c) = tap_info.as_mut() {
                c.ok = false;
                c.error = Some(e);
            }
            tap_retry_at = Instant::now() + Duration::from_secs(5);
        }
        // luci mute (31/12): come la scheda principale, Windows puo' smettere di chiamare senza dare errore
        let giri = tap_giri.load(Ordering::Relaxed);
        if tap_stream.is_none() || giri != tap_visto.0 {
            tap_visto = (giri, Instant::now());
        } else if tap_visto.1.elapsed() > Duration::from_secs_f64(STALL_S) {
            eprintln!("luci: la scheda non chiede audio da {:.1} s (nessun errore da Windows): la riapro", tap_visto.1.elapsed().as_secs_f64());
            tap_stream = None;
            tap_visto.1 = Instant::now();
            if let Some(c) = tap_info.as_mut() {
                c.ok = false;
                c.error = Some("scheda muta, riapro".into());
            }
            tap_retry_at = Instant::now() + Duration::from_secs(1);
        }
        if wants.tap_device.is_some() && tap_stream.is_none() && stream.is_some() && Instant::now() >= tap_retry_at {
            tap_retry_at = Instant::now() + Duration::from_secs(5);
            open_tap_now(&mut tap_stream, &mut tap_info, info.rate, &info.device, &wants.tap_device);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comandi_della_pagina() {
        let p = |s: &str| parse_cmd(&serde_json::from_str(s).unwrap());
        assert!(matches!(p(r#"{"cmd":"deck.play","deck":"B"}"#), Ok(Some(Cmd::Play(1, None)))));
        assert!(matches!(p(r#"{"cmd":"deck.play","deck":"A","value":false}"#), Ok(Some(Cmd::Play(0, Some(false))))));
        assert!(matches!(p(r#"{"cmd":"mix.ramp","ch":"B","fader":0,"seconds":4,"pause":true}"#), Ok(Some(Cmd::Ramp(1, _, _, true)))));
        assert!(matches!(p(r#"{"cmd":"deck.hotcue","deck":"A","n":3,"op":"clear"}"#), Ok(Some(Cmd::HotCue(0, 3, HotOp::Clear)))));
        assert!(matches!(p(r#"{"cmd":"mix.set","ch":"A","values":{"lo":-1,"cue":true}}"#), Ok(Some(Cmd::MixCh(0, MixVals { lo: Some(-1.0), cue: Some(true), .. })))));
        assert!(matches!(p(r#"{"cmd":"mix.set","values":{"xfader":0.5}}"#), Ok(Some(Cmd::Mix(MixVals { xfader: Some(0.5), .. })))));
        assert!(matches!(p(r#"{"cmd":"deck.zoom","deck":"A","value":4}"#), Ok(None)));
        assert!(matches!(p(r#"{"cmd":"grid.edit","deck":"B","op":"move","value":0.005}"#), Ok(Some(Cmd::Grid(1, GridOp::Move(_))))));
        assert!(matches!(p(r#"{"cmd":"grid.edit","deck":"A","op":"anchor"}"#), Ok(Some(Cmd::Grid(0, GridOp::AnchorHere)))));
        assert!(p(r#"{"cmd":"grid.edit","deck":"A","op":"rm"}"#).is_err());
        assert!(p(r#"{"cmd":"deck.play","deck":"C"}"#).is_err());
        assert!(p(r#"{"cmd":"rm -rf"}"#).is_err());
    }

    #[test]
    fn buffer_cuffia() {
        let mut r = HpRing::new();
        let mut out = vec![1f32; 512 * 2];
        r.push(&vec![0.5; 512 * 2]);
        r.pull(&mut out, 2);
        assert!(out.iter().all(|x| *x == 0.0), "prima di riempirsi: silenzio");
        r.push(&vec![0.5; HP_TARGET + 1024]);
        r.pull(&mut out, 2);
        assert!(out.iter().all(|x| *x == 0.5), "pieno: suona");
        let mut out4 = vec![1f32; 256 * 4];
        r.pull(&mut out4, 4);
        assert!(out4[0] == 0.5 && out4[1] == 0.5 && out4[2] == 0.0 && out4[3] == 0.0, "stereo sui primi due canali");
        r.push(&vec![0.1; HP_MAX * 2]);
        assert!(r.q.len() <= HP_MAX, "non cresce oltre il massimo");
    }

    #[test]
    fn buffer_cuffia_non_accumula_ritardo() {
        // il master consegna lo 0,3% in piu' di quanto la cuffia consuma: senza controllo il
        // buffer cresceva fino al massimo (~190 ms); ora resta vicino al livello voluto (cuffia: il minimo)
        let mut r = HpRing::cue();
        let mut out = vec![0f32; 441 * 2];
        let mut carry = 0.0f64;
        for _ in 0..6000 {
            carry += 441.0 * 1.003;
            let n = carry as usize;
            carry -= n as f64;
            r.push(&vec![0.25; n * 2]);
            r.pull(&mut out, 2);
        }
        let ms = (r.q.len() / 2) as f64 / 44.1;
        assert!(ms < 25.0, "buffer cuffia {ms:.1} ms");
        assert!(out.iter().all(|x| (*x - 0.25).abs() < 1e-6), "suona senza buchi");
        // e se consegna meno (orologio piu' lento) non si svuota a scatti
        let mut gaps = 0;
        for _ in 0..6000 {
            carry += 441.0 * 0.997;
            let n = carry as usize;
            carry -= n as f64;
            r.push(&vec![0.25; n * 2]);
            r.pull(&mut out, 2);
            if out[0] == 0.0 {
                gaps += 1;
            }
        }
        assert!(gaps <= 2, "{gaps} blocchi muti");
    }

    #[test]
    fn buffer_luci_a_frequenza_diversa() {
        // motore a 44.1 kHz, cavo virtuale a 48: una rampa deve uscire continua e piu' lenta
        let mut r = HpRing::new();
        r.set_step(44100.0 / 48000.0);
        let ramp: Vec<f32> = (0..8000).flat_map(|i| [i as f32, -(i as f32)]).collect();
        r.push(&ramp);
        let mut out = vec![0f32; 480 * 2];
        r.pull(&mut out, 2);
        assert!((out[2] - out[0] - 0.91875).abs() < 1e-3, "passo 44.1/48: {}", out[2] - out[0]);
        assert!(out.chunks(2).all(|f| f[1] == -f[0]), "destro e sinistro restano allineati");
        let last = out[out.len() - 2];
        r.pull(&mut out, 2);
        assert!((out[0] - last - 0.91875).abs() < 1e-3, "continua tra un blocco e l'altro");
    }

    #[test]
    fn scheda_preferita_o_alternativa() {
        let names: Vec<String> = ["Speakers (Realtek)", "Out 1-2 (MOTU M Series)", "CABLE Input (VB-Audio Virtual Cable) [Speaker]"].iter().map(|s| s.to_string()).collect();
        assert_eq!(pick_device(&names, "Main (Traktor Kontrol Z1|MOTU", None, None), Some(1), "senza Z1: la MOTU");
        let z1: Vec<String> = ["Main (Traktor Kontrol Z1 WDM Audio)", "Out 1-2 (MOTU M Series)"].iter().map(|s| s.to_string()).collect();
        assert_eq!(pick_device(&z1, "Main (Traktor Kontrol Z1|MOTU", None, None), Some(0), "con la Z1: la Z1, prima nell'elenco");
        assert_eq!(pick_device(&names, "Headphone (Traktor Kontrol Z1|MOTU", Some("Out 1-2 (MOTU M Series)"), None), None, "cuffia: non la stessa uscita del master");
        assert_eq!(pick_device(&names, " cable input (vb-audio ", None, None), Some(2), "spazi e maiuscole non contano");
        // nessuna delle schede elencate: l'uscita predefinita di Windows
        assert_eq!(pick_device(&names, "Main (Traktor Kontrol Z1|MOTU X|predefinita", None, Some(0)), Some(0), "ripiego sulla predefinita");
        assert_eq!(pick_device(&names, "Main (Traktor Kontrol Z1|default", None, None), None, "nessuna predefinita: niente");
        assert_eq!(pick_device(&names, "Z1|predefinita", Some("Speakers (Realtek)"), Some(0)), None, "la predefinita gia' usata dal master: no");
        assert_eq!(pick_device(&names, "Z1|predefinita", None, Some(2)), None, "predefinita = VB-Cable: no (la musica finirebbe nel cavo)");
    }

    #[test]
    fn schede_dalla_plancia() {
        let mut w = Wants { device: Some("Main".into()), cue_device: Some("Headphone".into()), tap_device: None };
        // solo le chiavi presenti cambiano; null o "" = nessuna
        assert!(w.apply(&json!({"cmd": "out.set", "device": "asio:Traktor Kontrol Z1|Main", "cue_device": null})));
        assert_eq!(w, Wants { device: Some("asio:Traktor Kontrol Z1|Main".into()), cue_device: None, tap_device: None });
        assert!(!w.apply(&json!({"device": "asio:Traktor Kontrol Z1|Main"})));
        assert!(w.apply(&json!({"tap_device": " CABLE Input "})));
        assert_eq!(w.tap_device.as_deref(), Some("CABLE Input"));
        let dir = std::env::temp_dir().join(format!("gaia-wants-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        save_wants(&dir, &w).unwrap();
        assert_eq!(load_wants(&dir, Wants::default()), w);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_iso() {
        let s = iso_now();
        assert_eq!(s.len(), 24);
        assert!(s.starts_with("20") && s.ends_with('Z'));
    }

    #[test]
    fn id_traccia() {
        assert!(valid_id("0123456789abcdef"));
        assert!(!valid_id("../../etc/passwd"));
        assert!(!valid_id("0123456789ABCDEF"));
    }
}
