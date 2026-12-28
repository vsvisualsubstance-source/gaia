//! Tessuto Plexus (28/12/2026): la pagina "Tessuto Plexus" della Regia web v56 (blocco tesdata, tes_plexus) portata
//! nel motore come generatore "plexus". Punti che si muovono su nove forme (nastro, toro, sfera, telo, nuvola,
//! sciami, elica, fiore, reticolo), collegati ai vicini o a una raggiera, con facce e punti a richiesta.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "plexus" in ch.set). L'audio viene dalle bande del
//! motore e parte a zero; col kick parte un urto appena c'e' una sorgente audio. Il motore non riconosce lo snare:
//! il lampo resta come comando. Non ci sono trascinamento e "comandi a colpi".
//!
//! Punti e collegamenti si calcolano con la CPU, in un thread per canale: il motore disegna sempre l'ultima rete
//! pronta e non aspetta mai. Una rete troppo pesante si aggiorna meno spesso, ma non ferma le uscite.

use crate::catena::F16;
use crate::coda::{self, colore, Coda, Fine};
use crate::pagina::{self, Caso, Ctx, Def, Kit, Pag, Par, Tinte, MAXP};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 68] = [
    // Forma
    n("forma", 0.0, 0.0, 8.0), f("np", 900.0, 50.0, 2500.0), n("seme", 3.0, 0.0, 99.0), f("corpo", 0.75, 0.05, 2.0), f("sim", 3.0, 1.0, 12.0), f("irr", 0.5, 0.0, 1.0),
    f("amp", 0.5, 0.0, 1.5), f("freq", 0.8, 0.2, 3.0), f("racc", 0.35, 0.0, 1.0), n("nraz", 4.0, 1.0, 12.0), f("stretto", 1.0, 0.1, 3.0), f("allx", 1.0, 0.3, 2.0),
    f("allz", 1.0, 0.1, 2.0), f("scorri", 0.3, -3.0, 3.0),
    // Collegamenti
    n("lega", 0.0, 0.0, 2.0), f("ldist", 0.5, 0.05, 2.0), f("lmax", 14.0, 1.0, 24.0), f("lhub", 2.5, 0.5, 6.0), n("nhub", 1.0, 1.0, 4.0),
    // Linee
    f("sp", 1.3, 0.1, 8.0), f("esp", 1.8, 0.0, 4.0), f("tmin", 0.45, 0.0, 3.0), f("luce", 1.0, 0.1, 2.0), f("alfa", 0.9, 0.05, 1.0), f("sfum", 0.9, 0.0, 1.0), n("fus", 1.0, 0.0, 1.0),
    // Punti e facce
    n("tipop", 0.0, 0.0, 2.0), f("prag", 1.2, 0.2, 8.0), f("opf", 0.25, 0.0, 1.0),
    // Impulsi
    f("urto", 0.5, 0.0, 2.0), f("lampo", 0.32, 0.0, 2.0), f("vlam", 2.2, 0.3, 8.0),
    // Camera
    f("dist", 4.2, 1.2, 12.0), f("fov", 48.0, 15.0, 100.0), f("yaw", 0.0, -180.0, 180.0), f("elev", 12.0, -90.0, 90.0), f("posx", 0.0, -1.5, 1.5), f("posy", 0.0, -1.0, 1.0),
    f("giroy", 5.0, -60.0, 60.0), f("girox", 0.0, -60.0, 60.0), f("ond", 1.0, 0.0, 3.0), f("neb", 0.7, 0.0, 3.0),
    // Effetti
    f("zoom", 1.0, 1.0, 3.0), f("scia", 0.0, 0.0, 0.98), f("bag", 0.8, 0.0, 3.0), f("sep", 0.0, 0.0, 30.0), f("cont", 1.0, 0.6, 2.5), f("grana", 0.0, 0.0, 0.5),
    f("vign", 0.0, 0.0, 1.0), f("lim", 0.24, 0.03, 0.6),
    // Colore, palette, velocita' generale
    n("inv", 0.0, 0.0, 1.0), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0), f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("vel", 1.0, 0.05, 3.0),
    // spunte: linee, punti, facce
    n("sl", 1.0, 0.0, 1.0), n("sp_", 0.0, 0.0, 1.0), n("sf", 0.0, 0.0, 1.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 19.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 5.0, 0.0, 19.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 6.0, 0.0, 19.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 12.0, 0.0, 19.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 20] = ["", "amp", "corpo", "racc", "scoppio", "ldist", "sp", "prag", "opf", "luce", "vel", "rot", "zoom", "scossa", "scia", "bag", "sep", "tinta", "mix", "inv"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// linee corte, medie, lunghe, lunghissime, fondo
    const COL_A: &'static [&'static str] = &["#fbeaff", "#e070ff", "#5c3cf5", "#22108c", "#000000"];
    const COL_B: &'static [&'static str] = &["#ffe600", "#ff9c00", "#e85410", "#6a1804", "#000000"];
    const CMD: &'static [&'static str] = &["lampo", "urto"];
    fn dopo(_o: &Map<String, Value>, _v: &mut [f32]) {}
}
pub type Plexus = Pag<D>;

/// limiti della pagina: punti, linee, triangoli, vicini tenuti per punto
const MAXN: usize = 2500;
const MAXL: usize = 22000;
const MAXF: usize = 9000;
const VIC: usize = 24;

// ---------- rete (nel suo thread) ----------

/// urto che sposta i punti: posto, raggio, forza
#[derive(Clone, Copy)]
struct Urto { p: [f64; 3], r: f64, f0: f64, f: f64, t: f64 }

/// quello che serve per una rete: valori gia' con la spinta dell'audio
#[derive(Clone)]
struct Compito {
    n: usize, forma: usize, seme: i32, sim: f64, corpo: f64, irr: f64, amp: f64, freq: f64, racc: f64, nraz: usize, stretto: f64, sx: f64, sz: f64, scoppio: f64,
    t: f64, to: f64, urti: Vec<Urto>, lega: usize, l: f64, lmax: usize, lhub: f64, nhub: usize, facce: bool,
    /// da dove si guarda, per mettere in ordine le linee coprenti
    ordina: Option<[f64; 3]>,
}
/// rete pronta: linee (a, quanto e' corta, b, spessore), punti (posto, linea piu' corta), vertici delle facce
#[derive(Default)]
struct Rete { linee: Vec<[f32; 8]>, punti: Vec<[f32; 4]>, facce: Vec<[f32; 8]> }

