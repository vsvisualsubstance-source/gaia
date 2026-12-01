//! gaia-console: Console Audio nativa (pilota Slint, 1/12/2026; docs/console-nativa.md).
//!
//! Comanda il motore audio (gaia-audio, ws://127.0.0.1:8790) con gli stessi comandi della Console
//! della Plancia e mostra il suo stato (15 volte al secondo). Non suona niente: se si chiude, la
//! musica continua. Titoli e forme d'onda vengono dalla cache delle analisi del motore.
//!
//!   gaia-console [--ws ws://127.0.0.1:8790] [--cache C:\gaia\audio-engine\cache]
//!                [--bridge ws://127.0.0.1:8080/ | off] [--finestra = non ingrandita]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod library;

use library::Track;
use serde_json::{Value, json};
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

slint::include_modules!();

const WAVE_W: usize = 800;
const WAVE_H: usize = 40;
const LETTERS: [&str; 2] = ["A", "B"];
/// escursione del fader del tempo (come la Plancia, AU_RANGES)
const RANGES: [f64; 3] = [0.08, 0.16, 0.5];
/// zoom del dettaglio: secondi VERI visibili (come la Plancia, AU_ZOOMS)
const ZOOMS: [f64; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
const ZOOM_HOME: usize = 3;
const HEAD: [[u8; 3]; 2] = [[62, 166, 255], [255, 122, 62]];

fn deck_index(d: &str) -> usize {
    if d == "B" { 1 } else { 0 }
}

/// stato di un deck pronto per l'interfaccia (passa fra thread: niente tipi di Slint)
#[derive(Default)]
struct Deck {
    /// id della traccia caricata e BPM a tempo attuale (per la libreria: deck e BPM vicini)
    id: String,
    bpm_now: f64,
    loaded: bool,
    title: String,
    artist: String,
    bpm: String,
    time: String,
    remain: String,
    frac: f32,
    cue_frac: f32,
    playing: bool,
    sync: bool,
    master: bool,
    keylock: bool,
    snap: bool,
    tempo: f32,
    tempo_text: String,
    range: f64,
    trim_ms: f64,
    hot: Vec<bool>,
    hot_frac: Vec<f32>,
    ending: bool,
    grid_ok: bool,
    track_bpm: String,
    /// traccia cambiata: Some(None) = deck vuoto, Some(Some(..)) = forme d'onda e griglia nuove
    data: Option<Option<Arc<library::Loaded>>>,
    /// per il dettaglio che scorre: posizione e velocita' del motore, cue e hot cue in secondi
    pos: f64,
    rate: f64,
    cue: f64,
    hot_t: Vec<f64>,
    scrub: bool,
}

#[derive(Default)]
struct Strip {
    gain: f32,
    hi: f32,
    mid: f32,
    lo: f32,
    filter: f32,
    fader: f32,
    cue: bool,
    meter: f32,
}

#[derive(Default)]
struct View {
    decks: [Deck; 2],
    strips: [Strip; 2],
    xfader: f32,
    master: f32,
    cue_mix: f32,
    cue_level: f32,
    meter_l: f32,
    meter_r: f32,
    limiter: String,
    line: Option<(f32, bool, f32)>,
    /// copia del mix in rete: acceso, senza errori, livello
    net: Option<(bool, bool, f32)>,
    /// sorgente delle luci: rete scelta, rete in uso (viva), livello
    lights: Option<(bool, bool, f32)>,
    status: String,
}

fn mmss(s: f64) -> String {
    let s = s.max(0.0);
    format!("{}:{:02}.{}", (s / 60.0) as u64, (s % 60.0) as u64, ((s * 10.0) % 10.0) as u64)
}

/// traccia caricata su un deck: dati della cache (si rilegge solo quando cambia)
struct Cur {
    id: String,
    data: Arc<library::Loaded>,
}

fn deck_view(s: &Value, master: bool, cache: &std::path::Path, loaded: &mut Option<Cur>, seconds: &mut f64) -> Deck {
    let mut d = Deck { master, hot: vec![false; 8], hot_frac: vec![-1.0; 8], ..Default::default() };
    let id = s["track"].as_str().unwrap_or("");
    if loaded.as_ref().map(|l| l.id.as_str()) != Some(id) {
        // traccia cambiata (o griglia corretta): titolo, forme d'onda e griglia dalla cache
        *loaded = library::read(cache, id).map(|l| Cur { id: id.to_string(), data: Arc::new(l) });
        d.data = Some(loaded.as_ref().map(|c| c.data.clone()));
    }
    let pos = s["pos"].as_f64().unwrap_or(0.0);
    let rate = s["rate"].as_f64().unwrap_or(1.0);
    d.pos = pos;
    d.rate = rate;
    d.cue = s["cue"].as_f64().unwrap_or(0.0);
    d.hot_t = s["hot"].as_array().map(|h| h.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    d.playing = s["playing"].as_bool().unwrap_or(false);
    d.sync = s["sync"].as_bool().unwrap_or(false);
    d.keylock = s["keylock"].as_bool().unwrap_or(false);
    d.snap = s["snap"].as_bool().unwrap_or(true);
    d.scrub = s["scrub"].as_bool().unwrap_or(false);
    d.tempo = s["tempo"].as_f64().unwrap_or(0.0) as f32;
    d.range = s["range"].as_f64().unwrap_or(0.08);
    d.trim_ms = s["trim_ms"].as_f64().unwrap_or(0.0);
    d.tempo_text = format!("{:+.2} %", (rate - 1.0) * 100.0);
    *seconds = 0.0;
    if let Some(l) = loaded.as_ref().map(|c| &c.data) {
        let secs = l.track.seconds.max(0.001);
        *seconds = secs;
        d.loaded = true;
        d.id = l.track.id.clone();
        d.bpm_now = l.track.bpm * rate;
        d.title = l.track.title.clone();
        d.artist = l.track.artist.clone();
        d.grid_ok = l.grid_ok;
        d.bpm = if l.track.bpm > 0.0 { format!("{:.1}", l.track.bpm * rate) } else { "—".into() };
        d.track_bpm = if l.track.bpm > 0.0 { format!("{:.2}", l.track.bpm) } else { String::new() };
        d.time = mmss(pos);
        // tempo che manca, alla velocita' attuale (come la Plancia)
        d.remain = format!("-{}", mmss((secs - pos) / rate.max(0.1)));
        d.ending = (secs - pos) / rate.max(0.1) < 30.0;
        d.frac = (pos / secs).clamp(0.0, 1.0) as f32;
        d.cue_frac = (d.cue / secs).clamp(0.0, 1.0) as f32;
        if let Some(h) = s["hot"].as_array() {
            for (i, x) in h.iter().take(8).enumerate() {
                if let Some(t) = x.as_f64() {
                    d.hot[i] = true;
                    d.hot_frac[i] = (t / secs).clamp(0.0, 1.0) as f32;
                }
            }
        }
    }
    d
}

fn strip_view(s: &Value) -> Strip {
    let f = |k: &str, d: f64| s[k].as_f64().unwrap_or(d) as f32;
    Strip { gain: f("gain", 1.0), hi: f("hi", 0.0), mid: f("mid", 0.0), lo: f("lo", 0.0), filter: f("filter", 0.0), fader: f("fader", 1.0), cue: s["cue"].as_bool().unwrap_or(false), meter: f("meter", 0.0) }
}

fn view_of(s: &Value, cache: &std::path::Path, loaded: &mut [Option<Cur>; 2], seconds: &mut [f64; 2]) -> View {
    let m = s["master"].as_str().unwrap_or("A");
    let mix = &s["mix"];
    let f = |v: &Value, d: f64| v.as_f64().unwrap_or(d) as f32;
    let out = s["outputs"].get(0);
    let status = match out {
        Some(o) => format!("Motore audio · {} · {:.0} kHz{}", o["device"].as_str().unwrap_or("?"), o["rate"].as_f64().unwrap_or(0.0) / 1000.0,
            if o["ok"].as_bool() == Some(false) { format!(" · {}", o["error"].as_str().unwrap_or("uscita in errore")) } else { String::new() }),
        None => "Motore audio collegato".into(),
    };
    let [la, lb] = loaded;
    let [sa, sb] = seconds;
    View {
        decks: [deck_view(&s["decks"]["A"], m == "A", cache, la, sa), deck_view(&s["decks"]["B"], m == "B", cache, lb, sb)],
        strips: [strip_view(&mix["A"]), strip_view(&mix["B"])],
        xfader: f(&mix["xfader"], 0.0),
        master: f(&mix["master"], 0.9),
        cue_mix: f(&mix["cue_mix"], 0.5),
        cue_level: f(&mix["cue_level"], 0.8),
        meter_l: f(&s["meters"]["master_l"], 0.0),
        meter_r: f(&s["meters"]["master_r"], 0.0),
        limiter: match s["meters"]["limiter_db"].as_f64() {
            Some(db) if db < -0.1 => format!("LIM {db:.1} dB"),
            _ => String::new(),
        },
        line: mix["line"].is_object().then(|| (f(&mix["line"]["fader"], 0.8), mix["line"]["on"].as_bool().unwrap_or(true), f(&mix["line"]["meter"], 0.0))),
        net: s["outputs"].as_array().and_then(|a| a.iter().find(|o| o["role"] == "network")).map(|o| (o["on"].as_bool().unwrap_or(false), o["ok"].as_bool() != Some(false), f(&o["level"], 0.0))),
        lights: s["inputs"].as_array().and_then(|a| a.iter().find(|o| o["role"] == "lights_in")).map(|o| (o["source"] == "net", o["using"] == "net", f(&o["level"], 0.0))),
        status,
    }
}

/// quello che serve al thread dell'interfaccia per disegnare il dettaglio a 60 fps
struct Render {
    data: Option<Arc<library::Loaded>>,
    overview: Image,
    /// ultima posizione del motore, quando e' arrivata, a che velocita'
    pos: f64,
    rate: f64,
    playing: bool,
    at: Instant,
    /// posizione mostrata: segue quella stimata senza scatti (gli stati arrivano a intervalli irregolari)
    disp: f64,
    last_frame: Instant,
    cue: f64,
    hot: Vec<f64>,
    zoom: usize,
    trim_ms: f64,
    /// trascinamento del dettaglio: posizione di partenza e ultima mandata
    scrub: Option<(f64, f64)>,
    /// ultimo disegno: (pixel della testina, zoom, larghezza, altezza, versione, tacche); uguale = non si ridisegna
    drawn: Option<(i64, usize, usize, usize, u64, i64)>,
    /// cambia con traccia, cue e hot cue: obbliga a ridisegnare
    rev: u64,
    /// fase mostrata (smorzata, come la lancetta della Plancia)
    ph_show: Option<f64>,
    /// battiti battuti con TAP (correzione della griglia)
    taps: Vec<Instant>,
}

impl Render {
    fn new() -> Self {
        let now = Instant::now();
        Render { data: None, overview: Image::default(), pos: 0.0, rate: 1.0, playing: false, at: now, disp: 0.0, last_frame: now, cue: 0.0, hot: Vec::new(), zoom: ZOOM_HOME, trim_ms: 0.0, scrub: None, drawn: None, rev: 0, ph_show: None, taps: Vec::new() }
    }
    /// posizione adesso secondo il motore: l'ultima piu' il tempo passato, se suona
    fn target(&self) -> f64 {
        if let Some((_, p)) = self.scrub {
            return p;
        }
        if self.playing { self.pos + self.at.elapsed().as_secs_f64().min(0.25) * self.rate } else { self.pos }
    }
    /// un passo della posizione mostrata: avanza alla velocita' del deck e corregge piano lo scarto
    fn step(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        let target = self.target();
        if !self.playing || self.scrub.is_some() {
            self.disp = target;
            return;
        }
        let pred = self.disp + dt * self.rate;
        let err = target - pred;
        self.disp = if err.abs() > 0.08 { target } else { pred + err * 0.1 };
    }
    fn period(&self) -> Option<f64> {
        self.data.as_ref().filter(|l| l.track.bpm > 0.0).map(|l| 60.0 / l.track.bpm)
    }
    fn grid_ok(&self) -> bool {
        self.data.as_ref().is_some_and(|l| l.grid_ok && l.track.bpm > 0.0)
    }
    /// battito nella battuta (0-3) alla testina; -1 senza griglia
    fn beat_in_bar(&self) -> i32 {
        match (self.period(), &self.data) {
            (Some(p), Some(l)) if self.grid_ok() => (((self.disp - l.first_beat) / p + 1e-6).floor() as i64).rem_euclid(4) as i32,
            _ => -1,
        }
    }
}

/// scarto di fase vero dall'altro deck in onda, in ms di traccia (+ = questo deck in anticipo),
/// come la Plancia (auPhaseMs): anche a tempo meta'/doppio. None = niente da confrontare
fn phase_ms(d: &Render, m: &Render) -> Option<f64> {
    if !d.playing || !m.playing || !d.grid_ok() || !m.grid_ok() {
        return None;
    }
    let (ld, lm) = (d.data.as_ref()?, m.data.as_ref()?);
    let (pd, pm) = (60.0 / ld.track.bpm, 60.0 / lm.track.bpm);
    let f = (lm.track.bpm * m.rate) / (ld.track.bpm * d.rate).max(1e-9);
    let f = [0.5, 1.0, 2.0].into_iter().fold(1.0f64, |a, b| if (b - f).abs() < (a - f).abs() { b } else { a });
    let mut g = (m.disp - lm.first_beat) / pm / f - (d.disp - ld.first_beat) / pd;
    g -= g.round();
    Some(-g * pd * 1000.0)
}

thread_local! {
    /// stato del disegno dei deck, nel thread dell'interfaccia (Image non passa fra thread)
    static RENDER: RefCell<[Render; 2]> = RefCell::new([Render::new(), Render::new()]);
    /// timer dei pulsanti tenuti premuti (fase fine che ripete, hot cue lungo = cancella, rotella)
    static TIMERS: RefCell<HashMap<String, slint::Timer>> = RefCell::new(HashMap::new());
    /// hot cue gia' cancellati dalla pressione lunga: al rilascio non si salta
    static FIRED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// liste degli hot cue dei deck: sempre le stesse, si cambiano solo i valori. Una lista nuova a
    /// ogni stato ricreava i pulsanti sotto il dito (15 volte al secondo) e la pressione lunga non finiva mai
    static HOT_MODELS: [(Rc<VecModel<bool>>, Rc<VecModel<f32>>); 2] = std::array::from_fn(|_| (Rc::new(VecModel::from(vec![false; 8])), Rc::new(VecModel::from(vec![-1.0f32; 8]))));
    /// libreria e i suoi filtri, nel thread dell'interfaccia
    static LIB: RefCell<Lib> = RefCell::new(Lib::default());
}

fn img(px: &[u8], w: usize, h: usize) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(px, w as u32, h as u32))
}

