//! MANO MIA e PANIC nell'app Show (29/12/2026, docs/mano-mia.md). Li esegue il bridge
//! (plancia/mano-mia.js), un posto solo per Plancia, app Show e pad MIDI. In piu' qui:
//!   - il nero del PANIC parte anche DIRETTO (laser, luci, PatchDeck, motore video) senza aspettare
//!     il bridge: mandarlo due volte non fa danno;
//!   - se il bridge non risponde le tracce si fermano qui, e appena torna glielo si dice.

use crate::{AppWindow, state};
use gaia_link::link::Link;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// tracce che il PANIC porta in LIVE: tutte tranne la musica (come DA_PANIC nel bridge)
const PANIC: [&str; 5] = ["headTimeline", "laserTimeline", "regiaTimeline", "videoTimeline", "gaiaTimeline"];
const TUTTE: [&str; 6] = ["headTimeline", "laserTimeline", "regiaTimeline", "videoTimeline", "gaiaTimeline", "audioTimeline"];

/// dispositivi del PANIC diretto (argomenti dell'app)
pub struct Dove {
    pub engine_url: String,
    pub patchdeck: String,
    pub laser: String,
    pub osc_port: u16,
}
pub static DOVE: OnceLock<Dove> = OnceLock::new();

/// quello fatto qui senza il bridge
#[derive(Default)]
struct Locale {
    /// tracce fermate qui, da riaccendere con RIPRENDI
    prese: Vec<String>,
    luci: bool,
    /// deck di PatchDeck accesi prima del nero
    deck: Vec<String>,
    /// richiesta che il bridge non ha ricevuto: (percorso, corpo)
    manca: Option<(&'static str, Value)>,
    ultimo: Option<Instant>,
}
static LOC: Mutex<Option<Locale>> = Mutex::new(None);

fn loc<R>(f: impl FnOnce(&mut Locale) -> R) -> R {
    f(LOC.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default))
}

/// nello show tenuto qui queste tracce passano a LIVE (o tornano a TIMELINE); ritorna quelle cambiate
pub fn attiva(run: &mut Value, keys: &[&str], on: bool) -> Vec<String> {
    let mut out = Vec::new();
    for k in keys {
        if run[*k].is_object() && run[*k]["active"].as_bool().unwrap_or(false) != on {
            run[*k]["active"] = json!(on);
            out.push(k.to_string());
        }
    }
    out
}

/// testi dei due pulsanti: (mano presa, testo, PANIC acceso, com'e' andata)
pub fn testi(m: &Value) -> (bool, String, bool, String) {
    let nome = |k: &str| match k { "luci" => "luci", "laser" => "laser", "video" => "video", "audio" => "musica", "gaia" => "voce", _ => "" };
    let r: Vec<&str> = ["luci", "laser", "video", "audio", "gaia"].into_iter().filter(|k| m["mano"][*k].is_object()).collect();
    let mano = if r.len() == 5 { "tutto in mano tua".into() } else { r.iter().map(|k| nome(k)).collect::<Vec<_>>().join(", ") };
    let e = &m["panic"]["esito"];
    let male: Vec<String> = [("luci", "luci"), ("laser", "laser"), ("video", "video"), ("patchdeck", "PatchDeck")]
        .into_iter()
        .filter_map(|(k, n)| match e[k].as_str() {
            Some("acceso") => Some(format!("{n} ANCORA ACCESO")),
            Some("assente") => Some(format!("{n} non risponde")),
            Some("attesa") => Some(format!("{n}: attendo")),
            _ => None,
        })
        .collect();
    let esito = if male.is_empty() { "tutto nero".into() } else { male.join(" · ") };
    (!r.is_empty(), mano, m["panic"].is_object(), if m["panic"].is_object() { esito } else { String::new() })
}

