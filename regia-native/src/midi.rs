//! Mapping MIDI della Regia Standalone (28/12/2026, docs/regia-standalone.md): porte, Impara, tabella e
//! LED. La logica e' in midi_map.rs. Ogni funzione passa dagli stessi callback dell'interfaccia (Mix,
//! Sh, Tl, Rec): il controller fa esattamente quello che fa il mouse.
//!
//! - Si aprono da sole solo le porte degli Akai APC; le altre si accendono nella finestra MIDI. Su Windows
//!   una porta MIDI la tiene un programma solo: aprirle tutte toglierebbe la Z1 alla Console Audio.
//! - Le mappature sono di questa macchina, non del set: `midi.json` nella cartella dei dati.
//! - Nella Regia App (progetto dello show) resta spento: li' i controller li gestisce la Plancia.
//!
//! Prove senza apparecchio: GAIA_MIDI_FAKE="9777:APC mini mk2" = una porta finta, messaggi in UDP su
//! 127.0.0.1:9777, LED rimandati alla porta dopo.

use crate::midi_map::{self as mm, Col, Luce, Map, Msg};
use crate::mixer;
use crate::mixer_ui::{self, with};
use crate::{AppWindow, Midi, MidiPort, MidiRow, Mix, Rec, Sh, Tl, common};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------- porte (un thread) ----------

#[derive(Clone, Default, PartialEq)]
struct Porta {
    name: String,
    aperta: bool,
    err: String,
    /// cresce a ogni apertura: i LED si rimandano tutti
    giro: u32,
}
enum Cmd {
    /// messaggi per i LED di una porta
    Led(String, Vec<Vec<u8>>),
    Riguarda,
    Fine(Sender<()>),
}
#[derive(Default)]
struct Comune {
    /// scelte dell'utente (porta -> accesa); senza scelta: solo i controller con profilo
    scelte: HashMap<String, bool>,
    porte: Vec<Porta>,
}
struct Aperta {
    _in: Option<midir::MidiInputConnection<()>>,
    out: Option<midir::MidiOutputConnection>,
}

fn voluta(c: &Comune, name: &str) -> bool {
    c.scelte.get(name).copied().unwrap_or_else(|| mm::di_porta(name).is_some())
}

/// porta finta delle prove: (porta UDP, nome)
fn finta() -> Option<(u16, String)> {
    let v = std::env::var("GAIA_MIDI_FAKE").ok()?;
    let (p, n) = v.split_once(':')?;
    Some((p.parse().ok()?, n.to_string()))
}

type Arrivo = Arc<dyn Fn(&str, &[u8]) + Send + Sync>;

