//! Tessuto Dati (29/12/2026, Regia web v66): undici modi di far vedere numeri che scorrono. Segni (punti, linee,
//! caratteri, campiture, mirini) calcolati qui e disegnati a istanze, sullo schermo o nello spazio; le tre nubi
//! (Frammenti, Eruzione, Colate) sono punti calcolati una volta sola sulla scheda. I pannelli guardano momenti
//! diversi della stessa scena. La coda e' in `trio.rs`.

use crate::catena::{F16, OUTF};
use crate::pagina::{Ctx, Def, Kit, Pag, Par, Tx, BASE, VS, mk, passo};
use crate::trio::{self, at, buf, ub, Coda, Comune, Dado, BAN, CP, PASSI, SU};
use ab_glyph::{point, Font, PxScale};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }
pub const PARAMS: [Par; 72] = [
    // Dati
    n("fan", 0.0, 0.0, 10.0), f("quan", 1.0, 0.2, 3.0), f("sca", 1.0, 0.4, 3.0), f("den", 0.7, 0.05, 1.0), n("sez", 5.0, 1.0, 16.0), f("vsc", 1.0, 0.0, 4.0), f("ordi", 0.2, 0.0, 1.0), f("tes", 0.5, 0.0, 1.0), f("lin", 0.6, 0.0, 1.0),
    // Segno
    f("th", 1.4, 0.4, 8.0), f("dim", 1.0, 0.3, 5.0), f("amp", 1.0, 0.0, 3.0),
    // Pannelli
    n("pan", 1.0, 1.0, 12.0), n("pav", 0.0, 0.0, 2.0), f("rit", 0.6, 0.0, 1.0), f("sfal", 0.2, 0.0, 1.0),
    // Ritmo
    n("scat", 1.0, 0.0, 2.0), n("bat", 120.0, 30.0, 180.0), n("acc", 8.0, 0.0, 32.0), n("snr", 3.0, 0.0, 3.0), f("imp", 1.0, 0.0, 2.0),
    // Movimento e regia
    f("turb", 0.4, 0.0, 2.0), f("nsca", 1.0, 0.3, 4.0), f("esp", 0.0, 0.0, 1.5), f("taglio", 0.25, 0.0, 1.0), f("vita", 1.0, 0.0, 2.0), f("gvel", 6.0, -60.0, 60.0), n("inc", 12.0, -90.0, 90.0), n("camb", 0.0, 0.0, 180.0), n("regia", 1.0, 0.0, 1.0), f("dis3", 0.5, 0.0, 4.0),
    // Inquadratura
    f("zoom", 1.0, 0.4, 5.0), f("avv", 0.2, 0.0, 2.0), n("rol", 0.0, -180.0, 180.0), f("cx", 0.0, -1.0, 1.0), f("cy", 0.0, -1.0, 1.0), n("spec", 0.0, 0.0, 6.0), f("asse", 0.0, -1.0, 1.0), n("ruo", 0.0, -180.0, 180.0),
    // Scia e blur
    f("sci", 0.2, 0.0, 1.0), f("dof", 0.0, 0.0, 2.0),
    // Mosh
    f("mcon", 0.0, 0.0, 1.0), f("mdur", 0.8, 0.2, 8.0), n("mblo", 16.0, 4.0, 80.0), f("mvel", 1.2, 0.0, 4.0),
    // Immagine
    f("lumi", 1.0, 0.2, 2.5), f("con", 1.0, 0.6, 2.5), f("lim", 0.9, 0.0, 1.0), f("mac", 1.0, 0.0, 1.0), f("abe", 0.0, 0.0, 12.0), f("bag", 0.12, 0.0, 1.5), f("gra", 0.0, 0.0, 1.0), f("vig", 0.0, 0.0, 1.0),
    // Colore
    n("inv", 0.0, 0.0, 1.0), n("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 90.0),
    // Palette
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.4, 0.0, 10.0),
    f("vrate", 1.0, 0.05, 4.0),
    // spunte
    n("sblur", 1.0, 0.0, 1.0), n("smosh", 1.0, 0.0, 1.0), n("srot", 1.0, 0.0, 1.0), n("orto", 0.0, 0.0, 1.0),
    // audio
    n("dbass", 1.0, 0.0, 22.0), f("abass", 0.0, 0.0, 1.0), n("dmid", 5.0, 0.0, 22.0), f("amid", 0.0, 0.0, 1.0), n("dhigh", 10.0, 0.0, 22.0), f("ahigh", 0.0, 0.0, 1.0), n("dkick", 4.0, 0.0, 22.0), f("akick", 0.0, 0.0, 1.0),
    // res
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 23] = ["", "amp", "den", "vsc", "esp", "turb", "taglio", "ordi", "th", "dim", "lumi", "sfal", "sci", "zoom", "gvel", "scossa", "dof", "mcon", "abe", "bag", "tinta", "mix", "inv"];
/// cursori che rifanno i dati
const STRUT: [&str; 3] = ["fan", "quan", "sez"];
const FANTASIE: usize = 11;
const COORDINATE: usize = 2;
const FRAMMENTI: usize = 4;
const ERUZIONE: usize = 5;
const COLATE: usize = 6;
const SCIAME: usize = 7;
const FASCI: usize = 8;
const TELAI: usize = 9;
const LEGAMI: usize = 10;
/// segni per fotogramma, e punti di una nube
const CAP: usize = 17000;
const NUBE: usize = 285_000;
/// momenti ricordati per i pannelli
const STORIA: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    const COL_A: &'static [&'static str] = &["#000000", "#e8ecf4", "#5a6880", "#1a50ff", "#ff2a1a"];
    const COL_B: &'static [&'static str] = &["#000000", "#ff4a2a", "#a00a3c", "#ffb01f", "#00a8d8"];
    const CMD: &'static [&'static str] = &["scatto", "accento"];
}
pub type Dati = Pag<D>;

