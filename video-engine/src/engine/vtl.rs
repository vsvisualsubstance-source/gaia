//! Timeline della Regia v8 eseguita dal motore (Regia Standalone, 10/12/2026).
//!
//! Diversa dalla timeline del bridge (`tl.set`, clip in canali a parte seguendo l'orologio dello
//! show): qui, come nella v8, ogni traccia clip comanda il suo canale (sorgente, posizione nel file,
//! inviluppo del clip), le corsie di automazione scrivono crossfader, master e
//! parametri dei canali, la traccia cue richiama le scene. Il trasporto e' del motore: play,
//! pausa, stop (restituisce il banco), posizione, loop tra la e lb.
//!
//! Traccia "Nero" (`type: "black"`, 11/12/2026, solo Regia Standalone): blocchi con entrata e
//! uscita che portano a nero tutta l'uscita video (master), qualunque cosa facciano i canali; per
//! i tratti di sola musica. L'audio non lo tocca.
//!
//! Chi comanda (11/12/2026, diverso dalla v8 dove l'inviluppo moltiplicava il fader): il canale
//! con clip e' della timeline e si vede secondo il clip, il fader non conta (conta, fader x clip,
//! solo se una corsia d'automazione muove quel fader). I canali senza clip restano al banco. PLAY
//! chiude il cue in onda della scaletta senza sfumarlo; un GO della scaletta ferma la timeline;
//! STOP lascia ogni fader al livello che si vedeva, cosi' niente salta.
//!
//! Clip video: `audio: false` toglie l'audio del video, `ar: false` l'audioreattivita' del canale
//! mentre il clip e' in onda (Chan::clip_mute / clip_aud_off).
//!
//! Look della clip (29/12/2026): `look: {id, nome, k, v}`, k = parametri del generatore ("lava", "tes"...), v = i
//! valori. Si applicano una volta, quando la clip entra (un ritocco a mano resta fino alla clip dopo). Il canale
//! ritrova i suoi valori alla prima clip senza look; e' quelli che si salvano, non quelli della clip.
//!
//! Comandi: `vtl.set {tl}` (oggetto `tl` della v8, sorgenti gia' risolte), `vtl.play` (play/pausa),
//! `vtl.stop`, `vtl.seek {t}`, `vtl.follow {on, offset}`. Stato: `vtl {t, playing, armed, dur, follow, offset}`.
//!
//! Orologio dello show (12/12/2026, punto d'unione Plancia / Show / Regia): con `vtl.follow` la
//! timeline non ha piu' il suo trasporto, segue l'orologio dello show come le altre tracce. Si arma
//! quando l'orologio suona; uno STOP dello show (fermo a 0 dopo aver suonato) restituisce il banco.
//! Le scene della traccia cue partono solo andando avanti senza salti (> 1 s = salto: nessuna).

use super::*;
use std::sync::Arc;

/// parametri del generatore portati dalla clip
#[derive(Debug, PartialEq)]
pub struct Look { pub nome: String, pub k: String, pub v: Value }

fn look(it: &Value) -> Option<Arc<Look>> {
    let l = &it["look"];
    let k = l["k"].as_str()?;
    if !l["v"].is_object() { return None; }
    parte(&ChanCfg::default(), k)?;
    Some(Arc::new(Look { nome: l["nome"].as_str().unwrap_or("").into(), k: k.into(), v: json!({ k: l["v"] }) }))
}

#[derive(Clone, Debug, Default)]
pub struct VItem {
    pub t: f64,
    pub d: f64,
    pub fi: f64,
    pub fo: f64,
    pub op: f64,
    pub inn: f64,
    pub src: String,
    pub txt: Option<Value>,
    pub vol: f64,
    /// audio del video (clip video; di base si')
    pub audio: bool,
    /// audioreattivita' del canale (clip video; di base si')
    pub ar: bool,
    /// FX audio della clip al posto di quelli del canale (campo "aud")
    pub aud: Option<Aud>,
    pub look: Option<Arc<Look>>,
}

#[derive(Clone, Debug)]
pub enum VTrack {
    Clip { ch: usize, mute: bool, items: Vec<VItem> },
    Auto { path: String, mode: String, mute: bool, keys: Vec<(f64, f64)> },
    Cue { mute: bool, items: Vec<(f64, usize, f64)> },
    /// traccia audio: items con src "a:<percorso>" e vol (suona con l'uscita audio locale)
    Audio { mute: bool, items: Vec<VItem> },
    /// traccia Nero: items senza sorgente, il loro inviluppo porta l'uscita a nero
    Black { mute: bool, items: Vec<VItem> },
}

#[derive(Debug, Default)]
pub struct Vtl {
    pub dur: f64,
    pub looping: bool,
    pub la: f64,
    pub lb: f64,
    pub tracks: Vec<VTrack>,
    pub t: f64,
    pub playing: bool,
    pub armed: bool,
    /// quanto nero mette la traccia Nero adesso (0..1): moltiplica il master del compositore
    pub black: f64,
    /// segue l'orologio dello show (Gaia Show, 12/12/2026): tempo = orologio - offset, play/pausa
    /// dall'orologio; i comandi di trasporto della Regia non valgono. Lo spegne STOP (anche il GO
    /// della scaletta e il panico): il banco torna manuale (LIVE)
    pub follow: bool,
    pub offset: f64,
}

fn num(v: &Value, k: &str, d: f64) -> f64 { v[k].as_f64().filter(|x| x.is_finite()).unwrap_or(d) }

impl Vtl {
    pub fn from_json(&mut self, v: &Value) {
        self.dur = num(v, "dur", 60.0).clamp(1.0, 36000.0);
        self.looping = v["loop"].as_bool().unwrap_or(false);
        self.la = num(v, "la", 0.0).max(0.0);
        self.lb = num(v, "lb", 0.0).max(0.0);
        self.tracks = v["tracks"].as_array().map(|a| a.iter().filter_map(track).collect()).unwrap_or_default();
        self.t = self.t.clamp(0.0, self.dur);
    }

