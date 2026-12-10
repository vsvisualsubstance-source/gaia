//! Registrazione della Regia Standalone (10/12/2026, docs/regia-standalone.md): il pannello
//! Registrazione, Esporta sequenza (scaletta) ed Esporta timeline. Le impostazioni sono il
//! `recCfg` della v8 (src, br, fps, asrc; qui anche adev e dir) e stanno nel set; registra il
//! motore (rec.start/rec.stop, exp.seq/exp.tl/exp.stop) e lo stato torna in `rec` ed `exp`.

use crate::{AppWindow, Rec, common, engine, mixer_ui, outputs, set, show};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::Ordering;

const BRS: [f64; 5] = [8.0, 16.0, 30.0, 50.0, 80.0];
const FPSS: [f64; 4] = [25.0, 30.0, 50.0, 60.0];
const ASRCS: [&str; 4] = ["clip", "in", "both", "none"];

#[derive(Default)]
struct St {
    cfg: Value,
    /// sorgenti (chiave del motore, etichetta) e ingressi audio come sono nei menu
    srcs: Vec<(String, String)>,
    devs: Vec<String>,
    on: bool,
    exp: String,
}

thread_local! {
    static ST: RefCell<St> = RefCell::new(St::default());
    static UIW: RefCell<Option<slint::Weak<AppWindow>>> = const { RefCell::new(None) };
}

fn cur_ui() -> Option<AppWindow> {
    UIW.with(|w| w.borrow().as_ref().and_then(|w| w.upgrade()))
}

/// Video\Regia Standalone dell'utente
fn def_dir() -> String {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:/".into());
    format!("{}/Videos/Regia Standalone", home.replace('\\', "/"))
}

fn fix(v: &Value) -> Value {
    let mut c = json!({ "src": "pgm", "br": 16, "fps": 30, "asrc": "clip", "adev": "", "dir": "" });
    if let Some(o) = v.as_object() {
        for k in ["src", "br", "fps", "asrc", "adev", "dir"] {
            if !o.get(k).is_none_or(|x| x.is_null()) {
                c[k] = o[k].clone();
            }
        }
    }
    c
}

fn dir() -> String {
    ST.with(|s| s.borrow().cfg["dir"].as_str().filter(|d| !d.is_empty()).map(String::from)).unwrap_or_else(def_dir)
}

/// il recCfg del set: quello aperto con le impostazioni di adesso (fmt, disk... della v8 restano)
pub fn to_value(base: &Value) -> Value {
    let mut out = if base.is_object() { base.clone() } else { json!({}) };
    ST.with(|s| {
        for (k, x) in s.borrow().cfg.as_object().into_iter().flatten() {
            out[k] = x.clone();
        }
    });
    out
}

pub fn from_set(v: &Value) {
    ST.with(|s| s.borrow_mut().cfg = fix(v));
    if let Some(ui) = cur_ui() {
        push(&ui);
        ui.global::<Rec>().set_tail_s(fmt_num(show::export_plan().2).into());
    }
}

fn fmt_num(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x as i64) } else { format!("{x:.1}") }
}

fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// impostazioni -> interfaccia (menu e scelte)
fn push(ui: &AppWindow) {
    let g = ui.global::<Rec>();
    ST.with(|s| {
        let s = s.borrow();
        let c = &s.cfg;
        let mut srcs: Vec<SharedString> = s.srcs.iter().map(|x| x.1.as_str().into()).collect();
        if srcs.is_empty() {
            srcs = vec!["Programma (PGM)".into()];
        }
        g.set_src_opts(ModelRc::from(Rc::new(VecModel::from(srcs))));
        let mut devs: Vec<SharedString> = vec!["Predefinito".into()];
        devs.extend(s.devs.iter().map(|d| SharedString::from(d.as_str())));
        g.set_dev_opts(ModelRc::from(Rc::new(VecModel::from(devs))));
        let src = c["src"].as_str().unwrap_or("pgm");
        g.set_src_idx(s.srcs.iter().position(|x| x.0 == src).unwrap_or(0) as i32);
        let near = |v: f64, l: &[f64]| l.iter().enumerate().min_by(|a, b| (a.1 - v).abs().total_cmp(&(b.1 - v).abs())).map(|x| x.0).unwrap_or(0) as i32;
        g.set_br_idx(near(c["br"].as_f64().unwrap_or(16.0), &BRS));
        g.set_fps_idx(near(c["fps"].as_f64().unwrap_or(30.0), &FPSS));
        g.set_asrc_idx(ASRCS.iter().position(|a| Some(*a) == c["asrc"].as_str()).unwrap_or(0) as i32);
        let adev = c["adev"].as_str().unwrap_or("");
        g.set_dev_idx(s.devs.iter().position(|d| d == adev).map(|k| k as i32 + 1).unwrap_or(0));
    });
    g.set_dir(dir().replace('/', "\\").into());
}

