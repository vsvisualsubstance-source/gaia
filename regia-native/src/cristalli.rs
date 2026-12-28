//! Tessuto Cristalli (28/12/2026): il generatore "cristalli" del motore (video-engine/src/cristalli.rs, la pagina "Tessuto
//! Cristalli" della Regia web v56). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.

use crate::linee::q;
use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const CRISTALLI: [Par; 75] = [
    ("fan", "Forma", 0.0, 6.0, 1.0, "fan"),
    ("dens", "Densità", 0.1, 2.5, 1.0, ""),
    ("alt", "Altezza", 0.2, 2.5, 1.0, ""),
    ("spe", "Spessore", 0.3, 3.0, 1.0, ""),
    ("ram", "Ramificazione", 0.0, 2.5, 1.0, ""),
    ("ang", "Angolo dei rami", 15.0, 100.0, 55.0, "°"),
    ("reg", "Regolarità dei rami", 0.0, 1.0, 0.35, ""),
    ("dis", "Disordine", 0.0, 2.0, 1.0, ""),
    ("nod", "Noduli", 0.0, 2.5, 1.0, ""),
    ("cro", "Crosta", 0.0, 2.5, 1.0, ""),
    ("lati", "Lati", 0.0, 3.0, 0.0, "lati"),
    ("cic", "A fine crescita", 0.0, 3.0, 0.0, "cic"),
    ("regia", "Regia", 0.0, 1.0, 0.0, "regia"),
    ("dur", "Durata della crescita", 1.0, 120.0, 14.0, "s"),
    ("ten", "Tenuta", 0.0, 60.0, 3.0, "s"),
    ("gini", "Punto di partenza", 0.0, 0.9, 0.3, ""),
    ("dis3", "Dissolvenza tra i cicli", 0.0, 4.0, 0.4, "s"),
    ("fspe", "Spessore del filo", 0.2, 2.5, 1.0, ""),
    ("fstr", "Striature", 0.0, 1.0, 0.8, ""),
    ("flu", "Lucentezza", 0.0, 1.5, 0.75, ""),
    ("ori", "Il ghiaccio parte", 0.0, 3.0, 0.0, "ori"),
    ("las", "Ghiaccio · Lastra", 0.0, 1.5, 1.0, ""),
    ("fra", "Ghiaccio · Fratture", 0.0, 1.5, 0.6, ""),
    ("fin", "Ghiaccio · Finezza della brina", 0.3, 3.0, 1.0, ""),
    ("zoom", "Zoom", 0.8, 5.0, 1.0, ""),
    ("cx", "Posizione orizzontale", -2.0, 2.0, 0.0, ""),
    ("cy", "Posizione verticale", -1.5, 1.5, 0.0, ""),
    ("scor", "Scorrimento", -2.0, 2.0, 0.15, ""),
    ("orb", "Oscillazione della camera", 0.0, 2.0, 0.5, ""),
    ("spec", "Specchio", 0.0, 6.0, 0.0, "spec"),
    ("asse", "Asse dello specchio", -1.0, 1.0, 0.0, ""),
    ("ruo", "Rotazione", -180.0, 180.0, 0.0, "°"),
    ("lumi", "Luminosità", 0.2, 2.5, 1.25, ""),
    ("lang", "Angolo della luce", 0.0, 360.0, 120.0, "°"),
    ("lgir", "Giro della luce", 0.0, 60.0, 8.0, ""),
    ("rif", "Riflessi", 0.0, 2.5, 1.0, ""),
    ("sci", "Scintillio", 0.0, 2.0, 0.45, ""),
    ("vsci", "Velocità dello scintillio", 0.0, 4.0, 1.0, ""),
    ("facc", "Finezza delle faccette", 0.2, 8.0, 1.6, ""),
    ("tras", "Trasparenza", 0.0, 1.5, 0.6, ""),
    ("irr", "Bordi irregolari", 0.0, 1.4, 0.8, ""),
    ("omb", "Ombra in profondità", 0.0, 1.0, 0.7, ""),
    ("vari", "Varietà di tono", 0.0, 1.0, 0.7, ""),
    ("dof", "Sfocatura", 0.0, 2.0, 0.6, ""),
    ("foc", "Piano di fuoco", -1.5, 1.5, 0.1, ""),
    ("mcon", "Mosh continuo", 0.0, 1.0, 0.0, ""),
    ("mdur", "Durata ai cambi", 0.2, 8.0, 1.6, "s"),
    ("mblo", "Dimensione dei blocchi", 4.0, 80.0, 20.0, ""),
    ("mvel", "Trascinamento", 0.0, 4.0, 1.2, ""),
    ("con", "Contrasto", 0.6, 2.5, 1.25, ""),
    ("bit", "Bitono", 0.0, 1.0, 0.0, ""),
    ("sog", "Soglia del bitono", 0.1, 1.0, 0.42, ""),
    ("lim", "Limite dei bianchi", 0.4, 1.0, 0.92, ""),
    ("abe", "Aberrazione", 0.0, 12.0, 2.5, ""),
    ("bag", "Bagliore", 0.0, 1.5, 0.18, ""),
    ("gra", "Grana", 0.0, 1.0, 0.12, ""),
    ("vig", "Vignettatura", 0.0, 1.0, 0.2, ""),
    ("inv", "Colore · Inversione", 0.0, 1.0, 0.0, "inv"),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 90.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("vrate", "Velocità generale", 0.05, 4.0, 1.0, ""),
    ("sblur", "Sfocatura · Accesa", 0.0, 1.0, 1.0, "sblur"),
    ("smosh", "Mosh · Acceso", 0.0, 1.0, 1.0, "smosh"),
    ("sfilo", "Filo · Acceso", 0.0, 1.0, 1.0, "sfilo"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 19.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 19.0, 0.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 19.0, 6.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 19.0, 3.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 20] = ["Nessuno", "Altezza dei cristalli", "Spessore", "Spinta di crescita", "Luminosità", "Riflessi", "Scintillio", "Zoom", "Scossa", "Scorrimento", "Sfocatura", "Piano di fuoco", "Mosh", "Aberrazione", "Bagliore", "Soglia del bitono", "Rotazione tinta", "Mix palette A / B", "Inversione colore", "Fratture del ghiaccio"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "fan" => &["Filo incrostato", "Foresta", "Aghi", "Felci", "Macro", "Stella", "Ghiaccio"],
        "lati" => &["Automatico", "Sopra", "Sotto", "Sopra e sotto"],
        "cic" => &["Nuovo cristallo", "Ricresce uguale", "Resta cresciuto", "Si ritira e ricresce"],
        "regia" => &["Stessa fantasia", "Cambia fantasia a ogni ciclo"],
        "ori" => &["Da punti sparsi", "Dai bordi", "Dal centro", "Dal basso"],
        "spec" => &["No", "Orizzontale", "Verticale", "Quattro parti", "Caleidoscopio 6", "Caleidoscopio 8", "Caleidoscopio 12"],
        "inv" => &["Nessuna", "Colori complementari"],
        "sblur" => &["No", "Sì"],
        "smosh" => &["No", "Sì"],
        "sfilo" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "cristalli",
    title: "Tessuto Cristalli",
    note: "I cristalli si seminano a parte: le uscite non rallentano. La forma Ghiaccio con qualità 4K pieno è troppo pesante per molte schede: lasciala su Normale. L'audio è quello scelto in Audio: il kick spinge la crescita; i preset non toccano audio, velocità generale e qualità.",
    par: &CRISTALLI,
    scelte,
    cols: &["Ombra", "Corpo", "Chiaro", "Riflessi", "Filo"],
    col_a: &["#04050a", "#7a5630", "#dcb478", "#fff0cf", "#1c78a8"],
    col_b: &["#04040a", "#5a34a0", "#b48cf0", "#f0dcff", "#a0b41e"],
    testi: &[],
    fissi: &["vrate", "sblur", "smosh", "sfilo"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Nuovo cristallo", Act::Cmd("nuovo")),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stessa forma", Act::Caso(caso_forma)),
        ("Forma successiva", Act::Metti(|o| json!({ "fan": (num(o, "fan") as usize + 1) % 7 }))),
        ("Specchio successivo", Act::Metti(|o| json!({ "spec": (num(o, "spec") as usize + 1) % 7 }))),
        ("Inverti colori", Act::Cmd("invert")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "cristalli-preset.json",
    format: "Gaia-Cristalli-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = CRISTALLI.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
/// valori nei limiti della tabella, interi dove servono
fn fine(o: Map<String, Value>) -> Value {
    Value::Object(o.into_iter().map(|(k, v)| {
        let v = match (CRISTALLI.iter().find(|f| f.0 == k), v.as_f64()) {
            (Some(f), Some(x)) => { let x = x.clamp(f.2, f.3); json!(if f.5 == "n" || !scelte(f.5).is_empty() { x.round() } else { (x * 1000.0).round() / 1000.0 }) }
            _ => v,
        };
        (k, v)
    }).collect())
}
fn metti(o: &mut Map<String, Value>, v: &[(&str, f64)]) { for (k, x) in v { o.insert(k.to_string(), json!(x)); } }
fn un(a: &[f64]) -> f64 { a[((rnd() * a.len() as f64) as usize).min(a.len() - 1)] }

/// forma e materia a caso, senza toccare i colori
fn forma(o: &mut Map<String, Value>, fan: f64) {
    metti(o, &[
        ("fan", fan), ("dens", r(0.6, 1.5)), ("alt", r(0.75, 1.3)), ("spe", r(0.75, 1.5)), ("ram", r(0.4, 1.6)), ("ang", r(32.0, 78.0)), ("reg", if fan == 3.0 || fan == 5.0 { r(0.6, 1.0) } else { r(0.0, 0.75) }), ("dis", r(0.5, 1.4)),
        ("nod", r(0.3, 1.8)), ("cro", r(0.4, 1.6)), ("facc", r(1.0, 4.5)), ("tras", r(0.3, 1.0)), ("irr", r(0.4, 1.1)), ("vari", r(0.3, 0.9)), ("lang", r(0.0, 360.0)), ("rif", r(0.6, 1.5)), ("sci", r(0.2, 0.9)),
        ("dof", if fan == 4.0 { r(0.6, 1.3) } else { r(0.2, 0.9) }), ("foc", r(-0.3, 0.5)), ("fspe", r(0.6, 1.5)), ("fstr", r(0.5, 1.0)), ("fra", r(0.2, 1.0)), ("fin", r(0.6, 1.7)), ("las", 1.0), ("ori", (rnd() * 4.0).floor().min(3.0)),
    ]);
    if fan == 6.0 { metti(o, &[("dof", r(0.1, 0.5)), ("foc", 0.0), ("reg", r(0.5, 1.0)), ("cro", r(0.2, 1.2))]); }
}
/// "Casuale" della pagina: tutto, con una palette nuova; ogni tanto in bianco e nero netto
fn caso_tutto(_: &Value) -> Value {
    let mut o = Map::new();
    for k in ["cx", "cy", "ruo", "asse", "lati", "bit", "sog", "tinta", "inv", "omb", "vig"] { o.insert(k.into(), json!(num(&Value::Null, k))); }
    forma(&mut o, (rnd() * 7.0).floor().min(6.0));
    metti(&mut o, &[
        ("spec", un(&[0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 3.0, 4.0, 5.0])), ("scor", r(-0.4, 0.4)), ("zoom", if q(0.35) { r(1.2, 2.2) } else { 1.0 }), ("giro", if q(0.5) { r(2.0, 14.0) } else { 0.0 }), ("abe", r(0.0, 4.0)), ("bag", r(0.05, 0.35)), ("con", r(1.05, 1.4)),
    ]);
    o.insert("col".into(), json!(pal_random()));
    if q(0.28) {
        metti(&mut o, &[("bit", 1.0), ("con", 1.35), ("abe", 0.0), ("bag", 0.05), ("omb", 0.55), ("flu", 0.5), ("sog", 0.48), ("facc", 1.1), ("gra", 0.05), ("giro", 0.0)]);
        o.insert("col".into(), json!(["#020814", "#24152c", "#5c6696", "#f6e6fa", "#747cb0"]));
    }
    o.insert("nuovo".into(), json!(true));
    fine(o)
}
/// "Casuale della stessa fantasia": cambia forma e materia, non i colori
fn caso_forma(ora: &Value) -> Value {
    let mut o = Map::new();
    forma(&mut o, num(ora, "fan"));
    o.insert("nuovo".into(), json!(true));
    fine(o)
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let (h, s) = (r(0.0, 360.0), r(0.45, 1.0));
    vec![hsl(h + r(-40.0, 40.0), 0.6, 0.025), hsl(h, s * 0.8, r(0.3, 0.42)), hsl(h + r(-25.0, 35.0), s, r(0.62, 0.72)), hsl(h + r(-30.0, 60.0), 0.9, 0.92), hsl(h + r(140.0, 220.0), 0.85, r(0.38, 0.52))]
}

/// le palette della pagina
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Rame e blu", p(["#04050a", "#7a5630", "#dcb478", "#fff0cf", "#1c78a8"])),
        ("Ametista e lime", p(["#04040a", "#5a34a0", "#b48cf0", "#f0dcff", "#a0b41e"])),
        ("Argento e arancio", p(["#04050c", "#4a56a8", "#a9b6f2", "#f0f2ff", "#e07a28"])),
        ("Verderame", p(["#02080a", "#2a7a74", "#86d0bc", "#e6fff6", "#b0286e"])),
        ("Smeraldo", p(["#010806", "#128a62", "#5ee0ac", "#e2fff2", "#c02888"])),
        ("Oro", p(["#060402", "#9a5c1e", "#e6b04c", "#fff0c0", "#1c78a8"])),
        ("Bitono notte", p(["#020814", "#24152c", "#5c6696", "#f6e6fa", "#747cb0"])),
        ("Bitono seppia", p(["#060302", "#2a1810", "#8a6a4c", "#f4e2c4", "#f4e2c4"])),
        ("Ghiaccio", p(["#02060c", "#2a78a8", "#8cd4f0", "#ecfbff", "#e07a28"])),
        ("Cinabro", p(["#080203", "#b02418", "#ff7a4c", "#ffe0c8", "#189a96"])),
        ("Rosa e petrolio", p(["#070309", "#a82878", "#ff8cc0", "#ffe6f2", "#28b4a0"])),
        ("Acido", p(["#040700", "#5a9a00", "#c8ff28", "#f6ffd0", "#a01ee0"])),
        ("RGB verde", p(["#000400", "#00a01e", "#00ff50", "#c8ffd8", "#ff0050"])),
        ("RGB blu", p(["#00000a", "#0a28e0", "#3c82ff", "#d2e6ff", "#ff5a00"])),
    ]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Rame e filo", json!({"fan":0,"spec":1,"giro":6,"ten":2})),
        ("Foresta specchiata", json!({"fan":1,"spec":1,"giro":6,"col":["#04050c","#4a56a8","#a9b6f2","#f0f2ff","#e07a28"]})),
        ("Prato viola", json!({"fan":2,"spec":1,"giro":4,"col":["#06040c","#6a48a8","#b898ee","#f4e4ff","#a0b41e"]})),
        ("Felci d’oro", json!({"fan":3,"spec":1,"reg":0.85,"col":["#060402","#9a5c1e","#e6b04c","#fff0c0","#1c78a8"]})),
        ("Macro smeraldo", json!({"fan":4,"spec":1,"dof":1,"col":["#010806","#128a62","#5ee0ac","#e2fff2","#c02888"]})),
        ("Bitono filo", json!({"fan":0,"bit":1,"con":1.35,"abe":0,"bag":0.05,"omb":0.55,"flu":0.5,"sog":0.48,"facc":1.1,"gra":0.05,"col":["#020814","#24152c","#5c6696","#f6e6fa","#747cb0"]})),
        ("Bitono foresta", json!({"fan":1,"bit":1,"con":1.35,"abe":0,"bag":0.05,"omb":0.55,"flu":0.5,"sog":0.48,"facc":1.1,"gra":0.05,"col":["#020814","#24152c","#5c6696","#f6e6fa","#747cb0"]})),
        ("Bitono macro", json!({"fan":4,"dof":0.7,"bit":1,"con":1.35,"abe":0,"bag":0.05,"omb":0.55,"flu":0.5,"sog":0.48,"facc":1.1,"gra":0.05,"col":["#020814","#24152c","#5c6696","#f6e6fa","#747cb0"]})),
        ("Come il video", json!({"fan":0,"regia":1,"spec":1,"giro":9,"dur":7,"ten":0.5,"gini":0.32})),
        ("Bitono, regia", json!({"fan":1,"regia":1,"dur":7,"ten":0.5,"gini":0.32,"bit":1,"con":1.35,"abe":0,"bag":0.05,"omb":0.55,"flu":0.5,"sog":0.48,"facc":1.1,"gra":0.05,"col":["#020814","#24152c","#5c6696","#f6e6fa","#747cb0"]})),
        ("Stella di brina", json!({"fan":5,"reg":0.9,"scor":0,"col":["#02060c","#2a78a8","#8cd4f0","#ecfbff","#e07a28"]})),
        ("Caleidoscopio", json!({"fan":3,"spec":4,"giro":8,"reg":0.7,"dens":1.6,"col":["#06040c","#a82878","#ff8cc0","#ffe6f2","#28b4a0"]})),
        ("Ghiaccio", json!({"fan":6,"reg":0.6,"vig":0,"dof":0.3,"foc":0,"scor":0.08,"orb":0.35,"col":["#010812","#0e4a78","#6cbce0","#e8f8ff","#1a8c8c"]})),
        ("Ghiaccio dai bordi", json!({"fan":6,"ori":1,"reg":0.7,"vig":0,"dof":0.3,"foc":0,"scor":0,"orb":0.3,"spec":3,"fra":0.8,"giro":3,"col":["#04040e","#3c3c9c","#94a0f0","#eef0ff","#a0288c"]})),
        ("Ghiaccio nero", json!({"fan":6,"reg":0.5,"vig":0,"dof":0.2,"foc":0,"fra":1.1,"tras":0.25,"las":0.75,"cro":0.4,"scor":0.1,"col":["#010204","#16242e","#5c8496","#dcf0f6","#0c5064"]})),
        ("Bitono ghiaccio", json!({"fan":6,"reg":0.7,"vig":0,"foc":0,"bit":1,"con":1.35,"abe":0,"bag":0.05,"omb":0.55,"flu":0.5,"sog":0.56,"facc":1.1,"gra":0.05,"col":["#020814","#24152c","#5c6696","#f6e6fa","#747cb0"],"dof":0.2})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 16, (p.palettes)().len()), (true, 14));
        // ogni valore dei preset sta nella tabella e nei suoi limiti
        for (n, v) in builtin() {
            for (k, x) in v.as_object().unwrap() {
                if k.starts_with("col") { continue; }
                let f = CRISTALLI.iter().find(|f| f.0 == k).unwrap_or_else(|| panic!("{n}: {k}"));
                assert!((f.2..=f.3).contains(&x.as_f64().unwrap()), "{n}: {k} {x}");
            }
        }
        assert_eq!(pal_random().len(), 5);
        for i in 0..700 {
            let fan = (i % 7) as f64;
            let a = caso_forma(&json!({ "fan": fan }));
            assert!(a["fan"] == json!(fan) && a.get("col").is_none() && a.get("vrate").is_none() && a["nuovo"] == json!(true));
            let b = caso_tutto(&json!({}));
            assert!(b["col"].as_array().unwrap().len() == 5 && b.get("vrate").is_none() && b["cx"] == json!(0.0));
        }
        let k = |key: &str| CRISTALLI.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("fan"), 6.0), p.text(k("cic"), 3.0), p.text(k("dkick"), 3.0)), ("Ghiaccio".into(), "Si ritira e ricresce".into(), "Spinta di crescita".into()));
    }
}