    /// file delle tracce audio
    pub fn audio_paths(&self) -> Vec<String> {
        let mut v = Vec::new();
        for tr in &self.tracks {
            if let VTrack::Audio { items, .. } = tr {
                for it in items {
                    let p = it.src.strip_prefix("a:").unwrap_or(&it.src).to_string();
                    if !v.contains(&p) { v.push(p); }
                }
            }
        }
        v
    }

    fn loop_on(&self) -> bool { self.looping && self.lb - self.la > 0.05 }

    /// cue della traccia cue tra a (escluso) e b (compreso): (scena, dissolvenza)
    fn cues_between(&self, a: f64, b: f64) -> Vec<(usize, f64)> {
        let mut r = Vec::new();
        for tr in &self.tracks {
            if let VTrack::Cue { mute: false, items } = tr {
                for &(t, k, f) in items { if t > a && t <= b { r.push((k, f)); } }
            }
        }
        r
    }
}

fn items(v: &Value) -> Vec<VItem> {
    let black = v["type"] == "black";
    v["items"].as_array().map(|a| a.iter().filter_map(|it| {
        let d = num(it, "d", 1.0).max(0.05);
        let fi = num(it, "fi", 0.0).clamp(0.0, d);
        Some(VItem { t: num(it, "t", 0.0).max(0.0), d, fi, fo: num(it, "fo", 0.0).clamp(0.0, d - fi), op: num(it, "op", 1.0).clamp(0.0, 1.0),
                     inn: num(it, "in", 0.0).max(0.0), src: if black { String::new() } else { it["src"].as_str()?.to_string() },
                     txt: it["txt"].is_object().then(|| it["txt"].clone()), vol: num(it, "vol", 1.0).clamp(0.0, 2.0),
                     audio: it["audio"].as_bool() != Some(false), ar: it["ar"].as_bool() != Some(false),
                     aud: clip_aud(it), look: look(it) })
    }).collect()).unwrap_or_default()
}

fn track(v: &Value) -> Option<VTrack> {
    let mute = v["mute"].as_bool().unwrap_or(false);
    match v["type"].as_str()? {
        "clip" => Some(VTrack::Clip { ch: v["ch"].as_u64()? as usize, mute, items: items(v) }),
        "audio" => Some(VTrack::Audio { mute, items: items(v) }),
        "black" => Some(VTrack::Black { mute, items: items(v) }),
        "auto" => {
            let mut keys: Vec<(f64, f64)> = v["keys"].as_array().map(|a| a.iter().filter_map(|k| Some((k["t"].as_f64()?, k["v"].as_f64()?))).collect()).unwrap_or_default();
            keys.sort_by(|a, b| a.0.total_cmp(&b.0));
            Some(VTrack::Auto { path: v["path"].as_str()?.to_string(), mode: v["mode"].as_str().unwrap_or("linear").to_string(), mute, keys })
        }
        "cue" => {
            let items = v["items"].as_array().map(|a| a.iter().map(|c| (num(c, "t", 0.0).max(0.0), num(c, "k", 0.0).round().clamp(0.0, 7.0) as usize, num(c, "f", 0.0).max(0.0))).collect()).unwrap_or_default();
            Some(VTrack::Cue { mute, items })
        }
        _ => None,
    }
}

/// valore di una corsia al tempo t (evalLane della v8)
pub fn eval_lane(mode: &str, keys: &[(f64, f64)], t: f64) -> Option<f64> {
    let (f, l) = (keys.first()?, keys.last()?);
    if t <= f.0 { return Some(f.1); }
    if t >= l.0 { return Some(l.1); }
    let n = keys.iter().position(|k| k.0 >= t)?;
    let (a, b) = (keys[n - 1], keys[n]);
    let u = (t - a.0) / (b.0 - a.0).max(1e-9);
    Some(match mode {
        "step" => a.1,
        "smooth" => a.1 + (b.1 - a.1) * (0.5 - 0.5 * (std::f64::consts::PI * u).cos()),
        _ => a.1 + (b.1 - a.1) * u,
    })
}

/// clip della traccia al tempo t (l'ultimo che copre t, come clipAt della v8)
fn clip_at(items: &[VItem], t: f64) -> Option<&VItem> { items.iter().filter(|it| t >= it.t && t < it.t + it.d).last() }

/// inviluppo del clip (envOf della v8)
fn env_of(it: &VItem, t: f64) -> f64 {
    let a = t - it.t;
    if a < 0.0 || a > it.d { return 0.0; }
    let mut e = it.op;
    if it.fi > 0.0 && a < it.fi { e *= a / it.fi; }
    if it.fo > 0.0 && it.d - a < it.fo { e *= (it.d - a) / it.fo; }
    e
}

impl Engine {
    /// look della clip in onda sul canale: una volta sola, all'ingresso
    fn clip_look(&mut self, i: usize, look: Option<&Arc<Look>>) {
        let c = &mut self.chans[i];
        match look {
            Some(l) => {
                // la Regia rimanda la timeline a ogni tocco: lo stesso look non si riapplica, i ritocchi a mano restano
                if c.look_on.as_ref().is_some_and(|o| Arc::ptr_eq(o, l) || **o == **l) { return; }
                if !c.look_base.contains_key(&l.k) {
                    // con una rampa in corso il canale vale quello dove stava arrivando
                    let mut o = json!({ l.k.as_str(): parte(&c.cfg, &l.k) });
                    c.rampe.arrivi(&c.cfg, &mut o);
                    if !o[&l.k].is_null() { c.look_base.insert(l.k.clone(), o[&l.k].take()); }
                }
                c.rampe.lascia(&l.k);
                // prima i valori del canale: quello che il look non dice non resta dalla clip di prima
                let b = json!({ l.k.as_str(): c.look_base[&l.k] });
                applica_parti(&mut c.cfg, &b);
                applica_parti(&mut c.cfg, &l.v);
                c.look_on = Some(l.clone());
            }
            None => {
                c.look_on = None;
                if c.look_base.is_empty() { return; }
                for k in c.look_base.keys() { c.rampe.lascia(k); }
                let b = json!(std::mem::take(&mut c.look_base));
                applica_parti(&mut c.cfg, &b);
            }
        }
    }

