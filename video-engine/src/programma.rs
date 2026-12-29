//! Effetti sul programma (28/12/2026), come la "Composition" della Regia web v56: caleidoscopio, glitch
//! a righe, colonne e blocchi che segue la musica, contrasto che affonda le ombre, limite del bianco.
//! Stanno fra il mix e il master: li prendono uscite "pgm", anteprima e registrazione.
//!
//! La pagina ridisegna l'immagine una striscia alla volta; qui e' un passaggio solo. Ogni pixel dell'uscita
//! risale da dove arriva (strisce sottili, blocchi, colonne, righe, caleidoscopio: l'ordine della pagina al
//! contrario). Gli spostamenti delle strisce stanno in una texture larga LUT (riga 0) coi blocchi (riga 1).
//! Con tutto a zero il passaggio non si fa.
//!
//! Dalla v66 (29/12): direzione 3 "Shift Glitch" (una copia dell'immagine tagliata in riquadri spostati, unita
//! all'originale; il cursore e' l'opacita') e "Bianchi in colore" (solo con la griglia VJ accesa: le aree bianche
//! prendono la tinta vicina, i fili bianchi restano).
//!
//! Il limite del bianco della pagina v56, sopra la soglia, scendeva sempre fino al minimo (divideva due volte per
//! il guadagno); qui si ferma alla luminosita' giusta.

use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

pub const LUT: usize = 2048;
const BLOCCHI: usize = 32;
/// misura della luminosita' per il limite del bianco
const MW: u32 = 32;
const MH: u32 = 18;
const TAU: f32 = std::f32::consts::TAU;
const SOGLIA: f32 = 0.003;
/// immagine ridotta per i bianchi in colore: media attorno a ogni punto (il livello 4,5 della pagina) e misura
const GW: u32 = 96;
const GH: u32 = 54;
/// modi di unione dello shift glitch, coi nomi della pagina
const UNIONI: [&str; 5] = ["lighter", "screen", "difference", "lighten", "source-over"];

/// chiave, minimo, massimo, valore iniziale: gli stessi di `S.comp` della pagina
pub const PAR: [(&str, f32, f32, f32); 17] = [
    ("con", 0.0, 1.0, 0.0), ("lim", 0.0, 1.0, 0.0), ("gli", 0.0, 1.0, 0.0), ("gmode", 0.0, 3.0, 3.0), ("gaud", 0.0, 3.0, 1.0),
    ("kal", 0.0, 1.0, 0.0), ("kseg", 2.0, 24.0, 6.0), ("krot", -0.3, 0.3, 0.03), ("kzoom", 0.5, 3.0, 1.0),
    ("wht", 0.0, 1.0, 0.7), ("gf", 0.0, 1.0, 0.77), ("gv", 0.0, 1.0, 1.0), ("gh", 0.0, 1.0, 0.07), ("gs", 0.0, 1.0, 0.36), ("gfall", 0.0, 1.0, 0.47),
    ("gbl", 0.0, 4.0, 0.0), ("gbk", 0.0, 1.0, 0.0),
];
const CON: usize = 0;
const LIM: usize = 1;
const GLI: usize = 2;
const GMODE: usize = 3;
const GAUD: usize = 4;
const KAL: usize = 5;
const KSEG: usize = 6;
const KROT: usize = 7;
const KZOOM: usize = 8;
const WHT: usize = 9;
const GF: usize = 10;
const GV: usize = 11;
const GH_: usize = 12;
const GS: usize = 13;
const GFALL: usize = 14;
const GBL: usize = 15;
const GBK: usize = 16;

#[derive(Clone, Copy)]
struct Striscia { p: f32, s: f32, q: f32, o: f32 }
#[derive(Clone, Copy)]
struct Blocco { x: f32, y: f32, w: f32, h: f32, sx: f32, sy: f32, z: f32 }
#[derive(Clone, Copy)]
struct Fine { col: bool, p: f32, s: f32, o: f32 }
/// riquadro dello shift glitch: fin dove arriva in basso, se si sposta, quanto in verticale e in orizzontale
#[derive(Clone, Copy)]
struct Riquadro { giu: f32, si: bool, v: f32, o: f32 }
/// colonna di riquadri: da dove a dove, quali
#[derive(Clone, Copy)]
struct Colonna { x: f32, w: f32, da: usize, n: usize }
const RIQUADRI: usize = 140;

pub struct Prog {
    pub v: [f32; PAR.len()],
    /// contrasto addolcito: anche un fader MIDI a scatti non fa gradini
    con: f32,
    giro: f32,
    seme: u32,
    // glitch
    t: f32,
    gm: f32,
    gg: f32,
    righe: Vec<Striscia>,
    colonne: Vec<Striscia>,
    blocchi: Vec<Blocco>,
    fini: Vec<Fine>,
    pesi: [f32; 2],
    fine_t: f32,
    kick: f32,
    /// secondi dall'ultimo suono sentito
    muto: f32,
    ear: [f32; 4],
    viva: bool,
    dt: f32,
    /// glitch automatico della griglia VJ: vale il piu' forte fra questo e il cursore
    pub auto: f32,
    /// la griglia VJ e' accesa
    pub vj: bool,
    // shift glitch: colonne, riquadri, livello che scende piano, tempo del taglio, sorte del taglio, battito finto
    col: Vec<Colonna>,
    riq: Vec<Riquadro>,
    sl: f32,
    sr: f32,
    st: f32,
    ora: f32,
}

