//! Cellule (24/12/2026): il generatore "cellule" del motore (video-engine/src/cellule.rs, pagina
//! "Tessuto Cellule v2"). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.
//!
//! Blur e mosh: nella pagina una spunta dice se entrano nel casuale. Qui ci entrano se sono accesi
//! (quantita' sopra zero) quando si preme Casuale.

use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const CELLULE: [Par; 86] = [
    ("forma", "Generatore", 0.0, 6.0, 0.0, "forma"),
    ("formaB", "Generatore B", 0.0, 6.0, 2.0, "forma"),
    ("fus", "Fusione con B", 0.0, 1.0, 0.12, ""),
    ("morf", "Durata del passaggio", 0.0, 10.0, 2.0, "s"),
    ("cel", "Dimensione delle masse", 0.2, 4.0, 0.8, ""),
    ("ruv", "Ruvidità", 0.0, 1.5, 0.45, ""),
    ("amp", "Spinta del flusso", 0.0, 3.0, 1.0, ""),
    ("mor", "Morbidezza del flusso", 0.0, 1.0, 0.3, ""),
    ("mem", "Memoria", 1.0, 40.0, 9.0, "s"),
    ("nit", "Nitidezza dei filamenti", 0.0, 1.0, 0.8, ""),
    ("tw", "Torsione", -2.0, 2.0, 0.0, ""),
    ("dis", "Turbolenza", 0.0, 2.0, 0.15, ""),
    ("gocr", "Gocce · Gocce al secondo", 0.0, 8.0, 0.3, ""),
    ("gocd", "Gocce · Dimensione delle gocce", 0.02, 0.6, 0.16, ""),
    ("gocv", "Gocce · Tempo di apertura", 0.2, 8.0, 2.4, "s"),
    ("gocc", "Gocce · Stacco di colore", 0.0, 1.0, 0.45, ""),
    ("bor", "Materia · Bordi scuri", 0.0, 1.0, 0.85, ""),
    ("bsp", "Materia · Spessore dei bordi", 0.3, 8.0, 2.2, ""),
    ("bgr", "Materia · Bordi sgranati", 0.0, 4.0, 0.7, ""),
    ("celq", "Materia · Dischi traslucidi", 0.0, 1.0, 0.3, ""),
    ("vela", "Materia · Velature", 0.0, 1.0, 0.35, ""),
    ("vene", "Materia · Venature", 0.0, 1.0, 0.3, ""),
    ("venes", "Materia · Finezza delle venature", 5.0, 80.0, 26.0, ""),
    ("ril", "Materia · Rilievo", 0.0, 2.0, 0.15, ""),
    ("tes", "Tessuto · Quantità", 0.0, 1.0, 0.85, ""),
    ("tesd", "Tessuto · Dimensione delle cellule", 0.2, 4.0, 1.0, ""),
    ("tesm", "Tessuto · Membrane", 0.0, 1.0, 0.8, ""),
    ("tesw", "Tessuto · Spessore delle membrane", 0.02, 0.6, 0.13, ""),
    ("tesv", "Tessuto · Volume delle cellule", 0.0, 1.5, 0.7, ""),
    ("nuc", "Tessuto · Nuclei", 0.0, 1.0, 0.6, ""),
    ("tesc", "Tessuto · Colore diverso per cellula", 0.0, 1.0, 0.4, ""),
    ("vol", "Luce · Volume delle masse", 0.0, 1.5, 0.8, ""),
    ("vola", "Luce · Ampiezza del volume", 0.5, 8.0, 3.0, ""),
    ("luz", "Luce · Direzione della luce", -180.0, 180.0, 125.0, "°"),
    ("luc", "Luce · Lucido", 0.0, 1.0, 0.3, ""),
    ("iso", "Curve · Curve", 0.0, 1.0, 0.0, ""),
    ("isn", "Curve · Numero di curve", 2.0, 60.0, 16.0, "n"),
    ("iss", "Curve · Spessore delle curve", 0.4, 8.0, 1.4, ""),
    ("riem", "Curve · Riempimento", 0.0, 1.0, 1.0, ""),
    ("speed", "Velocità generale", 0.0, 3.0, 0.9, ""),
    ("evo", "Evoluzione dei colori", 0.0, 3.0, 0.7, ""),
    ("der", "Deriva", 0.0, 1.0, 0.12, ""),
    ("dera", "Direzione della deriva", -180.0, 180.0, -35.0, "°"),
    ("zoom", "Vista · Zoom", 0.4, 6.0, 1.08, ""),
    ("rol", "Vista · Inclinazione", -180.0, 180.0, 0.0, "°"),
    ("panx", "Vista · Sposta in orizzontale", -1.0, 1.0, 0.0, ""),
    ("pany", "Vista · Sposta in verticale", -1.0, 1.0, 0.0, ""),
    ("gir", "Vista · Rollio automatico", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Vista · Vista che vaga", 0.0, 1.0, 0.15, ""),
    ("copie", "Vista · Spicchi a raggiera", 1.0, 12.0, 1.0, "n"),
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
    ("sciaz", "Zoom della scia", 0.94, 1.06, 1.004, "3"),
    ("sciar", "Rotazione della scia", -3.0, 3.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.06, ""),
    ("inte", "Intensità", 0.1, 3.0, 1.05, ""),
    ("mis", "Colore · Miscela", 0.0, 2.0, 0.0, "mis"),
    ("stac", "Colore · Stacco dei colori", 0.0, 1.0, 0.5, ""),
    ("ban", "Colore · Numero di bande", 1.0, 12.0, 3.0, ""),
    ("inv", "Colore · Inversione", 0.0, 3.0, 0.0, "inv"),
    ("invq", "Colore · Quantità inversione", 0.0, 1.0, 1.0, ""),
    ("sat", "Colore · Saturazione", 0.0, 2.0, 1.1, ""),
    ("contr", "Colore · Contrasto", 0.5, 2.0, 1.05, ""),
    ("lum", "Colore · Luminosità", 0.2, 1.5, 1.0, ""),
    ("lim", "Colore · Limite dei bianchi", 0.0, 1.0, 0.22, ""),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 60.0, 0.0, ""),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza tra palette", 0.0, 10.0, 0.6, "s"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 27.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 27.0, 11.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 27.0, 6.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 27.0, 4.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 2.0, 1.0, "res"),
];
pub const FORME: [&str; 7] = ["Celle", "Bolle", "Vortici", "Marmo", "Gocce", "Dita", "Correnti"];
pub const TARGETS: [&str; 28] = ["Nessuno", "Spinta del flusso", "Velocità", "Nuova goccia", "Onda d’urto", "Torsione", "Turbolenza", "Bordi scuri", "Velature", "Rilievo", "Curve di livello", "Spettro nelle celle", "Intensità", "Zoom", "Rotazione della vista", "Scossa", "Bagliore", "Scia", "Rotazione tinta", "Inversione colore", "Mix palette A / B", "Fusione con B", "Membrane", "Nuclei che pulsano", "Volume delle masse", "Separazione RGB", "Mosh", "Blur"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "forma" => &FORME,
        "tgt" => &TARGETS,
        "mis" => &["Quattro colori", "Bande", "Spettro completo"],
        "inv" => &["Nessuna", "Negativo", "Tinta complementare", "Solo luce"],
        "blut" => &["Uniforme", "Direzionale", "Zoom"],
        "res" => &["Leggera", "Normale", "Alta (pesante a 4K)"],
        _ => &[],
    }
}
const COL_A: [&str; 5] = ["#ff00dc", "#ff0012", "#4a0cff", "#00ff3c", "#000000"];
const COL_B: [&str; 5] = ["#0050ff", "#00e0c0", "#6a00ff", "#ff0060", "#000006"];