/// un frame: posizioni mostrate, fase, dettaglio dei due deck (solo se si e' mosso qualcosa)
fn frame(ui: &AppWindow) {
    let scale = ui.window().scale_factor();
    let w = ((ui.get_detail_width() * scale) as usize).clamp(64, 4096);
    let h = ((ui.get_detail_height() * scale) as usize).clamp(16, 400);
    RENDER.with(|r| {
        let mut r = r.borrow_mut();
        r[0].step();
        r[1].step();
        let raw = [phase_ms(&r[0], &r[1]), phase_ms(&r[1], &r[0])];
        let beats = [r[0].beat_in_bar(), r[1].beat_in_bar()];
        for k in 0..2 {
            // lancetta della fase smorzata (salti oltre 15 ms: subito)
            let ph = raw[k].map(|v| match r[k].ph_show {
                Some(s) if (v - s).abs() <= 15.0 => s + (v - s) * 0.2,
                _ => v,
            });
            r[k].ph_show = ph;
            let o = 1 - k;
            let pv = PhaseView {
                valid: ph.is_some(),
                ms: ph.unwrap_or(0.0) as f32,
                beat: beats[k],
                other_beat: if r[o].playing { beats[o] } else { -1 },
                playing: r[k].playing,
            };
            if k == 0 { ui.set_phase_a(pv) } else { ui.set_phase_b(pv) }
        }
        for k in 0..2 {
            let d = &r[k];
            let span = ZOOMS[d.zoom] * d.rate.max(0.1); // secondi di traccia = secondi veri x velocita'
            let ticks = r[k].ph_show.map(|ms| ms / 1000.0);
            let key = ((d.disp * w as f64 / span).round() as i64, d.zoom, w, h, d.rev, ticks.map(|t| (t * 2000.0) as i64).unwrap_or(i64::MIN));
            if d.drawn == Some(key) {
                continue;
            }
            let image = match &d.data {
                Some(l) => {
                    let c = library::DetailCtx { l, pos: d.disp, span, bpm: l.track.bpm, cue: d.cue, hot: &d.hot, head: HEAD[k], ticks };
                    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
                    library::detail_into(&c, w, h, buf.make_mut_bytes());
                    Image::from_rgba8(buf)
                }
                None => Image::default(),
            };
            r[k].drawn = Some(key);
            if k == 0 { ui.set_detail_a(image) } else { ui.set_detail_b(image) }
        }
    });
}

