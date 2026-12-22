//! Motori dello show eseguiti dall'app Show (fase 2, docs/show-nativo.md): VIDEO MOTORE, PatchDeck,
//! LASER, TESTE, AUDIO. Qui solo il coordinamento: a ogni giro le tracce dello show caricato ai
//! motori, e ogni 3 s il permesso al bridge (`/api/show/run/native`, 10 s: se l'app si ferma il
//! bridge riprende da solo). Niente interfaccia: lo stato lo legge `view::engines_text`.

pub mod audio;
pub mod engine_video;
pub mod heads;
pub mod laser;
pub mod patchdeck;

use gaia_link::link::Link;
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// tracce che i motori di qui sanno eseguire
pub const KEYS: [&str; 5] = ["engineVideoTimeline", "videoTimeline", "laserTimeline", "headTimeline", "audioTimeline"];

/// vtl.follow per il motore (offset 0: il tempo della Regia e' quello dello show).
fn follow_cmd(on: bool) -> String {
    json!({ "cmd": "vtl.follow", "on": on, "offset": 0 }).to_string()
}

/// dove sono i motori e i dispositivi (argomenti dell'app)
pub struct Opts {
    pub engine_url: String,
    pub patchdeck: String,
    pub laser: String,
    pub osc_port: u16,
    pub audio_url: String,
    pub audio_cache: PathBuf,
}

/// stato da mostrare: copia, senza riferimenti ai motori
#[derive(Clone, Default)]
pub struct Status {
    /// c'e' uno show caricato nel bridge
    pub has_run: bool,
    /// motori accesi qui (APP SHOW) o lasciati al bridge
    pub on: bool,
    /// il bridge ha confermato la pausa sulle tracce
    pub lease_ok: bool,
    pub video: engine_video::Status,
    pub pd: patchdeck::Status,
    pub laser: laser::Status,
    pub heads: heads::Status,
    pub audio: audio::Status,
    /// montaggio della Regia: nello show caricato, comandi mandati e stato del motore
    pub regia: Option<engine_video::Status>,
    pub regia_on: bool,
}

pub struct Engines {
    ev: engine_video::EngineVideo,
    pd: patchdeck::PatchDeck,
    lz: laser::Laser,
    hd: heads::Heads,
    au: audio::Audio,
    /// montaggio della Regia (12/12): un collegamento carica il set nel motore, l'altro accende e
    /// spegne vtl.follow (LIVE / TIMELINE senza rimandare i canali)
    rg: engine_video::EngineVideo,
    rf: engine_video::EngineVideo,
    rg_has: bool,
    rg_on: bool,
    /// ultima volta che si e' rimesso vtl.follow (il motore aveva l'altro valore)
    rf_fix: Option<Instant>,
    /// spenti: le tracce le esegue il bridge
    off: bool,
    lease_at: Option<Instant>,
    lease_ok: bool,
    lease_rx: Option<mpsc::Receiver<bool>>,
    rev: u64,
    was_off: bool,
    has_run: bool,
}

impl Engines {
    pub fn start(o: Opts, off: bool) -> Engines {
        Engines {
            rg: engine_video::EngineVideo::start(o.engine_url.clone()),
            rf: engine_video::EngineVideo::start(o.engine_url.clone()),
            rg_has: false,
            rg_on: false,
            rf_fix: None,
            ev: engine_video::EngineVideo::start(o.engine_url),
            pd: patchdeck::PatchDeck::new(o.patchdeck),
            lz: laser::Laser::new(o.laser),
            hd: heads::Heads::new(o.osc_port),
            au: audio::Audio::start(o.audio_url, o.audio_cache),
            off,
            lease_at: None,
            lease_ok: false,
            lease_rx: None,
            rev: 0,
            was_off: false,
            has_run: false,
        }
    }

    /// APP SHOW <-> BRIDGE; il bridge si avvisa subito
    pub fn toggle(&mut self) {
        self.off = !self.off;
        self.lease_at = None;
    }

