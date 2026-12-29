//! Preset delle Creste (fase 2, 23/12): alcuni pronti e quelli salvati dall'utente in
//! %LOCALAPPDATA%\RegiaStandalone\creste-preset.json (uguali in Standalone e in modalita' progetto).
//! Si importano anche i file "Creste-1" esportati dalla pagina Creste Video (Esporta JSON).

use serde_json::{json, Map, Value};
use std::path::PathBuf;

use crate::mixer::CRS;

/// preset pronti: nome, parametri (sopra i valori iniziali)
fn builtin() -> Vec<(&'static str, Value)> {
    vec![
        ("Décollage SU/P", json!({ "shape": 7, "seed": 71 })),
        ("Creste al tramonto", json!({ "shape": 0, "seed": 71 })),
        ("Casuale a ogni loop", json!({ "shape": 6, "seed": 412, "seq": 2, "loop": 12 })),
        ("Nuvole in sequenza", json!({ "shape": 8, "seed": 71, "seq": 1, "every": 8 })),
        ("Sedimenti Duotone", json!({ "shape": 4, "seed": 9, "duo": 1, "mix": 1, "amp": 0.6 })),
        ("Polvere sui contorni", json!({ "px": 2, "pxsrc": 1, "count": 80, "pmove": 24 })),
        ("Pioggia di luci", json!({ "px": 1, "pxsrc": 2, "count": 60, "base": 0.6, "pxcol": 1 })),
    ]
}

/// i nomi dei soli preset pronti (catalogo.rs)
pub fn pronti() -> Vec<&'static str> {
    builtin().iter().map(|b| b.0).collect()
}

fn file() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let d = base.join("RegiaStandalone");
    let _ = std::fs::create_dir_all(&d);
    d.join("creste-preset.json")
}

/// i preset salvati: (nome, parametri)
fn saved() -> Vec<(String, Value)> {
    let txt = std::fs::read_to_string(file()).unwrap_or_default();
    let v: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
    v["presets"].as_array().map(|a| a.iter().filter_map(|p| Some((p["name"].as_str()?.to_string(), p["crs"].clone()))).collect()).unwrap_or_default()
}

fn store(list: &[(String, Value)]) -> Result<(), String> {
    let v = json!({ "format": "Gaia-Creste-1", "presets": list.iter().map(|(n, c)| json!({ "name": n, "crs": c })).collect::<Vec<_>>() });
    let tmp = file().with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file()).map_err(|e| e.to_string())
}

/// nomi per la tendina: prima i pronti, poi i salvati
pub fn names() -> Vec<String> {
    let mut v: Vec<String> = builtin().iter().map(|b| b.0.to_string()).collect();
    for (n, _) in saved() {
        if !v.contains(&n) {
            v.push(n);
        }
    }
    v
}

pub fn is_builtin(name: &str) -> bool {
    builtin().iter().any(|b| b.0 == name)
}

/// tutti i parametri: i valori iniziali (anche i colori), poi quelli del preset; `fx` non c'e'
pub fn full(p: &Value) -> Value {
    let mut o = Map::new();
    for f in CRS.iter().filter(|f| f.0 != "fx") {
        o.insert(f.0.into(), json!(f.4));
    }
    for (k, c) in [("dark", "#061f2a"), ("light", "#ff795c"), ("tint", "#ffd8b4")] {
        o.insert(k.into(), json!(c));
    }
    if let Some(p) = p.as_object() {
        for (k, v) in p {
            if k != "fx" {
                o.insert(k.clone(), v.clone());
            }
        }
    }
    Value::Object(o)
}

/// i parametri del preset per nome
pub fn get(name: &str) -> Option<Value> {
    if let Some(b) = builtin().into_iter().find(|b| b.0 == name) {
        return Some(full(&b.1));
    }
    saved().into_iter().find(|s| s.0 == name).map(|s| full(&s.1))
}

/// salva (o sostituisce) un preset dell'utente; i pronti non si sovrascrivono
pub fn save(name: &str, crs: &Value) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("scrivi un nome per il preset".into());
    }
    if is_builtin(name) {
        return Err(format!("«{name}» è un preset pronto: scegli un altro nome"));
    }
    let mut c = crs.clone();
    if let Some(o) = c.as_object_mut() {
        o.remove("fx");
    }
    let mut list = saved();
    list.retain(|s| s.0 != name);
    list.push((name.chars().take(64).collect(), c));
    store(&list)
}

pub fn delete(name: &str) -> Result<(), String> {
    if is_builtin(name) {
        return Err("i preset pronti non si eliminano".into());
    }
    let mut list = saved();
    let n = list.len();
    list.retain(|s| s.0 != name);
    if list.len() == n {
        return Err("preset non trovato".into());
    }
    store(&list)
}

/// importa un file: il nostro formato o quello esportato dalla pagina ("Creste-1"); quanti preset
pub fn import(txt: &str) -> Result<usize, String> {
    let v: Value = serde_json::from_str(txt).map_err(|_| "il file non è JSON".to_string())?;
    let items: Vec<(String, Value)> = match v["format"].as_str() {
        Some("Gaia-Creste-1") => v["presets"].as_array().map(|a| a.iter().filter_map(|p| Some((p["name"].as_str()?.to_string(), p["crs"].clone()))).collect()).unwrap_or_default(),
        Some("Creste-1") => v["presets"].as_array().map(|a| a.iter().filter_map(from_page).collect()).unwrap_or_default(),
        _ => return Err("formato sconosciuto (servono Creste-1 o Gaia-Creste-1)".into()),
    };
    if items.is_empty() {
        return Err("nessun preset nel file".into());
    }
    let mut list = saved();
    for (n, c) in &items {
        let n = if is_builtin(n) { format!("{n} (importato)") } else { n.clone() };
        list.retain(|s| s.0 != n);
        list.push((n, c.clone()));
    }
    store(&list)?;
    Ok(items.len())
}

