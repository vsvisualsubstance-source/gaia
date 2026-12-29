//! Tessuto Micelio (28/12/2026): il generatore "micelio" del motore (video-engine/src/micelio.rs, la pagina "Tessuto
//! Micelio" della Regia web v56). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.

use crate::linee::q;
use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const MICELIO: [Par; 113] = [
    ("vari", "Variante", 0.0, 11.0, 0.0, "vari"),
    ("num", "Particelle", 0.0, 4.0, 2.0, "num"),
    ("seme", "Semina", 0.0, 999.0, 1.0, "n"),
    ("der", "Deriva: la forma cambia da sola", 0.0, 1.0, 0.35, ""),
    ("auto", "Passa ad altra variante", 0.0, 1.0, 0.0, "auto"),
    ("autot", "Ogni quanto", 5.0, 180.0, 40.0, "s"),
    ("pas", "Durata del passaggio", 0.1, 20.0, 2.5, "s"),
    ("mot", "Motore", 0.0, 1.0, 0.0, "mot"),
    ("amp", "Ampiezza delle pieghe", 0.0, 1.0, 0.33, ""),
    ("pie", "Lembi sovrapposti", 0.0, 1.0, 0.9, ""),
    ("mol", "Prontezza", 0.005, 0.3, 0.05, ""),
    ("curs", "Scala del disegno", 0.3, 8.0, 1.25, ""),
    ("rug", "Ramificazione", 0.0, 1.0, 0.52, ""),
    ("gra", "Raccolta in filamenti", 0.0, 2.0, 0.85, ""),
    ("cur", "Vortici", 0.0, 2.0, 0.5, ""),
    ("curv", "Velocità delle pieghe", 0.0, 3.0, 0.5, ""),
    ("att", "Attrazione fra particelle", 0.0, 1.5, 0.35, ""),
    ("fog", "Grandezza del velo", 0.4, 1.6, 1.02, ""),
    ("sd0", "Fisario · Quanto lontano annusa", 1.0, 120.0, 14.0, "px"),
    ("sd1", "Fisario · Annusa di più dove è fitto", -100.0, 200.0, 40.0, "px"),
    ("sde", "Fisario · Curva della densità", 0.1, 4.0, 1.0, ""),
    ("sa0", "Fisario · Angolo dei sensi", 0.0, 180.0, 30.0, "°"),
    ("sa1", "Fisario · Sensi più larghi dove è fitto", -120.0, 120.0, 0.0, "°"),
    ("ra0", "Fisario · Quanto gira", 0.0, 180.0, 25.0, "°"),
    ("ra1", "Fisario · Gira di più dove è fitto", -120.0, 120.0, 0.0, "°"),
    ("md0", "Fisario · Passo", 0.1, 8.0, 1.0, ""),
    ("md1", "Fisario · Passo in più dove è fitto", -6.0, 12.0, 0.0, ""),
    ("tre", "Fisario · Tremore", 0.0, 1.0, 0.05, ""),
    ("folla", "Fisario · Fastidio della folla", 0.0, 3.0, 0.0, ""),
    ("tris", "Finezza", 0.0, 3.0, 1.0, "tris"),
    ("dec", "Memoria", 0.5, 0.995, 0.9, ""),
    ("dif", "Diffusione", 0.0, 1.0, 0.5, ""),
    ("varz", "Varietà nello spazio", 0.0, 1.0, 0.3, ""),
    ("vars", "Scala della varietà", 0.3, 8.0, 1.6, ""),
    ("spec", "Specie", 0.0, 2.0, 0.0, "spec"),
    ("ost", "Ostilità fra specie", -1.0, 3.0, 1.0, ""),
    ("nas", "Da dove nasce", 0.0, 5.0, 0.0, "nas"),
    ("spo", "Numero di spore", 1.0, 40.0, 7.0, "n"),
    ("ric", "Ricambio", 0.0, 3.0, 0.0, ""),
    ("bor", "Ai bordi", 0.0, 1.0, 1.0, "bor"),
    ("nut", "Nutrimento · Forma", 0.0, 5.0, 0.0, "nut"),
    ("nutf", "Nutrimento · Quanto attira", 0.0, 2.0, 0.6, ""),
    ("nutd", "Nutrimento · Dimensione", 0.1, 2.0, 1.0, ""),
    ("dimp", "Dimensione delle particelle", 0.4, 6.0, 1.1, "px"),
    ("veli", "Contrasto fra veli e fili", 0.4, 2.0, 0.95, ""),
    ("corpo", "Corpo continuo sotto la polvere", 0.0, 2.0, 0.7, ""),
    ("riv", "Rilievo illuminato", 0.0, 1.0, 0.0, ""),
    ("laz", "Direzione della luce", -180.0, 180.0, 40.0, "°"),
    ("lel", "Altezza della luce", 5.0, 89.0, 40.0, "°"),
    ("vol", "Spessore in profondità", 0.0, 1.5, 0.12, ""),
    ("ril", "Fili che sporgono", -1.0, 1.0, 0.15, ""),
    ("scin", "Scintillio", 0.0, 1.0, 0.05, ""),
    ("puls", "Pulsazione della linfa", 0.0, 1.0, 0.0, ""),
    ("colm", "Il colore segue", 0.0, 3.0, 0.0, "colm"),
    ("cols", "Grandezza delle zone", 0.2, 5.0, 1.1, ""),
    ("colv", "Scorrimento dei colori", 0.0, 3.0, 0.35, ""),
    ("nod", "Colore dei nodi", 0.0, 1.0, 0.25, ""),
    ("orto", "Camera · Assonometria", 0.0, 1.0, 0.0, ""),
    ("yaw", "Camera · Angolo orizzontale", -180.0, 180.0, 0.0, "°"),
    ("pit", "Camera · Angolo verticale", -89.0, 89.0, 0.0, "°"),
    ("rol", "Camera · Inclinazione", -180.0, 180.0, 0.0, "°"),
    ("dist", "Camera · Distanza", 0.15, 8.0, 2.1, ""),
    ("fov", "Camera · Apertura", 15.0, 120.0, 50.0, "°"),
    ("mirx", "Camera · Mira orizzontale", -2.0, 2.0, 0.0, ""),
    ("miry", "Camera · Mira verticale", -1.5, 1.5, 0.0, ""),
    ("esp", "Camera · Esplora il disegno", 0.0, 1.0, 0.0, ""),
    ("orb", "Camera · Orbita automatica", -60.0, 60.0, 0.0, "°/s"),
    ("gir", "Camera · Rollio automatico", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Camera · Camera che vaga", 0.0, 1.0, 0.05, ""),
    ("fuoco", "Camera · Distanza di fuoco", 0.15, 8.0, 2.1, ""),
    ("sfoc", "Camera · Sfocatura di profondità", 0.0, 2.0, 0.0, ""),
    ("copie", "Camera · Copie a raggiera", 1.0, 8.0, 1.0, "n"),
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
    ("sciaz", "Zoom della scia", 0.94, 1.06, 1.0, ""),
    ("sciar", "Rotazione della scia", -3.0, 3.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.15, ""),
    ("nucleo", "Nucleo chiaro", 0.0, 1.0, 0.08, ""),
    ("inte", "Intensità", 0.1, 4.0, 1.0, ""),
    ("neb", "Nebbia", 0.0, 2.0, 0.1, ""),
    ("inv", "Inversione", 0.0, 3.0, 0.0, "inv"),
    ("invq", "Quantità inversione", 0.0, 1.0, 1.0, ""),
    ("sat", "Saturazione", 0.0, 2.0, 1.15, ""),
    ("contr", "Contrasto", 0.5, 2.0, 1.05, ""),
    ("lum", "Luminosità", 0.2, 1.5, 1.0, ""),
    ("lim", "Limite dei bianchi", 0.0, 1.0, 0.4, ""),
    ("tinta", "Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("speed", "Velocità generale", 0.0, 3.0, 0.9, "×"),
    ("peso", "Quanto l’audio muove la forma", 0.0, 1.5, 0.35, ""),
    ("tipo", "Nel casuale", 0.0, 2.0, 0.0, "tipo"),
    ("onb", "Blur · Acceso", 0.0, 1.0, 0.0, "onb"),
    ("onm", "Mosh · Acceso", 0.0, 1.0, 0.0, "onm"),
    ("nero", "Sfondo nero", 0.0, 1.0, 1.0, "nero"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 27.0, 2.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 27.0, 8.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 27.0, 9.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 27.0, 6.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 28] = ["Nessuno", "Velocità del micelio", "Ampiezza delle pieghe", "Quanto lontano annusa", "Quanto gira", "Attrazione fra particelle", "Onda d’urto", "Spruzzo di spore", "Spettro: una banda per zona", "Scintillio", "Dimensione delle particelle", "Corpo continuo", "Fili che sporgono", "Colore", "Nutrimento", "Direzione della luce", "Intensità", "Zoom camera", "Rotazione camera", "Scossa camera", "Bagliore", "Scia", "Rotazione tinta", "Inversione colore", "Mix palette A / B", "Separazione RGB", "Mosh", "Blur"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "vari" => &["Veli", "Veli annodati", "Fulmini", "Seta", "Tele", "Radici", "Rete", "Cordoni", "Spore", "Colonie", "Labirinto", "Corallo"],
        "num" => &["260 mila", "590 mila", "1 milione", "2 milioni", "4 milioni"],
        "auto" => &["Mai", "Ogni tanto"],
        "mot" => &["Velo che si piega", "Fisario che cammina"],
        "tris" => &["Grossa", "Media", "Fine", "Finissima"],
        "spec" => &["Una", "Due", "Tre"],
        "nas" => &["Ovunque", "Dal centro", "Da un anello", "Da più spore", "Dai bordi", "Dal nutrimento"],
        "bor" => &["Rientra dall’altro lato", "Rimbalza"],
        "nut" => &["Nessuna", "Punti", "Anelli", "Griglia", "Linee", "Scritta"],
        "colm" => &["Il velo, a zone lente", "La direzione", "La densità", "La specie"],
        "blut" => &["Uniforme", "Direzionale", "Zoom"],
        "inv" => &["Nessuna", "Negativo", "Tinta complementare", "Solo luce"],
        "tipo" => &["Tutte le varianti", "Solo veli", "Solo fisario"],
        "onb" => &["No", "Sì"],
        "onm" => &["No", "Sì"],
        "nero" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "micelio",
    title: "Tessuto Micelio",
    note: "Un milione di particelle si muove sulla scheda video. Se il video rallenta abbassa Particelle, Copie a raggiera o Qualità. La Variante cambia da sola tutti i cursori di Velo, Fisario e Nascita. L'audio è quello scelto in Audio: il kick fa l'onda d'urto; i preset non toccano audio, velocità, particelle e finezza.",
    par: &MICELIO,
    scelte,
    cols: &["Tinta 1", "Tinta 2", "Tinta 3", "Nodi", "Fondo"],
    col_a: &["#12e07a", "#9be04a", "#1aa8c8", "#c8ffb0", "#000000"],
    col_b: &["#ff0a96", "#7a1cff", "#ff2a50", "#ff8ad8", "#000000"],
    testi: &[("scritta", "MICELIO")],
    fissi: &["speed", "tipo", "peso", "onb", "onm", "nero", "num", "tris"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Rinasci", Act::Cmd("rinasci")),
        ("Nuova semina", Act::Metti(|_| json!({ "seme": intero(0.0, 999.0), "rinasci": true }))),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stessa variante", Act::Caso(caso_variante)),
        ("Variante successiva", Act::Metti(|o| variante((num(o, "vari") as usize + 1) % GEN.len()))),
        ("Taglio di camera", Act::Metti(taglio)),
        ("Inverti colori", Act::Metti(|o| json!({ "inv": if num(o, "inv") > 0.0 { 0.0 } else { 1.0 } }))),
    ],
    palettes,
    pal_random,
    builtin,
    file: "micelio-preset.json",
    format: "Gaia-Micelio-1",
};

fn num(o: &Value, k: &str) -> f64 {
    let f = MICELIO.iter().find(|f| f.0 == k).unwrap();
    o[k].as_f64().unwrap_or(f.4).clamp(f.2, f.3)
}
/// valori nei limiti della tabella, interi dove servono
fn fine(o: Map<String, Value>) -> Value {
    Value::Object(o.into_iter().map(|(k, v)| {
        let v = match (MICELIO.iter().find(|f| f.0 == k), v.as_f64()) {
            (Some(f), Some(x)) => { let x = x.clamp(f.2, f.3); json!(if f.5 == "n" || !scelte(f.5).is_empty() { x.round() } else { (x * 1000.0).round() / 1000.0 }) }
            _ => v,
        };
        (k, v)
    }).collect())
}
fn metti(o: &mut Map<String, Value>, v: &[(&str, f64)]) { for (k, x) in v { o.insert(k.to_string(), json!(x)); } }
/// una variante e' un genoma: questi parametri cambiano insieme, il resto dell'aspetto resta
const GENI: [&str; 32] = ["mot", "amp", "pie", "mol", "curs", "rug", "gra", "cur", "curv", "att", "fog", "sd0", "sd1", "sde", "sa0", "sa1", "ra0", "ra1", "md0", "md1", "tre", "folla", "dec", "dif", "varz", "vars", "spec", "ost", "nas", "spo", "ric", "bor"];
const GEN: [&[(&str, f64)]; 12] = [
    &[],
    &[("amp", 0.28), ("curs", 1.55), ("rug", 0.58), ("cur", 0.3), ("pie", 0.88), ("att", 0.5), ("sd0", 18.0)],
    &[("amp", 0.27), ("curs", 1.0), ("rug", 0.5), ("gra", 1.0), ("cur", 0.35), ("pie", 0.6), ("att", 0.35), ("sd0", 8.0), ("curv", 0.6)],
    &[("amp", 0.6), ("curs", 0.8), ("rug", 0.3), ("gra", 0.8), ("cur", 0.7), ("pie", 1.0), ("att", 0.1), ("varz", 0.1), ("curv", 0.35)],
    &[("amp", 0.16), ("curs", 3.0), ("rug", 0.55), ("gra", 1.1), ("cur", 0.1), ("pie", 0.6), ("att", 0.7), ("sd0", 24.0), ("dec", 0.93)],
    &[("mot", 1.0), ("nas", 3.0), ("spo", 5.0), ("ric", 0.08), ("bor", 1.0), ("amp", 0.12), ("curs", 1.6), ("sd0", 24.0), ("sd1", 0.0), ("sa0", 26.0), ("ra0", 13.0), ("md0", 2.6), ("dec", 0.945), ("dif", 0.4), ("tre", 0.25), ("varz", 0.4), ("folla", 3.0)],
    &[("mot", 1.0), ("amp", 0.05), ("sd0", 26.0), ("sd1", 10.0), ("sa0", 45.0), ("ra0", 45.0), ("md0", 1.2), ("dec", 0.92), ("bor", 0.0)],
    &[("mot", 1.0), ("amp", 0.1), ("sd0", 60.0), ("sd1", 60.0), ("sa0", 22.0), ("ra0", 12.0), ("md0", 2.0), ("dec", 0.94), ("dif", 0.8), ("bor", 0.0)],
    &[("mot", 1.0), ("nas", 3.0), ("spo", 14.0), ("ric", 1.2), ("bor", 1.0), ("amp", 0.4), ("curs", 2.0), ("sd0", 16.0), ("sd1", 0.0), ("sa0", 40.0), ("ra0", 18.0), ("md0", 2.2), ("dec", 0.9), ("tre", 0.5), ("varz", 0.5), ("folla", 2.0)],
    &[("mot", 1.0), ("spec", 2.0), ("ost", 1.2), ("amp", 0.05), ("sd0", 30.0), ("sd1", 20.0), ("sa0", 45.0), ("ra0", 35.0), ("md0", 1.3), ("dec", 0.93), ("bor", 0.0)],
    &[("mot", 1.0), ("amp", 0.0), ("sd0", 18.0), ("sd1", 0.0), ("sa0", 90.0), ("ra0", 60.0), ("md0", 0.8), ("dec", 0.9), ("dif", 0.8), ("bor", 0.0), ("varz", 0.15)],
    &[("mot", 1.0), ("nas", 1.0), ("ric", 0.08), ("bor", 1.0), ("amp", 0.12), ("curs", 3.0), ("sd0", 15.0), ("sd1", 0.0), ("sa0", 48.0), ("sa1", 0.0), ("ra0", 32.0), ("ra1", 0.0), ("md0", 2.2), ("dec", 0.94), ("dif", 0.5), ("tre", 0.2), ("varz", 0.5), ("vars", 2.5), ("folla", 3.0)],
];
fn gene(v: usize, k: &str) -> f64 { GEN[v].iter().find(|g| g.0 == k).map_or_else(|| num(&Value::Null, k), |g| g.1) }
fn genoma(v: usize) -> Map<String, Value> {
    let mut o: Map<String, Value> = GENI.iter().map(|k| (k.to_string(), json!(gene(v, k)))).collect();
    o.insert("vari".into(), json!(v));
    o
}
/// il fisario che nasce da un punto va fatto rinascere, il velo passa da una forma all'altra
fn nasce(o: &mut Map<String, Value>, v: usize) { if gene(v, "mot") > 0.0 && gene(v, "nas") > 0.0 { o.insert("rinasci".into(), json!(true)); } }
fn variante(v: usize) -> Value { let mut o = genoma(v); nasce(&mut o, v); Value::Object(o) }

fn un(a: &[f64]) -> f64 { a[((rnd() * a.len() as f64) as usize).min(a.len() - 1)] }
fn intero(a: f64, b: f64) -> f64 { r(a, b).round() }

/// taglio di camera della pagina: salta a un'altra inquadratura
fn taglio(_: &Value) -> Value {
    let d = q(0.5);
    let mut o = Map::new();
    let dist = r(0.7, 3.2);
    metti(&mut o, &[
        ("yaw", if d { intero(-90.0, 90.0) } else { intero(-30.0, 30.0) }), ("pit", if d { intero(10.0, 65.0) } else { intero(-28.0, 28.0) }), ("rol", intero(-12.0, 12.0)), ("dist", dist), ("fuoco", dist),
        ("mirx", if dist < 1.6 { r(-0.8, 0.8) } else { 0.0 }), ("miry", if dist < 1.6 { r(-0.4, 0.4) } else { 0.0 }),
    ]);
    o.insert("taglio".into(), json!(true));
    fine(o)
}
/// "Casuale" della pagina: parte dal genoma della variante e lo muta, poi cambia aspetto e inquadratura
fn caso(ora: &Value, v: usize) -> Map<String, Value> {
    let mut o = genoma(v);
    for (k, f) in ["amp", "curs", "rug", "gra", "cur", "att", "sd0", "sd1", "sa0", "ra0", "md0", "vars"].map(|k| (k, 0.35)).into_iter().chain([("pie", 0.3)]) {
        let x = o[k].as_f64().unwrap() * r(1.0 - f, 1.0 + f);
        o.insert(k.into(), json!(x));
    }
    // quello che la pagina rimette al valore iniziale
    for k in ["fov", "yaw", "rol", "orb", "gir", "vaga", "esp", "mirx", "miry", "orto", "sfoc", "copie", "sfu", "sciar", "nucleo", "inte", "neb", "sat", "contr", "lum", "tinta", "giro", "puls"] { let x = if k == "vaga" { 0.0 } else { num(&Value::Null, k) }; o.insert(k.into(), json!(x)); }
    let (pit, dist) = [(0.0, 1.6), (46.0, 1.35), (-46.0, 1.35)][(rnd() * 3.0).floor().min(2.0) as usize];
    let on = |k: &str| num(ora, k) > 0.0;
    metti(&mut o, &[
        ("seme", intero(0.0, 999.0)), ("varz", r(0.05, 0.8)), ("der", r(0.15, 0.7)), ("curv", gene(v, "curv") * r(0.6, 1.6)),
        ("dimp", r(0.8, 1.7)), ("veli", r(0.75, 1.3)), ("corpo", r(0.15, 1.0)), ("riv", if q(0.35) { r(0.5, 1.0) } else { 0.0 }), ("laz", intero(-120.0, 120.0)), ("lel", intero(20.0, 60.0)), ("vol", if q(0.4) { r(0.2, 0.7) } else { r(0.0, 0.15) }), ("ril", r(-0.1, 0.5)), ("scin", r(0.0, 0.2)),
        ("colm", if gene(v, "spec") > 0.0 { un(&[3.0, 3.0, 0.0]) } else { un(&[0.0, 0.0, 0.0, 0.0, 1.0, 2.0]) }), ("cols", r(0.5, 2.4)), ("colv", r(0.15, 0.9)), ("nod", r(0.0, 0.6)),
        ("pit", pit), ("dist", dist), ("fuoco", dist),
        ("bag", r(0.05, 0.4)), ("scia", if q(0.3) { r(0.5, 0.9) } else { 0.0 }), ("sciaz", if q(0.5) { 1.0 } else { r(0.985, 1.01) }), ("sep", if q(0.22) { r(1.0, 8.0) } else { 0.0 }), ("sepv", r(0.2, 1.4)), ("sepa", intero(-180.0, 180.0)),
        ("mos", if on("onm") { r(0.2, 0.75) } else { 0.0 }), ("mosb", intero(8.0, 48.0)), ("blu", if on("onb") { r(1.0, 8.0) } else { 0.0 }), ("blut", if q(0.6) { 0.0 } else { intero(1.0, 2.0) }), ("blua", intero(-90.0, 90.0)),
    ]);
    if q(0.18) { o.insert("copie".into(), json!(intero(2.0, 6.0))); }
    // la scritta scelta a mano resta
    if num(ora, "nut") < 5.0 { metti(&mut o, &[("nut", if q(0.25) { intero(1.0, 4.0) } else { 0.0 }), ("nutf", r(0.3, 1.1)), ("nutd", r(0.5, 1.6))]); }
    if v != num(ora, "vari") as usize { nasce(&mut o, v); }
    o
}
fn caso_tutto(ora: &Value) -> Value {
    let tipo = num(ora, "tipo");
    let l: Vec<f64> = (0..GEN.len()).filter(|v| tipo == 0.0 || (tipo == 2.0) == (gene(*v, "mot") > 0.0)).map(|v| v as f64).collect();
    let mut o = caso(ora, un(&l) as usize);
    let p = palettes();
    o.insert("col".into(), json!(if q(0.5) { p[(rnd() * p.len() as f64) as usize].1.clone() } else { pal_random() }));
    fine(o)
}
/// la stessa variante, senza toccare i colori
fn caso_variante(ora: &Value) -> Value { fine(caso(ora, num(ora, "vari") as usize)) }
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
        ("Bosco", p(["#12e07a", "#9be04a", "#1aa8c8", "#c8ffb0", "#000000"])),
        ("Magenta", p(["#ff0a96", "#7a1cff", "#ff2a50", "#ff8ad8", "#000000"])),
        ("Abisso", p(["#00c8e8", "#10e0a0", "#5a6cff", "#b0fff0", "#000000"])),
        ("Ocra", p(["#d8b400", "#8ab800", "#ff6a00", "#ffe880", "#000000"])),
        ("Brace", p(["#ff5a00", "#c81428", "#ffb000", "#ffd890", "#000000"])),
        ("Misto", p(["#20e070", "#ff0a96", "#6a20ff", "#c0ffa0", "#000000"])),
        ("Verde e viola", p(["#28d060", "#7a1090", "#90b050", "#b0ffa0", "#000000"])),
        ("Ghiaccio e rosa", p(["#10d0a0", "#d03a70", "#3aa0d0", "#ff90b8", "#000000"])),
        ("Giallo e fucsia", p(["#c8c800", "#ff10b0", "#e06000", "#ffff80", "#000000"])),
        ("R", p(["#ff0000", "#900000", "#ff3018", "#ff5030", "#000000"])),
        ("G", p(["#00ff00", "#009000", "#60ff20", "#90ff60", "#000000"])),
        ("B", p(["#1030ff", "#0008a0", "#2080ff", "#50a0ff", "#000000"])),
        ("RGB", p(["#ff0000", "#00ff00", "#0020ff", "#ffd000", "#000000"])),
        ("CMY", p(["#00ffff", "#ff00ff", "#ffff00", "#ff0080", "#000000"])),
        ("Rosso e blu", p(["#ff0020", "#1000e0", "#ff4000", "#ff7060", "#000000"])),
        ("Arancio e viola", p(["#ff5000", "#5a00c0", "#ffa000", "#ffc060", "#04000a"])),
        ("Acido", p(["#c8ff00", "#1400c0", "#ff00a0", "#f0ff70", "#000000"])),
        ("Tramonto", p(["#ff1478", "#3000c0", "#ff8200", "#ffb060", "#000000"])),
        ("Petrolio", p(["#00dc8c", "#0a4c86", "#ffaa00", "#70ffd0", "#000204"])),
        ("Veleno blu", p(["#00aaff", "#1000d0", "#00ffc8", "#80f0ff", "#000000"])),
        ("Tossico", p(["#aaff00", "#6a00ac", "#00c050", "#e0ff60", "#000000"])),
        ("Avorio su nero", p(["#b0a890", "#705840", "#807868", "#d8ccb0", "#000000"])),
    ]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Veli", json!({"vari":0})),
        ("Veli magenta", json!({"vari":0,"seme":12,"col":["#ff0a96","#7a1cff","#ff2a50","#ff8ad8","#000000"],"cols":0.9})),
        ("Verde e magenta", json!({"vari":0,"seme":31,"col":["#20e070","#ff0a96","#6a20ff","#c0ffa0","#000000"],"cols":0.8,"colv":0.5})),
        ("Abisso", json!({"amp":0.28,"curs":1.55,"rug":0.58,"cur":0.3,"pie":0.88,"att":0.5,"sd0":18,"vari":1,"seme":7,"col":["#00c8e8","#10e0a0","#5a6cff","#b0fff0","#000000"]})),
        ("Fulmini", json!({"amp":0.27,"curs":1,"rug":0.5,"gra":1,"cur":0.35,"pie":0.6,"att":0.35,"sd0":8,"curv":0.6,"vari":2,"seme":3,"col":["#10d890","#90e030","#ff3070","#c8ffb0","#000000"]})),
        ("Ocra", json!({"vari":0,"seme":44,"col":["#d8b400","#8ab800","#ff6a00","#ffe880","#000000"],"cols":1.4})),
        ("Seta", json!({"amp":0.6,"curs":0.8,"rug":0.3,"gra":0.8,"cur":0.7,"pie":1,"att":0.1,"varz":0.1,"curv":0.35,"vari":3,"seme":5,"inte":1.7,"col":["#ff2080","#5a30ff","#ff7a00","#ffb0c8","#000000"]})),
        ("Tele di ragno", json!({"amp":0.16,"curs":3,"rug":0.55,"gra":1.1,"cur":0.1,"pie":0.6,"att":0.7,"sd0":24,"dec":0.93,"vari":4,"seme":2,"col":["#40a0c0","#20c090","#7050e0","#b0f0ff","#000000"]})),
        ("Nervature a colori lenti", json!({"amp":0.4,"curs":1,"rug":0.5,"gra":1,"cur":0.35,"pie":0.7,"att":0.35,"sd0":8,"curv":0.6,"vari":2,"seme":18,"colv":1,"cols":0.7,"col":["#ffb000","#00c878","#7a20ff","#ffe0a0","#000000"]})),
        ("Velo in rilievo", json!({"vari":0,"seme":9,"riv":0.9,"corpo":1.2,"dimp":1,"col":["#ff5a00","#c81428","#ffb000","#ffd890","#000000"],"laz":-60,"lel":35})),
        ("Velo nello spazio", json!({"vari":0,"seme":21,"vol":0.8,"yaw":-28,"pit":-38,"dist":1.9,"fuoco":1.7,"sfoc":0.35,"vaga":0.25,"orb":2,"col":["#00c8e8","#10e0a0","#5a6cff","#b0fff0","#000000"]})),
        ("Dentro il velo", json!({"amp":0.28,"curs":1.55,"rug":0.58,"cur":0.3,"pie":0.88,"att":0.5,"sd0":18,"vari":1,"seme":27,"dist":0.75,"fuoco":0.75,"esp":0.8,"vaga":0.25,"sfoc":0.4,"vol":0.3,"col":["#ff0a96","#7a1cff","#ff2a50","#ff8ad8","#000000"]})),
        ("Radici", json!({"mot":1,"nas":3,"spo":5,"ric":0.08,"bor":1,"amp":0.12,"curs":1.6,"sd0":24,"sd1":0,"sa0":26,"ra0":13,"md0":2.6,"dec":0.945,"dif":0.4,"tre":0.25,"varz":0.4,"folla":3,"vari":5,"seme":4,"col":["#d8b060","#a06a30","#7a9a40","#ffe8b0","#000000"]})),
        ("Physarum polycephalum", json!({"mot":1,"nas":1,"spo":5,"ric":0.1,"bor":1,"amp":0.06,"curs":1.6,"sd0":34,"sd1":0,"sa0":34,"ra0":20,"md0":2.8,"dec":0.95,"dif":0.65,"tre":0.3,"varz":0.6,"folla":3,"vari":5,"seme":4,"vars":1.2,"corpo":1.1,"riv":0.4,"veli":0.72,"puls":0.6,"cols":0.9,"col":["#ffd800","#ffb400","#d4dc10","#fff080","#000000"]})),
        ("Ife", json!({"mot":1,"nas":1,"spo":5,"ric":0.4,"bor":1,"amp":0.16,"curs":3,"sd0":7,"sd1":0,"sa0":28,"ra0":8,"md0":3,"dec":0.97,"dif":0.1,"tre":0.5,"varz":0.4,"folla":3,"vari":5,"seme":4,"vars":4,"corpo":0.35,"dimp":0.8,"nod":0.4,"col":["#b8c0a8","#8a9a88","#a09070","#d8dcc8","#000000"]})),
        ("Rete", json!({"mot":1,"amp":0.05,"sd0":26,"sd1":10,"sa0":45,"ra0":45,"md0":1.2,"dec":0.92,"bor":0,"vari":6,"seme":6,"col":["#12e07a","#9be04a","#1aa8c8","#c8ffb0","#000000"]})),
        ("Cordoni", json!({"mot":1,"amp":0.1,"sd0":60,"sd1":60,"sa0":22,"ra0":12,"md0":2,"dec":0.94,"dif":0.8,"bor":0,"vari":7,"seme":8,"riv":0.7,"corpo":1,"col":["#ff3a50","#a0104a","#ff9a30","#ffb090","#000000"]})),
        ("Spore", json!({"mot":1,"nas":3,"spo":14,"ric":1.2,"bor":1,"amp":0.4,"curs":2,"sd0":16,"sd1":0,"sa0":40,"ra0":18,"md0":2.2,"dec":0.9,"tre":0.5,"varz":0.5,"folla":2,"vari":8,"seme":10,"col":["#00d0ff","#50ffb0","#4040ff","#b0ffff","#000000"],"scin":0.15})),
        ("Colonie in guerra", json!({"mot":1,"spec":2,"ost":1.2,"amp":0.05,"sd0":30,"sd1":20,"sa0":45,"ra0":35,"md0":1.3,"dec":0.93,"bor":0,"vari":9,"seme":3,"colm":3,"col":["#ff1060","#00d890","#4a30ff","#ffd0a0","#000000"]})),
        ("Labirinto", json!({"mot":1,"amp":0,"sd0":18,"sd1":0,"sa0":90,"ra0":60,"md0":0.8,"dec":0.9,"dif":0.8,"bor":0,"varz":0.15,"vari":10,"seme":3,"col":["#ff6a00","#ff0a60","#ffc000","#ffe0a0","#000000"]})),
        ("Corallo", json!({"mot":1,"nas":1,"ric":0.08,"bor":1,"amp":0.12,"curs":3,"sd0":15,"sd1":0,"sa0":48,"sa1":0,"ra0":32,"ra1":0,"md0":2.2,"dec":0.94,"dif":0.5,"tre":0.2,"varz":0.5,"vars":2.5,"folla":3,"vari":11,"seme":3,"riv":0.6,"corpo":1,"col":["#ff4a50","#ff9a70","#b02090","#ffd0b0","#000000"]})),
        ("Scritta", json!({"mot":1,"amp":0.05,"sd0":26,"sd1":10,"sa0":45,"ra0":45,"md0":1.2,"dec":0.92,"bor":0,"vari":6,"seme":3,"nut":5,"nutf":1,"col":["#d8b400","#8ab800","#ff6a00","#ffe880","#000000"]})),
        ("Mandala", json!({"vari":0,"seme":15,"copie":5,"dist":1.9,"pie":0.85,"col":["#ff10a0","#30b0ff","#8a20ff","#ffb0e0","#000000"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 23, (p.palettes)().len()), (true, 22));
        // ogni valore dei preset sta nella tabella e nei suoi limiti
        for (n, v) in builtin() {
            for (k, x) in v.as_object().unwrap() {
                if k.starts_with("col") { continue; }
                let f = MICELIO.iter().find(|f| f.0 == k).unwrap_or_else(|| panic!("{n}: {k}"));
                assert!((f.2..=f.3).contains(&x.as_f64().unwrap()), "{n}: {k} {x}");
            }
        }
        assert_eq!(pal_random().len(), 5);
        for i in 0..600 {
            let v = i % 12;
            let a = caso_variante(&json!({ "vari": v, "nut": 5 }));
            assert!(a["vari"] == json!(v as f64) && a.get("col").is_none() && a.get("nut").is_none() && a.get("speed").is_none() && a.get("rinasci").is_none(), "{a}");
            let b = caso_tutto(&json!({ "tipo": 2 }));
            assert!(b["mot"] == json!(1.0) && b["col"].as_array().unwrap().len() == 5 && b["mos"] == json!(0.0));
            assert_eq!(caso_tutto(&json!({ "tipo": 1 }))["mot"], json!(0.0));
        }
        assert_eq!((&variante(5)["rinasci"], &variante(5)["folla"], variante(0).get("rinasci")), (&json!(true), &json!(3.0), None));
        let k = |key: &str| MICELIO.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("vari"), 5.0), p.text(k("nut"), 5.0), p.text(k("dkick"), 6.0)), ("Radici".into(), "Scritta".into(), "Onda d’urto".into()));
    }
}