/// nero (o via il nero) senza passare dal bridge
fn nero(l: &Arc<Link>, on: bool) {
    let Some(d) = DOVE.get() else { return };
    let _ = l.td_set("dmx_blackout", on);
    if on {
        l.publish(&format!("gaia/device/{}/command", d.laser), &json!({ "action": "blackout" }));
        for x in ["deck_a", "deck_b"] {
            l.publish(&format!("gaia/device/{}/command", d.patchdeck), &json!({ "action": "disable", "service": x }));
        }
    }
    let ip = l.sh.lock().unwrap().dmx().map(|(_, t)| t.ip.clone()).unwrap_or_default();
    let port = d.osc_port;
    std::thread::spawn(move || {
        let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0") else { return };
        if ip.is_empty() {
            return;
        }
        // questa macchina: 127.0.0.1 (come dmx-master.js)
        let to = if std::net::UdpSocket::bind((ip.as_str(), 0)).is_ok() { "127.0.0.1".to_string() } else { ip };
        let _ = s.send_to(&crate::engines::heads::osc_packet("/dmx/blackout", &[if on { 1.0 } else { 0.0 }]), (to.as_str(), port));
    });
    video(json!({ "cmd": "blackout", "on": on }));
}

/// un comando al motore video, con un collegamento suo
fn video(cmd: Value) {
    let Some(d) = DOVE.get() else { return };
    let url = d.engine_url.clone();
    std::thread::spawn(move || {
        if let Some(mut w) = gaia_link::link::ws_connect(&url) {
            let _ = w.send(tungstenite::Message::text(cmd.to_string()));
            let _ = w.close(None);
            // si legge fino alla chiusura: cosi' il comando arriva prima che cada il collegamento
            let _ = w.get_mut().set_read_timeout(Some(Duration::from_millis(500)));
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(500) && w.read().is_ok() {}
        }
    });
}

/// la richiesta al bridge in un thread; se non risponde si fa qui
fn chiedi(ui: &AppWindow, l: &Arc<Link>, path: &'static str, body: Value) {
    let (w, l) = (slint::ComponentHandle::as_weak(ui), l.clone());
    std::thread::spawn(move || {
        let r = l.json(path, Some(&body), 2);
        let detto = match r {
            Some(v) if v["ok"] == true => {
                loc(|x| { x.manca = None; x.prese.clear(); x.luci = false; x.deck.clear(); });
                l.sh.lock().unwrap().mano = v["stato"].clone();
                v["note"].as_array().map(|a| a.iter().filter_map(|n| n.as_str()).collect::<Vec<_>>().join(" · ")).unwrap_or_default()
            }
            // risposta negativa, non un bridge muto: si dice e basta
            Some(v) if v["error"].is_string() && v["error"] != "non trovato" => v["error"].as_str().unwrap_or("").to_string(),
            _ => senza_bridge(&l, path, body),
        };
        let _ = slint::invoke_from_event_loop(move || {
            if w.upgrade().is_some() && !detto.is_empty() {
                state::say(detto);
            }
        });
    });
}

/// il bridge non c'e': le tracce dello show si fermano (o ripartono) in questa app
fn senza_bridge(l: &Arc<Link>, path: &'static str, body: Value) -> String {
    let (panic, on) = (path.ends_with("panic"), body["on"].as_bool().unwrap_or(true));
    if on {
        let luci = l.sh.lock().unwrap().td_service("show_active");
        let _ = l.td_set("show_active", false);
        {
            let mut sh = l.sh.lock().unwrap();
            let prese = sh.run.as_mut().map(|r| attiva(r, if panic { &PANIC } else { &TUTTE }, false)).unwrap_or_default();
            sh.layout_rev += 1;
            let rep = |musica: bool| ["luci", "laser", "video", "gaia", "audio"].into_iter().filter(|k| musica || *k != "audio").map(|k| (k.to_string(), json!({}))).collect::<serde_json::Map<_, _>>();
            sh.mano = json!({ "mano": rep(!panic), "panic": if panic { json!({ "esito": {} }) } else { sh.mano["panic"].clone() } });
            loc(|x| { x.prese.extend(prese); x.luci |= luci == Some(true); 
                // com'era prima: il bridge, quando torna, vede gia' tutto spento
                let mut body = body;
                if !body["prima"].is_object() {
                    body["prima"] = json!({ "luci": x.luci, "deck": x.deck });
                }
                x.manca = Some((path, body));
                x.ultimo = Some(Instant::now());
            });
        }
        video(json!({ "cmd": "vtl.follow", "on": false }));
        return "Plancia non raggiungibile: fatto direttamente da qui".into();
    }
    if panic {
        let mut sh = l.sh.lock().unwrap();
        sh.mano["panic"] = Value::Null;
        let deck = loc(|x| { x.manca = Some((path, body)); std::mem::take(&mut x.deck) });
        drop(sh);
        if let Some(d) = DOVE.get() {
            for x in deck {
                l.publish(&format!("gaia/device/{}/command", d.patchdeck), &json!({ "action": "enable", "service": format!("deck_{x}") }));
            }
        }
        return "Plancia non raggiungibile: nero tolto da qui".into();
    }
    let (prese, luci) = loc(|x| { x.manca = Some((path, body)); (std::mem::take(&mut x.prese), std::mem::take(&mut x.luci)) });
    if luci {
        let _ = l.td_set("show_active", true);
    }
    let mut sh = l.sh.lock().unwrap();
    let k: Vec<&str> = prese.iter().map(String::as_str).collect();
    if let Some(r) = sh.run.as_mut() {
        attiva(r, &k, true);
    }
    sh.layout_rev += 1;
    sh.mano["mano"] = json!({});
    "Plancia non raggiungibile: tracce riprese da qui".into()
}

