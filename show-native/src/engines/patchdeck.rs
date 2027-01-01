//! Traccia VIDEO di PatchDeck eseguita dall'app Show (3/12/2026, fase 2). Stessi calcoli di
//! plancia/video-timeline.js (stato a strati, dissolvenze con deck_mix, precarica sul deck nascosto,
//! patch in errore, tabella delle patch): ai tempi delle cue manda a PatchDeck gli stessi comandi del
//! tablet (load_x<n>_<a|b>, deck_a/deck_b, deck_mix, effetti). Il bridge, finche' l'app Show ha il
//! permesso per `videoTimeline`, non manda niente.

use gaia_link::link::Link;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub const FX: [&str; 5] = ["edge", "feedback", "fb_scale", "fb_blur", "mirror"];
pub const CUE_TABLE_TOPIC: &str = "gaia/show/video/cue_table";

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).filter(|x| x.is_finite())
}
fn patch_of(c: &Value) -> Option<i64> {
    num(&c["patch"]).filter(|p| p.fract() == 0.0 && *p > 0.0).map(|p| p as i64)
}
fn deck_of(c: &Value) -> String {
    c["deck"].as_str().unwrap_or("").to_uppercase()
}
fn mix_of(show: &str) -> Option<f64> {
    match show {
        "A" => Some(0.0),
        "B" => Some(1.0),
        "AB" => Some(0.5),
        _ => None,
    }
}

/// stato video al tempo t (layeredVideoState)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct St {
    pub patch_a: Option<i64>,
    pub patch_b: Option<i64>,
    pub show_a: Option<bool>,
    pub show_b: Option<bool>,
    pub fx: BTreeMap<String, f64>,
    pub cue: i64,
    pub mix: Option<f64>,
}

impl St {
    pub fn empty() -> St {
        St { cue: -1, ..Default::default() }
    }
    fn patch(&mut self, d: &str) -> &mut Option<i64> {
        if d == "A" { &mut self.patch_a } else { &mut self.patch_b }
    }
    fn show(&self, d: &str) -> Option<bool> {
        if d == "A" { self.show_a } else { self.show_b }
    }
}

pub fn layered(cues: &[Value], t: f64, preload: f64) -> St {
    let mut st = St::empty();
    let mut list: Vec<(usize, f64, &Value)> = cues.iter().enumerate().filter_map(|(i, c)| num(&c["time"]).map(|tm| (i, tm, c))).collect();
    list.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let mut next = list.len();
    for (k, (i, tm, c)) in list.iter().enumerate() {
        if *tm > t + 1e-6 {
            next = k;
            break;
        }
        st.cue = *i as i64;
        let deck = deck_of(c);
        if let Some(p) = patch_of(c).filter(|_| deck == "A" || deck == "B") {
            *st.patch(&deck) = Some(p);
        }
        if let Some(show) = c["show"].as_str().filter(|s| ["A", "B", "AB", "none"].contains(s)) {
            let fade = num(&c["fade"]).filter(|f| *f > 0.0).unwrap_or(0.0);
            let target = mix_of(show);
            if fade > 0.0 && (show == "A" || show == "B") && t < tm + fade {
                // in dissolvenza: si parte dal mix di prima (o dal deck che si vedeva)
                let tg = target.unwrap_or(0.0);
                let from = st.mix.unwrap_or(if st.show_b == Some(true) && st.show_a != Some(true) {
                    1.0
                } else if st.show_a == Some(true) && st.show_b != Some(true) {
                    0.0
                } else {
                    1.0 - tg
                });
                let k = ((t - tm) / fade).clamp(0.0, 1.0);
                st.show_a = Some(true);
                st.show_b = Some(true);
                st.mix = Some(((from + (tg - from) * k) * 1000.0).round() / 1000.0);
            } else {
                st.show_a = Some(show == "A" || show == "AB");
                st.show_b = Some(show == "B" || show == "AB");
                if target.is_some() {
                    st.mix = target;
                }
            }
        }
        for k in FX {
            if let Some(v) = num(&c["fx"][k]) {
                st.fx.insert(k.to_string(), v.clamp(0.0, 1.0));
            }
        }
    }
    if preload > 0.0 {
        // nascosto = spento, oppure acceso ma con peso 0 nel mix (A pesa 1-mix, B pesa mix)
        let hidden = |st: &St, d: &str| {
            st.show(d) == Some(false) || (st.show(d) == Some(true) && st.mix.is_some_and(|m| (if d == "A" { 1.0 - m } else { m }) <= 0.001))
        };
        let (mut done_a, mut done_b) = (false, false);
        for (_, tm, c) in list.iter().skip(next) {
            if *tm > t + preload {
                break;
            }
            let d = deck_of(c);
            let done = if d == "A" { &mut done_a } else if d == "B" { &mut done_b } else { continue };
            if let Some(p) = patch_of(c).filter(|_| !*done) {
                *done = true; // solo la prima cue del deck nella finestra
                if hidden(&st, &d) {
                    *st.patch(&d) = Some(p);
                }
            }
        }
    }
    st
}

