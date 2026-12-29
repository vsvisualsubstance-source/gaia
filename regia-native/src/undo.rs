//! Annulla / Ripeti della Regia Standalone (22/12/2026, undo/redo della Regia v15).
//!
//! Dopo ogni modifica (0,7 s dopo l'ultima, come la v15) si chiede il modello al motore e lo si
//! unisce a scaletta, timeline e file: e' una "fotografia" del set. Come nella v15 restano fuori i
//! controlli dal vivo (fader, tinta, velocita', crossfader, master) e le cose della macchina
//! (uscite, risoluzione, audio, layout); della scaletta restano fuori standby e selezione.
//!
//! Annulla/Ripeti mandano solo le differenze: `ch.set` solo per i canali cambiati e solo coi
//! campi cambiati (un video che non c'entra non riparte), scene e transizione se cambiate,
//! scaletta e timeline senza fermare il play e senza perdere lo standby.
//! Lo spettacolo non si annulla: dopo GO, scene, play/stop della timeline o un cue che cambia da
//! solo, la fotografia successiva e' il nuovo punto di partenza (nessun passo). Con la timeline in
//! play non si fotografa (si fa allo stop).

use crate::{AppWindow, engine, set};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// modifiche fatte (lo conta mark): la fotografia si fa quando smette di cambiare
static EDITS: AtomicU64 = AtomicU64::new(0);
const MAX: usize = 60;
const QUIET: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, PartialEq)]
enum Then {
    Undo,
    Redo,
}

#[derive(Default)]
struct U {
    st: Vec<Value>,
    re: Vec<Value>,
    /// il set adesso (l'ultima fotografia)
    last: Option<Value>,
    seen: u64,
    /// modifiche non ancora fotografate, dall'istante dell'ultima
    pending: Option<Instant>,
    /// model.get in viaggio (da quando)
    asked: Option<Instant>,
    /// la prossima fotografia sostituisce `last` senza fare un passo (dopo un set aperto, annulla, ripeti)
    rebase: bool,
    /// annulla/ripeti chiesto mentre c'erano modifiche da fotografare: si fa dopo
    then: Option<Then>,
}

thread_local! {
    static U: RefCell<U> = RefCell::new(U::default());
}

/// il set e' cambiato (al posto di `set::DIRTY.store(true)`)
pub fn mark() {
    set::DIRTY.store(true, Ordering::Relaxed);
    EDITS.fetch_add(1, Ordering::Relaxed);
}

/// comando dello spettacolo (GO, scena, play della timeline...) o cue cambiato dal motore: la
/// prossima fotografia e' il nuovo punto di partenza, senza passo (Annulla non disfa lo spettacolo)
pub fn rebase_mark() {
    EDITS.fetch_add(1, Ordering::Relaxed);
    U.with(|u| u.borrow_mut().rebase = true);
}

/// set nuovo o aperto: storia da capo, la prossima fotografia e' il punto di partenza
pub fn reset() {
    U.with(|u| {
        let mut u = u.borrow_mut();
        u.st.clear();
        u.re.clear();
        u.last = None;
        u.rebase = true;
        u.then = None;
        u.pending = Some(Instant::now());
    });
}

/// ogni 200 ms (main.rs): fotografia quando le modifiche si fermano
pub fn tick(ui: &AppWindow) {
    let e = EDITS.load(Ordering::Relaxed);
    let now = Instant::now();
    let ask = U.with(|u| {
        let mut u = u.borrow_mut();
        if e != u.seen {
            u.seen = e;
            u.pending = Some(now);
        }
        // risposta persa (motore scollegato): si richiede
        if u.asked.is_some_and(|t| now - t > Duration::from_secs(3)) {
            u.asked = None;
            u.pending.get_or_insert(now);
        }
        let ready = u.pending.is_some_and(|t| now - t >= QUIET) && u.asked.is_none();
        // con annulla/ripeti in attesa si fotografa anche in play: se no il tasto non farebbe nulla
        if ready && (u.then.is_some() || !busy()) {
            u.pending = None;
            u.asked = Some(now);
            true
        } else {
            false
        }
    });
    if ask && ui.get_connected() {
        engine::send_quiet(json!({ "cmd": "model.get" }));
    }
    refresh(ui);
}

