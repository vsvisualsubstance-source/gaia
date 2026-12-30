//! Tessuto Micelio (28/12/2026): la pagina "Tessuto Micelio" della Regia web v56 (blocco tesdata, tes_micelio) portata
//! nel motore come generatore "micelio". Da 260 mila a 4 milioni di particelle che lasciano una traccia e la annusano:
//! veli che si piegano o un fisario che cammina, in dodici varianti. Tutto sulla scheda, senza thread.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "micelio" in ch.set), piu' la `scritta` che attira il micelio.
//! La variante porta con se' il suo genoma: se arriva `vari`, i geni che non sono nel messaggio prendono i suoi valori.
//! L'audio viene dalle bande del motore (niente snare) e parte a zero; col kick sull'onda d'urto parte un'onda.
//! Non ci sono l'immagine come nutrimento, il tocco, l'uscita SVG e i "comandi a colpi".
//!
//! Luce e grandezza di ogni particella si calcolano una volta sola in una texture; poi si disegnano come punti da un
//! pixel, o come quadratini quando sono piu' grandi: cosi' un milione di particelle costa meno che nella pagina.

use crate::catena::F16;
use crate::chiusa::{self, Chiusa, Fine};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use ab_glyph::{point, Font, PxScale, ScaleFont};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{mpsc, Arc};

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 113] = [
    // Forma
    n("vari", 0.0, 0.0, 11.0), n("num", 2.0, 0.0, 4.0), n("seme", 1.0, 0.0, 999.0), f("der", 0.35, 0.0, 1.0), n("auto", 0.0, 0.0, 1.0), n("autot", 40.0, 5.0, 180.0), f("pas", 2.5, 0.1, 20.0),
    // Velo
    n("mot", 0.0, 0.0, 1.0), f("amp", 0.33, 0.0, 1.0), f("pie", 0.9, 0.0, 1.0), f("mol", 0.05, 0.005, 0.3), f("curs", 1.25, 0.3, 8.0), f("rug", 0.52, 0.0, 1.0), f("gra", 0.85, 0.0, 2.0), f("cur", 0.5, 0.0, 2.0), f("curv", 0.5, 0.0, 3.0), f("att", 0.35, 0.0, 1.5), f("fog", 1.02, 0.4, 1.6),
    // Fisario
    f("sd0", 14.0, 1.0, 120.0), f("sd1", 40.0, -100.0, 200.0), f("sde", 1.0, 0.1, 4.0), f("sa0", 30.0, 0.0, 180.0), f("sa1", 0.0, -120.0, 120.0), f("ra0", 25.0, 0.0, 180.0), f("ra1", 0.0, -120.0, 120.0), f("md0", 1.0, 0.1, 8.0), f("md1", 0.0, -6.0, 12.0), f("tre", 0.05, 0.0, 1.0), f("folla", 0.0, 0.0, 3.0),
    // Traccia
    n("tris", 1.0, 0.0, 3.0), f("dec", 0.9, 0.5, 0.995), f("dif", 0.5, 0.0, 1.0), f("varz", 0.3, 0.0, 1.0), f("vars", 1.6, 0.3, 8.0), n("spec", 0.0, 0.0, 2.0), f("ost", 1.0, -1.0, 3.0),
    // Nascita
    n("nas", 0.0, 0.0, 5.0), n("spo", 7.0, 1.0, 40.0), f("ric", 0.0, 0.0, 3.0), n("bor", 1.0, 0.0, 1.0),
    // Nutrimento
    n("nut", 0.0, 0.0, 5.0), f("nutf", 0.6, 0.0, 2.0), f("nutd", 1.0, 0.1, 2.0),
    // Aspetto
    f("dimp", 1.1, 0.4, 6.0), f("veli", 0.95, 0.4, 2.0), f("corpo", 0.7, 0.0, 2.0), f("riv", 0.0, 0.0, 1.0), f("laz", 40.0, -180.0, 180.0), f("lel", 40.0, 5.0, 89.0), f("vol", 0.12, 0.0, 1.5), f("ril", 0.15, -1.0, 1.0), f("scin", 0.05, 0.0, 1.0), f("puls", 0.0, 0.0, 1.0),
    // Colore delle zone
    n("colm", 0.0, 0.0, 3.0), f("cols", 1.1, 0.2, 5.0), f("colv", 0.35, 0.0, 3.0), f("nod", 0.25, 0.0, 1.0),
    // Camera
    f("orto", 0.0, 0.0, 1.0), f("yaw", 0.0, -180.0, 180.0), f("pit", 0.0, -89.0, 89.0), f("rol", 0.0, -180.0, 180.0), f("dist", 2.1, 0.15, 8.0), f("fov", 50.0, 15.0, 120.0), f("mirx", 0.0, -2.0, 2.0), f("miry", 0.0, -1.5, 1.5), f("esp", 0.0, 0.0, 1.0), f("orb", 0.0, -60.0, 60.0), f("gir", 0.0, -60.0, 60.0), f("vaga", 0.05, 0.0, 1.0), f("fuoco", 2.1, 0.15, 8.0), f("sfoc", 0.0, 0.0, 2.0), n("copie", 1.0, 1.0, 8.0),
    // RGB e mosh
    f("sep", 0.0, 0.0, 60.0), f("sepa", 0.0, -180.0, 180.0), f("sepv", 0.7, 0.0, 2.0), f("mos", 0.0, 0.0, 1.0), f("mosb", 16.0, 4.0, 96.0),
    // Blur
    n("blut", 0.0, 0.0, 2.0), f("blu", 0.0, 0.0, 60.0), f("blua", 0.0, -180.0, 180.0), f("sfu", 1.0, 0.0, 1.0),
    // Scia e bagliore
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 1.0, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.15, 0.0, 2.0), f("nucleo", 0.08, 0.0, 1.0), f("inte", 1.0, 0.1, 4.0), f("neb", 0.1, 0.0, 2.0),
    // Colore
    n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0), f("sat", 1.15, 0.0, 2.0), f("contr", 1.05, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5), f("lim", 0.4, 0.0, 1.0), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0),
    // palette, velocita' generale, forza dell'onda, quali varianti nel cambio automatico
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("speed", 0.9, 0.0, 3.0), f("peso", 0.35, 0.0, 1.5), n("tipo", 0.0, 0.0, 2.0),
    // spunte: blur, mosh, fondo nero
    n("onb", 0.0, 0.0, 1.0), n("onm", 0.0, 0.0, 1.0), n("nero", 1.0, 0.0, 1.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 2.0, 0.0, 27.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 8.0, 0.0, 27.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 9.0, 0.0, 27.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 6.0, 0.0, 27.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 28] = ["", "passo", "amp", "senso", "svolta", "att", "onda", "semina", "spe", "scin", "dimp", "corpo", "ril", "gcol", "nutf", "luce", "inte", "zoom", "rot", "scossa", "bag", "scia", "tinta", "inv", "mix", "sep", "mos", "blu"];
