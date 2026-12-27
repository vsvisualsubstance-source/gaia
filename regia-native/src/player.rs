//! Player bloccato della Regia Standalone (10/12/2026, makePlayer/LOCK della v8). Il regista crea un
//! file `.regia-player`: il set intero, il titolo dello spettacolo e l'elenco dei file della scaletta
//! con l'impronta (fileFP della v8: primi e ultimi 256 KB e la misura). Chi apre il player carica la
//! cartella dello spettacolo (i file diversi dagli originali si scartano) e puo' solo andare in scena:
//! scaletta, programma, uscite, mix, scorciatoie. Niente file nuovi, niente set da salvare, niente
//! registrazione; "Ripristina scaletta originale" riporta ordine e tempi come li ha preparati il regista.
//!
//! Il player tiene i suoi dati a parte (`RegiaStandalone\player\<id>`): scaletta, layout e modello del
//! motore non toccano quelli della Regia Standalone.

use crate::{AppWindow, Sh, Ws, abin, bins, common, engine, set, show};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const EXT: &str = "regia-player";
/// pannelli del player (LKALLOW della v8, + la timeline: solo play / pausa / stop, e l'Audio ridotto
/// a scheda, volume e livello per scegliere la scheda del teatro, anche ASIO; 11/12/2026)
pub const ALLOW: [&str; 7] = ["show", "pgm", "out", "mix", "keys", "tl", "aud"];

#[derive(Clone, Debug)]
pub struct PFile {
    pub name: String,
    pub size: u64,
    pub fp: String,
    pub audio: bool,
    /// carattere caricato in Tessuto Testi (27/12)
    pub font: bool,
}

#[derive(Debug)]
pub struct Lock {
    pub id: String,
    pub title: String,
    pub files: Vec<PFile>,
    pub set: Value,
    /// cartella del file .regia-player: li' si cercano i file all'avvio
    pub dir: PathBuf,
}

static LOCK: OnceLock<Lock> = OnceLock::new();

pub fn locked() -> bool {
    LOCK.get().is_some()
}

/// cartella dei dati del player (None fuori dal player)
pub fn data_sub() -> Option<String> {
    LOCK.get().map(|l| l.id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect())
}

/// l'argomento `--player FILE` o un file `.regia-player` (doppio clic): legge il player.
/// None = non e' un player; Some(Err) = il file non va
pub fn detect(args: &[String]) -> Option<Result<(), String>> {
    let p = args
        .iter()
        .position(|a| a == "--player")
        .and_then(|i| args.get(i + 1))
        .or_else(|| args.iter().skip(1).find(|a| a.to_lowercase().ends_with(&format!(".{EXT}"))))?;
    let path = PathBuf::from(p);
    Some(read(&path).map(|l| {
        let _ = LOCK.set(l);
    }))
}

fn read(path: &Path) -> Result<Lock, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: Value = serde_json::from_slice(&b).map_err(|e| format!("player non valido: {e}"))?;
    let files: Vec<PFile> = v["files"]
        .as_array()
        .ok_or("player non valido: manca l'elenco dei file")?
        .iter()
        .map(|f| PFile {
            name: f["name"].as_str().unwrap_or("").to_string(),
            size: f["size"].as_u64().unwrap_or(0),
            fp: f["fp"].as_str().unwrap_or("").to_string(),
            audio: f["kind"].as_str() == Some("a"),
            font: f["kind"].as_str() == Some("f"),
        })
        .filter(|f| !f.name.is_empty())
        .collect();
    if !v["set"].is_object() {
        return Err("player non valido: manca il set".into());
    }
    Ok(Lock {
        id: v["id"].as_str().unwrap_or("player").to_string(),
        title: v["title"].as_str().unwrap_or("Spettacolo").to_string(),
        files,
        set: v["set"].clone(),
        dir: path.parent().map(Path::to_path_buf).unwrap_or_default(),
    })
}

