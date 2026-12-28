//! Tessuto Fluido (28/12/2026): il generatore "fluido" del motore (video-engine/src/fluido.rs, la pagina "Tessuto
//! Fluido" della Regia web v56). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.
//! "Gocce per snare" della pagina non c'e': il motore non riconosce lo snare.

use crate::linee::{q, ri, se};
use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const FLUIDO: [Par; 71] = [
    ("tipo", "Superficie", 0.0, 6.0, 0.0, "tipo"),
    ("amp", "Altezza delle onde", 0.0, 0.4, 0.1, ""),
    ("scala", "Grandezza delle onde", 0.2, 6.0, 0.62, ""),
    ("vonde", "Velocità delle onde", 0.0, 4.0, 1.0, ""),
    ("cres", "Creste affilate", 0.0, 1.0, 0.15, ""),
    ("det", "Dettaglio", 1.0, 6.0, 2.6, ""),
    ("warp", "Turbolenza", 0.0, 2.0, 0.6, ""),
    ("stira", "Allungamento", 0.3, 4.0, 1.8, ""),
    ("vento", "Corrente", 0.0, 2.0, 0.15, ""),
    ("vdir", "Direzione della corrente", 0.0, 360.0, 335.0, "°"),
    ("sim", "Simmetria (cimatica, vortice)", 2.0, 12.0, 5.0, ""),
    ("gdis", "Dove cadono", 0.0, 6.0, 0.0, "gdis"),
    ("pio", "Pioggia", 0.0, 40.0, 1.5, ""),
    ("gk", "Gocce sul kick", 0.0, 12.0, 1.0, "n"),
    ("gr", "Dimensione delle gocce", 0.02, 0.4, 0.09, ""),
    ("gf", "Forza dell’impatto", 0.0, 3.0, 1.0, ""),
    ("anelli", "Numero di anelli", 0.5, 8.0, 2.0, ""),
    ("vanel", "Velocità degli anelli", 0.2, 3.0, 1.1, ""),
    ("dur", "Durata degli anelli", 0.2, 12.0, 2.2, "s"),
    ("visc", "Viscosità", 0.0, 1.0, 0.08, ""),
    ("gar", "Area", 0.1, 1.0, 0.95, ""),
    ("cad", "Gocce in caduta visibili", 0.0, 1.0, 0.0, "sino"),
    ("nsch", "Schizzi per goccia", 0.0, 40.0, 4.0, "n"),
    ("hsch", "Altezza degli schizzi", 0.05, 2.0, 0.35, ""),
    ("mate", "Materia", 0.0, 4.0, 0.0, "mate"),
    ("luce", "Luce", 0.0, 2.0, 1.0, ""),
    ("cop", "Ampiezza dei riflessi", 2.0, 80.0, 20.0, "°"),
    ("mor", "Morbidezza dei riflessi", 0.01, 1.0, 0.22, ""),
    ("cavo", "Riflessi cavi", 0.0, 1.0, 0.35, ""),
    ("piat", "Buio sull’acqua piatta", 0.0, 1.0, 1.0, ""),
    ("laz", "Direzione della luce", -180.0, 180.0, 125.0, "°"),
    ("lel", "Altezza della luce", 2.0, 90.0, 64.0, "°"),
    ("luce2", "Seconda luce", 0.0, 2.0, 0.0, ""),
    ("rim", "Linee sulle creste", 0.0, 2.0, 1.0, ""),
    ("bw", "Spessore delle linee", 0.02, 0.6, 0.24, ""),
    ("corpo", "Corpo del liquido", 0.0, 1.0, 0.6, ""),
    ("liv", "Densità delle curve di livello", 1.0, 40.0, 12.0, ""),
    ("neb", "Buio in lontananza", 0.0, 2.0, 0.3, ""),
    ("elev", "Camera · Inclinazione", 6.0, 89.0, 33.0, "°"),
    ("dist", "Camera · Distanza", 1.0, 10.0, 4.0, ""),
    ("fov", "Camera · Campo visivo", 12.0, 90.0, 31.0, "°"),
    ("yaw", "Camera · Rotazione", -180.0, 180.0, 0.0, "°"),
    ("incl", "Camera · Orizzonte inclinato", -45.0, 45.0, 0.0, "°"),
    ("giroc", "Camera · Giro automatico", -20.0, 20.0, 0.0, ""),
    ("ond", "Camera · Ondeggiamento", 0.0, 2.0, 0.25, ""),
    ("zoom", "Zoom", 1.0, 3.0, 1.0, ""),
    ("scia", "Scia", 0.0, 0.98, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.12, ""),
    ("sep", "Separazione RGB", 0.0, 30.0, 0.0, "px"),
    ("cont", "Contrasto", 0.6, 2.5, 1.05, ""),
    ("grana", "Grana", 0.0, 0.5, 0.03, ""),
    ("vign", "Vignetta", 0.0, 1.0, 0.15, ""),
    ("lim", "Limite del bianco", 0.03, 0.6, 0.24, ""),
    ("inv", "Colore · Inversione", 0.0, 1.0, 0.0, "inv"),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("vel", "Velocità generale", 0.05, 3.0, 1.0, ""),
    ("sw", "Superficie · Accesa", 0.0, 1.0, 1.0, "sino"),
    ("sg", "Gocce · Accese", 0.0, 1.0, 1.0, "sino"),
    ("ss", "Schizzi · Accesi", 0.0, 1.0, 1.0, "sino"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 18.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 18.0, 5.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 18.0, 6.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 18.0, 8.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 19] = ["Nessuno", "Altezza delle onde", "Grandezza delle onde", "Velocità delle onde", "Creste affilate", "Turbolenza", "Pioggia", "Forza delle gocce", "Luce", "Ampiezza dei riflessi", "Linee sulle creste", "Zoom", "Scossa", "Scia", "Bagliore", "Separazione RGB", "Rotazione tinta", "Mix palette A / B", "Inversione colore"];
pub const TIPI: [&str; 7] = ["Increspature", "Mare", "Seta", "Cimatica", "Vortice", "Bolle", "Calma (solo gocce)"];
pub const MATE: [&str; 5] = ["Nero lucido", "Mercurio", "Olio", "Curve di livello", "Caustiche"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "tipo" => &TIPI,
        "mate" => &MATE,
        "gdis" => &["Sparse", "Al centro", "In cerchio", "A griglia", "In fila", "A spirale", "Spettro audio"],
        "inv" => &["Nessuna", "Colori complementari"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "fluido",
    title: "Tessuto Fluido",
    note: "L'acqua la simula il motore. L'audio è quello scelto in Audio: col kick cadono gocce grosse; i preset non toccano audio, velocità generale e qualità. \"4K pieno\" pesa quattro volte la qualità normale.",
    par: &FLUIDO,
    scelte,
    cols: &["Luce", "Seconda luce", "Creste", "Corpo", "Fondo"],
    col_a: &["#eceae4", "#8f9aa6", "#dcdad4", "#08080a", "#000000"],
    col_b: &["#ff3a14", "#ffb400", "#ff7a50", "#1c0402", "#040000"],
    testi: &[],
    fissi: &["vel", "sw", "sg", "ss"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Calma l'acqua", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stessa superficie", Act::Caso(caso_forma)),
        ("Superficie successiva", Act::Metti(|o| json!({ "tipo": (num(o, "tipo") as usize + 1) % TIPI.len() }))),
        ("Materia successiva", Act::Metti(|o| json!({ "mate": (num(o, "mate") as usize + 1) % MATE.len() }))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Goccia", Act::Cmd("goccia")),
        ("Dieci gocce", Act::Cmd("dieci")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "fluido-preset.json",
    format: "Gaia-Fluido-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = FLUIDO.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
const CAMERA: [&str; 7] = ["elev", "dist", "fov", "yaw", "incl", "giroc", "ond"];
const RESTA: [&str; 9] = ["inv", "tinta", "giro", "mix", "dis2", "vel", "sw", "sg", "ss"];

/// variazioni attorno a un preset, tenute dove l'acqua resta leggibile
fn varia(o: &mut HashMap<&'static str, f64>) {
    for (k, a, b) in [("amp", 0.7, 1.35), ("scala", 0.6, 1.7), ("vonde", 0.6, 1.5), ("stira", 0.7, 1.5), ("gr", 0.7, 1.5), ("gf", 0.7, 1.4), ("anelli", 0.6, 1.6), ("dur", 0.7, 1.6), ("cop", 0.75, 1.25), ("bw", 0.7, 1.4), ("liv", 0.6, 1.5)] {
        *o.get_mut(k).unwrap() *= r(a, b);
    }
    if q(0.5) { o.insert("cres", r(0.0, 0.5)); }
    if !q(0.6) { o.insert("gdis", (rnd() * 6.0).floor().min(5.0)); }
    let si = |b: bool| if b { 1.0 } else { 0.0 };
    for (k, v) in [
        ("det", r(1.3, 3.8)), ("warp", r(0.0, 1.2)), ("vdir", ri(0.0, 360.0)), ("sim", ri(2.0, 9.0)), ("pio", if q(0.2) { r(8.0, 24.0) } else { r(0.0, 3.0) }), ("cavo", r(0.0, 0.8)), ("mor", r(0.08, 0.5)),
        ("laz", if q(0.5) { -1.0 } else { 1.0 } * r(70.0, 160.0).round()), ("lel", ri(50.0, 74.0)), ("luce2", se(0.5, 0.2, 0.8)), ("rim", r(0.2, 1.1)), ("nsch", ri(0.0, 8.0)), ("hsch", r(0.15, 0.6)), ("cad", si(q(0.35))),
        ("gk", ri(1.0, 3.0)), ("scia", se(0.2, 0.6, 0.9)), ("bag", if q(0.4) { r(0.2, 0.8) } else { 0.12 }), ("sep", se(0.2, 2.0, 9.0)), ("lim", 0.24),
    ] { o.insert(k, v); }
}
/// i valori di un preset, senza quelli che il casuale non tocca
fn da(b: &Value) -> HashMap<&'static str, f64> {
    FLUIDO.iter().filter(|f| !RESTA.contains(&f.0) && f.0 != "res" && !f.1.starts_with("Audio")).map(|f| (f.0, num(b, f.0))).collect()
}
fn fine(o: HashMap<&'static str, f64>) -> Value {
    Value::Object(FLUIDO.iter().filter_map(|f| {
        let x = o.get(f.0)?.clamp(f.2, f.3);
        Some((f.0.to_string(), json!(if f.5 == "n" || !scelte(f.5).is_empty() { x.round() } else { (x * 1000.0).round() / 1000.0 })))
    }).collect::<Map<_, _>>())
}
fn uno(fab: &[(&'static str, Value)]) -> Value {
    fab.get(((rnd() * fab.len() as f64) as usize).min(fab.len().saturating_sub(1))).map_or(json!({}), |p| p.1.clone())
}

/// "Casuale" della pagina: un preset qualsiasi variato, a volte un'altra materia, una palette nuova
fn caso_tutto(_: &Value) -> Value {
    let mut o = da(&uno(&builtin()));
    let (elev, dist) = (o["elev"], o["dist"]);
    varia(&mut o);
    if q(0.35) { o.insert("mate", (rnd() * 5.0).floor().min(4.0)); }
    o.insert("elev", (elev * r(0.8, 1.3)).min(80.0));
    o.insert("dist", dist * r(0.7, 1.3));
    o.insert("zoom", 1.0);
    let mut v = fine(o);
    v["col"] = json!(pal_random());
    v
}
/// "Casuale della stessa fantasia": stessa superficie, materia, colori e camera
fn caso_forma(ora: &Value) -> Value {
    let (tipo, mate) = (num(ora, "tipo"), num(ora, "mate"));
    let fab: Vec<_> = builtin().into_iter().filter(|p| num(&p.1, "tipo") == tipo && num(&p.1, "mate") == mate).collect();
    // nessun preset fatto cosi': si varia da quello che c'e'
    let base = if fab.is_empty() { json!({ "amp": num(ora, "amp"), "scala": num(ora, "scala") }) } else { uno(&fab) };
    let mut o = da(&base);
    varia(&mut o);
    o.insert("tipo", tipo);
    o.insert("mate", mate);
    for k in CAMERA { o.remove(k); }
    fine(o)
}

/// le palette della pagina: luce, seconda luce, creste, corpo, fondo
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Bianco su nero", p(["#eceae4", "#8f9aa6", "#dcdad4", "#08080a", "#000000"])),
        ("Brace", p(["#ff3a14", "#ffb400", "#ff7a50", "#1c0402", "#040000"])),
        ("Rosso", p(["#ff2a2a", "#ff7a5a", "#ff2a2a", "#240202", "#050000"])),
        ("Verde laboratorio", p(["#a0ffc0", "#62e08a", "#62e08a", "#04140a", "#000401"])),
        ("Notte", p(["#cfe4ff", "#3a6ea8", "#7fb0e0", "#061426", "#01040a"])),
        ("RGB", p(["#ff0040", "#00ff60", "#0060ff", "#060010", "#000000"])),
        ("CMY", p(["#00ffff", "#ff00ff", "#ffff00", "#0a0010", "#000000"])),
        ("Magma", p(["#ffc000", "#ff2400", "#ff5a00", "#3c0400", "#080000"])),
        ("Abisso", p(["#40ffd0", "#3c50ff", "#00c8ff", "#001a3c", "#00040c"])),
        ("Acido", p(["#c8ff00", "#ff00a0", "#ff5a00", "#0c1400", "#020400"])),
        ("Tramonto", p(["#ff8200", "#0050c8", "#ff1478", "#28021e", "#060008"])),
        ("Petrolio", p(["#00e6b4", "#ff2896", "#ffaa00", "#0a0610", "#020104"])),
        ("Oro e notte", p(["#ffc850", "#7040ff", "#ffaa00", "#0a0428", "#020008"])),
        ("Corallo", p(["#ff5028", "#00aabe", "#ffb400", "#00242c", "#000608"])),
    ]
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    let k = h + r(40.0, 300.0);
    vec![hsl(h, 1.0, 0.6), hsl(k, 1.0, 0.55), hsl(if q(0.5) { h + 20.0 } else { k }, 1.0, 0.6), hsl(if q(0.5) { h } else { k }, 0.9, r(0.03, 0.13)), hsl(h, 0.8, 0.012)]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Acqua nera", json!({})),
        ("Pioggia fitta", json!({"pio":22,"gr":0.06,"gf":0.8,"anelli":1.5,"amp":0.045,"det":2,"cad":1,"nsch":3,"hsch":0.22})),
        ("Stagno", json!({"tipo":6,"amp":0.05,"pio":1.4,"gr":0.11,"gf":1.1,"anelli":4,"dur":5,"vanel":0.8,"elev":38,"cop":20,"luce2":0.6,"rim":0.8,"nsch":8,"gk":1})),
        ("Goccia lenta", json!({"tipo":6,"amp":0.03,"gdis":1,"pio":0.35,"gr":0.11,"gf":1.7,"anelli":4.5,"dur":4,"vanel":0.7,"luce2":0.6,"dist":2.7,"elev":24,"nsch":20,"hsch":0.55,"cad":1,"cop":26,"cavo":0.5,"gk":1})),
        ("Mare di notte", json!({"tipo":1,"amp":0.13,"scala":1.5,"det":4,"cres":0.6,"elev":22,"dist":4.5,"neb":0.6,"cop":18,"pio":0,"col":["#cfe4ff","#3a6ea8","#7fb0e0","#061426","#01040a"]})),
        ("Mercurio", json!({"tipo":0,"mate":1,"amp":0.1,"scala":2.6,"det":1.4,"cres":0,"corpo":0.8,"luce2":0.8,"cop":15,"pio":0.8,"gr":0.14,"gf":1.3,"nsch":9,"col":["#eceeee","#8c98a6","#c8ccd2","#2c313a","#030405"]})),
        ("Petrolio", json!({"tipo":2,"mate":2,"amp":0.08,"scala":2,"det":1.6,"luce":1,"cop":13,"rim":0.5,"vonde":0.6,"corpo":0.4,"pio":0.8,"col":["#00e6b4","#ff2896","#ffaa00","#0a0610","#020104"]})),
        ("Seta liquida", json!({"tipo":2,"amp":0.12,"scala":2.4,"cres":0.35,"det":1.5,"vonde":0.6,"cop":22,"cavo":0,"mor":0.7,"rim":0.5,"corpo":1,"pio":0.4,"col":["#ff4a28","#ffb400","#ff7a50","#5a0a06","#080000"]})),
        ("Cimatica", json!({"tipo":3,"amp":0.035,"scala":0.95,"sim":5,"cres":0.1,"elev":58,"lel":34,"laz":165,"luce2":0.8,"mor":0.12,"vento":0,"warp":0.1,"cop":14,"gdis":1,"pio":0,"nsch":0,"gk":1})),
        ("Vortice", json!({"tipo":4,"amp":0.13,"scala":1.4,"sim":3,"elev":48,"lel":42,"vento":0,"det":2.2,"stira":1,"cop":20,"pio":0,"gdis":2})),
        ("Bolle", json!({"tipo":5,"amp":0.17,"scala":1.7,"det":2,"elev":42,"lel":45,"cres":0,"warp":0.2,"cop":17,"cavo":0.6,"rim":1,"vonde":0.7,"pio":0.5,"col":["#c8ff00","#00c8ff","#62e08a","#04140a","#000401"]})),
        ("Curve di livello", json!({"mate":3,"amp":0.12,"scala":2.8,"det":1.8,"cres":0,"elev":52,"liv":14,"rim":0.3,"vonde":0.5,"pio":1,"gr":0.14,"bag":0.3,"cop":10,"col":["#e4e0f2","#62e08a","#62e08a","#04100a","#000000"]})),
        ("Caustiche", json!({"mate":4,"amp":0.05,"scala":1.8,"det":1.6,"elev":76,"lel":30,"cres":0,"luce":0.9,"rim":0,"bag":0.5,"pio":1,"gr":0.12,"nsch":0,"col":["#d8fff4","#00b4dc","#40ffd0","#002a44","#000a14"]})),
        ("Spettro", json!({"tipo":6,"amp":0.04,"gdis":6,"pio":5,"gr":0.07,"gf":1.4,"anelli":1.2,"dur":1.6,"elev":34,"nsch":4,"hsch":0.6,"cop":24,"laz":160,"luce2":0.8,"gk":3,"col":["#ff2a5a","#ffb400","#ff7a90","#140208","#020001"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 14, (p.palettes)().len()), (true, 14));
        let v = p.get("Mercurio").unwrap();
        assert_eq!((v["mate"].as_f64(), v["scala"].as_f64(), v["col"][3].as_str()), (Some(1.0), Some(2.6), Some("#2c313a")));
        assert!(v.get("vel").is_none() && v.get("sw").is_none());
        for i in 0..700 {
            let (ti, ma) = ((i % 7) as f64, (i % 5) as f64);
            let a = caso_forma(&json!({ "tipo": ti, "mate": ma }));
            assert_eq!((a["tipo"].as_f64(), a["mate"].as_f64()), (Some(ti), Some(ma)));
            assert!(CAMERA.iter().chain(&RESTA).all(|k| a.get(*k).is_none()) && a.get("col").is_none() && a["gdis"].as_f64().unwrap().fract() == 0.0);
            let b = caso_tutto(&json!({}));
            assert!(b["col"].as_array().unwrap().len() == 5 && b["zoom"].as_f64() == Some(1.0) && b.get("vel").is_none());
        }
        let k = |key: &str| FLUIDO.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("tipo"), 3.0), p.text(k("mate"), 4.0), p.text(k("dkick"), 7.0)), (TIPI[3].into(), MATE[4].into(), "Forza delle gocce".into()));
    }
}
