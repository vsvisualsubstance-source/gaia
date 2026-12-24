//! Lava (23/12/2026): il generatore "lava" del motore (video-engine/src/lava.rs, pagina "Tessuto
//! Lava v3", che disegna come la v2). Cursori coi nomi e i limiti della pagina, le palette A e B a cinque colori, i preset
//! della pagina e quelli dell'utente in %LOCALAPPDATA%\RegiaStandalone\lava-preset.json. Si importa
//! anche il file che la pagina esporta (tessuto_lava_preset.json).
//!
//! I preset non toccano l'audio (bersagli e quantita') ne' la risoluzione della simulazione, come
//! quelli del Tessuto: uno show con l'ingresso acceso non si mette a reagire da solo.

use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const NLAVA: usize = 44;
pub const LAVA: [(&str, &str, f64, f64, f64, &str); NLAVA] = [
    ("vel", "Velocità", 0.0, 3.0, 1.0, ""),
    ("spinta", "Spinta delle bolle", 0.0, 8.0, 3.6, ""),
    ("deriva", "Deriva verticale", -3.0, 3.0, 0.5, ""),
    ("derivax", "Deriva orizzontale", -3.0, 3.0, 0.0, ""),
    ("turb", "Turbolenza", 0.0, 3.0, 0.6, ""),
    ("respiro", "Respiro", 0.0, 1.0, 0.5, ""),
    ("rilievo", "Altezza del rilievo", 0.1, 5.0, 2.3, ""),
    ("scala", "Scala delle bolle", 0.4, 3.0, 1.2, ""),
    ("allunga", "Allungamento", 0.5, 2.5, 1.7, ""),
    ("gonfia", "Gonfiore", 0.0, 3.0, 1.0, ""),
    ("pieghe", "Pieghe a strati", 0.0, 2.0, 0.8, ""),
    ("focolai", "Focolai", 0.0, 1.0, 0.9, ""),
    ("grinze", "Grinze", 0.0, 2.0, 1.0, ""),
    ("passo", "Passo delle grinze", 0.5, 3.0, 0.75, ""),
    ("morbido", "Morbidezza", 0.0, 1.0, 0.25, ""),
    ("grana", "Texture · Quantità di grana", 0.0, 2.0, 0.6, ""),
    ("granadim", "Texture · Dimensione della grana", 0.5, 6.0, 1.6, ""),
    ("fibra", "Texture · Direzione fibra", -1.0, 1.0, 0.2, ""),
    ("pelle", "Texture · Pelle in superficie", 0.0, 2.0, 0.8, ""),
    ("inv", "Colore · Inversione", 0.0, 3.0, 0.0, "inv"),
    ("invq", "Colore · Quantità inversione", 0.0, 1.0, 1.0, ""),
    ("sat", "Colore · Saturazione", 0.0, 2.0, 1.1, ""),
    ("contr", "Colore · Contrasto", 0.5, 2.0, 1.05, ""),
    ("lum", "Colore · Luminosità", 0.2, 1.5, 1.0, ""),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 60.0, 0.0, "°/s"),
    ("luce", "Colore · Rotazione della luce", 0.0, 360.0, 0.0, "°"),
    ("solchi", "Colore · Solchi scuri", 0.0, 2.0, 0.35, ""),
    ("lucido", "Colore · Lucido", 0.0, 1.0, 0.0, ""),
    ("pquant", "Particelle · Quantità", 0.0, 1.0, 0.0, ""),
    ("pdim", "Particelle · Dimensione", 0.5, 12.0, 2.5, ""),
    ("pvel", "Particelle · Trascinamento", 0.0, 4.0, 1.4, ""),
    ("pint", "Particelle · Intensità", 0.0, 1.0, 0.8, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis", "Palette · Dissolvenza tra palette", 0.0, 10.0, 0.6, "s"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 14.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 14.0, 4.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 14.0, 6.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 14.0, 2.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Simulazione", 0.0, 2.0, 1.0, "res"),
];
pub const TARGETS: [&str; 15] = ["Nessuno", "Spinta", "Altezza rilievo", "Gonfiore", "Pieghe a strati", "Grinze", "Grana e pelle", "Bolla nuova", "Particelle", "Luminosità", "Rotazione tinta", "Rotazione luce", "Inversione colore", "Mix palette A / B", "Velocità"];
pub const INV: [&str; 4] = ["Nessuna", "Negativo", "Tinta complementare", "Solo luce"];
pub const RES: [&str; 3] = ["540 (leggera)", "720", "1080 (dettaglio, pesante a 4K)"];
/// i cinque colori di una palette
pub const COLS: [&str; 5] = ["Piano", "Alto", "Basso", "Destra", "Sinistra"];
pub const COL_A: [&str; 5] = ["#7078ee", "#52ff78", "#a80078", "#ff5c78", "#00749c"];
pub const COL_B: [&str; 5] = ["#1400a0", "#c8ff00", "#ff00a0", "#ff5a00", "#00c8b4"];
/// pulsanti della sezione
pub const ACT: [&str; 3] = ["Riparti", "Casuale", "Inverti colori"];
/// scorrere i casuali (cronologia.rs)
pub const HIST: [&str; 2] = ["‹ Precedente", "Successivo ›"];
pub const PAL_ACT: [&str; 4] = ["Casuale", "Mescola", "Successiva", "Scambia A e B"];

