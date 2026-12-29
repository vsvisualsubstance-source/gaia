//! Cosa fanno i tasti: trasporto dell'orologio, interruttori delle tracce, scene (GO / BACK / fade),
//! motori (APP SHOW / BRIDGE) e la scheda SHOW (pacchetti dal bridge). Comandi al broker e al bridge
//! via gaia-link, stato in state.rs, testi da view.rs.

use crate::{AppWindow, PkgRow, state, view};
use gaia_link::link::Link;
use gaia_link::timeline;
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::Arc;

pub fn wire(ui: &AppWindow, link: &Arc<Link>) {
    transport(ui, link);
    scenes(ui, link);
    ui.on_native_toggle(|| {
        state::engines(|e| e.toggle());
    });
    shows(ui, link);
    crate::tc::wire(ui, link);
    crate::mano::wire(ui, link);
}

/// comando all'orologio dello show (MQTT)
fn clock(l: &Link, action: &'static str, value: Option<Value>) {
    if let Some(m) = crate::tc::chasing(l) {
        state::say(m);
        return;
    }
    if !l.clock_cmd(action, value) {
        state::say("Broker non collegato: comando non inviato");
    }
}

fn transport(ui: &AppWindow, link: &Arc<Link>) {
    let l = link.clone();
    ui.on_play_toggle(move || match crate::ableton::ABL.get().filter(|a| a.is_on()) {
        // con Link acceso PLAY passa dalla sessione (con altri parte a inizio battuta)
        Some(a) => a.play_toggle(),
        None => clock(&l, "toggle", None),
    });
    ui.on_link_toggle(|| {
        if let Some(a) = crate::ableton::ABL.get() {
            a.toggle();
        }
    });
    let l = link.clone();
    ui.on_stop(move || clock(&l, "stop", None));
    let l = link.clone();
    ui.on_rewind(move || clock(&l, "seek", Some(json!(0))));
    let l = link.clone();
    ui.on_go(move || clock(&l, "go", None));
    let l = link.clone();
    ui.on_back(move || clock(&l, "back", None));
    let l = link.clone();
    ui.on_seek(move |f| {
        let d = state::app(|a| a.show.duration);
        clock(&l, "seek", Some(json!((f as f64 * d * 100.0).round() / 100.0)));
    });
    let l = link.clone();
    ui.on_cue(move |n| clock(&l, "cue", Some(json!(n))));
    let l = link.clone();
    ui.on_toggle_lane(move |i| {
        let Some(lane) = state::app(|a| a.show.lanes.get(i as usize).cloned()) else { return };
        if let Err(e) = timeline::toggle(&l, &lane) {
            state::say(e);
        }
    });
}

/// scene: tocco = PROSSIMA; GO la richiama (/dmx/scene col fade di DMX Master) e prepara la dopo;
/// BACK richiama quella prima dell'attiva (Scene GO della Plancia)
fn scenes(ui: &AppWindow, link: &Arc<Link>) {
    ui.on_scene_pick(|k| {
        state::app(|a| {
            a.scene_sel = a.scene_list.get(k as usize).map(|s| s.index);
            a.scenes_dirty();
        })
    });
    let l = link.clone();
    ui.on_scene_go(move || {
        let r = state::app(|a| {
            let Some(k) = a.scene_next() else { return Err("Nessuna scena in scaletta") };
            l.osc("/dmx/scene", json!([a.scene_list[k].index]))?;
            a.scene_sel = a.scene_list.get((k + 1) % a.scene_list.len()).map(|s| s.index);
            a.scenes_dirty();
            Ok(())
        });
        if let Err(e) = r {
            state::say(e);
        }
    });
    let l = link.clone();
    ui.on_scene_back(move || {
        let r = state::app(|a| {
            let next = a.scene_next();
            let Some(b) = timeline::scene_back(&a.scene_list, a.scene_active, next) else { return Err("Niente prima della scena attiva") };
            l.osc("/dmx/scene", json!([a.scene_list[b].index]))?;
            // la prossima torna quella che era attiva
            a.scene_sel = a.scene_active;
            a.scenes_dirty();
            Ok(())
        });
        if let Err(e) = r {
            state::say(e);
        }
    });
    let l = link.clone();
    ui.on_set_fade(move |f| match l.osc("/dmx/fade", json!([f])) {
        Ok(()) => state::app(|a| a.scene_fade = f as f64),
        Err(e) => state::say(e),
    });
}