/// numeri comuni a segni e nube, telecamera, rumore nello spazio
const SH_CAM: &str = r#"
struct U { cam: vec4<f32>, v: vec4<f32>, p: vec4<f32>, t: vec4<f32>, e: vec4<f32>, f: vec4<f32>, a: vec4<f32>, c: array<vec4<f32>, 5>, b: array<vec4<f32>, 4>, m: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
fn h1(n: f32) -> f32 { return fract(sin(n * 12.9898 + 4.1) * 43758.5453); }
fn h3(q: vec3<f32>) -> f32 { var p = fract(q * vec3<f32>(0.1031, 0.1030, 0.0973)); p += dot(p, p.yxz + 33.33); return fract((p.x + p.y) * p.z); }
fn n3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    let o = vec2<f32>(0.0, 1.0);
    return mix(mix(mix(h3(i), h3(i + o.yxx), f.x), mix(h3(i + o.xyx), h3(i + o.yyx), f.x), f.y), mix(mix(h3(i + o.xxy), h3(i + o.yxy), f.x), mix(h3(i + o.xyy), h3(i + 1.0), f.x), f.y), f.z);
}
fn v3(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(n3(p), n3(p + 17.3), n3(p + 41.7)) * 2.0 - 1.0; }
fn ru(a: f32) -> mat2x2<f32> { let c = cos(a); let s = sin(a); return mat2x2<f32>(c, s, -s, c); }
fn cam(q: vec3<f32>) -> vec3<f32> {
    let a = ru(u.cam.x) * q.xz;
    let b = ru(u.cam.y) * vec2<f32>(q.y, a.y);
    let w = mix(u.cam.z - b.y, u.cam.z, u.cam.w);
    return vec3<f32>(vec2<f32>(a.x, b.x) * u.cam.z / max(w, 0.05) * u.v.y, w);
}
fn sch(q: vec2<f32>) -> vec2<f32> { let p = mat2x2<f32>(u.v.z, u.v.w, -u.v.w, u.v.z) * q + u.p.xy; return vec2<f32>(p.x / u.v.x, p.y); }
"#;
/// segni: da 10 in su il tipo vive sullo schermo, sotto vive nello spazio
const SH_SEGNI: &str = r#"
@group(0) @binding(1) var car: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) l: vec2<f32>, @location(1) @interpolate(flat) s: vec2<f32>, @location(2) @interpolate(flat) i: vec4<f32>, @location(3) @interpolate(flat) c: vec3<f32> };
@vertex fn vs(@builtin(vertex_index) vi: u32, @location(0) A: vec4<f32>, @location(1) B: vec4<f32>, @location(2) C: vec4<f32>) -> VO {
    let k = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let pi = C.x > 9.5;
    let ty = select(C.x, C.x - 10.0, pi);
    var al = C.z;
    let R = u.p.z;
    let th = u.p.w * C.w;
    var a = cam(A.xyz);
    if (pi) { a = vec3<f32>(A.xy * u.v.y, u.cam.z); }
    let sc = select(u.cam.z / max(a.z, 0.05) * u.v.y, u.v.y, pi);
    let f = select(clamp(1.5 - 0.42 * (a.z - u.cam.z + 1.0), 0.12, 1.3), 1.0, pi);
    var o: VO;
    var p: vec2<f32>;
    o.i = vec4<f32>(ty, 0.0, f, B.w);
    if (ty < 0.5 || ty > 3.5) {
        let r = A.w * sc;
        let m = 1.5 / R;
        p = a.xy + (k * 2.0 - 1.0) * (r + m);
        o.l = (k * 2.0 - 1.0) * (r + m) * R;
        o.s = vec2<f32>(r * R, max(1.0, th));
    } else if (ty < 1.5) {
        var b = cam(B.xyz);
        if (pi) { b = vec3<f32>(B.xy * u.v.y, u.cam.z); }
        var d = b.xy - a.xy;
        d /= max(length(d), 1e-6);
        let h = max(th, 1.0) * 0.5;
        al *= min(1.0, th);
        let y = (k.y * 2.0 - 1.0) * (h + 1.0);
        p = mix(a.xy, b.xy, k.x) + vec2<f32>(-d.y, d.x) * y / R;
        o.l = vec2<f32>(0.0, y);
        o.s = vec2<f32>(0.0, h);
        if (a.z < 0.06 || b.z < 0.06) { al = 0.0; }
    } else if (ty < 2.5) {
        let s = A.w * select(min(sc, 1.4), u.v.y, pi);
        p = a.xy + vec2<f32>(B.x * 0.6 + k.x * 0.62, k.y - 0.5) * s;
        o.l = (vec2<f32>(B.w % 16.0, floor(B.w / 16.0)) + vec2<f32>(k.x, 1.0 - k.y)) / vec2<f32>(16.0, 4.0);
        // quanto e' piccola la lettera rispetto al disegno: sceglie la copia ridotta
        o.s = vec2<f32>(log2(max(96.0 / max(s * R, 1.0), 1.0)), 0.0);
    } else {
        let b = B.xy * u.v.y;
        let m = vec2<f32>(1.0 / R);
        p = mix(a.xy - m, b + m, k);
        o.l = (p - a.xy) * R;
        o.s = (b - a.xy) * R;
    }
    o.i.y = al;
    o.c = u.c[i32(C.y)].rgb * f;
    o.pos = vec4<f32>(sch(p), 0.0, 1.0);
    if (al < 0.004 || a.z < 0.06) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    return o;
}
@fragment fn fs(v: VO) -> @location(0) vec4<f32> {
    let t = v.i.x;
    var a = v.i.y;
    if (t < 0.5) { a *= clamp(v.s.x - length(v.l) + 0.8, 0.0, 1.0); }
    else if (t < 1.5) { a *= clamp(v.s.y + 0.5 - abs(v.l.y), 0.0, 1.0); }
    else if (t < 2.5) { a *= textureSampleLevel(car, smp, v.l, v.s.x).r; }
    else if (t < 3.5) { let c = clamp(v.l + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) + clamp(v.s - v.l + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) - 1.0; a *= max(c.x, 0.0) * max(c.y, 0.0); }
    else {
        let q = abs(v.l);
        a *= clamp(v.s.y * 0.5 + 0.6 - abs(max(q.x, q.y) - v.s.x + v.s.y), 0.0, 1.0);
        if (v.i.w > 0.5) { a *= step(v.s.x * 0.45, min(q.x, q.y)); }
    }
    return vec4<f32>(v.c * a, a);
}
"#;
/// nube: decine di migliaia di punti. t = tempo, seme, turbolenza, scala; e = esplosione, taglio, fette, scatto;
/// f = tipo, figura A, figura B, passaggio; a = ampiezza, dimensione, luce, quanti
const SH_NUBE: &str = r#"
struct Pt { p: vec2<f32>, s: f32, z: f32, c: vec4<f32> };
@group(0) @binding(1) var<storage, read_write> pt: array<Pt>;
// caso di un punto: a interi, uguale su ogni scheda (`q` quale dei suoi numeri)
fn pcg(v: u32) -> u32 { let s = v * 747796405u + 2891336453u; let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
fn hi(q: u32, id: f32) -> f32 { return f32(pcg(pcg(u32(id)) ^ (q * 2654435769u))) / 4294967296.0; }
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn sfera(k: f32, s: f32) -> vec3<f32> { let c = h1(k + s) * 2.0 - 1.0; let a = h1(k * 1.9 + s) * 6.28318; let q = sqrt(1.0 - c * c); return vec3<f32>(q * cos(a), c, q * sin(a)); }
struct Fg { p: vec3<f32>, n: vec3<f32> };
fn fig(f: f32, w: vec2<f32>, id: f32) -> Fg {
    let a = w.x * 6.28318;
    let s = u.t.y;
    var p: vec3<f32>;
    var n: vec3<f32>;
    if (f < 0.5) {
        p = vec3<f32>(w.x * 3.2 - 1.6, 0.0, w.y * 2.6 - 1.3);
        let h = n3(p * 1.5 + s) * 0.7 + n3(p * 3.7 + s) * 0.28 + n3(p * 9.0) * 0.07;
        p.y = pow(h, 1.6) * 1.5 - 0.75;
        n = vec3<f32>(0.0, 1.0, 0.0);
    } else if (f < 1.5) {
        let c = w.y * 2.0 - 1.0;
        let q = sqrt(max(1.0 - c * c, 0.0));
        n = vec3<f32>(q * cos(a), c, q * sin(a));
        p = n * (0.62 + 0.34 * pow(abs(sin(a * 2.5 + s) * sin(acos(clamp(c, -1.0, 1.0)) * 3.0)), 1.4) + 0.22 * (n3(n * 3.0 + s) - 0.5));
    } else if (f < 2.5) {
        let k = 2.0 + floor(s - 3.0 * floor(s / 3.0));
        let t = a * 2.0;
        let r = 0.55 + 0.2 * cos(t * (k + 0.5));
        let b = w.y * 6.28318;
        n = normalize(vec3<f32>(cos(t) * cos(b), sin(b), sin(t) * cos(b)));
        p = vec3<f32>(r * cos(t), 0.32 * sin(t * (k + 0.5)), r * sin(t)) + n * 0.13;
    } else if (f < 3.5) {
        // navata: archi in fila
        let k = floor(w.y * 9.0);
        let t = w.x * 4.2 - 0.5;
        if (t < 0.0) { p = vec3<f32>(-0.72, -0.75 + (t + 0.5) * 1.5, 0.0); }
        else if (t > 3.2) { p = vec3<f32>(0.72, (t - 3.2) * 1.5 - 0.75, 0.0); }
        else { p = vec3<f32>(-cos(t / 3.2 * 3.14159) * 0.72, sin(t / 3.2 * 3.14159) * 0.7, 0.0); }
        let b = hi(1u, id) * 6.28318;
        n = normalize(vec3<f32>(p.x + cos(b) * 0.6, p.y * 0.6 + sin(b) * 0.6, sin(b * 2.0) * 0.5));
        p += n * 0.05;
        p.z += (k - 4.0) * 0.3 + (hi(2u, id) - 0.5) * 0.07;
    } else if (f < 4.5) {
        let k = floor(w.x * 90.0);
        let t = w.y;
        let c = h1(k + s) * 2.0 - 1.0;
        let b = h1(k * 1.7 + s) * 6.28318;
        let q = sqrt(1.0 - c * c);
        n = vec3<f32>(q * cos(b), c, q * sin(b));
        p = n * t * (0.4 + 0.75 * h1(k * 2.3));
        p += v3(p * 2.4 + k * 0.13) * t * t * 0.42;
    } else {
        let q = floor(vec3<f32>(hi(3u, id), hi(4u, id), hi(5u, id)) * vec3<f32>(15.0, 11.0, 15.0)) / vec3<f32>(14.0, 10.0, 14.0) * 2.0 - 1.0;
        p = q * vec3<f32>(0.85, 0.62, 0.85);
        n = normalize(q + 1e-3);
    }
    return Fg(p, n);
}
fn banda(i: i32) -> f32 { return u.b[i / 4][i % 4]; }
@compute @workgroup_size(64) fn cs(@builtin(global_invocation_id) gi: vec3<u32>) {
    if (f32(gi.x) >= u.a.w) { return; }
    let id = f32(gi.x);
    let T = u.t.x;
    let w = vec2<f32>(hi(6u, id), hi(7u, id));
    var p: vec3<f32>;
    var n: vec3<f32>;
    var cq = vec3<f32>(99.0);
    var br = 1.0;
    if (u.f.x < 0.5) {
        let a = fig(u.f.y, w, id);
        let b = fig(u.f.z, w, id);
        var k = clamp(u.f.w * 1.6 - hi(8u, id) * 0.6, 0.0, 1.0);
        k = k * k * (3.0 - 2.0 * k);
        p = mix(a.p, b.p, k);
        n = normalize(mix(a.n, b.n, k) + 1e-4);
        p += v3(p * 2.0 + T * 0.3) * k * (1.0 - k) * 1.6;
    } else if (u.f.x < 1.5) {
        let k = floor(id / 900.0);
        let t = fract(id / 900.0);
        n = sfera(k, u.t.y) * vec3<f32>(1.0, 0.8, 1.0);
        p = n * (0.05 + t * (0.35 + 0.95 * h1(k * 2.7)));
        let e = p * 1.7;
        p += (v3(e + T * 0.16) * 0.55 + v3(e * 2.6 - T * 0.22) * 0.2) * t * (0.4 + u.t.z);
        let fr = fract(T * 0.12 * (1.0 + h1(k)) + h1(k * 5.0));
        let g = (t - fr) * 7.0;
        br = 0.25 + 2.2 * exp(-g * g) + 0.8 * u.e.w * (1.0 - t);
        p += (vec3<f32>(hi(9u, id), hi(10u, id), hi(11u, id)) - 0.5) * 0.02 * (0.5 + 3.0 * t);
    } else {
        // colate: il paesaggio si scioglie in verticale, colonna per colonna
        let k = floor(id / 110.0);
        var t = fract(id / 110.0);
        let ly = floor(h1(k * 3.3) * 5.0);
        let x = h1(k * 1.17) * 3.6 - 1.8;
        let z = (ly - 2.0) * 0.5 + h1(k * 7.1) * 0.12;
        let f = vec2<f32>(x * (1.1 + u.f.y * 0.35), z * 1.6 + u.t.y + T * 0.1);
        let mosso = n3(vec3<f32>(f * 3.1, T * 0.12)) * 0.45 - 0.35;
        let ta = n3(vec3<f32>(f, u.f.y * 5.0)) * 1.1 + mosso;
        let tb = n3(vec3<f32>(x * (1.1 + u.f.z * 0.35), f.y, u.f.z * 5.0)) * 1.1 + mosso;
        let to = mix(ta, tb, ss(0.0, 1.0, u.f.w));
        let L = 0.04 + 1.7 * pow(h1(k * 2.3 + floor(u.t.y)), 3.5) + 0.5 * ss(0.55, 0.75, n3(vec3<f32>(x * 2.6, ly * 3.0, T * 0.2 + u.t.y))) + u.e.w * 0.25 * h1(k * 9.0);
        t = pow(fract(t + T * (0.05 + 0.25 * h1(k * 4.0))), 1.5);
        p = vec3<f32>(x + (hi(12u, id) - 0.5) * 0.012, to - t * L, z + (hi(13u, id) - 0.5) * 0.02);
        let d = v3(vec3<f32>(x * 1.2, to, z + T * 0.2));
        p += vec3<f32>(d.x, 0.0, d.z) * 0.12;
        n = vec3<f32>(0.0, 0.6, 0.8);
        br = (1.5 * exp(-t * 3.0) + 0.25) * (0.5 + h1(k * 6.0));
        cq = vec3<f32>(x * 1.3, ly * 1.7, to * 1.4);
    }
    let lv = banda(i32(h1(floor(id / 97.0) + 3.0) * 15.99));
    p += n * lv * u.a.x * 0.16;
    p += v3(p * 1.8 * u.t.w + vec3<f32>(0.0, T * 0.25, 0.0)) * u.t.z * select(0.16, 0.05, u.f.x > 1.5);
    // fette spostate: il paesaggio si legge a strati
    let sl = floor((p.y + 2.0) * u.e.z);
    if (h1(sl * 1.7 + u.t.y) < 0.55) { p.x += (h1(sl + u.t.y * 3.1) - 0.5) * u.e.y * 1.5; p.z += (h1(sl + 9.0) - 0.5) * u.e.y * 0.7; }
    let r = vec3<f32>(hi(14u, id), hi(15u, id), hi(16u, id)) * 2.0 - 1.0;
    let eh = hi(17u, id);
    p += (normalize(p + r * 0.5) * 0.9 + r * 0.5) * u.e.x * eh * eh * 1.5;
    let c = cam(p);
    let s = u.a.y * (0.55 + 0.9 * eh * eh) * sqrt(u.cam.z / max(c.z, 0.05));
    let fo = clamp(1.5 - 0.5 * (c.z - u.cam.z + 1.0), 0.1, 1.4);
    let g = n3(select(cq, p, cq.x > 90.0) * 1.6 + u.t.y);
    var col = mix(u.c[1].rgb, u.c[3].rgb, ss(0.52, 0.7, g));
    col = mix(col, u.c[2].rgb, (1.0 - ss(0.35, 0.55, g)) * 0.8);
    col = mix(col, u.c[4].rgb, step(0.985 - 0.05 * lv, hi(18u, id)));
    let al = u.a.z * br * fo * (1.0 + lv * 0.9) * min(1.0, s * s);
    pt[gi.x] = Pt(sch(c.xy), max(s, 1.0), select(0.0, 1.0, c.z >= 0.06), vec4<f32>(col * al, al));
}
"#;
const SH_PUNTI: &str = r#"
struct Pt { p: vec2<f32>, s: f32, z: f32, c: vec4<f32> };
@group(0) @binding(1) var<storage, read> pt: array<Pt>;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) l: vec2<f32>, @location(1) @interpolate(flat) s: f32, @location(2) @interpolate(flat) c: vec4<f32> };
@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> VO {
    let q = pt[i];
    var o: VO;
    o.l = (vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) - 0.5) * (q.s + 1.0);
    o.s = q.s;
    o.c = q.c;
    o.pos = vec4<f32>(q.p + o.l / vec2<f32>(u.p.z * u.v.x, u.p.z), 0.0, 1.0);
    if (q.z < 0.5) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    return o;
}
@fragment fn fs(v: VO) -> @location(0) vec4<f32> { return v.c * clamp(v.s * 0.5 + 0.5 - length(v.l), 0.0, 1.0); }
"#;
const SH_TR: &str = r#"
struct U { k: f32 };
@fragment fn fs_tr(i: VOut) -> @location(0) vec4<f32> { return max(tx(A, smp, i.uv), tx(B, smp, i.uv) * u.k - 0.002); }
"#;
/// luce sommata riportata nel campo senza perdere la tinta
const SH_TO: &str = r#"
struct U { r: f32, g: f32, b: f32 };
@fragment fn fs_to(i: VOut) -> @location(0) vec4<f32> {
    var c = tx(A, smp, i.uv).rgb;
    let m = mx(c);
    if (m > 0.0) { c *= (1.0 - exp(-m * 1.5)) / m; }
    return vec4<f32>(vec3<f32>(u.r, u.g, u.b) + c, 1.0);
}
"#;
/// pannelli: ognuno guarda un momento diverso della stessa scena. `u` pannelli, verso, ritardo, sfasamento;
/// `w` testa, seme, bordo in pixel
const SH_PA: &str = r#"
struct U { u: vec4<f32>, w: vec4<f32> };
@group(0) @binding(0) var A: texture_2d<f32>;
@group(0) @binding(1) var hi: texture_2d_array<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var<uniform> u: U;
fn h(n: f32) -> f32 { return fract(sin(n * 91.7 + u.w.y * 3.3) * 43758.5453); }
@fragment fn fs_pa(v: VOut) -> @location(0) vec4<f32> {
    let n = u.u.x;
    let s = u.u.w;
    var p = su(v);
    let k = ceil(sqrt(n));
    let q = select(select(p * k, vec2<f32>(p.x, p.y * n), u.u.y < 1.5), vec2<f32>(p.x * n, p.y), u.u.y < 0.5);
    let c = fract(q);
    let fw = fwidth(c) + 1e-6;
    var i = floor(q.x) + floor(q.y) * k;
    if (u.u.y < 0.5) { i = floor(q.x); } else if (u.u.y < 1.5) { i = floor(q.y); }
    else { p = mix(p, c, step(0.5, h(i + 2.0)) * s); }
    let d = (vec2<f32>(h(i), h(i + 7.0)) - 0.5) * s * vec2<f32>(0.7, 0.5);
    p = (p - 0.5) / (1.0 + (h(i + 3.0) - 0.35) * s * 1.1) + 0.5 + d;
    p = 1.0 - abs(1.0 - md(p, 2.0));
    let a = floor(h(i + 5.0) * u.u.z * 11.99);
    var x = ts(A, p).rgb;
    if (a > 0.5) { x = textureSampleLevel(hi, smp, vec2<f32>(p.x, 1.0 - p.y), i32(u.w.x - a + 24.0) % 12, 0.0).rgb; }
    let e = min(c, 1.0 - c) / fw;
    let b = select(select(min(e.x, e.y), e.y, u.u.y < 1.5), e.x, u.u.y < 0.5);
    return vec4<f32>(x * ss(u.w.z, u.w.z + 1.0, b), 1.0);
}
"#;
const TR: usize = PASSI;
const TO: usize = PASSI + 1;

