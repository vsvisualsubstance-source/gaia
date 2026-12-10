//! File audio della Regia Standalone (10/12/2026; ABIN della Regia v8).
//!
//! I cue audio e le clip delle tracce audio della timeline puntano a un file per nome ("a:nome.wav"),
//! come nella v8; qui c'e' l'elenco dei file (percorsi) per ritrovarli. Al motore va il percorso
//! ("a:C:/.../nome.wav"), il motore li suona sulla scheda audio.
//!
//! L'elenco sta nel set (`abin`, percorsi; la v8 lo ignora) e in abins.json nella cartella dei dati.

use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::Ordering;

pub const AUDIO_EXT: [&str; 9] = ["wav", "mp3", "m4a", "aac", "flac", "ogg", "opus", "aif", "aiff"];

thread_local! {
    static AB: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn file() -> std::path::PathBuf {
    crate::local::data_dir().join("abins.json")
}

fn store() {
    let v = AB.with(|b| json!(*b.borrow()));
    let _ = std::fs::write(file(), v.to_string());
}

pub fn name(p: &str) -> String {
    Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.into())
}

pub fn stem(n: &str) -> String {
    Path::new(n).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| n.into())
}

pub fn init() {
    if let Some(v) = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok()) {
        AB.with(|b| *b.borrow_mut() = v);
    }
}

/// aggiunge un file (un nome, un file: lo stesso nome prende il percorso nuovo); true se e' nuovo
pub fn add(p: &str) -> bool {
    let p = p.replace('\\', "/");
    let n = name(&p);
    let new = AB.with(|b| {
        let mut b = b.borrow_mut();
        match b.iter().position(|x| name(x) == n) {
            Some(k) => {
                let same = b[k].eq_ignore_ascii_case(&p);
                b[k] = p.clone();
                !same
            }
            None => {
                b.push(p.clone());
                true
            }
        }
    });
    if new {
        crate::set::DIRTY.store(true, Ordering::Relaxed);
        store();
    }
    new
}

/// percorso dal nome ("a:nome.wav" della v8), se c'e' e il file esiste
pub fn find(n: &str) -> Option<String> {
    if Path::new(n).is_absolute() {
        return Some(n.to_string());
    }
    AB.with(|b| b.borrow().iter().find(|p| name(p) == n).cloned())
}

/// il nome manca: nessun file con quel nome, o il file non c'e' piu'
pub fn missing(n: &str) -> bool {
    find(n).is_none_or(|p| !Path::new(&p).is_file())
}

/// sorgente per il motore: "a:nome" -> "a:percorso"
pub fn engine_src(src: &str) -> String {
    match src.strip_prefix("a:") {
        Some(n) => format!("a:{}", find(n).unwrap_or_else(|| n.to_string())),
        None => src.to_string(),
    }
}

/// nomi dei file, in ordine
pub fn names() -> Vec<String> {
    AB.with(|b| b.borrow().iter().map(|p| name(p)).collect())
}

pub fn to_value() -> Value {
    AB.with(|b| json!(*b.borrow()))
}

/// set aperto: il suo elenco (abin)
pub fn from_set(v: &Value) {
    let l: Vec<String> = v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    AB.with(|b| *b.borrow_mut() = l);
    store();
}

pub fn clear() {
    AB.with(|b| b.borrow_mut().clear());
    store();
}

/// scegli file audio (uno o piu'): entrano nell'elenco, tornano i nomi
pub fn pick(title: &str, many: bool) -> Vec<String> {
    let d = rfd::FileDialog::new().set_title(title).add_filter("Audio", &AUDIO_EXT).add_filter("Tutti i file", &["*"]);
    let files = if many { d.pick_files().unwrap_or_default() } else { d.pick_file().into_iter().collect() };
    files
        .iter()
        .map(|f| {
            let p = f.to_string_lossy().replace('\\', "/");
            add(&p);
            name(&p)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_e_percorso() {
        AB.with(|b| *b.borrow_mut() = vec!["C:/musica/tema.wav".into()]);
        assert_eq!(find("tema.wav").as_deref(), Some("C:/musica/tema.wav"));
        assert_eq!(engine_src("a:tema.wav"), "a:C:/musica/tema.wav");
        assert_eq!(engine_src("a:altro.mp3"), "a:altro.mp3");
        assert_eq!(engine_src("m:x.mp4"), "m:x.mp4");
        assert!(missing("altro.mp3"));
        assert_eq!(stem("tema.wav"), "tema");
    }
}
