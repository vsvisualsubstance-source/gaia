//! Chi comanda i deck (LIVE, autoplay, timeline AUDIO) e schede del motore.

use crate::*;
use serde_json::Value;
use slint::{ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::time::Instant;

thread_local! {
    /// chi comanda i deck: stato dell'autoplay (audio_auto) e timeline AUDIO accesa (audio_tl), dal bridge
    pub(crate) static MODE: RefCell<(Value, bool)> = const { RefCell::new((Value::Null, false)) };
    /// traccia AUDIO della timeline dello show (layout.audioTimeline del layout condiviso) e
    /// conferma in attesa: modalita' chiesta col primo tocco e quando
    pub(crate) static TL_DOC: RefCell<(Value, Option<(String, Instant)>, u64)> = const { RefCell::new((Value::Null, None, 0)) };
    /// schede del motore (audio_devices): elenchi mostrati nelle tendine
    pub(crate) static DEVS: RefCell<(Vec<String>, Vec<String>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

pub(crate) const NO_DEVICE: &str = "(nessuna)";

/// modalita' e testo dell'autoplay
pub(crate) fn mode_refresh(ui: &AppWindow) {
    MODE.with(|m| {
        let (a, tl) = &*m.borrow();
        let active = a["active"].as_bool().unwrap_or(false);
        ui.set_mode(if *tl { "timeline" } else if active { "playlist" } else { "live" }.into());
        ui.set_auto_active(active);
        let t = |x: &Value| x["title"].as_str().map(|t| format!("{t}{}", x["deck"].as_str().map(|d| format!(" ({d})")).unwrap_or_default()));
        let txt = if active {
            format!(
                "Autoplay da {} · {} · dissolvenza {} s{}{}{}{}",
                a["sourceName"].as_str().unwrap_or("?"),
                if a["mode"] == "order" { "in ordine" } else { "a caso" },
                a["fade"].as_f64().unwrap_or(0.0),
                t(&a["now"]).map(|x| format!(" · in onda: {x}")).unwrap_or_default(),
                t(&a["next"]).map(|x| format!(" · dopo: {x}")).unwrap_or_default(),
                if a["waiting"].as_bool() == Some(true) { " · aspetta: comanda la timeline" } else { "" },
                a["error"].as_str().filter(|e| !e.is_empty()).map(|e| format!(" · {e}")).unwrap_or_default()
            )
        } else if *tl {
            "La traccia AUDIO della timeline dello show comanda i deck: l'autoplay aspetterebbe.".to_string()
        } else {
            "Autoplay: suona da solo sui deck A e B, alternandoli, dalla playlist mostrata o da tutta la libreria.".to_string()
        };
        ui.set_auto_text(txt.into());
    });
}

/// elenco delle schede dal motore (out.list): tendine di master, cuffia e luci
pub(crate) fn devices_set(ui: &AppWindow, v: &Value) {
    let names: Vec<String> = v["outputs"].as_array().map(|a| a.iter().filter_map(|o| o["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    let cur = |k: &str| v["current"][k].as_str().map(String::from);
    let (dev, cue, tap) = (cur("device"), cur("cue_device"), cur("tap_device"));
    // la scelta attuale puo' essere una parte di nome o piu' schede di riserva ("a|b"): resta in cima
    let mut master = names.clone();
    if let Some(d) = &dev {
        if !master.contains(d) {
            master.insert(0, d.clone());
        }
    }
    let mut other = vec![NO_DEVICE.to_string()];
    for c in [&cue, &tap].into_iter().flatten() {
        if !names.contains(c) && !other.contains(c) {
            other.push(c.clone());
        }
    }
    other.extend(names.iter().cloned());
    let idx = |list: &[String], x: &Option<String>| x.as_ref().and_then(|x| list.iter().position(|n| n == x)).unwrap_or(0) as i32;
    ui.set_dev_master(ModelRc::new(VecModel::from(master.iter().map(SharedString::from).collect::<Vec<_>>())));
    ui.set_dev_other(ModelRc::new(VecModel::from(other.iter().map(SharedString::from).collect::<Vec<_>>())));
    ui.set_dev_master_index(idx(&master, &dev));
    ui.set_dev_cue_index(idx(&other, &cue));
    ui.set_dev_tap_index(idx(&other, &tap));
    ui.set_dev_text(
        format!(
            "Adesso: master {} · cuffia {} · luci {}. La copia per le luci va su un cavo virtuale (CABLE Input), se no DMX Master non sente la musica.",
            dev.as_deref().unwrap_or("predefinita di Windows"),
            cue.as_deref().unwrap_or("canali 3-4 o nessuna"),
            tap.as_deref().unwrap_or("nessuna")
        )
        .into(),
    );
    DEVS.with(|d| *d.borrow_mut() = (master, other));
}
