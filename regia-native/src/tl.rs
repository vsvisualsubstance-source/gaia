//! Timeline della Regia Standalone (10/12/2026, docs/regia-standalone.md), come la Regia v8.
//!
//! L'oggetto `tl` della v8 sta qui (dur, bpm, snap, zoom, loop, la, lb, follow, fromShow, nid,
//! tracks). Tracce: clip (una per canale), automazione (xf, master, ch.N.parametro), cue (scene),
//! audio (file della bin audio, abin.rs: li suona il motore col loro inviluppo e volume). Il trasporto e
//! l'esecuzione sono del motore (`vtl.*`, video-engine/src/engine/vtl.rs): qui il disegno (righe,
//! clip, punti, righello nel global Tl), il mouse (stesso hit test del canvas della v8), l'ispettore,
//! "Da scaletta".
//!
//! In cima la traccia "Nero" (11/12/2026, solo Standalone: la v8 la ignora): blocchi che portano
//! a nero tutta l'uscita video, per i tratti di sola musica. Le clip video hanno "audio" (audio del
//! video) e "ar" (audioreattiva), di base accesi.

use crate::{AppWindow, Tl, TlBox, TlKey, TlRow, TlTick, abin, bins, catalogo, clipaud, engine, mixer::FX, mixer_ui, show};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

pub const TLH: f64 = 150.0; // colonna dei nomi
pub const TLR: f64 = 26.0; // righello
fn row_h(ty: &str) -> f64 {
    match ty {
        "clip" => 46.0,
        "auto" => 64.0,
        "cue" => 30.0,
        "black" => 36.0,
        _ => 54.0,
    }
}
const SNAPS: [&str; 6] = ["off", "q", "beat", "bar", "s05", "s1"];
const MODES: [&str; 3] = ["linear", "smooth", "step"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sel {
    None,
    Item(usize, usize),
    Key(usize, usize),
}

#[derive(Clone, Debug)]
enum Drag {
    Scrub,
    Loop(f64),
    Clip { tr: usize, k: usize, part: u8, x0: f64, t0: f64, d0: f64, in0: f64 },
    Key { tr: usize, k: usize },
    Cue { tr: usize, k: usize, x0: f64, t0: f64 },
}

struct St {
    tl: Value,
    sel: Sel,
    track: Option<usize>,
    /// dal motore
    t: f64,
    playing: bool,
    /// stato Ableton Link dal motore (vtl.link)
    link: Value,
    /// la timeline segue l'orologio dello show (vtl.follow)
    follow: bool,
    /// set appena aperto: i canali che deve avere il motore. Finche' lo stato dice ancora quelli
    /// di prima (per al massimo 5 s) le tracce non si sistemano, se no si perderebbero le clip
    /// dei canali in piu'
    expect: Option<(usize, std::time::Instant)>,
    armed: bool,
    sx: f64,
    view_w: f64,
    drag: Option<Drag>,
    sig: String,
    /// parametri delle corsie (percorso, nome, min, max, default)
    lpar: Vec<(String, String, f64, f64, f64)>,
}

impl Default for St {
    fn default() -> Self {
        Self { tl: def_tl(), sel: Sel::None, track: None, t: 0.0, playing: false, link: Value::Null, follow: false, expect: None, armed: false, sx: 0.0, view_w: 800.0, drag: None, sig: String::new(), lpar: Vec::new() }
    }
}

thread_local! {
    static ST: RefCell<St> = RefCell::new(St::default());
    static UIW: RefCell<Option<slint::Weak<AppWindow>>> = const { RefCell::new(None) };
    /// durate dei file audio misurate dal motore (percorso -> s; 0 = non si apre)
    static DURS: RefCell<std::collections::HashMap<String, f64>> = RefCell::new(std::collections::HashMap::new());
    /// file di cui si e' gia' chiesta la durata
    static ASKED: RefCell<std::collections::HashSet<String>> = RefCell::new(std::collections::HashSet::new());
}

thread_local! {
    // forma d'onda dei file audio dal motore (`peaks`): percorso -> (picchi al secondo, picchi 0-255)
    static PEAKS: RefCell<std::collections::HashMap<String, (f64, Vec<u8>)>> = RefCell::new(std::collections::HashMap::new());
    static PK_ASKED: RefCell<std::collections::HashSet<String>> = RefCell::new(std::collections::HashSet::new());
}

/// risposta del motore a `peaks`
pub fn on_peaks(v: &Value) {
    let (Some(p), Some(h)) = (v["path"].as_str(), v["hex"].as_str()) else { return };
    let pps = v["pps"].as_f64().unwrap_or(50.0).max(1.0);
    let mut b: Vec<u8> = (0..h.len() / 2).filter_map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()).collect();
    // normalizzata sul picco del file (un file registrato basso si legge lo stesso)
    let mx = b.iter().copied().max().unwrap_or(0).max(8) as u32;
    for x in b.iter_mut() {
        *x = (*x as u32 * 255 / mx).min(255) as u8;
    }
    PEAKS.with(|m| m.borrow_mut().insert(p.to_string(), (pps, b)));
    push();
}

/// forma d'onda di una clip audio, in pixel della clip (larga w, alta h): solo la parte visibile
/// [x0, x1]; `inn` = punto di ingresso nel file, `z` = pixel al secondo. "" se non c'e' ancora.
fn wave_path(path: &str, inn: f64, z: f64, w: f64, h: f64, x0: f64, x1: f64) -> String {
    let got = PEAKS.with(|m| m.borrow().get(path).map(|(pps, b)| (*pps, b.clone())));
    let Some((pps, b)) = got else {
        if PK_ASKED.with(|a| a.borrow_mut().insert(path.to_string())) {
            engine::send_quiet(json!({ "cmd": "peaks", "path": path }));
        }
        return String::new();
    };
    if b.is_empty() || w < 2.0 || h < 6.0 {
        return String::new();
    }
    let (x0, x1) = (x0.max(0.0), x1.min(w));
    if x1 - x0 < 1.0 {
        return String::new();
    }
    let mid = h / 2.0;
    let amp = h / 2.0 - 2.0;
    let step = 2.0;
    let mut top = Vec::new();
    let mut x = x0;
    while x <= x1 {
        // picco massimo fra x e x+step (se lo zoom stringe, piu' picchi in un pixel)
        let (ta, tb) = (inn + x / z, inn + (x + step) / z);
        let (ia, ib) = ((ta * pps) as usize, ((tb * pps).ceil() as usize).max((ta * pps) as usize + 1));
        let pk = b.get(ia.min(b.len())..ib.min(b.len())).and_then(|s| s.iter().max().copied()).unwrap_or(0);
        top.push((x, (pk as f64 / 255.0).sqrt() * amp));
        x += step;
    }
    let mut s = String::new();
    for (i, (x, a)) in top.iter().enumerate() {
        s.push_str(&format!("{}{:.1} {:.1} ", if i == 0 { "M " } else { "L " }, x, mid - a));
    }
    for (x, a) in top.iter().rev() {
        s.push_str(&format!("L {:.1} {:.1} ", x, mid + a));
    }
    s.push('Z');
    s
}

/// chiede al motore la durata di un file audio (una volta)
fn ask_dur(p: &str) {
    if ASKED.with(|a| a.borrow_mut().insert(p.to_string())) {
        engine::send_quiet(json!({ "cmd": "probe", "path": p }));
    }
}

/// player bloccato: la timeline si suona (play, pausa, stop) ma non si modifica
fn read_only() -> bool {
    crate::player::locked()
}

fn cur_ui() -> Option<AppWindow> {
    UIW.with(|w| w.borrow().as_ref().and_then(|w| w.upgrade()))
}

/// la timeline di prova della v8 (defTL)
pub fn def_tl() -> Value {
    json!({ "dur": 60, "bpm": 120, "snap": "beat", "zoom": 14, "loop": false, "la": 0, "lb": 8, "follow": true, "nid": 50, "tracks": [
        { "id": 1, "type": "clip", "ch": 0, "mute": false, "items": [{ "id": 11, "t": 0, "d": 26, "src": "plasma", "fi": 2, "fo": 4, "op": 1, "in": 0 }, { "id": 14, "t": 40, "d": 20, "src": "gradient", "fi": 4, "fo": 4, "op": 1, "in": 0 }] },
        { "id": 2, "type": "clip", "ch": 1, "mute": false, "items": [{ "id": 12, "t": 12, "d": 32, "src": "tunnel", "fi": 0, "fo": 6, "op": 1, "in": 0 }] },
        { "id": 3, "type": "clip", "ch": 2, "mute": false, "items": [{ "id": 13, "t": 24, "d": 36, "src": "particles", "fi": 6, "fo": 6, "op": 1, "in": 0 }] },
        { "id": 4, "type": "clip", "ch": 3, "mute": false, "items": [] },
        { "id": 5, "type": "auto", "path": "xf", "mode": "smooth", "mute": false, "keys": [{ "t": 0, "v": 0 }, { "t": 14, "v": 0 }, { "t": 20, "v": 1 }, { "t": 38, "v": 1 }, { "t": 46, "v": 0 }] },
        { "id": 6, "type": "auto", "path": "ch.2.fader", "mode": "linear", "mute": false, "keys": [{ "t": 24, "v": 0 }, { "t": 30, "v": 0.8 }] },
        { "id": 7, "type": "cue", "mute": false, "items": [] }
    ] })
}

/// timeline vuota (nuovo set): una traccia clip per canale e la traccia cue
pub fn empty_tl(n: usize) -> Value {
    fix_tl(&json!({ "dur": 60, "bpm": 120, "snap": "beat", "zoom": 14, "loop": false, "la": 0, "lb": 8, "follow": true, "nid": 1, "tracks": [] }), n)
}

/// fixTL della v8: tracce valide, una traccia clip per canale, la traccia cue.
/// `n` = 0: canali non ancora noti (avvio), le tracce dei canali restano come sono
pub fn fix_tl(o: &Value, n: usize) -> Value {
    if !o["tracks"].is_array() {
        return fix_tl(&def_tl(), n);
    }
    let mut t = def_tl();
    for (k, v) in o.as_object().unwrap() {
        t[k] = v.clone();
    }
    let mut tracks: Vec<Value> = o["tracks"].as_array().unwrap().iter().filter(|x| matches!(x["type"].as_str(), Some("clip" | "auto" | "cue" | "audio" | "black"))).cloned().map(|mut x| {
        if x["mute"].is_null() {
            x["mute"] = json!(false);
        }
        if x["type"] == "auto" {
            if x["mode"].is_null() {
                x["mode"] = json!("linear");
            }
            let keys: Vec<Value> = x["keys"].as_array().cloned().unwrap_or_default().into_iter().filter(|k| k["t"].is_number() && k["v"].is_number()).collect();
            x["keys"] = json!(keys);
        } else if !x["items"].is_array() {
            x["items"] = json!([]);
        }
        x
    }).collect();
    tracks.retain(|x| {
        if n == 0 {
            return true;
        }
        if x["type"] == "clip" {
            return x["ch"].as_u64().is_some_and(|c| (c as usize) < n);
        }
        if x["type"] == "auto" {
            if let Some(c) = x["path"].as_str().and_then(|p| p.strip_prefix("ch.")).and_then(|p| p.split('.').next()).and_then(|c| c.parse::<usize>().ok()) {
                return c < n;
            }
        }
        true
    });
    let mut nid = t["nid"].as_i64().unwrap_or(50);
    for c in 0..n {
        if !tracks.iter().any(|x| x["type"] == "clip" && x["ch"].as_u64() == Some(c as u64)) {
            nid += 1;
            tracks.insert(c.min(tracks.len()), json!({ "id": nid, "type": "clip", "ch": c, "mute": false, "items": [] }));
        }
    }
    if !tracks.iter().any(|x| x["type"] == "cue") {
        nid += 1;
        tracks.push(json!({ "id": nid, "type": "cue", "mute": false, "items": [] }));
    }
    // una sola traccia Nero, sempre in cima
    let black = match tracks.iter().position(|x| x["type"] == "black") {
        Some(i) => tracks.remove(i),
        None => {
            nid += 1;
            json!({ "id": nid, "type": "black", "mute": false, "items": [] })
        }
    };
    tracks.retain(|x| x["type"] != "black");
    tracks.insert(0, black);
    t["nid"] = json!(nid);
    t["tracks"] = json!(tracks);
    t
}