fn lavoro(rx: Receiver<Cmd>, com: Arc<Mutex<Comune>>, arrivo: Arrivo, cambiato: impl Fn()) {
    let mut aperte: HashMap<String, Aperta> = HashMap::new();
    let mut giri: HashMap<String, u32> = HashMap::new();
    let falsa = finta();
    let udp = falsa.as_ref().and_then(|f| std::net::UdpSocket::bind(("127.0.0.1", f.0)).ok());
    if let (Some(f), Some(u)) = (&falsa, udp.as_ref().and_then(|u| u.try_clone().ok())) {
        let (n, arrivo) = (f.1.clone(), arrivo.clone());
        std::thread::spawn(move || {
            let mut b = [0u8; 64];
            // su Windows un LED mandato a nessuno torna qui come errore: non conta
            loop { if let Ok((l, _)) = u.recv_from(&mut b) { arrivo(&n, &b[..l]); } }
        });
    }
    loop {
        // elenco delle porte: chi e' sparito si chiude, chi e' arrivato si apre
        let mut nomi: Vec<String> = midir::MidiInput::new("regia-elenco").map(|m| m.ports().iter().filter_map(|p| m.port_name(p).ok()).collect()).unwrap_or_default();
        if let Some(f) = &falsa { nomi.push(f.1.clone()); }
        nomi.dedup();
        aperte.retain(|k, _| nomi.contains(k) && voluta(&com.lock().unwrap(), k));
        let mut stato = vec![];
        for n in &nomi {
            let mut err = String::new();
            if voluta(&com.lock().unwrap(), n) && !aperte.contains_key(n) {
                match apri(n, &arrivo, falsa.as_ref().is_some_and(|f| f.1 == *n)) {
                    Ok(mut a) => {
                        if let (Some(o), Some(p)) = (a.out.as_mut(), mm::di_porta(n)) { for m in &p.init { let _ = o.send(m); } }
                        aperte.insert(n.clone(), a);
                        *giri.entry(n.clone()).or_default() += 1;
                    }
                    Err(e) => err = e,
                }
            }
            stato.push(Porta { name: n.clone(), aperta: aperte.contains_key(n), err, giro: giri.get(n).copied().unwrap_or(0) });
        }
        let diverso = { let mut c = com.lock().unwrap(); let d = c.porte != stato; c.porte = stato; d };
        if diverso { cambiato(); }
        // LED fino al prossimo giro (2 s)
        let fine = Instant::now() + Duration::from_secs(2);
        loop {
            match rx.recv_timeout(fine.saturating_duration_since(Instant::now())) {
                Ok(Cmd::Led(n, v)) => {
                    if let (Some(f), Some(u)) = (&falsa, &udp) {
                        if f.1 == n { for m in &v { let _ = u.send_to(m, ("127.0.0.1", f.0 + 1)); } continue; }
                    }
                    if let Some(o) = aperte.get_mut(&n).and_then(|a| a.out.as_mut()) { for m in &v { let _ = o.send(m); } }
                }
                Ok(Cmd::Riguarda) => break,
                Ok(Cmd::Fine(tx)) => {
                    for (n, a) in aperte.iter_mut() {
                        let Some(p) = mm::di_porta(n) else { continue };
                        for m in p.ctl.iter().filter(|c| c.led != mm::Led::Anello).filter_map(|c| p.led(c, None)) {
                            if let Some(o) = a.out.as_mut() { let _ = o.send(&m); }
                            else if let (Some(f), Some(u)) = (&falsa, &udp) { let _ = u.send_to(&m, ("127.0.0.1", f.0 + 1)); }
                        }
                    }
                    aperte.clear();
                    let _ = tx.send(());
                    return;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                Err(_) => return,
            }
        }
    }
}

fn apri(n: &str, arrivo: &Arrivo, falsa: bool) -> Result<Aperta, String> {
    if falsa { return Ok(Aperta { _in: None, out: None }); }
    let i = midir::MidiInput::new("gaia-regia").map_err(|e| e.to_string())?;
    let p = i.ports().into_iter().find(|p| i.port_name(p).ok().as_deref() == Some(n)).ok_or("porta sparita")?;
    let (nome, a) = (n.to_string(), arrivo.clone());
    let conn = i.connect(&p, "regia-in", move |_, b, _| a(&nome, b), ()).map_err(|_| "occupata da un altro programma".to_string())?;
    // LED: l'uscita con lo stesso profilo (i controller senza profilo non ne hanno)
    let out = mm::di_porta(n).and_then(|pr| {
        let o = midir::MidiOutput::new("gaia-regia").ok()?;
        let p = o.ports().into_iter().find(|p| o.port_name(p).ok().and_then(|x| mm::di_porta(&x)).is_some_and(|x| x.id == pr.id))?;
        o.connect(&p, "regia-led").ok()
    });
    Ok(Aperta { _in: Some(conn), out })
}

// ---------- stato nel ciclo dell'interfaccia ----------

struct Qui {
    com: Arc<Mutex<Comune>>,
    tx: Sender<Cmd>,
    maps: Vec<Map>,
    st: mm::Stato,
    /// LED mandati: porta -> (giro, ultimo messaggio per controllo)
    led: HashMap<String, (u32, Vec<Option<[u8; 3]>>)>,
    /// riga toccata adesso dal controller
    viva: Option<(usize, Instant)>,
    /// "Aggiungi": il prossimo messaggio fa una riga nuova
    aggiungi: bool,
    preset: HashMap<(usize, String), usize>,
    avviso: Option<Instant>,
}
thread_local! {
    static QUI: RefCell<Option<Qui>> = const { RefCell::new(None) };
    static ROWS: Rc<VecModel<MidiRow>> = Rc::new(VecModel::default());
    static PORTS: Rc<VecModel<MidiPort>> = Rc::new(VecModel::default());
}
fn qui<R>(f: impl FnOnce(&mut Qui) -> R) -> Option<R> {
    QUI.with(|q| q.borrow_mut().as_mut().map(f))
}

fn file() -> std::path::PathBuf {
    crate::local::data_dir().join("midi.json")
}
fn leggi() -> (HashMap<String, bool>, Vec<Map>) {
    let v: Value = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let p = v["ports"].as_object().into_iter().flatten().filter_map(|(k, x)| Some((k.clone(), x.as_bool()?))).collect();
    (p, mm::da_value(&v["maps"]))
}
fn scrivi(ui: &AppWindow) {
    let Some(v) = qui(|q| json!({ "app": "gaia-regia-midi", "v": 1, "ports": q.com.lock().unwrap().scelte, "maps": q.maps.iter().map(Map::value).collect::<Vec<_>>() })) else { return };
    let p = file();
    let tmp = p.with_extension("tmp");
    if let Err(e) = std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap()).and_then(|_| std::fs::rename(&tmp, &p)) {
        common::err(ui, format!("Mappature MIDI non salvate: {e}"));
    }
}

