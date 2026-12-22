//! Libreria: tracce, filtri, ordine, playlist; la lista mostrata e le tendine.

use crate::*;
use serde_json::{Value, json};
use slint::{ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::Sender;

thread_local! {
    /// libreria e i suoi filtri, nel thread dell'interfaccia
    pub(crate) static LIB: RefCell<Lib> = RefCell::new(Lib::default());
}

/// libreria: tracce, filtri, ordine, playlist e quello che arriva da motore e bridge
pub(crate) struct Lib {
    pub(crate) all: Vec<Track>,
    pub(crate) q: String,
    /// "" = tutte le cartelle
    pub(crate) folder: String,
    pub(crate) sort: String,
    pub(crate) up: bool,
    pub(crate) hide_played: bool,
    pub(crate) played: HashSet<String>,
    /// tracce sui deck A e B
    pub(crate) decks: [String; 2],
    /// BPM a tempo attuale del deck master (0 = nessuno)
    pub(crate) master_bpm: f64,
    /// tonalita' (Camelot) della traccia del deck master ("" = nessuna)
    pub(crate) master_key: String,
    pub(crate) model: Rc<VecModel<TrackRow>>,
    /// playlist del bridge (come le salva: {id, name, tracks, updated, folder?})
    pub(crate) playlists: Vec<Value>,
    /// playlist mostrata ("" = tutta la libreria) e destinazione del +
    pub(crate) view: String,
    pub(crate) target: String,
    /// cartelle musica (/api/audio/roots) e stato dell'analisi (audio_analyze)
    pub(crate) roots: Vec<Value>,
    pub(crate) analyze: Value,
    /// per mandare messaggi al bridge
    pub(crate) btx: Option<Sender<String>>,
    /// indirizzo http del bridge (127.0.0.1:8080), per sfogliare le cartelle
    pub(crate) host: String,
}

impl Default for Lib {
    fn default() -> Self {
        Lib {
            all: Vec::new(),
            q: String::new(),
            folder: String::new(),
            sort: "folder".into(),
            up: true,
            hide_played: false,
            played: HashSet::new(),
            decks: Default::default(),
            master_bpm: 0.0,
            master_key: String::new(),
            model: Rc::new(VecModel::default()),
            playlists: Vec::new(),
            view: String::new(),
            target: String::new(),
            roots: Vec::new(),
            analyze: Value::Null,
            btx: None,
            host: String::new(),
        }
    }
}

pub(crate) const ALL_FOLDERS: &str = "Tutte le cartelle";
pub(crate) const ALL_TRACKS: &str = "Tutta la libreria";

/// BPM vicino al master: entro il 6 %, anche a meta' o al doppio
pub(crate) fn bpm_near(bpm: f64, master: f64) -> bool {
    bpm > 0.0 && master > 0.0 && [0.5, 1.0, 2.0].iter().any(|f| ((bpm * f) / master - 1.0).abs() <= 0.06)
}

pub(crate) fn pl_tracks(p: &Value) -> Vec<String> {
    p["tracks"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// ora in formato ISO (UTC), come le salva la Plancia
pub(crate) fn iso_now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (s.div_euclid(86400), s.rem_euclid(86400));
    // giorni dal 1970 -> data (algoritmo di Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z", rem / 3600, (rem / 60) % 60, rem % 60)
}

pub(crate) fn new_pl_id() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("pl-{:x}", n ^ (std::process::id() as u128) << 64)
}

impl Lib {
    pub(crate) fn playlist(&self, id: &str) -> Option<&Value> {
        self.playlists.iter().find(|p| p["id"] == id)
    }

    pub(crate) fn row(&self, t: &Track, pl_index: i32) -> TrackRow {
        let deck: String = LETTERS.iter().zip(&self.decks).filter(|(_, id)| **id == t.id).map(|(l, _)| *l).collect();
        TrackRow {
            id: t.id.clone().into(),
            title: t.title.clone().into(),
            artist: t.artist.clone().into(),
            bpm: if t.bpm > 0.0 { format!("{:.1}", t.bpm).into() } else { "".into() },
            len: if t.seconds > 0.0 { format!("{}:{:02}", (t.seconds / 60.0) as u64, (t.seconds % 60.0) as u64).into() } else { "".into() },
            folder: t.folder.clone().into(),
            played: self.played.contains(&t.id),
            deck: deck.into(),
            near: bpm_near(t.bpm, self.master_bpm),
            pl_index,
            missing: t.offline,
            key: t.camelot.clone().into(),
            key_match: !self.master_key.is_empty() && library::key_match(&t.camelot, &self.master_key),
            key_weak: !t.camelot.is_empty() && t.key_conf < 0.25,
            lufs: t.lufs.map(|v| format!("{v:.1}")).unwrap_or_default().into(),
        }
    }

    pub(crate) fn rows(&self) -> Vec<TrackRow> {
        // playlist: nel suo ordine; i brani tolti dalla libreria restano visibili (da togliere)
        if let Some(p) = self.playlist(&self.view) {
            let by: HashMap<&str, &Track> = self.all.iter().map(|t| (t.id.as_str(), t)).collect();
            return pl_tracks(p)
                .iter()
                .enumerate()
                .filter_map(|(i, id)| {
                    let t = by.get(id.as_str()).map(|t| (*t).clone()).unwrap_or_else(|| Track { id: id.clone(), title: "(brano non più in libreria)".into(), offline: true, ..Default::default() });
                    library::matches(&t, &self.q).then(|| self.row(&t, i as i32))
                })
                .collect();
        }
        let mut list: Vec<&Track> = self
            .all
            .iter()
            .filter(|t| (self.folder.is_empty() || t.folder == self.folder) && library::matches(t, &self.q) && !(self.hide_played && self.played.contains(&t.id)))
            .collect();
        let key = |t: &Track| -> (f64, String) {
            match self.sort.as_str() {
                "bpm" => (t.bpm, String::new()),
                "seconds" => (t.seconds, String::new()),
                "key" => (library::camelot_rank(&t.camelot), String::new()),
                "lufs" => (t.lufs.unwrap_or(-99.0), String::new()),
                "artist" => (0.0, format!("{}\u{1}{}", t.artist.to_lowercase(), t.title.to_lowercase())),
                "title" => (0.0, t.title.to_lowercase()),
                _ => (0.0, format!("{}\u{1}{}", t.folder.to_lowercase(), t.title.to_lowercase())),
            }
        };
        list.sort_by(|a, b| {
            let (x, y) = (key(a), key(b));
            let o = x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal).then(x.1.cmp(&y.1));
            if self.up { o } else { o.reverse() }
        });
        list.into_iter().take(3000).map(|t| self.row(t, -1)).collect()
    }

    /// brani di una cartella (anche le sottocartelle), nell'ordine dei file (come la Plancia)
    pub(crate) fn folder_tracks(&self, f: &str) -> Vec<String> {
        let mut v: Vec<&Track> = self.all.iter().filter(|t| t.folder == f || t.folder.starts_with(&format!("{f}/"))).collect();
        v.sort_by_key(|t| t.path.to_lowercase());
        v.into_iter().map(|t| t.id.clone()).collect()
    }

    /// percorso vero di una cartella della libreria (relativa alla musica principale o gia' assoluta)
    pub(crate) fn folder_abs(&self, f: &str) -> String {
        if f.contains(':') || f.starts_with("\\\\") {
            return f.replace('/', "\\");
        }
        let main = self.roots.iter().find(|r| r["main"].as_bool() == Some(true)).and_then(|r| r["path"].as_str()).unwrap_or("");
        format!("{}\\{}", main.trim_end_matches('\\'), f.replace('/', "\\"))
    }

    pub(crate) fn send(&self, v: Value) {
        if let Some(tx) = &self.btx {
            let _ = tx.send(v.to_string());
        }
    }

    /// salva le playlist sul bridge (le rimanda a tutti, Plancia compresa) e le tiene subito qui
    pub(crate) fn save_playlists(&mut self, list: Vec<Value>) {
        self.playlists = list;
        self.send(json!({"type": "audio_playlists_set", "playlists": self.playlists}));
    }

    /// cambia la playlist `id` con `f`
    pub(crate) fn edit_playlist(&mut self, id: &str, f: impl FnOnce(&mut Value)) {
        let mut list = self.playlists.clone();
        if let Some(p) = list.iter_mut().find(|p| p["id"] == id) {
            f(p);
            p["updated"] = json!(iso_now());
            self.save_playlists(list);
        }
    }

    pub(crate) fn analyze_text(&self) -> (String, f32, bool) {
        let a = &self.analyze;
        let running = a["running"].as_bool().unwrap_or(false);
        let n = a["n"].as_u64().unwrap_or(0);
        let tot = a["tot"].as_u64().unwrap_or(0);
        let short = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_string();
        let folder = a["file"].as_str().map(String::from).unwrap_or_else(|| short(a["folder"].as_str().unwrap_or("")));
        if running {
            let txt = format!(
                "ANALISI {n}/{} · {}: {} nuovi, {} già fatti{}{}",
                if tot > 0 { tot.to_string() } else { "…".into() },
                folder,
                a["analyzed"].as_u64().unwrap_or(0),
                a["cached"].as_u64().unwrap_or(0),
                match a["failed"].as_u64().unwrap_or(0) { 0 => String::new(), f => format!(", {f} errori") },
                a["last"].as_str().filter(|l| !l.is_empty()).map(|l| format!(" · {l}")).unwrap_or_default()
            );
            (txt, if tot > 0 { n as f32 / tot as f32 } else { 0.0 }, true)
        } else if a["finished"].is_number() {
            let txt = format!(
                "Ultima analisi ({}): {} nuovi, {} già fatti, {} errori{}{}",
                folder,
                a["analyzed"].as_u64().unwrap_or(0),
                a["cached"].as_u64().unwrap_or(0),
                a["failed"].as_u64().unwrap_or(0),
                if a["stopped"].as_bool() == Some(true) { " · fermata" } else { "" },
                a["error"].as_str().map(|e| format!(" · {e}")).unwrap_or_default()
            );
            (txt, 1.0, false)
        } else {
            ("Analisi: BPM, griglia e forma d'onda dei brani nuovi. Scegli una cartella.".into(), 0.0, false)
        }
    }
}

