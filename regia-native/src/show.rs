//! Scaletta della Regia Standalone (10/12/2026, docs/regia-standalone.md), come la Regia v8.
//!
//! La scaletta sta qui (`show` della v8: cues, sel, sb, nid, expDef, expTail, view, zoom) e va al
//! motore con `model.set` (cue con i file risolti dai bin: "m:nome" -> "m:C:/.../nome"). Il motore
//! fa il GO, le dissolvenze, le fini dei cue (ferma, ripeti, sfuma, segue), la pausa, il seek, la
//! fine cue e dice cosa e' in onda (`live`) e lo standby (`sb`).
//!
//! I cue audio ("a:nome.wav", file in abin.rs) li suona il motore sulla scheda audio: sopra il video
//! o portando il video a nero (`mode`), col loro volume (`vol`), entrata, uscita, fine e pausa come
//! gli altri cue. "Sfuma audio" li sfuma tutti (`audio.stop`).

use crate::{AppWindow, CheckRow, CueRow, Mix, Sh, StripBlk, abin, bins, clipaud, common, engine};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::BTreeSet;

pub const ENDS: [(&str, &str); 4] = [("hold", "Ferma sull'ultimo"), ("loop", "Ripeti"), ("out", "Sfuma a nero"), ("next", "Segue il prossimo")];
pub const BUSES: [(&str, &str); 4] = [("T", "THRU"), ("A", "Bus A"), ("B", "Bus B"), ("keep", "Invariato")];
pub const GENS: [(&str, &str); 36] = [
    ("spectra", "Spectra (analisi audio)"),
    ("plasma", "Plasma"), ("tessuto", "Tessuto"), ("corde2", "Tessuto Corde"), ("corde", "Corde cinetiche"), ("creste2", "Tessuto Creste"), ("creste", "Creste"), ("rilievo", "Tessuto Rilievo"), ("linee", "Tessuto Linee"), ("rette", "Tessuto Rette"), ("fluido", "Tessuto Fluido"), ("plexus", "Tessuto Plexus"), ("wireframe", "Tessuto Wireframe"), ("cristalli", "Tessuto Cristalli"), ("micelio", "Tessuto Micelio"), ("tavole", "Tessuto PCB e città"), ("blob", "Tessuto Blob"), ("spectra2", "Tessuto Spectra"), ("griglie", "Tessuto Griglie"), ("processi", "Tessuto Processi"), ("dati", "Tessuto Dati"), ("lava", "Tessuto Lava"), ("cellule", "Tessuto Cellule"), ("testi", "Tessuto Testi"), ("veli", "Tessuto Veli"), ("tunnel", "Tunnel"), ("bars", "Barre"), ("particles", "Particelle"), ("noise", "Rumore"), ("gradient", "Gradiente"),
    ("grid", "Griglia"), ("testcard", "Test card"), ("solid", "Colore"), ("black", "Nero"), ("text", "Testo"), ("strobe", "Strobo"),
];

#[derive(Default)]
struct St {
    show: Value,
    /// cue selezionati (indici) e quello da cui parte Maiusc+clic
    ms: BTreeSet<usize>,
    anchor: Option<usize>,
    /// cue scelto col mouse: Play lo lancia (pickIdx della v8)
    pick: Option<usize>,
    /// dal motore: cue in onda, canale, trascorso, durata, pausa
    live: Option<(usize, usize, f64, f64, bool)>,
    last_k: Option<usize>,
    /// sorgenti nel menu dell'editor (chiavi)
    src_keys: Vec<String>,
    /// cue audio che suonano (dal motore): nome, posizione, durata, cue
    au: Vec<(String, f64, f64, usize)>,
    au_paused: bool,
    /// striscia: posizione e misure di ogni cue (x, y, larghezza, altezza)
    strip_pos: Vec<(f64, f64, f64, f64)>,
    /// cue riordinati: vecchio -> nuovo, da mandare al motore con la scaletta
    remap: Option<Vec<usize>>,
    /// dal motore: file del cue in standby aperto prima del GO (sorgente, stato)
    pre: Option<(String, String)>,
}

thread_local! {
    static ST: RefCell<St> = RefCell::new(St::default());
    static UIW: RefCell<Option<slint::Weak<AppWindow>>> = const { RefCell::new(None) };
    // modelli fissi: le righe cambiano al loro posto (un trascinamento in corso non si interrompe)
    static ROWS: std::rc::Rc<VecModel<CueRow>> = std::rc::Rc::new(VecModel::default());
    static STRIP: std::rc::Rc<VecModel<StripBlk>> = std::rc::Rc::new(VecModel::default());
}

fn cur_ui() -> Option<AppWindow> {
    UIW.with(|w| w.borrow().as_ref().and_then(|w| w.upgrade()))
}

/// cue nuovo (newCue della v8)
pub fn new_cue(id: i64, src: &str) -> Value {
    json!({ "id": id, "name": "", "src": src, "ch": -1, "bus": "T", "fi": 2, "xo": 2, "op": 1, "end": "hold", "fo": 2, "dur": 0,
            "in": 0, "out": 0, "mode": "over", "vol": 1, "scene": -1, "note": "", "text": "", "tsty": null, "exp": true })
}

/// la scaletta di prova della v8 (defShow)
pub fn def_show() -> Value {
    let q = |id: i64, name: &str, src: &str, o: Value| {
        let mut c = new_cue(id, src);
        c["name"] = json!(name);
        for (k, v) in o.as_object().unwrap() {
            c[k] = v.clone();
        }
        c
    };
    json!({ "cues": [
        q(1, "Preshow", "gradient", json!({ "fi": 3, "xo": 3, "end": "loop", "note": "pubblico in sala" })),
        q(2, "Apertura", "plasma", json!({ "fi": 4, "xo": 4, "end": "next", "dur": 20, "note": "al buio in sala" })),
        q(3, "Quadro 1", "tunnel", json!({ "end": "out", "dur": 30, "fo": 5, "note": "attore entra da sx" })),
        q(4, "Buio finale", "black", json!({ "fi": 0, "xo": 6 })),
    ], "sel": 0, "sb": 0, "nid": 10, "expDef": 8, "expTail": 1, "view": "list", "zoom": 14 })
}

/// fixShow della v8
fn fix_show(o: &Value) -> Value {
    if !o["cues"].is_array() {
        return def_show();
    }
    let mut s = json!({ "sel": -1, "sb": 0, "nid": 100, "expDef": 8, "expTail": 1, "view": "list", "zoom": 14 });
    for (k, v) in o.as_object().unwrap() {
        s[k] = v.clone();
    }
    let base = new_cue(0, "black");
    s["cues"] = json!(o["cues"].as_array().unwrap().iter().filter(|c| c.is_object()).map(|c| {
        let mut q = base.clone();
        for (k, v) in c.as_object().unwrap() {
            q[k] = v.clone();
        }
        q
    }).collect::<Vec<_>>());
    // 31/12: scelta oltre la fine (scaletta vuota con "sel": 0): la finestra andava in crash all'apertura
    let n = s["cues"].as_array().map_or(0, |a| a.len()) as i64;
    s["sel"] = json!(s["sel"].as_i64().unwrap_or(-1).clamp(-1, n - 1));
    s["sb"] = json!(s["sb"].as_i64().unwrap_or(0).clamp(0, n));
    s
}

fn file() -> std::path::PathBuf {
    crate::local::data_dir().join("show.json")
}

fn cues_len() -> usize {
    ST.with(|s| s.borrow().show["cues"].as_array().map(|a| a.len()).unwrap_or(0))
}

/// sorgente per il motore: il nome del file diventa il suo percorso (dai bin)
pub fn engine_src(src: &str) -> String {
    if let Some(n) = src.strip_prefix("m:") {
        if std::path::Path::new(n).is_absolute() {
            return src.into();
        }
        return bins::find_by_name(n).map(|p| format!("m:{p}")).unwrap_or_else(|| src.into());
    }
    if src == "webcam" {
        return "cam:".into();
    }
    src.into()
}

pub fn is_audio(q: &Value) -> bool {
    q["src"].as_str().unwrap_or("").starts_with("a:")
}

/// file del cue che non c'e' nei bin
fn missing(q: &Value) -> bool {
    let src = q["src"].as_str().unwrap_or("");
    src.strip_prefix("a:").is_some_and(abin::missing) || src.strip_prefix("m:").is_some_and(|n| !std::path::Path::new(n).is_absolute() && bins::find_by_name(n).is_none())
}

