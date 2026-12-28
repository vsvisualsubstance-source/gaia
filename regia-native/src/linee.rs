//! Tessuto Linee (26/12/2026): il generatore "linee" del motore (video-engine/src/linee.rs, la pagina
//! "Tessuto Linee"). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.
//!
//! Le spunte Blur e Mosh della pagina sono "Blur · Acceso" e "Mosh · Acceso": si accendono da sole
//! quando un cursore o un preset le usa (lo fa il motore); spente, i casuali non mettono blur e mosh.

use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const LINEE: [Par; 103] = [
    ("forma", "Forma", 0.0, 6.0, 0.0, "forma"),
    ("formaB", "Forma B", 0.0, 6.0, 1.0, "formaB"),
    ("fus", "Fusione con B", 0.0, 1.0, 0.0, ""),
    ("morf", "Durata del passaggio", 0.0, 10.0, 1.5, "s"),
    ("amp", "Altezza delle onde", 0.0, 3.0, 1.0, ""),
    ("fr", "Frequenza", 0.1, 4.0, 1.0, ""),
    ("ruv", "Ruvidità", 0.0, 2.0, 0.35, ""),
    ("larg", "Larghezza", 0.2, 3.0, 1.0, ""),
    ("all", "Allungamento", 0.3, 3.0, 1.4, ""),
    ("tw", "Torsione", -2.0, 2.0, 0.0, ""),
    ("dis", "Disturbo", 0.0, 2.0, 0.0, ""),
    ("sca", "Linee che esplodono", 0.0, 0.5, 0.0, ""),
    ("copie", "Copie a raggiera", 1.0, 8.0, 1.0, "n"),
    ("pro", "Terreno · Profilo", 0.0, 7.0, 0.0, "pro"),
    ("tor", "Terreno · Deformazione", 0.0, 2.0, 0.0, ""),
    ("picc", "Terreno · Conche / picchi", -1.0, 1.0, 0.0, ""),
    ("gq", "Griglie · Numero di griglie", 1.0, 80.0, 36.0, "n"),
    ("gx", "Griglie · Colonne", 1.0, 40.0, 8.0, "n"),
    ("gy", "Griglie · Righe", 1.0, 40.0, 6.0, "n"),
    ("gdim", "Griglie · Dimensione", 0.1, 4.0, 1.0, ""),
    ("gpro", "Griglie · Proporzione base / altezza", 0.1, 8.0, 1.1, ""),
    ("gvar", "Griglie · Dimensioni diverse", 0.0, 1.0, 0.6, ""),
    ("gcel", "Griglie · Celle diverse", 0.0, 1.0, 0.5, ""),
    ("gbor", "Griglie · Contorno marcato", 0.0, 4.0, 0.6, ""),
    ("gvc", "Griglie · Varietà di colore", 0.0, 1.0, 0.0, ""),
    ("gvol", "Griglie · Modulo", 0.0, 1.0, 0.0, "gvol"),
    ("gprz", "Griglie · Profondità delle scatole", 0.05, 4.0, 1.0, ""),
    ("gor", "Griglie · Orientamento", 0.0, 3.0, 0.0, "gor"),
    ("gdis", "Griglie · Disposizione", 0.0, 1.0, 0.0, "gdis"),
    ("gspa", "Griglie · Spazio tra le griglie", 0.2, 3.0, 1.0, ""),
    ("grot", "Griglie · Rotazione propria", 0.0, 60.0, 0.0, "°/s"),
    ("n", "Numero di linee", 2.0, 1000.0, 110.0, "n"),
    ("punti", "Punti per linea", 4.0, 400.0, 240.0, "n"),
    ("passo", "Distanza tra le linee", 0.005, 0.4, 0.045, "3"),
    ("spess", "Spessore", 0.3, 14.0, 1.5, ""),
    ("prosp", "Spessore in prospettiva", 0.0, 1.0, 0.4, ""),
    ("cro", "Linee trasversali", 0.0, 80.0, 0.0, "n"),
    ("nasc", "Parti nascoste", 0.0, 2.0, 0.0, "nasc"),
    ("trat", "Quota tratteggiata", 0.0, 1.0, 0.0, ""),
    ("tratl", "Lunghezza del tratto", 0.01, 0.5, 0.05, "3"),
    ("imp", "Impulsi di luce", 0.0, 1.0, 0.0, ""),
    ("nodi", "Punti sui nodi", 0.0, 10.0, 0.0, ""),
    ("luc", "Luce radente", 0.0, 1.0, 0.0, ""),
    ("laz", "Direzione della luce (180 = controluce)", -180.0, 180.0, 40.0, "°"),
    ("lel", "Altezza della luce", -20.0, 89.0, 35.0, "°"),
    ("lor", "Luce che gira", -60.0, 60.0, 0.0, "°/s"),
    ("sci", "Scintille", 0.0, 4.0, 0.0, ""),
    ("niti", "Nitidezza delle scintille", 0.0, 1.0, 0.5, ""),
    ("lu2", "Seconda luce", 0.0, 3.0, 0.0, ""),
    ("az2", "Direzione seconda luce", -180.0, 180.0, -120.0, "°"),
    ("vel", "Linee al secondo", 0.0, 120.0, 24.0, ""),
    ("evo", "Evoluzione della forma", 0.0, 3.0, 0.8, ""),
    ("vivo", "Vita dopo la nascita", 0.0, 2.0, 0.1, ""),
    ("yaw", "Camera · Angolo orizzontale", -180.0, 180.0, 0.0, "°"),
    ("pit", "Camera · Angolo verticale", -89.0, 89.0, 0.0, "°"),
    ("rol", "Camera · Inclinazione", -180.0, 180.0, 0.0, "°"),
    ("dist", "Camera · Distanza", 0.2, 12.0, 2.6, ""),
    ("fov", "Camera · Apertura", 15.0, 120.0, 50.0, "°"),
    ("mira", "Camera · Mira in profondità", 0.0, 1.0, 0.0, ""),
    ("orb", "Camera · Orbita automatica", -60.0, 60.0, 0.0, "°/s"),
    ("gir", "Camera · Rollio automatico", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Camera che vaga", 0.0, 1.0, 0.15, ""),
    ("fuoco", "Camera · Distanza di fuoco", 0.2, 12.0, 2.6, ""),
    ("sfoc", "Camera · Sfocatura di profondità", 0.0, 2.0, 0.25, ""),
    ("sep", "Separazione RGB", 0.0, 60.0, 0.0, "px"),
    ("sepa", "Angolo della separazione", -180.0, 180.0, 0.0, "°"),
    ("sepv", "RGB · Irregolarità", 0.0, 2.0, 0.7, ""),
    ("onm", "Mosh · Acceso", 0.0, 1.0, 0.0, "sino"),
    ("mos", "Mosh", 0.0, 1.0, 0.0, ""),
    ("mosb", "Mosh · Dimensione dei blocchi", 4.0, 96.0, 16.0, "px"),
    ("onb", "Blur · Acceso", 0.0, 1.0, 0.0, "sino"),
    ("blut", "Blur · Tipo", 0.0, 2.0, 0.0, "blut"),
    ("blu", "Blur · Quantità", 0.0, 60.0, 0.0, "px"),
    ("blua", "Blur · Angolo (direzionale)", -180.0, 180.0, 0.0, "°"),
    ("sfu", "RGB · Sbavatura (col blur acceso)", 0.0, 1.0, 1.0, ""),
    ("scia", "Scia", 0.0, 0.99, 0.0, ""),
    ("sciaz", "Zoom della scia", 0.94, 1.06, 0.985, "3"),
    ("sciar", "Rotazione della scia", -3.0, 3.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.2, ""),
    ("nucleo", "Nucleo chiaro", 0.0, 1.0, 0.15, ""),
    ("inte", "Intensità", 0.1, 3.0, 1.0, ""),
    ("coda", "Dissolvenza della coda", 0.0, 5.0, 1.6, ""),
    ("neb", "Nebbia", 0.0, 2.0, 0.1, ""),
    ("cre", "Colore · Colore sulle creste", 0.0, 1.0, 0.5, ""),
    ("inv", "Colore · Inversione", 0.0, 3.0, 0.0, "inv"),
    ("invq", "Colore · Quantità inversione", 0.0, 1.0, 1.0, ""),
    ("sat", "Colore · Saturazione", 0.0, 2.0, 1.0, ""),
    ("contr", "Colore · Contrasto", 0.5, 2.0, 1.0, ""),
    ("lum", "Colore · Luminosità", 0.2, 1.5, 1.0, ""),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza tra palette", 0.0, 10.0, 0.6, "s"),
    ("speed", "Velocità generale", 0.0, 3.0, 0.9, ""),
    ("dbass", "Audio bassi · Agisce su", 0.0, 30.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 30.0, 19.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 30.0, 8.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 30.0, 9.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 31] = ["Nessuno", "Altezza delle onde", "Velocità", "Spessore", "Intensità", "Torsione", "Disturbo", "Linee che esplodono", "Impulsi di luce", "Zoom camera", "Rotazione camera", "Scossa camera", "Bagliore", "Scia", "Colore sulle creste", "Rotazione tinta", "Inversione colore", "Mix palette A / B", "Fusione con B", "Spettro nella linea", "Dimensione griglie", "Proporzione griglie", "Colore griglie", "Onda d’urto", "Separazione RGB", "Mosh", "Blur", "Direzione della luce", "Luce radente", "Scintille", "Seconda luce"];
pub const FORME: [&str; 7] = ["Nastro d’onda", "Anelli", "Terreno", "Piani a griglia", "Globo", "Nodo", "Fibre"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "forma" => &FORME,
        "formaB" => &["Nastro d’onda", "Anelli", "Terreno", "Nessuna", "Globo", "Nodo", "Fibre"],
        "pro" => &["Valle", "Colline", "Dune", "Creste affilate", "Crateri", "Pieghe", "Interferenze", "Terrazze"],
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
    key: "linee",
    title: "Tessuto Linee",
    note: "Le linee le disegna il motore. L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale e qualità.",
    par: &LINEE,
    scelte,
    cols: &["Testa", "Coda", "Creste", "Tratto", "Fondo"],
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
    file: "linee-preset.json",
    format: "Gaia-Linee-1",
};

fn forma(o: &Value) -> usize {
    (o["forma"].as_f64().unwrap_or(0.0).max(0.0) as usize).min(FORME.len() - 1)
}

pub fn taglio() -> Value {
    let dist = (r(1.6, 4.2) * 100.0).round() / 100.0;
    json!({ "yaw": r(-60.0, 60.0).round(), "pit": r(-25.0, 45.0).round(), "rol": r(-25.0, 25.0).round(), "dist": dist, "fuoco": dist, "taglio": true })
}

pub fn q(x: f64) -> bool { rnd() < x }
pub fn ri(a: f64, b: f64) -> f64 { r(a, b).round() }
pub fn un(a: &[f64]) -> f64 { a[((rnd() * a.len() as f64) as usize).min(a.len() - 1)] }
pub fn se(p: f64, a: f64, b: f64) -> f64 { if q(p) { r(a, b) } else { 0.0 } }

/// i valori di un preset da cambiare a caso
struct Mano {
    base: Value,
    o: std::collections::HashMap<&'static str, f64>,
}
impl Mano {
    /// parte da un preset a caso (di una forma, se data)
    fn new(fo: Option<usize>) -> Self {
        let fab: Vec<_> = builtin().into_iter().filter(|p| fo.is_none_or(|f| forma(&p.1) == f)).collect();
        let base = fab[((rnd() * fab.len() as f64) as usize).min(fab.len() - 1)].1.clone();
        let mut m = Self { base, o: Default::default() };
        // restano quelli di adesso: inversione, passaggio, palette (mix e dissolvenza), velocita', spunte, audio, qualita'
        for f in LINEE.iter().filter(|f| !["inv", "invq", "morf", "mix", "dis2", "speed", "onb", "onm", "res"].contains(&f.0) && !f.1.starts_with("Audio")) { m.o.insert(f.0, m.d(f.0)); }
        m
    }
    /// valore del preset di partenza
    fn d(&self, k: &str) -> f64 { self.base[k].as_f64().unwrap_or_else(|| LINEE.iter().find(|f| f.0 == k).unwrap().4) }
    fn g(&self, k: &str) -> f64 { self.o[k] }
    fn set(&mut self, k: &'static str, v: f64) { self.o.insert(k, v); }
    /// il valore del preset per un fattore, nei limiti del cursore
    fn per(&mut self, k: &'static str, x: f64) {
        let f = LINEE.iter().find(|f| f.0 == k).unwrap();
        self.o.insert(k, (self.d(k) * x).clamp(f.2, f.3));
    }
    fn exp(&mut self, j: f64, ks: &[&'static str]) { for k in ks { self.per(k, r(-j, j).exp()); } }
    fn fine(mut self, ora: &Value, blur: f64, pal: bool) -> Value {
        let on = |k: &str| ora[k].as_f64() == Some(1.0);
        self.set("mos", if on("onm") { r(0.2, 0.75) } else { 0.0 });
        self.set("blu", if on("onb") { r(2.0, blur) } else { 0.0 });
        self.set("fuoco", self.g("dist"));
        let conta = ["n", "gq", "gx", "gy", "cro", "copie", "punti"];
        let mut m: Map<String, Value> = LINEE.iter().filter_map(|f| {
            let x = self.o.get(f.0)?.clamp(f.2, f.3);
            Some((f.0.to_string(), json!(if conta.contains(&f.0) { x.round() } else { (x * 1000.0).round() / 1000.0 })))
        }).collect();
        if pal { m.insert("col".into(), json!(pal_random())); }
        Value::Object(m)
    }
}

/// "Casuale tutto" della pagina: un preset qualsiasi, cambiato
fn caso_tutto(ora: &Value) -> Value {
    let mut o = Mano::new(None);
    for k in ["amp", "fr", "larg", "evo", "vel", "spess", "dist", "n", "passo", "gq", "gx", "gy", "gdim", "gpro"] { o.per(k, r(0.6, 1.4)); }
    let f = o.g("forma");
    if f == 3.0 {
        for k in ["gvar", "gcel", "gvc"] { o.set(k, r(0.0, 1.0)); }
        let ordine = q(0.3);
        o.set("gdis", if ordine { 1.0 } else { 0.0 });
        o.set("gor", if ordine { 1.0 } else { un(&[0.0, 1.0, 2.0, 3.0]) });
        let scatole = q(0.35);
        o.set("gvol", if scatole { 1.0 } else { 0.0 });
        if scatole { o.set("gq", o.g("gq").min(18.0)); }
    }
    o.set("ruv", r(0.0, 1.0));
    o.set("yaw", r(-35.0, 35.0));
    o.set("pit", o.d("pit") + r(-10.0, 20.0));
    if q(0.35) { o.set("tw", r(-0.5, 0.5)); }
    o.set("copie", if q(0.2) { un(&[2.0, 3.0, 4.0]) } else { 1.0 });
    if f != 3.0 {
        o.set("formaB", un(&[0.0, 1.0, 2.0]));
        o.set("fus", se(0.3, 0.15, 0.6));
        if f < 3.0 && q(0.35) { o.set("cro", r(8.0, 50.0).floor()); }
    }
    if q(0.2) { o.set("scia", r(0.6, 0.92)); }
    if q(0.3) { o.set("imp", r(0.2, 0.8)); }
    if q(0.35) { o.set("sep", r(2.0, 14.0)); }
    o.fine(ora, 14.0, true)
}

/// "Casuale" della pagina dentro una sola forma, con le sue misure
fn caso_forma(ora: &Value) -> Value {
    let f = forma(ora);
    let mut o = Mano::new(Some(f));
    o.exp(0.5, &["evo", "spess", "fr"]);
    o.exp(0.35, &["amp", "larg", "passo", "n"]);
    o.exp(0.2, &["dist"]);
    let pit = (o.d("pit") + ri(-12.0, 22.0)).clamp(-60.0, 70.0);
    for (k, v) in [
        ("forma", f as f64), ("ruv", r(0.0, 1.1)), ("yaw", ri(-40.0, 40.0)), ("pit", pit), ("fus", 0.0), ("formaB", un(&[0.0, 1.0, 2.0])), ("imp", se(0.3, 0.2, 0.8)), ("scia", se(0.15, 0.6, 0.9)),
        ("sfoc", r(0.0, 0.5)), ("cre", r(0.0, 1.0)), ("nodi", se(0.12, 2.0, 5.0)), ("trat", se(0.2, 0.1, 0.5)),
    ] { o.set(k, v); }
    match f {
        0 => {
            o.exp(0.5, &["vel"]);
            o.set("tw", se(0.35, -0.4, 0.4));
            let copie = if q(0.25) { ri(2.0, 5.0) } else { 1.0 };
            o.set("copie", copie);
            let nasc = copie < 2.0 && q(0.35);
            o.set("nasc", if nasc { 2.0 } else { 0.0 });
            o.set("sca", se(0.3, 0.03, 0.15));
            o.set("cro", if q(0.25) { ri(10.0, 60.0) } else { 0.0 });
            if nasc { o.set("pit", ri(18.0, 42.0)); }
        }
        1 => {
            o.exp(0.5, &["vel"]);
            // pochi punti: anelli squadrati
            let l = q(0.35);
            let punti = if l { ri(4.0, 9.0) } else { 240.0 };
            o.set("punti", punti);
            o.set("amp", if l { r(0.05, 0.4) } else { r(0.3, 0.9) });
            o.set("all", r(1.0, 1.8));
            o.set("tw", if l || q(0.3) { r(-0.5, 0.5) } else { 0.0 });
            o.set("sca", if l { 0.0 } else { r(0.0, 0.2) });
            o.set("cro", if q(0.3) { if l { punti - 1.0 } else { ri(12.0, 60.0) } } else { 0.0 });
            if !l && q(0.2) { o.set("fus", r(0.15, 0.4)); o.set("formaB", 4.0); }
            o.set("copie", if q(0.15) { 2.0 } else { 1.0 });
        }
        2 => {
            o.exp(0.4, &["vel"]);
            for (k, v) in [("pit", ri(5.0, 16.0)), ("yaw", ri(-18.0, 18.0)), ("amp", r(1.1, 2.6)), ("cro", if q(0.75) { ri(20.0, 80.0) } else { 0.0 }), ("nasc", 2.0), ("dist", o.d("dist")), ("larg", r(1.3, 1.9))] { o.set(k, v); }
            let pro = if q(0.2) { 0.0 } else { ri(1.0, 7.0) };
            o.set("pro", pro);
            if pro > 0.0 {
                let n = ri(80.0, 200.0);
                let passo = 6.0 / n;
                for (k, v) in [
                    ("mira", 0.42), ("dist", r(3.2, 4.2)), ("pit", ri(20.0, 48.0)), ("yaw", ri(-40.0, 40.0)), ("amp", r(0.7, 1.6)), ("larg", 0.95), ("fr", r(0.6, 1.3)), ("n", n), ("fov", 50.0), ("vivo", r(0.2, 0.8)),
                    ("coda", 0.35), ("ruv", r(0.0, 0.4)), ("inte", 1.6), ("neb", 0.06), ("passo", passo), ("vel", if pro == 6.0 { 0.0 } else { r(0.25, 0.8) / passo }), ("tor", se(0.4, 0.1, 0.8)), ("picc", se(0.3, -0.5, 0.5)),
                ] { o.set(k, v); }
            } else {
                for (k, v) in [("mira", 0.13), ("fov", 72.0), ("passo", 0.09)] { o.set(k, v); }
            }
        }
        3 => {
            o.exp(0.5, &["gq", "gx", "gy", "gdim", "gpro"]);
            let vol = q(0.35);
            let ordine = vol || q(0.4);
            o.set("gvol", if vol { 1.0 } else { 0.0 });
            o.set("gdis", if ordine { 1.0 } else { 0.0 });
            o.set("gor", if ordine { un(&[1.0, 1.0, 2.0]) } else { un(&[0.0, 0.0, 1.0, 2.0, 3.0]) });
            for (k, v) in [
                ("gvar", r(0.0, 0.9)), ("gcel", if vol { 0.0 } else { r(0.0, 0.9) }), ("gbor", r(0.0, 2.0)), ("gvc", se(0.6, 0.2, 0.8)), ("gprz", r(0.4, 1.8)), ("gspa", r(0.75, 1.15)),
                ("nasc", if vol { un(&[1.0, 2.0, 2.0]) } else { un(&[0.0, 0.0, 1.0, 2.0]) }), ("grot", se(0.3, 4.0, 20.0)), ("orb", r(-12.0, 12.0)), ("cre", 0.0), ("sfoc", r(0.0, 0.12)),
            ] { o.set(k, v); }
            if q(0.25) { o.set("gx", ri(12.0, 30.0)); o.set("gy", ri(1.0, 3.0)); }
            if ordine {
                let gq = un(&[8.0, 27.0, 27.0, 64.0]);
                let gspa = o.g("gspa");
                for (k, v) in [("gq", gq), ("gdim", gspa * r(0.6, 1.1)), ("gpro", r(0.6, 1.6)), ("dist", (gq.cbrt() * gspa * r(1.5, 2.0)).min(9.0))] { o.set(k, v); }
            } else {
                o.set("gq", o.g("gq").min(50.0));
            }
        }
        4 | 5 => {
            for (k, v) in [
                ("larg", r(0.8, 1.15)), ("dist", if f == 4 { r(2.7, 3.7) } else { r(2.6, 3.5) }), ("amp", r(0.2, 1.0)), ("fr", r(0.6, 2.0)), ("orb", r(6.0, 18.0) * un(&[1.0, -1.0])), ("tw", se(0.3, -0.8, 0.8)),
                ("cro", if q(0.3) { ri(20.0, 60.0) } else { 0.0 }), ("nasc", if q(0.35) { 2.0 } else { 0.0 }),
            ] { o.set(k, v); }
            if f == 4 && q(0.25) { o.set("punti", ri(5.0, 12.0)); }
            if f == 5 { o.set("n", ri(16.0, 90.0)); }
        }
        _ => {
            let n = ri(80.0, 480.0);
            for (k, v) in [("n", n), ("inte", (o.d("inte") * (260.0 / n).sqrt()).min(1.0)), ("imp", r(0.0, 0.9)), ("tw", se(0.3, -0.4, 0.4)), ("copie", if q(0.25) { ri(2.0, 3.0) } else { 1.0 }), ("vivo", r(0.0, 0.8))] { o.set(k, v); }
        }
    }
    let luc = if q(if f == 2 { 0.7 } else { 0.4 }) { r(0.4, 1.0) } else { 0.0 };
    let laz = if f == 2 && q(0.6) { ri(120.0, 240.0) } else { ri(-95.0, 95.0) };
    for (k, v) in [
        ("luc", luc), ("laz", if laz > 180.0 { laz - 360.0 } else { laz }), ("lel", ri(8.0, 45.0)), ("sci", if luc > 0.0 { se(0.6, 0.4, 2.2) } else { 0.0 }), ("niti", r(0.2, 0.8)), ("lu2", if luc > 0.0 { se(0.3, 0.5, 1.6) } else { 0.0 }),
        ("az2", ri(-180.0, 180.0)), ("lor", se(0.15, -15.0, 15.0)), ("sep", se(0.45, 2.0, 14.0)), ("sepv", r(0.2, 1.4)), ("sepa", ri(-180.0, 180.0)), ("mosb", ri(8.0, 48.0)), ("blut", if q(0.6) { 0.0 } else { ri(1.0, 2.0) }), ("blua", ri(-90.0, 90.0)),
    ] { o.set(k, v); }
    if luc > 0.0 && f != 6 { o.set("inte", o.g("inte").max(1.3)); }
    o.fine(ora, 16.0, false)
}

/// le palette della pagina: testa, coda, creste, tratto, fondo
pub fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Bianco", p(["#f2f2f4", "#8c8c96", "#ffffff", "#b01420", "#000000"])),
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
pub fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    vec![hsl(h, 1.0, 0.54), hsl(h + r(40.0, 200.0), 0.9, 0.27), hsl(h + r(25.0, 140.0), 1.0, 0.55), hsl(h + r(140.0, 260.0), 1.0, 0.5), "#000000".into()]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Nastro d’onda", json!({})),
        ("Anelli", json!({"forma": 1, "n": 90, "passo": 0.035, "vel": 15, "evo": 0.45, "amp": 0.62, "fr": 1.1, "ruv": 0.5, "all": 1.5, "sca": 0.13, "dist": 2.05, "coda": 1.9, "sfoc": 0.35, "vaga": 0.05, "larg": 1.05})),
        ("Piani a griglia", json!({"forma": 3, "gq": 34, "gvar": 0.7, "gcel": 0.6, "vel": 0, "evo": 0.2, "dist": 2.2, "fov": 62, "orb": 9, "gir": 2.5, "pit": 14, "vaga": 0.6, "trat": 0.3, "spess": 1.3, "prosp": 0.2, "sfoc": 0, "bag": 0.12, "nucleo": 0.6, "cre": 0, "neb": 0.12, "col": ["#46f0e2", "#2ab8b0", "#ff2a3c", "#a00c14", "#000000"]})),
        ("Disegno tecnico", json!({"forma": 3, "gq": 22, "gvar": 0.5, "gcel": 0.4, "gdim": 1.25, "vel": 0, "evo": 0.2, "dist": 3, "fov": 50, "orb": 6, "pit": 20, "vaga": 0.3, "nasc": 1, "spess": 1.5, "sfoc": 0, "bag": 0.05, "cre": 0, "neb": 0.1, "tratl": 0.035, "col": ["#46f0e2", "#2ab8b0", "#ff2a3c", "#a00c14", "#000000"]})),
        ("Rilievo a linee nascoste", json!({"n": 70, "passo": 0.06, "nasc": 2, "pit": 32, "dist": 4.2, "mira": 0.45, "amp": 0.75, "fr": 1.3, "ruv": 0.8, "vel": 10, "evo": 0.35, "coda": 0.5, "larg": 0.75, "spess": 2, "sfoc": 0, "vaga": 0.3})),
        ("Terreno", json!({"forma": 2, "n": 90, "passo": 0.09, "cro": 60, "nasc": 2, "pit": 7, "dist": 1, "mira": 0.13, "fuoco": 1.6, "fov": 72, "vel": 9, "evo": 0.1, "amp": 2.1, "fr": 0.9, "coda": 0.9, "larg": 1.5, "spess": 1.8, "inte": 1.4, "vaga": 0.08, "sfoc": 0, "cre": 1, "col": ["#3c50ff", "#10186a", "#ff2ca0", "#ff5a00", "#03020c"]})),
        ("Tunnel quadrato", json!({"forma": 1, "punti": 5, "n": 70, "passo": 0.14, "vel": 9, "evo": 0.3, "amp": 0.12, "all": 1.5, "tw": 0.12, "dist": 0.75, "fuoco": 1.6, "larg": 1.4, "vaga": 0.06, "fov": 75, "cro": 4, "coda": 0.8, "spess": 2.4, "bag": 0.4, "sfoc": 0.1, "gir": 4, "col": ["#00e0ff", "#3a00d0", "#ffffff", "#ff0060", "#000006"]})),
        ("Globo", json!({"forma": 4, "n": 80, "punti": 200, "amp": 0.8, "fr": 1.1, "vel": 14, "evo": 0.25, "dist": 3.1, "orb": 10, "pit": 18, "neb": 0.2, "sfoc": 0.3, "spess": 1.7, "inte": 1.5, "cre": 0.8, "col": ["#ff5028", "#5a0838", "#ffb400", "#00aabe", "#000000"]})),
        ("Nodo", json!({"forma": 5, "n": 46, "punti": 400, "amp": 0.6, "fr": 0.8, "vel": 12, "evo": 0.3, "dist": 3, "orb": 14, "pit": 12, "neb": 0.15, "inte": 1.6, "spess": 1.5, "sfoc": 0.3, "cre": 0.8, "col": ["#7a5cff", "#001a80", "#00ffc8", "#ff0060", "#000004"]})),
        ("Fibre", json!({"forma": 6, "n": 260, "punti": 200, "amp": 0.7, "fr": 0.8, "vel": 30, "evo": 0.25, "vivo": 0.3, "dist": 2.7, "pit": 10, "orb": 0, "vaga": 0.7, "imp": 0.5, "neb": 0.15, "spess": 1.2, "sfoc": 0.7, "inte": 0.7, "cre": 0.5, "larg": 1.2, "col": ["#ff2810", "#4a0008", "#ff9a20", "#ffffff", "#000000"]})),
        ("Stella di nastri", json!({"copie": 3, "n": 80, "amp": 0.7, "larg": 1.1, "vel": 18, "coda": 1.8, "dist": 3.2, "gir": 5, "inte": 1.2, "col": ["#c8ff00", "#00783c", "#ffe600", "#ff00a0", "#000000"]})),
        ("Anelli e globo fusi", json!({"forma": 1, "formaB": 4, "fus": 0.4, "n": 120, "passo": 0.02, "amp": 1.1, "fr": 1.3, "scia": 0.93, "sciaz": 0.985, "sciar": 0.3, "vel": 12, "evo": 0.4, "inte": 0.9, "dist": 2.2, "vaga": 0.1, "orb": 0, "col": ["#ff00a0", "#2a00a0", "#ff7a00", "#00c8b4", "#000000"]})),
        ("Griglie modulari", json!({"forma": 3, "gq": 27, "gx": 6, "gy": 6, "gpro": 1, "gdim": 0.8, "gvar": 0, "gcel": 0, "gor": 1, "gdis": 1, "gspa": 0.75, "gvc": 0.5, "vel": 0, "evo": 0, "dist": 3.4, "fov": 55, "yaw": 28, "pit": 16, "orb": 5, "vaga": 0.2, "spess": 1.6, "sfoc": 0.05, "bag": 0.15, "cre": 0, "neb": 0.2, "col": ["#46f0e2", "#2ab8b0", "#ff2a3c", "#a00c14", "#000000"]})),
        ("Scatole a griglia", json!({"forma": 3, "gvol": 1, "gq": 27, "gx": 4, "gy": 4, "gpro": 1, "gdim": 0.72, "gvar": 0.35, "gcel": 0, "gprz": 1, "gspa": 0.85, "gdis": 1, "gbor": 1, "nasc": 2, "vel": 0, "evo": 0.15, "dist": 4.6, "fov": 50, "yaw": 32, "pit": 22, "orb": 7, "vaga": 0.2, "spess": 1.7, "sfoc": 0, "bag": 0.15, "cre": 0, "neb": 0.2, "gvc": 0.3, "col": ["#ffaa00", "#7a3000", "#ff2a3c", "#00aabe", "#000000"]})),
        ("Dune a linee", json!({"forma": 2, "mira": 0.42, "n": 110, "passo": 0.055, "vel": 8, "evo": 0.2, "vivo": 0.4, "coda": 0.35, "nasc": 2, "sfoc": 0.05, "vaga": 0.15, "cre": 0.4, "inte": 1.7, "neb": 0.05, "pro": 2, "amp": 1.2, "fr": 0.75, "larg": 0.95, "pit": 31, "dist": 3.5, "spess": 1.7, "luc": 0.85, "laz": 150, "lel": 18, "sci": 1.2, "sep": 3, "col": ["#ffa050", "#7a2008", "#ffe0a0", "#0050ff", "#000000"]})),
        ("Crateri a linee", json!({"forma": 2, "mira": 0.42, "n": 110, "passo": 0.055, "vel": 8, "evo": 0.1, "vivo": 0.4, "coda": 0.35, "nasc": 2, "sfoc": 0.05, "vaga": 0.15, "cre": 0.4, "inte": 1.7, "neb": 0.05, "pro": 4, "amp": 1.1, "fr": 1, "larg": 0.95, "pit": 40, "dist": 3.8, "cro": 70, "spess": 1.4, "luc": 0.7, "laz": -140, "lel": 25, "sci": 0.6, "col": ["#46f0e2", "#2ab8b0", "#ff2a3c", "#a00c14", "#000000"]})),
        ("Pieghe di seta a linee", json!({"forma": 2, "mira": 0.42, "n": 180, "passo": 0.034, "vel": 12, "evo": 0.2, "vivo": 0.4, "coda": 0.35, "nasc": 2, "sfoc": 0.05, "vaga": 0.15, "cre": 0.4, "inte": 1.7, "neb": 0.05, "pro": 5, "amp": 1, "fr": 0.8, "tor": 0.4, "larg": 0.95, "pit": 38, "dist": 3.7, "spess": 1.6, "luc": 0.9, "laz": 160, "lel": 25, "sci": 1.6, "niti": 0.4, "sep": 5, "col": ["#ff1430", "#600010", "#ff6040", "#1030ff", "#000000"]})),
        ("Interferenze", json!({"forma": 2, "mira": 0.42, "n": 110, "passo": 0.055, "vel": 0, "evo": 0.5, "vivo": 1, "coda": 0.35, "nasc": 2, "sfoc": 0.05, "vaga": 0.15, "cre": 0.4, "inte": 1.7, "neb": 0.05, "pro": 6, "amp": 1, "fr": 1, "larg": 0.95, "pit": 36, "dist": 3.7, "spess": 1.6, "luc": 0.7, "laz": 150, "sci": 1, "sep": 6})),
        ("Due luci RGB", json!({"forma": 5, "n": 90, "punti": 400, "amp": 0.5, "fr": 0.8, "vel": 12, "evo": 0.3, "dist": 2.9, "orb": 10, "pit": 12, "nasc": 2, "spess": 1.7, "inte": 1.4, "sfoc": 0.1, "luc": 1, "laz": 70, "lel": 20, "sci": 1.5, "lu2": 1.6, "az2": -110, "sep": 8, "cre": 0, "cro": 60, "col": ["#ff0030", "#700020", "#ffd000", "#0040ff", "#000000"]})),
        ("Mosh", json!({"amp": 1.2, "n": 90, "vel": 30, "evo": 1, "mos": 0.55, "mosb": 20, "sep": 14, "sepv": 1.6, "bag": 0.3})),
        ("Anelli RGB", json!({"forma": 1, "n": 90, "passo": 0.035, "vel": 15, "evo": 0.45, "amp": 0.62, "fr": 1.1, "ruv": 0.5, "all": 1.5, "sca": 0.13, "dist": 2.05, "coda": 1.7, "sfoc": 0.2, "vaga": 0.05, "larg": 1.05, "sep": 9, "sepv": 1.2, "spess": 1.8})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 21, (p.palettes)().len()), (true, 22));
        let v = p.get("Pieghe di seta a linee").unwrap();
        // nella pagina n, passo e vel ci sono due volte: vale l'ultima
        assert_eq!((v["forma"].as_f64(), v["n"].as_f64(), v["passo"].as_f64(), v["vel"].as_f64()), (Some(2.0), Some(180.0), Some(0.034), Some(12.0)));
        assert_eq!((v["col"][3].as_str(), v["col"].as_array().unwrap().len()), (Some("#1030ff"), 5));
        for k in ["speed", "onb", "onm", "res", "dkick", "dis2"] {
            assert!(v.get(k).is_none(), "{k}");
        }
        for i in 0..700 {
            // stessa forma e stessi colori; blur e mosh spenti: il casuale non li mette
            let fo = i % 7;
            let a = caso_forma(&json!({ "forma": fo, "onb": 0, "onm": 0 }));
            assert_eq!((forma(&a), a["mos"].as_f64(), a["blu"].as_f64(), a["fuoco"].as_f64()), (fo, Some(0.0), Some(0.0), a["dist"].as_f64()));
            assert!(a.get("col").is_none() && a.get("inv").is_none() && a.get("morf").is_none() && a["formaB"].as_f64() != Some(3.0));
            assert!(a["n"].as_f64().unwrap().fract() == 0.0 && (fo != 3 || a["gvol"].as_f64() == Some(0.0) || a["nasc"].as_f64() > Some(0.0)));
            let b = caso_tutto(&json!({ "onb": 1, "onm": 1 }));
            assert!(b["mos"].as_f64().unwrap() >= 0.2 && b["blu"].as_f64().unwrap() >= 2.0);
            assert_eq!(b["col"].as_array().unwrap().len(), 5);
        }
        let k = |key: &str| LINEE.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("forma"), 1.0), p.text(k("formaB"), 3.0), p.text(k("nasc"), 2.0), p.text(k("dkick"), 23.0), p.text(k("n"), 110.0)), (FORME[1].into(), "Nessuna".into(), "Cancellate".into(), "Onda d’urto".into(), "110".into()));
    }
}
