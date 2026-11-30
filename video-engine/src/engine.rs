//! Logica del motore (docs/motore-video.md, fase 1): canali, dissolvenze, master, blackout e
//! scaletta con GO. Niente GPU qui: il render chiede i livelli da disegnare (`layers`) e i frame
//! nuovi (`pull_frames`). I file si aprono fuori dal thread di render: `tick` e `handle` tornano
//! le richieste di caricamento (`Load`) e il main le esegue in un thread, poi chiama `loaded`.
//!
//! La scaletta segue la Regia web (plancia/regia/index.html, showGo/showTick): un cue sceglie un
//! canale libero (o il suo `ch`), carica la sorgente, porta il fader a `op` in `fi` secondi e
//! spegne gli altri canali in `xo` secondi. Fine del cue: `hold` resta, `loop` ripete, `next`
//! lancia il cue dopo (in anticipo del suo `fi`), `out` sfuma a nero in `fo`.

use crate::player::{Frame, Player};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const MAXCH: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum Sync {
    Free,  // il tempo del canale parte quando si carica
    Clock, // il tempo del canale e' quello dello show: pos = clock - t + in
}

#[derive(Clone, Debug)]
pub struct ChanCfg {
    pub src: String,
    pub fader: f64,
    pub bus: String, // A, B, T (phase 2: crossfader); oggi T va sopra
    pub fit: String, // cover, contain, stretch
    pub looping: bool,
    pub speed: f64,
    pub color: [f32; 3],
    pub sync: Sync,
    pub t: f64,
    pub inn: f64,
    /// clip a tempo (timeline, solo con sync clock): visibile da t a t+d, entra in fi e sfuma in fo,
    /// opacita' op. d = 0: niente clip, il fader si comanda a mano
    pub d: f64,
    pub fi: f64,
    pub fo: f64,
    pub op: f64,
}

