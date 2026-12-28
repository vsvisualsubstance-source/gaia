//! Tessuto Cristalli (28/12/2026): la pagina "Tessuto Cristalli" della Regia web v56 (blocco tesdata, tes_cristalli)
//! portata nel motore come generatore "cristalli". Cristalli che crescono: su un filo di metallo, a foresta, ad aghi,
//! a felce, da vicino, a stella, e una lastra di ghiaccio con brina, fratture e bolle. Ogni cristallo e' un segmento
//! col suo momento di nascita. Il finale e' in comune con Wireframe (lente.rs).
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "cristalli" in ch.set). L'audio viene dalle bande del
//! motore (niente snare) e parte a zero. Non ci sono i "comandi a colpi".
//!
//! I cristalli (al massimo 80 mila) si seminano in un thread per canale: il motore non aspetta mai.

use crate::catena::F16;
use crate::coda::colore;
use crate::lente::{self, Lente, Val};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use crate::wireframe::{nor, Caso32, V3};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 75] = [
    // Cristalli
    n("fan", 1.0, 0.0, 6.0), f("dens", 1.0, 0.1, 2.5), f("alt", 1.0, 0.2, 2.5), f("spe", 1.0, 0.3, 3.0), f("ram", 1.0, 0.0, 2.5), f("ang", 55.0, 15.0, 100.0), f("reg", 0.35, 0.0, 1.0), f("dis", 1.0, 0.0, 2.0),
    f("nod", 1.0, 0.0, 2.5), f("cro", 1.0, 0.0, 2.5), n("lati", 0.0, 0.0, 3.0),
    // Crescita
    n("cic", 0.0, 0.0, 3.0), n("regia", 0.0, 0.0, 1.0), f("dur", 14.0, 1.0, 120.0), f("ten", 3.0, 0.0, 60.0), f("gini", 0.3, 0.0, 0.9), f("dis3", 0.4, 0.0, 4.0),
    // Filo
    f("fspe", 1.0, 0.2, 2.5), f("fstr", 0.8, 0.0, 1.0), f("flu", 0.75, 0.0, 1.5),
    // Ghiaccio
    n("ori", 0.0, 0.0, 3.0), f("las", 1.0, 0.0, 1.5), f("fra", 0.6, 0.0, 1.5), f("fin", 1.0, 0.3, 3.0),
    // Inquadratura
    f("zoom", 1.0, 0.8, 5.0), f("cx", 0.0, -2.0, 2.0), f("cy", 0.0, -1.5, 1.5), f("scor", 0.15, -2.0, 2.0), f("orb", 0.5, 0.0, 2.0), n("spec", 0.0, 0.0, 6.0), f("asse", 0.0, -1.0, 1.0), f("ruo", 0.0, -180.0, 180.0),
    // Luce e materia
    f("lumi", 1.25, 0.2, 2.5), f("lang", 120.0, 0.0, 360.0), f("lgir", 8.0, 0.0, 60.0), f("rif", 1.0, 0.0, 2.5), f("sci", 0.45, 0.0, 2.0), f("vsci", 1.0, 0.0, 4.0), f("facc", 1.6, 0.2, 8.0), f("tras", 0.6, 0.0, 1.5),
    f("irr", 0.8, 0.0, 1.4), f("omb", 0.7, 0.0, 1.0), f("vari", 0.7, 0.0, 1.0),
    // Blur e mosh
    f("dof", 0.6, 0.0, 2.0), f("foc", 0.1, -1.5, 1.5), f("mcon", 0.0, 0.0, 1.0), f("mdur", 1.6, 0.2, 8.0), f("mblo", 20.0, 4.0, 80.0), f("mvel", 1.2, 0.0, 4.0),
    // Immagine
    f("con", 1.25, 0.6, 2.5), f("bit", 0.0, 0.0, 1.0), f("sog", 0.42, 0.1, 1.0), f("lim", 0.92, 0.4, 1.0), f("abe", 2.5, 0.0, 12.0), f("bag", 0.18, 0.0, 1.5), f("gra", 0.12, 0.0, 1.0), f("vig", 0.2, 0.0, 1.0),
    // Colore, palette, velocita' generale
    n("inv", 0.0, 0.0, 1.0), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 90.0), f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("vrate", 1.0, 0.05, 4.0),
    // spunte: sfocatura, mosh, filo
    n("sblur", 1.0, 0.0, 1.0), n("smosh", 1.0, 0.0, 1.0), n("sfilo", 1.0, 0.0, 1.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 19.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 0.0, 0.0, 19.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 6.0, 0.0, 19.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 3.0, 0.0, 19.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 20] = ["", "alt", "spe", "cre", "lumi", "rif", "sci", "zoom", "scossa", "scor", "dof", "foc", "mcon", "abe", "bag", "sog", "tinta", "mix", "inv", "fra"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// ombra, corpo, chiaro, riflessi, filo
    const COL_A: &'static [&'static str] = &["#04050a", "#7a5630", "#dcb478", "#fff0cf", "#1c78a8"];
    const COL_B: &'static [&'static str] = &["#04040a", "#5a34a0", "#b48cf0", "#f0dcff", "#a0b41e"];
    const CMD: &'static [&'static str] = &["nuovo"];
}
pub type Cristalli = Pag<D>;
const FORME: usize = 7;
const STELLA: usize = 5;
const GHIACCIO: usize = 6;
/// parametri che cambiano la semina
const STRUT: [&str; 10] = ["dens", "ram", "ang", "reg", "dis", "nod", "cro", "lati", "fspe", "ori"];

// ---------- semina (nel suo thread) ----------

/// posto e centro del gruppo; direzione e lunghezza; raggio, nascita, durata, seme; tipo, tono, -, gruppo
type Cri = [f32; 16];
const MAXN: usize = 80_000;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Pianta { fan: usize, seme: u32, asp: f64, v: [f64; 10] }
/// i cristalli e quello che serve per disegnarli: larghezza del mondo che scorre, altezza della vista, raggio del filo,
/// nuclei del ghiaccio (posto, nascita, angolo) e velocita' del loro fronte
struct Semina { v: Vec<Cri>, fan: usize, mondo: f64, vista: f64, filo: f64, nuclei: Vec<[f32; 4]>, vel: f64 }

fn pt(p: V3, d: V3, t: f64) -> V3 { [p[0] + d[0] * t, p[1] + d[1] * t, p[2] + d[2] * t] }
/// piega la direzione di `a` verso il fianco `f` (0 = nel piano dell'immagine)
fn devia(d: V3, a: f64, f: f64) -> V3 {
    let s = if d[2].abs() > 0.98 { [1.0, 0.0, 0.0] } else { nor([d[1], -d[0], 0.0]) };
    let t = [d[1] * s[2] - d[2] * s[1], d[2] * s[0] - d[0] * s[2], d[0] * s[1] - d[1] * s[0]];
    let ((sf, cf), (sa, ca)) = (f.sin_cos(), a.sin_cos());
    nor(std::array::from_fn(|i| d[i] * ca + (s[i] * cf + t[i] * sf) * sa))
}
/// come si ramifica: passo, lunghezza e raggio dei figli, come cambiano di livello in livello, da dove partono, quanti
#[derive(Clone, Copy)]
struct Ra { pas: f64, k: f64, kr: f64, kk: f64, kp: f64, da: f64, pie: f64, reg: f64, nod: f64, uno: bool }