    /// a ogni giro dell'app (30 al secondo)
    pub fn tick(&mut self, l: &Arc<Link>) {
        // dallo show caricato solo la traccia, e solo quando cambia (lo show e' di qualche MB)
        let (has_run, rev) = {
            let sh = l.sh.lock().unwrap();
            (sh.run.is_some(), sh.layout_rev)
        };
        self.has_run = has_run;
        let on = !self.off && has_run;
        let doc = |k: &str| l.sh.lock().unwrap().run.as_ref().map(|r| r[k].clone()).unwrap_or_default();
        if on && (self.rev != rev || self.was_off) {
            self.ev.set(&doc("engineVideoTimeline"));
            self.regia(&doc("regiaSet"), doc("regiaTimeline")["active"] == true);
        }
        // 22/12: LIVE / TIMELINE lo decide lo show (regiaTimeline.active). Se il motore ha l'altro
        // valore (la Regia che carica un set manda vtl.stop, che spegne follow) si rimette
        if on && self.rg_has {
            let f = self.rf.status.lock().unwrap().follow;
            if f.is_some_and(|f| f != self.rg_on) && self.rf_fix.is_none_or(|t| t.elapsed() >= Duration::from_secs(2)) {
                self.rf_fix = Some(Instant::now());
                self.rf.resend();
            }
        }
        if !on && self.rg_on {
            // l'app non esegue piu' lo show: la timeline della Regia torna al banco (LIVE)
            self.rf.send_raw(follow_cmd(false));
            self.rg_on = false;
        }
        if on {
            // PatchDeck segue l'orologio: a ogni giro, con la traccia presa una volta per giro
            self.pd.tick(l, &doc("videoTimeline"));
            self.lz.tick(l);
            self.hd.tick(l);
            self.au.tick(l);
        } else {
            self.pd.release();
            self.lz.release();
            self.hd.release();
            self.au.release();
        }
        self.rev = rev;
        self.was_off = !on;
        self.lease(l, on);
    }

    /// montaggio della Regia dello show caricato: il set al motore quando cambia, poi segue o no
    /// l'orologio dello show. Senza montaggio non si manda niente (la Regia resta di chi la usa)
    fn regia(&mut self, set: &serde_json::Value, active: bool) {
        self.rg_has = set.is_object();
        if !self.rg_has {
            if self.rg_on {
                self.rf.send_raw(follow_cmd(false));
                self.rg_on = false;
            }
            return;
        }
        let m: Vec<String> = gaia_link::regia::engine_commands(set).iter().map(|c| c.to_string()).collect();
        self.rg.send_raw(m.join("\n"));
        self.rf.send_raw(follow_cmd(active));
        self.rg_on = active;
    }

    /// permesso al bridge ogni 3 s (in un thread: il bridge puo' metterci)
    fn lease(&mut self, l: &Arc<Link>, on: bool) {
        if let Some(ok) = self.lease_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.lease_ok = ok;
            self.lease_rx = None;
        }
        let due = self.lease_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(3));
        if due && self.lease_rx.is_none() && (self.has_run || self.lease_ok) {
            self.lease_at = Some(Instant::now());
            let keys: Vec<&str> = if on { KEYS.to_vec() } else { Vec::new() };
            let (tx, rx) = mpsc::channel();
            self.lease_rx = Some(rx);
            let l = l.clone();
            std::thread::spawn(move || {
                let r = l.json("/api/show/run/native", Some(&json!({ "keys": keys, "ttl": 10 })), 3);
                let _ = tx.send(r.is_some_and(|v| v["ok"] == true) && !keys.is_empty());
            });
        }
    }

    pub fn status(&self) -> Status {
        Status {
            has_run: self.has_run,
            on: !self.off,
            lease_ok: self.lease_ok,
            video: self.ev.status.lock().unwrap().clone(),
            pd: self.pd.status.clone(),
            laser: self.lz.status.clone(),
            heads: self.hd.status.clone(),
            audio: self.au.status.clone(),
            regia: self.rg_has.then(|| {
                let mut s = self.rg.status.lock().unwrap().clone();
                s.follow = self.rf.status.lock().unwrap().follow;
                s
            }),
            regia_on: self.rg_on,
        }
    }
}
