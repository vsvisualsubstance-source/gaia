//! Pannello Effetti a schede (27/12/2026): i cursori di una pagina Tessuto divisi in gruppi, come
//! nella pagina web, e i preferiti dell'utente. Un generatore nuovo va aggiunto qui (lo dicono i test).

use serde_json::{json, Value};
use std::path::PathBuf;

/// nome del gruppo e chiavi del motore
pub type Gruppo = (&'static str, &'static [&'static str]);
/// posizioni fisse prima dei gruppi della pagina
pub const PREFERITI: usize = 0;
pub const MODIFICATI: usize = 1;

// per ogni pagina: i gruppi della scheda Generatore, poi (_COL) la scheda Colori
const LINEE: &[Gruppo] = &[
    ("Forma", &["forma", "formaB", "fus", "morf", "amp", "fr", "ruv", "larg", "all", "tw", "dis", "sca", "copie"]),
    ("Terreno", &["pro", "tor", "picc"]),
    ("Griglie", &["gq", "gx", "gy", "gdim", "gpro", "gvar", "gcel", "gbor", "gvc", "gvol", "gprz", "gor", "gdis", "gspa", "grot"]),
    ("Linee", &["n", "punti", "passo", "spess", "prosp", "cro", "nasc", "trat", "tratl", "imp", "nodi"]),
    ("Luce", &["luc", "laz", "lel", "lor", "sci", "niti", "lu2", "az2"]),
    ("Movimento", &["speed", "vel", "evo", "vivo", "res"]),
    ("Camera", &["yaw", "pit", "rol", "dist", "fov", "mira", "orb", "gir", "vaga", "fuoco", "sfoc"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "onm", "mos", "mosb"]),
    ("Blur", &["onb", "blut", "blu", "blua", "sfu"]),
    ("Scia e luce", &["scia", "sciaz", "sciar", "bag", "nucleo", "inte", "coda", "neb"]),
];
const LINEE_COL: &[&str] = &["mix", "dis2", "cre", "sat", "contr", "lum", "tinta", "giro", "inv", "invq"];
const LAVA: &[Gruppo] = &[
    ("Movimento", &["vel", "spinta", "deriva", "derivax", "turb", "respiro", "res"]),
    ("Materia", &["rilievo", "scala", "allunga", "gonfia", "pieghe", "focolai", "grinze", "passo", "morbido"]),
    ("Texture", &["grana", "granadim", "fibra", "pelle"]),
    ("Particelle", &["pquant", "pdim", "pvel", "pint"]),
];
const LAVA_COL: &[&str] = &["mix", "dis", "inv", "invq", "sat", "contr", "lum", "tinta", "giro", "luce", "solchi", "lucido"];
const CELLULE: &[Gruppo] = &[
    ("Forma", &["forma", "formaB", "fus", "morf", "cel", "ruv", "amp", "mor", "mem", "nit", "tw", "dis"]),
    ("Gocce", &["gocr", "gocd", "gocv", "gocc"]),
    ("Materia", &["bor", "bsp", "bgr", "celq", "vela", "vene", "venes", "ril"]),
    ("Cellule del tessuto", &["tes", "tesd", "tesm", "tesw", "tesv", "nuc", "tesc"]),
    ("Volume e luce", &["vol", "vola", "luz", "luc"]),
    ("Curve di livello", &["iso", "isn", "iss", "riem"]),
    ("Movimento", &["speed", "evo", "der", "dera", "res"]),
    ("Vista", &["zoom", "rol", "panx", "pany", "gir", "vaga", "copie"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "mos", "mosb"]),
    ("Blur", &["blut", "blu", "blua", "sfu"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "inte"]),
];
const CELLULE_COL: &[&str] = &["mix", "dis2", "mis", "stac", "ban", "inv", "invq", "sat", "contr", "lum", "tinta", "giro"];
const TESTI: &[Gruppo] = &[
    ("Testi", &["mie", "miec", "voc", "font", "camb", "scr", "glit"]),
    ("Forma", &["forma", "morf", "n", "car", "prof", "larg", "vuoto", "mur", "vert", "scor", "colo", "lati", "par", "onda", "tors"]),
    ("Carattere", &["corpo", "cvar", "cond", "condv", "trk", "peso", "gras", "cont", "barr", "evid", "gig", "gigx", "gigl"]),
    ("Movimento", &["speed", "vel", "vvar", "evo", "res"]),
    ("Datamosh", &["onm", "mosh", "moshc", "moshb", "moshv", "moshr", "moshd"]),
    ("Tagli", &["tagm", "tag", "tagn", "tagv", "spec", "specz"]),
    ("Camera", &["yaw", "pit", "rol", "dist", "fov", "orb", "gir", "vaga", "fuoco", "sfoc"]),
    ("Scia e luce", &["scia", "sciaz", "sciar", "bag", "nucleo", "inte", "lvar", "neb", "filo", "freno"]),
];
const TESTI_COL: &[&str] = &["mix", "dis2", "cmod", "tvar", "inv", "invq", "sat", "contr", "lum", "tinta", "giro"];
const VELI: &[Gruppo] = &[
    ("Forma", &["forma", "formaB", "fus", "morf", "veli", "dv", "larg", "amp", "fr", "piega", "ruv", "all", "strap", "pizz", "tw", "dis", "copie"]),
    ("Materia", &["modo", "np", "n", "spess", "prosp", "irr", "buchi", "fsal", "luce", "imp", "scin"]),
    ("Movimento", &["speed", "evo", "vel", "onda", "res"]),
    ("Camera", &["yaw", "pit", "rol", "dist", "fov", "lat", "orb", "gir", "vaga", "fuoco", "sfoc"]),
    ("Mosh", &["mon", "mosh", "mbl", "mtr", "mdur", "mlab", "mrit"]),
    ("Scia e luce", &["scia", "sciaz", "sciar", "bag", "nucleo", "inte", "freno", "neb"]),
];
const VELI_COL: &[&str] = &["mix", "dis2", "cvar", "cmac", "csep", "cre", "inv", "invq", "sat", "contr", "lum", "tinta", "giro"];
const CORDE2: &[Gruppo] = &[
    ("Figura", &["forma", "morf", "hold", "fans", "lines", "ton", "lA", "lD", "lR"]),
    ("Corde", &["width", "white", "sfuc", "hue", "tondo", "laz", "sci", "tre", "passo", "som", "inte"]),
    ("Nodi", &["breath", "wave", "orbit", "wander", "spring", "burst", "grav", "snap"]),
    ("Linee", &["fan", "drift", "weave", "pluck", "pulse", "frame", "harp"]),
    ("Movimento e camera", &["speed", "rot", "tunnel", "twin", "deep", "stretch", "zoom", "yaw", "pit", "dist", "orb", "vaga", "neb", "spec", "res"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "onm", "mos", "mosb"]),
    ("Blur", &["onb", "blut", "blu", "blua", "blud", "bluf", "sfu"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "nucleo"]),
];
const CORDE2_COL: &[&str] = &["mix", "dis2", "inv", "invq", "sat", "contr", "lum", "tinta", "giro"];
const CRESTE2: &[Gruppo] = &[
    ("Forma", &["seme", "morf", "liv", "amp", "dis", "fr", "ruv", "det", "aff", "bor"]),
    ("Colore delle creste", &["flu", "ban", "sta", "gra0", "ondc", "neb", "net", "fase"]),
    ("Superficie", &["ril", "laz", "filo", "filos", "omb", "gra", "gdm", "gst", "lin", "ldir", "lnn", "lsp", "inte"]),
    ("Movimento", &["speed", "ava", "par", "mar", "evo", "res"]),
    ("Inquadratura", &["zoom", "px", "py", "rol", "gir", "vaga", "spec"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "onm", "mos", "mosb"]),
    ("Blur", &["onb", "blut", "blu", "blua", "blud", "bluf", "sfu"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "nucleo"]),
];
const CRESTE2_COL: &[&str] = &["mix", "dis2", "inv", "invq", "sat", "contr", "lum", "tinta", "giro"];
const RILIEVO: &[Gruppo] = &[
    ("Forma", &["forma", "formaB", "fus", "morf", "amp", "fr", "ruv", "tor", "picc"]),
    ("Superficie", &["gty", "gra", "gdm", "gst", "gan", "gfi", "lin", "ldir", "lnn", "lsp"]),
    ("Luce", &["laz", "lel", "lor", "dif", "sci", "niti", "omb", "lu2", "az2", "inte", "neb"]),
    ("Movimento", &["speed", "ava", "der", "evo", "res"]),
    ("Camera", &["yaw", "pit", "rol", "dist", "fov", "orb", "gir", "vaga"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "onm", "mos", "mosb"]),
    ("Blur", &["onb", "blut", "blu", "blua", "blud", "bluf", "sfu", "morb"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "nucleo"]),
];
const RILIEVO_COL: &[&str] = &["mix", "dis2", "cre", "inv", "invq", "sat", "contr", "lum", "tinta", "giro"];
/// scheda Audio: per ogni banda "agisce su" e quantita'
pub const AUDIO: [&str; 8] = ["dbass", "abass", "dmid", "amid", "dhigh", "ahigh", "dkick", "akick"];

pub fn di(key: &str) -> &'static [Gruppo] {
    match key {
        "lava" => LAVA,
        "cellule" => CELLULE,
        "testi" => TESTI,
        "veli" => VELI,
        "corde2" => CORDE2,
        "creste2" => CRESTE2,
        "rilievo" => RILIEVO,
        "linee" => LINEE,
        _ => &[],
    }
}
pub fn colori(key: &str) -> &'static [&'static str] {
    match key {
        "lava" => LAVA_COL,
        "cellule" => CELLULE_COL,
        "testi" => TESTI_COL,
        "veli" => VELI_COL,
        "corde2" => CORDE2_COL,
        "creste2" => CRESTE2_COL,
        "rilievo" => RILIEVO_COL,
        "linee" => LINEE_COL,
        _ => &[],
    }
}

