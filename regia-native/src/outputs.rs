//! Uscite e mapping (come il pannello "Uscite e mapping" della Regia web): stato delle uscite,
//! uscite in onda dal motore, editor con l'anteprima deformata, cosa fanno i tasti. Il modello va al
//! motore con `regia.model` (solo le uscite: il motore le unisce al modello che ha).

use crate::forme::{self, Slice, r3};
use crate::{AppWindow, ElRow, Out as OutUi, OutRow, common, engine, raster};
use gaia_link::maschere::{self, Maschera, Nodo};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::default());
    static OUT_MODEL: Rc<VecModel<OutRow>> = Rc::new(VecModel::default());
    static SRC_OPTS: Rc<VecModel<SharedString>> = Rc::new(VecModel::default());
    static EL_MODEL: Rc<VecModel<ElRow>> = Rc::new(VecModel::default());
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
    mirror: bool,
    bri: f64,
    con: f64,
    mon: String,
    /// slice principale (nel JSON i suoi campi stanno nell'uscita, accesa = `mainOn`), slice in piu', maschere
    main: Slice,
    sl: Vec<Slice>,
    mk: Vec<Maschera>,
    /// contatore dei nomi interni di slice e maschere (`sid`)
    sid: i64,
    /// il mapping memorizzato con "Salva mapping" (`saved`, con `when`)
    saved: Value,
}

/// i campi del mapping di un'uscita (MKEYS della v56): Salva mapping, file .json del mapping
const MKEYS: [&str; 15] = ["map", "x", "y", "w", "h", "fl", "fr", "ft", "fb", "bri", "con", "mirror", "mainOn", "sl", "mk"];

impl Out {
    fn new(id: i64, name: &str, mon: &str) -> Self {
        Out { id, name: name.into(), src: "pgm".into(), mirror: false, bri: 1.0, con: 1.0, mon: mon.into(), main: Slice::new(String::new(), ""), sl: Vec::new(), mk: Vec::new(), sid: 0, saved: Value::Null }
    }

    fn from_json(v: &Value) -> Self {
        // mapping: corners/n/off in "map", modo e griglia accanto (come engModel) o dentro (come S.outputs)
        let mut j = v.clone();
        if j["map"].is_object() {
            for k in ["mode", "show"] {
                if j["map"][k].is_null() && !v[k].is_null() {
                    j["map"][k] = v[k].clone();
                }
            }
        }
        let mut main = Slice::from_json(&j, 0);
        (main.id, main.name, main.on) = (String::new(), String::new(), v["mainOn"].as_bool().unwrap_or(true));
        Out {
            id: v["id"].as_i64().unwrap_or(1),
            name: v["name"].as_str().unwrap_or("Uscita").into(),
            src: v["src"].as_str().unwrap_or("pgm").into(),
            mirror: v["mirror"].as_bool().unwrap_or(false),
            bri: v["bri"].as_f64().unwrap_or(1.0),
            con: v["con"].as_f64().unwrap_or(1.0),
            mon: v["mon"].as_str().or(v["emon"].as_str()).unwrap_or("*").into(),
            main,
            sl: v["sl"].as_array().into_iter().flatten().filter(|x| x.is_object()).enumerate().map(|(k, x)| Slice::from_json(x, k)).collect(),
            mk: maschere::da_json(&v["mk"]),
            sid: v["sid"].as_i64().unwrap_or(0),
            saved: if v["saved"].is_object() { v["saved"].clone() } else { Value::Null },
        }
    }

    /// mapSnap della Regia web: il mapping (con modo e griglia dentro `map`), area, bordi, luce,
    /// specchio, slice e maschere
    fn snap(&self) -> Value {
        let j = self.to_json(None, false);
        let mut d = json!({});
        for k in MKEYS {
            d[k] = if k == "map" { self.main.map.to_json() } else { j[k].clone() };
        }
        d
    }

