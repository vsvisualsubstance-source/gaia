//! Tessuto Spectra (28/12/2026): il generatore "spectra2" del motore (video-engine/src/spectra2.rs, la pagina "Tessuto
//! Spectra" della Regia web v56). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.

use crate::linee::q;
use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use std::sync::Mutex;
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const SPECTRA2: [Par; 58] = [
    ("grig", "Griglia", 0.0, 9.0, 0.0, "grig"),
    ("vista", "Schermata singola", 0.0, 12.0, 2.0, "vista"),
    ("vari", "Variante", 0.0, 3.0, 0.0, "vari"),
    ("seme", "Combinazione delle varianti nella griglia", 0.0, 99.0, 0.0, "n"),
    ("gap", "Spazio tra i riquadri", 0.0, 6.0, 1.2, "%"),
    ("dis3", "Dissolvenza ai cambi", 0.0, 4.0, 0.5, "s"),
    ("q1", "Riquadro 1", 0.0, 12.0, 2.0, "q1"),
    ("q2", "Riquadro 2", 0.0, 12.0, 6.0, "q2"),
    ("q3", "Riquadro 3", 0.0, 12.0, 0.0, "q3"),
    ("q4", "Riquadro 4", 0.0, 12.0, 3.0, "q4"),
    ("q5", "Riquadro 5", 0.0, 12.0, 4.0, "q5"),
    ("q6", "Riquadro 6", 0.0, 12.0, 5.0, "q6"),
    ("q7", "Riquadro 7", 0.0, 12.0, 1.0, "q7"),
    ("q8", "Riquadro 8", 0.0, 12.0, 8.0, "q8"),
    ("q9", "Riquadro 9", 0.0, 12.0, 11.0, "q9"),
    ("pend", "Spinta agli alti", 0.0, 9.0, 2.5, "dB/ott"),
    ("equi", "Equilibrio tra le bande", 0.0, 1.0, 0.55, ""),
    ("dina", "Gamma dinamica", 20.0, 90.0, 46.0, "dB"),
    ("amp", "Altezza", 0.3, 3.0, 1.0, "×"),
    ("sala", "Scala automatica", 0.0, 1.0, 1.0, "sala"),
    ("cad", "Caduta", 0.3, 8.0, 2.6, ""),
    ("lisc", "Lisciatura", 0.0, 1.0, 0.3, ""),
    ("fmin", "Frequenza minima", 20.0, 200.0, 32.0, "Hz"),
    ("fmax", "Frequenza massima", 4000.0, 20000.0, 15000.0, "Hz"),
    ("zoom", "Zoom", 0.5, 3.0, 1.0, "×"),
    ("dett", "Dettaglio", 0.2, 2.0, 1.0, "×"),
    ("mem", "Memoria", 0.2, 2.0, 1.0, "×"),
    ("fvel", "Scorrimento", 0.1, 4.0, 1.0, "×"),
    ("pros", "Prospettiva", 0.0, 2.0, 1.0, ""),
    ("giroF", "Rotazione", -2.0, 2.0, 0.2, ""),
    ("spec", "Specchio", 0.0, 3.0, 0.0, "spec"),
    ("fasm", "Fase: lettura", 0.0, 2.0, 0.0, "fasm"),
    ("spe", "Spessore", 0.3, 5.0, 1.2, "×"),
    ("riem", "Riempimento", 0.0, 1.0, 0.5, ""),
    ("lumi", "Luminosità", 0.2, 2.0, 1.0, ""),
    ("con", "Contrasto", 0.4, 2.5, 1.25, ""),
    ("bag", "Bagliore", 0.0, 1.5, 0.18, ""),
    ("scia", "Scia", 0.0, 0.97, 0.0, ""),
    ("grl", "Griglia di misura", 0.0, 1.0, 0.35, ""),
    ("etd", "Grandezza delle scritte", 0.5, 3.0, 1.0, "×"),
    ("inv", "Inversione", 0.0, 1.0, 0.0, "inv"),
    ("tinta", "Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Giro tinta automatico", 0.0, 90.0, 0.0, "°/s"),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("vrate", "Velocità generale", 0.05, 4.0, 1.0, "×"),
    ("setic", "Scritte", 0.0, 1.0, 1.0, "setic"),
    ("sgrid", "Misura", 0.0, 1.0, 1.0, "sgrid"),
    ("spicc", "Picchi", 0.0, 1.0, 1.0, "spicc"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 12.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 12.0, 0.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 12.0, 4.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 12.0, 2.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 2.0, "res"),
];
pub const TARGETS: [&str; 13] = ["Nessuno", "Altezza", "Luminosità", "Spessore", "Bagliore", "Zoom", "Scossa", "Scorrimento", "Rotazione", "Scia", "Rotazione tinta", "Mix palette A / B", "Inversione colore"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "grig" => &["Schermata singola", "4 · due per due", "6 · tre per due", "4 · una grande e tre a lato", "4 · fascia larga e tre sotto", "3 · colonne", "4 · strisce", "5 · mosaico", "5 · centro e angoli", "9 · tre per tre"],
        "vista" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "vari" => &["A", "B", "C", "D"],
        "q1" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "q2" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "q3" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "q4" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "q5" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "q6" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "q7" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "q8" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "q9" => &["Spettrogramma", "Cascata", "Spettro", "Oscilloscopio", "Barre", "Radiale", "Fase", "Bande nel tempo", "Matrice", "Livello", "Strumenti", "Anelli", "Orbita"],
        "sala" => &["No", "Sì"],
        "spec" => &["No", "Orizzontale", "Verticale", "Quattro parti"],
        "fasm" => &["Automatica", "Stereo", "Ritardo"],
        "inv" => &["Nessuna", "Colori complementari"],
        "setic" => &["No", "Sì"],
        "sgrid" => &["No", "Sì"],
        "spicc" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "spectra2",
    title: "Tessuto Spectra",
    note: "Strumenti che leggono il suono: spettro, cascata, oscilloscopio, fase e altri, da soli o in una griglia. L'audio è quello scelto in Audio, in stereo se la sorgente lo è.",
    par: &SPECTRA2,
    scelte,
    cols: &["Fondo", "Basso", "Medio", "Alto", "Accento"],
    col_a: &["#000000", "#0b3a6e", "#19a6d9", "#bdeefc", "#ff7a3c"],
    col_b: &["#000000", "#5a1e06", "#e07a12", "#ffd99a", "#38c8b0"],
    testi: &[],
    fissi: &["setic", "sgrid", "spicc", "vrate"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Casuale schermata", Act::Caso(caso_schermata)),
        ("Casuale griglia", Act::Caso(caso_griglia)),
        ("Schermata successiva", Act::Metti(|o| json!({ "grig": 0.0, "vista": (num(o, "vista") + 1.0) % 13.0 }))),
        ("Griglia successiva", Act::Metti(|o| json!({ "grig": 1.0 + num(o, "grig") % 9.0 }))),
        ("Variante successiva", Act::Metti(variante)),
        ("Riparti da zero", Act::Cmd("riparti")),
        ("Inverti colori", Act::Metti(|o| json!({ "inv": if num(o, "inv") > 0.0 { 0.0 } else { 1.0 } }))),
    ],
    palettes,
    pal_random,
    builtin,
    file: "spectra2-preset.json",
    format: "Gaia-Spectra-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = SPECTRA2.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
/// valori nei limiti della tabella, interi dove servono
fn fine(o: Map<String, Value>) -> Value {
    Value::Object(o.into_iter().map(|(k, v)| {
        let v = match (SPECTRA2.iter().find(|f| f.0 == k), v.as_f64()) {
            (Some(f), Some(x)) => { let x = x.clamp(f.2, f.3); json!(if f.5 == "n" || !scelte(f.5).is_empty() { x.round() } else { (x * 1000.0).round() / 1000.0 }) }
            _ => v,
        };
        (k, v)
    }).collect())
}
fn metti(o: &mut Map<String, Value>, v: &[(&str, f64)]) { for (k, x) in v { o.insert(k.to_string(), json!(x)); } }
fn dado(n: usize) -> usize { ((rnd() * n as f64) as usize).min(n - 1) }
fn un(a: &[f64]) -> f64 { a[dado(a.len())] }

/// proporzioni (larghezza / altezza, in frazioni) dei riquadri di ogni griglia della pagina
const RIQUADRI: [&[f64]; 10] = [
    &[1.0], // Schermata singola
    &[1.0, 1.0, 1.0, 1.0], // 4 · due per due
    &[0.6667, 0.6667, 0.6667, 0.6667, 0.6667, 0.6667], // 6 · tre per due
    &[0.68, 0.96, 0.96, 0.96], // 4 · una grande e tre a lato
    &[1.7241, 0.7937, 0.7937, 0.7937], // 4 · fascia larga e tre sotto
    &[0.3333, 0.3333, 0.3333], // 3 · colonne
    &[4.0, 4.0, 4.0, 4.0], // 4 · strisce
    &[0.6129, 1.7222, 0.5313, 0.4375, 1.0], // 5 · mosaico
    &[0.48, 0.52, 0.52, 0.52, 0.52], // 5 · centro e angoli
    &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0], // 9 · tre per tre
];
const TONDE: [usize; 5] = [5, 6, 10, 11, 12];

