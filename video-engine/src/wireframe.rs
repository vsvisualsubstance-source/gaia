//! Tessuto Wireframe (28/12/2026): la pagina "Tessuto Wireframe" della Regia web v56 (blocco tesdata,
//! tes_wireframe) portata nel motore come generatore "wireframe". Forme organiche fatte di triangoli (cavolfiore,
//! coppa, anemoni, dita, rami, cervello, radiolario, barriera) disegnate a fil di ferro, a punti, a curve di livello.
//! Poi il finale comune con Cristalli (lente.rs).
//! Dalla v66 (29/12/2026) anche quattro animali marini che nuotano (pesce San Pietro, polpo, cavalluccio, medusa):
//! modelli pronti in data/mari.bin, a quadrilateri, coi pesi del movimento.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "wireframe" in ch.set). L'audio viene dalle bande del
//! motore (niente snare) e parte a zero; col kick parte un'onda dal centro. Non ci sono il modello caricato
//! (OBJ, STL, GLB), il trascinamento e i "comandi a colpi".
//!
//! Le maglie (fino a 470 mila triangoli) si costruiscono in un thread per canale e si caricano sulla scheda un pezzo
//! per fotogramma: finche' la nuova non e' tutta pronta si vede quella di prima, e il motore non aspetta mai.

use crate::catena::F16;
use crate::coda::colore;
use crate::lente::{self, Lente, Val};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 83] = [
    // Forma
    n("fan", 1.0, 0.0, 11.0), f("quan", 1.0, 0.3, 2.0), f("det", 1.0, 0.35, 1.8), f("irr", 0.7, 0.0, 1.0), f("rug", 1.0, 0.0, 2.0), f("slan", 1.0, 0.4, 2.0), f("vari", 0.5, 0.0, 1.0), n("copie", 0.0, 0.0, 3.0),
    // Linee
    n("tratto", 0.0, 0.0, 6.0), f("th", 1.0, 0.3, 5.0), f("hid", 0.0, 0.0, 1.0), f("rim", 0.7, 0.0, 2.0), f("lon", 0.6, 0.0, 1.0), f("dlim", 0.45, 0.1, 1.0), f("corpo", 0.0, 0.0, 2.0),
    f("liv", 26.0, 4.0, 80.0), f("vliv", 0.5, -4.0, 4.0), f("vari2", 0.35, 0.0, 1.0), f("eco", 0.0, 0.0, 1.0),
    // Movimento
    f("vita", 0.5, 0.0, 2.0), f("nuoto", 1.0, 0.0, 2.0), f("nvel", 1.0, 0.1, 4.0), f("indip", 1.0, 0.0, 1.0), f("nois", 0.06, 0.0, 1.0), f("nsca", 2.0, 0.5, 8.0), f("vnoi", 1.0, 0.0, 5.0), f("gon", 0.0, -0.6, 1.5), f("spet", 0.5, 0.0, 1.5), f("onda", 0.7, 0.0, 2.0),
    f("vond", 1.0, 0.2, 3.0), f("ondA", 7.0, 0.0, 30.0), f("tor", 0.0, -3.0, 3.0), f("esp", 0.0, 0.0, 1.0),
    // Nascita e regia
    f("dur", 3.0, 0.1, 20.0), f("gini", 0.1, 0.0, 1.0), f("camb", 0.0, 0.0, 120.0), n("regia", 1.0, 0.0, 1.0), f("dis3", 0.8, 0.0, 4.0),
    // Inquadratura
    f("zoom", 1.0, 0.4, 6.0), f("avv", 0.3, 0.0, 2.0), f("gvel", 10.0, -60.0, 60.0), f("yaw", 0.0, -180.0, 180.0), f("inc", 22.0, -90.0, 90.0), f("rol", 0.0, -180.0, 180.0), f("orb", 0.5, 0.0, 2.0),
    f("cx", 0.0, -1.0, 1.0), f("cy", 0.0, -1.0, 1.0), n("spec", 0.0, 0.0, 6.0), f("asse", 0.0, -1.0, 1.0), f("ruo", 0.0, -180.0, 180.0),
    // Blur e mosh
    f("dof", 0.0, 0.0, 2.0), f("foc", 0.55, -1.5, 1.5), f("mcon", 0.0, 0.0, 1.0), f("mdur", 1.4, 0.2, 8.0), f("mblo", 20.0, 4.0, 80.0), f("mvel", 1.2, 0.0, 4.0),
    // Immagine
    f("lumi", 1.0, 0.2, 2.5), f("con", 1.0, 0.6, 2.5), f("bit", 0.0, 0.0, 1.0), f("sog", 0.42, 0.1, 1.0), f("lim", 0.9, 0.4, 1.0), f("abe", 0.0, 0.0, 12.0), f("bag", 0.12, 0.0, 1.5),
    f("gra", 0.0, 0.0, 1.0), f("vig", 0.0, 0.0, 1.0),
    // Colore, palette, velocita' generale
    n("inv", 0.0, 0.0, 1.0), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 90.0), f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("vrate", 1.0, 0.05, 4.0),
    // spunte: sfocatura, mosh, rotazione
    n("sblur", 1.0, 0.0, 1.0), n("smosh", 1.0, 0.0, 1.0), n("srot", 1.0, 0.0, 1.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 22.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 3.0, 0.0, 22.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 8.0, 0.0, 22.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 12.0, 0.0, 22.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 23] = ["", "gon", "spet", "nois", "esp", "tor", "nuoto", "th", "lumi", "rim", "hid", "corpo", "zoom", "gvel", "scossa", "dof", "mcon", "abe", "bag", "sog", "tinta", "mix", "inv"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// sfondo, corpo, linee, accento, lontano
    const COL_A: &'static [&'static str] = &["#000000", "#2a2e38", "#c4c8d0", "#ffffff", "#5c6270"];
    const COL_B: &'static [&'static str] = &["#04040a", "#10384a", "#46d8e8", "#ff4a78", "#2438a0"];
    const CMD: &'static [&'static str] = &["nuovo", "ondata"];
    /// il modello caricato della pagina (12) qui non c'e': come li' senza modello, cavolfiore
    fn dopo(o: &Map<String, Value>, v: &mut [f32]) { if o.get("fan").and_then(|x| x.as_f64()).is_some_and(|x| x >= 11.5) { v[0] = 0.0; } }
}
pub type Wireframe = Pag<D>;
const BARRIERA: usize = 7;
/// le forme, e la prima degli animali marini
const FORME: usize = 12;
const MARE: usize = 8;
/// parametri che cambiano la maglia
const STRUT: [&str; 6] = ["quan", "det", "irr", "rug", "slan", "vari"];

// ---------- maglie (nel loro thread) ----------

pub type V3 = [f64; 3];
/// vertice: posto, normale, centro del pezzo, banda, nascita, tipo
type Vert = [f32; 12];
/// oltre questi vertici la barriera smette di crescere
const VMAX: usize = 1_400_000;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Pianta { fan: usize, seme: u32, v: [f64; 6], /* animali: senza le ventose */ poco: bool }

/// numeri a caso della pagina (mulberry32) e quelli fissi per posto
pub struct Caso32(pub u32);
impl Caso32 {
    pub fn n(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}
fn hh(x: i32, y: i32, z: i32) -> f64 {
    let n = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(z.wrapping_mul(1274126177)) as u32;
    let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    (n ^ (n >> 16)) as f64 / 4294967296.0
}
fn noi(x: f64, y: f64, z: f64) -> f64 {
    let (a, b, c) = (x.floor(), y.floor(), z.floor());
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v, w) = (s(x - a), s(y - b), s(z - c));
    let l = |p: f64, q: f64, t: f64| p + (q - p) * t;
    let (a, b, c) = (a as i32, b as i32, c as i32);
    let q = |b: i32, c: i32| l(hh(a, b, c), hh(a + 1, b, c), u);
    l(l(q(b, c), q(b + 1, c), v), l(q(b, c + 1), q(b + 1, c + 1), v), w) * 2.0 - 1.0
}
pub fn nor(v: V3) -> V3 { let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(); let l = if l > 0.0 { l } else { 1.0 }; v.map(|x| x / l) }
fn som(a: V3, b: V3, k: f64) -> V3 { [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k] }
fn cro(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn orto(d: V3) -> [V3; 2] { let a = nor(cro(d, if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] })); [a, cro(d, a)] }

/// sfera geodetica: punti e triangoli
type Geo = (Vec<V3>, Vec<u32>);
fn geodetica(f: usize) -> Geo {
    let t = (1.0 + 5f64.sqrt()) / 2.0;
    let v = [[-1.0, t, 0.0], [1.0, t, 0.0], [-1.0, -t, 0.0], [1.0, -t, 0.0], [0.0, -1.0, t], [0.0, 1.0, t], [0.0, -1.0, -t], [0.0, 1.0, -t], [t, 0.0, -1.0], [t, 0.0, 1.0], [-t, 0.0, -1.0], [-t, 0.0, 1.0]].map(nor);
    const A: [[usize; 3]; 20] = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    let (mut p, mut k) = (Vec::new(), Vec::new());
    let mut visti: HashMap<[i32; 3], u32> = HashMap::new();
    for [a, b, c] in A {
        let mut pu = |i: usize, j: usize| {
            let q = nor(std::array::from_fn(|x| (v[a][x] * (f - i - j) as f64 + v[b][x] * i as f64 + v[c][x] * j as f64) / f as f64));
            *visti.entry(q.map(|x| (x * 1e4 + 0.5).floor() as i32)).or_insert_with(|| { p.push(q); p.len() as u32 - 1 })
        };
        for i in 0..f {
            for j in 0..f - i {
                let (x, y, z) = (pu(i, j), pu(i + 1, j), pu(i, j + 1));
                k.extend([x, y, z]);
                if i + j + 1 < f { k.extend([pu(i + 1, j + 1), z, y]); }
            }
        }
    }
    (p, k)
}

/// un valore uguale per tutto il pezzo, o calcolato dal posto e dalla coordinata lungo la griglia
enum Q<'a> { N(f64), F(&'a dyn Fn(V3, f64) -> f64) }
impl Q<'_> { fn v(&self, p: V3, v: f64) -> f64 { match self { Q::N(x) => *x, Q::F(f) => f(p, v) } } }