fn file() -> std::path::PathBuf {
    crate::local::data_dir().join("tl.json")
}

fn nch() -> usize {
    mixer_ui::with(|m| m.chans.len()).max(1)
}

fn f(v: &Value, k: &str, d: f64) -> f64 {
    v[k].as_f64().filter(|x| x.is_finite()).unwrap_or(d)
}

fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    x.max(lo).min(hi)
}

/// parametri automatizzabili (LPAR della v8)
fn build_lpar(n: usize) -> Vec<(String, String, f64, f64, f64)> {
    let mut l = vec![("xf".into(), "Crossfader".into(), 0.0, 1.0, 0.0), ("master".into(), "Master".into(), 0.0, 1.0, 1.0)];
    for i in 0..n {
        l.push((format!("ch.{i}.fader"), format!("CH{} Fader", i + 1), 0.0, 1.0, 0.0));
        l.push((format!("ch.{i}.speed"), format!("CH{} Velocità", i + 1), 0.0, 4.0, 1.0));
        l.push((format!("ch.{i}.hue"), format!("CH{} Tinta gen.", i + 1), 0.0, 360.0, 0.0));
        for (k, name, lo, hi, def, _) in FX {
            l.push((format!("ch.{i}.fx.{k}"), format!("CH{} {name}", i + 1), lo, hi, def));
        }
    }
    l
}

fn lpar_of(l: &[(String, String, f64, f64, f64)], p: &str) -> (String, f64, f64, f64) {
    l.iter().find(|x| x.0 == p).map(|x| (x.1.clone(), x.2, x.3, x.4)).unwrap_or((p.into(), 0.0, 1.0, 0.0))
}

/// valore attuale del banco per un parametro (getP della v8)
fn bank_value(p: &str, def: f64) -> f64 {
    mixer_ui::with(|m| {
        if p == "xf" {
            return m.xf;
        }
        if p == "master" {
            return m.master;
        }
        let mut it = p.splitn(3, '.');
        let (Some("ch"), Some(Ok(i)), Some(k)) = (it.next(), it.next().map(|n| n.parse::<usize>()), it.next()) else { return def };
        let Some(c) = m.chans.get(i) else { return def };
        match k {
            "fader" => c.fader,
            "hue" => c.hue,
            k => k.strip_prefix("fx.").and_then(|k| FX.iter().position(|x| x.0 == k)).map(|j| c.fx[j]).unwrap_or(def),
        }
    })
}

fn snap_step(tl: &Value) -> f64 {
    let b = 60.0 / clamp(f(tl, "bpm", 120.0), 20.0, 300.0);
    match tl["snap"].as_str().unwrap_or("beat") {
        "q" => b / 4.0,
        "beat" => b,
        "bar" => b * 4.0,
        "s05" => 0.5,
        "s1" => 1.0,
        _ => 0.0,
    }
}

fn snap_t(tl: &Value, t: f64) -> f64 {
    let s = snap_step(tl);
    (if s > 0.0 { (t / s).round() * s } else { t }).max(0.0)
}

fn zoom(tl: &Value) -> f64 {
    clamp(f(tl, "zoom", 14.0), 1.0, 200.0)
}

fn fmt_tl(t: f64) -> String {
    let t = t.max(0.0);
    let m = (t / 60.0).floor();
    format!("{}:{:05.2}", m as i64, t - m * 60.0)
}

fn fmt_s(t: f64) -> String {
    let s = t.max(0.0).round() as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn numstr(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x as i64) } else { format!("{}", (x * 100.0).round() / 100.0) }
}

/// sorgente della clip per il motore (nome del file -> percorso dai bin)
fn engine_src(src: &str) -> String {
    if src == "webcam" {
        return "cam:".into();
    }
    show::engine_src(src)
}

/// la timeline al motore
fn send_engine() {
    send_engine_as(false);
}

pub fn resend() {
    send_engine_as(true);
}

fn send_engine_as(quiet: bool) {
    let tl = ST.with(|s| s.borrow().tl.clone());
    let mut e = tl.clone();
    if let Some(trs) = e["tracks"].as_array_mut() {
        for tr in trs {
            let audio = tr["type"] == "audio";
            if tr["type"] != "clip" && !audio {
                continue;
            }
            if let Some(items) = tr["items"].as_array_mut() {
                for it in items {
                    let src = it["src"].as_str().unwrap_or("");
                    let s = if audio { abin::engine_src(src) } else { engine_src(src) };
                    it["src"] = json!(s);
                }
            }
        }
    }
    let m = json!({ "cmd": "vtl.set", "tl": e });
    if quiet { engine::send_quiet(m) } else { engine::send(m) }
}

fn store() {
    let v = ST.with(|s| s.borrow().tl.clone());
    let _ = std::fs::write(file(), v.to_string());
}

/// la timeline e' cambiata: motore, file, set da salvare, interfaccia
fn changed() {
    crate::undo::mark();
    store();
    send_engine();
    push();
}

fn toast(s: String) {
    if let Some(ui) = cur_ui() {
        crate::common::info(&ui, s);
    }
}

/// una timeline (oggetto tl della v8) ha qualcosa da suonare: clip, audio, nero, cue o punti
pub fn has_content(tl: &Value) -> bool {
    tl["tracks"].as_array().is_some_and(|a| a.iter().any(|t| t["items"].as_array().is_some_and(|i| !i.is_empty()) || t["keys"].as_array().is_some_and(|k| !k.is_empty())))
}

pub fn to_value() -> Value {
    ST.with(|s| s.borrow().tl.clone())
}

pub fn init(ui: &AppWindow) {
    UIW.with(|w| *w.borrow_mut() = Some(ui.as_weak()));
    ui.global::<Tl>().set_locked(read_only());
    let v: Value = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.tl = fix_tl(&v, 0);
    });
    wire(ui);
    send_engine_as(true);
    push();
}

/// set aperto (o nuovo, o di prova): la sua timeline. `n` = canali del set
/// annulla/ripeti (undo.rs): timeline di prima senza fermare il play
pub fn restore(v: &Value, n: usize) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.tl = fix_tl(v, n.max(1));
        s.lpar = build_lpar(n.max(1));
        s.sel = Sel::None;
        s.drag = None;
    });
    store();
    send_engine();
    push();
}

/// timeline in play (annulla/ripeti non fotografa intanto)
pub fn is_playing() -> bool {
    ST.with(|s| s.borrow().playing)
}

pub fn from_set(v: &Value, n: usize) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.tl = fix_tl(v, n.max(1));
        s.lpar = build_lpar(n.max(1));
        s.expect = Some((n.max(1), std::time::Instant::now()));
        s.sel = Sel::None;
        s.track = None;
        s.sx = 0.0;
    });
    // se la timeline segue l'orologio dello show resta cosi': vtl.stop spegnerebbe follow e lo show
    // si fermerebbe sul banco (22/12, solo il plasma del canale 1)
    if !ST.with(|s| s.borrow().follow) {
        engine::send(json!({ "cmd": "vtl.stop" }));
    }
    store();
    send_engine();
    push();
}

/// stato del motore: posizione, play, timeline attiva; i canali cambiati sistemano le tracce
pub fn adopt(v: &Value) {
    // durate dei file audio misurate dal motore: le clip in attesa prendono la loro
    let pend: Vec<String> = ST.with(|s| {
        s.borrow().tl["tracks"].as_array().into_iter().flatten().flat_map(|x| x["items"].as_array().cloned().unwrap_or_default()).filter(|it| it["dauto"].as_bool() == Some(true)).filter_map(|it| it["src"].as_str().and_then(|x| x.strip_prefix("a:")).and_then(abin::find)).collect()
    });
    for p in &pend {
        ask_dur(p);
    }
    if let Some(m) = v["au"]["durs"].as_object() {
        let mut got = false;
        DURS.with(|d| {
            let mut d = d.borrow_mut();
            for (k, x) in m {
                if let Some(x) = x.as_f64() {
                    if d.insert(k.clone(), x).is_none() {
                        got = true;
                    }
                }
            }
        });
        if got && fill_durs() {
            changed();
        }
    }
    let vt = &v["vtl"];
    let n = v["ch"].as_array().map(|a| a.len()).unwrap_or(0);
    let mut refix = false;
    let mut sig_redo = false;
    ST.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(t) = vt["t"].as_f64() {
            s.t = t;
        }
        let was = s.playing;
        s.playing = vt["playing"].as_bool().unwrap_or(false);
        // play/stop: quel che la timeline ha messo nei canali non si annulla
        if was != s.playing {
            crate::undo::rebase_mark();
        }
        s.armed = vt["armed"].as_bool().unwrap_or(false);
        s.link = vt["link"].clone();
        s.follow = vt["follow"].as_bool().unwrap_or(false);
        if let Some((want, t0)) = s.expect {
            if n == want || t0.elapsed().as_secs_f64() > 5.0 {
                s.expect = None;
            }
        }
        if n > 0 && s.expect.is_none() && s.lpar.iter().filter(|x| x.0.ends_with(".fader")).count() != n {
            s.lpar = build_lpar(n);
            let tl = s.tl.clone();
            s.tl = fix_tl(&tl, n);
            refix = true;
        }
        // segui il playhead
        if s.playing && s.tl["follow"].as_bool().unwrap_or(true) && s.drag.is_none() {
            let vw = (s.view_w - TLH).max(50.0) / zoom(&s.tl);
            if s.t < s.sx || s.t > s.sx + vw * 0.92 {
                s.sx = (s.t - vw * 0.08).max(0.0);
            }
        }
        sig_redo = s.tl["fromShow"].as_bool().unwrap_or(false) && !s.playing && s.drag.is_none() && show_sig() != s.sig;
    });
    if sig_redo {
        from_show(true, false);
    }
    if refix {
        // canali cambiati (o noti all'avvio): tracce sistemate, il set non diventa da salvare per questo
        store();
        send_engine_as(true);
        push();
    } else {
        push();
    }
}

/// clip audio con "dauto": la durata del file, se il motore l'ha misurata
fn fill_durs() -> bool {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let mut any = false;
        let mut end: f64 = 0.0;
        for tr in s.tl["tracks"].as_array_mut().into_iter().flatten() {
            for it in tr["items"].as_array_mut().into_iter().flatten() {
                if it["dauto"].as_bool() != Some(true) {
                    continue;
                }
                let Some(p) = it["src"].as_str().and_then(|x| x.strip_prefix("a:")).and_then(abin::find) else { continue };
                let Some(d) = DURS.with(|m| m.borrow().get(&p).copied()) else { continue };
                if let Some(o) = it.as_object_mut() {
                    o.remove("dauto");
                }
                if d > 0.0 {
                    it["d"] = json!((d - f(it, "in", 0.0)).max(0.05));
                    end = end.max(f(it, "t", 0.0) + f(it, "d", 0.0));
                }
                any = true;
            }
        }
        if end > f(&s.tl, "dur", 60.0) {
            s.tl["dur"] = json!(end.ceil());
        }
        any
    })
}