/// comandi PatchDeck per passare da `prev` (gia' mandato) a `next` (videoCommands)
pub fn commands(prev: &St, next: &St, mix: bool) -> Vec<Value> {
    let mut out = Vec::new();
    for (d, p, pp, s, ps) in [("a", next.patch_a, prev.patch_a, next.show_a, prev.show_a), ("b", next.patch_b, prev.patch_b, next.show_b, prev.show_b)] {
        let s = s.filter(|s| Some(*s) != ps);
        // 31/12: accendendo un deck PatchDeck ci rimette l'ultima patch che aveva, e quella precaricata
        // si perde (show con sempre le stesse due patch): prima si accende, poi si carica, sempre
        if s == Some(true) {
            out.push(json!({ "action": "enable", "service": format!("deck_{d}") }));
        }
        if let Some(p) = p.filter(|p| Some(*p) != pp || s == Some(true)) {
            out.push(json!({ "action": "enable", "service": format!("load_x{p}_{d}") }));
        }
        if s == Some(false) {
            out.push(json!({ "action": "disable", "service": format!("deck_{d}") }));
        }
    }
    if let Some(m) = next.mix.filter(|m| mix && prev.mix.is_none_or(|p| (m - p).abs() >= 0.005)) {
        out.push(json!({ "action": "set", "param": "deck_mix", "value": m }));
    }
    for k in FX {
        if let Some(v) = next.fx.get(k).filter(|v| prev.fx.get(k) != Some(v)) {
            out.push(json!({ "action": "set", "param": k, "value": v }));
        }
    }
    out
}

/// patch in errore secondo PatchDeck (nota TD 74): la cue non la carica, il deck resta com'e'
pub fn drop_blocked(st: &mut St, report: &Value, sent: &St) -> Vec<i64> {
    let bad: Vec<i64> = report["patches"].as_array().map(|a| a.iter().filter(|p| p["state"] == "error").filter_map(|p| num(&p["patch"]).map(|x| x as i64)).collect()).unwrap_or_default();
    let mut hit = Vec::new();
    if let Some(p) = st.patch_a.filter(|p| bad.contains(p)) {
        hit.push(p);
        st.patch_a = sent.patch_a;
    }
    if let Some(p) = st.patch_b.filter(|p| bad.contains(p)) {
        hit.push(p);
        st.patch_b = sent.patch_b;
    }
    hit
}

/// tabella delle patch dello show per PatchDeck (videoCueTable)
pub fn cue_table(cues: &[Value], label_of: impl Fn(i64) -> String) -> Value {
    let mut list: Vec<(f64, String, i64, String)> = cues
        .iter()
        .filter_map(|c| {
            let d = deck_of(c);
            let p = patch_of(c)?;
            (d == "A" || d == "B").then(|| (num(&c["time"]), d, p, c["label"].as_str().unwrap_or("").to_string())).and_then(|(t, d, p, l)| t.map(|t| (t, d, p, l)))
        })
        .collect();
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut patches: Vec<Value> = Vec::new();
    for (t, d, p, _) in &list {
        match patches.iter_mut().find(|x| x["patch"] == *p) {
            Some(x) => {
                x["uses"] = json!(x["uses"].as_i64().unwrap_or(0) + 1);
                if !x["decks"].as_array().unwrap().iter().any(|y| y == d) {
                    x["decks"].as_array_mut().unwrap().push(json!(d));
                }
            }
            None => patches.push(json!({ "patch": p, "name": label_of(*p), "first_time": t, "uses": 1, "decks": [d] })),
        }
    }
    let cues: Vec<Value> = list.iter().map(|(t, d, p, l)| json!({ "time": t, "deck": d, "patch": p, "label": l, "name": label_of(*p) })).collect();
    json!({ "cues": cues, "patches": patches })
}

