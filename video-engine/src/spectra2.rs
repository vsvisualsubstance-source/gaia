//! Tessuto Spectra (28/12/2026): la pagina "Tessuto Spectra" della Regia web v56 (blocco tesdata, tes_spectra)
//! portata nel motore come generatore "spectra2" ("spectra" e' quello di prima, spectra.rs). Tredici strumenti che
//! misurano il suono, uno a tutto schermo o fino a nove in griglia, ognuno in quattro varianti.
//!
//! L'analisi e' quella della pagina: due FFT (8192 campioni per i bassi, 2048 per il resto), 256 bande in ottave,
//! equilibrio e scala automatici, sui campioni stereo di audio_in.rs. I tratti li disegna la scheda (disegno.rs).
//! Il BPM viene dai colpi di cassa del motore. Manca lo snare; l'audio sui cursori parte a zero.

use crate::audio_in::{fft, Suono, LUNGO};
use crate::catena::{F16, OUTF};
use crate::coda::colore;
use crate::disegno::{Col, Foglio, Lato, Mano, Riga, Sfuma, Tavolo};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use serde_json::{Map, Value};
use std::collections::{HashMap, VecDeque};
use std::f32::consts::{PI, TAU};
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 58] = [
    // Schermata
    n("grig", 0.0, 0.0, 9.0), n("vista", 2.0, 0.0, 12.0), n("vari", 0.0, 0.0, 3.0), n("seme", 0.0, 0.0, 99.0), f("gap", 1.2, 0.0, 6.0), f("dis3", 0.5, 0.0, 4.0),
    n("q1", 2.0, 0.0, 12.0), n("q2", 6.0, 0.0, 12.0), n("q3", 0.0, 0.0, 12.0), n("q4", 3.0, 0.0, 12.0), n("q5", 4.0, 0.0, 12.0), n("q6", 5.0, 0.0, 12.0), n("q7", 1.0, 0.0, 12.0), n("q8", 8.0, 0.0, 12.0), n("q9", 11.0, 0.0, 12.0),
    // Lettura
    f("pend", 2.5, 0.0, 9.0), f("equi", 0.55, 0.0, 1.0), f("dina", 46.0, 20.0, 90.0), f("amp", 1.0, 0.3, 3.0), n("sala", 1.0, 0.0, 1.0), f("cad", 2.6, 0.3, 8.0), f("lisc", 0.3, 0.0, 1.0), f("fmin", 32.0, 20.0, 200.0), f("fmax", 15000.0, 4000.0, 20000.0),
    // Forma
    f("zoom", 1.0, 0.5, 3.0), f("dett", 1.0, 0.2, 2.0), f("mem", 1.0, 0.2, 2.0), f("fvel", 1.0, 0.1, 4.0), f("pros", 1.0, 0.0, 2.0), f("giroF", 0.2, -2.0, 2.0), n("spec", 0.0, 0.0, 3.0), n("fasm", 0.0, 0.0, 2.0),
    // Linee e luce
    f("spe", 1.2, 0.3, 5.0), f("riem", 0.5, 0.0, 1.0), f("lumi", 1.0, 0.2, 2.0), f("con", 1.25, 0.4, 2.5), f("bag", 0.18, 0.0, 1.5), f("scia", 0.0, 0.0, 0.97), f("grl", 0.35, 0.0, 1.0), f("etd", 1.0, 0.5, 3.0),
    // Colore, palette
    n("inv", 0.0, 0.0, 1.0), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 90.0), f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0),
    // Testa: velocita', scritte, misura, picchi
    f("vrate", 1.0, 0.05, 4.0), n("setic", 1.0, 0.0, 1.0), n("sgrid", 1.0, 0.0, 1.0), n("spicc", 1.0, 0.0, 1.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 12.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 0.0, 0.0, 12.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 4.0, 0.0, 12.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 2.0, 0.0, 12.0), f("akick", 0.0, 0.0, 1.0),
    // finezza del disegno a 720, 1080, 1440 o 2160 righe
    n("res", 2.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 13] = ["", "amp", "lumi", "spe", "bag", "zoom", "scossa", "fvel", "giroF", "scia", "tinta", "mix", "inv"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// fondo, basso, medio, alto, accento
    const COL_A: &'static [&'static str] = &["#000000", "#0b3a6e", "#19a6d9", "#bdeefc", "#ff7a3c"];
    const COL_B: &'static [&'static str] = &["#000000", "#5a1e06", "#e07a12", "#ffd99a", "#38c8b0"];
    const CMD: &'static [&'static str] = &["riparti"];
    fn dopo(_o: &Map<String, Value>, _v: &mut [f32]) {}
}
pub type Spectra2 = Pag<D>;

/// griglie: riquadri in frazioni (x, y, larghezza, altezza)
fn griglia(k: usize) -> Vec<[f32; 4]> {
    let t = 1.0 / 3.0;
    match k {
        0 => vec![[0.0, 0.0, 1.0, 1.0]],
        1 => vec![[0.0, 0.0, 0.5, 0.5], [0.5, 0.0, 0.5, 0.5], [0.0, 0.5, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]],
        2 => (0..6).map(|i| [(i % 3) as f32 * t, (i / 3) as f32 * 0.5, t, 0.5]).collect(),
        3 => vec![[0.0, 0.0, 0.68, 1.0], [0.68, 0.0, 0.32, t], [0.68, t, 0.32, t], [0.68, 2.0 * t, 0.32, t]],
        4 => vec![[0.0, 0.0, 1.0, 0.58], [0.0, 0.58, t, 0.42], [t, 0.58, t, 0.42], [2.0 * t, 0.58, t, 0.42]],
        5 => (0..3).map(|i| [i as f32 * t, 0.0, t, 1.0]).collect(),
        6 => (0..4).map(|i| [0.0, i as f32 * 0.25, 1.0, 0.25]).collect(),
        7 => vec![[0.0, 0.0, 0.38, 0.62], [0.38, 0.0, 0.62, 0.36], [0.38, 0.36, 0.34, 0.64], [0.72, 0.36, 0.28, 0.64], [0.0, 0.62, 0.38, 0.38]],
        8 => vec![[0.26, 0.0, 0.48, 1.0], [0.0, 0.0, 0.26, 0.5], [0.74, 0.0, 0.26, 0.5], [0.0, 0.5, 0.26, 0.5], [0.74, 0.5, 0.26, 0.5]],
        _ => (0..9).map(|i| [(i % 3) as f32 * t, (i / 3) as f32 * t, t, t]).collect(),
    }
}
/// variante del riquadro `k` nella griglia: sempre la prima con seme 0
fn varia(seme: u32, k: u32) -> usize {
    if seme == 0 { return 0; }
    let x = (seme + 1).wrapping_mul(2_654_435_761) ^ (k + 7).wrapping_mul(1_597_334_677);
    ((x ^ (x >> 15)) >> 3) as usize % 4
}

// ---------- lettura del suono ----------

