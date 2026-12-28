//! Creste (dalla pagina Regia "Creste Video V13", gen/creste.html), portate nel motore il 23/12.
//! Due pezzi con gli stessi parametri `crs`:
//! - l'effetto onda di colore, su ogni sorgente: la luminosita' del pixel sceglie il colore in una
//!   tavolozza (o fra due colori, Duotone) e un'onda che scorre in verticale la sposta;
//! - il generatore "creste": 9 forme (creste, marezzature, strappi, scansioni, sedimenti, filamenti,
//!   casuale, le tavole SU/P, nuvole). Il campo si calcola in Rust su un thread a parte, una volta per
//!   seed e forma; la GPU lo anima a ogni frame con la stessa onda della pagina.
//! I calcoli sono quelli della pagina, riga per riga (stesso generatore di numeri, stesso rumore):
//! con lo stesso seed esce la stessa immagine.

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::OnceLock;

#[allow(dead_code)] // nomi delle forme (test, log)
pub const SHAPES: [&str; 9] = ["Creste", "Marezzature", "Strappi", "Scansioni", "Sedimenti", "Filamenti", "Casuale", "SU/P · Décollage", "Nuvole"];

/// parametri del canale (chiave "crs")
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crs {
    /// effetto acceso sulle altre sorgenti (il generatore lo ha sempre)
    pub fx: f32,
    pub mix: f32,
    pub con: f32,
    pub bri: f32,
    /// secondi per un passaggio dell'onda
    pub period: f32,
    pub amp: f32,
    pub phase: f32,
    pub duo: f32,
    pub dark: [f32; 3],
    pub light: [f32; 3],
    // generatore
    pub shape: f32,
    pub seed: u32,
    /// tavola SU/P: 0 dal seed, 1..13 una fissa
    pub plate: f32,
    pub relief: f32,
    pub fog: f32,
    pub power: f32,
    pub cover: f32,
    pub size: f32,
    pub detail: f32,
    pub sun: f32,
    pub wind: f32,
    pub dir: f32,
    /// durata del loop (s): il vento delle nuvole fa un giro, "nuovo a ogni loop" cambia seed
    pub lp: f32,
    /// 0 fisso, 1 temporizzato, 2 nuovo a ogni loop
    pub seq: f32,
    pub every: f32,
    // particelle (PARTICLE GEN della pagina), su ogni sorgente
    /// 0 spente, 1 sulla superficie, 2 solo particelle
    pub px: f32,
    /// distribuzione: 0 superficie, 1 contorni, 2 luci, 3 ombre
    pub pxsrc: f32,
    /// colore: 0 dalla superficie, 1 tinta
    pub pxcol: f32,
    pub tint: [f32; 3],
    /// densita' 1..100 (x 1700 particelle)
    pub count: f32,
    /// raggio (px a 1080p)
    pub psize: f32,
    pub pmove: f32,
    pub opac: f32,
    pub gate: f32,
    /// quanto resta dell'immagine sotto (sulla superficie)
    pub base: f32,
}

impl Default for Crs {
    fn default() -> Self {
        Crs {
            fx: 0.0, mix: 0.94, con: 1.0, bri: 0.0, period: 12.0, amp: 1.0, phase: 0.0, duo: 0.0,
            dark: hex("#061f2a").unwrap(), light: hex("#ff795c").unwrap(),
            shape: 7.0, seed: 71, plate: 0.0, relief: 1.0, fog: 1.0, power: 1.0,
            cover: 0.54, size: 1.0, detail: 0.72, sun: 135.0, wind: 0.46, dir: 10.0, lp: 12.0, seq: 0.0, every: 8.0,
            px: 0.0, pxsrc: 0.0, pxcol: 0.0, tint: hex("#ffd8b4").unwrap(), count: 44.0, psize: 1.5, pmove: 14.0, opac: 0.85, gate: 0.12, base: 0.42,
        }
    }
}

