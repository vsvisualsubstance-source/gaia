//! Tasti dei deck e del mixer: comandi al motore audio.

use crate::*;
use serde_json::{Value, json};
use slint::{ComponentHandle, SharedString};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) fn wire(ui: &AppWindow, tx: &Sender<String>, seconds: &Arc<Mutex<[f64; 2]>>) {
    let send = {
        let tx = tx.clone();
        move |v: Value| {
            let _ = tx.send(v.to_string());
        }
    };
    // comandi del deck: deck.play, deck.jump (dir), deck.tempo/range/nudge (value), deck.trim (ms),
    // deck.sync/master/keylock/snap, grid:<op> (correzione della griglia, value per move e bpm)
    ui.on_deck_cmd({
        let send = send.clone();
        move |d, c, v| {
            if let Some(op) = c.strip_prefix("grid:") {
                let mut m = json!({"cmd": "grid.edit", "deck": d.as_str(), "op": op});
                if op == "move" || op == "bpm" {
                    m["value"] = json!(v);
                }
                send(m);
                return;
            }
            let mut m = json!({"cmd": c.as_str(), "deck": d.as_str()});
            match c.as_str() {
                "deck.jump" => m["dir"] = json!(v),
                "deck.tempo" | "deck.nudge" => m["value"] = json!(v),
                "deck.trim" => m["ms"] = json!(v),
                _ => {}
            }
            send(m);
        }
    });
    ui.on_range_next({
        let send = send.clone();
        let weak = ui.as_weak();
        move |d| {
            let Some(ui) = weak.upgrade() else { return };
            let t = if d.as_str() == "B" { ui.get_deck_b().range_text } else { ui.get_deck_a().range_text };
            let cur = RANGES.iter().position(|r| format!("±{}%", (r * 100.0).round()) == t.as_str()).unwrap_or(0);
            send(json!({"cmd": "deck.range", "deck": d.as_str(), "value": RANGES[(cur + 1) % RANGES.len()]}));
        }
    });
    ui.on_deck_cue({
        let send = send.clone();
        move |d, down| send(json!({"cmd": if down { "deck.cue_down" } else { "deck.cue_up" }, "deck": d.as_str()}))
    });
    ui.on_deck_seek({
        let send = send.clone();
        let seconds = seconds.clone();
        move |d, f| {
            let k = deck_index(d.as_str());
            let secs = seconds.lock().map(|s| s[k]).unwrap_or(0.0);
            if secs > 0.0 {
                send(json!({"cmd": "deck.seek", "deck": LETTERS[k], "pos": f as f64 * secs}));
            }
        }
    });
    // hot cue: tocco = salva (vuoto) o salta (pieno); tenuto 0,6 s = cancella
    ui.on_hot_down({
        let send = send.clone();
        move |d, n| {
            let key = format!("hot{d}{n}");
            FIRED.with(|f| f.borrow_mut().remove(&key));
            let (send, d2, k2) = (send.clone(), d.to_string(), key.clone());
            timer_start(&key, slint::TimerMode::SingleShot, 600, move || {
                send(json!({"cmd": "deck.hotcue", "deck": d2, "n": n, "op": "clear"}));
                FIRED.with(|f| f.borrow_mut().insert(k2.clone()));
            });
        }
    });
    ui.on_hot_up({
        let send = send.clone();
        move |d, n| {
            let key = format!("hot{d}{n}");
            timer_stop(&key);
            if !FIRED.with(|f| f.borrow_mut().remove(&key)) {
                send(json!({"cmd": "deck.hotcue", "deck": d.as_str(), "n": n, "op": "go"}));
            }
        }
    });
    // Ingresso e Uscita del brano (points.rs): stessi gesti degli hot cue
    ui.on_punto_down({
        let weak = ui.as_weak();
        move |d, q| {
            let key = format!("punto{d}{q}");
            FIRED.with(|f| f.borrow_mut().remove(&key));
            let (weak, k2, k) = (weak.clone(), key.clone(), deck_index(d.as_str()));
            timer_start(&key, slint::TimerMode::SingleShot, 600, move || {
                FIRED.with(|f| f.borrow_mut().insert(k2.clone()));
                if let Some(ui) = weak.upgrade() {
                    points::tasto(&ui, k, q as usize, true);
                }
            });
        }
    });
    ui.on_punto_up({
        let send = send.clone();
        let weak = ui.as_weak();
        move |d, q| {
            let key = format!("punto{d}{q}");
            timer_stop(&key);
            let Some(ui) = weak.upgrade() else { return };
            if !FIRED.with(|f| f.borrow_mut().remove(&key)) && let Some(t) = points::tasto(&ui, deck_index(d.as_str()), q as usize, false) {
                send(json!({"cmd": "deck.seek", "deck": d.as_str(), "pos": t}));
            }
        }
    });
    // nudge tenuto: piu' veloce o piu' lento finche' si tiene premuto
    ui.on_nudge({
        let send = send.clone();
        move |d, dir| send(json!({"cmd": "deck.nudge", "deck": d.as_str(), "value": 0.04 * dir as f64}))
    });
    // fase fine: un tocco = 1 ms (resta); tenuto ripete ogni 90 ms dopo 0,45 s
    ui.on_trim_step({
        let send = send.clone();
        move |d, dir, down| {
            let key = format!("trim{d}");
            if !down {
                timer_stop(&key);
                return;
            }
            let k = deck_index(d.as_str());
            let step = {
                let send = send.clone();
                let d = d.to_string();
                move || {
                    let ms = RENDER.with(|r| {
                        let mut r = r.borrow_mut();
                        r[k].trim_ms = (r[k].trim_ms + dir as f64).round().clamp(-50.0, 50.0);
                        r[k].trim_ms
                    });
                    send(json!({"cmd": "deck.trim", "deck": d, "ms": ms}));
                }
            };
            let s = step.clone();
            s();
            let key2 = key.clone();
            timer_start(&key, slint::TimerMode::SingleShot, 450, move || {
                let s = step.clone();
                timer_start(&key2, slint::TimerMode::Repeated, 90, move || s());
            });
        }
    });
    // trascinare il dettaglio sposta la traccia sotto la testina (a sinistra = avanti): per metterla in battuta
    ui.on_scrub({
        let send = send.clone();
        move |d, phase, dx| {
            let k = deck_index(d.as_str());
            let msg = RENDER.with(|r| {
                let mut r = r.borrow_mut();
                let rd = &mut r[k];
                rd.data.as_ref()?;
                let span = ZOOMS[rd.zoom] * rd.rate.max(0.1);
                let secs = rd.data.as_ref().map(|l| l.track.seconds).unwrap_or(0.0);
                match phase {
                    0 => {
                        let p0 = rd.disp;
                        rd.scrub = Some((p0, p0));
                        Some(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": true, "pos": p0}))
                    }
                    1 => {
                        let (p0, _) = rd.scrub?;
                        let p = (p0 - dx as f64 * span).clamp(0.0, secs);
                        rd.scrub = Some((p0, p));
                        Some(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": true, "pos": p}))
                    }
                    _ => {
                        let (_, p) = rd.scrub.take()?;
                        rd.pos = p;
                        rd.at = Instant::now();
                        Some(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": false, "pos": p}))
                    }
                }
            });
            if let Some(m) = msg {
                send(m);
            }
        }
    });
    // rotella sul dettaglio: deck fermo = scorre la traccia (si sente, scrub breve); Ctrl = zoom
    ui.on_wheel({
        let send = send.clone();
        let weak = ui.as_weak();
        move |d, dir, ctrl| {
            if ctrl {
                if let Some(ui) = weak.upgrade() {
                    ui.invoke_zoom(d, dir);
                }
                return;
            }
            let k = deck_index(d.as_str());
            let to = RENDER.with(|r| {
                let mut r = r.borrow_mut();
                let rd = &mut r[k];
                if rd.playing || rd.data.is_none() {
                    return None;
                }
                let secs = rd.data.as_ref().map(|l| l.track.seconds).unwrap_or(0.0);
                let p = (rd.disp - dir as f64 * ZOOMS[rd.zoom] / 80.0).clamp(0.0, secs);
                rd.pos = p;
                rd.at = Instant::now();
                Some(p)
            });
            let Some(p) = to else { return };
            send(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": true, "pos": p}));
            let send = send.clone();
            timer_start(&format!("wheel{k}"), slint::TimerMode::SingleShot, 180, move || {
                let p = RENDER.with(|r| r.borrow()[k].pos);
                send(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": false, "pos": p}));
            });
        }
    });
    // TAP: almeno 6 colpi entro 3 s l'uno dall'altro = BPM della traccia
    ui.on_tap({
        let send = send.clone();
        let weak = ui.as_weak();
        move |d| {
            let k = deck_index(d.as_str());
            let (n, bpm) = RENDER.with(|r| {
                let mut r = r.borrow_mut();
                let t = &mut r[k].taps;
                let now = Instant::now();
                t.retain(|x| now.duration_since(*x) < Duration::from_secs(3));
                t.push(now);
                let n = t.len();
                let bpm = (n >= 4).then(|| {
                    let iv = t[n - 1].duration_since(t[0]).as_secs_f64() / (n - 1) as f64;
                    (60.0 / iv * 100.0).round() / 100.0
                });
                (n, bpm)
            });
            let msg = match bpm {
                Some(b) if n >= 6 => {
                    send(json!({"cmd": "grid.edit", "deck": d.as_str(), "op": "bpm", "value": b}));
                    format!("TAP {b} BPM: griglia corretta")
                }
                Some(b) => format!("TAP {b} BPM ({n} colpi), continua"),
                None => format!("TAP: {n} colp{}... continua", if n == 1 { "o" } else { "i" }),
            };
            if let Some(ui) = weak.upgrade() {
                info(&ui, msg);
            }
        }
    });
    ui.on_grid_bpm({
        let send = send.clone();
        let weak = ui.as_weak();
        move |d, text| {
            let t = text.trim().replace(',', ".");
            // "MIN-MAX" (es. 60-100): rianalisi del brano cercando i BPM solo li' (dub letto al doppio...)
            if let Some((a, b)) = t.split_once('-') {
                let (a, b) = (a.trim().parse::<u32>().unwrap_or(0), b.trim().parse::<u32>().unwrap_or(0));
                let k = deck_index(d.as_str());
                let (id, busy) = LIB.with(|l| {
                    let l = l.borrow();
                    (l.decks[k].clone(), l.analyze["running"].as_bool().unwrap_or(false))
                });
                let msg = if !(10..=999).contains(&a) || !(10..=999).contains(&b) || a >= b {
                    Err("Gamma di BPM come 60-100 (due numeri, il primo più basso).".to_string())
                } else if id.is_empty() {
                    Err("Nessun brano sul deck.".to_string())
                } else if busy {
                    Err("C'è già un'analisi in corso: aspetta che finisca.".to_string())
                } else {
                    LIB.with(|l| l.borrow().send(json!({"type": "audio_analyze", "action": "track", "id": id, "range": format!("{a}-{b}")})));
                    Ok(format!("Deck {d}: rianalisi con BPM fra {a} e {b} avviata."))
                };
                if let Some(ui) = weak.upgrade() {
                    match msg {
                        Ok(m) => info(&ui, m),
                        Err(m) => err(&ui, m),
                    }
                }
                return;
            }
            match t.parse::<f64>() {
                Ok(b) if b > 20.0 && b < 400.0 => send(json!({"cmd": "grid.edit", "deck": d.as_str(), "op": "bpm", "value": b})),
                _ => {
                    if let Some(ui) = weak.upgrade() {
                        err(&ui, "BPM tra 20 e 400, oppure una gamma come 60-100 per rianalizzare.".into());
                    }
                }
            }
        }
    });
    ui.on_mix_set({
        let send = send.clone();
        move |ch, key, v| {
            let val = match key.as_str() {
                "cue" | "line_on" | "autogain" => json!(v > 0.5),
                _ => json!((v as f64 * 1000.0).round() / 1000.0),
            };
            let mut m = json!({"cmd": "mix.set", "values": {key.as_str(): val}});
            if !ch.is_empty() {
                m["ch"] = json!(ch.as_str());
            }
            send(m);
        }
    });
    ui.on_load({
        let send = send.clone();
        move |d, id| send(json!({"cmd": "deck.load", "deck": d.as_str(), "track": id.as_str()}))
    });

    // zoom del dettaglio: +1 = piu' vicino (meno secondi), -1 = piu' lontano, 0 = di casa (8 s)
    ui.on_zoom({
        let weak = ui.as_weak();
        move |d, dir| {
            let k = deck_index(d.as_str());
            let z = RENDER.with(|r| {
                let mut r = r.borrow_mut();
                let z = &mut r[k].zoom;
                *z = if dir > 0 { z.saturating_sub(1) } else if dir < 0 { (*z + 1).min(ZOOMS.len() - 1) } else { ZOOM_HOME };
                *z
            });
            if let Some(ui) = weak.upgrade() {
                let t: SharedString = format!("{} s", ZOOMS[z]).into();
                if k == 0 { ui.set_zoom_a(t) } else { ui.set_zoom_b(t) }
            }
        }
    });
    ui.set_zoom_a(format!("{} s", ZOOMS[ZOOM_HOME]).into());
    ui.set_zoom_b(format!("{} s", ZOOMS[ZOOM_HOME]).into());

    // vista della forma d'onda: RGB <-> 3 bande, per tutti e due i deck; resta alla prossima apertura
    let three = settings_read()["wave"].as_str() == Some("3b");
    library::WAVE_3B.store(three, std::sync::atomic::Ordering::Relaxed);
    ui.set_wave_3b(three);
    ui.on_wave_mode({
        let weak = ui.as_weak();
        move || {
            let three = !library::WAVE_3B.load(std::sync::atomic::Ordering::Relaxed);
            library::WAVE_3B.store(three, std::sync::atomic::Ordering::Relaxed);
            let mut st = settings_read();
            st["wave"] = json!(if three { "3b" } else { "rgb" });
            settings_write(&st);
            if let Some(ui) = weak.upgrade() {
                ui.set_wave_3b(three);
                decks::redraw_waves(&ui);
            }
        }
    });
}

/// impostazioni della console su questo PC: %LOCALAPPDATA%\GaiaConsole\console.json
fn settings_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("GaiaConsole").join("console.json"))
}

pub(crate) fn settings_read() -> serde_json::Value {
    settings_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).filter(serde_json::Value::is_object).unwrap_or_else(|| json!({}))
}

pub(crate) fn settings_write(v: &serde_json::Value) {
    if let Some(p) = settings_path() {
        let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
        let _ = std::fs::write(&p, serde_json::to_string_pretty(v).unwrap_or_default());
    }
}
