//! Mapping MIDI della Regia Standalone (28/12/2026): la parte senza porte e senza interfaccia.
//! Profili Akai (nomi dei controlli, LED), mappature, presa morbida, mappe di partenza.
//! Stessa logica della Plancia (plancia/control-profiles.js, control-map.js; docs/controller-midi.md),
//! dove sono scritte anche le fonti dei protocolli e cosa non e' stato verificato sugli apparecchi.
//!
//! Una funzione e' un testo: "xf", "fader:0", "auto:s" (s = canale selezionato), "slot:3",
//! "par:s:linee:amp" (un cursore preciso di un generatore), "fx:s:zoom".

use serde_json::{Value, json};
use std::collections::HashMap;

/// un messaggio utile; ch 1-16; nota rilasciata = v 0
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Msg {
    pub cc: bool,
    pub ch: u8,
    pub n: u8,
    pub v: u8,
}

pub fn parse(b: &[u8]) -> Option<Msg> {
    let (&s, &n, &v) = (b.first()?, b.get(1)?, b.get(2)?);
    let ch = (s & 15) + 1;
    match s & 0xF0 {
        0x90 => Some(Msg { cc: false, ch, n, v }),
        0x80 => Some(Msg { cc: false, ch, n, v: 0 }),
        0xB0 => Some(Msg { cc: true, ch, n, v }),
        _ => None,
    }
}

// ---------- funzioni ----------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arg {
    No,
    Canale,
    Scena,
    Cursore,
    /// una delle 8 manopole del Tessuto (gaia-link/src/manopole.rs)
    Manopola,
    /// pad della griglia VJ, 8 per riga dal basso (la pagina la dice la griglia)
    Pad,
    Colonna,
    /// composizione salvata della griglia
    Compo,
}
/// chiave, nome, continua (fader) o a colpo (tasto), a cosa si riferisce
pub type Fun = (&'static str, &'static str, bool, Arg);
pub const FUN: [Fun; 65] = [
    ("fader", "Fader del canale", true, Arg::Canale),
    ("xf", "Crossfader A/B", true, Arg::No),
    ("master", "Master", true, Arg::No),
    ("fade", "Durata della transizione (0-10 s)", true, Arg::No),
    ("pcon", "Programma: contrasto", true, Arg::No),
    ("plim", "Programma: limite del bianco", true, Arg::No),
    ("pgli", "Programma: glitch", true, Arg::No),
    ("pkal", "Programma: caleidoscopio", true, Arg::No),
    ("pwht", "Programma: bianchi in colore", true, Arg::No),
    ("slot", "Cursore del pannello aperto", true, Arg::Cursore),
    ("man", "Manopola del Tessuto (canale aperto o selezionato)", true, Arg::Manopola),
    ("auto", "AUTO del canale", false, Arg::Canale),
    ("sel", "Seleziona il canale", false, Arg::Canale),
    ("busa", "Canale sul bus A", false, Arg::Canale),
    ("busb", "Canale sul bus B", false, Arg::Canale),
    ("bust", "Canale su T (sopra A e B)", false, Arg::Canale),
    ("loop", "Loop del video", false, Arg::Canale),
    ("fxo", "Apri/chiudi il pannello FX", false, Arg::Canale),
    ("fxz", "Azzera gli effetti del canale", false, Arg::Canale),
    ("pzero", "Programma: spegni gli effetti", false, Arg::No),
    ("cut", "CUT", false, Arg::No),
    ("autox", "AUTO A/B", false, Arg::No),
    ("ftb", "FTB, dissolvenza a nero", false, Arg::No),
    ("scene", "Scena", false, Arg::Scena),
    ("screc", "Scene: REC", false, Arg::No),
    ("rnd", "Generatore: casuale", false, Arg::Canale),
    ("hprev", "Generatore: casuale precedente", false, Arg::Canale),
    ("hnext", "Generatore: casuale successivo", false, Arg::Canale),
    ("pprev", "Generatore: preset precedente", false, Arg::Canale),
    ("pnext", "Generatore: preset successivo", false, Arg::Canale),
    ("gprev", "Pannello FX: gruppo precedente", false, Arg::No),
    ("gnext", "Pannello FX: gruppo successivo", false, Arg::No),
    ("tab", "Pannello FX: scheda successiva", false, Arg::No),
    ("go", "Scaletta: GO", false, Arg::No),
    ("prev", "Scaletta: cue precedente", false, Arg::No),
    ("next", "Scaletta: cue successivo", false, Arg::No),
    ("first", "Scaletta: inizio", false, Arg::No),
    ("play", "Scaletta: play/pausa", false, Arg::No),
    ("endc", "Scaletta: fine cue", false, Arg::No),
    ("tlplay", "Timeline: play/pausa", false, Arg::No),
    ("tlstop", "Timeline: stop", false, Arg::No),
    ("rec", "Registrazione: avvia/ferma", false, Arg::No),
    ("csu", "Canale selezionato: successivo", false, Arg::No),
    ("cgiu", "Canale selezionato: precedente", false, Arg::No),
    ("panic", "Scaletta: sfuma tutto a nero", false, Arg::No),
    ("vcel", "VJ: cella della griglia", false, Arg::Pad),
    ("vcol", "VJ: lancia la colonna", false, Arg::Colonna),
    ("vcmp", "VJ: composizione salvata", false, Arg::Compo),
    ("vfan", "VJ: fantasia del layer", false, Arg::Canale),
    ("vrnd", "VJ: casuale del layer", false, Arg::Canale),
    ("vpll", "VJ: nuova palette del layer", false, Arg::Canale),
    ("vpal", "VJ: nuova palette a tutti i Tessuti", false, Arg::No),
    ("vclr", "VJ: svuota il layer", false, Arg::Canale),
    ("vauto", "VJ: autopilota del layer", false, Arg::Canale),
    ("vtap", "VJ: tap tempo", false, Arg::No),
    ("vuno", "VJ: primo battito della battuta", false, Arg::No),
    ("vhold", "VJ: ferma / riparti gli autopiloti", false, Arg::No),
    ("vmix", "VJ: autopilota del Mix", false, Arg::No),
    ("vmixp", "VJ: Mix precedente", false, Arg::No),
    ("vmixn", "VJ: Mix successivo", false, Arg::No),
    ("vlsu", "VJ: layer più in alto", false, Arg::No),
    ("vlgiu", "VJ: layer più in basso", false, Arg::No),
    ("vcsx", "VJ: colonne precedenti", false, Arg::No),
    ("vcdx", "VJ: colonne successive", false, Arg::No),
    ("vint", "VJ: intensità", true, Arg::No),
];
/// cursori del pannello raggiungibili con le manopole
pub const SLOTS: usize = 16;