const NB: usize = 256;
const BD: [(f32, f32, &str, &str); 6] = [(30.0, 120.0, "SUB", "SUB"), (120.0, 350.0, "BASSI", "BAS"), (350.0, 1000.0, "MEDIO-BASSI", "M-B"), (1000.0, 3000.0, "MEDI", "MED"), (3000.0, 7000.0, "ALTI", "ALT"), (7000.0, 16000.0, "ARIA", "ARI")];
/// i valori dei cursori che servono alla lettura
#[derive(Clone, Copy)]
struct Taglio { fmin: f32, fmax: f32, pend: f32, lisc: f32, equi: f32, dina: f32, cad: f32, sala: bool, am: f32, dett: f32 }
impl Taglio {
    fn fq(&self, u: f32) -> f32 { self.fmin * (self.fmax.max(self.fmin * 8.0) / self.fmin).powf(u) }
    fn uq(&self, f: f32) -> f32 { (f / self.fmin).ln() / (self.fmax.max(self.fmin * 8.0) / self.fmin).ln() }
}
struct Lettura {
    lv: [f32; NB], picchi: [f32; NB], rif: [f32; NB],
    gl: f32, w: [Vec<f32>; 2], m: Vec<f32>, pk: f32, rms: f32, pic: f32, cent: f32, flux: f32, mono: bool, lat: f32, rit: f32, rate: f32,
    fin: [Vec<f32>; 2],
}
impl Lettura {
    fn new() -> Self {
        let z = || vec![0f32; 2048];
        let black = |n: usize| (0..n).map(|i| { let x = i as f32 / n as f32 * TAU; 0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos() }).collect();
        Self { lv: [0.0; NB], picchi: [0.0; NB], rif: [-58.0; NB], gl: -40.0, w: [z(), z()], m: z(), pk: 0.02, rms: 0.0, pic: 0.0, cent: 0.0, flux: 0.0, mono: true, lat: 0.0, rit: 40.0, rate: 48000.0, fin: [black(LUNGO), black(2048)] }
    }
    /// energia sommata fino a ogni coefficiente, come l'AnalyserNode della pagina senza smussatura
    fn somme(&self, m: &[f32], k: usize) -> Vec<f64> {
        let n = self.fin[k].len();
        let mut re: Vec<f32> = m[m.len() - n..].iter().zip(&self.fin[k]).map(|(a, b)| a * b).collect();
        let mut im = vec![0f32; n];
        fft(&mut re, &mut im);
        let mut c = vec![0f64; n / 2 + 1];
        for i in 0..n / 2 { let e = (re[i] as f64 * re[i] as f64 + im[i] as f64 * im[i] as f64) / (n * n) as f64; c[i + 1] = c[i] + if e > 1e-16 { e } else { 0.0 }; }
        c
    }
    fn leggi(&mut self, su: Option<&Suono>, q: &Taglio, s: f32) {
        let Some(su) = su else {
            for i in 0..NB { self.lv[i] *= (-s * 3.0).exp(); self.picchi[i] *= (-s).exp(); }
            self.pk += (0.02 - self.pk) * 0.02;
            for w in self.w.iter_mut().chain([&mut self.m]) { for x in w { *x *= 0.8; } }
            self.rms *= 0.8;
            self.pic *= 0.8;
            return;
        };
        let [l, r] = su.ultimi(LUNGO);
        let m: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a + b) * 0.5).collect();
        let (cg, cp, sr) = (self.somme(&m, 0), self.somme(&m, 1), su.rate as f64);
        self.rate = su.rate;
        // energia per bande larghe uguali all'orecchio: sotto 350 Hz la finestra lunga, sopra quella corta
        let at = |c: &[f64], b: f64| { let b = b.clamp(0.0, c.len() as f64 - 1.001); let i = b as usize; c[i] + (c[i + 1] - c[i]) * (b - i as f64) };
        let ott = (q.fq(1.0) as f64 / q.fq(0.0) as f64).log2();
        let mez = ott / NB as f64 * (1.0 + q.lisc as f64 * 22.0) * 0.5 + 0.02;
        let en = |c: &[f64], bw: f64, f: f64| {
            let (mut a, mut b) = (f * (-mez).exp2(), f * mez.exp2());
            let nom = b - a;
            if nom < bw * 2.0 { (a, b) = (f - bw, f + bw); }
            ((at(c, b / bw + 0.5) - at(c, a / bw + 0.5)) * nom / (b - a)).max(1e-13)
        };
        let mut db = [0f32; NB];
        let (mut top, mut num, mut den) = (-120f32, 0f64, 0f64);
        for (i, d) in db.iter_mut().enumerate() {
            let f = q.fq((i as f32 + 0.5) / NB as f32) as f64;
            let x = (f / 350.0).log2().clamp(0.0, 1.0);
            let mut e = if x < 1.0 { en(&cg, sr / LUNGO as f64, f) * (1.0 - x) } else { 0.0 };
            if x > 0.0 { e += en(&cp, sr / 2048.0, f) * x; }
            let v = 10.0 * (e / mez * 0.08).log10() + q.pend as f64 * (f / 1000.0).log2();
            *d = v as f32;
            top = top.max(*d);
            let l = 10f64.powf(v / 20.0);
            num += l * f.log2();
            den += l;
        }
        self.cent = (num / den.max(1e-9)).exp2() as f32;
        self.gl += (top - self.gl) * (s * if top > self.gl { 14.0 } else { 0.22 }).min(1.0);
        let g0 = if q.sala { self.gl.max(-72.0) } else { -18.0 };
        let (ka, kr, cad, dn) = ((s * 14.0).min(1.0), (s * 0.16).min(1.0), 1.0 - (-s * q.cad * 3.0).exp(), q.dina);
        let mut fl = 0.0;
        for i in 0..NB {
            self.rif[i] += (db[i] - self.rif[i]) * if db[i] > self.rif[i] { ka } else { kr };
            let r = g0 + (self.rif[i].max(g0 - dn * 0.85) - g0) * if q.sala { q.equi } else { 0.0 };
            let v = ((db[i] - (r - dn)) / dn).clamp(0.0, 1.1).powf(1.3) * 0.88;
            let o = self.lv[i];
            if v > o { fl += v - o; }
            self.lv[i] = o + (v - o) * if v > o { (s * 45.0).min(1.0) } else { cad };
            self.picchi[i] = self.lv[i].max(self.picchi[i] - s * 0.22);
        }
        self.flux = fl / NB as f32 * 100.0;
        let b = LUNGO - 2048;
        self.w = [l[b..].to_vec(), r[b..].to_vec()];
        self.m = m[b..].to_vec();
        self.rms = (self.m.iter().map(|x| x * x).sum::<f32>() / 2048.0).sqrt();
        let k = self.w.iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
        self.pic = k;
        let a: f32 = (0..2048).step_by(2).map(|i| { let d = (self.w[0][i] - self.w[1][i]) * 0.5; d * d }).sum();
        let l = (a / 1024.0).sqrt() / self.rms.max(1e-6);
        self.lat += (l.min(1.0) - self.lat) * (s * 1.2).min(1.0);
        self.mono = self.lat < if self.mono { 0.24 } else { 0.15 };
        self.pk = if k > self.pk { self.pk + (k - self.pk) * (s * 18.0).min(1.0) } else { (self.pk + (k - self.pk) * (s * 0.5).min(1.0)).max(0.0016) };
        // ritardo per la fase dei segnali mono: un quarto del periodo che domina, cosi' la figura si apre
        let (mut bi, mut bv) = (0, 0.0);
        for i in 0..(NB as f32 * 0.7).ceil() as usize { if self.lv[i] > bv { (bv, bi) = (self.lv[i], i); } }
        let t = (sr as f32 / q.fq(bi as f32 / NB as f32) / 4.0).clamp(5.0, 240.0);
        self.rit += (t - self.rit) * (s * 3.0).min(1.0);
    }
    /// le 256 bande in `n` valori
    fn a(&self, n: usize, am: f32) -> Vec<f32> {
        let n = n.max(4);
        (0..n).map(|i| {
            let m = if n >= NB {
                let x = (i as f32 * (NB - 1) as f32 / (n - 1) as f32).min(NB as f32 - 1.001);
                let j = x as usize;
                self.lv[j] + (self.lv[j + 1] - self.lv[j]) * (x - j as f32)
            } else {
                let a0 = (i * NB) as f32 / n as f32;
                let a1 = (a0 as usize as f32).max(a0 + 1.0).max(((i + 1) * NB) as f32 / n as f32);
                let (mut m, mut c, mut j) = (0.0, 0f32, a0 as usize);
                while (j as f32) < a1 && j < NB { m += self.lv[j]; c = c.max(self.lv[j]); j += 1; }
                m / (a1 - a0.floor()).ceil() * 0.4 + c * 0.6
            };
            (m * am).min(1.0)
        }).collect()
    }
    fn banda(&self, q: &Taglio, a: f32, b: f32) -> f32 {
        let i0 = (q.uq(a) * NB as f32).max(0.0) as usize;
        let i1 = ((q.uq(b) * NB as f32).ceil().max(0.0) as usize).min(NB);
        ((i0..i1).fold(0f32, |m, i| m.max(self.lv[i])) * q.am).min(1.0)
    }
    /// forma d'onda in `n` punti; None: la somma, agganciata al primo passaggio per lo zero
    fn onda(&self, n: usize, lato: Option<usize>, q: &Taglio) -> Vec<f32> {
        let w = lato.map_or(&self.m, |k| &self.w[k]);
        let g = (0.94 * q.am).min(1.15) / self.pk;
        let t = if lato.is_none() { (1..900).find(|i| self.m[i - 1] < 0.0 && self.m[*i] >= 0.0).unwrap_or(0) } else { 0 };
        let k = (1100.0 / q.dett).clamp(300.0, 1100.0);
        (0..n).map(|i| { let x = t as f32 + i as f32 / (n - 1) as f32 * k; let j = x as usize; ((w[j.min(2047)] + (w[(j + 1).min(2047)] - w[j.min(2047)]) * (x - j as f32)) * g).clamp(-1.0, 1.0) }).collect()
    }
}

/// storia comune a tutte le viste, il passo piu' nuovo davanti: uno ogni quarantesimo di secondo
#[derive(Default)]
struct Storia { st: VecDeque<Vec<f32>>, sb: VecDeque<[f32; 6]>, sl: VecDeque<[f32; 3]>, sw: VecDeque<Vec<f32>>, resto: f32, n: usize }

/// memoria di un riquadro: figure della fase, scala che insegue, giro degli anelli, lancette
#[derive(Default)]
struct Cella { chi: (usize, usize, usize), fig: VecDeque<Vec<Vec<f32>>>, mx: f32, giri: Vec<f32>, max: f32, lanc: [f32; 2] }

// ---------- viste ----------

const NOMI: [&str; 13] = ["SPETTROGRAMMA", "CASCATA", "SPETTRO", "OSCILLOSCOPIO", "BARRE", "RADIALE", "FASE", "BANDE NEL TEMPO", "MATRICE", "LIVELLO", "STRUMENTI", "ANELLI", "ORBITA"];
type Punti = Vec<(f32, f32)>;
fn curva(n: usize, f: impl Fn(usize) -> (f32, f32)) -> Punti { (0..n).map(f).collect() }