/// un preset della pagina (capturePreset): valori dei controlli per id, cursori del modo in `modes`
fn from_page(p: &Value) -> Option<(String, Value)> {
    let name = p["name"].as_str()?.trim().to_string();
    let v = &p["values"];
    let num = |k: &str| v[k].as_f64().or_else(|| v[k].as_str().and_then(|s| s.trim().parse().ok()));
    let duo = p["duo"].as_bool().unwrap_or(false);
    let row: Vec<f64> = p["modes"][duo as usize].as_array().map(|r| r.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
    let mut o = Map::new();
    let mut put = |k: &str, x: Option<f64>| {
        if let Some(x) = x.filter(|x| x.is_finite()) {
            o.insert(k.into(), json!(x));
        }
    };
    put("shape", num("shape"));
    put("seed", num("seed"));
    put("plate", num("plate"));
    put("relief", num("height").map(|x| x / 100.0));
    put("fog", num("fog").map(|x| x / 100.0));
    put("power", num("power").map(|x| x / 100.0));
    put("seq", num("timer"));
    put("every", num("delay"));
    put("loop", num("seconds"));
    put("period", num("waveSeconds"));
    for k in ["cover", "size", "detail", "wind"] {
        put(k, num(k).map(|x| x / 100.0));
    }
    put("sun", num("sun"));
    put("dir", num("dir"));
    put("px", num("pxMode"));
    put("pxsrc", num("pxSource"));
    put("pxcol", num("pxColor"));
    put("count", num("pxCount"));
    put("psize", num("pxSize"));
    put("pmove", num("pxMove"));
    put("opac", num("pxOpacity").map(|x| x / 100.0));
    put("gate", num("pxGate").map(|x| x / 100.0));
    put("base", num("pxBase").map(|x| x / 100.0));
    put("duo", Some(if duo { 1.0 } else { 0.0 }));
    if row.len() == 6 {
        put("mix", Some(row[0] / 100.0));
        put("con", Some(row[1] / 100.0));
        put("bri", Some(row[2] / 100.0));
        put("amp", Some(row[4] / 100.0));
        put("phase", Some(row[5] / 360.0));
    }
    for k in ["dark", "light"] {
        if let Some(c) = v[k].as_str() {
            o.insert(k.into(), json!(c));
        }
    }
    if let Some(c) = v["pxTint"].as_str() {
        o.insert("tint".into(), json!(c));
    }
    (!name.is_empty()).then(|| (name, Value::Object(o)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagina_e_file() {
        let dir = std::env::temp_dir().join(format!("crs-preset-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: test a se' (nessun altro test legge LOCALAPPDATA)
        unsafe { std::env::set_var("LOCALAPPDATA", &dir) };
        let page = json!({ "format": "Creste-1", "presets": [{ "name": "Mio", "landscapes": true, "duo": true,
            "values": { "shape": 8, "seed": "33", "height": "120", "fog": "50", "power": "100", "timer": 1, "delay": "10", "seconds": "24", "waveSeconds": "6",
                        "cover": "60", "size": "100", "detail": "72", "sun": "135", "wind": "20", "dir": "90", "dark": "#000000", "light": "#ffffff",
                        "pxMode": 1, "pxSource": 2, "pxColor": 0, "pxTint": "#ffd8b4", "pxCount": "50", "pxSize": "2", "pxMove": "10", "pxOpacity": "80", "pxGate": "10", "pxBase": "50", "plate": 0 },
            "modes": [[94, 100, 0, 6115, 100, 0], [100, 120, 0, 12, 50, 90]] }] });
        assert_eq!(import(&page.to_string()).unwrap(), 1);
        let p = get("Mio").unwrap();
        assert_eq!((p["shape"].as_f64(), p["relief"].as_f64(), p["seq"].as_f64(), p["period"].as_f64()), (Some(8.0), Some(1.2), Some(1.0), Some(6.0)));
        assert_eq!((p["con"].as_f64(), p["amp"].as_f64(), p["phase"].as_f64(), p["duo"].as_f64()), (Some(1.2), Some(0.5), Some(0.25), Some(1.0)));
        assert_eq!((p["light"].as_str(), p["base"].as_f64(), p["mix"].as_f64()), (Some("#ffffff"), Some(0.5), Some(1.0)));
        assert!(names().contains(&"Mio".to_string()));
        save("Altro", &json!({ "shape": 3, "fx": 1 })).unwrap();
        assert!(get("Altro").unwrap().get("fx").is_none());
        assert!(save("Décollage SU/P", &json!({})).is_err());
        assert!(delete("Décollage SU/P").is_err());
        delete("Mio").unwrap();
        assert!(!names().contains(&"Mio".to_string()));
        assert_eq!(get("Décollage SU/P").unwrap()["px"], json!(0.0));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
