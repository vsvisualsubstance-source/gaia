//! Set della Regia Standalone (docs/regia-standalone.md): Nuovo, Apri, Salva, Salva con nome. File
//! `.json` nel **formato della Regia v8** (res, xf, master, trans, ch, scenes, outputs, audio, show,
//! tl, ui...): si aprono anche i set fatti nel browser, e quelli salvati qui si aprono nella v8.
//!
//! - Salva: si chiede il modello al motore (`model.get`), lo si traduce nei campi della v8 e si
//!   scrive. I campi che qui non si toccano ancora (scaletta, timeline) restano quelli del set
//!   aperto. In `gaia.engine` c'e' anche il modello del motore com'e'.
//! - Apri: i campi della v8 diventano comandi al motore (canali, mix, uscite, scene, audio).
//!   I file dei canali: nella v8 non c'e' il percorso (il browser non lo sa), qui sta in `file`.
//!   Le uscite di un set della v8 arrivano chiuse (monitor "nessuno"): si aprono dal pannello.
//! - Layout a pannelli (`ui`): layout.rs, si apre e si salva col set.
//! - Nuovo: come la v8, tiene uscite, mapping, risoluzione, audio e layout; il resto da capo.
//! - Modalita' progetto (`--progetto`, 12/12/2026): il set e' quello del progetto aperto nella
//!   Plancia (bridge `/api/show/regia-set`, file data/regia/<progetto>.regia.json). Si carica
//!   all'avvio, Salva lo riscrive li'; Apri… importa un file nel progetto, Salva con nome… ne fa
//!   una copia su file. Il motore e' quello dello show: uscite, risoluzione e ingresso audio del set
//!   non si applicano (sono della Regia di Gaia Show), e Nuovo non tocca la timeline della Plancia.

use crate::{AppWindow, common, engine};
use slint::ComponentHandle;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// qualcosa e' cambiato dopo l'ultimo salvataggio (lo segna engine::send)
pub static DIRTY: AtomicBool = AtomicBool::new(false);

/// dove va il salvataggio in attesa del modello
enum Target {
    File(PathBuf),
    Project,
}

#[derive(Default)]
struct SetState {
    path: Option<PathBuf>,
    /// modalita' progetto: id e nome del progetto della Plancia (None = si lavora su file)
    proj: Option<(String, String)>,
    /// 21/12: il progetto e' quello dello show caricato (nome dello show): Salva lo manda anche allo show
    show: Option<String>,
    /// il set aperto com'e': i campi non gestiti qui si riscrivono uguali
    base: Value,
    /// salvataggio in attesa del modello del motore
    pending: Option<Target>,
    saved_at: String,
    /// Crea player in attesa del modello: file, titolo, elenco dei file, loro percorsi
    player: Option<(PathBuf, String, Vec<Value>, Vec<PathBuf>)>,
}

thread_local! {
    static SET: RefCell<SetState> = RefCell::new(SetState::default());
    /// bridge della Plancia (modalita' progetto)
    static PLANCIA: RefCell<String> = RefCell::new(String::new());
}

static PROJECT_MODE: AtomicBool = AtomicBool::new(false);

pub fn set_project_mode(on: bool) {
    PROJECT_MODE.store(on, Ordering::Relaxed);
}

/// Regia in modalita' progetto (gaia-regia --progetto)
pub fn project_mode() -> bool {
    PROJECT_MODE.load(Ordering::Relaxed)
}

const IMAGE_EXT: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"];

fn settings_file() -> PathBuf {
    crate::local::data_dir().join("regia.json")
}

/// nome del set (dal file) per la barra in alto
fn set_name(p: &Option<PathBuf>) -> String {
    p.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Set senza nome".into())
}

fn shown_name(s: &SetState) -> String {
    match &s.proj {
        Some((_, n)) => match &s.show {
            Some(sh) => format!("Show caricato: {sh}"),
            None => format!("Progetto: {n}"),
        },
        None => set_name(&s.path),
    }
}

/// 23/12: testi di Salva, Salva con nome, Apri e la nota accanto, secondo dove va il set:
/// nel progetto della Plancia (che lo mostra nelle corsie REGIA), nello show caricato o su file
fn save_texts(s: &SetState, dirty: bool, project_mode: bool) -> (&'static str, &'static str, &'static str, String) {
    let saved = |what: &str| if s.saved_at.is_empty() { String::new() } else { format!("salvato alle {} {what}", s.saved_at).trim_end().to_string() };
    match (&s.proj, &s.show) {
        (Some(_), Some(_)) => ("Salva nello show", "Copia su file…", "Importa file…",
            if dirty { "● non salvato: lo show ha ancora la versione di prima".into() } else if s.saved_at.is_empty() { "uguale allo show".into() } else { saved("· lo show ha questa versione") }),
        (Some(_), None) => ("Salva nel progetto", "Copia su file…", "Importa file…",
            if dirty { "● non salvato: la Plancia vede ancora la versione di prima".into() } else if s.saved_at.is_empty() { "uguale a quello della Plancia".into() } else { saved("· la Plancia lo vede nelle corsie REGIA") }),
        (None, _) if project_mode => ("Salva su file", "Salva con nome…", "Apri…",
            if dirty { "● non salvato · senza progetto della Plancia: si lavora su file".into() } else { "senza progetto della Plancia: si lavora su file (la Plancia non lo vede)".into() }),
        (None, _) => ("Salva", "Salva con nome…", "Apri…",
            if dirty { "● modifiche non salvate".into() } else { saved("") }),
    }
}

