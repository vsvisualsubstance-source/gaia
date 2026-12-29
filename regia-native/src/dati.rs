//! Tessuto Dati (29/12/2026): il generatore "dati" del motore (video-engine/src/dati.rs, la pagina "Tessuto
//! Dati" della Regia web v66). Tabella, preset e casuali della pagina; palette a caso e limiti sono in
//! trio.rs, il resto in pagina.rs.

use crate::linee::{q, se, un};
use crate::pagina::{r, rnd, Act, Pagina, Par};
use crate::trio::{metti, pal_random};
use serde_json::{json, Map, Value};

const FANTASIE: usize = 11;
/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const DATI: [Par; 72] = [
    ("fan", "Fantasia", 0.0, 10.0, 0.0, "fan"),
    ("quan", "Quantità", 0.2, 3.0, 1.0, "x"),
    ("sca", "Scala", 0.4, 3.0, 1.0, "x"),
    ("den", "Densità", 0.05, 1.0, 0.7, ""),
    ("sez", "Suddivisioni", 1.0, 16.0, 5.0, "n"),
    ("vsc", "Velocità dei dati", 0.0, 4.0, 1.0, ""),
    ("ordi", "Disordine", 0.0, 1.0, 0.2, ""),
    ("tes", "Testi e numeri", 0.0, 1.0, 0.5, ""),
    ("lin", "Linee", 0.0, 1.0, 0.6, ""),
    ("th", "Spessore delle linee", 0.4, 8.0, 1.4, ""),
    ("dim", "Dimensione dei punti", 0.3, 5.0, 1.0, ""),
    ("amp", "Ampiezza", 0.0, 3.0, 1.0, ""),
    ("pan", "Pannelli", 1.0, 12.0, 1.0, "n"),
    ("pav", "Disposizione", 0.0, 2.0, 0.0, "pav"),
    ("rit", "Ritardo tra i pannelli", 0.0, 1.0, 0.6, ""),
    ("sfal", "Sfasamento dei pannelli", 0.0, 1.0, 0.2, ""),
    ("scat", "Scatti", 0.0, 2.0, 1.0, "scat"),
    ("bat", "Tempo senza audio", 30.0, 180.0, 120.0, "bpm"),
    ("acc", "Cambio ogni", 0.0, 32.0, 8.0, "colpi"),
    ("snr", "Colpo di mezzo", 0.0, 3.0, 3.0, "snr"),
    ("imp", "Forza dello scatto", 0.0, 2.0, 1.0, ""),
    ("turb", "Turbolenza", 0.0, 2.0, 0.4, ""),
    ("nsca", "Scala della turbolenza", 0.3, 4.0, 1.0, ""),
    ("esp", "Esplosione", 0.0, 1.5, 0.0, ""),
    ("taglio", "Taglio a fette", 0.0, 1.0, 0.25, ""),
    ("vita", "Vita", 0.0, 2.0, 1.0, ""),
    ("gvel", "Velocità del giro", -60.0, 60.0, 6.0, "°/s"),
    ("inc", "Inclinazione", -90.0, 90.0, 12.0, "n"),
    ("camb", "Ricomincia ogni", 0.0, 180.0, 0.0, "s"),
    ("regia", "Quando ricomincia", 0.0, 1.0, 1.0, "regia"),
    ("dis3", "Dissolvenza senza mosh", 0.0, 4.0, 0.5, "s"),
    ("zoom", "Zoom", 0.4, 5.0, 1.0, "x"),
    ("avv", "Avvicinamento lento", 0.0, 2.0, 0.2, ""),
    ("rol", "Rollio", -180.0, 180.0, 0.0, "°"),
    ("cx", "Posizione orizzontale", -1.0, 1.0, 0.0, ""),
    ("cy", "Posizione verticale", -1.0, 1.0, 0.0, ""),
    ("spec", "Specchio", 0.0, 6.0, 0.0, "spec"),
    ("asse", "Asse dello specchio", -1.0, 1.0, 0.0, ""),
    ("ruo", "Rotazione dello specchio", -180.0, 180.0, 0.0, "°"),
    ("sci", "Scia", 0.0, 1.0, 0.2, ""),
    ("dof", "Sfocatura", 0.0, 2.0, 0.0, ""),
    ("mcon", "Mosh continuo", 0.0, 1.0, 0.0, ""),
    ("mdur", "Durata ai cambi", 0.2, 8.0, 0.8, "s"),
    ("mblo", "Dimensione dei blocchi", 4.0, 80.0, 16.0, ""),
    ("mvel", "Trascinamento", 0.0, 4.0, 1.2, ""),
    ("lumi", "Luminosità", 0.2, 2.5, 1.0, ""),
    ("con", "Contrasto", 0.6, 2.5, 1.0, ""),
    ("lim", "Limite dei bianchi", 0.0, 1.0, 0.9, ""),
    ("mac", "Bianchi solo sui fili", 0.0, 1.0, 1.0, ""),
    ("abe", "Aberrazione", 0.0, 12.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 1.5, 0.12, ""),
    ("gra", "Grana", 0.0, 1.0, 0.0, ""),
    ("vig", "Vignettatura", 0.0, 1.0, 0.0, ""),
    ("inv", "Colore · Inversione", 0.0, 1.0, 0.0, "inv"),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 90.0, 0.0, "°/s"),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.4, "s"),
    ("vrate", "Velocità generale", 0.05, 4.0, 1.0, "x"),
    ("sblur", "Sfocatura · Accesa", 0.0, 1.0, 1.0, "sino"),
    ("smosh", "Mosh · Acceso", 0.0, 1.0, 1.0, "sino"),
    ("srot", "Giro · Acceso", 0.0, 1.0, 1.0, "sino"),
    ("orto", "Orto (senza prospettiva)", 0.0, 1.0, 0.0, "sino"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 22.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 22.0, 5.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 22.0, 10.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 22.0, 4.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 23] = ["Nessuno", "Ampiezza", "Densità", "Velocità dei dati", "Esplosione", "Turbolenza", "Taglio a fette", "Disordine", "Spessore delle linee", "Dimensione dei punti", "Luminosità", "Sfasamento dei pannelli", "Scia", "Zoom", "Velocità del giro", "Scossa", "Sfocatura", "Mosh", "Aberrazione", "Bagliore", "Rotazione tinta", "Mix palette A / B", "Inversione colore"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "fan" => &["Codice", "Matrice", "Coordinate", "Onde", "Frammenti", "Eruzione", "Colate", "Sciame", "Fasci", "Telai", "Legami"],
        "pav" => &["Verticali", "Orizzontali", "Griglia"],
        "scat" => &["A tempo", "Sul kick", "Kick e tempo"],
        "snr" => &["Niente", "Cambia figura", "Rimescola i dati", "A turno"],
        "regia" => &["Stessa fantasia", "Fantasia diversa"],
        "spec" => &["No", "Orizzontale", "Verticale", "Quattro parti", "Caleidoscopio 6", "Caleidoscopio 8", "Caleidoscopio 12"],
        "inv" => &["Nessuna", "Colori complementari"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "dati",
    title: "Tessuto Dati",
    note: "Con l'audio il cambio di figura arriva ogni tanti kick, e a metà strada il colpo di mezzo (il motore non riconosce lo snare). L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale e qualità.",
    par: &DATI,
    scelte,
    cols: &["Sfondo", "Linee", "Due", "Tre", "Accento"],
    col_a: &["#000000", "#e8ecf4", "#5a6880", "#1a50ff", "#ff2a1a"],
    col_b: &["#000000", "#ff4a2a", "#a00a3c", "#ffb01f", "#00a8d8"],
    testi: &[],
    fissi: &["vrate", "sblur", "smosh", "srot", "orto"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Ricomincia", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stessa fantasia", Act::Caso(caso_forma)),
        ("Fantasia successiva", Act::Metti(|o| json!({ "fan": (num(o, "fan") as usize + 1) % FANTASIE, "restart": true }))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Pannelli successivi", Act::Metti(|o| {
            let n = [2.0, 3.0, 5.0, 7.0, 9.0, 12.0].into_iter().find(|x| *x > num(o, "pan")).unwrap_or(1.0);
            json!({ "pan": n })
        })),
        ("Scatto", Act::Cmd("scatto")),
        ("Cambia figura", Act::Cmd("accento")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "dati-preset.json",
    format: "Gaia-Dati-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = DATI.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
fn fine(o: Map<String, Value>) -> Value { crate::trio::fine(&DATI, scelte, o) }

/// segno e movimento a caso dentro una fantasia, senza toccare i colori
fn forma(o: &mut Map<String, Value>, fan: f64) {
    let f = fan as usize;
    let verso = un(&[1.0, -1.0]);
    metti(o, &[
        ("fan", fan), ("quan", r(0.6, 1.7)), ("sca", un(&[0.6, 0.8, 1.0, 1.0, 1.3, 1.7])), ("den", r(0.35, 1.0)), ("sez", un(&[2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 11.0, 14.0])), ("vsc", r(0.4, 2.2)), ("ordi", if q(0.5) { r(0.0, 0.3) } else { r(0.3, 0.9) }),
        ("tes", if q(0.2) { 0.0 } else { r(0.2, 0.9) }), ("lin", r(0.25, 1.0)), ("th", r(1.0, 2.2)), ("dim", r(0.7, 1.7)), ("amp", r(0.6, 1.8)),
        ("pan", if q(if (4..10).contains(&f) { 0.4 } else { 0.2 }) { un(&[2.0, 3.0, 3.0, 4.0, 5.0, 7.0, 9.0]) } else { 1.0 }), ("pav", un(&[0.0, 0.0, 0.0, 1.0, 2.0])), ("rit", r(0.3, 1.0)), ("sfal", if q(0.4) { r(0.0, 0.15) } else { r(0.15, 0.8) }),
        ("turb", r(0.1, 1.1)), ("nsca", r(0.6, 2.0)), ("esp", se(0.15, 0.05, 0.35)), ("taglio", se(0.6, 0.1, 0.7)), ("vita", r(0.6, 1.4)), ("gvel", r(3.0, 14.0) * verso), ("inc", if f == 6 { r(-6.0, 14.0) } else { r(-8.0, 42.0) }),
        ("rol", if q(0.12) && f < 4 { un(&[90.0, -90.0, 45.0, 180.0]) } else { 0.0 }), ("sci", if f == 5 || f == 7 { r(0.35, 0.75) } else { r(0.0, 0.5) }), ("snr", 3.0),
    ]);
    // quel che ogni fantasia non regge
    match f {
        1 => metti(o, &[("sca", un(&[0.7, 0.9, 1.1, 1.6]))]),
        2 => metti(o, &[("sca", un(&[0.7, 0.9, 1.0]))]),
        6 => metti(o, &[("sca", 1.0), ("inc", r(2.0, 30.0)), ("gvel", r(1.0, 6.0) * verso), ("turb", r(0.0, 0.6)), ("esp", 0.0)]),
        7 => metti(o, &[("sca", un(&[0.8, 1.0, 1.15])), ("quan", r(0.6, 1.6))]),
        8 => metti(o, &[("sez", un(&[2.0, 3.0, 4.0, 5.0, 6.0])), ("inc", r(-8.0, 16.0)), ("sca", un(&[1.0, 1.0, 1.2])), ("gvel", r(0.0, 5.0)), ("sci", r(0.2, 0.6)), ("sfal", r(0.0, 0.4))]),
        9 => metti(o, &[("sca", un(&[0.9, 1.0, 1.15])), ("sci", r(0.15, 0.55))]),
        10 => metti(o, &[("sez", un(&[2.0, 3.0, 4.0, 5.0, 7.0])), ("sca", 1.0), ("rol", 0.0)]),
        _ => {}
    }
}
/// "Casuale" della pagina: tutto, con una palette nuova
fn caso_tutto(_: &Value) -> Value {
    let mut o = Map::new();
    for k in ["cx", "cy", "ruo", "asse", "con", "lumi", "tinta", "inv", "avv", "dof", "lim", "mac"] { o.insert(k.into(), json!(num(&Value::Null, k))); }
    let fan = (rnd() * FANTASIE as f64).floor().min(FANTASIE as f64 - 1.0);
    forma(&mut o, fan);
    metti(&mut o, &[
        ("spec", un(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 3.0, 4.0])), ("zoom", if fan != 10.0 && q(0.25) { r(1.1, 1.9) } else { 1.0 }), ("giro", 0.0), ("abe", se(0.25, 1.0, 4.0)), ("bag", r(0.05, 0.35)),
    ]);
    o.insert("col".into(), json!(pal_random()));
    fine(o)
}
/// "Casuale della stessa fantasia": cambia il disegno, non i colori
fn caso_forma(ora: &Value) -> Value {
    let mut o = Map::new();
    forma(&mut o, num(ora, "fan"));
    fine(o)
}

