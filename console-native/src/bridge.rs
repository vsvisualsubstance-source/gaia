//! Collegamento al bridge della Plancia: libreria, playlist, analisi, cartelle musica.

use crate::*;
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// GET http semplice verso il bridge (127.0.0.1): corpo JSON
pub(crate) fn http_get(host: &str, path: &str) -> Option<Value> {
    http(host, "GET", path, "")
}

pub(crate) fn http_post(host: &str, path: &str, body: &Value) -> Option<Value> {
    http(host, "POST", path, &body.to_string())
}

fn http(host: &str, method: &str, path: &str, body: &str) -> Option<Value> {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(host).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(20))).ok()?;
    write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).ok()?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).ok()?;
    let i = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
    let mut body = buf[i + 4..].to_vec();
    if head.contains("transfer-encoding: chunked") {
        // corpo a pezzi: "<lunghezza esadecimale>\r\n<dati>\r\n" ... "0\r\n\r\n"
        let mut out = Vec::new();
        let mut p = 0;
        while let Some(e) = body[p..].windows(2).position(|w| w == b"\r\n") {
            let n = usize::from_str_radix(String::from_utf8_lossy(&body[p..p + e]).trim(), 16).ok()?;
            if n == 0 {
                break;
            }
            let a = p + e + 2;
            out.extend_from_slice(body.get(a..a + n)?);
            p = a + n + 2;
        }
        body = out;
    }
    serde_json::from_slice(&body).ok()
}

/// libreria e cartelle musica dal bridge (dopo il collegamento, un'analisi o un cambio di cartelle)
pub(crate) fn fetch_library(host: &str, ui: &slint::Weak<AppWindow>) {
    let lib = http_get(host, "/api/audio/library").map(|v| library::from_bridge(&v)).filter(|l| !l.is_empty());
    let roots = http_get(host, "/api/audio/roots").and_then(|v| v["roots"].as_array().cloned());
    let _ = ui.upgrade_in_event_loop(move |ui| {
        LIB.with(|l| {
            let mut l = l.borrow_mut();
            if let Some(list) = lib {
                l.all = list;
            }
            if let Some(r) = roots {
                l.roots = r;
            }
        });
        set_folders(&ui);
        lib_refresh(&ui);
    });
}

/// percorso nell'indirizzo: tutto cio' che non e' lettera o cifra in %XX
pub(crate) fn url_enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// elenco delle cartelle di `path` ("" = i dischi), chiesto al bridge in un thread
pub(crate) fn browse(ui: &AppWindow, path: String) {
    let host = LIB.with(|l| l.borrow().host.clone());
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let v = http_get(&host, &format!("/api/audio/dirs?path={}", url_enc(&path)));
        let _ = w.upgrade_in_event_loop(move |ui| {
            let Some(v) = v.filter(|v| v["ok"].as_bool() == Some(true)) else {
                err(&ui, format!("Cartella non leggibile: {path}"));
                return;
            };
            let dirs: Vec<DirRow> = v["dirs"].as_array().map(|a| a.iter().map(|d| DirRow { name: d["name"].as_str().unwrap_or("").into(), path: d["path"].as_str().unwrap_or("").into() }).collect()).unwrap_or_default();
            ui.set_browse_path(v["path"].as_str().unwrap_or("").into());
            ui.set_browse_parent(v["parent"].as_str().unwrap_or("").into());
            ui.set_browse_has_parent(!v["parent"].is_null());
            ui.set_browse_info(match v["audio"].as_u64() {
                Some(0) | None => String::new(),
                Some(n) => format!(" · {n} brani audio qui"),
            }.into());
            ui.set_browse_dirs(ModelRc::new(VecModel::from(dirs)));
            ui.set_browse_open(true);
        });
    });
}

