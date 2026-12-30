//! Lava (23/12/2026): "Tessuto Lava v2" (pagina WebGL2 dell'utente; la v3 disegna uguale) portata nel motore come
//! generatore "lava". La materia e' un'altezza che scorre: sfocature a tre scale (bande, bolle,
//! fondo), una velocita' dai gradienti piu' una turbolenza, l'aggiornamento con grinze, gonfiore,
//! grana e focolai; poi la luce a cinque colori (piano, alto, basso, destra, sinistra) con pieghe,
//! fibra della pelle, solchi, lucido, inversione e tinta; sopra le particelle trascinate.
//!
//! I parametri hanno i nomi e i limiti della pagina (oggetto "lava" in ch.set). Le palette A e B
//! ("col", "colB": cinque colori ciascuna) si incrociano con "mix", i cambi si dissolvono in "dis"
//! secondi. L'audio viene dalle bande del motore (bassi, medi, alti, kick: lo snare il motore non
//! lo ha); le quantita' partono a zero come per il Tessuto, i bersagli sono quelli della pagina.
//! Le coordinate della simulazione sono quelle della pagina (y in su): solo il disegno finale le
//! capovolge, cosi' l'immagine e' la stessa.

use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// parametro: chiave, valore iniziale, minimo, massimo
pub const PARAMS: [(&str, f32, f32, f32); 45] = [
    // Movimento
    ("vel", 1.0, 0.0, 3.0),
    ("spinta", 3.6, 0.0, 8.0),
    ("deriva", 0.5, -3.0, 3.0),
    ("derivax", 0.0, -3.0, 3.0),
    ("turb", 0.6, 0.0, 3.0),
    ("respiro", 0.5, 0.0, 1.0),
    // Materia
    ("rilievo", 2.3, 0.1, 5.0),
    ("scala", 1.2, 0.4, 3.0),
    ("allunga", 1.7, 0.5, 2.5),
    ("gonfia", 1.0, 0.0, 3.0),
    ("pieghe", 0.8, 0.0, 2.0),
    ("focolai", 0.9, 0.0, 1.0),
    ("grinze", 1.0, 0.0, 2.0),
    ("passo", 0.75, 0.5, 3.0),
    ("morbido", 0.25, 0.0, 1.0),
    // Texture
    ("grana", 0.6, 0.0, 2.0),
    ("granadim", 1.6, 0.5, 6.0),
    ("fibra", 0.2, -1.0, 1.0),
    ("pelle", 0.8, 0.0, 2.0),
    // Colore. inv: 0 nessuna, 1 negativo, 2 tinta complementare, 3 solo luce
    ("inv", 0.0, 0.0, 3.0),
    ("invq", 1.0, 0.0, 1.0),
    ("sat", 1.1, 0.0, 2.0),
    ("contr", 1.05, 0.5, 2.0),
    ("lum", 1.0, 0.2, 1.5),
    ("lim", 0.22, 0.0, 1.0),
    ("tinta", 0.0, 0.0, 360.0),
    ("giro", 0.0, 0.0, 60.0),
    ("luce", 0.0, 0.0, 360.0),
    ("solchi", 0.35, 0.0, 2.0),
    ("lucido", 0.0, 0.0, 1.0),
    // Particelle
    ("pquant", 0.0, 0.0, 1.0),
    ("pdim", 2.5, 0.5, 12.0),
    ("pvel", 1.4, 0.0, 4.0),
    ("pint", 0.8, 0.0, 1.0),
    // Palette
    ("mix", 0.0, 0.0, 1.0),
    ("dis", 0.6, 0.0, 10.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    ("dbass", 1.0, 0.0, 14.0),
    ("abass", 0.0, 0.0, 1.0),
    ("dmid", 4.0, 0.0, 14.0),
    ("amid", 0.0, 0.0, 1.0),
    ("dhigh", 6.0, 0.0, 14.0),
    ("ahigh", 0.0, 0.0, 1.0),
    ("dkick", 2.0, 0.0, 14.0),
    ("akick", 0.0, 0.0, 1.0),
    // simulazione: 0 = 540 righe (leggera), 1 = 720, 2 = 1080 (dettaglio)
    ("res", 1.0, 0.0, 2.0),
];
pub const NP: usize = PARAMS.len();
/// bersagli dell'audio, nell'ordine della pagina
#[allow(dead_code)]
pub const TARGETS: [&str; 15] = ["Nessuno", "Spinta", "Altezza rilievo", "Gonfiore", "Pieghe a strati", "Grinze", "Grana e pelle", "Bolla nuova", "Particelle", "Luminosita'", "Rotazione tinta", "Rotazione luce", "Inversione colore", "Mix palette A / B", "Velocita'"];
pub const INTS: [&str; 6] = ["inv", "dbass", "dmid", "dhigh", "dkick", "res"];
pub const COL_A: [&str; 5] = ["#7078ee", "#52ff78", "#a80078", "#ff5c78", "#00749c"];
pub const COL_B: [&str; 5] = ["#1400a0", "#c8ff00", "#ff00a0", "#ff5a00", "#00c8b4"];

fn ix(k: &str) -> usize { PARAMS.iter().position(|p| p.0 == k).unwrap() }

fn hex(s: &str) -> Option<[f32; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 || !s.is_ascii() { return None; }
    let c = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok().map(|x| x as f32 / 255.0);
    Some([c(0)?, c(2)?, c(4)?])
}
fn hex_of(c: [f32; 3]) -> String {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}
fn pal(h: &[&str; 5]) -> [[f32; 3]; 5] { h.map(|x| hex(x).unwrap()) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lava {
    pub v: [f32; NP],
    pub col: [[f32; 3]; 5],
    pub colb: [[f32; 3]; 5],
    /// cresce a ogni "restart": il canale risemina la materia
    pub seq: u32,
    /// ultima inversione accesa (per "invert" e per l'inversione dall'audio)
    pub last_inv: f32,
}

impl Default for Lava {
    fn default() -> Self { Self { v: PARAMS.map(|p| p.1), col: pal(&COL_A), colb: pal(&COL_B), seq: 0, last_inv: 1.0 } }
}

impl Lava {
    /// solo le chiavi date, nei limiti; "reset" = tutti ai valori iniziali.
    /// Comandi: restart (risemina), swap (scambia A e B), invert (accende/spegne l'inversione)
    pub fn apply(&mut self, v: &Value) {
        if v.as_str() == Some("reset") { *self = Self { seq: self.seq, ..Self::default() }; return; }
        let Some(o) = v.as_object() else { return };
        for (k, x) in o {
            let (Some(i), Some(x)) = (PARAMS.iter().position(|p| p.0 == k), x.as_f64()) else { continue };
            let p = PARAMS[i];
            let x = (x as f32).clamp(p.2, p.3);
            self.v[i] = if INTS.contains(&p.0) { x.round() } else { x };
        }
        if self.g("inv") > 0.0 { self.last_inv = self.g("inv"); }
        for (k, dst) in [("col", &mut self.col), ("colB", &mut self.colb)] {
            let Some(a) = o.get(k).and_then(|a| a.as_array()) else { continue };
            for (i, c) in a.iter().take(5).enumerate() {
                if let Some(c) = c.as_str().and_then(hex) { dst[i] = c; }
            }
        }
        if o.get("swap").and_then(|x| x.as_bool()) == Some(true) { std::mem::swap(&mut self.col, &mut self.colb); }
        if o.get("invert").and_then(|x| x.as_bool()) == Some(true) {
            let i = ix("inv");
            self.v[i] = if self.v[i] > 0.0 { 0.0 } else { self.last_inv };
        }
        if o.get("restart").and_then(|x| x.as_bool()) == Some(true) { self.seq = self.seq.wrapping_add(1); }
    }
    pub fn json(&self) -> Value {
        let mut m = Map::new();
        for (i, p) in PARAMS.iter().enumerate() { m.insert(p.0.into(), json!((self.v[i] * 1000.0).round() / 1000.0)); }
        m.insert("col".into(), json!(self.col.map(hex_of)));
        m.insert("colB".into(), json!(self.colb.map(hex_of)));
        Value::Object(m)
    }
    pub fn g(&self, k: &str) -> f32 { self.v[ix(k)] }

    /// spinte dell'audio sui bersagli (la M della pagina), 0..2
    fn mods(&self, ear: &Ear) -> [f32; 15] {
        let mut m = [0f32; 15];
        for (d, a, e) in [("dbass", "abass", ear[0]), ("dmid", "amid", ear[1]), ("dhigh", "ahigh", ear[2]), ("dkick", "akick", ear[3])] {
            let (d, a) = (self.g(d) as usize, self.g(a));
            if d > 0 && d < m.len() { m[d] += e * a * if a > 0.5 { 1.0 + (a - 0.5) } else { 1.0 }; }
        }
        m.map(|x| x.min(2.0))
    }
}

/// audio di adesso: bassi, medi, alti, kick (0..1, con l'inviluppo del motore)
pub type Ear = crate::tessuto::Ear;

const COMMON: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
fn h1(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h1(i), h1(i + vec2<f32>(1.0, 0.0)), f.x), mix(h1(i + vec2<f32>(0.0, 1.0)), h1(i + vec2<f32>(1.0, 1.0)), f.x), f.y);
}
fn tx(t: texture_2d<f32>, s: sampler, p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(t, s, p, 0.0); }
// bicubica con 9 campioni bilineari (la "cub" della pagina)
fn cub(t: texture_2d<f32>, s: sampler, uu: vec2<f32>) -> vec4<f32> {
    let sz = vec2<f32>(textureDimensions(t));
    let p = uu * sz - 0.5;
    let i = floor(p);
    let f = p - i;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w = w1 + w2;
    let a = (i - 0.5) / sz;
    let b = (i + 0.5 + w2 / w) / sz;
    let c = (i + 2.5) / sz;
    return tx(t, s, vec2<f32>(b.x, a.y)) * w.x * w0.y + tx(t, s, vec2<f32>(a.x, b.y)) * w0.x * w.y + tx(t, s, b) * w.x * w.y
         + tx(t, s, vec2<f32>(c.x, b.y)) * w3.x * w.y + tx(t, s, vec2<f32>(b.x, c.y)) * w.x * w3.y
         + tx(t, s, a) * w0.x * w0.y + tx(t, s, vec2<f32>(c.x, a.y)) * w3.x * w0.y + tx(t, s, vec2<f32>(a.x, c.y)) * w0.x * w3.y + tx(t, s, c) * w3.x * w3.y;
}
fn hue(c: vec3<f32>, a: f32) -> vec3<f32> {
    let k = vec3<f32>(0.57735);
    return c * cos(a) + cross(k, c) * sin(a) + k * dot(k, c) * (1.0 - cos(a));
}
// im: 1 negativo, 2 tinta complementare, 3 solo luce; iq: quantita'
fn inverti(c0: vec3<f32>, im: f32, iq: f32) -> vec3<f32> {
    if (iq <= 0.0) { return c0; }
    let c = clamp(c0, vec3<f32>(0.0), vec3<f32>(1.0));
    let a = max(c.r, max(c.g, c.b));
    let b = min(c.r, min(c.g, c.b));
    var n: vec3<f32>;
    if (im < 1.5) { n = 1.0 - c; } else if (im < 2.5) { n = a + b - c; } else { n = 1.0 - a - b + c; }
    let w = min(n.r, min(n.g, n.b));
    if (im < 1.5 || im > 2.5) { n -= w * 0.75 * smoothstep(0.12, 0.6, w); }
    return mix(c, n, iq);
}
// limite dei bianchi (v66): il grigio in eccesso torna colore, della tinta vicina o della palette
fn bia(c: vec3<f32>, lim: f32, tc: vec3<f32>) -> vec3<f32> {
    let a = min(c.r, min(c.g, c.b));
    let b = max(c.r, max(c.g, c.b));
    let e = max(0.0, a - lim);
    let d = mix(tc, (c - a) / max(b - a, 0.001), smoothstep(0.05, 0.2, b - a));
    return min(c - e + e * 0.75 * d, vec3<f32>(1.0));
}
"#;

