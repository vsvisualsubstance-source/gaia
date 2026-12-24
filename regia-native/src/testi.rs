//! Testi (24/12/2026): il generatore "testi" del motore (video-engine/src/testi.rs, pagina
//! "Tessuto Testi v2"). Tabella, palette, preset e casuali della pagina; il resto e' in pagina.rs.
//!
//! Le frasi, le parole e il file del carattere sono del canale: si salvano nel set, mai nei preset.
//! La spunta Mosh della pagina e' "Datamosh · Acceso": spenta, resta spenta anche con preset e casuali.

use crate::pagina::{hsl, r, rnd, Act, Pagina, Par};
use serde_json::{json, Map, Value};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita'
pub const TESTI: [Par; 92] = [
    ("mie", "Testi · Quota di frasi mie", 0.0, 1.0, 0.2, ""),
    ("miec", "Testi · Corpo delle frasi mie", 0.3, 6.0, 1.0, ""),
    ("voc", "Testi · Testo generato", 0.0, 4.0, 0.0, "voc"),
    ("font", "Testi · Carattere", 0.0, 6.0, 1.0, "font"),
    ("camb", "Testi · Cambio dei testi", 0.0, 3.0, 0.3, ""),
    ("scr", "Testi · Scrittura a macchina", 0.0, 1.0, 0.0, ""),
    ("glit", "Testi · Caratteri impazziti", 0.0, 1.0, 0.02, ""),
    ("forma", "Generatore", 0.0, 8.0, 0.0, "forma"),
    ("morf", "Durata del passaggio", 0.0, 10.0, 1.5, "s"),
    ("n", "Numero di righe", 2.0, 800.0, 170.0, "n"),
    ("car", "Caratteri per riga", 4.0, 96.0, 40.0, "n"),
    ("prof", "Profondità", 0.5, 20.0, 9.0, ""),
    ("larg", "Larghezza", 0.2, 3.0, 1.0, ""),
    ("vuoto", "Vuoto al centro", 0.0, 1.5, 0.35, ""),
    ("mur", "Testi sulle pareti", 0.0, 1.0, 0.25, ""),
    ("vert", "Quota di colonne verticali", 0.0, 1.0, 0.45, ""),
    ("scor", "Righe che scorrono di lato", 0.0, 1.0, 0.0, ""),
    ("colo", "Colonne del listato", 1.0, 8.0, 2.0, "n"),
    ("lati", "Lati del tunnel (0 tondo)", 0.0, 8.0, 0.0, "n"),
    ("par", "Testo sdraiato", 0.0, 1.0, 0.6, ""),
    ("onda", "Onda", 0.0, 3.0, 0.3, ""),
    ("tors", "Torsione", -3.0, 3.0, 0.0, ""),
    ("corpo", "Carattere · Corpo del testo", 0.1, 8.0, 1.0, ""),
    ("cvar", "Carattere · Corpi diversi", 0.0, 1.0, 0.3, ""),
    ("cond", "Carattere · Larghezza dei caratteri", 0.3, 2.5, 1.0, ""),
    ("condv", "Carattere · Condensato in verticale", 0.3, 1.5, 0.75, ""),
    ("trk", "Carattere · Spaziatura", 0.6, 4.0, 1.0, ""),
    ("peso", "Carattere · Peso", -0.5, 1.0, 0.0, ""),
    ("gras", "Carattere · Righe in grassetto", 0.0, 1.0, 0.12, ""),
    ("cont", "Carattere · Solo contorno", 0.0, 1.0, 0.0, ""),
    ("barr", "Carattere · Righe barrate", 0.0, 1.0, 0.0, ""),
    ("evid", "Carattere · Righe evidenziate", 0.0, 1.0, 0.0, ""),
    ("gig", "Carattere · Righe giganti", 0.0, 0.5, 0.04, ""),
    ("gigx", "Carattere · Corpo delle giganti", 1.0, 14.0, 4.0, ""),
    ("gigl", "Carattere · Luce delle giganti", 0.0, 1.0, 0.3, ""),
    ("speed", "Velocità generale", 0.0, 3.0, 0.9, ""),
    ("vel", "Velocità dei testi", -4.0, 4.0, 1.0, ""),
    ("vvar", "Velocità diverse", 0.0, 1.0, 0.6, ""),
    ("evo", "Evoluzione della forma", 0.0, 3.0, 0.5, ""),
    ("onm", "Datamosh · Acceso", 0.0, 1.0, 1.0, "sino"),
    ("mosh", "Datamosh · Quantità", 0.0, 1.0, 0.25, ""),
    ("moshc", "Datamosh · Colore in ritardo", 0.0, 1.0, 0.4, ""),
    ("moshb", "Datamosh · Dimensione dei blocchi", 6.0, 160.0, 26.0, "n"),
    ("moshv", "Datamosh · Trascinamento", 0.0, 4.0, 1.2, ""),
    ("moshr", "Datamosh · Ripulitura dei blocchi", 0.05, 12.0, 1.2, ""),
    ("moshd", "Datamosh · Durata dei residui", 0.8, 1.0, 0.985, "3"),
    ("tagm", "Tagli · Tipo di taglio", 0.0, 2.0, 0.0, "tagm"),
    ("tag", "Tagli · Spostamento", 0.0, 1.0, 0.0, ""),
    ("tagn", "Tagli · Numero di tagli", 2.0, 80.0, 14.0, "n"),
    ("tagv", "Tagli · Cambi al secondo", 0.0, 20.0, 3.0, ""),
    ("spec", "Tagli · Riquadri specchiati", 0.0, 1.0, 0.0, ""),
    ("specz", "Tagli · Zoom dei riquadri", 1.0, 6.0, 2.4, ""),
    ("yaw", "Camera · Angolo orizzontale", -180.0, 180.0, 0.0, "°"),
    ("pit", "Camera · Angolo verticale", -89.0, 89.0, 0.0, "°"),
    ("rol", "Camera · Inclinazione", -180.0, 180.0, 0.0, "°"),
    ("dist", "Camera · Distanza", 0.2, 12.0, 2.6, ""),
    ("fov", "Camera · Apertura", 15.0, 120.0, 50.0, "°"),
    ("orb", "Camera · Orbita automatica", -60.0, 60.0, 0.0, "°/s"),
    ("gir", "Camera · Rollio automatico", -60.0, 60.0, 0.0, "°/s"),
    ("vaga", "Camera · Camera che vaga", 0.0, 1.0, 0.15, ""),
    ("fuoco", "Camera · Distanza di fuoco", 0.2, 12.0, 2.6, ""),
    ("sfoc", "Camera · Sfocatura di profondità", 0.0, 2.0, 0.15, ""),
    ("scia", "Scia", 0.0, 0.99, 0.0, ""),
    ("sciaz", "Zoom della scia", 0.94, 1.06, 0.985, "3"),
    ("sciar", "Rotazione della scia", -3.0, 3.0, 0.0, ""),
    ("bag", "Bagliore", 0.0, 2.0, 0.2, ""),
    ("nucleo", "Nucleo chiaro", 0.0, 1.0, 0.1, ""),
    ("inte", "Intensità", 0.1, 3.0, 1.0, ""),
    ("lvar", "Luci diverse", 0.0, 1.0, 0.35, ""),
    ("neb", "Nebbia", 0.0, 2.0, 0.15, ""),
    ("filo", "Filetti di fondo", 0.0, 1.0, 0.0, ""),
    ("freno", "Freno alle aree chiare", 0.0, 2.0, 1.0, ""),
    ("cmod", "Colore · Colore dei testi", 0.0, 3.0, 0.0, "cmod"),
    ("tvar", "Colore · Tinte diverse per riga", 0.0, 1.0, 0.0, ""),
    ("inv", "Colore · Inversione", 0.0, 3.0, 0.0, "inv"),
    ("invq", "Colore · Quantità inversione", 0.0, 1.0, 1.0, ""),
    ("sat", "Colore · Saturazione", 0.0, 2.0, 1.1, ""),
    ("contr", "Colore · Contrasto", 0.5, 2.0, 1.0, ""),
    ("lum", "Colore · Luminosità", 0.2, 1.5, 1.0, ""),
    ("tinta", "Colore · Rotazione tinta", 0.0, 360.0, 0.0, "°"),
    ("giro", "Colore · Giro tinta automatico", 0.0, 90.0, 0.0, "°/s"),
    ("mix", "Palette · Mix A / B", 0.0, 1.0, 0.0, ""),
    ("dis2", "Palette · Dissolvenza tra palette", 0.0, 10.0, 0.6, "s"),
    ("dbass", "Audio bassi · Agisce su", 0.0, 23.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 23.0, 15.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 23.0, 6.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 23.0, 16.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 2.0, 1.0, "res"),
];
pub const FORME: [&str; 9] = ["Flux", "Trama", "Listato", "Cascata", "Tunnel di testo", "Globo", "Onda", "Eco gigante", "Vortice"];
pub const TARGETS: [&str; 24] = ["Nessuno", "Corpo del testo", "Velocità", "Peso del carattere", "Intensità", "Frasi mie più grandi", "Caratteri impazziti", "Datamosh", "Tagli", "Riquadri specchiati", "Righe barrate", "Righe evidenziate", "Solo contorno", "Spaziatura", "Onda", "Spettro nei caratteri", "Zoom camera", "Rotazione camera", "Scossa camera", "Bagliore", "Scia", "Rotazione tinta", "Inversione colore", "Mix palette A / B"];
fn scelte(u: &str) -> &'static [&'static str] {
    match u {
        "forma" => &FORME,
        "tgt" => &TARGETS,
        "voc" => &["Listato di codice", "Parole di codice", "Numeri", "Binario", "Le mie parole mescolate"],
        "font" => &["Courier", "Menlo", "Menlo nero", "Helvetica", "Helvetica nero", "Times", "Font caricato"],
        "tagm" => &["Righe", "Colonne", "Quadrati"],
        "cmod" => &["Sintassi", "Per riga", "Per profondità", "Un solo colore"],
        "inv" => &["Nessuna", "Negativo", "Tinta complementare", "Solo luce"],
        "sino" => &["No", "Sì"],
        "res" => &["Leggera", "Normale", "Alta (4K pieno)"],
        _ => &[],
    }
}