/// come fare una bolla: centro del pezzo, banda, nascita, asperita' e sua finezza, direzione e allungamento
struct Bo { c: Option<V3>, h: Option<f64>, b: f64, am: f64, fr: f64, d: Option<V3>, e: f64 }
const BO: Bo = Bo { c: None, h: None, b: 0.0, am: 0.28, fr: 2.1, d: None, e: 1.0 };

struct Gen {
    v: Vec<Vert>,
    r: Caso32,
    s: i32,
    irr: f64, rug: f64, q: f64, dt: f64, sl: f64, vari: f64,
    /// posto, misura, nascita e banda del pezzo di barriera che si sta facendo
    xo: V3, xs: f64, xb: f64, xh: f64,
    geo: HashMap<usize, Rc<Geo>>,
}
impl Gen {
    fn rr(&mut self, a: f64, b: f64) -> f64 { a + self.r.n() * (b - a) }
    /// finezza della maglia
    fn fre(&self, v: f64) -> usize { (v * self.dt * if self.xs < 1.0 { 0.62 } else { 1.0 }).round().max(1.0) as usize }
    fn sfera(&mut self) -> V3 { let (y, a) = (self.rr(-1.0, 1.0), self.rr(0.0, 6.2832)); let q = (1.0 - y * y).sqrt(); [q * a.cos(), y, q * a.sin()] }
    fn geo(&mut self, f: usize) -> Rc<Geo> { self.geo.entry(f).or_insert_with(|| Rc::new(geodetica(f))).clone() }
    fn quanti(&self, k: f64) -> usize { (k * self.q).round().max(0.0) as usize }

    fn mette(&mut self, p: &[V3], vv: &[f64], k: &[u32], c: V3, h: Q, b: Q, tipo: Q) {
        let mut nn = vec![[0.0; 3]; p.len()];
        for t in k.chunks_exact(3) {
            let [a, q, r] = [t[0], t[1], t[2]].map(|i| p[i as usize]);
            let x = cro(som(q, a, -1.0), som(r, a, -1.0));
            for i in t { nn[*i as usize] = som(nn[*i as usize], x, 1.0); }
        }
        let h = match h { Q::N(_) if self.xh >= 0.0 => Q::N(self.xh), h => h };
        let (s, o) = (self.xs, self.xo);
        self.v.reserve(k.len());
        for i in k {
            let i = *i as usize;
            let (a, m, v) = (p[i], nor(nn[i]), vv.get(i).copied().unwrap_or(0.0));
            let (q, w) = (som(o, a, s), som(o, c, s));
            self.v.push([q[0], q[1], q[2], m[0], m[1], m[2], w[0], w[1], w[2], h.v(a, v), b.v(a, v) * if self.xb > 0.0 { 0.5 } else { 1.0 } + self.xb, tipo.v(a, v)].map(|x| x as f32));
        }
    }
    /// bolla irregolare, allungabile lungo un asse
    fn bolla(&mut self, c: V3, ra: f64, f: usize, o: Bo) {
        let g = self.geo(f);
        let s = self.rr(0.0, 99.0);
        let (e, j, am, ss) = (o.e - 1.0, self.irr * 0.42 / f as f64, o.am * self.rug, self.s);
        let p: Vec<V3> = g.0.iter().enumerate().map(|(i, u)| {
            let i = i as i32;
            let v = if self.irr > 0.0 && f > 1 { nor(std::array::from_fn(|k| u[k] + (hh(i, ss, k as i32 + 1) - 0.5) * 2.0 * j)) } else { *u };
            let q = ra * (1.0 + am * noi(v[0] * o.fr + s, v[1] * o.fr, v[2] * o.fr - s));
            let p = som(c, v, q);
            match o.d { Some(d) => som(p, d, dot(v, d) * q * e), None => p }
        }).collect();
        let h = o.h.unwrap_or_else(|| self.r.n());
        self.mette(&p, &[], &g.1, o.c.unwrap_or(c), Q::N(h), Q::N(o.b), Q::N(0.0));
    }
    #[allow(clippy::too_many_arguments)]
    fn griglia(&mut self, nu: usize, nv: usize, fun: &dyn Fn(f64, f64) -> V3, c: V3, h: Q, b: Q, k: Q, chiusa: bool) {
        let (nu, nv) = (nu.max(1), nv.max(1));
        let l = if chiusa { nu } else { nu + 1 };
        let (mut p, mut vv, mut t) = (Vec::with_capacity(l * (nv + 1)), Vec::with_capacity(l * (nv + 1)), Vec::with_capacity(nu * nv * 6));
        for j in 0..=nv {
            for i in 0..l {
                let bo = j == 0 || j == nv || (!chiusa && (i == 0 || i == nu));
                let jj = if bo { 0.0 } else { self.irr * 0.75 };
                let (a, z) = (i as i32, j as i32);
                let u = (i as f64 + (hh(a, z, self.s) - 0.5) * jj + (j % 2) as f64 * 0.5 * if chiusa || !bo { 1.0 } else { 0.0 } * self.irr) / nu as f64;
                let v = (j as f64 + (hh(a, z, self.s + 7) - 0.5) * jj) / nv as f64;
                p.push(fun(u, v));
                vv.push(v);
            }
        }
        for j in 0..nv {
            for i in 0..nu {
                let a = (j * l + i) as u32;
                let b2 = (j * l + (i + 1) % l) as u32;
                let (c2, d) = (a + l as u32, b2 + l as u32);
                if hh(i as i32, j as i32, 3) < 0.5 || self.irr < 0.05 { t.extend([a, b2, c2, d, c2, b2]); } else { t.extend([b2, d, a, c2, a, d]); }
            }
        }
        self.mette(&p, &vv, &t, c, h, b, k);
    }
    fn tubo(&mut self, pt: &[V3], ra: &[f64], lati: usize, c: V3, h: f64, b: f64) {
        let n = pt.len() - 1;
        let mut a0: Option<V3> = None;
        let fr: Vec<[V3; 2]> = (0..=n).map(|i| {
            let d = nor(som(pt[(i + 1).min(n)], pt[i.saturating_sub(1)], -1.0));
            let a = a0.unwrap_or_else(|| orto(d)[0]);
            let a = nor(som(a, d, -dot(a, d)));
            a0 = Some(a);
            [a, cro(d, a)]
        }).collect();
        let (rug, s) = (self.rug, self.s as f64);
        self.griglia(lati, n, &|u, v| {
            let x = (v * n as f64).clamp(0.0, n as f64 - 1e-6);
            let i = x as usize;
            let f = x - i as f64;
            let q = som(pt[i], som(pt[i + 1], pt[i], -1.0), f);
            let w = (ra[i] + (ra[i + 1] - ra[i]) * f) * (1.0 + rug * 0.18 * noi(u * 5.0 + s, v * n as f64 * 0.8, 3.0));
            let [a, b] = fr[if f > 0.5 { i + 1 } else { i }];
            let (sa, ca) = (u * 6.2832).sin_cos();
            som(som(q, a, ca * w), b, sa * w)
        }, c, Q::N(h), Q::N(b), Q::N(0.0), true);
    }
    /// peluria: due triangoli lunghi a pelo. `d`: solo da una parte (direzione, soglia)
    #[allow(clippy::too_many_arguments)]
    fn peli(&mut self, c: V3, ra: f64, n: usize, lu: f64, d0: Option<(V3, f64)>, w: f64, cc: V3, h: f64, b: f64) {
        for i in 0..n {
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let a = i as f64 * 2.39996;
            let q = (1.0 - y * y).sqrt();
            let d = [q * a.cos(), y, q * a.sin()];
            if d0.is_some_and(|(e, s)| dot(d, e) < s) { continue; }
            let d = nor(som(d, self.sfera(), 0.12 * self.irr));
            let a = orto(d)[0];
            let base = som(c, d, ra * 0.92);
            let l = lu * self.rr(0.7, 1.25);
            let p = som(base, nor(som(d, [0.0, -1.0, 0.0], 0.25)), l);
            let u = w * 0.35;
            let (s, o) = (self.xs, self.xo);
            let k = som(o, cc, s);
            let hv = if self.xh >= 0.0 { self.xh } else { h };
            let bv = b * if self.xb > 0.0 { 0.5 } else { 1.0 } + self.xb;
            for (v, m) in [(som(base, a, w), 2.0), (som(base, a, -w), 2.0), (som(p, a, u), 3.0), (som(p, a, u), 3.0), (som(base, a, -w), 2.0), (som(p, a, -u), 3.0)] {
                let v = som(o, v, s);
                self.v.push([v[0], v[1], v[2], d[0], d[1], d[2], k[0], k[1], k[2], hv, bv, m].map(|x| x as f32));
            }
        }
    }

    // ---------- le forme ----------

