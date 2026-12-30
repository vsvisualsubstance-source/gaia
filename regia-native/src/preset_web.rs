//! Preset dei Tessuti che arrivano dalla Regia web (30/12/2026). Tre tipi di file, da qualunque pannello:
//! - "Esporta" del pannello di un Tessuto: un oggetto nome -> parametri (il Tessuto si riconosce dalle chiavi);
//! - "Esporta preset" del primo Tessuto: una lista [{n, p}];
//! - il set salvato dalla Regia web: dentro ci sono i preset fatti con "Salva preset" (vj.cpres).
//!
//! E i file di questa app. Il primo Tessuto non e' una `Pagina`: i suoi preset stanno qui, in tessuto-preset.json.

use crate::mixer::{TES, TES_GRAN, TES_PRE, tes_fisso};
use crate::pagina::{PAGINE, Pagina};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

const FORMATO: &str = "Gaia-Tessuto-1";

fn path() -> PathBuf {
    crate::pagina::cartella().join("tessuto-preset.json")
}
/// i parametri del primo Tessuto che i preset toccano, nei limiti. I colori della pagina restano fuori:
/// nel motore vengono dalla tinta del canale
fn tieni(o: &Value) -> Value {
    Value::Object(
        TES.iter()
            .filter(|f| !tes_fisso(f.0))
            .filter_map(|f| Some((f.0.to_string(), json!(o[f.0].as_f64().filter(|x| x.is_finite())?.clamp(f.2, f.3)))))
            .collect(),
    )
}
fn salvati() -> Vec<(String, Value)> {
    let v: Value = std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    dal_nostro(&v)
}
fn dal_nostro(v: &Value) -> Vec<(String, Value)> {
    v["presets"].as_array().into_iter().flatten().filter_map(|p| Some((p["name"].as_str()?.to_string(), tieni(&p["tes"])))).collect()
}
fn scrivi(list: &[(String, Value)]) -> Result<(), String> {
    let v = json!({ "format": FORMATO, "presets": list.iter().map(|(n, c)| json!({ "name": n, "tes": c })).collect::<Vec<_>>() });
    let tmp = path().with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path()).map_err(|e| e.to_string())
}
fn pronto(n: &str) -> bool {
    TES_PRE.iter().any(|p| p.0 == n)
}

pub fn tes_nomi() -> Vec<String> {
    TES_PRE.iter().map(|p| p.0.to_string()).chain(salvati().into_iter().map(|p| p.0)).collect()
}
/// valori iniziali, poi quelli del preset (audio e qualita' restano come sono)
pub fn tes_get(nome: &str) -> Option<Value> {
    let p = match TES_PRE.iter().find(|p| p.0 == nome) {
        Some(p) => Value::Object(p.1.iter().map(|(k, x)| (k.to_string(), json!(x))).collect()),
        None => salvati().into_iter().find(|p| p.0 == nome)?.1,
    };
    let mut o: Map<String, Value> = TES.iter().filter(|f| !tes_fisso(f.0)).map(|f| (f.0.to_string(), json!(f.4))).collect();
    o.insert("gran".into(), json!(TES_GRAN));
    o.extend(p.as_object().cloned().unwrap_or_default());
    Some(Value::Object(o))
}
pub fn tes_salva(nome: &str, o: &Value) -> Result<(), String> {
    let nome = nome.trim();
    if nome.is_empty() {
        return Err("scrivi un nome per il preset".into());
    }
    if pronto(nome) {
        return Err(format!("«{nome}» è un preset pronto: scegli un altro nome"));
    }
    aggiungi(vec![(nome.to_string(), tieni(o))]).map(|_| ())
}
pub fn tes_elimina(nome: &str) -> Result<(), String> {
    if pronto(nome) {
        return Err("i preset pronti non si eliminano".into());
    }
    let mut list = salvati();
    let n = list.len();
    list.retain(|p| p.0 != nome);
    if list.len() == n { Err("preset non trovato".into()) } else { scrivi(&list) }
}
fn aggiungi(nuovi: Vec<(String, Value)>) -> Result<usize, String> {
    let nuovi: Vec<_> = nuovi.into_iter().filter(|p| !p.0.trim().is_empty() && p.1.as_object().is_some_and(|o| !o.is_empty())).collect();
    if nuovi.is_empty() {
        return Err("nessun preset nel file".into());
    }
    let mut list = salvati();
    let n = nuovi.len();
    for (nome, p) in nuovi {
        let nome: String = nome.trim().chars().take(64).collect();
        let nome = if pronto(&nome) { format!("{nome} (importato)") } else { nome };
        list.retain(|x| x.0 != nome);
        list.push((nome, p));
    }
    scrivi(&list).map(|_| n)
}

/// quante chiavi del file conosce una pagina
fn conosce(p: &Pagina, o: &Map<String, Value>) -> usize {
    o.values().filter_map(|x| x.as_object()).flat_map(|x| x.keys()).filter(|k| p.par.iter().any(|f| f.0 == k.as_str())).count()
}

