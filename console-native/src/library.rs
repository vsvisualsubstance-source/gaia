//! Tracce analizzate dal motore audio: un file <id>.json per traccia nella cache di gaia-audio
//! (titolo, artista, durata, griglia, forma d'onda). La console le legge da li', sulla stessa
//! macchina del motore: niente bridge in mezzo.

use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub folder: String,
    pub bpm: f64,
    pub seconds: f64,
}

/// id valido: 16 cifre esadecimali (come lo vuole il motore)
pub fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// "Artista - Titolo myfreemp3.vip .mp3" / "12345678_Titolo_(Remix).mp3" -> (artista, titolo)
fn from_filename(path: &str) -> (String, String) {
    let file = path.rsplit('/').next().unwrap_or(path);
    let lower = file.to_lowercase();
    let mut base = [".mp3", ".flac", ".wav"].iter().find(|e| lower.ends_with(*e)).map(|e| &file[..file.len() - e.len()]).unwrap_or(file).to_string();
    // firma del sito, "(1)" delle copie scaricate due volte, prefisso numerico, trattini bassi
    while let Some(i) = base.to_lowercase().find("myfreemp3.vip") {
        base.replace_range(i..i + "myfreemp3.vip".len(), " ");
    }
    let mut b = base.trim().to_string();
    if b.ends_with(')') {
        if let Some(i) = b.rfind('(') {
            if i + 2 < b.len() && b[i + 1..b.len() - 1].chars().all(|c| c.is_ascii_digit()) {
                b = b[..i].trim_end().to_string();
            }
        }
    }
    if let Some(i) = b.find('_') {
        if i > 0 && b[..i].chars().all(|c| c.is_ascii_digit()) {
            b = b[i + 1..].to_string();
        }
    }
    let b = b.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    match b.find(" - ") {
        Some(i) if i > 0 => (b[..i].trim().to_string(), b[i + 3..].trim().to_string()),
        _ => (String::new(), b),
    }
}

/// stessa pulizia della Plancia (plancia/audio-lib.js, summary)
fn track_of(id: &str, v: &Value) -> Track {
    let path = v["path"].as_str().unwrap_or("");
    let folder = path.rsplit_once('/').map(|(f, _)| f).unwrap_or("");
    let (fa, ft) = from_filename(path);
    let artist = v["artist"].as_str().map(str::trim).filter(|a| !a.is_empty()).map(String::from).unwrap_or(fa);
    let mut title = v["title"].as_str().unwrap_or("").to_string();
    if let Some(i) = title.to_lowercase().find("myfreemp3.vip") {
        title.truncate(i);
    }
    let mut title = title.trim().to_string();
    // firma del sito tagliata a meta' in fondo al tag ("... m", "... myfreemp3.")
    if let Some(i) = title.rfind(' ') {
        let tail = title[i + 1..].to_lowercase();
        if !tail.is_empty() && "myfreemp3.vip".starts_with(&tail) {
            title = title[..i].trim().to_string();
        }
    }
    if title.is_empty() {
        title = ft.clone();
    }
    // tag "Artista - Titolo": l'artista ha gia' la sua riga
    if !artist.is_empty() && title.to_lowercase().starts_with(&format!("{} - ", artist.to_lowercase())) {
        title = title[artist.len() + 3..].to_string();
    }
    // tag ID3v1 tagliato a 30 caratteri: se e' l'inizio del titolo del nome file, vale quello intero
    if ft.to_lowercase().starts_with(&title.to_lowercase()) && ft.len() > title.len() {
        title = ft;
    }
    Track {
        id: id.to_string(),
        title,
        artist,
        folder: folder.to_string(),
        bpm: v["grid"]["bpm"].as_f64().unwrap_or(0.0),
        seconds: v["seconds"].as_f64().unwrap_or(0.0),
    }
}

pub fn read(cache: &Path, id: &str) -> Option<(Track, Vec<u8>)> {
    if !valid_id(id) {
        return None;
    }
    let v: Value = serde_json::from_str(&std::fs::read_to_string(cache.join(format!("{id}.json"))).ok()?).ok()?;
    let wave = v["wave"]["overview"].as_array().map(|a| a.iter().map(|x| x.as_u64().unwrap_or(0).min(255) as u8).collect()).unwrap_or_default();
    Some((track_of(id, &v), wave))
}