pub fn refresh(ui: &AppWindow) {
    SET.with(|s| {
        let s = s.borrow();
        ui.set_set_name(shown_name(&s).into());
        let d = DIRTY.load(Ordering::Relaxed);
        let (save, save_as, open, note) = save_texts(&s, d, project_mode());
        ui.set_set_note(note.into());
        ui.set_save_text(save.into());
        ui.set_save_as_text(save_as.into());
        ui.set_open_text(open.into());
        ui.set_set_dirty(d);
    });
}

/// all'avvio: il set dell'ultima volta (solo il nome e i campi da tenere: lo stato vero lo ha il motore).
/// In modalita' progetto: il set del progetto aperto nella Plancia
pub fn init(ui: &AppWindow, plancia: &str) {
    if project_mode() {
        PLANCIA.with(|p| *p.borrow_mut() = plancia.to_string());
        DIRTY.store(false, Ordering::Relaxed);
        crate::layout::init(ui, &Value::Null);
        refresh(ui);
        common::info(ui, "Carico il set del progetto dalla Plancia…".into());
        let host = plancia.to_string();
        let w = ui.as_weak();
        std::thread::spawn(move || {
            let r = crate::bridge::http_get(&host, "/api/show/regia-set");
            let _ = w.upgrade_in_event_loop(move |ui| project_loaded(&ui, r, &host));
        });
        // 21/12: segue il progetto: con uno show caricato il suo montaggio, se no quello aperto nella Plancia
        let w = ui.as_weak();
        common::timer_start("follow-project", slint::TimerMode::Repeated, 5000, move || {
            if let Some(ui) = w.upgrade() {
                follow_tick(&ui);
            }
        });
        return;
    }
    let v: Value = std::fs::read(settings_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    if let Some(p) = v["set"].as_str().map(PathBuf::from).filter(|p| p.exists()) {
        let base = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        SET.with(|s| {
            let mut s = s.borrow_mut();
            s.path = Some(p);
            s.base = base;
        });
    }
    DIRTY.store(v["dirty"].as_bool().unwrap_or(false), Ordering::Relaxed);
    let set_ui = SET.with(|s| s.borrow().base["ui"].clone());
    crate::layout::init(ui, &set_ui);
    refresh(ui);
}

fn remember() {
    let p = SET.with(|s| s.borrow().path.clone());
    let v = json!({ "set": p.map(|p| p.to_string_lossy().to_string()), "dirty": DIRTY.load(Ordering::Relaxed) });
    let _ = std::fs::write(settings_file(), v.to_string());
}

fn dialog() -> rfd::FileDialog {
    let mut d = rfd::FileDialog::new().add_filter("Set di Regia", &["json"]).set_title("Set di Regia");
    if let Some(dir) = SET.with(|s| s.borrow().path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf()))) {
        d = d.set_directory(dir);
    }
    d
}

/// Salva (as_new = Salva con nome): chiede il modello al motore, il resto in on_model
pub fn save(ui: &AppWindow, as_new: bool) {
    if crate::player::locked() {
        return;
    }
    if !ui.get_connected() {
        common::err(ui, "Motore video non collegato: set non salvato".into());
        return;
    }
    let (cur, proj) = SET.with(|s| {
        let s = s.borrow();
        (s.path.clone(), s.proj.as_ref().map(|p| p.1.clone()))
    });
    let target = match (cur, proj) {
        (_, Some(_)) if !as_new => Target::Project,
        (Some(p), None) if !as_new => Target::File(p),
        (cur, proj) => {
            let name = format!("{}.json", proj.unwrap_or_else(|| set_name(&cur)));
            match dialog().set_file_name(name).save_file() {
                Some(p) => Target::File(p),
                None => return,
            }
        }
    };
    SET.with(|s| s.borrow_mut().pending = Some(target));
    engine::send(json!({ "cmd": "model.get" }));
}

/// modello arrivato dal motore: se c'e' un salvataggio in attesa, scrive il set
/// Crea player: il set arriva col modello del motore (on_model)
pub fn request_player(path: PathBuf, title: String, files: Vec<Value>, paths: Vec<PathBuf>) {
    SET.with(|s| s.borrow_mut().player = Some((path, title, files, paths)));
    engine::send(json!({ "cmd": "model.get" }));
}

/// il player: set intero (layout Teatro), titolo, file con l'impronta
fn write_player(ui: &AppWindow, m: &Value, path: PathBuf, title: String, files: Vec<Value>, paths: Vec<PathBuf>) {
    let base = SET.with(|s| s.borrow().base.clone());
    let mut set = to_v8(m, &base, &title);
    set["ui"] = json!({ "cur": "b:teatro", "mod": false, "saved": {} });
    set["setName"] = json!(title);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let id = format!("{}-{:x}", stamp(), nanos % 0xffffff);
    let cfg = json!({ "v": 1, "id": id, "title": title, "created": stamp(), "app": "regia-standalone", "files": files, "set": set });
    match std::fs::write(&path, serde_json::to_string(&cfg).unwrap_or_default()) {
        Ok(_) => crate::player::offer_copy(ui, &path, paths),
        Err(e) => common::err(ui, format!("Player non salvato ({}): {e}", path.display())),
    }
}

/// player bloccato, prima apertura: il suo set (senza i bin del regista: i file arrivano dalla
/// cartella dello spettacolo)
pub fn apply_player(ui: &AppWindow, v: &Value) {
    crate::undo::reset();
    apply(v, true);
    crate::bins::clear();
    crate::abin::clear();
    crate::vj::from_set(&Value::Null);
    crate::rec::from_set(&v["recCfg"]);
    crate::show::from_set(&v["show"]);
    crate::tl::from_set(&v["tl"], v["ch"].as_array().map(|a| a.len()).unwrap_or(4).clamp(1, 16));
    SET.with(|s| {
        let mut s = s.borrow_mut();
        s.path = None;
        s.base = v.clone();
    });
    DIRTY.store(false, Ordering::Relaxed);
    remember();
    refresh(ui);
}

