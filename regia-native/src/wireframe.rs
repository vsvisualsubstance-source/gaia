//! Tessuto Wireframe (28/12/2026): il generatore "wireframe" del motore (video-engine/src/wireframe.rs, la pagina "Tessuto
//! Wireframe" della Regia web v66, con gli animali marini). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.

use crate::linee::{q, ri};
use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const WIREFRAME: [Par; 83] = [
    ("fan", "Forma", 0.0, 11.0, 1.0, "fan"),
    ("quan", "Quantità", 0.3, 2.0, 1.0, ""),
    ("det", "Dettaglio della maglia", 0.35, 1.8, 1.0, ""),
    ("irr", "Maglia irregolare", 0.0, 1.0, 0.7, ""),
    ("rug", "Increspature", 0.0, 2.0, 1.0, ""),
    ("slan", "Slancio", 0.4, 2.0, 1.0, ""),
    ("vari", "Varietà di misura", 0.0, 1.0, 0.5, ""),
    ("copie", "Copie", 0.0, 3.0, 0.0, "copie"),
    ("tratto", "Tratto", 0.0, 6.0, 0.0, "tratto"),
    ("th", "Spessore", 0.3, 5.0, 1.0, ""),
    ("hid", "Linee nascoste", 0.0, 1.0, 0.0, ""),
    ("rim", "Contorno", 0.0, 2.0, 0.7, ""),
    ("lon", "Sfuma in lontananza", 0.0, 1.0, 0.6, ""),
    ("dlim", "Limite dove è fitto", 0.1, 1.0, 0.45, ""),
    ("corpo", "Corpo", 0.0, 2.0, 0.0, ""),
    ("liv", "Fittezza dei livelli", 4.0, 80.0, 26.0, ""),
    ("vliv", "Scorrimento dei livelli", -4.0, 4.0, 0.5, ""),
    ("vari2", "Varietà di luce tra i pezzi", 0.0, 1.0, 0.35, ""),
    ("eco", "Eco sullo sfondo", 0.0, 1.0, 0.0, ""),
    ("vita", "Vita", 0.0, 2.0, 0.5, ""),
    ("nuoto", "Nuoto (animali marini)", 0.0, 2.0, 1.0, ""),
    ("nvel", "Velocità del nuoto", 0.1, 4.0, 1.0, ""),
    ("indip", "Indipendenza degli animali", 0.0, 1.0, 1.0, ""),
    ("nois", "Ondulazione", 0.0, 1.0, 0.06, ""),
    ("nsca", "Scala dell’ondulazione", 0.5, 8.0, 2.0, ""),
    ("vnoi", "Velocità dell’ondulazione", 0.0, 5.0, 1.0, ""),
    ("gon", "Gonfiore", -0.6, 1.5, 0.0, ""),
    ("spet", "Pezzi sullo spettro", 0.0, 1.5, 0.5, ""),
    ("onda", "Forza dell’onda", 0.0, 2.0, 0.7, ""),
    ("vond", "Velocità dell’onda", 0.2, 3.0, 1.0, ""),
    ("ondA", "Onda automatica senza audio", 0.0, 30.0, 7.0, "s"),
    ("tor", "Torsione", -3.0, 3.0, 0.0, ""),
    ("esp", "Esplosione", 0.0, 1.0, 0.0, ""),
    ("dur", "Durata della nascita", 0.1, 20.0, 3.0, "s"),
    ("gini", "Punto di partenza", 0.0, 1.0, 0.1, ""),
    ("camb", "Cambia forma ogni", 0.0, 120.0, 0.0, "s"),
    ("regia", "Al cambio", 0.0, 1.0, 1.0, "regia"),
    ("dis3", "Dissolvenza senza mosh", 0.0, 4.0, 0.8, "s"),
    ("zoom", "Zoom", 0.4, 6.0, 1.0, ""),
    ("avv", "Avvicinamento lento", 0.0, 2.0, 0.3, ""),
    ("gvel", "Velocità del giro", -60.0, 60.0, 10.0, ""),
    ("yaw", "Angolo", -180.0, 180.0, 0.0, "°"),
    ("inc", "Inclinazione", -90.0, 90.0, 22.0, "°"),
    ("rol", "Rollio", -180.0, 180.0, 0.0, "°"),
    ("orb", "Oscillazione", 0.0, 2.0, 0.5, ""),
    ("cx", "Posizione orizzontale", -1.0, 1.0, 0.0, ""),
    ("cy", "Posizione verticale", -1.0, 1.0, 0.0, ""),
    ("spec", "Specchio", 0.0, 6.0, 0.0, "spec"),
    ("asse", "Asse dello specchio", -1.0, 1.0, 0.0, ""),
    ("ruo", "Rotazione dello specchio", -180.0, 180.0, 0.0, "°"),
    ("dof", "Sfocatura", 0.0, 2.0, 0.0, ""),
    ("foc", "Piano di fuoco", -1.5, 1.5, 0.55, ""),
    ("mcon", "Mosh continuo", 0.0, 1.0, 0.0, ""),
    ("mdur", "Durata ai cambi", 0.2, 8.0, 1.4, "s"),
    ("mblo", "Dimensione dei blocchi", 4.0, 80.0, 20.0, ""),
    ("mvel", "Trascinamento", 0.0, 4.0, 1.2, ""),
    ("lumi", "Luminosità", 0.2, 2.5, 1.0, ""),
    ("con", "Contrasto", 0.6, 2.5, 1.0, ""),
    ("bit", "Bitono", 0.0, 1.0, 0.0, ""),
    ("sog", "Soglia del bitono", 0.1, 1.0, 0.42, ""),
    ("lim", "Limite dei bianchi", 0.4, 1.0, 0.9, ""),
    ("abe", "Aberrazione", 0.0, 12.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 1.5, 0.12, ""),
    ("gra", "Grana", 0.0, 1.0, 0.0, ""),
    ("vig", "Vignettatura", 0.0, 1.0, 0.0, ""),
    ("inv", "Colore · Inversione", 0.0, 1.0, 0.0, "inv"),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 90.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("vrate", "Velocità generale", 0.05, 4.0, 1.0, ""),
    ("sblur", "Sfocatura · Accesa", 0.0, 1.0, 1.0, "sblur"),
    ("smosh", "Mosh · Acceso", 0.0, 1.0, 1.0, "smosh"),
    ("srot", "Giro · Acceso", 0.0, 1.0, 1.0, "srot"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 22.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 22.0, 3.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 22.0, 8.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 22.0, 12.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 23] = ["Nessuno", "Gonfiore", "Pezzi sullo spettro", "Ondulazione", "Esplosione", "Torsione", "Nuoto (animali marini)", "Spessore", "Luminosità", "Contorno", "Linee nascoste", "Corpo", "Zoom", "Velocità del giro", "Scossa", "Sfocatura", "Mosh", "Aberrazione", "Bagliore", "Soglia del bitono", "Rotazione tinta", "Mix palette A / B", "Inversione colore"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "fan" => &["Cavolfiore", "Coppa", "Anemoni", "Dita", "Rami", "Cervello", "Radiolario", "Barriera", "Pesce San Pietro", "Polpo", "Cavalluccio marino", "Medusa"],
        "copie" => &["Una", "Tre", "Cerchio di sei", "Campo di nove"],
        "tratto" => &["Triangoli", "Maglia aperta", "Punti", "Curve di livello", "Triangoli e livelli", "Livelli obliqui", "Solo contorni"],
        "regia" => &["Stessa fantasia", "Fantasia diversa"],
        "spec" => &["No", "Orizzontale", "Verticale", "Quattro parti", "Caleidoscopio 6", "Caleidoscopio 8", "Caleidoscopio 12"],
        "inv" => &["Nessuna", "Colori complementari"],
        "sblur" => &["No", "Sì"],
        "smosh" => &["No", "Sì"],
        "srot" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "wireframe",
    title: "Tessuto Wireframe",
    note: "Le maglie si preparano a parte: finché la nuova non è pronta resta quella di prima, e le uscite non rallentano. L'audio è quello scelto in Audio: col kick parte un'onda; i preset non toccano audio, velocità generale e qualità.",
    par: &WIREFRAME,
    scelte,
    cols: &["Sfondo", "Corpo", "Linee", "Accento", "Lontano"],
    col_a: &["#000000", "#2a2e38", "#c4c8d0", "#ffffff", "#5c6270"],
    col_b: &["#04040a", "#10384a", "#46d8e8", "#ff4a78", "#2438a0"],
    testi: &[],
    fissi: &["vrate", "sblur", "smosh", "srot"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Nuova forma", Act::Cmd("nuovo")),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stessa forma", Act::Caso(caso_forma)),
        ("Forma successiva", Act::Metti(|o| json!({ "fan": (num(o, "fan") as usize + 1) % 12 }))),
        ("Tratto successivo", Act::Metti(|o| json!({ "tratto": (num(o, "tratto") as usize + 1) % 7 }))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Onda", Act::Cmd("ondata")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "wireframe-preset.json",
    format: "Gaia-Wireframe-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = WIREFRAME.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
/// valori nei limiti della tabella, interi dove servono
fn fine(o: Map<String, Value>) -> Value {
    Value::Object(o.into_iter().map(|(k, v)| {
        let v = match (WIREFRAME.iter().find(|f| f.0 == k), v.as_f64()) {
            (Some(f), Some(x)) => { let x = x.clamp(f.2, f.3); json!(if f.5 == "n" || !scelte(f.5).is_empty() { x.round() } else { (x * 1000.0).round() / 1000.0 }) }
            _ => v,
        };
        (k, v)
    }).collect())
}
fn metti(o: &mut Map<String, Value>, v: &[(&str, f64)]) { for (k, x) in v { o.insert(k.to_string(), json!(x)); } }
fn un(a: &[f64]) -> f64 { a[((rnd() * a.len() as f64) as usize).min(a.len() - 1)] }
/// ogni tanto: con probabilita' `p` un valore fra a e b, se no zero
fn forse(p: f64, a: f64, b: f64) -> f64 { if q(p) { r(a, b) } else { 0.0 } }

/// forma e materia a caso, senza toccare i colori
fn forma(o: &mut Map<String, Value>, fan: f64) {
    metti(o, &[
        ("fan", fan), ("quan", r(0.6, 1.4)), ("det", r(0.6, 1.3)), ("irr", r(0.2, 1.0)), ("rug", r(0.4, 1.6)), ("slan", r(0.7, 1.5)), ("vari", r(0.1, 0.9)), ("tratto", un(&[0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 3.0, 3.0, 4.0, 5.0, 6.0])),
        ("th", r(0.7, 1.9)), ("hid", forse(0.3, 0.1, 0.6)), ("rim", r(0.3, 1.2)), ("corpo", forse(0.25, 0.3, 1.1)), ("liv", ri(16.0, 55.0)), ("nuoto", r(0.7, 1.5)), ("nvel", r(0.6, 1.5)), ("vita", r(0.2, 1.1)), ("nois", r(0.0, 0.2)), ("nsca", r(1.0, 4.0)), ("tor", forse(0.25, -1.0, 1.0)),
        ("esp", forse(0.12, 0.05, 0.25)), ("eco", forse(0.25, 0.2, 0.5)), ("inc", r(4.0, 48.0)), ("gvel", r(4.0, 16.0) * un(&[1.0, -1.0])), ("dof", forse(0.35, 0.1, 0.6)),
    ]);
    // gli animali restano delle loro proporzioni
    if fan > 7.0 { metti(o, &[("slan", 1.0)]); }
}
/// "Casuale" della pagina: tutto, con una palette nuova; ogni tanto in bianco e nero netto
fn caso_tutto(_: &Value) -> Value {
    let mut o = Map::new();
    for k in ["cx", "cy", "ruo", "asse", "bit", "con", "sog", "lumi", "tinta", "inv", "gon", "yaw", "rol", "avv", "foc"] { o.insert(k.into(), json!(num(&Value::Null, k))); }
    let fan = (rnd() * 12.0).floor().min(11.0);
    forma(&mut o, fan);
    metti(&mut o, &[
        ("spec", un(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 3.0, 4.0, 5.0])), ("copie", if fan == 7.0 { 0.0 } else { un(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0]) }), ("zoom", if q(0.35) { r(1.3, 2.8) } else { 1.0 }),
        ("giro", forse(0.35, 2.0, 12.0)), ("abe", forse(0.4, 0.0, 4.0)), ("bag", r(0.05, 0.4)),
    ]);
    o.insert("col".into(), json!(pal_random()));
    if q(0.12) {
        metti(&mut o, &[("bit", 1.0), ("con", 1.3), ("bag", 0.05), ("sog", 0.4), ("giro", 0.0)]);
        o.insert("col".into(), json!(["#020814", "#24152c", "#8088b8", "#f6e6fa", "#5c6696"]));
    }
    o.insert("nuovo".into(), json!(true));
    fine(o)
}
/// "Casuale della stessa fantasia": cambia forma e materia, non i colori
fn caso_forma(ora: &Value) -> Value {
    let mut o = Map::new();
    let fan = num(ora, "fan");
    forma(&mut o, fan);
    if fan > 7.0 { let t = o["tor"].as_f64().unwrap() * 0.3; metti(&mut o, &[("esp", 0.0), ("tor", t)]); }
    o.insert("nuovo".into(), json!(true));
    fine(o)
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let (h, s) = (r(0.0, 360.0), r(0.35, 1.0));
    vec![hsl(h + r(-40.0, 40.0), 0.6, 0.02), hsl(h + r(-30.0, 30.0), 0.6, 0.2), hsl(h, s, r(0.6, 0.76)), hsl(h + r(90.0, 240.0), 0.95, 0.72), hsl(h + r(-70.0, 70.0), 0.7, 0.36)]
}

/// le palette della pagina
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Grafite", p(["#000000", "#2a2e38", "#c4c8d0", "#ffffff", "#5c6270"])),
        ("Ciano e corallo", p(["#04040a", "#10384a", "#46d8e8", "#ff4a78", "#2438a0"])),
        ("Bitono notte", p(["#020814", "#24152c", "#8088b8", "#f6e6fa", "#5c6696"])),
        ("Mare profondo", p(["#01060c", "#0c3a5c", "#5cb4e8", "#e8fcff", "#184a90"])),
        ("Verde fosforo", p(["#000400", "#0a3c14", "#3cff78", "#e8ffe0", "#107840"])),
        ("Ambra", p(["#060300", "#4a2400", "#ffb038", "#fff4d0", "#8a4210"])),
        ("Corallo", p(["#0a0206", "#8c2038", "#ff8468", "#fff0dc", "#7a1c50"])),
        ("Neon", p(["#05020c", "#4a1050", "#ff4ab0", "#ffe078", "#4a30d0"])),
        ("Viola e arancio", p(["#04040c", "#2a2460", "#a8a0ff", "#ff9a4c", "#4038a8"])),
        ("Acido", p(["#030500", "#2c4400", "#c8ff28", "#ff50c8", "#4c8a10"])),
        ("Rosso laser", p(["#050000", "#4a0404", "#ff3028", "#ffd8c0", "#8a1010"])),
        ("Turchese e rosa", p(["#02080a", "#0c4448", "#3ce0d0", "#ff8cc8", "#186a90"])),
        ("Inchiostro su carta", p(["#d8d2c4", "#a89c88", "#1c1a20", "#a82818", "#6a6470"])),
        ("RGB", p(["#000000", "#200040", "#00ff60", "#ff0050", "#0040ff"])),
    ]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Coppa", json!({"fan":1})),
        ("Cavolfiore", json!({"fan":0,"det":0.9})),
        ("Anemoni", json!({"fan":2})),
        ("Dita", json!({"fan":3})),
        ("Barriera", json!({"fan":7,"gvel":5,"inc":22})),
        ("Dentro la coppa", json!({"fan":1,"zoom":2.6,"inc":34,"gvel":6,"avv":0.8,"dof":0.15,"foc":0.4})),
        ("Curve di livello", json!({"fan":5,"tratto":3,"liv":44,"rim":0.3,"th":1.1,"col":["#02060a","#0c3040","#46d8c8","#f0fff8","#1c5c9c"]})),
        ("Radiolario", json!({"fan":6,"hid":0.45,"rim":0.4,"col":["#04040c","#2a2460","#a8a0ff","#ff9a4c","#4038a8"]})),
        ("Rami al neon", json!({"fan":4,"th":1.3,"bag":0.5,"abe":2,"col":["#05020c","#4a1050","#ff4ab0","#ffe078","#4a30d0"]})),
        ("Come il video", json!({"fan":1,"camb":9,"regia":1,"eco":0.35,"avv":0.9})),
        ("Punti di scansione", json!({"fan":0,"tratto":2,"det":1.5,"th":1.2,"hid":0.25,"col":["#000204","#0a2c30","#78e8d0","#ffffff","#1c6c80"]})),
        ("Corallo pieno", json!({"fan":3,"corpo":1.1,"th":0.8,"rim":0.5,"col":["#0a0206","#d0304a","#ffb49a","#fff0dc","#7a1c50"]})),
        ("Esploso", json!({"fan":5,"esp":0.18,"tratto":0,"det":0.6,"hid":0.2,"col":["#030406","#1c2838","#9cc4e8","#ff6a3c","#3c5878"]})),
        ("Bitono wireframe", json!({"fan":2,"bit":1,"con":1.3,"bag":0.05,"sog":0.4,"col":["#020814","#24152c","#8088b8","#f6e6fa","#5c6696"]})),
        ("Cerchio di sei", json!({"fan":6,"copie":2,"inc":28,"gvel":8,"det":0.8,"col":["#020604","#0c3820","#6cf09c","#f4ffd8","#186048"]})),
        ("Caleidoscopio", json!({"fan":1,"spec":4,"zoom":1.5,"giro":5,"col":["#06040c","#4a1850","#ff8cc0","#ffe6f2","#6a48c8"]})),
        ("Pesce San Pietro", json!({"fan":8,"inc":6,"gvel":9,"rim":0.6,"lumi":1.35,"col":["#000000","#1c2230","#e6eaf2","#ffffff","#7a8296"]})),
        ("Polpo", json!({"fan":9,"inc":14,"gvel":7,"rim":0.6,"avv":0.15,"lumi":1.35,"col":["#000000","#1c2230","#e6eaf2","#ffffff","#7a8296"]})),
        ("Cavalluccio", json!({"fan":10,"inc":6,"gvel":10,"rim":0.7,"lumi":1.35,"col":["#000000","#1c2230","#e6eaf2","#ffffff","#7a8296"]})),
        ("Medusa", json!({"fan":11,"inc":8,"gvel":8,"rim":0.6,"avv":0.1,"lumi":1.3,"col":["#000000","#10204a","#8fd0ff","#ffffff","#3a6cff"]})),
        ("Medusa luminosa", json!({"fan":11,"inc":-14,"gvel":6,"zoom":1.25,"nuoto":1.3,"bag":0.4,"hid":0.25,"col":["#000000","#3a0a5a","#ff4ab0","#ffb01f","#3a50ff"]})),
        ("Meduse", json!({"fan":11,"copie":2,"inc":-10,"gvel":5,"nuoto":1.2,"col":["#000000","#06304a","#00c8d8","#ff5a8c","#1a3cc0"]})),
        ("Branco", json!({"fan":8,"copie":3,"inc":16,"gvel":6,"zoom":1.3,"nuoto":1.3,"col":["#000000","#0a2a6a","#1f8cff","#ff7a1f","#1a3cc0"]})),
        ("Polpo abissale", json!({"fan":9,"zoom":1.5,"inc":20,"gvel":5,"nuoto":1.3,"corpo":0.35,"bag":0.35,"col":["#000000","#4a0a5a","#ff3c8c","#ffb01f","#5a1cff"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 24, (p.palettes)().len()), (true, 14));
        // ogni valore dei preset sta nella tabella e nei suoi limiti
        for (n, v) in builtin() {
            for (k, x) in v.as_object().unwrap() {
                if k.starts_with("col") { continue; }
                let f = WIREFRAME.iter().find(|f| f.0 == k).unwrap_or_else(|| panic!("{n}: {k}"));
                assert!((f.2..=f.3).contains(&x.as_f64().unwrap()), "{n}: {k} {x}");
            }
        }
        assert_eq!(pal_random().len(), 5);
        for i in 0..800 {
            let fan = (i % 12) as f64;
            let a = caso_forma(&json!({ "fan": fan }));
            assert!(a["fan"] == json!(fan) && a.get("col").is_none() && a.get("vrate").is_none() && a["nuovo"] == json!(true));
            let b = caso_tutto(&json!({}));
            assert!(b["col"].as_array().unwrap().len() == 5 && b.get("vrate").is_none() && b["cx"] == json!(0.0));
        }
        let k = |key: &str| WIREFRAME.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("fan"), 11.0), p.text(k("tratto"), 3.0), p.text(k("dkick"), 12.0)), ("Medusa".into(), "Curve di livello".into(), "Zoom".into()));
    }
}
