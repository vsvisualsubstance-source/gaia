//! Audio della Regia Standalone nel motore (10/12/2026, docs/regia-standalone.md, fase 2):
//! cue audio della scaletta (audioGo / audioCueTick della v8) e tracce audio della timeline
//! (tlAudio). L'audio dei video dei canali segue il mix in `audio_gains` (engine.rs).
//!
//! Cue audio ("a:<percorso>"): parte dal suo inizio, entra in `fi` fino al suo volume (0..2),
//! "sfuma gli altri" (`xo`) agisce sugli altri cue audio, "a nero" (mode black) porta giu' i canali;
//! al termine: ripeti (tra inizio e fine), sfuma (in `fo`), segue il prossimo, ferma. Pausa della
//! scaletta = pausa anche dell'audio. Sfuma tutto a nero e `audio.stop` li portano a zero.
//! In show i cue audio e le tracce vanno alla Console solo se accesi dalla Regia (`aout` con `con`);
//! da spenti un cue audio non fa niente (avanza solo lo standby).

use super::*;
use crate::aplayer::APlayer;

pub struct AFade {
    from: f64,
    to: f64,
    t0: f64,
    d: f64,
    kill: bool,
}

pub struct AVoice {
    pub k: usize,
    q: Cue,
    p: APlayer,
    pub pos: f64,
    pub lv: f64,
    fade: Option<AFade>,
    ending: bool,
    next_fired: bool,
}

#[derive(Default)]
pub struct AudioShow {
    pub aq: Vec<AVoice>,
    pub paused: bool,
    /// tracce audio della timeline: un lettore per file
    tl: Vec<APlayer>,
}

fn path_of(src: &str) -> &str { src.strip_prefix("a:").unwrap_or(src) }

impl Engine {
    fn afade(&self, v: &mut AVoice, to: f64, d: f64, kill: bool) {
        v.fade = Some(AFade { from: v.lv, to, t0: self.now, d: d.max(0.0), kill });
    }

    /// GO su un cue audio
    pub(super) fn audio_go(&mut self, k: usize, q: &Cue) -> Result<(), String> {
        self.sb = k + 1;
        self.dirty = true;
        let Some(p) = APlayer::open(path_of(&q.src)) else { return Ok(()) };
        if self.au.paused { self.au_pause(false); }
        let now = self.now;
        if q.xo >= 0.0 {
            for v in &mut self.au.aq {
                v.fade = Some(AFade { from: v.lv, to: 0.0, t0: now, d: q.xo.max(0.0), kill: true });
            }
        }
        // lo stesso file suonato da un altro cue: si ferma (un file, una voce, come nella v8)
        self.au.aq.retain(|v| v.p.path != p.path && v.k != k);
        if q.raw["mode"] == "black" {
            let d = q.fi.max(0.05);
            for j in 0..self.chans.len() { self.fade_to(j, 0.0, d); }
            for c in &mut self.chans { if c.kind() == Kind::File { c.paused = false; } }
            self.live = None;
        }
        let vol = q.raw["vol"].as_f64().unwrap_or(1.0).clamp(0.0, 2.0);
        let mut v = AVoice { k, q: q.clone(), p, pos: q.inn, lv: 0.0, fade: None, ending: false, next_fired: false };
        if q.fi > 0.0 { self.afade(&mut v, vol, q.fi, false); } else { v.lv = vol; }
        self.au.aq.push(v);
        Ok(())
    }

    /// pausa dell'audio dei cue (insieme alla pausa della scaletta)
    pub(super) fn au_pause(&mut self, p: bool) {
        if p == self.au.paused { return; }
        self.au.paused = p;
        // le dissolvenze ripartono da dove erano
        let now = self.now;
        for v in &mut self.au.aq {
            if let Some(f) = &mut v.fade { if !p { f.from = v.lv; f.t0 = now; } }
        }
    }

    /// tutti i cue audio a zero in `d` secondi
    pub(super) fn au_fade_all(&mut self, d: f64) {
        let now = self.now;
        for v in &mut self.au.aq { v.fade = Some(AFade { from: v.lv, to: 0.0, t0: now, d: d.max(0.0), kill: true }); }
    }