/// timeline in play: cambia i canali di continuo, la fotografia aspetta lo stop
fn busy() -> bool {
    crate::tl::is_playing()
}

/// c'e' una fotografia chiesta? (set::on_model: le risposte di Salva e Crea player vanno prima)
pub fn wants_model() -> bool {
    U.with(|u| u.borrow().asked.is_some())
}

/// il set come lo si confronta: senza controlli dal vivo e cose della macchina
fn snap(full: Value) -> Value {
    let mut o = json!({});
    for k in ["ch", "scenes", "trans", "transBlend", "show", "tl", "abin"] {
        o[k] = full[k].clone();
    }
    if let Some(chs) = o["ch"].as_array_mut() {
        for c in chs {
            if let Some(c) = c.as_object_mut() {
                for k in ["fader", "hue", "speed"] {
                    c.remove(k);
                }
            }
        }
    }
    // griglia VJ accesa: i canali li cambiano i lanci e gli autopiloti, Annulla non rimette in onda una clip di prima
    o["vj"] = crate::vj::per_undo(&full["vj"]);
    if o["vj"]["on"].as_bool() == Some(true) {
        o["ch"] = Value::Null;
    }
    if let Some(s) = o["show"].as_object_mut() {
        s.remove("sb");
        s.remove("sel");
    }
    o
}

/// modello del motore arrivato per la fotografia
pub fn on_model(ui: &AppWindow, m: &Value) {
    let s = snap(set::snapshot(m));
    let then = U.with(|u| {
        let mut u = u.borrow_mut();
        u.asked = None;
        if u.rebase || u.last.is_none() {
            u.rebase = false;
            // quel che lo spettacolo ha cambiato vale anche nei passi indietro e avanti
            if let Some(old) = u.last.take() {
                let U { st, re, .. } = &mut *u;
                for e in st.iter_mut().chain(re.iter_mut()) {
                    carry(e, &old, &s);
                }
            }
            u.last = Some(s);
        } else if u.last.as_ref() != Some(&s) {
            let l = u.last.replace(s).unwrap();
            u.st.push(l);
            if u.st.len() > MAX {
                u.st.remove(0);
            }
            u.re.clear();
        }
        // altre modifiche arrivate intanto: annulla/ripeti aspetta la loro fotografia
        if u.pending.is_some() { None } else { u.then.take() }
    });
    match then {
        Some(Then::Undo) => undo(ui),
        Some(Then::Redo) => redo(ui),
        None => {}
    }
    refresh(ui);
}

/// porta in `e` le differenze fra `old` e `new` (campo per campo; liste solo se di pari lunghezza)
fn carry(e: &mut Value, old: &Value, new: &Value) {
    if old == new {
        return;
    }
    match (old, new) {
        (Value::Object(o), Value::Object(n)) if e.is_object() => {
            for k in o.keys().chain(n.keys()) {
                let (a, b) = (o.get(k).unwrap_or(&Value::Null), n.get(k).unwrap_or(&Value::Null));
                if a != b {
                    let slot = e.as_object_mut().unwrap().entry(k.clone()).or_insert(Value::Null);
                    carry(slot, a, b);
                }
            }
        }
        (Value::Array(o), Value::Array(n)) => {
            if o.len() == n.len() && e.as_array().is_some_and(|a| a.len() == n.len()) {
                for (i, (a, b)) in o.iter().zip(n).enumerate() {
                    carry(&mut e[i], a, b);
                }
            }
        }
        _ => *e = new.clone(),
    }
}

pub fn undo(ui: &AppWindow) {
    step(ui, Then::Undo);
}

pub fn redo(ui: &AppWindow) {
    step(ui, Then::Redo);
}

