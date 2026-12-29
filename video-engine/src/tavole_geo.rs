//! Geometria del Tessuto Tavole (28/12/2026): circuiti, piante, prospetti, sezioni, edifici e citta' della pagina
//! `tes_tavole` della Regia web v56, tradotti con lo stesso ordine di numeri a caso. A parita' di valori escono gli
//! stessi disegni della pagina (test `come_la_pagina`). Gira nel thread del canale, mai nel motore.
//!
//! Quattro liste: tratti e nastri di rame (20 numeri l'uno), piazzole (12), facce (12 a vertice).

use crate::wireframe::{Caso32, V3};
use std::collections::HashSet;
use std::f64::consts::{PI, TAU};

/// valori che cambiano il disegno, come nella pagina (STRU)
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pianta {
    pub forma: usize, pub seme: f64, pub gpro: f64, pub dens: f64, pub det: f64, pub nic: usize, pub pas: usize, pub pour: f64, pub stile: usize, pub stanze: usize, pub piani: usize, pub muri: usize,
    pub arr: bool, pub quo: bool, pub tes: bool, pub ret: f64,
}
/// disegno pronto: tratti, nastri, piazzole, facce
#[derive(Default)]
pub struct Disegno { pub l: Vec<f32>, pub n: Vec<f32>, pub p: Vec<f32>, pub f: Vec<f32> }

const MAXL: usize = 140_000;
/// nuvola di passi di ricerca oltre la quale lo sbroglio si ferma (la pagina guarda l'orologio)
const FATICA: usize = 9_000_000;
/// i generatori che si disegnano sul foglio, in piano
pub fn due(f: usize) -> bool { matches!(f, 0 | 4 | 5 | 6 | 10) }
/// come Math.round
fn jr(x: f64) -> f64 { (x + 0.5).floor() }
fn fix(v: f64, k: usize) -> f64 { format!("{v:.k$}").parse().unwrap() }

/// stato della penna
#[derive(Clone, Copy)]
struct St { col: f64, wid: f64, dash: f64, mode: f64, modu: f64, c: V3, lev: f64, levb: Option<f64>, o: f64, od: f64, vol: bool, fcol: Option<f64>, ombra: Option<f64> }
const ST0: St = St { col: 0.0, wid: 1.0, dash: 0.0, mode: 0.0, modu: 0.0, c: [0.0; 3], lev: 0.0, levb: None, o: 0.0, od: 0.6, vol: false, fcol: None, ombra: None };
/// sistema di riferimento: dove vanno x, y, altezza e l'origine
#[derive(Clone, Copy)]
struct Rif { x: V3, y: V3, h: V3, o: V3 }
impl Rif {
    fn p(&self, x: f64, y: f64, h: f64) -> V3 { std::array::from_fn(|i| self.o[i] + self.x[i] * x + self.y[i] * y + self.h[i] * h) }
    fn d(&self, x: f64, y: f64, h: f64) -> V3 { std::array::from_fn(|i| self.x[i] * x + self.y[i] * y + self.h[i] * h) }
}
const PIANO: Rif = Rif { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], h: [0.0, 0.0, 1.0], o: [0.0; 3] };

fn dist(a: V3, b: V3) -> f64 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }

struct Dis {
    q: Disegno,
    id: f64,
    s: St,
    m: Rif,
    /// il modello sulla tavola sta fermo; arredi col volume
    fermi: bool,
    d3: bool,
    r: Caso32,
    p: Pianta,
}
/// rettangolo di stanza
#[derive(Clone, Copy)]
struct Stanza { x: f64, y: f64, w: f64, h: f64, a: f64, t: &'static str }
#[derive(Clone, Copy)]
struct Porta { v: bool, c: f64, s: f64, l: f64, g: f64, d: bool }
#[derive(Clone, Copy)]
struct Fin { v: bool, c: f64, s: f64, l: f64 }
type R4 = [f64; 4];
struct Casa { w: f64, h: f64, r: Vec<Stanza>, por: Vec<Porta>, fin: Vec<Fin>, b: Vec<R4>, c: Vec<R4>, dav: (Vec<R4>, Vec<R4>) }
/// ingombro: x0, x1, y0, y1
type Ing = [f64; 4];

/// alfabeto a un solo tratto, buono anche per il plotter: coppie di cifre x y
fn lettera(c: char) -> &'static [&'static str] {
    match c {
        '0' | 'O' => &["103041453616050110"], '1' => &["152620", "1030"], '2' => &["05163645440040"], '3' => &["05163645443313", "334241301001"], '4' => &["30360242"], '5' => &["460603334241301001"],
        '6' => &["4536160501103041423303"], '7' => &["064610"], '8' => &["13040516364544331302011030414233"], '9' => &["0110304145361605041343"], 'A' => &["002640", "1232"], 'B' => &["00063645443303", "3342413000"],
        'C' => &["4536160501103041"], 'D' => &["00062644422000"], 'E' => &["46060040", "0333"], 'F' => &["460600", "0333"], 'G' => &["45361605011030414323"], 'H' => &["0006", "4046", "0343"], 'I' => &["2026"],
        'J' => &["4641301001"], 'K' => &["0006", "460340"], 'L' => &["060040"], 'M' => &["0006234640"], 'N' => &["00064046"], 'P' => &["00063645443303"], 'Q' => &["103041453616050110", "2240"],
        'R' => &["00063645443303", "2340"], 'S' => &["453616050413334241301001"], 'T' => &["0646", "2620"], 'U' => &["060110304146"], 'V' => &["062046"], 'W' => &["0610233046"], 'X' => &["0046", "0640"],
        'Y' => &["062346", "2320"], 'Z' => &["06460040"], '.' => &["2021"], ',' => &["2110"], '-' => &["1333"], '+' => &["0343", "2125"], '/' => &["0046"], ':' => &["2122", "2425"], 'Ø' => &["103041453616050110", "0046"],
        _ => &[],
    }
}

/// l'ordinamento di JavaScript (V8) sotto i 64 elementi, anche con confronti che si contraddicono
fn ordina_js<T: Copy>(a: &mut [T], cmp: impl Fn(&T, &T) -> f64) {
    let n = a.len();
    if n < 2 { return; }
    let giu = cmp(&a[1], &a[0]) < 0.0;
    let mut fila = 2;
    while fila < n && (cmp(&a[fila], &a[fila - 1]) < 0.0) == giu { fila += 1; }
    if giu { a[..fila].reverse(); }
    for i in fila..n {
        let x = a[i];
        let (mut l, mut r) = (0, i);
        while l < r { let m = l + ((r - l) >> 1); if cmp(&x, &a[m]) < 0.0 { r = m; } else { l = m + 1; } }
        a.copy_within(l..i, l + 1);
        a[l] = x;
    }
}

impl Dis {
    fn rr(&mut self) -> f64 { self.r.n() }
    fn ra(&mut self, a: f64, b: f64) -> f64 { a + self.rr() * (b - a) }
    fn ri(&mut self, a: i64, b: i64) -> i64 { self.ra(a as f64, b as f64 + 1.0).floor() as i64 }
    fn pr(&mut self, x: f64) -> bool { self.rr() < x }
    fn uno<T: Copy>(&mut self, a: &[T]) -> T { a[(self.rr() * a.len() as f64) as usize] }

    /// esegue f e rimette la penna com'era
    fn stato(&mut self, f: impl FnOnce(&mut Self)) { let s = self.s; f(self); self.s = s; }
    /// un modulo tiene forma propria: l'audio ne cambia misura, altezza e colore
    fn modulo(&mut self, x: f64, y: f64, z: f64, f: impl FnOnce(&mut Self)) {
        self.stato(|g| { g.s.mode = if g.fermi { 0.0 } else { 1.0 }; g.s.modu = g.id; g.id += 1.0; g.s.c = g.m.p(x, y, z); f(g); });
    }
    /// esegue f in un sistema di riferimento spostato e scalato
    fn entro<T>(&mut self, ox: f64, oy: f64, s: f64, f: impl FnOnce(&mut Self) -> T) -> T {
        let m = self.m;
        self.m = Rif { x: m.d(s, 0.0, 0.0), y: m.d(0.0, s, 0.0), h: m.d(0.0, 0.0, s), o: m.p(ox, oy, 0.0) };
        let r = f(self);
        self.m = m;
        r
    }
    fn passo(&mut self) -> f64 { let d = self.m.d(1.0, 0.0, 0.0); dist(d, [0.0; 3]) }
    fn inizio(&mut self, p: V3) -> f64 { self.s.o + self.s.od * (0.7 * (0.5 + p[0] * 0.27 - p[1] * 0.12 + p[2] * 0.08).clamp(0.0, 1.0) + 0.3 * self.rr()) }

    fn traccia(&mut self, w: &[V3], nastro: bool, durata: f64) {
        let s = self.s;
        let kk = if s.dash != 0.0 { self.passo() } else { 0.0 };
        let l: Vec<f64> = w.windows(2).map(|x| dist(x[0], x[1])).collect();
        let tot: f64 = l.iter().sum();
        if tot < 1e-6 || self.q.l.len() > MAXL * 20 { return; }
        let t = self.inizio(w[0]);
        let du = (0.025 + 0.07 * tot.min(3.0)) * durata;
        let arr = if nastro { &mut self.q.n } else { &mut self.q.l };
        let mut a = 0.0;
        for (i, d) in l.iter().enumerate() {
            if *d < 1e-7 { continue; }
            let (p, q) = (w[i], w[i + 1]);
            arr.extend([p[0], p[1], p[2], s.lev, q[0], q[1], q[2], s.levb.unwrap_or(s.lev), s.c[0], s.c[1], s.c[2], s.modu, a, a + d, t + du * a / tot, t + du * (a + d) / tot, s.col, s.wid, s.dash * kk, s.mode].map(|x| x as f32));
            a += d;
        }
    }
    fn poli3(&mut self, p: &[V3], chiuso: bool) {
        let mut w: Vec<V3> = p.iter().map(|q| self.m.p(q[0], q[1], q[2])).collect();
        if chiuso { w.push(w[0]); }
        self.traccia(&w, false, 1.0);
    }
    fn poli(&mut self, p: &[[f64; 2]], chiuso: bool) { let w: Vec<V3> = p.iter().map(|q| [q[0], q[1], 0.0]).collect(); self.poli3(&w, chiuso); }
    fn seg(&mut self, a: f64, b: f64, c: f64, d: f64) { self.poli3(&[[a, b, 0.0], [c, d, 0.0]], false); }
    fn segh(&mut self, a: f64, b: f64, c: f64, d: f64, h: f64, k: f64) { self.poli3(&[[a, b, h], [c, d, k]], false); }
    fn nastro(&mut self, p: &[[f64; 2]], w: f64, h: f64) {
        let o = self.s.wid;
        self.s.wid = w;
        let v: Vec<V3> = p.iter().map(|q| self.m.p(q[0], q[1], h)).collect();
        self.traccia(&v, true, 1.6);
        self.s.wid = o;
    }
    fn rett(&mut self, x: f64, y: f64, w: f64, d: f64) { self.poli(&[[x, y], [x + w, y], [x + w, y + d], [x, y + d]], true); }
    fn arcoz(&mut self, x: f64, y: f64, r: f64, a: f64, b: f64, n: usize, z: f64) {
        let n = if n > 0 { n } else { (((b - a).abs() * 6.0).ceil() as usize).clamp(8, 48) };
        let p: Vec<V3> = (0..=n).map(|i| { let t = a + (b - a) * i as f64 / n as f64; [x + r * t.cos(), y + r * t.sin(), z] }).collect();
        self.poli3(&p, false);
    }
    fn arco(&mut self, x: f64, y: f64, r: f64, a: f64, b: f64) { self.arcoz(x, y, r, a, b, 0, 0.0); }
    fn giro(&mut self, x: f64, y: f64, r: f64) { self.arcoz(x, y, r, 0.0, TAU, 0, 0.0); }
    /// piazzola: forma 0 tonda, 1 rettangolare, 2 smussata, 3 spia
    #[allow(clippy::too_many_arguments)]
    fn piaz(&mut self, x: f64, y: f64, sx: f64, sy: f64, fo: f64, foro: f64, z: f64) {
        let (s, p, k) = (self.s, self.m.p(x, y, z), self.passo());
        let t = self.inizio(p);
        self.q.p.extend([p[0], p[1], p[2], s.lev, sx * k, sy * k, s.mode, fo, foro, s.col, s.modu, t].map(|x| x as f32));
    }
    fn faccia(&mut self, p: &[V3], ombra: Option<f64>) {
        if !self.s.vol { return; }
        let s = self.s;
        let om = ombra.or(s.ombra).unwrap_or(1.0);
        let w: Vec<V3> = p.iter().map(|q| self.m.p(q[0], q[1], q[2])).collect();
        let t = self.inizio(w[0]);
        for i in 1..w.len() - 1 { for v in [w[0], w[i], w[i + 1]] { self.q.f.extend([v[0], v[1], v[2], s.lev, s.c[0], s.c[1], s.c[2], s.modu, s.fcol.unwrap_or(s.col), t, s.mode, om].map(|x| x as f32)); } }
    }
    fn faccia4(&mut self, x: f64, y: f64, w: f64, h: f64, z: f64, ombra: Option<f64>) { self.faccia(&[[x, y, z], [x + w, y, z], [x + w, y + h, z], [x, y + h, z]], ombra); }
    fn muro(&mut self, a: f64, b: f64, c: f64, d: f64, z0: f64, z1: f64) { self.faccia(&[[a, b, z0], [c, d, z0], [c, d, z1], [a, b, z1]], None); }
    fn prisma(&mut self, p: &[[f64; 2]], z0: f64, z1: f64, linee: u8) {
        let n = p.len();
        for i in 0..n {
            let (a, b) = (p[i], p[(i + 1) % n]);
            self.muro(a[0], a[1], b[0], b[1], z0, z1);
            if linee > 0 && (n < 9 || i % n.div_ceil(8) == 0) { self.segh(a[0], a[1], a[0], a[1], z0, z1); }
        }
        let su = |z: f64| p.iter().map(|q| [q[0], q[1], z]).collect::<Vec<V3>>();
        self.faccia(&su(z1), None);
        if linee > 0 { self.poli3(&su(z1), true); if linee > 1 || z0 > 0.0 { self.poli3(&su(z0), true); } }
    }
    #[allow(clippy::too_many_arguments)]
    fn boxl(&mut self, x: f64, y: f64, w: f64, d: f64, z0: f64, z1: f64, l: u8) { self.prisma(&[[x, y], [x + w, y], [x + w, y + d], [x, y + d]], z0, z1, l); }
    fn bbox(&mut self, x: f64, y: f64, w: f64, d: f64, z0: f64, z1: f64) { self.boxl(x, y, w, d, z0, z1, 1); }
    fn tondo(&mut self, x: f64, y: f64, r: f64, z0: f64, z1: f64, n: usize) {
        let p: Vec<[f64; 2]> = (0..n).map(|i| { let a = i as f64 / n as f64 * 2.0 * PI; [x + r * a.cos(), y + r * a.sin()] }).collect();
        self.prisma(&p, z0, z1, 1);
    }
    /// scritta alta h; al: 0 da sinistra, 0,5 centrata, 1 a destra
    #[allow(clippy::too_many_arguments)]
    fn testoz(&mut self, s: &str, x: f64, y: f64, h: f64, al: f64, z: f64, ver: bool) {
        if !self.p.tes { return; }
        let s: Vec<char> = s.to_uppercase().chars().collect();
        let k = h / 6.0;
        let mut o = -al * (s.len() as f64 * 5.6 - 1.6) * k;
        for c in s {
            for g in lettera(c) {
                let p: Vec<V3> = g.as_bytes().chunks_exact(2).map(|q| { let (a, b) = (o + (q[0] - b'0') as f64 * k, (q[1] - b'0') as f64 * k); if ver { [x - b, y + a, z] } else { [x + a, y + b, z] } }).collect();
                self.poli3(&p, false);
            }
            o += 5.6 * k;
        }
    }
    fn testo(&mut self, s: &str, x: f64, y: f64, h: f64, al: f64) { self.testoz(s, x, y, h, al, 0.0, false); }
    /// 45 gradi, sempre in fase tra celle vicine
    fn tratteggia(&mut self, x: f64, y: f64, w: f64, d: f64, passo: f64, inv: bool) {
        let mut k = ((if inv { x - y - d } else { x + y }) / passo).ceil();
        while k * passo < if inv { x + w - y } else { x + w + y + d } {
            let c = k * passo;
            let (a, b) = (x.max(if inv { c + y } else { c - y - d }), (x + w).min(if inv { c + y + d } else { c - y }));
            if b - a > 1e-5 { if inv { self.seg(a, a - c, b, b - c); } else { self.seg(a, c - a, b, c - b); } }
            k += 1.0;
        }
    }
    /// quota: linea, tacche inclinate, misura
    fn quota(&mut self, a: f64, b: f64, c: f64, d: f64, v: Option<&str>) {
        if !self.p.quo { return; }
        let h = 0.16;
        self.stato(|g| {
            (g.s.col, g.s.wid, g.s.mode) = (3.0, 0.55, 0.0);
            let (ver, t) = ((d - b).abs() > (c - a).abs(), h * 0.45);
            g.seg(a, b, c, d);
            for (x, y) in [(a, b), (c, d)] {
                g.seg(x - t, y - t, x + t, y + t);
                if ver { g.seg(x - t * 1.5, y, x + t * 1.5, y); } else { g.seg(x, y - t * 1.5, x, y + t * 1.5); }
            }
            let s = v.map_or_else(|| format!("{:.2}", (c - a).hypot(d - b)), String::from);
            g.testoz(&s, if ver { a - h * 0.4 } else { (a + c) / 2.0 }, if ver { (b + d) / 2.0 } else { b + h * 0.4 }, h, 0.5, 0.0, ver);
        });
    }