/// impronta di un file (fileFP della v8): FNV sui primi e ultimi 256 KB, con la misura
pub fn fingerprint(path: &Path) -> std::io::Result<String> {
    const N: u64 = 262_144;
    let mut f = std::fs::File::open(path)?;
    let size = f.metadata()?.len();
    let mut h: u32 = 0x811c_9dc5;
    let mut h2: u32 = 0x9e37_79b9 ^ (size as u32);
    let mut eat = |b: &[u8]| {
        for &x in b {
            h = (h ^ x as u32).wrapping_mul(16_777_619);
            h2 = (h2 ^ x as u32).wrapping_mul(2_246_822_519);
        }
    };
    let mut buf = vec![0u8; N.min(size) as usize];
    f.read_exact(&mut buf)?;
    eat(&buf);
    if size > N {
        let from = N.max(size - N);
        f.seek(SeekFrom::Start(from))?;
        let mut b2 = vec![0u8; (size - from) as usize];
        f.read_exact(&mut b2)?;
        eat(&b2);
    }
    Ok(format!("{h:x}-{h2:x}-{size:x}"))
}

/// caratteri trovati nella cartella dello spettacolo: nome del file e percorso
static FONTS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn base_name(p: &str) -> String {
    p.rsplit(['/', '\\']).next().unwrap_or(p).to_string()
}

/// i canali del set che usano un carattere caricato: (canale, percorso del regista)
fn set_fonts(set: &Value) -> Vec<(usize, String)> {
    set["ch"].as_array().into_iter().flatten().enumerate()
        .filter_map(|(i, c)| c["testi"]["file"].as_str().filter(|f| !f.is_empty()).map(|f| (i, f.to_string())))
        .collect()
}

/// ai canali con Tessuto Testi il carattere trovato qui, al posto del percorso del regista
fn send_fonts() {
    let Some(l) = LOCK.get() else { return };
    let f = FONTS.lock().unwrap();
    for (i, p) in set_fonts(&l.set) {
        if let Some(np) = f.get(&base_name(&p)) {
            engine::send_quiet(json!({ "cmd": "ch.set", "ch": i, "testi": { "file": np } }));
        }
    }
}

/// il file c'e' gia' (caricato e presente sul disco)
fn have(w: &PFile) -> bool {
    if w.font {
        return FONTS.lock().unwrap().get(&w.name).is_some_and(|p| Path::new(p).exists());
    }
    let p = if w.audio { abin::find(&w.name) } else { bins::find_by_name(&w.name) };
    p.is_some_and(|p| Path::new(&p).exists())
}

/// file pronti / file dello spettacolo
pub fn counts() -> (usize, usize) {
    LOCK.get().map(|l| (l.files.iter().filter(|w| have(w)).count(), l.files.len())).unwrap_or((0, 0))
}

/// file della cartella (e sottocartelle, fino a 4 livelli), per nome
fn walk(dir: &Path, depth: usize, out: &mut HashMap<String, Vec<PathBuf>>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let n = e.file_name().to_string_lossy().to_string();
        if n.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            if depth < 4 {
                walk(&p, depth + 1, out);
            }
        } else {
            out.entry(n).or_default().push(p);
        }
    }
}

/// carica dalla cartella i file dello spettacolo che mancano (lockLoad della v8)
pub fn load_dir(ui: &AppWindow, dir: &Path) {
    let Some(l) = LOCK.get() else { return };
    let mut found = HashMap::new();
    walk(dir, 0, &mut found);
    let (mut ok, mut bad) = (0, Vec::new());
    let mut moved: Vec<(String, String)> = vec![];
    for w in l.files.iter().filter(|w| !have(w)) {
        let Some(cands) = found.get(&w.name) else { continue };
        // un file con lo stesso nome: deve essere lo stesso (misura e impronta)
        let good = cands.iter().find(|p| std::fs::metadata(p).is_ok_and(|m| m.len() == w.size) && fingerprint(p).is_ok_and(|f| f == w.fp));
        match good {
            Some(p) => {
                let ps = p.to_string_lossy().replace('\\', "/");
                if w.font {
                    FONTS.lock().unwrap().insert(w.name.clone(), ps);
                    ok += 1;
                    continue;
                }
                if w.audio {
                    abin::add(&ps);
                } else {
                    bins::add(0, &ps);
                }
                moved.push((w.name.clone(), ps));
                ok += 1;
            }
            None => bad.push(w.name.clone()),
        }
    }
    // canali che suonavano un file dello spettacolo (percorso del regista): al file trovato qui
    if !moved.is_empty() {
        let chans: Vec<String> = crate::mixer_ui::with(|m| m.chans.iter().map(|c| c.src.clone()).collect());
        for (i, src) in chans.iter().enumerate() {
            let Some(p) = src.strip_prefix("m:") else { continue };
            let nm = Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if let Some((_, np)) = moved.iter().find(|(n, np)| *n == nm && np != p).filter(|_| !Path::new(p).exists()) {
                engine::send_quiet(json!({ "cmd": "ch.set", "ch": i, "src": format!("m:{np}") }));
            }
        }
        show::files_changed();
    }
    send_fonts();
    let (n, tot) = counts();
    let mut msg = format!("{n}/{tot} file dello spettacolo caricati");
    if !bad.is_empty() {
        msg += &format!(" · {} diversi dagli originali, scartati: {}", bad.len(), bad.iter().take(2).cloned().collect::<Vec<_>>().join(", "));
    }
    if ok == 0 && bad.is_empty() && n < tot {
        msg += " · nella cartella non ci sono i file che mancano";
    }
    common::info(ui, msg);
    refresh(ui);
}

