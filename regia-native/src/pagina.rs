//! Base comune delle pagine Tessuto nella Regia nativa (24/12/2026): Lava, Cellule, Testi, Veli, Corde, Creste, Rilievo, Linee, poi le altre.
//! Una pagina e' una tabella di cursori (nomi e limiti del motore), due palette (da cinque a nove colori), i
//! pulsanti, i preset pronti e quelli dell'utente in %LOCALAPPDATA%\\RegiaStandalone\\<file>. Si
//! importa anche il file che la pagina esporta.
//!
//! I preset non toccano l'audio (bersagli e quantita') ne' la qualita' della simulazione: uno show
//! con l'ingresso acceso non si mette a reagire da solo.

use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// chiave del motore, etichetta, minimo, massimo, valore iniziale, unita' (o elenco di scelte)
pub type Par = (&'static str, &'static str, f64, f64, f64, &'static str);

/// cosa fa un pulsante della sezione
pub enum Act {
    /// comando al motore
    Cmd(&'static str),
    /// un aspetto a caso, che entra nella cronologia (riceve l'aspetto di adesso)
    Caso(fn(&Value) -> Value),
    /// cambia qualche cursore, senza cronologia
    Metti(fn(&Value) -> Value),
}

pub struct Pagina {
    /// sorgente e chiave dei parametri nel motore
    pub key: &'static str,
    pub title: &'static str,
    pub note: &'static str,
    pub par: &'static [Par],
    /// scelte di un'unita' ("inv", "tgt", ...): vuoto = numero
    pub scelte: fn(&str) -> &'static [&'static str],
    /// nomi dei colori, palette iniziali
    pub cols: &'static [&'static str],
    pub col_a: &'static [&'static str],
    pub col_b: &'static [&'static str],
    /// testi dell'utente: chiave e valore iniziale. Restano fuori da preset e casuali
    pub testi: &'static [(&'static str, &'static str)],
    /// fuori dai preset, oltre ad audio e qualita'
    pub fissi: &'static [&'static str],
    /// dissolvenza fra palette: nei preset solo se la dicono
    pub dis: &'static str,
    /// valori da dare ai preset della pagina di prima, che non hanno la prima chiave
    pub vecchi: &'static [(&'static str, f64)],
    pub act: &'static [(&'static str, Act)],
    pub palettes: fn() -> Vec<(&'static str, Vec<String>)>,
    pub pal_random: fn() -> Vec<String>,
    pub builtin: fn() -> Vec<(&'static str, Value)>,
    pub file: &'static str,
    pub format: &'static str,
}

pub static PAGINE: [&Pagina; 20] = [&crate::lava::PAGINA, &crate::cellule::PAGINA, &crate::testi::PAGINA, &crate::veli::PAGINA, &crate::corde2::PAGINA, &crate::creste2::PAGINA, &crate::rilievo::PAGINA, &crate::linee::PAGINA, &crate::rette::PAGINA, &crate::fluido::PAGINA, &crate::plexus::PAGINA, &crate::wireframe::PAGINA, &crate::cristalli::PAGINA, &crate::micelio::PAGINA, &crate::tavole::PAGINA, &crate::blob::PAGINA, &crate::spectra2::PAGINA, &crate::griglie::PAGINA, &crate::processi::PAGINA, &crate::dati::PAGINA];
pub const NPAG: usize = PAGINE.len();
/// posizione della pagina di una sorgente
pub fn di(src: &str) -> Option<usize> {
    PAGINE.iter().position(|p| p.key == src)
}

/// scorrere i casuali (cronologia.rs)
pub const HIST: [&str; 2] = ["‹ Precedente", "Successivo ›"];
pub const PAL_ACT: [&str; 4] = ["Casuale", "Mescola", "Successiva", "Scambia A e B"];
const AUDIO: [&str; 8] = ["dbass", "abass", "dmid", "amid", "dhigh", "ahigh", "dkick", "akick"];

/// valori di una pagina su un canale: cursori, palette A e B una dopo l'altra, testi
#[derive(Clone, Debug, PartialEq)]
pub struct Vals {
    pub v: Vec<f64>,
    pub cols: Vec<String>,
    pub testi: Vec<String>,
}
/// valori iniziali di tutte le pagine
pub fn home() -> Vec<Vals> {
    PAGINE.iter().map(|p| p.from(&Value::Null)).collect()
}

// ---------- numeri a caso (pulsanti Casuale) ----------
static RND: AtomicU64 = AtomicU64::new(0);
pub fn rnd() -> f64 {
    let mut x = RND.load(Ordering::Relaxed);
    if x == 0 {
        x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RND.store(x, Ordering::Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}
pub fn r(a: f64, b: f64) -> f64 {
    a + rnd() * (b - a)
}

pub fn hsl(h: f64, s: f64, l: f64) -> String {
    let h = h.rem_euclid(360.0);
    let f = |n: f64| {
        let k = (n + h / 30.0) % 12.0;
        (255.0 * (l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))).round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02x}{:02x}{:02x}", f(0.0), f(8.0), f(4.0))
}
fn scale(h: &str, k: f64) -> String {
    let c = crate::mixer::hex_rgb(h).map(|x| ((x as f64 * k).round()).min(255.0) as u8);
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
pub fn mono(h: &str) -> Vec<String> {
    vec![scale(h, 0.5), h.to_string(), scale(h, 0.06), scale(h, 0.78), scale(h, 0.2)]
}
pub fn pal_shuffle(c: &[String]) -> Vec<String> {
    let mut c = c.to_vec();
    for i in (1..c.len()).rev() {
        let j = ((rnd() * (i + 1) as f64) as usize).min(i);
        c.swap(i, j);
    }
    c
}
fn colori(a: &Value, d: &[&str]) -> Vec<String> {
    d.iter().enumerate().map(|(i, d)| a[i].as_str().and_then(crate::mixer::hex_norm).unwrap_or_else(|| d.to_string())).collect()
}

#[cfg(test)]
thread_local! {
    /// cartella dei test (LOCALAPPDATA e' di tutto il processo, i test girano insieme)
    pub static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// dove stanno i preset salvati (uguali in Standalone e in modalita' progetto)
pub fn cartella() -> PathBuf {
    #[cfg(test)]
    if let Some(d) = TEST_DIR.with(|d| d.borrow().clone()) {
        return d;
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let d = base.join("RegiaStandalone");
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Pagina {
    pub fn is_int(&self, k: usize) -> bool {
        let u = self.par[k].5;
        u == "n" || !(self.scelte)(u).is_empty()
    }
    /// nei limiti, gli interi arrotondati, gli altri al millesimo (al centomillesimo se il cursore e' molto corto)
    pub fn clean(&self, k: usize, v: f64) -> f64 {
        let f = self.par[k];
        if self.is_int(k) { return v.round().clamp(f.2, f.3); }
        let q = if f.3 - f.2 < 0.1 { 1e5 } else { 1e3 };
        (v.clamp(f.2, f.3) * q).round() / q
    }
    pub fn text(&self, k: usize, v: f64) -> String {
        let u = self.par.get(k).map(|f| f.5).unwrap_or("");
        let s = (self.scelte)(u);
        if !s.is_empty() {
            return s[(v.round().max(0.0) as usize).min(s.len() - 1)].into();
        }
        match u {
            "n" => format!("{v:.0}"),
            "°" => format!("{v:.0}°"),
            "°/s" => format!("{v:.1}°/s"),
            "s" => format!("{v:.1} s"),
            "px" => format!("{v:.1} px"),
            "Hz" | "dB" | "bpm" | "colpi" => format!("{v:.0} {u}"),
            "x" => format!("{v:.2}×"),
            "%" => format!("{v:.1}%"),
            "3" => format!("{v:.3}"),
            "4" => format!("{v:.4}"),
            _ => format!("{v:.2}"),
        }
    }
    /// valori e palette dallo stato del motore
    pub fn from(&self, o: &Value) -> Vals {
        Vals {
            v: self.par.iter().map(|f| o[f.0].as_f64().unwrap_or(f.4)).collect(),
            cols: [colori(&o["col"], self.col_a), colori(&o["colB"], self.col_b)].concat(),
            testi: self.testi.iter().map(|t| o[t.0].as_str().unwrap_or(t.1).to_string()).collect(),
        }
    }
    /// tutti i parametri, palette comprese
    pub fn snapshot(&self, x: &Vals) -> Value {
        let mut o: Map<String, Value> = self.par.iter().zip(&x.v).map(|(f, v)| (f.0.to_string(), json!(v))).collect();
        o.insert("col".into(), json!(x.cols[..self.cols.len()]));
        o.insert("colB".into(), json!(x.cols[self.cols.len()..]));
        Value::Object(o)
    }
    /// la palette dopo quella data (la prima se non e' nell'elenco)
    pub fn pal_next(&self, c: &[String]) -> Vec<String> {
        let all = (self.palettes)();
        let i = all.iter().position(|p| p.1 == c).map(|i| (i + 1) % all.len()).unwrap_or(0);
        all[i].1.clone()
    }

    // ---------- preset ----------
    /// il parametro sta nei preset
    fn nei_preset(&self, k: &str) -> bool {
        !AUDIO.contains(&k) && k != "res" && !self.fissi.contains(&k)
    }
    fn path(&self) -> PathBuf {
        cartella().join(self.file)
    }
    fn saved(&self) -> Vec<(String, Value)> {
        let txt = std::fs::read_to_string(self.path()).unwrap_or_default();
        let v: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
        v["presets"].as_array().map(|a| a.iter().filter_map(|p| Some((p["name"].as_str()?.to_string(), p[self.key].clone()))).collect()).unwrap_or_default()
    }
    fn store(&self, list: &[(String, Value)]) -> Result<(), String> {
        let v = json!({ "format": self.format, "presets": list.iter().map(|(n, c)| json!({ "name": n, self.key: c })).collect::<Vec<_>>() });
        let tmp = self.path().with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, self.path()).map_err(|e| e.to_string())
    }
    /// solo le chiavi che il motore conosce (senza audio, qualita' e fissi), piu' le palette
    pub fn keep(&self, o: &Value) -> Value {
        let mut m = Map::new();
        if let Some(src) = o.as_object() {
            for f in self.par.iter().filter(|f| self.nei_preset(f.0)) {
                if let Some(x) = src.get(f.0).and_then(|x| x.as_f64()).filter(|x| x.is_finite()) {
                    m.insert(f.0.into(), json!(x));
                }
            }
            for (k, d) in [("col", self.col_a), ("colB", self.col_b)] {
                if src.get(k).is_some_and(|a| a.is_array()) {
                    m.insert(k.into(), json!(colori(&src[k], d)));
                }
            }
        }
        Value::Object(m)
    }
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = (self.builtin)().iter().map(|b| b.0.to_string()).collect();
        for (n, _) in self.saved() {
            if !v.contains(&n) {
                v.push(n);
            }
        }
        v
    }
    pub fn is_builtin(&self, name: &str) -> bool {
        (self.builtin)().iter().any(|b| b.0 == name)
    }
    /// come "applica" della pagina: i valori iniziali (palette comprese), poi quelli del preset
    pub fn full(&self, p: &Value) -> Value {
        let mut o = Map::new();
        for f in self.par.iter().filter(|f| self.nei_preset(f.0) && f.0 != self.dis) {
            o.insert(f.0.into(), json!(f.4));
        }
        o.insert("col".into(), json!(self.col_a));
        o.insert("colB".into(), json!(self.col_b));
        if let Value::Object(p) = self.keep(p) {
            o.extend(p);
        }
        Value::Object(o)
    }
    pub fn get(&self, name: &str) -> Option<Value> {
        if let Some(b) = (self.builtin)().into_iter().find(|b| b.0 == name) {
            return Some(self.full(&b.1));
        }
        self.saved().into_iter().find(|s| s.0 == name).map(|s| self.full(&s.1))
    }
    pub fn save(&self, name: &str, o: &Value) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("scrivi un nome per il preset".into());
        }
        if self.is_builtin(name) {
            return Err(format!("«{name}» è un preset pronto: scegli un altro nome"));
        }
        let mut list = self.saved();
        list.retain(|s| s.0 != name);
        list.push((name.chars().take(64).collect(), self.keep(o)));
        self.store(&list)
    }
    pub fn delete(&self, name: &str) -> Result<(), String> {
        if self.is_builtin(name) {
            return Err("i preset pronti non si eliminano".into());
        }
        let mut list = self.saved();
        let n = list.len();
        list.retain(|s| s.0 != name);
        if list.len() == n {
            return Err("preset non trovato".into());
        }
        self.store(&list)
    }
    /// importa il nostro formato o il file esportato dalla pagina (un oggetto: nome -> parametri)
    pub fn import(&self, txt: &str) -> Result<usize, String> {
        let v: Value = serde_json::from_str(txt).map_err(|_| "il file non è JSON".to_string())?;
        let items: Vec<(String, Value)> = if v["format"].as_str() == Some(self.format) {
            v["presets"].as_array().map(|a| a.iter().filter_map(|p| Some((p["name"].as_str()?.to_string(), self.keep(&p[self.key])))).collect()).unwrap_or_default()
        } else if let Some(o) = v.as_object().filter(|o| !o.contains_key("format")) {
            o.iter()
                .filter(|(n, p)| p.is_object() && !n.trim().is_empty())
                .map(|(n, p)| {
                    let mut k = self.keep(p);
                    if let (Some(m), Some(f)) = (k.as_object_mut().filter(|m| !m.is_empty()), self.vecchi.first()) {
                        if !m.contains_key(f.0) {
                            m.extend(self.vecchi.iter().map(|x| (x.0.to_string(), json!(x.1))));
                        }
                    }
                    (n.trim().chars().take(64).collect(), k)
                })
                .collect()
        } else {
            return Err(format!("formato sconosciuto (serve il file della pagina {} o {})", self.title, self.format));
        };
        let items: Vec<(String, Value)> = items.into_iter().filter(|(_, p)| p.as_object().is_some_and(|o| !o.is_empty())).collect();
        if items.is_empty() {
            return Err("nessun preset nel file".into());
        }
        let mut list = self.saved();
        for (n, c) in &items {
            let n = if self.is_builtin(n) { format!("{n} (importato)") } else { n.clone() };
            list.retain(|s| s.0 != n);
            list.push((n, c.clone()));
        }
        self.store(&list)?;
        Ok(items.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generatori_nella_lista_dell_app_show() {
        // un generatore nuovo della Regia va aggiunto anche in gaia-link, se no lo Show manda un canale vuoto
        use gaia_link::regia::{CH_PARTS, GENS};
        for p in PAGINE {
            assert!(GENS.contains(&p.key) && CH_PARTS.contains(&p.key), "{}", p.key);
        }
        for g in crate::mixer::GENS.iter().chain(crate::show::GENS.iter()) {
            assert!(GENS.contains(&g.0), "{}", g.0);
        }
    }

    /// file esportati davvero dalle pagine della Regia web v66 con i cursori a caso (30/12/2026)
    fn esportato(key: &str) -> String {
        std::fs::read_to_string(format!("{}/prove/preset/{key}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn preset_esportati_dalla_regia_web() {
        let dir = std::env::temp_dir().join(format!("gaia-pre-web-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        TEST_DIR.with(|d| *d.borrow_mut() = Some(dir.clone()));
        let mut persi = Vec::new();
        for p in PAGINE {
            let txt = esportato(p.key);
            let web: Value = serde_json::from_str(&txt).unwrap();
            p.import(&txt).unwrap();
            for (n, o) in web.as_object().unwrap() {
                let q = p.get(n).unwrap();
                for (k, x) in o.as_object().unwrap() {
                    // cose che il motore non ha: snare e taratura, SVG caricati a mano, pausa, adattamento, trascinare col mouse
                    if matches!(k.as_str(), "asnare" | "dsnare" | "rkick" | "rsnare" | "gs" | "nsvg" | "svgn" | "pau" | "pull" | "fit") { continue; }
                    if AUDIO.contains(&k.as_str()) || k == "res" || p.fissi.contains(&k.as_str()) { continue; }
                    let ok = match x.as_f64() {
                        Some(x) => p.par.iter().position(|f| f.0 == k).is_some_and(|j| (p.clean(j, x) - x).abs() < 1e-3 && q[k] == json!(x)),
                        None => q[k] == *x,
                    };
                    if !ok { persi.push(format!("{} {k}: web {x} app {}", p.key, q[k])); }
                }
            }
        }
        TEST_DIR.with(|d| *d.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(persi.is_empty(), "{}", persi.join("\n"));
    }

    #[test]
    fn pagine_in_ordine() {
        for p in PAGINE {
            // i cursori hanno chiavi diverse e valori iniziali nei limiti; ogni scelta ha il suo nome
            for (k, f) in p.par.iter().enumerate() {
                assert_eq!(p.par.iter().filter(|g| g.0 == f.0).count(), 1, "{} {}", p.key, f.0);
                assert!(f.2 <= f.4 && f.4 <= f.3, "{} {}", p.key, f.0);
                let s = (p.scelte)(f.5);
                assert!(s.is_empty() || s.len() == f.3 as usize + 1, "{} {}", p.key, f.0);
                assert_eq!(p.clean(k, f.4), f.4, "{} {}", p.key, f.0);
            }
            // i preset pronti usano solo cose che il motore conosce
            for (n, b) in (p.builtin)() {
                assert_eq!(p.keep(&b).as_object().unwrap().len(), b.as_object().unwrap().len(), "{} {n}", p.key);
            }
            // i casuali stanno nei limiti
            let ora = p.keep(&p.snapshot(&p.from(&Value::Null)));
            for (n, a) in p.act {
                let (Act::Caso(f) | Act::Metti(f)) = a else { continue };
                for _ in 0..200 {
                    for (k, v) in f(&ora).as_object().unwrap() {
                        let Some(i) = p.par.iter().position(|x| x.0 == k) else { continue };
                        let v = v.as_f64().unwrap();
                        assert!((p.par[i].2..=p.par[i].3).contains(&v), "{} {n}: {k} = {v}", p.key);
                    }
                }
            }
        }
    }
}