    /// un passo dei cue audio: dissolvenze, fine, loop, segue
    pub(super) fn acue_tick(&mut self, dt: f64, loads: &mut Vec<Load>) {
        let now = self.now;
        let paused = self.au.paused;
        let mut go_next = false;
        let g = if self.blackout { 0.0 } else { self.master.clamp(0.0, 1.0) };
        self.au.aq.retain_mut(|v| {
            if let Some(f) = &v.fade {
                if !paused {
                    let u = if f.d > 0.0 { (now - f.t0) / f.d } else { 1.0 };
                    if u >= 1.0 {
                        v.lv = f.to;
                        let kill = f.kill;
                        v.fade = None;
                        if kill { return false; }
                    } else {
                        v.lv = f.from + (f.to - f.from) * u.max(0.0);
                    }
                }
            }
            if !paused {
                v.pos += dt;
                let q = &v.q;
                let a = q.inn;
                let fd = v.p.duration();
                let b = if q.out > a { q.out } else if fd > 0.0 { fd } else { f64::INFINITY };
                let dur = if q.dur > 0.0 { q.dur } else if b.is_finite() { b - a } else { 0.0 };
                let el = v.pos - a;
                let rem = if dur > 0.0 { dur - el } else { f64::INFINITY };
                if q.end == "loop" {
                    if b.is_finite() && v.pos >= b - 0.04 { v.pos = a; }
                } else {
                    if q.end == "out" && !v.ending && rem <= q.fo {
                        v.ending = true;
                        v.fade = Some(AFade { from: v.lv, to: 0.0, t0: now, d: rem.max(0.05), kill: true });
                    }
                    if q.end == "next" && !v.next_fired && rem <= 0.04 {
                        v.next_fired = true;
                        go_next = true;
                    }
                    if dur > 0.0 && el >= dur - 0.02 && !v.fade.as_ref().is_some_and(|f| f.kill) { return false; }
                }
                if let Some(e) = v.p.error() {
                    // l'errore resta visibile qualche secondo nello stato, poi la voce se ne va
                    if !v.ending { eprintln!("cue audio {}: {e}", v.p.path); v.ending = true; v.lv = 0.0; v.fade = None; v.pos = a; }
                    if v.pos - a > 4.0 { return false; }
                }
            }
            v.p.feed.set_clock(v.pos, 1.0, paused);
            v.p.feed.set_gain((v.lv * g) as f32);
            true
        });
        if go_next && self.sb < self.cues.len() {
            let _ = self.go(self.sb, loads);
        }
    }

    /// tracce audio della timeline (tlAudio della v8): il file giusto al punto giusto, col suo inviluppo
    pub(super) fn vtl_audio(&mut self, act: Vec<(String, f64, f64)>, playing: bool) {
        let g = if self.blackout { 0.0 } else { self.master.clamp(0.0, 1.0) };
        let want: Vec<String> = self.vtl.audio_paths();
        // lettori dei file che non sono piu' nella timeline: via
        self.au.tl.retain(|p| want.contains(&p.path) && crate::audio::tracks_on());
        for (path, tg, gain) in &act {
            if !self.au.tl.iter().any(|p| &p.path == path) {
                if let Some(p) = APlayer::open(path) { self.au.tl.push(p); }
            }
            if let Some(p) = self.au.tl.iter().find(|p| &p.path == path) {
                p.feed.set_clock(*tg, 1.0, !playing);
                p.feed.set_gain((gain * g) as f32);
            }
        }
        for p in &self.au.tl {
            if !act.iter().any(|a| a.0 == p.path) {
                p.feed.set_gain(0.0);
                if let (Some(t), ..) = p.feed.timing() { p.feed.set_clock(t, 1.0, true); }
            }
        }
    }

    /// nessun lettore della timeline acceso
    pub(super) fn au_tl_idle(&self) -> bool { self.au.tl.is_empty() }

    /// durata del cue audio k che suona (dur del cue, inizio/fine nel file, durata del file)
    pub(super) fn au_span(&self, k: usize) -> Option<f64> {
        let v = self.au.aq.iter().find(|v| v.k == k)?;
        let q = &v.q;
        if q.out > q.inn { return Some(q.out - q.inn); }
        let d = v.p.duration();
        (d > 0.0).then(|| (d - q.inn).max(0.0))
    }

    pub(super) fn au_state(&self) -> Value {
        json!({
            "paused": self.au.paused,
            "aq": self.au.aq.iter().map(|v| json!({ "k": v.k, "name": if v.q.name.is_empty() { std::path::Path::new(&v.p.path).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() } else { v.q.name.clone() }, "pos": (v.pos * 10.0).round() / 10.0, "dur": (v.p.duration() * 10.0).round() / 10.0,
                                                   "lv": (v.lv * 100.0).round() / 100.0, "err": v.p.error() })).collect::<Vec<_>>(),
            "out": crate::audio::local_state(),
            "con": crate::audio::console_state(),
            "durs": crate::aplayer::probes(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cue_audio_senza_uscita_locale_avanza_solo() {
        let mut e = Engine::new(std::path::PathBuf::from("."), 2);
        e.handle(&json!({ "cmd": "model.set", "model": { "cues": [{ "src": "a:C:/non/esiste.wav", "fi": 1 }, { "src": "plasma" }], "sb": 0 } })).unwrap();
        e.handle(&json!({ "cmd": "cue.go" })).unwrap();
        assert_eq!(e.sb, 1);
        assert!(e.au.aq.is_empty() && e.live.is_none());
        assert!(e.handle(&json!({ "cmd": "cue.pause" })).is_err());
        e.handle(&json!({ "cmd": "audio.stop", "t": 1 })).unwrap();
        assert_eq!(e.state()["au"]["aq"].as_array().unwrap().len(), 0);
    }
}