impl Default for ChanCfg {
    fn default() -> Self {
        Self { src: String::new(), fader: 0.0, bus: "A".into(), fit: "cover".into(), looping: true, speed: 1.0, color: [1.0, 1.0, 1.0], sync: Sync::Free, t: 0.0, inn: 0.0, d: 0.0, fi: 0.0, fo: 0.0, op: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Empty,
    Black,
    Color,
    Test,
    File,
    Unsupported,
}

#[derive(Clone, Copy, Debug)]
struct Fade {
    from: f64,
    to: f64,
    t0: f64,
    d: f64,
}

#[derive(Default)]
pub struct Chan {
    pub cfg: ChanCfg,
    fade: Option<Fade>,
    pub kind: Option<Kind>,
    pub player: Option<Player>,
    serial: u64,
    pub loading: bool,
    pub error: Option<String>,
    pub has_frame: bool,
    pub current: Option<f64>,
    pub time: f64,
    pub paused: bool,
    pub skipped: u64,
    pub new_frames: u64,
    pending_start: f64,
    clip_on: bool, // clip a tempo dentro la sua finestra (con 1 s di anticipo per preparare il primo frame)
}

impl Chan {
    fn kind(&self) -> Kind { self.kind.unwrap_or(Kind::Empty) }
    fn is_clip(&self) -> bool { self.cfg.sync == Sync::Clock && self.cfg.d > 0.0 }
    fn visible_target(&self) -> bool { self.cfg.fader > 0.01 || self.fade.is_some_and(|f| f.to > 0.0) }
}

#[derive(Clone, Debug)]
pub struct Cue {
    pub name: String,
    pub src: String,
    pub ch: i64,
    pub bus: String,
    pub fi: f64,
    pub xo: f64,
    pub op: f64,
    pub end: String,
    pub fo: f64,
    pub dur: f64,
    raw: Value, // il cue come l'ha mandato l'interfaccia (campi che il motore non usa)
}

impl Cue {
    fn from_json(v: &Value) -> Self {
        let f = |k: &str, d: f64| v[k].as_f64().unwrap_or(d);
        let s = |k: &str, d: &str| v[k].as_str().unwrap_or(d).to_string();
        Self {
            name: s("name", ""), src: s("src", "black"), ch: v["ch"].as_i64().unwrap_or(-1), bus: s("bus", "T"),
            fi: f("fi", 2.0).max(0.0), xo: f("xo", 2.0), op: f("op", 1.0).clamp(0.0, 1.0), end: s("end", "hold"),
            fo: f("fo", 2.0).max(0.0), dur: f("dur", 0.0).max(0.0), raw: v.clone(),
        }
    }
}

/// richiesta di aprire un file in un canale (il main la esegue in un thread)
pub struct Load {
    pub ch: usize,
    pub serial: u64,
    pub path: String,
    pub looping: bool,
    pub start: f64,
}

/// un livello da disegnare, nell'ordine
pub struct Layer {
    pub ch: usize,
    pub kind: Kind,
    pub op: f32,
    pub color: [f32; 3],
    pub fit: u32, // 0 cover, 1 contain, 2 stretch
}

#[derive(Default)]
struct Live {
    cue: usize,
    ch: usize,
    el: f64, // secondi dal GO (fermi in pausa e mentre il file si apre)
    ending: bool,
    next_fired: bool,
    held: bool,
    paused: bool,
}

pub struct Engine {
    pub chans: Vec<Chan>,
    pub cues: Vec<Cue>,
    pub sb: usize, // cue in standby (il prossimo GO)
    live: Option<Live>,
    pub master: f64,
    master_fade: Option<Fade>,
    pub blackout: bool,
    pub video_dir: PathBuf,
    now: f64,
    pub dirty: bool, // modello da salvare
    pub clock_err: (u64, f64, f64), // scarto dei canali a orologio: n, somma, max (ms)
    clock_playing: bool,
}

pub fn clampf(v: f64, a: f64, b: f64) -> f64 { if v.is_nan() { a } else { v.clamp(a, b) } }

fn ease(k: f64) -> f64 { 0.5 - 0.5 * (std::f64::consts::PI * k).cos() }

fn hex_color(s: &str) -> Option<[f32; 3]> {
    let h = s.trim_start_matches('#');
    if h.len() != 6 { return None; }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
    Some([p(0)?, p(2)?, p(4)?])
}

impl Engine {
    pub fn new(video_dir: PathBuf, n: usize) -> Self {
        let mut e = Self { chans: Vec::new(), cues: Vec::new(), sb: 0, live: None, master: 1.0, master_fade: None, blackout: false, video_dir, now: 0.0, dirty: false, clock_err: (0, 0.0, 0.0), clock_playing: false };
        e.resize(n);
        e
    }

    fn resize(&mut self, n: usize) {
        let n = n.clamp(1, MAXCH);
        while self.chans.len() < n { self.chans.push(Chan::default()); }
        self.chans.truncate(n);
        if self.live.as_ref().is_some_and(|l| l.ch >= n) { self.live = None; }
    }

    pub fn is_live(&self) -> bool { self.live.is_some() }

    /// percorso di un file della scaletta: "m:<relativo>" nella cartella video, oppure assoluto
    pub fn resolve(&self, src: &str) -> Result<PathBuf, String> {
        if let Some(rel) = src.strip_prefix("m:") {
            if rel.split(['/', '\\']).any(|p| p == "..") { return Err("percorso non valido".into()); }
            return Ok(self.video_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR)));
        }
        let p = Path::new(src);
        if p.is_absolute() { Ok(p.to_path_buf()) } else { Err(format!("sorgente sconosciuta: {src}")) }
    }

    fn fade_to(&mut self, i: usize, to: f64, d: f64) {
        let c = &mut self.chans[i];
        if !(d > 0.0) || (c.cfg.fader - to).abs() < 1e-6 {
            c.cfg.fader = to;
            c.fade = None;
        } else {
            c.fade = Some(Fade { from: c.cfg.fader, to, t0: self.now, d });
        }
    }

    /// carica una sorgente in un canale; torna la richiesta di apertura se e' un file
    fn load_src(&mut self, i: usize, src: &str, looping: bool, start: f64) -> Option<Load> {
        let same_file = self.chans[i].cfg.src == src && self.chans[i].kind() == Kind::File && self.chans[i].error.is_none();
        let path = self.resolve(src);
        let c = &mut self.chans[i];
        c.cfg.src = src.to_string();
        c.cfg.looping = looping;
        c.paused = false;
        c.error = None;
        if same_file && (c.player.is_some() || c.loading) {
            // stesso file: riparte da `start` senza riaprirlo (il player fa il seek)
            if let Some(p) = &c.player { p.set_looping(looping); }
            c.time = start;
            c.current = None;
            return None;
        }
        c.serial += 1;
        c.player = None;
        c.has_frame = false;
        c.current = None;
        c.time = start;
        c.loading = false;
        let kind = match src {
            "" => Kind::Empty,
            "black" => Kind::Black,
            "solid" => Kind::Color,
            "testcard" | "test" => Kind::Test,
            s if s.starts_with("m:") || Path::new(s).is_absolute() => Kind::File,
            _ => Kind::Unsupported,
        };
        c.kind = Some(kind);
        if kind != Kind::File { return None; }
        match path {
            Ok(p) => {
                c.loading = true;
                c.pending_start = start;
                Some(Load { ch: i, serial: c.serial, path: p.to_string_lossy().into_owned(), looping, start })
            }
            Err(e) => {
                c.error = Some(e);
                None
            }
        }
    }