/// le palette della pagina
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Segnale", p(["#000000", "#e8ecf4", "#5a6880", "#1a50ff", "#ff2a1a"])),
        ("Lampone e petrolio", p(["#000000", "#ff4a2a", "#a00a3c", "#ffb01f", "#00a8d8"])),
        ("Cantiere", p(["#000000", "#ffb000", "#ff3c00", "#1f4bff", "#00c08a"])),
        ("Prato", p(["#000000", "#00c46a", "#3a1cff", "#ff2a5c", "#ffb400"])),
        ("Officina", p(["#000000", "#ff7a00", "#0a3cff", "#0c5a34", "#ff2f9e"])),
        ("Laguna", p(["#000000", "#0d3b66", "#f0386b", "#00b39b", "#ffc21a"])),
        ("Brace", p(["#000000", "#ff3000", "#c01850", "#ff8a00", "#ffd24a"])),
        ("Notte", p(["#000000", "#1b2cff", "#5a1cff", "#0070c0", "#ff3c8c"])),
        ("Acido", p(["#000000", "#a8e000", "#ff2fae", "#0050ff", "#ff9a00"])),
        ("Fosforo", p(["#000000", "#00d050", "#006a3c", "#a0e800", "#ffcf00"])),
        ("Viola e lime", p(["#000000", "#7a1cff", "#9ae000", "#ff3c5a", "#00c8d8"])),
        ("RGB", p(["#000000", "#ff0000", "#0000ff", "#00c000", "#ffc800"])),
        ("Un colore", p(["#000000", "#ff2a14", "#a01008", "#5c0804", "#ff8a3c"])),
        ("Ghiaccio", p(["#000000", "#0090ff", "#00d0c8", "#2030a0", "#ff5a3c"])),
    ]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Codice", json!({"fan":0,"sez":5})),
        ("Matrice", json!({"fan":1,"col":["#000000","#dfe6ee","#4a586c","#0a50ff","#ff3020"]})),
        ("Coordinate", json!({"fan":2,"gvel":5})),
        ("Onde", json!({"fan":3,"amp":1.2,"col":["#000000","#e8ecf4","#5a6880","#1a5cff","#ff2a4a"]})),
        ("Frammenti", json!({"fan":4,"pan":1,"taglio":0.35,"turb":0.5,"col":["#000000","#8fc8ff","#1a3cc0","#ff5a2a","#fff0d8"]})),
        ("Eruzione", json!({"fan":5,"turb":0.8,"sci":0.45,"col":["#000000","#ff4a2a","#a00a3c","#ffb01f","#f4f0ff"]})),
        ("Colate", json!({"fan":6,"inc":16,"gvel":2,"sci":0.35,"taglio":0.1,"turb":0.25,"quan":1.2,"col":["#000000","#8fd0ff","#1a3cc0","#ff5a2a","#ffe0b0"]})),
        ("Sciame", json!({"fan":7,"inc":14,"sci":0.55,"bag":0.4,"col":["#000000","#a8d8ff","#1a3cff","#ff3c8c","#ffb01f"]})),
        ("Codice fitto", json!({"fan":0,"sez":12,"sca":0.6,"den":0.6,"vsc":1.8,"col":["#000000","#f0f0f4","#ff1a28","#1a34ff","#ffb400"]})),
        ("Trittico", json!({"fan":4,"pan":3,"rit":1,"sfal":0.55,"turb":0.6,"col":["#000000","#00c8a0","#0a5cff","#ff7a1f","#f0fff8"]})),
        ("Sette schermi", json!({"fan":5,"pan":7,"rit":1,"sfal":0.35,"sci":0.5,"col":["#000000","#4a8cff","#1a1c90","#e0106a","#f4f0ff"]})),
        ("Griglia di dati", json!({"fan":3,"pan":9,"pav":2,"sfal":0.8,"rit":0.8,"col":["#000000","#e8ecf4","#5a6880","#00a878","#ff4a1c"]})),
        ("Fasci", json!({"fan":8,"gvel":2,"inc":4,"sci":0.35,"bag":0.35,"col":["#000000","#30d8ff","#1a3cff","#ff2a6a","#ffb01f"]})),
        ("Telai", json!({"fan":9,"gvel":5,"inc":10,"sci":0.35,"col":["#000000","#e0e8f4","#3a56a0","#1a6cff","#ff3a2a"]})),
        ("Legami", json!({"fan":10,"sez":4,"sci":0.3,"col":["#000000","#e0e6f0","#46587a","#1a5cff","#ff3020"]})),
        ("Colate in cinque", json!({"fan":6,"pan":5,"rit":1,"sfal":0.4,"inc":12,"gvel":3,"sci":0.5,"col":["#000000","#00c8a0","#0a5cff","#ff7a1f","#f0fff8"]})),
        ("Laser rosso", json!({"fan":8,"sez":3,"spec":1,"den":0.9,"sci":0.5,"bag":0.45,"gvel":0,"inc":0,"col":["#000000","#ff2414","#c01008","#ff4a10","#ffb070"]})),
        ("Telai sfasati", json!({"fan":9,"pan":3,"rit":1,"sfal":0.15,"quan":1.6,"sci":0.4,"col":["#000000","#ff7a3c","#7a1cff","#00b8d8","#ffe0b0"]})),
        ("Genoma", json!({"fan":10,"sez":7,"quan":1.8,"den":0.9,"ordi":0.35,"col":["#000000","#00d8a8","#0a5cff","#7a30ff","#ffb01f"]})),
        ("Mappa celeste", json!({"fan":2,"quan":2,"sca":0.8,"lin":0.9,"inc":35,"col":["#000000","#a8c0ff","#3048a0","#ff8a1f","#ffffff"]})),
        ("Cattedrale", json!({"fan":7,"spec":1,"quan":1.6,"sci":0.7,"lin":1,"col":["#000000","#ffb84a","#c0301a","#5a1cff","#ffe8c0"]})),
        ("Numeri rossi", json!({"fan":1,"sca":1.7,"den":0.5,"col":["#000000","#ff2414","#7a0a08","#ff6a1f","#ffd0b0"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        crate::trio::prova(&PAGINA, FANTASIE, 22, caso_forma, caso_tutto);
        let p = &PAGINA;
        let k = |key: &str| DATI.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("fan"), 10.0), p.text(k("snr"), 1.0), p.text(k("dkick"), 1.0)), ("Legami".into(), "Cambia figura".into(), "Ampiezza".into()));
    }
}