pub fn src_label(src: &str) -> String {
    if let Some(a) = src.strip_prefix("a:") {
        return format!("♪ {a}");
    }
    if let Some(m) = src.strip_prefix("m:") {
        return std::path::Path::new(m).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| m.into());
    }
    if src == "webcam" || src.starts_with("cam:") {
        return "Ingresso video".into();
    }
    if let Some(n) = src.strip_prefix("ndi:") {
        return format!("NDI {n}");
    }
    GENS.iter().find(|g| g.0 == src).map(|g| g.1.to_string()).unwrap_or_else(|| src.into())
}

/// la scaletta al motore
fn send_engine() {
    send_engine_as(false);
}

pub fn resend() {
    send_engine_as(true);
}

fn send_engine_as(quiet: bool) {
    let (cues, sb, remap) = ST.with(|s| {
        let mut s = s.borrow_mut();
        let remap = s.remap.take();
        let cues: Vec<Value> = s.show["cues"].as_array().cloned().unwrap_or_default().into_iter().map(|mut q| {
            if is_audio(&q) {
                q["src"] = json!(abin::engine_src(q["src"].as_str().unwrap_or("")));
            } else {
                let src = engine_src(q["src"].as_str().unwrap_or(""));
                q["src"] = json!(src);
            }
            q
        }).collect();
        (cues, s.show["sb"].as_u64().unwrap_or(0), remap)
    });
    let mut m = json!({ "cmd": "model.set", "model": { "cues": cues, "sb": sb } });
    if let Some(r) = remap {
        m["model"]["remap"] = json!(r);
    }
    if quiet { engine::send_quiet(m) } else { engine::send(m) }
}

fn store() {
    let v = ST.with(|s| s.borrow().show.clone());
    let _ = std::fs::write(file(), v.to_string());
}

/// la scaletta e' cambiata: motore, file, set da salvare, interfaccia
fn changed(editor: bool) {
    crate::undo::mark();
    store();
    send_engine();
    push(editor);
}

fn clip_aud_edit(k: i32, band: Option<usize>, amount: Option<f64>) {
    let l = ms_list();
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        let mut any = false;
        for q in &l {
            any |= clipaud::set(&mut s.show["cues"][*q], k.max(0) as usize, band, amount);
        }
        any
    });
    if done {
        changed(true);
    }
}

fn toast(s: String) {
    if let Some(ui) = cur_ui() {
        crate::common::info(&ui, s);
    }
}

pub fn to_value() -> Value {
    ST.with(|s| s.borrow().show.clone())
}

pub fn init(ui: &AppWindow) {
    UIW.with(|w| *w.borrow_mut() = Some(ui.as_weak()));
    let v: Value = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.show = fix_show(&v);
        let sel = s.show["sel"].as_i64().unwrap_or(-1);
        if sel >= 0 {
            s.ms.insert(sel as usize);
        }
    });
    let g = ui.global::<Sh>();
    g.set_cues(ROWS.with(|m| ModelRc::from(m.clone())));
    g.set_strip(STRIP.with(|m| ModelRc::from(m.clone())));
    wire(ui);
    send_engine_as(true);
    push(true);
}

/// player: arrivati i file dello spettacolo, i cue li ritrovano (motore e lista)
pub fn files_changed() {
    store();
    send_engine_as(true);
    push(true);
}

/// sposta i cue `items` davanti alla posizione `to` (cueMoveSet della v8): in onda, standby,
/// selezione e cue audio che suonano seguono i loro cue. false se non cambia niente.
fn move_set(items: &[usize], to: usize) -> bool {
    if crate::rec::exporting() {
        toast("Export in corso: riordina dopo".into());
        return false;
    }
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        let n = cues_len_of(&s.show);
        let set: BTreeSet<usize> = items.iter().copied().filter(|k| *k < n).collect();
        if set.is_empty() {
            return None;
        }
        let to = to.min(n);
        let before = (0..to).filter(|j| set.contains(j)).count();
        let mut order: Vec<usize> = (0..n).filter(|k| !set.contains(k)).collect();
        let at = (to - before).min(order.len());
        order.splice(at..at, set.iter().copied());
        if order.iter().enumerate().all(|(i, k)| i == *k) {
            return None;
        }
        // order[nuovo] = vecchio; remap[vecchio] = nuovo
        let mut remap = vec![0usize; n];
        for (i, k) in order.iter().enumerate() {
            remap[*k] = i;
        }
        let old = s.show["cues"].as_array().cloned().unwrap_or_default();
        s.show["cues"] = Value::Array(order.iter().map(|k| old[*k].clone()).collect());
        let m = |k: usize| remap.get(k).copied();
        if let Some(sb) = s.show["sb"].as_u64().map(|x| x as usize).filter(|x| *x < n) {
            s.show["sb"] = json!(remap[sb]);
        }
        if let Some(sel) = s.show["sel"].as_i64().filter(|x| *x >= 0 && (*x as usize) < n) {
            s.show["sel"] = json!(remap[sel as usize]);
        }
        s.ms = set.iter().map(|k| remap[*k]).collect();
        s.anchor = s.anchor.and_then(m);
        s.pick = s.pick.and_then(m);
        s.last_k = s.last_k.and_then(m);
        if let Some(l) = s.live.as_mut() {
            l.0 = remap.get(l.0).copied().unwrap_or(l.0);
        }
        for a in s.au.iter_mut() {
            a.3 = remap.get(a.3).copied().unwrap_or(a.3);
        }
        s.remap = Some(remap);
        Some((at, set.len()))
    });
    let Some((at, cnt)) = done else { return false };
    changed(true);
    toast(if cnt > 1 { format!("{cnt} cue spostati in posizione {}–{}", at + 1, at + cnt) } else { format!("Cue spostato in posizione {}", at + 1) });
    true
}

/// set aperto (o nuovo): la sua scaletta
/// annulla/ripeti (undo.rs): scaletta di prima, standby, selezione e cue in onda restano
pub fn restore(v: &Value) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let (sb, sel) = (s.show["sb"].clone(), s.show["sel"].clone());
        s.show = fix_show(v);
        let n = s.show["cues"].as_array().map(|a| a.len()).unwrap_or(0);
        s.show["sb"] = json!(sb.as_u64().unwrap_or(0).min(n.saturating_sub(1) as u64));
        s.show["sel"] = json!(sel.as_i64().filter(|k| *k < n as i64).unwrap_or(-1));
        s.ms.retain(|k| *k < n);
        s.pick = s.pick.filter(|k| *k < n);
        s.last_k = s.last_k.filter(|k| *k < n);
        s.anchor = None;
    });
    store();
    send_engine();
    push(true);
}

pub fn from_set(v: &Value) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.show = fix_show(v);
        s.ms.clear();
        s.pick = None;
        s.last_k = None;
        let sel = s.show["sel"].as_i64().unwrap_or(-1);
        if sel >= 0 {
            s.ms.insert(sel as usize);
        }
    });
    store();
    send_engine();
    push(true);
}

/// Verifica show: avanzamento e risultato dal motore ({type:"check"})
pub fn on_check(v: &Value) {
    let Some(ui) = cur_ui() else { return };
    let g = ui.global::<Sh>();
    if v["running"].as_bool() == Some(true) {
        g.set_check_running(true);
        g.set_check_head(format!("Verifico {}/{} · {}…", v["done"].as_u64().unwrap_or(0) + 1, v["total"].as_u64().unwrap_or(0), v["now"].as_str().unwrap_or("")).into());
        return;
    }
    g.set_check_running(false);
    let items = v["items"].as_array().cloned().unwrap_or_default();
    let lv = |x: &Value| match x["level"].as_str() { Some("bad") => 2, Some("warn") => 1, _ => 0 };
    let mut rows: Vec<CheckRow> = items
        .iter()
        .map(|x| {
            let what = x["what"].as_str().unwrap_or("");
            let name = x["name"].as_str().unwrap_or("");
            let file = x["src"].as_str().unwrap_or("").rsplit(['/', '\\']).next().unwrap_or("").to_string();
            CheckRow {
                k: x["k"].as_i64().unwrap_or(-1) as i32,
                level: lv(x),
                what: if name.is_empty() { format!("{what} · {file}") } else { format!("{what} · {name}") }.into(),
                msg: if lv(x) == 0 { x["msg"].as_str().unwrap_or("").to_string() } else { format!("{} ({file})", x["msg"].as_str().unwrap_or("")) }.into(),
            }
        })
        .collect();
    // prima i problemi, poi gli avvisi, poi i file a posto (nell'ordine della scaletta)
    rows.sort_by_key(|r| -r.level);
    let bad = rows.iter().filter(|r| r.level == 2).count();
    let warn = rows.iter().filter(|r| r.level == 1).count();
    let secs = format!("{:.1}", v["secs"].as_f64().unwrap_or(0.0)).replace('.', ",");
    let head = if rows.is_empty() {
        "Nessun file da verificare: la scaletta e le timeline usano solo generatori".to_string()
    } else if bad + warn == 0 {
        format!("Tutto a posto: {} file aperti e pronti ({secs} s)", rows.len())
    } else {
        let mut p = Vec::new();
        if bad > 0 { p.push(format!("{bad} da sistemare")); }
        if warn > 0 { p.push(format!("{warn} con avvisi")); }
        format!("Verifica: {} su {} file ({secs} s)", p.join(", "), rows.len())
    };
    g.set_check_bad(bad > 0);
    g.set_check_head(head.into());
    g.set_check_rows(ModelRc::new(VecModel::from(rows)));
    if bad > 0 {
        common::err(&ui, format!("Verifica show: {bad} file da sistemare"));
    } else {
        common::info(&ui, if warn > 0 { format!("Verifica show: nessun problema, {warn} avvisi") } else { "Verifica show: tutto a posto".to_string() });
    }
}

