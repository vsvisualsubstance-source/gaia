//! Collegamento al motore video (gaia-video, ws://127.0.0.1:8791): comandi in uscita da un canale
//! unico (`send`), stato (JSON) e anteprime (binario: [lunghezza chiave][chiave][JPEG]) in entrata,
//! passati alle parti dell'interfaccia nel thread di Slint.

use crate::{AppWindow, common, mixer_ui, outputs, sources};
use gaia_link::link;
use serde_json::{Value, json};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

static TX: OnceLock<Sender<String>> = OnceLock::new();

/// comando al motore (si perde se non e' collegato: chi lo manda lo rimanda dallo stato)
pub fn send(v: Value) {
    if let Some(tx) = TX.get() {
        // il set ha modifiche da salvare (Regia Standalone): ogni comando che non sia una domanda
        if !matches!(v["cmd"].as_str(), Some("state" | "preview" | "model.get" | "quit" | "ping" | "vtl.play" | "vtl.stop" | "vtl.seek" | "vtl.follow")) {
            crate::undo::mark();
        }
        // comandi dello spettacolo: quel che cambiano nei canali diventa il punto di partenza dell'annulla
        if matches!(v["cmd"].as_str(), Some("cue.go" | "cue.goto" | "cue.end" | "cue.pause" | "cue.seek" | "audio.stop" | "panic" | "scene.go" | "blackout" | "vtl.play" | "vtl.stop" | "vtl.seek")) {
            crate::undo::rebase_mark();
        }
        let _ = tx.send(v.to_string());
    }
}

/// come send, ma il set non diventa "da salvare" (stato rimandato al motore all'avvio)
pub fn send_quiet(v: Value) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(v.to_string());
    }
}

/// avvia il collegamento (una volta)
pub fn start(url: String, ui: slint::Weak<AppWindow>) {
    let (tx, rx) = mpsc::channel();
    let _ = TX.set(tx);
    link_thread(url, ui, rx);
}

/// stato del motore: monitor, canali, finestre, uscite in onda, mixer, sorgenti
fn on_state(ui: &AppWindow, v: &Value) {
    outputs::adopt(v);
    let st = format!(
        "Motore video · {} monitor · uscita {} · {} frame/s",
        v["monitors"].as_array().map(|m| m.len()).unwrap_or(0),
        v["out"]["res"].as_str().unwrap_or("?"),
        v["out"]["fps"].as_f64().map(|f| format!("{f:.0}")).unwrap_or("?".into())
    );
    ui.set_status(st.into());
    let was = ui.get_connected();
    ui.set_connected(true);
    slint::ComponentHandle::global::<crate::Mix>(ui).set_engine_off(false);
    // motore (ri)collegato: scaletta e timeline di nuovo al motore (i comandi in coda si perdono
    // se il collegamento cade, e il motore non salva la timeline)
    if !was && ui.get_standalone() {
        crate::show::resend();
        crate::tl::resend();
        crate::player::on_connect(ui);
    }
    crate::bins::set_rtx(v["out"]["rtx"].as_str(), &v["out"]["rtx_ch"]);
    mixer_ui::adopt(ui, v);
    if ui.get_standalone() {
        crate::show::adopt(v);
        crate::tl::adopt(v);
        crate::rec::adopt(ui, v);
        crate::vj::adopt(v);
    }
    // sorgenti dal vivo comparse o sparite (NDI, webcam): aggiorna la scelta se e' aperta
    if sources::adopt(v) && slint::ComponentHandle::global::<crate::Mix>(ui).get_pick_ch() >= 0 {
        sources::pick_refresh(ui);
    }
    outputs::refresh(ui);
    mixer_ui::refresh(ui);
}

/// anteprima arrivata: al mixer (monitor e miniature) e all'editor delle uscite
fn on_preview(ui: &AppWindow, key: String, w: usize, h: usize, rgba: Vec<u8>) {
    mixer_ui::preview(ui, &key, w, h, &rgba);
    outputs::preview(key, w, h, rgba);
}

fn link_thread(url: String, ui: slint::Weak<AppWindow>, rx: Receiver<String>) {
    std::thread::Builder::new()
        .name("motore video".into())
        .spawn(move || loop {
            if let Some(mut ws) = link::ws_connect(&url) {
                let _ = ws.get_mut().set_read_timeout(Some(Duration::from_millis(5)));
                let _ = ws.get_mut().set_nodelay(true);
                let _ = ws.send(tungstenite::Message::text(json!({"cmd": "state"}).to_string()));
                loop {
                    let mut dead = false;
                    while let Ok(c) = rx.try_recv() {
                        if ws.send(tungstenite::Message::text(c)).is_err() {
                            dead = true;
                        }
                    }
                    if dead {
                        break;
                    }
                    match ws.read() {
                        Ok(tungstenite::Message::Text(t)) => {
                            let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
                            match v["type"].as_str() {
                                Some("state") => {
                                    let _ = ui.upgrade_in_event_loop(move |ui| on_state(&ui, &v));
                                }
                                Some("model") => {
                                    let _ = ui.upgrade_in_event_loop(move |ui| crate::set::on_model(&ui, &v["model"]));
                                }
                                Some("check") => {
                                    let _ = ui.upgrade_in_event_loop(move |_| crate::show::on_check(&v));
                                }
                                Some("peaks") => {
                                    let _ = ui.upgrade_in_event_loop(move |_| crate::tl::on_peaks(&v));
                                }
                                Some("error") => {
                                    if v["cmd"].as_str() == Some("show.check") {
                                        let _ = ui.upgrade_in_event_loop(|_| crate::show::check_failed());
                                    }
                                    let m = format!("Motore video: {}", v["error"].as_str().unwrap_or("?"));
                                    let _ = ui.upgrade_in_event_loop(move |ui| common::err(&ui, m));
                                }
                                _ => {}
                            }
                        }
                        Ok(tungstenite::Message::Binary(b)) => {
                            let n = *b.first().unwrap_or(&0) as usize;
                            if b.len() <= 1 + n {
                                continue;
                            }
                            let key = String::from_utf8_lossy(&b[1..1 + n]).to_string();
                            let mut dec = jpeg_decoder::Decoder::new(&b[1 + n..]);
                            let (Ok(rgb), Some(info)) = (dec.decode(), dec.info()) else { continue };
                            let (w, h) = (info.width as usize, info.height as usize);
                            let rgba: Vec<u8> = match info.pixel_format {
                                jpeg_decoder::PixelFormat::RGB24 => rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
                                jpeg_decoder::PixelFormat::L8 => rgb.iter().flat_map(|&l| [l, l, l, 255]).collect(),
                                _ => continue,
                            };
                            if rgba.len() != w * h * 4 {
                                continue;
                            }
                            let jpg = b[1 + n..].to_vec();
                            let _ = ui.upgrade_in_event_loop(move |ui| {
                                crate::vj::anteprima(&key, &jpg, &rgba);
                                on_preview(&ui, key, w, h, rgba)
                            });
                        }
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                        Err(_) => break,
                    }
                }
            }
            let _ = ui.upgrade_in_event_loop(|ui| {
                ui.set_connected(false);
                slint::ComponentHandle::global::<crate::Mix>(&ui).set_engine_off(true);
                mixer_ui::blank(&ui);
                outputs::blank();
                ui.set_status("Motore video non collegato: riprovo ogni 2 s".into());
            });
            while rx.try_recv().is_ok() {}
            std::thread::sleep(Duration::from_secs(2));
        })
        .expect("thread motore video");
}
