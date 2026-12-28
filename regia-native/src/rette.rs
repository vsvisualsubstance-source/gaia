//! Tessuto Rette (28/12/2026): il generatore "rette" del motore (video-engine/src/rette.rs, la pagina "Tessuto
//! Rette" della Regia web v56). Tabella, preset e casuali della pagina; il resto e' in pagina.rs, le palette
//! sono quelle di Linee.
//!
//! Le spunte Blur e Mosh della pagina sono "Blur · Acceso" e "Mosh · Acceso", come in Linee.

use crate::linee::{pal_random, palettes, q, ri, se, taglio, un};
use crate::pagina::{r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const RETTE: [Par; 105] = [
    ("forma", "Generatore", 0.0, 6.0, 0.0, "forma"),
    ("morf", "Durata del passaggio", 0.0, 10.0, 1.0, "s"),
    ("gdim", "Dimensione", 0.1, 4.0, 1.0, ""),
    ("gpro", "Proporzione base / altezza", 0.1, 8.0, 1.0, ""),
    ("gspa", "Spazio occupato", 0.2, 3.0, 1.0, ""),
    ("copie", "Copie a raggiera", 1.0, 8.0, 1.0, "n"),
    ("pn", "Numero di punti", 3.0, 120.0, 52.0, "n"),
    ("coll", "Distanza dei collegamenti", 0.1, 4.0, 1.05, ""),
    ("dens", "Quota dei collegamenti", 0.0, 1.0, 1.0, ""),
    ("sfum", "Sfuma con la distanza", 0.0, 1.0, 1.0, ""),
    ("vol", "Profondità del volume", 0.0, 2.0, 0.3, ""),
    ("nodi", "Grandezza dei punti", 0.0, 80.0, 34.0, ""),
    ("pvar", "Punti diversi", 0.0, 1.0, 0.7, ""),
    ("ext", "Prolungamenti", 0.0, 6.0, 0.0, ""),
    ("exts", "Spessore dei prolungamenti", 0.05, 1.0, 0.3, ""),
    ("trv", "Traversine", 0.0, 1.5, 0.0, ""),
    ("gq", "Numero di moduli", 1.0, 125.0, 30.0, "n"),
    ("seme", "Variante della composizione", 0.0, 99.0, 0.0, "n"),
    ("ann", "Annidati", 1.0, 24.0, 1.0, "n"),
    ("annp", "Scala tra annidati", 0.2, 0.98, 0.8, ""),
    ("annr", "Rotazione tra annidati", -45.0, 45.0, 0.0, "°"),
    ("annz", "Distacco tra annidati", -1.0, 1.0, 0.0, ""),
    ("con", "Spigoli di collegamento", 0.0, 1.0, 1.0, "sino"),
    ("gprz", "Profondità dei cubi", 0.05, 4.0, 1.0, ""),
    ("gx", "Colonne della griglia", 1.0, 40.0, 8.0, "n"),
    ("gy", "Righe della griglia", 1.0, 40.0, 6.0, "n"),
    ("gcel", "Celle diverse", 0.0, 1.0, 0.0, ""),
    ("gvol", "Modulo della griglia", 0.0, 1.0, 0.0, "gvol"),
    ("gvar", "Dimensioni diverse", 0.0, 1.0, 0.5, ""),
    ("gor", "Orientamento", 0.0, 3.0, 0.0, "gor"),
    ("gdis", "Disposizione", 0.0, 1.0, 0.0, "gdis"),
    ("grot", "Rotazione propria", 0.0, 90.0, 0.0, "°/s"),
    ("gbor", "Contorno marcato", 0.0, 4.0, 0.6, ""),
    ("vert", "Punti sui vertici", 0.0, 30.0, 0.0, ""),
    ("n", "Rettangoli del tunnel", 4.0, 400.0, 60.0, "n"),
    ("passo", "Distanza tra i rettangoli", 0.01, 1.0, 0.2, "3"),
    ("tunr", "Rotazione del tunnel", -20.0, 20.0, 0.0, "°"),
    ("tunc", "Curva del tunnel", 0.0, 2.0, 0.3, ""),
    ("rf", "Rette per fascio", 2.0, 200.0, 60.0, "n"),
    ("fap", "Apertura dei fasci", 0.05, 2.0, 1.0, ""),
    ("spess", "Spessore", 0.3, 20.0, 1.8, ""),
    ("prosp", "Spessore in prospettiva", 0.0, 1.0, 0.3, ""),
    ("nasc", "Parti nascoste", 0.0, 2.0, 0.0, "nasc"),
    ("trat", "Quota tratteggiata", 0.0, 1.0, 0.0, ""),
    ("tratl", "Lunghezza del tratto", 0.01, 0.5, 0.05, "3"),
    ("imp", "Impulsi di luce", 0.0, 1.0, 0.0, ""),
    ("gvc", "Varietà di colore", 0.0, 1.0, 0.0, ""),
    ("luc", "Luce · Luce radente", 0.0, 1.0, 0.0, ""),
    ("laz", "Luce · Direzione (180 = controluce)", -180.0, 180.0, 40.0, "°"),
    ("lel", "Luce · Altezza della luce", -20.0, 89.0, 35.0, "°"),
    ("lor", "Luce · Luce che gira", -60.0, 60.0, 0.0, "°/s"),
    ("sci", "Luce · Scintille", 0.0, 4.0, 0.0, ""),
    ("niti", "Luce · Nitidezza delle scintille", 0.0, 1.0, 0.5, ""),
    ("lu2", "Luce · Seconda luce", 0.0, 3.0, 0.0, ""),
    ("az2", "Luce · Direzione seconda luce", -180.0, 180.0, -120.0, "°"),
    ("evo", "Velocità delle forme", 0.0, 3.0, 0.5, ""),
    ("vel", "Linee al secondo (tunnel)", 0.0, 60.0, 6.0, ""),
    ("yaw", "Camera · Angolo orizzontale", -180.0, 180.0, 0.0, "°"),
    ("pit", "Camera · Angolo verticale", -89.0, 89.0, 0.0, "°"),
    ("rol", "Camera · Inclinazione", -180.0, 180.0, 0.0, "°"),
    ("dist", "Camera · Distanza", 0.2, 12.0, 2.6, ""),
    ("fov", "Camera · Apertura", 15.0, 120.0, 50.0, "°"),
    ("mira", "Camera · Mira in profondità", 0.0, 1.0, 0.0, ""),
    ("orb", "Camera · Orbita automatica", -60.0, 60.0, 0.0, "°/s"),
    ("gir", "Camera · Rollio automatico", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Camera · Camera che vaga", 0.0, 1.0, 0.1, ""),
    ("fuoco", "Camera · Distanza di fuoco", 0.2, 12.0, 2.6, ""),
    ("sfoc", "Camera · Sfocatura di profondità", 0.0, 2.0, 0.05, ""),
    ("sep", "Separazione RGB", 0.0, 60.0, 0.0, "px"),
    ("sepa", "Angolo della separazione", -180.0, 180.0, 0.0, "°"),
    ("sepv", "Irregolarità", 0.0, 2.0, 0.7, ""),
    ("onm", "Mosh · Acceso", 0.0, 1.0, 0.0, "sino"),
    ("mos", "Mosh", 0.0, 1.0, 0.0, ""),
    ("mosb", "Dimensione dei blocchi", 4.0, 96.0, 16.0, "px"),
    ("onb", "Blur · Acceso", 0.0, 1.0, 0.0, "sino"),
    ("blut", "Blur · Tipo di blur", 0.0, 2.0, 0.0, "blut"),
    ("blu", "Blur · Quantità", 0.0, 60.0, 0.0, "px"),
    ("blua", "Blur · Angolo (direzionale)", -180.0, 180.0, 0.0, "°"),
    ("sfu", "Blur · Sbavatura RGB", 0.0, 1.0, 1.0, ""),
    ("scia", "Scia", 0.0, 0.99, 0.0, ""),
    ("sciaz", "Zoom della scia", 0.94, 1.06, 0.985, "3"),
    ("sciar", "Rotazione della scia", -3.0, 3.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.2, ""),
    ("nucleo", "Nucleo chiaro", 0.0, 1.0, 0.15, ""),
    ("inte", "Intensità", 0.1, 3.0, 1.0, ""),
    ("neb", "Nebbia", 0.0, 2.0, 0.1, ""),
    ("inv", "Colore · Inversione", 0.0, 3.0, 0.0, "inv"),
    ("invq", "Colore · Quantità inversione", 0.0, 1.0, 1.0, ""),
    ("sat", "Colore · Saturazione", 0.0, 2.0, 1.0, ""),
    ("contr", "Colore · Contrasto", 0.5, 2.0, 1.0, ""),
    ("lum", "Colore · Luminosità", 0.2, 1.5, 1.0, ""),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza", 0.0, 10.0, 0.6, "s"),
    ("speed", "Velocità generale", 0.0, 3.0, 0.9, ""),
    ("dbass", "Audio bassi · Agisce su", 0.0, 29.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 29.0, 4.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 29.0, 14.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 29.0, 5.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 30] = ["Nessuno", "Dimensione", "Proporzione", "Colore", "Spettro: una banda per modulo", "Grandezza dei punti", "Distanza dei collegamenti", "Prolungamenti", "Rotazione degli annidati", "Rotazione dei moduli", "Velocità", "Onda d’urto", "Spessore", "Intensità", "Impulsi di luce", "Zoom camera", "Rotazione camera", "Scossa camera", "Bagliore", "Scia", "Rotazione tinta", "Inversione colore", "Mix palette A / B", "Separazione RGB", "Mosh", "Blur", "Direzione della luce", "Luce radente", "Scintille", "Seconda luce"];
pub const FORME: [&str; 7] = ["Rete di punti", "Struttura laser", "Rettangoli", "Griglie", "Cubi", "Tunnel", "Fasci di rette"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "forma" => &FORME,
        "gvol" => &["Pannelli", "Scatole chiuse"],
        "gor" => &["Misto", "Frontale", "Frontale e laterale", "Orizzontale"],
        "gdis" => &["Sparsa", "Reticolo ordinato"],
        "nasc" => &["Visibili", "Tratteggiate", "Cancellate"],
        "blut" => &["Uniforme", "Direzionale", "Zoom"],
        "inv" => &["Nessuna", "Negativo", "Tinta complementare", "Solo luce"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "rette",
    title: "Tessuto Rette",
    note: "Le rette le disegna il motore. L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale e qualità.",
    par: &RETTE,
    scelte,
    cols: &["Vicino", "Lontano", "Accento", "2° accento", "Fondo"],
    col_a: &["#f2f2f4", "#8c8c96", "#ffffff", "#b01420", "#000000"],
    col_b: &["#46f0e2", "#14807e", "#a8fff4", "#c00c18", "#000000"],
    testi: &[],
    fissi: &["speed", "onb", "onm"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Riparti", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(caso_tutto)),
        ("Casuale stessa forma", Act::Caso(caso_forma)),
        ("Forma successiva", Act::Metti(|o| json!({ "forma": (forma(o) + 1) % FORME.len() }))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Taglio di camera", Act::Metti(|_| taglio())),
        ("Camera davanti", Act::Metti(|_| json!({ "yaw": 0.0, "pit": 0.0, "rol": 0.0, "dist": 2.6, "fuoco": 2.6, "dritta": true }))),
        ("Onda d'urto", Act::Cmd("onda")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "rette-preset.json",
    format: "Gaia-Rette-1",
};

fn forma(o: &Value) -> usize {
    (o["forma"].as_f64().unwrap_or(0.0).max(0.0) as usize).min(FORME.len() - 1)
}

/// i valori di un preset da cambiare a caso
struct Mano(HashMap<&'static str, f64>);
impl Mano {
    /// parte da un preset a caso di quella forma. Restano come sono inversione, passaggio, palette, velocita'
    /// generale, spunte, audio e qualita'
    fn new(f: usize) -> Self {
        let fab: Vec<_> = builtin().into_iter().filter(|p| forma(&p.1) == f).collect();
        let base = &fab[((rnd() * fab.len() as f64) as usize).min(fab.len() - 1)].1;
        Self(RETTE.iter().filter(|f| !["inv", "invq", "morf", "mix", "dis2", "speed", "onb", "onm", "res"].contains(&f.0) && !f.1.starts_with("Audio"))
            .map(|f| (f.0, base[f.0].as_f64().unwrap_or(f.4))).collect())
    }
    fn g(&self, k: &str) -> f64 { self.0[k] }
    fn set(&mut self, k: &'static str, v: f64) { self.0.insert(k, v); }
    fn metti(&mut self, v: &[(&'static str, f64)]) { for (k, x) in v { self.set(k, *x); } }
    fn exp(&mut self, j: f64, ks: &[&'static str]) {
        for k in ks {
            let f = RETTE.iter().find(|f| f.0 == *k).unwrap();
            self.set(k, (self.g(k) * r(-j, j).exp()).clamp(f.2, f.3));
        }
    }
    fn fine(self) -> Value {
        Value::Object(RETTE.iter().filter_map(|f| {
            let x = self.0.get(f.0)?.clamp(f.2, f.3);
            Some((f.0.to_string(), json!(if matches!(f.5, "n") { x.round() } else { (x * 1000.0).round() / 1000.0 })))
        }).collect::<Map<_, _>>())
    }
}

/// "Casuale" della pagina: una forma qualsiasi, con una palette nuova
fn caso_tutto(ora: &Value) -> Value {
    let mut v = caso(ora, (rnd() * 7.0) as usize % 7);
    v["col"] = json!(pal_random());
    v
}
/// "Casuale della stessa fantasia"
fn caso_forma(ora: &Value) -> Value { caso(ora, forma(ora)) }

fn caso(ora: &Value, f: usize) -> Value {
    let mut o = Mano::new(f);
    let si = |b: bool| if b { 1.0 } else { 0.0 };
    o.exp(0.5, &["evo", "spess"]);
    o.exp(0.2, &["dist"]);
    o.metti(&[("yaw", ri(-40.0, 40.0)), ("pit", ri(-15.0, 35.0)), ("vaga", r(0.05, 0.5)), ("sfoc", se(0.3, 0.1, 0.4)), ("imp", se(0.3, 0.2, 0.8)), ("trat", se(0.2, 0.1, 0.5)),
              ("gvc", se(0.5, 0.2, 0.9)), ("bag", r(0.1, 0.6))]);
    match f {
        0 => {
            let pn = ri(18.0, 110.0);
            let vol = if q(0.5) { r(0.1, 0.4) } else { r(0.6, 1.8) };
            o.metti(&[("pn", pn), ("coll", r(0.6, 1.5) * (52.0 / pn).sqrt().powf(0.6)), ("vol", vol), ("nodi", if q(0.2) { 0.0 } else { r(5.0, 40.0) }), ("pvar", r(0.0, 0.9)),
                      ("dens", if q(0.3) { r(0.3, 0.8) } else { 1.0 }), ("spess", r(1.4, 3.0)), ("ext", 0.0)]);
            if vol < 0.5 { o.metti(&[("yaw", ri(-12.0, 12.0)), ("pit", ri(-8.0, 8.0)), ("dist", 2.6)]); }
        }
        1 => {
            let pn = ri(8.0, 24.0);
            o.metti(&[("pn", pn), ("coll", r(1.3, 2.4)), ("dens", r(0.35, 0.8) * (14.0 / pn + 0.2).min(1.0)), ("vol", r(0.2, 1.4)), ("ext", r(0.4, 4.0)), ("trv", se(0.75, 0.2, 1.0)),
                      ("spess", r(2.0, 11.0)), ("exts", r(0.12, 0.45)), ("sfum", se(0.3, 0.0, 0.6)), ("nodi", se(0.2, 8.0, 22.0)), ("dist", r(1.7, 3.0))]);
        }
        2..=4 => moduli(&mut o, f),
        5 => {
            let passo = r(0.1, 0.5);
            o.metti(&[("n", ri(25.0, 120.0)), ("passo", passo), ("gdim", r(1.2, 2.2)), ("gpro", if q(0.4) { 1.0 } else { r(0.6, 2.2) }), ("tunr", se(0.7, -8.0, 8.0)), ("tunc", se(0.6, 0.1, 0.9)),
                      ("vel", r(1.0, 2.2) / passo * if q(0.3) { 0.3 } else { 1.0 }), ("con", si(q(0.65))), ("dist", r(0.2, 0.9)), ("yaw", ri(-8.0, 8.0)), ("pit", ri(-8.0, 8.0)), ("vaga", 0.05),
                      ("fov", ri(60.0, 100.0)), ("spess", r(1.8, 4.5)), ("neb", r(0.06, 0.2))]);
        }
        _ => {
            let gq = ri(1.0, 9.0);
            let rf = ri(15.0, 130.0).min(320.0 / gq).round();
            o.metti(&[("gq", gq), ("rf", rf), ("vol", r(0.4, 1.6)), ("fap", r(0.4, 1.3)), ("ext", se(0.4, 1.0, 6.0)), ("spess", r(0.7, 2.0)), ("orb", r(-10.0, 10.0)), ("nasc", if q(0.25) { 2.0 } else { 0.0 }),
                      ("gvc", r(0.3, 1.0)), ("inte", (14.0 / (gq * rf).sqrt()).min(1.0))]);
            if gq * rf > 150.0 { o.set("bag", o.g("bag") * 0.3); }
        }
    }
    let luc = o.g("luc") > 0.0;
    let on = |k: &str| ora[k].as_f64() == Some(1.0);
    o.metti(&[("seme", ri(0.0, 99.0)), ("copie", if q(0.12) { ri(2.0, 4.0) } else { 1.0 }), ("laz", ri(-95.0, 95.0)), ("lel", ri(8.0, 45.0)), ("sci", if luc { se(0.5, 0.4, 1.6) } else { 0.0 }), ("niti", r(0.2, 0.8)),
              ("lu2", if luc { se(0.3, 0.5, 1.6) } else { 0.0 }), ("az2", ri(-180.0, 180.0)), ("scia", se(0.12, 0.5, 0.88)), ("sep", se(0.4, 2.0, 14.0)), ("sepv", r(0.2, 1.4)), ("sepa", ri(-180.0, 180.0)),
              ("mos", if on("onm") { r(0.2, 0.75) } else { 0.0 }), ("mosb", ri(8.0, 48.0)), ("blu", if on("onb") { r(2.0, 14.0) } else { 0.0 }), ("blut", if q(0.6) { 0.0 } else { ri(1.0, 2.0) }), ("blua", ri(-90.0, 90.0)),
              ("forma", f as f64), ("fuoco", if f == 5 { 1.6 } else if f == 3 && o.g("gvol") > 0.0 { (o.g("dist") * 1.5).min(12.0) } else { o.g("dist") })]);
    o.fine()
}

/// rettangoli (2), griglie (3) e cubi (4)
fn moduli(o: &mut Mano, f: usize) {
    let si = |b: bool| if b { 1.0 } else { 0.0 };
    o.exp(0.4, &["gdim", "gpro", "gq"]);
    let luc = se(0.4, 0.4, 1.0);
    o.metti(&[("spess", o.g("spess").max(1.6)), ("gor", ri(0.0, 2.0)), ("gvar", r(0.0, 0.9)), ("gbor", r(0.0, 1.5)), ("grot", se(0.5, 5.0, 40.0)), ("orb", r(-12.0, 12.0)), ("nasc", un(&[0.0, 0.0, 1.0, 2.0])), ("luc", luc)]);
    if luc > 0.0 { o.set("inte", 1.4); }
    match f {
        2 => {
            let ann = if q(0.6) { ri(2.0, 24.0) } else { 1.0 };
            o.metti(&[("ann", ann), ("annr", se(0.7, -12.0, 12.0)), ("annz", se(0.4, -0.25, 0.25))]);
            if q(0.35) {
                o.metti(&[("gq", 1.0), ("gor", 1.0), ("gdim", r(1.6, 2.6)), ("ann", ann.max(12.0)), ("annp", r(0.84, 0.94)), ("gvar", 0.0), ("gpro", r(0.6, 2.0)), ("yaw", ri(-20.0, 20.0))]);
            } else {
                o.metti(&[("gq", ri(10.0, 50.0)), ("gdim", r(0.4, 1.0)), ("ann", ann.min(5.0)), ("annp", r(0.55, 0.85))]);
            }
            if o.g("ann") > 1.0 { o.set("nasc", 0.0); }
        }
        3 => {
            let (gx, gy, vol) = (ri(1.0, 16.0), ri(1.0, 16.0), q(0.35));
            o.metti(&[("gx", gx), ("gy", gy), ("gcel", se(0.5, 0.0, 0.9)), ("gvol", si(vol)), ("gq", ri(8.0, 34.0).min((420.0 / (gx + gy) / if vol { 3.0 } else { 1.0 }).round()))]);
        }
        _ => {
            let ann = if q(0.5) { ri(2.0, 7.0) } else { 1.0 };
            o.metti(&[("ann", ann), ("annp", r(0.5, 0.88)), ("annr", se(0.6, -14.0, 14.0)), ("con", si(q(0.75))), ("gprz", if q(0.6) { 1.0 } else { r(0.3, 2.5) }), ("gpro", if q(0.6) { 1.0 } else { r(0.4, 2.5) })]);
            if q(0.3) {
                o.metti(&[("gq", 1.0), ("ann", ann.max(4.0)), ("gdim", r(1.2, 1.9)), ("dist", r(3.0, 4.0)), ("grot", r(8.0, 30.0))]);
            } else {
                o.metti(&[("gq", ri(8.0, 60.0)), ("gdim", r(0.35, 0.8))]);
            }
            if o.g("ann") > 1.0 { o.set("nasc", 0.0); }
            if o.g("nasc") > 0.0 { o.set("gvar", o.g("gvar") * 0.5); }
        }
    }
    let vol = o.g("gvol") > 0.0;
    o.metti(&[("vert", se(0.25, 2.0, 9.0)), ("gdis", 0.0)]);
    // reticolo ordinato
    if o.g("gq") > 1.0 && q(if f == 4 || vol { 0.6 } else { 0.35 }) {
        let (gq, gspa) = (un(&[8.0, 27.0, 27.0, 64.0]), r(0.7, 1.0));
        o.metti(&[("gdis", 1.0), ("gq", gq), ("gspa", gspa), ("gdim", gspa * r(0.55, 1.0)), ("gvar", o.g("gvar") * 0.4), ("dist", (gq.cbrt() * gspa * r(1.5, 2.1)).min(10.0))]);
        if f != 4 && !vol { o.set("gor", un(&[1.0, 1.0, 2.0])); }
    }
    // scatole colorate: misure e trame tutte diverse, facce dietro cancellate
    if f == 3 && q(0.45) {
        o.metti(&[("gvol", 1.0), ("gdis", 0.0), ("gor", 0.0), ("gq", ri(8.0, 24.0)), ("gx", ri(3.0, 9.0)), ("gy", ri(3.0, 9.0)), ("gdim", r(0.55, 0.85)), ("gpro", r(0.8, 1.5)), ("gprz", r(0.7, 1.4)), ("gvar", r(0.7, 1.0)),
                  ("gcel", r(0.6, 0.95)), ("gspa", r(0.42, 0.62)), ("gbor", r(0.9, 1.8)), ("gvc", r(0.55, 0.85)), ("nasc", 2.0), ("trat", 0.0), ("vert", 0.0), ("spess", r(1.8, 2.8)), ("dist", r(4.9, 6.3)), ("fov", 44.0),
                  ("yaw", ri(-50.0, 50.0)), ("pit", ri(14.0, 38.0)), ("rol", ri(-10.0, 10.0)), ("grot", se(0.3, 4.0, 14.0)), ("orb", r(-9.0, 9.0)), ("sfoc", 0.0), ("neb", 0.03), ("inte", 1.15), ("luc", se(0.25, 0.3, 0.7))]);
    }
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Rete di punti", json!({})),
        ("Struttura laser", json!({"forma":1,"pn":13,"coll":1.9,"dens":0.62,"sfum":0,"vol":0.5,"nodi":0,"ext":1.6,"trv":0.55,"spess":7,"exts":0.28,"evo":0.7,"bag":0.55,"dist":2.1,"vaga":0.25,"prosp":0.15,"col":["#00ff00","#3f9a62","#8affb4","#00ff70","#000000"]})),
        ("Rettangoli annidati", json!({"forma":2,"gq":1,"ann":22,"annp":0.88,"annr":4,"gdim":2.2,"gpro":1.6,"gor":1,"gvar":0,"spess":2,"gbor":0,"evo":0.4,"dist":2.7,"bag":0.3,"vaga":0.35,"annz":0.05,"col":["#ff2a3c","#1030ff","#ffffff","#46f0e2","#000000"]})),
        ("Rettangoli sparsi", json!({"forma":2,"gq":46,"ann":3,"annp":0.7,"gvar":0.8,"gdim":0.75,"gpro":1.2,"gor":2,"spess":1.8,"orb":7,"pit":12,"vaga":0.4,"dist":2.6,"gvc":0.3,"col":["#46f0e2","#2ab8b0","#ff2a3c","#a00c14","#000000"]})),
        ("Cubi", json!({"forma":4,"gq":27,"gdim":0.62,"gvar":0.35,"gdis":1,"gspa":0.85,"nasc":2,"spess":2.2,"dist":4.6,"fov":50,"yaw":32,"pit":22,"orb":7,"gvc":0.35,"luc":0.5,"laz":60,"inte":1.4,"neb":0.08,"col":["#46f0e2","#14807e","#ff2a3c","#ffaa00","#000000"]})),
        ("Scatole colorate", json!({"forma":3,"gvol":1,"gq":16,"gx":6,"gy":6,"gdim":0.72,"gpro":1.15,"gvar":0.9,"gcel":0.85,"gprz":1.1,"gspa":0.5,"gbor":1.3,"nasc":2,"evo":0.35,"dist":4.9,"fov":44,"yaw":28,"pit":30,"rol":-6,"orb":6,"vaga":0.25,"spess":2.3,"prosp":0.35,"sfoc":0,"bag":0.3,"neb":0.03,"inte":1.15,"seme":7,"fuoco":7.5,"gvc":0.72,"col":["#62ff48","#1c30ff","#ffc832","#a81eff","#000000"]})),
        ("Ipercubo", json!({"forma":4,"gq":1,"ann":6,"annp":0.72,"annr":9,"gdim":1.6,"gvar":0,"gor":1,"vert":9,"spess":2.4,"grot":14,"dist":3.4,"yaw":30,"pit":20,"bag":0.4,"col":["#00e0ff","#3a00d0","#ff0060","#ffffff","#000000"]})),
        ("Cubi alla deriva", json!({"forma":4,"gq":40,"ann":2,"annp":0.55,"gdim":0.55,"gvar":0.9,"grot":22,"spess":1.7,"dist":2.5,"orb":5,"pit":10,"gvc":0.5,"sfoc":0.2,"col":["#ff5a00","#5a0010","#ffc000","#ff2ca0","#040001"]})),
        ("Tunnel", json!({"forma":5,"n":60,"passo":0.24,"gdim":1.7,"gpro":1.7,"tunr":2,"vel":5,"dist":0.4,"fuoco":1.6,"fov":80,"spess":2.4,"neb":0.22,"bag":0.4,"vaga":0.05,"col":["#00e0ff","#3a00d0","#ff0060","#ffffff","#000006"]})),
        ("Fasci di rette", json!({"forma":6,"gq":4,"rf":70,"vol":1,"vert":3,"evo":0.4,"spess":1.1,"dist":2.8,"orb":5,"gvc":0.8,"col":["#ff0030","#4000ff","#ffb000","#00c8ff","#000000"]})),
        ("Piani a griglia", json!({"forma":3,"gq":34,"gvar":0.7,"gcel":0.6,"gpro":1.1,"evo":0.2,"dist":2.2,"fov":62,"orb":9,"gir":2.5,"pit":14,"vaga":0.6,"trat":0.3,"spess":1.3,"prosp":0.2,"sfoc":0,"bag":0.12,"nucleo":0.6,"neb":0.12,"col":["#46f0e2","#2ab8b0","#ff2a3c","#a00c14","#000000"]})),
        ("Disegno tecnico", json!({"forma":3,"gq":22,"gvar":0.5,"gcel":0.4,"gdim":1,"evo":0.2,"dist":3.4,"orb":6,"pit":20,"vaga":0.3,"nasc":1,"spess":1.5,"sfoc":0,"bag":0.05,"neb":0.1,"tratl":0.035,"col":["#46f0e2","#2ab8b0","#ff2a3c","#a00c14","#000000"]})),
        ("Griglie modulari", json!({"forma":3,"gq":27,"gx":6,"gy":6,"gdim":0.8,"gvar":0,"gor":1,"gdis":1,"gspa":0.75,"gvc":0.5,"evo":0,"dist":3.4,"fov":55,"yaw":28,"pit":16,"orb":5,"vaga":0.2,"spess":1.6,"bag":0.15,"neb":0.2,"col":["#46f0e2","#2ab8b0","#ff2a3c","#a00c14","#000000"]})),
        ("Scatole a griglia", json!({"forma":3,"gvol":1,"gq":27,"gx":4,"gy":4,"gdim":0.72,"gvar":0.35,"gdis":1,"gspa":0.85,"gbor":1,"nasc":2,"evo":0.15,"dist":4.6,"yaw":32,"pit":22,"orb":7,"vaga":0.2,"spess":1.7,"sfoc":0,"bag":0.15,"neb":0.2,"gvc":0.3,"col":["#ffaa00","#7a3000","#ff2a3c","#00aabe","#000000"]})),
        ("Rete profonda", json!({"pn":110,"coll":0.95,"vol":1.5,"nodi":18,"orb":10,"pit":10,"dist":2.7,"spess":2,"neb":0.08,"inte":1.4,"sfoc":0.25,"imp":0.4,"col":["#00c8ff","#10309a","#40ffd0","#3c50ff","#00020a"]})),
        ("Laser rosso", json!({"forma":1,"pn":20,"coll":1.5,"dens":0.5,"sfum":0.3,"vol":1.2,"nodi":0,"ext":3,"trv":0.35,"spess":3.5,"exts":0.3,"evo":0.45,"orb":8,"bag":0.7,"dist":2.6,"sep":5,"col":["#ff0018","#7a1030","#ff7050","#ff00a0","#000000"]})),
        ("Laser mosh", json!({"forma":1,"pn":12,"coll":2,"dens":0.6,"sfum":0,"vol":0.5,"nodi":0,"ext":2,"trv":0.5,"spess":6,"evo":1,"bag":0.4,"dist":2.1,"mos":0.5,"mosb":22,"sep":16,"sepv":1.5,"col":["#00ff00","#3f9a62","#8affb4","#00ff70","#000000"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 17, (p.palettes)().len()), (true, 22));
        let v = p.get("Ipercubo").unwrap();
        assert_eq!((v["forma"].as_f64(), v["ann"].as_f64(), v["col"][2].as_str()), (Some(4.0), Some(6.0), Some("#ff0060")));
        // ogni forma ha almeno un preset da cui parte il casuale
        for f in 0..7 { assert!(builtin().iter().any(|b| forma(&b.1) == f), "{f}"); }
        for i in 0..1400 {
            let fo = i % 7;
            let a = caso_forma(&json!({ "forma": fo, "onb": 0, "onm": 0 }));
            assert_eq!((forma(&a), a["mos"].as_f64(), a["blu"].as_f64()), (fo, Some(0.0), Some(0.0)));
            assert!(a.get("col").is_none() && a.get("inv").is_none() && a.get("speed").is_none());
            for k in ["pn", "gq", "gx", "gy", "ann", "n", "rf", "seme", "copie"] { assert_eq!(a[k].as_f64().unwrap().fract(), 0.0, "{k}"); }
            // annidati e facce nascoste non stanno insieme
            assert!(!(fo == 2 || fo == 4) || a["ann"].as_f64() == Some(1.0) || a["nasc"].as_f64() == Some(0.0));
            assert_eq!(caso_tutto(&json!({ "onb": 1, "onm": 1 }))["col"].as_array().unwrap().len(), 5);
        }
        let k = |key: &str| RETTE.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("forma"), 5.0), p.text(k("dkick"), 11.0), p.text(k("pn"), 52.0)), ("Tunnel".into(), "Onda d’urto".into(), "52".into()));
    }
}