/// aggiorna le liste fisse degli hot cue (solo le righe cambiate) e le restituisce
fn hot_model(k: usize, hot: &[bool], frac: &[f32]) -> (ModelRc<bool>, ModelRc<f32>) {
    use slint::Model;
    HOT_MODELS.with(|m| {
        let (h, f) = &m[k];
        for i in 0..8 {
            let (a, b) = (hot.get(i).copied().unwrap_or(false), frac.get(i).copied().unwrap_or(-1.0));
            if h.row_data(i) != Some(a) {
                h.set_row_data(i, a);
            }
            if f.row_data(i) != Some(b) {
                f.set_row_data(i, b);
            }
        }
        (ModelRc::from(h.clone()), ModelRc::from(f.clone()))
    })
}

fn apply(ui: &AppWindow, v: View) {
    // libreria: deck caricati e BPM del master (si ricostruisce solo se cambiano)
    let ids = [v.decks[0].id.clone(), v.decks[1].id.clone()];
    let mb = v.decks.iter().find(|d| d.master && d.loaded).map(|d| (d.bpm_now * 10.0).round() / 10.0).unwrap_or(0.0);
    let changed = LIB.with(|l| {
        let mut l = l.borrow_mut();
        let c = l.decks != ids || (l.master_bpm - mb).abs() > 0.05;
        l.decks = ids;
        l.master_bpm = mb;
        c
    });
    if changed {
        lib_refresh(ui);
    }
    let mut ds = v.decks.into_iter();
    for k in 0..2 {
        let d = ds.next().unwrap_or_default();
        let wave = RENDER.with(|r| {
            let mut r = r.borrow_mut();
            let rd = &mut r[k];
            if d.cue != rd.cue || d.hot_t != rd.hot {
                rd.rev += 1;
            }
            if let Some(data) = &d.data {
                rd.rev += 1;
                rd.data = data.clone();
                rd.ph_show = None;
                rd.overview = match data {
                    Some(l) => img(&library::overview_rgba(l, WAVE_W, WAVE_H, HEAD[k]), WAVE_W, WAVE_H),
                    None => Image::default(),
                };
            }
            rd.pos = d.pos;
            rd.rate = d.rate;
            rd.playing = d.playing && !d.scrub;
            rd.at = Instant::now();
            rd.cue = d.cue;
            rd.hot = d.hot_t.clone();
            rd.trim_ms = d.trim_ms;
            rd.overview.clone()
        });
        let range_i = RANGES.iter().position(|r| (r - d.range).abs() < 1e-3).unwrap_or(0);
        let dv = DeckView {
            loaded: d.loaded,
            title: d.title.into(),
            artist: d.artist.into(),
            bpm: d.bpm.into(),
            time: d.time.into(),
            remain: d.remain.into(),
            frac: d.frac,
            cue_frac: d.cue_frac,
            playing: d.playing,
            sync: d.sync,
            master: d.master,
            keylock: d.keylock,
            snap: d.snap,
            tempo: d.tempo,
            tempo_text: d.tempo_text.into(),
            range_text: format!("±{}%", (RANGES[range_i] * 100.0).round()).into(),
            trim_text: format!("FINE {}{} ms", if d.trim_ms > 0.0 { "+" } else if d.trim_ms < 0.0 { "−" } else { "" }, d.trim_ms.abs().round()).into(),
            trim_on: d.trim_ms.abs() >= 0.5,
            grid_ok: d.grid_ok,
            track_bpm: d.track_bpm.into(),
            hot: hot_model(k, &d.hot, &d.hot_frac).0,
            hot_frac: hot_model(k, &d.hot, &d.hot_frac).1,
            wave,
            ending: d.ending,
        };
        if k == 0 { ui.set_deck_a(dv) } else { ui.set_deck_b(dv) }
    }
    for (k, s) in v.strips.iter().enumerate() {
        let sv = StripView { gain: s.gain, hi: s.hi, mid: s.mid, lo: s.lo, filter: s.filter, fader: s.fader, cue: s.cue, meter: s.meter };
        if k == 0 { ui.set_strip_a(sv) } else { ui.set_strip_b(sv) }
    }
    ui.set_xfader(v.xfader);
    ui.set_master(v.master);
    ui.set_cue_mix(v.cue_mix);
    ui.set_cue_level(v.cue_level);
    ui.set_meter_l(v.meter_l);
    ui.set_meter_r(v.meter_r);
    ui.set_limiter(v.limiter.into());
    ui.set_has_line(v.line.is_some());
    if let Some((f, on, m)) = v.line {
        ui.set_line_fader(f);
        ui.set_line_on(on);
        ui.set_line_meter(m);
    }
    ui.set_has_vban(v.net.is_some());
    if let Some((on, ok, lv)) = v.net {
        ui.set_vban_on(on);
        ui.set_vban_ok(ok);
        ui.set_vban_level(lv);
    }
    ui.set_has_lights(v.lights.is_some());
    if let Some((net, live, lv)) = v.lights {
        ui.set_lights_net(net);
        ui.set_lights_live(live);
        ui.set_lights_level(lv);
    }
    ui.set_status(v.status.into());
    ui.set_connected(true);
}