fn hex(s: &str) -> Option<[f32; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 { return None; }
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok().map(|x| x as f32 / 255.0);
    Some([p(0)?, p(2)?, p(4)?])
}
fn hex_of(c: [f32; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", (c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8)
}

impl Crs {
    fn fields(&mut self) -> [(&'static str, &mut f32, f32, f32); 31] {
        [
            ("fx", &mut self.fx, 0.0, 1.0), ("mix", &mut self.mix, 0.0, 1.0), ("con", &mut self.con, 0.0, 3.0),
            ("bri", &mut self.bri, -1.0, 1.0), ("period", &mut self.period, 1.0, 600.0), ("amp", &mut self.amp, 0.0, 1.0),
            ("phase", &mut self.phase, 0.0, 1.0), ("duo", &mut self.duo, 0.0, 1.0), ("shape", &mut self.shape, 0.0, 8.0),
            ("plate", &mut self.plate, 0.0, 13.0), ("relief", &mut self.relief, 0.5, 1.25), ("fog", &mut self.fog, 0.0, 1.8),
            ("power", &mut self.power, 0.5, 1.3), ("cover", &mut self.cover, 0.0, 1.0), ("size", &mut self.size, 0.3, 2.5),
            ("detail", &mut self.detail, 0.0, 1.0), ("sun", &mut self.sun, 0.0, 360.0), ("wind", &mut self.wind, 0.0, 1.0),
            ("dir", &mut self.dir, 0.0, 360.0), ("loop", &mut self.lp, 0.1, 600.0), ("seq", &mut self.seq, 0.0, 2.0),
            ("every", &mut self.every, 2.0, 600.0), ("px", &mut self.px, 0.0, 2.0), ("pxsrc", &mut self.pxsrc, 0.0, 3.0),
            ("pxcol", &mut self.pxcol, 0.0, 1.0), ("count", &mut self.count, 1.0, 100.0), ("psize", &mut self.psize, 0.3, 6.0),
            ("pmove", &mut self.pmove, 0.0, 120.0), ("opac", &mut self.opac, 0.0, 1.0), ("gate", &mut self.gate, 0.0, 1.0),
            ("base", &mut self.base, 0.0, 1.0),
        ]
    }

    pub fn apply(&mut self, v: &Value) {
        let num = |x: &Value| x.as_f64().or_else(|| x.as_bool().map(|b| if b { 1.0 } else { 0.0 })).or_else(|| x.as_str().and_then(|s| s.parse().ok()));
        // modo: come i due pulsanti della pagina, ognuno coi suoi valori di partenza
        match v["mode"].as_str() {
            Some("duo") => { self.duo = 1.0; self.mix = 1.0; self.con = 1.0; self.bri = 0.0; self.amp = 0.0; self.phase = 0.0; }
            Some("classic") => { self.duo = 0.0; self.mix = 0.94; self.con = 1.0; self.bri = 0.0; self.amp = 1.0; self.phase = 0.0; }
            _ => {}
        }
        for (k, f, lo, hi) in self.fields() {
            if let Some(x) = num(&v[k]) {
                *f = (x as f32).clamp(lo, hi);
            }
        }
        if let Some(x) = num(&v["seed"]) {
            self.seed = x.clamp(0.0, 4294967295.0) as u32;
        }
        if let Some(c) = v["dark"].as_str().and_then(hex) { self.dark = c; }
        if let Some(c) = v["light"].as_str().and_then(hex) { self.light = c; }
        if let Some(c) = v["tint"].as_str().and_then(hex) { self.tint = c; }
        if v["swap"].as_bool() == Some(true) { std::mem::swap(&mut self.dark, &mut self.light); }
        for f in [&mut self.fx, &mut self.duo, &mut self.shape, &mut self.plate, &mut self.seq, &mut self.px, &mut self.pxsrc, &mut self.pxcol, &mut self.count] { *f = f.round(); }
        self.period = (self.period * 10.0).round() / 10.0;
    }

    pub fn json(&self) -> Value {
        let mut o = Map::new();
        let mut c = *self;
        for (k, f, _, _) in c.fields() {
            o.insert(k.into(), json!((*f as f64 * 1000.0).round() / 1000.0));
        }
        o.insert("seed".into(), json!(self.seed));
        o.insert("dark".into(), json!(hex_of(self.dark)));
        o.insert("light".into(), json!(hex_of(self.light)));
        o.insert("tint".into(), json!(hex_of(self.tint)));
        Value::Object(o)
    }

    /// fase della luce 0..1 al tempo t (s), come lightPhase della pagina
    pub fn light_at(&self, t: f32) -> f32 {
        let x = t as f64 / self.period.max(0.1) as f64 + self.phase as f64;
        (x - x.floor()) as f32
    }

    /// uniform dell'effetto (comp.rs, fs_crs): luce, onda, effetto, duo | contrasto, luminosita' | ombre | luci
    pub fn fx_uniform(&self, t: f32) -> [f32; 16] {
        [
            self.light_at(t), self.amp, self.mix, self.duo,
            self.con, self.bri, 0.0, 0.0,
            self.dark[0], self.dark[1], self.dark[2], 0.0,
            self.light[0], self.light[1], self.light[2], 0.0,
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// generatore del campo (generate() della pagina)

fn next_seed(x: u32) -> u32 { x.wrapping_mul(1664525).wrapping_add(1013904223) }

/// quello che serve per calcolare un campo: due campi con la stessa chiave sono uguali
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub shape: u8,
    pub seed: u32,
    pub page: u8,
    relief: u32,
    fog: u32,
    cloud: [u32; 4],
}

impl Key {
    /// la forma vera (Casuale sceglie dal seed) e la tavola, come params() della pagina
    pub fn of(o: &Crs, seed: u32) -> Key {
        let mut shape = o.shape as u8;
        if shape == 6 {
            shape = ((next_seed(next_seed(seed)) as u64 * 6) >> 32) as u8;
        }
        let n = pages().len() as u32;
        let page = if shape == 7 { if o.plate >= 1.0 { (o.plate as u32 - 1).min(n - 1) as u8 } else { (seed % n) as u8 } } else { 0 };
        let cloud = if shape == 8 { [o.cover.to_bits(), o.size.to_bits(), o.detail.to_bits(), o.sun.to_bits()] } else { [0; 4] };
        Key { shape, seed, page, relief: o.relief.to_bits(), fog: o.fog.to_bits(), cloud }
    }
}

/// seed del passo successivo della sequenza (freshSeed senza il caso: cosi' la sequenza si ripete
/// uguale su ogni macchina): con Casuale cambia sempre forma, con le tavole sempre tavola
fn fresh(o: &Crs, last: u32) -> u32 {
    let n = pages().len() as u32;
    let a = Key::of(o, last);
    let mut next = next_seed(last);
    for _ in 0..64 {
        let b = Key::of(o, next);
        let same = (o.shape as u8 == 6 && b.shape == a.shape) || (o.shape as u8 == 7 && o.plate < 1.0 && next % n == last % n);
        if !same { break; }
        next = next_seed(next);
    }
    next
}

#[allow(dead_code)]
pub struct Page { pub id: u16, pub h: usize, pub px: Vec<u8> }

/// le 13 tavole SU/P (864 di larghezza, 16 livelli), decompresse una volta sola
pub fn pages() -> &'static [Page] {
    static P: OnceLock<Vec<Page>> = OnceLock::new();
    P.get_or_init(|| {
        let b: &[u8] = include_bytes!("../data/creste_tavole.bin");
        let mut out = Vec::new();
        let mut i = 1;
        for _ in 0..b[0] {
            let id = u16::from_le_bytes([b[i], b[i + 1]]);
            let h = u16::from_le_bytes([b[i + 2], b[i + 3]]) as usize;
            let n = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
            i += 8;
            let mut px = Vec::with_capacity(864 * h);
            for &x in &b[i..i + n] {
                px.extend(std::iter::repeat_n(x & 15, (x >> 4) as usize + 1));
            }
            px.resize(864 * h, 0);
            i += n;
            out.push(Page { id, h, px });
        }
        out
    })
}

/// campo calcolato: per ogni pixel il campo (f32) e nebbia + grana (due f16), 8 byte come la
/// texture Rg32Uint: meta' da caricare sulla GPU rispetto a quattro f32
pub struct Field { pub w: usize, pub h: usize, pub data: Vec<[u32; 2]> }

#[cfg_attr(not(test), allow(dead_code))]
impl Field {
    fn px(f: f32, m: f32, g: f32) -> [u32; 2] { [f.to_bits(), h16(m) as u32 | (h16(g) as u32) << 16] }
    /// (campo, nebbia, grana) del pixel i
    pub fn get(&self, i: usize) -> (f32, f32, f32) {
        let [a, b] = self.data[i];
        (f32::from_bits(a), f16(b as u16), f16((b >> 16) as u16))
    }
}

/// f32 -> f16 (arrotondato; niente subnormali: qui servono solo numeri fra +-65504)
pub fn h16(x: f32) -> u16 {
    let b = x.to_bits();
    let s = ((b >> 16) & 0x8000) as u16;
    let e = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let m = b & 0x7f_ffff;
    if e <= 0 { return s; }
    if e >= 31 { return s | 0x7bff; }
    let v = (((e as u32) << 10) | (m >> 13)) + ((m >> 12) & 1);
    s | v.min(0x7bff) as u16
}
#[cfg_attr(not(test), allow(dead_code))]
fn f16(h: u16) -> f32 {
    let s = ((h & 0x8000) as u32) << 16;
    let e = ((h >> 10) & 31) as u32;
    let m = (h & 0x3ff) as u32;
    if e == 0 { return f32::from_bits(s); }
    f32::from_bits(s | ((e + 127 - 15) << 23) | (m << 13))
}

struct Rng { s: u32 }
impl Rng {
    fn r(&mut self) -> f64 { self.s = next_seed(self.s); self.s as f64 / 4294967296.0 - 0.5 }
}

pub fn generate(k: &Key) -> Field {
    let (relief, fog) = (f32::from_bits(k.relief) as f64, f32::from_bits(k.fog) as f64);
    let mut rng = Rng { s: k.seed };
    let a: Vec<f32> = (0..65536).map(|_| rng.r() as f32).collect();
    let a = |i: i64| a[i.rem_euclid(65536) as usize] as f64;
    let n = |x: f64, y: f64| {
        let (i, j) = (x.floor(), y.floor());
        let (mut u, mut v) = (x - i, y - j);
        u *= u * (3.0 - 2.0 * u);
        v *= v * (3.0 - 2.0 * v);
        let k = (i as i64 + 256 * j as i64) & 65535;
        (a(k) * (1.0 - u) + a((k + 1) & 65535) * u) * (1.0 - v) + (a((k + 256) & 65535) * (1.0 - u) + a((k + 257) & 65535) * u) * v
    };
    let (sin, cos) = (f64::sin, f64::cos);
    if k.shape == 8 {
        return clouds(k, relief, fog, &n);
    }
    const W: usize = 1920;
    const H: usize = 1080;
    let mut field = vec![0f32; W * H];
    let mut mist = vec![0f32; W * H];
    let mut grain = vec![0f32; W * H];
    let pack = |field: Vec<f32>, mist: Vec<f32>, grain: Vec<f32>| Field {
        w: W, h: H, data: field.iter().zip(&mist).zip(&grain).map(|((f, m), g)| Field::px(*f, *m, *g)).collect(),
    };
    if k.shape == 7 {
        let pg = &pages()[k.page as usize];
        let (w, h, src) = (864usize, pg.h, &pg.px);
        let mut weights = vec![0f32; h];
        let mut vert = vec![0f32; w];
        for y in 0..h { for x in 0..w { let b = src[y * w + x] as f32; weights[y] += b; vert[x] += b; } }
        let total: f64 = weights.iter().map(|x| *x as f64).sum();
        let (mut pos, mut sum) = (0usize, 0f64);
        let mut lines = Vec::new();
        for j in 0..7 {
            let target = total * (j as f64 + 0.48 + 0.42 * rng.r()) / 7.0;
            while pos < h - 1 && sum < target { sum += weights[pos] as f64; pos += 1; }
            let mut arr = vec![0f32; w];
            let r = 24 + (40.0 * (rng.r() + 0.5)).floor() as usize;
            for x in 0..w { for y in pos.saturating_sub(r)..(pos + r).min(h) { arr[x] += src[y * w + x] as f32; } }
            for _ in 0..3 {
                let mut t = 0f32;
                for x in 0..w { t = (t as f64 * 0.93 + arr[x] as f64 * 0.07) as f32; arr[x] = t; }
                for x in (0..w).rev() { t = (t as f64 * 0.93 + arr[x] as f64 * 0.07) as f32; arr[x] = t; }
            }
            let _shift = rng.r();
            lines.push(pos as f64);
        }
        let read = |x: f64, y: f64| if x >= 0.0 && x < w as f64 && y >= 0.0 && y < h as f64 { src[y.floor() as usize * w + x.floor() as usize] as f64 / 15.0 } else { 0.0 };
        for x in 0..W {
            let u = x as f64 / W as f64;
            for y in 0..H {
                let v = y as f64 / H as f64;
                let kk = y * W + x;
                let m = n(u * 5.0, v * 4.0) + 0.43 * n(u * 13.0, v * 11.0) + 0.16 * n(42.0 * u, 31.0 * v) + 0.07 * n(120.0 * u, 90.0 * v);
                let band = u + 0.29 * v + 0.13 * m + 0.06 * n(y as f64 * 0.02, 11.0);
                let j = (band * 4.0).floor() as i64;
                let tx = (u - 0.5) * w as f64 / relief + 432.0 + a(40 + j) * 470.0;
                let ty = (v - 0.5) * 486.0 / relief + lines[(j + 1).clamp(0, 6) as usize];
                let ink = read(tx, ty);
                let shadow = read(tx + 21.0 * m + 6.0, ty - 14.0);
                let p = 0.19 + 0.36 * v + 0.24 * a(60 + j) + 0.12 * m + 0.29 * ink - 0.094 * shadow + 0.105 * read(u * w as f64, (v - 0.5) * 486.0 + h as f64 * 0.5);
                field[kk] = (8192.0 * p) as f32;
                mist[kk] = (fog * 760.0 * (m + 0.26 * ink)) as f32;
                grain[kk] = (rng.r() * 5.0) as f32;
            }
        }
        return pack(field, mist, grain);
    }
    let big_a = 6.28 * (a(10) + 0.5);
    let big_b = 6.28 * (a(11) + 0.5);
    if k.shape != 0 {
        let cl = |x: f64| x.clamp(0.0, 1.0);
        let edge = |x: f64| { let b = cl(0.5 + x); b * b * (3.0 - 2.0 * b) };
        let rough = |x: f64, y: f64| n(x, y) + 0.48 * n(2.17 * x, 2.1 * y) + 0.23 * n(4.32 * x, 4.7 * y) + 0.11 * n(x * 9.0, y * 9.0) + 0.052 * n(19.0 * x, 20.0 * y) + 0.027 * n(42.0 * x, 43.0 * y);
        let mut trace = vec![0f32; if k.shape == 5 { W * H } else { 0 }];
        if k.shape == 5 {
            for j in 0..11000 {
                let q = j as f64 / 11000.0;
                let mut px = 0.5 + 1.55 * (q - 0.5);
                let mut py = 0.72 * (q - 0.5) + 0.22 * sin(q * 5.0 + big_a);
                for i in 0..580 {
                    let (dx, dy) = (px - 0.5, py - 0.48);
                    let angle = 0.012 * relief * (1.9 - 4.0 * (dx * dx + dy * dy) + 0.75 * sin(px * 7.0 + big_b));
                    px += -0.6 * dy * angle + 0.004 * sin(py * 9.0 + big_a + 3.0 * q) + 0.0001;
                    py += 1.55 * dx * angle + 0.005 * cos(px * 11.0 + big_b + 2.0 * q);
                    let (ix, iy) = ((px * W as f64).floor(), (py * H as f64).floor());
                    if ix >= 0.0 && ix < W as f64 && iy >= 0.0 && iy < H as f64 {
                        let t = &mut trace[ix as usize + iy as usize * W];
                        *t = (*t as f64 + 0.45 + 0.55 * sin(i as f64 * 0.005)) as f32;
                    }
                }
            }
        }
        let tr = |i: i64| if i >= 0 && (i as usize) < trace.len() { trace[i as usize] as f64 } else { 0.0 };
        for x in 0..W {
            let u = x as f64 / W as f64;
            let strip = 0.35 * n(4.0 * u, 9.0) + 0.17 * n(13.0 * u, 11.0) + 0.04 * n(83.0 * u, 4.0) + 0.034 * n(460.0 * u, 5.0);
            let cut = n((u * 65.0).floor(), 40.0);
            for y in 0..H {
                let v = y as f64 / H as f64;
                let kk = x + y * W;
                let (bx, by) = (1.778 * (u - 0.5), v - 0.5);
                let m = rough(u * 4.0, v * 3.0);
                let p;
                let motion;
                match k.shape {
                    1 => {
                        let (mut tx, mut ty) = (bx, by);
                        for j in 0..5 {
                            let ox = tx;
                            tx += 0.27 * relief * sin(ty * 3.6 + big_a + j as f64 * 1.7);
                            ty += 0.19 * relief * cos(ox * 4.1 + big_b + j as f64 * 2.15);
                        }
                        let z = ty + 0.14 * tx + 0.025 * m + 0.21 * rough(tx * 3.0 + 12.0, ty * 6.0);
                        p = 0.48 + 0.31 * z + 0.17 * edge((z + 0.08) * 70.0) - 0.12 * edge((z - 0.13) * 150.0) + 0.045 * sin(z * 31.0) + 0.032 * sin(z * 98.0) * (-z.abs() * 4.0).exp();
                        motion = 0.46 * sin(8.0 * z + tx * 4.0);
                    }
                    2 => {
                        let mut q = 0.03 + 0.18 * v;
                        for j in 0..6i64 {
                            let dir = if j % 2 == 1 { 1.0 } else { -1.0 };
                            let b = u + v * (0.14 + 0.24 * a(91 + j));
                            let d = (0.5 + dir * (b - 0.58)) - (0.12 + j as f64 * 0.145 + 0.32 * a(77 + j) + 0.24 * relief * rough(3.0 * v, 12.0 * j as f64 + 3.0));
                            let w = edge(d / (0.002 + fog * 0.005));
                            q += w * (0.062 + 0.13 * (a(j + 21) + 0.5)) - 0.084 * (-d.abs() * 22.0).exp() + 0.078 * (-d.abs() * 275.0).exp();
                        }
                        p = q + 0.14 * u - 0.12 * v + 0.08 * m;
                        motion = m * 0.55;
                    }
                    3 => {
                        let z = v - 0.52 - strip * relief - 0.16 * cut;
                        let streak = 0.45 * n(156.0 * u, 2.0) + 0.32 * n(660.0 * u, 4.0) + 0.2 * n(1600.0 * u, 3.0);
                        p = 0.30 + 0.27 * v + 0.33 * edge(z * 85.0) + 0.06 * cut + 0.18 * strip - 0.18 * (-z.abs() * 9.0).exp() + (0.21 * streak + 0.12 * cut) * (-z.abs() * 3.0).exp() + 0.046 * edge((z + 0.17 + 0.05 * cut) * 160.0);
                        motion = streak * 0.65 + m * 0.4;
                    }
                    4 => {
                        let tx = bx + 0.38 * relief * rough(1.7 * bx, 1.8 * by + 11.0);
                        let ty = by + 0.33 * relief * rough(tx * 2.0 + 9.0, by * 2.0);
                        let z = 0.44 * tx + 0.56 * ty + 0.51 * n(2.0 * tx + 17.0, 2.0 * ty) + 0.11 * rough(4.0 * tx, 5.0 * ty);
                        let r = z * 14.0;
                        let f = r - r.floor();
                        p = 0.49 + 0.47 * z + 0.085 * (z * 4.0).floor() + 0.055 * (-f * 13.0).exp() + 0.085 * edge((f - 0.91) * 40.0) * (0.5 + n(3.0 * u, 6.0 * v));
                        motion = 0.4 * sin(z * 21.0) + 0.16 * m;
                    }
                    _ => {
                        let kk = kk as i64;
                        let d = tr(kk);
                        let near = (d * 4.0 + tr(kk - 1) + tr(kk + 1) + tr(kk - W as i64) + tr(kk + W as i64)) / 8.0;
                        p = 0.43 + 0.15 * v + 0.1 * bx + 0.09 * m + 0.15 * (1.0 + near).ln() + 0.025 * (1.0 + d).ln();
                        motion = 0.35 * m + 0.22 * sin(near * 0.14);
                    }
                }
                field[kk] = (8192.0 * (p + fog * 0.037 * m)) as f32;
                mist[kk] = (fog * 850.0 * motion) as f32;
                grain[kk] = (rng.r() * 5.0) as f32;
            }
        }
        return pack(field, mist, grain);
    }
    // creste: 7 profili, quelli fissi della pagina col seed 71, dal rumore con gli altri
    let mut profiles: Vec<Vec<f64>> = vec![
        vec![0.12, 0.04, 0.16, 0.07, 0.17, 0.22, 0.11, 0.17, 0.06, 0.12, 0.02],
        vec![0.08, 0.22, 0.32, 0.27, 0.15, 0.25, 0.36, 0.25, 0.19, 0.28, 0.14],
        vec![0.36, 0.26, 0.41, 0.38, 0.28, 0.44, 0.49, 0.39, 0.32, 0.16, 0.29],
        vec![0.27, 0.39, 0.51, 0.45, 0.57, 0.61, 0.53, 0.36, 0.47, 0.33, 0.23],
        vec![0.38, 0.22, 0.075, 0.29, 0.58, 0.72, 0.68, 0.59, 0.51, 0.39, 0.52],
        vec![0.54, 0.68, 0.77, 0.71, 0.83, 0.88, 0.79, 0.69, 0.58, 0.63, 0.45],
        vec![0.62, 0.81, 0.86, 0.92, 0.89, 0.98, 0.91, 0.85, 0.77, 0.73, 0.68],
    ];
    if k.seed != 71 {
        for (l, p) in profiles.iter_mut().enumerate() {
            for (j, x) in p.iter_mut().enumerate() {
                *x = 0.12 + l as f64 * 0.116 + 0.38 * n(j as f64 * 0.58 + 8.0, l as f64 + 2.0) + 0.18 * n(j as f64 * 0.22, l as f64 * 0.5);
            }
        }
    }
    let mut hh = [0f64; 7];
    for x in 0..W {
        let u = x as f64 / W as f64;
        for (l, p) in profiles.iter().enumerate() {
            let b = u * 10.0 + 0.08 * sin(u * 37.0 + l as f64);
            let i = (b.floor() as i64).clamp(0, 9) as usize;
            let mut z = p[i] + (p[i + 1] - p[i]) * (b - i as f64);
            let mut f = 8.0;
            while f < 1300.0 {
                z += 0.125 * (8.0f64 / f).powf(0.84) * n(u * f, l as f64 * 17.0 + f);
                f *= 2.0;
            }
            hh[l] = 0.48 + (z - 0.48) * relief;
        }
        for y in 0..H {
            let v = y as f64 / H as f64;
            let kk = y * W + x;
            let mut r = 0.0;
            for (l, h) in hh.iter().enumerate() {
                let d = v - h;
                let t = (0.5 + d / (0.006 + fog * 0.008 * (6 - l) as f64)).clamp(0.0, 1.0);
                r += (l as f64 + 1.0 - r) * t * t * (3.0 - 2.0 * t);
            }
            let m = n(u * 5.0, v * 5.0) + 0.46 * n(u * 12.0, v * 15.0) + 0.21 * n(u * 26.0, v * 31.0) + 0.095 * n(u * 62.0, v * 72.0) + 0.04 * n(u * 140.0, v * 153.0);
            field[kk] = (8192.0 * (0.073 * r + 0.45 * v + 0.054 * sin(6.0 * u + 2.0 * v) + fog * 0.045 * m)) as f32;
            mist[kk] = (fog * 850.0 * m) as f32;
            grain[kk] = (rng.r() * 4.0) as f32;
        }
    }
    pack(field, mist, grain)
}

/// nuvole: campo piu' grande (2560 x 1440) da cui il vento ritaglia la finestra 1920 x 1080
fn clouds(k: &Key, relief: f64, fog: f64, n: &(dyn Fn(f64, f64) -> f64 + Sync)) -> Field {
    const WC: usize = 2560;
    const HC: usize = 1440;
    let [cover, size, detail, sun] = k.cloud.map(|b| f32::from_bits(b) as f64);
    let scale = 3.35 / size;
    let theta = sun * std::f64::consts::PI / 180.0;
    let mut d = vec![0f32; WC * HC];
    let mut mm = vec![0f32; WC * HC];
    // righe in parallelo: qui nessun numero a caso, solo rumore
    let rows = |y0: usize, dd: &mut [f32], md: &mut [f32]| {
        for (r, (drow, mrow)) in dd.chunks_mut(WC).zip(md.chunks_mut(WC)).enumerate() {
            let y = y0 + r;
            for x in 0..WC {
                let u = (x as f64 - 1280.0) / 1080.0;
                let v = (y as f64 - 720.0) / 1080.0;
                let bx = u * scale + 43.0;
                let by = v * scale * 1.24 + 36.0;
                let mut uu = bx + 0.55 * n(bx * 0.89, by * 0.89) + 0.16 * n(bx * 3.0, by * 3.0);
                let mut vv = by + 0.62 * n(bx * 0.93 + 23.0, by * 0.93) + 0.19 * n(bx * 3.0 + 12.0, by * 3.0);
                let (mut z, mut amp) = (0.0, 1.0);
                for j in 0..9 {
                    let q = n(uu, vv);
                    z += amp * if j == 0 { q } else { 0.22 - q.abs() };
                    let tmp = uu;
                    uu = 1.69 * uu + 1.23 * vv + 13.0;
                    vv = 1.69 * vv - 1.23 * tmp + 17.0;
                    amp *= 0.43 + 0.195 * detail;
                }
                let h = z + 0.22 * n(bx * 0.51, by * 0.48 + 5.0) + 0.19 * v + (cover - 0.5) * 1.45;
                drow[x] = h as f32;
                mrow[x] = (n(bx * 2.0, by * 2.0) + 0.55 * n(bx * 5.0, by * 5.0)) as f32;
            }
        }
    };
    // lascia due core al motore
    let par = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(4).saturating_sub(2).clamp(1, 6);
    let per = HC.div_ceil(par);
    std::thread::scope(|s| {
        for (i, (dd, md)) in d.chunks_mut(per * WC).zip(mm.chunks_mut(per * WC)).enumerate() {
            let rows = &rows;
            s.spawn(move || rows(i * per, dd, md));
        }
    });
    let round = |x: f64| (x + 0.5).floor() as i64;
    let taps: Vec<i64> = [3.0, 9.0, 23.0, 51.0, 98.0, 155.0].iter().map(|r: &f64| round(r * theta.cos()) + WC as i64 * round(-r * theta.sin())).collect();
    let nn = (WC * HC) as i64;
    let mut data = vec![[0u32; 2]; WC * HC];
    for y in 0..HC {
        for x in 0..WC {
            let kk = y * WC + x;
            let h = d[kk] as f64;
            let (mut oc, mut rim) = (0.0, 0.0);
            for (i, t) in taps.iter().enumerate() {
                let j = kk as i64 + t;
                let b = if j >= 0 && j < nn { d[j as usize] as f64 } else { h };
                oc += (b + 0.03 - h * 0.42).max(0.0);
                rim += (h - b) / (i as f64 + 1.0);
            }
            let alpha = 1.0 / (1.0 + (-h * 12.0 / (0.65 + fog * 0.4)).exp());
            let sunl = (-oc * 1.04).exp();
            let light = 0.23 + 0.32 * sunl + 0.21 * rim + 0.17 * (-h.abs() * 6.0).exp() - 0.16 * h;
            let m = mm[kk] as f64;
            let l = 8192.0 * (0.065 + 0.11 * y as f64 / HC as f64 + (0.018 * relief) * m + alpha * (0.14 + relief * (light - 0.13)) + 0.08 * fog * h);
            data[kk] = Field::px(l as f32, (alpha * m * 385.0) as f32, 0.0);
        }
    }
    Field { w: WC, h: HC, data }
}

// ---------------------------------------------------------------------------------------------
// GPU

/// tavolozza e onda dell'effetto (update() della pagina), condivisa dal generatore e da fs_crs
pub const LUT_WGSL: &str = r#"
// k riga dell'onda 0..255, i luminosita' 0..255: colore 0..255
fn crs_lut(k: f32, i: f32, con: f32, bri: f32, duo: f32, lo: vec3<f32>, hi: vec3<f32>) -> vec3<f32> {
    var cs = array<vec3<f32>, 9>(vec3<f32>(3.0, 13.0, 19.0), vec3<f32>(5.0, 44.0, 51.0), vec3<f32>(16.0, 66.0, 71.0), vec3<f32>(48.0, 44.0, 57.0), vec3<f32>(119.0, 37.0, 49.0), vec3<f32>(214.0, 33.0, 45.0), vec3<f32>(249.0, 75.0, 64.0), vec3<f32>(255.0, 161.0, 130.0), vec3<f32>(255.0, 222.0, 189.0));
    let z = clamp((i / 255.0 - 0.5) * con + 0.5 + bri, 0.0, 1.0);
    let p = 7.999 * z + (k - 128.0) / 128.0 * 1.85 * 4.0 * z * (1.0 - z);
    if (duo > 0.5) { return clamp(lo * 255.0 + (hi - lo) * 255.0 * p / 7.999, vec3<f32>(0.0), vec3<f32>(255.0)); }
    let j = clamp(i32(floor(p)), 0, 7);
    var t = clamp(p - f32(j), 0.0, 1.0);
    t = 0.6 * t + 0.4 * t * t * (3.0 - 2.0 * t);
    return mix(cs[j], cs[j + 1], t);
}
// riga dell'onda all'altezza y (0..1), luce 0..1 e onda
fn crs_row(y: f32, light: f32, amp: f32) -> f32 {
    let t = 6.2831853 * light;
    return f32(i32(128.0 + amp * (93.0 * sin(t + 3.7 * y) + 33.0 * sin(2.0 * t - 5.0 * y))));
}
fn crs_luma(c: vec3<f32>) -> f32 { return floor((54.0 * c.r + 183.0 * c.g + 19.0 * c.b + 128.0) / 256.0); }
"#;

/// l'effetto sulle altre sorgenti (comp.rs, dopo il canale; COMMON davanti)
pub const FX_WGSL: &str = r#"
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
@fragment fn fs_crs(i: VOut) -> @location(0) vec4<f32> {
    let s = textureSampleLevel(t0, smp, i.uv, 0.0);
    let c = floor(clamp(s.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + 0.5);
    let row = crs_row(i.uv.y, u.a.x, u.a.y);
    let l = crs_lut(row, crs_luma(c), u.b.x, u.b.y, u.a.w, u.c.rgb, u.d.rgb);
    return vec4<f32>(mix(c, l, u.a.z) / 255.0, s.a);
}
"#;

const GEN_WGSL: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
// a: luce, onda, moto (nuvole), potenza | b: duo, effetto, contrasto, luminosita'
// c: ombre, nuvole | d: luci | e: spostamento del vento (dx, dy)
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, e: vec4<f32> };
@group(0) @binding(0) var tf: texture_2d<u32>;
@group(0) @binding(1) var<uniform> u: U;
@vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
// colore della scena per l'indice 0..8191 (la lut di createScene)
fn scene(k: i32, power: f32) -> vec3<f32> {
    var cs = array<vec3<f32>, 9>(vec3<f32>(4.0, 17.0, 22.0), vec3<f32>(6.0, 55.0, 62.0), vec3<f32>(49.0, 47.0, 63.0), vec3<f32>(133.0, 46.0, 57.0), vec3<f32>(228.0, 43.0, 50.0), vec3<f32>(255.0, 157.0, 126.0), vec3<f32>(211.0, 76.0, 71.0), vec3<f32>(106.0, 27.0, 41.0), vec3<f32>(15.0, 18.0, 26.0));
    let i = k & 8191;
    let j = i / 1024;
    var b = f32(i) / 1024.0 - f32(j);
    b = b * 0.4 + 0.6 * b * b * (3.0 - 2.0 * b);
    return floor(min(vec3<f32>(252.0), mix(cs[j], cs[j + 1], b) * power));
}
// (campo, nebbia, grana)
fn at(p: vec2<i32>) -> vec3<f32> {
    let d = vec2<i32>(textureDimensions(tf));
    let v = textureLoad(tf, clamp(p, vec2<i32>(0), d - vec2<i32>(1)), 0);
    return vec3<f32>(bitcast<f32>(v.x), unpack2x16float(v.y));
}
fn bil(p: vec2<i32>, f: vec2<f32>) -> f32 {
    return at(p).x * (1.0 - f.x) * (1.0 - f.y) + at(p + vec2<i32>(1, 0)).x * f.x * (1.0 - f.y) + at(p + vec2<i32>(0, 1)).x * (1.0 - f.x) * f.y + at(p + vec2<i32>(1, 1)).x * f.x * f.y;
}
@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(floor(i.uv * vec2<f32>(1920.0, 1080.0)));
    let t = u.a.x;
    let wave = u.a.y;
    let ph = t * 6.2831853;
    let shift = 8192.0 * (t + 0.036 * sin(ph));
    let amp = wave * sin(ph);
    let off = shift + 125.0 * wave * sin(ph + f32(px.y) * 0.006);
    var c: vec3<f32>;
    if (u.c.w > 0.5) {
        // nuvole: due finestre mosse dal vento, sfumate fra loro lungo il loop
        let mo = u.a.z;
        let mb = select(mo - 0.5, mo + 0.5, mo < 0.5);
        let blend = 0.5 - 0.5 * cos(mo * 6.2831853);
        let pa = vec2<f32>(320.0 + (0.5 - mo) * u.e.x, 180.0 - (0.5 - mo) * u.e.y);
        let pb = vec2<f32>(320.0 + (0.5 - mb) * u.e.x, 180.0 - (0.5 - mb) * u.e.y);
        let ia = vec2<i32>(floor(pa));
        let ib = vec2<i32>(floor(pb));
        let z = bil(px + ia, pa - floor(pa)) * blend + bil(px + ib, pb - floor(pb)) * (1.0 - blend);
        let m = at(px + ia).y * blend + at(px + ib).y * (1.0 - blend);
        c = scene(i32(z + off + amp * m), u.a.w);
    } else {
        let v = at(px);
        c = clamp(scene(i32(v.x + off + v.y * amp), u.a.w) + f32(i32(v.z)), vec3<f32>(0.0), vec3<f32>(255.0));
    }
    if (u.b.x > 0.5) {
        let row = crs_row(i.uv.y, t, wave);
        let l = crs_lut(row, crs_luma(c), u.b.z, u.b.w, 1.0, u.c.rgb, u.d.rgb);
        c = mix(c, l, u.b.y);
    } else {
        c = clamp((c - 128.0) * u.b.z + 128.0 + u.b.w * 255.0, vec3<f32>(0.0), vec3<f32>(255.0));
    }
    return vec4<f32>(c / 255.0, 1.0);
}
"#;

pub fn gen_shader() -> String { format!("{GEN_WGSL}{LUT_WGSL}") }

struct GCh {
    res: (u32, u32),
    view: wgpu::TextureView,
    ubuf: wgpu::Buffer,
    /// campo sulla GPU: chiave, texture, bind group, nuvole
    field: Option<(Key, wgpu::Texture, wgpu::BindGroup, bool)>,
    /// campo nuovo che sale sulla GPU a strisce, un pezzo per frame (niente scatti): chiave, campo,
    /// prossima riga, texture dietro
    up: Option<(Key, Field, usize, wgpu::Texture)>,
    /// texture libera per il prossimo campo
    spare: Option<wgpu::Texture>,
    /// calcolo in corso sul thread
    job: Option<(Key, Receiver<Field>)>,
    /// campi pronti non ancora caricati (il prossimo della sequenza)
    ready: Vec<(Key, Field)>,
    /// sequenza: ultimo passo e il suo seed (per non rifare la catena a ogni frame)
    step: (i64, u32, u32),
}

pub struct Gpu {
    fmt: wgpu::TextureFormat,
    bgl: wgpu::BindGroupLayout,
    pipe: wgpu::RenderPipeline,
    chans: HashMap<usize, GCh>,
}

impl Gpu {
    pub fn new(device: &wgpu::Device, fmt: wgpu::TextureFormat) -> Self {
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("creste"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("creste"), source: wgpu::ShaderSource::Wgsl(gen_shader().into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("creste"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Gpu { fmt, bgl, pipe, chans: HashMap::new() }
    }

    /// disegna il frame del canale `ch`; `t` tempo del canale (s)
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, o: &Crs, t: f32, res: (u32, u32)) {
        let (w, h) = (res.0.max(16), res.1.max(16));
        if self.chans.get(&ch).is_none_or(|c| c.res != (w, h)) {
            let old = self.chans.remove(&ch);
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("creste"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.fmt,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&Default::default());
            let ubuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("creste"), size: 80, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let (job, ready) = old.map(|c| (c.job, c.ready)).unwrap_or((None, Vec::new()));
            self.chans.insert(ch, GCh { res: (w, h), view, ubuf, field: None, up: None, spare: None, job, ready, step: (-1, 0, 0) });
        }
        let c = self.chans.get_mut(&ch).unwrap();

        // seed del passo della sequenza
        let n = match o.seq as u8 {
            1 => (t / o.every.max(0.5)).floor() as i64,
            2 => (t / o.lp.max(0.1)).floor() as i64,
            _ => 0,
        }
        .max(0);
        if c.step.0 < 0 || c.step.2 != o.seed || n < c.step.0 {
            c.step = (0, o.seed, o.seed);
        }
        while c.step.0 < n {
            c.step.1 = fresh(o, c.step.1);
            c.step.0 += 1;
        }
        let key = Key::of(o, c.step.1);
        let next = if o.seq >= 1.0 { Some(Key::of(o, fresh(o, c.step.1))) } else { None };

        // calcoli finiti
        if let Some((k, rx)) = &c.job {
            match rx.try_recv() {
                Ok(f) => { let k = *k; c.ready.push((k, f)); c.job = None; }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => c.job = None,
                Err(_) => {}
            }
        }
        c.ready.retain(|(k, _)| *k == key || Some(*k) == next);
        // il campo giusto pronto: sale sulla GPU in 6 strisce, poi prende il posto di quello di prima
        if c.up.as_ref().is_some_and(|u| u.0 != key) {
            let (_, _, _, tex) = c.up.take().unwrap();
            c.spare = Some(tex);
        }
        if c.up.is_none() && c.field.as_ref().is_none_or(|f| f.0 != key) {
            if let Some(i) = c.ready.iter().position(|(k, _)| *k == key) {
                let (k, f) = c.ready.swap_remove(i);
                let tex = match c.spare.take() {
                    Some(tex) if tex.width() as usize == f.w && tex.height() as usize == f.h => tex,
                    _ => device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("creste campo"),
                        size: wgpu::Extent3d { width: f.w as u32, height: f.h as u32, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rg32Uint,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    }),
                };
                c.up = Some((k, f, 0, tex));
            }
        }
        if let Some((k, f, row, tex)) = &mut c.up {
            let band = f.h.div_ceil(6);
            let n = band.min(f.h - *row);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: *row as u32, z: 0 }, aspect: wgpu::TextureAspect::All },
                bytemuck::cast_slice(&f.data[*row * f.w..(*row + n) * f.w]),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(f.w as u32 * 8), rows_per_image: Some(n as u32) },
                wgpu::Extent3d { width: f.w as u32, height: n as u32, depth_or_array_layers: 1 },
            );
            *row += n;
            if *row >= f.h {
                let k = *k;
                let (_, _, _, tex) = c.up.take().unwrap();
                let fv = tex.create_view(&Default::default());
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &self.bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&fv) },
                        wgpu::BindGroupEntry { binding: 1, resource: c.ubuf.as_entire_binding() },
                    ],
                });
                if let Some((_, old, ..)) = c.field.replace((k, tex, bg, k.shape == 8)) {
                    c.spare = Some(old);
                }
            }
        }
        // un calcolo alla volta: prima il campo che serve, poi il prossimo della sequenza
        if c.job.is_none() {
            let have = |k: &Key| c.ready.iter().any(|(r, _)| r == k) || c.field.as_ref().is_some_and(|f| f.0 == *k) || c.up.as_ref().is_some_and(|u| u.0 == *k);
            let want = if !have(&key) { Some(key) } else { next.filter(|k| !have(k)) };
            if let Some(k) = want {
                let (tx, rx) = channel();
                let ok = std::thread::Builder::new().name("creste".into()).spawn(move || { let _ = tx.send(generate(&k)); }).is_ok();
                if ok { c.job = Some((k, rx)); }
            }
        }

        let theta = o.dir as f64 * std::f64::consts::PI / 180.0;
        let speed = o.wind as f64;
        let mo = {
            let x = t as f64 / o.lp.max(0.1) as f64 + o.phase as f64;
            (x - x.floor()) as f32
        };
        let u = [
            o.light_at(t), o.amp, mo, o.power,
            o.duo, o.mix, o.con, o.bri,
            o.dark[0], o.dark[1], o.dark[2], if c.field.as_ref().is_some_and(|f| f.3) { 1.0 } else { 0.0 },
            o.light[0], o.light[1], o.light[2], 0.0,
            (500.0 * speed * theta.cos()) as f32, (300.0 * speed * theta.sin()) as f32, 0.0, 0.0,
        ];
        queue.write_buffer(&c.ubuf, 0, bytemuck::cast_slice(&u));
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("creste"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &c.view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        if let Some((_, _, bg, _)) = &c.field {
            rp.set_pipeline(&self.pipe);
            rp.set_bind_group(0, bg, &[]);
            rp.draw(0..3, 0..1);
        }
    }

    /// seed mostrato ora dal generatore del canale (con la sequenza cambia)
    pub fn seed_now(&self, ch: usize) -> Option<u32> {
        self.chans.get(&ch).filter(|c| c.step.0 >= 0).map(|c| c.step.1)
    }

    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> {
        self.chans.get(&ch).map(|c| &c.view)
    }
}

