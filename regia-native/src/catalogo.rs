//! Catalogo di quello che la Regia sa fare (29/12/2026, docs/catalogo-gaia.md): generatori coi loro cursori e
//! limiti, look pronti (generatore + preset, tutti i valori), palette, effetti di canale e di programma,
//! transizioni, fusioni, animazioni del testo. Lo leggono la Plancia e Gaia: i preset restano scritti una
//! volta sola, nei sorgenti della Regia.
//!
//!   gaia-regia --catalogo plancia/catalogo/regia.json
//!
//! Il test `file_allineato` fallisce se il file del repo non e' quello che esce da qui.

use serde_json::{json, Map, Value};

use crate::mixer::*;
use crate::pagina::{Act, PAGINE, PAL_ACT};

/// "Décollage SU/P" -> "decollage-su-p": parte dell'id di un look, stabile
fn slug(s: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        let c = match c { 'à' | 'á' | 'â' => 'a', 'è' | 'é' | 'ê' => 'e', 'ì' | 'í' => 'i', 'ò' | 'ó' | 'ô' => 'o', 'ù' | 'ú' => 'u', c => c };
        if c.is_ascii_alphanumeric() { o.push(c); } else if !o.is_empty() && !o.ends_with('-') { o.push('-'); }
    }
    o.trim_end_matches('-').to_string()
}

fn look(g: &str, nome: &str, campo: &str, valori: Value) -> Value {
    json!({ "id": format!("{g}/{}", slug(nome)), "gen": g, "nome": nome, "campo": campo, "valori": valori })
}

fn par(k: &str, n: &str, min: f64, max: f64, def: f64, unita: &str, scelte: &[&str]) -> Value {
    let mut o = json!({ "k": k, "nome": n, "min": min, "max": max, "base": def });
    if !scelte.is_empty() { o["scelte"] = json!(scelte); } else if !unita.is_empty() { o["unita"] = json!(unita); }
    o
}

pub fn completo() -> Value {
    let (mut gens, mut looks) = (Vec::new(), Vec::new());
    for (key, nome) in GENS {
        let mut g = json!({ "key": key, "nome": nome });
        if let Some(p) = PAGINE.iter().find(|p| p.key == key) {
            g["tipo"] = json!("tessuto");
            g["campo"] = json!(key);
            g["par"] = p.par.iter().map(|f| par(f.0, f.1, f.2, f.3, f.4, f.5, (p.scelte)(f.5))).collect();
            g["colori"] = json!(p.cols);
            g["palette"] = (p.palettes)().into_iter().map(|(n, c)| json!({ "nome": n, "colori": c })).collect();
            g["comandi"] = p.act.iter().map(|(n, a)| json!({ "nome": n, "cmd": if let Act::Cmd(c) = a { Some(*c) } else { None } })).chain(PAL_ACT.iter().map(|n| json!({ "nome": format!("Palette · {n}"), "cmd": null }))).collect();
            looks.extend((p.builtin)().iter().map(|(n, v)| look(key, n, key, p.full(v))));
        } else {
            match key {
                "tessuto" => {
                    g["tipo"] = json!("tessuto");
                    g["campo"] = json!("tes");
                    g["par"] = TES.iter().map(|f| par(f.0, f.1, f.2, f.3, f.4, f.5, match f.5 { "tgt" => &TES_TGT, "tex" => &TES_TEX, _ => &[] })).collect();
                    for (n, v) in TES_PRE {
                        // come mixer.rs tes_preset: i valori iniziali, poi quelli del preset; audio e qualita' restano fuori
                        let mut o: Map<String, Value> = TES.iter().filter(|f| !tes_fisso(f.0)).map(|f| (f.0.to_string(), json!(f.4))).collect();
                        o.insert("gran".into(), json!(TES_GRAN));
                        o.extend(v.iter().map(|(k, x)| (k.to_string(), json!(x))));
                        looks.push(look(key, n, "tes", Value::Object(o)));
                    }
                }
                "spectra" => {
                    g["tipo"] = json!("analisi");
                    g["campo"] = json!("spx");
                    g["par"] = SPX.iter().map(|f| par(f.0, f.1, f.2, f.3, f.4, f.5, if f.5 == "pal" { &SPX_PAL } else { &[] })).collect();
                    for (v, n) in SPX_VIEWS {
                        looks.push(look(key, n, "spx", json!({ "view": v, "pal": 0, "log": true, "gain": 1.2, "speed": 2, "labels": false })));
                    }
                }
                "corde" => {
                    g["tipo"] = json!("base");
                    g["campo"] = json!("cde");
                    g["par"] = CDE.iter().map(|f| par(f.0, f.1, f.2, f.3, f.4, f.5, if f.5 == "pal" { &CDE_PAL } else { &[] })).collect();
                    for (n, m) in CDE_MIX.iter().filter(|m| ["proiezione", "live", "libero"].contains(&m.1)) {
                        looks.push(look(key, n, "cde", json!({ "mix": m })));
                    }
                }
                "creste" => {
                    g["tipo"] = json!("base");
                    g["campo"] = json!("crs");
                    g["par"] = CRS.iter().map(|f| par(f.0, f.1, f.2, f.3, f.4, f.5, match f.5 { "shape" => &CRS_SHAPES, "seq" => &CRS_SEQ, "pxmode" => &CRS_PX, "pxsrc" => &CRS_PXSRC, _ => &[] })).collect();
                    for n in crate::crs_preset::pronti() {
                        looks.push(look(key, n, "crs", crate::crs_preset::get(n).unwrap()));
                    }
                }
                _ => {
                    let servizio = ["testcard", "solid", "black"].contains(&key);
                    g["tipo"] = json!(if servizio { "servizio" } else { "base" });
                    looks.push(look(key, "Base", "", json!({})));
                }
            }
        }
        gens.push(g);
    }
    let coppie = |l: &[(&str, &str)]| -> Value { l.iter().map(|x| json!({ "k": x.0, "nome": x.1 })).collect() };
    json!({
        "v": 1,
        "generatori": gens,
        "look": looks,
        "effetti": FX.iter().map(|f| par(f.0, f.1, f.2, f.3, f.4, f.5, match f.5 { "dsty" => &["Kinect", "Linee", "Punti"], "smode" => &["Anaglifo rosso/ciano", "Affiancato"], _ => &[] })).collect::<Vec<_>>(),
        "programma": PROG.iter().map(|f| par(f.0, f.1, f.2, f.3, f.4, "", &[])).collect::<Vec<_>>(),
        "reattivita": { "bersagli": coppie(&ATGT), "bande": coppie(&ABANDS) },
        "transizioni": coppie(&TRANS),
        "fusioni": coppie(&BLENDS),
        "riempimenti": coppie(&FITS),
        "testo": {
            "caratteri": TFONTS, "animazioni": coppie(&TANIM), "sfondi": coppie(&TBG),
            "stili": text_presets().into_iter().map(|(n, v)| json!({ "nome": n, "valori": v })).collect::<Vec<_>>(),
        },
    })
}

