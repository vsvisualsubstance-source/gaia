//! Tessuto Fluido (28/12/2026): la pagina "Tessuto Fluido" della Regia web v56 (blocco tesdata, tes_fluido) portata
//! nel motore come generatore "fluido". Uno specchio d'acqua visto da una camera: una superficie generativa
//! (increspature, mare, seta, cimatica, vortice, bolle) piu' le onde vere delle gocce, che cadono, fanno
//! anelli e schizzi.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "fluido" in ch.set). L'audio viene dalle bande del
//! motore (niente snare, quindi niente "gocce per snare") e parte a zero; le gocce sul kick cadono appena c'e'
//! una sorgente audio, come nella pagina. Non ci sono clic sull'acqua e "comandi a colpi".
//!
//! Un fotogramma: spinta delle gocce -> equazione delle onde (da 1 a 14 passi) -> altezza totale -> pendenze e
//! curvatura con le mipmap -> scena a raggi -> schizzi -> scia -> bagliore -> finale.

use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use crate::catena::{F16, OUTF};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 71] = [
    // Fluido
    n("tipo", 0.0, 0.0, 6.0), f("amp", 0.1, 0.0, 0.4), f("scala", 0.62, 0.2, 6.0), f("vonde", 1.0, 0.0, 4.0), f("cres", 0.15, 0.0, 1.0), f("det", 2.6, 1.0, 6.0),
    f("warp", 0.6, 0.0, 2.0), f("stira", 1.8, 0.3, 4.0), f("vento", 0.15, 0.0, 2.0), f("vdir", 335.0, 0.0, 360.0), f("sim", 5.0, 2.0, 12.0),
    // Gocce
    n("gdis", 0.0, 0.0, 6.0), f("pio", 1.5, 0.0, 40.0), n("gk", 1.0, 0.0, 12.0), f("gr", 0.09, 0.02, 0.4), f("gf", 1.0, 0.0, 3.0), f("anelli", 2.0, 0.5, 8.0),
    f("vanel", 1.1, 0.2, 3.0), f("dur", 2.2, 0.2, 12.0), f("visc", 0.08, 0.0, 1.0), f("gar", 0.95, 0.1, 1.0), n("cad", 0.0, 0.0, 1.0), n("nsch", 4.0, 0.0, 40.0), f("hsch", 0.35, 0.05, 2.0),
    // Materia e luce
    n("mate", 0.0, 0.0, 4.0), f("luce", 1.0, 0.0, 2.0), f("cop", 20.0, 2.0, 80.0), f("mor", 0.22, 0.01, 1.0), f("cavo", 0.35, 0.0, 1.0), f("piat", 1.0, 0.0, 1.0),
    f("laz", 125.0, -180.0, 180.0), f("lel", 64.0, 2.0, 90.0), f("luce2", 0.0, 0.0, 2.0), f("rim", 1.0, 0.0, 2.0), f("bw", 0.24, 0.02, 0.6), f("corpo", 0.6, 0.0, 1.0),
    f("liv", 12.0, 1.0, 40.0), f("neb", 0.3, 0.0, 2.0),
    // Camera
    f("elev", 33.0, 6.0, 89.0), f("dist", 4.0, 1.0, 10.0), f("fov", 31.0, 12.0, 90.0), f("yaw", 0.0, -180.0, 180.0), f("incl", 0.0, -45.0, 45.0), f("giroc", 0.0, -20.0, 20.0),
    f("ond", 0.25, 0.0, 2.0),
    // Effetti
    f("zoom", 1.0, 1.0, 3.0), f("scia", 0.0, 0.0, 0.98), f("bag", 0.12, 0.0, 2.0), f("sep", 0.0, 0.0, 30.0), f("cont", 1.05, 0.6, 2.5), f("grana", 0.03, 0.0, 0.5),
    f("vign", 0.15, 0.0, 1.0), f("lim", 0.24, 0.03, 0.6),
    // Colore, palette, velocita' generale
    n("inv", 0.0, 0.0, 1.0), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0), f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("vel", 1.0, 0.05, 3.0),
    // spunte: superficie, gocce, schizzi
    n("sw", 1.0, 0.0, 1.0), n("sg", 1.0, 0.0, 1.0), n("ss", 1.0, 0.0, 1.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 18.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 5.0, 0.0, 18.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 6.0, 0.0, 18.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 8.0, 0.0, 18.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe, e griglie dell'acqua piu' fitte
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 19] = ["", "amp", "scala", "vonde", "cres", "warp", "pio", "gf", "luce", "cop", "rim", "zoom", "scossa", "scia", "bag", "sep", "tinta", "mix", "inv"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// luce, seconda luce, creste, corpo, fondo
    const COL_A: &'static [&'static str] = &["#eceae4", "#8f9aa6", "#dcdad4", "#08080a", "#000000"];
    const COL_B: &'static [&'static str] = &["#ff3a14", "#ffb400", "#ff7a50", "#1c0402", "#040000"];
    const CMD: &'static [&'static str] = &["goccia", "dieci"];
    fn dopo(_o: &Map<String, Value>, _v: &mut [f32]) {}
}
pub type Fluido = Pag<D>;
impl Fluido {
    /// le gocce seguono lo spettro: serve leggerlo
    pub fn spettro(&self) -> bool { self.g("gdis") == 6.0 && self.g("sg") > 0.0 }
}

/// gocce che spingono l'acqua insieme, schizzi in volo
const GOCCE: usize = 48;
const SCHIZZI: usize = 700;
/// lato dell'acqua simulata e della superficie disegnata, per qualita'
const LATI: [(u32, u32); 4] = [(384, 768), (512, 1024), (640, 1280), (1024, 2048)];