pub fn fun(t: &str) -> Option<&'static Fun> {
    let k = t.split(':').next()?;
    FUN.iter().find(|f| f.0 == k)
}
/// i cursori imparati ("par", "fx") non sono in elenco: si aggiungono solo con Impara
pub fn imparato(t: &str) -> bool {
    t.starts_with("par:") || t.starts_with("fx:")
}
pub fn continua(t: &str) -> bool {
    imparato(t) || fun(t).is_some_and(|f| f.2)
}
/// secondo pezzo: "s" o numero
pub fn arg(t: &str) -> Option<&str> {
    t.split(':').nth(1)
}
pub fn arg_n(t: &str) -> usize {
    arg(t).and_then(|a| a.parse().ok()).unwrap_or(0)
}
/// "Riga 1 (in basso) · 3"
pub fn pad(k: usize) -> String {
    format!("Riga {} · {}", k / 8 + 1, k % 8 + 1)
}
/// voci e posizione della seconda tendina della riga
pub fn args(t: &str) -> (Vec<String>, usize) {
    let a = if imparato(t) { Arg::Canale } else { fun(t).map_or(Arg::No, |f| f.3) };
    match a {
        Arg::No => (vec![], 0),
        Arg::Canale => {
            let v = std::iter::once("Selezionato".to_string()).chain((1..=16).map(|c| format!("CH{c}"))).collect();
            (v, if arg(t) == Some("s") { 0 } else { arg_n(t) + 1 })
        }
        Arg::Scena => ((1..=8).map(|k| format!("Scena {k}")).collect(), arg_n(t)),
        Arg::Pad => ((0..64).map(pad).collect(), arg_n(t)),
        Arg::Compo => ((1..=8).map(|k| format!("Composizione {k}")).collect(), arg_n(t)),
        Arg::Colonna => ((1..=8).map(|k| format!("Colonna {k}")).collect(), arg_n(t)),
        Arg::Manopola => (gaia_link::manopole::NOMI.iter().map(|n| n.to_string()).collect(), arg_n(t)),
        Arg::Cursore => ((1..=SLOTS).map(|k| format!("Cursore {k}")).collect(), arg_n(t)),
    }
}
/// la stessa funzione con un'altra scelta nella seconda tendina
pub fn con_arg(t: &str, i: usize) -> String {
    let canale = imparato(t) || fun(t).is_some_and(|f| f.3 == Arg::Canale);
    let a = if canale { if i == 0 { "s".into() } else { (i - 1).to_string() } } else { i.to_string() };
    let mut p: Vec<&str> = t.split(':').collect();
    if p.len() < 2 { p.push(""); }
    p[1] = &a;
    p.join(":")
}
/// funzione scelta dall'elenco, con la sua prima voce
pub fn nuova(i: usize) -> String {
    let Some(f) = FUN.get(i) else { return String::new() };
    match f.3 {
        Arg::No => f.0.into(),
        Arg::Canale => format!("{}:s", f.0),
        _ => format!("{}:0", f.0),
    }
}
pub fn valida(t: &str) -> bool {
    let p: Vec<&str> = t.split(':').collect();
    let ch = |a: &str| a == "s" || a.parse::<usize>().is_ok_and(|c| c < 16);
    match p[0] {
        "par" => p.len() == 4 && ch(p[1]),
        "fx" => p.len() == 3 && ch(p[1]),
        _ => fun(t).is_some_and(|f| match f.3 {
            Arg::No => p.len() == 1,
            Arg::Canale => p.len() == 2 && ch(p[1]),
            Arg::Scena | Arg::Colonna | Arg::Compo | Arg::Manopola => p.len() == 2 && p[1].parse::<usize>().is_ok_and(|k| k < 8),
            Arg::Pad => p.len() == 2 && p[1].parse::<usize>().is_ok_and(|k| k < 64),
            Arg::Cursore => p.len() == 2 && p[1].parse::<usize>().is_ok_and(|k| k < SLOTS),
        }),
    }
}

