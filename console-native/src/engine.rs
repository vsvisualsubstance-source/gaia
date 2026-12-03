//! Collegamento al motore audio (gaia-audio): stato in arrivo, comandi in uscita, si ricollega.

use crate::*;
use serde_json::Value;
use slint::SharedString;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// thread del collegamento: riceve lo stato, manda i comandi, si ricollega da solo ogni 2 s
pub(crate) fn link(url: String, cache: PathBuf, ui: slint::Weak<AppWindow>, rx: Receiver<String>, seconds: Arc<Mutex<[f64; 2]>>) {
    std::thread::Builder::new()
        .name("motore audio".into())
        .spawn(move || {
            let mut err_at: Option<Instant> = None;
            loop {
                if let Ok((mut ws, _)) = tungstenite::connect(&url) {
                    if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_mut() {
                        // lettura breve: i comandi (scrub, nudge) partono entro pochi ms
                        let _ = s.set_read_timeout(Some(Duration::from_millis(3)));
                        let _ = s.set_nodelay(true);
                    }
                    // a ogni collegamento si rileggono titoli e forme d'onda
                    let mut loaded: [Option<Cur>; 2] = [None, None];
                    loop {
                        let mut dead = false;
                        while let Ok(c) = rx.try_recv() {
                            if ws.send(tungstenite::Message::text(c)).is_err() {
                                dead = true;
                                break;
                            }
                        }
                        if dead {
                            break;
                        }
                        match ws.read() {
                            Ok(tungstenite::Message::Text(t)) => {
                                let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
                                match v["type"].as_str() {
                                    Some("audio_state") => {
                                        let mut secs = [0.0; 2];
                                        let view = view_of(&v, &cache, &mut loaded, &mut secs);
                                        if let Ok(mut s) = seconds.lock() {
                                            *s = secs;
                                        }
                                        let clear = err_at.is_some_and(|t| t.elapsed() > Duration::from_secs(8));
                                        if clear {
                                            err_at = None;
                                        }
                                        let _ = ui.upgrade_in_event_loop(move |ui| {
                                            apply(&ui, view);
                                            if clear {
                                                ui.set_error(SharedString::new());
                                            }
                                        });
                                    }
                                    Some("audio_devices") => {
                                        let _ = ui.upgrade_in_event_loop(move |ui| devices_set(&ui, &v));
                                    }
                                    // griglia corretta e salvata nella cache: la traccia si rilegge
                                    Some("audio_grid") => {
                                        let id = v["id"].as_str().unwrap_or("");
                                        for l in loaded.iter_mut() {
                                            if l.as_ref().is_some_and(|c| c.id == id) {
                                                *l = None;
                                            }
                                        }
                                    }
                                    Some("audio_error") => {
                                        let m = v["message"].as_str().unwrap_or("").to_string();
                                        err_at = Some(Instant::now());
                                        let _ = ui.upgrade_in_event_loop(move |ui| ui.set_error(m.into()));
                                    }
                                    _ => {}
                                }
                            }
                            Ok(_) => {}
                            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                            Err(_) => break,
                        }
                    }
                }
                let _ = ui.upgrade_in_event_loop(|ui| {
                    ui.set_connected(false);
                    ui.set_status("Motore audio non collegato: riprovo ogni 2 s".into());
                });
                // i comandi dati da scollegati non partono dopo: si scartano
                while rx.try_recv().is_ok() {}
                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .expect("thread motore audio");
}

pub(crate) fn default_cache() -> PathBuf {
    if let Ok(c) = std::env::var("GAIA_AUDIO_CACHE") {
        return PathBuf::from(c);
    }
    // eseguibile in target/release del workspace (C:\gaia): la cache del motore e' in audio-engine/cache
    std::env::current_exe()
        .ok()
        .and_then(|e| e.ancestors().map(|d| d.join("audio-engine").join("cache")).find(|p| p.is_dir()))
        .unwrap_or_else(|| PathBuf::from(r"C:\gaia\audio-engine\cache"))
}