pub fn on_model(ui: &AppWindow, m: &Value) {
    if let Some((path, title, files, paths)) = SET.with(|s| s.borrow_mut().player.take()) {
        write_player(ui, m, path, title, files, paths);
        return;
    }
    let Some(target) = SET.with(|s| s.borrow_mut().pending.take()) else {
        if crate::undo::wants_model() {
            crate::undo::on_model(ui, m);
        }
        return;
    };
    let (base, proj) = SET.with(|s| {
        let s = s.borrow();
        (s.base.clone(), s.proj.clone())
    });
    let path = match target {
        Target::Project => {
            let Some((id, name)) = proj else { return };
            save_project(ui, to_v8(m, &base, &name), id, name);
            return;
        }
        Target::File(p) => p,
    };
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let out = to_v8(m, &base, &name);
    if proj.is_some() {
        // modalita' progetto: Salva con nome fa solo una copia su file
        match std::fs::write(&path, serde_json::to_string_pretty(&out).unwrap_or_default()) {
            Ok(_) => common::info(ui, format!("Copia del set salvata: {}", path.display())),
            Err(e) => common::err(ui, format!("Copia non salvata ({}): {e}", path.display())),
        }
        return;
    }
    match std::fs::write(&path, serde_json::to_string_pretty(&out).unwrap_or_default()) {
        Ok(_) => {
            SET.with(|s| {
                let mut s = s.borrow_mut();
                s.path = Some(path.clone());
                s.base = out;
                s.saved_at = now_hm();
            });
            DIRTY.store(false, Ordering::Relaxed);
            remember();
            common::info(ui, format!("Set salvato: {}", path.display()));
        }
        Err(e) => {
            CLOSE_AFTER_SAVE.store(false, Ordering::Relaxed);
            common::err(ui, format!("Set non salvato ({}): {e}", path.display()));
        }
    }
    refresh(ui);
    if CLOSE_AFTER_SAVE.swap(false, Ordering::Relaxed) {
        let _ = slint::quit_event_loop();
    }
}

/// Salva in modalita' progetto: il set va al bridge (PUT /api/show/regia-set?id=)
fn save_project(ui: &AppWindow, out: Value, id: String, name: String) {
    SET.with(|s| s.borrow_mut().base = out.clone());
    // le modifiche fatte durante l'invio restano segnate; se l'invio fallisce si rimette il segno
    DIRTY.store(false, Ordering::Relaxed);
    refresh(ui);
    let host = PLANCIA.with(|p| p.borrow().clone());
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let body = json!({ "set": out }).to_string();
        let q: String = id.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        let r = crate::bridge::http_req(&host, "PUT", &format!("/api/show/regia-set?id={q}"), Some(&body));
        let _ = w.upgrade_in_event_loop(move |ui| {
            match r {
                Some(r) if r["ok"].as_bool() == Some(true) => {
                    SET.with(|s| s.borrow_mut().saved_at = now_hm());
                    common::info(&ui, match r["show"].as_str() {
                        Some(sh) => format!("Montaggio salvato e mandato allo show {sh}: l'app Show lo carica nel motore"),
                        None => format!("Set salvato nel progetto {name}"),
                    });
                    refresh(&ui);
                    if CLOSE_AFTER_SAVE.swap(false, Ordering::Relaxed) {
                        let _ = slint::quit_event_loop();
                    }
                }
                r => {
                    DIRTY.store(true, Ordering::Relaxed);
                    CLOSE_AFTER_SAVE.store(false, Ordering::Relaxed);
                    let why = r.and_then(|r| r["error"].as_str().map(String::from)).unwrap_or_else(|| format!("Plancia non raggiungibile ({host})"));
                    common::err(&ui, format!("Set non salvato nel progetto {name}: {why}"));
                    refresh(&ui);
                }
            }
        });
    });
}

fn now_hm() -> String {
    let (_, _, h, mi) = now_local();
    format!("{h:02}:{mi:02}")
}

/// AAAAMMGG_HHMMSS adesso (ora locale): nomi delle registrazioni
pub fn stamp() -> String {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct St { y: u16, mo: u16, dw: u16, d: u16, h: u16, mi: u16, s: u16, ms: u16 }
        unsafe extern "system" {
            fn GetLocalTime(t: *mut St);
        }
        let mut t = St::default();
        // SAFETY: struttura SYSTEMTIME scritta dal sistema
        unsafe { GetLocalTime(&mut t) };
        return format!("{:04}{:02}{:02}_{:02}{:02}{:02}", t.y, t.mo, t.d, t.h, t.mi, t.s);
    }
    #[allow(unreachable_code)]
    String::from("00000000_000000")
}

/// giorno, mese, ora, minuti adesso (ora locale, senza dipendenze: GetLocalTime su Windows)
pub fn now_local() -> (u16, u16, u16, u16) {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct St { y: u16, mo: u16, dw: u16, d: u16, h: u16, mi: u16, s: u16, ms: u16 }
        unsafe extern "system" {
            fn GetLocalTime(t: *mut St);
        }
        let mut t = St::default();
        // SAFETY: struttura SYSTEMTIME scritta dal sistema
        unsafe { GetLocalTime(&mut t) };
        return (t.d, t.mo, t.h, t.mi);
    }
    #[allow(unreachable_code)]
    (0, 0, 0, 0)
}