    /// risultato di un'apertura (dal thread di caricamento)
    pub fn loaded(&mut self, ch: usize, serial: u64, r: anyhow::Result<Player>) -> Option<String> {
        let c = self.chans.get_mut(ch)?;
        if c.serial != serial { return None; } // superata da un'altra sorgente
        c.loading = false;
        match r {
            Ok(p) => {
                let s = format!("CH{} pronto: {} ({}, {}x{}, {:.2} fps, {:.2} s)", ch + 1, c.cfg.src, p.decoder, p.width, p.height, p.fps, p.duration);
                p.set_looping(c.cfg.looping);
                c.player = Some(p);
                c.time = c.pending_start;
                Some(s)
            }
            Err(e) => {
                c.error = Some(e.to_string());
                Some(format!("CH{} errore: {} ({e})", ch + 1, c.cfg.src))
            }
        }
    }

    fn apply_cfg(&mut self, i: usize, v: &Value, loads: &mut Vec<Load>) {
        let c = &mut self.chans[i];
        if let Some(b) = v["bus"].as_str() { if ["A", "B", "T"].contains(&b) { c.cfg.bus = b.into(); } }
        if let Some(f) = v["fit"].as_str() { if ["cover", "contain", "stretch"].contains(&f) { c.cfg.fit = f.into(); } }
        if let Some(s) = v["speed"].as_f64() { c.cfg.speed = clampf(s, 0.0, 4.0); }
        if let Some(col) = v["color"].as_str().and_then(hex_color) { c.cfg.color = col; }
        if let Some(l) = v["loop"].as_bool() {
            c.cfg.looping = l;
            if let Some(p) = &c.player { p.set_looping(l); }
        }
        if let Some(s) = v["sync"].as_str() { c.cfg.sync = if s == "clock" { Sync::Clock } else { Sync::Free }; }
        if let Some(t) = v["t"].as_f64() { c.cfg.t = t; }
        if let Some(t) = v["in"].as_f64() { c.cfg.inn = t.max(0.0); }
        if let Some(x) = v["d"].as_f64() { c.cfg.d = x.max(0.0); }
        if let Some(x) = v["fi"].as_f64() { c.cfg.fi = x.max(0.0); }
        if let Some(x) = v["fo"].as_f64() { c.cfg.fo = x.max(0.0); }
        if let Some(x) = v["op"].as_f64() { c.cfg.op = clampf(x, 0.0, 1.0); }
        if let Some(src) = v["src"].as_str() {
            if src != c.cfg.src || c.error.is_some() {
                let looping = c.cfg.looping;
                let start = v["start"].as_f64().unwrap_or(0.0).max(0.0);
                if let Some(l) = self.load_src(i, src, looping, start) { loads.push(l); }
            }
        }
        if let Some(f) = v["fader"].as_f64() {
            let d = v["fade"].as_f64().unwrap_or(0.0);
            self.fade_to(i, clampf(f, 0.0, 1.0), d);
        }
    }

    fn pick_ch(&self, q: &Cue) -> usize {
        let n = self.chans.len();
        if q.ch >= 0 && (q.ch as usize) < n { return q.ch as usize; }
        if n == 1 { return 0; }
        let live = self.live.as_ref().map(|l| l.ch as i64).unwrap_or(-1);
        let busy = |j: usize| j as i64 == live || self.chans[j].visible_target();
        for s in 1..=n as i64 {
            let j = ((live + s).rem_euclid(n as i64)) as usize;
            if !busy(j) { return j; }
        }
        ((live + 1).rem_euclid(n as i64)) as usize
    }