    pub(super) fn vtl_cmd(&mut self, cmd: &str, v: &Value) -> Result<(), String> {
        match cmd {
            "vtl.set" => {
                self.vtl.from_json(&v["tl"]);
                if self.vtl.armed { self.vtl_release(false); } // le tracce cambiate riprendono i canali al prossimo passo
            }
            "vtl.play" | "vtl.seek" if self.vtl.follow && v["internal"].as_bool() != Some(true) => {
                return Err("la timeline segue l'orologio dello show".into());
            }
            "vtl.follow" => {
                let on = v["on"].as_bool().unwrap_or(!self.vtl.follow);
                self.vtl.offset = num(v, "offset", self.vtl.offset);
                if on == self.vtl.follow { return Ok(()); }
                if on {
                    if self.link_on() { self.link_request_stop(); }
                    self.vtl.playing = false;
                    self.vtl.follow = true;
                } else {
                    self.vtl.follow = false;
                    self.vtl.playing = false;
                    if self.vtl.armed { self.vtl.armed = false; self.vtl_release(true); }
                }
            }
            "vtl.play" => {
                let on = v["on"].as_bool().unwrap_or(!self.vtl.playing);
                // Ableton Link (link.rs): PLAY e PAUSA della Regia vanno alla sessione; la partenza
                // con altri aspetta l'inizio di battuta. Non per quelli venuti da Link o interni
                if v["link"].as_bool() != Some(true) && v["internal"].as_bool() != Some(true) && self.link_on() {
                    if on && !self.vtl.playing {
                        if self.link_request_start() { return Ok(()); }
                    } else if !on && (self.vtl.playing || self.link_waiting()) {
                        // anche durante l'attesa della battuta: annulla la partenza
                        self.link_request_stop();
                    }
                }
                if on && !self.vtl.playing {
                    if self.vtl.t >= self.vtl.dur - 0.01 { self.vtl.t = if self.vtl.loop_on() { self.vtl.la } else { 0.0 }; }
                    self.vtl_arm();
                }
                self.vtl.playing = on;
            }
            "vtl.stop" => {
                if v["internal"].as_bool() != Some(true) { self.link_request_stop(); }
                self.vtl.follow = false;
                self.vtl.playing = false;
                self.vtl.armed = false;
                self.vtl.t = if self.vtl.loop_on() { self.vtl.la } else { 0.0 };
                self.vtl_release(true);
            }
            "vtl.seek" => {
                self.vtl.t = num(v, "t", 0.0).clamp(0.0, self.vtl.dur);
                self.vtl.armed = true;
            }
            _ => return Err(format!("comando sconosciuto: {cmd}")),
        }
        Ok(())
    }

    /// la timeline prende i canali. PLAY chiude il cue in onda della scaletta senza sfumarlo: non
    /// conta piu' e non lancia il successivo (l'audio dei cue continua); le scene nel punto di
    /// partenza partono
    fn vtl_arm(&mut self) {
        self.vtl.armed = true;
        if let Some(l) = self.live.take() {
            let c = &mut self.chans[l.ch];
            if c.tl_a.is_none() && c.kind() == Kind::File { c.paused = false; }
            self.dirty = true;
        }
        let t = self.vtl.t;
        for (k, f) in self.vtl.cues_between(t - 1e-4, t) { let _ = self.scene_go(k, f); }
    }

    /// trasporto dall'orologio dello show (vtl.follow)
    fn vtl_follow(&mut self, clock: (f64, bool)) {
        let raw = clock.0 - self.vtl.offset;
        let t = raw.clamp(0.0, self.vtl.dur);
        let (prev, was_playing) = (self.vtl.t, self.vtl.playing);
        self.vtl.playing = clock.1 && raw < self.vtl.dur;
        if self.vtl.armed && !clock.1 && was_playing && raw <= 1e-3 {
            // STOP dello show: il banco torna manuale, i fader restano dove si vedevano
            self.vtl.t = 0.0;
            self.vtl.armed = false;
            self.vtl_release(true);
            return;
        }
        self.vtl.t = t;
        if !self.vtl.armed {
            if clock.1 { self.vtl_arm(); }
            return;
        }
        let step = t - prev;
        if step > 0.0 && step <= 1.0 {
            for (k, f) in self.vtl.cues_between(prev, t) { let _ = self.scene_go(k, f); }
        }
    }

    /// il banco torna libero, video che ripartono. `freeze` (STOP): ogni fader prende il livello che
    /// si vedeva, cosi' niente salta; poi si sfuma a mano o col prossimo GO
    fn vtl_release(&mut self, freeze: bool) {
        self.vtl.black = 0.0;
        for c in &mut self.chans {
            if freeze { c.look_on = None; } // look_base resta: serve alla prossima partenza e al salvataggio
            if c.tl_a.is_some() {
                if freeze {
                    c.cfg.fader = c.level();
                    c.fade = None;
                    self.dirty = true;
                }
                c.tl_a = None;
                c.tl_fader = false;
                c.clip_mute = false;
                c.clip_aud_off = false;
                c.clip_aud = None;
                if c.kind() == Kind::File { c.paused = false; }
            }
        }
    }