/// firma della scaletta (tlShowSig): con Auto la timeline si rifa' quando cambia
fn show_sig() -> String {
    let sh = show::to_value();
    let def = sh["expDef"].as_f64().unwrap_or(8.0);
    sh["cues"].as_array().map(|c| c.iter().map(|q| format!("{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{:.2};", q["src"], q["ch"], q["fi"], q["xo"], q["fo"], q["end"], q["dur"], q["in"], q["out"], q["op"], q["mode"], q["scene"], q["text"], q["audio"], q["ar"], q["aud"], show::cue_len(q, def))).collect()).unwrap_or_default()
}

/// tlFromShow della v8: video sui canali alternati con le dissolvenze, audio su una traccia,
/// scene come cue. Sostituisce solo le clip create prima dalla scaletta (o tutte con `all`)
pub fn from_show(quiet: bool, all: bool) {
    if read_only() {
        return;
    }
    let sh = show::to_value();
    let cues = sh["cues"].as_array().cloned().unwrap_or_default();
    if cues.is_empty() {
        if !quiet {
            toast("Scaletta vuota".into());
        }
        return;
    }
    let def = sh["expDef"].as_f64().unwrap_or(8.0);
    let n = nch();
    let sig = show_sig();
    let total = ST.with(|s| {
        let mut s = s.borrow_mut();
        let tl = &mut s.tl;
        let mut nid = tl["nid"].as_i64().unwrap_or(50);
        let trs = tl["tracks"].as_array_mut().unwrap();
        for tr in trs.iter_mut() {
            let ty = tr["type"].as_str().unwrap_or("").to_string();
            if let Some(items) = tr["items"].as_array_mut() {
                items.retain(|it| !it["gen"].as_bool().unwrap_or(false) && !(all && (ty == "clip" || ty == "cue")));
            }
        }
        let mut atr = trs.iter().position(|x| x["type"] == "audio" && x["gen"].as_bool().unwrap_or(false));
        let mut t = 0.0;
        let mut alt = 0usize;
        let mut prev: Option<(usize, usize)> = None; // traccia, clip
        for q in &cues {
            let d = show::cue_len(q, def).max(0.05);
            let qf = |k: &str, dd: f64| q[k].as_f64().unwrap_or(dd);
            let src = q["src"].as_str().unwrap_or("").to_string();
            if src.starts_with("a:") {
                if atr.is_none() {
                    nid += 1;
                    let ci = trs.iter().position(|x| x["type"] == "cue").unwrap_or(trs.len());
                    trs.insert(ci, json!({ "id": nid, "type": "audio", "mute": false, "items": [], "gen": true }));
                    atr = Some(ci);
                }
                nid += 1;
                let fo = if q["end"] == "out" { qf("fo", 0.0).min(d) } else { 0.0 };
                trs[atr.unwrap()]["items"].as_array_mut().unwrap().push(json!({ "id": nid, "t": t, "d": d, "src": src, "fi": qf("fi", 0.0).min(d), "fo": fo, "vol": qf("vol", 1.0), "in": qf("in", 0.0), "gen": true }));
                if q["mode"] == "black" {
                    // a nero: anche un blocco sulla traccia Nero (copre pure i canali del banco)
                    if let Some(bi) = trs.iter().position(|x| x["type"] == "black") {
                        nid += 1;
                        trs[bi]["items"].as_array_mut().unwrap().push(json!({ "id": nid, "t": t, "d": d, "fi": qf("fi", 0.0).min(d), "fo": 0, "gen": true }));
                    }
                    if let Some((pt, pk)) = prev {
                        let it = &mut trs[pt]["items"][pk];
                        let pfo = f(it, "fo", 0.0).max(f(it, "d", 1.0).min(qf("fi", 0.0)));
                        it["fo"] = json!(pfo);
                    }
                    prev = None;
                    t += d;
                }
                continue;
            }
            let qch = q["ch"].as_i64().unwrap_or(-1);
            let ch = if qch >= 0 && (qch as usize) < n {
                qch as usize
            } else if n > 1 {
                alt += 1;
                (alt - 1) % 2
            } else {
                0
            };
            let Some(tri) = trs.iter().position(|x| x["type"] == "clip" && x["ch"].as_u64() == Some(ch as u64)) else { continue };
            let xo = qf("xo", 2.0);
            if let Some((pt, pk)) = prev {
                if xo >= 0.0 {
                    let ov = xo.min(d);
                    let it = &mut trs[pt]["items"][pk];
                    let (pd, pfo) = (f(it, "d", 1.0) + ov, f(it, "fo", 0.0).max(ov));
                    it["d"] = json!(pd);
                    it["fo"] = json!(pfo);
                }
            }
            nid += 1;
            let fo = if q["end"] == "out" { qf("fo", 0.0).min(d) } else { 0.0 };
            let mut it = json!({ "id": nid, "t": t, "d": d, "src": if src.starts_with("cam:") { "webcam".to_string() } else { src.clone() },
                                 "fi": qf("fi", 0.0).min(d), "fo": fo, "op": clamp(qf("op", 1.0), 0.0, 1.0), "in": qf("in", 0.0), "gen": true });
            for k in ["audio", "ar"] {
                if q[k].as_bool() == Some(false) {
                    it[k] = json!(false);
                }
            }
            if q["aud"].is_object() {
                it["aud"] = q["aud"].clone();
            }
            if src == "text" {
                let mut tx = if q["tsty"].is_object() { q["tsty"].clone() } else { json!({}) };
                tx["t"] = q["text"].clone();
                it["txt"] = tx;
            }
            let items = trs[tri]["items"].as_array_mut().unwrap();
            items.push(it);
            let k = items.len() - 1;
            let sc = q["scene"].as_i64().unwrap_or(-1);
            if sc >= 0 {
                if let Some(ci) = trs.iter().position(|x| x["type"] == "cue") {
                    nid += 1;
                    trs[ci]["items"].as_array_mut().unwrap().push(json!({ "id": nid, "t": t, "k": sc, "f": qf("fi", 0.0), "gen": true }));
                }
            }
            prev = Some((tri, k));
            t += d;
        }
        tl["dur"] = json!((t + 1.0).ceil().max(5.0));
        tl["nid"] = json!(nid);
        s.sel = Sel::None;
        s.sig = sig;
        t
    });
    if !quiet {
        toast(format!("Timeline dalla scaletta: {} cue · {}", cues.len(), fmt_s(total)));
    }
    changed();
}

// ---------- disegno ----------

struct Row {
    tr: usize,
    y: f64,
    h: f64,
}

fn rows(tl: &Value) -> Vec<Row> {
    let mut y = TLR;
    tl["tracks"].as_array().map(|a| a.iter().enumerate().map(|(i, t)| {
        let h = row_h(t["type"].as_str().unwrap_or(""));
        let r = Row { tr: i, y, h };
        y += h;
        r
    }).collect()).unwrap_or_default()
}

fn missing(tl: &Value, tr: usize, it: &Value) -> bool {
    let src = it["src"].as_str().unwrap_or("");
    if let Some(n) = src.strip_prefix("a:") {
        return abin::missing(n);
    }
    if let Some(n) = src.strip_prefix("m:") {
        if std::path::Path::new(n).is_absolute() {
            return !std::path::Path::new(n).exists();
        }
        let ch = tl["tracks"][tr]["ch"].as_u64().unwrap_or(0) as usize;
        return !bins::of(ch).iter().any(|p| file_name(p) == n) && bins::find_by_name(n).is_none();
    }
    false
}

/// segni sulla clip: senza audio del video, non audioreattiva
fn clip_flags(it: &Value) -> String {
    let mut s = String::new();
    if let Some(n) = it["look"]["nome"].as_str().filter(|n| !n.is_empty()) {
        s.push_str(&format!(" · {n}"));
    }
    if it["audio"].as_bool() == Some(false) {
        s.push_str(" · muto");
    }
    match clipaud::mode(it) {
        2 => s.push_str(" · no AR"),
        1 => s.push_str(" · FX audio"),
        _ => {}
    }
    s
}

fn file_name(p: &str) -> String {
    std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.into())
}