pub static PAGINA: Pagina = Pagina {
    key: "testi",
    title: "Tessuto Testi",
    note: "Le lettere le disegna il motore. L'audio è quello scelto in Audio; i preset non toccano frasi, audio, velocità generale, qualità e l'interruttore del datamosh.",
    par: &TESTI,
    scelte,
    cols: &["Testo", "Chiave", "Funzioni", "Segni", "Mie", "Fondo"],
    col_a: &["#d6f5d0", "#a868ff", "#3c7cff", "#ff8a1e", "#46ff1e", "#000000"],
    col_b: &["#14e6a0", "#58d860", "#ffe100", "#ff2a1e", "#e8f4ff", "#000000"],
    testi: &[
        ("frasi", "Is it a dream?\nlook, breath, think\nfeel free.\nhave no regrets.\nis this reality?\nAm I awake?\ndeeper and deeper,\nfeel feel feel"),
        ("parole", "while for if let const return break switch void time x y z dx dy noise hash node signal buffer stream frame cache clock index field"),
        ("file", ""),
    ],
    fissi: &["speed", "onm"],
    dis: "dis2",
    vecchi: &[],
    act: &[
        ("Riparti", Act::Cmd("restart")),
        ("Testi nuovi", Act::Cmd("nuovi")),
        ("Ripulisci il mosh", Act::Cmd("pulisci")),
        ("Casuale tutto", Act::Caso(|o| caso(o, (rnd() * 9.0) as usize, true))),
        ("Casuale stessa forma", Act::Caso(|o| caso(o, forma(o), false))),
        ("Inverti colori", Act::Cmd("invert")),
        ("Forma successiva", Act::Metti(|o| successiva((forma(o) + 1) % 9))),
        ("Taglio di camera", Act::Metti(|_| taglio())),
        ("Camera davanti", Act::Metti(|_| json!({ "yaw": 0.0, "pit": 0.0, "rol": 0.0, "dist": 2.6, "fuoco": 2.6, "taglio": true }))),
    ],
    palettes,
    pal_random,
    builtin,
    file: "testi-preset.json",
    format: "Gaia-Testi-1",
};