/// il genoma di una variante: solo questi parametri, il resto dell'aspetto resta
pub const GENI: [&str; 32] = ["mot", "amp", "pie", "mol", "curs", "rug", "gra", "cur", "curv", "att", "fog", "sd0", "sd1", "sde", "sa0", "sa1", "ra0", "ra1", "md0", "md1", "tre", "folla", "dec", "dif", "varz", "vars", "spec", "ost", "nas", "spo", "ric", "bor"];
/// veli, veli annodati, fulmini, seta, tele, radici, rete, cordoni, spore, colonie, labirinto, corallo
pub const GEN: [&[(&str, f32)]; 12] = [
    &[],
    &[("amp", 0.28), ("curs", 1.55), ("rug", 0.58), ("cur", 0.3), ("pie", 0.88), ("att", 0.5), ("sd0", 18.0)],
    &[("amp", 0.27), ("curs", 1.0), ("rug", 0.5), ("gra", 1.0), ("cur", 0.35), ("pie", 0.6), ("att", 0.35), ("sd0", 8.0), ("curv", 0.6)],
    &[("amp", 0.6), ("curs", 0.8), ("rug", 0.3), ("gra", 0.8), ("cur", 0.7), ("pie", 1.0), ("att", 0.1), ("varz", 0.1), ("curv", 0.35)],
    &[("amp", 0.16), ("curs", 3.0), ("rug", 0.55), ("gra", 1.1), ("cur", 0.1), ("pie", 0.6), ("att", 0.7), ("sd0", 24.0), ("dec", 0.93)],
    &[("mot", 1.0), ("nas", 3.0), ("spo", 5.0), ("ric", 0.08), ("bor", 1.0), ("amp", 0.12), ("curs", 1.6), ("sd0", 24.0), ("sd1", 0.0), ("sa0", 26.0), ("ra0", 13.0), ("md0", 2.6), ("dec", 0.945), ("dif", 0.4), ("tre", 0.25), ("varz", 0.4), ("folla", 3.0)],
    &[("mot", 1.0), ("amp", 0.05), ("sd0", 26.0), ("sd1", 10.0), ("sa0", 45.0), ("ra0", 45.0), ("md0", 1.2), ("dec", 0.92), ("bor", 0.0)],
    &[("mot", 1.0), ("amp", 0.1), ("sd0", 60.0), ("sd1", 60.0), ("sa0", 22.0), ("ra0", 12.0), ("md0", 2.0), ("dec", 0.94), ("dif", 0.8), ("bor", 0.0)],
    &[("mot", 1.0), ("nas", 3.0), ("spo", 14.0), ("ric", 1.2), ("bor", 1.0), ("amp", 0.4), ("curs", 2.0), ("sd0", 16.0), ("sd1", 0.0), ("sa0", 40.0), ("ra0", 18.0), ("md0", 2.2), ("dec", 0.9), ("tre", 0.5), ("varz", 0.5), ("folla", 2.0)],
    &[("mot", 1.0), ("spec", 2.0), ("ost", 1.2), ("amp", 0.05), ("sd0", 30.0), ("sd1", 20.0), ("sa0", 45.0), ("ra0", 35.0), ("md0", 1.3), ("dec", 0.93), ("bor", 0.0)],
    &[("mot", 1.0), ("amp", 0.0), ("sd0", 18.0), ("sd1", 0.0), ("sa0", 90.0), ("ra0", 60.0), ("md0", 0.8), ("dec", 0.9), ("dif", 0.8), ("bor", 0.0), ("varz", 0.15)],
    &[("mot", 1.0), ("nas", 1.0), ("ric", 0.08), ("bor", 1.0), ("amp", 0.12), ("curs", 3.0), ("sd0", 15.0), ("sd1", 0.0), ("sa0", 48.0), ("sa1", 0.0), ("ra0", 32.0), ("ra1", 0.0), ("md0", 2.2), ("dec", 0.94), ("dif", 0.5), ("tre", 0.2), ("varz", 0.5), ("vars", 2.5), ("folla", 3.0)],
];
/// "Spettro: una banda per zona" e "Onda d'urto"
pub const SPE: usize = 8;
const ONDA: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// tre tinte che si danno il cambio nelle zone, nodi, fondo
    const COL_A: &'static [&'static str] = &["#12e07a", "#9be04a", "#1aa8c8", "#c8ffb0", "#000000"];
    const COL_B: &'static [&'static str] = &["#ff0a96", "#7a1cff", "#ff2a50", "#ff8ad8", "#000000"];
    const CMD: &'static [&'static str] = &["rinasci", "taglio"];
    fn dopo(o: &Map<String, Value>, v: &mut [f32]) {
        let ix = P::ix;
        if o.contains_key("vari") {
            let g = v[ix("vari")] as usize;
            for k in GENI { if !o.contains_key(k) { v[ix(k)] = gene(g, k); } }
        }
        // come le spunte della pagina: chi chiede blur o mosh li accende
        for (k, on, t) in [("blu", "onb", 27.0), ("mos", "onm", 26.0)] {
            if o.contains_key(on) { continue; }
            if (o.contains_key(k) && v[ix(k)] > 0.0) || ["dbass", "dmid", "dhigh", "dkick"].iter().any(|d| o.contains_key(*d) && v[ix(d)] == t) { v[ix(on)] = 1.0; }
        }
    }
}
type P = Pag<D>;
fn gene(vari: usize, k: &str) -> f32 { GEN[vari.min(GEN.len() - 1)].iter().find(|g| g.0 == k).map_or_else(|| PARAMS[P::ix(k)].1, |g| g.1) }

/// parametri di un canale: i cursori, le palette e la scritta
#[derive(Clone, Debug, PartialEq)]
pub struct Micelio { pub p: P, pub scritta: Arc<str> }
impl Default for Micelio { fn default() -> Self { Self { p: P::default(), scritta: "MICELIO".into() } } }
impl Micelio {
    /// come le altre pagine; "reset" lascia la scritta
    pub fn apply(&mut self, v: &Value) {
        self.p.apply(v);
        if let Some(s) = v["scritta"].as_str() { if *self.scritta != *s { self.scritta = s.chars().take(200).collect::<String>().into(); } }
    }
    pub fn json(&self) -> Value { let mut v = self.p.json(); v["scritta"] = json!(&*self.scritta); v }
    #[cfg(test)]
    pub fn g(&self, k: &str) -> f32 { self.p.g(k) }
    pub fn punta(&self, t: usize) -> bool { self.p.punta(t) }
}

// ---------- nutrimento: una mappa che attira ---------- 

#[derive(Clone, Debug, PartialEq)]
struct Cibo { nut: usize, dim: f32, seme: f32, asp: f32, testo: Arc<str> }
const HC: usize = 360;
/// un byte per punto; la riga 0 e' in basso, come le particelle
fn mappa(c: &Cibo) -> (usize, Vec<u8>) {
    let (h, w) = (HC, ((HC as f32 * c.asp / 2.0).round() as usize * 2).clamp(16, 2048));
    let (hf, wf, d) = (h as f32, w as f32, c.dim);
    let mut m = vec![0f32; w * h];
    let r1 = |p: f32| { let p = (p * 0.1031).rem_euclid(1.0); let p = p * (p + 33.33); (p * (p + p)).rem_euclid(1.0) };
    let r = |i: usize, j: usize| r1(i as f32 * 17.13 + j as f32 * 5.7 + c.seme * 3.1 + 1.0);
    let mut disco = |x: f32, y: f32, q: f32| {
        for j in ((y - q - 1.0).max(0.0) as usize)..((y + q + 2.0).clamp(0.0, hf) as usize) { for i in ((x - q - 1.0).max(0.0) as usize)..((x + q + 2.0).clamp(0.0, wf) as usize) {
            let a = (q + 0.5 - (i as f32 + 0.5 - x).hypot(j as f32 + 0.5 - y)).clamp(0.0, 1.0);
            let z = &mut m[(h - 1 - j) * w + i];
            *z = z.max(a);
        } }
    };
    let tr = 2.5 * d;
    match c.nut {
        1 => for i in 0..14 { disco((0.06 + 0.88 * r(i, 1)) * wf, (0.08 + 0.84 * r(i, 2)) * hf, (5.0 + 10.0 * r(i, 3)) * d); },
        2 => for i in 1..5 { let q = i as f32 * 42.0 * d; let k = (q * 3.2) as usize + 8; for a in 0..k { let (s, co) = (a as f32 / k as f32 * std::f32::consts::TAU).sin_cos(); disco(wf / 2.0 + co * q, hf / 2.0 + s * q, tr); } },
        3 => {
            let q = 60.0 * d;
            let mut x = (wf / 2.0) % q;
            while x < wf { for j in 0..h / 2 { disco(x, j as f32 * 2.0, tr); } x += q; }
            let mut y = (hf / 2.0) % q;
            while y < hf { for i in 0..w / 2 { disco(i as f32 * 2.0, y, tr); } y += q; }
        }
        4 => for i in 0..9 {
            let p: [(f32, f32); 4] = std::array::from_fn(|k| (r(i, 4 + k * 2) * wf, r(i, 5 + k * 2) * hf));
            for t in 0..=700 { let t = t as f32 / 700.0; let s = 1.0 - t; let b = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]; disco((0..4).map(|k| b[k] * p[k].0).sum(), (0..4).map(|k| b[k] * p[k].1).sum(), tr); }
        },
        5 => {
            let righe: Vec<&str> = if c.testo.trim().is_empty() { vec!["MICELIO"] } else { c.testo.trim().split(['|', '\n']).collect() };
            if let Some(font) = crate::lettere::carica(4, "").into_iter().next() {
                let larga = |t: &str, s: f32| { let q = font.as_scaled(PxScale::from(s)); t.chars().map(|c| q.h_advance(font.glyph_id(c))).sum::<f32>() };
                // il corpo del canvas e' l'em, quello di ab_glyph l'altezza del carattere
                let em = font.height_unscaled() / font.units_per_em().unwrap_or(1000.0);
                let l = righe.iter().map(|t| larga(t, 200.0 * em)).fold(1.0, f32::max);
                let fz = (200.0 * wf * 0.9 / l).min(hf * 0.85 / righe.len() as f32) * d.min(1.4);
                for (i, t) in righe.iter().enumerate() {
                    let mut x = wf / 2.0 - larga(t, fz * em) / 2.0;
                    let y = hf / 2.0 + (i as f32 - (righe.len() - 1) as f32 / 2.0) * fz * 0.95 + fz * 0.36;
                    for c in t.chars() {
                        let g = font.glyph_id(c);
                        if let Some(o) = font.outline_glyph(g.with_scale_and_position(PxScale::from(fz * em), point(x, y))) {
                            let b = o.px_bounds();
                            o.draw(|a, e, v| { let (px, py) = (b.min.x as i32 + a as i32, b.min.y as i32 + e as i32); if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h { let z = &mut m[(h - 1 - py as usize) * w + px as usize]; *z = z.max(v); } });
                        }
                        x += font.as_scaled(PxScale::from(fz * em)).h_advance(g);
                    }
                }
            }
        }
        _ => {}
    }
    // bordi morbidi: gaussiana da tre punti
    let k: Vec<f32> = (-8i32..=8).map(|i| (-(i * i) as f32 / 18.0).exp()).collect();
    let tot: f32 = k.iter().sum();
    let passa = |a: &[f32], dx: usize, n: usize, x: usize, i: usize| k.iter().enumerate().map(|(j, q)| q * a[i + (x as i32 + j as i32 - 8).clamp(0, n as i32 - 1) as usize * dx - x * dx]).sum::<f32>() / tot;
    let a: Vec<f32> = (0..w * h).map(|i| passa(&m, 1, w, i % w, i)).collect();
    (w, (0..w * h).map(|i| (passa(&a, w, h, i / w, i) * 255.0).round().clamp(0.0, 255.0) as u8).collect())
}

// ---------- shader delle particelle ----------