/// nella griglia cambia la combinazione, da sola la variante A B C D
fn variante(o: &Value) -> Value {
    if num(o, "grig") > 0.0 { json!({ "seme": 1.0 + (num(o, "seme") + 1.0) % 99.0 }) } else { json!({ "vari": (num(o, "vari") + 1.0) % 4.0 }) }
}
/// cambia solo il disegno, mai la lettura del suono: frequenze, dinamica e spinta restano come sono tarate
fn forma(o: &mut Map<String, Value>) {
    metti(o, &[
        ("dett", r(0.6, 1.6)), ("mem", r(0.5, 1.6)), ("fvel", r(0.5, 1.8)), ("pros", r(0.5, 1.6)), ("giroF", r(-0.7, 0.7)), ("spe", r(0.7, 2.2)), ("riem", r(0.1, 1.0)),
        ("bag", r(0.05, 0.4)), ("zoom", 1.0), ("spec", 0.0), ("scia", 0.0), ("con", r(1.05, 1.5)), ("fasm", 0.0),
    ]);
}
/// "Cambia fantasia": un'altra vista a tutto schermo; le ultime cinque non tornano subito
fn caso_schermata(ora: &Value) -> Value {
    static ULTIME: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    let mut u = ULTIME.lock().unwrap_or_else(|e| e.into_inner());
    let v = loop {
        let v = dado(13);
        if !(v == num(ora, "vista") as usize && num(ora, "grig") == 0.0 || u.contains(&v) || v == 10 && q(0.6)) { break v; }
    };
    u.push(v);
    if u.len() > 5 { u.remove(0); }
    let mut o = Map::new();
    forma(&mut o);
    metti(&mut o, &[("grig", 0.0), ("vista", v as f64), ("vari", dado(4) as f64)]);
    if [5, 6, 11, 12].contains(&v) {
        if q(0.5) { metti(&mut o, &[("scia", r(0.3, 0.8))]); }
        metti(&mut o, &[("zoom", r(0.95, 1.35))]);
    }
    if [1, 2, 3, 7].contains(&v) && q(0.3) { metti(&mut o, &[("spec", 1.0 + dado(3) as f64)]); }
    fine(o)
}
/// "Cambia tutto": un'altra griglia, altri riquadri, altre varianti e altri colori
fn caso_griglia(ora: &Value) -> Value {
    let g = loop {
        let g = 1 + dado(RIQUADRI.len() - 1);
        if g != num(ora, "grig") as usize { break g; }
    };
    let mut o = Map::new();
    forma(&mut o);
    let mut l: Vec<usize> = (0..13).collect();
    for i in (1..l.len()).rev() { l.swap(i, dado(i + 1)); }
    // nei riquadri molto larghi niente figure tonde, in quelli stretti niente tracce nel tempo, se si puo'
    for (i, larg) in RIQUADRI[g].iter().enumerate() {
        let j = l.iter().position(|v| if *larg > 1.9 { !TONDE.contains(v) } else if *larg < 0.6 { ![3, 9].contains(v) } else { true }).unwrap_or(0);
        o.insert(format!("q{}", i + 1), json!(l.remove(j) as f64));
    }
    metti(&mut o, &[("grig", g as f64), ("seme", 1.0 + dado(98) as f64), ("gap", un(&[0.0, 0.6, 1.2, 1.2, 2.4]))]);
    let mut p = palettes();
    o.insert("col".into(), json!(if q(0.5) { pal_random() } else { p.swap_remove(dado(p.len())).1 }));
    fine(o)
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let (h, s) = (r(0.0, 360.0), r(0.45, 1.0));
    vec!["#000000".into(), hsl(h + r(-30.0, 30.0), s * 0.9, r(0.2, 0.3)), hsl(h, s, r(0.5, 0.62)), hsl(h + r(-25.0, 45.0), 0.9, r(0.85, 0.93)), hsl(h + r(130.0, 220.0), 0.9, r(0.52, 0.62))]
}

