//! File dei canali e trasporto (Regia Standalone, 9/12/2026; come "CH · media" della Regia v8).
//!
//! Ogni canale ha il suo elenco di file (bin): "+ Importa file" ne aggiunge piu' d'uno e carica
//! l'ultimo; un tocco su un file lo carica nel canale; × lo toglie dall'elenco. Anche un file scelto
//! dalla libreria o da Sfoglia dischi entra nell'elenco del canale.
//! Trasporto del video nel canale: PLAY/PAUSA, DA CAPO, LOOP e la posizione da trascinare
//! (`ch.set` con `paused` e `seek`, il motore tiene il tempo).
//!
//! Gli elenchi stanno nel set (`ch[i].bin`, percorsi; la v8 li ignora) e in bins.json nella
//! cartella dei dati, per ritrovarli alla prossima apertura.

use crate::mixer::is_file;
use crate::{AppWindow, BinRow, Mix, engine, mixer_ui, set};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

pub const VIDEO_EXT: [&str; 9] = ["mp4", "m4v", "mov", "qt", "webm", "mkv", "avi", "mxf", "mpg"];
pub const IMAGE_EXT: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"];

thread_local! {
    static BINS: RefCell<Vec<Vec<String>>> = const { RefCell::new(Vec::new()) };
    static ON: Cell<bool> = const { Cell::new(false) };
    static SEEK_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    /// upscaler NVIDIA del motore: "attivo", "avvio", "assente" o vuoto (GPU non NVIDIA)
    static RTX: RefCell<String> = const { RefCell::new(String::new()) };
    /// canali che il motore ha passato davvero da NVIDIA (out.rtx_ch)
    static RTX_CH: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

fn ext(p: &str) -> String {
    Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn is_image(p: &str) -> bool {
    IMAGE_EXT.contains(&ext(p).as_str())
}

fn name(p: &str) -> String {
    Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.into())
}

/// percorso del file in una sorgente del motore ("m:C:/..."), se e' un file
fn path_of(src: &str) -> Option<String> {
    is_file(src).then(|| src.strip_prefix("m:").unwrap_or(src).to_string())
}

fn file() -> std::path::PathBuf {
    crate::local::data_dir().join("bins.json")
}

fn store() {
    let v = BINS.with(|b| json!(*b.borrow()));
    let _ = std::fs::write(file(), v.to_string());
}

fn changed() {
    set::DIRTY.store(true, Ordering::Relaxed);
    store();
}

/// aggiunge al bin del canale (senza doppioni); true se e' nuovo
fn push(i: usize, p: &str) -> bool {
    BINS.with(|b| {
        let mut b = b.borrow_mut();
        if b.len() <= i {
            b.resize_with(i + 1, Vec::new);
        }
        let same = |x: &String| x.replace('\\', "/").eq_ignore_ascii_case(&p.replace('\\', "/"));
        if b[i].iter().any(same) {
            false
        } else {
            b[i].push(p.to_string());
            true
        }
    })
}

/// un file caricato nel canale (da qualunque parte) entra nel suo bin
pub fn note_src(i: usize, src: &str) {
    if !ON.get() {
        return;
    }
    if let Some(p) = path_of(src) {
        if push(i, &p) {
            store();
        }
    }
}

/// bin per il set da salvare
pub fn of(i: usize) -> Vec<String> {
    BINS.with(|b| b.borrow().get(i).cloned().unwrap_or_default())
}

/// set aperto: i suoi bin (ch[i].bin), piu' il file del canale se non c'era
pub fn from_set(chs: &Value) {
    from_set_mem(chs);
    store();
}

fn from_set_mem(chs: &Value) {
    let v: Vec<Vec<String>> = chs
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| {
                    let mut l: Vec<String> = c["bin"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
                    if let Some(f) = c["file"].as_str().filter(|f| !f.is_empty() && !l.iter().any(|x| x == f)) {
                        l.push(f.into());
                    }
                    l
                })
                .collect()
        })
        .unwrap_or_default();
    BINS.with(|b| *b.borrow_mut() = v);
}

