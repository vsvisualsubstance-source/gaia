//! Uscite e mapping (come il pannello "Uscite e mapping" della Regia web): stato delle uscite,
//! uscite in onda dal motore, editor con l'anteprima deformata, cosa fanno i tasti. Il modello va al
//! motore con `regia.model` (solo le uscite: il motore le unisce al modello che ha).

use crate::mapping::Map;
use crate::{AppWindow, Out as OutUi, OutRow, common, engine, raster};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::default());
    static OUT_MODEL: Rc<VecModel<OutRow>> = Rc::new(VecModel::default());
    static SRC_OPTS: Rc<VecModel<SharedString>> = Rc::new(VecModel::default());
    static MON_OPTS: Rc<VecModel<SharedString>> = Rc::new(VecModel::default());
}

/// lo stato delle uscite, in prestito
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| f(&mut a.borrow_mut()))
}

/// un'uscita come la manda la Regia web al motore (engModel)
#[derive(Clone, Debug, PartialEq)]
struct Out {
    id: i64,
    name: String,
    src: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    fl: f64,
    fr: f64,
    ft: f64,
    fb: f64,
    mirror: bool,
    bri: f64,
    mon: String,
    map: Map,
    /// campi della Regia v8 che qui non si usano ma si conservano: contrasto (`con`) e il mapping
    /// memorizzato con "Salva mapping" (`saved`, con `when`)
    con: Value,
    saved: Value,
}

/// i campi del mapping di un'uscita (MKEYS della v8): Salva mapping, file .json del mapping
const MKEYS: [&str; 12] = ["map", "x", "y", "w", "h", "fl", "fr", "ft", "fb", "bri", "con", "mirror"];

impl Out {
    fn new(id: i64, name: &str, mon: &str) -> Self {
        Out { id, name: name.into(), src: "pgm".into(), x: 0.0, y: 0.0, w: 100.0, h: 100.0, fl: 0.0, fr: 0.0, ft: 0.0, fb: 0.0, mirror: false, bri: 1.0, mon: mon.into(), map: Map::default(), con: Value::Null, saved: Value::Null }
    }

    fn from_json(v: &Value) -> Self {
        let f = |k: &str, d: f64| v[k].as_f64().unwrap_or(d);
        // mapping: corners/n/off in "map", modo e griglia accanto (come engModel) o dentro (come S.outputs)
        let mut mj = v["map"].clone();
        if mj.is_object() {
            for k in ["mode", "show"] {
                if mj[k].is_null() && !v[k].is_null() {
                    mj[k] = v[k].clone();
                }
            }
        }
        Out {
            id: v["id"].as_i64().unwrap_or(1),
            name: v["name"].as_str().unwrap_or("Uscita").into(),
            src: v["src"].as_str().unwrap_or("pgm").into(),
            x: f("x", 0.0),
            y: f("y", 0.0),
            w: f("w", 100.0),
            h: f("h", 100.0),
            fl: f("fl", 0.0),
            fr: f("fr", 0.0),
            ft: f("ft", 0.0),
            fb: f("fb", 0.0),
            mirror: v["mirror"].as_bool().unwrap_or(false),
            bri: f("bri", 1.0),
            mon: v["mon"].as_str().or(v["emon"].as_str()).unwrap_or("*").into(),
            map: Map::from_json(&mj),
            con: v["con"].clone(),
            saved: if v["saved"].is_object() { v["saved"].clone() } else { Value::Null },
        }
    }

    /// mapSnap della v8: il mapping (con modo e griglia dentro `map`), area, bordi, luce, specchio
    fn snap(&self) -> Value {
        let j = self.to_json(0, false);
        let mut m = self.map.to_json();
        m["show"] = json!(self.map.show);
        let mut d = json!({});
        for k in MKEYS {
            d[k] = if k == "map" { m.clone() } else if k == "con" { if self.con.is_null() { json!(1) } else { self.con.clone() } } else { j[k].clone() };
        }
        d
    }

    /// mapApply della v8: i campi del mapping presi da d, il resto (nome, sorgente, monitor) resta
    fn apply_snap(&mut self, d: &Value) {
        let mut j = self.to_json(0, false);
        j["con"] = self.con.clone();
        j["saved"] = self.saved.clone();
        for k in MKEYS {
            if !d[k].is_null() {
                j[k] = d[k].clone();
            }
        }
        if d["map"].is_object() {
            // modo e griglia stanno dentro map: non devono vincere quelli vecchi accanto
            j["mode"] = Value::Null;
            j["show"] = Value::Null;
        }
        *self = Out::from_json(&j);
    }

