//! Rampe dei Tessuti (30/12/2026, docs/motore-video.md "Rampe"): `ch.set {lava:{...}, ramp: 8}` porta i valori dati
//! dove dice il comando in 8 secondi, invece di metterli subito. Servono alle mosse di Gaia e alle manopole.
//!
//! - I numeri si muovono, i colori sfumano, gli angoli (tinta) vanno dalla parte piu' corta.
//! - Quello che non ha una via di mezzo (Forma, Tipo, bersagli dell'audio) cambia subito; un interruttore di una
//!   manopola (glitch) si accende subito e si spegne all'arrivo, se no la discesa non si vede.
//! - Vince sempre l'ultimo comando: un valore mandato senza `ramp` ferma la rampa di quel valore, le altre vanno avanti.
//! - Stato e salvataggio dicono il valore d'arrivo (`arrivi`), come il fader in dissolvenza.

use crate::engine::{ChanCfg, parte};
use crate::pagina::{Def, Pag};
use gaia_link::manopole::{self, Modo};
use serde_json::{Value, json};

/// parametri di un generatore, uno per uno e senza le regole di `apply`
pub trait Numeri {
    /// valore, e se va a numeri interi
    fn num(&self, k: &str) -> Option<(f32, bool)>;
    fn metti(&mut self, k: &str, x: f32);
    /// palette A (0) e B (1)
    fn colori(&mut self) -> Option<[&mut [[f32; 3]]; 2]> { None }
}
impl<D: Def> Numeri for Pag<D> {
    fn num(&self, k: &str) -> Option<(f32, bool)> { D::P.iter().position(|p| p.0 == k).map(|i| (self.v[i], D::P[i].4)) }
    fn metti(&mut self, k: &str, x: f32) {
        if let Some(i) = D::P.iter().position(|p| p.0 == k) { self.v[i] = if D::P[i].4 { x.round() } else { x }.clamp(D::P[i].2, D::P[i].3); }
    }
    fn colori(&mut self) -> Option<[&mut [[f32; 3]]; 2]> { let n = D::COL_A.len(); Some([&mut self.col[..n], &mut self.colb[..n]]) }
}
impl Numeri for crate::lava::Lava {
    fn num(&self, k: &str) -> Option<(f32, bool)> { crate::lava::PARAMS.iter().position(|p| p.0 == k).map(|i| (self.v[i], crate::lava::INTS.contains(&k))) }
    fn metti(&mut self, k: &str, x: f32) {
        if let Some(i) = crate::lava::PARAMS.iter().position(|p| p.0 == k) { self.v[i] = if crate::lava::INTS.contains(&k) { x.round() } else { x }; }
    }
    fn colori(&mut self) -> Option<[&mut [[f32; 3]]; 2]> { Some([&mut self.col, &mut self.colb]) }
}
impl Numeri for crate::tessuto::Params {
    fn num(&self, k: &str) -> Option<(f32, bool)> { crate::tessuto::PARAMS.iter().position(|p| p.0 == k).map(|i| (self.0[i], crate::tessuto::INTS.contains(&k))) }
    fn metti(&mut self, k: &str, x: f32) {
        if let Some(i) = crate::tessuto::PARAMS.iter().position(|p| p.0 == k) { self.0[i] = if crate::tessuto::INTS.contains(&k) { x.round() } else { x }; }
    }
}

/// i generatori con le rampe (quelli con le manopole): chiave del comando
pub const CHIAVI: [&str; 21] = [
    "tes", "lava", "cellule", "testi", "veli", "corde2", "creste2", "rilievo", "linee", "rette", "fluido", "dati", "processi", "griglie", "plexus", "wireframe",
    "cristalli", "micelio", "tavole", "blob", "spectra2",
];
fn numeri<'a>(c: &'a mut ChanCfg, g: &str) -> Option<&'a mut dyn Numeri> {
    Some(match g {
        "tes" => &mut c.tes,
        "lava" => &mut c.lava,
        "cellule" => &mut c.cel,
        "testi" => &mut c.tst.p,
        "veli" => &mut c.vel,
        "corde2" => &mut c.cd2,
        "creste2" => &mut c.cr2,
        "rilievo" => &mut c.ril,
        "linee" => &mut c.lne,
        "rette" => &mut c.rtt,
        "fluido" => &mut c.flu,
        "dati" => &mut c.dat,
        "processi" => &mut c.prc,
        "griglie" => &mut c.gri,
        "plexus" => &mut c.plx,
        "wireframe" => &mut c.wfr,
        "cristalli" => &mut c.cri,
        "micelio" => &mut c.mic.p,
        "tavole" => &mut c.tav,
        "blob" => &mut c.blb,
        "spectra2" => &mut c.sp2,
        _ => return None,
    })
}
/// come muove quel parametro una delle 8 manopole
fn modo(g: &str, k: &str) -> Option<Modo> {
    let g = if g == "tes" { "tessuto" } else { g };
    (0..8).flat_map(|m| manopole::voci(g, m)).find(|v| v.0 == k).map(|v| v.1)
}