/// "Griglie · Colonne" dentro il gruppo diventa "Colonne"; nei Preferiti resta intero
pub fn corto(label: &str) -> String {
    // "Mosh · Acceso" sta accanto a "Mosh": qui il nome serve intero
    let s = label.split_once(" · ").map_or(label, |x| if x.1 == "Acceso" { label } else { x.1 });
    let mut c = s.chars();
    c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// cursori della vista Modificati: quelli gia' mostrati restano al loro posto (non spariscono sotto
/// il mouse quando tornano al valore iniziale), i nuovi vanno in fondo
pub fn modificati(prima: &[usize], ora: &[usize]) -> Vec<usize> {
    let mut v = prima.to_vec();
    v.extend(ora.iter().filter(|k| !prima.contains(k)));
    v
}

// ---------- preferiti: chiave della pagina -> chiavi dei cursori ----------
fn path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("RegiaStandalone").join("preferiti.json")
}
pub fn leggi() -> Value {
    std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}
pub fn scrivi(v: &Value) -> Result<(), String> {
    let p = path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v).unwrap()).and_then(|_| std::fs::rename(&tmp, &p)).map_err(|e| e.to_string())
}
pub fn stelle(v: &Value, page: &str) -> Vec<String> {
    v[page].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}
/// mette o toglie la stella
pub fn stella(v: &mut Value, page: &str, key: &str) {
    let mut s = stelle(v, page);
    match s.iter().position(|x| x == key) {
        Some(i) => { s.remove(i); }
        None => s.push(key.into()),
    }
    v[page] = json!(s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ogni_cursore_sta_in_un_posto_solo() {
        for p in crate::pagina::PAGINE {
            let tutte: Vec<&str> = di(p.key).iter().flat_map(|g| g.1).chain(colori(p.key)).chain(&AUDIO).copied().collect();
            for f in p.par {
                assert_eq!(tutte.iter().filter(|k| **k == f.0).count(), 1, "{} {}", p.key, f.0);
            }
            assert_eq!(tutte.len(), p.par.len(), "{}", p.key);
        }
    }

    #[test]
    fn stelle_e_modificati() {
        let mut v = json!({});
        stella(&mut v, "linee", "amp");
        stella(&mut v, "linee", "fr");
        stella(&mut v, "linee", "amp");
        assert_eq!((stelle(&v, "linee"), stelle(&v, "lava")), (vec!["fr".to_string()], vec![]));
        assert_eq!(modificati(&[5, 2], &[2, 7]), vec![5, 2, 7]);
        assert_eq!((corto("Griglie · Colonne"), corto("Forma")), ("Colonne".into(), "Forma".into()));
    }
}
