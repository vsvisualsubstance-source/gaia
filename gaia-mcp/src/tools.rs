//! I tool di gaia-mcp. Tutti in sola lettura (fase 1): file del bridge, GET al bridge, stato dei
//! motori ascoltato sul loro WebSocket, stato dell'agente da MQTT.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// testo massimo di una risposta: oltre si tronca e si dice come restringere
const MAX_TEXT: usize = 40_000;

pub struct Ctx {
    pub root: PathBuf,
    bridge: String,
    audio_ws: String,
    video_ws: String,
    mqtt: (String, u16),
    /// false nei test: niente rete
    net: bool,
}

impl Ctx {
    pub fn from_env() -> Ctx {
        let env = |k: &str, d: &str| std::env::var(k).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| d.to_string());
        let mq = env("GAIA_MQTT", "127.0.0.1:11883");
        let (h, p) = mq.rsplit_once(':').map(|(h, p)| (h.to_string(), p.parse().unwrap_or(11883))).unwrap_or((mq.clone(), 11883));
        Ctx {
            root: find_root(),
            bridge: env("GAIA_BRIDGE", "127.0.0.1:8080"),
            audio_ws: env("GAIA_AUDIO_WS", "ws://127.0.0.1:8790"),
            video_ws: env("GAIA_VIDEO_WS", "ws://127.0.0.1:8791"),
            mqtt: (h, p),
            net: true,
        }
    }

    #[cfg(test)]
    pub fn test(root: PathBuf) -> Ctx {
        Ctx { root, bridge: String::new(), audio_ws: String::new(), video_ws: String::new(), mqtt: (String::new(), 0), net: false }
    }

    fn data(&self) -> PathBuf {
        self.root.join("plancia").join("data")
    }
}

/// la cartella del repo: GAIA_ROOT, o la prima cartella sopra l'exe (o la corrente) con plancia/data
fn find_root() -> PathBuf {
    if let Some(r) = std::env::var_os("GAIA_ROOT") {
        return PathBuf::from(r);
    }
    let starts = [std::env::current_exe().ok(), std::env::current_dir().ok()];
    for s in starts.into_iter().flatten() {
        if let Some(d) = s.ancestors().find(|d| d.join("plancia").join("data").is_dir()) {
            return d.to_path_buf();
        }
    }
    PathBuf::from(r"C:\gaia")
}

pub fn list() -> Value {
    json!([
        {
            "name": "gaia_status",
            "description": "Stato della piattaforma show in un colpo: bridge della Plancia (show caricato?), progetto aperto, motore audio e motore video (orologio, timeline della Regia), servizi dell'agente e modalita' show. Dice anche se si e' 'in scena'. Sola lettura.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "gaia_project",
            "description": "Progetti della Plancia (sola lettura). Senza action: list. action=list: elenco e progetto aperto. action=summary id=...: le parti del progetto con dimensioni. action=get id=... path=/fixtures/0: una parte (JSON pointer). action=timelines id=...: le cue di ogni traccia (luci, chase, fx, teste, video, laser, audio) e il montaggio della Regia. Senza id: il progetto aperto nella Plancia.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "summary", "get", "timelines"] },
                    "id": { "type": "string", "description": "id del progetto (proj-...); vuoto = quello aperto" },
                    "path": { "type": "string", "description": "JSON pointer dentro il progetto, per action=get (es. /stage, /fixtures/3)" }
                },
                                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "gaia_regia",
            "description": "Montaggio della Regia di un progetto (plancia/data/regia/<id>.regia.json, sola lettura). Senza action: summary. action=summary: canali, clip in ordine di tempo, scene, audio. action=get path=/tl/tracks/0: una parte del set (JSON pointer). Senza id: il progetto aperto.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["summary", "get"] },
                    "id": { "type": "string" },
                    "path": { "type": "string" }
                },
                                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "gaia_engine",
            "description": "Stato grezzo di un motore (sola lettura: si ascolta il suo WebSocket, non si manda niente). target=audio (gaia-audio, mixer e orologio dello show) o video (gaia-video: canali, mix, scene, tl, vtl). path: JSON pointer per restringere (es. /vtl, /clock).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": { "type": "string", "enum": ["audio", "video"] },
                    "path": { "type": "string" }
                },
                "required": ["target"],
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "gaia_docs",
            "description": "Documentazione del progetto Gaia (cartella docs). Senza action: list (o read se c'e' name). action=list: i documenti col titolo. action=read name=schema-comunicazione: un documento (from: da quale carattere, per quelli lunghi). Da leggere prima di tutto: schema-comunicazione (come si parlano i pezzi), da-fare-show, regia-standalone, show-nativo.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "read"] },
                    "name": { "type": "string" },
                    "from": { "type": "integer", "minimum": 0 }
                },
                                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        }
    ])
}

