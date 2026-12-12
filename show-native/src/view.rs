//! Dai dati alle righe e ai testi dell'interfaccia (Slint). Funzioni pure: niente stato e niente
//! collegamenti, cosi' cambiare l'interfaccia vuol dire toccare questo file e ui/show.slint.

use crate::engines;
use crate::{BlockRow, CueRow, LaneRow, PkgRow, SceneRow, Tick};
use gaia_link::timeline::{self, Scene, Show};
use serde_json::Value;
use slint::{Model, VecModel};
use std::collections::HashMap;

/// righello: un segno ogni 5/10/15/30/60/120/300 s, al massimo 12
pub fn ticks(d: f64) -> Vec<Tick> {
    let step = [5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0].into_iter().find(|s| d / s <= 12.0).unwrap_or(600.0);
    let mut out = Vec::new();
    let mut t = 0.0;
    while t < d {
        out.push(Tick { x: (t / d) as f32, label: format!("{}:{:02}", (t / 60.0) as u64, (t % 60.0) as u64).into() });
        t += step;
    }
    out
}

/// il modello prende le righe nuove cambiando solo quelle diverse
pub fn sync<T: Clone + PartialEq + 'static>(m: &VecModel<T>, rows: Vec<T>) {
    while m.row_count() > rows.len() {
        m.remove(m.row_count() - 1);
    }
    for (i, r) in rows.into_iter().enumerate() {
        if i < m.row_count() {
            if m.row_data(i).as_ref() != Some(&r) {
                m.set_row_data(i, r);
            }
        } else {
            m.push(r);
        }
    }
}

/// avviso in basso: collegamento al bridge, orologio con la timeline di un altro progetto, poi l'avviso dell'app
pub fn note(bridge_ok: bool, follows: bool, clock_name: &str, note: &str) -> String {
    if !bridge_ok {
        "Plancia (bridge) non raggiungibile: niente tracce".to_string()
    } else if !follows {
        format!("DMX Master ha la timeline di un altro progetto ({clock_name}): mandala dalla Plancia con ⇪ TD")
    } else {
        note.to_string()
    }
}

/// una riga per traccia: stato LIVE/TIMELINE, interruttore, cosa e' in onda
pub fn lane_rows(show: &Show, now: &[Option<usize>], td: impl Fn(&str) -> Option<bool>) -> Vec<LaneRow> {
    show.lanes
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let (state, running, can, ask) = timeline::lane_state(l, &td);
            let cur = now[i].and_then(|k| l.blocks.get(k)).map(|b| b.label.clone()).unwrap_or_else(|| if l.blocks.is_empty() { "nessuna cue".into() } else { "—".into() });
            LaneRow { name: l.name.into(), state: state.into(), running, can_toggle: can, ask: ask.into(), now: cur.into(), empty: l.blocks.is_empty() }
        })
        .collect()
}

/// i blocchi di tutte le tracce, in frazioni della durata, con la miniatura se c'e'
pub fn block_rows(show: &Show, now: &[Option<usize>], thumbs: &HashMap<String, slint::Image>) -> Vec<BlockRow> {
    let d = show.duration.max(0.001);
    show.lanes
        .iter()
        .enumerate()
        .flat_map(|(i, l)| {
            let on = now[i];
            l.blocks.iter().enumerate().map(move |(k, b)| {
                let img = thumbs.get(&b.thumb).cloned();
                BlockRow {
                    lane: i as i32,
                    x: (b.t0 / d) as f32,
                    w: ((b.t1 - b.t0) / d) as f32,
                    label: b.label.clone().into(),
                    on: on == Some(k),
                    has_img: img.is_some(),
                    img: img.unwrap_or_default(),
                }
            })
        })
        .collect()
}

/// scaletta delle scene: attiva (da DMX Master) e prossima
pub fn scene_rows(list: &[Scene], active: Option<i64>, next: Option<usize>) -> Vec<SceneRow> {
    list.iter().enumerate().map(|(k, s)| SceneRow { index: s.index as i32, label: s.label.clone().into(), active: Some(s.index) == active, next: Some(k) == next }).collect()
}

pub fn scene_text(all: &[Scene], list: &[Scene], active: Option<i64>, next: Option<usize>) -> String {
    if all.is_empty() {
        return "Nessuna scena da DMX Master (non collegata o nessuna scena catturata)".to_string();
    }
    if list.is_empty() {
        return "Scaletta vuota: sceglila nella Plancia (Scene GO, ☰ Scaletta)".to_string();
    }
    let label = active.and_then(|i| all.iter().find(|s| s.index == i)).map(|s| s.label.clone());
    format!(
        "Attiva: {} · Prossima: {}",
        label.unwrap_or_else(|| "—".into()),
        next.and_then(|k| list.get(k)).map(|s| s.label.clone()).unwrap_or_else(|| "—".into())
    )
}