// ---------------------------------------------------------------------------------------------
// particelle (particles() della pagina): i numeri a caso sono quelli della pagina (stesso seed,
// stessa sequenza), calcolati una volta per seed e densita'; il resto lo fa la GPU a ogni frame

/// 5 numeri a caso per particella (x, y, fase, raggio, soglia), come le 5 chiamate a rand()
pub fn px_rands(seed: u32, n: usize) -> Vec<[f32; 5]> {
    let mut s = seed ^ 0x97e4055;
    let mut r = || { s = next_seed(s); (s as f64 / 4294967296.0) as f32 };
    (0..n).map(|_| [r(), r(), r(), r(), r()]).collect()
}

const PX_WGSL: &str = r#"
// a: w, h, scala, d | b: angolo del ciclo, movimento, raggio, opacita' | c: soglia, base, distribuzione, colore
// d: tinta, stile (1 superficie, 2 solo particelle)
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32> };
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var<uniform> u: U;
struct VB { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_base(@builtin(vertex_index) i: u32) -> VB {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VB;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
@fragment fn fs_base(i: VB) -> @location(0) vec4<f32> {
    if (u.d.w > 1.5) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    let d = vec2<i32>(textureDimensions(src));
    let c = textureLoad(src, clamp(vec2<i32>(i.pos.xy), vec2<i32>(0), d - vec2<i32>(1)), 0);
    return vec4<f32>(c.rgb * min(u.c.y, 1.0), c.a);
}
fn px(p: vec2<i32>) -> vec4<f32> {
    let d = vec2<i32>(textureDimensions(src));
    return textureLoad(src, clamp(p, vec2<i32>(0), d - vec2<i32>(1)), 0);
}
fn lm(p: vec2<i32>) -> f32 { return dot(px(p).rgb * 255.0, vec3<f32>(54.0, 183.0, 19.0)) / 65280.0; }
struct VP { @builtin(position) pos: vec4<f32>, @location(0) ctr: vec2<f32>, @location(1) col: vec3<f32>, @location(2) al: vec2<f32> };
@vertex fn vs_px(@builtin(vertex_index) vi: u32, @location(0) r4: vec4<f32>, @location(1) gate: f32) -> VP {
    var o: VP;
    let w = u.a.x;
    let h = u.a.y;
    let sc = u.a.z;
    let dd = u.a.w;
    var x = dd + r4.x * (w - 2.0 * dd - 1.0);
    var y = dd + r4.y * (h - 2.0 * dd - 1.0);
    let ph = r4.z * 6.2831853;
    let r = r4.w;
    let ip = vec2<i32>(i32(x), i32(y));
    let di = i32(dd);
    let c = px(ip);
    let l = lm(ip);
    let dx = lm(ip + vec2<i32>(di, 0)) - lm(ip - vec2<i32>(di, 0));
    let dy = lm(ip + vec2<i32>(0, di)) - lm(ip - vec2<i32>(0, di));
    let mag = sqrt(dx * dx + dy * dy);
    let s = i32(u.c.z + 0.5);
    var val = min(1.0, 0.13 + 0.47 * l + 0.95 * mag);
    if (s == 1) { val = min(1.0, mag * 3.8); } else if (s == 2) { val = l; } else if (s == 3) { val = 1.0 - l; }
    let a = clamp((val - u.c.x) * 4.0, 0.0, 1.0) * clamp((val - gate) * 6.0, 0.0, 1.0) * u.b.w * c.a;
    if (a < 0.008) { o.pos = vec4<f32>(-9.0, -9.0, 0.0, 1.0); return o; }
    let ang = u.b.x + ph + 2.7 * x / w + 4.4 * y / h;
    let flow = u.b.y * sc * (0.18 + 0.82 * r);
    let along = flow * sin(ang);
    let across = 0.23 * flow * cos(ang * 2.0 + ph);
    x += (-dy * along + dx * across + 0.025 * along) / (mag + 0.025);
    y += (dx * along + dy * across + 0.025 * across) / (mag + 0.025);
    let radius = max(0.56, u.b.z * sc * (0.27 + 1.18 * r * r));
    let lim = radius + 0.55;
    if (u.c.w > 0.5) { o.col = u.d.rgb; } else { o.col = min(vec3<f32>(1.0), c.rgb * 1.3 + vec3<f32>(55.0, 48.0, 44.0) / 255.0); }
    let k = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u)) * 2.0 - 1.0;
    let q = vec2<f32>(x, y) + k * (lim + 1.0) + 0.5;
    o.pos = vec4<f32>(q.x / w * 2.0 - 1.0, 1.0 - q.y / h * 2.0, 0.0, 1.0);
    o.ctr = vec2<f32>(x, y);
    o.al = vec2<f32>(a, lim);
    return o;
}
@fragment fn fs_px(i: VP) -> @location(0) vec4<f32> {
    let f = i.al.x * min(1.0, i.al.y - length(i.pos.xy - 0.5 - i.ctr));
    if (f <= 0.0) { discard; }
    // somma come la pagina: out += f * colore * (1 - out)
    return vec4<f32>(f * i.col, 0.0);
}
"#;

