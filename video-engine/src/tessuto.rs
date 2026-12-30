//! Tessuto (22/12/2026): la materia che cresce di "Tessuto v5" (pagina WebGL2 dell'utente) portata
//! nel motore, come generatore "tessuto". Fase 1: simulazione multi-scala (McCabe: a ogni pixel vince
//! la scala con la minor differenza attivatore/inibitore) su una piramide di texture float, poi la
//! luce (rilievo, ombre grandi, occlusione) e i colori. Fase 2: texture della materia (7 tipi
//! procedurali, trasportate dalla materia), particelle 512x512 con l'ombra, audio dalle bande del motore.
//! Manca solo "Immagine tua" fra le texture.
//!
//! Tessuto v8 (24/12/2026): granuli (gran, gsize), bersagli dell'audio a scelta per bassi, medi, alti
//! e kick (lo snare il motore non lo ha). Piu' leggero della pagina: conti delle particelle una volta
//! sola (SH_PREP) e luce al massimo a 1080 righe (1440 con la qualita' alta) anche se l'uscita e' 4K:
//! la materia e' simulata a 540 o 720 righe.
//!
//! I parametri sono quelli della pagina, con gli stessi nomi e limiti; i colori vengono dalla tinta
//! del canale (luce = tinta, luce 2 e 3 = tinta + 120 e + 240 per "Mix dei tre colori").

use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// parametro: chiave, valore iniziale, minimo, massimo
pub const PARAMS: [(&str, f32, f32, f32); 39] = [
    ("speed", 1.0, 0.0, 3.0),
    ("zoom", 0.35, -1.0, 1.0),
    ("rot", 0.3, 0.0, 1.0),
    ("drift", 0.5, 0.0, 1.0),
    ("flow", 0.12, 0.0, 1.0),
    ("min", 0.0, 0.0, 5.0),
    ("max", 4.0, 2.0, 7.0),
    ("bal", 0.5, 0.0, 1.0),
    ("zone", 1.0, 0.0, 1.0),
    ("grain", 0.5, 0.0, 1.0),
    ("relief", 0.5, 0.0, 1.0),
    ("height", 0.45, 0.0, 1.5),
    ("mass", 0.5, 0.0, 1.0),
    ("angle", 180.0, 0.0, 360.0),
    ("lum", 0.55, 0.0, 1.0),
    ("vig", 0.5, 0.0, 1.0),
    ("inten", 0.4, 0.0, 1.0),
    ("tri", 0.0, 0.0, 1.0),
    // qualita' della simulazione: 0 = 540 righe (leggera), 1 = 720
    ("res", 0.0, 0.0, 1.0),
    // fase 2: particelle
    ("parts", 0.55, 0.0, 1.0),
    ("psize", 0.15, 0.0, 1.0),
    ("dep", 0.25, 0.0, 1.0),
    ("pag", 0.35, 0.0, 1.0),
    // texture della materia: 0 nessuna, 1 pietra, 2 carta, 3 tela, 4 crepe, 5 pori, 6 fibre, 7 metallo
    ("tex", 1.0, 0.0, 7.0),
    ("txa", 0.5, 0.0, 1.0),
    ("txd", 0.35, 0.0, 1.0),
    ("tsc", 1.6, 0.4, 5.0),
    ("tso", 0.5, 0.0, 1.0),
    ("tfl", 1.0, 0.0, 1.0),
    // audio (bande del motore): 0 = non reagisce. Nella pagina 0.6/0.5/0.5, qui spenti per non
    // muovere uno show che ha l'ingresso audio acceso per altro
    ("abass", 0.0, 0.0, 1.0),
    ("amid", 0.0, 0.0, 1.0),
    ("ahigh", 0.0, 0.0, 1.0),
    ("akick", 0.0, 0.0, 1.0),
    // su cosa agiscono: indice di TARGETS
    ("dbass", 1.0, 0.0, 9.0),
    ("dmid", 2.0, 0.0, 9.0),
    ("dhigh", 4.0, 0.0, 9.0),
    ("dkick", 1.0, 0.0, 9.0),
    // v8: granuli. Nella pagina gran parte da 0.4; qui da 0, cosi' i set salvati prima non cambiano
    // (i preset della Regia lo accendono)
    ("gran", 0.0, 0.0, 1.0),
    ("gsize", 0.25, 0.0, 1.0),
];
/// bersagli dell'audio, nell'ordine della pagina
#[allow(dead_code)]
pub const TARGETS: [&str; 10] = ["Nessuno", "Spinta", "Altezza rilievo", "Contrasto rilievo", "Granuli", "Particelle", "Texture", "Rotazione", "Luminosita'", "Mix colori"];
pub const INTS: [&str; 6] = ["res", "tex", "dbass", "dmid", "dhigh", "dkick"];
pub const NP: usize = PARAMS.len();
fn ix(k: &str) -> usize { PARAMS.iter().position(|p| p.0 == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params(pub [f32; NP]);

impl Default for Params {
    fn default() -> Self { Self(PARAMS.map(|p| p.1)) }
}

impl Params {
    /// solo le chiavi date, nei limiti; "reset" = tutti ai valori iniziali
    pub fn apply(&mut self, v: &Value) {
        if v.as_str() == Some("reset") { *self = Self::default(); return; }
        let Some(o) = v.as_object() else { return };
        for (k, x) in o {
            let (Some(i), Some(x)) = (PARAMS.iter().position(|p| p.0 == k), x.as_f64()) else { continue };
            let p = PARAMS[i];
            let x = (x as f32).clamp(p.2, p.3);
            self.0[i] = if INTS.contains(&p.0) { x.round() } else { x };
        }
    }
    pub fn json(&self) -> Value {
        let mut m = Map::new();
        for (i, p) in PARAMS.iter().enumerate() { m.insert(p.0.into(), json!((self.0[i] * 1000.0).round() / 1000.0)); }
        Value::Object(m)
    }
    pub fn g(&self, k: &str) -> f32 { self.0[ix(k)] }
    /// spinte dell'audio sui bersagli (la M della pagina), 0..2
    fn mods(&self, ear: &Ear) -> [f32; 10] {
        let mut m = [0f32; 10];
        for (d, a, e) in [("dbass", "abass", ear[0]), ("dmid", "amid", ear[1]), ("dhigh", "ahigh", ear[2]), ("dkick", "akick", ear[3])] {
            let (d, a) = (self.g(d) as usize, self.g(a));
            if d > 0 && d < m.len() { m[d] += e * a * if a > 0.5 { 1.0 + (a - 0.5) } else { 1.0 }; }
        }
        m.map(|x| x.min(2.0))
    }
}

/// livelli usati dalla simulazione, 0 = pieno dettaglio
const N: usize = 9;
const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const COMMON: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
// bicubica B-spline con 4 campioni bilineari (la "cub" della pagina)
fn cub(t: texture_2d<f32>, s: sampler, uu: vec2<f32>) -> vec4<f32> {
    let sz = vec2<f32>(textureDimensions(t));
    var u = uu * sz - 0.5;
    let f = fract(u);
    u -= f;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let a = w0 + w1;
    let b = w2 + w3;
    let p = (u - 0.5 + w1 / a) / sz;
    let q = (u + 1.5 + w3 / b) / sz;
    return (textureSampleLevel(t, s, p, 0.0) * a.x + textureSampleLevel(t, s, vec2<f32>(q.x, p.y), 0.0) * b.x) * a.y
         + (textureSampleLevel(t, s, vec2<f32>(p.x, q.y), 0.0) * a.x + textureSampleLevel(t, s, q, 0.0) * b.x) * b.y;
}
fn h3(pp: vec3<f32>) -> f32 {
    var p = fract(pp * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}
fn ns(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(mix(h3(i), h3(i + vec3<f32>(1.0, 0.0, 0.0)), f.x), mix(h3(i + vec3<f32>(0.0, 1.0, 0.0)), h3(i + vec3<f32>(1.0, 1.0, 0.0)), f.x), f.y),
               mix(mix(h3(i + vec3<f32>(0.0, 0.0, 1.0)), h3(i + vec3<f32>(1.0, 0.0, 1.0)), f.x), mix(h3(i + vec3<f32>(0.0, 1.0, 1.0)), h3(i + vec3<f32>(1.0, 1.0, 1.0)), f.x), f.y), f.z);
}
// campo delle zone: x = scala preferita, y = forza del rilievo
fn zone(q: vec2<f32>, t: f32) -> vec2<f32> {
    let k = q * 2.3 + vec2<f32>(ns(vec3<f32>(q * 3.0, t + 7.0)), ns(vec3<f32>(q * 3.0, t + 19.0))) * 0.9;
    let a = ns(vec3<f32>(k, t)) * 0.75 + ns(vec3<f32>(k * 2.1, t + 40.0)) * 0.25;
    let b = ns(vec3<f32>(k * 1.15 + 31.0, t * 1.2)) * 0.7 + ns(vec3<f32>(k * 2.6 + 11.0, t)) * 0.3;
    return vec2<f32>(smoothstep(0.27, 0.7, a), smoothstep(0.34, 0.66, b));
}
"#;

/// semina e piramide: una texture (t0), il campionatore, le uniform
const SH_BASE: &str = r#"
@group(0) @binding(0) var t0: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
struct U { a: vec4<f32> };
@group(0) @binding(2) var<uniform> u: U;
// a: seme, tempo, aspetto
@fragment fn fs_seed(i: VOut) -> @location(0) vec4<f32> {
    var q = fract(vec3<f32>(i.pos.xyx) * 0.1031 + u.a.x);
    q += dot(q, q.yzx + 33.33);
    let v = fract((q.x + q.y) * q.z) * 2.0 - 1.0;
    return vec4<f32>(v, v * v, zone(i.uv * vec2<f32>(u.a.z, 1.0), u.a.y));
}
@fragment fn fs_copy(i: VOut) -> @location(0) vec4<f32> { return textureSampleLevel(t0, smp, i.uv, 0.0); }
// particelle: xy posizione, z vita. a.x: seme
@fragment fn fs_pinit(i: VOut) -> @location(0) vec4<f32> {
    let k = vec3<f32>(i.pos.xy, u.a.x);
    return vec4<f32>(h3(k), h3(k + 77.7), h3(k + 151.3), 1.0);
}
// texture ripetibili, solo altezza (a.x: tipo)
fn th2(p: vec2<f32>, s: f32) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031 + s * 0.137);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn fmod2(x: vec2<f32>, y: vec2<f32>) -> vec2<f32> { return x - y * floor(x / y); }
fn tn(p: vec2<f32>, N: vec2<f32>, s: f32) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(th2(fmod2(i, N), s), th2(fmod2(i + vec2<f32>(1.0, 0.0), N), s), f.x),
               mix(th2(fmod2(i + vec2<f32>(0.0, 1.0), N), s), th2(fmod2(i + 1.0, N), s), f.x), f.y);
}
fn fb(uv: vec2<f32>, N0: vec2<f32>, s: f32) -> f32 {
    var a = 0.0;
    var w = 0.5;
    var N = N0;
    for (var i = 0; i < 6; i++) { a += w * tn(uv * N, N, s + f32(i)); N *= 2.0; w *= 0.5; }
    return a;
}
fn vo(uv: vec2<f32>, N: f32, s: f32) -> vec3<f32> {
    let p = uv * N;
    let i = floor(p);
    let f = fract(p);
    var a = 9.0;
    var b = 9.0;
    var d = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2<f32>(f32(x), f32(y));
            let c = fmod2(i + g, vec2<f32>(N));
            let l = length(g + vec2<f32>(th2(c, s), th2(c, s + 3.0)) * 0.86 + 0.07 - f);
            if (l < a) { b = a; a = l; d = th2(c, s + 6.0); } else { b = min(b, l); }
        }
    }
    return vec3<f32>(a, b, d);
}
@fragment fn fs_tile(i: VOut) -> @location(0) vec4<f32> {
    let uv = i.uv;
    let ty = u.a.x;
    var v = 0.5;
    let w = vec2<f32>(fb(uv, vec2<f32>(5.0), 20.0), fb(uv, vec2<f32>(5.0), 30.0)) - 0.5;
    if (ty > 8.5) {
        // granuli: r altezza, g tono del singolo granello
        let a = vo(uv, 128.0, 1.0);
        let r = 0.42 + 0.3 * a.z;
        let k = sqrt(max(0.0, 1.0 - a.x * a.x / (r * r))) * (0.55 + 0.45 * th2(vec2<f32>(a.z * 991.0), 3.0));
        return vec4<f32>(k, fract(a.z * 7.31), 0.0, 1.0);
    }
    if (ty < 1.5) {
        let a = fb(uv + w * 0.12, vec2<f32>(5.0), 1.0);
        let b = 1.0 - abs(2.0 * fb(uv + w * 0.2, vec2<f32>(4.0), 9.0) - 1.0);
        v = (a - 0.5) * 1.5 + 0.42 + pow(b, 5.0) * 0.4 + 0.12 * (th2(floor(uv * 1024.0), 2.0) - 0.5);
    } else if (ty < 2.5) {
        let a = fb(uv, vec2<f32>(48.0), 1.0);
        let b = fb(uv + w * 0.06, vec2<f32>(9.0, 90.0), 4.0);
        let c = fb(uv + w * 0.06, vec2<f32>(90.0, 9.0), 7.0);
        v = 0.5 + (a - 0.5) * 0.7 + (max(b, c) - 0.58) * 1.1;
    } else if (ty < 3.5) {
        let q = (uv + w * 0.006) * 64.0;
        let a = abs(sin(q.x * 3.14159));
        let b = abs(sin(q.y * 3.14159));
        let k = step(0.5, fract((floor(q.x) + floor(q.y)) * 0.5));
        v = mix(a * (0.55 + 0.45 * b), b * (0.55 + 0.45 * a), k) * 0.8 + 0.25 * (fb(uv, vec2<f32>(64.0), 2.0) - 0.5)
            + 0.12 * (tn(uv * vec2<f32>(4.0, 64.0), vec2<f32>(4.0, 64.0), 5.0) - 0.5);
    } else if (ty < 4.5) {
        let a = vo(uv + w * 0.07, 8.0, 1.0);
        let b = vo(uv + w * 0.05, 24.0, 2.0);
        v = smoothstep(0.0, 0.12, a.y - a.x) * 0.5 + smoothstep(0.0, 0.16, b.y - b.x) * 0.18 + a.z * 0.12 + fb(uv, vec2<f32>(20.0), 3.0) * 0.3 - 0.05;
    } else if (ty < 5.5) {
        let a = vo(uv + w * 0.03, 16.0, 1.0);
        let b = vo(uv + w * 0.02, 44.0, 2.0);
        v = 0.78 - 0.75 * (1.0 - smoothstep(0.1 + 0.25 * a.z, 0.2 + 0.3 * a.z, a.x)) * step(0.35, a.z)
            - 0.4 * (1.0 - smoothstep(0.15, 0.4, b.x)) * step(0.4, b.z) + (fb(uv, vec2<f32>(30.0), 3.0) - 0.5) * 0.35;
    } else if (ty < 6.5) {
        let a = fb(uv + w * vec2<f32>(0.16, 0.02), vec2<f32>(40.0, 3.0), 1.0);
        let b = fb(uv + w * vec2<f32>(0.2, 0.02), vec2<f32>(110.0, 5.0), 5.0);
        v = 0.5 + (a - 0.5) * 1.3 + (b - 0.5) * 0.8;
    } else {
        v = 0.5 + (fb(uv, vec2<f32>(2.0, 220.0), 1.0) - 0.5) * 1.3 + (fb(uv, vec2<f32>(3.0, 60.0), 4.0) - 0.5) * 0.4;
    }
    return vec4<f32>(clamp(v, 0.0, 1.0), 0.0, 0.0, 1.0);
}
@fragment fn fs_down(i: VOut) -> @location(0) vec4<f32> {
    let e = 1.0 / vec2<f32>(textureDimensions(t0));
    return (textureSampleLevel(t0, smp, i.uv + e * vec2<f32>(-1.0, -1.0), 0.0) + textureSampleLevel(t0, smp, i.uv + e * vec2<f32>(1.0, -1.0), 0.0)
          + textureSampleLevel(t0, smp, i.uv + e * vec2<f32>(-1.0, 1.0), 0.0) + textureSampleLevel(t0, smp, i.uv + e, 0.0)) * 0.25;
}
"#;

