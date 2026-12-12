//! Vista SHOW della Regia: le tracce luci, video e video motore dello show (crate gaia-link, come
//! l'app Show), testina e trasporto. Le luci qui si guardano soltanto.

use crate::{AppWindow, Sv, SvBlock, SvLane, SvTick};
use gaia_link::{link, timeline};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// vista SHOW: tracce mostrate (luci in sola lettura, per sapere dove si e')
// "regia" (12/12) per ultima: c'e' solo con il montaggio nello show, e l'indice delle righe resta quello di qui
const SV_LANES: [&str; 4] = ["luci", "video", "vmotore", "regia"];

#[derive(Default)]
struct SvState {
    show: timeline::Show,
    built: String,
    shown: String,
    note: String,
    note_at: Option<Instant>,
}

thread_local! {
    static SV: RefCell<SvState> = RefCell::new(SvState::default());
    /// miniature dei blocchi della vista SHOW (come l'app Show: gaia-link link::Thumbs)
    static SV_LOADER: RefCell<link::Thumbs> = RefCell::new(link::Thumbs::default());
    static SV_THUMBS: RefCell<HashMap<String, slint::Image>> = RefCell::new(HashMap::new());
}

fn sv_say(s: &str) {
    SV.with(|v| {
        let mut v = v.borrow_mut();
        v.note = s.into();
        v.note_at = Some(Instant::now());
    });
}

pub fn wire(ui: &AppWindow, l: std::sync::Arc<link::Link>) {
    let g = ui.global::<Sv>();
    let cmd = |l: &link::Link, a: &str, v: Option<Value>| {
        if !l.clock_cmd(a, v) {
            sv_say("Broker non collegato: comando non inviato");
        }
    };
    let k = l.clone();
    g.on_play_toggle(move || cmd(&k, "toggle", None));
    let k = l.clone();
    g.on_stop(move || cmd(&k, "stop", None));
    let k = l.clone();
    g.on_go(move || cmd(&k, "go", None));
    let k = l.clone();
    g.on_back(move || cmd(&k, "back", None));
    let k = l.clone();
    g.on_seek(move |f| {
        let d = SV.with(|v| v.borrow().show.duration);
        cmd(&k, "seek", Some(json!((f as f64 * d * 100.0).round() / 100.0)));
    });
    let k = l.clone();
    g.on_toggle_lane(move |i| {
        let lane = SV.with(|v| {
            let v = v.borrow();
            SV_LANES.get(i as usize).and_then(|id| v.show.lanes.iter().find(|x| x.id == *id).cloned())
        });
        if let Some(lane) = lane {
            if let Err(e) = timeline::toggle(&k, &lane) {
                sv_say(e);
            }
        }
    });
}