impl Default for Prog {
    fn default() -> Self {
        Prog { v: PAR.map(|p| p.3), con: 0.0, giro: 0.0, seme: 0x9E37_79B9, t: 0.0, gm: -1.0, gg: 0.0, righe: vec![], colonne: vec![], blocchi: vec![], fini: vec![],
               pesi: [1.0; 2], fine_t: 0.0, kick: 0.0, muto: 9.0, ear: [0.0; 4], viva: false, dt: 0.0, auto: 0.0,
               vj: false, col: vec![], riq: vec![], sl: 0.0, sr: 1.0, st: 0.0, ora: 0.0 }
    }
}

/// quello che serve al compositore per un fotogramma
#[derive(Clone, Default)]
pub struct Quadro {
    pub con: f32,
    pub lim: f32,
    pub kal: f32,
    pub kseg: f32,
    pub giro: f32,
    pub kzoom: f32,
    /// LUT x 2 texel RGBA; vuota = niente glitch
    pub lut: Vec<[f32; 4]>,
    pub blocchi: usize,
    pub dt: f32,
    /// shift glitch: opacita' (0 = no), modo di unione, sfondo nero
    pub shift: [f32; 3],
    /// bianchi in colore, 0 = no
    pub wht: f32,
}

impl Quadro {
    pub fn acceso(&self) -> bool { self.con >= SOGLIA || self.lim > 0.0 || self.kal >= SOGLIA || !self.lut.is_empty() }
}

fn mix(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }

impl Prog {
    /// solo le chiavi che ci sono; "reset" = tutto ai valori iniziali
    pub fn apply(&mut self, x: &Value) {
        if x.as_str() == Some("reset") { self.v = PAR.map(|p| p.3); }
        for (k, p) in PAR.iter().enumerate() {
            let n = match &x[p.0] {
                Value::Bool(b) => Some(*b as u8 as f64),
                Value::String(s) if k == GBL => UNIONI.iter().position(|u| u == s).map(|i| i as f64),
                n => n.as_f64(),
            };
            if let Some(n) = n.filter(|n| n.is_finite()) {
                let n = (n as f32).clamp(p.1, p.2);
                self.v[k] = match k { GMODE | GBL | GBK => n.round(), KSEG => ((n / 2.0).round() * 2.0).max(2.0), _ => n };
            }
        }
    }

    /// `comp` di un set intero: quello che manca torna al valore iniziale. Un set di prima della v66 (senza `gf`)
    /// prende lo Shift Glitch come nella pagina
    pub fn da_set(&mut self, c: &Value) {
        self.apply(&json!("reset"));
        self.apply(c);
        if c["gf"].is_null() { self.v[GMODE] = PAR[GMODE].3; self.v[GAUD] = PAR[GAUD].3; }
    }

    /// come lo scrive la pagina: modo di unione col suo nome, sfondo nero vero/falso
    pub fn json(&self) -> Value {
        Value::Object(PAR.iter().zip(self.v).enumerate().map(|(k, (p, v))| (p.0.to_string(), match k {
            GBL => json!(UNIONI[v as usize]),
            GBK => json!(v > 0.5),
            _ => json!((v as f64 * 1000.0).round() / 1000.0),
        })).collect())
    }

    fn gli(&self) -> f32 { self.v[GLI].max(self.auto) }

    fn r(&mut self) -> f32 {
        self.seme ^= self.seme << 13;
        self.seme ^= self.seme >> 17;
        self.seme ^= self.seme << 5;
        (self.seme >> 8) as f32 / (1u32 << 24) as f32
    }

    /// quadro diviso in n strisce di misura diversa
    fn taglia(&mut self, gli: f32, lontano: f32) -> Vec<Striscia> {
        let n = (mix(26.0, 5.0, gli.powf(0.6)) * 2f32.powf(self.r() * 2.2 - 1.2)).round().max(2.0) as usize;
        let sk = self.r() * 3.2;
        let w: Vec<f32> = (0..n).map(|_| ((self.r() - 0.5) * sk * 2.0).exp()).collect();
        let t: f32 = w.iter().sum();
        let mut p = 0.0;
        w.iter().map(|x| {
            let s = x / t;
            let b = Striscia { p, s, q: self.r(), o: if self.r() < 0.5 { -1.0 } else { 1.0 } * lontano * mix(0.25, 1.0, self.r()) };
            p += s;
            b
        }).collect()
    }