/// numero a caso fisso (la h1 della pagina)
fn caso(i: i32, s: i32) -> f64 {
    let mut x = (i.wrapping_add(1).wrapping_mul(374761393) ^ s.wrapping_add(11).wrapping_mul(668265263)) as u32;
    x = (x ^ (x >> 13)).wrapping_mul(1274126177);
    (x ^ (x >> 16)) as f64 / 4294967296.0
}
fn fr(x: f64) -> f64 { x - x.floor() }

#[derive(Default)]
struct Fabbrica {
    seme: Option<i32>,
    j: Vec<[f64; 4]>,
    p: Vec<[f64; 4]>,
    /// nodi della raccolta e della raggiera
    nodi: Vec<[f64; 3]>,
    vic: Vec<(f64, u32)>,
    quanti: Vec<usize>,
    testa: Vec<i32>,
    segue: Vec<i32>,
}
const CASE: usize = 8192;
fn casella(x: i32, y: i32, z: i32) -> usize { (x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ z.wrapping_mul(83492791)) as usize & (CASE - 1) }

impl Fabbrica {
    fn punti(&mut self, c: &Compito) {
        let (n, s, t, irr, r0) = (c.n, c.seme, c.t, c.irr, c.corpo);
        if self.seme != Some(s) { self.seme = Some(s); self.j = (0..MAXN as i32).map(|i| std::array::from_fn(|k| caso(i, s * 4 + k as i32))).collect(); }
        let tau = std::f64::consts::TAU;
        let k = c.sim.round().max(1.0);
        let (s1, s2) = (s as f64 * 1.37, s as f64 * 2.11);
        self.nodi = (0..c.nraz as i32).map(|i| {
            let (a, b, v) = (caso(i, s + 91) * tau, caso(i, s + 92) * tau, 0.35 + 0.8 * caso(i, s + 93));
            [(a + t * 0.21 * v).sin() * 1.5 * (b + t * 0.13).cos() * c.sx, (b * 2.0 + t * 0.27 * v).sin() * 0.85, (a * 1.7 + t * 0.19).cos() * 1.1 * c.sz]
        }).collect();
        let ga = 2.6 / c.stretto.max(0.05);
        let lat = (n as f64).cbrt().ceil() as usize;
        self.p.clear();
        for i in 0..n {
            let [j0, j1, j2, j3] = self.j[i];
            let fi = i as f64;
            let u = fr((fi + 0.5) / n as f64 + c.to * 0.02 + (j0 - 0.5) * irr * 0.06);
            let v = fr(fi * 0.6180339887 + (j1 - 0.5) * irr * 0.12) * tau;
            // direzione a caso su una sfera
            let sfera = |a: f64, w: f64| { let q = (1.0 - w * w).max(0.0).sqrt(); [q * a.cos(), w, q * a.sin()] };
            let [mut x, mut y, mut z] = match c.forma {
                0 | 6 => {
                    let a = u * tau;
                    let (cx, cy, cz, mut d) = if c.forma == 0 {
                        (1.45 * (a + s1).sin() + 0.75 * (2.0 * a + s2 + t * 0.17).sin(), 0.95 * (a + s2).cos() + 0.55 * (k * a + s1 - t * 0.13).sin(), 0.8 * (2.0 * a + s2).sin() + 0.6 * (k * a + t * 0.11).cos(),
                         [1.45 * (a + s1).cos() + 1.5 * (2.0 * a + s2 + t * 0.17).cos(), -0.95 * (a + s2).sin() + 0.55 * k * (k * a + s1 - t * 0.13).cos(), 1.6 * (2.0 * a + s2).cos() - 0.6 * k * (k * a + t * 0.11).sin()])
                    } else {
                        let q = a * k * 0.5 + if i & 1 == 1 { std::f64::consts::PI } else { 0.0 } + t * 0.3;
                        ((u - 0.5) * 5.0, q.cos() * 0.75, q.sin() * 0.75, [5.0 / tau, -q.sin() * 0.75 * k * 0.5, q.cos() * 0.75 * k * 0.5])
                    };
                    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
                    d = d.map(|x| x / l);
                    let al = d[2].hypot(d[0]).max(1e-9);
                    let (ax, az) = (d[2] / al, -d[0] / al);
                    let (bx, by, bz) = (d[1] * az, d[2] * ax - d[0] * az, -d[1] * ax);
                    let r = r0 * if c.forma == 0 { 0.55 + 0.5 * (3.0 * a + s2 + t * 0.2).sin() } else { 0.42 };
                    let (o, q) = (v.cos() * r, v.sin() * r);
                    [cx + ax * o + bx * q, cy + by * q, cz + az * o + bz * q]
                }
                1 => { let a = u * tau; let r = r0 * (0.75 + 0.25 * (k * a + t * 0.4).sin()); let q = 1.35 + r * v.cos(); [q * a.cos(), r * v.sin(), q * a.sin()] }
                2 | 7 => {
                    let w = 1.0 - 2.0 * (fi + 0.5) / n as f64 + (j0 - 0.5) * irr * 0.1;
                    let q = (1.0 - w * w).max(0.0).sqrt();
                    let a = v + c.to * 0.15;
                    let mut r = 1.45 * (1.0 - (1.0 - r0.min(1.0)) * 0.35 * j2);
                    if c.forma == 7 { r *= 0.45 + 0.75 * (k * 0.5 * a + (w * 3.0 + t * 0.3).sin()).sin().abs().powf(1.2) * (0.4 + 0.6 * q); }
                    [r * q * a.cos(), r * w, r * q * a.sin()]
                }
                3 => {
                    let x = (fr(fi * 0.7548776662 + (j0 - 0.5) * irr * 0.08) - 0.5) * 5.0;
                    let z = (fr(fi * 0.5698402910 + c.to * 0.02 + (j1 - 0.5) * irr * 0.08) - 0.5) * 4.0;
                    [x, 0.32 * (x * 1.3 + t * 0.7).sin() + 0.28 * (z * 1.9 - t * 0.5 + x * 0.6).sin(), z]
                }
                4 => { let r = 1.9 * j2.cbrt(); let d = sfera(j0 * tau, j1 * 2.0 - 1.0); [r * d[0] * 1.25, r * d[1] * 0.8, r * d[2]] }
                5 => {
                    let g = (i % k as usize) as i32;
                    let a = caso(g, s + 7) * tau + t * 0.12 * if g & 1 == 1 { 1.0 } else { -1.0 };
                    let r = 0.5 + 1.2 * caso(g, s + 8);
                    let q = r0 * 1.3 * j2.powf(0.7) * (0.6 + 0.8 * caso(g, s + 9));
                    let d = sfera(j0 * tau, j1 * 2.0 - 1.0);
                    [a.cos() * r * 1.3 + q * d[0], (caso(g, s + 10) - 0.5) * 1.9 + q * d[1], a.sin() * r + q * d[2]]
                }
                _ => {
                    let m = lat.max(2);
                    let e = 3.0 / (m - 1) as f64;
                    [(i % m) as f64 * e - 1.5 + (j0 - 0.5) * irr * e, (i / m % m) as f64 * e - 1.5 + (j1 - 0.5) * irr * e, (i / (m * m)) as f64 * e - 1.5 + (j2 - 0.5) * irr * e]
                }
            };
            x *= c.sx;
            z *= c.sz;
            if c.amp > 0.0 {
                let (a, f) = (c.amp * 0.5, c.freq);
                let dx = (y * f * 1.7 + t * 0.9 + s1).sin() + 0.55 * (z * f * 2.9 - t * 0.7).sin();
                let dy = (z * f * 1.5 - t * 0.8 + s2).sin() + 0.55 * (x * f * 3.1 + t * 0.6).sin();
                let dz = (x * f * 1.6 + t * 0.7).sin() + 0.55 * (y * f * 2.7 - t * 0.9 + s1).sin();
                x += a * dx;
                y += a * dy;
                z += a * dz;
                x += a * 0.45 * (y * f * 3.3 + t * 1.3 + j3 * irr * 2.0).sin();
                y += a * 0.45 * (z * f * 3.7 - t * 1.1).sin();
                z += a * 0.45 * (x * f * 3.5 + t).sin();
            }
            if c.racc > 0.0 {
                for h in &self.nodi {
                    let d = [h[0] - x, h[1] - y, h[2] - z];
                    let g = c.racc * (-(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) * ga * 0.5).exp() * (0.55 + 0.45 * j3);
                    x += d[0] * g;
                    y += d[1] * g;
                    z += d[2] * g;
                }
            }
            if c.scoppio > 0.0 { let g = 1.0 + c.scoppio * (0.15 + 0.7 * j2); x *= g; y *= g; z *= g; }
            for h in &c.urti {
                let d = [x - h.p[0], y - h.p[1], z - h.p[2]];
                let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() + 1e-4;
                let q = (l - h.r) * 3.0;
                let g = h.f * (-q * q).exp() / l;
                x += d[0] * g;
                y += d[1] * g;
                z += d[2] * g;
            }
            self.p.push([x, y, z, 0.0]);
        }
    }

