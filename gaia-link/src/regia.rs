//! Montaggio della Regia per l'app Show (12/12/2026, punto d'unione Plancia / Show / Regia,
//! docs/regia-standalone.md): il set della Regia v8 del progetto (`regiaSet` nel layout dello show)
//! diventa i comandi per il motore video, come fa la Regia aprendo un set in modalita' progetto
//! (regia-native/src/set.rs `apply` senza le cose della macchina, tl.rs `send_engine`): canali, mix,
//! transizione, scene e la timeline con i file risolti (nomi -> percorsi dai bin dei canali e dal bin
//! audio). Niente uscite, risoluzione o ingresso audio: sono della Regia di Gaia Show.
//! Le clip della timeline per la traccia REGIA della timeline dello show: `blocks`.

use serde_json::{Value, json};

/// generatori che un canale puo' avere come sorgente: lista unica per l'app Show e la Regia nativa
pub const GENS: [&str; 36] = ["spectra", "plasma", "tessuto", "corde", "corde2", "creste2", "creste", "rilievo", "linee", "rette", "fluido", "plexus", "wireframe", "cristalli", "micelio", "tavole", "blob", "spectra2", "griglie", "processi", "dati", "lava", "cellule", "testi", "veli", "tunnel", "bars", "particles", "noise", "gradient", "grid", "testcard", "solid", "black", "text", "strobe"];
/// parti di un canale che vanno al motore cosi' come sono: effetti, audio, testo e i parametri dei
/// generatori. Un generatore nuovo si aggiunge qui e in GENS
pub const CH_PARTS: [&str; 27] = ["fx", "aud", "txt", "tes", "spx", "cde", "crs", "lava", "cellule", "testi", "veli", "corde2", "creste2", "rilievo", "linee", "rette", "fluido", "plexus", "wireframe", "cristalli", "micelio", "tavole", "blob", "spectra2", "griglie", "processi", "dati"];

/// i Tessuti della Regia web v56 (28/12/2026) che il motore sa gia' fare: nome della v56, nome nostro
pub const V56: [(&str, &str); 22] = [
    ("tes_v8", "tessuto"), ("tes_cellule", "cellule"), ("tes_lava", "lava"), ("tes_curve", "linee"), ("tes_linee", "linee"), ("tes_rette", "rette"), ("tes_fluido", "fluido"), ("tes_plexus", "plexus"), ("tes_wireframe", "wireframe"), ("tes_cristalli", "cristalli"), ("tes_micelio", "micelio"), ("tes_tavole", "tavole"), ("tes_blob", "blob"), ("tes_spectra", "spectra2"), ("tes_griglie", "griglie"), ("tes_processi", "processi"), ("tes_dati", "dati"),
    ("tes_veli", "veli"), ("tes_testi", "testi"), ("tes_rilievo", "rilievo"), ("tes_creste", "creste2"), ("tes_corde", "corde2"),
];
/// quelli che il motore non fa ancora (29/12/2026: nessuno): restano nel set col loro nome e i loro valori (`tes56` del canale).
/// Quando uno entra nel motore passa in V56, GENS e CH_PARTS
pub const V56_NUOVI: [(&str, &str); 0] = [];