    /// formato di engModel: map {corners, n, off}, modo, griglia e punto scelto accanto
    fn to_json(&self, sel: usize, show: bool) -> Value {
        let r = |x: f64| (x * 1000.0).round() / 1000.0;
        let m = self.map.to_json();
        let mut j = json!({
            "id": self.id, "name": self.name, "src": self.src,
            "x": r(self.x), "y": r(self.y), "w": r(self.w), "h": r(self.h),
            "fl": r(self.fl), "fr": r(self.fr), "ft": r(self.ft), "fb": r(self.fb),
            "mirror": self.mirror, "bri": r(self.bri), "mon": self.mon,
            "map": { "corners": m["corners"], "n": m["n"], "off": m["off"] },
            "show": show || self.map.show, "mode": m["mode"], "sel": sel,
        });
        if !self.con.is_null() {
            j["con"] = self.con.clone();
        }
        if !self.saved.is_null() {
            j["saved"] = self.saved.clone();
        }
        j
    }
}

/// un monitor del motore (stato, `monitors`)
#[derive(Clone, Debug)]
struct Mon {
    value: String,
    text: String,
    w: f64,
    h: f64,
    primary: bool,
}

/// tutto lo stato della Regia, nel thread dell'interfaccia
pub struct App {
    outs: Vec<Out>,
    /// uscita nell'editor e punto scelto per ciascuna
    sel: Option<i64>,
    point: HashMap<i64, usize>,
    mons: Vec<Mon>,
    default_mon: String,
    chans: usize,
    /// finestre aperte dal motore: id -> "monitor · risoluzione"
    wins: HashMap<i64, String>,
    started: bool,
    /// da mandare al motore; ultimo modello mandato; ultima modifica fatta qui
    dirty: bool,
    sent_at: Instant,
    last_sent: String,
    touched: Instant,
    ident_until: Option<Instant>,
    /// trascinamento nell'editor: punto o tutto (corner pin), posizione di partenza
    drag: Option<Drag>,
    /// anteprime arrivate dal motore, una per sorgente (chiave -> w, h, RGBA). Il motore le manda a
    /// tutti i client: con la Regia web aperta arrivano anche bus e canali, e prima la Regia nativa
    /// sostituiva la sua con quella di un'altra sorgente (sfarfallio con la scacchiera)
    pv: HashMap<String, (usize, usize, Vec<u8>)>,
    pv_rev: u64,
    drawn: Option<(u64, String, usize, usize)>,
    rev: u64,
}

#[derive(Clone)]
enum Drag {
    Point { k: usize, ox: f64, oy: f64 },
    All { x: f64, y: f64, c: [[f64; 2]; 4] },
}

impl Default for App {
    fn default() -> Self {
        let now = Instant::now();
        App {
            outs: Vec::new(),
            sel: None,
            point: HashMap::new(),
            mons: Vec::new(),
            default_mon: String::new(),
            chans: 0,
            wins: HashMap::new(),
            started: false,
            dirty: false,
            sent_at: now,
            last_sent: String::new(),
            touched: now - Duration::from_secs(60),
            ident_until: None,
            drag: None,
            pv: HashMap::new(),
            pv_rev: 0,
            drawn: None,
            rev: 0,
        }
    }
}

