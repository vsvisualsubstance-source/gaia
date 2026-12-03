//! gaia-regia: Regia video nativa (Slint, 1/12/2026; docs/regia-nativa.md): mixer (canali, bus A/B/T,
//! crossfader con transizioni, master, monitor del programma e dei bus: mixer.rs, ui/mixer.slint) e
//! uscite con mapping, come il pannello "Uscite e mapping" della Regia web.
//!
//! Comanda il motore video (gaia-video, ws://127.0.0.1:8791) con `regia.model` che contiene solo le
//! uscite: il motore le unisce al modello che ha (i canali della Regia web restano). Parte dalle
//! uscite in onda (stato del motore, `outputs`). Se un'altra Regia le cambia, le riprende quando qui
//! non si sta toccando niente. L'editor mostra l'anteprima della sorgente dell'uscita (dal motore)
//! deformata come sull'uscita vera.
//!
//! Mixer: comandi singoli al motore (ch.set, xf, master, ch.count), che fa anche le dissolvenze.
//!
//!   gaia-regia [--ws ws://127.0.0.1:8791] [--bridge 127.0.0.1:8080] [--finestra]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod mapping;
mod mixer;
mod raster;
// vista SHOW: stessi collegamenti e stesse tracce dell'app Show (show-native)
// (scene e OSC servono solo all'app Show)
#[allow(dead_code)]
#[path = "../../show-native/src/link.rs"]
mod link;
#[allow(dead_code)]
#[path = "../../show-native/src/timeline.rs"]
mod timeline;

use mapping::Map;
use serde_json::{Value, json};
use slint::{ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use mixer::Mixer;
use slint::Model;
use std::cell::RefCell;
use std::rc::Rc;
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

slint::include_modules!();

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
}

impl Out {
    fn new(id: i64, name: &str, mon: &str) -> Self {
        Out { id, name: name.into(), src: "pgm".into(), x: 0.0, y: 0.0, w: 100.0, h: 100.0, fl: 0.0, fr: 0.0, ft: 0.0, fb: 0.0, mirror: false, bri: 1.0, mon: mon.into(), map: Map::default() }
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
        }
    }

    /// formato di engModel: map {corners, n, off}, modo, griglia e punto scelto accanto
    fn to_json(&self, sel: usize, show: bool) -> Value {
        let r = |x: f64| (x * 1000.0).round() / 1000.0;
        let m = self.map.to_json();
        json!({
            "id": self.id, "name": self.name, "src": self.src,
            "x": r(self.x), "y": r(self.y), "w": r(self.w), "h": r(self.h),
            "fl": r(self.fl), "fr": r(self.fr), "ft": r(self.ft), "fb": r(self.fb),
            "mirror": self.mirror, "bri": r(self.bri), "mon": self.mon,
            "map": { "corners": m["corners"], "n": m["n"], "off": m["off"] },
            "show": show || self.map.show, "mode": m["mode"], "sel": sel,
        })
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
struct App {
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
    tx: Option<Sender<String>>,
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
            tx: None,
        }
    }
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::default());
    static TIMERS: RefCell<HashMap<String, slint::Timer>> = RefCell::new(HashMap::new());
    static MIX: RefCell<Mixer> = RefCell::new(Mixer::default());
    /// righe dei canali: modello fisso (le righe si cambiano, non si ricreano: un fader sotto il dito resta)
    static CH_MODEL: Rc<VecModel<ChanRow>> = Rc::new(VecModel::default());
    static THUMBS: RefCell<HashMap<usize, slint::Image>> = RefCell::new(HashMap::new());
    static SRC: RefCell<Sources> = RefCell::new(Sources::default());
    /// miniature dei canali come fermo immagine: sorgente chiesta e (sorgente, quando) dell'ultima arrivata
    static SNAPS: RefCell<HashMap<usize, (String, Instant)>> = RefCell::new(HashMap::new());
    static SNAP_ASK: RefCell<HashMap<usize, String>> = RefCell::new(HashMap::new());
    static OUT_MODEL: Rc<VecModel<OutRow>> = Rc::new(VecModel::default());
    static SRC_OPTS: Rc<VecModel<SharedString>> = Rc::new(VecModel::default());
    static MON_OPTS: Rc<VecModel<SharedString>> = Rc::new(VecModel::default());
    /// righe del pannello Effetti: modello fisso come i canali (un cursore sotto il dito resta)
    static FX_MODEL: Rc<VecModel<FxRow>> = Rc::new(VecModel::default());
    static AUD_MODEL: Rc<VecModel<AudRow>> = Rc::new(VecModel::default());
}

/// ogni quanto si rifà il fermo immagine di un canale che non ha cambiato sorgente
const SNAP_EVERY: Duration = Duration::from_secs(30);

/// sorgenti da scegliere: dal vivo (stato del motore) e cartella video (bridge della Plancia)
#[derive(Default)]
struct Sources {
    cams: Vec<String>,
    ndi: Vec<String>,
    files: Vec<(String, String, String)>, // rel, tipo, cartella (per i dischi esterni il nome dato)
    dir: String,
    /// cartelle in piu' della libreria (dischi esterni): percorso, nome, collegata, quanti file
    roots: Vec<(String, String, bool, u64)>,
    /// sfoglia dischi (3/12): cartella aperta ("" = i dischi), quella sopra, cartelle e file, errore
    browse_path: String,
    browse_parent: Option<String>,
    browse_dirs: Vec<(String, String)>,
    browse_files: Vec<(String, String, String)>,
    browse_err: String,
    files_err: String,
    loaded: Option<Instant>,
    filter: String,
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
    fn send(&self, v: Value) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(v.to_string());
        }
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

fn img(px: Vec<u8>, w: usize, h: usize) -> slint::Image {
    let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
    b.make_mut_bytes().copy_from_slice(&px);
    slint::Image::from_rgba8(b)
}

/// modello fisso allineato alle righe nuove: toglie in fondo, cambia solo le righe diverse
fn model_sync<T: Clone + PartialEq + 'static>(m: &VecModel<T>, rows: Vec<T>) {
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

/// elenco, editor e comandi: dallo stato all'interfaccia
fn refresh(ui: &AppWindow) {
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
        OUT_MODEL.with(|m| model_sync(m, rows));
        SRC_OPTS.with(|m| model_sync(m, srcs.into_iter().map(|s| SharedString::from(s.1)).collect()));
        MON_OPTS.with(|m| model_sync(m, mons.into_iter().map(|m| SharedString::from(m.1)).collect()));
    });
    refresh_editor(ui);
}