pub fn call(ctx: &Ctx, name: &str, a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().filter(|s| !s.is_empty());
    match name {
        "gaia_status" => Ok(status(ctx)),
        "gaia_project" => match s("action").unwrap_or(if s("path").is_some() { "get" } else { "list" }) {
            "list" => project_list(ctx),
            "summary" => Ok(summary(&project(ctx, s("id"))?)),
            "get" => {
                let p = project(ctx, s("id"))?;
                pointer(&p["layout"], s("path").unwrap_or(""))
            }
            "timelines" => {
                let p = project(ctx, s("id"))?;
                let id = p["id"].as_str().unwrap_or("").to_string();
                let mut t = timelines(&p["layout"]);
                if let Ok(set) = regia_set(ctx, &id) {
                    t["regia"] = regia_summary(&set)["clip"].clone();
                }
                Ok(json!({ "progetto": p["id"], "nome": p["nome"], "fonte": p["fonte"], "tracce": t }))
            }
            x => Err(format!("action sconosciuta: '{x}' (list, summary, get, timelines)")),
        },
        "gaia_regia" => {
            let id = match s("id") {
                Some(i) => i.to_string(),
                None => current_id(ctx).ok_or("nessun progetto aperto nella Plancia: passa id")?,
            };
            let set = regia_set(ctx, &id)?;
            match s("action").unwrap_or(if s("path").is_some() { "get" } else { "summary" }) {
                "summary" => Ok(json!({ "progetto": id, "montaggio": regia_summary(&set) })),
                "get" => pointer(&set, s("path").unwrap_or("")),
                x => Err(format!("action sconosciuta: '{x}' (summary, get)")),
            }
        }
        "gaia_engine" => {
            let url = match s("target") {
                Some("audio") => &ctx.audio_ws,
                Some("video") => &ctx.video_ws,
                _ => return Err("target: audio o video".into()),
            };
            let st = engine_state(ctx, url).ok_or_else(|| format!("motore non raggiungibile su {url}"))?;
            pointer(&st, s("path").unwrap_or(""))
        }
        "gaia_docs" => match s("action").unwrap_or(if s("name").is_some() { "read" } else { "list" }) {
            "list" => docs_list(ctx),
            "read" => docs_read(ctx, s("name").ok_or("name: il documento (es. schema-comunicazione)")?, a["from"].as_u64().unwrap_or(0) as usize),
            x => Err(format!("action sconosciuta: '{x}' (list, read)")),
        },
        _ => Err(format!("tool sconosciuto: {name}")),
    }
}

/// risultato -> testo per l'agente (troncato con un avviso)
pub fn render(v: &Value) -> String {
    let t = match v {
        Value::String(s) => s.clone(),
        _ => serde_json::to_string_pretty(v).unwrap_or_default(),
    };
    if t.len() <= MAX_TEXT {
        return t;
    }
    let mut cut = MAX_TEXT;
    while !t.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}\n\n[troncato: {} caratteri su {}. Restringi con path (JSON pointer) o from]", &t[..cut], cut, t.len())
}

fn read_json(p: &Path) -> Result<Value, String> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_slice(&b).map_err(|e| format!("{}: JSON non valido: {e}", p.display()))
}