    fn go(&mut self, k: usize, loads: &mut Vec<Load>) -> Result<(), String> {
        let Some(q) = self.cues.get(k).cloned() else { return Err("fine della scaletta".into()) };
        let i = self.pick_ch(&q);
        if let Some(l) = self.load_src(i, &q.src, q.end == "loop", 0.0) { loads.push(l); }
        if q.src == "solid" {
            if let Some(col) = q.raw["color"].as_str().and_then(hex_color) { self.chans[i].cfg.color = col; }
        }
        if q.bus != "keep" && ["A", "B", "T"].contains(&q.bus.as_str()) { self.chans[i].cfg.bus = q.bus.clone(); }
        if self.live.as_ref().map(|l| l.ch) != Some(i) {
            self.chans[i].fade = None;
            self.chans[i].cfg.fader = 0.0;
        }
        self.fade_to(i, q.op, q.fi);
        if q.xo >= 0.0 {
            for j in 0..self.chans.len() {
                if j != i && (self.chans[j].cfg.fader > 0.001 || self.chans[j].fade.is_some()) { self.fade_to(j, 0.0, q.xo); }
            }
        }
        self.live = Some(Live { cue: k, ch: i, ..Default::default() });
        self.sb = k + 1;
        self.dirty = true;
        Ok(())
    }

    /// un comando dall'interfaccia. Torna le aperture da fare, oppure un errore da mostrare.
    pub fn handle(&mut self, v: &Value) -> Result<Vec<Load>, String> {
        let mut loads = Vec::new();
        let cmd = v["cmd"].as_str().unwrap_or("");
        let n = self.chans.len();
        let ch = || -> Result<usize, String> {
            v["ch"].as_u64().map(|c| c as usize).filter(|c| *c < n).ok_or_else(|| "canale non valido".to_string())
        };
        match cmd {
            "model.set" => {
                let m = &v["model"];
                if let Some(chs) = m["channels"].as_array() {
                    self.resize(chs.len());
                    for (i, c) in chs.iter().enumerate() { self.apply_cfg(i, c, &mut loads); }
                }
                if let Some(cues) = m["cues"].as_array() {
                    self.cues = cues.iter().filter(|c| c.is_object()).map(Cue::from_json).collect();
                    if let Some(l) = &self.live { if l.cue >= self.cues.len() { self.live = None; } }
                }
                if let Some(sb) = m["sb"].as_u64() { self.sb = (sb as usize).min(self.cues.len()); }
                if let Some(x) = m["master"].as_f64() { self.master = clampf(x, 0.0, 1.0); }
                self.sb = self.sb.min(self.cues.len());
            }
            "ch.set" => {
                let i = ch()?;
                self.apply_cfg(i, v, &mut loads);
            }
            "ch.load" => {
                let i = ch()?;
                let src = v["src"].as_str().ok_or("manca src")?;
                let looping = v["loop"].as_bool().unwrap_or(self.chans[i].cfg.looping);
                let start = v["start"].as_f64().unwrap_or(0.0).max(0.0);
                if let Some(l) = self.load_src(i, src, looping, start) { loads.push(l); }
                self.apply_cfg(i, &json!({ "fader": v["fader"], "fade": v["fade"], "bus": v["bus"], "fit": v["fit"], "speed": v["speed"], "color": v["color"], "sync": v["sync"], "t": v["t"], "in": v["in"] }), &mut loads);
            }
            "master" => {
                let to = clampf(v["v"].as_f64().ok_or("manca v")?, 0.0, 1.0);
                let d = v["fade"].as_f64().unwrap_or(0.0);
                if d > 0.0 { self.master_fade = Some(Fade { from: self.master, to, t0: self.now, d }); } else { self.master = to; self.master_fade = None; }
            }
            "blackout" => self.blackout = v["on"].as_bool().unwrap_or(!self.blackout),
            "cue.go" => {
                let k = v["i"].as_u64().map(|k| k as usize).unwrap_or(self.sb);
                self.go(k, &mut loads)?;
            }
            "cue.back" => {
                let k = self.live.as_ref().map(|l| l.cue).unwrap_or(self.sb);
                if k == 0 { return Err("inizio della scaletta".into()); }
                self.go(k - 1, &mut loads)?;
            }
            "cue.goto" => {
                let k = v["i"].as_u64().ok_or("manca i")? as usize;
                self.sb = k.min(self.cues.len());
            }
            "cue.pause" => {
                let Some(l) = self.live.as_mut() else { return Err("nessun cue in onda".into()) };
                l.paused = v["on"].as_bool().unwrap_or(!l.paused);
                let (ch, p) = (l.ch, l.paused);
                self.chans[ch].paused = p;
            }
            "panic" => {
                let d = v["t"].as_f64().unwrap_or(2.0);
                for j in 0..self.chans.len() { self.fade_to(j, 0.0, d); }
                self.live = None;
            }
            "state" | "ping" => {}
            _ => return Err(format!("comando sconosciuto: {cmd}")),
        }
        self.dirty = true;
        Ok(loads)
    }