/// il motore non ha potuto avviare la verifica (gia' in corso)
pub fn check_failed() {
    let Some(ui) = cur_ui() else { return };
    let g = ui.global::<Sh>();
    g.set_check_running(false);
    g.set_check_head("Verifica non avviata: il motore ne sta gia' facendo una".into());
}

/// stato del motore: in onda e standby
pub fn adopt(v: &Value) {
    let live = &v["live"];
    let moved = ST.with(|s| {
        let mut s = s.borrow_mut();
        let was = s.live.map(|l| (l.0, l.1));
        s.live = live["i"].as_u64().map(|k| (k as usize, live["ch"].as_u64().unwrap_or(0) as usize, live["el"].as_f64().unwrap_or(0.0), live["dur"].as_f64().unwrap_or(0.0), live["paused"].as_bool().unwrap_or(false)));
        if let Some(l) = s.live {
            s.last_k = Some(l.0);
        }
        if let Some(sb) = v["sb"].as_u64() {
            s.show["sb"] = json!(sb);
        }
        s.au = v["au"]["aq"].as_array().into_iter().flatten().map(|x| (x["name"].as_str().unwrap_or("").to_string(), x["pos"].as_f64().unwrap_or(0.0), x["dur"].as_f64().unwrap_or(0.0), x["k"].as_u64().unwrap_or(u64::MAX) as usize)).collect();
        s.au_paused = v["au"]["paused"].as_bool().unwrap_or(false);
        s.pre = v["pre"]["src"].as_str().map(|x| (x.to_string(), v["pre"]["status"].as_str().unwrap_or("").to_string()));
        was != s.live.map(|l| (l.0, l.1))
    });
    // cue in onda cambiato (anche da solo, "segue il prossimo"): i canali caricati dal cue non si annullano
    if moved {
        crate::undo::rebase_mark();
    }
    push(false);
}