pub fn init(ui: &AppWindow) {
    let g = ui.global::<Midi>();
    let (scelte, maps) = leggi();
    let com = Arc::new(Mutex::new(Comune { scelte, porte: vec![] }));
    let (tx, rx) = channel();
    let (mtx, mrx) = channel::<(String, Vec<u8>)>();
    let mrx = Arc::new(Mutex::new(mrx));
    // i messaggi arrivano da un thread del driver: si accodano e si sveglia l'interfaccia una volta sola
    let sveglia = Arc::new(AtomicBool::new(false));
    let (w, w2) = (ui.as_weak(), ui.as_weak());
    let arrivo: Arrivo = Arc::new(move |n, b| {
        let _ = mtx.send((n.to_string(), b.to_vec()));
        if !sveglia.swap(true, Ordering::AcqRel) {
            let (sv, mrx) = (sveglia.clone(), mrx.clone());
            let _ = w.upgrade_in_event_loop(move |ui| {
                sv.store(false, Ordering::Release);
                let v: Vec<_> = mrx.lock().unwrap().try_iter().collect();
                arrivati(&ui, v);
            });
        }
    });
    QUI.with(|q| *q.borrow_mut() = Some(Qui { com: com.clone(), tx, maps, st: Default::default(), led: HashMap::new(), viva: None, aggiungi: false, preset: HashMap::new(), avviso: None }));
    std::thread::Builder::new().name("midi".into()).spawn(move || lavoro(rx, com, arrivo, move || { let _ = w2.upgrade_in_event_loop(|ui| porte(&ui)); })).ok();

    g.set_enabled(true);
    g.set_rows(ROWS.with(|m| ModelRc::from(m.clone())));
    g.set_ports(PORTS.with(|m| ModelRc::from(m.clone())));
    let strs = |v: Vec<String>| ModelRc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>()));
    g.set_funs(strs(mm::FUN.iter().map(|f| f.1.to_string()).collect()));
    let con = |f: fn(&AppWindow)| { let w = ui.as_weak(); move || if let Some(ui) = w.upgrade() { f(&ui) } };
    // chi comanda questa funzione? (scritto sul comando illuminato). rev = ricalcola quando cambia
    g.on_who(|k, _| qui(|q| q.maps.iter().filter(|m| m.t == k.as_str()).map(Map::nome).collect::<Vec<_>>().join(", ")).unwrap_or_default().into());
    g.on_pick({
        let w = ui.as_weak();
        move |k| {
            let Some(ui) = w.upgrade() else { return };
            ui.global::<Midi>().set_pending(k.clone());
            ui.global::<Midi>().set_pending_label(etichetta(&k).into());
        }
    });
    g.on_learn_toggle(con(|ui| {
        let g = ui.global::<Midi>();
        g.set_learn(!g.get_learn());
        g.set_pending("".into());
        g.set_last("".into());
        qui(|q| q.aggiungi = false);
        righe(ui);
    }));
    g.on_forget(con(|ui| {
        let k = ui.global::<Midi>().get_pending();
        qui(|q| q.maps.retain(|m| m.t != k.as_str()));
        ui.global::<Midi>().set_pending("".into());
        salva(ui);
    }));
    g.on_add_wait(con(|ui| {
        let on = qui(|q| { q.aggiungi = !q.aggiungi; q.aggiungi }).unwrap_or(false);
        ui.global::<Midi>().set_adding(on);
    }));
    g.on_port_toggle({
        let w = ui.as_weak();
        move |i| {
            let Some(ui) = w.upgrade() else { return };
            qui(|q| {
                let mut c = q.com.lock().unwrap();
                let Some(n) = c.porte.get(i.max(0) as usize).map(|p| p.name.clone()) else { return };
                let v = !voluta(&c, &n);
                c.scelte.insert(n, v);
                drop(c);
                let _ = q.tx.send(Cmd::Riguarda);
            });
            scrivi(&ui);
            porte(&ui);
        }
    });
    g.on_edit({
        let w = ui.as_weak();
        move |i, k, v| {
            let Some(ui) = w.upgrade() else { return };
            qui(|q| {
                let Some(m) = q.maps.get_mut(i.max(0) as usize) else { return };
                let u = v.max(0) as usize;
                match k.as_str() {
                    "fun" => m.t = mm::nuova(u),
                    "arg" => m.t = mm::con_arg(&m.t, u),
                    "kind" => m.cc = u == 1,
                    "ch" => m.ch = u.clamp(1, 16) as u8,
                    "n" => m.n = u.min(127) as u8,
                    "inv" => m.inv = !m.inv,
                    "rel" => m.rel = !m.rel,
                    "presa" => m.presa = !m.presa,
                    "lo" => m.lo = (v as f64 / 100.0).clamp(0.0, 1.0),
                    "hi" => m.hi = (v as f64 / 100.0).clamp(0.0, 1.0),
                    _ => {}
                }
            });
            salva(&ui);
        }
    });
    g.on_del({
        let w = ui.as_weak();
        move |i| {
            let Some(ui) = w.upgrade() else { return };
            qui(|q| if (i as usize) < q.maps.len() { q.maps.remove(i as usize); });
            salva(&ui);
        }
    });
    // mappa di partenza: solo le righe di quel controller
    g.on_preset({
        let w = ui.as_weak();
        move |k| {
            let Some(ui) = w.upgrade() else { return };
            // prima le mappe della Regia, poi quelle per la griglia VJ
            let n = mm::profili().len();
            let (k, vj) = (k.max(0) as usize % n, k.max(0) as usize >= n);
            let Some(p) = mm::profili().get(k) else { return };
            qui(|q| {
                q.maps.retain(|m| m.dev != p.id);
                q.maps.extend(if vj { mm::partenza_vj(p.id) } else { mm::partenza(p.id) });
            });
            salva(&ui);
            common::info(&ui, format!("Mappa di partenza: {}{}", p.name, if vj { " · griglia VJ" } else { "" }));
        }
    });
    g.set_presets(strs([""," · griglia VJ"].iter().flat_map(|x| mm::profili().iter().map(move |p| format!("{}{x}", p.name))).collect()));
    g.set_pads(strs((0..64).map(mm::pad).collect()));
    g.on_clear(con(|ui| { qui(|q| q.maps.clear()); salva(ui); }));
    g.on_export(con(|ui| {
        let Some(v) = qui(|q| json!({ "app": "gaia-regia-midi", "v": 1, "maps": q.maps.iter().map(Map::value).collect::<Vec<_>>() })) else { return };
        let w = ui.as_weak();
        std::thread::spawn(move || {
            let Some(f) = rfd::FileDialog::new().set_title("Esporta le mappature MIDI").set_file_name("regia.midi.json").add_filter("JSON", &["json"]).save_file() else { return };
            let r = std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap());
            let _ = w.upgrade_in_event_loop(move |ui| match r { Ok(()) => common::info(&ui, "Mappature MIDI esportate".into()), Err(e) => common::err(&ui, format!("Esportazione non riuscita: {e}")) });
        });
    }));
    g.on_import(con(|ui| {
        let w = ui.as_weak();
        std::thread::spawn(move || {
            let Some(f) = rfd::FileDialog::new().set_title("Importa le mappature MIDI (sostituiscono quelle di adesso)").add_filter("JSON", &["json"]).pick_file() else { return };
            let m = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| mm::da_value(&v["maps"])).unwrap_or_default();
            let _ = w.upgrade_in_event_loop(move |ui| {
                if m.is_empty() { return common::err(&ui, "Nel file non ci sono mappature MIDI della Regia".into()); }
                common::info(&ui, format!("Mappature MIDI importate: {}", m.len()));
                qui(|q| q.maps = m);
                salva(&ui);
            });
        });
    }));
    righe(ui);
    let w = ui.as_weak();
    common::timer_start("midi", slint::TimerMode::Repeated, 100, move || if let Some(ui) = w.upgrade() { luci(&ui) });
}