// ---------- profili ----------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Led {
    No,
    Mono,
    /// verde, rosso, giallo (APC40)
    Ryg,
    /// tavolozza (APC mini mk2, APC40 mkII)
    Rgb,
    Anello,
}
#[derive(Clone, Debug)]
pub struct Ctl {
    pub id: String,
    pub label: String,
    pub cc: bool,
    pub ch: u8,
    pub n: u8,
    pub led: Led,
    pub rel: bool,
}
pub struct Profilo {
    pub id: &'static str,
    pub name: &'static str,
    pub ctl: Vec<Ctl>,
    pub init: Vec<Vec<u8>>,
    /// canali MIDI dei LED a colori: acceso, fioco, lampeggiante
    rgb: (u8, Option<u8>, u8),
}

fn note(id: String, label: String, ch: u8, n: u8, led: Led) -> Ctl {
    Ctl { id, label, cc: false, ch, n, led, rel: false }
}
fn cc(id: String, label: String, ch: u8, n: u8, led: Led) -> Ctl {
    Ctl { id, label, cc: true, ch, n, led, rel: false }
}
/// modo "Alternate Ableton Live": tutti i tasti momentanei, i LED li comanda il computer
fn sysex(pid: u8) -> Vec<u8> {
    vec![0xF0, 0x47, 0x7F, pid, 0x60, 0x00, 0x04, 0x42, 0x01, 0x00, 0x00, 0xF7]
}

fn apc40(mk2: bool) -> Profilo {
    let mut c = vec![];
    let pad = if mk2 { Led::Rgb } else { Led::Ryg };
    for r in 0..5u8 {
        for k in 0..8u8 {
            let (ch, n) = if mk2 { (1, (4 - r) * 8 + k) } else { (k + 1, 0x35 + r) };
            c.push(note(format!("pad-{}-{}", r + 1, k + 1), format!("Pad {}·{}", r + 1, k + 1), ch, n, pad));
        }
        c.push(note(format!("scene-{}", r + 1), format!("Scene launch {}", r + 1), 1, 0x52 + r, if mk2 { Led::Rgb } else { Led::Mono }));
    }
    for k in 0..8u8 {
        for (id, l, n) in [("stop", "Clip stop", 0x34), ("select", "Track select", 0x33), ("activator", "Activator", 0x32), ("solo", "Solo", 0x31), ("arm", "Rec arm", 0x30)] {
            c.push(note(format!("{id}-{}", k + 1), format!("{l} {}", k + 1), k + 1, n, Led::Mono));
        }
        c.push(cc(format!("fader-{}", k + 1), format!("Fader {}", k + 1), k + 1, 7, Led::No));
        c.push(cc(format!("tknob-{}", k + 1), format!("Track knob {}", k + 1), 1, 0x30 + k, Led::Anello));
        c.push(cc(format!("dknob-{}", k + 1), format!("Device knob {}", k + 1), 1, 0x10 + k, Led::Anello));
    }
    c.push(cc("master".into(), "Master fader".into(), 1, 0x0E, Led::No));
    c.push(cc("crossfader".into(), "Crossfader".into(), 1, 0x0F, Led::No));
    c.push(note("stop-all".into(), "Stop all clips".into(), 1, 0x51, Led::No));
    for (id, l, n) in [("play", "Play", 0x5B), ("record", "Record", 0x5D), ("up", "Su", 0x5E), ("down", "Giù", 0x5F), ("right", "Destra", 0x60), ("left", "Sinistra", 0x61), ("shift", "Shift", 0x62)] {
        c.push(note(id.into(), l.into(), 1, n, if n < 0x5E { Led::Mono } else { Led::No }));
    }
    if !mk2 {
        c.push(note("stop".into(), "Stop".into(), 1, 0x5C, Led::Mono));
    }
    let mut cue = cc("cue-level".into(), "Cue level".into(), 1, 0x2F, Led::No);
    cue.rel = true;
    c.push(cue);
    let mut init = vec![sysex(if mk2 { 0x29 } else { 0x73 })];
    if !mk2 {
        // anelli dell'APC40: tipo "volume"
        for k in 0..8u8 { init.push(vec![0xB0, 0x38 + k, 1]); init.push(vec![0xB0, 0x18 + k, 1]); }
    }
    Profilo { id: if mk2 { "apc40mk2" } else { "apc40" }, name: if mk2 { "Akai APC40 mkII" } else { "Akai APC40" }, ctl: c, init, rgb: (0, None, 14) }
}