    /// avanza di `dt` secondi: dissolvenze, tempo dei canali, fine dei cue
    pub fn tick(&mut self, now: f64, dt: f64, clock: (f64, bool)) -> Vec<Load> {
        self.now = now;
        let mut loads = Vec::new();
        for c in &mut self.chans {
            if let Some(f) = c.fade {
                if c.loading {
                    // la dissolvenza parte quando il file e' pronto: niente fade sul nero
                    c.fade = Some(Fade { t0: now, ..f });
                } else {
                    let k = (now - f.t0) / f.d;
                    if k >= 1.0 { c.cfg.fader = f.to; c.fade = None; } else { c.cfg.fader = f.from + (f.to - f.from) * ease(k.max(0.0)); }
                }
            }
            match c.cfg.sync {
                Sync::Free => if !c.paused && !c.loading { c.time += dt * c.cfg.speed; },
                Sync::Clock => c.time = clock.0 - c.cfg.t + c.cfg.inn,
            }
            if c.is_clip() {
                // inviluppo del clip dal tempo dello show: regge seek, pausa e loop dell'orologio
                let (rel, d) = (clock.0 - c.cfg.t, c.cfg.d);
                let mut f = if rel < 0.0 || rel > d { 0.0 } else { c.cfg.op };
                if c.cfg.fi > 0.0 { f *= (rel / c.cfg.fi).clamp(0.0, 1.0); }
                if c.cfg.fo > 0.0 { f *= ((d - rel) / c.cfg.fo).clamp(0.0, 1.0); }
                c.cfg.fader = f;
                c.fade = None;
                c.clip_on = rel >= -1.0 && rel <= d;
                if !c.clip_on { c.has_frame = false; } // fuori finestra: il frame vecchio non si mostra piu'
            }
        }
        if let Some(f) = self.master_fade {
            let k = (now - f.t0) / f.d;
            if k >= 1.0 { self.master = f.to; self.master_fade = None; } else { self.master = f.from + (f.to - f.from) * ease(k.max(0.0)); }
        }
        // fine del cue in onda (showTick della Regia)
        self.clock_playing = clock.1;
        let Some((cue, ch, paused)) = self.live.as_ref().map(|l| (l.cue, l.ch, l.paused)) else { return loads };
        let Some(q) = self.cues.get(cue).cloned() else { self.live = None; return loads };
        let c = &self.chans[ch];
        let live = self.live.as_mut().unwrap();
        if !paused && !c.loading { live.el += dt; }
        let video_dur = c.player.as_ref().filter(|p| !p.is_still()).map(|p| p.duration);
        let (mut dur, mut el) = (q.dur, live.el);
        if let Some(d) = video_dur {
            if !(q.dur > 0.0) && !c.cfg.looping { dur = d; }
            el = c.time;
        }
        if dur > 0.0 && q.end != "loop" {
            let rem = dur - el;
            if q.end == "out" && !live.ending && rem <= q.fo {
                live.ending = true;
                self.fade_to(ch, 0.0, rem.max(0.05));
            } else if q.end == "next" && !live.next_fired {
                let lead = self.cues.get(self.sb).map(|n| n.fi.max(0.0)).unwrap_or(0.0);
                if rem <= lead + 0.04 {
                    live.next_fired = true;
                    if self.sb < self.cues.len() { let _ = self.go(self.sb, &mut loads); }
                }
            } else if q.end == "hold" && video_dur.is_some() && q.dur > 0.0 && el >= q.dur && !live.held {
                live.held = true;
                self.chans[ch].paused = true;
            }
        }
        loads
    }

    /// frame nuovi dai player: `put(canale, frame)` li carica in GPU
    pub fn pull_frames(&mut self, mut put: impl FnMut(usize, &Frame)) -> u64 {
        let mut skipped = 0;
        let mut errs: Vec<f64> = Vec::new();
        let playing_clock = self.clock_playing;
        for (i, c) in self.chans.iter_mut().enumerate() {
            let Some(p) = &c.player else { continue };
            if c.is_clip() {
                // clip a tempo: frame solo nella sua finestra (dal secondo prima, con il primo frame)
                if !c.clip_on { continue; }
            } else {
                if c.cfg.sync == Sync::Clock && c.time < 0.0 { continue; }
                // canale spento: niente frame (la coda si riempie e il decoder si ferma); quando torna
                // visibile il player fa un seek al tempo giusto
                if c.has_frame && !c.visible_target() { continue; }
            }
            let (f, sk) = p.frame_for(c.time.max(0.0), c.current);
            c.skipped += sk;
            skipped += sk;
            if let Some(f) = f {
                put(i, &f);
                c.current = Some(f.t);
                c.has_frame = true;
                c.new_frames += 1;
            }
            if c.cfg.sync == Sync::Clock && playing_clock && !p.is_still() {
                if let Some(cur) = c.current {
                    let t = if c.cfg.looping { c.time } else { c.time.min(p.duration) };
                    let e = ((t - cur) * 1000.0).abs();
                    if e < 1000.0 { errs.push(e); }
                }
            }
        }
        for e in errs {
            self.clock_err.0 += 1;
            self.clock_err.1 += e;
            self.clock_err.2 = self.clock_err.2.max(e);
        }
        skipped
    }

