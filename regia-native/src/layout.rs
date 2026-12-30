//! Layout a pannelli della Regia Standalone (9/12/2026, docs/regia-standalone.md), come la Regia v8:
//! 12 pannelli in tre zone (colonna sinistra, colonna destra, larghezza piena), compressi, nascosti,
//! altezza fissata dal bordo basso, divisore tra le colonne, cosa sta sotto il programma.
//!
//! - 7 layout pronti (PRESETS della v8) e quelli salvati con un nome ("I miei layout").
//! - Ogni modifica va nella versione "modificata" del layout (`m:<chiave>`): la base resta com'e'.
//! - Il layout sta nel set (`ui` della v8, stesso formato: un set apre lo stesso layout anche nel
//!   browser) e in layout.json nella cartella dei dati, per ritrovarlo alla prossima apertura.
//! - Le finestre libere della v8 non ci sono: `mode` e `free` di un set si conservano e basta.

use crate::{AppWindow, PanelRow, Ws};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// id, titolo, zona di casa (PANELS della v8)
pub const PANELS: [(&str, &str, &str); 12] = [
    ("vj", "Clip VJ", "L"),
    ("ch", "Canali", "L"),
    ("insp", "Canale selezionato", "L"),
    ("pgm", "Programma", "R"),
    ("mix", "Mix e transizioni", "R"),
    ("rec", "Registrazione", "R"),
    ("aud", "Audio", "R"),
    ("scn", "Scene", "R"),
    ("show", "Scaletta", "F"),
    ("tl", "Timeline", "F"),
    ("out", "Uscite e mapping", "F"),
    ("keys", "Scorciatoie", "F"),
];
const SUBS: [&str; 5] = ["bus", "cues", "outs", "cuesouts", "none"];
const ZONES: [&str; 3] = ["L", "R", "F"];

#[derive(Clone, Debug, PartialEq)]
pub struct Lay {
    z: [Vec<String>; 3],
    col: Vec<String>,
    split: f64,
    pgm_sub: String,
    h: BTreeMap<String, f64>,
    /// finestre libere della v8: qui non usate, riscritte come sono
    mode: String,
    free: Value,
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn preset(l: &[&str], r: &[&str], f: &[&str], col: &[&str], split: f64, sub: &str) -> Lay {
    Lay { z: [ids(l), ids(r), ids(f)], col: ids(col), split, pgm_sub: sub.into(), h: BTreeMap::new(), mode: "cols".into(), free: json!({}) }
}

/// gli 8 layout pronti (6 della v8, VJ della v56, Tessuto del 30/12): chiave, nome, layout
fn presets() -> Vec<(&'static str, &'static str, Lay)> {
    vec![
        ("completo", "Completo", preset(&["ch", "insp"], &["pgm", "mix", "rec", "aud", "scn"], &["show", "tl", "out", "keys"], &[], 0.53, "bus")),
        ("live", "Regia live / VJ", preset(&["ch", "insp"], &["pgm", "mix", "scn", "aud", "rec"], &[], &["rec"], 0.55, "bus")),
        ("teatro", "Teatro", preset(&["show"], &["pgm", "out", "mix"], &[], &["mix"], 0.54, "cues")),
        ("teatrovis", "Teatro + visual", preset(&["show", "ch", "insp"], &["pgm", "out", "mix", "aud", "scn"], &[], &["insp", "mix"], 0.54, "cues")),
        // timeline e programma affiancati in alto: sotto le colonne la timeline restava fuori schermo anche a 1080p
        ("timeline", "Timeline e montaggio", preset(&["tl", "ch"], &["pgm", "insp", "mix", "rec"], &[], &["mix", "rec"], 0.66, "none")),
        ("mapping", "Mapping e uscite", preset(&["out"], &["pgm", "mix"], &[], &[], 0.6, "outs")),
        ("vj", "VJ · griglia di clip", preset(&["vj"], &["pgm", "insp", "mix", "aud", "out"], &[], &["insp", "mix", "aud", "out"], 0.62, "none")),
        // per creare un look: programma grande, manopole accanto (load() apre l'FX del canale scelto)
        ("tessuto", "Tessuto · crea un look", preset(&["pgm", "ch"], &["insp"], &[], &[], 0.6, "none")),
    ]
}

fn known(id: &str) -> bool {
    PANELS.iter().any(|p| p.0 == id)
}

/// fixLay della v8: pannelli validi e una volta sola, divisore tra 0.2 e 0.8
fn fix_lay(v: &Value) -> Lay {
    if !v.is_object() {
        return presets()[0].2.clone();
    }
    let mut seen = Vec::<String>::new();
    let mut z: [Vec<String>; 3] = Default::default();
    for (k, name) in ZONES.iter().enumerate() {
        for id in v[*name].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
            if known(id) && !seen.iter().any(|s| s == id) {
                seen.push(id.into());
                z[k].push(id.into());
            }
        }
    }
    let col = v["col"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).filter(|id| known(id)).map(String::from).collect();
    let split = v["split"].as_f64().filter(|x| *x != 0.0).unwrap_or(0.53).clamp(0.2, 0.8);
    let pgm_sub = v["pgmSub"].as_str().filter(|s| SUBS.contains(s)).unwrap_or("bus").to_string();
    let h = v["h"].as_object().into_iter().flatten().filter(|(k, x)| known(k) && x.as_f64().unwrap_or(0.0) >= 60.0).map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(0.0))).collect();
    let mode = if v["mode"].as_str() == Some("free") { "free" } else { "cols" }.to_string();
    let free = if v["free"].is_object() { v["free"].clone() } else { json!({}) };
    Lay { z, col, split, pgm_sub, h, mode, free }
}