fn fmt_t(t: f64) -> String {
    let t = t.max(0.0);
    let s = t as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn num(v: &Value) -> String {
    let x = v.as_f64().unwrap_or(0.0);
    if (x - x.round()).abs() < 1e-9 { format!("{}", x as i64) } else { format!("{}", (x * 100.0).round() / 100.0) }
}

/// durata del file di un cue (video o audio), misurata dal motore
fn file_dur(q: &Value) -> Option<f64> {
    let src = q["src"].as_str().unwrap_or("");
    let path = if let Some(n) = src.strip_prefix("a:") {
        abin::find(n)?
    } else {
        engine_src(src).strip_prefix("m:")?.to_string()
    };
    crate::tl::media_dur(&path)
}

/// durata stimata di un cue (cueLen della v8): la durata impostata, se no il file da inizio a fine
/// clip, se no expDef
pub fn cue_len(q: &Value, def: f64) -> f64 {
    let d = q["dur"].as_f64().unwrap_or(0.0);
    if d > 0.0 {
        return d;
    }
    let (a, b) = (q["in"].as_f64().unwrap_or(0.0).max(0.0), q["out"].as_f64().unwrap_or(0.0));
    if q["end"].as_str() != Some("loop") {
        if let Some(fd) = file_dur(q) {
            let e = if b > 0.0 { b.min(fd) } else { fd };
            return (e - a).max(0.05);
        }
        if b > a {
            return b - a;
        }
    }
    def.max(0.5)
}

/// quanto occupa un cue nella fila della striscia (cueSpan della v8: l'audio sopra il video non
/// sposta i cue dopo)
fn cue_span(q: &Value, def: f64) -> f64 {
    if is_audio(q) && q["mode"].as_str() != Some("black") { 0.0 } else { cue_len(q, def) }
}

/// Esporta sequenza (expList/expStart della v8): i cue con Exp spuntato e il file presente, in
/// ordine, con le durate stimate e la coda a nero
pub fn export_plan() -> (Vec<usize>, Vec<f64>, f64) {
    ST.with(|s| {
        let s = s.borrow();
        let def = s.show["expDef"].as_f64().unwrap_or(8.0);
        let (mut list, mut lens) = (Vec::new(), Vec::new());
        for (k, q) in s.show["cues"].as_array().into_iter().flatten().enumerate() {
            if q["exp"].as_bool() != Some(false) && !missing(q) {
                list.push(k);
                lens.push(cue_len(q, def));
            }
        }
        (list, lens, s.show["expTail"].as_f64().unwrap_or(1.0))
    })
}

/// Exp: Tutti / Nessuno
pub fn set_exp_all(on: bool) {
    ST.with(|s| {
        if let Some(a) = s.borrow_mut().show["cues"].as_array_mut() {
            for q in a {
                q["exp"] = json!(on);
            }
        }
    });
    changed(false);
}

/// coda a nero dopo l'ultimo cue dell'export (s)
pub fn set_tail(t: f64) {
    ST.with(|s| s.borrow_mut().show["expTail"] = json!(t));
    crate::undo::mark();
    store();
}

/// stato -> interfaccia (editor: anche i campi del cue selezionato)
fn push(editor: bool) {
    let Some(ui) = cur_ui() else { return };
    let g = ui.global::<Sh>();
    let nch = ui.global::<Mix>().get_chans().row_count();
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let cues = s.show["cues"].as_array().cloned().unwrap_or_default();
        let n = cues.len();
        let sb = s.show["sb"].as_u64().unwrap_or(0) as usize;
        let live = s.live;
        let def = s.show["expDef"].as_f64().unwrap_or(8.0);
        let rows: Vec<CueRow> = cues
            .iter()
            .enumerate()
            .map(|(k, q)| {
                let src = q["src"].as_str().unwrap_or("");
                let end = q["end"].as_str().unwrap_or("hold");
                let mut endl = ENDS.iter().find(|e| e.0 == end).map(|e| e.1.to_string()).unwrap_or_else(|| end.into());
                if end == "out" {
                    endl += &format!(" {}s", num(&q["fo"]));
                }
                if q["dur"].as_f64().unwrap_or(0.0) > 0.0 {
                    endl += &format!(" · {}s", num(&q["dur"]));
                }
                let (a, b) = (q["in"].as_f64().unwrap_or(0.0), q["out"].as_f64().unwrap_or(0.0));
                if a > 0.0 || b > 0.0 {
                    endl += &format!(" · {}→{}", fmt_t(a), if b > 0.0 { fmt_t(b) } else { "fine".into() });
                }
                let is_live = live.is_some_and(|l| l.0 == k);
                CueRow {
                    k: k as i32,
                    num: format!("{}{}", if is_live { if live.unwrap().4 { "❚❚ " } else { "▶ " } } else { "" }, k + 1).into(),
                    name: q["name"].as_str().unwrap_or("").into(),
                    chl: if is_audio(q) { if q["mode"].as_str() == Some("black") { "♪ a nero".into() } else { "♪ sopra".into() } } else if q["ch"].as_i64().unwrap_or(-1) < 0 { "Auto".into() } else { format!("CH{}", q["ch"].as_i64().unwrap_or(0) + 1).into() },
                    srcl: if src == "text" && q["text"].as_str().is_some_and(|t| !t.is_empty()) { format!("Testo: “{}”", q["text"].as_str().unwrap().lines().next().unwrap_or("")).into() } else { src_label(src).into() },
                    fi: format!("{}s", num(&q["fi"])).into(),
                    xo: if q["xo"].as_f64().unwrap_or(0.0) < 0.0 { "—".into() } else { format!("{}s", num(&q["xo"])).into() },
                    endl: endl.into(),
                    note: q["note"].as_str().unwrap_or("").into(),
                    exp: q["exp"].as_bool() != Some(false),
                    live: is_live,
                    sb: k == sb,
                    sel: s.ms.contains(&k),
                    missing: missing(q),
                    audio: is_audio(q),
                }
            })
            .collect();
        ROWS.with(|m| common::model_sync(m, rows));
        g.set_has_missing(cues.iter().any(missing));
        // striscia (buildStrip della v8)
        let strip = s.show["view"].as_str() == Some("strip");
        g.set_strip_view(strip);
        // v15: la scaletta segue il cue in onda (o l'ultimo lanciato, se no lo standby); show.follow=false la ferma
        let follow = s.show["follow"].as_bool() != Some(false);
        g.set_follow(follow);
        let focus = if !follow || n == 0 { None } else { Some(s.last_k.filter(|k| *k < n).unwrap_or(sb.min(n - 1))) };
        g.set_list_focus(focus.map(|k| k as i32).unwrap_or(-1));
        if strip {
            let z = s.show["zoom"].as_f64().unwrap_or(14.0).clamp(2.0, 80.0);
            g.set_zoom(z as f32);
            let (mw, ma, vh, ah, top) = (104.0, 84.0, 66.0, 38.0, 20.0);
            let ay = top + vh + 20.0;
            let mut x = 8.0;
            let mut rows_end: Vec<f64> = vec![];
            let mut pos = Vec::with_capacity(n);
            for q in &cues {
                if is_audio(q) && q["mode"].as_str() != Some("black") {
                    let w = (cue_len(q, def) * z).max(ma);
                    let r = rows_end.iter().position(|e| *e <= x).unwrap_or_else(|| {
                        rows_end.push(0.0);
                        rows_end.len() - 1
                    });
                    rows_end[r] = x + w + 3.0;
                    pos.push((x, ay + r as f64 * (ah + 4.0), w, ah));
                } else {
                    let w = (cue_span(q, def) * z).max(mw);
                    pos.push((x, top, w, vh));
                    x += w + 4.0;
                }
            }
            let h = ay + rows_end.len().max(1) as f64 * (ah + 4.0) + 6.0;
            let w = rows_end.iter().copied().fold(x, f64::max) + 60.0;
            let blks: Vec<StripBlk> = cues
                .iter()
                .enumerate()
                .map(|(k, q)| {
                    let p = pos[k];
                    let a = is_audio(q);
                    let src = q["src"].as_str().unwrap_or("");
                    let nm = if q["name"].as_str().unwrap_or("").is_empty() { src_label(src) } else { q["name"].as_str().unwrap().to_string() };
                    let is_live = live.is_some_and(|l| l.0 == k);
                    let aplay = s.au.iter().find(|x| x.3 == k);
                    let fill = if is_live {
                        live.map(|l| if l.3 > 0.0 { l.2 / l.3 } else { 0.0 }).unwrap_or(0.0)
                    } else if let Some(x) = aplay {
                        if x.2 > 0.0 { (x.1 - q["in"].as_f64().unwrap_or(0.0).max(0.0)) / cue_len(q, def) } else { 0.0 }
                    } else {
                        0.0
                    };
                    let ms = missing(q);
                    let endl = ENDS.iter().find(|e| Some(e.0) == q["end"].as_str()).map(|e| e.1).unwrap_or("");
                    let (sub, sub2) = if p.3 > 50.0 {
                        let sl = if src == "text" && q["text"].as_str().is_some_and(|t| !t.is_empty()) { format!("Testo: {}", q["text"].as_str().unwrap().lines().next().unwrap_or("")) } else { src_label(src) };
                        (format!("{}{}", if ms { "⚠ " } else { "" }, sl), format!("{} · in {}s · {}{}{}", fmt_t(cue_len(q, def)), num(&q["fi"]), endl, if q["audio"].as_bool() == Some(false) { " · muto" } else { "" }, match clipaud::mode(q) { 2 => " · no AR", 1 => " · FX audio", _ => "" }))
                    } else {
                        (String::new(), format!("{}{}{} · vol {}%", if ms { "⚠ " } else { "" }, fmt_t(cue_len(q, def)), if a && q["mode"].as_str() == Some("black") { " · a nero" } else { "" }, (q["vol"].as_f64().unwrap_or(1.0) * 100.0).round()))
                    };
                    StripBlk {
                        k: k as i32,
                        x: p.0 as f32,
                        y: p.1 as f32,
                        w: p.2 as f32,
                        h: p.3 as f32,
                        title: format!("{}{} · {}", if is_live { "▶ " } else { "" }, k + 1, nm).into(),
                        sub: sub.into(),
                        sub2: sub2.into(),
                        audio: a,
                        black: a && q["mode"].as_str() == Some("black"),
                        sel: s.ms.contains(&k),
                        sb: k == sb,
                        live: is_live,
                        aplay: aplay.is_some(),
                        miss: ms,
                        fill: fill.clamp(0.0, 1.0) as f32,
                    }
                })
                .collect();
            STRIP.with(|m| common::model_sync(m, blks));
            g.set_strip_w(w as f32);
            g.set_strip_h(h as f32);
            g.set_strip_ay(ay as f32);
            g.set_ph_x(match live.and_then(|l| pos.get(l.0).map(|p| (l, p))) {
                Some((l, p)) => {
                    let f = if l.3 > 0.0 { (l.2 / l.3).clamp(0.0, 1.0) } else { 0.0 };
                    (p.0 + f * p.2) as f32
                }
                None => -1.0,
            });
            // in vista: il cue in onda (o l'ultimo lanciato), se no lo standby
            g.set_strip_focus(focus.and_then(|t| pos.get(t)).map(|p| p.0 as f32).unwrap_or(-1.0));
            s.strip_pos = pos;
        }
        // in onda
        match live.and_then(|l| cues.get(l.0).map(|q| (l, q))) {
            Some((l, q)) => {
                g.set_has_live(true);
                g.set_now_name(format!("{} · {}", l.0 + 1, if q["name"].as_str().unwrap_or("").is_empty() { src_label(q["src"].as_str().unwrap_or("")) } else { q["name"].as_str().unwrap().to_string() }).into());
                g.set_now_sub(format!("CH{} · {}", l.1 + 1, src_label(q["src"].as_str().unwrap_or(""))).into());
                g.set_now_prog(if l.3 > 0.0 { (l.2 / l.3).clamp(0.0, 1.0) as f32 } else { 0.0 });
                let end = q["end"].as_str().unwrap_or("hold");
                g.set_now_rem(
                    (if l.4 { "IN PAUSA · ".to_string() } else { String::new() }
                        + &if end == "loop" { format!("{} · loop", fmt_t(l.2)) } else if l.3 > 0.0 { format!("−{}  /  {}", fmt_t(l.3 - l.2), fmt_t(l.3)) } else { format!("{} · fino al prossimo GO", fmt_t(l.2)) })
                        .into(),
                );
                g.set_paused(l.4);
            }
            None => {
                g.set_has_live(false);
                g.set_now_name("—".into());
                g.set_now_sub(SharedString::new());
                g.set_now_prog(0.0);
                g.set_now_rem(SharedString::new());
                g.set_paused(false);
            }
        }
        // cue audio che suonano
        g.set_au_on(!s.au.is_empty());
        g.set_au_line(
            s.au.iter()
                .map(|(n, p, d, _)| if *d > 0.0 { format!("♪ {n} {} / {}", fmt_t(*p), fmt_t(*d)) } else { format!("♪ {n} {}", fmt_t(*p)) })
                .collect::<Vec<_>>()
                .join("   ")
                .into(),
        );
        if live.is_none() && s.au_paused && !s.au.is_empty() {
            g.set_paused(true);
        }
        match cues.get(sb) {
            Some(q) => {
                g.set_next_name(format!("{} · {}", sb + 1, if q["name"].as_str().unwrap_or("").is_empty() { src_label(q["src"].as_str().unwrap_or("")) } else { q["name"].as_str().unwrap().to_string() }).into());
                // preload del motore: il file dello standby e' gia' aperto?
                let src = q["src"].as_str().unwrap_or("");
                let st = s.pre.as_ref().filter(|p| p.0 == src).map(|p| p.1.as_str()).unwrap_or("");
                let err = st.strip_prefix("errore: ");
                g.set_next_pre(match (st, err) {
                    ("pronto", _) => " · PRONTO",
                    ("carico", _) => " · APRO…",
                    (_, Some(e)) if e.contains("non trovato") => " · MANCA",
                    (_, Some(_)) => " · ERRORE",
                    _ => "",
                }.into());
                g.set_next_pre_bad(err.is_some());
                g.set_next_sub(match err {
                    Some(e) => format!("{} · {e}", src_label(src)),
                    None => format!("{} · entra in {}s", src_label(src), num(&q["fi"])),
                }.into());
            }
            None => {
                g.set_next_name(if n == 0 { "—".into() } else { "fine della scaletta".into() });
                g.set_next_sub(SharedString::new());
                g.set_next_pre(SharedString::new());
                g.set_next_pre_bad(false);
            }
        }
        // scaletta intera: rimanente dal cue in onda (o dallo standby)
        let lens: Vec<f64> = cues.iter().map(|q| cue_len(q, def)).collect();
        let tot: f64 = lens.iter().sum();
        let el: f64 = if let Some(l) = live {
            lens.iter().take(l.0).sum::<f64>() + l.2.min(lens.get(l.0).copied().unwrap_or(0.0))
        } else if let Some(k) = s.last_k {
            lens.iter().take((k + 1).min(n)).sum()
        } else {
            0.0
        };
        g.set_tot_rem(if n > 0 { fmt_t(tot - el).into() } else { "—".into() });
        g.set_tot_sub(if n > 0 { format!("trascorso {} · totale {} · {} cue", fmt_t(el), fmt_t(tot), n).into() } else { SharedString::new() });
        g.set_tot_prog(if tot > 0.0 { (el / tot).clamp(0.0, 1.0) as f32 } else { 0.0 });
        let pk = s.pick.filter(|k| *k < n && live.is_none_or(|l| l.0 != *k));
        g.set_play_label(if let Some(k) = pk { format!("▶ Play {}", k + 1).into() } else if live.is_some_and(|l| !l.4) { "PAUSA".into() } else { "▶ Play".into() });
        // editor
        let sel = s.show["sel"].as_i64().unwrap_or(-1);
        g.set_multi(s.ms.len() as i32);
        if editor {
            // sorgenti: generatori, file dei bin, quella del cue se e' altro
            let mut keys: Vec<String> = GENS.iter().map(|g| g.0.to_string()).collect();
            let mut labels: Vec<SharedString> = GENS.iter().map(|g| SharedString::from(g.1)).collect();
            for (nm, _) in bins::all_files() {
                keys.push(format!("m:{nm}"));
                labels.push(format!("File: {nm}").into());
            }
            for nm in abin::names() {
                keys.push(format!("a:{nm}"));
                labels.push(format!("♪ {nm}").into());
            }
            let cur = cues.get(sel.max(0) as usize).and_then(|q| q["src"].as_str()).unwrap_or("").to_string();
            if sel >= 0 && !keys.contains(&cur) {
                keys.push(cur.clone());
                labels.push(format!("{}{}", src_label(&cur), if missing(&cues[sel as usize]) { " (mancante)" } else { "" }).into());
            }
            g.set_src_opts(ModelRc::new(VecModel::from(labels)));
            let mut chs: Vec<SharedString> = vec!["Auto (alterna)".into()];
            chs.extend((0..nch).map(|i| SharedString::from(format!("CH{}", i + 1))));
            g.set_ch_opts(ModelRc::new(VecModel::from(chs)));
            match cues.get(sel.max(0) as usize).filter(|_| sel >= 0) {
                Some(q) => {
                    g.set_ed_k(sel as i32);
                    g.set_ed_name(q["name"].as_str().unwrap_or("").into());
                    g.set_ed_src(keys.iter().position(|k| *k == cur).unwrap_or(0) as i32);
                    g.set_ed_ch((q["ch"].as_i64().unwrap_or(-1) + 1).max(0) as i32);
                    g.set_ed_bus(BUSES.iter().position(|b| Some(b.0) == q["bus"].as_str()).unwrap_or(0) as i32);
                    g.set_ed_end(ENDS.iter().position(|e| Some(e.0) == q["end"].as_str()).unwrap_or(0) as i32);
                    g.set_ed_scene((q["scene"].as_i64().unwrap_or(-1) + 1) as i32);
                    for (k, f) in [("fi", 0), ("xo", 1), ("fo", 2), ("dur", 3), ("in", 4), ("out", 5)] {
                        let t: SharedString = num(&q[k]).into();
                        match f {
                            0 => g.set_ed_fi(t),
                            1 => g.set_ed_xo(t),
                            2 => g.set_ed_fo(t),
                            3 => g.set_ed_dur(t),
                            4 => g.set_ed_in(t),
                            _ => g.set_ed_out(t),
                        }
                    }
                    g.set_ed_op(q["op"].as_f64().unwrap_or(1.0) as f32);
                    g.set_ed_note(q["note"].as_str().unwrap_or("").into());
                    g.set_ed_text(q["text"].as_str().unwrap_or("").into());
                    g.set_ed_is_file(cur.starts_with("m:"));
                    g.set_ed_is_text(cur == "text");
                    g.set_ed_is_audio(is_audio(q));
                    g.set_ed_vol(num(&q["vol"]).into());
                    g.set_ed_amode(if q["mode"].as_str() == Some("black") { 1 } else { 0 });
                    g.set_ed_audio(if q["audio"].as_bool() == Some(false) { 1 } else { 0 });
                    g.set_ed_ar(clipaud::mode(q));
                    g.set_ed_aud(clipaud::model(1, q));
                }
                None => g.set_ed_k(-1),
            }
            s.src_keys = keys;
        }
    });
}

