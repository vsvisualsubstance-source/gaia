//! Veli (24/12/2026): "Tessuto Veli v3" (pagina WebGL2 di Mauro) portata nel motore come generatore
//! "veli". Uno o piu' veli di punti (fino a tre milioni) piegati da un rumore: otto forme di partenza,
//! pieghe, strappi, nodi che stringono, buchi; si vedono come punti, fili o trama, sommati come luce.
//! Poi scia, mosh (i blocchi seguono il moto stimato dell'immagine), bagliore e freno al bianco.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "veli" in ch.set). L'audio viene dalle bande
//! del motore (niente snare) e parte a zero. Non ci sono mouse, SVG e "comandi a colpi".
//!
//! Rispetto alla pagina, a parita' d'immagine: colore e luce di ogni punto si calcolano una volta in
//! un passaggio loro (non a ogni vertice), un punto e' un triangolo solo, i punti
//! si disegnano a quadretti e in un formato piu' leggero, il moto del mosh si stima una
//! volta per blocco (non per ogni pixel). I fili che escono dalla vista o entrano in un buco si
//! spengono dove sono: nella pagina tiravano una riga verso l'angolo. Gli shader si preparano fuori
//! dal ciclo.

use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Passo, Tinte, Tx, MAXP};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 81] = [
    n("forma", 0.0, 0.0, 7.0), n("formaB", 2.0, 0.0, 7.0), f("fus", 0.0, 0.0, 1.0), f("morf", 4.0, 0.0, 15.0), n("veli", 3.0, 1.0, 6.0),
    f("dv", 0.7, 0.0, 3.0), f("larg", 0.85, 0.2, 3.0), f("amp", 1.0, 0.0, 3.0), f("fr", 0.8, 0.1, 4.0), f("piega", 1.1, 0.0, 3.0),
    f("ruv", 0.55, 0.0, 2.0), f("all", 1.8, 0.3, 5.0), f("strap", 1.2, 0.0, 4.0), f("pizz", 0.35, 0.0, 1.0), f("tw", 0.0, -2.0, 2.0),
    f("dis", 0.0, 0.0, 2.0), n("copie", 1.0, 1.0, 8.0),
    // Materia. modo: 0 punti, 1 fili, 2 trama, 3 punti e fili
    n("modo", 0.0, 0.0, 3.0), n("np", 640.0, 40.0, 1600.0), n("n", 340.0, 10.0, 1000.0), f("spess", 1.9, 0.3, 14.0), f("prosp", 0.45, 0.0, 1.0),
    f("irr", 0.35, 0.0, 2.0), f("buchi", 0.12, 0.0, 1.0), n("fsal", 4.0, 1.0, 20.0), f("luce", 0.6, 0.0, 1.0), f("imp", 0.0, 0.0, 1.0), f("scin", 0.15, 0.0, 1.0),
    // Movimento
    f("speed", 0.9, 0.0, 3.0), f("evo", 0.5, 0.0, 3.0), f("vel", 0.35, -3.0, 3.0), f("onda", 0.8, 0.0, 3.0),
    // Camera
    f("yaw", 0.0, -180.0, 180.0), f("pit", 8.0, -89.0, 89.0), f("rol", 0.0, -180.0, 180.0), f("dist", 2.9, 0.2, 12.0), f("fov", 58.0, 15.0, 120.0),
    f("lat", 0.75, -3.0, 3.0), f("orb", 0.0, -60.0, 60.0), f("gir", 0.0, -60.0, 60.0), f("vaga", 0.35, 0.0, 1.0), f("fuoco", 2.9, 0.2, 12.0), f("sfoc", 0.12, 0.0, 2.0),
    // Mosh (mon = la spunta della pagina)
    n("mon", 1.0, 0.0, 1.0), f("mosh", 0.1, 0.0, 1.0), f("mbl", 24.0, 4.0, 160.0), f("mtr", 1.6, 0.0, 6.0), f("mdur", 1.2, 0.05, 8.0), f("mlab", 0.35, 0.0, 1.0), f("mrit", 0.12, 0.0, 1.0),
    // Scia e luce
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 1.0, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.25, 0.0, 2.0), f("nucleo", 0.1, 0.0, 1.0),
    f("inte", 1.35, 0.1, 4.0), f("freno", 0.45, 0.0, 1.0), f("neb", 0.15, 0.0, 2.0),
    // Colore. inv: 0 nessuna, 1 negativo, 2 tinta complementare, 3 solo luce
    f("cvar", 0.6, 0.0, 1.0), f("cmac", 1.0, 0.1, 3.0), f("csep", 0.5, 0.0, 1.0), f("cre", 0.35, 0.0, 1.0), n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0),
    f("sat", 1.15, 0.0, 2.0), f("contr", 1.0, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5), f("lim", 0.4, 0.0, 1.0), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0),
    // Palette
    f("mix", 0.0, 0.0, 1.0), f("dis2", 2.0, 0.0, 10.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 23.0), f("abass", 0.0, 0.0, 1.0), n("dmid", 23.0, 0.0, 23.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 10.0, 0.0, 23.0), f("ahigh", 0.0, 0.0, 1.0), n("dkick", 6.0, 0.0, 23.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 24] = ["", "amp", "vel", "spess", "inte", "piega", "strap", "pizz", "dis", "buchi", "imp", "zoom", "rot", "scossa", "bag", "scia", "mosh", "cre", "cvar", "tinta", "inv", "mix", "fus", "spe"];
/// "Spettro nel velo"
pub const SPE: usize = 23;
fn ti(k: &str) -> usize { TARGETS.iter().position(|t| *t == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    const COL_A: &'static [&'static str] = &["#efe6f4", "#ff2a6e", "#5a16ff", "#ff38e8", "#000000"];
    const COL_B: &'static [&'static str] = &["#f4ece2", "#ff5a10", "#ffa000", "#ff2c60", "#000000"];
    const CMD: &'static [&'static str] = &["taglio"];
}
pub type Veli = Pag<D>;

/// lato massimo della texture delle posizioni e punti massimi, come nella pagina
const MAXR: u32 = 4096;
const MAXT: u32 = 3_000_000;
/// storia dell'audio: 256 passi da un sessantesimo; per ognuno ampiezza, strappi e 64 fasce
const MAXH: usize = 256;
const RIGA: usize = 66;

/// numeri dello shader, uno per nome; poi le righe della camera, l'occhio e i colori
const CAMPI: [&str; 46] = [
    "head", "np", "nr", "nv", "g0", "g1", "mo", "Ts", "S", "tp", "F", "asp", "px", "rx", "ry", "rest", // calcolati
    "formaB", "fus", "larg", "dv", "amp", "fr", "piega", "ruv", "all", "strap", "pizz", "tw", "dis", "irr", "onda", "cmac", "csep", "buchi",
    "spess", "prosp", "fuoco", "sfoc", "neb", "luce", "imp", "scin", "cvar", "cre", "fsal", "spe",
];
const NVEC: usize = 3 + 1 + 5;
const NU: usize = CAMPI.len().next_multiple_of(4) + NVEC * 4;
/// lato dei quadretti in cui si disegnano i punti (anche nello shader)
const QL: u32 = 16;
/// disegni al massimo in un frame: otto copie per punti, fili e fili di traverso
const MAXD: usize = 24;
const PASSO_D: u64 = 256;