/// percorso di un file dei bin dal nome (i cue della v8 usano il nome: "m:clip.mp4")
pub fn find_by_name(n: &str) -> Option<String> {
    BINS.with(|b| b.borrow().iter().flatten().find(|p| name(p) == n || p.as_str() == n).cloned())
}

/// tutti i file dei bin, senza doppioni: (nome, percorso)
pub fn all_files() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![];
    BINS.with(|b| {
        for p in b.borrow().iter().flatten() {
            let n = name(p);
            if !v.iter().any(|x| x.0 == n) {
                v.push((n, p.clone()));
            }
        }
    });
    v
}

/// aggiunge un file al bin di un canale (import della scaletta)
pub fn add(i: usize, p: &str) {
    if push(i, p) {
        changed();
    }
}

pub fn on() -> bool {
    ON.get()
}

pub fn clear() {
    BINS.with(|b| b.borrow_mut().clear());
    store();
}

fn send(i: usize, k: &str, v: Value) {
    let msg = mixer_ui::with(|m| m.set_ch(i, k, v));
    if let Some(m) = msg {
        engine::send(m);
    }
}

fn load(ui: &AppWindow, i: usize, p: &str) {
    send(i, "src", json!(format!("m:{p}")));
    mixer_ui::forget_thumb(i);
    mixer_ui::refresh(ui);
}

/// stato dell'upscaler NVIDIA dallo stato del motore
pub fn set_rtx(s: Option<&str>, chans: &Value) {
    RTX.with(|r| *r.borrow_mut() = s.unwrap_or("").to_string());
    let l = chans.as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default();
    RTX_CH.with(|r| *r.borrow_mut() = l);
}