fn forma(o: &Value) -> usize {
    o["forma"].as_f64().unwrap_or(0.0) as usize
}
/// il primo preset della forma, coi colori di adesso
fn successiva(f: usize) -> Value {
    let b = builtin().into_iter().map(|b| b.1).find(|b| forma(b) == f).unwrap_or(Value::Null);
    let mut o = PAGINA.full(&b);
    if let Some(m) = o.as_object_mut() {
        m.remove("col");
        m.remove("colB");
    }
    o
}
fn taglio() -> Value {
    let dist = (r(1.8, 3.4) * 100.0).round() / 100.0;
    json!({ "yaw": r(-60.0, 60.0).round(), "pit": r(-25.0, 45.0).round(), "rol": r(-25.0, 25.0).round(), "dist": dist, "fuoco": dist, "taglio": true })
}

/// "Casuale" della pagina: parte da un preset della stessa forma e lo muove
fn caso(ora: &Value, f: usize, pal: bool) -> Value {
    let q = |x: f64| rnd() < x;
    let se = |p: f64, a: f64, b: f64, no: f64| if q(p) { r(a, b) } else { no };
    let ri = |a: f64, b: f64| r(a, b).round();
    let un = |a: &[f64]| a[((rnd() * a.len() as f64) as usize).min(a.len() - 1)];
    let fam: Vec<Value> = builtin().into_iter().map(|b| b.1).filter(|b| forma(b) == f).collect();
    let b = fam[((rnd() * fam.len() as f64) as usize).min(fam.len() - 1)].clone();
    let par = |k: &str| TESTI.iter().find(|f| f.0 == k).unwrap();
    let d = |k: &str| b[k].as_f64().unwrap_or(par(k).4);
    let mosh = ora["onm"].as_f64() != Some(0.0);
    let mut o = Map::new();
    for f in TESTI.iter() {
        // restano quelli di adesso: inversione, durata del passaggio, palette (mix e dissolvenza)
        if !["inv", "invq", "morf", "mix", "dis2", "speed", "onm", "res"].contains(&f.0) && !f.1.starts_with("Audio") {
            o.insert(f.0.into(), json!(d(f.0)));
        }
    }
    let mut set = |k: &str, v: f64| {
        let f = par(k);
        o.insert(k.into(), json!((v.clamp(f.2, f.3) * 1000.0).round() / 1000.0));
    };
    set("font", if ora["font"].as_f64() == Some(6.0) { 6.0 } else if q(0.6) { un(&[0.0, 1.0, 2.0]) } else { un(&[3.0, 4.0, 5.0]) });
    for (j, ks) in [(0.4, &["evo", "prof", "n"][..]), (0.3, &["corpo", "car"]), (0.15, &["dist"])] {
        for k in ks {
            let v = d(k) * r(-j, j).exp();
            set(k, if ["n", "car"].contains(k) { v.round() } else { v });
        }
    }
    set("vel", d("vel") * r(-0.4, 0.4).exp() * if q(0.15) { -1.0 } else { 1.0 });
    set("voc", if q(0.5) { d("voc") } else { ri(0.0, 4.0) });
    set("mie", if f == 7 { 1.0 } else { r(0.1, 1.0) });
    let miec = if matches!(f, 4 | 5 | 6 | 8) { 1.0 } else { r(0.9, 2.0) };
    set("miec", miec);
    set("camb", if f == 7 { r(0.3, 1.0) } else { r(0.0, 0.6) });
    set("scr", se(0.2, 0.2, 0.7, 0.0));
    set("glit", se(0.3, 0.02, 0.2, 0.01));
    set("trk", se(0.25, 0.85, 1.8, 1.0));
    set("cond", se(0.3, 0.6, 1.5, 1.0));
    set("peso", r(-0.1, 0.35));
    set("cont", if q(if f == 7 { 0.7 } else { 0.12 }) { 1.0 } else { 0.0 });
    set("gras", r(0.0, 0.3));
    set("barr", se(0.3, 0.05, 0.3, 0.0));
    set("evid", se(0.2, 0.02, 0.12, 0.0));
    set("lvar", r(0.1, 0.8));
    let cmod = if q(0.12) { 3.0 } else { ri(0.0, 2.0) };
    set("cmod", cmod);
    set("tvar", se(0.2, 0.05, 0.4, 0.0));
    set("giro", se(0.35, 5.0, 40.0, 0.0));
    let quanto = if mosh { r(0.08, 0.6) } else { 0.0 };
    set("mosh", quanto);
    set("moshc", if mosh { se(0.6, 0.2, 0.9, 0.0) } else { 0.0 });
    set("moshb", ri(12.0, 80.0));
    set("moshv", r(0.6, 2.5));
    set("moshr", r(0.4, 3.0));
    set("moshd", r(0.96, 0.998));
    set("tag", se(0.25, 0.08, 0.4, 0.0));
    set("tagm", ri(0.0, 2.0));
    set("tagn", ri(5.0, 36.0));
    set("tagv", r(0.5, 6.0));
    set("spec", se(0.2, 0.1, 0.4, 0.0));
    set("specz", r(1.5, 4.0));
    set("scia", se(0.2, 0.6, 0.92, 0.0));
    set("filo", se(0.2, 0.2, 0.5, 0.0));
    match f {
        0 => {
            set("miec", miec.min(1.4));
            set("corpo", (d("corpo") * r(-0.3, 0.3).exp()).min(1.25));
            if cmod == 3.0 {
                set("cmod", 1.0);
            }
            set("mur", if q(0.4) { r(0.5, 1.0) } else { r(0.0, 0.4) });
            set("vuoto", r(0.0, 0.8));
            set("gig", r(0.0, 0.08));
            set("cvar", r(0.0, 0.8));
            set("fov", ri(45.0, 95.0));
        }
        1 => {
            set("vert", r(0.0, 1.0));
            set("scor", r(0.0, 1.0));
            set("gig", se(0.5, 0.02, 0.12, 0.0));
            set("cvar", se(0.5, 0.0, 0.8, 0.0));
            let prof = if q(0.5) { 0.5 } else { r(2.0, 6.0) };
            set("prof", prof);
            set("orb", if prof > 1.0 { r(-8.0, 8.0) } else { 0.0 });
        }
        2 => {
            let colo = ri(1.0, 4.0);
            set("colo", colo);
            set("corpo", 1.15 * 2.0 / colo.max(2.0));
            set("n", ri(50.0, 120.0));
            set("miec", miec.min(1.3));
            set("gig", r(0.0, 0.12));
        }
        3 => {
            let car = ri(26.0, 60.0);
            set("n", ri(80.0, 280.0));
            set("car", car);
            set("corpo", 0.8 * 44.0 / car);
        }
        4 => {
            let lati = un(&[0.0, 0.0, 3.0, 4.0, 4.0, 6.0]);
            set("lati", lati);
            set("par", r(0.0, 1.0));
            set("tors", se(0.5, -0.4, 0.4, 0.0));
            set("onda", if lati > 0.0 { 0.0 } else { r(0.0, 0.6) });
            set("gir", r(-6.0, 6.0));
            set("fov", ri(60.0, 100.0));
        }
        5 => {
            set("n", ri(16.0, 44.0));
            set("orb", r(6.0, 16.0) * if q(0.5) { 1.0 } else { -1.0 });
            set("onda", r(0.0, 0.8));
            set("tors", se(0.3, -1.0, 1.0, 0.0));
        }
        6 => {
            set("par", r(0.0, 1.0));
            set("onda", r(0.4, 1.8));
            set("pit", ri(6.0, 30.0));
            set("yaw", ri(-25.0, 25.0));
        }
        7 => {
            set("n", ri(8.0, 50.0));
            set("prof", r(2.0, 9.0));
            set("onda", r(0.2, 1.4));
            set("tors", r(-0.6, 0.6));
            set("cmod", 2.0);
            set("mosh", quanto * 0.6);
        }
        _ => {
            set("n", ri(40.0, 110.0));
            set("prof", r(0.0, 9.0));
            set("pit", ri(-10.0, 35.0));
        }
    }
    set("forma", f as f64);
    if pal {
        o.insert("col".into(), json!(pal_random()));
    }
    Value::Object(o)
}