/// barra del player: titolo e file pronti
pub fn refresh(ui: &AppWindow) {
    let Some(l) = LOCK.get() else { return };
    let (n, tot) = counts();
    ui.set_lock_title(l.title.clone().into());
    ui.set_lock_stat(if n == tot { format!("{n}/{n} file pronti") } else { format!("{n}/{tot} file caricati") }.into());
    ui.set_lock_ready(n == tot);
}

/// primo collegamento al motore: alla prima apertura il set del player (dopo resta quello in uso,
/// salvato nella cartella del player)
pub fn on_connect(ui: &AppWindow) {
    let Some(l) = LOCK.get() else { return };
    let mark = crate::local::data_dir().join("player-avviato");
    if mark.exists() {
        send_fonts();
        return;
    }
    set::apply_player(ui, &l.set);
    let _ = std::fs::write(&mark, &l.title);
    load_dir(ui, &l.dir);
}

/// all'avvio del player: interfaccia bloccata, layout Teatro, file dalla cartella del player
pub fn start(ui: &AppWindow) {
    let Some(l) = LOCK.get() else { return };
    ui.set_locked(true);
    ui.global::<Sh>().set_locked(true);
    ui.global::<Ws>().set_locked(true);
    ui.global::<crate::Mix>().set_locked(true);
    // la timeline solo se lo spettacolo ne ha una (set del player, non quella di prova)
    let allow: Vec<&str> = ALLOW.iter().copied().filter(|p| *p != "tl" || crate::tl::has_content(&l.set["tl"])).collect();
    crate::layout::lock_to(&allow);
    refresh(ui);
    let dir = l.dir.clone();
    load_dir(ui, &dir);
    ui.on_lock_dir({
        let w = ui.as_weak();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let start = LOCK.get().map(|l| l.dir.clone()).unwrap_or_default();
            if let Some(d) = rfd::FileDialog::new().set_title("Cartella dello spettacolo").set_directory(start).pick_folder() {
                load_dir(&ui, &d);
            }
        }
    });
    ui.on_lock_reset({
        let w = ui.as_weak();
        move || {
            let (Some(ui), Some(l)) = (w.upgrade(), LOCK.get()) else { return };
            engine::send_quiet(json!({ "cmd": "panic", "t": 1 }));
            let mut s = l.set["show"].clone();
            s["sb"] = json!(0);
            s["sel"] = json!(-1);
            show::from_set(&s);
            common::info(&ui, "Scaletta originale ripristinata".into());
        }
    });
}