    /// livelli da disegnare: bus A e B (per indice), poi T sopra
    pub fn layers(&self) -> Vec<Layer> {
        let gain = if self.blackout { 0.0 } else { self.master };
        let mut out = Vec::new();
        for pass in 0..2 {
            for (i, c) in self.chans.iter().enumerate() {
                if (c.cfg.bus == "T") != (pass == 1) { continue; }
                let op = (c.cfg.fader * gain) as f32;
                if op <= 0.001 { continue; }
                let kind = c.kind();
                let draw = match kind {
                    Kind::File => c.has_frame,
                    Kind::Black | Kind::Color | Kind::Test => true,
                    _ => false,
                };
                if !draw { continue; }
                let color = if kind == Kind::Black { [0.0; 3] } else { c.cfg.color };
                let fit = match c.cfg.fit.as_str() { "contain" => 1, "stretch" => 2, _ => 0 };
                out.push(Layer { ch: i, kind, op, color, fit });
            }
        }
        out
    }

    fn status(c: &Chan) -> String {
        if let Some(e) = &c.error { return format!("errore: {e}"); }
        if c.loading { return "carico".into(); }
        if c.is_clip() && !c.clip_on { return format!("fuori dal suo tempo ({:.0}-{:.0} s)", c.cfg.t, c.cfg.t + c.cfg.d); }
        match c.kind() {
            Kind::Empty => "vuoto".into(),
            Kind::Unsupported => "non supportato dal motore".into(),
            Kind::File if c.player.as_ref().is_some_and(|p| p.ended()) && !c.cfg.looping => "finito".into(),
            _ => if c.paused { "in pausa".into() } else { "pronto".into() },
        }
    }

    /// stato per le interfacce (senza la parte dell'uscita, che aggiunge il main)
    pub fn state(&self) -> Value {
        let ch: Vec<Value> = self.chans.iter().enumerate().map(|(i, c)| {
            let p = c.player.as_ref();
            let pos = p.map(|p| if p.is_still() { 0.0 } else if c.cfg.looping { c.time.rem_euclid(p.duration) } else { c.time.clamp(0.0, p.duration) });
            json!({
                "i": i, "src": c.cfg.src, "status": Engine::status(c), "fader": (c.cfg.fader * 1000.0).round() / 1000.0,
                "bus": c.cfg.bus, "fit": c.cfg.fit, "loop": c.cfg.looping, "speed": c.cfg.speed,
                "sync": if c.cfg.sync == Sync::Clock { "clock" } else { "free" },
                "pos": pos.map(|x| (x * 100.0).round() / 100.0), "dur": p.map(|p| (p.duration * 100.0).round() / 100.0),
                "fps": p.map(|p| (p.fps * 100.0).round() / 100.0), "size": p.map(|p| format!("{}x{}", p.width, p.height)),
                "decoder": p.map(|p| p.decoder.clone()), "skipped": c.skipped,
                "clip": if c.is_clip() { json!({ "t": c.cfg.t, "d": c.cfg.d, "fi": c.cfg.fi, "fo": c.cfg.fo, "op": c.cfg.op }) } else { Value::Null },
            })
        }).collect();
        let live = self.live.as_ref().map(|l| {
            let q = &self.cues[l.cue];
            let c = &self.chans[l.ch];
            let video = c.player.as_ref().filter(|p| !p.is_still());
            let dur = if q.dur > 0.0 { q.dur } else if let (Some(p), false) = (video, c.cfg.looping) { p.duration } else { 0.0 };
            let el = if video.is_some() { c.time } else { l.el };
            json!({ "i": l.cue, "ch": l.ch, "name": q.name, "src": q.src, "end": q.end, "el": (el * 10.0).round() / 10.0,
                    "dur": (dur * 10.0).round() / 10.0, "paused": l.paused, "held": l.held })
        });
        json!({ "ch": ch, "cues": self.cues.len(), "sb": self.sb, "live": live,
                "master": (self.master * 1000.0).round() / 1000.0, "blackout": self.blackout })
    }