/// uscendo: LED spenti
pub fn fine() {
    let (tx, rx) = channel();
    if qui(|q| q.tx.send(Cmd::Fine(tx)).is_ok()) == Some(true) {
        let _ = rx.recv_timeout(Duration::from_millis(500));
    }
}

fn salva(ui: &AppWindow) {
    qui(|q| q.led.clear());
    scrivi(ui);
    righe(ui);
}

/// "pcon" -> posizione in mixer::PROG (vanno tutti da 0 a 1)
fn prog(t: &str) -> Option<usize> {
    mixer::PROG.iter().position(|p| p.0 == &t[1..])
}

/// nome di una funzione per le righe e l'avviso di Impara
fn etichetta(t: &str) -> String {
    let p: Vec<&str> = t.split(':').collect();
    let base = match p[0] {
        "par" if p.len() == 4 => {
            let f = (0..crate::gruppi::N_NIENTE).map(crate::gruppi::Fonte::di).find(|f| f.key() == p[2]);
            let l = f.and_then(|f| f.par().iter().find(|x| x.0 == p[3])).map_or(p[3], |x| x.1);
            format!("{} · {l}", mixer::src_label(p[2]))
        }
        "fx" if p.len() == 3 => format!("Effetto · {}", mixer::FX.iter().find(|f| f.0 == p[2]).map_or(p[2], |f| f.1)),
        _ => mm::fun(t).map_or("", |f| f.1).to_string(),
    };
    let (v, i) = mm::args(t);
    match v.get(i) { Some(a) => format!("{base} · {a}"), None => base }
}

fn righe(ui: &AppWindow) {
    let g = ui.global::<Midi>();
    let v = qui(|q| {
        let viva = q.viva.filter(|v| v.1.elapsed() < Duration::from_millis(400)).map(|v| v.0);
        q.maps.iter().enumerate().map(|(i, m)| {
            let (a, ai) = mm::args(&m.t);
            MidiRow {
                dev: mm::profilo(&m.dev).map_or(m.dev.as_str(), |p| p.name).into(),
                ctl: m.nome().into(),
                cc: m.cc, ch: m.ch as i32, n: m.n as i32,
                fun: mm::FUN.iter().position(|f| Some(f.0) == m.t.split(':').next()).map_or(-1, |k| k as i32),
                learned: if mm::imparato(&m.t) { etichetta(&m.t).rsplit_once(" · ").map_or(String::new(), |x| x.0.to_string()).into() } else { "".into() },
                arg: if a.is_empty() { -1 } else { ai as i32 },
                arg_kind: if mm::imparato(&m.t) { 0 } else { match mm::fun(&m.t).map(|f| f.3) { Some(mm::Arg::Scena) => 1, Some(mm::Arg::Cursore) => 2, Some(mm::Arg::Pad) => 3, Some(mm::Arg::Colonna) => 4, Some(mm::Arg::Compo) => 5, _ => 0 } },
                cont: mm::continua(&m.t),
                inv: m.inv, rel: m.rel, presa: m.presa,
                lo: (m.lo * 100.0).round() as i32, hi: (m.hi * 100.0).round() as i32,
                hot: viva == Some(i),
            }
        }).collect::<Vec<_>>()
    }).unwrap_or_default();
    g.set_count(v.len() as i32);
    ROWS.with(|m| common::model_sync(m, v));
    g.set_rev(g.get_rev() + 1);
}

fn porte(ui: &AppWindow) {
    let v = qui(|q| {
        let c = q.com.lock().unwrap();
        c.porte.iter().map(|p| {
            let on = voluta(&c, &p.name);
            MidiPort { name: p.name.clone().into(), on, ok: p.aperta, note: if !on { "spenta".into() } else if p.aperta { mm::di_porta(&p.name).map_or("collegata", |p| p.name).into() } else if p.err.is_empty() { "…".into() } else { p.err.clone().into() } }
        }).collect::<Vec<_>>()
    }).unwrap_or_default();
    let g = ui.global::<Midi>();
    g.set_connected(v.iter().any(|p| p.ok));
    g.set_trouble(v.iter().any(|p| p.on && !p.ok && p.note != "…"));
    PORTS.with(|m| common::model_sync(m, v));
}

