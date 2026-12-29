//! Tessuto Processi (29/12/2026): il generatore "processi" del motore (video-engine/src/processi.rs, la pagina "Tessuto
//! Processi" della Regia web v66). Tabella, preset e casuali della pagina; palette a caso e limiti sono in
//! trio.rs, il resto in pagina.rs.

use crate::linee::{q, se, un};
use crate::pagina::{r, rnd, Act, Pagina, Par};
use crate::trio::{metti, pal_random};
use serde_json::{json, Map, Value};

const FANTASIE: usize = 7;
/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const PROCESSI: [Par; 72] = [
    ("fan", "Fantasia", 0.0, 6.0, 0.0, "fan"),
    ("quan", "Quanti elementi", 0.2, 3.0, 1.0, "x"),
    ("rag", "Raggio degli elementi", 0.3, 2.5, 1.0, "x"),
    ("vari", "Varietà di misura", 0.0, 1.0, 0.6, ""),
    ("disp", "Partenza", 0.0, 5.0, 0.0, "disp"),
    ("campo", "Campo", 0.0, 3.0, 0.0, "campo"),
    ("bordo", "Al bordo", 0.0, 1.0, 0.0, "bordo"),
    ("vel", "Velocità degli elementi", 0.0, 4.0, 1.0, "x"),
    ("cont", "Al contatto", 0.0, 6.0, 0.0, "cont"),
    ("forz", "Forza del contatto", 0.0, 2.0, 1.0, ""),
    ("err", "Erranza", 0.0, 2.0, 0.4, ""),
    ("nsca", "Scala delle correnti", 0.3, 4.0, 1.0, ""),
    ("centri", "Centri", 1.0, 14.0, 5.0, "n"),
    ("th", "Spessore", 0.3, 8.0, 1.3, ""),
    ("opa", "Opacità del segno", 0.02, 2.0, 1.0, ""),
    ("cur", "Curvatura", -1.5, 1.5, 0.3, ""),
    ("scu", "Fili scuri", 0.0, 0.8, 0.3, ""),
    ("mem", "Memoria del disegno", 0.0, 1.0, 0.62, ""),
    ("fre", "Luce del segno fresco", 0.0, 2.0, 0.6, ""),
    ("ele", "Mostra gli elementi", 0.0, 2.0, 0.0, "ele"),
    ("kck", "Sul kick", 0.0, 4.0, 4.0, "kck"),
    ("snr", "Sull’accento", 0.0, 4.0, 4.0, "snr"),
    ("imp", "Forza dell’impulso", 0.0, 2.0, 1.0, ""),
    ("bat", "Tempo senza audio", 30.0, 180.0, 96.0, "bpm"),
    ("acc", "Impulso ogni", 0.0, 16.0, 4.0, "colpi"),
    ("camb", "Ricomincia ogni", 0.0, 180.0, 45.0, "s"),
    ("regia", "Quando ricomincia", 0.0, 1.0, 1.0, "regia"),
    ("dis3", "Dissolvenza senza mosh", 0.0, 6.0, 1.6, "s"),
    ("zoom", "Zoom", 0.5, 4.0, 1.0, "x"),
    ("avv", "Avvicinamento lento", 0.0, 2.0, 0.0, ""),
    ("gvel", "Velocità di rotazione", -60.0, 60.0, 0.0, "°/s"),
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
    ("ril", "Rilievo dei fili", 0.0, 2.0, 0.5, ""),
    ("espo", "Esposizione automatica", 0.0, 1.0, 1.0, ""),
    ("lumi", "Luminosità", 0.2, 2.5, 1.15, ""),
    ("con", "Contrasto", 0.6, 2.5, 1.35, ""),
    ("lim", "Limite dei bianchi", 0.0, 1.0, 0.35, ""),
    ("abe", "Aberrazione", 0.0, 12.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 1.5, 0.15, ""),
    ("gra", "Grana", 0.0, 1.0, 0.0, ""),
    ("vig", "Vignettatura", 0.0, 1.0, 0.0, ""),
    ("segue", "Il colore segue", 0.0, 3.0, 1.0, "segue"),
    ("stac", "Stacco tra i colori", 0.0, 1.0, 0.35, ""),
    ("inv", "Colore · Inversione", 0.0, 1.0, 0.0, "inv"),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 90.0, 0.0, "°/s"),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("vrate", "Velocità generale", 0.05, 4.0, 1.0, "x"),
    ("sblur", "Sfocatura · Accesa", 0.0, 1.0, 1.0, "sino"),
    ("smosh", "Mosh · Acceso", 0.0, 1.0, 1.0, "sino"),
    ("srot", "Rotazione · Accesa", 0.0, 1.0, 1.0, "sino"),
    ("orto", "Orto (tutto ad angolo retto)", 0.0, 1.0, 0.0, "sino"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 21.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 21.0, 5.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 21.0, 4.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 21.0, 4.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 22] = ["Nessuno", "Raggio", "Velocità degli elementi", "Opacità del segno", "Luce del segno fresco", "Curvatura", "Spessore", "Erranza", "Fili scuri", "Dimentica il disegno", "Rilievo", "Luminosità", "Zoom", "Rotazione", "Scossa", "Sfocatura", "Mosh", "Aberrazione", "Bagliore", "Rotazione tinta", "Mix palette A / B", "Inversione colore"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "fan" => &["Fibre", "Gusci", "Sinapsi", "Fasci", "Nuclei", "Crescita", "Membrana"],
        "disp" => &["Sparsi", "Griglia", "Linea", "Anello", "Pochi centri", "Bordi"],
        "campo" => &["Tutto lo schermo", "Cerchio", "Fascia", "Tre pannelli"],
        "bordo" => &["Attraversa", "Rimbalza"],
        "cont" => &["Quello della fantasia", "Girano", "Si allontanano", "Si allineano", "Si inseguono", "Orbitano", "Non reagiscono"],
        "ele" => &["No", "Cerchi", "Punti"],
        "kck" => &["Niente", "Slancio", "Dispersione", "Cambio di direzione", "A turno"],
        "snr" => &["Niente", "Scambia i colori", "Contatto diverso", "Sposta i centri", "A turno"],
        "regia" => &["Stessa fantasia", "Fantasia diversa"],
        "spec" => &["No", "Orizzontale", "Verticale", "Quattro parti", "Caleidoscopio 6", "Caleidoscopio 8", "Caleidoscopio 12"],
        "segue" => &["Elemento", "Distanza", "Direzione", "Posizione"],
        "inv" => &["Nessuna", "Colori complementari"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "processi",
    title: "Tessuto Processi",
    note: "Il disegno si forma da solo e resta in memoria: col kick arriva un impulso, ogni tanti colpi un accento (il motore non riconosce lo snare). L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale e qualità.",
    par: &PROCESSI,
    scelte,
    cols: &["Sfondo", "Uno", "Due", "Tre", "Accento"],
    col_a: &["#000000", "#ff4a0a", "#1a34ff", "#00a878", "#ffc400"],
    col_b: &["#000000", "#e0106a", "#00a0c8", "#5a1cff", "#ff8a1f"],
    testi: &[],
    fissi: &["vrate", "sblur", "smosh", "srot", "orto"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Nuovo processo", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stessa fantasia", Act::Caso(caso_forma)),
        ("Fantasia successiva", Act::Metti(|o| json!({ "fan": (num(o, "fan") as usize + 1) % FANTASIE, "restart": true }))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Contatto successivo", Act::Metti(|o| json!({ "cont": (num(o, "cont") as usize + 1) % 7 }))),
        ("Impulso", Act::Cmd("scatto")),
        ("Accento", Act::Cmd("accento")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "processi-preset.json",
    format: "Gaia-Processi-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = PROCESSI.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
fn fine(o: Map<String, Value>) -> Value { crate::trio::fine(&PROCESSI, scelte, o) }

/// segno e movimento a caso dentro una fantasia, senza toccare i colori
fn forma(o: &mut Map<String, Value>, fan: f64) {
    let campo = if fan == 6.0 { 0.0 } else { un(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0]) };
    let quan: f64 = match fan as usize { 1 => r(0.8, 1.4), 3 => r(0.5, 1.2), 6 => r(0.7, 1.8), _ => r(0.6, 1.7) };
    let mut rag: f64 = if fan == 1.0 { r(0.9, 1.3) } else { r(0.75, 1.5) };
    // tanti e grossi insieme riempirebbero tutto
    if quan * rag * rag > 2.0 { rag = (2.0 / quan).sqrt(); }
    metti(o, &[
        ("fan", fan), ("quan", quan), ("rag", rag), ("vari", r(0.1, 1.0)), ("disp", if fan == 5.0 { un(&[2.0, 3.0, 4.0, 4.0, 5.0]) } else { un(&[0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0]) }), ("campo", campo), ("bordo", if campo > 0.0 || q(0.4) { 1.0 } else { 0.0 }),
        ("vel", r(0.5, 1.8)), ("cont", if q(0.55) { 0.0 } else { un(&[1.0, 2.0, 3.0, 4.0, 5.0]) }), ("forz", r(0.5, 1.5)), ("err", r(0.0, 1.1)), ("nsca", r(0.5, 2.0)), ("centri", un(&[2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 11.0])),
        ("th", r(0.8, 2.4)), ("opa", r(0.7, 1.4)), ("cur", un(&[-1.0, 1.0]) * r(0.0, 1.0)), ("scu", r(0.1, 0.5)), ("mem", r(0.5, 0.78)), ("fre", r(0.3, 1.0)), ("ele", if q(0.12) { un(&[1.0, 2.0]) } else { 0.0 }), ("kck", 4.0), ("snr", 4.0),
        ("ril", r(0.2, 1.1)), ("segue", un(&[0.0, 1.0, 1.0, 2.0, 3.0, 3.0])), ("stac", if q(0.4) { r(0.7, 1.0) } else { r(0.0, 0.5) }), ("gvel", se(0.08, 2.0, 6.0) * un(&[1.0, -1.0])), ("rol", 0.0),
    ]);
}
/// "Casuale" della pagina: tutto, con una palette nuova
fn caso_tutto(_: &Value) -> Value {
    let mut o = Map::new();
    for k in ["cx", "cy", "ruo", "asse", "con", "lumi", "tinta", "inv", "avv", "dof", "lim"] { o.insert(k.into(), json!(num(&Value::Null, k))); }
    let fan = (rnd() * FANTASIE as f64).floor().min(FANTASIE as f64 - 1.0);
    forma(&mut o, fan);
    metti(&mut o, &[
        ("spec", un(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 3.0, 4.0, 5.0])), ("zoom", if q(0.2) { r(1.1, 1.7) } else { 1.0 }), ("giro", se(0.2, 2.0, 10.0)), ("abe", se(0.15, 1.0, 3.0)), ("bag", r(0.0, 0.35)),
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
        ("Fibre", json!({"fan":0})),
        ("Gusci", json!({"fan":1,"scu":0.4,"col":["#000000","#0a3cff","#00b8a0","#ff3c6e","#ffb01f"]})),
        ("Sinapsi", json!({"fan":2,"col":["#000000","#ff2a4a","#ff8a00","#3a28ff","#00d0b8"]})),
        ("Fasci", json!({"fan":3,"scu":0.45,"segue":2,"col":["#000000","#00a878","#1f5bff","#8a1cff","#ff8a1f"]})),
        ("Nuclei", json!({"fan":4,"col":["#000000","#ff7a00","#e0106a","#3a1cff","#ffc81a"]})),
        ("Crescita", json!({"fan":5,"disp":4,"cur":0,"col":["#000000","#00c46a","#00a0c8","#5a1cff","#e0e000"]})),
        ("Membrana", json!({"fan":6,"scu":0.35,"segue":3,"col":["#000000","#1a34ff","#e0106a","#ff5a1f","#ffc400"]})),
        ("Seta", json!({"fan":3,"quan":0.5,"rag":1.7,"th":0.9,"opa":0.8,"mem":0.7,"scu":0.5,"ril":1,"segue":0,"col":["#000000","#c01850","#ff4a1c","#ff9a1f","#ffd24a"]})),
        ("Tre pannelli", json!({"fan":0,"campo":3,"bordo":1,"quan":1.4,"rag":0.8,"segue":3,"stac":0.9,"col":["#000000","#ff4a0a","#00a878","#1a34ff","#ffc400"]})),
        ("Disco", json!({"fan":0,"campo":1,"bordo":1,"disp":3,"cont":5,"mem":0.7,"quan":1.3,"col":["#000000","#00a0ff","#00d0b0","#5a1cff","#ff5a8c"]})),
        ("Conchiglie", json!({"fan":1,"quan":0.5,"rag":1.9,"th":1,"mem":0.75,"cont":5,"scu":0.45,"col":["#000000","#ff5a1f","#c01850","#5a1cff","#ffb84a"]})),
        ("Prato notturno", json!({"fan":5,"disp":2,"quan":1.5,"err":0.9,"mem":0.7,"col":["#000000","#009a50","#7ac800","#0060c0","#ffd21a"]})),
        ("Tessuto nervoso", json!({"fan":2,"quan":1.8,"th":0.9,"err":0.7,"mem":0.7,"centri":9,"col":["#000000","#7a1cff","#ff2f9e","#00a0ff","#ff9a3c"]})),
        ("Orbite", json!({"fan":4,"cont":5,"centri":3,"quan":1.3,"cur":0.8,"ele":1,"col":["#000000","#00c0d8","#1f3cff","#ff2f6a","#ffc400"]})),
        ("Velo", json!({"fan":6,"quan":1.6,"err":1.3,"th":0.8,"mem":0.72,"scu":0.5,"ril":0.9,"col":["#000000","#00b39b","#0a5cff","#6a1cff","#ff8ab0"]})),
        ("Rosone", json!({"fan":1,"spec":5,"quan":0.7,"mem":0.6,"col":["#000000","#ff3c00","#ffb000","#1f4bff","#00c08a"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        crate::trio::prova(&PAGINA, FANTASIE, 16, caso_forma, caso_tutto);
        let p = &PAGINA;
        let k = |key: &str| PROCESSI.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("fan"), 6.0), p.text(k("snr"), 1.0), p.text(k("dkick"), 1.0)), ("Membrana".into(), "Scambia i colori".into(), "Raggio".into()));
    }
}
