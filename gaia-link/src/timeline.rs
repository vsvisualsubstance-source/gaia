//! Tracce della timeline dello show lette dal progetto aperto nella Plancia (layout condiviso del
//! bridge), come le disegna la Plancia (plancia/src/43-timeline-tracks.js). Niente interfaccia qui:
//! la usano l'app Show e la vista semplificata della Regia video.
//!
//! Le cue si modificano nella Plancia; qui si leggono soltanto. Un blocco dura fino alla cue dopo
//! della stessa traccia, o fino a `until` se finisce prima (bordo destro spostato nella Plancia).

use serde_json::{Value, json};

/// come si accende e si spegne una traccia (LIVE / TIMELINE)
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)] // None e id: per la vista della Regia video
pub enum Toggle {
    /// nessun interruttore
    None,
    /// servizio di DMX Master: `show_active` (luci), `show_mute_chases`, `show_mute_effects` (acceso = muto)
    Td(&'static str, bool),
    /// flag `active` del documento della traccia nel layout (lo segue il bridge)
    Doc(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub t0: f64,
    pub t1: f64,
    pub label: String,
    /// miniatura come sfondo (3/12): "src:<sorgente del motore video>" o "pd:<patch di PatchDeck>", o ""
    pub thumb: String,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Lane {
    pub id: &'static str,
    pub name: &'static str,
    pub blocks: Vec<Block>,
    pub toggle: Toggle,
    /// stato del documento (solo Toggle::Doc); per le luci lo dice DMX Master
    pub doc_active: Option<bool>,
}

/// cue della traccia luci (la "scaletta" del GO dell'orologio)
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub t: f64,
    pub name: String,
    pub scene: String,
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)] // bpm: solo nell'app Show
pub struct Show {
    pub project: String,
    pub duration: f64,
    pub bpm: f64,
    pub lanes: Vec<Lane>,
    pub cues: Vec<Cue>,
}

/// "m:ss[.ff] nome > bersagli" (parseCues della Plancia)
pub fn parse_cues(text: &str) -> Vec<Cue> {
    let mut out: Vec<Cue> = text
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let (time, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
            let (m, s) = time.split_once(':')?;
            let t = m.parse::<f64>().ok()? * 60.0 + s.parse::<f64>().ok()?;
            let (name, targets) = rest.split_once('>').unwrap_or((rest, ""));
            let scene = targets.split(';').map(str::trim).find(|x| x.starts_with('@') && x.len() > 1).map(|x| x[1..].trim().to_string()).unwrap_or_default();
            let name = name.trim();
            Some(Cue { t, name: if name.is_empty() { "Cue".into() } else { name.into() }, scene })
        })
        .collect();
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    out
}

/// blocchi da cue ordinate: fino alla cue dopo, o a `until` se prima
type Cue4 = (f64, Option<f64>, String, String);

fn blocks(cues: &[Cue4], dur: f64) -> Vec<Block> {
    let mut s: Vec<&Cue4> = cues.iter().filter(|c| c.0.is_finite()).collect();
    s.sort_by(|a, b| a.0.total_cmp(&b.0));
    (0..s.len())
        .map(|i| {
            let (t, until, label, thumb) = s[i];
            let next = s.get(i + 1).map(|n| n.0).unwrap_or(dur.max(*t));
            let end = until.filter(|u| *u > *t && *u < next).unwrap_or(next);
            Block { t0: *t, t1: end, label: label.clone(), thumb: thumb.clone() }
        })
        .collect()
}

/// generatori del motore video (hanno una miniatura fatta una volta, plancia/thumbs)
const GENS: [&str; 11] = ["plasma", "tunnel", "gradient", "bars", "grid", "particles", "noise", "strobe", "testcard", "solid", "black"];

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(|a| a.as_slice()).unwrap_or(&[])
}

fn name_by_id(list: &Value, id: &str) -> Option<String> {
    arr(list).iter().find(|x| x["id"].as_str() == Some(id)).and_then(|x| x["name"].as_str()).map(String::from)
}