/// un set della Regia web v56 coi nomi nostri: sorgenti di canali, scene, cue e clip, e i valori dei
/// Tessuti (`c.tes.tes_lava` = testo JSON della pagina -> `c.lava`; `c.etes` -> `c.tes`). I set di prima
/// restano com'erano. Il contrario lo fa la pagina (plancia/regia/src/gaia.js, nomiVecchi)
pub fn da_v56(set: &Value) -> Value {
    let mut set = set.clone();
    let nome = |o: &mut Value| {
        if let Some((_, n)) = o["src"].as_str().and_then(|s| V56.iter().find(|x| x.0 == s)) {
            o["src"] = json!(n);
        }
    };
    let ogni = |v: &mut Value, f: &dyn Fn(&mut Value)| {
        for o in v.as_array_mut().into_iter().flatten().filter(|o| o.is_object()) {
            f(o);
        }
    };
    // IndexMut su un campo che manca lo creerebbe: si entra solo dove c'e'
    if let Some(chs) = set.get_mut("ch") {
        ogni(chs, &|c| {
            canale_v56(c);
            nome(c);
        });
    }
    if let Some(sc) = set.get_mut("scenes") {
        ogni(sc, &|s| if let Some(chs) = s.get_mut("ch") { ogni(chs, &nome) });
    }
    if let Some(q) = set.get_mut("show").and_then(|s| s.get_mut("cues")) {
        ogni(q, &nome);
    }
    if let Some(t) = set.get_mut("tl").and_then(|t| t.get_mut("tracks")) {
        ogni(t, &|t| if let Some(i) = t.get_mut("items") { ogni(i, &nome) });
    }
    set
}

fn canale_v56(c: &mut Value) {
    // `tes56`: valori messi da parte quando il motore non faceva ancora quel Tessuto
    let web = c["etes"].is_object() || c["tes56"].is_object() || c["tes"].as_object().is_some_and(|t| t.keys().any(|k| k.starts_with("tes_")));
    if !web {
        return;
    }
    let o = c.as_object_mut().unwrap();
    let nostro = o.get("tes").is_some_and(|t| t.is_object() && !t.as_object().unwrap().keys().any(|k| k.starts_with("tes_")));
    let mut stati = if nostro { Default::default() } else { o.remove("tes").and_then(|t| t.as_object().cloned()).unwrap_or_default() };
    if let Some(Value::Object(t)) = o.remove("tes56") { for (k, v) in t { if !V56.iter().any(|x| x.0 == k && o.contains_key(x.1)) { stati.entry(k).or_insert(v); } } }
    let etes = o.remove("etes").filter(|e| e.is_object());
    let mut resto = serde_json::Map::new();
    for (k, v) in stati {
        let letto = match &v {
            Value::String(s) => serde_json::from_str::<Value>(s).ok().filter(|x| x.is_object()),
            Value::Object(_) => Some(v.clone()),
            _ => None,
        };
        match (V56.iter().find(|x| x.0 == k), letto) {
            (Some((_, n)), Some(p)) => {
                o.insert((if *n == "tessuto" { "tes" } else { n }).to_string(), p);
            }
            (None, _) if k.starts_with("tes_") => {
                resto.insert(k, v);
            }
            _ => {}
        }
    }
    // i valori scelti per il motore vincono su quelli della pagina
    if let Some(e) = etes {
        o.insert("tes".into(), e);
    }
    if !resto.is_empty() {
        o.insert("tes56".into(), Value::Object(resto));
    }
}

fn base(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

fn is_abs(p: &str) -> bool {
    let b = p.as_bytes();
    (b.len() > 2 && b[1] == b':' && (b[2] == b'/' || b[2] == b'\\')) || p.starts_with('/') || p.starts_with("\\\\")
}

/// sorgente del motore per un canale della v8
pub fn chan_src(c: &Value) -> String {
    if let Some(f) = c["file"].as_str().filter(|f| !f.is_empty()) {
        return format!("m:{f}");
    }
    match c["src"].as_str().unwrap_or("") {
        s if GENS.contains(&s) || s.starts_with("tes_") => s.into(),
        "webcam" => format!("cam:{}", c["dev"].as_str().unwrap_or("")),
        s if s.starts_with("ndi:") || s.starts_with("cam:") || s.starts_with("m:") => s.into(),
        _ => String::new(),
    }
}

/// file di tutti i bin dei canali (percorsi)
fn bin_files(set: &Value) -> Vec<String> {
    let mut v = Vec::new();
    for c in set["ch"].as_array().into_iter().flatten() {
        for p in c["bin"].as_array().into_iter().flatten().filter_map(|p| p.as_str()) {
            if !v.iter().any(|x: &String| x == p) {
                v.push(p.to_string());
            }
        }
        if let Some(f) = c["file"].as_str().filter(|f| !f.is_empty() && !v.iter().any(|x| x == f)) {
            v.push(f.to_string());
        }
    }
    v
}

fn abin_files(set: &Value) -> Vec<String> {
    set["abin"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from).or_else(|| p["path"].as_str().map(String::from))).collect()
}

