//! Scheda TC (14/12/2026): sorgente dell'orologio dello show (interno / MTC / LTC / Art-Net) e
//! timecode in uscita (MTC, MIDI clock, LTC). Tutto sta nel motore audio (audio-engine/src/clock.rs,
//! docs/show-clock.md "Timecode esterno"): qui si legge "source" / "output" dallo stato
//! dell'orologio e si mandano le azioni "source", "output", "inputs".

use crate::{AppWindow, state};
use gaia_link::link::Link;
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::Cell;
use std::sync::Arc;

pub const KINDS: [&str; 4] = ["internal", "mtc", "ltc", "artnet"];
const OFF: &str = "spento";

thread_local! {
    static IO_REV: Cell<u64> = const { Cell::new(0) };
}

fn ch_text(n: u64, zero: &str) -> String {
    if n == 0 { zero.into() } else { n.to_string() }
}

fn ch_num(s: &str) -> u64 {
    s.trim().parse().unwrap_or(0)
}

/// il modulo della scheda dai valori dell'orologio (all'apertura della scheda)
fn load_form(ui: &AppWindow, l: &Link) {
    let st = l.sh.lock().unwrap().clock.as_ref().map(|c| c.st.clone()).unwrap_or(Value::Null);
    let src = &st["source"];
    if src.is_object() {
        let k = src["kind"].as_str().unwrap_or("internal");
        ui.set_tc_kind(KINDS.iter().position(|x| *x == k).unwrap_or(0) as i32);
        ui.set_tc_in_port(src["port"].as_str().unwrap_or("").into());
        ui.set_tc_in_dev(src["device"].as_str().unwrap_or("").into());
        if let Some(c) = src["channel"].as_u64() {
            ui.set_tc_in_ch(ch_text(c, "somma").into());
        }
        ui.set_tc_in_offset(src["offset"].as_str().unwrap_or("").into());
        if let Some(f) = src["freewheel"].as_f64() {
            ui.set_tc_in_fw(format!("{f}").into());
        }
    }
    let out = &st["output"];
    if out.is_object() {
        let s = |k: &str| out[k].as_str().filter(|x| !x.is_empty()).unwrap_or(OFF).to_string();
        ui.set_tc_out_mtc(s("mtc_port").into());
        ui.set_tc_out_ltc(s("ltc_device").into());
        ui.set_tc_out_clock(out["midi_clock"].as_bool().unwrap_or(false));
        ui.set_tc_out_ch(ch_text(out["ltc_channel"].as_u64().unwrap_or(1), "tutti").into());
        ui.set_tc_out_fps(out["fps"].as_str().unwrap_or("25").into());
        ui.set_tc_out_offset(out["offset"].as_str().unwrap_or("").into());
    }
}

fn send(l: &Link, action: &str, v: Value) {
    if !l.clock_cmd(action, Some(v)) {
        state::say("Broker non collegato: comando non inviato");
    }
}

pub fn wire(ui: &AppWindow, link: &Arc<Link>) {
    let (w, l) = (ui.as_weak(), link.clone());
    ui.on_tc_refresh(move || {
        let Some(ui) = w.upgrade() else { return };
        load_form(&ui, &l);
        if !l.clock_cmd("inputs", None) {
            state::say("Broker non collegato: elenco di porte e schede non disponibile");
        }
    });
    let (w, l) = (ui.as_weak(), link.clone());
    ui.on_tc_apply_in(move || {
        let Some(ui) = w.upgrade() else { return };
        let kind = KINDS.get(ui.get_tc_kind() as usize).copied().unwrap_or("internal");
        let fw: f64 = ui.get_tc_in_fw().trim().parse().unwrap_or(1.0);
        send(&l, "source", json!({
            "kind": kind,
            "port": ui.get_tc_in_port().to_string(),
            "device": ui.get_tc_in_dev().to_string(),
            "channel": ch_num(&ui.get_tc_in_ch()),
            "offset": ui.get_tc_in_offset().trim(),
            "freewheel": fw,
        }));
        state::say(if kind == "internal" { "Orologio interno".to_string() } else { format!("L'orologio segue {}", kind.to_uppercase()) });
    });
    let (w, l) = (ui.as_weak(), link.clone());
    ui.on_tc_apply_out(move || {
        let Some(ui) = w.upgrade() else { return };
        let dev = |s: SharedString| if s == OFF { String::new() } else { s.to_string() };
        send(&l, "output", json!({
            "mtc_port": dev(ui.get_tc_out_mtc()),
            "midi_clock": ui.get_tc_out_clock(),
            "ltc_device": dev(ui.get_tc_out_ltc()),
            "ltc_channel": ch_num(&ui.get_tc_out_ch()),
            "fps": ui.get_tc_out_fps().to_string(),
            "offset": ui.get_tc_out_offset().trim(),
        }));
    });
}