/// look da mettere in una clip della timeline (campo "look": id, nome, k = parametri del generatore, v = valori)
/// per la sorgente `src`: quelli pronti del catalogo, poi i preset salvati su questo PC
pub fn per_clip(src: &str) -> Vec<Value> {
    static PRONTI: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let c = PRONTI.get_or_init(|| completo()["look"].take());
    let mut v: Vec<Value> = c.as_array().unwrap().iter().filter(|l| l["gen"] == src && l["campo"] != "")
        .map(|l| json!({ "id": l["id"], "nome": l["nome"], "k": l["campo"], "v": l["valori"] })).collect();
    let miei: Vec<(String, Option<Value>)> = if src == "creste" {
        crate::crs_preset::names().into_iter().filter(|n| !crate::crs_preset::is_builtin(n)).map(|n| { let x = crate::crs_preset::get(&n); (n, x) }).collect()
    } else if let Some(p) = PAGINE.iter().find(|p| p.key == src) {
        p.names().into_iter().filter(|n| !p.is_builtin(n)).map(|n| { let x = p.get(&n); (n, x) }).collect()
    } else { vec![] };
    v.extend(miei.into_iter().filter_map(|(n, x)| Some(json!({ "nome": n, "k": campo(src)?, "v": x? }))));
    v
}
/// chiave dei parametri di un generatore; None = non ne ha
pub fn campo(src: &str) -> Option<&'static str> {
    match src { "tessuto" => Some("tes"), "spectra" => Some("spx"), "corde" => Some("cde"), "creste" => Some("crs"), _ => PAGINE.iter().find(|p| p.key == src).map(|p| p.key) }
}

/// il file: una voce per riga, si legge e si confronta
pub fn testo() -> String {
    let v = completo();
    let mut s = String::from("{\n");
    let o = v.as_object().unwrap();
    for (i, (k, x)) in o.iter().enumerate() {
        match x.as_array() {
            Some(a) => {
                s += &format!("\"{k}\": [\n");
                s += &a.iter().map(|y| y.to_string()).collect::<Vec<_>>().join(",\n");
                s += "\n]";
            }
            None => s += &format!("\"{k}\": {x}"),
        }
        s += if i + 1 < o.len() { ",\n" } else { "\n" };
    }
    s + "}\n"
}

pub fn scrivi(file: &str) -> std::io::Result<()> {
    std::fs::write(file, testo())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_unici_e_valori_nei_limiti() {
        let v = completo();
        let looks = v["look"].as_array().unwrap();
        let mut ids: Vec<&str> = looks.iter().map(|l| l["id"].as_str().unwrap()).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "due look con lo stesso id");
        for g in v["generatori"].as_array().unwrap() {
            assert!(gaia_link::regia::GENS.contains(&g["key"].as_str().unwrap()));
            assert!(looks.iter().any(|l| l["gen"] == g["key"]), "{} senza look", g["key"]);
        }
        for l in looks {
            let g = v["generatori"].as_array().unwrap().iter().find(|g| g["key"] == l["gen"]).unwrap();
            for (k, x) in l["valori"].as_object().unwrap() {
                let (Some(x), Some(p)) = (x.as_f64(), g["par"].as_array().and_then(|p| p.iter().find(|p| p["k"] == k.as_str()))) else { continue };
                assert!(x >= p["min"].as_f64().unwrap() - 1e-9 && x <= p["max"].as_f64().unwrap() + 1e-9, "{} {k}={x}", l["id"]);
            }
        }
    }

    #[test]
    fn look_per_le_clip() {
        let v = completo();
        for g in v["generatori"].as_array().unwrap() {
            let k = g["key"].as_str().unwrap();
            assert_eq!(campo(k), g["campo"].as_str(), "{k}");
            let l = per_clip(k);
            assert_eq!(l.is_empty(), campo(k).is_none(), "{k}");
            assert!(l.iter().all(|x| x["k"] == campo(k).unwrap() && x["v"].is_object()));
        }
        assert!(per_clip("m:clip.mp4").is_empty());
    }

    #[test]
    fn file_allineato() {
        let f = concat!(env!("CARGO_MANIFEST_DIR"), "/../plancia/catalogo/regia.json");
        let c: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        assert!(c == serde_json::from_str::<Value>(&testo()).unwrap(), "catalogo vecchio: gaia-regia --catalogo plancia/catalogo/regia.json");
    }
}