/// 30 volte al secondo, solo con la vista SHOW aperta
pub fn tick(ui: &AppWindow, l: &std::sync::Arc<link::Link>) {
    let g = ui.global::<Sv>();
    let sh = l.sh.lock().unwrap();
    let clock = sh.clock.clone();
    let ok = clock.as_ref().is_some_and(|c| c.fresh());
    let t = clock.as_ref().map(|c| c.pos()).unwrap_or(0.0);
    let follows = timeline::clock_follows(sh.show_layout(), clock.as_ref().and_then(|c| c.st["name"].as_str()).unwrap_or(""));
    let len = if follows { clock.as_ref().map(|c| c.f("length")).unwrap_or(0.0) } else { 0.0 };
    SV.with(|v| {
        let mut v = v.borrow_mut();
        let sig = format!("{}|{len}|{:?}", sh.layout_rev, sh.td_service("show_active"));
        let rebuilt = v.built != sig;
        if rebuilt {
            v.show = timeline::from_layout(sh.show_layout(), len);
            v.built = sig;
            let d = v.show.duration;
            let step = [5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0].into_iter().find(|s| d / s <= 12.0).unwrap_or(600.0);
            let ticks: Vec<SvTick> = (0..)
                .map(|k| k as f64 * step)
                .take_while(|x| *x < d)
                .map(|x| SvTick { x: (x / d) as f32, label: format!("{}:{:02}", (x / 60.0) as u64, (x % 60.0) as u64).into() })
                .collect();
            g.set_ticks(ModelRc::new(VecModel::from(ticks)));
            g.set_project(v.show.project.clone().into());
        }
        let d = v.show.duration.max(0.001);
        g.set_bridge_ok(sh.bridge_ok);
        g.set_mqtt_ok(sh.mqtt_ok);
        g.set_clock_ok(ok);
        g.set_master(clock.as_ref().and_then(|c| c.st["master"].as_str()).unwrap_or("").into());
        g.set_playing(ok && clock.as_ref().is_some_and(|c| c.playing()));
        g.set_time_text(timeline::mmss(t).into());
        g.set_len_text(timeline::mmss(v.show.duration).into());
        g.set_pos((t / d).clamp(0.0, 1.0) as f32);
        if v.note_at.is_some_and(|n| n.elapsed() > Duration::from_secs(6)) {
            v.note.clear();
            v.note_at = None;
        }
        g.set_note(if !sh.bridge_ok {
            "Plancia (bridge) non raggiungibile: niente tracce".into()
        } else if !follows {
            "DMX Master ha la timeline di un altro progetto: mandala dalla Plancia con ⇪ TD".into()
        } else {
            v.note.clone().into()
        });
        // cue luci: la dice l'orologio
        let cur = clock.as_ref().filter(|_| ok && follows).and_then(|c| c.st["cue"]["index"].as_i64()).unwrap_or(0);
        // miniature: arrivate -> blocchi rifatti; chieste quelle delle tracce mostrate
        let (arrived, retry) = SV_LOADER.with(|x| x.borrow_mut().poll(sh.pd_rev));
        let got = !arrived.is_empty();
        for (k, (w, h, rgba)) in arrived {
            let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
            buf.make_mut_bytes().copy_from_slice(&rgba);
            SV_THUMBS.with(|t| t.borrow_mut().insert(k, slint::Image::from_rgba8(buf)));
        }
        if rebuilt || got || retry {
            let keys: Vec<String> = v.show.lanes.iter().filter(|x| SV_LANES.contains(&x.id)).flat_map(|x| x.blocks.iter().map(|b| b.thumb.clone())).collect();
            SV_LOADER.with(|x| x.borrow_mut().ask(l, keys));
        }
        if got {
            v.shown.clear();
        }
        let lanes: Vec<(usize, timeline::Lane)> = SV_LANES.iter().filter_map(|id| v.show.lanes.iter().enumerate().find(|(_, x)| x.id == *id).map(|(i, x)| (i, x.clone()))).collect();
        let now: Vec<Option<usize>> = lanes.iter().map(|(i, _)| v.show.now(*i, t)).collect();
        let shown = format!("{}|{now:?}|{cur}", v.built);
        if rebuilt || shown != v.shown {
            let n = v.show.cues.len() as i64;
            let name = |k: i64| v.show.cues.get((k - 1).max(0) as usize).filter(|_| k >= 1).map(|c| c.name.clone());
            g.set_cue_text(
                match name(cur) {
                    Some(s) => format!("Cue luci {cur}/{n} · {s}"),
                    None if n > 0 => format!("{n} cue luci · nessuna in onda"),
                    None => "Nessuna cue luci".into(),
                }
                .into(),
            );
            g.set_next_text(name(cur + 1).map(|s| format!("Dopo: {} · {s}", cur + 1)).unwrap_or_default().into());
            let rows: Vec<SvLane> = lanes
                .iter()
                .zip(&now)
                .map(|((_, l), on)| {
                    let (state, running, can, ask) = timeline::lane_state(l, |s| sh.td_service(s));
                    let cur = on.and_then(|k| l.blocks.get(k)).map(|b| b.label.clone()).unwrap_or_else(|| if l.blocks.is_empty() { "nessuna cue".into() } else { "—".into() });
                    // le luci qui si guardano soltanto: LIVE / TIMELINE dall'app Show o dalla Plancia
                    let can = can && l.id != "luci";
                    SvLane { name: l.name.into(), state: state.into(), running, can_toggle: can, ask: ask.into(), now: cur.into(), empty: l.blocks.is_empty() }
                })
                .collect();
            let blocks: Vec<SvBlock> = lanes
                .iter()
                .zip(&now)
                .enumerate()
                .flat_map(|(r, ((_, l), on))| {
                    l.blocks.iter().enumerate().map(move |(k, b)| {
                        let img = SV_THUMBS.with(|t| t.borrow().get(&b.thumb).cloned());
                        SvBlock { lane: r as i32, x: (b.t0 / d) as f32, w: ((b.t1 - b.t0) / d) as f32, label: b.label.clone().into(), on: *on == Some(k), has_img: img.is_some(), img: img.unwrap_or_default() }
                    })
                })
                .collect();
            g.set_lanes(ModelRc::new(VecModel::from(rows)));
            g.set_blocks(ModelRc::new(VecModel::from(blocks)));
            v.shown = shown;
        }
    });
}
