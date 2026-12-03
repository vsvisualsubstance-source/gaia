//! Traccia LASER eseguita dall'app Show (3/12/2026, fase 2). Stessi calcoli di
//! plancia/laser-timeline.js e laser-compose.js: per ogni cubo vale l'ultima cue <= t che ne imposta
//! modo o scena (una cue 'all' vale per tutti), al gateway (gaia/device/<laser-ops>/command) prima la
//! scena (le composte con le scene dentro, il preset master come "render") poi la modalita'. ARMARE
//! resta manuale. Il bridge, finche' l'app Show ha il permesso per `laserTimeline`, non manda niente.

use gaia_link::link::Link;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::time::{Duration, Instant};

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).filter(|x| x.is_finite())
}
/// stringa non vuota (in JS: `if (c.mode)`)
fn some_str(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

/// modo e scena di un cubo
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cube {
    pub mode: Option<String>,
    pub scene: Option<String>,
}

/// stato per cubo al tempo t (layeredLaserState), nell'ordine dei cubi del gateway
pub fn layered(cues: &[Value], t: f64, cube_ids: &[String]) -> (Vec<(String, Cube)>, i64) {
    let mut st: Vec<(String, Cube)> = cube_ids.iter().map(|id| (id.clone(), Cube::default())).collect();
    let mut cue = -1;
    let mut sorted: Vec<(usize, f64, &Value)> = cues.iter().enumerate().filter_map(|(i, c)| num(&c["time"]).map(|tm| (i, tm, c))).collect();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (i, tm, c) in sorted {
        if tm > t {
            break;
        }
        cue = i as i64;
        let target = c["cube"].as_str().filter(|x| !x.is_empty() && *x != "all");
        for (id, s) in st.iter_mut().filter(|(id, _)| target.is_none_or(|x| x == id)) {
            let _ = id;
            if let Some(m) = some_str(&c["mode"]) {
                s.mode = Some(m);
            }
            if let Some(sc) = some_str(&c["scene"]) {
                s.scene = Some(sc);
            }
        }
    }
    (st, cue)
}

/// scene col preset master dentro come "render" (scenesWithPresets)
pub fn with_presets(scenes: &Value, presets: &Value) -> Vec<Value> {
    let ps = presets.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    scenes
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .map(|s| {
            let p = s["preset"].as_str().and_then(|id| ps.iter().find(|p| p["id"].as_str() == Some(id)));
            match p.and_then(|p| p["values"].as_object()).filter(|v| !v.is_empty()) {
                Some(v) => {
                    let mut s = s.clone();
                    s["render"] = Value::Object(v.clone());
                    s
                }
                None => s.clone(),
            }
        })
        .collect()
}

/// scena per il gateway: le composte con le scene dentro, livelli rotti saltati (resolveLaserScene)
pub fn resolve(sc: &Value, by_id: &HashMap<String, &Value>) -> Value {
    let Some(layers) = sc["layers"].as_array() else { return sc.clone() };
    let or1 = |v: &Value| if v.is_null() { json!(1) } else { v.clone() };
    let ls: Vec<Value> = layers
        .iter()
        .filter_map(|l| {
            let s = l["ref"].as_str().and_then(|r| by_id.get(r))?;
            if s.get("layers").is_some_and(|x| !x.is_null()) {
                return None; // altra composta
            }
            Some(json!({ "scene": s, "x": num(&l["x"]).unwrap_or(0.0), "y": num(&l["y"]).unwrap_or(0.0), "scale": or1(&l["scale"]), "rotate": num(&l["rotate"]).unwrap_or(0.0), "bright": or1(&l["bright"]) }))
        })
        .collect();
    let mut out = Map::new();
    out.insert("id".into(), sc["id"].clone());
    if !sc["name"].is_null() {
        out.insert("name".into(), sc["name"].clone());
    }
    out.insert("layers".into(), Value::Array(ls));
    if !sc["render"].is_null() {
        out.insert("render".into(), sc["render"].clone());
    }
    if sc["audio"].is_object() {
        let to = if sc["audio"]["to"] == "brightness" { "brightness" } else { "scale" };
        out.insert("audio".into(), json!({ "amount": num(&sc["audio"]["amount"]).unwrap_or(0.0), "to": to }));
    }
    Value::Object(out)
}

/// comandi per passare da `prev` a `next`: prima la scena, poi la modalita'; scene sconosciute saltate
pub fn commands(prev: &HashMap<String, Cube>, next: &[(String, Cube)], scenes: &[Value]) -> Vec<Value> {
    let by_id: HashMap<String, &Value> = scenes.iter().filter_map(|s| s["id"].as_str().map(|id| (id.to_string(), s))).collect();
    let mut out = Vec::new();
    for (id, n) in next {
        let p = prev.get(id).cloned().unwrap_or_default();
        if let Some(sc) = n.scene.as_ref().filter(|s| p.scene.as_ref() != Some(*s)).and_then(|s| by_id.get(s)) {
            out.push(json!({ "action": "scene", "cube": id, "scene": resolve(sc, &by_id), "mode": false }));
        }
        if let Some(m) = n.mode.as_ref().filter(|m| p.mode.as_ref() != Some(*m)) {
            out.push(json!({ "action": "mode", "cube": id, "value": m }));
        }
    }
    out
}

#[derive(Clone, Default)]
pub struct Status {
    pub label: String,
    pub gateway: bool,
}

/// esecutore: segue l'orologio dello show, 10 volte al secondo come il bridge
pub struct Laser {
    pub device: String,
    sent: HashMap<String, Cube>,
    was_active: bool,
    last: Option<Instant>,
    scenes: Vec<Value>,
    scenes_rev: Option<u64>,
    pub status: Status,
}

impl Laser {
    pub fn new(device: String) -> Laser {
        Laser { device, sent: HashMap::new(), was_active: false, last: None, scenes: Vec::new(), scenes_rev: None, status: Status::default() }
    }

    pub fn release(&mut self) {
        self.sent.clear();
        self.was_active = false;
    }

    pub fn tick(&mut self, l: &Link) {
        if self.last.is_some_and(|t| t.elapsed() < Duration::from_millis(100)) {
            return;
        }
        self.last = Some(Instant::now());
        // dallo show caricato: la traccia a ogni giro, le scene (MB) solo quando lo show cambia
        let (doc, clock, cube_ids, mqtt) = {
            let sh = l.sh.lock().unwrap();
            let Some(run) = sh.run.as_ref() else { return };
            if self.scenes_rev != Some(sh.run_rev) {
                self.scenes = with_presets(&run["laserScenes"], &run["laserPresets"]);
                self.scenes_rev = Some(sh.run_rev);
            }
            (run["laserTimeline"].clone(), sh.clock.clone(), sh.laser_cubes.get(&self.device).cloned().unwrap_or_default(), sh.mqtt_ok)
        };
        let active = doc["active"].as_bool().unwrap_or(false);
        let cues = doc["cues"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
        let t = clock.as_ref().filter(|c| c.at.elapsed() < Duration::from_secs(600)).map(|c| c.pos());
        self.status.gateway = !cube_ids.is_empty();
        let mut label = String::new();
        if let (true, Some(t), false) = (active, t, cube_ids.is_empty()) {
            if !self.was_active {
                self.sent.clear(); // riaccesa: si rimanda tutto
            }
            let (st, cue) = layered(cues, t, &cube_ids);
            let cmds = commands(&self.sent, &st, &self.scenes);
            if !cmds.is_empty() && mqtt {
                let topic = format!("gaia/device/{}/command", self.device);
                if cmds.iter().all(|c| l.publish(&topic, c)) {
                    for (id, n) in st {
                        let s = self.sent.entry(id).or_default();
                        if n.mode.is_some() {
                            s.mode = n.mode;
                        }
                        if n.scene.is_some() {
                            s.scene = n.scene;
                        }
                    }
                }
            }
            if cue >= 0 {
                label = cues.get(cue as usize).and_then(|c| c["label"].as_str()).unwrap_or("").to_string();
            }
        }
        self.was_active = active && t.is_some() && !cube_ids.is_empty();
        self.status.label = label;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cues() -> Value {
        json!([
            { "time": 0, "cube": "all", "mode": "scene", "scene": "cerchio" },
            { "time": 10, "cube": "c2", "mode": "patchdeck" },
            { "time": 20, "cube": "all", "scene": "spirale" },
            { "time": 30, "cube": "c1", "mode": "off" },
        ])
    }
    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    fn cube(m: Option<&str>, s: Option<&str>) -> Cube {
        Cube { mode: m.map(String::from), scene: s.map(String::from) }
    }

    #[test]
    fn a_strati() {
        let c = cues();
        let a = c.as_array().unwrap();
        let (s5, _) = layered(a, 5.0, &ids(&["c1", "c2"]));
        assert_eq!(s5, vec![("c1".into(), cube(Some("scene"), Some("cerchio"))), ("c2".into(), cube(Some("scene"), Some("cerchio")))]);
        let (s25, cue) = layered(a, 25.0, &ids(&["c1", "c2"]));
        assert_eq!(cue, 2);
        assert_eq!(s25[1].1, cube(Some("patchdeck"), Some("spirale")));
        assert_eq!(layered(a, 35.0, &ids(&["c1", "c2"])).0[0].1, cube(Some("off"), Some("spirale")));
        assert_eq!(layered(a, -1.0, &ids(&["c1"])).1, -1);
    }

    #[test]
    fn comandi() {
        let c = cues();
        let scenes = vec![json!({ "id": "cerchio", "name": "Cerchio" }), json!({ "id": "spirale", "name": "Spirale" })];
        let (next, _) = layered(c.as_array().unwrap(), 5.0, &ids(&["c1"]));
        assert_eq!(commands(&HashMap::new(), &next, &scenes), vec![json!({ "action": "scene", "cube": "c1", "scene": scenes[0], "mode": false }), json!({ "action": "mode", "cube": "c1", "value": "scene" })]);
        let prev = HashMap::from([("c1".to_string(), cube(Some("scene"), Some("cerchio")))]);
        assert!(commands(&prev, &next, &scenes).is_empty());
        let ghost = vec![("c1".to_string(), cube(None, Some("sparita")))];
        assert!(commands(&HashMap::new(), &ghost, &scenes).is_empty());
    }

    #[test]
    fn scena_composta() {
        let a = json!({ "id": "a", "name": "Linee", "strokes": [{ "pts": [[0, 0], [1, 0]] }] });
        let c = json!({ "id": "c", "name": "Linee e punti", "layers": [{ "ref": "a", "x": 0.2, "scale": 0.5 }, { "ref": "tolta" }, { "ref": "c" }] });
        let cmds = commands(&HashMap::new(), &[("c1".into(), cube(Some("scene"), Some("c")))], &[a.clone(), c]);
        let sc = &cmds.iter().find(|x| x["action"] == "scene").unwrap()["scene"];
        assert_eq!(*sc, json!({ "id": "c", "name": "Linee e punti", "layers": [{ "scene": a, "x": 0.2, "y": 0.0, "scale": 0.5, "rotate": 0.0, "bright": 1 }] }));
    }

    #[test]
    fn audio_e_preset() {
        let scenes = vec![json!({ "id": "a", "strokes": [{ "pts": [[0, 0], [1, 0]] }] })];
        let by: HashMap<String, &Value> = scenes.iter().map(|s| (s["id"].as_str().unwrap().to_string(), s)).collect();
        let r = resolve(&json!({ "id": "c", "name": "C", "layers": [{ "ref": "a" }], "audio": { "amount": 0.7, "to": "brightness" } }), &by);
        assert_eq!(r["audio"], json!({ "amount": 0.7, "to": "brightness" }));
        assert!(resolve(&json!({ "id": "c", "layers": [{ "ref": "a" }] }), &by).get("audio").is_none());
        let presets = json!([{ "id": "lp1", "name": "Complessa", "values": { "pps": 20000, "blank_shift": 4 } }]);
        let s = with_presets(&json!([{ "id": "a", "preset": "lp1", "strokes": [] }, { "id": "b", "strokes": [] }, { "id": "c", "preset": "lp1", "layers": [{ "ref": "b" }] }]), &presets);
        assert_eq!(s[0]["render"], json!({ "pps": 20000, "blank_shift": 4 }));
        assert!(s[1].get("render").is_none());
        let by: HashMap<String, &Value> = s.iter().map(|x| (x["id"].as_str().unwrap().to_string(), x)).collect();
        assert_eq!(resolve(&s[2], &by)["render"], json!({ "pps": 20000, "blank_shift": 4 }));
    }
}