fn mini(mk2: bool) -> Profilo {
    let mut c = vec![];
    for r in 0..8u8 {
        for k in 0..8u8 {
            c.push(note(format!("pad-{}-{}", r + 1, k + 1), format!("Pad {}·{}", r + 1, k + 1), 1, (7 - r) * 8 + k, if mk2 { Led::Rgb } else { Led::Ryg }));
        }
    }
    let (sotto, destra, shift) = if mk2 { (100, 112, 122) } else { (64, 82, 98) };
    for k in 0..8u8 {
        c.push(note(format!("track-{}", k + 1), format!("Pulsante sotto {}", k + 1), 1, sotto + k, Led::Mono));
        c.push(note(format!("scene-{}", k + 1), format!("Pulsante a destra {}", k + 1), 1, destra + k, Led::Mono));
        c.push(cc(format!("fader-{}", k + 1), format!("Fader {}", k + 1), 1, 48 + k, Led::No));
    }
    c.push(cc("master".into(), "Fader 9".into(), 1, 56, Led::No));
    c.push(note("shift".into(), "Shift".into(), 1, shift, Led::No));
    Profilo { id: if mk2 { "apcminimk2" } else { "apcmini" }, name: if mk2 { "Akai APC mini mk2" } else { "Akai APC mini" }, ctl: c, init: vec![], rgb: (6, Some(1), 14) }
}

pub fn profili() -> &'static [Profilo] {
    static P: std::sync::OnceLock<Vec<Profilo>> = std::sync::OnceLock::new();
    P.get_or_init(|| vec![mini(true), apc40(true), apc40(false), mini(false)])
}
pub fn profilo(id: &str) -> Option<&'static Profilo> {
    profili().iter().find(|p| p.id == id)
}
/// profilo dal nome della porta. La mini mk2 ha una seconda porta ("Notes", su Windows "MIDIIN2 (...)")
/// che non serve: aprirle tutte e due farebbe partire due volte ogni tasto
pub fn di_porta(name: &str) -> Option<&'static Profilo> {
    let s: String = name.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    if s.starts_with("midiin") || s.starts_with("midiout") || s.contains("notes") { return None; }
    let mk2 = |m: &str| s.split_once(m).is_some_and(|x| x.1.starts_with("mk2") || x.1.starts_with("mkii"));
    let id = if s.contains("apcmini") { if mk2("apcmini") { "apcminimk2" } else { "apcmini" } }
        else if s.contains("apc40") { if mk2("apc40") { "apc40mk2" } else { "apc40" } }
        else { return None };
    profilo(id)
}
/// come si chiama il controller nelle mappature: il profilo, o il nome della porta
pub fn dev(port: &str) -> String {
    di_porta(port).map_or_else(|| port.to_string(), |p| p.id.to_string())
}