const SH_BIC: &str = r#"
fn bic(t: texture_2d<f32>, s: sampler, uv: vec2<f32>, N: f32) -> vec4<f32> {
    let x = uv * N - 0.5;
    let i = floor(x);
    let f = x - i;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let a = (i - 0.5 + w1 / g0) / N;
    let b = (i + 1.5 + w3 / g1) / N;
    return g0.y * (g0.x * tx(t, s, a) + g1.x * tx(t, s, vec2<f32>(b.x, a.y))) + g1.y * (g0.x * tx(t, s, vec2<f32>(a.x, b.y)) + g1.x * tx(t, s, b));
}
"#;
/// spinta delle gocce: D = x, z, raggio, forza
const SH_FORZA: &str = r#"
struct U { nd: f32, R: f32, z0: f32, z1: f32, D: array<vec4<f32>, 48> };
@fragment fn fs_forza(i: VOut) -> @location(0) vec4<f32> {
    let p = (i.uv * 2.0 - 1.0) * u.R;
    var f = 0.0;
    for (var k = 0; k < i32(u.nd); k++) {
        let d = p - u.D[k].xy;
        let g = dot(d, d) / (u.D[k].z * u.D[k].z);
        if (g < 9.0) { f += u.D[k].w * (1.0 - g * 0.6) * exp(-g); }
    }
    return vec4<f32>(f);
}
"#;
/// equazione delle onde: x altezza, y velocita'
const SH_SIM: &str = r#"
struct U { k: f32, dt: f32, visc: f32, dv: f32 };
fn T(i: vec2<i32>, a: i32, b: i32) -> vec2<f32> { return textureLoad(A, clamp(i + vec2<i32>(a, b), vec2<i32>(0), vec2<i32>(textureDimensions(A)) - 1), 0).xy; }
@fragment fn fs_sim(v: VOut) -> @location(0) vec4<f32> {
    let i = vec2<i32>(v.pos.xy);
    let c = T(i, 0, 0);
    let l = (4.0 * (T(i, 1, 0) + T(i, -1, 0) + T(i, 0, 1) + T(i, 0, -1)) + T(i, 1, 1) + T(i, -1, 1) + T(i, 1, -1) + T(i, -1, -1) - 20.0 * c) / 6.0;
    let y = (c.y + u.k * l.x + u.visc * l.y) * u.dv;
    let h = (c.x + y * u.dt + textureLoad(B, i, 0).x * u.dt) * mix(1.0, u.dv, 0.35);
    // i bordi assorbono
    let e = abs(v.uv * 2.0 - 1.0);
    let m = 1.0 - 0.12 * ss(0.86, 1.0, max(e.x, e.y));
    return vec4<f32>(h * m, y * m, 0.0, 0.0);
}
"#;
/// l'acqua quando cambia quanto se ne vede
const SH_RISC: &str = r#"
struct U { r: f32 };
@fragment fn fs_risc(i: VOut) -> @location(0) vec4<f32> {
    let p = (i.uv - 0.5) * u.r + 0.5;
    if (any(p < vec2<f32>(0.0)) || any(p > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    return tx(A, smp, p);
}
"#;
/// altezza totale: superficie generativa piu' gocce
const SH_ONDE: &str = r#"
struct U { R: f32, t: f32, tipo: f32, amp: f32, fr: f32, cres: f32, det: f32, warp: f32, stira: f32, sim: f32, hm: f32, NS: f32, dirx: f32, diry: f32, sx: f32, sy: f32 };
fn hs(v0: vec3<u32>) -> u32 {
    var v = v0 * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> vec3<u32>(16u);
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return v.x ^ v.y;
}
fn gr(c: vec3<i32>, f: vec3<f32>) -> f32 {
    let h = (hs(vec3<u32>(c + 20000)) >> 7u) & 15u;
    let a = select(f.y, f.x, h < 8u);
    let b = select(select(f.z, f.x, h == 12u || h == 14u), f.y, h < 4u);
    return select(-a, a, (h & 1u) == 0u) + select(-b, b, (h & 2u) == 0u);
}
fn ns(p: vec3<f32>) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var x: array<f32, 8>;
    for (var k = 0; k < 8; k++) {
        let e = vec3<i32>(k & 1, (k >> 1u) & 1, k >> 2u);
        x[k] = gr(i + e, f - vec3<f32>(e));
    }
    return mix(mix(mix(x[0], x[1], w.x), mix(x[2], x[3], w.x), w.y), mix(mix(x[4], x[5], w.x), mix(x[6], x[7], w.x), w.y), w.z);
}
fn fbm(p0: vec2<f32>, t0: f32, d: f32, c: f32) -> f32 {
    var p = p0;
    var tt = t0;
    var a = 1.0;
    var s = 0.0;
    for (var i = 0; i < 6; i++) {
        let w = clamp(d - f32(i), 0.0, 1.0);
        if (w <= 0.0) { break; }
        var k = ns(vec3<f32>(p, tt)) * 1.25;
        k = mix(k, 0.75 - 2.2 * abs(k), c);
        s += a * w * k;
        a *= 0.44;
        p = mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * p * 1.93 + 7.3;
        tt = tt * 1.31 + 3.1;
    }
    return s;
}
fn bolle(p: vec2<f32>, tt: f32) -> f32 {
    let i = floor(p);
    let f = p - i;
    var h = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2<f32>(f32(x), f32(y));
            let a = hs(vec3<u32>(vec3<i32>(vec2<i32>(i + g) + 20000, 7)));
            let r = vec2<f32>(f32(a & 1023u), f32((a >> 10u) & 1023u)) / 1023.0;
            let z = f32((a >> 20u) & 1023u) / 1023.0;
            let d = g + 0.5 + 0.38 * sin(tt * (0.6 + z) + 6.283 * r) - f;
            let s = 0.35 + 0.4 * (0.5 + 0.5 * sin(tt * 0.7 + z * 20.0));
            h = max(h, sqrt(max(0.0, s * s - dot(d, d))) * 1.6);
        }
    }
    return h;
}
@fragment fn fs_onde(v: VOut) -> @location(0) vec4<f32> {
    let w = (v.uv * 2.0 - 1.0) * u.R;
    let dir = vec2<f32>(u.dirx, u.diry);
    let p = w - vec2<f32>(u.sx, u.sy);
    let t = u.t;
    let T = i32(u.tipo);
    let a = vec2<f32>(dot(p, dir) / u.stira, dot(p, vec2<f32>(-dir.y, dir.x)));
    var q = a * u.fr;
    if (u.warp > 0.0 && T != 3 && T != 6) { q += u.warp * 0.6 * vec2<f32>(ns(vec3<f32>(q * 0.6, t * 0.4)), ns(vec3<f32>(q * 0.6 + 31.0, t * 0.4 + 9.0))); }
    var h = 0.0;
    switch T {
        case 0: { h = fbm(q, t, u.det, u.cres); }
        case 1: {
            var f = u.fr * 2.2;
            var g = 1.0;
            var s = 0.0;
            var tw = 0.0;
            var an = 0.0;
            var x = a;
            for (var i = 0; i < i32(6.0 + u.det * 3.0); i++) {
                let e = sin(an) * (0.55 + u.warp * 0.5);
                let d = vec2<f32>(cos(e), sin(e));
                let ph = dot(d, x) * f - t * sqrt(f) * 1.1 + f32(i) * 1.7;
                let z = exp(sin(ph) - 1.0);
                x -= d * z * cos(ph) * g * (0.1 + 0.32 * u.cres) / f * 2.0;
                s += z * g;
                tw += g;
                f *= 1.19;
                g *= 0.83;
                an += 2.399;
            }
            h = (s / tw - 0.42) * 3.2;
        }
        case 2: {
            var z = q * 0.55;
            z += 1.6 * vec2<f32>(ns(vec3<f32>(z * 0.7, t * 0.3)), ns(vec3<f32>(z * 0.7 + 17.0, t * 0.3)));
            let k = ns(vec3<f32>(z, t * 0.35)) * 1.4;
            let m = ns(vec3<f32>(z * 2.1 + 5.0, t * 0.5));
            h = mix(sin(k * 7.0 + m * 2.0) * 0.8, 0.9 - 2.0 * abs(sin(k * 4.5 + m)), u.cres) + 0.22 * (u.det - 1.0) * 0.3 * ns(vec3<f32>(q * 3.0, t));
        }
        case 3: {
            var s = 0.0;
            var s2 = 0.0;
            let k = max(2.0, floor(u.sim + 0.5));
            for (var i = 0; i < i32(k); i++) {
                let b = 3.14159 * f32(i) / k;
                let d = vec2<f32>(cos(b), sin(b));
                s += cos(dot(d, w) * u.fr * 3.0);
                s2 += cos(dot(vec2<f32>(-d.y, d.x), w) * u.fr * (3.0 + u.det * 0.55));
            }
            h = (s * cos(t * 3.0) + s2 * sin(t * 2.1) * 0.7) / sqrt(k) * 0.8;
            h = mix(h, 0.8 - 1.6 * abs(h), u.cres * 0.7) + u.warp * 0.35 * ns(vec3<f32>(q, t));
        }
        case 4: {
            let r = length(w) + 0.02;
            let l = log(r);
            let b = atan2(w.y, w.x);
            let g = -t * 0.55 + l * (1.2 + u.warp * 1.5);
            let z = mat2x2<f32>(cos(g), -sin(g), sin(g), cos(g)) * w;
            let k = max(1.0, floor(u.sim + 0.5));
            h = sin(k * b + l * (4.0 + u.warp * 3.0) + t * 1.6) * 0.45 * ss(0.0, 0.5, r) + fbm(z * u.fr, t * 0.6, u.det, u.cres) * 0.8;
            h -= 1.8 / (1.0 + pow(r * 2.2, 2.0));
        }
        case 5: {
            h = bolle(q * 0.62, t) * 1.25 + 0.45 * bolle(q * 1.45 + 9.0, t * 1.3) * clamp(u.det - 1.0, 0.0, 1.0) - 0.55;
            h = mix(h, h * h * sign(h) + 0.1, u.cres * 0.6);
        }
        default: { h = 0.12 * fbm(q * 0.5, t * 0.6, min(u.det, 2.0), 0.0); }
    }
    h = h * u.amp + bic(A, smp, v.uv, u.NS).x;
    return vec4<f32>(u.hm * tanh(h / u.hm));
}
"#;
/// altezza, pendenze, curvatura
const SH_GRAD: &str = r#"
struct U { dx: f32 };
fn T(i: vec2<i32>, a: i32, b: i32) -> f32 { return textureLoad(A, clamp(i + vec2<i32>(a, b), vec2<i32>(0), vec2<i32>(textureDimensions(A)) - 1), 0).x; }
@fragment fn fs_grad(v: VOut) -> @location(0) vec4<f32> {
    let i = vec2<i32>(v.pos.xy);
    let c = T(i, 0, 0);
    let l = T(i, -1, 0);
    let r = T(i, 1, 0);
    let d = T(i, 0, -1);
    let s = T(i, 0, 1);
    return vec4<f32>(c, (r - l) / (2.0 * u.dx), (s - d) / (2.0 * u.dx), (l + r + s + d - 4.0 * c) / (u.dx * u.dx));
}
"#;
const SH_MIP: &str = "struct U { z: f32 };\n@fragment fn fs_mip(i: VOut) -> @location(0) vec4<f32> { return tx(A, smp, i.uv); }\n";
/// media del quadro: 8x8 caselle da 64 letture, poi una
const SH_MED: &str = r#"
struct U { lato: f32 };
@fragment fn fs_med(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    for (var y = 0; y < 8; y++) { for (var x = 0; x < 8; x++) { c += tx(A, smp, i.uv + (vec2<f32>(f32(x), f32(y)) - 3.5) / 8.0 / u.lato).rgb; } }
    return vec4<f32>(c / 64.0, 1.0);
}
"#;
const SH_SCIA: &str = r#"
struct U { k: f32 };
@fragment fn fs_scia(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(max(tx(A, smp, i.uv).rgb, tx(B, smp, i.uv).rgb * u.k), 1.0); }
"#;
const SH_GIU: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_giu4(i: VOut) -> @location(0) vec4<f32> {
    let d = vec2<f32>(u.dx, u.dy);
    let e = vec2<f32>(u.dx, -u.dy);
    return vec4<f32>((tx(A, smp, i.uv + d).rgb + tx(A, smp, i.uv - d).rgb + tx(A, smp, i.uv + e).rgb + tx(A, smp, i.uv - e).rgb) * 0.25, 1.0);
}
"#;
const SH_SFO: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_sfo(i: VOut) -> @location(0) vec4<f32> {
    let d = vec2<f32>(u.dx, u.dy);
    var c = tx(A, smp, i.uv).rgb * 0.227;
    c += (tx(A, smp, i.uv + d * 1.38).rgb + tx(A, smp, i.uv - d * 1.38).rgb) * 0.316 + (tx(A, smp, i.uv + d * 3.23).rgb + tx(A, smp, i.uv - d * 3.23).rgb) * 0.0703;
    return vec4<f32>(c, 1.0);
}
"#;
/// A quadro, B bagliore, D media (1 pixel)
const SH_FIN: &str = r#"
struct U { bag: f32, sep: f32, cont: f32, grana: f32, vign: f32, lim: f32, sem: f32, k: f32, jx: f32, jy: f32, rx: f32, ry: f32 };
@fragment fn fs_fin(i: VOut) -> @location(0) vec4<f32> {
    let p = (i.uv - 0.5) / u.k + 0.5 + vec2<f32>(u.jx, u.jy);
    let d = vec2<f32>(u.sep, -u.sep * 0.25) / vec2<f32>(u.rx, u.ry);
    var c = vec3<f32>(tx(A, smp, p - d).r, tx(A, smp, p).g, tx(A, smp, p + d).b) + tx(B, smp, p).rgb * u.bag;
    c *= min(1.0, u.lim / max(dot(textureLoad(D, vec2<i32>(0), 0).rgb, vec3<f32>(0.3, 0.59, 0.11)), 1e-3));
    c = clamp((c - 0.5) * u.cont + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));
    let e = (i.uv - 0.5) * 2.0;
    c *= 1.0 - u.vign * ss(0.35, 1.9, dot(e, e));
    c += (h2(i.pos.xy + u.sem * 917.0) - 0.5) * u.grana * (0.25 + 0.75 * max(c.r, max(c.g, c.b)));
    return vec4<f32>(c, 1.0);
}
"#;