    fn cavolfiore(&mut self, k: f64) {
        let n = self.quanti(38.0 * k);
        let fz = |s: &Self, q: f64| s.fre((q * 33.0).clamp(2.0, 8.0));
        let f = self.fre(7.0);
        self.bolla([0.0; 3], 0.34, f, Bo { h: Some(0.05), ..BO });
        let mut pezzi = Vec::new();
        for _ in 0..n {
            let d = self.sfera();
            let m = self.rr(0.2, 1.0);
            let q = self.rr(0.12, 0.21) * (1.0 + self.vari * self.rr(-0.4, 0.5));
            pezzi.push(([d[0] * 1.05 * m, d[1] * 0.62 * self.sl * m, d[2] * 0.55 * m], q));
        }
        for (c, q) in pezzi {
            let b = 0.15 + dot(c, c).sqrt() * 0.35;
            let f = fz(self, q);
            self.bolla(c, q, f, Bo { b, am: 0.3, ..BO });
            for _ in 0..self.rr(5.0, 10.0).round() as usize {
                let d = nor(som(self.sfera(), nor(c), 0.75));
                let p = som(c, d, q * self.rr(0.8, 1.02));
                let z = q * self.rr(0.32, 0.62) * (1.0 + self.vari * self.rr(-0.3, 0.35));
                let f = fz(self, z);
                self.bolla(p, z, f, Bo { b: b + 0.12, am: 0.3, ..BO });
                if self.r.n() < 0.4 * k {
                    for _ in 0..3 {
                        let e = nor(som(self.sfera(), d, 0.9));
                        let (ra, f) = (z * self.rr(0.35, 0.55), self.fre(2.0));
                        self.bolla(som(p, e, z * 0.85), ra, f, Bo { b: b + 0.22, ..BO });
                    }
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn calice(&mut self, c: V3, ra: f64, alt: f64, a0: f64, am: f64, nu: f64, nv: f64, b: f64, on: f64) {
        let (s, ph) = (self.rr(0.0, 99.0), self.rr(0.0, 6.28));
        let pie = self.rr(3.0, 6.0).round();
        let h = self.r.n();
        let rug = self.rug;
        self.griglia((nu * am / 6.2832).round() as usize, nv as usize, &|u, v| {
            let a = a0 + (u - 0.5) * am;
            let la = if am < 6.0 { (u.clamp(0.0, 1.0) * 3.1416).sin().max(0.0).powf(0.32) } else { 1.0 };
            let vv = (v * (0.35 + 0.65 * la)).max(0.0);
            let w = vv * vv;
            let (sa, ca) = a.sin_cos();
            let o = ((a * pie + ph).sin() * 0.5 + (a * (pie * 2.0 + 1.0) + ph * 2.0).sin() * 0.13 + noi(ca * 2.4 + s, sa * 2.4, s) * 0.6) * rug * on;
            let q = ra * (0.06 + 0.94 * vv.powf(0.62)) * (1.0 + 0.24 * o * w);
            let y = alt * (0.12 * vv + 0.88 * vv.powf(2.3)) * (1.0 + 0.2 * o) + 0.012 * rug * (vv * 46.0 + o * 3.0).sin() * (1.0 - w);
            [c[0] + ca * q, c[1] + y, c[2] + sa * q]
        }, c, Q::N(h), Q::F(&|_, v| b + 0.25 * v), Q::F(&|_, v| if v > 0.985 { 0.55 } else { 0.0 }), am >= 6.2);
    }
    fn coppa(&mut self) {
        let (d, sl, t2) = (68.0 * self.dt, self.sl, 6.2832);
        self.calice([0.0, -0.3, 0.0], 1.08, 0.5 * sl, 0.0, t2, d * 4.2, d * 0.95, 0.0, 1.25);
        self.calice([0.06, -0.32, 0.04], 1.0, 0.4 * sl, 1.0, t2, d * 3.0, d * 0.6, 0.05, 1.0);
        let n = self.quanti(9.0);
        for i in 0..n {
            let t = i as f64 / n as f64;
            let a = i as f64 * 2.4 + self.rr(-0.4, 0.4);
            let q = 0.12 + 0.5 * t.sqrt();
            let z = self.rr(0.3, 0.62) * (1.0 - t * 0.25) * (1.0 + self.vari * self.rr(-0.35, 0.35));
            let c = [a.cos() * q * 0.75, -0.3 + self.rr(-0.02, 0.06), a.sin() * q * 0.75];
            let alt = self.rr(0.42, 0.72) * sl * (1.15 - t * 0.5);
            let (a, am) = (a + self.rr(-0.5, 0.5), self.rr(1.7, 4.4));
            self.calice(c, z, alt, a, am, d * 2.6, d * 0.62, 0.15 + t * 0.35, 0.7);
        }
        self.calice([-0.08, -0.28, 0.1], 0.4, 0.62 * sl, 0.0, t2, d * 2.2, d * 0.62, 0.25, 0.6);
    }
    fn anemoni(&mut self, k: f64) {
        let (sl, dt) = (self.sl, self.dt);
        let f = self.fre(8.0);
        self.bolla([0.0, -0.72, 0.0], 0.36, f, Bo { am: 0.5, h: Some(0.05), d: Some([1.0, 0.0, 0.0]), e: 1.5, ..BO });
        for _ in 0..(22.0 * k).ceil() as usize {
            let d = self.sfera();
            let (ra, f) = (self.rr(0.08, 0.17), self.fre(4.0));
            self.bolla([d[0] * 0.42, -0.66 + d[1] * 0.2, d[2] * 0.32], ra, f, Bo { b: 0.05, ..BO });
        }
        let n = self.quanti(30.0 * k);
        for i in 0..n {
            let a = i as f64 * 2.4 + self.rr(-0.3, 0.3);
            let t = ((i as f64 + 0.5) / n as f64).sqrt();
            let b0 = [a.cos() * t * 0.42, -0.6, a.sin() * t * 0.34];
            let al = self.rr(0.45, 1.25) * sl * (1.1 - t * 0.45);
            let dir = nor([a.cos() * t * 1.15, 1.05 - t * 0.55, a.sin() * t * 1.05]);
            let h = self.r.n();
            let b = 0.1 + self.rr(0.0, 0.25);
            let cu = self.sfera();
            let m = ((9.0 * dt).round() as usize).max(5);
            let pt: Vec<V3> = (0..=m).map(|j| { let u = j as f64 / m as f64; som(som(b0, dir, al * u), [cu[0] * 0.16, -0.12 * u * t, cu[2] * 0.16], (u * 3.0).sin() * 0.8) }).collect();
            let e = pt[m];
            let de = nor(som(e, pt[m - 1], -1.0));
            let z = self.rr(0.085, 0.2) * (1.0 + self.vari * self.rr(-0.4, 0.6));
            let w = self.rr(0.012, 0.026);
            let ra: Vec<f64> = (0..=m).map(|j| w * (1.5 - 0.6 * j as f64 / m as f64)).collect();
            self.tubo(&pt, &ra, ((6.0 * dt).round() as usize).max(4), b0, h, b);
            let ty = self.r.n();
            let bo = Bo { c: Some(b0), h: Some(h), b, ..BO };
            if ty < 0.62 {
                let f = self.fre(4.0);
                self.bolla(e, z * 0.8, f, bo);
                let q = (self.rr(420.0, 760.0) * dt * (z / 0.13) * if self.xs < 1.0 { 0.4 } else { 1.0 }).round() as usize;
                let lu = z * self.rr(0.8, 1.5);
                self.peli(e, z * 0.8, q, lu, Some((de, -0.5)), 0.0036, b0, h, b);
            } else if ty < 0.85 {
                let f = self.fre(6.0);
                self.bolla(e, z * 0.85, f, Bo { d: Some(de), e: 0.8, ..bo });
            } else {
                let [a, bb] = orto(de);
                self.griglia((26.0 * dt).round() as usize, (9.0 * dt).round() as usize, &|u, v| {
                    let (sa, ca) = (u * 6.2832).sin_cos();
                    let q = z * 1.2 * (0.55 + 0.45 * (v * 3.6).cos());
                    som(som(som(e, a, ca * q), bb, sa * q), de, z * 0.75 * (v * 3.6).sin())
                }, b0, Q::N(h), Q::N(b), Q::N(0.0), true);
                self.peli(e, z * 0.95, (200.0 * dt).round() as usize, z * 0.8, Some((de, -0.7)), 0.0034, b0, h, b);
            }
        }
    }
    fn dita(&mut self, k: f64) {
        let sl = self.sl;
        let n = self.quanti(210.0 * k);
        let f = self.fre(8.0);
        self.bolla([0.0, -0.35, 0.0], 0.5, f, Bo { h: Some(0.03), d: Some([0.0, 1.0, 0.0]), e: 0.6, ..BO });
        for i in 0..n {
            let t = (i as f64 + 0.5) / n as f64;
            let y = 1.0 - t * 1.12;
            let a = i as f64 * 2.39996;
            let q = (1.0 - y * y).max(0.0).sqrt();
            let d = nor([q * a.cos() * 1.25 + self.rr(-0.1, 0.1), y.max(-0.05) * 0.9 + self.rr(-0.05, 0.12), q * a.sin() + self.rr(-0.1, 0.1)]);
            let c = [d[0] * 0.62, d[1] * 0.5 - 0.32, d[2] * 0.55];
            let z = self.rr(0.052, 0.092) * (1.0 + self.vari * self.rr(-0.35, 0.5));
            let (f, e) = (self.fre(4.4), self.rr(1.7, 3.6) * sl);
            self.bolla(som(c, d, 0.1), z, f, Bo { d: Some(d), e, c: Some(c), b: 0.05 + t * 0.3, am: 0.4, fr: 1.7, h: None });
            if self.r.n() < 0.4 {
                let e = nor(som(d, self.sfera(), 0.7));
                let (f, al) = (self.fre(3.6), self.rr(1.4, 2.4));
                self.bolla(som(c, d, 0.18 * sl), z * 0.72, f, Bo { d: Some(e), e: al, c: Some(c), b: 0.2 + t * 0.3, am: 0.4, ..BO });
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn ramo(&mut self, p: V3, d: V3, l: f64, w: f64, liv: i32, b: f64, h: f64, p0: V3) {
        let m = (((3.0 + l * 9.0) * self.dt).round() as usize).max(3);
        let (mut q, mut e, mut pt) = (p, d, vec![p]);
        for _ in 0..m {
            e = nor(som(som(e, self.sfera(), 0.16 * (0.5 + self.rug)), [0.0, 1.0, 0.0], 0.05));
            q = som(q, e, l / m as f64);
            pt.push(q);
        }
        let ra: Vec<f64> = (0..=m).map(|j| w * (1.0 - 0.38 * j as f64 / m as f64)).collect();
        self.tubo(&pt, &ra, (((4.0 + w * 70.0) * self.dt.sqrt()).round() as usize).max(4), p0, h, b);
        let f = self.fre(2.0);
        self.bolla(q, w * 0.66, f, Bo { c: Some(p0), h: Some(h), b: b + 0.03, ..BO });
        if liv <= 0 { return; }
        let nn = if self.r.n() < 0.35 { 3 } else { 2 };
        for _ in 0..nn {
            let [x, y] = orto(e);
            let (a, ap) = (self.rr(0.0, 6.283), self.rr(0.35, 0.85));
            let l2 = l * self.rr(0.62, 0.9);
            self.ramo(q, nor(som(som(e, x, a.cos() * ap), y, a.sin() * ap)), l2, w * 0.72, liv - 1, b + 0.11, h, p0);
        }
        if self.r.n() < 0.5 && liv > 1 {
            let [x, y] = orto(e);
            let a = self.rr(0.0, 6.283);
            self.ramo(pt[m >> 1], nor(som(som(e, x, a.cos()), y, a.sin())), l * 0.6, w * 0.55, liv - 2, b + 0.1, h, p0);
        }
    }
    fn rami(&mut self, k: f64) {
        let n = self.quanti(7.0 * k).max(2);
        for i in 0..n {
            let a = i as f64 * 2.4 + self.rr(-0.4, 0.4);
            let t = (i as f64 / n as f64).sqrt();
            let p0 = [a.cos() * t * 0.3, -0.85, a.sin() * t * 0.3];
            let (l, w) = (self.rr(0.34, 0.5) * self.sl, self.rr(0.05, 0.075));
            let h = self.r.n();
            self.ramo(p0, nor([a.cos() * t * 0.9, 1.0, a.sin() * t * 0.9]), l, w, if k < 1.0 { 2 } else { 4 }, 0.0, h, p0);
        }
    }
    fn cervello(&mut self) {
        let g = self.geo(((62.0 * self.dt * if self.xs < 1.0 { 0.42 } else { 1.0 }).round() as usize).max(8));
        let s = self.rr(0.0, 99.0);
        let (j, ss, k0, sl) = (self.irr * 0.4 / (62.0 * self.dt), self.s, 0.28 * self.rug * self.q.sqrt(), self.sl);
        let pieghe = |u: V3| {
            let w = [noi(u[0] * 1.7 + s, u[1] * 1.7, u[2] * 1.7), noi(u[0] * 1.7, u[1] * 1.7 + s, u[2] * 1.7), noi(u[0] * 1.7, u[1] * 1.7, u[2] * 1.7 + s)].map(|x| x * 1.5);
            let n = noi(u[0] * 3.9 + w[0] + s, u[1] * 3.9 + w[1], u[2] * 3.9 + w[2]);
            (1.13 - (n * n + 0.017).sqrt()).max(0.0).powf(2.6)
        };
        let p: Vec<V3> = g.0.iter().enumerate().map(|(i, u)| {
            let v = nor(std::array::from_fn(|k| u[k] + (hh(i as i32, ss, k as i32 + 1) - 0.5) * 2.0 * j));
            let q = 0.8 + k0 * pieghe(v) + 0.09 * noi(v[0] * 1.6 + s, v[1] * 1.6, v[2] * 1.6);
            [v[0] * q * 1.12, v[1] * q * 0.82 * sl, v[2] * q]
        }).collect();
        self.mette(&p, &[], &g.1, [0.0; 3], Q::F(&|p, _| 0.5 + 0.5 * noi(p[0] * 1.5 + s, p[1] * 1.5, p[2] * 1.5)), Q::F(&|p, _| 0.25 * (p[1] + 0.9)), Q::N(10.0));
    }
    fn radiolario(&mut self) {
        let _ = self.rr(0.0, 99.0);
        let dt = self.dt;
        for (q, f, h) in [(0.46, (5.0 * dt).round().max(2.0), 0.1), (0.74, (9.0 * dt).round().max(3.0), 0.45)] { self.bolla([0.0; 3], q, f as usize, Bo { am: 0.12, h: Some(h), b: h * 0.4, ..BO }); }
        let n = self.quanti(34.0);
        for i in 0..n {
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let a = i as f64 * 2.39996;
            let q = (1.0 - y * y).sqrt();
            let d = [q * a.cos(), y, q * a.sin()];
            let l = self.rr(0.3, 0.62) * self.sl * (1.0 + self.vari * self.rr(-0.5, 0.5));
            let b = som([0.0; 3], d, 0.7);
            let pt: Vec<V3> = (0..=7).map(|j| som(b, d, l * j as f64 / 7.0)).collect();
            let h = self.r.n();
            let ra: Vec<f64> = (0..=7).map(|j| 0.038 * (1.0 - j as f64 / 7.2)).collect();
            self.tubo(&pt, &ra, 5, b, h, 0.4);
            let f = self.fre(3.0);
            self.bolla(b, 0.075, f, Bo { h: Some(h), b: 0.35, ..BO });
            if self.r.n() < 0.5 { self.peli(som(b, d, l * 0.62), 0.02, (26.0 * dt).round() as usize, 0.12, None, 0.003, b, h, 0.5); }
        }
    }
    /// un fondale con sopra tutte le altre forme in piccolo
    fn barriera(&mut self) {
        let s = self.rr(0.0, 99.0);
        let rug = self.rug;
        let al = move |x: f64, z: f64| -0.62 + 0.3 * noi(x * 0.7 + s, z * 0.7, s) + 0.12 * rug * noi(x * 2.1, z * 2.1 + s, 1.0) + 0.05 * rug * noi(x * 6.0, z * 6.0, s);
        let m = ((120.0 * self.dt.sqrt()).round() * 1.6) as usize;
        self.griglia(m, m, &|u, v| { let (x, z) = ((u - 0.5) * 11.5, (v - 0.5) * 11.5); [x, al(x, z), z] }, [0.0; 3], Q::F(&|p, _| 0.5 + 0.5 * noi(p[0] * 0.9 + s, 3.0, p[2] * 0.9)), Q::F(&|p, _| 0.05 + p[0].hypot(p[2]) * 0.07), Q::N(10.0), false);
        let n = self.quanti(60.0);
        for i in 0..n {
            let a = i as f64 * 2.39996 + self.rr(-0.3, 0.3);
            let q = 0.35 + 4.0 * ((i as f64 + 0.3) / n as f64).sqrt();
            let (x, z) = (a.cos() * q, a.sin() * q);
            let k = self.rr(0.34, 0.78) * (1.0 + self.vari * self.rr(-0.3, 0.4));
            (self.xo, self.xs, self.xb) = ([x, al(x, z) + k * 0.62, z], k, 0.1 + q * 0.09);
            self.xh = self.r.n();
            match (self.r.n() * 6.0) as usize {
                0 => self.cavolfiore(0.3),
                1 => self.dita(0.28),
                2 => self.anemoni(0.3),
                3 => self.rami(0.5),
                4 => self.cervello(),
                _ => {
                    let d = 20.0 * self.dt;
                    self.calice([0.0, -0.4, 0.0], 0.9, 0.6, 0.0, 6.2832, d * 4.0, d, 0.0, 1.0);
                    self.calice([0.1, -0.38, 0.0], 0.6, 0.7, 1.0, 4.0, d * 3.0, d * 0.8, 0.2, 1.0);
                }
            }
            if self.v.len() > VMAX { break; }
        }
        (self.xo, self.xs, self.xb, self.xh) = ([0.0; 3], 1.0, 0.0, -1.0);
    }
}

/// un animale marino come sta in data/mari.bin: i quadrilateri, e quanti restano senza i dettagli minuti
struct Animale { v: Vec<[f32; 3]>, n: Vec<[f32; 3]>, w: Vec<[f32; 4]>, g: Vec<u8>, q: Vec<[u32; 4]>, base: usize }
/// quattro blocchi: vertici, quadrilateri, quadrilateri di base, byte; poi gzip con posti e indici a differenze
fn animale(i: usize) -> &'static Animale {
    static A: [std::sync::OnceLock<Animale>; 4] = [const { std::sync::OnceLock::new() }; 4];
    A[i].get_or_init(|| {
        let mut b: &[u8] = include_bytes!("../data/mari.bin");
        let u = |b: &[u8], k: usize| u32::from_le_bytes(b[k * 4..k * 4 + 4].try_into().unwrap()) as usize;
        for _ in 0..i { b = &b[16 + u(b, 3)..]; }
        let (n, q, base) = (u(b, 0), u(b, 1), u(b, 2));
        let mut d = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&b[16..16 + u(b, 3)]), &mut d).expect("modelli marini");
        let zz = |x: u32| (x >> 1) as i32 ^ -((x & 1) as i32);
        let mut o = 0;
        let mut v = vec![[0f32; 3]; n];
        for c in 0..3 {
            let mut a = 0;
            for j in 0..n { a += zz(d[o + j] as u32 | (d[o + n + j] as u32) << 8); v[j][c] = (a as f32 / 16383.0 * 2.2 - 1.1) * [0.8, 0.88, 0.74, 0.8][i]; }
            o += 2 * n;
        }
        let mut w = vec![[0f32; 4]; n];
        for c in 0..4 { for j in 0..n { w[j][c] = d[o + j] as f32 / 255.0; } o += n; }
        let g = d[o..o + n].to_vec();
        o += n;
        let mut f = vec![[0u32; 4]; q];
        for c in 0..4 {
            let mut a = 0;
            for j in 0..q {
                let x = zz(d[o + j] as u32 | (d[o + q + j] as u32) << 8 | (d[o + 2 * q + j] as u32) << 16);
                if c > 0 { f[j][c] = (f[j][0] as i32 + x) as u32; } else { a += x; f[j][0] = a as u32; }
            }
            o += 3 * q;
        }
        let mut nn = vec![[0.0; 3]; n];
        for k in &f {
            let [a, b, c, e] = k.map(|x| v[x as usize].map(|x| x as f64));
            let x = cro(som(c, a, -1.0), som(e, b, -1.0));
            for i in k { nn[*i as usize] = som(nn[*i as usize], x, 1.0); }
        }
        Animale { v, n: nn.into_iter().map(|x| nor(x).map(|x| x as f32)).collect(), w, g, q: f, base }
    })
}
/// aC: lungo il corpo, pinna, fase, banda; aK: nascita, tipo
fn marino(i: usize, p: &Pianta) -> Vec<Vert> {
    let m = animale(i);
    let (slan, s) = (p.v[4] as f32, (p.seme % 997) as i32);
    // il primo vertice di ogni triangolo sta di fronte alla diagonale, che cosi' non si disegna
    m.q[..if p.poco { m.base } else { m.q.len() }].iter().flat_map(|k| [0, 1, 3, 2, 3, 1].map(|t| k[t] as usize)).map(|k| {
        let (v, n, w) = (m.v[k], m.n[k], m.w[k]);
        [v[0], v[1] * slan, v[2], n[0], n[1], n[2], w[0], w[1], w[2], hh(m.g[k] as i32, i as i32, s) as f32, w[3], 10.0]
    }).collect()
}

fn costruisci(p: &Pianta) -> Vec<Vert> {
    if p.fan >= MARE { return marino(p.fan - MARE, p); }
    let [q, dt, irr, rug, sl, vari] = p.v;
    let mut g = Gen { v: Vec::new(), r: Caso32(p.seme), s: (p.seme % 997) as i32, irr, rug, q, dt, sl, vari, xo: [0.0; 3], xs: 1.0, xb: 0.0, xh: -1.0, geo: HashMap::new() };
    match p.fan {
        0 => g.cavolfiore(1.0),
        1 => g.coppa(),
        2 => g.anemoni(1.0),
        3 => g.dita(1.0),
        4 => g.rami(1.0),
        5 => g.cervello(),
        6 => g.radiolario(),
        _ => g.barriera(),
    }
    let mut v = g.v;
    if p.fan != BARRIERA {
        // al centro e a misura
        let (mut a, mut b) = ([9f32; 3], [-9f32; 3]);
        for x in &v { for j in 0..3 { a[j] = a[j].min(x[j]); b[j] = b[j].max(x[j]); } }
        let c: [f32; 3] = std::array::from_fn(|j| (a[j] + b[j]) / 2.0);
        let k = 2.1 / (b[0] - a[0]).max((b[1] - a[1]) * 1.15).max(b[2] - a[2]).max(1e-3);
        for x in &mut v { for j in 0..3 { x[j] = (x[j] - c[j]) * k; x[6 + j] = (x[6 + j] - c[j]) * k; } }
    }
    v
}

// ---------- disegno ----------

/// numeri dello shader: gruppi da quattro come nella pagina, sedici bande, cinque colori
const GRUPPI: usize = 13;
const NU: usize = (GRUPPI + 4 + 5) * 4;
const SH: &str = r#"
struct U { cam: vec4<f32>, rot: vec4<f32>, d: vec4<f32>, no: vec4<f32>, w: vec4<f32>, we: vec4<f32>, o: vec4<f32>, t: vec4<f32>, e: vec4<f32>, f: vec4<f32>, s: vec4<f32>, cy: vec4<f32>, ma: vec4<f32>, B: array<vec4<f32>, 4>, C: array<vec4<f32>, 5> };
// cam: distanza, focale, aspetto, altezza della mira | rot: giro, inclinazione, rollio, torsione | d: gonfiore, spettro, esplosione, vita
// no: increspatura, scala, tempo, forza dell'onda | w, we: raggio e forza delle onde | o: copia (posto, misura)
// t: spessore, tratto, livelli, limite dove e' fitto | e: contorno, lontananza, corpo, luce | f: fuoco, nebbia da, nebbia a, intensita'
// cy: verso e inclinazione della copia, 1 = maglia a quadrilateri | ma: animale (1..4), fase, ampiezza, scatto del kick
// s: scorrimento dei livelli, varieta', spettro in luce, nascita | jj: spostamento del quadro
@group(0) @binding(0) var<uniform> u: U;
struct J { x: f32, y: f32, z: f32, w: f32 };
@group(0) @binding(1) var<uniform> jj: J;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) b: vec3<f32>, @location(1) n: vec3<f32>, @location(2) p: vec3<f32>, @location(3) z: vec2<f32>, @location(4) k: vec4<f32>, @location(5) @interpolate(flat) h: f32 };
fn r1(n: f32) -> f32 { return fract(sin(n * 12.9898) * 43758.5453); }
fn h3(q: vec3<f32>) -> f32 { var p = fract(q * vec3<f32>(0.1031, 0.1030, 0.0973)); p += dot(p, p.yxz + 33.33); return fract((p.x + p.y) * p.z); }
fn n3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    var x: array<f32, 8>;
    for (var k = 0; k < 8; k++) { x[k] = h3(i + vec3<f32>(vec3<i32>(k & 1, (k >> 1u) & 1, k >> 2u))); }
    return mix(mix(mix(x[0], x[1], f.x), mix(x[2], x[3], f.x), f.y), mix(mix(x[4], x[5], f.x), mix(x[6], x[7], f.x), f.y), f.z);
}
fn ru(a: f32) -> mat2x2<f32> { let c = cos(a); let s = sin(a); return mat2x2<f32>(c, s, -s, c); }
// il nuoto: pesce, polpo, cavalluccio, medusa. w lungo il corpo, f pinna o ombrello, h fase del pezzo
struct Nu { p: vec3<f32>, gk: f32 };
fn nuota(p0: vec3<f32>, n: vec3<f32>, w: f32, f: f32, h: f32) -> Nu {
    var p = p0;
    let A = u.ma.z;
    let q = u.ma.y;
    let sc = u.ma.w;
    var gk = 1.0; // le parti sottili si gonfiano poco
    if (u.ma.x < 1.5) {
        gk = 1.0 - 0.85 * f;
        let o = q * 2.6 - w * 3.4;
        p.z += A * sin(o) * (0.02 + w * 0.2) + A * f * (0.05 * sin(q * 3.9 + p.x * 9.0 + p.y * 6.0) + 0.035 * sin(q * 2.1 + p.y * 11.0));
        p.x += A * 0.012 * w * cos(o * 2.0);
        p.y += A * 0.03 * sin(q * 0.55);
        p.z += A * 0.03 * f * sc * sin(p.x * 14.0);
    } else if (u.ma.x < 2.5) {
        gk = mix(1.0, 0.2, w);
        let W = w * w * (1.6 - 0.6 * w);
        let d = normalize(p.xz + vec2<f32>(1e-4));
        let l = vec2<f32>(-d.y, d.x);
        let a = h * 6.2831;
        p.y += A * W * (0.17 * sin(q * 1.05 - w * 4.6 + a * 3.0) + 0.06 * sin(q * 2.1 - w * 9.0 + a * 5.0));
        let x = A * W * (l * 0.17 * sin(q * 0.8 - w * 4.1 + a * 2.0) - d * 0.13 * max(0.0, sin(q * 0.62 + a)) * w - d * 0.10 * sc);
        p += vec3<f32>(x.x, 0.0, x.y) + n * A * f * (0.045 * sin(q * 1.25) + 0.05 * sc);
        p.y += A * (0.022 * sin(q * 0.6) + 0.05 * sc * (1.0 - w));
    } else if (u.ma.x < 3.5) {
        gk = 1.0 - 0.6 * max(w, f);
        let W = w * w;
        p.x += A * (0.10 * W * sin(q * 0.8 - w * 2.6) + 0.02 * sin(q * 0.5));
        p.z += A * (0.13 * W * cos(q * 0.63 - w * 2.2) + 0.03 * w * sc);
        p.y += A * (0.035 * sin(q * 0.7) + 0.03 * sc);
        p.z += A * f * select(0.03 * sin(q * 1.7 + p.y * 17.0 + p.x * 9.0), 0.075 * sin(q * 11.0 - p.y * 34.0), h > 0.5);
    } else {
        // colpo rapido, ripresa lenta; i tentacoli lo sentono in ritardo
        gk = select(select(1.0, 0.3, w > 0.003), 0.06, h > 0.01);
        let s0 = 0.5 + 0.5 * sin(q * 1.7 + 0.9 * sin(q * 1.7));
        let e0 = 0.5 + 0.5 * sin(q * 1.7 - w * 3.6 + 0.9 * sin(q * 1.7 - w * 3.6));
        let s = s0 * s0;
        let e = e0 * e0;
        let g = f * f * exp(-w * 3.0);
        let a = h * 6.2831;
        let rd = vec3<f32>(p.x, 0.0, p.z);
        p -= rd * A * (0.27 * s + 0.16 * sc) * g;
        p.y -= A * (0.10 * s + 0.05 * sc) * g;
        p.y += A * (0.10 * sin(q * 1.7 - 1.1) + 0.05 * sc);
        p += rd * A * 0.05 * f * sin(atan2(rd.z, rd.x + 1e-4) * 7.0 + q * 1.3) * step(w, 0.003);
        if (w > 0.003) {
            let W = w * (1.5 - 0.5 * w);
            if (h > 0.01) {
                p.x += A * W * (0.17 * sin(q * 0.9 - w * 6.2 + a) + 0.05 * sin(q * 2.0 - w * 13.0 + a * 3.0));
                p.z += A * W * 0.17 * cos(q * 0.77 - w * 5.6 + a * 1.7);
                p.y += A * 0.16 * w * e;
            } else {
                p -= rd * A * 0.20 * e * (0.4 + w);
                p.x += A * W * 0.11 * sin(q * 0.8 - w * 4.4);
                p.z += A * W * 0.11 * cos(q * 0.66 - w * 4.0);
                p.y += A * 0.11 * w * e;
                p += n * A * 0.022 * sin(q * 2.3 + p.y * 17.0 + atan2(p0.z, p0.x + 1e-4) * 5.0);
            }
        }
    }
    return Nu(p, gk);
}
@vertex fn vs_m(@builtin(vertex_index) vi: u32, @location(0) aP: vec3<f32>, @location(1) aN: vec3<f32>, @location(2) aC: vec4<f32>, @location(3) aK: vec2<f32>) -> VO {
    var o: VO;
    let id = vi % 3u;
    let tri = f32(vi / 3u);
    o.b = vec3<f32>(f32(id == 0u), f32(id == 1u), f32(id == 2u));
    // ogni pezzo nasce al suo momento
    var t = clamp((u.s.w * 1.35 - aK.x) / 0.35, 0.0, 1.0);
    t = t * t * (3.0 - 2.0 * t);
    let sup = aK.y >= 10.0;
    let ti = select(aK.y, aK.y - 10.0, sup);
    let bf = clamp(aC.w, 0.0, 0.999) * 15.0;
    let bi = i32(bf);
    let lv = mix(u.B[bi / 4][bi % 4], u.B[min(15, bi + 1) / 4][min(15, bi + 1) % 4], fract(bf));
    var p = aP;
    var n = aN;
    var c = aC.xyz;
    let T = u.no.z;
    var gk = 1.0;
    if (u.ma.x > 0.5) {
        let x = nuota(p, n, c.x, c.y, c.z);
        p = x.p;
        gk = x.gk;
        c = vec3<f32>(0.0);
    }
    if (sup) { p += n * gk * (u.d.y * lv * 0.22 + u.d.x * 0.12) * t - n * (1.0 - t) * 0.25; }
    else { p = c + (p - c) * t * (1.0 + u.d.x * (0.3 + 0.5 * r1(aC.w * 91.0)) + u.d.y * lv * 0.75); }
    if (ti >= 2.0) {
        let w = ti - 2.0;
        p += n * w * (u.d.y * lv * 0.12 + u.d.x * 0.05);
        p += w * 0.035 * u.d.w * vec3<f32>(sin(T * 2.1 + p.y * 7.0 + aC.w * 20.0), cos(T * 1.7 + p.x * 6.0), sin(T * 1.9 + p.z * 8.0));
    }
    p += n * (n3(p * u.no.y + vec3<f32>(0.0, T * 0.35, 0.0)) - 0.5) * u.no.x * 0.55;
    let ond = u.d.w * 0.045 * max(0.0, p.y + 0.7) * vec2<f32>(sin(T * 0.8 + p.y * 1.7 + aC.w * 2.0), cos(T * 0.63 + p.y * 1.3 + aC.w * 3.0));
    p += vec3<f32>(ond.x, 0.0, ond.y);
    let d = length(p);
    var wa = 0.0;
    for (var i = 0; i < 4; i++) { let q = (d - u.w[i]) * 6.5; wa += u.we[i] * exp(-q * q); }
    p += n * gk * wa * u.no.w * 0.13;
    if (u.d.z > 0.001) {
        let r = vec3<f32>(r1(tri + 0.1), r1(tri + 0.4), r1(tri + 0.7)) * 2.0 - 1.0;
        let q = r1(tri * 0.37 + 3.0);
        p += (normalize(c + p * 0.4 + 1e-3) + r * 0.8) * u.d.z * q * q * 1.1;
    }
    var m = ru(u.rot.w * p.y);
    var a = m * p.xz;
    p = vec3<f32>(a.x, p.y, a.y);
    a = m * n.xz;
    n = vec3<f32>(a.x, n.y, a.y);
    o.p = p;
    if (u.cy.x != 0.0 || u.cy.y != 0.0) {
        m = ru(u.cy.y);
        p = vec3<f32>(m * p.xy, p.z);
        n = vec3<f32>(m * n.xy, n.z);
        m = ru(u.cy.x);
        a = m * p.xz;
        p = vec3<f32>(a.x, p.y, a.y);
        a = m * n.xz;
        n = vec3<f32>(a.x, n.y, a.y);
    }
    p = p * u.o.w + u.o.xyz;
    p.y -= u.cam.w;
    m = ru(u.rot.x);
    a = m * p.xz;
    p = vec3<f32>(a.x, p.y, a.y);
    a = m * n.xz;
    n = vec3<f32>(a.x, n.y, a.y);
    m = ru(u.rot.y);
    p = vec3<f32>(p.x, m * p.yz);
    n = vec3<f32>(n.x, m * n.yz);
    m = ru(u.rot.z);
    p = vec3<f32>(m * p.xy, p.z);
    n = vec3<f32>(m * n.xy, n.z);
    let w = u.cam.x - p.z;
    o.n = vec3<f32>(n.xy, dot(n, -normalize(vec3<f32>(p.xy, p.z - u.cam.x))));
    o.z = vec2<f32>(p.z, w);
    // onda, banda, orlo, peluria
    o.k = vec4<f32>(wa * min(1.0, u.no.w), lv, select(0.0, ti, ti < 1.5), select(0.0, ti - 1.0, ti >= 2.0));
    o.h = aC.w;
    let N = 0.06;
    let F = 40.0;
    o.pos = vec4<f32>(p.x * u.cam.y / u.cam.z + jj.x * w, p.y * u.cam.y + jj.y * w, ((w * (F + N) - 2.0 * F * N) / (F - N) + w) * 0.5, w);
    if (t <= 0.002) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    return o;
}
fn tratto(d: f32, t: f32) -> f32 { return 1.0 - ss(max(0.0, t - 0.6), t + 0.6, d); }
@fragment fn fs_m(i: VO) -> @location(0) vec4<f32> {
    let fw = fwidth(i.b) + 1e-6;
    let m = i32(u.t.y + 0.5);
    // niente diagonali: con la maglia aperta, e negli animali
    let qd = m == 1 || u.cy.z > 0.5;
    var y = i.p.y;
    if (m == 5) { y = dot(i.p, vec3<f32>(0.62, 0.35, 0.7)); }
    y = y * u.t.z + u.s.x;
    let f = fwidth(y) + 1e-6;
    let t = u.t.x;
    let mf = max(fw.x, max(fw.y, fw.z));
    let e = i.b / fw;
    var l = 0.0;
    if (m < 2 || m == 4 || m == 6) {
        l = tratto(select(min(e.x, min(e.y, e.z)), min(e.y, e.z), qd), t * 0.5);
        l = mix(l, min(u.t.w, t * (fw.x + fw.y + fw.z) * select(0.5, 0.33, qd)), ss(0.22, 0.6, mf));
        l = min(l, mix(1.0, u.t.w, ss(0.12, 0.3, mf)));
    }
    if (m == 2) {
        let q = min(length((i.b - vec3<f32>(1.0, 0.0, 0.0)) / fw), min(length((i.b - vec3<f32>(0.0, 1.0, 0.0)) / fw), length((i.b - vec3<f32>(0.0, 0.0, 1.0)) / fw)));
        l = min(tratto(q, t * 1.7), mix(1.0, u.t.w, ss(0.2, 0.6, mf)));
    }
    if (m >= 3 && m != 6) {
        let k = mix(tratto(abs(fract(y - 0.5) - 0.5) / f, t * 0.7), min(u.t.w, t * f * 1.4), ss(0.25, 0.7, f));
        l = select(k, max(l * 0.4, k), m == 4);
    }
    let nz = abs(i.n.z) / max(0.001, length(i.n));
    let ri = pow(max(1.0 - nz, 0.0), 3.0);
    if (m == 6) { l *= 0.15 + 0.85 * ss(0.45, 0.95, 1.0 - nz); }
    l = max(l, min(1.0, i.k.z * u.e.x * 1.2) * 0.9);
    if (i.k.w > 0.9) { l = mix(0.3, 0.8, i.k.w - 1.0); }
    // vicino pieno, lontano sfumato
    let fd = mix(1.0, ss(u.f.z, u.f.y, i.z.y), u.e.y);
    let c = mix(mix(u.C[4].rgb, u.C[2].rgb, ss(0.0, 0.6, fd)), u.C[3].rgb, clamp(i.k.x * 1.1 + i.k.y * u.s.z + ri * u.e.x * 0.35, 0.0, 1.0));
    let I = (0.95 + ri * u.e.x * 1.1 + i.k.z * u.e.x * 0.6) * (1.0 + (i.h - 0.5) * u.s.y) + i.k.x * 0.9 + i.k.y * u.s.z * 0.8;
    let q = c * l * I * fd * u.e.w;
    if (u.f.w < 1.0) { return vec4<f32>(q * u.f.w, 0.0); }
    let b = u.C[0].rgb * 0.9 + u.C[1].rgb * u.e.z * (0.12 + 0.55 * max(0.0, dot(normalize(i.n), normalize(vec3<f32>(-0.4, 0.7, 0.6)))) + 0.6 * ri + i.k.x * 0.5) * fd;
    return vec4<f32>(b + q, clamp(0.5 + (i.z.x - u.f.x) * 0.2, 0.02, 0.98));
}
"#;
fn sorgente() -> String { format!("{}{SH}", pagina::BASE) }

const ZF: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
struct Filo { bgl: wgpu::BindGroupLayout, pieno: wgpu::RenderPipeline, nascosto: wgpu::RenderPipeline }
impl Filo {
    fn new(device: &wgpu::Device) -> Self {
        let e = |binding, dinamico| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dinamico, min_binding_size: None }, count: None };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("wireframe"), entries: &[e(0, true), e(1, false)] });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("wireframe"), source: wgpu::ShaderSource::Wgsl(sorgente().into()) });
        let somma = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let pipe = |c, scrive, blend| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wireframe"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &m, entry_point: Some("vs_m"), compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2] })],
            },
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_m"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: F16, blend, write_mask: wgpu::ColorWrites::ALL })] }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: ZF, depth_write_enabled: Some(scrive), depth_compare: Some(c), stencil: Default::default(), bias: Default::default() }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pieno: pipe(wgpu::CompareFunction::Less, true, None), nascosto: pipe(wgpu::CompareFunction::Greater, false, Some(wgpu::BlendState { color: somma, alpha: somma })), bgl }
    }
}

