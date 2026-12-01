//! gaia-console: Console Audio nativa (pilota Slint, 1/12/2026; docs/console-nativa.md).
//!
//! Comanda il motore audio (gaia-audio, ws://127.0.0.1:8790) con gli stessi comandi della Console
//! della Plancia e mostra il suo stato (15 volte al secondo). Non suona niente: se si chiude, la
//! musica continua. Titoli e forme d'onda vengono dalla cache delle analisi del motore.
//!
//!   gaia-console [--ws ws://127.0.0.1:8790] [--cache C:\gaia\audio-engine\cache]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod library;

use library::Track;
use serde_json::{Value, json};
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

slint::include_modules!();

const WAVE_W: usize = 800;
const WAVE_H: usize = 40;
const LETTERS: [&str; 2] = ["A", "B"];

/// stato del motore pronto per l'interfaccia (passa fra thread: niente tipi di Slint)
#[derive(Default)]
struct Deck {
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
    tempo: f32,
    tempo_text: String,
    phase: String,
    hot: Vec<bool>,
    hot_frac: Vec<f32>,
    ending: bool,
    /// traccia cambiata: Some(None) = deck vuoto, Some(Some(..)) = forme d'onda e griglia nuove
    data: Option<Option<Arc<library::Loaded>>>,
    /// per il dettaglio che scorre: posizione e velocita' del motore, cue e hot cue in secondi
    pos: f64,
    rate: f64,
    cue: f64,
    hot_t: Vec<f64>,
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
        // traccia cambiata: titolo, forme d'onda e griglia dalla cache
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
    d.tempo = s["tempo"].as_f64().unwrap_or(0.0) as f32;
    d.tempo_text = format!("{:+.2} %", (rate - 1.0) * 100.0);
    d.phase = s["phase_err"].as_f64().map(|p| format!("fase {p:+.0} ms")).unwrap_or_default();
    *seconds = 0.0;
    if let Some(l) = loaded.as_ref().map(|c| &c.data) {
        let secs = l.track.seconds.max(0.001);
        *seconds = secs;
        d.loaded = true;
        d.title = l.track.title.clone();
        d.artist = l.track.artist.clone();
        d.bpm = if l.track.bpm > 0.0 { format!("{:.1}", l.track.bpm * rate) } else { "—".into() };
        d.time = mmss(pos);
        d.remain = format!("-{}", mmss(secs - pos));
        d.ending = secs - pos < 30.0;
        d.frac = (pos / secs).clamp(0.0, 1.0) as f32;
        d.cue_frac = (s["cue"].as_f64().unwrap_or(0.0) / secs).clamp(0.0, 1.0) as f32;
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
        status,
    }
}

/// zoom del dettaglio: secondi visibili (come la Plancia, AU_ZOOMS)
const ZOOMS: [f64; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
const ZOOM_HOME: usize = 3;
const HEAD: [[u8; 3]; 2] = [[62, 166, 255], [255, 122, 62]];

/// quello che serve al thread dell'interfaccia per disegnare il dettaglio a 60 fps
struct Render {
    data: Option<Arc<library::Loaded>>,
    overview: Image,
    pos: f64,
    rate: f64,
    playing: bool,
    at: Instant,
    cue: f64,
    hot: Vec<f64>,
    zoom: usize,
    /// ultimo disegno: (pixel della testina, zoom, larghezza, altezza, versione dei dati); uguale = non si ridisegna
    drawn: Option<(i64, usize, usize, usize, u64)>,
    /// cambia con traccia, cue e hot cue: obbliga a ridisegnare
    rev: u64,
}

impl Render {
    fn new() -> Self {
        Render { data: None, overview: Image::default(), pos: 0.0, rate: 1.0, playing: false, at: Instant::now(), cue: 0.0, hot: Vec::new(), zoom: ZOOM_HOME, drawn: None, rev: 0 }
    }
    /// posizione adesso: l'ultima del motore piu' il tempo passato, se suona (lo stato arriva 15 volte al secondo)
    fn pos_now(&self) -> f64 {
        if self.playing { self.pos + self.at.elapsed().as_secs_f64().min(0.25) * self.rate } else { self.pos }
    }
}

thread_local! {
    /// stato del disegno dei deck, nel thread dell'interfaccia (Image non passa fra thread)
    static RENDER: RefCell<[Render; 2]> = RefCell::new([Render::new(), Render::new()]);
}

fn img(px: &[u8], w: usize, h: usize) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(px, w as u32, h as u32))
}

/// ridisegna il dettaglio dei due deck alla larghezza vera dell'area (chiamata a ogni frame)
fn draw_details(ui: &AppWindow) {
    let scale = ui.window().scale_factor();
    let w = ((ui.get_detail_width() * scale) as usize).clamp(64, 4096);
    let h = ((ui.get_detail_height() * scale) as usize).clamp(16, 400);
    RENDER.with(|r| {
        let mut r = r.borrow_mut();
        for k in 0..2 {
            let d = &mut r[k];
            let pos = d.pos_now();
            let span = ZOOMS[d.zoom];
            // si ridisegna solo se la testina si e' spostata di almeno un pixel o e' cambiato altro
            let key = ((pos * w as f64 / span).round() as i64, d.zoom, w, h, d.rev);
            if d.drawn == Some(key) {
                continue;
            }
            d.drawn = Some(key);
            let image = match &d.data {
                Some(l) => {
                    let c = library::DetailCtx { l, pos, span, bpm: l.track.bpm, cue: d.cue, hot: &d.hot, head: HEAD[k] };
                    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
                    library::detail_into(&c, w, h, buf.make_mut_bytes());
                    Image::from_rgba8(buf)
                }
                None => Image::default(),
            };
            if k == 0 { ui.set_detail_a(image) } else { ui.set_detail_b(image) }
        }
    });
}

