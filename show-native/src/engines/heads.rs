//! Traccia TESTE (movimento delle teste) eseguita dall'app Show (3/12/2026, fase 2). Stessi calcoli di
//! plancia/src/63-head-motion.js e head-motion-engine.js: la scena e' l'ultima cue <= t ('off' o
//! dopo `until` = ferme), il punto della testa 0 ~30 volte al secondo come `/mh/pantilt [x, y]` in OSC
//! alla DMX Master (UDP diretto, senza bridge), all'avvio di una scena `/mh/select/all` e, se la
//! scena lo dice, `heads_speed` via MQTT. Solo con `headTimeline.engine == 'ops'`: con il motore di
//! DMX Master la traccia sta nella show_timeline di TD. Il bridge, finche' l'app Show ha il permesso
//! per `headTimeline`, non esegue la traccia (la prova dal vivo dalla Plancia resta sua).

use gaia_link::link::Link;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::UdpSocket;
use std::time::Duration;

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).filter(|x| x.is_finite())
}
/// come `+v || d` in JS
fn num_or(v: &Value, d: f64) -> f64 {
    num(v).filter(|x| *x != 0.0).unwrap_or(d)
}

pub fn ease(x: f64, mode: &str) -> f64 {
    match mode {
        "easeIn" => x * x,
        "easeOut" => 1.0 - (1.0 - x) * (1.0 - x),
        "easeInOut" => {
            if x < 0.5 { 2.0 * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(2) / 2.0 }
        }
        "sine" => (1.0 - (std::f64::consts::PI * x).cos()) / 2.0,
        _ => x,
    }
}

fn pt(v: &Value) -> [f64; 2] {
    [num(&v[0]).unwrap_or(0.0), num(&v[1]).unwrap_or(0.0)]
}

/// punto a frazione u (0..1) della lunghezza del percorso: velocita' costante lungo la figura
pub fn path_at(path: &Value, u: f64) -> [f64; 2] {
    let pts: Vec<[f64; 2]> = path["pts"].as_array().map(|a| a.iter().map(pt).collect()).unwrap_or_default();
    if pts.is_empty() {
        return [0.0, 0.0];
    }
    if pts.len() == 1 {
        return pts[0];
    }
    let mut seq = pts.clone();
    if path["closed"].as_bool().unwrap_or(false) {
        seq.push(pts[0]);
    }
    let mut acc = vec![0.0];
    for i in 1..seq.len() {
        acc.push(acc[i - 1] + (seq[i][0] - seq[i - 1][0]).hypot(seq[i][1] - seq[i - 1][1]));
    }
    let total = acc[acc.len() - 1];
    if !(total > 0.0) {
        return pts[0];
    }
    let d = u.clamp(0.0, 1.0) * total;
    let mut i = 1;
    while i < acc.len() - 1 && acc[i] < d {
        i += 1;
    }
    let (a, b) = (seq[i - 1], seq[i]);
    let seg = acc[i] - acc[i - 1];
    let f = (d - acc[i - 1]) / if seg != 0.0 { seg } else { 1.0 };
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
}

/// durata di un giro in secondi
pub fn period(sc: &Value, bpm: f64) -> f64 {
    let v = num_or(&sc["period"]["value"], 4.0);
    let s = if sc["period"]["unit"] == "s" { v } else { v * 60.0 / if bpm > 0.0 { bpm } else { 120.0 } };
    s.max(0.05)
}

fn round4(v: f64) -> f64 {
    (v * 1e4).round() / 1e4 + 0.0
}

/// pan/tilt (-1..1) della testa k al tempo t (secondi)
pub fn point(sc: &Value, t: f64, k: u32, bpm: f64) -> [f64; 2] {
    let mode = sc["spread"]["mode"].as_str().unwrap_or("same");
    let phase = matches!(mode, "phase" | "phase_mirror");
    let mut u = t / period(sc, bpm) + if phase { k as f64 * num(&sc["spread"]["phase"]).unwrap_or(0.0) } else { 0.0 };
    u -= u.floor();
    if sc["pingpong"].as_bool().unwrap_or(false) {
        u = if u < 0.5 { u * 2.0 } else { 2.0 - u * 2.0 };
    }
    if sc["reverse"].as_bool().unwrap_or(false) {
        u = 1.0 - u;
    }
    let [mut x, y] = path_at(&sc["path"], ease(u, sc["easing"].as_str().unwrap_or("linear")));
    if matches!(mode, "mirror" | "phase_mirror") && k % 2 == 1 {
        x = -x;
    }
    let c = if sc["center"].is_array() { pt(&sc["center"]) } else { [0.0, 0.0] };
    let s = if sc["size"].is_array() { pt(&sc["size"]) } else { [0.4, 0.3] };
    [round4((c[0] + s[0] * x).clamp(-1.0, 1.0)), round4((c[1] + s[1] * y).clamp(-1.0, 1.0))]
}