/// stato -> interfaccia
fn push() {
    let Some(ui) = cur_ui() else { return };
    let g = ui.global::<Tl>();
    ST.with(|s| {
        let s = s.borrow();
        let tl = &s.tl;
        let z = zoom(tl);
        let dur = clamp(f(tl, "dur", 60.0), 1.0, 36000.0);
        let area_w = (s.view_w - TLH).max(50.0);
        let tx = |t: f64| (t - s.sx) * z;
        let rs = rows(tl);
        let trs = tl["tracks"].as_array().cloned().unwrap_or_default();
        let mut rrows = Vec::new();
        let mut boxes = Vec::new();
        let mut keys = Vec::new();
        for r in &rs {
            let tr = &trs[r.tr];
            let ty = tr["type"].as_str().unwrap_or("");
            let mute = tr["mute"].as_bool().unwrap_or(false);
            let (title, sub, kind, col) = match ty {
                "clip" => {
                    let ch = tr["ch"].as_u64().unwrap_or(0) as usize;
                    let n = tr["items"].as_array().map(|a| a.len()).unwrap_or(0);
                    (format!("CH{}", ch + 1), if n == 0 { "segue il banco".to_string() } else { format!("{n} clip") }, 0, ch_col(ch))
                }
                "auto" => {
                    let (l, ..) = lpar_of(&s.lpar, tr["path"].as_str().unwrap_or(""));
                    let v = crate_eval(tr, s.t).unwrap_or(0.0);
                    let m = match tr["mode"].as_str() { Some("smooth") => "morbida", Some("step") => "gradini", _ => "lineare" };
                    (l, format!("{} · {m}", numstr(v)), 1, slint::Color::from_rgb_u8(0xb9, 0x8c, 0xff))
                }
                "cue" => ("Cue scene".into(), String::new(), 2, slint::Color::from_rgb_u8(0xff, 0xb0, 0x20)),
                "black" => {
                    let n = tr["items"].as_array().map(|a| a.len()).unwrap_or(0);
                    ("Nero".into(), if n == 0 { "doppio clic = blocco nero".to_string() } else { format!("{n} blocchi · uscita a nero") }, 4, slint::Color::from_rgb_u8(0x9a, 0x9a, 0xa8))
                }
                _ => {
                    let n = tr["items"].as_array().map(|a| a.len()).unwrap_or(0);
                    ("Audio".into(), if n == 0 { "doppio clic = file".to_string() } else { format!("{n} clip") }, 3, slint::Color::from_rgb_u8(0xb9, 0x8c, 0xff))
                }
            };
            // curva dell'automazione, in pixel della corsia
            let mut curve = String::new();
            if ty == "auto" {
                let (_, lo, hi, _) = lpar_of(&s.lpar, tr["path"].as_str().unwrap_or(""));
                let vy = |v: f64| r.h - 6.0 - (v - lo) / (hi - lo).max(1e-9) * (r.h - 12.0);
                let ks: Vec<(f64, f64)> = sorted_keys(tr);
                if !ks.is_empty() {
                    let mut pts = Vec::new();
                    let step = 3.0;
                    let mut x = 0.0;
                    while x <= area_w + step {
                        let t = s.sx + x / z;
                        let v = eval(tr["mode"].as_str().unwrap_or("linear"), &ks, t).unwrap_or(0.0);
                        pts.push((x, vy(v)));
                        x += step;
                    }
                    for (i, (x, y)) in pts.iter().enumerate() {
                        curve.push_str(&format!("{}{:.1} {:.1} ", if i == 0 { "M " } else { "L " }, x, y));
                    }
                }
                for (k, kv) in tr["keys"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                    let (t, v) = (f(kv, "t", 0.0), f(kv, "v", 0.0));
                    keys.push(TlKey { x: tx(t) as f32, y: (r.y + vy(v)) as f32, sel: s.sel == Sel::Key(r.tr, k) });
                }
            }
            if ty == "clip" || ty == "audio" || ty == "cue" || ty == "black" {
                for (k, it) in tr["items"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                    let (t, d) = (f(it, "t", 0.0), f(it, "d", 0.0));
                    let sel = s.sel == Sel::Item(r.tr, k);
                    if ty == "cue" {
                        let sc = f(it, "k", 0.0) as i64;
                        boxes.push(TlBox { x: tx(t) as f32, y: r.y as f32, w: 26.0, h: r.h as f32, fi: 0.0, fo: 0.0, op: 1.0, label: format!("S{}", sc + 1).into(), sub: SharedString::new(), sel, miss: false, kind: 2, col, wave: SharedString::new() });
                        continue;
                    }
                    let w = (d * z) as f32;
                    let miss = ty != "black" && missing(tl, r.tr, it);
                    let bh = r.h - 7.0;
                    let wave = if ty == "audio" && !miss {
                        let bx = tx(t);
                        it["src"].as_str().and_then(|x| x.strip_prefix("a:")).and_then(abin::find).map(|p| wave_path(&p, f(it, "in", 0.0), z, w as f64, bh, -bx, area_w - bx)).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    boxes.push(TlBox {
                        wave: wave.into(),
                        x: tx(t) as f32, y: (r.y + 3.0) as f32, w, h: (r.h - 7.0) as f32,
                        fi: (f(it, "fi", 0.0) * z) as f32, fo: (f(it, "fo", 0.0) * z) as f32, op: f(it, "op", 1.0) as f32,
                        label: if ty == "black" { "Nero".into() } else { format!("{}{}{}", if miss { "⚠ " } else { "" }, show::src_label(it["src"].as_str().unwrap_or("")), clip_flags(it)).into() },
                        sub: format!("{:.1} s", d).into(), sel, miss, kind: if ty == "audio" { 3 } else { 0 }, col,
                    });
                }
            }
            rrows.push(TlRow { y: r.y as f32, h: r.h as f32, title: title.into(), sub: sub.into(), mute, sel: s.track == Some(r.tr), kind, curve: curve.into(), col });
        }
        // righello: passo delle etichette (tlLabelStep)
        let step = [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0].into_iter().find(|st| st * z >= 64.0).unwrap_or(1200.0);
        let mut ticks = Vec::new();
        let mut t = (s.sx / step).floor() * step;
        while t <= s.sx + area_w / z + step {
            if t >= 0.0 && t <= dur + 1e-6 {
                ticks.push(TlTick { x: tx(t) as f32, label: fmt_s_short(t, step).into() });
            }
            t += step;
        }
        let total_h = rs.last().map(|r| r.y + r.h).unwrap_or(TLR);
        g.set_rows(ModelRc::new(VecModel::from(rrows)));
        g.set_boxes(ModelRc::new(VecModel::from(boxes)));
        g.set_keys(ModelRc::new(VecModel::from(keys)));
        g.set_ticks(ModelRc::new(VecModel::from(ticks)));
        g.set_total_h(total_h as f32);
        g.set_ph_x(tx(s.t) as f32);
        g.set_end_x(tx(dur) as f32);
        let lp = tl["loop"].as_bool().unwrap_or(false) && f(tl, "lb", 0.0) - f(tl, "la", 0.0) > 0.05;
        g.set_loop_on(tl["loop"].as_bool().unwrap_or(false));
        g.set_loop_a(if lp { tx(f(tl, "la", 0.0)) as f32 } else { -1.0 });
        g.set_loop_b(if lp { tx(f(tl, "lb", 0.0)) as f32 } else { -1.0 });
        g.set_playing(s.playing);
        g.set_armed(s.armed);
        let lk = &s.link;
        g.set_link_on(lk["on"].as_bool().unwrap_or(false));
        g.set_link_s(link_str(lk).into());
        g.set_show_follow(s.follow);
        g.set_time_s(fmt_tl(s.t).into());
        let b = 60.0 / clamp(f(tl, "bpm", 120.0), 20.0, 300.0);
        let beat = (s.t / b).floor() as i64;
        g.set_beat_s(format!("{}.{}", beat / 4 + 1, beat % 4 + 1).into());
        let (a, e) = if lp { (f(tl, "la", 0.0), f(tl, "lb", 0.0)) } else { (0.0, dur) };
        g.set_rem_s(format!("−{} / {}", fmt_tl((e - s.t).max(0.0)), fmt_tl(e - a)).into());
        if !g.get_editing() {
            g.set_dur_s(numstr(dur).into());
            g.set_bpm_s(numstr(f(tl, "bpm", 120.0)).into());
        }
        g.set_snap(SNAPS.iter().position(|x| Some(*x) == tl["snap"].as_str()).unwrap_or(2) as i32);
        g.set_zoom(z as f32);
        g.set_follow(tl["follow"].as_bool().unwrap_or(true));
        g.set_from_show_auto(tl["fromShow"].as_bool().unwrap_or(false));
        let smax = (dur - area_w / z * 0.9).max(0.0);
        g.set_smax(smax.max(s.sx) as f32);
        g.set_sx(s.sx as f32);
        let lanes: Vec<SharedString> = std::iter::once("+ Automazione…".into()).chain(s.lpar.iter().map(|x| SharedString::from(x.1.as_str()))).collect();
        g.set_lane_opts(ModelRc::new(VecModel::from(lanes)));
        push_insp(&g, &s);
    });
}

fn fmt_s_short(t: f64, step: f64) -> String {
    if step < 1.0 {
        format!("{}:{:04.1}", (t / 60.0).floor() as i64, t % 60.0)
    } else {
        fmt_s(t)
    }
}

fn ch_col(ch: usize) -> slint::Color {
    const C: [(u8, u8, u8); 8] = [(0x3e, 0xa6, 0xff), (0xff, 0x7a, 0x3e), (0x4f, 0xd1, 0x8b), (0xff, 0x5d, 0xa2), (0xff, 0xd2, 0x3e), (0x3e, 0xe0, 0xe0), (0xc0, 0x8c, 0xff), (0xa0, 0xd0, 0x40)];
    let (r, g, b) = C[ch % C.len()];
    slint::Color::from_rgb_u8(r, g, b)
}

fn sorted_keys(tr: &Value) -> Vec<(f64, f64)> {
    let mut ks: Vec<(f64, f64)> = tr["keys"].as_array().map(|a| a.iter().map(|k| (f(k, "t", 0.0), f(k, "v", 0.0))).collect()).unwrap_or_default();
    ks.sort_by(|a, b| a.0.total_cmp(&b.0));
    ks
}

/// evalLane della v8 (la stessa del motore)
fn eval(mode: &str, keys: &[(f64, f64)], t: f64) -> Option<f64> {
    let (a0, l) = (keys.first()?, keys.last()?);
    if t <= a0.0 {
        return Some(a0.1);
    }
    if t >= l.0 {
        return Some(l.1);
    }
    let n = keys.iter().position(|k| k.0 >= t)?;
    let (a, b) = (keys[n - 1], keys[n]);
    let u = (t - a.0) / (b.0 - a.0).max(1e-9);
    Some(match mode {
        "step" => a.1,
        "smooth" => a.1 + (b.1 - a.1) * (0.5 - 0.5 * (std::f64::consts::PI * u).cos()),
        _ => a.1 + (b.1 - a.1) * u,
    })
}

fn crate_eval(tr: &Value, t: f64) -> Option<f64> {
    eval(tr["mode"].as_str().unwrap_or("linear"), &sorted_keys(tr), t)
}

/// ispettore: cosa e' selezionato e i suoi campi
fn push_insp(g: &Tl, s: &St) {
    let tl = &s.tl;
    let trs = tl["tracks"].as_array().cloned().unwrap_or_default();
    let mut kind = 0;
    let mut title = String::new();
    let lane_track = match s.sel {
        Sel::Key(tr, _) => Some(tr),
        Sel::None => s.track.filter(|&t| trs.get(t).is_some_and(|x| x["type"] == "auto")),
        _ => None,
    };
    match s.sel {
        Sel::Item(tr, k) => {
            let Some(it) = trs.get(tr).and_then(|x| x["items"].get(k)) else { g.set_sel_kind(0); return };
            let ty = trs[tr]["type"].as_str().unwrap_or("");
            match ty {
                "cue" => {
                    kind = 3;
                    title = "Cue".into();
                    g.set_i_t(numstr(f(it, "t", 0.0)).into());
                    g.set_i_f(numstr(f(it, "f", 0.0)).into());
                    g.set_i_scene(f(it, "k", 0.0) as i32);
                }
                "black" => {
                    kind = 6;
                    title = "Nero".into();
                    let ns = |k2: &str| SharedString::from(numstr(f(it, k2, 0.0)));
                    g.set_i_t(ns("t"));
                    g.set_i_d(ns("d"));
                    g.set_i_fi(ns("fi"));
                    g.set_i_fo(ns("fo"));
                    g.set_i_is_file(false);
                    g.set_i_is_text(false);
                    g.set_i_miss(false);
                }
                _ => {
                    kind = if ty == "audio" { 4 } else { 1 };
                    let ch = trs[tr]["ch"].as_u64().unwrap_or(0) as usize;
                    title = if ty == "audio" { "Audio".into() } else { format!("Clip CH{}", ch + 1) };
                    g.set_i_audio(it["audio"].as_bool() != Some(false));
                    g.set_i_arm(clipaud::mode(it));
                    g.set_i_aud(clipaud::model(0, it));
                    let ns = |k2: &str| SharedString::from(numstr(f(it, k2, 0.0)));
                    g.set_i_t(ns("t"));
                    g.set_i_d(ns("d"));
                    g.set_i_fi(ns("fi"));
                    g.set_i_fo(ns("fo"));
                    g.set_i_in(ns("in"));
                    g.set_i_op(f(it, "op", 1.0) as f32);
                    let src = it["src"].as_str().unwrap_or("").to_string();
                    let opts = if ty == "audio" { audio_opts(&src) } else { src_opts(ch, &src) };
                    g.set_i_vol(numstr(it["vol"].as_f64().unwrap_or(1.0)).into());
                    g.set_i_src(opts.iter().position(|o| o.0 == src).unwrap_or(0) as i32);
                    g.set_src_opts(ModelRc::new(VecModel::from(opts.iter().map(|o| SharedString::from(o.1.as_str())).collect::<Vec<_>>())));
                    // l'elenco legge anche i preset salvati: si rifa' solo se cambia la clip, non a ogni passo del mouse
                    let chi = format!("{tr} {k} {src} {}", it["look"]);
                    if LOOK_VISTO.with(|v| v.replace(chi.clone()) != chi) {
                        let (looks, qui) = look_opts(ch, it);
                        g.set_look_opts(ModelRc::new(VecModel::from(looks.into_iter().map(|o| SharedString::from(o.0)).collect::<Vec<_>>())));
                        g.set_i_look(qui as i32);
                    }
                    g.set_i_is_file(src.starts_with("m:") || src.starts_with("a:"));
                    g.set_i_is_text(src == "text" || it["txt"].is_object());
                    g.set_i_text(it["txt"]["t"].as_str().unwrap_or("").into());
                    g.set_i_miss(missing(tl, tr, it));
                }
            }
        }
        _ => {}
    }
    if let Some(tr) = lane_track {
        let x = &trs[tr];
        let p = x["path"].as_str().unwrap_or("");
        let (l, lo, hi, _) = lpar_of(&s.lpar, p);
        g.set_i_lane(s.lpar.iter().position(|q| q.0 == p).unwrap_or(0) as i32);
        g.set_i_mode(MODES.iter().position(|m| Some(*m) == x["mode"].as_str()).unwrap_or(0) as i32);
        g.set_i_range(format!("{} … {}", numstr(lo), numstr(hi)).into());
        if let Sel::Key(_, k) = s.sel {
            kind = 2;
            title = format!("Punto · {l}");
            let kv = &x["keys"][k];
            g.set_i_t(numstr(f(kv, "t", 0.0)).into());
            g.set_i_v(numstr(f(kv, "v", 0.0)).into());
        } else {
            kind = 5;
            title = format!("Automazione · {l}");
        }
        let lanes: Vec<SharedString> = s.lpar.iter().map(|x| SharedString::from(x.1.as_str())).collect();
        g.set_lane_names(ModelRc::new(VecModel::from(lanes)));
    }
    g.set_sel_kind(kind);
    g.set_sel_title(title.into());
}

/// sorgenti per una clip del canale: generatori, ingresso video, file del bin (e quello della clip)
/// file per una clip audio: quelli della bin audio (e quello della clip)
fn audio_opts(cur: &str) -> Vec<(String, String)> {
    let mut o: Vec<(String, String)> = abin::names().into_iter().map(|n| (format!("a:{n}"), n)).collect();
    if !o.iter().any(|x| x.0 == cur) {
        o.push((cur.into(), format!("{} (mancante)", cur.trim_start_matches("a:"))));
    }
    o
}

fn src_opts(ch: usize, cur: &str) -> Vec<(String, String)> {
    let mut o: Vec<(String, String)> = show::GENS.iter().map(|g| (g.0.to_string(), g.1.to_string())).collect();
    o.push(("webcam".into(), "Ingresso video".into()));
    for p in bins::of(ch) {
        let n = file_name(&p);
        o.push((format!("m:{n}"), format!("CH{} · {n}", ch + 1)));
    }
    if !o.iter().any(|x| x.0 == cur) {
        o.push((cur.into(), format!("{} (mancante)", show::src_label(cur))));
    }
    o
}

thread_local! { static LOOK_VISTO: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }

/// look della clip: come il canale, i look del suo generatore, una copia di com'e' il canale adesso
/// (solo se il canale ha quel generatore). -> voci e quale vale; vuoto = la sorgente non ha look
fn look_opts(ch: usize, it: &Value) -> (Vec<(String, Look)>, usize) {
    let src = it["src"].as_str().unwrap_or("");
    if catalogo::campo(src).is_none() {
        return (vec![], 0);
    }
    let mut o: Vec<(String, Look)> = vec![("Come il canale".into(), Look::Canale)];
    o.extend(catalogo::per_clip(src).into_iter().map(|l| (l["nome"].as_str().unwrap_or("").to_string(), Look::Suo(l))));
    let mut qui = 0;
    if it["look"].is_object() {
        qui = o.iter().position(|x| matches!(&x.1, Look::Suo(l) if l["nome"] == it["look"]["nome"] && stessi(&l["v"], &it["look"]["v"]))).unwrap_or_else(|| {
            let n = it["look"]["nome"].as_str().filter(|n| !n.is_empty()).unwrap_or("Suo");
            o.insert(1, (format!("{n} (nella clip)"), Look::Suo(it["look"].clone())));
            1
        });
    }
    if src != "corde" && src != "creste" {
        o.push((format!("Copia CH{} com'è adesso", ch + 1), Look::Copia));
    }
    (o, qui)
}

/// stessi valori: dalla Plancia (JavaScript) i numeri interi arrivano senza virgola, 1 e 1.0 sono uguali
fn stessi(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| stessi(v, w))),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| stessi(v, w)),
        _ => match (a.as_f64(), b.as_f64()) { (Some(x), Some(y)) => (x - y).abs() < 1e-9, _ => a == b },
    }
}

