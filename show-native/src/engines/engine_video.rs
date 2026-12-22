//! Traccia VIDEO MOTORE eseguita dall'app Show (3/12/2026, fase 2 di "show senza Plancia").
//! Come plancia/engine-video-timeline.js: le cue dello show (`engineVideoTimeline`) diventano clip a
//! tempo e vanno al motore video nativo (comando `tl.set`, ws://127.0.0.1:8791); il motore le esegue
//! da solo seguendo l'orologio dello show. Si rimanda l'elenco quando cambia e quando il motore si
//! ricollega (riavvio del servizio). Il bridge, finche' l'app Show ha il permesso per questa traccia
//! (/api/show/run/native), non manda niente al motore.

use serde_json::{Value, json};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn clamp_fade(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0).clamp(0.0, 30.0)
}

/// cue -> clip del motore {t, d, fi, fo, src, in, loop, label} (engineClips in JS, stesso risultato)
pub fn clips(cues: &[Value]) -> Vec<Value> {
    let num = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()));
    let mut s: Vec<(f64, &Value)> = cues
        .iter()
        .filter(|c| c.is_object() && c["src"].as_str().is_some_and(|x| !x.is_empty()))
        .filter_map(|c| num(&c["time"]).filter(|t| t.is_finite()).map(|t| (t, c)))
        .collect();
    s.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    for (i, (t, c)) in s.iter().enumerate() {
        let src = c["src"].as_str().unwrap_or("");
        if src == "stop" {
            continue;
        }
        let f = clamp_fade(&c["fade"]);
        let next = s.get(i + 1);
        let u = num(&c["until"]).filter(|u| u.is_finite());
        let (d, fo) = match (u, next) {
            (Some(u), n) if u > *t && n.is_none_or(|n| u <= n.0) => (u - t, f), // finisce da sola
            (_, Some(n)) => {
                let nf = clamp_fade(&n.1["fade"]);
                (n.0 + nf - t, nf) // la cue dopo la sostituisce
            }
            _ => (1e6, 0.0), // ultima: resta
        };
        out.push(json!({
            "t": t, "d": d.max(0.04), "fi": f, "fo": fo, "src": src,
            "in": num(&c["in"]).unwrap_or(0.0).max(0.0),
            "loop": c["loop"] != json!(false),
            "label": c["label"].as_str().unwrap_or(""),
        }));
    }
    out
}