    /// un passo della timeline: avanza il trasporto, poi (se armata) comanda canali e parametri
    pub(super) fn vtl_tick(&mut self, dt: f64, clock: (f64, bool), loads: &mut Vec<Load>) {
        if self.vtl.follow {
            self.vtl_follow(clock);
        } else if self.vtl.playing {
            let (mut a, mut b) = (self.vtl.t, self.vtl.t + dt);
            let mut scenes = Vec::new();
            if self.vtl.loop_on() && a < self.vtl.lb && b >= self.vtl.lb {
                scenes.extend(self.vtl.cues_between(a, self.vtl.lb));
                a = self.vtl.la - 1e-6;
                b = self.vtl.la + (b - self.vtl.lb);
            }
            if b >= self.vtl.dur { b = self.vtl.dur; self.vtl.playing = false; }
            scenes.extend(self.vtl.cues_between(a, b));
            self.vtl.t = b;
            for (k, f) in scenes { let _ = self.scene_go(k, f); }
        }
        if !self.vtl.armed {
            self.vtl.black = 0.0;
            if !self.au_tl_idle() { self.vtl_audio(Vec::new(), false); }
            return;
        }
        let t = self.vtl.t;
        let playing = self.vtl.playing;
        let mut act: Vec<(String, f64, f64)> = Vec::new();
        let mut black = 0.0f64;
        let tracks = std::mem::take(&mut self.vtl.tracks);
        // canali con la corsia del fader: li' il fader conta ancora (fader x clip)
        let fader_lanes: Vec<usize> = tracks.iter().filter_map(|tr| match tr {
            VTrack::Auto { path, mute: false, keys, .. } if !keys.is_empty() =>
                path.strip_prefix("ch.").and_then(|r| r.strip_suffix(".fader")).and_then(|n| n.parse().ok()),
            _ => None,
        }).collect();
        for tr in &tracks {
            match tr {
                VTrack::Clip { ch, mute, items } => {
                    let i = *ch;
                    if i >= self.chans.len() { continue; }
                    if *mute || items.is_empty() {
                        let c = &mut self.chans[i];
                        if c.tl_a.is_some() {
                            c.tl_a = None;
                            c.tl_fader = false;
                            c.clip_mute = false;
                            c.clip_aud_off = false;
                            c.clip_aud = None;
                            if c.kind() == Kind::File { c.paused = false; }
                        }
                        continue;
                    }
                    let Some(it) = clip_at(items, t) else {
                        let c = &mut self.chans[i];
                        if c.kind() == Kind::File { c.paused = true; }
                        c.tl_a = Some(0.0);
                        c.tl_fader = fader_lanes.contains(&i);
                        c.clip_mute = false;
                        c.clip_aud_off = false;
                        c.clip_aud = None;
                        continue;
                    };
                    let speed = self.chans[i].cfg.speed.clamp(0.1, 4.0);
                    let tg = it.inn + (t - it.t) * speed;
                    if self.chans[i].cfg.src != it.src {
                        let looping = self.chans[i].cfg.looping;
                        if let Some(l) = self.load_src(i, &it.src, looping, tg) { loads.push(l); }
                    }
                    self.clip_look(i, it.look.as_ref());
                    let c = &mut self.chans[i];
                    if let Some(tx) = &it.txt { c.cfg.txt.apply(tx); }
                    c.tl_a = Some(env_of(it, t));
                    c.tl_fader = fader_lanes.contains(&i);
                    c.clip_mute = !it.audio;
                    c.clip_aud_off = !it.ar;
                    c.clip_aud = it.aud;
                    if c.kind() == Kind::File && !c.loading {
                        let dur = c.player.as_ref().filter(|p| !p.is_still()).map(|p| p.duration).unwrap_or(0.0);
                        if dur > 0.0 {
                            let tg = if c.cfg.looping { tg.rem_euclid(dur) } else { tg.min(dur - 0.05) };
                            let cur = if c.cfg.looping { c.time.rem_euclid(dur) } else { c.time };
                            c.paused = !playing;
                            if (cur - tg).abs() > if playing { 0.3 } else { 0.04 } {
                                c.time = tg;
                                c.current = None;
                            }
                        }
                    } else if c.loading {
                        c.pending_start = tg;
                    }
                }
                VTrack::Auto { path, mode, mute, keys } => {
                    if *mute { continue; }
                    let Some(x) = eval_lane(mode, keys, t) else { continue };
                    self.vtl_set_param(path, x);
                }
                VTrack::Cue { .. } => {}
                VTrack::Black { mute, items } => {
                    if *mute { continue; }
                    for it in items { black = black.max(env_of(it, t)); }
                }
                VTrack::Audio { mute, items } => {
                    if *mute { continue; }
                    let Some(it) = clip_at(items, t) else { continue };
                    let p = it.src.strip_prefix("a:").unwrap_or(&it.src).to_string();
                    if act.iter().any(|a| a.0 == p) { continue; }
                    let env = env_of(&VItem { op: 1.0, ..it.clone() }, t) * it.vol;
                    act.push((p, it.inn + (t - it.t), env));
                }
            }
        }
        self.vtl.tracks = tracks;
        self.vtl.black = black.clamp(0.0, 1.0);
        self.vtl_audio(act, playing);
    }

    /// setP della v8: xf, master, ch.N.fader / speed / hue / fx.<chiave>
    fn vtl_set_param(&mut self, path: &str, x: f64) {
        match path {
            "xf" => { self.xf = clampf(x, 0.0, 1.0); self.xf_fade = None; }
            "master" => { self.master = clampf(x, 0.0, 1.0); self.master_fade = None; }
            p => {
                let mut it = p.splitn(3, '.');
                let (Some("ch"), Some(n), Some(k)) = (it.next(), it.next().and_then(|n| n.parse::<usize>().ok()), it.next()) else { return };
                let Some(c) = self.chans.get_mut(n) else { return };
                match k {
                    "fader" => { c.cfg.fader = clampf(x, 0.0, 1.0); c.fade = None; }
                    "speed" => c.cfg.speed = clampf(x, 0.0, 4.0),
                    "hue" => { c.cfg.hue = x.rem_euclid(360.0); c.cfg.color = hsl(c.cfg.hue, 0.8, 0.5); }
                    k => if let Some(f) = k.strip_prefix("fx.") {
                        let mut m = serde_json::Map::new();
                        m.insert(f.to_string(), json!(x));
                        apply_fx(&mut c.cfg.fx, &m);
                    },
                }
            }
        }
    }