/// passo della simulazione: L0..L8 della piramide, M = l'ultimo livello (media e varianza)
fn sh_sim() -> String {
    let mut s = String::new();
    for i in 0..N { s += &format!("@group(0) @binding({i}) var L{i}: texture_2d<f32>;\n"); }
    s += &format!("@group(0) @binding({}) var M: texture_2d<f32>;\n@group(0) @binding({}) var smp: sampler;\n", N, N + 1);
    s += &format!("struct U {{ a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, w0: vec4<f32>, w1: vec4<f32> }};\n@group(0) @binding({}) var<uniform> u: U;\n", N + 2);
    s += r#"
// a: centro xy, aspetto xy | b: zoom, rotazione, flusso, dt | c: T, zn, lo, hi | d: bl, bias, rg, grana
@fragment fn fs_sim(i: VOut) -> @location(0) vec4<f32> {
    let uv = i.uv;
    let c = u.a.xy;
    let asp = u.a.zw;
    let z = u.b.x;
    let r = u.b.y;
    let fl = u.b.z;
    let dt = u.b.w;
    let T = u.c.x;
    let zn = u.c.y;
    let lo = u.c.z;
    let hi = u.c.w;
    let bl = u.d.x;
    let bias = u.d.y;
    let rg = u.d.z;
    let gn = u.d.w;
    let w = array<f32, 8>(u.w0.x, u.w0.y, u.w0.z, u.w0.w, u.w1.x, u.w1.y, u.w1.z, u.w1.w);
    var p = (uv - c) * asp;
    let C = cos(r);
    let D = sin(r);
    p = mat2x2<f32>(C, D, -D, C) * p / z;
    var uu = p / asp + c;
    let e = 1.0 / vec2<f32>(textureDimensions(L5));
    let g = vec2<f32>(cub(L5, smp, uu + vec2<f32>(e.x, 0.0)).r - cub(L5, smp, uu - vec2<f32>(e.x, 0.0)).r,
                      cub(L5, smp, uu + vec2<f32>(0.0, e.y)).r - cub(L5, smp, uu - vec2<f32>(0.0, e.y)).r);
    uu += (g * 0.6 + vec2<f32>(-g.y, g.x)) * fl / asp;
    let st = textureSampleLevel(L0, smp, uu, 0.0);
    var v = st.r;
    var b = 1e9;
    var s = 0.0;
    var d = 0.0;
    var q = 0.0;
    let Z = mix(st.ba, zone(uv * asp, T), 1.0 - exp(-rg * dt));
    let ofs = mix(0.034, -0.036, smoothstep(0.45, 0.8, Z.y)) * zn;
    let pf = mix(lo, hi, clamp(pow(Z.x, exp2(1.9 - 2.0 * bl)), 0.0, 1.0));
    let b0 = v;
"#;
    for i in 0..N - 1 {
        s += &format!(
            "    let b{n} = cub(L{n}, smp, uu).r;\n    d = b{i} - b{n};\n    q = {i}.0 - bias - pf;\n    q = w[{i}] * mix(1.0, exp(-q * q * 0.9), zn);\n    if (q > 0.004 && abs(d) < b) {{ b = abs(d); d -= ofs; s = d / (abs(d) + 0.035) * q * 1.5; }}\n",
            n = i + 1
        );
    }
    s += r#"
    let m = textureSampleLevel(M, smp, vec2<f32>(0.5), 0.0).rg;
    let sd = sqrt(max(m.y - m.x * m.x, 1e-5));
    v += (s * 1.4 - v * 0.02) * dt + (h3(vec3<f32>(i.pos.xy, fract(T * 7.3) * 311.0)) - 0.5) * gn * sqrt(dt);
    v = (v - m.x * 0.12 * min(dt, 1.0)) * mix(1.0, 0.5 / sd, 0.5 * min(dt, 1.0));
    v = clamp(v, -1.3, 1.3);
    return vec4<f32>(v, v * v, Z);
}
"#;
    s
}