/// numeri dello shader, in fila; poi i vec4
const CAMPI: [&str; 84] = [
    "h", "tt", "asp", "nsp", "ost", "sd0", "sd1", "sde", "sa0", "sa1", "ra0", "ra1", "md0", "md1", "tre", "varz", "vars", "folla", "nutf", "bor", "nas", "spo", "ric", "bur", "seme", "kpas", "ksd", "kra", "mot", "amp", "pie", "mol", "att", "fog",
    "curs", "rug", "gra", "cur", "tm", "dep", "colm", "cols", "colt", "gcol", "nod", "spe", "F", "dist", "orto", "dimp", "px", "liv", "vol", "ril", "sfoc", "fuoco", "scin", "ts", "neb", "puls", "ondal", "rx", "ry", "uno", "W", "H", "aspv", "caso",
    "dx", "dy", "dif", "dec", "ex", "ey", "ez", "nx", "ny", "sal", "z1", "z2", "z3", "z4", "z5", "z6",
];
/// onde, vista, colori, spettro
const VEC: usize = 4 + 3 + 5 + 16;
const NU: usize = CAMPI.len() + VEC * 4;

const SH_PAR: &str = r#"
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var rip: sampler;
@group(0) @binding(2) var S: texture_2d<f32>;
@group(0) @binding(3) var T: texture_2d<f32>;
@group(0) @binding(4) var FD: texture_2d<f32>;
@group(0) @binding(5) var FL: texture_2d<f32>;
fn md(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2<f32>(1.0, 0.0)), f.x), mix(h2(i + vec2<f32>(0.0, 1.0)), h2(i + 1.0), f.x), f.y);
}
fn fb(p: vec2<f32>) -> f32 { return vn(p) * 0.6 + vn(p * 2.1 + 7.3) * 0.28 + vn(p * 4.3 + 1.7) * 0.12; }
fn chi(w: f32) -> vec4<f32> { let k = md(floor(w), u.nsp); return select(select(vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), k < 1.5), vec4<f32>(1.0, 0.0, 0.0, 0.0), k < 0.5); }
fn cs(a: f32) -> vec2<f32> { return vec2<f32>(cos(a), sin(a)); }

// particelle nuove: una griglia mossa a caso
@fragment fn fs_ini(i: VOut) -> @location(0) vec4<f32> {
    let q = i.pos.xy;
    let r = vec4<f32>(h2(q + u.caso), h2(q.yx + u.caso * 1.7 + 19.0), h2(q * 1.31 + u.caso + 47.0), h2(q.yx * 1.13 + u.caso * 0.7 + 91.0));
    return vec4<f32>((q - 0.5 + r.xy) / vec2<f32>(u.W, u.H), r.z * 6.2832, floor(h2(q * 0.77 + u.caso + 7.0) * 6.0) + r.w * 0.996);
}

// campo che piega il velo
fn h33(q: vec3<f32>) -> vec3<f32> { var p = fract(q * vec3<f32>(0.1031, 0.1030, 0.0973)); p += dot(p, p.yxz + 33.33); return fract((p.xxy + p.yxx) * p.zyx) * 2.0 - 1.0; }
fn ga(i: vec3<f32>, f: vec3<f32>, k: vec3<f32>) -> f32 { return dot(h33(i + k), f - k); }
fn gn(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = mix(mix(ga(i, f, vec3<f32>(0.0)), ga(i, f, vec3<f32>(1.0, 0.0, 0.0)), w.x), mix(ga(i, f, vec3<f32>(0.0, 1.0, 0.0)), ga(i, f, vec3<f32>(1.0, 1.0, 0.0)), w.x), w.y);
    let b = mix(mix(ga(i, f, vec3<f32>(0.0, 0.0, 1.0)), ga(i, f, vec3<f32>(1.0, 0.0, 1.0)), w.x), mix(ga(i, f, vec3<f32>(0.0, 1.0, 1.0)), ga(i, f, vec3<f32>(1.0, 1.0, 1.0)), w.x), w.y);
    return mix(a, b, w.z);
}
fn po(q: vec2<f32>, k: f32) -> f32 {
    var s = 0.0;
    var a = 1.0;
    var f = 1.0;
    for (var i = 0; i < 5; i++) { s += a * gn(vec3<f32>(q * f + k + f32(i) * 3.7, u.tm * (0.6 + 0.4 * f * 0.5) + k)); f *= 2.07; a *= u.rug * 0.8 / 2.07; }
    return s;
}
@fragment fn fs_campo(i: VOut) -> @location(0) vec4<f32> {
    let q = (i.uv - 0.5) * vec2<f32>(u.asp, 1.0) * u.curs * 1.6 + u.seme * 1.7;
    let e = 0.02;
    let dx = vec2<f32>(e, 0.0);
    let dy = vec2<f32>(0.0, e);
    let a = po(q, 0.0);
    let b = po(q, 41.0);
    let g = vec2<f32>(po(q + dx, 0.0) - a, po(q + dy, 0.0) - a) / e;
    let c = vec2<f32>(po(q + dy, 41.0) - b, b - po(q + dx, 41.0)) / e;
    return vec4<f32>((g * u.gra + c * u.cur) / pow(u.curs, 0.75) * 0.8, 0.0, 1.0);
}

// un passo: ogni particella annusa la traccia davanti a se', gira verso il piu' forte, cammina
fn sn(q0: vec2<f32>, mk: vec4<f32>) -> f32 {
    var q = q0;
    if (u.bor > 0.5) { q = clamp(q, vec2<f32>(0.002), vec2<f32>(0.998)); }
    let t = tx(T, rip, q);
    var a = dot(t, mk);
    a *= exp(-a * u.folla * 0.06);
    return a - u.ost * (t.r + t.g + t.b - a) + u.nutf * tx(FD, rip, q).r * 14.0;
}
fn rr(q: vec2<f32>, k: f32) -> vec3<f32> { return vec3<f32>(h2(q + k * 1.37), h2(q.yx + k * 2.11 + 19.0), h2(q * 1.31 + k * 0.73 + 47.0)); }
fn nasci(q: vec2<f32>) -> vec3<f32> {
    let r = rr(q, u.tt * 7.0 + u.seme);
    let e = rr(q + 91.0, u.tt * 3.0 + u.seme);
    var g = r.z * 6.2832;
    var p = r.xy;
    let ia = vec2<f32>(1.0 / u.asp, 1.0);
    if (u.nas < 0.5) { return vec3<f32>(p, g); }
    if (u.nas < 1.5) { p = 0.5 + cs(g) * ia * sqrt(r.x) * 0.06; }
    else if (u.nas < 2.5) { p = 0.5 + cs(g) * ia * (0.3 + 0.03 * r.x); }
    else if (u.nas < 3.5) { let i = floor(e.x * u.spo); p = vec2<f32>(h2(vec2<f32>(i, u.seme)), h2(vec2<f32>(u.seme + 3.0, i + 9.0))) * 0.86 + 0.07 + cs(g) * ia * sqrt(r.x) * 0.018; }
    else if (u.nas < 4.5) {
        let a = u.asp;
        let s = e.x * (a * 2.0 + 2.0);
        if (s < a) { p = vec2<f32>(s / a, 0.01); } else if (s < 2.0 * a) { p = vec2<f32>((s - a) / a, 0.99); } else if (s < 2.0 * a + 1.0) { p = vec2<f32>(0.01, s - 2.0 * a); } else { p = vec2<f32>(0.99, s - 2.0 * a - 1.0); }
        g = atan2(0.5 - p.y, (0.5 - p.x) * a) + (r.z - 0.5) * 1.6;
    } else {
        for (var i = 0; i < 10; i++) { if (tx(FD, rip, p).r > 0.45) { break; } p = vec2<f32>(h2(p * 917.0 + f32(i) + u.tt), h2(p.yx * 733.0 + f32(i) * 3.1 + u.tt)); }
    }
    return vec3<f32>(p, g);
}
@fragment fn fs_moto(i: VOut) -> @location(0) vec4<f32> {
    let q = i.pos.xy;
    let a = textureLoad(S, vec2<i32>(q), 0);
    var p = a.xy;
    var g = a.z;
    let ia = vec2<f32>(1.0 / u.asp, 1.0);
    let aa = vec2<f32>(u.asp, 1.0);
    let rn = fract(a.w);
    let r = rr(q, u.tt);
    let mk = chi(a.w);
    let h = u.h;
    if (r.x < u.ric * h * 0.01 || rr(q + 5.0, u.tt + 3.0).x < u.bur) { return vec4<f32>(nasci(q), a.w); }
    let d0 = max(dot(tx(T, rip, p), mk), 0.0);
    let x = clamp(d0 * 0.07, 0.0, 1.0);
    let z = (fb(p * aa * u.vars + u.tt * 0.006 + u.seme) - 0.5) * u.varz * 2.4;
    let sx = pow(x + 1e-4, u.sde);
    var v = vec2<f32>(0.0);
    let velo = u.mot < 0.5;
    let sd = max(1.0, (u.sd0 + select(u.sd1 * sx, 0.0, velo)) * u.ksd * exp(z)) / 1080.0;
    if (velo) {
        // ogni particella ha la sua casa nel foglio; il campo la sposta, le vicine la attirano
        let H = ((q - 0.5 + vec2<f32>(h2(q + 3.0), h2(q + 11.0))) / vec2<f32>(u.W, u.H) - 0.5) * u.fog + 0.5;
        let des = H + tx(FL, rip, mix(p, H, u.pie)).xy * u.amp * exp(z * 0.8) * ia;
        v = (des - p) * aa * (1.0 - exp(-u.mol * u.kpas * h * (0.75 + 0.5 * rn))) / h;
        let e = max(vec2<f32>(sd) * ia, vec2<f32>(u.dx, u.dy));
        let G = vec2<f32>(sn(p + vec2<f32>(e.x, 0.0), mk) - sn(p - vec2<f32>(e.x, 0.0), mk), sn(p + vec2<f32>(0.0, e.y), mk) - sn(p - vec2<f32>(0.0, e.y), mk));
        v += G / (length(G) + 1.5 + d0 * 0.35) * u.att * u.mol * (0.006 + 0.006 * rn) * (1.0 - ss(25.0, 90.0, d0));
        v += (r.yz - 0.5) * u.tre * 0.004;
        g = atan2(v.y, v.x + 1e-12);
    } else {
        let sa = (u.sa0 + u.sa1 * x) * exp(-z * 0.45) * 0.01745;
        let ra = (u.ra0 + u.ra1 * x) * u.kra * exp(z * 0.3) * 0.01745;
        let m = (u.md0 + u.md1 * sx) * u.kpas * (0.75 + 0.5 * rn) / 1080.0;
        let F = sn(p + cs(g) * ia * sd, mk);
        let L = sn(p + cs(g + sa) * ia * sd, mk);
        let R = sn(p + cs(g - sa) * ia * sd, mk);
        var gi = 0.0;
        if (F < L && F < R) { gi = select(-ra, ra, r.y < 0.5); } else if (L > F && L > R) { gi = ra; } else if (R > F && R > L) { gi = -ra; }
        g += gi * min(h, 1.6) + (r.z - 0.5) * u.tre * 0.5 * h;
        v = cs(g) * m + tx(FL, rip, p).xy * u.amp * 0.004;
    }
    for (var k = 0; k < 4; k++) {
        let o = u.on[k];
        if (o.w <= 0.0) { continue; }
        let d = (p - 0.5) * aa * 2.0 - o.xy;
        let l = length(d) + 1e-4;
        let c = (l - o.z * 1.5) * 5.0;
        let e = exp(-c * c) * o.w * exp(-o.z * 0.7);
        v += d / l * e * select(0.012, 0.016, velo);
        g += sin(atan2(d.y, d.x) - g) * min(1.0, e * 0.6);
    }
    p += v * ia * h;
    if (velo) { p = clamp(p, vec2<f32>(-0.4), vec2<f32>(1.4)); }
    else if (u.bor > 0.5) {
        if (p.x < 0.004 || p.x > 0.996) { g = 3.14159 - g; p.x = clamp(p.x, 0.004, 0.996); }
        if (p.y < 0.006 || p.y > 0.994) { g = -g; p.y = clamp(p.y, 0.006, 0.994); }
    } else { p = fract(p); }
    return vec4<f32>(p, md(g, 6.28318), a.w);
}

