//! Veli (24/12/2026): il generatore "veli" del motore (video-engine/src/veli.rs, pagina "Tessuto
//! Veli v3"). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.
//!
//! La spunta Mosh della pagina e' "Mosh · Acceso": spenta, resta spenta anche con preset e casuali.

use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const VELI: [Par; 81] = [
    ("forma", "Generatore", 0.0, 7.0, 0.0, "forma"),
    ("formaB", "Generatore B", 0.0, 7.0, 2.0, "forma"),
    ("fus", "Fusione con B", 0.0, 1.0, 0.0, ""),
    ("morf", "Durata del passaggio", 0.0, 15.0, 4.0, "s"),
    ("veli", "Numero di veli", 1.0, 6.0, 3.0, "n"),
    ("dv", "Distanza tra i veli", 0.0, 3.0, 0.7, ""),
    ("larg", "Larghezza", 0.2, 3.0, 0.85, ""),
    ("amp", "Ampiezza delle onde", 0.0, 3.0, 1.0, ""),
    ("fr", "Frequenza", 0.1, 4.0, 0.8, ""),
    ("piega", "Pieghe", 0.0, 3.0, 1.1, ""),
    ("ruv", "Dettaglio frattale", 0.0, 2.0, 0.55, ""),
    ("all", "Allungamento", 0.3, 5.0, 1.8, ""),
    ("strap", "Strappi", 0.0, 4.0, 1.2, ""),
    ("pizz", "Nodi che stringono", 0.0, 1.0, 0.35, ""),
    ("tw", "Torsione", -2.0, 2.0, 0.0, ""),
    ("dis", "Disturbo", 0.0, 2.0, 0.0, ""),
    ("copie", "Copie a raggiera", 1.0, 8.0, 1.0, "n"),
    ("modo", "Disegno", 0.0, 3.0, 0.0, "modo"),
    ("np", "Punti per riga", 40.0, 1600.0, 640.0, "n"),
    ("n", "Righe per velo", 10.0, 1000.0, 340.0, "n"),
    ("spess", "Dimensione dei punti", 0.3, 14.0, 1.9, ""),
    ("prosp", "Dimensione in prospettiva", 0.0, 1.0, 0.45, ""),
    ("irr", "Irregolarità", 0.0, 2.0, 0.35, ""),
    ("buchi", "Buchi nel velo", 0.0, 1.0, 0.12, ""),
    ("fsal", "Un filo ogni", 1.0, 20.0, 4.0, "n"),
    ("luce", "Luce nelle pieghe", 0.0, 1.0, 0.6, ""),
    ("imp", "Impulsi di luce", 0.0, 1.0, 0.0, ""),
    ("scin", "Scintillio", 0.0, 1.0, 0.15, ""),
    ("speed", "Velocità generale", 0.0, 3.0, 0.9, ""),
    ("evo", "Evoluzione della forma", 0.0, 3.0, 0.5, ""),
    ("vel", "Scorrimento", -3.0, 3.0, 0.35, ""),
    ("onda", "Ritardo dell’onda audio", 0.0, 3.0, 0.8, ""),
    ("yaw", "Camera · Angolo orizzontale", -180.0, 180.0, 0.0, "°"),
    ("pit", "Camera · Angolo verticale", -89.0, 89.0, 8.0, "°"),
    ("rol", "Camera · Inclinazione", -180.0, 180.0, 0.0, "°"),
    ("dist", "Camera · Distanza", 0.2, 12.0, 2.9, ""),
    ("fov", "Camera · Apertura", 15.0, 120.0, 58.0, "°"),
    ("lat", "Camera · Sposta di lato", -3.0, 3.0, 0.75, ""),
    ("orb", "Camera · Orbita automatica", -60.0, 60.0, 0.0, "°/s"),
    ("gir", "Camera · Rollio automatico", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Camera · Camera che vaga", 0.0, 1.0, 0.35, ""),
    ("fuoco", "Camera · Distanza di fuoco", 0.2, 12.0, 2.9, ""),
    ("sfoc", "Camera · Sfocatura di profondità", 0.0, 2.0, 0.12, ""),
    ("mon", "Mosh · Acceso", 0.0, 1.0, 1.0, "sino"),
    ("mosh", "Mosh · Quantità", 0.0, 1.0, 0.1, ""),
    ("mbl", "Mosh · Dimensione dei blocchi", 4.0, 160.0, 24.0, "n"),
    ("mtr", "Mosh · Trascinamento", 0.0, 6.0, 1.6, ""),
    ("mdur", "Mosh · Durata dei blocchi", 0.05, 8.0, 1.2, ""),
    ("mlab", "Mosh · Grana a labirinto", 0.0, 1.0, 0.35, ""),
    ("mrit", "Mosh · Ritorno dell’immagine", 0.0, 1.0, 0.12, ""),
    ("scia", "Scia", 0.0, 0.99, 0.0, ""),
    ("sciaz", "Zoom della scia", 0.94, 1.06, 1.0, "3"),
    ("sciar", "Rotazione della scia", -3.0, 3.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.25, ""),
    ("nucleo", "Nucleo chiaro", 0.0, 1.0, 0.1, ""),
    ("inte", "Intensità", 0.1, 4.0, 1.35, ""),
    ("freno", "Freno al bianco", 0.0, 1.0, 0.45, ""),
    ("neb", "Nebbia", 0.0, 2.0, 0.15, ""),
    ("cvar", "Colore · Quota dei colori", 0.0, 1.0, 0.6, ""),
    ("cmac", "Colore · Dimensione delle macchie", 0.1, 3.0, 1.0, ""),
    ("csep", "Colore · Colore diverso per velo", 0.0, 1.0, 0.5, ""),
    ("cre", "Colore · Colore nelle pieghe", 0.0, 1.0, 0.35, ""),
    ("inv", "Colore · Inversione", 0.0, 3.0, 0.0, "inv"),
    ("invq", "Colore · Quantità inversione", 0.0, 1.0, 1.0, ""),
    ("sat", "Colore · Saturazione", 0.0, 2.0, 1.15, ""),
    ("contr", "Colore · Contrasto", 0.5, 2.0, 1.0, ""),
    ("lum", "Colore · Luminosità", 0.2, 1.5, 1.0, ""),
    ("lim", "Colore · Limite dei bianchi", 0.0, 1.0, 0.4, ""),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza tra palette", 0.0, 10.0, 2.0, "s"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 23.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 23.0, 23.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 23.0, 10.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 23.0, 6.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const FORME: [&str; 8] = ["Velo", "Distesa", "Bozzolo", "Membrana", "Anello", "Spirale", "Attrattore", "Fasci"];
pub const TARGETS: [&str; 24] = ["Nessuno", "Ampiezza delle onde", "Velocità", "Dimensione dei punti", "Intensità", "Pieghe", "Strappi", "Nodi che stringono", "Disturbo", "Buchi nel velo", "Impulsi di luce", "Zoom camera", "Rotazione camera", "Scossa camera", "Bagliore", "Scia", "Mosh", "Colore nelle pieghe", "Quota dei colori", "Rotazione tinta", "Inversione colore", "Mix palette A / B", "Fusione con B", "Spettro nel velo"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "forma" => &FORME,
        "tgt" => &TARGETS,
        "modo" => &["Punti", "Fili", "Trama", "Punti e fili"],
        "inv" => &["Nessuna", "Negativo", "Tinta complementare", "Solo luce"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno (da sola)"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "veli",
    title: "Tessuto Veli",
    note: "I punti li disegna il motore. L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale, qualità e l'interruttore del mosh.",
    par: &VELI,
    scelte,
    cols: &["Primo", "Secondo", "Terzo", "Pieghe", "Fondo"],
    col_a: &["#efe6f4", "#ff2a6e", "#5a16ff", "#ff38e8", "#000000"],
    col_b: &["#f4ece2", "#ff5a10", "#ffa000", "#ff2c60", "#000000"],
    testi: &[],
    fissi: &["speed", "mon"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Riparti", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(|o| caso(o, (rnd() * 8.0) as usize, true))),
        ("Casuale stessa forma", Act::Caso(|o| caso(o, forma(o), false))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Forma successiva", Act::Metti(|o| json!({ "forma": (forma(o) + 1) % 8 }))),
        ("Taglio di camera", Act::Metti(|_| taglio())),
        ("Camera davanti", Act::Metti(|_| json!({ "yaw": 0.0, "pit": 8.0, "rol": 0.0, "dist": 2.9, "fuoco": 2.9, "lat": 0.75, "taglio": true }))),
    ],
    palettes,
    pal_random,
    builtin,
    file: "veli-preset.json",
    format: "Gaia-Veli-1",
};

fn forma(o: &Value) -> usize {
    o["forma"].as_f64().unwrap_or(0.0) as usize
}
fn taglio() -> Value {
    let dist = (r(1.5, 3.8) * 100.0).round() / 100.0;
    json!({ "yaw": r(-60.0, 60.0).round(), "pit": r(-25.0, 45.0).round(), "rol": r(-25.0, 25.0).round(), "dist": dist, "fuoco": dist, "lat": (r(-1.0, 1.0) * 100.0).round() / 100.0, "taglio": true })
}

/// "Casuale" della pagina: parte da un preset della stessa forma e se ne allontana
fn caso(ora: &Value, f: usize, pal: bool) -> Value {
    let q = |x: f64| rnd() < x;
    let se = |p: f64, a: f64, b: f64, no: f64| if q(p) { r(a, b) } else { no };
    let ri = |a: f64, b: f64| r(a, b).round();
    let fam: Vec<Value> = builtin().into_iter().map(|b| b.1).filter(|b| forma(b) == f).collect();
    let b = fam[((rnd() * fam.len() as f64) as usize).min(fam.len() - 1)].clone();
    let par = |k: &str| VELI.iter().find(|f| f.0 == k).unwrap();
    let d = |k: &str| b[k].as_f64().unwrap_or(par(k).4);
    let mosh = ora["mon"].as_f64() != Some(0.0);
    let mut o = Map::new();
    for f in VELI.iter() {
        // restano quelli di adesso: inversione, durata del passaggio, palette (mix e dissolvenza)
        if !["inv", "invq", "morf", "mix", "dis2", "speed", "mon", "res"].contains(&f.0) && !f.1.starts_with("Audio") {
            o.insert(f.0.into(), json!(d(f.0)));
        }
    }
    let mut set = |k: &str, v: f64| {
        let f = par(k);
        o.insert(k.into(), json!((v.clamp(f.2, f.3) * 1000.0).round() / 1000.0));
    };
    for k in ["amp", "fr", "all", "evo", "larg"] {
        set(k, d(k) * r(-0.35, 0.35).exp());
    }
    let dist = d("dist") * r(-0.2, 0.2).exp();
    set("dist", dist);
    set("fuoco", dist);
    set("piega", r(0.4, 1.9));
    set("ruv", r(0.15, 0.95));
    set("strap", d("strap") * r(0.3, 1.6));
    set("pizz", se(0.5, 0.2, 1.0, 0.0));
    set("veli", if f == 5 { ri(1.0, 2.0) } else { ri(1.0, 4.0) });
    set("dv", d("dv") * r(0.5, 1.6));
    set("tw", se(0.25, -0.5, 0.5, 0.0));
    set("buchi", se(0.6, 0.0, 0.35, 0.0));
    set("vel", r(0.1, 0.7) * if q(0.5) { 1.0 } else { -1.0 });
    set("yaw", ri(-40.0, 40.0));
    set("pit", (d("pit") + ri(-14.0, 20.0)).clamp(-60.0, 70.0));
    set("lat", if f < 2 || f == 7 { r(-0.9, 0.9) } else { 0.0 });
    set("cvar", r(0.35, 0.85));
    set("cmac", r(0.5, 1.8));
    set("csep", r(0.0, 1.0));
    set("cre", r(0.0, 0.8));
    set("sfoc", r(0.0, 0.35));
    let modo = if d("modo") > 0.0 { d("modo") } else if q(0.75) { 0.0 } else { ri(1.0, 3.0) };
    set("modo", modo);
    if modo > 0.0 {
        set("fsal", ri(3.0, 8.0));
    }
    set("mosh", if mosh { se(0.55, 0.1, 0.6, 0.0) } else { 0.0 });
    set("mbl", ri(10.0, 70.0));
    set("mtr", r(0.5, 3.5));
    set("mdur", r(0.4, 3.0));
    set("mlab", se(0.6, 0.2, 0.8, 0.0));
    set("scia", se(0.12, 0.5, 0.85, 0.0));
    set("imp", se(0.25, 0.2, 0.7, 0.0));
    set("copie", if q(0.08) { ri(2.0, 4.0) } else { 1.0 });
    if q(0.2) {
        // un'altra forma, mescolata
        set("formaB", ((f + 1 + (rnd() * 7.0) as usize) % 8) as f64);
        set("fus", r(0.15, 0.5));
    }
    set("forma", f as f64);
    if pal {
        o.insert("col".into(), json!(pal_random()));
    }
    Value::Object(o)
}

/// le palette della pagina: primo, secondo, terzo, pieghe, fondo
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Magenta e viola", p(["#efe6f4", "#ff2a6e", "#5a16ff", "#ff38e8", "#000000"])),
        ("Brace", p(["#f4ece2", "#ff5a10", "#ffa000", "#ff2c60", "#000000"])),
        ("Indaco", p(["#dfe4f6", "#5a30ff", "#2a48ff", "#a060ff", "#000000"])),
        ("Rosso e bianco", p(["#f0e8ea", "#ff1a28", "#b00050", "#ff5a30", "#000000"])),
        ("Aurora", p(["#e2f4ee", "#00c8a0", "#1040ff", "#b0ff40", "#000000"])),
        ("Rosa e arancio", p(["#f2e4ec", "#ff2a80", "#ff6a00", "#ffb020", "#000000"])),
        ("Ciano e rosso", p(["#46f0e2", "#2ab8b0", "#ff2a3c", "#a00c14", "#000000"])),
        ("R", p(["#ff0000", "#700000", "#ff3018", "#ff0000", "#000000"])),
        ("G", p(["#00ff00", "#007000", "#80ff40", "#00ff00", "#000000"])),
        ("B", p(["#1030ff", "#000890", "#3080ff", "#0040ff", "#000000"])),
        ("RGB", p(["#00ff00", "#0000ff", "#ff0000", "#ff0060", "#000000"])),
        ("CMY", p(["#00ffff", "#ff00ff", "#ffff00", "#ff0080", "#000000"])),
        ("Ciano", p(["#00ffff", "#006a80", "#80fff0", "#00a0ff", "#000000"])),
        ("Magenta", p(["#ff00ff", "#70007a", "#ff60c0", "#ff0060", "#000000"])),
        ("Giallo", p(["#ffe600", "#806000", "#fff060", "#ff8000", "#000000"])),
        ("Rosso e blu", p(["#ff0020", "#1000c0", "#ff4000", "#0060ff", "#000000"])),
        ("Arancio e viola", p(["#ff5000", "#4a00a0", "#ffa000", "#ff0060", "#04000a"])),
        ("Acido", p(["#c8ff00", "#1400a0", "#ff00a0", "#ff5a00", "#000000"])),
        ("Magma", p(["#ff5a00", "#5a0010", "#ffc000", "#ff2400", "#040001"])),
        ("Abisso", p(["#00c8ff", "#10309a", "#40ffd0", "#3c50ff", "#00020a"])),
        ("Corallo", p(["#ff5028", "#5a0878", "#ffb400", "#00aabe", "#000000"])),
        ("Petrolio", p(["#00dc8c", "#0a3c66", "#ffaa00", "#e600aa", "#000204"])),
        ("Tossico", p(["#aaff00", "#5a008c", "#ffe600", "#00c050", "#000000"])),
        ("Tramonto", p(["#ff1478", "#3000a0", "#ff8200", "#0050c8", "#000000"])),
        ("Veleno blu", p(["#00aaff", "#1000b0", "#00ffc8", "#5000c8", "#000000"])),
        ("Oro e notte", p(["#ffaa00", "#402080", "#ffe080", "#ff6400", "#02000a"])),
        ("Giungla", p(["#00b482", "#003c50", "#ffdc00", "#ff3c64", "#000000"])),
    ]
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    vec![if rnd() < 0.5 { hsl(h, 0.35, 0.88) } else { hsl(h, 1.0, 0.6) }, hsl(h + r(20.0, 120.0), 1.0, 0.55), hsl(h + r(120.0, 240.0), 1.0, 0.48), hsl(h + r(-60.0, 60.0), 1.0, 0.6), "#000000".into()]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Velo magenta", json!({})),
        ("Brace", json!({"col": ["#f4ece2", "#ff5a10", "#ffa000", "#ff2c60", "#000000"], "amp": 1.15, "fr": 0.95, "strap": 1.6, "ruv": 0.7, "yaw": -14, "dist": 2.7, "fuoco": 2.7, "cvar": 0.68})),
        ("Indaco", json!({"col": ["#dfe4f6", "#5a30ff", "#2a48ff", "#a060ff", "#000000"], "veli": 3, "amp": 1.05, "fr": 0.7, "piega": 1.2, "all": 2.4, "strap": 1.2, "cvar": 0.6, "ruv": 0.5, "dist": 2.6, "fuoco": 2.6})),
        ("Ragnatela", json!({"pizz": 1, "strap": 0.6, "amp": 0.75, "ruv": 0.35, "veli": 4, "dv": 0.5, "buchi": 0.2, "cre": 0.7, "col": ["#d8d2e6", "#ff1450", "#7a10ff", "#ff40c0", "#000000"]})),
        ("Distesa tirata", json!({"forma": 1, "veli": 2, "dv": 0.6, "strap": 3, "amp": 0.6, "fr": 0.9, "pit": 12, "dist": 2.6, "fuoco": 2.6, "lat": 0, "ruv": 0.4, "all": 1.4, "neb": 0.3, "col": ["#e6e2f0", "#ff3070", "#3010b0", "#ff7a20", "#000000"]})),
        ("Bozzolo", json!({"forma": 2, "veli": 3, "dv": 0.35, "amp": 0.8, "fr": 0.9, "strap": 0.9, "lat": 0, "dist": 3, "fuoco": 3, "orb": 4, "col": ["#e2f4ee", "#00c8a0", "#1040ff", "#b0ff40", "#000000"]})),
        ("Membrana", json!({"forma": 3, "veli": 2, "dv": 0.4, "amp": 0.75, "fr": 1, "strap": 1.4, "lat": 0, "dist": 3.2, "fuoco": 3.2, "orb": 6, "n": 420, "np": 700, "col": ["#f4ece2", "#ff5a10", "#ffa000", "#ff2c60", "#000000"]})),
        ("Anello", json!({"forma": 4, "veli": 2, "dv": 0.3, "amp": 0.55, "fr": 1.1, "strap": 1, "lat": 0, "dist": 3.4, "fuoco": 3.4, "orb": 5, "pit": 28, "col": ["#dfe4f6", "#5a30ff", "#2a48ff", "#a060ff", "#000000"]})),
        ("Spirale", json!({"forma": 5, "veli": 1, "np": 1400, "n": 300, "amp": 0.5, "fr": 0.9, "strap": 0.8, "lat": 0, "dist": 3.2, "fuoco": 3.2, "orb": 4, "pit": 35, "cvar": 0.7})),
        ("Attrattore", json!({"forma": 6, "veli": 2, "dv": 0.6, "amp": 0.3, "fr": 0.7, "strap": 0.2, "pizz": 0, "ruv": 0.3, "lat": 0, "dist": 3.4, "fuoco": 3.4, "orb": 5, "np": 900, "n": 500, "evo": 0.35, "spess": 1.5, "cre": 0.5, "cvar": 0.7})),
        ("Fasci", json!({"forma": 7, "veli": 2, "amp": 0.9, "fr": 0.7, "n": 300, "np": 900, "strap": 0.5, "pizz": 0.6, "all": 2.2, "lat": 0.2, "cvar": 0.7, "cre": 0.6})),
        ("Trama di fili", json!({"modo": 2, "fsal": 5, "veli": 2, "amp": 0.95, "fr": 0.7, "ruv": 0.4, "inte": 1.6, "buchi": 0.05, "mosh": 0, "scin": 0, "cvar": 0.6})),
        ("Fili sul paesaggio", json!({"forma": 1, "modo": 1, "fsal": 3, "veli": 1, "amp": 0.6, "strap": 2.4, "fr": 1, "all": 1.2, "pit": 16, "lat": 0, "dist": 2.8, "fuoco": 2.8, "inte": 2, "larg": 1, "mosh": 0, "buchi": 0, "scin": 0, "neb": 0.3, "col": ["#46f0e2", "#2060ff", "#8020ff", "#ff2a3c", "#000000"]})),
        ("Datamosh", json!({"mosh": 0.8, "mbl": 40, "mtr": 3, "mdur": 3, "mlab": 0.8, "mrit": 0.12, "amp": 1.1, "strap": 1.8, "evo": 0.8, "vel": 0.6, "col": ["#efe6f4", "#ff3020", "#7010ff", "#ff30c0", "#000000"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 14, (p.palettes)().len()), (true, 27));
        let v = p.get("Bozzolo").unwrap();
        assert_eq!((v["forma"].as_f64(), v["dv"].as_f64(), v["orb"].as_f64(), v["amp"].as_f64()), (Some(2.0), Some(0.35), Some(4.0), Some(0.8)));
        assert_eq!((v["col"][1].as_str(), v["col"].as_array().unwrap().len()), (Some("#00c8a0"), 5));
        for k in ["speed", "mon", "res", "dkick", "dis2"] {
            assert!(v.get(k).is_none(), "{k}");
        }
        // il casuale tiene la forma e i limiti; col mosh spento non lo riaccende
        for f in 0..8 {
            for _ in 0..30 {
                let a = caso(&json!({ "mon": 0 }), f, false);
                assert_eq!((forma(&a), a["mosh"].as_f64(), a["dist"].as_f64()), (f, Some(0.0), a["fuoco"].as_f64()));
                assert!(a.get("col").is_none() && a.get("inv").is_none() && a["veli"].as_f64().unwrap().fract() == 0.0);
                assert!(a["fus"].as_f64() == Some(0.0) || a["formaB"].as_f64() != a["forma"].as_f64());
            }
        }
        let k = |key: &str| VELI.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("forma"), 6.0), p.text(k("dkick"), 11.0), p.text(k("mon"), 0.0), p.text(k("modo"), 3.0)), ("Attrattore".into(), "Zoom camera".into(), "No".into(), "Punti e fili".into()));
    }
}