    /// per ogni punto i vicini entro `l`, dal piu' vicino, al massimo `m`
    fn vicini(&mut self, l: f64, m: usize) {
        let n = self.p.len();
        self.testa.clear();
        self.testa.resize(CASE, -1);
        self.segue.resize(n, -1);
        self.vic.resize(n * VIC, (0.0, 0));
        self.quanti.clear();
        let cel = |p: &[f64; 4]| [0, 1, 2].map(|k| (p[k] / l).floor() as i32);
        for i in 0..n {
            let [a, b, c] = cel(&self.p[i]);
            let h = casella(a, b, c);
            self.segue[i] = self.testa[h];
            self.testa[h] = i as i32;
        }
        let l2 = l * l;
        let mut viste: Vec<usize> = Vec::with_capacity(27);
        for i in 0..n {
            let p = self.p[i];
            let [a, b, c] = cel(&p);
            let v = &mut self.vic[i * VIC..(i + 1) * VIC];
            let mut q = 0;
            viste.clear();
            for e in 0..27 {
                // due caselle vicine possono cadere nello stesso posto della tabella
                let h = casella(a + e / 9 - 1, b + e / 3 % 3 - 1, c + e % 3 - 1);
                if viste.contains(&h) { continue; }
                viste.push(h);
                let mut j = self.testa[h];
                while j >= 0 {
                    let o = self.p[j as usize];
                    let d = (o[0] - p[0]).powi(2) + (o[1] - p[1]).powi(2) + (o[2] - p[2]).powi(2);
                    if j as usize != i && d < l2 && (q < m || d < v[q - 1].0) {
                        let mut k = if q < m { q += 1; q - 1 } else { m - 1 };
                        while k > 0 && v[k - 1].0 > d { v[k] = v[k - 1]; k -= 1; }
                        v[k] = (d, j as u32);
                    }
                    j = self.segue[j as usize];
                }
            }
            self.quanti.push(q);
        }
    }

