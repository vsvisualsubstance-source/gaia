//! Orologio dello show, follower (docs/show-clock.md): stato JSON in UDP a 50 Hz dal motore audio,
//! gruppo multicast 239.255.42.99:47810. Il bridge della Plancia ascolta 127.0.0.1:47810 sulla
//! stessa macchina: qui socket con SO_REUSEADDR e solo il multicast, cosi' convivono.
//! Senza stato da 2 s (o con --free) l'orologio e' locale: parte da 0 e conta da solo.

use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub pos: f64,
    pub rate: f64,
    pub playing: bool,
    pub at: Instant,
    pub master: String,
    pub packets: u64,
    pub via: &'static str,
}

pub struct ShowClock {
    snap: Arc<Mutex<Option<Snapshot>>>,
    started: Instant,
    free: bool,
}

impl ShowClock {
    pub fn start(port: u16, group: Ipv4Addr, free: bool) -> anyhow::Result<Self> {
        let snap = Arc::new(Mutex::new(None));
        if !free {
            // UDP non disponibile (porta presa: su OPS WSL in modalita' mirrored si riserva un blocco di
            // porte UDP che a volte la contiene): si va avanti con la riserva MQTT qui sotto
            if let Err(e) = Self::udp(port, group, snap.clone()) {
                eprintln!("orologio: UDP {port} non disponibile ({e}): solo MQTT");
            }
            // riserva: lo stesso stato da MQTT (1/s e a ogni cambio). Vale solo se l'UDP tace da 0,5 s
            // (motore audio senza UDP, o UDP fermato da un firewall)
            let s3 = snap.clone();
            let (host, port) = mqtt_addr();
            std::thread::Builder::new().name("orologio-mqtt".into()).spawn(move || {
                let mut mo = rumqttc::MqttOptions::new(format!("gaia-video-{}", std::process::id()), host, port);
                mo.set_keep_alive(Duration::from_secs(5));
                let (client, mut conn) = rumqttc::Client::new(mo, 64);
                let mut packets = 0u64;
                for ev in conn.iter() {
                    match ev {
                        Ok(rumqttc::Event::Incoming(rumqttc::Packet::ConnAck(_))) => {
                            let _ = client.try_subscribe("gaia/show/clock/state", rumqttc::QoS::AtMostOnce);
                        }
                        Ok(rumqttc::Event::Incoming(rumqttc::Packet::Publish(p))) => {
                            let Ok(v) = serde_json::from_slice::<serde_json::Value>(&p.payload) else { continue };
                            let (Some(pos), Some(playing)) = (v["pos"].as_f64(), v["playing"].as_bool()) else { continue };
                            if p.retain { continue; } // stato vecchio del broker
                            packets += 1;
                            let rate = v["rate"].as_f64().unwrap_or(1.0);
                            // ritardo del broker: sent_ms e' l'ora del master (stessa macchina o NTP)
                            let lag = v["sent_ms"].as_f64().map(|s| {
                                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(s);
                                ((now - s) / 1000.0).clamp(0.0, 0.5)
                            }).unwrap_or(0.0);
                            let pos = if playing { pos + lag * rate } else { pos };
                            let master = v["master"].as_str().unwrap_or("").to_string();
                            let mut g = s3.lock().unwrap();
                            if g.as_ref().map(|s: &Snapshot| s.via == "udp" && s.at.elapsed().as_secs_f64() < 0.5).unwrap_or(false) { continue; }
                            *g = Some(Snapshot { pos, rate, playing, at: Instant::now(), master, packets, via: "mqtt" });
                        }
                        Err(_) => std::thread::sleep(Duration::from_secs(1)),
                        _ => {}
                    }
                }
            })?;
        }
        Ok(Self { snap, started: Instant::now(), free })
    }

    /// stato dal multicast UDP (in un thread); errore se la porta non si apre
    fn udp(port: u16, group: Ipv4Addr, snap: Arc<Mutex<Option<Snapshot>>>) -> anyhow::Result<()> {
        let sock = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, Some(socket2::Protocol::UDP))?;
        sock.set_reuse_address(true)?;
        sock.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())?;
        let sock: UdpSocket = sock.into();
        // il multicast esce dall'interfaccia che sceglie il mittente (LAN, Hyper-V, Tailscale...):
        // si entra nel gruppo su tutte, loopback compreso
        let mut joined = 0;
        for a in if_addrs::get_if_addrs().unwrap_or_default() {
            if let std::net::IpAddr::V4(ip) = a.ip() {
                if sock.join_multicast_v4(&group, &ip).is_ok() { joined += 1; }
            }
        }
        if joined == 0 { sock.join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED)?; }
        sock.set_read_timeout(Some(Duration::from_millis(500)))?;
        let s2 = snap;
        std::thread::Builder::new().name("orologio".into()).spawn(move || {
            let mut buf = [0u8; 4096];
            let mut packets = 0u64;
            loop {
                let Ok(n) = sock.recv(&mut buf) else { continue };
                let Ok(v) = serde_json::from_slice::<serde_json::Value>(&buf[..n]) else { continue };
                let (Some(pos), Some(playing)) = (v["pos"].as_f64(), v["playing"].as_bool()) else { continue };
                packets += 1;
                let rate = v["rate"].as_f64().unwrap_or(1.0);
                let master = v["master"].as_str().unwrap_or("").to_string();
                *s2.lock().unwrap() = Some(Snapshot { pos, rate, playing, at: Instant::now(), master, packets, via: "udp" });
            }
        })?;
        Ok(())
    }

    /// posizione dell'orologio adesso, in secondi, e da dove viene
    pub fn now(&self) -> (f64, bool, &'static str) {
        if !self.free {
            if let Some(s) = self.snap.lock().unwrap().as_ref() {
                let age = s.at.elapsed().as_secs_f64();
                if age < 2.0 {
                    let pos = if s.playing { s.pos + age * s.rate } else { s.pos };
                    return (pos, s.playing, s.via);
                }
            }
        }
        (self.started.elapsed().as_secs_f64(), true, "locale")
    }

    /// per lo stato e il rapporto di salute: (master, via, eta' dell'ultimo stato in ms, pacchetti ricevuti)
    pub fn info(&self) -> (Option<String>, &'static str, Option<f64>, u64) {
        if self.free { return (None, "locale", None, 0); }
        match self.snap.lock().unwrap().as_ref() {
            Some(s) => (Some(s.master.clone()), s.via, Some(s.at.elapsed().as_secs_f64() * 1000.0), s.packets),
            None => (None, "locale", None, 0),
        }
    }

    pub fn master(&self) -> String {
        self.snap.lock().unwrap().as_ref().map(|s| format!("{} via {} ({} pacchetti)", s.master, s.via, s.packets)).unwrap_or_else(|| "nessuno".into())
    }
}

/// broker MQTT: GAIA_MQTT=host:porta, di default quello della Plancia sulla stessa macchina
fn mqtt_addr() -> (String, u16) {
    let v = std::env::var("GAIA_MQTT").unwrap_or_else(|_| "127.0.0.1:11883".into());
    let mut it = v.rsplitn(2, ':');
    let port = it.next().and_then(|p| p.parse().ok()).unwrap_or(11883);
    (it.next().unwrap_or("127.0.0.1").to_string(), port)
}