/// i caratteri dell'atlante: 16 colonne per 4 righe, celle 64 x 96
const CAR: &str = "0123456789ABCDEF.:+-/%#<>[]|_=*XYZTNRSLMKHPUVWQGIJO";
const ATL: (usize, usize) = (1024, 384);
/// atlante con le copie ridotte: sullo schermo una lettera e' alta una dozzina di punti
fn atlante() -> Vec<Vec<u8>> {
    let (w, h) = ATL;
    let mut d = vec![0u8; w * h];
    let fonts = crate::text::Fonts::load();
    if let Some(font) = fonts.get("JetBrains Mono", 400) {
        let em = font.units_per_em().unwrap_or(1000.0);
        let px = 76.0 * font.height_unscaled() / em;
        // "middle" del canvas: la meta' del corpo sta sul punto
        let base = 50.0 + 76.0 * (font.ascent_unscaled() + font.descent_unscaled()) / em * 0.5;
        for (i, k) in CAR.chars().enumerate() {
            let g = font.glyph_id(k);
            let x0 = (i % 16 * 64) as f32 + 32.0 - 76.0 * font.h_advance_unscaled(g) / em * 0.5;
            let y0 = (i / 16 * 96) as f32 + base;
            let Some(o) = font.outline_glyph(g.with_scale_and_position(PxScale::from(px), point(x0, y0))) else { continue };
            let b = o.px_bounds();
            o.draw(|x, y, v| {
                let (x, y) = (b.min.x as i32 + x as i32, b.min.y as i32 + y as i32);
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h { let z = &mut d[y as usize * w + x as usize]; *z = (*z).max((v.clamp(0.0, 1.0) * 255.0) as u8); }
            });
        }
    }
    let mut tutte = vec![d];
    for l in 1..6 {
        let (pw, w, h) = (w >> (l - 1), w >> l, h >> l);
        let p = &tutte[l - 1];
        let r = (0..w * h).map(|i| { let q = i / w * 2 * pw + i % w * 2; ((p[q] as u32 + p[q + 1] as u32 + p[q + pw] as u32 + p[q + pw + 1] as u32 + 2) / 4) as u8 }).collect();
        tutte.push(r);
    }
    tutte
}