/// collegamento al bridge della Plancia: brani suonati, playlist, analisi, cartelle musica. Si
/// ricollega da solo; senza bridge la console funziona lo stesso (libreria dalla cache del motore)
pub(crate) fn bridge_link(url: String, ui: slint::Weak<AppWindow>, rx: Receiver<String>) {
    let host = url.trim_start_matches("ws://").split('/').next().unwrap_or("127.0.0.1:8080").to_string();
    LIB.with(|l| l.borrow_mut().host = host.clone());
    std::thread::Builder::new()
        .name("bridge".into())
        .spawn(move || loop {
            if let Some(mut ws) = gaia_link::link::ws_connect(&url) {
                let _ = ws.get_mut().set_read_timeout(Some(Duration::from_millis(50)));
                let _ = ui.upgrade_in_event_loop(|ui| {
                    ui.set_bridge_on(true);
                    points::chiedi_tutti(&ui);
                });
                fetch_library(&host, &ui);
                let mut was_running = false;
                // stato della timeline AUDIO gia' passato all'interfaccia (a ogni collegamento si rimanda)
                let mut tl_last: Option<bool> = None;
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
                            // il bridge manda di tutto (OSC, luci...): qui contano i messaggi audio e il
                            // layout condiviso quando tocca la traccia AUDIO della timeline
                            let txt = t.as_str();
                            let tl_msg = txt.contains("audioTimeline") && (txt.contains("\"hello\"") || txt.contains("\"shared_update\"") || txt.contains("\"shared_patch\""));
                            if !txt.contains("\"audio_") && !tl_msg {
                                continue;
                            }
                            let Ok(v) = serde_json::from_str::<Value>(txt) else { continue };
                            if tl_msg {
                                let doc = match v["type"].as_str() {
                                    Some("hello") => Some(v["sharedState"]["layout"]["audioTimeline"].clone()),
                                    Some("shared_update") => Some(v["state"]["layout"]["audioTimeline"].clone()),
                                    Some("shared_patch") => {
                                        let l = &v["patch"]["layout"];
                                        if !l["set"]["audioTimeline"].is_null() {
                                            Some(l["set"]["audioTimeline"].clone())
                                        } else if l["del"].as_array().is_some_and(|d| d.iter().any(|k| k == "audioTimeline")) {
                                            Some(Value::Null)
                                        } else {
                                            None
                                        }
                                    }
                                    _ => None,
                                };
                                if let Some(doc) = doc {
                                    let _ = ui.upgrade_in_event_loop(move |_| TL_DOC.with(|t| t.borrow_mut().0 = doc));
                                }
                                continue;
                            }
                            match v["type"].as_str() {
                                Some("audio_played") => {
                                    let ids: HashSet<String> = v["state"]["played"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
                                    let _ = ui.upgrade_in_event_loop(move |ui| {
                                        LIB.with(|l| l.borrow_mut().played = ids);
                                        lib_refresh(&ui);
                                    });
                                }
                                Some("audio_playlists") => {
                                    let list = v["playlists"].as_array().cloned().unwrap_or_default();
                                    let _ = ui.upgrade_in_event_loop(move |ui| {
                                        LIB.with(|l| {
                                            let mut l = l.borrow_mut();
                                            l.playlists = list;
                                            l.pl_ready = true;
                                        });
                                        lib_refresh(&ui);
                                    });
                                }
                                Some("audio_analyze") => {
                                    let st = v["state"].clone();
                                    let running = st["running"].as_bool().unwrap_or(false);
                                    let _ = ui.upgrade_in_event_loop(move |ui| {
                                        LIB.with(|l| l.borrow_mut().analyze = st);
                                        lib_refresh(&ui);
                                    });
                                    // analisi finita: brani nuovi in libreria
                                    if was_running && !running {
                                        fetch_library(&host, &ui);
                                    }
                                    was_running = running;
                                }
                                // sezioni, Ingresso o Uscita cambiati (pagina dei brani, altra console, imparati dal vivo)
                                Some("audio_mix") => {
                                    let id = v["id"].as_str().unwrap_or("").to_string();
                                    let _ = ui.upgrade_in_event_loop(move |ui| points::detto(&ui, &id));
                                }
                                Some("audio_roots_changed") => fetch_library(&host, &ui),
                                Some("audio_auto") => {
                                    let st = v["state"].clone();
                                    let _ = ui.upgrade_in_event_loop(move |ui| {
                                        MODE.with(|m| m.borrow_mut().0 = st);
                                        mode_refresh(&ui);
                                    });
                                }
                                Some("audio_tl") => {
                                    // (qui siamo nel thread del bridge: MODE sta nel thread dell'interfaccia,
                                    // l'ultimo valore mandato si tiene in una variabile di questo thread)
                                    let on = v["state"]["active"].as_bool().unwrap_or(false);
                                    if tl_last != Some(on) {
                                        tl_last = Some(on);
                                        let _ = ui.upgrade_in_event_loop(move |ui| {
                                            MODE.with(|m| m.borrow_mut().1 = on);
                                            mode_refresh(&ui);
                                        });
                                    }
                                }
                                Some("audio_error") => {
                                    let m = v["message"].as_str().unwrap_or("").to_string();
                                    let _ = ui.upgrade_in_event_loop(move |ui| err(&ui, m));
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
                LIB.with(|l| l.borrow_mut().pl_ready = false);
                ui.set_bridge_on(false);
            });
            while rx.try_recv().is_ok() {}
            std::thread::sleep(Duration::from_secs(3));
        })
        .expect("thread bridge");
}