struct Pittore<'a> {
    g: Foglio,
    l: &'a Lettura,
    st: &'a Storia,
    q: Taglio,
    lut: &'a [[u8; 3]; 256],
    acc: [u8; 3],
    fon: [u8; 3],
    /// altezza del quadro, cursori lisci e con l'audio
    alt: f32,
    z: &'a dyn Fn(&str) -> f32,
    eff: &'a dyn Fn(&str) -> f32,
    scritte: bool, misura: bool, picchi: bool,
    fasm: usize,
    tr: f32,
    kick: f32,
    bpm: f32,
    vrate: f32,
    ultima: usize,
}
fn velata(c: [u8; 3], a: f32) -> Col { [c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8] }
impl Pittore<'_> {
    /// colore della tavolozza al valore `v`, con opacita' `a`
    fn pc(&self, v: f32, a: f32) -> Col { velata(self.lut[(v * 255.0).clamp(0.0, 255.0) as usize], a) }
    fn ac(&self, a: f32) -> Col { velata(self.acc, a) }
    fn sfuma(&self, p: [f32; 4], a: f32, b: f32, al: f32, be: f32) -> Sfuma { Sfuma { p, c: [self.pc(a, al), self.pc(b, be)] } }
    fn st(&self, j: usize) -> Option<&Vec<f32>> { self.st.st.get(j) }
    fn lw(&self, w: f32, h: f32) -> f32 { ((self.eff)("spe") * w.min(h) / 420.0).max(0.6) }
    fn corpo(&self, w: f32, h: f32) -> f32 { let e = (self.z)("etd"); (self.alt * 0.0145 * e).max(w.min(h) * 0.03 * e).max(7.0) }

    fn scala(&mut self, w: f32, h: f32, vert: bool) {
        if !self.scritte { return; }
        let f = self.corpo(w, h);
        let c = self.pc(0.8, 0.6);
        let mut ul = -1e9;
        for (a, l) in [(50.0, "50"), (100.0, "100"), (250.0, "250"), (500.0, "500"), (1e3, "1k"), (2e3, "2k"), (5e3, "5k"), (1e4, "10k"), (15e3, "15k")] {
            let u = self.q.uq(a);
            if !(0.01..=0.98).contains(&u) { continue; }
            let p = u * if vert { h } else { w };
            if p - ul < f * if vert { 1.6 } else { 3.0 } { continue; }
            ul = p;
            if vert { self.g.testo(l, f * 0.5, h - p - 1.0, f, false, Lato::Sx, Riga::Basso, c); self.g.rett(0.0, h - p, f * 0.35, 1.0, c); }
            else { self.g.testo(l, p + f * 0.25, h - f * 0.25, f, false, Lato::Sx, Riga::Basso, c); self.g.rett(p, h - f * 0.6, 1.0, f * 0.6, c); }
        }
    }
    fn reticolo(&mut self, w: f32, h: f32, xs: &[f32], ys: &[f32]) {
        let gr = (self.z)("grl");
        if !self.misura || gr < 0.01 { return; }
        let (c, l) = (self.pc(0.6, gr * 0.4), (self.alt / 1080.0).max(1.0));
        for x in xs { self.g.segm((*x, 0.0), (*x, h), c, l); }
        for y in ys { self.g.segm((0.0, *y), (w, *y), c, l); }
    }
    fn rete(&mut self, w: f32, h: f32, nx: usize, ny: usize) { self.reticolo(w, h, &(1..nx).map(|i| w * i as f32 / nx as f32).collect::<Vec<_>>(), &(1..ny).map(|i| h * i as f32 / ny as f32).collect::<Vec<_>>()); }
    fn rete_f(&mut self, w: f32, h: f32) {
        let xs: Vec<f32> = [50.0, 100.0, 200.0, 500.0, 1e3, 2e3, 5e3, 1e4].iter().map(|f| self.q.uq(*f) * w).filter(|x| *x > 0.0 && *x < w).collect();
        self.reticolo(w, h, &xs, &(1..5).map(|i| h * i as f32 / 5.0).collect::<Vec<_>>());
    }

    fn vista(&mut self, k: usize, w: f32, h: f32, s: &mut Cella, v: usize) {
        match k { 0 => self.spettrogramma(w, h, v), 1 => self.cascata(w, h, v), 2 => self.spettro(w, h, v), 3 => self.oscilloscopio(w, h, v), 4 => self.barre(w, h, v), 5 => self.radiale(w, h, v), 6 => self.fase(w, h, s, v), 7 => self.bande(w, h, v), 8 => self.matrice(w, h, v), 9 => self.livello(w, h, s, v), 10 => self.strumenti(w, h, s, v), 11 => self.anelli(w, h, s, v), _ => self.orbita(w, h, s, v) }
    }

    fn spettrogramma(&mut self, w: f32, h: f32, v: usize) {
        let m = (512.0 * 0.62 * (self.z)("mem") * if v == 1 { h / w * 1.4 } else { 1.0 }).clamp(60.0, 512.0).round();
        self.g.storia(w, h, v as u32, m, self.ultima);
        if v != 2 { self.scala(w, h, v != 1); }
    }

    fn cascata(&mut self, w: f32, h: f32, v: usize) {
        let n = self.st.st.len().min(((self.z)("mem") * 34.0 + 6.0).round() as usize);
        let (lw, pr, riem) = (self.lw(w, h), (self.z)("pros"), (self.z)("riem"));
        for j in (0..n).rev() {
            let Some(a) = self.st.st.get(j * 2) else { continue };
            let z = j as f32 / n as f32;
            let (f, k) = (1.0 - z, 1.0 - z * 0.42 * pr);
            let y = h * (0.9 - z * 0.62 * (0.4 + pr * 0.6).min(1.2));
            let ww = w * 0.88 * k;
            let x0 = (w - ww) / 2.0 + if v == 1 { w * 0.1 * (z - 0.5) * pr } else { 0.0 };
            let (am, nn) = (h * 0.36 * k, if v == 3 { 48 } else { 95 });
            let p = curva(nn + 1, |i| {
                let u = i as f32 / nn as f32;
                let b = a[if v == 0 || v == 2 { (u * 2.0 - 1.0).abs() * 95.0 * 0.98 } else { u * 95.0 }.min(95.0) as usize];
                let e = if v == 0 { (PI * u).sin().max(0.0).powf(0.35) } else { 1.0 };
                (x0 + u * ww, y - b.powf(1.25) * am * e)
            });
            if v == 3 {
                for (i, p) in p.iter().enumerate() {
                    let b = a[(i * 2).min(95)];
                    let r = lw * (0.7 + 2.4 * b) * k;
                    let c = self.pc(0.25 + 0.75 * b, 0.25 + 0.75 * f);
                    self.g.rett(p.0 - r / 2.0, p.1 - r / 2.0, r, r, c);
                }
                continue;
            }
            if v != 1 { let c = velata(self.fon, 0.55 + 0.45 * riem); self.g.area(&p, |_| y + lw, c); }
            let c = if j == 0 { self.pc(1.0, 1.0) } else { self.pc(0.35 + 0.6 * f, 0.2 + 0.75 * f) };
            self.g.linea(&p, false, c, lw * if j == 0 { 1.6 } else { 0.9 } * k);
        }
    }

    fn spettro(&mut self, w: f32, h: f32, v: usize) {
        self.rete_f(w, h);
        let n = ((w / 3.0 * self.q.dett) as usize).clamp(60, 320);
        let a = self.l.a(n, self.q.am);
        let lw = self.lw(w, h);
        let (b0, hh) = if v == 2 { (h / 2.0, h * 0.46) } else { (h * 0.97, h * 0.88) };
        let x = |i: usize| i as f32 / (n - 1) as f32 * w;
        let p = curva(n, |i| (x(i), b0 - a[i] * hh));
        if v == 1 {
            for j in (1..=10).rev() {
                let Some(q) = self.st(j * 3) else { continue };
                let p = curva(96, |i| (i as f32 / 95.0 * w, b0 - q[i] * hh - j as f32 * h * 0.012));
                let k = 0.05 * (10 - j) as f32;
                let c = self.pc(0.35 + k, 0.12 + k);
                self.g.linea(&p, false, c, lw * 0.8);
            }
        }
        if v == 3 {
            let m = n.min(110);
            for (i, c) in self.l.a(m, self.q.am).into_iter().enumerate() {
                let (x, y) = ((i as f32 + 0.5) / m as f32 * w, b0 - c * hh);
                let (c1, c2) = (self.pc(0.3 + 0.5 * c, 0.6), self.pc(0.55 + 0.45 * c, 1.0));
                self.g.segm((x, b0), (x, y), c1, lw * 0.7);
                self.g.disco(x, y, lw * (1.0 + 1.6 * c), c2);
            }
            return self.scala(w, h, false);
        }
        let ri = (self.z)("riem");
        if ri > 0.01 {
            if v == 2 { let c = self.pc(0.5, 0.55 * ri); self.g.area(&p, |i| b0 + a[i] * hh, c); }
            else { let c = self.sfuma([0.0, h * 0.1, 0.0, b0], 0.75, 0.25, 0.75 * ri, 0.1 * ri); self.g.area(&p, |_| b0, c); }
        }
        let c = self.pc(0.95, 1.0);
        self.g.linea(&p, false, c, lw * 1.3);
        if v == 2 { self.g.linea(&curva(n, |i| (x(i), b0 + a[i] * hh)), false, c, lw * 1.3); }
        if self.picchi && v != 2 {
            let p = curva(n, |i| (x(i), b0 - (self.l.picchi[(i * NB / n).min(NB - 1)] * self.q.am).min(1.0) * hh));
            let c = self.ac(0.75);
            self.g.linea(&p, false, c, lw * 0.7);
        }
        self.scala(w, h, false);
    }

    fn traccia(&mut self, o: &[f32], w: f32, y: f32, h: f32, c: Col, l: f32) { self.g.linea(&curva(o.len(), |i| (i as f32 / (o.len() - 1) as f32 * w, y - o[i] * h)), false, c, l); }
    fn oscilloscopio(&mut self, w: f32, h: f32, v: usize) {
        self.rete(w, h, 10, 4);
        let (n, lw) = ((w as usize).clamp(120, 700), self.lw(w, h));
        if v == 1 {
            let (a, b) = (self.l.onda(n, Some(0), &self.q), self.l.onda(n, Some(1), &self.q));
            let (c, d) = (self.pc(0.95, 1.0), self.ac(0.95));
            self.traccia(&a, w, h * 0.27, h * 0.23, c, lw * 1.2);
            self.traccia(&b, w, h * 0.73, h * 0.23, d, lw * 1.2);
            if self.scritte {
                let (f, c) = (self.corpo(w, h), self.pc(0.8, 0.6));
                self.g.testo("L", w - f * 0.5, h * 0.27, f, false, Lato::Dx, Riga::Mezzo, c);
                self.g.testo("R", w - f * 0.5, h * 0.73, f, false, Lato::Dx, Riga::Mezzo, c);
            }
            return;
        }
        if v == 3 {
            let m = self.st.sw.len().min(24);
            for j in (0..m).rev() {
                let o = &self.st.sw[j];
                let (f, y) = (1.0 - j as f32 / m as f32, h * (0.94 - 0.86 * (j as f32 + 0.5) / m as f32));
                let p = curva(160, |i| (i as f32 / 159.0 * w, y - o[i] * h * 0.085 * (PI * i as f32 / 159.0).sin().max(0.0).powf(0.6)));
                let c = self.pc(0.35 + 0.65 * f, 0.3 + 0.7 * f);
                self.g.linea(&p, false, c, lw * (0.7 + 0.6 * f));
            }
            return;
        }
        let o = self.l.onda(n, None, &self.q);
        if v == 2 {
            let a = 0.25 + 0.65 * (self.z)("riem");
            let c = self.sfuma([0.0, 0.0, 0.0, h], 0.95, 0.4, a, a);
            return self.g.area(&curva(n, |i| (i as f32 / (n - 1) as f32 * w, h / 2.0 - o[i].abs() * h * 0.45)), |i| h / 2.0 + o[i].abs() * h * 0.45, c);
        }
        let (c, d) = (self.pc(0.6, 0.2), self.pc(0.97, 1.0));
        self.traccia(&o, w, h / 2.0, h * 0.45, c, lw * 5.0);
        self.traccia(&o, w, h / 2.0, h * 0.45, d, lw * 1.4);
    }

    fn barre(&mut self, w: f32, h: f32, v: usize) {
        let or = v == 3;
        let (ll, t) = if or { (h, w) } else { (w, h) };
        let n = ((if or { 26.0 } else { (w / 9.0).min(64.0) } * self.q.dett).round() as usize).max(8);
        let a = self.l.a(n, self.q.am);
        let c = ll / n as f32;
        let b = c * 0.76;
        for i in 0..n {
            let q = a[if v == 2 { ((i as f32 - (n - 1) as f32 / 2.0).abs() * 2.0) as usize } else { i }.min(n - 1)];
            let p = i as f32 * c + (c - b) / 2.0;
            let l = q * t * if v == 2 { 0.46 } else { 0.9 };
            let r = |s: &mut Self, u: f32, d: f32, c: Sfuma| if or { s.g.rett(u, ll - p - b, d, b, c) } else { s.g.rett(p, t - u - d, b, d, c) };
            if v == 1 {
                let nn = 22;
                let u = t * 0.94 / nn as f32;
                for j in 0..nn {
                    let f = j as f32 / nn as f32;
                    let c = if f >= q { self.pc(0.3, 0.16) } else if f > 0.8 { self.ac(1.0) } else { self.pc(0.35 + 0.65 * f, 1.0) };
                    r(self, j as f32 * u + u * 0.12, u * 0.76, c.into());
                }
                continue;
            }
            if v == 2 { let c = self.pc(0.45 + 0.5 * q, 1.0); self.g.rett(p, h / 2.0 - l, b, l * 2.0, c); continue; }
            let sf = self.sfuma(if or { [0.0, 0.0, l, 0.0] } else { [0.0, h, 0.0, h - l] }, 0.25, 0.4 + 0.55 * q, 1.0, 1.0);
            r(self, 0.0, l, sf);
            if self.picchi {
                let k = (self.l.picchi[(((i as f32 + 0.5) * NB as f32 / n as f32) as usize).min(NB - 1)] * self.q.am).min(1.0);
                let c = self.ac(1.0);
                r(self, k * t * 0.9, (t * 0.007).max(1.5), c.into());
            }
        }
        if v < 2 { self.scala(w, h, false); }
        if or { self.scala(w, h, true); }
    }

    fn radiale(&mut self, w: f32, h: f32, v: usize) {
        let r = w.min(h) * 0.47 * (self.eff)("zoom");
        let (r0, lw) = (r * 0.26, self.lw(w, h));
        let o = self.g.o;
        self.g.centro(o[0] + w / 2.0, o[1] + h / 2.0, self.tr * 0.5);
        if v == 0 || v == 2 {
            let m = if v == 2 { 1 } else { ((11.0 * (self.z)("mem")).round() as usize + 1).min(14) };
            for j in (0..m).rev() {
                let Some(a) = self.st.st.get(j * 2) else { continue };
                let f = 1.0 - j as f32 / m as f32;
                let p = curva(192, |i| { let q = a[(96 - i as i32).unsigned_abs().min(95) as usize]; let t = i as f32 / 192.0 * TAU - PI / 2.0; let r = r0 + j as f32 * r * 0.028 + q.powf(1.1) * (r - r0) * 0.86; (t.cos() * r, t.sin() * r) });
                if v == 2 { let c = [self.pc(0.15, 0.1), self.pc(0.85, 0.3 + 0.7 * (self.z)("riem"))]; self.g.ventaglio(&p, r0 * 0.6, r, c); }
                let c = self.pc(0.35 + 0.62 * f, 0.15 + 0.85 * f * f);
                self.g.linea(&p, true, c, lw * if j > 0 { 0.8 } else { 1.5 });
            }
        }
        if v == 1 {
            let n = (120.0 * self.q.dett.min(1.5)).round() as usize;
            let a = self.l.a(n / 2, self.q.am);
            for i in 0..n {
                let q = a[if (i as f32) < n as f32 / 2.0 { i } else { n - 1 - i }.min(a.len() - 1)];
                let (z, c) = (i as f32 / n as f32 * TAU - PI / 2.0).sin_cos();
                let rr = r0 + q * (r - r0);
                let k = self.pc(0.35 + 0.65 * q, 1.0);
                self.g.segm((c * r0, z * r0), (c * rr, z * rr), k, (TAU * r0 / n as f32 * 0.7).max(1.0));
            }
        }
        if v == 3 {
            // spirale: un giro per ottava
            let a = self.l.a(420, self.q.am);
            let ot = (self.q.fq(1.0) / self.q.fq(0.0)).log2();
            for (i, q) in a.iter().enumerate().skip(1) {
                let u = i as f32 / 420.0;
                let (s, c) = (u * ot * TAU - PI / 2.0).sin_cos();
                let rr = r * (0.1 + 0.86 * u);
                let k = self.pc(0.18 + 0.82 * q, 0.25 + 0.75 * q);
                self.g.disco(c * rr, s * rr, r * (0.004 + 0.045 * q * q), k);
            }
        }
        self.g.centro(o[0], o[1], 0.0);
    }
    fn fase(&mut self, w: f32, h: f32, s: &mut Cella, v: usize) {
        let (lw, m, l) = (self.lw(w, h), w.min(h), self.l);
        let stereo = self.fasm == 1 || self.fasm == 0 && !l.mono;
        let zo = (self.eff)("zoom");
        let (xx, yy) = (if v == 2 { w * 0.47 } else { m * 0.46 } * zo, if v == 2 { h * 0.46 } else { m * 0.46 } * zo);
        let gr = (self.z)("grl");
        if self.misura && gr > 0.01 {
            let c = self.pc(0.6, gr * 0.4);
            self.g.segm((w / 2.0, 0.0), (w / 2.0, h), c, 1.0);
            self.g.segm((0.0, h / 2.0), (w, h / 2.0), c, 1.0);
            self.g.ellisse(w / 2.0, h / 2.0, xx, yy, c, 1.0);
        }
        // ultime figure: persistenza propria, sempre leggibile
        let am = self.q.am;
        let mut mxs = s.mx;
        let mut fig = |d: f32| -> Vec<f32> {
            const N: usize = 560;
            let mut o = vec![0f32; N * 2];
            let mut mx = 1e-9;
            for i in 0..N {
                let j = 2 + i * 2;
                let (x, y) = if stereo && d == 1.0 {
                    let [a, b] = [0, 1].map(|c| (l.w[c][j] + l.w[c][j - 1] + l.w[c][j + 1]) / 3.0);
                    ((a - b) * 0.9, (a + b) * 0.7)
                } else {
                    let q = (j + (l.rit * d).round() as usize).min(2040);
                    let f = |i: usize| (l.m[i - 2] + l.m[i] * 2.0 + l.m[i + 2]) / 4.0;
                    (f(j), f(q))
                };
                (o[i * 2], o[i * 2 + 1]) = (x, y);
                mx += x * x + y * y;
            }
            let mx = (mx / N as f32 / 2.0).sqrt() * 2.0;
            mxs = if mxs > 0.0 { mxs + (mx - mxs) * if mx > mxs { 0.6 } else { 0.12 } } else { mx };
            let z = 0.9 * am.min(1.1) / mxs.max(l.pk * 0.03).max(0.0008);
            for x in &mut o { let q = *x * z; *x = if q.abs() < 0.8 { q } else { q.signum() * (0.8 + 0.2 * ((q.abs() - 0.8) * 4.0).tanh()) }; }
            o
        };
        s.fig.push_back((0..if v == 3 { 3 } else { 1 }).map(|i| fig(1.0 + i as f32 * 0.7)).collect());
        s.mx = mxs;
        let tieni = ((5.0 * (self.z)("mem")).round() as usize).max(1);
        while s.fig.len() > tieni { s.fig.pop_front(); }
        let o = self.g.o;
        self.g.centro(o[0] + w / 2.0, o[1] + h / 2.0, 0.0);
        let quante = s.fig.len();
        for (j, ff) in s.fig.iter().enumerate() {
            let f = (j + 1) as f32 / quante as f32;
            for (q, p) in ff.iter().enumerate() {
                let n = p.len() / 2;
                let pt = |i: usize| (p[i * 2] * xx, -p[i * 2 + 1] * yy);
                if v == 1 {
                    let (c, r) = (self.pc(0.5 + 0.5 * f, 0.25 + 0.75 * f), lw * 1.5);
                    for i in 0..n { let (x, y) = pt(i); self.g.rett(x - r / 2.0, y - r / 2.0, r, r, c); }
                    continue;
                }
                // curve fra i punti di mezzo
                let mut c = vec![pt(0)];
                for i in 1..n - 1 {
                    let (k, z) = (pt(i), pt(i + 1));
                    let a = c[c.len() - 1];
                    let e = ((k.0 + z.0) / 2.0, (k.1 + z.1) / 2.0);
                    let passi = (((a.0 - e.0).abs() + (a.1 - e.1).abs()) / 6.0).ceil().clamp(1.0, 5.0) as usize;
                    for t in 1..=passi { let t = t as f32 / passi as f32; let u = 1.0 - t; c.push((a.0 * u * u + k.0 * 2.0 * u * t + e.0 * t * t, a.1 * u * u + k.1 * 2.0 * u * t + e.1 * t * t)); }
                }
                let col = if q == 1 { self.ac(0.2 + 0.6 * f) } else { self.pc(if q == 2 { 0.5 } else { 0.55 + 0.43 * f }, 0.12 + 0.8 * f * f) };
                self.g.linea(&c, false, col, lw * (0.7 + 0.6 * f));
            }
        }
        self.g.centro(o[0], o[1], 0.0);
        if self.scritte {
            let (f, c) = (self.corpo(w, h), self.pc(0.8, 0.55));
            let t = if stereo { "STEREO".to_string() } else { format!("RITARDO {:.1} ms", l.rit / l.rate * 1e3) };
            self.g.testo(&t, w - f * 0.5, h - f * 0.4, f, false, Lato::Dx, Riga::Basso, c);
        }
    }

    fn bande(&mut self, w: f32, h: f32, v: usize) {
        let n = self.st.sb.len().min((240.0 * (self.z)("mem")).round() as usize);
        let lw = self.lw(w, h);
        if n < 2 { return; }
        let st = self.st;
        let x = |i: usize| w - i as f32 / (n - 1) as f32 * w;
        let at = |i: usize, b: usize| st.sb[i][b];
        if v == 1 {
            self.rete(w, h, 8, 4);
            for b in 0..6 {
                let c = if b == 0 { self.ac(1.0) } else { self.pc(0.3 + b as f32 * 0.14, 0.9) };
                self.g.linea(&curva(n, |i| (x(i), h * 0.96 - at(i, b) * h * 0.9)), false, c, lw * 1.2);
            }
            return;
        }
        if v == 2 {
            let k = h * 0.92 / 6.0;
            let mut y: Vec<f32> = (0..n).map(|i| -st.sb[i].iter().sum::<f32>() / 2.0).collect();
            for b in 0..6 {
                let c = if b == 5 { self.ac(0.85) } else { self.pc(0.25 + b as f32 * 0.16, 0.9) };
                self.g.area(&curva(n, |i| (x(i), h / 2.0 + y[i] * k)), |i| h / 2.0 + (y[i] + at(i, b)) * k, c);
                for (i, y) in y.iter_mut().enumerate() { *y += at(i, b); }
            }
            return;
        }
        let rh = h / 6.0;
        for (b, banda) in BD.iter().enumerate() {
            let y = (5 - b) as f32 * rh;
            if v == 3 {
                let passo = (n / n.min(120)).max(1);
                let l = w / n as f32 * passo as f32;
                for i in (0..n).step_by(passo) { let c = self.pc(at(i, b), 1.0); self.g.rett(x(i) - l - 1.0, y + rh * 0.06, l + 1.5, rh * 0.88, c); }
            } else {
                let p = curva(n, |i| (x(i), y + rh * 0.96 - at(i, b) * rh * 0.86));
                let (c, d) = (self.pc(0.35 + b as f32 * 0.09, 0.2 + 0.6 * (self.z)("riem")), self.pc(0.6 + b as f32 * 0.07, 1.0));
                self.g.area(&p, |_| y + rh * 0.96, c);
                self.g.linea(&p, false, d, lw);
            }
            if self.scritte { let (f, c) = (self.corpo(w, h), self.pc(0.9, 0.7)); self.g.testo(banda.2, w - f * 0.5, y + f * 0.3, f, false, Lato::Dx, Riga::Alto, c); }
        }
    }

    fn matrice(&mut self, w: f32, h: f32, v: usize) {
        let dett = self.q.dett;
        if v == 2 {
            let c = ((16.0 * dett).round() as usize).max(4);
            let r = ((c as f32 * h / w).round() as usize).max(3);
            let (cw, rh) = (w / c as f32, h / r as f32);
            for (i, k) in self.l.a(c * r, self.q.am).into_iter().take(c * r).enumerate() {
                let (x, y, e) = ((i % c) as f32, (i / c) as f32, 0.9 * (0.15 + 0.85 * k));
                let q = self.pc(0.12 + 0.88 * k, 0.35 + 0.65 * k);
                self.g.rett((x + 0.5 - e / 2.0) * cw, h - (y + 0.5 + e / 2.0) * rh, cw * e, rh * e, q);
            }
            return;
        }
        let r = ((22.0 * dett).round() as usize).max(8);
        let cw = h / r as f32;
        let c = ((w / cw).round() as usize).max(4);
        let (ww, lw) = (w / c as f32, self.lw(w, h));
        for j in 0..c {
            let Some(a) = self.st.st.get(j * 2) else { break };
            let x = w - (j + 1) as f32 * ww;
            for q in 0..r {
                let k = (q * 96 / r..((q + 1) * 96).div_ceil(r)).fold(0f32, |m, i| m.max(a[i.min(95)]));
                if k < 0.03 { continue; }
                let y = h - (q + 1) as f32 * cw;
                let col = self.pc(0.25 + 0.75 * k, 1.0);
                if v == 1 { self.g.disco(x + ww / 2.0, y + cw / 2.0, cw * 0.5 * k, col); }
                else if v == 3 {
                    let (s, e) = ((k * PI).sin_cos(), ww * 0.48 * k);
                    self.g.segm((x + ww / 2.0 - s.1 * e, y + cw / 2.0 - s.0 * e), (x + ww / 2.0 + s.1 * e, y + cw / 2.0 + s.0 * e), col, lw);
                } else { let c = self.pc(k, 1.0); self.g.rett(x + ww * 0.08, y + cw * 0.08, ww * 0.84, cw * 0.84, c); }
            }
        }
    }

    fn livello(&mut self, w: f32, h: f32, s: &mut Cella, v: usize) {
        let sl = &self.st.sl;
        let n = sl.len().min((260.0 * (self.z)("mem")).round() as usize);
        let lw = self.lw(w, h);
        if n < 2 { return; }
        let m = (0..n).fold(0.004f32, |m, i| m.max(sl[i][1]));
        s.max = if s.max > 0.0 { s.max + (m - s.max) * 0.08 } else { m };
        let (max, am) = (s.max, self.q.am);
        let at = |i: usize, k: usize| ((sl[i][k] / max).powf(0.7) * am).min(1.0);
        let x = |i: usize| w - i as f32 / (n - 1) as f32 * w;
        if v == 2 {
            let r = w.min(h) * 0.47 * (self.eff)("zoom");
            let o = self.g.o;
            self.g.centro(o[0] + w / 2.0, o[1] + h / 2.0, self.tr * 0.4);
            let c = self.pc(0.9, 1.0);
            self.g.linea(&curva(n, |i| { let u = i as f32 / n as f32; let (s, c) = (u * TAU * 3.0).sin_cos(); let r = r * (1.0 - u * 0.75) * (0.72 + 0.28 * at(i, 1)); (c * r, s * r) }), false, c, lw * 1.3);
            return self.g.centro(o[0], o[1], 0.0);
        }
        self.rete(w, h, 8, 4);
        if v == 1 {
            let m = n.min((w / (lw * 3.0).max(3.0)).round() as usize).max(1);
            for i in 0..m {
                let j = (n - 1).min((i as f32 * n as f32 / m as f32) as usize);
                let a = at(j, 1) * h * 0.46;
                let c = if sl[j][2] > 0.85 { self.ac(1.0) } else { self.pc(0.35 + 0.6 * at(j, 1), 1.0) };
                self.g.rett(w - (i as f32 + 0.8) * w / m as f32, h / 2.0 - a, w / m as f32 * 0.6, a * 2.0 + 1.0, c);
            }
            return;
        }
        if v == 3 {
            for i in (0..n).step_by(2) {
                let k = sl[i][2] > 0.85;
                let c = if k { self.ac(1.0) } else { self.pc(0.4 + 0.6 * at(i, 1), 1.0) };
                self.g.disco(x(i), h * 0.95 - at(i, 1) * h * 0.88, lw * (1.0 + at(i, 0) * 2.2) * if k { 2.0 } else { 1.0 }, c);
            }
            return;
        }
        let ri = (self.z)("riem");
        let c = self.sfuma([0.0, 0.0, 0.0, h], 0.7, 0.3, 0.3 + 0.6 * ri, 0.15 + 0.4 * ri);
        self.g.area(&curva(n, |i| (x(i), h * 0.97 - at(i, 0) * h * 0.88)), |_| h * 0.97, c);
        let c = self.pc(0.95, 1.0);
        self.g.linea(&curva(n, |i| (x(i), h * 0.97 - at(i, 1) * h * 0.88)), false, c, lw * 1.2);
        for i in 0..n { if sl[i][2] > 0.95 { let c = self.ac(1.0); self.g.rett(x(i), 0.0, lw.max(1.5), h * 0.07, c); } }
    }

    fn strumenti(&mut self, w: f32, h: f32, s: &mut Cella, v: usize) {
        let l = self.l;
        let bpm = (self.bpm > 0.0).then(|| format!("{:.0}", self.bpm));
        if v == 1 {
            let (r, lw) = ((w / 2.0).min(h * 1.1) * 0.44, self.lw(w, h));
            for (k, n) in ["L", "R"].into_iter().enumerate() {
                let (cx, cy) = (w * (0.27 + 0.46 * k as f32), h * 0.5 + r * 0.45);
                let q: f32 = l.w[k].iter().step_by(2).map(|x| x * x).sum();
                let z = ((q / 1024.0).sqrt() / l.pk * 1.9).clamp(0.0, 1.0);
                s.lanc[k] += (z - s.lanc[k]) * 0.18;
                let (a0, a1) = (PI * 1.2, PI * 1.8);
                let c = self.pc(0.5, 0.7);
                self.g.arco(cx, cy, r, a0, a1 - a0, c, lw * 1.4, None);
                let raggio = |t: f32, a: f32, b: f32| { let (s, c) = t.sin_cos(); ((cx + c * r * a, cy + s * r * a), (cx + c * r * b, cy + s * r * b)) };
                for i in 0..=10 {
                    let c = if i > 7 { self.ac(1.0) } else { self.pc(0.8, 1.0) };
                    let (a, b) = raggio(a0 + (a1 - a0) * i as f32 / 10.0, 1.0, if i % 5 > 0 { 0.93 } else { 0.87 });
                    self.g.segm(a, b, c, lw * 1.4);
                }
                let (a, b) = raggio(a0 + (a1 - a0) * s.lanc[k], 0.15, 0.97);
                let (c, d) = (self.pc(1.0, 1.0), self.pc(0.8, 1.0));
                self.g.segm(a, b, c, lw * 2.0);
                self.g.testo(n, cx, cy + r * 0.12, r * 0.2, false, Lato::Centro, Riga::Base, d);
            }
            return;
        }
        if v == 2 {
            let f = (h * 0.6).min(w * 0.34);
            let (c, d) = (self.pc(0.45 + 0.55 * self.kick.min(1.0), 1.0), self.pc(0.7, 0.8));
            self.g.testo(bpm.as_deref().unwrap_or("– –"), w / 2.0, h * 0.5 + f * 0.36, f, true, Lato::Centro, Riga::Base, c);
            return self.g.testo("BPM", w / 2.0, h * 0.5 + f * 0.56, f * 0.12, false, Lato::Centro, Riga::Base, d);
        }
        let db = |x: f32| if x > 1e-5 { format!("{:.1}", 20.0 * x.log10()) } else { "−∞".into() };
        let f = (w * if v == 3 { 0.09 } else { 0.075 }).min(h / 6.4);
        let righe = [("RMS", db(l.rms), "dBFS"), ("PICCO", db(l.pic), "dBFS"), ("CENTROIDE", format!("{:.0}", l.cent), "Hz"), ("BPM", bpm.unwrap_or("–".into()), ""), ("FLUSSO", format!("{:.1}", l.flux), "")];
        for (i, (a, b, c)) in righe.into_iter().enumerate() {
            let y = h * (0.17 + i as f32 * 0.18);
            let (p, d) = (self.pc(0.7, 0.75), self.pc(0.95, 1.0));
            self.g.testo(a, w * 0.05, y - f * if v == 3 { 0.0 } else { 0.72 }, f * 0.4, false, Lato::Sx, Riga::Base, p);
            if v == 3 { self.g.testo(format!("{b} {c}").trim_end(), w * 0.95, y, f * 0.85, true, Lato::Dx, Riga::Base, d); continue; }
            self.g.testo(&b, w * 0.05, y + f * 0.12, f * 0.85, true, Lato::Sx, Riga::Base, d);
            let m = self.g.largo(&b, f * 0.85);
            self.g.testo(c, w * 0.05 + m + f * 0.25, y + f * 0.12, f * 0.4, false, Lato::Sx, Riga::Base, p);
        }
        if v == 0 {
            let (x, bw) = (w * 0.52, w * 0.43 / 6.0);
            for (i, b) in BD.iter().enumerate() {
                let (q, x) = (l.banda(&self.q, b.0, b.1), x + i as f32 * bw);
                let (c, d, e) = (self.pc(0.18, 0.5), if q > 0.85 { self.ac(1.0) } else { self.pc(0.35 + 0.6 * q, 1.0) }, self.pc(0.8, 0.7));
                self.g.rett(x + bw * 0.12, h * 0.1, bw * 0.76, h * 0.72, c);
                self.g.rett(x + bw * 0.12, h * 0.82 - q * h * 0.72, bw * 0.76, q * h * 0.72, d);
                self.g.testo(b.3, x + 0.5 * bw, h * 0.9, (f * 0.34).min(bw * 0.3), false, Lato::Centro, Riga::Base, e);
            }
        }
    }

    fn anelli(&mut self, w: f32, h: f32, s: &mut Cella, v: usize) {
        let r = w.min(h) * 0.48 * (self.eff)("zoom");
        let n = ((34.0 * self.q.dett).round() as usize).max(8);
        let a = self.l.a(n, self.q.am);
        let d = r * 0.9 / n as f32;
        if s.giri.len() != n { s.giri = (0..n).map(|i| i as f32 * 0.7).collect(); }
        let gi = 1.0 + (self.z)("giroF").abs() * 2.0;
        for (i, k) in a.into_iter().enumerate().take(n) {
            let rr = r * 0.1 + (i as f32 + 0.5) * d;
            if v != 0 { s.giri[i] = (s.giri[i] + (0.002 + 0.03 * k) * if i % 2 > 0 { -1.0 } else { 1.0 } * gi * self.vrate) % TAU; }
            let c = if v == 1 && k > 0.8 { self.ac(1.0) } else { self.pc(0.12 + 0.88 * k, 0.35 + 0.65 * k) };
            let lar = d * match v { 2 => 0.15 + 0.85 * k, 3 => 0.3 + 0.5 * k, _ => 0.72 };
            self.g.arco(w / 2.0, h / 2.0, rr, s.giri[i] + self.tr * 0.3, if v == 1 { TAU * (0.04 + 0.94 * k) } else { TAU }, c, lar, (v == 3).then_some((rr * 0.09, rr * 0.09 * (1.6 - k))));
        }
    }

    /// la forma d'onda nello spazio (tre ritardi) che gira
    fn orbita(&mut self, w: f32, h: f32, s: &mut Cella, v: usize) {
        let l = self.l;
        let m = w.min(h) * 0.42 * (self.eff)("zoom");
        let (n, lw, d) = (if v == 1 { 520 } else { 760 }, self.lw(w, h), l.rit);
        let mx = (l.m.iter().step_by(4).map(|x| x * x).sum::<f32>() / 512.0 + 1e-9).sqrt() * 2.0;
        s.mx = if s.mx > 0.0 { s.mx + (mx - s.mx) * if mx > s.mx { 0.7 } else { 0.12 } } else { mx };
        let k = self.q.am * 1.05 / s.mx.max(0.0008);
        let (z, c) = (self.tr * 1.2).sin_cos();
        let pros = (self.z)("pros");
        let punto = |j: f32| {
            let f = |i: f32| { let i = (i.max(0.0) as usize).clamp(2, 2045); let q = (l.m[i - 2] + l.m[i] * 2.0 + l.m[i + 2]) / 4.0 * k; if q.abs() < 0.8 { q } else { q.signum() * (0.8 + 0.3 * ((q.abs() - 0.8) * 2.0).tanh()) } };
            let (x, y, q) = (f(j), f(j + d), f(j + d * 2.0));
            let (xx, qq) = (x * c + q * z, q * c - x * z);
            let e = 1.0 / (1.7 - qq * 0.45 * pros) * 1.7;
            (xx * m * e, -y * m * e, qq)
        };
        let o = self.g.o;
        self.g.centro(o[0] + w / 2.0, o[1] + h / 2.0, 0.0);
        let p: Vec<_> = (0..n).map(|i| punto(2.0 + i as f32 * 2.0)).collect();
        let forza = |i: usize| (0.55 + p[i].2 * 0.45).clamp(0.0, 1.0);
        if v == 1 {
            for (i, q) in p.iter().enumerate().skip(1) { let f = forza(i); let (r, c) = (lw * (0.8 + 2.0 * f), self.pc(0.3 + 0.7 * f, 0.3 + 0.7 * f)); self.g.rett(q.0 - r / 2.0, q.1 - r / 2.0, r, r, c); }
        } else {
            let st: Vec<(Col, f32)> = (0..n).map(|i| { let f = forza(i); (if v == 3 && i % 90 < 18 { self.ac(1.0) } else { self.pc(0.3 + 0.7 * f, 0.25 + 0.7 * f) }, lw * (0.5 + 1.1 * f)) }).collect();
            self.g.tratti(&p.iter().map(|q| (q.0, q.1)).collect::<Vec<_>>(), false, true, |i| st[(i + 1).min(n - 1)]);
            if v == 2 { for i in 1..n { self.g.segm((p[i].0, p[i].1), (0.0, 0.0), st[i].0, st[i].1); } }
        }
        self.g.centro(o[0], o[1], 0.0);
    }
}