thread_local! {
    /// chi comanda i deck: stato dell'autoplay (audio_auto) e timeline AUDIO accesa (audio_tl), dal bridge
    static MODE: RefCell<(Value, bool)> = const { RefCell::new((Value::Null, false)) };
    /// traccia AUDIO della timeline dello show (layout.audioTimeline del layout condiviso) e
    /// conferma in attesa: modalita' chiesta col primo tocco e quando
    static TL_DOC: RefCell<(Value, Option<(String, Instant)>, u64)> = const { RefCell::new((Value::Null, None, 0)) };
    /// schede del motore (audio_devices): elenchi mostrati nelle tendine
    static DEVS: RefCell<(Vec<String>, Vec<String>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

const NO_DEVICE: &str = "(nessuna)";

/// modalita' e testo dell'autoplay
fn mode_refresh(ui: &AppWindow) {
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
fn devices_set(ui: &AppWindow, v: &Value) {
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

/// thread del collegamento: riceve lo stato, manda i comandi, si ricollega da solo ogni 2 s
fn link(url: String, cache: PathBuf, ui: slint::Weak<AppWindow>, rx: Receiver<String>, seconds: Arc<Mutex<[f64; 2]>>) {
    std::thread::Builder::new()
        .name("motore audio".into())
        .spawn(move || {
            let mut err_at: Option<Instant> = None;
            loop {
                if let Ok((mut ws, _)) = tungstenite::connect(&url) {
                    if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_mut() {
                        // lettura breve: i comandi (scrub, nudge) partono entro pochi ms
                        let _ = s.set_read_timeout(Some(Duration::from_millis(3)));
                        let _ = s.set_nodelay(true);
                    }
                    // a ogni collegamento si rileggono titoli e forme d'onda
                    let mut loaded: [Option<Cur>; 2] = [None, None];
                    loop {
                        let mut dead = false;
                        while let Ok(c) = rx.try_recv() {
                            if ws.send(tungstenite::Message::text(c)).is_err() {
                                dead = true;
                                break;
                            }
                        }
                        if dead {
                            break;
                        }
                        match ws.read() {
                            Ok(tungstenite::Message::Text(t)) => {
                                let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
                                match v["type"].as_str() {
                                    Some("audio_state") => {
                                        let mut secs = [0.0; 2];
                                        let view = view_of(&v, &cache, &mut loaded, &mut secs);
                                        if let Ok(mut s) = seconds.lock() {
                                            *s = secs;
                                        }
                                        let clear = err_at.is_some_and(|t| t.elapsed() > Duration::from_secs(8));
                                        if clear {
                                            err_at = None;
                                        }
                                        let _ = ui.upgrade_in_event_loop(move |ui| {
                                            apply(&ui, view);
                                            if clear {
                                                ui.set_error(SharedString::new());
                                            }
                                        });
                                    }
                                    Some("audio_devices") => {
                                        let _ = ui.upgrade_in_event_loop(move |ui| devices_set(&ui, &v));
                                    }
                                    // griglia corretta e salvata nella cache: la traccia si rilegge
                                    Some("audio_grid") => {
                                        let id = v["id"].as_str().unwrap_or("");
                                        for l in loaded.iter_mut() {
                                            if l.as_ref().is_some_and(|c| c.id == id) {
                                                *l = None;
                                            }
                                        }
                                    }
                                    Some("audio_error") => {
                                        let m = v["message"].as_str().unwrap_or("").to_string();
                                        err_at = Some(Instant::now());
                                        let _ = ui.upgrade_in_event_loop(move |ui| ui.set_error(m.into()));
                                    }
                                    _ => {}
                                }
                            }
                            Ok(_) => {}
                            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                            Err(_) => break,
                        }
                    }
                }
                let _ = ui.upgrade_in_event_loop(|ui| {
                    ui.set_connected(false);
                    ui.set_status("Motore audio non collegato: riprovo ogni 2 s".into());
                });
                // i comandi dati da scollegati non partono dopo: si scartano
                while rx.try_recv().is_ok() {}
                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .expect("thread motore audio");
}

fn default_cache() -> PathBuf {
    if let Ok(c) = std::env::var("GAIA_AUDIO_CACHE") {
        return PathBuf::from(c);
    }
    // eseguibile in console-native/target/release: la cache del motore e' in audio-engine/cache
    std::env::current_exe()
        .ok()
        .and_then(|e| Some(e.parent()?.parent()?.parent()?.parent()?.join("audio-engine").join("cache")))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from(r"C:\gaia\audio-engine\cache"))
}

/// libreria: tracce, filtri, ordine, playlist e quello che arriva da motore e bridge
struct Lib {
    all: Vec<Track>,
    q: String,
    /// "" = tutte le cartelle
    folder: String,
    sort: String,
    up: bool,
    hide_played: bool,
    played: HashSet<String>,
    /// tracce sui deck A e B
    decks: [String; 2],
    /// BPM a tempo attuale del deck master (0 = nessuno)
    master_bpm: f64,
    model: Rc<VecModel<TrackRow>>,
    /// playlist del bridge (come le salva: {id, name, tracks, updated, folder?})
    playlists: Vec<Value>,
    /// playlist mostrata ("" = tutta la libreria) e destinazione del +
    view: String,
    target: String,
    /// cartelle musica (/api/audio/roots) e stato dell'analisi (audio_analyze)
    roots: Vec<Value>,
    analyze: Value,
    /// per mandare messaggi al bridge
    btx: Option<Sender<String>>,
    /// indirizzo http del bridge (127.0.0.1:8080), per sfogliare le cartelle
    host: String,
}

impl Default for Lib {
    fn default() -> Self {
        Lib {
            all: Vec::new(),
            q: String::new(),
            folder: String::new(),
            sort: "folder".into(),
            up: true,
            hide_played: false,
            played: HashSet::new(),
            decks: Default::default(),
            master_bpm: 0.0,
            model: Rc::new(VecModel::default()),
            playlists: Vec::new(),
            view: String::new(),
            target: String::new(),
            roots: Vec::new(),
            analyze: Value::Null,
            btx: None,
            host: String::new(),
        }
    }
}

const ALL_FOLDERS: &str = "Tutte le cartelle";
const ALL_TRACKS: &str = "Tutta la libreria";

/// BPM vicino al master: entro il 6 %, anche a meta' o al doppio
fn bpm_near(bpm: f64, master: f64) -> bool {
    bpm > 0.0 && master > 0.0 && [0.5, 1.0, 2.0].iter().any(|f| ((bpm * f) / master - 1.0).abs() <= 0.06)
}

fn pl_tracks(p: &Value) -> Vec<String> {
    p["tracks"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// ora in formato ISO (UTC), come le salva la Plancia
fn iso_now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (s.div_euclid(86400), s.rem_euclid(86400));
    // giorni dal 1970 -> data (algoritmo di Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z", rem / 3600, (rem / 60) % 60, rem % 60)
}

fn new_pl_id() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("pl-{:x}", n ^ (std::process::id() as u128) << 64)
}

impl Lib {
    fn playlist(&self, id: &str) -> Option<&Value> {
        self.playlists.iter().find(|p| p["id"] == id)
    }

    fn row(&self, t: &Track, pl_index: i32) -> TrackRow {
        let deck: String = LETTERS.iter().zip(&self.decks).filter(|(_, id)| **id == t.id).map(|(l, _)| *l).collect();
        TrackRow {
            id: t.id.clone().into(),
            title: t.title.clone().into(),
            artist: t.artist.clone().into(),
            bpm: if t.bpm > 0.0 { format!("{:.1}", t.bpm).into() } else { "".into() },
            len: if t.seconds > 0.0 { format!("{}:{:02}", (t.seconds / 60.0) as u64, (t.seconds % 60.0) as u64).into() } else { "".into() },
            folder: t.folder.clone().into(),
            played: self.played.contains(&t.id),
            deck: deck.into(),
            near: bpm_near(t.bpm, self.master_bpm),
            pl_index,
            missing: t.offline,
        }
    }

    fn rows(&self) -> Vec<TrackRow> {
        // playlist: nel suo ordine; i brani tolti dalla libreria restano visibili (da togliere)
        if let Some(p) = self.playlist(&self.view) {
            let by: HashMap<&str, &Track> = self.all.iter().map(|t| (t.id.as_str(), t)).collect();
            return pl_tracks(p)
                .iter()
                .enumerate()
                .filter_map(|(i, id)| {
                    let t = by.get(id.as_str()).map(|t| (*t).clone()).unwrap_or_else(|| Track { id: id.clone(), title: "(brano non più in libreria)".into(), offline: true, ..Default::default() });
                    library::matches(&t, &self.q).then(|| self.row(&t, i as i32))
                })
                .collect();
        }
        let mut list: Vec<&Track> = self
            .all
            .iter()
            .filter(|t| (self.folder.is_empty() || t.folder == self.folder) && library::matches(t, &self.q) && !(self.hide_played && self.played.contains(&t.id)))
            .collect();
        let key = |t: &Track| -> (f64, String) {
            match self.sort.as_str() {
                "bpm" => (t.bpm, String::new()),
                "seconds" => (t.seconds, String::new()),
                "artist" => (0.0, format!("{}\u{1}{}", t.artist.to_lowercase(), t.title.to_lowercase())),
                "title" => (0.0, t.title.to_lowercase()),
                _ => (0.0, format!("{}\u{1}{}", t.folder.to_lowercase(), t.title.to_lowercase())),
            }
        };
        list.sort_by(|a, b| {
            let (x, y) = (key(a), key(b));
            let o = x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal).then(x.1.cmp(&y.1));
            if self.up { o } else { o.reverse() }
        });
        list.into_iter().take(3000).map(|t| self.row(t, -1)).collect()
    }

    /// brani di una cartella (anche le sottocartelle), nell'ordine dei file (come la Plancia)
    fn folder_tracks(&self, f: &str) -> Vec<String> {
        let mut v: Vec<&Track> = self.all.iter().filter(|t| t.folder == f || t.folder.starts_with(&format!("{f}/"))).collect();
        v.sort_by_key(|t| t.path.to_lowercase());
        v.into_iter().map(|t| t.id.clone()).collect()
    }

    /// percorso vero di una cartella della libreria (relativa alla musica principale o gia' assoluta)
    fn folder_abs(&self, f: &str) -> String {
        if f.contains(':') || f.starts_with("\\\\") {
            return f.replace('/', "\\");
        }
        let main = self.roots.iter().find(|r| r["main"].as_bool() == Some(true)).and_then(|r| r["path"].as_str()).unwrap_or("");
        format!("{}\\{}", main.trim_end_matches('\\'), f.replace('/', "\\"))
    }

    fn send(&self, v: Value) {
        if let Some(tx) = &self.btx {
            let _ = tx.send(v.to_string());
        }
    }

    /// salva le playlist sul bridge (le rimanda a tutti, Plancia compresa) e le tiene subito qui
    fn save_playlists(&mut self, list: Vec<Value>) {
        self.playlists = list;
        self.send(json!({"type": "audio_playlists_set", "playlists": self.playlists}));
    }

    /// cambia la playlist `id` con `f`
    fn edit_playlist(&mut self, id: &str, f: impl FnOnce(&mut Value)) {
        let mut list = self.playlists.clone();
        if let Some(p) = list.iter_mut().find(|p| p["id"] == id) {
            f(p);
            p["updated"] = json!(iso_now());
            self.save_playlists(list);
        }
    }

    fn analyze_text(&self) -> (String, f32, bool) {
        let a = &self.analyze;
        let running = a["running"].as_bool().unwrap_or(false);
        let n = a["n"].as_u64().unwrap_or(0);
        let tot = a["tot"].as_u64().unwrap_or(0);
        let short = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_string();
        let folder = a["file"].as_str().map(String::from).unwrap_or_else(|| short(a["folder"].as_str().unwrap_or("")));
        if running {
            let txt = format!(
                "ANALISI {n}/{} · {}: {} nuovi, {} già fatti{}{}",
                if tot > 0 { tot.to_string() } else { "…".into() },
                folder,
                a["analyzed"].as_u64().unwrap_or(0),
                a["cached"].as_u64().unwrap_or(0),
                match a["failed"].as_u64().unwrap_or(0) { 0 => String::new(), f => format!(", {f} errori") },
                a["last"].as_str().filter(|l| !l.is_empty()).map(|l| format!(" · {l}")).unwrap_or_default()
            );
            (txt, if tot > 0 { n as f32 / tot as f32 } else { 0.0 }, true)
        } else if a["finished"].is_number() {
            let txt = format!(
                "Ultima analisi ({}): {} nuovi, {} già fatti, {} errori{}{}",
                folder,
                a["analyzed"].as_u64().unwrap_or(0),
                a["cached"].as_u64().unwrap_or(0),
                a["failed"].as_u64().unwrap_or(0),
                if a["stopped"].as_bool() == Some(true) { " · fermata" } else { "" },
                a["error"].as_str().map(|e| format!(" · {e}")).unwrap_or_default()
            );
            (txt, 1.0, false)
        } else {
            ("Analisi: BPM, griglia e forma d'onda dei brani nuovi. Scegli una cartella.".into(), 0.0, false)
        }
    }
}

/// ricostruisce la lista mostrata e le scritte della libreria
fn lib_refresh(ui: &AppWindow) {
    LIB.with(|l| {
        let mut l = l.borrow_mut();
        // playlist sparita (eliminata da un'altra pagina): si torna alla libreria
        if !l.view.is_empty() && l.playlist(&l.view.clone()).is_none() {
            l.view.clear();
        }
        if !l.target.is_empty() && l.playlist(&l.target.clone()).is_none() {
            l.target.clear();
        }
        // senza scelta, il + aggiunge alla prima playlist (quella che la tendina mostra)
        if l.target.is_empty() {
            l.target = l.playlists.first().and_then(|p| p["id"].as_str()).unwrap_or("").to_string();
        }
        let r = l.rows();
        let n = r.len();
        let pl = l.playlist(&l.view).cloned();
        let filtered = !l.q.is_empty() || !l.folder.is_empty() || l.hide_played;
        ui.set_tracks_info(match &pl {
            Some(p) => format!("{} brani", pl_tracks(p).len()).into(),
            None if l.all.is_empty() => "lettura della libreria...".into(),
            None if filtered => format!("{n} di {}", l.all.len()).into(),
            None => format!("{} tracce", l.all.len()).into(),
        });
        ui.set_played_count(l.all.iter().filter(|t| l.played.contains(&t.id)).count() as i32);
        ui.set_hide_played_on(l.hide_played);
        ui.set_sort_key(l.sort.clone().into());
        ui.set_sort_up(l.up);
        ui.set_in_playlist(pl.is_some());
        ui.set_source_name(match &pl {
            Some(p) => format!("la playlist \"{}\" ({} brani)", p["name"].as_str().unwrap_or("?"), pl_tracks(p).len()).into(),
            None => format!("tutta la libreria ({} brani)", l.all.len()).into(),
        });
        ui.set_pl_has_folder(pl.as_ref().is_some_and(|p| p["folder"].as_str().is_some_and(|f| !f.is_empty())));
        ui.set_folder_shown(l.folder.clone().into());
        // viste e destinazioni del +
        let mut views = vec![SharedString::from(ALL_TRACKS)];
        views.extend(l.playlists.iter().map(|p| SharedString::from(format!("{} ({})", p["name"].as_str().unwrap_or("?"), pl_tracks(p).len()))));
        let vi = l.playlists.iter().position(|p| p["id"] == l.view.as_str()).map(|i| i as i32 + 1).unwrap_or(0);
        // elenchi delle tendine: si rifanno solo se cambiano (rifarli chiude una tendina aperta)
        let changed = |k: usize, v: &[SharedString]| SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            let v: Vec<String> = v.iter().map(|x| x.to_string()).collect();
            if s[k] != v { s[k] = v; true } else { false }
        });
        if changed(0, &views) {
            ui.set_views(ModelRc::new(VecModel::from(views)));
        }
        if ui.get_view_index() != vi {
            ui.set_view_index(vi);
        }
        let mut targets: Vec<SharedString> = l.playlists.iter().map(|p| SharedString::from(p["name"].as_str().unwrap_or("?"))).collect();
        if targets.is_empty() {
            targets.push("(nessuna playlist)".into());
        }
        if changed(1, &targets) {
            ui.set_targets(ModelRc::new(VecModel::from(targets)));
        }
        ui.set_target_index(l.playlists.iter().position(|p| p["id"] == l.target.as_str()).map(|i| i as i32).unwrap_or(0));
        // analisi e cartelle musica
        let (t, f, run) = l.analyze_text();
        ui.set_an_text(t.into());
        ui.set_an_frac(f);
        ui.set_an_running(run);
        let roots: Vec<RootRow> = l
            .roots
            .iter()
            .map(|r| {
                let online = r["online"].as_bool().unwrap_or(false);
                RootRow {
                    name: r["name"].as_str().unwrap_or("?").into(),
                    path: r["path"].as_str().unwrap_or("").into(),
                    info: if online { format!("{} di {} analizzati · {}", r["analyzed"].as_u64().unwrap_or(0), r["files"].as_u64().unwrap_or(0), r["path"].as_str().unwrap_or("")).into() } else { format!("non collegata · {}", r["path"].as_str().unwrap_or("")).into() },
                    online,
                    main: r["main"].as_bool().unwrap_or(false),
                }
            })
            .collect();
        let rs: Vec<SharedString> = roots.iter().map(|r| format!("{}|{}|{}", r.name, r.info, r.online).into()).collect();
        if changed(2, &rs) {
            ui.set_roots(ModelRc::new(VecModel::from(roots)));
        }
        l.model.set_vec(r);
    });
}

/// GET http semplice verso il bridge (127.0.0.1): corpo JSON
fn http_get(host: &str, path: &str) -> Option<Value> {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(host).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(20))).ok()?;
    write!(s, "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").ok()?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).ok()?;
    let i = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
    let mut body = buf[i + 4..].to_vec();
    if head.contains("transfer-encoding: chunked") {
        // corpo a pezzi: "<lunghezza esadecimale>\r\n<dati>\r\n" ... "0\r\n\r\n"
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

/// libreria e cartelle musica dal bridge (dopo il collegamento, un'analisi o un cambio di cartelle)
fn fetch_library(host: &str, ui: &slint::Weak<AppWindow>) {
    let lib = http_get(host, "/api/audio/library").map(|v| library::from_bridge(&v)).filter(|l| !l.is_empty());
    let roots = http_get(host, "/api/audio/roots").and_then(|v| v["roots"].as_array().cloned());
    let _ = ui.upgrade_in_event_loop(move |ui| {
        LIB.with(|l| {
            let mut l = l.borrow_mut();
            if let Some(list) = lib {
                l.all = list;
            }
            if let Some(r) = roots {
                l.roots = r;
            }
        });
        set_folders(&ui);
        lib_refresh(&ui);
    });
}

thread_local! {
    /// ultimi elenchi mostrati nelle tendine (viste, destinazioni) e nelle cartelle musica
    static SHOWN: RefCell<[Vec<String>; 3]> = RefCell::new(Default::default());
}

/// percorso nell'indirizzo: tutto cio' che non e' lettera o cifra in %XX
fn url_enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// elenco delle cartelle di `path` ("" = i dischi), chiesto al bridge in un thread
fn browse(ui: &AppWindow, path: String) {
    let host = LIB.with(|l| l.borrow().host.clone());
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let v = http_get(&host, &format!("/api/audio/dirs?path={}", url_enc(&path)));
        let _ = w.upgrade_in_event_loop(move |ui| {
            let Some(v) = v.filter(|v| v["ok"].as_bool() == Some(true)) else {
                err(&ui, format!("Cartella non leggibile: {path}"));
                return;
            };
            let dirs: Vec<DirRow> = v["dirs"].as_array().map(|a| a.iter().map(|d| DirRow { name: d["name"].as_str().unwrap_or("").into(), path: d["path"].as_str().unwrap_or("").into() }).collect()).unwrap_or_default();
            ui.set_browse_path(v["path"].as_str().unwrap_or("").into());
            ui.set_browse_parent(v["parent"].as_str().unwrap_or("").into());
            ui.set_browse_has_parent(!v["parent"].is_null());
            ui.set_browse_info(match v["audio"].as_u64() {
                Some(0) | None => String::new(),
                Some(n) => format!(" · {n} brani audio qui"),
            }.into());
            ui.set_browse_dirs(ModelRc::new(VecModel::from(dirs)));
            ui.set_browse_open(true);
        });
    });
}