/// luce e colori: L0, L1, L2, L4 della piramide, D0 lo spostamento della texture, X la texture
const SH_VIEW: &str = r#"
@group(0) @binding(0) var L0: texture_2d<f32>;
@group(0) @binding(1) var L1: texture_2d<f32>;
@group(0) @binding(2) var L2: texture_2d<f32>;
@group(0) @binding(3) var L4: texture_2d<f32>;
@group(0) @binding(4) var D0: texture_2d<f32>;
@group(0) @binding(5) var X: texture_2d<f32>;
@group(0) @binding(6) var smp: sampler;
@group(0) @binding(7) var<uniform> u: U;
@group(0) @binding(8) var smx: sampler;
@group(0) @binding(9) var Y: texture_2d<f32>;
// lt/l2/l3: i tre colori di luce | dk: ombra | a: aspetto xy, direzione della luce xy
// b: rilievo, luminosita', caduta, grana | c: ht, mass, zn, tri | d: intensita'
// gr: quantita' dei granuli, finezza, lod
// tx: tso, txa (<0 = niente texture), txd, tfl | off: posizione delle due copie | tw: pesi, finezza, lod
struct U { lt: vec4<f32>, l2: vec4<f32>, l3: vec4<f32>, dk: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>,
           tx: vec4<f32>, off: vec4<f32>, tw: vec4<f32>, gr: vec4<f32> };
