//! Sorgenti dal vivo disponibili: sorgenti NDI in rete (nome e indirizzo) e webcam, cercate di continuo
//! con il DeviceMonitor di GStreamer. Finiscono nello stato (`sources`) per le interfacce, e
//! l'indirizzo NDI serve ad aprire la sorgente senza aspettare la ricerca (player.rs).
//!
//! NDI su una macchina con tante interfacce (Hyper-V, hotspot, Wi-Fi, Tailscale) spesso non trova
//! le sorgenti da solo: `--ndi-ips 192.168.1.73,...` le cerca anche a quegli indirizzi, con un file
//! di configurazione NDI solo per il motore (NDI_CONFIG_DIR), senza toccare quello di Windows.

use gstreamer as gst;
use gstreamer::prelude::*;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Default)]
pub struct Sources {
    pub ndi: Vec<(String, String)>, // nome ("MACCHINA (Sorgente)"), indirizzo ("ip:porta")
    pub cams: Vec<String>,
    /// ingressi audio (microfoni, linea, schede): per la reattivita' audio (audio_in.rs)
    pub mics: Vec<String>,
}

pub type Shared = Arc<Mutex<Sources>>;

/// file di configurazione NDI con gli indirizzi da cercare; va chiamato prima di qualunque uso di NDI
pub fn ndi_config(dir: &Path, ips: &str) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let v = serde_json::json!({ "ndi": { "networks": { "ips": ips } } });
    std::fs::write(dir.join("ndi-config.v1.json"), serde_json::to_vec_pretty(&v)?)?;
    // SAFETY: chiamata all'inizio di main, prima che partano gli altri thread
    unsafe { std::env::set_var("NDI_CONFIG_DIR", dir); }
    Ok(())
}

pub fn start() -> Shared {
    let shared: Shared = Arc::new(Mutex::new(Sources::default()));
    let sh = shared.clone();
    let _ = std::thread::Builder::new().name("dispositivi".into()).spawn(move || {
        if gst::init().is_err() { return; }
        let mon = gst::DeviceMonitor::new();
        mon.add_filter(Some("Source/Network"), None);
        mon.add_filter(Some("Video/Source"), None);
        mon.add_filter(Some("Audio/Source"), None);
        if mon.start().is_err() { return; }
        loop {
            let mut s = Sources::default();
            for d in mon.devices() {
                let class = d.device_class();
                if class.contains("Network") {
                    let p = d.properties();
                    let name = p.as_ref().and_then(|p| p.get::<String>("ndi-name").ok()).unwrap_or_else(|| d.display_name().to_string());
                    let url = p.as_ref().and_then(|p| p.get::<String>("url-address").ok()).unwrap_or_default();
                    if !s.ndi.iter().any(|x| x.0 == name) { s.ndi.push((name, url)); }
                } else if class.contains("Video/Source") {
                    let n = d.display_name().to_string();
                    if !s.cams.contains(&n) { s.cams.push(n); }
                } else if class.contains("Audio/Source") {
                    let n = d.display_name().to_string();
                    if !s.mics.contains(&n) { s.mics.push(n); }
                }
            }
            s.ndi.sort();
            s.cams.sort();
            s.mics.sort();
            *sh.lock().unwrap() = s;
            std::thread::sleep(Duration::from_secs(3));
        }
    });
    shared
}