/// semina dell'altezza. a: misura S, seme
const SH_INIT: &str = r#"
struct U { a: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@fragment fn fs_init(i: VOut) -> @location(0) vec4<f32> {
    let p = i.uv * u.a.xy + u.a.z;
    return vec4<f32>((vn(p / 70.0) + 0.6 * vn(p / 33.0 + 9.0) + 0.35 * vn(p / 14.0 + 4.0) + 0.2 * vn(p / 6.0) - 1.07) * 26.0);
}
"#;

/// sfocatura separabile. a: passo xy, sigma dei due canali | b: primo passaggio (legge r in tutti e due)
const SH_BLUR: &str = r#"
@group(0) @binding(0) var T: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
struct U { a: vec4<f32>, b: vec4<f32> };
@group(0) @binding(2) var<uniform> u: U;
@fragment fn fs_blur(i: VOut) -> @location(0) vec4<f32> {
    var a = vec2<f32>(0.0);
    var w = vec2<f32>(0.0);
    let sg = u.a.zw;
    for (var k = -9; k <= 9; k++) {
        let x = f32(k);
        let g = exp(-0.5 * x * x / (sg * sg));
        let c = tx(T, smp, i.uv + u.a.xy * x);
        a += g * select(c.rg, c.rr, u.b.x > 0.5);
        w += g;
    }
    return vec4<f32>(a / w, 0.0, 1.0);
}
"#;

/// velocita'. a: S, deriva xy | b: spinta, allungamento, turbolenza, tempo
const SH_VEL: &str = r#"
@group(0) @binding(0) var M: texture_2d<f32>;
@group(0) @binding(1) var L: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct U { a: vec4<f32>, b: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
fn gr(T: texture_2d<f32>, uv: vec2<f32>) -> vec2<f32> {
    let e = 1.0 / vec2<f32>(textureDimensions(T));
    return vec2<f32>(tx(T, smp, uv + vec2<f32>(e.x, 0.0)).r - tx(T, smp, uv - vec2<f32>(e.x, 0.0)).r,
                     tx(T, smp, uv + vec2<f32>(0.0, e.y)).r - tx(T, smp, uv - vec2<f32>(0.0, e.y)).r) / (2.0 * e * u.a.xy);
}
fn ps(p: vec2<f32>) -> f32 {
    let q = p / u.a.xy * 6.2832;
    let t = u.b.w;
    return sin(q.x * 2.0 + t * 0.13 + 1.7 * sin(q.y + t * 0.09)) * cos(q.y * 2.0 - t * 0.11 + 1.3 * sin(q.x - t * 0.07))
         + 0.5 * sin(q.x * 3.0 - q.y * 2.0 + t * 0.17) * sin(q.y * 3.0 + t * 0.1);
}
@fragment fn fs_vel(i: VOut) -> @location(0) vec4<f32> {
    var g = gr(M, i.uv) * 1.6 + gr(L, i.uv) * 2.2;
    g /= sqrt(1.0 + dot(g, g));
    var v = -u.b.x * g * vec2<f32>(u.b.y, 1.0 / u.b.y);
    let p = i.uv * u.a.xy;
    let e = 4.0;
    v += u.b.z * vec2<f32>(ps(p + vec2<f32>(0.0, e)) - ps(p - vec2<f32>(0.0, e)), ps(p - vec2<f32>(e, 0.0)) - ps(p + vec2<f32>(e, 0.0))) / (2.0 * e) * 95.0;
    return vec4<f32>(v + u.a.zw, length(g), 1.0);
}
"#;

/// aggiornamento dell'altezza. a: S, bolla xy | b: dt, grinze, grana, dimensione grana
/// c: morbidezza, tempo, bolla (forza), ampiezza | d: gonfiore, focolai, scala
const SH_UPD: &str = r#"
@group(0) @binding(0) var H: texture_2d<f32>;
@group(0) @binding(1) var B: texture_2d<f32>;
@group(0) @binding(2) var L: texture_2d<f32>;
@group(0) @binding(3) var W: texture_2d<f32>;
@group(0) @binding(4) var M: texture_2d<f32>;
@group(0) @binding(5) var smp: sampler;
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32> };
@group(0) @binding(6) var<uniform> u: U;
@fragment fn fs_upd(i: VOut) -> @location(0) vec4<f32> {
    let uv = i.uv;
    let S = u.a.xy;
    let dt = u.b.x;
    let t = u.c.y;
    let amp = u.c.w;
    let v = tx(W, smp, uv);
    let v2 = tx(W, smp, uv - 0.5 * v.xy * dt / S).xy;
    let q = uv - v2 * dt / S;
    var h = cub(H, smp, q).r;
    let b = tx(B, smp, q).rg;
    let l = tx(L, smp, q).r;
    let band = b.r - b.g;
    let st = v.z;
    let pw = uv * S / u.d.z;
    let ms = vn(pw / 230.0 + vec2<f32>(t * 0.16, -t * 0.11)) * 0.55 + vn(pw / 110.0 + vec2<f32>(-t * 0.27, t * 0.2) + 40.0) * 0.45;
    let fo = mix(1.0, 0.05 + 3.2 * smoothstep(0.55, 0.74, ms), u.d.y);
    h += dt * u.b.y * fo * 0.13 * band / (1.0 + 0.25 * band * band) * (1.0 - 0.75 * st * st);
    let dome = tx(M, smp, q).r - l;
    h += dt * u.d.x * 0.03 * dome / (1.0 + dome * dome / (amp * amp * 0.5));
    h = mix(h, b.r, 1.0 - exp(-dt * (0.05 + u.c.x * 0.3)));
    let p = uv * S;
    let k = vec2<f32>(fract(t * 7.13), fract(t * 3.77)) * 977.0;
    let n = vn(p / u.b.w + k) - 0.5;
    h += sqrt(dt) * u.b.z * n * 0.4 * (1.0 - 0.6 * st) * (0.35 + 0.65 * fo);
    h -= dt * (0.02 * l + 0.004 * h * h * h / (amp * amp));
    if (u.c.z > 0.0) {
        var e = uv - u.a.zw;
        e -= round(e);
        e *= S;
        h += dt * u.c.z * exp(-dot(e, e) / 2600.0) * 1.5;
    }
    return vec4<f32>(clamp(h, -400.0, 400.0), 0.0, 0.0, 1.0);
}
"#;

/// luce e colori. a: S, fibra xy | b: gonfiore, pieghe, tempo, dimensione grana
/// c: rilievo, pelle, saturazione, contrasto | d: luminosita', tinta, lucido, solchi
/// e: angolo della luce, modo e quantita' dell'inversione | C: i cinque colori
const SH_SHOW: &str = r#"
@group(0) @binding(0) var H: texture_2d<f32>;
@group(0) @binding(1) var L: texture_2d<f32>;
@group(0) @binding(2) var B: texture_2d<f32>;
@group(0) @binding(3) var W: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, e: vec4<f32>, tc: vec4<f32>, C: array<vec4<f32>, 5> };
@group(0) @binding(5) var<uniform> u: U;
@fragment fn fs_show(i: VOut) -> @location(0) vec4<f32> {
    // la pagina ha la y in su
    let uv = vec2<f32>(i.uv.x, 1.0 - i.uv.y);
    let S = u.a.xy;
    let gon = u.b.x;
    let pie = u.b.y;
    let t = u.b.z;
    let gd = u.b.w;
    let pelle = u.c.y;
    let e = 1.35 / S;
    let h = cub(H, smp, uv).r;
    var g = vec2<f32>(cub(H, smp, uv + vec2<f32>(e.x, 0.0)).r - cub(H, smp, uv - vec2<f32>(e.x, 0.0)).r,
                      cub(H, smp, uv + vec2<f32>(0.0, e.y)).r - cub(H, smp, uv - vec2<f32>(0.0, e.y)).r) / 2.7;
    let b = tx(B, smp, uv).rg;
    let kk = vec2<f32>(14.0) / S;
    let gL = vec2<f32>(cub(L, smp, uv + vec2<f32>(kk.x, 0.0)).r - cub(L, smp, uv - vec2<f32>(kk.x, 0.0)).r,
                       cub(L, smp, uv + vec2<f32>(0.0, kk.y)).r - cub(L, smp, uv - vec2<f32>(0.0, kk.y)).r) / 28.0;
    let gd2 = g + gL * 2.0;
    let pz = smoothstep(0.42, 0.62, vn(uv * S / 260.0 + vec2<f32>(t * 0.05, -t * 0.08) + 77.0));
    let ql = length(gd2);
    let D = h * 0.9 + cub(L, smp, uv).r * 2.2;
    let fr = fwidth(D * 0.75);
    g = g * (1.0 + pie * 2.6 * cos(D * 0.75) * (1.0 - smoothstep(1.2, 2.6, fr)) * smoothstep(0.02, 0.16, ql))
      + gL * gon * (2.4 + pie * pz * 15.0 * cos(D * 0.8 + h * 0.25) * (1.0 - smoothstep(1.0, 2.4, fr)));
    let fine = vec2<f32>(tx(H, smp, uv + e * vec2<f32>(0.8, 0.0)).r - b.r, tx(H, smp, uv + e * vec2<f32>(0.0, 0.8)).r - b.r);
    g += fine * pelle * 0.3;
    let wv = tx(W, smp, uv).xyz;
    let px = uv * S;
    let fib = u.a.zw;
    let R = mat2x2<f32>(fib.x, fib.y, -fib.y, fib.x);
    for (var k = 0; k < 2; k++) {
        let f = fract(t * 1.6 + 0.5 * f32(k));
        let w = 1.0 - abs(2.0 * f - 1.0);
        let id = floor(t * 1.6 + 0.5 * f32(k));
        let p = R * (px - wv.xy * (f - 0.5) * 34.0) / (gd * 1.7) * vec2<f32>(1.0, 0.62) + id * vec2<f32>(37.0, 91.0);
        let c0 = vn(p) + 0.5 * vn(p * 2.1 + 5.0);
        let q = vec2<f32>(vn(p + vec2<f32>(0.5, 0.0)) + 0.5 * vn(p * 2.1 + vec2<f32>(6.05, 5.0)),
                          vn(p + vec2<f32>(0.0, 0.5)) + 0.5 * vn(p * 2.1 + vec2<f32>(5.0, 6.05))) - c0;
        g += (q * R) * w * pelle * 0.75 * (0.35 + 1.3 * vn(px / 120.0 + t * 0.1));
    }
    var n = normalize(vec3<f32>(-g * u.c.x, 1.0));
    let a = u.e.x;
    n = vec3<f32>(mat2x2<f32>(cos(a), sin(a), -sin(a), cos(a)) * n.xy, n.z);
    let q2 = n * n;
    let C0 = u.C[0].rgb;
    let C1 = u.C[1].rgb;
    let C2 = u.C[2].rgb;
    let C3 = u.C[3].rgb;
    let C4 = u.C[4].rgb;
    var c = C0 * q2.z + select(C2, C1, n.y > 0.0) * q2.y + select(C4, C3, n.x > 0.0) * q2.x;
    c += (n.y * 0.5) * q2.z * (C1 - C2) * 0.45 + (n.x * 0.5) * q2.z * (C3 - C4) * 0.45;
    let cav = smoothstep(0.0, 7.0, b.g - h);
    c *= 1.0 - min(u.d.w * 0.8, 0.95) * cav;
    let sp = pow(max(dot(n, normalize(vec3<f32>(0.25, 0.6, 0.75))), 0.0), 26.0);
    c += u.d.z * sp * C1 * 0.7;
    c = inverti(hue(c, u.d.y), u.e.y, u.e.z);
    let y = dot(c, vec3<f32>(0.3, 0.59, 0.11));
    c = mix(vec3<f32>(y), c, u.c.z);
    c = (c - 0.45) * u.c.w + 0.45;
    c = max(c * u.d.x, vec3<f32>(0.0));
    let m = max(c.r, max(c.g, c.b));
    if (m > 1.0) { c /= m; }
    c = bia(c, u.e.w, u.tc.rgb);
    return vec4<f32>(c, 1.0);
}
"#;