    /// modello da salvare su disco (riparte da qui dopo un riavvio)
    pub fn model(&self) -> Value {
        let ch: Vec<Value> = self.chans.iter().map(|c| json!({
            "src": c.cfg.src, "fader": c.cfg.fader, "bus": c.cfg.bus, "fit": c.cfg.fit, "loop": c.cfg.looping, "speed": c.cfg.speed,
            "color": format!("#{:02x}{:02x}{:02x}", (c.cfg.color[0] * 255.0) as u8, (c.cfg.color[1] * 255.0) as u8, (c.cfg.color[2] * 255.0) as u8),
            "sync": if c.cfg.sync == Sync::Clock { "clock" } else { "free" }, "t": c.cfg.t, "in": c.cfg.inn,
            "d": c.cfg.d, "fi": c.cfg.fi, "fo": c.cfg.fo, "op": c.cfg.op,
            "start": if c.kind() == Kind::File { c.time.max(0.0) } else { 0.0 },
        })).collect();
        let cues: Vec<Value> = self.cues.iter().map(|q| q.raw.clone()).collect();
        let live = self.live.as_ref().map(|l| json!({ "cue": l.cue, "ch": l.ch, "el": l.el, "paused": l.paused, "held": l.held }));
        json!({ "v": 1, "channels": ch, "cues": cues, "sb": self.sb, "master": self.master, "live": live })
    }

