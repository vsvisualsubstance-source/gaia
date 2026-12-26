//! Tessuto Corde (26/12/2026): il generatore "corde2" del motore (video-engine/src/corde2.rs, la pagina
//! "Tessuto Corde"). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs. Le
//! vecchie "Corde cinetiche" (sorgente "corde") restano a parte.
//!
//! Le spunte Blur e Mosh della pagina sono "Blur · Acceso" e "Mosh · Acceso": si accendono da sole
//! quando un cursore o un preset le usa (lo fa il motore); spente, i casuali non mettono blur e mosh.

use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const CORDE: [Par; 85] = [
    ("forma", "Figura", 0.0, 10.0, 0.0, "forma"),
    ("morf", "Durata del passaggio", 0.0, 30.0, 21.0, "s"),
    ("hold", "Sosta sulla figura", 0.0, 30.0, 3.0, "s"),
    ("fans", "Ventagli", 2.0, 48.0, 6.0, "n"),
    ("lines", "Linee per ventaglio", 8.0, 400.0, 36.0, "n"),
    ("ton", "Inquadratura", 0.0, 1.0, 0.0, "ton"),
    ("lA", "Libera: apertura", 10.0, 360.0, 120.0, "°"),
    ("lD", "Libera: passo dei nodi", -180.0, 180.0, 144.0, "°"),
    ("lR", "Libera: distanza dal centro", 0.0, 1.0, 0.6, ""),
    ("width", "Spessore", 0.1, 8.0, 1.0, ""),
    ("white", "Linee bianche", 0.0, 1.0, 0.06, ""),
    ("sfuc", "Sfumatura tra le tinte", 0.0, 1.0, 0.0, ""),
    ("hue", "Scorrimento del colore", -1.0, 1.0, 0.0, ""),
    ("tondo", "Rilievo del filo", 0.0, 1.0, 0.0, ""),
    ("laz", "Direzione della luce", -180.0, 180.0, -40.0, "°"),
    ("sci", "Riflesso", 0.0, 2.0, 0.6, ""),
    ("tre", "Trefoli attorcigliati", 0.0, 1.0, 0.0, ""),
    ("passo", "Passo dei trefoli", 0.5, 12.0, 3.0, ""),
    ("som", "Somma di luce", 0.0, 1.0, 0.0, ""),
    ("inte", "Intensità", 0.1, 3.0, 1.0, ""),
    ("breath", "Nodi · Respiro", 0.0, 1.0, 0.0, ""),
    ("wave", "Nodi · Onda", 0.0, 1.0, 0.5, ""),
    ("orbit", "Nodi · Orbite", 0.0, 1.0, 0.0, ""),
    ("wander", "Nodi · Corrente", 0.0, 1.0, 0.0, ""),
    ("spring", "Nodi · Molla", 0.0, 1.0, 0.0, ""),
    ("burst", "Nodi · Esplosione", 0.0, 1.0, 0.0, ""),
    ("grav", "Nodi · Gravità", 0.0, 1.0, 0.0, ""),
    ("snap", "Nodi · Scatti", 0.0, 1.0, 0.0, ""),
    ("fan", "Linee · Ventaglio", 0.0, 1.0, 0.0, ""),
    ("drift", "Linee · Deriva moiré", -1.0, 1.0, 0.3, ""),
    ("weave", "Linee · Tessitura", 0.0, 1.0, 0.0, ""),
    ("pluck", "Linee · Corda pizzicata", 0.0, 1.0, 0.0, ""),
    ("pulse", "Linee · Impulsi", 0.0, 1.0, 0.0, ""),
    ("frame", "Linee · Cornice", 0.0, 1.0, 0.0, ""),
    ("harp", "Linee · Arpa", 0.0, 1.0, 0.0, ""),
    ("rot", "Rotazione ← →", -1.0, 1.0, 0.15, ""),
    ("tunnel", "Tunnel", -1.0, 1.0, 0.0, ""),
    ("twin", "Doppio strato", 0.0, 1.0, 0.0, ""),
    ("deep", "3D dei ventagli", 0.0, 1.0, 0.0, ""),
    ("stretch", "Stiramento", 0.0, 1.0, 0.0, ""),
    ("zoom", "Zoom", 0.2, 4.0, 0.96, "×"),
    ("yaw", "Angolo orizzontale", -180.0, 180.0, 0.0, "°"),
    ("pit", "Angolo verticale", -85.0, 85.0, 0.0, "°"),
    ("dist", "Prospettiva (vicina / lontana)", 1.5, 8.0, 2.6, ""),
    ("orb", "Orbita automatica", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Camera che vaga", 0.0, 1.0, 0.0, ""),
    ("neb", "Nebbia in profondità", 0.0, 3.0, 0.0, ""),
    ("spec", "Specchio", 0.0, 3.0, 0.0, "spec"),
    ("sep", "Separazione RGB", 0.0, 60.0, 0.0, "px"),
    ("sepa", "Angolo della separazione", -180.0, 180.0, 90.0, "°"),
    ("sepv", "RGB · Irregolarità", 0.0, 2.0, 0.7, ""),
    ("onm", "Mosh · Acceso", 0.0, 1.0, 0.0, "sino"),
    ("mos", "Mosh", 0.0, 1.0, 0.0, ""),
    ("mosb", "Mosh · Dimensione dei blocchi", 4.0, 96.0, 16.0, "px"),
    ("onb", "Blur · Acceso", 0.0, 1.0, 0.0, "sino"),
    ("blut", "Blur · Tipo", 0.0, 2.0, 0.0, "blut"),
    ("blu", "Blur · Quantità", 0.0, 60.0, 0.0, "px"),
    ("blua", "Blur · Angolo (direzionale)", -180.0, 180.0, 0.0, "°"),
    ("blud", "Blur · Profondità (con 3D o camera inclinata)", 0.0, 3.0, 0.0, ""),
    ("bluf", "Blur · Distanza a fuoco", 0.4, 2.0, 1.0, ""),
    ("sfu", "RGB · Sbavatura (col blur acceso)", 0.0, 1.0, 1.0, ""),
    ("scia", "Scia", 0.0, 0.99, 0.0, ""),
    ("sciaz", "Zoom della scia", 0.94, 1.06, 1.0, "3"),
    ("sciar", "Rotazione della scia", -3.0, 3.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.0, ""),
    ("nucleo", "Nucleo chiaro", 0.0, 1.0, 0.0, ""),
    ("inv", "Colore · Inversione", 0.0, 3.0, 0.0, "inv"),
    ("invq", "Colore · Quantità inversione", 0.0, 1.0, 1.0, ""),
    ("sat", "Colore · Saturazione", 0.0, 2.0, 1.0, ""),
    ("contr", "Colore · Contrasto", 0.5, 2.0, 1.0, ""),
    ("lum", "Colore · Luminosità", 0.2, 1.5, 1.0, ""),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza tra palette", 0.0, 10.0, 0.6, "s"),
    ("speed", "Velocità generale", 0.0, 3.0, 1.0, ""),
    ("dbass", "Audio bassi · Agisce su", 0.0, 25.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 25.0, 18.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 25.0, 7.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 25.0, 5.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const FORME: [&str; 11] = ["Tutte in sequenza", "Stella a due", "Stella a tre", "Triangolo", "Fiore a sei", "Pentagramma", "Triangolo rovescio", "Quadrato", "Stella a cinque", "Ottagono", "Libera"];
pub const TARGETS: [&str; 26] = ["Nessuno", "Nodi dentro e fuori", "Velocità", "Spettro sulle corde", "Onda d’urto", "Pizzica le corde", "Impulsi di luce", "Spessore", "Scorrimento del colore", "Riflesso", "Intensità", "Linee bianche", "Ventaglio", "3D dei ventagli", "Stiramento", "Separazione RGB", "Mosh", "Zoom", "Rotazione", "Scossa", "Bagliore", "Scia", "Rotazione tinta", "Inversione colore", "Mix palette A / B", "Blur"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "forma" => &FORME,
        "tgt" => &TARGETS,
        "ton" => &["Piena", "Tonda"],
        "spec" => &["Nessuno", "Destra e sinistra", "Alto e basso", "Quattro parti"],
        "blut" => &["Uniforme", "Direzionale", "Zoom"],
        "inv" => &["Nessuna", "Negativo", "Tinta complementare", "Solo luce"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "corde2",
    title: "Tessuto Corde",
    note: "Le corde le disegna il motore. L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale e qualità. Tante linee per tanti ventagli pesano: 24 ventagli da 200 linee sono già troppi per un generatore solo.",
    par: &CORDE,
    scelte,
    cols: &["Uno", "Due", "Tre", "Quattro", "Cinque", "Sei", "Sette", "Otto", "Fondo"],
    col_a: &["#ff0000", "#ff6a00", "#ffe600", "#22ff00", "#00ffa8", "#0000ff", "#aa00ff", "#ff00ff", "#000000"],
    col_b: &["#00ffff", "#00ccff", "#0099ff", "#5544ff", "#9944ff", "#dd33ff", "#ff00cc", "#ff0077", "#000000"],
    testi: &[],
    fissi: &["speed", "onb", "onm"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Riparti", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(|o| caso(o, true))),
        ("Casuale stessi colori", Act::Caso(|o| caso(o, false))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Figura successiva", Act::Metti(figura)),
        ("Taglio di camera", Act::Metti(|_| taglio())),
        ("Camera davanti", Act::Metti(|_| json!({ "yaw": 0.0, "pit": 0.0, "zoom": 0.96, "dist": 2.6, "taglio": true }))),
        ("Onda d'urto", Act::Cmd("onda")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "corde2-preset.json",
    format: "Gaia-Corde2-1",
};

/// la figura dopo (dalla sequenza si passa alla prima), con un passaggio corto
fn figura(o: &Value) -> Value {
    let f = o["forma"].as_f64().unwrap_or(0.0) as u32;
    let morf = o["morf"].as_f64().unwrap_or(21.0);
    json!({ "forma": f % 9 + 1, "morf": if morf > 6.0 { 3.0 } else { morf } })
}
fn taglio() -> Value {
    let dritta = rnd() < 0.35;
    let a = |x: f64| if dritta { 0.0 } else { r(-x, x).round() };
    json!({ "yaw": a(60.0), "pit": a(55.0), "zoom": (r(0.8, 2.2) * 100.0).round() / 100.0, "taglio": true })
}

/// movimenti fra cui il casuale ne sceglie da tre a cinque
const MOV: [&str; 21] = ["breath", "wave", "orbit", "fan", "drift", "weave", "pluck", "rot", "tunnel", "twin", "deep", "hue", "wander", "spring", "burst", "grav", "snap", "frame", "harp", "stretch", "pulse"];

/// "Casuale" della pagina
fn caso(ora: &Value, pal: bool) -> Value {
    let q = |x: f64| rnd() < x;
    let se = |p: f64, a: f64, b: f64, no: f64| if q(p) { r(a, b) } else { no };
    let ri = |a: f64, b: f64| r(a, b).round();
    let (blur, mosh) = (ora["onb"].as_f64() == Some(1.0), ora["onm"].as_f64() == Some(1.0));
    let mut o: std::collections::HashMap<&str, f64> = CORDE
        .iter()
        // restano quelli di adesso: inversione, palette (mix e dissolvenza), velocita', spunte, audio, qualita'
        .filter(|f| !["inv", "invq", "mix", "dis2", "speed", "onb", "onm", "res"].contains(&f.0) && !f.1.starts_with("Audio"))
        .map(|f| (f.0, if MOV.contains(&f.0) { 0.0 } else { f.4 }))
        .collect();
    let mut pool = MOV.to_vec();
    for _ in 0..ri(3.0, 5.0) as usize {
        let k = pool.swap_remove(((rnd() * pool.len() as f64) as usize).min(pool.len() - 1));
        let verso = if ["rot", "drift", "hue", "tunnel"].contains(&k) && q(0.5) { -1.0 } else { 1.0 };
        o.insert(k, r(0.25, 0.85) * verso);
    }
    if !["breath", "wave", "orbit", "wander", "burst", "grav"].iter().any(|k| o[k] != 0.0) {
        o.insert("wave", r(0.3, 0.7));
    }
    if o["rot"].abs() > 0.5 {
        o.insert("rot", o["rot"] * 0.5);
    }
    if o["drift"] == 0.0 {
        o.insert("drift", r(-0.2, 0.2));
    }
    let mut set = |k: &'static str, v: f64| {
        o.insert(k, v);
    };
    let forma = if q(0.45) { 0.0 } else { ri(1.0, 9.0) };
    set("forma", forma);
    set("morf", if forma > 0.0 { r(1.0, 4.0) } else { r(5.0, 18.0) });
    set("hold", r(1.0, 4.0));
    let t = rnd();
    if t < 0.3 {
        // seta: tantissime linee sottili
        set("lines", 2.0 * ri(70.0, 150.0));
        set("fans", ri(3.0, 7.0));
        set("width", r(0.18, 0.4));
        set("sfuc", 1.0);
    } else if t < 0.5 {
        // funi: poche corde grosse
        set("lines", 2.0 * ri(5.0, 10.0));
        set("fans", ri(3.0, 6.0));
        set("width", r(2.5, 6.0));
        set("tondo", 1.0);
        set("tre", se(0.6, 0.5, 1.0, 0.0));
        set("passo", r(1.5, 5.0));
        set("sfuc", rnd());
    } else {
        set("lines", 2.0 * ri(12.0, 40.0));
        set("fans", ri(3.0, 16.0));
        set("width", r(0.5, 1.5));
        set("sfuc", se(0.5, 0.3, 1.0, 0.0));
        set("tondo", se(0.4, 0.4, 1.0, 0.0));
    }
    set("white", se(0.5, 0.02, 0.1, 0.0));
    set("sci", r(0.2, 1.0));
    set("laz", ri(-180.0, 180.0));
    set("som", se(0.12, 0.08, 0.22, 0.0));
    let tonda = q(0.25);
    set("ton", if tonda { 1.0 } else { 0.0 });
    set("zoom", if tonda { r(0.85, 1.3) } else { r(0.8, 1.3) });
    set("spec", if q(0.18) { ri(1.0, 3.0) } else { 0.0 });
    set("bluf", r(0.7, 1.3));
    set("sep", if q(0.45) { 0.0 } else { se(0.8, 2.0, 12.0, r(12.0, 30.0)) });
    set("sepv", r(0.2, 1.4));
    set("sepa", if q(0.6) { 90.0 } else { ri(-180.0, 180.0) });
    set("mos", if mosh { r(0.2, 0.75) } else { 0.0 });
    set("mosb", ri(8.0, 48.0));
    let blu = if blur { se(0.6, 2.0, 16.0, 0.0) } else { 0.0 };
    set("blu", blu);
    set("blud", if blur && (blu == 0.0 || q(0.6)) { r(0.4, 1.8) } else { 0.0 });
    set("blut", if q(0.6) { 0.0 } else { ri(1.0, 2.0) });
    set("blua", ri(-90.0, 90.0));
    set("scia", se(0.12, 0.5, 0.85, 0.0));
    set("bag", se(0.4, 0.05, 0.3, 0.0));
    if o["deep"] != 0.0 || q(0.25) {
        o.insert("yaw", ri(-45.0, 45.0));
        o.insert("pit", ri(-45.0, 45.0));
        o.insert("vaga", r(0.1, 0.5));
        o.insert("neb", r(0.0, 1.2));
    }
    let mut m: Map<String, Value> = CORDE.iter().filter_map(|f| Some((f.0.to_string(), json!((o.get(f.0)?.clamp(f.2, f.3) * 1000.0).round() / 1000.0)))).collect();
    if pal {
        m.insert("col".into(), json!(pal_random()));
    }
    Value::Object(m)
}

/// le palette della pagina: otto tinte e il fondo
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 9]| a.map(String::from).to_vec();
    vec![
        ("Arcobaleno", p(["#ff0000", "#ff6a00", "#ffe600", "#22ff00", "#00ffa8", "#0000ff", "#aa00ff", "#ff00ff", "#000000"])),
        ("Neon", p(["#00ffff", "#00ccff", "#0099ff", "#5544ff", "#9944ff", "#dd33ff", "#ff00cc", "#ff0077", "#000000"])),
        ("Fuoco", p(["#550000", "#990000", "#dd1100", "#ff4400", "#ff7700", "#ffaa00", "#ffcc33", "#ff0066", "#000000"])),
        ("Ghiaccio", p(["#001133", "#002266", "#0044aa", "#0077dd", "#00aaee", "#00dddd", "#44eecc", "#8844ff", "#000000"])),
        ("Rosso", p(["#330000", "#550000", "#770000", "#990000", "#bb0000", "#dd0000", "#ff0000", "#ff2244", "#000000"])),
        ("Grigi", p(["#333333", "#444444", "#555555", "#666666", "#777777", "#888888", "#999999", "#bbbbbb", "#000000"])),
        ("Bianco e rosso", p(["#dddddd", "#ffcccc", "#ff8888", "#ff4444", "#ff0000", "#dd0000", "#aa0000", "#770000", "#000000"])),
        ("Oro", p(["#331100", "#552200", "#884400", "#bb6600", "#dd8800", "#ffaa11", "#ffcc44", "#ffee99", "#000000"])),
        ("Bosco", p(["#002211", "#004422", "#006633", "#118844", "#33aa33", "#66cc22", "#aadd22", "#eeff55", "#000000"])),
        ("Viola e oro", p(["#220044", "#551166", "#992266", "#dd3344", "#ff6633", "#ff9933", "#ffcc55", "#ffee99", "#000000"])),
        ("Oceano", p(["#001133", "#002255", "#004488", "#0077aa", "#00aacc", "#11ddcc", "#66ffcc", "#ccffee", "#000000"])),
        ("Ultravioletto", p(["#110033", "#220066", "#4400aa", "#6600dd", "#8800ff", "#aa33ff", "#cc66ff", "#eeaaff", "#000000"])),
        ("Ciano e rosso", p(["#46f0e2", "#a38d8f", "#ff2a3c", "#d01b28", "#a00c14", "#5f6b6a", "#2ab8b0", "#37d1c7", "#000000"])),
        ("R", p(["#ff0000", "#ff180c", "#ff3018", "#ff180c", "#ff0000", "#b00000", "#700000", "#b00000", "#000000"])),
        ("G", p(["#00ff00", "#40ff20", "#80ff40", "#40ff20", "#00ff00", "#00b000", "#007000", "#00b000", "#000000"])),
        ("B", p(["#1030ff", "#2058ff", "#3080ff", "#1860ff", "#0040ff", "#0021c2", "#000890", "#071ac2", "#000000"])),
        ("RGB", p(["#00ff00", "#808000", "#ff0000", "#ff0030", "#ff0060", "#7300b7", "#0000ff", "#00738c", "#000000"])),
        ("CMY", p(["#00ffff", "#80ff80", "#ffff00", "#ff8040", "#ff0080", "#ff00c6", "#ff00ff", "#8c73ff", "#000000"])),
        ("Rosso e blu", p(["#ff0020", "#ff2010", "#ff4000", "#805080", "#0060ff", "#092bdc", "#1000c0", "#7c0078", "#000000"])),
        ("Arancio e viola", p(["#ff5000", "#ff7800", "#ffa000", "#ff5030", "#ff0060", "#9b0083", "#4a00a0", "#9b2458", "#04000a"])),
        ("Acido", p(["#c8ff00", "#e48050", "#ff00a0", "#ff2d50", "#ff5a00", "#7e2858", "#1400a0", "#657358", "#000000"])),
        ("Magma", p(["#ff5a00", "#ff8d00", "#ffc000", "#ff7200", "#ff2400", "#a41009", "#5a0010", "#a42909", "#040001"])),
        ("Abisso", p(["#00c8ff", "#20e4e8", "#40ffd0", "#3ea8e8", "#3c50ff", "#243ec7", "#10309a", "#0974c7", "#00020a"])),
        ("Corallo", p(["#ff5028", "#ff8214", "#ffb400", "#80af5f", "#00aabe", "#325198", "#5a0878", "#a42854", "#000000"])),
        ("Petrolio", p(["#00dc8c", "#80c346", "#ffaa00", "#f35555", "#e600aa", "#6d2185", "#0a3c66", "#068477", "#000204"])),
        ("Tossico", p(["#aaff00", "#d5f300", "#ffe600", "#80d328", "#00c050", "#325671", "#5a008c", "#7e734d", "#000000"])),
        ("Tramonto", p(["#ff1478", "#ff4b3c", "#ff8200", "#806964", "#0050c8", "#1a24b2", "#3000a0", "#8d098e", "#000000"])),
        ("Veleno blu", p(["#00aaff", "#00d5e4", "#00ffc8", "#2880c8", "#5000c8", "#2d00bb", "#1000b0", "#094dd4", "#000000"])),
        ("Oro e notte", p(["#ffaa00", "#ffc540", "#ffe080", "#ffa240", "#ff6400", "#963f46", "#402080", "#965e46", "#02000a"])),
        ("Giungla", p(["#00b482", "#80c841", "#ffdc00", "#ff8c32", "#ff3c64", "#733c59", "#003c50", "#007267", "#000000"])),
    ]
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    let d = r(20.0, 70.0) * if rnd() < 0.5 { -1.0 } else { 1.0 };
    let s = if rnd() < 0.4 { r(120.0, 200.0) } else { 0.0 };
    (0..8).map(|i| hsl(h + d * i as f64 + if i > 4 { s } else { 0.0 }, 1.0, r(0.36, 0.6))).chain(["#000000".into()]).collect()
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Proiezione", json!({})),
        ("Live", json!({"breath": 0.6, "wave": 0, "drift": 0, "rot": 0, "pluck": 0.7, "hue": 0.4, "twin": 0.3})),
        ("Libero", json!({"wave": 0, "rot": 0, "spring": 0.85, "pulse": 0.6, "frame": 0.7, "wander": 0.3, "drift": 0.2, "morf": 10})),
        ("Seta tesa", json!({"lines": 220, "fans": 5, "width": 0.28, "sfuc": 1, "wave": 0.7, "drift": 0.12, "rot": 0.08, "twin": 0.25, "morf": 14})),
        ("Funi", json!({"fans": 4, "lines": 12, "width": 5.5, "tondo": 1, "tre": 0.85, "passo": 2.6, "sci": 0.9, "wave": 0.35, "wander": 0.4, "drift": 0.12, "rot": 0.05, "white": 0, "sfuc": 0.5})),
        ("Cavi al neon", json!({"lines": 26, "width": 1.5, "tondo": 0.7, "sci": 0.2, "bag": 0.6, "pulse": 0.45, "deep": 0.45, "wave": 0.3, "rot": 0.06, "white": 0})),
        ("Cupola 3D", json!({"fans": 12, "lines": 44, "deep": 1, "wave": 0.35, "rot": 0.05, "neb": 0.9, "ton": 1, "zoom": 1.15, "orb": 6, "pit": 20, "width": 0.8, "forma": 4, "morf": 6})),
        ("Moiré fitto", json!({"lines": 300, "fans": 3, "width": 0.32, "drift": 0.5, "wave": 0.25, "rot": 0.04, "som": 0.4, "sfuc": 1, "white": 0})),
        ("Tunnel", json!({"tunnel": 0.4, "wave": 0.4, "rot": 0.12, "lines": 30, "width": 0.8, "sfuc": 0.6})),
        ("Arpa", json!({"harp": 0.9, "pluck": 0.5, "wave": 0.3, "rot": 0, "lines": 40, "fans": 5, "drift": 0.1, "tondo": 0.6, "width": 1.1})),
        ("Tondo", json!({"ton": 1, "zoom": 0.94, "fans": 9, "lines": 60, "width": 0.55, "wave": 0.5, "rot": 0.1, "sfuc": 0.7})),
        ("Tessitura", json!({"weave": 1, "lines": 70, "fans": 8, "width": 0.7, "wave": 0.4, "rot": 0.05, "sfuc": 0.6, "tondo": 0.5})),
        ("Specchio", json!({"spec": 3, "wave": 0.6, "orbit": 0.4, "lines": 70, "width": 0.55, "sfuc": 1, "rot": 0.1})),
        ("Mosh", json!({"mos": 0.55, "mosb": 20, "sep": 18, "sepv": 1.5, "lines": 60, "wave": 0.6, "rot": 0.3, "burst": 0.5, "sfuc": 0.5})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 14, (p.palettes)().len()), (true, 30));
        let v = p.get("Cupola 3D").unwrap();
        assert_eq!((v["fans"].as_f64(), v["orb"].as_f64(), v["forma"].as_f64(), v["wave"].as_f64()), (Some(12.0), Some(6.0), Some(4.0), Some(0.35)));
        assert_eq!((v["col"][1].as_str(), v["col"].as_array().unwrap().len()), (Some("#ff6a00"), 9));
        for k in ["speed", "onb", "onm", "res", "dkick", "dis2"] {
            assert!(v.get(k).is_none(), "{k}");
        }
        // blur e mosh spenti: il casuale non li mette; accesi, li usa
        for _ in 0..200 {
            let a = caso(&json!({ "onb": 0, "onm": 0 }), false);
            assert_eq!((a["mos"].as_f64(), a["blu"].as_f64(), a["blud"].as_f64()), (Some(0.0), Some(0.0), Some(0.0)));
            assert!(a.get("col").is_none() && a.get("inv").is_none() && a["lines"].as_f64().unwrap() % 2.0 == 0.0);
            assert!(MOV.iter().filter(|k| a[**k].as_f64() != Some(0.0)).count() >= 3);
            let b = caso(&json!({ "onb": 1, "onm": 1 }), true);
            assert!(b["mos"].as_f64().unwrap() >= 0.2 && b["blu"].as_f64().unwrap() + b["blud"].as_f64().unwrap() > 0.0);
            assert_eq!(b["col"].as_array().unwrap().len(), 9);
        }
        // figura successiva: 1..9 in giro, dalla libera si torna alle altre
        assert_eq!((figura(&json!({ "forma": 0, "morf": 21 })), figura(&json!({ "forma": 9, "morf": 2 }))["forma"].clone()), (json!({ "forma": 1, "morf": 3.0 }), json!(1)));
        let k = |key: &str| CORDE.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("forma"), 10.0), p.text(k("dkick"), 5.0), p.text(k("spec"), 3.0), p.text(k("orb"), 6.0)), ("Libera".into(), "Pizzica le corde".into(), "Quattro parti".into(), "6.0°/s".into()));
    }
}