/// richiesta al bridge in un thread (la copia dei file e la scrittura del progetto possono prendere
/// qualche secondo), risposta all'interfaccia
fn bridge_call(ui: &AppWindow, l: &Arc<Link>, path: impl Into<String>, body: Option<Value>, secs: u64, done: impl FnOnce(&AppWindow, Option<Value>) + Send + 'static) {
    let (w, l, path) = (ui.as_weak(), l.clone(), path.into());
    std::thread::spawn(move || {
        let r = l.json(&path, body.as_ref(), secs);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = w.upgrade() {
                done(&ui, r);
            }
        });
    });
}

/// show di questa macchina; `say` = la cartella nel messaggio (non dopo un'importazione: resta l'esito)
fn local_list(ui: &AppWindow, l: &Arc<Link>, say: bool) {
    bridge_call(ui, l, "/api/show/list", None, 20, move |ui, r| match r.as_ref().filter(|v| v["ok"] == true) {
        Some(v) => {
            let rows: Vec<PkgRow> = v["shows"].as_array().map(|a| a.iter().map(view::show_row).collect()).unwrap_or_default();
            ui.set_shows(ModelRc::new(VecModel::from(rows)));
            if say {
                ui.set_show_msg(format!("Cartella: {}", v["dir"].as_str().unwrap_or("?")).into());
            }
        }
        None => ui.set_show_msg("Plancia (bridge) non raggiungibile: elenco degli show non disponibile".into()),
    });
}

/// scheda SHOW: pacchetti esportati dalla Plancia (plancia/show-package.js)
fn shows(ui: &AppWindow, link: &Arc<Link>) {
    let (w, l) = (ui.as_weak(), link.clone());
    ui.on_shows_refresh(move || {
        let Some(ui) = w.upgrade() else { return };
        local_list(&ui, &l, true);
    });
    let (w, l) = (ui.as_weak(), link.clone());
    ui.on_show_unload(move || {
        let Some(ui) = w.upgrade() else { return };
        bridge_call(&ui, &l, "/api/show/unload", Some(json!({})), 10, |ui, r| {
            ui.set_show_msg(if r.is_some_and(|v| v["ok"] == true) { "Show scaricato: si torna a seguire il progetto aperto nella Plancia".into() } else { "Plancia (bridge) non raggiungibile: show non scaricato".into() });
        });
    });
    let (w, l) = (ui.as_weak(), link.clone());
    ui.on_show_load(move |file| {
        let Some(ui) = w.upgrade() else { return };
        ui.set_show_msg("Carico lo show…".into());
        bridge_call(&ui, &l, "/api/show/load", Some(json!({ "file": file.to_string() })), 60, |ui, r| {
            ui.set_show_msg(view::load_msg(r.as_ref()).into());
        });
    });
    imports(ui, link);
}