fn hh(x: i32, y: i32, z: i32) -> f64 { trio::hh(x, y, z) as f64 }
fn noi(x: f64, y: f64, z: f64) -> f64 { trio::noi(x, y, z) as f64 }
fn lerp(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
fn lisc(t: f64) -> f64 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn num(v: f64, n: usize) -> String { format!("{}{:.n$}", if v < 0.0 { '-' } else { '+' }, v.abs()) }
fn esa(v: f64, n: usize) -> String { format!("{:0n$X}", (v * 16f64.powi(n as i32)) as u32) }

/// cursori e spinte di questo fotogramma
struct Fo {
    fan: usize, a: f64, s: f64, vrate: f64, zoom: f64, quan: f64, sca: f64, den0: f64, sez: usize, vsc0: f64, ordi0: f64, tes: f64, lin: f64, imp: f64, nsca: f64, vita: f64,
    den: f64, vsc: f64, ordi: f64, amp: f64, turb: f64, esp: f64, taglio: f64, dim: f64, ban: [f64; BAN],
}
#[derive(Clone, Copy, Default)]
struct Banda { h: f64, ht: f64, v: f64, ph: f64, u: f64 }
struct Drone { p: [f64; 3], h: f64, t: std::collections::VecDeque<[f64; 3]> }

struct Mondo {
    r: Dado,
    seme: i32,
    tn: f64,
    seq: i32,
    imp: f64,
    /// figura di prima, di adesso, e a che punto e' il passaggio
    fig: [usize; 2],
    pas: f64,
    turno: usize,
    mesc: i32,
    giro: f32,
    te: f32,
    /// colore delle campiture: mai bianco
    pn: [usize; 5],
    ba: Vec<Banda>,
    ste: Vec<[f64; 3]>,
    leg: Vec<(usize, usize, f64)>,
    dro: Vec<Drone>,
    frame: u32,
    ko: f32,
    nato: bool,
    d: Vec<[f32; 12]>,
}

const COORD: f64 = 1.05;

impl Mondo {
    fn new(seme: u32) -> Self {
        Self { r: Dado(seme ^ 0x9E37_79B9), seme: (seme % 1_000_000) as i32, tn: 0.0, seq: 0, imp: 0.0, fig: [0; 2], pas: 1.0, turno: 0, mesc: 0, giro: 0.0, te: 9.0, pn: [0, 1, 2, 3, 4], ba: vec![], ste: vec![], leg: vec![], dro: vec![], frame: 0, ko: 0.0, nato: false, d: vec![] }
    }
    fn genera(&mut self, f: &Fo) {
        let s = self.seme;
        let r = |k: i32| hh(k, s, 5);
        self.fig = [(r(1) * 6.0) as usize; 2];
        self.pas = 1.0;
        self.ba = (0..16).map(|b| {
            let h = 0.25 + r(b + 10).powi(2) * 3.0;
            Banda { h, ht: h, v: if r(b + 40) < 0.5 { -1.0 } else { 1.0 } * (0.15 + 0.85 * r(b + 60)), ph: r(b + 80) * 50.0, u: [1.0, 1.0, 2.0, 3.0, 0.6][(r(b + 100) * 5.0) as usize] }
        }).collect();
        let n = (420.0 * f.quan).round() as usize;
        self.ste = (0..n as i32).map(|i| [(r(i * 3 + 200) - 0.5) * 3.0, (r(i * 3 + 201) - 0.5) * 1.8, (r(i * 3 + 202) - 0.5) * 2.4]).collect();
        self.leg.clear();
        if f.fan == COORDINATE {
            // ognuno coi suoi due piu' vicini
            for i in 0..n {
                let mut b = [(9.0, 0), (9.0, 0)];
                for j in 0..n {
                    if i == j { continue; }
                    let (a, c) = (self.ste[i], self.ste[j]);
                    let d = (0..3).map(|k| (a[k] - c[k]).powi(2)).sum::<f64>();
                    if d < b[0].0 { b = [(d, j), b[0]]; } else if d < b[1].0 { b[1] = (d, j); }
                }
                for (d, j) in b { if j > i || d < 0.03 { self.leg.push((i, j, d)); } }
            }
        }
        let m = (150.0 * f.quan).round() as usize;
        self.dro = (0..m).map(|i| Drone { p: formazione(0, i, m), h: r(i as i32 + 3000), t: Default::default() }).collect();
    }
    /// lo scatto muove i dati, il cambio passa a un'altra figura
    fn scatto(&mut self) {
        self.seq += 1;
        self.imp = 1.0;
        for b in &mut self.ba { if self.r.n() < 0.35 { b.ht = 0.25 + (self.r.n() as f64).powi(2) * 3.0; } }
    }
    fn figura(&mut self, fan: usize) {
        if self.pas > 0.5 { self.fig[0] = self.fig[1]; }
        let n = if fan == SCIAME { FORMAZIONI } else { 6 };
        let v = self.fig[1];
        self.fig[1] = if v < n { (v + 1 + self.r.i(n - 1)) % n } else { self.r.i(n) };
        self.pas = 0.0;
        self.mesc += 1;
    }
    fn accento(&mut self, fan: usize, snr: usize) {
        if self.te < 0.6 || snr == 0 { return; }
        self.te = 0.0;
        let a = if snr == 3 { self.turno += 1; 1 + (self.turno - 1) % 2 } else { snr };
        if a == 1 { return self.figura(fan); }
        self.mesc += 1;
        for b in &mut self.ba { if self.r.n() < 0.5 { b.v = -b.v; } b.ht = 0.25 + (self.r.n() as f64).powi(2) * 3.0; }
    }

    #[allow(clippy::too_many_arguments)]
    fn ins(&mut self, ty: f32, a: [f64; 4], b: [f64; 4], c: usize, al: f64, sp: f64) {
        if self.d.len() >= CAP || al < 0.004 { return; }
        let z = |v: f64| v as f32;
        self.d.push([z(a[0]), z(a[1]), z(a[2]), z(a[3]), z(b[0]), z(b[1]), z(b[2]), z(b[3]), ty, c as f32, z(al), z(sp)]);
    }
    /// scritta: `su` = sullo schermo, altrimenti nello spazio
    #[allow(clippy::too_many_arguments)]
    fn testo(&mut self, x: f64, y: f64, z: f64, s: f64, t: &str, c: usize, al: f64, su: bool) {
        for (i, k) in t.chars().enumerate() { if let Some(g) = CAR.find(k) { self.ins(if su { 12.0 } else { 2.0 }, [x, y, z, s], [i as f64, 0.0, 0.0, g as f64], c, al, 1.0); } }
    }
    fn lin2(&mut self, a: [f64; 2], b: [f64; 2], c: usize, al: f64, s: f64) { self.ins(11.0, [a[0], a[1], 0.0, 0.0], [b[0], b[1], 0.0, 0.0], c, al, s); }
    fn lin3(&mut self, a: [f64; 3], b: [f64; 3], c: usize, al: f64, s: f64) { self.ins(1.0, [a[0], a[1], a[2], 0.0], [b[0], b[1], b[2], 0.0], c, al, s); }
    fn ret(&mut self, a: [f64; 2], b: [f64; 2], c: usize, al: f64) { let c = self.pn[c]; self.ins(13.0, [a[0], a[1], 0.0, 0.0], [b[0], b[1], 0.0, 0.0], c, al, 1.0); }
    fn pun(&mut self, p: [f64; 3], s: f64, c: usize, al: f64) { self.ins(0.0, [p[0], p[1], p[2], s], [0.0; 4], c, al, 1.0); }
    fn mir(&mut self, p: [f64; 3], s: f64, c: usize, al: f64, a: f64) { self.ins(4.0, [p[0], p[1], p[2], s], [0.0, 0.0, 0.0, a], c, al, 1.0); }

    /// fasce di codice a barre che scorrono
    fn codice(&mut self, f: &Fo) {
        let (a, seme, seq) = (f.a / f.zoom + 0.05, self.seme, self.seq);
        let mut tot = 0.0;
        for b in &mut self.ba[..f.sez] { b.h += (b.ht - b.h) * (1.0 - (-f.s * 9.0).exp()); tot += b.h; }
        let mut y = 1.0 / f.zoom + 0.02;
        let alto = 2.0 * y;
        for b in 0..f.sez {
            let bi = b as i32;
            self.ba[b].ph += f.s * f.vrate * f.vsc * self.ba[b].v * (0.35 + self.imp * f.imp * 1.3);
            let q = self.ba[b];
            let h = q.h / tot * alto;
            let (y1, y0) = (y, y - h);
            y = y0;
            let (u, o) = (0.02 * f.sca * q.u, q.ph);
            let (k0, k1) = (((-a - o) / u).floor() as i32, ((a - o) / u).ceil() as i32);
            let gp = (h * 0.12).min(0.012);
            let te = f.tes > 0.05 && h > 0.09;
            let ys = y0 + if te { 0.034 } else { 0.0 } + gp * 0.3;
            let lb = f.ban[(b * 3 + 2) % 16];
            for k in k0..=k1 {
                if hh(k, bi * 7 + self.mesc, seme) > f.den * (0.35 + 0.5 * hh(k >> 4, bi, seme + 3)) { continue; }
                let g = hh(k, bi, seme + 1);
                let w = u * if g < 0.7 { 0.12 + 0.2 * g } else { 0.4 + hh(k, bi, seme + 2) * 1.6 };
                let x = k as f64 * u + o;
                let hi = if f.ordi > 0.0 { 1.0 - f.ordi * hh(k, bi, seme + 6) * 0.8 } else { 1.0 };
                let yy = ys + (y1 - gp - ys) * (1.0 - hi);
                let fi = w < 0.0075 * f.sca;
                self.ret([x, yy], [x + w, y1 - gp], if fi { 1 } else if g > 0.93 { 4 } else if g > 0.83 { 3 } else { 2 }, if fi { 0.8 } else { 0.55 } * (0.55 + f.ban[(k & 15) as usize] * f.amp * 0.8 + lb * 0.25 + self.imp * 0.2));
            }
            if te {
                let st = ((0.34 / u).round() as i32).max(12);
                let mut k = k0.div_euclid(st) * st + if k0.rem_euclid(st) > 0 { st } else { 0 };
                while k <= k1 {
                    if hh(k, bi, 9) < f.tes * 1.3 { self.testo(k as f64 * u + o, y0 + 0.016, 0.0, 0.024, &format!("{} {}", esa(hh(k, bi, seme), 6), num(k as f64 / 100.0, 2)), if hh(k, bi, 3) < 0.1 { 4 } else { 2 }, 0.9, true); }
                    k += st;
                }
            }
            if f.lin > 0.05 { self.lin2([-a, y0], [a, y0], 2, 0.5 * f.lin, 1.0); }
            if f.lin > 0.3 && hh(bi, seq, 4) < f.lin * 0.6 { let x = (hh(bi, seq, 6) * 2.0 - 1.0) * a; self.lin2([x, y0], [x, y1], 4, 0.95, 1.4); }
        }
    }
    fn matrice(&mut self, f: &Fo) {
        let (seme, a, h, td) = (self.seme, f.a / f.zoom, 1.0 / f.zoom, self.tn);
        let g = 0.046 * f.sca / f.quan.sqrt();
        let gx = g * 0.72;
        let (c, r) = (((2.0 * a / gx).ceil() as i32 + 1).min(180), ((2.0 * h / g).ceil() as i32 + 1).min(110));
        let sl = (td * 9.0).floor() as i32;
        let s1 = self.seq >> 1;
        for b in 0..f.sez as i32 {
            let (x, y) = ((hh(b, s1, seme) * c as f64).floor(), (hh(b, s1, seme + 1) * r as f64).floor());
            let (w, q) = (2.0 + (hh(b, s1, seme + 2).powi(2) * c as f64 * 0.35).floor(), 1.0 + (hh(b, s1, seme + 3).powi(2) * r as f64 * 0.25).floor());
            self.ret([-a + x * gx, h - (y + q) * g], [-a + (x + w) * gx, h - y * g], if b % 4 == 3 { 4 } else if b & 1 == 1 { 2 } else { 3 }, 0.42 + 0.3 * self.imp * f.imp);
        }
        for i in 0..c {
            let gr = (i as f64 / (4.0 + 4.0 * hh(i >> 4, 0, seme))) as i32;
            let off = (td * (hh(gr, 1, seme) * 2.0 - 1.0) * 2.4 * f.vsc0 * 2.0).floor() as i32;
            let lb = f.ban[(gr * 5 % 16) as usize];
            for j in 0..r {
                let jj = j + off;
                let q = hh(gr, jj >> 2, seme + 7);
                if q > f.den * 0.9 { continue; }
                let z = hh(i, jj, seme + if hh(i, jj, 2) < 0.12 + f.ordi * 0.4 { sl } else { 0 });
                let wv = 0.5 + 0.5 * (i as f64 * 0.09 + j as f64 * 0.13 - self.tn * 2.2 + gr as f64).sin();
                let al = (0.34 + 0.85 * wv * wv * q + if hh(i, jj, 8) < 0.4 { lb * f.amp * 0.8 } else { 0.0 }) * (0.8 + 0.4 * self.imp);
                self.ins(12.0, [-a + i as f64 * gx, h - (j as f64 + 0.5) * g, 0.0, g * 0.86], [0.0, 0.0, 0.0, (z * 16.0).floor()], if z > 0.985 { 4 } else if q < 0.2 { 1 } else if q > 0.5 { 3 } else { 2 }, al.min(1.3), 1.0);
            }
        }
        if f.tes > 0.1 {
            for k in 0..(1.0 + f.tes * 4.0).round() as i32 {
                let s2 = self.seq >> 2;
                let (x, y, z) = ((hh(k, s2, 31) * 1.5 - 0.95) * a, (hh(k, s2, 32) * 1.6 - 0.8) * h, 0.1 + 0.16 * hh(k, s2, 33));
                let t = if k & 1 == 1 { num((td * 0.7 + k as f64).sin() * 1e3, 2) } else { format!("{:08}", ((td * 997.0 + k as f64 * 7919.0) % 1e8) as u32) };
                self.testo(x, y, 0.0, z, &t, if k == 0 { 4 } else { self.pn[1] }, 0.8, true);
            }
        }
    }
    /// punti nello spazio con le loro misure, e un piano che li legge
    fn coordinate(&mut self, f: &Fo) {
        let (s, tn, l) = (f.sca, self.tn, f.lin);
        let x0 = ((tn * 0.16 * f.vsc0 + self.imp * 0.1) % 1.0) * 3.4 - 1.7;
        let (tb, k) = (f.turb * 0.18, f.nsca * 1.3);
        let ste = std::mem::take(&mut self.ste);
        let mut pt = Vec::with_capacity(ste.len());
        for (i, a) in ste.iter().enumerate() {
            let n = i as i32;
            let mut p = [a[0] * s + tb * noi(a[0] * k, a[1] * k, tn * 0.3), a[1] * s + tb * noi(a[1] * k + 9.0, a[2] * k, tn * 0.3), a[2] * s + tb * noi(a[2] * k + 5.0, a[0] * k, tn * 0.27)];
            if f.esp > 0.01 { p = p.map(|x| x * (1.0 + f.esp * (0.3 + hh(n, 3, 3)))); }
            pt.push(p);
            let (d, b) = (p[0] - x0, f.ban[i & 15] * f.amp);
            let sc = (-d * d * 90.0).exp();
            self.pun(p, (0.0032 + 0.006 * hh(n, 1, 1).powi(4) + 0.006 * b) * f.dim, if hh(n, 2, 2) < 0.08 { 4 } else if hh(n, 5, 2) < 0.3 { 3 } else { 1 }, 0.45 + b + sc);
            if sc > 0.35 && l > 0.05 { self.lin3(p, [p[0], -COORD * s, p[2]], 2, 0.55 * sc * l, 1.0); self.lin3(p, [p[0], p[1], -1.3 * s], 2, 0.4 * sc * l, 1.0); }
            if (i as f64) < 14.0 + f.tes * 70.0 && f.tes > 0.03 {
                self.testo(p[0] + 0.018, p[1] + 0.02, p[2], 0.026, &format!("{} {}", num(p[0], 3), num(p[1], 3)), if i % 9 == 0 { 4 } else { 2 }, 0.75, false);
                if i % 5 == 0 { self.mir(p, 0.022 + 0.02 * b, if i % 10 > 0 { 1 } else { 4 }, 0.9, 1.0); }
            }
        }
        self.ste = ste;
        for q in 0..self.leg.len() {
            let (i, j, d) = self.leg[q];
            if hh(i as i32, j as i32, self.seq >> 1) < l * f.den * 1.3 { self.lin3(pt[i], pt[j], if d < 0.012 { 1 } else { 2 }, 0.28 + 0.5 * f.ban[(i + j) & 15] * f.amp, 1.0); }
        }
        let y = -COORD * s;
        for i in -6..=6 {
            let q = i as f64 / 6.0;
            self.lin3([q * 1.7 * s, y, -1.4 * s], [q * 1.7 * s, y, 1.4 * s], 2, 0.22 * l, 1.0);
            self.lin3([-1.7 * s, y, q * 1.4 * s], [1.7 * s, y, q * 1.4 * s], 2, 0.22 * l, 1.0);
        }
        self.lin3([x0, y, -1.4 * s], [x0, y, 1.4 * s], 4, 0.9, 1.4);
        self.lin3([x0, y, -1.4 * s], [x0, s, -1.4 * s], 4, 0.9, 1.4);
    }
    fn onde(&mut self, f: &Fo) {
        let (seme, tn) = (self.seme, self.tn);
        let m = (seme + self.mesc) % 3;
        let nl = ((62.0 * f.quan).round() as usize).clamp(6, 150);
        let ns = ((CAP - 900) / nl).min(150);
        let (am, t, tb) = (f.amp * 0.13, tn * 1.3 * f.vsc0, f.turb);
        let (f1, f2) = (3.0 + hh(seme, 1, 1) * 5.0, 7.0 + hh(seme, 2, 1) * 16.0);
        for i in 0..nl {
            let (v, n) = (i as f64 / (nl - 1) as f64, i as i32);
            let (k, fetta) = (v * 2.0 - 1.0, (i * f.sez / nl) as i32);
            let sp = if hh(fetta, self.seq >> 1, 4) < 0.5 { (hh(fetta, self.seq, 5) - 0.5) * f.taglio * 0.9 } else { 0.0 };
            let mut a: Option<[f64; 3]> = None;
            for j in 0..=ns {
                let u = j as f64 / ns as f64 * 2.0 - 1.0;
                let en = (-u * u * 2.6).exp();
                let bl = f.ban[((u.abs() * 15.0) as usize).min(15)];
                let c = (u * f1 + t + k * 3.0).sin() * (k * 4.0 - t * 0.6).sin();
                let d = (u * f2 * (1.0 + tb) + t * 2.3 + k * 9.0 * tb).sin();
                let y = am * ((c * 0.9 + d * 0.35 * (tb + 0.2) + noi(u * 3.0 * f.nsca, k * 3.0, tn * 0.4) * tb) * en * (1.0 + self.imp * f.imp * 0.5) + bl * en * 2.4 * hh(n, 3, 3));
                let p = match m {
                    0 => [(u + sp) * 1.55, y * 2.4 - 0.25, k * 1.25],
                    1 => [(u + sp) * f.a * 1.05 / f.sca, k * 1.02 + y * 0.55, 0.0],
                    _ => { let (g, q) = ((u * 0.5 + 0.5) * TAU + t * 0.05, 0.16 + 0.78 * v + y * 0.8 + sp * 0.2); [g.cos() * q, g.sin() * q, 0.0] }
                };
                if let Some(a) = a {
                    let l = 0.3 + 0.55 * en + bl * 0.6;
                    self.ins(if m == 1 { 11.0 } else { 1.0 }, [a[0], a[1], a[2], 0.0], [p[0], p[1], p[2], 0.0], if i % 11 == 5 { 4 } else if fetta % 3 == 1 { 3 } else { 1 }, l * (0.35 + 0.55 * f.den0), 1.0);
                }
                a = Some(p);
            }
        }
        if f.tes > 0.05 && m != 2 {
            for i in (0..nl).step_by(((nl as f64 / 14.0).round() as usize).max(1)) {
                let k = i as f64 / (nl - 1) as f64 * 2.0 - 1.0;
                let t = format!("{:.1} HZ", 20.0 * 2f64.powf(i as f64 / nl as f64 * 10.0));
                if m == 1 { self.testo(-f.a * 0.97, k * 1.02 + 0.018, 0.0, 0.024, &t, 2, 0.9 * f.tes + 0.2, true); } else { self.testo(1.62, -0.25, k * 1.25, 0.024, &t, 2, 0.9 * f.tes + 0.2, false); }
            }
        }
    }
    /// raggi che partono da sorgenti e disegnano piani nell'aria
    fn fasci(&mut self, f: &Fo) {
        let ee = f.sez.clamp(2, 9);
        let n = ((26.0 * f.quan * 5.0 / (ee + 1) as f64).round() as usize).max(3);
        let (k, tb, ex, al) = (lisc(self.pas), f.turb * 0.12, 1.0 + f.esp * 0.4, f.lin * 0.9 + 0.12);
        let t = self.tn * 0.5 * f.vsc0;
        let [fa, fb] = self.fig;
        for e in 0..ee {
            let c = [1, 3, 2, 4, 3][e % 5];
            let vivo = if hh(e as i32, self.seq, 8) < 0.35 + f.den0 * 0.65 { 1.0 } else { 0.18 };
            for i in 0..n {
                let (a, b) = (raggio(fa, e, ee, i, n, t, f.sca), raggio(fb, e, ee, i, n, t, f.sca));
                let o: [f64; 3] = std::array::from_fn(|j| lerp(a[0][j], b[0][j], k));
                let z: [f64; 3] = std::array::from_fn(|j| lerp(a[1][j], b[1][j], k) * ex + tb * noi(i as f64 * 0.3 + j as f64 * 9.0, e as f64 * 3.0, self.tn));
                let bl = f.ban[(i + e * 3) & 15] * f.amp;
                let sp = if hh(i as i32 >> 1, e as i32, self.seq) < f.taglio * 0.7 { 0.0 } else { 1.0 };
                let l = al * vivo * sp * (0.45 + bl * 1.1 + self.imp * f.imp * 0.45);
                if l < 0.01 { continue; }
                let mut u = o;
                for j in 1..=3 {
                    let t = j as f64 / 3.0;
                    let p = std::array::from_fn(|q| lerp(o[q], z[q], t));
                    self.lin3(u, p, c, l * (1.15 - t * 0.75), 1.0);
                    if f.den0 > 0.3 { self.lin3(u, p, if c == 1 { 2 } else { c }, l * (1.1 - t) * 0.13, 9.0); }
                    u = p;
                }
                self.pun(z, 0.007 * f.dim * (1.0 + bl), c, l * 1.5);
                if f.tes > 0.05 && hh(i as i32, e as i32, 4) < f.tes * 0.18 { self.testo(z[0] + 0.02, z[1] + 0.02, z[2], 0.026, &format!("{} {}", num(z[0], 3), num(z[1], 3)), 2, 0.8, false); }
            }
            let o = raggio(fb, e, ee, n >> 1, n, t, f.sca)[0];
            self.mir(o, 0.04 + 0.03 * self.imp, 4, 0.8 * vivo, (e & 1) as f64);
        }
    }
    /// cornici che si muovono in formazione, ognuna con dentro il suo segnale
    fn telai(&mut self, f: &Fo) {
        let n = ((16.0 * f.quan).round() as usize).clamp(4, 44);
        let (k, s, tb) = (lisc(self.pas), f.sca, f.turb * 0.14);
        let m = (4.0 + f.den0 * 16.0).round() as usize;
        let (t, tn, seq) = (self.tn * 0.45 * f.vsc0, self.tn, self.seq);
        let [fa, fb] = self.fig;
        for i in 0..n {
            let ii = i as i32;
            let (a, b) = (telaio(fa, i, n, t), telaio(fb, i, n, t));
            let v: [f64; 8] = std::array::from_fn(|j| lerp(a[j], b[j], k));
            let bl = f.ban[i & 15] * f.amp;
            let ex = 1.0 + f.esp * (0.3 + 0.8 * hh(ii, 2, 2));
            let ((s1, c1), (s2, c2), (s3, c3)) = (v[5].sin_cos(), v[6].sin_cos(), v[7].sin_cos());
            let (w, h) = (v[3] * (1.0 + bl * 0.25 + self.imp * f.imp * 0.07), v[4] * (1.0 + bl * 0.25));
            let tr = [tb * noi(i as f64, 1.0, tn), tb * noi(i as f64, 5.0, tn)];
            let q = |x: f64, y: f64| {
                let (x, y) = (x * w, y * h);
                let (xx, yy) = (x * c3 - y * s3, x * s3 + y * c3);
                let (y2, z2) = (yy * c2, yy * s2);
                [(v[0] * ex + xx * c1 + z2 * s1 + tr[0]) * s, (v[1] * ex + y2 + tr[1]) * s, (v[2] * ex - xx * s1 + z2 * c1) * s]
            };
            let ac = hh(ii, seq, 3) < 0.12;
            let c = if ac { 4 } else { [1, 3, 2][i % 3] };
            let l = 0.35 + 0.45 * f.lin + bl * 0.6 + if ac { self.imp * 0.6 } else { 0.0 };
            let g = [q(-1.0, -1.0), q(1.0, -1.0), q(1.0, 1.0), q(-1.0, 1.0)];
            for j in 0..4 { self.lin3(g[j], g[(j + 1) & 3], c, l, 1.6); }
            if hh(ii, seq >> 1, 6) < 0.35 + f.den0 * 0.5 {
                let (md, off) = (hh(ii, self.mesc, 7), hh(ii, 3, 7));
                for j in 0..m {
                    let y = (j as f64 + 0.5) / m as f64 * 1.8 - 0.9;
                    let h = f.ban[(j + i) & 15] * f.amp;
                    if md < 0.4 {
                        let w = 0.12 + 0.75 * (h * 1.2 + 0.35 * hh(j as i32, ii, 1)).min(1.0);
                        self.lin3(q(-0.9, y), q(-0.9 + 1.8 * w, y), if ac { 4 } else { 3 }, 0.3 + h * 0.6, 1.0);
                    } else if md < 0.7 {
                        let x = ((y / 1.8 + 0.5 + tn * 0.13 * f.vsc0 + off) % 1.0) * 1.8 - 0.9;
                        self.lin3(q(x, -0.9), q(x, 0.9), 2, 0.4 + h * 0.5, 1.0);
                    } else {
                        let sl = (hh(j as i32 >> 2, ii, seq) - 0.5) * f.taglio * 0.5;
                        self.lin3(q(-0.9, y + sl), q(0.9, -y * 0.2 + sl), if c == 1 { 2 } else { c }, 0.22 + h * 0.5, 1.0);
                    }
                }
            }
            if f.tes > 0.05 && hh(ii, 1, 4) < f.tes { self.testo(g[3][0], g[3][1] + 0.025, g[3][2], 0.026, &format!("T{i:02} {}", num(v[5] % 6.28, 2)), if ac { 4 } else { 2 }, 0.85, false); }
            if f.lin > 0.35 && i > 0 && self.pas >= 1.0 && hh(ii, seq >> 2, 2) < 0.3 {
                let o = telaio(fb, i - 1, n, t);
                self.lin3([o[0] * s, o[1] * s, o[2] * s], q(0.0, 0.0), 2, 0.3 * f.lin, 0.8);
            }
        }
    }
    /// sequenze di dati, e gli archi che collegano i punti che si somigliano
    fn legami(&mut self, f: &Fo) {
        let (a, rr) = (f.a / f.zoom, f.sez.clamp(2, 7));
        let (k, fa, fb) = (lisc(self.pas), self.fig[0] % 3, self.fig[1] % 3);
        let (tn, seme, mesc) = (self.tn, self.seme, self.mesc);
        let (s, g0) = ((0.75 + f.sca * 0.25).min(1.15), tn * 0.05 * f.vsc0);
        let bin = |f: usize, r: usize, u: f64, h: f64| -> [f64; 2] {
            let v = r as f64 / (rr - 1) as f64 * 2.0 - 1.0;
            match f {
                0 => [(u * 2.0 - 1.0) * a * 0.94, v * 0.8 + h],
                1 => { let g = (r as f64 + u * 0.93) / rr as f64 * TAU + g0; [g.cos() * (0.82 + h), g.sin() * (0.82 + h)] }
                _ => [v * a * 0.82 + h, (1.0 - u * 2.0) * 0.92],
            }
        };
        let bb = |r: usize, u: f64, h: f64| { let (p, q) = (bin(fa, r, u, h), bin(fb, r, u, h)); [lerp(p[0], q[0], k) * s, lerp(p[1], q[1], k) * s] };
        let nt = ((130.0 * f.quan).round() as usize).min(220);
        for r in 0..rr {
            let ri = r as i32;
            for j in 0..40 { self.lin2(bb(r, j as f64 / 40.0, 0.0), bb(r, (j + 1) as f64 / 40.0, 0.0), 2, 0.5 * f.lin + 0.15, 1.0); }
            for j in 0..nt {
                let ji = j as i32;
                if hh(ji, ri, seme + mesc) > 0.3 + f.den0 * 0.6 { continue; }
                let u = (j as f64 / nt as f64 + tn * 0.012 * f.vsc0 * if r & 1 == 1 { -1.0 } else { 1.0 }).rem_euclid(1.0);
                let (bl, g) = (f.ban[j * 16 / nt] * f.amp, hh(ji, ri, seme + 4));
                let l = 0.012 + 0.045 * g * g + bl * 0.09 + 0.02 * self.imp * f.imp * g;
                self.lin2(bb(r, u, 0.0), bb(r, u, l), if g > 0.96 { 4 } else if g > 0.8 { 3 } else { 1 }, 0.4 + bl * 0.7, if g > 0.93 { 4.0 } else { 1.0 });
            }
            if f.tes > 0.05 { for j in 0..9 { if hh(j, ri, 6) < f.tes * 1.2 {
                let p = bb(r, j as f64 / 9.0, -0.035);
                self.testo(p[0], p[1], 0.0, 0.022, &esa(hh(j, ri, seme), 5), if j % 4 > 0 { 2 } else { 4 }, 0.85, true);
            } } }
        }
        let (ex, tb) = (f.esp * 0.5, f.turb * 0.12);
        // punto che tira l'arco: verso il centro, o a meta' strada dall'altra sequenza
        let cp = |f: usize, r: usize, u: f64, t: usize| {
            let p = bin(f, r, u, 0.0);
            let c = if f == 0 { 1 } else { 0 };
            if f == 1 { return p.map(|x| x * (0.12 + ex * 0.6)); }
            let mut o = p;
            o[c] = if t == r { p[c] + if r * 2 < rr { 1.0 } else { -1.0 } * (if f == 0 { 0.3 } else { 0.35 } + ex) } else { lerp(p[c], bin(f, t, u, 0.0)[c], 0.55 + ex) };
            o
        };
        let quanti = (150.0 * f.quan).round() as i32;
        for i in 0..quanti {
            let e = if hh(i, 2, 5) < 0.45 { self.seq } else { self.seq >> 2 };
            if hh(i, e, seme) > 0.3 + f.den0 * 0.7 { continue; }
            let g = i % (f.sez as i32 * 2).max(3);
            let r = (hh(g, 1, seme + mesc) * rr as f64) as usize;
            let t = (r + if hh(g, 8, seme) < 0.8 { 1 + (hh(g, 2, seme + mesc) * (rr - 1) as f64) as usize } else { 1 }) % rr;
            let u = (hh(g, 3, seme) * 0.8 + 0.1 + (hh(i, 4, seme) - 0.5) * 0.09 * (1.0 + f.ordi0 * 4.0)).clamp(0.01, 0.99);
            let v = (hh(g, 5, seme + mesc) * 0.8 + 0.1 + (hh(i, 6, seme) - 0.5) * 0.16 * (1.0 + f.ordi0 * 3.0)).clamp(0.01, 0.99);
            let tr = [tb * noi(i as f64, 1.0, tn), tb * noi(i as f64, 7.0, tn)];
            let mx = |x: [f64; 2], y: [f64; 2]| [lerp(x[0], y[0], k) * s + tr[0], lerp(x[1], y[1], k) * s + tr[1]];
            let (p0, p3) = (bb(r, u, 0.0), bb(t, v, 0.0));
            let (p1, p2) = (mx(cp(fa, r, u, t), cp(fb, r, u, t)), mx(cp(fa, t, v, r), cp(fb, t, v, r)));
            let bl = f.ban[(g & 15) as usize] * f.amp;
            let col = if g % 7 == 3 { 4 } else { [1, 3, 2][(g % 3) as usize] };
            let al = (0.2 + 0.5 * f.lin) * (0.55 + bl * 1.2 + self.imp * 0.3);
            let ph = (tn * 0.5 * f.vsc0 * (0.4 + hh(i, 9, 9)) + hh(i, 7, 9)) % 1.4;
            let mut o = p0;
            for j in 1..=20 {
                let w = j as f64 / 20.0;
                let z = 1.0 - w;
                let p = std::array::from_fn(|q| z * z * z * p0[q] + 3.0 * z * z * w * p1[q] + 3.0 * z * w * w * p2[q] + w * w * w * p3[q]);
                let q = (-((w - ph) * 7.0).powi(2)).exp();
                self.lin2(o, p, col, al * (0.6 + q * 1.8), 1.0 + q * 0.8);
                o = p;
            }
        }
    }
    fn sciame(&mut self, f: &Fo) {
        let (tn, l, n) = (self.tn, f.lin, self.dro.len());
        let e = 1.0 - (-f.s * f.vrate * (1.6 + self.imp * 4.0)).exp();
        let (tb, ex) = (f.turb * 0.35, 1.0 + f.esp * 0.9);
        let (z, c) = (tn * 0.25 * f.vsc0).sin_cos();
        self.frame = self.frame.wrapping_add(1);
        let mut dro = std::mem::take(&mut self.dro);
        for (i, d) in dro.iter_mut().enumerate() {
            let (q, b) = (formazione(self.fig[1], i, n), f.ban[i & 15] * f.amp);
            let r = [q[0] * c - q[2] * z, q[1] + 0.10 * (tn * 1.7 + i as f64 * 0.35).sin() * f.vita + b * 0.22, q[0] * z + q[2] * c];
            for j in 0..3 {
                let v = r[j] * f.sca * ex + tb * noi(q[0] * f.nsca + j as f64 * 7.0, (q[1] + q[2]) * f.nsca, tn * 0.4 + d.h * 3.0 * f.ordi0);
                d.p[j] += (v - d.p[j]) * e * (0.5 + d.h);
            }
            if self.frame % 2 == 0 { d.t.push_back(d.p); if d.t.len() > 12 { d.t.pop_front(); } }
            let a = if d.h > 0.93 { 4 } else if d.h > 0.7 { 3 } else { 1 };
            let p = d.p;
            self.pun(p, (0.0085 + 0.012 * b) * f.dim, a, 1.1 + b);
            self.pun(p, 0.03 * f.dim, if a == 1 { 2 } else { a }, 0.10 + 0.2 * b + 0.12 * self.imp);
            if l > 0.02 {
                for j in 1..d.t.len() { self.lin3(d.t[j - 1], d.t[j], a, 0.6 * l * j as f64 / 12.0, 1.0); }
                if d.h < l * 0.5 { self.lin3(p, [p[0], -1.0, p[2]], 2, 0.4 * l, 0.8); }
            }
            if f.tes > 0.05 && (i as f64) < f.tes * 40.0 { self.testo(p[0] + 0.025, p[1] + 0.025, p[2], 0.024, &format!("N{i:03} {}", num(p[1], 2)), 2, 0.85, false); }
        }
        if l > 0.05 {
            let max = 0.055 * f.sca * f.den0 * 1.6;
            for i in 0..n { for j in i + 1..n {
                let (a, b) = (dro[i].p, dro[j].p);
                let d = (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2);
                if d < max { self.lin3(a, b, 2, (0.5 - d * 7.0 / f.sca) * l + 0.06, 1.0); }
            } }
        }
        self.dro = dro;
        for i in 0..11 {
            let a = i as f64 / 5.0 - 1.0;
            self.lin3([a * 1.7, -1.0, -1.6], [a * 1.7, -1.0, 1.6], 2, 0.2 * l, 1.0);
            self.lin3([-1.7, -1.0, a * 1.6], [1.7, -1.0, a * 1.6], 2, 0.2 * l, 1.0);
        }
    }
}

const FORMAZIONI: usize = 7;
/// formazioni dello sciame: onda, sfera, elica, anelli, cubo, nastro, colonne
fn formazione(f: usize, i: usize, n: usize) -> [f64; 3] {
    let (x, m) = (i as f64, n as f64);
    match f {
        0 => { let q = m.sqrt().ceil(); [((x % q) / (q - 1.0) - 0.5) * 2.4, 0.12 * x.sin(), ((x / q).floor() / (q - 1.0) - 0.5) * 2.0] }
        1 => { let y = 1.0 - 2.0 * (x + 0.5) / m; let (a, r) = (x * 2.39996, (1.0 - y * y).sqrt()); [r * a.cos() * 0.8, y * 0.75, r * a.sin() * 0.8] }
        2 => { let t = x / m; let a = t * TAU * 5.0; [a.cos() * 0.65, t * 1.6 - 0.8, a.sin() * 0.65] }
        3 => { let (a, k) = (x / m * TAU * 3.0, (i % 3) as f64); [a.cos() * (0.45 + 0.3 * k), 0.1 * (k - 1.0), a.sin() * (0.45 + 0.3 * k)] }
        4 => { let q = m.cbrt().ceil(); let f = |v: f64| (v / (q - 1.0) - 0.5) * 1.4; [f(x % q), f((x / q).floor() % q), f((x / q / q).floor())] }
        5 => { let t = x / m * 2.0 - 1.0; [t * 1.5, (t * 5.0).sin() * 0.45, (t * 4.0).cos() * 0.5 + ((i % 4) as f64 - 1.5) * 0.16] }
        _ => [((i % 5) as f64 - 2.0) * 0.5, (i / 5) as f64 / (m / 5.0) * 1.7 - 0.85, 0.0],
    }
}
/// un raggio dei fasci: da dove parte e dove arriva
fn raggio(f: usize, e: usize, ee: usize, i: usize, n: usize, t: f64, s: f64) -> [[f64; 3]; 2] {
    let x = e as f64;
    let a = x / ee as f64 * TAU + 0.4;
    let q = i as f64 / (n - 1) as f64 * 2.0 - 1.0;
    let lato = x / (ee - 1) as f64 * 2.0 - 1.0;
    let g = if e & 1 == 1 { -1.0 } else { 1.0 };
    let (o, d) = match f {
        0 => ([lato * 1.5, -1.0, -0.6], [q * 1.3 + (t + x).sin() * 0.7, 1.9, (t * 0.7 + x * 2.0).sin() * 0.9]),
        1 => {
            let o = [a.cos() * 1.7, a.sin(), (a * 2.0).sin() * 0.8];
            let m = [(t * 0.8).sin() * 0.6, (t * 0.6).cos() * 0.4];
            (o, [(m[0] - o[0]) * 2.0 + q * 0.5 * (t + x).cos(), (m[1] - o[1]) * 2.0 + q * 0.5 * (t + x).sin(), -o[2] * 2.0 + q * 0.6])
        }
        2 => ([-1.9 * g, lato * 0.85 + 0.12 * (t + x).sin(), q * 1.2], [3.8 * g, (t * 0.9 + x * 1.3).sin() * 0.5, 0.0]),
        3 => { let b = (q + 1.0) * PI + t; ([lato * 1.3, 1.0, 0.0], [b.cos() * (0.45 + 0.3 * (t + x).sin()), -2.0, b.sin() * 0.6]) }
        4 if e & 1 == 1 => ([q * 1.6, -1.1, -0.5 + x * 0.2], [(t + x).sin() * 0.5, 2.3, 0.0]),
        4 => ([-1.8, q, -0.5 + x * 0.2], [3.6, (t + x).cos() * 0.5, 0.0]),
        _ => { let b = q * PI + t * 0.4 * g; ([b.cos() * (0.35 + 0.2 * x), b.sin() * (0.35 + 0.2 * x), -1.8], [(b + 0.9 * g).cos() * 0.6, (b + 0.9 * g).sin() * 0.6, 3.4]) }
    };
    [o.map(|v| v * s), std::array::from_fn(|k| (o[k] + d[k]) * s)]
}
/// una cornice dei telai: centro, mezza misura, tre giri
fn telaio(f: usize, i: usize, n: usize, t: f64) -> [f64; 8] {
    let (x, m) = (i as f64, n as f64);
    let u = x / (m - 1.0);
    match f {
        0 => { let k = 0.18 + u * 0.62; [0.0, 0.0, 0.0, k, k, t * 0.6 + u * 1.5, t * 0.4 + u * 1.1, 0.0] }
        1 => { let z = ((u + t * 0.08) % 1.0) * 4.2 - 2.9; [(z + t).sin() * 0.18, (z * 1.3 + t).cos() * 0.12, z, 0.95, 0.62, 0.0, 0.0, (t + z).sin() * 0.25] }
        2 => {
            let q = (m * 1.7).sqrt().ceil();
            let r = (m / q).ceil();
            let (c, g) = (x % q, (x / q).floor());
            [(c / (q - 1.0).max(1.0) - 0.5) * 3.0, (g / (r - 1.0).max(1.0) - 0.5) * 1.7, 0.0, 1.35 / q, 0.75 / r, (t * 1.5 + c * 0.6).sin() * 1.2, (t + g).cos() * 0.8, 0.0]
        }
        3 => { let a = u * TAU * (m - 1.0) / m + t * 0.4; [a.cos() * 1.15, 0.12 * (t * 2.0 + x).sin(), a.sin() * 1.15, 0.2, 0.55, PI / 2.0 - a, 0.0, 0.0] }
        4 => [(u - 0.5) * 3.1, 0.35 * (t * 1.6 + x * 0.55).sin(), 0.0, 0.07 + 1.0 / m, 0.75, 0.0, 0.0, (t + x * 0.3).sin() * 0.12],
        _ => { let a = u * TAU * 1.5 + t * 0.5; [a.cos() * 0.75, u * 1.7 - 0.85, a.sin() * 0.75, 0.4, 0.12, PI / 2.0 - a, 0.3 * (t + x).sin(), 0.0] }
    }
}

fn eff(c: &Comune<D>, k: &str) -> f32 {
    let (m, z) = (c.mm(k), c.zg(k));
    match k {
        "amp" => z * (1.0 + m * 1.6),
        "den" => (z + m * (1.0 - z)).min(1.0),
        "vsc" => z * (1.0 + m * 3.0),
        "esp" => z + m * 0.9,
        "turb" => z + m * 1.2,
        "taglio" => (z + m * 0.8).min(1.4),
        "ordi" => (z + m * 0.7).min(1.0),
        "th" => z * (1.0 + m * 2.0),
        "dim" => z * (1.0 + m * 1.6),
        "lumi" => z * (1.0 + m * 0.7),
        "sfal" => (z + m * 0.6).min(1.2),
        "sci" => (z + m * 0.6).min(1.0),
        "zoom" => z * (1.0 + m * 0.35),
        "abe" => z + m * 14.0,
        "bag" => z + m * 0.9,
        "dof" => z + m * 0.8,
        _ => z,
    }
}

/// dodici momenti a meta' risoluzione
struct Passati { tutti: wgpu::TextureView, uno: Vec<wgpu::TextureView>, dis: (u32, u32), testa: usize, t: f32, tela: Tx }
impl Passati {
    fn new(d: &wgpu::Device, dis: (u32, u32)) -> Self {
        let (w, h) = ((dis.0 / 2).max(4), (dis.1 / 2).max(4));
        let tx = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("dati passati"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: STORIA as u32 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: OUTF, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        });
        let uno = (0..STORIA as u32).map(|i| tx.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() })).collect();
        Self { tutti: tx.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }), uno, dis, testa: 0, t: 0.0, tela: mk(d, dis.0, dis.1, OUTF) }
    }
}