// ---------- messaggi ----------

fn arrivati(ui: &AppWindow, v: Vec<(String, Vec<u8>)>) {
    let mut msgs: Vec<(String, Msg)> = vec![];
    for (n, b) in v {
        let Some(m) = mm::parse(&b) else { continue };
        // un fader mosso in fretta: di una raffica conta l'ultimo valore
        if let Some(u) = msgs.last_mut().filter(|u| m.cc && u.0 == n && (u.1.cc, u.1.ch, u.1.n) == (m.cc, m.ch, m.n) && (u.1.v >= 64) == (m.v >= 64) && mm::profilo(&mm::dev(&n)).is_some_and(|p| !p.ctl.iter().any(|c| c.rel && c.cc && c.n == m.n && c.ch == m.ch))) { u.1 = m } else { msgs.push((n, m)); }
    }
    let g = ui.global::<Midi>();
    for (n, m) in msgs {
        let dev = mm::dev(&n);
        let nome = Map::new(&dev, m, "").nome();
        if g.get_learn() || g.get_open() { g.set_last(format!("{} · {nome} · {}", mm::profilo(&dev).map_or(dev.as_str(), |p| p.name), m.v).into()); }
        let premuto = m.cc || m.v > 0;
        if g.get_learn() {
            let k = g.get_pending();
            if !k.is_empty() && premuto {
                qui(|q| { mm::impara(&mut q.maps, &dev, m, &k); q.st = Default::default(); });
                g.set_pending("".into());
                common::info(ui, format!("{} → {}", nome, etichetta(&k)));
                salva(ui);
            }
            continue;
        }
        if g.get_adding() {
            if premuto {
                let i = qui(|q| { q.aggiungi = false; let i = mm::impara(&mut q.maps, &dev, m, ""); q.viva = Some((i, Instant::now())); i });
                g.set_adding(false);
                salva(ui);
                // la riga nuova entra nell'elenco al prossimo disegno: ci si va dopo
                let (w, i) = (ui.as_weak(), i.unwrap_or(0) as i32);
                slint::Timer::single_shot(Duration::from_millis(80), move || if let Some(ui) = w.upgrade() { ui.global::<Midi>().set_scroll_to(i); });
            }
            continue;
        }
        // fuori dal prestito: le funzioni ridisegnano l'interfaccia, che legge le mappature
        let Some((maps, mut st)) = qui(|q| (std::mem::take(&mut q.maps), std::mem::take(&mut q.st))) else { return };
        let hit = mm::esegui(m, &dev, &maps, &mut st, &mut Vera { ui });
        qui(|q| {
            q.maps = maps;
            q.st = st;
            if let Some(i) = hit.last() { q.viva = Some((*i, Instant::now())); }
        });
        if g.get_open() { righe(ui); }
    }
}