pub fn home() -> [f64; NLAVA] {
    LAVA.map(|f| f.4)
}
pub fn is_int(k: usize) -> bool {
    matches!(LAVA[k].5, "inv" | "tgt" | "res")
}
/// nei limiti, gli interi arrotondati, gli altri al millesimo (come li tiene il motore)
pub fn clean(k: usize, v: f64) -> f64 {
    let f = LAVA[k];
    if is_int(k) { v.round().clamp(f.2, f.3) } else { (v.clamp(f.2, f.3) * 1000.0).round() / 1000.0 }
}
pub fn text(k: usize, v: f64) -> String {
    let i = v.round().max(0.0) as usize;
    match LAVA.get(k).map(|f| f.5).unwrap_or("") {
        "inv" => INV[i.min(3)].into(),
        "tgt" => TARGETS[i.min(14)].into(),
        "res" => RES[i.min(2)].into(),
        "°" => format!("{v:.0}°"),
        "°/s" => format!("{v:.1}°/s"),
        "s" => format!("{v:.1} s"),
        _ => format!("{v:.2}"),
    }
}
pub fn from(o: &Value) -> [f64; NLAVA] {
    let mut v = home();
    for (k, f) in LAVA.iter().enumerate() {
        v[k] = o[f.0].as_f64().unwrap_or(f.4);
    }
    v
}
/// le due palette (A poi B) dallo stato del motore
pub fn cols_from(o: &Value) -> [String; 10] {
    std::array::from_fn(|i| {
        let (k, d) = if i < 5 { ("col", COL_A[i]) } else { ("colB", COL_B[i - 5]) };
        o[k][i % 5].as_str().and_then(crate::mixer::hex_norm).unwrap_or_else(|| d.to_string())
    })
}
fn audio(k: &str) -> bool {
    ["dbass", "abass", "dmid", "amid", "dhigh", "ahigh", "dkick", "akick"].contains(&k)
}
fn hex5(a: &Value, d: &[&str; 5]) -> Vec<String> {
    (0..5).map(|i| a[i].as_str().and_then(crate::mixer::hex_norm).unwrap_or_else(|| d[i].to_string())).collect()
}

