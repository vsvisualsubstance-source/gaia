//! Aggancio di DMX Master all'uscita luci (31/12/2026). Il mix per le luci va su un cavo virtuale e
//! TouchDesigner lo legge dall'altro capo: quando l'uscita si chiude e si riapre (riavvio del motore,
//! scheda cambiata, Z1 muta) la sua lettura resta attaccata al flusso morto e le luci non sentono piu'
//! la musica finche' qualcuno non preme il pulse a mano. Provato: succede a ogni riavvio, e basta
//! spegnere e riaccendere la sorgente (servizio `audio_<a|b>_active`). Qui lo si fa da soli:
//! - ogni volta che l'uscita luci si apre;
//! - se nel cavo passano i bassi ma nessuna luce si muove da ALLARME_S (poi sempre piu' di rado).
//!
//! Si toccano solo i DMX Master di QUESTO PC (il cavo e' locale) e solo le sorgenti accese che
//! leggono dal cavo.

use rumqttc::{Client, Event, MqttOptions, Packet, QoS};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// picco dei bassi (dopo il passa basso) sopra cui le luci dovrebbero muoversi
const BASSI: f32 = 0.08;
const ALLARME_S: f64 = 5.0;
/// tra un riaggancio e l'altro: raddoppia fino a PAUSA_MAX_S se non serve
const PAUSA_S: f64 = 10.0;
const PAUSA_MAX_S: f64 = 160.0;
/// spenta per poco, poi riaccesa
const SPENTA: Duration = Duration::from_millis(700);

/// cosa passa nel cavo: aggiornato dalla callback dell'uscita luci
#[derive(Default)]
pub struct Cavo {
    bassi: AtomicU32,
    aperture: AtomicU64,
}

impl Cavo {
    pub fn aperta(&self) {
        self.aperture.fetch_add(1, Ordering::Relaxed);
    }
    /// `lp`: memoria del passa basso (la tiene la callback)
    pub fn ascolta(&self, data: &[f32], ch: usize, fs: f64, lp: &mut f32) {
        let a = (1.0 - (-2.0 * std::f64::consts::PI * 120.0 / fs).exp()) as f32;
        let mut m = 0.0f32;
        for f in data.chunks(ch.max(1)) {
            *lp += a * (f[0] - *lp);
            m = m.max(lp.abs());
        }
        self.bassi.fetch_max(m.to_bits(), Ordering::Relaxed); // positivi: l'ordine dei bit e' quello dei numeri
    }
    fn prendi(&self) -> f32 {
        f32::from_bits(self.bassi.swap(0, Ordering::Relaxed))
    }
}

/// "CABLE Input (VB-Audio" si legge da "CABLE Output (VB-Audio"
fn altro_capo(uscita: &str) -> String {
    uscita.replacen(" Input", " Output", 1).to_lowercase()
}

/// sorgenti accese che leggono dal cavo, dallo status di un DMX Master
fn sorgenti(st: &Value, capo: &str) -> Vec<char> {
    ['a', 'b']
        .into_iter()
        .filter(|l| {
            let p = |k: &str| st["params"][format!("audio_{l}_{k}")].as_str().unwrap_or("").to_lowercase();
            st["services"][format!("audio_{l}_active")] == "active" && p("type") == "scheda_audio" && p("device").contains(capo)
        })
        .collect()
}

/// Some(true) se qualche luce si muove, None se nessun gruppo ascolta l'audio
fn si_muove(rigs: &Value) -> Option<bool> {
    let mut v = rigs["rigs"].as_object()?.values().filter(|r| r["amount"].as_f64().unwrap_or(0.0) > 0.0).peekable();
    v.peek()?;
    Some(v.any(|r| r["level"].as_f64().unwrap_or(0.0) > 0.0))
}

/// l'indirizzo e' di questo PC? (ci si puo' mettere in ascolto solo sui propri)
fn mio(ip: &str) -> bool {
    !ip.is_empty() && std::net::UdpSocket::bind((ip, 0)).is_ok()
}

struct Dev {
    sorg: Vec<char>,
    ascolta: bool,
    mossa: Instant,
}

/// quando riagganciare, senza rete: si prova coi test
struct Guardia {
    aperture: u64,
    da_fare: Option<Instant>,
    senza: Option<Instant>,
    ultimo: Option<Instant>,
    pausa: f64,
}

