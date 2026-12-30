//! Griglia VJ (28/12/2026), dalla Regia web v56: clip in righe (i layer sono i canali, L1 in basso) e
//! colonne, tempo dal kick o a mano, lanci a tempo, autopilota per layer, rotazione, Mix e generi.
//! Qui c'e' solo la logica: chi la usa (la Regia nativa) le passa i canali e i colpi e manda al motore
//! gli `Atto` che escono. Lo stato sta nel set in `vj`, con le chiavi della pagina.
//! Differenza dalla pagina: le dissolvenze e l'attesa che la clip nuova sia pronta le fa il motore.

use crate::regia::V56;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

mod salvati;
pub use salvati::{Compo, Preset, Voce, USI};

pub const LAYER: usize = 10;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cella {
    pub src: String,
    pub name: String,
    /// regolazioni del generatore salvate nella clip (Null = quelle che ha il layer)
    pub par: Value,
    /// esclusa dagli automatismi
    pub off: bool,
    /// energia: 0 bassa, 1 media, 2 alta
    pub e: Option<usize>,
    /// tipo scelto a mano: L linee sul nero, D scura, F fondo
    pub kd: Option<char>,
    /// quello che la pagina ha in piu' (miniatura...): torna nel set com'era
    pub altro: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Auto { pub on: bool, pub ev: String, pub m: String, pub p: f64, pub pr: String }
impl Auto {
    pub fn base(l: usize) -> Self {
        let ev = match l { 0 => "s60", 1 | 2 => "b32", 3 | 4 => "b8", 5 => "b4", 6 | 7 => "b16", _ => "b32" };
        Self { on: false, ev: ev.into(), m: "auto".into(), p: 1.0, pr: "sempre".into() }
    }
}

/// quello che la griglia sa di un canale
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Canale { pub src: String, pub fader: f64, pub blend: String }
impl Canale {
    fn pieno(&self) -> bool { !vuota(&self.src) }
}
fn vuota(s: &str) -> bool { s.is_empty() || s == "none" }
/// Tessuti troppo pesanti per averne due insieme: nella griglia ne parte uno solo, a mano e da soli (30/12/2026)
fn da_solo(s: &str) -> bool { s == "micelio" }

#[derive(Clone, Debug, PartialEq)]
pub enum Atto {
    /// carica la clip nel layer; `dis` = secondi di dissolvenza incrociata, 0 = netto
    Carica { l: usize, src: String, par: Value, dis: f64 },
    Svuota { l: usize },
    /// casuale del Tessuto: tutto, o solo la fantasia
    Caso { l: usize, tutto: bool, dis: f64 },
    /// un aspetto preciso del generatore che c'e' gia'
    Aspetto { l: usize, par: Value, dis: f64 },
    Fusione { l: usize, blend: String },
    Bus { l: usize, bus: &'static str },
    Fader { l: usize, v: f64 },
    /// quanto si vede ogni layer, oltre al fader
    Visibili(Vec<f64>),
    Glitch(f64),
    /// caleidoscopio del programma: quanto, spicchi, rotazione, zoom
    Caleido([f64; 4]),
    /// palette nuova a tutti i Tessuti; `auto`: i layer tenuti restano come sono
    Palette { auto: bool },
    Dico(String),
}

/// ogni quanto: b = battiti, s = secondi
pub const EVS: [(&str, &str); 14] = [
    ("b1", "1 battito"), ("b2", "2 battiti"), ("b4", "1 battuta"), ("b8", "2 battute"), ("b16", "4 battute"), ("b32", "8 battute"), ("b64", "16 battute"),
    ("b128", "32 battute"), ("b256", "64 battute"), ("s15", "15 s"), ("s30", "30 s"), ("s60", "1 min"), ("s120", "2 min"), ("s240", "4 min"),
];
pub const MODI: [(&str, &str); 8] = [
    ("auto", "auto"), ("ft", "fantasia o tutto"), ("none", "non cambia clip"), ("rand", "a caso"), ("seq", "in fila"), ("en", "con l'energia"), ("f", "fantasia Tessuto"), ("t", "casuale Tessuto"),
];
pub const PRESENZE: [(&str, &str); 4] = [("sempre", "sempre acceso"), ("alterna", "alterna on/off"), ("caso", "on/off a caso"), ("respiro", "respiro lento")];
/// che colori prendono i Tessuti nei casuali (dai dadi, dall'autopilota, dal Mix), dalla v66
pub const PAL_MODI: [(&str, &str); 5] = [("mix", "miste: un po' di tutto"), ("pre", "predefinite"), ("cas", "casuali"), ("no", "non cambiare i colori"), ("tut", "una per tutti i layer")];
/// palette comuni a tutti i Tessuti: quattro tinte
pub const PAL_LIB: [(&str, [&str; 4]); 28] = [
    ("Segnale", ["#ff3c00", "#1a34ff", "#00a878", "#ffb400"]),
    ("Neon", ["#ff2f9e", "#00c8ff", "#7a1cff", "#b4f000"]),
    ("Brace", ["#ff2a00", "#ff8a00", "#c01850", "#ffc02a"]),
    ("Abisso", ["#0040ff", "#00c0d8", "#3a1cff", "#00e098"]),
    ("Bosco", ["#00a050", "#9ad000", "#006a5a", "#ffb400"]),
    ("Lampone e petrolio", ["#e0106a", "#00a0b8", "#5a1cff", "#ff8a1f"]),
    ("Acido", ["#b8f000", "#ff2fae", "#0050ff", "#ff9a00"]),
    ("Viola e lime", ["#7a1cff", "#a0f000", "#ff3c7a", "#00c0d0"]),
    ("Rosso laser", ["#ff1414", "#b00020", "#ff5a1f", "#7a0014"]),
    ("Blu elettrico", ["#0a2cff", "#0090ff", "#4a1cff", "#00d0ff"]),
    ("Fosforo", ["#00f050", "#00a040", "#98f000", "#007a58"]),
    ("Ciano e rosso", ["#00d8e0", "#ff1c2c", "#0088a0", "#ff6a3c"]),
    ("Magenta e oro", ["#ff00a0", "#ffb000", "#a000ff", "#ff4a1c"]),
    ("Tramonto", ["#ff5a1f", "#ff1f6a", "#7a1cff", "#ffb01f"]),
    ("Aurora", ["#00f0a0", "#00a0ff", "#8a3cff", "#ff3cc8"]),
    ("Rame e turchese", ["#e0702a", "#00c0b0", "#8a3a10", "#ffa840"]),
    ("Corallo e menta", ["#ff5a50", "#20e0a0", "#ff9a3c", "#0090b0"]),
    ("Indaco e arancio", ["#3a28ff", "#ff7a00", "#0070ff", "#ffb43c"]),
    ("Officina", ["#ff7a00", "#0a3cff", "#0c7a44", "#ff2f9e"]),
    ("Vino e verde", ["#a00a3c", "#00c878", "#ff3c5a", "#508c00"]),
    ("RGB", ["#ff0000", "#00f000", "#0000ff", "#ff00ff"]),
    ("CMY", ["#00e8f0", "#ff00e0", "#ffe000", "#0060ff"]),
    ("Bianco e rosso", ["#f0f0f4", "#ff1a28", "#8890a0", "#b00014"]),
    ("Bianco e blu", ["#eef2ff", "#1a4cff", "#00b8e8", "#0a1ea0"]),
    ("Bianco e oro", ["#f6f0e4", "#ffa800", "#ff5a00", "#8a4a00"]),
    ("Bianco e verde", ["#ecf6f0", "#00d878", "#00907a", "#9ae000"]),
    ("Bianco e viola", ["#f4eefc", "#8a2cff", "#ff2f9e", "#3a1cb0"]),
    ("Gesso", ["#e8e8ec", "#9aa0ac", "#f4f4f8", "#5a606c"]),
];
pub const LANCI: [(u32, &str); 5] = [(0, "subito"), (1, "battito"), (4, "battuta"), (8, "2 battute"), (16, "4 battute")];
pub const DISSOLVENZE: [(&str, &str); 7] = [("", "auto (segue il tempo)"), ("0", "netta"), ("0.5", "0,5 s"), ("1", "1 s"), ("2", "2 s"), ("4", "4 s"), ("8", "8 s")];
pub const MIX_COSA: [(&str, &str); 3] = [("cb", "canali + fusioni"), ("c", "solo canali"), ("b", "solo fusioni")];
pub const ROTAZIONI: [(&str, &str); 3] = [("", "no"), ("giro", "in giro"), ("caso", "a caso")];
/// glitch automatico: (chiave, nome, ogni quanti battiti, quanto dura, probabilita')
pub const GLITCH: [(&str, &str, i64, i64, f64); 4] = [
    ("", "no", 0, 0, 0.0), ("raro", "raro (16 battute)", 64, 2, 0.6), ("mom", "a momenti (8 battute)", 32, 4, 0.75), ("spesso", "spesso (4 battute)", 16, 2, 0.85),
];
pub const ENERGIE: [&str; 3] = ["bassa", "media", "alta"];

pub struct Genere {
    pub k: &'static str, pub n: &'static str, pub t: &'static str,
    r: [f64; 2], bpm: f64, lo: f64, vis: usize, mx: &'static str, xf: &'static str, bl: &'static [&'static str], gl: (&'static str, f64),
    ev: [&'static str; 2], p: f64,
}
/// tempo atteso, passo dei layer e del Mix, dissolvenza e fusioni adatte. Fader, clip e colori restano tuoi
pub const GENERI: [Genere; 5] = [
    Genere { k: "chill", n: "Chillout", t: "60-90 BPM: fondo + 1, fantasia ogni 16 battute, canali ogni 64, dissolvenze di 8 s", r: [60.0, 90.0], bpm: 76.0, lo: 50.0, vis: 2, mx: "b256", xf: "8", bl: &["screen", "add50", "diff50"], gl: ("raro", 0.18), ev: ["b128", "b64"], p: 0.7 },
    Genere { k: "down", n: "Downtempo", t: "90-115 BPM: fondo + 1 linea, o fino a 3 linee sul nero: fantasia ogni 8 battute, canali ogni 32, dissolvenze di 4 s", r: [88.0, 116.0], bpm: 100.0, lo: 65.0, vis: 3, mx: "b128", xf: "4", bl: &["screen", "add50", "diff50", "subtract"], gl: ("raro", 0.35), ev: ["b64", "b32"], p: 0.75 },
    Genere { k: "house", n: "120-130", t: "120-130 BPM: fondo + 1 linea, o fino a 3 linee sul nero: fantasia ogni 4 battute, canali ogni 16, dissolvenze di 2 s", r: [117.0, 133.0], bpm: 125.0, lo: 85.0, vis: 3, mx: "b64", xf: "2", bl: &[], gl: ("mom", 0.6), ev: ["b32", "b16"], p: 0.75 },
    Genere { k: "tekno", n: "140-160", t: "140-160 BPM: fondo + 1 linea, o fino a 3 linee sul nero: fantasia ogni 4 battute, canali ogni 16, dissolvenze di mezzo secondo", r: [137.0, 164.0], bpm: 150.0, lo: 95.0, vis: 3, mx: "b64", xf: "0.5", bl: &[], gl: ("spesso", 0.8), ev: ["b32", "b16"], p: 0.9 },
    Genere { k: "dnb", n: "Drum'n'bass", t: "165-180 BPM: fantasia ogni 2 battute con tagli netti, fondo piu' lento, canali ogni 16", r: [165.0, 182.0], bpm: 174.0, lo: 115.0, vis: 3, mx: "b64", xf: "0", bl: &["lighter", "difference", "subtract", "screen"], gl: ("spesso", 1.0), ev: ["b32", "b8"], p: 0.8 },
];
/// preset dell'autopilota: (nome, rotazione ogni quanto e come, visibili, [fondo, altri] ogni quanto, probabilita', presenza degli altri)
type Pilota = (&'static str, &'static str, &'static str, usize, [&'static str; 2], f64, &'static str);
pub const PRESET: [Pilota; 5] = [
    ("Morbido lungo", "b32", "giro", 3, ["s240", "b64"], 0.8, "sempre"),
    ("Fondo e respiro", "b64", "caso", 2, ["s240", "b128"], 0.6, "respiro"),
    ("Ritmico", "b8", "giro", 3, ["b32", "b8"], 1.0, "sempre"),
    ("Rapido alternato", "b4", "caso", 2, ["b16", "b4"], 0.7, "sempre"),
    ("Tutto spento", "", "", 0, ["", ""], 0.0, ""),
];
/// fusioni del Mix a caso e quanto sono probabili
const FUSIONI: [(&str, f64); 6] = [("add50", 2.0), ("lighter", 1.4), ("diff50", 2.0), ("difference", 2.0), ("subtract", 1.4), ("screen", 1.8)];

/// sorgenti con un pannello Tessuto: hanno i casuali
pub fn tessuto(s: &str) -> bool { V56.iter().any(|x| x.1 == s) }
/// L = linee e forme sul nero, D = scure ma piene, F = fondi
pub fn tipo(s: &str) -> char {
    match s {
        "spectra2" | "linee" | "rette" | "tavole" | "testi" | "corde2" | "corde" | "plexus" | "wireframe" | "micelio" | "processi" | "dati" | "spectra" | "bars" | "particles" | "grid" | "text" => 'L',
        "cristalli" | "griglie" | "fluido" | "blob" | "tunnel" | "black" => 'D',
        _ => 'F',
    }
}
fn tipo_cella(c: &Cella) -> char { c.kd.unwrap_or_else(|| tipo(&c.src)) }
/// genere della sorgente, per il colore della cella: v file, c dal vivo, g generatore
pub fn specie(s: &str) -> char {
    if s.starts_with("cam:") || s.starts_with("ndi:") || s == "webcam" { 'c' } else if s.starts_with("m:") || s.contains(['/', '\\']) { 'v' } else { 'g' }
}

/// una composizione in onda del Mix: layer accesi, fusioni e colonne
#[derive(Clone, Debug, Default, PartialEq)]
struct Quadro { set: Vec<usize>, bl: BTreeMap<usize, String>, cl: BTreeMap<usize, usize>, ts: BTreeMap<usize, (String, Value)>,
    /// composizione salvata: quale, quanto si vede ogni layer, il suo caleidoscopio
    cp: Option<String>, g: BTreeMap<usize, f64>, kal: Option<[f64; 4]> }

/// `par` = l'aspetto con cui entra (se no quello della cella)
#[derive(Clone, Debug)]
struct Attesa { col: usize, dis: f64, dal_battito: Option<i64>, par: Option<(String, Value)> }

pub struct Vj {
    // ---- nel set ----
    pub on: bool,
    pub cols: usize,
    pub celle: BTreeMap<(usize, usize), Cella>,
    /// colonna in onda di ogni layer
    pub live: BTreeMap<usize, usize>,
    pub sel: Option<(usize, usize)>,
    pub lpg: usize,
    pub cpg: usize,
    pub bpm: f64,
    pub dal_kick: bool,
    lo: f64,
    /// i lanci partono sul prossimo multiplo di tanti battiti (0 = subito)
    pub q: u32,
    pub fondo1: bool,
    pub auto: BTreeMap<usize, Auto>,
    pub int_on: bool,
    pub int: f64,
    /// quanti layer si vedono al massimo (0 = tutti)
    pub maxv: usize,
    pub rot_on: bool,
    pub rot_ev: String,
    pub rot_m: String,
    pub fondo_fisso: bool,
    pub mx_on: bool,
    pub mx_ev: String,
    pub mx_w: String,
    pub mx_colonne: bool,
    mx_base: BTreeMap<usize, String>,
    pub xfd: String,
    pub gen_k: String,
    pub fermo: bool,
    pub gl_m: String,
    pub gl_max: f64,
    pub ecol: bool,
    /// palette nei casuali (PAL_MODI); con "tut" quale (vuoto = a caso) e ogni quanto cambia ("" a mano, "mix", o EVS)
    pub pal_m: String,
    pub pal_k: String,
    pub pal_ev: String,
    pal_t: f64,
    pub compo: Vec<Compo>,
    /// preset per Tessuto
    pub pre: BTreeMap<String, Vec<Preset>>,
    /// da dove pescano gli automatismi (USI)
    pub uso: String,
    altro: Map<String, Value>,
    // ---- dal vivo ----
    pub ch: Vec<Canale>,
    toccato: HashMap<usize, f64>,
    /// aspetto dei Tessuti in onda, per tornare al mix di prima (lo tiene aggiornato chi usa la griglia)
    pub aspetti: BTreeMap<usize, Value>,
    /// layer "tenuti": gli automatismi non cambiano clip ne' fantasia fino a quest'ora (ms)
    pub tieni: HashMap<usize, f64>,
    /// lanci in attesa del battito: layer -> (colonna, quando)
    pub coda: BTreeMap<usize, (usize, f64)>,
    t0: f64,
    taps: Vec<f64>,
    colpi: Vec<f64>,
    cand: Vec<f64>,
    sfasati: u32,
    ultimo_b: i64,
    lt: f64,
    en_s: f64,
    en_l: f64,
    pub energia: usize,
    en_c: usize,
    en_t: f64,
    col_en: Option<usize>,
    ap_t: HashMap<usize, f64>,
    prima: HashMap<usize, usize>,
    pres: HashMap<usize, f64>,
    pres_t: HashMap<usize, f64>,
    rot: Option<HashSet<usize>>,
    rot_i: usize,
    rot_t: f64,
    rot_v: HashMap<usize, f64>,
    mx: Option<HashSet<usize>>,
    mx_h: Vec<Quadro>,
    mx_i: usize,
    mx_t: f64,
    mx_v: HashMap<usize, f64>,
    /// fusione che aspetta che il layer sia sceso
    mx_sw: BTreeMap<usize, String>,
    /// clip che aspetta il suo momento (battito, o il layer sceso)
    mx_kc: BTreeMap<usize, Attesa>,
    max_v: HashMap<usize, f64>,
    /// composizione in onda, l'ultima richiamata, quanto si vede ogni suo layer, cambio svelto (a mano)
    pub cp: Option<String>,
    pub compo_ult: Option<String>,
    mx_g: BTreeMap<usize, f64>,
    mx_veloce: bool,
    pre_ult: HashMap<String, String>,
    /// caleidoscopio: adesso, com'era prima delle composizioni, quello della composizione, in viaggio (da, a, inizio)
    kal: [f64; 4],
    kal0: Option<[f64; 4]>,
    kal_c: Option<[f64; 4]>,
    kal_r: Option<(f64, f64, f64)>,
    gl_t: f64,
    gl_off: f64,
    gl_v: f64,
    vis: Vec<f64>,
    /// il motore non ce la fa: al piu' tanti layer insieme (0 = quanti ne chiede l'utente)
    pub tetto: usize,
    /// da quando il motore e' lento, da quando e' fluido
    lento: Option<f64>,
    liscio: Option<f64>,
    seme: u64,
    fuori: Vec<Atto>,
}

fn txt(v: &Value, k: &str, d: &str) -> String { v[k].as_str().unwrap_or(d).to_string() }
fn si(v: &Value, k: &str, d: bool) -> bool { v[k].as_bool().unwrap_or(d) }
fn scelta(v: String, l: &[(&str, &str)], d: &str) -> String { if l.iter().any(|x| x.0 == v) { v } else { d.into() } }
fn passo(v: f64, a: f64, k: f64) -> f64 { let n = v + (a - v) * k; if (a - n).abs() < 0.004 { a } else { n } }

impl Default for Vj { fn default() -> Self { Self::da(&Value::Null) } }

impl Vj {
    // ---------- set ----------
    /// da `vj` del set: i nomi dei Tessuti della v56 diventano i nostri
    pub fn da(v: &Value) -> Self {
        let mut celle = BTreeMap::new();
        for (k, q) in v["cells"].as_object().into_iter().flatten() {
            let Some((l, c)) = k.split_once(':').and_then(|(l, c)| Some((l.parse::<usize>().ok()?, c.parse::<usize>().ok()?))) else { continue };
            let Some(s) = q["src"].as_str().filter(|s| !vuota(s)) else { continue };
            let par = match &q["tes"] { Value::String(t) => serde_json::from_str(t).unwrap_or(Value::Null), x @ Value::Object(_) => x.clone(), _ => q["spx"].clone() };
            let src = V56.iter().find(|x| x.0 == s).map(|x| x.1).unwrap_or(s).to_string();
            let mut altro = q.as_object().cloned().unwrap_or_default();
            for k in ["src", "name", "tes", "spx", "off", "e", "kd"] { altro.remove(k); }
            celle.insert((l, c), Cella {
                src, name: txt(q, "name", ""), par: if par.is_object() { par } else { Value::Null },
                off: q["off"].as_i64().is_some_and(|x| x != 0) || si(q, "off", false),
                e: q["e"].as_u64().map(|x| (x as usize).min(2)), kd: q["kd"].as_str().and_then(|s| s.chars().next()).filter(|c| "LDF".contains(*c)), altro,
            });
        }
        let cols = celle.keys().map(|k| k.1 + 1).max().unwrap_or(0).max(v["cols"].as_u64().unwrap_or(8).clamp(1, 64) as usize);
        let num = |k: &str, d: f64, a: f64, b: f64| v[k].as_f64().unwrap_or(d).clamp(a, b);
        let live = v["live"].as_object().into_iter().flatten().filter_map(|(l, c)| Some((l.parse().ok()?, c.as_u64()? as usize))).filter(|k| celle.contains_key(k)).collect();
        let auto = v["ap"].as_object().into_iter().flatten().filter_map(|(l, a)| {
            let l = l.parse().ok()?;
            let b = Auto::base(l);
            Some((l, Auto { on: si(a, "on", false), ev: scelta(txt(a, "ev", ""), &EVS, &b.ev), m: scelta(txt(a, "m", ""), &MODI, "auto"), p: a["p"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0), pr: scelta(txt(a, "pr", ""), &PRESENZE, "sempre") }))
        }).collect();
        let (r, m, g, pal) = (&v["rot"], &v["mx"], &v["gl"], &v["pal"]);
        let sel = v["sel"].as_str().and_then(|k| k.split_once(':')).and_then(|(l, c)| Some((l.parse().ok()?, c.parse().ok()?)));
        let mut altro = v.as_object().cloned().unwrap_or_default();
        for k in ["on", "cols", "cells", "live", "sel", "lpg", "cpg", "bpm", "bauto", "lo", "q", "f1", "ap", "inton", "int", "maxv", "rot", "mx", "xfd", "gen", "hold", "gl", "ecol", "ready", "comps", "cpres", "use", "pal"] { altro.remove(k); }
        Self {
            on: si(v, "on", false), cols, celle, live, sel, lpg: v["lpg"].as_u64().unwrap_or(0) as usize, cpg: v["cpg"].as_u64().unwrap_or(0) as usize,
            bpm: num("bpm", 120.0, 40.0, 240.0), dal_kick: si(v, "bauto", true), lo: num("lo", 85.0, 40.0, 120.0), q: v["q"].as_u64().unwrap_or(1).min(16) as u32,
            fondo1: si(v, "f1", true), auto, int_on: si(v, "inton", false), int: num("int", 1.0, 0.0, 1.0), maxv: v["maxv"].as_u64().unwrap_or(0).min(10) as usize,
            rot_on: si(r, "on", false), rot_ev: scelta(txt(r, "ev", ""), &EVS, "b16"), rot_m: scelta(txt(r, "m", ""), &ROTAZIONI[1..], "giro"), fondo_fisso: si(r, "k1", true),
            mx_on: si(m, "on", false), mx_ev: scelta(txt(m, "ev", ""), &EVS, "b32"), mx_w: scelta(txt(m, "w", ""), &MIX_COSA, "cb"), mx_colonne: si(m, "k", true),
            mx_base: m["base"].as_object().into_iter().flatten().filter_map(|(l, b)| Some((l.parse().ok()?, b.as_str()?.to_string()))).collect(),
            xfd: scelta(v["xfd"].as_f64().map(|x| x.to_string()).unwrap_or_else(|| txt(v, "xfd", "")), &DISSOLVENZE, ""),
            gen_k: v["gen"].as_str().filter(|g| GENERI.iter().any(|x| x.k == *g)).unwrap_or("").into(), fermo: si(v, "hold", false),
            gl_m: g["m"].as_str().filter(|m| GLITCH.iter().any(|x| x.0 == *m)).unwrap_or("").into(), gl_max: g["max"].as_f64().unwrap_or(0.6).clamp(0.05, 1.0), ecol: si(v, "ecol", false),
            pal_m: scelta(txt(pal, "m", ""), &PAL_MODI, "mix"), pal_k: pal["k"].as_str().filter(|k| PAL_LIB.iter().any(|x| x.0 == *k)).unwrap_or("").into(),
            pal_ev: match pal["ev"].as_str() { Some("") => String::new(), Some("mix") => "mix".into(), x => scelta(x.unwrap_or("").into(), &EVS, "b64") }, pal_t: 0.0,
            compo: salvati::leggi_compo(&v["comps"]), pre: salvati::leggi_preset(&v["cpres"]), uso: scelta(txt(v, "use", ""), &USI, ""), altro,
            ch: Vec::new(), toccato: HashMap::new(), aspetti: BTreeMap::new(), tieni: HashMap::new(), coda: BTreeMap::new(), t0: 0.0, taps: Vec::new(), colpi: Vec::new(), cand: Vec::new(), sfasati: 0, ultimo_b: -1, lt: 0.0,
            en_s: 0.0, en_l: 0.0, energia: 1, en_c: 1, en_t: 0.0, col_en: None, ap_t: HashMap::new(), prima: HashMap::new(), pres: HashMap::new(), pres_t: HashMap::new(), rot: None, rot_i: 0, rot_t: 0.0, rot_v: HashMap::new(),
            mx: None, mx_h: Vec::new(), mx_i: 0, mx_t: 0.0, mx_v: HashMap::new(), mx_sw: BTreeMap::new(), mx_kc: BTreeMap::new(), max_v: HashMap::new(),
            cp: None, compo_ult: None, mx_g: BTreeMap::new(), mx_veloce: false, pre_ult: HashMap::new(), kal: [0.0, 6.0, 0.03, 1.0], kal0: None, kal_c: None, kal_r: None, gl_t: 0.0, gl_off: 0.0, gl_v: 0.0, vis: Vec::new(), tetto: 0, lento: None, liscio: None,
            seme: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1, fuori: Vec::new(),
        }
    }
    /// per il set, coi nomi della Regia web v56: si apre anche li'
    pub fn json(&self) -> Value {
        let mut o = self.altro.clone();
        let celle: Map<String, Value> = self.celle.iter().map(|((l, c), q)| {
            let web = V56.iter().find(|x| x.1 == q.src).map(|x| x.0);
            let mut m = q.altro.clone();
            m.insert("src".into(), json!(web.unwrap_or(&q.src)));
            m.insert("name".into(), json!(q.name));
            if q.par.is_object() { if web.is_some() { m.insert("tes".into(), json!(q.par.to_string())); } else { m.insert("spx".into(), q.par.clone()); } }
            if q.off { m.insert("off".into(), json!(1)); }
            if let Some(e) = q.e { m.insert("e".into(), json!(e)); }
            if let Some(k) = q.kd { m.insert("kd".into(), json!(k.to_string())); }
            (format!("{l}:{c}"), Value::Object(m))
        }).collect();
        let ap: Map<String, Value> = self.auto.iter().map(|(l, a)| (l.to_string(), json!({ "on": a.on, "ev": a.ev, "m": a.m, "p": a.p, "pr": a.pr }))).collect();
        let live: Map<String, Value> = self.live.iter().map(|(l, c)| (l.to_string(), json!(c))).collect();
        let base: Map<String, Value> = self.mx_base.iter().map(|(l, b)| (l.to_string(), json!(b))).collect();
        let mut mx = json!({ "on": self.mx_on, "ev": self.mx_ev, "w": self.mx_w, "k": self.mx_colonne });
        if !base.is_empty() { mx["base"] = Value::Object(base); }
        let nostro = json!({
            "on": self.on, "ready": self.on, "cols": self.cols, "cells": celle, "live": live, "sel": self.sel.map(|(l, c)| format!("{l}:{c}")), "lpg": self.lpg, "cpg": self.cpg,
            "bpm": self.bpm, "bauto": self.dal_kick, "lo": self.lo, "q": self.q, "f1": self.fondo1, "ap": ap, "inton": self.int_on, "int": self.int, "maxv": self.maxv,
            "rot": { "on": self.rot_on, "ev": self.rot_ev, "m": self.rot_m, "k1": self.fondo_fisso }, "mx": mx, "xfd": self.xfd,
            "gen": if self.gen_k.is_empty() { Value::Null } else { json!(self.gen_k) }, "hold": self.fermo, "gl": { "m": self.gl_m, "max": self.gl_max }, "ecol": self.ecol,
            "comps": salvati::scrivi_compo(&self.compo), "cpres": salvati::scrivi_preset(&self.pre), "use": self.uso, "pal": { "m": self.pal_m, "k": self.pal_k, "ev": self.pal_ev },
        });
        o.extend(nostro.as_object().unwrap().clone());
        // migrazioni della pagina gia' fatte
        o.insert("k1m".into(), json!(1));
        o.insert("sp1".into(), json!(1));
        Value::Object(o)
    }

    // ---------- caso ----------
    fn r(&mut self) -> f64 { // xorshift64*
        self.seme ^= self.seme >> 12;
        self.seme ^= self.seme << 25;
        self.seme ^= self.seme >> 27;
        (self.seme.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn dado(&mut self, n: usize) -> usize { ((self.r() * n as f64) as usize).min(n.saturating_sub(1)) }
    fn uno(&mut self, v: &[usize]) -> usize { v[self.dado(v.len())] }
    /// indice a caso, coi pesi
    fn pesato(&mut self, w: &[f64]) -> usize {
        let mut q = self.r() * w.iter().sum::<f64>();
        for (i, x) in w.iter().enumerate() { q -= x; if q <= 0.0 { return i; } }
        w.len() - 1
    }
    #[cfg(test)]
    fn semina(&mut self, s: u64) { self.seme = s | 1; }

    // ---------- celle ----------
    pub fn cella(&self, l: usize, c: usize) -> Option<&Cella> { self.celle.get(&(l, c)) }
    fn colonne(&self, l: usize) -> Vec<usize> { self.celle.range((l, 0)..(l + 1, 0)).map(|x| x.0 .1).collect() }
    /// clip che gli automatismi possono scegliere
    fn libere(&self, l: usize) -> Vec<usize> {
        let no = self.solo_altrove(l);
        self.colonne(l).into_iter().filter(|c| { let q = &self.celle[&(l, *c)]; !q.off && !(no.is_some() && da_solo(&q.src)) }).collect()
    }
    /// un altro layer che ha gia' il Tessuto da tenere solo (o lo sta per caricare)
    fn solo_altrove(&self, l: usize) -> Option<usize> {
        (0..self.ch.len()).find(|k| *k != l && {
            let viene = self.coda.get(k).map(|q| q.0).or(self.mx_kc.get(k).map(|q| q.col)).and_then(|c| self.celle.get(&(*k, c)));
            da_solo(&self.ch[*k].src) || viene.is_some_and(|q| da_solo(&q.src))
        })
    }
    fn in_onda(&self, l: usize) -> Option<&Cella> { self.live.get(&l).and_then(|c| self.celle.get(&(l, *c))) }
    fn in_onda_esclusa(&self, l: usize) -> bool { self.in_onda(l).is_some_and(|q| q.off) }
    fn ha(&self, l: usize) -> bool { self.ch.get(l).is_some_and(|c| c.pieno()) }
    fn usato(&self, l: usize) -> bool { self.ha(l) || !self.colonne(l).is_empty() }
    fn tenuto(&self, l: usize) -> bool { self.tieni.get(&l).is_some_and(|t| *t > self.lt) }
    /// sopra il fondo gli automatismi restano sulle clip a linee, poi sulle scure; i fondi solo se non c'e' altro
    fn migliori(&self, l: usize, v: Vec<usize>) -> Vec<usize> {
        if l == 0 || !self.fondo1 { return v; }
        for k in ['L', 'D'] {
            let x: Vec<usize> = v.iter().copied().filter(|c| tipo_cella(&self.celle[&(l, *c)]) == k).collect();
            if !x.is_empty() { return x; }
        }
        v
    }
    fn tipo_layer(&self, l: usize) -> char {
        let mut k: Vec<char> = if l == 0 || self.tenuto(l) { vec![] } else { self.libere(l).iter().map(|c| tipo_cella(&self.celle[&(l, *c)])).collect() };
        k.push(self.in_onda(l).map(tipo_cella).unwrap_or_else(|| tipo(self.ch.get(l).map(|c| c.src.as_str()).unwrap_or(""))));
        if k.contains(&'L') { 'L' } else if k.contains(&'D') { 'D' } else { 'F' }
    }
    /// mette una sorgente in una cella ("" = la svuota)
    pub fn metti(&mut self, l: usize, c: usize, src: &str, nome: &str) {
        if vuota(src) { self.togli(l, c); return; }
        let q = self.celle.entry((l, c)).or_default();
        if q.src != src { *q = Cella { src: src.into(), name: nome.into(), e: q.e, ..Default::default() }; }
        self.cols = self.cols.max(c + 1);
    }
    pub fn togli(&mut self, l: usize, c: usize) {
        self.celle.remove(&(l, c));
        if self.live.get(&l) == Some(&c) { self.live.remove(&l); }
        if self.coda.get(&l).is_some_and(|q| q.0 == c) { self.coda.remove(&l); }
        if self.mx_kc.get(&l).is_some_and(|q| q.col == c) { self.mx_kc.remove(&l); }
    }
    /// trascina una cella su un'altra (o la copia)
    pub fn sposta(&mut self, da: (usize, usize), a: (usize, usize), copia: bool) {
        if da == a { return; }
        let Some(q) = self.celle.get(&da).cloned() else { return };
        if !copia { self.togli(da.0, da.1); }
        self.togli(a.0, a.1);
        self.celle.insert(a, q);
        self.cols = self.cols.max(a.1 + 1);
        self.sel = Some(a);
    }
    /// esclude la clip dagli automatismi, o la rimette nel giro
    pub fn escludi(&mut self, l: usize, c: usize) {
        let Some(q) = self.celle.get_mut(&(l, c)) else { return };
        q.off = !q.off;
        let (off, nome) = (q.off, q.name.clone());
        if off {
            if self.mx_kc.get(&l).is_some_and(|k| k.col == c) { self.mx_kc.remove(&l); }
            if self.live.get(&l) == Some(&c) && (self.auto.get(&l).is_some_and(|a| a.on) || self.mx_on) {
                let v = self.libere(l);
                if !v.is_empty() { let c = self.uno(&v); self.tieni.remove(&l); let d = self.durata(self.auto.get(&l).map(|a| a.ev.clone())).max(0.5); self.cambia(l, c, d); }
            }
        }
        self.dico(if off { format!("{nome}: esclusa, l'autopilota la salta") } else { format!("{nome}: di nuovo nel giro") });
    }
    fn dico(&mut self, s: String) { self.fuori.push(Atto::Dico(s)); }

    // ---------- lanci ----------
    /// i 10 layer: THRU, L1 normale e gli altri in Screen, fader su; quelli fuori dalla griglia si svuotano
    pub fn prepara(&mut self) {
        self.on = true;
        self.ch.resize_with(self.ch.len().max(LAYER), Default::default);
        for l in 0..self.ch.len() {
            if !self.live.contains_key(&l) && self.ha(l) { self.svuota_ora(l); }
            let blend = if l == 0 { "source-over" } else { "screen" };
            self.fuori.push(Atto::Bus { l, bus: "T" });
            self.fusione(l, blend);
            self.ch[l].fader = 1.0;
            self.fuori.push(Atto::Fader { l, v: 1.0 });
        }
    }
    fn fusione(&mut self, l: usize, b: &str) {
        if self.ch[l].blend != b { self.ch[l].blend = b.into(); }
        self.fuori.push(Atto::Fusione { l, blend: b.into() });
    }
    /// lancio a mano: con la quantizzazione aspetta il battito
    pub fn lancia(&mut self, l: usize, c: usize, now: f64) {
        let Some(q) = self.celle.get(&(l, c)) else { return };
        // chi ce l'ha adesso lo sta per lasciare (colonna lanciata intera): allora si puo'
        if da_solo(&q.src) && let Some(k) = (0..self.ch.len()).find(|k| *k != l && da_solo(self.coda.get(k).and_then(|q| self.celle.get(&(*k, q.0))).map_or(&self.ch[*k].src, |q| &q.src))) {
            self.dico(format!("Micelio è già su L{}: due insieme sono troppo pesanti. Prima cambia o svuota quel layer", k + 1));
            return;
        }
        self.mx_kc.remove(&l);
        if let Some(m) = &mut self.mx { m.insert(l); }
        if self.q == 0 { self.ora(l, c, 0.0, None); } else { let at = self.prossimo(self.q as f64, now); self.coda.insert(l, (c, at)); }
    }
    pub fn lancia_colonna(&mut self, c: usize, now: f64) {
        let v: Vec<usize> = (0..self.ch.len()).filter(|l| self.celle.contains_key(&(*l, c))).collect();
        if v.is_empty() { self.dico(format!("Colonna {} vuota", c + 1)); }
        // chi lascia il Micelio prima di chi lo prende
        let (dopo, prima): (Vec<usize>, Vec<usize>) = v.into_iter().partition(|l| da_solo(&self.celle[&(*l, c)].src));
        for l in prima.into_iter().chain(dopo) { self.lancia(l, c, now); }
    }
    pub fn svuota(&mut self, l: usize) { if l < self.ch.len() { self.svuota_ora(l); } }
    fn svuota_ora(&mut self, l: usize) {
        self.mx_kc.remove(&l);
        self.coda.remove(&l);
        self.live.remove(&l);
        self.toccato.insert(l, self.lt);
        self.ch[l].src.clear();
        self.fuori.push(Atto::Svuota { l });
    }
    fn ora(&mut self, l: usize, c: usize, dis: f64, par: Option<Value>) {
        let Some(q) = self.celle.get(&(l, c)) else { return };
        if l >= self.ch.len() || da_solo(&q.src) && (0..self.ch.len()).any(|k| k != l && da_solo(&self.ch[k].src)) { return; }
        let (src, par) = (q.src.clone(), par.unwrap_or_else(|| q.par.clone()));
        self.toccato.insert(l, self.lt);
        self.live.insert(l, c);
        self.ch[l].src = src.clone();
        let dis = if self.si_vede(l) { dis } else { 0.0 };
        self.fuori.push(Atto::Bus { l, bus: "T" });
        self.fuori.push(Atto::Carica { l, src, par, dis });
    }
    /// casuale a mano: sul Tessuto i suoi casuali, altrimenti un'altra cella della riga
    pub fn casuale(&mut self, l: usize, tutto: bool, now: f64) {
        if l >= self.ch.len() { return; }
        if tessuto(&self.ch[l].src) { self.fuori.push(Atto::Caso { l, tutto, dis: 0.0 }); return; }
        let sp = self.in_onda(l).map(|q| specie(&q.src));
        let v: Vec<usize> = self.libere(l).into_iter().filter(|c| Some(c) != self.live.get(&l) && (tutto || sp.is_none_or(|s| specie(&self.celle[&(l, *c)].src) == s))).collect();
        if v.is_empty() { self.dico(format!("L{}: niente da scegliere a caso", l + 1)); return; }
        let c = self.uno(&v);
        self.lancia(l, c, now);
    }
    /// i canali di adesso. Una sorgente cambiata fuori dalla griglia entra come clip in onda
    pub fn vedi(&mut self, ch: Vec<Canale>, now: f64) {
        for (l, mut c) in ch.into_iter().enumerate() {
            if l >= self.ch.len() { self.ch.push(Canale::default()); }
            // appena toccato da qui: lo stato del motore e' ancora quello di prima
            if self.toccato.get(&l).is_some_and(|t| now - t < 2000.0) { c.src = self.ch[l].src.clone(); }
            self.ch[l] = c;
            if !self.on || self.toccato.get(&l).is_some_and(|t| now - t < 2000.0) { continue; }
            let src = self.ch[l].src.clone();
            if vuota(&src) { self.live.remove(&l); continue; }
            if self.in_onda(l).is_some_and(|q| q.src == src) { continue; }
            let c = self.colonne(l).into_iter().find(|c| self.celle[&(l, *c)].src == src).or_else(|| (0..self.cols).find(|c| !self.celle.contains_key(&(l, *c))));
            if let Some(c) = c {
                if !self.celle.contains_key(&(l, c)) { let n = nome(&src); self.metti(l, c, &src, &n); }
                self.live.insert(l, c);
            }
        }
    }

    // ---------- tempo ----------
    fn battito(&self) -> f64 { 60000.0 / self.bpm }
    pub fn posizione(&self, now: f64) -> f64 { (now - self.t0) / self.battito() }
    fn prossimo(&self, n: f64, now: f64) -> f64 { self.t0 + ((self.posizione(now) / n + 1e-6).floor() + 1.0) * n * self.battito() }
    fn lungo(&self, ev: &str) -> f64 { let n = ev[1..].parse::<f64>().unwrap_or(4.0); if ev.starts_with('b') { n * self.battito() } else { n * 1000.0 } }
    /// due o piu' colpi danno il tempo, l'ultimo e' il battere
    pub fn tap(&mut self, now: f64) {
        self.taps.retain(|x| now - x < 2600.0);
        self.taps.push(now);
        if self.taps.len() >= 2 {
            let b = 60000.0 * (self.taps.len() - 1) as f64 / (now - self.taps[0]).max(1.0);
            self.bpm = (b.clamp(40.0, 240.0) * 10.0).round() / 10.0;
            self.dal_kick = false;
        }
        self.t0 = now;
        self.ultimo_b = -1;
    }
    pub fn metti_bpm(&mut self, b: f64, now: f64) {
        let p = self.posizione(now);
        self.bpm = (b.clamp(40.0, 240.0) * 10.0).round() / 10.0;
        self.t0 = now - p * self.battito();
        self.dal_kick = false;
    }
    /// questo e' il primo battito della battuta
    pub fn battere(&mut self, now: f64) { self.t0 = now; self.ultimo_b = -1; }
    /// un kick: gli intervalli fra i colpi, ripiegati in un'ottava, danno il tempo; la fase si aggancia ai colpi
    pub fn kick(&mut self, t: f64) {
        self.colpi.retain(|x| t - x < 12000.0);
        self.colpi.push(t);
        if !self.dal_kick { return; }
        if self.colpi.len() >= 6 {
            let lo = self.lo.round();
            let nh = lo as usize + 5;
            let mut h = vec![0f64; nh];
            for i in 0..self.colpi.len() {
                for j in i + 1..self.colpi.len() {
                    let d = self.colpi[j] - self.colpi[i];
                    if d > 2600.0 { break; }
                    let mut b: f64 = 60000.0 / d.max(1.0);
                    if b > 1000.0 { continue; }
                    while b < lo { b *= 2.0; }
                    while b >= lo * 2.0 { b /= 2.0; }
                    let (k, f) = ((b - lo) as usize, (b - lo) % 1.0);
                    let w = 1.0 / (j - i) as f64;
                    if k < nh { h[k] += (1.0 - f) * w; }
                    if k + 1 < nh { h[k + 1] += f * w; }
                }
            }
            let (mut best, mut bw) = (0, 0.0);
            for i in 0..nh {
                let w = h[i] + 0.5 * (if i > 0 { h[i - 1] } else { 0.0 } + h.get(i + 1).copied().unwrap_or(0.0));
                if w > bw { (best, bw) = (i, w); }
            }
            if bw > 1.5 {
                let c = lo + best as f64;
                self.cand.push(c);
                if self.cand.len() > 4 { self.cand.remove(0); }
                let p = self.posizione(t);
                let vecchio = self.bpm;
                if (c - self.bpm).abs() < 4.0 { self.bpm = ((self.bpm + (c - self.bpm) * 0.25) * 10.0).round() / 10.0; }
                else if self.cand.len() >= 3 && self.cand.iter().all(|x| (x - c).abs() < 3.0) { self.bpm = c; self.cand.clear(); }
                if self.bpm != vecchio { self.t0 = t - p * self.battito(); }
            }
        }
        let p = self.posizione(t);
        let e = p - p.round();
        // i colpi fuori dal battito non contano, ma se sono sei di fila e' il battito a essere fuori (nella
        // pagina resterebbe sfasato)
        if e.abs() < 0.3 { self.t0 += e * self.battito() * 0.18; self.sfasati = 0; } else {
            self.sfasati += 1;
            if self.sfasati >= 6 { self.t0 += e * self.battito(); self.sfasati = 0; }
        }
    }
    /// livello recente contro la media lunga (pausa, media, alta), con un po' di isteresi
    fn senti(&mut self, lv: f64, now: f64, dt: f64) {
        // gli stessi passi della pagina, che gira a 60 al secondo
        let k = |x: f64| 1.0 - (1.0 - x).powf(dt * 60.0);
        self.en_s += (lv - self.en_s) * k(0.05);
        self.en_l += (lv - self.en_l) * k(0.0035);
        let r = self.en_s / (self.en_l + 0.03);
        let c = if self.en_s < 0.04 || r < 0.72 { 0 } else if r > 1.12 && self.en_s > 0.18 { 2 } else { 1 };
        if c != self.en_c { self.en_c = c; self.en_t = now; }
        if c != self.energia && now - self.en_t > 1500.0 { self.energia = c; }
    }
    pub fn livello(&self) -> f64 { self.en_s.clamp(0.0, 1.0) }

    // ---------- autopilota ----------
    pub fn auto_di(&self, l: usize) -> Auto { self.auto.get(&l).cloned().unwrap_or_else(|| Auto::base(l)) }
    pub fn metti_auto(&mut self, l: usize, a: Auto) { self.auto.insert(l, a); self.ap_t.remove(&l); }
    /// secondi della dissolvenza fra clip
    fn durata(&self, ev: Option<String>) -> f64 {
        if let Ok(x) = self.xfd.parse::<f64>() { return x; }
        (ev.map(|e| self.lungo(&e)).unwrap_or(4000.0) * 0.25 / 1000.0).clamp(0.3, 4.0)
    }
    fn si_vede(&self, l: usize) -> bool { self.ch[l].fader * self.vis.get(l).copied().unwrap_or(1.0) > 0.02 }
    /// cambio di clip deciso da un automatismo. Netto: sul battito dopo
    fn cambia(&mut self, l: usize, c: usize, dis: f64) {
        if self.live.get(&l) == Some(&c) || self.tenuto(l) || self.mx_kc.contains_key(&l) || self.celle.get(&(l, c)).is_none_or(|q| q.off) { return; }
        self.mx_kc.insert(l, Attesa { col: c, dis, dal_battito: None, par: None });
    }
    fn passo_auto(&mut self, l: usize) {
        let a = self.auto_di(l);
        // presenza: il layer si accende e si spegne da solo
        if a.pr == "alterna" || a.pr == "caso" {
            let cur = self.pres_t.get(&l).copied().unwrap_or(1.0);
            let mut t = if a.pr == "alterna" { 1.0 - cur } else if self.r() < 0.5 { 0.0 } else { 1.0 };
            if t == 0.0 && !(0..self.ch.len()).any(|k| k != l && self.ha(k) && self.pres_t.get(&k).copied().unwrap_or(1.0) > 0.0) { t = 1.0; }
            self.pres_t.insert(l, t);
        }
        if self.tenuto(l) || self.in_onda_esclusa(l) || self.in_compo(l) || self.r() > a.p || a.m == "none" { return; }
        let tes = tessuto(&self.ch[l].src);
        let mut m = a.m.as_str();
        if m == "auto" {
            m = if tes && self.live.contains_key(&l) && (self.libere(l).len() < 2 || self.r() < 0.5) { "f" } else if self.colonne(l).iter().any(|c| self.celle[&(l, *c)].e.is_some()) { "en" } else { "rand" };
        }
        if m == "ft" { m = if self.r() < 0.65 { "f" } else { "t" }; }
        let dis = self.durata(Some(a.ev.clone()));
        if m == "f" || m == "t" {
            if self.mx_kc.contains_key(&l) { return; }
            if tes {
                let dis = if self.si_vede(l) { dis.min(2.0) } else { 0.0 };
                let (tutto, src) = (m == "t", self.ch[l].src.clone());
                match self.pre_pesca(&src) {
                    None => self.fuori.push(Atto::Caso { l, tutto, dis }),
                    Some(Some(par)) => self.fuori.push(Atto::Aspetto { l, par, dis }),
                    Some(None) => {}
                }
                return;
            }
            m = "rand";
        }
        let tutte = self.migliori(l, self.libere(l));
        let cur = self.live.get(&l).copied();
        let v: Vec<usize> = tutte.iter().copied().filter(|c| Some(*c) != cur).collect();
        if v.is_empty() { return; }
        let c = if m == "seq" {
            let i = cur.and_then(|c| tutte.iter().position(|x| *x == c)).map(|i| i + 1).unwrap_or(0);
            tutte[i % tutte.len()]
        } else {
            let mut p = v.clone();
            if m == "en" {
                let ok = |c: usize| self.celle[&(l, c)].e.is_none_or(|e| e == self.energia);
                let e: Vec<usize> = v.iter().copied().filter(|c| ok(*c)).collect();
                if !e.is_empty() { p = e; } else if cur.is_some_and(|c| self.celle.contains_key(&(l, c)) && ok(c)) { return; }
            }
            // non quella di prima, se si puo'
            let n: Vec<usize> = p.iter().copied().filter(|c| self.prima.get(&l) != Some(c)).collect();
            if !n.is_empty() { p = n; }
            self.uno(&p)
        };
        if let Some(c) = cur { self.prima.insert(l, c); }
        self.cambia(l, c, dis);
    }
    fn tocca(&self, ev: &str, b: i64, t: f64, now: f64) -> bool {
        let n = ev[1..].parse::<i64>().unwrap_or(4).max(1);
        if ev.starts_with('b') { b.rem_euclid(n) == 0 } else { now - t >= n as f64 * 1000.0 - self.battito() / 2.0 }
    }
    fn su_battito(&mut self, b: i64, now: f64) {
        if !self.on || self.fermo { return; }
        // glitch sugli ultimi battiti prima del cambio di frase
        if let Some(g) = GLITCH.iter().find(|g| g.0 == self.gl_m && g.2 > 0) {
            if b.rem_euclid(g.2) == g.2 - g.3 && self.r() < g.4 { self.gl_t = self.gl_max * (0.7 + 0.3 * self.r()); self.gl_off = now + g.3 as f64 * self.battito(); }
        }
        for l in 0..self.ch.len() {
            let Some(a) = self.auto.get(&l).filter(|a| a.on) else { continue };
            if !self.live.contains_key(&l) && self.colonne(l).is_empty() { continue; }
            let ev = a.ev.clone();
            let t = *self.ap_t.entry(l).or_insert(now);
            if self.tocca(&ev, b, t, now) { self.ap_t.insert(l, now); self.passo_auto(l); }
        }
        if self.rot_on && self.mx.is_none() && (self.rot.is_none() || self.tocca(&self.rot_ev.clone(), b, self.rot_t, now)) { self.ruota(now); }
        if self.mx_on && (self.mx.is_none() || self.tocca(&self.mx_ev.clone(), b, self.mx_t, now)) { self.mix_nuovo(true, now); }
        // la palette comune
        if self.pal_m == "tut" && self.pal_k.is_empty() && self.pal_ev.len() > 1 && self.pal_ev != "mix" {
            if self.pal_t == 0.0 { self.pal_t = now; }
            if self.tocca(&self.pal_ev.clone(), b, self.pal_t, now) { self.pal_t = now; self.fuori.push(Atto::Palette { auto: true }); }
        }
        // colonna dall'energia: ogni 8 battute, se e' cambiata
        if self.ecol && b.rem_euclid(32) == 0 && self.col_en != Some(self.energia) {
            let v: Vec<usize> = (0..self.cols).filter(|c| self.energia_colonna(*c) == Some(self.energia)).collect();
            if !v.is_empty() {
                self.col_en = Some(self.energia);
                let c = self.uno(&v);
                let d = self.durata(Some("b16".into()));
                for l in 0..self.ch.len() { if self.celle.contains_key(&(l, c)) { self.cambia(l, c, d); } }
            }
        }
    }
    fn energia_colonna(&self, c: usize) -> Option<usize> {
        let mut n = [0; 3];
        for l in 0..self.ch.len() { if let Some(e) = self.cella(l, c).and_then(|q| q.e) { n[e] += 1; } }
        let m = *n.iter().max().unwrap();
        (m > 0).then(|| n.iter().position(|x| *x == m).unwrap())
    }

    // ---------- rotazione ----------
    fn ruota(&mut self, now: f64) {
        self.rot_t = now;
        let mut c: Vec<usize> = (0..self.ch.len()).filter(|l| self.ha(*l)).collect();
        let fix = if self.fondo_fisso && !c.is_empty() { Some(c.remove(0)) } else { None };
        let f = fix.is_some() as usize;
        let mut n = if self.maxv > 0 { self.maxv } else { (c.len() + f).div_ceil(2) }.min(self.massimo()).saturating_sub(f).max(1);
        if self.fondo1 {
            if fix == Some(0) { n = 1; }
            let x: Vec<usize> = c.iter().copied().filter(|l| self.tipo_layer(*l) == 'L').collect();
            if x.len() > n { c = x; }
        }
        let mut set: Vec<usize> = if c.len() <= n { c } else if self.rot_m == "caso" {
            let old = self.rot.clone().unwrap_or_default();
            let mut s = Vec::new();
            for _ in 0..6 { s = self.pesca(&c, n, false); if s.iter().any(|l| !old.contains(l)) { break; } }
            s
        } else {
            self.rot_i = (self.rot_i + 1) % c.len();
            (0..n).map(|k| c[(self.rot_i + k) % c.len()]).collect()
        };
        set.extend(fix);
        self.rot = Some(set.into_iter().collect());
    }
    /// n layer a caso; `linee` = le linee molto piu' probabili
    fn pesca(&mut self, da: &[usize], n: usize, linee: bool) -> Vec<usize> {
        let (mut l, mut o) = (da.to_vec(), Vec::new());
        while o.len() < n && !l.is_empty() {
            let w: Vec<f64> = l.iter().map(|x| if !linee { 1.0 } else { match self.tipo_layer(*x) { 'L' => 1.0, 'D' => 0.3, _ => 0.04 } }).collect();
            let i = self.pesato(&w);
            o.push(l.remove(i));
        }
        o
    }

    // ---------- Mix ----------
    fn fusioni(&self) -> BTreeMap<usize, String> {
        (0..self.ch.len()).filter(|l| self.ha(*l)).map(|l| (l, self.mx_sw.get(&l).unwrap_or(&self.ch[l].blend).clone())).collect()
    }
    fn foto(&self, set: Vec<usize>, bl: BTreeMap<usize, String>) -> Quadro {
        let cl = (0..self.ch.len()).filter(|l| self.ha(*l)).filter_map(|l| self.mx_kc.get(&l).map(|k| k.col).or(self.live.get(&l).copied()).map(|c| (l, c))).collect();
        let ts = set.iter().filter_map(|l| self.aspetti.get(l).map(|a| (*l, (self.ch[*l].src.clone(), a.clone())))).collect();
        Quadro { set, bl, cl, ts, cp: self.cp.clone(), g: if self.cp.is_some() { self.mx_g.clone() } else { BTreeMap::new() }, kal: self.kal_c }
    }
    fn accesi(&self) -> Vec<usize> { let mut v: Vec<usize> = self.mx.iter().flatten().copied().collect(); v.sort(); v }
    fn per_il_mix(&self) -> Vec<usize> { (0..self.ch.len()).filter(|l| self.ha(*l) && self.ch[*l].fader > 0.0005 && !self.in_onda_esclusa(*l)).collect() }
    /// entra nel mix ricordando com'erano le fusioni, o aggiorna la foto di quello in onda
    fn mix_inizio(&mut self) {
        let bl = self.fusioni();
        if self.mx.is_none() {
            if self.mx_base.is_empty() { self.mx_base = bl.clone(); }
            let c = self.per_il_mix();
            self.mx = Some(c.iter().copied().collect());
            self.mx_h = vec![self.foto(c, bl)];
            self.mx_i = 0;
        } else { self.mx_h[self.mx_i] = self.foto(self.accesi(), bl); }
    }
    fn mix_mette(&mut self, m: Quadro, aspetti: bool, now: f64) {
        self.mx_h.truncate(self.mx_i + 1);
        self.mx_h.push(m);
        if self.mx_h.len() > 60 { self.mx_h.remove(0); }
        self.mx_i = self.mx_h.len() - 1;
        self.mix_applica(aspetti, now);
    }
    /// nuovo mix a caso: quali layer si vedono, con che fusione, quali clip
    pub fn mix_nuovo(&mut self, auto: bool, now: f64) {
        let c = self.per_il_mix();
        if c.is_empty() { if !auto { self.dico("Mix: nessun layer con un contenuto".into()); } return; }
        if auto && !self.uso.is_empty() && self.compo_auto(now) { return; }
        let bl0 = self.fusioni();
        self.mix_inizio();
        let gn = GENERI.iter().find(|g| g.k == self.gen_k);
        let old = self.accesi();
        let (mut set, mut bl) = (old.clone(), bl0.clone());
        let f1 = self.fondo1;
        let l1 = f1 && c[0] == 0;
        let mut fix = self.fondo_fisso.then_some(c[0]);
        // fondo + 1: sopra il fondo un solo canale, meglio se a linee. Nei generi ogni tanto il fondo riposa
        if l1 && gn.is_some() && self.mx_w != "b" {
            let p = if old.contains(&0) { 0.55 } else { 0.8 };
            fix = (c.len() < 2 || self.r() < p).then_some(0);
        }
        let p: Vec<usize> = c.iter().copied().filter(|l| match fix { Some(f) => *l != f, None => !(l1 && gn.is_some() && *l == 0) }).collect();
        if self.mx_w != "b" {
            let chiesti = if self.maxv > 0 { self.maxv } else { 2 + self.dado(3) }.min(self.massimo());
            let mut n = chiesti.clamp(1, c.len()) - fix.is_some() as usize;
            if l1 && fix == Some(0) { n = n.min(1); } else if f1 { n = n.min(p.iter().filter(|l| self.tipo_layer(**l) == 'L').count().max(1)); }
            for _ in 0..8 {
                set = self.pesca(&p, n, f1);
                if l1 && fix != Some(0) && set.contains(&0) && set.len() > 2 { set = [0].into_iter().chain(set.iter().copied().filter(|l| *l > 0).take(1)).collect(); }
                set.extend(fix);
                set.sort();
                if set != old { break; }
            }
        }
        if set.is_empty() { set = vec![c[0]]; }
        if self.mx_w != "c" {
            for (n, l) in set.iter().enumerate() {
                if n == 0 { bl.insert(*l, "source-over".into()); continue; }
                let mut v: Vec<(&str, f64)> = Vec::new();
                for b in FUSIONI {
                    if gn.is_some_and(|g| !g.bl.is_empty() && !g.bl.contains(&b.0)) || b.0 == "subtract" && self.tipo_layer(set[0]) != 'F' { continue; }
                    if bl0.get(l).map(|x| x.as_str()) != Some(b.0) || self.r() < 0.25 { v.push(b); }
                }
                if v.is_empty() { continue; }
                let i = self.pesato(&v.iter().map(|b| b.1).collect::<Vec<_>>());
                bl.insert(*l, v[i].0.into());
            }
        } else {
            // solo canali: il piu' basso acceso deve poter stare sul nero
            if !bl.get(&set[0]).is_some_and(|b| ["source-over", "screen", "lighten", "difference", "exclusion", "lighter"].contains(&b.as_str())) { bl.insert(set[0], "source-over".into()); }
            for l in &set[1..] { if bl.get(l).is_some_and(|b| b == "source-over") { bl.insert(*l, "screen".into()); } }
        }
        let mut m = self.foto(set.clone(), bl);
        m.ts.clear();
        if self.mx_colonne {
            let e: Vec<usize> = set.iter().copied().filter(|l| self.libere(*l).len() > 1 && !self.tenuto(*l) && !self.in_onda_esclusa(*l)).collect();
            let mut g: Vec<usize> = Vec::new();
            for l in &e { if gn.is_none() && self.r() < if Some(*l) == fix { 0.3 } else { 0.65 } { g.push(*l); } }
            if g.is_empty() && !e.is_empty() {
                let f: Vec<usize> = e.iter().copied().filter(|l| Some(*l) != fix).collect();
                g.push(self.uno(if f.is_empty() { &e } else { &f }));
            }
            for l in g {
                let v: Vec<usize> = self.migliori(l, self.libere(l)).into_iter().filter(|c| m.cl.get(&l) != Some(c)).collect();
                if !v.is_empty() { let c = self.uno(&v); m.cl.insert(l, c); }
            }
        }
        // sopra il fondo niente altri fondi, se nella riga c'e' di meglio
        if f1 && self.mx_w != "b" {
            for l in set.iter().copied().filter(|l| *l > 0) {
                if self.tenuto(l) || self.in_onda_esclusa(l) { continue; }
                let v = self.migliori(l, self.libere(l));
                if !v.is_empty() && !m.cl.get(&l).is_some_and(|c| v.contains(c)) { let c = self.uno(&v); m.cl.insert(l, c); }
            }
        }
        (m.cp, m.kal) = (None, None);
        m.g.clear();
        self.mix_mette(m, false, now);
        if self.pal_m == "tut" && self.pal_k.is_empty() && self.pal_ev == "mix" { self.fuori.push(Atto::Palette { auto: true }); }
    }
    fn massimo(&self) -> usize { if self.tetto > 0 { self.tetto } else { usize::MAX } }
    /// fotogrammi al secondo del motore: quello che e' in onda deve restare fluido. Se per 4 s non ci arriva, il
    /// Mix (o la rotazione) toglie un layer, mai sotto due; dopo due minuti lisci torna la scelta dell'utente.
    /// I layer accesi a mano non si toccano
    pub fn sforzo(&mut self, fps: f64, meta: f64, now: f64) {
        if !self.on || self.mx.is_none() && self.rot.is_none() { (self.tetto, self.lento, self.liscio) = (0, None, None); return; }
        if fps < meta * 0.8 {
            self.liscio = None;
            if now - *self.lento.get_or_insert(now) < 4000.0 { return; }
            let v = self.mx.clone().or(self.rot.clone()).unwrap_or_default();
            if v.len() <= 2 { return; }
            // il piu' alto se ne va, il fondo resta; poi altri 4 s per vedere se basta
            let via = v.iter().copied().filter(|l| !self.tenuto(*l)).max();
            self.lento = Some(now + 2000.0);
            self.tetto = v.len() - 1;
            if let Some(l) = via { for s in [&mut self.mx, &mut self.rot].into_iter().flatten() { s.remove(&l); } }
            self.dico(format!("Il motore rallenta ({fps:.0} fps): al massimo {} layer insieme", self.tetto));
        } else {
            self.lento = None;
            if fps < meta * 0.95 || self.tetto == 0 { self.liscio = None; } else if now - *self.liscio.get_or_insert(now) > 120_000.0 { (self.tetto, self.liscio) = (0, None); }
        }
    }
    /// avanti e indietro fra i mix; oltre l'ultimo ne fa uno nuovo
    pub fn mix_vai(&mut self, avanti: bool, now: f64) {
        if avanti && (self.mx.is_none() || self.mx_i + 1 >= self.mx_h.len()) { self.mix_nuovo(false, now); return; }
        if self.mx.is_none() || !avanti && self.mx_i == 0 { self.dico("Mix: nessuno prima di questo".into()); return; }
        self.mx_h[self.mx_i] = self.foto(self.accesi(), self.fusioni());
        self.mx_i = if avanti { self.mx_i + 1 } else { self.mx_i - 1 };
        self.mix_applica(true, now);
    }
    fn mix_applica(&mut self, aspetti: bool, now: f64) {
        let m = self.mx_h[self.mx_i].clone();
        self.mx = Some(m.set.iter().copied().filter(|l| self.ha(*l)).collect());
        self.mx_t = now;
        self.mx_veloce = false;
        self.cp = m.cp.clone();
        self.mx_g = m.g.clone();
        self.caleido_verso(m.kal, now);
        for (l, b) in &m.bl { self.verso(*l, b); }
        let dis = self.durata(Some(self.mx_ev.clone()));
        for (l, c) in &m.cl {
            let (l, c) = (*l, *c);
            if self.tenuto(l) || self.celle.get(&(l, c)).is_none_or(|q| q.off) { continue; }
            if self.live.get(&l) == Some(&c) { self.mx_kc.remove(&l); continue; }
            if !aspetti && !m.set.contains(&l) { continue; }
            self.mx_kc.insert(l, Attesa { col: c, dis, dal_battito: None, par: m.ts.get(&l).filter(|_| aspetti).cloned() });
        }
        if aspetti {
            for (l, (src, a)) in m.ts {
                if self.mx_kc.contains_key(&l) || self.tenuto(l) || self.ch[l].src != src || self.aspetti.get(&l) == Some(&a) { continue; }
                let dis = if self.si_vede(l) { dis.min(2.0) } else { 0.0 };
                self.fuori.push(Atto::Aspetto { l, par: a, dis });
            }
        }
    }
    /// porta un layer a una fusione: se si vede, prima scende
    fn verso(&mut self, l: usize, b: &str) {
        self.mx_sw.remove(&l);
        if l >= self.ch.len() || self.ch[l].blend == b { return; }
        if self.mx_v.get(&l).copied().unwrap_or(1.0) < 0.05 || !self.ha(l) { self.fusione(l, b); } else { self.mx_sw.insert(l, b.into()); }
    }
    /// esce dal mix: tutti i layer tornano visibili con la fusione che avevano
    pub fn mix_fuori(&mut self) {
        self.mx_on = false;
        for (l, b) in std::mem::take(&mut self.mx_base) { self.verso(l, &b); }
        self.mx = None;
        self.mx_h.clear();
        self.mx_i = 0;
        self.mx_kc.clear();
        self.cp = None;
        self.mx_g.clear();
        self.caleido_verso(None, self.lt);
    }
    /// "L1 · 3 Screen, ..." per il pannello
    pub fn mix_testo(&self) -> String {
        if self.mx.is_none() { return "libero".into(); }
        let v: Vec<String> = self.accesi().into_iter().map(|l| {
            let c = self.mx_kc.get(&l).map(|k| k.col).or(self.live.get(&l).copied());
            format!("L{}{}", l + 1, c.map(|c| format!("·{}", c + 1)).unwrap_or_default())
        }).collect();
        let cp = self.cp.as_deref().and_then(|i| self.compo(i)).map_or(String::new(), |c| format!("«{}» · ", c.n));
        format!("{}/{} · {cp}{}{}", self.mx_i + 1, self.mx_h.len(), v.join(", "), if self.tetto > 0 { format!(" · motore lento: massimo {} layer", self.tetto) } else { String::new() })
    }

    // ---------- generi e preset ----------
    /// imposta l'autopilota sui layer che hanno un contenuto: `f(n)` = il n-esimo dal basso
    fn a_tutti(&mut self, f: impl Fn(usize, Auto) -> Auto) {
        let mut i = 0;
        for l in 0..self.ch.len() {
            if !self.usato(l) { if let Some(a) = self.auto.get_mut(&l) { a.on = false; } continue; }
            self.auto.insert(l, f(i, Auto { on: true, ..Auto::base(l) }));
            self.ap_t.remove(&l);
            self.pres_t.insert(l, 1.0);
            i += 1;
        }
    }
    pub fn genere(&mut self, k: &str, now: f64) {
        let Some(g) = GENERI.iter().find(|g| g.k == k) else { return };
        self.a_tutti(|i, a| Auto { ev: g.ev[i.min(1)].into(), m: "ft".into(), p: g.p, ..a });
        (self.gen_k, self.lo, self.gl_m, self.gl_max) = (k.into(), g.lo, g.gl.0.into(), g.gl.1);
        (self.maxv, self.xfd, self.rot_on, self.fondo_fisso, self.rot, self.fermo) = (g.vis, g.xf.into(), false, true, None, false);
        (self.mx_on, self.mx_ev, self.mx_w, self.mx_colonne, self.mx_t) = (true, g.mx.into(), "cb".into(), true, now);
        self.mx_kc.clear();
        let b = [self.bpm, self.bpm * 2.0, self.bpm / 2.0].into_iter().find(|b| (g.r[0]..=g.r[1]).contains(b)).unwrap_or(g.bpm);
        let p = self.posizione(now);
        self.bpm = (b * 10.0).round() / 10.0;
        self.t0 = now - p.fract() * self.battito();
        self.ultimo_b = 0;
        self.cand.clear();
        self.dico(format!("{}: {} BPM{} · fondo + 1, o fino a {} sul nero", g.n, self.bpm, if self.dal_kick { ", segue il kick" } else { "" }, g.vis));
    }
    pub fn preset(&mut self, i: usize) {
        let Some((nome, rev, rm, vis, ev, p, pr)) = PRESET.get(i).copied() else { return };
        self.gen_k.clear();
        self.lo = 85.0;
        self.rot = None;
        if rev.is_empty() {
            for a in self.auto.values_mut() { a.on = false; }
            (self.rot_on, self.mx_on) = (false, false);
            self.gl_m.clear();
        } else {
            self.a_tutti(|i, a| Auto { ev: ev[i.min(1)].into(), p, pr: if i == 0 { "sempre" } else { pr }.into(), ..a });
            (self.rot_on, self.rot_ev, self.rot_m, self.fondo_fisso, self.fermo) = (true, rev.into(), rm.into(), true, false);
            if self.maxv == 0 { self.maxv = vis; }
        }
        self.dico(format!("Autopilota: {nome}"));
    }

    // ---------- giro ----------
    /// da chiamare 20-60 volte al secondo: ora in ms, livello dell'audio 0..1
    pub fn giro(&mut self, now: f64, livello: f64) -> Vec<Atto> {
        if self.lt == 0.0 { self.lt = now; self.t0 = now; }
        let dt = ((now - self.lt) / 1000.0).clamp(0.0, 0.1);
        self.lt = now;
        self.senti(livello, now, dt);
        if self.on {
            let mut via: Vec<(usize, usize)> = self.coda.iter().filter(|q| now >= q.1 .1).map(|(l, q)| (*l, q.0)).collect();
            via.sort_by_key(|k| (self.celle.get(k).is_some_and(|q| da_solo(&q.src)), *k));
            for (l, c) in via { self.coda.remove(&l); self.ora(l, c, 0.0, None); }
        }
        let b = self.posizione(now).floor() as i64;
        if b < self.ultimo_b || b - self.ultimo_b > 8 { self.ultimo_b = b - 1; }
        while self.ultimo_b < b { self.ultimo_b += 1; let k = self.ultimo_b; self.su_battito(k, now); }
        self.visibili(now, dt);
        self.caleido_giro(now);
        // glitch: sale di colpo, scende sul battere
        if self.gl_t > 0.0 && (now >= self.gl_off || !self.on || self.fermo || self.gl_m.is_empty()) { self.gl_t = 0.0; }
        let g = self.gl_v;
        self.gl_v = passo(g, self.gl_t, 1.0 - (-dt / if self.gl_t > g { 0.05 } else { 0.12 }).exp());
        if self.gl_v != g { self.fuori.push(Atto::Glitch(self.gl_v)); }
        std::mem::take(&mut self.fuori)
    }
    fn visibili(&mut self, now: f64, dt: f64) {
        let n = self.ch.len();
        if !self.on {
            if self.vis.iter().any(|v| *v != 1.0) { self.vis = vec![1.0; n]; self.fuori.push(Atto::Visibili(self.vis.clone())); }
            return;
        }
        let k = |f: f64, a: f64| 1.0 - (-dt / f * a).exp();
        let rot_on = self.rot_on && !self.fermo && self.mx.is_none();
        if !rot_on { self.rot = None; }
        let fr = (self.lungo(&self.rot_ev) / 4000.0).clamp(0.25, 6.0);
        let fm = if self.mx_veloce { 0.6 } else { (self.lungo(&self.mx_ev) / 4000.0).clamp(0.25, 2.5) };
        // "Visibili" senza rotazione ne' mix: restano gli ultimi lanciati
        let c: Vec<usize> = (0..n).filter(|l| self.ha(*l) && self.ch[*l].fader > 0.0005).collect();
        let mut ok: HashSet<usize> = c.iter().copied().collect();
        if !self.rot_on && self.mx.is_none() && self.maxv > 0 && c.len() > self.maxv {
            let f = self.fondo_fisso as usize;
            let mut r = c[f..].to_vec();
            r.sort_by(|a, b| { let t = |l: &usize| self.toccato.get(l).copied().unwrap_or(0.0); t(b).total_cmp(&t(a)).then(b.cmp(a)) });
            ok = c[..f].iter().chain(r.iter().take(self.maxv - f)).copied().collect();
        }
        let mut vis = Vec::with_capacity(n);
        for l in 0..n {
            // presenza
            let a = self.auto.get(&l).filter(|a| a.on && !self.fermo).cloned();
            let pr = a.as_ref().map(|a| a.pr.as_str()).unwrap_or("sempre");
            let len = a.as_ref().map(|a| self.lungo(&a.ev)).unwrap_or(4000.0);
            let p0 = self.pres.get(&l).copied().unwrap_or(1.0);
            let p = if pr == "respiro" { 0.5 + 0.5 * ((now / (len * 2.0) + l as f64 * 0.37) * std::f64::consts::TAU).cos() } else {
                let t = if pr == "sempre" { self.pres_t.remove(&l); 1.0 } else { *self.pres_t.entry(l).or_insert(if pr == "alterna" { (l % 2) as f64 } else { 1.0 }) };
                passo(p0, t, k((len / 4000.0).clamp(0.25, 2.5), 3.0))
            };
            self.pres.insert(l, p);
            // rotazione
            let t = if !rot_on || !self.ha(l) || self.rot.as_ref().is_none_or(|r| r.contains(&l)) { 1.0 } else { 0.0 };
            let r = passo(self.rot_v.get(&l).copied().unwrap_or(1.0), t, k(fr, 3.0));
            self.rot_v.insert(l, r);
            // mix: chi cambia fusione si abbassa, cambia da invisibile e risale
            let mut m0 = self.mx_v.get(&l).copied().unwrap_or(1.0);
            let mut acceso = !self.ha(l) || self.mx.as_ref().is_none_or(|m| m.contains(&l) || self.cp.is_none() && !self.mx_h.iter().any(|q| q.bl.contains_key(&l)));
            let basso = m0 < 0.05;
            if let Some(kc) = self.mx_kc.get(&l).cloned() {
                let b = *self.mx_kc.get_mut(&l).unwrap().dal_battito.get_or_insert(self.ultimo_b);
                // taglio netto: sul battito dopo quello che l'ha chiesto
                if (!self.mx_sw.contains_key(&l) || basso) && (kc.dis > 0.0 || b != self.ultimo_b || kc.dal_battito.is_none() && basso) {
                    // un layer vuoto riempito da un automatismo aspetta il suo turno nel mix (a mano si vede subito)
                    if !self.ha(l) && self.mx.as_ref().is_some_and(|m| !m.contains(&l)) {
                        let b = self.ch[l].blend.clone();
                        self.mx_h[self.mx_i].bl.insert(l, b);
                        (m0, acceso) = (0.0, false);
                    }
                    self.mx_kc.remove(&l);
                    let par = kc.par.filter(|p| self.celle.get(&(l, kc.col)).is_some_and(|q| q.src == p.0)).map(|p| p.1);
                    self.ora(l, kc.col, if basso { 0.0 } else { kc.dis }, par);
                }
            }
            if basso { if let Some(b) = self.mx_sw.remove(&l) { self.fusione(l, &b); } }
            let m = passo(m0, if self.mx_sw.contains_key(&l) || !acceso { 0.0 } else { self.mx_g.get(&l).copied().unwrap_or(1.0) }, k(fm, 4.0));
            self.mx_v.insert(l, m);
            let v = passo(self.max_v.get(&l).copied().unwrap_or(1.0), if ok.contains(&l) || !self.ha(l) { 1.0 } else { 0.0 }, k(0.6, 3.0));
            self.max_v.insert(l, v);
            // intensita': un solo fader apre i layer uno dopo l'altro
            let i = if self.int_on && self.int < 1.0 { c.iter().position(|x| *x == l).map(|r| (self.int * c.len() as f64 - r as f64).clamp(0.0, 1.0)).unwrap_or(1.0) } else { 1.0 };
            vis.push(((p * r * m * v * i) * 1000.0).round() / 1000.0);
        }
        if vis != self.vis && !(self.vis.is_empty() && vis.iter().all(|v| *v == 1.0)) { self.fuori.push(Atto::Visibili(vis.clone())); }
        self.vis = vis;
    }
    pub fn visibile(&self, l: usize) -> f64 { self.vis.get(l).copied().unwrap_or(1.0) }
    /// chi sta abbassando il layer, a parole
    pub fn perche(&self, l: usize) -> String {
        let b = |m: &HashMap<usize, f64>| m.get(&l).is_some_and(|v| *v < 0.95);
        let v: Vec<&str> = [(b(&self.rot_v), "rotazione"), (b(&self.mx_v), "mix"), (b(&self.pres), "presenza"), (b(&self.max_v), "Visibili"), (self.int_on && self.int < 1.0, "Intensità")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
        v.join(", ")
    }
}
/// nome breve di una sorgente: il file senza cartella ne' estensione
pub fn nome(src: &str) -> String {
    let b = src.trim_start_matches("m:").rsplit(['/', '\\']).next().unwrap_or(src);
    if specie(src) == 'v' { b.rsplit_once('.').map(|x| x.0).unwrap_or(b).to_string() } else { b.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// dieci layer pieni: L1 due fondi, gli altri tre linee ciascuno
    fn piena() -> Vj {
        let mut v = Vj::default();
        v.semina(77);
        for c in 0..2 { v.metti(0, c, ["lava", "cellule"][c], "fondo"); }
        for l in 1..5 { for (c, s) in ["rette", "plexus", "wireframe"].iter().enumerate() { v.metti(l, c, s, s); } }
        v.giro(1000.0, 0.0);
        v.prepara();
        v.q = 0;
        for l in 0..5 { v.lancia(l, 0, 1000.0); }
        v
    }
    /// fa girare la griglia per tanti secondi a 30 al secondo, col kick a tempo
    fn gira(v: &mut Vj, da: f64, sec: f64, bpm: f64) -> (f64, Vec<(f64, Atto)>) {
        let (mut t, mut o, mut k) = (da, Vec::new(), da);
        while t < da + sec * 1000.0 {
            t += 1000.0 / 30.0;
            if t - k >= 60000.0 / bpm { k += 60000.0 / bpm; v.kick(k); }
            for a in v.giro(t, 0.5) { o.push((t, a)); }
        }
        (t, o)
    }

    #[test]
    fn set_andata_e_ritorno() {
        // come la salva la pagina v56
        let web = json!({ "on": true, "cols": 8, "cells": { "0:0": { "src": "tes_lava", "name": "Lava", "tes": "{\"vel\":2}", "th": "data:x" }, "3:9": { "src": "m:a.mp4", "name": "a", "off": 1, "e": 2, "kd": "L" }, "1:1": { "src": "tes_curve", "name": "Curve" } },
            "live": { "0": 0, "2": 4 }, "sel": "0:0", "bpm": 128.5, "q": 4, "ap": { "3": { "on": true, "ev": "b8", "m": "rand", "p": 0.5, "pr": "alterna" } }, "comps": [{ "id": "x", "n": "Uno", "L": [{ "l": 0, "c": 0, "src": "tes_lava", "bl": "screen", "f": 0.5, "s": "{\"vel\":2}" }], "fx": { "kal": 0.0, "kseg": 6.0, "krot": 0.03, "kzoom": 1.0 } }], "xfd": "2", "rot": { "on": true, "ev": "b8", "m": "caso", "k1": false } });
        let v = Vj::da(&web);
        assert_eq!((v.cella(0, 0).unwrap().src.as_str(), &v.cella(0, 0).unwrap().par["vel"], v.cella(1, 1).unwrap().src.as_str(), v.cols), ("lava", &json!(2), "linee", 10));
        assert_eq!((v.live.len(), v.cella(3, 9).unwrap().off, v.auto_di(3).pr.as_str(), v.rot_m.as_str(), v.xfd.as_str()), (1, true, "alterna", "caso", "2"));
        let j = v.json();
        assert_eq!((&j["cells"]["0:0"], &j["cells"]["3:9"]["kd"], &j["comps"], &j["cells"]["1:1"]["src"]), (&web["cells"]["0:0"], &json!("L"), &web["comps"], &json!("tes_curve")));
        assert_eq!(Vj::da(&j).json(), j);
        // un set vecchio o rovinato non fa cadere niente
        let v = Vj::da(&json!({ "cells": { "x": 1, "1:2": {} }, "bpm": "?", "ap": { "0": { "ev": "zz" } }, "gl": 3 }));
        assert_eq!((v.celle.len(), v.bpm, v.auto_di(0).ev.as_str()), (0, 120.0, "s60"));
    }

    #[test]
    fn autopilota_riempie_un_layer_fuori_dal_mix() {
        for a_mano in [false, true] {
            let mut v = piena();
            v.live.remove(&4);
            v.ch[4].src.clear();
            v.genere(GENERI[0].k, 1000.0);
            for a in v.auto.values_mut() { a.on = false; }
            v.mix_nuovo(false, 1000.0);
            v.mx_on = false;
            let (t, _) = gira(&mut v, 1000.0, 6.0, 120.0);
            assert!(!v.ha(4) && !v.mx.as_ref().unwrap().contains(&4));
            if a_mano { v.lancia(4, 0, t); } else { v.cambia(4, 0, 0.0); }
            let (mut t, mut max) = (t, 0.0f64);
            for _ in 0..180 { t += 1000.0 / 30.0; v.giro(t, 0.0); if v.ha(4) { max = max.max(v.visibile(4)); } }
            assert!(v.ha(4));
            // a mano si vede, da solo aspetta il prossimo mix
            assert!(if a_mano { v.visibile(4) > 0.99 } else { max < 0.01 }, "{a_mano} {max} {}", v.visibile(4));
        }
    }

    #[test]
    fn motore_lento_meno_layer() {
        let mut v = piena();
        (v.fondo1, v.fondo_fisso, v.maxv) = (false, false, 4);
        // a mano non si tocca niente
        for i in 0..20 { v.sforzo(20.0, 60.0, i as f64 * 1000.0); }
        assert_eq!(v.tetto, 0);
        v.mix_nuovo(false, 0.0);
        assert_eq!(v.accesi().len(), 4);
        // un inciampo breve no, uno lungo si', un layer alla volta e mai sotto due
        for t in [30e3, 32e3] { v.sforzo(30.0, 60.0, t); }
        v.sforzo(60.0, 60.0, 33e3);
        assert_eq!((v.accesi().len(), v.tetto), (4, 0));
        for t in 34..39 { v.sforzo(30.0, 60.0, t as f64 * 1e3); }
        assert_eq!((v.accesi().len(), v.tetto), (3, 3));
        for t in 39..80 { v.sforzo(30.0, 60.0, t as f64 * 1e3); }
        assert_eq!((v.accesi().len(), v.tetto), (2, 2));
        for _ in 0..20 { v.mix_nuovo(false, 0.0); assert!(v.accesi().len() <= 2); }
        // due minuti lisci
        for t in 80..199 { v.sforzo(60.0, 60.0, t as f64 * 1e3); assert_eq!(v.tetto, 2); }
        for t in 199..203 { v.sforzo(60.0, 60.0, t as f64 * 1e3); }
        assert_eq!(v.tetto, 0);
    }

    #[test]
    fn composizioni() {
        let mut v = piena();
        let look = |n: i32| json!({ "n": n });
        v.aspetti = (0..5).map(|l| (l, look(l as i32))).collect();
        v.mx_colonne = true;
        v.mix_nuovo(false, 1000.0);
        let (mut t, _) = gira(&mut v, 1000.0, 20.0, 120.0);
        v.caleido([0.5, 8.0, 0.1, 1.0]);
        assert!(v.compo_salva("Drop", false));
        let a = v.compo[0].clone();
        assert_eq!((a.voci.iter().map(|e| e.l).collect::<Vec<_>>(), &a.voci[0].s, a.kal[1]), (v.accesi(), &look(a.voci[0].l as i32), 8.0));
        v.caleido([0.0, 6.0, 0.03, 1.0]);
        // altrove, con altri aspetti: torna tutto, anche dopo il giro dal set
        for _ in 0..3 { v.mix_nuovo(false, t); (t, _) = gira(&mut v, t, 20.0, 120.0); }
        v.aspetti = (0..5).map(|l| (l, look(99))).collect();
        assert!(v.compo_vai(&a.id, false, t));
        let (t2, o) = gira(&mut v, t, 20.0, 120.0);
        t = t2;
        assert_eq!(v.accesi(), a.voci.iter().map(|e| e.l).collect::<Vec<_>>());
        for e in &a.voci {
            assert_eq!((v.live[&e.l], &v.ch[e.l].blend, v.visibile(e.l)), (e.c, &e.bl, 1.0));
            assert!(o.iter().any(|x| matches!(&x.1, Atto::Carica { l, par, .. } | Atto::Aspetto { l, par, .. } if *l == e.l && *par == e.s)), "L{}", e.l + 1);
        }
        assert!(matches!(o.iter().rev().find(|x| matches!(x.1, Atto::Caleido(_))), Some((_, Atto::Caleido(k))) if *k == [0.5, 8.0, 0.1, 1.0]));
        assert!(v.mix_testo().contains("«Drop»"));
        // esce: il caleidoscopio torna com'era
        v.mix_fuori();
        let (t2, o) = gira(&mut v, t, 3.0, 120.0);
        t = t2;
        assert!(matches!(o.iter().rev().find(|x| matches!(x.1, Atto::Caleido(_))), Some((_, Atto::Caleido(k))) if k[0] == 0.0));
        // meta' opacita'
        v.compo[0].voci[0].f = 0.5;
        let l0 = a.voci[0].l;
        v.compo_vai(&a.id, false, t);
        (t, _) = gira(&mut v, t, 10.0, 120.0);
        assert_eq!(v.visibile(l0), 0.5);
        // richiamata dall'autopilota: un layer tenuto per poco si vede lo stesso, uno con "Tieni" resta fuori
        for (fino, si) in [(t + 60_000.0, true), (f64::MAX, false)] {
            v.tieni.insert(l0, fino);
            v.compo_vai(&a.id, true, t);
            assert_eq!(v.accesi().contains(&l0), si);
        }
        v.tieni.clear();
        // clip spostata: la ritrova; sparita: lo dice e non cambia niente
        let e = a.voci[0].clone();
        v.sposta((l0, e.c), (l0, 20), false);
        assert_eq!(v.compo_vai(&a.id, false, t), true);
        let j = v.json();
        assert_eq!((&j["comps"][0]["n"], j["comps"][0]["L"][0]["s"].is_string(), j["comps"][0]["L"][0]["src"].as_str().unwrap().starts_with("tes_")), (&json!("Drop"), true, true));
        assert_eq!(Vj::da(&j).compo, v.compo);
        v.celle.clear();
        assert!(!v.compo_vai(&a.id, false, t));
        v.compo_togli(&a.id);
        assert!(v.compo.is_empty() && v.cp.is_none());
    }

    #[test]
    fn autopilota_coi_salvati() {
        let mut v = piena();
        v.aspetti = (0..5).map(|l| (l, json!({ "n": l }))).collect();
        let mut t = 1000.0;
        for n in ["A", "B", "C"] { v.mix_nuovo(false, t); (t, _) = gira(&mut v, t, 12.0, 120.0); v.compo_salva(n, false); }
        // B fuori dal giro: vanno solo A e C, alternate
        let id: Vec<String> = v.compo.iter().map(|c| c.id.clone()).collect();
        v.compo_giro(&id[1]);
        (v.uso, v.mx_on, v.mx_ev) = ("c".into(), true, "b4".into());
        let mut visti = Vec::new();
        for _ in 0..10 { (t, _) = gira(&mut v, t, 2.0, 120.0); visti.push(v.cp.clone().unwrap()); }
        assert!(visti.contains(&id[0]) && visti.contains(&id[2]) && !visti.contains(&id[1]), "{visti:?}");
        // preset: solo quelli salvati, mai due volte lo stesso di fila; senza preset resta com'e'
        v.mix_fuori();
        let src = v.ch[1].src.clone();
        for n in 0..3 { assert!(v.pre_salva(1, "", json!({ "p": n }))); }
        assert_eq!(v.preset_di(&src)[2].n, "Preset 3");
        v.metti_auto(1, Auto { on: true, ev: "b4".into(), m: "ft".into(), p: 1.0, pr: "sempre".into() });
        v.metti_auto(0, Auto { on: true, ev: "b4".into(), m: "ft".into(), p: 1.0, pr: "sempre".into() });
        let (_, o) = gira(&mut v, t, 30.0, 120.0);
        let p: Vec<&Value> = o.iter().filter_map(|x| match &x.1 { Atto::Aspetto { l: 1, par, .. } => Some(par), _ => None }).collect();
        assert!(p.len() > 8 && p.windows(2).all(|w| w[0] != w[1]), "{p:?}");
        assert!(!o.iter().any(|x| matches!(x.1, Atto::Caso { .. } | Atto::Aspetto { l: 0, .. })));
        let j = v.json();
        assert_eq!((Vj::da(&j).pre, Vj::da(&j).uso.as_str(), Vj::da(&j).json()), (v.pre.clone(), "c", j.clone()));
        // a mano: per un minuto l'autopilota non lo tocca
        let id = v.preset_di(&src)[0].id.clone();
        v.pre_vai(1, &id, t);
        assert!(v.tieni[&1] > t + 59_000.0);
    }

    #[test]
    fn palette_comune() {
        let mut v = Vj::default();
        assert_eq!((v.pal_m.as_str(), v.pal_ev.as_str()), ("mix", "b64"));
        let q = Vj::da(&json!({ "pal": { "m": "tut", "k": "Neon", "ev": "" } }));
        assert_eq!((q.json()["pal"].clone(), q.pal_ev.as_str()), (json!({ "m": "tut", "k": "Neon", "ev": "" }), ""));
        assert_eq!(Vj::da(&json!({ "pal": { "m": "boh", "k": "boh", "ev": "boh" } })).json()["pal"], json!({ "m": "mix", "k": "", "ev": "b64" }));
        v = piena();
        (v.on, v.dal_kick) = (true, false);
        let n = |o: &[(f64, Atto)]| o.iter().filter(|a| matches!(a.1, Atto::Palette { auto: true })).count();
        // spenta, poi ogni 4 battute (120 bpm: una ogni 8 s), poi solo col Mix, poi una fissa
        let (t, o) = gira(&mut v, 1000.0, 33.0, 120.0);
        assert_eq!(n(&o), 0);
        (v.pal_m, v.pal_ev) = ("tut".into(), "b16".into());
        let (t, o) = gira(&mut v, t, 32.0, 120.0);
        assert!((3..=5).contains(&n(&o)), "{}", n(&o));
        v.pal_ev = "mix".into();
        let (t, o) = gira(&mut v, t, 16.0, 120.0);
        assert_eq!(n(&o), 0);
        v.mix_nuovo(false, t);
        assert!(v.fuori.iter().any(|a| matches!(a, Atto::Palette { auto: true })));
        (v.pal_k, v.pal_ev) = ("Neon".into(), "b4".into());
        v.fuori.clear();
        assert_eq!(n(&gira(&mut v, t, 16.0, 120.0).1), 0);
    }

    #[test]
    fn tempo_dal_kick() {
        for bpm in [92.0, 124.0, 150.0] {
            let mut v = Vj::default();
            let (t, _) = gira(&mut v, 1000.0, 14.0, bpm);
            assert!((v.bpm - bpm).abs() < 1.5, "{bpm}: {}", v.bpm);
            // il battito cade sui colpi
            let k = 1000.0 + ((t - 1000.0) / (60000.0 / bpm)).floor() * 60000.0 / bpm;
            let p = v.posizione(k);
            assert!((p - p.round()).abs() < 0.12, "{bpm}: fase {p}");
        }
        let mut v = Vj::default();
        for i in 0..5 { v.tap(1000.0 + i as f64 * 500.0); }
        assert_eq!((v.bpm, v.dal_kick, v.posizione(3000.0)), (120.0, false, 0.0));
    }

    #[test]
    fn lanci_a_tempo() {
        let mut v = piena();
        v.dal_kick = false;
        v.battere(1000.0);
        v.giro(1010.0, 0.0);
        v.q = 4; // battuta: a 120 BPM ogni 2 s
        v.lancia(1, 2, 1100.0);
        assert_eq!(v.coda[&1], (2, 3000.0));
        let (_, o) = gira(&mut v, 1100.0, 3.0, 1.0);
        let c: Vec<_> = o.iter().filter(|a| matches!(a.1, Atto::Carica { .. })).collect();
        assert!(c.len() == 1 && (3000.0..3040.0).contains(&c[0].0) && matches!(&c[0].1, Atto::Carica { l: 1, src, .. } if src == "wireframe"), "{c:?}");
        assert_eq!(v.live[&1], 2);
    }

    #[test]
    fn mai_due_micelio() {
        let carichi = |v: &Vj| v.ch.iter().filter(|c| c.src == "micelio").count();
        let mut v = piena();
        for l in 0..5 { v.metti(l, 4, "micelio", "Micelio"); }
        v.lancia(1, 4, 1000.0);
        v.fuori.clear();
        // a mano: il secondo non parte, lo dice, e quel layer resta com'era
        v.lancia(2, 4, 1000.0);
        assert!(matches!(&v.fuori[..], [Atto::Dico(s)] if s.contains("L2")), "{:?}", v.fuori);
        assert_eq!((carichi(&v), v.ch[2].src.as_str(), v.live[&2]), (1, "rette", 0));
        // la colonna intera: resta dov'e', gli altri tengono la loro clip
        v.lancia_colonna(4, 1000.0);
        assert_eq!((carichi(&v), v.ch[1].src.as_str()), (1, "micelio"));
        // una colonna che lo sposta da L2 a L1, subito e a tempo
        for q in [0, 4] {
            v.metti(0, 5, if q == 0 { "micelio" } else { "lava" }, "x");
            v.metti(1, 5, if q == 0 { "rette" } else { "micelio" }, "x");
            v.q = q;
            v.lancia_colonna(5, 1100.0);
            for i in 0..120 { v.giro(1100.0 + i as f64 * 33.0, 0.0); assert!(carichi(&v) <= 1); }
            assert_eq!(v.ch[if q == 0 { 0 } else { 1 }].src, "micelio");
        }
        // automatismi: autopiloti, Mix che cambia le clip, colonne
        v.q = 0;
        v.mx_on = true;
        v.mx_colonne = true;
        v.mx_ev = "b4".into();
        for l in 0..5 { v.metti_auto(l, Auto { on: true, ev: "b2".into(), m: "rand".into(), p: 1.0, pr: "sempre".into() }); }
        let (mut t, mut visto) = (9000.0, 0);
        for _ in 0..9000 { t += 1000.0 / 30.0; v.giro(t, 0.5); assert!(carichi(&v) <= 1); visto += carichi(&v); }
        assert!(visto > 500, "ogni tanto uno si vede: {visto}");
    }

    #[test]
    fn canali_cambiati_a_mano() {
        let mut v = piena();
        let c = |s: &str| Canale { src: s.into(), fader: 1.0, blend: "screen".into() };
        // subito dopo un lancio lo stato vecchio del motore non conta
        v.vedi(vec![c("plasma")], 1500.0);
        assert_eq!((v.ch[0].src.as_str(), v.live[&0]), ("lava", 0));
        v.vedi(vec![c("cellule"), c("plasma"), c("")], 9000.0);
        assert_eq!((v.live[&0], v.live[&1], v.cella(1, 3).unwrap().src.as_str(), v.live.get(&2)), (1, 3, "plasma", None));
    }

    #[test]
    fn autopilota_ed_esclusi() {
        let mut v = piena();
        v.escludi(1, 1);
        v.metti_auto(1, Auto { on: true, ev: "b2".into(), m: "rand".into(), p: 1.0, pr: "sempre".into() });
        v.tieni.insert(2, f64::MAX);
        v.metti_auto(2, Auto { on: true, ev: "b2".into(), m: "rand".into(), p: 1.0, pr: "sempre".into() });
        v.metti_auto(3, Auto { on: true, ev: "b2".into(), m: "f".into(), p: 1.0, pr: "sempre".into() });
        let (t, o) = gira(&mut v, 1000.0, 30.0, 120.0);
        let car: Vec<_> = o.iter().filter_map(|a| if let Atto::Carica { l, src, dis, .. } = &a.1 { Some((*l, src.as_str(), *dis)) } else { None }).filter(|c| c.0 > 0).skip(4).collect();
        assert!(car.len() > 10 && car.iter().all(|c| c.0 == 1 && c.1 != "plexus" && c.2 > 0.0), "{car:?}");
        assert!(o.iter().filter(|a| matches!(a.1, Atto::Caso { l: 3, tutto: false, .. })).count() > 10);
        // bloccato: piu' niente
        v.fermo = true;
        let (_, o) = gira(&mut v, t, 10.0, 120.0);
        assert!(!o.iter().any(|a| matches!(a.1, Atto::Carica { .. } | Atto::Caso { .. })), "{o:?}");
    }

    #[test]
    fn generi_tengono_fondo_piu_uno() {
        for g in &GENERI {
            let mut v = piena();
            v.genere(g.k, 1000.0);
            assert!((g.r[0]..=g.r[1]).contains(&v.bpm), "{}: {}", g.k, v.bpm);
            let mut t = 1000.0;
            let mut visti = HashSet::new();
            for _ in 0..40 {
                (t, _) = gira(&mut v, t, 20.0, g.bpm);
                let su: Vec<usize> = (0..10).filter(|l| v.ha(*l) && v.visibile(*l) > 0.5).collect();
                assert!(su.len() <= if su.contains(&0) { 2 } else { g.vis } || !v.mx_sw.is_empty(), "{}: {su:?}", g.k);
                visti.insert(su);
            }
            assert!(visti.len() > 2, "{}: {visti:?}", g.k);
            // fuori dal mix tornano tutti, con le fusioni di prima
            for a in v.auto.values_mut() { a.on = false; }
            v.mix_fuori();
            (v.maxv, v.gl_m) = (0, String::new());
            gira(&mut v, t, 20.0, g.bpm);
            assert!((0..5).all(|l| v.visibile(l) == 1.0), "{}: {:?}", g.k, v.vis);
            assert_eq!((v.ch[0].blend.as_str(), v.ch[3].blend.as_str()), ("source-over", "screen"));
        }
    }

    #[test]
    fn mix_avanti_e_indietro() {
        let mut v = piena();
        let mut t = 1000.0;
        let mut foto = Vec::new();
        for _ in 0..4 { v.mix_nuovo(false, t); (t, _) = gira(&mut v, t, 25.0, 120.0); foto.push((v.accesi(), v.fusioni(), v.live.clone())); }
        for k in (0..3).rev() { v.mix_vai(false, t); (t, _) = gira(&mut v, t, 25.0, 120.0); assert_eq!((v.accesi(), v.fusioni()), (foto[k].0.clone(), foto[k].1.clone())); for l in &foto[k].0 { assert_eq!(v.live[l], foto[k].2[l]); } }
        v.mix_vai(true, t);
        assert_eq!(v.accesi(), foto[1].0);
    }

    #[test]
    fn rotazione_visibili_intensita() {
        let mut v = piena();
        v.preset(2);
        assert!(v.rot_on && v.maxv == 3);
        for a in v.auto.values_mut() { a.on = false; }
        let mut t = 1000.0;
        for _ in 0..12 { (t, _) = gira(&mut v, t, 4.0, 120.0); assert!(v.rot.as_ref().unwrap().contains(&0) && v.rot.as_ref().unwrap().len() == 2); }
        // senza rotazione: il fondo e gli ultimi lanciati
        v.rot_on = false;
        v.lancia(3, 1, t);
        (t, _) = gira(&mut v, t, 6.0, 120.0);
        v.lancia(1, 1, t);
        (t, _) = gira(&mut v, t, 6.0, 120.0);
        assert_eq!((0..5).map(|l| v.visibile(l)).collect::<Vec<_>>(), [1.0, 1.0, 0.0, 1.0, 0.0]);
        (v.maxv, v.int_on, v.int) = (0, true, 0.5);
        gira(&mut v, t, 6.0, 120.0);
        assert_eq!((0..5).map(|l| v.visibile(l)).collect::<Vec<_>>(), [1.0, 1.0, 0.5, 0.0, 0.0]);
        // spenta: il motore torna a vedere tutto
        v.on = false;
        assert!(v.giro(t + 7000.0, 0.0).contains(&Atto::Visibili(vec![1.0; 10])));
    }
}