const SH_GEN: &str = r#"
@group(0) @binding(1) var<storage, read> H: array<f32>;
const PI = 3.14159265;
fn h3(q: vec3<f32>) -> vec3<f32> { var p = fract(q * vec3<f32>(0.1031, 0.1030, 0.0973)); p += dot(p, p.yxz + 33.33); return fract((p.xxy + p.yxx) * p.zyx) * 2.0 - 1.0; }
fn n3(p: vec3<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = mix(mix(h3(i), h3(i + vec3<f32>(1.0, 0.0, 0.0)), w.x), mix(h3(i + vec3<f32>(0.0, 1.0, 0.0)), h3(i + vec3<f32>(1.0, 1.0, 0.0)), w.x), w.y);
    let b = mix(mix(h3(i + vec3<f32>(0.0, 0.0, 1.0)), h3(i + vec3<f32>(1.0, 0.0, 1.0)), w.x), mix(h3(i + vec3<f32>(0.0, 1.0, 1.0)), h3(i + vec3<f32>(1.0, 1.0, 1.0)), w.x), w.y);
    return mix(a, b, w.z);
}
const M = mat3x3<f32>(0.0, 0.8, 0.6, -0.8, 0.36, -0.48, -0.6, -0.48, 0.64);
fn md(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn riga(d: f32) -> i32 { return i32(md(u.head - d + 1024.0, 256.0)) * 66; }
fn sto(d: f32) -> vec2<f32> {
    let i = floor(d);
    let a = riga(i);
    let b = riga(i + 1.0);
    return mix(vec2<f32>(H[a], H[a + 1]), vec2<f32>(H[b], H[b + 1]), d - i);
}
fn spt(x0: f32, d: f32) -> f32 {
    let x = clamp(x0, 0.0, 1.0) * 63.0;
    let i = i32(x);
    let r = riga(floor(d)) + 2;
    return mix(H[r + i], H[r + min(i + 1, 63)], ss(0.0, 1.0, x - f32(i)));
}
// forma di partenza, prima delle pieghe; dr = verso in cui spinge lo spettro
struct B { p: vec3<f32>, dr: vec3<f32> };
fn base(g: f32, s: vec2<f32>, k: f32) -> B {
    let c = s - 0.5;
    let o = (k - (u.nv - 1.0) * 0.5) * u.dv;
    let larg = u.larg;
    var r: B;
    r.dr = vec3<f32>(0.0, 1.0, 0.0);
    if (g < 0.5) { r.dr = normalize(vec3<f32>(0.0, 0.6, 0.8)); r.p = vec3<f32>(c.x * 6.2 * larg, c.y * 3.2 * larg, o); return r; }
    if (g < 1.5) { r.p = vec3<f32>(c.x * 7.5 * larg, -0.45 + o, c.y * 6.0 * larg); return r; }
    if (g < 2.5) {
        let a = s.y * 2.0 * PI;
        let q = 0.85 * larg * (1.0 + o * 0.7) * (1.0 - 0.35 * cos(c.x * PI * 2.0) * 0.6);
        r.dr = vec3<f32>(0.0, cos(a), sin(a));
        r.p = vec3<f32>(c.x * 5.6 * larg, 0.0, 0.0) + r.dr * q;
        return r;
    }
    if (g < 3.5) {
        let a = s.x * 2.0 * PI;
        let b = acos(clamp(1.0 - 2.0 * s.y, -1.0, 1.0));
        r.dr = vec3<f32>(sin(b) * cos(a), cos(b), sin(b) * sin(a));
        r.p = r.dr * 1.15 * larg * (1.0 + o * 0.7);
        return r;
    }
    if (g < 4.5) {
        let a = s.x * 2.0 * PI;
        let b = s.y * 2.0 * PI;
        let q = vec3<f32>(cos(a), 0.0, sin(a));
        r.dr = q * cos(b) + vec3<f32>(0.0, sin(b), 0.0);
        r.p = (q * 1.25 + r.dr * 0.42 * (1.0 + o)) * larg;
        return r;
    }
    if (g < 5.5) {
        let a = s.x * 5.0 * PI + k * 2.1;
        let q = (0.15 + 1.75 * s.x) * larg;
        r.p = vec3<f32>(cos(a) * q, c.y * 1.5 * larg + o * 0.4, sin(a) * q);
        return r;
    }
    if (g < 6.5) {
        var p = vec3<f32>(c.x * 3.4, c.y * 3.4, 0.6 * sin(3.0 * s.x + k));
        let T = u.Ts;
        let q = vec4<f32>(1.45 + 0.3 * sin(T * 0.31 + k), -1.55 + 0.25 * sin(T * 0.23 + 1.0), 1.2 + 0.35 * sin(T * 0.19 + 2.0), 0.9 + 0.3 * sin(T * 0.27 + k * 2.0));
        for (var i = 0; i < 3; i++) {
            p = vec3<f32>(sin(q.x * p.y) + q.z * cos(q.x * p.z) * 0.7, sin(q.y * p.x) + q.w * cos(q.y * p.z) * 0.7, sin(q.z * p.x) * 0.9 + cos(q.w * p.y) * 0.6);
        }
        r.dr = normalize(p + 0.001);
        r.p = p * vec3<f32>(0.95, 0.7, 0.75) * larg * (1.0 + o * 0.25);
        return r;
    }
    let f = s.y * 11.0;
    let i = min(floor(f), 10.0);
    let v = f - i;
    let h = h3(vec3<f32>(i * 3.1 + 1.0, k * 5.7 + 2.0, 4.0));
    let a = c.x * 3.0 * h.z + h.x * 6.0;
    r.p = vec3<f32>(c.x * 6.4 * larg, h.x * 0.95 + (v - 0.5) * 0.34 * cos(a), h.y * 0.9 + (v - 0.5) * 0.34 * sin(a) + o * 0.5) * vec3<f32>(1.0, larg, larg);
    return r;
}
fn nodo(i: f32, k: f32) -> vec3<f32> {
    let r = h3(vec3<f32>(i * 7.3 + 2.0, k * 3.1 + 5.0, 9.0));
    return vec3<f32>(r.x * 2.2, r.y * 0.9, r.z * 0.8) * u.larg + 0.45 * n3(vec3<f32>(i * 4.0, k * 2.0, u.Ts * 0.35));
}
struct GO { @location(0) p: vec4<f32>, @location(1) a: vec4<f32> };
@fragment fn fs_gen(i0: VOut) -> GO {
    let i = floor(i0.pos.xy);
    let k = floor(i.y / u.nr);
    let v = i.y - k * u.nr;
    let T = u.Ts;
    var s = vec2<f32>(i.x / (u.np - 1.0), v / (u.nr - 1.0));
    if (u.irr > 0.0) { s = clamp(s + h3(vec3<f32>(i, 3.0)).xy * u.irr * 0.5 / vec2<f32>(u.np - 1.0, u.nr - 1.0), vec2<f32>(0.0), vec2<f32>(1.0)); }
    var b = base(u.g1, s, k);
    if (u.mo < 1.0) { let q = base(u.g0, s, k); b.p = mix(q.p, b.p, u.mo); b.dr = mix(q.dr, b.dr, u.mo); }
    if (u.fus > 0.0) { let q = base(u.formaB, s, k); b.p = mix(b.p, q.p, u.fus); b.dr = mix(b.dr, q.dr, u.fus); }
    var p = b.p;
    let dl = min(length((s - 0.5) * vec2<f32>(1.6, 1.0)) * u.onda * 60.0, 253.0);
    let h = sto(dl);
    let q = (p * vec3<f32>(1.0 / u.all, 1.0, 1.0) + vec3<f32>(u.S, 0.0, 0.0)) * u.fr + vec3<f32>(k * 3.7, k * 1.9, T * 0.35 + k * 5.3);
    let w = n3(q * 0.6 + vec3<f32>(0.0, T * 0.21, 0.0));
    let w2 = n3(M * q * 0.95 + u.piega * 1.25 * w + vec3<f32>(T * 0.17));
    var d = 0.5 * w + 0.95 * w2;
    if (u.ruv > 0.0) {
        let a = n3(q * 2.1 + w2 * u.piega * 0.9 + T * 0.25);
        let c = n3(M * q * 4.4 + a * u.piega * 0.6);
        d += u.ruv * (0.42 * a + 0.19 * c + 0.085 * n3(q * 9.3 + c));
    }
    p += d * u.amp * (1.0 + h.x * 0.7) * vec3<f32>(1.05, 0.95, 1.0);
    let st = u.strap + h.y * 1.6;
    if (st > 0.0) {
        let a = n3(M * q * 1.35 + w * u.piega * 0.5 + 40.0);
        let e = pow(clamp(a.x * 1.55, 0.0, 1.0), 3.0);
        p += normalize(vec3<f32>(a.y * 1.1, a.z * 2.4, w.z) + 1e-4) * e * st * 1.25;
        d.x += e * st * 0.4;
    }
    if (u.pizz > 0.0) {
        for (var j = 0; j < 5; j++) {
            let c = nodo(f32(j), k) - p;
            p += c * min(u.pizz * 1.1, 1.15) * exp(-dot(c, c) * (1.3 + h1(f32(j) + k * 9.0) * 1.4));
        }
    }
    if (u.spe > 0.0) { p += b.dr * spt(abs(s.x - 0.5) * 2.0, dl) * u.spe * 0.7; }
    if (u.tw != 0.0) { let a = u.tw * p.x; let yz = mat2x2<f32>(cos(a), sin(a), -sin(a), cos(a)) * p.yz; p = vec3<f32>(p.x, yz); }
    if (u.dis > 0.0) { p += u.dis * 0.13 * n3(p * 8.0 + T * 4.0); }
    let m = n3(q * 0.8 / u.cmac + w2 * 0.7 + 70.0);
    let f = (h1(k * 3.3 + 1.0) - 0.5) * 1.6 * u.csep;
    var al = 1.0;
    if (u.buchi > 0.0) { let c = n3(M * q * 1.7 + w2 + 110.0); al = ss(u.buchi * 1.1 - 0.1, u.buchi * 1.1 + 0.05, c.x * 0.7 + 0.3 * c.y + 0.62); }
    var o: GO;
    o.p = vec4<f32>(p, 1.0);
    o.a = vec4<f32>(m.x + f, m.y + f * 0.7 * (md(k, 2.0) * 2.0 - 1.0), d.x, al);
    return o;
}
"#;

/// colore e luce di ogni punto, prima della distanza
const SH_ASP: &str = r#"
@group(0) @binding(2) var A: texture_2d<f32>;
@group(0) @binding(3) var B: texture_2d<f32>;
@fragment fn fs_asp(i0: VOut) -> @location(0) vec4<f32> {
    let i = vec2<i32>(i0.pos.xy);
    let b = textureLoad(B, i, 0);
    if (b.w < 0.01) { return vec4<f32>(0.0); }
    let a = textureLoad(A, i, 0).xyz;
    let L = i32(u.nr);
    let e1 = textureLoad(A, i + vec2<i32>(select(-1, 1, i.x + 1 < i32(u.np)), 0), 0).xyz - a;
    let e2 = textureLoad(A, i + vec2<i32>(0, select(-1, 1, i.y % L + 1 < L)), 0).xyz - a;
    let den = 1.0 / (1.0 + length(cross(e1, e2)) / u.rest * 1.4);
    let z = (1.0 - 2.0 * u.cvar) * 0.62;
    var q = ss(z - 0.13, z + 0.13, b.x);
    if (u.cvar <= 0.0) { q = 0.0; }
    if (u.cvar >= 1.0) { q = 1.0; }
    var c = mix(u.C[0].rgb, mix(u.C[1].rgb, u.C[2].rgb, ss(-0.08, 0.3, b.y)), q);
    c = mix(c, u.C[3].rgb, u.cre * ss(0.55, 0.92, den));
    var I = b.w * mix(1.0, 0.32 + 2.9 * den * den, u.luce);
    let x = vec2<f32>(i);
    let r = h1(x.x * 0.731 + x.y * 1.37 + 7.0);
    if (u.scin > 0.0) { I *= mix(1.0, 0.25 + 2.2 * pow(0.5 + 0.5 * sin(u.tp * (2.0 + 7.0 * r) + r * 90.0), 4.0), u.scin); }
    if (u.imp > 0.0) {
        let hh = h1(x.y * 1.7 + 3.0);
        let v = fract(x.x / u.np - u.tp * (0.12 + 0.3 * h1(x.y + 8.0)) + hh * 9.0);
        if (hh < u.imp * 1.2) { I *= 1.0 + 9.0 * pow(v, 22.0) * u.imp; }
    }
    return vec4<f32>(c, I);
}
"#;

const SH_DIS: &str = r#"
struct G { rx: f32, ry: f32, modo: f32, inte: f32 };
@group(0) @binding(1) var A: texture_2d<f32>;
@group(0) @binding(2) var B: texture_2d<f32>;
@group(0) @binding(3) var<uniform> g: G;
const NEAR = 0.05;
fn vista(q: vec3<f32>) -> vec3<f32> {
    let p = vec3<f32>(g.rx * q.x - g.ry * q.y, g.ry * q.x + g.rx * q.y, q.z) - u.eye.xyz;
    return vec3<f32>(dot(u.V[0].xyz, p), dot(u.V[1].xyz, p), dot(u.V[2].xyz, p));
}
// grandezza (x) e luce (y) di un punto alla distanza D
fn punto(D: f32, i0: f32) -> vec2<f32> {
    let w = max(u.spess * u.px * mix(1.0, clamp(u.fuoco / D, 0.2, 6.0), u.prosp), 0.3);
    let co = u.sfoc * u.px * 16.0 * min(abs(1.0 - u.fuoco / D), 2.5);
    var W = sqrt(w * w + co * co);
    var I = g.inte * w * w / (W * W);
    if (W < 1.0) { I *= W * W; W = 1.0; }
    return vec2<f32>(min(W, 60.0), I * i0 * exp(-u.neb * max(D - u.fuoco * 0.5, 0.0) * 0.8) * ss(NEAR, 0.5, D));
}
struct PO { @builtin(position) pos: vec4<f32>, @location(0) @interpolate(flat) vc: vec4<f32>, @location(1) d: vec2<f32>, @location(2) @interpolate(flat) r: f32 };
// un triangolo per punto: il cerchio ci sta dentro giusto
@vertex fn vs_punto(@builtin(vertex_index) v: u32) -> PO {
    var o: PO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let N = u32(u.np);
    let k = v / 3u;
    // a quadretti del velo: i vicini cadono vicini anche sullo schermo, e la scheda scrive molto meno
    let QL = 16u;
    let nq = (N + QL - 1u) / QL;
    let z = k / (QL * QL);
    let c = k % (QL * QL);
    let i = vec2<u32>(z % nq * QL + c % QL, z / nq * QL + c / QL);
    if (i.x >= N || i.y >= u32(u.nr * u.nv)) { return o; }
    let b = textureLoad(B, i, 0);
    if (b.a <= 0.0) { return o; }
    let q = vista(textureLoad(A, i, 0).xyz);
    let D = -q.z;
    if (D < NEAR) { return o; }
    let w = punto(D, b.a);
    if (w.y < 0.0012) { return o; }
    let R = w.x * 0.5 + 0.5;
    var t = array<vec2<f32>, 3>(vec2<f32>(-1.7320508, -1.0), vec2<f32>(1.7320508, -1.0), vec2<f32>(0.0, 2.0));
    o.d = t[v % 3u] * R;
    // la pagina ha la y in su: la riga 0 della texture e' in basso
    o.pos = vec4<f32>(q.x * u.F / u.asp + o.d.x * 2.0 / u.rx * D, -q.y * u.F - o.d.y * 2.0 / u.ry * D, D - NEAR, D);
    o.vc = vec4<f32>(b.rgb * w.y, 1.0);
    o.r = R;
    return o;
}
@fragment fn fs_punto(i: PO) -> @location(0) vec4<f32> {
    let a = min(i.r - length(i.d), 1.0);
    if (a <= 0.0) { discard; }
    return vec4<f32>(i.vc.rgb * a, 1.0);
}
struct FI { @builtin(position) pos: vec4<f32>, @location(0) vc: vec3<f32> };
// modo 1: fili lungo le righe, 2: lungo le colonne
@vertex fn vs_filo(@builtin(vertex_index) v: u32) -> FI {
    let N = i32(u.np);
    let L = i32(u.nr);
    let K = i32(u.fsal);
    let e = i32(v & 1u);
    let s = i32(v >> 1u);
    var i: vec2<i32>;
    var j = vec2<i32>(1, 0);
    if (g.modo < 1.5) {
        i = vec2<i32>(s % (N - 1) + e, s / (N - 1) * K);
        if (i.x + 1 >= N) { j.x = -1; }
    } else {
        let c = (N - 1) / K + 1;
        let z = s / (L - 1);
        i = vec2<i32>(z % c * K, z / c * L + s % (L - 1) + e);
        j = vec2<i32>(0, select(-1, 1, i.y % L + 1 < L));
    }
    let a = textureLoad(A, i, 0).xyz;
    let b = textureLoad(B, i, 0);
    let q = vista(a);
    let D = -q.z;
    var o: FI;
    o.pos = vec4<f32>(q.x * u.F / u.asp, -q.y * u.F, D - NEAR, D);
    if (D < NEAR || b.a <= 0.0) { return o; }
    let I = punto(D, b.a).y * 0.55 * min(u.spess * u.px * 0.6, 2.2) / (1.0 + length(textureLoad(A, i + j, 0).xyz - a) * 6.0);
    if (I >= 0.0012) { o.vc = b.rgb * I; }
    return o;
}
@fragment fn fs_filo(i: FI) -> @location(0) vec4<f32> { return vec4<f32>(i.vc, 1.0); }
"#;

const SH_SCIA: &str = r#"
struct U { dec: f32, zo: f32, ro: f32, asp: f32 };
@fragment fn fs_scia(i: VOut) -> @location(0) vec4<f32> {
    let ax = vec2<f32>(u.asp, 1.0);
    let p = mat2x2<f32>(cos(u.ro), sin(u.ro), -sin(u.ro), cos(u.ro)) * ((i.uv - 0.5) * ax) / u.zo / ax + 0.5;
    let q = tx(B, smp, p).rgb * step(abs(p.x - 0.5), 0.5) * step(abs(p.y - 0.5), 0.5);
    return vec4<f32>(max(tx(A, smp, i.uv).rgb, q * u.dec - 0.0008), 1.0);
}
"#;
/// moto di ogni blocco, un pixel per blocco: minimi quadrati tra il fotogramma sfocato di ora (A) e
/// quello di prima (B)
const SH_MOTO: &str = r#"
struct U { bx: f32, by: f32, mtr: f32, z: f32 };
fn l(c: vec4<f32>) -> f32 { return dot(c.rgb, vec3<f32>(0.4, 0.4, 0.3)); }
@fragment fn fs_moto(i: VOut) -> @location(0) vec4<f32> {
    let bs = vec2<f32>(u.bx, u.by);
    let bc = i.pos.xy * bs;
    let t = 1.0 / vec2<f32>(textureDimensions(A));
    let e = max(bs * 0.5, 2.0 * t);
    var xx = 2e-5; var xy = 0.0; var yy = 2e-5; var xt = 0.0; var yt = 0.0;
    for (var y = -1; y < 2; y++) { for (var x = -1; x < 2; x++) {
        let p = bc + vec2<f32>(f32(x), f32(y)) * e;
        let gx = l(tx(A, smp, p + vec2<f32>(t.x, 0.0))) - l(tx(A, smp, p - vec2<f32>(t.x, 0.0)));
        let gy = l(tx(A, smp, p + vec2<f32>(0.0, t.y))) - l(tx(A, smp, p - vec2<f32>(0.0, t.y)));
        let dt = l(tx(A, smp, p)) - l(tx(B, smp, p));
        xx += gx * gx; xy += gx * gy; yy += gy * gy; xt += gx * dt; yt += gy * dt;
    } }
    let de = max(xx * yy - xy * xy, 1e-12);
    let mv = -2.0 * vec2<f32>(yy * xt - xy * yt, xx * yt - xy * xt) / de;
    return vec4<f32>(clamp(mv, vec2<f32>(-6.0), vec2<f32>(6.0)) * t * u.mtr, 0.0, 1.0);
}
"#;
const SH_MOSH: &str = r#"
struct U { bx: f32, by: f32, mosh: f32, mdur: f32, mlab: f32, mrit: f32, tm: f32, z: f32 };
@fragment fn fs_mosh(i: VOut) -> @location(0) vec4<f32> {
    let id = floor(i.uv / vec2<f32>(u.bx, u.by));
    let r = h1(id.x * 1.31 + id.y * 17.7 + 2.0);
    let r2 = h1(id.x * 3.7 + id.y * 9.1 + floor(u.tm / u.mdur + r * 7.0) * 5.3);
    let cur = tx(A, smp, i.uv).rgb;
    if (r2 > u.mosh) { return vec4<f32>(cur, 1.0); }
    let p = i.uv - textureLoad(D, vec2<i32>(id), 0).xy;
    if (p.x < 0.0 || p.y < 0.0 || p.x > 1.0 || p.y > 1.0) { return vec4<f32>(cur, 1.0); }
    var q = tx(B, smp, p).rgb;
    if (u.mlab > 0.0) {
        let x = 2.0 / vec2<f32>(textureDimensions(B));
        let a = (tx(B, smp, p + vec2<f32>(x.x, 0.0)).rgb + tx(B, smp, p - vec2<f32>(x.x, 0.0)).rgb + tx(B, smp, p + vec2<f32>(0.0, x.y)).rgb + tx(B, smp, p - vec2<f32>(0.0, x.y)).rgb) * 0.25;
        q = clamp(q + u.mlab * 0.45 * (q - a), vec3<f32>(0.0), max(q, vec3<f32>(1.6)));
    }
    return vec4<f32>(mix(q * 0.994, cur, u.mrit * u.mrit * 0.5), 1.0);
}
"#;
const SH_SHOW: &str = r#"
struct U { freno: f32, bag: f32, nucleo: f32, sat: f32, con: f32, lum: f32, tin: f32, sd: f32, im: f32, iq: f32, a: f32, b: f32, fondo: vec4<f32>, tl: vec4<f32> };
@fragment fn fs_show(i: VOut) -> @location(0) vec4<f32> {
    // la pagina ha la y in su
    let uv = vec2<f32>(i.uv.x, 1.0 - i.uv.y);
    var c = tx(A, smp, uv).rgb;
    let b1 = tx(B, smp, uv).rgb;
    let b2 = tx(D, smp, uv).rgb;
    let lb = b1 * 0.65 + b2 * 0.35;
    c += u.bag * (b1 * 1.1 + b2 * 1.3);
    // freno: dove la luce attorno e' chiara e poco colorata l'esposizione scende, restano i filamenti
    let bw = min(lb.r, min(lb.g, lb.b));
    let bm = max(lb.r, max(lb.g, lb.b));
    c /= 1.0 + u.freno * (7.0 * max(bw - 0.05, 0.0) + 1.6 * max(bm - 0.3, 0.0));
    var m = max(c.r, max(c.g, c.b));
    var k = m;
    if (m >= 0.6) { k = 0.6 + 0.4 * (1.0 - exp(-(m - 0.6) / 0.4)); }
    if (m > 0.0) { c = c / m * k; }
    c = mix(c, vec3<f32>(k), u.nucleo * (1.0 - exp(-max(m - 1.0, 0.0) * 0.5)));
    c += u.fondo.rgb * (1.0 - k);
    c = max(hue(c, u.tin), vec3<f32>(0.0));
    c = max(mix(vec3<f32>(dot(c, vec3<f32>(0.3, 0.59, 0.11))), c, u.sat), vec3<f32>(0.0));
    c = pow(c, vec3<f32>(u.con)) * u.lum;
    c = inverti(c);
    m = max(c.r, max(c.g, c.b));
    if (m > 1.0) { c /= m; }
    c = bia(c, u.tl.w, u.tl.rgb);
    return vec4<f32>(c + (h1(dot(i.pos.xy, vec2<f32>(1.37, 113.7)) + u.sd) - 0.5) / 255.0, 1.0);
}
"#;

// passaggi, nell'ordine di `passi`
const SCIA: usize = 0;
const MOTO: usize = 1;
const MOSH: usize = 2;
const GIU: usize = 3;
const BLUR: usize = 4;
const SHOW: usize = 5;
const OUTF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const F16: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const F32: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// formato in cui si sommano i punti. Il costo e' tutto memoria (ogni punto scrive in un posto suo):
/// quattro byte per pixel invece di otto quasi dimezzano i punti, senza differenze visibili
fn somma_fmt(device: &wgpu::Device) -> wgpu::TextureFormat {
    if device.features().contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE) { wgpu::TextureFormat::Rg11b10Ufloat } else { F16 }
}