fn step(ui: &AppWindow, dir: Then) {
    if crate::player::locked() || !ui.get_standalone() {
        return;
    }
    if !ui.get_connected() {
        crate::common::err(ui, "Motore video non collegato: niente da annullare".into());
        return;
    }
    // modifiche ancora da fotografare: prima la fotografia, poi il passo
    let wait = U.with(|u| {
        let mut u = u.borrow_mut();
        if EDITS.load(Ordering::Relaxed) != u.seen || u.pending.is_some() || u.asked.is_some() || u.last.is_none() {
            u.then = Some(dir);
            u.pending.get_or_insert(Instant::now() - QUIET);
            true
        } else {
            false
        }
    });
    if wait {
        return;
    }
    let pair = U.with(|u| {
        let mut u = u.borrow_mut();
        let to = match dir {
            Then::Undo => u.st.pop(),
            Then::Redo => u.re.pop(),
        }?;
        let cur = u.last.replace(to.clone()).unwrap_or(Value::Null);
        match dir {
            Then::Undo => u.re.push(cur.clone()),
            Then::Redo => u.st.push(cur.clone()),
        }
        // quel che si manda adesso torna come modifica: la sua fotografia diventa il punto attuale
        u.rebase = true;
        Some((cur, to))
    });
    let Some((cur, to)) = pair else {
        crate::common::info(ui, if dir == Then::Undo { "Niente da annullare" } else { "Niente da ripetere" }.into());
        return;
    };
    restore(&cur, &to);
    crate::common::info(ui, if dir == Then::Undo { "Annullato · Ctrl+Maiusc+Z per ripetere" } else { "Ripetuto" }.into());
    refresh(ui);
}

/// campi di un canale della v8 che vanno al motore con ch.set (nome nel set, nome nel comando)
const CH_KEYS: [(&str, &str); 34] = [
    ("ab", "bus"), ("fit", "fit"), ("blend", "blend"), ("loop", "loop"), ("fx", "fx"), ("aud", "aud"),
    ("txt", "txt"), ("tes", "tes"), ("spx", "spx"), ("cde", "cde"), ("crs", "crs"), ("lava", "lava"), ("cellule", "cellule"), ("testi", "testi"), ("veli", "veli"), ("corde2", "corde2"), ("creste2", "creste2"), ("rilievo", "rilievo"), ("linee", "linee"), ("rette", "rette"), ("fluido", "fluido"), ("plexus", "plexus"), ("wireframe", "wireframe"), ("cristalli", "cristalli"), ("micelio", "micelio"), ("tavole", "tavole"), ("blob", "blob"), ("spectra2", "spectra2"), ("griglie", "griglie"), ("processi", "processi"), ("dati", "dati"), ("vol", "vol"), ("amute", "amute"), ("up", "up"),
];

/// comandi per un canale: solo quel che cambia da `cur` a `to` (None = niente da mandare)
pub(crate) fn ch_diff(i: usize, cur: &Value, to: &Value) -> Option<Value> {
    let mut m = json!({ "cmd": "ch.set", "ch": i });
    let mut any = false;
    let src = set::engine_src(to);
    if cur.is_null() || set::engine_src(cur) != src {
        m["src"] = json!(src);
        any = true;
    }
    for (k, c) in CH_KEYS {
        if to[k] != cur[k] && !to[k].is_null() {
            m[c] = to[k].clone();
            any = true;
        }
    }
    if to["crop"] != cur["crop"] {
        m["crop"] = if to["crop"].is_object() { to["crop"].clone() } else { json!("reset") };
        any = true;
    }
    any.then_some(m)
}

fn restore(cur: &Value, to: &Value) {
    let empty = vec![];
    let tc = to["ch"].as_array().unwrap_or(&empty);
    let cc = cur["ch"].as_array().unwrap_or(&empty);
    if !tc.is_empty() {
        let n = tc.len().min(16);
        if n != cc.len() && !cc.is_empty() {
            engine::send(json!({ "cmd": "ch.count", "n": n }));
        }
        for (i, c) in tc.iter().take(n).enumerate() {
            // la griglia era accesa: del canale di adesso non si sa niente, non si tocca
            if cur["ch"].is_null() {
                break;
            }
            if let Some(m) = ch_diff(i, cc.get(i).unwrap_or(&Value::Null), c) {
                engine::send(m);
            }
        }
        if to["ch"] != cur["ch"] {
            crate::bins::from_set(&to["ch"]);
        }
    }
    for k in 0..8 {
        let (a, b) = (&cur["scenes"][k], &to["scenes"][k]);
        if a != b {
            engine::send(json!({ "cmd": "scene.set", "k": k, "scene": if b.is_object() { b.clone() } else { Value::Null } }));
        }
    }
    if (cur["trans"] != to["trans"] || cur["transBlend"] != to["transBlend"]) && to["trans"].is_string() {
        engine::send(json!({ "cmd": "regia.model", "trans": to["trans"], "transBlend": to["transBlend"].as_str().unwrap_or("difference") }));
    }
    if cur["show"] != to["show"] {
        crate::show::restore(&to["show"]);
    }
    if cur["vj"] != to["vj"] {
        crate::vj::restore(&to["vj"]);
    }
    if cur["tl"] != to["tl"] || (tc.len() != cc.len() && !tc.is_empty()) {
        crate::tl::restore(&to["tl"], if tc.is_empty() { crate::mixer_ui::with(|m| m.chans.len()) } else { tc.len() }.clamp(1, 16));
    }
    if cur["abin"] != to["abin"] {
        crate::abin::from_set(&to["abin"]);
    }
    mark();
}