    /// env: bassi, medi, alti, livello, colpo (audio_tick del motore); acceso = c'e' una sorgente audio
    pub fn tick(&mut self, dt: f32, env: &[f32; 5], acceso: bool) {
        self.dt = dt;
        self.con += (self.v[CON] - self.con) * (1.0 - (-dt / 0.09).exp());
        if self.v[CON] == 0.0 && self.con < SOGLIA { self.con = 0.0; }
        self.giro = (self.giro + dt * self.v[KROT] * TAU).rem_euclid(TAU);
        let gli = self.gli();
        if gli < SOGLIA { self.gm = -1.0; self.righe.clear(); self.colonne.clear(); self.blocchi.clear(); self.fini.clear(); self.col.clear(); self.riq.clear(); self.sl = 0.0; self.st = 0.0; return; }
        let shift = self.v[GMODE] == 3.0;

        // nello shift glitch "Segue l'audio" e' quanto conta la musica, l'orecchio resta a 1
        let g = if shift { 1.0 } else { self.v[GAUD] };
        self.muto = if env[..3].iter().any(|x| *x > 0.04) { 0.0 } else { self.muto + dt };
        self.viva = acceso && g > 0.0 && self.muto < 2.5;
        let colpo = env[4] >= 0.999 && self.kick < 0.9;
        self.kick = env[4];
        self.ear = if self.viva {
            let e = |x: f32| (x.powf(1.6) * g.min(2.0)).min(1.0);
            [e(env[0]), e(env[1]), e(env[2]), (env[4] * (0.6 + g * 0.4).min(1.5)).min(1.0)]
        } else { [0.0; 4] };

        if shift { self.gm = 3.0; self.shift(dt); return; }
        self.t -= dt;
        let m = self.v[GMODE];
        if (self.viva && colpo) || self.gm != m || (self.gg - gli).abs() > 0.08 || (self.t <= 0.0 && (!self.viva || self.ear[3] < 0.12)) {
            self.t = if self.viva { 1.6 } else { if gli > 0.6 { 0.2 } else { 0.4 } };
            self.gm = m;
            self.gg = gli;
            let lontano = mix(0.06, 0.5, gli.powf(1.2));
            // ogni colpo ha un carattere: a volte vincono le righe, a volte le colonne, a volte i blocchi
            let z = self.r();
            let (a, b, c) = (self.r(), self.r(), self.r());
            self.pesi = [if z < 0.3 { mix(0.15, 0.5, a) } else { 1.0 }, if z > 0.7 { mix(0.15, 0.5, b) } else { 1.0 }];
            self.righe = if m != 1.0 { self.taglia(gli, lontano) } else { vec![] };
            self.colonne = if m != 0.0 { self.taglia(gli, lontano) } else { vec![] };
            let nb = if gli > 0.35 { (((gli - 0.35) * 12.0 * mix(0.35, 1.5, c)).round().max(1.0) as usize).min(BLOCCHI) } else { 0 };
            self.blocchi = (0..nb).map(|_| {
                let mut lg = |a: f32, b: f32| a * (b / a).powf(self.r());
                let (w, h, z) = (lg(0.05, mix(0.4, 0.9, gli)), lg(0.05, mix(0.4, 0.9, gli)), lg(1.0, 1.0 + gli * 2.4));
                Blocco { x: self.r() * (1.0 - w), y: self.r() * (1.0 - h), w, h, sx: self.r() * (1.0 - w / z), sy: self.r() * (1.0 - h / z), z }
            }).collect();
        }
        // alti: strisce sottili che tremano
        self.fine_t -= dt;
        if self.viva && self.ear[2] > 0.12 && self.fine_t <= 0.0 {
            self.fine_t = 0.055;
            let n = 4 + (gli * 12.0).round() as usize;
            self.fini = (0..n).map(|_| Fine { col: m == 1.0 || (m == 2.0 && self.r() < 0.4), p: self.r(), s: 0.003 * (0.05f32 / 0.003).powf(self.r()), o: (self.r() - 0.5) * 2.0 }).collect();
        }
    }

    /// shift glitch: il livello segue la musica, i tagli cambiano da mezza a trenta volte al secondo
    fn shift(&mut self, dt: f32) {
        let [l, m, h, k] = self.ear;
        self.ora = (self.ora + dt * 2.0).fract();
        let liv = if self.viva { (0.42 * l + 0.3 * m + 0.22 * h + 0.35 * k).min(1.0) } else if self.vj { 0.75 * (-self.ora * 3.2).exp() } else { 0.4 };
        self.sl = (liv * self.v[GAUD]).max(self.sl * (-dt / mix(0.05, 1.1, self.v[GFALL].powf(1.6))).exp());
        let b = (self.sl * 2.4).min(1.0);
        let fr = mix(self.v[GF], 1.0, b);
        let u = mix(self.v[GS], 1.0, b * (0.35 + 0.65 * self.sr)).powf(1.7);
        self.st -= dt;
        if self.st > 0.0 { return; }
        self.st = (0.6 + 0.8 * self.r()) / (0.5 * 60f32.powf(fr));
        self.sr = self.r();
        self.col.clear();
        self.riq.clear();
        let mut x = 0.0;
        while x < 1.0 && self.riq.len() < RIQUADRI {
            let w = (mix(0.02, 0.62, u) * 2f32.powf(self.r() * 3.0 - 1.9)).max(0.012);
            let mut y = if self.r() < 0.45 { 0.0 } else { -self.r() * 0.3 };
            let da = self.riq.len();
            while y < 1.0 && self.riq.len() < RIQUADRI {
                y += (mix(0.05, 1.15, u) * 2f32.powf(self.r() * 3.0 - 1.6)).max(0.02);
                let r = Riquadro { giu: y, si: self.r() < 0.72, v: if self.r() < 0.5 { -1.0 } else { 1.0 } * (0.15 + 0.85 * self.r()), o: self.r() * 2.0 - 1.0 };
                self.riq.push(r);
            }
            self.col.push(Colonna { x, w, da, n: self.riq.len() - da });
            x += w;
        }
    }