struct PCh {
    key: (u32, usize),
    n: usize,
    vbuf: wgpu::Buffer,
    ubuf: wgpu::Buffer,
}

/// particelle di tutti i canali (comp.rs: prepare col &mut, draw quando le texture sono pronte)
pub struct Px {
    bgl: wgpu::BindGroupLayout,
    base: wgpu::RenderPipeline,
    part: wgpu::RenderPipeline,
    chans: HashMap<usize, PCh>,
}

impl Px {
    pub fn new(device: &wgpu::Device, fmt: wgpu::TextureFormat) -> Self {
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("creste particelle"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("creste particelle"), source: wgpu::ShaderSource::Wgsl(PX_WGSL.into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let base = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("creste base"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_base"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_base"), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32];
        let blend = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::OneMinusDst, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        };
        let part = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("creste particelle"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &m,
                entry_point: Some("vs_px"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 20, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs })],
            },
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_px"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })] }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Px { bgl, base, part, chans: HashMap::new() }
    }

    /// numeri a caso (se cambiano seed o densita') e uniform del frame; `t` tempo del canale
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, ch: usize, o: &Crs, seed: u32, t: f32, res: (u32, u32)) {
        let n = (o.count.round().clamp(1.0, 100.0) * 1700.0) as usize;
        let key = (seed, n);
        if self.chans.get(&ch).is_none_or(|c| c.key != key) {
            let r = px_rands(seed, n);
            let vbuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("creste particelle"), size: (n * 20) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            queue.write_buffer(&vbuf, 0, bytemuck::cast_slice(&r));
            let ubuf = match self.chans.remove(&ch) {
                Some(c) => c.ubuf,
                None => device.create_buffer(&wgpu::BufferDescriptor { label: Some("creste particelle"), size: 64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
            };
            self.chans.insert(ch, PCh { key, n, vbuf, ubuf });
        }
        let (w, h) = (res.0.max(16) as f32, res.1.max(16) as f32);
        let scale = (w / 1920.0).min(h / 1080.0);
        let d = (4.0 * scale).round().max(1.0);
        let cyc = {
            let x = t as f64 / o.lp.max(0.1) as f64 + o.phase as f64;
            ((x - x.floor()) * std::f64::consts::TAU) as f32
        };
        let u = [
            w, h, scale, d,
            cyc, o.pmove, o.psize, o.opac,
            o.gate, o.base, o.pxsrc, o.pxcol,
            o.tint[0], o.tint[1], o.tint[2], o.px,
        ];
        queue.write_buffer(&self.chans[&ch].ubuf, 0, bytemuck::cast_slice(&u));
    }

    /// da `src` a `dst`: l'immagine sotto (attenuata o nera) e sopra le particelle
    pub fn draw(&self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, ch: usize, src: &wgpu::TextureView, dst: &wgpu::TextureView) {
        let Some(c) = self.chans.get(&ch) else { return };
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) },
                wgpu::BindGroupEntry { binding: 1, resource: c.ubuf.as_entire_binding() },
            ],
        });
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("creste particelle"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        rp.set_bind_group(0, &bg, &[]);
        rp.set_pipeline(&self.base);
        rp.draw(0..3, 0..1);
        rp.set_pipeline(&self.part);
        rp.set_vertex_buffer(0, c.vbuf.slice(..));
        rp.draw(0..4, 0..c.n as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(f: &Field) -> (f64, f64, f64) {
        let v: Vec<f64> = (0..f.data.len()).map(|i| f.get(i).0 as f64).collect();
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64;
        (mean, var.sqrt(), (0..f.data.len()).map(|i| f.get(i).1.abs() as f64).sum::<f64>() / v.len() as f64)
    }

    #[test]
    fn tavole() {
        let p = pages();
        assert_eq!(p.len(), 13);
        assert!(p.iter().all(|x| x.px.len() == 864 * x.h && x.px.iter().any(|v| *v > 8)));
        assert_eq!((p[0].id, p[12].id), (1, 125));
    }

    #[test]
    fn tutte_le_forme() {
        let o = Crs::default();
        for shape in [0u8, 1, 2, 3, 4, 5, 7, 8] {
            let mut oo = o;
            oo.shape = shape as f32;
            let k = Key::of(&oo, 71);
            let t = std::time::Instant::now();
            let f = generate(&k);
            let (mean, sd, mist) = stats(&f);
            eprintln!("forma {shape} {}: {} ms, media {mean:.0} sd {sd:.0} nebbia {mist:.0}", SHAPES[shape as usize], t.elapsed().as_millis());
            assert!((0..f.data.len()).all(|i| { let (a, b, c) = f.get(i); a.is_finite() && b.is_finite() && c.is_finite() }), "forma {shape}");
            assert!(sd > 100.0, "forma {shape} piatta: {sd}");
            assert_eq!((f.w, f.h), if shape == 8 { (2560, 1440) } else { (1920, 1080) });
        }
    }

    #[test]
    fn particelle_come_la_pagina() {
        // prima particella della pagina col seed 71: state = 71 ^ 0x97e4055, poi l'LCG
        let r = px_rands(71, 2);
        let mut s: u32 = 71 ^ 0x97e4055;
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        assert_eq!(r[0][0], (s as f64 / 4294967296.0) as f32);
        assert!(r.iter().flatten().all(|x| (0.0..1.0).contains(x)));
        let mut o = Crs::default();
        o.apply(&json!({ "px": 2, "pxsrc": 1, "tint": "#ffffff", "count": 250, "pmove": 30 }));
        assert_eq!((o.px, o.pxsrc, o.tint, o.count, o.pmove), (2.0, 1.0, [1.0, 1.0, 1.0], 100.0, 30.0));
        assert_eq!(o.json()["tint"], json!("#ffffff"));
    }

    #[test]
    fn mezza_precisione() {
        for x in [0.0f32, 1.0, -2.0, 0.333, 850.7, -1499.2, 2.4999, 65000.0] {
            let y = f16(h16(x));
            assert!((y - x).abs() <= x.abs() / 1024.0 + 1e-6, "{x} -> {y}");
        }
        assert_eq!(f16(h16(1e9)), 65504.0);
    }

    #[test]
    fn stesso_seed_stessa_immagine() {
        let mut o = Crs::default();
        o.shape = 2.0;
        let a = generate(&Key::of(&o, 5));
        let b = generate(&Key::of(&o, 5));
        let c = generate(&Key::of(&o, 6));
        assert!(a.data == b.data);
        assert!(a.data != c.data);
    }

    #[test]
    fn parametri_e_sequenza() {
        let mut o = Crs::default();
        o.apply(&json!({ "mode": "duo", "seed": 4000000000u32, "shape": 6, "dark": "#102030", "period": 33.33, "seq": 1.4 }));
        assert_eq!((o.duo, o.amp, o.mix, o.seed, o.shape, o.seq), (1.0, 0.0, 1.0, 4000000000, 6.0, 1.0));
        assert_eq!(o.period, 33.3);
        let j = o.json();
        assert_eq!(j["dark"], json!("#102030"));
        let mut b = Crs::default();
        b.apply(&j);
        assert_eq!(b, o);
        // Casuale: ogni passo cambia forma
        let mut s = o.seed;
        for _ in 0..20 {
            let n = fresh(&o, s);
            assert_ne!(Key::of(&o, n).shape, Key::of(&o, s).shape);
            assert!(Key::of(&o, n).shape < 6);
            s = n;
        }
        // tavole dal seed: ogni passo cambia tavola
        o.shape = 7.0;
        let mut s = 71;
        for _ in 0..20 {
            let n = fresh(&o, s);
            assert_ne!(Key::of(&o, n).page, Key::of(&o, s).page);
            s = n;
        }
        assert_eq!(Key::of(&Crs::default(), 71).page, (71 % 13) as u8);
    }

    #[test]
    fn shader_validi() {
        for (name, src) in [("gen", gen_shader()), ("fx", format!("{}{LUT_WGSL}{FX_WGSL}", FX_HEAD)), ("particelle", PX_WGSL.to_string())] {
            let m = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
    }

    // la testa di COMMON che serve a fs_crs
    const FX_HEAD: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@group(0) @binding(0) var t0: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
"#;
}