// ---------- shader del finale ----------

/// un quinto delle righe, gia' con lo specchio
const SH_PICCOLO: &str = r#"
struct U { rx: f32, ry: f32, sx: f32, sy: f32 };
fn spc(p: vec2<f32>) -> vec2<f32> { return vec2<f32>(select(p.x, 1.0 - p.x, u.sx > 0.5 && p.x > 0.5), select(p.y, 1.0 - p.y, u.sy > 0.5 && p.y > 0.5)); }
@fragment fn fs_piccolo(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    for (var y = -1; y < 2; y++) { for (var x = -1; x < 2; x++) { c += tx(A, smp, spc(i.uv + vec2<f32>(f32(x), f32(y)) * vec2<f32>(u.rx, u.ry) * 1.7)).rgb; } }
    return vec4<f32>(c / 9.0, 1.0);
}
"#;
/// A disegno, B bagliore, D quadro di prima
const SH_FINALE: &str = r#"
struct U { sx: f32, sy: f32, bag: f32, sf: f32 };
@fragment fn fs_finale(i: VOut) -> @location(0) vec4<f32> {
    let p = vec2<f32>(select(i.uv.x, 1.0 - i.uv.x, u.sx > 0.5 && i.uv.x > 0.5), select(i.uv.y, 1.0 - i.uv.y, u.sy > 0.5 && i.uv.y > 0.5));
    var c = tx(A, smp, p).rgb;
    if (u.bag > 0.0) { c += tx(B, smp, i.uv).rgb * u.bag; }
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    if (u.sf > 0.0) { c = mix(c, tx(D, smp, i.uv).rgb, u.sf); }
    return vec4<f32>(c, 1.0);
}
"#;
const SH_COPIA: &str = "struct U { a: vec4<f32> };\n@fragment fn fs_copia(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(tx(A, smp, i.uv).rgb, 1.0); }";
const PICCOLO: usize = 0;
const SFOCA: usize = 1;
const FINALE: usize = 2;
const COPIA: usize = 3;
const COPIA2: usize = 4;
fn passi() -> [pagina::Passo; 5] {
    let p = pagina::passo;
    [p("fs_piccolo", &[SH_PICCOLO], 1, F16), p("fs_blur", &[pagina::SH_BLUR], 1, F16), p("fs_finale", &[SH_FINALE], 3, F16), p("fs_copia", &[SH_COPIA], 1, OUTF), p("fs_copia", &[SH_COPIA], 1, F16)]
}