/// sorgente del motore video in parole (m:cartella/file.mp4 -> file.mp4, ndi:X -> NDI X)
pub fn src_label(src: &str) -> String {
    if let Some(f) = src.strip_prefix("m:") {
        return f.rsplit('/').next().unwrap_or(f).to_string();
    }
    if let Some(n) = src.strip_prefix("ndi:") {
        return format!("NDI {n}");
    }
    if let Some(n) = src.strip_prefix("cam:") {
        return format!("Webcam {n}");
    }
    if src == "stop" || src.is_empty() {
        return "■ Nero".into();
    }
    let mut c = src.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// traccia luci: la timeline dello show (widget timeline con addr "/show") nelle pagine del progetto
fn show_widget(l: &Value) -> Option<&Value> {
    arr(&l["pages"]).iter().flat_map(|p| arr(&p["widgets"]).iter()).find(|w| w["type"] == "timeline" && w["addr"] == "/show")
}

/// l'orologio sta suonando la timeline di questo progetto? Il suo nome comincia col nome del progetto
/// ("t1 · Timeline show"): se no DMX Master ha ancora quella di un altro (non mandata con ⇪ TD) e
/// come nella Plancia (tdOwnsTimeline) si mostra quella del progetto, con la sua durata
pub fn clock_follows(l: &Value, clock_name: &str) -> bool {
    let p = l["_projectName"].as_str().unwrap_or("").trim();
    let n = clock_name.trim();
    p.is_empty() || n.is_empty() || n == p || n.starts_with(&format!("{p} "))
}

/// tutte le tracce del progetto; `clock_len` = durata dell'orologio (vale quella, se c'e')
pub fn from_layout(l: &Value, clock_len: f64) -> Show {
    let w = show_widget(l);
    let duration = if clock_len > 0.0 { clock_len } else { w.and_then(|w| w["duration"].as_f64()).filter(|d| *d > 0.0).unwrap_or(60.0) };
    let bpm = w.and_then(|w| w["bpm"].as_f64()).unwrap_or(0.0);
    let cues = parse_cues(w.and_then(|w| w["cues"].as_str()).unwrap_or(""));
    let doc = |k: &str| &l[k];
    let list = |k: &str| arr(&doc(k)["cues"]).to_vec();
    let until = |c: &Value| c["until"].as_f64();
    let time = |c: &Value| c["time"].as_f64().unwrap_or(f64::NAN);
    let lab = |c: &Value, d: String| c["label"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or(d);

    let mut lanes = Vec::new();
    // miniatura: l'anteprima della scena che la Plancia consegna al bridge ("scene:<id>")
    let luci: Vec<Cue4> = cues
        .iter()
        .map(|c| {
            let label = if c.scene.is_empty() || c.scene == c.name { c.name.clone() } else { format!("{} · {}", c.name, c.scene) };
            (c.t, None, label, if c.scene.is_empty() { String::new() } else { format!("scene:{}", c.scene) })
        })
        .collect();
    lanes.push(Lane { id: "luci", name: "LUCI", blocks: blocks(&luci, duration), toggle: Toggle::Td("show_active", false), doc_active: None });

    let chase: Vec<_> = list("chaseTimeline")
        .iter()
        .map(|c| {
            let id = c["chase"].as_str().unwrap_or("");
            (time(c), until(c), if id == "off" { "■ Fermo".into() } else { name_by_id(&l["chases"], id).unwrap_or_else(|| "?".into()) }, String::new())
        })
        .collect();
    lanes.push(Lane { id: "chase", name: "SEQUENZE", blocks: blocks(&chase, duration), toggle: Toggle::Td("show_mute_chases", true), doc_active: None });

    let fx: Vec<_> = list("fxTimeline")
        .iter()
        .map(|c| {
            let n: Vec<String> = arr(&c["effects"]).iter().filter_map(|e| e.as_str()).map(|id| name_by_id(&l["lightFx"], id).unwrap_or_else(|| "?".into())).collect();
            (time(c), until(c), if n.is_empty() { "Nessuno".into() } else { n.join(" + ") }, String::new())
        })
        .collect();
    lanes.push(Lane { id: "fx", name: "EFFETTI", blocks: blocks(&fx, duration), toggle: Toggle::Td("show_mute_effects", true), doc_active: None });

    let doc_lane = |id: &'static str, name: &'static str, key: &'static str, label: &dyn Fn(&Value) -> String| {
        // miniature: clip e generatori del motore video, patch di PatchDeck
        let thumb = |c: &Value| match id {
            "vmotore" => c["src"].as_str().filter(|x| x.starts_with("m:") || GENS.contains(x)).map(|x| format!("src:{x}")).unwrap_or_default(),
            "video" => c["patch"].as_u64().filter(|n| *n > 0).map(|n| format!("pd:{n}")).unwrap_or_default(),
            "laser" => c["scene"].as_str().filter(|x| !x.is_empty() && c["mode"] == "scene").map(|x| format!("laser:{x}")).unwrap_or_default(),
            _ => String::new(),
        };
        let b: Vec<_> = list(key).iter().map(|c| (time(c), until(c), label(c), thumb(c))).collect();
        Lane { id, name, blocks: blocks(&b, duration), toggle: Toggle::Doc(key), doc_active: Some(doc(key)["active"].as_bool().unwrap_or(false)) }
    };
    lanes.push(doc_lane("motion", "TESTE MOV.", "headTimeline", &|c| {
        let id = c["scene"].as_str().unwrap_or("");
        if id == "off" { "■ Fermo".into() } else { name_by_id(&l["headMotions"], id).unwrap_or_else(|| "?".into()) }
    }));
    lanes.push(doc_lane("video", "PATCHDECK", "videoTimeline", &|c| lab(c, "PatchDeck".into())));
    lanes.push(doc_lane("vmotore", "VIDEO MOTORE", "engineVideoTimeline", &|c| lab(c, src_label(c["src"].as_str().unwrap_or("")))));
    // 12/12: montaggio della Regia del progetto (regiaSet nel layout dello show, regia.rs). Le clip
    // dei canali possono sovrapporsi: qui una fila sola, con il canale nell'etichetta. LIVE /
    // TIMELINE: `regiaTimeline.active` (l'app Show accende o spegne vtl.follow nel motore)
    if l["regiaSet"].is_object() {
        let b = crate::regia::blocks(&l["regiaSet"]).into_iter().map(|(t0, t1, label)| Block { t0, t1: t1.min(duration.max(t0)), label, thumb: String::new() }).collect();
        lanes.push(Lane { id: "regia", name: "REGIA", blocks: b, toggle: Toggle::Doc("regiaTimeline"), doc_active: Some(doc("regiaTimeline")["active"].as_bool().unwrap_or(false)) });
    }
    lanes.push(doc_lane("audio", "AUDIO", "audioTimeline", &|c| {
        let k = c["src"]["kind"].as_str().unwrap_or("");
        lab(c, match k { "playlist" => "Playlist".into(), "stop" => "■ Stop".into(), _ => "Brano".into() })
    }));
    lanes.push(doc_lane("laser", "LASER", "laserTimeline", &|c| {
        let id = c["scene"].as_str().unwrap_or("");
        lab(c, name_by_id(&l["laserScenes"], id).unwrap_or_else(|| "Laser".into()))
    }));

    let project = l["_projectName"].as_str().unwrap_or("").to_string();
    Show { project, duration, bpm, lanes, cues }
}

impl Show {
    /// indice del blocco in onda in una traccia al tempo t
    pub fn now(&self, lane: usize, t: f64) -> Option<usize> {
        self.lanes.get(lane)?.blocks.iter().position(|b| t >= b.t0 && t < b.t1)
    }
}

/// patch del layout per accendere o spegnere una traccia col flag `active` (Toggle::Doc)
pub fn doc_patch(l: &Value, key: &str, on: bool) -> Value {
    let mut d = if l[key].is_object() { l[key].clone() } else { json!({ "cues": [] }) };
    d["active"] = json!(on);
    // come la Plancia: il movimento delle teste lo esegue il motore su OPS
    if key == "headTimeline" && on {
        d["engine"] = json!("ops");
    }
    json!({ "layout": { "set": { key: d }, "del": [] } })
}

/// interruttore di una traccia: testo, la traccia segue la timeline, si puo' toccare, domanda di
/// conferma. `td` = servizio di DMX Master (Some(acceso))
pub fn lane_state(l: &Lane, td: impl Fn(&str) -> Option<bool>) -> (String, bool, bool, String) {
    let s = |a: &str, run: bool, ask: &str| (a.to_string(), run, true, ask.to_string());
    match l.toggle {
        Toggle::None => (String::new(), true, false, String::new()),
        Toggle::Td(svc, mute) => match td(svc) {
            None => ("?".into(), false, false, String::new()),
            Some(true) if mute => s("MUTO", false, "→ TIMELINE?"),
            Some(false) if mute => s("TIMELINE", true, "MUTO?"),
            Some(true) => s("TIMELINE", true, "→ LIVE?"),
            Some(false) => s("LIVE", false, "→ TIMELINE?"),
        },
        Toggle::Doc(_) if l.doc_active == Some(true) => s("TIMELINE", true, "→ LIVE?"),
        Toggle::Doc(_) => s("LIVE", false, "→ TIMELINE?"),
    }
}

/// tocco sull'interruttore: servizio di DMX Master o flag `active` del documento della traccia
pub fn toggle(link: &crate::link::Link, l: &Lane) -> Result<(), &'static str> {
    match l.toggle {
        Toggle::None => Ok(()),
        Toggle::Td(svc, _) => {
            let on = link.sh.lock().unwrap().td_service(svc).ok_or("Stato di DMX Master non disponibile")?;
            link.td_set(svc, !on)
        }
        // show caricato: l'interruttore e' quello dello show nel bridge, non del progetto aperto
        Toggle::Doc(key) if link.sh.lock().unwrap().run.is_some() => {
            let r = link.json("/api/show/run/active", Some(&json!({ "key": key, "on": l.doc_active != Some(true) })), 5).ok_or("Plancia (bridge) non raggiungibile")?;
            if r["ok"] == true { Ok(()) } else { Err("Lo show caricato non accetta il cambio") }
        }
        Toggle::Doc(key) => {
            let layout = link.sh.lock().unwrap().layout.clone();
            link.patch_layout(doc_patch(&layout, key, l.doc_active != Some(true)))
        }
    }
}