/// sorgente di una clip della timeline con il file risolto
pub fn clip_src(src: &str, audio: bool, bins: &[String], abin: &[String]) -> String {
    let find = |n: &str, list: &[String]| -> Option<String> {
        if is_abs(n) {
            return Some(n.to_string());
        }
        list.iter().find(|p| p.as_str() == n || base(p) == n).cloned()
    };
    if audio {
        if let Some(n) = src.strip_prefix("a:") {
            return format!("a:{}", find(n, abin).unwrap_or_else(|| n.to_string()));
        }
        return src.to_string();
    }
    if let Some(n) = src.strip_prefix("m:") {
        return find(n, bins).map(|p| format!("m:{p}")).unwrap_or_else(|| src.to_string());
    }
    if src == "webcam" {
        return "cam:".into();
    }
    src.to_string()
}

/// la timeline della v8 con le sorgenti risolte (comando `vtl.set`)
pub fn engine_tl(set: &Value) -> Value {
    let (bins, abin) = (bin_files(set), abin_files(set));
    let mut tl = if set["tl"].is_object() { set["tl"].clone() } else { json!({ "dur": 60, "tracks": [] }) };
    for tr in tl["tracks"].as_array_mut().into_iter().flatten() {
        let audio = tr["type"] == "audio";
        if tr["type"] != "clip" && !audio {
            continue;
        }
        for it in tr["items"].as_array_mut().into_iter().flatten() {
            let s = clip_src(it["src"].as_str().unwrap_or(""), audio, &bins, &abin);
            it["src"] = json!(s);
        }
    }
    tl
}

/// comando `ch.set` di un canale del set: lo usano l'app Show e la Regia nativa quando apre un set
pub fn channel_cmd(i: usize, c: &Value) -> Value {
    let mut m = json!({ "cmd": "ch.set", "ch": i, "src": chan_src(c), "fader": c["fader"].as_f64().unwrap_or(0.0), "fade": 0,
                        "bus": c["ab"].as_str().unwrap_or("T"), "fit": c["fit"].as_str().unwrap_or("cover"),
                        "speed": c["speed"].as_f64().unwrap_or(1.0), "hue": c["hue"].as_f64().unwrap_or(0.0),
                        "blend": c["blend"].as_str().unwrap_or("source-over"),
                        "vol": c["vol"].as_f64().unwrap_or(1.0).clamp(0.0, 2.0), "amute": c["amute"].as_bool().unwrap_or(false),
                        "up": c["up"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0),
                        // un set senza ritaglio lo azzera, non eredita quello di prima
                        "crop": if c["crop"].is_object() { c["crop"].clone() } else { json!("reset") } });
    if let Some(l) = c["loop"].as_bool() {
        m["loop"] = json!(l);
    }
    for k in CH_PARTS {
        if c[k].is_object() {
            m[k] = c[k].clone();
        }
    }
    m
}

/// audio dei file verso la Console (`ao.con` del set, 27/12/2026): un set che non lo dice lo spegne,
/// non eredita quello di prima. Il motore della Standalone lo ignora (suona lui)
pub fn console_cmd(set: &Value) -> Value {
    let on = |k: &str| set["ao"]["con"][k].as_bool().unwrap_or(false);
    json!({ "cmd": "aout", "con": { "clips": on("clips"), "tracks": on("tracks") } })
}