enum Look {
    Canale,
    Suo(Value),
    Copia,
}

// ---------- mouse ----------

enum Hit {
    None,
    Ruler(f64),
    Header { tr: usize, btn: u8 }, // 0 = traccia, 1 = M, 2 = x
    Clip { tr: usize, it: Option<(usize, u8)>, t: f64 },
    Auto { tr: usize, key: Option<usize>, t: f64, v: f64 },
    Cue { tr: usize, it: Option<usize>, t: f64 },
}

fn hit(s: &St, x: f64, y: f64) -> Hit {
    let tl = &s.tl;
    let z = zoom(tl);
    let t = s.sx + (x - TLH) / z;
    let tx = |t: f64| TLH + (t - s.sx) * z;
    if y < TLR {
        return if x < TLH { Hit::None } else { Hit::Ruler(t.max(0.0)) };
    }
    let Some(r) = rows(tl).into_iter().find(|r| y >= r.y && y < r.y + r.h) else { return Hit::None };
    let tr = &tl["tracks"][r.tr];
    let ty = tr["type"].as_str().unwrap_or("");
    if x < TLH {
        let mut btn = 0;
        if y >= r.y + 6.0 && y <= r.y + 22.0 {
            if x >= TLH - 44.0 && x < TLH - 26.0 {
                btn = 1;
            } else if x >= TLH - 22.0 && x < TLH - 4.0 && (ty == "auto" || ty == "audio") {
                btn = 2;
            }
        }
        return Hit::Header { tr: r.tr, btn };
    }
    match ty {
        "clip" | "audio" | "black" => {
            let items = tr["items"].as_array().cloned().unwrap_or_default();
            for k in (0..items.len()).rev() {
                let it = &items[k];
                let (x0, x1) = (tx(f(it, "t", 0.0)), tx(f(it, "t", 0.0) + f(it, "d", 0.0)));
                if x >= x0 - 2.0 && x <= x1 + 2.0 {
                    let e = 8.0f64.min((x1 - x0) / 3.0);
                    let part = if x - x0 < e { 1 } else if x1 - x < e { 2 } else { 0 };
                    return Hit::Clip { tr: r.tr, it: Some((k, part)), t };
                }
            }
            Hit::Clip { tr: r.tr, it: None, t }
        }
        "auto" => {
            let (_, lo, hi, _) = lpar_of(&s.lpar, tr["path"].as_str().unwrap_or(""));
            let vy = |v: f64| r.y + r.h - 6.0 - (v - lo) / (hi - lo).max(1e-9) * (r.h - 12.0);
            let key = tr["keys"].as_array().and_then(|a| a.iter().position(|k| (tx(f(k, "t", 0.0)) - x).abs() < 8.0 && (vy(f(k, "v", 0.0)) - y).abs() < 8.0));
            let v = clamp(lo + (r.y + r.h - 6.0 - y) / (r.h - 12.0) * (hi - lo), lo, hi);
            Hit::Auto { tr: r.tr, key, t, v }
        }
        _ => {
            let items = tr["items"].as_array().cloned().unwrap_or_default();
            let it = (0..items.len()).rev().find(|&k| {
                let cx = tx(f(&items[k], "t", 0.0));
                (cx - x).abs() < 5.0 || (x >= cx && x <= cx + 26.0)
            });
            Hit::Cue { tr: r.tr, it, t }
        }
    }
}

fn seek(t: f64) {
    let dur = ST.with(|s| {
        let mut s = s.borrow_mut();
        let d = clamp(f(&s.tl, "dur", 60.0), 1.0, 36000.0);
        s.t = clamp(t, 0.0, d);
        s.armed = true;
        d
    });
    engine::send(json!({ "cmd": "vtl.seek", "t": clamp(t, 0.0, dur) }));
}

/// pulsante giu' (kind 0), trascina (1), su (2), doppio clic (3)
fn ptr(kind: i32, x: f64, y: f64, shift: bool, alt: bool) {
    if read_only() {
        return;
    }
    match kind {
        0 => down(x, y, shift, alt),
        1 => drag(x, y),
        2 => up(),
        _ => dbl(x, y),
    }
}

fn down(x: f64, y: f64, shift: bool, alt: bool) {
    let mut do_seek = None;
    let mut dirty = false;
    let mut sel_ch = None;
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let h = hit(&s, x, y);
        let mut d = None;
        match h {
            Hit::Ruler(t) => {
                if shift {
                    let a = snap_t(&s.tl, t);
                    s.tl["loop"] = json!(true);
                    s.tl["la"] = json!(a);
                    s.tl["lb"] = json!(a);
                    d = Some(Drag::Loop(a));
                } else {
                    do_seek = Some(t);
                    d = Some(Drag::Scrub);
                }
            }
            Hit::Header { tr, btn } => match btn {
                1 => {
                    let m = s.tl["tracks"][tr]["mute"].as_bool().unwrap_or(false);
                    s.tl["tracks"][tr]["mute"] = json!(!m);
                    dirty = true;
                }
                2 => {
                    s.tl["tracks"].as_array_mut().unwrap().remove(tr);
                    s.track = None;
                    s.sel = Sel::None;
                    dirty = true;
                }
                _ => {
                    s.track = Some(tr);
                    s.sel = Sel::None;
                    if s.tl["tracks"][tr]["type"] == "clip" {
                        sel_ch = s.tl["tracks"][tr]["ch"].as_u64();
                    }
                }
            },
            Hit::Clip { tr, it: Some((mut k, part)), .. } => {
                if alt {
                    let mut c = s.tl["tracks"][tr]["items"][k].clone();
                    let nid = s.tl["nid"].as_i64().unwrap_or(50) + 1;
                    s.tl["nid"] = json!(nid);
                    c["id"] = json!(nid);
                    c.as_object_mut().unwrap().remove("gen");
                    let items = s.tl["tracks"][tr]["items"].as_array_mut().unwrap();
                    items.push(c);
                    k = items.len() - 1;
                    dirty = true;
                }
                let it = s.tl["tracks"][tr]["items"][k].clone();
                s.sel = Sel::Item(tr, k);
                s.track = Some(tr);
                d = Some(Drag::Clip { tr, k, part, x0: x, t0: f(&it, "t", 0.0), d0: f(&it, "d", 1.0), in0: f(&it, "in", 0.0) });
            }
            Hit::Clip { tr, it: None, t } | Hit::Cue { tr, it: None, t } => {
                s.track = Some(tr);
                s.sel = Sel::None;
                do_seek = Some(t);
                d = Some(Drag::Scrub);
            }
            Hit::Auto { tr, key, t, v } => {
                let k = match key {
                    Some(k) => k,
                    None => {
                        let dur = f(&s.tl, "dur", 60.0);
                        let kt = snap_t(&s.tl, t).min(dur);
                        let keys = s.tl["tracks"][tr]["keys"].as_array_mut().unwrap();
                        keys.push(json!({ "t": kt, "v": v }));
                        dirty = true;
                        keys.len() - 1
                    }
                };
                s.sel = Sel::Key(tr, k);
                s.track = Some(tr);
                d = Some(Drag::Key { tr, k });
            }
            Hit::Cue { tr, it: Some(k), .. } => {
                s.sel = Sel::Item(tr, k);
                s.track = Some(tr);
                let t0 = f(&s.tl["tracks"][tr]["items"][k], "t", 0.0);
                d = Some(Drag::Cue { tr, k, x0: x, t0 });
            }
            Hit::None => {}
        }
        s.drag = d;
    });
    if let Some(ch) = sel_ch {
        if let Some(ui) = cur_ui() {
            ui.global::<crate::Mix>().set_sel_ch(ch as i32);
        }
    }
    if let Some(t) = do_seek {
        seek(t);
    }
    if dirty {
        changed();
    } else {
        push();
    }
}