/// numeri della scena, uno per nome; poi camera (posto, destra, su, avanti), due luci, cinque colori
const CAMPI: [&str; 24] = [
    "R", "NG", "hm", "th", "asp", "pix", "neb", "dis", "piat", "mate", "cop", "mor", "cavo", "luce", "luce2", "rim", "bw", "corpo", "liv", "foc", "z0", "z1", "z2", "z3",
];
const NU: usize = CAMPI.len() + (4 + 2 + 5) * 4;
/// luce e materia, comuni ad acqua e schizzi
const SH_LUCE: &str = r#"
@group(0) @binding(1) var G: texture_2d<f32>;
@group(0) @binding(2) var smr: sampler;
@group(0) @binding(3) var<storage, read> V: array<array<f32, 8>>;
fn cerchio(r: vec3<f32>, L: vec3<f32>, g: f32) -> f32 {
    let a = acos(clamp(dot(r, L), -1.0, 1.0));
    return (1.0 - ss(g * (1.0 - u.mor), g * (1.0 + u.mor) + 0.01, a)) * (1.0 - u.cavo * (1.0 - ss(g * 0.1, g * 0.62, a)));
}
fn giro3(q: f32) -> vec3<f32> {
    let x = fract(q) * 3.0;
    if (x < 1.0) { return mix(u.C[0].rgb, u.C[1].rgb, ss(0.0, 1.0, x)); }
    if (x < 2.0) { return mix(u.C[1].rgb, u.C[2].rgb, ss(1.0, 2.0, x)); }
    return mix(u.C[2].rgb, u.C[0].rgb, ss(2.0, 3.0, x));
}
fn tinta(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, h: f32, lap: f32, b: f32, fw: f32, pend: f32) -> vec3<f32> {
    let r = reflect(-v, n);
    let l1 = normalize(u.L[0].xyz - p);
    let l2 = normalize(u.L[1].xyz - p);
    let nv = max(0.0, dot(n, v));
    let k1 = cerchio(r, l1, u.cop) * u.luce * pend;
    let k2 = cerchio(r, l2, u.cop * 0.8) * u.luce2 * pend;
    let rm = (1.0 - ss(0.0, b, nv)) * u.rim;
    let df = 0.12 + 0.88 * pow(max(0.0, dot(n, l1) * 0.5 + 0.5), 2.0);
    let bd = mix(u.C[4].rgb, u.C[3].rgb, clamp(u.corpo * df, 0.0, 1.0));
    switch i32(u.mate) {
        case 1: {
            let s = 0.5 + 0.5 * sin(r.y * 7.0 + r.x * 5.0 + r.z * 3.0);
            let s3 = 0.5 + 0.5 * sin(r.x * 3.0 - r.y * 4.0 + 1.0);
            return u.C[4].rgb + u.C[3].rgb * u.corpo * (0.15 + 1.5 * s3 * s3 * s3) + u.C[1].rgb * (ss(0.55, 1.0, s) * 0.55 + pow(1.0 - nv, 3.0) * 0.4) * u.luce2 + u.C[0].rgb * k1 + u.C[2].rgb * rm;
        }
        case 2: {
            let f = 1.0 - nv;
            return bd + giro3(nv * 1.7 + h * 2.5 + lap * 0.002) * (0.06 + 0.55 * f * f) * min(1.0, u.luce) + u.C[0].rgb * k1 + u.C[1].rgb * k2 + u.C[2].rgb * rm;
        }
        case 3: {
            let x = h * u.liv * 6.0;
            let w = max(fw * u.liv * 6.0, 1e-4);
            let d = abs(fract(x) - 0.5);
            let y = (1.0 - ss(w * 0.6, w * 1.7, 0.5 - d)) * (1.0 - ss(0.25, 0.6, w));
            return bd + u.C[1].rgb * y * 0.75 * u.luce + u.C[0].rgb * k1 * 0.6 + u.C[2].rgb * rm;
        }
        case 4: {
            let i = clamp((1.0 / max(0.12, abs(1.0 + lap * u.foc)) - 0.8) * 0.4, 0.0, 2.0);
            return bd + (u.C[1].rgb * min(1.0, i * 1.2) * 0.6 + u.C[0].rgb * ss(0.8, 2.0, i)) * u.luce + u.C[0].rgb * k1 * 0.2 + u.C[2].rgb * rm * 0.6;
        }
        default: { return bd + u.C[0].rgb * k1 + u.C[1].rgb * k2 + u.C[2].rgb * rm; }
    }
}
fn nebbia(t: f32) -> f32 { return 1.0 - exp(-pow(max(0.0, t / u.dis - 0.75) * u.neb * 1.6, 2.0)); }
struct Punto { @location(0) c: vec4<f32>, @builtin(frag_depth) z: f32 };
"#;
/// la superficie, cercata a passi lungo il raggio e poi a meta'
const SH_SCENA: &str = r#"
fn al(p: vec2<f32>, l: f32) -> vec4<f32> { return textureSampleLevel(G, smr, p / (2.0 * u.R) + 0.5, l); }
@fragment fn fs_scena(i: VOut) -> Punto {
    let s = vec2<f32>(i.uv.x * 2.0 - 1.0, 1.0 - i.uv.y * 2.0);
    let ro = u.K[0].xyz;
    let rd = normalize(u.K[3].xyz + u.K[1].xyz * s.x * u.asp * u.th + u.K[2].xyz * s.y * u.th);
    let vuoto = Punto(vec4<f32>(u.C[4].rgb, 1.0), 1.0);
    if (rd.y > -0.004) { return vuoto; }
    let a = max(0.01, (u.hm - ro.y) / rd.y);
    let b = min((-u.hm - ro.y) / rd.y, 90.0);
    if (a >= b) { return vuoto; }
    var t = a;
    var pt = a;
    let st = (b - a) / 80.0;
    let tx0 = 2.0 * u.R / u.NG;
    for (var k = 0; k < 84; k++) {
        let p = ro + rd * t;
        let d = p.y - al(p.xz, max(0.0, log2(t * u.pix / tx0))).x;
        if (d < 0.0) { break; }
        pt = t;
        t += max(d * 0.55, st);
        if (t >= b) { t = b; break; }
    }
    var lo = pt;
    var hi = t;
    for (var k = 0; k < 7; k++) {
        let m = 0.5 * (lo + hi);
        let p = ro + rd * m;
        if (p.y < al(p.xz, max(0.0, log2(m * u.pix / tx0))).x) { hi = m; } else { lo = m; }
    }
    t = hi;
    let p = ro + rd * t;
    let q = p.xz / (2.0 * u.R) + 0.5;
    let sg = 1.0 - 2.0 * (floor(q) - 2.0 * floor(floor(q) / 2.0));
    let lod = log2(t * u.pix / tx0 * 1.4);
    var g: vec4<f32>;
    if (lod > 0.0) { g = textureSampleLevel(G, smr, q, lod); } else { g = bic(G, smr, q, u.NG); }
    g = vec4<f32>(g.x, g.yz * sg, g.w);
    let n = normalize(vec3<f32>(-g.y, 1.0, -g.z));
    let pend = length(g.yz);
    let c = tinta(p, n, -rd, g.x, g.w, min(u.bw, 0.8 * -rd.y), t * u.pix * pend * 1.2 + 1e-5, mix(1.0, ss(0.03, 0.2, pend), u.piat));
    return Punto(vec4<f32>(mix(c, u.C[4].rgb, nebbia(t)), 1.0), min(0.999, t / 100.0));
}
"#;
/// schizzi e gocce in volo: V = x, y, z, raggio, velocita'
const SH_GOC: &str = r#"
struct GO { @builtin(position) pos: vec4<f32>, @location(0) e: vec2<f32>, @location(1) w: vec3<f32>, @location(2) ax: vec2<f32>, @location(3) r: f32 };
@vertex fn vs_goc(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GO {
    let a = V[ii];
    let p = vec3<f32>(a[0], a[1], a[2]);
    let b = vec3<f32>(a[4], a[5], a[6]);
    let c = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let d = p - u.K[0].xyz;
    let z = dot(d, u.K[3].xyz);
    let v = vec2<f32>(dot(b, u.K[1].xyz), dot(b, u.K[2].xyz));
    let l = length(v);
    var o: GO;
    o.e = c;
    o.w = p;
    o.r = a[3];
    o.ax = vec2<f32>(0.0, 1.0);
    if (l > 0.01) { o.ax = v / l; }
    let s = vec2<f32>(dot(d, u.K[1].xyz), dot(d, u.K[2].xyz)) + o.ax * c.y * a[3] * (1.0 + min(2.2, l * 0.28)) + vec2<f32>(-o.ax.y, o.ax.x) * c.x * a[3] * (1.0 - min(0.35, l * 0.05));
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    if (z >= 0.05) { o.pos = vec4<f32>(s / (z * u.th * vec2<f32>(u.asp, 1.0)), 0.0, 1.0); }
    return o;
}
@fragment fn fs_goc(i: GO) -> Punto {
    let d = dot(i.e, i.e);
    if (d > 1.0) { discard; }
    let nz = sqrt(max(0.0, 1.0 - d));
    let m = i.ax * i.e.y + vec2<f32>(-i.ax.y, i.ax.x) * i.e.x;
    let n = normalize(u.K[1].xyz * m.x + u.K[2].xyz * m.y - u.K[3].xyz * nz);
    let v = u.K[0].xyz - i.w;
    let t = length(v) - i.r * 0.5;
    return Punto(vec4<f32>(mix(tinta(i.w, n, normalize(v), i.w.y, -40.0, 0.34, 0.05, 1.0), u.C[4].rgb, nebbia(t)), 1.0), min(0.999, t / 100.0));
}
"#;

const ZF: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
// passaggi a tutto quadro
const FORZA: usize = 0;
const SIM: usize = 1;
const RISC: usize = 2;
const ONDE: usize = 3;
const GRAD: usize = 4;
const MIP: usize = 5;
const MED: usize = 6;
const SCIA: usize = 7;
const GIU: usize = 8;
const SFO: usize = 9;
const FIN: usize = 10;

fn sorgente(src: &[&str]) -> String {
    let mut s = String::from("struct U {\n");
    for c in CAMPI { s += &format!("    {c}: f32,\n"); }
    s += "    K: array<vec4<f32>, 4>,\n    L: array<vec4<f32>, 2>,\n    C: array<vec4<f32>, 5>,\n};\n@group(0) @binding(0) var<uniform> u: U;\n";
    s = s + pagina::VS + pagina::BASE;
    for x in src { s += x; }
    s
}
/// texture dell'acqua: precise se la scheda le sa leggere sfumate
fn formati(device: &wgpu::Device) -> (wgpu::TextureFormat, wgpu::TextureFormat) {
    use wgpu::TextureFormat::{R16Float, R32Float, Rg16Float, Rg32Float};
    if device.features().contains(wgpu::Features::FLOAT32_FILTERABLE) { (Rg32Float, R32Float) } else { (Rg16Float, R16Float) }
}
fn passi(acqua: wgpu::TextureFormat, alt: wgpu::TextureFormat) -> Vec<pagina::Passo> {
    let p = pagina::passo;
    vec![
        p("fs_forza", &[SH_FORZA], 0, wgpu::TextureFormat::R16Float), p("fs_sim", &[SH_SIM], 2, acqua), p("fs_risc", &[SH_RISC], 1, acqua), p("fs_onde", &[SH_BIC, SH_ONDE], 1, alt),
        p("fs_grad", &[SH_GRAD], 1, F16), p("fs_mip", &[SH_MIP], 1, F16), p("fs_med", &[SH_MED], 1, F16), p("fs_scia", &[SH_SCIA], 2, F16), p("fs_giu4", &[SH_GIU], 1, F16),
        p("fs_sfo", &[SH_SFO], 1, F16), p("fs_fin", &[SH_FIN], 3, OUTF),
    ]
}

/// la scena: superficie e schizzi, con la profondita'
struct Scena {
    bgl: wgpu::BindGroupLayout,
    acqua: wgpu::RenderPipeline,
    gocce: wgpu::RenderPipeline,
    /// fuori dal quadro simulato l'acqua si ripete a specchio
    smr: wgpu::Sampler,
}
impl Scena {
    fn new(device: &wgpu::Device) -> Self {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let e = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: vf, ty, count: None };
        let buf = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("fluido"), entries: &[
            e(0, buf(wgpu::BufferBindingType::Uniform)),
            e(1, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
            e(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            e(3, buf(wgpu::BufferBindingType::Storage { read_only: true })),
        ] });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let pipe = |src: &[&str], vs: &str, fs: &str, topology, c| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(fs), source: wgpu::ShaderSource::Wgsl(sorgente(src).into()) });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(F16.into())] }),
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: ZF, depth_write_enabled: Some(true), depth_compare: Some(c), stencil: Default::default(), bias: Default::default() }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let acqua = pipe(&[SH_BIC, SH_LUCE, SH_SCENA], "vs_full", "fs_scena", Default::default(), wgpu::CompareFunction::Always);
        let gocce = pipe(&[SH_LUCE, SH_GOC], "vs_goc", "fs_goc", wgpu::PrimitiveTopology::TriangleStrip, wgpu::CompareFunction::Less);
        let (r, l) = (wgpu::AddressMode::MirrorRepeat, wgpu::FilterMode::Linear);
        let smr = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: r, address_mode_v: r, mag_filter: l, min_filter: l, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        Self { bgl, acqua, gocce, smr }
    }
}