/// Crea player…: controlla i file, chiede dove salvarlo, il resto quando arriva il modello del
/// motore (set::on_model)
pub fn make(ui: &AppWindow) {
    if locked() {
        return;
    }
    if !ui.get_connected() {
        common::err(ui, "Motore video non collegato".into());
        return;
    }
    let cues = show::to_value()["cues"].as_array().cloned().unwrap_or_default();
    if cues.is_empty() {
        common::err(ui, "Scaletta vuota: prepara prima i cue".into());
        return;
    }
    let want = used_media(&cues);
    let miss: Vec<&str> = want.iter().filter(|w| w.1.as_deref().is_none_or(|p| !Path::new(p).exists())).map(|w| w.0.as_str()).collect();
    if !miss.is_empty() {
        let more = if miss.len() > 3 { format!(" e altri {}", miss.len() - 3) } else { String::new() };
        common::err(ui, format!("Prima carica tutti i file usati (scaletta, timeline, canali). Mancano: {}{more}", miss[..miss.len().min(3)].join(", ")));
        return;
    }
    // caratteri caricati in Tessuto Testi: senza, sul PC del teatro il testo cambierebbe carattere
    let fonts = used_fonts();
    if let Some(p) = fonts.iter().find(|p| !p.exists()) {
        common::err(ui, format!("Manca il carattere caricato in Tessuto Testi: {}", p.display()));
        return;
    }
    let name = ui.get_set_name().to_string();
    let name = if name.is_empty() || name == "Set senza nome" { "Spettacolo".to_string() } else { name };
    let Some(path) = rfd::FileDialog::new()
        .set_title("Crea player: nome dello spettacolo e cartella")
        .add_filter("Player Regia", &[EXT])
        .set_file_name(format!("{name} - player.{EXT}"))
        .save_file()
    else {
        return;
    };
    let title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let title = title.strip_suffix(" - player").unwrap_or(&title).trim().to_string();
    let mut files = vec![];
    let mut paths = vec![];
    for (n, p, a) in &want {
        let p = PathBuf::from(p.as_deref().unwrap_or(""));
        match (std::fs::metadata(&p), fingerprint(&p)) {
            (Ok(m), Ok(fp)) => {
                let mut f = json!({ "name": n, "bin": n, "size": m.len(), "fp": fp });
                if *a {
                    f["kind"] = json!("a");
                }
                files.push(f);
                paths.push(p);
            }
            (Err(e), _) | (_, Err(e)) => {
                common::err(ui, format!("{n}: {e}"));
                return;
            }
        }
    }
    for p in fonts {
        match (std::fs::metadata(&p), fingerprint(&p)) {
            (Ok(m), Ok(fp)) => {
                let n = base_name(&p.to_string_lossy());
                files.push(json!({ "name": n, "bin": n, "size": m.len(), "fp": fp, "kind": "f" }));
                paths.push(p);
            }
            (Err(e), _) | (_, Err(e)) => {
                common::err(ui, format!("Carattere di Tessuto Testi, {}: {e}", p.display()));
                return;
            }
        }
    }
    set::request_player(path, title, files, paths);
}

/// tutti i media usati dal set, senza doppioni: (nome, percorso, audio). Scaletta, timeline (clip
/// video e tracce audio) e sorgenti dei canali del mixer (11/12/2026: prima solo la scaletta, e un
/// set con la timeline non trovava i suoi file nel player). Il player li cerca per nome
fn used_media(cues: &[Value]) -> Vec<(String, Option<String>, bool)> {
    let mut want: Vec<(String, Option<String>, bool)> = vec![];
    let mut add = |src: &str| {
        let (n, p, a) = if let Some(n) = src.strip_prefix("a:") {
            (abin::name(n), abin::find(n), true)
        } else if let Some(n) = src.strip_prefix("m:") {
            let p = show::engine_src(src).strip_prefix("m:").map(String::from).filter(|p| Path::new(p).exists());
            (Path::new(n).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or(n.into()), p, false)
        } else {
            return;
        };
        if !want.iter().any(|w| w.0 == n) {
            want.push((n, p, a));
        }
    };
    for q in cues {
        add(q["src"].as_str().unwrap_or(""));
    }
    let tl = crate::tl::to_value();
    for tr in tl["tracks"].as_array().into_iter().flatten() {
        if tr["type"] != "clip" && tr["type"] != "audio" {
            continue;
        }
        for it in tr["items"].as_array().into_iter().flatten() {
            add(it["src"].as_str().unwrap_or(""));
        }
    }
    for src in crate::mixer_ui::with(|m| m.chans.iter().map(|c| c.src.clone()).collect::<Vec<_>>()) {
        add(&src);
    }
    want
}