fn lay_value(l: &Lay) -> Value {
    json!({ "L": l.z[0], "R": l.z[1], "F": l.z[2], "col": l.col, "split": l.split, "pgmSub": l.pgm_sub, "h": l.h, "mode": l.mode, "free": l.free })
}

struct UiState {
    cur: String,
    lay: Lay,
    saved: BTreeMap<String, Lay>,
    mods: BTreeMap<String, Lay>,
    /// chiavi del menu, nello stesso ordine dei nomi
    menu: Vec<String>,
    /// finestra stretta: pannelli a schede sotto il programma, e quella aperta
    schede: Vec<String>,
    scheda: String,
    /// finestra larga: pannello nella colonna di mezzo
    mezzo: Option<String>,
}

impl Default for UiState {
    fn default() -> Self {
        UiState { cur: "b:completo".into(), lay: presets()[0].2.clone(), saved: BTreeMap::new(), mods: BTreeMap::new(), menu: vec![], schede: vec![], scheda: String::new(), mezzo: None }
    }
}

thread_local! {
    static UI: RefCell<UiState> = RefCell::new(UiState::default());
    static UIW: RefCell<Option<slint::Weak<AppWindow>>> = const { RefCell::new(None) };
}

fn base_key(k: &str) -> &str {
    k.strip_prefix("m:").unwrap_or(k)
}

fn def_in(u: &UiState, key: &str) -> Option<Lay> {
    if let Some(b) = key.strip_prefix("m:") {
        return u.mods.get(b).cloned();
    }
    if let Some(b) = key.strip_prefix("b:") {
        return presets().into_iter().find(|p| p.0 == b).map(|p| p.2);
    }
    key.strip_prefix("u:").and_then(|n| u.saved.get(n).cloned())
}

fn lay_name(key: &str) -> String {
    if let Some(b) = key.strip_prefix("m:") {
        return format!("{} · modificato", lay_name(b));
    }
    if let Some(b) = key.strip_prefix("b:") {
        return presets().into_iter().find(|p| p.0 == b).map(|p| p.1.to_string()).unwrap_or_else(|| key.into());
    }
    key.get(2..).unwrap_or(key).to_string()
}