/// goccia che sta spingendo l'acqua
struct Goccia { x: f64, z: f64, r: f64, a: f64, f: f64, t: f64, vita: f64 }
/// schizzo in volo, o goccia che cade (`cade`: misura e forza dell'impatto)
struct Schizzo { p: [f64; 3], v: [f64; 3], r: f64, cade: Option<(f64, f64)> }

/// la camera: posto, destra, su, avanti; mezza apertura; giro sul piano
#[derive(Clone, Copy)]
struct Camera { ro: [f64; 3], cr: [f64; 3], cu: [f64; 3], cf: [f64; 3], th: f64, asp: f64, y: f64 }
fn camera(yaw: f64, elev: f64, dist: f64, incl: f64, fov: f64, asp: f64) -> Camera {
    let ((sy, cy), (se, ce), (sb, cb)) = (yaw.sin_cos(), elev.sin_cos(), incl.sin_cos());
    let (r0, u0) = ([cy, 0.0, -sy], [-sy * se, ce, -cy * se]);
    Camera {
        ro: [sy * ce * dist, se * dist, cy * ce * dist], cf: [-sy * ce, -se, -cy * ce],
        cr: std::array::from_fn(|i| r0[i] * cb + u0[i] * sb), cu: std::array::from_fn(|i| u0[i] * cb - r0[i] * sb), th: (fov / 2.0).tan(), asp, y: yaw,
    }
}
impl Camera {
    /// dal quadro (-1..1) al punto sull'acqua
    fn punto(&self, nx: f64, ny: f64, dist: f64) -> [f64; 2] {
        let d: [f64; 3] = std::array::from_fn(|i| self.cf[i] + self.cr[i] * nx * self.asp * self.th + self.cu[i] * ny * self.th);
        let l = d.iter().map(|x| x * x).sum::<f64>().sqrt();
        let k = if d[1] < -0.02 * l { -self.ro[1] / d[1] } else { 1e9 }.min(dist * 2.6 / d[0].hypot(d[2]).max(0.05));
        [self.ro[0] + d[0] * k, self.ro[2] + d[2] * k]
    }
    /// piano dell'acqua, girato con la camera
    fn mondo(&self, u: f64, v: f64) -> [f64; 2] { let (s, c) = self.y.sin_cos(); [u * c + v * s, -u * s + v * c] }
}

