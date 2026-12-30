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
    /// le playlist del bridge sono arrivate: prima non si salva niente, se no la lista vuota di qui
    /// cancellerebbe quelle vere
    pub(crate) pl_ready: bool,
    /// filtri a un tocco: vicino al BPM del master, tonalita' compatibile, solo dischi collegati
    pub(crate) near_only: bool,
    pub(crate) key_only: bool,
    pub(crate) online_only: bool,
    /// lo stesso brano in piu' cartelle = una riga sola
    pub(crate) dedup: bool,
    /// albero delle cartelle: (percorso, brani dentro, ha sottocartelle), in ordine, e quelle aperte
    pub(crate) tree: Vec<(String, usize, bool)>,
    pub(crate) open: HashSet<String>,
    /// brano scelto nella lista (tastiera)
    pub(crate) sel: String,
    pub(crate) next: Rc<VecModel<TrackRow>>,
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
            pl_ready: false,
            near_only: false,
            key_only: false,
            online_only: false,
            dedup: true,
            tree: Vec::new(),
            open: HashSet::new(),
            sel: String::new(),
            next: Rc::new(VecModel::default()),
        }
    }
}

pub(crate) const ALL_FOLDERS: &str = "Tutte le cartelle";
pub(crate) const ALL_TRACKS: &str = "Tutta la libreria";
/// la lista corta e' una playlist come le altre, con questo id: la vedono Plancia e autoplay
pub(crate) const PROSSIMI: &str = "pl-prossimi";
/// quanti brani aggiunge SUGGERISCI
const SUGGERITI: usize = 6;

/// BPM vicino al master: entro il 6 %, anche a meta' o al doppio
pub(crate) fn bpm_near(bpm: f64, master: f64) -> bool {
    bpm > 0.0 && master > 0.0 && [0.5, 1.0, 2.0].iter().any(|f| ((bpm * f) / master - 1.0).abs() <= 0.06)
}

/// scarto dal master in frazione (0.02 = +2 %), al tempo piu' vicino fra meta', uguale e doppio
pub(crate) fn bpm_delta(bpm: f64, master: f64) -> Option<f64> {
    if bpm <= 0.0 || master <= 0.0 {
        return None;
    }
    [0.5, 1.0, 2.0].iter().map(|f| bpm * f / master - 1.0).min_by(|a, b| a.abs().total_cmp(&b.abs()))
}

/// stesso brano in cartelle diverse: artista, titolo e durata uguali (senza artista non si rischia)
pub(crate) fn dup_key(t: &Track) -> Option<String> {
    (!t.artist.is_empty() && !t.title.is_empty() && t.seconds > 0.0).then(|| format!("{}\u{1}{}\u{1}{}", t.artist.to_lowercase(), t.title.to_lowercase(), t.seconds.round()))
}

/// la cartella `f` o una sua sottocartella
pub(crate) fn in_folder(folder: &str, f: &str) -> bool {
    folder == f || (folder.starts_with(f) && folder.as_bytes().get(f.len()) == Some(&b'/'))
}