/// i comandi del motore per registrare con le impostazioni di adesso
fn params(name: &str) -> Value {
    ST.with(|s| {
        let s = s.borrow();
        let c = &s.cfg;
        let src = c["src"].as_str().filter(|k| s.srcs.iter().any(|x| x.0 == *k)).unwrap_or("pgm");
        json!({ "src": src, "br": c["br"].as_f64().unwrap_or(16.0), "fps": c["fps"].as_f64().unwrap_or(30.0),
                "asrc": c["asrc"].as_str().unwrap_or("clip"), "adev": c["adev"].as_str().unwrap_or(""), "name": name })
    })
    .as_object()
    .cloned()
    .map(|mut o| {
        o.insert("dir".into(), json!(dir()));
        Value::Object(o)
    })
    .unwrap_or(Value::Null)
}

fn changed_cfg() {
    set::DIRTY.store(true, Ordering::Relaxed);
}

fn ready(ui: &AppWindow) -> bool {
    if !ui.get_connected() {
        common::err(ui, "Motore video non collegato".into());
        return false;
    }
    true
}

/// R, ● REC / ■ STOP: un export in corso si ferma, se no registra o ferma
pub fn toggle() {
    let Some(ui) = cur_ui() else { return };
    // player bloccato: niente registrazione (come la v8)
    if crate::player::locked() {
        return;
    }
    if !ready(&ui) {
        return;
    }
    let (on, exp) = ST.with(|s| (s.borrow().on, s.borrow().exp.clone()));
    if !exp.is_empty() {
        engine::send_quiet(json!({ "cmd": "exp.stop" }));
    } else if on {
        engine::send_quiet(json!({ "cmd": "rec.stop" }));
    } else {
        let mut m = params(&format!("regia_{}", set::stamp()));
        m["cmd"] = json!("rec.start");
        engine::send_quiet(m);
        common::info(&ui, "Registrazione avviata".into());
    }
}

fn export(kind: &str) {
    let Some(ui) = cur_ui() else { return };
    if !ready(&ui) {
        return;
    }
    let (on, exp) = ST.with(|s| (s.borrow().on, s.borrow().exp.clone()));
    if exp == kind {
        engine::send_quiet(json!({ "cmd": "exp.stop" }));
        return;
    }
    if on || !exp.is_empty() {
        common::err(&ui, "C'è già una registrazione in corso".into());
        return;
    }
    if kind == "seq" {
        let (list, lens, tail) = show::export_plan();
        if list.is_empty() {
            common::err(&ui, "Nessun cue da esportare: spunta la colonna Exp".into());
            return;
        }
        engine::send_quiet(json!({ "cmd": "exp.seq", "list": list, "lens": lens, "tail": tail, "rec": params(&format!("sequenza_{}", set::stamp())) }));
        common::info(&ui, format!("Esporto la sequenza: {} cue", list.len()));
    } else {
        engine::send_quiet(json!({ "cmd": "exp.tl", "rec": params(&format!("timeline_{}", set::stamp())) }));
        common::info(&ui, "Esporto la timeline".into());
    }
}

