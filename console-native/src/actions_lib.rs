//! Tasti della libreria, delle playlist, dell'analisi, delle cartelle musica, di chi comanda i
//! deck e delle schede del motore.

use crate::actions_deck::{settings_read, settings_write};
use crate::*;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

pub(crate) fn wire(ui: &AppWindow, tx: &Sender<String>, cache: &PathBuf) {
    let send = {
        let tx = tx.clone();
        move |v: Value| {
            let _ = tx.send(v.to_string());
        }
    };
    // libreria: dalla cache del motore subito, poi (se c'e') dal bridge, che conosce anche le
    // cartelle musica in piu'. Filtri e ordine nel thread dell'interfaccia
    ui.set_tracks(ModelRc::from(LIB.with(|l| l.borrow().model.clone())));
    ui.set_folders(ModelRc::new(VecModel::from(vec![SharedString::from(ALL_FOLDERS)])));
    lib_refresh(&ui);
    {
        let weak = ui.as_weak();
        let cache = cache.clone();
        std::thread::spawn(move || {
            let list = library::scan(&cache);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                LIB.with(|l| {
                    let mut l = l.borrow_mut();
                    // il bridge puo' essere arrivato prima: la sua lista vale di piu'
                    if l.all.is_empty() {
                        l.all = list;
                    }
                });
                set_folders(&ui);
                lib_refresh(&ui);
            });
        });
    }
    // comando sulla libreria e poi ridisegno
    fn lib_do(weak: &slint::Weak<AppWindow>, f: impl FnOnce(&mut Lib)) {
        LIB.with(|l| f(&mut l.borrow_mut()));
        if let Some(ui) = weak.upgrade() {
            lib_refresh(&ui);
        }
    }
    fn say(weak: &slint::Weak<AppWindow>, m: String) {
        if let Some(ui) = weak.upgrade() {
            info(&ui, m);
        }
    }
    let w = ui.as_weak();
    ui.on_filter({
        let w = w.clone();
        move |q| lib_do(&w, |l| l.q = q.to_string())
    });
    ui.on_folder({
        let w = w.clone();
        move |f| lib_do(&w, |l| l.folder = if f.as_str() == ALL_FOLDERS { String::new() } else { f.to_string() })
    });
    ui.on_sort({
        let w = w.clone();
        move |k| {
            lib_do(&w, |l| {
                if l.sort == k.as_str() {
                    l.up = !l.up;
                } else {
                    l.sort = k.to_string();
                    // numeri dal piu' alto, testi dalla A
                    l.up = !(k == "bpm" || k == "seconds");
                }
            })
        }
    });
    ui.on_hide_played({
        let w = w.clone();
        move || lib_do(&w, |l| l.hide_played = !l.hide_played)
    });
    ui.on_played_reset(move || LIB.with(|l| l.borrow().send(json!({"type": "audio_played_reset"}))));
    // vista: 0 = tutta la libreria, poi le playlist
    ui.on_view({
        let w = w.clone();
        move |i| {
            lib_do(&w, |l| {
                l.view = if i <= 0 { String::new() } else { l.playlists.get(i as usize - 1).and_then(|p| p["id"].as_str()).unwrap_or("").to_string() };
                // il + va alla playlist mostrata; tornando alla libreria, di nuovo ai Prossimi
                l.target = if l.view.is_empty() { PROSSIMI.into() } else { l.view.clone() };
            })
        }
    });
    ui.on_target({
        let w = w.clone();
        move |i| lib_do(&w, |l| l.target = if i <= 0 { PROSSIMI.into() } else { l.altre().nth(i as usize - 1).and_then(|p| p["id"].as_str()).unwrap_or(PROSSIMI).to_string() })
    });
    ui.on_pl_new({
        let w = w.clone();
        move |name, from_folder| {
            let mut msg = String::new();
            lib_do(&w, |l| {
                let folder = l.folder.clone();
                if from_folder && folder.is_empty() {
                    return;
                }
                let tracks = if from_folder { l.folder_tracks(&folder) } else { Vec::new() };
                let name = match name.trim() {
                    "" if from_folder => folder.rsplit('/').next().unwrap_or(&folder).to_string(),
                    "" => "Nuova playlist".to_string(),
                    n => n.chars().take(80).collect(),
                };
                let id = new_pl_id();
                let mut p = json!({"id": id, "name": name, "tracks": tracks, "updated": iso_now()});
                if from_folder {
                    p["folder"] = json!(folder);
                }
                msg = format!("Playlist \"{name}\" creata{}.", if from_folder { format!(" con {} brani", tracks.len()) } else { String::new() });
                let mut list = l.playlists.clone();
                list.push(p);
                l.save_playlists(list);
                l.view = id.clone();
                l.target = id;
            });
            say(&w, msg);
        }
    });
    ui.on_pl_rename({
        let w = w.clone();
        move |name| {
            let n: String = name.trim().chars().take(80).collect();
            if n.is_empty() {
                say(&w, "Scrivi il nuovo nome nel campo a sinistra, poi Rinomina.".into());
                return;
            }
            lib_do(&w, |l| {
                let id = l.view.clone();
                l.edit_playlist(&id, |p| p["name"] = json!(n));
            })
        }
    });
    ui.on_pl_dup({
        let w = w.clone();
        move || {
            lib_do(&w, |l| {
                let Some(mut c) = l.playlist(&l.view).cloned() else { return };
                let id = new_pl_id();
                c["id"] = json!(id);
                c["name"] = json!(format!("{} (copia)", c["name"].as_str().unwrap_or("")).chars().take(80).collect::<String>());
                c["updated"] = json!(iso_now());
                let mut list = l.playlists.clone();
                list.push(c);
                l.save_playlists(list);
                l.view = id.clone();
                l.target = id;
            })
        }
    });
    ui.on_pl_refresh({
        let w = w.clone();
        move || {
            let mut n = 0;
            lib_do(&w, |l| {
                let Some(p) = l.playlist(&l.view).cloned() else { return };
                let f = p["folder"].as_str().unwrap_or("").to_string();
                let have: HashSet<String> = pl_tracks(&p).into_iter().collect();
                // brani nuovi della cartella in fondo; quelli gia' presenti restano dove sono
                let add: Vec<String> = l.folder_tracks(&f).into_iter().filter(|id| !have.contains(id)).collect();
                n = add.len();
                if n > 0 {
                    let id = l.view.clone();
                    l.edit_playlist(&id, |p| {
                        let mut t = pl_tracks(p);
                        t.extend(add);
                        p["tracks"] = json!(t);
                    });
                }
            });
            say(&w, if n > 0 { format!("{n} brani nuovi aggiunti dalla cartella.") } else { "Nessun brano nuovo nella cartella.".into() });
        }
    });
    ui.on_pl_clear({
        let w = w.clone();
        move || {
            lib_do(&w, |l| {
                let id = l.view.clone();
                l.edit_playlist(&id, |p| p["tracks"] = json!([]));
            })
        }
    });
    ui.on_pl_delete({
        let w = w.clone();
        move || {
            lib_do(&w, |l| {
                let id = l.view.clone();
                let list: Vec<Value> = l.playlists.iter().filter(|p| p["id"] != id.as_str()).cloned().collect();
                l.save_playlists(list);
                l.view.clear();
            })
        }
    });
    ui.on_pl_add({
        let w = w.clone();
        move |id| {
            let mut msg = String::new();
            lib_do(&w, |l| {
                let target = l.target.clone();
                if target == PROSSIMI {
                    msg = next_add(l, id.as_str());
                    return;
                }
                let Some(p) = l.playlist(&target).cloned() else {
                    msg = "Crea prima una playlist (PLAYLIST → Nuova) o scegline una.".into();
                    return;
                };
                let name = p["name"].as_str().unwrap_or("").to_string();
                let title = l.all.iter().find(|t| t.id == id.as_str()).map(|t| t.title.clone()).unwrap_or_default();
                if pl_tracks(&p).iter().any(|x| x == id.as_str()) {
                    msg = format!("\"{title}\" è già in \"{name}\".");
                    return;
                }
                let n = pl_tracks(&p).len() + 1;
                l.edit_playlist(&target, |p| {
                    let mut t = pl_tracks(p);
                    t.push(id.to_string());
                    p["tracks"] = json!(t);
                });
                msg = format!("\"{title}\" aggiunto a \"{name}\" ({n}).");
            });
            say(&w, msg);
        }
    });
    wire_liste(ui);
    ui.on_pl_move({
        let w = w.clone();
        move |i, dir| {
            lib_do(&w, |l| {
                let id = l.view.clone();
                l.edit_playlist(&id, |p| {
                    let mut t = pl_tracks(p);
                    let (a, b) = (i as i64, i as i64 + dir as i64);
                    if a >= 0 && b >= 0 && (a as usize) < t.len() && (b as usize) < t.len() {
                        t.swap(a as usize, b as usize);
                        p["tracks"] = json!(t);
                    }
                });
            })
        }
    });
    ui.on_pl_remove({
        let w = w.clone();
        move |i| {
            lib_do(&w, |l| {
                let id = l.view.clone();
                l.edit_playlist(&id, |p| {
                    let mut t = pl_tracks(p);
                    if (i as usize) < t.len() {
                        t.remove(i as usize);
                        p["tracks"] = json!(t);
                    }
                });
            })
        }
    });
    // analisi (bridge: gaia-audio analyze in un processo a parte, a priorita' bassa)
    ui.on_an_start(move |path, force| LIB.with(|l| l.borrow().send(json!({"type": "audio_analyze", "action": "start", "folder": path.as_str(), "force": force}))));
    ui.on_an_folder(move |force| {
        LIB.with(|l| {
            let l = l.borrow();
            if !l.folder.is_empty() {
                l.send(json!({"type": "audio_analyze", "action": "start", "folder": l.folder_abs(&l.folder), "force": force}));
            }
        })
    });
    ui.on_an_stop(move || LIB.with(|l| l.borrow().send(json!({"type": "audio_analyze", "action": "stop"}))));
    ui.on_reanalyze({
        let w = w.clone();
        move |d| {
            let k = deck_index(d.as_str());
            let (id, busy) = LIB.with(|l| {
                let l = l.borrow();
                (l.decks[k].clone(), l.analyze["running"].as_bool().unwrap_or(false))
            });
            if id.is_empty() {
                return;
            }
            if busy {
                say(&w, "C'è già un'analisi in corso: aspetta che finisca.".into());
                return;
            }
            LIB.with(|l| l.borrow().send(json!({"type": "audio_analyze", "action": "track", "id": id})));
            say(&w, format!("Deck {d}: rianalisi del brano avviata (BPM e griglia da capo)."));
        }
    });
    // cartelle musica in piu' (USB, altro disco): si aggiungono e si analizzano subito
    ui.on_root_add({
        let w = w.clone();
        move |path| {
            let p = path.trim().trim_end_matches('\\').to_string();
            if p.len() < 3 {
                say(&w, "Scrivi il percorso della cartella (es. E:\\Musica).".into());
                return;
            }
            LIB.with(|l| {
                let l = l.borrow();
                let mut roots: Vec<Value> = l.roots.iter().filter(|r| r["main"].as_bool() != Some(true)).map(|r| json!({"path": r["path"], "name": r["name"]})).collect();
                let name = p.rsplit('\\').next().unwrap_or(&p).to_string();
                roots.push(json!({"path": p, "name": name}));
                l.send(json!({"type": "audio_roots_set", "roots": roots, "analyze": p}));
            });
            say(&w, format!("Cartella \"{p}\" aggiunta: analisi avviata."));
        }
    });
    ui.on_browse({
        let w = w.clone();
        move |p| {
            if let Some(ui) = w.upgrade() {
                browse(&ui, p.to_string());
            }
        }
    });
    ui.on_browse_close({
        let w = w.clone();
        move || {
            if let Some(ui) = w.upgrade() {
                ui.set_browse_open(false);
            }
        }
    });
    ui.on_root_remove(move |path| {
        LIB.with(|l| {
            let l = l.borrow();
            let roots: Vec<Value> = l.roots.iter().filter(|r| r["main"].as_bool() != Some(true) && r["path"] != path.as_str()).map(|r| json!({"path": r["path"], "name": r["name"]})).collect();
            l.send(json!({"type": "audio_roots_set", "roots": roots}));
        })
    });
    // chi comanda i deck
    ui.on_mode_set({
        let w = w.clone();
        move |m| {
            let (auto, tl) = MODE.with(|x| (x.borrow().0["active"].as_bool().unwrap_or(false), x.borrow().1));
            // accendere o spegnere la traccia AUDIO: secondo tocco entro 3 s (come la conferma della Plancia)
            let want_tl = match m.as_str() {
                "timeline" if !tl => Some(true),
                "live" if tl => Some(false),
                _ => None,
            };
            if let Some(on) = want_tl {
                let (doc, confirmed) = TL_DOC.with(|t| {
                    let mut t = t.borrow_mut();
                    let ok = t.1.as_ref().is_some_and(|(k, at)| k == m.as_str() && at.elapsed() < Duration::from_secs(3));
                    t.1 = if ok { None } else { Some((m.to_string(), Instant::now())) };
                    (t.0.clone(), ok)
                });
                if !doc.is_object() {
                    say(&w, "Nella timeline non c'è una traccia AUDIO: si crea dalla pagina Timeline della Plancia.".into());
                    return;
                }
                if let Some(ui) = w.upgrade() {
                    ui.set_mode_ask(if confirmed { SharedString::new() } else { m.clone() });
                    if !confirmed {
                        let w2 = w.clone();
                        timer_start("modeask", slint::TimerMode::SingleShot, 3000, move || {
                            if let Some(ui) = w2.upgrade() {
                                ui.set_mode_ask(SharedString::new());
                            }
                        });
                    }
                }
                if !confirmed {
                    say(&w, if on {
                        "Tocca di nuovo TIMELINE entro 3 s: il bridge comanderà deck, fader e crossfader secondo il tempo dello show (il mix a mano viene sostituito).".into()
                    } else {
                        "Tocca di nuovo LIVE entro 3 s: la traccia AUDIO della timeline si spegne e la Console torna a mano.".into()
                    });
                    return;
                }
                let mut d = doc;
                d["active"] = json!(on);
                let rev = TL_DOC.with(|t| {
                    let mut t = t.borrow_mut();
                    t.2 += 1;
                    t.0 = d.clone();
                    t.2
                });
                LIB.with(|l| l.borrow().send(json!({"type": "shared_patch", "patch": {"layout": {"set": {"audioTimeline": d}}}, "clientRevision": rev})));
                say(&w, if on { "AUDIO TIMELINE: il bridge suona la traccia AUDIO.".into() } else { "AUDIO LIVE: la Console a mano.".into() });
                return;
            }
            match m.as_str() {
                "live" if auto => {
                    LIB.with(|l| l.borrow().send(json!({"type": "audio_auto", "action": "stop"})));
                    say(&w, "AUDIO LIVE: autoplay fermato (sfuma il brano in onda), la Console a mano.".into());
                }
                "live" => say(&w, "La Console è già a mano (LIVE).".into()),
                "timeline" => say(&w, "La traccia AUDIO della timeline sta già comandando i deck.".into()),
                _ => {}
            }
        }
    });
    ui.on_auto_start({
        let w = w.clone();
        move |order, fade| {
            let src = LIB.with(|l| {
                let l = l.borrow();
                l.send(json!({"type": "audio_auto", "action": "start", "source": l.view, "mode": if order { "order" } else { "shuffle" }, "fade": fade}));
                l.view.clone()
            });
            say(&w, format!("Autoplay avviato da {}.", if src.is_empty() { "tutta la libreria" } else { "la playlist mostrata" }));
        }
    });
    ui.on_auto_next(move || LIB.with(|l| l.borrow().send(json!({"type": "audio_auto", "action": "next"}))));
    ui.on_auto_stop(move || LIB.with(|l| l.borrow().send(json!({"type": "audio_auto", "action": "stop"}))));
    // VBAN e luci: comandi al motore
    ui.on_vban_toggle({
        let send = send.clone();
        let w = w.clone();
        move || {
            if let Some(ui) = w.upgrade() {
                send(json!({"cmd": "net.vban", "value": !ui.get_vban_on()}));
            }
        }
    });
    ui.on_lights_toggle({
        let send = send.clone();
        let w = w.clone();
        move || {
            if let Some(ui) = w.upgrade() {
                send(json!({"cmd": "lights.source", "value": if ui.get_lights_net() { "console" } else { "net" }}));
            }
        }
    });
    ui.on_dev_ask({
        let send = send.clone();
        move || send(json!({"cmd": "out.list"}))
    });
    ui.on_dev_apply({
        let send = send.clone();
        let w = w.clone();
        move |mi, ci, ti| {
            let (master, other) = DEVS.with(|d| d.borrow().clone());
            let pick = |list: &[String], i: i32| list.get(i.max(0) as usize).filter(|n| n.as_str() != NO_DEVICE).cloned();
            let Some(dev) = pick(&master, mi) else { return };
            let (cue, tap) = (pick(&other, ci), pick(&other, ti));
            let warn = match &tap {
                Some(t) if !t.to_lowercase().contains("cable") => format!(" Attenzione: la copia per le luci va su \"{t}\", non su un cavo virtuale."),
                None => " Attenzione: senza copia per le luci DMX Master non sente la musica.".into(),
                _ => String::new(),
            };
            send(json!({"cmd": "out.set", "device": dev, "cue_device": cue, "tap_device": tap}));
            say(&w, format!("Schede del motore cambiate.{warn}"));
        }
    });
}

