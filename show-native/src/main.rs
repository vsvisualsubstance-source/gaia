//! gaia-show: lo show dal vivo (Slint, 2/12/2026; docs/show-nativo.md). La timeline dello show del
//! progetto aperto nella Plancia, con tutte le tracce, la testina che segue l'orologio dello show,
//! trasporto (play, pausa, stop, inizio, salto), GO / BACK e LIVE / TIMELINE per traccia.
//!
//! Le cue si preparano nella Plancia (web, progettazione); qui si fa andare lo show. Collegamenti
//! (orologio, broker, bridge) in link.rs, tracce in timeline.rs: li usa anche la Regia video.
//!
//!   gaia-show [--bridge 127.0.0.1:8080] [--mqtt 127.0.0.1:11883] [--finestra]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod link;
mod timeline;

use link::Link;
use serde_json::json;
use slint::{Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use timeline::Show;

slint::include_modules!();

#[derive(Default)]
struct App {
    show: Show,
    built_rev: u64,
    built_len: f64,
    built_td: String,
    note: String,
    note_at: Option<Instant>,
    shown_now: Vec<Option<usize>>,
    shown_cue: i64,
    built_pd: u64,
    // scene: quella preparata come PROSSIMA (indice di DMX Master), fade scelto qui, ultima mostrata
    scene_sel: Option<i64>,
    scene_fade: f64,
    shown_scene: String,
    scene_list: Vec<timeline::Scene>,
    scene_active: Option<i64>,
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::default());
    static LANES: Rc<VecModel<LaneRow>> = Rc::new(VecModel::default());
    static BLOCKS: Rc<VecModel<BlockRow>> = Rc::new(VecModel::default());
    static CUES: Rc<VecModel<CueRow>> = Rc::new(VecModel::default());
    /// miniature dei blocchi: chiave (timeline.rs Block.thumb) -> immagine; chieste (una volta)
    static THUMBS: RefCell<std::collections::HashMap<String, slint::Image>> = RefCell::new(Default::default());
    static ASKED: RefCell<std::collections::HashSet<String>> = RefCell::new(Default::default());
    static THUMB_RX: RefCell<Option<std::sync::mpsc::Receiver<(String, Option<(u32, u32, Vec<u8>)>)>>> = const { RefCell::new(None) };
    static THUMB_TX: RefCell<Option<std::sync::mpsc::Sender<(String, Option<(u32, u32, Vec<u8>)>)>>> = const { RefCell::new(None) };
    static SCENES: Rc<VecModel<SceneRow>> = Rc::new(VecModel::default());
}

/// prossima scena: quella scelta a mano se e' ancora in scaletta, se no quella dopo l'attiva
fn scene_next(a: &App) -> Option<usize> {
    a.scene_sel.and_then(|x| a.scene_list.iter().position(|s| s.index == x)).or_else(|| timeline::scene_next(&a.scene_list, a.scene_active))
}

fn say(s: impl Into<String>) {
    APP.with(|a| {
        let mut a = a.borrow_mut();
        a.note = s.into();
        a.note_at = Some(Instant::now());
    });
}

/// JPEG -> RGBA (miniature)
fn jpeg_rgba(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = jpeg_decoder::Decoder::new(b);
    let px = d.decode().ok()?;
    let info = d.info()?;
    let rgba: Vec<u8> = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => px.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|&l| [l, l, l, 255]).collect(),
        _ => return None,
    };
    Some((info.width as u32, info.height as u32, rgba))
}