/// Apri: sceglie il file e lo manda al motore
pub fn open(ui: &AppWindow) {
    let Some(path) = dialog().pick_file() else { return };
    let v: Value = match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())) {
        // anche i set della Regia web v56, coi nomi nuovi dei Tessuti
        Ok(v) => gaia_link::regia::da_v56(&v),
        Err(e) => {
            common::err(ui, format!("Set non valido: {e}"));
            return;
        }
    };
    if !v.is_object() || !(v["ch"].is_array() || v["outputs"].is_array()) {
        common::err(ui, "Il file non è un set di Regia".into());
        return;
    }
    load(&v);
    if let Some(name) = SET.with(|s| s.borrow().proj.as_ref().map(|p| p.1.clone())) {
        // modalita' progetto: il file entra nel progetto, si scrive con Salva
        SET.with(|s| s.borrow_mut().base = v);
        DIRTY.store(true, Ordering::Relaxed);
        common::info(ui, format!("{} importato nel progetto {name} · Salva per scriverlo", set_name(&Some(path))));
        refresh(ui);
        return;
    }
    SET.with(|s| {
        let mut s = s.borrow_mut();
        s.path = Some(path.clone());
        s.base = v;
        s.saved_at.clear();
    });
    DIRTY.store(false, Ordering::Relaxed);
    remember();
    common::info(ui, format!("Set aperto: {}", set_name(&Some(path))));
    refresh(ui);
}

/// un set (aperto da file o dal progetto) va al motore e ai pannelli. Fuori dalla modalita'
/// progetto anche uscite, risoluzione e audio del set
fn load(v: &Value) {
    crate::undo::reset();
    apply(v, !project_mode());
    engine::send(gaia_link::regia::console_cmd(v));
    crate::layout::from_set(&v["ui"]);
    crate::bins::from_set(&v["ch"]);
    crate::abin::from_set(&v["abin"]);
    crate::rec::from_set(&v["recCfg"]);
    crate::show::from_set(&v["show"]);
    crate::tl::from_set(&v["tl"], v["ch"].as_array().map(|a| a.len()).unwrap_or(4).clamp(1, 16));
    crate::vj::from_set(&v["vj"]);
}

/// risposta del bridge all'avvio in modalita' progetto
fn project_loaded(ui: &AppWindow, r: Option<Value>, host: &str) {
    let Some(r) = r.filter(|r| r["ok"].as_bool() == Some(true)) else {
        common::err(ui, format!("Plancia non raggiungibile ({host}): il set del progetto non è caricato. Si lavora su file"));
        return;
    };
    let (Some(id), Some(name)) = (r["project"]["id"].as_str(), r["project"]["name"].as_str()) else {
        common::err(ui, "Nessun progetto aperto nella Plancia: aprilo lì, poi riapri il Montaggio. Intanto si lavora su file".into());
        return;
    };
    SET.with(|s| {
        let mut s = s.borrow_mut();
        s.proj = Some((id.to_string(), name.to_string()));
        s.show = r["show"].as_str().map(String::from);
        s.path = None;
        s.saved_at.clear();
    });
    let set = &gaia_link::regia::da_v56(&r["set"]);
    if set.is_object() && (set["ch"].is_array() || set["tl"].is_object()) {
        load(set);
        SET.with(|s| s.borrow_mut().base = set.clone());
        DIRTY.store(false, Ordering::Relaxed);
        common::info(ui, format!("Set del progetto {name} aperto"));
    } else {
        SET.with(|s| s.borrow_mut().base = json!({}));
        common::info(ui, format!("Progetto {name}: ancora nessun set della Regia · Salva per crearlo con quello che c'è adesso"));
    }
    refresh(ui);
}

static FOLLOW_BUSY: AtomicBool = AtomicBool::new(false);
thread_local! {
    /// progetto per cui si e' risposto "resta" (non si richiede finche' non cambia di nuovo)
    static FOLLOW_STAY: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// ogni 5 s: quale montaggio e' quello giusto adesso (bridge /api/show/regia-current)
/// SEGUI SHOW con uno show caricato: va all'interruttore LIVE / TIMELINE dello show (bridge).
/// false = nessuno show, il comando va al motore come prima
pub fn show_follow(on: bool) -> bool {
    if SET.with(|s| s.borrow().show.is_none()) {
        return false;
    }
    let host = PLANCIA.with(|p| p.borrow().clone());
    std::thread::spawn(move || {
        let body = serde_json::json!({ "key": "regiaTimeline", "on": on }).to_string();
        let _ = crate::bridge::http_req(&host, "POST", "/api/show/run/active", Some(&body));
    });
    true
}

fn follow_tick(ui: &AppWindow) {
    if FOLLOW_BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    let host = PLANCIA.with(|p| p.borrow().clone());
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let r = crate::bridge::http_get(&host, "/api/show/regia-current");
        let _ = w.upgrade_in_event_loop(move |ui| {
            follow_check(&ui, r, host);
            FOLLOW_BUSY.store(false, Ordering::Relaxed);
        });
    });
}

