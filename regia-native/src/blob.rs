//! Tessuto Blob (28/12/2026): il generatore "blob" del motore (video-engine/src/blob.rs, la pagina "Tessuto
//! Blob" della Regia web v56). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.

use crate::linee::q;
use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const BLOB: [Par; 63] = [
    ("can", "Guarda", 0.0, 16.0, 0.0, "can"),
    ("modo", "Modalità", 0.0, 1.0, 0.0, "modo"),
    ("vista", "Vista", 0.0, 2.0, 0.0, "vista"),
    ("dh", "Altezza rilevamento", 144.0, 720.0, 288.0, "px"),
    ("ogni", "Rileva ogni N frame", 1.0, 4.0, 1.0, "n"),
    ("blur", "Sfocatura", 0.0, 31.0, 9.0, "px"),
    ("blk", "Blocco adattivo", 3.0, 301.0, 151.0, "px"),
    ("adc", "Offset adattivo", -20.0, 20.0, 6.0, ""),
    ("forme", "Forme", 0.0, 1.0, 1.0, "forme"),
    ("morph", "Pulizia", 0.0, 25.0, 7.0, "px"),
    ("msens", "Soglia movimento", 2.0, 120.0, 24.0, "n"),
    ("mmem", "Memoria dello sfondo", 0.2, 20.0, 3.0, "s"),
    ("amin", "Area minima", 0.0, 0.01, 0.0006, "4"),
    ("amax", "Area massima", 0.001, 0.5, 0.03, "4"),
    ("maxb", "Numero massimo di blob", 1.0, 200.0, 40.0, "n"),
    ("match", "Raggio di aggancio", 0.005, 0.3, 0.06, "3"),
    ("miss", "Frame di tolleranza", 0.0, 120.0, 8.0, "n"),
    ("minage", "Età minima per disegnare", 0.0, 60.0, 2.0, "n"),
    ("smooth", "Smorzamento", 0.0, 0.99, 0.5, ""),
    ("dim", "Scurisci video", 0.0, 1.0, 0.35, ""),
    ("vlum", "Luminosità", 0.2, 2.0, 1.0, ""),
    ("vsat", "Saturazione", 0.0, 2.0, 1.0, ""),
    ("vcon", "Contrasto", 0.5, 2.0, 1.0, ""),
    ("spec", "Specchia", 0.0, 3.0, 0.0, "spec"),
    ("spt", "Punti", 0.0, 4.0, 1.0, "spt"),
    ("prag", "Raggio", 1.0, 40.0, 6.0, "px"),
    ("parea", "Scala con l’area", 0.0, 1.0, 0.5, ""),
    ("sbox", "Riquadri", 0.0, 4.0, 1.0, "sbox"),
    ("bpad", "Margine", 0.0, 40.0, 4.0, "px"),
    ("clen", "Lunghezza degli angoli", 0.05, 0.5, 0.3, ""),
    ("slin", "Linee", 0.0, 3.0, 1.0, "slin"),
    ("ldist", "Distanza massima", 0.0, 1.0, 0.569, ""),
    ("lmax", "Linee per blob", 1.0, 10.0, 3.0, "n"),
    ("lfade", "Sfumano con la lunghezza", 0.0, 1.0, 0.0, ""),
    ("stxt", "Etichette", 0.0, 4.0, 2.0, "stxt"),
    ("fsz", "Dimensione", 6.0, 40.0, 11.0, "px"),
    ("toff", "Distanza dal blob", 0.0, 40.0, 10.0, "px"),
    ("lead", "Linea guida", 0.0, 1.0, 1.0, "lead"),
    ("sctr", "Contatore", 0.0, 4.0, 1.0, "sctr"),
    ("sgra", "Grafico nel contatore", 0.0, 1.0, 1.0, "sgra"),
    ("sgrid", "Griglia dati", 0.0, 3.0, 0.0, "sgrid"),
    ("gmax", "Righe della griglia", 4.0, 40.0, 16.0, "n"),
    ("th", "Spessore", 0.5, 8.0, 1.2, ""),
    ("alfa", "Opacità della grafica", 0.05, 1.0, 1.0, ""),
    ("bsz", "Dimensione dei blob", 0.3, 4.0, 1.0, "×"),
    ("scia", "Scia", 0.0, 0.97, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.0, ""),
    ("sep", "Separazione RGB", 0.0, 30.0, 0.0, "px"),
    ("zoom", "Zoom", 1.0, 3.0, 1.0, "×"),
    ("inv", "Inversione", 0.0, 1.0, 0.0, "inv"),
    ("tinta", "Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Giro tinta automatico", 0.0, 60.0, 0.0, "°/s"),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 17.0, 4.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 17.0, 13.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 17.0, 5.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 17.0, 1.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 3.0, "res"),
];
pub const TARGETS: [&str; 18] = ["Nessuno", "Dimensione dei blob", "Raggio dei punti", "Spessore", "Distanza delle linee", "Opacità della grafica", "Luminosità del video", "Scurisci video", "Zoom", "Scossa", "Scia", "Bagliore", "Separazione RGB", "Rotazione tinta", "Mix palette A / B", "Inversione colore", "Soglia di rilevamento", "Dimensione dei testi"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "modo" => &["Contorni (incrostazioni)", "Movimento"],
        "vista" => &["Video", "Maschera", "Video e maschera"],
        "forme" => &["Scure su fondo chiaro", "Chiare su fondo scuro"],
        "spec" => &["No", "Orizzontale", "Verticale", "Entrambi"],
        "spt" => &["Spenti", "Cerchi", "Pieni", "Croci", "Mirini"],
        "sbox" => &["Spenti", "Interi", "Solo angoli", "Ellissi", "Tratteggiati"],
        "slin" => &["Spente", "Tra vicini", "Catena per ID", "Verso il centro"],
        "stxt" => &["Spente", "ID", "ID e area", "ID e coordinate", "ID, età e velocità"],
        "lead" => &["No", "Sì"],
        "sctr" => &["Spento", "In basso a destra", "In basso a sinistra", "In alto a destra", "In alto a sinistra"],
        "sgra" => &["No", "Sì"],
        "sgrid" => &["Spenta", "In basso a sinistra", "In alto a sinistra", "In alto a destra"],
        "inv" => &["Nessuna", "Colori complementari"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        "can" => &["Master (senza Blob)", "CH1", "CH2", "CH3", "CH4", "CH5", "CH6", "CH7", "CH8", "CH9", "CH10", "CH11", "CH12", "CH13", "CH14", "CH15", "CH16"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "blob",
    title: "Tessuto Blob",
    note: "Trova le macchie negli altri canali, le numera e ci disegna sopra. In Guarda si sceglie il master (tutti i canali in onda tranne i Blob) o un solo canale, anche col fader giù. Il canale del Blob copre quello che ha sotto: mettilo sopra gli altri. L'audio è quello scelto in Audio.",
    par: &BLOB,
    scelte,
    cols: &["Punti", "Riquadri", "Linee", "Testi", "Contatore"],
    col_a: &["#f2efe6", "#33f2bf", "#ff2a2a", "#ffffff", "#33f2bf"],
    col_b: &["#46f0e2", "#ff2a3c", "#2ab8b0", "#e4e0f2", "#ff2a3c"],
    testi: &[],
    fissi: &["can"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Azzera ID", Act::Cmd("azzera")),
        ("Casuale", Act::Caso(caso)),
        ("Casuale stessa fantasia", Act::Caso(caso_stesso)),
        ("Contorni / Movimento", Act::Metti(|o| json!({ "modo": if num(o, "modo") > 0.0 { 0.0 } else { 1.0 } }))),
        ("Maschera sì/no", Act::Metti(|o| json!({ "vista": if num(o, "vista") > 0.0 { 0.0 } else { 1.0 } }))),
        ("Inverti colori", Act::Metti(|o| json!({ "inv": if num(o, "inv") > 0.0 { 0.0 } else { 1.0 } }))),
    ],
    palettes,
    pal_random,
    builtin,
    file: "blob-preset.json",
    format: "Gaia-Blob-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = BLOB.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
/// valori nei limiti della tabella, interi dove servono
fn fine(o: Map<String, Value>) -> Value {
    Value::Object(o.into_iter().map(|(k, v)| {
        let v = match (BLOB.iter().find(|f| f.0 == k), v.as_f64()) {
            (Some(f), Some(x)) => { let x = x.clamp(f.2, f.3); json!(if f.5 == "n" || !scelte(f.5).is_empty() { x.round() } else { (x * 1000.0).round() / 1000.0 }) }
            _ => v,
        };
        (k, v)
    }).collect())
}
fn metti(o: &mut Map<String, Value>, v: &[(&str, f64)]) { for (k, x) in v { o.insert(k.to_string(), json!(x)); } }
fn un(a: &[f64]) -> f64 { a[((rnd() * a.len() as f64) as usize).min(a.len() - 1)] }
fn se(p: f64, a: f64, b: f64) -> f64 { if q(p) { r(a, b) } else { 0.0 } }

/// "Casuale" della pagina: un preset e sopra la grafica estratta a caso, con una palette nuova
fn caso(_ora: &Value) -> Value {
    let p = builtin();
    let mut o = p[(rnd() * p.len() as f64) as usize].1.as_object().unwrap().clone();
    metti(&mut o, &[
        ("spt", un(&[0.0, 1.0, 1.0, 2.0, 3.0, 4.0])), ("sbox", un(&[0.0, 1.0, 1.0, 2.0, 3.0, 4.0])), ("slin", un(&[0.0, 1.0, 1.0, 2.0, 3.0])), ("stxt", un(&[0.0, 1.0, 2.0, 2.0, 3.0, 4.0])), ("sctr", un(&[0.0, 1.0, 1.0, 2.0, 3.0])),
        ("sgrid", if q(0.2) { un(&[1.0, 2.0, 3.0]) } else { 0.0 }), ("prag", r(2.0, 12.0)), ("bpad", r(0.0, 12.0)), ("ldist", r(0.15, 0.6)), ("lmax", r(1.0, 5.0)), ("th", r(0.7, 2.4)), ("dim", r(0.3, 0.7)), ("vsat", if q(0.25) { 0.0 } else { r(0.6, 1.3) }),
        ("scia", se(0.2, 0.6, 0.9)), ("bag", se(0.3, 0.2, 1.0)), ("sep", se(0.3, 2.0, 10.0)), ("parea", r(0.0, 1.0)),
    ]);
    o.insert("col".into(), json!(pal_random()));
    fine(o)
}
/// casuale dentro la modalita' in uso: cambia solo la grafica
fn caso_stesso(ora: &Value) -> Value {
    let l: Vec<Value> = builtin().into_iter().map(|p| p.1).filter(|p| num(p, "modo") == num(ora, "modo")).collect();
    let b = &l[(rnd() * l.len() as f64) as usize];
    let mut o = Map::new();
    for k in ["spt", "prag", "parea", "sbox", "bpad", "clen", "slin", "ldist", "lmax", "lfade", "stxt", "fsz", "toff", "lead", "sctr", "sgra", "sgrid", "gmax", "th", "alfa", "bsz", "scia", "bag", "sep", "zoom"] { o.insert(k.into(), json!(num(b, k))); }
    if b["col"].is_array() { o.insert("col".into(), b["col"].clone()); }
    metti(&mut o, &[("prag", num(b, "prag") * r(0.6, 1.6)), ("bpad", r(0.0, 10.0)), ("clen", r(0.15, 0.4)), ("ldist", num(b, "ldist") * r(0.6, 1.4)), ("lmax", r(1.0, 5.0)), ("lfade", se(0.4, 0.3, 1.0)), ("th", r(0.7, 2.2)), ("parea", r(0.0, 1.0)), ("toff", r(4.0, 18.0))]);
    if q(0.35) { metti(&mut o, &[("spt", un(&[1.0, 2.0, 3.0, 4.0]))]); }
    if q(0.35) { metti(&mut o, &[("sbox", un(&[0.0, 1.0, 2.0, 3.0, 4.0]))]); }
    if q(0.3) { metti(&mut o, &[("slin", un(&[0.0, 1.0, 2.0, 3.0]))]); }
    if q(0.3) { metti(&mut o, &[("stxt", un(&[0.0, 1.0, 2.0, 3.0, 4.0]))]); }
    fine(o)
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    let a = hsl(h, 1.0, 0.6);
    vec![a.clone(), hsl(h + r(40.0, 200.0), 1.0, 0.55), hsl(h + r(140.0, 260.0), 1.0, 0.52), hsl(h, 0.6, 0.85), a]
}

/// le palette della pagina
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Bianco e verde", p(["#f2efe6", "#33f2bf", "#ff2a2a", "#ffffff", "#33f2bf"])),
        ("Ciano e rosso", p(["#46f0e2", "#ff2a3c", "#2ab8b0", "#e4e0f2", "#ff2a3c"])),
        ("Rosso", p(["#ff2a2a", "#ff2a2a", "#ff2a2a", "#ffb0a0", "#ff2a2a"])),
        ("Verde laboratorio", p(["#e4e0f2", "#62e08a", "#62e08a", "#e4e0f2", "#62e08a"])),
        ("Giallo", p(["#ffffff", "#ffd000", "#ff2a2a", "#ffd000", "#ffd000"])),
        ("RGB", p(["#00ff60", "#ff00a0", "#0060ff", "#e4e0f2", "#ff00a0"])),
        ("CMY", p(["#00ffff", "#ff00ff", "#ffff00", "#e4e0f2", "#ff00ff"])),
        ("Magma", p(["#ff5a00", "#ffc000", "#ff2400", "#ffe080", "#ff5a00"])),
        ("Abisso", p(["#00c8ff", "#40ffd0", "#3c50ff", "#c0f0ff", "#40ffd0"])),
        ("Acido", p(["#c8ff00", "#ff00a0", "#ff5a00", "#e8ffa0", "#c8ff00"])),
        ("Tramonto", p(["#ff1478", "#ff8200", "#0050c8", "#ffc0d8", "#ff8200"])),
        ("Petrolio", p(["#00dc8c", "#ffaa00", "#e600aa", "#c0ffe0", "#ffaa00"])),
        ("Oro e notte", p(["#ffaa00", "#ffe080", "#7040ff", "#ffe080", "#ffaa00"])),
        ("Corallo", p(["#ff5028", "#ffb400", "#00aabe", "#ffd0c0", "#ffb400"])),
    ]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Incrostazioni", json!({})),
        ("Solo angoli", json!({"sbox":2,"clen":0.25,"spt":4,"prag":5,"slin":0,"stxt":1,"dim":0.5,"col":["#ffffff","#ffd000","#ff2a2a","#ffd000","#ffd000"]})),
        ("Rete rossa", json!({"slin":1,"ldist":0.35,"lmax":4,"th":1,"sbox":0,"spt":2,"prag":2.5,"parea":0.7,"stxt":0,"sctr":0,"dim":0.55,"col":["#ff2a2a","#ff2a2a","#ff2a2a","#ffb0a0","#ff2a2a"]})),
        ("Scheda scientifica", json!({"sgrid":1,"stxt":3,"sbox":2,"slin":0,"spt":3,"dim":0.6,"vsat":0,"col":["#e4e0f2","#62e08a","#62e08a","#e4e0f2","#62e08a"]})),
        ("Costellazione", json!({"spt":2,"prag":2.5,"parea":0.8,"sbox":0,"slin":2,"ldist":0.25,"stxt":0,"sctr":0,"bag":0.8,"dim":0.65,"col":["#46f0e2","#2ab8b0","#2ab8b0","#46f0e2","#46f0e2"]})),
        ("Ellissi RGB", json!({"sbox":3,"bpad":8,"sep":6,"spt":0,"slin":1,"lmax":2,"stxt":0,"dim":0.5,"col":["#00ff60","#ff00a0","#0060ff","#ffffff","#ff00a0"]})),
        ("Movimento", json!({"modo":1,"morph":7,"amin":0.001,"amax":0.2,"maxb":24,"sbox":1,"slin":1,"stxt":1,"match":0.1})),
        ("Movimento a scia", json!({"modo":1,"morph":9,"amin":0.001,"amax":0.25,"maxb":24,"scia":0.88,"spt":2,"prag":4,"sbox":0,"slin":1,"stxt":0,"sctr":0,"match":0.12,"dim":0.6,"col":["#ff5000","#ffa000","#ff1478","#ffe080","#ff5000"]})),
        ("Movimento a mirini", json!({"modo":1,"morph":7,"amin":0.002,"amax":0.3,"maxb":16,"spt":4,"prag":12,"sbox":2,"slin":3,"stxt":4,"match":0.12,"dim":0.45})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 9, (p.palettes)().len()), (true, 14));
        // ogni valore dei preset sta nella tabella e nei suoi limiti
        for (n, v) in builtin() {
            for (k, x) in v.as_object().unwrap() {
                if k.starts_with("col") { continue; }
                let f = BLOB.iter().find(|f| f.0 == k).unwrap_or_else(|| panic!("{n}: {k}"));
                assert!((f.2..=f.3).contains(&x.as_f64().unwrap()), "{n}: {k} {x}");
            }
        }
        assert_eq!(pal_random().len(), 5);
        for _ in 0..300 {
            let a = caso(&json!({}));
            assert!(a["col"].as_array().unwrap().len() == 5 && a.get("can").is_none() && a["lmax"].as_f64().unwrap().fract() == 0.0, "{a}");
            let b = caso_stesso(&json!({ "modo": 1 }));
            assert!(b.get("modo").is_none() && b.get("can").is_none() && b.get("amin").is_none(), "{b}");
        }
        let k = |key: &str| BLOB.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("can"), 0.0), p.text(k("can"), 3.0), p.text(k("amin"), 0.0006), p.clean(k("amin"), 0.00061)), ("Master (senza Blob)".into(), "CH3".into(), "0.0006".into(), 0.00061));
    }
}