// la traccia: si allarga e svanisce, poi ogni particella ci lascia un punto
@fragment fn fs_diff(i: VOut) -> @location(0) vec4<f32> {
    var s = vec4<f32>(0.0);
    for (var y = -1; y < 2; y++) { for (var x = -1; x < 2; x++) { s += tx(T, rip, i.uv + vec2<f32>(f32(x) * u.dx, f32(y) * u.dy)); } }
    return clamp(mix(tx(T, rip, i.uv), s / 9.0, u.dif) * u.dec, vec4<f32>(0.0), vec4<f32>(120.0));
}
fn posto(i: u32) -> vec2<i32> { let w = u32(u.W); return vec2<i32>(i32(i % w), i32(i / w)); }
// una particella ogni `sal`, a caso nel gruppo: senza file ne' colonne vuote
fn scelta(i: u32) -> vec2<i32> { let k = u32(u.sal); return posto(i * k + ((i * 2654435761u) >> 16u) % k); }
struct DO { @builtin(position) pos: vec4<f32>, @location(0) @interpolate(flat) m: vec4<f32> };
@vertex fn vs_dep(@builtin(vertex_index) i: u32) -> DO {
    let a = textureLoad(S, scelta(i), 0);
    return DO(vec4<f32>(a.x * 2.0 - 1.0, 1.0 - a.y * 2.0, 0.0, 1.0), chi(a.w) * u.dep);
}
@fragment fn fs_dep(i: DO) -> @location(0) vec4<f32> { return i.m; }