/// i comandi per il motore, in ordine: canali, mix, transizione, scene, timeline
pub fn engine_commands(set: &Value) -> Vec<Value> {
    let set = &da_v56(set);
    let mut out = Vec::new();
    if let Some(chs) = set["ch"].as_array().filter(|a| !a.is_empty()) {
        let n = chs.len().min(16);
        out.push(json!({ "cmd": "ch.count", "n": n }));
        for (i, c) in chs.iter().take(n).enumerate() {
            out.push(channel_cmd(i, c));
        }
    }
    if let Some(x) = set["xf"].as_f64() {
        out.push(json!({ "cmd": "xf", "v": x, "fade": 0 }));
    }
    if let Some(x) = set["master"].as_f64() {
        out.push(json!({ "cmd": "master", "v": x, "fade": 0 }));
    }
    if let Some(t) = set["trans"].as_str() {
        out.push(json!({ "cmd": "regia.model", "trans": t, "transBlend": set["transBlend"].as_str().unwrap_or("difference") }));
    }
    // effetti sul programma: un set che non li dice li spegne
    out.push(json!({ "cmd": "regia.model", "comp": set["comp"] }));
    if let Some(sc) = set["scenes"].as_array() {
        for k in 0..8 {
            let s = sc.get(k).cloned().filter(|s| s.is_object()).unwrap_or(Value::Null);
            out.push(json!({ "cmd": "scene.set", "k": k, "scene": s }));
        }
    }
    out.push(console_cmd(set));
    out.push(json!({ "cmd": "vtl.set", "tl": engine_tl(set) }));
    out
}

