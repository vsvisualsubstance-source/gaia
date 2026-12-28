//! Griglia VJ, i salvati: composizioni intere (layer, clip, regolazioni, fusioni, opacita', caleidoscopio) e
//! preset dei singoli Tessuti. Si richiamano a mano, o li pesca l'autopilota (`uso`). Nel set stanno in
//! `vj.comps`, `vj.cpres` e `vj.use`, come nella Regia web v56.

use super::{tessuto, vuota, Atto, Quadro, Vj};
use crate::regia::V56;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// da dove pescano gli automatismi
pub const USI: [(&str, &str); 3] = [("", "scelte a caso"), ("m", "metà a caso, metà salvati"), ("c", "solo salvati")];

/// un layer della composizione: clip, fusione, quanto si vede e l'aspetto del Tessuto (Null = nessuno)
#[derive(Clone, Debug, PartialEq)]
pub struct Voce { pub l: usize, pub c: usize, pub src: String, pub bl: String, pub f: f64, pub s: Value }
#[derive(Clone, Debug, PartialEq)]
pub struct Compo {
    pub id: String, pub n: String,
    /// fuori dal giro dell'autopilota
    pub off: bool,
    pub voci: Vec<Voce>,
    /// caleidoscopio: quanto, spicchi, rotazione, zoom
    pub kal: [f64; 4],
}
#[derive(Clone, Debug, PartialEq)]
pub struct Preset { pub id: String, pub n: String, pub off: bool, pub s: Value }

const KAL: [(&str, f64); 4] = [("kal", 0.0), ("kseg", 6.0), ("krot", 0.03), ("kzoom", 1.0)];

fn nostro(s: &str) -> String { V56.iter().find(|x| x.0 == s).map_or(s, |x| x.1).into() }
fn della_pagina(s: &str) -> &str { V56.iter().find(|x| x.1 == s).map_or(s, |x| x.0) }
/// la pagina tiene l'aspetto come testo JSON
fn apri(v: &Value) -> Value { match v { Value::String(t) => serde_json::from_str(t).ok().filter(Value::is_object).unwrap_or_else(|| v.clone()), x => x.clone() } }
fn chiudi(v: &Value) -> Value { if v.is_object() { json!(v.to_string()) } else { v.clone() } }
fn fuori_giro(v: &Value) -> bool { v["off"].as_bool().unwrap_or(false) || v["off"].as_i64().is_some_and(|x| x != 0) }
fn testo(v: &Value) -> String { v.as_str().unwrap_or("").into() }

pub(super) fn leggi_compo(v: &Value) -> Vec<Compo> {
    v.as_array().into_iter().flatten().filter(|c| c["id"].is_string()).map(|c| Compo {
        id: testo(&c["id"]), n: testo(&c["n"]), off: fuori_giro(c), kal: KAL.map(|(k, d)| c["fx"][k].as_f64().unwrap_or(d)),
        voci: c["L"].as_array().into_iter().flatten().filter_map(|e| Some(Voce {
            l: e["l"].as_u64()? as usize, c: e["c"].as_u64()? as usize, src: nostro(e["src"].as_str().filter(|s| !vuota(s))?),
            bl: e["bl"].as_str().unwrap_or("source-over").into(), f: e["f"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0), s: apri(&e["s"]),
        })).collect(),
    }).collect()
}
pub(super) fn scrivi_compo(v: &[Compo]) -> Value {
    v.iter().map(|c| {
        let voci: Vec<Value> = c.voci.iter().map(|e| {
            let mut o = json!({ "l": e.l, "c": e.c, "src": della_pagina(&e.src), "bl": e.bl, "f": e.f });
            if !e.s.is_null() { o["s"] = chiudi(&e.s); }
            o
        }).collect();
        let fx: Map<String, Value> = KAL.iter().zip(c.kal).map(|(k, x)| (k.0.into(), json!(x))).collect();
        let mut o = json!({ "id": c.id, "n": c.n, "L": voci, "fx": fx });
        if c.off { o["off"] = json!(1); }
        o
    }).collect()
}
pub(super) fn leggi_preset(v: &Value) -> BTreeMap<String, Vec<Preset>> {
    v.as_object().into_iter().flatten().map(|(k, l)| (nostro(k), l.as_array().into_iter().flatten().filter(|p| p["id"].is_string() && !p["s"].is_null())
        .map(|p| Preset { id: testo(&p["id"]), n: testo(&p["n"]), off: fuori_giro(p), s: apri(&p["s"]) }).collect::<Vec<_>>())).filter(|x| !x.1.is_empty()).collect()
}
pub(super) fn scrivi_preset(v: &BTreeMap<String, Vec<Preset>>) -> Value {
    Value::Object(v.iter().filter(|x| !x.1.is_empty()).map(|(k, l)| (della_pagina(k).to_string(), l.iter().map(|p| {
        let mut o = json!({ "id": p.id, "n": p.n, "s": chiudi(&p.s) });
        if p.off { o["off"] = json!(1); }
        o
    }).collect())).collect())
}
/// il nome scritto, o "Compo 3" col primo numero libero
fn battesimo(nome: &str, gia: &[&str], base: &str) -> String {
    let n = nome.trim();
    if !n.is_empty() { return n.into(); }
    (gia.len() + 1..).map(|i| format!("{base} {i}")).find(|n| !gia.contains(&n.as_str())).unwrap()
}