// ---------- canale ----------

/// colonne e righe della storia dello spettro: 256 bande, e sotto le stesse in 48
const COLONNE: usize = 256;
const RIGHE: usize = NB + 48;

struct Tele { q: [Tx; 2], g: [Tx; 2], sn: Tx, out: Tx }
impl Tele {
    fn new(d: &wgpu::Device, (w, h): (u32, u32)) -> Self {
        let t = |f| mk(d, w, h, f);
        let p = || mk(d, (w / 5).max(8), (h / 5).max(8), F16);
        Self { q: [t(F16), t(F16)], g: [p(), p()], sn: t(F16), out: t(OUTF) }
    }
}
struct Ch {
    dis: (u32, u32),
    te: Tele,
    ora: usize,
    tav: Tavolo,
    storia: (wgpu::Texture, wgpu::TextureView),
    ultima: usize,
    l: Lettura,
    s: Storia,
    celle: Vec<Cella>,
    /// griglia, viste e varianti di adesso: se cambiano si dissolve dal quadro di prima
    chi: [f32; 13],
    sfu: f32,
    primo: bool,
    z: [f32; MAXP],
    gt: f32,
    tr: f32,
    /// tempo dai colpi di cassa
    tempo: f64,
    colpo: f64,
    kick: f32,
    ist: Vec<f32>,
    bpm: f32,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn battito(&mut self) {
        let d = (self.tempo - self.colpo) as f32 * 1000.0;
        self.colpo = self.tempo;
        if !(240.0..=2000.0).contains(&d) { return self.ist.clear(); }
        let mut b = 6e4 / d;
        while b < 72.0 { b *= 2.0; }
        while b > 184.0 { b /= 2.0; }
        self.ist.push(b);
        if self.ist.len() > 9 { self.ist.remove(0); }
        if self.ist.len() > 3 {
            let mut m = self.ist.clone();
            m.sort_by(f32::total_cmp);
            let m = m[m.len() / 2];
            self.bpm = if self.bpm > 0.0 && (m - self.bpm).abs() < 8.0 { self.bpm + (m - self.bpm) * 0.2 } else { m };
        }
    }
}