/// cue delle luci: quella in onda (cur, da 1) e la prossima (in loop dopo l'ultima la prima)
pub fn cue_rows(show: &Show, cur: i64, looping: bool) -> Vec<CueRow> {
    let n = show.cues.len() as i64;
    show.cues
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let k = i as i64 + 1;
            CueRow {
                n: k as i32,
                time: timeline::mmss(c.t).into(),
                name: c.name.clone().into(),
                scene: if c.scene == c.name { String::new() } else { c.scene.clone() }.into(),
                current: k == cur,
                next: k == cur + 1 || (looping && cur == n && k == 1 && n > 1),
            }
        })
        .collect()
}

/// (riga della cue in onda, riga della prossima)
pub fn cue_texts(show: &Show, cur: i64) -> (String, String) {
    let n = show.cues.len() as i64;
    let name = |k: i64| show.cues.get((k - 1).max(0) as usize).filter(|_| k >= 1).map(|c| c.name.clone());
    let now = match name(cur) {
        Some(s) => format!("Cue {cur}/{n} · {s}"),
        None if n > 0 => format!("{n} cue · nessuna in onda"),
        None => "Nessuna cue luci nel progetto".into(),
    };
    (now, name(cur + 1).map(|s| format!("Dopo: {} · {s}", cur + 1)).unwrap_or_default())
}

/// riga dell'elenco degli show esportati
pub fn show_row(s: &Value) -> PkgRow {
    let when = s["exported"].as_str().unwrap_or("").replace('T', " ");
    let mut info = vec![when.chars().take(16).collect::<String>()];
    if let Some(len) = s["length"].as_f64() {
        info.push(timeline::mmss(len));
    }
    info.push(format!("{} cue luci", s["cues"].as_u64().unwrap_or(0)));
    info.push(format!("{} file{}", s["media"].as_u64().unwrap_or(0), if s["withMedia"] == true { " (copiati)" } else { "" }));
    if let Some(h) = s["host"].as_str().filter(|h| !h.is_empty()) {
        info.push(format!("da {h}"));
    }
    PkgRow { file: s["file"].as_str().unwrap_or("").into(), name: s["name"].as_str().unwrap_or("?").into(), info: info.join(" · ").into() }
}

/// esito del caricamento di uno show, in una riga
pub fn load_msg(r: Option<&Value>) -> String {
    let Some(v) = r else { return "Plancia (bridge) non raggiungibile: show non caricato".into() };
    if v["ok"] != true {
        return format!("Show non caricato: {}", v["error"].as_str().unwrap_or("errore"));
    }
    let m = &v["media"];
    let n = |k: &str| m[k].as_array().map(|a| a.len()).unwrap_or(0);
    let mut s = format!("Show \"{}\" caricato · timeline luci: {}", v["name"].as_str().unwrap_or("?"), v["td"].as_str().unwrap_or("?"));
    if n("moved") > 0 {
        s += &format!(" · {} file dalla copia accanto al pacchetto", n("moved"));
    }
    if n("playlists") > 0 {
        s += &format!(" · {} playlist aggiunte", n("playlists"));
    }
    if n("missing") > 0 {
        let names: Vec<String> = m["missing"].as_array().unwrap().iter().take(3).map(|x| x["name"].as_str().or(x["ref"].as_str()).unwrap_or("?").to_string()).collect();
        s += &format!(" · MANCANO {} file: {}", n("missing"), names.join(", "));
    }
    s
}

