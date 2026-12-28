//! Comandi WebSocket JSON (docs/motore-video.md, Protocollo), come il motore audio (audio-engine/src/serve.rs):
//! un thread per client, i testi arrivano al main in un canale con il modo di rispondere a quel
//! client; lo stato va a tutti con `broadcast`. Le anteprime (JPEG) sono messaggi binari e vanno solo
//! ai client che le hanno chieste con il comando `preview`.

use gaia_link::attesa::Attesa;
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
    // Attesa invece di set_read_timeout: su Windows chiudeva i collegamenti da solo (gaia-link/src/attesa.rs)
    let Ok(stream) = Attesa::new(stream, None) else { return };
    let mut ws = match tungstenite::accept(stream) {
        Ok(ws) => ws,
        Err(e) => {
            eprintln!("WebSocket {peer}: {e}");
            return;
        }
    };
    let _ = ws.get_mut().set_read_timeout(Some(Duration::from_millis(10)));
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
            Err(e) => { println!("lettura da {peer}: {e:?}"); break; }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// il collegamento della Regia (regia-native/src/engine.rs): letture brevi, comandi fitti, stato e anteprime.
    /// `cargo test --release collegamento -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn collegamento_regge() {
        let (rx, cl) = start("127.0.0.1:18799").unwrap();
        let c2 = cl.clone();
        std::thread::spawn(move || {
            let stato = "x".repeat(48_000);
            let foto = { let mut b = vec![3u8, b'p', b'g', b'm']; b.resize(60_000, 7); b };
            let mut n = 0u64;
            loop {
                while rx.try_recv().is_ok() {}
                n += 1;
                // tempi qualsiasi: i dati devono poter arrivare proprio quando scade una lettura
                std::thread::sleep(Duration::from_micros(3000 + (n * 7919) % 9000));
                if n % 15 == 0 { c2.broadcast(&stato); }
                c2.broadcast_bin(foto.clone());
            }
        });
        let fine = std::time::Instant::now() + Duration::from_secs(50);
        let hs: Vec<_> = (0..6).map(|k| std::thread::spawn(move || {
            let (mut cadute, mut letti) = (0, 0u64);
            while std::time::Instant::now() < fine {
                let s = TcpStream::connect("127.0.0.1:18799").unwrap();
                let _ = s.set_nodelay(true);
                let (mut ws, _) = tungstenite::client("ws://127.0.0.1:18799", Attesa::new(s, Some(Duration::from_secs(3))).unwrap()).unwrap();
                let _ = ws.get_mut().set_read_timeout(Some(Duration::from_millis(5)));
                let da = std::time::Instant::now();
                let mut prossimo = std::time::Instant::now();
                let mut n = k as u64 * 1301;
                let perche = loop {
                    if std::time::Instant::now() > fine { break None; }
                    if std::time::Instant::now() >= prossimo {
                        n += 1;
                        prossimo += Duration::from_micros(4000 + (n * 6151) % 23000);
                        if let Err(e) = ws.send(Message::text(r#"{"cmd":"preview","want":{"pgm":30}}"#)) { break Some(format!("invio: {e:?}")); }
                    }
                    match ws.read() {
                        Ok(_) => letti += 1,
                        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                        Err(e) => break Some(format!("lettura: {e:?}")),
                    }
                };
                if let Some(p) = perche { cadute += 1; println!("client {k} caduto dopo {:.1} s: {p}", da.elapsed().as_secs_f64()); }
            }
            (cadute, letti)
        })).collect();
        let r: Vec<(i32, u64)> = hs.into_iter().map(|h| h.join().unwrap()).collect();
        println!("cadute e messaggi letti: {r:?}");
        assert!(r.iter().all(|x| x.0 == 0));
    }
}