/// stato di un LED: 0 spento, 1 mappato, 2 attivo, 3 lampeggia; colore; valore per gli anelli
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Luce {
    pub s: u8,
    pub col: Col,
    pub v: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Col {
    Verde,
    Rosso,
    Giallo,
    Arancio,
    Azzurro,
    Blu,
    Viola,
    Bianco,
}
impl Profilo {
    pub fn led(&self, c: &Ctl, l: Option<Luce>) -> Option<[u8; 3]> {
        let st = 0x90 + c.ch - 1;
        let l = l.unwrap_or(Luce { s: 0, col: Col::Verde, v: 0.0 });
        match c.led {
            Led::No => None,
            Led::Anello => Some([0xB0 + c.ch - 1, c.n, (l.v.clamp(0.0, 1.0) * 127.0).round() as u8]),
            Led::Mono => Some([st, c.n, match l.s { 2 => 1, 3 => 2, _ => 0 }]),
            Led::Ryg => {
                let k = match l.col { Col::Rosso | Col::Viola => 3, Col::Giallo | Col::Arancio => 5, _ => 1 };
                Some([st, c.n, match l.s { 0 => 0, 1 => 5, 2 => k, _ => k + 1 }])
            }
            Led::Rgb => {
                let v = match l.col { Col::Verde => 87, Col::Rosso => 72, Col::Giallo => 74, Col::Arancio => 61, Col::Azzurro => 78, Col::Blu => 41, Col::Viola => 67, Col::Bianco => 3 };
                let (on, dim, blink) = self.rgb;
                Some(match (l.s, dim) {
                    (0, _) => [0x90 + on, c.n, 0],
                    (1, Some(d)) => [0x90 + d, c.n, v],
                    (1, None) => [0x90, c.n, 1],
                    (2, _) => [0x90 + on, c.n, v],
                    _ => [0x90 + blink, c.n, v],
                })
            }
        }
    }
}

// ---------- mappature ----------

#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub dev: String,
    pub cc: bool,
    pub ch: u8,
    pub n: u8,
    pub t: String,
    pub inv: bool,
    pub rel: bool,
    /// presa morbida: agisce solo dopo aver raggiunto il valore di adesso
    pub presa: bool,
    /// corsa, 0-1
    pub lo: f64,
    pub hi: f64,
}
impl Map {
    pub fn new(dev: &str, m: Msg, t: &str) -> Map {
        let rel = profilo(dev).and_then(|p| p.ctl.iter().find(|c| (c.cc, c.ch, c.n) == (m.cc, m.ch, m.n))).is_some_and(|c| c.rel);
        Map { dev: dev.into(), cc: m.cc, ch: m.ch, n: m.n, t: t.into(), inv: false, rel, presa: true, lo: 0.0, hi: 1.0 }
    }
    pub fn vale(&self, dev: &str, m: &Msg) -> bool {
        self.cc == m.cc && self.ch == m.ch && self.n == m.n && self.dev == dev
    }
    /// "Fader 3" o "CC 48 · can 1"
    pub fn nome(&self) -> String {
        profilo(&self.dev).and_then(|p| p.ctl.iter().find(|c| (c.cc, c.ch, c.n) == (self.cc, self.ch, self.n))).map(|c| c.label.clone())
            .unwrap_or_else(|| format!("{} {} · can {}", if self.cc { "CC" } else { "Nota" }, self.n, self.ch))
    }
    fn chiave(&self) -> String {
        format!("{}|{}|{}|{}|{}", self.dev, self.cc, self.ch, self.n, self.t)
    }
    pub fn value(&self) -> Value {
        json!({ "dev": self.dev, "kind": if self.cc { "cc" } else { "note" }, "ch": self.ch, "n": self.n, "t": self.t, "inv": self.inv, "rel": self.rel, "presa": self.presa, "lo": self.lo, "hi": self.hi })
    }
}
/// solo le mappature valide di un file
pub fn da_value(v: &Value) -> Vec<Map> {
    let mut out: Vec<Map> = vec![];
    for m in v.as_array().into_iter().flatten() {
        let (Some(dev), Some(ch), Some(n)) = (m["dev"].as_str(), m["ch"].as_u64(), m["n"].as_u64()) else { continue };
        let cc = match m["kind"].as_str() { Some("cc") => true, Some("note") => false, _ => continue };
        let t = m["t"].as_str().unwrap_or("");
        if dev.is_empty() || !(1..=16).contains(&ch) || n > 127 || !(t.is_empty() || valida(t)) { continue; }
        let f = |k: &str, d: f64| m[k].as_f64().unwrap_or(d).clamp(0.0, 1.0);
        let x = Map { dev: dev.into(), cc, ch: ch as u8, n: n as u8, t: t.into(), inv: m["inv"].as_bool().unwrap_or(false), rel: m["rel"].as_bool().unwrap_or(false), presa: m["presa"].as_bool().unwrap_or(true), lo: f("lo", 0.0), hi: f("hi", 1.0) };
        if !out.contains(&x) { out.push(x); }
    }
    out
}
/// Impara: quel controllo fa questa funzione. Prende il posto di quello che faceva prima, e la
/// funzione lascia l'altro controllo dello stesso apparecchio
pub fn impara(maps: &mut Vec<Map>, dev: &str, m: Msg, t: &str) -> usize {
    maps.retain(|x| !(x.vale(dev, &m) || (x.dev == dev && x.t == t && !t.is_empty())));
    maps.push(Map::new(dev, m, t));
    maps.len() - 1
}

/// chi esegue: l'interfaccia (midi.rs), o una finta nelle prove
pub trait Regia {
    /// valore di adesso 0-1 (None = adesso non c'e': canale vuoto, altro generatore)
    fn get(&mut self, t: &str) -> Option<f64>;
    fn set(&mut self, t: &str, v: f64);
    fn colpo(&mut self, t: &str);
    /// il fader non ha ancora raggiunto il valore di adesso
    fn aspetta(&mut self, t: &str, fader: f64, ora: f64);
}