/// fixUI della v8 (anche i set vecchi con `mod`: la versione modificata diventa `m:`)
fn fix_ui(o: &Value) -> UiState {
    let mut u = UiState::default();
    if !o.is_object() {
        return u;
    }
    for (k, v) in o["saved"].as_object().into_iter().flatten() {
        u.saved.insert(k.clone(), fix_lay(v));
    }
    for (k, v) in o["mods"].as_object().into_iter().flatten() {
        u.mods.insert(k.clone(), fix_lay(v));
    }
    let mut cur = o["cur"].as_str().unwrap_or("b:completo").to_string();
    if o["mod"].as_bool() == Some(true) && o["lay"].is_object() && !cur.starts_with("m:") {
        u.mods.insert(cur.clone(), fix_lay(&o["lay"]));
        cur = format!("m:{cur}");
    }
    match def_in(&u, &cur) {
        Some(d) => {
            u.cur = cur;
            u.lay = d;
        }
        None => u.lay = presets()[0].2.clone(),
    }
    u
}

fn ui_value(u: &UiState) -> Value {
    let saved: serde_json::Map<String, Value> = u.saved.iter().map(|(k, l)| (k.clone(), lay_value(l))).collect();
    let mods: serde_json::Map<String, Value> = u.mods.iter().map(|(k, l)| (k.clone(), lay_value(l))).collect();
    json!({ "cur": u.cur, "lay": lay_value(&u.lay), "mod": false, "saved": saved, "mods": mods })
}

/// layout presets + i miei, per Maiusc+1...9 (wsList della v8)
fn ws_list(u: &UiState) -> Vec<String> {
    presets().iter().map(|p| format!("b:{}", p.0)).chain(u.saved.keys().map(|n| format!("u:{n}"))).collect()
}

fn layout_file() -> std::path::PathBuf {
    crate::local::data_dir().join("layout.json")
}

/// il layout per il set da salvare (`ui` della v8)
pub fn to_value() -> Value {
    UI.with(|u| ui_value(&u.borrow()))
}