/// show dalla Plancia di un altro PC: elenco dei suoi show, importazione dalla rete o da un file; il
/// bridge di questa macchina copia (plancia/show-import.js), qui si segue l'avanzamento
fn imports(ui: &AppWindow, link: &Arc<Link>) {
    // indirizzo dell'ultima importazione, se il bridge la ricorda
    bridge_call(ui, link, "/api/show/import", None, 5, |ui, r| {
        if let Some(f) = r.as_ref().and_then(|v| v["from"].as_str()).filter(|f| f.starts_with("http")) {
            ui.set_import_from(f.trim_start_matches("http://").into());
        }
    });
    let (w, l) = (ui.as_weak(), link.clone());
    ui.on_remote_list(move |from| {
        let Some(ui) = w.upgrade() else { return };
        let from = from.trim().to_string();
        if from.is_empty() {
            ui.set_show_msg("Scrivi l'indirizzo del PC con la Plancia (es. 192.168.1.10)".into());
            return;
        }
        ui.set_show_msg(format!("Chiedo gli show a {from}…").into());
        let path = format!("/api/show/remote?from={}", view::enc(&from));
        bridge_call(&ui, &l, path, None, 20, move |ui, r| match r.as_ref().filter(|v| v["ok"] == true) {
            Some(v) => {
                let rows: Vec<PkgRow> = v["shows"].as_array().map(|a| a.iter().map(view::show_row).collect()).unwrap_or_default();
                ui.set_show_msg(if rows.is_empty() { format!("{from}: nessuno show esportato").into() } else { "".into() });
                ui.set_remote_shows(ModelRc::new(VecModel::from(rows)));
            }
            None => {
                ui.set_remote_shows(ModelRc::default());
                ui.set_show_msg(format!("{from} non risponde: {}", r.as_ref().and_then(|v| v["error"].as_str()).unwrap_or("Plancia non raggiungibile")).into());
            }
        });
    });
    let (w, l) = (ui.as_weak(), link.clone());
    ui.on_remote_import(move |from, file| {
        let Some(ui) = w.upgrade() else { return };
        start_import(&ui, &l, json!({ "from": from.trim(), "file": file.to_string() }));
    });
    let (w, l) = (ui.as_weak(), link.clone());
    ui.on_import_file(move || {
        let (w, l) = (w.clone(), l.clone());
        // la finestra di scelta di Windows, senza bloccare l'interfaccia
        std::thread::spawn(move || {
            let Some(path) = pick_file() else { return };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = w.upgrade() {
                    start_import(&ui, &l, json!({ "path": path }));
                }
            });
        });
    });
}

fn start_import(ui: &AppWindow, l: &Arc<Link>, body: Value) {
    if ui.get_importing() {
        return;
    }
    ui.set_importing(true);
    ui.set_show_msg("Importo lo show…".into());
    let (w, l, l2) = (ui.as_weak(), l.clone(), l.clone());
    std::thread::spawn(move || {
        let ui_do = |f: Box<dyn FnOnce(&AppWindow) + Send>| {
            let w = w.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = w.upgrade() {
                    f(&ui);
                }
            });
        };
        let started = l.json("/api/show/import", Some(&body), 10);
        if !started.as_ref().is_some_and(|v| v["ok"] == true) {
            let e = started.as_ref().and_then(|v| v["error"].as_str()).unwrap_or("Plancia (bridge) non raggiungibile").to_string();
            ui_do(Box::new(move |ui| {
                ui.set_importing(false);
                ui.set_show_msg(format!("Importazione non partita: {e}").into());
            }));
            return;
        }
        let mut miss = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(700));
            let Some(st) = l.json("/api/show/import", None, 5) else {
                miss += 1;
                if miss > 10 {
                    ui_do(Box::new(|ui| {
                        ui.set_importing(false);
                        ui.set_show_msg("Bridge non raggiungibile durante l'importazione".into());
                    }));
                    return;
                }
                continue;
            };
            miss = 0;
            let msg = view::import_msg(&st);
            let running = st["running"] == true;
            let l2 = l2.clone();
            ui_do(Box::new(move |ui| {
                ui.set_show_msg(msg.into());
                if !running {
                    ui.set_importing(false);
                    local_list(ui, &l2, false);
                }
            }));
            if !running {
                return;
            }
        }
    });
}

/// finestra "Apri" di Windows per un pacchetto .gaiashow.json (PowerShell: nessuna libreria in piu')
fn pick_file() -> Option<String> {
    use std::os::windows::process::CommandExt;
    let ps = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Add-Type -AssemblyName System.Windows.Forms;               $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Show da importare';               $d.Filter = 'Show Gaia (*.gaiashow.json)|*.gaiashow.json';               if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", ps])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .ok()?;
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!p.is_empty()).then_some(p)
}