/// scena attiva al tempo t: (indice della cue, id della scena); -1 prima della prima, None = ferme
pub fn motion_at(cues: &[Value], t: f64) -> (i64, Option<String>) {
    let mut v: Vec<(usize, f64, &Value)> = cues.iter().enumerate().filter_map(|(i, c)| num(&c["time"]).map(|tm| (i, tm, c))).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    let (mut cue, mut scene, mut until) = (-1i64, None, None);
    for (i, tm, c) in v {
        if tm <= t {
            cue = i as i64;
            scene = c["scene"].as_str().filter(|s| !s.is_empty() && *s != "off").map(String::from);
            until = num(&c["until"]);
        }
    }
    if until.is_some_and(|u| t >= u) {
        scene = None;
    }
    (cue, scene)
}

/// messaggio OSC: stringhe a 4 byte, numeri float32 big-endian (come encode() del bridge)
pub fn osc_packet(address: &str, args: &[f32]) -> Vec<u8> {
    fn put(b: &mut Vec<u8>, s: &str) {
        b.extend_from_slice(s.as_bytes());
        b.push(0);
        while b.len() % 4 != 0 {
            b.push(0);
        }
    }
    let mut b = Vec::new();
    put(&mut b, address);
    put(&mut b, &format!(",{}", "f".repeat(args.len())));
    for a in args {
        b.extend_from_slice(&a.to_be_bytes());
    }
    b
}

#[derive(Clone, Default)]
pub struct Status {
    /// scena in corso ("" = ferme o traccia spenta)
    pub scene: String,
    /// dove va l'OSC ("" = DMX Master non trovata)
    pub target: String,
    /// traccia col motore di DMX Master: qui non si esegue
    pub td_engine: bool,
}

/// esecutore: segue l'orologio dello show a ogni giro dell'app (30 al secondo)
pub struct Heads {
    port: u16,
    sock: Option<UdpSocket>,
    /// IP gia' provati: e' questa macchina?
    local: HashMap<String, bool>,
    current: String,
    last_sent: String,
    pub status: Status,
}

impl Heads {
    pub fn new(port: u16) -> Heads {
        Heads { port, sock: UdpSocket::bind("0.0.0.0:0").ok(), local: HashMap::new(), current: String::new(), last_sent: String::new(), status: Status::default() }
    }

    /// la traccia torna al bridge: alla ripresa qui si ricomincia la scena
    pub fn release(&mut self) {
        self.current.clear();
        self.last_sent.clear();
        self.status = Status::default();
    }

    /// IP per l'OSC: se e' questa macchina 127.0.0.1 (come dmx-master.js)
    fn host(&mut self, ip: &str) -> String {
        let local = *self.local.entry(ip.to_string()).or_insert_with(|| UdpSocket::bind((ip, 0)).is_ok());
        if local { "127.0.0.1".into() } else { ip.to_string() }
    }

    fn send(&self, to: &str, address: &str, args: &[f32]) {
        if let Some(s) = &self.sock {
            let _ = s.send_to(&osc_packet(address, args), to);
        }
    }