fn drag(x: f64, y: f64) {
    let mut do_seek = None;
    let moved = ST.with(|s| {
        let mut s = s.borrow_mut();
        let Some(d) = s.drag.clone() else { return false };
        let z = zoom(&s.tl);
        let t_at = s.sx + (x - TLH) / z;
        match d {
            Drag::Scrub => {
                do_seek = Some(t_at);
                false
            }
            Drag::Loop(a) => {
                let b = snap_t(&s.tl, t_at);
                s.tl["la"] = json!(a.min(b));
                s.tl["lb"] = json!(a.max(b));
                true
            }
            Drag::Clip { tr, k, part, x0, t0, d0, in0 } => {
                let dt = (x - x0) / z;
                let tl_c = s.tl.clone();
                match part {
                    0 => {
                        let nt = snap_t(&tl_c, t0 + dt);
                        s.tl["tracks"][tr]["items"][k]["t"] = json!(nt);
                        // trascinata su un'altra traccia dello stesso tipo
                        if let Some(r) = rows(&tl_c).into_iter().find(|r| y >= r.y && y < r.y + r.h) {
                            if r.tr != tr && tl_c["tracks"][r.tr]["type"] == tl_c["tracks"][tr]["type"] {
                                let it = s.tl["tracks"][tr]["items"].as_array_mut().unwrap().remove(k);
                                let dst = s.tl["tracks"][r.tr]["items"].as_array_mut().unwrap();
                                dst.push(it);
                                let nk = dst.len() - 1;
                                s.sel = Sel::Item(r.tr, nk);
                                s.track = Some(r.tr);
                                s.drag = Some(Drag::Clip { tr: r.tr, k: nk, part, x0, t0, d0, in0 });
                            }
                        }
                    }
                    1 => {
                        let nt = clamp(snap_t(&tl_c, t0 + dt), 0.0, t0 + d0 - 0.05);
                        let it = &mut s.tl["tracks"][tr]["items"][k];
                        it["d"] = json!(d0 - (nt - t0));
                        it["in"] = json!((in0 + (nt - t0)).max(0.0));
                        it["t"] = json!(nt);
                    }
                    _ => {
                        let nd = (snap_t(&tl_c, t0 + d0 + dt) - t0).max(0.05);
                        s.tl["tracks"][tr]["items"][k]["d"] = json!(nd);
                    }
                }
                true
            }
            Drag::Key { tr, k } => {
                let tl_c = s.tl.clone();
                let dur = f(&tl_c, "dur", 60.0);
                let Some(r) = rows(&tl_c).into_iter().find(|r| r.tr == tr) else { return false };
                let (_, lo, hi, _) = lpar_of(&s.lpar, tl_c["tracks"][tr]["path"].as_str().unwrap_or(""));
                let v = clamp(lo + (r.y + r.h - 6.0 - y) / (r.h - 12.0) * (hi - lo), lo, hi);
                let kv = &mut s.tl["tracks"][tr]["keys"][k];
                kv["t"] = json!(clamp(snap_t(&tl_c, t_at), 0.0, dur));
                kv["v"] = json!(v);
                true
            }
            Drag::Cue { tr, k, x0, t0 } => {
                let nt = snap_t(&s.tl.clone(), t0 + (x - x0) / z);
                s.tl["tracks"][tr]["items"][k]["t"] = json!(nt);
                true
            }
        }
    });
    if let Some(t) = do_seek {
        seek(t);
        push();
    } else if moved {
        // durante il trascinamento: il motore segue subito (vtl.set e' leggero)
        crate::undo::mark();
        send_engine();
        push();
    }
}

fn up() {
    let changed_now = ST.with(|s| {
        let mut s = s.borrow_mut();
        let Some(d) = s.drag.take() else { return false };
        match d {
            Drag::Key { tr, k } => {
                // punti in ordine di tempo; la selezione segue il punto
                let keys = s.tl["tracks"][tr]["keys"].as_array().cloned().unwrap_or_default();
                let moving = keys.get(k).cloned();
                let mut sorted = keys.clone();
                sorted.sort_by(|a, b| f(a, "t", 0.0).total_cmp(&f(b, "t", 0.0)));
                if let Some(m) = moving {
                    if let Some(nk) = sorted.iter().position(|x| *x == m) {
                        s.sel = Sel::Key(tr, nk);
                    }
                }
                s.tl["tracks"][tr]["keys"] = json!(sorted);
                true
            }
            Drag::Loop(_) => {
                if f(&s.tl, "lb", 0.0) - f(&s.tl, "la", 0.0) < 0.05 {
                    s.tl["loop"] = json!(false);
                }
                true
            }
            Drag::Scrub => false,
            _ => true,
        }
    });
    if changed_now {
        changed();
    }
}

fn dbl(x: f64, y: f64) {
    let mut add_clip = None;
    let mut add_audio = None;
    let mut dirty = false;
    ST.with(|s| {
        let mut s = s.borrow_mut();
        match hit(&s, x, y) {
            Hit::Clip { tr, it: None, t } => {
                if s.tl["tracks"][tr]["type"] == "clip" {
                    add_clip = Some((tr, snap_t(&s.tl, t)));
                } else if s.tl["tracks"][tr]["type"] == "black" {
                    // blocco nero: 8 s (fino al blocco dopo), entrata e uscita di 1 s
                    let t = snap_t(&s.tl, t);
                    let nx = s.tl["tracks"][tr]["items"].as_array().and_then(|a| a.iter().map(|x| f(x, "t", 0.0)).filter(|&x| x > t + 0.01).min_by(|a, b| a.total_cmp(b)));
                    let d = nx.filter(|nx| nx - t >= 1.0).map(|nx| (nx - t).min(8.0)).unwrap_or(8.0);
                    let nid = s.tl["nid"].as_i64().unwrap_or(50) + 1;
                    s.tl["nid"] = json!(nid);
                    let items = s.tl["tracks"][tr]["items"].as_array_mut().unwrap();
                    items.push(json!({ "id": nid, "t": t, "d": d, "fi": 1, "fo": 1 }));
                    let k = items.len() - 1;
                    if t + d > f(&s.tl, "dur", 60.0) {
                        s.tl["dur"] = json!((t + d).ceil());
                    }
                    s.sel = Sel::Item(tr, k);
                    s.track = Some(tr);
                    dirty = true;
                } else if s.tl["tracks"][tr]["type"] == "audio" {
                    add_audio = Some((tr, snap_t(&s.tl, t)));
                }
            }
            Hit::Auto { tr, key: Some(k), .. } => {
                s.tl["tracks"][tr]["keys"].as_array_mut().unwrap().remove(k);
                s.sel = Sel::None;
                dirty = true;
            }
            Hit::Cue { tr, it: None, t } => {
                let nid = s.tl["nid"].as_i64().unwrap_or(50) + 1;
                s.tl["nid"] = json!(nid);
                let ft = mixer_ui::with(|m| m.fade_time);
                let t = snap_t(&s.tl, t);
                let items = s.tl["tracks"][tr]["items"].as_array_mut().unwrap();
                items.push(json!({ "id": nid, "t": t, "k": 0, "f": ft }));
                s.sel = Sel::Item(tr, items.len() - 1);
                dirty = true;
            }
            _ => {}
        }
    });
    if let Some((tr, t)) = add_clip {
        add_clip_at(tr, t);
    } else if let Some((tr, t)) = add_audio {
        place_audio(Some(tr), t);
    } else if dirty {
        changed();
    }
}

/// + Traccia audio (tlNewAudioTrack della v8): prima della traccia dei cue
fn new_audio_track(s: &mut St) -> usize {
    let nid = s.tl["nid"].as_i64().unwrap_or(50) + 1;
    s.tl["nid"] = json!(nid);
    let trs = s.tl["tracks"].as_array_mut().unwrap();
    let ci = trs.iter().position(|x| x["type"] == "cue").unwrap_or(trs.len());
    trs.insert(ci, json!({ "id": nid, "type": "audio", "mute": false, "items": [] }));
    ci
}

fn add_audio_track() {
    if read_only() {
        return;
    }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let tr = new_audio_track(&mut s);
        s.track = Some(tr);
        s.sel = Sel::None;
    });
    changed();
}

/// + Audio… (tlPlaceAudio della v8): i file scelti uno dopo l'altro sulla traccia audio, dal punto t.
/// Un nome gia' usato nella timeline viene solo ricollegato. La durata la misura il motore (`probe`)
fn place_audio(tr: Option<usize>, t: f64) {
    if read_only() {
        return;
    }
    let used: Vec<String> = ST.with(|s| {
        let s = s.borrow();
        s.tl["tracks"].as_array().into_iter().flatten().filter(|x| x["type"] == "audio").flat_map(|x| x["items"].as_array().cloned().unwrap_or_default()).filter_map(|it| it["src"].as_str().map(|x| x.trim_start_matches("a:").to_string())).collect()
    });
    let names = abin::pick("Audio per la timeline", true);
    if names.is_empty() {
        return;
    }
    let mut relinked = 0;
    let mut added = 0;
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let mut tr = tr.filter(|&k| s.tl["tracks"][k]["type"] == "audio");
        let mut t = t;
        let mut last = None;
        for n in &names {
            if used.contains(n) {
                relinked += 1;
                continue;
            }
            let k = match tr {
                Some(k) => k,
                None => {
                    let k = new_audio_track(&mut s);
                    tr = Some(k);
                    k
                }
            };
            let d = abin::find(n).and_then(|p| DURS.with(|m| m.borrow().get(&p).copied())).filter(|d| *d > 0.0);
            let nid = s.tl["nid"].as_i64().unwrap_or(50) + 1;
            s.tl["nid"] = json!(nid);
            let mut it = json!({ "id": nid, "t": t, "d": d.unwrap_or(10.0), "src": format!("a:{n}"), "fi": 0, "fo": 0, "vol": 1, "in": 0 });
            if d.is_none() {
                // durata vera appena il motore l'ha misurata (adopt)
                it["dauto"] = json!(true);
                if let Some(p) = abin::find(n) {
                    ask_dur(&p);
                }
            }
            t += f(&it, "d", 10.0);
            let items = s.tl["tracks"][k]["items"].as_array_mut().unwrap();
            items.push(it);
            last = Some((k, items.len() - 1));
            added += 1;
        }
        if let Some((k, i)) = last {
            if t > f(&s.tl, "dur", 60.0) {
                s.tl["dur"] = json!(t.ceil());
            }
            s.sel = Sel::Item(k, i);
            s.track = Some(k);
        }
    });
    changed();
    toast(match (added, relinked) {
        (0, 0) => "File audio già caricati".into(),
        (0, r) => format!("{r} file audio ricollegati"),
        (a, 0) => if a == 1 { "Audio aggiunto alla timeline".into() } else { format!("{a} audio aggiunti alla timeline") },
        (a, r) => format!("{a} audio aggiunti · {r} ricollegati"),
    });
}

/// tlAddClip della v8: la sorgente del canale, 8 s (o il video intero), fino alla clip dopo
fn add_clip_at(tr: usize, t: f64) {
    if read_only() {
        return;
    }
    let ch = ST.with(|s| s.borrow().tl["tracks"][tr]["ch"].as_u64().unwrap_or(0) as usize);
    let (csrc, cdur) = mixer_ui::with(|m| m.chans.get(ch).map(|c| (c.src.clone(), c.dur)).unwrap_or_default());
    let mut src = csrc.clone();
    let mut d = 8.0;
    if let Some(p) = csrc.strip_prefix("m:") {
        src = format!("m:{}", file_name(p));
        if cdur > 0.0 {
            d = cdur;
        }
    } else if csrc.starts_with("cam:") {
        src = "webcam".into();
    } else if csrc.is_empty() || csrc.starts_with("ndi:") || csrc.starts_with("canvas:") {
        src = "plasma".into();
    }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let nx = s.tl["tracks"][tr]["items"].as_array().and_then(|a| a.iter().map(|x| f(x, "t", 0.0)).filter(|&x| x > t + 0.01).min_by(|a, b| a.total_cmp(b)));
        if let Some(nx) = nx {
            if nx - t >= 1.0 {
                d = d.min(nx - t);
            }
        }
        let nid = s.tl["nid"].as_i64().unwrap_or(50) + 1;
        s.tl["nid"] = json!(nid);
        let items = s.tl["tracks"][tr]["items"].as_array_mut().unwrap();
        items.push(json!({ "id": nid, "t": t, "d": d, "src": src, "fi": 0, "fo": 0, "op": 1, "in": 0 }));
        let k = items.len() - 1;
        if t + d > f(&s.tl, "dur", 60.0) {
            s.tl["dur"] = json!((t + d).ceil());
        }
        s.sel = Sel::Item(tr, k);
        s.track = Some(tr);
    });
    changed();
}