    /// riga 0: per ogni colonna di pixel il primo riquadro e quanti sono; riga 1: i riquadri
    fn lut_shift(&self) -> Vec<[f32; 4]> {
        let mut t = vec![[0f32; 4]; LUT * 2];
        for c in &self.col {
            let a = ((c.x * LUT as f32).round() as usize).min(LUT);
            let b = (((c.x + c.w) * LUT as f32).round() as usize).min(LUT);
            for x in t[a..b].iter_mut() { *x = [c.da as f32, c.n as f32, 0.0, 0.0]; }
        }
        let v = self.sl.min(1.0) * self.v[GV] * 0.5;
        for (i, r) in self.riq.iter().enumerate() { t[LUT + i] = [r.giu, r.si as u8 as f32, r.o * self.v[GH_], r.v * v]; }
        t
    }

    pub fn quadro(&self) -> Quadro {
        let gli = self.gli();
        let shift = if gli >= SOGLIA && self.v[GMODE] == 3.0 { [gli.min(1.0), self.v[GBL], self.v[GBK]] } else { [0.0; 3] };
        let (lut, blocchi) = if shift[0] > 0.0 { (self.lut_shift(), 0) } else { self.lut() };
        let wht = if self.vj && self.v[WHT] > SOGLIA { self.v[WHT] } else { 0.0 };
        Quadro { con: self.con, lim: self.v[LIM], kal: self.v[KAL], kseg: self.v[KSEG], giro: self.giro, kzoom: self.v[KZOOM], lut, blocchi, dt: self.dt, shift, wht }
    }

    fn lut(&self) -> (Vec<[f32; 4]>, usize) {
        let gli = self.gli();
        if gli < SOGLIA { return (vec![], 0); }
        let [l, m, h, k] = self.ear;
        // tra un colpo e l'altro l'immagine si ricompone
        let fl = if self.viva { mix(0.0, 0.05, gli) } else { 1.0 };
        let forte = (0.2 + gli * 1.1).min(1.0);
        let (ra, ca) = (mix(fl, 1.0, k.max(l * 0.6)), mix(fl, 1.0, (m * 0.85).max(k * 0.8)));
        let passa = |x: f32| forte * (x * 1.7).min(1.0);
        let due = self.v[GMODE] == 2.0;
        let mut t = vec![[0f32; 4]; LUT * 2];
        let mut stendi = |c: usize, p: f32, s: f32, o: f32| {
            let a = (p * LUT as f32).round() as usize;
            let b = (((p + s) * LUT as f32).round() as usize).max(a + 1).min(LUT);
            for x in t[a.min(LUT - 1)..b].iter_mut() { x[c] = o; }
        };
        for b in &self.righe { if b.q <= passa(ra) * if due { self.pesi[0] } else { 1.0 } { stendi(0, b.p, b.s, b.o * ra); } }
        for b in &self.colonne { if b.q <= passa(ca) * if due { self.pesi[1] } else { 1.0 } { stendi(1, b.p, b.s, b.o * ca); } }
        if self.viva && h > 0.12 {
            let e = h * mix(0.05, 0.22, gli);
            for f in &self.fini { stendi(if f.col { 3 } else { 2 }, f.p, f.s.min(1.0 - f.p), f.o * e); }
        }
        let nb = if self.viva { (self.blocchi.len() as f32 * k.max(l * 0.4)).round() as usize } else { self.blocchi.len() };
        for (i, b) in self.blocchi.iter().take(nb).enumerate() {
            t[LUT + i * 2] = [b.x, b.y, b.w, b.h];
            t[LUT + i * 2 + 1] = [b.sx, b.sy, b.z, 0.0];
        }
        (t, nb)
    }
}

