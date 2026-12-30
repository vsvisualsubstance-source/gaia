//! Logica del motore (docs/motore-video.md, fase 1): canali, dissolvenze, master, blackout e
//! scaletta con GO, e mixer/uscite della Regia web (regia.model, regia.frame). Niente GPU qui: il
//! compositore chiede cosa disegnare (`scene`) e i frame
//! nuovi (`pull_frames`). I file si aprono fuori dal thread di render: `tick` e `handle` tornano
//! le richieste di caricamento (`Load`) e il main le esegue in un thread, poi chiama `loaded`.
//!
//! La scaletta segue la Regia web (plancia/regia/index.html, showGo/showTick): un cue sceglie un
//! canale libero (o il suo `ch`), carica la sorgente, porta il fader a `op` in `fi` secondi e
//! spegne gli altri canali in `xo` secondi. Fine del cue: `hold` resta, `loop` ripete, `next`
//! lancia il cue dopo (in anticipo del suo `fi`), `out` sfuma a nero in `fo`.

mod vtl;
mod acue;
mod link;
use crate::mapping::Map;
use gaia_link::maschere::Maschera;
use crate::player::{Frame, Player};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const MAXCH: usize = 16;

/// generatori disegnati dalla GPU (comp.rs, shader `gen`): stessi nomi della Regia web
pub const GENS: [&str; 11] = ["black", "solid", "testcard", "bars", "gradient", "plasma", "tunnel", "grid", "noise", "strobe", "particles"];
/// codice per il compositore di una sorgente "canvas:<nome>": immagini disegnate dalla Regia (testo)
pub const GK_CANVAS: u32 = 12;
/// codice per il compositore del generatore "tessuto" (tessuto.rs): simulazione con stato sulla GPU
pub const GK_TESSUTO: u32 = 13;
/// codice per il compositore del generatore "corde" (corde.rs): segmenti dalla CPU, disegno sulla GPU
pub const GK_CORDE: u32 = 14;
/// codice del generatore "creste" (creste.rs): campo dal thread, onda sulla GPU
pub const GK_CRESTE: u32 = 15;
/// codice del generatore "lava" (lava.rs, Tessuto Lava v2): simulazione con stato sulla GPU
pub const GK_LAVA: u32 = 16;
/// codice del generatore "cellule" (cellule.rs, Tessuto Cellule v2): flusso con stato sulla GPU
pub const GK_CELLULE: u32 = 17;
/// codice del generatore "testi" (testi.rs, Tessuto Testi v2): lettere nello spazio, datamosh
pub const GK_TESTI: u32 = 18;
/// codice del generatore "veli" (veli.rs, Tessuto Veli v3): veli di punti e fili piegati dal rumore
pub const GK_VELI: u32 = 19;
/// codice del generatore "corde2" (corde2.rs, Tessuto Corde): ventagli di corde tese; "corde" resta la vecchia
pub const GK_CORDE2: u32 = 20;
/// codice del generatore "creste2" (creste2.rs, Tessuto Creste): file di creste; "creste" resta la vecchia
pub const GK_CRESTE2: u32 = 21;
/// codice del generatore "rilievo" (rilievo.rs, Tessuto Rilievo): paesaggio in controluce, camera 3D
pub const GK_RILIEVO: u32 = 22;
/// codice del generatore "linee" (linee.rs, Tessuto Linee): fili di luce in 3D
pub const GK_LINEE: u32 = 23;
/// codice del generatore "rette" (rette.rs, Tessuto Rette): reti, laser, rettangoli, cubi, tunnel
pub const GK_RETTE: u32 = 24;
/// codice del generatore "fluido" (fluido.rs, Tessuto Fluido): acqua, gocce, schizzi
pub const GK_FLUIDO: u32 = 25;
/// codice del generatore "plexus" (plexus.rs, Tessuto Plexus): punti collegati fra loro
pub const GK_PLEXUS: u32 = 26;
/// codice del generatore "wireframe" (wireframe.rs, Tessuto Wireframe): maglie organiche a fil di ferro
pub const GK_WIREFRAME: u32 = 27;
/// codice del generatore "cristalli" (cristalli.rs, Tessuto Cristalli): cristalli che crescono e ghiaccio
pub const GK_CRISTALLI: u32 = 28;
/// codice del generatore "micelio" (micelio.rs, Tessuto Micelio): particelle che annusano la loro traccia
pub const GK_MICELIO: u32 = 29;
/// codice del generatore "tavole" (tavole.rs, Tessuto Tavole): disegni tecnici che si tracciano da soli
pub const GK_TAVOLE: u32 = 30;
/// codice del generatore "blob" (blob.rs, Tessuto Blob): trova e numera le macchie degli altri canali
pub const GK_BLOB: u32 = 31;
/// codice del generatore "spectra2" (spectra2.rs, Tessuto Spectra2): tredici strumenti che misurano il suono
pub const GK_SPECTRA2: u32 = 32;
/// codice del generatore "dati" (dati.rs, Tessuto Dati): undici modi di far vedere numeri che scorrono
pub const GK_DATI: u32 = 35;
/// codice del generatore "processi" (processi.rs, Tessuto Processi): elementi semplici che lasciano il segno delle loro relazioni
pub const GK_PROCESSI: u32 = 34;
/// codice del generatore "griglie" (griglie.rs, Tessuto Griglie): griglie di celle che scattano a tempo
pub const GK_GRIGLIE: u32 = 33;

/// clip a tempo (ch.set con sync "clock" e durata): il file si apre un secondo prima del suo inizio,
/// cosi' il primo frame e' pronto
const CLIP_PREROLL: f64 = 1.0;

/// percorso di un file: "m:<relativo>" nella cartella video (niente ".."), oppure assoluto
fn resolve_in(video_dir: &Path, src: &str) -> Result<PathBuf, String> {
    if let Some(rel) = src.strip_prefix("m:") {
        if rel.split(['/', '\\']).any(|p| p == "..") { return Err("percorso non valido".into()); }
        return Ok(video_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR)));
    }
    let p = Path::new(src);
    if p.is_absolute() { Ok(p.to_path_buf()) } else { Err(format!("sorgente sconosciuta: {src}")) }
}

/// carica una sorgente nel canale `c` (numero `id`); torna la richiesta di apertura se e' un file o dal vivo
fn load_into(c: &mut Chan, id: usize, src: &str, looping: bool, start: f64, video_dir: &Path) -> Option<Load> {
    let same_file = c.cfg.src == src && c.kind() == Kind::File && c.error.is_none();
    let path = resolve_in(video_dir, src);
    if c.cfg.src != src { c.rampe.chiudi(&mut c.cfg); }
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
    c.pend = None;
    c.current = None;
    c.time = start;
    c.loading = false;
    let kind = match src {
        "" => Kind::Empty,
        "test" => Kind::Gen(3),
        "tessuto" => Kind::Gen(GK_TESSUTO),
        "corde" => Kind::Gen(GK_CORDE),
        "creste" => Kind::Gen(GK_CRESTE),
        "lava" => Kind::Gen(GK_LAVA),
        "cellule" => Kind::Gen(GK_CELLULE),
        "testi" => Kind::Gen(GK_TESTI),
        "veli" => Kind::Gen(GK_VELI),
        "corde2" => Kind::Gen(GK_CORDE2),
        "creste2" => Kind::Gen(GK_CRESTE2),
        "rilievo" => Kind::Gen(GK_RILIEVO),
        "linee" => Kind::Gen(GK_LINEE),
        "rette" => Kind::Gen(GK_RETTE),
        "fluido" => Kind::Gen(GK_FLUIDO),
        "dati" => Kind::Gen(GK_DATI),
        "processi" => Kind::Gen(GK_PROCESSI),
        "griglie" => Kind::Gen(GK_GRIGLIE),
        "plexus" => Kind::Gen(GK_PLEXUS),
        "wireframe" => Kind::Gen(GK_WIREFRAME),
        "cristalli" => Kind::Gen(GK_CRISTALLI),
        "micelio" => Kind::Gen(GK_MICELIO),
        "tavole" => Kind::Gen(GK_TAVOLE),
        "blob" => Kind::Gen(GK_BLOB),
        "spectra2" => Kind::Gen(GK_SPECTRA2),
        s if GENS.contains(&s) => Kind::Gen(code_of(&GENS, s) + 1),
        s if s.starts_with("canvas:") || s == "text" || s == "spectra" => Kind::Canvas,
        s if s.starts_with("cam:") || s.starts_with("ndi:") || s == "live:test" => Kind::Live,
        s if s.starts_with("m:") || Path::new(s).is_absolute() => Kind::File,
        _ => Kind::Unsupported,
    };
    c.kind = Some(kind);
    c.retry_at = None;
    if kind == Kind::Live {
        c.loading = true;
        return Some(Load { ch: id, serial: c.serial, path: src.to_string(), looping: false, start: 0.0, live: true });
    }
    if kind != Kind::File { return None; }
    match path {
        Ok(p) => {
            c.loading = true;
            c.pending_start = start;
            Some(Load { ch: id, serial: c.serial, path: p.to_string_lossy().into_owned(), looping, start, live: false })
        }
        Err(e) => {
            c.error = Some(e);
            None
        }
    }
}

/// un passo di un canale: dissolvenza, tempo, inviluppo del clip a tempo
fn tick_chan(c: &mut Chan, now: f64, dt: f64, clock: (f64, bool)) {
    if c.cfg.fx.hspin != 0.0 { c.hph = (c.hph + c.cfg.fx.hspin * dt as f32).rem_euclid(360.0); }
    c.velo = if (c.velo - c.velo_a).abs() < 0.002 { c.velo_a } else { c.velo + (c.velo_a - c.velo) * (1.0 - (-dt / 0.05).exp()) };
    c.rampe.tick(&mut c.cfg, now);
    if let Some(mut d) = c.dis {
        // parte quando la clip nuova ha il primo frame; se non si apre si va al trasparente
        let attesa = c.error.is_none() && !matches!(c.kind(), Kind::Empty | Kind::Gen(_)) && !c.has_frame;
        if d.t0.is_none() && !attesa { d.t0 = Some(now); }
        let k = d.t0.map_or(0.0, |t| (now - t) / d.d);
        d.k = ease(k.clamp(0.0, 1.0));
        c.dis = if k >= 1.0 { None } else { Some(d) };
    }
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
        c.clip_on = rel >= -CLIP_PREROLL && rel <= d;
        if !c.clip_on { c.has_frame = false; } // fuori finestra: il frame vecchio non si mostra piu'
    }
}

/// sorgente dal vivo caduta: si riapre dopo 3 s (webcam ricollegata, NDI tornato)
fn live_retry(c: &mut Chan, id: usize, now: f64, loads: &mut Vec<Load>) {
    if c.kind() != Kind::Live { return; }
    if let Some(e) = c.player.as_ref().and_then(|p| p.live_error()) {
        c.player = None;
        c.has_frame = false;
        c.error = Some(e);
        c.retry_at = Some(now + 3.0);
    }
    if c.retry_at.is_some_and(|t| now >= t) && !c.loading {
        c.retry_at = None;
        c.error = None;
        c.serial += 1;
        c.loading = true;
        loads.push(Load { ch: id, serial: c.serial, path: c.cfg.src.clone(), looping: false, start: 0.0, live: true });
    }
}

/// frame nuovi di un canale; torna i frame saltati
fn pull_one(id: usize, c: &mut Chan, extra: &[usize], playing_clock: bool, errs: &mut Vec<f64>) -> u64 {
    let Some(p) = &c.player else { return 0 };
    if c.is_clip() {
        // clip a tempo: frame solo nella sua finestra (dal secondo prima, con il primo frame)
        if !c.clip_on { return 0; }
    } else {
        if c.cfg.sync == Sync::Clock && c.time < 0.0 { return 0; }
        // canale spento: niente frame (la coda si riempie e il decoder si ferma); quando torna
        // visibile il player fa un seek al tempo giusto
        if c.has_frame && !c.visible_target() && !extra.contains(&id) { return 0; }
    }
    let (f, sk) = p.frame_for(c.time.max(0.0), c.current);
    c.skipped += sk;
    if let Some(f) = f {
        c.current = Some(f.t);
        c.pend = Some(f);
        c.has_frame = true;
        c.new_frames += 1;
    }
    // dal vivo (NDI, webcam) non ha una posizione nel tempo: niente scarto dall'orologio (8/12/2026,
    // le clip NDI della timeline davano ~480 ms fissi nel log)
    if c.cfg.sync == Sync::Clock && playing_clock && !p.is_still() && !p.live {
        if let Some(cur) = c.current {
            let t = if c.cfg.looping { c.time } else { c.time.min(p.duration) };
            let e = ((t - cur) * 1000.0).abs();
            if e < 1000.0 { errs.push(e); }
        }
    }
    sk
}

/// un canale da disegnare (None se non c'e' niente da mostrare)
fn draw_of(c: &Chan, id: usize, used: bool) -> Option<ChanDraw> {
    let gk = match c.kind() {
        Kind::File | Kind::Live if c.has_frame => 0,
        Kind::Canvas if c.has_frame => GK_CANVAS,
        Kind::Gen(g) => g,
        // la clip nuova non c'e' ancora (o il canale si svuota): intanto si vede la foto di quella vecchia
        _ if c.dis.is_some() => 1,
        _ => return None,
    };
    let dis = c.dis.map_or(Dissolve::default(), |d| Dissolve { n: c.dis_n, k: d.k as f32, vuoto: gk == 1 && c.kind() != Kind::Gen(1) });
    let a = (c.level() * (1.0 - c.velo)) as f32;
    if a <= 0.0005 && !used { return None; }
    let bus = match c.cfg.bus.as_str() { "B" => 1, "T" => 2, _ => 0 };
    let fit = match c.cfg.fit.as_str() { "contain" => 1, "stretch" => 2, _ => 0 };
    let color = if gk == 1 { [0.0; 3] } else { c.cfg.color };
    let mut fx = c.cfg.fx;
    fx.fhue += c.hph;
    Some(ChanDraw { ch: id, lite: 0, gk, a, bus, blend: c.cfg.blend, color, hue: c.cfg.hue as f32, t: c.time as f32, fit, crop: c.cfg.crop.map(|x| x as f32), fx, up: c.cfg.up as f32, still: c.player.as_ref().is_some_and(|p| p.is_still()), tes: c.cfg.tes, ear: [0.0; 4], cde: c.cfg.cde, cear: Default::default(), crs: c.cfg.crs, cel: c.cfg.cel, tst: c.cfg.tst.clone(), vel: c.cfg.vel, cd2: c.cfg.cd2, cr2: c.cfg.cr2, ril: c.cfg.ril, lne: c.cfg.lne, rtt: c.cfg.rtt, flu: c.cfg.flu, dat: c.cfg.dat, prc: c.cfg.prc, gri: c.cfg.gri, plx: c.cfg.plx, wfr: c.cfg.wfr, cri: c.cfg.cri, mic: c.cfg.mic.clone(), tav: c.cfg.tav, blb: c.cfg.blb, sp2: c.cfg.sp2, lava: c.cfg.lava, pv: false, dis })
}
/// blend mode della Regia (canvas globalCompositeOperation), nell'ordine dello shader
pub const BLENDS: [&str; 20] = ["source-over", "lighter", "screen", "multiply", "overlay", "difference", "exclusion", "lighten", "darken",
    "color-dodge", "color-burn", "hard-light", "soft-light", "hue", "saturation", "color", "luminosity", "add50", "diff50", "subtract"];
/// transizioni A/B della Regia, nell'ordine dello shader
pub const TRANS: [&str; 7] = ["dissolve", "add", "dip", "blend", "wipeL", "wipeV", "iris"];

/// effetti da un oggetto JSON: solo le chiavi date, con i limiti dei cursori della Regia web
fn apply_fx(fx: &mut Fx, o: &serde_json::Map<String, Value>) {
    for (k, x) in o {
        let Some(x) = x.as_f64() else { continue };
        let x = x as f32;
        match k.as_str() {
            "zoom" => fx.zoom = x.clamp(0.25, 4.0), "rot" => fx.rot = x.clamp(-180.0, 180.0),
            "fhue" => fx.fhue = x.clamp(-180.0, 180.0), "hspin" => fx.hspin = x.clamp(-360.0, 360.0),
            "sat" => fx.sat = x.clamp(0.0, 300.0), "bri" => fx.bri = x.clamp(0.0, 200.0), "con" => fx.con = x.clamp(0.0, 300.0),
            "inv" => fx.inv = x.clamp(0.0, 1.0), "blur" => fx.blur = x.clamp(0.0, 40.0), "noise" => fx.noise = x.clamp(0.0, 1.0),
            "deform" => fx.deform = x.clamp(0.0, 1.0), "dfreq" => fx.dfreq = x.clamp(1.0, 20.0),
            "depth" => fx.depth = x.clamp(0.0, 1.0), "dsty" => fx.dsty = x.round().clamp(0.0, 2.0),
            "stereo" => fx.stereo = x.clamp(0.0, 1.0), "smode" => fx.smode = x.round().clamp(0.0, 1.0),
            _ => {}
        }
    }
}
fn fx_json(f: &Fx) -> Value {
    json!({ "zoom": f.zoom, "rot": f.rot, "fhue": f.fhue, "hspin": f.hspin, "inv": f.inv, "blur": f.blur, "bri": f.bri, "con": f.con,
            "sat": f.sat, "noise": f.noise, "deform": f.deform, "dfreq": f.dfreq,
            "depth": f.depth, "dsty": f.dsty, "stereo": f.stereo, "smode": f.smode })
}
fn code_of(list: &[&str], s: &str) -> u32 { list.iter().position(|x| *x == s).unwrap_or(0) as u32 }

/// effetti per canale, gia' calcolati dalla Regia (audio compreso): computeEff + fx
#[derive(Clone, Copy, Debug)]
pub struct Fx {
    pub zoom: f32,
    pub rot: f32,
    pub fhue: f32,
    pub inv: f32,
    pub blur: f32,
    pub bri: f32,
    pub con: f32,
    pub sat: f32,
    pub noise: f32,
    pub deform: f32,
    pub dfreq: f32,
    /// rotazione della tinta in gradi al secondo, animata dal motore (Regia nativa); la Regia web
    /// la manda gia' dentro fhue e qui resta 0
    pub hspin: f32,
    /// profondita' finta dalla luminosita' (22/12): quanto (0..1) e stile 0 Kinect, 1 linee, 2 punti
    pub depth: f32,
    pub dsty: f32,
    /// stereoscopia dalla stessa profondita': quanto (0..1), modo 0 anaglifo rosso/ciano, 1 affiancato
    pub stereo: f32,
    pub smode: f32,
}