/// mette un brano in fondo ai Prossimi; torna il messaggio
fn next_add(l: &mut Lib, id: &str) -> String {
    if !l.pl_ready {
        return "Plancia non collegata: i Prossimi non si possono cambiare.".into();
    }
    let title = l.all.iter().find(|t| t.id == id).map(|t| t.title.clone()).unwrap_or_default();
    if l.next_ids().iter().any(|x| x == id) {
        return format!("\"{title}\" è già nei Prossimi.");
    }
    l.next_edit(|t| t.push(id.to_string()));
    format!("\"{title}\" aggiunto ai Prossimi ({}).", l.next_ids().len())
}

/// lista lunga, filtri, albero, Prossimi e tastiera (29/12/2026, docs/console-nativa.md)
fn wire_liste(ui: &AppWindow) {
    fn dopo(w: &slint::Weak<AppWindow>, f: impl FnOnce(&mut Lib) -> String) {
        let m = LIB.with(|l| f(&mut l.borrow_mut()));
        if let Some(ui) = w.upgrade() {
            lib_refresh(&ui);
            if !m.is_empty() {
                info(&ui, m);
            }
        }
    }
    ui.set_next(ModelRc::from(LIB.with(|l| l.borrow().next.clone())));
    // scelte della vista: restano alla prossima apertura
    let st = settings_read();
    ui.set_long_list(st["long"].as_bool().unwrap_or(false));
    ui.set_tight(st["tight"].as_bool().unwrap_or(true));
    ui.set_next_open(st["next"].as_bool().unwrap_or(true));
    LIB.with(|l| l.borrow_mut().dedup = st["dedup"].as_bool().unwrap_or(true));
    ui.on_pref(|k, on| {
        let mut st = settings_read();
        st[k.as_str()] = json!(on);
        settings_write(&st);
    });
    let w = ui.as_weak();
    ui.on_chip({
        let w = w.clone();
        move |k| {
            dopo(&w, |l| {
                match k.as_str() {
                    "near" => l.near_only = !l.near_only,
                    "key" => l.key_only = !l.key_only,
                    "online" => l.online_only = !l.online_only,
                    _ => {
                        l.dedup = !l.dedup;
                        let mut st = settings_read();
                        st["dedup"] = json!(l.dedup);
                        settings_write(&st);
                    }
                }
                String::new()
            })
        }
    });
    ui.on_side_pick({
        let w = w.clone();
        move |kind, path| {
            dopo(&w, |l| {
                l.view = if kind == 1 { path.to_string() } else { String::new() };
                l.folder = if kind == 2 { path.to_string() } else { String::new() };
                l.target = if kind == 1 { path.to_string() } else { PROSSIMI.into() };
                String::new()
            })
        }
    });
    ui.on_side_open({
        let w = w.clone();
        move |path| {
            dopo(&w, |l| {
                if !l.open.remove(path.as_str()) {
                    l.open.insert(path.to_string());
                }
                String::new()
            })
        }
    });
    ui.on_next_move({
        let w = w.clone();
        move |i, to| {
            dopo(&w, |l| {
                l.next_edit(|t| {
                    if (i as usize) < t.len() {
                        let x = t.remove(i as usize);
                        t.insert((to.max(0) as usize).min(t.len()), x);
                    }
                });
                String::new()
            })
        }
    });
    ui.on_next_remove({
        let w = w.clone();
        move |i| {
            dopo(&w, |l| {
                l.next_edit(|t| {
                    if (i as usize) < t.len() {
                        t.remove(i as usize);
                    }
                });
                String::new()
            })
        }
    });
    ui.on_next_clear({
        let w = w.clone();
        move |solo_suonati| {
            dopo(&w, |l| {
                let played = l.played.clone();
                let n = l.next_ids().len();
                l.next_edit(|t| t.retain(|id| solo_suonati && !played.contains(id)));
                format!("{} brani tolti dai Prossimi.", n - l.next_ids().len())
            })
        }
    });
    ui.on_next_suggest({
        let w = w.clone();
        move || {
            dopo(&w, |l| {
                let v = l.suggest();
                if v.is_empty() {
                    return if l.master_bpm > 0.0 || !l.next_ids().is_empty() {
                        format!("Nessun altro brano adatto{}.", if l.folder.is_empty() { "" } else { " in questa cartella" })
                    } else {
                        "Carica un brano su un deck: i suggerimenti partono da quello.".into()
                    };
                }
                let n = v.len();
                l.next_edit(|t| t.extend(v));
                format!("{n} brani suggeriti: BPM vicino, tonalità e volume simili, non ancora suonati.")
            })
        }
    });
    ui.on_row_pick(move |id| LIB.with(|l| l.borrow_mut().sel = id.to_string()));
    // tastiera sulla lista: su, giu', pagina, Invio = deck libero, A, B, + = Prossimi
    ui.on_list_key({
        let w = w.clone();
        move |k| {
            let Some(ui) = w.upgrade() else { return };
            let rows = LIB.with(|l| l.borrow().model.clone());
            let n = rows.row_count();
            if n == 0 {
                return;
            }
            let sel = LIB.with(|l| l.borrow().sel.clone());
            let at = (0..n).find(|&i| rows.row_data(i).is_some_and(|r| r.id == sel.as_str()));
            let go = |i: usize| {
                let id = rows.row_data(i).map(|r| r.id).unwrap_or_default();
                LIB.with(|l| l.borrow_mut().sel = id.to_string());
                ui.set_sel_id(id);
                ui.invoke_porta(i as i32);
            };
            match k.as_str() {
                "down" => return go(at.map_or(0, |i| (i + 1).min(n - 1))),
                "up" => return go(at.map_or(0, |i| i.saturating_sub(1))),
                "pgdn" => return go(at.map_or(0, |i| (i + 12).min(n - 1))),
                "pgup" => return go(at.map_or(0, |i| i.saturating_sub(12))),
                "first" => return go(0),
                _ => {}
            }
            let Some(r) = at.and_then(|i| rows.row_data(i)) else { return };
            if k == "+" {
                ui.invoke_pl_add(r.id);
                return;
            }
            if r.missing {
                return info(&ui, format!("\"{}\" è su un disco non collegato.", r.title));
            }
            // da tastiera non si toglie mai un brano che sta suonando
            let busy = [ui.get_deck_a().playing, ui.get_deck_b().playing];
            let k = match k.as_str() {
                "a" => 0,
                "b" => 1,
                _ if !busy[0] && (busy[1] || !ui.get_deck_a().loaded) => 0,
                _ if !busy[1] => 1,
                _ => 0,
            };
            if busy[k] {
                return info(&ui, if busy[0] && busy[1] { "I due deck stanno suonando.".into() } else { format!("Il deck {} sta suonando.", LETTERS[k]) });
            }
            ui.invoke_load(LETTERS[k].into(), r.id);
        }
    });
}
