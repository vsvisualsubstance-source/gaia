//! Tessuto Rilievo (26/12/2026): il generatore "rilievo" del motore (video-engine/src/rilievo.rs, la pagina
//! "Tessuto Rilievo"). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.
//!
//! Le spunte Blur e Mosh della pagina sono "Blur · Acceso" e "Mosh · Acceso": si accendono da sole
//! quando un cursore o un preset le usa (lo fa il motore); spente, i casuali non mettono blur e mosh.

use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const RILIEVO: [Par; 80] = [
    ("forma", "Forma", 0.0, 6.0, 0.0, "forma"),
    ("formaB", "Forma B", 0.0, 6.0, 1.0, "forma"),
    ("fus", "Fusione con B", 0.0, 1.0, 0.0, ""),
    ("morf", "Durata del passaggio", 0.0, 10.0, 2.0, "s"),
    ("amp", "Altezza del rilievo", 0.0, 3.0, 1.35, ""),
    ("fr", "Frequenza", 0.2, 4.0, 0.95, ""),
    ("ruv", "Ruvidità", 0.0, 1.5, 0.05, ""),
    ("tor", "Torsione", 0.0, 2.0, 0.2, ""),
    ("picc", "Conche / picchi", -1.0, 1.0, 0.0, ""),
    ("gty", "Tipo di grana", 0.0, 3.0, 0.0, "gty"),
    ("gra", "Profondità della grana", 0.0, 3.0, 1.0, ""),
    ("gdm", "Dimensione della grana", 0.2, 5.0, 1.0, ""),
    ("gst", "Stiramento della grana", 0.25, 8.0, 1.5, ""),
    ("gan", "Direzione dello stiramento", -90.0, 90.0, 0.0, "°"),
    ("gfi", "Grana fine", 0.0, 1.0, 0.45, ""),
    ("lin", "Linee sulla superficie", 0.0, 1.0, 0.0, ""),
    ("ldir", "Linee · Disegno", 0.0, 3.0, 0.0, "ldir"),
    ("lnn", "Linee · Densità", 1.0, 60.0, 14.0, ""),
    ("lsp", "Linee · Spessore", 0.03, 0.95, 0.3, ""),
    ("laz", "Direzione della luce", -180.0, 180.0, 8.0, "°"),
    ("lel", "Altezza della luce", 2.0, 89.0, 16.0, "°"),
    ("lor", "Luce che gira", -60.0, 60.0, 0.0, "°/s"),
    ("dif", "Luce diffusa", 0.0, 3.0, 1.25, ""),
    ("sci", "Scintille", 0.0, 4.0, 1.0, ""),
    ("niti", "Nitidezza delle scintille", 0.0, 1.0, 0.5, ""),
    ("omb", "Ombre portate", 0.0, 1.0, 0.6, ""),
    ("lu2", "Seconda luce", 0.0, 3.0, 0.0, ""),
    ("az2", "Direzione seconda luce", -180.0, 180.0, 150.0, "°"),
    ("inte", "Intensità", 0.1, 3.0, 1.0, ""),
    ("neb", "Nebbia", 0.0, 1.0, 0.05, ""),
    ("ava", "Avanzamento (− si allontana)", -3.0, 3.0, -0.45, ""),
    ("der", "Deriva laterale", -3.0, 3.0, 0.08, ""),
    ("evo", "Evoluzione della forma", 0.0, 3.0, 0.3, ""),
    ("yaw", "Camera · Angolo orizzontale", -180.0, 180.0, 0.0, "°"),
    ("pit", "Camera · Angolo verticale", 4.0, 89.0, 38.0, "°"),
    ("rol", "Camera · Inclinazione", -180.0, 180.0, 0.0, "°"),
    ("dist", "Camera · Distanza", 0.4, 12.0, 3.6, ""),
    ("fov", "Camera · Apertura", 15.0, 110.0, 46.0, "°"),
    ("orb", "Camera · Orbita automatica", -60.0, 60.0, 0.0, "°/s"),
    ("gir", "Camera · Rollio automatico", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Camera che vaga", 0.0, 1.0, 0.15, ""),
    ("sep", "Separazione RGB", 0.0, 60.0, 8.0, "px"),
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
    ("bluf", "Blur · Distanza a fuoco", 0.3, 3.0, 1.0, ""),
    ("sfu", "RGB · Sbavatura (col blur acceso)", 0.0, 1.0, 1.0, ""),
    ("morb", "Blur · Grana morbida", 0.0, 1.0, 0.5, ""),
    ("scia", "Scia", 0.0, 0.99, 0.0, ""),
    ("sciaz", "Zoom della scia", 0.94, 1.06, 1.0, "3"),
    ("sciar", "Rotazione della scia", -3.0, 3.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.08, ""),
    ("nucleo", "Nucleo chiaro", 0.0, 1.0, 0.1, ""),
    ("cre", "Colore · Colore per altezza", 0.0, 1.0, 0.3, ""),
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
    ("dbass", "Audio bassi · Agisce su", 0.0, 24.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 24.0, 3.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 24.0, 5.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 24.0, 4.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 3.0, 1.0, "res"),
];
pub const TARGETS: [&str; 25] = ["Nessuno", "Altezza del rilievo", "Velocità", "Spettro nel rilievo", "Onda d’urto", "Scintille", "Profondità della grana", "Intensità", "Direzione della luce", "Altezza della luce", "Seconda luce", "Linee sulla superficie", "Separazione RGB", "Mosh", "Torsione", "Fusione con B", "Zoom camera", "Rotazione camera", "Scossa camera", "Bagliore", "Scia", "Rotazione tinta", "Inversione colore", "Mix palette A / B", "Blur"];
pub const FORME: [&str; 7] = ["Colline", "Dune", "Creste affilate", "Crateri", "Pieghe", "Interferenze", "Terrazze"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "tgt" => &TARGETS,
        "ldir" => &["Orizzontali", "Verticali", "Griglia", "Curve di livello"],
        "forma" => &FORME,
        "gty" => &["Scaglie", "Roccia", "Fibre", "Carta stropicciata"],
        "blut" => &["Uniforme", "Direzionale", "Zoom"],
        "inv" => &["Nessuna", "Negativo", "Tinta complementare", "Solo luce"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta", "4K pieno"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "rilievo",
    title: "Tessuto Rilievo",
    note: "Il rilievo lo disegna il motore. L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale e qualità.",
    par: &RILIEVO,
    scelte,
    cols: &["Luce", "Conche", "Scintille", "Seconda luce", "Fondo"],
    col_a: &["#bcb8b4", "#6c7480", "#f6f8ff", "#b01420", "#000000"],
    col_b: &["#46f0e2", "#14807e", "#a8fff4", "#c00c18", "#000000"],
    testi: &[],
    fissi: &["speed", "onb", "onm"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Riparti", Act::Cmd("restart")),
        ("Casuale tutto", Act::Caso(|o| caso(o, None, true))),
        ("Casuale stessa forma", Act::Caso(|o| caso(o, Some(forma(o)), false))),
        ("Forma successiva", Act::Metti(|o| json!({ "forma": (forma(o) + 1) % FORME.len() }))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Taglio di camera", Act::Metti(|_| taglio())),
        ("Camera davanti", Act::Metti(|_| json!({ "yaw": 0.0, "pit": 38.0, "rol": 0.0, "dist": 3.6, "dritta": true }))),
        ("Onda d'urto", Act::Cmd("onda")),
    ],
    palettes,
    pal_random,
    builtin,
    file: "rilievo-preset.json",
    format: "Gaia-Rilievo-1",
};

fn forma(o: &Value) -> usize {
    (o["forma"].as_f64().unwrap_or(0.0).max(0.0) as usize).min(FORME.len() - 1)
}

fn taglio() -> Value {
    json!({ "yaw": r(-60.0, 60.0).round(), "pit": r(10.0, 60.0).round(), "rol": r(-25.0, 25.0).round(), "dist": (r(1.8, 5.0) * 100.0).round() / 100.0, "taglio": true })
}

/// "Casuale" della pagina: parte da un preset a caso della stessa forma e lo cambia
fn caso(ora: &Value, fo: Option<usize>, pal: bool) -> Value {
    let q = |x: f64| rnd() < x;
    let se = |p: f64, a: f64, b: f64| if q(p) { r(a, b) } else { 0.0 };
    let ri = |a: f64, b: f64| r(a, b).round();
    let a_caso = |n: usize| ((rnd() * n as f64) as usize).min(n - 1);
    let (blur, mosh) = (ora["onb"].as_f64() == Some(1.0), ora["onm"].as_f64() == Some(1.0));
    let fo = fo.unwrap_or_else(|| a_caso(FORME.len()));
    let fab: Vec<_> = builtin().into_iter().filter(|p| forma(&p.1) == fo).collect();
    let base = &fab[a_caso(fab.len())].1;
    let mut o: std::collections::HashMap<&str, f64> = RILIEVO
        .iter()
        // restano quelli di adesso: inversione, passaggio, palette (mix e dissolvenza), velocita', spunte, audio, qualita'
        .filter(|f| !["inv", "invq", "morf", "mix", "dis2", "speed", "onb", "onm", "res"].contains(&f.0) && !f.1.starts_with("Audio"))
        .map(|f| (f.0, base[f.0].as_f64().unwrap_or(f.4)))
        .collect();
    let (d_ruv, d_gty, d_lin) = (o["ruv"], o["gty"], o["lin"]);
    for (j, ks) in [(0.45, &["fr", "evo", "gra", "gdm", "gst"][..]), (0.3, &["amp", "sci", "dif"][..]), (0.25, &["dist"][..])] {
        for k in ks {
            let f = RILIEVO.iter().find(|f| f.0 == *k).unwrap();
            let v = o.get_mut(k).unwrap();
            *v = (*v * r(-j, j).exp()).clamp(f.2, f.3);
        }
    }
    let gst = o["gst"];
    let gra = o["gra"];
    let mut set = |k: &'static str, v: f64| {
        o.insert(k, v);
    };
    set("forma", fo as f64);
    set("fus", se(0.25, 0.15, 0.55));
    set("formaB", ((fo + 1 + a_caso(FORME.len() - 1)) % FORME.len()) as f64);
    set("tor", se(0.6, 0.0, 0.9));
    set("ruv", if q(0.5) { r(0.0, 0.35) } else { d_ruv });
    set("picc", se(0.3, -0.5, 0.5));
    let gty = if q(0.55) { d_gty } else { ri(0.0, 3.0) };
    set("gty", gty);
    set("gst", if gty == 2.0 { gst.min(2.0) } else { gst });
    set("gfi", r(0.1, 0.9));
    set("gan", if q(0.4) { ri(-70.0, 70.0) } else { 0.0 });
    set("laz", ri(-45.0, 45.0));
    set("lel", ri(9.0, 28.0));
    set("niti", r(0.25, 0.75));
    set("omb", r(0.3, 0.9));
    set("lu2", se(0.25, 0.4, 1.3));
    let az2 = ri(100.0, 250.0);
    set("az2", if az2 > 180.0 { az2 - 360.0 } else { az2 });
    set("lor", se(0.15, -12.0, 12.0));
    set("yaw", ri(-60.0, 60.0));
    set("pit", ri(16.0, 54.0));
    set("rol", if q(0.25) { ri(-18.0, 18.0) } else { 0.0 });
    set("fov", ri(34.0, 68.0));
    // le interferenze stanno ferme e cambiano solo forma
    set("ava", if fo == 5 { 0.0 } else { r(-0.7, 0.5) });
    set("der", if fo == 5 { 0.0 } else { r(-0.25, 0.25) });
    set("vaga", r(0.05, 0.4));
    set("sep", if q(0.8) { r(2.0, 16.0) } else { r(16.0, 34.0) });
    set("sepv", r(0.2, 1.4));
    set("sepa", if q(0.6) { 90.0 } else { ri(-180.0, 180.0) });
    set("mos", if mosh { r(0.2, 0.75) } else { 0.0 });
    set("mosb", ri(8.0, 48.0));
    let blu = if blur { se(0.6, 2.0, 16.0) } else { 0.0 };
    set("blu", blu);
    set("blud", if blur && (blu == 0.0 || q(0.6)) { r(0.4, 1.8) } else { 0.0 });
    set("bluf", r(0.6, 1.5));
    set("blut", if q(0.6) { 0.0 } else { ri(1.0, 2.0) });
    set("blua", ri(-90.0, 90.0));
    set("scia", se(0.12, 0.5, 0.85));
    if d_lin == 0.0 && q(0.22) {
        set("lin", 1.0);
        set("ldir", ri(0.0, 3.0));
        set("lnn", r(7.0, 24.0));
        set("lsp", r(0.15, 0.45));
        set("dif", 2.0);
        set("gra", gra * 0.5);
    }
    let mut m: Map<String, Value> = RILIEVO.iter().filter_map(|f| Some((f.0.to_string(), json!((o.get(f.0)?.clamp(f.2, f.3) * 1000.0).round() / 1000.0)))).collect();
    if pal {
        m.insert("col".into(), json!(pal_random()));
    }
    Value::Object(m)
}

/// le palette della pagina: luce, conche, scintille, seconda luce, fondo
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Bianco", p(["#bcb8b4", "#6c7480", "#f6f8ff", "#b01420", "#000000"])),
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
    vec![hsl(h, 1.0, 0.54), hsl(h + r(40.0, 200.0), 0.9, 0.27), hsl(h + r(25.0, 140.0), 1.0, 0.55), hsl(h + r(140.0, 260.0), 1.0, 0.5), "#000000".into()]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Controluce", json!({})),
        ("Alba lontana", json!({"pit": 15, "dist": 3.4, "fov": 38, "amp": 1.15, "lel": 9, "neb": 0.09, "ava": -0.3, "vaga": 0.1, "col": ["#d8b8a0", "#705048", "#fff0d8", "#0060ff", "#000000"]})),
        ("Metallo liquido", json!({"ruv": 0, "tor": 0.7, "gra": 0.22, "gst": 3, "fr": 0.9, "sci": 0.55, "niti": 0.72, "dif": 0.4, "lel": 24, "sep": 12, "evo": 0.45})),
        ("Dune", json!({"forma": 1, "fr": 0.8, "amp": 0.9, "gra": 0.65, "gst": 5, "gdm": 0.8, "lel": 11, "laz": -25, "pit": 24, "sep": 4, "ava": 0.3, "evo": 0.18, "col": ["#ffa050", "#7a2008", "#ffe0a0", "#0050ff", "#000000"]})),
        ("Creste blu", json!({"forma": 2, "fr": 0.75, "amp": 1.1, "ruv": 0.3, "gty": 1, "gra": 1.2, "pit": 30, "lel": 20, "col": ["#5090ff", "#1020a0", "#d0f0ff", "#ff2040", "#000004"]})),
        ("Crateri", json!({"forma": 3, "fr": 0.85, "amp": 0.8, "gty": 1, "gra": 0.9, "lel": 15, "laz": 28, "pit": 42, "ava": -0.25, "evo": 0.12})),
        ("Pieghe di seta", json!({"forma": 4, "amp": 0.75, "fr": 0.8, "gra": 0.35, "gst": 6, "gfi": 0.7, "sci": 0.45, "niti": 0.6, "dif": 0.8, "lel": 18, "pit": 40, "sep": 9, "evo": 0.35, "ava": -0.15, "col": ["#ff1430", "#600010", "#ff6040", "#1030ff", "#000000"]})),
        ("Interferenze", json!({"forma": 5, "amp": 0.5, "fr": 1, "gra": 0.6, "ava": 0, "der": 0, "evo": 0.7, "pit": 36, "lel": 18, "sep": 10})),
        ("Terrazze", json!({"forma": 6, "amp": 1.1, "fr": 0.8, "gra": 0.7, "gty": 3, "ruv": 0.05, "lel": 18, "pit": 38, "evo": 0.15, "sep": 5})),
        ("Rilievo a linee", json!({"lin": 1, "lnn": 15, "lsp": 0.24, "gra": 0.45, "dif": 2.2, "sci": 1.1, "lel": 24, "sep": 5, "pit": 30})),
        ("Curve di livello", json!({"forma": 0, "lin": 1, "ldir": 3, "lnn": 13, "lsp": 0.3, "gra": 0.3, "dif": 2.4, "lel": 32, "pit": 48, "sep": 6, "ruv": 0.2, "col": ["#46f0e2", "#2ab8b0", "#ff2a3c", "#a00c14", "#000000"], "sci": 0.6})),
        ("Due luci RGB", json!({"lu2": 1.3, "az2": 165, "laz": -30, "lel": 16, "sep": 14, "col": ["#ff0030", "#700020", "#ffd000", "#0040ff", "#000000"]})),
        ("Mosh", json!({"mos": 0.55, "mosb": 20, "sep": 22, "sepv": 1.6, "evo": 0.7, "ava": -0.9, "tor": 0.5, "bag": 0.15})),
        ("Carta nera", json!({"forma": 4, "gty": 3, "gra": 1.7, "gdm": 2.6, "gst": 1, "gfi": 0.2, "amp": 0.5, "sci": 0.5, "lel": 20, "pit": 52, "sep": 3, "ava": -0.1, "evo": 0.12})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 14, (p.palettes)().len()), (true, 22));
        let v = p.get("Dune").unwrap();
        assert_eq!((v["forma"].as_f64(), v["gst"].as_f64(), v["laz"].as_f64(), v["amp"].as_f64()), (Some(1.0), Some(5.0), Some(-25.0), Some(0.9)));
        assert_eq!((v["col"][3].as_str(), v["col"].as_array().unwrap().len()), (Some("#0050ff"), 5));
        for k in ["speed", "onb", "onm", "res", "dkick", "dis2"] {
            assert!(v.get(k).is_none(), "{k}");
        }
        for i in 0..350 {
            // stessa forma e stessi colori; blur e mosh spenti: il casuale non li mette
            let fo = i % 7;
            let a = caso(&json!({ "onb": 0, "onm": 0 }), Some(fo), false);
            assert_eq!((forma(&a), a["mos"].as_f64(), a["blu"].as_f64(), a["blud"].as_f64()), (fo, Some(0.0), Some(0.0), Some(0.0)));
            assert!(a.get("col").is_none() && a.get("inv").is_none() && a.get("morf").is_none() && forma(&json!({ "forma": a["formaB"] })) != fo);
            assert!(fo != 5 || a["ava"].as_f64() == Some(0.0));
            assert!(a["gty"].as_f64() != Some(2.0) || a["gst"].as_f64().unwrap() <= 2.0);
            let b = caso(&json!({ "onb": 1, "onm": 1 }), None, true);
            assert!(b["mos"].as_f64().unwrap() >= 0.2 && b["blu"].as_f64().unwrap() + b["blud"].as_f64().unwrap() > 0.0);
            assert_eq!(b["col"].as_array().unwrap().len(), 5);
        }
        let k = |key: &str| RILIEVO.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("forma"), 1.0), p.text(k("ldir"), 3.0), p.text(k("dkick"), 4.0), p.text(k("pit"), 38.0)), (FORME[1].into(), "Curve di livello".into(), "Onda d’urto".into(), "38°".into()));
    }
}