impl Guardia {
    fn new() -> Self {
        Guardia { aperture: 0, da_fare: None, senza: None, ultimo: None, pausa: PAUSA_S }
    }
    /// un giro ogni 200 ms: il motivo se adesso va riagganciato
    fn giro(&mut self, now: Instant, aperture: u64, bassi: f32, dev: bool, ascolta: bool, mossa: Instant) -> Option<&'static str> {
        if aperture != self.aperture {
            self.aperture = aperture;
            self.da_fare = Some(now);
        }
        if bassi > BASSI {
            self.senza.get_or_insert(now);
        }
        // si e' mossa da quando ci sono i bassi: tutto bene
        if self.senza.is_some_and(|s| mossa > s) {
            self.senza = None;
            self.pausa = PAUSA_S;
        }
        if let Some(t) = self.da_fare {
            let s = (now - t).as_secs_f64();
            if s > 90.0 {
                self.da_fare = None; // nessun DMX Master su questo PC
            } else if s >= 2.0 && dev {
                self.da_fare = None;
                self.senza = None;
                self.ultimo = Some(now);
                return Some("uscita luci aperta");
            }
            return None;
        }
        let fermo = self.senza.is_some_and(|s| (now - s).as_secs_f64() >= ALLARME_S) && bassi > BASSI;
        if dev && ascolta && fermo && self.ultimo.is_none_or(|u| (now - u).as_secs_f64() >= self.pausa) {
            if self.ultimo.is_some() {
                self.pausa = (self.pausa * 2.0).min(PAUSA_MAX_S);
            }
            self.senza = None;
            self.ultimo = Some(now);
            return Some("c'e' musica ma le luci sono ferme");
        }
        None
    }
}