impl App {
    fn out(&self, id: i64) -> Option<&Out> {
        self.outs.iter().find(|o| o.id == id)
    }
    fn out_mut(&mut self, id: i64) -> Option<&mut Out> {
        self.outs.iter_mut().find(|o| o.id == id)
    }
    fn cur(&mut self) -> Option<&mut Out> {
        let id = self.sel?;
        self.out_mut(id)
    }
    /// qualcosa e' cambiato qui: si manda al motore e si ridisegna
    fn changed(&mut self) {
        self.dirty = true;
        self.touched = Instant::now();
        self.rev += 1;
    }
    fn model(&self) -> Value {
        let ident = self.ident_until.is_some_and(|t| Instant::now() < t);
        json!({ "cmd": "regia.model", "outputs": self.outs.iter().map(|o| o.to_json(*self.point.get(&o.id).unwrap_or(&0), ident)).collect::<Vec<_>>() })
    }
    /// sorgenti: PGM, bus, canali (come la Regia web)
    fn src_list(&self) -> Vec<(String, String)> {
        let mut v = vec![("pgm".into(), "PGM (programma)".into()), ("A".into(), "Bus A".into()), ("B".into(), "Bus B".into())];
        for i in 0..self.chans.max(1) {
            v.push((format!("c{i}"), format!("CH{}", i + 1)));
        }
        v
    }
    /// monitor: nessuno, predefinito del motore, poi quelli collegati (engMonOpts)
    fn mon_list(&self) -> Vec<(String, String)> {
        let def_on = self.default_on().map(|m| format!(" → {}", m.text.split(" · ").next().unwrap_or(""))).unwrap_or_default();
        let mut v = vec![("".to_string(), "— nessuno —".to_string()), ("*".to_string(), format!("predefinito ({}{def_on})", if self.default_mon.is_empty() { "?" } else { &self.default_mon }))];
        v.extend(self.mons.iter().map(|m| (m.value.clone(), m.text.clone())));
        v
    }
    fn default_on(&self) -> Option<&Mon> {
        if self.default_mon == "esterno" {
            self.mons.iter().find(|m| !m.primary)
        } else {
            self.mons.iter().find(|m| m.value == self.default_mon || m.text.contains(&self.default_mon))
        }
    }
    /// misura del monitor di un'uscita: proporzioni dell'editor e passo delle frecce (1 px vero)
    fn mon_size(&self, o: &Out) -> (f64, f64) {
        let m = if o.mon == "*" { self.default_on() } else { self.mons.iter().find(|m| m.value == o.mon) };
        m.map(|m| (m.w, m.h)).unwrap_or((1920.0, 1080.0))
    }
}

/// stato del motore: monitor, canali, finestre, uscite in onda
pub fn adopt(v: &Value) {
    APP.with(|a| {
        let mut a = a.borrow_mut();
        let ms = v["monitors"].as_array().cloned().unwrap_or_default();
        a.mons = ms
            .iter()
            .map(|m| {
                let label = m["label"].as_str().unwrap_or("").to_string();
                let name = m["name"].as_str().unwrap_or("").to_string();
                // come la Regia web: il nome vero se e' unico, se no \\.\DISPLAYn
                let unique = !label.is_empty() && ms.iter().filter(|x| x["label"].as_str() == Some(&label)).count() == 1;
                let short = name.trim_start_matches("\\\\.\\").to_string();
                Mon {
                    value: if unique { label.clone() } else { name.clone() },
                    text: format!("{} {}×{} · {}{}", if label.is_empty() { &short } else { &label }, m["w"], m["h"], short, if m["primary"].as_bool() == Some(true) { " · principale" } else { "" }),
                    w: m["w"].as_f64().unwrap_or(1920.0),
                    h: m["h"].as_f64().unwrap_or(1080.0),
                    primary: m["primary"].as_bool().unwrap_or(false),
                }
            })
            .collect();
        a.default_mon = v["default_monitor"].as_str().unwrap_or("").into();
        a.chans = v["ch"].as_array().map(|c| c.len()).unwrap_or(0);
        a.wins = v["out"]["windows"]
            .as_array()
            .map(|ws| ws.iter().filter_map(|w| Some((w["id"].as_i64()?, format!("aperta · {}", w["res"].as_str().unwrap_or(""))))).collect())
            .unwrap_or_default();
        // uscite in onda: all'avvio, e quando le cambia un'altra Regia (qui ferme da 1,5 s)
        let eng: Vec<Out> = v["outputs"].as_array().map(|o| o.iter().map(Out::from_json).collect()).unwrap_or_default();
        let theirs = v["outputs"].to_string();
        if !a.started {
            a.started = true;
            a.outs = if eng.is_empty() { vec![Out::new(1, "Proiettore 1", "*")] } else { eng };
            a.sel = a.outs.first().map(|o| o.id);
            a.last_sent = theirs;
            a.rev += 1;
        } else if !eng.is_empty() && a.drag.is_none() && !a.dirty && a.touched.elapsed() > Duration::from_millis(1500) && theirs != a.last_sent {
            let mine: Vec<Value> = a.outs.iter().map(|o| o.to_json(*a.point.get(&o.id).unwrap_or(&0), false)).collect();
            let same = eng.len() == a.outs.len() && eng.iter().zip(&a.outs).all(|(x, y)| x == y);
            if !same && serde_json::to_string(&mine).ok().as_deref() != Some(theirs.as_str()) {
                a.outs = eng;
                if a.sel.is_none_or(|id| a.out(id).is_none()) {
                    a.sel = a.outs.first().map(|o| o.id);
                }
                a.rev += 1;
            }
            a.last_sent = theirs;
        }
    });
}