/// caratteri caricati nei canali con Tessuto Testi, senza doppioni
fn used_fonts() -> Vec<PathBuf> {
    let k = crate::testi::PAGINA.testi.iter().position(|t| t.0 == "file").unwrap_or(0);
    let n = crate::pagina::di("testi").unwrap_or(0);
    let mut out: Vec<PathBuf> = vec![];
    for f in crate::mixer_ui::with(|m| m.chans.iter().map(|c| c.pag[n].testi[k].clone()).collect::<Vec<_>>()) {
        let p = PathBuf::from(&f);
        if !f.is_empty() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// dopo il salvataggio del player: copia i file usati nella sua cartella (se si vuole)
pub fn offer_copy(ui: &AppWindow, path: &Path, paths: Vec<PathBuf>) {
    let Some(dir) = path.parent().map(Path::to_path_buf) else { return };
    let n_all = paths.len();
    let todo: Vec<PathBuf> = paths.into_iter().filter(|p| p.parent() != Some(dir.as_path())).collect();
    if todo.is_empty() {
        common::info(ui, format!("Player creato: {} · i {n_all} file usati sono già nella sua cartella", path.display()));
        return;
    }
    let bytes: u64 = todo.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    let size = if bytes >= 1 << 30 { format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64) } else { format!("{:.0} MB", bytes as f64 / (1u64 << 20) as f64) };
    let text = format!(
        "Player creato: {}\n\nPer consegnarlo servono tutti i media usati (scaletta, timeline, canali) nella stessa cartella: {} file, {size}. Li copio adesso?",
        path.display(),
        todo.len()
    );
    common::ask(ui, "Player creato", text, rfd::MessageButtons::YesNo, rfd::MessageLevel::Info, move |ui, r| {
        if r != rfd::MessageDialogResult::Yes {
            common::info(ui, "Player creato. Mettilo in una cartella con tutti i media usati e consegna la cartella.".into());
            return;
        }
        copy_files(ui, dir, todo);
    });
}

/// copia i media nella cartella del player, in un thread
fn copy_files(ui: &AppWindow, dir: PathBuf, todo: Vec<PathBuf>) {
    common::info(ui, format!("Copio {} file nella cartella del player…", todo.len()));
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let mut errs = vec![];
        for p in &todo {
            let Some(n) = p.file_name() else { continue };
            let to = dir.join(n);
            if to.exists() && std::fs::metadata(&to).ok().map(|m| m.len()) == std::fs::metadata(p).ok().map(|m| m.len()) {
                continue;
            }
            if let Err(e) = std::fs::copy(p, &to) {
                errs.push(format!("{}: {e}", n.to_string_lossy()));
            }
        }
        let _ = w.upgrade_in_event_loop(move |ui| {
            if errs.is_empty() {
                common::info(&ui, "Player pronto: cartella completa da consegnare".into());
            } else {
                common::err(&ui, format!("Copia non riuscita per {} file: {}", errs.len(), errs[0]));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caratteri_del_set() {
        let set = json!({ "ch": [{ "src": "lava" }, { "src": "testi", "testi": { "font": 6, "file": "D:\\font\\Mio.ttf" } }, { "testi": { "file": "" } }] });
        assert_eq!(set_fonts(&set), vec![(1, "D:\\font\\Mio.ttf".to_string())]);
        assert_eq!((base_name("D:\\font\\Mio.ttf"), base_name("C:/x/Mio.ttf")), ("Mio.ttf".into(), "Mio.ttf".to_string()));
        assert_eq!(crate::testi::PAGINA.testi.iter().filter(|t| t.0 == "file").count(), 1);
    }

    #[test]
    fn impronta_come_la_v8() {
        // file piccolo: una sola parte
        let d = std::env::temp_dir().join("gaia_fp_test.bin");
        std::fs::write(&d, b"abc").unwrap();
        let fp = fingerprint(&d).unwrap();
        // calcolo a mano: FNV-1a 32 su "abc" e la seconda con seme 0x9e3779b9^3
        let mut h: u32 = 0x811c9dc5;
        let mut h2: u32 = 0x9e3779b9 ^ 3;
        for &x in b"abc" {
            h = (h ^ x as u32).wrapping_mul(16777619);
            h2 = (h2 ^ x as u32).wrapping_mul(2246822519);
        }
        assert_eq!(fp, format!("{h:x}-{h2:x}-3"));
        assert_eq!(h, 0x1a47e90b);
        let _ = std::fs::remove_file(d);
    }
}