pub fn start(id: &str, host: String, port: u16, uscita: Arc<Mutex<Option<String>>>, cavo: Arc<Cavo>) {
    let mut mo = MqttOptions::new(format!("{id}-luci"), host, port);
    mo.set_keep_alive(Duration::from_secs(5));
    mo.set_max_packet_size(1 << 20, 1 << 16); // lo status di DMX Master passa i 30 KB
    let (client, mut conn) = Client::new(mo, 64);
    let devs: Arc<Mutex<HashMap<String, Dev>>> = Arc::default();
    {
        let (client, devs, uscita) = (client.clone(), devs.clone(), uscita.clone());
        let _ = std::thread::Builder::new().name("luci-mqtt".into()).spawn(move || {
            for ev in conn.iter() {
                match ev {
                    Ok(Event::Incoming(Packet::ConnAck(_))) => {
                        for t in ["gaia/device/+/status", "gaia/devices/+/dmx_rigs"] {
                            let _ = client.try_subscribe(t, QoS::AtMostOnce);
                        }
                    }
                    Ok(Event::Incoming(Packet::Publish(p))) => {
                        let Some(dev) = p.topic.split('/').nth(2).map(str::to_string) else { continue };
                        let Ok(v) = serde_json::from_slice::<Value>(&p.payload) else { continue };
                        let Ok(mut m) = devs.lock() else { continue };
                        if p.topic.ends_with("/dmx_rigs") {
                            if let Some(d) = m.get_mut(&dev) {
                                let s = si_muove(&v);
                                d.ascolta = s.is_some();
                                if s == Some(true) {
                                    d.mossa = Instant::now();
                                }
                            }
                        } else {
                            let capo = uscita.lock().ok().and_then(|u| u.as_deref().map(altro_capo));
                            let sorg = capo.map(|c| sorgenti(&v, &c)).unwrap_or_default();
                            if sorg.is_empty() || !mio(v["ip"].as_str().unwrap_or("")) {
                                m.remove(&dev);
                            } else {
                                m.entry(dev).and_modify(|d| d.sorg = sorg.clone()).or_insert(Dev { sorg, ascolta: false, mossa: Instant::now() });
                            }
                        }
                    }
                    Err(_) => std::thread::sleep(Duration::from_secs(1)),
                    _ => {}
                }
            }
        });
    }
    let _ = std::thread::Builder::new().name("luci".into()).spawn(move || {
        let mut g = Guardia::new();
        let manda = |dev: &str, l: char, a: &str| client.publish(format!("gaia/device/{dev}/command"), QoS::AtLeastOnce, false, json!({ "action": a, "service": format!("audio_{l}_active") }).to_string());
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let bassi = cavo.prendi();
            let (lista, ascolta, mossa) = {
                let Ok(m) = devs.lock() else { continue };
                let l: Vec<(String, char)> = m.iter().flat_map(|(k, d)| d.sorg.iter().map(move |s| (k.clone(), *s))).collect();
                (l, m.values().any(|d| d.ascolta), m.values().map(|d| d.mossa).max().unwrap_or_else(Instant::now))
            };
            if let Some(perche) = g.giro(Instant::now(), cavo.aperture.load(Ordering::Relaxed), bassi, !lista.is_empty(), ascolta, mossa) {
                for (d, l) in &lista {
                    println!("luci: riaggancio la sorgente {} di {d} ({perche})", l.to_uppercase());
                    let _ = manda(d, *l, "disable");
                }
                std::thread::sleep(SPENTA);
                for (d, l) in &lista {
                    let _ = manda(d, *l, "enable");
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_le_sorgenti_sul_cavo() {
        let capo = altro_capo("CABLE Input (VB-Audio");
        let st = |t: &str, d: &str, on: &str| json!({ "services": { "audio_a_active": on, "audio_b_active": "active" }, "params": { "audio_a_type": t, "audio_a_device": d, "audio_b_type": "touch_audio", "audio_b_device": "CABLE Output (VB-Audio Virtual Cable)" } });
        let c = "CABLE Output (VB-Audio Virtual Cable)";
        assert_eq!(sorgenti(&st("scheda_audio", c, "active"), &capo), vec!['a']);
        assert!(sorgenti(&st("scheda_audio", c, "inactive"), &capo).is_empty(), "spenta apposta: resta spenta");
        assert!(sorgenti(&st("scheda_audio", "Microfono", "active"), &capo).is_empty());
        assert!(sorgenti(&st("file_demo", c, "active"), &capo).is_empty());
    }

    #[test]
    fn luci_che_si_muovono() {
        assert_eq!(si_muove(&json!({ "rigs": { "a": { "level": 0, "amount": 0.8 }, "b": { "level": 0.3, "amount": 1 } } })), Some(true));
        assert_eq!(si_muove(&json!({ "rigs": { "a": { "level": 0, "amount": 0.8 } } })), Some(false));
        assert_eq!(si_muove(&json!({ "rigs": { "a": { "level": 0, "amount": 0 } } })), None);
    }

    #[test]
    fn quando_riaggancia() {
        let t0 = Instant::now();
        let t = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut g = Guardia::new();
        // aperta: dopo 2 s, una volta
        assert_eq!(g.giro(t(0.0), 1, 0.0, true, true, t0), None);
        assert!(g.giro(t(2.1), 1, 0.0, true, true, t0).is_some());
        assert_eq!(g.giro(t(2.3), 1, 0.0, true, true, t0), None);
        // silenzio: mai
        assert_eq!(g.giro(t(60.0), 1, 0.0, true, true, t0), None);
        // musica e luci vive: mai
        for k in 0..100 {
            let s = 61.0 + k as f64 * 0.2;
            assert_eq!(g.giro(t(s), 1, 0.4, true, true, t(s - 0.1)), None);
        }
        // musica e luci ferme: dopo 5 s, poi 10, 20...
        let mut volte = vec![];
        for k in 0..400 {
            let s = 100.0 + k as f64 * 0.2;
            if g.giro(t(s), 1, 0.4, true, true, t(99.0)).is_some() {
                volte.push(s - 100.0);
            }
        }
        assert_eq!(volte.len(), 3, "{volte:?}");
        assert!((volte[0] - 5.0).abs() < 0.5 && volte[1] - volte[0] > 19.0 && volte[2] - volte[1] > 39.0, "{volte:?}");
        // nessuno ascolta l'audio: mai
        let mut g = Guardia::new();
        assert!((0..200).all(|k| g.giro(t(k as f64 * 0.2), 0, 0.4, true, false, t0).is_none()));
    }

    #[test]
    fn sente_i_bassi_non_gli_alti() {
        let (c, fs) = (Cavo::default(), 48000.0);
        let suona = |hz: f64| (0..9600).flat_map(|i| { let x = (0.5 * (i as f64 / fs * hz * std::f64::consts::TAU).sin()) as f32; [x, x] }).collect::<Vec<f32>>();
        c.ascolta(&suona(60.0), 2, fs, &mut 0.0);
        assert!(c.prendi() > 0.3);
        assert_eq!(c.prendi(), 0.0);
        c.ascolta(&suona(5000.0), 2, fs, &mut 0.0);
        assert!(c.prendi() < BASSI);
    }
}