fn passi() -> Vec<Passo> {
    let p = pagina::passo;
    vec![
        p("fs_scia", &[SH_SCIA], 2, F16), p("fs_moto", &[SH_MOTO], 2, F16), p("fs_mosh", &[SH_MOSH], 3, F16),
        p("fs_giu", &[pagina::SH_GIU], 1, F16), p("fs_blur", &[pagina::SH_BLUR], 1, F16), p("fs_show", &[pagina::COLORE, SH_SHOW], 3, OUTF),
    ]
}
fn sorgente(src: &str) -> String {
    let mut s = String::from("struct U {\n");
    for c in CAMPI { s += &format!("    {c}: f32,\n"); }
    for k in CAMPI.len()..CAMPI.len().next_multiple_of(4) { s += &format!("    vuoto{k}: f32,\n"); }
    s += "    V: array<vec4<f32>, 3>,\n    eye: vec4<f32>,\n    C: array<vec4<f32>, 5>,\n};\n@group(0) @binding(0) var<uniform> u: U;\n";
    s + pagina::VS + pagina::BASE + src
}

/// i passaggi che non sono a tutto quadro: posizioni, aspetto, punti e fili
struct Velo {
    /// posizioni, aspetto, disegno
    bgl: [wgpu::BindGroupLayout; 3],
    posi: wgpu::RenderPipeline,
    asp: wgpu::RenderPipeline,
    punti: wgpu::RenderPipeline,
    fili: wgpu::RenderPipeline,
}
impl Velo {
    fn new(device: &wgpu::Device) -> Self {
        let (v, f) = (wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT);
        let e = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let tex = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let uni = |has_dynamic_offset| wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset, min_binding_size: None };
        let sto = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
        let bgl = [vec![e(0, f, uni(false)), e(1, f, sto)], vec![e(0, f, uni(false)), e(2, f, tex), e(3, f, tex)], vec![e(0, v, uni(false)), e(1, v, tex), e(2, v, tex), e(3, v, uni(true))]]
            .map(|x| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("veli"), entries: &x }));
        let m = [SH_GEN, SH_ASP, SH_DIS].map(|s| device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("veli"), source: wgpu::ShaderSource::Wgsl(sorgente(s).into()) }));
        let piano = |fmt| Some(wgpu::ColorTargetState { format: fmt, blend: None, write_mask: wgpu::ColorWrites::ALL });
        let c = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let somma = [Some(wgpu::ColorTargetState { format: somma_fmt(device), blend: Some(wgpu::BlendState { color: c, alpha: c }), write_mask: wgpu::ColorWrites::ALL })];
        let pipe = |k: usize, vs: &str, fs: &str, topology, targets: &[Option<wgpu::ColorTargetState>]| {
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl[k])], ..Default::default() });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m[k], entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m[k], entry_point: Some(fs), compilation_options: Default::default(), targets }),
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let tri = wgpu::PrimitiveTopology::TriangleList;
        let posi = pipe(0, "vs_full", "fs_gen", tri, &[piano(F32), piano(F16)]);
        let asp = pipe(1, "vs_full", "fs_asp", tri, &[piano(F16)]);
        let punti = pipe(2, "vs_punto", "fs_punto", tri, &somma);
        let fili = pipe(2, "vs_filo", "fs_filo", wgpu::PrimitiveTopology::LineList, &somma);
        Self { bgl, posi, asp, punti, fili }
    }
}