/// le palette della pagina
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Ghiaccio", p(["#000000", "#0b3a6e", "#19a6d9", "#bdeefc", "#ff7a3c"])),
        ("Ambra", p(["#000000", "#5a1e06", "#e07a12", "#ffd99a", "#38c8b0"])),
        ("Fosforo", p(["#000000", "#0b4a1f", "#2fd06b", "#c8f7d6", "#f0c828"])),
        ("Magma", p(["#000000", "#3b0f5e", "#b7356b", "#fbb98a", "#40b8ff"])),
        ("Spettrale", p(["#000000", "#1c28b0", "#20c07a", "#f0d040", "#ff4a3d"])),
        ("Viola e lime", p(["#000000", "#3a1a78", "#9a62e8", "#e8d8ff", "#b8e028"])),
        ("Rosa e petrolio", p(["#000000", "#7a1858", "#f0509a", "#ffd4e6", "#28b4a0"])),
        ("Cinabro", p(["#000000", "#6a120c", "#f04a28", "#ffd0b0", "#189a96"])),
        ("Oro", p(["#000000", "#5a340c", "#d89a30", "#fff0c0", "#2888c8"])),
        ("Verderame", p(["#000000", "#14504c", "#58b8a4", "#dcfff4", "#d83c78"])),
        ("Argento", p(["#000000", "#30363c", "#98a4ac", "#f4f8fa", "#e83c28"])),
        ("Blu notte", p(["#000208", "#122878", "#4a7cff", "#d6e4ff", "#ff7828"])),
        ("Bianco e nero", p(["#000000", "#404040", "#a8a8a8", "#ffffff", "#ffffff"])),
        ("RGB", p(["#000000", "#0a28e0", "#00d860", "#f0fff4", "#ff0050"])),
    ]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Laboratorio", json!({"grig":2,"q1":0,"q2":1,"q3":2,"q4":3,"q5":4,"q6":6,"seme":0})),
        ("Spettro pulito", json!({"vista":2,"vari":0})),
        ("Orizzonte", json!({"vista":1,"vari":0,"pros":1,"dett":1.1,"riem":0.9,"col":["#000000","#26343c","#9cb4c0","#ffffff","#e83c28"]})),
        ("Fase", json!({"vista":6,"vari":0,"scia":0.55,"bag":0.4})),
        ("Occhio", json!({"vista":11,"vari":1,"giroF":0.4,"col":["#000000","#5a0e3c","#e0307a","#ffc4dc","#28d0c0"]})),
        ("Regia larga", json!({"grig":4,"q1":0,"q2":3,"q3":6,"q4":4})),
        ("Un grande e tre", json!({"grig":3,"q1":5,"q2":3,"q3":9,"q4":8,"col":["#000000","#0b4a1f","#2fd06b","#c8f7d6","#f0c828"]})),
        ("Mosaico", json!({"grig":7,"q1":6,"q2":1,"q3":11,"q4":8,"q5":3,"seme":4,"col":["#000000","#3b0f5e","#b7356b","#fbb98a","#40b8ff"]})),
        ("Colonne", json!({"grig":5,"q1":4,"q2":0,"q3":8,"seme":2,"col":["#000000","#5a1e06","#e07a12","#ffd99a","#38c8b0"]})),
        ("Quattro strisce", json!({"grig":6,"q1":3,"q2":9,"q3":0,"q4":7,"seme":1})),
        ("Altare", json!({"grig":8,"q1":12,"q2":4,"q3":4,"q4":8,"q5":8,"seme":3,"col":["#000000","#38240e","#b08a3c","#fff0c4","#c02848"]})),
        ("Nove quadri", json!({"grig":9,"seme":7})),
        ("Bianco e nero", json!({"vista":3,"vari":3,"col":["#000000","#404040","#a8a8a8","#ffffff","#ffffff"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 13, (p.palettes)().len()), (true, 14));
        // ogni valore dei preset sta nella tabella e nei suoi limiti
        for (n, v) in builtin() {
            for (k, x) in v.as_object().unwrap() {
                if k.starts_with("col") { continue; }
                let f = SPECTRA2.iter().find(|f| f.0 == k).unwrap_or_else(|| panic!("{n}: {k}"));
                assert!((f.2..=f.3).contains(&x.as_f64().unwrap()), "{n}: {k} {x}");
            }
        }
        assert_eq!(pal_random().len(), 5);
        for _ in 0..300 {
            let a = caso_griglia(&json!({ "grig": 4 }));
            let g = a["grig"].as_f64().unwrap() as usize;
            let mut qq: Vec<i64> = (1..=RIQUADRI[g].len()).map(|i| a[format!("q{i}")].as_f64().unwrap() as i64).collect();
            qq.sort();
            qq.dedup();
            assert!(g != 4 && g > 0 && qq.len() == RIQUADRI[g].len() && a["col"].as_array().unwrap().len() == 5, "{a}");
            let b = caso_schermata(&json!({ "vista": 3 }));
            // la taratura della lettura e le spunte non si toccano
            assert!(b["grig"] == 0.0 && b["vista"] != 3.0 && ["pend", "dina", "fmin", "amp", "setic", "vrate", "col"].iter().all(|k| b.get(k).is_none()), "{b}");
        }
        assert_eq!((variante(&json!({ "vari": 3 })), variante(&json!({ "grig": 2, "seme": 0 }))), (json!({ "vari": 0.0 }), json!({ "seme": 2.0 })));
        let k = |key: &str| SPECTRA2.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("vista"), 12.0), p.text(k("fmax"), 15000.0), p.text(k("dina"), 46.0)), ("Orbita".into(), "15000 Hz".into(), "46 dB".into()));
    }
}