struct Gen { v: Vec<Cri>, r: Caso32, gruppo: u32, p: Pianta, w: f64, rf: f64 }
impl Gen {
    fn g(&self, k: &str) -> f64 { self.p.v[STRUT.iter().position(|x| *x == k).unwrap()] }
    fn rr(&mut self, a: f64, b: f64) -> f64 { a + self.r.n() * (b - a) }
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, p: V3, d: V3, l: f64, ra: f64, b: f64, du: f64, ty: f64, rx: f64, h: f64) {
        if self.v.len() >= MAXN || l <= 0.0 || b >= 0.985 { return; }
        let du = du.min(0.995 - b).max(0.01);
        let s = self.r.n();
        self.v.push([p[0], p[1], p[2], rx, d[0], d[1], d[2], l, ra, b, du, s, ty, h, 0.0, self.gruppo as f64].map(|x| x as f32));
    }
    #[allow(clippy::too_many_arguments)]
    fn noduli(&mut self, p: V3, d: V3, l: f64, ra: f64, b: f64, du: f64, rx: f64, h: f64, k: f64) {
        let n = (l / ra * 0.55 * self.g("nod") * k).min(240.0).ceil() as usize;
        for _ in 0..n {
            let (t, f) = (self.r.n(), self.rr(0.0, 6.283));
            let e = devia(d, self.rr(0.7, 1.5), f);
            let g = ra * (1.0 - t * 0.55);
            let o = pt(pt(p, d, l * t), e, g * 0.55);
            let a = self.r.n() < 0.6;
            let (l2, r2, h2) = if a { (g * self.rr(0.6, 1.9), g * self.rr(0.3, 0.6), h + self.rr(-0.2, 0.2)) } else { (g * self.rr(0.5, 1.0), g * self.rr(0.35, 0.7), h + self.rr(-0.2, 0.2)) };
            self.add(o, e, l2, r2, b + du * t + 0.01, if a { 0.12 } else { 0.1 }, if a { 1.0 } else { 2.0 }, rx, h2);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn ramo(&mut self, p: V3, d: V3, l: f64, ra: f64, b: f64, du: f64, liv: i32, c: Ra, rx: f64) {
        let h = self.r.n();
        self.add(p, d, l, ra, b, du, 0.0, rx, h);
        self.noduli(p, d, l, ra, b, du, rx, h, c.nod);
        if liv <= 0 || self.g("ram") < 0.02 || self.v.len() >= MAXN { return; }
        let (reg, n) = (c.reg, (l / (c.pas / self.g("ram"))).min(60.0) as usize);
        let ang = self.g("ang").to_radians();
        let mut lato = if self.r.n() < 0.5 { 0.0 } else { std::f64::consts::PI };
        let solo = c.uno && self.r.n() < 0.5;
        for i in 0..n {
            if !solo { lato += std::f64::consts::PI; }
            if self.r.n() > c.pie + reg * (1.0 - c.pie) { continue; }
            let t = (i as f64 + 0.5 + (1.0 - reg) * self.rr(-0.5, 0.5)) / n as f64;
            let t = c.da + t * (0.97 - c.da);
            let f = lato + (1.0 - reg) * self.rr(-1.3, 1.3);
            let a = ang * (1.0 + (1.0 - reg) * self.rr(-0.35, 0.35));
            let l2 = l * c.k * (1.0 - t * 0.82) * if reg > 0.7 { self.rr(0.9, 1.05) } else { self.rr(0.35, 1.25) };
            if l2 < ra * 1.5 { continue; }
            self.ramo(pt(p, d, l * t), devia(d, a, f), l2, ra * c.kr * (1.0 - t * 0.4), b + du * t, (du * c.k * (1.0 - t * 0.5)).max(0.06), liv - 1, Ra { pas: c.pas * c.kp, k: c.k * c.kk, nod: c.nod * 0.7, ..c }, rx);
        }
    }
    fn radice(&mut self, s: f64, sp: f64) -> V3 {
        let f = self.p.fan;
        let a = self.rr(-1.0, 1.0) * sp;
        let x = self.rr(-self.w / 2.0, self.w / 2.0);
        let z = if f > 1 { self.rr(-1.0, 1.0) * if f == 4 { 1.5 } else { 0.8 } } else { self.rr(-0.05, 0.05) };
        [x, s * self.rf * a.cos(), self.rf * a.sin() + z]
    }
    fn crosta(&mut self, s: f64, n: f64, al: f64, g0: f64, g1: f64) {
        for _ in 0..(n * 1.7 * self.g("cro")).ceil() as usize {
            self.gruppo += 1;
            let mut p = self.radice(s, 0.75);
            let u = self.r.n();
            let y = if u < 0.55 { self.r.n() * 0.03 } else { -(1.0 - (u - 0.55) * 2.1).ln() * al * 0.3 };
            p[1] += s * y;
            p[2] *= 1.0 + y;
            let d = nor([self.rr(-1.0, 1.0), s * self.rr(0.3, 1.5), self.rr(-0.4, 0.9)]);
            let (l, ra) = (self.rr(g0, g1) * (2.5 + y * 30.0), self.rr(g0, g1) * 1.35 * (1.0 - (y * 1.5).min(0.5)));
            let (b, ty, h) = (0.02 + y * 1.4 * self.rr(0.5, 1.4), if self.r.n() < 0.45 { 1.0 } else { 2.0 }, self.r.n());
            self.add(p, d, l, ra, b, 0.1, ty, p[0], h);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn lame(&mut self, s: f64, n: f64, l0: f64, l1: f64, ra: f64, ap: f64, b1: f64) {
        for _ in 0..(n * self.g("dens")).ceil() as usize {
            self.gruppo += 1;
            let p = self.radice(s, 0.65);
            let a = self.rr(-1.0, 1.0) * ap * self.g("dis");
            let d = nor([a.sin(), s * a.cos(), self.rr(-0.45, 0.6)]);
            let l = l0 + (l1 - l0) * self.r.n().powf(1.7);
            let w = ra * self.rr(0.55, 1.3) * (0.6 + l * 1.1);
            let (b, h, du) = (self.rr(0.04, b1), self.r.n(), self.rr(0.25, 0.55));
            self.add(p, d, l, w, b, du, 1.0, p[0], h);
            for _ in 0..(self.rr(1.0, 5.0) * self.g("nod")).ceil() as usize {
                let (t, pi, gi) = (self.rr(0.15, 0.95), self.rr(0.25, 1.0), self.rr(0.0, 6.283));
                let (l2, w2, ty, h2) = (l * self.rr(0.12, 0.4), w * self.rr(0.25, 0.6), if self.r.n() < 0.7 { 1.0 } else { 2.0 }, h + self.rr(-0.3, 0.3));
                self.add(pt(p, d, l * t), devia(d, pi, gi), l2, w2, b + 0.3 * t, 0.2, ty, p[0], h2);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn bosco(&mut self, s: f64, n: f64, l0: f64, l1: f64, ra: f64, ap: f64, liv: i32, c: Ra) {
        for _ in 0..(n * self.g("dens")).ceil() as usize {
            self.gruppo += 1;
            let p = self.radice(s, 0.8);
            let a = self.rr(-1.0, 1.0) * ap * self.g("dis");
            let d = nor([a.sin(), s * a.cos(), self.rr(-0.35, 0.35) * self.g("dis")]);
            let l = l0 + (l1 - l0) * self.r.n().powf(1.4);
            let (w, b, du) = (ra * self.rr(0.6, 1.35) * (0.55 + 0.45 * l / l1), self.rr(0.02, 0.22), self.rr(0.5, 0.72));
            self.ramo(p, d, l, w, b, du, liv, c, p[0]);
        }
    }
    fn stella(&mut self) {
        let (reg, dis) = (self.g("reg"), self.g("dis"));
        for k in 0..((5.0 * self.g("dens")).round() as usize).max(1) {
            let z = if k > 0 { self.rr(-1.5, 0.7) } else { 0.0 };
            let c = if k > 0 { [self.rr(-1.0, 1.0) * self.p.asp * 1.1, self.rr(-1.0, 1.0) * 0.9, z] } else { [0.0; 3] };
            let g = if k > 0 { self.rr(0.3, 0.75) } else { 1.05 };
            let (a0, tl) = (self.rr(0.0, 1.05), if k > 0 { 0.35 * dis } else { 0.12 });
            for i in 0..6 {
                self.gruppo += 1;
                let a = a0 + i as f64 * std::f64::consts::FRAC_PI_3 + self.rr(-0.06, 0.06) * dis;
                let d = nor([a.cos(), a.sin(), self.rr(-tl, tl)]);
                let (l, b) = (g * (1.0 + (1.0 - reg) * self.rr(-0.3, 0.2)), if k > 0 { self.rr(0.02, 0.3) } else { 0.02 });
                self.ramo(c, d, l, 0.017 * g, b, 0.65, 2, Ra { pas: 0.055 * g, k: 0.48, kr: 0.6, kk: 0.6, kp: 0.75, da: 0.12, pie: 0.95, reg: 0.5 + 0.5 * reg, nod: 0.6, uno: false }, 0.0);
            }
            for _ in 0..(130.0 * self.g("cro")).ceil() as usize {
                self.gruppo += 1;
                let a = self.rr(0.0, 6.283);
                let q = self.r.n().sqrt() * 0.13 * g;
                let p = [c[0] + a.cos() * q, c[1] + a.sin() * q, z + self.rr(-0.05, 0.08)];
                let d = nor([a.cos(), a.sin(), self.rr(-0.6, 1.0)]);
                let (l, ra, ty, h) = (self.rr(0.02, 0.08) * g, self.rr(0.006, 0.02) * g, if self.r.n() < 0.6 { 1.0 } else { 2.0 }, self.r.n());
                self.add(p, d, l, ra, q, 0.15, ty, 0.0, h);
            }
        }
    }
    /// nuclei ben distribuiti sul mondo che scorre; la velocita' del fronte chiude lo schermo prima della fine
    fn ghiaccio(&mut self) -> (Vec<[f32; 4]>, f64) {
        let (w, asp, reg) = (self.w, self.p.asp, self.g("reg"));
        let n = (11.0 * self.g("dens") * w / 6.0).round().clamp(3.0, 32.0) as usize;
        let dw = move |a: f64, b: f64| { let x = (a - b).abs(); x.min(w - x) };
        let mut nu: Vec<[f64; 4]> = Vec::new();
        for _ in 0..n {
            let (mut best, mut bd) = ([0.0; 2], -1.0);
            for _ in 0..14 {
                let c = [self.rr(-w / 2.0, w / 2.0), self.rr(-1.25, 1.25)];
                let m = nu.iter().fold(9f64, |m, u| m.min(dw(c[0], u[0]).hypot(c[1] - u[1])));
                if m > bd { bd = m; best = c; }
            }
            nu.push([best[0], best[1], 0.0, self.rr(0.0, 1.047)]);
        }
        let o = self.g("ori") as usize;
        for u in &mut nu {
            u[2] = match o {
                1 => 0.55 * (1.0 - (u[1].abs() / 1.2).max((u[0].abs() / asp).min(1.1)).min(1.0)) + self.rr(0.0, 0.05),
                2 => 0.5 * (u[0] / asp).hypot(u[1]).min(1.4) + self.rr(0.0, 0.04),
                3 => 0.5 * (u[1] + 1.25) / 2.5 + self.rr(0.0, 0.05),
                _ => self.rr(0.0, 0.32),
            };
        }
        let b0 = nu.iter().fold(9f64, |m, u| m.min(u[2]));
        for u in &mut nu { u[2] -= b0; }
        let arr = |x: f64, y: f64, v: f64| nu.iter().fold(9f64, |m, u| m.min(u[2] + dw(x, u[0]).hypot(y - u[1]) / v));
        let mut v = 0.5;
        while v < 12.0 && (0..480).any(|k| arr(-w / 2.0 + w * ((k / 12) as f64 + 0.5) / 40.0, -1.35 + 2.7 * ((k % 12) as f64 + 0.5) / 12.0, v) >= 0.74) { v *= 1.1; }
        for u in &nu {
            let g = (w * 2.7 / n as f64).sqrt() * 0.62;
            for i in 0..6 {
                self.gruppo += 1;
                let a = u[3] + i as f64 * std::f64::consts::FRAC_PI_3 + self.rr(-0.05, 0.05) * self.g("dis");
                let l = g * self.rr(0.6, 1.35);
                let (d, ra) = (nor([a.cos(), a.sin(), self.rr(-0.01, 0.07)]), 0.009 * self.rr(0.7, 1.4));
                self.ramo([u[0], u[1], 0.0], d, l, ra, u[2] + 0.01, l / v * 1.25, 2, Ra { pas: 0.06, k: 0.42, kr: 0.6, kk: 0.6, kp: 0.75, da: 0.08, pie: 0.85, reg: 0.4 + 0.6 * reg, nod: 0.5, uno: false }, u[0]);
            }
        }
        for _ in 0..(1500.0 * w / 6.0 * self.g("cro")).ceil() as usize {
            self.gruppo += 1;
            let (x, y, q) = (self.rr(-w / 2.0, w / 2.0), self.rr(-1.35, 1.35), self.r.n().powi(3));
            if (x * 3.1 + (self.p.seme % 7) as f64).sin() * (y * 4.3 + x).sin() + self.rr(-0.6, 0.6) < 0.15 { continue; }
            let a = self.rr(0.0, 6.283);
            let (d, ty, h) = (nor([a.cos(), a.sin(), self.rr(0.1, 0.9)]), if self.r.n() < 0.7 { 1.0 } else { 2.0 }, self.r.n());
            self.add([x, y, 0.0], d, 0.012 + 0.1 * q, 0.004 + 0.016 * q, arr(x, y, v) * 1.1 + 0.03, 0.12, ty, x, h);
        }
        (nu.iter().map(|u| u.map(|x| x as f32)).collect(), v)
    }
}

fn semina(p: &Pianta) -> Semina {
    let f = p.fan;
    let w = if f == STELLA { 1000.0 } else { 2.0 * (p.asp * 1.55 + 0.5) };
    let mut g = Gen { v: Vec::new(), r: Caso32(p.seme), gruppo: 0, p: *p, w, rf: 0.0 };
    g.rf = match f { 0 => 0.15 * g.g("fspe"), 1 => 0.25 * g.g("fspe"), _ => 0.001 };
    let (q, reg, scelta) = (w / 6.0, g.g("reg"), g.g("lati") as usize);
    let lati: &[f64] = match scelta { 0 if f > 1 => &[1.0], 1 => &[1.0], 2 => &[-1.0], _ => &[1.0, -1.0] };
    let c = |pas, k, kr, kk, kp, da, pie, nod| Ra { pas, k, kr, kk, kp, da, pie, reg, nod, uno: false };
    let (mut nuclei, mut vel) = (Vec::new(), 1.0);
    match f {
        STELLA => g.stella(),
        GHIACCIO => (nuclei, vel) = g.ghiaccio(),
        _ => for &s in lati {
            match f {
                0 => {
                    g.crosta(s, 2600.0 * q, 0.12, 0.005, 0.016);
                    g.lame(s, 150.0 * q, 0.1, 0.42, 0.05, 0.6, 0.35);
                    g.lame(s, 42.0 * q, 0.3, 0.62, 0.085, 0.45, 0.3);
                    if g.g("ram") > 0.02 { g.bosco(s, 14.0 * q, 0.25, 0.6, 0.013, 0.5, 1, c(0.09, 0.4, 0.7, 0.6, 0.6, 0.2, 0.7, 1.2)); }
                }
                1 => {
                    g.crosta(s, 2300.0 * q, if s > 0.0 { 0.2 } else { 0.1 }, 0.005, 0.018);
                    if s > 0.0 {
                        g.lame(s, 170.0 * q, 0.1, 0.42, 0.028, 0.55, 0.3);
                        g.bosco(s, 96.0 * q, 0.4, 1.5, 0.017, 0.5, 2, c(0.085, 0.36, 0.55, 0.75, 0.62, 0.12, 0.72, 0.7));
                    } else { g.lame(s, 220.0 * q, 0.06, 0.3, 0.03, 0.5, 0.3); }
                }
                2 => {
                    g.crosta(s, 1800.0 * q, 0.5, 0.01, 0.028);
                    g.lame(s, 130.0 * q, 0.35, 0.9, 0.045, 0.45, 0.3);
                    g.lame(s, 30.0 * q, 0.5, 1.0, 0.075, 0.3, 0.25);
                    g.bosco(s, 85.0 * q, 0.6, 1.75, 0.024, 0.6, 1, c(0.12, 0.3, 0.6, 0.7, 0.7, 0.15, 0.7, 1.0));
                }
                3 => {
                    g.crosta(s, 1500.0 * q, 0.2, 0.005, 0.014);
                    g.bosco(s, 30.0 * q, 0.8, 1.85, 0.014, 0.42, 2, Ra { reg: 0.45 + 0.55 * reg, uno: true, ..c(0.062, 0.42, 0.6, 0.62, 0.72, 0.1, 0.95, 0.35) });
                    g.bosco(s, 26.0 * q, 0.4, 1.0, 0.011, 0.8, 1, c(0.07, 0.3, 0.6, 0.7, 0.7, 0.1, 0.8, 0.5));
                }
                _ => {
                    g.bosco(s, 17.0 * q, 2.0, 3.4, 0.05, 0.62, 2, c(0.27, 0.3, 0.42, 0.75, 0.4, 0.15, 0.75, 5.0));
                    g.bosco(s, 20.0 * q, 1.2, 2.4, 0.03, 0.95, 1, c(0.16, 0.3, 0.5, 0.7, 0.7, 0.1, 0.8, 3.0));
                }
            }
        },
    }
    let y = [0.02, 0.52, 0.86, 0.9, 1.35, 0.0, 0.0][f];
    let vista = if scelta == 2 && f > 0 && f < STELLA { -y } else if scelta == 3 && f > 1 && f < STELLA { 0.0 } else { y };
    Semina { v: g.v, fan: f, mondo: w, vista, filo: g.rf, nuclei, vel }
}

// ---------- disegno ----------

/// numeri dello shader: gruppi da quattro, colori, nuclei
const GRUPPI: usize = 11;
const NU: usize = (GRUPPI + 5 + 32) * 4;
const COMUNE: &str = r#"
struct U { cam: vec4<f32>, rot: vec4<f32>, mo: vec4<f32>, sc: vec4<f32>, L: vec4<f32>, M: vec4<f32>, F: vec4<f32>, W: vec4<f32>, I: vec4<f32>, e: vec4<f32>, G: vec4<f32>, C: array<vec4<f32>, 5>, nu: array<vec4<f32>, 32> };
// cam: x, y, zoom, aspetto | rot: giro, inclinazione, rollio, distanza | mo: larghezza del mondo, scorrimento, raggio del filo, radiale (1) o lastra (2)
// sc: altezza, spessore, altezza dall'audio, crescita | L: angolo della luce, ombra, riflessi, scintillio | M: faccette, trasparenza, irregolarita', tempo
// F: fuoco, -, varieta', luce | W: striature, lucentezza | I: rilievo, fratture, finezza, opacita' | e: mezzo pixel, scorrimento, velocita' del fronte, quanti nuclei
// G: regolarita' della brina
@group(0) @binding(0) var<uniform> u: U;
struct FO { @location(0) c: vec4<f32>, @builtin(frag_depth) z: f32 };
fn h11(n: f32) -> f32 { return fract(sin(n * 127.1 + 3.7) * 43758.5453); }
fn h21(q: vec2<f32>) -> f32 { var p = fract(q * vec2<f32>(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h21(i), h21(i + vec2<f32>(1.0, 0.0)), f.x), mix(h21(i + vec2<f32>(0.0, 1.0)), h21(i + vec2<f32>(1.0, 1.0)), f.x), f.y);
}
fn md(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn fuori(c: vec3<f32>, z: f32) -> FO { return FO(vec4<f32>(max(c, vec3<f32>(0.0)), clamp(0.5 + (z - u.F.x) * 0.2, 0.02, 0.98)), clamp(0.5 - z / 16.0, 0.01, 0.99)); }
fn quad(i: u32) -> vec2<f32> { return vec2<f32>(f32(i & 1u) * 2.0 - 1.0, f32(i >> 1u)); }
fn scala(l: f32) -> vec3<f32> { return select(mix(u.C[1].rgb, u.C[2].rgb, min(1.0, (l - 0.45) / 0.5)), mix(u.C[0].rgb, u.C[1].rgb, l / 0.45), l < 0.45); }
"#;
/// un cristallo: ago nodoso, lama a scalpello o granello, con le sue faccette
const SH_C: &str = r#"
struct VO { @builtin(position) pos: vec4<f32>, @location(0) p: vec2<f32>, @location(1) @interpolate(flat) d: vec4<f32>, @location(2) @interpolate(flat) a: vec3<f32>, @location(3) @interpolate(flat) h: vec2<f32>, @location(4) z: vec2<f32> };
fn hc(n: f32) -> f32 { return fract(sin(n * 91.7 + 1.3) * 4758.5453); }
fn tr(q: vec3<f32>, k: f32) -> vec3<f32> {
    var p = q;
    if (u.mo.w > 1.5) { p.z *= k; return p; }
    if (u.mo.w > 0.5) { return p * k; }
    let y = abs(p.y);
    p.y = sign(p.y) * (min(y, u.mo.z) + max(0.0, y - u.mo.z) * k);
    return p;
}
fn camera(q: vec3<f32>) -> vec3<f32> {
    let cy = cos(u.rot.x); let sy = sin(u.rot.x); let cp = cos(u.rot.y); let sp = sin(u.rot.y);
    var p = vec3<f32>(q.xy - u.cam.xy, q.z);
    p = vec3<f32>(p.x * cy + p.z * sy, p.y, -p.x * sy + p.z * cy);
    p = vec3<f32>(p.x, p.y * cp - p.z * sp, p.y * sp + p.z * cp);
    let c = cos(u.rot.z); let s = sin(u.rot.z);
    return vec3<f32>(mat2x2<f32>(c, s, -s, c) * p.xy, p.z);
}
@vertex fn vs_c(@builtin(vertex_index) vi: u32, @location(0) a0: vec4<f32>, @location(1) a1: vec4<f32>, @location(2) a2: vec4<f32>, @location(3) a3: vec4<f32>) -> VO {
    var o: VO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let q = quad(vi);
    var t = clamp((u.sc.w - a2.y) / max(a2.z, 1e-4), 0.0, 1.0);
    t = 1.0 - pow(1.0 - t, 1.5);
    if (t <= 0.001) { return o; }
    let k = u.sc.x * (1.0 + u.sc.z * (0.35 + 1.1 * hc(a0.w * 7.3 + a3.w * 0.37)));
    let W = u.mo.x;
    var sh = 0.0;
    if (!(u.mo.w > 0.5 && u.mo.w < 1.5)) { sh = md(a0.w + u.mo.y + W * 0.5, W) - W * 0.5 - a0.w; }
    var A = tr(a0.xyz, k);
    var B = tr(a0.xyz + a1.xyz * a1.w * t, k);
    o.z.y = select(max(0.0, select(abs(A.y) - u.mo.z, length(A.xy), u.mo.w > 0.5)), 1.0, u.mo.w > 1.5);
    A.x += sh;
    B.x += sh;
    A = camera(A);
    B = camera(B);
    let D = u.rot.w;
    if (max(A.z, B.z) > D * 0.82) { return o; }
    let sa = D / (D - A.z) * u.cam.z;
    let sb = D / (D - B.z) * u.cam.z;
    let r = a2.x * u.sc.y * select(0.35 + 0.65 * t, t, a3.x > 1.5);
    let L = length(B - A);
    let pa = A.xy * sa;
    let pb = B.xy * sb;
    var d = pb - pa;
    let l = length(d);
    d = select(vec2<f32>(0.0, 1.0), d / max(l, 1e-9), l > 1e-5);
    let n = vec2<f32>(d.y, -d.x);
    let g = max(1.0, u.e.x * 1.1 / (r * sa));
    let rr = r * g;
    let U = q.x * 1.55;
    let v = q.y;
    let v2 = select(1.0, -1.0, v < 0.5);
    let p = mix(pa, pb, v) + n * U * rr * mix(sa, sb, v) + d * v2 * rr * 0.9 * select(sb, sa, v < 0.5);
    o.p = vec2<f32>(U, L * v + v2 * rr * 0.9);
    o.d = vec4<f32>(max(L, 1e-4), rr, a2.w, a3.x);
    o.a = normalize(B - A + vec3<f32>(0.0, 1e-7, 0.0));
    o.h = vec2<f32>(a3.y, g);
    o.z.x = mix(A.z, B.z, v);
    o.pos = vec4<f32>(p.x / u.cam.w, p.y, 0.5, 1.0);
    return o;
}
// piastrelle triangolari: ogni triangolo ha la sua normale, come le faccette di un cristallo (in w la distanza dal bordo)
fn cel(q: vec2<f32>, s: f32) -> vec4<f32> {
    let p = q + 0.35 * vec2<f32>(vn(q * 0.7 + s), vn(q * 0.7 - s));
    let k = p + dot(p, vec2<f32>(0.366));
    let i = floor(k);
    let f = k - i;
    let t = step(f.x, f.y);
    let e = min(min(f.x, f.y), min(1.0 - max(f.x, f.y), abs(f.x - f.y) * 0.7));
    return vec4<f32>(h21(i + t * 17.3 + s) * 2.0 - 1.0, h21(i * 1.7 + t * 5.1 + s + 9.0) * 2.0 - 1.0, h21(i + t * 3.0 + s * 2.0), e);
}
@fragment fn fs_c(i: VO) -> FO {
    let len = i.d.x; let r = i.d.y; let s = i.d.z; let ty = i.d.w; let U = i.p.x; let y = i.p.y;
    let v = y / len;
    let ar = len / r;
    let irr = u.M.z;
    let su = sign(U);
    var w = 0.0;
    if (ty < 0.5) {
        let n = vn(vec2<f32>(y / r * 0.75 + s * 31.0, s * 7.0));
        let n2 = vn(vec2<f32>(y / r * 2.1 + s * 11.0, su * 3.0 + s));
        w = (1.0 - pow(clamp(v, 0.0, 1.0), 2.2) * 0.88) * (1.0 - irr * 0.55 + irr * (0.75 * n + 0.55 * n2));
        w *= ss(-0.9, 0.0, y / r) * step(y, len + r * 0.3) * (1.0 - ss(len, len + r * 0.3, y));
    } else if (ty < 1.5) {
        let e = (len - y) / r;
        let c = e * select(mix(0.9, 0.25, h11(s + 0.3)), mix(0.25, 0.9, h11(s)), U > 0.0);
        w = min(1.0, c + 0.25) * (0.72 + 0.28 * h11(s + su)) - irr * 0.21 * step(0.45, vn(vec2<f32>(y / r * 1.6 + s * 9.0, su * 2.0 + s * 5.0)));
        w *= ss(-0.9, -0.1, y / r) * step(y, len + r * 0.25);
    } else {
        let p = vec2<f32>(U, (y - len * 0.5) / r * min(1.0, 2.0 / max(ar, 1.0)));
        let an = atan2(p.y, p.x) + s * 6.28;
        let m = 3.14159 / (floor(h11(s) * 3.0) + 4.0);
        let d = cos(md(an, 2.0 * m) - m) * length(p);
        w = select(0.0, 1.5, d < 0.82 * (0.8 + 0.2 * h11(floor(an / (2.0 * m)) + s)));
    }
    if (abs(U) > w || w < 0.03) { discard; }
    let nu = select(U / max(w, 0.01), U / 1.1, ty > 1.5);
    // normale: due o tre facce lunghe piu' le faccette fini
    let ri = (vn(vec2<f32>(y / r * 0.25 + s * 5.0, s)) - 0.5) * 0.9;
    let third = step(0.55, abs(nu - ri));
    let q = vec2<f32>(U * r, y) * (u.M.x / 0.05);
    let c1 = cel(q * vec2<f32>(1.0, 0.55) + s * 40.0, s);
    let c2 = cel(q * 2.7 + s * 13.0, s + 3.0);
    let big = ss(0.004, 0.03, r);
    let N = normalize(vec3<f32>(select(1.0, -1.0, nu < ri) * (0.35 + 0.45 * third) + c1.x * 0.55 + c2.x * 0.3 * big, c1.y * 0.6 + c2.y * 0.35 * big, 0.75));
    let V = vec3<f32>(0.0, 0.0, 1.0);
    let F = normalize(V - i.a * i.a.z + vec3<f32>(0.0, 0.0, 1e-3));
    let n = normalize(normalize(cross(i.a, F)) * N.x + i.a * N.y + F * N.z);
    let l1 = normalize(vec3<f32>(cos(u.L.x), sin(u.L.x), 0.75));
    let l2 = normalize(vec3<f32>(-cos(u.L.x + 0.6), 0.35, -0.1));
    let d1 = max(0.0, dot(n, l1));
    let d2 = max(0.0, dot(n, l2));
    let sp = pow(max(0.0, dot(n, normalize(l1 + V))), 26.0);
    let s2 = pow(max(0.0, dot(n, normalize(l2 + V))), 12.0);
    let fib = vn(vec2<f32>(U * r * 260.0 + s * 50.0, y * 14.0 + s * 9.0));
    let bol = vn(vec2<f32>(U * r, y) * 90.0 + s * 20.0);
    let tra = u.M.y * (0.25 + 0.6 * fib * bol + 0.35 * pow(min(abs(nu), 1.0), 3.0));
    var lum = 0.05 + 1.02 * d1 + 0.3 * d2 + tra * 0.62;
    lum *= 1.0 - 0.62 * ss(0.62, 1.0, abs(nu)) * step(ty, 1.5);
    lum *= 0.45 + 0.8 * c1.z;
    lum *= 1.0 - 0.5 * ss(0.09, 0.0, c1.w) * big * (1.0 - u.M.y * 0.5);
    let lontano = ss(0.6, -1.5, i.z.x);
    lum *= 1.0 - u.L.y * 0.85 * lontano;
    lum *= mix(1.0, 0.45 + 0.55 * ss(0.0, 0.16, i.z.y), u.L.y);
    let gl = pow(0.5 + 0.5 * sin(u.M.w * (0.6 + c2.z * 1.7) + c2.x * 40.0 + s * 90.0), 24.0);
    let hi = ((sp * 1.1 + s2 * 0.35) * u.L.z + gl * u.L.w * 1.5 * step(0.45, c2.z)) * (1.0 - u.L.y * 0.8 * lontano);
    lum = max(0.0, lum * (1.0 + u.F.z * (i.h.x - 0.5) * 1.2)) * u.F.w;
    let c = scala(lum) + u.C[2].rgb * max(0.0, lum - 0.95) * 0.5 + u.C[3].rgb * hi * u.F.w * 0.9;
    return fuori(c / pow(i.h.y, 0.8), i.z.x + (1.0 - min(1.0, nu * nu)) * r);
}
"#;
/// lastra di ghiaccio: ogni nucleo avanza finche' incontra gli altri; dentro felci di brina, piani di frattura e bolle
const SH_L: &str = r#"
struct VO { @builtin(position) pos: vec4<f32>, @location(0) p: vec2<f32>, @location(1) z: f32 };
@vertex fn vs_l(@builtin(vertex_index) vi: u32) -> VO {
    let q = quad(vi);
    let D = u.rot.w;
    let x = q.x * 9.0;
    let y = (q.y * 2.0 - 1.0) * 5.0;
    let z = -0.03;
    let cy = cos(u.rot.x); let sy = sin(u.rot.x); let cp = cos(u.rot.y); let sp = sin(u.rot.y);
    let a = vec3<f32>(x * cy + z * sy, y, -x * sy + z * cy);
    let b = vec3<f32>(a.x, a.y * cp - a.z * sp, a.y * sp + a.z * cp);
    var o: VO;
    o.p = vec2<f32>(x + u.cam.x - u.e.y, y + u.cam.y);
    o.z = b.z;
    o.pos = vec4<f32>(b.x * D * u.cam.z / u.cam.w, b.y * D * u.cam.z, 0.0, D - b.z);
    return o;
}
fn fern(q0: vec2<f32>, s: f32, f: f32) -> f32 {
    let ir = 1.15 - u.G.x;
    var q = q0 + ir * (0.13 * (vec2<f32>(vn(q0 * 2.6 + s * 40.0), vn(q0 * 2.6 - s * 30.0)) - 0.5) * min(1.0, length(q0) * 3.0) + 0.035 * (vec2<f32>(vn(q0 * 11.0 + s * 20.0), vn(q0 * 11.0 - s * 50.0)) - 0.5));
    let a = round(atan2(q.y, q.x) / 1.0472) * 1.0472;
    let c = cos(a); let z = sin(a);
    q = vec2<f32>(q.x * c + q.y * z, -q.x * z + q.y * c);
    let v = abs(q.y);
    let x = (q.x - v * 0.577) * f + (0.7 + 2.2 * ir) * vn(vec2<f32>(q.x * f * 0.23, v * f * 0.1 + s * 9.0));
    let k = floor(x);
    let e = 1.0 - abs(fract(x) - 0.5) * 2.0;
    let t = v * f * 1.155;
    let g = t * (1.7 + 1.8 * h11(k * 3.1 + s)) + (e - 0.5) * 0.9 + h11(k + s) * 3.0 + ir * 2.0 * vn(vec2<f32>(t * 1.3, k * 7.0));
    let b = 1.0 - abs(fract(g) - 0.5) * 2.0;
    let ta = ss(0.1, 0.75, vn(vec2<f32>(k * 1.7, s * 30.0 + t * 0.45))) * mix(1.0, 0.3 + 0.7 * h11(floor(g) + k * 5.0), ir * 0.8);
    return e * e * ta * 0.75 + b * b * (1.0 - e) * 0.5 * ta + exp(-v * f * 1.6) * 0.9;
}
/// le due distanze piu' corte e la cella piu' vicina
fn vor(p: vec2<f32>) -> vec4<f32> {
    let i = floor(p);
    let f = p - i;
    var o = vec4<f32>(9.0, 9.0, 0.0, 0.0);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let g = vec2<f32>(f32(x), f32(y));
        let d = length(g + vec2<f32>(h21(i + g), h21(i + g + 37.0)) - f);
        if (d < o.x) { o = vec4<f32>(d, o.x, i + g); } else if (d < o.y) { o.y = d; }
    } }
    return o;
}
@fragment fn fs_l(i: VO) -> FO {
    let p = i.p;
    let W = u.mo.x;
    let n1 = vn(p * 2.3) * 6.28; let n2 = vn(p * 8.0) * 6.28; let n3 = vn(p * 31.0) * 6.28;
    var t1 = 9.0; var t2 = 9.0; var id = 0.0; var an = 0.0; var q = p;
    for (var k = 0; k < i32(u.e.w); k++) {
        let a = u.nu[k];
        var d = p - a.xy;
        d.x = md(d.x + W * 0.5, W) - W * 0.5;
        let h = f32(k) * 2.4;
        let t = a.z + length(d) / u.e.z * (1.0 + 0.2 * sin(n1 + h) + 0.07 * sin(n2 + h * 3.0) + 0.025 * sin(n3 + h * 5.0));
        if (t < t1) { t2 = t1; t1 = t; id = f32(k); an = a.w; q = d; } else if (t < t2) { t2 = t; }
    }
    let re = u.sc.w - t1;
    if (re < 0.0) { discard; }
    let s = h11(id + 0.5);
    let f = u.I.z * (9.0 + 6.0 * s);
    let ca = cos(an); let sa = sin(an);
    let w = vec2<f32>(q.x * ca + q.y * sa, -q.x * sa + q.y * ca);
    let e = 0.0025;
    var h0 = fern(w, s, f);
    var gr = clamp(vec2<f32>(fern(w + vec2<f32>(e, 0.0), s, f) - h0, fern(w + vec2<f32>(0.0, e), s, f) - h0) / e / f, vec2<f32>(-2.5), vec2<f32>(2.5));
    gr = vec2<f32>(gr.x * ca - gr.y * sa, gr.x * sa + gr.y * ca);
    let br0 = mix(0.1, 1.0, ss(0.3, 0.6, vn(p * 1.5 + s * 20.0) * 0.7 + vn(p * 4.7 + 5.0) * 0.3));
    gr *= br0;
    h0 *= br0;
    // piani interni: grandi schegge con pendenze diverse
    let wp = p + 0.16 * vec2<f32>(vn(p * 2.1 + 3.0), vn(p * 2.1 + 17.0));
    let v1 = vor(wp * 1.5 + s);
    let v2 = vor(wp * vec2<f32>(5.2, 3.9) + s * 7.0);
    let k1 = h21(v1.zw + 0.3);
    let k2 = h21(v2.zw + 0.7);
    let n = normalize(vec3<f32>(-gr * 0.62 * u.I.x + (vec2<f32>(k1, h21(v1.zw + 5.0)) - 0.5) * 0.75 + (vec2<f32>(k2, h21(v2.zw + 9.0)) - 0.5) * 0.55, 1.0));
    let l1 = normalize(vec3<f32>(cos(u.L.x), sin(u.L.x), 0.6));
    let l2 = normalize(vec3<f32>(-cos(u.L.x + 0.6), 0.35, 0.3));
    let d1 = max(0.0, dot(n, l1) - 0.22) / 0.78;
    let d2 = max(0.0, dot(n, l2) - 0.2);
    let sp = pow(max(0.0, dot(n, normalize(l1 + vec3<f32>(0.0, 0.0, 1.0)))), 30.0);
    let mil = vn(p * 1.7 + 9.0) * 0.6 + vn(p * 5.0) * 0.4;
    var lum = 0.05 + 0.62 * d1 * d1 + 0.2 * d2 + u.M.y * (0.05 + 0.3 * h0 * mil + 0.22 * ss(0.45, 0.9, mil) * vn(p * vec2<f32>(60.0, 46.0)));
    lum *= 0.5 + 0.75 * mix(k1, k2, 0.45);
    lum *= 1.0 + u.F.z * (s - 0.5) * 0.9;
    // fratture: filo chiaro e velo da un lato solo
    let pr = u.I.y;
    let e1 = v1.y - v1.x;
    let e2 = v2.y - v2.x;
    let m1 = ss(1.0 - pr * 0.85, 1.05 - pr * 0.7, 0.15 + 0.85 * vn(p * 1.1 + 30.0));
    let m2 = ss(1.05 - pr * 0.6, 1.15 - pr * 0.5, 0.1 + 0.9 * vn(p * 1.9 + 60.0));
    var cr = ss(0.028, 0.004, e1) * m1 + ss(0.05, 0.0, e2) * m2 * 0.55;
    lum += exp(-e1 * 9.0) * m1 * step(0.5, k1) * (0.4 + 0.6 * vn(p * vec2<f32>(40.0, 22.0))) * 0.25;
    // confine tra un nucleo e l'altro
    lum *= 0.55 + 0.45 * ss(0.0, 0.02, t2 - t1);
    cr += ss(0.007, 0.001, t2 - t1) * 0.35;
    // bolle
    let bi = floor(p * 17.0);
    let br = 0.05 + 0.2 * h21(bi + 8.0);
    let bf = p * 17.0 - bi - 0.5 - (vec2<f32>(h21(bi), h21(bi + 1.0)) - 0.5) * 0.5;
    cr += step(0.84, h21(bi + 3.0)) * (ss(0.05, 0.0, abs(length(bf) - br)) * 0.4 + ss(0.05, 0.0, length(bf - vec2<f32>(-0.3, 0.3) * br)) * 0.8);
    let gl = pow(0.5 + 0.5 * sin(u.M.w * (0.5 + k2 * 1.6) + k2 * 40.0 + floor(h0 * 6.0) * 2.0), 20.0) * step(0.62, h21(floor(p * 95.0))) * ss(0.45, 0.9, h0);
    var hi = sp * u.L.z * 0.55 * (0.35 + h0) + cr * 0.5 + gl * u.L.w * 1.3 + exp(-re * 55.0) * 0.45;
    let th = ss(0.0, 0.14, re);
    lum *= mix(0.35, 1.0, th) * mix(1.0, 0.35 + 0.9 * mil, u.L.y);
    lum = max(0.0, lum) * u.F.w * u.I.w;
    hi *= u.F.w * u.I.w;
    // una venatura del secondo colore nei piani profondi
    let c = scala(lum) + u.C[3].rgb * hi * 0.9 + u.C[4].rgb * 0.22 * ss(0.7, 1.0, k1) * (1.0 - d1) * u.M.y * u.F.w * u.I.w * th;
    return fuori(c, i.z);
}
"#;
/// filo di metallo: cilindro con le striature della trafila
const SH_W: &str = r#"
struct VO { @builtin(position) pos: vec4<f32>, @location(0) p: vec2<f32>, @location(1) z: f32 };
@vertex fn vs_w(@builtin(vertex_index) vi: u32) -> VO {
    let q = quad(vi);
    let D = u.rot.w;
    let px = q.x * 30.0;
    let y = (q.y * 2.0 - 1.0) * u.mo.z - u.cam.y;
    let x = px - u.cam.x;
    let z = clamp(-x * sin(u.rot.x) + y * sin(u.rot.y), -30.0, D * 0.8);
    let c = cos(u.rot.z); let s = sin(u.rot.z);
    let a = mat2x2<f32>(c, s, -s, c) * vec2<f32>(x * cos(u.rot.x), y * cos(u.rot.y));
    var o: VO;
    o.p = vec2<f32>(px - u.e.y, q.y * 2.0 - 1.0);
    o.z = z;
    o.pos = vec4<f32>(a.x * D * u.cam.z / u.cam.w, a.y * D * u.cam.z, 0.0, D - z);
    return o;
}
fn camp(a: f32, w: f32) -> f32 { let q = a / w; return exp(-q * q); }
@fragment fn fs_w(i: VO) -> FO {
    let y = i.p.y;
    let x = i.p.x;
    if (abs(y + 0.02 * vn(vec2<f32>(x * 2.0, 3.0))) > 0.985) { discard; }
    let nz = sqrt(max(0.0, 1.0 - y * y));
    var st = 0.0;
    var am = 0.5;
    var f = 9.0;
    for (var k = 0; k < 5; k++) { st += am * vn(vec2<f32>(x * (0.25 + 0.5 * f32(k)) + f32(k) * 7.0, (y + 3.0) * f)); am *= 0.62; f *= 2.15; }
    st /= 1.25;
    let a = asin(clamp(y, -1.0, 1.0));
    let p = 0.25 * sin(u.L.x);
    let band = camp(a - 0.5 - p, 0.2) * 1.3 + camp(a + 0.3 - p, 0.26) * 0.85 + camp(a + 0.95 - p, 0.12) * 0.4;
    let s = mix(1.0, 0.25 + ss(0.34, 0.6, st) * 1.25, u.W.x);
    var lum = (0.1 + 0.2 * nz) * mix(1.0, 0.2 + 1.3 * st, u.W.x) + band * u.W.y * s * 0.8;
    lum *= ss(1.0, 0.86, abs(y)) * (1.0 - 0.75 * step(0.86, vn(vec2<f32>(x * 9.0, y * 26.0))) * u.W.x) * u.F.w;
    let c = mix(u.C[0].rgb, u.C[4].rgb, min(1.0, lum * 1.5)) + mix(u.C[4].rgb, u.C[3].rgb, 0.55) * min(0.75, max(0.0, lum - 0.6) * 0.8);
    return fuori(c, i.z + nz * u.mo.z);
}
"#;
fn sorgente(s: &str) -> String { format!("{}{COMUNE}{s}", pagina::BASE) }

const ZF: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
struct Penne { bgl: wgpu::BindGroupLayout, cri: wgpu::RenderPipeline, lastra: wgpu::RenderPipeline, filo: wgpu::RenderPipeline }
impl Penne {
    fn new(device: &wgpu::Device) -> Self {
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("cristalli"), entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }] });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let pipe = |src: &str, vs, fs, buffers: &[Option<wgpu::VertexBufferLayout>]| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(fs), source: wgpu::ShaderSource::Wgsl(sorgente(src).into()) });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: F16, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: ZF, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let ist = wgpu::VertexBufferLayout { array_stride: 64, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4] };
        Self { cri: pipe(SH_C, "vs_c", "fs_c", &[Some(ist)]), lastra: pipe(SH_L, "vs_l", "fs_l", &[]), filo: pipe(SH_W, "vs_w", "fs_w", &[]), bgl }
    }
}