fn follow_check(ui: &AppWindow, r: Option<Value>, host: String) {
    let Some(r) = r.filter(|r| r["ok"].as_bool() == Some(true)) else { return };
    let Some(id) = r["project"]["id"].as_str().map(String::from) else { return };
    let name = r["project"]["name"].as_str().unwrap_or(&id).to_string();
    let show = r["show"].as_str().map(String::from);
    let cur = SET.with(|s| s.borrow().proj.as_ref().map(|p| p.0.clone()));
    if cur.as_deref() == Some(id.as_str()) {
        // stesso progetto: magari lo show e' stato caricato o scaricato (cambia solo la scritta)
        let changed = SET.with(|s| {
            let mut s = s.borrow_mut();
            let c = s.show != show;
            s.show = show;
            c
        });
        if changed {
            refresh(ui);
        }
        FOLLOW_STAY.with(|f| *f.borrow_mut() = None);
        return;
    }
    if FOLLOW_STAY.with(|f| f.borrow().as_deref() == Some(id.as_str())) || save_pending() || ASKING_FOLLOW.load(Ordering::Relaxed) {
        return;
    }
    let what = match &show { Some(sh) => format!("lo show caricato \"{sh}\""), None => format!("il progetto \"{name}\" della Plancia") };
    if !DIRTY.load(Ordering::Relaxed) {
        common::info(ui, format!("Ora c'è {what}: carico il suo montaggio"));
        switch_to(ui, id, host);
        return;
    }
    let old = SET.with(|s| s.borrow().proj.as_ref().map(|p| p.1.clone())).unwrap_or_default();
    ASKING_FOLLOW.store(true, Ordering::Relaxed);
    common::ask(
        ui,
        "Regia",
        format!("Ora c'è {what}, ma il montaggio di \"{old}\" ha modifiche non salvate.\n\nSì: le salvo, poi passo al nuovo.\nNo: passo al nuovo senza salvarle.\nAnnulla: resto su \"{old}\"."),
        rfd::MessageButtons::YesNoCancel,
        rfd::MessageLevel::Warning,
        move |ui, a| {
            ASKING_FOLLOW.store(false, Ordering::Relaxed);
            match a {
                // salvato, il giro dopo (non piu' modifiche in sospeso) passa da solo
                rfd::MessageDialogResult::Yes => save(ui, false),
                rfd::MessageDialogResult::No => switch_to(ui, id, host),
                _ => FOLLOW_STAY.with(|f| *f.borrow_mut() = Some(id)),
            }
        },
    );
}

static ASKING_FOLLOW: AtomicBool = AtomicBool::new(false);

fn switch_to(ui: &AppWindow, id: String, host: String) {
    DIRTY.store(false, Ordering::Relaxed);
    let q: String = id.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let r = crate::bridge::http_get(&host, &format!("/api/show/regia-set?id={q}"));
        let _ = w.upgrade_in_event_loop(move |ui| project_loaded(&ui, r, &host));
    });
}

/// Nuovo set: canali, scene, scaletta e timeline da capo; uscite, mapping, risoluzione, audio restano
pub fn new_set(ui: &AppWindow) {
    fresh(ui, false);
}

/// Set di prova della v8 (defaults()): i 4 canali, la scaletta e la timeline di prova.
/// Uscite, mapping, risoluzione e audio restano quelli di questa macchina
pub fn demo_set(ui: &AppWindow) {
    fresh(ui, true);
}

fn fresh(ui: &AppWindow, demo: bool) {
    crate::undo::reset();
    let ch = json!([
        mkch("plasma", 200.0, "A", 1.0, "source-over"),
        mkch("tunnel", 20.0, "B", 1.0, "source-over"),
        mkch("particles", 40.0, "T", 0.0, "screen"),
        mkch("testcard", 0.0, "T", 0.0, "source-over"),
    ]);
    apply(&json!({ "ch": ch, "xf": 0, "master": 1, "scenes": [null, null, null, null, null, null, null, null] }), false);
    engine::send(json!({ "cmd": "model.set", "model": { "cues": [], "sb": 0 } }));
    crate::bins::clear();
    crate::abin::clear();
    crate::vj::from_set(&Value::Null);
    if demo {
        crate::show::from_set(&crate::show::def_show());
        crate::tl::from_set(&crate::tl::def_tl(), 4);
        crate::mixer_ui::with(|m| m.fade_time = 2.0);
    } else {
        crate::show::from_set(&json!({ "cues": [], "sel": -1, "sb": 0, "nid": 1 }));
        crate::tl::from_set(&crate::tl::empty_tl(4), 4);
    }
    let keep = SET.with(|s| {
        let b = &s.borrow().base;
        let mut k = json!({});
        for f in ["res", "ui", "outputs", "oid", "audio", "ao", "recCfg", "fadeTime"] {
            if !b[f].is_null() {
                k[f] = b[f].clone();
            }
        }
        k
    });
    let proj = SET.with(|s| {
        let mut s = s.borrow_mut();
        s.path = None;
        s.base = keep;
        s.saved_at.clear();
        s.proj.is_some()
    });
    // nel progetto il set nuovo si scrive con Salva
    DIRTY.store(proj, Ordering::Relaxed);
    remember();
    common::info(ui, if demo { "Set di prova della v8 caricato · uscite e mapping mantenuti" } else { "Nuovo set pronto · uscite e mapping mantenuti" }.into());
    refresh(ui);
}

fn mkch(src: &str, hue: f64, ab: &str, fader: f64, blend: &str) -> Value {
    json!({ "src": src, "hue": hue, "ab": ab, "fader": fader, "blend": blend, "speed": 1, "vol": 1, "amute": false, "fit": "cover",
            "fx": { "zoom": 1, "rot": 0, "fhue": 0, "hspin": 0, "inv": 0, "blur": 0, "bri": 100, "con": 100, "sat": 100, "noise": 0, "deform": 0, "dfreq": 4 } })
}

/// sorgente del motore per un canale della v8 (in gaia-link: la stessa dell'app Show)
pub(crate) use gaia_link::regia::chan_src as engine_src;