/// importa un file, qualunque sia il pannello aperto (`aperto` = chiave del suo generatore): ogni preset
/// va al suo Tessuto. Torna titolo e quanti
pub fn importa(txt: &str, aperto: &str) -> Result<Vec<(&'static str, usize)>, String> {
    let v: Value = serde_json::from_str(txt).map_err(|_| "il file non è JSON".to_string())?;
    // un set della Regia (web o app)
    if v["ch"].is_array() || v["vj"].is_object() {
        let mut fatti = Vec::new();
        for (k, l) in v["vj"]["cpres"].as_object().into_iter().flatten() {
            let k = gaia_link::regia::V56.iter().find(|x| x.0 == k).map_or(k.as_str(), |x| x.1);
            let list: Map<String, Value> = l.as_array().into_iter().flatten().filter_map(|p| {
                let s = p["s"].as_str().and_then(|t| serde_json::from_str::<Value>(t).ok()).unwrap_or_else(|| p["s"].clone());
                Some((p["n"].as_str()?.to_string(), s))
            }).collect();
            if list.is_empty() {
                continue;
            }
            if k == "tessuto" {
                fatti.push(("Tessuto", aggiungi(list.into_iter().map(|(n, s)| (n, tieni(&s))).collect())?));
            } else if let Some(p) = PAGINE.iter().find(|p| p.key == k) {
                fatti.push((p.title, p.import(&Value::Object(list).to_string())?));
            }
        }
        return if fatti.is_empty() { Err("in questo set non ci sono preset di Tessuti salvati".into()) } else { Ok(fatti) };
    }
    if let Some(a) = v.as_array() {
        let l = a.iter().filter_map(|x| Some((x["n"].as_str()?.to_string(), tieni(&x["p"])))).collect();
        return Ok(vec![("Tessuto", aggiungi(l)?)]);
    }
    if let Some(f) = v["format"].as_str() {
        if f == FORMATO {
            return Ok(vec![("Tessuto", aggiungi(dal_nostro(&v))?)]);
        }
        let p = PAGINE.iter().find(|p| p.format == f).ok_or("formato sconosciuto: serve un file di preset dei Tessuti")?;
        return Ok(vec![(p.title, p.import(txt)?)]);
    }
    let o = v.as_object().ok_or("nessun preset nel file")?;
    // a pari merito vince il pannello aperto
    let p = PAGINE.iter().max_by_key(|p| (conosce(p, o), p.key == aperto)).filter(|p| conosce(p, o) > 0).ok_or("nessun preset nel file")?;
    Ok(vec![(p.title, p.import(txt)?)])
}

/// "Preset importati: 3" o, se non sono del Tessuto aperto, per ognuno il suo nome
pub fn detto(fatti: &[(&str, usize)], aperto: &str) -> String {
    if let [(t, n)] = fatti {
        if *t == aperto {
            return format!("Preset importati: {n}");
        }
    }
    format!("Preset importati in {}", fatti.iter().map(|(t, n)| format!("{t} ({n})")).collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn esportato(key: &str) -> String {
        std::fs::read_to_string(format!("{}/prove/preset/{key}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }
    fn in_prova(nome: &str, f: impl FnOnce()) {
        let dir = std::env::temp_dir().join(format!("gaia-pre-{nome}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        crate::pagina::TEST_DIR.with(|d| *d.borrow_mut() = Some(dir.clone()));
        f();
        crate::pagina::TEST_DIR.with(|d| *d.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ogni_file_va_al_suo_tessuto() {
        in_prova("giro", || {
            for p in PAGINE {
                // aperto un altro pannello: il file si riconosce lo stesso
                let altro = if p.key == "lava" { "veli" } else { "lava" };
                assert_eq!(importa(&esportato(p.key), altro).unwrap(), [(p.title, 1)], "{}", p.key);
                // anche il file che scrive l'app
                let nostro = std::fs::read_to_string(crate::pagina::cartella().join(p.file)).unwrap();
                assert_eq!(importa(&nostro, altro).unwrap(), [(p.title, 1)], "{}", p.key);
            }
            assert!(importa("{\"a\":1}", "lava").is_err() && importa("[]", "lava").is_err() && importa("ciao", "lava").is_err());
        });
    }

    #[test]
    fn primo_tessuto() {
        in_prova("primo", || {
            let txt = esportato("tessuto");
            assert_eq!(importa(&txt, "lava").unwrap(), [("Tessuto", 1)]);
            let web: Value = serde_json::from_str(&txt).unwrap();
            let q = tes_get("Prova").unwrap();
            for f in TES.iter().filter(|f| !tes_fisso(f.0)) {
                assert_eq!(q[f.0].as_f64(), web[0]["p"][f.0].as_f64().map(|x| x.clamp(f.2, f.3)), "{}", f.0);
            }
            assert!(q.get("abass").is_none());
            assert!(tes_salva("Lava", &q).is_err() && tes_elimina("Lava").is_err() && tes_salva(" ", &q).is_err());
            tes_salva("Mio", &q).unwrap();
            assert_eq!(tes_nomi().len(), TES_PRE.len() + 2);
            tes_elimina("Prova").unwrap();
            assert_eq!(tes_get("Mio").unwrap(), q);
            assert_eq!(tes_get("Lava").unwrap()["flow"], json!(0.9));
        });
    }

    #[test]
    fn preset_dentro_un_set() {
        in_prova("set", || {
            let lava: Value = serde_json::from_str(&esportato("lava")).unwrap();
            let tes: Value = serde_json::from_str(&esportato("tessuto")).unwrap();
            let set = json!({ "ch": [], "vj": { "cpres": {
                "tes_lava": [{ "id": "a", "n": "Rossa", "s": lava["Corrente"].to_string() }],
                "tes_v8": [{ "id": "b", "n": "Primo", "s": tes[0]["p"].to_string() }], "tes_veli": [] } } });
            let f = importa(&set.to_string(), "veli").unwrap();
            assert!(f.len() == 2 && f.contains(&("Tessuto", 1)), "{f:?}");
            let p = PAGINE.iter().find(|p| p.key == "lava").unwrap();
            assert_eq!(p.get("Rossa").unwrap()["col"], lava["Corrente"]["col"]);
            assert!(tes_nomi().contains(&"Primo".to_string()));
            assert!(importa("{\"ch\":[]}", "lava").is_err());
        });
    }
}