/// stato per l'interfaccia
#[derive(Clone, Default)]
pub struct Status {
    pub label: String,
    pub deck_a: Option<i64>,
    pub deck_b: Option<i64>,
    pub blocked: Vec<i64>,
    pub clock: bool,
}

/// esecutore: segue l'orologio dello show, 10 volte al secondo come il bridge
pub struct PatchDeck {
    pub device: String,
    preload: f64,
    sent: St,
    was_active: bool,
    table_key: String,
    last: Option<Instant>,
    pub status: Status,
}

impl PatchDeck {
    pub fn new(device: String) -> PatchDeck {
        PatchDeck { device, preload: 2.0, sent: St::empty(), was_active: false, table_key: String::new(), last: None, status: Status::default() }
    }

    /// lasciata al bridge (o show scaricato): alla ripresa si rimanda tutto, tabella compresa
    pub fn release(&mut self) {
        self.sent = St::empty();
        self.was_active = false;
        self.table_key.clear();
    }

    pub fn tick(&mut self, l: &Link, doc: &Value) {
        if self.last.is_some_and(|t| t.elapsed() < Duration::from_millis(100)) {
            return;
        }
        self.last = Some(Instant::now());
        let (clock, matrix, report, mqtt) = {
            let sh = l.sh.lock().unwrap();
            (sh.clock.clone(), sh.pd_matrix.get(&self.device).cloned().unwrap_or(Value::Null), sh.pd_preload.get(&self.device).cloned().unwrap_or(Value::Null), sh.mqtt_ok)
        };
        // come !!m.fx_params?.deck_mix in JS
        let dm = &matrix["fx_params"]["deck_mix"];
        let has_mix = !(dm.is_null() || *dm == json!(false) || dm.as_f64() == Some(0.0) || dm.as_str() == Some(""));
        let labels = &matrix["patch_labels"];
        let label_of = |n: i64| -> String {
            labels.as_array().and_then(|a| a.get((n - 1) as usize)).or_else(|| labels.get(n.to_string())).and_then(|x| x.as_str()).unwrap_or("").to_string()
        };
        let cues = doc["cues"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
        let active = doc["active"].as_bool().unwrap_or(false);
        // tabella delle patch (retained: un PatchDeck riavviato la ritrova), solo se cambia
        if mqtt {
            let body = json!({ "active": active, "preload_s": self.preload, "table": cue_table(cues, &label_of) });
            let key = body.to_string();
            if key != self.table_key {
                let mut msg = json!({ "v": 1, "ts": gaia_link::link::now_ms() as u64, "device_id": self.device, "active": active, "preload_s": self.preload });
                for (k, v) in body["table"].as_object().unwrap() {
                    msg[k] = v.clone();
                }
                if l.publish_retained(CUE_TABLE_TOPIC, &msg) {
                    self.table_key = key;
                }
            }
        }
        // orologio: vivo (arrivato da poco) o in volano fino a 10 minuti, come i follower del bridge
        let t = clock.as_ref().filter(|c| c.at.elapsed() < Duration::from_secs(600)).map(|c| c.pos());
        self.status.clock = clock.as_ref().is_some_and(|c| c.fresh());
        let mut label = String::new();
        if let (true, Some(t)) = (active, t) {
            if !self.was_active {
                self.sent = St::empty();
            }
            let mut st = layered(cues, t, self.preload);
            self.status.blocked = drop_blocked(&mut st, &report, &self.sent);
            let cmds = commands(&self.sent, &st, has_mix);
            if !cmds.is_empty() && mqtt {
                let topic = format!("gaia/device/{}/command", self.device);
                let ok = cmds.iter().all(|c| l.publish(&topic, c));
                if ok {
                    let s = &mut self.sent;
                    s.patch_a = st.patch_a.or(s.patch_a);
                    s.patch_b = st.patch_b.or(s.patch_b);
                    s.show_a = st.show_a.or(s.show_a);
                    s.show_b = st.show_b.or(s.show_b);
                    for (k, v) in &st.fx {
                        s.fx.insert(k.clone(), *v);
                    }
                    if has_mix {
                        s.mix = st.mix.or(s.mix);
                    }
                }
            }
            if st.cue >= 0 {
                label = cues.get(st.cue as usize).and_then(|c| c["label"].as_str()).unwrap_or("").to_string();
            }
        } else {
            self.status.blocked.clear();
        }
        self.was_active = active && t.is_some();
        self.status.label = label;
        self.status.deck_a = self.sent.patch_a;
        self.status.deck_b = self.sent.patch_b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(cues: &Value, t: f64) -> St {
        layered(cues.as_array().unwrap(), t, 0.0)
    }

    #[test]
    fn patch_in_errore() {
        let mut s = St { patch_a: Some(5), patch_b: Some(7), ..St::empty() };
        let sent = St { patch_a: Some(2), ..St::empty() };
        assert_eq!(drop_blocked(&mut s, &json!({"patches": [{"patch": 5, "state": "error"}, {"patch": 7, "state": "ready"}]}), &sent), vec![5]);
        assert_eq!((s.patch_a, s.patch_b), (Some(2), Some(7)));
        let mut n = St { patch_a: Some(5), ..St::empty() };
        assert!(drop_blocked(&mut n, &Value::Null, &sent).is_empty());
        assert!(drop_blocked(&mut n, &json!({"patches": [{"patch": 5, "state": "missing"}]}), &sent).is_empty());
    }

    #[test]
    fn tabella_delle_patch() {
        let c = json!([{ "time": 30, "deck": "b", "patch": 7 }, { "time": 10, "deck": "A", "patch": 3, "label": "Intro" }, { "time": 50, "deck": "A", "patch": 7 }, { "time": 60, "show": "A" }, { "time": 70, "deck": "A", "patch": null }]);
        let r = cue_table(c.as_array().unwrap(), |n| match n { 3 => "Nebbia".into(), 7 => "Onde".into(), _ => String::new() });
        let cues: Vec<(f64, String, i64, String, String)> = r["cues"].as_array().unwrap().iter().map(|c| (c["time"].as_f64().unwrap(), c["deck"].as_str().unwrap().into(), c["patch"].as_i64().unwrap(), c["name"].as_str().unwrap().into(), c["label"].as_str().unwrap().into())).collect();
        assert_eq!(cues, vec![(10.0, "A".into(), 3, "Nebbia".into(), "Intro".into()), (30.0, "B".into(), 7, "Onde".into(), String::new()), (50.0, "A".into(), 7, "Onde".into(), String::new())]);
        assert_eq!(r["patches"], json!([{ "patch": 3, "name": "Nebbia", "first_time": 10.0, "uses": 1, "decks": ["A"] }, { "patch": 7, "name": "Onde", "first_time": 30.0, "uses": 2, "decks": ["B", "A"] }]));
    }

    fn cues() -> Value {
        json!([
            { "time": 0, "label": "Intro", "deck": "A", "patch": 10, "show": "A", "fx": { "edge": 0.2 } },
            { "time": 10, "label": "B pronto", "deck": "B", "patch": 5 },
            { "time": 20, "label": "Stacco su B", "show": "B", "fx": { "mirror": 0.8 } },
            { "time": 30, "label": "Entrambi", "deck": "A", "patch": 12, "show": "AB", "fx": { "edge": 1 } }
        ])
    }

    #[test]
    fn stato_a_strati() {
        let c = cues();
        assert_eq!(st(&c, -1.0), St::empty());
        let s15 = st(&c, 15.0);
        assert_eq!((s15.patch_a, s15.patch_b, s15.show_a, s15.show_b, s15.cue), (Some(10), Some(5), Some(true), Some(false), 1));
        assert_eq!(s15.fx, BTreeMap::from([("edge".to_string(), 0.2)]));
        let s25 = st(&c, 25.0);
        assert_eq!((s25.show_a, s25.show_b, s25.fx.len()), (Some(false), Some(true), 2));
        let s35 = st(&c, 35.0);
        assert_eq!((s35.patch_a, s35.show_a, s35.show_b, s35.fx["edge"], s35.fx["mirror"]), (Some(12), Some(true), Some(true), 1.0, 0.8));
    }

    #[test]
    fn comandi_solo_quello_che_cambia() {
        let c = cues();
        assert_eq!(
            commands(&St::empty(), &st(&c, 0.0), false),
            vec![json!({"action": "enable", "service": "deck_a"}), json!({"action": "enable", "service": "load_x10_a"}), json!({"action": "disable", "service": "deck_b"}), json!({"action": "set", "param": "edge", "value": 0.2})]
        );
        let (a15, a25) = (st(&c, 15.0), st(&c, 25.0));
        assert_eq!(commands(&a15, &a25, false), vec![json!({"action": "disable", "service": "deck_a"}), json!({"action": "enable", "service": "deck_b"}), json!({"action": "enable", "service": "load_x5_b"}), json!({"action": "set", "param": "mirror", "value": 0.8})]);
        assert!(commands(&a25, &a25, false).is_empty());
        let back: Vec<String> = commands(&st(&c, 35.0), &a15, false).iter().map(|x| x["service"].as_str().or(x["param"].as_str()).unwrap().to_string()).collect();
        assert_eq!(back, vec!["load_x10_a", "deck_b", "edge"]);
    }

    #[test]
    fn effetti_e_cue_sbagliate() {
        let s = st(&json!([{ "time": 0, "deck": "C", "patch": 3, "fx": { "edge": 7, "blur": 1 } }, { "time": "x", "show": "A" }]), 5.0);
        assert_eq!((s.patch_a, s.patch_b, s.show_a), (None, None, None));
        assert_eq!(s.fx, BTreeMap::from([("edge".to_string(), 1.0)]));
    }

    #[test]
    fn dissolvenza_con_deck_mix() {
        let f = json!([{ "time": 0, "deck": "A", "patch": 1, "show": "A" }, { "time": 5, "deck": "B", "patch": 2 }, { "time": 10, "show": "B", "fade": 4 }, { "time": 20, "show": "A" }]);
        let s9 = st(&f, 9.0);
        assert_eq!((s9.show_a, s9.show_b, s9.mix), (Some(true), Some(false), Some(0.0)));
        let s12 = st(&f, 12.0);
        assert_eq!((s12.show_a, s12.show_b, s12.mix), (Some(true), Some(true), Some(0.5)));
        let s15 = st(&f, 15.0);
        assert_eq!((s15.show_a, s15.show_b, s15.mix), (Some(false), Some(true), Some(1.0)));
        assert_eq!(st(&f, 21.0).mix, Some(0.0));
        assert_eq!(commands(&s9, &s12, true), vec![json!({"action": "enable", "service": "deck_b"}), json!({"action": "enable", "service": "load_x2_b"}), json!({"action": "set", "param": "deck_mix", "value": 0.5})]);
        assert_eq!(commands(&s9, &s12, false), vec![json!({"action": "enable", "service": "deck_b"}), json!({"action": "enable", "service": "load_x2_b"})]);
        assert_eq!(commands(&s12, &s15, true), vec![json!({"action": "disable", "service": "deck_a"}), json!({"action": "set", "param": "deck_mix", "value": 1.0})]);
        assert!(commands(&s12, &St { mix: Some(0.502), ..s12.clone() }, true).is_empty());
    }

    #[test]
    fn precarica_sul_deck_nascosto() {
        let c = json!([{ "time": 0, "deck": "A", "patch": 1, "show": "A" }, { "time": 10, "deck": "B", "patch": 5, "show": "B", "fade": 4 }, { "time": 20, "deck": "A", "patch": 7 }]);
        let a = c.as_array().unwrap();
        assert_eq!(layered(a, 7.0, 2.0).patch_b, None);
        let s = layered(a, 8.5, 2.0);
        assert_eq!((s.patch_a, s.patch_b, s.show_a, s.show_b), (Some(1), Some(5), Some(true), Some(false)));
        assert_eq!(layered(a, 8.5, 0.0).patch_b, None);
        assert_eq!(layered(a, 18.5, 2.0).patch_a, Some(7));
        let vis = json!([{ "time": 0, "deck": "A", "patch": 1, "show": "A" }, { "time": 10, "deck": "A", "patch": 3 }]);
        assert_eq!(layered(vis.as_array().unwrap(), 8.5, 2.0).patch_a, Some(1));
        let mixed = json!([{ "time": 0, "deck": "A", "patch": 1, "show": "AB" }, { "time": 1, "show": "A", "fade": 1 }, { "time": 10, "deck": "B", "patch": 9 }]);
        assert_eq!(layered(mixed.as_array().unwrap(), 8.5, 2.0).patch_b, Some(9));
    }
}