/// state.json del bridge: {revision, projectFiles, state: {layout, projects, projectData}}
fn state(ctx: &Ctx) -> Result<Value, String> {
    let v = read_json(&ctx.data().join("state.json"))?;
    Ok(if v["state"].is_object() { v["state"].clone() } else { v })
}

fn current_id(ctx: &Ctx) -> Option<String> {
    state(ctx).ok()?["layout"]["_projectId"].as_str().map(String::from)
}

fn safe_id(id: &str) -> Result<&str, String> {
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        Ok(id)
    } else {
        Err(format!("id non valido: '{id}'"))
    }
}

fn project_list(ctx: &Ctx) -> Result<Value, String> {
    let st = state(ctx)?;
    let cur = st["layout"]["_projectId"].as_str().unwrap_or("");
    let regia = ctx.data().join("regia");
    let list: Vec<Value> = st["projects"].as_array().into_iter().flatten().map(|p| {
        let id = p["id"].as_str().unwrap_or("");
        json!({
            "id": id,
            "nome": p["name"],
            "aggiornato": p["updated"].as_f64().map(ms_to_text),
            "aperto": id == cur,
            "montaggio_regia": regia.join(format!("{id}.regia.json")).is_file(),
        })
    }).collect();
    Ok(json!({ "aperto": (!cur.is_empty()).then_some(cur), "progetti": list }))
}

/// {id, nome, fonte, layout}: il progetto aperto si legge dal layout corrente del bridge (cio' che
/// e' nella Plancia adesso), gli altri dal loro file in data/projects
fn project(ctx: &Ctx, id: Option<&str>) -> Result<Value, String> {
    let st = state(ctx)?;
    let cur = st["layout"]["_projectId"].as_str().unwrap_or("").to_string();
    let id = match id {
        Some(i) => safe_id(i)?.to_string(),
        None if !cur.is_empty() => cur.clone(),
        None => return Err("nessun progetto aperto nella Plancia: passa id (gaia_project action=list)".into()),
    };
    let name = st["projects"].as_array().into_iter().flatten().find(|p| p["id"] == id.as_str()).map(|p| p["name"].clone()).unwrap_or(Value::Null);
    if id == cur && st["layout"].is_object() {
        return Ok(json!({ "id": id, "nome": name, "fonte": "layout aperto nella Plancia (state.json)", "layout": st["layout"] }));
    }
    let f = ctx.data().join("projects").join(format!("{id}.json"));
    if f.is_file() {
        let v = read_json(&f)?;
        let l = if v["layout"].is_object() { v["layout"].clone() } else { v };
        return Ok(json!({ "id": id, "nome": name, "fonte": format!("data/projects/{id}.json (salvato)"), "layout": l }));
    }
    if let Some(l) = st["projectData"].get(&id).filter(|l| l.is_object()) {
        return Ok(json!({ "id": id, "nome": name, "fonte": "state.json projectData", "layout": l }));
    }
    Err(format!("progetto {id} non trovato"))
}

fn size(v: &Value) -> Value {
    match v {
        Value::Array(a) => json!(format!("{} elementi", a.len())),
        Value::Object(o) if o.get("cues").is_some_and(|c| c.is_array()) => json!(format!("{} cue", o.get("cues").and_then(|c| c.as_array()).map_or(0, |c| c.len()))),
        Value::Object(o) => json!(format!("{} chiavi", o.len())),
        Value::String(s) if s.len() > 60 => json!(format!("testo, {} caratteri", s.len())),
        x => x.clone(),
    }
}

fn summary(p: &Value) -> Value {
    let l = &p["layout"];
    let parts: Map<String, Value> = l.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), size(v))).collect();
    json!({
        "id": p["id"], "nome": p["nome"], "fonte": p["fonte"],
        "parti": parts,
        "suggerimento": "gaia_project action=get path=/<parte> per leggerne una, action=timelines per le cue",
    })
}

