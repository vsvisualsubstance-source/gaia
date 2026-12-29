//! Lava (23/12/2026): il generatore "lava" del motore (video-engine/src/lava.rs, pagina "Tessuto
//! Lava v3", che disegna come la v2). Qui la tabella, le palette e i preset della pagina; il resto
//! e' comune a tutte (pagina.rs).

use crate::pagina::{hsl, mono, r, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const LAVA: [Par; 45] = [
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
    ("lim", "Colore · Limite dei bianchi", 0.0, 1.0, 0.22, ""),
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

fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "inv" => &INV,
        "tgt" => &TARGETS,
        "res" => &RES,
        _ => &[],
    }
}
pub static PAGINA: Pagina = Pagina {
    key: "lava",
    title: "Tessuto Lava",
    note: "La materia la simula il motore. L'audio è quello scelto in Audio; i preset non toccano audio e simulazione.",
    par: &LAVA,
    scelte,
    cols: &COLS,
    col_a: &COL_A,
    col_b: &COL_B,
    testi: &[],
    fissi: &[],
    dis: "dis",
    vecchi: &[],
    act: &[("Riparti", Act::Cmd("restart")), ("Casuale", Act::Caso(|_| random_look())), ("Inverti colori", Act::Cmd("invert"))],
    palettes,
    pal_random,
    builtin,
    file: "lava-preset.json",
    format: "Gaia-Lava-1",
};

// ---------- palette ----------
/// le palette della pagina: nome, cinque colori
pub fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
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
pub fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    vec![hsl(h, 0.9, r(0.15, 0.6)), hsl(h + r(90.0, 170.0), 1.0, 0.52), hsl(h + r(40.0, 90.0), 1.0, r(0.15, 0.35)), hsl(h + r(180.0, 260.0), 1.0, 0.55), hsl(h - r(20.0, 60.0), 1.0, 0.3)]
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
mod tests {
    use super::*;
    use crate::pagina::{pal_shuffle, TEST_DIR};

    #[test]
    fn tabella_come_il_motore() {
        let p = &PAGINA;
        let k = |key: &str| LAVA.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.clean(k("inv"), 1.6), p.clean(k("vel"), 9.0), p.clean(k("deriva"), -0.12345)), (2.0, 3.0, -0.123));
        assert_eq!(p.text(k("dkick"), 7.0), "Bolla nuova");
        assert_eq!(p.text(k("res"), 1.0), "720");
        assert_eq!(palettes().len(), 21);
        assert_eq!(palettes()[1].1, ["#800000", "#ff0000", "#0f0000", "#c70000", "#330000"].map(String::from));
        assert_eq!(p.pal_next(&palettes()[20].1), palettes()[0].1);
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
        let g = &PAGINA;
        let m = g.get("Magma").unwrap();
        assert_eq!((m["vel"].as_f64(), m["spinta"].as_f64(), m["col"][1].as_str(), m["colB"][0].as_str()), (Some(0.7), Some(3.6), Some("#ff7a00"), Some(COL_B[0])));
        assert!(m.get("abass").is_none() && m.get("res").is_none() && m.get("dis").is_none());
        // file esportato dalla pagina: nome -> P (con audio e cose che il motore non ha)
        let page = json!({ "Mio": { "vel": 2, "col": ["#000000", "#111111", "#222222", "#333333", "#444444"], "abass": 0.9, "dbass": 7, "skick": 0.5, "rilievo": 3 },
                           "Corrente": { "spinta": 5 }, "Lava normale": { "grana": 1 } });
        assert_eq!(g.import(&page.to_string()).unwrap(), 3);
        let p = g.get("Mio").unwrap();
        assert_eq!((p["vel"].as_f64(), p["rilievo"].as_f64(), p["col"][4].as_str()), (Some(2.0), Some(3.0), Some("#444444")));
        assert!(p.get("abass").is_none() && p.get("skick").is_none());
        assert_eq!(g.get("Lava normale (importato)").unwrap()["grana"].as_f64(), Some(1.0));
        g.save("Altro", &json!({ "pquant": 0.5, "akick": 1, "colB": ["#ffffff"] })).unwrap();
        let a = g.get("Altro").unwrap();
        assert_eq!((a["pquant"].as_f64(), a["colB"][0].as_str(), a["colB"][1].as_str()), (Some(0.5), Some("#ffffff"), Some(COL_B[1])));
        assert!(g.save("Magma", &json!({})).is_err());
        assert!(g.delete("Magma").is_err());
        g.delete("Mio").unwrap();
        assert!(!g.names().contains(&"Mio".to_string()));
        assert!(g.import(r#"{"format":"Creste-1"}"#).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