/// quanti disegni al massimo: eco, nove copie, nove copie per le linee nascoste
const DISEGNI: usize = 19;
const PASSO: usize = 512;
/// quanti vertici si caricano a fotogramma: 6 MB
const PEZZO: usize = 125_000;

/// maglia che sale sulla scheda: dati, buffer, quanti vertici gia' mandati, forma nuova o ritocco
/// una copia: posto e misura, verso e inclinazione, nuoto
type Copia = ([f64; 4], [f64; 2], [f64; 4]);
struct Salita { v: Vec<Vert>, b: wgpu::Buffer, fatti: usize, nuovo: bool, fan: usize }

struct Ch {
    lente: Lente,
    prof: Tx,
    ub: wgpu::Buffer,
    jb: wgpu::Buffer,
    maglia: Option<(wgpu::Buffer, u32, usize)>,
    chiedi: mpsc::Sender<(Pianta, bool)>,
    arriva: mpsc::Receiver<(Vec<Vert>, bool, usize)>,
    attesa: bool,
    salita: Option<Salita>,
    /// l'ultima pianta chiesta, e se quella da chiedere e' una forma nuova
    chiesta: Option<Pianta>,
    nuovo: bool,
    /// forma di adesso (la regia la cambia da sola) e quella scelta dall'utente
    fan: usize,
    scelta: f32,
    semi: u32,
    z: [f32; MAXP],
    /// nascita 0..1, tempo dall'ultimo cambio
    g: f64,
    tenuta: f64,
    onde: [f64; 4],
    io: usize,
    to: f64,
    tl: f64,
    tn: f64,
    giro: f64,
    /// fase del nuoto
    nuoto: f64,
    gt: f64,
    bande: [f64; 16],
    picchi: [f64; 16],
    /// secondi dall'ultimo suono
    muto: f64,
    kick: f32,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f64 { self.z[Wireframe::ix(k)] as f64 }
    fn ondata(&mut self) { self.io = (self.io + 1) % 4; self.onde[self.io] = 0.0; }
    fn semina(&mut self) { self.semi = (self.caso.n() * 1e9) as u32; self.nuovo = true; }
}