fn apply(ui: &AppWindow, v: View) {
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
                rd.overview = match data {
                    Some(l) => img(&library::wave_rgba(&l.overview, WAVE_W, WAVE_H, HEAD[k]), WAVE_W, WAVE_H),
                    None => Image::default(),
                };
            }
            rd.pos = d.pos;
            rd.rate = d.rate;
            rd.playing = d.playing;
            rd.at = Instant::now();
            rd.cue = d.cue;
            rd.hot = d.hot_t.clone();
            rd.overview.clone()
        });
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
            tempo: d.tempo,
            tempo_text: d.tempo_text.into(),
            phase: d.phase.into(),
            hot: ModelRc::new(VecModel::from(d.hot)),
            hot_frac: ModelRc::new(VecModel::from(d.hot_frac)),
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
    ui.set_status(v.status.into());
    ui.set_connected(true);
}

/// thread del collegamento: riceve lo stato, manda i comandi, si ricollega da solo ogni 2 s
fn link(url: String, cache: PathBuf, ui: slint::Weak<AppWindow>, rx: Receiver<String>, seconds: Arc<Mutex<[f64; 2]>>) {
    std::thread::Builder::new()
        .name("motore audio".into())
        .spawn(move || {
            let mut err_at: Option<Instant> = None;
            loop {
                match tungstenite::connect(&url) {
                    Ok((mut ws, _)) => {
                        if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_mut() {
                            let _ = s.set_read_timeout(Some(Duration::from_millis(15)));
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
                    Err(_) => {}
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

fn rows(tracks: &[Track], q: &str) -> Vec<TrackRow> {
    tracks
        .iter()
        .filter(|t| library::matches(t, q))
        .take(2000)
        .map(|t| TrackRow {
            id: t.id.clone().into(),
            title: t.title.clone().into(),
            artist: t.artist.clone().into(),
            bpm: if t.bpm > 0.0 { format!("{:.1}", t.bpm).into() } else { "".into() },
            len: format!("{}:{:02}", (t.seconds / 60.0) as u64, (t.seconds % 60.0) as u64).into(),
            folder: t.folder.clone().into(),
        })
        .collect()
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    let url = get("--ws").unwrap_or_else(|| "ws://127.0.0.1:8790".into());
    let cache = get("--cache").map(PathBuf::from).unwrap_or_else(default_cache);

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
    ui.on_deck_cmd({
        let send = send.clone();
        move |d, c, v| {
            let mut m = json!({"cmd": c.as_str(), "deck": d.as_str()});
            match c.as_str() {
                "deck.jump" => m["dir"] = json!(v),
                "deck.tempo" => m["value"] = json!(v),
                _ => {}
            }
            send(m);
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
            let k = if d.as_str() == "B" { 1 } else { 0 };
            let secs = seconds.lock().map(|s| s[k]).unwrap_or(0.0);
            if secs > 0.0 {
                send(json!({"cmd": "deck.seek", "deck": LETTERS[k], "pos": f as f64 * secs}));
            }
        }
    });
    ui.on_deck_hotcue({
        let send = send.clone();
        move |d, n| send(json!({"cmd": "deck.hotcue", "deck": d.as_str(), "n": n, "op": "go"}))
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
            let k = if d.as_str() == "B" { 1 } else { 0 };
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
    // dettaglio che scorre: un frame ogni 16 ms
    let frame = slint::Timer::default();
    frame.start(slint::TimerMode::Repeated, Duration::from_millis(16), {
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                let t = Instant::now();
                draw_details(&ui);
                prof(t.elapsed().as_secs_f64());
            }
        }
    });

    // libreria: lettura della cache in un thread, poi filtro nel thread dell'interfaccia
    let all: Rc<RefCell<Vec<Track>>> = Rc::new(RefCell::new(Vec::new()));
    let model = Rc::new(VecModel::<TrackRow>::default());
    ui.set_tracks(ModelRc::from(model.clone()));
    ui.set_tracks_info("lettura della libreria...".into());
    {
        let weak = ui.as_weak();
        let cache = cache.clone();
        std::thread::spawn(move || {
            let list = library::scan(&cache);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                // il filtro (vuoto) prende la lista e la mostra tutta
                LIB.with(|l| *l.borrow_mut() = Some(list));
                ui.invoke_filter(SharedString::new());
            });
        });
    }
    ui.on_filter({
        let all = all.clone();
        let model = model.clone();
        let weak = ui.as_weak();
        move |q| {
            if let Some(list) = LIB.with(|l| l.borrow_mut().take()) {
                *all.borrow_mut() = list;
            }
            let r = rows(&all.borrow(), q.as_str());
            if let Some(ui) = weak.upgrade() {
                if !q.is_empty() {
                    ui.set_tracks_info(format!("{} di {}", r.len(), all.borrow().len()).into());
                } else if !all.borrow().is_empty() {
                    ui.set_tracks_info(format!("{} tracce", all.borrow().len()).into());
                }
            }
            model.set_vec(r);
        }
    });

    ui.run()
}

thread_local! {
    /// libreria appena letta, consegnata al filtro nel thread dell'interfaccia
    static LIB: RefCell<Option<Vec<Track>>> = const { RefCell::new(None) };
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
            let line = format!("{} frame in 5 s, disegno medio {:.2} ms
", p.1, p.0 / p.1 as f64 * 1000.0);
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
            *p = (0.0, 0, Some(Instant::now()));
        }
    });
}