/// riga di stato dei motori dell'app Show
pub fn engines_text(st: &engines::Status) -> String {
    if !st.has_run {
        return "Motori dell'app Show: in attesa di uno show caricato (senza show le tracce le esegue il bridge)".to_string();
    }
    if !st.on {
        return "Tracce eseguite dal bridge della Plancia".to_string();
    }
    let (v, pd, lz, hd, au) = (&st.video, &st.pd, &st.laser, &st.heads, &st.audio);
    let deck = |x: Option<i64>| x.map(|p| p.to_string()).unwrap_or_else(|| "-".into());
    let mut s = format!(
        "Eseguite qui · VIDEO MOTORE: motore {} · {} clip{} · PATCHDECK: A {} B {}",
        if v.connected { "collegato" } else { "NON collegato" },
        v.clips,
        if v.active { "" } else { " (LIVE)" },
        deck(pd.deck_a),
        deck(pd.deck_b),
    );
    if !pd.label.is_empty() {
        s += &format!(" · {}", pd.label);
    }
    if !pd.blocked.is_empty() {
        s += &format!(" · patch in errore {:?}", pd.blocked);
    }
    s += &if !lz.gateway { " · LASER: gateway non visto".to_string() } else if lz.label.is_empty() { " · LASER".to_string() } else { format!(" · LASER: {}", lz.label) };
    s += &if hd.td_engine {
        " · TESTE: motore DMX Master".to_string()
    } else if hd.target.is_empty() {
        " · TESTE: DMX Master non trovata".to_string()
    } else if hd.scene.is_empty() {
        " · TESTE".to_string()
    } else {
        format!(" · TESTE: {}", hd.scene)
    };
    s += &if !au.connected { " · AUDIO: motore NON collegato".to_string() } else if au.label.is_empty() { " · AUDIO".to_string() } else { format!(" · AUDIO: {}", au.label) };
    if let Some(r) = &st.regia {
        s += &format!(
            " · REGIA: {}{}",
            if !r.connected { "motore NON collegato".to_string() } else { format!("montaggio caricato ({} comandi)", r.sent) },
            match (st.regia_on, r.follow) {
                (true, Some(false)) => " · TIMELINE, ma nel motore è al banco (STOP o GO della Regia)",
                (true, _) => " · segue lo show",
                (false, _) => " · LIVE (banco della Regia)",
            }
        );
    }
    s += if st.lease_ok { " · bridge in pausa su queste tracce" } else { " · bridge non raggiungibile (vanno da sole)" };
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn righello_al_massimo_12_segni() {
        assert_eq!(ticks(60.0).len(), 12);
        assert_eq!(ticks(600.0).iter().map(|t| t.label.to_string()).take(3).collect::<Vec<_>>(), ["0:00", "1:00", "2:00"]);
    }

    #[test]
    fn stato_dei_motori() {
        let mut st = engines::Status::default();
        assert!(engines_text(&st).contains("in attesa"));
        st.has_run = true;
        assert!(engines_text(&st).contains("dal bridge"));
        st.on = true;
        st.lease_ok = true;
        let s = engines_text(&st);
        assert!(s.starts_with("Eseguite qui · VIDEO MOTORE: motore NON collegato"));
        assert!(s.ends_with("bridge in pausa su queste tracce"));
        assert!(!s.contains("REGIA"));
        // montaggio della Regia nello show: TIMELINE ma il motore e' tornato al banco
        st.regia = Some(engines::engine_video::Status { connected: true, sent: 14, follow: Some(false), ..Default::default() });
        st.regia_on = true;
        let s = engines_text(&st);
        assert!(s.contains("REGIA: montaggio caricato (14 comandi) · TIMELINE, ma nel motore è al banco"));
        st.regia_on = false;
        assert!(engines_text(&st).contains("REGIA: montaggio caricato (14 comandi) · LIVE"));
    }

    #[test]
    fn esito_del_caricamento() {
        assert!(load_msg(None).contains("non raggiungibile"));
        let v = serde_json::json!({ "ok": true, "name": "S", "td": "mandata", "media": { "missing": [{ "name": "a.mp4" }] } });
        assert_eq!(load_msg(Some(&v)), "Show \"S\" caricato · timeline luci: mandata · MANCANO 1 file: a.mp4");
    }
}

/// testo per un parametro dell'indirizzo (indirizzi e nomi di file)
pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// avanzamento dell'importazione di uno show (GET /api/show/import), in una riga
pub fn import_msg(st: &Value) -> String {
    let file = st["file"].as_str().unwrap_or("?").trim_end_matches(".gaiashow.json");
    let mb = |k: &str| st[k].as_f64().unwrap_or(0.0) / 1_048_576.0;
    if let Some(e) = st["error"].as_str() {
        return format!("Importazione di \"{file}\" non riuscita: {e}");
    }
    if st["running"] == true {
        return format!("Importo \"{file}\": {}/{} file · {:.0}/{:.0} MB", st["done"].as_u64().unwrap_or(0), st["total"].as_u64().unwrap_or(0), mb("bytes"), mb("totalBytes"));
    }
    format!("Show \"{file}\" importato ({:.0} MB): CARICA per aprirlo", mb("totalBytes"))
}