// texture di disegno: a piena misura, a un quarto, a un sedicesimo, a un ottavo, una casella per blocco
const TS: usize = 0;
const TA: usize = 1;
const TB: usize = 2;
const TH: usize = 3;
const TH1: usize = 4;
const TG: usize = 5;
const TG1: usize = 6;
const TL: usize = 7;
const TL1: usize = 8;
const TM: usize = 9;
const TM1: usize = 10;
const TMT: usize = 11;
const TQ: usize = 12;
const NT: usize = 13;

struct Ch {
    t: [Option<Tx>; NT],
    /// posizioni, attributi, aspetto
    punti: Option<[Tx; 3]>,
    ub: wgpu::Buffer,
    gb: wgpu::Buffer,
    sb: wgpu::Buffer,
    storia: Vec<f32>,
    /// la storia non e' tutta a zero
    suona: usize,
    testa: usize,
    frh: f32,
    dis: (u32, u32),
    out: Tx,
    z: [f32; MAXP],
    ts: f64,
    sc: f64,
    tp: f64,
    tm: f64,
    gt: f64,
    oy: f64,
    or: f64,
    tcam: f64,
    fa: f32,
    fda: f32,
    fm: f32,
    /// la scia e il mosh hanno il fotogramma di prima
    memoria: [bool; 2],
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f32 { self.z[Veli::ix(k)] }
    fn semina(&mut self, p: &Veli) {
        self.z = p.v;
        self.ts = self.caso.n() as f64 * 200.0;
        self.sc = self.caso.n() as f64 * 50.0;
        self.memoria = [false; 2];
        self.storia.fill(0.0);
        self.suona = MAXH;
    }
    /// camera di adesso, con la scossa dell'audio: righe della matrice e occhio
    fn camera(&mut self, scossa: f32, zoom: f32) -> [[f32; 4]; 4] {
        let w = self.zg("vaga") as f64;
        let t = self.tcam;
        let y = (self.zg("yaw") as f64 + self.oy + w * 34.0 * (t * 0.17).sin() + w * 12.0 * (t * 0.43 + 1.0).sin()).to_radians();
        let p = (self.zg("pit") as f64 + w * 18.0 * (t * 0.14 + 2.0).sin()).clamp(-89.0, 89.0).to_radians();
        let r = (self.zg("rol") as f64 + self.or + w * 8.0 * (t * 0.11 + 4.0).sin()).to_radians();
        let q = scossa as f64 * 0.05;
        let d = self.zg("dist") as f64 * (1.0 - (zoom as f64 * 0.3).min(0.7));
        let lat = self.zg("lat") as f64 + w * 0.35 * (t * 0.09 + 3.0).sin();
        let of = [y.sin() * p.cos(), p.sin(), y.cos() * p.cos()];
        let ri = [y.cos(), 0.0, -y.sin()];
        let up = [of[1] * ri[2] - of[2] * ri[1], of[2] * ri[0] - of[0] * ri[2], of[0] * ri[1] - of[1] * ri[0]];
        let (s, c) = r.sin_cos();
        let v4 = |f: &mut dyn FnMut(usize) -> f64| [f(0) as f32, f(1) as f32, f(2) as f32, 0.0];
        [v4(&mut |i| ri[i] * c + up[i] * s), v4(&mut |i| up[i] * c - ri[i] * s), v4(&mut |i| of[i]), v4(&mut |i| of[i] * d + ri[i] * lat + (self.caso.n() as f64 - 0.5) * q)]
    }
}