pub static PAGINA: Pagina = Pagina {
    key: "cellule",
    title: "Tessuto Cellule",
    note: "Il tessuto lo simula il motore. L'audio è quello scelto in Audio; i preset non toccano audio, velocità generale e qualità.",
    par: &CELLULE,
    scelte,
    cols: &["Uno", "Due", "Tre", "Quattro", "Bordi"],
    col_a: &COL_A,
    col_b: &COL_B,
    testi: &[],
    fissi: &["speed"],
    dis: "dis2",
    vecchi: &[("tes", 0.0), ("vol", 0.0), ("luc", 0.0)],
    act: &[
        ("Riparti", Act::Cmd("restart")),
        ("Goccia", Act::Cmd("goccia")),
        ("Onda d'urto", Act::Cmd("onda")),
        ("Casuale tutto", Act::Caso(|o| caso(o, (rnd() * 7.0) as usize, true))),
        ("Casuale stessa forma", Act::Caso(|o| caso(o, o["forma"].as_f64().unwrap_or(0.0) as usize, false))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Forma successiva", Act::Metti(|o| json!({ "forma": ((o["forma"].as_f64().unwrap_or(0.0) as usize + 1) % 7) as f64 }))),
        ("Cambia inquadratura", Act::Metti(|_| taglio())),
        ("Vista al centro", Act::Metti(|_| json!({ "zoom": 1.08, "rol": 0.0, "panx": 0.0, "pany": 0.0, "taglio": true }))),
    ],
    palettes,
    pal_random,
    builtin,
    file: "cellule-preset.json",
    format: "Gaia-Cellule-1",
};

fn d2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
fn taglio() -> Value {
    let zoom = d2(r(1.05, 2.6));
    let l = 0.5 - 0.5 / zoom;
    json!({ "zoom": zoom, "rol": r(-40.0, 40.0).round(), "panx": d2(r(-l, l) * 16.0 / 9.0), "pany": d2(r(-l, l)), "taglio": true })
}

/// "Casuale" della pagina: parte da un preset della stessa forma e lo muove
fn caso(ora: &Value, forma: usize, pal: bool) -> Value {
    let q = |x: f64| rnd() < x;
    let un = |a: &[f64]| a[((rnd() * a.len() as f64) as usize).min(a.len() - 1)];
    let fam: Vec<Value> = builtin().into_iter().map(|b| b.1).filter(|b| b["forma"].as_f64().unwrap_or(0.0) as usize == forma).collect();
    let b = fam[((rnd() * fam.len() as f64) as usize).min(fam.len() - 1)].clone();
    let par = |k: &str| CELLULE.iter().find(|f| f.0 == k).unwrap();
    let d = |k: &str| b[k].as_f64().unwrap_or(par(k).4);
    let vero = |k: &str| ora[k].as_f64().unwrap_or(0.0) > 0.0;
    let mut o = Map::new();
    for f in PAGINA.par.iter() {
        // restano quelli di adesso: inversione, durata del passaggio, palette (mix e dissolvenza)
        if !["inv", "invq", "morf", "mix", "dis2", "speed", "res"].contains(&f.0) && !f.1.starts_with("Audio") {
            o.insert(f.0.into(), json!(d(f.0)));
        }
    }
    let mut set = |k: &str, v: f64| {
        let f = par(k);
        o.insert(k.into(), json!((v.clamp(f.2, f.3) * 1000.0).round() / 1000.0));
    };
    for (j, ks) in [(0.6, &["cel", "evo", "mem"][..]), (0.4, &["amp", "gocd", "gocv"]), (0.8, &["gocr", "bsp"])] {
        for k in ks {
            set(k, d(k) * r(-j, j).exp());
        }
    }
    set("ruv", r(0.05, 0.9));
    set("mor", (d("mor") + r(-0.2, 0.25)).clamp(0.05, 0.8));
    set("nit", r(0.4, 1.0));
    let altre: Vec<f64> = [0.0, 1.0, 2.0, 3.0, 5.0, 6.0].into_iter().filter(|k| *k as usize != forma).collect();
    set("formaB", un(&altre));
    set("fus", if q(0.5) { r(0.1, 0.45) } else { 0.0 });
    set("dis", if q(0.5) { r(0.1, 0.6) } else { 0.0 });
    set("tw", if q(0.2) { r(-0.7, 0.7) } else { 0.0 });
    set("gocc", r(0.2, 0.9));
    set("bor", if q(0.2) { r(0.0, 0.4) } else { r(0.5, 1.0) });
    set("bgr", r(0.0, 1.5));
    set("vela", r(0.1, 0.6));
    set("celq", if q(0.25) { 0.0 } else { r(0.2, 0.9) });
    set("vene", r(0.0, 0.6));
    set("venes", r(12.0, 50.0).round());
    set("ril", if q(0.35) { r(0.3, 1.3) } else { r(0.0, 0.2) });
    let curve = d("iso") > 0.0;
    if curve {
        set("isn", r(8.0, 40.0).round());
        set("iss", d("iss") * r(-0.4, 0.4).exp());
    } else if q(0.15) {
        set("iso", r(0.3, 0.9));
        set("isn", r(8.0, 30.0).round());
        set("riem", r(0.4, 1.0));
    }
    set("der", r(0.0, 0.4));
    set("dera", r(-180.0, 180.0).round());
    set("zoom", r(1.05, 1.5));
    set("copie", if q(0.12) { un(&[3.0, 4.0, 5.0, 6.0, 8.0]) } else { d("copie") });
    set("stac", r(0.2, 0.85));
    set("mis", if q(0.2) { 1.0 } else { 0.0 });
    set("ban", r(1.5, 5.0));
    set("scia", if q(0.12) { r(0.5, 0.85) } else { 0.0 });
    set("tes", if q(0.85) { r(0.45, 1.0) } else { 0.0 });
    set("tesd", r(0.45, 1.6));
    set("tesm", r(0.5, 1.0));
    set("tesw", r(0.07, 0.26));
    set("tesv", r(0.2, 1.2));
    set("nuc", if q(0.6) { r(0.4, 1.0) } else { 0.0 });
    set("tesc", r(0.1, 0.9));
    set("vol", r(0.3, 1.2));
    set("vola", r(1.5, 5.0));
    set("luz", r(40.0, 140.0).round());
    set("luc", if q(0.6) { r(0.1, 0.6) } else { 0.0 });
    if curve {
        for k in ["tes", "vol", "luc"] {
            set(k, 0.0);
        }
    }
    set("sep", if q(0.35) { r(2.0, 14.0) } else { 0.0 });
    set("sepv", r(0.2, 1.4));
    set("sepa", r(-180.0, 180.0).round());
    set("mos", if vero("mos") { r(0.2, 0.75) } else { 0.0 });
    set("mosb", r(8.0, 48.0).round());
    set("blu", if vero("blu") { r(2.0, 14.0) } else { 0.0 });
    set("blut", if q(0.6) { 0.0 } else { 1.0 + (rnd() * 2.0).floor().min(1.0) });
    set("blua", r(-90.0, 90.0).round());
    if forma == 4 {
        set("gocr", r(1.2, 5.0));
        set("gocd", r(0.08, 0.3));
    }
    set("forma", forma as f64);
    if pal {
        o.insert("col".into(), json!(pal_random()));
    }
    Value::Object(o)
}

/// le palette della pagina: nome, cinque colori (l'ultimo e' quello dei bordi)
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 5]| a.map(String::from).to_vec();
    vec![
        ("Feedback", p(["#ff00dc", "#ff0012", "#4a0cff", "#00ff3c", "#000000"])),
        ("Fredda", p(["#0050ff", "#00e0c0", "#6a00ff", "#ff0060", "#000006"])),
        ("Ciano e rosso", p(["#00c8d8", "#ff1428", "#063c5a", "#7a0010", "#000000"])),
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
        ("Cellule", json!({})),
        ("Epitelio", json!({"forma": 1, "fus": 0, "cel": 1.1, "tesd": 0.75, "tesw": 0.1, "nuc": 1, "tesc": 0.25, "tesv": 0.9, "vol": 0.5, "vela": 0.2, "mor": 0.4, "amp": 0.6, "celq": 0, "ruv": 0.3, "gocr": 0.15, "col": ["#ff2a6e", "#7a0a5a", "#ff7a3c", "#2a0a8c", "#0a0008"]})),
        ("Al microscopio", json!({"forma": 0, "cel": 0.7, "tesd": 1.1, "tesm": 1, "tesw": 0.18, "nuc": 1, "tesc": 0.6, "tesv": 0.5, "vol": 1, "vola": 4, "bsp": 3, "vela": 0.5, "celq": 0.5, "luc": 0.5, "zoom": 1.5, "col": ["#00d89a", "#0050ff", "#7a00ff", "#c8ff00", "#000408"]})),
        ("Muscolo", json!({"forma": 6, "fus": 0.2, "formaB": 2, "cel": 0.7, "tesd": 0.6, "tesw": 0.16, "nuc": 0.3, "tesc": 0.3, "tesv": 1, "mem": 12, "vol": 0.9, "vene": 0.6, "col": ["#ff1428", "#8c0014", "#ff5a1e", "#c80064", "#080000"]})),
        ("Cellule in mosh", json!({"mos": 0.5, "mosb": 22, "sep": 9, "sepv": 1.4, "cel": 0.7, "amp": 1.3, "nuc": 0.8, "col": ["#ff00a0", "#2a00ff", "#ff3c00", "#00e0c0", "#000000"]})),
        ("Cellule fredde", json!({"cel": 0.7, "evo": 0.5, "col": ["#1a10ff", "#00a0ff", "#7a00ff", "#00e070", "#000004"]})),
        ("Bolle", json!({"forma": 1, "tes": 0.35, "tesd": 0.6, "nuc": 0.2, "vol": 1.1, "luc": 0.6, "fus": 0, "cel": 0.85, "mor": 0.35, "amp": 0.8, "mem": 7, "gocr": 0.6, "gocd": 0.12, "vela": 0.6, "ril": 0.3, "dis": 0.05, "ruv": 0.3})),
        ("Vortici", json!({"forma": 2, "tes": 0.6, "tesd": 0.6, "fus": 0.2, "formaB": 0, "cel": 1.4, "amp": 1, "mor": 0.7, "mem": 8, "nit": 0.9, "ruv": 0.4, "celq": 0.35, "bor": 0.5, "vene": 0.35, "gocr": 0.15, "col": ["#ff5a00", "#ff0050", "#5a00a0", "#c8d400", "#050000"]})),
        ("Marmo", json!({"forma": 3, "tes": 0.25, "tesd": 0.45, "nuc": 0, "vol": 1, "inte": 0.85, "fus": 0, "cel": 1.5, "amp": 0.85, "mor": 0.8, "mem": 7, "nit": 0.8, "ruv": 0.4, "bor": 0.35, "bsp": 0.8, "celq": 0.2, "vela": 0.6, "vene": 0.3, "dis": 0.1, "gocr": 0.2, "col": ["#00ff78", "#0a4a50", "#3cff28", "#3a2060", "#000802"]})),
        ("Gocce", json!({"forma": 4, "tes": 0.5, "tesd": 0.55, "nuc": 0, "vol": 1, "luc": 0.5, "fus": 0, "gocr": 3, "gocd": 0.2, "gocv": 1.8, "gocc": 0.85, "cel": 1.6, "mem": 12, "ruv": 0.15, "evo": 0.3, "bor": 0.6, "bsp": 0.9, "vela": 0.35, "dis": 0.1})),
        ("Dita", json!({"forma": 5, "tes": 0.8, "tesd": 0.7, "fus": 0.15, "formaB": 0, "cel": 0.7, "amp": 1.2, "mor": 0.25, "mem": 10, "ruv": 0.6, "bor": 0.8, "ril": 0.35, "vene": 0.4, "gocr": 0.1, "col": ["#ff2400", "#ff00a0", "#6a0020", "#ffa000", "#050000"]})),
        ("Correnti", json!({"forma": 6, "tes": 0.4, "tesd": 0.5, "nuc": 0, "fus": 0.25, "formaB": 2, "cel": 0.9, "amp": 0.9, "mem": 14, "nit": 1, "mor": 0.3, "bor": 0.4, "vela": 0.6, "vene": 0.5, "dis": 0.25, "gocr": 0.3, "col": ["#ff7a00", "#ff0030", "#8a5a00", "#ff00c0", "#050100"]})),
        ("Vetrata", json!({"forma": 1, "tes": 0.9, "tesd": 1.6, "tesw": 0.12, "tesm": 1, "nuc": 0, "tesc": 1, "tesv": 0.25, "vol": 0.35, "fus": 0.3, "formaB": 0, "cel": 0.6, "amp": 1.1, "mem": 6, "ruv": 0.15, "mor": 0.45, "bor": 1, "bsp": 4.5, "bgr": 0, "vela": 0.35, "vene": 0.12, "ril": 0, "dis": 0, "gocr": 0.2, "stac": 0.85, "bag": 0.2})),
        ("Curve di livello", json!({"tes": 0, "vol": 0, "luc": 0, "iso": 1, "isn": 18, "iss": 2.2, "riem": 0, "bgr": 0, "bor": 0, "celq": 0, "vela": 0, "vene": 0, "ril": 0, "cel": 1.1, "ruv": 0.35, "mor": 0.4, "bag": 0.2, "dis": 0.05, "gocr": 0.5, "stac": 0.3})),
        ("Celle e curve", json!({"tes": 0.35, "nuc": 0, "iso": 0.7, "isn": 24, "iss": 1, "riem": 0.55, "bgr": 0, "cel": 1.2, "bor": 0.7, "col": ["#ff00a0", "#ff3c00", "#2a00c8", "#00d8c0", "#000000"]})),
        ("Rosone", json!({"forma": 3, "tes": 0.7, "tesd": 0.6, "copie": 6, "cel": 1.2, "mor": 0.7, "mem": 7, "gocr": 1, "gocd": 0.1, "gir": 3, "bor": 0.7, "zoom": 1.3})),
        ("Pelle in rilievo", json!({"forma": 5, "tesd": 0.5, "tesw": 0.2, "tesv": 1.3, "nuc": 0, "vol": 1.2, "luc": 0.6, "fus": 0.4, "formaB": 1, "cel": 0.9, "ril": 1.3, "vela": 0.7, "vene": 0.6, "bor": 0.6, "ruv": 0.6, "gocr": 0.3, "stac": 0.25, "col": ["#ff0a1e", "#c80046", "#5a0078", "#ff5a00", "#000000"]})),
        ("Lento e largo", json!({"tesd": 0.55, "cel": 1.8, "evo": 0.3, "amp": 0.7, "mem": 16, "ruv": 0.6, "vela": 0.65, "mor": 0.45, "gocr": 0.12, "gocd": 0.35, "gocv": 6, "der": 0.05})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 18, (p.palettes)().len()), (true, 23));
        let v = p.get("Vortici").unwrap();
        assert_eq!((v["forma"].as_f64(), v["cel"].as_f64(), v["amp"].as_f64(), v["tesm"].as_f64()), (Some(2.0), Some(1.4), Some(1.0), Some(0.8)));
        assert!(v.get("speed").is_none() && v.get("res").is_none() && v.get("dkick").is_none() && v.get("dis2").is_none());
        // il casuale tiene la forma; blur e mosh ci entrano solo se sono accesi
        for _ in 0..100 {
            let a = caso(&json!({ "blu": 0, "mos": 0.3 }), 4, false);
            assert_eq!((a["forma"].as_f64(), a["blu"].as_f64()), (Some(4.0), Some(0.0)));
            assert!(a["mos"].as_f64().unwrap() >= 0.2 && a["gocr"].as_f64().unwrap() >= 1.2);
            assert!(a.get("col").is_none() && a.get("inv").is_none());
        }
        let k = |key: &str| CELLULE.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("forma"), 3.0), p.text(k("dkick"), 4.0), p.text(k("isn"), 16.0)), ("Marmo".into(), "Onda d’urto".into(), "16".into()));
    }
}