/// cartelle dei brani con le superiori, in ordine d'albero: (percorso, brani dentro, ha sottocartelle)
pub(crate) fn folder_tree(all: &[Track]) -> Vec<(String, usize, bool)> {
    let mut n: HashMap<&str, usize> = HashMap::new();
    let mut kids: HashSet<&str> = HashSet::new();
    for t in all.iter().filter(|t| !t.folder.is_empty()) {
        let mut p = t.folder.as_str();
        loop {
            *n.entry(p).or_default() += 1;
            let Some((up, _)) = p.rsplit_once('/').filter(|(u, _)| !u.is_empty()) else { break };
            kids.insert(up);
            p = up;
        }
    }
    let mut v: Vec<(String, usize, bool)> = n.into_iter().map(|(p, c)| (p.to_string(), c, kids.contains(p))).collect();
    // la barra prima di ogni altro carattere: le sottocartelle subito sotto la loro cartella
    v.sort_by_cached_key(|x| x.0.to_lowercase().replace('/', "\u{1}"));
    v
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
    /// playlist senza la lista corta, nell'ordine del bridge
    pub(crate) fn altre(&self) -> impl Iterator<Item = &Value> {
        self.playlists.iter().filter(|p| p["id"] != PROSSIMI)
    }

    pub(crate) fn playlist(&self, id: &str) -> Option<&Value> {
        self.playlists.iter().find(|p| p["id"] == id)
    }

    pub(crate) fn next_ids(&self) -> Vec<String> {
        self.playlist(PROSSIMI).map(pl_tracks).unwrap_or_default()
    }

    /// cambia la lista corta; la crea la prima volta
    pub(crate) fn next_edit(&mut self, f: impl FnOnce(&mut Vec<String>)) {
        let mut list = self.playlists.clone();
        let i = list.iter().position(|p| p["id"] == PROSSIMI).unwrap_or_else(|| {
            list.push(json!({"id": PROSSIMI, "name": "Prossimi", "tracks": []}));
            list.len() - 1
        });
        let mut t = pl_tracks(&list[i]);
        f(&mut t);
        list[i]["tracks"] = json!(t);
        list[i]["updated"] = json!(iso_now());
        self.save_playlists(list);
    }

    /// chiavi dei brani suonati: vale per tutte le copie dello stesso brano
    fn played_keys(&self) -> HashSet<String> {
        self.all.iter().filter(|t| self.played.contains(&t.id)).filter_map(dup_key).collect()
    }

    /// brani da mettere dopo: BPM vicino, tonalita' compatibile, volume simile, mai suonati. Ognuno si
    /// sceglie rispetto a quello prima, a partire dall'ultimo dei Prossimi o dal deck master
    pub(crate) fn suggest(&self) -> Vec<String> {
        let next = self.next_ids();
        let find = |id: &str| self.all.iter().find(|t| t.id == id);
        let last = next.iter().rev().find_map(|id| find(id));
        let bpm = if self.master_bpm > 0.0 { self.master_bpm } else { last.map(|t| t.bpm).unwrap_or(0.0) };
        let from = last.or_else(|| self.decks.iter().find_map(|id| find(id)));
        let mut key = from.map(|t| t.camelot.clone()).filter(|k| !k.is_empty()).unwrap_or_else(|| self.master_key.clone());
        let mut lufs = from.and_then(|t| t.lufs);
        let mut used: HashSet<String> = self.played_keys();
        used.extend(next.iter().chain(&self.decks).filter_map(|id| find(id)).filter_map(dup_key));
        let mut pool: Vec<&Track> = self
            .all
            .iter()
            .filter(|t| !t.offline && !self.played.contains(&t.id) && !next.contains(&t.id) && !self.decks.contains(&t.id))
            .filter(|t| (self.folder.is_empty() || in_folder(&t.folder, &self.folder)) && bpm_near(t.bpm, bpm))
            .filter(|t| dup_key(t).is_none_or(|k| !used.contains(&k)))
            .collect();
        let mut out = Vec::new();
        while out.len() < SUGGERITI {
            let cost = |t: &Track| {
                let b = bpm_delta(t.bpm, bpm).unwrap_or(1.0).abs() * 50.0;
                let k = if key.is_empty() || t.camelot.is_empty() { 1.5 } else if library::key_match(&t.camelot, &key) { 0.0 } else { 4.0 };
                let l = match (t.lufs, lufs) { (Some(a), Some(b)) => (a - b).abs() * 0.3, _ => 0.6 };
                b + k + l
            };
            let Some(best) = pool.iter().copied().min_by(|a, b| cost(a).total_cmp(&cost(b)).then(a.id.cmp(&b.id))) else { break };
            if !best.camelot.is_empty() {
                key = best.camelot.clone();
            }
            lufs = best.lufs.or(lufs);
            let k = dup_key(best);
            pool.retain(|t| t.id != best.id && (k.is_none() || dup_key(t) != k));
            out.push(best.id.clone());
        }
        out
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
            copies: 1,
            delta: bpm_delta(t.bpm, self.master_bpm).map(|d| format!("{:+.1}%", d * 100.0)).unwrap_or_default().into(),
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
        let pk = self.played_keys();
        let suonato = |t: &Track| self.played.contains(&t.id) || (!pk.is_empty() && dup_key(t).is_some_and(|k| pk.contains(&k)));
        let mut list: Vec<&Track> = self
            .all
            .iter()
            .filter(|t| (self.folder.is_empty() || in_folder(&t.folder, &self.folder)) && library::matches(t, &self.q) && !(self.hide_played && suonato(t)))
            .filter(|t| !(self.online_only && t.offline))
            // senza un brano sul deck master i filtri di BPM e tonalita' non hanno con che confrontare
            .filter(|t| !(self.near_only && self.master_bpm > 0.0) || bpm_near(t.bpm, self.master_bpm))
            .filter(|t| !(self.key_only && !self.master_key.is_empty()) || library::key_match(&t.camelot, &self.master_key))
            .collect();
        let mut copies: HashMap<String, i32> = HashMap::new();
        if self.dedup {
            // delle copie resta quella su un deck, poi quella che si puo' caricare, poi la piu' analizzata
            let score = |t: &Track| self.decks.contains(&t.id) as u8 * 4 + !t.offline as u8 * 2 + !t.camelot.is_empty() as u8;
            let mut at: HashMap<String, usize> = HashMap::new();
            let mut one: Vec<&Track> = Vec::with_capacity(list.len());
            for t in list {
                let Some(k) = dup_key(t) else { one.push(t); continue };
                match at.get(&k) {
                    Some(&i) => {
                        *copies.entry(k).or_insert(1) += 1;
                        if score(t) > score(one[i]) {
                            one[i] = t;
                        }
                    }
                    None => {
                        at.insert(k, one.len());
                        one.push(t);
                    }
                }
            }
            list = one;
        }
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
        let mut list: Vec<((f64, String), &Track)> = list.into_iter().map(|t| (key(t), t)).collect();
        list.sort_by(|(x, _), (y, _)| {
            let o = x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal).then(x.1.cmp(&y.1));
            if self.up { o } else { o.reverse() }
        });
        list.into_iter()
            .map(|(_, t)| {
                let mut r = self.row(t, -1);
                r.played = suonato(t);
                if !copies.is_empty() {
                    r.copies = dup_key(t).and_then(|k| copies.get(&k).copied()).unwrap_or(1);
                }
                r
            })
            .collect()
    }

    /// brani di una cartella (anche le sottocartelle), nell'ordine dei file (come la Plancia)
    pub(crate) fn folder_tracks(&self, f: &str) -> Vec<String> {
        let mut v: Vec<&Track> = self.all.iter().filter(|t| in_folder(&t.folder, f)).collect();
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
        if !self.pl_ready {
            return;
        }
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
        // senza scelta, il + aggiunge ai Prossimi
        if l.target.is_empty() || l.playlist(&l.target.clone()).is_none() {
            l.target = PROSSIMI.into();
        }
        let r = l.rows();
        let n = r.len();
        let pl = l.playlist(&l.view).cloned();
        let filtered = !l.q.is_empty() || !l.folder.is_empty() || l.hide_played || l.online_only || l.near_only || l.key_only;
        let doppi: i32 = r.iter().map(|x| x.copies - 1).sum();
        ui.set_tracks_info(match &pl {
            Some(p) => format!("{} brani", pl_tracks(p).len()).into(),
            None if l.all.is_empty() => "lettura della libreria...".into(),
            None if filtered => format!("{n} di {}", l.all.len()).into(),
            None if doppi > 0 => format!("{n} · {doppi} doppioni").into(),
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
        // Prossimi per prima, anche se non e' ancora nata
        let mut targets = vec![SharedString::from("Prossimi")];
        targets.extend(l.altre().map(|p| SharedString::from(p["name"].as_str().unwrap_or("?"))));
        if changed(1, &targets) {
            ui.set_targets(ModelRc::new(VecModel::from(targets)));
        }
        ui.set_target_index(l.altre().position(|p| p["id"] == l.target.as_str()).map(|i| i as i32 + 1).unwrap_or(0));
        ui.set_folder_index(l.tree.iter().position(|x| x.0 == l.folder).map_or(0, |i| i as i32 + 1));
        // filtri
        ui.set_f_near(l.near_only);
        ui.set_f_key(l.key_only);
        ui.set_f_online(l.online_only);
        ui.set_f_dedup(l.dedup);
        ui.set_has_offline(l.all.iter().any(|t| t.offline));
        ui.set_master_ref(if l.master_bpm > 0.0 { format!("{:.1}{}", l.master_bpm, if l.master_key.is_empty() { String::new() } else { format!(" · {}", l.master_key) }).into() } else { "".into() });
        // lista corta
        let by: HashMap<&str, &Track> = l.all.iter().map(|t| (t.id.as_str(), t)).collect();
        let next: Vec<TrackRow> = l
            .next_ids()
            .iter()
            .enumerate()
            .map(|(i, id)| match by.get(id.as_str()) {
                Some(t) => l.row(t, i as i32),
                None => l.row(&Track { id: id.clone(), title: "(brano non più in libreria)".into(), offline: true, ..Default::default() }, i as i32),
            })
            .collect();
        l.next.set_vec(next);
        // colonna di sinistra della lista lunga: libreria, playlist, cartelle aperte
        let mut side = vec![SideRow { kind: 0, name: ALL_TRACKS.into(), count: l.all.len() as i32, sel: l.view.is_empty() && l.folder.is_empty(), ..Default::default() }];
        side.extend(l.playlists.iter().map(|p| {
            let id = p["id"].as_str().unwrap_or("");
            SideRow { kind: 1, name: p["name"].as_str().unwrap_or("?").into(), path: id.into(), count: pl_tracks(p).len() as i32, sel: l.view == id, ..Default::default() }
        }));
        side.extend(l.tree.iter().filter(|(p, ..)| p.match_indices('/').all(|(i, _)| l.open.contains(&p[..i]))).map(|(p, c, kids)| SideRow {
            kind: 2,
            name: p.rsplit('/').next().unwrap_or(p).into(),
            path: p.clone().into(),
            depth: p.matches('/').count() as i32,
            count: *c as i32,
            kids: *kids,
            open: l.open.contains(p),
            sel: l.view.is_empty() && l.folder == *p,
        }));
        let ss: Vec<SharedString> = side.iter().map(|r| format!("{r:?}").into()).collect();
        if changed(3, &ss) {
            ui.set_side(ModelRc::new(VecModel::from(side)));
        }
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
    pub(crate) static SHOWN: RefCell<[Vec<String>; 4]> = RefCell::new(Default::default());
}

pub(crate) fn set_folders(ui: &AppWindow) {
    LIB.with(|l| {
        let mut l = l.borrow_mut();
        l.tree = folder_tree(&l.all);
        let mut fm = vec![SharedString::from(ALL_FOLDERS)];
        fm.extend(l.tree.iter().map(|x| SharedString::from(&x.0)));
        ui.set_folders(ModelRc::new(VecModel::from(fm)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str, artist: &str, title: &str, folder: &str, bpm: f64, camelot: &str) -> Track {
        Track { id: id.into(), artist: artist.into(), title: title.into(), folder: folder.into(), bpm, seconds: 300.0, camelot: camelot.into(), lufs: Some(-9.0), ..Default::default() }
    }

    fn lib() -> Lib {
        Lib {
            all: vec![
                t("a", "Uno", "Alba", "Set/Techno", 124.0, "8A"),
                Track { offline: true, ..t("b", "uno", "ALBA", "D:/musica", 124.0, "") },
                t("c", "Due", "Notte", "Set/Techno/Buio", 126.0, "9A"),
                t("d", "Tre", "Lento", "Set2", 90.0, "8A"),
                t("e", "Quattro", "Lontano", "Set2", 125.0, "2B"),
                t("f", "", "Traccia 01", "Set2", 62.5, "8B"),
                t("g", "", "Traccia 01", "Set2", 0.0, ""),
            ],
            ..Default::default()
        }
    }

    fn ids(v: &[TrackRow]) -> Vec<String> {
        v.iter().map(|r| r.id.to_string()).collect()
    }

    #[test]
    fn doppioni_uniti() {
        let mut l = lib();
        l.sort = "title".into();
        let r = l.rows();
        // resta la copia che si puo' caricare; senza artista non si unisce niente
        assert_eq!(ids(&r), ["a", "d", "e", "c", "f", "g"]);
        assert_eq!(r[0].copies, 2);
        // suonata una copia, risulta suonata anche l'altra
        l.played.insert("b".into());
        assert!(l.rows()[0].played);
        l.hide_played = true;
        assert!(!ids(&l.rows()).contains(&"a".to_string()));
        l.hide_played = false;
        // sul deck c'e' la copia scollegata: si mostra quella
        l.decks[0] = "b".into();
        assert_eq!(l.rows()[0].id, "b");
        l.dedup = false;
        assert_eq!(l.rows().len(), 7);
    }

    #[test]
    fn filtri() {
        let mut l = lib();
        // senza master i filtri non nascondono niente
        l.near_only = true;
        l.key_only = true;
        assert_eq!(l.rows().len(), 6);
        l.master_bpm = 124.0;
        l.master_key = "8A".into();
        l.key_only = false;
        let mut v = ids(&l.rows());
        v.sort();
        assert_eq!(v, ["a", "c", "e", "f"]);
        l.key_only = true;
        let mut v = ids(&l.rows());
        v.sort();
        assert_eq!(v, ["a", "c", "f"]);
        // una cartella porta con se' le sottocartelle, non quelle col nome che comincia uguale
        l.near_only = false;
        l.key_only = false;
        l.folder = "Set".into();
        let mut v = ids(&l.rows());
        v.sort();
        assert_eq!(v, ["a", "c"]);
    }

    #[test]
    fn albero() {
        let v = folder_tree(&lib().all);
        let p: Vec<(&str, usize, bool)> = v.iter().map(|x| (x.0.as_str(), x.1, x.2)).collect();
        assert_eq!(p, [("D:", 1, true), ("D:/musica", 1, false), ("Set", 2, true), ("Set/Techno", 2, true), ("Set/Techno/Buio", 1, false), ("Set2", 4, false)]);
    }

    #[test]
    fn suggeriti() {
        let mut l = lib();
        assert!(l.suggest().is_empty());
        l.decks[0] = "a".into();
        l.master_bpm = 124.0;
        l.master_key = "8A".into();
        // mai quello sul deck (nemmeno la copia), mai quello fuori tempo; prima le tonalita' che si mixano
        assert_eq!(l.suggest(), ["f", "e", "c"]);
    }

    #[test]
    fn prossimi_non_cancella_le_playlist() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut l = lib();
        l.btx = Some(tx);
        // le playlist del bridge non sono ancora arrivate: resta tutto qui
        l.next_edit(|t| t.push("a".into()));
        assert!(rx.try_recv().is_err());
        l.playlists = vec![json!({"id": "pl-abc", "name": "Sera", "tracks": ["c"]})];
        l.pl_ready = true;
        l.next_edit(|t| t.push("a".into()));
        let m: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert_eq!(m["playlists"][0]["id"], "pl-abc");
        assert_eq!(m["playlists"][1]["id"], PROSSIMI);
        assert_eq!(l.next_ids(), ["a"]);
    }
}