fn refresh_editor(ui: &AppWindow) {
    APP.with(|a| {
        let a = a.borrow();
        let Some(o) = a.sel.and_then(|id| a.out(id)) else {
            ui.set_has_sel(false);
            return;
        };
        let (mw, mh) = a.mon_size(o);
        ui.set_has_sel(true);
        ui.set_ed_name(o.name.clone().into());
        ui.set_aspect((mw / mh) as f32);
        ui.set_mesh(o.map.mesh);
        ui.set_mesh_n(o.map.n as i32);
        ui.set_show_grid(o.map.show);
        ui.set_cx(o.x as f32);
        ui.set_cy(o.y as f32);
        ui.set_cw(o.w as f32);
        ui.set_ch(o.h as f32);
        ui.set_fl(o.fl as f32);
        ui.set_fr(o.fr as f32);
        ui.set_ft(o.ft as f32);
        ui.set_fb(o.fb as f32);
        ui.set_bri(o.bri as f32);
        ui.set_mirror(o.mirror);
        let k = *a.point.get(&o.id).unwrap_or(&0);
        let hs = o.map.handles();
        let p = hs.get(k).copied().unwrap_or([0.0, 0.0]);
        ui.set_point_info(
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
    let (w, h) = (((ui.get_ed_width() * scale) as usize).clamp(16, 1600), ((ui.get_ed_height() * scale) as usize).clamp(9, 1000));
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
        ui.set_ed_img(img(px, w, h));
    });
}

/// stato del motore: monitor, canali, finestre, uscite in onda
fn on_state(ui: &AppWindow, v: &Value) {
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
    let st = format!(
        "Motore video · {} monitor · uscita {} · {} frame/s",
        v["monitors"].as_array().map(|m| m.len()).unwrap_or(0),
        v["out"]["res"].as_str().unwrap_or("?"),
        v["out"]["fps"].as_f64().map(|f| format!("{f:.0}")).unwrap_or("?".into())
    );
    ui.set_status(st.into());
    ui.set_connected(true);
    MIX.with(|m| m.borrow_mut().adopt(v));
    SRC.with(|s| {
        let mut s = s.borrow_mut();
        s.cams = v["sources"]["cams"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        s.ndi = v["sources"]["ndi"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    });
    if let Some((w, h)) = v["res"].as_str().and_then(|r| r.split_once('x')).and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))) {
        if w > 0.0 && h > 0.0 {
            ui.global::<Mix>().set_aspect(w / h);
        }
    }
    if let Some(r) = v["res"].as_str() {
        ui.global::<Mix>().set_res(r.into());
    }
    refresh(ui);
    mix_refresh(ui);
}

/// collegamento al motore: stato (JSON) e anteprime (binario: [lunghezza chiave][chiave][JPEG])
fn link(url: String, ui: slint::Weak<AppWindow>, rx: Receiver<String>) {
    std::thread::Builder::new()
        .name("motore video".into())
        .spawn(move || loop {
            if let Some(mut ws) = link::ws_connect(&url) {
                if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_mut() {
                    let _ = s.set_read_timeout(Some(Duration::from_millis(5)));
                    let _ = s.set_nodelay(true);
                }
                let _ = ws.send(tungstenite::Message::text(json!({"cmd": "state"}).to_string()));
                loop {
                    let mut dead = false;
                    while let Ok(c) = rx.try_recv() {
                        if ws.send(tungstenite::Message::text(c)).is_err() {
                            dead = true;
                        }
                    }
                    if dead {
                        break;
                    }
                    match ws.read() {
                        Ok(tungstenite::Message::Text(t)) => {
                            let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
                            match v["type"].as_str() {
                                Some("state") => {
                                    let _ = ui.upgrade_in_event_loop(move |ui| on_state(&ui, &v));
                                }
                                Some("error") => {
                                    let m = format!("Motore video: {}", v["error"].as_str().unwrap_or("?"));
                                    let _ = ui.upgrade_in_event_loop(move |ui| err(&ui, m));
                                }
                                _ => {}
                            }
                        }
                        Ok(tungstenite::Message::Binary(b)) => {
                            let n = *b.first().unwrap_or(&0) as usize;
                            if b.len() <= 1 + n {
                                continue;
                            }
                            let key = String::from_utf8_lossy(&b[1..1 + n]).to_string();
                            let mut dec = jpeg_decoder::Decoder::new(&b[1 + n..]);
                            let (Ok(rgb), Some(info)) = (dec.decode(), dec.info()) else { continue };
                            let (w, h) = (info.width as usize, info.height as usize);
                            let rgba: Vec<u8> = match info.pixel_format {
                                jpeg_decoder::PixelFormat::RGB24 => rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
                                jpeg_decoder::PixelFormat::L8 => rgb.iter().flat_map(|&l| [l, l, l, 255]).collect(),
                                _ => continue,
                            };
                            if rgba.len() != w * h * 4 {
                                continue;
                            }
                            let _ = ui.upgrade_in_event_loop(move |ui| {
                                mix_preview(&ui, &key, w, h, &rgba);
                                APP.with(|a| {
                                    let mut a = a.borrow_mut();
                                    // si ridisegna solo se e' l'anteprima della sorgente nell'editor
                                    let mine = a.sel.and_then(|id| a.out(id)).is_some_and(|o| o.src == key);
                                    a.pv.insert(key, (w, h, rgba));
                                    if mine {
                                        a.pv_rev += 1;
                                    }
                                })
                            });
                        }
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                        Err(_) => break,
                    }
                }
            }
            let _ = ui.upgrade_in_event_loop(|ui| {
                ui.set_connected(false);
                ui.set_status("Motore video non collegato: riprovo ogni 2 s".into());
            });
            while rx.try_recv().is_ok() {}
            std::thread::sleep(Duration::from_secs(2));
        })
        .expect("thread motore video");
}

fn timer_start(name: &str, mode: slint::TimerMode, ms: u64, f: impl FnMut() + 'static) {
    let t = slint::Timer::default();
    t.start(mode, Duration::from_millis(ms), f);
    TIMERS.with(|m| m.borrow_mut().insert(name.to_string(), t));
}

fn info(ui: &AppWindow, m: String) {
    ui.set_info(m.into());
    let w = ui.as_weak();
    timer_start("info", slint::TimerMode::SingleShot, 6000, move || {
        if let Some(ui) = w.upgrade() {
            ui.set_info(SharedString::new());
        }
    });
}

