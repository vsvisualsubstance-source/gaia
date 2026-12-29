//! Tessuto Griglie (29/12/2026): il generatore "griglie" del motore (video-engine/src/griglie.rs, la pagina "Tessuto
//! Griglie" della Regia web v66). Tabella, preset e casuali della pagina; palette a caso e limiti sono in
//! trio.rs, il resto in pagina.rs.

use crate::linee::{q, se, un};
use crate::pagina::{r, rnd, Act, Pagina, Par};
use crate::trio::{metti, pal_random};
use serde_json::{json, Map, Value};

const FANTASIE: usize = 7;
/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const GRIGLIE: [Par; 73] = [
    ("fan", "Fantasia", 0.0, 6.0, 0.0, "fan"),
    ("quan", "Quantità", 0.3, 3.0, 1.0, "x"),
    ("cel", "Grandezza delle celle", 0.35, 3.0, 1.0, "x"),
    ("kol", "Colonne", 1.0, 10.0, 3.0, "n"),
    ("vari", "Varietà di misura", 0.0, 1.0, 0.5, ""),
    ("den", "Densità", 0.05, 1.0, 0.85, ""),
    ("vers", "Verso", 0.0, 3.0, 3.0, "vers"),
    ("seg", "Spazio tra le celle", 0.0, 0.8, 0.0, ""),
    ("gro", "Ingombro", 0.1, 2.0, 1.0, "x"),
    ("riem", "Riempimento", 0.0, 5.0, 0.0, "riem"),
    ("th", "Spessore delle linee", 0.5, 14.0, 3.0, ""),
    ("mor", "Morbidezza dei bordi", 0.0, 30.0, 1.0, ""),
    ("scat", "Scatti", 0.0, 2.0, 1.0, "scat"),
    ("bat", "Tempo senza audio", 30.0, 180.0, 104.0, "bpm"),
    ("qua2", "Quanti cambiano", 0.05, 1.0, 0.4, ""),
    ("vel", "Rapidità dello scatto", 1.0, 40.0, 11.0, ""),
    ("rit", "Ritardo tra i bordi", 0.0, 1.0, 0.7, ""),
    ("bri", "Brulichio", 0.0, 3.0, 0.5, ""),
    ("acc", "Accento ogni", 0.0, 16.0, 8.0, "colpi"),
    ("snr", "Sull’accento", 0.0, 4.0, 4.0, "snr"),
    ("sx", "Scorrimento orizzontale", -1.0, 1.0, 0.0, ""),
    ("sy", "Scorrimento verticale", -1.0, 1.0, 0.0, ""),
    ("gvel", "Velocità di rotazione", -60.0, 60.0, 0.0, "°/s"),
    ("nsca", "Scala degli sciami", 0.3, 4.0, 1.0, ""),
    ("vnoi", "Velocità degli sciami", 0.0, 4.0, 1.0, ""),
    ("camb", "Cambia griglia ogni", 0.0, 120.0, 0.0, "s"),
    ("regia", "Al cambio", 0.0, 1.0, 1.0, "regia"),
    ("dis3", "Dissolvenza senza mosh", 0.0, 4.0, 0.8, "s"),
    ("sci", "Scia", 0.0, 1.0, 0.25, ""),
    ("sdx", "Trascina in orizzontale", -1.0, 1.0, 0.0, ""),
    ("sdy", "Trascina in verticale", -1.0, 1.0, 0.0, ""),
    ("szo", "Trascina dal centro", -1.0, 1.0, 0.0, ""),
    ("zoom", "Zoom", 0.5, 5.0, 1.0, "x"),
    ("avv", "Avvicinamento lento", 0.0, 2.0, 0.0, ""),
    ("rol", "Rotazione", -180.0, 180.0, 0.0, "°"),
    ("cx", "Posizione orizzontale", -1.0, 1.0, 0.0, ""),
    ("cy", "Posizione verticale", -1.0, 1.0, 0.0, ""),
    ("spec", "Specchio", 0.0, 6.0, 0.0, "spec"),
    ("asse", "Asse dello specchio", -1.0, 1.0, 0.0, ""),
    ("ruo", "Rotazione dello specchio", -180.0, 180.0, 0.0, "°"),
    ("dof", "Sfocatura", 0.0, 2.0, 0.0, ""),
    ("mcon", "Mosh continuo", 0.0, 1.0, 0.0, ""),
    ("mdur", "Durata ai cambi", 0.2, 8.0, 1.0, "s"),
    ("mblo", "Dimensione dei blocchi", 4.0, 80.0, 24.0, ""),
    ("mvel", "Trascinamento", 0.0, 4.0, 1.2, ""),
    ("lumi", "Luminosità", 0.2, 2.0, 1.0, ""),
    ("con", "Contrasto", 0.6, 2.5, 1.0, ""),
    ("lim", "Limite dei bianchi", 0.0, 1.0, 0.3, ""),
    ("abe", "Aberrazione", 0.0, 12.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 1.5, 0.1, ""),
    ("gra", "Grana", 0.0, 1.0, 0.0, ""),
    ("vig", "Vignettatura", 0.0, 1.0, 0.0, ""),
    ("lays", "Livelli di colore", 0.0, 2.0, 2.0, "lays"),
    ("sov", "Dove si sovrappongono", 0.0, 3.0, 0.0, "sov"),
    ("inv", "Colore · Inversione", 0.0, 1.0, 0.0, "inv"),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 90.0, 0.0, "°/s"),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("vrate", "Velocità generale", 0.05, 4.0, 1.0, "x"),
    ("sblur", "Sfocatura · Accesa", 0.0, 1.0, 1.0, "sino"),
    ("smosh", "Mosh · Acceso", 0.0, 1.0, 1.0, "sino"),
    ("srot", "Scorrimento e rotazione · Accesi", 0.0, 1.0, 1.0, "sino"),
    ("orto", "Orto (tutto ad angolo retto)", 0.0, 1.0, 0.0, "sino"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 20.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 20.0, 2.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 20.0, 4.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 20.0, 10.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 21] = ["Nessuno", "Ingombro", "Celle sullo spettro", "Densità", "Brulichio", "Spessore delle linee", "Spazio tra le celle", "Luminosità", "Scia", "Trascina dal centro", "Zoom", "Rotazione", "Scorrimento", "Scossa", "Sfocatura", "Mosh", "Aberrazione", "Bagliore", "Rotazione tinta", "Mix palette A / B", "Inversione colore"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "fan" => &["Barre", "Blocchi", "Pixel", "Mosaico", "Moduli", "Tralicci", "Trama"],
        "vers" => &["Orizzontale", "Verticale", "Alternato", "Cambia da solo"],
        "riem" => &["Pieno", "Contorno", "Misto", "Tratteggio", "Righe", "Punti"],
        "scat" => &["A tempo", "Sul kick", "Kick e tempo"],
        "snr" => &["Niente", "Gira il verso", "Scambia i colori", "Cambio grande", "A turno"],
        "regia" => &["Stessa fantasia", "Fantasia diversa"],
        "spec" => &["No", "Orizzontale", "Verticale", "Quattro parti", "Caleidoscopio 6", "Caleidoscopio 8", "Caleidoscopio 12"],
        "lays" => &["Uno", "Due", "Tre"],
        "sov" => &["Sommano", "Colore accento", "Si annullano", "In pila"],
        "inv" => &["Nessuna", "Colori complementari"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "griglie",
    title: "Tessuto Griglie",
    note: "Col kick scattano le celle, ogni tanti colpi arriva un accento (il motore non riconosce lo snare). L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale e qualità.",
    par: &GRIGLIE,
    scelte,
    cols: &["Sfondo", "Uno", "Due", "Tre", "Accento"],
    col_a: &["#000000", "#ff4a0a", "#1a34ff", "#00a878", "#ffc400"],
    col_b: &["#000000", "#e0106a", "#00a0c8", "#5a1cff", "#ff8a1f"],
    testi: &[],
    fissi: &["vrate", "sblur", "smosh", "srot", "orto"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Nuova griglia", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stessa fantasia", Act::Caso(caso_forma)),
        ("Fantasia successiva", Act::Metti(|o| json!({ "fan": (num(o, "fan") as usize + 1) % FANTASIE, "restart": true }))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Riempimento successivo", Act::Metti(|o| json!({ "riem": (num(o, "riem") as usize + 1) % 6 }))),
        ("Scatto", Act::Cmd("scatto")),
        ("Accento", Act::Cmd("accento")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "griglie-preset.json",
    format: "Gaia-Griglie-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = GRIGLIE.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
fn fine(o: Map<String, Value>) -> Value { crate::trio::fine(&GRIGLIE, scelte, o) }

/// segno e movimento a caso dentro una fantasia, senza toccare i colori
fn forma(o: &mut Map<String, Value>, fan: f64) {
    let verso = || un(&[1.0, -1.0]);
    metti(o, &[
        ("fan", fan), ("quan", r(0.6, 1.9)), ("cel", un(&[0.5, 0.7, 1.0, 1.0, 1.4, 2.0])), ("kol", un(&[1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 5.0, 6.0, 8.0])), ("vari", r(0.15, 1.0)), ("den", r(0.5, 1.0)), ("vers", un(&[0.0, 1.0, 2.0, 3.0, 3.0, 3.0])),
        ("seg", se(0.25, 0.05, 0.4)), ("gro", if q(0.2) { r(0.4, 0.9) } else { 1.0 }), ("riem", un(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0])), ("th", r(1.5, 6.0)), ("mor", if q(0.12) { r(4.0, 18.0) } else { 1.0 }),
        ("qua2", r(0.15, 0.9)), ("vel", un(&[5.0, 8.0, 11.0, 16.0, 26.0])), ("rit", r(0.2, 1.0)), ("bri", r(0.1, 1.6)), ("snr", 4.0), ("nsca", r(0.5, 2.2)), ("vnoi", r(0.5, 2.0)),
        ("sx", se(0.22, 0.04, 0.3) * verso()), ("sy", se(0.22, 0.04, 0.3) * verso()), ("gvel", se(if fan == 6.0 { 0.4 } else { 0.08 }, 2.0, 8.0) * verso()), ("rol", if q(0.12) { un(&[45.0, -45.0, 90.0, 30.0]) } else { 0.0 }),
        ("sci", se(0.6, 0.1, 0.6)), ("sdx", 0.0), ("sdy", 0.0), ("szo", 0.0), ("sov", un(&[0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 3.0])),
    ]);
    match fan as usize {
        2 => metti(o, &[("cel", un(&[0.5, 0.7, 1.0, 1.4]))]),
        5 => metti(o, &[("riem", 0.0), ("th", r(2.5, 6.0))]),
        6 => metti(o, &[("riem", un(&[0.0, 0.0, 0.0, 1.0]))]),
        _ => {}
    }
    // ogni tanto la scia trascina il disegno da una parte
    if q(0.25) {
        let k = ["sdx", "sdy", "szo"][un(&[0.0, 1.0, 2.0]) as usize];
        metti(o, &[("sci", r(0.4, 0.8)), (k, r(0.05, 0.35) * verso())]);
    }
}
/// "Casuale" della pagina: tutto, con una palette nuova
fn caso_tutto(_: &Value) -> Value {
    let mut o = Map::new();
    for k in ["cx", "cy", "ruo", "asse", "con", "lumi", "tinta", "inv", "avv", "dof", "lim"] { o.insert(k.into(), json!(num(&Value::Null, k))); }
    let fan = (rnd() * FANTASIE as f64).floor().min(FANTASIE as f64 - 1.0);
    forma(&mut o, fan);
    metti(&mut o, &[
        ("lays", un(&[1.0, 2.0, 2.0, 2.0])), ("spec", un(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0])), ("zoom", if q(0.2) { r(1.2, 2.2) } else { 1.0 }), ("giro", se(0.2, 2.0, 10.0)), ("abe", se(0.25, 1.0, 4.0)), ("bag", r(0.0, 0.35)),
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
        ("Segnale", p(["#000000", "#ff4a0a", "#1a34ff", "#00a878", "#ffc400"])),
        ("Lampone e petrolio", p(["#000000", "#e0106a", "#00a0c8", "#5a1cff", "#ff8a1f"])),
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
        ("Barre", json!({"fan":0})),
        ("Blocchi", json!({"fan":1,"sci":0.3})),
        ("Pixel", json!({"fan":2,"bri":1.1,"sci":0.4,"col":["#000000","#00c46a","#3a1cff","#ff2a5c","#ffb400"]})),
        ("Mosaico", json!({"fan":3,"col":["#000000","#ff7a00","#0a3cff","#0c5a34","#ff2f9e"]})),
        ("Moduli", json!({"fan":4,"vel":7,"col":["#000000","#0d3b66","#f0386b","#00b39b","#ffc21a"]})),
        ("Tralicci", json!({"fan":5,"th":4,"bag":0.45,"vel":7,"col":["#000000","#2f6bff","#00d0b0","#8a2be2","#ffb01f"]})),
        ("Trama", json!({"fan":6,"seg":0.12,"col":["#000000","#ff4a1c","#1b3dff","#00a05a","#ffc400"]})),
        ("Codice a barre", json!({"fan":0,"vers":1,"kol":1,"quan":2.2,"cel":0.6,"vari":0.25,"sov":2})),
        ("Barre a cascata", json!({"fan":0,"vers":0,"kol":5,"sy":-0.25,"sci":0.55,"sdy":0.12,"quan":1.4})),
        ("Blocchi annullati", json!({"fan":1,"quan":2.2,"cel":0.7,"sov":2,"col":["#000000","#ff3b00","#ff3b00","#0048ff","#ffd000"]})),
        ("Contorni", json!({"fan":1,"quan":2,"cel":0.8,"riem":1,"th":5,"bag":0.3,"sci":0.5,"col":["#000000","#00e0c0","#ff2f7a","#3a50ff","#ffd21a"]})),
        ("Tratteggi", json!({"fan":3,"cel":1.6,"riem":3,"th":3,"col":["#000000","#ff5a1f","#00a2ff","#c4d600","#ff2f9e"]})),
        ("Neve digitale", json!({"fan":2,"cel":0.5,"quan":2,"den":0.5,"bri":2,"lays":1,"sy":-0.1,"sci":0.6,"sdy":0.05,"col":["#000000","#1f5bff","#00d0c0","#7a2bff","#ff7ac0"]})),
        ("Moduli a stella", json!({"fan":4,"spec":5,"sci":0.4,"quan":1.5,"col":["#000000","#7a1cff","#ff5a1f","#00b0d0","#ffcf30"]})),
        ("Ponteggio", json!({"fan":5,"kol":6,"quan":2,"cel":0.7,"th":3,"sx":0.08,"bag":0.5,"abe":1.5,"col":["#000000","#ff4a1c","#ff8a00","#c01850","#ffd24a"]})),
        ("Tessuto fitto", json!({"fan":6,"cel":0.7,"seg":0.3,"gvel":3,"col":["#000000","#00b06a","#0060ff","#26305c","#ff5a8c"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        crate::trio::prova(&PAGINA, FANTASIE, 16, caso_forma, caso_tutto);
        let p = &PAGINA;
        let k = |key: &str| GRIGLIE.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("fan"), 6.0), p.text(k("snr"), 1.0), p.text(k("dkick"), 1.0)), ("Trama".into(), "Gira il verso".into(), "Ingombro".into()));
    }
}