pub struct Gpu {
    kit: Option<(Kit, Filo)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Filo)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
    /// prove: aspetta la maglia e la carica tutta insieme
    #[cfg(test)]
    pub in_fila: bool,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader wireframe".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &lente::passi()), Filo::new(&dev))); });
        Self { kit: None, pronto, chans: HashMap::new(), spettro: None, #[cfg(test)] in_fila: false }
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Wireframe, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, filo)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size: usize| device.create_buffer(&wgpu::BufferDescriptor { label: Some("wireframe"), size: size as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let ((chiedi, lavori), (pronta, arriva)) = (mpsc::channel::<(Pianta, bool)>(), mpsc::channel());
            // finisce da solo quando il canale se ne va
            let _ = std::thread::Builder::new().name("maglia wireframe".into()).spawn(move || while let Ok((p, nuovo)) = lavori.recv() { if pronta.send((costruisci(&p), nuovo, p.fan)).is_err() { break; } });
            let mut c = Ch {
                lente: Lente::new(device, dis), prof: mk(device, dis.0, dis.1, ZF), ub: buf(DISEGNI * PASSO), jb: buf(16), maglia: None, chiedi, arriva, attesa: false, salita: None, chiesta: None, nuovo: true,
                fan: p.g("fan") as usize, scelta: p.g("fan"), semi: 0, z: p.v, g: 0.0, tenuta: 0.0, onde: [9.0; 4], io: 0, to: 0.0, tl: 0.0, tn: 0.0, giro: 0.0, nuoto: 0.0, gt: 0.0, bande: [0.0; 16], picchi: [0.12; 16], muto: 9.0, kick: 1.0,
                tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd, caso: Caso::new(0x3C9D_57E3 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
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
            let (v, m) = (z[Wireframe::ix(k)] as f64, mm(k));
            match k {
                "gon" | "nois" => v + m * 0.7,
                "spet" => v + m,
                "esp" => v + m * 0.55,
                "tor" => v + m * 1.4,
                "th" => v * (1.0 + m * 1.8),
                "lumi" => v * (1.0 + m * 1.1),
                "nuoto" | "rim" | "corpo" => v + m * 1.2,
                "zoom" => v * (1.0 + m * 0.35),
                "hid" => (v + m * 0.8).min(1.0),
                "abe" => v + m * 14.0,
                "bag" => v + m * 0.9,
                "dof" => v + m * 0.8,
                "sog" => (v - m * 0.3).max(0.08),
                _ => v,
            }
        };
        let r = p.g("vrate") as f64;
        c.gt = (c.gt + p.g("giro") as f64 * s * r) % 360.0;
        c.tl += s * r;
        c.tn += s * r * p.g("vnoi") as f64;
        c.nuoto += s * r * c.zg("nvel") * (1.0 + 1.8 * ear[3] as f64);
        let gvel = p.g("gvel") as f64;
        if p.g("srot") > 0.0 { c.giro = (c.giro + s * r * (gvel + mm("gvel") * 160.0 * if gvel < 0.0 { -1.0 } else { 1.0 }).to_radians()) % std::f64::consts::TAU; }

        // --- onde dal centro: una per colpo, o da sole quando tace ---
        c.muto = if ear.iter().any(|x| *x > 0.02) { 0.0 } else { c.muto + s };
        for o in &mut c.onde { *o = (*o + s * 1.5 * p.g("vond") as f64).min(9.0); }
        let colpo = ear[3] > c.kick + 0.12;
        c.kick = ear[3];
        if colpo || c.cmd[1] != p.cmd[1] { c.ondata(); }
        if c.muto > 3.0 && p.g("ondA") > 0.0 { c.to += s * r; if c.to > p.g("ondA") as f64 { c.to = 0.0; c.ondata(); } }
        // spettro in sedici bande, ognuna sul suo picco recente
        for i in 0..16 {
            let mut v = 0.0;
            if let Some(x) = &self.spettro {
                let f = |k: i32| ((64.0 * (70.0 * 1.4f64.powi(k) / 40.0).ln() / 300f64.ln()) as usize).min(63);
                let (a, b) = (f(i as i32), f(i as i32 + 1).max(f(i as i32)));
                v = x[a..=b].iter().sum::<f32>() as f64 / (b - a + 1) as f64;
                c.picchi[i] = v.max(0.12).max(c.picchi[i] * (-s / 7.0).exp());
                v = ((v / c.picchi[i] - 0.35).max(0.0) / 0.65).powf(1.6);
            }
            if i < 5 { v = v.max(ear[3] as f64 * (1.0 - i as f64 * 0.12)); }
            c.bande[i] += (v - c.bande[i]) * (1.0 - (-s * if v > c.bande[i] { 32.0 } else { 7.0 }).exp());
        }

        // --- quale forma ---
        if p.g("fan") != c.scelta { c.scelta = p.g("fan"); c.fan = c.scelta as usize; c.semina(); }
        if c.seq != p.seq || c.cmd[0] != p.cmd[0] { c.seq = p.seq; c.semina(); }
        c.cmd = p.cmd;
        let in_viaggio = c.attesa || c.salita.is_some() || c.nuovo;
        if c.g < 1.0 { c.g = (c.g + s * r / (p.g("dur") as f64).max(0.05)).min(1.0); }
        else if p.g("camb") >= 1.0 && !in_viaggio {
            c.tenuta += s;
            if c.tenuta >= p.g("camb") as f64 {
                if p.g("regia") > 0.0 { let k = 1 + (c.caso.n() * (FORME as f32 - 1.01)) as usize; c.fan = (c.fan + k) % FORME; }
                c.semina();
                c.tenuta = 0.0;
            }
        }
        // una richiesta alla volta: se intanto i cursori si muovono, vale l'ultima
        let pianta = Pianta { fan: c.fan, seme: c.semi, v: STRUT.map(|k| p.g(k) as f64), poco: c.fan >= MARE && (p.g("copie") > 1.0 || p.g("det") < 0.6) };
        if !c.attesa && c.salita.is_none() && c.chiesta != Some(pianta) {
            c.attesa = c.chiedi.send((pianta, c.nuovo)).is_ok();
            c.chiesta = Some(pianta);
            c.nuovo = false;
        }
        #[cfg(test)]
        let attende = self.in_fila && c.attesa;
        #[cfg(not(test))]
        let attende = false;
        if let Some((v, nuovo, fan)) = if attende { c.arriva.recv().ok() } else { c.arriva.try_recv().ok() } {
            c.attesa = false;
            let b = device.create_buffer(&wgpu::BufferDescriptor { label: Some("wireframe maglia"), size: (v.len().max(3) * 48) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            c.salita = Some(Salita { v, b, fatti: 0, nuovo, fan });
        }
        if let Some(x) = &mut c.salita {
            let a = (x.fatti + if attende { x.v.len() } else { PEZZO }).min(x.v.len());
            if a > x.fatti { queue.write_buffer(&x.b, x.fatti as u64 * 48, bytemuck::cast_slice(&x.v[x.fatti..a])); }
            x.fatti = a;
            if a == x.v.len() {
                let x = c.salita.take().unwrap();
                c.lente.taglio(kit, g, 0, p.g("smosh") > 0.0 && p.g("mcon") > 0.02);
                if x.nuovo { c.g = p.g("gini") as f64; c.tenuta = 0.0; }
                c.maglia = Some((x.b, x.v.len() as u32, x.fan));
            }
        }

        // --- vista ---
        let (w, h) = (dis.0 as f64, dis.1 as f64);
        let asp = w / h;
        let barr = c.maglia.as_ref().is_some_and(|m| m.2 == BARRIERA);
        let copie = p.g("copie") as usize;
        // animale nella maglia che si vede: 0 pesce, 1 polpo, 2 cavalluccio, 3 medusa
        let mare = c.maglia.as_ref().and_then(|m| m.2.checked_sub(MARE));
        let sm = if asp < 1.0 { (asp * 0.85).max(0.4) } else { 1.0 };
        let zo = eff("zoom") * (1.0 + 0.5 * p.g("avv") as f64 * (1.0 - (c.tl * 0.16).cos())) * if barr { 1.0 } else { sm } / [1.0, 1.35, 1.75, 1.9][copie.min(3)];
        let (vy, vd) = if barr { (-0.35, 4.0) } else { (0.0, 3.5) };
        let d = vd / zo.sqrt();
        let fo = if barr { 2.2 } else { 3.7 } * zo.sqrt();
        let orb = c.zg("orb");
        // gli animali rallentano di profilo e passano in fretta di fronte
        let yaw = c.giro - if mare.is_some() { 0.42 * (2.0 * c.giro).sin() } else { 0.0 } + c.zg("yaw").to_radians();
        let inc = ((c.zg("inc") + if barr { 9.0 } else { 0.0 }).to_radians() + (c.tl * 0.21).sin() * 0.1 * orb).clamp(-1.55, 1.55);
        let (nv, nl) = if barr { (2.6, 8.4) } else { (d - 1.05, d + if copie > 0 { 3.2 } else { 1.3 }) };
        let q = mm("scossa") * 0.09;
        let j = [c.zg("cx") / 1.5 + (c.caso.n() as f64 - 0.5) * q, (c.caso.n() as f64 - 0.5) * q, 0.0, 0.0].map(|x| x as f32);
        queue.write_buffer(&c.jb, 0, bytemuck::cast_slice(&j));

        // --- numeri ---
        let col = c.tinte.mix((c.zg("mix") + mm("mix")).min(1.0) as f32);
        let giro = (p.g("tinta") as f64 + c.gt + mm("tinta") * 120.0).to_radians() as f32;
        let colori: [[f32; 4]; 5] = std::array::from_fn(|i| colore([col[i * 4], col[i * 4 + 1], col[i * 4 + 2]], giro, (p.g("inv") > 0.0) != (mm("inv") > 0.5)));
        let lumi = eff("lumi") * 1.25;
        let cam = [d, fo, asp, vy + c.zg("cy")];
        let rot = [yaw, inc, c.zg("rol").to_radians(), eff("tor") + (c.tl * 0.3).sin() * orb * 0.12];
        let e = [eff("rim"), c.zg("lon"), eff("corpo"), lumi];
        let nasc = [-(c.tl * c.zg("vliv")) % 1000.0, c.zg("vari2"), if p.g("spet") as f64 + mm("spet") > 0.0 { 0.55 } else { 0.0 }, c.g];
        let mut dati = vec![0f32; DISEGNI * PASSO / 4];
        let mut quanti = 0;
        let ma = mare.map_or([0.0; 4], |i| [i as f64 + 1.0, c.nuoto, eff("nuoto") * (0.85 + 0.3 * p.g("vita") as f64), ear[3] as f64]);
        let mut metti = |cam: [f64; 4], rot: [f64; 4], (o, cy, ma): Copia, e: [f64; 4], f: [f64; 4]| {
            let mut u: Vec<f64> = Vec::with_capacity(NU);
            u.extend(cam);
            u.extend(rot);
            u.extend([eff("gon") + 0.05 * c.zg("vita") * (c.tl * 1.1).sin(), eff("spet"), eff("esp").max(0.0), c.zg("vita")]);
            u.extend([eff("nois"), c.zg("nsca"), c.tn, c.zg("onda")]);
            u.extend(c.onde);
            u.extend(c.onde.map(|d| if d < 2.6 { 1.0 - d / 2.6 } else { 0.0 }));
            u.extend(o);
            u.extend([(eff("th") * w.min(h) / 1080.0 * 1.15).max(0.35), p.g("tratto") as f64, c.zg("liv"), c.zg("dlim")]);
            u.extend(e);
            u.extend(f);
            u.extend(nasc);
            u.extend([cy[0], cy[1], if mare.is_some() { 1.0 } else { 0.0 }, 0.0]);
            u.extend(ma);
            u.extend(c.bande);
            u.extend(colori.iter().flatten().map(|x| *x as f64));
            debug_assert_eq!(u.len(), NU);
            for (a, b) in dati[quanti * PASSO / 4..].iter_mut().zip(u) { *a = b as f32; }
            quanti += 1;
        };
        // l'eco: la stessa forma enorme e fioca alle spalle
        let eco = c.zg("eco");
        let con_eco = eco > 0.01 && !barr;
        if con_eco { metti([d * 0.8, fo * 2.1, asp, vy], [yaw * 0.6 + 2.0, inc, 0.4, 0.0], ([0.0, 0.0, 0.0, 1.0], [0.0; 2], ma), [e[0] * 0.4, 0.3, 0.0, lumi * eco * 0.5], [-3.0, nv, nl + 2.0, 1.0]); }
        let posti: Vec<[f64; 4]> = match copie {
            1 => [-1.0f64, 0.0, 1.0].iter().map(|i| [i * 1.75, 0.0, -i.abs() * 0.5, 0.85]).collect(),
            2 => (0..6).map(|i| { let (s, k) = (i as f64 * std::f64::consts::FRAC_PI_3).sin_cos(); [k * 1.9, 0.0, s * 1.9, 0.8] }).collect(),
            3 => (0..9).map(|i| [(i % 3) as f64 * 2.0 - 2.0, 0.0, (i / 3) as f64 * 2.0 - 2.0, 0.88]).collect(),
            _ => vec![[0.0, 0.0, 0.0, 1.0]],
        };
        // ogni animale ha il suo tempo, il suo verso, la sua deriva e la sua sensibilita' al kick
        let k = c.zg("indip");
        let posti: Vec<Copia> = posti.into_iter().enumerate().map(|(i, o)| {
            let Some(f) = mare.filter(|_| copie > 0 && k > 0.005) else { return (o, [0.0; 2], ma) };
            let h = |j: i32| hh(i as i32 + 1, j, 77);
            let s = |j: i32| h(j) * 2.0 - 1.0;
            let w = |a: f64, j: i32| (c.nuoto * a * (1.0 + 0.35 * s(j)) + h(j + 20) * 6.283).sin();
            let dr = [[0.34, 0.16, 0.22], [0.16, 0.07, 0.16], [0.16, 0.26, 0.16], [0.26, 0.46, 0.26]][f];
            let gi = if f == 0 { 0.55 * s(2) + 0.3 * w(0.21, 3) } else { s(2) * 3.1 + 0.35 * w(0.13, 3) };
            let inc = [0.10 * w(0.3, 4), 0.03 * w(0.2, 4), 0.10 * w(0.33, 4), 0.24 * w(0.27, 4)][f];
            (
                [o[0] + k * dr[0] * w(0.19, 5), o[1] + k * (dr[1] * w(0.23, 6) + dr[1] * 0.6 * s(7)), o[2] + k * dr[2] * w(0.17, 8), o[3] * (1.0 + k * 0.2 * s(9))],
                [k * gi, k * inc],
                [ma[0], c.nuoto * (1.0 + k * 0.42 * s(1)) + k * h(10) * 40.0, ma[2] * (1.0 + k * 0.25 * s(11)), ma[3] * (1.0 - k * 0.75 * h(12))],
            )
        }).collect();
        let hid = eff("hid") * if mare.is_some() { 0.4 } else { 1.0 };
        let foc = c.zg("foc");
        for o in &posti { metti(cam, rot, *o, e, [foc, nv, nl, 1.0]); }
        if hid > 0.01 { for o in &posti { metti(cam, rot, *o, e, [foc, nv, nl, hid * 0.6]); } }
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&dati[..quanti * PASSO / 4]));

        // --- disegno ---
        {
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &filo.bgl, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &c.ub, offset: 0, size: std::num::NonZeroU64::new(NU as u64 * 4) }) },
                wgpu::BindGroupEntry { binding: 1, resource: c.jb.as_entire_binding() },
            ] });
            let fondo = wgpu::Color { r: colori[0][0] as f64 * 0.9, g: colori[0][1] as f64 * 0.9, b: colori[0][2] as f64 * 0.9, a: 0.0 };
            let mut giro = |load, tratti: &[(&wgpu::RenderPipeline, std::ops::Range<usize>)]| {
                let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("wireframe"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &c.lente.sc.view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &c.prof.view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                    ..Default::default()
                });
                let Some((b, n, _)) = c.maglia.as_ref().filter(|m| m.1 > 0) else { return };
                r.set_vertex_buffer(0, b.slice(..));
                for (pipe, k) in tratti { r.set_pipeline(pipe); for i in k.clone() { r.set_bind_group(0, &bg, &[(i * PASSO) as u32]); r.draw(0..*n, 0..1); } }
            };
            let (a, b) = (con_eco as usize, con_eco as usize + posti.len());
            if con_eco { giro(wgpu::LoadOp::Clear(fondo), &[(&filo.pieno, 0..1)]); }
            giro(if con_eco { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(fondo) }, &[(&filo.pieno, a..b), (&filo.nascosto, b..quanti)]);
        }
        let caso = c.caso.n();
        let v = Val {
            s, colori: { let mut x = colori; x[4][3] = 2.0; x }, spec: p.g("spec") as f64, ruo: c.zg("ruo"), asse: c.zg("asse"), abe: eff("abe"), bag: eff("bag"), con: c.zg("con"), bit: c.zg("bit"), sog: eff("sog"), lim: c.zg("lim"), gra: c.zg("gra"), vig: c.zg("vig"), so: 0.25, scossa: [0.0; 2],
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
        let mut p = Wireframe::default();
        assert_eq!((p.g("fan"), p.g("vrate"), p.g("smosh"), p.g("ondA")), (1.0, 1.0, 1.0, 7.0));
        p.apply(&json!({ "fan": 6, "nuovo": true, "ondata": true }));
        assert_eq!((p.g("fan"), p.cmd), (6.0, [1, 1, 0, 0]));
        // il modello caricato della pagina qui non c'e'
        p.apply(&json!({ "fan": 12 }));
        assert_eq!(p.g("fan"), 0.0);
        let mut q = Wireframe::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col), (p.v, p.col));
        for (k, i) in [("dbass", "gon"), ("dmid", "nois"), ("dhigh", "lumi"), ("dkick", "zoom")] { assert_eq!(TARGETS[q.g(k) as usize], i); }
        assert!(NU * 4 <= PASSO && PARAMS.len() <= MAXP);
    }

    #[test]
    fn numeri_della_pagina() {
        let mut r = Caso32(12345);
        assert!((r.n() - 0.9797282677609473).abs() < 1e-9 && (r.n() - 0.3067522644996643).abs() < 1e-9);
        assert!((hh(3, -5, 7) - 0.7684994852170348).abs() < 1e-9 && (noi(1.3, -2.7, 0.4) - (-0.36030641901043803)).abs() < 1e-9);
        // la sfera geodetica e' chiusa: 10 f^2 + 2 punti, 20 f^2 facce
        for f in [1, 2, 5, 9] { let g = geodetica(f); assert_eq!((g.0.len(), g.1.len()), (10 * f * f + 2, 60 * f * f), "{f}"); }
    }

    #[test]
    fn maglie() {
        for fan in 0..FORME {
            let t0 = std::time::Instant::now();
            let v = costruisci(&Pianta { fan, seme: 4242, v: [1.0, 1.0, 0.7, 1.0, 1.0, 0.5], poco: false });
            eprintln!("forma {fan}: {} triangoli in {} ms", v.len() / 3, t0.elapsed().as_millis());
            assert!(v.len() > 9000 && v.len() % 3 == 0, "{fan}: {}", v.len());
            assert!(v.iter().flatten().all(|x| x.is_finite()), "{fan}");
            // nascita e banda nei limiti; fuori dalla barriera la forma sta nella misura
            assert!(v.iter().all(|x| (-0.01..=1.01).contains(&x[9]) && x[10] < 1.6 && (fan == BARRIERA || x[..3].iter().all(|q| q.abs() <= 1.06))), "{fan}");
        }
        // al massimo non cresce senza fine
        let v = costruisci(&Pianta { fan: BARRIERA, seme: 7, v: [2.0, 1.8, 1.0, 2.0, 2.0, 1.0], poco: false });
        assert!(v.len() < VMAX + 700_000, "{}", v.len());
        // il polpo in branco lascia a casa le ventose
        let v = |poco| costruisci(&Pianta { fan: MARE + 1, seme: 7, v: [1.0; 6], poco }).len();
        assert_eq!((v(false), v(true)), (64990 * 6, 35090 * 6));
    }

    #[test]
    fn shader_validi() {
        let s = sorgente();
        let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
    }
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_wireframe -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn misura_wireframe() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        g.in_fila = true;
        for (name, v) in [
            ("coppa", json!({})), ("cavolfiore", json!({ "fan": 0 })), ("anemoni", json!({ "fan": 2 })), ("barriera", json!({ "fan": 7 })),
            ("coppa sfocata, mosh", json!({ "dof": 1, "mcon": 0.6, "hid": 0.4 })), ("campo di nove", json!({ "fan": 6, "copie": 3 })),
            ("pesce", json!({ "fan": 8 })), ("polpo", json!({ "fan": 9 })), ("cavalluccio", json!({ "fan": 10 })), ("medusa", json!({ "fan": 11 })), ("sei meduse", json!({ "fan": 11, "copie": 2 })), ("branco di pesci", json!({ "fan": 8, "copie": 3 })), ("nove meduse, nascoste", json!({ "fan": 11, "copie": 3, "hid": 0.5 })),
        ] {
            let mut p = Wireframe::default();
            p.apply(&v);
            p.apply(&json!({ "gini": 1 }));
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
            eprintln!("wireframe {name:20} 3840x2160 {best:6.2} ms");
        }
    }
}