fn refresh(ui: &AppWindow) {
    let (a, b) = U.with(|u| {
        let u = u.borrow();
        (!u.st.is_empty() || u.pending.is_some() && u.last.is_some(), !u.re.is_empty())
    });
    ui.set_can_undo(a);
    ui.set_can_redo(b);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_toglie_i_controlli_dal_vivo() {
        let s = snap(json!({ "ch": [{ "src": "plasma", "fader": 0.5, "hue": 20, "speed": 2, "fit": "cover" }], "xf": 0.3, "master": 1,
                             "outputs": [1], "show": { "cues": [], "sb": 2, "sel": 1, "view": "list" }, "tl": { "tracks": [] } }));
        assert_eq!(s["ch"][0], json!({ "src": "plasma", "fit": "cover" }));
        assert!(s["xf"].is_null() && s["master"].is_null() && s["outputs"].is_null());
        assert_eq!(s["show"], json!({ "cues": [], "view": "list" }));
    }

    #[test]
    fn carry_porta_lo_spettacolo_nella_storia() {
        // GO: il canale 1 passa a gradient; nella storia c'era un passo sulla scaletta
        let old = json!({ "ch": [{ "src": "plasma", "fit": "cover" }, { "src": "tunnel" }], "show": { "cues": [1, 2, 3] } });
        let new = json!({ "ch": [{ "src": "gradient", "fit": "cover" }, { "src": "tunnel" }], "show": { "cues": [1, 2, 3] } });
        let mut past = json!({ "ch": [{ "src": "plasma", "fit": "contain" }, { "src": "tunnel" }], "show": { "cues": [1, 2] } });
        carry(&mut past, &old, &new);
        assert_eq!(past, json!({ "ch": [{ "src": "gradient", "fit": "contain" }, { "src": "tunnel" }], "show": { "cues": [1, 2] } }));
        // liste di lunghezza diversa nel passato: non si toccano
        let old = json!({ "show": { "cues": [1, 2, 3] } });
        let new = json!({ "show": { "cues": [1, 9, 3] } });
        let mut past = json!({ "show": { "cues": [1, 2] } });
        carry(&mut past, &old, &new);
        assert_eq!(past["show"]["cues"], json!([1, 2]));
    }

    #[test]
    fn ch_diff_manda_solo_il_cambiato() {
        let a = json!({ "src": "video", "file": "C:/v/a.mp4", "fit": "cover", "fx": { "zoom": 1 }, "ab": "A" });
        let mut b = a.clone();
        b["fit"] = json!("contain");
        let m = ch_diff(2, &a, &b).unwrap();
        assert_eq!(m, json!({ "cmd": "ch.set", "ch": 2, "fit": "contain" }));
        assert!(ch_diff(0, &a, &a).is_none());
        b["file"] = json!("C:/v/b.mp4");
        assert_eq!(ch_diff(0, &a, &b).unwrap()["src"], json!("m:C:/v/b.mp4"));
        b["ab"] = json!("B");
        assert_eq!(ch_diff(0, &a, &b).unwrap()["bus"], json!("B"));
        // ritaglio tolto: si azzera
        let mut c = a.clone();
        c["crop"] = json!({ "l": 0.1 });
        assert_eq!(ch_diff(0, &c, &a).unwrap()["crop"], json!("reset"));
    }
}
