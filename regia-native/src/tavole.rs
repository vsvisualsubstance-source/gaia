//! Tessuto Tavole (28/12/2026): il generatore "tavole" del motore (video-engine/src/tavole.rs, la pagina "Tessuto
//! Tavole · PCB e città" della Regia web v66; piante, prospetti ed edifici, che la pagina ha tolto, qui restano). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.

use crate::linee::q;
use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const TAVOLE: [Par; 97] = [
    ("forma", "Generatore", 0.0, 11.0, 0.0, "forma"),
    ("seme", "Variante", 0.0, 999.0, 1.0, "n"),
    ("gpro", "Proporzione base / altezza", 0.5, 3.0, 1.6, ""),
    ("dens", "Densità", 0.0, 1.0, 0.5, ""),
    ("det", "Dettaglio dei volumi", 0.0, 1.0, 0.5, ""),
    ("alt", "Altezza dei volumi", 0.05, 4.0, 1.0, "×"),
    ("stac", "Distacco dei piani", 0.0, 1.5, 0.45, ""),
    ("copie", "Copie a raggiera", 1.0, 8.0, 1.0, "n"),
    ("nic", "Chip grandi", 0.0, 14.0, 5.0, "n"),
    ("pas", "Componenti piccoli", 0.0, 220.0, 70.0, "n"),
    ("ram", "Piste", 0.0, 2.0, 0.0, "ram"),
    ("rams", "Larghezza delle piste", 0.2, 2.0, 1.0, "×"),
    ("pour", "Massa a retino", 0.0, 1.0, 0.4, ""),
    ("lam", "Spie che lampeggiano", 0.0, 1.0, 0.6, ""),
    ("stile", "Tipo di pianta", 0.0, 3.0, 0.0, "stile"),
    ("stanze", "Numero di stanze", 3.0, 40.0, 9.0, "n"),
    ("piani", "Piani", 1.0, 24.0, 5.0, "n"),
    ("muri", "Muri tagliati", 0.0, 2.0, 1.0, "muri"),
    ("arr", "Arredi", 0.0, 1.0, 1.0, "arr"),
    ("quo", "Quote e assi", 0.0, 1.0, 1.0, "quo"),
    ("tes", "Scritte", 0.0, 1.0, 1.0, "tes"),
    ("ret", "Fittezza dei retini", 0.0, 1.0, 0.5, ""),
    ("grit", "Griglia di fondo", 0.0, 2.0, 0.0, "grit"),
    ("grig", "Forza della griglia", 0.0, 1.0, 0.25, ""),
    ("grip", "Passo della griglia", 0.02, 0.5, 0.1, ""),
    ("cicl", "Ciclo", 0.0, 2.0, 2.0, "cicl"),
    ("cdur", "Durata del disegno", 0.2, 60.0, 7.0, "s"),
    ("cten", "Quanto resta", 0.0, 120.0, 9.0, "s"),
    ("morf", "Durata della cancellazione", 0.1, 10.0, 1.4, "s"),
    ("pun", "Punta luminosa", 0.0, 2.0, 0.8, ""),
    ("spess", "Spessore", 0.3, 8.0, 1.4, ""),
    ("prosp", "Spessore in prospettiva", 0.0, 1.0, 0.35, ""),
    ("nasc", "Parti nascoste", 0.0, 2.0, 2.0, "nasc"),
    ("tratl", "Lunghezza del tratteggio", 0.005, 0.2, 0.025, ""),
    ("som", "Luce dove si incrociano", 0.0, 1.0, 0.3, ""),
    ("gvc", "Varietà di colore", 0.0, 1.0, 0.0, ""),
    ("imp", "Impulsi · Quantità", 0.0, 1.0, 0.35, ""),
    ("impv", "Impulsi · Velocità", 0.0, 4.0, 0.8, ""),
    ("impl", "Impulsi · Lunghezza", 0.02, 1.0, 0.18, ""),
    ("impf", "Impulsi · Forza", 0.0, 4.0, 1.5, ""),
    ("riem", "Riempimento delle facce", 0.0, 1.0, 0.25, ""),
    ("luc", "Luce", 0.0, 2.0, 0.9, ""),
    ("laz", "Direzione della luce", -180.0, 180.0, 40.0, "°"),
    ("lel", "Altezza della luce", -20.0, 89.0, 50.0, "°"),
    ("lor", "Luce che gira", -60.0, 60.0, 0.0, "°/s"),
    ("orto", "Camera · Assonometria", 0.0, 1.0, 0.0, ""),
    ("yaw", "Camera · Angolo orizzontale", -180.0, 180.0, 0.0, "°"),
    ("pit", "Camera · Angolo verticale", -89.0, 89.0, 0.0, "°"),
    ("rol", "Camera · Inclinazione", -180.0, 180.0, 0.0, "°"),
    ("dist", "Camera · Distanza", 0.15, 12.0, 2.6, ""),
    ("fov", "Camera · Apertura", 15.0, 120.0, 50.0, "°"),
    ("mirx", "Camera · Mira orizzontale", -2.0, 2.0, 0.0, ""),
    ("miry", "Camera · Mira verticale", -1.5, 1.5, 0.0, ""),
    ("esp", "Camera · Esplora il disegno", 0.0, 1.0, 0.0, ""),
    ("orb", "Camera · Orbita automatica", -60.0, 60.0, 0.0, "°/s"),
    ("gir", "Camera · Rollio automatico", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Camera · Camera che vaga", 0.0, 1.0, 0.08, ""),
    ("fuoco", "Camera · Distanza di fuoco", 0.15, 12.0, 2.6, ""),
    ("sfoc", "Camera · Sfocatura di profondità", 0.0, 2.0, 0.0, ""),
    ("sep", "Separazione RGB", 0.0, 60.0, 0.0, "px"),
    ("sepa", "Angolo della separazione", -180.0, 180.0, 0.0, "°"),
    ("sepv", "Irregolarità", 0.0, 2.0, 0.7, ""),
    ("mos", "Mosh", 0.0, 1.0, 0.0, ""),
    ("mosb", "Dimensione dei blocchi", 4.0, 96.0, 16.0, "px"),
    ("blut", "Blur · Tipo di blur", 0.0, 2.0, 0.0, "blut"),
    ("blu", "Blur · Quantità", 0.0, 60.0, 0.0, "px"),
    ("blua", "Blur · Angolo (direzionale)", -180.0, 180.0, 0.0, "°"),
    ("sfu", "Blur · Sbavatura RGB", 0.0, 1.0, 1.0, ""),
    ("scia", "Scia", 0.0, 0.99, 0.0, ""),
    ("sciaz", "Zoom della scia", 0.94, 1.06, 0.985, ""),
    ("sciar", "Rotazione della scia", -3.0, 3.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.2, ""),
    ("nucleo", "Nucleo chiaro", 0.0, 1.0, 0.15, ""),
    ("inte", "Intensità", 0.1, 3.0, 1.0, ""),
    ("neb", "Nebbia", 0.0, 2.0, 0.1, ""),
    ("inv", "Inversione", 0.0, 3.0, 0.0, "inv"),
    ("invq", "Quantità inversione", 0.0, 1.0, 1.0, ""),
    ("sat", "Saturazione", 0.0, 2.0, 1.0, ""),
    ("contr", "Contrasto", 0.5, 2.0, 1.0, ""),
    ("lum", "Luminosità", 0.2, 1.5, 1.0, ""),
    ("tinta", "Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("speed", "Velocità generale", 0.0, 3.0, 0.9, "×"),
    ("tipo", "Nel casuale", 0.0, 4.0, 0.0, "tipo"),
    ("onb", "Blur · Acceso", 0.0, 1.0, 0.0, "onb"),
    ("onm", "Mosh · Acceso", 0.0, 1.0, 0.0, "onm"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 26.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 26.0, 3.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 26.0, 6.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 26.0, 2.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 27] = ["Nessuno", "Altezza dei volumi", "Misura dei moduli", "Spettro: una banda per modulo", "Distacco dei piani", "Onda d’urto", "Impulsi", "Velocità degli impulsi", "Larghezza delle piste", "Spessore delle linee", "Disegno che si ritira", "Colore", "Riempimento delle facce", "Griglia di fondo", "Direzione della luce", "Intensità", "Zoom camera", "Rotazione camera", "Scossa camera", "Bagliore", "Scia", "Rotazione tinta", "Inversione colore", "Mix palette A / B", "Separazione RGB", "Mosh", "Blur"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "forma" => &["Circuito 2D", "Circuito 3D", "Circuito a strati", "Città circuito", "Pianta", "Prospetto", "Sezione", "Edificio 3D", "Piani esplosi 3D", "Città 3D", "Tavola tecnica", "Città a volo d’uccello"],
        "ram" => &["Piene", "A contorno", "Solo linea"],
        "stile" => &["Secondo la variante", "Casa", "Uffici", "Rotonda"],
        "muri" => &["Vuoti", "A retino", "Pieni"],
        "arr" => &["No", "Sì"],
        "quo" => &["No", "Sì"],
        "tes" => &["No", "Sì"],
        "grit" => &["Righe", "Punti", "Crocette"],
        "cicl" => &["Resta disegnato", "Ridisegna lo stesso", "Ogni volta una variante"],
        "nasc" => &["Visibili", "Tratteggiate", "Cancellate"],
        "blut" => &["Uniforme", "Direzionale", "Zoom"],
        "inv" => &["Nessuna", "Negativo", "Tinta complementare", "Solo luce"],
        "tipo" => &["Tutto", "Solo PCB", "Solo città", "Solo PCB piatto", "Solo 3D"],
        "onb" => &["No", "Sì"],
        "onm" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "tavole",
    title: "Tessuto PCB e città",
    note: "Il disegno si traccia, resta e si cancella da solo: tempi e varianti sono in Disegno. Le città stanno sempre sul nero, i circuiti su un fondo scuro. Cambiando Generatore l'inquadratura si mette a posto da sola. I circuiti molto fitti possono metterci fino a un secondo: intanto resta il foglio di prima. L'audio è quello scelto in Audio; i preset non toccano audio e velocità.",
    par: &TAVOLE,
    scelte,
    cols: &["Segno", "Leggero", "Accento", "Note", "Fondo"],
    col_a: &["#ffb84a", "#1f9a5a", "#f4e6a8", "#8fe0b0", "#021a10"],
    col_b: &["#cfe4ff", "#4f86d8", "#ffcf5a", "#7fb4ff", "#06204a"],
    testi: &[],
    fissi: &["speed", "tipo", "onb", "onm"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Ridisegna", Act::Cmd("ridisegna")),
        ("Nuova variante", Act::Cmd("variante")),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stesso generatore", Act::Caso(caso_stesso)),
        ("Generatore successivo", Act::Metti(|o| vista((num(o, "forma") as usize + 1) % 12))),
        ("Taglio di camera", Act::Metti(taglio)),
        ("Inverti colori", Act::Metti(|o| json!({ "inv": if num(o, "inv") > 0.0 { 0.0 } else { 1.0 } }))),
    ],
    palettes,
    pal_random,
    builtin,
    file: "tavole-preset.json",
    format: "Gaia-Tavole-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = TAVOLE.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
/// valori nei limiti della tabella, interi dove servono
fn fine(o: Map<String, Value>) -> Value {
    Value::Object(o.into_iter().map(|(k, v)| {
        let v = match (TAVOLE.iter().find(|f| f.0 == k), v.as_f64()) {
            (Some(f), Some(x)) => { let x = x.clamp(f.2, f.3); json!(if f.5 == "n" || !scelte(f.5).is_empty() { x.round() } else { (x * 1000.0).round() / 1000.0 }) }
            _ => v,
        };
        (k, v)
    }).collect())
}
fn metti(o: &mut Map<String, Value>, v: &[(&str, f64)]) { for (k, x) in v { o.insert(k.to_string(), json!(x)); } }
/// i generatori in piano sul foglio
fn due(f: usize) -> bool { matches!(f, 0 | 4 | 5 | 6 | 10) }
/// le citta': fatta di chip, vista da fuori, a volo d'uccello
fn citta(f: usize) -> bool { matches!(f, 3 | 9 | 11) }
/// generatore con la sua inquadratura
fn vista(f: usize) -> Value {
    let (orto, yaw, pit, dist, orb, vaga) = if due(f) { (0.0, 0.0, 0.0, 2.6, 0.0, 0.08) } else if f == 7 || f == 8 { (1.0, -45.0, 35.0, 3.2, 0.0, 0.0) } else if f == 11 { (0.0, 20.0, 34.0, 1.7, 5.0, 0.2) } else { (0.0, -32.0, 36.0, 3.1, 4.0, 0.2) };
    let mut o = Map::new();
    metti(&mut o, &[("forma", f as f64), ("orto", orto), ("yaw", yaw), ("pit", pit), ("rol", 0.0), ("dist", dist), ("fuoco", dist), ("orb", orb), ("vaga", vaga), ("esp", 0.0), ("mirx", 0.0), ("miry", 0.0)]);
    if f == 11 { metti(&mut o, &[("esp", 0.7)]); }
    if citta(f) { metti(&mut o, &[("riem", 0.0), ("nasc", 2.0), ("grig", 0.0)]); }
    fine(o)
}
fn un(a: &[f64]) -> f64 { a[((rnd() * a.len() as f64) as usize).min(a.len() - 1)] }
fn intero(a: f64, b: f64) -> f64 { r(a, b).round() }

/// taglio di camera della pagina: salta a un'altra inquadratura
fn taglio(ora: &Value) -> Value {
    let d = !due(num(ora, "forma") as usize);
    let mut o = Map::new();
    let dist = r(0.7, 3.2);
    metti(&mut o, &[
        ("yaw", if d { intero(-90.0, 90.0) } else { intero(-30.0, 30.0) }), ("pit", if d { intero(10.0, 65.0) } else { intero(-28.0, 28.0) }), ("rol", intero(-12.0, 12.0)), ("dist", dist), ("fuoco", dist),
        ("mirx", if dist < 1.6 { r(-0.8, 0.8) } else { 0.0 }), ("miry", if dist < 1.6 { r(-0.4, 0.4) } else { 0.0 }),
    ]);
    o.insert("taglio".into(), json!(true));
    fine(o)
}
/// "Casuale" della pagina (casoF): tutto ai valori iniziali tranne inversione e tempi del disegno, poi si estrae
fn caso(ora: &Value, g: usize) -> Map<String, Value> {
    let mut o = Map::new();
    for k in ["forma", "seme", "gpro", "dens", "det", "alt", "stac", "copie", "nic", "pas", "ram", "rams", "pour", "lam", "stile", "stanze", "piani", "muri", "arr", "quo", "tes", "ret", "grit", "grig", "grip", "pun", "spess", "prosp", "nasc", "tratl", "som", "gvc", "imp", "impv", "impl", "impf", "riem", "luc", "laz", "lel", "lor", "orto", "yaw", "pit", "rol", "dist", "fov", "mirx", "miry", "esp", "orb", "gir", "vaga", "fuoco", "sfoc", "sep", "sepa", "sepv", "mos", "mosb", "blut", "blu", "blua", "sfu", "scia", "sciaz", "sciar", "bag", "nucleo", "inte", "neb", "sat", "contr", "lum", "tinta", "giro"] { o.insert(k.into(), json!(num(&Value::Null, k))); }
    let on = |k: &str| num(ora, k) > 0.0;
    let gf = g as f64;
    metti(&mut o, &[("forma", gf), ("seme", intero(0.0, 999.0)), ("gpro", r(1.2, 2.2)), ("dens", r(0.2, 0.95)), ("det", r(0.15, 0.85))]);
    if g < 4 {
        metti(&mut o, &[("nic", intero(2.0, if g == 3 { 12.0 } else { 9.0 })), ("pas", intero(2.0, 30.0) * 5.0), ("ram", un(&[0.0, 0.0, 0.0, 1.0, 2.0])), ("rams", r(0.7, 1.5)), ("pour", if q(0.5) { r(0.2, 1.0) } else { 0.0 }), ("lam", r(0.0, 1.0)), ("imp", r(0.2, 0.9)), ("impf", r(1.0, 3.0)), ("grig", 0.0)]);
    } else {
        metti(&mut o, &[
            ("stile", intero(0.0, 3.0)), ("stanze", intero(5.0, if g == 10 { 10.0 } else { 26.0 })), ("piani", if g == 8 { intero(2.0, 5.0) } else { intero(2.0, if g == 5 || g == 7 { 14.0 } else { 7.0 }) }), ("muri", intero(0.0, 2.0)), ("arr", q(0.85) as u8 as f64), ("quo", q(0.8) as u8 as f64),
            ("imp", if q(0.5) { r(0.1, 0.6) } else { 0.0 }), ("grig", if q(0.6) { r(0.1, 0.4) } else { 0.0 }), ("grit", intero(0.0, 2.0)), ("ret", r(0.15, 0.9)),
        ]);
    }
    metti(&mut o, &[
        ("riem", if q(0.25) { 0.0 } else { r(0.1, 0.6) }), ("spess", if g == 10 { 1.0 } else { r(0.9, 2.2) }), ("som", r(0.1, 0.7)), ("gvc", if q(0.35) { r(0.1, 0.6) } else { 0.0 }), ("laz", intero(-120.0, 120.0)), ("lel", intero(20.0, 70.0)),
        ("nasc", un(&[2.0, 2.0, 2.0, 1.0, 0.0])), ("impv", r(0.3, 1.6)), ("impl", r(0.06, 0.4)), ("pun", r(0.3, 1.5)),
    ]);
    if !due(g) {
        let ax = q(if g == 7 || g == 8 { 0.7 } else { 0.3 });
        metti(&mut o, &[
            ("orto", ax as u8 as f64), ("yaw", if ax { un(&[-45.0, 45.0, -30.0, 30.0]) } else { intero(-60.0, 60.0) }), ("pit", if ax { un(&[35.0, 30.0, 45.0]) } else { intero(14.0, 55.0) }), ("dist", if ax { r(2.6, 3.4) } else { r(1.8, 3.3) }), ("orb", if ax { 0.0 } else { r(-8.0, 8.0) }),
            ("vaga", if ax { 0.0 } else { r(0.05, 0.35) }), ("stac", if g == 2 { r(0.18, 0.42) } else { r(0.35, 0.8) }), ("alt", r(0.7, 1.7)), ("sfoc", if !ax && q(0.3) { r(0.1, 0.5) } else { 0.0 }),
        ]);
        if q(0.18) && !ax { metti(&mut o, &[("dist", r(0.6, 1.1)), ("esp", r(0.5, 1.0)), ("sfoc", r(0.2, 0.7))]); }
    } else if q(0.25) {
        metti(&mut o, &[("dist", r(0.7, 1.5)), ("esp", r(0.6, 1.0))]);
        if q(0.5) { metti(&mut o, &[("yaw", intero(-35.0, 35.0)), ("pit", intero(-30.0, 30.0))]); }
    } else if q(0.25) {
        metti(&mut o, &[("yaw", intero(-30.0, 30.0)), ("pit", intero(-28.0, 28.0)), ("dist", r(2.3, 2.8))]);
    }
    let mut bag = r(0.08, 0.45);
    if citta(g) {
        // quasi sempre sole linee sul nero
        let li = q(0.85);
        let nasc = if li { un(&[2.0, 2.0, 2.0, 0.0]) } else { 2.0 };
        metti(&mut o, &[("riem", if li { 0.0 } else { r(0.1, 0.35) }), ("nasc", nasc), ("grig", 0.0)]);
        if nasc == 0.0 { metti(&mut o, &[("spess", r(0.6, 0.95)), ("som", r(0.0, 0.15)), ("dens", r(0.15, 0.5)), ("gvc", r(0.3, 0.7))]); bag = 0.06; }
        if g != 3 { metti(&mut o, &[("piani", intero(3.0, 9.0))]); }
    }
    if g == 11 {
        metti(&mut o, &[("orto", 0.0), ("yaw", intero(-180.0, 180.0)), ("pit", intero(26.0, 52.0)), ("dist", r(1.25, 2.1)), ("esp", r(0.5, 1.0)), ("orb", r(2.0, 8.0) * un(&[1.0, -1.0])), ("vaga", r(0.15, 0.4)), ("sfoc", if q(0.4) { r(0.1, 0.35) } else { 0.0 }), ("alt", r(0.9, 1.9))]);
    }
    let dist = o["dist"].as_f64().unwrap();
    metti(&mut o, &[
        ("fuoco", dist), ("bag", bag), ("scia", if q(0.1) { r(0.5, 0.88) } else { 0.0 }), ("sep", if q(0.25) { r(1.0, 8.0) } else { 0.0 }), ("sepv", r(0.2, 1.4)), ("sepa", intero(-180.0, 180.0)),
        ("mos", if on("onm") { r(0.2, 0.75) } else { 0.0 }), ("mosb", intero(8.0, 48.0)), ("blu", if on("onb") { r(1.0, 8.0) } else { 0.0 }), ("blut", if q(0.6) { 0.0 } else { intero(1.0, 2.0) }), ("blua", intero(-90.0, 90.0)),
    ]);
    o
}
fn caso_tutto(ora: &Value) -> Value {
    let l: &[f64] = [&[0.0, 1.0, 2.0, 3.0, 9.0, 9.0, 11.0, 11.0][..], &[0.0, 1.0, 2.0], &[3.0, 9.0, 11.0], &[0.0], &[1.0, 2.0, 3.0, 9.0, 11.0]][(num(ora, "tipo") as usize).min(4)];
    let mut o = caso(ora, un(l) as usize);
    let p = palettes();
    o.insert("col".into(), json!(if q(0.5) { p[(rnd() * p.len() as f64) as usize].1.clone() } else { pal_random() }));
    fine(o)
}
/// lo stesso generatore, senza toccare i colori
fn caso_stesso(ora: &Value) -> Value { fine(caso(ora, num(ora, "forma") as usize)) }
/// palette nuova a caso (palCaso della pagina): i blu piu' chiari, perche' si vedano sul nero
fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    let k = |x: f64, l: f64| { let b = (x - 245.0).to_radians().cos().max(0.0); hsl(x, 1.0 - 0.1 * b, l + 0.2 * b * b) };
    vec![k(h, 0.54), k(h + r(40.0, 200.0), 0.36), k(h + r(25.0, 140.0), 0.55), k(h + r(140.0, 260.0), 0.55), if q(0.4) { "#000000".into() } else { hsl(h + r(150.0, 230.0), r(0.4, 0.9), r(0.03, 0.11)) }]
}

/// le palette della pagina
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Scheda verde", p(["#ffb84a", "#1f9a5a", "#f4e6a8", "#8fe0b0", "#021a10"])),
        ("Cianografia", p(["#cfe4ff", "#4f86d8", "#ffcf5a", "#7fb4ff", "#06204a"])),
        ("CAD", p(["#e8e8ec", "#4a8a96", "#ffd23c", "#ff3c50", "#000000"])),
        ("Ambra", p(["#ffb000", "#7a4600", "#ffe08a", "#ff6a00", "#080400"])),
        ("Bianco", p(["#d8d8dc", "#6a6a74", "#ffffff", "#b01420", "#000000"])),
        ("Ciano e rosso", p(["#46f0e2", "#17807c", "#ff2a3c", "#a00c14", "#000000"])),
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

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Scheda verde", json!({"col":["#ffb84a","#1f9a5a","#f4e6a8","#8fe0b0","#021a10"],"grig":0,"riem":0.5,"nic":6,"pas":110})),
        ("Scheda 3D", json!({"forma":1,"yaw":-32,"pit":36,"dist":3.1,"fuoco":3.1,"orb":4,"vaga":0.2,"seme":4,"riem":0.55,"grig":0,"nic":6,"pas":90,"col":["#ffb84a","#1f9a5a","#f4e6a8","#8fe0b0","#021a10"]})),
        ("Sopra le piste", json!({"forma":1,"seme":12,"yaw":-20,"pit":24,"dist":0.85,"fuoco":0.8,"sfoc":0.7,"esp":0.8,"orb":2,"vaga":0.3,"riem":0.5,"grig":0,"dens":0.4,"impf":2.5,"imp":0.6,"bag":0.35,"cicl":0,"col":["#ff9a2e","#0a5a6a","#ffe6a0","#30d0c0","#010a10"]})),
        ("Strati esplosi", json!({"forma":2,"yaw":-32,"pit":28,"dist":3.4,"fuoco":3.4,"orb":4,"vaga":0.2,"seme":7,"dens":0.35,"stac":0.42,"riem":0.2,"grig":0,"imp":0.5,"pour":0,"col":["#46f0e2","#17807c","#ff2a3c","#a00c14","#000000"]})),
        ("Città circuito", json!({"forma":3,"yaw":-32,"pit":30,"dist":3.1,"fuoco":3.1,"orb":4,"vaga":0.2,"seme":5,"riem":0,"nic":9,"pas":60,"grig":0,"imp":0.6,"impf":2.2,"bag":0.35,"alt":1.3,"col":["#00d8ff","#2030b0","#ff3a70","#ffb030","#02030e"]})),
        ("Pianta", json!({"forma":4,"seme":3,"stile":1,"col":["#e8e8ec","#4a8a96","#ffd23c","#ff3c50","#000000"],"imp":0})),
        ("Pianta blu", json!({"forma":4,"seme":8,"stile":1,"stanze":14,"muri":2,"col":["#cfe4ff","#4f86d8","#ffcf5a","#7fb4ff","#06204a"],"imp":0.1,"grig":0.35})),
        ("Rotonda", json!({"forma":4,"seme":2,"stile":3,"col":["#cfe4ff","#4f86d8","#ffcf5a","#7fb4ff","#06204a"],"grig":0.2,"imp":0.3})),
        ("Uffici", json!({"forma":4,"seme":5,"stile":2,"stanze":20,"gpro":2,"muri":2,"col":["#e8e8ec","#4a8a96","#ffd23c","#ff3c50","#000000"],"imp":0})),
        ("Prospetto", json!({"forma":5,"seme":3,"piani":5,"col":["#e8e8ec","#4a8a96","#ffd23c","#ff3c50","#000000"],"imp":0,"grig":0.15})),
        ("Sezione", json!({"forma":6,"seme":4,"piani":4,"col":["#cfe4ff","#4f86d8","#ffcf5a","#7fb4ff","#06204a"],"imp":0,"muri":2})),
        ("Edificio in assonometria", json!({"forma":7,"orto":1,"yaw":-45,"pit":35,"orb":0,"vaga":0,"dist":2.6,"fuoco":2.6,"seme":6,"piani":7,"riem":0.25,"imp":0.2,"col":["#e8e8ec","#4a8a96","#ffd23c","#ff3c50","#000000"],"grig":0.12})),
        ("Piani esplosi", json!({"forma":8,"orto":1,"yaw":-38,"pit":33,"orb":0,"vaga":0,"dist":3.6,"fuoco":3.6,"seme":3,"stanze":10,"piani":3,"stac":0.62,"riem":0.35,"col":["#46f0e2","#17807c","#ff2a3c","#a00c14","#000000"],"imp":0.15,"grig":0.1})),
        ("Città", json!({"forma":9,"yaw":-32,"pit":36,"dist":3.1,"fuoco":3.1,"orb":5,"vaga":0.2,"seme":3,"riem":0,"spess":1.1,"dens":0.5,"col":["#ffb000","#7a4600","#ffe08a","#ff6a00","#000000"],"grig":0,"imp":0.4})),
        ("Città a volo radente", json!({"forma":9,"seme":9,"yaw":20,"pit":14,"dist":1.5,"fuoco":1.5,"sfoc":0.35,"orb":6,"vaga":0.3,"alt":1.5,"riem":0.3,"spess":1.2,"cicl":0,"grig":0,"imp":0.5,"bag":0.35,"col":["#ff2a3c","#1030ff","#ffb000","#46f0e2","#000004"]})),
        ("Città blu", json!({"forma":9,"yaw":-32,"vaga":0.2,"seme":41,"riem":0,"spess":1.2,"dens":0.75,"det":0.7,"orb":-4,"pit":28,"dist":2.6,"fuoco":2.6,"alt":1.4,"imp":0.5,"impf":2.2,"bag":0.3,"grig":0,"col":["#00b8ff","#1030c0","#ff3a70","#6a5cff","#000000"]})),
        ("Città trasparente", json!({"forma":9,"yaw":-32,"vaga":0.2,"seme":17,"riem":0,"nasc":0,"spess":0.7,"dens":0.25,"orb":6,"pit":32,"dist":2.8,"fuoco":2.8,"som":0.1,"bag":0.08,"gvc":0.5,"imp":0.5,"grig":0,"col":["#46f0e2","#17607c","#ff2a3c","#a00c5a","#000000"]})),
        ("Città a volo d’uccello", json!({"forma":11,"seme":9,"yaw":20,"pit":34,"dist":1.7,"fuoco":1.7,"sfoc":0.15,"orb":5,"esp":0.7,"vaga":0.3,"alt":1.4,"riem":0,"spess":1.2,"cicl":0,"grig":0,"imp":0.5,"bag":0.35,"col":["#ff2a3c","#1030ff","#ffb000","#46f0e2","#000000"]})),
        ("Volo notturno", json!({"forma":11,"seme":28,"yaw":-35,"pit":30,"dist":1.5,"fuoco":1.5,"sfoc":0.2,"orb":-4,"esp":0.9,"vaga":0.35,"alt":1.7,"dens":0.7,"riem":0,"spess":1.1,"cicl":0,"grig":0,"imp":0.8,"impf":2.6,"bag":0.4,"col":["#ff8a1f","#5a1cc0","#00d8ff","#ff2a7a","#000000"]})),
        ("Città piena", json!({"forma":9,"yaw":-32,"pit":36,"dist":3.1,"fuoco":3.1,"vaga":0.2,"seme":3,"riem":0.3,"spess":1.1,"orb":5,"imp":0.4,"grig":0,"col":["#ff2a3c","#1030ff","#ffb000","#46f0e2","#000004"]})),
        ("Tavola tecnica", json!({"forma":10,"seme":4,"stanze":8,"piani":4,"spess":1,"col":["#cfe4ff","#4f86d8","#ffcf5a","#7fb4ff","#06204a"],"imp":0.1,"grig":0.2,"cdur":12})),
        ("Scheda RGB", json!({"nic":7,"pas":110,"seme":21,"dens":0.7,"ram":1,"riem":0,"grig":0,"pour":0,"sep":5,"imp":0.8,"impf":2.5,"bag":0.4,"spess":1.6,"gvc":0.4,"col":["#00ff00","#0040ff","#ff0000","#ff0060","#000000"]})),
        ("Laser rosso", json!({"forma":3,"seme":15,"yaw":-32,"pit":20,"dist":2.6,"fuoco":2.6,"orb":4,"vaga":0.2,"ram":2,"riem":0,"nasc":0,"grig":0,"bag":0.6,"sep":4,"imp":0.7,"som":0.8,"col":["#ff0018","#7a1030","#ff7050","#ff00a0","#000000"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 23, (p.palettes)().len()), (true, 26));
        // ogni valore dei preset sta nella tabella e nei suoi limiti
        for (n, v) in builtin() {
            for (k, x) in v.as_object().unwrap() {
                if k.starts_with("col") { continue; }
                let f = TAVOLE.iter().find(|f| f.0 == k).unwrap_or_else(|| panic!("{n}: {k}"));
                assert!((f.2..=f.3).contains(&x.as_f64().unwrap()), "{n}: {k} {x}");
            }
        }
        assert_eq!(pal_random().len(), 5);
        for i in 0..600 {
            let v = i % 12;
            let a = caso_stesso(&json!({ "forma": v }));
            assert!(a["forma"] == json!(v as f64) && a.get("col").is_none() && a.get("cdur").is_none() && a.get("speed").is_none() && a["fuoco"] == a["dist"], "{a}");
            let b = caso_tutto(&json!({ "tipo": 3 }));
            assert!(due(b["forma"].as_f64().unwrap() as usize) && b["col"].as_array().unwrap().len() == 5 && b["mos"] == json!(0.0));
            assert!(caso_tutto(&json!({ "tipo": 1 }))["forma"].as_f64().unwrap() < 3.0 && citta(caso_tutto(&json!({ "tipo": 2 }))["forma"].as_f64().unwrap() as usize));
        }
        assert_eq!((&vista(7)["orto"], &vista(0)["dist"], &vista(9)["pit"], &vista(11)["esp"]), (&json!(1.0), &json!(2.6), &json!(36.0), &json!(0.7)));
        let k = |key: &str| TAVOLE.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("forma"), 9.0), p.text(k("nasc"), 1.0), p.text(k("dkick"), 5.0)), ("Città 3D".into(), "Tratteggiate".into(), "Onda d’urto".into()));
    }
}