fn delete_sel() {
    if read_only() {
        return;
    }
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        match s.sel {
            Sel::Item(tr, k) => {
                if let Some(a) = s.tl["tracks"][tr]["items"].as_array_mut() {
                    if k < a.len() {
                        a.remove(k);
                    }
                }
            }
            Sel::Key(tr, k) => {
                if let Some(a) = s.tl["tracks"][tr]["keys"].as_array_mut() {
                    if k < a.len() {
                        a.remove(k);
                    }
                }
            }
            Sel::None => return false,
        }
        s.sel = Sel::None;
        true
    });
    if done {
        changed();
    }
}

fn nudge(n: i32) {
    if read_only() {
        return;
    }
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        let st = { let x = snap_step(&s.tl); if x > 0.0 { x } else { 0.1 } };
        let o = match s.sel {
            Sel::Item(tr, k) => &mut s.tl["tracks"][tr]["items"][k],
            Sel::Key(tr, k) => &mut s.tl["tracks"][tr]["keys"][k],
            Sel::None => return false,
        };
        let t = (f(o, "t", 0.0) + n as f64 * st).max(0.0);
        o["t"] = json!(t);
        true
    });
    if done {
        changed();
    }
}

/// campo dell'ispettore modificato
fn ed(key: &str, val: &str) {
    if read_only() {
        return;
    }
    let x: Option<f64> = val.trim().replace(',', ".").parse().ok().filter(|x: &f64| x.is_finite());
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        let lpar = s.lpar.clone();
        match (s.sel, key) {
            // audio del video e audioreattivita' della clip ("1" / "0"); di base accesi: si scrive solo il no
            (Sel::Item(tr, k), "audio" | "ar") => {
                let it = &mut s.tl["tracks"][tr]["items"][k];
                if val == "1" {
                    if let Some(o) = it.as_object_mut() {
                        o.remove(key);
                    }
                } else {
                    it[key] = json!(false);
                }
                true
            }
            (Sel::Item(tr, k), "text") => {
                let it = &mut s.tl["tracks"][tr]["items"][k];
                if !it["txt"].is_object() {
                    it["txt"] = json!({});
                }
                it["txt"]["t"] = json!(val);
                true
            }
            (Sel::Item(tr, k), _) => {
                let Some(x) = x else { return false };
                let it = &mut s.tl["tracks"][tr]["items"][k];
                let d = f(it, "d", 1.0);
                let v = match key {
                    "t" | "in" => x.max(0.0),
                    "d" => x.max(0.05),
                    "fi" | "fo" => clamp(x, 0.0, d),
                    "op" => clamp(x, 0.0, 1.0),
                    "vol" => clamp(x, 0.0, 2.0),
                    "f" => x.max(0.0),
                    _ => x,
                };
                it[key] = json!(v);
                true
            }
            (Sel::Key(tr, k), "t" | "v") => {
                let Some(x) = x else { return false };
                let (_, lo, hi, _) = lpar_of(&lpar, s.tl["tracks"][tr]["path"].as_str().unwrap_or(""));
                let v = if key == "v" { clamp(x, lo, hi) } else { x.max(0.0) };
                s.tl["tracks"][tr]["keys"][k][key] = json!(v);
                true
            }
            _ => false,
        }
    });
    if done {
        crate::undo::mark();
        store();
        send_engine();
        // senza ridisegnare i campi mentre si scrive
        if let Some(ui) = cur_ui() {
            ui.global::<Tl>().set_editing(true);
            push();
            ui.global::<Tl>().set_editing(false);
        }
    }
}

fn ed_idx(key: &str, i: i32) {
    if read_only() {
        return;
    }
    let mut no = None;
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        let lpar = s.lpar.clone();
        match key {
            "src" => {
                let Sel::Item(tr, k) = s.sel else { return false };
                let ch = s.tl["tracks"][tr]["ch"].as_u64().unwrap_or(0) as usize;
                let cur = s.tl["tracks"][tr]["items"][k]["src"].as_str().unwrap_or("").to_string();
                let opts = if s.tl["tracks"][tr]["type"] == "audio" { audio_opts(&cur) } else { src_opts(ch, &cur) };
                let Some(o) = opts.get(i.max(0) as usize).cloned() else { return false };
                let it = &mut s.tl["tracks"][tr]["items"][k];
                it["src"] = json!(o.0);
                if o.0 != cur {
                    // il look era dell'altro generatore
                    if let Some(m) = it.as_object_mut() { m.remove("look"); }
                }
                true
            }
            "look" => {
                let Sel::Item(tr, k) = s.sel else { return false };
                let ch = s.tl["tracks"][tr]["ch"].as_u64().unwrap_or(0) as usize;
                let it = &mut s.tl["tracks"][tr]["items"][k];
                let src = it["src"].as_str().unwrap_or("").to_string();
                match look_opts(ch, it).0.into_iter().nth(i.max(0) as usize).map(|o| o.1) {
                    Some(Look::Canale) => { it.as_object_mut().map(|m| m.remove("look")); }
                    Some(Look::Suo(l)) => it["look"] = l,
                    Some(Look::Copia) => {
                        let ora = crate::mixer_ui::with(|m| m.chans.get(ch).is_some_and(|c| c.src == src).then(|| m.vj_look(ch)).flatten());
                        let (Some(v), Some(c)) = (ora, catalogo::campo(&src)) else {
                            no = Some(format!("CH{} adesso non ha {}: caricalo sul canale, regolalo, poi copialo nella clip", ch + 1, show::src_label(&src)));
                            return false;
                        };
                        it["look"] = json!({ "nome": "Dal canale", "k": c, "v": v });
                    }
                    None => return false,
                }
                true
            }
            "scene" => {
                let Sel::Item(tr, k) = s.sel else { return false };
                s.tl["tracks"][tr]["items"][k]["k"] = json!(i.clamp(0, 7));
                true
            }
            // audioreattivita' della clip: come il canale, FX audio suoi, no
            "armode" => {
                let Sel::Item(tr, k) = s.sel else { return false };
                let ch = s.tl["tracks"][tr]["ch"].as_u64().map(|c| c as usize);
                clipaud::set_mode(&mut s.tl["tracks"][tr]["items"][k], i, ch);
                true
            }
            "lane" | "mode" => {
                let tr = match s.sel {
                    Sel::Key(tr, _) => tr,
                    _ => match s.track {
                        Some(t) => t,
                        None => return false,
                    },
                };
                if key == "mode" {
                    s.tl["tracks"][tr]["mode"] = json!(MODES[i.clamp(0, 2) as usize]);
                } else if let Some(p) = lpar.get(i.max(0) as usize) {
                    s.tl["tracks"][tr]["path"] = json!(p.0);
                }
                true
            }
            _ => false,
        }
    });
    if let Some(m) = no {
        toast(m);
        LOOK_VISTO.with(|v| v.borrow_mut().clear());
        push(); // la scelta torna com'era
    }
    if done {
        changed();
    }
}

/// FX audio della clip selezionata: banda o quanto dell'effetto k
fn clip_aud(k: i32, band: Option<usize>, amount: Option<f64>) {
    if read_only() {
        return;
    }
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        let Sel::Item(tr, i) = s.sel else { return false };
        clipaud::set(&mut s.tl["tracks"][tr]["items"][i], k.max(0) as usize, band, amount)
    });
    if done {
        changed();
    }
}

/// + Automazione: corsia nuova con un punto al playhead col valore del banco
fn add_lane(i: i32) {
    if read_only() {
        return;
    }
    if i <= 0 {
        return;
    }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let Some(p) = s.lpar.get(i as usize - 1).cloned() else { return };
        let v = bank_value(&p.0, p.4);
        let t = snap_t(&s.tl, s.t);
        let nid = s.tl["nid"].as_i64().unwrap_or(50) + 1;
        s.tl["nid"] = json!(nid);
        let trs = s.tl["tracks"].as_array_mut().unwrap();
        let ci = trs.iter().position(|x| x["type"] == "cue").unwrap_or(trs.len());
        trs.insert(ci, json!({ "id": nid, "type": "auto", "path": p.0, "mode": "linear", "mute": false, "keys": [{ "t": t, "v": v }] }));
        s.sel = Sel::Key(ci, 0);
        s.track = Some(ci);
    });
    changed();
}

/// + Punto dal banco: un punto al playhead col valore attuale
fn capture() {
    if read_only() {
        return;
    }
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        let tr = match s.sel {
            Sel::Key(tr, _) => tr,
            _ => match s.track {
                Some(t) if s.tl["tracks"][t]["type"] == "auto" => t,
                _ => return false,
            },
        };
        let p = s.tl["tracks"][tr]["path"].as_str().unwrap_or("").to_string();
        let (_, _, _, def) = lpar_of(&s.lpar, &p);
        let v = bank_value(&p, def);
        let t = snap_t(&s.tl, s.t);
        let keys = s.tl["tracks"][tr]["keys"].as_array_mut().unwrap();
        keys.retain(|k| (f(k, "t", 0.0) - t).abs() > 1e-6);
        keys.push(json!({ "t": t, "v": v }));
        keys.sort_by(|a, b| f(a, "t", 0.0).total_cmp(&f(b, "t", 0.0)));
        let k = keys.iter().position(|k| (f(k, "t", 0.0) - t).abs() < 1e-6).unwrap_or(0);
        s.sel = Sel::Key(tr, k);
        true
    });
    if done {
        changed();
    }
}

fn lane_clear() {
    if read_only() {
        return;
    }
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        let tr = match s.sel {
            Sel::Key(tr, _) => tr,
            _ => match s.track {
                Some(t) => t,
                None => return false,
            },
        };
        s.tl["tracks"][tr]["keys"] = json!([]);
        s.sel = Sel::None;
        true
    });
    if done {
        changed();
    }
}

/// Durata = file: la clip dura quanto il video (dal punto di ingresso)
fn fit_media() {
    if read_only() {
        return;
    }
    let mut wait = false;
    let pending = &mut wait;
    let done = ST.with(|s| {
        let mut s = s.borrow_mut();
        let Sel::Item(tr, k) = s.sel else { return false };
        let ch = s.tl["tracks"][tr]["ch"].as_u64().unwrap_or(0) as usize;
        let src = s.tl["tracks"][tr]["items"][k]["src"].as_str().unwrap_or("").to_string();
        if let Some(n) = src.strip_prefix("a:") {
            let Some(d) = abin::find(n).and_then(|p| DURS.with(|m| m.borrow().get(&p).copied())).filter(|d| *d > 0.0) else {
                if let Some(p) = abin::find(n) {
                    ask_dur(&p);
                    s.tl["tracks"][tr]["items"][k]["dauto"] = json!(true);
                    *pending = true;
                }
                return false;
            };
            let it = &mut s.tl["tracks"][tr]["items"][k];
            it["d"] = json!((d - f(it, "in", 0.0)).max(0.05));
            return true;
        }
        let (csrc, cdur) = mixer_ui::with(|m| m.chans.get(ch).map(|c| (c.src.clone(), c.dur)).unwrap_or_default());
        let Some(n) = src.strip_prefix("m:") else { return false };
        if cdur <= 0.0 || file_name(csrc.trim_start_matches("m:")) != n {
            return false;
        }
        let it = &mut s.tl["tracks"][tr]["items"][k];
        let d = (cdur - f(it, "in", 0.0)).max(0.05);
        it["d"] = json!(d);
        true
    });
    if done {
        changed();
    } else if wait {
        toast("Misuro la durata del file audio: la clip si aggiorna da sola".into());
    } else {
        toast("Durata del file: caricalo nel canale (bin) e riprova".into());
    }
}