    fn fai(&mut self, c: &Compito) -> Rete {
        self.punti(c);
        let n = self.p.len();
        let mut r = Rete::default();
        if c.lega != 2 || c.facce {
            self.vicini(c.l, c.lmax);
            let di = |s: &Self, i: usize| s.vic[i * VIC..i * VIC + s.quanti[i]].to_vec();
            for i in 0..n {
                let v = di(self, i);
                if c.lega != 2 {
                    for &(d, j) in &v {
                        let j = j as usize;
                        // il collegamento si disegna una volta sola
                        if r.linee.len() >= MAXL { break; }
                        if j < i && self.vic[j * VIC..j * VIC + self.quanti[j]].iter().any(|x| x.1 as usize == i) { continue; }
                        let w = 1.0 - d.sqrt() / c.l;
                        let (a, b) = (self.p[i], self.p[j]);
                        r.linee.push([a[0], a[1], a[2], w, b[0], b[1], b[2], 1.0].map(|x| x as f32));
                        self.p[i][3] = self.p[i][3].max(w);
                        self.p[j][3] = self.p[j][3].max(w);
                    }
                }
                if c.facce {
                    let v = &v[..v.len().min(7)];
                    for (k, &(_, j)) in v.iter().enumerate() {
                        if (j as usize) < i { continue; }
                        for &(dq, q) in &v[k + 1..] {
                            if (q as usize) < i || r.facce.len() >= MAXF * 3 { continue; }
                            let (a, b, d) = (self.p[i], self.p[j as usize], self.p[q as usize]);
                            let e = ((b[0] - d[0]).powi(2) + (b[1] - d[1]).powi(2) + (b[2] - d[2]).powi(2)).sqrt();
                            if e > c.l { continue; }
                            let w = 1.0 - e.max(dq.sqrt()) / c.l;
                            let (u, t) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [d[0] - a[0], d[1] - a[1], d[2] - a[2]]);
                            let nn = [u[1] * t[2] - u[2] * t[1], u[2] * t[0] - u[0] * t[2], u[0] * t[1] - u[1] * t[0]];
                            for g in [a, b, d] { r.facce.push([g[0], g[1], g[2], w, nn[0], nn[1], nn[2], 0.0].map(|x| x as f32)); }
                        }
                    }
                }
            }
        }
        // raggiera: ogni punto si aggancia ai nodi piu' vicini
        if c.lega > 0 {
            let lh = c.l * c.lhub;
            for i in 0..n {
                let p = self.p[i];
                let mut l: Vec<(f64, usize)> = self.nodi.iter().enumerate().map(|(k, h)| (((p[0] - h[0]).powi(2) + (p[1] - h[1]).powi(2) + (p[2] - h[2]).powi(2)).sqrt(), k)).filter(|x| x.0 < lh).collect();
                l.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (d, k) in l.into_iter().take(c.nhub) {
                    if r.linee.len() >= MAXL { break; }
                    let (h, w) = (self.nodi[k], 1.0 - d / lh);
                    r.linee.push([h[0], h[1], h[2], w, p[0], p[1], p[2], 1.0].map(|x| x as f32));
                    self.p[i][3] = self.p[i][3].max(w);
                }
            }
        }
        // coprenti: dal fondo verso chi guarda
        if let Some(f) = c.ordina.map(|f| f.map(|x| x as f32)) {
            let z = |l: &[f32; 8]| (l[0] + l[4]) * f[0] + (l[1] + l[5]) * f[1] + (l[2] + l[6]) * f[2];
            r.linee.sort_unstable_by(|a, b| z(b).total_cmp(&z(a)));
        }
        r.punti = self.p.iter().map(|p| p.map(|x| x as f32)).collect();
        r
    }
}

// ---------- disegno ----------