    pub fn tick(&mut self, l: &Link) {
        let (doc, sc, t, dmx) = {
            let sh = l.sh.lock().unwrap();
            let Some(run) = sh.run.as_ref() else { return };
            let doc = run["headTimeline"].clone();
            let t = sh.clock.as_ref().filter(|c| c.at.elapsed() < Duration::from_secs(600)).map(|c| c.pos());
            let dmx = sh.dmx().map(|(id, td)| (id.clone(), td.ip.clone()));
            let ops = doc["active"].as_bool().unwrap_or(false) && doc["engine"] == "ops";
            let at = t.filter(|_| ops).map(|t| motion_at(doc["cues"].as_array().map(|a| a.as_slice()).unwrap_or(&[]), t));
            let sc = at.as_ref().and_then(|(_, id)| id.as_ref()).and_then(|id| {
                run["headMotions"].as_array().and_then(|a| a.iter().find(|s| s["id"].as_str() == Some(id.as_str()))).cloned()
            });
            self.status.td_engine = doc["active"].as_bool().unwrap_or(false) && doc["engine"] != "ops";
            (doc, sc, t.unwrap_or(0.0), dmx)
        };
        let to = dmx.as_ref().filter(|(_, ip)| !ip.is_empty()).map(|(_, ip)| format!("{}:{}", self.host(ip), self.port));
        self.status.target = to.clone().unwrap_or_default();
        let key = sc.as_ref().map(|s| format!("timeline:{}", s["id"].as_str().unwrap_or(""))).unwrap_or_default();
        let Some(to) = to else {
            self.current.clear(); // senza DMX Master: quando torna si ricomincia la scena
            return;
        };
        if key != self.current {
            self.current = key;
            self.last_sent.clear();
            if let Some(s) = &sc {
                self.send(&to, "/mh/select/all", &[]);
                if let (Some(m), Some((id, _))) = (num(&s["motor"]), dmx.as_ref()) {
                    l.publish(&format!("gaia/device/{id}/command"), &json!({ "action": "set", "param": "heads_speed", "value": m }));
                }
            }
        }
        self.status.scene = sc.as_ref().map(|s| s["name"].as_str().or(s["id"].as_str()).unwrap_or("").to_string()).unwrap_or_default();
        if let Some(s) = &sc {
            let [x, y] = point(s, t, 0, num_or(&doc["bpm"], 120.0));
            let msg = format!("{x},{y}");
            if msg != self.last_sent {
                self.last_sent = msg;
                self.send(&to, "/mh/pantilt", &[x as f32, y as f32]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle() -> Value {
        let pts: Vec<Value> = (0..72)
            .map(|i| {
                let u = i as f64 / 72.0 * std::f64::consts::TAU;
                json!([round4(u.cos()), round4(u.sin())])
            })
            .collect();
        json!({ "id": "hm-cerchio", "path": { "pts": pts, "closed": true }, "center": [0, 0], "size": [0.35, 0.25],
            "period": { "value": 8, "unit": "beats" }, "easing": "linear", "spread": { "mode": "same", "phase": 0 } })
    }

    #[test]
    fn cerchio_un_giro_per_periodo_e_bpm() {
        let c = circle();
        assert_eq!(point(&c, 0.0, 0, 120.0), [0.35, 0.0]);
        assert_eq!(point(&c, 1.0, 0, 120.0), [0.0, 0.25]);
        assert_eq!(point(&c, 2.0, 0, 120.0), [-0.35, 0.0]);
        assert_eq!(point(&c, 4.0, 0, 120.0), point(&c, 0.0, 0, 120.0));
        assert_eq!(point(&c, 2.0, 0, 60.0), [0.0, 0.25]);
    }

    #[test]
    fn pingpong_specchio_e_fase() {
        let s = json!({ "path": { "pts": [[-1, 0], [1, 0]], "closed": false }, "size": [0.45, 0], "pingpong": true, "easing": "sine",
            "period": { "value": 8, "unit": "beats" } });
        let xs: Vec<f64> = [0.0, 1.0, 2.0, 3.0, 4.0].iter().map(|t| point(&s, *t, 0, 120.0)[0]).collect();
        assert_eq!(xs, [-0.45, 0.0, 0.45, 0.0, -0.45]);
        let fan = json!({ "path": { "pts": [[0, 0], [1, 0]], "closed": false }, "size": [0.4, 0], "pingpong": true, "easing": "sine",
            "period": { "value": 8, "unit": "beats" }, "spread": { "mode": "mirror" } });
        assert_eq!(point(&fan, 1.0, 1, 120.0)[0], -point(&fan, 1.0, 0, 120.0)[0]);
        let mut wave = circle();
        wave["spread"] = json!({ "mode": "phase", "phase": 0.15 });
        assert_ne!(point(&wave, 0.0, 0, 120.0), point(&wave, 0.0, 1, 120.0));
    }

    #[test]
    fn percorso_a_velocita_costante_e_dentro_il_pad() {
        let sq = json!({ "pts": [[-1, -1], [1, -1], [1, 1], [-1, 1]], "closed": true });
        assert_eq!(path_at(&sq, 0.25), [1.0, -1.0]);
        assert_eq!(path_at(&sq, 0.5), [1.0, 1.0]);
        let mut big = circle();
        big["center"] = json!([0.9, 0.9]);
        big["size"] = json!([1, 1]);
        let mut t = 0.0;
        while t < 4.0 {
            for v in point(&big, t, 0, 120.0) {
                assert!((-1.0..=1.0).contains(&v));
            }
            t += 0.1;
        }
    }

    #[test]
    fn timeline_ultima_cue_off_e_until() {
        let cues = vec![json!({ "time": 10, "scene": "b" }), json!({ "time": 0, "scene": "a" }), json!({ "time": 20, "scene": "off" })];
        assert_eq!(motion_at(&cues, -1.0), (-1, None));
        assert_eq!(motion_at(&cues, 5.0), (1, Some("a".into())));
        assert_eq!(motion_at(&cues, 12.0), (0, Some("b".into())));
        assert_eq!(motion_at(&cues, 25.0), (2, None));
        let cues = vec![json!({ "time": 0, "scene": "a", "until": 10 }), json!({ "time": 20, "scene": "b" })];
        assert_eq!(motion_at(&cues, 5.0).1.as_deref(), Some("a"));
        assert_eq!(motion_at(&cues, 12.0).1, None);
        assert_eq!(motion_at(&cues, 25.0).1.as_deref(), Some("b"));
    }

    #[test]
    fn pacchetto_osc_come_il_bridge() {
        let p = osc_packet("/mh/pantilt", &[0.5, -1.0]);
        assert_eq!(&p[..12], b"/mh/pantilt\0");
        assert_eq!(&p[12..16], b",ff\0");
        assert_eq!(&p[16..20], &0.5f32.to_be_bytes());
        assert_eq!(osc_packet("/mh/select/all", &[]).len(), 16 + 4);
    }
}