pub struct Gpu {
    kit: Option<(Kit, Mano)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Mano)>,
    chans: HashMap<usize, Ch>,
    /// ultimi campioni dell'audio della reattivita', messi dal motore prima di disegnare
    pub suono: Option<Suono>,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader spectra".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Mano::new(&dev))); });
        Self { kit: None, pronto, chans: HashMap::new(), suono: None }
    }
    pub fn begin(&mut self) {
        if self.kit.is_none() { self.kit = self.pronto.try_recv().ok(); }
        if let Some(k) = &mut self.kit { k.0.begin(); }
    }
    /// aspetta gli shader (prove)
    #[cfg(test)]
    pub fn aspetta(&mut self) { if self.kit.is_none() { self.kit = self.pronto.recv().ok(); } }

    /// prepara il frame del canale nella sua texture di uscita. `ear`: bassi, medi, alti, kick
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Spectra2, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, mano)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let ix = |k: &str| Spectra2::ix(k);
        let chi: [f32; 13] = std::array::from_fn(|i| p.v[if i < 4 { i } else { ix("q1") + i - 4 }]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let st = device.create_texture(&wgpu::TextureDescriptor { label: Some("storia spettro"), size: wgpu::Extent3d { width: COLONNE as u32, height: RIGHE as u32, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
            let v = st.create_view(&Default::default());
            Ch {
                dis, te: Tele::new(device, dis), ora: 0, tav: Tavolo::new(device), storia: (st, v), ultima: 0, l: Lettura::new(), s: Storia::default(), celle: Vec::new(), chi, sfu: 0.0, primo: true, z: p.v, gt: 0.0, tr: 0.0, tempo: 0.0, colpo: -9.0, kick: 0.0, ist: Vec::new(), bpm: 0.0,
                tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd, caso: Caso::new(0xA54F_F53A ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            }
        });
        if c.dis != dis { c.dis = dis; c.te = Tele::new(device, dis); (c.primo, c.sfu) = (true, 0.0); c.celle.clear(); }
        let riparti = c.seq != p.seq || c.cmd[0] != p.cmd[0];
        if chi != c.chi || riparti {
            // da qui si dissolve: si tiene il quadro mostrato fin adesso
            if !c.primo && p.g("dis3") >= 0.03 { kit.pass(g, COPIA2, &c.te.sn.view, &[&c.te.q[c.ora].view], &[0.0; 4]); c.sfu = 1.0; }
            c.chi = chi;
        }
        if riparti { c.s = Storia::default(); c.celle.clear(); }
        (c.seq, c.cmd) = (p.seq, p.cmd);

        // --- tempo e valori ---
        let m = p.mods(ear);
        let mm = |k: &str| TARGETS.iter().position(|t| *t == k).map_or(0.0, |i| m[i]);
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.tinte.insegui(p, p.g("dis2"), sec);
        let s = sec.min(0.1);
        let k = 1.0 - (-s * 6.0).exp();
        for (i, q) in PARAMS.iter().enumerate() { c.z[i] = if q.4 { p.v[i] } else { c.z[i] + (p.v[i] - c.z[i]) * k }; }
        let z = c.z;
        let zg = |k: &str| z[ix(k)];
        let eff = |k: &str| {
            let (v, m) = (zg(k), mm(k));
            match k {
                "scia" => (v + m * 0.6).min(0.97),
                "bag" => v + m * 0.9,
                "giroF" => v + m * 2.0,
                "zoom" => v * (1.0 + m * 0.3),
                "amp" => v * (1.0 + m * 0.6),
                _ => v * (1.0 + m * 1.1),
            }
        };
        let vrate = p.g("vrate");
        c.gt = (c.gt + p.g("giro") * s * vrate) % 360.0;
        c.tempo += sec as f64;
        if ear[3] > 0.45 && ear[3] > c.kick + 0.2 { c.battito(); }
        c.kick = ear[3];

        // --- tavolozza: 256 passi dal fondo all'alto ---
        let col = c.tinte.mix((zg("mix") + mm("mix")).min(1.0));
        let (giro, inv) = ((p.g("tinta") + c.gt + mm("tinta") * 120.0).to_radians(), (p.g("inv") > 0.0) != (mm("inv") > 0.5));
        let q: [[f32; 3]; 5] = std::array::from_fn(|i| { let v = colore([col[i * 4], col[i * 4 + 1], col[i * 4 + 2]], giro, inv); [v[0], v[1], v[2]].map(|x| x * 255.0) });
        let (lu, con) = (eff("lumi").max(0.0), zg("con"));
        const S: [f32; 4] = [0.0, 0.32, 0.68, 1.0];
        let lut: [[u8; 3]; 256] = std::array::from_fn(|i| {
            let v = (i as f32 / 255.0).powf(con);
            let j = if v > S[2] { 2 } else if v > S[1] { 1 } else { 0 };
            let u = (v - S[j]) / (S[j + 1] - S[j]);
            std::array::from_fn(|n| { let a = q[j][n] + (q[j + 1][n] - q[j][n]) * u; (q[0][n] + (a - q[0][n]) * lu).clamp(0.0, 255.0) as u8 })
        });
        let (acc, fon) = (q[4].map(|x| (x * lu.min(1.4)).min(255.0) as u8), q[0].map(|x| x as u8));

        // --- suono e storia ---
        let am = eff("amp");
        // frequenze, spinta e lisciatura dirette come nella pagina, il resto liscio
        let tg = Taglio { fmin: p.g("fmin"), fmax: p.g("fmax"), pend: p.g("pend"), lisc: p.g("lisc"), equi: zg("equi"), dina: zg("dina"), cad: zg("cad"), sala: p.g("sala") > 0.0, am, dett: zg("dett") };
        c.l.leggi(self.suono.as_ref(), &tg, s);
        c.s.resto += s * 40.0 * eff("fvel").max(0.02) * vrate;
        let mut fatti = 0;
        while c.s.resto >= 1.0 && fatti < 8 {
            c.s.resto -= 1.0;
            fatti += 1;
            let h = &mut c.s;
            h.st.push_front(c.l.a(96, am));
            h.sb.push_front(BD.map(|b| c.l.banda(&tg, b.0, b.1)));
            h.sl.push_front([c.l.rms, c.l.pic, ear[3]]);
            h.n += 1;
            if h.n % 3 == 0 { h.sw.push_front(c.l.onda(160, None, &tg)); h.sw.truncate(26); }
            h.st.truncate(300);
            h.sb.truncate(600);
            h.sl.truncate(600);
            c.ultima = (c.ultima + 1) % COLONNE;
            let d: Vec<u8> = c.l.a(NB, am).iter().chain(&c.l.a(48, am)).map(|x| (x * 255.0) as u8).collect();
            queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &c.storia.0, mip_level: 0, origin: wgpu::Origin3d { x: c.ultima as u32, y: 0, z: 0 }, aspect: wgpu::TextureAspect::All }, &d, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(1), rows_per_image: None }, wgpu::Extent3d { width: 1, height: RIGHE as u32, depth_or_array_layers: 1 });
        }
        if fatti == 8 { c.s.resto = 0.0; }
        c.tr += s * eff("giroF") * vrate;

        // --- disegno ---
        let (w, h) = (dis.0 as f32, dis.1 as f32);
        let grig = p.g("grig") as usize;
        let sing = grig == 0;
        let j = mm("scossa") * w.min(h) * 0.03;
        let (jx, jy) = (j * (c.caso.n() - 0.5), j * (c.caso.n() - 0.5));
        let gp = if sing { 0.0 } else { zg("gap") * w.min(h) / 100.0 };
        let mut d = Pittore {
            g: Foglio::new(mano), l: &c.l, st: &c.s, q: tg, lut: &lut, acc, fon, alt: h, z: &zg, eff: &eff, scritte: p.g("setic") > 0.0, misura: p.g("sgrid") > 0.0, picchi: p.g("spicc") > 0.0, fasm: p.g("fasm") as usize,
            tr: c.tr, kick: ear[3], bpm: c.bpm, vrate, ultima: c.ultima,
        };
        for (k, r) in griglia(grig).into_iter().enumerate() {
            let (v, va) = if sing { (p.g("vista") as usize, p.g("vari") as usize) } else { (p.v[ix("q1") + k] as usize, varia(p.g("seme") as u32, k as u32)) };
            while c.celle.len() <= k { c.celle.push(Cella { chi: (99, 0, 0), ..Default::default() }); }
            let cella = &mut c.celle[k];
            if cella.chi != (v, va, grig) { *cella = Cella { chi: (v, va, grig), ..Default::default() }; }
            let (x, y) = ((r[0] * (w - gp) + gp).round(), (r[1] * (h - gp) + gp).round());
            let (rw, rh) = (((r[0] + r[2]) * (w - gp)).round() - x, ((r[1] + r[3]) * (h - gp)).round() - y);
            if rw < 8.0 || rh < 8.0 { continue; }
            d.g.taglia(x, y, rw, rh);
            // il titolo prende una fascia in alto agli strumenti rettangolari
            let giu = if !sing && d.scritte && matches!(v, 0 | 2 | 3 | 4 | 7 | 8 | 9) { d.corpo(rw, rh) * 1.9 } else { 0.0 };
            d.g.centro(x + jx, y + jy + giu, 0.0);
            d.vista(v, rw, rh - giu, cella, va);
            if sing { continue; }
            d.g.centro(x, y, 0.0);
            let gr = zg("grl");
            if d.misura && gr > 0.01 { let c = d.pc(0.6, gr * 0.7); d.g.linea(&[(0.5, 0.5), (rw - 0.5, 0.5), (rw - 0.5, rh - 0.5), (0.5, rh - 0.5)], true, c, (h / 1080.0).max(1.0)); }
            if d.scritte {
                let f = d.corpo(rw, rh);
                let (l, c) = (d.g.largo(NOMI[v], f), d.pc(0.85, 0.8));
                d.g.rett(1.0, 1.0, l + f * 1.2, f * 1.7, velata(fon, 0.75));
                d.g.testo(NOMI[v], f * 0.6, f * 0.45, f, true, Lato::Sx, Riga::Alto, c);
            }
        }
        let foglio = d.g;
        let sc = eff("scia");
        let al = if sc > 0.01 && !c.primo { (1.0 - sc.powf(s * 60.0 * 0.6)).max(0.02) } else { 1.0 };
        c.tav.stampa(mano, g, foglio, &c.te.q[c.ora], fon, al, &lut, &c.storia.1);

        // --- specchio, bagliore, dissolvenza dal quadro di prima ---
        let te = &c.te;
        let sp = p.g("spec") as u32;
        let (sx, sy) = ((sp & 1) as f32, (sp >> 1) as f32);
        let bag = eff("bag");
        if bag > 0.01 {
            let (gw, gh) = (te.g[0].w as f32, te.g[0].h as f32);
            let k = (gh / 45.0).max(1.0) / 3.3;
            kit.pass(g, PICCOLO, &te.g[0].view, &[&te.q[c.ora].view], &[1.0 / w, 1.0 / h, sx, sy]);
            kit.pass(g, SFOCA, &te.g[1].view, &[&te.g[0].view], &[k / gw, 0.0, 0.0, 0.0]);
            kit.pass(g, SFOCA, &te.g[0].view, &[&te.g[1].view], &[0.0, k / gh, 0.0, 0.0]);
        }
        let sf = c.sfu * c.sfu * (3.0 - 2.0 * c.sfu);
        kit.pass(g, FINALE, &te.q[1 - c.ora].view, &[&te.q[c.ora].view, &te.g[0].view, &te.sn.view], &[sx, sy, if bag > 0.01 { (bag * 0.75).min(1.0) } else { 0.0 }, sf]);
        c.ora = 1 - c.ora;
        kit.pass(g, COPIA, &te.out.view, &[&te.q[c.ora].view], &[0.0; 4]);
        c.sfu = if c.sfu > 0.0 { (c.sfu - s / p.g("dis3").max(0.05)).max(0.0) } else { 0.0 };
        c.primo = false;
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.te.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parametri() {
        assert!(PARAMS.len() <= MAXP);
        let mut p = Spectra2::default();
        p.apply(&json!({ "grig": 9, "q9": 3, "fmax": 99999, "col": ["#ff0000"], "riparti": true }));
        assert_eq!((p.g("grig"), p.g("q9"), p.g("fmax"), p.cmd[0]), (9.0, 3.0, 20000.0, 1));
        assert_eq!((Spectra2::ix("q1"), Spectra2::ix("q9")), (6, 14));
        for (d, t) in [("dbass", "amp"), ("dhigh", "bag"), ("dkick", "lumi")] { assert_eq!(TARGETS[Spectra2::default().g(d) as usize], t); }
        for k in 0..10 { let r = griglia(k); assert!(r.len() <= 9 && (r.iter().map(|r| r[2] * r[3]).sum::<f32>() - 1.0).abs() < 1e-3, "{k}"); }
        // come `varia` della pagina
        assert_eq!((0..9).map(|k| varia(7, k)).collect::<Vec<_>>(), VARIA7);
        assert_eq!(varia(0, 3), 0);
    }
    const VARIA7: [usize; 9] = [0, 0, 0, 0, 1, 0, 0, 1, 0];

    #[test]
    fn shader_validi() {
        for p in passi() {
            let m = naga::front::wgsl::parse_str(&p.src).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
        }
    }

    #[test]
    fn lettura() {
        let mut l = Lettura::new();
        let q = Taglio { fmin: 32.0, fmax: 15000.0, pend: 2.5, lisc: 0.3, equi: 0.55, dina: 46.0, cad: 2.6, sala: true, am: 1.0, dett: 1.0 };
        let mut s = Suono::default();
        for i in 0..LUNGO { let x = (i as f32 / 48000.0 * 440.0 * TAU).sin() * 0.5; s.metti(x, -x * 0.2); }
        for _ in 0..60 { l.leggi(Some(&s), &q, 1.0 / 60.0); }
        // la banda piu' alta e' quella dei 440 Hz, il segnale e' stereo, picco e livello tornano
        let top = (0..NB).max_by(|a, b| l.lv[*a].total_cmp(&l.lv[*b])).unwrap() as f32 / NB as f32;
        assert!((top - q.uq(440.0)).abs() < 0.03, "{top}");
        assert!(!l.mono && (l.pic - 0.5).abs() < 0.01 && (l.rms - 0.2 / 2f32.sqrt()).abs() < 0.01, "{} {}", l.pic, l.rms);
        for _ in 0..400 { l.leggi(None, &q, 1.0 / 60.0); }
        assert!(l.lv.iter().all(|x| *x < 0.01));
    }
}