/// le palette della pagina: testo, parole chiave, funzioni, segni, frasi mie, fondo
fn palettes() -> Vec<(&'static str, Vec<String>)> {
    let p = |a: [&str; 6]| a.map(String::from).to_vec();
    vec![
        ("Sintassi", p(["#d6f5d0", "#a868ff", "#3c7cff", "#ff8a1e", "#46ff1e", "#000000"])),
        ("Trama", p(["#14e6a0", "#58d860", "#ffe100", "#ff2a1e", "#e8f4ff", "#000000"])),
        ("Ciano e rosso", p(["#46f0e2", "#1a8a84", "#ff2a3c", "#a00c14", "#ffffff", "#000000"])),
        ("Verde fosforo", p(["#28e060", "#0c8038", "#a0ffb0", "#60ff20", "#d0ffe0", "#000000"])),
        ("Ambra", p(["#ffaa00", "#a05000", "#ffd860", "#ff5a00", "#fff0c0", "#000000"])),
        ("RGB", p(["#00ff00", "#0040ff", "#ff0000", "#ff0060", "#ffffff", "#000000"])),
        ("CMY", p(["#00ffff", "#ff00ff", "#ffff00", "#ff0080", "#ffffff", "#000000"])),
        ("Rosso", p(["#ff1010", "#800000", "#ff4020", "#ff0000", "#ffc0b0", "#000000"])),
        ("Blu", p(["#2050ff", "#0818a0", "#40a0ff", "#00d0ff", "#d0e4ff", "#000000"])),
        ("Magenta e ciano", p(["#ff20e0", "#8010a0", "#00f0ff", "#ff2070", "#ffffff", "#000000"])),
        ("Acido", p(["#c8ff00", "#4030ff", "#ff00a0", "#ff5a00", "#ffffff", "#000000"])),
        ("Magma", p(["#ff5a00", "#90101a", "#ffc000", "#ff2400", "#ffe8c0", "#040001"])),
        ("Abisso", p(["#00c8ff", "#1c44b4", "#40ffd0", "#3c50ff", "#ffffff", "#00020a"])),
        ("Corallo", p(["#ff5028", "#8a1490", "#ffb400", "#00aabe", "#ffffff", "#000000"])),
        ("Petrolio", p(["#00dc8c", "#126094", "#ffaa00", "#e600aa", "#ffffff", "#000204"])),
        ("Tramonto", p(["#ff1478", "#5018c0", "#ff8200", "#0070ff", "#ffe0a0", "#000000"])),
        ("Oro e notte", p(["#ffaa00", "#5038a0", "#ffe080", "#ff6400", "#ffffff", "#02000a"])),
        ("Carta", p(["#e8e4d8", "#8a8678", "#c8c0a8", "#b01420", "#ff3020", "#000000"])),
    ]
}
/// palette nuova a caso (palCaso della pagina)
fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    vec![hsl(h, 1.0, 0.54), hsl(h + r(40.0, 200.0), 0.9, 0.27), hsl(h + r(25.0, 140.0), 1.0, 0.55), hsl(h + r(140.0, 260.0), 1.0, 0.5), hsl(h + r(0.0, 360.0), 1.0, 0.8), "#000000".into()]
}

fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Flux", json!({})),
        ("Flux nelle pareti", json!({"mur": 1, "n": 260, "car": 60, "prof": 12, "vuoto": 0, "fov": 80, "dist": 1.6, "fuoco": 3, "vel": 1.4, "gig": 0.02, "camb": 0.1, "mosh": 0.15, "col": ["#00e0ff", "#2040ff", "#ffffff", "#ff0060", "#ffe600", "#000004"]})),
        ("Flux datamosh", json!({"n": 220, "vel": 1.6, "inte": 1.4, "lvar": 0.2, "mosh": 0.6, "moshc": 0.8, "moshb": 34, "moshv": 2, "moshr": 0.6, "moshd": 0.995, "giro": 35, "tvar": 0.2, "cmod": 1, "cvar": 0.6, "fov": 68, "mur": 0.15, "col": ["#14e6a0", "#58d860", "#ffe100", "#ff2a1e", "#e8f4ff", "#000000"]})),
        ("Trama", json!({"forma": 1, "n": 74, "car": 52, "mie": 0.16, "miec": 1.15, "voc": 1, "corpo": 0.92, "cvar": 0, "vert": 0.5, "condv": 0.6, "vel": 1, "camb": 0, "cmod": 1, "gras": 0.2, "giro": 24, "mosh": 0.12, "moshc": 0.6, "moshb": 20, "moshr": 0.8, "onda": 0, "gig": 0, "lvar": 0.15, "filo": 0.35, "vaga": 0, "sfoc": 0, "neb": 0, "prof": 0.5, "bag": 0.1, "colo": 8, "col": ["#14e6a0", "#58d860", "#ffe100", "#ff2a1e", "#e8f4ff", "#000000"]})),
        ("Trama in profondità", json!({"forma": 1, "n": 150, "car": 44, "voc": 1, "vert": 0.4, "condv": 0.65, "scor": 0.5, "prof": 5, "onda": 0.1, "corpo": 0.9, "cmod": 1, "orb": 5, "vaga": 0.5, "pit": 8, "giro": 12, "mosh": 0.1, "moshc": 0.4, "gig": 0.03, "sfoc": 0.4, "neb": 0.25, "col": ["#14e6a0", "#58d860", "#ffe100", "#ff2a1e", "#e8f4ff", "#000000"]})),
        ("Listato a due colonne", json!({"forma": 2, "n": 110, "car": 40, "font": 0, "mie": 0.2, "corpo": 1.12, "cvar": 0, "colo": 2, "vel": 1, "camb": 0, "gras": 0, "barr": 0.16, "gig": 0.06, "gigx": 2.6, "gigl": 0.2, "lvar": 0.75, "filo": 0.4, "vaga": 0, "sfoc": 0, "neb": 0, "prof": 0.5, "bag": 0.35, "mosh": 0.06, "moshc": 0, "spec": 0.12})),
        ("Cascata", json!({"forma": 3, "n": 170, "car": 44, "voc": 1, "mie": 0.35, "corpo": 0.8, "vel": 1.5, "glit": 0.05, "prof": 4, "neb": 0.3, "sfoc": 0.3, "mosh": 0.1, "moshc": 0.2, "gig": 0, "bag": 0.4, "cmod": 1, "camb": 0, "inte": 1.7, "lvar": 0.2, "col": ["#1ee070", "#12a858", "#60ffb0", "#b0ff40", "#ff2a3c", "#000000"]})),
        ("Tunnel di frasi", json!({"forma": 4, "mie": 1, "n": 46, "car": 60, "prof": 11, "larg": 1, "par": 0.85, "onda": 0.12, "vel": 0.8, "fov": 78, "dist": 1.2, "fuoco": 3, "corpo": 1.6, "cvar": 0, "gig": 0, "cmod": 1, "mosh": 0.08, "vaga": 0.1, "gir": 2, "camb": 0.05, "neb": 0.12, "col": ["#ff2ca0", "#3c50ff", "#00e0ff", "#ffaa00", "#ffe600", "#03020c"]})),
        ("Tunnel quadrato", json!({"forma": 4, "lati": 4, "mie": 0.3, "n": 60, "car": 72, "prof": 14, "larg": 1.15, "par": 1, "onda": 0, "tors": 0.12, "vel": 1, "fov": 82, "dist": 1, "fuoco": 2.5, "corpo": 1.5, "cvar": 0, "gig": 0, "voc": 1, "mosh": 0.05, "moshc": 0.3, "vaga": 0.06, "neb": 0.15, "camb": 0.1, "col": ["#46f0e2", "#1a6a80", "#ffffff", "#ff2a3c", "#ffe600", "#000000"]})),
        ("Globo di testo", json!({"forma": 5, "mie": 0.3, "n": 30, "car": 92, "corpo": 1.3, "cvar": 0, "larg": 1, "onda": 0.25, "dist": 2.5, "inte": 1.3, "orb": 8, "pit": 16, "gig": 0, "camb": 0.5, "neb": 0.35, "fuoco": 3, "sfoc": 0.4, "mosh": 0.08, "lvar": 0.3, "col": ["#ff5028", "#8c1450", "#ffb400", "#00aabe", "#ffffff", "#000000"]})),
        ("Onda di parole", json!({"forma": 6, "mie": 0.5, "n": 52, "car": 80, "corpo": 1.5, "cvar": 0, "par": 0.55, "onda": 1, "prof": 7, "vel": 0.6, "pit": 16, "dist": 2.4, "fov": 62, "fuoco": 3, "gig": 0, "camb": 0.05, "cmod": 2, "mosh": 0.08, "moshc": 0.2, "neb": 0.12, "col": ["#00c8ff", "#10309a", "#40ffd0", "#ff2ca0", "#ffffff", "#00020a"]})),
        ("Eco gigante", json!({"forma": 7, "mie": 1, "n": 26, "font": 4, "cont": 0.8, "peso": 0.05, "prof": 5, "onda": 0.7, "tors": 0.15, "camb": 0.5, "glit": 0, "gig": 0, "cvar": 0, "cmod": 2, "vaga": 0.12, "sfoc": 0.1, "neb": 0.1, "mosh": 0.2, "moshc": 0.2, "moshb": 48, "bag": 0.15, "inte": 0.9, "gras": 0, "lvar": 0, "col": ["#ff1478", "#3000a0", "#ff8200", "#0050c8", "#ff1478", "#000000"]})),
        ("Vortice", json!({"forma": 8, "mie": 0.4, "n": 70, "car": 40, "corpo": 1.1, "cvar": 0, "prof": 5, "vel": 0.8, "gig": 0, "camb": 0, "dist": 2.6, "fov": 60, "gir": 3, "neb": 0.12, "mosh": 0.1, "moshc": 0.3, "lvar": 0.3, "col": ["#c8ff00", "#1e9a50", "#ffe600", "#ff00a0", "#ffb000", "#000000"]})),
        ("Tagli e specchi", json!({"forma": 1, "n": 64, "car": 30, "vert": 0.2, "scor": 0.7, "onda": 0, "corpo": 1.25, "cvar": 0.6, "font": 2, "gig": 0.05, "gigx": 3.5, "gigl": 0.5, "tagm": 2, "tag": 0.35, "tagn": 18, "tagv": 4, "spec": 0.4, "cmod": 1, "mosh": 0.25, "moshb": 54, "moshc": 0.2, "col": ["#ff0020", "#2010ff", "#ff4000", "#00c8ff", "#ffe600", "#000000"]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_e_casuali_della_pagina() {
        let p = &PAGINA;
        assert_eq!((p.names().len() >= 14, (p.palettes)().len()), (true, 18));
        let v = p.get("Trama").unwrap();
        assert_eq!((v["forma"].as_f64(), v["n"].as_f64(), v["prof"].as_f64(), v["fov"].as_f64()), (Some(1.0), Some(74.0), Some(0.5), Some(50.0)));
        assert_eq!((v["col"][5].as_str(), v["col"].as_array().unwrap().len()), (Some("#000000"), 6));
        for k in ["speed", "onm", "res", "dkick", "dis2", "frasi", "file"] {
            assert!(v.get(k).is_none(), "{k}");
        }
        // il casuale tiene la forma; col datamosh spento non lo riaccende; il font caricato resta
        for f in 0..9 {
            for _ in 0..30 {
                let a = caso(&json!({ "onm": 0, "font": 6 }), f, false);
                assert_eq!((forma(&a), a["mosh"].as_f64(), a["moshc"].as_f64(), a["font"].as_f64()), (f, Some(0.0), Some(0.0), Some(6.0)));
                assert!(a.get("col").is_none() && a.get("inv").is_none() && a["n"].as_f64().unwrap().fract() == 0.0);
            }
            assert_eq!((forma(&successiva(f)), successiva(f).get("col")), (f, None));
        }
        let k = |key: &str| TESTI.iter().position(|f| f.0 == key).unwrap();
        assert_eq!((p.text(k("forma"), 5.0), p.text(k("dkick"), 16.0), p.text(k("onm"), 0.0)), ("Globo".into(), "Zoom camera".into(), "No".into()));
    }
}