// colore di un punto del piano: zone lente, direzione, densita' o specie
fn giro4(t0: f32) -> vec3<f32> {
    let t = fract(t0) * 3.0;
    if (t < 1.0) { return mix(u.C[0].rgb, u.C[1].rgb, ss(0.12, 0.88, t)); }
    if (t < 2.0) { return mix(u.C[1].rgb, u.C[2].rgb, ss(0.12, 0.88, t - 1.0)); }
    return mix(u.C[2].rgb, u.C[0].rgb, ss(0.12, 0.88, t - 2.0));
}
fn zona(p: vec2<f32>) -> f32 { let q = (p - 0.5) * vec2<f32>(u.asp, 1.0) * u.cols; return fb(q + vec2<f32>(u.colt, -u.colt * 0.7) + vn(q * 0.7 - u.colt) * 1.2); }
struct PO { @location(0) p: vec4<f32>, @location(1) c: vec4<f32> };
// posto sul quadro, grandezza e luce di ogni particella
@fragment fn fs_prep(i: VOut) -> PO {
    let id = i.pos.xy;
    let a = textureLoad(S, vec2<i32>(id), 0);
    let t = tx(T, rip, a.xy);
    let d = t.r + t.g + t.b;
    let cz = select(a.xy, ((floor(id) / vec2<f32>(u.W, u.H)) - 0.5) * u.fog + 0.5, u.mot < 0.5);
    var p = vec3<f32>((a.x * 2.0 - 1.0) * u.asp, a.y * 2.0 - 1.0, 0.0);
    if (abs(u.vol) + abs(u.ril) > 0.0005) { p.z = u.vol * (fb(cz * vec2<f32>(u.asp, 1.0) * 1.7 + u.ts * 0.01) - 0.5) * 2.0 + u.ril * (log(1.0 + d) * 0.075 - 0.05) * 2.0; }
    p = vec3<f32>(p.x * u.rx - p.y * u.ry, p.x * u.ry + p.y * u.rx, p.z);
    let r = p - vec3<f32>(u.ex, u.ey, u.ez);
    let q = vec3<f32>(dot(u.V[0].xyz, r), dot(u.V[1].xyz, r), dot(u.V[2].xyz, r));
    let D = mix(-q.z, u.dist, u.orto);
    let n = vec2<f32>(q.x * u.F / u.aspv, q.y * u.F) / max(D, 0.03);
    if (D < 0.03 || max(abs(n.x), abs(n.y)) > 1.1) { return PO(vec4<f32>(2.0, 2.0, 0.0, 0.0), vec4<f32>(0.0)); }
    let co = u.sfoc * u.px * 16.0 * min(abs(1.0 - u.fuoco / D), 2.0) * (1.0 - u.orto);
    let s = max(u.dimp * u.px * mix(clamp(u.dist / D, 0.2, 5.0), 1.0, u.orto), 0.4) + co;
    let ps = max(s, 1.0);
    var e = 0.0;
    for (var k = 0; k < 4; k++) { let o = u.on[k]; if (o.w > 0.0) { let x = (length(p.xy - o.xy) - o.z * 1.5) * 5.0; e += o.w * exp(-x * x - o.z * 0.7); } }
    let sc = step(1.0 - u.scin * 0.012, h2(vec2<f32>(id.x + id.y * 7.0, floor(u.ts * 9.0) + id.y)));
    // tinta
    let z = zona(cz);
    var k = z * 1.5 + u.colt * 0.45;
    if (u.colm > 2.5) { k = md(floor(a.w), max(u.nsp, 1.0)) / 3.0; } else if (u.colm > 1.5) { k = 0.05 + log(1.0 + d) * 0.27; } else if (u.colm > 0.5) { k = a.z / 6.2832 + z * 0.15; }
    var c = mix(giro4(k + u.gcol * (0.33 + 0.3 * z)), u.C[3].rgb, u.nod * ss(3.0, 16.0, d));
    if (u.spe > 0.0) { let b = i32(clamp(z * 1.6 - 0.3, 0.0, 0.99) * 52.0); c *= 0.55 + 1.6 * u.Q[b / 4][b % 4]; }
    c *= u.liv * clamp(pow(2.1 / u.dist, 1.4), 0.6, 5.0) / (1.0 + d * 0.022) * (1.0 + e * u.ondal + sc * 14.0) * (1.0 + u.puls * 0.75 * sin(u.ts * 1.5 - z * 34.0 - log(1.0 + d) * 1.2)) * exp(-u.neb * max(D - u.dist, 0.0) * 1.5);
    // il punto da un pixel porta tutta la luce, il quadratino la divide sulla sua area
    c *= min(s, 1.0) / select(ps * ps, 1.0, u.uno > 0.5);
    return PO(vec4<f32>(n, ps, 1.0), vec4<f32>(c, 1.0));
}
struct QO { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32>, @location(1) @interpolate(flat) c: vec4<f32> };
@vertex fn vs_uno(@builtin(vertex_index) i: u32) -> QO {
    let k = scelta(i);
    return QO(vec4<f32>(textureLoad(S, k, 0).xy, 0.0, 1.0), vec2<f32>(0.0), vec4<f32>(textureLoad(T, k, 0).rgb, 0.0));
}
@vertex fn vs_qua(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> QO {
    let k = scelta(i);
    let p = textureLoad(S, k, 0);
    if (p.w < 0.5) { return QO(vec4<f32>(2.0, 2.0, 2.0, 1.0), vec2<f32>(0.0), vec4<f32>(0.0)); }
    let q = vec2<f32>(f32(v & 1u), f32(v >> 1u)) * 2.0 - 1.0;
    return QO(vec4<f32>(p.xy + q * p.z / vec2<f32>(u.nx, u.ny), 0.0, 1.0), q, vec4<f32>(textureLoad(T, k, 0).rgb, step(2.0, p.z)));
}
@fragment fn fs_pun(i: QO) -> @location(0) vec4<f32> { return vec4<f32>(i.c.rgb * mix(1.0, max(0.0, 1.0 - dot(i.q, i.q)) * 2.0, i.c.w), 1.0); }
"#;
fn sorgente() -> String { format!("{}struct U {{ {}, on: array<vec4<f32>, 4>, V: array<vec4<f32>, 3>, C: array<vec4<f32>, 5>, Q: array<vec4<f32>, 16> }};\n{SH_PAR}", [pagina::VS, pagina::BASE].concat(), CAMPI.map(|c| format!("{c}: f32")).join(", ")) }

// ---------- passaggi sul quadro ----------

const FONDO: &str = "fn bg(p: vec2<f32>) -> vec3<f32> { let n = p * 2.0 - 1.0; return u.fo.rgb * (1.08 - 0.2 * dot(n, n)); }\n";
/// A polvere, B la stessa sciolta: veli, corpo liscio o illuminato in rilievo
const SH_CORPO: &str = r#"
struct U { dx: f32, dy: f32, veli: f32, corpo: f32, riv: f32, inte: f32, lx: f32, ly: f32, lz: f32, z0: f32, z1: f32, z2: f32, fo: vec4<f32> };
fn L(p: vec2<f32>) -> f32 { let c = tx(B, smp, p).rgb; return log(1.0 + 3.0 * max(c.r, max(c.g, c.b))); }
fn cu(c: vec3<f32>, g: f32) -> vec3<f32> { let m = max(c.r, max(c.g, c.b)); if (m > 0.0) { return c * pow(m, g - 1.0); } return c; }
@fragment fn fs_corpo(i: VOut) -> @location(0) vec4<f32> {
    var c = cu(tx(A, smp, i.uv).rgb, u.veli);
    let b = tx(B, smp, i.uv).rgb;
    let l = L(i.uv);
    var k = cu(b, min(u.veli, 1.0) * 0.9);
    if (u.riv > 0.0) {
        let x = vec2<f32>(u.dx * 1.5, 0.0);
        let y = vec2<f32>(0.0, u.dy * 1.5);
        let N = normalize(vec3<f32>(L(i.uv - x) - L(i.uv + x), L(i.uv + y) - L(i.uv - y), 0.09 + 0.12 * l));
        let f = max(dot(N, vec3<f32>(u.lx, u.ly, u.lz)), 0.0);
        k = mix(k, b / max(max(b.r, max(b.g, b.b)), 1e-4) * min(l * 1.5, 1.0) * (0.06 + f * f * 0.95 + pow(f, 24.0) * 0.5), u.riv);
        c *= 1.0 - 0.6 * u.riv;
    }
    return vec4<f32>(bg(i.uv) + (c + k * u.corpo) * u.inte, 1.0);
}
"#;
const CORPO: usize = 0;
/// da qui in poi i passaggi del finale comune
const FINALE: usize = 1;
const GIU: usize = FINALE + chiusa::GIU;
const BLUR: usize = FINALE + chiusa::BLUR;
fn passi() -> Vec<pagina::Passo> {
    let mut v = vec![pagina::passo("fs_corpo", &[SH_CORPO, FONDO], 2, F16)];
    v.extend(chiusa::passi(FONDO, 2));
    v
}

// ---------- pipeline delle particelle ----------

const F32: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
struct Pol { bgl: wgpu::BindGroupLayout, rip: wgpu::Sampler, vuota: Tx, ini: wgpu::RenderPipeline, campo: wgpu::RenderPipeline, moto: wgpu::RenderPipeline, diff: wgpu::RenderPipeline, dep: wgpu::RenderPipeline, prep: wgpu::RenderPipeline, uno: wgpu::RenderPipeline, qua: wgpu::RenderPipeline }
impl Pol {
    fn new(d: &wgpu::Device) -> Self {
        let vis = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let mut e = vec![
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: vis, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        ];
        e.extend((2..6).map(|i| wgpu::BindGroupLayoutEntry { binding: i, visibility: vis, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: i > 2 }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None }));
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("micelio"), entries: &e });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("micelio"), source: wgpu::ShaderSource::Wgsl(sorgente().into()) });
        let somma = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let pipe = |vs, fs, topology, blend: bool, fmt: &[wgpu::TextureFormat]| {
            let t: Vec<_> = fmt.iter().map(|f| Some(wgpu::ColorTargetState { format: *f, blend: blend.then_some(wgpu::BlendState { color: somma, alpha: somma }), write_mask: wgpu::ColorWrites::ALL })).collect();
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs), layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &t }),
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
            })
        };
        use wgpu::PrimitiveTopology::{PointList, TriangleList, TriangleStrip};
        let (r, l) = (wgpu::AddressMode::Repeat, wgpu::FilterMode::Linear);
        Self {
            rip: d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: r, address_mode_v: r, mag_filter: l, min_filter: l, ..Default::default() }), vuota: mk(d, 1, 1, F16),
            ini: pipe("vs_full", "fs_ini", TriangleList, false, &[F32]), campo: pipe("vs_full", "fs_campo", TriangleList, false, &[F16]), moto: pipe("vs_full", "fs_moto", TriangleList, false, &[F32]), diff: pipe("vs_full", "fs_diff", TriangleList, false, &[F16]),
            dep: pipe("vs_dep", "fs_dep", PointList, true, &[F16]), prep: pipe("vs_full", "fs_prep", TriangleList, false, &[F32, F16]), uno: pipe("vs_uno", "fs_pun", PointList, true, &[F16]), qua: pipe("vs_qua", "fs_pun", TriangleStrip, true, &[F16]), bgl,
        }
    }
    /// un giro di disegno: blocco `k` delle uniform, texture S T FD FL, bersagli, cancella o somma
    #[allow(clippy::too_many_arguments)]
    fn giro(&self, g: &mut Ctx, ub: &wgpu::Buffer, k: usize, p: &wgpu::RenderPipeline, tex: [&wgpu::TextureView; 4], su: &[&wgpu::TextureView], cancella: bool, v: u32, i: u32) {
        let mut e = vec![
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: ub, offset: 0, size: std::num::NonZeroU64::new(NU as u64 * 4) }) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.rip) },
        ];
        e.extend(tex.iter().enumerate().map(|(i, t)| wgpu::BindGroupEntry { binding: i as u32 + 2, resource: wgpu::BindingResource::TextureView(t) }));
        let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.bgl, entries: &e });
        let load = if cancella { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
        let at: Vec<_> = su.iter().map(|view| Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })).collect();
        let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("micelio"), color_attachments: &at, ..Default::default() });
        r.set_pipeline(p);
        r.set_bind_group(0, &bg, &[(k * PASSO) as u32]);
        r.draw(0..v, 0..i);
    }
}
/// particelle disegnate in tutto, copie comprese, con la Protezione fps
const POCHE: u32 = 512 * 512;
/// una particella ogni quante si disegna per stare in `POCHE`
fn salto(n: u32, copie: usize) -> u32 { (n * copie.clamp(1, 8) as u32).div_ceil(POCHE).max(1) }
/// piu' particelle di quelle che la Protezione fps lascia: si puo' alleggerire anche se disegna gia' a 720 righe
pub fn pesante(p: &Micelio) -> bool { let (w, h) = LATI[(p.p.g("num") as usize).min(4)]; salto(w * h, p.p.g("copie") as usize) > 1 }

/// blocchi di uniform: quattro passi, otto copie
const PASSO: usize = (NU * 4).next_multiple_of(256);
const BLOCCHI: usize = 12;
const LATI: [(u32, u32); 5] = [(512, 512), (768, 768), (1024, 1024), (2048, 1024), (2048, 2048)];

/// polvere e la stessa sciolta, poi il finale
struct Tele { p: Tx, k: [Tx; 2], fin: Chiusa }
impl Tele {
    fn new(d: &wgpu::Device, dis: (u32, u32)) -> Self {
        let m = |k: u32| mk(d, (dis.0 / k).max(4), (dis.1 / k).max(4), F16);
        Self { p: m(1), k: [m(2), m(2)], fin: Chiusa::new(d, dis) }
    }
}
/// particelle e traccia: si rifanno quando cambiano numero, finezza o formato
struct Colonia { chi: (usize, usize, u32), dim: (u32, u32), s: [Tx; 2], pr: [Tx; 2], t: [Tx; 2], campo: Tx }