struct Vera<'a> {
    ui: &'a AppWindow,
}
impl Vera<'_> {
    fn ch(&self, t: &str) -> usize {
        if mm::arg(t) == Some("s") { self.ui.global::<Mix>().get_sel_ch().max(0) as usize } else { mm::arg_n(t) }
    }
    /// con la scheda Suona aperta i primi 8 cursori del pannello sono le 8 manopole
    fn vero(&self, t: &str) -> String {
        let g = self.ui.global::<Mix>();
        if t.starts_with("slot:") && g.get_fx_ch() >= 0 && g.get_pag_tab() == 4 && mm::arg_n(t) < 8 { t.replace("slot:", "man:") } else { t.into() }
    }
    /// canale delle manopole: quello del pannello aperto, se no il selezionato
    fn man_ch(&self) -> i32 {
        let g = self.ui.global::<Mix>();
        if g.get_fx_ch() >= 0 { g.get_fx_ch() } else { g.get_sel_ch().max(0) }
    }
    fn man(&self, t: &str) -> Option<f64> { with(|m| m.man(self.man_ch() as usize))?[mm::arg_n(t).min(7)] }
    /// cursore: canale, posizione, corsa, valore, effetto del canale (true) o del generatore
    fn cursore(&self, t: &str) -> Option<(usize, usize, f64, f64, f64, bool)> {
        let p: Vec<&str> = t.split(':').collect();
        let c = self.ch(t);
        match p[0] {
            "slot" => mixer_ui::cursore(self.ui, mm::arg_n(t)),
            "fx" => {
                let k = mixer::FX.iter().position(|f| f.0 == p[2])?;
                Some((c, k, mixer::FX[k].2, mixer::FX[k].3, with(|m| m.chans.get(c).map(|x| x.fx[k]))?, true))
            }
            "par" => {
                let f = mixer_ui::valori(c).filter(|f| f.0.key() == p[2])?;
                let k = f.0.par().iter().position(|x| x.0 == p[3])?;
                Some((c, k, f.0.par()[k].2, f.0.par()[k].3, *f.1.get(k)?, false))
            }
            _ => None,
        }
    }
}
impl mm::Regia for Vera<'_> {
    fn get(&mut self, t: &str) -> Option<f64> {
        let c = self.ch(t);
        match t.split(':').next()? {
            "fader" => with(|m| m.chans.get(c).map(|x| x.fader)),
            "xf" => Some(with(|m| m.xf)),
            "master" => Some(with(|m| m.master)),
            "fade" => Some(with(|m| m.fade_time / 10.0).min(1.0)),
            "vint" => Some(crate::vj::intensita()),
            p @ ("pcon" | "plim" | "pgli" | "pkal" | "pwht") => prog(p).map(|k| with(|m| m.prog[k])),
            _ => {
                // le manopole del pannello lo aprono se e' chiuso
                if t.starts_with("slot:") && self.ui.global::<Mix>().get_fx_ch() < 0 {
                    let g = self.ui.global::<Mix>();
                    g.invoke_open_fx(g.get_sel_ch());
                }
                let t = &self.vero(t);
                if t.starts_with("man:") { return self.man(t); }
                self.cursore(t).map(|(_, _, lo, hi, v, _)| ((v - lo) / (hi - lo)).clamp(0.0, 1.0))
            }
        }
    }
    fn set(&mut self, t: &str, v: f64) {
        let g = self.ui.global::<Mix>();
        let c = self.ch(t) as i32;
        match t.split(':').next().unwrap_or("") {
            "fader" => g.invoke_fader(c, v as f32),
            "xf" => g.invoke_set_xf(v as f32),
            "master" => g.invoke_set_master(v as f32),
            "fade" => g.invoke_set_fade((v * 10.0) as f32),
            "vint" => crate::vj::val(self.ui, "int", 0, v as f32),
            p @ ("pcon" | "plim" | "pgli" | "pkal" | "pwht") => if let Some(k) = prog(p) { g.invoke_set_prog(k as i32, v as f32) },
            _ => {
                let t = &self.vero(t);
                if t.starts_with("man:") { return g.invoke_man_set(self.man_ch(), mm::arg_n(t) as i32, v as f32); }
                if let Some((c, k, lo, hi, _, fx)) = self.cursore(t) {
                    let x = (lo + v * (hi - lo)) as f32;
                    if fx { g.invoke_set_fx(c as i32, k as i32, x) } else { g.invoke_set_pag(c as i32, k as i32, x) }
                }
            }
        }
    }
    fn colpo(&mut self, t: &str) {
        let (g, sh, tl) = (self.ui.global::<Mix>(), self.ui.global::<Sh>(), self.ui.global::<Tl>());
        let c = self.ch(t);
        let n = with(|m| m.chans.len());
        let i = c as i32;
        let canale = mm::fun(t).is_some_and(|f| f.3 == mm::Arg::Canale);
        if canale && c >= n { return; }
        match t.split(':').next().unwrap_or("") {
            "auto" => g.invoke_auto(i),
            "sel" => g.invoke_select_ch(i),
            "busa" => g.invoke_bus(i, "A".into()),
            "busb" => g.invoke_bus(i, "B".into()),
            "bust" => g.invoke_bus(i, "T".into()),
            "loop" => g.invoke_toggle_loop(i),
            "fxo" => g.invoke_open_fx(i),
            "fxz" => {
                let k = with(|m| m.fx_mod(c).len());
                if k > 0 { g.invoke_fx_reset(i); }
                common::info(self.ui, if k > 0 { format!("CH{}: effetti azzerati ({k})", c + 1) } else { format!("CH{}: effetti già ai valori iniziali", c + 1) });
            }
            "pzero" => g.invoke_prog_zero(),
            "cut" => g.invoke_cut(),
            "autox" => g.invoke_auto_x(),
            "ftb" => g.invoke_ftb(),
            "scene" => g.invoke_scene_hit(mm::arg_n(t) as i32),
            "screc" => g.invoke_scene_rec_toggle(),
            "rnd" => mixer_ui::casuale(self.ui, c, 0),
            "hprev" => mixer_ui::casuale(self.ui, c, -1),
            "hnext" => mixer_ui::casuale(self.ui, c, 1),
            "pprev" => self.preset(c, -1),
            "pnext" => self.preset(c, 1),
            "gprev" | "gnext" => {
                if g.get_fx_ch() < 0 { return g.invoke_open_fx(g.get_sel_ch()); }
                let n = g.get_pag_grps().row_count() as i32;
                if n == 0 { return; }
                g.set_pag_tab(0);
                g.set_pag_grp((g.get_pag_grp() + if t == "gnext" { 1 } else { -1 }).rem_euclid(n));
                g.invoke_pag_vista();
            }
            "tab" => {
                if g.get_fx_ch() < 0 { return g.invoke_open_fx(g.get_sel_ch()); }
                // le schede che ci sono per questo canale (pannello.slint)
                let tipo = g.get_pag_tipo();
                let ok = |k: i32| k > 1 || (k == 0 && tipo > 0) || (k == 1 && (tipo == 1 || tipo == 5));
                // Suona sta prima delle altre
                let man = g.get_man_ok();
                let dopo = |k: i32| if k == 3 && man { 4 } else { (k + 1) % if k == 4 { 5 } else { 4 } };
                let mut k = dopo(g.get_pag_tab());
                while k != 4 && !ok(k) { k = dopo(k); }
                g.set_pag_tab(k);
                g.invoke_pag_vista();
            }
            "csu" | "cgiu" => if n > 0 { g.invoke_select_ch((g.get_sel_ch() + if t == "csu" { 1 } else { -1 }).rem_euclid(n as i32)) },
            "go" => sh.invoke_go(),
            "prev" => sh.invoke_prev_go(),
            "next" => sh.invoke_next_go(),
            "first" => sh.invoke_first(),
            "play" => sh.invoke_play(),
            "endc" => sh.invoke_end_cue(),
            "panic" => sh.invoke_panic(),
            "tlplay" => tl.invoke_play(),
            "tlstop" => tl.invoke_stop(),
            "rec" => self.ui.global::<Rec>().invoke_toggle(),
            "vcel" => crate::vj::pad(mm::arg_n(t)),
            "vcol" => crate::vj::act(self.ui, "colonna", (self.ui.global::<crate::Vj>().get_da() as usize + mm::arg_n(t)) as i32, 0),
            "vcmp" => crate::vj::compo_n(self.ui, mm::arg_n(t)),
            "vfan" => crate::vj::act(self.ui, "caso", i, 0),
            "vrnd" => crate::vj::act(self.ui, "caso", i, 1),
            "vpal" => crate::vj::act(self.ui, "pal", 0, 0),
            "vpll" => crate::vj::act(self.ui, "pal-l", i, 0),
            "vclr" => crate::vj::act(self.ui, "svuota", i, 0),
            "vauto" => crate::vj::act(self.ui, "ap-on", i, 0),
            "vtap" => crate::vj::act(self.ui, "tap", 0, 0),
            "vuno" => crate::vj::act(self.ui, "uno", 0, 0),
            "vhold" => crate::vj::act(self.ui, "fermo", 0, 0),
            "vmix" => crate::vj::act(self.ui, "mix-on", 0, 0),
            "vmixn" => crate::vj::act(self.ui, "mix", 1, 0),
            "vmixp" => crate::vj::act(self.ui, "mix", 2, 0),
            "vlsu" | "vlgiu" => crate::vj::act(self.ui, "lpg", if t == "vlsu" { 1 } else { -1 }, 0),
            "vcsx" | "vcdx" => crate::vj::act(self.ui, "cpg", if t == "vcdx" { 1 } else { -1 }, 0),
            _ => {}
        }
    }
    fn aspetta(&mut self, t: &str, fader: f64, ora: f64) {
        // un avviso ogni tanto, non a ogni passo del fader
        let si = qui(|q| { let si = q.avviso.is_none_or(|a| a.elapsed() > Duration::from_millis(400)); if si { q.avviso = Some(Instant::now()); } si }).unwrap_or(false);
        if si { common::info(self.ui, format!("Porta il fader a {:.0} % (ora {:.0}) · {}", ora * 100.0, fader * 100.0, etichetta(t))); }
    }
}
impl Vera<'_> {
    /// preset avanti e indietro: ognuno ricorda l'ultimo del canale con quel generatore
    fn preset(&self, c: usize, d: i64) {
        let Some((key, names)) = mixer_ui::preset_nomi(c) else { return };
        if names.is_empty() { return; }
        let n = names.len() as i64;
        let k = qui(|q| {
            let e = q.preset.entry((c, key.clone()));
            let k = match e {
                std::collections::hash_map::Entry::Occupied(o) => (*o.get() as i64 + d).rem_euclid(n),
                _ => if d > 0 { 0 } else { n - 1 },
            } as usize;
            q.preset.insert((c, key.clone()), k);
            k
        }).unwrap_or(0);
        let g = self.ui.global::<Mix>();
        let aperto = g.get_fx_ch() == c as i32;
        if key == "creste" {
            if aperto { g.set_crs_preset_index(k as i32); }
            g.invoke_crs_preset(c as i32, 0, k as i32, "".into());
        } else {
            if aperto { g.set_pag_preset_index(k as i32); }
            g.invoke_pag_preset(c as i32, 0, k as i32, "".into());
        }
        if key == "tessuto" { common::info(self.ui, format!("Preset «{}» su CH{}", names[k], c + 1)); }
    }
}