    // ---------- architettura, in metri ----------

    /// pianta: stanze per suddivisione, muri come unione di rettangoli, porte su un albero di collegamenti
    fn progetta(&mut self, n: usize, st: usize) -> Casa {
        const E: f64 = 1e-4;
        let uf = st == 2;
        let nf = n as f64;
        let area = nf * if uf { 20.0 } else { 13.5 };
        let w = jr((area * self.p.gpro).sqrt() * 10.0) / 10.0;
        let h = jr(area / w * 10.0) / 10.0;
        let mut zone: Vec<R4> = Vec::new();
        if uf {
            let k = jr(nf / 2.0).max(2.0);
            let (c, b) = (2.2, w / k);
            let a = (h - c) / 2.0;
            for i in 0..k as usize { let i = i as f64; zone.push([i * b, 0.0, b, a]); zone.push([i * b, a + c, b, a]); }
            zone.push([0.0, a, w, c]);
        } else {
            zone.push([0.0, 0.0, w, h]);
            while zone.len() < n {
                ordina_js(&mut zone, |a, b| b[2] * b[3] * (1.0 + 0.0001) - a[2] * a[3]);
                let [x, y, w, h] = zone.remove(0);
                let f = self.ra(0.3, 0.7);
                if w > h * (0.85 + 0.3 * self.rr()) { let c = jr(w * f * 10.0) / 10.0; zone.push([x, y, c, h]); zone.push([x + c, y, w - c, h]); }
                else { let c = jr(h * f * 10.0) / 10.0; zone.push([x, y, w, c]); zone.push([x, y + c, w, h - c]); }
                if zone.iter().any(|r| r[2] < 1.2 || r[3] < 1.2) { break; }
            }
        }
        let mut r: Vec<Stanza> = zone.iter().map(|z| Stanza { x: z[0], y: z[1], w: z[2], h: z[3], a: z[2] * z[3], t: "" }).collect();
        let (e, t) = (0.36, 0.12);
        let est = |v: f64, m: f64| v < E || v > m - E;
        let (mut muri, mut ape): (Vec<R4>, Vec<R4>) = Default::default();
        let mut visti = HashSet::new();
        let mut mu = |x0: f64, y0: f64, x1: f64, y1: f64, s: f64| if visti.insert(format!("{x0:.2},{y0:.2},{x1:.2},{y1:.2}")) { muri.push([x0 - s / 2.0, y0 - s / 2.0, x1 + s / 2.0, y1 + s / 2.0]); };
        for r in &r {
            for y in [r.y, r.y + r.h] { mu(r.x, y, r.x + r.w, y, if est(y, h) { e } else { t }); }
            for x in [r.x, r.x + r.w] { mu(x, r.y, x, r.y + r.h, if est(x, w) { e } else { t }); }
        }
        let (mut por, mut fin) = (Vec::new(), Vec::new());
        let mut pa: Vec<usize> = (0..r.len()).collect();
        fn tr(pa: &mut [usize], i: usize) -> usize { if pa[i] != i { let t = tr(pa, pa[i]); pa[i] = t; } pa[i] }
        let mut co: Vec<(usize, usize, bool, f64, f64, f64, f64)> = Vec::new();
        for i in 0..r.len() {
            for j in i + 1..r.len() {
                for v in [false, true] {
                    let g = |r: &Stanza| if v { [r.x, r.y, r.w, r.h] } else { [r.y, r.x, r.h, r.w] };
                    let (a, b) = (g(&r[i]), g(&r[j]));
                    let c = if (a[1] + a[3] - b[1]).abs() < E { b[1] } else if (b[1] + b[3] - a[1]).abs() < E { a[1] } else { continue };
                    let (s, f) = (a[0].max(b[0]), (a[0] + a[2]).min(b[0] + b[2]));
                    if f - s > 1.35 { let k = -(r[i].a + r[j].a) * self.ra(0.7, 1.3); co.push((i, j, v, c, s, f, k)); }
                }
            }
        }
        co.sort_by(|a, b| a.6.total_cmp(&b.6));
        for (i, j, v, c, s0, f0, _) in co {
            if tr(&mut pa, i) == tr(&mut pa, j) && !self.pr(if uf { 0.0 } else { 0.12 }) { continue; }
            let (a, b) = (tr(&mut pa, i), tr(&mut pa, j));
            pa[a] = b;
            let l = 0.85;
            let s = if self.pr(0.5) { s0 + 0.25 } else { f0 - l - 0.25 };
            let s = (s0 + 0.2).max((f0 - l - 0.2).min(s));
            let g = if self.pr(0.5) { 1.0 } else { -1.0 };
            por.push(Porta { v, c, s, l, g, d: self.pr(0.5) });
            ape.push(if v { [s, c - 0.3, s + l, c + 0.3] } else { [c - 0.3, s, c + 0.3, s + l] });
        }
        let mut ing = false;
        let mut gr: Vec<usize> = (0..r.len()).collect();
        gr.sort_by(|a, b| r[*b].a.total_cmp(&r[*a].a));
        for i in &gr {
            let r = r[*i];
            for (v, c) in [(true, 0.0), (true, h), (false, 0.0), (false, w)] {
                let (p, q) = if v { (r.y, r.y + r.h) } else { (r.x, r.x + r.w) };
                if (p - c).abs() > E && (q - c).abs() > E { continue; }
                let (s, l) = if v { (r.x, r.w) } else { (r.y, r.h) };
                if !ing && v && c == 0.0 && l > 2.4 {
                    ing = true;
                    let k = s + 0.4;
                    por.push(Porta { v, c, s: k, l: 1.05, g: 1.0, d: false });
                    ape.push([k, c - 0.4, k + 1.05, c + 0.4]);
                    if l > 4.0 { let q = (l - 2.6).min(2.2); fin.push(Fin { v, c, s: s + l - q - 0.5, l: q }); ape.push([s + l - q - 0.5, c - 0.4, s + l - 0.5, c + 0.4]); }
                    continue;
                }
                if l < 1.5 { continue; }
                let k = (l / 4.2).floor().max(1.0);
                let z = (l / k * 0.58).min(2.4);
                for i in 0..k as usize {
                    let a = s + l * (i as f64 + 0.5) / k - z / 2.0;
                    fin.push(Fin { v, c, s: a, l: z });
                    ape.push(if v { [a, c - 0.4, a + z, c + 0.4] } else { [c - 0.4, a, c + 0.4, a + z] });
                }
            }
        }
        for (k, i) in gr.iter().enumerate() {
            let q = r[*i];
            r[*i].t = if uf { if q.w > q.h * 3.0 { "corridoio" } else { "ufficio" } } else if k == 0 { "soggiorno" } else if q.a < 8.0 { "bagno" }
                else if q.a < 12.0 && !r.iter().any(|q| q.t == "cucina") { "cucina" } else if (k as f64) < gr.len() as f64 * 0.7 { "camera" } else { "studio" };
        }
        let (b, c) = unione(&muri, &ape);
        let vetri: Vec<R4> = fin.iter().map(|f| if f.v { [f.s, f.c - e / 2.0, f.s + f.l, f.c + e / 2.0] } else { [f.c - e / 2.0, f.s, f.c + e / 2.0, f.s + f.l] }).collect();
        Casa { w, h, r, por, fin, b, c, dav: unione(&vetri, &[]) }
    }