fn hf(uv: vec2<f32>) -> f32 {
    let a = textureSampleLevel(L2, smp, uv, 0.0);
    let b = textureSampleLevel(L4, smp, uv, 0.0);
    return a.r * 0.5 * mix(1.0, 0.09 + a.a, u.c.z) - (b.b + b.a * 0.6 - 0.8) * u.c.y * 0.1;
}
fn cw(Z: vec2<f32>) -> vec3<f32> {
    let b = u.c.w * smoothstep(0.42, 0.58, Z.x);
    let c = u.c.w * (1.0 - b) * smoothstep(0.42, 0.58, Z.y);
    return vec3<f32>(1.0 - b - c, b, c);
}
fn cc(ww: vec3<f32>) -> vec3<f32> {
    var w = max(ww, vec3<f32>(0.0));
    w *= w;
    w /= w.x + w.y + w.z + 1e-6;
    return w.x * u.lt.rgb + w.y * u.l2.rgb + w.z * u.l3.rgb;
}
fn tone(v: f32) -> f32 { return 1.0 - pow(1.0 - clamp(v, 0.0, 1.0), 1.0 + 2.4 * u.d.x); }
// texture di fondo: due copie trasportate dalla materia che si danno il cambio
fn th(uv: vec2<f32>) -> f32 {
    let asp = u.a.xy;
    let d = textureSampleLevel(D0, smp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0) * u.tx.w;
    let a = vec2<f32>(asp.x / asp.y, 1.0) * u.tw.z;
    let x = textureSampleLevel(X, smx, (uv + d.xy) * a + u.off.xy, u.tw.w).r - 0.5;
    let y = textureSampleLevel(X, smx, (uv + d.zw) * a + u.off.zw, u.tw.w).r - 0.5;
    return (x * u.tw.x + y * u.tw.y) / sqrt(u.tw.x * u.tw.x + u.tw.y * u.tw.y);
}
// granuli: x altezza, y tono
fn gh(uv: vec2<f32>) -> vec2<f32> {
    let d = textureSampleLevel(D0, smp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
    let a = vec2<f32>(u.a.x / u.a.y, 1.0) * u.gr.y;
    let x = textureSampleLevel(Y, smx, (uv + d.xy) * a + u.off.xy, u.gr.z).rg - 0.5;
    let y = textureSampleLevel(Y, smx, (uv + d.zw) * a + u.off.zw, u.gr.z).rg - 0.5;
    return (x * u.tw.x + y * u.tw.y) / sqrt(u.tw.x * u.tw.x + u.tw.y * u.tw.y);
}
fn sh(uv: vec2<f32>) -> f32 {
    let asp = u.a.xy;
    let dir = u.a.zw;
    let rel = u.b.x;
    let ht = u.c.x;
    let mass = u.c.y;
    let zn = u.c.z;
    let e = vec2<f32>(1.0 / (720.0 * asp.x / asp.y), 1.0 / 720.0);
    let A = mix(1.0, 0.09 + cub(L2, smp, uv).a, zn);
    var a = e;
    var g = vec2<f32>(cub(L0, smp, uv + vec2<f32>(a.x, 0.0)).r - cub(L0, smp, uv - vec2<f32>(a.x, 0.0)).r,
                      cub(L0, smp, uv + vec2<f32>(0.0, a.y)).r - cub(L0, smp, uv - vec2<f32>(0.0, a.y)).r) * u.b.w;
    a = e * 2.0;
    g += vec2<f32>(cub(L1, smp, uv + vec2<f32>(a.x, 0.0)).r - cub(L1, smp, uv - vec2<f32>(a.x, 0.0)).r,
                   cub(L1, smp, uv + vec2<f32>(0.0, a.y)).r - cub(L1, smp, uv - vec2<f32>(0.0, a.y)).r) * 0.8;
    a = e * 10.0;
    let X4 = cub(L4, smp, uv + vec2<f32>(a.x, 0.0)) - cub(L4, smp, uv - vec2<f32>(a.x, 0.0));
    let Y4 = cub(L4, smp, uv + vec2<f32>(0.0, a.y)) - cub(L4, smp, uv - vec2<f32>(0.0, a.y));
    var d = -dot(g, dir) * rel * A - dot(vec2<f32>(X4.r, Y4.r), dir) * rel * 0.18 * A;
    let M = dot(vec2<f32>(X4.b + X4.a * 0.6, Y4.b + Y4.a * 0.6), dir) * mass;
    var occ = 0.0;
    if (ht > 0.0) {
        let h0 = hf(uv);
        for (var i = 1; i <= 16; i++) {
            var t = f32(i) / 16.0;
            t = t * t * 0.16;
            occ = max(occ, ((hf(uv + dir * t * vec2<f32>(asp.y / asp.x, 1.0)) - h0) * ht * 0.11 - t * 0.42) / (0.006 + t * 0.3));
        }
        d -= max(0.0, cub(L2, smp, uv).r * -0.5 + cub(L4, smp, uv).r * 0.3 - 0.05) * ht * 0.5 * A;
    }
    var al = 1.0;
    let txa = u.tx.y;
    let txd = u.tx.z;
    if (txa + txd > 0.0 && txa >= 0.0) {
        let k = mix(1.0, 1.0 - smoothstep(0.2, 0.85, cub(L2, smp, uv).a), u.tx.x);
        let x = vec2<f32>(1.1 / (720.0 * asp.x / asp.y), 1.1 / 720.0);
        let G = vec2<f32>(th(uv + vec2<f32>(x.x, 0.0)) - th(uv - vec2<f32>(x.x, 0.0)), th(uv + vec2<f32>(0.0, x.y)) - th(uv - vec2<f32>(0.0, x.y)));
        d -= dot(G, dir) * txa * k * 6.5;
        al = max(0.0, 1.0 + th(uv) * txd * 2.6 * k);
    }
    if (u.gr.x > 0.0) {
        let x = vec2<f32>(0.8 / (720.0 * asp.x / asp.y), 0.8 / 720.0);
        let G = vec2<f32>(gh(uv + vec2<f32>(x.x, 0.0)).x - gh(uv - vec2<f32>(x.x, 0.0)).x, gh(uv + vec2<f32>(0.0, x.y)).x - gh(uv - vec2<f32>(0.0, x.y)).x);
        let t = gh(uv);
        d -= dot(G, dir) * u.gr.x * 2.6;
        al *= max(0.0, 1.0 + u.gr.x * (t.y * 1.1 + t.x * 0.7));
    }
    d += M;
    d = select(d * 1.15, 0.5 * d / (1.0 + d), d > 0.0);
    let q = dot((uv - 0.5) * asp / asp.y, dir);
    return u.b.y * (1.0 + q * u.b.z * 0.8) * max(0.0, 1.0 + d) * (1.0 - 0.93 * smoothstep(0.0, 1.0, occ)) * al;
}
@fragment fn fs_view(i: VOut) -> @location(0) vec4<f32> {
    let ht = u.c.x;
    var uv = i.uv;
    for (var k = 0; k < 5; k++) { uv = 0.5 + (i.uv - 0.5) / (1.0 + hf(uv) * ht * 0.16); }
    var v = clamp(sh(uv), 0.0, 1.0);
    v = v * v * (3.0 - 2.0 * v) * 0.55 + v * 0.45;
    let c = mix(u.dk.rgb, cc(cw(cub(L2, smp, uv).ba)), tone(v));
    // alfa = luce: le particelle ci prendono il tono
    return vec4<f32>(c, v);
}
"#;

/// spostamento accumulato delle due copie della texture (D0 prima, L5 la materia)
const SH_DISP: &str = r#"
@group(0) @binding(0) var D0: texture_2d<f32>;
@group(0) @binding(1) var L5: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
// a: centro xy, aspetto xy | b: zoom, rotazione, flusso | c: tieni xy
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
@fragment fn fs_disp(i: VOut) -> @location(0) vec4<f32> {
    let uv = i.uv;
    let c = u.a.xy;
    let asp = u.a.zw;
    var p = (uv - c) * asp;
    let C = cos(u.b.y);
    let D = sin(u.b.y);
    p = mat2x2<f32>(C, D, -D, C) * p / u.b.x;
    var uu = p / asp + c;
    let e = 1.0 / vec2<f32>(textureDimensions(L5));
    let g = vec2<f32>(cub(L5, smp, uu + vec2<f32>(e.x, 0.0)).r - cub(L5, smp, uu - vec2<f32>(e.x, 0.0)).r,
                      cub(L5, smp, uu + vec2<f32>(0.0, e.y)).r - cub(L5, smp, uu - vec2<f32>(0.0, e.y)).r);
    uu += (g * 0.6 + vec2<f32>(-g.y, g.x)) * u.b.z / asp;
    let m = uu - uv;
    return (vec4<f32>(m, m) + textureSampleLevel(D0, smp, clamp(uu, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0)) * u.c.xxyy;
}
"#;

/// particelle: P posizioni (texture a 32 bit, lette col textureLoad), L2 e L5 la materia
const SH_PART: &str = r#"
@group(0) @binding(0) var P: texture_2d<f32>;
@group(0) @binding(1) var L2: texture_2d<f32>;
@group(0) @binding(2) var L5: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
// a: centro xy, aspetto xy | b: zoom, rotazione, flusso, dt | c: T, agitazione, scivolamento
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32> };
@group(0) @binding(4) var<uniform> u: U;
@fragment fn fs_part(i: VOut) -> @location(0) vec4<f32> {
    var a = textureLoad(P, vec2<i32>(i.pos.xy), 0);
    var uu = a.xy;
    let c = u.a.xy;
    let asp = u.a.zw;
    let dt = u.b.w;
    let T = u.c.x;
    let ag = u.c.y;
    let e = 1.0 / vec2<f32>(textureDimensions(L5));
    let f = 1.5 / vec2<f32>(textureDimensions(L2));
    let g = vec2<f32>(textureSampleLevel(L5, smp, uu + vec2<f32>(e.x, 0.0), 0.0).r - textureSampleLevel(L5, smp, uu - vec2<f32>(e.x, 0.0), 0.0).r,
                      textureSampleLevel(L5, smp, uu + vec2<f32>(0.0, e.y), 0.0).r - textureSampleLevel(L5, smp, uu - vec2<f32>(0.0, e.y), 0.0).r);
    let G = vec2<f32>(textureSampleLevel(L2, smp, uu + vec2<f32>(f.x, 0.0), 0.0).r - textureSampleLevel(L2, smp, uu - vec2<f32>(f.x, 0.0), 0.0).r,
                      textureSampleLevel(L2, smp, uu + vec2<f32>(0.0, f.y), 0.0).r - textureSampleLevel(L2, smp, uu - vec2<f32>(0.0, f.y), 0.0).r);
    let k = vec3<f32>(i.pos.xy, fract(T * 3.7) * 411.0);
    uu -= (g * 0.6 + vec2<f32>(-g.y, g.x)) * u.b.z / asp;
    var p = (uu - c) * asp;
    let C = cos(u.b.y);
    let D = sin(u.b.y);
    p = mat2x2<f32>(C, -D, D, C) * p * u.b.x;
    // scivolano verso i solchi, piu' un soffio turbolento
    p -= G * 0.0022 * u.c.z * dt;
    let q = p * 5.0;
    p += (vec2<f32>(ns(vec3<f32>(q, T * 2.0)), ns(vec3<f32>(q + 37.0, T * 2.0))) - 0.5) * 0.006 * ag * dt
       + (vec2<f32>(h3(k), h3(k + 9.0)) - 0.5) * 0.0035 * ag * sqrt(dt);
    uu = p / asp + c;
    a.z -= dt * 0.0035;
    if (a.z < 0.0 || any(abs(uu - 0.5) > vec2<f32>(0.53))) {
        uu = vec2<f32>(h3(k + 21.0), h3(k + 43.0));
        a.z = 0.4 + 0.6 * h3(k + 65.0);
    }
    return vec4<f32>(uu, a.z, 1.0);
}
"#;

/// particelle, conti prima del disegno (24/12): posizione sullo schermo, alfa, tono e colore, una
/// volta per particella. Prima li rifaceva ogni vertice (4 angoli per 2 passate) leggendo a caso
/// quattro texture: da soli erano due terzi del fotogramma. L'immagine e' la stessa
const SH_PREP: &str = r#"
@group(0) @binding(0) var P: texture_2d<f32>;
@group(0) @binding(1) var V: texture_2d<f32>;
@group(0) @binding(2) var L2: texture_2d<f32>;
@group(0) @binding(3) var L4: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;
// lt/l2/l3 colori, dk ombra | a: direzione xy, aspetto xy | b: lato (px), ombra (0/1), alzata, ht
// c: mass, zn, tri, intensita' | d: misura dell'uscita in px
struct U { lt: vec4<f32>, l2: vec4<f32>, l3: vec4<f32>, dk: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32> };
@group(0) @binding(5) var<uniform> u: U;
fn hf(uv: vec2<f32>) -> f32 {
    let a = textureSampleLevel(L2, smp, uv, 0.0);
    let b = textureSampleLevel(L4, smp, uv, 0.0);
    return a.r * 0.5 * mix(1.0, 0.09 + a.a, u.c.y) - (b.b + b.a * 0.6 - 0.8) * u.c.x * 0.1;
}
fn cw(Z: vec2<f32>) -> vec3<f32> {
    let b = u.c.z * smoothstep(0.42, 0.58, Z.x);
    let c = u.c.z * (1.0 - b) * smoothstep(0.42, 0.58, Z.y);
    return vec3<f32>(1.0 - b - c, b, c);
}
fn cc(ww: vec3<f32>) -> vec3<f32> {
    var w = max(ww, vec3<f32>(0.0));
    w *= w;
    w /= w.x + w.y + w.z + 1e-6;
    return w.x * u.lt.rgb + w.y * u.l2.rgb + w.z * u.l3.rgb;
}
fn tone(v: f32) -> f32 { return 1.0 - pow(1.0 - clamp(v, 0.0, 1.0), 1.0 + 2.4 * u.c.w); }
struct POut { @location(0) a: vec4<f32>, @location(1) q: vec4<f32> };
@fragment fn fs_prep(i: VOut) -> POut {
    let px = vec2<i32>(i.pos.xy);
    let a = textureLoad(P, px, 0);
    let h = fract(f32(px.y * 512 + px.x) * 0.61803);
    let uv = 0.5 + (a.xy - 0.5) * (1.0 + hf(a.xy) * u.b.w * 0.16);
    let v = tone(textureSampleLevel(V, smp, uv, 0.0).a * 1.35 + 0.05 + 0.14 * h);
    let al = smoothstep(0.0, 0.12, a.z) * (1.0 - smoothstep(0.9, 1.0, a.z)) * (0.55 + 0.45 * h);
    var o: POut;
    o.a = vec4<f32>(uv, al, v);
    o.q = vec4<f32>(cc(cw(textureSampleLevel(L2, smp, a.xy, 0.0).ba)), 1.0);
    return o;
}
"#;

/// disegno delle particelle: un quadratino per particella (istanze), prima l'ombra poi il punto
const SH_DOTS: &str = r#"
@group(0) @binding(0) var A: texture_2d<f32>;
@group(0) @binding(1) var Q: texture_2d<f32>;
// come in SH_PREP
struct U { lt: vec4<f32>, l2: vec4<f32>, l3: vec4<f32>, dk: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32> };
@group(0) @binding(2) var<uniform> u: U;
struct DOut { @builtin(position) pos: vec4<f32>, @location(0) pc: vec2<f32>, @location(1) q: vec3<f32>, @location(2) al: f32, @location(3) v: f32 };
@vertex fn vs_dot(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> DOut {
    let px = vec2<i32>(i32(ii & 511u), i32(ii >> 9u));
    let a = textureLoad(A, px, 0);
    let fi = f32(ii);
    let h = fract(fi * 0.61803);
    let big = pow(fract(fi * 0.7548), 6.0);
    let shd = u.b.y;
    let asp = u.a.zw;
    var uv = a.xy;
    if (shd > 0.5) { uv -= u.a.xy * (0.6 + 2.2 * big) * u.b.z * vec2<f32>(asp.y / asp.x, 1.0); }
    var o: DOut;
    o.v = a.w;
    o.al = a.z;
    o.q = textureLoad(Q, px, 0).rgb;
    let sz = max(1.0, u.b.x * (0.6 + 0.6 * h + 2.2 * big) + select(0.0, 0.6, shd > 0.5));
    // quadratino a striscia di triangoli: 4 vertici per particella
    let cn = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    o.pc = cn;
    let off = (cn - 0.5) * sz * 2.0 / u.d.xy;
    o.pos = vec4<f32>(uv.x * 2.0 - 1.0 + off.x, 1.0 - uv.y * 2.0 - off.y, 0.0, 1.0);
    return o;
}
@fragment fn fs_dot(i: DOut) -> @location(0) vec4<f32> {
    let d = length(i.pc - 0.5) * 2.0;
    let a = i.al * (1.0 - smoothstep(0.55, 1.0, d));
    if (u.b.y > 0.5) { return vec4<f32>(u.dk.rgb, a * 0.65); }
    return vec4<f32>(mix(u.dk.rgb, i.q, i.v), a);
}
"#;

const NPART: u32 = 512;
const TXS: u32 = 1024;
const TXMIPS: u32 = 11;

struct Tx {
    view: wgpu::TextureView,
    tex: wgpu::Texture,
}

fn mk(device: &wgpu::Device, w: u32, h: u32, fmt: wgpu::TextureFormat) -> Tx { mk_mip(device, w, h, fmt, 1) }

fn mk_mip(device: &wgpu::Device, w: u32, h: u32, fmt: wgpu::TextureFormat, mips: u32) -> Tx {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tessuto"),
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    Tx { view: tex.create_view(&Default::default()), tex }
}

impl Tx {
    fn mip(&self, k: u32) -> wgpu::TextureView {
        self.tex.create_view(&wgpu::TextureViewDescriptor { base_mip_level: k, mip_level_count: Some(1), ..Default::default() })
    }
}

/// stato di un canale: piramide, texture d'appoggio, uscita, movimento, texture e particelle
struct Ch {
    sim: (u32, u32),
    out_res: (u32, u32),
    pyr: Vec<Tx>,
    back: Tx,
    out: Tx,
    /// la luce prima delle particelle (alfa = luce), solo se ci sono particelle
    vt: Option<Tx>,
    t: f64,
    ctr: [f32; 2],
    last: f32,
    warm: u32,
    rnd: u32,
    /// texture della materia: tipo pronto, spostamento (2, a ping-pong), fase e posizioni delle copie
    ty: f32,
    tx: Option<Tx>,
    disp: Option<[Tx; 2]>,
    ph: f64,
    off: [f32; 4],
    parts: Option<[Tx; 2]>,
    /// particelle pronte da disegnare: posizione, alfa e tono; colore
    prep: Option<[Tx; 2]>,
}

impl Ch {
    fn rnd(&mut self) -> f32 {
        self.rnd ^= self.rnd << 13;
        self.rnd ^= self.rnd >> 17;
        self.rnd ^= self.rnd << 5;
        self.rnd as f32 / u32::MAX as f32
    }
}

/// voci di un bind group: texture (filtrabile o no), campionatore, uniform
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
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("tessuto"), entries: &e })
}