/// particelle: X stato (xy posizione, z vita, w durata in frame). a: S, dt, trascinamento | b: tempo
const SH_PUPD: &str = r#"
@group(0) @binding(0) var X: texture_2d<f32>;
@group(0) @binding(1) var W: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct U { a: vec4<f32>, b: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
@fragment fn fs_pupd(i: VOut) -> @location(0) vec4<f32> {
    var p = textureLoad(X, vec2<i32>(i.pos.xy), 0);
    let dt = u.a.z;
    let v = tx(W, smp, p.xy).xy;
    let nw = fract(p.xy + v * u.a.w * dt / u.a.xy);
    p = vec4<f32>(nw, p.z, p.w);
    let z = p.w < 1.0;
    if (!z) { p.z -= dt / p.w; }
    if (p.z <= 0.0 || z) {
        let s = i.pos.xy + fract(u.b.x) * vec2<f32>(371.0, 713.0);
        p = vec4<f32>(h1(s), h1(s + 17.0), 1.0, 120.0 + h1(s + 31.0) * 300.0);
        if (z) { p.z = h1(s + 5.0); }
    }
    return p;
}
"#;

/// disegno delle particelle: un quadratino per particella (istanze)
/// a: S, diametro (px), - | b: misura dell'uscita, intensita', tinta | c: modo e quantita' dell'inversione | C: colori
const SH_PT: &str = r#"
@group(0) @binding(0) var X: texture_2d<f32>;
@group(0) @binding(1) var H: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, C: array<vec4<f32>, 5> };
@group(0) @binding(3) var<uniform> u: U;
struct POut { @builtin(position) pos: vec4<f32>, @location(0) pc: vec2<f32>, @location(1) k: vec2<f32>, @location(2) g: vec2<f32> };
@vertex fn vs_pt(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> POut {
    let z = textureDimensions(X);
    let p = textureLoad(X, vec2<i32>(i32(ii % z.x), i32(ii / z.x)), 0);
    let e = 3.0 / u.a.xy;
    var o: POut;
    o.g = vec2<f32>(textureSampleLevel(H, smp, p.xy + vec2<f32>(e.x, 0.0), 0.0).r - textureSampleLevel(H, smp, p.xy - vec2<f32>(e.x, 0.0), 0.0).r,
                    textureSampleLevel(H, smp, p.xy + vec2<f32>(0.0, e.y), 0.0).r - textureSampleLevel(H, smp, p.xy - vec2<f32>(0.0, e.y), 0.0).r) / 6.0;
    let r = fract(f32(ii) * 0.618);
    o.k = vec2<f32>(r, smoothstep(0.0, 0.15, p.z) * smoothstep(1.0, 0.85, p.z));
    let sz = max(1.0, u.a.z * (0.5 + r));
    let cn = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    o.pc = cn;
    let off = (cn - 0.5) * sz * 2.0 / u.b.xy;
    o.pos = vec4<f32>(p.xy * 2.0 - 1.0 + off, 0.0, 1.0);
    return o;
}
@fragment fn fs_pt(i: POut) -> @location(0) vec4<f32> {
    let d = i.pc * 2.0 - 1.0;
    let r = dot(d, d);
    if (r > 1.0) { discard; }
    var c = select(u.C[3].rgb, u.C[1].rgb, i.k.x < 0.6);
    c *= 0.55 + 0.45 * sqrt(1.0 - r) + 0.3 * clamp(-i.g.y, -1.0, 1.0);
    return vec4<f32>(max(inverti(max(hue(c, u.b.w), vec3<f32>(0.0)), u.c.x, u.c.y), vec3<f32>(0.0)), (1.0 - r * r) * i.k.y * u.b.z);
}
"#;

const NPART: u32 = 256;
const OUTF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Tx {
    view: wgpu::TextureView,
    w: u32,
    h: u32,
}

fn mk(device: &wgpu::Device, w: u32, h: u32, fmt: wgpu::TextureFormat) -> Tx {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lava"),
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    Tx { view: tex.create_view(&Default::default()), w: w.max(1), h: h.max(1) }
}

struct Ch {
    sim: (u32, u32),
    /// misura della simulazione in pixel di un quadro alto 1080 (la S della pagina)
    s: [f32; 2],
    out_res: (u32, u32),
    h: [Tx; 2],
    a: Tx,
    b: Tx,
    m0: Tx,
    m: Tx,
    l0: Tx,
    l: Tx,
    v: Tx,
    x: Option<[Tx; 2]>,
    out: Tx,
    t: f64,
    /// giro automatico della tinta (gradi)
    gt: f64,
    /// colori mostrati: inseguono le palette A e B con la dissolvenza
    cn: [[[f32; 3]; 5]; 2],
    bolla: [f32; 2],
    kick: f32,
    last: f32,
    seq: u32,
    rnd: u32,
}

impl Ch {
    fn rnd(&mut self) -> f32 {
        self.rnd ^= self.rnd << 13;
        self.rnd ^= self.rnd >> 17;
        self.rnd ^= self.rnd << 5;
        self.rnd as f32 / u32::MAX as f32
    }
}

#[derive(Clone, Copy)]
enum B {
    T,
    Tn,
    S,
    U,
}

fn layout(device: &wgpu::Device, spec: &[B], vis: wgpu::ShaderStages) -> wgpu::BindGroupLayout {
    let e: Vec<wgpu::BindGroupLayoutEntry> = spec
        .iter()
        .enumerate()
        .map(|(i, b)| wgpu::BindGroupLayoutEntry {
            binding: i as u32,
            visibility: vis,
            ty: match b {
                B::T | B::Tn => wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: matches!(b, B::T) }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                B::S => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                B::U => wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            },
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("lava"), entries: &e })
}