/// le funzioni comuni (vs_full, t0, t1, smp, lum) stanno in COMMON di comp.rs
pub const WGSL: &str = r#"
// a: contrasto, caleidoscopio, aspetto, guadagno del limite | b: angolo di uno spicchio, giro, zoom, glitch acceso
// c: numero di blocchi, opacita' dello shift glitch, modo di unione, sfondo nero
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
fn img(p: vec2<f32>) -> vec3<f32> { return textureSampleLevel(t0, smp, p, 0.0).rgb; }
fn dentro(p: vec2<f32>) -> bool { return all(p >= vec2<f32>(0.0)) && all(p <= vec2<f32>(1.0)); }
fn kaleido(p: vec2<f32>) -> vec3<f32> {
    let ao = u.a.z;
    let d = (p - 0.5) * vec2<f32>(ao, 1.0);
    let r = length(d);
    let g = atan2(d.y, d.x);
    let i = round(g / u.b.x);
    var l = g - i * u.b.x;
    if ((i32(abs(i)) & 1) == 1) { l = -l; }
    l -= u.b.y;
    let q = vec2<f32>(cos(l), sin(l)) * r / u.b.z / vec2<f32>(ao, 1.0) + 0.5;
    if (!dentro(q)) { return vec3<f32>(0.0); }
    return img(q);
}
fn tab(x: f32, y: i32) -> vec4<f32> { return textureLoad(t1, vec2<i32>(clamp(i32(x * 2048.0), 0, 2047), y), 0); }
fn strappi(o: vec2<f32>) -> vec2<f32> {
    var p = o;
    // strisce sottili: senza giro, dove manca l'immagine resta quella di sotto
    let fr = tab(p.y, 0).z;
    let fc = tab(p.x, 0).w;
    if (fc != 0.0 && p.y - fc >= 0.0 && p.y - fc <= 1.0) { p.y -= fc; }
    else if (fr != 0.0 && p.x - fr >= 0.0 && p.x - fr <= 1.0) { p.x -= fr; }
    for (var k = i32(u.c.x) - 1; k >= 0; k--) {
        let b = textureLoad(t1, vec2<i32>(k * 2, 1), 0);
        let s = textureLoad(t1, vec2<i32>(k * 2 + 1, 1), 0);
        let q = p - b.xy;
        if (all(q >= vec2<f32>(0.0)) && all(q < b.zw)) { p = s.xy + q / s.z; break; }
    }
    p.y = fract(p.y - tab(p.x, 0).y);
    p.x = fract(p.x - tab(p.y, 0).x);
    return p;
}
fn colore(p: vec2<f32>) -> vec3<f32> {
    if (u.a.y <= 0.0) { return img(p); }
    let k = min(1.0, u.a.y * 1.25);
    let c = kaleido(p);
    if (k < 1.0) { return mix(img(p), c, k); }
    return c;
}
// una copia tagliata in riquadri spostati, unita all'originale; ai bordi l'immagine si ripete
fn shift(p: vec2<f32>, b: vec3<f32>) -> vec3<f32> {
    var s = b * (1.0 - u.c.w);
    let q = tab(p.x, 0);
    let da = i32(q.x + 0.5);
    let n = i32(q.y + 0.5);
    for (var k = 0; k < n; k++) {
        let r = textureLoad(t1, vec2<i32>(da + k, 1), 0);
        if (p.y < r.x) {
            if (r.y > 0.5) { s = colore(fract(p - r.zw)); }
            break;
        }
    }
    let m = i32(u.c.z + 0.5);
    if (m == 0) { return min(b + s * u.c.y, vec3<f32>(1.0)); }
    var o = s;
    if (m == 1) { o = b + s - b * s; }
    else if (m == 2) { o = abs(b - s); }
    else if (m == 3) { o = max(b, s); }
    return mix(b, o, u.c.y);
}
@fragment fn fs_prog(i: VOut) -> @location(0) vec4<f32> {
    var p = i.uv;
    if (u.b.w > 0.5 && u.c.y <= 0.0) { p = strappi(p); }
    var c = colore(p);
    if (u.c.y > 0.0) { c = shift(p, c); }
    let con = u.a.x;
    if (con > 0.0) {
        // il punto di nero sale, poi l'immagine per se' stessa incurva i mezzi toni: i bianchi restano fermi
        c = clamp((c - 0.14 * con) / (1.0 - 0.21 * con), vec3<f32>(0.0), vec3<f32>(1.0));
        c = c * mix(vec3<f32>(1.0), c, 0.7 * con);
    }
    return vec4<f32>(c * u.a.w, 1.0);
}
// luminosita' media (r) e parte molto chiara (g) di un pezzo del quadro, prima del limite; a.x: guadagno
@fragment fn fs_misura(i: VOut) -> @location(0) vec4<f32> {
    var m = 0.0;
    var f = 0.0;
    for (var k = 0; k < 36; k++) {
        let o = (vec2<f32>(f32(k % 6), f32(k / 6)) - 2.5) / 6.0 / vec2<f32>(32.0, 18.0);
        let y = lum(img(i.uv + o)) / u.a.x;
        m += y;
        f += select(0.0, 1.0, y > 0.82);
    }
    return vec4<f32>(m / 36.0, f / 36.0, 0.0, 1.0);
}
// il quadro ridotto a 96x54, media di ogni pezzo
@fragment fn fs_grosso(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    for (var k = 0; k < 36; k++) { c += img(i.uv + (vec2<f32>(f32(k % 6), f32(k / 6)) - 2.5) / 6.0 / vec2<f32>(96.0, 54.0)); }
    return vec4<f32>(c / 36.0, 1.0);
}
fn mn(c: vec3<f32>) -> f32 { return min(c.r, min(c.g, c.b)); }
fn mx(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)); }
// bianchi in colore. a: tinta che domina il quadro, quantita' | b: dissolvenza, guadagno del limite, aspetto; t1 = quadro ridotto
@fragment fn fs_bianchi(i: VOut) -> @location(0) vec4<f32> {
    let c = img(i.uv);
    let a = mn(c);
    let lim = mix(0.75, 0.16, u.a.w);
    if (a <= lim) { return vec4<f32>(c * u.b.y, 1.0); }
    var m = vec3<f32>(0.0);
    let px = vec2<f32>(1.0, u.b.z) * 22.0 / 1920.0;
    for (var k = 0; k < 9; k++) { m += textureSampleLevel(t1, smp, i.uv + (vec2<f32>(f32(k % 3), f32(k / 3)) - 1.0) * px, 0.0).rgb; }
    m /= 9.0;
    let r = mx(m) - mn(m);
    let b = mx(c);
    let e = (a - lim) * smoothstep(0.34, 0.6, mn(m));
    let dl = (m - mn(m)) / max(r, 0.001);
    var d = mix(u.a.xyz, dl, smoothstep(0.06, 0.2, r));
    d = mix(d, (c - a) / max(b - a, 0.001), smoothstep(0.1, 0.3, b - a));
    return vec4<f32>(mix(c, min(c - e + e * 0.7 * d, vec3<f32>(1.0)), u.b.x) * u.b.y, 1.0);
}
"#;

