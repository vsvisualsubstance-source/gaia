//! Aggiornamento dell'interfaccia 30 volte al secondo: testina, tempo, cosa sta andando, scaletta,
//! cue, motori. Legge lo stato (state.rs) e il collegamento (gaia-link), le righe le fa view.rs;
//! qui solo cosa rifare e quando, e i modelli Slint.

use crate::{AppWindow, BlockRow, CueRow, LaneRow, SceneRow, state, view};
use gaia_link::link::{Link, Thumbs};
use gaia_link::timeline;
use slint::{ModelRc, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

thread_local! {
    static LANES: Rc<VecModel<LaneRow>> = Rc::new(VecModel::default());
    static BLOCKS: Rc<VecModel<BlockRow>> = Rc::new(VecModel::default());
    static CUES: Rc<VecModel<CueRow>> = Rc::new(VecModel::default());
    static SCENES: Rc<VecModel<SceneRow>> = Rc::new(VecModel::default());
    /// miniature dei blocchi: chiave (timeline.rs Block.thumb) -> immagine; chieste (una volta)
    static THUMBS: RefCell<HashMap<String, slint::Image>> = RefCell::new(HashMap::new());
    static LOADER: RefCell<Thumbs> = RefCell::new(Thumbs::default());
}

/// i modelli delle liste all'interfaccia (una volta, all'avvio)
pub fn attach(ui: &AppWindow) {
    ui.set_lanes(LANES.with(|m| ModelRc::from(m.clone())));
    ui.set_blocks(BLOCKS.with(|m| ModelRc::from(m.clone())));
    ui.set_cues(CUES.with(|m| ModelRc::from(m.clone())));
    ui.set_scenes(SCENES.with(|m| ModelRc::from(m.clone())));
}

/// a ogni giro: motori, poi interfaccia
pub fn tick(ui: &AppWindow, l: &Arc<Link>) {
    refresh(ui, l);
    crate::tc::tick(ui, l);
    crate::mano::tick(ui, l);
    if let Some(st) = state::engines(|e| {
        e.tick(l);
        e.status()
    }) {
        ui.set_native_on(st.on);
        ui.set_native_text(view::engines_text(&st).into());
    }
}

/// testina, tempo, tracce rifatte se cambia il progetto
fn refresh(ui: &AppWindow, l: &Arc<Link>) {
    let sh = l.sh.lock().unwrap();
    let clock = sh.clock.clone();
    state::app(|a| {
        // orologio con la timeline di un altro progetto: si mostra quella del progetto (come la Plancia)
        let clock_name = clock.as_ref().and_then(|c| c.st["name"].as_str()).unwrap_or("").to_string();
        let follows = timeline::clock_follows(sh.show_layout(), &clock_name);
        let len = if follows { clock.as_ref().map(|c| c.f("length")).unwrap_or(0.0) } else { 0.0 };
        let td_sig = format!("{:?}", ["show_active", "show_mute_chases", "show_mute_effects"].map(|s| sh.td_service(s)));
        let rebuild = a.built_rev != sh.layout_rev || (a.built_len - len).abs() > 1e-6 || a.built_td != td_sig;
        if rebuild {
            a.show = timeline::from_layout(sh.show_layout(), len);
            a.built_rev = sh.layout_rev;
            a.built_len = len;
            a.built_td = td_sig;
            a.shown_now.clear();
            a.shown_cue = -2;
            ui.set_ticks(ModelRc::new(VecModel::from(view::ticks(a.show.duration))));
            ui.set_project(a.show.project.clone().into());
            ui.set_run_name(sh.run_name.clone().into());
        }

        // trasporto
        let ok = clock.as_ref().is_some_and(|c| c.fresh());
        let t = clock.as_ref().map(|c| c.pos()).unwrap_or(0.0);
        let looping = clock.as_ref().is_some_and(|c| c.looping());
        ui.set_clock_ok(ok);
        ui.set_clock_via(clock.as_ref().map(|c| c.via).unwrap_or("").into());
        ui.set_master(clock.as_ref().and_then(|c| c.st["master"].as_str()).unwrap_or("").into());
        ui.set_playing(ok && clock.as_ref().is_some_and(|c| c.playing()));
        ui.set_looping(looping);
        ui.set_time_text(timeline::mmss(t).into());
        ui.set_len_text(timeline::mmss(a.show.duration).into());
        let bpm = clock.as_ref().map(|c| c.f("bpm")).filter(|b| *b > 0.0).unwrap_or(a.show.bpm);
        ui.set_bpm_text(if bpm > 0.0 { format!("{bpm:.0} BPM") } else { String::new() }.into());
        // Ableton Link: peer, tempo della sessione, battuta (o l'attesa della battuta)
        if let Some(v) = crate::ableton::ABL.get().map(|x| x.view()) {
            ui.set_link_on(v.on);
            let peers = match v.peers { 0 => "nessun peer".to_string(), 1 => "1 peer".to_string(), n => format!("{n} peer") };
            let b = v.beat.max(0.0).floor() as i64;
            let tail = if v.wait { "attende la battuta".to_string() } else { format!("{}.{}", b / 4 + 1, b % 4 + 1) };
            ui.set_link_text(if v.on { format!("{peers} · {:.0} BPM · {tail}", v.bpm) } else { String::new() }.into());
        }
        ui.set_pos((t / a.show.duration.max(0.001)).clamp(0.0, 1.0) as f32);
        ui.set_bridge_ok(sh.bridge_ok);
        ui.set_mqtt_ok(sh.mqtt_ok);
        ui.set_note(view::note(sh.bridge_ok, follows, if clock_name.is_empty() { "?" } else { &clock_name }, a.note()).into());

        // miniature arrivate: si rifanno i blocchi; patch di PatchDeck nuove: si richiedono quelle mancate
        let (arrived, retry) = LOADER.with(|x| x.borrow_mut().poll(sh.pd_rev));
        let got = !arrived.is_empty();
        for (k, (w, h, rgba)) in arrived {
            let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
            buf.make_mut_bytes().copy_from_slice(&rgba);
            THUMBS.with(|t| t.borrow_mut().insert(k, slint::Image::from_rgba8(buf)));
        }
        if rebuild || got || retry {
            let keys: Vec<String> = a.show.lanes.iter().flat_map(|l| l.blocks.iter().map(|b| b.thumb.clone())).collect();
            LOADER.with(|x| x.borrow_mut().ask(l, keys));
        }
        if got {
            a.shown_now.clear();
        }

        // in onda per traccia
        let now: Vec<Option<usize>> = (0..a.show.lanes.len()).map(|i| a.show.now(i, t)).collect();
        if rebuild || now != a.shown_now {
            LANES.with(|m| view::sync(m, view::lane_rows(&a.show, &now, |s| sh.td_service(s))));
            THUMBS.with(|th| BLOCKS.with(|m| view::sync(m, view::block_rows(&a.show, &now, &th.borrow()))));
            a.shown_now = now;
        }

        // scaletta delle scene del progetto, scena attiva da DMX Master
        let (all, active) = sh.scenes();
        a.scene_list = timeline::setlist(sh.show_layout(), &all);
        a.scene_active = active;
        let next = a.scene_next();
        let sig = format!("{:?}|{active:?}|{next:?}|{}", a.scene_list, all.len());
        if sig != a.shown_scene {
            ui.set_scene_text(view::scene_text(&all, &a.scene_list, active, next).into());
            SCENES.with(|m| view::sync(m, view::scene_rows(&a.scene_list, active, next)));
            a.shown_scene = sig;
        }
        ui.set_scene_fade(a.scene_fade as f32);

        // cue delle luci: quella in onda la dice l'orologio (cue.index, da 1)
        let cur = clock.as_ref().filter(|_| ok && follows).and_then(|c| c.st["cue"]["index"].as_i64()).unwrap_or(0);
        if rebuild || cur != a.shown_cue {
            let (now_text, next_text) = view::cue_texts(&a.show, cur);
            ui.set_cue_text(now_text.into());
            ui.set_next_text(next_text.into());
            CUES.with(|m| view::sync(m, view::cue_rows(&a.show, cur, looping)));
            a.shown_cue = cur;
        }
    });
}