/// le tracce *Timeline del layout: cue compatte (tempo, etichetta e i campi corti)
fn timelines(l: &Value) -> Value {
    let mut out = Map::new();
    for (k, v) in l.as_object().into_iter().flatten() {
        let Some(cues) = v["cues"].as_array().filter(|_| k.ends_with("Timeline") || k.ends_with("timeline")) else { continue };
        let list: Vec<Value> = cues.iter().map(|c| {
            let mut m = Map::new();
            for (ck, cv) in c.as_object().into_iter().flatten() {
                if serde_json::to_string(cv).map_or(false, |s| s.len() <= 80) {
                    m.insert(ck.clone(), cv.clone());
                }
            }
            Value::Object(m)
        }).collect();
        let mut t = json!({ "cue": list });
        for f in ["active", "engine", "bpm"] {
            if !v[f].is_null() {
                t[f] = v[f].clone();
            }
        }
        out.insert(k.clone(), t);
    }
    Value::Object(out)
}

fn regia_set(ctx: &Ctx, id: &str) -> Result<Value, String> {
    let f = ctx.data().join("regia").join(format!("{}.regia.json", safe_id(id)?));
    if !f.is_file() {
        return Err(format!("nessun montaggio della Regia per {id} (si crea dalla Regia o con CONVERTI nella Plancia)"));
    }
    let v = read_json(&f)?;
    Ok(if v["set"].is_object() { v["set"].clone() } else { v })
}