/// chiede le miniature che mancano: clip e generatori dalla Plancia, patch di PatchDeck dal broker.
/// Arrivano decodificate su THUMB_RX; una patch non ancora arrivata si richiede quando ne arrivano altre
fn ask_thumbs(link: &std::sync::Arc<Link>, keys: Vec<String>) {
    let Some(tx) = THUMB_TX.with(|t| t.borrow().clone()) else { return };
    for k in keys {
        if k.is_empty() || ASKED.with(|a| !a.borrow_mut().insert(k.clone())) {
            continue;
        }
        let (l, tx) = (link.clone(), tx.clone());
        std::thread::spawn(move || {
            let bytes = if let Some(src) = k.strip_prefix("src:") {
                let enc: String = src.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
                l.get_bytes(&format!("/api/video/thumb?src={enc}"))
            } else if k.starts_with("scene:") || k.starts_with("laser:") {
                let enc: String = k.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
                l.get_bytes(&format!("/api/thumbs?key={enc}"))
            } else if let Some(n) = k.strip_prefix("pd:").and_then(|n| n.parse::<u64>().ok()) {
                l.sh.lock().unwrap().pd_thumbs.get(&n).cloned()
            } else {
                None
            };
            let _ = tx.send((k, bytes.as_deref().and_then(jpeg_rgba)));
        });
    }
}

/// righello: un segno ogni 5/10/15/30/60/120/300 s, al massimo 12
fn ticks(d: f64) -> Vec<Tick> {
    let step = [5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0].into_iter().find(|s| d / s <= 12.0).unwrap_or(600.0);
    let mut out = Vec::new();
    let mut t = 0.0;
    while t < d {
        out.push(Tick { x: (t / d) as f32, label: format!("{}:{:02}", (t / 60.0) as u64, (t % 60.0) as u64).into() });
        t += step;
    }
    out
}

fn sync<T: Clone + PartialEq + 'static>(m: &VecModel<T>, rows: Vec<T>) {
    while m.row_count() > rows.len() {
        m.remove(m.row_count() - 1);
    }
    for (i, r) in rows.into_iter().enumerate() {
        if i < m.row_count() {
            if m.row_data(i).as_ref() != Some(&r) {
                m.set_row_data(i, r);
            }
        } else {
            m.push(r);
        }
    }
}