/// misura a cui un generatore disegna la luce: quella dell'uscita, ma il lato corto non oltre `max`
/// (il canale poi la ingrandisce). A 4K la luce per pixel dimezzava i fotogrammi sulla 780M
pub fn light_res((w, h): (u32, u32), max: u32) -> (u32, u32) {
    let s = w.min(h);
    if s <= max { return (w, h); }
    let k = max as f64 / s as f64;
    ((w as f64 * k).round() as u32, (h as f64 * k).round() as u32)
}

fn wob(t: f64, k: f64) -> f64 { (t * 0.31 + k).sin() * 0.6 + (t * 0.173 + k * 2.3).sin() * 0.4 }

fn hsl(h: f32, s: f32, l: f32) -> [f32; 3] {
    let hh = (h / 360.0).rem_euclid(1.0);
    let a = s * l.min(1.0 - l);
    let f = |n: f32| { let k = (n + hh * 12.0) % 12.0; l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0) };
    [f(0.0), f(8.0), f(4.0)]
}

/// risorsa di un bind group
enum R<'a> {
    V(&'a wgpu::TextureView),
    S(&'a wgpu::Sampler),
    U(usize),
}

pub struct Gpu {
    base_bgl: wgpu::BindGroupLayout,
    sim_bgl: wgpu::BindGroupLayout,
    view_bgl: wgpu::BindGroupLayout,
    disp_bgl: wgpu::BindGroupLayout,
    part_bgl: wgpu::BindGroupLayout,
    dots_bgl: wgpu::BindGroupLayout,
    p_seed: wgpu::RenderPipeline,
    p_down: wgpu::RenderPipeline,
    p_copy16: wgpu::RenderPipeline,
    p_copy8: wgpu::RenderPipeline,
    p_tile: wgpu::RenderPipeline,
    p_pinit: wgpu::RenderPipeline,
    p_sim: wgpu::RenderPipeline,
    p_view: wgpu::RenderPipeline,
    p_disp: wgpu::RenderPipeline,
    p_part: wgpu::RenderPipeline,
    p_dots: wgpu::RenderPipeline,
    prep_bgl: wgpu::BindGroupLayout,
    p_prep: wgpu::RenderPipeline,
    smp: wgpu::Sampler,
    smx: wgpu::Sampler,
    /// texture dei granuli, una per tutti i canali
    grains: Option<Tx>,
    ubufs: Vec<wgpu::Buffer>,
    upos: usize,
    chans: HashMap<usize, Ch>,
}

/// audio di adesso per il Tessuto: bassi, medi, alti, colpo (0..1, gia' con l'inviluppo del motore)
pub type Ear = [f32; 4];

impl Gpu {
    pub fn new(device: &wgpu::Device, out_fmt: wgpu::TextureFormat) -> Self {
        let f = wgpu::ShaderStages::FRAGMENT;
        let base_bgl = layout(device, &[B::T, B::S, B::U], f);
        let mut sim: Vec<B> = vec![B::T; N + 1];
        sim.extend([B::S, B::U]);
        let sim_bgl = layout(device, &sim, f);
        let view_bgl = layout(device, &[B::T, B::T, B::T, B::T, B::T, B::T, B::S, B::U, B::S, B::T], f);
        let disp_bgl = layout(device, &[B::T, B::T, B::S, B::U], f);
        let part_bgl = layout(device, &[B::Tn, B::T, B::T, B::S, B::U], f);
        let prep_bgl = layout(device, &[B::Tn, B::T, B::T, B::T, B::S, B::U], f);
        let dots_bgl = layout(device, &[B::Tn, B::Tn, B::U], wgpu::ShaderStages::VERTEX_FRAGMENT);
        let pipe = |bgl: &wgpu::BindGroupLayout, src: &str, vs: &str, fs: &str, fmt: &[wgpu::TextureFormat], blend: bool| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(fs), source: wgpu::ShaderSource::Wgsl(format!("{COMMON}{src}").into()) });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(bgl)], ..Default::default() });
            let targets: Vec<_> = fmt.iter().map(|f| Some(wgpu::ColorTargetState { format: *f, blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })).collect();
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &targets }),
                primitive: wgpu::PrimitiveState { topology: if blend { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList }, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let p32 = wgpu::TextureFormat::Rgba32Float;
        let o8 = wgpu::TextureFormat::Rgba8Unorm;
        let p_seed = pipe(&base_bgl, SH_BASE, "vs_full", "fs_seed", &[FMT], false);
        let p_down = pipe(&base_bgl, SH_BASE, "vs_full", "fs_down", &[FMT], false);
        let p_copy16 = pipe(&base_bgl, SH_BASE, "vs_full", "fs_copy", &[FMT], false);
        let p_copy8 = pipe(&base_bgl, SH_BASE, "vs_full", "fs_copy", &[out_fmt], false);
        let p_tile = pipe(&base_bgl, SH_BASE, "vs_full", "fs_tile", &[FMT], false);
        let p_pinit = pipe(&base_bgl, SH_BASE, "vs_full", "fs_pinit", &[p32], false);
        let p_sim = pipe(&sim_bgl, &sh_sim(), "vs_full", "fs_sim", &[FMT], false);
        let p_view = pipe(&view_bgl, SH_VIEW, "vs_full", "fs_view", &[o8], false);
        let p_disp = pipe(&disp_bgl, SH_DISP, "vs_full", "fs_disp", &[FMT], false);
        let p_part = pipe(&part_bgl, SH_PART, "vs_full", "fs_part", &[p32], false);
        let p_prep = pipe(&prep_bgl, SH_PREP, "vs_full", "fs_prep", &[p32, FMT], false);
        let p_dots = pipe(&dots_bgl, SH_DOTS, "vs_dot", "fs_dot", &[out_fmt], true);
        let mr = wgpu::AddressMode::MirrorRepeat;
        let lin = wgpu::FilterMode::Linear;
        let smp = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: mr, address_mode_v: mr, mag_filter: lin, min_filter: lin, ..Default::default() });
        let rp = wgpu::AddressMode::Repeat;
        let smx = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: rp, address_mode_v: rp, mag_filter: lin, min_filter: lin, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        Self {
            base_bgl, sim_bgl, view_bgl, disp_bgl, part_bgl, dots_bgl, p_seed, p_down, p_copy16, p_copy8, p_tile, p_pinit, p_sim, p_view, p_disp, p_part, p_dots, prep_bgl, p_prep,
            smp, smx, grains: None, ubufs: Vec::new(), upos: 0, chans: HashMap::new(),
        }
    }

    /// a ogni frame, prima dei canali: le uniform si riusano
    pub fn begin(&mut self) { self.upos = 0; }

    fn ubuf(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[f32]) -> usize {
        if self.upos >= self.ubufs.len() {
            self.ubufs.push(device.create_buffer(&wgpu::BufferDescriptor { label: Some("tessuto"), size: 256, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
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
            label: Some("tessuto"),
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

    fn clear(enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let _ = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tessuto"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
    }

    fn pyramid(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize) {
        let u = self.ubuf(device, queue, &[0.0; 4]);
        let n = self.chans[&ch].pyr.len();
        for i in 1..n {
            let c = &self.chans[&ch];
            let bg = self.bind(device, &self.base_bgl, &[R::V(&c.pyr[i - 1].view), R::S(&self.smp), R::U(u)]);
            Self::pass(enc, &c.pyr[i].view, &self.p_down, &bg);
        }
    }

    /// texture ripetibile del tipo dato (9 = granuli), con le mipmap; `any`: una texture qualsiasi
    fn tile(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, tx: &Tx, any: &wgpu::TextureView, ty: f32) {
        let u = self.ubuf(device, queue, &[ty, 0.0, 0.0, 0.0]);
        let m0 = tx.mip(0);
        let bg = self.bind(device, &self.base_bgl, &[R::V(any), R::S(&self.smp), R::U(u)]);
        Self::pass(enc, &m0, &self.p_tile, &bg);
        let mut prev = m0;
        for k in 1..TXMIPS {
            let m = tx.mip(k);
            let bg = self.bind(device, &self.base_bgl, &[R::V(&prev), R::S(&self.smp), R::U(u)]);
            Self::pass(enc, &m, &self.p_copy16, &bg);
            prev = m;
        }
    }

    /// un passo della simulazione (dt in frame a 60 al secondo, come la pagina)
    #[allow(clippy::too_many_arguments)]
    fn step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Params, ear: &Ear, dt: f32) {
        let md = p.mods(ear);
        let kick = 1.0 + md[1] * 2.6;
        let c = self.chans.get_mut(&ch).unwrap();
        c.t += dt as f64 / 60.0;
        let t = c.t;
        let (w, h) = c.sim;
        let asp = [w as f32 / h as f32, 1.0];
        let bias = ((w.min(h) as f32) / 720.0).log2();
        let drift = p.g("drift") as f64;
        let tg = [0.5 + wob(t, 1.0) * 0.33 * drift, 0.5 + wob(t * 1.13, 5.0) * 0.33 * drift];
        for i in 0..2 { c.ctr[i] += (tg[i] as f32 - c.ctr[i]) * (0.05 * dt).min(1.0); }
        let (mn, mx, bal) = (p.g("min"), p.g("max"), p.g("bal"));
        let lo = mn.min(mx - 0.5);
        let mut wv = [0f32; 8];
        for (i, wi) in wv.iter_mut().enumerate() {
            let l = i as f32 - bias;
            let on = (l - lo + 1.0).clamp(0.0, 1.0) * (mx - l + 0.5).clamp(0.0, 1.0);
            let mut a = 0.012 + 0.0085 * l.max(0.0) * (0.3 + 1.4 * bal) + 0.02 * (1.0 - bal) * if l < 2.5 { 1.0 } else { 0.0 };
            if l < 2.0 { a *= 1.0 + md[4] * 1.6; }
            *wi = on * a;
        }
        let z = (p.g("zoom") * 0.02 * dt * kick).exp();
        let rr = wob(t * 0.7, 9.0) as f32 * p.g("rot") * 0.014 * dt * kick + md[7] * 0.03 * dt;
        let fl = p.g("flow") * 0.012 * dt * kick;
        let ctr = c.ctr;
        let data = [
            ctr[0], ctr[1], asp[0], asp[1],
            z, rr, fl, dt * (1.0 + md[1] * 0.5),
            (t * 0.35) as f32, p.g("zone"), lo, mx,
            bal, -bias, 0.012, p.g("grain") * 0.24 * (1.0 + md[4] * 1.4),
            wv[0], wv[1], wv[2], wv[3], wv[4], wv[5], wv[6], wv[7],
        ];
        let u = self.ubuf(device, queue, &data);
        {
            let c = &self.chans[&ch];
            let mut res: Vec<R> = c.pyr.iter().take(N).map(|x| R::V(&x.view)).collect();
            res.push(R::V(&c.pyr.last().unwrap().view));
            res.push(R::S(&self.smp));
            res.push(R::U(u));
            let bg = self.bind(device, &self.sim_bgl, &res);
            Self::pass(enc, &c.back.view, &self.p_sim, &bg);
        }
        let c = self.chans.get_mut(&ch).unwrap();
        std::mem::swap(&mut c.pyr[0], &mut c.back);
        self.pyramid(device, queue, enc, ch);
        // texture della materia: lo spostamento accumulato delle due copie (ognuna riparte da zero
        // a turno, quando il suo peso e' a zero)
        if p.g("tex") >= 0.5 || p.g("gran") > 0.0 {
            let c = self.chans.get_mut(&ch).unwrap();
            if c.disp.is_none() {
                let (dw, dh) = ((c.sim.0 >> 2).max(1), (c.sim.1 >> 2).max(1));
                let d = [mk(device, dw, dh, FMT), mk(device, dw, dh, FMT)];
                Self::clear(enc, &d[0].view);
                Self::clear(enc, &d[1].view);
                c.disp = Some(d);
            }
            let o = c.ph;
            c.ph += dt as f64 / 110.0;
            let ra = c.ph.floor() > o.floor();
            let rb = (c.ph + 0.5).floor() > (o + 0.5).floor();
            if ra { c.off[0] = c.rnd(); c.off[1] = c.rnd(); }
            if rb { c.off[2] = c.rnd(); c.off[3] = c.rnd(); }
            let u = self.ubuf(device, queue, &[ctr[0], ctr[1], asp[0], asp[1], z, rr, fl, 0.0, if ra { 0.0 } else { 1.0 }, if rb { 0.0 } else { 1.0 }, 0.0, 0.0]);
            let c = &self.chans[&ch];
            let d = c.disp.as_ref().unwrap();
            let bg = self.bind(device, &self.disp_bgl, &[R::V(&d[0].view), R::V(&c.pyr[5].view), R::S(&self.smp), R::U(u)]);
            Self::pass(enc, &d[1].view, &self.p_disp, &bg);
            self.chans.get_mut(&ch).unwrap().disp.as_mut().unwrap().swap(0, 1);
        }
        // particelle
        if p.g("parts") > 0.0 {
            if self.chans[&ch].parts.is_none() {
                let pp = [mk(device, NPART, NPART, wgpu::TextureFormat::Rgba32Float), mk(device, NPART, NPART, wgpu::TextureFormat::Rgba32Float)];
                let seed = self.chans.get_mut(&ch).unwrap().rnd() * 99.0;
                let u = self.ubuf(device, queue, &[seed, 0.0, 0.0, 0.0]);
                let c = &self.chans[&ch];
                let bg = self.bind(device, &self.base_bgl, &[R::V(&c.pyr[0].view), R::S(&self.smp), R::U(u)]);
                Self::pass(enc, &pp[0].view, &self.p_pinit, &bg);
                self.chans.get_mut(&ch).unwrap().parts = Some(pp);
            }
            let ag = p.g("pag") * (1.0 + md[5] * 7.0) + md[5] * 0.5;
            let u = self.ubuf(device, queue, &[ctr[0], ctr[1], asp[0], asp[1], z, rr, fl, dt, (t % 500.0) as f32, ag, p.g("dep"), 0.0]);
            let c = &self.chans[&ch];
            let pp = c.parts.as_ref().unwrap();
            let bg = self.bind(device, &self.part_bgl, &[R::V(&pp[0].view), R::V(&c.pyr[2].view), R::V(&c.pyr[5].view), R::S(&self.smp), R::U(u)]);
            Self::pass(enc, &pp[1].view, &self.p_part, &bg);
            self.chans.get_mut(&ch).unwrap().parts.as_mut().unwrap().swap(0, 1);
        }
    }

    /// prepara il frame del canale nella sua texture di uscita (risoluzione di uscita)
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Params, ear: &Ear, t: f32, hue: f32, out_res: (u32, u32), pv: bool) {
        let out_res = light_res(out_res, if p.g("res") > 0.5 { 1440 } else { 1080 });
        let (ow, oh) = out_res;
        let q = if p.g("res") > 0.5 { 720.0 } else { 540.0 };
        let s = q / ow.min(oh) as f32;
        let lim = (2.4 * q / (ow.max(oh) as f32 * s)).min(1.0);
        let sim = (((ow as f32) * s * lim).round().max(2.0) as u32, ((oh as f32) * s * lim).round().max(2.0) as u32);
        let fresh = self.chans.get(&ch).is_none_or(|c| c.sim != sim);
        if fresh {
            let mut pyr = Vec::new();
            let (mut x, mut y) = sim;
            loop {
                pyr.push(mk(device, x, y, FMT));
                if x == 1 && y == 1 && pyr.len() >= N { break; }
                x = (x >> 1).max(1);
                y = (y >> 1).max(1);
            }
            self.chans.remove(&ch);
            let mut c = Ch {
                sim,
                out_res,
                back: mk(device, sim.0, sim.1, FMT),
                out: mk(device, ow, oh, wgpu::TextureFormat::Rgba8Unorm),
                vt: None,
                pyr,
                t: 0.0,
                ctr: [0.5, 0.5],
                last: t,
                warm: 120,
                rnd: 0x9E37_79B9 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ (t.to_bits()),
                ty: -1.0,
                tx: None,
                disp: None,
                ph: 0.0,
                off: [0.1, 0.7, 0.4, 0.2],
                parts: None,
                prep: None,
            };
            c.t = c.rnd() as f64 * 1000.0;
            let seed = c.rnd();
            let tt = c.t as f32 * 0.35;
            self.chans.insert(ch, c);
            let u = self.ubuf(device, queue, &[seed, tt, sim.0 as f32 / sim.1 as f32, 0.0]);
            let c = &self.chans[&ch];
            let bg = self.bind(device, &self.base_bgl, &[R::V(&c.back.view), R::S(&self.smp), R::U(u)]);
            Self::pass(enc, &c.pyr[0].view, &self.p_seed, &bg);
            self.pyramid(device, queue, enc, ch);
        }
        if self.chans[&ch].out_res != out_res {
            let c = self.chans.get_mut(&ch).unwrap();
            c.out = mk(device, ow, oh, wgpu::TextureFormat::Rgba8Unorm);
            c.vt = None;
            c.out_res = out_res;
        }
        let ty = p.g("tex");
        let any = self.chans[&ch].pyr[0].view.clone();
        // solo quando il tipo cambia
        if ty >= 0.5 && self.chans[&ch].ty != ty {
            let tx = self.chans.get_mut(&ch).unwrap().tx.take().unwrap_or_else(|| mk_mip(device, TXS, TXS, FMT, TXMIPS));
            self.tile(device, queue, enc, &tx, &any, ty);
            let c = self.chans.get_mut(&ch).unwrap();
            c.tx = Some(tx);
            c.ty = ty;
        }
        if p.g("gran") > 0.0 && self.grains.is_none() {
            let tx = mk_mip(device, TXS, TXS, FMT, TXMIPS);
            self.tile(device, queue, enc, &tx, &any, 9.0);
            self.grains = Some(tx);
        }
        if ty < 0.5 && p.g("gran") <= 0.0 { self.chans.get_mut(&ch).unwrap().disp = None; }
        if p.g("parts") <= 0.0 { self.chans.get_mut(&ch).unwrap().parts = None; self.chans.get_mut(&ch).unwrap().prep = None; }
        // tempo del canale in frame a 60 al secondo; i primi frame fanno la semina (120 passi da 1.5,
        // come la pagina) in pezzi da 6: a pezzi da 20 il programma perdeva fotogrammi (27/12); da 2 se si vede solo in anteprima
        let c = self.chans.get_mut(&ch).unwrap();
        let dt = ((t - c.last) * 60.0).clamp(0.0, 3.0);
        c.last = t;
        if c.warm > 0 {
            let k = c.warm.min(if pv { 2 } else { 6 });
            c.warm -= k;
            for _ in 0..k { self.step(device, queue, enc, ch, p, &[0.0; 4], 1.5); }
        }
        let d = dt * p.g("speed");
        if d > 0.001 {
            let n = (d / 1.6).ceil() as u32;
            for _ in 0..n { self.step(device, queue, enc, ch, p, ear, d / n as f32); }
        }
        self.view(device, queue, enc, ch, p, ear, hue);
    }

    #[allow(clippy::too_many_arguments)]
    fn view(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Params, ear: &Ear, hue: f32) {
        let md = p.mods(ear);
        let (ow, oh) = self.chans[&ch].out_res;
        let a = p.g("angle").to_radians();
        let (lt, l2, l3) = (hsl(hue, 1.0, 0.5), hsl(hue + 120.0, 1.0, 0.5), hsl(hue + 240.0, 1.0, 0.5));
        let ht = p.g("height") * (1.0 + md[2]) + md[2] * 0.35;
        let c = &self.chans[&ch];
        let tex_on = p.g("tex") >= 0.5 && c.disp.is_some() && c.tx.is_some();
        let ph = c.ph;
        let tw = [1.0 - (2.0 * ph.rem_euclid(1.0) - 1.0).abs() as f32 + 1e-3, 1.0 - (2.0 * (ph + 0.5).rem_euclid(1.0) - 1.0).abs() as f32 + 1e-3];
        let tsc = p.g("tsc");
        let lod = (TXS as f32 * tsc / oh as f32).log2().max(0.0);
        let off = c.off;
        let tri = (p.g("tri") + md[9]).min(1.0);
        let grn = if c.disp.is_some() && self.grains.is_some() { p.g("gran") * (1.0 + md[4] * 1.6) } else { 0.0 };
        let gsc = 720.0 / (128.0 * (1.8 + p.g("gsize") * p.g("gsize") * 14.0));
        let n = if c.parts.is_some() { (p.g("parts") * p.g("parts") * (NPART * NPART) as f32).round() as u32 } else { 0 };
        let data = [
            lt[0], lt[1], lt[2], 0.0,
            l2[0], l2[1], l2[2], 0.0,
            l3[0], l3[1], l3[2], 0.0,
            0.0, 0.0, 0.0, 0.0,
            ow as f32 / oh as f32, 1.0, a.cos(), a.sin(),
            p.g("relief") * 5.4 * (1.0 + md[3] * 1.4), (0.1 + p.g("lum") * 0.8) * (1.0 + md[8] * 0.7), p.g("vig"), 0.8 + md[4] * 1.2,
            ht, p.g("mass") * 15.0, p.g("zone"), tri,
            p.g("inten"), 0.0, 0.0, 0.0,
            p.g("tso"), if tex_on { p.g("txa") * (1.0 + md[6] * 2.2) } else { -1.0 }, (p.g("txd") * (1.0 + md[6] * 1.5)).min(1.4), if tex_on { p.g("tfl") } else { 0.0 },
            off[0], off[1], off[2], off[3],
            tw[0], tw[1], tsc, lod,
            grn, gsc, (TXS as f32 * gsc / oh as f32).log2().max(0.0), 0.0,
        ];
        let u = self.ubuf(device, queue, &data);
        if n > 0 && self.chans[&ch].vt.is_none() {
            self.chans.get_mut(&ch).unwrap().vt = Some(mk(device, ow, oh, wgpu::TextureFormat::Rgba8Unorm));
        }
        let c = &self.chans[&ch];
        let d0 = c.disp.as_ref().map(|d| &d[0].view).unwrap_or(&c.pyr[0].view);
        let x = c.tx.as_ref().map(|t| &t.view).unwrap_or(&c.pyr[0].view);
        let y = self.grains.as_ref().map(|t| &t.view).unwrap_or(&c.pyr[0].view);
        let bg = self.bind(device, &self.view_bgl, &[R::V(&c.pyr[0].view), R::V(&c.pyr[1].view), R::V(&c.pyr[2].view), R::V(&c.pyr[4].view), R::V(d0), R::V(x), R::S(&self.smp), R::U(u), R::S(&self.smx), R::V(y)]);
        if n == 0 {
            Self::pass(enc, &c.out.view, &self.p_view, &bg);
            return;
        }
        Self::pass(enc, &c.vt.as_ref().unwrap().view, &self.p_view, &bg);
        let u0 = self.ubuf(device, queue, &[0.0; 4]);
        // particelle: l'ombra poi il punto, sopra la luce copiata nell'uscita
        let sz = (0.6 + p.g("psize") * 3.4) * (1.0 + md[5] * 0.7) * ow.min(oh) as f32 / 720.0;
        let lift = (0.0012 + 0.0035 * p.g("psize")) * (0.6 + p.g("height"));
        let mut us = [0usize; 2];
        for (k, shd) in [1.0f32, 0.0].into_iter().enumerate() {
            us[k] = self.ubuf(device, queue, &[
                lt[0], lt[1], lt[2], 0.0,
                l2[0], l2[1], l2[2], 0.0,
                l3[0], l3[1], l3[2], 0.0,
                0.0, 0.0, 0.0, 0.0,
                a.cos(), a.sin(), ow as f32 / oh as f32, 1.0,
                sz, shd, lift, ht,
                p.g("mass") * 15.0, p.g("zone"), tri, p.g("inten"),
                ow as f32, oh as f32, 0.0, 0.0,
            ]);
        }
        if self.chans[&ch].prep.is_none() {
            self.chans.get_mut(&ch).unwrap().prep = Some([mk(device, NPART, NPART, wgpu::TextureFormat::Rgba32Float), mk(device, NPART, NPART, FMT)]);
        }
        let c = &self.chans[&ch];
        let vt = c.vt.as_ref().unwrap();
        let bgc = self.bind(device, &self.base_bgl, &[R::V(&vt.view), R::S(&self.smp), R::U(u0)]);
        Self::pass(enc, &c.out.view, &self.p_copy8, &bgc);
        let pp = c.parts.as_ref().unwrap();
        let pr = c.prep.as_ref().unwrap();
        let bgp = self.bind(device, &self.prep_bgl, &[R::V(&pp[0].view), R::V(&vt.view), R::V(&c.pyr[2].view), R::V(&c.pyr[4].view), R::S(&self.smp), R::U(us[1])]);
        {
            let at = |v| Some(wgpu::RenderPassColorAttachment { view: v, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } });
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("tessuto conti"), color_attachments: &[at(&pr[0].view), at(&pr[1].view)], ..Default::default() });
            rp.set_pipeline(&self.p_prep);
            rp.set_bind_group(0, &bgp, &[]);
            // solo le righe delle particelle che si disegnano
            rp.set_scissor_rect(0, 0, NPART, n.div_ceil(NPART).clamp(1, NPART));
            rp.draw(0..3, 0..1);
        }
        let bgs: Vec<wgpu::BindGroup> = us.iter().map(|u| self.bind(device, &self.dots_bgl, &[R::V(&pr[0].view), R::V(&pr[1].view), R::U(*u)])).collect();
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tessuto punti"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &c.out.view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        rp.set_pipeline(&self.p_dots);
        for bg in &bgs {
            rp.set_bind_group(0, bg, &[]);
            rp.draw(0..4, 0..n);
        }
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parametri_nei_limiti() {
        let mut p = Params::default();
        p.apply(&json!({ "zoom": 5, "max": 1, "res": 0.7, "nonc": 3, "angle": 90, "tex": 3.4 }));
        assert_eq!((p.g("zoom"), p.g("max"), p.g("res"), p.g("angle"), p.g("tex")), (1.0, 2.0, 1.0, 90.0, 3.0));
        p.apply(&json!("reset"));
        assert_eq!(p, Params::default());
        assert_eq!(p.json()["speed"], 1.0);
        assert_eq!(p.json()["abass"], 0.0);
    }

    #[test]
    fn audio_sui_bersagli() {
        let mut p = Params::default();
        assert_eq!(p.mods(&[1.0; 4]), [0.0; 10]); // quantita' a zero: niente si muove
        p.apply(&json!({ "abass": 0.5, "akick": 1, "dkick": 1, "dmid": 8.2, "amid": 0.4, "dhigh": 0, "ahigh": 1 }));
        let m = p.mods(&[0.5, 0.5, 1.0, 1.0]);
        assert_eq!((m[1], m[8], m[0]), (1.75, 0.2, 0.0));
        p.apply(&json!({ "abass": 1 }));
        assert_eq!(p.mods(&[1.0; 4])[1], 2.0);
    }

    #[test]
    fn luce_al_massimo_a_1080() {
        assert_eq!(light_res((1280, 720), 1080), (1280, 720));
        assert_eq!(light_res((1920, 1080), 1080), (1920, 1080));
        assert_eq!(light_res((3840, 2160), 1080), (1920, 1080));
        assert_eq!(light_res((2160, 3840), 1440), (1440, 2560));
    }

    #[test]
    fn shader_validi() {
        for (name, src) in [
            ("base", format!("{COMMON}{SH_BASE}")),
            ("sim", format!("{COMMON}{}", sh_sim())),
            ("view", format!("{COMMON}{SH_VIEW}")),
            ("disp", format!("{COMMON}{SH_DISP}")),
            ("part", format!("{COMMON}{SH_PART}")),
            ("conti", format!("{COMMON}{SH_PREP}")),
            ("dots", format!("{COMMON}{SH_DOTS}")),
        ] {
            let m = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
    }
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_tessuto -- --ignored --nocapture`
#[cfg(test)]
pub mod misure {
    use super::*;
    use std::time::Instant;

    pub fn device() -> (wgpu::Device, wgpu::Queue) {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::PRIMARY };
        let inst = wgpu::Instance::new(d);
        let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).unwrap();
        eprintln!("{}", ad.get_info().name);
        pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { required_features: ad.features() & (wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::RG11B10UFLOAT_RENDERABLE), ..Default::default() })).unwrap()
    }

    #[test]
    #[ignore]
    fn misura_tessuto() {
        let (dev, q) = device();
        let t0 = Instant::now();
        let mut g = Gpu::new(&dev, wgpu::TextureFormat::Rgba8Unorm);
        eprintln!("shader pronti in {} ms", t0.elapsed().as_millis());
        let mut run = |name: &str, res: (u32, u32), v: Value| {
            let mut p = Params::default();
            p.apply(&v);
            g.chans.clear();
            let mut t = 1.0f32;
            let mut frame = |g: &mut Gpu| {
                g.begin();
                let mut enc = dev.create_command_encoder(&Default::default());
                g.frame(&dev, &q, &mut enc, 0, &p, &[0.0; 4], t, 0.0, res, false);
                q.submit([enc.finish()]);
                t += 1.0 / 60.0;
            };
            let wait = || { dev.poll(wgpu::PollType::wait_indefinitely()).unwrap(); };
            for _ in 0..12 { frame(&mut g); }
            wait();
            // tre serie, la migliore: gli altri programmi usano la stessa scheda
            let mut best = f64::MAX;
            for _ in 0..3 {
                let t0 = Instant::now();
                for _ in 0..30 { frame(&mut g); }
                wait();
                best = best.min(t0.elapsed().as_secs_f64() * 1000.0 / 30.0);
            }
            eprintln!("{name:34} {}x{}  {best:6.2} ms", res.0, res.1);
        };
        for res in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            run("iniziale", res, json!({}));
            run("senza particelle", res, json!({ "parts": 0 }));
            run("polvere (tutte le particelle)", res, json!({ "parts": 1, "psize": 0.2 }));
            run("v8 coi granuli", res, json!({ "gran": 0.4 }));
        }
    }
}