    /// mapApply: i campi del mapping presi da d, il resto (nome, sorgente, monitor) resta
    fn apply_snap(&mut self, d: &Value) {
        let mut j = self.to_json(None, false);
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

    /// formato di engModel: map {corners, n, off}, modo, griglia e punto scelto accanto.
    /// `sel` = elemento nell'editor e punto scelto
    fn to_json(&self, sel: Option<(El, usize)>, ident: bool) -> Value {
        let m = self.main.map.to_json();
        let mut j = self.main.to_json();
        for (k, v) in [
            ("id", json!(self.id)),
            ("name", json!(self.name)),
            ("src", json!(self.src)),
            ("mirror", json!(self.mirror)),
            ("bri", json!(r3(self.bri))),
            ("con", json!(r3(self.con))),
            ("mon", json!(self.mon)),
            ("map", json!({ "corners": m["corners"], "n": m["n"], "off": m["off"] })),
            ("mode", m["mode"].clone()),
            ("show", json!(ident || self.main.map.show)),
            ("mainOn", json!(self.main.on)),
            ("sl", json!(self.sl.iter().map(Slice::to_json).collect::<Vec<_>>())),
            ("mk", maschere::in_json(&self.mk)),
            ("sid", json!(self.sid)),
        ] {
            j[k] = v;
        }
        j.as_object_mut().unwrap().remove("on");
        let (el, p) = sel.unwrap_or((El::MAIN, 0));
        j["sel"] = json!(p);
        j["el"] = json!([if el.mk { "m" } else { "s" }, el.i]);
        if !self.saved.is_null() {
            j["saved"] = self.saved.clone();
        }
        j
    }

    /// nome interno nuovo per una slice (`s`) o una maschera (`m`), come newId della Regia web
    fn nuovo_id(&mut self, c: char) -> String {
        loop {
            self.sid += 1;
            let id = format!("{}.{c}{}", self.id, self.sid);
            if !self.sl.iter().map(|s| &s.id).chain(self.mk.iter().map(|m| &m.id)).any(|x| *x == id) {
                return id;
            }
        }
    }

    fn slice(&self, el: El) -> Option<&Slice> {
        if el.mk { None } else if el.i < 0 { Some(&self.main) } else { self.sl.get(el.i as usize) }
    }
    fn slice_mut(&mut self, el: El) -> Option<&mut Slice> {
        if el.mk { None } else if el.i < 0 { Some(&mut self.main) } else { self.sl.get_mut(el.i as usize) }
    }
    fn maschera(&self, el: El) -> Option<&Maschera> {
        if el.mk { self.mk.get(el.i.max(0) as usize) } else { None }
    }

    /// la forma sotto il puntatore: maschere, slice accese, principale (hitEl)
    fn sotto(&self, x: f64, y: f64) -> Option<El> {
        let m = self.mk.iter().rposition(|m| m.dentro(x, y)).map(|i| El { mk: true, i: i as i64 });
        m.or_else(|| self.sl.iter().rposition(|s| s.on && forme::dentro(&s.contorno(), x, y)).map(|i| El { mk: false, i: i as i64 }))
            .or_else(|| forme::dentro(&self.main.contorno(), x, y).then_some(El::MAIN))
    }

    /// punti da regolare dell'elemento: per le maschere vertice, maniglia d'ingresso e d'uscita
    fn punti(&self, el: El) -> Vec<[f64; 2]> {
        match self.maschera(el) {
            Some(m) => m.nodi.iter().flat_map(|n| [n.p, n.i, n.o]).collect(),
            None => self.slice(el).map(|s| s.map.handles()).unwrap_or_default(),
        }
    }

    fn muovi_punto(&mut self, el: El, k: usize, x: f64, y: f64) {
        if let Some(s) = self.slice_mut(el) {
            s.map.move_handle(k, x, y);
        } else if let Some(n) = self.mk.get_mut(el.i.max(0) as usize).and_then(|m| m.nodi.get_mut(k / 3)) {
            match k % 3 {
                0 => {
                    let (dx, dy) = (x - n.p[0], y - n.p[1]);
                    n.muovi(|q| [q[0] + dx, q[1] + dy]);
                }
                1 => n.i = [x, y],
                _ => n.o = [x, y],
            }
        }
    }
}

/// elemento dell'uscita nell'editor: slice (-1 = principale) o maschera
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct El {
    mk: bool,
    i: i64,
}

impl El {
    const MAIN: El = El { mk: false, i: -1 };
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
    point: HashMap<(i64, El), usize>,
    /// elemento scelto per ogni uscita, e maschere prese insieme (due o piu')
    el: HashMap<i64, El>,
    gruppo: HashMap<i64, BTreeSet<usize>>,
    /// maschera dell'anteprima, rifatta solo quando cambia
    mkc: Option<(Vec<Maschera>, usize, usize, Option<Vec<u8>>)>,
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
    /// maschere (una o il gruppo) com'erano alla partenza, e cosa si fa
    Mk { orig: Vec<(usize, Vec<Nodo>)>, x: f64, y: f64, fa: Fa },
}

#[derive(Clone, Copy)]
enum Fa {
    Sposta,
    /// angolo fermo e angolo preso
    Scala { ax: f64, ay: f64, cx: f64, cy: f64 },
    /// centro
    Ruota { cx: f64, cy: f64 },
}

impl Default for App {
    fn default() -> Self {
        let now = Instant::now();
        App {
            outs: Vec::new(),
            sel: None,
            point: HashMap::new(),
            el: HashMap::new(),
            gruppo: HashMap::new(),
            mkc: None,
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
    /// elemento nell'editor dell'uscita (se non c'e' piu': la slice principale)
    fn el(&self, o: &Out) -> El {
        let e = *self.el.get(&o.id).unwrap_or(&El::MAIN);
        if (e.mk && o.maschera(e).is_some()) || o.slice(e).is_some() { e } else { El::MAIN }
    }
    fn punto(&self, o: &Out) -> usize {
        let e = self.el(o);
        let n = if e.mk { o.maschera(e).map_or(0, |m| m.nodi.len() * 3) } else { usize::MAX };
        self.point.get(&(o.id, e)).copied().filter(|k| *k < n).unwrap_or(0)
    }
    fn json_di(&self, o: &Out, ident: bool) -> Value {
        o.to_json(Some((self.el(o), self.punto(o))), ident)
    }
    /// maschere prese insieme: due o piu', altrimenti nessuna
    fn gruppo(&self, o: &Out) -> Option<Vec<usize>> {
        if !self.el(o).mk {
            return None;
        }
        let v: Vec<usize> = self.gruppo.get(&o.id)?.iter().copied().filter(|i| *i < o.mk.len()).collect();
        (v.len() >= 2).then_some(v)
    }
    /// sceglie un elemento; `insieme` (Maiusc o Ctrl) su una maschera l'aggiunge o la toglie dal gruppo
    fn scegli(&mut self, id: i64, e: El, insieme: bool) {
        let prima = self.out(id).map(|o| self.el(o)).unwrap_or(El::MAIN);
        self.rev += 1;
        self.dirty = true; // il motore segna i punti dell'elemento scelto
        self.touched = Instant::now();
        if !insieme || !e.mk {
            self.gruppo.remove(&id);
            self.el.insert(id, e);
            return;
        }
        let g = self.gruppo.entry(id).or_default();
        if g.len() < 2 {
            g.clear();
            if prima.mk {
                g.insert(prima.i as usize);
            }
        }
        let i = e.i as usize;
        if g.contains(&i) && g.len() > 1 {
            g.remove(&i);
            if prima.i == e.i {
                let altra = *g.first().unwrap() as i64;
                self.el.insert(id, El { mk: true, i: altra });
            }
        } else {
            g.insert(i);
            self.el.insert(id, e);
        }
    }
    /// l'elenco delle maschere e' cambiato: niente gruppo e punti vecchi
    fn elenco_nuovo(&mut self, id: i64, e: El) {
        self.gruppo.remove(&id);
        self.point.retain(|k, _| k.0 != id);
        self.el.insert(id, e);
        self.changed();
    }
    /// qualcosa e' cambiato qui: si manda al motore e si ridisegna
    fn changed(&mut self) {
        self.dirty = true;
        self.touched = Instant::now();
        self.rev += 1;
    }
    fn model(&self) -> Value {
        let ident = self.ident_until.is_some_and(|t| Instant::now() < t);
        json!({ "cmd": "regia.model", "outputs": self.outs.iter().map(|o| self.json_di(o, ident)).collect::<Vec<_>>() })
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
            let mine: Vec<Value> = a.outs.iter().map(|o| a.json_di(o, false)).collect();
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

/// i modelli delle liste all'interfaccia (una volta, all'avvio)
pub fn attach(ui: &AppWindow) {
    ui.global::<OutUi>().set_outs(OUT_MODEL.with(|m| ModelRc::from(m.clone())));
    ui.global::<OutUi>().set_src_opts(SRC_OPTS.with(|m| ModelRc::from(m.clone())));
    ui.global::<OutUi>().set_els(EL_MODEL.with(|m| ModelRc::from(m.clone())));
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
        let g = ui.global::<OutUi>();
        let e = a.el(o);
        let gr = a.gruppo(o);
        let riga = |e2: El, name: &str, on: bool, inv: bool| ElRow { mk: e2.mk, i: e2.i as i32, name: name.into(), on, inv, selected: e2 == e || (e2.mk && gr.as_ref().is_some_and(|g| g.contains(&(e2.i as usize)))) };
        let mut righe = vec![riga(El::MAIN, "Slice principale", o.main.on, false)];
        righe.extend(o.sl.iter().enumerate().map(|(i, s)| riga(El { mk: false, i: i as i64 }, &s.name, s.on, false)));
        righe.extend(o.mk.iter().enumerate().map(|(i, m)| riga(El { mk: true, i: i as i64 }, &m.name, m.on, m.inv)));
        EL_MODEL.with(|m| common::model_sync(m, righe));
        g.set_el_kind(if gr.is_some() { 3 } else if e.mk { 2 } else if e.i >= 0 { 1 } else { 0 });
        g.set_el_id(format!("{}/{}/{}", o.id, e.mk, e.i).into());
        g.set_group_n(gr.as_ref().map_or(0, |g| g.len() as i32));
        g.set_masks(o.mk.len() as i32);
        g.set_show_grid(o.main.map.show);
        g.set_bri(o.bri as f32);
        g.set_con(o.con as f32);
        g.set_mirror(o.mirror);
        if let Some(s) = o.slice(e) {
            g.set_el_name(s.name.clone().into());
            g.set_mesh(s.map.mesh);
            g.set_mesh_n(s.map.n as i32);
            g.set_cx(s.x as f32);
            g.set_cy(s.y as f32);
            g.set_cw(s.w as f32);
            g.set_ch(s.h as f32);
            g.set_fl(s.fl as f32);
            g.set_fr(s.fr as f32);
            g.set_ft(s.ft as f32);
            g.set_fb(s.fb as f32);
        }
        if let Some(m) = o.maschera(e) {
            g.set_el_name(m.name.clone().into());
            g.set_mask_fe(match &gr {
                Some(l) => l.iter().map(|i| o.mk[*i].fe).sum::<f64>() / l.len() as f64,
                None => m.fe,
            } as f32);
        }
        ui.global::<OutUi>().set_has_saved(o.saved.is_object());
        ui.global::<OutUi>().set_saved_when(if o.saved.is_object() { format!("salvato {}", o.saved["when"].as_str().unwrap_or("")).into() } else { "nessun mapping salvato".into() });
        let k = a.punto(o);
        let px = |p: [f64; 2]| format!("{:.0}, {:.0} px su {mw:.0}×{mh:.0}", p[0] * mw, p[1] * mh);
        g.set_point_info(match (&gr, o.maschera(e), o.slice(e)) {
            (Some(l), ..) => format!("{} · {} maschere insieme · dentro sposta, angoli scalano (Maiusc in proporzione), tondo ruota (Maiusc a scatti)", o.name, l.len()),
            (_, Some(m), _) => format!("{} · {}{} · vertice {} di {}: {}", o.name, m.name, if m.inv { " (inversa)" } else { "" }, k / 3 + 1, m.nodi.len(), px(o.punti(e)[k])),
            (_, _, Some(s)) => {
                let hs = s.map.handles();
                let k = k.min(hs.len() - 1);
                let come = if s.map.mesh { format!("mesh {}×{}", s.map.n, s.map.n) } else { "corner pin".into() };
                format!("{} · {}{come} · punto {} di {}: {}", o.name, if e.i >= 0 { format!("{} · ", s.name) } else { String::new() }, k + 1, hs.len(), px(hs[k]))
            }
            _ => String::new(),
        }.into());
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
        raster::nero(&mut px);
        let src = a.pv.get(&o.src).map(|p| raster::Img { w: p.0, h: p.1, px: &p.2 });
        for s in std::iter::once(&o.main).chain(&o.sl).filter(|s| s.on) {
            let look = raster::Look {
                crop: [s.x / 100.0, s.y / 100.0, s.w / 100.0, s.h / 100.0],
                feather: [s.fl / 100.0, s.fr / 100.0, s.ft / 100.0, s.fb / 100.0],
                mirror: o.mirror,
                bri: o.bri,
                con: o.con,
            };
            raster::warp(&mut px, w, h, src.as_ref(), &s.map, &look);
        }
        if a.mkc.as_ref().is_none_or(|c| (c.1, c.2) != (w, h) || c.0 != o.mk) {
            a.mkc = Some((o.mk.clone(), w, h, maschere::disegna(&o.mk, w, h)));
        }
        if let Some((_, _, _, Some(m))) = &a.mkc {
            raster::maschera(&mut px, m);
        }
        // forme non scelte tratteggiate, poi quella nell'editor coi suoi punti
        let e = a.el(&o);
        let tinta = |on: bool, c: [u8; 3]| if on { (c, 0.6) } else { (raster::GRIGIO, 0.4) };
        for (i, s) in std::iter::once(&o.main).chain(&o.sl).enumerate().filter(|(i, _)| e.mk || *i as i64 - 1 != e.i) {
            let (c, al) = tinta(s.on, raster::ORANGE);
            if i > 0 || !o.sl.is_empty() || e.mk {
                raster::contorno(&mut px, w, h, &s.contorno(), c, al, true, false);
            }
        }
        for (_, m) in o.mk.iter().enumerate().filter(|(i, _)| !e.mk || *i as i64 != e.i) {
            let (c, al) = tinta(m.on, raster::AZZURRO);
            raster::contorno(&mut px, w, h, &m.contorno(24), c, al, true, false);
        }
        if let Some(l) = a.gruppo(&o) {
            let b = forme::riquadro(l.iter().map(|i| &o.mk[*i]));
            raster::gruppo(&mut px, w, h, &l.iter().map(|i| &o.mk[*i]).collect::<Vec<_>>(), b, &forme::maniglie(b));
        } else if let Some(m) = o.maschera(e) {
            raster::maschera_scelta(&mut px, w, h, m, a.punto(&o));
        } else if let Some(s) = o.slice(e) {
            raster::overlay(&mut px, w, h, &s.map, a.punto(&o));
        }
        ui.global::<OutUi>().set_ed_img(common::img(px, w, h));
    });
}

impl App {
    fn cur_slice(&mut self) -> Option<&mut Slice> {
        let e = self.sel.and_then(|id| self.out(id)).map(|o| self.el(o))?;
        self.cur()?.slice_mut(e)
    }
    fn punto_zero(&mut self) {
        if let Some(o) = self.sel.and_then(|id| self.out(id)) {
            let k = (o.id, self.el(o));
            self.point.insert(k, 0);
        }
    }
    /// maschere su cui agiscono i comandi: il gruppo, o quella scelta
    fn scelte(&self) -> Vec<usize> {
        let Some(o) = self.sel.and_then(|id| self.out(id)) else { return Vec::new() };
        let e = self.el(o);
        self.gruppo(o).unwrap_or_else(|| if e.mk { vec![e.i as usize] } else { Vec::new() })
    }

    /// pressione nell'editor: un punto, la forma scelta, oppure sceglie quella sotto
    fn premi(&mut self, x: f64, y: f64, (ew, eh): (f64, f64), insieme: bool) {
        self.drag = None;
        let Some(o) = self.sel.and_then(|id| self.out(id)).cloned() else { return };
        let (id, e) = (o.id, self.el(&o));
        let sotto = o.sotto(x, y);
        if let (true, Some(s)) = (insieme, sotto.filter(|s| s.mk)) {
            self.scegli(id, s, true);
            return;
        }
        let dist = |p: [f64; 2]| ((p[0] - x) * ew).powi(2) + ((p[1] - y) * eh).powi(2);
        let orig = |l: &[usize]| l.iter().map(|i| (*i, o.mk[*i].nodi.clone())).collect::<Vec<_>>();
        if let Some(l) = self.gruppo(&o) {
            let b = forme::riquadro(l.iter().map(|i| &o.mk[*i]));
            let m = forme::maniglie(b);
            let fa = match (0..5).rev().find(|k| dist(m[*k]) < 14.0 * 14.0) {
                Some(4) => Some(Fa::Ruota { cx: (b[0] + b[2]) / 2.0, cy: (b[1] + b[3]) / 2.0 }),
                Some(k) => Some(Fa::Scala { ax: m[(k + 2) % 4][0], ay: m[(k + 2) % 4][1], cx: m[k][0], cy: m[k][1] }),
                None => l.iter().any(|i| o.mk[*i].dentro(x, y)).then_some(Fa::Sposta),
            };
            match (fa, sotto) {
                (Some(fa), _) => self.drag = Some(Drag::Mk { orig: orig(&l), x, y, fa }),
                (_, Some(s)) => self.scegli(id, s, false),
                _ => self.scegli(id, e, false),
            }
            return;
        }
        // punto piu' vicino entro 18 px; le maniglie chiuse sul vertice non contano, le altre cedono al vertice
        let ps = o.punti(e);
        let best = ps
            .iter()
            .enumerate()
            .filter(|(k, p)| !e.mk || k % 3 == 0 || **p != ps[k / 3 * 3])
            .map(|(k, p)| (k, dist(*p) + if e.mk && k % 3 > 0 { 4.0 } else { 0.0 }))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((k, _)) = best.filter(|b| b.1 < 18.0 * 18.0) {
            self.point.insert((id, e), k);
            self.changed();
            self.drag = Some(Drag::Point { k, ox: ps[k][0] - x, oy: ps[k][1] - y });
        } else if o.maschera(e).is_some_and(|m| m.dentro(x, y)) {
            self.drag = Some(Drag::Mk { orig: orig(&[e.i as usize]), x, y, fa: Fa::Sposta });
        } else if let Some(s) = sotto.filter(|s| *s != e) {
            self.scegli(id, s, false);
        } else if let Some(s) = o.slice(e).filter(|s| !s.map.mesh) {
            self.drag = Some(Drag::All { x, y, c: s.map.corners });
        }
    }

    fn trascina(&mut self, x: f64, y: f64, (ew, eh): (f64, f64), shift: bool) {
        let Some(d) = self.drag.clone() else { return };
        let Some(e) = self.sel.and_then(|id| self.out(id)).map(|o| self.el(o)) else { return };
        let Some(o) = self.cur() else { return };
        match d {
            Drag::Point { k, ox, oy } => o.muovi_punto(e, k, x + ox, y + oy),
            Drag::All { x: x0, y: y0, c } => {
                if let Some(s) = o.slice_mut(e) {
                    s.map.corners = c.map(|p| [p[0] + x - x0, p[1] + y - y0]);
                }
            }
            Drag::Mk { orig, x: x0, y: y0, fa } => {
                let f: Box<dyn Fn([f64; 2]) -> [f64; 2]> = match fa {
                    Fa::Sposta => Box::new(move |q| [q[0] + x - x0, q[1] + y - y0]),
                    Fa::Scala { ax, ay, cx, cy } => {
                        // non si schiaccia mai a zero: non tornerebbe piu'
                        let q = |v: f64, c: f64, a: f64| { let k = (v - a) / if (c - a).abs() < 1e-6 { 1e-6 } else { c - a }; if k.abs() < 0.02 { 0.02f64.copysign(k) } else { k } };
                        let (mut sx, mut sy) = (q(x, cx, ax), q(y, cy, ay));
                        if shift {
                            let k = sx.abs().max(sy.abs());
                            (sx, sy) = (k.copysign(sx), k.copysign(sy));
                        }
                        Box::new(move |q| [ax + (q[0] - ax) * sx, ay + (q[1] - ay) * sy])
                    }
                    Fa::Ruota { cx, cy } => {
                        let ang = |x: f64, y: f64| ((y - cy) * eh).atan2((x - cx) * ew);
                        let mut a = ang(x, y) - ang(x0, y0);
                        if shift {
                            let p = std::f64::consts::PI / 12.0;
                            a = (a / p).round() * p;
                        }
                        let (s, c) = a.sin_cos();
                        Box::new(move |q| {
                            let (u, v) = ((q[0] - cx) * ew, (q[1] - cy) * eh);
                            [cx + (u * c - v * s) / ew, cy + (u * s + v * c) / eh]
                        })
                    }
                };
                for (i, n) in orig {
                    if let Some(m) = o.mk.get_mut(i) {
                        m.nodi = n;
                        m.nodi.iter_mut().for_each(|n| n.muovi(&f));
                    }
                }
            }
        }
        self.changed();
    }

    /// comandi su slice e maschere (mapAct, grpAct). false = la maschera ha gia' solo 3 vertici
    fn forma(&mut self, op: &str) -> bool {
        let Some(id) = self.sel else { return true };
        let Some(o) = self.out(id) else { return true };
        let (e, sel, scelte) = (self.el(o), self.punto(o), self.scelte());
        let o = self.cur().unwrap();
        let sposta = |m: &mut Maschera| m.nodi.iter_mut().for_each(|n| n.muovi(|q| [q[0] + 0.02, q[1] + 0.02]));
        match op {
            "slice" => {
                let s = Slice::new(o.nuovo_id('s'), &format!("Slice {}", o.sl.len() + 2));
                o.sl.push(s);
                let i = o.sl.len() as i64 - 1;
                self.elenco_nuovo(id, El { mk: false, i });
            }
            "ovale" | "rettangolo" => {
                let nodi = if op == "ovale" { maschere::ovale(0.5, 0.5, 0.2, 0.28) } else { maschere::rettangolo(0.3, 0.3, 0.7, 0.7) };
                let m = Maschera { id: o.nuovo_id('m'), name: format!("Maschera {}", o.mk.len() + 1), on: true, inv: true, fe: 0.0, nodi };
                o.mk.push(m);
                let i = o.mk.len() as i64 - 1;
                self.elenco_nuovo(id, El { mk: true, i });
            }
            "tutte" => {
                let n = o.mk.len();
                if n >= 2 {
                    self.elenco_nuovo(id, El { mk: true, i: 0 });
                    self.gruppo.insert(id, (0..n).collect());
                }
            }
            "nessuna" => {
                self.gruppo.remove(&id);
                self.changed();
            }
            "dup" if !e.mk => {
                if let Some(mut s) = o.slice(e).cloned() {
                    s.id = o.nuovo_id('s');
                    s.name = if e.i < 0 { format!("Slice {}", o.sl.len() + 2) } else { format!("{} copia", s.name) };
                    s.on = true;
                    s.map.show = false;
                    s.map.corners.iter_mut().for_each(|c| *c = [c[0] + 0.02, c[1] + 0.02]);
                    let i = (e.i + 1) as usize;
                    o.sl.insert(i, s);
                    self.elenco_nuovo(id, El { mk: false, i: i as i64 });
                }
            }
            "dup" => {
                let copie: Vec<Maschera> = scelte
                    .iter()
                    .map(|i| {
                        let mut m = o.mk[*i].clone();
                        m.id = o.nuovo_id('m');
                        m.name = format!("{} copia", m.name);
                        sposta(&mut m);
                        m
                    })
                    .collect();
                let (dove, n) = (if copie.len() == 1 { e.i as usize + 1 } else { o.mk.len() }, copie.len());
                o.mk.splice(dove..dove, copie);
                self.elenco_nuovo(id, El { mk: true, i: dove as i64 });
                if n > 1 {
                    self.gruppo.insert(id, (dove..dove + n).collect());
                }
            }
            "elimina" => {
                scelte.iter().rev().for_each(|i| drop(o.mk.remove(*i)));
                self.elenco_nuovo(id, El::MAIN);
            }
            "on" | "off" | "inv" | "norm" => {
                for i in scelte {
                    match op {
                        "on" | "off" => o.mk[i].on = op == "on",
                        _ => o.mk[i].inv = op == "inv",
                    }
                }
                self.changed();
            }
            "fliph" | "flipv" | "center" if !scelte.is_empty() => {
                let b = forme::riquadro(scelte.iter().map(|i| &o.mk[*i]));
                let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
                for i in scelte {
                    let n = &mut o.mk[i].nodi;
                    match op {
                        "fliph" => forme::specchia(n, |q| [2.0 * cx - q[0], q[1]]),
                        "flipv" => forme::specchia(n, |q| [q[0], 2.0 * cy - q[1]]),
                        _ => n.iter_mut().for_each(|n| n.muovi(|q| [q[0] + 0.5 - cx, q[1] + 0.5 - cy])),
                    }
                }
                self.changed();
            }
            // vertici della maschera scelta
            _ if e.mk => {
                let Some(j) = forme::vertice(&mut o.mk[e.i as usize].nodi, sel / 3, op) else { return false };
                self.point.insert((id, e), 3 * j);
                self.changed();
            }
            _ => {}
        }
        true
    }

    /// screen di Resolume: il primo sull'uscita nell'editor, gli altri su uscite nuove (chiuse)
    fn da_resolume(&mut self, schermi: Vec<forme::Schermo>) -> String {
        let Some(id0) = self.sel else { return String::new() };
        let (mut ns, mut nm, mut nu) = (0, 0, 0);
        for (k, s) in schermi.into_iter().enumerate() {
            if s.slice.is_empty() && s.mk.is_empty() {
                continue;
            }
            let id = if k == 0 { id0 } else { self.outs.iter().map(|o| o.id).max().unwrap_or(0) + 1 };
            if k > 0 {
                self.outs.push(Out::new(id, &s.name, ""));
            }
            let Some(o) = self.out_mut(id) else { continue };
            (ns, nm, nu) = (ns + s.slice.len(), nm + s.mk.len(), nu + 1);
            let (mut sl, show) = (s.slice, o.main.map.show);
            (o.sl, o.mk) = (Vec::new(), Vec::new());
            o.main = if sl.is_empty() { Slice::new(String::new(), "") } else { sl.remove(sl.iter().position(|s| s.on).unwrap_or(0)) };
            (o.main.id, o.main.name, o.main.map.show) = (String::new(), String::new(), show);
            for mut x in sl {
                x.id = o.nuovo_id('s');
                o.sl.push(x);
            }
            for mut x in s.mk {
                x.id = o.nuovo_id('m');
                o.mk.push(x);
            }
            self.elenco_nuovo(id, El::MAIN);
        }
        if nu == 0 {
            return "Resolume: nel file non ci sono slice né maschere".into();
        }
        format!("Resolume: {ns} slice e {nm} maschere importate{}", if nu > 1 { format!(" su {nu} uscite (quelle nuove sono chiuse: scegli il monitor)") } else { String::new() })
    }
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
            o.main.x = r3(i as f64 * (w - ov));
            o.main.w = r3(w);
            o.main.fl = if i > 0 { fe } else { 0.0 };
            o.main.fr = if i < n - 1 { fe } else { 0.0 };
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
        move |kind, x, y, shift, ctrl| {
            let ed = w.upgrade().map(|u| (u.global::<OutUi>().get_ed_width() as f64, u.global::<OutUi>().get_ed_height() as f64)).unwrap_or((1.0, 1.0));
            act(&w, |a| match kind {
                0 => a.premi(x as f64, y as f64, ed, shift || ctrl),
                1 => a.trascina(x as f64, y as f64, ed, shift),
                _ => a.drag = None,
            });
        }
    });
    ui.global::<OutUi>().on_ed_key({
        let w = w.clone();
        move |k, shift| {
            act(&w, |a| {
                let Some(id) = a.sel else { return };
                let Some(o) = a.out(id).cloned() else { return };
                let (e, sel) = (a.el(&o), a.punto(&o));
                match k.as_str() {
                    "tab" => {
                        // le maschere vanno di vertice in vertice
                        let q = if e.mk { 3 } else { 1 };
                        let n = o.punti(e).len() / q;
                        let j = sel / q;
                        a.point.insert((id, e), q * if shift { (j + n - 1) % n } else { (j + 1) % n });
                        a.changed();
                    }
                    "g" => {
                        if let Some(o) = a.cur() {
                            o.main.map.show = !o.main.map.show;
                        }
                        a.changed();
                    }
                    d => {
                        // frecce: 1 pixel del monitor dell'uscita, con Maiusc 10
                        let (mw, mh) = a.mon_size(&o);
                        let st = if shift { 10.0 } else { 1.0 };
                        let (dx, dy) = match d {
                            "left" => (-st / mw, 0.0),
                            "right" => (st / mw, 0.0),
                            "up" => (0.0, -st / mh),
                            "down" => (0.0, st / mh),
                            _ => return,
                        };
                        let gr = a.gruppo(&o);
                        let ps = o.punti(e);
                        if let (Some(o), Some(p)) = (a.cur(), ps.get(sel.min(ps.len().max(1) - 1))) {
                            match gr {
                                Some(l) => l.iter().for_each(|i| o.mk[*i].nodi.iter_mut().for_each(|n| n.muovi(|q| [q[0] + dx, q[1] + dy]))),
                                None => o.muovi_punto(e, sel.min(ps.len() - 1), p[0] + dx, p[1] + dy),
                            }
                        }
                        a.changed();
                    }
                }
            });
        }
    });
    // slice e maschere: elenco e comandi
    let el = |mk: bool, i: i32| El { mk, i: i as i64 };
    ui.global::<OutUi>().on_el_select({
        let w = w.clone();
        move |mk, i, insieme| {
            act(&w, |a| {
                if let Some(id) = a.sel {
                    a.scegli(id, el(mk, i), insieme);
                }
            })
        }
    });
    ui.global::<OutUi>().on_el_on({
        let w = w.clone();
        move |mk, i| {
            act(&w, |a| {
                if let Some(o) = a.cur() {
                    if let Some(s) = o.slice_mut(el(mk, i)) {
                        s.on = !s.on;
                    } else if let Some(m) = o.mk.get_mut(i as usize) {
                        m.on = !m.on;
                    }
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_el_inv({
        let w = w.clone();
        move |i| {
            act(&w, |a| {
                if let Some(m) = a.cur().and_then(|o| o.mk.get_mut(i as usize)) {
                    m.inv = !m.inv;
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_el_del({
        let w = w.clone();
        move |mk, i| {
            act(&w, |a| {
                let Some(o) = a.cur() else { return };
                let (id, i) = (o.id, i as usize);
                if mk && i < o.mk.len() {
                    o.mk.remove(i);
                } else if !mk && i < o.sl.len() {
                    o.sl.remove(i);
                }
                a.elenco_nuovo(id, El::MAIN);
            })
        }
    });
    ui.global::<OutUi>().on_el_rename(move |t| {
        // niente ridisegno dei comandi: il campo si sta scrivendo
        with(|a| {
            let Some(o) = a.sel.and_then(|id| a.out(id)) else { return };
            let e = a.el(o);
            let t: String = t.chars().take(60).collect();
            if let Some(o) = a.cur() {
                if e.mk {
                    o.mk[e.i as usize].name = t;
                } else if let Some(s) = o.slice_mut(e).filter(|_| e.i >= 0) {
                    s.name = t;
                }
            }
            a.changed();
        });
    });
    ui.global::<OutUi>().on_el_op({
        let w = w.clone();
        move |op| {
            let mut poche = false;
            act(&w, |a| poche = !a.forma(&op));
            if let (true, Some(ui)) = (poche, w.upgrade()) {
                common::info(&ui, "Una maschera ha almeno 3 vertici".into());
            }
        }
    });
    ui.global::<OutUi>().on_reset_all({
        let w = w.clone();
        move || {
            act(&w, |a| {
                let Some(o) = a.cur() else { return };
                let id = o.id;
                let show = o.main.map.show;
                *o = Out { name: o.name.clone(), src: o.src.clone(), sid: o.sid, saved: o.saved.clone(), ..Out::new(id, "", &o.mon) };
                o.main.map.show = show;
                a.elenco_nuovo(id, El::MAIN);
            })
        }
    });
    ui.global::<OutUi>().on_res_import({
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            if with(|a| a.sel.is_none()) {
                return;
            }
            let Some(p) = rfd::FileDialog::new().set_title("Importa l'Advanced Output di Resolume").add_filter("Resolume Advanced Output", &["xml"]).pick_file() else { return };
            let letto = std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| forme::resolume(&String::from_utf8_lossy(&b)));
            match letto {
                Err(e) => common::err(&ui, format!("Resolume: {e}")),
                Ok(s) => {
                    let mut msg = String::new();
                    act(&w, |a| msg = a.da_resolume(s));
                    common::info(&ui, msg);
                }
            }
        }
    });
    ui.global::<OutUi>().on_set_mesh({
        let w = w.clone();
        move |m| {
            act(&w, |a| {
                a.punto_zero();
                if let Some(s) = a.cur_slice() {
                    s.map.mesh = m;
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_set_n({
        let w = w.clone();
        move |n| {
            act(&w, |a| {
                a.punto_zero();
                if let Some(s) = a.cur_slice() {
                    s.map.set_n(n as usize);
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
                    o.main.map.show = !o.main.map.show;
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_reset_corners({
        let w = w.clone();
        move || {
            act(&w, |a| {
                if let Some(s) = a.cur_slice() {
                    s.map.reset_corners();
                }
                a.changed();
            })
        }
    });
    ui.global::<OutUi>().on_reset_mesh({
        let w = w.clone();
        move || {
            act(&w, |a| {
                if let Some(s) = a.cur_slice() {
                    s.map.reset_mesh();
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
                        let id = o.id;
                        a.elenco_nuovo(id, El::MAIN);
                    }
                }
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
                    let id = o.id;
                    a.elenco_nuovo(id, El::MAIN);
                }
            });
            common::info(&ui, format!("Mapping importato su {name}"));
        }
    });
    ui.global::<OutUi>().on_rotate({
        let w = w.clone();
        move || {
            act(&w, |a| {
                if let Some(s) = a.cur_slice() {
                    s.map.rotate180();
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
                let maschere = a.scelte();
                if let Some(o) = a.cur() {
                    match k.as_str() {
                        "bri" => o.bri = v.clamp(0.0, 1.5),
                        "con" => o.con = v.clamp(0.0, 2.0),
                        "fe" => maschere.iter().for_each(|i| o.mk[*i].fe = v.clamp(0.0, 10.0)),
                        _ => {}
                    }
                }
                if let Some(s) = a.cur_slice() {
                    match k.as_str() {
                        "x" => s.x = v.clamp(0.0, 100.0),
                        "y" => s.y = v.clamp(0.0, 100.0),
                        "w" => s.w = v.clamp(0.1, 100.0),
                        "h" => s.h = v.clamp(0.1, 100.0),
                        "fl" => s.fl = v.clamp(0.0, 50.0),
                        "fr" => s.fr = v.clamp(0.0, 50.0),
                        "ft" => s.ft = v.clamp(0.0, 50.0),
                        "fb" => s.fb = v.clamp(0.0, 50.0),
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
        a.main.x = 10.0;
        a.main.fl = 5.0;
        a.mirror = true;
        a.main.map.mesh = true;
        a.main.map.n = 3;
        a.main.map.off = vec![[0.01, 0.0]; 9];
        a.con = 1.2;
        a.main.on = false;
        let (s1, m2) = (a.nuovo_id('s'), a.nuovo_id('m'));
        a.sl.push(Slice::new(s1, "Slice 2"));
        a.mk.push(Maschera { id: m2, name: "Maschera 1".into(), on: true, inv: true, fe: 1.5, nodi: maschere::rettangolo(0.25, 0.25, 0.75, 0.75) });
        let d = a.snap();
        assert_eq!(d["map"]["mode"], "mesh");
        assert_eq!((d["con"].as_f64(), d["mainOn"].as_bool(), d["sl"][0]["id"].as_str(), d["mk"][0]["id"].as_str()), (Some(1.2), Some(false), Some("1.s1"), Some("1.m2")));
        let mut b = Out::new(2, "Proiettore 2", "esterno");
        b.src = "A".into();
        b.apply_snap(&d);
        assert_eq!((b.id, b.name.as_str(), b.src.as_str(), b.mon.as_str()), (2, "Proiettore 2", "A", "esterno"));
        assert_eq!((b.mirror, b.con, &b.main, &b.sl, &b.mk), (true, 1.2, &a.main, &a.sl, &a.mk));
        // il mapping salvato e il contrasto passano per il motore e tornano uguali
        b.saved = json!({ "when": "09/12, 21:00" });
        assert_eq!(Out::from_json(&b.to_json(None, false)), b);
        // file di prima della v56: senza slice e maschere
        let v = Out::from_json(&json!({ "id": 3, "x": 50, "map": { "corners": [[0, 0], [1, 0], [1, 1], [0, 1]] } }));
        assert_eq!((v.main.on, v.main.x, v.con, v.sl.len(), v.mk.len()), (true, 50.0, 1.0, 0, 0));
    }

    fn app() -> App {
        App { outs: vec![Out::new(1, "Uno", "*")], sel: Some(1), ..Default::default() }
    }
    const ED: (f64, f64) = (1000.0, 500.0);

    #[test]
    fn scegliere_e_trascinare() {
        let mut a = app();
        assert!(a.forma("ovale") && a.forma("rettangolo") && a.forma("slice"));
        assert_eq!(a.el(&a.outs[0]), El { mk: false, i: 0 });
        // clic dentro una maschera: la sceglie (quella sopra), poi si trascina tutta
        a.premi(0.5, 0.5, ED, false);
        assert_eq!((a.el(&a.outs[0]), a.drag.is_none()), (El { mk: true, i: 1 }, true));
        a.premi(0.5, 0.5, ED, false);
        a.trascina(0.6, 0.55, ED, false);
        assert!((a.outs[0].mk[1].nodi[0].p[0] - 0.4).abs() < 1e-9 && (a.outs[0].mk[1].nodi[0].p[1] - 0.35).abs() < 1e-9);
        // un vertice porta con se' le maniglie
        a.premi(0.401, 0.351, ED, false);
        a.trascina(0.301, 0.351, ED, false);
        let n = a.outs[0].mk[1].nodi[0];
        assert!((n.p[0] - 0.3).abs() < 1e-9 && n.i == n.p);
        // tre vertici sono il minimo
        assert!(a.forma("del") && !a.forma("del"));
        // il modello per il motore dice quale elemento e quale punto
        let j = a.model();
        assert_eq!((j["outputs"][0]["el"][0].as_str(), j["outputs"][0]["el"][1].as_i64()), (Some("m"), Some(1)));
    }

    #[test]
    fn gruppo_di_maschere() {
        let mut a = app();
        for (op, dx) in [("rettangolo", -0.2), ("rettangolo", 0.2)] {
            a.forma(op);
            let m = a.outs[0].mk.last_mut().unwrap();
            m.nodi = maschere::rettangolo(0.4 + dx, 0.4, 0.6 + dx, 0.6);
        }
        a.premi(0.25, 0.5, ED, true);
        assert_eq!(a.gruppo(&a.outs[0]), Some(vec![0, 1]));
        // angolo in basso a destra (0.8, 0.6): il doppio, fermo l'angolo opposto (0.2, 0.4)
        a.premi(0.8, 0.6, ED, false);
        a.trascina(1.4, 0.8, ED, false);
        let q = |a: &App| forme::riquadro(a.outs[0].mk.iter());
        let ok = |x: [f64; 4], y: [f64; 4]| assert!(x.iter().zip(y).all(|(a, b)| (a - b).abs() < 1e-9), "{x:?} {y:?}");
        ok(q(&a), [0.2, 0.4, 1.4, 0.8]);
        a.drag = None;
        a.forma("center");
        ok(q(&a), [-0.1, 0.3, 1.1, 0.7]);
        // tondo in alto portato a destra: un quarto di giro (in pixel dell'editor 2:1)
        a.premi(0.5, 0.24, ED, false);
        a.trascina(0.9, 0.5, ED, true);
        ok(q(&a), [0.4, -0.7, 0.6, 1.7]);
        a.drag = None;
        a.forma("dup");
        assert_eq!((a.outs[0].mk.len(), a.gruppo(&a.outs[0])), (4, Some(vec![2, 3])));
        a.forma("elimina");
        assert_eq!((a.outs[0].mk.len(), a.gruppo(&a.outs[0]), a.el(&a.outs[0])), (2, None, El::MAIN));
    }

    #[test]
    fn schermi_di_resolume() {
        let mut a = app();
        a.outs[0].main.map.show = true;
        let mut spenta = Slice::new(String::new(), "A");
        spenta.on = false;
        let s = |sl: Vec<Slice>| forme::Schermo { name: "Due".into(), slice: sl, mk: vec![Maschera { id: String::new(), name: "M".into(), on: true, inv: false, fe: 0.0, nodi: maschere::ovale(0.5, 0.5, 0.1, 0.1) }] };
        let mut b = Slice::new(String::new(), "B");
        b.x = 25.0;
        a.da_resolume(vec![s(vec![spenta, b]), s(vec![])]);
        let (o, p) = (&a.outs[0], &a.outs[1]);
        // la prima accesa fa da principale; la seconda uscita nasce chiusa
        assert_eq!((o.main.x, o.main.on, o.main.map.show, o.sl[0].name.as_str(), o.sl[0].id.as_str(), o.mk[0].id.as_str()), (25.0, true, true, "A", "1.s1", "1.m2"));
        assert_eq!((p.id, p.mon.as_str(), p.name.as_str(), p.mk.len()), (2, "", "Due", 1));
    }
}

/// uscite (id, nome): sorgenti della registrazione
pub fn names() -> Vec<(i64, String)> {
    with(|a| a.outs.iter().map(|o| (o.id, o.name.clone())).collect())
}