/// tutto quello che dipende dalla misura del quadro
struct Tele { dis: (u32, u32), sc: Tx, prof: Tx, ac: [Tx; 2], b: [Tx; 3], med: [Tx; 2], out: Tx }
impl Tele {
    fn new(d: &wgpu::Device, dis: (u32, u32)) -> Self {
        let (w, h) = dis;
        let m = |k: u32| mk(d, (w / k).max(4), (h / k).max(4), F16);
        Self { dis, sc: m(1), prof: mk(d, w, h, ZF), ac: [m(1), m(1)], b: [m(4), m(4), m(4)], med: [mk(d, 8, 8, F16), mk(d, 1, 1, F16)], out: mk(d, w, h, OUTF) }
    }
}
/// l'acqua: due stati della simulazione, spinta, altezza, pendenze con le mipmap
struct Acqua { lati: (u32, u32), s: [Tx; 2], forza: Tx, alt: Tx, g: wgpu::TextureView, mip: Vec<wgpu::TextureView> }
impl Acqua {
    fn new(d: &wgpu::Device, lati: (u32, u32)) -> Self {
        let (fa, fh) = formati(d);
        let (a, b) = lati;
        let t = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("fluido pendenze"), size: wgpu::Extent3d { width: b, height: b, depth_or_array_layers: 1 }, mip_level_count: b.ilog2() + 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: F16, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        });
        let mip = (0..=b.ilog2()).map(|k| t.create_view(&wgpu::TextureViewDescriptor { base_mip_level: k, mip_level_count: Some(1), ..Default::default() })).collect();
        Self { lati, s: [mk(d, a, a, fa), mk(d, a, a, fa)], forza: mk(d, a, a, wgpu::TextureFormat::R16Float), alt: mk(d, b, b, fh), g: t.create_view(&Default::default()), mip }
    }
}

