//! Collegamento al motore video (gaia-video, ws://127.0.0.1:8791): comandi in uscita da un canale
//! unico (`send`), stato (JSON) e anteprime (binario: [lunghezza chiave][chiave][JPEG]) in entrata,
//! passati alle parti dell'interfaccia nel thread di Slint.

use crate::{AppWindow, common, mixer_ui, outputs, sources};
use gaia_link::link;
use serde_json::{Value, json};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

static TX: OnceLock<Sender<String>> = OnceLock::new();

/// comando al motore (si perde se non e' collegato: chi lo manda lo rimanda dallo stato)
pub fn send(v: Value) {
    if let Some(tx) = TX.get() {
        // il set ha modifiche da salvare (Regia Standalone): ogni comando che non sia una domanda
        if !matches!(v["cmd"].as_str(), Some("state" | "preview" | "model.get" | "quit" | "ping" | "vtl.play" | "vtl.stop" | "vtl.seek" | "vtl.follow")) {
            crate::undo::mark();
        }
        // comandi dello spettacolo: quel che cambiano nei canali diventa il punto di partenza dell'annulla
        if matches!(v["cmd"].as_str(), Some("cue.go" | "cue.goto" | "cue.end" | "cue.pause" | "cue.seek" | "audio.stop" | "panic" | "scene.go" | "blackout" | "vtl.play" | "vtl.stop" | "vtl.seek")) {
            crate::undo::rebase_mark();
        }
        let _ = tx.send(v.to_string());
    }
}

/// come send, ma il set non diventa "da salvare" (stato rimandato al motore all'avvio)
pub fn send_quiet(v: Value) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(v.to_string());
    }
}

/// anteprime e stati mandati alla finestra e non ancora presi. Senza tetto, con la finestra occupata, si
/// accumulavano in memoria: il 30/12/2026 la Standalone e' arrivata a 21 GB in meno di dieci minuti
static ANTEPRIME: AtomicUsize = AtomicUsize::new(0);
static STATI: AtomicUsize = AtomicUsize::new(0);
/// un posto in coda: si libera da solo, anche se la finestra non c'e' piu' e la chiamata si butta
struct Coda(&'static AtomicUsize);
impl Coda {
    fn entra(n: &'static AtomicUsize, max: usize) -> Option<Self> {
        if n.fetch_add(1, Ordering::Relaxed) >= max { n.fetch_sub(1, Ordering::Relaxed); return None; }
        Some(Self(n))
    }
}
impl Drop for Coda { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::Relaxed); } }

/// avvia il collegamento (una volta)
pub fn start(url: String, ui: slint::Weak<AppWindow>) {
    let (tx, rx) = mpsc::channel();
    let _ = TX.set(tx);
    link_thread(url, ui, rx);
}

thread_local! {
    static FPS: std::cell::RefCell<Fps> = const { std::cell::RefCell::new(Fps { persi: None, quando: None, di: 0 }) };
}

/// gli fps in alto (30/12/2026): quelli mostrati, quelli dello schermo e i fotogrammi persi da poco
struct Fps {
    persi: Option<u64>,
    quando: Option<std::time::Instant>,
    di: u64,
}
impl Fps {
    /// testo e livello: 0 nessuna uscita aperta, 1 bene, 2 sotto il 95% o fotogrammi persi negli ultimi 5 s, 3 sotto l'80%
    fn stato(&mut self, out: &Value, ora: std::time::Instant) -> (String, i32) {
        let tot = out["lost_total"].as_u64().unwrap_or(0);
        // motore ripartito: il conto ricomincia
        let nuovi = tot.saturating_sub(self.persi.unwrap_or(tot));
        self.persi = Some(tot);
        if self.quando.is_some_and(|t| ora.duration_since(t).as_secs_f64() > 5.0) {
            (self.quando, self.di) = (None, 0);
        }
        if nuovi > 0 {
            self.quando = Some(ora);
            self.di += nuovi;
        }
        let aperta = out["windows"].as_array().is_some_and(|w| !w.is_empty());
        let (Some(f), Some(r), true) = (out["fps"].as_f64(), out["refresh"].as_f64().filter(|r| *r > 1.0), aperta) else { return ("uscita spenta".into(), 0) };
        let q = f / r;
        let mut t = format!("{f:.0}/{r:.0} fps");
        // sotto il 95% lo dicono gia' gli fps
        if self.di > 0 && q >= 0.95 {
            t += &format!(" −{}", self.di);
        }
        (t, if q < 0.8 { 3 } else if q < 0.95 || self.di > 0 { 2 } else { 1 })
    }
}