/// stato del motore: registrazione, export, sorgenti e ingressi nei menu
pub fn adopt(ui: &AppWindow, v: &Value) {
    let mut srcs = vec![("pgm".to_string(), "Programma (PGM)".to_string()), ("A".into(), "Bus A".into()), ("B".into(), "Bus B".into())];
    srcs.extend(outputs::names().into_iter().map(|(id, n)| (format!("o{id}"), format!("{n} (mappata)"))));
    let devs = mixer_ui::with(|m| m.mics.clone());
    let menus = ST.with(|s| {
        let mut s = s.borrow_mut();
        let ch = s.srcs != srcs || s.devs != devs;
        s.srcs = srcs;
        s.devs = devs;
        ch
    });
    if menus {
        push(ui);
    }
    let g = ui.global::<Rec>();
    let r = &v["rec"];
    let on = r["on"].as_bool().unwrap_or(false) || r["closing"].as_bool().unwrap_or(false);
    g.set_on(on);
    g.set_closing(r["closing"].as_bool().unwrap_or(false));
    if r.is_object() {
        // a file chiuso il motore non da' piu' i secondi: resta la durata (frame / fps)
        if r["on"].as_bool() == Some(true) {
            g.set_time_s(mmss(r["secs"].as_f64().unwrap_or(0.0)).into());
        } else if r["done"].as_bool() == Some(true) {
            let fps = ST.with(|s| s.borrow().cfg["fps"].as_f64().unwrap_or(30.0)).max(1.0);
            g.set_time_s(mmss(r["frames"].as_f64().unwrap_or(0.0) / fps).into());
        }
        let mut info = format!("{:.1} MB · {} frame", r["mb"].as_f64().unwrap_or(0.0), r["frames"].as_u64().unwrap_or(0));
        let dropped = r["dropped"].as_u64().unwrap_or(0);
        if dropped > 0 {
            info += &format!(" · {dropped} persi");
        }
        if let Some(e) = r["encoder"].as_str().filter(|e| !e.is_empty()) {
            info += &format!(" · {e}");
        }
        info += if r["audio"].as_bool() == Some(true) { " · con audio" } else { " · senza audio" };
        g.set_info(info.into());
        g.set_file(r["path"].as_str().map(|p| p.replace('/', "\\")).unwrap_or_default().into());
        let ne = |k: &str| r[k].as_str().filter(|x| !x.is_empty());
        let warn = match (ne("error"), ne("audio_error")) {
            (Some(e), _) => e.to_string(),
            (None, Some(a)) => format!("Audio: {a}"),
            _ => String::new(),
        };
        g.set_warn(warn.into());
    }
    let x = &v["exp"];
    let kind = x["kind"].as_str().unwrap_or("").to_string();
    let el = x["el"].as_f64().unwrap_or(0.0);
    let tot = x["tot"].as_f64().unwrap_or(0.0);
    let info = match kind.as_str() {
        "seq" => match x["pos"].as_u64() {
            Some(p) => format!("● cue {}/{} · {} / {}", p + 1, x["n"].as_u64().unwrap_or(0), mmss(el), mmss(tot)),
            None if el > 1.0 && el >= tot - x["tail"].as_f64().unwrap_or(1.0) - 0.5 => format!("● coda a nero · {} / {}", mmss(el), mmss(tot)),
            None => format!("● parto · {} / {}", mmss(el), mmss(tot)),
        },
        "tl" => format!("● timeline · {} / {}", mmss(el), mmss(tot)),
        _ => String::new(),
    };
    g.set_exp_kind(kind.clone().into());
    g.set_exp_info(info.into());
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.on = on;
        s.exp = kind;
    });
    seq_info(ui);
}

/// riepilogo della sequenza da esportare
fn seq_info(ui: &AppWindow) {
    let (list, lens, tail) = show::export_plan();
    let t = if list.is_empty() { "nessun cue spuntato in Exp".to_string() } else { format!("{} cue · circa {}", list.len(), mmss(lens.iter().sum::<f64>() + tail)) };
    ui.global::<Rec>().set_seq_info(t.into());
}

pub fn init(ui: &AppWindow) {
    UIW.with(|w| *w.borrow_mut() = Some(ui.as_weak()));
    ST.with(|s| s.borrow_mut().cfg = fix(&set::base_field("recCfg")));
    let g = ui.global::<Rec>();
    g.set_tail_s(fmt_num(show::export_plan().2).into());
    push(ui);
    seq_info(ui);
    g.on_set(|k, i| {
        let i = i.max(0) as usize;
        ST.with(|s| {
            let mut s = s.borrow_mut();
            let v = match k.as_str() {
                "src" => s.srcs.get(i).map(|x| ("src", json!(x.0))),
                "br" => BRS.get(i).map(|x| ("br", json!(x))),
                "fps" => FPSS.get(i).map(|x| ("fps", json!(x))),
                "asrc" => ASRCS.get(i).map(|x| ("asrc", json!(x))),
                "dev" => Some(("adev", json!(i.checked_sub(1).and_then(|k| s.devs.get(k)).cloned().unwrap_or_default()))),
                _ => None,
            };
            if let Some((k, v)) = v {
                s.cfg[k] = v;
            }
        });
        changed_cfg();
    });
    g.on_toggle(toggle);
    g.on_pick_dir(|| {
        let d = dir();
        let _ = std::fs::create_dir_all(&d);
        let Some(p) = rfd::FileDialog::new().set_title("Cartella delle registrazioni").set_directory(&d).pick_folder() else { return };
        ST.with(|s| s.borrow_mut().cfg["dir"] = json!(p.to_string_lossy().replace('\\', "/")));
        changed_cfg();
        if let Some(ui) = cur_ui() {
            push(&ui);
        }
    });
    g.on_open_dir(|| {
        let d = dir().replace('/', "\\");
        let _ = std::fs::create_dir_all(&d);
        let _ = std::process::Command::new("explorer").arg(&d).spawn();
    });
    g.on_set_tail(|t| {
        if let Ok(x) = t.replace(',', ".").trim().parse::<f64>() {
            show::set_tail(x.clamp(0.0, 60.0));
            if let Some(ui) = cur_ui() {
                seq_info(&ui);
            }
        }
    });
    g.on_exp_all(|on| {
        show::set_exp_all(on);
        if let Some(ui) = cur_ui() {
            seq_info(&ui);
        }
    });
    g.on_export_seq(|| export("seq"));
    g.on_export_tl(|| export("tl"));
}

/// un export (sequenza o timeline) e' in corso
pub fn exporting() -> bool {
    ST.with(|s| !s.borrow().exp.is_empty())
}