/// 30 volte al secondo: testina, tempo, cosa sta andando; tracce rifatte se cambia il progetto
fn tick(ui: &AppWindow, link_arc: &std::sync::Arc<Link>) {
    let link: &Link = link_arc;
    let sh = link.sh.lock().unwrap();
    let clock = sh.clock.clone();
    APP.with(|a| {
        let mut a = a.borrow_mut();
        // orologio con la timeline di un altro progetto: si mostra quella del progetto (come la Plancia)
        let follows = timeline::clock_follows(&sh.layout, clock.as_ref().and_then(|c| c.st["name"].as_str()).unwrap_or(""));
        let len = if follows { clock.as_ref().map(|c| c.f("length")).unwrap_or(0.0) } else { 0.0 };
        let td_sig = format!("{:?}", ["show_active", "show_mute_chases", "show_mute_effects"].map(|s| sh.td_service(s)));
        let rebuild = a.built_rev != sh.layout_rev || (a.built_len - len).abs() > 1e-6 || a.built_td != td_sig;
        if rebuild {
            a.show = timeline::from_layout(&sh.layout, len);
            a.built_rev = sh.layout_rev;
            a.built_len = len;
            a.built_td = td_sig;
            a.shown_now.clear();
            a.shown_cue = -2;
            ui.set_ticks(ModelRc::new(VecModel::from(ticks(a.show.duration))));
            ui.set_project(a.show.project.clone().into());
        }
        let ok = clock.as_ref().is_some_and(|c| c.fresh());
        let t = clock.as_ref().map(|c| c.pos()).unwrap_or(0.0);
        let d = a.show.duration.max(0.001);
        ui.set_clock_ok(ok);
        ui.set_clock_via(clock.as_ref().map(|c| c.via).unwrap_or("").into());
        ui.set_master(clock.as_ref().and_then(|c| c.st["master"].as_str()).unwrap_or("").into());
        ui.set_playing(ok && clock.as_ref().is_some_and(|c| c.playing()));
        ui.set_looping(clock.as_ref().is_some_and(|c| c.looping()));
        ui.set_time_text(timeline::mmss(t).into());
        ui.set_len_text(timeline::mmss(a.show.duration).into());
        let bpm = clock.as_ref().map(|c| c.f("bpm")).filter(|b| *b > 0.0).unwrap_or(a.show.bpm);
        ui.set_bpm_text(if bpm > 0.0 { format!("{bpm:.0} BPM") } else { String::new() }.into());
        ui.set_pos((t / d).clamp(0.0, 1.0) as f32);
        ui.set_bridge_ok(sh.bridge_ok);
        ui.set_mqtt_ok(sh.mqtt_ok);
        if a.note_at.is_some_and(|n| n.elapsed() > Duration::from_secs(6)) {
            a.note.clear();
            a.note_at = None;
        }
        let note = if !sh.bridge_ok {
            "Plancia (bridge) non raggiungibile: niente tracce".to_string()
        } else if !follows {
            format!("DMX Master ha la timeline di un altro progetto ({}): mandala dalla Plancia con ⇪ TD", clock.as_ref().and_then(|c| c.st["name"].as_str()).unwrap_or("?"))
        } else {
            a.note.clone()
        };
        ui.set_note(note.into());

        // miniature arrivate: si rifanno i blocchi; patch di PatchDeck nuove: si richiedono quelle mancate
        let mut got = false;
        THUMB_RX.with(|r| {
            if let Some(rx) = r.borrow().as_ref() {
                while let Ok((k, px)) = rx.try_recv() {
                    match px {
                        Some((w, h, rgba)) => {
                            let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
                            buf.make_mut_bytes().copy_from_slice(&rgba);
                            THUMBS.with(|t| t.borrow_mut().insert(k, slint::Image::from_rgba8(buf)));
                            got = true;
                        }
                        // patch non ancora arrivata dal broker, anteprima non ancora fatta dalla Plancia: si
                        // potra' richiedere (al prossimo cambio del progetto o all'arrivo di altre miniature)
                        None if k.starts_with("pd:") || k.starts_with("scene:") || k.starts_with("laser:") => {
                            ASKED.with(|a| a.borrow_mut().remove(&k));
                        }
                        None => {}
                    }
                }
            }
        });
        if a.built_pd != sh.pd_rev {
            a.built_pd = sh.pd_rev;
            ASKED.with(|x| x.borrow_mut().retain(|k| !k.starts_with("pd:") || THUMBS.with(|t| t.borrow().contains_key(k))));
            got = true;
        }
        if rebuild || got {
            ask_thumbs(link_arc, a.show.lanes.iter().flat_map(|l| l.blocks.iter().map(|b| b.thumb.clone())).collect());
        }
        if got {
            a.shown_now.clear();
        }
        // in onda per traccia
        let now: Vec<Option<usize>> = (0..a.show.lanes.len()).map(|i| a.show.now(i, t)).collect();
        if rebuild || now != a.shown_now {
            let lanes: Vec<LaneRow> = a
                .show
                .lanes
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let (state, running, can, ask) = timeline::lane_state(l, |s| sh.td_service(s));
                    let cur = now[i].and_then(|k| l.blocks.get(k)).map(|b| b.label.clone()).unwrap_or_else(|| if l.blocks.is_empty() { "nessuna cue".into() } else { "—".into() });
                    LaneRow { name: l.name.into(), state: state.into(), running, can_toggle: can, ask: ask.into(), now: cur.into(), empty: l.blocks.is_empty() }
                })
                .collect();
            let blocks: Vec<BlockRow> = a
                .show
                .lanes
                .iter()
                .enumerate()
                .flat_map(|(i, l)| {
                    let on = now[i];
                    l.blocks.iter().enumerate().map(move |(k, b)| {
                        let img = THUMBS.with(|t| t.borrow().get(&b.thumb).cloned());
                        BlockRow {
                            lane: i as i32,
                            x: (b.t0 / d) as f32,
                            w: ((b.t1 - b.t0) / d) as f32,
                            label: b.label.clone().into(),
                            on: on == Some(k),
                            has_img: img.is_some(),
                            img: img.unwrap_or_default(),
                        }
                    })
                })
                .collect();
            LANES.with(|m| sync(m, lanes));
            BLOCKS.with(|m| sync(m, blocks));
            a.shown_now = now;
        }

        // scaletta delle scene del progetto, scena attiva da DMX Master
        let (all, active) = sh.scenes();
        a.scene_list = timeline::setlist(&sh.layout, &all);
        a.scene_active = active;
        let next = scene_next(&a);
        let sig = format!("{:?}|{active:?}|{next:?}|{}", a.scene_list, all.len());
        if sig != a.shown_scene {
            let rows: Vec<SceneRow> = a
                .scene_list
                .iter()
                .enumerate()
                .map(|(k, s)| SceneRow { index: s.index as i32, label: s.label.clone().into(), active: Some(s.index) == active, next: Some(k) == next })
                .collect();
            let label = |i: Option<i64>| i.and_then(|i| all.iter().find(|s| s.index == i)).map(|s| s.label.clone());
            ui.set_scene_text(
                if all.is_empty() {
                    "Nessuna scena da DMX Master (non collegata o nessuna scena catturata)".to_string()
                } else if a.scene_list.is_empty() {
                    "Scaletta vuota: sceglila nella Plancia (Scene GO, ☰ Scaletta)".to_string()
                } else {
                    format!(
                        "Attiva: {} · Prossima: {}",
                        label(active).unwrap_or_else(|| "—".into()),
                        next.and_then(|k| a.scene_list.get(k)).map(|s| s.label.clone()).unwrap_or_else(|| "—".into())
                    )
                }
                .into(),
            );
            SCENES.with(|m| sync(m, rows));
            a.shown_scene = sig;
        }
        ui.set_scene_fade(a.scene_fade as f32);

        // cue delle luci: quella in onda la dice l'orologio (cue.index, da 1)
        let cur = clock.as_ref().filter(|_| ok && follows).and_then(|c| c.st["cue"]["index"].as_i64()).unwrap_or(0);
        if rebuild || cur != a.shown_cue {
            let n = a.show.cues.len() as i64;
            let looping = clock.as_ref().is_some_and(|c| c.looping());
            let rows: Vec<CueRow> = a
                .show
                .cues
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let k = i as i64 + 1;
                    CueRow {
                        n: k as i32,
                        time: timeline::mmss(c.t).into(),
                        name: c.name.clone().into(),
                        scene: if c.scene == c.name { String::new() } else { c.scene.clone() }.into(),
                        current: k == cur,
                        next: k == cur + 1 || (looping && cur == n && k == 1 && n > 1),
                    }
                })
                .collect();
            let name = |k: i64| a.show.cues.get((k - 1).max(0) as usize).filter(|_| k >= 1).map(|c| c.name.clone());
            ui.set_cue_text(match name(cur) {
                Some(s) => format!("Cue {cur}/{n} · {s}"),
                None => if n > 0 { format!("{n} cue · nessuna in onda") } else { "Nessuna cue luci nel progetto".into() },
            }.into());
            ui.set_next_text(name(cur + 1).map(|s| format!("Dopo: {} · {s}", cur + 1)).unwrap_or_default().into());
            CUES.with(|m| sync(m, rows));
            a.shown_cue = cur;
        }
    });
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    let bridge = get("--bridge").unwrap_or_else(|| "127.0.0.1:8080".into());
    let mqtt = get("--mqtt").unwrap_or_else(|| "127.0.0.1:11883".into());
    if std::env::var_os("SLINT_BACKEND").is_none() {
        // SAFETY: all'avvio, prima di ogni altro thread
        unsafe { std::env::set_var("SLINT_BACKEND", "winit-software") };
    }
    let ui = AppWindow::new()?;
    ui.set_lanes(LANES.with(|m| ModelRc::from(m.clone())));
    ui.set_blocks(BLOCKS.with(|m| ModelRc::from(m.clone())));
    ui.set_cues(CUES.with(|m| ModelRc::from(m.clone())));
    ui.set_scenes(SCENES.with(|m| ModelRc::from(m.clone())));
    APP.with(|a| a.borrow_mut().scene_fade = -1.0);
    let link: Arc<Link> = Link::start(&bridge, &mqtt, "gaia-show");
    let (ttx, trx) = std::sync::mpsc::channel();
    THUMB_TX.with(|t| *t.borrow_mut() = Some(ttx));
    THUMB_RX.with(|t| *t.borrow_mut() = Some(trx));

    let cmd = |l: &Arc<Link>, action: &'static str, value: Option<serde_json::Value>| {
        if !l.clock_cmd(action, value) {
            say("Broker non collegato: comando non inviato");
        }
    };
    let l = link.clone();
    ui.on_play_toggle(move || cmd(&l, "toggle", None));
    let l = link.clone();
    ui.on_stop(move || cmd(&l, "stop", None));
    let l = link.clone();
    ui.on_rewind(move || cmd(&l, "seek", Some(json!(0))));
    let l = link.clone();
    ui.on_go(move || cmd(&l, "go", None));
    let l = link.clone();
    ui.on_back(move || cmd(&l, "back", None));
    let l = link.clone();
    ui.on_seek(move |f| {
        let d = APP.with(|a| a.borrow().show.duration);
        cmd(&l, "seek", Some(json!((f as f64 * d * 100.0).round() / 100.0)));
    });
    let l = link.clone();
    ui.on_cue(move |n| cmd(&l, "cue", Some(json!(n))));
    let l = link.clone();
    ui.on_toggle_lane(move |i| {
        let Some(lane) = APP.with(|a| a.borrow().show.lanes.get(i as usize).cloned()) else { return };
        if let Err(e) = timeline::toggle(&l, &lane) {
            say(e);
        }
    });

    // scene: tocco = PROSSIMA; GO la richiama (/dmx/scene col fade di DMX Master) e prepara la dopo;
    // BACK richiama quella prima dell'attiva (Scene GO della Plancia)
    ui.on_scene_pick(|k| {
        APP.with(|a| {
            let mut a = a.borrow_mut();
            a.scene_sel = a.scene_list.get(k as usize).map(|s| s.index);
            a.shown_scene.clear();
        })
    });
    let l = link.clone();
    ui.on_scene_go(move || {
        let r = APP.with(|a| {
            let mut a = a.borrow_mut();
            let Some(k) = scene_next(&a) else { return Err("Nessuna scena in scaletta") };
            let idx = a.scene_list[k].index;
            l.osc("/dmx/scene", json!([idx]))?;
            a.scene_sel = a.scene_list.get((k + 1) % a.scene_list.len()).map(|s| s.index);
            a.shown_scene.clear();
            Ok(())
        });
        if let Err(e) = r {
            say(e);
        }
    });
    let l = link.clone();
    ui.on_scene_back(move || {
        let r = APP.with(|a| {
            let mut a = a.borrow_mut();
            let next = scene_next(&a);
            let Some(b) = timeline::scene_back(&a.scene_list, a.scene_active, next) else { return Err("Niente prima della scena attiva") };
            l.osc("/dmx/scene", json!([a.scene_list[b].index]))?;
            // la prossima torna quella che era attiva
            a.scene_sel = a.scene_active;
            a.shown_scene.clear();
            Ok(())
        });
        if let Err(e) = r {
            say(e);
        }
    });
    let l = link.clone();
    ui.on_set_fade(move |f| match l.osc("/dmx/fade", json!([f])) {
        Ok(()) => APP.with(|a| a.borrow_mut().scene_fade = f as f64),
        Err(e) => say(e),
    });

    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(33), {
        let w = ui.as_weak();
        let l = link.clone();
        move || {
            if let Some(ui) = w.upgrade() {
                tick(&ui, &l);
            }
        }
    });
    if !args.iter().any(|a| a == "--finestra") {
        let w = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(150), move || {
            if let Some(ui) = w.upgrade() {
                ui.window().set_maximized(true);
            }
        });
    }
    ui.run()
}