/// i campi della v8 diventano comandi al motore. Con `with_outs` anche le cose della macchina: uscite
/// del set (chiuse se il set non dice il monitor), uscita audio, risoluzione e ingresso audio
fn apply(v: &Value, with_outs: bool) {
    if let Some(chs) = v["ch"].as_array().filter(|a| !a.is_empty()) {
        let n = chs.len().min(16);
        engine::send(json!({ "cmd": "ch.count", "n": n }));
        for (i, c) in chs.iter().take(n).enumerate() {
            engine::send(gaia_link::regia::channel_cmd(i, c));
        }
    }
    if let Some(x) = v["xf"].as_f64() {
        engine::send(json!({ "cmd": "xf", "v": x, "fade": 0 }));
    }
    if let Some(x) = v["master"].as_f64() {
        engine::send(json!({ "cmd": "master", "v": x, "fade": 0 }));
    }
    // uscita audio (ao della v8: vol, mon; il dispositivo del motore in "dev")
    if with_outs && v["ao"].is_object() {
        let ao = &v["ao"];
        let mut m = json!({ "cmd": "aout", "vol": ao["vol"].as_f64().unwrap_or(1.0).clamp(0.0, 2.0), "mon": ao["mon"].as_bool().unwrap_or(true) });
        if let Some(d) = ao["dev"].as_str() {
            m["device"] = json!(d);
        }
        engine::send(m);
    }
    let mut rm = json!({ "cmd": "regia.model" });
    // un set senza effetti sul programma li spegne, non eredita quelli di prima
    rm["comp"] = v["comp"].clone();
    if with_outs && v["res"]["w"].is_number() && v["res"]["h"].is_number() {
        rm["res"] = v["res"].clone();
    }
    if let Some(t) = v["trans"].as_str() {
        rm["trans"] = json!(t);
        rm["transBlend"] = json!(v["transBlend"].as_str().unwrap_or("difference"));
    }
    if with_outs {
        if let Some(outs) = v["outputs"].as_array() {
            let o: Vec<Value> = outs
                .iter()
                .map(|o| {
                    let mut o = o.clone();
                    if o["mon"].is_null() {
                        o["mon"] = json!("");
                    }
                    o
                })
                .collect();
            rm["outputs"] = json!(o);
        }
    }
    engine::send(rm);
    if let Some(sc) = v["scenes"].as_array() {
        for k in 0..8 {
            let s = sc.get(k).cloned().unwrap_or(Value::Null);
            engine::send(json!({ "cmd": "scene.set", "k": k, "scene": if s.is_object() { s } else { Value::Null } }));
        }
    }
    if with_outs && v["audio"].is_object() {
        let a = &v["audio"];
        let mut m = json!({ "cmd": "audio.in" });
        if let Some(src) = v["gaia"]["audio_src"].as_str() {
            m["src"] = json!(src);
        }
        for (k, f) in [("gain", "gain"), ("release", "release"), ("beat", "beatTh")] {
            if let Some(x) = a[f].as_f64() {
                m[k] = json!(x);
            }
        }
        engine::send(m);
    }
}

/// canale della v8 da quello del motore
fn v8_src(src: &str) -> (String, Option<String>) {
    if let Some(p) = src.strip_prefix("m:") {
        let ext = p.rsplit('.').next().unwrap_or("").to_lowercase();
        return (if IMAGE_EXT.contains(&ext.as_str()) { "image" } else { "video" }.into(), Some(p.into()));
    }
    if src.starts_with("cam:") {
        return ("webcam".into(), None);
    }
    if src.is_empty() {
        return ("black".into(), None);
    }
    (src.into(), None)
}

/// annulla/ripeti (undo.rs): il set adesso, dal modello del motore e dallo stato dei pannelli
pub fn snapshot(m: &Value) -> Value {
    let base = SET.with(|s| s.borrow().base.clone());
    to_v8(m, &base, "")
}