    /// riprende un modello salvato: canali con la loro posizione, cue in onda senza rifare il GO
    pub fn restore(&mut self, m: &Value, elapsed: f64) -> Vec<Load> {
        let mut loads = Vec::new();
        let mut m2 = m.clone();
        // i file ripartono da dove erano, piu' il tempo passato da quando e' stato salvato
        if let Some(chs) = m2["channels"].as_array_mut() {
            for c in chs.iter_mut() {
                if let Some(s) = c["start"].as_f64() { c["start"] = json!(s + elapsed); }
            }
        }
        let _ = self.handle(&json!({ "cmd": "model.set", "model": m2 })).map(|l| loads.extend(l));
        if let Some(l) = m.get("live").filter(|l| l.is_object()) {
            let (cue, ch) = (l["cue"].as_u64().unwrap_or(0) as usize, l["ch"].as_u64().unwrap_or(0) as usize);
            if cue < self.cues.len() && ch < self.chans.len() {
                let paused = l["paused"].as_bool().unwrap_or(false);
                let el = l["el"].as_f64().unwrap_or(0.0) + if paused { 0.0 } else { elapsed };
                self.live = Some(Live { cue, ch, el, paused, held: l["held"].as_bool().unwrap_or(false), ..Default::default() });
                self.chans[ch].paused = paused;
            }
        }
        self.dirty = false;
        loads
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eng() -> Engine {
        let mut e = Engine::new(PathBuf::from("C:/video"), 4);
        e.handle(&json!({ "cmd": "model.set", "model": { "cues": [
            { "name": "uno", "src": "solid", "fi": 1, "xo": 1, "end": "next", "dur": 3 },
            { "name": "due", "src": "testcard", "fi": 0.5, "xo": 2, "end": "out", "dur": 4, "fo": 1 },
            { "name": "tre", "src": "black", "fi": 0, "xo": 0 },
        ] } })).unwrap();
        e
    }

    fn run(e: &mut Engine, from: f64, to: f64) {
        let mut t = from;
        while t < to - 1e-9 {
            t += 0.01;
            e.tick(t, 0.01, (0.0, false));
        }
    }

    #[test]
    fn go_dissolvenza_e_next() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "cue.go" })).unwrap();
        assert_eq!(e.sb, 1);
        run(&mut e, 0.0, 0.5);
        let f = e.chans[0].cfg.fader;
        assert!(f > 0.3 && f < 0.7, "a meta' dissolvenza: {f}");
        run(&mut e, 0.5, 2.0);
        assert!((e.chans[0].cfg.fader - 1.0).abs() < 1e-9);
        // "next": il cue 2 parte a dur - fi del cue dopo = 2,5 s, su un altro canale
        run(&mut e, 2.0, 2.6);
        assert_eq!(e.sb, 2);
        assert_eq!(e.live.as_ref().unwrap().ch, 1);
        assert_eq!(e.chans[1].kind, Some(Kind::Test));
        // il cue 1 sfuma in xo = 2 s
        run(&mut e, 2.6, 5.0);
        assert!(e.chans[0].cfg.fader < 1e-9);
        // "out": dur 4, fo 1: a 3 s dal GO comincia a sfumare, a 4 s e' spento
        run(&mut e, 5.0, 6.65);
        assert!(e.live.as_ref().unwrap().ending);
        run(&mut e, 6.65, 7.0);
        assert!(e.chans[1].cfg.fader < 1e-9);
    }

    #[test]
    fn livelli_master_blackout() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "ch.set", "ch": 2, "src": "solid", "color": "#ff0000", "fader": 1, "bus": "T" })).unwrap();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "testcard", "fader": 0.5 })).unwrap();
        let l = e.layers();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].ch, 0); // A sotto
        assert_eq!(l[1].ch, 2); // T sopra
        assert_eq!(l[1].color, [1.0, 0.0, 0.0]);
        e.handle(&json!({ "cmd": "master", "v": 0.5 })).unwrap();
        assert!((e.layers()[0].op - 0.25).abs() < 1e-6);
        e.handle(&json!({ "cmd": "blackout", "on": true })).unwrap();
        assert!(e.layers().is_empty());
    }

    #[test]
    fn file_attende_il_caricamento() {
        let mut e = eng();
        let loads = e.handle(&json!({ "cmd": "model.set", "model": { "cues": [{ "src": "m:cartella/clip.mp4", "fi": 1, "end": "hold" }] } }))
            .and_then(|_| e.handle(&json!({ "cmd": "cue.go" }))).unwrap();
        assert_eq!(loads.len(), 1);
        assert!(loads[0].path.ends_with("clip.mp4"));
        // finche' il file si apre la dissolvenza non parte e il cue non avanza
        run(&mut e, 0.0, 3.0);
        assert!(e.chans[0].cfg.fader < 1e-9);
        assert!(e.layers().is_empty());
        assert_eq!(Engine::status(&e.chans[0]), "carico");
        // un file che non si apre: errore nello stato, il motore va avanti
        e.loaded(0, loads[0].serial, Err(anyhow::anyhow!("file non trovato")));
        assert!(Engine::status(&e.chans[0]).starts_with("errore"));
        assert!(e.handle(&json!({ "cmd": "ch.load", "ch": 1, "src": "m:../fuori.mp4" })).unwrap().is_empty());
        assert!(e.chans[1].error.is_some());
    }

    #[test]
    fn clip_a_tempo_segue_l_orologio() {
        let mut e = Engine::new(PathBuf::from("C:/video"), 2);
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "testcard", "sync": "clock", "t": 10, "d": 8, "fi": 2, "fo": 2, "op": 0.8 })).unwrap();
        let at = |e: &mut Engine, pos: f64| { e.tick(0.0, 0.0, (pos, true)); e.chans[0].cfg.fader };
        assert_eq!(at(&mut e, 5.0), 0.0);
        assert!((at(&mut e, 11.0) - 0.4).abs() < 1e-9); // a meta' dell'entrata
        assert!((at(&mut e, 14.0) - 0.8).abs() < 1e-9);
        assert!((at(&mut e, 17.0) - 0.4).abs() < 1e-9); // a meta' dell'uscita
        assert_eq!(at(&mut e, 19.0), 0.0);
        assert_eq!(at(&mut e, 12.0), 0.8); // seek indietro: si ricalcola
        assert!((e.chans[0].time - 2.0).abs() < 1e-9);
    }

    #[test]
    fn back_panic_e_ripresa() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "cue.go", "i": 1 })).unwrap();
        e.handle(&json!({ "cmd": "cue.back" })).unwrap();
        assert_eq!(e.live.as_ref().unwrap().cue, 0);
        run(&mut e, 0.0, 1.5);
        let m = e.model();
        let mut e2 = Engine::new(PathBuf::from("C:/video"), 1);
        e2.restore(&m, 0.5);
        assert_eq!(e2.chans.len(), 4);
        assert_eq!(e2.live.as_ref().unwrap().cue, 0);
        assert!(e2.live.as_ref().unwrap().el > 1.9);
        let ch = e2.live.as_ref().unwrap().ch;
        assert!((e2.chans[ch].cfg.fader - 1.0).abs() < 1e-6);
        e.handle(&json!({ "cmd": "panic", "t": 0 })).unwrap();
        assert!(e.live.is_none());
        assert!(e.layers().is_empty());
    }
}