/// prove sulla scheda vera, senza finestra
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    /// suono di prova, uguale in scratch/spectra2/pagina.js: cassa a 120, un la, un acuto che va e viene
    fn campione(n: usize) -> [f32; 2] {
        let t = n as f64 / 48000.0;
        let w = std::f64::consts::TAU;
        let c = 0.35 * (w * 55.0 * t).sin() * (-4.0 * (t * 2.0).fract()).exp();
        let a = 0.08 * (w * 3000.0 * t).sin() * (0.5 + 0.5 * (w * 2.0 * t).sin());
        [(c + 0.2 * (w * 440.0 * t).sin() + a) as f32, (c + 0.2 * (w * 440.0 * t + 1.0).sin() - a) as f32]
    }
    fn cassa(t: f64) -> f32 { (-(t * 2.0).fract() * 0.5 / 0.22 * 2.3).exp() as f32 }
    fn tela(d: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
        d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] })
    }
    struct Banco { dev: wgpu::Device, q: wgpu::Queue, g: Gpu, s: Suono, k: usize }
    impl Banco {
        fn new() -> Self {
            let (dev, q) = crate::tessuto::misure::device();
            let mut g = Gpu::new(&dev);
            g.aspetta();
            Self { dev, q, g, s: Suono::default(), k: 0 }
        }
        fn passo(&mut self, p: &Spectra2, res: (u32, u32)) {
            for _ in 0..800 { let [l, r] = campione(self.s.n); self.s.metti(l, r); }
            self.k += 1;
            self.g.suono = Some(self.s.clone());
            self.g.begin();
            let mut enc = self.dev.create_command_encoder(&Default::default());
            let t = self.k as f64 / 60.0;
            self.g.frame(&self.dev, &self.q, &mut enc, 0, p, &[0.0, 0.0, 0.0, cassa(t)], t as f32, res);
            self.q.submit([enc.finish()]);
        }
    }

    /// tutte le viste e i preset, da guardare accanto alla pagina: cargo test --release confronto_spectra -- --ignored --nocapture
    #[test]
    #[ignore]
    fn confronto_spectra() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../scratch/spectra2/");
        let (w, h) = (1280u32, 720u32);
        let mut b = Banco::new();
        let pre: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(format!("{dir}prova.json")).unwrap()).unwrap();
        let fermo = json!({ "dis2": 0, "dis3": 0, "res": 1 });
        let mut base = Spectra2::default();
        base.apply(&fermo);
        for _ in 0..240 { b.passo(&base, (w, h)); }
        for (i, v) in pre.iter().enumerate() {
            let mut p = Spectra2::default();
            p.apply(v);
            p.apply(&fermo);
            { let c = b.g.chans.get_mut(&0).unwrap(); c.z = p.v; c.bpm = 120.0; c.tr = 0.0; }
            for _ in 0..12 { b.passo(&p, (w, h)); }
            let fin = tela(&b.dev, w, h);
            let mut kit = Kit::new(&b.dev, &[pagina::passo("fs_copia", &[SH_COPIA], 1, wgpu::TextureFormat::Rgba8Unorm)]);
            kit.begin();
            let buf = b.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (w * h * 4) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let mut enc = b.dev.create_command_encoder(&Default::default());
            kit.pass(&mut Ctx { device: &b.dev, queue: &b.q, enc: &mut enc }, 0, &fin.create_view(&Default::default()), &[b.g.out(0).unwrap()], &[0.0; 4]);
            enc.copy_texture_to_buffer(fin.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            b.q.submit([enc.finish()]);
            buf.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
            b.dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let mut o = b"BM".to_vec();
            for x in [54 + w * h * 4, 0, 54, 40, w, h.wrapping_neg(), 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { o.extend(x.to_le_bytes()); }
            for x in buf.get_mapped_range(..).unwrap().chunks(4) { o.extend([x[2], x[1], x[0], 255]); }
            std::fs::write(format!("{dir}m{i}.bmp"), o).unwrap();
        }
        let l = &b.g.chans[&0].l;
        eprintln!("bande {:?} picco {} livello {} centro {} ritardo {} mono {}", (0..8).map(|i| (l.lv[i * 32] * 1000.0) as i32).collect::<Vec<_>>(), l.pic, l.rms, l.cent, l.rit, l.mono);
    }

    #[test]
    #[ignore]
    fn misura_spectra() {
        let mut b = Banco::new();
        for k in 0..240 { let mut p = Spectra2::default(); p.apply(&json!({ "vista": 0 })); let _ = k; b.passo(&p, (640, 360)); }
        let mut casi: Vec<(String, Value)> = (0..13).map(|v| (NOMI[v].to_lowercase(), json!({ "vista": v }))).collect();
        casi.push(("nove riquadri".into(), json!({ "grig": 9, "seme": 7 })));
        casi.push(("nove fasi, memoria 2".into(), json!({ "grig": 9, "mem": 2, "q1": 6, "q2": 6, "q3": 6, "q4": 6, "q5": 6, "q6": 6, "q7": 6, "q8": 6, "q9": 6 })));
        casi.push(("nove riquadri, 4K pieno".into(), json!({ "grig": 9, "seme": 7, "res": 3 })));
        for (nome, v) in casi {
            let mut p = Spectra2::default();
            p.apply(&v);
            for _ in 0..8 { b.passo(&p, (3840, 2160)); }
            b.dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let (mut best, mut cpu) = (f64::MAX, 0f64);
            for _ in 0..3 {
                let t0 = Instant::now();
                for _ in 0..12 { let a = Instant::now(); b.passo(&p, (3840, 2160)); cpu = cpu.max(a.elapsed().as_secs_f64() * 1000.0); }
                b.dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                best = best.min(t0.elapsed().as_secs_f64() * 1000.0 / 12.0);
            }
            eprintln!("spectra2 {nome:24} 3840x2160 {best:6.2} ms, processore al peggio {cpu:.2} ms");
        }
    }
}
