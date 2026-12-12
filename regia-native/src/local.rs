//! Regia Standalone (docs/regia-standalone.md): le richieste che la Regia fa al bridge della Plancia
//! (libreria video, sfoglia dischi, cartelle in piu') qui hanno risposta dal disco, con lo stesso JSON.
//! `bridge::http_req` passa da qui quando l'host e' `local`.
//!
//! - `GET /api/video/library`: i file delle cartelle della libreria (impostazioni dell'utente,
//!   `%LOCALAPPDATA%\RegiaStandalone\libreria.json`), `rel` = percorso assoluto (il motore apre `m:E:/...`);
//! - `GET /api/fs/browse?path=`: "" = i dischi, altrimenti cartelle e video/immagini della cartella;
//! - `POST /api/video/roots`: salva le cartelle della libreria.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const HOST: &str = "local";

const VIDEO: &[&str] = &["mp4", "m4v", "mov", "qt", "webm", "mkv", "mxf", "avi"];
const IMAGE: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"];
/// file al massimo nella libreria (come la Plancia: la scelta ne mostra 400, con la ricerca)
const MAX_FILES: usize = 20000;

/// cartella dei dati dell'utente: set, libreria, modello e log del motore
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let mut d = base.join("RegiaStandalone");
    // player bloccato: i suoi dati a parte (player.rs)
    if let Some(id) = crate::player::data_sub() {
        d = d.join("player").join(id);
    } else if crate::set::project_mode() {
        // modalita' progetto: layout, bin e scaletta a parte da quelli della Standalone
        d = d.join("progetto");
    }
    let _ = std::fs::create_dir_all(&d);
    d
}

fn kind(p: &Path) -> Option<&'static str> {
    let e = p.extension()?.to_str()?.to_lowercase();
    if VIDEO.contains(&e.as_str()) {
        Some("video")
    } else if IMAGE.contains(&e.as_str()) {
        Some("image")
    } else {
        None
    }
}

/// percorso con le barre "/" (come la Plancia e il motore)
fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn roots_file() -> PathBuf {
    // la libreria e' la stessa della Standalone anche in modalita' progetto
    let d = if crate::set::project_mode() { data_dir().parent().map(|p| p.to_path_buf()).unwrap_or_else(data_dir) } else { data_dir() };
    d.join("libreria.json")
}

fn load_roots() -> Vec<(String, String)> {
    let v: Value = std::fs::read(roots_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    v["roots"]
        .as_array()
        .map(|a| a.iter().filter_map(|r| Some((r["path"].as_str()?.to_string(), r["name"].as_str().unwrap_or("").to_string()))).collect())
        .unwrap_or_default()
}

fn scan(dir: &Path, depth: u32, out: &mut Vec<(String, &'static str)>) {
    if depth > 8 || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut ents: Vec<_> = rd.flatten().collect();
    ents.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    for e in ents {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('$') {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => scan(&p, depth + 1, out),
            Ok(_) => {
                if let Some(k) = kind(&p) {
                    out.push((slash(&p), k));
                }
            }
            Err(_) => {}
        }
        if out.len() >= MAX_FILES {
            return;
        }
    }
}

fn library() -> Value {
    let roots = load_roots();
    let mut files = Vec::new();
    let mut rj = Vec::new();
    for (path, name) in &roots {
        let p = Path::new(path);
        let online = p.is_dir();
        let mut found = Vec::new();
        if online {
            scan(p, 0, &mut found);
        }
        rj.push(json!({ "path": path, "name": name, "online": online, "count": found.len() }));
        files.extend(found.into_iter().map(|(rel, ty)| json!({ "rel": rel, "type": ty, "folder": name })));
    }
    let dir = if roots.is_empty() { "nessuna cartella: aggiungine una da Sfoglia dischi".to_string() } else { format!("{} cartelle", roots.len()) };
    json!({ "ok": true, "dir": dir, "files": files, "roots": rj })
}

fn drives() -> Vec<Value> {
    (b'A'..=b'Z')
        .map(|c| format!("{}:/", c as char))
        .filter(|d| Path::new(d).is_dir())
        .map(|d| json!({ "name": d.trim_end_matches('/'), "path": d }))
        .collect()
}

fn browse(path: &str) -> Value {
    if path.is_empty() {
        return json!({ "ok": true, "path": "", "parent": null, "dirs": drives(), "files": [] });
    }
    let p = Path::new(path);
    let rd = match std::fs::read_dir(p) {
        Ok(r) => r,
        Err(e) => return json!({ "ok": false, "path": path, "error": e.to_string() }),
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    let mut ents: Vec<_> = rd.flatten().collect();
    ents.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    for e in ents {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('$') {
            continue;
        }
        let ep = e.path();
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            dirs.push(json!({ "name": name, "path": slash(&ep) }));
        } else if let Some(k) = kind(&ep) {
            files.push(json!({ "name": name, "path": slash(&ep), "type": k }));
        }
    }
    // la cartella sopra; la radice di un disco torna all'elenco dei dischi
    let parent = p.parent().map(slash).unwrap_or_default();
    json!({ "ok": true, "path": slash(p), "parent": parent, "dirs": dirs, "files": files })
}

fn query(path: &str, key: &str) -> String {
    let q = path.split_once('?').map(|x| x.1).unwrap_or("");
    for kv in q.split('&') {
        if let Some(v) = kv.strip_prefix(&format!("{key}=")) {
            let b = v.as_bytes();
            let mut out = Vec::new();
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'%' && i + 2 < b.len() {
                    if let Ok(x) = u8::from_str_radix(&v[i + 1..i + 3], 16) {
                        out.push(x);
                        i += 3;
                        continue;
                    }
                }
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
            return String::from_utf8_lossy(&out).into_owned();
        }
    }
    String::new()
}

pub fn handle(method: &str, path: &str, body: Option<&str>) -> Option<Value> {
    let route = path.split('?').next().unwrap_or("");
    match (method, route) {
        ("GET", "/api/video/library") => Some(library()),
        ("GET", "/api/fs/browse") => Some(browse(&query(path, "path"))),
        ("POST", "/api/video/roots") => {
            let v: Value = serde_json::from_str(body?).ok()?;
            let roots: Vec<Value> = v["roots"]
                .as_array()
                .map(|a| a.iter().filter(|r| r["path"].is_string()).map(|r| json!({ "path": r["path"], "name": r["name"] })).collect())
                .unwrap_or_default();
            match std::fs::write(roots_file(), json!({ "roots": roots }).to_string()) {
                Ok(_) => Some(json!({ "ok": true })),
                Err(e) => Some(json!({ "ok": false, "error": e.to_string() })),
            }
        }
        _ => Some(json!({ "ok": false, "error": "non disponibile nella Regia Standalone" })),
    }
}