fn err(ui: &AppWindow, m: String) {
    ui.set_error(m.into());
    let w = ui.as_weak();
    timer_start("err", slint::TimerMode::SingleShot, 8000, move || {
        if let Some(ui) = w.upgrade() {
            ui.set_error(SharedString::new());
        }
    });
}

/// comando sullo stato e poi ridisegno
fn act(w: &slint::Weak<AppWindow>, f: impl FnOnce(&mut App)) {
    APP.with(|a| f(&mut a.borrow_mut()));
    if let Some(ui) = w.upgrade() {
        refresh(&ui);
    }
}

/// righe dei canali e controlli del mix, dallo stato del mixer
fn mix_refresh(ui: &AppWindow) {
    let g = ui.global::<Mix>();
    MIX.with(|m| {
        let m = m.borrow();
        let rows: Vec<ChanRow> = THUMBS.with(|t| {
            let t = t.borrow();
            m.chans
                .iter()
                .enumerate()
                .map(|(i, c)| ChanRow {
                    i: i as i32,
                    src: mixer::src_label(&c.src).into(),
                    status: c.status.clone().into(),
                    info: c.info.clone().into(),
                    bus: c.bus.clone().into(),
                    blend_index: mixer::index_of(&mixer::BLENDS, &c.blend) as i32,
                    fit_index: mixer::index_of(&mixer::FITS, &c.fit) as i32,
                    looping: c.looping,
                    is_file: mixer::is_file(&c.src),
                    is_gen: mixer::is_gen(&c.src),
                    is_text: c.src == "text",
                    hue: c.hue as f32,
                    fader: c.fader as f32,
                    fading: c.fader_to.is_some(),
                    on_air: m.on_air(i),
                    bad: c.status.starts_with("errore") || c.src.starts_with("x:") || c.status.starts_with("non supportato"),
                    thumb: t.get(&i).cloned().unwrap_or_default(),
                    has_thumb: t.contains_key(&i),
                    fx_on: m.fx_on(i) || m.aud_on(i),
                })
                .collect()
        });
        CH_MODEL.with(|cm| {
            while cm.row_count() > rows.len() {
                cm.remove(cm.row_count() - 1);
            }
            for (i, r) in rows.into_iter().enumerate() {
                if i < cm.row_count() {
                    if cm.row_data(i).as_ref() != Some(&r) {
                        cm.set_row_data(i, r);
                    }
                } else {
                    cm.push(r);
                }
            }
        });
        g.set_trans_index(mixer::index_of(&mixer::TRANS, &m.trans) as i32);
        g.set_tblend_index(mixer::index_of(&mixer::BLENDS, &m.tblend) as i32);
        // pannello Effetti del canale aperto
        // reattivita' audio
        let srcs = mixer::audio_sources(&m.mics);
        let mut si = srcs.iter().position(|x| x.0 == m.aud_src);
        let mut labels: Vec<SharedString> = srcs.iter().map(|x| SharedString::from(x.1.as_str())).collect();
        if si.is_none() {
            // ingresso scelto ma non trovato adesso (staccato): resta in elenco
            labels.push(format!("{} (non trovato)", m.aud_src.trim_start_matches("in:")).into());
            si = Some(labels.len() - 1);
        }
        if g.get_aud_src_opts().row_count() != labels.len() || (0..labels.len()).any(|k| g.get_aud_src_opts().row_data(k).as_ref() != Some(&labels[k])) {
            g.set_aud_src_opts(ModelRc::new(VecModel::from(labels)));
        }
        g.set_aud_src_index(si.unwrap_or(0) as i32);
        g.set_aud_env(ModelRc::new(VecModel::from(m.aud_env.iter().map(|x| *x as f32).collect::<Vec<_>>())));
        g.set_aud_ok(m.aud_ok);
        g.set_aud_note(m.aud_note.clone().into());
        g.set_aud_gain(m.aud_gain as f32);
        g.set_aud_release(m.aud_release as f32);
        g.set_aud_beat(m.aud_beat as f32);
        let fc0 = g.get_fx_ch();
        if fc0 >= 0 {
            if let Some(c) = m.chans.get(fc0 as usize) {
                AUD_MODEL.with(|am| {
                    for (k, t) in mixer::ATGT.iter().enumerate() {
                        let r = AudRow { label: t.1.into(), band: c.aud[k].0 as i32, amount: c.aud[k].1 as f32 };
                        if k < am.row_count() {
                            if am.row_data(k).as_ref() != Some(&r) {
                                am.set_row_data(k, r);
                            }
                        } else {
                            am.push(r);
                        }
                    }
                });
            }
        }
        // pannello Testo del canale aperto
        let tc = g.get_txt_ch();
        if tc >= 0 {
            match m.chans.get(tc as usize).filter(|c| c.src == "text") {
                None => g.set_txt_ch(-1),
                Some(c) => {
                    let t = &c.txt;
                    let s = |k: &str, d: &str| t[k].as_str().unwrap_or(d).to_string();
                    let f = |k: &str, d: f64| t[k].as_f64().unwrap_or(d) as f32;
                    g.set_txt(TxtRow {
                        font_index: mixer::TFONTS.iter().position(|x| *x == s("font", "Barlow Condensed")).unwrap_or(0) as i32,
                        bold: t["w"].as_u64().unwrap_or(700) >= 600,
                        size: f("size", 12.0),
                        lh: f("lh", 1.15),
                        col: s("col", "#ffffff").into(),
                        ol: f("ol", 0.0),
                        olc: s("olc", "#000000").into(),
                        bg_index: mixer::TBG.iter().position(|x| x.0 == s("bg", "none")).unwrap_or(0) as i32,
                        bgc: s("bgc", "#000000").into(),
                        align: s("align", "center").into(),
                        valign: s("valign", "middle").into(),
                        anim_index: mixer::TANIM.iter().position(|x| x.0 == s("anim", "none")).unwrap_or(0) as i32,
                        up: t["up"].as_bool().unwrap_or(false),
                    });
                }
            }
        }
        g.set_scene_full(ModelRc::new(VecModel::from(m.scene_full.to_vec())));
        g.set_scene_last(m.scene_last.map(|k| k as i32).unwrap_or(-1));
        g.set_scene_running(m.scene_running);
        g.set_scene_rec(m.scene_rec);
        g.set_scene_clear(m.scene_clear);
        g.set_tl_active(m.tl_active);
        g.set_tl_clips(m.tl_clips as i32);
        g.set_tl_now(m.tl_now.clone().into());
        g.set_tl_fx_on(m.tl_fx_on);
        g.set_tl_fx_set(m.tl_fx_set());
        let fc = g.get_fx_ch();
        if fc >= m.chans.len() as i32 {
            g.set_fx_ch(-1);
        } else if fc >= 0 || fc == -2 {
            let vals = if fc == -2 { m.tl_fx } else { m.chans[fc as usize].fx };
            FX_MODEL.with(|fm| {
                for (k, f) in mixer::FX.iter().enumerate() {
                    let r = FxRow { label: f.1.into(), lo: f.2 as f32, hi: f.3 as f32, home: f.4 as f32, value: vals[k] as f32, text: mixer::fx_text(k, vals[k]).into() };
                    if k < fm.row_count() {
                        if fm.row_data(k).as_ref() != Some(&r) {
                            fm.set_row_data(k, r);
                        }
                    } else {
                        fm.push(r);
                    }
                }
            });
        }
        g.set_xf(m.xf as f32);
        g.set_xf_fading(m.xf_to.is_some());
        g.set_master(m.master as f32);
        g.set_master_fading(m.master_to.is_some());
        g.set_blackout(m.blackout);
        g.set_web(m.web);
        g.set_fade_time(m.fade_time as f32);
    });
}