impl Vj {
    fn nuovo_id(&mut self) -> String {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        format!("{t:x}{:x}", self.dado(65536))
    }
    pub fn compo(&self, id: &str) -> Option<&Compo> { self.compo.iter().find(|c| c.id == id) }
    /// la composizione che tiene questo layer: l'autopilota del layer non lo tocca
    pub(super) fn in_compo(&self, l: usize) -> bool { self.cp.is_some() && self.mx.as_ref().is_some_and(|m| m.contains(&l)) }

    // ---------- composizioni ----------
    fn adesso(&self) -> Vec<Voce> {
        (0..self.ch.len()).filter_map(|l| {
            let (c, q) = (*self.live.get(&l)?, self.in_onda(l)?);
            let vede = self.mx.as_ref().map_or_else(|| self.si_vede(l), |m| m.contains(&l));
            if !self.ha(l) || self.ch[l].fader <= 0.0005 || !vede { return None; }
            let f = (self.ch[l].fader * self.mx_g.get(&l).copied().unwrap_or(1.0) * 1000.0).round() / 1000.0;
            let s = if tessuto(&q.src) { self.aspetti.get(&l).cloned().unwrap_or(Value::Null) } else { Value::Null };
            Some(Voce { l, c, src: q.src.clone(), bl: self.mx_sw.get(&l).unwrap_or(&self.ch[l].blend).clone(), f, s })
        }).collect()
    }
    /// salva quella in onda: nuova, o sopra l'ultima richiamata
    pub fn compo_salva(&mut self, nome: &str, aggiorna: bool) -> bool {
        let voci = self.adesso();
        if voci.is_empty() { self.dico("Nessuna clip in onda da salvare".into()); return false; }
        let (kal, n) = (self.kal_r.map_or(self.kal, |r| [r.1, self.kal[1], self.kal[2], self.kal[3]]), voci.len());
        if aggiorna {
            let id = self.compo_ult.clone().unwrap_or_default();
            let Some(c) = self.compo.iter_mut().find(|c| c.id == id) else { return false };
            (c.voci, c.kal) = (voci, kal);
            let t = format!("{}: aggiornata", c.n);
            self.dico(t);
        } else {
            let n1 = battesimo(nome, &self.compo.iter().map(|c| c.n.as_str()).collect::<Vec<_>>(), "Compo");
            let id = self.nuovo_id();
            self.dico(format!("{n1}: salvata, {n} layer"));
            self.compo.push(Compo { id: id.clone(), n: n1, off: false, voci, kal });
            self.compo_ult = Some(id);
        }
        true
    }
    pub fn compo_giro(&mut self, id: &str) { if let Some(c) = self.compo.iter_mut().find(|c| c.id == id) { c.off = !c.off; } }
    pub fn compo_togli(&mut self, id: &str) {
        self.compo.retain(|c| c.id != id);
        if self.cp.as_deref() == Some(id) { self.cp = None; }
        if self.compo_ult.as_deref() == Some(id) { self.compo_ult = None; }
    }
    /// dove stanno oggi le sue clip: stessa cella, poi stessa riga, poi una riga libera
    fn trova(&self, c: &Compo) -> Vec<Voce> {
        let (mut usati, mut o) = (BTreeSet::new(), Vec::new());
        for e in &c.voci {
            let qui = e.l < self.ch.len() && !usati.contains(&e.l) && self.cella(e.l, e.c).is_some_and(|q| q.src == e.src);
            let dove = if qui { Some((e.l, e.c)) } else {
                std::iter::once(e.l).chain(0..self.ch.len()).filter(|l| *l < self.ch.len() && !usati.contains(l) && (*l == e.l || !c.voci.iter().any(|z| z.l == *l)))
                    .find_map(|l| self.colonne(l).into_iter().find(|k| self.celle[&(l, *k)].src == e.src).map(|k| (l, k)))
            };
            if let Some((l, k)) = dove { usati.insert(l); o.push(Voce { l, c: k, ..e.clone() }); }
        }
        o
    }
    /// richiama una composizione. A mano comanda su tutto, da sola salta i layer tenuti
    pub fn compo_vai(&mut self, id: &str, auto: bool, now: f64) -> bool {
        let Some(c) = self.compo(id).cloned() else { return false };
        let voci = self.trova(&c);
        if voci.is_empty() { if !auto { self.dico(format!("{}: le sue clip non sono più nella griglia", c.n)); } return false; }
        self.mix_inizio();
        let mut m = Quadro { cp: Some(id.into()), kal: Some(c.kal), ..Default::default() };
        for e in &voci {
            let l = e.l;
            if !auto { self.tieni.remove(&l); } else if self.tieni.get(&l) == Some(&f64::MAX) || self.tenuto(l) && !self.ha(l) { continue; } // tenuto per poco: si vede, con la clip e l'aspetto che ha
            self.coda.remove(&l);
            m.set.push(l);
            m.bl.insert(l, e.bl.clone());
            m.cl.insert(l, e.c);
            if e.s.is_object() { m.ts.insert(l, (e.src.clone(), e.s.clone())); }
            let spento = self.ch[l].fader <= 0.0005;
            m.g.insert(l, (e.f / if spento { e.f } else { self.ch[l].fader }.max(0.01)).min(1.0));
            if spento && !auto { self.ch[l].fader = e.f; self.fuori.push(Atto::Fader { l, v: e.f }); }
            // layer vuoto: si carica subito, da invisibile
            if !self.ha(l) {
                self.mx_v.insert(l, 0.0);
                self.vis.resize(self.ch.len(), 1.0);
                self.vis[l] = 0.0;
                self.fuori.push(Atto::Visibili(self.vis.clone()));
                self.fusione(l, &e.bl);
                self.ora(l, e.c, 0.0, e.s.is_object().then(|| e.s.clone()));
            }
        }
        if m.set.is_empty() { return false; }
        self.compo_ult = Some(id.into());
        self.mix_mette(m, true, now);
        self.mx_veloce = !auto;
        if !auto {
            let persi = c.voci.len() - voci.len();
            self.dico(if persi > 0 { format!("{} · {persi} clip non più in griglia", c.n) } else { c.n });
        }
        true
    }
    /// true = ci ha pensato lui, il Mix a caso non serve
    pub(super) fn compo_auto(&mut self, now: f64) -> bool {
        let max = self.massimo();
        let u: Vec<String> = self.compo.iter().filter(|c| !c.off && c.voci.len() <= max && !self.trova(c).is_empty()).map(|c| c.id.clone()).collect();
        if u.is_empty() || self.uso == "m" && self.r() < 0.5 { return false; }
        let o: Vec<&String> = u.iter().filter(|i| self.cp.as_ref() != Some(i)).collect();
        if o.is_empty() { self.mx_t = now; return true; }
        let id = o[self.dado(o.len())].clone();
        self.compo_vai(&id, true, now)
    }