/// numeri dello shader, uno per nome; poi camera, cinque colori, sei lampi (posto e raggio) e le loro forze
const CAMPI: [&str; 20] = ["rx", "ry", "th", "neb", "dis", "luce", "add", "alfa", "sp", "esp", "tmin", "sfum", "pr", "tipop", "opf", "lx", "ly", "lz", "z0", "z1"];
const LAMPI: usize = 6;
const NU: usize = CAMPI.len() + (4 + 5 + LAMPI + 2) * 4;
const SH_BASE: &str = r#"
@group(0) @binding(1) var<storage, read> V: array<vec4<f32>>;
fn onda(p: vec3<f32>) -> f32 {
    var s = 0.0;
    for (var i = 0; i < 6; i++) {
        let d = (distance(p, u.I[i].xyz) - u.I[i].w) * 4.5;
        s += u.H[i / 4][i % 4] * exp(-d * d);
    }
    return s;
}
fn vis(p: vec3<f32>) -> vec3<f32> { let d = p - u.K[0].xyz; return vec3<f32>(dot(d, u.K[1].xyz), dot(d, u.K[2].xyz), dot(d, u.K[3].xyz)); }
fn sch(v: vec3<f32>) -> vec2<f32> { return v.xy / (v.z * u.th) * u.ry * 0.5; }
fn nebbia(z: f32) -> f32 { return exp(-u.neb * max(0.0, z / u.dis - 0.55)); }
fn ramp(x: f32) -> vec3<f32> {
    if (x > 0.76) { return mix(u.C[1].rgb, u.C[0].rgb, ss(0.76, 0.95, x)); }
    if (x > 0.42) { return mix(u.C[2].rgb, u.C[1].rgb, ss(0.42, 0.76, x)); }
    return mix(u.C[3].rgb, u.C[2].rgb, ss(0.0, 0.42, x));
}
// luce che si somma: alfa zero, quello che c'e' sotto resta
fn esce(c: vec3<f32>, a: f32) -> vec4<f32> { return vec4<f32>(c * a, a * (1.0 - u.add)); }
"#;
/// ogni linea e' un'asta con la testa tonda, spessore e colore dalla lunghezza
const SH_LIN: &str = r#"
struct LO { @builtin(position) pos: vec4<f32>, @location(0) s: vec2<f32>, @location(1) @interpolate(flat) g: vec3<f32>, @location(2) x: f32, @location(3) nb: f32 };
@vertex fn vs_lin(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> LO {
    let a = V[ii * 2u];
    let b = V[ii * 2u + 1u];
    let c = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    var A = vis(a.xyz);
    var B = vis(b.xyz);
    let nz = 0.06 * u.dis;
    var o: LO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    if (A.z < nz && B.z < nz) { return o; }
    if (A.z < nz) { A = mix(A, B, (nz - A.z) / (B.z - A.z)); }
    if (B.z < nz) { B = mix(B, A, (nz - B.z) / (A.z - B.z)); }
    let p = sch(A);
    let q = sch(B);
    var d = q - p;
    let l = length(d);
    if (l > 1e-3) { d /= l; } else { d = vec2<f32>(1.0, 0.0); }
    let w = u.sp * pow(max(a.w, 0.0), u.esp) * b.w + u.tmin * 0.0015;
    let k = u.ry * 0.5 / u.th;
    let h0 = w * k / A.z;
    let h1 = w * k / B.z;
    let e = max(max(h0, h1), 0.6) + 1.2;
    let prima = c.x < 0.0;
    let r = select(q + d * e, p - d * e, prima) + vec2<f32>(-d.y, d.x) * c.y * e;
    o.s = vec2<f32>(select(l + e, -e, prima), c.y * e);
    o.g = vec3<f32>(l, h0, h1);
    o.x = a.w + onda(select(b.xyz, a.xyz, prima));
    o.nb = nebbia(select(B.z, A.z, prima));
    o.pos = vec4<f32>(r / (vec2<f32>(u.rx, u.ry) * 0.5), 0.0, 1.0);
    return o;
}
@fragment fn fs_lin(i: LO) -> @location(0) vec4<f32> {
    let h = mix(i.g.y, i.g.z, clamp(i.s.x / max(i.g.x, 1e-3), 0.0, 1.0));
    let d = length(vec2<f32>(i.s.x - clamp(i.s.x, 0.0, i.g.x), i.s.y)) - max(h, 0.6);
    let a = ss(0.6, -0.6, d) * min(1.0, h / 0.6) * u.alfa * mix(1.0, ss(0.0, 0.3, i.x), u.sfum);
    if (a < 0.003) { discard; }
    return esce(mix(u.C[4].rgb, ramp(clamp(i.x, 0.0, 1.0)) * (u.luce + max(0.0, i.x - 1.0) * 0.5), i.nb), a);
}
"#;
const SH_PUN: &str = r#"
struct PO { @builtin(position) pos: vec4<f32>, @location(0) s: vec2<f32>, @location(1) h: f32, @location(2) x: f32, @location(3) nb: f32 };
@vertex fn vs_pun(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> PO {
    let a = V[ii];
    let A = vis(a.xyz);
    var o: PO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    if (A.z < 0.06 * u.dis) { return o; }
    o.x = a.w + onda(a.xyz);
    o.h = max(0.7, u.pr * (0.45 + 0.9 * a.w) * u.ry * 0.5 / u.th / A.z);
    o.s = (vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0) * (o.h + 1.5);
    o.nb = nebbia(A.z);
    o.pos = vec4<f32>((sch(A) + o.s) / (vec2<f32>(u.rx, u.ry) * 0.5), 0.0, 1.0);
    return o;
}
@fragment fn fs_pun(i: PO) -> @location(0) vec4<f32> {
    let r = length(i.s);
    var d = r - i.h;
    if (u.tipop > 1.5) { d = max(abs(i.s.x), abs(i.s.y)) - i.h * 0.8; } else if (u.tipop > 0.5) { d = abs(r - i.h * 0.8) - max(0.6, i.h * 0.16); }
    let a = ss(0.6, -0.6, d) * u.alfa;
    if (a < 0.003) { discard; }
    return esce(mix(u.C[4].rgb, ramp(clamp(0.55 + 0.45 * i.x, 0.0, 1.0)) * u.luce, i.nb), a);
}
"#;
const SH_FAC: &str = r#"
struct FO { @builtin(position) pos: vec4<f32>, @location(0) x: f32, @location(1) nb: f32, @location(2) n: vec3<f32>, @location(3) w: vec3<f32> };
@vertex fn vs_fac(@builtin(vertex_index) vi: u32) -> FO {
    let a = V[vi * 2u];
    let A = vis(a.xyz);
    return FO(vec4<f32>(A.xy / (u.th * vec2<f32>(u.rx / u.ry, 1.0)), A.z * 0.5, A.z), a.w + onda(a.xyz) * 0.6, nebbia(A.z), V[vi * 2u + 1u].xyz, a.xyz - u.K[0].xyz);
}
@fragment fn fs_fac(i: FO) -> @location(0) vec4<f32> {
    let v = normalize(-i.w);
    let lu = vec3<f32>(u.lx, u.ly, u.lz);
    var N = normalize(i.n + 1e-9);
    if (dot(N, v) < 0.0) { N = -N; }
    let s = pow(max(0.0, dot(reflect(-v, N), lu)), 14.0);
    let c = mix(u.C[4].rgb, ramp(clamp(i.x * 0.8, 0.0, 0.7)) * (0.25 + 0.75 * max(0.0, dot(N, lu))) * u.luce + u.C[1].rgb * s * 0.7, i.nb);
    return esce(c, min(1.0, u.opf * ss(0.0, 0.35, i.x) + s * u.opf * 0.6));
}
"#;
fn sorgente(src: &str) -> String {
    let mut s = String::from("struct U {\n");
    for c in CAMPI { s += &format!("    {c}: f32,\n"); }
    s += "    K: array<vec4<f32>, 4>,\n    C: array<vec4<f32>, 5>,\n    I: array<vec4<f32>, 6>,\n    H: array<vec4<f32>, 2>,\n};\n@group(0) @binding(0) var<uniform> u: U;\n";
    s + pagina::BASE + SH_BASE + src
}

struct Disegno { bgl: wgpu::BindGroupLayout, facce: wgpu::RenderPipeline, linee: wgpu::RenderPipeline, punti: wgpu::RenderPipeline }
impl Disegno {
    fn new(device: &wgpu::Device) -> Self {
        let buf = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("plexus"), entries: &[buf(0, wgpu::BufferBindingType::Uniform), buf(1, wgpu::BufferBindingType::Storage { read_only: true })] });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        // coprente o in somma: lo decide l'alfa che esce
        let c = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
        let pipe = |src: &str, vs: &str, fs: &str, topology| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(fs), source: wgpu::ShaderSource::Wgsl(sorgente(src).into()) });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: F16, blend: Some(wgpu::BlendState { color: c, alpha: c }), write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        use wgpu::PrimitiveTopology::{TriangleList, TriangleStrip};
        Self { facce: pipe(SH_FAC, "vs_fac", "fs_fac", TriangleList), linee: pipe(SH_LIN, "vs_lin", "fs_lin", TriangleStrip), punti: pipe(SH_PUN, "vs_pun", "fs_pun", TriangleStrip), bgl }
    }
}