#[derive(Default)]
pub struct Stato {
    premuti: HashMap<String, bool>,
    /// valore lasciato da questo controllo: se e' ancora quello, il controllo ce l'ha in mano
    ultimo: HashMap<String, f64>,
    prima: HashMap<String, f64>,
}

/// un messaggio -> funzioni. Torna le righe che hanno risposto
pub fn esegui(m: Msg, dev: &str, maps: &[Map], st: &mut Stato, r: &mut dyn Regia) -> Vec<usize> {
    let mut hit = vec![];
    for (i, map) in maps.iter().enumerate().filter(|(_, x)| x.vale(dev, &m) && !x.t.is_empty()) {
        let k = map.chiave();
        let on = if m.cc { m.v >= 64 } else { m.v > 0 };
        let era = st.premuti.insert(k.clone(), on).unwrap_or(false);
        hit.push(i);
        if !continua(&map.t) {
            if on && !era { r.colpo(&map.t); }
            continue;
        }
        let Some(ora) = r.get(&map.t) else { continue };
        if !m.cc {
            // un tasto su un fader: premuto = in cima alla corsa, rilasciato = in fondo
            if on != era { r.set(&map.t, if on != map.inv { map.hi } else { map.lo }); }
            continue;
        }
        if map.rel {
            let d = if m.v < 64 { m.v as f64 } else { m.v as f64 - 128.0 };
            r.set(&map.t, (ora + if map.inv { -d } else { d } / 100.0).clamp(map.lo.min(map.hi), map.lo.max(map.hi)));
            continue;
        }
        let x = m.v as f64 / 127.0;
        let v = map.lo + if map.inv { 1.0 - x } else { x } * (map.hi - map.lo);
        let prima = st.prima.insert(k.clone(), v);
        let in_mano = st.ultimo.get(&k).is_some_and(|u| (u - ora).abs() < 0.015);
        if map.presa && !in_mano && (v - ora).abs() > 0.03 && !prima.is_some_and(|p| (p - ora) * (v - ora) <= 0.0) {
            r.aspetta(&map.t, v, ora);
            continue;
        }
        r.set(&map.t, v);
        st.ultimo.insert(k, r.get(&map.t).unwrap_or(v));
    }
    hit
}

/// mappa per la griglia VJ: i pad sono le celle (la riga in basso e' il layer piu' basso della pagina)
pub fn partenza_vj(id: &str) -> Vec<Map> {
    let Some(p) = profilo(id) else { return vec![] };
    let mut out = vec![];
    let mut add = |c: String, t: String| {
        if let Some(x) = p.ctl.iter().find(|x| x.id == c) { out.push(Map::new(id, Msg { cc: x.cc, ch: x.ch, n: x.n, v: 0 }, &t)); }
    };
    let apc40 = id.starts_with("apc40");
    let righe = if apc40 { 5 } else { 8 };
    for k in 0..8 {
        for r in 0..righe { add(format!("pad-{}-{}", righe - r, k + 1), format!("vcel:{}", r * 8 + k)); }
        add(format!("fader-{}", k + 1), format!("fader:{k}"));
        if apc40 {
            for (c, f) in [("stop", "vclr"), ("select", "sel"), ("activator", "vfan"), ("solo", "vrnd"), ("arm", "vauto")] { add(format!("{c}-{}", k + 1), format!("{f}:{k}")); }
            add(format!("dknob-{}", k + 1), format!("slot:{k}"));
            add(format!("tknob-{}", k + 1), format!("slot:{}", k + 8));
        } else {
            add(format!("track-{}", k + 1), format!("vfan:{k}"));
        }
    }
    add("master".into(), "master".into());
    if apc40 {
        add("crossfader".into(), "vint".into());
        for (c, t) in [("scene-1", "vmixp"), ("scene-2", "vmixn"), ("scene-3", "vmix"), ("scene-4", "vuno"), ("scene-5", "vtap"), ("stop-all", "vhold"), ("play", "vtap"), ("up", "vlsu"), ("down", "vlgiu"), ("left", "vcsx"), ("right", "vcdx")] { add(c.into(), t.into()); }
    } else {
        for (k, t) in ["vtap", "vhold", "vmixp", "vmixn", "vlsu", "vlgiu", "vcsx", "vcdx"].iter().enumerate() { add(format!("scene-{}", k + 1), (*t).into()); }
    }
    out
}