#[derive(Clone, Debug)]
enum Cosa {
    Num { k: String, da: f32, a: f32, giro: bool },
    /// interruttore che si spegne all'arrivo
    Fine { k: String, a: f32 },
    Col { banco: usize, i: usize, da: [f32; 3], a: [f32; 3] },
}
#[derive(Clone, Debug)]
struct Rampa {
    g: &'static str,
    cosa: Cosa,
    t0: f64,
    d: f64,
    /// ripresa di un movimento gia' partito: va a passo costante, se no a ogni tocco ripartirebbe da fermo
    dritta: bool,
}
impl Rampa {
    /// valore all'istante `now`; fuori = arrivata
    fn passo(&self, c: &mut ChanCfg, now: f64) -> bool {
        let x = ((now - self.t0) / self.d).clamp(0.0, 1.0);
        let e = if self.dritta { x } else { crate::engine::ease(x) } as f32;
        let Some(n) = numeri(c, self.g) else { return true };
        match &self.cosa {
            Cosa::Num { k, da, a, giro } => n.metti(k, if x >= 1.0 { *a } else if *giro { (da + corta(*da, *a) * e).rem_euclid(360.0) } else { da + (a - da) * e }),
            Cosa::Fine { k, a } => if x >= 1.0 { n.metti(k, *a) },
            Cosa::Col { banco, i, da, a } => if let Some(v) = n.colori() { v[*banco][*i] = if x >= 1.0 { *a } else { std::array::from_fn(|z| da[z] + (a[z] - da[z]) * e) }; },
        }
        x >= 1.0
    }
}
/// da un angolo a un altro dalla parte piu' corta, -180..180
fn corta(a: f32, b: f32) -> f32 { (b - a + 540.0).rem_euclid(360.0) - 180.0 }

/// le rampe in corso su un canale
#[derive(Clone, Debug, Default)]
pub struct Rampe(Vec<Rampa>);

impl Rampe {
    /// i parametri di un comando sul canale, subito o in `v.ramp` secondi. `ramp: "stop"` lascia tutto dov'e' adesso
    pub fn applica(&mut self, c: &mut ChanCfg, v: &Value, now: f64) {
        if v["ramp"].as_str() == Some("stop") { self.0.clear(); }
        let d = v["ramp"].as_f64().filter(|d| *d > 0.0 && d.is_finite()).map(|d| d.min(600.0));
        // una sorgente nuova parte gia' col suo aspetto
        let d = d.filter(|_| v["src"].as_str().is_none_or(|s| s == c.src));
        if d.is_none() && self.0.is_empty() { return crate::engine::applica_parti(c, v); }
        // scambio e inversione dei colori lavorano sui colori d'arrivo
        for g in CHIAVI {
            if v[g]["swap"].as_bool() == Some(true) { self.fine(c, |r| r.g == g && matches!(r.cosa, Cosa::Col { .. })); }
        }
        let prima = c.clone();
        crate::engine::applica_parti(c, v);
        for g in CHIAVI {
            let Some(o) = v[g].as_object() else {
                if v[g].is_string() { self.0.retain(|r| r.g != g); }
                continue;
            };
            let Some(d) = d else {
                self.0.retain(|r| r.g != g || match &r.cosa {
                    Cosa::Num { k, .. } | Cosa::Fine { k, .. } => !o.contains_key(k),
                    Cosa::Col { banco, .. } => !o.contains_key(["col", "colB"][*banco]),
                });
                continue;
            };
            let mut prima = prima.clone();
            let (Some(p), Some(n)) = (numeri(&mut prima, g), numeri(c, g)) else { continue };
            // anche quello che il comando si porta dietro (la vista di una forma, i geni di una varieta')
            let nomi: Vec<String> = parte(&ChanCfg::default(), g).and_then(|x| x.as_object().map(|x| x.keys().cloned().collect())).unwrap_or_default();
            for k in nomi {
                let (Some((da, _)), Some((a, intero))) = (p.num(&k), n.num(&k)) else { continue };
                let c_era = self.0.iter().position(|r| r.g == g && matches!(&r.cosa, Cosa::Num { k: x, .. } | Cosa::Fine { k: x, .. } if *x == k));
                if da == a {
                    if let Some(j) = c_era.filter(|_| o.contains_key(&k)) { self.0.remove(j); }
                    continue;
                }
                let dritta = c_era.map(|j| self.0.remove(j)).is_some();
                let m = modo(g, &k);
                let cosa = match m {
                    Some(Modo::On) if a > da => continue,
                    Some(Modo::On) => Cosa::Fine { k: k.clone(), a },
                    None if intero => continue,
                    _ => Cosa::Num { k: k.clone(), da, a, giro: matches!(m, Some(Modo::Giro(_))) },
                };
                n.metti(&k, da);
                self.0.push(Rampa { g, cosa, t0: now, d, dritta });
            }
            if let (Some(p), Some(n)) = (p.colori(), n.colori()) {
                for banco in 0..2 {
                    for i in 0..n[banco].len() {
                        let (da, a) = (p[banco][i], n[banco][i]);
                        let c_era = self.0.iter().position(|r| r.g == g && matches!(r.cosa, Cosa::Col { banco: b, i: j, .. } if (b, j) == (banco, i)));
                        if da == a {
                            if let Some(j) = c_era.filter(|_| o.contains_key(["col", "colB"][banco])) { self.0.remove(j); }
                            continue;
                        }
                        let dritta = c_era.map(|j| self.0.remove(j)).is_some();
                        n[banco][i] = da;
                        self.0.push(Rampa { g, cosa: Cosa::Col { banco, i, da, a }, t0: now, d, dritta });
                    }
                }
            }
        }
    }