    // ---------- caleidoscopio ----------
    /// quello che c'e' adesso sul programma (lo dice chi usa la griglia)
    pub fn caleido(&mut self, k: [f64; 4]) { if self.kal_r.is_none() { self.kal = k; } }
    /// entra con la composizione, poi torna com'era
    pub(super) fn caleido_verso(&mut self, k: Option<[f64; 4]>, now: f64) {
        self.kal_c = k;
        let a = match k { Some(x) => { self.kal0.get_or_insert(self.kal); x } None => match self.kal0.take() { Some(x) => x, None => return } };
        if self.kal[0] < 0.003 || a[0] > 0.003 { self.kal[1..].copy_from_slice(&a[1..]); }
        if (self.kal[0] - a[0]).abs() > 0.002 { self.kal_r = Some((self.kal[0], a[0], now)); } else { self.kal_r = None; }
    }
    pub(super) fn caleido_giro(&mut self, now: f64) {
        let Some((da, a, t0)) = self.kal_r else { return };
        let u = ((now - t0) / 1000.0).clamp(0.0, 1.0);
        self.kal[0] = da + (a - da) * u * u * (3.0 - 2.0 * u);
        if u >= 1.0 { self.kal_r = None; }
        self.fuori.push(Atto::Caleido(self.kal));
    }