/// cue selezionati, in ordine
fn ms_list() -> Vec<usize> {
    ST.with(|s| {
        let s = s.borrow();
        let n = cues_len_of(&s.show);
        let mut v: Vec<usize> = s.ms.iter().copied().filter(|k| *k < n).collect();
        if v.is_empty() {
            if let Some(k) = s.show["sel"].as_i64().filter(|k| *k >= 0 && (*k as usize) < n) {
                v.push(k as usize);
            }
        }
        v
    })
}

fn cues_len_of(show: &Value) -> usize {
    show["cues"].as_array().map(|a| a.len()).unwrap_or(0)
}

fn fade_time() -> f64 {
    cur_ui().map(|u| u.global::<Mix>().get_fade_time() as f64).unwrap_or(2.0)
}

/// lancia il cue k (showFire della v8)
fn fire(k: usize) {
    let n = cues_len();
    if n == 0 {
        toast("Scaletta vuota".into());
        return;
    }
    if k >= n {
        toast("Fine della scaletta".into());
        return;
    }
    if ST.with(|s| missing(&s.borrow().show["cues"][k])) {
        let nm = ST.with(|s| s.borrow().show["cues"][k]["src"].as_str().unwrap_or("").trim_start_matches("m:").trim_start_matches("a:").to_string());
        toast(format!("Cue {}: il file \"{nm}\" non è caricato. Importalo e riprova.", k + 1));
        ST.with(|s| s.borrow_mut().show["sb"] = json!(k + 1));
        engine::send(json!({ "cmd": "cue.goto", "i": k + 1 }));
        push(false);
        return;
    }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.pick = None;
        s.last_k = Some(k);
        s.show["sb"] = json!(k + 1);
    });
    engine::send(json!({ "cmd": "cue.go", "i": k }));
    push(false);
}

pub fn go() {
    let sb = ST.with(|s| s.borrow().show["sb"].as_u64().unwrap_or(0) as usize);
    fire(sb);
}

pub fn next() {
    let k = ST.with(|s| {
        let s = s.borrow();
        s.last_k.map(|k| k + 1).unwrap_or(s.show["sb"].as_u64().unwrap_or(0) as usize)
    });
    fire(k);
}

pub fn prev() {
    let k = ST.with(|s| {
        let s = s.borrow();
        s.last_k.unwrap_or(s.show["sb"].as_u64().unwrap_or(0) as usize).saturating_sub(1)
    });
    fire(k);
}

pub fn first() {
    if cues_len() == 0 {
        toast("Scaletta vuota".into());
        return;
    }
    let d = fade_time();
    engine::send(json!({ "cmd": "panic", "t": d }));
    engine::send(json!({ "cmd": "cue.goto", "i": 0 }));
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.show["sb"] = json!(0);
        s.last_k = None;
        s.live = None;
    });
    push(false);
    toast(format!("A nero in {d} s · cue 1 in standby, premi GO"));
}

pub fn play_pause() {
    let (pick, live) = ST.with(|s| {
        let s = s.borrow();
        (s.pick, s.live)
    });
    if let Some(k) = pick.filter(|k| live.is_none_or(|l| l.0 != *k)) {
        fire(k);
        return;
    }
    if live.is_none() {
        go();
        return;
    }
    engine::send(json!({ "cmd": "cue.pause" }));
}