/// mappa di partenza di un controller
pub fn partenza(id: &str) -> Vec<Map> {
    let Some(p) = profilo(id) else { return vec![] };
    let mut out = vec![];
    let mut add = |c: String, t: String| {
        if let Some(x) = p.ctl.iter().find(|x| x.id == c) { out.push(Map::new(id, Msg { cc: x.cc, ch: x.ch, n: x.n, v: 0 }, &t)); }
    };
    let apc40 = id.starts_with("apc40");
    // colonna = canale del fader sotto; prima riga = scene
    let righe: &[&str] = if apc40 { &["pnext", "pprev", "rnd", "fxo"] } else { &["pnext", "rnd", "bust", "busb", "busa", "auto", "sel"] };
    for k in 0..8 {
        add(format!("fader-{}", k + 1), format!("fader:{k}"));
        add(format!("pad-1-{}", k + 1), format!("scene:{k}"));
        for (r, f) in righe.iter().enumerate() { add(format!("pad-{}-{}", r + 2, k + 1), format!("{f}:{k}")); }
        if apc40 {
            for (c, f) in [("select", "sel"), ("activator", "auto"), ("solo", "busa"), ("arm", "busb"), ("stop", "bust")] { add(format!("{c}-{}", k + 1), format!("{f}:{k}")); }
            add(format!("dknob-{}", k + 1), format!("slot:{k}"));
            add(format!("tknob-{}", k + 1), format!("slot:{}", k + 8));
        }
    }
    add("master".into(), "master".into());
    if apc40 {
        add("crossfader".into(), "xf".into());
        for (c, t) in [("scene-1", "cut"), ("scene-2", "autox"), ("scene-3", "go"), ("scene-4", "next"), ("scene-5", "prev"), ("stop-all", "ftb"), ("play", "tlplay"), ("stop", "tlstop"), ("up", "gprev"), ("down", "gnext"), ("left", "cgiu"), ("right", "csu")] { add(c.into(), t.into()); }
    } else {
        for (k, t) in ["cut", "autox", "ftb", "prev", "go", "next", "endc", "tlplay"].iter().enumerate() { add(format!("scene-{}", k + 1), (*t).into()); }
        for (k, t) in ["pprev:s", "pnext:s", "hprev:s", "rnd:s", "hnext:s", "gprev", "gnext", "fxo:s"].iter().enumerate() { add(format!("track-{}", k + 1), (*t).into()); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Finta(HashMap<String, f64>, Vec<String>, usize);
    impl Regia for Finta {
        fn get(&mut self, t: &str) -> Option<f64> { self.0.get(t).copied() }
        fn set(&mut self, t: &str, v: f64) { self.0.insert(t.into(), v); }
        fn colpo(&mut self, t: &str) { self.1.push(t.into()); }
        fn aspetta(&mut self, _: &str, _: f64, _: f64) { self.2 += 1; }
    }
    fn c(n: u8, v: u8) -> Msg { Msg { cc: true, ch: 1, n, v } }
    fn nota(n: u8, v: u8) -> Msg { Msg { cc: false, ch: 1, n, v } }

    #[test]
    fn messaggi() {
        assert_eq!(parse(&[0xB2, 7, 100]), Some(Msg { cc: true, ch: 3, n: 7, v: 100 }));
        assert_eq!(parse(&[0x80, 5, 64]), Some(nota(5, 0)));
        assert_eq!((parse(&[0xF8]), parse(&[0xC0, 1])), (None, None));
    }

    #[test]
    fn porte() {
        let id = |s| di_porta(s).map(|p| p.id);
        assert_eq!((id("APC mini mk2"), id("APC mini mk2 Control"), id("APC MINI")), (Some("apcminimk2"), Some("apcminimk2"), Some("apcmini")));
        assert_eq!((id("Akai APC40"), id("APC40 mkII"), id("APC40 MK2")), (Some("apc40"), Some("apc40mk2"), Some("apc40mk2")));
        assert_eq!((id("MIDIIN2 (APC mini mk2)"), id("APC mini mk2 Notes"), id("Traktor Kontrol Z1")), (None, None, None));
    }

    #[test]
    fn presa_morbida() {
        let maps = vec![Map::new("apcminimk2", c(48, 0), "fader:0")];
        let (mut st, mut r) = (Stato::default(), Finta::default());
        r.set("fader:0", 0.5);
        for v in [0, 20, 40] { esegui(c(48, v), "apcminimk2", &maps, &mut st, &mut r); }
        assert_eq!((r.get("fader:0"), r.2), (Some(0.5), 3));
        // attraversa il valore: preso, poi segue anche a salti
        esegui(c(48, 70), "apcminimk2", &maps, &mut st, &mut r);
        esegui(c(48, 127), "apcminimk2", &maps, &mut st, &mut r);
        assert_eq!(r.get("fader:0"), Some(1.0));
        // cambiato col mouse: va ripreso
        r.set("fader:0", 0.2);
        esegui(c(48, 120), "apcminimk2", &maps, &mut st, &mut r);
        assert_eq!(r.get("fader:0"), Some(0.2));
        // altro apparecchio o altro canale: niente
        assert!(esegui(c(48, 25), "apcmini", &maps, &mut st, &mut r).is_empty());
    }

    #[test]
    fn tasti_e_manopole() {
        let mut m = vec![Map::new("X", nota(1, 0), "auto:2"), Map::new("X", c(2, 0), "xf"), Map::new("X", nota(3, 0), "master"), Map::new("X", c(4, 0), "cut")];
        m[1].rel = true;
        let (mut st, mut r) = (Stato::default(), Finta::default());
        r.set("xf", 0.5);
        r.set("master", 0.3);
        for v in [127, 127, 0, 90] { esegui(nota(1, v), "X", &m, &mut st, &mut r); }
        assert_eq!(r.1, ["auto:2", "auto:2"]);
        esegui(c(2, 5), "X", &m, &mut st, &mut r);
        esegui(c(2, 126), "X", &m, &mut st, &mut r);
        assert!((r.get("xf").unwrap() - 0.53).abs() < 1e-9);
        esegui(nota(3, 1), "X", &m, &mut st, &mut r);
        assert_eq!(r.get("master"), Some(1.0));
        esegui(nota(3, 0), "X", &m, &mut st, &mut r);
        assert_eq!(r.get("master"), Some(0.0));
        for v in [10, 70, 100, 20, 64] { esegui(c(4, v), "X", &m, &mut st, &mut r); }
        assert_eq!(r.1.iter().filter(|t| *t == "cut").count(), 2);
        m[1].rel = false;
        m[1].inv = true;
        m[1].presa = false;
        esegui(c(2, 127), "X", &m, &mut st, &mut r);
        assert_eq!(r.get("xf"), Some(0.0));
    }

    #[test]
    fn mappe_di_partenza() {
        for p in profili() {
            let m = partenza(p.id);
            assert!(m.len() > 70, "{}", p.id);
            for (i, x) in m.iter().enumerate() {
                assert!(valida(&x.t), "{} {}", p.id, x.t);
                assert!(!m[..i].iter().any(|y| (y.cc, y.ch, y.n) == (x.cc, x.ch, x.n)), "{} {} due volte", p.id, x.nome());
            }
            // i controlli del profilo mandano messaggi tutti diversi
            for (i, x) in p.ctl.iter().enumerate() { assert!(!p.ctl[..i].iter().any(|y| (y.cc, y.ch, y.n) == (x.cc, x.ch, x.n)), "{} {}", p.id, x.id); }
            assert_eq!(da_value(&Value::Array(m.iter().map(Map::value).collect())), m);
        }
    }

    #[test]
    fn impara_e_righe() {
        let mut m = partenza("apcminimk2");
        let n = m.len();
        // il pad delle scene ora fa CUT: lascia la scena, e CUT lascia il suo tasto
        impara(&mut m, "apcminimk2", nota(56, 127), "cut");
        assert_eq!((m.len(), m.iter().filter(|x| x.t == "cut").count(), m.iter().any(|x| x.t == "scene:0")), (n - 1, 1, false));
        assert_eq!((args("auto:s").1, args("auto:3").1, args("scene:7").1, args("cut").0.len()), (0, 4, 7, 0));
        assert_eq!((con_arg("auto:s", 2), con_arg("par:s:linee:amp", 1), con_arg("slot:0", 5)), ("auto:1".into(), "par:0:linee:amp".into(), "slot:5".to_string()));
        for i in 0..FUN.len() { assert!(valida(&nuova(i)), "{}", FUN[i].0); }
        assert!(!valida("auto") && !valida("scene:8") && !valida("par:s:x") && !valida("boh"));
        assert!(da_value(&json!([{ "dev": "X", "kind": "cc", "ch": 17, "n": 1, "t": "xf" }, { "dev": "X", "kind": "cc", "ch": 1, "n": 1, "t": "boh" }])).is_empty());
    }

    #[test]
    fn luci() {
        let p = profilo("apcminimk2").unwrap();
        let pad = &p.ctl[0];
        let l = |s| Some(Luce { s, col: Col::Rosso, v: 0.0 });
        assert_eq!((p.led(pad, None), p.led(pad, l(1)), p.led(pad, l(2)), p.led(pad, l(3))), (Some([0x96, 56, 0]), Some([0x91, 56, 72]), Some([0x96, 56, 72]), Some([0x9E, 56, 72])));
        let p = profilo("apc40").unwrap();
        assert_eq!(p.led(&p.ctl[0], l(3)), Some([0x90, 0x35, 4]));
        let k = p.ctl.iter().find(|c| c.id == "dknob-1").unwrap();
        assert_eq!(p.led(k, Some(Luce { s: 1, col: Col::Verde, v: 0.5 })), Some([0xB0, 0x10, 64]));
    }
}