// ---------- numeri a caso (pulsanti Casuale) ----------
static RND: AtomicU64 = AtomicU64::new(0);
fn rnd() -> f64 {
    let mut x = RND.load(Ordering::Relaxed);
    if x == 0 {
        x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RND.store(x, Ordering::Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}
pub fn r(a: f64, b: f64) -> f64 {
    a + rnd() * (b - a)
}

// ---------- palette ----------
fn hsl(h: f64, s: f64, l: f64) -> String {
    let h = h.rem_euclid(360.0);
    let f = |n: f64| {
        let k = (n + h / 30.0) % 12.0;
        (255.0 * (l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))).round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02x}{:02x}{:02x}", f(0.0), f(8.0), f(4.0))
}
fn scale(h: &str, k: f64) -> String {
    let c = crate::mixer::hex_rgb(h).map(|x| ((x as f64 * k).round()).min(255.0) as u8);
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
fn mono(h: &str) -> [String; 5] {
    [scale(h, 0.5), h.to_string(), scale(h, 0.06), scale(h, 0.78), scale(h, 0.2)]
}
/// le palette della pagina: nome, cinque colori
pub fn palettes() -> Vec<(&'static str, [String; 5])> {
    let p = |a: [&str; 5]| a.map(String::from);
    vec![
        ("Normale", p(COL_A)),
        ("R", mono("#ff0000")),
        ("G", mono("#00ff00")),
        ("B", mono("#0000ff")),
        ("RGB", p(["#0000ff", "#00ff00", "#ff0000", "#ff0060", "#00a0ff"])),
        ("CMY", p(["#ff00ff", "#ffff00", "#00a0ff", "#ff0080", "#00ffff"])),
        ("Ciano", mono("#00ffff")),
        ("Magenta", mono("#ff00ff")),
        ("Giallo", mono("#ffff00")),
        ("Rosso e blu", p(["#1000a0", "#ff0000", "#0000ff", "#ff0040", "#000050"])),
        ("Arancio e viola", p(["#4a00a0", "#ff5000", "#1c0050", "#ff0060", "#7a00ff"])),
        ("Acido", p(["#1400a0", "#c8ff00", "#ff00a0", "#ff5a00", "#00c8b4"])),
        ("Magma", p(["#1a0206", "#ff7a00", "#5a0010", "#ff2400", "#300020"])),
        ("Abisso", p(["#02103a", "#00c8ff", "#10004a", "#3c50ff", "#00604a"])),
        ("Corallo", p(["#c81e5a", "#ffb400", "#3c0064", "#ff5028", "#00aabe"])),
        ("Petrolio", p(["#0a3c46", "#e600aa", "#001e64", "#ffaa00", "#00dc8c"])),
        ("Tossico", p(["#143200", "#aaff00", "#5a008c", "#ffe600", "#008250"])),
        ("Tramonto", p(["#7800a0", "#ff8200", "#14005a", "#ff1478", "#0050c8"])),
        ("Veleno blu", p(["#0014b4", "#00ffc8", "#5000c8", "#00aaff", "#000a3c"])),
        ("Oro e notte", p(["#1e0a3c", "#ffaa00", "#0a0014", "#ff6400", "#0046a0"])),
        ("Giungla", p(["#00643c", "#ffdc00", "#001e3c", "#ff3c64", "#00b482"])),
    ]
}
/// palette nuova a caso (palCaso della pagina)
pub fn pal_random() -> [String; 5] {
    let h = r(0.0, 360.0);
    [hsl(h, 0.9, r(0.15, 0.6)), hsl(h + r(90.0, 170.0), 1.0, 0.52), hsl(h + r(40.0, 90.0), 1.0, r(0.15, 0.35)), hsl(h + r(180.0, 260.0), 1.0, 0.55), hsl(h - r(20.0, 60.0), 1.0, 0.3)]
}
pub fn pal_shuffle(c: &[String]) -> Vec<String> {
    let mut c = c.to_vec();
    for i in (1..c.len()).rev() {
        let j = ((rnd() * (i + 1) as f64) as usize).min(i);
        c.swap(i, j);
    }
    c
}
/// la palette dopo quella data (la prima se non e' nell'elenco)
pub fn pal_next(c: &[String]) -> [String; 5] {
    let all = palettes();
    let i = all.iter().position(|p| p.1.as_slice() == c).map(|i| (i + 1) % all.len()).unwrap_or(0);
    all[i].1.clone()
}
/// "Casuale" della pagina: muove i cursori della materia e cambia la palette A
pub fn random_look() -> Value {
    let mut o = Map::new();
    for (k, a, b) in [("vel", 0.4, 1.4), ("spinta", 2.0, 5.0), ("scala", 0.6, 2.2), ("allunga", 0.8, 2.0), ("grinze", 0.6, 1.6), ("passo", 0.7, 1.8), ("grana", 0.2, 1.2), ("rilievo", 1.2, 2.8), ("gonfia", 0.5, 2.0), ("pieghe", 0.2, 1.6), ("solchi", 0.0, 1.2)] {
        o.insert(k.into(), json!((r(a, b) * 1000.0).round() / 1000.0));
    }
    o.insert("col".into(), json!(pal_random()));
    Value::Object(o)
}

// ---------- preset ----------
fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Lava normale", json!({})),
        ("Lava lenta", json!({ "vel": 0.45, "scala": 1.7, "spinta": 2.6, "grana": 0.4, "respiro": 0.25, "rilievo": 1.8 })),
        ("Schiuma fitta", json!({ "scala": 0.6, "grinze": 1.5, "passo": 0.8, "grana": 1, "respiro": 0.7, "rilievo": 1.2 })),
        ("RGB puro", json!({ "col": ["#0000ff", "#00ff00", "#ff0000", "#ff0060", "#00a0ff"], "sat": 1.4, "contr": 1.2, "rilievo": 2.2 })),
        ("Tessuto rosso", json!({ "col": ["#a00010", "#ff3a10", "#2a0010", "#ff1040", "#500018"], "rilievo": 2, "solchi": 1, "lucido": 0.25, "pquant": 0.35, "pdim": 2, "pint": 0.7 })),
        ("Magma", json!({ "col": ["#1a0206", "#ff7a00", "#5a0010", "#ff2400", "#300020"], "rilievo": 2.4, "solchi": 1.1, "vel": 0.7, "lucido": 0.35, "scala": 1.3 })),
        ("Acido", json!({ "col": ["#1400a0", "#c8ff00", "#ff00a0", "#ff5a00", "#00c8b4"], "sat": 1.3, "rilievo": 2, "giro": 4 })),
        ("Abisso", json!({ "col": ["#02103a", "#00c8ff", "#10004a", "#3c50ff", "#00604a"], "solchi": 1, "rilievo": 2.2, "vel": 0.6, "pquant": 0.25, "pdim": 3 })),
        ("Pelle tesa", json!({ "fibra": 0.8, "grana": 1.3, "granadim": 3, "scala": 2.2, "grinze": 0.6, "passo": 1.8, "pelle": 1.2, "vel": 0.6 })),
    ]
}