pub fn end_cue() {
    let (live, n) = ST.with(|s| {
        let s = s.borrow();
        (s.live, cues_len_of(&s.show))
    });
    let Some(l) = live else {
        toast("Nessun cue in onda".into());
        return;
    };
    engine::send(json!({ "cmd": "cue.end" }));
    let fo = ST.with(|s| s.borrow().show["cues"][l.0]["fo"].as_f64().unwrap_or(2.0));
    let nx = l.0 + 1;
    ST.with(|s| s.borrow_mut().show["sb"] = json!(nx.min(n)));
    engine::send(json!({ "cmd": "cue.goto", "i": nx.min(n) }));
    push(false);
    let nn = ST.with(|s| s.borrow().show["cues"].get(nx).map(|q| q["name"].as_str().unwrap_or("").to_string()));
    toast(format!("Cue {} a nero in {} s · {}", l.0 + 1, fo, match nn { Some(nm) => format!("pronto: {} · {nm}", nx + 1), None => "fine scaletta".into() }));
}

pub fn panic() {
    let d = fade_time();
    engine::send(json!({ "cmd": "panic", "t": d }));
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.live = None;
        s.last_k = None;
    });
    push(false);
    toast(format!("Tutto a nero in {d} s"));
}

fn set_sb(k: usize) {
    let n = cues_len();
    let k = k.min(n);
    ST.with(|s| s.borrow_mut().show["sb"] = json!(k));
    engine::send(json!({ "cmd": "cue.goto", "i": k }));
    crate::undo::mark();
    store();
    push(false);
}

/// inserisce dopo il selezionato (showInsert della v8)
fn insert(mut qs: Vec<Value>) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let n = cues_len_of(&s.show);
        let at = s.show["sel"].as_i64().filter(|k| *k >= 0 && (*k as usize) < n).map(|k| k as usize + 1).unwrap_or(n);
        for q in qs.iter_mut() {
            let id = s.show["nid"].as_i64().unwrap_or(100) + 1;
            s.show["nid"] = json!(id);
            q["id"] = json!(id);
        }
        let m = qs.len();
        let cues = s.show["cues"].as_array_mut().unwrap();
        for (j, q) in qs.into_iter().enumerate() {
            cues.insert(at + j, q);
        }
        let sb = s.show["sb"].as_u64().unwrap_or(0) as usize;
        if sb > at || (sb == at && n > 0 && at < n) {
            if sb > at {
                s.show["sb"] = json!(sb + m);
            }
        }
        s.show["sel"] = json!(at);
        s.ms = (at..at + m).collect();
        s.anchor = Some(at);
    });
    changed(true);
}