/// tutte le tracce analizzate, in ordine di cartella e titolo
pub fn scan(cache: &Path) -> Vec<Track> {
    let mut out: Vec<Track> = std::fs::read_dir(cache)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let id = name.strip_suffix(".json")?;
                    if !valid_id(id) {
                        return None; // .cues.json, devices.json, playlists.json...
                    }
                    let v: Value = serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok()?;
                    v["path"].as_str()?;
                    Some(track_of(id, &v))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.folder.to_lowercase().cmp(&b.folder.to_lowercase()).then(a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    out
}

/// filtro della ricerca: tutte le parole devono comparire in titolo, artista o cartella
pub fn matches(t: &Track, q: &str) -> bool {
    let hay = format!("{} {} {}", t.title, t.artist, t.folder).to_lowercase();
    q.split_whitespace().all(|w| hay.contains(&w.to_lowercase()))
}

/// forma d'onda intera (picchi 0..255) -> immagine RGBA w x h, specchiata attorno al centro
pub fn wave_rgba(over: &[u8], w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 4];
    if over.is_empty() {
        return px;
    }
    let mid = h as f32 / 2.0;
    // i brani masterizzati stanno quasi sempre al massimo: si allarga la fascia fra il piu' basso
    // e il piu' alto, cosi' si vedono pause, break e drop
    let (lo, hi) = (*over.iter().min().unwrap_or(&0) as f32, *over.iter().max().unwrap_or(&255) as f32);
    let span = (hi - lo).max(1.0);
    for x in 0..w {
        // picco massimo dei punti che cadono in questa colonna
        let a = x * over.len() / w;
        let b = ((x + 1) * over.len() / w).max(a + 1).min(over.len());
        let p = 0.12 + 0.88 * ((over[a..b].iter().copied().max().unwrap_or(0) as f32 - lo) / span).powf(1.5);
        let half = (p * mid).max(0.5);
        for y in 0..h {
            if (y as f32 + 0.5 - mid).abs() <= half {
                let i = (y * w + x) * 4;
                px[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titolo_cartella_e_filtro() {
        let v: Value = serde_json::json!({"path": "BEAT 1024/Artista - Brano (Mix).mp3", "title": null, "artist": "Steve", "seconds": 300.5, "grid": {"bpm": 128.0}});
        let t = track_of("00c78a5a9b75f547", &v);
        assert_eq!((t.title.as_str(), t.folder.as_str(), t.bpm), ("Brano (Mix)", "BEAT 1024", 128.0));
        // tag ID3v1 tagliato e firma del sito: vale il nome del file
        let v: Value = serde_json::json!({"path": "BEAT 0225/Baldo, Third Son - Highways for Daze (Original Mix) myfreemp3.vip .mp3", "title": "Baldo, Third Son - Highways fo", "artist": null});
        let t2 = track_of("00c78a5a9b75f547", &v);
        assert_eq!((t2.artist.as_str(), t2.title.as_str()), ("Baldo, Third Son", "Highways for Daze (Original Mix)"));
        assert_eq!(from_filename("x/12345678_Un_Brano_(1).mp3"), (String::new(), "Un Brano".to_string()));
        assert!(matches(&t, "beat steve"));
        assert!(!matches(&t, "techno"));
        assert!(valid_id("00c78a5a9b75f547") && !valid_id("devices") && !valid_id("../../x"));
    }

    #[test]
    fn forma_d_onda() {
        let px = wave_rgba(&[0, 255, 0, 255], 4, 10, [1, 2, 3]);
        // colonna 1 piena, colonna 0 solo la fascia minima al centro
        let at = |x: usize, y: usize| px[(y * 4 + x) * 4 + 3];
        assert_eq!((at(1, 0), at(1, 9)), (255, 255));
        assert_eq!((at(0, 0), at(0, 9)), (0, 0));
    }
}