/// all'avvio: l'ultimo layout usato, se no quello del set aperto, se no Completo
pub fn init(ui: &AppWindow, set_ui: &Value) {
    UIW.with(|w| *w.borrow_mut() = Some(ui.as_weak()));
    let last: Value = std::fs::read(layout_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let src = if last.is_object() { &last } else { set_ui };
    UI.with(|u| *u.borrow_mut() = fix_ui(src));
    wire(ui);
    push();
}

/// set aperto: il suo layout
pub fn from_set(v: &Value) {
    if !v.is_object() {
        return;
    }
    UI.with(|u| *u.borrow_mut() = fix_ui(v));
    store();
    push();
}

fn store() {
    let _ = std::fs::write(layout_file(), to_value().to_string());
}

/// come si dispongono le colonne nella misura in uso: schede a destra (stretta), pannello in mezzo (larga).
/// Il layout salvato non cambia; con "Modifica layout" si vede com'e' davvero.
fn disponi(l: &Lay, mis: i32, libero: bool) -> (Vec<String>, Option<String>) {
    let altri: Vec<String> = l.z[1].iter().filter(|x| *x != "pgm" && known(x)).cloned().collect();
    if libero && mis == 0 && l.z[1].iter().any(|x| x == "pgm") && altri.len() > 1 {
        return (altri, None);
    }
    let resta = |k: usize| l.z[k].iter().any(|x| x != "insp");
    let mezzo = libero && mis == 2 && resta(0) && resta(1) && l.z[..2].iter().flatten().any(|x| x == "insp");
    (vec![], mezzo.then(|| "insp".to_string()))
}

/// stato -> interfaccia
fn push() {
    let Some(ui) = UIW.with(|w| w.borrow().as_ref().and_then(|w| w.upgrade())) else { return };
    let g = ui.global::<Ws>();
    UI.with(|u| {
        let mut u = u.borrow_mut();
        // il layout in uso deve esistere (buildWsUI)
        let list = ws_list(&u);
        let bk = base_key(&u.cur).to_string();
        if !list.contains(&bk) || (u.cur.starts_with("m:") && !u.mods.contains_key(&bk)) {
            u.cur = "b:completo".into();
        }
        let (schede, mezzo) = disponi(&u.lay, g.get_mis(), !g.get_edit() && !g.get_locked());
        if !schede.is_empty() && !schede.contains(&u.scheda) {
            // la prima aperta nel layout, se no la prima
            u.scheda = schede.iter().find(|x| !u.lay.col.contains(x)).unwrap_or(&schede[0]).clone();
        }
        u.schede = schede;
        u.mezzo = mezzo;
        let nomi: Vec<SharedString> = u.schede.iter().map(|id| match id.as_str() { "insp" => "Canale", "mix" => "Mix", "rec" => "Registra", "out" => "Uscite", x => title(x) }.into()).collect();
        g.set_schede(ModelRc::new(VecModel::from(nomi)));
        g.set_scheda(u.schede.iter().position(|x| *x == u.scheda).unwrap_or(0) as i32);
        g.set_zm(ModelRc::new(VecModel::from(u.mezzo.iter().map(|id| PanelRow { id: id.as_str().into(), title: title(id).into(), zone: "M".into(), col: false, h: 0.0 }).collect::<Vec<_>>())));
        let rows = |k: usize| -> ModelRc<PanelRow> {
            if k == 1 && !u.schede.is_empty() {
                let v = ["pgm", "schede", u.scheda.as_str()].map(|id| PanelRow { id: id.into(), title: title(id).into(), zone: "S".into(), col: false, h: 0.0 });
                return ModelRc::new(VecModel::from(v.to_vec()));
            }
            let v: Vec<PanelRow> = u.lay.z[k]
                .iter()
                .filter(|id| known(id) && u.mezzo.as_ref() != Some(id))
                .filter_map(|id| PANELS.iter().find(|p| p.0 == id))
                .map(|p| PanelRow {
                    id: p.0.into(),
                    title: p.1.into(),
                    zone: ZONES[k].into(),
                    col: u.lay.col.iter().any(|c| c == p.0),
                    h: u.lay.h.get(p.0).copied().unwrap_or(0.0) as f32,
                })
                .collect();
            ModelRc::new(VecModel::from(v))
        };
        g.set_zl(rows(0));
        g.set_zr(rows(1));
        g.set_zf(rows(2));
        g.set_split(u.lay.split as f32);
        g.set_pgm_sub(SUBS.iter().position(|s| *s == u.lay.pgm_sub).unwrap_or(0) as i32);
        // menu: pronti, poi i miei; sotto ciascuno la sua versione modificata
        let mut keys = vec![];
        let mut names: Vec<SharedString> = vec![];
        for k in &list {
            keys.push(k.clone());
            let star = if k.starts_with("u:") { "★ " } else { "" };
            names.push(format!("{star}{}", lay_name(k)).into());
            if u.mods.contains_key(k) {
                keys.push(format!("m:{k}"));
                names.push(format!("   ↳ {} · modificato", lay_name(k)).into());
            }
        }
        g.set_lay_index(keys.iter().position(|k| *k == u.cur).map(|i| i as i32).unwrap_or(0));
        g.set_lay_names(ModelRc::new(VecModel::from(names)));
        u.menu = keys;
        g.set_titles(ModelRc::new(VecModel::from(PANELS.iter().map(|p| SharedString::from(p.1)).collect::<Vec<_>>())));
        g.set_vis(ModelRc::new(VecModel::from(PANELS.iter().map(|p| known(p.0) && zone_of(&u.lay, p.0).is_some()).collect::<Vec<_>>())));
        let is_m = u.cur.starts_with("m:");
        let bk = base_key(&u.cur).to_string();
        let is_u = bk.starts_with("u:");
        g.set_can_update(is_m && is_u);
        g.set_update_label(format!("Salva le modifiche in \"{}\"", lay_name(&bk)).into());
        g.set_can_reset(is_m);
        g.set_reset_label(format!("Vai alla base \"{}\"", lay_name(&bk)).into());
        g.set_can_delete(is_m || is_u);
        g.set_delete_label(if is_m { "Elimina versione modificata".into() } else { "Elimina layout".into() });
    });
}

fn zone_of(l: &Lay, id: &str) -> Option<usize> {
    l.z.iter().position(|z| z.iter().any(|x| x == id))
}

/// il pannello si vede (c'e' ed e' aperto)
pub fn shown(id: &str) -> bool {
    UI.with(|u| {
        let u = u.borrow();
        if !u.schede.is_empty() && (id == "pgm" || u.schede.iter().any(|x| x == id)) { return id == "pgm" || u.scheda == id; }
        known(id) && zone_of(&u.lay, id).is_some() && (u.mezzo.as_deref() == Some(id) || !u.lay.col.iter().any(|c| c == id))
    })
}

fn toast(s: String) {
    if let Some(ui) = UIW.with(|w| w.borrow().as_ref().and_then(|w| w.upgrade())) {
        crate::common::info(&ui, s);
    }
}

fn dirty() {
    crate::undo::mark();
    store();
}

/// layChanged della v8: la modifica va nella versione modificata
fn changed(f: impl FnOnce(&mut Lay)) {
    UI.with(|u| {
        let mut u = u.borrow_mut();
        f(&mut u.lay);
        let b = base_key(&u.cur).to_string();
        let l = u.lay.clone();
        u.mods.insert(b.clone(), l);
        u.cur = format!("m:{b}");
    });
    dirty();
    push();
}

fn load(key: &str) {
    let ok = UI.with(|u| {
        let mut u = u.borrow_mut();
        match def_in(&u, key) {
            Some(d) => {
                u.cur = key.into();
                u.lay = d;
                true
            }
            None => false,
        }
    });
    if ok {
        dirty();
        push();
        toast(format!("Layout: {}", lay_name(key)));
        // il layout per creare un look parte dalle manopole del canale scelto
        if base_key(key) == "b:tessuto" {
            if let Some(ui) = UIW.with(|w| w.borrow().as_ref().and_then(|w| w.upgrade())) {
                let m = ui.global::<crate::Mix>();
                if m.get_fx_ch() < 0 { m.invoke_open_fx(m.get_sel_ch().max(0)); }
            }
        }
    }
}

fn set_vis(id: &str, on: bool) {
    changed(|l| {
        for z in l.z.iter_mut() {
            z.retain(|x| x != id);
        }
        if on {
            let home = PANELS.iter().find(|p| p.0 == id).map(|p| p.2).unwrap_or("F");
            let k = ZONES.iter().position(|z| *z == home).unwrap_or(2);
            l.z[k].push(id.into());
            l.col.retain(|x| x != id);
        }
    });
}

/// il pannello deve vedersi (FX o TESTO aperti con "Canale selezionato" nascosto o compresso)
pub fn reveal(id: &str) {
    if shown(id) {
        return;
    }
    // finestra stretta: basta cambiare scheda, il layout non si tocca
    if UI.with(|u| { let mut u = u.borrow_mut(); let si = u.schede.iter().any(|x| x == id); if si { u.scheda = id.into(); } si }) {
        return push();
    }
    let hidden = UI.with(|u| zone_of(&u.borrow().lay, id).is_none());
    if hidden {
        set_vis(id, true);
    } else {
        changed(|l| l.col.retain(|x| x != id));
    }
}

fn title(id: &str) -> &'static str {
    PANELS.iter().find(|p| p.0 == id).map(|p| p.1).unwrap_or("")
}

