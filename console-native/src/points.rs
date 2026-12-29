//! Sezioni del brano, Ingresso e Uscita (29/12/2026, docs/mappa-brani.md): l'archivio e' del bridge
//! della Plancia (/api/brani/mappa, /api/brani/mix), lo stesso della pagina /brani/ e di Gaia. Si
//! disegnano sulle forme d'onda e si mettono coi tasti INGRESSO e USCITA del deck. Senza bridge la
//! console funziona come prima, senza sezioni e punti.

use crate::*;
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// da dove viene un punto: 0 calcolato, 1 imparato dal vivo, 2 messo a mano
pub(crate) const COL_PUNTO: [[u8; 3]; 3] = [[152, 160, 173], [111, 208, 255], [255, 178, 62]];
pub(crate) const NOMI: [&str; 2] = ["Ingresso", "Uscita"];
const CHIAVI: [&str; 2] = ["in", "out"];

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Punti {
    /// (inizio, durata, colore)
    pub(crate) sezioni: Vec<(f64, f64, [u8; 3])>,
    /// Ingresso e Uscita: (secondi, da dove viene)
    pub(crate) pt: Option<[(f64, usize); 2]>,
}

fn colore(tipo: &str) -> [u8; 3] {
    match tipo {
        "intro" => [127, 166, 201],
        "pieno" => [79, 184, 160],
        "break" => [168, 139, 224],
        "salita" => [232, 192, 74],
        "drop" => [255, 123, 84],
        _ => [138, 148, 163],
    }
}

/// risposta del bridge -> punti da disegnare (None = brano senza mappa)
pub(crate) fn leggi(v: &Value) -> Option<Punti> {
    if v["ok"] != true {
        return None;
    }
    let sezioni = v["sezioni"].as_array().map(|a| a.iter().filter_map(|s| Some((s["t"].as_f64()?, s["d"].as_f64()?, colore(s["tipo"].as_str()?)))).collect()).unwrap_or_default();
    let m = &v["mix"];
    let p = |k: &str| m[k].as_f64().map(|t| (t, match m["da"][k].as_str() { Some("mano") => 2, Some("live") => 1, _ => 0 }));
    let pt = p("in").zip(p("out")).map(|(a, b)| [a, b]);
    Some(Punti { sezioni, pt })
}

thread_local! {
    /// punti dei brani sui deck, per id (thread dell'interfaccia)
    static PUNTI: RefCell<HashMap<String, Rc<Punti>>> = RefCell::new(HashMap::new());
}

pub(crate) fn di(id: &str) -> Option<Rc<Punti>> {
    PUNTI.with(|p| p.borrow().get(id).cloned())
}

/// stato dei due tasti: -1 = nessun punto, se no da dove viene
pub(crate) fn tasti(id: &str) -> [i32; 2] {
    di(id).and_then(|p| p.pt).map(|p| [p[0].1 as i32, p[1].1 as i32]).unwrap_or([-1, -1])
}

fn arrivati(ui: &AppWindow, id: String, p: Punti) {
    let sui_deck = LIB.with(|l| l.borrow().decks.clone());
    if !sui_deck.contains(&id) {
        return;
    }
    let cambiato = PUNTI.with(|m| {
        let mut m = m.borrow_mut();
        m.retain(|k, _| sui_deck.contains(k));
        let uguale = m.get(&id).is_some_and(|x| **x == p);
        m.insert(id, Rc::new(p));
        !uguale
    });
    if cambiato {
        redraw_waves(ui);
    }
}

/// chiede al bridge sezioni e punti di un brano (in un thread: l'interfaccia non aspetta)
pub(crate) fn chiedi(ui: &AppWindow, id: &str) {
    if !ui.get_bridge_on() || !library::valid_id(id) {
        return;
    }
    let (host, w, id) = (LIB.with(|l| l.borrow().host.clone()), ui.as_weak(), id.to_string());
    std::thread::spawn(move || {
        if let Some(p) = http_get(&host, &format!("/api/brani/mappa?id={id}")).as_ref().and_then(leggi) {
            let _ = w.upgrade_in_event_loop(move |ui| arrivati(&ui, id, p));
        }
    });
}

/// i brani dei due deck (bridge appena collegato)
pub(crate) fn chiedi_tutti(ui: &AppWindow) {
    for id in LIB.with(|l| l.borrow().decks.clone()) {
        chiedi(ui, &id);
    }
}

/// punti di un brano cambiati da qualcun altro: si rileggono se e' su un deck
pub(crate) fn detto(ui: &AppWindow, id: &str) {
    if LIB.with(|l| l.borrow().decks.iter().any(|d| d == id)) {
        chiedi(ui, id);
    }
}

