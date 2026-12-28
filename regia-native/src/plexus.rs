//! Tessuto Plexus (28/12/2026): il generatore "plexus" del motore (video-engine/src/plexus.rs, la pagina "Tessuto
//! Plexus" della Regia web v56). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.
//! Il lampo della pagina parte con lo snare, che il motore non riconosce: qui e' un pulsante.

use crate::linee::{q, ri, se};
use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const PLEXUS: [Par; 68] = [
    ("forma", "Forma", 0.0, 8.0, 0.0, "forma"),
    ("np", "Numero di punti", 50.0, 2500.0, 900.0, "n"),
    ("seme", "Variante", 0.0, 99.0, 3.0, "n"),
    ("corpo", "Spessore del corpo", 0.05, 2.0, 0.75, ""),
    ("sim", "Spire, petali o gruppi", 1.0, 12.0, 3.0, "n"),
    ("irr", "Irregolarità", 0.0, 1.0, 0.5, ""),
    ("amp", "Deformazione", 0.0, 1.5, 0.5, ""),
    ("freq", "Finezza della deformazione", 0.2, 3.0, 0.8, ""),
    ("racc", "Raccolta attorno ai nodi", 0.0, 1.0, 0.35, ""),
    ("nraz", "Numero di nodi", 1.0, 12.0, 4.0, "n"),
    ("stretto", "Ampiezza della raccolta", 0.1, 3.0, 1.0, ""),
    ("allx", "Larghezza", 0.3, 2.0, 1.0, ""),
    ("allz", "Profondità", 0.1, 2.0, 1.0, ""),
    ("scorri", "Scorrimento dei punti", -3.0, 3.0, 0.3, ""),
    ("lega", "Collega", 0.0, 2.0, 0.0, "lega"),
    ("ldist", "Distanza massima", 0.05, 2.0, 0.5, ""),
    ("lmax", "Linee per punto", 1.0, 24.0, 14.0, "n"),
    ("lhub", "Lunghezza della raggiera", 0.5, 6.0, 2.5, ""),
    ("nhub", "Nodi per punto", 1.0, 4.0, 1.0, "n"),
    ("sp", "Linee · Spessore", 0.1, 8.0, 1.3, ""),
    ("esp", "Linee · Le corte sono più grosse", 0.0, 4.0, 1.8, ""),
    ("tmin", "Linee · Spessore minimo", 0.0, 3.0, 0.45, ""),
    ("luce", "Linee · Luce", 0.1, 2.0, 1.0, ""),
    ("alfa", "Linee · Opacità", 0.05, 1.0, 0.9, ""),
    ("sfum", "Linee · Le lunghe svaniscono", 0.0, 1.0, 0.9, ""),
    ("fus", "Linee · Fusione", 0.0, 1.0, 1.0, "fus"),
    ("tipop", "Punti", 0.0, 2.0, 0.0, "tipop"),
    ("prag", "Dimensione dei punti", 0.2, 8.0, 1.2, ""),
    ("opf", "Opacità delle facce", 0.0, 1.0, 0.25, ""),
    ("urto", "Urto sul kick", 0.0, 2.0, 0.5, ""),
    ("lampo", "Lampo · Forza", 0.0, 2.0, 0.32, ""),
    ("vlam", "Velocità del lampo", 0.3, 8.0, 2.2, ""),
    ("dist", "Camera · Distanza", 1.2, 12.0, 4.2, ""),
    ("fov", "Camera · Campo visivo", 15.0, 100.0, 48.0, "°"),
    ("yaw", "Camera · Rotazione", -180.0, 180.0, 0.0, "°"),
    ("elev", "Camera · Inclinazione", -90.0, 90.0, 12.0, "°"),
    ("posx", "Camera · Posizione orizzontale", -1.5, 1.5, 0.0, ""),
    ("posy", "Camera · Posizione verticale", -1.0, 1.0, 0.0, ""),
    ("giroy", "Camera · Giro automatico", -60.0, 60.0, 5.0, ""),
    ("girox", "Camera · Ribaltamento automatico", -60.0, 60.0, 0.0, ""),
    ("ond", "Camera · Ondeggiamento", 0.0, 3.0, 1.0, ""),
    ("neb", "Camera · Buio in lontananza", 0.0, 3.0, 0.7, ""),
    ("zoom", "Zoom", 1.0, 3.0, 1.0, ""),
    ("scia", "Scia", 0.0, 0.98, 0.0, ""),
    ("bag", "Bagliore", 0.0, 3.0, 0.8, ""),
    ("sep", "Separazione RGB", 0.0, 30.0, 0.0, "px"),
    ("cont", "Contrasto", 0.6, 2.5, 1.0, ""),
    ("grana", "Grana", 0.0, 0.5, 0.0, ""),
    ("vign", "Vignetta", 0.0, 1.0, 0.0, ""),
    ("lim", "Limite del bianco", 0.03, 0.6, 0.24, ""),
    ("inv", "Colore · Inversione", 0.0, 1.0, 0.0, "inv"),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("vel", "Velocità generale", 0.05, 3.0, 1.0, ""),
    ("sl", "Linee · Accese", 0.0, 1.0, 1.0, "sino"),
    ("sp_", "Punti · Accesi", 0.0, 1.0, 0.0, "sino"),
    ("sf", "Facce · Accese", 0.0, 1.0, 0.0, "sino"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 19.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 19.0, 5.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 19.0, 6.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 19.0, 12.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 20] = ["Nessuno", "Deformazione", "Spessore del corpo", "Raccolta attorno ai nodi", "Scoppio", "Distanza dei collegamenti", "Spessore delle linee", "Dimensione dei punti", "Opacità delle facce", "Luce", "Velocità", "Rotazione", "Zoom", "Scossa", "Scia", "Bagliore", "Separazione RGB", "Rotazione tinta", "Mix palette A / B", "Inversione colore"];
pub const FORME: [&str; 9] = ["Nastro annodato", "Toro", "Sfera", "Telo", "Nuvola", "Sciami", "Doppia elica", "Fiore", "Reticolo"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "forma" => &FORME,
        "lega" => &["Tra vicini", "Vicini e raggiera", "Solo raggiera"],
        "fus" => &["Luce che si somma", "Coprente"],
        "tipop" => &["Pieni", "Cerchi", "Quadri"],
        "inv" => &["Nessuna", "Colori complementari"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "plexus",
    title: "Tessuto Plexus",
    note: "La rete la calcola il motore a parte: con tanti punti e distanze lunghe si aggiorna meno spesso, ma non rallenta le uscite. L'audio è quello scelto in Audio: col kick parte un urto; i preset non toccano audio, velocità generale e qualità.",
    par: &PLEXUS,
    scelte,
    cols: &["Corte", "Medie", "Lunghe", "Ultime", "Fondo"],
    col_a: &["#fbeaff", "#e070ff", "#5c3cf5", "#22108c", "#000000"],
    col_b: &["#ffe600", "#ff9c00", "#e85410", "#6a1804", "#000000"],
    testi: &[],
    fissi: &["vel", "sl", "sp_", "sf"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Riparti", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stessa forma", Act::Caso(caso_forma)),
        ("Forma successiva", Act::Metti(|o| json!({ "forma": (num(o, "forma") as usize + 1) % FORME.len() }))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Lampo", Act::Cmd("lampo")),
        ("Urto", Act::Cmd("urto")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "plexus-preset.json",
    format: "Gaia-Plexus-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = PLEXUS.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
const CAMERA: [&str; 10] = ["dist", "fov", "yaw", "elev", "posx", "posy", "giroy", "girox", "ond", "neb"];
const RESTA: [&str; 9] = ["inv", "tinta", "giro", "mix", "dis2", "vel", "sl", "sp_", "sf"];

fn varia(o: &mut HashMap<&'static str, f64>) {
    for (k, a, b) in [("np", 0.7, 1.3), ("ldist", 0.8, 1.25), ("lmax", 0.7, 1.4), ("corpo", 0.7, 1.4), ("sp", 0.65, 1.5), ("esp", 0.75, 1.3), ("freq", 0.7, 1.6), ("lhub", 0.8, 1.2), ("stretto", 0.7, 1.5), ("bag", 0.6, 1.3)] {
        *o.get_mut(k).unwrap() *= r(a, b);
    }
    for (k, v) in [
        ("seme", (rnd() * 100.0).floor().min(99.0)), ("sim", ri(2.0, 8.0)), ("irr", r(0.1, 1.0)), ("amp", r(0.1, 0.95)), ("nraz", ri(3.0, 8.0)), ("allx", r(0.8, 1.4)), ("allz", r(0.6, 1.2)), ("scorri", r(-1.2, 1.2)),
        ("yaw", ri(-180.0, 180.0)), ("urto", r(0.3, 1.0)), ("lampo", r(0.2, 0.5)), ("vlam", r(1.2, 4.0)), ("scia", se(0.2, 0.6, 0.88)), ("sep", se(0.2, 2.0, 9.0)), ("lim", 0.24),
    ] { o.insert(k, v); }
    if o["forma"] != 8.0 && o["racc"] > 0.0 { o.insert("racc", r(0.1, 0.6)); }
}
/// i valori di un preset, senza quelli che il casuale non tocca
fn da(b: &Value) -> HashMap<&'static str, f64> {
    PLEXUS.iter().filter(|f| !RESTA.contains(&f.0) && f.0 != "res" && !f.1.starts_with("Audio")).map(|f| (f.0, num(b, f.0))).collect()
}
fn fine(o: HashMap<&'static str, f64>) -> Value {
    Value::Object(PLEXUS.iter().filter_map(|f| {
        let x = o.get(f.0)?.clamp(f.2, f.3);
        Some((f.0.to_string(), json!(if f.5 == "n" || !scelte(f.5).is_empty() { x.round() } else { (x * 1000.0).round() / 1000.0 })))
    }).collect::<Map<_, _>>())
}
fn uno(fab: &[(&'static str, Value)]) -> Value {
    fab.get(((rnd() * fab.len() as f64) as usize).min(fab.len().saturating_sub(1))).map_or(json!({}), |p| p.1.clone())
}

/// "Casuale" della pagina: un preset qualsiasi variato, con una palette nuova
fn caso_tutto(_: &Value) -> Value {
    let mut o = da(&uno(&builtin()));
    varia(&mut o);
    let dist = o["dist"] * r(0.8, 1.15);
    for (k, v) in [("elev", ri(-25.0, 60.0)), ("dist", dist), ("giroy", r(-14.0, 14.0)), ("tipop", (rnd() * 3.0).floor().min(2.0)), ("zoom", 1.0)] { o.insert(k, v); }
    let mut v = fine(o);
    v["col"] = json!(pal_random());
    v
}
/// "Casuale della stessa fantasia": stessa forma, collegamento, colori e camera
fn caso_forma(ora: &Value) -> Value {
    let (forma, lega) = (num(ora, "forma"), num(ora, "lega"));
    let fab: Vec<_> = builtin().into_iter().filter(|p| num(&p.1, "forma") == forma && num(&p.1, "lega") == lega).collect();
    // nessun preset fatto cosi': si varia da quello che c'e'
    let mut o = da(&if fab.is_empty() { ora.clone() } else { uno(&fab) });
    o.insert("forma", forma);
    o.insert("lega", lega);
    varia(&mut o);
    for k in CAMERA { o.remove(k); }
    o.remove("tipop");
    fine(o)
}

/// le palette della pagina: linee corte, medie, lunghe, lunghissime, fondo
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Viola", p(["#fbeaff", "#e070ff", "#5c3cf5", "#22108c", "#000000"])),
        ("Fuoco", p(["#ffe600", "#ff9c00", "#e85410", "#6a1804", "#000000"])),
        ("Rosso", p(["#ffb0a0", "#ff2a2a", "#c80a14", "#46040a", "#000000"])),
        ("Verde laboratorio", p(["#e4ffe8", "#62e08a", "#148c5a", "#063c28", "#000000"])),
        ("Grigio", p(["#eceae4", "#9a9aa0", "#55555c", "#222226", "#000000"])),
        ("RGB", p(["#ff0040", "#00ff60", "#0060ff", "#140050", "#000000"])),
        ("CMY", p(["#ffff00", "#ff00ff", "#00c8ff", "#003c5a", "#000000"])),
        ("Magma", p(["#ffe080", "#ff5a00", "#c81400", "#460400", "#000000"])),
        ("Abisso", p(["#c0fff0", "#00c8ff", "#3c50ff", "#141478", "#000004"])),
        ("Acido", p(["#f0ffa0", "#c8ff00", "#ff00a0", "#5a0050", "#000000"])),
        ("Tramonto", p(["#ffd0a0", "#ff8200", "#ff1478", "#0050c8", "#000004"])),
        ("Petrolio", p(["#c0ffe8", "#00dc8c", "#ffaa00", "#8c0a6e", "#000000"])),
        ("Oro e notte", p(["#fff0c0", "#ffaa00", "#7040ff", "#1e0a64", "#000002"])),
        ("Corallo", p(["#ffe0c8", "#ff5028", "#00aabe", "#00415a", "#000000"])),
    ]
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    let d = if q(0.5) { -1.0 } else { 1.0 } * r(25.0, 75.0);
    vec![hsl(h, 1.0, r(0.78, 0.92)), hsl(h + d * 0.4, 1.0, 0.6), hsl(h + d, 0.95, 0.5), hsl(h + d * 1.4, 0.9, 0.2), hsl(h + d, 0.8, 0.006)]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Rete viola", json!({})),
        ("Rete fitta", json!({"np":620,"ldist":0.85,"lmax":18,"sp":1.9,"corpo":1.15,"racc":0.08,"amp":0.5,"bag":0.75,"dist":3.7,"seme":7,"esp":2.6})),
        ("Rete rada", json!({"np":620,"ldist":0.42,"lmax":10,"sp":1.15,"corpo":0.6,"racc":0.45,"amp":0.75,"freq":0.95,"seme":12,"bag":0.7})),
        ("Fuoco", json!({"lega":2,"np":480,"ldist":0.62,"lhub":3,"nhub":2,"nraz":9,"racc":0.16,"stretto":1.2,"sp":2.1,"esp":1.5,"tmin":0.5,"sfum":0.5,"irr":1,"amp":0.8,"freq":1,"corpo":0.9,"seme":5,"bag":0.8,"dist":3.9,"urto":0.8,"col":["#ffe600","#ff9c00","#e85410","#6a1804","#000000"]})),
        ("Ricci", json!({"forma":5,"lega":2,"np":1300,"sim":5,"nraz":5,"racc":0,"corpo":0.7,"ldist":0.5,"lhub":3.2,"nhub":1,"sp":1.8,"esp":0.9,"sfum":0.4,"amp":0.5,"seme":21,"dist":4.6,"col":["#ffd0e8","#ff2a7a","#c80a50","#4a0420","#030001"]})),
        ("Toro di fili", json!({"forma":1,"np":1000,"ldist":0.42,"corpo":0.6,"sim":5,"racc":0,"amp":0.25,"elev":38,"dist":4.2,"giroy":12,"sp":1.4,"col":["#d8fff4","#28e6c8","#1478dc","#0a2878","#000206"]})),
        ("Pianeta", json!({"forma":2,"np":700,"ldist":0.36,"lmax":8,"racc":0,"irr":0.15,"amp":0.12,"corpo":1,"sp":1.6,"dist":4.4,"giroy":14,"neb":1.8,"col":["#fff0c8","#ffc850","#ff8200","#5a1e00","#020100"]})),
        ("Telo di rete", json!({"forma":3,"np":1300,"ldist":0.3,"lmax":8,"irr":0.8,"racc":0.2,"amp":0.35,"elev":28,"dist":3.6,"scorri":1.5,"giroy":0,"sp":1.2,"col":["#e0ffd0","#62e08a","#148c6e","#063c38","#000202"]})),
        ("Costellazione", json!({"forma":4,"np":420,"ldist":0.55,"lmax":4,"racc":0.3,"amp":0.3,"sp":0.7,"tmin":0.3,"esp":1,"bag":0.9,"dist":3.4,"col":["#e8f4ff","#8cb4ff","#3a5ac8","#141e64","#000004"]})),
        ("Doppia elica", json!({"forma":6,"np":1000,"sim":7,"corpo":0.55,"ldist":0.36,"racc":0,"amp":0.12,"dist":4.2,"giroy":0,"scorri":1,"sp":1.4,"elev":8,"col":["#ffe0f0","#ff50b4","#7828e6","#280a78","#000003"]})),
        ("Fiore di fili", json!({"forma":7,"np":1500,"sim":5,"ldist":0.3,"lmax":12,"racc":0,"amp":0.15,"elev":62,"dist":3.8,"giroy":10,"sp":1.2,"col":["#fff0a0","#ff5a78","#c81e8c","#460a50","#030004"]})),
        ("Reticolo", json!({"forma":8,"np":512,"irr":0.1,"ldist":0.62,"lmax":8,"racc":0.45,"amp":0.3,"sp":1.7,"esp":1.2,"luce":1.05,"neb":0.3,"dist":5,"giroy":9,"elev":22,"col":["#ffffff","#c0dcf0","#7aa4c4","#2a4664","#000000"]})),
        ("Tempesta", json!({"forma":0,"lega":1,"np":1100,"ldist":0.45,"lhub":3,"nhub":2,"nraz":9,"racc":0.3,"amp":1.1,"freq":1.3,"irr":1,"sp":1,"scia":0.6,"fus":0,"alfa":0.2,"bag":0.35,"seme":33,"col":["#d0f0ff","#28c8ff","#1450ff","#0a1478","#000003"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 13, (p.palettes)().len()), (true, 14));
        let v = p.get("Fuoco").unwrap();
        assert_eq!((v["lega"].as_f64(), v["np"].as_f64(), v["col"][0].as_str()), (Some(2.0), Some(480.0), Some("#ffe600")));
        for i in 0..900 {
            let (fo, le) = ((i % 9) as f64, (i % 3) as f64);
            let a = caso_forma(&json!({ "forma": fo, "lega": le, "yaw": 30 }));
            assert_eq!((a["forma"].as_f64(), a["lega"].as_f64()), (Some(fo), Some(le)));
            assert!(CAMERA.iter().chain(&RESTA).all(|k| a.get(*k).is_none()) && a.get("col").is_none());
            let b = caso_tutto(&json!({}));
            assert!(b["col"].as_array().unwrap().len() == 5 && b.get("vel").is_none() && b["np"].as_f64().unwrap().fract() == 0.0);
        }
        let k = |key: &str| PLEXUS.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("forma"), 8.0), p.text(k("lega"), 2.0), p.text(k("dkick"), 4.0), p.text(k("np"), 900.0)), ("Reticolo".into(), "Solo raggiera".into(), "Scoppio".into(), "900".into()));
    }
}