struct Ch {
    coda: Coda,
    ub: wgpu::Buffer,
    /// linee, punti, facce
    vb: [wgpu::Buffer; 3],
    /// lavoro in corso nel thread della rete, e l'ultima rete pronta
    chiedi: mpsc::Sender<Compito>,
    arriva: mpsc::Receiver<Rete>,
    attesa: bool,
    rete: Rete,
    /// valori mostrati: inseguono i cursori
    z: [f32; MAXP],
    urti: Vec<Urto>,
    lampi: Vec<Urto>,
    tw: f64,
    to: f64,
    gt: f64,
    gy: f64,
    gx: f64,
    kick: f32,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f64 { self.z[Plexus::ix(k)] as f64 }
    /// un punto a caso della rete
    fn punto(&mut self) -> Option<[f64; 3]> {
        let n = self.rete.punti.len();
        let i = (self.caso.n() * n as f32) as usize;
        self.rete.punti.get(i.min(n.saturating_sub(1))).map(|p| [p[0] as f64, p[1] as f64, p[2] as f64])
    }
    fn urto(&mut self, f: f64) {
        let Some(p) = self.punto() else { return };
        self.urti.push(Urto { p: p.map(|x| x * 0.6), r: 0.0, f0: f * self.zg("urto") * 0.5, f: 0.0, t: 0.0 });
        if self.urti.len() > 4 { self.urti.remove(0); }
    }
    fn lampo(&mut self, f: f64) {
        let Some(p) = self.punto() else { return };
        self.lampi.push(Urto { p, r: 0.0, f0: f * self.zg("lampo"), f: 0.0, t: 0.0 });
        if self.lampi.len() > LAMPI { self.lampi.remove(0); }
    }
    fn semina(&mut self, p: &Plexus) {
        self.z = p.v;
        self.urti.clear();
        self.lampi.clear();
        (self.tw, self.to, self.gx, self.gy) = (0.0, 0.0, 0.0, 0.0);
    }
}