/// anteprima arrivata: si ridisegna solo se e' quella della sorgente nell'editor
pub fn preview(key: String, w: usize, h: usize, rgba: Vec<u8>) {
    with(|a| {
        let mine = a.sel.and_then(|id| a.out(id)).is_some_and(|o| o.src == key);
        a.pv.insert(key, (w, h, rgba));
        if mine {
            a.pv_rev += 1;
        }
    })
}

/// motore scollegato: niente anteprime vecchie nell'editor delle uscite
pub fn blank() {
    with(|a| {
        a.pv.clear();
        a.pv_rev += 1;
    })
}

/// anteprima da chiedere: la sorgente dell'uscita nell'editor
pub fn preview_wants(want: &mut serde_json::Map<String, Value>) {
    let src = with(|a| a.sel.and_then(|id| a.out(id)).map(|o| o.src.clone()).unwrap_or_else(|| "pgm".into()));
    want.insert(src, json!([12, 640]));
}

/// ogni 33 ms: modello al motore se cambiato, editor ridisegnato se serve
pub fn tick(ui: &AppWindow) {
            APP.with(|a| {
                let mut a = a.borrow_mut();
                if a.dirty && a.started && a.sent_at.elapsed() >= Duration::from_millis(33) {
                    let m = a.model();
                    engine::send(m.clone());
                    a.last_sent = m["outputs"].to_string();
                    a.dirty = false;
                    a.sent_at = Instant::now();
                }
            });
            refresh_editor(&ui);
            draw_editor(&ui);
}

/// cambiata la vista: l'editor si ridisegna
pub fn view_changed(ui: &AppWindow) {
    with(|a| a.rev += 1);
    draw_editor(ui);
}

/// i modelli delle liste all'interfaccia (una volta, all'avvio)
pub fn attach(ui: &AppWindow) {
    ui.global::<OutUi>().set_outs(OUT_MODEL.with(|m| ModelRc::from(m.clone())));
    ui.global::<OutUi>().set_src_opts(SRC_OPTS.with(|m| ModelRc::from(m.clone())));
    ui.global::<OutUi>().set_mon_opts(MON_OPTS.with(|m| ModelRc::from(m.clone())));
}

/// elenco, editor e comandi: dallo stato all'interfaccia
pub fn refresh(ui: &AppWindow) {
    APP.with(|a| {
        let a = a.borrow();
        let srcs = a.src_list();
        let mons = a.mon_list();
        let rows: Vec<OutRow> = a
            .outs
            .iter()
            .map(|o| {
                let win = a.wins.get(&o.id);
                OutRow {
                    id: o.id as i32,
                    name: o.name.clone().into(),
                    src_index: srcs.iter().position(|s| s.0 == o.src).unwrap_or(0) as i32,
                    mon_index: mons.iter().position(|m| m.0 == o.mon).unwrap_or(0) as i32,
                    status: match win {
                        Some(w) => w.clone().into(),
                        None if o.mon.is_empty() => "nessun monitor".into(),
                        None => "chiusa".into(),
                    },
                    open: win.is_some(),
                    selected: a.sel == Some(o.id),
                }
            })
            .collect();
        // modelli fissi, cambiano solo le righe diverse: rifatti a ogni stato del motore (4 al secondo)
        // il pulsante Elimina perdeva il "Conferma?" prima del secondo tocco e i menu si chiudevano
        OUT_MODEL.with(|m| common::model_sync(m, rows));
        SRC_OPTS.with(|m| common::model_sync(m, srcs.into_iter().map(|s| SharedString::from(s.1)).collect()));
        MON_OPTS.with(|m| common::model_sync(m, mons.into_iter().map(|m| SharedString::from(m.1)).collect()));
    });
    refresh_editor(ui);
}