pub fn wire(ui: &AppWindow, link: &Arc<Link>) {
    let w = slint::ComponentHandle::as_weak(ui);
    let con = |f: fn(&AppWindow, &Arc<Link>)| {
        let (w, l) = (w.clone(), link.clone());
        move || if let Some(ui) = w.upgrade() { f(&ui, &l) }
    };
    ui.on_mano_mia(con(|ui, l| chiedi(ui, l, "/api/show/mano", json!({ "on": true, "da": "app Show" }))));
    ui.on_mano_riprendi(con(|ui, l| chiedi(ui, l, "/api/show/mano", json!({ "on": false, "da": "app Show" }))));
    ui.on_panic(con(|ui, l| {
        let deck = DOVE.get().and_then(|d| l.sh.lock().unwrap().pd_deck.get(&d.patchdeck).cloned()).unwrap_or_default();
        loc(|x| if !deck.is_empty() { x.deck = deck; });
        nero(l, true);
        chiedi(ui, l, "/api/show/panic", json!({ "da": "app Show" }));
    }));
    ui.on_panic_togli(con(|ui, l| {
        nero(l, false);
        chiedi(ui, l, "/api/show/panic", json!({ "on": false, "da": "app Show" }));
    }));
}

/// a ogni giro: pulsanti, e il bridge tornato viene a sapere cosa si e' fatto senza di lui
pub fn tick(ui: &AppWindow, l: &Arc<Link>) {
    let (m, bridge) = { let sh = l.sh.lock().unwrap(); (testi(&sh.mano), sh.bridge_ok) };
    ui.set_mano_on(m.0);
    ui.set_mano_text(m.1.into());
    ui.set_panic_on(m.2);
    ui.set_panic_text(m.3.into());
    let dillo = loc(|x| {
        let ora = bridge && x.manca.is_some() && x.ultimo.is_none_or(|t| t.elapsed() > Duration::from_secs(2));
        if ora { x.ultimo = Some(Instant::now()); }
        if ora { x.manca.clone() } else { None }
    });
    if let Some((path, body)) = dillo {
        chiedi(ui, l, path, body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracce_in_live_solo_quelle_che_seguivano() {
        let mut run = json!({ "laserTimeline": { "active": true, "cues": [1] }, "videoTimeline": { "active": false }, "audioTimeline": { "active": true } });
        let p = attiva(&mut run, &PANIC, false);
        assert_eq!(p, vec!["laserTimeline"]);
        assert_eq!(run["audioTimeline"]["active"], true); // la musica continua
        assert_eq!(run["laserTimeline"]["cues"], json!([1]));
        assert!(run.get("headTimeline").is_none_or(|x| x.is_null()));
        let k: Vec<&str> = p.iter().map(String::as_str).collect();
        attiva(&mut run, &k, true);
        assert_eq!(run["laserTimeline"]["active"], true);
        assert_eq!(run["videoTimeline"]["active"], false);
    }

    #[test]
    fn testi_dei_pulsanti() {
        assert_eq!(testi(&Value::Null), (false, String::new(), false, String::new()));
        let m = json!({ "mano": { "video": {}, "luci": {} }, "panic": { "esito": { "luci": "nero", "laser": "nero", "video": "assente", "patchdeck": "acceso" } } });
        assert_eq!(testi(&m), (true, "luci, video".into(), true, "video non risponde · PatchDeck ANCORA ACCESO".into()));
    }
}