/// canali che la Protezione fps sta riducendo: "CH2 CH3", oltre tre "5 Tessuti"
fn prot_giu(p: &Value) -> String {
    let g: Vec<u64> = p["giu"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
    if g.len() > 3 { return format!("{} Tessuti", g.len()); }
    g.iter().map(|c| format!("CH{}", c + 1)).collect::<Vec<_>>().join(" ")
}

/// stato del motore: monitor, canali, finestre, uscite in onda, mixer, sorgenti
fn on_state(ui: &AppWindow, v: &Value) {
    outputs::adopt(v);
    let st = format!(
        "Motore video · {} monitor · uscita {}",
        v["monitors"].as_array().map(|m| m.len()).unwrap_or(0),
        v["out"]["res"].as_str().unwrap_or("?")
    );
    ui.set_status(st.into());
    let (t, l) = FPS.with(|f| f.borrow_mut().stato(&v["out"], std::time::Instant::now()));
    ui.set_fps_text(t.into());
    ui.set_fps_liv(l);
    ui.set_prot_ok(v["prot"].is_object());
    ui.set_prot_on(v["prot"]["on"] == true);
    ui.set_prot_giu(prot_giu(&v["prot"]).into());
    let was = ui.get_connected();
    ui.set_connected(true);
    slint::ComponentHandle::global::<crate::Mix>(ui).set_engine_off(false);
    // motore (ri)collegato: scaletta e timeline di nuovo al motore (i comandi in coda si perdono
    // se il collegamento cade, e il motore non salva la timeline)
    if !was && ui.get_standalone() {
        crate::show::resend();
        crate::tl::resend();
        crate::player::on_connect(ui);
    }
    crate::bins::set_rtx(v["out"]["rtx"].as_str(), &v["out"]["rtx_ch"]);
    mixer_ui::adopt(ui, v);
    if ui.get_standalone() {
        crate::show::adopt(v);
        crate::tl::adopt(v);
        crate::rec::adopt(ui, v);
        crate::vj::adopt(v);
    }
    // sorgenti dal vivo comparse o sparite (NDI, webcam): aggiorna la scelta se e' aperta
    if sources::adopt(v) && slint::ComponentHandle::global::<crate::Mix>(ui).get_pick_ch() >= 0 {
        sources::pick_refresh(ui);
    }
    outputs::refresh(ui);
    mixer_ui::refresh(ui);
}

/// anteprima arrivata: al mixer (monitor e miniature) e all'editor delle uscite
fn on_preview(ui: &AppWindow, key: String, w: usize, h: usize, rgba: Vec<u8>) {
    mixer_ui::preview(ui, &key, w, h, &rgba);
    outputs::preview(key, w, h, rgba);
}

fn link_thread(url: String, ui: slint::Weak<AppWindow>, rx: Receiver<String>) {
    std::thread::Builder::new()
        .name("motore video".into())
        .spawn(move || loop {
            if let Some(mut ws) = link::ws_connect(&url) {
                let _ = ws.get_mut().set_read_timeout(Some(Duration::from_millis(5)));
                let _ = ws.get_mut().set_nodelay(true);
                let _ = ws.send(tungstenite::Message::text(json!({"cmd": "state"}).to_string()));
                loop {
                    let mut dead = false;
                    while let Ok(c) = rx.try_recv() {
                        if ws.send(tungstenite::Message::text(c)).is_err() {
                            dead = true;
                        }
                    }
                    if dead {
                        break;
                    }
                    match ws.read() {
                        Ok(tungstenite::Message::Text(t)) => {
                            let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
                            match v["type"].as_str() {
                                Some("state") => {
                                    if let Some(c) = Coda::entra(&STATI, 8) { let _ = ui.upgrade_in_event_loop(move |ui| { drop(c); on_state(&ui, &v) }); }
                                }
                                Some("model") => {
                                    let _ = ui.upgrade_in_event_loop(move |ui| crate::set::on_model(&ui, &v["model"]));
                                }
                                Some("check") => {
                                    let _ = ui.upgrade_in_event_loop(move |_| crate::show::on_check(&v));
                                }
                                Some("peaks") => {
                                    let _ = ui.upgrade_in_event_loop(move |_| crate::tl::on_peaks(&v));
                                }
                                Some("error") => {
                                    if v["cmd"].as_str() == Some("show.check") {
                                        let _ = ui.upgrade_in_event_loop(|_| crate::show::check_failed());
                                    }
                                    let m = format!("Motore video: {}", v["error"].as_str().unwrap_or("?"));
                                    let _ = ui.upgrade_in_event_loop(move |ui| common::err(&ui, m));
                                }
                                _ => {}
                            }
                        }
                        Ok(tungstenite::Message::Binary(b)) => {
                            let n = *b.first().unwrap_or(&0) as usize;
                            if b.len() <= 1 + n {
                                continue;
                            }
                            // prima di decodificare: se la finestra e' indietro questa anteprima si salta
                            let Some(c) = Coda::entra(&ANTEPRIME, 24) else { continue };
                            let key = String::from_utf8_lossy(&b[1..1 + n]).to_string();
                            let mut dec = jpeg_decoder::Decoder::new(&b[1 + n..]);
                            let (Ok(rgb), Some(info)) = (dec.decode(), dec.info()) else { continue };
                            let (w, h) = (info.width as usize, info.height as usize);
                            let rgba: Vec<u8> = match info.pixel_format {
                                jpeg_decoder::PixelFormat::RGB24 => rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
                                jpeg_decoder::PixelFormat::L8 => rgb.iter().flat_map(|&l| [l, l, l, 255]).collect(),
                                _ => continue,
                            };
                            if rgba.len() != w * h * 4 {
                                continue;
                            }
                            let jpg = b[1 + n..].to_vec();
                            let _ = ui.upgrade_in_event_loop(move |ui| {
                                drop(c);
                                crate::vj::anteprima(&key, &jpg, &rgba);
                                on_preview(&ui, key, w, h, rgba)
                            });
                        }
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                        Err(_) => break,
                    }
                }
            }
            let _ = ui.upgrade_in_event_loop(|ui| {
                ui.set_connected(false);
                slint::ComponentHandle::global::<crate::Mix>(&ui).set_engine_off(true);
                mixer_ui::blank(&ui);
                outputs::blank();
                ui.set_status("Motore video non collegato: riprovo ogni 2 s".into());
            });
            while rx.try_recv().is_ok() {}
            std::thread::sleep(Duration::from_secs(2));
        })
        .expect("thread motore video");
}

#[cfg(test)]
mod tests_fps {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn protezione_in_alto() {
        static N: AtomicUsize = AtomicUsize::new(0);
        let mut v: Vec<_> = (0..5).filter_map(|_| Coda::entra(&N, 3)).collect();
        assert_eq!((v.len(), N.load(Ordering::Relaxed)), (3, 3));
        v.pop();
        assert!(Coda::entra(&N, 3).is_some() && N.load(Ordering::Relaxed) == 2);
        assert_eq!(prot_giu(&json!({ "on": true, "giu": [1, 4] })), "CH2 CH5");
        assert_eq!(prot_giu(&json!({ "on": true, "giu": [0, 1, 2, 3] })), "4 Tessuti");
        assert_eq!(prot_giu(&Value::Null), "");
    }

    #[test]
    fn fps_in_alto() {
        let o = |f: f64, r: f64, persi: u64| json!({ "fps": f, "refresh": r, "lost_total": persi, "windows": [{}] });
        let (mut x, t) = (Fps { persi: None, quando: None, di: 0 }, Instant::now());
        // i persi di prima di collegarsi non contano
        assert_eq!(x.stato(&o(60.0, 59.94, 900), t), ("60/60 fps".into(), 1));
        assert_eq!(x.stato(&o(59.0, 60.0, 903), t), ("59/60 fps −3".into(), 2));
        assert_eq!(x.stato(&o(60.0, 60.0, 903), t + Duration::from_secs(4)).1, 2);
        assert_eq!(x.stato(&o(60.0, 60.0, 903), t + Duration::from_secs(6)), ("60/60 fps".into(), 1));
        assert_eq!(x.stato(&o(55.0, 60.0, 903), t).1, 2);
        assert_eq!(x.stato(&o(40.0, 60.0, 953), t), ("40/60 fps".into(), 3));
        // schermo 4K a 30 Hz: 30 e' giusto
        assert_eq!(x.stato(&o(30.0, 30.0, 0), t + Duration::from_secs(9)), ("30/30 fps".into(), 1));
        assert_eq!(x.stato(&json!({ "fps": 60.0, "refresh": 60.0, "windows": [] }), t).1, 0);
    }
}