struct Ch {
    tele: Tele,
    acqua: Acqua,
    ub: wgpu::Buffer,
    vb: wgpu::Buffer,
    /// valori mostrati: inseguono i cursori
    z: [f32; MAXP],
    gocce: Vec<Goccia>,
    schizzi: Vec<Schizzo>,
    /// quante gocce sono cadute (posti in giro), pioggia in arrivo, tempo dall'ultima lettura dello spettro
    cadute: u64,
    debito: f64,
    tsp: f64,
    sp0: [f32; 24],
    /// mezzo lato dell'acqua simulata (0 = ancora da misurare)
    r: f64,
    /// l'acqua va azzerata (texture nuove, "Calma l'acqua")
    pulita: bool,
    /// tempo delle onde, strada della corrente, giro della tinta e della camera
    tw: f64,
    to: f64,
    gt: f64,
    gc: f64,
    kick: f32,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f64 { self.z[Fluido::ix(k)] as f64 }
    fn tra(&mut self, a: f64, b: f64) -> f64 { a + self.caso.n() as f64 * (b - a) }

    /// dove cade la prossima goccia
    fn posto(&mut self, gdis: usize, c: &Camera) -> [f64; 2] {
        let a = self.zg("gar");
        let l = self.zg("dist") * c.th * a;
        let i = self.cadute;
        self.cadute += 1;
        match gdis {
            1 => { let (u, v) = (self.tra(-0.03, 0.03), self.tra(-0.03, 0.03)); c.mondo(u * l, v * l) }
            2 => { let b = i as f64 * 2.39996; c.mondo(b.cos() * l * 0.8, b.sin() * l * 0.8) }
            3 => { let n = i * 7 % 25; c.mondo(((n % 5) as f64 - 2.0) * l * 0.45, ((n / 5) as f64 - 2.0) * l * 0.45) }
            4 => c.mondo(((i * 5 % 12) as f64 / 11.0 - 0.5) * 2.0 * l * c.asp * 0.85, 0.0),
            5 => { let n = (i % 60) as f64; let b = n * 0.42; c.mondo(b.cos() * l * n / 60.0, b.sin() * l * n / 60.0) }
            6 => { let k = (self.caso.n() * 23.99).floor() as f64; c.mondo((k / 23.0 - 0.5) * 2.0 * l * c.asp * 0.85, 0.0) }
            _ => { let (u, v) = (self.tra(-1.0, 1.0) * a, self.tra(-1.0, 0.92) * a); c.punto(u, v, self.zg("dist")) }
        }
    }
    /// tocca l'acqua: spinta, anelli e schizzi. `gf`: forza con l'audio
    fn goccia(&mut self, p: [f64; 2], kr: f64, kf: f64, sch: f64, gf: f64, ss: bool) {
        let r = self.zg("gr") * kr;
        let f = self.zg("vanel") / (2.7 * r);
        let a = gf * kf * 0.11;
        if self.gocce.len() >= GOCCE {
            // al completo se ne va la piu' debole
            let j = (0..self.gocce.len()).min_by(|x, y| self.gocce[*x].a.total_cmp(&self.gocce[*y].a)).unwrap();
            if self.gocce[j].a > a { return; }
            self.gocce.remove(j);
        }
        self.gocce.push(Goccia { x: p[0], z: p[1], r, a, f, t: 0.0, vita: self.zg("anelli").max(0.5) / f });
        let nsch = self.zg("nsch");
        if !ss || sch <= 0.0 || nsch <= 0.0 { return; }
        let hv = (10.0 * self.zg("hsch")).sqrt();
        for _ in 0..(nsch * kf * self.tra(0.6, 1.3) * sch).round() as usize {
            if self.schizzi.len() >= SCHIZZI - 60 { break; }
            let (b, v, vy, rr) = (self.tra(0.0, 6.283), self.tra(0.12, 0.5) * hv, hv * self.tra(0.45, 1.0), self.tra(0.06, 0.2));
            let (s, c) = b.sin_cos();
            self.schizzi.push(Schizzo { p: [p[0] + c * r * 0.7, 0.02, p[1] + s * r * 0.7], v: [c * v, vy, s * v], r: r * rr * kf.min(1.4), cade: None });
        }
        if kf > 0.9 && nsch > 1.0 {
            let vy = hv * self.tra(0.8, 1.05);
            self.schizzi.push(Schizzo { p: [p[0], 0.0, p[1]], v: [0.0, vy, 0.0], r: r * 0.3, cade: None });
        }
    }
    fn semina(&mut self, p: &Fluido) {
        self.z = p.v;
        self.gocce.clear();
        self.schizzi.clear();
        self.pulita = false;
    }
}

pub struct Gpu {
    kit: Option<(Kit, Scena)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Scena)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
}

