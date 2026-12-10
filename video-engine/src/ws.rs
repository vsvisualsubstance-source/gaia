//! Comandi WebSocket JSON (docs/motore-video.md, Protocollo), come il motore audio (audio-engine/src/serve.rs):
//! un thread per client, i testi arrivano al main in un canale con il modo di rispondere a quel
//! client; lo stato va a tutti con `broadcast`. Le anteprime (JPEG) sono messaggi binari e vanno solo
//! ai client che le hanno chieste con il comando `preview`.

use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::Message;

pub enum Out {
    Text(String),
    Bin(Arc<Vec<u8>>),
}

/// risposta al client che ha mandato il comando
#[derive(Clone)]
pub struct Reply(Sender<Out>);

impl Reply {
    pub fn send(&self, s: String) -> Result<(), ()> { self.0.send(Out::Text(s)).map_err(|_| ()) }
}

pub struct In {
    pub text: String,
    pub bin: Option<Vec<u8>>, // messaggio binario (immagini del testo dalla Regia)
    pub reply: Reply,
}

#[derive(Clone, Default)]
pub struct Clients(Arc<Mutex<Vec<Sender<Out>>>>);

impl Clients {
    pub fn broadcast(&self, s: &str) {
        if let Ok(mut c) = self.0.lock() {
            c.retain(|tx| tx.send(Out::Text(s.to_string())).is_ok());
        }
    }
    pub fn broadcast_bin(&self, b: Vec<u8>) {
        let b = Arc::new(b);
        if let Ok(mut c) = self.0.lock() {
            c.retain(|tx| tx.send(Out::Bin(b.clone())).is_ok());
        }
    }
    pub fn count(&self) -> usize {
        self.0.lock().map(|c| c.len()).unwrap_or(0)
    }
}

pub fn start(addr: &str) -> anyhow::Result<(Receiver<In>, Clients)> {
    let listener = TcpListener::bind(addr)?;
    let (tx, rx) = mpsc::channel::<In>();
    let clients = Clients::default();
    let cl = clients.clone();
    std::thread::Builder::new().name("ws".into()).spawn(move || {
        for s in listener.incoming().flatten() {
            let (tx, cl) = (tx.clone(), cl.clone());
            let _ = std::thread::Builder::new().name("ws-client".into()).spawn(move || client(s, tx, cl));
        }
    })?;
    Ok((rx, clients))
}

fn client(stream: TcpStream, tx: Sender<In>, clients: Clients) {
    let peer = stream.peer_addr().map(|a| a.to_string()).unwrap_or_default();
    let _ = stream.set_nodelay(true);
    let mut ws = match tungstenite::accept(stream) {
        Ok(ws) => ws,
        Err(e) => {
            eprintln!("WebSocket {peer}: {e}");
            return;
        }
    };
    let _ = ws.get_ref().set_read_timeout(Some(Duration::from_millis(10)));
    let (otx, orx) = mpsc::channel::<Out>();
    let mut wants_bin = false;
    if let Ok(mut c) = clients.0.lock() {
        c.push(otx.clone());
    }
    println!("collegato: {peer}");
    // il primo stato lo chiede il client stesso: cosi' arriva subito
    let _ = tx.send(In { text: r#"{"cmd":"state"}"#.into(), bin: None, reply: Reply(otx.clone()) });
    loop {
        match ws.read() {
            Ok(Message::Text(t)) => {
                if t.contains("\"preview\"") { wants_bin = true; }
                if tx.send(In { text: t.to_string(), bin: None, reply: Reply(otx.clone()) }).is_err() { break; }
            }
            Ok(Message::Binary(b)) => {
                if tx.send(In { text: String::new(), bin: Some(b.to_vec()), reply: Reply(otx.clone()) }).is_err() { break; }
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
        // tutto quello che c'e' in coda; delle anteprime solo l'ultima per chiave (client lento: le
        // vecchie si scartano invece di accumularsi)
        let mut pend: Vec<Out> = orx.try_iter().collect();
        let key = |b: &Arc<Vec<u8>>| b.get(1..1 + *b.first().unwrap_or(&0) as usize).map(|k| k.to_vec());
        let mut seen = std::collections::HashSet::new();
        for k in (0..pend.len()).rev() {
            if let Out::Bin(b) = &pend[k] {
                if !wants_bin || !seen.insert(key(b)) { pend.remove(k); }
            }
        }
        for o in pend {
            let m = match o {
                Out::Text(s) => Message::text(s),
                Out::Bin(b) => Message::binary(b.as_ref().clone()),
            };
            if ws.send(m).is_err() {
                println!("scollegato: {peer}");
                return;
            }
        }
    }
    println!("scollegato: {peer}");
}