impl Default for Fx {
    fn default() -> Self { Self { zoom: 1.0, rot: 0.0, fhue: 0.0, inv: 0.0, blur: 0.0, bri: 100.0, con: 100.0, sat: 100.0, noise: 0.0, deform: 0.0, dfreq: 4.0, hspin: 0.0, depth: 0.0, dsty: 0.0, stereo: 0.0, smode: 0.0 } }
}

/// bande della reattivita' audio, nell'ordine della Regia web (ABANDS); 0 = spenta
pub const ABANDS: [&str; 6] = ["off", "low", "mid", "high", "level", "beat"];
/// effetti mossi dall'audio (ATGT della Regia web)
pub const ATGT: [&str; 5] = ["scale", "noise", "deform", "color", "spin"];

/// reattivita' audio di un canale: per ogni effetto di ATGT la banda (indice in ABANDS) e quanto
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aud {
    pub t: [(u8, f32); 5],
}

impl Default for Aud {
    // defAud della Regia web: tutto spento, quantita' 0,4 / 0,6 / 0,5 / 0,5 / 0,5
    fn default() -> Self { Aud { t: [(0, 0.4), (0, 0.6), (0, 0.5), (0, 0.5), (0, 0.5)] } }
}

impl Aud {
    fn json(&self) -> Value {
        let mut o = serde_json::Map::new();
        for (k, (b, a)) in ATGT.iter().zip(self.t) { o.insert((*k).into(), json!({ "b": ABANDS[b as usize], "a": (a * 1000.0).round() / 1000.0 })); }
        Value::Object(o)
    }
    /// solo le chiavi date: {scale: {b: "low", a: 0.4}, ...}
    fn apply(&mut self, v: &Value) {
        for (i, k) in ATGT.iter().enumerate() {
            let x = &v[*k];
            if let Some(b) = x["b"].as_str() { if let Some(n) = ABANDS.iter().position(|z| *z == b) { self.t[i].0 = n as u8; } }
            if let Some(a) = x["a"].as_f64() { self.t[i].1 = (a as f32).clamp(0.0, 2.0); }
        }
    }
}

/// FX audio propri di un cue o di una clip ("aud": {scale: {b, a}, ...}); le chiavi che mancano
/// partono da spente
pub fn clip_aud(v: &Value) -> Option<Aud> {
    v["aud"].is_object().then(|| {
        let mut a = Aud::default();
        a.apply(&v["aud"]);
        a
    })
}

/// valori di un canale che una scena porta dove vuole nel tempo della transizione
#[derive(Clone, Copy, Debug)]
pub struct Morph {
    pub hue: f64,
    pub speed: f64,
    pub fx: Fx,
    pub aud_a: [f32; 5],
}

/// scena in corso: per ogni canale da dove a dove (None = canale toccato a mano: non si anima piu')
#[derive(Clone, Debug)]
pub struct SceneRun {
    pub t0: f64,
    pub d: f64,
    pub ch: Vec<Option<(Morph, Morph)>>,
}

fn lerp_fx(a: &Fx, b: &Fx, k: f32) -> Fx {
    let l = |x: f32, y: f32| x + (y - x) * k;
    Fx { zoom: l(a.zoom, b.zoom), rot: l(a.rot, b.rot), fhue: l(a.fhue, b.fhue), inv: l(a.inv, b.inv), blur: l(a.blur, b.blur), bri: l(a.bri, b.bri),
         con: l(a.con, b.con), sat: l(a.sat, b.sat), noise: l(a.noise, b.noise), deform: l(a.deform, b.deform), dfreq: l(a.dfreq, b.dfreq), hspin: l(a.hspin, b.hspin),
         depth: l(a.depth, b.depth), dsty: if k < 0.5 { a.dsty } else { b.dsty }, stereo: l(a.stereo, b.stereo), smode: if k < 0.5 { a.smode } else { b.smode } }
}

pub const SCENES: usize = 8;

/// sorgente e regolazioni della reattivita' audio (S.audio della Regia web)
#[derive(Clone, Debug, PartialEq)]
pub struct AudioCfg {
    /// "off", "motore" (VBAN dal motore audio), "in:NOME" (ingresso della scheda; "in:" = predefinito), "clip" (audio delle clip, Standalone) o "both:NOME" (ingresso + clip)
    pub src: String,
    pub gain: f32,
    pub release: f32,
    pub beat_th: f32,
}

impl Default for AudioCfg {
    fn default() -> Self { AudioCfg { src: "off".into(), gain: 1.8, release: 0.6, beat_th: 1.4 } }
}

/// un'uscita della Regia (defOut): ritaglio dalla sorgente, bordi sfumati, specchio, luminosita', mapping
#[derive(Clone, Debug)]
pub struct OutCfg {
    pub id: i64,
    pub name: String,
    pub src: String,       // pgm, A, B, c<n>
    pub crop: [f32; 4],    // x, y, w, h in 0..1
    pub feather: [f32; 4], // sinistra, destra, alto, basso in 0..1
    pub mirror: bool,
    pub bri: f32,
    pub mon: String, // monitor del motore: "*" = quello di --monitor, "" = nessuno
    pub map: Map,
    pub show: bool, // griglia e punti del mapping sull'uscita (tasto G, Identifica)
    pub mesh: bool, // modo mesh (punti della griglia) invece del corner pin
    pub sel: usize, // punto selezionato nell'editor della Regia
    // Regia v56 (28/12/2026): contrasto, slice (altre parti della sorgente su altre zone), maschere
    pub con: f32,
    pub main_on: bool, // la slice principale (i campi qui sopra) e' accesa
    pub slice: Vec<Slice>,
    pub mk: Vec<Maschera>,
    pub el: (bool, i64), // elemento nell'editor: (e' una maschera, indice; -1 = slice principale)
}

/// una slice in piu' (`sl` della Regia): ritaglio, bordi e mapping suoi; il resto e' dell'uscita
#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub on: bool,
    pub crop: [f32; 4],
    pub feather: [f32; 4],
    pub map: Map,
    pub mesh: bool,
}

impl Slice {
    fn from_json(o: &Value) -> Slice {
        let f = |k: &str, d: f64| (o[k].as_f64().unwrap_or(d) / 100.0) as f32;
        // il modo sta accanto a map nell'uscita (engModel), dentro nelle slice (formato del set)
        let mode = o["mode"].as_str().or(o["map"]["mode"].as_str());
        Slice { on: o["on"].as_bool().unwrap_or(true), crop: [f("x", 0.0), f("y", 0.0), f("w", 100.0), f("h", 100.0)],
                feather: [f("fl", 0.0), f("fr", 0.0), f("ft", 0.0), f("fb", 0.0)], map: Map::from_json(&o["map"]), mesh: mode == Some("mesh") }
    }
}

impl Default for OutCfg {
    fn default() -> Self {
        OutCfg { id: 0, name: String::new(), src: "pgm".into(), crop: [0.0, 0.0, 1.0, 1.0], feather: [0.0; 4], mirror: false, bri: 1.0, mon: "*".into(),
                 map: Map::default(), show: false, mesh: false, sel: 0, con: 1.0, main_on: true, slice: Vec::new(), mk: Vec::new(), el: (false, -1) }
    }
}

impl OutCfg {
    /// quello che si disegna, dal basso: slice principale e slice accese, con l'indice (-1 = principale)
    pub fn parti(&self) -> Vec<(i64, [f32; 4], [f32; 4], &Map, bool)> {
        let mut v = Vec::with_capacity(1 + self.slice.len());
        if self.main_on { v.push((-1, self.crop, self.feather, &self.map, self.mesh)); }
        v.extend(self.slice.iter().enumerate().filter(|(_, s)| s.on).map(|(i, s)| (i as i64, s.crop, s.feather, &s.map, s.mesh)));
        v
    }
}

/// ritaglio (19/12): {l, t, r, b} in frazioni (solo le chiavi date), "reset" = niente ritaglio.
/// Ogni lato al massimo 0.45, cosi' resta sempre almeno il 10 % dell'immagine
pub fn apply_crop(c: &mut [f64; 4], v: &Value) {
    if v.as_str() == Some("reset") { *c = [0.0; 4]; return; }
    for (k, key) in ["l", "t", "r", "b"].iter().enumerate() {
        if let Some(x) = v[*key].as_f64() { c[k] = clampf(x, 0.0, 0.45); }
    }
}
pub fn crop_json(c: &[f64; 4]) -> Value {
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    json!({ "l": r(c[0]), "t": r(c[1]), "r": r(c[2]), "b": r(c[3]) })
}

/// un canale da disegnare in questo frame
pub struct ChanDraw {
    pub ch: usize,
    /// Protezione fps: quanto e' ridotto il quadro del Tessuto (protezione.rs `righe`), 0 = intero
    pub lite: u8,
    pub gk: u32, // 0 = video/immagine, poi 1 + indice in GENS
    pub a: f32,
    pub bus: u8, // 0 A, 1 B, 2 T
    pub blend: u32,
    pub color: [f32; 3],
    pub hue: f32,
    pub t: f32,
    pub fit: u32, // 0 cover, 1 contain, 2 stretch
    pub crop: [f32; 4], // ritaglio della sorgente: sinistra, sopra, destra, sotto (frazioni)
    pub fx: Fx,
    pub up: f32, // upscaler: 0 spento, nitidezza 0..1
    pub still: bool, // immagine ferma: l'upscaler NVIDIA (fatto per il video compresso) non la tocca
    pub tes: crate::tessuto::Params,
    /// audio per il Tessuto: bassi, medi, alti, colpo (zero se il canale non ascolta)
    pub ear: crate::tessuto::Ear,
    /// Corde cinetiche: parametri e audio (on = il canale ascolta)
    pub cde: crate::corde::Cde,
    pub cear: crate::corde::Ear,
    /// Creste: generatore e onda di colore su ogni sorgente
    pub crs: crate::creste::Crs,
    /// Lava (Tessuto Lava v2); l'audio e' in `ear`
    pub lava: crate::lava::Lava,
    /// Cellule (Tessuto Cellule v2); l'audio e' in `ear`
    pub cel: crate::cellule::Cellule,
    /// Testi (Tessuto Testi v2); l'audio e' in `ear`
    pub tst: crate::testi::Testi,
    /// Tessuto Linee; l'audio e' in `ear`
    pub lne: crate::linee::Linee,
    /// Tessuto Rette
    pub rtt: crate::rette::Rette,
    /// Tessuto Fluido
    pub flu: crate::fluido::Fluido,
    pub dat: crate::dati::Dati,
    pub prc: crate::processi::Processi,
    pub gri: crate::griglie::Griglie,
    /// Tessuto Plexus
    pub plx: crate::plexus::Plexus,
    /// Tessuto Wireframe
    pub wfr: crate::wireframe::Wireframe,
    /// Tessuto Cristalli
    pub cri: crate::cristalli::Cristalli,
    /// Tessuto Micelio
    pub mic: crate::micelio::Micelio,
    /// Tessuto Tavole
    pub tav: crate::tavole::Tavole,
    /// Tessuto Blob
    pub blb: crate::blob::Blob,
    /// Tessuto Spectra2
    pub sp2: crate::spectra2::Spectra2,
    /// Tessuto Rilievo; l'audio e' in `ear`
    pub ril: crate::rilievo::Rilievo,
    /// Tessuto Creste; l'audio e' in `ear`
    pub cr2: crate::creste2::Creste2,
    /// Tessuto Corde; l'audio e' in `ear`
    pub cd2: crate::corde2::Corde2,
    /// Veli (Tessuto Veli v3); l'audio e' in `ear`
    pub vel: crate::veli::Veli,
    /// si vede solo in un'anteprima: disegnato piccolo (Scene::lighten)
    pub pv: bool,
    pub dis: Dissolve,
}

/// dissolvenza dentro il canale (griglia VJ): dalla foto dell'immagine di prima a quella nuova
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Dissolve {
    /// numero della dissolvenza: quando cambia il compositore fa la foto; 0 = nessuna
    pub n: u32,
    pub k: f32,
    /// la clip nuova non ha immagine: si va verso il trasparente
    pub vuoto: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Dis { t0: Option<f64>, d: f64, k: f64 }

/// tutto quello che il compositore deve disegnare
pub struct Scene {
    pub chans: Vec<ChanDraw>,
    pub xf: f32,
    pub trans: u32,
    pub tblend: u32,
    pub master: f32,
    pub blackout: bool,
    pub res: (u32, u32),
    /// bus A e B che si vedono solo nelle anteprime: composti piccoli
    pub small: [bool; 2],
    /// effetti sul programma
    pub prog: crate::programma::Quadro,
}

/// chi ha bisogno dell'immagine piena in questo frame, oltre al programma: uscite e registrazione
#[derive(Clone, Default, Debug)]
pub struct Need {
    pub ch: Vec<usize>,
    pub bus: [bool; 2],
}
impl Need {
    pub fn add(&mut self, src: &str) {
        match src {
            "A" => self.bus[0] = true,
            "B" => self.bus[1] = true,
            s => if let Some(n) = s.strip_prefix('c').and_then(|n| n.parse().ok()) { self.ch.push(n) },
        }
    }
}

impl Scene {
    /// il bus arriva al pubblico (crossfader, uscite, registrazione)
    fn bus_seen(&self, b: usize, need: &Need) -> bool { need.bus[b] || if b == 0 { self.xf < 1.0 } else { self.xf > 0.0 } }

    fn seen(&self, d: &ChanDraw, need: &Need) -> bool {
        need.ch.contains(&d.ch) || (d.a > 0.0005 && match d.bus { b @ (0 | 1) => self.bus_seen(b as usize, need), _ => true })
    }

    /// un'anteprima che costa: chiede di disegnare qualcosa che il pubblico non vede
    pub fn costs(&self, key: &str, need: &Need) -> bool {
        match key {
            "A" | "B" => { let b = (key == "B") as usize; !self.bus_seen(b, need) && self.chans.iter().any(|d| d.bus as usize == b && d.a > 0.0005 && !self.seen(d, need)) }
            k => k.strip_prefix('c').and_then(|n| n.parse::<usize>().ok()).and_then(|n| self.chans.iter().find(|d| d.ch == n)).is_some_and(|d| !self.seen(d, need)),
        }
    }

    /// due Micelio insieme non li regge nessuna scheda: con la Protezione fps accesa partono gia' ridotti tutti e due
    /// (nella griglia VJ il secondo non parte proprio, gaia-link vj.rs)
    pub fn due_micelio(&mut self, need: &Need) {
        let v: Vec<usize> = (0..self.chans.len()).filter(|i| self.chans[*i].gk == GK_MICELIO && self.seen(&self.chans[*i], need)).collect();
        if v.len() > 1 { for i in v { let d = &mut self.chans[i]; d.lite = d.lite.max(1); } }
    }

    /// i canali con un Tessuto, per la Protezione fps (senza i ms)
    pub fn tessuti(&self, need: &Need) -> Vec<crate::protezione::Tes> {
        self.chans.iter().filter_map(|d| Some(crate::protezione::Tes { ch: d.ch, gk: d.gk, onda: self.seen(d, need), righe: d.righe()?.min(self.res.0.min(self.res.1)), ms: None })).collect()
    }

    /// toglie i canali che non si vedono; quelli che servono alle anteprime di questo frame (`due`)
    /// restano ma si disegnano piccoli
    pub fn lighten(&mut self, need: &Need, due: &[(String, u32)]) {
        let has = |k: &str| due.iter().any(|d| d.0 == k);
        let bus = [has("A"), has("B")];
        self.small = [!self.bus_seen(0, need), !self.bus_seen(1, need)];
        let mut v = std::mem::take(&mut self.chans);
        let prova = |d: &ChanDraw| has(&format!("c{}", d.ch)) || (d.a > 0.0005 && d.bus < 2 && bus[d.bus as usize]);
        // i canali che un Blob guarda: servono pieni se il Blob e' in onda, piccoli se e' solo un'anteprima
        let blob: Vec<(usize, bool)> = v.iter().filter(|d| d.gk == GK_BLOB).filter_map(|d| { let s = self.seen(d, need); d.blb.canale().filter(|_| s || prova(d)).map(|n| (n, s)) }).collect();
        v.retain_mut(|d| {
            if self.seen(d, need) || blob.contains(&(d.ch, true)) { return true; }
            d.pv = prova(d) || blob.contains(&(d.ch, false));
            d.pv
        });
        self.chans = v;
    }
}

impl ChanDraw {
    /// righe massime a cui il Tessuto disegna con la sua Qualita' (come nelle `frame` dei moduli); None = non e' un
    /// Tessuto che si puo' ridurre (video, sorgenti semplici, le vecchie Corde e Creste)
    pub fn righe(&self) -> Option<u32> {
        let q = |v: f32| [720, 1080, 1440, 2160][(v as usize).min(3)];
        Some(match self.gk {
            GK_TESSUTO => if self.tes.g("res") > 0.5 { 1440 } else { 1080 },
            GK_LAVA => q(self.lava.g("res") + 1.0),
            GK_TESTI => q(self.tst.p.g("res") + 1.0),
            GK_CELLULE => q(self.cel.g("res")),
            GK_VELI => q(self.vel.g("res")), GK_CORDE2 => q(self.cd2.g("res")), GK_CRESTE2 => q(self.cr2.g("res")),
            GK_RILIEVO => q(self.ril.g("res")), GK_LINEE => q(self.lne.g("res")), GK_RETTE => q(self.rtt.g("res")),
            GK_FLUIDO => q(self.flu.g("res")), GK_PLEXUS => q(self.plx.g("res")), GK_WIREFRAME => q(self.wfr.g("res")),
            GK_CRISTALLI => q(self.cri.g("res")), GK_MICELIO => q(self.mic.p.g("res")).max(if crate::micelio::pesante(&self.mic) { 1080 } else { 0 }), GK_TAVOLE => q(self.tav.g("res")),
            GK_BLOB => q(self.blb.g("res")), GK_SPECTRA2 => q(self.sp2.g("res")), GK_DATI => q(self.dat.g("res")),
            GK_PROCESSI => q(self.prc.g("res")), GK_GRIGLIE => q(self.gri.g("res")),
            _ => return None,
        })
    }
}

pub fn hsl(h: f64, s: f64, l: f64) -> [f32; 3] {
    let h = (h / 360.0).rem_euclid(1.0);
    let f = |n: f64| {
        let k = (n + h * 12.0) % 12.0;
        (l - s * l.min(1.0 - l) * (-1.0f64).max((k - 3.0).min(9.0 - k).min(1.0))) as f32
    };
    [f(0.0), f(8.0), f(4.0)]
}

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
    /// ritaglio della sorgente prima del riempimento (19/12): sinistra, sopra, destra, sotto, 0..0.45
    /// ciascuno. Per i file con bordi neri dentro l'immagine: si tagliano, poi riempi/intera/stirata
    pub crop: [f64; 4],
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
    pub blend: u32,
    pub hue: f64,
    pub fx: Fx,
    pub aud: Aud,
    /// upscaler del video (comp.rs): 0 spento, poi la nitidezza 0..1 (bicubica + CAS)
    pub up: f64,
    /// audio del file (Regia Standalone): volume 0..2 e muto
    pub vol: f64,
    pub amute: bool,
    /// testo disegnato dal motore (sorgente "text", text.rs)
    pub txt: crate::text::Txt,
    /// parametri del generatore "tessuto" (22/12)
    pub tes: crate::tessuto::Params,
    /// Spectra (sorgente "spectra", spectra.rs, 22/12): vista, palette, scala, guadagno
    pub spx: crate::spectra::Spx,
    /// Corde cinetiche (sorgente "corde", corde.rs, 23/12): movimenti, palette, linee
    pub cde: crate::corde::Cde,
    /// Creste (creste.rs, 23/12): onda di colore (fx) e generatore "creste"
    pub crs: crate::creste::Crs,
    /// Lava (lava.rs, 23/12): Tessuto Lava v2
    pub lava: crate::lava::Lava,
    /// Cellule (cellule.rs, 24/12): Tessuto Cellule v2
    pub cel: crate::cellule::Cellule,
    /// Testi (testi.rs, 24/12): Tessuto Testi v2, con le frasi dell'utente
    pub tst: crate::testi::Testi,
    /// Tessuto Linee (linee.rs, 26/12)
    pub lne: crate::linee::Linee,
    /// Tessuto Rette (rette.rs, 28/12)
    pub rtt: crate::rette::Rette,
    /// Tessuto Fluido (fluido.rs, 28/12)
    pub flu: crate::fluido::Fluido,
    pub dat: crate::dati::Dati,
    pub prc: crate::processi::Processi,
    pub gri: crate::griglie::Griglie,
    /// Tessuto Plexus (plexus.rs, 28/12)
    pub plx: crate::plexus::Plexus,
    /// Tessuto Wireframe (wireframe.rs, 28/12)
    pub wfr: crate::wireframe::Wireframe,
    /// Tessuto Cristalli (cristalli.rs, 28/12)
    pub cri: crate::cristalli::Cristalli,
    /// Tessuto Micelio (micelio.rs, 28/12)
    pub mic: crate::micelio::Micelio,
    /// Tessuto Tavole (tavole.rs, 28/12)
    pub tav: crate::tavole::Tavole,
    /// Tessuto Blob (blob.rs, 28/12)
    pub blb: crate::blob::Blob,
    /// Tessuto Spectra2 (spectra2.rs, 28/12)
    pub sp2: crate::spectra2::Spectra2,
    /// Tessuto Rilievo (rilievo.rs, 26/12)
    pub ril: crate::rilievo::Rilievo,
    /// Tessuto Creste (creste2.rs, 26/12)
    pub cr2: crate::creste2::Creste2,
    /// Tessuto Corde (corde2.rs, 26/12)
    pub cd2: crate::corde2::Corde2,
    /// Veli (veli.rs, 24/12): Tessuto Veli v3
    pub vel: crate::veli::Veli,
}