/// limite del bianco: quanto si vuole abbassare, dalla media m e dalla parte molto chiara b
pub fn bersaglio(lim: f32, m: f32, b: f32) -> f32 {
    let (t, f) = (0.6 - 0.42 * lim, 0.34 - 0.3 * lim);
    (t / m.max(1e-3)).min((f / b.max(1e-3)).sqrt()).clamp(0.45, 1.0)
}

/// quanto bianco c'e' nel quadro ridotto (rgba) e la tinta che lo domina; senza colori niente tinte inventate
fn bianco(px: &[[u8; 4]]) -> (f32, [f32; 3]) {
    let (mut n, mut h) = (0u32, [0f32; 3]);
    for d in px {
        let (a, b) = (d[0].min(d[1]).min(d[2]) as f32, d[0].max(d[1]).max(d[2]) as f32);
        if a > 75.0 { n += 1; }
        for j in 0..3 { h[j] += (d[j] as f32 - a) * (b - a) / 255.0; }
    }
    let t = px.len().max(1) as f32;
    let (mi, ma) = (h[0].min(h[1]).min(h[2]), h[0].max(h[1]).max(h[2]));
    (n as f32 / t, if ma / t > 400.0 / 1296.0 { h.map(|x| (x - mi) / (ma - mi).max(1e-6)) } else { GRIGIO })
}
const GRIGIO: [f32; 3] = [0.45, 0.46, 0.5];

/// immagine piccola che torna al processore senza aspettare
struct Lettura { tex: wgpu::Texture, buf: wgpu::Buffer, st: Arc<AtomicU8>, copiato: bool, w: u32, h: u32, riga: u32 }

impl Lettura {
    fn new(device: &wgpu::Device, w: u32, h: u32) -> Self {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("programma"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        });
        let riga = (w * 4).div_ceil(256) * 256;
        let buf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (riga * h) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Lettura { tex, buf, st: Arc::new(AtomicU8::new(0)), copiato: false, w, h, riga }
    }
    fn libera(&self) -> bool { self.st.load(Ordering::Acquire) == 0 }
    fn leggi(&self) -> Option<Vec<[u8; 4]>> {
        if self.st.load(Ordering::Acquire) != 2 { return None; }
        let r = self.buf.get_mapped_range(..).ok().map(|d| (0..self.h * self.w).map(|i| {
            let o = (i / self.w * self.riga + i % self.w * 4) as usize;
            [d[o], d[o + 1], d[o + 2], d[o + 3]]
        }).collect());
        self.buf.unmap();
        self.st.store(0, Ordering::Release);
        r
    }
    fn copia(&mut self, enc: &mut wgpu::CommandEncoder) {
        enc.copy_texture_to_buffer(self.tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &self.buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.riga), rows_per_image: Some(self.h) } },
            wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 });
        self.copiato = true;
    }
    fn inviato(&mut self) {
        if !std::mem::take(&mut self.copiato) { return; }
        self.st.store(1, Ordering::Release);
        let st = self.st.clone();
        self.buf.map_async(wgpu::MapMode::Read, .., move |r| st.store(if r.is_ok() { 2 } else { 0 }, Ordering::Release));
    }
}

/// texture del glitch e lettura della luminosita'
pub struct Gpu {
    pub p_prog: wgpu::RenderPipeline,
    pub p_mis: wgpu::RenderPipeline,
    pub p_grosso: wgpu::RenderPipeline,
    pub p_bianchi: wgpu::RenderPipeline,
    lut: wgpu::Texture,
    pub lut_v: wgpu::TextureView,
    mis: Lettura,
    pub mis_v: wgpu::TextureView,
    grosso: Lettura,
    pub grosso_v: wgpu::TextureView,
    /// bianchi in colore: quanto bianco c'e', dissolvenza del passaggio, tinta che domina, tempo dall'ultima misura
    sh: f32,
    bk: f32,
    tinta: [f32; 3],
    da: f32,
    /// guadagno adesso e dove sta andando
    pub guad: f32,
    dove: f32,
}