fn wire(ui: &AppWindow) {
    let g = ui.global::<Sh>();
    g.on_go(go);
    g.on_next_go(next);
    g.on_prev_go(prev);
    g.on_first(first);
    g.on_play(play_pause);
    g.on_end_cue(end_cue);
    g.on_panic(panic);
    g.on_sb_move(|d| {
        let sb = ST.with(|s| s.borrow().show["sb"].as_i64().unwrap_or(0));
        set_sb((sb + d as i64).max(0) as usize);
    });
    g.on_seek(|f| engine::send(json!({ "cmd": "cue.seek", "f": f })));
    g.on_select(|k, ctrl, shift| {
        let k = k.max(0) as usize;
        ST.with(|s| {
            let mut s = s.borrow_mut();
            s.pick = Some(k);
            if shift {
                let a = s.anchor.unwrap_or(k);
                if !ctrl {
                    s.ms.clear();
                }
                for j in a.min(k)..=a.max(k) {
                    s.ms.insert(j);
                }
                s.show["sel"] = json!(k);
            } else if ctrl {
                if s.ms.contains(&k) && s.ms.len() > 1 {
                    s.ms.remove(&k);
                    if s.show["sel"].as_u64() == Some(k as u64) {
                        let f = s.ms.iter().next().copied().unwrap_or(k);
                        s.show["sel"] = json!(f);
                    }
                } else {
                    s.ms.insert(k);
                    s.show["sel"] = json!(k);
                }
                s.anchor = Some(k);
            } else {
                s.ms.clear();
                s.ms.insert(k);
                s.show["sel"] = json!(k);
                s.anchor = Some(k);
            }
        });
        push(true);
    });
    g.on_standby(|k| set_sb(k.max(0) as usize));
    g.on_set_exp(|k, on| {
        ST.with(|s| s.borrow_mut().show["cues"][k.max(0) as usize]["exp"] = json!(on));
        changed(false);
    });
    g.on_add(|| {
        // newCue della v8: la sorgente del canale selezionato
        let src = cur_ui().map(|u| {
            let m = u.global::<Mix>();
            let i = m.get_sel_ch().max(0) as usize;
            crate::mixer_ui::with(|mx| mx.chans.get(i).map(|c| c.src.clone())).unwrap_or_default()
        }).unwrap_or_default();
        let src = if src.is_empty() { "black".to_string() } else if let Some(p) = src.strip_prefix("m:") { format!("m:{}", std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(p.into())) } else { src };
        insert(vec![new_cue(0, &src)]);
    });
    g.on_import(|| {
        let Some(ui) = cur_ui() else { return };
        let all: Vec<&str> = bins::VIDEO_EXT.iter().chain(bins::IMAGE_EXT.iter()).copied().collect();
        let Some(files) = rfd::FileDialog::new().set_title("Video per la scaletta: ognuno diventa un cue").add_filter("Video e immagini", &all).pick_files() else { return };
        let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
        let mut qs = vec![];
        for f in files {
            let p = f.to_string_lossy().replace('\\', "/");
            bins::add(i, &p);
            let nm = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let mut q = new_cue(0, &format!("m:{nm}"));
            q["name"] = json!(std::path::Path::new(&nm).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
            qs.push(q);
        }
        let n = qs.len();
        insert(qs);
        crate::common::info(&ui, format!("{n} cue dai file (file in CH{})", i + 1));
    });
    // + Cue audio: i file audio scelti diventano cue (cueFromAudio della v8)
    g.on_add_audio(|| {
        let names = abin::pick("Audio per la scaletta: ognuno diventa un cue", true);
        let qs: Vec<Value> = names
            .iter()
            .map(|nm| {
                let mut q = new_cue(0, &format!("a:{nm}"));
                for (k, v) in [("name", json!(abin::stem(nm))), ("mode", json!("over")), ("vol", json!(1)), ("fi", json!(1)), ("xo", json!(-1)), ("end", json!("hold")), ("fo", json!(2)), ("ch", json!(-1))] {
                    q[k] = v;
                }
                q
            })
            .collect();
        let n = qs.len();
        if n == 0 {
            return;
        }
        insert(qs);
        toast(if n == 1 { format!("Cue audio: {}", names[0]) } else { format!("{n} cue audio") });
    });
    // Sfuma audio: tutti i cue audio a zero
    g.on_audio_stop(|| {
        engine::send(json!({ "cmd": "audio.stop", "t": fade_time() }));
    });
    g.on_from_files(|| {
        let used: Vec<String> = ST.with(|s| s.borrow().show["cues"].as_array().map(|a| a.iter().filter_map(|q| q["src"].as_str().map(String::from)).collect()).unwrap_or_default());
        let qs: Vec<Value> = bins::all_files()
            .into_iter()
            .filter(|(nm, _)| !used.contains(&format!("m:{nm}")))
            .map(|(nm, _)| {
                let mut q = new_cue(0, &format!("m:{nm}"));
                q["name"] = json!(std::path::Path::new(&nm).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                q
            })
            .collect();
        let n = qs.len();
        if n == 0 {
            toast("Nessun file nuovo: importa i video in un canale".into());
            return;
        }
        insert(qs);
        toast(format!("{n} cue creati dai file caricati"));
    });
    // Sostituisci file del cue: il file va nel bin del canale selezionato
    g.on_replace(|| {
        let Some(ui) = cur_ui() else { return };
        let Some(k) = ST.with(|s| s.borrow().show["sel"].as_i64()).filter(|&k| k >= 0).map(|k| k as usize) else { return };
        if ST.with(|s| is_audio(&s.borrow().show["cues"][k])) {
            let Some(nm) = abin::pick("Nuovo file audio del cue", false).pop() else { return };
            ST.with(|s| s.borrow_mut().show["cues"][k]["src"] = json!(format!("a:{nm}")));
            changed(true);
            return;
        }
        let all: Vec<&str> = bins::VIDEO_EXT.iter().chain(bins::IMAGE_EXT.iter()).copied().collect();
        let Some(f) = rfd::FileDialog::new().set_title("Nuovo file del cue").add_filter("Video e immagini", &all).pick_file() else { return };
        let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
        bins::add(i, &f.to_string_lossy().replace('\\', "/"));
        let nm = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        ST.with(|s| {
            let mut s = s.borrow_mut();
            let q = &mut s.show["cues"][k];
            q["src"] = json!(format!("m:{nm}"));
            if q["name"].as_str().unwrap_or("").is_empty() {
                q["name"] = json!(std::path::Path::new(&nm).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
            }
        });
        changed(true);
    });
    // Ricarica file mancanti: i cue ritrovano i file dal nome
    g.on_check(|| {
        let Some(ui) = cur_ui() else { return };
        let g = ui.global::<Sh>();
        if g.get_check_running() {
            return;
        }
        // la scaletta com'e' adesso, poi la verifica nel motore (check.rs del motore)
        send_engine();
        crate::engine::send(json!({ "cmd": "show.check" }));
        g.set_check_open(true);
        g.set_check_running(true);
        g.set_check_bad(false);
        g.set_check_head("Verifico i file della scaletta e delle timeline…".into());
        g.set_check_rows(ModelRc::new(VecModel::from(Vec::<CheckRow>::new())));
    });
    g.on_relink(|| {
        let Some(ui) = cur_ui() else { return };
        let all: Vec<&str> = bins::VIDEO_EXT.iter().chain(bins::IMAGE_EXT.iter()).chain(abin::AUDIO_EXT.iter()).copied().collect();
        let Some(files) = rfd::FileDialog::new().set_title("File dello spettacolo: i cue li ritrovano dal nome").add_filter("Video, immagini e audio", &all).pick_files() else { return };
        let want = |pre: &str| -> Vec<String> { ST.with(|s| s.borrow().show["cues"].as_array().map(|a| a.iter().filter(|q| missing(q)).filter_map(|q| q["src"].as_str().and_then(|x| x.strip_prefix(pre)).map(String::from)).collect()).unwrap_or_default()) };
        let (wv, wa) = (want("m:"), want("a:"));
        let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
        let mut linked = 0;
        for f in files {
            let nm = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if wv.contains(&nm) {
                bins::add(i, &f.to_string_lossy().replace('\\', "/"));
                linked += 1;
            } else if wa.contains(&nm) {
                abin::add(&f.to_string_lossy());
                linked += 1;
            }
        }
        toast(if linked > 0 { format!("{linked} file ricollegati ai cue") } else { "Nessun file corrisponde ai cue mancanti: i nomi devono essere uguali".into() });
        changed(true);
    });
    // Usa lo stile di CHn: lo stile del testo del canale selezionato (senza il testo)
    g.on_style_from_ch(|| {
        let Some(ui) = cur_ui() else { return };
        let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
        let mut st = crate::mixer_ui::with(|m| m.chans.get(i).map(|c| c.txt.clone())).unwrap_or(Value::Null);
        if !st.is_object() {
            toast(format!("CH{} non ha uno stile di testo", i + 1));
            return;
        }
        st.as_object_mut().unwrap().remove("t");
        let Some(k) = ST.with(|s| s.borrow().show["sel"].as_i64()).filter(|&k| k >= 0).map(|k| k as usize) else { return };
        ST.with(|s| s.borrow_mut().show["cues"][k]["tsty"] = st);
        toast(format!("Stile del testo preso da CH{}", i + 1));
        changed(true);
    });
    // Solo questi nell'export: Exp spuntato solo sui cue selezionati
    g.on_exp_only(|| {
        let l = ms_list();
        ST.with(|s| {
            let mut s = s.borrow_mut();
            if let Some(a) = s.show["cues"].as_array_mut() {
                for (k, q) in a.iter_mut().enumerate() {
                    q["exp"] = json!(l.contains(&k));
                }
            }
        });
        toast(format!("{} cue nell'export", l.len()));
        changed(true);
    });
    g.on_dup(|| {
        let l = ms_list();
        if l.is_empty() {
            return;
        }
        let cp: Vec<Value> = ST.with(|s| l.iter().map(|k| {
            let mut q = s.borrow().show["cues"][*k].clone();
            q["name"] = json!(format!("{} copia", if q["name"].as_str().unwrap_or("").is_empty() { "Cue" } else { q["name"].as_str().unwrap() }));
            q
        }).collect());
        ST.with(|s| s.borrow_mut().show["sel"] = json!(*l.last().unwrap()));
        insert(cp);
    });
    g.on_del(|| {
        let l = ms_list();
        if l.is_empty() {
            return;
        }
        ST.with(|s| {
            let mut s = s.borrow_mut();
            let sb = s.show["sb"].as_u64().unwrap_or(0) as usize;
            let nsb = (0..sb).filter(|j| !l.contains(j)).count();
            let cues = s.show["cues"].as_array_mut().unwrap();
            for k in l.iter().rev() {
                cues.remove(*k);
            }
            let n = cues.len();
            s.show["sb"] = json!(nsb);
            s.show["sel"] = json!(if n == 0 { -1 } else { l[0].min(n - 1) as i64 });
            s.ms.clear();
            if n > 0 {
                s.ms.insert(l[0].min(n - 1));
            }
            s.live = None;
            s.last_k = None;
        });
        changed(true);
        if l.len() > 1 {
            toast(format!("{} cue eliminati", l.len()));
        }
    });
    g.on_move_sel(|d| {
        let l = ms_list();
        let (Some(i0), Some(i1)) = (l.first().copied(), l.last().copied()) else { return };
        let to = if d < 0 { i0.saturating_sub(1) } else { i1 + 2 };
        move_set(&l, to);
    });
    // trascinamento (lista e striscia): il cue preso, o tutti i selezionati se e' tra quelli
    g.on_move_to(|k, to| {
        if k < 0 || to < 0 {
            return;
        }
        let k = k as usize;
        let l = ms_list();
        let items = if l.contains(&k) { l } else { vec![k] };
        move_set(&items, to as usize);
    });
    g.on_strip_hover(|k, x| {
        let x = x as f64;
        let (to, mx) = ST.with(|s| {
            let s = s.borrow();
            let pos = &s.strip_pos;
            let n = pos.len();
            let k = k.max(0) as usize;
            // il cue sotto il puntatore nella fila del cue preso (o in un'altra se li' non c'e')
            let row = pos.get(k).map(|p| p.1).unwrap_or(0.0);
            let hit = (0..n).find(|j| pos[*j].1 == row && x >= pos[*j].0 && x <= pos[*j].0 + pos[*j].2).or_else(|| (0..n).find(|j| x >= pos[*j].0 && x <= pos[*j].0 + pos[*j].2));
            match hit {
                Some(j) => {
                    let after = x > pos[j].0 + pos[j].2 / 2.0;
                    (j + after as usize, if after { pos[j].0 + pos[j].2 + 2.0 } else { pos[j].0 - 2.0 })
                }
                None => {
                    // fuori dai cue: in fondo se oltre l'ultimo, se no davanti al primo cue dopo x
                    match (0..n).filter(|j| pos[*j].1 == row).find(|j| pos[*j].0 > x) {
                        Some(j) => (j, pos[j].0 - 2.0),
                        None => (n, pos.iter().map(|p| p.0 + p.2).fold(0.0, f64::max) + 2.0),
                    }
                }
            }
        });
        if let Some(ui) = cur_ui() {
            let g = ui.global::<Sh>();
            g.set_drop_to(to as i32);
            g.set_mark_x(mx as f32);
        }
    });
    g.on_make_player(|| {
        if let Some(ui) = cur_ui() {
            crate::player::make(&ui);
        }
    });
    g.on_set_view(|on| {
        ST.with(|s| s.borrow_mut().show["view"] = json!(if on { "strip" } else { "list" }));
        crate::undo::mark();
        store();
        push(false);
    });
    g.on_set_follow(|on| {
        ST.with(|s| s.borrow_mut().show["follow"] = json!(on));
        crate::undo::mark();
        store();
        push(false);
    });
    g.on_set_zoom(|z| {
        ST.with(|s| s.borrow_mut().show["zoom"] = json!((z as f64).clamp(2.0, 80.0).round()));
        crate::undo::mark();
        store();
        push(false);
    });
    g.on_sel_all(|| {
        ST.with(|s| {
            let mut s = s.borrow_mut();
            let n = cues_len_of(&s.show);
            s.ms = (0..n).collect();
            if s.show["sel"].as_i64().unwrap_or(-1) < 0 && n > 0 {
                s.show["sel"] = json!(0);
            }
        });
        push(true);
    });
    g.on_sel_none(|| {
        ST.with(|s| {
            let mut s = s.borrow_mut();
            s.ms.clear();
            if let Some(k) = s.show["sel"].as_i64().filter(|k| *k >= 0) {
                s.ms.insert(k as usize);
            }
        });
        push(true);
    });
    g.on_chain(|all| {
        let l = ms_list();
        ST.with(|s| {
            let mut s = s.borrow_mut();
            for (j, k) in l.iter().enumerate() {
                if all || j + 1 < l.len() {
                    s.show["cues"][*k]["end"] = json!("next");
                }
            }
        });
        changed(true);
    });
    // campi dell'editor: valgono per tutti i cue selezionati
    g.on_ed_str(|key, v| {
        let l = ms_list();
        let key = key.to_string();
        ST.with(|s| {
            let mut s = s.borrow_mut();
            for k in &l {
                s.show["cues"][*k][key.as_str()] = json!(v.as_str());
            }
        });
        changed(false);
    });
    g.on_ed_num(|key, v| {
        let Ok(x) = v.replace(',', ".").trim().parse::<f64>() else { return };
        let l = ms_list();
        let key = key.to_string();
        let x = match key.as_str() {
            "xo" => x.max(-1.0),
            "op" => x.clamp(0.0, 1.0),
            "vol" => x.clamp(0.0, 2.0),
            _ => x.max(0.0),
        };
        ST.with(|s| {
            let mut s = s.borrow_mut();
            for k in &l {
                s.show["cues"][*k][key.as_str()] = json!(x);
                if key == "in" {
                    let o = s.show["cues"][*k]["out"].as_f64().unwrap_or(0.0);
                    if o > 0.0 && o <= x {
                        s.show["cues"][*k]["out"] = json!(0);
                    }
                }
            }
        });
        changed(false);
    });
    // FX audio del cue (tutti i cue selezionati che li hanno)
    g.on_aud_band(|k, b| clip_aud_edit(k, Some(b.max(0) as usize), None));
    g.on_aud_amount(|k, v| clip_aud_edit(k, None, Some(v as f64)));
    g.on_ed_idx(|key, i| {
        let l = ms_list();
        let i = i.max(0) as usize;
        let v: Value = match key.as_str() {
            "src" => json!(ST.with(|s| s.borrow().src_keys.get(i).cloned()).unwrap_or_else(|| "black".into())),
            "ch" => json!(i as i64 - 1),
            "bus" => json!(BUSES.get(i).map(|b| b.0).unwrap_or("T")),
            "end" => json!(ENDS.get(i).map(|e| e.0).unwrap_or("hold")),
            "scene" => json!(i as i64 - 1),
            "mode" => json!(if i == 1 { "black" } else { "over" }),
            // audio del video (motore: Chan::clip_mute)
            "audio" => json!(i == 0),
            // audioreattivita': come il canale, FX audio del cue, no (motore: clip_aud / clip_aud_off)
            "ar" => {
                ST.with(|s| {
                    let mut s = s.borrow_mut();
                    for k in &l {
                        let ch = s.show["cues"][*k]["ch"].as_i64().filter(|c| *c >= 0).map(|c| c as usize);
                        clipaud::set_mode(&mut s.show["cues"][*k], i as i32, ch);
                    }
                });
                changed(true);
                return;
            }
            _ => return,
        };
        let key = key.to_string();
        ST.with(|s| {
            let mut s = s.borrow_mut();
            for k in &l {
                s.show["cues"][*k][key.as_str()] = v.clone();
            }
        });
        changed(key == "src");
    });
    // inizio / fine = posizione del cue in onda (deve essere questo)
    g.on_io_set(|which| {
        let Some(k) = ST.with(|s| s.borrow().show["sel"].as_i64()).filter(|k| *k >= 0).map(|k| k as usize) else { return };
        let live = ST.with(|s| s.borrow().live);
        let Some(l) = live.filter(|l| l.0 == k) else {
            toast("La posizione si prende dal cue in onda: lancia prima questo cue".into());
            return;
        };
        let pos = crate::mixer_ui::with(|m| m.chans.get(l.1).map(|c| c.pos)).unwrap_or(0.0);
        let t = (pos * 100.0).round() / 100.0;
        ST.with(|s| {
            let mut s = s.borrow_mut();
            let q = &mut s.show["cues"][k];
            match which {
                0 => {
                    q["in"] = json!(t);
                    if q["out"].as_f64().unwrap_or(0.0) > 0.0 && q["out"].as_f64().unwrap_or(0.0) <= t {
                        q["out"] = json!(0);
                    }
                }
                1 => {
                    if t <= q["in"].as_f64().unwrap_or(0.0) {
                        return;
                    }
                    q["out"] = json!(t);
                }
                _ => {
                    q["in"] = json!(0);
                    q["out"] = json!(0);
                }
            }
        });
        changed(true);
    });
    // imposta per tutti i cue (campi vuoti: restano come sono)
    g.on_all_apply(|fi, fo, xo, end| {
        let p = |t: &str| t.replace(',', ".").trim().parse::<f64>().ok();
        let (fi, fo, xo) = (p(&fi), p(&fo), p(&xo));
        let end = ENDS.get((end - 1).max(-1) as usize).filter(|_| end > 0).map(|e| e.0);
        if fi.is_none() && fo.is_none() && xo.is_none() && end.is_none() {
            toast("Compila almeno un campo".into());
            return;
        }
        ST.with(|s| {
            let mut s = s.borrow_mut();
            for q in s.show["cues"].as_array_mut().unwrap() {
                if let Some(x) = fi {
                    q["fi"] = json!(x.max(0.0));
                }
                if let Some(x) = fo {
                    q["fo"] = json!(x.max(0.0));
                }
                if let Some(x) = xo {
                    q["xo"] = json!(x.max(-1.0));
                }
                if let Some(e) = end {
                    q["end"] = json!(e);
                }
            }
        });
        changed(true);
        toast("Impostato per tutti i cue".into());
    });
    // cue di testo da elenco: ogni blocco separato da una riga vuota diventa un cue
    g.on_bulk_text(|raw, style| {
        // stili della v8 (TPRE) sopra il testo di base, oppure quello del canale selezionato
        let base = json!({ "font": "Inter", "w": 700, "size": 6, "lh": 1.2, "col": "#ffffff", "ol": 0, "olc": "#000000", "bg": "none", "bgc": "#000000", "align": "center", "valign": "middle", "anim": "none", "up": false });
        let pre = match style {
            0 => json!({ "font": "Inter", "w": 700, "size": 5.5, "align": "center", "valign": "bottom", "anim": "none", "ol": 6, "olc": "#000000", "up": false, "bg": "none", "lh": 1.2 }),
            1 => json!({ "font": "Bebas Neue", "w": 400, "size": 16, "align": "center", "valign": "middle", "anim": "none", "ol": 0, "up": true, "bg": "none", "lh": 1.05 }),
            2 => json!({ "font": "Barlow Condensed", "w": 700, "size": 7, "valign": "bottom", "anim": "crawl", "bg": "band", "bgc": "#000000", "ol": 0, "up": false }),
            _ => {
                let i = cur_ui().map(|u| u.global::<Mix>().get_sel_ch().max(0) as usize).unwrap_or(0);
                let mut t = crate::mixer_ui::with(|m| m.chans.get(i).map(|c| c.txt.clone())).unwrap_or(Value::Null);
                if let Some(o) = t.as_object_mut() {
                    o.remove("t");
                }
                t
            }
        };
        let mut sty = base;
        for (k, v) in pre.as_object().into_iter().flatten() {
            sty[k] = v.clone();
        }
        let blocks: Vec<String> = raw.replace("\r\n", "\n").split("\n\n").map(|b| b.trim().to_string()).filter(|b| !b.is_empty()).collect();
        if blocks.is_empty() {
            toast("Scrivi o incolla il testo: un cue per ogni blocco separato da una riga vuota".into());
            return;
        }
        let qs: Vec<Value> = blocks.iter().map(|b| {
            let mut q = new_cue(0, "text");
            q["text"] = json!(b);
            q["tsty"] = sty.clone();
            q["name"] = json!(b.lines().next().unwrap_or("").chars().take(32).collect::<String>());
            q["fi"] = json!(0.4);
            q["xo"] = json!(0.4);
            q["end"] = json!("hold");
            q
        }).collect();
        let n = qs.len();
        insert(qs);
        toast(format!("{n} cue di testo creati"));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaletta_di_prova_e_campi_mancanti() {
        let d = def_show();
        assert_eq!(d["cues"].as_array().unwrap().len(), 4);
        assert_eq!(d["cues"][1]["end"], "next");
        let f = fix_show(&json!({ "cues": [{ "name": "solo nome" }, null], "sb": 1 }));
        assert_eq!(f["cues"].as_array().unwrap().len(), 1);
        assert_eq!(f["cues"][0]["fi"], 2);
        assert_eq!(f["cues"][0]["name"], "solo nome");
        assert_eq!(f["sb"], 1);
        assert_eq!(src_label("m:C:/x/clip.mp4"), "clip.mp4");
        assert_eq!(src_label("plasma"), "Plasma");
        assert_eq!(cue_len(&json!({ "dur": 0, "in": 2, "out": 7, "end": "hold" }), 8.0), 5.0);
    }
}
