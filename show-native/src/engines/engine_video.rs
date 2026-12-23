//! Collegamento dell'app Show al motore video (ws://127.0.0.1:8791) per il montaggio della Regia
//! (mod.rs: un collegamento carica il set, uno accende e spegne vtl.follow). Tiene l'ultimo comando
//! e lo rimanda quando il motore si ricollega (riavvio del servizio).
//! 23/12/2026: la traccia VIDEO MOTORE vecchia (tl.set) non si esegue piu': il video dello show e'
//! il montaggio (l'esportazione dello show lo fa dalla traccia vecchia se manca).

use serde_json::Value;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// stato per l'interfaccia
#[derive(Clone, Default)]
pub struct Status {
    pub connected: bool,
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
}
