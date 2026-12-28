//! Verifica show (22/12/2026): prima dello show apre una volta ogni file della scaletta e delle
//! timeline (quella della Regia e quella dello show) e dice cosa non va: file mancanti, formati che
//! il motore non decodifica, file lenti ad aprirsi, decodifica sul processore, bitrate molto alti.
//! Aprendoli li lascia anche nella cache del disco del sistema, cosi' al primo GO si aprono prima.
//!
//! Comando `show.check`: risponde `ok` (o errore se e' gia' in corso), poi manda a chi l'ha chiesta
//! `{type:"check", running:true, done, total, now}` mentre lavora e alla fine
//! `{type:"check", running:false, total, secs, items:[{what, k, name, src, level, msg, ...}]}`.
//! level: "ok", "warn", "bad". Un file usato da piu' cue si apre una volta sola. I file si aprono
//! uno alla volta in un thread a parte: lo show in onda non si ferma.

use crate::player::{self, Player};
use crate::ws::Reply;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static RUNNING: AtomicBool = AtomicBool::new(false);

/// oltre questo il file e' lento ad aprirsi (al GO si vede il ritardo, se non e' in standby)
const SLOW_MS: f64 = 1000.0;
/// bitrate oltre cui il file e' pesante da leggere e decodificare (Mbit/s)
const HEAVY_MBPS: f64 = 80.0;

/// un file da verificare
pub struct Item {
    pub what: String, // "Cue 3", "Timeline", "Timeline Regia"
    pub k: i64,       // cue della scaletta, -1 per le timeline
    pub name: String,
    pub src: String,
    pub path: Result<PathBuf, String>,
    pub audio: bool, // file audio: si controlla solo che ci sia e si legge l'inizio
}

pub fn start(items: Vec<Item>, reply: Reply) -> Result<(), String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("verifica gia' in corso".into());
    }
    let r = std::thread::Builder::new().name("verifica".into()).spawn(move || {
        let t0 = Instant::now();
        let total = items.len();
        let mut seen: HashMap<PathBuf, Value> = HashMap::new();
        let mut out = Vec::new();
        for (n, it) in items.into_iter().enumerate() {
            let _ = reply.send(json!({ "type": "check", "running": true, "done": n, "total": total, "now": label(&it) }).to_string());
            let mut r = match &it.path {
                Err(e) => json!({ "level": "bad", "msg": e }),
                Ok(p) => seen.entry(p.clone()).or_insert_with(|| probe(p, it.audio)).clone(),
            };
            r["what"] = json!(it.what);
            r["k"] = json!(it.k);
            r["name"] = json!(it.name);
            r["src"] = json!(it.src);
            out.push(r);
        }
        let _ = reply.send(json!({ "type": "check", "running": false, "total": total, "secs": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0, "items": out }).to_string());
        RUNNING.store(false, Ordering::SeqCst);
    });
    r.map(|_| ()).map_err(|e| {
        RUNNING.store(false, Ordering::SeqCst);
        e.to_string()
    })
}

fn label(it: &Item) -> String {
    if it.name.is_empty() { it.what.clone() } else { format!("{} · {}", it.what, it.name) }
}

/// legge l'inizio del file (cache del disco); per l'audio e' tutta la verifica
fn warm(p: &Path, max: usize) -> std::io::Result<usize> {
    let mut f = std::fs::File::open(p)?;
    let mut buf = vec![0u8; 1 << 20];
    let mut n = 0;
    while n < max {
        let k = f.read(&mut buf)?;
        if k == 0 { break; }
        n += k;
    }
    Ok(n)
}

pub fn probe(p: &Path, audio: bool) -> Value {
    let Ok(meta) = std::fs::metadata(p) else { return json!({ "level": "bad", "msg": "file non trovato" }) };
    if !meta.is_file() { return json!({ "level": "bad", "msg": "non e' un file" }); }
    let mb = meta.len() as f64 / 1e6;
    let mb1 = (mb * 10.0).round() / 10.0;
    if audio {
        return match warm(p, 8 << 20) {
            Ok(_) => json!({ "level": "ok", "msg": format!("audio · {mb1} MB"), "mb": mb1 }),
            Err(e) => json!({ "level": "bad", "msg": format!("non si legge: {e}"), "mb": mb1 }),
        };
    }
    let t = Instant::now();
    let path = p.to_string_lossy();
    match Player::open(&path, false, 0.0, true) {
        Err(e) => {
            let m = e.to_string();
            let msg = if m.contains("missing a plug-in") { "formato non supportato dal motore: convertilo in H.264".to_string() } else { format!("non si apre: {m}") };
            json!({ "level": "bad", "msg": msg, "mb": mb1 })
        }
        Ok(pl) => {
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            let image = player::is_image(&path);
            let mut warn = Vec::new();
            if ms > SLOW_MS { warn.push(format!("lento ad aprirsi ({:.1} s)", ms / 1000.0)); }
            if !image && pl.decoder.starts_with("avdec") { warn.push(format!("decodificato dal processore ({}), non dalla scheda video", pl.decoder)); }
            let mbps = if pl.duration > 0.0 { mb * 8.0 / pl.duration } else { 0.0 };
            if mbps > HEAVY_MBPS { warn.push(format!("bitrate alto ({mbps:.0} Mbit/s)")); }
            if pl.width as u64 * pl.height as u64 > 3840 * 2160 { warn.push(format!("oltre il 4K ({}x{})", pl.width, pl.height)); }
            let info = if image { format!("immagine {}x{}", pl.width, pl.height) } else { format!("{}x{} · {:.0} fps · {} · {:.0} ms", pl.width, pl.height, pl.fps, pl.decoder, ms) };
            json!({
                "level": if warn.is_empty() { "ok" } else { "warn" },
                "msg": if warn.is_empty() { info.clone() } else { warn.join(" · ") },
                "info": info, "ms": ms.round(), "decoder": pl.decoder, "size": format!("{}x{}", pl.width, pl.height),
                "fps": (pl.fps * 100.0).round() / 100.0, "dur": (pl.duration * 100.0).round() / 100.0, "mb": mb1, "mbps": mbps.round(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_mancante_e_audio() {
        assert_eq!(probe(Path::new("C:/non/esiste.mp4"), false)["level"], "bad");
        let p = std::env::temp_dir().join("gaia-check-audio.wav");
        std::fs::write(&p, [0u8; 1000]).unwrap();
        let r = probe(&p, true);
        assert_eq!(r["level"], "ok");
        // un file che non e' un video: non si apre
        let r = probe(&p, false);
        assert_eq!(r["level"], "bad", "{r}");
        let _ = std::fs::remove_file(&p);
    }
}