fn at(view: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> { crate::linee::at(view) }

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader fluido".into()).spawn(move || {
            let (a, h) = formati(&dev);
            let _ = tx.send((Kit::new(&dev, &passi(a, h)), Scena::new(&dev)));
        });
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

    /// prepara il frame del canale nella sua texture di uscita. `ear`: bassi, medi, alti, kick
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Fluido, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, scena)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let q = (p.g("res") as usize).min(3);
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][q]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("fluido"), size: size as u64 * 4, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            Ch {
                tele: Tele::new(device, dis), acqua: Acqua::new(device, LATI[q]), ub: buf(NU, wgpu::BufferUsages::UNIFORM), vb: buf(SCHIZZI * 8, wgpu::BufferUsages::STORAGE), z: p.v,
                gocce: vec![], schizzi: vec![], cadute: 0, debito: 0.0, tsp: 0.0, sp0: [0.0; 24], r: 0.0, pulita: false, tw: 0.0, to: 0.0, gt: 0.0, gc: 0.0, kick: 1.0,
                tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd, caso: Caso::new(0x2F6E_2B1D ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            }
        });
        if c.tele.dis != dis { c.tele = Tele::new(device, dis); }
        if c.acqua.lati != LATI[q] { c.acqua = Acqua::new(device, LATI[q]); c.pulita = false; }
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
        // il valore con la spinta dell'audio
        let z = c.z;
        let eff = |k: &str| {
            let (v, m) = (z[Fluido::ix(k)] as f64, mm(k));
            match k {
                "amp" | "gf" => v * (1.0 + m * 1.5),
                "scala" => v * (1.0 + m * 0.5),
                "vonde" => v * (1.0 + m * 3.0),
                "cres" => (v + m * 0.7).min(1.0),
                "warp" => v + m * 1.2,
                "pio" => v + m * 25.0,
                "luce" | "cop" => v * (1.0 + m * 0.8),
                "rim" | "bag" => v + m,
                "zoom" => v * (1.0 + m * 0.25),
                "scia" => (v + m * 0.5).min(0.98),
                "sep" => v + m * 20.0,
                _ => v,
            }
        };
        let s = reale * p.g("vel") as f64;
        c.gt = (c.gt + p.g("giro") as f64 * reale) % 360.0;
        c.tw += s * eff("vonde");
        c.to += s * c.zg("vento");
        c.gc = (c.gc + p.g("giroc") as f64 * reale) % 360.0;
        let asp = dis.0 as f64 / dis.1 as f64;
        let dist = c.zg("dist");
        let cam = camera(
            (c.zg("yaw") + c.gc + c.zg("ond") * 8.0 * (c.tw * 0.23).sin()).to_radians(),
            (c.zg("elev") + c.zg("ond") * 4.0 * (c.tw * 0.17 + 1.0).sin()).clamp(4.0, 89.5).to_radians(),
            dist, c.zg("incl").to_radians(), c.zg("fov").to_radians(), asp,
        );

        // --- gocce ---
        let (sg, ss, gdis) = (p.g("sg") > 0.0, p.g("ss") > 0.0, p.g("gdis") as usize);
        if !sg { c.gocce.clear(); }
        if !ss { c.schizzi.clear(); }
        let gf = eff("gf");
        let colpo = ear[3] > c.kick + 0.12;
        c.kick = ear[3];
        // comandi "goccia" e "dieci", e il kick: gocce grosse
        let mut grosse = if sg && colpo { p.g("gk") as usize } else { 0 };
        if c.cmd[0] != p.cmd[0] { grosse += 1; }
        if c.cmd[1] != p.cmd[1] { grosse += 10; }
        c.cmd = p.cmd;
        for _ in 0..grosse { let (q, kr) = (c.posto(gdis, &cam), c.tra(1.5, 2.1)); c.goccia(q, kr, 1.5, 1.0, gf, ss); }
        if sg {
            c.debito += eff("pio") * s;
            let mut n = 0;
            while c.debito >= 1.0 && n < 20 {
                (c.debito, n) = (c.debito - 1.0, n + 1);
                let (q, kr, kf) = (c.posto(gdis, &cam), c.tra(0.6, 1.25), c.tra(0.5, 1.1));
                if p.g("cad") > 0.0 && ss && c.schizzi.len() < SCHIZZI - 60 {
                    let r = c.zg("gr") * kr * 0.3;
                    c.schizzi.push(Schizzo { p: [q[0], dist * 0.75, q[1]], v: [0.0, -4.5, 0.0], r, cade: Some((kr, kf)) });
                } else { c.goccia(q, kr, kf, 1.0, gf, ss); }
            }
            if n >= 20 { c.debito = 0.0; }
            c.tsp += s;
            if let (6, Some(x), true) = (gdis, &self.spettro, c.tsp > 0.045) {
                c.tsp = 0.0;
                let l = dist * cam.th * c.zg("gar");
                for i in 0..24 {
                    let v = x[i * 64 / 24..(i + 1) * 64 / 24].iter().fold(0f32, |a, b| a.max(*b));
                    if v > 0.3 && v > c.sp0[i] + 0.05 {
                        let q = cam.mondo((i as f64 / 23.0 - 0.5) * 2.0 * l * asp * 0.85, c.tra(-0.04, 0.04) * l);
                        c.goccia(q, 0.8, v as f64 * 1.1, 0.3, gf, ss);
                    }
                    c.sp0[i] += (v - c.sp0[i]) * 0.35;
                }
            }
        }
        // gli schizzi volano; dove ricadono fanno un anello piccolo
        for mut x in std::mem::take(&mut c.schizzi) {
            if x.cade.is_none() { x.v[1] -= 5.0 * s; }
            for i in 0..3 { x.p[i] += x.v[i] * s; }
            if x.p[1] >= 0.0 || x.v[1] >= 0.0 { c.schizzi.push(x); continue; }
            if let Some((kr, kf)) = x.cade { c.goccia([x.p[0], x.p[2]], kr, kf, 1.0, gf, ss); }
            else if c.gocce.len() < 36 { let kr = (x.r / c.zg("gr") * 1.3).max(0.35); c.goccia([x.p[0], x.p[2]], kr, 0.16, 0.0, gf, ss); }
        }
        c.schizzi.truncate(SCHIZZI);

        // --- acqua ---
        if !std::mem::replace(&mut c.pulita, true) { for x in &c.acqua.s { let _ = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("fluido calma"), color_attachments: &[at(&x.view)], ..Default::default() }); } }
        // quanta acqua serve: fin dove arriva il quadro
        let r = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().map(|(x, y)| { let q = cam.punto(*x, *y, dist); q[0].hypot(q[1]) }).fold(0.0, f64::max);
        let r = (r * 1.04).min(dist * 2.2);
        if c.r == 0.0 { c.r = r; }
        else if (r / c.r - 1.0).abs() > 0.04 {
            kit.pass(g, RISC, &c.acqua.s[1].view, &[&c.acqua.s[0].view], &[(r / c.r) as f32, 0.0, 0.0, 0.0]);
            c.acqua.s.swap(0, 1);
            c.r = r;
        }
        let (la, lb) = c.acqua.lati;
        let dx = 2.0 * c.r / la as f64;
        let mut dati = vec![c.gocce.len() as f32, c.r as f32, 0.0, 0.0];
        for x in &mut c.gocce {
            x.t += s;
            let w = std::f64::consts::TAU * x.f;
            dati.extend([x.x, x.z, x.r.max(dx * 1.6), -x.a * w * (w * x.t).cos() * (-2.2 * x.t / x.vita).exp()].map(|v| v as f32));
        }
        dati.resize(4 + GOCCE * 4, 0.0);
        c.gocce.retain(|x| x.t < x.vita * 1.6);
        kit.pass(g, FORZA, &c.acqua.forza.view, &[], &dati);
        if s > 0.0 {
            let v = c.zg("vanel");
            let passi = (v * s / (dx * 0.6)).ceil().clamp(1.0, 14.0);
            let dt = s / passi;
            let cc = v.min(dx * 0.62 / dt);
            let u = [cc * cc * dt / (dx * dx), dt, (c.zg("visc") * 0.02 * dt / (dx * dx)).min(0.2), (-dt * 2.2 / c.zg("dur")).exp()].map(|x| x as f32);
            for _ in 0..passi as usize {
                kit.pass(g, SIM, &c.acqua.s[1].view, &[&c.acqua.s[0].view, &c.acqua.forza.view], &u);
                c.acqua.s.swap(0, 1);
            }
        }
        let amp = if p.g("sw") > 0.0 { eff("amp") } else { 0.0 };
        let hm = (amp * 2.1 + if sg { c.zg("gf") * 0.24 } else { 0.0 }).max(0.05);
        let (sv, cv) = c.zg("vdir").to_radians().sin_cos();
        let fr = 3.6 / c.zg("scala").max(0.05);
        let foc = 1.0 / (c.zg("amp") * fr * fr * 7.0 + 6.0);
        let u = [c.r, c.tw, p.g("tipo") as f64, amp, 3.6 / eff("scala").max(0.05), eff("cres"), c.zg("det"), eff("warp"), c.zg("stira"), c.zg("sim"), hm, la as f64, cv, sv, cv * c.to, sv * c.to].map(|x| x as f32);
        kit.pass(g, ONDE, &c.acqua.alt.view, &[&c.acqua.s[0].view], &u);
        kit.pass(g, GRAD, &c.acqua.mip[0], &[&c.acqua.alt.view], &[(2.0 * c.r / lb as f64) as f32, 0.0, 0.0, 0.0]);
        for k in 1..c.acqua.mip.len() { kit.pass(g, MIP, &c.acqua.mip[k], &[&c.acqua.mip[k - 1]], &[0.0; 4]); }

        // --- scena ---
        let luce = |az: f64, el: f64| { let ((sa, ca), (se, ce)) = ((cam.y + az.to_radians()).sin_cos(), el.to_radians().sin_cos()); let d = dist * 3.2; [sa * ce * d, se * d, ca * ce * d] };
        let mut u: Vec<f32> = CAMPI.iter().map(|k| match *k {
            "R" => c.r, "NG" => lb as f64, "hm" => hm * 1.001, "th" => cam.th, "asp" => asp, "pix" => 2.0 * cam.th / dis.1 as f64, "dis" => dist, "foc" => foc,
            "cop" => eff("cop").to_radians(),
            "z0" | "z1" | "z2" | "z3" => 0.0,
            k => eff(k),
        } as f32).collect();
        for v in [cam.ro, cam.cr, cam.cu, cam.cf, luce(c.zg("laz"), c.zg("lel")), luce(c.zg("laz") + 150.0, c.zg("lel") * 0.8)] { u.extend([v[0], v[1], v[2], 0.0].map(|x| x as f32)); }
        // inversione e giro di tinta sui colori, non sull'immagine
        let col = c.tinte.mix((c.zg("mix") + mm("mix")).min(1.0) as f32);
        let giro = (p.g("tinta") as f64 + c.gt + mm("tinta") * 120.0).to_radians() as f32;
        for i in 0..5 { u.extend(colore([col[i * 4], col[i * 4 + 1], col[i * 4 + 2]], giro, (p.g("inv") > 0.0) != (mm("inv") > 0.5))); }
        debug_assert_eq!(u.len(), NU);
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&u));
        if !c.schizzi.is_empty() {
            let v: Vec<[f32; 8]> = c.schizzi.iter().map(|x| [x.p[0], x.p[1], x.p[2], x.r, x.v[0], x.v[1], x.v[2], 0.0].map(|y| y as f32)).collect();
            queue.write_buffer(&c.vb, 0, bytemuck::cast_slice(&v));
        }
        {
            let b = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &scena.bgl, entries: &[
                b(0, c.ub.as_entire_binding()), b(1, wgpu::BindingResource::TextureView(&c.acqua.g)), b(2, wgpu::BindingResource::Sampler(&scena.smr)), b(3, c.vb.as_entire_binding()),
            ] });
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fluido scena"), color_attachments: &[at(&c.tele.sc.view)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &c.tele.prof.view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            r.set_bind_group(0, &bg, &[]);
            r.set_pipeline(&scena.acqua);
            r.draw(0..3, 0..1);
            if !c.schizzi.is_empty() { r.set_pipeline(&scena.gocce); r.draw(0..4, 0..c.schizzi.len() as u32); }
        }

        // --- scia, bagliore, finale ---
        let te = &mut c.tele;
        let scia = eff("scia");
        kit.pass(g, SCIA, &te.ac[1].view, &[&te.sc.view, &te.ac[0].view], &[if scia > 0.01 { scia.powf((s * 60.0).max(0.2)) as f32 } else { 0.0 }, 0.0, 0.0, 0.0]);
        te.ac.swap(0, 1);
        let (w, h) = (te.b[0].w as f32, te.b[0].h as f32);
        kit.pass(g, GIU, &te.b[0].view, &[&te.ac[0].view], &[1.0 / dis.0 as f32, 1.0 / dis.1 as f32, 0.0, 0.0]);
        kit.pass(g, MED, &te.med[0].view, &[&te.b[0].view], &[8.0, 0.0, 0.0, 0.0]);
        kit.pass(g, MED, &te.med[1].view, &[&te.med[0].view], &[1.0, 0.0, 0.0, 0.0]);
        let bag = eff("bag");
        if bag > 0.01 {
            let k = (h / 200.0).max(1.0);
            for (a, b, d) in [(0, 1, [k / w, 0.0]), (1, 2, [0.0, k / h]), (2, 1, [k * 2.4 / w, 0.0]), (1, 2, [0.0, k * 2.4 / h])] { kit.pass(g, SFO, &te.b[b].view, &[&te.b[a].view], &[d[0], d[1], 0.0, 0.0]); }
        }
        let j = mm("scossa") * 0.03;
        let (jx, jy, sem) = ((c.caso.n() as f64 - 0.5) * j, (c.caso.n() as f64 - 0.5) * j, c.caso.n());
        let u = [bag, eff("sep") * dis.0.min(dis.1) as f64 / 1080.0, z[Fluido::ix("cont")] as f64, z[Fluido::ix("grana")] as f64, z[Fluido::ix("vign")] as f64, z[Fluido::ix("lim")] as f64, sem as f64, eff("zoom"), jx, jy, dis.0 as f64, dis.1 as f64].map(|x| x as f32);
        kit.pass(g, FIN, &te.out.view, &[&te.ac[0].view, &te.b[2].view, &te.med[1].view], &u);
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.tele.out.view) }
}