/// ricostruisce la lista mostrata e le scritte della libreria
pub(crate) fn lib_refresh(ui: &AppWindow) {
    LIB.with(|l| {
        let mut l = l.borrow_mut();
        // playlist sparita (eliminata da un'altra pagina): si torna alla libreria
        if !l.view.is_empty() && l.playlist(&l.view.clone()).is_none() {
            l.view.clear();
        }
        if !l.target.is_empty() && l.playlist(&l.target.clone()).is_none() {
            l.target.clear();
        }
        // senza scelta, il + aggiunge alla prima playlist (quella che la tendina mostra)
        if l.target.is_empty() {
            l.target = l.playlists.first().and_then(|p| p["id"].as_str()).unwrap_or("").to_string();
        }
        let r = l.rows();
        let n = r.len();
        let pl = l.playlist(&l.view).cloned();
        let filtered = !l.q.is_empty() || !l.folder.is_empty() || l.hide_played;
        ui.set_tracks_info(match &pl {
            Some(p) => format!("{} brani", pl_tracks(p).len()).into(),
            None if l.all.is_empty() => "lettura della libreria...".into(),
            None if filtered => format!("{n} di {}", l.all.len()).into(),
            None => format!("{} tracce", l.all.len()).into(),
        });
        ui.set_played_count(l.all.iter().filter(|t| l.played.contains(&t.id)).count() as i32);
        ui.set_hide_played_on(l.hide_played);
        ui.set_sort_key(l.sort.clone().into());
        ui.set_sort_up(l.up);
        ui.set_in_playlist(pl.is_some());
        ui.set_source_name(match &pl {
            Some(p) => format!("la playlist \"{}\" ({} brani)", p["name"].as_str().unwrap_or("?"), pl_tracks(p).len()).into(),
            None => format!("tutta la libreria ({} brani)", l.all.len()).into(),
        });
        ui.set_pl_has_folder(pl.as_ref().is_some_and(|p| p["folder"].as_str().is_some_and(|f| !f.is_empty())));
        ui.set_folder_shown(l.folder.clone().into());
        // viste e destinazioni del +
        let mut views = vec![SharedString::from(ALL_TRACKS)];
        views.extend(l.playlists.iter().map(|p| SharedString::from(format!("{} ({})", p["name"].as_str().unwrap_or("?"), pl_tracks(p).len()))));
        let vi = l.playlists.iter().position(|p| p["id"] == l.view.as_str()).map(|i| i as i32 + 1).unwrap_or(0);
        // elenchi delle tendine: si rifanno solo se cambiano (rifarli chiude una tendina aperta)
        let changed = |k: usize, v: &[SharedString]| SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            let v: Vec<String> = v.iter().map(|x| x.to_string()).collect();
            if s[k] != v { s[k] = v; true } else { false }
        });
        if changed(0, &views) {
            ui.set_views(ModelRc::new(VecModel::from(views)));
        }
        if ui.get_view_index() != vi {
            ui.set_view_index(vi);
        }
        let mut targets: Vec<SharedString> = l.playlists.iter().map(|p| SharedString::from(p["name"].as_str().unwrap_or("?"))).collect();
        if targets.is_empty() {
            targets.push("(nessuna playlist)".into());
        }
        if changed(1, &targets) {
            ui.set_targets(ModelRc::new(VecModel::from(targets)));
        }
        ui.set_target_index(l.playlists.iter().position(|p| p["id"] == l.target.as_str()).map(|i| i as i32).unwrap_or(0));
        // analisi e cartelle musica
        let (t, f, run) = l.analyze_text();
        ui.set_an_text(t.into());
        ui.set_an_frac(f);
        ui.set_an_running(run);
        let roots: Vec<RootRow> = l
            .roots
            .iter()
            .map(|r| {
                let online = r["online"].as_bool().unwrap_or(false);
                RootRow {
                    name: r["name"].as_str().unwrap_or("?").into(),
                    path: r["path"].as_str().unwrap_or("").into(),
                    info: if online { format!("{} di {} analizzati · {}", r["analyzed"].as_u64().unwrap_or(0), r["files"].as_u64().unwrap_or(0), r["path"].as_str().unwrap_or("")).into() } else { format!("non collegata · {}", r["path"].as_str().unwrap_or("")).into() },
                    online,
                    main: r["main"].as_bool().unwrap_or(false),
                }
            })
            .collect();
        let rs: Vec<SharedString> = roots.iter().map(|r| format!("{}|{}|{}", r.name, r.info, r.online).into()).collect();
        if changed(2, &rs) {
            ui.set_roots(ModelRc::new(VecModel::from(roots)));
        }
        l.model.set_vec(r);
    });
}

thread_local! {
    /// ultimi elenchi mostrati nelle tendine (viste, destinazioni) e nelle cartelle musica
    pub(crate) static SHOWN: RefCell<[Vec<String>; 3]> = RefCell::new(Default::default());
}

pub(crate) fn set_folders(ui: &AppWindow) {
    LIB.with(|l| {
        let l = l.borrow();
        let mut folders: Vec<String> = l.all.iter().map(|t| t.folder.clone()).collect::<HashSet<_>>().into_iter().filter(|f| !f.is_empty()).collect();
        folders.sort_by_key(|f| f.to_lowercase());
        let mut fm = vec![SharedString::from(ALL_FOLDERS)];
        fm.extend(folders.into_iter().map(SharedString::from));
        ui.set_folders(ModelRc::new(VecModel::from(fm)));
    });
}