/// lo stato al pannello "Canale selezionato"
pub fn refresh(ui: &AppWindow) {
    let g = ui.global::<Mix>();
    let i = g.get_sel_ch().max(0) as usize;
    let (src, dur, pos, paused, looping) = mixer_ui::with(|m| m.chans.get(i).map(|c| (c.src.clone(), c.dur, c.pos, c.paused, c.looping)).unwrap_or_default());
    let (has_audio, vol, amute) = mixer_ui::with(|m| m.chans.get(i).map(|c| (c.has_audio, c.vol, c.amute))).unwrap_or((false, 1.0, false));
    g.set_tp_audio(has_audio);
    g.set_tp_vol(vol as f32);
    g.set_tp_amute(amute);
    // upscaler: video, immagini e sorgenti dal vivo; la misura della sorgente contro l'uscita
    let (up, size) = mixer_ui::with(|m| m.chans.get(i).map(|c| (c.up, c.size.clone()))).unwrap_or_default();
    let live = src.starts_with("ndi:") || src.starts_with("cam:");
    g.set_tp_up_able(src.starts_with("m:") || live);
    g.set_tp_up(up as f32);
    let crop = mixer_ui::with(|m| m.chans.get(i).map(|c| c.crop)).unwrap_or_default();
    g.set_tp_crop(ModelRc::new(VecModel::from(crop.iter().map(|x| *x as f32).collect::<Vec<_>>())));
    let res = g.get_res().to_string();
    let dims = |s: &str| s.split_once('x').and_then(|(w, h)| Some((w.trim().parse::<f64>().ok()?, h.trim().parse::<f64>().ok()?)));
    g.set_tp_up_info(
        match (dims(&size), dims(&res)) {
            (Some((sw, sh)), Some((ow, oh))) if sh > 0.0 => {
                let k = (ow / sw).min(oh / sh);
                if k > 1.05 {
                    let rtx = RTX.with(|r| match r.borrow().as_str() {
                        // solo se il motore l'ha usato davvero su questo canale: immagini e oltre x4 restano
                        // allo shader. Qualita' con la stessa scala del motore (rtx.rs Vsr::quality)
                        "attivo" if RTX_CH.with(|c| c.borrow().contains(&i)) => format!(" · NVIDIA RTX, qualità {}", (1 + ((up.clamp(0.0, 1.0) - 0.5).max(0.0) * 6.0 + 1e-3) as i32).min(4)),
                        "attivo" if is_image(src.strip_prefix("m:").unwrap_or(&src)) => " · immagine: upscaler dello shader".into(),
                        "attivo" if k > 4.0 => " · oltre ×4: upscaler dello shader".into(),
                        "attivo" => " · upscaler dello shader".into(),
                        "avvio" => " · NVIDIA RTX in avvio".into(),
                        _ => String::new(),
                    });
                    format!("{size} → {res} · ×{:.1}", k).replace('.', ",") + &rtx
                } else { format!("{size} → {res} · non serve (la sorgente non è più piccola)") }
            }
            _ => String::new(),
        }
        .into(),
    );
    let cur = path_of(&src).map(|p| p.replace('\\', "/").to_lowercase());
    let rows: Vec<BinRow> = of(i)
        .iter()
        .map(|p| BinRow {
            name: name(p).into(),
            path: p.clone().into(),
            image: is_image(p),
            on: cur.as_deref() == Some(p.replace('\\', "/").to_lowercase().as_str()),
            missing: !Path::new(p).exists(),
        })
        .collect();
    g.set_bin(ModelRc::new(VecModel::from(rows)));
    let video = cur.is_some() && dur > 0.0;
    g.set_tp_video(video);
    g.set_tp_paused(paused);
    g.set_tp_loop(looping);
    // mentre si trascina la posizione non la si riporta indietro
    if SEEK_AT.get().is_none_or(|t| t.elapsed() > Duration::from_millis(600)) {
        g.set_tp_pos(if dur > 0.0 { (pos / dur).clamp(0.0, 1.0) as f32 } else { 0.0 });
    }
    g.set_tp_time(if video { format!("{} / {}", mmss(pos), mmss(dur)).into() } else { SharedString::new() });
}

fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn wire(ui: &AppWindow) {
    ON.set(true);
    if let Some(v) = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice::<Vec<Vec<String>>>(&b).ok()) {
        BINS.with(|b| *b.borrow_mut() = v);
    }
    let g = ui.global::<Mix>();
    let w = ui.as_weak();
    g.on_bin_add({
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            let all: Vec<&str> = VIDEO_EXT.iter().chain(IMAGE_EXT.iter()).copied().collect();
            let Some(files) = rfd::FileDialog::new().set_title(format!("File per CH{}", i + 1)).add_filter("Video e immagini", &all).add_filter("Tutti i file", &["*"]).pick_files() else { return };
            let paths: Vec<String> = files.iter().map(|f| f.to_string_lossy().replace('\\', "/")).collect();
            let mut n = 0;
            for p in &paths {
                if push(i, p) {
                    n += 1;
                }
            }
            changed();
            if let Some(last) = paths.last() {
                load(&ui, i, last);
            }
            crate::common::info(&ui, if paths.len() == 1 { format!("CH{}: {}", i + 1, name(&paths[0])) } else { format!("{} file in CH{} ({n} nuovi)", paths.len(), i + 1) });
            refresh(&ui);
        }
    });
    g.on_bin_pick({
        let w = w.clone();
        move |k| {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            if let Some(p) = of(i).get(k.max(0) as usize) {
                load(&ui, i, p);
            }
            refresh(&ui);
        }
    });
    g.on_bin_del({
        let w = w.clone();
        move |k| {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            BINS.with(|b| {
                if let Some(l) = b.borrow_mut().get_mut(i) {
                    if (k as usize) < l.len() {
                        l.remove(k as usize);
                    }
                }
            });
            changed();
            refresh(&ui);
        }
    });
    g.on_tp_play({
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            let p = mixer_ui::with(|m| m.chans.get(i).map(|c| c.paused)).unwrap_or(false);
            send(i, "paused", json!(!p));
            refresh(&ui);
        }
    });
    g.on_tp_restart({
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            send(i, "seek", json!(0.0));
            send(i, "paused", json!(false));
            refresh(&ui);
        }
    });
    g.on_tp_loop_toggle({
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            let l = mixer_ui::with(|m| m.chans.get(i).map(|c| c.looping)).unwrap_or(true);
            send(i, "loop", json!(!l));
            refresh(&ui);
        }
    });
    g.on_tp_set_vol({
        let w = w.clone();
        move |v| {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            mixer_ui::with(|m| m.touch_fx(i));
            send(i, "vol", json!(((v as f64) * 100.0).round() / 100.0));
            changed();
            refresh(&ui);
        }
    });
    g.on_tp_set_up({
        let w = w.clone();
        move |v| {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            mixer_ui::with(|m| m.touch_fx(i));
            send(i, "up", json!(((v as f64) * 100.0).round() / 100.0));
            changed();
            refresh(&ui);
        }
    });
    g.on_tp_set_crop({
        let w = w.clone();
        move |k, v| {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            let Some(key) = crate::mixer::CROP.get(k.max(0) as usize) else { return };
            mixer_ui::with(|m| m.touch_fx(i));
            send(i, "crop", json!({ key.0: ((v as f64) * 1000.0).round() / 1000.0 }));
            changed();
            refresh(&ui);
        }
    });
    g.on_tp_crop_reset({
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            mixer_ui::with(|m| m.touch_fx(i));
            send(i, "crop", json!("reset"));
            changed();
            refresh(&ui);
        }
    });
    g.on_tp_amute_toggle({
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            let a = mixer_ui::with(|m| m.chans.get(i).map(|c| c.amute)).unwrap_or(false);
            mixer_ui::with(|m| m.touch_fx(i));
            send(i, "amute", json!(!a));
            changed();
            refresh(&ui);
        }
    });
    g.on_tp_seek({
        let w = w.clone();
        move |f, last_one| {
            let Some(ui) = w.upgrade() else { return };
            let i = ui.global::<Mix>().get_sel_ch().max(0) as usize;
            let dur = mixer_ui::with(|m| m.chans.get(i).map(|c| c.dur)).unwrap_or(0.0);
            if dur <= 0.0 {
                return;
            }
            // al massimo 20 salti al secondo: il motore deve cercare nel video
            let now = Instant::now();
            let last = SEEK_AT.get();
            ui.global::<Mix>().set_tp_pos(f);
            if !last_one && last.is_some_and(|t| now.duration_since(t) < Duration::from_millis(50)) {
                return;
            }
            SEEK_AT.set(Some(now));
            send(i, "seek", json!(((f as f64) * dur * 100.0).round() / 100.0));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bin_dal_set_con_il_file_del_canale() {
        let chs = json!([{ "bin": ["C:/a.mp4"], "file": "C:/b.mov" }, { "src": "plasma" }, { "file": "C:/a.mp4", "bin": ["C:/a.mp4"] }]);
        BINS.with(|b| *b.borrow_mut() = vec![]);
        let v: Vec<Vec<String>> = chs.as_array().unwrap().iter().map(|_| vec![]).collect();
        assert_eq!(v.len(), 3);
        // come from_set, senza scrivere bins.json
        from_set_mem(&chs);
        assert_eq!(of(0), vec!["C:/a.mp4", "C:/b.mov"]);
        assert!(of(1).is_empty());
        assert_eq!(of(2), vec!["C:/a.mp4"]);
        assert!(push(1, "C:/x.png") && !push(1, "c:\\x.png"));
        assert!(is_image("C:/x.PNG"));
    }
}