enum R<'a> {
    V(&'a wgpu::TextureView),
    S(&'a wgpu::Sampler),
    U(usize),
}

pub struct Gpu {
    init_bgl: wgpu::BindGroupLayout,
    blur_bgl: wgpu::BindGroupLayout,
    vel_bgl: wgpu::BindGroupLayout,
    upd_bgl: wgpu::BindGroupLayout,
    show_bgl: wgpu::BindGroupLayout,
    pupd_bgl: wgpu::BindGroupLayout,
    pt_bgl: wgpu::BindGroupLayout,
    p_init: wgpu::RenderPipeline,
    p_blur: wgpu::RenderPipeline,
    p_vel: wgpu::RenderPipeline,
    p_upd: wgpu::RenderPipeline,
    p_show: wgpu::RenderPipeline,
    p_pupd: wgpu::RenderPipeline,
    p_pt: wgpu::RenderPipeline,
    smp: wgpu::Sampler,
    /// formati dell'altezza e delle sfocature: 32 bit se la scheda li filtra, se no 16 (come la pagina)
    f1: wgpu::TextureFormat,
    f2: wgpu::TextureFormat,
    ubufs: Vec<wgpu::Buffer>,
    upos: usize,
    chans: HashMap<usize, Ch>,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let f32ok = device.features().contains(wgpu::Features::FLOAT32_FILTERABLE);
        let (f1, f2) = if f32ok { (wgpu::TextureFormat::R32Float, wgpu::TextureFormat::Rg32Float) } else { (wgpu::TextureFormat::R16Float, wgpu::TextureFormat::Rg16Float) };
        let f = wgpu::ShaderStages::FRAGMENT;
        let init_bgl = layout(device, &[B::U], f);
        let blur_bgl = layout(device, &[B::T, B::S, B::U], f);
        let vel_bgl = layout(device, &[B::T, B::T, B::S, B::U], f);
        let upd_bgl = layout(device, &[B::T, B::T, B::T, B::T, B::T, B::S, B::U], f);
        let show_bgl = layout(device, &[B::T, B::T, B::T, B::T, B::S, B::U], f);
        let pupd_bgl = layout(device, &[B::Tn, B::T, B::S, B::U], f);
        let pt_bgl = layout(device, &[B::Tn, B::T, B::S, B::U], wgpu::ShaderStages::VERTEX_FRAGMENT);
        let pipe = |bgl: &wgpu::BindGroupLayout, src: &str, vs: &str, fs: &str, fmt: wgpu::TextureFormat, blend: bool| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(fs), source: wgpu::ShaderSource::Wgsl(format!("{COMMON}{src}").into()) });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(bgl)], ..Default::default() });
            let target = wgpu::ColorTargetState { format: fmt, blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(target)] }),
                primitive: wgpu::PrimitiveState { topology: if blend { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList }, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let p_init = pipe(&init_bgl, SH_INIT, "vs_full", "fs_init", f1, false);
        let p_blur = pipe(&blur_bgl, SH_BLUR, "vs_full", "fs_blur", f2, false);
        let p_vel = pipe(&vel_bgl, SH_VEL, "vs_full", "fs_vel", wgpu::TextureFormat::Rgba16Float, false);
        let p_upd = pipe(&upd_bgl, SH_UPD, "vs_full", "fs_upd", f1, false);
        let p_show = pipe(&show_bgl, SH_SHOW, "vs_full", "fs_show", OUTF, false);
        let p_pupd = pipe(&pupd_bgl, SH_PUPD, "vs_full", "fs_pupd", wgpu::TextureFormat::Rgba32Float, false);
        let p_pt = pipe(&pt_bgl, SH_PT, "vs_pt", "fs_pt", OUTF, true);
        let rp = wgpu::AddressMode::Repeat;
        let lin = wgpu::FilterMode::Linear;
        let smp = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: rp, address_mode_v: rp, mag_filter: lin, min_filter: lin, ..Default::default() });
        Self { init_bgl, blur_bgl, vel_bgl, upd_bgl, show_bgl, pupd_bgl, pt_bgl, p_init, p_blur, p_vel, p_upd, p_show, p_pupd, p_pt, smp, f1, f2, ubufs: Vec::new(), upos: 0, chans: HashMap::new() }
    }

    /// a ogni frame, prima dei canali: le uniform si riusano
    pub fn begin(&mut self) { self.upos = 0; }

    fn ubuf(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[f32]) -> usize {
        if self.upos >= self.ubufs.len() {
            self.ubufs.push(device.create_buffer(&wgpu::BufferDescriptor { label: Some("lava"), size: 256, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        queue.write_buffer(&self.ubufs[self.upos], 0, bytemuck::cast_slice(data));
        self.upos += 1;
        self.upos - 1
    }

    fn bind(&self, device: &wgpu::Device, bgl: &wgpu::BindGroupLayout, res: &[R]) -> wgpu::BindGroup {
        let e: Vec<wgpu::BindGroupEntry> = res
            .iter()
            .enumerate()
            .map(|(i, r)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: match r {
                    R::V(v) => wgpu::BindingResource::TextureView(v),
                    R::S(s) => wgpu::BindingResource::Sampler(s),
                    R::U(u) => self.ubufs[*u].as_entire_binding(),
                },
            })
            .collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: bgl, entries: &e })
    }

    fn pass(enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup) {
        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lava"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        p.set_pipeline(pipe);
        p.set_bind_group(0, bg, &[]);
        p.draw(0..3, 0..1);
    }

    fn seed(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize) {
        let c = self.chans.get_mut(&ch).unwrap();
        let seed = c.rnd() * 900.0;
        let s = c.s;
        let u = self.ubuf(device, queue, &[s[0], s[1], seed, 0.0]);
        let bg = self.bind(device, &self.init_bgl, &[R::U(u)]);
        Self::pass(enc, &self.chans[&ch].h[0].view, &self.p_init, &bg);
    }

    /// sfocatura separabile (sigma in pixel di un quadro alto 1080); `which`: 0 h->a->b, 1 b->m0->m, 2 m->l0->l
    #[allow(clippy::too_many_arguments)]
    fn blur(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, which: u8, s1: f32, s2: f32) {
        let c = &self.chans[&ch];
        let dst = match which { 0 => &c.b, 1 => &c.m, _ => &c.l };
        let (dw, dh) = (dst.w as f32, dst.h as f32);
        let k = c.s[1] / dh;
        let step = (s1.max(s2) / k / 3.3).max(1.0);
        let sg = [(s1 / k / step).max(0.05), (s2 / k / step).max(0.05)];
        let u1 = self.ubuf(device, queue, &[step / dw, 0.0, sg[0], sg[1], if which == 0 { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]);
        let u2 = self.ubuf(device, queue, &[0.0, step / dh, sg[0], sg[1], 0.0, 0.0, 0.0, 0.0]);
        let c = &self.chans[&ch];
        let (src, tmp, dst) = match which { 0 => (&c.h[0], &c.a, &c.b), 1 => (&c.b, &c.m0, &c.m), _ => (&c.m, &c.l0, &c.l) };
        let bg = self.bind(device, &self.blur_bgl, &[R::V(&src.view), R::S(&self.smp), R::U(u1)]);
        Self::pass(enc, &tmp.view, &self.p_blur, &bg);
        let bg = self.bind(device, &self.blur_bgl, &[R::V(&tmp.view), R::S(&self.smp), R::U(u2)]);
        Self::pass(enc, &dst.view, &self.p_blur, &bg);
    }

    /// un passo (dt in frame a 60 al secondo), la "passo" della pagina
    #[allow(clippy::too_many_arguments)]
    fn step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Lava, m: &[f32; 15], dt: f32) {
        let c = self.chans.get_mut(&ch).unwrap();
        c.t += dt as f64 / 60.0;
        let t = c.t;
        let s = c.s;
        let bolla = c.bolla;
        let onda = (t * 0.41).sin() * 0.6 + (t * 0.173 + 2.0).sin() * 0.4;
        let re = p.g("respiro") * onda as f32;
        let sc = p.g("scala");
        let px = p.g("passo") * (sc * 0.4 + 0.6);
        self.blur(device, queue, enc, ch, 0, 1.7 * px, 5.0 * px);
        self.blur(device, queue, enc, ch, 1, 9.0 * sc, 9.0 * sc);
        self.blur(device, queue, enc, ch, 2, 48.0 * sc, 48.0 * sc);
        let tf = t as f32;
        let u = self.ubuf(device, queue, &[
            s[0], s[1], p.g("derivax"), -p.g("deriva"),
            p.g("spinta") * (1.0 + 0.35 * re) * (1.0 + m[1] * 2.2), p.g("allunga").sqrt(), p.g("turb"), tf,
        ]);
        let c = &self.chans[&ch];
        let bg = self.bind(device, &self.vel_bgl, &[R::V(&c.m.view), R::V(&c.l.view), R::S(&self.smp), R::U(u)]);
        Self::pass(enc, &c.v.view, &self.p_vel, &bg);
        let u = self.ubuf(device, queue, &[
            s[0], s[1], bolla[0], bolla[1],
            dt, p.g("grinze") * (1.0 + 0.6 * re) * (1.0 + m[5] * 2.5) + m[5] * 0.3, p.g("grana") * (1.0 + m[5] * 1.5) + m[6] * 0.4, p.g("granadim") * 1.5,
            p.g("morbido"), tf, m[7] * 1.6, 26.0 * sc,
            p.g("gonfia") * (1.0 + m[3]), p.g("focolai"), sc, 0.0,
        ]);
        let c = &self.chans[&ch];
        let bg = self.bind(device, &self.upd_bgl, &[R::V(&c.h[0].view), R::V(&c.b.view), R::V(&c.l.view), R::V(&c.v.view), R::V(&c.m.view), R::S(&self.smp), R::U(u)]);
        Self::pass(enc, &c.h[1].view, &self.p_upd, &bg);
        self.chans.get_mut(&ch).unwrap().h.swap(0, 1);
        if p.g("pquant") > 0.0 || m[8] > 0.01 {
            if self.chans[&ch].x.is_none() {
                let x = [mk(device, NPART, NPART, wgpu::TextureFormat::Rgba32Float), mk(device, NPART, NPART, wgpu::TextureFormat::Rgba32Float)];
                self.chans.get_mut(&ch).unwrap().x = Some(x);
            }
            let u = self.ubuf(device, queue, &[s[0], s[1], dt, p.g("pvel") * (1.0 + m[8] * 4.0), (t % 1000.0) as f32, 0.0, 0.0, 0.0]);
            let c = &self.chans[&ch];
            let x = c.x.as_ref().unwrap();
            let bg = self.bind(device, &self.pupd_bgl, &[R::V(&x[0].view), R::V(&c.v.view), R::S(&self.smp), R::U(u)]);
            Self::pass(enc, &x[1].view, &self.p_pupd, &bg);
            self.chans.get_mut(&ch).unwrap().x.as_mut().unwrap().swap(0, 1);
        }
    }

    /// prepara il frame del canale nella sua texture di uscita (risoluzione di uscita)
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Lava, ear: &Ear, t: f32, out_res: (u32, u32)) {
        // luce: 1080 righe con la simulazione leggera, 1440 con la 720, piena con la 1080
        let out_res = crate::tessuto::light_res(out_res, [1080, 1440, 2160][(p.g("res") as usize).min(2)]);
        let (ow, oh) = out_res;
        let ris = [540.0f32, 720.0, 1080.0][(p.g("res") as usize).min(2)];
        let asp = ow.max(1) as f32 / oh.max(1) as f32;
        let al = (((ris * (1.0f32).max(1.0 / asp)) / 8.0).round() * 8.0).max(8.0) as u32;
        let w = ((al as f32 * asp / 8.0).round() * 8.0).max(8.0) as u32;
        let k = 1080.0 / w.min(al) as f32;
        let sim = (w, al);
        if self.chans.get(&ch).is_none_or(|c| c.sim != sim) {
            let old = self.chans.remove(&ch);
            let q = |n: u32| ((w as f32 / n as f32).round().max(8.0) as u32, (al as f32 / n as f32).round().max(8.0) as u32);
            let (m4, m16) = (q(4), q(16));
            let (f1, f2) = (self.f1, self.f2);
            let mut c = Ch {
                sim,
                s: [w as f32 * k, al as f32 * k],
                out_res,
                h: [mk(device, w, al, f1), mk(device, w, al, f1)],
                a: mk(device, w, al, f2),
                b: mk(device, w, al, f2),
                m0: mk(device, m4.0, m4.1, f2),
                m: mk(device, m4.0, m4.1, f2),
                l0: mk(device, m16.0, m16.1, f2),
                l: mk(device, m16.0, m16.1, f2),
                v: mk(device, m4.0, m4.1, wgpu::TextureFormat::Rgba16Float),
                x: None,
                out: mk(device, ow, oh, OUTF),
                t: 0.0,
                gt: old.as_ref().map_or(0.0, |o| o.gt),
                cn: old.as_ref().map_or([p.col, p.colb], |o| o.cn),
                bolla: [0.5, 0.5],
                kick: 0.0,
                last: t,
                seq: p.seq,
                rnd: 0x9E37_79B9 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits(),
            };
            c.t = c.rnd() as f64 * 500.0;
            self.chans.insert(ch, c);
            self.seed(device, queue, enc, ch);
        }
        let c = self.chans.get_mut(&ch).unwrap();
        if c.out_res != out_res {
            c.out = mk(device, ow, oh, OUTF);
            c.out_res = out_res;
        }
        if c.seq != p.seq {
            c.seq = p.seq;
            self.seed(device, queue, enc, ch);
        }
        let m = p.mods(ear);
        let c = self.chans.get_mut(&ch).unwrap();
        // "Bolla nuova" sul kick: a ogni colpo la bolla va in un posto nuovo
        if p.g("dkick") as usize == 7 && ear[3] > 0.5 && c.kick <= 0.5 {
            c.bolla = [c.rnd(), c.rnd()];
        }
        c.kick = ear[3];
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.gt = (c.gt + (p.g("giro") * sec) as f64) % 360.0;
        // colori: inseguono A e B con la dissolvenza
        let dis = p.g("dis");
        let kc = if dis < 0.05 { 1.0 } else { 1.0 - (-sec / dis * 3.0).exp() };
        for (j, target) in [p.col, p.colb].iter().enumerate() {
            for i in 0..5 {
                for z in 0..3 { c.cn[j][i][z] += (target[i][z] - c.cn[j][i][z]) * kc; }
            }
        }
        let mut d = sec.min(0.05) * 60.0 * p.g("vel") * (1.0 + m[14] * 2.0 + m[1] * 0.4);
        while d > 1e-3 {
            let s = d.min(1.25);
            self.step(device, queue, enc, ch, p, &m, s);
            d -= s;
        }
        self.draw(device, queue, enc, ch, p, &m);
    }

    fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Lava, m: &[f32; 15]) {
        let c = &self.chans[&ch];
        let (ow, oh) = c.out_res;
        let s = c.s;
        let t = c.t as f32;
        let mx = (p.g("mix") + m[13]).min(1.0);
        let mut cols = [0f32; 20];
        for i in 0..5 {
            for z in 0..3 { cols[i * 4 + z] = c.cn[0][i][z] + (c.cn[1][i][z] - c.cn[0][i][z]) * mx; }
        }
        let tin = ((p.g("tinta") as f64 + c.gt + m[10] as f64 * 120.0).to_radians()) as f32;
        let inv = p.g("inv");
        let q0 = if inv > 0.0 { p.g("invq") } else { 0.0 };
        let iq = q0 + (1.0 - 2.0 * q0) * m[12].min(1.0);
        let im = if inv > 0.0 { inv } else { p.last_inv };
        let fib = p.g("fibra") * 1.571;
        let mut data = vec![
            s[0], s[1], fib.cos(), fib.sin(),
            p.g("gonfia") * (1.0 + m[3] * 2.0) + m[3] * 0.5, p.g("pieghe") + m[4] * 1.4, t, p.g("granadim"),
            p.g("rilievo") * (1.0 + m[2] * 1.4), p.g("pelle") * (1.0 + m[6]) + m[6] * 0.8, p.g("sat"), p.g("contr"),
            p.g("lum") * (1.0 + m[9] * 0.7), tin, p.g("lucido"), p.g("solchi"),
            p.g("luce").to_radians() + m[11] * 1.6, im, iq, p.g("lim"),
        ];
        data.extend(crate::pagina::viva(&c.cn[0]));
        data.push(0.0);
        data.extend_from_slice(&cols);
        let u = self.ubuf(device, queue, &data);
        let c = &self.chans[&ch];
        let bg = self.bind(device, &self.show_bgl, &[R::V(&c.h[0].view), R::V(&c.l.view), R::V(&c.b.view), R::V(&c.v.view), R::S(&self.smp), R::U(u)]);
        Self::pass(enc, &c.out.view, &self.p_show, &bg);
        let pq = (p.g("pquant") + m[8] * 0.35).min(1.0);
        let n = (pq * pq * (NPART * NPART) as f32) as u32;
        if n == 0 || c.x.is_none() { return; }
        let dim = p.g("pdim") * (1.0 + m[8] * 0.8) * oh as f32 / s[1] * 2.0;
        let mut data = vec![s[0], s[1], dim, 0.0, ow as f32, oh as f32, p.g("pint"), tin, im, iq, 0.0, 0.0];
        data.extend_from_slice(&cols);
        let u = self.ubuf(device, queue, &data);
        let c = &self.chans[&ch];
        let x = c.x.as_ref().unwrap();
        let bg = self.bind(device, &self.pt_bgl, &[R::V(&x[0].view), R::V(&c.h[0].view), R::S(&self.smp), R::U(u)]);
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lava punti"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &c.out.view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        rp.set_pipeline(&self.p_pt);
        rp.set_bind_group(0, &bg, &[]);
        rp.draw(0..4, 0..n);
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parametri_e_comandi() {
        let mut p = Lava::default();
        assert_eq!(p.g("spinta"), 3.6);
        p.apply(&json!({ "vel": 9, "deriva": -5, "inv": 1.6, "res": 0.4, "nonc": 3, "col": ["#ff0000", "rosso"], "colB": ["#00ff00"] }));
        assert_eq!((p.g("vel"), p.g("deriva"), p.g("inv"), p.g("res")), (3.0, -3.0, 2.0, 0.0));
        assert_eq!(p.col[0], [1.0, 0.0, 0.0]);
        assert_eq!(p.col[1], hex(COL_A[1]).unwrap());
        let j = p.json();
        assert_eq!(j["colB"][0], "#00ff00");
        assert_eq!(j["col"][4], COL_A[4]);
        p.apply(&json!({ "swap": true }));
        assert_eq!(p.colb[0], [1.0, 0.0, 0.0]);
        // inverti: spegne e riaccende con l'ultimo modo
        p.apply(&json!({ "invert": true }));
        assert_eq!(p.g("inv"), 0.0);
        p.apply(&json!({ "invert": true }));
        assert_eq!(p.g("inv"), 2.0);
        p.apply(&json!({ "restart": true }));
        assert_eq!(p.seq, 1);
        p.apply(&json!("reset"));
        assert_eq!(p, Lava { seq: 1, ..Lava::default() });
    }

    #[test]
    fn audio_sui_bersagli() {
        let mut p = Lava::default();
        assert_eq!(p.mods(&[1.0; 4]), [0.0; 15]);
        p.apply(&json!({ "abass": 0.5, "akick": 1.0, "dkick": 1 }));
        let m = p.mods(&[1.0, 0.0, 0.0, 1.0]);
        // bassi e kick tutti e due sulla spinta: 0.5 + 1.5, al massimo 2
        assert_eq!(m[1], 2.0);
        assert_eq!(m[2], 0.0);
    }

    #[test]
    fn shader_validi() {
        for (name, src) in [("init", SH_INIT), ("blur", SH_BLUR), ("vel", SH_VEL), ("upd", SH_UPD), ("show", SH_SHOW), ("pupd", SH_PUPD), ("pt", SH_PT)] {
            let src = format!("{COMMON}{src}");
            let m = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
    }
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_lava -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn misura_lava() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        for res in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            for (name, v) in [("iniziale", json!({})), ("con particelle", json!({ "pquant": 1 }))] {
                let mut p = Lava::default();
                p.apply(&v);
                let mut t = 1.0f32;
                let mut serie = |n: u32| {
                    let t0 = Instant::now();
                    for _ in 0..n {
                        g.begin();
                        let mut enc = dev.create_command_encoder(&Default::default());
                        g.frame(&dev, &q, &mut enc, 0, &p, &[0.0; 4], t, res);
                        q.submit([enc.finish()]);
                        t += 1.0 / 60.0;
                    }
                    dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                    t0.elapsed().as_secs_f64() * 1000.0 / n as f64
                };
                serie(12);
                let best = (0..3).map(|_| serie(30)).fold(f64::MAX, f64::min);
                eprintln!("lava {name:20} {}x{}  {best:6.2} ms", res.0, res.1);
            }
        }
    }
}