fn refresh_editor(ui: &AppWindow) {
    APP.with(|a| {
        let a = a.borrow();
        let Some(o) = a.sel.and_then(|id| a.out(id)) else {
            ui.global::<OutUi>().set_has_sel(false);
            return;
        };
        let (mw, mh) = a.mon_size(o);
        ui.global::<OutUi>().set_has_sel(true);
        ui.global::<OutUi>().set_ed_name(o.name.clone().into());
        ui.global::<OutUi>().set_aspect((mw / mh) as f32);
        ui.global::<OutUi>().set_mesh(o.map.mesh);
        ui.global::<OutUi>().set_mesh_n(o.map.n as i32);
        ui.global::<OutUi>().set_show_grid(o.map.show);
        ui.global::<OutUi>().set_cx(o.x as f32);
        ui.global::<OutUi>().set_cy(o.y as f32);
        ui.global::<OutUi>().set_cw(o.w as f32);
        ui.global::<OutUi>().set_ch(o.h as f32);
        ui.global::<OutUi>().set_fl(o.fl as f32);
        ui.global::<OutUi>().set_fr(o.fr as f32);
        ui.global::<OutUi>().set_ft(o.ft as f32);
        ui.global::<OutUi>().set_fb(o.fb as f32);
        ui.global::<OutUi>().set_bri(o.bri as f32);
        ui.global::<OutUi>().set_mirror(o.mirror);
        ui.global::<OutUi>().set_has_saved(o.saved.is_object());
        ui.global::<OutUi>().set_saved_when(if o.saved.is_object() { format!("salvato {}", o.saved["when"].as_str().unwrap_or("")).into() } else { "nessun mapping salvato".into() });
        let k = *a.point.get(&o.id).unwrap_or(&0);
        let hs = o.map.handles();
        let p = hs.get(k).copied().unwrap_or([0.0, 0.0]);
        ui.global::<OutUi>().set_point_info(
            format!(
                "{} · {} · punto {} di {}: {:.0}, {:.0} px su {:.0}×{:.0}",
                o.name,
                if o.map.mesh { format!("mesh {}×{}", o.map.n, o.map.n) } else { "corner pin".into() },
                k + 1,
                hs.len(),
                p[0] * mw,
                p[1] * mh,
                mw,
                mh
            )
            .into(),
        );
    });
}

/// ridisegna l'editor se e' cambiato il mapping, l'anteprima o la misura
fn draw_editor(ui: &AppWindow) {
    let scale = ui.window().scale_factor();
    let (w, h) = (((ui.global::<OutUi>().get_ed_width() * scale) as usize).clamp(16, 1600), ((ui.global::<OutUi>().get_ed_height() * scale) as usize).clamp(9, 1000));
    APP.with(|a| {
        let mut a = a.borrow_mut();
        let Some(o) = a.sel.and_then(|id| a.out(id)).cloned() else { return };
        let key = (a.rev ^ (a.pv_rev << 32), o.src.clone(), w, h);
        if a.drawn.as_ref() == Some(&key) {
            return;
        }
        a.drawn = Some(key);
        let mut px = vec![0u8; w * h * 4];
        let look = raster::Look { crop: [o.x / 100.0, o.y / 100.0, o.w / 100.0, o.h / 100.0], feather: [o.fl / 100.0, o.fr / 100.0, o.ft / 100.0, o.fb / 100.0], mirror: o.mirror, bri: o.bri };
        let src = a.pv.get(&o.src).map(|p| raster::Img { w: p.0, h: p.1, px: &p.2 });
        raster::warp(&mut px, w, h, src.as_ref(), &o.map, &look);
        raster::overlay(&mut px, w, h, &o.map, *a.point.get(&o.id).unwrap_or(&0));
        ui.global::<OutUi>().set_ed_img(common::img(px, w, h));
    });
}

/// comando sullo stato e poi ridisegno
fn act(w: &slint::Weak<AppWindow>, f: impl FnOnce(&mut App)) {
    APP.with(|a| f(&mut a.borrow_mut()));
    if let Some(ui) = w.upgrade() {
        refresh(&ui);
    }
}