// ---------- LED ----------

fn luce(ui: &AppWindow, t: &str) -> Luce {
    let g = ui.global::<Mix>();
    let l = |s: u8, col: Col| Luce { s, col, v: 0.0 };
    let on = |b: bool, col: Col| l(if b { 2 } else { 1 }, col);
    let r = Vera { ui };
    let c = r.ch(t);
    let ha = |k: &str| with(|m| m.chans.get(c).map(|x| x.bus == k));
    let canale = mm::fun(t).is_some_and(|f| f.3 == Arg::Canale);
    if canale && c >= with(|m| m.chans.len()) { return l(0, Col::Verde); }
    use mm::Arg;
    match t.split(':').next().unwrap_or("") {
        "auto" => with(|m| { let x = &m.chans[c]; l(if x.fader_to.is_some() { 3 } else if x.fader > 0.001 { 2 } else { 1 }, if m.on_air(c) { Col::Rosso } else { Col::Verde }) }),
        "sel" => on(g.get_sel_ch() == c as i32, Col::Bianco),
        "busa" => on(ha("A") == Some(true), Col::Blu),
        "busb" => on(ha("B") == Some(true), Col::Arancio),
        "bust" => on(ha("T") == Some(true), Col::Giallo),
        "loop" => on(with(|m| m.chans[c].looping), Col::Azzurro),
        "fxo" => on(g.get_fx_ch() == c as i32, Col::Giallo),
        // acceso quando c'e' qualcosa da azzerare
        "fxz" => l(if with(|m| m.fx_mod(c).is_empty()) { 0 } else { 2 }, Col::Arancio),
        "pzero" => l(if with(|m| m.prog_n()) == 0 { 0 } else { 2 }, Col::Arancio),
        "scene" => with(|m| {
            let k = mm::arg_n(t);
            if m.scene_rec { l(3, Col::Rosso) }
            else if m.scene_last == Some(k) && m.scene_full[k] { l(if m.scene_running { 3 } else { 2 }, Col::Verde) }
            else { l(if m.scene_full[k] { 1 } else { 0 }, Col::Azzurro) }
        }),
        "screc" => on(with(|m| m.scene_rec), Col::Rosso),
        "autox" => with(|m| l(if m.xf_to.is_some() { 3 } else { 1 }, Col::Giallo)),
        "ftb" => with(|m| l(if m.master_to.is_some() || m.master < 0.999 { 3 } else { 1 }, Col::Rosso)),
        "go" | "next" | "endc" => on(ui.global::<Sh>().get_has_live() && t == "go", Col::Verde),
        "play" => on(ui.global::<Sh>().get_has_live() && !ui.global::<Sh>().get_paused(), Col::Verde),
        "tlplay" => on(ui.global::<Tl>().get_playing(), Col::Verde),
        "rec" => on(ui.global::<Rec>().get_on(), Col::Rosso),
        "rnd" | "hprev" | "hnext" | "pprev" | "pnext" => l(if mixer_ui::ha_casuale(c) { 1 } else { 0 }, if t.starts_with('p') { Col::Azzurro } else { Col::Viola }),
        "slot" | "man" if r.vero(t).starts_with("man:") => match r.man(t) {
            Some(v) => Luce { s: if v == 0.5 { 1 } else { 2 }, col: Col::Azzurro, v },
            None => l(0, Col::Verde),
        },
        "slot" | "par" | "fx" => match r.cursore(t) {
            Some((_, _, lo, hi, v, _)) => { let v = (v - lo) / (hi - lo); Luce { s: if v > 0.5 { 2 } else { 1 }, col: Col::Azzurro, v } }
            None => l(0, Col::Verde),
        },
        "fader" | "xf" | "master" | "fade" | "pcon" | "plim" | "pgli" | "pkal" | "pwht" => { let v = mm::Regia::get(&mut Vera { ui }, t).unwrap_or(0.0); Luce { s: if v > 0.5 { 2 } else { 1 }, col: Col::Verde, v } }
        "vint" => { let v = crate::vj::intensita(); Luce { s: 1, col: Col::Verde, v } }
        "vcel" => match crate::vj::luce(mm::arg_n(t)) {
            0 => l(0, Col::Verde),
            1 => l(1, Col::Bianco),
            2 => l(1, Col::Azzurro),
            3 => l(1, Col::Viola),
            4 => l(1, Col::Rosso),
            5 => l(3, Col::Verde),
            _ => l(2, Col::Verde),
        },
        "vcmp" => { let (c, on) = crate::vj::compo_luce(mm::arg_n(t)); l(if on { 2 } else if c { 1 } else { 0 }, Col::Azzurro) }
        "vfan" | "vrnd" | "vpll" => l(if mixer_ui::ha_casuale(c) { 1 } else { 0 }, Col::Viola),
        "vclr" => l(if with(|m| m.chans[c].src.is_empty()) { 0 } else { 1 }, Col::Rosso),
        "vauto" => on(crate::vj::stato("auto", c), Col::Verde),
        "vtap" => on(crate::vj::stato("tap", 0), Col::Bianco),
        "vhold" => on(crate::vj::stato("fermo", 0), Col::Rosso),
        "vmix" => on(crate::vj::stato("mix", 0), Col::Verde),
        "" => l(0, Col::Verde),
        _ => l(1, Col::Bianco),
    }
}