/// il comando per il motore dal documento della traccia (null = traccia vuota e spenta)
pub fn message(doc: &Value) -> String {
    let cues = doc["cues"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    json!({ "cmd": "tl.set", "active": doc["active"].as_bool().unwrap_or(false), "clips": clips(cues) }).to_string()
}

/// stato per l'interfaccia
#[derive(Clone, Default)]
pub struct Status {
    pub connected: bool,
    pub clips: usize,
    pub active: bool,
    /// la timeline della Regia segue l'orologio dello show (stato del motore, `vtl.follow`)
    pub follow: Option<bool>,
    /// comandi mandati (montaggio della Regia)
    pub sent: usize,
}

/// collegamento al motore in un thread: tiene l'ultimo comando e lo rimanda a ogni ricollegamento
pub struct EngineVideo {
    tx: mpsc::Sender<String>,
    last: String,
    pub status: Arc<Mutex<Status>>,
}

impl EngineVideo {
    pub fn start(url: String) -> EngineVideo {
        let (tx, rx) = mpsc::channel::<String>();
        let status = Arc::new(Mutex::new(Status::default()));
        let st = status.clone();
        std::thread::Builder::new()
            .name("motore-video".into())
            .spawn(move || {
                let mut want: Option<String> = None;
                let mut sent: Option<String> = None;
                let mut ws = None;
                let mut next_try = Instant::now();
                loop {
                    // l'ultimo comando chiesto (si aspetta al massimo 200 ms)
                    match rx.recv_timeout(Duration::from_millis(200)) {
                        // ogni richiesta si manda (anche uguale all'ultima: resend)
                        Ok(m) => {
                            want = Some(m);
                            sent = None;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                    while let Ok(m) = rx.try_recv() {
                        want = Some(m);
                        sent = None;
                    }
                    if ws.is_none() && Instant::now() >= next_try {
                        ws = gaia_link::link::ws_connect(&url);
                        if let Some(w) = ws.as_mut() {
                            if let tungstenite::stream::MaybeTlsStream::Plain(s) = w.get_mut() {
                                let _ = s.set_read_timeout(Some(Duration::from_millis(5)));
                            }
                            sent = None; // motore nuovo o riavviato: si rimanda tutto
                        } else {
                            next_try = Instant::now() + Duration::from_secs(2);
                        }
                        st.lock().unwrap().connected = ws.is_some();
                    }
                    let Some(w) = ws.as_mut() else { continue };
                    let mut dead = false;
                    if let Some(m) = want.as_ref().filter(|m| sent.as_ref() != Some(m)) {
                        // piu' comandi in fila: uno per riga (montaggio della Regia)
                        let lines: Vec<&str> = m.lines().filter(|x| !x.trim().is_empty()).collect();
                        if lines.iter().all(|x| w.send(tungstenite::Message::text(x.to_string())).is_ok()) {
                            sent = Some(m.clone());
                            let mut s = st.lock().unwrap();
                            s.sent = lines.len();
                            if let Ok(v) = serde_json::from_str::<Value>(lines.first().copied().unwrap_or("")) {
                                s.clips = v["clips"].as_array().map(|a| a.len()).unwrap_or(0);
                                s.active = v["active"] == true;
                            }
                        } else {
                            dead = true;
                        }
                    }
                    // il motore manda il suo stato di continuo: si legge, se ne tiene vtl.follow
                    loop {
                        match w.read() {
                            Ok(tungstenite::Message::Text(t)) => {
                                if t.contains("\"follow\"") {
                                    if let Ok(v) = serde_json::from_str::<Value>(&t) {
                                        if let Some(f) = v["vtl"]["follow"].as_bool() {
                                            st.lock().unwrap().follow = Some(f);
                                        }
                                    }
                                }
                            }
                            Ok(_) => {}
                            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => break,
                            Err(_) => {
                                dead = true;
                                break;
                            }
                        }
                    }
                    if dead {
                        ws = None;
                        next_try = Instant::now() + Duration::from_secs(2);
                        st.lock().unwrap().connected = false;
                    }
                }
            })
            .expect("thread motore video");
        EngineVideo { tx, last: String::new(), status }
    }

    /// documento della traccia dello show: al motore solo se e' cambiato
    pub fn set(&mut self, doc: &Value) {
        self.send_raw(message(doc));
    }

    /// comandi gia' pronti (uno per riga): al motore solo se sono cambiati; li rimanda quando il
    /// motore si ricollega
    pub fn send_raw(&mut self, m: String) {
        if m != self.last && !m.is_empty() {
            self.last = m.clone();
            let _ = self.tx.send(m);
        }
    }

    /// rimanda l'ultimo comando anche se non e' cambiato (il motore l'ha perso o qualcuno l'ha
    /// cambiato da fuori, es. vtl.stop della Regia)
    pub fn resend(&self) {
        if !self.last.is_empty() {
            let _ = self.tx.send(self.last.clone());
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resend_rimanda_anche_lo_stesso_comando() {
        let srv = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = srv.local_addr().unwrap().port();
        let got = std::thread::spawn(move || {
            let (s, _) = srv.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut ws = tungstenite::accept(s).unwrap();
            let mut v = Vec::new();
            while v.len() < 2 {
                match ws.read() {
                    Ok(tungstenite::Message::Text(t)) => v.push(t.to_string()),
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            v
        });
        let mut e = EngineVideo::start(format!("ws://127.0.0.1:{port}"));
        e.send_raw(r#"{"cmd":"vtl.follow","on":true}"#.into());
        std::thread::sleep(Duration::from_millis(600));
        e.send_raw(r#"{"cmd":"vtl.follow","on":true}"#.into()); // uguale: non si rimanda
        e.resend();
        let v = got.join().unwrap();
        assert_eq!(v, vec![r#"{"cmd":"vtl.follow","on":true}"#.to_string(); 2]);
    }

    #[test]
    fn clip_come_nella_plancia() {
        let cues = json!([
            {"time": 10, "src": "plasma", "fade": 2},
            {"time": 0, "src": "m:intro.mp4", "fade": 1, "label": "Intro", "in": 3},
            {"time": 20, "src": "m:fine.mov", "fade": 0, "until": 25, "loop": false},
            {"time": 30, "src": "stop", "fade": 4},
            {"time": "x", "src": "tunnel"},
            {"time": 40, "src": ""},
        ]);
        let c = clips(cues.as_array().unwrap());
        assert_eq!(c.len(), 3);
        // intro: la sostituisce plasma a 10 con la sua dissolvenza di 2 s
        assert_eq!(c[0]["t"], 0.0);
        assert_eq!(c[0]["d"], 12.0);
        assert_eq!(c[0]["fi"], 1.0);
        assert_eq!(c[0]["fo"], 2.0);
        assert_eq!(c[0]["in"], 3.0);
        assert_eq!(c[0]["label"], "Intro");
        assert_eq!(c[0]["loop"], true);
        // plasma: la sostituisce la clip a 20 (fade 0)
        assert_eq!(c[1]["d"], 10.0);
        // fine: finisce da sola a 25 sfumando nel suo fade
        assert_eq!(c[2]["d"], 5.0);
        assert_eq!(c[2]["loop"], false);
        let m: Value = serde_json::from_str(&message(&json!({"active": true, "cues": cues}))).unwrap();
        assert_eq!(m["cmd"], "tl.set");
        assert_eq!(m["active"], true);
        assert_eq!(message(&Value::Null), r#"{"active":false,"clips":[],"cmd":"tl.set"}"#);
    }

    #[test]
    fn ultima_clip_resta() {
        let c = clips(json!([{"time": 5, "src": "bars"}]).as_array().unwrap());
        assert_eq!(c[0]["d"], 1e6);
        assert_eq!(c[0]["fo"], 0.0);
    }
}
