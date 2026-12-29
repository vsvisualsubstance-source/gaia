//! Tessuto Creste (26/12/2026): il generatore "creste2" del motore (video-engine/src/creste2.rs, la pagina
//! "Tessuto Creste"). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs. Le
//! vecchie creste (sorgente "creste", anche effetto) restano a parte.
//!
//! Le spunte Blur e Mosh della pagina sono "Blur · Acceso" e "Mosh · Acceso": si accendono da sole
//! quando un cursore o un preset le usa (lo fa il motore); spente, i casuali non mettono blur e mosh.

use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const CRESTE: [Par; 80] = [
    ("seme", "Seme delle creste", 0.0, 999.0, 71.0, "n"),
    ("morf", "Durata del passaggio", 0.0, 10.0, 2.5, "s"),
    ("liv", "Numero di creste", 2.0, 18.0, 7.0, "n"),
    ("amp", "Altezza del rilievo", 0.0, 3.0, 1.0, ""),
    ("dis", "Distanza tra le creste", 0.2, 2.5, 1.0, ""),
    ("fr", "Frequenza", 0.15, 4.0, 1.0, ""),
    ("ruv", "Ruvidità", 0.0, 3.0, 1.0, ""),
    ("det", "Dettaglio fine", 0.0, 1.0, 0.5, ""),
    ("aff", "Punte affilate", 0.0, 1.0, 0.0, ""),
    ("bor", "Bordi sfumati", 0.0, 4.0, 1.0, ""),
    ("flu", "Colore · Scorrimento (giri al secondo)", -1.0, 1.0, 0.083, "3"),
    ("ban", "Colore · Passaggi di colore", 0.1, 5.0, 1.0, ""),
    ("sta", "Colore · Stacco tra le creste", 0.0, 3.0, 1.0, ""),
    ("gra0", "Colore · Sfumatura verticale", -2.0, 3.0, 1.0, ""),
    ("ondc", "Colore · Onda di colore", 0.0, 4.0, 1.0, ""),
    ("neb", "Colore · Foschia", 0.0, 4.0, 1.0, ""),
    ("net", "Colore · Bande nette", 0.0, 1.0, 0.0, ""),
    ("fase", "Colore · Fase", 0.0, 1.0, 0.0, ""),
    ("ril", "Luce sui versanti", 0.0, 1.0, 0.0, ""),
    ("laz", "Direzione della luce", -90.0, 90.0, -35.0, "°"),
    ("filo", "Filo di luce sulla cresta", 0.0, 3.0, 0.0, ""),
    ("filos", "Spessore del filo", 0.1, 6.0, 1.0, ""),
    ("omb", "Ombra tra le creste", 0.0, 1.0, 0.0, ""),
    ("gra", "Grana dei versanti", 0.0, 2.0, 0.0, ""),
    ("gdm", "Dimensione della grana", 0.25, 6.0, 1.0, ""),
    ("gst", "Stiramento della grana", 0.5, 20.0, 6.0, ""),
    ("lin", "Linee sulla superficie", 0.0, 1.0, 0.0, ""),
    ("ldir", "Linee · Disegno", 0.0, 2.0, 0.0, "ldir"),
    ("lnn", "Linee · Densità", 1.0, 60.0, 14.0, ""),
    ("lsp", "Linee · Spessore", 0.03, 0.95, 0.3, ""),
    ("inte", "Intensità", 0.1, 3.0, 1.0, ""),
    ("ava", "Scorrimento laterale", -2.0, 2.0, 0.0, ""),
    ("par", "Parallasse", 0.0, 2.0, 0.6, ""),
    ("mar", "Avanzamento (− si allontana)", -3.0, 3.0, 0.0, ""),
    ("evo", "Evoluzione della forma", 0.0, 3.0, 0.15, ""),
    ("zoom", "Inquadratura · Zoom", 0.3, 6.0, 1.0, "×"),
    ("px", "Inquadratura · Posizione orizzontale", -1.0, 1.0, 0.0, ""),
    ("py", "Inquadratura · Posizione verticale", -1.0, 1.0, 0.0, ""),
    ("rol", "Inquadratura · Inclinazione", -180.0, 180.0, 0.0, "°"),
    ("gir", "Inquadratura · Rollio automatico", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Inquadratura che vaga", 0.0, 1.0, 0.0, ""),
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
    ("blud", "Blur · Profondità", 0.0, 3.0, 0.0, ""),
    ("bluf", "Blur · Cresta a fuoco (0 vicina, 1 lontana)", 0.0, 1.0, 0.2, ""),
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
    ("lim", "Colore · Limite dei bianchi", 0.0, 1.0, 0.28, ""),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza tra palette", 0.0, 10.0, 0.6, "s"),
    ("speed", "Velocità generale", 0.0, 3.0, 1.0, ""),
    ("dbass", "Audio bassi · Agisce su", 0.0, 24.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 24.0, 3.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 24.0, 8.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 24.0, 4.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 25] = ["Nessuno", "Altezza del rilievo", "Velocità", "Spettro nelle creste", "Onda d’urto", "Avanzamento", "Scorrimento del colore", "Stacco tra le creste", "Filo di luce", "Grana dei versanti", "Foschia", "Ruvidità", "Intensità", "Linee sulla superficie", "Separazione RGB", "Mosh", "Zoom", "Rotazione", "Scossa", "Bagliore", "Scia", "Rotazione tinta", "Inversione colore", "Mix palette A / B", "Blur"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "ldir" => &["Contorni del colore", "Parallele alla cresta", "Verticali"],
        "spec" => &["Nessuno", "Destra e sinistra", "Alto e basso", "Quattro parti"],
        "blut" => &["Uniforme", "Direzionale", "Zoom"],
        "inv" => &["Nessuna", "Negativo", "Tinta complementare", "Solo luce"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "creste2",
    title: "Tessuto Creste",
    note: "Le creste le disegna il motore. L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale e qualità.",
    par: &CRESTE,
    scelte,
    cols: &["1", "2", "3", "4", "5", "6", "7", "8"],
    col_a: &["#041116", "#06373e", "#312f3f", "#852e39", "#e42b32", "#ff9d7e", "#d34c47", "#6a1b29"],
    col_b: &["#00020a", "#081a50", "#10309a", "#3c50ff", "#00c8ff", "#40ffd0", "#0a7ab0", "#062a5a"],
    testi: &[],
    fissi: &["speed", "onb", "onm"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Riparti", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(|o| caso(o, true))),
        ("Casuale stessi colori", Act::Caso(|o| caso(o, false))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Nuove creste", Act::Metti(|_| json!({ "seme": r(0.0, 999.0).round() }))),
        ("Taglio di inquadratura", Act::Metti(|_| taglio())),
        ("Inquadratura dritta", Act::Metti(|_| json!({ "zoom": 1.0, "px": 0.0, "py": 0.0, "rol": 0.0, "dritta": true }))),
        ("Onda d'urto", Act::Cmd("onda")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "creste2-preset.json",
    format: "Gaia-Creste2-1",
};

fn taglio() -> Value {
    let c = |x: f64| (x * 100.0).round() / 100.0;
    let rol = if rnd() < 0.5 { r(-20.0, 20.0) } else { r(-90.0, 90.0) };
    json!({ "zoom": c(r(0.8, 2.6)), "px": c(r(-0.5, 0.5)), "py": c(r(-0.25, 0.25)), "rol": rol.round(), "taglio": true })
}

/// "Casuale" della pagina: parte da un preset a caso e lo cambia
fn caso(ora: &Value, pal: bool) -> Value {
    let q = |x: f64| rnd() < x;
    let se = |p: f64, a: f64, b: f64| if q(p) { r(a, b) } else { 0.0 };
    let ri = |a: f64, b: f64| r(a, b).round();
    let (blur, mosh) = (ora["onb"].as_f64() == Some(1.0), ora["onm"].as_f64() == Some(1.0));
    let fab = builtin();
    let base = &fab[((rnd() * fab.len() as f64) as usize).min(fab.len() - 1)].1;
    let mut o: std::collections::HashMap<&str, f64> = CRESTE
        .iter()
        // restano quelli di adesso: inversione, passaggio, palette (mix e dissolvenza), velocita', spunte, audio, qualita'
        .filter(|f| !["inv", "invq", "morf", "mix", "dis2", "speed", "onb", "onm", "res"].contains(&f.0) && !f.1.starts_with("Audio"))
        .map(|f| (f.0, base[f.0].as_f64().unwrap_or(f.4)))
        .collect();
    for (j, ks) in [(0.45, &["fr", "ruv", "neb", "bor", "evo"][..]), (0.3, &["amp", "sta", "ban", "dis"][..])] {
        for k in ks {
            *o.get_mut(k).unwrap() *= r(-j, j).exp();
        }
    }
    let linee = o["lin"] != 0.0 || q(0.12);
    let mut set = |k: &'static str, v: f64| {
        o.insert(k, v);
    };
    set("seme", ri(0.0, 999.0));
    set("liv", ri(4.0, 14.0));
    set("det", r(0.1, 0.8));
    set("aff", se(0.4, 0.3, 1.0));
    set("gra0", r(-0.4, 1.4));
    set("ondc", r(0.2, 1.8));
    set("flu", r(0.02, 0.12) * if q(0.5) { 1.0 } else { -1.0 });
    set("net", if q(0.12) { 1.0 } else { 0.0 });
    set("ril", se(0.6, 0.2, 0.95));
    set("laz", ri(-75.0, 75.0));
    set("filo", se(0.4, 0.3, 1.5));
    set("filos", r(0.4, 2.5));
    set("omb", se(0.6, 0.2, 0.8));
    set("gra", se(0.4, 0.15, 0.9));
    set("gdm", r(0.6, 3.0));
    set("gst", r(2.0, 14.0));
    if linee {
        set("lin", 1.0);
        set("ldir", ri(0.0, 2.0));
        set("lnn", r(9.0, 30.0));
        set("lsp", r(0.2, 0.5));
    }
    set("ava", se(0.6, -0.4, 0.4));
    set("par", r(0.3, 1.4));
    set("mar", se(0.6, -0.3, 0.6));
    set("vaga", se(0.4, 0.1, 0.5));
    let rol = if q(0.3) { ri(-90.0, 90.0) } else if q(0.4) { ri(-15.0, 15.0) } else { 0.0 };
    set("rol", rol);
    set("zoom", if rol.abs() > 15.0 { r(1.1, 1.8) } else { r(0.85, 1.5) });
    set("px", 0.0);
    set("py", 0.0);
    set("spec", if q(0.2) { ri(1.0, 3.0) } else { 0.0 });
    set("bluf", r(0.0, 0.8));
    set("sep", if q(0.45) { 0.0 } else if q(0.8) { r(2.0, 12.0) } else { r(12.0, 30.0) });
    set("sepv", r(0.2, 1.4));
    set("sepa", if q(0.6) { 90.0 } else { ri(-180.0, 180.0) });
    set("mos", if mosh { r(0.2, 0.75) } else { 0.0 });
    set("mosb", ri(8.0, 48.0));
    let blu = if blur { se(0.6, 2.0, 16.0) } else { 0.0 };
    set("blu", blu);
    set("blud", if blur && (blu == 0.0 || q(0.6)) { r(0.4, 1.8) } else { 0.0 });
    set("blut", if q(0.6) { 0.0 } else { ri(1.0, 2.0) });
    set("blua", ri(-90.0, 90.0));
    set("scia", se(0.12, 0.5, 0.85));
    set("bag", se(0.4, 0.05, 0.3));
    let mut m: Map<String, Value> = CRESTE.iter().filter_map(|f| Some((f.0.to_string(), json!((o.get(f.0)?.clamp(f.2, f.3) * 1000.0).round() / 1000.0)))).collect();
    if pal {
        m.insert("col".into(), json!(pal_random()));
    }
    Value::Object(m)
}

/// le palette della pagina: otto tinte in cerchio
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 8]| a.map(String::from).to_vec();
    vec![
        ("Creste V13", p(["#041116", "#06373e", "#312f3f", "#852e39", "#e42b32", "#ff9d7e", "#d34c47", "#6a1b29"])),
        ("Notte", p(["#00020a", "#081a50", "#10309a", "#3c50ff", "#00c8ff", "#40ffd0", "#0a7ab0", "#062a5a"])),
        ("Ciano e rosso", p(["#000000", "#155c58", "#2ab8b0", "#a00c14", "#46f0e2", "#ff2a3c", "#39d7cc", "#13534f"])),
        ("R", p(["#000000", "#380000", "#700000", "#ff0000", "#ff0000", "#ff3018", "#bf0000", "#320000"])),
        ("G", p(["#000000", "#003800", "#007000", "#00ff00", "#00ff00", "#80ff40", "#00bf00", "#003200"])),
        ("B", p(["#000000", "#000448", "#000890", "#0040ff", "#1030ff", "#3080ff", "#091ecd", "#000441"])),
        ("RGB", p(["#000000", "#000080", "#0000ff", "#ff0060", "#00ff00", "#ff0000", "#008c73", "#000073"])),
        ("CMY", p(["#000000", "#800080", "#ff00ff", "#ff0080", "#00ffff", "#ffff00", "#738cff", "#730073"])),
        ("Rosso e blu", p(["#000000", "#080060", "#1000c0", "#0060ff", "#ff0020", "#ff4000", "#930068", "#070056"])),
        ("Arancio e viola", p(["#04000a", "#270055", "#4a00a0", "#ff0060", "#ff5000", "#ffa000", "#ae2c48", "#24004e"])),
        ("Acido", p(["#000000", "#0a0050", "#1400a0", "#ff5a00", "#c8ff00", "#ff00a0", "#778c48", "#090048"])),
        ("Magma", p(["#040001", "#2f0009", "#5a0010", "#ff2400", "#ff5a00", "#ffc000", "#b53207", "#2b0008"])),
        ("Abisso", p(["#00020a", "#081952", "#10309a", "#3c50ff", "#00c8ff", "#40ffd0", "#0784d2", "#07174b"])),
        ("Corallo", p(["#000000", "#2d043c", "#5a0878", "#00aabe", "#ff5028", "#ffb400", "#b5304c", "#280436"])),
        ("Petrolio", p(["#000204", "#051f35", "#0a3c66", "#e600aa", "#00dc8c", "#ffaa00", "#05947b", "#051c30"])),
        ("Tossico", p(["#000000", "#2d0046", "#5a008c", "#00c050", "#aaff00", "#ffe600", "#868c3f", "#28003f"])),
        ("Tramonto", p(["#000000", "#180050", "#3000a0", "#0050c8", "#ff1478", "#ff8200", "#a20b8a", "#160048"])),
        ("Veleno blu", p(["#000000", "#080058", "#1000b0", "#5000c8", "#00aaff", "#00ffc8", "#075edb", "#07004f"])),
        ("Oro e notte", p(["#02000a", "#211045", "#402080", "#ff6400", "#ffaa00", "#ffe080", "#a96c3a", "#1e0e3f"])),
        ("Giungla", p(["#000000", "#001e28", "#003c50", "#ff3c64", "#00b482", "#ffdc00", "#007e6c", "#001b24"])),
        ("Terra", p(["#0c0604", "#2e1208", "#6a2a0c", "#b85a14", "#f0a030", "#c87818", "#803008", "#381006"])),
        ("Bosco", p(["#020c08", "#043020", "#0a5a34", "#3a9a30", "#c8e040", "#58a828", "#0c6048", "#042a28"])),
        ("Viola e lime", p(["#0a0014", "#2a0050", "#6000a8", "#b000e0", "#c8ff00", "#50c820", "#205070", "#100830"])),
        ("Ruggine e ciano", p(["#040808", "#003840", "#0090a0", "#20e0e0", "#ff6020", "#c02808", "#601008", "#180804"])),
    ]
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    let (k, z) = (h + r(30.0, 190.0), h + r(140.0, 300.0));
    vec![
        hsl(h, 0.8, 0.045), hsl(h, 0.9, 0.15), hsl(h + r(-20.0, 20.0), 0.85, 0.3), hsl(k, 0.95, r(0.36, 0.48)),
        hsl(k + r(-15.0, 25.0), 1.0, 0.56), hsl(z, 1.0, r(0.55, 0.66)), hsl(z, 0.9, 0.38), hsl(h + r(-30.0, 30.0), 0.85, 0.12),
    ]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Creste", json!({})),
        ("Creste in cammino", json!({"mar": 0.35, "evo": 0.1, "flu": 0.05, "ril": 0.35, "omb": 0.25, "vaga": 0.15})),
        ("Metallo", json!({"ril": 0.85, "filo": 0.7, "gra": 0.45, "omb": 0.4, "evo": 0.1, "flu": 0.04, "sep": 3, "bag": 0.12, "mar": 0.12})),
        ("Creste accese", json!({"filo": 1.6, "filos": 0.7, "omb": 0.8, "ril": 0.5, "gra0": 0.5, "neb": 0.4, "sta": 1.6, "flu": 0.03, "mar": 0.2, "bag": 0.25, "sep": 6})),
        ("Guglie", json!({"seme": 212, "amp": 1.7, "aff": 0.85, "ruv": 1.7, "det": 0.65, "liv": 9, "ril": 0.5, "omb": 0.4, "flu": 0.05, "ava": 0.12})),
        ("Onde lunghe", json!({"seme": 340, "fr": 0.4, "ruv": 0.3, "det": 0.15, "bor": 2.4, "liv": 10, "amp": 1.3, "ava": 0.2, "par": 1.2, "evo": 0.4, "flu": 0.06})),
        ("Foglie di carta", json!({"seme": 88, "liv": 14, "dis": 1.15, "ruv": 0.7, "neb": 0.1, "ondc": 0.3, "gra0": 0.15, "sta": 1.8, "omb": 0.75, "bor": 0.15, "flu": 0.03, "mar": 0.15, "ril": 0.25})),
        ("Seta", json!({"seme": 501, "fr": 0.55, "ruv": 0.12, "det": 0, "liv": 6, "neb": 2, "bor": 4, "ban": 1.6, "evo": 0.7, "flu": 0.09, "amp": 1.4})),
        ("Curve di colore", json!({"lin": 1, "lnn": 15, "lsp": 0.3, "neb": 0.45, "flu": 0.05, "bor": 1, "evo": 0.25, "inte": 1.2})),
        ("Tratteggio", json!({"lin": 1, "ldir": 1, "lnn": 22, "lsp": 0.3, "liv": 9, "sta": 1.5, "neb": 0.3, "ava": 0.1, "flu": 0.05, "inte": 1.2})),
        ("Pioggia di linee", json!({"lin": 1, "ldir": 2, "lnn": 30, "lsp": 0.35, "amp": 1.5, "liv": 11, "sta": 2, "ava": 0.25, "flu": 0.06, "inte": 1.2})),
        ("Bande nette", json!({"net": 1, "ban": 1.8, "neb": 0.6, "bor": 0.3, "flu": 0.05, "evo": 0.3})),
        ("Specchio", json!({"spec": 1, "rol": -62, "zoom": 1.15, "mar": 0.3, "flu": 0.06, "ril": 0.3, "filo": 0.4})),
        ("Mosh", json!({"mos": 0.55, "mosb": 20, "sep": 16, "sepv": 1.5, "mar": 0.5, "ava": 0.35, "evo": 0.5, "flu": 0.12})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 14, (p.palettes)().len()), (true, 24));
        let v = p.get("Guglie").unwrap();
        assert_eq!((v["seme"].as_f64(), v["liv"].as_f64(), v["aff"].as_f64(), v["bor"].as_f64()), (Some(212.0), Some(9.0), Some(0.85), Some(1.0)));
        assert_eq!((v["col"][5].as_str(), v["col"].as_array().unwrap().len()), (Some("#ff9d7e"), 8));
        for k in ["speed", "onb", "onm", "res", "dkick", "dis2"] {
            assert!(v.get(k).is_none(), "{k}");
        }
        // blur e mosh spenti: il casuale non li mette; accesi, li usa
        for _ in 0..200 {
            let a = caso(&json!({ "onb": 0, "onm": 0 }), false);
            assert_eq!((a["mos"].as_f64(), a["blu"].as_f64(), a["blud"].as_f64()), (Some(0.0), Some(0.0), Some(0.0)));
            assert!(a.get("col").is_none() && a.get("inv").is_none() && a.get("morf").is_none() && a["liv"].as_f64().unwrap() >= 4.0);
            let b = caso(&json!({ "onb": 1, "onm": 1 }), true);
            assert!(b["mos"].as_f64().unwrap() >= 0.2 && b["blu"].as_f64().unwrap() + b["blud"].as_f64().unwrap() > 0.0);
            assert_eq!(b["col"].as_array().unwrap().len(), 8);
        }
        let k = |key: &str| CRESTE.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("ldir"), 1.0), p.text(k("dkick"), 4.0), p.text(k("spec"), 3.0), p.text(k("seme"), 71.0)), ("Parallele alla cresta".into(), "Onda d’urto".into(), "Quattro parti".into(), "71".into()));
    }
}