fn clear() {
    if read_only() {
        return;
    }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let trs = s.tl["tracks"].as_array_mut().unwrap();
        trs.retain(|t| t["type"] != "auto");
        for t in trs.iter_mut() {
            if t["items"].is_array() {
                t["items"] = json!([]);
            }
        }
        s.sel = Sel::None;
        s.track = None;
    });
    engine::send(json!({ "cmd": "vtl.stop" }));
    changed();
    toast("Timeline svuotata".into());
}

fn set_field(key: &str, v: Value) {
    if read_only() {
        return;
    }
    ST.with(|s| s.borrow_mut().tl[key] = v);
    changed();
}

/// "2 peer · 120 BPM · 3.2" oppure "attende la battuta"
fn link_str(lk: &Value) -> String {
    if lk["on"].as_bool() != Some(true) {
        return String::new();
    }
    let p = lk["peers"].as_u64().unwrap_or(0);
    let peers = if p == 0 { "nessun peer".to_string() } else if p == 1 { "1 peer".to_string() } else { format!("{p} peer") };
    let bpm = lk["bpm"].as_f64().unwrap_or(120.0);
    if lk["wait"].as_bool() == Some(true) {
        return format!("{peers} · {bpm:.1} BPM · attende la battuta");
    }
    let beat = lk["beat"].as_f64().unwrap_or(0.0).max(0.0).floor() as i64;
    format!("{peers} · {bpm:.1} BPM · {}.{}", beat / 4 + 1, beat % 4 + 1)
}

fn wire(ui: &AppWindow) {
    let g = ui.global::<Tl>();
    g.on_play(|| engine::send(json!({ "cmd": "vtl.play" })));
    g.on_stop(|| engine::send(json!({ "cmd": "vtl.stop" })));
    // modalita' progetto: segue l'orologio dello show; spento = banco manuale (LIVE)
    g.on_show_follow_toggle(|| {
        let on = ST.with(|s| s.borrow().follow);
        // con uno show caricato decide lo show (interruttore LIVE / TIMELINE dell'app Show): al motore
        // lo rimanda l'app Show, che altrimenti rimetterebbe il suo valore
        if crate::set::show_follow(!on) {
            return;
        }
        engine::send(json!({ "cmd": "vtl.follow", "on": !on }));
    });
    // Link si accende col BPM della timeline; da li' in poi il tempo e' quello della sessione
    g.on_link_toggle(|| {
        let (on, bpm) = ST.with(|s| {
            let s = s.borrow();
            (s.link["on"].as_bool().unwrap_or(false), f(&s.tl, "bpm", 120.0))
        });
        engine::send(json!({ "cmd": "link", "on": !on, "bpm": bpm }));
    });
    g.on_home(|| {
        ST.with(|s| s.borrow_mut().sx = 0.0);
        seek(0.0);
        push();
    });
    g.on_ptr(|k, x, y, shift, alt| ptr(k, x as f64, y as f64, shift, alt));
    g.on_wheel(|ctrl, dy, x| {
        ST.with(|s| {
            let mut s = s.borrow_mut();
            let z = zoom(&s.tl);
            if ctrl {
                let t = s.sx + (x as f64 - TLH) / z;
                let nz = clamp(z * (dy as f64 * 0.0015).exp(), 1.0, 200.0);
                s.tl["zoom"] = json!(nz);
                s.sx = (t - (x as f64 - TLH) / nz).max(0.0);
            } else {
                s.sx = (s.sx - dy as f64 / z).max(0.0);
            }
        });
        push();
    });
    g.on_scroll(|v| {
        ST.with(|s| s.borrow_mut().sx = (v as f64).max(0.0));
        push();
    });
    g.on_view_w(|w| {
        ST.with(|s| s.borrow_mut().view_w = w as f64);
        push();
    });
    g.on_zoom_set(|z| {
        ST.with(|s| s.borrow_mut().tl["zoom"] = json!(clamp(z as f64, 1.0, 200.0)));
        push();
    });
    g.on_set_dur(|v| {
        if let Ok(x) = v.trim().replace(',', ".").parse::<f64>() {
            set_field("dur", json!(clamp(x, 1.0, 36000.0)));
        }
    });
    g.on_set_bpm(|v| {
        if let Ok(x) = v.trim().replace(',', ".").parse::<f64>() {
            set_field("bpm", json!(clamp(x, 20.0, 300.0)));
        }
    });
    g.on_set_snap(|i| set_field("snap", json!(SNAPS[i.clamp(0, 5) as usize])));
    g.on_set_loop(|b| set_field("loop", json!(b)));
    g.on_set_follow(|b| set_field("follow", json!(b)));
    g.on_set_auto(|b| {
        set_field("fromShow", json!(b));
        if b {
            from_show(true, false);
        }
    });
    g.on_add_clip(|| {
        let (tr, t) = ST.with(|s| {
            let s = s.borrow();
            let sel_ch = cur_ui().map(|u| u.global::<crate::Mix>().get_sel_ch()).unwrap_or(0).max(0) as u64;
            let tr = s.track.filter(|&t| s.tl["tracks"][t]["type"] == "clip").or_else(|| s.tl["tracks"].as_array().and_then(|a| a.iter().position(|x| x["type"] == "clip" && x["ch"].as_u64() == Some(sel_ch))));
            (tr, snap_t(&s.tl, s.t))
        });
        if let Some(tr) = tr {
            add_clip_at(tr, t);
        }
    });
    g.on_add_lane(add_lane);
    g.on_from_show(|| from_show(false, false));
    g.on_clear(clear);
    g.on_del(delete_sel);
    g.on_nudge(nudge);
    g.on_ed(|k, v| ed(k.as_str(), v.as_str()));
    g.on_ed_idx(|k, i| ed_idx(k.as_str(), i));
    g.on_aud_band(|k, b| clip_aud(k, Some(b.max(0) as usize), None));
    g.on_aud_amount(|k, v| clip_aud(k, None, Some(v as f64)));
    g.on_capture(capture);
    g.on_lane_clear(lane_clear);
    g.on_fit_media(fit_media);
    g.on_add_audio_track(add_audio_track);
    g.on_add_audio(|| {
        let (tr, t) = ST.with(|s| {
            let s = s.borrow();
            (s.track.filter(|&k| s.tl["tracks"][k]["type"] == "audio"), snap_t(&s.tl, s.t))
        });
        place_audio(tr, t);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fix_tl_aggiunge_tracce_e_toglie_canali_mancanti() {
        let t = fix_tl(&def_tl(), 2);
        let trs = t["tracks"].as_array().unwrap();
        assert_eq!(trs.iter().filter(|x| x["type"] == "clip").count(), 2);
        assert!(!trs.iter().any(|x| x["path"] == "ch.2.fader"), "corsia di un canale che non c'e'");
        let e = empty_tl(3);
        let trs = e["tracks"].as_array().unwrap();
        assert_eq!(trs.iter().filter(|x| x["type"] == "clip").count(), 3);
        assert_eq!(trs.iter().filter(|x| x["type"] == "cue").count(), 1);
        assert_eq!(fix_tl(&Value::Null, 4)["tracks"].as_array().unwrap().len(), 8);
    }

    #[test]
    fn look_della_clip_nell_ispettore() {
        // il look come lo scrive la Plancia (catalogo passato da JavaScript: 1 e non 1.0) si riconosce nell'elenco
        let l = catalogo::per_clip("cristalli")[2].clone();
        let mut js = l.clone();
        for v in js["v"].as_object_mut().unwrap().values_mut() {
            if let Some(x) = v.as_f64().filter(|x| x.fract() == 0.0) { *v = json!(x as i64); }
        }
        let (o, qui) = look_opts(1, &json!({ "src": "cristalli", "look": js }));
        assert_eq!((qui, o[qui].0.as_str()), (3, l["nome"].as_str().unwrap()));
        assert!(o.last().unwrap().0.starts_with("Copia CH2"));
        // ritoccato: resta quello della clip, in cima
        js["v"]["vel"] = json!(0.123);
        let (o, qui) = look_opts(1, &json!({ "src": "cristalli", "look": js }));
        assert!(qui == 1 && o[1].0.ends_with("(nella clip)"));
        assert_eq!(look_opts(0, &json!({ "src": "cristalli" })).1, 0);
        assert!(look_opts(0, &json!({ "src": "plasma" })).0.is_empty());
        assert_eq!(clip_flags(&json!({ "look": { "nome": "Magma" } })), " · Magma");
    }

    #[test]
    fn traccia_nero_una_sola_in_cima() {
        let t = fix_tl(&def_tl(), 4);
        assert_eq!(t["tracks"][0]["type"], "black");
        // spostata in fondo e doppia: torna una sola, in cima, con i suoi blocchi
        let mut v = t.clone();
        let mut trs = v["tracks"].as_array().unwrap().clone();
        let mut b = trs.remove(0);
        b["items"] = json!([{ "id": 99, "t": 5, "d": 4, "fi": 1, "fo": 1 }]);
        trs.push(b);
        trs.push(json!({ "id": 98, "type": "black", "items": [] }));
        v["tracks"] = json!(trs);
        let f2 = fix_tl(&v, 4);
        let trs = f2["tracks"].as_array().unwrap();
        assert_eq!(trs.iter().filter(|x| x["type"] == "black").count(), 1);
        assert_eq!(trs[0]["items"][0]["id"], 99);
    }

    #[test]
    fn snap_e_corsie() {
        let tl = def_tl();
        assert!((snap_step(&tl) - 0.5).abs() < 1e-9);
        assert!((snap_t(&tl, 1.3) - 1.5).abs() < 1e-9);
        assert_eq!(eval("smooth", &[(0.0, 0.0), (14.0, 0.0), (20.0, 1.0)], 17.0).map(|v| (v * 100.0).round()), Some(50.0));
        assert_eq!(build_lpar(4).len(), 2 + 4 * (3 + crate::mixer::NFX));
    }

    // 16/12: la bandierina di una cue di scena (luci) si trascina col mouse come le clip,
    // anche con l'orologio dello show. Solo giu' e trascina: su() scriverebbe il file vero.
    #[test]
    fn cue_di_scena_si_trascina() {
        for follow in [false, true] {
            ST.with(|s| {
                let mut s = s.borrow_mut();
                *s = St::default();
                s.follow = follow;
                let tl = &mut s.tl;
                let ci = tl["tracks"].as_array().unwrap().iter().position(|x| x["type"] == "cue").unwrap();
                tl["tracks"][ci]["items"] = json!([{ "id": 90, "t": 5.0, "k": 0, "f": 1 }]);
            });
            let (x, y, ci) = ST.with(|s| {
                let s = s.borrow();
                let r = rows(&s.tl).into_iter().find(|r| s.tl["tracks"][r.tr]["type"] == "cue").unwrap();
                (TLH + (5.0 - s.sx) * zoom(&s.tl) + 10.0, r.y + 10.0, r.tr)
            });
            down(x, y, false, false);
            drag(x + 70.0, y);
            drag(x + 140.0, y);
            let t = ST.with(|s| {
                let mut s = s.borrow_mut();
                s.drag = None;
                f(&s.tl["tracks"][ci]["items"][0], "t", 0.0)
            });
            assert!(t > 5.0 + 9.0, "cue ferma a {t} (orologio {follow})");
        }
    }
}

/// durata di un file (video o audio) misurata dal motore; la prima volta la chiede e risponde None
pub fn media_dur(path: &str) -> Option<f64> {
    let d = DURS.with(|m| m.borrow().get(path).copied());
    if d.is_none() {
        ask_dur(path);
    }
    d.filter(|d| *d > 0.0)
}