/// modello del motore -> set della v8 (sopra quello aperto, che tiene scaletta, timeline e layout)
fn to_v8(m: &Value, base: &Value, name: &str) -> Value {
    let mut out = if base.is_object() { base.clone() } else { json!({}) };
    let rm = &m["regia"]["model"];
    let rf = &m["regia"]["frame"];
    let fxk = ["zoom", "rot", "fhue", "inv", "blur", "bri", "con", "sat", "noise", "deform", "dfreq"];
    let chs: Vec<Value> = m["channels"]
        .as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, c)| {
                    let row = &rf["ch"][i];
                    let rc = &rm["ch"][i];
                    let (src, file) = v8_src(c["src"].as_str().unwrap_or(""));
                    let mut fx = json!({ "hspin": rc["hspin"].as_f64().unwrap_or(0.0) });
                    // profondita' e stereo (22/12) non sono nella riga della v8: dallo stato del canale
                    for key in ["depth", "dsty", "stereo", "smode"] { fx[key] = json!(c["fx"][key].as_f64().unwrap_or(0.0)); }
                    for (k, key) in fxk.iter().enumerate() {
                        fx[*key] = row.get(k + 1).cloned().filter(|x| x.is_number()).unwrap_or(json!(if *key == "zoom" { 1.0 } else if ["bri", "con", "sat"].contains(key) { 100.0 } else if *key == "dfreq" { 4.0 } else { 0.0 }));
                    }
                    let old = &base["ch"][i];
                    let mut ch = json!({
                        "src": src, "hue": row.get(15).and_then(|x| x.as_f64()).unwrap_or(0.0), "ab": rc["ab"].as_str().unwrap_or(c["bus"].as_str().unwrap_or("T")),
                        "fader": c["fader"].as_f64().unwrap_or(0.0), "blend": rc["blend"].as_str().unwrap_or("source-over"),
                        "speed": c["speed"].as_f64().unwrap_or(1.0), "vol": c["vol"].as_f64().or(old["vol"].as_f64()).unwrap_or(1.0), "amute": c["amute"].as_bool().or(old["amute"].as_bool()).unwrap_or(false),
                        "up": c["up"].as_f64().or(old["up"].as_f64()).unwrap_or(0.0),
                        "crop": if c["crop"].is_object() { c["crop"].clone() } else { old["crop"].clone() },
                        "fit": c["fit"].as_str().unwrap_or("cover"), "loop": c["loop"].as_bool().unwrap_or(true), "fx": fx, "tes": c["tes"].clone(),
                        "spx": if c["spx"].is_object() { c["spx"].clone() } else { old["spx"].clone() },
                        "cde": if c["cde"].is_object() { c["cde"].clone() } else { old["cde"].clone() },
                        "crs": if c["crs"].is_object() { c["crs"].clone() } else { old["crs"].clone() },
                        "lava": if c["lava"].is_object() { c["lava"].clone() } else { old["lava"].clone() },
                        "cellule": if c["cellule"].is_object() { c["cellule"].clone() } else { old["cellule"].clone() },
                        "testi": if c["testi"].is_object() { c["testi"].clone() } else { old["testi"].clone() },
                        "veli": if c["veli"].is_object() { c["veli"].clone() } else { old["veli"].clone() },
                        "corde2": if c["corde2"].is_object() { c["corde2"].clone() } else { old["corde2"].clone() },
                        "creste2": if c["creste2"].is_object() { c["creste2"].clone() } else { old["creste2"].clone() },
                        "rilievo": if c["rilievo"].is_object() { c["rilievo"].clone() } else { old["rilievo"].clone() },
                        "linee": if c["linee"].is_object() { c["linee"].clone() } else { old["linee"].clone() },
                        "rette": if c["rette"].is_object() { c["rette"].clone() } else { old["rette"].clone() },
                        "fluido": if c["fluido"].is_object() { c["fluido"].clone() } else { old["fluido"].clone() },
                        "plexus": if c["plexus"].is_object() { c["plexus"].clone() } else { old["plexus"].clone() },
                        "wireframe": if c["wireframe"].is_object() { c["wireframe"].clone() } else { old["wireframe"].clone() },
                        "cristalli": if c["cristalli"].is_object() { c["cristalli"].clone() } else { old["cristalli"].clone() },
                        "micelio": if c["micelio"].is_object() { c["micelio"].clone() } else { old["micelio"].clone() },
                        "tavole": if c["tavole"].is_object() { c["tavole"].clone() } else { old["tavole"].clone() },
                        "blob": if c["blob"].is_object() { c["blob"].clone() } else { old["blob"].clone() },
                        "spectra2": if c["spectra2"].is_object() { c["spectra2"].clone() } else { old["spectra2"].clone() },
                        "griglie": if c["griglie"].is_object() { c["griglie"].clone() } else { old["griglie"].clone() },
                        "processi": if c["processi"].is_object() { c["processi"].clone() } else { old["processi"].clone() },
                        "dati": if c["dati"].is_object() { c["dati"].clone() } else { old["dati"].clone() },
                        "aud": if rc["aud"].is_object() { rc["aud"].clone() } else { old["aud"].clone() },
                        "txt": if c["txt"].is_object() { c["txt"].clone() } else { old["txt"].clone() },
                    });
                    // valori dei Tessuti che il motore non fa ancora: li ritrova la Regia web
                    if old["tes56"].is_object() {
                        ch["tes56"] = old["tes56"].clone();
                    }
                    if let Some(f) = file {
                        ch["file"] = json!(f);
                    }
                    let bin = crate::bins::of(i);
                    if !bin.is_empty() {
                        ch["bin"] = json!(bin);
                    }
                    if let Some(d) = c["src"].as_str().and_then(|s| s.strip_prefix("cam:")).filter(|d| !d.is_empty()) {
                        ch["dev"] = json!(d);
                    }
                    ch
                })
                .collect()
        })
        .unwrap_or_default();
    out["ch"] = json!(chs);
    if rm["res"].is_object() {
        out["res"] = rm["res"].clone();
    }
    out["xf"] = rf["xf"].clone();
    out["master"] = rf["master"].clone();
    out["trans"] = rm["trans"].clone();
    out["transBlend"] = rm["transBlend"].clone();
    if rm["comp"].is_object() {
        // le chiavi della pagina che il motore non ha restano com'erano
        for (k, x) in rm["comp"].as_object().into_iter().flatten() {
            if !out["comp"].is_object() {
                out["comp"] = json!({ "gm2": 1 });
            }
            out["comp"][k] = x.clone();
        }
    }
    out["scenes"] = m["scenes"].clone();
    if let Some(o) = rm["outputs"].as_array() {
        out["outputs"] = json!(o);
        out["oid"] = json!(o.iter().filter_map(|x| x["id"].as_i64()).max().unwrap_or(0) + 1);
    }
    let a = &m["audio_in"];
    let mut au = if base["audio"].is_object() { base["audio"].clone() } else { json!({ "device": "", "an": "both", "react": true }) };
    au["gain"] = a["gain"].clone();
    au["release"] = a["release"].clone();
    au["beatTh"] = a["beat"].clone();
    out["audio"] = au;
    // audio dei file verso la Console (Regia App): scheda e volume della Standalone restano com'erano
    if m["aout"]["con"].is_object() {
        let mut ao = if base["ao"].is_object() { base["ao"].clone() } else { json!({ "sink": "" }) };
        ao["con"] = m["aout"]["con"].clone();
        out["ao"] = ao;
    } else if m["aout"].is_object() {
        let mut ao = if base["ao"].is_object() { base["ao"].clone() } else { json!({ "sink": "" }) };
        ao["vol"] = m["aout"]["vol"].clone();
        ao["mon"] = m["aout"]["mon"].clone();
        ao["dev"] = m["aout"]["device"].clone();
        out["ao"] = ao;
    }
    if out["sel"].is_null() {
        out["sel"] = json!(0);
    }
    out["ui"] = crate::layout::to_value();
    out["show"] = crate::show::to_value();
    out["tl"] = crate::tl::to_value();
    out["abin"] = crate::abin::to_value();
    out["recCfg"] = crate::rec::to_value(&base["recCfg"]);
    // griglia VJ: mai usata = resta quello che c'era nel set
    let g = crate::vj::to_value();
    if g.is_object() {
        out["vj"] = g;
    }
    out["setName"] = json!(name);
    out["gaia"] = json!({ "v": 1, "app": "regia-standalone", "audio_src": a["src"], "engine": m });
    out
}