struct Ch {
    lente: Lente,
    prof: Tx,
    ub: wgpu::Buffer,
    /// i cristalli di adesso (il vettore e' gia' sulla scheda)
    ora: Option<(wgpu::Buffer, u32, Semina)>,
    chiedi: mpsc::Sender<(Pianta, bool)>,
    arriva: mpsc::Receiver<(Semina, bool)>,
    attesa: bool,
    chiesta: Option<Pianta>,
    nuovo: bool,
    /// forma di adesso (la regia la cambia da sola) e quella scelta dall'utente
    fan: usize,
    scelta: f32,
    seme: u32,
    z: [f32; MAXP],
    /// crescita 0..1 e suo verso, secondi di tenuta
    g: f64,
    verso: f64,
    tenuta: f64,
    tl: f64,
    pan: f64,
    luce: f64,
    gt: f64,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f64 { self.z[Cristalli::ix(k)] as f64 }
    fn semina(&mut self) { self.seme = (self.caso.n() * 1e9) as u32; self.nuovo = true; }
}

pub struct Gpu {
    kit: Option<(Kit, Penne)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Penne)>,
    chans: HashMap<usize, Ch>,
    /// prove: aspetta la semina
    #[cfg(test)]
    pub in_fila: bool,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader cristalli".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &lente::passi()), Penne::new(&dev))); });
        Self { kit: None, pronto, chans: HashMap::new(), #[cfg(test)] in_fila: false }
    }

    /// a ogni frame, prima dei canali
    pub fn begin(&mut self) {
        if self.kit.is_none() { self.kit = self.pronto.try_recv().ok(); }
        if let Some(k) = &mut self.kit { k.0.begin(); }
    }
    /// aspetta gli shader (prove)
    #[cfg(test)]
    pub fn aspetta(&mut self) { if self.kit.is_none() { self.kit = self.pronto.recv().ok(); } }

    /// prepara il frame del canale nella sua texture di uscita. `ear`: bassi, medi, alti, kick
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Cristalli, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, penne)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let ((chiedi, lavori), (pronta, arriva)) = (mpsc::channel::<(Pianta, bool)>(), mpsc::channel());
            // finisce da solo quando il canale se ne va
            let _ = std::thread::Builder::new().name("semina cristalli".into()).spawn(move || while let Ok((p, nuovo)) = lavori.recv() { if pronta.send((semina(&p), nuovo)).is_err() { break; } });
            let mut c = Ch {
                lente: Lente::new(device, dis), prof: mk(device, dis.0, dis.1, ZF),
                ub: device.create_buffer(&wgpu::BufferDescriptor { label: Some("cristalli"), size: (NU * 4) as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
                ora: None, chiedi, arriva, attesa: false, chiesta: None, nuovo: true, fan: p.g("fan") as usize, scelta: p.g("fan"), seme: 0, z: p.v, g: 0.0, verso: 1.0, tenuta: 0.0, tl: 0.0, pan: 0.0, luce: 0.0, gt: 0.0,
                tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd, caso: Caso::new(0x7B1F_24A9 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            };
            c.semina();
            c
        });
        if c.lente.dis != dis { c.lente = Lente::new(device, dis); c.prof = mk(device, dis.0, dis.1, ZF); }

        // --- tempo ---
        let m = p.mods(ear);
        // i cursori che non sono un bersaglio non hanno spinta
        let mm = |k: &str| TARGETS.iter().position(|t| *t == k).map_or(0.0, |i| m[i] as f64);
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.tinte.insegui(p, p.g("dis2"), sec);
        let s = sec.min(0.1) as f64;
        let k = 1.0 - (-s * 6.0).exp() as f32;
        for (i, q) in PARAMS.iter().enumerate() { c.z[i] = if q.4 { p.v[i] } else { c.z[i] + (p.v[i] - c.z[i]) * k }; }
        let z = c.z;
        // il valore con la spinta dell'audio
        let eff = |k: &str| {
            let (v, m) = (z[Cristalli::ix(k)] as f64, mm(k));
            match k {
                "spe" => v * (1.0 + m * 1.2),
                "lumi" => v * (1.0 + m * 1.1),
                "zoom" => v * (1.0 + m * 0.3),
                "sci" => v + m * 1.2,
                "rif" => v + m * 1.4,
                "abe" => v + m * 14.0,
                "bag" | "foc" => v + m * 0.9,
                "dof" => v + m * 0.8,
                "sog" => (v - m * 0.3).max(0.08),
                "fra" => (v + m * 0.8).min(1.5),
                _ => v,
            }
        };
        let r = p.g("vrate") as f64;
        c.gt = (c.gt + p.g("giro") as f64 * s * r) % 360.0;
        c.tl += s * r;
        c.luce = (c.luce + s * r * p.g("lgir") as f64 * 0.0175) % std::f64::consts::TAU;
        let scor = p.g("scor") as f64;
        c.pan += s * r * (scor + mm("scor") * 0.8 * if scor < 0.0 { -1.0 } else { 1.0 }) * 0.2;

        // --- quali cristalli ---
        if p.g("fan") != c.scelta { c.scelta = p.g("fan"); c.fan = c.scelta as usize; c.semina(); }
        if c.seq != p.seq || c.cmd[0] != p.cmd[0] { c.seq = p.seq; c.semina(); }
        c.cmd = p.cmd;
        let mosh = p.g("smosh") > 0.0 && p.g("mcon") > 0.02;
        // crescita: g va da 0 a 1, poi tenuta e nuovo ciclo
        let sp = s * r * (1.0 + mm("cre") * 6.0) / (p.g("dur") as f64).max(0.5);
        if c.verso < 0.0 {
            c.g -= sp * 1.6;
            if c.g <= 0.03 { c.g = 0.03; c.verso = 1.0; }
        } else if c.g < 1.0 { c.g = (c.g + sp).min(1.0); }
        else if !(c.attesa || c.nuovo) {
            c.tenuta += s * r;
            let cic = p.g("cic") as usize;
            if c.tenuta >= p.g("ten") as f64 && cic != 2 {
                c.tenuta = 0.0;
                if cic == 3 { c.verso = -1.0; }
                else if p.g("regia") > 0.0 { c.fan = (c.fan + 1 + (c.caso.n() * (FORME as f32 - 1.01)) as usize) % FORME; c.semina(); }
                else if cic == 1 { c.lente.taglio(kit, g, 0, mosh); c.g = p.g("gini") as f64; }
                else { c.semina(); }
            }
        }
        // una richiesta alla volta: se intanto i cursori si muovono, vale l'ultima
        let (w, h) = (dis.0 as f64, dis.1 as f64);
        let asp = w / h;
        let pianta = Pianta { fan: c.fan, seme: c.seme, asp: asp.max(0.8), v: STRUT.map(|k| p.g(k) as f64) };
        if !c.attesa && c.chiesta != Some(pianta) {
            c.attesa = c.chiedi.send((pianta, c.nuovo)).is_ok();
            c.chiesta = Some(pianta);
            c.nuovo = false;
        }
        #[cfg(test)]
        let arrivata = if self.in_fila && c.attesa { c.arriva.recv().ok() } else { c.arriva.try_recv().ok() };
        #[cfg(not(test))]
        let arrivata = c.arriva.try_recv().ok();
        if let Some((mut x, nuovo)) = arrivata {
            c.attesa = false;
            let v = std::mem::take(&mut x.v);
            let b = device.create_buffer(&wgpu::BufferDescriptor { label: Some("cristalli"), size: (v.len().max(1) * 64) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            if !v.is_empty() { queue.write_buffer(&b, 0, bytemuck::cast_slice(&v)); }
            c.lente.taglio(kit, g, 0, mosh);
            if nuovo { c.g = p.g("gini") as f64; c.verso = 1.0; c.tenuta = 0.0; }
            c.ora = Some((b, v.len() as u32, x));
        }

        // --- numeri ---
        let col = c.tinte.mix((c.zg("mix") + mm("mix")).min(1.0) as f32);
        let giro = (p.g("tinta") as f64 + c.gt + mm("tinta") * 120.0).to_radians() as f32;
        let colori: [[f32; 4]; 5] = std::array::from_fn(|i| colore([col[i * 4], col[i * 4 + 1], col[i * 4 + 2]], giro, (p.g("inv") > 0.0) != (mm("inv") > 0.5)));
        let con_filo = p.g("sfilo") > 0.0 && c.ora.as_ref().is_some_and(|o| o.2.fan < 2);
        let con_lastra = c.zg("las") > 0.01 && c.ora.as_ref().is_some_and(|o| o.2.fan == GHIACCIO);
        if let Some((_, _, x)) = &c.ora {
            let (orb, tsc) = (c.zg("orb"), c.tl * c.zg("vsci"));
            let zo = eff("zoom") * if x.fan == STELLA { w.min(h) / h } else { 1.0 };
            let mut u: Vec<f64> = Vec::with_capacity(NU);
            u.extend([c.zg("cx"), x.vista + c.zg("cy"), zo, asp]);
            u.extend([(c.tl * 0.31).sin() * orb * 0.35, (c.tl * 0.23 + 1.0).sin() * orb * 0.16, 0.0, 4.2]);
            u.extend([x.mondo, c.pan % x.mondo, x.filo, match x.fan { STELLA => 1.0, GHIACCIO => 2.0, _ => 0.0 }]);
            u.extend([c.zg("alt"), eff("spe"), mm("alt"), c.g]);
            u.extend([c.zg("lang").to_radians() + c.luce + (c.tl * 0.4).sin() * 0.25, c.zg("omb"), eff("rif"), eff("sci")]);
            u.extend([c.zg("facc"), c.zg("tras"), c.zg("irr"), tsc]);
            u.extend([eff("foc"), 0.0, c.zg("vari"), eff("lumi")]);
            u.extend([c.zg("fstr"), c.zg("flu"), 0.0, 0.0]);
            u.extend([(0.35 + 0.65 * c.zg("alt")) * (1.0 + mm("alt") * 1.5), eff("fra"), c.zg("fin"), c.zg("las")]);
            u.extend([2.0 / h, c.pan, x.vel, x.nuclei.len() as f64]);
            u.extend([p.g("reg") as f64, 0.0, 0.0, 0.0]);
            u.extend(colori.iter().flatten().map(|x| *x as f64));
            u.extend(x.nuclei.iter().flatten().map(|x| *x as f64));
            u.resize(NU, 0.0);
            let u: Vec<f32> = u.into_iter().map(|x| x as f32).collect();
            queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&u));
        }

        // --- disegno ---
        {
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &penne.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: c.ub.as_entire_binding() }] });
            let fondo = wgpu::Color { r: colori[0][0] as f64 * 0.9, g: colori[0][1] as f64 * 0.9, b: colori[0][2] as f64 * 0.9, a: 0.0 };
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cristalli"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &c.lente.sc.view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(fondo), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &c.prof.view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            r.set_bind_group(0, &bg, &[]);
            if con_filo { r.set_pipeline(&penne.filo); r.draw(0..4, 0..1); }
            if con_lastra { r.set_pipeline(&penne.lastra); r.draw(0..4, 0..1); }
            if let Some((b, n, _)) = c.ora.as_ref().filter(|o| o.1 > 0) { r.set_pipeline(&penne.cri); r.set_vertex_buffer(0, b.slice(..)); r.draw(0..4, 0..*n); }
        }
        let q = mm("scossa") * 0.05;
        let scossa = [(c.caso.n() as f64 - 0.5) * q, (c.caso.n() as f64 - 0.5) * q];
        let caso = c.caso.n();
        let v = Val {
            s, colori, spec: p.g("spec") as f64, ruo: c.zg("ruo"), asse: c.zg("asse"), abe: eff("abe"), bag: eff("bag"), con: c.zg("con"), bit: c.zg("bit"), sog: eff("sog"), lim: c.zg("lim"), gra: c.zg("gra"), vig: c.zg("vig"), so: 0.75, scossa,
            dof: if p.g("sblur") > 0.0 { eff("dof") } else { 0.0 }, mcon: if p.g("smosh") > 0.0 { p.g("mcon") as f64 + mm("mcon") } else { 0.0 }, mdur: p.g("mdur") as f64, mblo: p.g("mblo") as f64, mvel: p.g("mvel") as f64, dis: p.g("dis3") as f64, caso,
        };
        c.lente.finisci(kit, g, 0, &v);
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.lente.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parametri() {
        let mut p = Cristalli::default();
        assert_eq!((p.g("fan"), p.g("vrate"), p.g("sfilo"), p.g("dur")), (1.0, 1.0, 1.0, 14.0));
        p.apply(&json!({ "fan": 6, "nuovo": true, "lati": 9 }));
        assert_eq!((p.g("fan"), p.g("lati"), p.cmd), (6.0, 3.0, [1, 0, 0, 0]));
        let mut q = Cristalli::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col), (p.v, p.col));
        for (k, i) in [("dbass", "alt"), ("dmid", ""), ("dhigh", "sci"), ("dkick", "cre")] { assert_eq!(TARGETS[q.g(k) as usize], i); }
        assert!(PARAMS.len() <= MAXP);
    }

    #[test]
    fn semine() {
        for fan in 0..FORME {
            let t0 = std::time::Instant::now();
            let s = semina(&Pianta { fan, seme: 4242, asp: 16.0 / 9.0, v: [1.0, 1.0, 55.0, 0.35, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0] });
            eprintln!("cristalli {fan}: {} in {} ms", s.v.len(), t0.elapsed().as_millis());
            assert!(s.v.len() > 1500 && s.v.len() <= MAXN, "{fan}: {}", s.v.len());
            // finiti, con lunghezza, e tutti cresciuti prima della fine
            assert!(s.v.iter().all(|c| c.iter().all(|x| x.is_finite()) && c[7] > 0.0 && c[8] > 0.0 && c[9] + c[10] <= 0.9951), "{fan}");
            assert_eq!(s.nuclei.is_empty(), fan != GHIACCIO);
        }
        // al massimo si ferma al tetto, senza rami con zero ramificazione
        let v = [2.5, 2.5, 90.0, 1.0, 2.0, 2.5, 2.5, 3.0, 2.5, 1.0];
        for fan in 0..FORME { assert!(semina(&Pianta { fan, seme: 7, asp: 3.5, v }).v.len() <= MAXN); }
        assert!(semina(&Pianta { fan: 0, seme: 7, asp: 1.78, v: [0.1, 0.0, 15.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.2, 0.0] }).v.len() < 100);
    }

    #[test]
    fn shader_validi() {
        for s in [SH_C, SH_L, SH_W].map(sorgente) {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
        }
    }
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_cristalli -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn misura_cristalli() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        g.in_fila = true;
        for (name, v) in [("filo", json!({ "fan": 0 })), ("foresta", json!({})), ("aghi", json!({ "fan": 2 })), ("felci", json!({ "fan": 3 })), ("macro", json!({ "fan": 4 })), ("stella", json!({ "fan": 5 })), ("ghiaccio", json!({ "fan": 6 })), ("ghiaccio 4K pieno", json!({ "fan": 6, "res": 3 }))] {
            let mut p = Cristalli::default();
            p.apply(&v);
            p.apply(&json!({ "gini": 0.9, "cic": 2 }));
            g.chans.clear();
            let mut t = 1.0f32;
            let mut serie = |n: u32| {
                let t0 = Instant::now();
                for _ in 0..n {
                    g.begin();
                    let mut enc = dev.create_command_encoder(&Default::default());
                    g.frame(&dev, &q, &mut enc, 0, &p, &[0.0; 4], t, (3840, 2160));
                    q.submit([enc.finish()]);
                    t += 1.0 / 60.0;
                }
                dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                t0.elapsed().as_secs_f64() * 1000.0 / n as f64
            };
            serie(12);
            let best = (0..3).map(|_| serie(20)).fold(f64::MAX, f64::min);
            eprintln!("cristalli {name:18} 3840x2160 {best:6.2} ms");
        }
    }
}