pub struct Gpu {
    kit: Option<(Kit, Velo)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Velo)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
    fasce: pagina::Spettro,
}

/// punti per riga, righe per velo, veli: come la pagina, dentro i limiti della texture
fn griglia(p: &Veli) -> (u32, u32, u32) {
    let (np, n, v) = (p.g("np") as u32, p.g("n") as u32, p.g("veli") as u32);
    (np, n.min(MAXR / v).min(MAXT / np / v), v)
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader veli".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Velo::new(&dev))); });
        Self { kit: None, pronto, chans: HashMap::new(), spettro: None, fasce: Default::default() }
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Veli, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, velo)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("veli"), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let mut c = Ch {
                t: Default::default(), punti: None, ub: buf(NU as u64 * 4, wgpu::BufferUsages::UNIFORM), gb: buf(PASSO_D * MAXD as u64, wgpu::BufferUsages::UNIFORM),
                sb: buf((MAXH * RIGA * 4) as u64, wgpu::BufferUsages::STORAGE), storia: vec![0.0; MAXH * RIGA], suona: 0, testa: 0, frh: 0.0,
                dis, out: mk(device, dis.0, dis.1, OUTF), z: p.v, ts: 0.0, sc: 0.0, tp: 0.0, tm: 0.0, gt: 0.0, oy: 0.0, or: 0.0, tcam: 0.0,
                fa: p.g("forma"), fda: p.g("forma"), fm: 1.0, memoria: [false; 2], tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd,
                caso: Caso::new(0x51AF_D7ED ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            };
            c.tcam = c.caso.n() as f64 * 90.0;
            c.semina(p);
            c
        });
        if c.dis != dis {
            c.dis = dis;
            c.t = Default::default();
            c.memoria = [false; 2];
            c.out = mk(device, dis.0, dis.1, OUTF);
        }
        if c.seq != p.seq { c.seq = p.seq; c.semina(p); }
        if c.cmd != p.cmd {
            // taglio di camera: la vista ci va di colpo
            for k in ["yaw", "pit", "rol", "dist", "fuoco", "lat"] { let i = Veli::ix(k); c.z[i] = p.v[i]; }
            (c.oy, c.or) = (0.0, 0.0);
            c.cmd = p.cmd;
        }

        // --- tempo ---
        let m = p.mods(ear);
        let mm = |k: &str| m[ti(k)];
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.tinte.insegui(p, p.g("dis2"), sec);
        let s = sec.min(0.05);
        let k = 1.0 - (-s * 3.0).exp();
        for (i, q) in PARAMS.iter().enumerate() { c.z[i] = if q.4 { p.v[i] } else { c.z[i] + (p.v[i] - c.z[i]) * k }; }
        if p.g("forma") != c.fa {
            c.fda = if c.fm < 0.5 { c.fda } else { c.fa };
            c.fa = p.g("forma");
            c.fm = if p.g("morf") < 0.05 { 1.0 } else { 0.0 };
        }
        c.fm = (c.fm + s / p.g("morf").max(0.05)).min(1.0);
        // storia del suono: sessanta passi al secondo, dal centro del velo verso i bordi
        let (_, sp) = self.fasce.fasce(&self.spettro, mm("spe"));
        c.frh += s * 60.0;
        while c.frh >= 1.0 {
            c.frh -= 1.0;
            c.testa = (c.testa + 1) % MAXH;
            let r = &mut c.storia[c.testa * RIGA..][..RIGA];
            r[0] = mm("amp");
            r[1] = mm("strap");
            r[2..].copy_from_slice(&sp);
            if r.iter().any(|x| *x != 0.0) { c.suona = MAXH + 1; }
        }
        // si manda alla GPU finche' c'e' qualcosa dentro (e una volta quando si svuota)
        if c.suona > 0 {
            c.suona -= 1;
            queue.write_buffer(&c.sb, 0, bytemuck::cast_slice(&c.storia));
        }
        let vel = mm("vel");
        let d = (s * p.g("speed")) as f64;
        c.ts += c.zg("evo") as f64 * d * (1.0 + vel as f64 * 3.0) * 0.42;
        c.sc += c.zg("vel") as f64 * d * (1.0 + vel as f64 * 3.0) * 0.45;
        c.tp += d * (1.0 + vel as f64);
        c.tm += d;
        c.gt = (c.gt + p.g("giro") as f64 * d) % 360.0;
        c.oy = (c.oy + (c.zg("orb") + mm("rot") * 70.0) as f64 * d) % 360.0;
        c.or = (c.or + c.zg("gir") as f64 * d) % 360.0;
        c.tcam += d;

        // --- numeri ---
        let (np, nr, nv) = griglia(p);
        let (w, h) = dis;
        let asp = w as f32 / h as f32;
        let px = w.min(h) as f32 / 1080.0;
        let cam = c.camera(mm("scossa"), mm("zoom"));
        let col = c.tinte.mix((p.g("mix") + mm("mix")).min(1.0));
        let z = |k: &str| c.z[Veli::ix(k)];
        let copie = p.g("copie") as usize;
        let modo = p.g("modo") as u32;
        let (tot, fsal) = (np * nr * nv, p.g("fsal") as u32);
        let val = |k: &str| -> f32 {
            match k {
                "head" => c.testa as f32,
                "np" => np as f32,
                "nr" => nr as f32,
                "nv" => nv as f32,
                "g0" => c.fda,
                "g1" => c.fa,
                "mo" => c.fm * c.fm * (3.0 - 2.0 * c.fm),
                "Ts" => c.ts as f32,
                "S" => c.sc as f32,
                "tp" => c.tp as f32,
                "F" => (asp * 0.8).min(1.0) / (z("fov").to_radians() / 2.0).tan(),
                "asp" => asp,
                "px" => px,
                "rx" => w as f32,
                "ry" => h as f32,
                "rest" => 20.0 * z("larg") * z("larg") / (np * nr) as f32,
                "fus" => (z("fus") + mm("fus")).min(1.0),
                "piega" => z("piega") + mm("piega") * 0.8,
                "pizz" => (z("pizz") + mm("pizz") * 0.7).min(1.0),
                "dis" => z("dis") + mm("dis") * 0.8,
                "irr" => if modo == 1 || modo == 2 { 0.0 } else { z("irr") },
                "buchi" => (z("buchi") + mm("buchi") * 0.6).min(1.0),
                "spess" => z("spess") * (1.0 + mm("spess") * 2.0),
                "imp" => (z("imp") + mm("imp")).min(1.0),
                "cvar" => (z("cvar") + mm("cvar") * 0.6).min(1.0),
                "cre" => (z("cre") + mm("cre")).min(1.0),
                "spe" => if p.punta(SPE) { 1.0 } else { 0.0 },
                k => z(k),
            }
        };
        let mut u: Vec<f32> = CAMPI.iter().map(|k| val(k)).collect();
        u.resize(CAMPI.len().next_multiple_of(4), 0.0);
        for r in cam { u.extend_from_slice(&r); }
        u.extend_from_slice(&col[..20]);
        debug_assert_eq!(u.len(), NU);
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&u));
        // piu' punti o piu' copie = ogni punto piu' tenue, cosi' la luce totale resta simile
        let inte = 0.62 * z("inte") * (1.0 + mm("inte") * 1.5) * (65e4 / (tot as f32 * copie as f32)).powf(0.55);
        let filo = inte * (fsal as f32).powf(0.7) * [0.0, 1.0, 0.7, 0.5][modo as usize & 3];
        // disegni: fili si'/no, vertici, numeri
        let mut dis_: Vec<(bool, u32, [f32; 4])> = Vec::new();
        for i in 0..copie {
            let (y, x) = (i as f32 * std::f32::consts::TAU / copie as f32).sin_cos();
            if modo == 0 || modo == 3 { dis_.push((false, np.div_ceil(QL) * (nr * nv).div_ceil(QL) * QL * QL * 3, [x, y, 0.0, inte])); }
            if modo > 0 { dis_.push((true, 2 * (np - 1) * (nr * nv).div_ceil(fsal), [x, y, 1.0, filo])); }
            if modo == 2 { dis_.push((true, 2 * (nr - 1) * nv * ((np - 1) / fsal + 1), [x, y, 2.0, filo])); }
        }
        for (i, d) in dis_.iter().enumerate() { queue.write_buffer(&c.gb, i as u64 * PASSO_D, bytemuck::cast_slice(&d.2)); }

        // --- posizioni, aspetto, disegno ---
        if c.punti.as_ref().is_none_or(|x| (x[0].w, x[0].h) != (np, nr * nv)) { c.punti = Some([F32, F16, F16].map(|f| mk(device, np, nr * nv, f))); }
        let [pos, att, asx] = c.punti.as_ref().unwrap();
        let mut tex = std::mem::take(&mut c.t);
        let bs = (z("mbl") * px).max(2.0);
        // le texture nascono quando servono
        let mut di = |i: usize| -> (wgpu::TextureView, f32, f32) {
            let q = |n: u32| ((w / n).max(4), (h / n).max(4));
            let (tw, th) = match i { TG | TG1 => q(4), TL | TL1 => q(16), TM | TM1 | TMT => q(8), TQ => ((w as f32 / bs) as u32 + 1, (h as f32 / bs) as u32 + 1), _ => (w, h) };
            if i == TQ && tex[i].as_ref().is_some_and(|x| (x.w, x.h) != (tw, th)) { tex[i] = None; }
            let x = tex[i].get_or_insert_with(|| mk(device, tw, th, if i == TS { somma_fmt(device) } else { F16 }));
            (x.view.clone(), x.w as f32, x.h as f32)
        };
        let ts = di(TS).0;
        {
            let b = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let bg = |k: usize, e: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &velo.bgl[k], entries: e });
            let at = |view| Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } });
            let bg0 = bg(0, &[b(0, c.ub.as_entire_binding()), b(1, c.sb.as_entire_binding())]);
            let bg1 = bg(1, &[b(0, c.ub.as_entire_binding()), b(2, wgpu::BindingResource::TextureView(&pos.view)), b(3, wgpu::BindingResource::TextureView(&att.view))]);
            let bg2 = bg(2, &[
                b(0, c.ub.as_entire_binding()), b(1, wgpu::BindingResource::TextureView(&pos.view)), b(2, wgpu::BindingResource::TextureView(&asx.view)),
                b(3, wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &c.gb, offset: 0, size: std::num::NonZeroU64::new(16) })),
            ]);
            {
                let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("veli posizioni"), color_attachments: &[at(&pos.view), at(&att.view)], ..Default::default() });
                r.set_pipeline(&velo.posi);
                r.set_bind_group(0, &bg0, &[]);
                r.draw(0..3, 0..1);
            }
            {
                let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("veli aspetto"), color_attachments: &[at(&asx.view)], ..Default::default() });
                r.set_pipeline(&velo.asp);
                r.set_bind_group(0, &bg1, &[]);
                r.draw(0..3, 0..1);
            }
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("veli disegno"), color_attachments: &[at(&ts)], ..Default::default() });
            for (i, (fili, nv, _)) in dis_.iter().enumerate() {
                r.set_pipeline(if *fili { &velo.fili } else { &velo.punti });
                r.set_bind_group(0, &bg2, &[(i as u64 * PASSO_D) as u32]);
                r.draw(0..*nv, 0..1);
            }
        }

        let mut src = ts;
        let k = s * 60.0;
        let mut giri = [false; 2];
        // --- scia ---
        let sc = (z("scia") + mm("scia") * 0.6).min(0.985);
        if sc > 0.01 {
            let (a, b) = (di(TA).0, di(TB).0);
            kit.pass(g, SCIA, &b, &[&src, &a], &[if c.memoria[0] { sc.powf(k) } else { 0.0 }, z("sciaz").powf(k), z("sciar").to_radians() * k, asp]);
            giri[0] = true;
            src = b;
        }
        // --- mosh ---
        let mo = if p.g("mon") > 0.0 { (z("mosh") + mm("mosh") * 0.8).min(1.0) } else { 0.0 };
        if mo > 0.005 {
            let (q, mt, m0, m1) = (di(TG), di(TMT), di(TM), di(TM1));
            let (h0, h1, mv) = (di(TH).0, di(TH1).0, di(TQ).0);
            let (bx, by) = (bs / w as f32, bs / h as f32);
            kit.pass(g, GIU, &q.0, &[&src], &[1.0 / w as f32, 1.0 / h as f32, 0.0, 0.0]);
            kit.pass(g, BLUR, &mt.0, &[&q.0], &[1.0 / m1.1, 0.0, 0.0, 0.0]);
            kit.pass(g, BLUR, &m1.0, &[&mt.0], &[0.0, 1.0 / m1.2, 0.0, 0.0]);
            kit.pass(g, MOTO, &mv, &[&m1.0, &m0.0], &[bx, by, z("mtr"), 0.0]);
            // il primo fotogramma si copia e basta
            kit.pass(g, MOSH, &h1, &[&src, &h0, &mv], &[bx, by, if c.memoria[1] { mo } else { -1.0 }, p.g("mdur"), z("mlab"), z("mrit"), c.tm as f32, 0.0]);
            giri[1] = true;
            src = h1;
        }
        // --- bagliore e freno ---
        let (a, b, l, l1) = (di(TG), di(TG1), di(TL), di(TL1));
        kit.pass(g, GIU, &a.0, &[&src], &[1.0 / w as f32, 1.0 / h as f32, 0.0, 0.0]);
        kit.pass(g, BLUR, &b.0, &[&a.0], &[1.0 / a.1, 0.0, 0.0, 0.0]);
        kit.pass(g, BLUR, &a.0, &[&b.0], &[0.0, 1.0 / a.2, 0.0, 0.0]);
        kit.pass(g, GIU, &l.0, &[&a.0], &[1.0 / a.1, 1.0 / a.2, 0.0, 0.0]);
        kit.pass(g, BLUR, &l1.0, &[&l.0], &[1.0 / l.1, 0.0, 0.0, 0.0]);
        kit.pass(g, BLUR, &l.0, &[&l1.0], &[0.0, 1.0 / l.2, 0.0, 0.0]);
        let (im, iq) = p.inversione(mm("inv"));
        let sd = c.caso.n() * 99.0;
        let z = |k: &str| c.z[Veli::ix(k)];
        let mut u = vec![
            z("freno"), z("bag") + mm("bag"), z("nucleo"), z("sat"), z("contr"), z("lum"),
            (p.g("tinta") + c.gt as f32 + mm("tinta") * 120.0).to_radians(), sd, im, iq, 0.0, 0.0,
        ];
        u.extend_from_slice(&col[16..20]);
        u.extend(c.tinte.viva());
        u.push(p.g("lim"));
        kit.pass(g, SHOW, &c.out.view, &[&src, &a.0, &l.0], &u);
        if giri[0] { tex.swap(TA, TB); }
        if giri[1] { tex.swap(TH, TH1); tex.swap(TM, TM1); }
        c.memoria = giri;
        c.t = tex;
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parametri_e_griglia() {
        let mut p = Veli::default();
        assert_eq!((griglia(&p), p.g("spess"), p.g("res")), ((640, 340, 3), 1.9, 1.0));
        p.apply(&json!({ "np": 1600, "n": 1000, "veli": 6, "forma": 99, "taglio": true, "col": ["#ff0000", "x", "#010203"] }));
        // mai oltre la texture e i tre milioni di punti
        let (np, n, v) = griglia(&p);
        assert!((np, v) == (1600, 6) && n * v <= MAXR && np * n * v <= MAXT, "{np} {n} {v}");
        assert_eq!((p.g("forma"), p.cmd[0]), (7.0, 1));
        let mut q = Veli::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col), (p.v, p.col));
        assert_eq!((TARGETS[SPE], TARGETS[p.g("dkick") as usize], TARGETS[p.g("dhigh") as usize]), ("spe", "strap", "imp"));
        // il disegno piu' lungo sta nelle uniform preparate
        assert!(8 * 3 <= MAXD);
    }

    #[test]
    fn shader_validi() {
        for (n, s) in passi().into_iter().map(|p| (p.fs, p.src)).chain([("gen", sorgente(SH_GEN)), ("asp", sorgente(SH_ASP)), ("dis", sorgente(SH_DIS))]) {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
        let calcolati = ["head", "np", "nr", "nv", "g0", "g1", "mo", "Ts", "S", "tp", "F", "asp", "px", "rx", "ry", "rest", "spe"];
        for k in CAMPI { assert!(calcolati.contains(&k) || PARAMS.iter().any(|p| p.0 == k), "{k}"); }
    }
}