struct Ch {
    dis: (u32, u32),
    te: Tele,
    ub: wgpu::Buffer,
    col: Option<Colonia>,
    cibo: Option<Tx>,
    /// l'ultimo nutrimento chiesto
    chiesto: Option<Cibo>,
    chiedi: mpsc::Sender<Cibo>,
    arriva: mpsc::Receiver<(Cibo, usize, Vec<u8>)>,
    /// variante messa dal cambio automatico, e secondi dall'ultimo
    altra: Option<usize>,
    da: f64,
    /// genoma scelto dall'utente, per accorgersi che ha cambiato
    geni: [f32; GENI.len()],
    vari: f32,
    seme: f32,
    nascita: [f32; 2],
    z: [f32; MAXP],
    /// quanta parte rinasce al prossimo passo
    bur: f64,
    ts: f64,
    tm: f64,
    colt: f64,
    tcam: f64,
    oy: f64,
    or: f64,
    gt: f64,
    onde: Vec<[f64; 4]>,
    ult_onda: f64,
    kick: f32,
    picco: f32,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f64 { self.z[P::ix(k)] as f64 }
}

pub struct Gpu {
    kit: Option<(Kit, Pol)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Pol)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader micelio".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Pol::new(&dev))); });
        Self { kit: None, pronto, chans: HashMap::new(), spettro: None }
    }

    /// a ogni frame, prima dei canali
    pub fn begin(&mut self) {
        if self.kit.is_none() { self.kit = self.pronto.try_recv().ok(); }
        if let Some(k) = &mut self.kit { k.0.begin(); }
    }
    /// aspetta gli shader (prove)
    #[cfg(test)]
    pub fn aspetta(&mut self) { if self.kit.is_none() { self.kit = self.pronto.recv().ok(); } }

    /// prepara il frame del canale nella sua texture di uscita. `ear`: bassi, medi, alti, kick. `lite`: Protezione fps,
    /// meno particelle disegnate (stessa luce, la colonia non riparte) e un passo solo per fotogramma
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, w: &Micelio, ear: &[f32; 4], t: f32, out_res: (u32, u32), lite: bool) {
        let Some((kit, pol)) = &mut self.kit else { return };
        let (p, testo) = (&w.p, &w.scritta);
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let geni = |p: &P| GENI.map(|k| p.g(k));
        let c = self.chans.entry(ch).or_insert_with(|| {
            let ((chiedi, lavori), (pronta, arriva)) = (mpsc::channel::<Cibo>(), mpsc::channel());
            // finisce da solo quando il canale se ne va; di tante richieste vale l'ultima
            let _ = std::thread::Builder::new().name("nutrimento micelio".into()).spawn(move || while let Ok(mut c) = lavori.recv() { while let Ok(x) = lavori.try_recv() { c = x; } let (w, m) = mappa(&c); if pronta.send((c, w, m)).is_err() { break; } });
            let mut caso = Caso::new(0x1F83_D9AB ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits());
            Ch {
                dis, te: Tele::new(device, dis), ub: device.create_buffer(&wgpu::BufferDescriptor { label: Some("micelio"), size: (BLOCCHI * PASSO) as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
                col: None, cibo: None, chiesto: None, chiedi, arriva, altra: None, da: 0.0, geni: geni(p), vari: p.g("vari"), seme: p.g("seme"), nascita: [p.g("nas"), p.g("spo")], z: p.v, bur: 0.0,
                ts: 0.0, tm: caso.n() as f64 * 200.0, colt: caso.n() as f64 * 40.0, tcam: caso.n() as f64 * 90.0, oy: 0.0, or: 0.0, gt: 0.0, onde: Vec::new(), ult_onda: -9.0, kick: 1.0, picco: 0.2,
                tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd, caso,
            }
        });
        if c.dis != dis { c.dis = dis; c.te = Tele::new(device, dis); }

        // --- variante: quella scelta, o quella del cambio automatico ---
        let ora = geni(p);
        if p.g("vari") != c.vari || ora != c.geni {
            c.altra = None;
            c.da = 0.0;
            // chi cambia motore rinasce: tutto se ha un posto da cui partire, se no un poco
            if p.g("vari") != c.vari && p.g("mot") > 0.0 { c.bur = if p.g("nas") > 0.0 { 1.0 } else { 0.02 }; }
            if [p.g("nas"), p.g("spo")] != c.nascita && p.g("mot") > 0.0 && p.g("nas") > 0.0 { c.bur = 1.0; }
            (c.vari, c.geni, c.nascita) = (p.g("vari"), ora, [p.g("nas"), p.g("spo")]);
        }
        if p.g("auto") == 0.0 { c.altra = None; c.da = 0.0; }
        let mut v = p.v;
        if let Some(a) = c.altra { for k in GENI { v[P::ix(k)] = gene(a, k); } }
        let gp = |k: &str| v[P::ix(k)] as f64;

        // --- tempo ---
        let m = p.mods(ear);
        // i cursori che non sono un bersaglio non hanno spinta
        let mm = |k: &str| TARGETS.iter().position(|t| *t == k).map_or(0.0, |i| m[i] as f64);
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.tinte.insegui(p, p.g("dis2"), sec);
        let s0 = sec.min(0.05) as f64;
        // i geni arrivano nel tempo del passaggio, il resto subito
        let (kg, kv) = ((1.0 - (-s0 * 3.0 / gp("pas").max(0.05)).exp()) as f32, (1.0 - (-s0 * 6.0).exp()) as f32);
        for (i, q) in PARAMS.iter().enumerate() { c.z[i] = if q.4 { v[i] } else { c.z[i] + (v[i] - c.z[i]) * if GENI.contains(&q.0) { kg } else { kv } }; }
        if c.cmd[1] != p.cmd[1] { for k in ["yaw", "pit", "rol", "dist", "fov", "orto", "mirx", "miry", "fuoco"] { c.z[P::ix(k)] = v[P::ix(k)]; } (c.oy, c.or) = (0.0, 0.0); }
        if c.cmd[0] != p.cmd[0] || c.seq != p.seq { c.bur = 1.0; }
        if c.seme != p.g("seme") { c.seme = p.g("seme"); if gp("mot") > 0.0 { c.bur = 1.0; } }
        (c.cmd, c.seq) = (p.cmd, p.seq);
        c.da += s0;
        if p.g("auto") > 0.0 && c.da > gp("autot") {
            let adesso = c.altra.unwrap_or(p.g("vari") as usize);
            let l: Vec<usize> = (0..GEN.len()).filter(|i| *i != adesso && (p.g("tipo") == 0.0 || (p.g("tipo") == 2.0) == (gene(*i, "mot") > 0.0))).collect();
            let a = l[((c.caso.n() * l.len() as f32) as usize).min(l.len() - 1)];
            c.altra = Some(a);
            c.da = 0.0;
            if gene(a, "mot") > 0.0 { c.bur = if gene(a, "nas") > 0.0 { 1.0 } else { 0.02 }; }
        }
        let s = s0 * gp("speed");
        c.ts += s;
        c.tm += s * c.zg("curv") * (1.0 + mm("passo") * 1.5);
        c.colt += s * c.zg("colv") * 0.12;
        c.gt = (c.gt + gp("giro") * s) % 360.0;
        c.oy = (c.oy + (c.zg("orb") + mm("rot") * 90.0) * s) % 360.0;
        c.or = (c.or + c.zg("gir") * s) % 360.0;
        c.tcam += s;
        for o in &mut c.onde { o[2] += s; }
        c.onde.retain(|o| o[2] < 3.5);
        c.ult_onda -= s0;
        let colpo = ear[3] > c.kick + 0.12;
        c.kick = ear[3];
        let peso = gp("peso");
        if colpo && p.g("dkick") as usize == ONDA && peso > 0.01 && c.ult_onda <= 0.0 && p.g("akick") > 0.0 {
            c.ult_onda = 1.9 - 0.9 * peso.min(1.0);
            let mut q = || (c.caso.n() as f64 - 0.5) * 2.0;
            let o = [q(), q() * 0.6, 0.0, ear[3] as f64 * p.g("akick") as f64 * 1.3 * (peso * 1.25).min(1.2)];
            c.onde.push(o);
            if c.onde.len() > 2 { c.onde.remove(0); }
        }
        // spettro sul suo picco recente, un po' liscio
        let q = mm("spe") as f32;
        let mut sp = [0f32; 64];
        if let (Some(x), true) = (&self.spettro, q > 0.0) {
            c.picco = x.iter().fold((c.picco * 0.998).max(0.2), |m, x| m.max(*x));
            sp = x.map(|x| (x / c.picco).powi(2) * (q * 1.8).min(1.4));
            for _ in 0..2 { let y = sp; for i in 0..64 { sp[i] = (y[i.max(1) - 1] + 2.0 * y[i] + y[(i + 1).min(63)]) / 4.0; } }
        }

        // --- memoria sulla scheda ---
        let (wf, hf) = (dis.0 as f64, dis.1 as f64);
        let aspv = wf / hf;
        let chi = ((p.g("num") as usize).min(4), (p.g("tris") as usize).min(3), (aspv * 1000.0).round() as u32);
        let nuova = c.col.as_ref().is_none_or(|x| x.chi != chi);
        let mut seminare = false;
        if nuova {
            let (w, h) = LATI[chi.0];
            let th = [360, 540, 720, 1080][chi.1];
            let tw = (th as f64 * aspv / 2.0).round().max(4.0) as u32 * 2;
            let vecchia = c.col.take().filter(|x| x.chi.0 == chi.0);
            seminare = vecchia.is_none();
            let (s, pr) = match vecchia { Some(x) => (x.s, x.pr), None => ([mk(device, w, h, F32), mk(device, w, h, F32)], [mk(device, w, h, F32), mk(device, w, h, F16)]) };
            c.col = Some(Colonia { chi, dim: (w, h), s, pr, t: [mk(device, tw, th, F16), mk(device, tw, th, F16)], campo: mk(device, 512, (256.0 / aspv).round().max(4.0) as u32 * 2, F16) });
            if seminare { c.bur = if gp("mot") > 0.0 && gp("nas") > 0.0 { 1.0 } else { 0.0 }; }
        }
        let nut = gp("nut") as usize;
        if nut > 0 || gp("nas") > 4.5 {
            let x = Cibo { nut, dim: gp("nutd") as f32, seme: gp("seme") as f32, asp: aspv as f32, testo: if nut == 5 { testo.clone() } else { "".into() } };
            if c.chiesto.as_ref() != Some(&x) { let _ = c.chiedi.send(x.clone()); c.chiesto = Some(x); }
        }
        while let Ok((_, w, m)) = c.arriva.try_recv() {
            let size = wgpu::Extent3d { width: w as u32, height: HC as u32, depth_or_array_layers: 1 };
            let tex = device.create_texture(&wgpu::TextureDescriptor { label: Some("nutrimento"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
            queue.write_texture(tex.as_image_copy(), &m, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w as u32), rows_per_image: None }, size);
            c.cibo = Some(Tx { view: tex.create_view(&Default::default()), w: w as u32, h: HC as u32 });
        }

        // --- vista ---
        let rad = std::f64::consts::PI / 180.0;
        let (va, tc) = (c.zg("vaga"), c.tcam);
        let y = (c.zg("yaw") + c.oy + va * 38.0 * (tc * 0.23).sin() + va * 14.0 * (tc * 0.61 + 1.0).sin()) * rad;
        let pi = (c.zg("pit") + va * 20.0 * (tc * 0.19 + 2.0).sin()).clamp(-89.0, 89.0) * rad;
        let ro = (c.zg("rol") + c.or + va * 9.0 * (tc * 0.13 + 4.0).sin()) * rad;
        let of = [y.sin() * pi.cos(), pi.sin(), y.cos() * pi.cos()];
        let ri = [y.cos(), 0.0, -y.sin()];
        let up = [of[1] * ri[2] - of[2] * ri[1], of[2] * ri[0] - of[0] * ri[2], of[0] * ri[1] - of[1] * ri[0]];
        let (sr, cr) = ro.sin_cos();
        let r2: [f64; 3] = std::array::from_fn(|i| ri[i] * cr + up[i] * sr);
        let u2: [f64; 3] = std::array::from_fn(|i| up[i] * cr - ri[i] * sr);
        let dist = c.zg("dist") * (1.0 - (mm("zoom") * 0.38).min(0.75));
        let e = c.zg("esp");
        let mira = [c.zg("mirx") + e * 1.05 * (tc * 0.17 + 1.3).sin() + e * 0.25 * (tc * 0.43).sin(), c.zg("miry") + e * 0.6 * (tc * 0.13 + 0.4).sin() + e * 0.15 * (tc * 0.37).sin(), 0.0];
        let sco = mm("scossa") * 0.06;
        let eye: [f64; 3] = std::array::from_fn(|i| of[i] * dist + (c.caso.n() as f64 - 0.5) * sco + mira[i]);

        // --- numeri ---
        let mut col = c.tinte.mix((p.g("mix") as f64 + mm("mix")).min(1.0) as f32);
        let nero = p.g("nero") > 0.0;
        if nero { col[16..20].fill(0.0); }
        let co = c.col.as_ref().unwrap();
        let (sw, sh) = co.dim;
        let n = sw * sh;
        let (dx, dy) = (1.0 / co.t[0].w as f64, 1.0 / co.t[0].h as f64);
        // deriva: oscillazioni lente e indipendenti, cosi' la forma non si assesta mai
        let der = |i: f64, f: f64| 1.0 + c.zg("der") * f * (0.5 * (c.tm * 0.31 * (1.0 + i * 0.17) + i * 2.3).sin() + 0.35 * (c.tm * 0.83 * (1.0 + i * 0.11) + i * 5.1).sin());
        // quanti passi: a 60 fotogrammi uno, se il motore rallenta al massimo tre
        let hh = (s * 60.0).min(4.0);
        // ridotto uno solo: rincorrere il tempo costa di piu' proprio quando la scheda non ce la fa
        let passi = if hh < 0.01 { 0 } else if lite { 1 } else { ((hh / 1.35).ceil() as usize).min(3) };
        let h = if passi > 0 { (hh / passi as f64).min(2.0) } else { 1.0 };
        let dec = c.zg("dec").powf(h);
        let copie = gp("copie").max(1.0) as usize;
        let sal = if lite { salto(n, copie) } else { 1 };
        let px = wf.min(hf) / 1080.0;
        let dimp = c.zg("dimp") * (1.0 + mm("dimp") * 2.0);
        // punti da un pixel quando bastano; di sbieco, da vicino o sfocati servono i quadratini
        let uno = dimp * px <= 1.5 && c.zg("sfoc") < 0.005 && (c.zg("orto") > 0.99 || (of[2] > 0.975 && (c.zg("vol").abs() + c.zg("ril").abs()) < dist * 0.3));
        let specie = gp("spec") + 1.0;
        // la traccia: da ridotto la lasciano in meno, ognuna di piu'
        let sal_t = if lite { salto(n, 1) } else { 1 };
        // punti piu' radi e piu' forti si schiacciano nel finale: un poco di luce in piu' li riporta come prima
        let resa = (sal as f64).powf(0.16);
        let blocco = |i: usize, rot: (f64, f64), bur: f64, sal: u32| -> Vec<f32> {
            let mut u: Vec<f32> = Vec::with_capacity(PASSO / 4);
            u.extend(CAMPI.iter().map(|k| match *k {
                "h" => h, "tt" => (c.ts * 60.0 + i as f64) % 4096.0, "asp" => aspv, "aspv" => aspv, "nsp" => specie, "ost" => if specie > 1.0 { c.zg("ost") } else { 0.0 },
                "nutf" => if nut > 0 && c.cibo.is_some() { c.zg("nutf") * (1.0 + mm("nutf") * 3.0) } else { 0.0 },
                "bur" => bur, "kpas" => 1.0 + mm("passo") * 2.5, "ksd" => (1.0 + mm("senso") * 2.0) * der(4.0, 1.0), "kra" => (1.0 + mm("svolta") * 1.6) * der(5.0, 1.0),
                "amp" => c.zg("amp") * der(6.0, 0.7) * (1.0 + mm("amp") * 0.9), "att" => c.zg("att") * der(7.0, 1.0) * (1.0 + mm("att") * 2.0), "bor" | "nas" | "spo" | "seme" | "mot" | "colm" => gp(k),
                "curs" => c.zg("curs") * der(1.0, 0.35), "gra" => c.zg("gra") * der(2.0, 1.0), "cur" => c.zg("cur") * der(3.0, 1.0), "tm" => c.tm * 0.22,
                "dep" => 1.0 / dx / dy * (1.0 - dec) / n as f64 * sal as f64, "colt" => c.colt, "gcol" => mm("gcol"), "spe" => if mm("spe") > 0.0 && self.spettro.is_some() { 1.0 } else { 0.0 },
                "F" => 1.0 / (c.zg("fov") * rad / 2.0).tan(), "dist" => dist, "dimp" => dimp, "px" => px, "liv" => 0.17 * wf * hf / n as f64 / copie as f64 * sal as f64 * resa, "sal" => sal as f64, "ril" => c.zg("ril") + mm("ril") * 0.8,
                "scin" => (c.zg("scin") + mm("scin") * 0.8).min(1.0), "ts" => c.ts % 1000.0, "ondal" => 1.6, "rx" => rot.0, "ry" => rot.1, "uno" => uno as u32 as f64, "W" => sw as f64, "H" => sh as f64, "caso" => (c.tm * 13.7) % 997.0,
                "dx" => dx, "dy" => dy, "dif" => (c.zg("dif") * h).min(1.0), "dec" => dec, "ex" => eye[0], "ey" => eye[1], "ez" => eye[2], "nx" => wf, "ny" => hf,
                k if k.starts_with('z') => 0.0,
                k => c.zg(k),
            } as f32));
            for i in 0..4 { u.extend(c.onde.iter().rev().nth(i).unwrap_or(&[0.0; 4]).map(|x| x as f32)); }
            for r in [r2, u2, of] { u.extend([r[0] as f32, r[1] as f32, r[2] as f32, 0.0]); }
            u.extend_from_slice(&col[..20]);
            u.extend_from_slice(&sp);
            debug_assert_eq!(u.len(), NU);
            u.resize(PASSO / 4, 0.0);
            u
        };
        let mut dati = Vec::with_capacity(BLOCCHI * PASSO / 4);
        for i in 0..4 { dati.extend(blocco(i, (1.0, 0.0), if i == 0 { (c.bur + mm("semina") * 0.06 * h).min(1.0) } else { 0.0 }, sal_t)); }
        for i in 0..copie.min(8) { let (s, k) = (i as f64 * std::f64::consts::TAU / copie as f64).sin_cos(); dati.extend(blocco(0, (k, s), 0.0, sal)); }
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&dati));

        // --- un passo della colonia ---
        let co = c.col.as_mut().unwrap();
        let v0 = &pol.vuota.view;
        let cibo = c.cibo.as_ref().map_or(v0, |x| &x.view);
        if seminare { pol.giro(g, &c.ub, 0, &pol.ini, [v0; 4], &[&co.s[0].view], true, 3, 1); }
        // la traccia nuova parte vuota
        if nuova { pol.giro(g, &c.ub, 0, &pol.dep, [&co.s[0].view, v0, v0, v0], &[&co.t[0].view], true, 0, 1); }
        if passi > 0 { pol.giro(g, &c.ub, 0, &pol.campo, [v0; 4], &[&co.campo.view], true, 3, 1); c.bur = 0.0; }
        for i in 0..passi {
            pol.giro(g, &c.ub, i, &pol.moto, [&co.s[0].view, &co.t[0].view, cibo, &co.campo.view], &[&co.s[1].view], true, 3, 1);
            co.s.swap(0, 1);
            pol.giro(g, &c.ub, i, &pol.diff, [v0, &co.t[0].view, v0, v0], &[&co.t[1].view], true, 3, 1);
            co.t.swap(0, 1);
            pol.giro(g, &c.ub, i, &pol.dep, [&co.s[0].view, v0, v0, v0], &[&co.t[0].view], false, n / sal_t, 1);
        }
        // --- la polvere ---
        for i in 0..copie.min(8) {
            pol.giro(g, &c.ub, 4 + i, &pol.prep, [&co.s[0].view, &co.t[0].view, v0, v0], &[&co.pr[0].view, &co.pr[1].view], true, 3, 1);
            let x = [&co.pr[0].view, &co.pr[1].view, v0, v0];
            if uno { pol.giro(g, &c.ub, 4 + i, &pol.uno, x, &[&c.te.p.view], i == 0, n / sal, 1); } else { pol.giro(g, &c.ub, 4 + i, &pol.qua, x, &[&c.te.p.view], i == 0, 4, n / sal); }
        }

        // --- finale ---
        let mut fai = |g: &mut Ctx, k: usize, t: &Tx, x: &[&Tx], u: &[f64]| {
            let mut u: Vec<f32> = u.iter().map(|x| *x as f32).collect();
            u.resize(u.len().next_multiple_of(4), 0.0);
            let x: Vec<_> = x.iter().map(|x| &x.view).collect();
            kit.pass(g, k, &t.view, &x, &u);
        };
        let te = &c.te;
        let fo = [col[16] as f64, col[17] as f64, col[18] as f64, 0.0];
        let di = |t: &Tx| (t.w as f64, t.h as f64);
        fai(g, GIU, &te.k[0], &[&te.p], &[1.0 / wf, 1.0 / hf, 0.0]);
        let (kw, kh) = di(&te.k[0]);
        fai(g, BLUR, &te.k[1], &[&te.k[0]], &[0.8 / kw, 0.0]);
        fai(g, BLUR, &te.k[0], &[&te.k[1]], &[0.0, 0.8 / kh]);
        let (az, el) = ((c.zg("laz") + mm("luce") * 80.0) * rad, c.zg("lel") * rad);
        let mut u = vec![1.0 / kw, 1.0 / kh, c.zg("veli"), c.zg("corpo") + mm("corpo") * 0.9, c.zg("riv"), c.zg("inte") * (1.0 + mm("inte") * 1.2), az.sin() * el.cos(), az.cos() * el.cos(), el.sin(), 0.0, 0.0, 0.0];
        u.extend(fo);
        fai(g, CORPO, &te.fin.s, &[&te.p, &te.k[0]], &u);
        let (im, iq) = p.inversione(mm("inv") as f32);
        let (sd, tcam, gt, z) = (c.caso.n() as f64 * 99.0, c.tcam, c.gt, c.z);
        // con una palette chiara le varianti di cellule e ife restano come disegnate
        let chiara = [2, 4, 5, 6].contains(&(p.g("vari") as usize)) && p.col[..5].iter().any(|c| c.iter().all(|x| *x > 140.0 / 255.0));
        let tc = c.tinte.viva().map(|x| x as f64);
        let bianchi = [tc[0], tc[1], tc[2], if chiara { p.g("lim").max(0.85) } else { p.g("lim") } as f64];
        c.te.fin.finisci(kit, g, FINALE, None, &Fine { z: &|k| z[P::ix(k)] as f64, p: &|k| p.g(k) as f64, m: &mm, s: s0, tcam, gt, sd, fondo: fo, im: if nero { 2.0 } else { im as f64 }, iq: iq as f64, bianchi });
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.te.fin.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parametri_e_genoma() {
        let mut m = Micelio::default();
        assert_eq!((m.g("vari"), m.g("num"), m.g("dec"), m.g("nero")), (0.0, 2.0, 0.9, 1.0));
        // la variante porta il suo genoma, tranne quel che dice il messaggio
        m.apply(&json!({ "vari": 5, "folla": 1, "rinasci": true, "scritta": "ciao|mondo" }));
        assert_eq!((m.g("mot"), m.g("nas"), m.g("spo"), m.g("folla"), m.p.cmd[0], &*m.scritta), (1.0, 3.0, 5.0, 1.0, 1, "ciao|mondo"));
        m.apply(&json!({ "vari": 0 }));
        assert_eq!((m.g("mot"), m.g("folla"), m.g("amp")), (0.0, 0.0, 0.33));
        // blur e mosh si accendono da soli quando servono
        m.apply(&json!({ "blu": 6, "dkick": 26 }));
        assert_eq!((m.g("onb"), m.g("onm")), (1.0, 1.0));
        m.apply(&json!({ "blu": 6, "onb": 0 }));
        assert_eq!(m.g("onb"), 0.0);
        let mut q = Micelio::default();
        q.apply(&m.json());
        assert_eq!(q.json(), m.json());
        assert_eq!((TARGETS[SPE], TARGETS[ONDA], TARGETS[26], TARGETS[27]), ("spe", "onda", "mos", "blu"));
        assert!(PARAMS.len() <= MAXP && TARGETS.len() <= pagina::MAXT);
        for g in GEN { for (k, v) in g { let p = PARAMS[P::ix(k)]; assert!(GENI.contains(k) && (p.2..=p.3).contains(v), "{k} {v}"); } }
    }

    #[test]
    fn ridotto() {
        assert_eq!((salto(512 * 512, 1), salto(1024 * 1024, 1), salto(1024 * 1024, 5), salto(2048 * 2048, 8), salto(768 * 768, 0)), (1, 4, 20, 128, 3));
        let mut m = Micelio::default();
        assert!(pesante(&m));
        m.apply(&json!({ "num": 0 }));
        assert!(!pesante(&m));
        m.apply(&json!({ "copie": 3 }));
        assert!(pesante(&m));
        // la scelta sta sempre dentro la colonia
        for (n, k) in [(1024 * 1024u32, 20u32), (2048 * 2048, 128), (768 * 768, 3)] {
            let top = (0..n / k).map(|i| i * k + (i.wrapping_mul(2_654_435_761) >> 16) % k).max().unwrap();
            assert!(top < n);
        }
    }

    #[test]
    fn nutrimento() {
        for nut in 0..6 {
            let t0 = std::time::Instant::now();
            let (w, m) = mappa(&Cibo { nut, dim: 1.0, seme: 3.0, asp: 16.0 / 9.0, testo: "MICELIO|due".into() });
            let pieni = m.iter().filter(|x| **x > 115).count() as f32 / m.len() as f32;
            eprintln!("nutrimento {nut}: {w} x {HC}, pieno {pieni:.3}, {} ms", t0.elapsed().as_millis());
            assert_eq!((w, m.len()), (640, 640 * HC));
            assert!(if nut == 0 { pieni == 0.0 } else { (0.005..0.6).contains(&pieni) }, "{nut}: {pieni}");
        }
    }

    #[test]
    fn shader_validi() {
        let mut v = vec![("particelle", sorgente())];
        v.extend(passi().into_iter().map(|p| (p.fs, p.src)));
        for (n, s) in v {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
        assert_eq!((CAMPI.len() % 4, PASSO % 256), (0, 0));
    }
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_micelio -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn misura_micelio() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        for (name, v) in [
            ("veli, 260 mila", json!({ "num": 0 })), ("veli, 590 mila", json!({ "num": 1 })), ("veli, 1 milione", json!({})), ("veli, 2 milioni", json!({ "num": 3 })), ("radici", json!({ "vari": 5 })), ("rete", json!({ "vari": 6 })),
            ("nello spazio, sfocato", json!({ "vol": 0.8, "yaw": -28, "pit": -38, "sfoc": 0.35 })), ("cinque copie", json!({ "copie": 5 })), ("4K pieno", json!({ "res": 3 })),
        ] {
            let mut p = Micelio::default();
            p.apply(&v);
            g.chans.clear();
            let mut t = 1.0f32;
            let mut serie = |n: u32| {
                let t0 = Instant::now();
                for _ in 0..n {
                    g.begin();
                    let mut enc = dev.create_command_encoder(&Default::default());
                    g.frame(&dev, &q, &mut enc, 0, &p, &[0.0; 4], t, (3840, 2160), false);
                    q.submit([enc.finish()]);
                    t += 1.0 / 60.0;
                }
                dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                t0.elapsed().as_secs_f64() * 1000.0 / n as f64
            };
            serie(12);
            let best = (0..3).map(|_| serie(12)).fold(f64::MAX, f64::min);
            eprintln!("micelio {name:24} 3840x2160 {best:6.2} ms");
        }
    }
}