#[cfg(test)]
thread_local! {
    /// cartella dei test (LOCALAPPDATA e' di tutto il processo, i test girano insieme)
    static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn file() -> PathBuf {
    #[cfg(test)]
    if let Some(d) = TEST_DIR.with(|d| d.borrow().clone()) {
        return d.join("lava-preset.json");
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let d = base.join("RegiaStandalone");
    let _ = std::fs::create_dir_all(&d);
    d.join("lava-preset.json")
}

fn saved() -> Vec<(String, Value)> {
    let txt = std::fs::read_to_string(file()).unwrap_or_default();
    let v: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
    v["presets"].as_array().map(|a| a.iter().filter_map(|p| Some((p["name"].as_str()?.to_string(), p["lava"].clone()))).collect()).unwrap_or_default()
}

fn store(list: &[(String, Value)]) -> Result<(), String> {
    let v = json!({ "format": "Gaia-Lava-1", "presets": list.iter().map(|(n, c)| json!({ "name": n, "lava": c })).collect::<Vec<_>>() });
    let tmp = file().with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file()).map_err(|e| e.to_string())
}

/// solo le chiavi che il motore conosce (senza l'audio e la risoluzione), piu' le palette
pub fn keep(o: &Value) -> Value {
    let mut m = Map::new();
    if let Some(src) = o.as_object() {
        for f in LAVA.iter().filter(|f| !audio(f.0) && f.0 != "res") {
            if let Some(x) = src.get(f.0).and_then(|x| x.as_f64()).filter(|x| x.is_finite()) {
                m.insert(f.0.into(), json!(x));
            }
        }
        for k in ["col", "colB"] {
            if src.get(k).is_some_and(|a| a.is_array()) {
                m.insert(k.into(), json!(hex5(&src[k], if k == "col" { &COL_A } else { &COL_B })));
            }
        }
    }
    Value::Object(m)
}

pub fn names() -> Vec<String> {
    let mut v: Vec<String> = builtin().iter().map(|b| b.0.to_string()).collect();
    for (n, _) in saved() {
        if !v.contains(&n) {
            v.push(n);
        }
    }
    v
}

pub fn is_builtin(name: &str) -> bool {
    builtin().iter().any(|b| b.0 == name)
}

/// come "applica" della pagina: i valori iniziali (palette comprese), poi quelli del preset.
/// L'audio e la risoluzione non ci sono (restano quelli del canale); la dissolvenza solo se il
/// preset la dice
pub fn full(p: &Value) -> Value {
    let mut o = Map::new();
    for f in LAVA.iter().filter(|f| !audio(f.0) && f.0 != "res" && f.0 != "dis") {
        o.insert(f.0.into(), json!(f.4));
    }
    o.insert("col".into(), json!(COL_A));
    o.insert("colB".into(), json!(COL_B));
    if let Value::Object(p) = keep(p) {
        o.extend(p);
    }
    Value::Object(o)
}

pub fn get(name: &str) -> Option<Value> {
    if let Some(b) = builtin().into_iter().find(|b| b.0 == name) {
        return Some(full(&b.1));
    }
    saved().into_iter().find(|s| s.0 == name).map(|s| full(&s.1))
}

pub fn save(name: &str, lava: &Value) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("scrivi un nome per il preset".into());
    }
    if is_builtin(name) {
        return Err(format!("«{name}» è un preset pronto: scegli un altro nome"));
    }
    let mut list = saved();
    list.retain(|s| s.0 != name);
    list.push((name.chars().take(64).collect(), keep(lava)));
    store(&list)
}

pub fn delete(name: &str) -> Result<(), String> {
    if is_builtin(name) {
        return Err("i preset pronti non si eliminano".into());
    }
    let mut list = saved();
    let n = list.len();
    list.retain(|s| s.0 != name);
    if list.len() == n {
        return Err("preset non trovato".into());
    }
    store(&list)
}