fn names(v: &Value, k: &str, off: bool) -> ModelRc<SharedString> {
    let mut out: Vec<SharedString> = if off { vec![OFF.into()] } else { Vec::new() };
    if let Some(a) = v[k].as_array() {
        out.extend(a.iter().filter_map(|x| x.as_str().or(x["name"].as_str())).map(SharedString::from));
    }
    ModelRc::new(VecModel::from(out))
}

/// sorgente in corso, in breve (anche per la barra in alto)
pub fn source_text(src: &Value) -> (String, bool) {
    let kind = src["kind"].as_str().unwrap_or("internal");
    if kind == "internal" || !src.is_object() {
        return (String::new(), true);
    }
    let ok = src["ok"] == true;
    let tc = src["tc"].as_str().unwrap_or("--:--:--:--");
    (format!("TC {} {}", kind.to_uppercase(), if ok { tc } else { "nessun segnale" }), ok)
}

/// a ogni giro: barra, stato della scheda, elenchi quando arrivano
pub fn tick(ui: &AppWindow, l: &Link) {
    let sh = l.sh.lock().unwrap();
    let st = sh.clock.as_ref().filter(|c| c.fresh()).map(|c| c.st.clone()).unwrap_or(Value::Null);
    let (rev, io) = (sh.clock_io_rev, sh.clock_io.clone());
    drop(sh);
    let src = &st["source"];
    let (badge, ok) = source_text(src);
    ui.set_tc_badge(badge.into());
    ui.set_tc_badge_ok(ok);
    if ui.get_right_tab() == 3 {
        let kind = src["kind"].as_str().unwrap_or("internal");
        let (tc, status) = if st.is_null() {
            ("--:--:--:--".to_string(), "orologio dello show non raggiungibile".to_string())
        } else if !src.is_object() {
            ("INTERNO".to_string(), "motore audio senza timecode (da aggiornare)".to_string())
        } else if kind == "internal" {
            ("INTERNO".to_string(), "l'orologio va da solo".to_string())
        } else {
            let tc = src["tc"].as_str().unwrap_or("--:--:--:--").to_string();
            let what = src["open"].as_str().or(src["label"].as_str()).unwrap_or("");
            let s = match src["err"].as_str() {
                Some(e) => e.to_string(),
                None if src["ok"] == true => format!("{what} · {} fps · {}", src["fps"].as_str().unwrap_or("?"), if src["running"] == true { "corre" } else { "fermo" }),
                None => format!("{what} · nessun segnale"),
            };
            (tc, s)
        };
        ui.set_tc_in_tc(tc.into());
        ui.set_tc_in_status(status.into());
        ui.set_tc_in_ok(src["ok"] == true);
        let out = &st["output"];
        let part = |k: &str, name: &str| -> Option<(String, bool)> {
            let o = &out[k];
            if o["on"] != true {
                return None;
            }
            Some(match o["err"].as_str() {
                Some(e) => (format!("{name}: {e}"), true),
                None => (format!("{name}: {}", o["open"].as_str().unwrap_or("apertura…")), false),
            })
        };
        let parts: Vec<(String, bool)> = [part("mtc", "MTC"), part("ltc", "LTC")].into_iter().flatten().collect();
        ui.set_tc_out_err(parts.iter().any(|p| p.1));
        ui.set_tc_out_status(if parts.is_empty() { "Nessun timecode in uscita".into() } else { parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(" · ").into() });
    }
    if IO_REV.with(|r| r.replace(rev)) != rev {
        ui.set_tc_midi_in(names(&io, "midi_in", false));
        ui.set_tc_audio_in(names(&io, "audio_in", false));
        ui.set_tc_midi_out(names(&io, "midi_out", true));
        ui.set_tc_audio_out(names(&io, "audio_out", true));
    }
}

/// azioni di trasporto che il motore rifiuta mentre segue il timecode: si avvisa qui
pub fn chasing(l: &Link) -> Option<String> {
    let sh = l.sh.lock().unwrap();
    let k = sh.clock.as_ref()?.st["source"]["kind"].as_str()?.to_string();
    (k != "internal").then(|| format!("L'orologio segue il timecode {}: comanda chi lo manda (scheda TC)", k.to_uppercase()))
}