/// 10 volte al secondo: manda solo i LED cambiati
fn luci(ui: &AppWindow) {
    let g = ui.global::<Midi>();
    // riga accesa della tabella: si spegne da sola
    if g.get_open() && qui(|q| q.viva.is_some_and(|v| v.1.elapsed() > Duration::from_millis(400)) && { q.viva = None; true }) == Some(true) { righe(ui); }
    let Some((porte, maps)) = qui(|q| (q.com.lock().unwrap().porte.iter().filter(|p| p.aperta && mm::di_porta(&p.name).is_some()).cloned().collect::<Vec<_>>(), q.maps.clone())) else { return };
    for p in porte {
        let pr = mm::di_porta(&p.name).unwrap();
        let ora: Vec<Option<[u8; 3]>> = pr.ctl.iter().map(|c| {
            if c.led == mm::Led::No { return None; }
            let m = maps.iter().find(|m| m.dev == pr.id && (m.cc, m.ch, m.n) == (c.cc, c.ch, c.n) && !m.t.is_empty());
            // un anello senza funzione resta com'e'
            if m.is_none() && c.led == mm::Led::Anello { return None; }
            pr.led(c, m.map(|m| luce(ui, &m.t)))
        }).collect();
        qui(|q| {
            let e = q.led.entry(p.name.clone()).or_default();
            if e.0 != p.giro || e.1.len() != ora.len() { *e = (p.giro, vec![None; ora.len()]); }
            let v: Vec<Vec<u8>> = ora.iter().zip(&e.1).filter(|(a, b)| a != b).filter_map(|(a, _)| a.map(|x| x.to_vec())).collect();
            e.1 = ora;
            if !v.is_empty() { let _ = q.tx.send(Cmd::Led(p.name.clone(), v)); }
        });
    }
}