impl Default for ChanCfg {
    fn default() -> Self {
        Self { src: String::new(), fader: 0.0, bus: "A".into(), fit: "cover".into(), crop: [0.0; 4], looping: true, speed: 1.0, color: [1.0, 1.0, 1.0], sync: Sync::Free, t: 0.0, inn: 0.0, d: 0.0, fi: 0.0, fo: 0.0, op: 1.0,
               blend: 0, hue: 0.0, fx: Fx::default(), aud: Aud::default(), txt: crate::text::Txt::default(), tes: Default::default(), spx: Default::default(), cde: Default::default(), crs: Default::default(), lava: Default::default(), cel: Default::default(), tst: Default::default(), vel: Default::default(), cd2: Default::default(), cr2: Default::default(), ril: Default::default(), lne: Default::default(), rtt: Default::default(), flu: Default::default(), dat: Default::default(), prc: Default::default(), gri: Default::default(), plx: Default::default(), wfr: Default::default(), cri: Default::default(), mic: Default::default(), tav: Default::default(), blb: Default::default(), sp2: Default::default(), vol: 1.0, amute: false, up: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Empty,
    Gen(u32), // 1 + indice in GENS
    File,
    Canvas, // immagini mandate dalla Regia (testo): src "canvas:<nome>"
    Live,   // webcam (cam:<nome>), NDI (ndi:<nome>), prova (live:test)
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
    /// ultimo frame del player non ancora sulla GPU: ci sale solo quando il canale si disegna davvero
    /// (in onda, in un'uscita o nell'anteprima di questo giro), cosi' chi e' fuori onda non la occupa
    pend: Option<Frame>,
    pub current: Option<f64>,
    pub time: f64,
    pub paused: bool,
    pub skipped: u64,
    pub new_frames: u64,
    pending_start: f64,
    retry_at: Option<f64>, // sorgente dal vivo in errore: si riapre a quest'ora (tempo del motore)
    clip_on: bool, // clip a tempo dentro la sua finestra (con 1 s di anticipo per preparare il primo frame)
    pub hph: f32,  // fase della rotazione della tinta (fx.hspin), in gradi
    /// timeline v8 (vtl.rs): inviluppo del clip; None = canale libero. Il canale con clip e' della
    /// timeline: si vede secondo il clip e il fader non conta, se non lo muove una corsia
    /// d'automazione (`tl_fader`, allora fader x clip come nella v8). 11/12/2026
    pub tl_a: Option<f64>,
    pub tl_fader: bool,
    /// clip in onda (cue della scaletta o clip della timeline v8) che toglie l'audio del video o
    /// l'audioreattivita' (campi "audio" e "ar" a false). Non toccano le impostazioni del canale:
    /// si azzerano quando il canale carica un'altra sorgente dal banco o la timeline lo lascia
    pub clip_mute: bool,
    pub clip_aud_off: bool,
    /// FX audio della clip (campo "aud" del cue o della clip, come quello del canale): finche' e' in
    /// onda vale al posto della reattivita' del canale. None = segue il canale. 11/12/2026
    pub clip_aud: Option<Aud>,
    /// look della clip in onda (vtl.rs, campo "look") e i valori che il canale aveva prima: tornano alla
    /// prima clip senza look, ed e' quelli che si salvano (`model`). 29/12/2026
    pub look_on: Option<std::sync::Arc<vtl::Look>>,
    pub look_base: std::collections::BTreeMap<String, Value>,
    /// parametri dei Tessuti in movimento (rampe.rs)
    pub rampe: crate::rampe::Rampe,
    pub dis: Option<Dis>,
    pub dis_n: u32,
    /// griglia VJ: quanto il layer e' nascosto oltre al fader (0 = si vede), e dove sta andando
    pub velo: f64,
    pub velo_a: f64,
}

impl Chan {
    /// c'e' un'immagine da cui dissolvere
    fn ha_immagine(&self) -> bool { self.dis.is_some() || match self.kind() { Kind::Gen(_) => true, Kind::Empty => false, _ => self.has_frame } }

    /// reattivita' audio in uso: quella della clip in onda, se ce l'ha, o quella del canale
    pub fn aud_eff(&self) -> &Aud { self.clip_aud.as_ref().unwrap_or(&self.cfg.aud) }
    /// livello del canale: il fader, o con la timeline il clip (x fader solo con la corsia del fader)
    pub fn level(&self) -> f64 {
        let f = self.cfg.fader.clamp(0.0, 1.0);
        match self.tl_a {
            None => f,
            Some(a) if self.tl_fader => f * a,
            Some(a) => a,
        }
    }

    fn kind(&self) -> Kind { self.kind.unwrap_or(Kind::Empty) }
    fn is_clip(&self) -> bool { self.cfg.sync == Sync::Clock && self.cfg.d > 0.0 }
    fn visible_target(&self) -> bool { self.cfg.fader > 0.01 || self.fade.is_some_and(|f| f.to > 0.0) }
}

/// parametri dei generatori: chiave del comando, campo del canale. Un generatore nuovo si aggiunge in tutti e due
pub fn applica_parti(cfg: &mut ChanCfg, v: &Value) {
    if !v["tes"].is_null() { cfg.tes.apply(&v["tes"]); }
    if v["spx"].is_object() { cfg.spx.apply(&v["spx"]); }
    if v["cde"].is_object() { cfg.cde.apply(&v["cde"]); }
    if v["crs"].is_object() { cfg.crs.apply(&v["crs"]); }
    if !v["lava"].is_null() { cfg.lava.apply(&v["lava"]); }
    if !v["cellule"].is_null() { cfg.cel.apply(&v["cellule"]); }
    if !v["testi"].is_null() { cfg.tst.apply(&v["testi"]); }
    if !v["veli"].is_null() { cfg.vel.apply(&v["veli"]); }
    if !v["corde2"].is_null() { cfg.cd2.apply(&v["corde2"]); }
    if !v["creste2"].is_null() { cfg.cr2.apply(&v["creste2"]); }
    if !v["rilievo"].is_null() { cfg.ril.apply(&v["rilievo"]); }
    if !v["linee"].is_null() { cfg.lne.apply(&v["linee"]); }
    if !v["rette"].is_null() { cfg.rtt.apply(&v["rette"]); }
    if !v["fluido"].is_null() { cfg.flu.apply(&v["fluido"]); }
    if !v["dati"].is_null() { cfg.dat.apply(&v["dati"]); }
    if !v["processi"].is_null() { cfg.prc.apply(&v["processi"]); }
    if !v["griglie"].is_null() { cfg.gri.apply(&v["griglie"]); }
    if !v["plexus"].is_null() { cfg.plx.apply(&v["plexus"]); }
    if !v["wireframe"].is_null() { cfg.wfr.apply(&v["wireframe"]); }
    if !v["cristalli"].is_null() { cfg.cri.apply(&v["cristalli"]); }
    if !v["micelio"].is_null() { cfg.mic.apply(&v["micelio"]); }
    if !v["tavole"].is_null() { cfg.tav.apply(&v["tavole"]); }
    if !v["blob"].is_null() { cfg.blb.apply(&v["blob"]); }
    if !v["spectra2"].is_null() { cfg.sp2.apply(&v["spectra2"]); }
}
/// gli stessi parametri come sono adesso; None = la chiave non e' di un generatore
pub fn parte(cfg: &ChanCfg, k: &str) -> Option<Value> {
    Some(match k {
        "tes" => cfg.tes.json(),
        "spx" => cfg.spx.json(),
        "cde" => cfg.cde.json(),
        "crs" => cfg.crs.json(),
        "lava" => cfg.lava.json(),
        "cellule" => cfg.cel.json(),
        "testi" => cfg.tst.json(),
        "veli" => cfg.vel.json(),
        "corde2" => cfg.cd2.json(),
        "creste2" => cfg.cr2.json(),
        "rilievo" => cfg.ril.json(),
        "linee" => cfg.lne.json(),
        "rette" => cfg.rtt.json(),
        "fluido" => cfg.flu.json(),
        "dati" => cfg.dat.json(),
        "processi" => cfg.prc.json(),
        "griglie" => cfg.gri.json(),
        "plexus" => cfg.plx.json(),
        "wireframe" => cfg.wfr.json(),
        "cristalli" => cfg.cri.json(),
        "micelio" => cfg.mic.json(),
        "tavole" => cfg.tav.json(),
        "blob" => cfg.blb.json(),
        "spectra2" => cfg.sp2.json(),
        _ => return None,
    })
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
    /// inizio e fine del clip (s, 0 = dall'inizio / fino alla fine), Regia v8
    pub inn: f64,
    pub out: f64,
    /// scena da richiamare al GO (-1 = nessuna)
    pub scene: i64,
    raw: Value, // il cue come l'ha mandato l'interfaccia (campi che il motore non usa)
}

impl Cue {
    /// il cue ha un inizio o una fine dentro il clip
    fn io(&self) -> bool { self.inn > 0.0 || self.out > 0.0 }
    /// fine del clip: out, se no la durata del video
    fn clip_end(&self, video: Option<f64>) -> f64 {
        if self.out > self.inn { self.out } else { video.unwrap_or(f64::INFINITY) }
    }
    fn from_json(v: &Value) -> Self {
        let f = |k: &str, d: f64| v[k].as_f64().unwrap_or(d);
        let s = |k: &str, d: &str| v[k].as_str().unwrap_or(d).to_string();
        Self {
            name: s("name", ""), src: s("src", "black"), ch: v["ch"].as_i64().unwrap_or(-1), bus: s("bus", "T"),
            fi: f("fi", 2.0).max(0.0), xo: f("xo", 2.0), op: f("op", 1.0).clamp(0.0, 1.0), end: s("end", "hold"),
            fo: f("fo", 2.0).max(0.0), dur: f("dur", 0.0).max(0.0), inn: f("in", 0.0).max(0.0), out: f("out", 0.0).max(0.0),
            scene: v["scene"].as_i64().unwrap_or(-1), raw: v.clone(),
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
    pub live: bool, // path e' la sorgente dal vivo (cam:, ndi:, live:test)
}

/// pixel al secondo che il decoder della GPU regge senza disturbare il programma. Misurato sulla
/// touring (Radeon 780M, 27/12): un 4K60 (0.5e9) occupa il 36% del decoder, tre lo saturano e il
/// programma scende a 40 fps. Due 4K60, quattro 4K30 o otto 1080p60 ci stanno
const DECODE_MAX: f64 = 1.1e9;

/// id delle aperture del cue in standby (fuori dai canali)
pub const PRE_ID: usize = 1 << 20;

/// cue in standby aperto prima del GO (preload): il file e' gia' preparato, decodificati i primi
/// frame dal suo punto di partenza, e il GO lo passa al canale senza aspettare l'apertura.
/// L'audio del file resta muto (guadagno 0) finche' non e' in un canale
#[derive(Default)]
struct Pre {
    src: String,
    looping: bool,
    start: f64,
    serial: u64,
    loading: bool,
    player: Option<Player>,
    error: Option<String>,
    to: Option<(usize, u64)>, // GO arrivato mentre si apriva: va al canale (canale, serial) appena pronto
}

impl Pre {
    fn same(&self, src: &str, looping: bool, start: f64) -> bool {
        !self.src.is_empty() && self.src == src && self.looping == looping && (self.start - start).abs() < 1e-6
    }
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
    pre: Pre,       // il file del cue in standby, aperto prima (preload)
    pre_serial: u64,
    pub notes: Vec<String>, // righe per il log dal motore (le legge il main)
    live: Option<Live>,
    pub master: f64,
    master_fade: Option<Fade>,
    pub blackout: bool,
    /// Protezione fps accesa (protezione.rs); si salva col modello del motore, non col set
    pub prot: bool,
    pub video_dir: PathBuf,
    now: f64,
    pub dirty: bool, // modello da salvare
    pub clock_err: (u64, f64, f64), // scarto dei canali a orologio: n, somma, max (ms)
    clock_playing: bool,
    // mixer e uscite (dalla Regia web: regia.model / regia.frame)
    pub xf: f64,
    xf_fade: Option<Fade>, // crossfader in dissolvenza (comando xf con fade: AUTO della Regia nativa)
    pub trans: u32,
    pub tblend: u32,
    pub res: (u32, u32),
    pub outputs: Vec<OutCfg>,
    pub outputs_rev: u64, // cambia quando cambiano le uscite (il main rifa' le finestre)
    regia_model: Value,
    /// effetti sul programma (programma.rs) e quanto sta abbassando adesso il limite del bianco
    pub prog: crate::programma::Prog,
    pub prog_giu: f32,
    regia_frame: Value,
    pub regia_at: Option<f64>, // ultimo frame della Regia (tempo del motore)
    /// timeline della v8 (Regia Standalone), vtl.rs
    pub vtl: vtl::Vtl,
    /// Ableton Link (link.rs): None = spento
    link: Option<link::LinkSt>,
    /// cue audio e tracce audio della timeline (acue.rs)
    au: acue::AudioShow,
    // reattivita' audio: regolazioni, bande grezze di adesso (le mette main.rs a ogni frame, None se
    // la sorgente tace), inviluppi [bassi, medi, alti, livello, colpo] e rilevamento del colpo
    pub audio_cfg: AudioCfg,
    pub audio_raw: Option<[f32; 3]>,
    pub aenv: [f32; 5],
    avg_low: f32,
    last_beat: f64,
    /// colpi sentiti finora: con quanto tempo fa, nello stato, la griglia VJ ci tiene il tempo
    colpi: u64,
    gli_t: f64,
    /// scene della Regia (8, come la Regia web): foto del mixer nel formato della Regia web (snap)
    pub scenes: Vec<Value>,
    pub scene_last: Option<usize>,
    pub scene_run: Option<SceneRun>,
}

pub fn clampf(v: f64, a: f64, b: f64) -> f64 { if v.is_nan() { a } else { v.clamp(a, b) } }

pub fn ease(k: f64) -> f64 { 0.5 - 0.5 * (std::f64::consts::PI * k).cos() }

fn hex_color(s: &str) -> Option<[f32; 3]> {
    let h = s.trim_start_matches('#');
    if h.len() != 6 { return None; }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
    Some([p(0)?, p(2)?, p(4)?])
}

impl Engine {
    pub fn new(video_dir: PathBuf, n: usize) -> Self {
        let mut e = Self { chans: Vec::new(), cues: Vec::new(), sb: 0, pre: Pre::default(), pre_serial: 0, notes: Vec::new(), live: None, master: 1.0, master_fade: None, blackout: false, prot: false, video_dir, now: 0.0, dirty: false, clock_err: (0, 0.0, 0.0), clock_playing: false,
            xf: 0.0, xf_fade: None, trans: 0, tblend: 5, res: (1920, 1080), outputs: Vec::new(), outputs_rev: 0, regia_model: Value::Null, prog: Default::default(), prog_giu: 0.0, regia_frame: Value::Null, regia_at: None,
            vtl: vtl::Vtl::default(), link: None, au: acue::AudioShow::default(),
            audio_cfg: AudioCfg::default(), audio_raw: None, aenv: [0.0; 5], avg_low: 0.0, last_beat: -1.0, colpi: 0, gli_t: 0.0,
            scenes: vec![Value::Null; SCENES], scene_last: None, scene_run: None };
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

    /// e' arrivata un'immagine della Regia per il canale `i` (sorgente "canvas:...")
    pub fn canvas_ready(&mut self, i: usize) -> bool {
        match self.chans.get_mut(i) {
            Some(c) if c.kind() == Kind::Canvas => { c.has_frame = true; true }
            _ => false,
        }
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
        let vd = self.video_dir.clone();
        load_into(&mut self.chans[i], i, src, looping, start, &vd)
    }

    /// risultato di un'apertura (dal thread di caricamento)
    pub fn loaded(&mut self, ch: usize, serial: u64, r: anyhow::Result<Player>) -> Option<String> {
        if ch == PRE_ID {
            if serial != self.pre.serial { return None; } // standby cambiato nel frattempo
            self.pre.loading = false;
            if let Some((i, s)) = self.pre.to.take() {
                // il GO e' arrivato mentre si apriva: il file va al canale come un'apertura normale
                self.pre = Pre { serial, ..Default::default() };
                return self.loaded(i, s, r);
            }
            return match r {
                Ok(p) => {
                    let s = format!("standby pronto: {} ({}, {}x{})", self.pre.src, p.decoder, p.width, p.height);
                    self.pre.player = Some(p);
                    Some(s)
                }
                Err(e) => {
                    self.pre.error = Some(e.to_string());
                    Some(format!("standby non si apre: {} ({e})", self.pre.src))
                }
            };
        }
        let name = format!("CH{}", ch + 1);
        let c = self.chans.get_mut(ch)?;
        if c.serial != serial { return None; } // superata da un'altra sorgente
        c.loading = false;
        match r {
            Ok(p) => {
                let s = format!("{name} pronto: {} ({}, {}x{}, {:.2} fps, {:.2} s)", c.cfg.src, p.decoder, p.width, p.height, p.fps, p.duration);
                p.set_looping(c.cfg.looping);
                c.player = Some(p);
                c.time = c.pending_start;
                Some(s)
            }
            Err(e) => {
                c.error = Some(e.to_string());
                if c.kind() == Kind::Live { c.retry_at = Some(self.now + 3.0); }
                Some(format!("{name} errore: {} ({e})", c.cfg.src))
            }
        }
    }

    /// `dis` in un comando del canale: secondi di dissolvenza da quello che si vede adesso
    fn dissolvi(&mut self, i: usize, v: &Value) {
        let c = &mut self.chans[i];
        match v["dis"].as_f64().filter(|d| *d > 0.0 && d.is_finite()) {
            Some(d) if c.ha_immagine() => { c.dis_n = c.dis_n.wrapping_add(1).max(1); c.dis = Some(Dis { t0: None, d: d.min(60.0), k: 0.0 }); }
            _ => if v["src"].is_string() { c.dis = None; },
        }
    }

    fn apply_cfg(&mut self, i: usize, v: &Value, loads: &mut Vec<Load>) {
        if v["fx"].is_object() || v["fx"].is_string() || v["hue"].is_number() || v["speed"].is_number() || v["aud"].is_object() { self.scene_hands_off(i); }
        let c = &mut self.chans[i];
        // valori nuovi per il canale (un set che si apre, o una mano a timeline ferma): quelli messi da parte
        // non valgono piu'. A clip in onda un ritocco vale solo per adesso
        if !c.look_base.is_empty() && (c.look_on.is_none() || v["src"].is_string()) {
            let n = c.look_base.len();
            c.look_base.retain(|k, _| v[k].is_null());
            if c.look_base.len() < n { c.look_on = None; }
        }
        if let Some(b) = v["bus"].as_str() { if ["A", "B", "T"].contains(&b) { c.cfg.bus = b.into(); } }
        if let Some(f) = v["fit"].as_str() { if ["cover", "contain", "stretch"].contains(&f) { c.cfg.fit = f.into(); } }
        apply_crop(&mut c.cfg.crop, &v["crop"]);
        if let Some(s) = v["speed"].as_f64() { c.cfg.speed = clampf(s, 0.0, 4.0); }
        if let Some(x) = v["vol"].as_f64() { c.cfg.vol = clampf(x, 0.0, 2.0); }
        if let Some(b) = v["amute"].as_bool() { c.cfg.amute = b; }
        if let Some(x) = v["up"].as_f64() { c.cfg.up = clampf(x, 0.0, 1.0); }
        if let Some(col) = v["color"].as_str().and_then(hex_color) { c.cfg.color = col; }
        if let Some(h) = v["hue"].as_f64() { c.cfg.hue = h.rem_euclid(360.0); c.cfg.color = hsl(c.cfg.hue, 0.8, 0.5); }
        if let Some(b) = v["blend"].as_str() { if BLENDS.contains(&b) { c.cfg.blend = code_of(&BLENDS, b); } }
        // effetti (Regia nativa): solo le chiavi date, con i limiti dei cursori della Regia web; "reset" = tutti a zero
        if v["fx"].as_str() == Some("reset") { c.cfg.fx = Fx::default(); c.hph = 0.0; }
        if v["aud"].as_str() == Some("reset") { c.cfg.aud = Aud::default(); }
        if v["aud"].is_object() { c.cfg.aud.apply(&v["aud"]); }
        if v["txt"].is_object() { c.cfg.txt.apply(&v["txt"]); }
        c.rampe.applica(&mut c.cfg, v, self.now);
        if let Some(o) = v["fx"].as_object() {
            apply_fx(&mut c.cfg.fx, o);
            if c.cfg.fx.hspin == 0.0 { c.hph = 0.0; }
        }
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
            c.clip_mute = false;
            c.clip_aud_off = false;
            c.clip_aud = None;
            if src != c.cfg.src || c.error.is_some() {
                let looping = c.cfg.looping;
                let start = v["start"].as_f64().unwrap_or(0.0).max(0.0);
                if let Some(l) = self.load_src(i, src, looping, start) { loads.push(l); }
            }
        }
        // trasporto del canale (Regia Standalone, 9/12/2026): pausa e posizione nel video
        {
            let c = &mut self.chans[i];
            if let Some(p) = v["paused"].as_bool() { c.paused = p; }
            if let Some(t) = v["seek"].as_f64() {
                let dur = c.player.as_ref().filter(|p| !p.is_still()).map(|p| p.duration).unwrap_or(0.0);
                let t = if dur > 0.0 { t.clamp(0.0, (dur - 0.04).max(0.0)) } else { t.max(0.0) };
                if c.loading { c.pending_start = t; } else { c.time = t; }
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
        // un GO della scaletta (anche audio) ferma la timeline, come nella v8: i canali restano
        // dove si vedevano e il cue parte da li'
        if self.vtl.armed { let _ = self.vtl_cmd("vtl.stop", &json!({ "internal": true })); }
        if q.src.starts_with("a:") { return self.audio_go(k, &q); }
        let i = self.pick_ch(&q);
        let looping = q.end == "loop" && !q.io();
        if let Some(l) = self.load_src(i, &q.src, looping, q.inn) {
            // preload: il file del cue e' gia' aperto (o si sta aprendo) come standby
            if self.pre.to.is_none() && self.pre.same(&q.src, looping, q.inn) {
                if let Some(p) = self.pre.player.take() {
                    self.pre = Pre { serial: self.pre.serial, ..Default::default() };
                    if let Some(s) = self.loaded(l.ch, l.serial, Ok(p)) { self.notes.push(format!("{s} [preload]")); }
                } else if self.pre.loading {
                    self.pre.to = Some((l.ch, l.serial));
                } else {
                    loads.push(l);
                }
            } else {
                loads.push(l);
            }
        }
        // cue di testo (Regia v8): il testo e il suo stile
        if q.src == "text" {
            let mut t = if q.raw["tsty"].is_object() { q.raw["tsty"].clone() } else { json!({}) };
            t["t"] = json!(q.raw["text"].as_str().unwrap_or(""));
            let c = &mut self.chans[i];
            c.cfg.txt.apply(&t);
        }
        // cue Spectra (v15): la sua vista
        if q.src == "spectra" && q.raw["spx"].is_object() {
            self.chans[i].cfg.spx.apply(&q.raw["spx"]);
        }
        if q.src == "lava" && q.raw["lava"].is_object() {
            self.chans[i].cfg.lava.apply(&q.raw["lava"]);
        }
        if q.src == "cellule" && q.raw["cellule"].is_object() {
            self.chans[i].cfg.cel.apply(&q.raw["cellule"]);
        }
        if q.src == "testi" && q.raw["testi"].is_object() {
            self.chans[i].cfg.tst.apply(&q.raw["testi"]);
        }
        if q.src == "linee" && q.raw["linee"].is_object() {
            self.chans[i].cfg.lne.apply(&q.raw["linee"]);
        }
        if q.src == "rette" && q.raw["rette"].is_object() {
            self.chans[i].cfg.rtt.apply(&q.raw["rette"]);
        }
        if q.src == "fluido" && q.raw["fluido"].is_object() {
            self.chans[i].cfg.flu.apply(&q.raw["fluido"]);
        }
        if q.src == "dati" && q.raw["dati"].is_object() {
            self.chans[i].cfg.dat.apply(&q.raw["dati"]);
        }
        if q.src == "processi" && q.raw["processi"].is_object() {
            self.chans[i].cfg.prc.apply(&q.raw["processi"]);
        }
        if q.src == "griglie" && q.raw["griglie"].is_object() {
            self.chans[i].cfg.gri.apply(&q.raw["griglie"]);
        }
        if q.src == "plexus" && q.raw["plexus"].is_object() {
            self.chans[i].cfg.plx.apply(&q.raw["plexus"]);
        }
        if q.src == "wireframe" && q.raw["wireframe"].is_object() {
            self.chans[i].cfg.wfr.apply(&q.raw["wireframe"]);
        }
        if q.src == "cristalli" && q.raw["cristalli"].is_object() {
            self.chans[i].cfg.cri.apply(&q.raw["cristalli"]);
        }
        if q.src == "micelio" && q.raw["micelio"].is_object() {
            self.chans[i].cfg.mic.apply(&q.raw["micelio"]);
        }
        if q.src == "tavole" && q.raw["tavole"].is_object() {
            self.chans[i].cfg.tav.apply(&q.raw["tavole"]);
        }
        if q.src == "blob" && q.raw["blob"].is_object() {
            self.chans[i].cfg.blb.apply(&q.raw["blob"]);
        }
        if q.src == "spectra2" && q.raw["spectra2"].is_object() {
            self.chans[i].cfg.sp2.apply(&q.raw["spectra2"]);
        }
        if q.src == "rilievo" && q.raw["rilievo"].is_object() {
            self.chans[i].cfg.ril.apply(&q.raw["rilievo"]);
        }
        if q.src == "creste2" && q.raw["creste2"].is_object() {
            self.chans[i].cfg.cr2.apply(&q.raw["creste2"]);
        }
        if q.src == "corde2" && q.raw["corde2"].is_object() {
            self.chans[i].cfg.cd2.apply(&q.raw["corde2"]);
        }
        if q.src == "veli" && q.raw["veli"].is_object() {
            self.chans[i].cfg.vel.apply(&q.raw["veli"]);
        }
        if q.src == "corde" && q.raw["cde"].is_object() {
            self.chans[i].cfg.cde.apply(&q.raw["cde"]);
        }
        if q.raw["crs"].is_object() {
            self.chans[i].cfg.crs.apply(&q.raw["crs"]);
        }
        if q.src == "solid" {
            if let Some(col) = q.raw["color"].as_str().and_then(hex_color) { self.chans[i].cfg.color = col; }
        }
        if q.bus != "keep" && ["A", "B", "T"].contains(&q.bus.as_str()) { self.chans[i].cfg.bus = q.bus.clone(); }
        // audio del video e audioreattivita' del cue (di base si')
        self.chans[i].clip_mute = q.raw["audio"].as_bool() == Some(false);
        self.chans[i].clip_aud_off = q.raw["ar"].as_bool() == Some(false);
        self.chans[i].clip_aud = clip_aud(&q.raw);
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
        if q.scene >= 0 && (q.scene as usize) < SCENES {
            let _ = self.scene_go(q.scene as usize, q.fi);
        }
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
                    // cue riordinati (trascinati nella Regia): `remap[vecchio] = nuovo` per il cue in
                    // onda e i cue audio che suonano
                    if let Some(rm) = m["remap"].as_array() {
                        let to = |k: usize| rm.get(k).and_then(|x| x.as_u64()).map(|x| x as usize);
                        if let Some(l) = self.live.as_mut() { if let Some(n) = to(l.cue) { l.cue = n; } }
                        for v in self.au.aq.iter_mut() { if let Some(n) = to(v.k) { v.k = n; } }
                    }
                    self.cues = cues.iter().filter(|c| c.is_object()).map(Cue::from_json).collect();
                    if let Some(l) = &self.live { if l.cue >= self.cues.len() { self.live = None; } }
                }
                if let Some(sb) = m["sb"].as_u64() { self.sb = (sb as usize).min(self.cues.len()); }
                if let Some(x) = m["master"].as_f64() { self.master = clampf(x, 0.0, 1.0); }
                self.sb = self.sb.min(self.cues.len());
            }
            "ch.set" => {
                let i = ch()?;
                self.dissolvi(i, v);
                self.apply_cfg(i, v, &mut loads);
            }
            "ch.load" => {
                let i = ch()?;
                self.dissolvi(i, v);
                let src = v["src"].as_str().ok_or("manca src")?;
                let looping = v["loop"].as_bool().unwrap_or(self.chans[i].cfg.looping);
                let start = v["start"].as_f64().unwrap_or(0.0).max(0.0);
                self.chans[i].clip_mute = false;
                self.chans[i].clip_aud_off = false;
                self.chans[i].clip_aud = None;
                if let Some(l) = self.load_src(i, src, looping, start) { loads.push(l); }
                self.apply_cfg(i, &json!({ "fader": v["fader"], "fade": v["fade"], "bus": v["bus"], "fit": v["fit"], "crop": v["crop"], "speed": v["speed"], "color": v["color"], "sync": v["sync"], "t": v["t"], "in": v["in"] }), &mut loads);
            }
            "master" => {
                let to = clampf(v["v"].as_f64().ok_or("manca v")?, 0.0, 1.0);
                let d = v["fade"].as_f64().unwrap_or(0.0);
                if d > 0.0 { self.master_fade = Some(Fade { from: self.master, to, t0: self.now, d }); } else { self.master = to; self.master_fade = None; }
            }
            // Protezione fps: solo nel motore, fuori dal set
            "prot" => self.prot = v["on"].as_bool().unwrap_or(!self.prot),
            "blackout" => self.blackout = v["on"].as_bool().unwrap_or(!self.blackout),
            // crossfader A/B, con dissolvenza fatta dal motore (Regia nativa: AUTO e CUT)
            "xf" => {
                let to = clampf(v["v"].as_f64().ok_or("manca v")?, 0.0, 1.0);
                let d = v["fade"].as_f64().unwrap_or(0.0);
                if d > 0.0 && (to - self.xf).abs() > 1e-6 { self.xf_fade = Some(Fade { from: self.xf, to, t0: self.now, d }); } else { self.xf = to; self.xf_fade = None; }
            }
            // griglia VJ: {cmd:"vj", vis?:[0..1 per canale], gli?}; senza niente tutto torna com'era
            "vj" => {
                let vis = v["vis"].as_array();
                if vis.is_some() || !v["gli"].is_number() {
                    for (i, c) in self.chans.iter_mut().enumerate() {
                        c.velo_a = 1.0 - vis.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 1.0);
                    }
                }
                // `on` da chi lo sa dire (Regia nativa, ogni secondo); senza niente la griglia e' spenta
                if let Some(b) = v["on"].as_bool() { self.prog.vj = b; } else if vis.is_none() && !v["gli"].is_number() { self.prog.vj = false; }
                if v["gli"].is_number() || vis.is_none() { self.prog.auto = v["gli"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) as f32; }
                self.gli_t = self.now;
            }
            // quanti canali (Regia nativa: + Canale / - Canale)
            "ch.count" => {
                let n = v["n"].as_u64().ok_or("manca n")? as usize;
                self.resize(n);
            }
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
            // spostarsi nel cue in onda (0-1 del clip, tra inizio e fine)
            "cue.seek" => {
                let f = clampf(v["f"].as_f64().ok_or("manca f")?, 0.0, 1.0);
                let Some((k, ch)) = self.live.as_ref().map(|l| (l.cue, l.ch)) else { return Err("nessun cue in onda".into()) };
                let q = self.cues[k].clone();
                let c = &mut self.chans[ch];
                if let Some(d) = c.player.as_ref().filter(|p| !p.is_still()).map(|p| p.duration) {
                    let b = q.clip_end(Some(d)).min(d);
                    let len = if q.dur > 0.0 { q.dur.min(b - q.inn) } else { b - q.inn };
                    c.time = q.inn + f * len.max(0.0);
                    c.current = None;
                } else if q.dur > 0.0 {
                    if let Some(l) = self.live.as_mut() { l.el = f * q.dur; }
                }
                if let Some(l) = self.live.as_mut() { l.ending = false; l.next_fired = false; l.held = false; }
            }
            // fine cue: il cue in onda sfuma a nero nella sua sfumatura finale, lo standby resta pronto
            "cue.end" => {
                let Some((k, ch)) = self.live.as_ref().map(|l| (l.cue, l.ch)) else { return Err("nessun cue in onda".into()) };
                let fo = self.cues.get(k).map(|q| q.fo).unwrap_or(2.0);
                self.fade_to(ch, 0.0, fo);
                self.chans[ch].paused = false;
                self.live = None;
            }
            "cue.pause" => {
                let Some(l) = self.live.as_mut() else {
                    // solo cue audio: pausa dell'audio
                    if self.au.aq.is_empty() { return Err("nessun cue in onda".into()); }
                    let p = v["on"].as_bool().unwrap_or(!self.au.paused);
                    self.au_pause(p);
                    return Ok(loads);
                };
                l.paused = v["on"].as_bool().unwrap_or(!l.paused);
                let (ch, p) = (l.ch, l.paused);
                self.chans[ch].paused = p;
                self.au_pause(p);
            }
            "panic" => {
                let d = v["t"].as_f64().unwrap_or(2.0);
                // prima la timeline: lascia i fader dove si vedeva, poi sfumano tutti
                if self.vtl.armed { let _ = self.vtl_cmd("vtl.stop", &json!({ "internal": true })); }
                for j in 0..self.chans.len() { self.fade_to(j, 0.0, d); }
                for c in &mut self.chans { if c.kind() == Kind::File && c.tl_a.is_none() { c.paused = false; } }
                self.live = None;
                self.au_pause(false);
                self.au_fade_all(d);
            }
            // cue audio a zero ("Sfuma audio" della scaletta)
            "audio.stop" => {
                let d = v["t"].as_f64().unwrap_or(2.0);
                self.au_pause(false);
                self.au_fade_all(d);
            }
            // durata di un file audio (Regia: clip audio della timeline): arriva in au.durs
            "probe" => {
                if let Some(p) = v["path"].as_str() { crate::aplayer::probe(p); }
            }
            // uscita audio locale: {cmd:"aout", device?, vol?, mon?, scan?}; in show, audio dei file
            // verso la Console: {cmd:"aout", con: {clips?, tracks?}}
            "aout" => {
                if v["con"].is_object() {
                    crate::audio::set_console(v["con"]["clips"].as_bool(), v["con"]["tracks"].as_bool());
                    // tracce spente: i cue audio in onda se ne vanno (i file si chiudono)
                    if v["con"]["tracks"].as_bool() == Some(false) && !crate::audio::tracks_on() { self.au_fade_all(0.0); }
                    self.dirty = true;
                }
                crate::audio::set_local(v["device"].as_str(), v["vol"].as_f64(), v["mon"].as_bool());
                if v["scan"].as_bool() == Some(true) { crate::audio::scan_devices(); }
                if v["device"].is_string() || v["vol"].is_number() || v["mon"].is_boolean() { self.dirty = true; }
            }
            "regia.model" => self.regia_model(v, &mut loads),
            // effetti sul programma: {cmd:"prog", con?, lim?, gli?, gmode?, gaud?, kal?, kseg?, krot?, kzoom?, wht?, gf?, gv?, gh?, gs?, gfall?, gbl?, gbk?, vj?} o {reset:true}
            "prog" => {
                if v["reset"].as_bool() == Some(true) { self.prog.apply(&json!("reset")); }
                self.prog.apply(v);
                // la Regia web: griglia VJ accesa (bianchi in colore)
                if let Some(b) = v["vj"].as_bool() { self.prog.vj = b; }
                self.dirty = true;
            }
            // scene: {cmd:"scene.save", k} foto di adesso; {cmd:"scene.go", k, fade} richiamo;
            // {cmd:"scene.clear", k}; {cmd:"scene.set", k, scene} (importata dalla Regia web)
            "scene.save" | "scene.go" | "scene.clear" | "scene.set" => {
                let k = v["k"].as_u64().map(|k| k as usize).filter(|k| *k < SCENES).ok_or("k fuori da 0-7")?;
                match cmd {
                    "scene.save" => self.scenes[k] = self.snap(),
                    "scene.clear" => { self.scenes[k] = Value::Null; if self.scene_last == Some(k) { self.scene_last = None; } }
                    "scene.set" => self.scenes[k] = if v["scene"].is_object() { v["scene"].clone() } else { Value::Null },
                    _ => self.scene_go(k, v["fade"].as_f64().unwrap_or(0.0))?,
                }
            }
            "audio.in" => {
                // {cmd:"audio.in", src?:"off"|"motore"|"in:NOME", gain?, release?, beat?}
                let a = &mut self.audio_cfg;
                if let Some(s) = v["src"].as_str() { if s == "off" || s == "motore" || s == "clip" || s.starts_with("in:") || s.starts_with("both:") { a.src = s.into(); } }
                if let Some(x) = v["gain"].as_f64() { a.gain = (x as f32).clamp(0.0, 10.0); }
                if let Some(x) = v["release"].as_f64() { a.release = (x as f32).clamp(0.0, 0.99); }
                if let Some(x) = v["beat"].as_f64() { a.beat_th = (x as f32).clamp(1.0, 3.0); }
            }
            // vecchia timeline del motore (traccia VIDEO MOTORE della Plancia), tolta il 23/12/2026:
            // la sostituisce il montaggio della Regia (vtl.*). Accettati senza fare niente, cosi'
            // un client vecchio non riceve errori
            "tl.set" | "tl.fx" => {}
            "link" => self.link_cmd(v),
            "vtl.set" | "vtl.play" | "vtl.stop" | "vtl.seek" | "vtl.follow" => {
                self.vtl_cmd(cmd, v)?;
                if cmd != "vtl.set" { return Ok(loads); }
            }
            "regia.frame" => {
                self.regia_frame(v);
                return Ok(loads); // a ogni frame: non segna il modello da salvare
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
        for c in &mut self.chans { tick_chan(c, now, dt, clock); }
        self.link_tick();
        self.vtl_tick(dt, clock, &mut loads);
        self.preload_tick(&mut loads);
        if let Some(f) = self.master_fade {
            let k = (now - f.t0) / f.d;
            if k >= 1.0 { self.master = f.to; self.master_fade = None; } else { self.master = f.from + (f.to - f.from) * ease(k.max(0.0)); }
        }
        if let Some(f) = self.xf_fade {
            let k = (now - f.t0) / f.d;
            if k >= 1.0 { self.xf = f.to; self.xf_fade = None; } else { self.xf = f.from + (f.to - f.from) * ease(k.max(0.0)); }
        }
        self.audio_gains();
        self.audio_tick(now, dt);
        // chi comanda il glitch automatico e' sparito a meta' di un colpo: si spegne da solo
        if self.prog.auto > 0.0 && now - self.gli_t > 3.0 { self.prog.auto = 0.0; }
        self.prog.tick(dt as f32, &self.aenv, self.audio_cfg.src != "off");
        self.acue_tick(dt, &mut loads);
        self.scene_tick(now);
        // fine del cue in onda (showTick della Regia)
        // sorgenti dal vivo: se cadono si riaprono dopo 3 s (webcam ricollegata, NDI tornato)
        for (i, c) in self.chans.iter_mut().enumerate() { live_retry(c, i, now, &mut loads); }
        self.clock_playing = clock.1;
        let Some((cue, ch, paused)) = self.live.as_ref().map(|l| (l.cue, l.ch, l.paused)) else { return loads };
        let Some(q) = self.cues.get(cue).cloned() else { self.live = None; return loads };
        let c = &self.chans[ch];
        let live = self.live.as_mut().unwrap();
        if !paused && !c.loading { live.el += dt; }
        let video_dur = c.player.as_ref().filter(|p| !p.is_still()).map(|p| p.duration);
        let (mut dur, mut el) = (q.dur, live.el);
        if let Some(d) = video_dur {
            let b = q.clip_end(Some(d));
            if !(q.dur > 0.0) && (!c.cfg.looping || q.io()) { dur = (b - q.inn).max(0.05); }
            el = c.time - q.inn;
            // loop tra inizio e fine del clip: lo fa il motore (il player ripete solo il file intero)
            if q.end == "loop" && q.io() && !paused && c.time >= b - 0.04 {
                self.chans[ch].time = q.inn;
                self.chans[ch].current = None;
                return loads;
            }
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

    /// audio NDI che segue l'immagine: fader del canale, peso del suo bus (A = 1 - crossfader,
    /// B = crossfader, T e timeline = pieno), master; blackout = muto
    fn audio_gains(&self) {
        let m = if self.blackout { 0.0 } else { self.master.clamp(0.0, 1.0) };
        let xf = self.xf.clamp(0.0, 1.0);
        for c in &self.chans {
            let Some(f) = c.player.as_ref().and_then(|p| p.audio.as_ref()) else { continue };
            let bus = match c.cfg.bus.as_str() { "A" => 1.0 - xf, "B" => xf, _ => 1.0 };
            // volume e muto del canale: solo per l'audio dei file (Regia Standalone)
            let v = if !f.is_timed() { 1.0 } else if c.cfg.amute || c.clip_mute { 0.0 } else { c.cfg.vol };
            f.set_gain((c.level() * bus * m * v) as f32);
            if f.is_timed() { f.set_clock(c.time, c.cfg.speed, c.paused || c.loading); }
        }
    }

    /// preload: tiene aperto il file del cue in standby (video o immagine), cosi' il GO non aspetta
    /// l'apertura. Cambiato lo standby (GO, salto, scaletta modificata) si chiude e si apre il nuovo
    fn preload_tick(&mut self, loads: &mut Vec<Load>) {
        if self.pre.to.is_some() { return; } // in consegna a un canale
        let want = self.cues.get(self.sb).and_then(|q| {
            let file = q.src.starts_with("m:") || (!q.src.starts_with("a:") && Path::new(&q.src).is_absolute());
            file.then(|| (q.src.clone(), q.end == "loop" && !q.io(), q.inn))
        });
        match &want {
            Some((s, l, t)) if self.pre.same(s, *l, *t) => return,
            None if self.pre.src.is_empty() => return,
            _ => {}
        }
        self.pre_serial += 1;
        self.pre = Pre { serial: self.pre_serial, ..Default::default() };
        let Some((src, looping, start)) = want else { return };
        let path = resolve_in(&self.video_dir, &src);
        self.pre.src = src;
        self.pre.looping = looping;
        self.pre.start = start;
        match path {
            Ok(p) => {
                self.pre.loading = true;
                loads.push(Load { ch: PRE_ID, serial: self.pre_serial, path: p.to_string_lossy().into_owned(), looping, start, live: false });
            }
            Err(e) => self.pre.error = Some(e),
        }
    }

    /// Verifica show (check.rs): i file di scaletta, timeline dello show e timeline della Regia
    pub fn check_items(&self) -> Vec<crate::check::Item> {
        let item = |what: String, k: i64, name: &str, src: &str| -> Option<crate::check::Item> {
            let audio = src.starts_with("a:");
            let file = audio || src.starts_with("m:") || Path::new(src).is_absolute();
            if !file { return None; }
            let path = if audio { Ok(PathBuf::from(src.trim_start_matches("a:"))) } else { resolve_in(&self.video_dir, src) };
            Some(crate::check::Item { what, k, name: name.to_string(), src: src.to_string(), path, audio })
        };
        let mut v: Vec<_> = self.cues.iter().enumerate().filter_map(|(k, q)| item(format!("Cue {}", k + 1), k as i64, &q.name, &q.src)).collect();
        for t in &self.vtl.tracks {
            if let vtl::VTrack::Clip { items, .. } | vtl::VTrack::Audio { items, .. } = t {
                v.extend(items.iter().filter_map(|it| item("Timeline".into(), -1, "", &it.src)));
            }
        }
        // nelle timeline lo stesso file usato piu' volte si elenca una volta
        let mut seen = std::collections::HashSet::new();
        v.retain(|it| it.k >= 0 || seen.insert((it.what.clone(), it.src.clone())));
        v
    }

    /// stato del preload per le interfacce
    fn pre_state(&self) -> Value {
        if self.pre.src.is_empty() { return Value::Null; }
        let st = if let Some(e) = &self.pre.error { format!("errore: {e}") } else if self.pre.loading { "carico".into() } else if self.pre.player.is_some() { "pronto".into() } else { String::new() };
        json!({ "src": self.pre.src, "status": st })
    }

    /// il canale e' in onda (o ci sta andando): fader su con il suo bus che arriva al pubblico, clip
    /// della timeline nella sua finestra, oppure un'uscita o la registrazione che lo mostra
    pub fn on_air(&self, ch: usize, need: &Need) -> bool {
        let Some(c) = self.chans.get(ch) else { return false };
        let bus = match c.cfg.bus.as_str() {
            "T" => true,
            b => { let b = (b == "B") as usize; need.bus[b] || self.xf_fade.is_some() || if b == 0 { self.xf < 1.0 } else { self.xf > 0.0 } }
        };
        need.ch.contains(&ch) || (bus && (c.visible_target() || c.level() > 0.0005 || (c.is_clip() && c.clip_on)))
    }

    /// i canali che un Blob guarda lavorano come il Blob: in onda se lui e' in onda, anche col fader giu'
    pub fn guardati(&self, need: &mut Need, used: &mut Vec<usize>) {
        for (i, c) in self.chans.iter().enumerate() {
            if c.kind() != Kind::Gen(GK_BLOB) { continue; }
            let Some(n) = c.cfg.blb.canale().filter(|n| *n != i) else { continue };
            if self.on_air(i, need) { need.ch.push(n); used.push(n); }
            else if c.visible_target() || used.contains(&i) { used.push(n); }
        }
    }

    /// chi e' fuori onda lavora al minimo (player::Pace), il programma viene prima. Il decoder della GPU
    /// ha un tetto: prima si conta chi e' in onda, poi chi e' pronto per un taglio (fader su sul bus
    /// nascosto, tutti i frame), poi le anteprime a fader giu' (`used`, pochi frame). Chi non ci sta, o
    /// tutti quando la macchina e' in affanno (`tight`), si vede a foto: per andare in onda da li' serve
    /// un seek, percio' ci si va solo quando serve. I file fermi (fuori onda, senza anteprima) non contano
    pub fn pace_off_air(&mut self, need: &Need, used: &[usize], tight: bool) {
        use crate::player::Pace;
        let mut load = 0.0;
        let mut off: Vec<(bool, usize)> = Vec::new();
        for (i, c) in self.chans.iter().enumerate() {
            let Some(p) = &c.player else { continue };
            if self.on_air(i, need) { load += p.decode_load(); p.set_pace(Pace::Full); }
            else if c.visible_target() || used.contains(&i) { off.push((!c.visible_target(), i)); }
        }
        off.sort();
        for (thin, i) in off {
            let Some(p) = &self.chans[i].player else { continue };
            let l = p.decode_load();
            // margine: chi e' gia' a foto torna a suonare solo se c'e' posto davvero
            let top = if p.pace() == Pace::Photo { 0.95 * DECODE_MAX } else { DECODE_MAX };
            if tight || (l > 0.0 && load + l > top) { p.set_pace(Pace::Photo); continue; }
            load += l;
            p.set_pace(if thin { Pace::Thin } else { Pace::Full });
        }
    }

    /// un'apertura ancora da cominciare serve ancora? (il canale puo' aver cambiato sorgente)
    pub fn load_wanted(&self, l: &Load) -> bool {
        if l.ch == PRE_ID { l.serial == self.pre.serial } else { self.chans.get(l.ch).is_some_and(|c| c.serial == l.serial) }
    }

    /// il cue in standby e' gia' stato chiamato (GO) mentre si apriva
    pub fn pre_urgent(&self) -> bool { self.pre.to.is_some() }

    /// il frame da caricare sulla GPU per questo canale, se ne e' arrivato uno nuovo
    pub fn take_frame(&mut self, ch: usize) -> Option<Frame> { self.chans.get_mut(ch)?.pend.take() }

    /// frame nuovi dai player: restano nel canale finche' non serve disegnarli (`take_frame`)
    pub fn pull_frames(&mut self, extra: &[usize]) -> u64 {
        let mut skipped = 0;
        let mut errs: Vec<f64> = Vec::new();
        let playing_clock = self.clock_playing;
        for (i, c) in self.chans.iter_mut().enumerate() { skipped += pull_one(i, c, extra, playing_clock, &mut errs); }
        for e in errs {
            self.clock_err.0 += 1;
            self.clock_err.1 += e;
            self.clock_err.2 = self.clock_err.2.max(e);
        }
        skipped
    }

    /// cosa disegnare in questo frame; `used`: canali che un'uscita mostra da soli (src c<n>)
    pub fn scene(&self, used: &[usize]) -> Scene {
        let mut chans = Vec::new();
        for (i, c) in self.chans.iter().enumerate() {
            if let Some(mut d) = draw_of(c, i, used.contains(&i)) {
                if !c.clip_aud_off {
                    self.audio_fx(c.aud_eff(), &mut d.fx);
                    if d.gk == GK_TESSUTO || d.gk == GK_LAVA || d.gk == GK_CELLULE || d.gk == GK_TESTI || d.gk == GK_VELI || d.gk == GK_CORDE2 || d.gk == GK_CRESTE2 || d.gk == GK_RILIEVO || d.gk == GK_LINEE || d.gk == GK_RETTE || d.gk == GK_FLUIDO || d.gk == GK_DATI || d.gk == GK_PROCESSI || d.gk == GK_GRIGLIE || d.gk == GK_PLEXUS || d.gk == GK_WIREFRAME || d.gk == GK_CRISTALLI || d.gk == GK_MICELIO || d.gk == GK_TAVOLE || d.gk == GK_BLOB || d.gk == GK_SPECTRA2 { d.ear = [self.aenv[0], self.aenv[1], self.aenv[2], self.aenv[4]]; }
                    if d.gk == GK_CORDE && self.audio_cfg.src != "off" {
                        d.cear = crate::corde::Ear { val: [self.aenv[0], self.aenv[1], self.aenv[2]], kick: self.aenv[4], on: true };
                    }
                }
                chans.push(d);
            }
        }
        Scene { chans, xf: self.xf as f32, trans: self.trans, tblend: self.tblend, master: (self.master * (1.0 - self.vtl.black)) as f32, blackout: self.blackout, res: self.res, small: [false; 2], prog: self.prog.quadro() }
    }

    /// foto del mixer come snap() della Regia web: crossfader, master, transizione e per ogni canale
    /// fader, blend, bus, tinta, velocita', effetti e reattivita' audio (la sorgente no)
    pub fn snap(&self) -> Value {
        let ch: Vec<Value> = self.chans.iter().map(|c| json!({
            "fader": c.fade.map(|f| f.to).unwrap_or(c.cfg.fader), "blend": BLENDS.get(c.cfg.blend as usize).copied().unwrap_or("source-over"),
            "ab": c.cfg.bus, "hue": c.cfg.hue, "speed": c.cfg.speed, "fx": fx_json(&c.cfg.fx), "aud": c.cfg.aud.json(),
        })).collect();
        json!({ "xf": self.xf_fade.map(|f| f.to).unwrap_or(self.xf), "master": self.master_fade.map(|f| f.to).unwrap_or(self.master),
                "trans": TRANS.get(self.trans as usize).copied().unwrap_or("dissolve"), "ch": ch })
    }

    /// richiama una scena (recallScene della Regia web): bus, blend e bande subito, tutto il resto
    /// arriva insieme in d secondi (fader, crossfader e master con le loro dissolvenze)
    fn scene_go(&mut self, k: usize, d: f64) -> Result<(), String> {
        let sc = self.scenes.get(k).filter(|x| x.is_object()).cloned().ok_or(format!("scena {} vuota", k + 1))?;
        if let Some(t) = sc["trans"].as_str() { self.trans = code_of(&TRANS, t); }
        let mut run = SceneRun { t0: self.now, d: d.max(0.0), ch: vec![None; self.chans.len()] };
        let empty = Vec::new();
        for (i, cs) in sc["ch"].as_array().unwrap_or(&empty).iter().enumerate().take(self.chans.len()) {
            {
                let c = &mut self.chans[i];
                if let Some(b) = cs["blend"].as_str() { if BLENDS.contains(&b) { c.cfg.blend = code_of(&BLENDS, b); } }
                if let Some(b) = cs["ab"].as_str() { if ["A", "B", "T"].contains(&b) { c.cfg.bus = b.into(); } }
                let from = Morph { hue: c.cfg.hue, speed: c.cfg.speed, fx: c.cfg.fx, aud_a: c.cfg.aud.t.map(|x| x.1) };
                let mut to_fx = Fx::default();
                if let Some(o) = cs["fx"].as_object() { apply_fx(&mut to_fx, o); }
                let mut aud = c.cfg.aud;
                aud.apply(&cs["aud"]);
                for (j, (b, _)) in aud.t.iter().enumerate() { c.cfg.aud.t[j].0 = *b; }
                let to = Morph { hue: cs["hue"].as_f64().unwrap_or(c.cfg.hue).rem_euclid(360.0), speed: cs["speed"].as_f64().unwrap_or(c.cfg.speed).clamp(0.0, 4.0),
                                 fx: to_fx, aud_a: aud.t.map(|x| x.1) };
                run.ch[i] = Some((from, to));
            }
            if let Some(f) = cs["fader"].as_f64() { self.fade_to(i, clampf(f, 0.0, 1.0), d); }
        }
        let set = |cur: f64, to: Option<f64>| to.map(|t| clampf(t, 0.0, 1.0)).filter(|t| (t - cur).abs() > 1e-6);
        if let Some(to) = set(self.xf, sc["xf"].as_f64()) {
            if d > 0.0 { self.xf_fade = Some(Fade { from: self.xf, to, t0: self.now, d }); } else { self.xf = to; self.xf_fade = None; }
        }
        if let Some(to) = set(self.master, sc["master"].as_f64()) {
            if d > 0.0 { self.master_fade = Some(Fade { from: self.master, to, t0: self.now, d }); } else { self.master = to; self.master_fade = None; }
        }
        self.scene_run = Some(run);
        self.scene_last = Some(k);
        self.scene_tick(self.now);
        Ok(())
    }

    fn scene_tick(&mut self, now: f64) {
        let Some(run) = &self.scene_run else { return };
        let k = if run.d > 0.0 { ((now - run.t0) / run.d).clamp(0.0, 1.0) } else { 1.0 };
        let e = ease(k) as f32;
        for (i, m) in run.ch.iter().enumerate() {
            let (Some((a, b)), Some(c)) = (m, self.chans.get_mut(i)) else { continue };
            c.cfg.hue = a.hue + (b.hue - a.hue) * e as f64;
            c.cfg.color = hsl(c.cfg.hue, 0.8, 0.5);
            c.cfg.speed = a.speed + (b.speed - a.speed) * e as f64;
            c.cfg.fx = lerp_fx(&a.fx, &b.fx, e);
            for j in 0..5 { c.cfg.aud.t[j].1 = a.aud_a[j] + (b.aud_a[j] - a.aud_a[j]) * e; }
        }
        if k >= 1.0 { self.scene_run = None; }
    }

    /// un canale toccato a mano durante una scena non si anima piu'
    fn scene_hands_off(&mut self, i: usize) {
        if let Some(r) = self.scene_run.as_mut() { if let Some(x) = r.ch.get_mut(i) { *x = None; } }
    }

    /// audioTick della Regia web: guadagno (sopra una soglia di 0,06), rilascio, livello, colpo
    fn audio_tick(&mut self, now: f64, dt: f64) {
        let Some(raw) = self.audio_raw.filter(|_| self.audio_cfg.src != "off") else {
            self.aenv = [0.0; 5];
            return;
        };
        let (g, dt32) = (self.audio_cfg.gain, dt as f32);
        let rel = self.audio_cfg.release.clamp(0.0, 0.999).powf(dt32 * 60.0);
        let level = raw[0] * 0.45 + raw[1] * 0.35 + raw[2] * 0.2;
        for (k, r) in [raw[0], raw[1], raw[2], level].into_iter().enumerate() {
            let v = ((r - 0.06) * g).clamp(0.0, 1.0);
            let p = self.aenv[k];
            self.aenv[k] = if v > p { v } else { p * rel + v * (1.0 - rel) };
        }
        if raw[0] > self.avg_low * self.audio_cfg.beat_th + 0.03 && now - self.last_beat > 0.18 {
            self.aenv[4] = 1.0;
            self.last_beat = now;
            self.colpi += 1;
        } else {
            self.aenv[4] *= (-dt32 * 7.0).exp();
        }
        self.avg_low = self.avg_low * 0.96 + raw[0] * 0.04;
        // rotazione della tinta in piu' col suono (fino a 720 gradi al secondo a 1)
        let env = self.aenv;
        for c in &mut self.chans {
            if c.clip_aud_off { continue; }
            let (b, a) = c.aud_eff().t[4];
            if b == 0 { continue; }
            let m = env[b as usize - 1] * a;
            if m > 0.001 {
                let sign = if c.cfg.fx.hspin < 0.0 { -1.0 } else { 1.0 };
                c.hph = (c.hph + sign * m * 720.0 * dt32).rem_euclid(360.0);
            }
        }
    }

    /// effetti di un canale mossi dall'audio (computeEff della Regia web)
    fn audio_fx(&self, aud: &Aud, fx: &mut Fx) {
        let m = |i: usize| { let (b, a) = aud.t[i]; if b == 0 { 0.0 } else { self.aenv[b as usize - 1] * a } };
        fx.zoom *= 1.0 + m(0);
        fx.noise = (fx.noise + m(1)).clamp(0.0, 1.0);
        fx.deform = (fx.deform + m(2)).clamp(0.0, 1.0);
        fx.fhue += m(3) * 180.0;
    }

    /// stato lento della Regia: risoluzione, transizione, uscite, sorgenti e blend dei canali
    fn regia_model(&mut self, v: &Value, loads: &mut Vec<Load>) {
        if let (Some(w), Some(h)) = (v["res"]["w"].as_f64(), v["res"]["h"].as_f64()) {
            self.res = ((w as u32).clamp(160, 7680), (h as u32).clamp(90, 4320));
        }
        if let Some(t) = v["trans"].as_str() { self.trans = code_of(&TRANS, t); }
        if let Some(t) = v["transBlend"].as_str() { self.tblend = code_of(&BLENDS, t); }
        // `comp` della Regia web v56: intero, quello che manca torna al valore iniziale (null = tutto spento)
        if let Some(c) = v.get("comp") { self.prog.da_set(c); }
        if let Some(outs) = v["outputs"].as_array() {
            let n: Vec<OutCfg> = outs.iter().map(|o| {
                let m = Slice::from_json(o);
                OutCfg {
                    id: o["id"].as_i64().unwrap_or(0), name: o["name"].as_str().unwrap_or("").into(), src: o["src"].as_str().unwrap_or("pgm").into(),
                    crop: m.crop, feather: m.feather, map: m.map, mesh: m.mesh,
                    mirror: o["mirror"].as_bool().unwrap_or(false), bri: o["bri"].as_f64().unwrap_or(1.0) as f32, mon: o["mon"].as_str().unwrap_or("").into(),
                    show: o["show"].as_bool().unwrap_or(false), sel: o["sel"].as_u64().unwrap_or(0) as usize,
                    con: o["con"].as_f64().unwrap_or(1.0).clamp(0.0, 4.0) as f32, main_on: o["mainOn"].as_bool().unwrap_or(true),
                    slice: o["sl"].as_array().into_iter().flatten().filter(|x| x.is_object()).take(100).map(Slice::from_json).collect(),
                    mk: gaia_link::maschere::da_json(&o["mk"]),
                    el: (o["el"][0].as_str() == Some("m"), o["el"][1].as_i64().unwrap_or(-1)),
                }
            }).collect();
            let key = |o: &Vec<OutCfg>| o.iter().map(|x| format!("{}|{}", x.id, x.mon)).collect::<Vec<_>>().join(",");
            if key(&n) != key(&self.outputs) { self.outputs_rev += 1; }
            self.outputs = n;
        }
        if let Some(chs) = v["ch"].as_array() {
            self.resize(chs.len());
            for (i, c) in chs.iter().enumerate() {
                let ch = &mut self.chans[i];
                if let Some(b) = c["ab"].as_str() { if ["A", "B", "T"].contains(&b) { ch.cfg.bus = b.into(); } }
                if let Some(b) = c["blend"].as_str() { ch.cfg.blend = code_of(&BLENDS, b); }
                if let Some(f) = c["fit"].as_str() { if ["cover", "contain", "stretch"].contains(&f) { ch.cfg.fit = f.into(); } }
                if !c["crop"].is_null() { ch.cfg.crop = [0.0; 4]; apply_crop(&mut ch.cfg.crop, &c["crop"]); }
                ch.cfg.sync = Sync::Free;
                ch.cfg.d = 0.0;
                let looping = c["loop"].as_bool().unwrap_or(true);
                if let Some(p) = &ch.player { p.set_looping(looping); }
                ch.cfg.looping = looping;
                if let Some(src) = c["src"].as_str() {
                    if src != ch.cfg.src {
                        if let Some(l) = self.load_src(i, src, looping, 0.0) { loads.push(l); }
                    }
                }
            }
        }
        // si unisce al modello salvato chiave per chiave: chi manda solo le uscite (Regia nativa,
        // 1/12) non cancella i canali della Regia web, e al riavvio si ritrova tutto
        if !self.regia_model.is_object() {
            self.regia_model = json!({});
        }
        if let (Some(m), Some(o)) = (self.regia_model.as_object_mut(), v.as_object()) {
            for (k, x) in o {
                if k != "cmd" {
                    m.insert(k.clone(), x.clone());
                }
            }
        }
    }

    /// stato veloce della Regia (a ogni frame): crossfader, master, e per canale
    /// [a, zoom, rot, fhue, inv, blur, bri, con, sat, noise, deform, dfreq, t, pos, paused, hue, speed]
    fn regia_frame(&mut self, v: &Value) {
        if let Some(x) = v["xf"].as_f64() { self.xf = clampf(x, 0.0, 1.0); self.xf_fade = None; }
        if let Some(x) = v["master"].as_f64() { self.master = clampf(x, 0.0, 1.0); self.master_fade = None; }
        if let Some(rows) = v["ch"].as_array() {
            for (i, r) in rows.iter().enumerate().take(self.chans.len()) {
                let g = |k: usize| r[k].as_f64();
                let gf = |k: usize, d: f64| r[k].as_f64().unwrap_or(d) as f32;
                let c = &mut self.chans[i];
                if let Some(a) = g(0) { c.cfg.fader = clampf(a, 0.0, 1.0); c.fade = None; }
                c.cfg.fx = Fx { zoom: gf(1, 1.0), rot: gf(2, 0.0), fhue: gf(3, 0.0), inv: gf(4, 0.0), blur: gf(5, 0.0), bri: gf(6, 100.0), con: gf(7, 100.0),
                                sat: gf(8, 100.0), noise: gf(9, 0.0), deform: gf(10, 0.0), dfreq: gf(11, 4.0), hspin: 0.0,
                                // la Regia web non li manda: restano quelli messi con ch.set
                                depth: c.cfg.fx.depth, dsty: c.cfg.fx.dsty, stereo: c.cfg.fx.stereo, smode: c.cfg.fx.smode };
                c.hph = 0.0;
                c.cfg.aud = Aud::default();
                if let Some(h) = g(15) { c.cfg.hue = h; c.cfg.color = hsl(h, 0.8, 0.5); }
                if let Some(sp) = g(16) { c.cfg.speed = clampf(sp, 0.0, 4.0); }
                c.paused = r[14].as_bool().unwrap_or(false) || g(14) == Some(1.0);
                // tempo: posizione del video nella Regia (o tempo del generatore); si riallinea solo
                // oltre una soglia, cosi' i piccoli ritardi della rete non fanno saltare il video
                let video = matches!(c.kind(), Kind::File);
                if let Some(tg) = if video { g(13) } else { g(12) } {
                    let mut diff = c.time - tg;
                    let dur = c.player.as_ref().filter(|p| c.cfg.looping && !p.is_still()).map(|p| p.duration).unwrap_or(0.0);
                    if dur > 0.0 { diff -= dur * (diff / dur).round(); }
                    if diff.abs() > if video { 0.4 } else { 0.2 } {
                        c.time -= diff;
                        // il giro di loop piu' vicino puo' cadere sotto zero: si resta nel tempo positivo
                        if c.time < 0.0 && dur > 0.0 { c.time = c.time.rem_euclid(dur); }
                        if c.time < 0.0 { c.time = tg; }
                    } else if video && diff.abs() > 0.03 {
                        // sotto la soglia: si recupera poco alla volta (circa un secondo a 60 frame/s),
                        // cosi' non resta uno scarto fisso e il video non salta
                        c.time -= diff * 0.05;
                    }
                }
            }
        }
        self.regia_frame = v.clone();
        self.regia_at = Some(self.now);
    }

    fn status(c: &Chan) -> String {
        if let Some(e) = &c.error { return if c.retry_at.is_some() { format!("errore: {e} (riprovo)") } else { format!("errore: {e}") }; }
        if c.loading { return if c.kind() == Kind::Live { "collego".into() } else { "carico".into() }; }
        if c.kind() == Kind::Live { return "dal vivo".into(); }
        if c.is_clip() && !c.clip_on { return format!("fuori dal suo tempo ({:.0}-{:.0} s)", c.cfg.t, c.cfg.t + c.cfg.d); }
        match c.kind() {
            Kind::Empty => "vuoto".into(),
            Kind::Unsupported => "non supportato dal motore".into(),
            Kind::Canvas if !c.has_frame && c.cfg.src == "text" => "disegno il testo".into(),
            Kind::Canvas if !c.has_frame && c.cfg.src == "spectra" => "disegno Spectra".into(),
            Kind::Canvas if !c.has_frame => "aspetto le immagini dalla Regia".into(),
            Kind::File if c.player.as_ref().is_some_and(|p| p.ended()) && !c.cfg.looping => "finito".into(),
            _ => if c.paused { "in pausa".into() } else { "pronto".into() },
        }
    }

    /// stato per le interfacce (senza la parte dell'uscita, che aggiunge il main)
    /// durata vera del cue k adesso (export della sequenza): quella impostata, quella del file in onda
    /// (alla velocita' del canale) o quella del file del cue audio; None = non si sa ancora
    pub fn cue_span_now(&self, k: usize) -> Option<f64> {
        let q = self.cues.get(k)?;
        if q.dur > 0.0 { return Some(q.dur); }
        if let Some(l) = self.live.as_ref().filter(|l| l.cue == k) {
            let c = &self.chans[l.ch];
            let p = c.player.as_ref().filter(|p| !p.is_still() && (!c.cfg.looping || q.io()))?;
            let d = (q.clip_end(Some(p.duration)).min(p.duration) - q.inn).max(0.0);
            return (d > 0.0).then(|| d / c.cfg.speed.max(0.01));
        }
        self.au_span(k)
    }

    /// timeline: tempo, in corsa, intervallo da esportare (il loop se c'e', se no tutta)
    pub fn vtl_info(&self) -> (f64, bool, f64, f64) {
        let v = &self.vtl;
        let (a, b) = if v.looping && v.lb - v.la > 0.05 { (v.la, v.lb) } else { (0.0, v.dur) };
        (v.t, v.playing, a, b)
    }

    pub fn state(&self) -> Value {
        let mut ch: Vec<Value> = self.chans.iter().enumerate().map(|(i, c)| {
            let p = c.player.as_ref();
            let pos = p.map(|p| if p.is_still() { 0.0 } else if c.cfg.looping { c.time.rem_euclid(p.duration) } else { c.time.clamp(0.0, p.duration) });
            json!({
                "i": i, "src": c.cfg.src, "look": c.look_on.as_ref().map(|l| &l.nome), "ramp": c.rampe.manca(self.now).map(|x| (x * 10.0).round() / 10.0), "status": Engine::status(c), "fader": (c.cfg.fader * 1000.0).round() / 1000.0,
                "bus": c.cfg.bus, "fit": c.cfg.fit, "crop": crop_json(&c.cfg.crop), "loop": c.cfg.looping, "speed": c.cfg.speed,
                "blend": BLENDS.get(c.cfg.blend as usize).copied().unwrap_or("source-over"), "hue": c.cfg.hue,
                "fx": fx_json(&c.cfg.fx), "aud": c.cfg.aud.json(),
                "txt": if c.cfg.src == "text" { c.cfg.txt.json() } else { Value::Null },
                "tes": c.cfg.tes.json(),
                "spx": c.cfg.spx.json(),
                "cde": c.cfg.cde.json(),
                "crs": c.cfg.crs.json(),
                "lava": c.cfg.lava.json(),
                "cellule": c.cfg.cel.json(),
                "testi": c.cfg.tst.json(),
                "veli": c.cfg.vel.json(),
                "corde2": c.cfg.cd2.json(),
                "creste2": c.cfg.cr2.json(),
                "rilievo": c.cfg.ril.json(),
                "linee": c.cfg.lne.json(),
                "rette": c.cfg.rtt.json(),
                "fluido": c.cfg.flu.json(),
                "dati": c.cfg.dat.json(),
                "processi": c.cfg.prc.json(),
                "griglie": c.cfg.gri.json(),
                "plexus": c.cfg.plx.json(),
                "wireframe": c.cfg.wfr.json(),
                "cristalli": c.cfg.cri.json(),
                "micelio": c.cfg.mic.json(),
                "tavole": c.cfg.tav.json(),
                "blob": c.cfg.blb.json(),
                "spectra2": c.cfg.sp2.json(),
                "sync": if c.cfg.sync == Sync::Clock { "clock" } else { "free" },
                "fader_to": c.fade.map(|f| f.to), "paused": c.paused, "shown": c.current.map(|x| (x * 1000.0).round() / 1000.0), "frames": c.new_frames, "pos": pos.map(|x| (x * 100.0).round() / 100.0), "dur": p.map(|p| (p.duration * 100.0).round() / 100.0),
                "fps": p.map(|p| (p.fps * 100.0).round() / 100.0), "size": p.map(|p| format!("{}x{}", p.width, p.height)),
                "vol": c.cfg.vol, "amute": c.cfg.amute, "up": c.cfg.up, "has_audio": p.is_some_and(|p| p.audio.as_ref().is_some_and(|a| a.is_timed() && a.enabled())),
                "decoder": p.map(|p| p.decoder.clone()), "skipped": c.skipped,
                "clip": if c.is_clip() { json!({ "t": c.cfg.t, "d": c.cfg.d, "fi": c.cfg.fi, "fo": c.cfg.fo, "op": c.cfg.op }) } else { Value::Null },
            })
        }).collect();
        // coi Tessuti in movimento: i valori d'arrivo, e quanto manca
        for (o, c) in ch.iter_mut().zip(&self.chans) { c.rampe.arrivi(&c.cfg, o); }
        let live = self.live.as_ref().map(|l| {
            let q = &self.cues[l.cue];
            let c = &self.chans[l.ch];
            let video = c.player.as_ref().filter(|p| !p.is_still());
            let dur = if q.dur > 0.0 { q.dur } else if let Some(p) = video.filter(|_| !c.cfg.looping || q.io()) { (q.clip_end(Some(p.duration)).min(p.duration) - q.inn).max(0.0) } else { 0.0 };
            let el = if video.is_some() { c.time - q.inn } else { l.el };
            json!({ "i": l.cue, "ch": l.ch, "name": q.name, "src": q.src, "end": q.end, "el": (el * 10.0).round() / 10.0,
                    "dur": (dur * 10.0).round() / 10.0, "paused": l.paused, "held": l.held })
        });
        json!({ "ch": ch, "cues": self.cues.len(), "sb": self.sb, "pre": self.pre_state(), "live": live,
                "master": (self.master * 1000.0).round() / 1000.0, "blackout": self.blackout, "vtl": self.vtl_state(), "au": self.au_state(),
                "mix": { "xf": (self.xf * 1000.0).round() / 1000.0, "xf_to": self.xf_fade.map(|f| f.to), "master_to": self.master_fade.map(|f| f.to),
                         "trans": TRANS.get(self.trans as usize).copied().unwrap_or("dissolve"), "tblend": BLENDS.get(self.tblend as usize).copied().unwrap_or("difference") },
                "prog": { "v": self.prog.json(), "giu": (self.prog_giu * 100.0).round() / 100.0 },
                "scenes": { "full": self.scenes.iter().map(|x| x.is_object()).collect::<Vec<_>>(), "last": self.scene_last, "running": self.scene_run.is_some() },
                "audio_in": { "src": self.audio_cfg.src, "gain": self.audio_cfg.gain, "release": self.audio_cfg.release, "beat": self.audio_cfg.beat_th,
                              "kick": self.colpi, "kick_ms": ((self.now - self.last_beat) * 1000.0).round().min(1e6),
                              "env": self.aenv.map(|x| (x * 1000.0).round() / 1000.0) },
                // uscite come le ha mandate la Regia (percentuali, mapping): la Regia nativa riparte da qui
                "outputs": self.regia_model["outputs"].clone(), "regia_res": self.regia_model["res"].clone() })
    }

    /// modello da salvare su disco (riparte da qui dopo un riavvio)
    pub fn model(&self) -> Value {
        let mut ch: Vec<Value> = self.chans.iter().map(|c| json!({
            // in dissolvenza si salva dove sta andando: al riavvio ci si ritrova li'
            "src": c.cfg.src, "fader": c.fade.map(|f| f.to).unwrap_or(c.cfg.fader), "bus": c.cfg.bus, "fit": c.cfg.fit, "crop": crop_json(&c.cfg.crop), "loop": c.cfg.looping, "speed": c.cfg.speed,
            "color": format!("#{:02x}{:02x}{:02x}", (c.cfg.color[0] * 255.0) as u8, (c.cfg.color[1] * 255.0) as u8, (c.cfg.color[2] * 255.0) as u8),
            "sync": if c.cfg.sync == Sync::Clock { "clock" } else { "free" }, "t": c.cfg.t, "in": c.cfg.inn,
            "d": c.cfg.d, "fi": c.cfg.fi, "fo": c.cfg.fo, "op": c.cfg.op,
            "start": if c.kind() == Kind::File { c.time.max(0.0) } else { 0.0 },
            "txt": c.cfg.txt.json(), "tes": c.cfg.tes.json(), "spx": c.cfg.spx.json(), "cde": c.cfg.cde.json(), "crs": c.cfg.crs.json(), "lava": c.cfg.lava.json(), "cellule": c.cfg.cel.json(), "testi": c.cfg.tst.json(), "veli": c.cfg.vel.json(), "corde2": c.cfg.cd2.json(), "creste2": c.cfg.cr2.json(), "rilievo": c.cfg.ril.json(), "linee": c.cfg.lne.json(), "rette": c.cfg.rtt.json(), "fluido": c.cfg.flu.json(), "dati": c.cfg.dat.json(), "processi": c.cfg.prc.json(), "griglie": c.cfg.gri.json(), "plexus": c.cfg.plx.json(), "wireframe": c.cfg.wfr.json(), "cristalli": c.cfg.cri.json(), "micelio": c.cfg.mic.json(), "tavole": c.cfg.tav.json(), "blob": c.cfg.blb.json(), "spectra2": c.cfg.sp2.json(), "vol": c.cfg.vol, "amute": c.cfg.amute, "up": c.cfg.up,
        })).collect();
        for (o, c) in ch.iter_mut().zip(&self.chans) { c.rampe.arrivi(&c.cfg, o); for (k, b) in &c.look_base { o[k] = b.clone(); } }
        let cues: Vec<Value> = self.cues.iter().map(|q| q.raw.clone()).collect();
        let live = self.live.as_ref().map(|l| json!({ "cue": l.cue, "ch": l.ch, "el": l.el, "paused": l.paused, "held": l.held }));
        // stato della Regia con i valori di adesso: canali, fader, crossfader e master possono essere
        // cambiati anche da comandi singoli (Regia nativa, scaletta), e al riavvio non devono tornare
        // quelli dell'ultimo regia.model / regia.frame
        let mut rm = if self.regia_model.is_object() { self.regia_model.clone() } else { json!({}) };
        rm["ch"] = json!(self.chans.iter().map(|c| json!({ "src": c.cfg.src, "ab": c.cfg.bus, "blend": BLENDS.get(c.cfg.blend as usize).copied().unwrap_or("source-over"),
                                                             "fit": c.cfg.fit, "crop": crop_json(&c.cfg.crop), "loop": c.cfg.looping, "hspin": c.cfg.fx.hspin, "aud": c.cfg.aud.json() })).collect::<Vec<_>>());
        rm["trans"] = json!(TRANS.get(self.trans as usize).copied().unwrap_or("dissolve"));
        rm["transBlend"] = json!(BLENDS.get(self.tblend as usize).copied().unwrap_or("difference"));
        rm["comp"] = self.prog.json();
        let mut rf = if self.regia_frame.is_object() { self.regia_frame.clone() } else { json!({}) };
        rf["xf"] = json!(self.xf_fade.map(|f| f.to).unwrap_or(self.xf));
        rf["master"] = json!(self.master_fade.map(|f| f.to).unwrap_or(self.master));
        let rows: Vec<Value> = self.chans.iter().enumerate().map(|(i, c)| {
            let mut r = rf["ch"].get(i).filter(|r| r.is_array()).cloned().unwrap_or_else(|| json!([0, 1, 0, 0, 0, 0, 100, 100, 100, 0, 0, 4, null, null, false, c.cfg.hue, c.cfg.speed]));
            r[0] = json!(c.fade.map(|f| f.to).unwrap_or(c.cfg.fader));
            // effetti di adesso (anche quelli messi con ch.set), non dell'ultimo regia.frame
            let f = &c.cfg.fx;
            for (k, x) in [f.zoom, f.rot, f.fhue, f.inv, f.blur, f.bri, f.con, f.sat, f.noise, f.deform, f.dfreq].into_iter().enumerate() { r[k + 1] = json!(x); }
            if let Some(a) = r.as_array_mut() { if a.len() > 16 { a[12] = Value::Null; a[13] = Value::Null; a[15] = json!(c.cfg.hue); a[16] = json!(c.cfg.speed); } }
            r
        }).collect();
        rf["ch"] = json!(rows);
        json!({ "v": 1, "prot": self.prot, "link": { "on": self.link.is_some() }, "aout": crate::audio::local_state().map(|a| json!({ "device": a["device"], "vol": a["vol"], "mon": a["mon"] })).or_else(|| crate::audio::console_state().map(|a| json!({ "con": { "clips": a["clips"], "tracks": a["tracks"] } }))), "scenes": self.scenes, "audio_in": { "src": self.audio_cfg.src, "gain": self.audio_cfg.gain, "release": self.audio_cfg.release, "beat": self.audio_cfg.beat_th },
                "channels": ch, "cues": cues, "sb": self.sb, "master": self.master_fade.map(|f| f.to).unwrap_or(self.master), "live": live, "regia": { "model": rm, "frame": rf } })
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
        // ultimo stato della Regia: uscite, mapping, mixer ed effetti come erano
        if m["regia"]["model"].is_object() {
            let mut rm = m["regia"]["model"].clone();
            rm["cmd"] = json!("regia.model");
            let _ = self.handle(&rm).map(|l| loads.extend(l));
        }
        if m["regia"]["frame"].is_object() { self.regia_frame(&m["regia"]["frame"]); self.regia_at = None; }
        // rotazione della tinta della Regia nativa: regia.frame la azzera, si rimette dopo
        if let Some(chs) = m["regia"]["model"]["ch"].as_array() {
            for (c, x) in self.chans.iter_mut().zip(chs) {
                if let Some(h) = x["hspin"].as_f64() { c.cfg.fx.hspin = (h as f32).clamp(-360.0, 360.0); }
                if x["aud"].is_object() { c.cfg.aud.apply(&x["aud"]); }
            }
        }
        if let Some(sc) = m["scenes"].as_array() {
            for (k, x) in sc.iter().take(SCENES).enumerate() { self.scenes[k] = if x.is_object() { x.clone() } else { Value::Null }; }
        }
        self.prot = m["prot"].as_bool().unwrap_or(false);
        if m["link"]["on"].as_bool() == Some(true) && self.link.is_none() { self.link_cmd(&json!({ "on": true })); }
        if m["aout"].is_object() {
            crate::audio::set_local(m["aout"]["device"].as_str(), m["aout"]["vol"].as_f64(), m["aout"]["mon"].as_bool());
            crate::audio::set_console(m["aout"]["con"]["clips"].as_bool(), m["aout"]["con"]["tracks"].as_bool());
        }
        if m["audio_in"].is_object() {
            let mut a = m["audio_in"].clone();
            a["cmd"] = json!("audio.in");
            let _ = self.handle(&a);
        }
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
    fn ritaglio_del_canale() {
        let mut e = Engine::new(PathBuf::from("C:/video"), 2);
        e.handle(&json!({ "cmd": "ch.set", "ch": 1, "crop": { "l": 0.12, "t": 0.09, "r": 0.9, "b": -1 } })).unwrap();
        // limiti: 0..0.45 per lato
        assert_eq!(e.chans[1].cfg.crop, [0.12, 0.09, 0.45, 0.0]);
        assert_eq!(e.state()["ch"][1]["crop"], json!({ "l": 0.12, "t": 0.09, "r": 0.45, "b": 0.0 }));
        // solo le chiavi date
        e.handle(&json!({ "cmd": "ch.set", "ch": 1, "crop": { "b": 0.1 } })).unwrap();
        assert_eq!(e.chans[1].cfg.crop, [0.12, 0.09, 0.45, 0.1]);
        // salvato e ripreso al riavvio
        let mut e2 = Engine::new(PathBuf::from("C:/video"), 1);
        e2.restore(&e.model(), 0.0);
        assert_eq!(e2.chans[1].cfg.crop, [0.12, 0.09, 0.45, 0.1]);
        e.handle(&json!({ "cmd": "ch.set", "ch": 1, "crop": "reset" })).unwrap();
        assert_eq!(e.chans[1].cfg.crop, [0.0; 4]);
    }

    #[test]
    fn chi_e_in_onda_passa_prima() {
        let mut e = Engine::new(PathBuf::from("C:/video"), 3);
        let l = e.handle(&json!({ "cmd": "ch.load", "ch": 0, "src": "C:/video/a.mp4", "bus": "A", "fader": 1 })).unwrap();
        e.handle(&json!({ "cmd": "ch.load", "ch": 1, "src": "C:/video/b.mp4", "bus": "B", "fader": 1 })).unwrap();
        e.handle(&json!({ "cmd": "ch.load", "ch": 2, "src": "C:/video/c.mp4", "bus": "A", "fader": 0 })).unwrap();
        e.handle(&json!({ "cmd": "xf", "v": 0 })).unwrap();
        let n = Need::default();
        assert!(e.on_air(0, &n) && !e.on_air(1, &n) && !e.on_air(2, &n));
        // un'uscita (o la registrazione) che mostra il canale o il bus lo mette in onda
        let mut u = Need::default();
        u.add("c2");
        u.add("B");
        assert!(e.on_air(1, &u) && e.on_air(2, &u));
        // il fader che sale e il crossfader che si muove contano da subito, non quando arrivano
        e.handle(&json!({ "cmd": "ch.set", "ch": 2, "fader": 1, "fade": 5 })).unwrap();
        assert!(e.on_air(2, &n));
        e.handle(&json!({ "cmd": "xf", "v": 1, "fade": 5 })).unwrap();
        assert!(e.on_air(1, &n));
        // cambiata la sorgente, l'apertura in attesa non serve piu'
        assert!(e.load_wanted(&l[0]));
        e.handle(&json!({ "cmd": "ch.load", "ch": 0, "src": "plasma" })).unwrap();
        assert!(!e.load_wanted(&l[0]));
    }

    #[test]
    fn preload_dello_standby() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "model.set", "model": { "cues": [
            { "src": "m:uno.mp4", "ch": 1, "end": "loop" }, { "src": "plasma" }, { "src": "m:tre.mp4", "ch": 2, "in": 4 } ] } })).unwrap();
        // il tick apre lo standby (cue 0) una volta sola
        let l = e.tick(0.0, 0.0, (0.0, false));
        let pre: Vec<_> = l.iter().filter(|l| l.ch == PRE_ID).collect();
        assert_eq!(pre.len(), 1);
        assert!(pre[0].path.ends_with("uno.mp4") && pre[0].looping);
        let s1 = pre[0].serial;
        assert!(e.tick(0.1, 0.1, (0.0, false)).iter().all(|l| l.ch != PRE_ID));
        assert_eq!(e.state()["pre"]["status"], "carico");
        // GO mentre si apre: nessuna seconda apertura, il file va al canale quando arriva
        let loads = e.handle(&json!({ "cmd": "cue.go" })).unwrap();
        assert!(loads.is_empty());
        assert!(e.chans[1].loading);
        let s = e.loaded(PRE_ID, s1, Err(anyhow::anyhow!("prova"))).unwrap();
        assert!(s.starts_with("CH2 errore"), "{s}");
        assert!(!e.chans[1].loading);
        // standby su un generatore: niente preload; poi il cue 2 col suo punto d'inizio
        assert!(e.tick(0.2, 0.1, (0.0, false)).iter().all(|l| l.ch != PRE_ID));
        assert!(e.state()["pre"].is_null());
        e.handle(&json!({ "cmd": "cue.goto", "i": 2 })).unwrap();
        let l = e.tick(0.3, 0.1, (0.0, false));
        let p = l.iter().find(|l| l.ch == PRE_ID).unwrap();
        assert!(p.path.ends_with("tre.mp4") && p.start == 4.0 && !p.looping);
        // un'apertura superata (standby cambiato) non tocca niente
        assert!(e.loaded(PRE_ID, s1, Err(anyhow::anyhow!("vecchia"))).is_none());
        e.handle(&json!({ "cmd": "cue.goto", "i": 1 })).unwrap();
        e.tick(0.4, 0.1, (0.0, false));
        assert!(e.state()["pre"].is_null());
    }

    #[test]
    fn cue_di_testo_seek_e_fine_cue() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "model.set", "model": { "cues": [
            { "name": "titolo", "src": "text", "text": "Atto primo", "tsty": { "size": 12 }, "ch": 1, "fi": 0, "dur": 10, "end": "hold", "fo": 3 },
            { "name": "due", "src": "plasma", "fi": 1 } ] } })).unwrap();
        e.handle(&json!({ "cmd": "cue.go" })).unwrap();
        assert_eq!(e.chans[1].cfg.txt.json()["t"], "Atto primo");
        e.handle(&json!({ "cmd": "cue.seek", "f": 0.5 })).unwrap();
        assert_eq!(e.state()["live"]["el"], 5.0);
        e.handle(&json!({ "cmd": "cue.end" })).unwrap();
        assert!(e.state()["live"].is_null());
        assert_eq!(e.sb, 1);
        assert_eq!(e.chans[1].fade.map(|f| f.to), Some(0.0));
    }

    #[test]
    fn pausa_e_posizione_del_canale() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "plasma" })).unwrap();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "seek": 5.0, "paused": true })).unwrap();
        assert_eq!(e.chans[0].time, 5.0);
        e.tick(1.0, 0.5, (0.0, false));
        assert_eq!(e.chans[0].time, 5.0);
        assert_eq!(e.state()["ch"][0]["paused"], true);
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "paused": false })).unwrap();
        e.tick(1.0, 0.5, (0.0, false));
        assert!(e.chans[0].time > 5.0);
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
        assert_eq!(e.chans[1].kind, Some(Kind::Gen(3)));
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
    fn scena_dalla_regia() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "regia.model", "res": { "w": 1280, "h": 720 }, "trans": "iris", "transBlend": "screen",
            "outputs": [{ "id": 1, "src": "pgm", "x": 50, "w": 50, "fl": 10, "mon": "*", "map": { "corners": [[0,0],[1,0],[1,1],[0,1]], "n": 2, "off": [[0,0],[0,0],[0,0],[0.1,0]] } }],
            "ch": [{ "src": "plasma", "ab": "A", "blend": "source-over" }, { "src": "m:x.mp4", "ab": "B", "blend": "screen" }, { "src": "solid", "ab": "T", "blend": "difference" }, { "src": "x:webcam", "ab": "T" }] })).unwrap();
        assert_eq!(e.res, (1280, 720));
        assert_eq!((e.trans, e.tblend), (6, 2));
        assert_eq!(e.outputs.len(), 1);
        assert!((e.outputs[0].crop[0] - 0.5).abs() < 1e-6 && e.outputs[0].map.n == 2);
        // slice, maschere e contrasto (v56); chi non li manda ha l'uscita di prima
        assert_eq!((e.outputs[0].con, e.outputs[0].parti().len(), e.outputs[0].mk.len()), (1.0, 1, 0));
        e.handle(&json!({ "cmd": "regia.frame", "xf": 0.3, "master": 0.9, "ch": [
            [1, 1.5, 10, 0, 0, 0, 100, 100, 100, 0, 0, 4, 12.5, null, false, 200, 1],
            [0.5, 1, 0, 0, 0, 0, 100, 100, 100, 0, 0, 4, 0, 3.0, false, 0, 1],
            [0.7, 1, 0, 0, 0, 0, 100, 100, 100, 0, 0, 4, 1, null, false, 0, 1],
            [1, 1, 0, 0, 0, 0, 100, 100, 100, 0, 0, 4, 0, null, false, 0, 1]] })).unwrap();
        let sc = e.scene(&[]);
        // il file non ha ancora un frame e la webcam non e' supportata: restano plasma e colore
        assert_eq!(sc.chans.iter().map(|c| c.ch).collect::<Vec<_>>(), vec![0, 2]);
        assert_eq!(sc.chans[0].gk, 6);
        assert!((sc.chans[0].fx.zoom - 1.5).abs() < 1e-6 && (sc.chans[0].t - 12.5).abs() < 1e-6);
        assert_eq!((sc.chans[1].bus, sc.chans[1].blend), (2, 5));
        assert!((sc.xf - 0.3).abs() < 1e-6 && (sc.master - 0.9).abs() < 1e-6);
        // tempo dei generatori dalla Regia, e video (senza player) allineato alla sua posizione
        assert!((e.chans[0].time - 12.5).abs() < 1e-9);
        assert!((e.chans[1].time - 3.0).abs() < 1e-9);
        // il modello salvato si riprende con uscite e mixer
        let m = e.model();
        let mut e2 = Engine::new(PathBuf::from("C:/video"), 1);
        e2.restore(&m, 0.0);
        assert_eq!(e2.outputs.len(), 1);
        assert_eq!(e2.chans.len(), 4);
        assert!((e2.xf - 0.3).abs() < 1e-6);
        // scarto piccolo su un video: recuperato a poco a poco, non tutto in un colpo
        e.chans[1].kind = Some(Kind::File);
        e.chans[1].time = 3.2;
        e.handle(&json!({ "cmd": "regia.frame", "ch": [[1], [0.5, 1, 0, 0, 0, 0, 100, 100, 100, 0, 0, 4, 0, 3.0, false, 0, 1]] })).unwrap();
        assert!(e.chans[1].time < 3.2 && e.chans[1].time > 3.15);
        // Regia nativa: manda solo le uscite; i canali della Regia web restano nel modello salvato
        e.handle(&json!({ "cmd": "regia.model", "outputs": [{ "id": 2, "src": "pgm", "mon": "esterno" }] })).unwrap();
        assert_eq!(e.outputs.len(), 1);
        assert_eq!(e.outputs[0].id, 2);
        assert_eq!(e.regia_model["ch"].as_array().map(|a| a.len()), Some(4));
        assert!(e.regia_model.get("cmd").is_none());
        assert_eq!(e.state()["outputs"][0]["mon"], "esterno");
        assert_eq!(e.state()["regia_res"]["w"], 1280);
    }

    #[test]
    fn effetti_dalla_regia_nativa() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "plasma", "fader": 1 })).unwrap();
        // solo le chiavi date, nei limiti; le altre restano
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "fx": { "zoom": 9, "blur": 3.5, "sat": 150 } })).unwrap();
        let f = e.chans[0].cfg.fx;
        assert!((f.zoom - 4.0).abs() < 1e-6 && (f.blur - 3.5).abs() < 1e-6 && (f.sat - 150.0).abs() < 1e-6 && (f.bri - 100.0).abs() < 1e-6);
        assert_eq!(e.state()["ch"][0]["fx"]["zoom"], 4.0);
        // rotazione della tinta: la anima il motore, 90 gradi al secondo
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "fx": { "fhue": 10, "hspin": 90 } })).unwrap();
        run(&mut e, 0.0, 1.0);
        let d = draw_of(&e.chans[0], 0, false).unwrap();
        assert!((d.fx.fhue - 100.0).abs() < 2.0, "fhue {}", d.fx.fhue);
        // al riavvio: effetti e rotazione come adesso
        let mut e2 = Engine::new(PathBuf::from("C:/video"), 1);
        e2.restore(&e.model(), 0.0);
        let f2 = e2.chans[0].cfg.fx;
        assert!((f2.zoom - 4.0).abs() < 1e-6 && (f2.blur - 3.5).abs() < 1e-6 && (f2.hspin - 90.0).abs() < 1e-6 && (f2.fhue - 10.0).abs() < 1e-6);
        // la Regia web manda gli effetti gia' calcolati: niente rotazione del motore in piu'
        e.handle(&json!({ "cmd": "regia.frame", "ch": [[1, 1, 0, 30, 0, 0, 100, 100, 100, 0, 0, 4, 0, null, false, 0, 1]] })).unwrap();
        assert_eq!(draw_of(&e.chans[0], 0, false).unwrap().fx.fhue, 30.0);
        // reset
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "fx": "reset" })).unwrap();
        assert_eq!(e.chans[0].cfg.fx.zoom, 1.0);
    }

    #[test]
    fn scene() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "plasma", "fader": 1, "bus": "A", "hue": 0, "fx": { "zoom": 1 } })).unwrap();
        e.handle(&json!({ "cmd": "xf", "v": 0 })).unwrap();
        e.handle(&json!({ "cmd": "scene.save", "k": 0 })).unwrap();
        // cambio tutto a mano, poi la scena 1 riporta com'era in 2 s
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "fader": 0, "bus": "B", "hue": 200, "fx": { "zoom": 3, "blur": 10 } })).unwrap();
        e.handle(&json!({ "cmd": "xf", "v": 1 })).unwrap();
        assert_eq!(e.state()["scenes"]["full"][0], true);
        e.handle(&json!({ "cmd": "scene.go", "k": 0, "fade": 2 })).unwrap();
        assert_eq!(e.chans[0].cfg.bus, "A"); // il bus subito
        run(&mut e, 0.0, 1.0);
        let f = e.chans[0].cfg.fx;
        assert!(f.zoom > 1.2 && f.zoom < 2.8 && e.chans[0].cfg.fader > 0.2 && e.chans[0].cfg.fader < 0.8, "a meta': {:?} {}", f, e.chans[0].cfg.fader);
        run(&mut e, 1.0, 2.2);
        let c = &e.chans[0].cfg;
        assert!((c.fx.zoom - 1.0).abs() < 1e-4 && c.fx.blur.abs() < 1e-4 && (c.fader - 1.0).abs() < 1e-6 && c.hue.abs() < 1e-6 && e.xf.abs() < 1e-6);
        assert!(e.scene_run.is_none());
        assert_eq!(e.state()["scenes"]["last"], 0);
        // vuota: errore; al riavvio le scene restano
        assert!(e.handle(&json!({ "cmd": "scene.go", "k": 3 })).is_err());
        let mut e2 = Engine::new(PathBuf::from("C:/video"), 1);
        e2.restore(&e.model(), 0.0);
        assert!(e2.scenes[0].is_object() && e2.scenes[1].is_null());
        // scena della Regia web (snap) importata, poi svuotata
        e.handle(&json!({ "cmd": "scene.set", "k": 5, "scene": { "xf": 0.5, "master": 1, "trans": "wipeL", "ch": [{ "fader": 0.3, "blend": "screen", "ab": "T", "hue": 90, "speed": 1, "fx": { "zoom": 2 }, "aud": {} }] } })).unwrap();
        e.handle(&json!({ "cmd": "scene.go", "k": 5, "fade": 0 })).unwrap();
        assert!((e.chans[0].cfg.fx.zoom - 2.0).abs() < 1e-6 && e.chans[0].cfg.bus == "T" && (e.xf - 0.5).abs() < 1e-6);
        e.handle(&json!({ "cmd": "scene.clear", "k": 5 })).unwrap();
        assert!(e.scenes[5].is_null());
    }

    #[test]
    fn testo_del_motore() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "text", "fader": 1, "txt": { "t": "Ciao", "size": 20, "anim": "crawl" } })).unwrap();
        assert_eq!(e.chans[0].kind(), Kind::Canvas);
        assert_eq!(e.state()["ch"][0]["status"], "disegno il testo");
        assert_eq!(e.state()["ch"][0]["txt"]["t"], "Ciao");
        // disegnato: si vede
        assert!(e.canvas_ready(0));
        assert!(draw_of(&e.chans[0], 0, false).is_some());
        // al riavvio: stesso testo e stile
        let mut e2 = Engine::new(PathBuf::from("C:/video"), 1);
        e2.restore(&e.model(), 0.0);
        assert_eq!((e2.chans[0].cfg.src.as_str(), e2.chans[0].cfg.txt.t.as_str(), e2.chans[0].cfg.txt.anim.as_str()), ("text", "Ciao", "crawl"));
    }

    #[test]
    fn reattivita_audio() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "plasma", "fader": 1, "aud": { "scale": { "b": "low", "a": 0.5 }, "noise": { "b": "beat", "a": 1 } } })).unwrap();
        e.handle(&json!({ "cmd": "audio.in", "src": "motore", "gain": 2 })).unwrap();
        assert_eq!(e.state()["ch"][0]["aud"]["scale"], json!({ "b": "low", "a": 0.5 }));
        // bassi forti per un po': scala in su, colpo sul primo picco
        e.audio_raw = Some([0.1, 0.1, 0.1]);
        run(&mut e, 0.0, 1.0);
        e.audio_raw = Some([0.56, 0.1, 0.1]);
        e.tick(1.01, 0.016, (0.0, false));
        assert!((e.aenv[0] - 1.0).abs() < 1e-6, "{:?}", e.aenv);
        assert_eq!(e.aenv[4], 1.0);
        let d = e.scene(&[]).chans.into_iter().find(|d| d.ch == 0).unwrap();
        assert!((d.fx.zoom - 1.5).abs() < 1e-4 && (d.fx.noise - 1.0).abs() < 1e-4, "{:?}", d.fx);
        // poi il suono si spegne: rilascio
        e.audio_raw = None;
        e.tick(1.03, 0.016, (0.0, false));
        assert_eq!(e.aenv, [0.0; 5]);
        // al riavvio: sorgente, guadagno e reattivita' del canale come adesso
        let mut e2 = Engine::new(PathBuf::from("C:/video"), 1);
        e2.restore(&e.model(), 0.0);
        assert_eq!((e2.audio_cfg.src.as_str(), e2.audio_cfg.gain), ("motore", 2.0));
        assert_eq!(e2.chans[0].cfg.aud.t[0], (1, 0.5));
        // la Regia web manda gli effetti gia' calcolati: reattivita' del motore spenta
        e.handle(&json!({ "cmd": "regia.frame", "ch": [[1, 1, 0, 0, 0, 0, 100, 100, 100, 0, 0, 4, 0, null, false, 0, 1]] })).unwrap();
        assert_eq!(e.chans[0].cfg.aud, Aud::default());
    }

    #[test]
    fn mixer_dalla_regia_nativa() {
        let mut e = eng();
        e.handle(&json!({ "cmd": "regia.frame", "xf": 0.0, "master": 1.0, "ch": [[1, 1.5, 10, 0, 0, 0, 100, 100, 100, 0, 0, 4, 0, null, false, 0, 1]] })).unwrap();
        // crossfader con dissolvenza del motore: a meta' strada a meta' tempo, poi arriva
        e.handle(&json!({ "cmd": "xf", "v": 1, "fade": 2 })).unwrap();
        assert_eq!(e.state()["mix"]["xf_to"], 1.0);
        run(&mut e, 0.0, 1.0);
        assert!((e.xf - 0.5).abs() < 0.02, "xf {}", e.xf);
        run(&mut e, 1.0, 2.1);
        assert_eq!(e.xf, 1.0);
        assert!(e.state()["mix"]["xf_to"].is_null());
        // CUT: subito
        e.handle(&json!({ "cmd": "xf", "v": 0 })).unwrap();
        assert_eq!(e.xf, 0.0);
        // canale: sorgente, bus, blend, tinta, fader in dissolvenza
        e.handle(&json!({ "cmd": "ch.set", "ch": 1, "src": "plasma", "bus": "B", "blend": "screen", "hue": 400, "fader": 0.8, "fade": 1 })).unwrap();
        run(&mut e, 2.1, 3.2);
        let st = e.state();
        assert_eq!((st["ch"][1]["bus"].as_str(), st["ch"][1]["blend"].as_str(), st["ch"][1]["hue"].as_f64()), (Some("B"), Some("screen"), Some(40.0)));
        assert!((e.chans[1].cfg.fader - 0.8).abs() < 1e-9);
        // numero dei canali
        e.handle(&json!({ "cmd": "ch.count", "n": 6 })).unwrap();
        assert_eq!(e.chans.len(), 6);
        e.handle(&json!({ "cmd": "ch.count", "n": 5 })).unwrap();
        // al riavvio torna tutto come adesso, non come l'ultimo regia.frame (effetti compresi)
        e.handle(&json!({ "cmd": "xf", "v": 0.25 })).unwrap();
        let mut e2 = Engine::new(PathBuf::from("C:/video"), 1);
        e2.restore(&e.model(), 0.0);
        assert_eq!(e2.chans.len(), 5);
        assert!((e2.xf - 0.25).abs() < 1e-9);
        assert!((e2.chans[1].cfg.fader - 0.8).abs() < 1e-9 && e2.chans[1].cfg.src == "plasma" && e2.chans[1].cfg.bus == "B");
        assert_eq!(e2.chans[1].cfg.blend, 2);
        assert!((e2.chans[1].cfg.hue - 40.0).abs() < 1e-9);
        assert!((e2.chans[0].cfg.fx.zoom - 1.5).abs() < 1e-6);
        // salvato durante una dissolvenza: si riparte da dove stava andando
        e.handle(&json!({ "cmd": "master", "v": 0, "fade": 2 })).unwrap();
        e.handle(&json!({ "cmd": "xf", "v": 1, "fade": 2 })).unwrap();
        e.handle(&json!({ "cmd": "ch.set", "ch": 1, "fader": 0, "fade": 2 })).unwrap();
        assert!(e.master > 0.9, "la dissolvenza e' appena partita");
        let mut e3 = Engine::new(PathBuf::from("C:/video"), 1);
        e3.restore(&e.model(), 0.0);
        assert_eq!((e3.master, e3.xf, e3.chans[1].cfg.fader), (0.0, 1.0, 0.0));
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
        assert!(e.scene(&[]).chans.is_empty());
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
    fn dal_vivo_riprova() {
        let mut e = Engine::new(PathBuf::from("C:/video"), 2);
        let l = e.handle(&json!({ "cmd": "ch.load", "ch": 1, "src": "ndi:PC73 (Uscita)", "fader": 1 })).unwrap();
        assert!(l.len() == 1 && l[0].live && l[0].path == "ndi:PC73 (Uscita)");
        assert_eq!(Engine::status(&e.chans[1]), "collego");
        e.tick(1.0, 0.016, (0.0, false));
        e.loaded(1, l[0].serial, Err(anyhow::anyhow!("nessuna immagine in 15 s")));
        assert!(Engine::status(&e.chans[1]).contains("riprovo"));
        assert!(e.tick(2.0, 0.016, (0.0, false)).is_empty());
        let again = e.tick(4.1, 0.016, (0.0, false));
        assert!(again.len() == 1 && again[0].live && again[0].serial > l[0].serial);
        assert!(e.scene(&[]).chans.is_empty()); // finche' non arriva un frame non si disegna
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
        assert!(e.scene(&[]).chans.is_empty());
    }

    #[test]
    fn anteprime_leggere() {
        let mut e = eng();
        for (ch, bus, fader) in [(0, "A", 1.0), (1, "B", 1.0), (2, "A", 0.0), (3, "T", 1.0)] {
            e.handle(&json!({ "cmd": "ch.set", "ch": ch, "src": "plasma", "bus": bus, "fader": fader })).unwrap();
        }
        let want = |ks: &[&str]| ks.iter().map(|k| (k.to_string(), 320)).collect::<Vec<_>>();
        let run = |e: &Engine, need: &Need, due: &[&str]| {
            let mut s = e.scene(&[0, 1, 2, 3]);
            s.lighten(need, &want(due));
            (s.chans.iter().map(|d| (d.ch, d.pv)).collect::<Vec<_>>(), s.small)
        };
        e.handle(&json!({ "cmd": "xf", "v": 0 })).unwrap();
        let no = Need::default();
        // crossfader su A: B nascosto e canale 2 a fader giu' non si disegnano
        assert_eq!(run(&e, &no, &["pgm", "A"]), (vec![(0, false), (3, false)], [false, true]));
        // la loro anteprima: piccoli
        assert_eq!(run(&e, &no, &["B"]).0, vec![(0, false), (1, true), (3, false)]);
        assert_eq!(run(&e, &no, &["c2"]).0, vec![(0, false), (2, true), (3, false)]);
        // un'uscita li mostra: pieni
        let mut n = Need::default();
        n.add("B"); n.add("c2"); n.add("pgm");
        assert_eq!(run(&e, &n, &["B", "c2"]), (vec![(0, false), (1, false), (2, false), (3, false)], [false, false]));
        // a meta' dissolvenza A e B pieni
        e.handle(&json!({ "cmd": "xf", "v": 0.5 })).unwrap();
        assert_eq!(run(&e, &no, &[]), (vec![(0, false), (1, false), (3, false)], [false, false]));
        // quali anteprime costano
        e.handle(&json!({ "cmd": "xf", "v": 1 })).unwrap();
        let s = e.scene(&[0, 1, 2, 3]);
        assert_eq!(["pgm", "A", "B", "c0", "c1", "c2", "c3", "c9"].map(|k| s.costs(k, &no)), [false, true, false, true, false, true, false, false]);
    }
}