/// chiusura con modifiche non salvate: Si' = salva (con nome se serve), No = esci, Annulla = resta.
/// Ritorna true se si puo' chiudere subito; altrimenti la domanda arriva a parte (common::ask) e
/// la risposta chiude o no.
pub fn confirm_close(ui: &AppWindow) -> bool {
    // player: la scaletta in uso si tiene da sola nella cartella del player
    if crate::player::locked() {
        return true;
    }
    if !DIRTY.load(Ordering::Relaxed) {
        return true;
    }
    // una domanda alla volta (doppio clic sulla X)
    if ASKING_CLOSE.swap(true, Ordering::Relaxed) {
        return false;
    }
    crate::common::ask(
        ui,
        "Regia Standalone",
        "Il set ha modifiche non salvate. Salvarle prima di uscire?".into(),
        rfd::MessageButtons::YesNoCancel,
        rfd::MessageLevel::Warning,
        |ui, r| {
            ASKING_CLOSE.store(false, Ordering::Relaxed);
            match r {
                rfd::MessageDialogResult::Yes => {
                    save(ui, false);
                    // il salvataggio finisce quando arriva il modello: poi si chiude (on_model)
                    if save_pending() {
                        CLOSE_AFTER_SAVE.store(true, Ordering::Relaxed);
                    }
                }
                rfd::MessageDialogResult::No => {
                    remember();
                    let _ = slint::quit_event_loop();
                }
                _ => {}
            }
        },
    );
    false
}

static ASKING_CLOSE: AtomicBool = AtomicBool::new(false);

/// chiudere quando il salvataggio chiesto all'uscita e' finito
pub static CLOSE_AFTER_SAVE: AtomicBool = AtomicBool::new(false);

/// un campo del set aperto (recCfg...)
pub fn base_field(k: &str) -> Value {
    SET.with(|s| s.borrow().base[k].clone())
}

pub fn save_pending() -> bool {
    SET.with(|s| s.borrow().pending.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// un generatore nuovo deve stare nel set (file della Standalone, progetto e show) e in Annulla:
    /// se manca qui, le due app salvano o ritrovano cose diverse
    #[test]
    fn audio_verso_la_console_nel_set() {
        // Regia App: nel set va solo cosa passa alla Console; scheda e volume della Standalone restano
        let base = json!({ "ao": { "vol": 0.7, "mon": true, "dev": "MOTU" } });
        let o = to_v8(&json!({ "aout": { "con": { "clips": true, "tracks": false } } }), &base, "x");
        assert_eq!(o["ao"], json!({ "vol": 0.7, "mon": true, "dev": "MOTU", "con": { "clips": true, "tracks": false } }));
        // Standalone: salva la sua uscita e non perde la scelta fatta nella Regia App
        let s = to_v8(&json!({ "aout": { "device": "", "vol": 1.0, "mon": false } }), &o, "x");
        assert_eq!((s["ao"]["vol"].as_f64(), &s["ao"]["con"]["clips"]), (Some(1.0), &json!(true)));
        assert_eq!(gaia_link::regia::console_cmd(&s)["con"]["clips"], true);
    }

    #[test]
    fn set_della_web_e_ritorno() {
        let base = gaia_link::regia::da_v56(&json!({ "vj": { "on": true }, "ch": [{ "src": "tes_domani", "tes": { "tes_domani": "{}" } }], "outputs": [] }));
        let o = to_v8(&json!({ "channels": [{ "src": "tes_domani" }] }), &base, "x");
        assert_eq!((&o["ch"][0]["src"], &o["ch"][0]["tes56"]["tes_domani"], &o["vj"]["on"]), (&json!("tes_domani"), &json!("{}"), &json!(true)));
    }

    #[test]
    fn effetti_sul_programma_nel_set() {
        // i valori del motore vincono, quello che ha solo la pagina resta
        let base = json!({ "comp": { "con": 0.1, "altro": 5 } });
        let o = to_v8(&json!({ "regia": { "model": { "comp": { "con": 0.4, "kal": 0.2 } } } }), &base, "x");
        assert_eq!((o["comp"]["con"].as_f64(), o["comp"]["kal"].as_f64(), &o["comp"]["altro"]), (Some(0.4), Some(0.2), &json!(5)));
        // un motore di prima non li sa: il set non li perde
        assert_eq!(to_v8(&json!({}), &base, "x")["comp"], base["comp"]);
        // e all'apertura vanno al motore, anche vuoti
        let c = gaia_link::regia::engine_commands(&json!({ "ch": [{ "src": "lava" }] }));
        assert!(c.iter().any(|m| m["cmd"] == "regia.model" && m.get("comp").is_some_and(|x| x.is_null())));
    }

    #[test]
    fn ogni_generatore_sta_nel_set_e_in_annulla() {
        for k in gaia_link::regia::CH_PARTS {
            if k == "fx" {
                continue; // composto a parte, valore per valore
            }
            let m = if k == "aud" { json!({ "channels": [{ "src": "lava" }], "regia": { "model": { "ch": [{ k: { "x": 1 } }] } } }) } else { json!({ "channels": [{ "src": "lava", k: { "x": 1 } }] }) };
            assert_eq!(to_v8(&m, &Value::Null, "")["ch"][0][k]["x"], 1, "{k} non va nel set");
            let d = crate::undo::ch_diff(0, &json!({ "src": "lava", k: { "x": 1 } }), &json!({ "src": "lava", k: { "x": 2 } }));
            assert_eq!(d.unwrap_or(Value::Null)[k]["x"], 2, "{k} non va in Annulla");
            assert_eq!(gaia_link::regia::channel_cmd(0, &json!({ "src": "lava", k: { "x": 1 } }))[k]["x"], 1, "{k} non torna al motore");
        }
    }
}