/// importa il nostro formato o il file esportato dalla pagina (un oggetto: nome -> parametri)
pub fn import(txt: &str) -> Result<usize, String> {
    let v: Value = serde_json::from_str(txt).map_err(|_| "il file non è JSON".to_string())?;
    let items: Vec<(String, Value)> = if v["format"].as_str() == Some("Gaia-Lava-1") {
        v["presets"].as_array().map(|a| a.iter().filter_map(|p| Some((p["name"].as_str()?.to_string(), keep(&p["lava"])))).collect()).unwrap_or_default()
    } else if let Some(o) = v.as_object().filter(|o| !o.contains_key("format")) {
        o.iter().filter(|(n, p)| p.is_object() && !n.trim().is_empty()).map(|(n, p)| (n.trim().chars().take(64).collect(), keep(p))).collect()
    } else {
        return Err("formato sconosciuto (serve il file della pagina Tessuto Lava o Gaia-Lava-1)".into());
    };
    let items: Vec<(String, Value)> = items.into_iter().filter(|(_, p)| p.as_object().is_some_and(|o| !o.is_empty())).collect();
    if items.is_empty() {
        return Err("nessun preset nel file".into());
    }
    let mut list = saved();
    for (n, c) in &items {
        let n = if is_builtin(n) { format!("{n} (importato)") } else { n.clone() };
        list.retain(|s| s.0 != n);
        list.push((n, c.clone()));
    }
    store(&list)?;
    Ok(items.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabella_come_il_motore() {
        assert_eq!(LAVA.len(), NLAVA);
        let k = |key: &str| LAVA.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((clean(k("inv"), 1.6), clean(k("vel"), 9.0), clean(k("deriva"), -0.12345)), (2.0, 3.0, -0.123));
        assert_eq!(text(k("dkick"), 7.0), "Bolla nuova");
        assert_eq!(text(k("res"), 1.0), "720");
        assert_eq!(palettes().len(), 21);
        assert_eq!(palettes()[1].1, ["#800000", "#ff0000", "#0f0000", "#c70000", "#330000"].map(String::from));
        assert_eq!(pal_next(&palettes()[20].1), palettes()[0].1);
        let p = pal_random();
        assert!(p.iter().all(|c| crate::mixer::hex_norm(c).as_deref() == Some(c.as_str())));
        let mut s = pal_shuffle(&p);
        s.sort();
        let mut q = p.to_vec();
        q.sort();
        assert_eq!(s, q);
        assert!(random_look()["vel"].as_f64().unwrap() >= 0.4);
    }

    #[test]
    fn preset_pagina_e_file() {
        let dir = std::env::temp_dir().join(format!("lava-preset-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        TEST_DIR.with(|d| *d.borrow_mut() = Some(dir.clone()));
        let m = get("Magma").unwrap();
        assert_eq!((m["vel"].as_f64(), m["spinta"].as_f64(), m["col"][1].as_str(), m["colB"][0].as_str()), (Some(0.7), Some(3.6), Some("#ff7a00"), Some(COL_B[0])));
        assert!(m.get("abass").is_none() && m.get("res").is_none() && m.get("dis").is_none());
        // file esportato dalla pagina: nome -> P (con audio e cose che il motore non ha)
        let page = json!({ "Mio": { "vel": 2, "col": ["#000000", "#111111", "#222222", "#333333", "#444444"], "abass": 0.9, "dbass": 7, "skick": 0.5, "rilievo": 3 },
                           "Corrente": { "spinta": 5 }, "Lava normale": { "grana": 1 } });
        assert_eq!(import(&page.to_string()).unwrap(), 3);
        let p = get("Mio").unwrap();
        assert_eq!((p["vel"].as_f64(), p["rilievo"].as_f64(), p["col"][4].as_str()), (Some(2.0), Some(3.0), Some("#444444")));
        assert!(p.get("abass").is_none() && p.get("skick").is_none());
        assert_eq!(get("Lava normale (importato)").unwrap()["grana"].as_f64(), Some(1.0));
        save("Altro", &json!({ "pquant": 0.5, "akick": 1, "colB": ["#ffffff"] })).unwrap();
        let a = get("Altro").unwrap();
        assert_eq!((a["pquant"].as_f64(), a["colB"][0].as_str(), a["colB"][1].as_str()), (Some(0.5), Some("#ffffff"), Some(COL_B[1])));
        assert!(save("Magma", &json!({})).is_err());
        assert!(delete("Magma").is_err());
        delete("Mio").unwrap();
        assert!(!names().contains(&"Mio".to_string()));
        assert!(import(r#"{"format":"Creste-1"}"#).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