/// anteprima arrivata: monitor del mixer o miniatura di un canale
fn mix_preview(ui: &AppWindow, key: &str, w: usize, h: usize, rgba: &[u8]) {
    let g = ui.global::<Mix>();
    let im = || img(rgba.to_vec(), w, h);
    match key {
        "pgm" => {
            g.set_pgm(im());
            g.set_has_pgm(true);
        }
        "A" => {
            g.set_bus_a(im());
            g.set_has_a(true);
        }
        "B" => {
            g.set_bus_b(im());
            g.set_has_b(true);
        }
        k => {
            let Some(i) = k.strip_prefix('c').and_then(|n| n.parse::<usize>().ok()) else { return };
            let image = im();
            if let Some(src) = SNAP_ASK.with(|a| a.borrow().get(&i).cloned()) {
                SNAPS.with(|s| s.borrow_mut().insert(i, (src, Instant::now())));
            }
            THUMBS.with(|t| t.borrow_mut().insert(i, image.clone()));
            CH_MODEL.with(|cm| {
                if let Some(mut r) = cm.row_data(i) {
                    r.thumb = image;
                    r.has_thumb = true;
                    cm.set_row_data(i, r);
                }
            });
        }
    }
}

/// elenco delle sorgenti per la scelta di un canale
fn pick_refresh(ui: &AppWindow) {
    let g = ui.global::<Mix>();
    let ch = g.get_pick_ch();
    let cur = MIX.with(|m| m.borrow().chans.get(ch.max(0) as usize).map(|c| c.src.clone()).unwrap_or_default());
    g.set_pick_cur(cur.into());
    let item = |k: &str, l: &str, n: &str| PickItem { key: k.into(), label: l.into(), note: n.into() };
    let mut gens: Vec<PickItem> = vec![item("text", "Testo", "scritte disegnate dal motore")];
    gens.extend(mixer::GENS.iter().map(|(k, l)| item(k, l, "")));
    g.set_gens(ModelRc::new(VecModel::from(gens)));
    SRC.with(|s| {
        let s = s.borrow();
        let mut live: Vec<PickItem> = s.cams.iter().map(|c| item(&format!("cam:{c}"), &format!("Webcam {c}"), "")).collect();
        live.extend(s.ndi.iter().map(|n| item(&format!("ndi:{n}"), &format!("NDI {n}"), "")));
        live.push(item("live:test", "Prova dal vivo", "cartello del motore"));
        g.set_live(ModelRc::new(VecModel::from(live)));
        let q = s.filter.to_lowercase();
        let all: Vec<&(String, String, String)> = s.files.iter().filter(|f| q.is_empty() || f.0.to_lowercase().contains(&q) || f.2.to_lowercase().contains(&q)).collect();
        let files: Vec<PickItem> = all
            .iter()
            .take(400)
            .map(|(rel, ty, folder)| {
                let name = rel.rsplit_once('/').map(|x| x.1).unwrap_or(rel);
                item(&format!("m:{rel}"), name, &format!("{}{}", if ty == "image" { "immagine" } else { "video" }, if folder.is_empty() { String::new() } else { format!(" · {folder}") }))
            })
            .collect();
        // sfoglia dischi: cartelle (tocco = entra) e video (tocco = nel canale)
        let mut br: Vec<PickItem> = s.browse_dirs.iter().map(|(n, p)| item(&format!("dir:{p}"), &format!("› {n}"), if s.browse_path.is_empty() { "disco" } else { "cartella" })).collect();
        br.extend(s.browse_files.iter().map(|(n, p, ty)| item(&format!("m:{p}"), n, if ty == "image" { "immagine" } else { "video" })));
        g.set_browse_items(ModelRc::new(VecModel::from(br)));
        g.set_browse_path(if s.browse_path.is_empty() { "Dischi".into() } else { s.browse_path.clone().into() });
        g.set_browse_can_up(s.browse_parent.is_some());
        g.set_browse_note(
            if !s.browse_err.is_empty() {
                s.browse_err.clone()
            } else if s.browse_path.is_empty() {
                "Tocca un disco per aprirlo".into()
            } else {
                format!("{} cartelle · {} video e immagini · tocca un video per metterlo nel canale", s.browse_dirs.len(), s.browse_files.len())
            }
            .into(),
        );
        let in_lib = !s.browse_path.is_empty() && (s.roots.iter().any(|r| s.browse_path.to_lowercase().starts_with(&r.0.replace('\\', "/").to_lowercase())) || s.browse_path.to_lowercase().starts_with(&s.dir.replace('\\', "/").to_lowercase()));
        g.set_browse_in_lib(in_lib);
        let note = if !s.files_err.is_empty() {
            s.files_err.clone()
        } else if s.loaded.is_none() {
            "Leggo la cartella video dalla Plancia...".into()
        } else if s.files.is_empty() {
            format!("Cartella vuota: copia video (mp4, webm) e immagini in {}", s.dir)
        } else {
            let off = s.roots.iter().filter(|r| !r.2).map(|r| r.1.clone()).collect::<Vec<_>>();
            let extra = if s.roots.is_empty() {
                String::new()
            } else {
                format!(" · {} cartelle in più{}", s.roots.len(), if off.is_empty() { String::new() } else { format!(" (staccate: {})", off.join(", ")) })
            };
            format!("{} · {} file{}{}", s.dir, all.len(), if all.len() > 400 { " (i primi 400: cerca per restringere)" } else { "" }, extra)
        };
        g.set_files_note(note.into());
        g.set_files(ModelRc::new(VecModel::from(files)));
    });
}