fn regia_summary(set: &Value) -> Value {
    let ch: Vec<Value> = set["ch"].as_array().into_iter().flatten().enumerate().map(|(i, c)| {
        json!({
            "ch": i + 1,
            "sorgente": c["file"].as_str().filter(|f| !f.is_empty()).or(c["src"].as_str()),
            "bin": c["bin"].as_array().map_or(0, |b| b.len()),
        })
    }).collect();
    let clip: Vec<Value> = gaia_link::regia::blocks(set).into_iter()
        .map(|(a, b, l)| json!({ "da": round2(a), "a": round2(b), "clip": l }))
        .collect();
    let tracks = set["tl"]["tracks"].as_array();
    let audio = tracks.into_iter().flatten().filter(|t| t["type"] == "audio").map(|t| t["items"].as_array().map_or(0, |i| i.len())).sum::<usize>();
    let scenes = set["scenes"].as_array().map_or(0, |s| s.iter().filter(|x| !x.is_null()).count());
    json!({
        "nome": set["name"],
        "canali": ch,
        "clip": clip,
        "clip_audio": audio,
        "tracce": tracks.map_or(0, |t| t.len()),
        "scene": scenes,
        "durata": clip.last().map(|c| c["a"].clone()),
    })
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn pointer(v: &Value, path: &str) -> Result<Value, String> {
    if path.is_empty() || path == "/" {
        return Ok(v.clone());
    }
    let p = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    v.pointer(&p).cloned().ok_or_else(|| {
        let keys: Vec<String> = match v.pointer(p.rsplit_once('/').map(|(a, _)| a).unwrap_or("")) {
            Some(Value::Object(o)) => o.keys().take(60).cloned().collect(),
            Some(Value::Array(a)) => vec![format!("0..{}", a.len().saturating_sub(1))],
            _ => vec![],
        };
        format!("niente in {p}. Chiavi possibili al livello sopra: {}", keys.join(", "))
    })
}

fn ms_to_text(ms: f64) -> String {
    // data UTC compatta senza dipendenze: giorni dal 1970 -> data civile
    let secs = (ms / 1000.0) as i64;
    let (d, s) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = d + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!("{year}-{month:02}-{day:02} {:02}:{:02} UTC", s / 3600, s % 3600 / 60)
}

/// primo messaggio di stato (oggetto JSON) di un motore; non si manda niente
fn engine_state(ctx: &Ctx, url: &str) -> Option<Value> {
    if !ctx.net {
        return None;
    }
    let mut ws = gaia_link::link::ws_connect(url)?;
    let end = Instant::now() + Duration::from_secs(3);
    let mut found = None;
    while Instant::now() < end {
        match ws.read() {
            Ok(tungstenite::Message::Text(t)) => {
                if let Ok(v @ Value::Object(_)) = serde_json::from_str::<Value>(&t) {
                    if v.as_object().map_or(0, |o| o.len()) >= 3 {
                        found = Some(v);
                        break;
                    }
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let _ = ws.close(None);
    found
}

fn video_brief(v: &Value) -> Value {
    json!({
        "orologio": v["clock"],
        "regia_timeline": { "playing": v["vtl"]["playing"], "segue_lo_show": v["vtl"]["follow"], "offset": v["vtl"]["offset"], "t": v["vtl"]["t"] },
        "canali": v["ch"].as_array().map_or(0, |c| c.len()),
        "blackout": v["blackout"],
        "uptime_s": v["uptime"],
    })
}

fn audio_brief(v: &Value) -> Value {
    let mut m = Map::new();
    for k in ["clock", "transport", "bpm", "uptime", "device", "out", "sr"] {
        if !v[k].is_null() {
            m.insert(k.to_string(), v[k].clone());
        }
    }
    m.insert("chiavi".into(), json!(v.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>())));
    Value::Object(m)
}

/// stato dei dispositivi dell'agente: gaia/device/+/status per qualche istante
fn agent_status(ctx: &Ctx) -> Value {
    if !ctx.net {
        return Value::Null;
    }
    let mut o = rumqttc::MqttOptions::new(format!("gaia-mcp-{}", std::process::id()), ctx.mqtt.0.clone(), ctx.mqtt.1);
    o.set_keep_alive(Duration::from_secs(10));
    o.set_clean_session(true);
    let (client, mut conn) = rumqttc::Client::new(o, 16);
    let mut devs = Map::new();
    let end = Instant::now() + Duration::from_millis(2500);
    let mut connected = false;
    while Instant::now() < end {
        match conn.recv_timeout(Duration::from_millis(300)) {
            Ok(Ok(rumqttc::Event::Incoming(rumqttc::Packet::ConnAck(_)))) => {
                connected = true;
                let _ = client.try_subscribe("gaia/device/+/status", rumqttc::QoS::AtMostOnce);
            }
            Ok(Ok(rumqttc::Event::Incoming(rumqttc::Packet::Publish(p)))) => {
                if let Ok(v) = serde_json::from_slice::<Value>(&p.payload) {
                    let id = v["device_id"].as_str().map(String::from).unwrap_or_else(|| p.topic.clone());
                    let active: Vec<&String> = v["services"].as_object().into_iter().flatten().filter(|(_, s)| s.as_str() == Some("active")).map(|(k, _)| k).collect();
                    devs.insert(id, json!({ "nome": v["name"], "ruolo": v["role"], "servizi_attivi": active }));
                }
                if !devs.is_empty() && Instant::now() + Duration::from_millis(1200) > end {
                    break;
                }
            }
            Ok(Err(_)) => break,
            _ => {}
        }
    }
    let _ = client.disconnect();
    if !connected {
        return json!({ "errore": format!("broker MQTT non raggiungibile su {}:{}", ctx.mqtt.0, ctx.mqtt.1) });
    }
    Value::Object(devs)
}

/// modalita' show dell'agente di questa macchina (ops/agent/agent_config.json)
fn liveshow(ctx: &Ctx) -> Value {
    read_json(&ctx.root.join("ops").join("agent").join("agent_config.json")).map(|c| c["liveshow"].clone()).unwrap_or(Value::Null)
}

fn status(ctx: &Ctx) -> Value {
    let show = if ctx.net { gaia_link::link::bridge_json(&ctx.bridge, "/api/show/run", None, 3) } else { None };
    let bridge = match &show {
        Some(r) => json!({ "raggiungibile": true, "show_caricato": r["name"] }),
        None => json!({ "raggiungibile": false, "indirizzo": ctx.bridge }),
    };
    let video = engine_state(ctx, &ctx.video_ws).map(|v| video_brief(&v)).unwrap_or_else(|| json!({ "acceso": false, "url": ctx.video_ws }));
    let audio = engine_state(ctx, &ctx.audio_ws).map(|v| audio_brief(&v)).unwrap_or_else(|| json!({ "acceso": false, "url": ctx.audio_ws }));
    let ls = liveshow(ctx);
    let loaded = show.as_ref().map_or(false, |r| r["name"].is_string());
    let in_scena = loaded || ls["on"] == true;
    json!({
        "in_scena": in_scena,
        "nota": if in_scena { "show caricato o modalita' show accesa: solo lettura, non proporre modifiche" } else { "nessuno show in corso" },
        "bridge": bridge,
        "progetto_aperto": current_id(ctx),
        "motore_video": video,
        "motore_audio": audio,
        "modalita_show": ls,
        "agenti": agent_status(ctx),
        "radice": ctx.root.display().to_string(),
    })
}

fn docs_list(ctx: &Ctx) -> Result<Value, String> {
    let dir = ctx.root.join("docs");
    let mut v: Vec<Value> = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "md" {
                return None;
            }
            let name = p.file_stem()?.to_string_lossy().to_string();
            let title = std::fs::read_to_string(&p).ok()?.lines().find(|l| l.starts_with('#')).map(|l| l.trim_start_matches('#').trim().to_string());
            Some(json!({ "name": name, "titolo": title }))
        })
        .collect();
    v.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(json!(v))
}

fn docs_read(ctx: &Ctx, name: &str, from: usize) -> Result<Value, String> {
    let name = name.trim_end_matches(".md");
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(format!("nome non valido: '{name}' (gaia_docs action=list per l'elenco)"));
    }
    let p = ctx.root.join("docs").join(format!("{name}.md"));
    let t = std::fs::read_to_string(&p).map_err(|_| format!("documento '{name}' non trovato (gaia_docs action=list)"))?;
    let mut a = from.min(t.len());
    while !t.is_char_boundary(a) {
        a += 1;
    }
    let mut b = (a + MAX_TEXT - 200).min(t.len());
    while !t.is_char_boundary(b) {
        b -= 1;
    }
    let mut s = t[a..b].to_string();
    if b < t.len() {
        s.push_str(&format!("\n\n[continua: gaia_docs action=read name={name} from={b}; totale {} caratteri]", t.len()));
    }
    Ok(Value::String(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig() -> PathBuf {
        let root = std::env::temp_dir().join(format!("gaia-mcp-test-{}", std::process::id()));
        let data = root.join("plancia").join("data");
        std::fs::create_dir_all(data.join("projects")).unwrap();
        std::fs::create_dir_all(data.join("regia")).unwrap();
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(data.join("state.json"), json!({
            "revision": 3, "projectFiles": true,
            "state": {
                "layout": { "_projectId": "proj-a", "_projectName": "A", "stage": { "width": 8 }, "fixtures": [{"id": "f1"}, {"id": "f2"}],
                            "videoTimeline": { "active": false, "cues": [{ "time": 0, "label": "Uno", "deck": "A", "big": "x".repeat(200) }] } },
                "projects": [{ "id": "proj-a", "name": "A", "updated": 1797254036489.0 }, { "id": "proj-b", "name": "B", "updated": 0 }],
                "projectData": {}
            }
        }).to_string()).unwrap();
        std::fs::write(data.join("projects").join("proj-b.json"), json!({ "_projectId": "proj-b", "stage": { "width": 12 } }).to_string()).unwrap();
        std::fs::write(data.join("regia").join("proj-a.regia.json"), json!({
            "name": "Prova", "ch": [{ "src": "plasma" }, { "file": "C:/v/clip.mp4", "bin": ["C:/v/clip.mp4"] }],
            "tl": { "tracks": [{ "type": "clip", "ch": 1, "items": [{ "t": 2.0, "d": 3.0, "src": "m:C:/v/clip.mp4" }] }, { "type": "audio", "items": [{ "t": 0 }] }] },
            "scenes": [null, { "n": 1 }]
        }).to_string()).unwrap();
        std::fs::write(root.join("docs").join("schema-comunicazione.md"), "# Schema\n\ntesto").unwrap();
        root
    }

    #[test]
    fn progetti_regia_docs() {
        let ctx = Ctx::test(rig());
        let l = call(&ctx, "gaia_project", &json!({ "action": "list" })).unwrap();
        assert_eq!(l["aperto"], "proj-a");
        assert_eq!(l["progetti"][0]["montaggio_regia"], true);
        assert_eq!(l["progetti"][0]["aggiornato"], "2026-12-14 13:13 UTC");
        assert_eq!(l["progetti"][1]["aperto"], false);

        let s = call(&ctx, "gaia_project", &json!({ "action": "summary" })).unwrap();
        assert_eq!(s["parti"]["fixtures"], "2 elementi");
        assert_eq!(s["parti"]["videoTimeline"], "1 cue");
        assert_eq!(s["parti"]["stage"], "1 chiavi");

        let b = call(&ctx, "gaia_project", &json!({ "action": "get", "id": "proj-b", "path": "/stage/width" })).unwrap();
        assert_eq!(b, 12);
        assert!(call(&ctx, "gaia_project", &json!({ "action": "get", "id": "../x" })).is_err());
        let miss = call(&ctx, "gaia_project", &json!({ "action": "get", "path": "/nope" })).unwrap_err();
        assert!(miss.contains("fixtures"), "{miss}");

        let t = call(&ctx, "gaia_project", &json!({ "action": "timelines" })).unwrap();
        let cue = &t["tracce"]["videoTimeline"]["cue"][0];
        assert_eq!(cue["label"], "Uno");
        assert!(cue["big"].is_null(), "i campi lunghi restano fuori");
        assert_eq!(t["tracce"]["regia"][0]["clip"], "CH2 · clip.mp4");

        let r = call(&ctx, "gaia_regia", &json!({ "action": "summary" })).unwrap();
        assert_eq!(r["montaggio"]["canali"][1]["sorgente"], "C:/v/clip.mp4");
        assert_eq!(r["montaggio"]["clip_audio"], 1);
        assert_eq!(r["montaggio"]["scene"], 1);
        assert_eq!(r["montaggio"]["durata"], 5.0);
        assert!(call(&ctx, "gaia_regia", &json!({ "action": "summary", "id": "proj-b" })).unwrap_err().contains("CONVERTI"));

        let d = call(&ctx, "gaia_docs", &json!({ "action": "list" })).unwrap();
        assert_eq!(d[0]["titolo"], "Schema");
        assert_eq!(call(&ctx, "gaia_docs", &json!({ "action": "read", "name": "schema-comunicazione" })).unwrap(), "# Schema\n\ntesto");
        assert!(call(&ctx, "gaia_docs", &json!({ "action": "read", "name": "../README" })).is_err());

        // senza action: quella ovvia
        assert_eq!(call(&ctx, "gaia_project", &json!({})).unwrap()["aperto"], "proj-a");
        assert_eq!(call(&ctx, "gaia_project", &json!({ "path": "/stage/width" })).unwrap(), 8);
        assert_eq!(call(&ctx, "gaia_regia", &json!({})).unwrap()["montaggio"]["scene"], 1);
        assert_eq!(call(&ctx, "gaia_docs", &json!({ "name": "schema-comunicazione" })).unwrap(), "# Schema\n\ntesto");

        let st = call(&ctx, "gaia_status", &json!({})).unwrap();
        assert_eq!(st["in_scena"], false);
        assert_eq!(st["progetto_aperto"], "proj-a");
        let _ = std::fs::remove_dir_all(&ctx.root);
    }

    #[test]
    fn troncamento() {
        let big = Value::String("é".repeat(MAX_TEXT));
        let r = render(&big);
        assert!(r.contains("[troncato"));
    }
}