/// una scena di DMX Master
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub id: String,
    pub index: i64,
    pub label: String,
}

/// catalogo delle scene di DMX Master (`show_scene_catalog`), in ordine di indice (tdSceneList)
pub fn scene_catalog(c: &Value) -> Vec<Scene> {
    let mut out: Vec<Scene> = arr(c)
        .iter()
        .filter_map(|s| {
            let id = match &s["id"] {
                Value::String(x) => x.clone(),
                Value::Number(n) => n.to_string(),
                _ => return None,
            };
            let index = s["index"].as_f64().filter(|x| x.is_finite())? as i64;
            let label = s["label"].as_str().filter(|l| !l.is_empty()).map(String::from).unwrap_or_else(|| id.clone());
            Some(Scene { id, index, label })
        })
        .collect();
    out.sort_by_key(|s| s.index);
    out
}

/// scaletta del progetto (projSceneList della Plancia): `sceneSetlist` in quell'ordine, senza le
/// scene che DMX Master non ha piu'; senza scaletta tutte tranne le nascoste (`sceneHidden`)
pub fn setlist(l: &Value, all: &[Scene]) -> Vec<Scene> {
    if let Some(ids) = l["sceneSetlist"].as_array() {
        return ids.iter().filter_map(|id| id.as_str()).filter_map(|id| all.iter().find(|s| s.id == id).cloned()).collect();
    }
    let hidden: Vec<&str> = arr(&l["sceneHidden"]).iter().filter_map(|x| x.as_str()).collect();
    all.iter().filter(|s| !hidden.contains(&s.id.as_str())).cloned().collect()
}