    // ---------- preset dei Tessuti ----------
    /// il Tessuto in onda sul layer
    pub fn tes_di(&self, l: usize) -> Option<&str> { self.ch.get(l).map(|c| c.src.as_str()).filter(|s| tessuto(s)) }
    pub fn preset_di(&self, src: &str) -> &[Preset] { self.pre.get(src).map_or(&[], |v| v.as_slice()) }
    pub fn preset_ultimo(&self, src: &str) -> Option<&str> { self.pre_ult.get(src).map(|s| s.as_str()) }
    pub fn pre_salva(&mut self, l: usize, nome: &str, s: Value) -> bool {
        let Some(src) = self.tes_di(l).map(String::from) else { return false };
        if !s.is_object() { return false; }
        let n = battesimo(nome, &self.preset_di(&src).iter().map(|p| p.n.as_str()).collect::<Vec<_>>(), "Preset");
        let id = self.nuovo_id();
        self.dico(format!("{n}: salvato"));
        self.pre.entry(src.clone()).or_default().push(Preset { id: id.clone(), n, off: false, s });
        self.pre_ult.insert(src, id);
        true
    }
    /// richiama un preset a mano: per un minuto l'autopilota lascia stare il layer
    pub fn pre_vai(&mut self, l: usize, id: &str, now: f64) {
        let Some(src) = self.tes_di(l).map(String::from) else { return };
        let Some(par) = self.preset_di(&src).iter().find(|p| p.id == id).map(|p| p.s.clone()) else { return };
        self.mx_kc.remove(&l);
        let t = self.tieni.entry(l).or_insert(0.0);
        *t = t.max(now + 60_000.0);
        self.pre_ult.insert(src, id.into());
        self.fuori.push(Atto::Aspetto { l, par, dis: 0.6 });
    }
    pub fn pre_giro(&mut self, src: &str, id: &str) { if let Some(p) = self.pre.get_mut(src).and_then(|v| v.iter_mut().find(|p| p.id == id)) { p.off = !p.off; } }
    pub fn pre_togli(&mut self, src: &str, id: &str) { if let Some(v) = self.pre.get_mut(src) { v.retain(|p| p.id != id); } }
    /// per l'autopilota: None = a caso come sempre, Some(None) = resta com'e', Some(Some) = questo aspetto
    pub(super) fn pre_pesca(&mut self, src: &str) -> Option<Option<Value>> {
        if self.uso.is_empty() { return None; }
        let solo = self.uso == "c";
        let u: Vec<(String, Value)> = self.preset_di(src).iter().filter(|p| !p.off && p.s.is_object()).map(|p| (p.id.clone(), p.s.clone())).collect();
        if u.is_empty() { return solo.then_some(None); }
        if !solo && self.r() < 0.5 { return None; }
        let ult = self.pre_ult.get(src).cloned();
        let o: Vec<&(String, Value)> = u.iter().filter(|p| Some(&p.0) != ult.as_ref()).collect();
        if o.is_empty() { return if solo { Some(None) } else { Some(Some(u[0].1.clone())) }; }
        let (id, s) = o[self.dado(o.len())].clone();
        self.pre_ult.insert(src.into(), id);
        Some(Some(s))
    }
}