struct Ch { c: Comune<D>, m: Mondo, ma: Tx, s: [Tx; 2], ub: wgpu::Buffer, vb: wgpu::Buffer, nube: Option<[wgpu::BindGroup; 2]>, pas: Option<Passati> }

struct Segni { p: wgpu::RenderPipeline, cs: wgpu::ComputePipeline, pt: wgpu::RenderPipeline, pa: wgpu::RenderPipeline, bgl: [wgpu::BindGroupLayout; 4], smp: wgpu::Sampler, atl: wgpu::Texture, atl_v: wgpu::TextureView, atl_d: Option<Vec<Vec<u8>>> }
fn sorgente(s: &str) -> String { format!("{SH_CAM}{s}") }
fn sorgente_pa() -> String { format!("{VS}{BASE}{SU}{SH_PA}") }
impl Segni {
    fn new(d: &wgpu::Device) -> Self {
        let (vf, fr, co) = (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::ShaderStages::FRAGMENT, wgpu::ShaderStages::COMPUTE);
        let e = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let tex = |view_dimension| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension, multisampled: false };
        let smpt = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let b = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let sto = |read_only| b(wgpu::BufferBindingType::Storage { read_only });
        let lay = |x: &[wgpu::BindGroupLayoutEntry]| d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("dati"), entries: x });
        let d2 = wgpu::TextureViewDimension::D2;
        let bgl = [
            lay(&[ub(0, false), e(1, fr, tex(d2)), e(2, fr, smpt)]),
            lay(&[e(0, co, b(wgpu::BufferBindingType::Uniform)), e(1, co, sto(false))]),
            lay(&[e(0, vf, b(wgpu::BufferBindingType::Uniform)), e(1, wgpu::ShaderStages::VERTEX, sto(true))]),
            lay(&[e(0, fr, tex(d2)), e(1, fr, tex(wgpu::TextureViewDimension::D2Array)), e(2, fr, smpt), ub(3, false)]),
        ];
        let pl = |i: usize| d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl[i])], ..Default::default() });
        let sm = |n: &str, s: String| d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(n), source: wgpu::ShaderSource::Wgsl(s.into()) });
        let uno = wgpu::BlendFactor::One;
        let p = trio::pipeline(d, "dati", &sm("dati", sorgente(SH_SEGNI)), &pl(0), ("vs", "fs"), 48, &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4], F16, uno);
        let cs = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("dati nube"), layout: Some(&pl(1)), module: &sm("dati nube", sorgente(SH_NUBE)), entry_point: Some("cs"), compilation_options: Default::default(), cache: None });
        let pt = trio::pipeline(d, "dati punti", &sm("dati punti", sorgente(SH_PUNTI)), &pl(2), ("vs", "fs"), 0, &[], F16, uno);
        let m = sm("dati pannelli", sorgente_pa());
        let pa = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dati pannelli"), layout: Some(&pl(3)),
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_pa"), compilation_options: Default::default(), targets: &[Some(OUTF.into())] }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
        });
        let l = wgpu::FilterMode::Linear;
        let smp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: l, min_filter: l, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        let atl_d = atlante();
        let atl = d.create_texture(&wgpu::TextureDescriptor { label: Some("dati caratteri"), size: wgpu::Extent3d { width: ATL.0 as u32, height: ATL.1 as u32, depth_or_array_layers: 1 }, mip_level_count: atl_d.len() as u32, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        Self { p, cs, pt, pa, bgl, smp, atl_v: atl.create_view(&Default::default()), atl, atl_d: Some(atl_d) }
    }
    /// i caratteri sulla scheda, la prima volta
    fn carica(&mut self, q: &wgpu::Queue) {
        for (l, d) in self.atl_d.take().into_iter().flatten().enumerate() {
            let (w, h) = ((ATL.0 >> l) as u32, (ATL.1 >> l) as u32);
            q.write_texture(wgpu::TexelCopyTextureInfo { texture: &self.atl, mip_level: l as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, &d, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: None }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        }
    }
}

fn passi() -> Vec<crate::pagina::Passo> {
    let mut v = trio::passi();
    v.push(passo("fs_tr", &[SH_TR], 2, F16));
    v.push(passo("fs_to", &[SU, SH_TO], 1, OUTF));
    v
}

pub struct Gpu {
    kit: Option<(Kit, Segni)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Segni)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader dati".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Segni::new(&dev))); });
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

    /// prepara il frame del canale. `ear`: bassi, medi, alti, kick
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Dati, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, segni)) = &mut self.kit else { return };
        segni.carica(queue);
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let tela = || mk(device, dis.0, dis.1, F16);
        let uni = wgpu::BufferUsages::UNIFORM;
        let Ch { c, m, ma, s: sc, ub: ubuf, vb, nube, pas: storia } = self.chans.entry(ch).or_insert_with(|| {
            let mut c = Comune::new(device, p, ch, t, dis, &TARGETS, &STRUT);
            let seme = (c.caso.n() * 1e6) as u32;
            Ch { c, m: Mondo::new(seme), ma: tela(), s: [tela(), tela()], ub: buf(device, "dati", 512, uni), vb: buf(device, "dati", CAP * 48, wgpu::BufferUsages::VERTEX), nube: None, pas: None }
        });
        if (ma.w, ma.h) != dis { *ma = tela(); *sc = [tela(), tela()]; }
        let pas = c.passo(device, p, ear, t, dis, &self.spettro, FANTASIE, Some(m.imp as f32));
        let (s, v) = (pas.s, pas.v);
        let (w, h) = (dis.0 as f32, dis.1 as f32);
        let (asp, u1) = (w / h, w.min(h) / 1080.0);
        let fan = c.fan;
        let (e, z) = (|k: &str| eff(c, k) as f64, |k: &str| p.g(k) as f64);
        let mut f = Fo {
            fan, a: asp as f64, s: s as f64, vrate: z("vrate"), zoom: c.zg("zoom") as f64, quan: z("quan"), sca: z("sca"), den0: z("den"), sez: (p.g("sez") as usize).clamp(1, 16), vsc0: z("vsc"), ordi0: z("ordi"),
            tes: z("tes"), lin: z("lin"), imp: z("imp"), nsca: z("nsca"), vita: z("vita"),
            den: e("den"), vsc: e("vsc"), ordi: e("ordi"), amp: e("amp"), turb: e("turb"), esp: e("esp"), taglio: e("taglio"), dim: e("dim"), ban: [0.0; BAN],
        };
        if pas.nuovo || !m.nato { m.seme = (m.r.n() * 1e6) as i32; m.genera(&f); } else if pas.cambi > 0 { m.genera(&f); }
        m.nato = true;
        m.te += s;
        m.tn += v as f64;
        m.imp *= (-s as f64 * 5.0).exp();
        m.pas = (m.pas + v as f64 * 0.55).min(1.0);
        m.ko += (p.g("orto") - m.ko) * (1.0 - (-s * 6.0).exp());
        if p.g("srot") > 0.0 { let q = p.g("gvel"); m.giro = (m.giro + v * (q + c.mm("gvel") * if q < 0.0 { -140.0 } else { 140.0 }).to_radians()) % std::f32::consts::TAU; }
        // scatti: sul kick, a tempo, o tutti e due; ogni `acc` cambia la figura, e dal vivo a meta' strada quello che
        // la pagina fa sullo snare
        let (scat, acc, snr) = (p.g("scat") as usize, p.g("acc") as u32, p.g("snr") as usize);
        let colpi = (pas.kick && (scat > 0 || !c.audio)) as u32 + c.orologio(v, p.g("bat"), scat != 1) as u32;
        for _ in 0..colpi {
            m.scatto();
            c.cb += 1;
            if acc == 0 { continue; }
            if c.cb % acc == 0 { m.figura(fan); } else if c.audio && acc > 1 && c.cb % acc == acc / 2 { m.accento(fan, snr); }
        }
        if c.comando(p, 0) { m.scatto(); }
        if c.comando(p, 1) { m.figura(fan); }

        let col = c.colori(p);
        // le campiture non prendono mai un colore bianco
        let bianco = |i: usize| col[i][0].min(col[i][1]).min(col[i][2]) > 0.5;
        let k = [2, 3, 4, 1].into_iter().find(|i| !bianco(*i)).unwrap_or(2);
        m.pn = std::array::from_fn(|i| if i > 0 && bianco(i) { k } else { i });
        f.ban = c.ban.map(|x| x as f64);
        m.d.clear();
        match fan {
            0 => m.codice(&f),
            1 => m.matrice(&f),
            COORDINATE => m.coordinate(&f),
            3 => m.onde(&f),
            SCIAME => m.sciame(&f),
            FASCI => m.fasci(&f),
            TELAI => m.telai(&f),
            LEGAMI => m.legami(&f),
            _ => {}
        }
        let spazio = fan > 1 && fan < LEGAMI;
        let zo = eff(c, "zoom") * if spazio { (1.0 + 0.3 * p.g("avv") * (1.0 - (c.tl * 0.2).cos() as f32)) * if asp < 1.0 { (asp * 0.95).max(0.45) } else { 1.0 } } else { 1.0 };
        let (ro, q) = (c.zg("rol").to_radians(), c.mm("scossa") * 0.07);
        let punti = if (FRAMMENTI..=COLATE).contains(&fan) { ([90000.0, 75000.0, 95000.0][fan - FRAMMENTI] * p.g("quan") * if u1 < 0.6 { 0.6 } else { 1.0 }).min(NUBE as f32) as u32 } else { 0 };
        let giro = if matches!(fan, COLATE | FASCI | TELAI) { 0.6 * m.giro.sin() } else { m.giro };
        let (esp, imp, quan) = (f.esp as f32, m.imp as f32, p.g("quan"));
        let mut u = vec![
            giro, c.zg("inc").to_radians().clamp(-1.55, 1.55), 3.2, m.ko, asp, zo, ro.cos(), ro.sin(),
            (c.zg("cx") + (m.r.n() - 0.5) * q) * asp, c.zg("cy") + (m.r.n() - 0.5) * q, h / 2.0, eff(c, "th") * u1,
            (m.tn * f.vsc0) as f32, (m.seme % 97) as f32, f.turb as f32 + p.g("ordi") * 0.3, p.g("nsca"),
            esp * if fan == COLATE { 0.12 } else { 1.0 } + if fan == ERUZIONE { imp * p.g("imp") * 0.12 } else { 0.0 }, f.taglio as f32, 2.0 + p.g("sez") * 1.4, imp,
            fan as f32 - 4.0, (m.fig[0] % 6) as f32, (m.fig[1] % 6) as f32, m.pas as f32,
            f.amp as f32, 1.7 * f.dim as f32 * u1.max(0.7) * zo.powf(0.35), [0.34, 0.36, 0.4][(fan.max(4) - 4).min(2)] * (0.4 + p.g("den") * 0.8) / quan.sqrt(), punti as f32,
        ];
        for q in &col { u.extend([q[0], q[1], q[2], 0.0]); }
        u.extend(c.ban);
        u.extend([0.0; 4]);
        queue.write_buffer(ubuf, 0, bytemuck::cast_slice(&u));
        if !m.d.is_empty() { queue.write_buffer(vb, 0, bytemuck::cast_slice(&m.d)); }
        let gruppo = |l: &wgpu::BindGroupLayout, x: &[wgpu::BindingResource]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: l, entries: &x.iter().enumerate().map(|(i, r)| wgpu::BindGroupEntry { binding: i as u32, resource: r.clone() }).collect::<Vec<_>>() });
        if punti > 0 {
            let n = nube.get_or_insert_with(|| { let b = buf(device, "dati nube", NUBE * 32, wgpu::BufferUsages::STORAGE); [1, 2].map(|i| gruppo(&segni.bgl[i], &[ubuf.as_entire_binding(), b.as_entire_binding()])) });
            let mut r = g.enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("dati nube"), timestamp_writes: None });
            r.set_pipeline(&segni.cs);
            r.set_bind_group(0, &n[0], &[]);
            r.dispatch_workgroups(punti.div_ceil(64), 1, 1);
        }
        let (atl, smp) = (wgpu::BindingResource::TextureView(&segni.atl_v), wgpu::BindingResource::Sampler(&segni.smp));
        let bg = gruppo(&segni.bgl[0], &[ubuf.as_entire_binding(), atl, smp.clone()]);
        {
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("dati"), color_attachments: &[at(&ma.view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT))], ..Default::default() });
            if let (Some(n), true) = (&nube, punti > 0) { r.set_pipeline(&segni.pt); r.set_bind_group(0, &n[1], &[]); r.draw(0..4, 0..punti); }
            r.set_pipeline(&segni.p);
            r.set_bind_group(0, &bg, &[]);
            r.set_vertex_buffer(0, vb.slice(..));
            r.draw(0..4, 0..m.d.len() as u32);
        }
        let te = eff(c, "sci");
        kit.pass(g, TR, &sc[1].view, &[&ma.view, &sc[0].view], &[if te > 0.004 { (0.6 + 0.385 * te).powf(s * 60.0) } else { 0.0 }, 0.0, 0.0, 0.0]);
        sc.swap(0, 1);
        let fondo = [col[0][0], col[0][1], col[0][2], 0.0];
        let np = p.g("pan");
        if np > 1.0 {
            if storia.as_ref().is_none_or(|x| x.dis != dis) { *storia = Some(Passati::new(device, dis)); }
            let x = storia.as_mut().unwrap();
            kit.pass(g, TO, &x.tela.view, &[&sc[0].view], &fondo);
            x.t += s;
            if x.t > 0.07 { x.t = 0.0; x.testa = (x.testa + 1) % STORIA; kit.pass(g, CP, &x.uno[x.testa], &[&x.tela.view, &x.tela.view], &[0.0; 4]); }
            queue.write_buffer(ubuf, 256, bytemuck::cast_slice(&[np, p.g("pav"), c.zg("rit"), eff(c, "sfal"), x.testa as f32, (m.seme % 50) as f32 + (m.mesc % 9) as f32 * 0.37, 3.0 * u1, asp]));
            let ur = wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: ubuf, offset: 256, size: wgpu::BufferSize::new(32) });
            let bg = gruppo(&segni.bgl[3], &[wgpu::BindingResource::TextureView(&x.tela.view), wgpu::BindingResource::TextureView(&x.tutti), smp, ur]);
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("dati pannelli"), color_attachments: &[at(c.aa(), wgpu::LoadOp::Clear(wgpu::Color::BLACK))], ..Default::default() });
            r.set_pipeline(&segni.pa);
            r.set_bind_group(0, &bg, &[]);
            r.draw(0..3, 0..1);
        } else { kit.pass(g, TO, c.aa(), &[&sc[0].view], &fondo); }
        // il colore piu' vivo, per le macchie bianche
        let vivo = |x: &[f32; 3]| x[0].max(x[1]).max(x[2]) - x[0].min(x[1]).min(x[2]);
        let k = (2..5).fold(col[1], |a, i| if vivo(&col[i]) > vivo(&a) { col[i] } else { a });
        let k = Coda { spec: p.g("spec"), asp, abe: eff(c, "abe"), bag: eff(c, "bag"), lumi: eff(c, "lumi"), mac: c.zg("mac"), lim: c.zg("lim"), dof: eff(c, "dof"), ruo: c.zg("ruo").to_radians(), so: 0.1, zo: 1.0, ro: 0.0, j: [0.0; 2], k };
        c.finisci(kit, g, p, s, &k);
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).and_then(|c| c.c.out()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parametri() {
        let mut p = Dati::default();
        p.apply(&json!({ "fan": 19, "sca": 0.1, "accento": true, "col": ["#ff0000"] }));
        assert_eq!((p.g("fan"), p.g("sca"), p.cmd), (10.0, 0.4, [0, 1, 0, 0]));
        let mut q = Dati::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col, q.colb), (p.v, p.col, p.colb));
        for k in STRUT { Dati::ix(k); }
        for t in &TARGETS[1..] { assert!(*t == "scossa" || PARAMS.iter().any(|p| p.0 == *t), "{t}"); }
    }
    #[test]
    fn shader_validi() {
        for (n, s) in [("segni", sorgente(SH_SEGNI)), ("nube", sorgente(SH_NUBE)), ("punti", sorgente(SH_PUNTI)), ("pannelli", sorgente_pa())] { trio::valida(n, &s); }
        for p in passi() { trio::valida(p.fs, &p.src); }
    }
    #[test]
    fn scritte() {
        assert_eq!((num(-1.5, 3), num(0.25, 2), esa(0.5, 6), esa(0.0, 5)), ("-1.500".into(), "+0.25".into(), "800000".into(), "00000".into()));
        let a = atlante();
        assert_eq!((a.len(), a[5].len()), (6, 32 * 12));
        // ogni carattere ha inchiostro nella sua cella, e non tocca le vicine
        for i in 0..CAR.len() {
            let (x0, y0) = (i % 16 * 64, i / 16 * 96);
            let q = |x: usize, y: usize| a[0][(y0 + y) * ATL.0 + x0 + x] as u32;
            assert!((0..96).flat_map(|y| (0..64).map(move |x| (x, y))).map(|(x, y)| q(x, y)).sum::<u32>() > 2000, "{i}");
            assert!((0..96).all(|y| q(0, y) + q(63, y) == 0), "{i}");
        }
    }
    /// ogni fantasia disegna, resta nei limiti e da' numeri buoni, anche coi cursori agli estremi
    #[test]
    fn dati_nei_limiti() {
        for fan in [0, 1, 2, 3, 7, 8, 9, 10] { for (quan, sez, x) in [(1.0, 5, 0.5), (3.0, 16, 1.0), (0.2, 1, 0.0)] {
            let f = Fo { fan, a: 16.0 / 9.0, s: 0.016, vrate: 1.0, zoom: 1.0, quan, sca: 1.0, den0: 0.7, sez, vsc0: 1.0, ordi0: x, tes: x, lin: x, imp: 1.0, nsca: 1.0, vita: 1.0, den: 0.7, vsc: 1.0, ordi: x, amp: 1.0, turb: x, esp: x, taglio: x, dim: 1.0, ban: [0.4; BAN] };
            let mut m = Mondo::new(77);
            m.genera(&f);
            for k in 0..24 {
                m.d.clear();
                m.tn += 0.3;
                m.te = 9.0;
                m.pas = (k % 5) as f64 / 4.0;
                if k % 3 == 0 { m.scatto(); m.accento(fan, 3); }
                match fan { 0 => m.codice(&f), 1 => m.matrice(&f), 2 => m.coordinate(&f), 3 => m.onde(&f), 7 => m.sciame(&f), 8 => m.fasci(&f), 9 => m.telai(&f), _ => m.legami(&f) }
                assert!(!m.d.is_empty() && m.d.len() <= CAP, "{fan} {quan}: {}", m.d.len());
                assert!(m.d.iter().flatten().all(|x| x.is_finite()), "{fan} {quan}");
                assert!(m.d.iter().all(|d| (1.0..=4.0).contains(&d[9])), "{fan}");
            }
        } }
    }
}