/// un colore della palette, girato di tinta (radianti) e invertito nei complementari
fn colore(v: [f32; 3], a: f32, inv: bool) -> [f32; 4] {
    let mut v = v;
    if a != 0.0 {
        let (s, c) = a.sin_cos();
        let k = 0.57735;
        let d = k * (v[0] + v[1] + v[2]) * k * (1.0 - c);
        v = [v[0] * c + k * (v[2] - v[1]) * s + d, v[1] * c + k * (v[0] - v[2]) * s + d, v[2] * c + k * (v[1] - v[0]) * s + d];
    }
    if inv { let s = v[0].max(v[1]).max(v[2]) + v[0].min(v[1]).min(v[2]); v = v.map(|x| s - x); }
    let v = v.map(|x| x.clamp(0.0, 1.0));
    [v[0], v[1], v[2], 0.0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parametri() {
        let mut p = Fluido::default();
        assert_eq!((p.g("tipo"), p.g("pio"), p.g("vel"), p.g("sw")), (0.0, 1.5, 1.0, 1.0));
        p.apply(&json!({ "tipo": 9, "amp": 1, "goccia": true, "dieci": true, "gdis": 6, "col": ["#ff0000"] }));
        assert_eq!((p.g("tipo"), p.g("amp"), p.cmd, p.spettro()), (6.0, 0.4, [1, 1, 0, 0], true));
        let mut q = Fluido::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col), (p.v, p.col));
        for (k, i) in [("dbass", "amp"), ("dmid", "warp"), ("dhigh", "pio"), ("dkick", "luce")] { assert_eq!(TARGETS[q.g(k) as usize], i); }
        assert_eq!(NU % 4, 0);
    }

    #[test]
    fn camera_sull_acqua() {
        let c = camera(0.4, 33f64.to_radians(), 4.0, 0.0, 31f64.to_radians(), 16.0 / 9.0);
        // il centro del quadro guarda l'origine, i lati stanno ad angolo retto
        let o = c.punto(0.0, 0.0, 4.0);
        assert!(o[0].abs() < 1e-9 && o[1].abs() < 1e-9, "{o:?}");
        let d = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
        assert!(d(c.cr, c.cu).abs() < 1e-9 && d(c.cr, c.cf).abs() < 1e-9 && (d(c.cu, c.cu) - 1.0).abs() < 1e-9);
        // sopra l'orizzonte il punto resta a distanza finita
        assert!(camera(0.0, 0.1, 4.0, 0.0, 1.5, 1.78).punto(0.0, 1.0, 4.0)[1].abs() < 20.0);
    }

    #[test]
    fn colori_girati() {
        assert_eq!(colore([1.0, 0.0, 0.0], 0.0, true), [0.0, 1.0, 1.0, 0.0]);
        let c = colore([1.0, 0.0, 0.0], 120f32.to_radians(), false);
        assert!(c[1] > 0.99 && c[0] < 0.01, "{c:?}");
    }

    #[test]
    fn shader_validi() {
        let mut v: Vec<(String, String)> = passi(wgpu::TextureFormat::Rg32Float, wgpu::TextureFormat::R32Float).into_iter().map(|p| (p.fs.to_string(), p.src)).collect();
        v.push(("scena".into(), sorgente(&[SH_BIC, SH_LUCE, SH_SCENA])));
        v.push(("gocce".into(), sorgente(&[SH_LUCE, SH_GOC])));
        for (n, s) in v {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
    }
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_fluido -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn misura_fluido() {
        let (dev, q) = crate::tessuto::misure::device();
        let t0 = Instant::now();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        eprintln!("shader pronti in {} ms", t0.elapsed().as_millis());
        for (name, v) in [
            ("acqua nera", json!({})),
            ("acqua, 4K pieno", json!({ "res": 3 })),
            ("mare", json!({ "tipo": 1, "det": 4, "elev": 22 })),
            ("bolle", json!({ "tipo": 5 })),
            ("pioggia fitta", json!({ "pio": 40, "cad": 1, "nsch": 40 })),
        ] {
            let mut p = Fluido::default();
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
            serie(30);
            let best = (0..3).map(|_| serie(20)).fold(f64::MAX, f64::min);
            eprintln!("fluido {name:18} 3840x2160 {best:6.2} ms");
        }
    }
}