fn set_folders(ui: &AppWindow) {
    LIB.with(|l| {
        let l = l.borrow();
        let mut folders: Vec<String> = l.all.iter().map(|t| t.folder.clone()).collect::<HashSet<_>>().into_iter().filter(|f| !f.is_empty()).collect();
        folders.sort_by_key(|f| f.to_lowercase());
        let mut fm = vec![SharedString::from(ALL_FOLDERS)];
        fm.extend(folders.into_iter().map(SharedString::from));
        ui.set_folders(ModelRc::new(VecModel::from(fm)));
    });
}

/// collegamento al bridge della Plancia: brani suonati, playlist, analisi, cartelle musica. Si
/// ricollega da solo; senza bridge la console funziona lo stesso (libreria dalla cache del motore)
fn bridge_link(url: String, ui: slint::Weak<AppWindow>, rx: Receiver<String>) {
    let host = url.trim_start_matches("ws://").split('/').next().unwrap_or("127.0.0.1:8080").to_string();
    LIB.with(|l| l.borrow_mut().host = host.clone());
    std::thread::Builder::new()
        .name("bridge".into())
        .spawn(move || loop {
            if let Ok((mut ws, _)) = tungstenite::connect(&url) {
                if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_mut() {
                    let _ = s.set_read_timeout(Some(Duration::from_millis(50)));
                }
                let _ = ui.upgrade_in_event_loop(|ui| ui.set_bridge_on(true));
                fetch_library(&host, &ui);
                let mut was_running = false;
                // stato della timeline AUDIO gia' passato all'interfaccia (a ogni collegamento si rimanda)
                let mut tl_last: Option<bool> = None;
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
                            // il bridge manda di tutto (OSC, luci...): qui contano i messaggi audio e il
                            // layout condiviso quando tocca la traccia AUDIO della timeline
                            let txt = t.as_str();
                            let tl_msg = txt.contains("audioTimeline") && (txt.contains("\"hello\"") || txt.contains("\"shared_update\"") || txt.contains("\"shared_patch\""));
                            if !txt.contains("\"audio_") && !tl_msg {
                                continue;
                            }
                            let Ok(v) = serde_json::from_str::<Value>(txt) else { continue };
                            if tl_msg {
                                let doc = match v["type"].as_str() {
                                    Some("hello") => Some(v["sharedState"]["layout"]["audioTimeline"].clone()),
                                    Some("shared_update") => Some(v["state"]["layout"]["audioTimeline"].clone()),
                                    Some("shared_patch") => {
                                        let l = &v["patch"]["layout"];
                                        if !l["set"]["audioTimeline"].is_null() {
                                            Some(l["set"]["audioTimeline"].clone())
                                        } else if l["del"].as_array().is_some_and(|d| d.iter().any(|k| k == "audioTimeline")) {
                                            Some(Value::Null)
                                        } else {
                                            None
                                        }
                                    }
                                    _ => None,
                                };
                                if let Some(doc) = doc {
                                    let _ = ui.upgrade_in_event_loop(move |_| TL_DOC.with(|t| t.borrow_mut().0 = doc));
                                }
                                continue;
                            }
                            match v["type"].as_str() {
                                Some("audio_played") => {
                                    let ids: HashSet<String> = v["state"]["played"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
                                    let _ = ui.upgrade_in_event_loop(move |ui| {
                                        LIB.with(|l| l.borrow_mut().played = ids);
                                        lib_refresh(&ui);
                                    });
                                }
                                Some("audio_playlists") => {
                                    let list = v["playlists"].as_array().cloned().unwrap_or_default();
                                    let _ = ui.upgrade_in_event_loop(move |ui| {
                                        LIB.with(|l| l.borrow_mut().playlists = list);
                                        lib_refresh(&ui);
                                    });
                                }
                                Some("audio_analyze") => {
                                    let st = v["state"].clone();
                                    let running = st["running"].as_bool().unwrap_or(false);
                                    let _ = ui.upgrade_in_event_loop(move |ui| {
                                        LIB.with(|l| l.borrow_mut().analyze = st);
                                        lib_refresh(&ui);
                                    });
                                    // analisi finita: brani nuovi in libreria
                                    if was_running && !running {
                                        fetch_library(&host, &ui);
                                    }
                                    was_running = running;
                                }
                                Some("audio_roots_changed") => fetch_library(&host, &ui),
                                Some("audio_auto") => {
                                    let st = v["state"].clone();
                                    let _ = ui.upgrade_in_event_loop(move |ui| {
                                        MODE.with(|m| m.borrow_mut().0 = st);
                                        mode_refresh(&ui);
                                    });
                                }
                                Some("audio_tl") => {
                                    // (qui siamo nel thread del bridge: MODE sta nel thread dell'interfaccia,
                                    // l'ultimo valore mandato si tiene in una variabile di questo thread)
                                    let on = v["state"]["active"].as_bool().unwrap_or(false);
                                    if tl_last != Some(on) {
                                        tl_last = Some(on);
                                        let _ = ui.upgrade_in_event_loop(move |ui| {
                                            MODE.with(|m| m.borrow_mut().1 = on);
                                            mode_refresh(&ui);
                                        });
                                    }
                                }
                                Some("audio_error") => {
                                    let m = v["message"].as_str().unwrap_or("").to_string();
                                    let _ = ui.upgrade_in_event_loop(move |ui| err(&ui, m));
                                }
                                _ => {}
                            }
                        }
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                        Err(_) => break,
                    }
                }
            }
            let _ = ui.upgrade_in_event_loop(|ui| ui.set_bridge_on(false));
            while rx.try_recv().is_ok() {}
            std::thread::sleep(Duration::from_secs(3));
        })
        .expect("thread bridge");
}