fn salva(ui: &AppWindow, id: String, q: usize, pos: Option<f64>, libero: bool) {
    let (host, w) = (LIB.with(|l| l.borrow().host.clone()), ui.as_weak());
    std::thread::spawn(move || {
        let r = http_post(&host, &format!("/api/brani/mix?id={id}"), &json!({ CHIAVI[q]: pos, "libero": libero }));
        let _ = w.upgrade_in_event_loop(move |ui| {
            let Some(p) = r.as_ref().and_then(leggi) else {
                let m = r.as_ref().and_then(|v| v["error"].as_str()).unwrap_or("la Plancia non risponde").to_string();
                return err(&ui, format!("{} non salvato: {m}", NOMI[q]));
            };
            if let Some(pt) = &p.pt {
                let (t, da) = pt[q];
                let t = mmss(t);
                info(&ui, match (pos, da) {
                    (Some(_), _) => format!("{} a {t}", NOMI[q]),
                    (None, 1) => format!("{} a mano tolto: vale quello imparato dal vivo ({t})", NOMI[q]),
                    (None, _) => format!("{} a mano tolto: vale quello calcolato ({t})", NOMI[q]),
                });
            }
            arrivati(&ui, id, p);
        });
    });
}

/// tasto INGRESSO/USCITA, come gli hot cue: non messo a mano = salva dove sta la testina; messo a mano =
/// salta li' (il secondo restituito); tenuto = toglie quello a mano
pub(crate) fn tasto(ui: &AppWindow, k: usize, q: usize, tenuto: bool) -> Option<f64> {
    let (id, pos) = RENDER.with(|r| { let r = r.borrow(); (r[k].data.as_ref().map(|l| l.track.id.clone()), r[k].disp) });
    let id = id?;
    if !ui.get_bridge_on() {
        err(ui, "Ingresso e Uscita stanno nella Plancia, che non è collegata".into());
        return None;
    }
    let a_mano = di(&id).and_then(|p| p.pt).filter(|p| p[q].1 == 2).map(|p| p[q].0);
    let snap = if k == 1 { ui.get_deck_b().snap } else { ui.get_deck_a().snap };
    match (tenuto, a_mano) {
        (false, Some(t)) => return Some(t),
        (false, None) => salva(ui, id, q, Some(pos), !snap),
        (true, Some(_)) => salva(ui, id, q, None, false),
        (true, None) => {}
    }
    None
}

/// sulla traccia intera: sezioni in una fascia colorata in basso, Ingresso e Uscita come bandierine
pub(crate) fn sulla_panoramica(px: &mut [u8], w: usize, h: usize, secs: f64, p: &Punti) {
    if secs <= 0.0 || w == 0 {
        return;
    }
    let mut riga = |x0: f64, x1: f64, y0: usize, y1: usize, c: [u8; 3]| {
        for y in y0..y1.min(h) {
            for x in x0.round().max(0.0) as usize..(x1.round().max(0.0) as usize).min(w) {
                px[(y * w + x) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    };
    let a = |t: f64| t / secs * w as f64;
    for &(t, d, c) in &p.sezioni {
        riga(a(t), a(t + d) - 1.0, h - (h / 7).max(3), h, c);
    }
    for (q, &(t, da)) in p.pt.iter().flatten().enumerate() {
        let (x, c, l) = (a(t).clamp(1.0, w as f64 - 1.0), COL_PUNTO[da], h / 3);
        riga(x - 1.0, x + 1.0, 0, h, c);
        for y in 0..l {
            let d = (l - y) as f64;
            if q == 0 { riga(x, x + d, y, y + 1, c) } else { riga(x - d, x, y, y + 1, c) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risposta_del_bridge_e_disegno() {
        let v = json!({ "ok": true, "sezioni": [{ "t": 0, "d": 50, "tipo": "intro" }, { "t": 50, "d": 50, "tipo": "drop" }],
            "mix": { "in": 10, "out": 80.5, "da": { "in": "mano", "out": "live" } } });
        let p = leggi(&v).unwrap();
        assert_eq!(p.pt, Some([(10.0, 2), (80.5, 1)]));
        assert_eq!(p.sezioni[1], (50.0, 50.0, [255, 123, 84]));
        assert_eq!(leggi(&json!({ "ok": false, "error": "x" })), None);
        assert_eq!(leggi(&json!({ "ok": true, "sezioni": [] })), Some(Punti::default()));
        let (w, h) = (200usize, 40usize);
        let mut px = vec![0u8; w * h * 4];
        sulla_panoramica(&mut px, w, h, 100.0, &p);
        let at = |x: usize, y: usize| [px[(y * w + x) * 4], px[(y * w + x) * 4 + 1], px[(y * w + x) * 4 + 2]];
        assert_eq!(at(20, 20), COL_PUNTO[2]);
        assert_eq!(at(25, 0), COL_PUNTO[2], "bandierina verso destra");
        assert_eq!(at(156, 0), COL_PUNTO[1], "bandierina verso sinistra");
        assert_eq!(at(150, 39), [255, 123, 84]);
        assert_eq!(at(100, 10), [0, 0, 0]);
        // brano corto o punto oltre la fine: niente fuori dall'immagine
        sulla_panoramica(&mut px, w, h, 30.0, &p);
    }
}