    pub(super) fn vtl_state(&self) -> Value {
        json!({ "t": (self.vtl.t * 1000.0).round() / 1000.0, "playing": self.vtl.playing, "armed": self.vtl.armed, "dur": self.vtl.dur, "link": self.link_state(),
                "follow": self.vtl.follow, "offset": self.vtl.offset,
                "black": (self.vtl.black * 1000.0).round() / 1000.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corsia_morbida_e_gradini() {
        let k = [(0.0, 0.0), (10.0, 1.0)];
        assert_eq!(eval_lane("linear", &k, 5.0), Some(0.5));
        assert!((eval_lane("smooth", &k, 5.0).unwrap() - 0.5).abs() < 1e-9);
        assert!(eval_lane("smooth", &k, 2.0).unwrap() < 0.2);
        assert_eq!(eval_lane("step", &k, 9.0), Some(0.0));
        assert_eq!(eval_lane("linear", &k, 20.0), Some(1.0));
        assert_eq!(eval_lane("linear", &[], 1.0), None);
    }

    #[test]
    fn look_della_clip() {
        let mut e = Engine::new(std::path::PathBuf::from("."), 2);
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "lava", "lava": { "vel": 0.3 } })).unwrap();
        let mio = parte(&e.chans[0].cfg, "lava").unwrap();
        // un parametro numerico qualsiasi, con un valore diverso dal suo
        let cat: Value = serde_json::from_str(include_str!("../../../plancia/catalogo/regia.json")).unwrap();
        let l = |id: &str| { let l = cat["look"].as_array().unwrap().iter().find(|l| l["id"] == id).unwrap(); json!({ "id": id, "nome": l["nome"], "k": l["campo"], "v": l["valori"] }) };
        let ids: Vec<&str> = cat["look"].as_array().unwrap().iter().filter(|l| l["gen"] == "lava").map(|l| l["id"].as_str().unwrap()).skip(1).collect();
        let tl = json!({ "cmd": "vtl.set", "tl": { "dur": 60, "tracks": [{ "type": "clip", "ch": 0, "items": [
            { "t": 0, "d": 10, "src": "lava", "look": l(ids[0]) }, { "t": 10, "d": 10, "src": "lava", "look": l(ids[1]) },
            { "t": 20, "d": 10, "src": "lava" }, { "t": 30, "d": 10, "src": "lava", "look": { "k": "fx", "v": { "zoom": 3 } } }] }] } });
        e.handle(&tl).unwrap();
        let adesso = |e: &Engine| parte(&e.chans[0].cfg, "lava").unwrap();
        // il motore solo col look, per confronto
        let solo = |id: &str| { let mut e = Engine::new(std::path::PathBuf::from("."), 1); e.handle(&json!({ "cmd": "ch.set", "ch": 0, "lava": mio })).unwrap(); e.handle(&json!({ "cmd": "ch.set", "ch": 0, "lava": l(id)["v"] })).unwrap(); parte(&e.chans[0].cfg, "lava").unwrap() };
        assert_eq!(adesso(&e), mio, "ferma non tocca niente");
        e.handle(&json!({ "cmd": "vtl.play" })).unwrap();
        e.tick(0.0, 1.0, (0.0, false));
        assert_eq!(adesso(&e), solo(ids[0]));
        assert_ne!(adesso(&e), mio);
        assert_eq!(e.model()["channels"][0]["lava"], mio, "si salvano i valori del canale");
        assert_eq!(e.state()["ch"][0]["look"], l(ids[0])["nome"]);
        // un ritocco a mano resta fino alla fine della clip
        let k = mio.as_object().unwrap().iter().find(|(k, v)| v.is_f64() && adesso(&e)[k.as_str()] != **v).unwrap().0.clone();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "lava": { k.as_str(): mio[&k] } })).unwrap();
        e.tick(0.0, 1.0, (0.0, false));
        assert_eq!(adesso(&e)[&k], mio[&k]);
        e.handle(&tl).unwrap();
        e.tick(0.0, 0.0, (0.0, false));
        assert_eq!(adesso(&e)[&k], mio[&k], "la timeline rimandata uguale non toglie il ritocco");
        e.handle(&json!({ "cmd": "vtl.seek", "t": 12 })).unwrap();
        e.tick(0.0, 0.0, (0.0, false));
        assert_eq!(adesso(&e), solo(ids[1]));
        for t in [22, 32] {
            e.handle(&json!({ "cmd": "vtl.seek", "t": t })).unwrap();
            e.tick(0.0, 0.0, (0.0, false));
            assert_eq!(adesso(&e), mio, "senza look tornano i valori del canale");
        }
        assert_eq!(e.chans[0].cfg.fx.zoom, 1.0, "un look e' solo del generatore");
        // STOP con un look in onda: resta quello che si vede, si salva il canale, e il giro dopo e' uguale
        e.handle(&json!({ "cmd": "vtl.seek", "t": 5 })).unwrap();
        e.tick(0.0, 0.0, (0.0, false));
        e.handle(&json!({ "cmd": "vtl.stop" })).unwrap();
        assert_eq!(adesso(&e), solo(ids[0]));
        assert_eq!(e.model()["channels"][0]["lava"], mio);
        e.handle(&json!({ "cmd": "vtl.seek", "t": 22 })).unwrap();
        e.tick(0.0, 0.0, (0.0, false));
        assert_eq!(adesso(&e), mio);
        // un set nuovo a look in onda: valgono i suoi valori
        e.handle(&json!({ "cmd": "vtl.seek", "t": 5 })).unwrap();
        e.tick(0.0, 0.0, (0.0, false));
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "lava", "lava": solo(ids[1]) })).unwrap();
        e.tick(0.0, 0.0, (0.0, false));
        assert_eq!(adesso(&e), solo2(&solo(ids[1]), &l(ids[0])["v"]));
        assert_eq!(e.model()["channels"][0]["lava"], solo(ids[1]));
    }
    fn solo2(base: &Value, look: &Value) -> Value {
        let mut c = ChanCfg::default();
        applica_parti(&mut c, &json!({ "lava": base }));
        applica_parti(&mut c, &json!({ "lava": look }));
        parte(&c, "lava").unwrap()
    }

    #[test]
    fn timeline_comanda_i_canali() {
        let mut e = Engine::new(std::path::PathBuf::from("."), 2);
        e.handle(&json!({ "cmd": "ch.count", "n": 2 })).unwrap();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "plasma", "fader": 1 })).unwrap();
        e.handle(&json!({ "cmd": "vtl.set", "tl": { "dur": 60, "tracks": [
            { "type": "clip", "ch": 0, "items": [{ "t": 0, "d": 26, "src": "plasma", "fi": 2, "fo": 4, "op": 1 }] },
            { "type": "clip", "ch": 1, "items": [{ "t": 12, "d": 32, "src": "tunnel", "fi": 0, "fo": 6 }] },
            { "type": "auto", "path": "xf", "mode": "linear", "keys": [{ "t": 0, "v": 0 }, { "t": 10, "v": 1 }] },
            { "type": "auto", "path": "ch.1.fx.zoom", "keys": [{ "t": 0, "v": 2 }] },
            { "type": "cue", "items": [] } ] } })).unwrap();
        // senza play la timeline non tocca il banco
        e.tick(0.0, 0.1, (0.0, false));
        assert!(e.chans[0].tl_a.is_none());
        e.handle(&json!({ "cmd": "vtl.play" })).unwrap();
        e.tick(0.0, 1.0, (0.0, false));
        assert!((e.vtl.t - 1.0).abs() < 1e-9);
        assert!((e.chans[0].tl_a.unwrap() - 0.5).abs() < 1e-9, "a meta' dell'entrata");
        assert_eq!(e.chans[1].tl_a, Some(0.0), "CH2 non ha ancora il suo clip");
        assert!((e.xf - 0.1).abs() < 1e-9);
        assert!((e.chans[1].cfg.fx.zoom - 2.0).abs() < 1e-6);
        e.handle(&json!({ "cmd": "vtl.seek", "t": 20.0 })).unwrap();
        e.tick(0.0, 0.0, (0.0, false));
        assert_eq!(e.chans[1].cfg.src, "tunnel");
        assert_eq!(e.chans[1].tl_a, Some(1.0));
        // fine della timeline: si ferma
        e.handle(&json!({ "cmd": "vtl.seek", "t": 59.5 })).unwrap();
        e.tick(0.0, 1.0, (0.0, false));
        assert!(!e.vtl.playing && (e.vtl.t - 60.0).abs() < 1e-9);
        // stop: il banco torna libero
        e.handle(&json!({ "cmd": "vtl.stop" })).unwrap();
        assert!(e.chans.iter().all(|c| c.tl_a.is_none()) && e.vtl.t == 0.0 && !e.vtl.armed);
        assert_eq!(e.state()["vtl"]["armed"], false);
    }

    #[test]
    fn traccia_nero_e_clip_senza_audio() {
        let mut e = Engine::new(std::path::PathBuf::from("."), 2);
        e.handle(&json!({ "cmd": "ch.count", "n": 1 })).unwrap();
        e.handle(&json!({ "cmd": "vtl.set", "tl": { "dur": 60, "tracks": [
            { "type": "black", "items": [{ "t": 10, "d": 10, "fi": 2, "fo": 2 }] },
            { "type": "clip", "ch": 0, "items": [
                { "t": 0, "d": 5, "src": "plasma", "audio": false, "ar": false },
                { "t": 5, "d": 30, "src": "tunnel" }] } ] } })).unwrap();
        e.handle(&json!({ "cmd": "vtl.play" })).unwrap();
        e.tick(0.0, 1.0, (0.0, false));
        assert_eq!(e.vtl.black, 0.0);
        assert!(e.chans[0].clip_mute && e.chans[0].clip_aud_off, "il clip toglie audio e audioreattivita'");
        e.tick(0.0, 5.0, (0.0, false)); // t = 6: secondo clip, valori di base
        assert!(!e.chans[0].clip_mute && !e.chans[0].clip_aud_off);
        e.tick(0.0, 5.0, (0.0, false)); // t = 11: a meta' dell'entrata del nero
        assert!((e.vtl.black - 0.5).abs() < 1e-9);
        e.tick(0.0, 4.0, (0.0, false)); // t = 15: nero pieno
        assert_eq!(e.vtl.black, 1.0);
        assert_eq!(e.scene(&[]).master, 0.0);
        e.handle(&json!({ "cmd": "vtl.stop" })).unwrap();
        assert_eq!(e.vtl.black, 0.0, "stop: niente nero");
    }

    #[test]
    fn timeline_e_scaletta_si_passano_i_canali() {
        let mut e = Engine::new(std::path::PathBuf::from("."), 2);
        e.handle(&json!({ "cmd": "model.set", "model": { "cues": [
            { "src": "bars", "fi": 0, "xo": 0, "end": "next", "dur": 1 }, { "src": "solid", "fi": 0 }] } })).unwrap();
        e.handle(&json!({ "cmd": "ch.count", "n": 2 })).unwrap();
        e.handle(&json!({ "cmd": "vtl.set", "tl": { "dur": 60, "tracks": [
            { "type": "clip", "ch": 0, "items": [{ "t": 0, "d": 30, "src": "plasma", "fo": 10 }] },
            { "type": "clip", "ch": 1, "items": [{ "t": 0, "d": 30, "src": "tunnel" }] },
            { "type": "auto", "path": "ch.1.fader", "keys": [{ "t": 0, "v": 0.5 }] } ] } })).unwrap();
        // un cue in onda, poi PLAY della timeline: il cue non e' piu' in onda e non lancia il successivo
        e.handle(&json!({ "cmd": "cue.go", "i": 0 })).unwrap();
        e.chans[0].cfg.fader = 0.0;
        e.handle(&json!({ "cmd": "vtl.play" })).unwrap();
        assert!(e.live.is_none());
        e.tick(0.0, 2.0, (0.0, false));
        assert!(e.live.is_none() && e.sb == 1, "il cue 'next' non parte durante la timeline");
        // canale con clip: si vede anche col fader a 0; con la corsia del fader conta il fader
        assert_eq!(e.chans[0].level(), 1.0);
        assert!((e.chans[1].level() - 0.5).abs() < 1e-9);
        // a meta' dell'uscita del clip, STOP: il fader resta dove si vedeva
        e.handle(&json!({ "cmd": "vtl.seek", "t": 25.0 })).unwrap();
        e.tick(0.0, 0.0, (0.0, false));
        e.handle(&json!({ "cmd": "vtl.stop" })).unwrap();
        assert!((e.chans[0].cfg.fader - 0.5).abs() < 1e-6 && e.chans[0].tl_a.is_none());
        // GO con la timeline attiva: la timeline si ferma
        e.handle(&json!({ "cmd": "vtl.play" })).unwrap();
        e.tick(0.0, 1.0, (0.0, false));
        e.handle(&json!({ "cmd": "cue.go", "i": 1 })).unwrap();
        assert!(!e.vtl.armed && !e.vtl.playing && e.chans.iter().all(|c| c.tl_a.is_none()));
        assert!(e.live.is_some());
    }

    #[test]
    fn cue_senza_audio() {
        let mut e = Engine::new(std::path::PathBuf::from("."), 2);
        e.handle(&json!({ "cmd": "model.set", "model": { "cues": [{ "src": "plasma", "audio": false, "ar": false }, { "src": "tunnel" }] } })).unwrap();
        e.handle(&json!({ "cmd": "cue.go" })).unwrap();
        let i = e.live.as_ref().unwrap().ch;
        assert!(e.chans[i].clip_mute && e.chans[i].clip_aud_off);
        e.handle(&json!({ "cmd": "ch.set", "ch": i, "src": "bars" })).unwrap();
        assert!(!e.chans[i].clip_mute, "una sorgente nuova dal banco torna alle impostazioni del canale");
    }

    #[test]
    fn fx_audio_della_clip() {
        let mut e = Engine::new(std::path::PathBuf::from("."), 2);
        e.handle(&json!({ "cmd": "ch.count", "n": 1 })).unwrap();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "aud": { "scale": { "b": "low", "a": 0.5 } } })).unwrap();
        e.handle(&json!({ "cmd": "vtl.set", "tl": { "dur": 60, "tracks": [
            { "type": "clip", "ch": 0, "items": [
                { "t": 0, "d": 5, "src": "plasma", "aud": { "noise": { "b": "beat", "a": 0.9 } } },
                { "t": 5, "d": 30, "src": "tunnel" }] } ] } })).unwrap();
        e.handle(&json!({ "cmd": "vtl.play" })).unwrap();
        e.tick(0.0, 1.0, (0.0, false));
        let a = *e.chans[0].aud_eff();
        assert_eq!((a.t[0].0, a.t[1]), (0, (5, 0.9)), "la clip usa i suoi FX audio, non quelli del canale");
        assert_eq!(e.chans[0].cfg.aud.t[0], (1, 0.5), "il canale resta com'era");
        e.tick(0.0, 5.0, (0.0, false)); // t = 6: clip senza FX audio propri
        assert!(e.chans[0].clip_aud.is_none() && e.chans[0].aud_eff().t[0] == (1, 0.5));
        // scaletta: il cue porta i suoi, una sorgente nuova dal banco li toglie
        e.handle(&json!({ "cmd": "vtl.stop" })).unwrap();
        e.handle(&json!({ "cmd": "model.set", "model": { "cues": [{ "src": "plasma", "aud": { "color": { "b": "high", "a": 1 } } }] } })).unwrap();
        e.handle(&json!({ "cmd": "cue.go" })).unwrap();
        let i = e.live.as_ref().unwrap().ch;
        assert_eq!(e.chans[i].aud_eff().t[3], (3, 1.0));
        e.handle(&json!({ "cmd": "ch.set", "ch": i, "src": "bars" })).unwrap();
        assert!(e.chans[i].clip_aud.is_none());
    }

    #[test]
    fn segue_l_orologio_dello_show() {
        let mut e = Engine::new(std::path::PathBuf::from("."), 2);
        e.handle(&json!({ "cmd": "ch.count", "n": 2 })).unwrap();
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "plasma", "fader": 0.5 })).unwrap();
        e.handle(&json!({ "cmd": "vtl.set", "tl": { "dur": 60, "tracks": [
            { "type": "clip", "ch": 0, "items": [{ "t": 10, "d": 20, "src": "plasma" }] } ] } })).unwrap();
        e.handle(&json!({ "cmd": "vtl.follow", "on": true, "offset": 5 })).unwrap();
        // orologio fermo: il banco resta manuale
        e.tick(0.0, 0.1, (20.0, false));
        assert!(!e.vtl.armed && e.chans[0].tl_a.is_none());
        // i comandi di trasporto della Regia non valgono
        assert!(e.handle(&json!({ "cmd": "vtl.play", "on": true })).is_err());
        assert!(e.handle(&json!({ "cmd": "vtl.seek", "t": 3 })).is_err());
        // l'orologio suona: tempo = orologio - offset, la timeline prende il canale
        e.tick(0.0, 0.1, (20.0, true));
        assert!(e.vtl.armed && e.vtl.playing && (e.vtl.t - 15.0).abs() < 1e-9);
        assert!(e.chans[0].tl_a.is_some());
        e.tick(0.0, 0.1, (40.0, true));
        assert!((e.vtl.t - 35.0).abs() < 1e-9);
        // pausa: resta armata
        e.tick(0.0, 0.1, (40.0, false));
        assert!(e.vtl.armed && !e.vtl.playing);
        // STOP dello show (fermo a 0): il banco torna manuale, segue ancora
        e.tick(0.0, 0.1, (40.0, true));
        e.tick(0.0, 0.1, (0.0, false));
        assert!(!e.vtl.armed && e.vtl.follow && e.chans[0].tl_a.is_none());
        // un GO della scaletta (vtl.stop interno) toglie il collegamento: LIVE
        e.tick(0.0, 0.1, (20.0, true));
        assert!(e.vtl.armed);
        e.handle(&json!({ "cmd": "vtl.stop", "internal": true })).unwrap();
        assert!(!e.vtl.follow && !e.vtl.armed);
        e.tick(0.0, 0.1, (25.0, true));
        assert!(!e.vtl.armed);
        assert!(e.handle(&json!({ "cmd": "vtl.play", "on": true })).is_ok());
    }

    #[test]
    fn montaggio_dall_app_show() {
        // set della Regia come nel pacchetto dello show: l'app Show lo manda con gaia-link
        let set = json!({
            "ch": [{ "src": "plasma", "fader": 0, "ab": "A" }, { "src": "tunnel", "fader": 0, "ab": "B" }],
            "xf": 0, "master": 1, "trans": "dissolve", "scenes": [null, null, null, null, null, null, null, null],
            "tl": { "dur": 60, "tracks": [
                { "type": "black", "items": [] },
                { "type": "clip", "ch": 0, "items": [{ "t": 0, "d": 20, "src": "plasma", "fi": 2, "fo": 2 }] },
                { "type": "clip", "ch": 1, "items": [{ "t": 10, "d": 30, "src": "tunnel" }] },
                { "type": "auto", "path": "xf", "mode": "linear", "keys": [{ "t": 0, "v": 0 }, { "t": 20, "v": 1 }] },
                { "type": "cue", "items": [] } ] },
        });
        let mut e = Engine::new(std::path::PathBuf::from("."), 2);
        for c in gaia_link::regia::engine_commands(&set) {
            e.handle(&c).unwrap_or_else(|err| panic!("comando rifiutato {c}: {err}"));
        }
        assert_eq!(e.chans.len(), 2);
        assert_eq!(e.vtl.tracks.len(), 5);
        e.handle(&json!({ "cmd": "vtl.follow", "on": true, "offset": 0 })).unwrap();
        e.tick(0.0, 0.1, (15.0, true));
        assert!(e.vtl.armed && (e.vtl.t - 15.0).abs() < 1e-9);
        assert!(e.chans[0].tl_a.is_some() && e.chans[1].tl_a.is_some());
        assert!((e.xf - 0.75).abs() < 0.01, "crossfader dalla corsia: {}", e.xf);
        e.handle(&json!({ "cmd": "vtl.follow", "on": false })).unwrap();
        assert!(!e.vtl.armed && e.chans[0].tl_a.is_none());
    }

    /// il canale com'e' nel motore (il testo e' nello stato solo se la sorgente e' un testo: dal modello)
    fn canale(e: &Engine) -> Value {
        let mut c = e.state()["ch"][0].clone();
        c["txt"] = e.model()["channels"][0]["txt"].clone();
        c
    }

    /// ogni numero un po' spostato (il motore lo tiene nei suoi limiti)
    fn sposta(v: &mut Value) {
        match v {
            Value::Object(o) => o.values_mut().for_each(sposta),
            Value::Number(n) => { let x = n.as_f64().unwrap_or(0.0); *v = json!(x * 0.5 + 0.25); }
            _ => {}
        }
    }

    #[test]
    fn parametri_dei_generatori_dall_app_show() {
        // il set arriva al motore dall'app Show uguale a come lo tiene la Regia: sorgente, parametri, ritaglio
        for src in gaia_link::regia::GENS {
            let mut a = Engine::new(std::path::PathBuf::from("."), 1);
            let home = canale(&a);
            let mut c = json!({ "src": src, "crop": { "l": 0.1, "t": 0.2, "r": 0.0, "b": 0.05 } });
            for k in gaia_link::regia::CH_PARTS {
                assert!(home[k].is_object(), "{k} non e' nello stato del motore");
                let mut p = home[k].clone();
                sposta(&mut p);
                c[k] = p;
            }
            let mut m = c.clone();
            m["cmd"] = json!("ch.set");
            m["ch"] = json!(0);
            a.handle(&m).unwrap();
            let want = canale(&a);
            let mut b = Engine::new(std::path::PathBuf::from("."), 1);
            for cmd in gaia_link::regia::engine_commands(&json!({ "ch": [c] })) {
                b.handle(&cmd).unwrap_or_else(|err| panic!("comando rifiutato {cmd}: {err}"));
            }
            let got = canale(&b);
            assert_eq!(got["src"], src);
            assert_eq!(got["crop"], want["crop"], "{src}");
            for k in gaia_link::regia::CH_PARTS {
                assert_ne!(got[k], home[k], "{src}: {k} e' rimasto ai valori iniziali");
                assert_eq!(got[k], want[k], "{src}: {k}");
            }
        }
    }
}