/// misura scelta a mano: di questa macchina, non del set
fn misura_file() -> std::path::PathBuf { crate::local::data_dir().join("misura.txt") }

fn wire(ui: &AppWindow) {
    let g = ui.global::<Ws>();
    g.set_mis_scelta(std::fs::read_to_string(misura_file()).ok().and_then(|t| t.trim().parse().ok()).filter(|x| (0..4).contains(x)).unwrap_or(0));
    g.on_mis_cambiata(push);
    let w = ui.as_weak();
    g.on_mis_scegli(move |i| if let Some(ui) = w.upgrade() {
        let i = i.clamp(0, 3);
        ui.global::<Ws>().set_mis_scelta(i);
        let _ = std::fs::write(misura_file(), i.to_string());
        push();
    });
    let w = ui.as_weak();
    g.on_edit_toggle(move || if let Some(ui) = w.upgrade() {
        let g = ui.global::<Ws>();
        g.set_edit(!g.get_edit());
        push();
        toast(if g.get_edit() { "Modifica layout: sposta, ridimensiona e nascondi i pannelli" } else { "Pannelli bloccati" }.into());
    });
    g.on_apri_scheda(|i| {
        UI.with(|u| { let mut u = u.borrow_mut(); if let Some(x) = u.schede.get(i.max(0) as usize).cloned() { u.scheda = x; } });
        push();
    });
    g.on_load(|i| {
        let key = UI.with(|u| u.borrow().menu.get(i.max(0) as usize).cloned());
        if let Some(k) = key {
            load(&k);
        }
    });
    g.on_cycle(|id| {
        let id = id.to_string();
        let mut to = 0;
        changed(|l| {
            let z = zone_of(l, &id).unwrap_or(2);
            to = (z + 1) % 3;
            l.z[z].retain(|x| *x != id);
            l.z[to].push(id.clone());
        });
        toast(format!("{} → {}", title(&id), ["colonna sinistra", "colonna destra", "larghezza piena"][to]));
    });
    g.on_move(|id, dir| {
        let id = id.to_string();
        changed(|l| {
            if let Some(z) = zone_of(l, &id) {
                let v = &mut l.z[z];
                let i = v.iter().position(|x| *x == id).unwrap_or(0);
                let j = i as i32 + dir;
                if j >= 0 && (j as usize) < v.len() {
                    v.swap(i, j as usize);
                }
            }
        });
    });
    g.on_toggle_col(|id| {
        let id = id.to_string();
        changed(|l| {
            if l.col.contains(&id) {
                l.col.retain(|x| *x != id);
            } else {
                l.col.push(id);
            }
        });
    });
    g.on_hide(|id| {
        let id = id.to_string();
        set_vis(&id, false);
        toast(format!("{} nascosto · si riapre da Pannelli", title(&id)));
    });
    g.on_set_vis(|i, on| {
        if let Some(p) = PANELS.get(i.max(0) as usize) {
            set_vis(p.0, on);
        }
    });
    g.on_set_split(|f| changed(|l| l.split = ((f as f64).clamp(0.2, 0.8) * 1000.0).round() / 1000.0));
    g.on_reset_split(|| {
        let d = UI.with(|u| {
            let u = u.borrow();
            def_in(&u, base_key(&u.cur)).map(|d| d.split).unwrap_or(0.53)
        });
        changed(|l| l.split = d);
    });
    g.on_set_h(|id, h| {
        let id = id.to_string();
        changed(|l| {
            if h >= 60.0 {
                l.h.insert(id, h as f64);
            } else {
                l.h.remove(&id);
            }
        });
    });
    g.on_set_pgm_sub(|i| changed(|l| l.pgm_sub = SUBS.get(i.max(0) as usize).unwrap_or(&"bus").to_string()));
    g.on_save_as(|name| {
        let n: String = name.trim().chars().take(40).collect();
        if n.is_empty() {
            return;
        }
        let (ex, pos) = UI.with(|u| {
            let mut u = u.borrow_mut();
            let ex = u.saved.contains_key(&n);
            let l = u.lay.clone();
            u.saved.insert(n.clone(), l);
            u.cur = format!("u:{n}");
            let pos = ws_list(&u).iter().position(|k| *k == format!("u:{n}")).unwrap_or(0) + 1;
            (ex, pos)
        });
        dirty();
        push();
        toast(if ex { format!("Layout \"{n}\" sovrascritto") } else if pos <= 9 { format!("Layout \"{n}\" salvato · Maiusc+{pos}") } else { format!("Layout \"{n}\" salvato") });
    });
    g.on_update(|| {
        UI.with(|u| {
            let mut u = u.borrow_mut();
            let bk = base_key(&u.cur).to_string();
            if let Some(n) = bk.strip_prefix("u:") {
                let l = u.lay.clone();
                u.saved.insert(n.to_string(), l);
                u.mods.remove(&bk);
                u.cur = bk;
            }
        });
        dirty();
        push();
        toast("Layout aggiornato".into());
    });
    g.on_reset(|| {
        let bk = UI.with(|u| base_key(&u.borrow().cur).to_string());
        load(&bk);
    });
    g.on_delete(|| {
        let (is_m, bk) = UI.with(|u| {
            let u = u.borrow();
            (u.cur.starts_with("m:"), base_key(&u.cur).to_string())
        });
        if is_m {
            UI.with(|u| u.borrow_mut().mods.remove(&bk));
            load(&bk);
            toast(format!("Versione modificata di \"{}\" eliminata", lay_name(&bk)));
        } else if let Some(n) = bk.strip_prefix("u:") {
            UI.with(|u| {
                let mut u = u.borrow_mut();
                u.saved.remove(n);
                u.mods.remove(&bk);
            });
            load("b:completo");
            toast(format!("Layout \"{n}\" eliminato"));
        }
    });
    ui.on_layout_key(|n| {
        let key = UI.with(|u| ws_list(&u.borrow()).get((n - 1).max(0) as usize).cloned());
        if let Some(k) = key {
            load(&k);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fix_lay_dedup_and_clamp() {
        let l = fix_lay(&json!({ "L": ["ch", "ch", "zzz"], "R": ["ch", "pgm"], "split": 0.95, "pgmSub": "x", "h": { "ch": 30, "pgm": 300 } }));
        assert_eq!(l.z[0], vec!["ch"]);
        assert_eq!(l.z[1], vec!["pgm"]);
        assert_eq!(l.split, 0.8);
        assert_eq!(l.pgm_sub, "bus");
        assert_eq!(l.h.len(), 1);
    }

    #[test]
    fn misure() {
        let l = |k: &str| presets().into_iter().find(|p| p.0 == k).unwrap().2;
        // stretta: schede sotto il programma, solo se ce n'e' piu' d'una
        assert_eq!(disponi(&l("vj"), 0, true).0, ["insp", "mix", "aud", "out"]);
        assert!(disponi(&l("tessuto"), 0, true).0.is_empty());
        assert!(disponi(&l("vj"), 0, false).0.is_empty(), "in modifica si vede il layout vero");
        // normale: come salvato; larga: il canale in mezzo, se le due colonne restano piene
        assert_eq!(disponi(&l("completo"), 1, true), (vec![], None));
        assert_eq!(disponi(&l("completo"), 2, true).1.as_deref(), Some("insp"));
        assert_eq!(disponi(&l("tessuto"), 2, true).1, None);
    }

    #[test]
    fn old_mod_becomes_m_key() {
        let u = fix_ui(&json!({ "cur": "b:live", "mod": true, "lay": { "L": ["out"], "R": [], "F": [] } }));
        assert_eq!(u.cur, "m:b:live");
        assert_eq!(u.lay.z[0], vec!["out"]);
        // e si rilegge uguale
        let v = ui_value(&u);
        let u2 = fix_ui(&v);
        assert_eq!(u2.cur, u.cur);
        assert_eq!(u2.lay, u.lay);
    }
}

/// player bloccato (LKALLOW della v8): il layout Teatro (o una sua versione modificata) con i soli
/// pannelli permessi
pub fn lock_to(allow: &[&str]) {
    UI.with(|u| {
        let mut u = u.borrow_mut();
        if base_key(&u.cur) != "b:teatro" || !u.lay.z.iter().flatten().any(|id| id == "show") {
            if let Some(t) = presets().into_iter().find(|p| p.0 == "teatro") {
                u.lay = t.2;
                u.cur = "b:teatro".into();
            }
        }
        for z in u.lay.z.iter_mut() {
            z.retain(|id| allow.contains(&id.as_str()));
        }
        // spettacolo con la timeline: il suo pannello (solo play / stop) sotto, a tutta larghezza
        if allow.contains(&"tl") && !u.lay.z.iter().flatten().any(|id| id == "tl") {
            u.lay.z[2].push("tl".into());
        }
        // Audio (solo la scheda d'uscita): nella colonna di destra, dopo il mix
        if allow.contains(&"aud") && !u.lay.z.iter().flatten().any(|id| id == "aud") {
            u.lay.z[1].push("aud".into());
        }
    });
    store();
    push();
}