impl Gpu {
    pub fn new(device: &wgpu::Device, p_prog: wgpu::RenderPipeline, p_mis: wgpu::RenderPipeline, p_grosso: wgpu::RenderPipeline, p_bianchi: wgpu::RenderPipeline) -> Self {
        let tex = |w: u32, h: u32, format, usage| device.create_texture(&wgpu::TextureDescriptor {
            label: Some("programma"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[],
        });
        let lut = tex(LUT as u32, 2, wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let (mis, grosso) = (Lettura::new(device, MW, MH), Lettura::new(device, GW, GH));
        Gpu { p_prog, p_mis, p_grosso, p_bianchi, lut_v: lut.create_view(&Default::default()), lut, mis_v: mis.tex.create_view(&Default::default()), mis,
              grosso_v: grosso.tex.create_view(&Default::default()), grosso, sh: 0.0, bk: 0.0, tinta: GRIGIO, da: 0.0, guad: 1.0, dove: 1.0 }
    }

    /// legge la misura arrivata, muove il guadagno e prepara la tabella del glitch
    pub fn prepara(&mut self, queue: &wgpu::Queue, q: &Quadro) {
        self.da += q.dt;
        if let Some(px) = self.grosso.leggi() {
            let (sh, h) = bianco(&px);
            self.sh = sh;
            let k = 1.0 - (-self.da / 0.45).exp();
            self.da = 0.0;
            for j in 0..3 { self.tinta[j] = mix(self.tinta[j], h[j], k); }
        }
        if q.wht <= 0.0 { self.bk = 0.0; self.sh = 0.0; }
        let t = ((self.sh - 0.004) / 0.025).clamp(0.0, 1.0);
        self.bk += (t - self.bk) * (1.0 - (-q.dt / if t > self.bk { 0.08 } else { 0.5 }).exp());
        if let Some(px) = self.mis.leggi() {
            let (m, b) = px.iter().fold((0.0, 0.0), |s, d| (s.0 + d[0] as f32, s.1 + d[1] as f32));
            let n = (MW * MH) as f32 * 255.0;
            self.dove = bersaglio(q.lim, m / n, b / n);
        }
        if q.lim <= 0.0 { self.dove = 1.0; self.guad = 1.0; }
        // giu' in circa mezzo secondo, su in due (la pagina: 0,08 e 0,025 ogni tre fotogrammi)
        let tau = if self.dove < self.guad { 0.6 } else { 2.0 };
        self.guad += (self.dove - self.guad) * (1.0 - (-q.dt / tau).exp());
        if !q.lut.is_empty() {
            let h: Vec<[u16; 4]> = q.lut.iter().map(|x| x.map(crate::creste::h16)).collect();
            queue.write_texture(self.lut.as_image_copy(), bytemuck::cast_slice(&h), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(LUT as u32 * 8), rows_per_image: Some(2) },
                wgpu::Extent3d { width: LUT as u32, height: 2, depth_or_array_layers: 1 });
        }
    }

    pub fn uniform(&self, q: &Quadro, ao: f32) -> [f32; 12] {
        let raggio = 0.56 * (ao * ao + 1.0).sqrt();
        [q.con, if q.kal >= SOGLIA { q.kal } else { 0.0 }, ao, if self.bianchi(q) { 1.0 } else { self.guad },
         TAU / q.kseg.max(2.0), q.giro, q.kzoom.max(0.2) * raggio / (ao / 2.0), if q.lut.is_empty() { 0.0 } else { 1.0 },
         q.blocchi as f32, q.shift[0], q.shift[1], q.shift[2]]
    }

    /// il passaggio dei bianchi in colore serve: di bianco ce n'e'. Il guadagno del limite allora lo da' lui, che viene dopo
    pub fn bianchi(&self, q: &Quadro) -> bool { q.wht > 0.0 && self.bk >= 0.01 }
    pub fn uniform_bianchi(&self, q: &Quadro, ao: f32) -> [f32; 12] {
        let [r, g, b] = self.tinta;
        [r, g, b, q.wht, self.bk.min(1.0), self.guad, ao, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
    /// il quadro ridotto serve, per la misura o per il passaggio; la misura parte se la lettura di prima e' finita
    pub fn riduci(&self, q: &Quadro) -> bool { q.wht > 0.0 && (self.bk >= 0.01 || (self.grosso.libera() && self.da >= 0.09)) }
    pub fn copia_grosso(&mut self, enc: &mut wgpu::CommandEncoder) { if self.grosso.libera() && self.da >= 0.09 { self.grosso.copia(enc); } }

    /// la misura serve e la lettura di prima e' finita
    pub fn misura(&self, q: &Quadro) -> bool { q.lim > 0.0 && self.mis.libera() }

    pub fn copia(&mut self, enc: &mut wgpu::CommandEncoder) { self.mis.copia(enc); }

    /// dopo queue.submit
    pub fn inviato(&mut self) { self.mis.inviato(); self.grosso.inviato(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valori_e_limiti() {
        let mut p = Prog::default();
        assert!(!p.quadro().acceso());
        p.apply(&json!({ "con": 3, "kseg": 7, "gmode": 1.4, "krot": -9, "boh": 1, "kal": "x" }));
        assert_eq!((p.v[CON], p.v[KSEG], p.v[GMODE], p.v[KROT], p.v[KAL]), (1.0, 8.0, 1.0, -0.3, 0.0));
        assert_eq!((p.json()["krot"].as_f64(), p.json()["gaud"].as_f64()), (Some(-0.3), Some(1.0)));
        p.apply(&json!("reset"));
        assert_eq!(p.v, PAR.map(|x| x.3));
    }

    #[test]
    fn contrasto_morbido() {
        let mut p = Prog::default();
        p.apply(&json!({ "con": 1 }));
        p.tick(1.0 / 60.0, &[0.0; 5], false);
        assert!(p.con > 0.1 && p.con < 0.3, "{}", p.con);
        for _ in 0..60 { p.tick(1.0 / 60.0, &[0.0; 5], false); }
        assert!(p.con > 0.99);
        p.apply(&json!({ "con": 0 }));
        for _ in 0..60 { p.tick(1.0 / 60.0, &[0.0; 5], false); }
        assert!(!p.quadro().acceso(), "si spegne del tutto");
    }

    #[test]
    fn glitch() {
        let mosse = |q: &Quadro, c: usize| q.lut[..LUT].iter().filter(|x| x[c].abs() > 0.01).count();
        // senza audio: sempre alla portata del fader
        let mut p = Prog::default();
        p.apply(&json!({ "gli": 1, "gmode": 0 }));
        p.tick(0.016, &[0.0; 5], false);
        let q = p.quadro();
        assert_eq!(q.lut.len(), LUT * 2);
        assert!(mosse(&q, 0) > LUT / 2 && mosse(&q, 1) == 0 && q.blocchi > 0);
        assert!(q.lut[..LUT].iter().all(|x| x[0].abs() <= 0.5));
        // solo colonne
        p.apply(&json!({ "gmode": 1 }));
        p.tick(0.016, &[0.0; 5], false);
        assert!(mosse(&p.quadro(), 0) == 0 && mosse(&p.quadro(), 1) > 0);
        // con la musica: sul colpo si rompe, poi si ricompone
        let mut p = Prog::default();
        p.apply(&json!({ "gli": 0.8, "gmode": 2 }));
        p.tick(0.016, &[1.0, 0.5, 0.0, 0.5, 1.0], true);
        let su = mosse(&p.quadro(), 0) + mosse(&p.quadro(), 1);
        p.tick(0.016, &[0.05, 0.0, 0.0, 0.0, 0.05], true);
        let giu = mosse(&p.quadro(), 0) + mosse(&p.quadro(), 1);
        assert!(su > LUT / 3 && giu < su / 4, "{su} {giu}");
        // a zero non resta niente
        p.apply(&json!({ "gli": 0 }));
        p.tick(0.016, &[1.0; 5], true);
        assert!(!p.quadro().acceso());
    }

    #[test]
    fn shift_glitch() {
        let mut p = Prog::default();
        p.apply(&json!({ "gli": 0.6, "gbl": "difference", "gbk": true }));
        p.tick(0.016, &[0.0; 5], false);
        let q = p.quadro();
        assert_eq!((q.shift, q.blocchi, q.lut.len()), ([0.6, 2.0, 1.0], 0, LUT * 2));
        // ogni punto trova il suo riquadro: colonne piene, riquadri in ordine fino in fondo
        for x in &q.lut[..LUT] {
            let r = &q.lut[LUT + x[0] as usize..][..x[1] as usize];
            assert!(!r.is_empty() && r.windows(2).all(|w| w[0][0] < w[1][0]));
            assert!(p.riq.len() == RIQUADRI || r.last().unwrap()[0] >= 1.0);
            assert!(r.iter().all(|r| r[2].abs() <= 0.071 && r[3].abs() <= 0.5));
        }
        // la musica sposta di piu', poi il livello scende piano
        let forte = |p: &Prog| p.sl;
        p.tick(0.016, &[1.0, 0.8, 0.5, 0.8, 1.0], true);
        let su = forte(&p);
        p.tick(0.016, &[0.05, 0.0, 0.0, 0.0, 0.0], true);
        assert!(su > 0.8 && forte(&p) < su && forte(&p) > su * 0.9, "{su} {}", forte(&p));
        // il set scrive i nomi della pagina; uno di prima della v66 prende lo shift glitch
        assert_eq!((&p.json()["gbl"], &p.json()["gbk"]), (&json!("difference"), &json!(true)));
        p.da_set(&json!({ "gli": 0.5, "gmode": 1, "gaud": 2 }));
        assert_eq!((p.v[GLI], p.v[GMODE], p.v[GAUD], p.v[WHT]), (0.5, 3.0, 1.0, 0.7));
        p.da_set(&json!({ "gmode": 1, "gf": 0.5 }));
        assert_eq!(p.v[GMODE], 1.0);
    }

    #[test]
    fn bianchi_in_colore() {
        let mut p = Prog::default();
        assert!(p.quadro().wht == 0.0, "solo con la griglia VJ");
        p.vj = true;
        assert!((p.quadro().wht - 0.7).abs() < 1e-6 && !p.quadro().acceso());
        let (sh, h) = bianco(&[[255, 255, 255, 255], [200, 0, 0, 255], [0, 0, 0, 255], [0, 0, 0, 255]]);
        assert!((sh - 0.25).abs() < 1e-6 && h == [1.0, 0.0, 0.0], "{sh} {h:?}");
        assert_eq!(bianco(&[[90, 90, 90, 255]]), (1.0, GRIGIO));
    }

    #[test]
    fn limite_del_bianco() {
        assert_eq!(bersaglio(0.5, 0.2, 0.0), 1.0);
        // l'immagine corretta arriva alla soglia, non sempre al minimo
        let g = bersaglio(0.5, 0.6, 0.0);
        assert!((g * 0.6 - (0.6 - 0.21)).abs() < 1e-5, "{g}");
        assert_eq!(bersaglio(1.0, 1.0, 1.0), 0.45);
    }
}