/// misure e foto sulla scheda vera, senza finestra: `cargo test --release misura_veli -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::Value;
    use std::time::Instant;

    fn giro(g: &mut Gpu, dev: &wgpu::Device, q: &wgpu::Queue, p: &Veli, t: f32, res: (u32, u32)) {
        g.begin();
        let mut enc = dev.create_command_encoder(&Default::default());
        g.frame(dev, q, &mut enc, 0, p, &[0.0; 4], t, res);
        q.submit([enc.finish()]);
    }
    fn banco() -> (wgpu::Device, wgpu::Queue, Gpu) {
        let (dev, q) = crate::tessuto::misure::device();
        let t0 = Instant::now();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        eprintln!("shader pronti in {} ms", t0.elapsed().as_millis());
        (dev, q, g)
    }

    #[test]
    #[ignore]
    fn misura_veli() {
        let (dev, q, mut g) = banco();
        let casi: Value = serde_json::from_str(&std::fs::read_to_string("../scratch/veli/misure.json").unwrap()).unwrap();
        for (name, v) in casi.as_object().unwrap() {
            if std::env::var("VELI_SOLO").is_ok_and(|x| !x.split(',').any(|y| y == name)) { continue; }
            let mut p = Veli::default();
            p.apply(v);
            g.chans.clear();
            let mut t = 1.0f32;
            let mut serie = |n: u32| {
                let t0 = Instant::now();
                for _ in 0..n { giro(&mut g, &dev, &q, &p, t, (3840, 2160)); t += 1.0 / 60.0; }
                dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                t0.elapsed().as_secs_f64() * 1000.0 / n as f64
            };
            serie(10);
            let best = (0..3).map(|_| serie(20)).fold(f64::MAX, f64::min);
            eprintln!("veli {name:22} 3840x2160  {best:6.2} ms");
        }
    }

    /// foto grezze RGBA in VELI_FOTO dai casi di casi.json, con gli stessi numeri della pagina
    #[test]
    #[ignore]
    fn foto_veli() {
        let dir = std::path::PathBuf::from(std::env::var("VELI_FOTO").unwrap());
        let casi: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("casi.json")).unwrap()).unwrap();
        let (dev, q, mut g) = banco();
        let (w, h) = (1280u32, 720u32);
        for (name, v) in casi.as_object().unwrap() {
            let mut p = Veli::default();
            p.apply(v);
            g.chans.clear();
            giro(&mut g, &dev, &q, &p, 0.0, (w, h));
            let c = g.chans.get_mut(&0).unwrap();
            (c.ts, c.sc, c.tp, c.tm, c.tcam) = (125.0, 12.3, 5.0, 2.0, 22.5);
            (c.memoria, c.t) = ([false; 2], Default::default());
            for i in 1..=40 { giro(&mut g, &dev, &q, &p, i as f32 / 40.0, (w, h)); }
            let out = g.chans[&0].out.view.texture().clone();
            let buf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (w * h * 4) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            let mut enc = dev.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(out.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            q.submit([enc.finish()]);
            buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            std::fs::write(dir.join(format!("{name}.motore")), &*buf.slice(..).get_mapped_range().unwrap()).unwrap();
        }
    }
}