    /// oggetto: rettangolo in pianta, volume in 3D
    fn ogg(&mut self, x: f64, y: f64, w: f64, d: f64, h: f64) { self.oggz(x, y, w, d, h, 0.0); }
    fn oggz(&mut self, x: f64, y: f64, w: f64, d: f64, h: f64, z: f64) { if self.d3 { self.bbox(x, y, w, d, z, z + h); } else { self.rett(x, y, w, d); } }
    fn sedia(&mut self, a: f64, b: f64) { self.ogg(a - 0.2, b - 0.2, 0.4, 0.4, 0.45); }
    fn arreda(&mut self, r: &Stanza) {
        let m = 0.14;
        let (x, y, w, h) = (r.x + m, r.y + m, r.w - 2.0 * m, r.h - 2.0 * m);
        let su = self.pr(0.5);
        if w < 1.0 || h < 1.0 { return; }
        let t = r.t;
        self.stato(|g| {
            (g.s.col, g.s.wid) = (1.0, 0.8);
            let d3 = g.d3;
            match t {
                "camera" => {
                    let l = 1.6;
                    let a = x + (w - l) / 2.0;
                    if w > 2.4 && h > 2.2 {
                        let b = if su { y } else { y + h - 2.0 };
                        g.ogg(a, b, l, 2.0, 0.45);
                        if !d3 {
                            let c = if su { b + 0.08 } else { b + 1.5 };
                            g.ogg(a + 0.1, c, 0.65, 0.42, 0.1);
                            g.ogg(a + l - 0.75, c, 0.65, 0.42, 0.1);
                            let c = if su { b + 0.7 } else { b + 1.3 };
                            g.seg(a, c, a + l, c);
                        }
                        let c = if su { y } else { y + h - 0.4 };
                        g.ogg(a - 0.5, c, 0.4, 0.4, 0.5);
                        g.ogg(a + l + 0.1, c, 0.4, 0.4, 0.5);
                        if h > 3.2 {
                            let q = if su { y + h - 0.6 } else { y };
                            g.ogg(x, q, w.min(2.6), 0.6, 2.0);
                            if !d3 { g.seg(x, q, x + w.min(2.6), q + 0.6); }
                        }
                    }
                }
                "soggiorno" => {
                    let (a, b) = (x + 0.3, y + h * 0.5 - 1.1);
                    g.ogg(a, b, 0.9, 2.2, 0.75);
                    if !d3 { g.rett(a, b, 0.25, 2.2); g.seg(a + 0.25, b + 1.1, a + 0.9, b + 1.1); g.rett(a + 1.0, b - 0.3, 1.6, 2.8); }
                    g.ogg(a + 1.4, b + 0.6, 0.6, 1.0, 0.4);
                    if w > 5.5 {
                        let (c, d) = (x + w - 1.9, y + h / 2.0);
                        g.ogg(c - 0.5, d - 1.0, 1.0, 2.0, 0.75);
                        for q in [-0.6, 0.0, 0.6] { g.sedia(c - 0.8, d + q); g.sedia(c + 0.8, d + q); }
                    }
                    if h > 4.5 && w > 3.0 {
                        let (c, d) = (x + w - 2.4, y + h - 1.1);
                        for i in 0..9 { let i = i as f64; if d3 { g.bbox(c + i * 0.26, d, 0.26, 1.0, 0.0, 0.17 * (i + 1.0)); } else { g.rett(c + i * 0.26, d, 0.26, 1.0); } }
                        if !d3 { g.seg(c + 0.1, d + 0.5, c + 2.2, d + 0.5); g.poli(&[[c + 2.0, d + 0.4], [c + 2.2, d + 0.5], [c + 2.0, d + 0.6]], false); }
                    }
                }
                "cucina" => {
                    g.ogg(x, y + h - 0.6, w, 0.6, 0.9);
                    g.ogg(x, y, 0.6, h - 0.6, 0.9);
                    if !d3 {
                        g.rett(x + w * 0.5, y + h - 0.5, 0.6, 0.4);
                        for i in [0.0, 1.0] { for j in [0.0, 1.0] { g.giro(x + 0.17 + i * 0.27, y + h * 0.35 + j * 0.28, 0.1); } }
                    }
                    if w > 2.6 && h > 2.6 { g.arcoz(x + w * 0.65, y + h * 0.4, 0.5, 0.0, TAU, 0, if d3 { 0.75 } else { 0.0 }); }
                }
                "bagno" => {
                    if w > h { g.ogg(x + w - 0.75, y, 0.75, h.min(1.7), 0.55); if !d3 { g.giro(x + w - 0.38, y + h.min(1.7) / 2.0, 0.25); } }
                    else { g.ogg(x, y + h - 0.75, w.min(1.7), 0.75, 0.55); if !d3 { g.giro(x + w.min(1.7) / 2.0, y + h - 0.38, 0.25); } }
                    g.ogg(x + 0.1, y, 0.38, 0.2, 0.8);
                    g.arcoz(x + 0.29, y + 0.42, 0.19, 0.0, TAU, 14, if d3 { 0.4 } else { 0.0 });
                    g.ogg(x, y + 0.9, 0.45, 0.6, 0.85);
                    if !d3 { g.giro(x + 0.24, y + 1.2, 0.15); }
                }
                "studio" | "ufficio" => {
                    let k = (w / 2.2).floor().max(1.0);
                    for i in 0..k as usize {
                        let a = x + (i as f64 + 0.5) * w / k - 0.7;
                        g.ogg(a, y + h * 0.45, 1.4, 0.7, 0.75);
                        g.sedia(a + 0.7, y + h * 0.45 - 0.3);
                        g.oggz(a + 0.4, y + h * 0.45 + 0.35, 0.6, 0.12, 0.35, if d3 { 0.75 } else { 0.0 });
                    }
                    g.ogg(x, y + h - 0.35, w * 0.7, 0.35, 1.8);
                }
                _ => {}
            }
        });
    }
    fn passo_muri(&self) -> f64 { 0.34 - 0.26 * self.p.ret }
    fn pianta_piana(&mut self, pl: &Casa) {
        (self.s.col, self.s.wid) = (0.0, 2.1);
        for b in &pl.b { self.seg(b[0], b[1], b[2], b[3]); }
        if self.p.muri == 1 { self.stato(|g| { g.s.wid = 0.5; let p = g.passo_muri(); for c in &pl.c { g.tratteggia(c[0], c[1], c[2], c[3], p, false); } }); }
        if self.p.muri == 2 { self.stato(|g| { (g.s.vol, g.s.fcol) = (true, Some(0.0)); for c in &pl.c { g.faccia4(c[0], c[1], c[2], c[3], 0.002, Some(2.0)); } }); }
        (self.s.o, self.s.od) = (0.35, 0.4);
        for f in &pl.fin { self.stato(|g| { g.s.wid = 0.8; for d in [-0.18, -0.03, 0.03, 0.18] { if f.v { g.seg(f.s, f.c + d, f.s + f.l, f.c + d); } else { g.seg(f.c + d, f.s, f.c + d, f.s + f.l); } } }); }
        for p in &pl.por {
            self.stato(|g| {
                (g.s.col, g.s.wid) = (2.0, 0.8);
                let (a, l) = (if p.d { p.s + p.l } else { p.s }, p.l);
                let k = a - if p.d { 0.04 } else { 0.0 };
                if p.v {
                    g.rett(k, p.c, 0.04, l * p.g);
                    g.arco(a, p.c, l, if p.g > 0.0 { PI / 2.0 } else { -PI / 2.0 }, if p.d { PI * p.g } else { 0.0 });
                } else {
                    g.rett(p.c, k, l * p.g, 0.04);
                    let b = if p.g > 0.0 { if p.d { -PI / 2.0 } else { PI / 2.0 } } else if p.d { PI * 1.5 } else { PI / 2.0 };
                    g.arco(p.c, a, l, if p.g > 0.0 { 0.0 } else { PI }, b);
                }
            });
        }
        (self.s.o, self.s.od) = (0.5, 0.4);
        if self.p.arr { for r in &pl.r { self.arreda(r); } }
        if self.p.tes {
            for r in pl.r.iter().filter(|r| r.w > 1.9 && r.h > 1.4) {
                self.stato(|g| {
                    (g.s.col, g.s.wid) = (3.0, 0.8);
                    let h = (r.w / (r.t.len() as f64 * 1.35)).min(0.24);
                    let y = r.y + r.h * if r.t == "ufficio" { 0.24 } else { 0.56 };
                    g.testo(r.t, r.x + r.w / 2.0, y, h, 0.5);
                    g.testo(&format!("{:.1} MQ", r.a), r.x + r.w / 2.0, y - h * 1.6, h * 0.75, 0.5);
                });
            }
        }
    }
    fn cornice(&mut self, pl: &Casa) {
        let (w, h) = (pl.w, pl.h);
        let fila = |v: Vec<f64>| { let mut v: Vec<f64> = v.into_iter().map(|x| fix(x, 2)).collect(); v.sort_by(f64::total_cmp); v.dedup(); let u = v.clone(); v.into_iter().enumerate().filter(|(i, x)| *i == 0 || x - u[i - 1] > 0.7).map(|x| x.1).collect::<Vec<_>>() };
        let fx = fila(pl.r.iter().flat_map(|r| [r.x, r.x + r.w]).collect());
        let fy = fila(pl.r.iter().flat_map(|r| [r.y, r.y + r.h]).collect());
        if !self.p.quo { return; }
        (self.s.o, self.s.od) = (0.6, 0.35);
        for x in fx.windows(2) { self.quota(x[0], h + 0.75, x[1], h + 0.75, None); }
        self.quota(0.0, h + 1.35, w, h + 1.35, None);
        for y in fy.windows(2) { self.quota(-0.75, y[0], -0.75, y[1], None); }
        self.quota(-1.35, 0.0, -1.35, h, None);
        self.stato(|g| {
            (g.s.col, g.s.wid) = (3.0, 0.5);
            for (i, x) in fx.iter().enumerate() {
                g.stato(|g| { g.s.dash = 0.22; g.seg(*x, -1.0, *x, h + 0.6); });
                g.giro(*x, -1.32, 0.3);
                g.testo(&(i + 1).to_string(), *x, -1.45, 0.26, 0.5);
            }
            for (i, y) in fy.iter().enumerate() {
                g.stato(|g| { g.s.dash = 0.22; g.seg(-0.6, *y, w + 1.0, *y); });
                g.giro(w + 1.32, *y, 0.3);
                g.testo(&char::from(b'A' + (i % 26) as u8).to_string(), w + 1.32, y - 0.13, 0.26, 0.5);
            }
        });
    }
    /// pianta centrale: anelli, colonne e muri radiali
    fn rotonda(&mut self) {
        let rg = 8.0;
        let n = self.uno(&[8usize, 12, 16, 24]);
        let k = self.ri(2, 4) as usize;
        let nf = n as f64;
        let mut r = vec![2.4];
        for i in 1..=k { r.push(2.4 + (rg - 2.4) * i as f64 / k as f64); }
        (self.s.o, self.s.od, self.s.col, self.s.wid) = (0.0, 0.4, 0.0, 2.0);
        for (i, q) in r.iter().copied().enumerate() {
            let (s, ap) = (if i == k { 0.45 } else { 0.25 }, if i % 2 == 1 { 0.16 } else { 0.24 });
            for j in 0..n {
                let a = (j as f64 + 0.5) / nf * 2.0 * PI;
                let b = a + 2.0 * PI / nf;
                let g = (b - a) * ap;
                if i == k || self.pr(0.8) {
                    self.arcoz(0.0, 0.0, q, a + g / 2.0, b - g / 2.0, 8, 0.0);
                    self.arcoz(0.0, 0.0, q + s, a + g / 2.0, b - g / 2.0, 8, 0.0);
                    for t in [a + g / 2.0, b - g / 2.0] { self.seg(q * t.cos(), q * t.sin(), (q + s) * t.cos(), (q + s) * t.sin()); }
                    if self.p.muri > 0 {
                        self.stato(|z| {
                            z.s.wid = 0.5;
                            let m = jr(4.0 + 18.0 * z.p.ret);
                            for h in 1..m as usize { let t = a + g / 2.0 + (b - a - g) * h as f64 / m; z.seg(q * t.cos(), q * t.sin(), (q + s) * (t + 0.02).cos(), (q + s) * (t + 0.02).sin()); }
                        });
                    }
                }
            }
        }
        for i in 1..=k {
            for j in 0..n {
                if i % 2 == 0 && self.pr(0.35) { continue; }
                let (s, c) = (j as f64 / nf * 2.0 * PI).sin_cos();
                for d in [-0.07, 0.07] { self.seg((r[i - 1] + 0.25) * c - d * s, (r[i - 1] + 0.25) * s + d * c, r[i] * c - d * s, r[i] * s + d * c); }
            }
        }
        (self.s.o, self.s.od) = (0.35, 0.4);
        for j in 0..n * 2 { let a = j as f64 / nf * PI; self.stato(|g| { (g.s.col, g.s.wid) = (2.0, 1.0); g.giro((rg + 1.3) * a.cos(), (rg + 1.3) * a.sin(), 0.22); }); }
        self.stato(|g| {
            (g.s.wid, g.s.col) = (0.7, 1.0);
            for q in [rg + 1.75, rg + 2.05, rg + 2.35, 2.1, 1.6, 0.5] { g.giro(0.0, 0.0, q); }
            for j in 0..n * 2 {
                let a = j as f64 / nf * PI;
                let b = a + PI / nf / 2.0;
                g.seg(0.5 * a.cos(), 0.5 * a.sin(), 1.6 * a.cos(), 1.6 * a.sin());
                g.seg(1.6 * a.cos(), 1.6 * a.sin(), 2.1 * b.cos(), 2.1 * b.sin());
            }
        });
        self.stato(|g| { (g.s.col, g.s.wid, g.s.dash) = (3.0, 0.5, 0.25); for j in 0..n / 2 { let (s, c) = (j as f64 / nf * 2.0 * PI).sin_cos(); g.seg(-11.2 * c, -11.2 * s, 11.2 * c, 11.2 * s); } });
        self.quota(-rg - 0.45, 11.4, rg + 0.45, 11.4, Some(&format!("Ø {:.2}", 2.0 * rg + 0.9)));
        self.quota(-2.4, 0.9, 2.4, 0.9, Some("Ø 4.80"));
    }
    fn albero_p(&mut self, x: f64, y: f64, r: f64) {
        self.stato(|g| {
            (g.s.col, g.s.wid) = (1.0, 0.55);
            let n = g.ri(7, 11) as usize;
            let p: Vec<[f64; 2]> = (0..n * 6).map(|i| { let a = i as f64 / (n * 6) as f64 * 2.0 * PI; let k = r * (1.0 + 0.1 * (a * n as f64 / 2.0).sin().abs()); [x + a.cos() * k, y + a.sin() * k] }).collect();
            g.poli(&p, true);
            for i in 0..n { let a = i as f64 / n as f64 * 2.0 * PI + g.rr(); g.seg(x, y, x + a.cos() * r * 0.75, y + a.sin() * r * 0.75); }
        });
    }
    fn albero_a(&mut self, x: f64, h: f64) {
        self.stato(|g| {
            (g.s.col, g.s.wid) = (1.0, 0.6);
            let r = h * 0.32;
            g.seg(x - 0.06, 0.0, x - 0.05, h * 0.5);
            g.seg(x + 0.06, 0.0, x + 0.05, h * 0.5);
            for k in 0..3 {
                let q = g.rr() * 9.0;
                let p: Vec<[f64; 2]> = (0..28).map(|i| { let a = i as f64 / 28.0 * 2.0 * PI; let s = r * (1.0 - 0.22 * k as f64) * (1.0 + 0.13 * (a * 5.0 + q).sin() + 0.08 * (a * 9.0 + q * 2.0).sin()); [x + a.cos() * s, h * 0.68 + a.sin() * s * 1.05] }).collect();
                g.poli(&p, true);
            }
        });
    }
    fn persona(&mut self, x: f64, h: f64, z: f64) {
        self.stato(|g| {
            (g.s.col, g.s.wid) = (3.0, 0.7);
            g.arcoz(x, z + h - 0.13, 0.12, 0.0, TAU, 10, 0.0);
            g.poli(&[[x - 0.2, z + h * 0.55], [x - 0.17, z + h - 0.32], [x + 0.17, z + h - 0.32], [x + 0.2, z + h * 0.55]], false);
            g.poli(&[[x - 0.16, z], [x - 0.03, z + h * 0.5], [x + 0.03, z + h * 0.5], [x + 0.18, z]], false);
            g.seg(x - 0.12, z + h - 0.35, x - 0.1, z + h * 0.5);
            g.seg(x + 0.12, z + h - 0.35, x + 0.1, z + h * 0.5);
        });
    }
    fn livello(&mut self, x: f64, y: f64, v: f64) {
        if !self.p.quo { return; }
        self.stato(|g| {
            (g.s.col, g.s.wid) = (3.0, 0.55);
            g.seg(x, y, x + 1.7, y);
            g.poli(&[[x + 0.3, y], [x + 0.12, y + 0.25], [x + 0.48, y + 0.25]], true);
            g.testo(&format!("{}{:.2}", if v >= 0.0 { "+" } else { "-" }, v.abs()), x + 0.6, y + 0.12, 0.26, 0.0);
        });
    }
    fn suolo(&mut self, a: f64, b: f64) {
        self.stato(|g| { g.s.wid = 2.4; g.seg(a, 0.0, b, 0.0); });
        self.stato(|g| { (g.s.wid, g.s.col) = (0.5, 1.0); let mut x = a; while x < b - 0.5 { g.seg(x + 0.45, 0.0, x, -0.45); x += 0.9 - 0.5 * g.p.ret; } });
    }
    fn prospetto(&mut self) -> Ing {
        let n = self.p.piani;
        let nf = n as f64;
        let ret = self.p.ret;
        let ca = self.ri(4, (jr(nf * 1.1 * self.p.gpro) as i64 + 2).max(5)) as usize;
        let b = self.ra(2.8, 3.6);
        let (h, h0) = (3.2, 4.2);
        let w = ca as f64 * b;
        let t = h0 + (nf - 1.0) * h;
        let tip = self.uno(&[0, 1, 2, 3]);
        let mez = (ca as f64 - 1.0) / 2.0;
        let tet = if n > 8 { 0 } else { self.uno(&[0, 1, 2]) };
        (self.s.o, self.s.od, self.s.col, self.s.wid) = (0.0, 0.35, 0.0, 1.8);
        self.rett(0.0, 0.0, w, t);
        self.suolo(-5.0, w + 5.0);
        self.stato(|g| { g.s.wid = 1.0; for i in 1..n { let y = h0 + (i as f64 - 1.0) * h; if tip != 3 || i == 1 { g.seg(0.0, y, w, y); g.seg(0.0, y + 0.14, w, y + 0.14); } } });
        self.s.wid = 1.4;
        for (a, e, d) in [(0.25, 0.0, 0.18), (0.45, 0.18, 0.12), (0.6, 0.3, 0.12)] { self.rett(-a, t + e, w + 2.0 * a, d); }
        let cz = t + 0.42;
        if tet == 0 {
            self.rett(0.0, cz, w, 0.9);
            self.stato(|g| { g.s.wid = 0.7; for i in 0..=ca { g.rett(i as f64 * b - if i > 0 { 0.12 } else { 0.0 }, cz, 0.24, 0.9); } });
            let mut i = 0;
            while i < self.ri(1, 3) { let x = self.ra(0.1, 0.8) * w; let (a, d) = (self.ra(1.0, 2.4), self.ra(0.8, 1.9)); self.rett(x, cz + 0.9, a, d); i += 1; }
        } else {
            let hh = if tet == 1 { w * 0.17 } else { 2.8 };
            let inz = if tet == 1 { w / 2.0 } else { 1.5 };
            self.poli(&[[-0.6, cz], [inz, cz + hh], [w - inz, cz + hh], [w + 0.6, cz]], false);
            self.stato(|g| {
                (g.s.wid, g.s.col) = (0.5, 1.0);
                let m = jr(hh * (2.0 + 5.0 * ret));
                for i in 1..m as usize { let t = i as f64 / m; g.seg(-0.6 + (inz + 0.6) * t, cz + hh * t, w + 0.6 - (inz + 0.6) * t, cz + hh * t); }
            });
            if tet == 2 {
                for i in (0..ca).step_by(2) {
                    let x = (i as f64 + 0.5) * b;
                    self.stato(|g| { g.s.vol = false; g.rett(x - 0.6, cz + 0.3, 1.2, 1.5); g.poli(&[[x - 0.8, cz + 1.8], [x, cz + 2.4], [x + 0.8, cz + 1.8]], true); g.seg(x, cz + 0.3, x, cz + 1.8); });
                }
            }
            for f in [0.22, 0.76] { self.rett(w * f, cz + hh * 0.6, 0.7, hh * 0.75); }
        }
        (self.s.o, self.s.od) = (0.25, 0.5);
        for p in 0..n {
            for i in 0..ca {
                let x = (i as f64 + 0.5) * b;
                let y = if p > 0 { h0 + (p as f64 - 1.0) * h } else { 0.0 };
                let s = jr((i as f64 - mez).abs() * 2.0);
                let c = (p as f64 * 31.0 + s) * 7.0;
                self.modulo(x, y + 1.5, 0.0, |g| {
                    let mut r = Caso32((c + g.p.seme * 13.0) as i64 as u32);
                    let w = b * if tip == 2 { 0.78 } else { 0.42 };
                    let f = if p == 0 { 2.9 } else if tip == 1 { 2.35 } else { 1.75 };
                    let z = if p == 0 { 0.0 } else if tip == 1 { 0.2 } else { 0.85 };
                    (g.s.wid, g.s.col) = (1.0, 0.0);
                    if p == 0 && s < 1.0 {
                        g.rett(x - w * 0.6, 0.0, w * 1.2, 3.1);
                        g.seg(x, 0.0, x, 3.1);
                        g.arco(x, 3.1, w * 0.6, 0.0, PI);
                        for k in [0.2, 0.6] { g.rett(x - w * 0.5, 0.2 + k * 2.0, w * 0.42, 0.9); g.rett(x + w * 0.08, 0.2 + k * 2.0, w * 0.42, 0.9); }
                        return;
                    }
                    if tip == 0 && p == 0 {
                        g.seg(x - w * 0.7, 0.0, x - w * 0.7, 2.6);
                        g.arco(x, 2.6, w * 0.7, 0.0, PI);
                        g.seg(x + w * 0.7, 0.0, x + w * 0.7, 2.6);
                        g.arco(x, 2.6, w * 0.85, 0.0, PI);
                        g.seg(x - w * 0.55, 0.6, x + w * 0.55, 0.6);
                        return;
                    }
                    g.rett(x - w / 2.0, y + z, w, f);
                    g.stato(|g| {
                        (g.s.wid, g.s.col) = (0.6, 1.0);
                        g.rett(x - w / 2.0 + 0.08, y + z + 0.08, w - 0.16, f - 0.16);
                        let m = if tip == 2 { 4 } else { 2 };
                        for k in 1..m { let q = x - w / 2.0 + w * k as f64 / m as f64; g.seg(q, y + z + 0.08, q, y + z + f - 0.08); }
                        if tip != 2 { g.seg(x - w / 2.0 + 0.08, y + z + f * 0.68, x + w / 2.0 - 0.08, y + z + f * 0.68); }
                    });
                    if tip == 0 || tip == 1 {
                        g.rett(x - w / 2.0 - 0.15, y + z - 0.12, w + 0.3, 0.12);
                        if p == 1 { g.poli(&[[x - w / 2.0 - 0.2, y + z + f + 0.15], [x, y + z + f + 0.55], [x + w / 2.0 + 0.2, y + z + f + 0.15]], true); }
                        else { g.rett(x - w / 2.0 - 0.12, y + z + f + 0.08, w + 0.24, 0.14); }
                    }
                    if tip == 1 && p > 0 && r.n() < 0.7 {
                        g.stato(|g| {
                            (g.s.wid, g.s.col) = (0.7, 2.0);
                            g.rett(x - w * 0.95, y + 0.02, w * 1.9, 0.12);
                            g.rett(x - w * 0.95, y + 0.14, w * 1.9, 0.95);
                            for k in 1..12 { let q = x - w * 0.95 + w * 1.9 * k as f64 / 12.0; g.seg(q, y + 0.14, q, y + 1.09); }
                        });
                    }
                    if ret > 0.05 && r.n() < 0.3 + ret * 0.4 { g.stato(|g| { (g.s.wid, g.s.col) = (0.4, 2.0); g.tratteggia(x - w / 2.0, y + z + f * (1.0 - 0.45), w, f * 0.45, 0.3 - 0.2 * ret, false); }); }
                });
            }
        }
        if ret > 0.1 {
            self.stato(|g| {
                (g.s.wid, g.s.col) = (0.4, 1.0);
                for k in 1..jr(h0 / 0.42) as usize {
                    let y = k as f64 * 0.42;
                    for i in 0..=ca { let q = i as f64 * b; g.seg(if i > 0 { q - b * 0.13 } else { 0.0 }, y, if i < ca { q + b * 0.13 } else { w }, y); }
                }
            });
        }
        let a = self.ra(5.0, 8.0);
        self.albero_a(-2.6, a);
        let a = self.ra(4.0, 9.0);
        self.albero_a(w + 2.4, a);
        if self.pr(0.6) { let a = self.ra(3.0, 5.0); self.albero_a(-4.2, a); }
        let mut i = 0;
        while i < self.ri(2, 5) { let x = self.ra(-3.0, w + 3.0); self.persona(x, 1.72, 0.0); i += 1; }
        (self.s.o, self.s.od) = (0.65, 0.3);
        let lx = w + 4.6;
        self.livello(lx, 0.0, 0.0);
        for i in (1..=n).step_by(if n > 10 { 2 } else { 1 }) { let y = h0 + (i as f64 - 1.0) * h; self.livello(lx, y, y); }
        for i in 0..ca { self.quota(i as f64 * b, -1.4, (i + 1) as f64 * b, -1.4, None); }
        self.quota(0.0, -2.1, w, -2.1, None);
        [-6.0, lx + 2.0, -2.6, t + [3.0, w * 0.17, 3.4][tet] + 1.0]
    }
    /// pezzo di struttura tagliato
    fn pieno(&mut self, x: f64, y: f64, w: f64, d: f64) {
        self.rett(x, y, w, d);
        if self.p.muri == 1 { self.stato(|g| { g.s.wid = 0.5; let p = g.passo_muri(); g.tratteggia(x, y, w, d, p, false); }); }
        if self.p.muri == 2 { self.stato(|g| { (g.s.vol, g.s.fcol) = (true, Some(0.0)); g.faccia4(x, y, w, d, 0.002, Some(2.0)); }); }
    }
    fn sezione(&mut self) -> Ing {
        let n = self.p.piani.min(9);
        let (h, s, t) = (3.2, 0.35, 0.32);
        let mut ca: Vec<(f64, f64)> = Vec::new();
        let mut w = 0.0;
        for _ in 0..self.ri(3, (jr(n as f64 * 0.6 * self.p.gpro) as i64 + 2).max(3)) { let k = self.ra(3.2, 6.4); ca.push((w, k)); w += k; }
        let tt = n as f64 * h;
        let sc = self.ri(0, ca.len() as i64 - 1) as usize;
        let tet = self.pr(0.5);
        (self.s.o, self.s.od, self.s.col, self.s.wid) = (0.0, 0.4, 0.0, 2.0);
        for x in [-s, w] {
            for i in 0..n {
                let y = i as f64 * h;
                self.pieno(x, y, s, 0.9);
                self.pieno(x, y + 2.4, s, h - 2.4 - t);
                self.stato(|g| { g.s.wid = 0.7; for k in [0.4, 0.6] { g.seg(x + s * k, y + 0.9, x + s * k, y + 2.4); } });
            }
        }
        for i in 0..=n { self.pieno(-s, i as f64 * h - t, w + 2.0 * s, t); }
        for c in &ca[1..] {
            self.pieno(c.0 - 0.4, -1.3, 0.8, 0.98);
            for p in 0..n { if self.pr(0.7) { self.pieno(c.0 - 0.08, p as f64 * h, 0.16, h - t); } }
        }
        for x in [-s - 0.25, w - 0.25] { self.pieno(x, -1.5, 0.95, 1.18); }
        if tet {
            let (m, q) = (w * self.ra(0.35, 0.65), w * 0.18 + 1.0);
            self.poli(&[[-s - 0.6, tt], [m, tt + q], [w + s + 0.6, tt]], false);
            self.poli(&[[-s, tt], [m, tt + q - 0.35], [w + s, tt]], false);
            self.stato(|g| { g.s.wid = 0.8; g.seg(m, tt, m, tt + q - 0.35); g.seg(w * 0.2, tt, m, tt + q * 0.55); g.seg(w * 0.8, tt, m, tt + q * 0.55); });
        } else {
            self.pieno(-s, tt, s, 0.9);
            self.pieno(w, tt, s, 0.9);
            self.stato(|g| { (g.s.wid, g.s.col) = (0.7, 2.0); for i in 0..3 { g.rett(w * (0.2 + i as f64 * 0.22), tt + 0.3, 1.6, 0.9); } });
        }
        (self.s.o, self.s.od) = (0.3, 0.45);
        for p in 0..n {
            for (i, (x, w)) in ca.iter().copied().enumerate() {
                let y = p as f64 * h;
                self.modulo(x + w / 2.0, y + 1.0, 0.0, |g| {
                    if i == sc && p < n - 1 {
                        g.stato(|g| {
                            (g.s.col, g.s.wid) = (2.0, 0.9);
                            let k = 9;
                            let (a, b) = ((w - 1.3) / k as f64, h / 2.0 / k as f64);
                            let mut q = vec![[x + 0.5, y]];
                            for j in 0..k { let j = j as f64; q.push([x + 0.5 + a * j, y + b * (j + 1.0)]); q.push([x + 0.5 + a * (j + 1.0), y + b * (j + 1.0)]); }
                            g.poli(&q, false);
                            let kf = k as f64;
                            let mut q = vec![[x + 0.5 + a * kf, y + h / 2.0]];
                            for j in 0..k { let j = j as f64; q.push([x + 0.5 + a * (kf - j), y + h / 2.0 + b * (j + 1.0)]); q.push([x + 0.5 + a * (kf - j - 1.0), y + h / 2.0 + b * (j + 1.0)]); }
                            g.poli(&q, false);
                            g.seg(x + 0.5, y + 0.95, x + 0.5 + a * kf, y + h / 2.0 + 0.95);
                        });
                        return;
                    }
                    if !g.p.arr { return; }
                    let f = g.rr();
                    g.stato(|g| {
                        (g.s.col, g.s.wid) = (1.0, 0.7);
                        if f < 0.3 { g.rett(x + w * 0.25, y, w * 0.45, 0.42); g.rett(x + w * 0.25, y + 0.42, w * 0.45, 0.16); g.seg(x + w * 0.25, y + 0.42, x + w * 0.25, y + 1.05); }
                        else if f < 0.6 {
                            g.seg(x + w * 0.25, y + 0.75, x + w * 0.7, y + 0.75);
                            g.seg(x + w * 0.28, y, x + w * 0.28, y + 0.75);
                            g.seg(x + w * 0.67, y, x + w * 0.67, y + 0.75);
                            let q = x + w * 0.47;
                            g.seg(q, y + h - t, q, y + 1.9);
                            g.poli(&[[q - 0.25, y + 1.7], [q - 0.1, y + 1.9], [q + 0.1, y + 1.9], [q + 0.25, y + 1.7]], true);
                        } else if f < 0.8 { for j in 0..5 { g.rett(x + w * 0.3, y + j as f64 * 0.45, w * 0.4, 0.45); } } else { g.rett(x + w * 0.4, y, 0.9, 2.1); }
                    });
                    if g.pr(0.35) { g.persona(x + w * 0.85, 1.7, y); }
                });
            }
        }
        (self.s.o, self.s.od) = (0.1, 0.4);
        self.suolo(-6.0, -s - 0.02);
        self.suolo(w + s + 0.02, w + 6.0);
        self.stato(|g| { (g.s.wid, g.s.col) = (0.5, 1.0); let p = 1.0 - 0.6 * g.p.ret; g.tratteggia(-6.0, -2.2, 6.0 - s - 0.6, 1.75, p, true); g.tratteggia(w + s + 0.6, -2.2, 6.0 - s - 0.6, 1.75, p, true); });
        let a = self.ra(4.0, 7.0);
        self.albero_a(-3.6, a);
        if self.pr(0.6) { let a = self.ra(4.0, 8.0); self.albero_a(w + 3.4, a); }
        self.persona(-1.6, 1.72, 0.0);
        (self.s.o, self.s.od) = (0.65, 0.3);
        for i in 0..=n { let y = i as f64 * h; self.livello(w + 6.3, y, y); }
        for (x, k) in &ca { self.quota(*x, -2.9, x + k, -2.9, None); }
        self.quota(-s, -3.6, w + s, -3.6, None);
        for i in 0..n { self.quota(-6.6, i as f64 * h, -6.6, (i + 1) as f64 * h, None); }
        [-7.4, w + 8.4, -4.1, tt + if tet { w * 0.18 + 1.6 } else { 2.0 }]
    }