pub struct Gpu {
    kit: Option<(Kit, Disegno)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Disegno)>,
    chans: HashMap<usize, Ch>,
    /// prove: aspetta la rete a ogni fotogramma
    #[cfg(test)]
    pub in_fila: bool,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader plexus".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &coda::passi()), Disegno::new(&dev))); });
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Plexus, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, dis_)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("plexus"), size: size as u64 * 4, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let sto = wgpu::BufferUsages::STORAGE;
            let ((chiedi, lavori), (pronta, arriva)) = (mpsc::channel::<Compito>(), mpsc::channel());
            // finisce da solo quando il canale se ne va
            let _ = std::thread::Builder::new().name("rete plexus".into()).spawn(move || { let mut f = Fabbrica::default(); while let Ok(c) = lavori.recv() { if pronta.send(f.fai(&c)).is_err() { break; } } });
            Ch {
                coda: Coda::new(device, dis), ub: buf(NU, wgpu::BufferUsages::UNIFORM), vb: [buf(MAXL * 8, sto), buf(MAXN * 4, sto), buf(MAXF * 24, sto)], chiedi, arriva, attesa: false, rete: Rete::default(), z: p.v,
                urti: vec![], lampi: vec![], tw: 0.0, to: 0.0, gt: 0.0, gy: 0.0, gx: 0.0, kick: 1.0, tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd,
                caso: Caso::new(0x6B43_A9B5 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            }
        });
        if c.coda.dis != dis { c.coda = Coda::new(device, dis); }
        if c.seq != p.seq { c.seq = p.seq; c.semina(p); }

        // --- tempo ---
        let m = p.mods(ear);
        // i cursori che non sono un bersaglio non hanno spinta
        let mm = |k: &str| TARGETS.iter().position(|t| *t == k).map_or(0.0, |i| m[i] as f64);
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.tinte.insegui(p, p.g("dis2"), sec);
        let reale = sec.min(0.05) as f64;
        let k = 1.0 - (-reale * 6.0).exp() as f32;
        for (i, q) in PARAMS.iter().enumerate() { c.z[i] = if q.4 { p.v[i] } else { c.z[i] + (p.v[i] - c.z[i]) * k }; }
        let z = c.z;
        // il valore con la spinta dell'audio
        let eff = |k: &str| {
            let (v, m) = (z[Plexus::ix(k)] as f64, mm(k));
            match k {
                "amp" => v + m * 0.5,
                "corpo" => v * (1.0 + m),
                "racc" | "opf" => (v + m * 0.6).min(1.0),
                "ldist" => v * (1.0 + m * 0.7),
                "sp" | "prag" => v * (1.0 + m * 2.0),
                "luce" => v * (1.0 + m * 0.8),
                "zoom" => v * (1.0 + m * 0.25),
                "scia" => (v + m * 0.5).min(0.98),
                "bag" => v + m,
                "sep" => v + m * 20.0,
                _ => v,
            }
        };
        let s = reale * p.g("vel") as f64 * (1.0 + mm("vel") * 3.0);
        c.gt = (c.gt + p.g("giro") as f64 * reale) % 360.0;
        c.tw += s;
        c.to += s * c.zg("scorri");
        c.gy = (c.gy + s * (p.g("giroy") as f64 + mm("rot") * 90.0)) % 360.0;
        c.gx = (c.gx + s * p.g("girox") as f64) % 360.0;

        // --- impulsi ---
        let colpo = ear[3] > c.kick + 0.12;
        c.kick = ear[3];
        if (colpo && p.g("urto") > 0.0) || c.cmd[1] != p.cmd[1] { c.urto(1.0); }
        if c.cmd[0] != p.cmd[0] { c.lampo(1.0); }
        c.cmd = p.cmd;
        for h in &mut c.urti { h.t += s; h.r = h.t * 2.6; h.f = h.f0 * (h.t * 12.0).min(1.0) * (-h.t * 2.4).exp(); }
        c.urti.retain(|h| h.t < 2.0);
        let vlam = c.zg("vlam");
        for h in &mut c.lampi { h.t += s; h.r = h.t * vlam; h.f = h.f0 * (-h.t * 1.3).exp(); }
        c.lampi.retain(|h| h.t < 3.0);

        // --- camera ---
        let dist = c.zg("dist");
        let ond = c.zg("ond");
        let yaw = c.zg("yaw") + c.gy;
        let (sy, cy) = (yaw + ond * 14.0 * (c.tw * 0.31).sin()).to_radians().sin_cos();
        let (se, ce) = (c.zg("elev") + c.gx + ond * 9.0 * (c.tw * 0.23 + 1.0).sin()).to_radians().sin_cos();
        let th = (c.zg("fov").to_radians() / 2.0).tan();
        let (cf, cr, cu) = ([-sy * ce, -se, -cy * ce], [cy, 0.0, -sy], [-sy * se, ce, -cy * se]);
        let (ox, oy) = (-c.zg("posx") * dist * th, -c.zg("posy") * dist * th);
        let ro: [f64; 3] = std::array::from_fn(|i| -cf[i] * dist + cr[i] * ox + cu[i] * oy);

        // --- rete: si prende l'ultima pronta e si chiede la prossima ---
        let copre = p.g("fus") > 0.0;
        let compito = Compito {
            n: (z[Plexus::ix("np")].round() as usize).clamp(1, MAXN), forma: p.g("forma") as usize, seme: p.g("seme") as i32, sim: c.zg("sim"), corpo: eff("corpo"), irr: c.zg("irr"), amp: eff("amp"), freq: c.zg("freq"),
            racc: eff("racc"), nraz: p.g("nraz") as usize, stretto: c.zg("stretto"), sx: c.zg("allx"), sz: c.zg("allz"), scoppio: mm("scoppio"), t: c.tw, to: c.to, urti: c.urti.clone(),
            lega: p.g("lega") as usize, l: eff("ldist").max(0.02), lmax: (c.zg("lmax").round() as usize).clamp(1, VIC), lhub: c.zg("lhub"), nhub: p.g("nhub") as usize, facce: p.g("sf") > 0.0,
            ordina: copre.then_some(cf),
        };
        let mut nuova = None;
        if !c.attesa { c.attesa = c.chiedi.send(compito).is_ok(); }
        #[cfg(test)]
        if self.in_fila && c.attesa { nuova = c.arriva.recv().ok(); }
        // la prima rete si aspetta, ma poco: un canale appena messo in onda non lampeggia nero
        if nuova.is_none() && c.attesa {
            nuova = if c.rete.punti.is_empty() { c.arriva.recv_timeout(std::time::Duration::from_millis(4)).ok() } else { c.arriva.try_recv().ok() };
        }
        if let Some(r) = nuova {
            c.attesa = false;
            c.rete = r;
            for (b, d) in c.vb.iter().zip([bytemuck::cast_slice::<_, u8>(&c.rete.linee), bytemuck::cast_slice(&c.rete.punti), bytemuck::cast_slice(&c.rete.facce)]) { if !d.is_empty() { queue.write_buffer(b, 0, d); } }
        }

        // --- numeri ---
        let (ly, lx) = { let (s, k) = (yaw + 40.0).to_radians().sin_cos(); (k * 0.7 / 1.15, s * 0.7 / 1.15) };
        let mut u: Vec<f32> = CAMPI.iter().map(|k| match *k {
            "rx" => dis.0 as f64, "ry" => dis.1 as f64, "th" => th, "dis" => dist,
            "add" => if copre { 0.0 } else { 1.0 },
            "sp" => eff("sp") * 0.012,
            "pr" => eff("prag") * 0.01,
            "lx" => lx, "ly" => 0.6 / 1.15, "lz" => ly,
            "z0" | "z1" => 0.0,
            k => eff(k),
        } as f32).collect();
        for v in [ro, cr, cu, cf] { u.extend([v[0], v[1], v[2], 0.0].map(|x| x as f32)); }
        let col = c.tinte.mix((c.zg("mix") + mm("mix")).min(1.0) as f32);
        let giro = (p.g("tinta") as f64 + c.gt + mm("tinta") * 120.0).to_radians() as f32;
        let col: Vec<[f32; 4]> = (0..5).map(|i| colore([col[i * 4], col[i * 4 + 1], col[i * 4 + 2]], giro, (p.g("inv") > 0.0) != (mm("inv") > 0.5))).collect();
        u.extend(col.iter().flatten());
        for i in 0..LAMPI { u.extend(c.lampi.get(i).map_or([0.0; 4], |h| [h.p[0], h.p[1], h.p[2], h.r].map(|x| x as f32))); }
        for i in 0..8 { u.push(c.lampi.get(i).filter(|_| i < LAMPI).map_or(0.0, |h| h.f as f32)); }
        debug_assert_eq!(u.len(), NU);
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&u));

        // --- disegno ---
        {
            let bg: Vec<_> = c.vb.iter().map(|v| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &dis_.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: c.ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: v.as_entire_binding() }] })).collect();
            let fondo = wgpu::Color { r: col[4][0] as f64, g: col[4][1] as f64, b: col[4][2] as f64, a: 1.0 };
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("plexus"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &c.coda.sc.view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(fondo), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            let mut metti = |si: bool, pipe: &wgpu::RenderPipeline, k: usize, v: u32, i: usize| if si && v > 0 && i > 0 { r.set_pipeline(pipe); r.set_bind_group(0, &bg[k], &[]); r.draw(0..v, 0..i as u32); };
            metti(p.g("sf") > 0.0, &dis_.facce, 2, c.rete.facce.len() as u32, 1);
            metti(p.g("sl") > 0.0, &dis_.linee, 0, 4, c.rete.linee.len());
            metti(p.g("sp_") > 0.0, &dis_.punti, 1, 4, c.rete.punti.len());
        }
        let caso = [c.caso.n(), c.caso.n(), c.caso.n()];
        c.coda.finisci(kit, g, 0, &Fine { passo: s, scia: eff("scia"), bag: eff("bag"), sep: eff("sep"), cont: eff("cont"), grana: eff("grana"), vign: eff("vign"), lim: eff("lim"), zoom: eff("zoom"), scossa: mm("scossa"), caso });
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.coda.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn compito() -> Compito {
        Compito { n: 900, forma: 0, seme: 3, sim: 3.0, corpo: 0.75, irr: 0.5, amp: 0.5, freq: 0.8, racc: 0.35, nraz: 4, stretto: 1.0, sx: 1.0, sz: 1.0, scoppio: 0.0, t: 5.0, to: 1.0, urti: vec![], lega: 0, l: 0.5, lmax: 14, lhub: 2.5, nhub: 1, facce: false, ordina: None }
    }

    #[test]
    fn parametri() {
        let mut p = Plexus::default();
        assert_eq!((p.g("np"), p.g("seme"), p.g("sl"), p.g("sp_"), p.g("bag")), (900.0, 3.0, 1.0, 0.0, 0.8));
        p.apply(&json!({ "forma": 20, "np": 9999, "urto": true, "lampo": true }));
        assert_eq!((p.g("forma"), p.g("np"), p.cmd), (8.0, 2500.0, [1, 1, 0, 0]));
        // la stessa parola e' anche un cursore: come numero cambia il valore, non fa partire niente
        p.apply(&json!({ "urto": 1.5 }));
        assert_eq!((p.g("urto"), p.cmd), (1.5, [1, 1, 0, 0]));
        let mut q = Plexus::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col), (p.v, p.col));
        for (k, i) in [("dbass", "amp"), ("dmid", "ldist"), ("dhigh", "sp"), ("dkick", "zoom")] { assert_eq!(TARGETS[q.g(k) as usize], i); }
        assert_eq!(NU % 4, 0);
    }

    #[test]
    fn numeri_della_pagina() {
        // h1(0,3) e h1(7,94) calcolati con la funzione della pagina
        assert!((caso(0, 3) - 0.016055519226938486).abs() < 1e-9 && (caso(7, 94) - 0.4623111223336309).abs() < 1e-9, "{} {}", caso(0, 3), caso(7, 94));
    }

    #[test]
    fn collegamenti() {
        let mut f = Fabbrica::default();
        for forma in 0..9 {
            let r = f.fai(&Compito { forma, ..compito() });
            assert_eq!(r.punti.len(), 900);
            assert!(r.punti.iter().all(|p| p.iter().all(|x| x.is_finite() && x.abs() < 20.0)), "{forma}");
            assert!(!r.linee.is_empty() && r.linee.len() <= MAXL, "{forma}: {}", r.linee.len());
            // ogni linea sta nella distanza massima, e "quanto e' corta" torna
            for l in &r.linee {
                let d = ((l[0] - l[4]).powi(2) + (l[1] - l[5]).powi(2) + (l[2] - l[6]).powi(2)).sqrt();
                assert!(d < 0.5001 && (l[3] - (1.0 - d / 0.5)).abs() < 1e-3);
            }
        }
        // i vicini trovati con la griglia sono quelli veri
        let c = Compito { racc: 0.0, amp: 0.0, ..compito() };
        f.fai(&c);
        for i in (0..900).step_by(37) {
            let p = f.p[i];
            let mut d: Vec<f64> = (0..900).filter(|j| *j != i).map(|j| (0..3).map(|k| (f.p[j][k] - p[k]).powi(2)).sum::<f64>()).filter(|d| *d < 0.25).collect();
            d.sort_by(f64::total_cmp);
            d.truncate(14);
            let v: Vec<f64> = f.vic[i * VIC..i * VIC + f.quanti[i]].iter().map(|x| x.0).collect();
            assert_eq!(v, d, "{i}");
        }
        // raggiera e facce; in ordine dal fondo
        let r = f.fai(&Compito { lega: 2, facce: true, ordina: Some([0.0, 0.0, 1.0]), ..compito() });
        assert!(r.linee.len() <= 900 && !r.facce.is_empty() && r.facce.len() % 3 == 0 && r.facce.len() <= MAXF * 3);
        assert!(r.linee.windows(2).all(|w| w[0][2] + w[0][6] >= w[1][2] + w[1][6]));
        // il caso peggiore resta nei limiti
        let r = f.fai(&Compito { n: 2500, l: 2.0, lmax: 24, lega: 1, facce: true, ..compito() });
        assert!(r.linee.len() <= MAXL && r.facce.len() <= MAXF * 3);
    }

    #[test]
    fn shader_validi() {
        for s in [SH_LIN, SH_PUN, SH_FAC] {
            let s = sorgente(s);
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
        }
    }
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_plexus -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn misura_plexus() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        g.in_fila = true;
        for (name, v) in [
            ("rete viola", json!({})),
            ("in somma, con facce", json!({ "fus": 0, "sf": 1, "sp_": 1 })),
            ("raggiera", json!({ "lega": 1, "np": 1300 })),
            ("al massimo", json!({ "np": 2500, "ldist": 2, "lmax": 24, "sp": 4 })),
        ] {
            let mut p = Plexus::default();
            p.apply(&v);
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
            serie(10);
            let tutto = (0..3).map(|_| serie(20)).fold(f64::MAX, f64::min);
            // la sola rete, nel suo thread
            let mut f = Fabbrica::default();
            let mut c = Compito { n: p.g("np") as usize, forma: 0, seme: 3, sim: 3.0, corpo: 0.75, irr: 0.5, amp: 0.5, freq: 0.8, racc: 0.35, nraz: 4, stretto: 1.0, sx: 1.0, sz: 1.0, scoppio: 0.0, t: 5.0, to: 1.0, urti: vec![],
                lega: p.g("lega") as usize, l: p.g("ldist") as f64, lmax: p.g("lmax") as usize, lhub: 2.5, nhub: 1, facce: p.g("sf") > 0.0, ordina: Some([0.0, 0.0, 1.0]) };
            let t0 = Instant::now();
            let mut linee = 0;
            for _ in 0..20 { c.t += 0.016; linee = f.fai(&c).linee.len(); }
            eprintln!("plexus {name:20} 3840x2160 {tutto:6.2} ms in fila, rete {:5.2} ms, {linee} linee", t0.elapsed().as_secs_f64() * 50.0);
        }
    }
}