/// GO delle scene: la prossima dopo quella attiva (o la prima); BACK: quella prima dell'attiva
/// (csState / csBackPos della Plancia). Posizioni nella scaletta.
pub fn scene_next(list: &[Scene], active: Option<i64>) -> Option<usize> {
    if list.is_empty() {
        return None;
    }
    let ai = active.and_then(|a| list.iter().position(|s| s.index == a));
    Some(ai.map(|i| (i + 1) % list.len()).unwrap_or(0))
}

pub fn scene_back(list: &[Scene], active: Option<i64>, next: Option<usize>) -> Option<usize> {
    if list.is_empty() {
        return None;
    }
    match active.and_then(|a| list.iter().position(|s| s.index == a)) {
        Some(i) if i > 0 => Some(i - 1),
        Some(_) => None,
        None => next.map(|n| if n > 0 { n - 1 } else { list.len() - 1 }),
    }
}

/// tempo come nella Plancia: m:ss
pub fn mmss(t: f64) -> String {
    let t = t.max(0.0);
    let m = (t / 60.0).floor() as u64;
    let s = t - m as f64 * 60.0;
    format!("{m}:{:04.1}", s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Value {
        json!({
            "_projectName": "t1",
            "pages": [{ "name": "Timeline", "widgets": [{ "type": "timeline", "addr": "/show", "duration": 60, "bpm": 120,
                "cues": "0:00 Scena Rosso > @Rosso\n0:10 Blu > @Blu; fade=2\n0:20.5 Fine" }] }],
            "chases": [{ "id": "c1", "name": "Giro" }],
            "chaseTimeline": { "cues": [{ "time": 5, "chase": "c1", "until": 8 }, { "time": 30, "chase": "off" }] },
            "lightFx": [{ "id": "f1", "name": "Onda" }, { "id": "f2", "name": "Scintille" }],
            "fxTimeline": { "cues": [{ "time": 0, "effects": ["f1", "f2"] }] },
            "engineVideoTimeline": { "active": true, "cues": [{ "time": 0, "src": "ndi:MSI (A)" }, { "time": 10, "src": "m:prove/clip1.mp4", "label": "" }] },
            "laserTimeline": { "active": false, "cues": [] }
        })
    }

    #[test]
    fn cue_della_plancia() {
        let c = parse_cues("0:10 Blu > @Blu; fade=2\n0:00 Rosso > @Rosso\nnon una cue\n1:02.5 Fine");
        assert_eq!(c.iter().map(|c| c.t).collect::<Vec<_>>(), vec![0.0, 10.0, 62.5]);
        assert_eq!((c[1].name.as_str(), c[1].scene.as_str()), ("Blu", "Blu"));
        assert_eq!(c[2].scene, "");
    }

    #[test]
    fn tracce() {
        let s = from_layout(&layout(), 0.0);
        assert_eq!((s.project.as_str(), s.duration, s.bpm), ("t1", 60.0, 120.0));
        let names: Vec<&str> = s.lanes.iter().map(|l| l.name).collect();
        assert_eq!(names, ["LUCI", "SEQUENZE", "EFFETTI", "TESTE MOV.", "PATCHDECK", "VIDEO MOTORE", "AUDIO", "LASER"]);
        // con il montaggio della Regia: la traccia REGIA dopo VIDEO MOTORE, col suo interruttore
        let mut l2 = layout();
        l2["regiaSet"] = json!({ "tl": { "tracks": [{ "type": "clip", "ch": 0, "items": [{ "t": 2, "d": 3, "src": "plasma" }] }] } });
        l2["regiaTimeline"] = json!({ "active": true });
        let s2 = from_layout(&l2, 0.0);
        let r = s2.lanes.iter().position(|x| x.id == "regia").unwrap();
        assert_eq!(s2.lanes[r - 1].id, "vmotore");
        assert_eq!(s2.lanes[r].blocks[0].t0, 2.0);
        assert_eq!(s2.lanes[r].blocks[0].t1, 5.0);
        assert!(s2.lanes[r].blocks[0].label.starts_with("CH1 · "));
        assert_eq!(s2.lanes[r].toggle, Toggle::Doc("regiaTimeline"));
        assert_eq!(s2.lanes[r].doc_active, Some(true));
        // luci: fino alla cue dopo, l'ultima fino in fondo
        let luci = &s.lanes[0].blocks;
        assert_eq!((luci[0].t1, luci[2].t1), (10.0, 60.0));
        assert_eq!(luci[0].label, "Scena Rosso · Rosso");
        // sequenza che finisce prima (until), poi Fermo
        let ch = &s.lanes[1].blocks;
        assert_eq!((ch[0].t0, ch[0].t1, ch[0].label.as_str()), (5.0, 8.0, "Giro"));
        assert_eq!(ch[1].label, "■ Fermo");
        assert_eq!(s.lanes[2].blocks[0].label, "Onda + Scintille");
        let vm = &s.lanes[5];
        assert_eq!((vm.blocks[0].label.as_str(), vm.blocks[1].label.as_str(), vm.doc_active), ("NDI MSI (A)", "clip1.mp4", Some(true)));
        assert_eq!(s.lanes[7].doc_active, Some(false));
        // in onda a 6 s: luci cue 0, sequenza Giro; a 9 s la sequenza e' finita (vuoto)
        assert_eq!((s.now(0, 6.0), s.now(1, 6.0), s.now(1, 9.0)), (Some(0), Some(0), None));
        // la durata dell'orologio vale piu' di quella del widget
        assert_eq!(from_layout(&layout(), 90.0).duration, 90.0);
    }

    #[test]
    fn scaletta_delle_scene() {
        let cat = json!([{ "id": "Blu", "index": 2, "label": "Blu" }, { "id": "Rosso", "index": 1, "label": "" }, { "id": "Verde", "index": 3, "label": "Verde" }, { "id": "rotta" }]);
        let all = scene_catalog(&cat);
        assert_eq!(all.iter().map(|s| (s.index, s.label.as_str())).collect::<Vec<_>>(), vec![(1, "Rosso"), (2, "Blu"), (3, "Verde")]);
        // scaletta: ordine del progetto, scene sparite ignorate
        let l = json!({ "sceneSetlist": ["Verde", "Nuova", "Rosso"] });
        let s = setlist(&l, &all);
        assert_eq!(s.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["Verde", "Rosso"]);
        // senza scaletta: tutte tranne le nascoste
        assert_eq!(setlist(&json!({ "sceneHidden": ["Blu"] }), &all).len(), 2);
        // GO dopo l'attiva (in giro), BACK prima dell'attiva
        assert_eq!(scene_next(&s, Some(3)), Some(1));
        assert_eq!(scene_next(&s, Some(1)), Some(0));
        assert_eq!(scene_next(&s, Some(99)), Some(0));
        assert_eq!(scene_back(&s, Some(1), Some(0)), Some(0));
        assert_eq!(scene_back(&s, Some(3), Some(1)), None);
        assert_eq!(scene_back(&s, None, Some(0)), Some(1));
    }

    #[test]
    fn interruttori() {
        let l = layout();
        let p = doc_patch(&l, "laserTimeline", true);
        assert_eq!(p["layout"]["set"]["laserTimeline"]["active"], true);
        let p = doc_patch(&l, "headTimeline", true);
        assert_eq!((p["layout"]["set"]["headTimeline"]["active"].clone(), p["layout"]["set"]["headTimeline"]["engine"].clone()), (json!(true), json!("ops")));
        assert_eq!(mmss(62.5), "1:02.5");
        assert!(clock_follows(&l, "t1 · Timeline show") && !clock_follows(&l, "t2 · Timeline show") && clock_follows(&l, ""));
        let s = from_layout(&l, 0.0);
        let st = |i: usize, td: Option<bool>| lane_state(&s.lanes[i], |_| td).0;
        assert_eq!((st(0, Some(false)), st(1, Some(true)), st(5, None), st(7, None)), ("LIVE".into(), "MUTO".into(), "TIMELINE".into(), "LIVE".into()));
    }
}