/// cartella video dal bridge della Plancia (stessa lista della Regia web: /api/video/library)
fn fetch_files(host: String, ui: slint::Weak<AppWindow>) {
    std::thread::spawn(move || {
        let r = http_get(&host, "/api/video/library");
        let _ = ui.upgrade_in_event_loop(move |ui| {
            SRC.with(|s| {
                let mut s = s.borrow_mut();
                s.loaded = Some(Instant::now());
                match r {
                    Some(v) if v["ok"].as_bool() == Some(true) => {
                        s.files = v["files"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|f| Some((f["rel"].as_str()?.to_string(), f["type"].as_str().unwrap_or("video").to_string(), f["folder"].as_str().unwrap_or("").to_string())))
                                    .collect()
                            })
                            .unwrap_or_default();
                        s.roots = v["roots"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|r| {
                                        Some((r["path"].as_str()?.to_string(), r["name"].as_str().unwrap_or("").to_string(), r["online"].as_bool().unwrap_or(false), r["count"].as_u64().unwrap_or(0)))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        s.dir = v["dir"].as_str().unwrap_or("").into();
                        s.files_err.clear();
                    }
                    Some(v) => s.files_err = format!("Cartella video: {}", v["error"].as_str().unwrap_or("errore")),
                    None => s.files_err = format!("Plancia non raggiungibile ({host}): la cartella video non si può elencare. Generatori e sorgenti dal vivo funzionano lo stesso."),
                }
            });
            pick_refresh(&ui);
        });
    });
}

/// cartella di un disco dal bridge (/api/fs/browse): "" = i dischi
fn fetch_browse(host: String, path: String, ui: slint::Weak<AppWindow>) {
    std::thread::spawn(move || {
        let enc: String = path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/:".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        let r = http_get(&host, &format!("/api/fs/browse?path={enc}"));
        let _ = ui.upgrade_in_event_loop(move |ui| {
            SRC.with(|s| {
                let mut s = s.borrow_mut();
                match r {
                    Some(v) if v["ok"].as_bool() == Some(true) => {
                        s.browse_path = v["path"].as_str().unwrap_or("").into();
                        s.browse_parent = v["parent"].as_str().map(String::from);
                        let pair = |x: &Value| Some((x["name"].as_str()?.to_string(), x["path"].as_str()?.to_string()));
                        s.browse_dirs = v["dirs"].as_array().map(|a| a.iter().filter_map(pair).collect()).unwrap_or_default();
                        s.browse_files = v["files"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|x| Some((x["name"].as_str()?.to_string(), x["path"].as_str()?.to_string(), x["type"].as_str().unwrap_or("video").to_string()))).collect())
                            .unwrap_or_default();
                        s.browse_err.clear();
                    }
                    Some(v) => s.browse_err = format!("{}: {}", v["path"].as_str().unwrap_or(""), v["error"].as_str().unwrap_or("errore")),
                    None => s.browse_err = format!("Plancia non raggiungibile ({host}): non si possono sfogliare i dischi"),
                }
            });
            pick_refresh(&ui);
        });
    });
}

/// aggiunge la cartella aperta alle cartelle in piu' della libreria (le stesse della Regia web)
fn add_root(host: String, ui: slint::Weak<AppWindow>) {
    let (path, mut roots) = SRC.with(|s| {
        let s = s.borrow();
        (s.browse_path.clone(), s.roots.iter().map(|r| json!({ "path": r.0, "name": r.1 })).collect::<Vec<_>>())
    });
    if path.is_empty() {
        return;
    }
    let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or(&path).to_string();
    roots.push(json!({ "path": path, "name": name }));
    std::thread::spawn(move || {
        let r = http_req(&host, "POST", "/api/video/roots", Some(&json!({ "roots": roots }).to_string()));
        let host2 = host.clone();
        let _ = ui.upgrade_in_event_loop(move |ui| {
            match r {
                Some(v) if v["ok"].as_bool() == Some(true) => {
                    ui.set_info(format!("Cartella aggiunta alla libreria video: {name}").into());
                    fetch_files(host2, ui.as_weak());
                }
                Some(v) => err(&ui, format!("Cartella non aggiunta: {}", v["error"].as_str().unwrap_or("errore"))),
                None => err(&ui, "Plancia non raggiungibile: cartella non aggiunta".into()),
            }
        });
    });
}

/// GET http semplice verso il bridge (127.0.0.1): corpo JSON (come la Console Audio)
fn http_get(host: &str, path: &str) -> Option<Value> {
    http_req(host, "GET", path, None)
}

fn http_req(host: &str, method: &str, path: &str, body: Option<&str>) -> Option<Value> {
    use std::io::{Read, Write};
    let addr = host.parse().ok()?;
    let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(20))).ok()?;
    match body {
        Some(b) => write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len()).ok()?,
        None => write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").ok()?,
    }
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).ok()?;
    let i = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
    let mut body = buf[i + 4..].to_vec();
    if head.contains("transfer-encoding: chunked") {
        let mut out = Vec::new();
        let mut p = 0;
        while let Some(e) = body[p..].windows(2).position(|w| w == b"\r\n") {
            let n = usize::from_str_radix(String::from_utf8_lossy(&body[p..p + e]).trim(), 16).ok()?;
            if n == 0 {
                break;
            }
            let a = p + e + 2;
            out.extend_from_slice(body.get(a..a + n)?);
            p = a + n + 2;
        }
        body = out;
    }
    serde_json::from_slice(&body).ok()
}

/// comando del mixer: aggiorna lo stato qui, lo manda al motore, ridisegna
fn mix_act(w: &slint::Weak<AppWindow>, f: impl FnOnce(&mut Mixer) -> Option<Value>) {
    let msg = MIX.with(|m| f(&mut m.borrow_mut()));
    if let Some(v) = msg {
        APP.with(|a| a.borrow().send(v));
    }
    if let Some(ui) = w.upgrade() {
        mix_refresh(&ui);
    }
}