/// Split su n uscite con sovrapposizione (split della Regia web): bordi sfumati nella parte comune,
/// monitor non principali in ordine
fn split(a: &mut App, n: usize, ov: f64) {
    let w = (100.0 + ov * (n as f64 - 1.0)) / n as f64;
    let fe = if ov > 0.0 { (ov / w * 100.0 * 100.0).round() / 100.0 } else { 0.0 };
    let ext: Vec<String> = a.mons.iter().filter(|m| !m.primary).map(|m| m.value.clone()).collect();
    let first = a.outs.iter().map(|o| o.id).max().unwrap_or(0) + 1;
    a.outs = (0..n)
        .map(|i| {
            let mut o = Out::new(first + i as i64, &format!("Proiettore {}", i + 1), ext.get(i).map(String::as_str).unwrap_or(""));
            o.x = ((i as f64 * (w - ov)) * 1000.0).round() / 1000.0;
            o.w = (w * 1000.0).round() / 1000.0;
            o.fl = if i > 0 { fe } else { 0.0 };
            o.fr = if i < n - 1 { fe } else { 0.0 };
            o
        })
        .collect();
    a.sel = a.outs.first().map(|o| o.id);
    a.changed();
}

/// cosa fanno i tasti delle uscite e dell'editor
pub fn wire(ui: &AppWindow) {
    let w = ui.as_weak();
    ui.global::<OutUi>().on_add_out({
        let w = w.clone();
        move || {
            act(&w, |a| {
                let id = a.outs.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                let n = a.outs.len() + 1;
                a.outs.push(Out::new(id, &format!("Uscita {n}"), ""));
                a.sel = Some(id);
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_del_out({
        let w = w.clone();
        move |id| {
            act(&w, |a| {
                a.outs.retain(|o| o.id != id as i64);
                if a.sel == Some(id as i64) {
                    a.sel = a.outs.first().map(|o| o.id);
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_select({
        let w = w.clone();
        move |id| {
            act(&w, |a| {
                a.sel = Some(id as i64);
                a.rev += 1;
            })
        }
    });
    ui.global::<OutUi>().on_rename(move |id, name| {
        // niente ridisegno dell'elenco: il campo si sta scrivendo
        APP.with(|a| {
            let mut a = a.borrow_mut();
            if let Some(o) = a.out_mut(id as i64) {
                o.name = name.chars().take(60).collect();
            }
            a.changed();
        });
    });
    ui.global::<OutUi>().on_set_src({
        let w = w.clone();
        move |id, i| {
            act(&w, |a| {
                let s = a.src_list().get(i.max(0) as usize).map(|s| s.0.clone());
                if let (Some(s), Some(o)) = (s, a.out_mut(id as i64)) {
                    o.src = s;
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_set_mon({
        let w = w.clone();
        move |id, i| {
            act(&w, |a| {
                let m = a.mon_list().get(i.max(0) as usize).map(|m| m.0.clone());
                if let (Some(m), Some(o)) = (m, a.out_mut(id as i64)) {
                    o.mon = m;
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_split({
        let w = w.clone();
        move |n, ov| {
            act(&w, |a| split(a, n.clamp(2, 4) as usize, (ov as f64).clamp(0.0, 40.0)));
            if let Some(ui) = w.upgrade() {
                common::info(&ui, format!("Split su {n} uscite{}: scegli i monitor nell'elenco.", if ov > 0.0 { format!(", {ov}% di sovrapposizione con bordi sfumati") } else { String::new() }));
            }
        }
    });
    ui.global::<OutUi>().on_identify({
        let w = w.clone();
        move || {
            act(&w, |a| {
                a.ident_until = Some(Instant::now() + Duration::from_secs(3));
                a.changed();
            });
            // dopo 3 s si rimanda senza la griglia
            let w2 = w.clone();
            common::timer_start("ident", slint::TimerMode::SingleShot, 3100, move || act(&w2, |a| a.changed()));
        }
    });
    ui.global::<OutUi>().on_ed_pointer({
        let w = w.clone();
        move |kind, x, y| {
            let (x, y) = (x as f64, y as f64);
            let (ew, eh) = w.upgrade().map(|u| (u.global::<OutUi>().get_ed_width() as f64, u.global::<OutUi>().get_ed_height() as f64)).unwrap_or((1.0, 1.0));
            act(&w, |a| {
                let Some(id) = a.sel else { return };
                match kind {
                    0 => {
                        let Some(o) = a.out(id) else { return };
                        let hs = o.map.handles();
                        // punto piu' vicino entro 18 px
                        let best = hs.iter().enumerate().map(|(k, p)| (k, ((p[0] - x) * ew).powi(2) + ((p[1] - y) * eh).powi(2))).min_by(|a, b| a.1.total_cmp(&b.1));
                        a.drag = match best {
                            Some((k, d)) if d < 18.0 * 18.0 => {
                                a.point.insert(id, k);
                                a.rev += 1;
                                Some(Drag::Point { k, ox: hs[k][0] - x, oy: hs[k][1] - y })
                            }
                            _ if !o.map.mesh => Some(Drag::All { x, y, c: o.map.corners }),
                            _ => None,
                        };
                    }
                    1 => {
                        let Some(d) = a.drag.clone() else { return };
                        if let Some(o) = a.cur() {
                            match d {
                                Drag::Point { k, ox, oy } => o.map.move_handle(k, x + ox, y + oy),
                                Drag::All { x: x0, y: y0, c } => o.map.corners = c.map(|p| [p[0] + x - x0, p[1] + y - y0]),
                            }
                        }
                        a.changed();
                    }
                    _ => a.drag = None,
                }
            });
        }
    });
    ui.global::<OutUi>().on_ed_key({
        let w = w.clone();
        move |k, shift| {
            act(&w, |a| {
                let Some(id) = a.sel else { return };
                let Some(o) = a.out(id).cloned() else { return };
                let n = o.map.handles().len();
                let sel = *a.point.get(&id).unwrap_or(&0);
                match k.as_str() {
                    "tab" => {
                        a.point.insert(id, if shift { (sel + n - 1) % n } else { (sel + 1) % n });
                        a.rev += 1;
                    }
                    "g" => {
                        if let Some(o) = a.cur() {
                            o.map.show = !o.map.show;
                        }
                        a.changed();
                    }
                    d => {
                        // frecce: 1 pixel del monitor dell'uscita, con Maiusc 10
                        let (mw, mh) = a.mon_size(&o);
                        let st = if shift { 10.0 } else { 1.0 };
                        let (dx, dy) = match d {
                            "left" => (-st, 0.0),
                            "right" => (st, 0.0),
                            "up" => (0.0, -st),
                            "down" => (0.0, st),
                            _ => return,
                        };
                        let p = o.map.handles()[sel.min(n - 1)];
                        if let Some(o) = a.cur() {
                            o.map.move_handle(sel, p[0] + dx / mw, p[1] + dy / mh);
                        }
                        a.changed();
                    }
                }
            });
        }
    });
    ui.global::<OutUi>().on_set_mesh({
        let w = w.clone();
        move |m| {
            act(&w, |a| {
                if let Some(id) = a.sel {
                    a.point.insert(id, 0);
                }
                if let Some(o) = a.cur() {
                    o.map.mesh = m;
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_set_n({
        let w = w.clone();
        move |n| {
            act(&w, |a| {
                if let Some(id) = a.sel {
                    a.point.insert(id, 0);
                }
                if let Some(o) = a.cur() {
                    o.map.set_n(n as usize);
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_toggle_show({
        let w = w.clone();
        move || {
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    o.map.show = !o.map.show;
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_reset_corners({
        let w = w.clone();
        move || {
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    o.map.reset_corners();
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_reset_mesh({
        let w = w.clone();
        move || {
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    o.map.reset_mesh();
                }
                a.changed();
            })
        }
    });
    // mapping memorizzato nell'uscita (resta nel set) e su file .json (formato della Regia v8)
    ui.global::<OutUi>().on_map_save({
        let w = w.clone();
        move || {
            let mut name = String::new();
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    let (d, mo, h, mi) = crate::set::now_local();
                    let mut v = o.snap();
                    v["when"] = json!(format!("{d:02}/{mo:02}, {h:02}:{mi:02}"));
                    o.saved = v;
                    name = o.name.clone();
                }
                a.changed();
            });
            if let Some(ui) = w.upgrade() {
                if !name.is_empty() {
                    common::info(&ui, format!("{name}: mapping salvato"));
                }
            }
        }
    });
    ui.global::<OutUi>().on_map_load({
        let w = w.clone();
        move || {
            let mut name = String::new();
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    if o.saved.is_object() {
                        let d = o.saved.clone();
                        o.apply_snap(&d);
                        name = o.name.clone();
                    }
                }
                a.changed();
            });
            if let Some(ui) = w.upgrade() {
                if !name.is_empty() {
                    common::info(&ui, format!("{name}: mapping salvato richiamato"));
                }
            }
        }
    });
    ui.global::<OutUi>().on_map_export({
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let Some((name, data)) = with(|a| a.sel.and_then(|id| a.out(id)).map(|o| (o.name.clone(), o.snap()))) else { return };
            let file = format!("mapping {}.json", name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_"));
            let Some(p) = rfd::FileDialog::new().set_title("Esporta il mapping").add_filter("Mapping Regia", &["json"]).set_file_name(file).save_file() else { return };
            let txt = serde_json::to_string_pretty(&json!({ "type": "regia-mapping", "v": 1, "name": name, "data": data })).unwrap_or_default();
            match std::fs::write(&p, txt) {
                Ok(_) => common::info(&ui, format!("Mapping salvato: {}", p.display())),
                Err(e) => common::err(&ui, format!("Mapping non salvato ({}): {e}", p.display())),
            }
        }
    });
    ui.global::<OutUi>().on_map_import({
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            if with(|a| a.sel.is_none()) {
                return;
            }
            let Some(p) = rfd::FileDialog::new().set_title("Importa un mapping sull'uscita").add_filter("Mapping Regia", &["json"]).pick_file() else { return };
            let j: Option<Value> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok());
            let d = j.map(|j| if j["type"].as_str() == Some("regia-mapping") { j["data"].clone() } else { j }).filter(|d| d["map"].is_object());
            let Some(d) = d else {
                common::err(&ui, "File di mapping non valido".into());
                return;
            };
            let mut name = String::new();
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    o.apply_snap(&d);
                    name = o.name.clone();
                }
                a.changed();
            });
            common::info(&ui, format!("Mapping importato su {name}"));
        }
    });
    ui.global::<OutUi>().on_rotate({
        let w = w.clone();
        move || {
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    o.map.rotate180();
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_toggle_mirror({
        let w = w.clone();
        move || {
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    o.mirror = !o.mirror;
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_num({
        let w = w.clone();
        move |k, v| {
            let v = v as f64;
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    match k.as_str() {
                        "x" => o.x = v.clamp(0.0, 100.0),
                        "y" => o.y = v.clamp(0.0, 100.0),
                        "w" => o.w = v.clamp(0.1, 100.0),
                        "h" => o.h = v.clamp(0.1, 100.0),
                        "fl" => o.fl = v.clamp(0.0, 50.0),
                        "fr" => o.fr = v.clamp(0.0, 50.0),
                        "ft" => o.ft = v.clamp(0.0, 50.0),
                        "fb" => o.fb = v.clamp(0.0, 50.0),
                        "bri" => o.bri = v.clamp(0.0, 1.5),
                        _ => {}
                    }
                }
                a.changed();
            })
        }
    });
}

#[cfg(test)]
mod snap_tests {
    use super::*;

    #[test]
    fn mapping_su_file_e_ritorno() {
        let mut a = Out::new(1, "Proiettore 1", "*");
        a.x = 10.0;
        a.fl = 5.0;
        a.mirror = true;
        a.map.mesh = true;
        a.map.n = 3;
        a.map.off = vec![[0.01, 0.0]; 9];
        let d = a.snap();
        assert_eq!(d["map"]["mode"], "mesh");
        assert_eq!(d["con"], 1);
        let mut b = Out::new(2, "Proiettore 2", "esterno");
        b.src = "A".into();
        b.apply_snap(&d);
        assert_eq!((b.id, b.name.as_str(), b.src.as_str(), b.mon.as_str()), (2, "Proiettore 2", "A", "esterno"));
        assert_eq!((b.x, b.fl, b.mirror), (10.0, 5.0, true));
        assert_eq!(b.map, a.map);
        // il mapping salvato e il contrasto passano per il motore e tornano uguali
        b.saved = json!({ "when": "09/12, 21:00" });
        assert_eq!(Out::from_json(&b.to_json(0, false)), b);
    }
}

/// uscite (id, nome): sorgenti della registrazione
pub fn names() -> Vec<(i64, String)> {
    with(|a| a.outs.iter().map(|o| (o.id, o.name.clone())).collect())
}