    /// un passo di tutte le rampe
    pub fn tick(&mut self, c: &mut ChanCfg, now: f64) {
        if !self.0.is_empty() { self.0.retain(|r| !r.passo(c, now)); }
    }
    /// quelle scelte arrivano subito
    fn fine(&mut self, c: &mut ChanCfg, quali: impl Fn(&Rampa) -> bool) {
        self.0.retain(|r| if quali(r) { r.passo(c, f64::INFINITY); false } else { true });
    }
    /// arrivano tutte subito (cambia la sorgente)
    pub fn chiudi(&mut self, c: &mut ChanCfg) { self.fine(c, |_| true); }
    /// i valori di un generatore li rimette qualcun altro (look di una clip): le sue rampe non valgono piu'
    pub fn lascia(&mut self, g: &str) { self.0.retain(|r| r.g != g); }

    /// secondi che mancano all'ultima; None = niente in movimento
    pub fn manca(&self, now: f64) -> Option<f64> { self.0.iter().map(|r| (r.t0 + r.d - now).max(0.0)).reduce(f64::max) }

    /// in un oggetto coi parametri del canale (stato, salvataggio) mette i valori d'arrivo al posto di quelli di adesso
    pub fn arrivi(&self, c: &ChanCfg, o: &mut Value) {
        if self.0.is_empty() { return; }
        let mut c = c.clone();
        self.clone().chiudi(&mut c);
        for g in CHIAVI {
            if self.0.iter().any(|r| r.g == g) { o[g] = parte(&c, g).unwrap_or(json!(null)); }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::Engine;
    use serde_json::{Value, json};

    fn eng(src: &str) -> Engine {
        let mut e = Engine::new(std::path::PathBuf::from("C:/video"), 1);
        e.tick(1.0, 0.0, (0.0, false));
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": src })).unwrap();
        e
    }
    fn set(e: &mut Engine, v: Value) {
        let mut o = json!({ "cmd": "ch.set", "ch": 0 });
        for (k, x) in v.as_object().unwrap() { o[k] = x.clone(); }
        e.handle(&o).unwrap();
    }
    fn a(e: &mut Engine, t: f64) { e.tick(t, 0.1, (0.0, false)); }

    #[test]
    fn un_valore_arriva_piano() {
        let mut e = eng("lava");
        let g = |e: &Engine, k: &str| e.chans[0].cfg.lava.g(k);
        set(&mut e, json!({ "lava": { "scala": 1.0, "tinta": 350.0 } }));
        set(&mut e, json!({ "lava": { "scala": 2.0, "tinta": 10.0, "col": ["#000000"] }, "ramp": 4 }));
        assert_eq!(g(&e, "scala"), 1.0);
        // lo stato e il salvataggio dicono dove arriva
        assert_eq!(e.state()["ch"][0]["lava"]["scala"], 2.0);
        assert_eq!(e.state()["ch"][0]["ramp"], 4.0);
        assert_eq!((&e.model()["channels"][0]["lava"]["scala"], &e.model()["channels"][0]["lava"]["col"][0]), (&json!(2.0), &json!("#000000")));
        a(&mut e, 3.0);
        assert!((g(&e, "scala") - 1.5).abs() < 1e-3);
        // l'angolo passa da 360, non torna indietro
        assert!(g(&e, "tinta") < 0.01 || g(&e, "tinta") > 359.9, "{}", g(&e, "tinta"));
        a(&mut e, 5.1);
        assert_eq!((g(&e, "scala"), g(&e, "tinta"), e.chans[0].cfg.lava.col[0]), (2.0, 10.0, [0.0; 3]));
        assert!(e.state()["ch"][0]["ramp"].is_null());
    }

    #[test]
    fn la_mano_vince() {
        let mut e = eng("linee");
        let g = |e: &Engine, k: &str| e.chans[0].cfg.lne.g(k);
        let (amp, dist) = (g(&e, "amp"), g(&e, "dist"));
        set(&mut e, json!({ "linee": { "amp": amp * 1.5, "dist": dist * 1.2 }, "ramp": 4 }));
        a(&mut e, 2.0);
        set(&mut e, json!({ "linee": { "amp": 0.3 } }));
        a(&mut e, 6.0);
        assert!((g(&e, "amp") - 0.3).abs() < 1e-5 && (g(&e, "dist") - dist * 1.2).abs() < 1e-4);
        // ferma dov'e'
        set(&mut e, json!({ "linee": { "amp": 1.3 }, "ramp": 4 }));
        a(&mut e, 8.0);
        set(&mut e, json!({ "ramp": "stop" }));
        a(&mut e, 20.0);
        assert!((g(&e, "amp") - 0.8).abs() < 1e-3, "{}", g(&e, "amp"));
        // richiamata a meta' strada: va avanti da li', senza salti
        set(&mut e, json!({ "linee": { "amp": 0.0 }, "ramp": 4 }));
        a(&mut e, 22.0);
        let qui = g(&e, "amp");
        set(&mut e, json!({ "linee": { "amp": 1.0 }, "ramp": 4 }));
        assert_eq!(g(&e, "amp"), qui);
        a(&mut e, 24.0);
        assert!((g(&e, "amp") - (qui + 1.0) / 2.0).abs() < 1e-3);
        // una sorgente nuova non lascia rampe a meta'
        set(&mut e, json!({ "src": "lava", "lava": { "scala": 1.7 }, "ramp": 4 }));
        assert_eq!((g(&e, "amp"), e.chans[0].cfg.lava.g("scala")), (1.0, 1.7));
        assert!(e.state()["ch"][0]["ramp"].is_null());
    }

    #[test]
    fn elenchi_e_interruttori() {
        let mut e = eng("linee");
        let g = |e: &Engine, k: &str| e.chans[0].cfg.lne.g(k);
        // n (numero di linee) e' intero ma ha una manopola: si muove; dbass e' un elenco: subito
        set(&mut e, json!({ "linee": { "n": 40, "onm": 1, "mos": 0.6 } }));
        set(&mut e, json!({ "linee": { "n": 80, "dbass": 3, "onm": 0, "mos": 0 }, "ramp": 2 }));
        assert_eq!((g(&e, "n"), g(&e, "dbass"), g(&e, "onm")), (40.0, 3.0, 1.0));
        a(&mut e, 2.0);
        assert_eq!((g(&e, "n"), g(&e, "onm")), (60.0, 1.0));
        a(&mut e, 3.1);
        assert_eq!((g(&e, "n"), g(&e, "onm"), g(&e, "mos")), (80.0, 0.0, 0.0));
    }

    /// ogni manopola si trova, e ogni generatore con le manopole ha le rampe
    #[test]
    fn tutte_le_manopole() {
        use gaia_link::manopole as man;
        let mut c = crate::engine::ChanCfg::default();
        for (g, t) in man::TUTTI {
            let k = if g == "tessuto" { "tes" } else { g };
            assert!(super::CHIAVI.contains(&k), "{g}");
            let n = super::numeri(&mut c, k).unwrap();
            for v in t.iter().flat_map(|x| x.iter()) { assert!(n.num(v.0).is_some(), "{g}: {}", v.0); }
        }
    }
}