    // ---------- volumi ----------

    #[allow(clippy::too_many_arguments)]
    fn facciata(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, z0: f64, z1: f64, nb: usize, nf: usize, tip: i64) {
        let l = (x1 - x0).hypot(y1 - y0);
        let (dx, dy) = ((x1 - x0) / l, (y1 - y0) / l);
        let e = l.min(z1 - z0) * 0.004 + 0.0004;
        let p = |s: f64, z: f64| [x0 + dx * s * l + dy * e, y0 + dy * s * l - dx * e, z0 + z * (z1 - z0)];
        let (b, f) = (nb as f64, nf as f64);
        match tip {
            0 => for i in 1..nf { let z = i as f64 / f; self.poli3(&[p(0.0, z), p(1.0, z)], false); },
            1 => for j in 0..nf {
                for i in 0..nb {
                    let (i, j) = (i as f64, j as f64);
                    let (a, c, q, d) = ((i + 0.22) / b, (i + 0.78) / b, (j + 0.25) / f, (j + 0.8) / f);
                    self.poli3(&[p(a, q), p(c, q), p(c, d), p(a, d)], true);
                }
            },
            2 => {
                for i in 1..nb { let s = i as f64 / b; self.poli3(&[p(s, 0.0), p(s, 1.0)], false); }
                for i in (2..nf).step_by(3) { let z = i as f64 / f; self.poli3(&[p(0.0, z), p(1.0, z)], false); }
            }
            _ => for j in 0..nf { let (q, d) = ((j as f64 + 0.3) / f, (j as f64 + 0.75) / f); self.poli3(&[p(0.05, q), p(0.95, q), p(0.95, d), p(0.05, d)], true); },
        }
    }
    /// il palazzo sta dentro un modulo: sull'audio cresce intero
    #[allow(clippy::too_many_arguments)]
    fn palazzo(&mut self, x: f64, y: f64, w: f64, d: f64, h: f64, circuito: bool, det: f64) {
        let s = w.min(d);
        let tip = if circuito { self.ri(0, 3) } else { self.uno(&[0, 1, 1, 2, 3]) };
        let f = self.uno(&[0, 0, 0, 1, 1, 2, 3, 4]);
        let kd = self.p.det;
        let pf = jr(h / s * det * (0.5 + kd)).clamp(2.0, 26.0);
        let nb = |l: f64| jr(l / s * (1.5 + 3.5 * kd)).clamp(1.0, 12.0) as usize;
        let lati = |g: &mut Self, a: f64, b: f64, c: f64, e: f64, z0: f64, z1: f64, n: usize| {
            g.stato(|g| {
                g.s.wid = 0.55;
                if g.s.col == 3.0 { g.s.col = 1.0; }
                g.facciata(a, b, a + c, b, z0, z1, nb(c), n, tip);
                g.facciata(a + c, b, a + c, b + e, z0, z1, nb(e), n, tip);
                g.facciata(a + c, b + e, a, b + e, z0, z1, nb(c), n, tip);
                g.facciata(a, b + e, a, b, z0, z1, nb(e), n, tip);
            });
        };
        if f == 1 {
            let (mut z, mut m) = (0.0, 0.0);
            let k = self.ri(2, 4);
            for i in 0..k {
                let q = h * if i == k - 1 { 1.0 } else { (i + 1) as f64 / k as f64 * self.ra(0.75, 1.0) };
                self.bbox(x + m, y + m, w - 2.0 * m, d - 2.0 * m, z, q);
                lati(self, x + m, y + m, w - 2.0 * m, d - 2.0 * m, z, q, jr(pf * (q - z) / h).max(2.0) as usize);
                z = q;
                m += s * 0.11;
            }
            return;
        }
        if f == 4 && h < s * 2.2 {
            let q = h * 0.65;
            self.bbox(x, y, w, d, 0.0, q);
            lati(self, x, y, w, d, 0.0, q, jr(pf * 0.5).max(1.0) as usize);
            let c = [[x, y, q], [x + w, y, q], [x + w, y + d, q], [x, y + d, q]];
            // il colmo corre sul lato lungo
            let (a, b, k) = if d > w { ([x + w / 2.0, y, h], [x + w / 2.0, y + d, h], [0, 1, 3, 2]) } else { ([x, y + d / 2.0, h], [x + w, y + d / 2.0, h], [0, 3, 1, 2]) };
            let [p, r, t, v] = k.map(|i| c[i]);
            self.poli3(&[p, a, r], false);
            self.poli3(&[t, b, v], false);
            self.faccia(&[p, r, a], None);
            self.faccia(&[t, v, b], None);
            self.faccia(&[p, a, b, t], None);
            self.faccia(&[r, a, b, v], None);
            self.poli3(&[a, b], false);
            return;
        }
        if f == 3 && w.max(d) < s * 1.5 {
            let r = s * 0.48;
            self.tondo(x + w / 2.0, y + d / 2.0, r, 0.0, h, 14);
            self.stato(|g| { g.s.wid = 0.55; for i in 1..pf as usize { g.arcoz(x + w / 2.0, y + d / 2.0, r * 1.004, 0.0, 2.0 * PI, 14, h * i as f64 / pf); } });
            return;
        }
        if f == 2 && s > 0.09 {
            let c = s * 0.3;
            for q in [[x, y, w, c], [x, y + d - c, w, c], [x, y + c, c, d - 2.0 * c], [x + w - c, y + c, c, d - 2.0 * c]] { self.bbox(q[0], q[1], q[2], q[3], 0.0, h); }
            lati(self, x, y, w, d, 0.0, h, pf as usize);
            return;
        }
        self.bbox(x, y, w, d, 0.0, h);
        lati(self, x, y, w, d, 0.0, h, pf as usize);
        self.stato(|g| {
            g.s.wid = 0.7;
            let m = s * 0.08;
            let z = h + 0.0008;
            g.poli3(&[[x + m, y + m, z], [x + w - m, y + m, z], [x + w - m, y + d - m, z], [x + m, y + d - m, z]], true);
            if g.pr(0.6) {
                let a = s * g.ra(0.18, 0.35);
                let (p, q, t) = (g.ra(0.15, 0.5), g.ra(0.15, 0.5), g.ra(0.4, 1.0));
                g.bbox(x + w * p, y + d * q, a, a, h, h + a * t);
            }
            if g.pr(0.12) { g.segh(x + w / 2.0, y + d / 2.0, x + w / 2.0, y + d / 2.0, h, h * 1.35); }
        });
    }
    fn albero3(&mut self, x: f64, y: f64, h: f64) {
        self.stato(|g| {
            (g.s.col, g.s.wid, g.s.vol) = (1.0, 0.55, false);
            g.segh(x, y, x, y, 0.0, h * 0.4);
            let (r, z) = (h * 0.3, h * 0.68);
            g.arcoz(x, y, r, 0.0, 2.0 * PI, 9, z);
            for a in [0.0, PI / 2.0] {
                let p: Vec<V3> = (0..10).map(|i| { let t = i as f64 / 9.0 * 2.0 * PI; [x + t.cos() * a.cos() * r, y + t.cos() * a.sin() * r, z + t.sin() * r * 1.1] }).collect();
                g.poli3(&p, true);
            }
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn taglia(&mut self, lotti: &mut Vec<R4>, x: f64, y: f64, w: f64, d: f64, k: usize) {
        let m = 0.52 - 0.34 * self.p.dens;
        if (w < m && d < m) || (k > 2 && self.pr(0.06)) { lotti.push([x, y, w, d]); return; }
        let f = self.ra(0.35, 0.65);
        let g = 0.05 * if k < 2 { 1.7 } else { 1.0 };
        if w > d {
            self.taglia(lotti, x, y, w * f - g / 2.0, d, k + 1);
            self.taglia(lotti, x + w * f + g / 2.0, y, w * (1.0 - f) - g / 2.0, d, k + 1);
            if k < 3 { self.stato(|g| { (g.s.dash, g.s.wid, g.s.col) = (0.04, 0.6, 3.0); g.segh(x + w * f, y, x + w * f, y + d, 0.001, 0.001); }); }
        } else {
            self.taglia(lotti, x, y, w, d * f - g / 2.0, k + 1);
            self.taglia(lotti, x, y + d * f + g / 2.0, w, d * (1.0 - f) - g / 2.0, k + 1);
            if k < 3 { self.stato(|g| { (g.s.dash, g.s.wid, g.s.col) = (0.04, 0.6, 3.0); g.segh(x, y + d * f, x + w, y + d * f, 0.001, 0.001); }); }
        }
    }
    fn citta(&mut self) {
        let r = 1.75;
        let a = r * (self.p.gpro / 1.6).sqrt();
        let b = r * 0.62;
        (self.s.o, self.s.od, self.s.vol) = (0.0, 0.3, true);
        self.stato(|g| { g.s.fcol = Some(4.0); g.faccia4(-a - 0.1, -b - 0.1, 2.0 * a + 0.2, 2.0 * b + 0.2, -0.002, Some(0.0)); });
        self.rett(-a - 0.1, -b - 0.1, 2.0 * a + 0.2, r * 1.24 + 0.2);
        let mut lotti = Vec::new();
        self.taglia(&mut lotti, -a, -b, 2.0 * a, r * 1.24, 0);
        let (cx, cy) = (self.ra(-0.5, 0.5), self.ra(-0.3, 0.3));
        for [x, y, w, d] in lotti {
            self.stato(|g| { (g.s.col, g.s.wid) = (1.0, 0.7); g.rett(x, y, w, d); });
            (self.s.o, self.s.od) = (0.25, 0.5);
            if self.pr(0.09) {
                self.stato(|g| { (g.s.col, g.s.wid) = (1.0, 0.6); g.giro(x + w / 2.0, y + d / 2.0, w.min(d) * 0.25); g.seg(x, y, x + w, y + d); g.seg(x + w, y, x, y + d); });
                for _ in 0..14 { let (p, q, h) = (x + w * self.rr(), y + d * self.rr(), self.ra(0.04, 0.08)); self.albero3(p, q, h); }
                continue;
            }
            let m = 0.012;
            let nx = jr(w / self.ra(0.1, 0.2)).max(1.0);
            let ny = jr(d / self.ra(0.1, 0.2)).max(1.0);
            for j in 0..ny as usize {
                for i in 0..nx as usize {
                    if nx * ny > 5.0 && self.pr(0.08) { continue; }
                    let (px, py) = (x + m + (w - 2.0 * m) * i as f64 / nx, y + m + (d - 2.0 * m) * j as f64 / ny);
                    let (l, k) = ((w - 2.0 * m) / nx - 0.01, (d - 2.0 * m) / ny - 0.01);
                    let q = (px - cx).hypot((py - cy) * 1.3);
                    let h = (0.05 + 0.62 * (-q * q * 2.6).exp() * self.rr().powf(1.2) + 0.09 * self.rr()) * (0.6 + self.p.piani as f64 / 9.0);
                    self.modulo(px + l / 2.0, py + k / 2.0, 0.0, |g| { (g.s.col, g.s.wid) = (0.0, 1.0); g.palazzo(px, py, l, k, h, false, 3.0); });
                }
            }
        }
    }
    fn edificio(&mut self) {
        let n = self.p.piani;
        let nf = n as f64;
        let h = 0.62 * (0.5 + nf * 0.13).min(2.4);
        let k = self.ri(3, 5);
        (self.s.o, self.s.od, self.s.vol) = (0.15, 0.4, true);
        let mut v = Vec::new();
        for i in 0..k {
            let (w, d) = (1.5 * self.ra(0.32, 0.6), self.ra(0.35, 0.72));
            v.push([self.ra(-0.75, 0.75 - w), self.ra(-0.45, 0.45 - d), w, d, h * if i > 0 { self.ra(0.35, 0.9) } else { 1.0 }]);
        }
        // volumi che si toccano: il piu' alto per primo, con un piccolo scarto contro le facce coincidenti
        for (i, v) in v.into_iter().enumerate() {
            self.modulo(v[0] + v[2] / 2.0, v[1] + v[3] / 2.0, 0.0, |g| {
                let e = i as f64 * 0.0013;
                (g.s.col, g.s.wid) = (0.0, 1.5);
                let [a, b, w, d, z] = [v[0] + e, v[1] + e, v[2], v[3], v[4]];
                let tip = g.ri(0, 3);
                let f = jr(nf * z / h).max(1.0);
                g.bbox(a, b, w, d, 0.0, z);
                for (p, q, r, s, l) in [(a, b, a + w, b, w), (a + w, b, a + w, b + d, d), (a + w, b + d, a, b + d, w), (a, b + d, a, b, d)] {
                    g.stato(|g| { (g.s.wid, g.s.col) = (0.7, 1.0); let nb = jr(l * (5.0 + 10.0 * g.p.det)).max(2.0); g.facciata(p, q, r, s, 0.0, z, nb as usize, f as usize, tip); });
                }
                g.stato(|g| {
                    g.s.wid = 0.8;
                    if tip == 1 { for i in 1..f as usize { let q = z * i as f64 / f; let m = 0.0015; g.poli3(&[[a - m, b - m, q], [a + w + m, b - m, q], [a + w + m, b + d + m, q], [a - m, b + d + m, q]], true); } }
                    let (m, q) = (0.03, z + 0.001);
                    g.poli3(&[[a + m, b + m, q], [a + w - m, b + m, q], [a + w - m, b + d - m, q], [a + m, b + d - m, q]], true);
                    if w > 0.4 { g.bbox(a + w * 0.55, b + d * 0.4, 0.14, 0.12, z, z + 0.07); }
                    if g.pr(0.6) {
                        let u = z / f;
                        for i in 1..f as usize {
                            for j in 0..3 { if g.pr(0.7) { let l = w / 3.0; let q = u * i as f64; g.stato(|g| { (g.s.col, g.s.wid) = (2.0, 0.8); g.bbox(a + l * (j as f64 + 0.15), b - 0.05, l * 0.7, 0.05, q, q + u * 0.32); }); } }
                        }
                    }
                });
            });
        }
        (self.s.o, self.s.od, self.s.vol, self.s.col, self.s.wid) = (0.0, 0.3, true, 0.0, 1.2);
        let (a, b) = if self.fermi { (0.84, 0.54) } else { (1.45, 0.98) };
        self.stato(|g| { g.s.fcol = Some(4.0); g.faccia4(-a, -b, 2.0 * a, 2.0 * b, -0.002, Some(0.0)); });
        self.rett(-a, -b, 2.0 * a, 2.0 * b);
        if self.fermi { return; }
        self.stato(|g| {
            (g.s.col, g.s.wid) = (1.0, 0.5);
            g.rett(-1.0, -0.7, 2.0, 1.4);
            for i in 0..14 { let x = -1.0 + i as f64 * 2.0 / 14.0; g.seg(x, -b, x, -0.7); }
            g.seg(-a, -0.7, a, -0.7);
        });
        for _ in 0..16 {
            let (a, b) = (self.ra(-1.4, 1.4), self.ra(0.72, 0.94));
            let b = b * if self.pr(0.6) { 1.0 } else { -1.0 };
            let h = self.ra(0.1, 0.2);
            self.albero3(a, b, h);
        }
        if self.p.quo {
            (self.s.o, self.s.od, self.s.mode, self.s.col, self.s.wid) = (0.6, 0.3, 0.0, 3.0, 0.7);
            let m = self.m;
            for f in (0..=n).step_by(if n > 8 { 2 } else { 1 }) {
                let z = h * f as f64 / nf;
                self.segh(1.12, -0.72, 1.24, -0.72, z, z);
                // la scritta sta in piedi
                self.m = Rif { x: m.x, y: m.h, h: m.d(0.0, -1.0, 0.0), o: m.p(0.0, -0.72, 0.0) };
                self.testo(&format!("+{:.2}", f as f64 * 3.2), 1.26, z - 0.012, 0.036, 0.0);
                self.m = m;
            }
            self.segh(1.12, -0.72, 1.12, -0.72, 0.0, h);
            self.stato(|g| {
                g.s.dash = 0.05;
                for i in 0..4 { let a = -0.9 + i as f64 * 0.6; g.seg(a, -1.15, a, 1.1); g.stato(|g| { g.s.dash = 0.0; g.giro(a, -1.22, 0.06); g.testo(&(i + 1).to_string(), a, -1.25, 0.05, 0.5); }); }
            });
        }
    }
    /// piani sfilati uno sopra l'altro, con i muri tagliati
    fn esploso(&mut self) {
        let n = self.p.piani.min(8);
        let nf = n as f64;
        self.s.vol = true;
        self.d3 = true;
        let (stanze, stile) = (self.p.stanze, self.p.stile);
        let st = if stile == 3 { 1 } else if stile > 0 { stile } else { self.uno(&[1, 1, 2]) };
        let pl = self.progetta(stanze, st);
        let k = (2.5 / pl.w).min(1.7 / pl.h);
        self.entro(-pl.w * k / 2.0, -pl.h * k / 2.0, k, |g| {
            for f in 0..n {
                let altra = if f > 0 && f < n - 1 && g.pr(0.75) || f == 0 { None } else { Some(g.progetta(stanze, if stile == 3 { 1 } else { stile.max(1) })) };
                let p = altra.as_ref().unwrap_or(&pl);
                (g.s.lev, g.s.o, g.s.od, g.s.col, g.s.wid) = (f as f64 - (nf - 1.0) / 2.0, f as f64 / nf * 0.45, 0.35, 0.0, 1.3);
                g.boxl(-0.2, -0.2, pl.w + 0.4, pl.h + 0.4, -0.3, 0.0, 2);
                let h = 1.5;
                for b in &p.b {
                    g.segh(b[0], b[1], b[2], b[3], h, h);
                    g.muro(b[0], b[1], b[2], b[3], 0.0, h);
                    g.segh(b[0], b[1], b[0], b[1], 0.0, h);
                    g.segh(b[2], b[3], b[2], b[3], 0.0, h);
                }
                for c in &p.c { g.faccia4(c[0], c[1], c[2], c[3], h, Some(2.0)); }
                for b in &p.dav.0 { g.stato(|g| { g.s.wid = 0.7; g.segh(b[0], b[1], b[2], b[3], 0.75, 0.75); g.muro(b[0], b[1], b[2], b[3], 0.0, 0.75); }); }
                for c in &p.dav.1 { g.faccia4(c[0], c[1], c[2], c[3], 0.75, None); }
                if g.p.arr { for r in &p.r { g.arreda(r); } }
            }
            g.stato(|g| {
                (g.s.lev, g.s.levb, g.s.col, g.s.wid, g.s.dash, g.s.vol, g.s.o, g.s.od) = (-(nf - 1.0) / 2.0, Some((nf - 1.0) / 2.0), 3.0, 0.6, 0.35, false, 0.5, 0.3);
                for (a, b) in [(-0.2, -0.2), (pl.w + 0.2, -0.2), (pl.w + 0.2, pl.h + 0.2), (-0.2, pl.h + 0.2)] { let w = [g.m.p(a, b, 0.0), g.m.p(a, b, 0.02)]; g.traccia(&w, false, 1.0); }
            });
        });
        self.d3 = false;
    }
    fn pianta(&mut self) -> Ing {
        let st = if self.p.stile > 0 { self.p.stile } else { self.uno(&[1, 1, 1, 2, 3]) };
        if st == 3 { self.rotonda(); return [-11.8, 11.8, -11.4, 12.0]; }
        let pl = self.progetta(self.p.stanze, st);
        (self.s.o, self.s.od) = (0.0, 0.4);
        self.pianta_piana(&pl);
        self.cornice(&pl);
        (self.s.o, self.s.od) = (0.6, 0.3);
        let mut i = 0;
        while i < self.ri(2, 6) { if self.rr() < 0.5 { let (x, r) = (self.ra(0.0, pl.w), self.ra(0.5, 0.9)); self.albero_p(x, -2.7, r); } i += 1; }
        [-2.0, pl.w + 2.0, -2.1, pl.h + 1.9]
    }
    /// misura prima, disegna poi: cosi' ogni tavola riempie il foglio
    fn sul_foglio(&mut self, f: fn(&mut Self) -> Ing, w: f64, h: f64, x: f64, y: f64) {
        let sd = (self.rr() * 1e9).floor() as u32;
        let mut prova = Dis { q: Disegno::default(), id: 1.0, s: ST0, m: PIANO, fermi: false, d3: false, r: Caso32(sd), p: self.p };
        let b = f(&mut prova);
        let r = std::mem::replace(&mut self.r, Caso32(sd));
        let k = (w / (b[1] - b[0])).min(h / (b[3] - b[2]));
        self.entro(x - (b[0] + b[1]) / 2.0 * k, y - (b[2] + b[3]) / 2.0 * k, k, f);
        self.r = r;
    }
    fn titolo(&mut self, t: &str, x: f64, y: f64) {
        self.stato(|g| { (g.s.col, g.s.wid, g.s.o, g.s.od) = (3.0, 0.9, 0.6, 0.3); g.testo(t, x, y, 0.032, 0.5); g.seg(x - 0.2, y - 0.015, x + 0.2, y - 0.015); });
    }
    fn tavola(&mut self) {
        let (w, h) = (3.3, 1.98);
        (self.s.col, self.s.wid, self.s.o, self.s.od) = (3.0, 1.6, 0.0, 0.25);
        self.rett(-w / 2.0, -h / 2.0, w, h);
        self.stato(|g| { g.s.wid = 0.7; g.rett(-w / 2.0 + 0.04, -h / 2.0 + 0.04, w - 0.08, h - 0.08); });
        let (cx, cy) = (w / 2.0 - 0.72, -h / 2.0 + 0.04);
        self.rett(cx, cy, 0.68, 0.36);
        self.stato(|g| { g.s.wid = 0.8; for y in [0.09, 0.18, 0.27] { g.seg(cx, cy + y, cx + 0.68, cy + y); } g.seg(cx + 0.42, cy, cx + 0.42, cy + 0.18); });
        self.stato(|g| {
            g.s.wid = 0.8;
            let t = format!("PROGETTO {}", g.ri(100, 999));
            g.testo(&t, cx + 0.02, cy + 0.295, 0.035, 0.0);
            g.testo("PIANTA PROSPETTO SEZIONE", cx + 0.02, cy + 0.21, 0.022, 0.0);
            let t = format!("SCALA 1:{}", g.uno(&[50, 100, 200]));
            g.testo(&t, cx + 0.02, cy + 0.12, 0.026, 0.0);
            let t = format!("TAV {}", g.ri(1, 24));
            g.testo(&t, cx + 0.45, cy + 0.115, 0.036, 0.0);
            let t = format!("DATA {}.{}", g.ri(10, 28), g.ri(10, 12));
            g.testo(&t, cx + 0.02, cy + 0.03, 0.024, 0.0);
            let t = format!("REV {}", g.uno(&['A', 'B', 'C']));
            g.testo(&t, cx + 0.45, cy + 0.03, 0.026, 0.0);
        });
        (self.s.col, self.s.wid) = (0.0, 1.0);
        let p0 = self.p;
        self.p.stanze = p0.stanze.min(12);
        self.p.piani = p0.piani.min(6);
        self.sul_foglio(Self::pianta, 1.55, 0.98, -0.8, 0.4);
        self.titolo("PIANTA", -0.8, -0.14);
        self.sul_foglio(Self::prospetto, 1.5, 0.68, -0.83, -0.53);
        self.titolo("PROSPETTO", -0.83, -0.93);
        self.sul_foglio(Self::sezione, 1.35, 0.72, 0.8, 0.52);
        self.titolo("SEZIONE A-A", 0.8, 0.1);
        // il modello sta in piedi sul foglio, gia' in assonometria
        let m = self.m;
        let ((sa, ca), (st, ct), k) = ((PI / 4.0).sin_cos(), 0.6155f64.sin_cos(), 0.34);
        self.fermi = true;
        self.m = Rif { x: m.d(ca * k, sa * k * st, -sa * k * ct), y: m.d(-sa * k, ca * k * st, -ca * k * ct), h: m.d(0.0, k * ct, k * st), o: m.p(0.36, -0.31, 0.75) };
        self.p.quo = false;
        self.edificio();
        self.p.quo = p0.quo;
        self.m = m;
        self.fermi = false;
        self.titolo("ASSONOMETRIA", 0.36, -0.925);
        self.p = p0;
    }
}

/// unione di rettangoli meno le aperture: griglia delle coordinate, pieno o vuoto, poi solo i bordi e le strisce piene
fn unione(mm: &[R4], aa: &[R4]) -> (Vec<R4>, Vec<R4>) {
    let fila = |a: usize| { let mut v: Vec<f64> = mm.iter().chain(aa).flat_map(|m| [fix(m[a], 3), fix(m[a + 2], 3)]).collect(); v.sort_by(f64::total_cmp); v.dedup(); v };
    let (xs, ys) = (fila(0), fila(1));
    if xs.is_empty() { return Default::default(); }
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    let dentro = |l: &[R4], x: f64, y: f64| l.iter().any(|m| x > m[0] && x < m[2] && y > m[1] && y < m[3]);
    let s: Vec<Vec<bool>> = (0..nx).map(|i| (0..ny).map(|j| { let (x, y) = ((xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0); dentro(mm, x, y) && !dentro(aa, x, y) }).collect()).collect();
    let g = |i: isize, j: isize| (i >= 0 && j >= 0 && (i as usize) < nx && (j as usize) < ny && s[i as usize][j as usize]) as i32;
    let (mut b, mut c) = (Vec::new(), Vec::new());
    for i in 0..=nx {
        let (mut a, mut k) = (0, 0);
        for j in 0..=ny {
            let d = if j < ny { g(i as isize, j as isize) - g(i as isize - 1, j as isize) } else { 0 };
            if d != k { if k != 0 { b.push([xs[i], ys[a], xs[i], ys[j]]); } a = j; k = d; }
        }
    }
    for j in 0..=ny {
        let (mut a, mut k) = (0, 0);
        for i in 0..=nx {
            let d = if i < nx { g(i as isize, j as isize) - g(i as isize, j as isize - 1) } else { 0 };
            if d != k { if k != 0 { b.push([xs[a], ys[j], xs[i], ys[j]]); } a = i; k = d; }
        }
    }
    for j in 0..ny {
        let mut i = 0;
        while i < nx {
            if s[i][j] { let mut k = i; while k < nx && s[k][j] { k += 1; } c.push([xs[i], ys[j], xs[k] - xs[i], ys[j + 1] - ys[j]]); i = k; }
            i += 1;
        }
    }
    (b, c)
}

// ---------- circuiti: componenti sulla griglia, poi sbroglio con ricerca del percorso su due facce ----------

#[derive(Clone, Copy)]
struct Pin { x: i64, y: i64, dx: i64, dy: i64, id: i16, tht: bool, lib: bool, co: i32 }
type Corpo = (&'static str, f64, f64, f64, f64, f64);
struct Scheda {
    tipo: usize,
    nx: i64, ny: i64,
    u: f64,
    occ: [Vec<i16>; 2],
    pos: Vec<bool>,
    sotto: f64, sopra: f64, comp: f64,
    pin: Vec<Pin>,
    gruppi: Vec<Vec<usize>>,
    corpi: Vec<Corpo>,
    sigle: [u32; 7],
    ico: i32,
    rete: f64,
    // ricerca del percorso
    g: Vec<f32>, da: Vec<i32>, visto: Vec<i32>, hk: Vec<f32>, hv: Vec<i32>, volta: i32, fatica: usize,
}
const DX: [i64; 8] = [1, 1, 0, -1, -1, -1, 0, 1];
const DY: [i64; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
impl Scheda {
    fn i(&self, x: i64, y: i64) -> usize { (y * self.nx + x) as usize }
    fn ok(&self, x: i64, y: i64) -> bool { x > 1 && y > 1 && x < self.nx - 2 && y < self.ny - 2 }
    fn px(&self, i: f64) -> f64 { (i - (self.nx as f64 - 1.0) / 2.0) * self.u }
    fn py(&self, j: f64) -> f64 { (j - (self.ny as f64 - 1.0) / 2.0) * self.u }
    fn occupa(&mut self, x: i64, y: i64) { let i = self.i(x, y); if let Some(p) = self.pos.get_mut(i) { *p = true; } }
    fn segna(&mut self, x: i64, y: i64, r: i64, v: i16, due: bool) {
        for j in y - r..=y + r { for i in x - r..=x + r { if i >= 0 && j >= 0 && i < self.nx && j < self.ny { let q = self.i(i, j); for f in 0..=due as usize { if self.occ[f][q] == 0 { self.occ[f][q] = v; } } } } }
    }
    fn posa(&mut self, d: &mut Dis, w: i64, h: i64, m: i64, t: usize) -> Option<(i64, i64)> {
        for _ in 0..t {
            let (x, y) = (d.ri(3, self.nx - w - 4), d.ri(3, self.ny - h - 4));
            if x < 3 || y < 3 { return None; }
            if (y - m..y + h + m).any(|j| (x - m..x + w + m).any(|i| self.pos[self.i(i.clamp(0, self.nx - 1), j.clamp(0, self.ny - 1))])) { continue; }
            for j in y..y + h { for i in x..x + w { self.occupa(i, j); } }
            self.ico += 1;
            return Some((x, y));
        }
        None
    }
    #[allow(clippy::too_many_arguments)]
    fn pin(&mut self, d: &mut Dis, x: i64, y: i64, dx: i64, dy: i64, sx: f64, sy: f64, fo: f64, foro: f64) -> usize {
        let id = self.pin.len() as i16 + 2;
        let tht = foro > 0.0;
        self.pin.push(Pin { x, y, dx, dy, id, tht, lib: true, co: self.ico });
        self.segna(x, y, 0, id, tht);
        for a in 1..=(sx.max(sy) / 2.0).floor() as i64 { for s in [-1, 1] { if sx > sy { self.segna(x + a * s, y, 0, id, tht); } else { self.segna(x, y + a * s, 0, id, tht); } } }
        let (px, py, u, lev) = (self.px(x as f64), self.py(y as f64), self.u, if tht && self.tipo == 2 { 1.0 } else { self.sopra });
        d.stato(|g| { (g.s.lev, g.s.col, g.s.mode, g.s.modu) = (lev, 2.0, 0.0, id as f64); g.piaz(px, py, sx * u * 0.5, sy * u * 0.5, fo, foro, 0.004); });
        self.pin.len() - 1
    }
    fn nome(&mut self, d: &mut Dis, k: char, x: i64, y: i64, h: i64) {
        let i = "URCLJYD".find(k).unwrap();
        self.sigle[i] += 1;
        let s = format!("{k}{}", self.sigle[i]);
        let (px, py, u, lev) = (self.px(x as f64), self.py((y + h) as f64), self.u, if self.comp > 0.0 { 1.0 } else { 0.0 });
        d.stato(|g| { (g.s.col, g.s.wid, g.s.lev) = (3.0, 0.7, lev); g.testoz(&s, px - 0.5 * u, py + 0.6 * u, u * 2.1, 0.0, 0.005, false); });
    }
    /// percorso: otto direzioni, le curve costano, le diagonali non si incrociano
    fn strada(&mut self, l: usize, s: usize, t: usize, a: i16, b: i16, lim: usize) -> Option<Vec<usize>> {
        self.volta += 1;
        let nx = self.nx;
        let (tx, ty) = (t as i64 % nx, t as i64 / nx);
        let eu = |q: i64| { let (x, y) = ((q % nx - tx).abs() as f64, (q / nx - ty).abs() as f64); x.max(y) + 0.414 * x.min(y) };
        let mut n = 0usize;
        fn push(hk: &mut [f32], hv: &mut [i32], n: &mut usize, k: f64, v: i32) {
            if *n > 59990 { return; }
            let mut i = *n;
            *n += 1;
            while i > 0 && hk[(i - 1) >> 1] as f64 > k { hk[i] = hk[(i - 1) >> 1]; hv[i] = hv[(i - 1) >> 1]; i = (i - 1) >> 1; }
            hk[i] = k as f32;
            hv[i] = v;
        }
        self.g[s] = 0.0;
        self.da[s] = -1;
        self.visto[s] = self.volta;
        push(&mut self.hk, &mut self.hv, &mut n, eu(s as i64), s as i32);
        let mut e = 0;
        while n > 0 && e < lim {
            e += 1;
            self.fatica += 1;
            let q = self.hv[0] as i64;
            n -= 1;
            let (k, v) = (self.hk[n], self.hv[n]);
            let mut i = 0;
            loop {
                let mut c = 2 * i + 1;
                if c >= n { break; }
                if c + 1 < n && self.hk[c + 1] < self.hk[c] { c += 1; }
                if self.hk[c] >= k { break; }
                self.hk[i] = self.hk[c];
                self.hv[i] = self.hv[c];
                i = c;
            }
            self.hk[i] = k;
            self.hv[i] = v;
            if q == t as i64 {
                let mut p = Vec::new();
                let mut c = t as i32;
                while c >= 0 { p.push(c as usize); c = self.da[c as usize]; }
                p.reverse();
                return Some(p);
            }
            let (x, y, pa) = (q % nx, q / nx, self.da[q as usize] as i64);
            let (px, py) = if pa < 0 { (0, 0) } else { (x - pa % nx, y - pa / nx) };
            for d in 0..8 {
                let (x1, y1) = (x + DX[d], y + DY[d]);
                let z = y1 * nx + x1;
                if !self.ok(x1, y1) && z != t as i64 { continue; }
                let z = z as usize;
                let o = &self.occ[l];
                if o[z] != 0 && o[z] != a && o[z] != b { continue; }
                let pieno = |x: i64, y: i64| o.get((y * nx + x) as usize).is_some_and(|v| *v != 0);
                if d & 1 == 1 && pieno(x1, y) && pieno(x, y1) { continue; }
                let cu = if pa < 0 || (DX[d] == px && DY[d] == py) { 0.0 } else if DX[d] * px + DY[d] * py > 0 { 0.35 } else { 1.6 };
                let g = self.g[q as usize] as f64 + if d & 1 == 1 { 1.414 } else { 1.0 } + cu;
                if self.visto[z] != self.volta || g < self.g[z] as f64 - 1e-4 {
                    self.g[z] = g as f32;
                    self.da[z] = q as i32;
                    self.visto[z] = self.volta;
                    push(&mut self.hk, &mut self.hv, &mut n, g + eu(z as i64) * 1.02, z as i32);
                }
            }
        }
        None
    }
    fn stendi(&mut self, d: &mut Dis, p: &[usize], l: usize, w: f64) {
        for q in p { if self.occ[l][*q] == 0 { self.occ[l][*q] = 1; } }
        let v: Vec<[f64; 2]> = (0..p.len()).filter(|i| *i == 0 || *i == p.len() - 1 || p[*i] as i64 - p[i - 1] as i64 != p[i + 1] as i64 - p[*i] as i64)
            .map(|i| [self.px((p[i] as i64 % self.nx) as f64), self.py((p[i] as i64 / self.nx) as f64)]).collect();
        let (lev, rete, u) = (if l == 1 { self.sotto } else { self.sopra }, self.rete, self.u);
        d.stato(|g| { (g.s.col, g.s.lev, g.s.modu) = (l as f64, lev, rete); g.nastro(&v, w * u, if l == 1 { 0.0012 } else { 0.0024 }); });
    }
    fn via(&mut self, d: &mut Dis, q: usize) {
        let (x, y) = (self.px((q as i64 % self.nx) as f64), self.py((q as i64 / self.nx) as f64));
        self.occ[0][q] = 1;
        self.occ[1][q] = 1;
        let (sopra, sotto, rete, r, strati) = (self.sopra, self.sotto, self.rete, 0.72 * self.u, self.tipo == 2);
        d.stato(|g| {
            (g.s.col, g.s.lev, g.s.modu) = (2.0, sopra, rete);
            g.piaz(x, y, r, r, 0.0, 0.5, 0.004);
            if strati {
                g.s.lev = sotto;
                g.piaz(x, y, r, r, 0.0, 0.5, 0.004);
                (g.s.levb, g.s.wid, g.s.col) = (Some(sopra), 0.5, 3.0);
                g.spillo(x, y);
            }
        });
    }
    fn esci(&self, d: &mut Dis, p: usize) -> Option<usize> {
        let p = self.pin[p];
        let (mut x, mut y) = (p.x, p.y);
        for k in 1..14 {
            x += p.dx;
            y += p.dy;
            if !self.ok(x, y) { return None; }
            let q = self.i(x, y);
            if self.occ[0][q] != 0 && self.occ[0][q] != p.id { return None; }
            if k > 1 && self.occ[1][q] == 0 && self.occ[0][q] == 0 && d.pr(0.75) { return Some(q); }
        }
        None
    }
    fn collega(&mut self, d: &mut Dis, a: usize, b: usize, w: f64, lm: usize) -> bool {
        self.rete += 1.0;
        let (pa, pb) = (self.pin[a], self.pin[b]);
        let (s, t) = (self.i(pa.x, pa.y), self.i(pb.x, pb.y));
        if let Some(p) = self.strada(0, s, t, pa.id, pb.id, lm) {
            self.stendi(d, &p, 0, w);
        } else {
            let v1 = if pa.tht { Some(s) } else { self.esci(d, a) };
            let v2 = if pb.tht { Some(t) } else { self.esci(d, b) };
            let (Some(v1), Some(v2)) = (v1, v2) else { return false };
            if v1 == v2 { return false; }
            let Some(p) = self.strada(1, v1, v2, pa.id, pb.id, lm) else { return false };
            for (o, v, q) in [(s, v1, pa.id), (t, v2, pb.id)] {
                if o != v { if let Some(m) = self.strada(0, o, v, q, q, 900) { self.stendi(d, &m, 0, w); } self.via(d, v); }
            }
            self.stendi(d, &p, 1, w);
        }
        self.pin[a].lib = false;
        self.pin[b].lib = false;
        true
    }
    fn stanca(&self) -> bool { self.fatica > FATICA }
}

impl Dis {
    /// tratto fra due strati della scheda, fermo sul posto
    fn spillo(&mut self, x: f64, y: f64) { let a = self.m.p(x, y, 0.0); self.traccia(&[a, [a[0], a[1] + 1e-4, a[2]]], false, 1.0); }

    fn circuito(&mut self, tipo: usize) {
        let d3 = tipo == 1 || tipo == 3;
        let gpro = self.p.gpro;
        let w = (1.95 * (gpro / 1.6).sqrt() * 1.6).min(3.5);
        let h = w / gpro;
        let ny = jr((74.0 + 100.0 * self.p.dens) * (1.6 / gpro).sqrt()) as i64;
        let u = h / ny as f64;
        let nx = ((w / u).floor() as i64).max(20);
        let n = (nx * ny) as usize;
        let strati = tipo == 2;
        let mut b = Scheda {
            tipo, nx, ny, u, occ: [vec![0; n], vec![0; n]], pos: vec![false; n], sotto: if strati { -1.0 } else { 0.0 }, sopra: if strati { 1.0 } else { 0.0 }, comp: if strati { 2.0 } else { 0.0 },
            pin: Vec::new(), gruppi: Vec::new(), corpi: Vec::new(), sigle: [0; 7], ico: 0, rete: 1.0, g: vec![0.0; n], da: vec![0; n], visto: vec![0; n], hk: vec![0.0; 60000], hv: vec![0; 60000], volta: 0, fatica: 0,
        };
        let sopra = b.sopra;
        (self.s.o, self.s.od) = (0.02, 0.3);
        // fori di fissaggio
        for (x, y) in [(4, 4), (nx - 5, 4), (4, ny - 5), (nx - 5, ny - 5)] {
            for j in -3..4 { for i in -3..4 { let q = b.i((x + i).clamp(0, nx - 1), (y + j).clamp(0, ny - 1)); b.pos[q] = true; b.occ[0][q] = 1; b.occ[1][q] = 1; } }
            let (px, py) = (b.px(x as f64), b.py(y as f64));
            self.stato(|g| { (g.s.lev, g.s.col) = (sopra, 2.0); g.piaz(px, py, 2.6 * u, 2.6 * u, 0.0, 0.58, 0.004); });
        }
        // connettore a pettine e USB sul bordo
        if self.pr(0.75) {
            let k = self.ri(8, (nx / 4).min(26));
            let x0 = self.ri(8, (nx - k * 2 - 10).max(9));
            b.ico += 1;
            let mut g = Vec::new();
            for i in 0..k { let x = x0 + i * 2; g.push(b.pin(self, x, 3, 0, 1, 1.2, 4.6, 1.0, 0.0)); for j in 0..6 { b.occupa(x, j); b.occupa((x + 1).min(nx - 1), j); } }
            b.gruppi.push(g);
            b.sigle[4] += 1;
        }
        if self.pr(0.7) {
            let y0 = self.ri(9, (ny - 20).max(10));
            b.ico += 1;
            let g = (0..5).map(|i| b.pin(self, 7, y0 + i * 2, 1, 0, 3.0, 1.0, 1.0, 0.0)).collect();
            for j in y0 - 3..y0 + 12 { for i in 0..9 { if j < ny { b.occupa(i, j); } } }
            b.gruppi.push(g);
            b.corpi.push(("usb", -1.0, (y0 - 2) as f64, 7.0, 12.0, 0.05));
            b.nome(self, 'J', 1, y0 - 2, 12);
        }
        // chip grandi
        for c in 0..self.p.nic {
            let t = if c == 0 { self.uno(&[0, 0, 1]) } else { self.uno(&[0, 0, 1, 2, 2, 3]) };
            match t {
                0 => {
                    let np = self.ri(if c > 0 { 6 } else { 10 }, (if c > 0 { 14 } else { 24 }).min(ny / 5).max(8));
                    let s = np * 2 + 5;
                    let Some((x, y)) = b.posa(self, s, s, 3, 50) else { continue };
                    let e = np * 2 - 1;
                    for (l, (dx, dy)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
                        let g = (0..np).map(|i| {
                            let v = if l < 2 { i * 2 } else { e - 1 - i * 2 };
                            let px = match dx { 0 => x + 3 + v, 1 => x + s - 2, _ => x + 1 };
                            let py = match dy { 0 => y + 3 + v, 1 => y + s - 2, _ => y + 1 };
                            b.pin(self, px, py, dx, dy, if dx != 0 { 2.4 } else { 0.95 }, if dx != 0 { 0.95 } else { 2.4 }, 1.0, 0.0)
                        }).collect();
                        b.gruppi.push(g);
                    }
                    if d3 { b.segna(x + (s >> 1), y + (s >> 1), np - 1, 1, false); }
                    b.corpi.push(("qfp", (x + 3) as f64, (y + 3) as f64, (s - 6) as f64, (s - 6) as f64, 0.05));
                    b.nome(self, 'U', x, y, s);
                }
                1 => {
                    let np = self.ri(if c > 0 { 6 } else { 9 }, (ny / 6).min(15));
                    let s = np * 2 + 2;
                    let Some((x, y)) = b.posa(self, s, s, 3, 50) else { continue };
                    let mut l: [Vec<usize>; 4] = Default::default();
                    for j in 0..np {
                        for i in 0..np {
                            if i > 2 && j > 2 && i < np - 3 && j < np - 3 && (i + j) % 2 == 1 { continue; }
                            let m = [j, np - 1 - i, np - 1 - j, i];
                            let k = m.iter().position(|v| v == m.iter().min().unwrap()).unwrap();
                            let p = b.pin(self, x + 1 + i * 2, y + 1 + j * 2, [0, 1, 0, -1][k], [-1, 0, 1, 0][k], 1.25, 1.25, 0.0, 0.0);
                            if m[k] < 2 { l[k].push(p); }
                        }
                    }
                    b.gruppi.extend(l);
                    b.corpi.push(("bga", x as f64, y as f64, (s - 1) as f64, (s - 1) as f64, 0.055));
                    b.nome(self, 'U', x, y, s);
                }
                2 => {
                    let np = self.ri(4, 12);
                    let ver = self.pr(0.5);
                    let a = np * 2 + 1;
                    let l = self.ri(9, 13);
                    let (w, h) = if ver { (l, a) } else { (a, l) };
                    let Some((x, y)) = b.posa(self, w, h, 2, 50) else { continue };
                    for s in [false, true] {
                        let dd = if s { 1 } else { -1 };
                        let g = (0..np).map(|i| {
                            let v = 1 + i * 2;
                            if ver { b.pin(self, if s { x + l - 2 } else { x + 1 }, y + v, dd, 0, 2.4, 0.95, 1.0, 0.0) } else { b.pin(self, x + v, if s { y + l - 2 } else { y + 1 }, 0, dd, 0.95, 2.4, 1.0, 0.0) }
                        }).collect();
                        b.gruppi.push(g);
                    }
                    let (x1, y1, w1, h1) = if ver { (x + 3, y, l - 6, a) } else { (x, y + 3, a, l - 6) };
                    b.corpi.push(("so", x1 as f64, y1 as f64, w1 as f64, h1 as f64, 0.045));
                    b.nome(self, 'U', x, y, h);
                }
                _ => {
                    let k = self.ri(5, 14);
                    let Some((x, y)) = b.posa(self, k * 3 + 1, 7, 2, 50) else { continue };
                    for s in 0..2 { let g = (0..k).map(|i| b.pin(self, x + 2 + i * 3, y + 2 + s * 3, 0, if s > 0 { 1 } else { -1 }, 2.0, 2.0, if i > 0 || s > 0 { 0.0 } else { 1.0 }, 0.45)).collect(); b.gruppi.push(g); }
                    b.corpi.push(("pin", x as f64, y as f64, (k * 3 + 1) as f64, 7.0, 0.09));
                    b.nome(self, 'J', x, y, 7);
                }
            }
        }
        // componenti piccoli, a gruppi ordinati come nelle schede vere
        let (mut c, mut t) = (0, 0);
        while c < self.p.pas && t < self.p.pas * 3 {
            t += 1;
            let k = self.uno(&["R", "R", "C", "C", "C", "D", "L", "E", "E", "Y"]);
            let ver = self.pr(0.5);
            if k == "E" || k == "L" {
                let (el, r) = (k == "E", self.ri(3, if k == "L" { 5 } else { 6 }));
                let Some((x0, y0)) = b.posa(self, r * 2 + 1, r * 2 + 1, 1, 50) else { continue };
                let (x, y, e, foro) = (x0 + r, y0 + r, (r - 2).max(1), if el { 0.4 } else { 0.0 });
                for s in [-1, 1] { let p = b.pin(self, x + e * s, y, s, 0, 2.0, 2.0, 0.0, foro); b.gruppi.push(vec![p]); }
                b.corpi.push((if el { "ele" } else { "ind" }, x0 as f64, y0 as f64, (r * 2) as f64, (r * 2) as f64, if el { 0.045 + r as f64 * 0.009 } else { 0.035 }));
                b.nome(self, if el { 'C' } else { 'L' }, x0, y0, r * 2);
                c += 1;
                continue;
            }
            let y_ = k == "Y";
            let m = if y_ || k == "D" { 1 } else { self.ri(1, 6) };
            let (l1, l2) = if y_ { (9, 5) } else { (5, 3) };
            let Some((x0, y0)) = b.posa(self, if ver { l2 * m } else { l1 }, if ver { l1 } else { l2 * m }, 1, 50) else { continue };
            let mut g: [Vec<usize>; 2] = Default::default();
            for i in 0..m {
                let o = i * l2 + (l2 >> 1);
                let (x, y) = if ver { (x0 + o, y0) } else { (x0, y0 + o) };
                if ver { g[0].push(b.pin(self, x, y + 1, 0, -1, 1.7, 1.5, 1.0, 0.0)); g[1].push(b.pin(self, x, y + l1 - 2, 0, 1, 1.7, 1.5, 1.0, 0.0)); }
                else { g[0].push(b.pin(self, x + 1, y, -1, 0, 1.5, 1.7, 1.0, 0.0)); g[1].push(b.pin(self, x + l1 - 2, y, 1, 0, 1.5, 1.7, 1.0, 0.0)); }
                let (xf, yf, lu) = (x as f64, y as f64, l1 as f64 - 2.4);
                let al = if y_ { 0.05 } else { 0.022 };
                b.corpi.push(if ver { (k, xf - 0.9, yf + 0.7, 1.8, lu, al) } else { (k, xf + 0.7, yf - 0.9, lu, 1.8, al) });
                if i == m - 1 { if ver { b.nome(self, k.chars().next().unwrap(), x0, y0, l1); } else { b.nome(self, k.chars().next().unwrap(), x0, y0 + 1, l2 * m); } }
                c += 1;
            }
            b.gruppi.extend(g);
        }
        self.sbroglia(&mut b);
        let (o0, o1) = (|b: &Scheda, q: usize| b.occ[0][q] != 0, |b: &Scheda, q: usize| b.occ[1][q] != 0);
        // serpentine di taratura e fori di massa
        for _ in 0..self.ri(1, 4) {
            let k = self.ri(5, 12);
            let Some((x, y)) = b.posa(self, k * 2 + 2, 8, 1, 30) else { continue };
            if (0..8).any(|j| (0..k * 2 + 1).any(|i| o0(&b, b.i(x + i, y + j)))) { continue; }
            let p: Vec<[f64; 2]> = (0..k).flat_map(|i| { let s = i % 2; let q = b.px((x + i * 2) as f64); [[q, b.py((y + 7 * s) as f64)], [q, b.py((y + 7 - 7 * s) as f64)]] }).collect();
            b.rete += 1.0;
            for j in 0..8 { for i in 0..k * 2 { let q = b.i(x + i, y + j); b.occ[0][q] = 1; } }
            let rete = b.rete;
            self.stato(|g| { (g.s.col, g.s.lev, g.s.modu) = (0.0, sopra, rete); g.nastro(&p, 0.5 * u, 0.0024); });
        }
        let mut k = 0.0;
        while k < n as f64 * 0.004 {
            k += 1.0;
            let (x, y) = (self.ri(3, nx - 4), self.ri(3, ny - 4));
            let libero = !(-1..2).any(|j| (-1..2).any(|i| { let q = b.i(x + i, y + j); o0(&b, q) || o1(&b, q) }));
            let q = b.i(x, y);
            if libero && !b.pos[q] { b.via(self, q); }
        }
        // massa: retino nelle zone libere
        if self.p.pour > 0.01 {
            (self.s.o, self.s.od) = (0.5, 0.4);
            let lb = |x: i64, y: i64| (-1..2).all(|j| (-1..2).all(|i| b.ok(x + i, y + j) && b.occ[0][b.i(x + i, y + j)] == 0));
            let ps = jr(5.0 - 3.0 * self.p.pour) as usize;
            self.stato(|g| {
                (g.s.col, g.s.wid, g.s.lev) = (1.0, 0.5, sopra);
                for k in (0..nx + ny).step_by(ps) {
                    let mut a = -1;
                    for y in 0..=ny {
                        let x = k - y;
                        let v = y < ny && x >= 0 && x < nx && lb(x, y);
                        if v && a < 0 { a = y; }
                        if !v && a >= 0 {
                            if y - 1 - a > 1 { g.segh(b.px((k - a) as f64), b.py(a as f64), b.px((k - y + 1) as f64), b.py((y - 1) as f64), 0.001, 0.001); }
                            a = -1;
                        }
                    }
                }
            });
        }
        // bordo, facce, strati
        (self.s.o, self.s.od, self.s.col, self.s.wid) = (0.0, 0.2, 3.0, 1.6);
        let (x, y, s) = (w / 2.0, h / 2.0, 0.05);
        let bordo = [[-x + s, -y], [x - s, -y], [x, -y + s], [x, y - s], [x - s, y], [-x + s, y], [-x, y - s], [-x, -y + s]];
        if strati {
            for l in [-1.0, 0.0, 1.0, 2.0] { self.stato(|g| { (g.s.lev, g.s.wid, g.s.dash) = if l == 2.0 { (l, 0.7, 0.03) } else { (l, 1.3, 0.0) }; g.poli(&bordo, true); }); }
            self.stato(|g| {
                (g.s.lev, g.s.col, g.s.wid) = (0.0, 1.0, 0.45);
                let p = u * 3.0;
                let mut a = -x + p;
                while a < x { g.seg(a, -y + 0.02, a, y - 0.02); a += p; }
                let mut a = -y + p;
                while a < y { g.seg(-x + 0.02, a, x - 0.02, a); a += p; }
            });
            for q in bordo { self.stato(|g| { (g.s.lev, g.s.levb, g.s.wid, g.s.dash) = (-1.0, Some(2.0), 0.5, 0.03); g.spillo(q[0], q[1]); }); }
        } else {
            self.poli(&bordo, true);
            let a = |z: f64| bordo.map(|p| [p[0], p[1], z]);
            self.stato(|g| { (g.s.vol, g.s.fcol) = (true, Some(4.0)); g.faccia(&a(-0.0008), Some(0.0)); if d3 { g.prisma(&bordo, -0.03, -0.001, 1); } });
            if d3 { self.poli3(&a(-0.03), true); }
        }
        let lev = if strati { 1.0 } else { 0.0 };
        self.stato(|g| {
            (g.s.col, g.s.wid, g.s.lev) = (3.0, 0.9, lev);
            let t = format!("NV-{} REV {}", g.ri(10, 99), g.uno(&['A', 'B', 'C', 'D']));
            g.testoz(&t, -x + u * 9.0, y - u * 4.6, u * 2.6, 0.0, 0.005, false);
            let t = format!("{}-{}", g.ri(2024, 2027), g.ri(10, 52));
            g.testoz(&t, x - u * 9.0, -y + u * 2.0, u * 2.2, 1.0, 0.005, false);
        });
        // corpi: contorni in pianta, volumi in 3D, palazzi nella citta' circuito
        (self.s.o, self.s.od, self.s.lev, self.s.col, self.s.wid, self.s.vol) = (0.62, 0.3, b.comp, 3.0, 1.1, d3 || strati);
        for c in std::mem::take(&mut b.corpi) { self.corpo(&b, c, d3); }
    }

    fn sbroglia(&mut self, b: &mut Scheda) {
        (self.s.o, self.s.od) = (0.18, 0.6);
        struct Gr { g: Vec<usize>, c: [f64; 2], d: Pin }
        let mut gg: Vec<Gr> = b.gruppi.iter().filter(|g| !g.is_empty()).map(|g| {
            let m = |f: fn(&Pin) -> i64| g.iter().map(|p| f(&b.pin[*p]) as f64).sum::<f64>() / g.len() as f64;
            Gr { c: [m(|p| p.x), m(|p| p.y)], d: b.pin[g[0]], g: g.clone() }
        }).collect();
        gg.sort_by_key(|g| std::cmp::Reverse(g.g.len()));
        let mut liberi: Vec<usize> = gg.iter().map(|g| g.g.len()).collect();
        for a in 0..gg.len() {
            for _ in 0..6 {
                let mut li: Vec<usize> = gg[a].g.iter().copied().filter(|p| b.pin[*p].lib).collect();
                if li.is_empty() || b.stanca() { break; }
                for (l, g) in liberi.iter_mut().zip(&gg) { *l = g.g.iter().filter(|p| b.pin[**p].lib).count(); }
                let (mut m, mut bd) = (None, 1e9);
                for (i, g) in gg.iter().enumerate() {
                    if i == a || g.d.co == gg[a].d.co || liberi[i] == 0 { continue; }
                    let (x, y) = (g.c[0] - gg[a].c[0], g.c[1] - gg[a].c[1]);
                    let l = x.hypot(y);
                    let l = if l == 0.0 { 1.0 } else { l };
                    let k = l * (1.3 - 0.6 * (x * gg[a].d.dx as f64 + y * gg[a].d.dy as f64) / l) * (1.0 + 0.25 * self.rr()) * if g.g.len() > 3 { 0.8 } else { 1.0 };
                    if k < bd { bd = k; m = Some(i); }
                }
                let Some(m) = m else { break };
                let mut y: Vec<usize> = gg[m].g.iter().copied().filter(|p| b.pin[*p].lib).collect();
                let n = li.len().min(y.len());
                let (ax, bx) = (b.pin[li[0]].dx != 0, b.pin[y[0]].dx != 0);
                li.sort_by_key(|p| if ax { b.pin[*p].y } else { b.pin[*p].x });
                y.sort_by_key(|p| if bx { b.pin[*p].y } else { b.pin[*p].x });
                if ax != bx && (gg[m].c[0] - gg[a].c[0]) * (gg[m].c[1] - gg[a].c[1]) < 0.0 { y.reverse(); }
                let w = if n < 3 { self.uno(&[0.42, 0.42, 0.6]) } else { 0.42 };
                for i in 0..n { let q = y[i * y.len() / n]; let q = if b.pin[q].lib { q } else { y[i] }; b.collega(self, li[i], q, w, 14000); }
            }
        }
        // chi e' rimasto isolato si aggancia al piedino piu' vicino, anche gia' servito
        let gruppi = std::mem::take(&mut b.gruppi);
        let tutti: Vec<usize> = gruppi.iter().flatten().copied().collect();
        for g in &gruppi {
            for i in g {
                let p = b.pin[*i];
                if !p.lib || !(g.len() < 9 || self.pr(0.5)) || b.stanca() { continue; }
                let mut l: Vec<(f64, usize)> = Vec::new();
                for j in &tutti {
                    let q = b.pin[*j];
                    if q.co == p.co { continue; }
                    let (x, y) = ((q.x - p.x) as f64, (q.y - p.y) as f64);
                    let d = x.hypot(y);
                    if d > 3.0 { l.push((d * (1.4 - 0.5 * (x * p.dx as f64 + y * p.dy as f64) / d) * (1.0 + 0.6 * self.rr()) * if q.lib { 0.6 } else { 1.0 }, *j)); }
                }
                l.sort_by(|a, b| a.0.total_cmp(&b.0));
                let w = self.uno(&[0.42, 0.42, 0.55, 0.8]);
                for q in l.iter().take(5) { if b.collega(self, *i, q.1, w, 5000) { break; } }
            }
        }
        // i piedini rimasti: una pista verso un foro
        for i in gruppi.iter().flatten() {
            let p = b.pin[*i];
            if !p.lib || !self.pr(0.9) || b.stanca() { continue; }
            let k = self.ri(4, 22);
            let (x, y) = (p.x + p.dx * k + self.ri(-6, 6), p.y + p.dy * k + self.ri(-6, 6));
            if !b.ok(x, y) { continue; }
            let q = b.i(x, y);
            if b.occ[0][q] != 0 || b.occ[1][q] != 0 { continue; }
            b.rete += 1.0;
            if let Some(s) = b.strada(0, b.i(p.x, p.y), q, p.id, p.id, 1500) { b.stendi(self, &s, 0, 0.42); b.via(self, q); b.pin[*i].lib = false; }
        }
    }

    fn corpo(&mut self, b: &Scheda, (k, a, c, w, h, al): Corpo, d3: bool) {
        let (u, tipo) = (b.u, b.tipo);
        let (x0, y0, w1, h1) = (b.px(a) - u * 0.2, b.py(c) - u * 0.2, w * u, h * u);
        let (mx, my) = (x0 + w1 / 2.0, y0 + h1 / 2.0);
        let z = al * (0.9 + 0.3 * self.rr()) * (u / 0.016).min(1.5);
        self.modulo(mx, my, 0.0, |g| {
            g.s.ombra = Some(if k == "ele" || k == "D" { 1.0 } else { 0.0 });
            if tipo == 3 && w > 3.0 {
                let q = match k { "ele" => g.ra(1.2, 2.2), "qfp" | "bga" => g.ra(2.2, 5.5), _ => g.ra(1.5, 3.2) };
                g.palazzo(x0, y0, w1, h1, z * q, true, 4.0);
                return;
            }
            if !d3 && tipo != 2 {
                if k == "ele" || k == "ind" {
                    g.giro(mx, my, w1 / 2.0);
                    if k == "ele" { g.giro(mx, my, w1 / 2.6); }
                    else { let p: Vec<[f64; 2]> = (0..=60).map(|i| { let i = i as f64; [mx + (i * 0.42).cos() * w1 * 0.46 * i / 60.0, my + (i * 0.42).sin() * w1 * 0.46 * i / 60.0] }).collect(); g.poli(&p, false); }
                } else {
                    g.rett(x0, y0, w1, h1);
                    if matches!(k, "qfp" | "bga" | "so") { g.giro(x0 + u * 1.5, y0 + h1 - u * 1.5, u * 0.6); }
                    if k == "D" { g.stato(|g| { g.s.col = 2.0; g.piaz(mx, my, u * 0.8, u * 0.8, 3.0, 0.0, 0.004); }); }
                }
            } else if k == "ele" {
                g.tondo(mx, my, w1 / 2.0, 0.002, z * 1.6, 16);
                g.stato(|g| { g.s.wid = 0.7; let q = z * 1.6 + 0.0006; g.segh(mx - w1 * 0.3, my, mx + w1 * 0.3, my, q, q); g.segh(mx, my - w1 * 0.3, mx, my + w1 * 0.3, q, q); });
            } else if k == "ind" {
                g.bbox(x0, y0, w1, h1, 0.002, z);
                for i in 1..4 { g.arcoz(mx, my, w1 * 0.13 * i as f64, 0.0, 2.0 * PI, 16, z + 0.0006); }
            } else if k == "pin" {
                g.bbox(x0, y0, w1, h1, 0.002, z * 0.35);
                for i in 0..((w - 1.0) / 3.0).ceil() as usize { for s in [2.0, 5.0] { let (p, q) = (b.px(a + 2.0 + i as f64 * 3.0), b.py(c + s)); g.bbox(p - u * 0.3, q - u * 0.3, u * 0.6, u * 0.6, z * 0.35, z * 1.3); } }
            } else {
                g.bbox(x0, y0, w1, h1, 0.004, z);
                if matches!(k, "qfp" | "bga" | "so") {
                    g.arcoz(x0 + u * 1.6, y0 + h1 - u * 1.6, u * 0.6, 0.0, 6.2832, 10, z + 0.0006);
                    if k != "so" && w > 18.0 && g.pr(0.5) { for i in 0..9 { g.bbox(x0 + w1 * (0.08 + 0.84 * i as f64 / 9.0), y0 + h1 * 0.08, w1 * 0.84 / 9.0 * 0.35, h1 * 0.84, z, z * 2.4); } }
                    else { g.stato(|g| { (g.s.col, g.s.wid) = (2.0, 0.8); let t = format!("{}{}", g.uno(&["NV", "TX", "LM", "VS", "QF"]), g.ri(100, 9999)); g.testoz(&t, mx, my - u, (u * 3.0).min(w1 * 0.14), 0.5, z + 0.0008, false); }); }
                }
                if k == "D" { g.stato(|g| { (g.s.col, g.s.mode) = (2.0, 0.0); g.piaz(mx, my, u * 0.8, u * 0.8, 3.0, 0.0, z + 0.003); }); }
            }
            if (k == "qfp" || k == "so") && d3 {
                g.stato(|g| {
                    (g.s.wid, g.s.col) = (0.8, 1.0);
                    let p = |g: &mut Self, x: f64, y: f64, dx: f64, dy: f64| g.poli3(&[[x, y, z * 0.55], [x + dx * u * 0.8, y + dy * u * 0.8, z * 0.55], [x + dx * u * 1.3, y + dy * u * 1.3, 0.005], [x + dx * u * 2.2, y + dy * u * 2.2, 0.005]], false);
                    if k == "qfp" {
                        for i in 0..((w + 1.0) / 2.0).ceil() as usize { let v = u * 2.0 * i as f64 + u * 0.2; p(g, x0 + v, y0, 0.0, -1.0); p(g, x0 + v, y0 + h1, 0.0, 1.0); p(g, x0, y0 + v, -1.0, 0.0); p(g, x0 + w1, y0 + v, 1.0, 0.0); }
                    } else {
                        let ver = h > w;
                        for i in 0..(((if ver { h } else { w }) - 1.0) / 2.0).ceil() as usize {
                            let v = u * (1.0 + 2.0 * i as f64) + u * 0.2;
                            if ver { p(g, x0, y0 + v, -1.0, 0.0); p(g, x0 + w1, y0 + v, 1.0, 0.0); } else { p(g, x0 + v, y0, 0.0, -1.0); p(g, x0 + v, y0 + h1, 0.0, 1.0); }
                        }
                    }
                });
            }
        });
    }
}

/// il disegno intero, coi tempi di nascita fra 0 e 1
pub fn costruisci(p: &Pianta) -> Disegno {
    let m = if due(p.forma) { PIANO } else { Rif { x: [1.0, 0.0, 0.0], y: [0.0, 0.0, -1.0], h: [0.0, 1.0, 0.0], o: [0.0; 3] } };
    let mut g = Dis { q: Disegno::default(), id: 1.0, s: ST0, m, fermi: false, d3: false, r: Caso32((p.seme * 7919.0 + p.forma as f64 * 131.0 + 17.0) as i64 as u32), p: *p };
    match p.forma {
        0..4 => g.circuito(p.forma),
        4 => g.sul_foglio(Dis::pianta, 3.4, 1.98, 0.0, 0.0),
        5 => g.sul_foglio(Dis::prospetto, 3.4, 1.98, 0.0, 0.0),
        6 => g.sul_foglio(Dis::sezione, 3.4, 1.98, 0.0, 0.0),
        7 => g.edificio(),
        8 => g.esploso(),
        9 | 11 => g.citta(),
        _ => g.tavola(),
    }
    let mut q = g.q;
    let m = q.l.chunks_exact(20).chain(q.n.chunks_exact(20)).fold(0.001f32, |m, r| m.max(r[15]));
    for r in q.l.chunks_exact_mut(20).chain(q.n.chunks_exact_mut(20)) { r[14] /= m; r[15] /= m; }
    for r in q.p.chunks_exact_mut(12) { r[11] *= 0.97 / m; }
    for r in q.f.chunks_exact_mut(12) { r[9] *= 0.9 / m; }
    q
}

#[cfg(test)]
mod tests {
    use super::*;



    /// quantita' e somme dei disegni della pagina (scratch/tavole/geo.js): stesse liste, stessi numeri
    #[test]
    fn come_la_pagina() {
        let attesi: Vec<serde_json::Value> = serde_json::from_str(include_str!("tavole_prova.json")).unwrap();
        for a in attesi {
            let n = |k: &str| a["p"][k].as_f64().unwrap();
            let p = Pianta {
                forma: n("forma") as usize, seme: n("seme"), gpro: n("gpro"), dens: n("dens"), det: n("det"), nic: n("nic") as usize, pas: n("pas") as usize, pour: n("pour"), stile: n("stile") as usize, stanze: n("stanze") as usize,
                piani: n("piani") as usize, muri: n("muri") as usize, arr: n("arr") > 0.0, quo: n("quo") > 0.0, tes: n("tes") > 0.0, ret: n("ret"),
            };
            let t = std::time::Instant::now();
            let d = costruisci(&p);
            eprintln!("forma {} seme {}: {} tratti, {} nastri, {} piazzole, {} triangoli in {} ms", p.forma, p.seme, d.l.len() / 20, d.n.len() / 20, d.p.len() / 12, d.f.len() / 36, t.elapsed().as_millis());
            for (i, v) in [&d.l, &d.n, &d.p, &d.f].into_iter().enumerate() {
                assert_eq!(v.len() as f64, a["n"][i].as_f64().unwrap(), "forma {} seme {} lista {i}", p.forma, p.seme);
                // somma pesata col posto: cambia anche se cambia solo l'ordine
                let s: f64 = v.iter().enumerate().map(|(i, x)| *x as f64 * (1.0 + (i % 997) as f64 / 997.0)).sum();
                let b = a["s"][i].as_f64().unwrap();
                assert!((s - b).abs() < 1e-3 * (1.0 + v.len() as f64 * 1e-3), "forma {} seme {} lista {i}: {s} {b}", p.forma, p.seme);
            }
        }
    }
    /// ai limiti dei cursori resta finito e in tempi ragionevoli
    #[test]
    fn limiti() {
        for forma in 0..11 {
            for (k, x) in [0.0, 1.0].into_iter().enumerate() {
                let g = |a: f64, b: f64| a + (b - a) * x;
                let p = Pianta { forma, seme: g(0.0, 999.0), gpro: g(0.5, 3.0), dens: x, det: x, nic: g(0.0, 14.0) as usize, pas: g(0.0, 220.0) as usize, pour: x, stile: k, stanze: g(3.0, 40.0) as usize, piani: g(1.0, 24.0) as usize, muri: k * 2, arr: k > 0, quo: k > 0, tes: k > 0, ret: x };
                let t = std::time::Instant::now();
                let d = costruisci(&p);
                eprintln!("limite {k} forma {forma}: {} tratti in {} ms", d.l.len() / 20, t.elapsed().as_millis());
                assert!([&d.l, &d.n, &d.p, &d.f].iter().all(|v| v.iter().all(|x| x.is_finite())) && !d.l.is_empty(), "{forma}");
            }
        }
    }
}
