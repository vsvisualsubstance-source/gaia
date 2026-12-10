//! Sorgenti da scegliere per un canale del mixer: dal vivo (stato del motore), cartella video e
//! dischi (bridge della Plancia). Stato, richieste al bridge e l'elenco nel pannello di scelta.

use crate::{AppWindow, Mix, PickItem, bridge, common};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::time::Instant;

thread_local! {
    static SRC: RefCell<Sources> = RefCell::new(Sources::default());
}

/// lo stato delle sorgenti, in prestito
pub fn with<R>(f: impl FnOnce(&mut Sources) -> R) -> R {
    SRC.with(|s| f(&mut s.borrow_mut()))
}

/// webcam e NDI dallo stato del motore; true se sono cambiate
pub fn adopt(v: &Value) -> bool {
    with(|s| {
        let cams: Vec<String> = v["sources"]["cams"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let ndi: Vec<String> = v["sources"]["ndi"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default();
        let changed = cams != s.cams || ndi != s.ndi;
        s.cams = cams;
        s.ndi = ndi;
        changed
    })
}

/// sorgenti da scegliere: dal vivo (stato del motore) e cartella video (bridge della Plancia)
#[derive(Default)]
pub struct Sources {
    pub cams: Vec<String>,
    pub ndi: Vec<String>,
    pub files: Vec<(String, String, String)>, // rel, tipo, cartella (per i dischi esterni il nome dato)
    pub dir: String,
    /// cartelle in piu' della libreria (dischi esterni): percorso, nome, collegata, quanti file
    pub roots: Vec<(String, String, bool, u64)>,
    /// sfoglia dischi (3/12): cartella aperta ("" = i dischi), quella sopra, cartelle e file, errore
    pub browse_path: String,
    pub browse_parent: Option<String>,
    pub browse_dirs: Vec<(String, String)>,
    pub browse_files: Vec<(String, String, String)>,
    pub browse_err: String,
    pub files_err: String,
    pub loaded: Option<Instant>,
    pub filter: String,
}

/// elenco delle sorgenti per la scelta di un canale
pub fn pick_refresh(ui: &AppWindow) {
    let g = ui.global::<Mix>();
    let ch = g.get_pick_ch();
    let cur = crate::mixer_ui::with(|m| m.chans.get(ch.max(0) as usize).map(|c| c.src.clone()).unwrap_or_default());
    g.set_pick_cur(cur.into());
    let item = |k: &str, l: &str, n: &str| PickItem { key: k.into(), label: l.into(), note: n.into() };
    let mut gens: Vec<PickItem> = vec![item("text", "Testo", "scritte disegnate dal motore")];
    gens.extend(crate::mixer::GENS.iter().map(|(k, l)| item(k, l, "")));
    g.set_gens(ModelRc::new(VecModel::from(gens)));
    SRC.with(|s| {
        let s = s.borrow();
        let mut live: Vec<PickItem> = s.cams.iter().map(|c| item(&format!("cam:{c}"), &format!("Webcam {c}"), "")).collect();
        live.extend(s.ndi.iter().map(|n| item(&format!("ndi:{n}"), &format!("NDI {n}"), "")));
        live.push(item("live:test", "Prova dal vivo", "cartello del motore"));
        g.set_live(ModelRc::new(VecModel::from(live)));
        let q = s.filter.to_lowercase();
        let all: Vec<&(String, String, String)> = s.files.iter().filter(|f| q.is_empty() || f.0.to_lowercase().contains(&q) || f.2.to_lowercase().contains(&q)).collect();
        let files: Vec<PickItem> = all
            .iter()
            .take(400)
            .map(|(rel, ty, folder)| {
                let name = rel.rsplit_once('/').map(|x| x.1).unwrap_or(rel);
                item(&format!("m:{rel}"), name, &format!("{}{}", if ty == "image" { "immagine" } else { "video" }, if folder.is_empty() { String::new() } else { format!(" · {folder}") }))
            })
            .collect();
        // sfoglia dischi: cartelle (tocco = entra) e video (tocco = nel canale)
        let mut br: Vec<PickItem> = s.browse_dirs.iter().map(|(n, p)| item(&format!("dir:{p}"), &format!("› {n}"), if s.browse_path.is_empty() { "disco" } else { "cartella" })).collect();
        br.extend(s.browse_files.iter().map(|(n, p, ty)| item(&format!("m:{p}"), n, if ty == "image" { "immagine" } else { "video" })));
        g.set_browse_items(ModelRc::new(VecModel::from(br)));
        g.set_browse_path(if s.browse_path.is_empty() { "Dischi".into() } else { s.browse_path.clone().into() });
        g.set_browse_can_up(s.browse_parent.is_some());
        g.set_browse_note(
            if !s.browse_err.is_empty() {
                s.browse_err.clone()
            } else if s.browse_path.is_empty() {
                "Tocca un disco per aprirlo".into()
            } else {
                format!("{} cartelle · {} video e immagini · tocca un video per metterlo nel canale", s.browse_dirs.len(), s.browse_files.len())
            }
            .into(),
        );
        let in_lib = !s.browse_path.is_empty() && (s.roots.iter().any(|r| s.browse_path.to_lowercase().starts_with(&r.0.replace('\\', "/").to_lowercase())) || s.browse_path.to_lowercase().starts_with(&s.dir.replace('\\', "/").to_lowercase()));
        g.set_browse_in_lib(in_lib);
        let note = if !s.files_err.is_empty() {
            s.files_err.clone()
        } else if s.loaded.is_none() {
            "Leggo la cartella video dalla Plancia...".into()
        } else if s.files.is_empty() {
            format!("Cartella vuota: copia video (mp4, webm) e immagini in {}", s.dir)
        } else {
            let off = s.roots.iter().filter(|r| !r.2).map(|r| r.1.clone()).collect::<Vec<_>>();
            let extra = if s.roots.is_empty() {
                String::new()
            } else {
                format!(" · {} cartelle in più{}", s.roots.len(), if off.is_empty() { String::new() } else { format!(" (staccate: {})", off.join(", ")) })
            };
            format!("{} · {} file{}{}", s.dir, all.len(), if all.len() > 400 { " (i primi 400: cerca per restringere)" } else { "" }, extra)
        };
        g.set_files_note(note.into());
        g.set_files(ModelRc::new(VecModel::from(files)));
    });
}

/// cartella video dal bridge della Plancia (stessa lista della Regia web: /api/video/library)
pub fn fetch_files(host: String, ui: slint::Weak<AppWindow>) {
    std::thread::spawn(move || {
        let r = bridge::http_get(&host, "/api/video/library");
        let _ = ui.upgrade_in_event_loop(move |ui| {
            SRC.with(|s| {
                let mut s = s.borrow_mut();
                s.loaded = Some(Instant::now());
                match r {
                    Some(v) if v["ok"].as_bool() == Some(true) => {
                        s.files = v["files"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|f| Some((f["rel"].as_str()?.to_string(), f["type"].as_str().unwrap_or("video").to_string(), f["folder"].as_str().unwrap_or("").to_string())))
                                    .collect()
                            })
                            .unwrap_or_default();
                        s.roots = v["roots"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|r| {
                                        Some((r["path"].as_str()?.to_string(), r["name"].as_str().unwrap_or("").to_string(), r["online"].as_bool().unwrap_or(false), r["count"].as_u64().unwrap_or(0)))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        s.dir = v["dir"].as_str().unwrap_or("").into();
                        s.files_err.clear();
                    }
                    Some(v) => s.files_err = format!("Cartella video: {}", v["error"].as_str().unwrap_or("errore")),
                    None => s.files_err = format!("Plancia non raggiungibile ({host}): la cartella video non si può elencare. Generatori e sorgenti dal vivo funzionano lo stesso."),
                }
            });
            pick_refresh(&ui);
        });
    });
}

/// cartella di un disco dal bridge (/api/fs/browse): "" = i dischi
pub fn fetch_browse(host: String, path: String, ui: slint::Weak<AppWindow>) {
    std::thread::spawn(move || {
        let enc: String = path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/:".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        let r = bridge::http_get(&host, &format!("/api/fs/browse?path={enc}"));
        let _ = ui.upgrade_in_event_loop(move |ui| {
            SRC.with(|s| {
                let mut s = s.borrow_mut();
                match r {
                    Some(v) if v["ok"].as_bool() == Some(true) => {
                        s.browse_path = v["path"].as_str().unwrap_or("").into();
                        s.browse_parent = v["parent"].as_str().map(String::from);
                        let pair = |x: &Value| Some((x["name"].as_str()?.to_string(), x["path"].as_str()?.to_string()));
                        s.browse_dirs = v["dirs"].as_array().map(|a| a.iter().filter_map(pair).collect()).unwrap_or_default();
                        s.browse_files = v["files"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|x| Some((x["name"].as_str()?.to_string(), x["path"].as_str()?.to_string(), x["type"].as_str().unwrap_or("video").to_string()))).collect())
                            .unwrap_or_default();
                        s.browse_err.clear();
                    }
                    Some(v) => s.browse_err = format!("{}: {}", v["path"].as_str().unwrap_or(""), v["error"].as_str().unwrap_or("errore")),
                    None => s.browse_err = format!("Plancia non raggiungibile ({host}): non si possono sfogliare i dischi"),
                }
            });
            pick_refresh(&ui);
        });
    });
}

/// aggiunge la cartella aperta alle cartelle in piu' della libreria (le stesse della Regia web)
pub fn add_root(host: String, ui: slint::Weak<AppWindow>) {
    let (path, mut roots) = SRC.with(|s| {
        let s = s.borrow();
        (s.browse_path.clone(), s.roots.iter().map(|r| json!({ "path": r.0, "name": r.1 })).collect::<Vec<_>>())
    });
    if path.is_empty() {
        return;
    }
    let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or(&path).to_string();
    roots.push(json!({ "path": path, "name": name }));
    std::thread::spawn(move || {
        let r = bridge::http_req(&host, "POST", "/api/video/roots", Some(&json!({ "roots": roots }).to_string()));
        let host2 = host.clone();
        let _ = ui.upgrade_in_event_loop(move |ui| {
            match r {
                Some(v) if v["ok"].as_bool() == Some(true) => {
                    ui.set_info(format!("Cartella aggiunta alla libreria video: {name}").into());
                    fetch_files(host2, ui.as_weak());
                }
                Some(v) => common::err(&ui, format!("Cartella non aggiunta: {}", v["error"].as_str().unwrap_or("errore"))),
                None => common::err(&ui, "Plancia non raggiungibile: cartella non aggiunta".into()),
            }
        });
    });
}