/// messaggio informativo (verde) nella barra in alto: sparisce dopo 6 s
fn info(ui: &AppWindow, m: String) {
    ui.set_info(m.into());
    let w = ui.as_weak();
    timer_start("info", slint::TimerMode::SingleShot, 6000, move || {
        if let Some(ui) = w.upgrade() {
            ui.set_info(SharedString::new());
        }
    });
}

/// errore (rosso) nella barra in alto: sparisce dopo 8 s
fn err(ui: &AppWindow, m: String) {
    ui.set_error(m.into());
    let w = ui.as_weak();
    timer_start("err", slint::TimerMode::SingleShot, 8000, move || {
        if let Some(ui) = w.upgrade() {
            ui.set_error(SharedString::new());
        }
    });
}

/// timer col nome: un solo timer per nome, quello vecchio si ferma
fn timer_start(name: &str, mode: slint::TimerMode, ms: u64, f: impl FnMut() + 'static) {
    let t = slint::Timer::default();
    t.start(mode, Duration::from_millis(ms), f);
    TIMERS.with(|m| m.borrow_mut().insert(name.to_string(), t));
}

fn timer_stop(name: &str) {
    TIMERS.with(|m| m.borrow_mut().remove(name));
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    let url = get("--ws").unwrap_or_else(|| "ws://127.0.0.1:8790".into());
    let cache = get("--cache").map(PathBuf::from).unwrap_or_else(default_cache);
    // bridge della Plancia (brani suonati, playlist): "off" = senza
    let bridge = get("--bridge").unwrap_or_else(|| "ws://127.0.0.1:8080/".into());

    // renderer software di Slint: ridisegna solo le zone cambiate (le due forme d'onda), meno CPU
    // dei renderer GPU che a 60 fps rifanno tutta la finestra (misura dell'1/12 con due deck in onda:
    // software 22 % di un core, femtovg 33 %, skia 35 %). SLINT_BACKEND lo cambia a mano
    if std::env::var_os("SLINT_BACKEND").is_none() {
        // SAFETY: all'avvio, prima di ogni altro thread
        unsafe { std::env::set_var("SLINT_BACKEND", "winit-software") };
    }
    let ui = AppWindow::new()?;
    ui.set_status("Collegamento al motore audio...".into());
    let (tx, rx): (Sender<String>, Receiver<String>) = mpsc::channel();
    let seconds = Arc::new(Mutex::new([0.0f64; 2]));
    link(url, cache.clone(), ui.as_weak(), rx, seconds.clone());

    let send = {
        let tx = tx.clone();
        move |v: Value| {
            let _ = tx.send(v.to_string());
        }
    };
    // comandi del deck: deck.play, deck.jump (dir), deck.tempo/range/nudge (value), deck.trim (ms),
    // deck.sync/master/keylock/snap, grid:<op> (correzione della griglia, value per move e bpm)
    ui.on_deck_cmd({
        let send = send.clone();
        move |d, c, v| {
            if let Some(op) = c.strip_prefix("grid:") {
                let mut m = json!({"cmd": "grid.edit", "deck": d.as_str(), "op": op});
                if op == "move" || op == "bpm" {
                    m["value"] = json!(v);
                }
                send(m);
                return;
            }
            let mut m = json!({"cmd": c.as_str(), "deck": d.as_str()});
            match c.as_str() {
                "deck.jump" => m["dir"] = json!(v),
                "deck.tempo" | "deck.nudge" => m["value"] = json!(v),
                "deck.trim" => m["ms"] = json!(v),
                _ => {}
            }
            send(m);
        }
    });
    ui.on_range_next({
        let send = send.clone();
        let weak = ui.as_weak();
        move |d| {
            let Some(ui) = weak.upgrade() else { return };
            let t = if d.as_str() == "B" { ui.get_deck_b().range_text } else { ui.get_deck_a().range_text };
            let cur = RANGES.iter().position(|r| format!("±{}%", (r * 100.0).round()) == t.as_str()).unwrap_or(0);
            send(json!({"cmd": "deck.range", "deck": d.as_str(), "value": RANGES[(cur + 1) % RANGES.len()]}));
        }
    });
    ui.on_deck_cue({
        let send = send.clone();
        move |d, down| send(json!({"cmd": if down { "deck.cue_down" } else { "deck.cue_up" }, "deck": d.as_str()}))
    });
    ui.on_deck_seek({
        let send = send.clone();
        let seconds = seconds.clone();
        move |d, f| {
            let k = deck_index(d.as_str());
            let secs = seconds.lock().map(|s| s[k]).unwrap_or(0.0);
            if secs > 0.0 {
                send(json!({"cmd": "deck.seek", "deck": LETTERS[k], "pos": f as f64 * secs}));
            }
        }
    });
    // hot cue: tocco = salva (vuoto) o salta (pieno); tenuto 0,6 s = cancella
    ui.on_hot_down({
        let send = send.clone();
        move |d, n| {
            let key = format!("hot{d}{n}");
            FIRED.with(|f| f.borrow_mut().remove(&key));
            let (send, d2, k2) = (send.clone(), d.to_string(), key.clone());
            timer_start(&key, slint::TimerMode::SingleShot, 600, move || {
                send(json!({"cmd": "deck.hotcue", "deck": d2, "n": n, "op": "clear"}));
                FIRED.with(|f| f.borrow_mut().insert(k2.clone()));
            });
        }
    });
    ui.on_hot_up({
        let send = send.clone();
        move |d, n| {
            let key = format!("hot{d}{n}");
            timer_stop(&key);
            if !FIRED.with(|f| f.borrow_mut().remove(&key)) {
                send(json!({"cmd": "deck.hotcue", "deck": d.as_str(), "n": n, "op": "go"}));
            }
        }
    });
    // nudge tenuto: piu' veloce o piu' lento finche' si tiene premuto
    ui.on_nudge({
        let send = send.clone();
        move |d, dir| send(json!({"cmd": "deck.nudge", "deck": d.as_str(), "value": 0.04 * dir as f64}))
    });
    // fase fine: un tocco = 1 ms (resta); tenuto ripete ogni 90 ms dopo 0,45 s
    ui.on_trim_step({
        let send = send.clone();
        move |d, dir, down| {
            let key = format!("trim{d}");
            if !down {
                timer_stop(&key);
                return;
            }
            let k = deck_index(d.as_str());
            let step = {
                let send = send.clone();
                let d = d.to_string();
                move || {
                    let ms = RENDER.with(|r| {
                        let mut r = r.borrow_mut();
                        r[k].trim_ms = (r[k].trim_ms + dir as f64).round().clamp(-50.0, 50.0);
                        r[k].trim_ms
                    });
                    send(json!({"cmd": "deck.trim", "deck": d, "ms": ms}));
                }
            };
            let s = step.clone();
            s();
            let key2 = key.clone();
            timer_start(&key, slint::TimerMode::SingleShot, 450, move || {
                let s = step.clone();
                timer_start(&key2, slint::TimerMode::Repeated, 90, move || s());
            });
        }
    });
    // trascinare il dettaglio sposta la traccia sotto la testina (a sinistra = avanti): per metterla in battuta
    ui.on_scrub({
        let send = send.clone();
        move |d, phase, dx| {
            let k = deck_index(d.as_str());
            let msg = RENDER.with(|r| {
                let mut r = r.borrow_mut();
                let rd = &mut r[k];
                rd.data.as_ref()?;
                let span = ZOOMS[rd.zoom] * rd.rate.max(0.1);
                let secs = rd.data.as_ref().map(|l| l.track.seconds).unwrap_or(0.0);
                match phase {
                    0 => {
                        let p0 = rd.disp;
                        rd.scrub = Some((p0, p0));
                        Some(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": true, "pos": p0}))
                    }
                    1 => {
                        let (p0, _) = rd.scrub?;
                        let p = (p0 - dx as f64 * span).clamp(0.0, secs);
                        rd.scrub = Some((p0, p));
                        Some(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": true, "pos": p}))
                    }
                    _ => {
                        let (_, p) = rd.scrub.take()?;
                        rd.pos = p;
                        rd.at = Instant::now();
                        Some(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": false, "pos": p}))
                    }
                }
            });
            if let Some(m) = msg {
                send(m);
            }
        }
    });
    // rotella sul dettaglio: deck fermo = scorre la traccia (si sente, scrub breve); Ctrl = zoom
    ui.on_wheel({
        let send = send.clone();
        let weak = ui.as_weak();
        move |d, dir, ctrl| {
            if ctrl {
                if let Some(ui) = weak.upgrade() {
                    ui.invoke_zoom(d, dir);
                }
                return;
            }
            let k = deck_index(d.as_str());
            let to = RENDER.with(|r| {
                let mut r = r.borrow_mut();
                let rd = &mut r[k];
                if rd.playing || rd.data.is_none() {
                    return None;
                }
                let secs = rd.data.as_ref().map(|l| l.track.seconds).unwrap_or(0.0);
                let p = (rd.disp - dir as f64 * ZOOMS[rd.zoom] / 80.0).clamp(0.0, secs);
                rd.pos = p;
                rd.at = Instant::now();
                Some(p)
            });
            let Some(p) = to else { return };
            send(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": true, "pos": p}));
            let send = send.clone();
            timer_start(&format!("wheel{k}"), slint::TimerMode::SingleShot, 180, move || {
                let p = RENDER.with(|r| r.borrow()[k].pos);
                send(json!({"cmd": "deck.scrub", "deck": LETTERS[k], "active": false, "pos": p}));
            });
        }
    });
    // TAP: almeno 6 colpi entro 3 s l'uno dall'altro = BPM della traccia
    ui.on_tap({
        let send = send.clone();
        let weak = ui.as_weak();
        move |d| {
            let k = deck_index(d.as_str());
            let (n, bpm) = RENDER.with(|r| {
                let mut r = r.borrow_mut();
                let t = &mut r[k].taps;
                let now = Instant::now();
                t.retain(|x| now.duration_since(*x) < Duration::from_secs(3));
                t.push(now);
                let n = t.len();
                let bpm = (n >= 4).then(|| {
                    let iv = t[n - 1].duration_since(t[0]).as_secs_f64() / (n - 1) as f64;
                    (60.0 / iv * 100.0).round() / 100.0
                });
                (n, bpm)
            });
            let msg = match bpm {
                Some(b) if n >= 6 => {
                    send(json!({"cmd": "grid.edit", "deck": d.as_str(), "op": "bpm", "value": b}));
                    format!("TAP {b} BPM: griglia corretta")
                }
                Some(b) => format!("TAP {b} BPM ({n} colpi), continua"),
                None => format!("TAP: {n} colp{}... continua", if n == 1 { "o" } else { "i" }),
            };
            if let Some(ui) = weak.upgrade() {
                info(&ui, msg);
            }
        }
    });
    ui.on_grid_bpm({
        let send = send.clone();
        let weak = ui.as_weak();
        move |d, text| {
            let t = text.trim().replace(',', ".");
            // "MIN-MAX" (es. 60-100): rianalisi del brano cercando i BPM solo li' (dub letto al doppio...)
            if let Some((a, b)) = t.split_once('-') {
                let (a, b) = (a.trim().parse::<u32>().unwrap_or(0), b.trim().parse::<u32>().unwrap_or(0));
                let k = deck_index(d.as_str());
                let (id, busy) = LIB.with(|l| {
                    let l = l.borrow();
                    (l.decks[k].clone(), l.analyze["running"].as_bool().unwrap_or(false))
                });
                let msg = if !(10..=999).contains(&a) || !(10..=999).contains(&b) || a >= b {
                    Err("Gamma di BPM come 60-100 (due numeri, il primo più basso).".to_string())
                } else if id.is_empty() {
                    Err("Nessun brano sul deck.".to_string())
                } else if busy {
                    Err("C'è già un'analisi in corso: aspetta che finisca.".to_string())
                } else {
                    LIB.with(|l| l.borrow().send(json!({"type": "audio_analyze", "action": "track", "id": id, "range": format!("{a}-{b}")})));
                    Ok(format!("Deck {d}: rianalisi con BPM fra {a} e {b} avviata."))
                };
                if let Some(ui) = weak.upgrade() {
                    match msg {
                        Ok(m) => info(&ui, m),
                        Err(m) => err(&ui, m),
                    }
                }
                return;
            }
            match t.parse::<f64>() {
                Ok(b) if b > 20.0 && b < 400.0 => send(json!({"cmd": "grid.edit", "deck": d.as_str(), "op": "bpm", "value": b})),
                _ => {
                    if let Some(ui) = weak.upgrade() {
                        err(&ui, "BPM tra 20 e 400, oppure una gamma come 60-100 per rianalizzare.".into());
                    }
                }
            }
        }
    });
    ui.on_mix_set({
        let send = send.clone();
        move |ch, key, v| {
            let val = match key.as_str() {
                "cue" | "line_on" => json!(v > 0.5),
                _ => json!((v as f64 * 1000.0).round() / 1000.0),
            };
            let mut m = json!({"cmd": "mix.set", "values": {key.as_str(): val}});
            if !ch.is_empty() {
                m["ch"] = json!(ch.as_str());
            }
            send(m);
        }
    });
    ui.on_load({
        let send = send.clone();
        move |d, id| send(json!({"cmd": "deck.load", "deck": d.as_str(), "track": id.as_str()}))
    });

    // zoom del dettaglio: +1 = piu' vicino (meno secondi), -1 = piu' lontano, 0 = di casa (8 s)
    ui.on_zoom({
        let weak = ui.as_weak();
        move |d, dir| {
            let k = deck_index(d.as_str());
            let z = RENDER.with(|r| {
                let mut r = r.borrow_mut();
                let z = &mut r[k].zoom;
                *z = if dir > 0 { z.saturating_sub(1) } else if dir < 0 { (*z + 1).min(ZOOMS.len() - 1) } else { ZOOM_HOME };
                *z
            });
            if let Some(ui) = weak.upgrade() {
                let t: SharedString = format!("{} s", ZOOMS[z]).into();
                if k == 0 { ui.set_zoom_a(t) } else { ui.set_zoom_b(t) }
            }
        }
    });
    ui.set_zoom_a(format!("{} s", ZOOMS[ZOOM_HOME]).into());
    ui.set_zoom_b(format!("{} s", ZOOMS[ZOOM_HOME]).into());
    // un frame ogni 16 ms: dettaglio che scorre e fase
    let frame_timer = slint::Timer::default();
    frame_timer.start(slint::TimerMode::Repeated, Duration::from_millis(16), {
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                let t = Instant::now();
                frame(&ui);
                prof(t.elapsed().as_secs_f64());
            }
        }
    });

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
    let (btx, brx): (Sender<String>, Receiver<String>) = mpsc::channel();
    LIB.with(|l| l.borrow_mut().btx = Some(btx));
    ui.on_played_reset(move || LIB.with(|l| l.borrow().send(json!({"type": "audio_played_reset"}))));
    // vista: 0 = tutta la libreria, poi le playlist
    ui.on_view({
        let w = w.clone();
        move |i| {
            lib_do(&w, |l| {
                l.view = if i <= 0 { String::new() } else { l.playlists.get(i as usize - 1).and_then(|p| p["id"].as_str()).unwrap_or("").to_string() };
                if !l.view.is_empty() {
                    l.target = l.view.clone();
                }
            })
        }
    });
    ui.on_target({
        let w = w.clone();
        move |i| lib_do(&w, |l| l.target = l.playlists.get(i.max(0) as usize).and_then(|p| p["id"].as_str()).unwrap_or("").to_string())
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
    mode_refresh(&ui);
    if bridge != "off" {
        bridge_link(bridge, ui.as_weak(), brx);
    }

    // finestra ingrandita: sullo schermo della regia la libreria ha piu' righe (--finestra = no)
    // (dopo la comparsa: chiesto prima, Slint rimette la misura preferita)
    if !args.iter().any(|a| a == "--finestra") {
        let w = ui.as_weak();
        timer_start("max", slint::TimerMode::SingleShot, 150, move || {
            if let Some(ui) = w.upgrade() {
                ui.window().set_maximized(true);
            }
        });
    }
    ui.run()
}

/// misura del disegno (GAIA_CONSOLE_PROF=file): media ogni 5 s
fn prof(dt: f64) {
    thread_local! { static P: RefCell<(f64, u32, Option<Instant>)> = const { RefCell::new((0.0, 0, None)) }; }
    let Ok(path) = std::env::var("GAIA_CONSOLE_PROF") else { return };
    P.with(|p| {
        let mut p = p.borrow_mut();
        p.0 += dt;
        p.1 += 1;
        let t0 = *p.2.get_or_insert_with(Instant::now);
        if t0.elapsed().as_secs_f64() >= 5.0 {
            let line = format!("{} frame in 5 s, disegno medio {:.2} ms\n", p.1, p.0 / p.1 as f64 * 1000.0);
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
            *p = (0.0, 0, Some(Instant::now()));
        }
    });
}