/// callback del mixer (global Mix)
fn mix_callbacks(ui: &AppWindow, bridge: String) {
    let g = ui.global::<Mix>();
    let w = ui.as_weak();
    g.set_chans(CH_MODEL.with(|cm| ModelRc::from(cm.clone())));
    g.set_trans_opts(ModelRc::new(VecModel::from(mixer::TRANS.iter().map(|t| SharedString::from(t.1)).collect::<Vec<_>>())));
    g.set_blend_opts(ModelRc::new(VecModel::from(mixer::BLENDS.iter().map(|t| SharedString::from(t.1)).collect::<Vec<_>>())));
    g.set_fit_opts(ModelRc::new(VecModel::from(mixer::FITS.iter().map(|t| SharedString::from(t.1)).collect::<Vec<_>>())));
    g.on_fader({
        let w = w.clone();
        move |i, v| mix_act(&w, |m| m.set_fader(i as usize, v as f64))
    });
    g.on_auto({
        let w = w.clone();
        move |i| mix_act(&w, |m| m.auto_ch(i as usize))
    });
    g.on_bus({
        let w = w.clone();
        move |i, b| mix_act(&w, |m| m.set_ch(i as usize, "bus", json!(b.as_str())))
    });
    g.on_blend({
        let w = w.clone();
        move |i, k| {
            mix_act(&w, |m| m.set_ch(i as usize, "blend", json!(mixer::BLENDS.get(k.max(0) as usize)?.0)));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_fit({
        let w = w.clone();
        move |i, k| {
            mix_act(&w, |m| m.set_ch(i as usize, "fit", json!(mixer::FITS.get(k.max(0) as usize)?.0)));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_toggle_loop({
        let w = w.clone();
        move |i| {
            mix_act(&w, |m| {
                let l = !m.chans.get(i as usize)?.looping;
                m.set_ch(i as usize, "loop", json!(l))
            })
        }
    });
    g.on_hue({
        let w = w.clone();
        move |i, v| mix_act(&w, |m| m.set_ch(i as usize, "hue", json!(v.round())))
    });
    g.on_open_pick({
        let w = w.clone();
        let bridge = bridge.clone();
        move |i| {
            let Some(ui) = w.upgrade() else { return };
            ui.global::<Mix>().set_pick_ch(i);
            pick_refresh(&ui);
            // la cartella si rilegge se e' vecchia di 15 s (come la Regia web)
            if SRC.with(|s| s.borrow().loaded.is_none_or(|t| t.elapsed() > Duration::from_secs(15))) {
                fetch_files(bridge.clone(), w.clone());
            }
        }
    });
    g.on_reload_files({
        let w = w.clone();
        let bridge = bridge.clone();
        move || fetch_files(bridge.clone(), w.clone())
    });
    g.on_filter({
        let w = w.clone();
        move |t| {
            SRC.with(|s| s.borrow_mut().filter = t.to_string());
            if let Some(ui) = w.upgrade() {
                pick_refresh(&ui);
            }
        }
    });
    g.on_browse({
        let w = w.clone();
        let bridge = bridge.clone();
        move |p| fetch_browse(bridge.clone(), p.to_string(), w.clone())
    });
    g.on_browse_open({
        let w = w.clone();
        let bridge = bridge.clone();
        move || {
            let p = SRC.with(|s| s.borrow().browse_path.clone());
            fetch_browse(bridge.clone(), p, w.clone())
        }
    });
    g.on_browse_up({
        let w = w.clone();
        let bridge = bridge.clone();
        move || {
            let up = SRC.with(|s| s.borrow().browse_parent.clone()).unwrap_or_default();
            fetch_browse(bridge.clone(), up, w.clone())
        }
    });
    g.on_browse_add_root({
        let w = w.clone();
        let bridge = bridge.clone();
        move || add_root(bridge.clone(), w.clone())
    });
    g.on_pick({
        let w = w.clone();
        let bridge = bridge.clone();
        move |i, k| {
            // sfoglia dischi: una cartella si apre, non va nel canale
            if let Some(p) = k.strip_prefix("dir:") {
                fetch_browse(bridge.clone(), p.to_string(), w.clone());
                return;
            }
            mix_act(&w, |m| m.set_ch(i as usize, "src", json!(k.as_str())));
            THUMBS.with(|t| t.borrow_mut().remove(&(i as usize)));
            if let Some(ui) = w.upgrade() {
                ui.global::<Mix>().set_pick_ch(-1);
                mix_refresh(&ui);
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_set_xf({
        let w = w.clone();
        move |v| mix_act(&w, |m| Some(m.set_xf(v as f64)))
    });
    g.on_cut({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.cut()))
    });
    g.on_auto_x({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.auto_x()))
    });
    g.on_set_master({
        let w = w.clone();
        move |v| mix_act(&w, |m| Some(m.set_master(v as f64)))
    });
    g.on_ftb({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.ftb()))
    });
    g.on_set_trans({
        let w = w.clone();
        move |t, b| {
            mix_act(&w, |m| Some(m.set_trans(mixer::TRANS.get(t.max(0) as usize)?.0, mixer::BLENDS.get(b.max(0) as usize)?.0)));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.set_fx_rows(FX_MODEL.with(|fm| ModelRc::from(fm.clone())));
    g.set_aud_rows(AUD_MODEL.with(|am| ModelRc::from(am.clone())));
    g.set_aud_band_opts(ModelRc::new(VecModel::from(mixer::ABANDS.iter().map(|b| SharedString::from(b.1)).collect::<Vec<_>>())));
    g.set_txt_font_opts(ModelRc::new(VecModel::from(mixer::TFONTS.iter().map(|x| SharedString::from(*x)).collect::<Vec<_>>())));
    g.set_txt_anim_opts(ModelRc::new(VecModel::from(mixer::TANIM.iter().map(|x| SharedString::from(x.1)).collect::<Vec<_>>())));
    g.set_txt_bg_opts(ModelRc::new(VecModel::from(mixer::TBG.iter().map(|x| SharedString::from(x.1)).collect::<Vec<_>>())));
    g.set_txt_presets(ModelRc::new(VecModel::from(mixer::text_presets().iter().map(|x| SharedString::from(x.0)).collect::<Vec<_>>())));
    g.on_open_txt({
        let w = w.clone();
        move |i| {
            let Some(ui) = w.upgrade() else { return };
            let g = ui.global::<Mix>();
            if g.get_txt_ch() == i {
                g.set_txt_ch(-1);
            } else {
                g.set_fx_ch(-1);
                g.set_txt_ch(i);
                // il testo da scrivere si prende solo all'apertura: mentre si scrive non lo riporta indietro lo stato
                let t = MIX.with(|m| m.borrow().chans.get(i.max(0) as usize).and_then(|c| c.txt["t"].as_str().map(String::from)).unwrap_or_default());
                g.set_txt_text(t.into());
            }
            mix_refresh(&ui);
        }
    });
    let txt_send = |w: &slint::Weak<AppWindow>, keys: Value| {
        let Some(ui) = w.upgrade() else { return };
        let i = ui.global::<Mix>().get_txt_ch();
        if i >= 0 {
            mix_act(w, |m| m.set_txt(i as usize, keys));
        }
    };
    g.on_txt_edited({
        let w = w.clone();
        move |t| txt_send(&w, json!({ "t": t.as_str() }))
    });
    g.on_set_txt({
        let w = w.clone();
        move |k, v| txt_send(&w, json!({ k.as_str(): v.as_str() }))
    });
    g.on_set_txt_num({
        let w = w.clone();
        move |k, v| {
            let val = match k.as_str() {
                "anim" => json!(mixer::TANIM.get(v as usize).map(|x| x.0).unwrap_or("none")),
                "bg" => json!(mixer::TBG.get(v as usize).map(|x| x.0).unwrap_or("none")),
                "up" => json!(v > 0.5),
                "w" => json!(v as u32),
                _ => json!((v as f64 * 100.0).round() / 100.0),
            };
            txt_send(&w, json!({ k.as_str(): val }));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_txt_preset({
        let w = w.clone();
        move |k| {
            if let Some((_, keys)) = mixer::text_presets().get(k.max(0) as usize).cloned() {
                txt_send(&w, keys);
            }
        }
    });
    g.on_scene_hit({
        let w = w.clone();
        move |k| {
            mix_act(&w, |m| m.scene_hit(k.max(0) as usize));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_scene_rec_toggle({
        let w = w.clone();
        move || {
            mix_act(&w, |m| {
                m.scene_rec = !m.scene_rec;
                m.scene_clear = false;
                None
            })
        }
    });
    g.on_scene_clear_toggle({
        let w = w.clone();
        move || {
            mix_act(&w, |m| {
                m.scene_clear = !m.scene_clear;
                m.scene_rec = false;
                None
            })
        }
    });
    g.on_set_aud_src({
        let w = w.clone();
        move |k| {
            mix_act(&w, |m| {
                let src = mixer::audio_sources(&m.mics).get(k.max(0) as usize).map(|x| x.0.clone())?;
                m.set_audio("src", json!(src))
            });
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_set_audio({
        let w = w.clone();
        move |k, v| mix_act(&w, |m| m.set_audio(k.as_str(), json!((v as f64 * 1000.0).round() / 1000.0)))
    });
    g.on_set_aud_band({
        let w = w.clone();
        move |i, k, b| {
            mix_act(&w, |m| m.set_aud(i.max(0) as usize, k.max(0) as usize, Some(b.max(0) as usize), None));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_set_aud_amount({
        let w = w.clone();
        move |i, k, v| mix_act(&w, |m| m.set_aud(i.max(0) as usize, k.max(0) as usize, None, Some(v as f64)))
    });
    g.on_open_fx({
        let w = w.clone();
        move |i| {
            let Some(ui) = w.upgrade() else { return };
            let g = ui.global::<Mix>();
            g.set_fx_ch(if g.get_fx_ch() == i { -1 } else { i });
            g.set_txt_ch(-1);
            mix_refresh(&ui);
        }
    });
    g.on_set_fx({
        let w = w.clone();
        move |i, k, v| mix_act(&w, |m| if i == -2 { m.set_tl_fx(k.max(0) as usize, v as f64) } else { m.set_fx(i.max(0) as usize, k.max(0) as usize, v as f64) })
    });
    g.on_fx_reset({
        let w = w.clone();
        move |i| mix_act(&w, |m| if i == -2 { Some(m.tl_fx_reset()) } else { m.fx_reset(i.max(0) as usize) })
    });
    g.on_tl_fx_toggle({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.toggle_tl_fx()))
    });
    g.on_set_res({
        move |w, h| {
            APP.with(|a| a.borrow().send(json!({"cmd": "regia.model", "res": {"w": w, "h": h}})));
        }
    });
    g.on_set_fade({
        let w = w.clone();
        move |v| {
            mix_act(&w, |m| {
                m.fade_time = ((v as f64).clamp(0.0, 60.0) * 10.0).round() / 10.0;
                None
            })
        }
    });
    g.on_add_ch({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.count(m.chans.len() + 1)))
    });
    g.on_del_ch({
        let w = w.clone();
        move || {
            mix_act(&w, |m| Some(m.count(m.chans.len().saturating_sub(1))));
            THUMBS.with(|t| {
                let n = MIX.with(|m| m.borrow().chans.len());
                t.borrow_mut().retain(|k, _| *k < n);
            });
        }
    });
    g.on_blackout_off({
        let w = w.clone();
        move || mix_act(&w, |_| Some(json!({ "cmd": "blackout", "on": false })))
    });
    ui.on_mix_key({
        let w = w.clone();
        move |k| {
            if let Ok(n) = k.parse::<usize>() {
                mix_act(&w, |m| m.auto_ch(n.checked_sub(1)?));
            }
        }
    });
}

/// vista SHOW: tracce mostrate (luci in sola lettura, per sapere dove si e')
const SV_LANES: [&str; 3] = ["luci", "video", "vmotore"];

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
    /// miniature dei blocchi della vista SHOW (come l'app Show: show-native/src/link.rs Thumbs)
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

fn sv_callbacks(ui: &AppWindow, l: std::sync::Arc<link::Link>) {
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
fn sv_tick(ui: &AppWindow, l: &std::sync::Arc<link::Link>) {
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

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    let url = get("--ws").unwrap_or_else(|| "ws://127.0.0.1:8791".into());
    let bridge = get("--bridge").unwrap_or_else(|| "127.0.0.1:8080".into());
    let mqtt = get("--mqtt").unwrap_or_else(|| "127.0.0.1:11883".into());
    // renderer software: ridisegna solo le zone cambiate (come la Console Audio)
    if std::env::var_os("SLINT_BACKEND").is_none() {
        // SAFETY: all'avvio, prima di ogni altro thread
        unsafe { std::env::set_var("SLINT_BACKEND", "winit-software") };
    }
    let ui = AppWindow::new()?;
    ui.set_status("Collegamento al motore video...".into());
    let (tx, rx): (Sender<String>, Receiver<String>) = mpsc::channel();
    APP.with(|a| a.borrow_mut().tx = Some(tx));
    link(url, ui.as_weak(), rx);
    let w = ui.as_weak();
    ui.set_outs(OUT_MODEL.with(|m| ModelRc::from(m.clone())));
    ui.set_src_opts(SRC_OPTS.with(|m| ModelRc::from(m.clone())));
    ui.set_mon_opts(MON_OPTS.with(|m| ModelRc::from(m.clone())));
    let show_link = link::Link::start(&bridge, &mqtt, "gaia-regia");
    mix_callbacks(&ui, bridge);
    sv_callbacks(&ui, show_link.clone());
    let sv_timer = slint::Timer::default();
    sv_timer.start(slint::TimerMode::Repeated, Duration::from_millis(33), {
        let w = ui.as_weak();
        let l = show_link.clone();
        move || {
            if let Some(ui) = w.upgrade() {
                if ui.get_view() == 2 {
                    sv_tick(&ui, &l);
                }
            }
        }
    });

    ui.on_add_out({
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
    ui.on_del_out({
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
    ui.on_select({
        let w = w.clone();
        move |id| {
            act(&w, |a| {
                a.sel = Some(id as i64);
                a.rev += 1;
            })
        }
    });
    ui.on_rename(move |id, name| {
        // niente ridisegno dell'elenco: il campo si sta scrivendo
        APP.with(|a| {
            let mut a = a.borrow_mut();
            if let Some(o) = a.out_mut(id as i64) {
                o.name = name.chars().take(60).collect();
            }
            a.changed();
        });
    });
    ui.on_set_src({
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
    ui.on_set_mon({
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
    ui.on_split({
        let w = w.clone();
        move |n, ov| {
            act(&w, |a| split(a, n.clamp(2, 4) as usize, (ov as f64).clamp(0.0, 40.0)));
            if let Some(ui) = w.upgrade() {
                info(&ui, format!("Split su {n} uscite{}: scegli i monitor nell'elenco.", if ov > 0.0 { format!(", {ov}% di sovrapposizione con bordi sfumati") } else { String::new() }));
            }
        }
    });
    ui.on_identify({
        let w = w.clone();
        move || {
            act(&w, |a| {
                a.ident_until = Some(Instant::now() + Duration::from_secs(3));
                a.changed();
            });
            // dopo 3 s si rimanda senza la griglia
            let w2 = w.clone();
            timer_start("ident", slint::TimerMode::SingleShot, 3100, move || act(&w2, |a| a.changed()));
        }
    });
    ui.on_ed_pointer({
        let w = w.clone();
        move |kind, x, y| {
            let (x, y) = (x as f64, y as f64);
            let (ew, eh) = w.upgrade().map(|u| (u.get_ed_width() as f64, u.get_ed_height() as f64)).unwrap_or((1.0, 1.0));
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
    ui.on_ed_key({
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
    ui.on_set_mesh({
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
    ui.on_set_n({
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
    ui.on_toggle_show({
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
    ui.on_reset_corners({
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
    ui.on_reset_mesh({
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
    ui.on_rotate({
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
    ui.on_toggle_mirror({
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
    ui.on_num({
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

    // ogni 33 ms: modello al motore se cambiato, editor ridisegnato se serve; ogni secondo la
    // richiesta dell'anteprima della sorgente dell'uscita nell'editor
    let tick = slint::Timer::default();
    tick.start(slint::TimerMode::Repeated, Duration::from_millis(33), {
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            APP.with(|a| {
                let mut a = a.borrow_mut();
                if a.dirty && a.started && a.sent_at.elapsed() >= Duration::from_millis(33) {
                    let m = a.model();
                    a.send(m.clone());
                    a.last_sent = m["outputs"].to_string();
                    a.dirty = false;
                    a.sent_at = Instant::now();
                }
            });
            refresh_editor(&ui);
            draw_editor(&ui);
        }
    });
    // anteprime: nel mixer programma, bus e canali; nelle uscite la sorgente dell'uscita nell'editor.
    // Il motore tiene una sola richiesta per tutti: con la Regia web aperta si alternano
    let pv = slint::Timer::default();
    pv.start(slint::TimerMode::Repeated, Duration::from_millis(1000), {
        let w = w.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let mut want = serde_json::Map::new();
            if ui.get_view() == 0 {
                want.insert("pgm".into(), json!([15, 640]));
                want.insert("A".into(), json!([8, 400]));
                want.insert("B".into(), json!([8, 400]));
                // canali: non video dal vivo ma un fermo immagine, chiesto quando cambia la sorgente
                // e ogni SNAP_EVERY (costa al motore e alla scheda video, condivisa con TouchDesigner)
                // la chiave e' sorgente + effetti: cambiati gli effetti si rifa' il fermo immagine
                let srcs: Vec<String> = MIX.with(|m| m.borrow().chans.iter().map(|c| format!("{}|{:?}", c.src, c.fx)).collect());
                for (i, src) in srcs.into_iter().enumerate() {
                    let due = SNAPS.with(|s| s.borrow().get(&i).is_none_or(|(got, at)| *got != src || at.elapsed() >= SNAP_EVERY));
                    if due {
                        want.insert(format!("c{i}"), json!([2, 256]));
                        SNAP_ASK.with(|a| a.borrow_mut().insert(i, src));
                    }
                }
            }
            APP.with(|a| {
                let a = a.borrow();
                if ui.get_view() == 1 {
                    let src = a.sel.and_then(|id| a.out(id)).map(|o| o.src.clone()).unwrap_or_else(|| "pgm".into());
                    want.insert(src, json!([12, 640]));
                }
                a.send(json!({"cmd": "preview", "from": "regia-nativa", "want": want}));
            })
        }
    });

    ui.on_view_changed({
        let w = w.clone();
        move |_| {
            if let Some(ui) = w.upgrade() {
                APP.with(|a| a.borrow_mut().rev += 1);
                draw_editor(&ui);
            }
        }
    });
    ui.invoke_focus_mixer();
    if !args.iter().any(|a| a == "--finestra") {
        let w2 = w.clone();
        timer_start("max", slint::TimerMode::SingleShot, 150, move || {
            if let Some(ui) = w2.upgrade() {
                ui.window().set_maximized(true);
            }
        });
    }
    ui.run()
}