/// clip della timeline della Regia per la traccia REGIA dello show: (inizio, fine, etichetta),
/// in ordine di tempo, con il canale davanti
pub fn blocks(set: &Value) -> Vec<(f64, f64, String)> {
    let set = &da_v56(set);
    let mut v = Vec::new();
    for tr in set["tl"]["tracks"].as_array().into_iter().flatten() {
        let ty = tr["type"].as_str().unwrap_or("");
        if !matches!(ty, "clip" | "black") || tr["mute"] == true {
            continue;
        }
        for it in tr["items"].as_array().into_iter().flatten() {
            let t = it["t"].as_f64().unwrap_or(0.0).max(0.0);
            let d = it["d"].as_f64().unwrap_or(1.0).max(0.05);
            let label = if ty == "black" {
                "Nero".to_string()
            } else {
                let src = it["src"].as_str().unwrap_or("");
                let name = it["txt"]["text"].as_str().filter(|s| !s.is_empty()).map(String::from)
                    .unwrap_or_else(|| crate::timeline::src_label(src.strip_prefix("m:").map(base).map(|b| format!("m:{b}")).as_deref().unwrap_or(src)));
                format!("CH{} · {name}", tr["ch"].as_u64().unwrap_or(0) + 1)
            };
            v.push((t, t + d, label));
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_della_web_v56() {
        let set = json!({
            "ch": [
                { "src": "tes_lava", "tes": { "tes_lava": "{\"contr\":1.5,\"col\":[\"#ff0000\"]}", "tes_domani": "{\"a\":1}" } },
                { "src": "tes_v8", "etes": { "speed": 0.5 }, "tes": { "tes_v8": "{\"speed\":2}" } },
                { "src": "tes_v8", "tes": { "tes_v8": "{\"speed\":2}" } },
                { "src": "tes_domani", "tes": { "tes_domani": "{\"a\":2}", "tes_curve": "non json" } },
                { "src": "linee", "linee": { "forma": 2 }, "tes": { "speed": 1 } }, null
            ],
            "scenes": [null, { "ch": [{ "src": "tes_corde" }] }],
            "show": { "cues": [{ "src": "tes_creste" }, { "src": "a:x.wav" }] },
            "tl": { "tracks": [{ "type": "clip", "ch": 0, "items": [{ "t": 0, "d": 1, "src": "tes_curve" }, { "t": 2, "d": 1, "src": "tes_micelio" }] }] }
        });
        let v = da_v56(&set);
        let src: Vec<&str> = v["ch"].as_array().unwrap().iter().map(|c| c["src"].as_str().unwrap_or("-")).collect();
        assert_eq!(src, ["lava", "tessuto", "tessuto", "tes_domani", "linee", "-"]);
        assert_eq!(v["ch"][0]["lava"], json!({ "contr": 1.5, "col": ["#ff0000"] }));
        assert_eq!((&v["ch"][1]["tes"]["speed"], &v["ch"][2]["tes"]["speed"]), (&json!(0.5), &json!(2)));
        assert!(v["ch"][0].get("tes").is_none() && v["ch"][3].get("linee").is_none());
        assert_eq!((&v["ch"][0]["tes56"]["tes_domani"], &v["ch"][3]["tes56"]["tes_domani"]), (&json!("{\"a\":1}"), &json!("{\"a\":2}")));
        assert_eq!(v["ch"][4], set["ch"][4]);
        assert_eq!((&v["scenes"][1]["ch"][0]["src"], &v["show"]["cues"][0]["src"], &v["show"]["cues"][1]["src"]), (&json!("corde2"), &json!("creste2"), &json!("a:x.wav")));
        assert_eq!((&v["tl"]["tracks"][0]["items"][0]["src"], &v["tl"]["tracks"][0]["items"][1]["src"]), (&json!("linee"), &json!("micelio")));
        // la seconda volta non cambia niente, un set vuoto resta vuoto
        assert_eq!(da_v56(&v), v);
        assert_eq!(da_v56(&json!({})), json!({}));
        // al motore: valori compresi, e il nuovo col suo nome (non un canale vuoto)
        let c = engine_commands(&set);
        assert_eq!((&c[1]["src"], &c[1]["lava"]["contr"], &c[4]["src"]), (&json!("lava"), &json!(1.5), &json!("tes_domani")));
        assert_eq!(blocks(&set)[1].2, "CH1 · Micelio");
        // un set salvato quando Blob non c'era ancora: i valori messi da parte tornano al loro posto
        let v = da_v56(&json!({ "ch": [{ "src": "tes_blob", "tes": { "speed": 1 }, "tes56": { "tes_blob": "{\"th\":3}", "tes_domani": "{}" } }] }));
        assert_eq!(v["ch"][0], json!({ "src": "blob", "tes": { "speed": 1 }, "blob": { "th": 3 }, "tes56": { "tes_domani": "{}" } }));
        for (_, n) in V56 { assert!(GENS.contains(&n), "{n}"); }
        for (n, _) in V56_NUOVI { assert!(!GENS.contains(&n) && !V56.iter().any(|x| x.0 == n), "{n}"); }
    }

    fn set() -> Value {
        json!({
            "ch": [
                { "src": "video", "file": "C:/media/intro.mp4", "bin": ["C:/media/intro.mp4", "D:\\clip\\giro.mov"], "fader": 1, "ab": "A", "fx": { "zoom": 1 }, "aud": { "gain": 1 } },
                { "src": "plasma", "hue": 20, "ab": "B", "fader": 0.5, "loop": false },
                { "src": "webcam", "dev": "Cam 1" },
            ],
            "abin": ["E:/musica/brano.wav"],
            "xf": 0.25, "master": 1, "trans": "dissolve",
            "scenes": [null, { "ch": [] }],
            "tl": { "dur": 120, "tracks": [
                { "type": "clip", "ch": 0, "items": [{ "t": 0, "d": 10, "src": "m:giro.mov" }, { "t": 20, "d": 5, "src": "m:Z:/altrove/x.mp4" }, { "t": 30, "d": 5, "src": "m:manca.mp4" }] },
                { "type": "clip", "ch": 1, "items": [{ "t": 5, "d": 10, "src": "webcam" }, { "t": 40, "d": 4, "src": "text", "txt": { "text": "Fine" } }] },
                { "type": "audio", "items": [{ "t": 0, "d": 60, "src": "a:brano.wav" }] },
                { "type": "black", "items": [{ "t": 50, "d": 2 }] },
                { "type": "auto", "path": "xf", "keys": [] },
            ] },
        })
    }

    #[test]
    fn comandi_del_set() {
        let c = engine_commands(&set());
        let cmds: Vec<&str> = c.iter().map(|m| m["cmd"].as_str().unwrap()).collect();
        assert_eq!(cmds[..5], ["ch.count", "ch.set", "ch.set", "ch.set", "xf"]);
        assert_eq!(c[0]["n"], 3);
        assert_eq!(c[1]["src"], "m:C:/media/intro.mp4");
        assert_eq!(c[1]["bus"], "A");
        assert!(c[1]["aud"].is_object() && c[1]["fx"].is_object());
        assert_eq!(c[2]["src"], "plasma");
        assert_eq!(c[2]["loop"], false);
        assert_eq!(c[3]["src"], "cam:Cam 1");
        assert_eq!(cmds.iter().filter(|x| **x == "scene.set").count(), 8);
        assert!(!cmds.contains(&"audio.in"));
        // dell'uscita audio solo cosa va alla Console, spento se il set non lo dice; mai scheda e volume
        let ao: Vec<&Value> = c.iter().filter(|m| m["cmd"] == "aout").collect();
        assert_eq!(ao, [&json!({ "cmd": "aout", "con": { "clips": false, "tracks": false } })]);
        assert_eq!(console_cmd(&json!({ "ao": { "con": { "clips": true } } }))["con"], json!({ "clips": true, "tracks": false }));
        // niente uscite o risoluzione nel regia.model
        let rm = c.iter().find(|m| m["cmd"] == "regia.model").unwrap();
        assert!(rm["outputs"].is_null() && rm["res"].is_null());
        assert_eq!(*cmds.last().unwrap(), "vtl.set");
    }

    #[test]
    fn generatori_con_i_loro_parametri() {
        // prima l'app Show lasciava vuoti i canali coi generatori nuovi e perdeva parametri e ritaglio
        for g in GENS {
            assert_eq!(channel_cmd(0, &json!({ "src": g }))["src"], g);
        }
        for k in CH_PARTS {
            assert_eq!(channel_cmd(0, &json!({ "src": "lava", k: { "x": 1 } }))[k]["x"], 1, "{k}");
        }
        assert_eq!(channel_cmd(2, &json!({ "src": "lava", "crop": { "l": 0.1 } }))["crop"]["l"], 0.1);
        assert_eq!(channel_cmd(2, &json!({ "src": "lava" }))["crop"], "reset");
        assert_eq!(channel_cmd(2, &json!({ "src": "sconosciuto" }))["src"], "");
    }

    #[test]
    fn timeline_con_i_file_risolti() {
        let tl = engine_tl(&set());
        let it = |k: usize, i: usize| tl["tracks"][k]["items"][i]["src"].as_str().unwrap().to_string();
        assert_eq!(it(0, 0), "m:D:\\clip\\giro.mov");
        assert_eq!(it(0, 1), "m:Z:/altrove/x.mp4");
        assert_eq!(it(0, 2), "m:manca.mp4");
        assert_eq!(it(1, 0), "cam:");
        assert_eq!(it(2, 0), "a:E:/musica/brano.wav");
    }

    #[test]
    fn blocchi_per_la_traccia_regia() {
        let b = blocks(&set());
        assert_eq!(b.len(), 6);
        assert_eq!(b[0].2, "CH1 · giro.mov");
        assert_eq!((b[1].0, b[1].1), (5.0, 15.0));
        assert!(b[1].2.starts_with("CH2 · "));
        assert!(b.iter().any(|x| x.2 == "CH2 · Fine"));
        assert!(b.iter().any(|x| x.2 == "Nero" && x.0 == 50.0 && x.1 == 52.0));
    }
}
