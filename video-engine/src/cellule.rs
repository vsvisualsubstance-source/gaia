//! Cellule (24/12/2026): "Tessuto Cellule v2" (pagina WebGL2 di Mauro) portata nel motore come
//! generatore "cellule". Il colore sfocato decide dove va la materia, la materia porta il colore:
//! un flusso (sette forme, da Celle a Correnti) sposta le coordinate di un rumore a quattro valori,
//! con gocce e onde d'urto; sopra, il tessuto a cellule (membrane, nuclei, volume), i bordi, i veli,
//! le venature, le curve di livello; poi volume e luce, blur, mosh, scia, separazione RGB, bagliore.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "cellule" in ch.set). L'audio viene dalle
//! bande del motore (niente snare) e parte a zero. Blur e mosh sono accesi quando la quantita' e'
//! sopra zero (nella pagina c'e' anche una spunta). Non ci sono mouse, SVG e "comandi a colpi".
//!
//! Per la stabilita': i 120 passi con cui la pagina nasce gia' formata si fanno in 40 fotogrammi
//! invece che in uno, le texture degli effetti nascono solo quando servono, e il disegno si ferma a
//! 1080 righe (qualita' normale) anche con l'uscita a 4K. Gli shader si preparano fuori dal ciclo.

use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Passo, Tinte, Tx, MAXP, MAXT};
use std::collections::HashMap;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 85] = [
    n("forma", 0.0, 0.0, 6.0), n("formaB", 2.0, 0.0, 6.0), f("fus", 0.12, 0.0, 1.0), f("morf", 2.0, 0.0, 10.0), f("cel", 0.8, 0.2, 4.0),
    f("ruv", 0.45, 0.0, 1.5), f("amp", 1.0, 0.0, 3.0), f("mor", 0.3, 0.0, 1.0), f("mem", 9.0, 1.0, 40.0), f("nit", 0.8, 0.0, 1.0),
    f("tw", 0.0, -2.0, 2.0), f("dis", 0.15, 0.0, 2.0),
    // Gocce
    f("gocr", 0.3, 0.0, 8.0), f("gocd", 0.16, 0.02, 0.6), f("gocv", 2.4, 0.2, 8.0), f("gocc", 0.45, 0.0, 1.0),
    // Materia
    f("bor", 0.85, 0.0, 1.0), f("bsp", 2.2, 0.3, 8.0), f("bgr", 0.7, 0.0, 4.0), f("celq", 0.3, 0.0, 1.0), f("vela", 0.35, 0.0, 1.0),
    f("vene", 0.3, 0.0, 1.0), f("venes", 26.0, 5.0, 80.0), f("ril", 0.15, 0.0, 2.0),
    // Cellule del tessuto
    f("tes", 0.85, 0.0, 1.0), f("tesd", 1.0, 0.2, 4.0), f("tesm", 0.8, 0.0, 1.0), f("tesw", 0.13, 0.02, 0.6), f("tesv", 0.7, 0.0, 1.5),
    f("nuc", 0.6, 0.0, 1.0), f("tesc", 0.4, 0.0, 1.0),
    // Volume e luce
    f("vol", 0.8, 0.0, 1.5), f("vola", 3.0, 0.5, 8.0), f("luz", 125.0, -180.0, 180.0), f("luc", 0.3, 0.0, 1.0),
    // Curve di livello
    f("iso", 0.0, 0.0, 1.0), n("isn", 16.0, 2.0, 60.0), f("iss", 1.4, 0.4, 8.0), f("riem", 1.0, 0.0, 1.0),
    // Movimento
    f("speed", 0.9, 0.0, 3.0), f("evo", 0.7, 0.0, 3.0), f("der", 0.12, 0.0, 1.0), f("dera", -35.0, -180.0, 180.0),
    // Vista
    f("zoom", 1.08, 0.4, 6.0), f("rol", 0.0, -180.0, 180.0), f("panx", 0.0, -1.0, 1.0), f("pany", 0.0, -1.0, 1.0), f("gir", 0.0, -60.0, 60.0),
    f("vaga", 0.15, 0.0, 1.0), n("copie", 1.0, 1.0, 12.0),
    // RGB, mosh, blur, scia, bagliore
    f("sep", 0.0, 0.0, 60.0), f("sepa", 0.0, -180.0, 180.0), f("sepv", 0.7, 0.0, 2.0), f("mos", 0.0, 0.0, 1.0), f("mosb", 16.0, 4.0, 96.0),
    n("blut", 0.0, 0.0, 2.0), f("blu", 0.0, 0.0, 60.0), f("blua", 0.0, -180.0, 180.0), f("sfu", 1.0, 0.0, 1.0),
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 1.004, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.06, 0.0, 2.0), f("inte", 1.05, 0.1, 3.0),
    // Colore. inv: 0 nessuna, 1 negativo, 2 tinta complementare, 3 solo luce
    n("mis", 0.0, 0.0, 2.0), f("stac", 0.5, 0.0, 1.0), f("ban", 3.0, 1.0, 12.0), n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0),
    f("sat", 1.1, 0.0, 2.0), f("contr", 1.05, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0),
    // Palette
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 27.0), f("abass", 0.0, 0.0, 1.0), n("dmid", 11.0, 0.0, 27.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 6.0, 0.0, 27.0), f("ahigh", 0.0, 0.0, 1.0), n("dkick", 4.0, 0.0, 27.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': flusso a 620, 900 o 1300 righe, disegno a 720, 1080 o 1440
    n("res", 1.0, 0.0, 2.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 28] = ["", "amp", "vel", "goc", "onda", "tw", "dis", "bor", "vela", "ril", "iso", "spe", "inte", "zoom", "rot", "scossa", "bag", "scia", "tinta", "inv", "mix", "fus", "tesm", "nuc", "vol", "sep", "mos", "blu"];
/// "Spettro nelle celle"
pub const SPE: usize = 11;
fn ti(k: &str) -> usize { TARGETS.iter().position(|t| *t == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    const COL_A: [&'static str; 5] = ["#ff00dc", "#ff0012", "#4a0cff", "#00ff3c", "#000000"];
    const COL_B: [&'static str; 5] = ["#0050ff", "#00e0c0", "#6a00ff", "#ff0060", "#000006"];
    const CMD: &'static [&'static str] = &["goccia", "onda", "taglio"];
}
pub type Cellule = Pag<D>;

const NG: usize = 14;

const COMMON: &str = r#"
fn h1(q: f32) -> f32 { var p = fract(q * 0.1031); p *= p + 33.33; p *= p + p; return fract(p); }
fn h2(q: vec2<f32>) -> f32 { var p = fract(q.xyx * 0.1031); p += dot(p, p.yzx + 33.33); return fract((p.x + p.y) * p.z); }
fn h4(p: vec3<f32>) -> vec4<f32> {
    var q = fract(p.xyzx * vec4<f32>(0.1031, 0.1030, 0.0973, 0.1099));
    q += dot(q, q.wzxy + 33.33);
    return fract((q.xxyz + q.yzzw) * q.zywx) * 2.0 - 1.0;
}
// quattro rumori in un colpo: x,y = direzione, z = colore, w = altezza
fn vn(p: vec3<f32>) -> vec4<f32> {
    let i = floor(p);
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = mix(mix(h4(i), h4(i + vec3<f32>(1.0, 0.0, 0.0)), w.x), mix(h4(i + vec3<f32>(0.0, 1.0, 0.0)), h4(i + vec3<f32>(1.0, 1.0, 0.0)), w.x), w.y);
    let b = mix(mix(h4(i + vec3<f32>(0.0, 0.0, 1.0)), h4(i + vec3<f32>(1.0, 0.0, 1.0)), w.x), mix(h4(i + vec3<f32>(0.0, 1.0, 1.0)), h4(i + vec3<f32>(1.0, 1.0, 1.0)), w.x), w.y);
    return mix(a, b, w.z);
}
// come smoothstep del GLSL, anche coi limiti alla rovescia
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn tx(t: texture_2d<f32>, s: sampler, p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(t, s, p, 0.0); }
"#;

/// la materia: m = coordinata trasportata dal flusso, tag = goccia (serve u.fre ruv te dvx dvy)
const CAMPO: &str = r#"
const RO = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
fn campo(m0: vec2<f32>, tag: f32) -> vec4<f32> {
    var m = (m0 + vec2<f32>(u.dvx, u.dvy)) * u.fre + 40.0;
    var n = vn(vec3<f32>(m, u.te + tag * 3.0 + m.x * 0.21));
    m = RO * m;
    n += u.ruv * 0.5 * vn(vec3<f32>(m * 2.13 + 7.0, u.te * 1.3 + tag * 4.0 + 9.0));
    if (u.ruv > 0.3) { n += (u.ruv - 0.3) * 0.4 * vn(vec3<f32>(RO * m * 4.7 + 3.0, u.te * 1.7 + tag * 5.0 + 20.0)); }
    return clamp(n * 1.45, vec4<f32>(-1.6), vec4<f32>(1.6));
}
"#;

/// colore sfocato: decide dove va la materia
const SH_CAM: &str = r#"
struct U { fre: f32, ruv: f32, te: f32, dvx: f32, dvy: f32, asp: f32 };
@fragment fn fs_cam(i: VOut) -> @location(0) vec4<f32> {
    let e = 1.0 / vec2<f32>(textureDimensions(A));
    var o = vec4<f32>(0.0);
    for (var y = 0; y < 2; y++) { for (var x = 0; x < 2; x++) {
        let q = i.uv + (vec2<f32>(f32(x), f32(y)) * 2.0 - 1.0) * e;
        let s = tx(A, smp, q);
        o += 0.25 * campo((q - 0.5) * vec2<f32>(u.asp, 1.0) + s.xy, s.z);
    } }
    return o;
}
"#;

/// turbolenza: liscia, basta un quarto della misura (a piena misura costava 0,7 ms)
const SH_TUR: &str = r#"
struct U { asp: f32, cel: f32, tt: f32 };
@fragment fn fs_tur(i: VOut) -> @location(0) vec4<f32> {
    let a = vec3<f32>((i.uv - 0.5) * vec2<f32>(u.asp, 1.0) * 9.0 / u.cel, u.tt * 0.5);
    let e = 0.05;
    let n = vn(a).w;
    return vec4<f32>(0.05 * vec2<f32>(vn(a + vec3<f32>(0.0, e, 0.0)).w - n, n - vn(a + vec3<f32>(e, 0.0, 0.0)).w) / e * 0.5, 0.0, 1.0);
}
"#;

const SH_SFU: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_sfu(i: VOut) -> @location(0) vec4<f32> {
    var c = vec4<f32>(0.0);
    var w = 0.0;
    for (var k = -6; k <= 6; k++) {
        let x = f32(k);
        let g = exp(-x * x / 14.0);
        c += g * tx(A, smp, i.uv + vec2<f32>(u.dx, u.dy) * x);
        w += g;
    }
    return c / w;
}
"#;

/// stato: xy = spostamento della materia, z = tinta della goccia, w = velo della goccia
const SH_FLU: &str = r#"
struct U { fre: f32, ruv: f32, te: f32, dvx: f32, dvy: f32, asp: f32, dt: f32, amp: f32, mem: f32, nit: f32, tw: f32, dis: f32, tt: f32, g0: f32, g1: f32, g2: f32,
           mo: f32, fus: f32, cel: f32, txx: f32, txy: f32, bxx: f32, bxy: f32, ng: f32, K: array<vec4<f32>, 14>, J: array<vec4<f32>, 14> };
fn sat2(g: vec2<f32>, k: f32) -> vec2<f32> { return g / (k + length(g)); }
fn gz(s: texture_2d<f32>, q: vec2<f32>, e: vec2<f32>) -> vec4<f32> {
    // gradiente del colore (xy) e dell'altezza (zw)
    let a = tx(s, smp, q + vec2<f32>(e.x, 0.0)).zw - tx(s, smp, q - vec2<f32>(e.x, 0.0)).zw;
    let b = tx(s, smp, q + vec2<f32>(0.0, e.y)).zw - tx(s, smp, q - vec2<f32>(0.0, e.y)).zw;
    return vec4<f32>(a.x, b.x, a.y, b.y) / (2.0 * e.y);
}
fn gen(g: f32, q: vec2<f32>, p: vec2<f32>) -> vec2<f32> {
    let f = tx(B, smp, q);
    let F = u.fre;
    let bx = vec2<f32>(u.bxx, u.bxy);
    if (g < 0.5) { return sat2(f.xy, 0.35) * 0.15; }
    if (g < 1.5) { return -sat2(gz(B, q, bx * 1.5).zw / F, 0.35) * 0.13 + sat2(f.xy, 0.5) * 0.02; }
    if (g < 2.5) { let a = sat2(mix(gz(B, q, bx * 2.0).zw, gz(D, q, bx * 3.0).zw, 0.6) / F, 0.25); return vec2<f32>(-a.y, a.x) * 0.19; }
    if (g < 3.5) {
        let a = sat2(gz(D, q, bx * 3.0).zw / F, 0.2);
        let b = sat2(gz(D, q, bx * 4.0).xy / F, 0.2);
        return vec2<f32>(-a.y, a.x) * 0.13 + vec2<f32>(b.y, -b.x) * 0.12 + sat2(f.xy, 0.5) * 0.05;
    }
    if (g < 4.5) { return sat2(f.xy, 0.6) * 0.018; }
    if (g < 5.5) {
        let d = gz(D, q, bx * 2.5);
        let a = (gz(B, q, bx * 1.2).zw - d.zw) / F;
        let b = d.xy / F;
        return -sat2(a, 0.12) * 0.12 + sat2(vec2<f32>(-b.y, b.x), 0.4) * 0.07;
    }
    let y = p.y * F * 1.1;
    let a = vn(vec3<f32>(y, u.tt * 0.12, 3.0));
    let b = vn(vec3<f32>(p * F * 0.8 + 9.0, u.tt * 0.2));
    return vec2<f32>(a.x * 0.3, b.y * 0.06 + a.y * 0.02);
}
fn pre(q: vec2<f32>) -> vec4<f32> {
    if (u.nit <= 0.0) { return tx(A, smp, q); }
    let te = vec2<f32>(u.txx, u.txy);
    let s = q / te - 0.5;
    let i = floor(s);
    let f = s - i;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w = w1 + w2;
    let t0 = (i - 0.5) * te;
    let f1 = w2 / w;
    let t1 = (i + 0.5 + f1) * te;
    let t3 = (i + 2.5) * te;
    let k0 = w.x * w0.y; let k1 = w0.x * w.y; let k2 = w.x * w.y; let k3 = w3.x * w.y; let k4 = w.x * w3.y;
    let I = vec2<i32>(i);
    let M = vec2<i32>(textureDimensions(A)) - 1;
    let z = vec2<i32>(0);
    let a = textureLoad(A, clamp(I, z, M), 0);
    let b = textureLoad(A, clamp(I + vec2<i32>(1, 0), z, M), 0);
    let d = textureLoad(A, clamp(I + vec2<i32>(0, 1), z, M), 0);
    let e = textureLoad(A, clamp(I + vec2<i32>(1, 1), z, M), 0);
    // il campione semplice e quello in mezzo cadono fra questi quattro punti: niente altre letture
    let l = mix(mix(a, b, f.x), mix(d, e, f.x), f.y);
    let k = mix(mix(a, b, f1.x), mix(d, e, f1.x), f1.y);
    let c = (k0 * tx(A, smp, vec2<f32>(t1.x, t0.y)) + k1 * tx(A, smp, vec2<f32>(t0.x, t1.y)) + k2 * k
           + k3 * tx(A, smp, vec2<f32>(t3.x, t1.y)) + k4 * tx(A, smp, vec2<f32>(t1.x, t3.y))) / (k0 + k1 + k2 + k3 + k4);
    return mix(l, clamp(c, min(min(a, b), min(d, e)), max(max(a, b), max(d, e))), u.nit);
}
@fragment fn fs_flu(i: VOut) -> @location(0) vec4<f32> {
    let ax = vec2<f32>(u.asp, 1.0);
    let p = (i.uv - 0.5) * ax;
    var v = gen(u.g1, i.uv, p);
    if (u.mo < 1.0) { v = mix(gen(u.g0, i.uv, p), v, u.mo); }
    if (u.fus > 0.0) { v = mix(v, gen(u.g2, i.uv, p), u.fus); }
    v *= u.amp;
    if (u.tw != 0.0) { v += u.tw * 0.25 * vec2<f32>(-p.y, p.x) * exp(-dot(p, p) * 2.5); }
    if (u.dis > 0.0) { v += u.dis * tx(T, smp, i.uv).xy; }
    var sp = v * u.dt;
    // gocce: aprono la materia senza schiacciarla, come nel marmo ad acqua; J.x = 1 e' l'onda d'urto
    for (var k = 0; k < i32(u.ng); k++) {
        let K = u.K[k];
        if (K.z <= 0.0) { continue; }
        let d = p - K.xy;
        let r = length(d) + 1e-5;
        if (u.J[k].x > 0.5) { let z = (r - K.z) * 9.0; sp += d / r * K.w * exp(-z * z); }
        else {
            let r0 = sqrt(max(r * r - (K.z * K.z - K.w * K.w), 0.0));
            if (r > K.z || r0 > 0.0) { sp += d / r * (r - r0) * exp(-max(r - K.z * 2.0, 0.0) * 3.0); } else { sp += d * (1.0 - K.w / K.z); }
        }
    }
    let q = p - sp;
    var s = pre(q / ax + 0.5);
    s = vec4<f32>(s.xy - sp, s.zw) * exp(-u.dt / u.mem);
    for (var k = 0; k < i32(u.ng); k++) {
        let K = u.K[k];
        let J = u.J[k];
        if (K.z > 0.0 && J.x < 0.5 && J.w > 0.0) {
            let d = p - K.xy;
            s = mix(s, vec4<f32>(-d * 0.7, J.yz), clamp((K.z - length(d)) / u.txy * 0.7 + 0.5, 0.0, 1.0));
        }
    }
    return s;
}
"#;

/// la materia vista: colore, bordi, veli, venature, curve (in w quanto e' bordo)
const SH_MAT: &str = r#"
// vn con la pendenza dell'altezza (w): il rilievo non rifa' il rumore due volte per punto
struct Vg { n: vec4<f32>, g: vec3<f32> };
fn vng(p: vec3<f32>) -> Vg {
    let i = floor(p);
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let k = 30.0 * f * f * (f - 1.0) * (f - 1.0);
    let a = h4(i); let b = h4(i + vec3<f32>(1.0, 0.0, 0.0)); let c = h4(i + vec3<f32>(0.0, 1.0, 0.0)); let d = h4(i + vec3<f32>(1.0, 1.0, 0.0));
    let e = h4(i + vec3<f32>(0.0, 0.0, 1.0)); let g = h4(i + vec3<f32>(1.0, 0.0, 1.0)); let h = h4(i + vec3<f32>(0.0, 1.0, 1.0)); let l = h4(i + vec3<f32>(1.0, 1.0, 1.0));
    let ab = mix(a, b, w.x); let cd = mix(c, d, w.x); let eg = mix(e, g, w.x); let hl = mix(h, l, w.x);
    let lo = mix(ab, cd, w.y); let hi = mix(eg, hl, w.y);
    var o: Vg;
    o.n = mix(lo, hi, w.z);
    o.g = k * vec3<f32>(mix(mix(b.w - a.w, d.w - c.w, w.y), mix(g.w - e.w, l.w - h.w, w.y), w.z), mix(cd.w - ab.w, hl.w - eg.w, w.z), hi.w - lo.w);
    return o;
}
// come campo, piu' altezza prima del limite (h) e la sua pendenza su materia e tinta (g)
struct Cg { n: vec4<f32>, h: f32, g: vec3<f32> };
fn campo_g(m0: vec2<f32>, tag: f32) -> Cg {
    var m = (m0 + vec2<f32>(u.dvx, u.dvy)) * u.fre + 40.0;
    let a = vng(vec3<f32>(m, u.te + tag * 3.0 + m.x * 0.21));
    m = RO * m;
    let b = vng(vec3<f32>(m * 2.13 + 7.0, u.te * 1.3 + tag * 4.0 + 9.0));
    var n = a.n + u.ruv * 0.5 * b.n;
    var g = vec3<f32>(a.g.xy + vec2<f32>(0.21 * a.g.z, 0.0), 3.0 * a.g.z) + u.ruv * 0.5 * vec3<f32>(b.g.xy * 2.13 * RO, 4.0 * b.g.z);
    if (u.ruv > 0.3) {
        let c = vng(vec3<f32>(RO * m * 4.7 + 3.0, u.te * 1.7 + tag * 5.0 + 20.0));
        n += (u.ruv - 0.3) * 0.4 * c.n;
        g += (u.ruv - 0.3) * 0.4 * vec3<f32>(c.g.xy * 4.7 * RO * RO, 5.0 * c.g.z);
    }
    var o: Cg;
    o.h = n.w * 1.45;
    o.n = clamp(n * 1.45, vec4<f32>(-1.6), vec4<f32>(1.6));
    o.g = g * 1.45 * vec3<f32>(u.fre, u.fre, 1.0);
    return o;
}
struct U { fre: f32, ruv: f32, te: f32, dvx: f32, dvy: f32, asp: f32, copie: f32, zo: f32, ro: f32, panx: f32, pany: f32, resx: f32, resy: f32, ldx: f32, ldy: f32,
           celq: f32, bor: f32, bsp: f32, bgr: f32, vela: f32, vene: f32, venes: f32, ril: f32, iso: f32, isn: f32, iss: f32, riem: f32, mis: f32, stac: f32, ban: f32, inte: f32, spe: f32, sd: f32, ph: f32,
           tes: f32, tesk: f32, tesm: f32, tesw: f32, tesv: f32, nuc: f32, tesc: f32, puls: f32, p0: f32, p1: f32, C: array<vec4<f32>, 5>, Q: array<vec4<f32>, 16> };
fn sq(i: i32) -> f32 { let k = clamp(i, 0, 63); return u.Q[k / 4][k % 4]; }
fn spettro(x0: f32) -> f32 { let x = clamp(x0, 0.0, 1.0) * 63.0; let i = i32(x); return mix(sq(i), sq(i + 1), x - f32(i)); }
fn spec(q: vec2<f32>) -> vec2<f32> { return 1.0 - abs(q - 2.0 * floor(q / 2.0) - 1.0); }
fn st(p: vec2<f32>) -> vec4<f32> { return tx(A, smp, spec(p / vec2<f32>(u.asp, 1.0) + 0.5)); }
fn dom(p: vec2<f32>) -> vec2<f32> { return (spec(p / vec2<f32>(u.asp, 1.0) + 0.5) - 0.5) * vec2<f32>(u.asp, 1.0); }
fn sg(x: f32) -> f32 { let k = 1.0 + u.stac * u.stac * 14.0; return 0.5 + 0.5 * tanh(x * k) / tanh(k * 0.9); }
fn tav(n: vec4<f32>) -> vec3<f32> {
    if (u.mis < 0.5) {
        return mix(mix(u.C[0].rgb, u.C[1].rgb, clamp(sg(n.x * 0.8), 0.0, 1.0)), mix(u.C[2].rgb, u.C[3].rgb, ss(0.3, 0.95, n.z)), clamp(sg(n.y * 0.8 - 0.1), 0.0, 1.0));
    }
    let x = n.w * 0.5 + 0.5;
    if (u.mis < 1.5) {
        let y = fract(x * u.ban * 0.5 + u.ph) * 4.0;
        let i = floor(y);
        let w = mix(0.5, 0.02, u.stac);
        let a = i32(i) & 3;
        return mix(u.C[a].rgb, u.C[(a + 1) & 3].rgb, ss(0.5 - w, 0.5 + w, y - i));
    }
    return clamp(abs(fract(x * u.ban * 0.3 + n.x * 0.12 * (1.0 - u.stac) + u.ph + vec3<f32>(0.0, 2.0, 1.0) / 3.0) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}
// il tessuto: w.x = distanza dal centro della cellula, w.y = dalla membrana; dc = verso il centro
struct Cella { w: vec2<f32>, dc: vec2<f32>, id: vec4<f32> };
fn cellula(q: vec2<f32>, seme: f32) -> Cella {
    let i = floor(q);
    let f = q - i;
    var a = 9.0;
    var b = 9.0;
    var o: Cella;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let g = vec2<f32>(f32(x), f32(y));
        let h = h4(vec3<f32>(i + g + 17.0, seme));
        let w = u.te * 2.0 + h.z * 20.0;
        let d = g + 0.5 + h.xy * 0.27 + 0.1 * vec2<f32>(sin(w), cos(w * 0.83)) - f;
        let l = length(d) - 0.1 * h.w;
        if (l < a) { b = a; a = l; o.dc = d; o.id = h; } else { b = min(b, l); }
    } }
    o.w = vec2<f32>(a, b - a);
    return o;
}
// dischi traslucidi sovrapposti, portati dal flusso solo in parte: x = luce, yz = scarto di tinta
fn cellette(q: vec2<f32>, seme: f32) -> vec3<f32> {
    let i = floor(q);
    let f = q - i;
    var a = vec3<f32>(1.0, 0.0, 0.0);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let g = vec2<f32>(f32(x), f32(y));
        let h = h4(vec3<f32>(i + g + 90.0, seme));
        let w = u.te * 1.1 + h.z * 20.0;
        let d = g + 0.5 + h.xy * 0.42 + 0.1 * vec2<f32>(sin(w), cos(w * 0.8)) - f;
        let R = 0.62 + 0.3 * h.w + 0.08 * sin(w * 1.3);
        let l = length(d) / R;
        let k = ss(1.0, 0.93 - 0.2 * h.x * h.x, l);
        a = vec3<f32>(a.x * (1.0 + k * (h.z * 0.42 - 0.06 + 0.25 * ss(0.55, 1.0, l) * h.w)), a.yz + k * h.xy);
    } }
    return a;
}
@fragment fn fs_mat(i: VOut) -> @location(0) vec4<f32> {
    let fc = i.pos.xy;
    let pan = vec2<f32>(u.panx, u.pany);
    let dv = vec2<f32>(u.dvx, u.dvy);
    let Ld = vec2<f32>(u.ldx, u.ldy);
    let fre = u.fre;
    let C4 = u.C[4].rgb;
    var p = (i.uv - 0.5) * vec2<f32>(u.asp, 1.0);
    if (u.copie > 1.5) {
        let k = 6.2831853 / u.copie;
        var a = atan2(p.y, p.x) + u.ro;
        a = abs(a - k * floor(a / k) - k * 0.5);
        p = length(p) * vec2<f32>(cos(a), sin(a));
        p = p / u.zo + pan;
    } else { p = mat2x2<f32>(cos(u.ro), sin(u.ro), -sin(u.ro), cos(u.ro)) * p / u.zo + pan; }
    let px = 1.0 / 1080.0 / u.zo;
    let e = max(u.bsp * px, 0.7 / f32(textureDimensions(A).y));
    let a = st(p + vec2<f32>(e, 0.0));
    let b = st(p - vec2<f32>(e, 0.0));
    let c = st(p + vec2<f32>(0.0, e));
    let d = st(p - vec2<f32>(0.0, e));
    let X = (a.xy - b.xy) / (2.0 * e) + vec2<f32>(1.0, 0.0);
    let Y = (c.xy - d.xy) / (2.0 * e) + vec2<f32>(0.0, 1.0);
    let tz = length(vec2<f32>(a.z - b.z, c.z - d.z)) / (2.0 * e);
    let S = sqrt((dot(X, X) + dot(Y, Y)) * 0.5);
    let fro = ss(4.0, 22.0, (S + tz * 0.35) * min(1.0, sqrt(fre)));
    if (u.bgr > 0.0) {
        let g = h2(floor(fc * 1080.0 / u.resy / 1.5) + floor(u.sd)) * 6.283;
        let w = h2(floor(fc.yx * 1080.0 / u.resy / 1.5) + 7.0);
        p += vec2<f32>(cos(g), sin(g)) * w * w * u.bgr * px * 5.0 * ss(1.5, 8.0, S);
    }
    let s = st(p);
    let m = dom(p) + s.xy;
    var n: vec4<f32>;
    var cg: Cg;
    if (u.ril > 0.0) { cg = campo_g(m, s.z); n = cg.n; } else { n = campo(m, s.z); }
    var ce = vec3<f32>(1.0, 0.0, 0.0);
    if (u.celq > 0.0) {
        var q = (p + s.xy * 0.4 + dv * 0.6) * fre * 1.15;
        q += 0.12 * n.xy;
        ce = cellette(q, floor(s.z * 3.0) + 3.0);
        let c2 = cellette(RO * q * 2.3 + 5.0, 11.0);
        ce = vec3<f32>(ce.x * mix(1.0, c2.x, 0.6), ce.yz + c2.yz * 0.4);
        n += vec4<f32>(u.celq * vec3<f32>(ce.yz, ce.y - ce.z) * 0.42, 0.0);
    }
    var tf = 0.0;
    var TL = 1.0;
    var nk = 0.0;
    var nc = vec3<f32>(0.0);
    if (u.tes > 0.0) {
        // dove la materia si espande ogni cellula si divide: due ordini di grandezza sfumati uno nell'altro
        let lv = clamp(-log2(max(S, 0.05)) + 0.25, -1.0, 4.0);
        let l0 = floor(lv);
        let lf = ss(0.3, 0.7, lv - l0);
        tf = u.tes * (1.0 - ss(6.0, 17.0, S));
        var no = vec3<f32>(0.0);
        let nb = n.xyz * vec3<f32>(-1.0, -0.8, -0.7) + vec3<f32>(0.35, 0.2, 0.3);
        TL = 0.0;
        for (var j = 0; j < 2; j++) {
            let we = select(lf, 1.0 - lf, j == 0);
            if (we <= 0.0) { continue; }
            let k = fre * u.tesk * exp2(l0 + f32(j));
            var q = (m + dv) * k + s.z * 7.0;
            q += 0.3 * vn(vec3<f32>(q * 0.9, u.te * 0.8 + 4.0)).xy;
            let z = cellula(q, floor(s.z * 5.0) + 2.0);
            let aa = clamp(px * k * S * 1.3, 0.004, 0.3);
            let ed = z.w.y;
            let W = u.tesw * (1.0 + 0.5 * z.id.w);
            var t = (0.42 + 0.75 * ss(0.0, 0.6, ed) + 0.16 * z.id.z) * (1.0 - u.tesm * 0.93 * (1.0 - ss(W * 0.55 - aa, W + aa + 0.03, ed)));
            t += 0.22 * u.tesm * ss(W + aa, W * 1.5 + aa + 0.03, ed) * (1.0 - ss(W * 1.5 + 0.03, W * 2.6 + 0.1, ed));
            var g = vec2<f32>(dot(z.dc, X), dot(z.dc, Y)) / max(S, 0.05);
            g /= max(1.0, length(g) * 1.2);
            t *= max(0.12, 1.0 - u.tesv * 1.35 * dot(g, Ld));
            no += we * z.id.xyz;
            let R = (0.15 + 0.05 * z.id.w) * (1.0 + u.puls * 0.7);
            let nd = length(z.dc + 0.09 * z.id.yz);
            let y = 1.0 - ss(R - aa - 0.02, R + aa + 0.02, nd);
            nk += we * y;
            nc += we * (0.3 + 0.5 * (1.0 - ss(0.0, R, nd)) + u.puls * 0.8);
            t *= 1.0 - 0.4 * u.nuc * (1.0 - ss(R, R + 0.14, nd)) * (1.0 - y);
            TL += we * t;
        }
        n += vec4<f32>(tf * u.tesc * no * 0.75, 0.0);
        nk *= u.nuc * tf;
        nc *= tav(vec4<f32>(nb, n.w));
    }
    var col = tav(n);
    // le mescole tra tinte lontane non devono ingrigire
    let hi = max(col.r, max(col.g, col.b));
    let lo = min(col.r, min(col.g, col.b));
    if (hi > 0.0) { col = (col - lo * 0.75) * hi / max(hi - lo * 0.75, 1e-3); }
    var L = mix(1.0, clamp(ce.x, 0.25, 1.7), u.celq) * mix(1.0, TL, tf);
    if (u.vela > 0.0) {
        let k = vn(vec3<f32>((m + dv) * fre * 1.7 + 60.0, u.te * 0.8 + s.z * 6.0));
        var y = 0.5 + 0.5 * tanh(k.x * 4.0);
        y = y * 0.6 + 0.4 * (0.5 + 0.5 * tanh(k.y * 5.0));
        L *= 1.0 - u.vela * (0.75 * (1.0 - y) + 0.35 * ss(1.2, 6.0, S)) + u.vela * 0.12;
        L *= 1.0 + u.vela * s.w * 0.7;
    }
    if (u.vene > 0.0) {
        let k = vn(vec3<f32>(m * u.venes, u.te * 0.6));
        let z = vn(vec3<f32>(RO * m * u.venes * 3.1, 2.0));
        let y = 1.0 - abs(k.x + 0.5 * z.y);
        L *= 1.0 + u.vene * (0.55 * (y * y - 0.45) + 0.25 * z.x) * ss(26.0, 5.0, S);
    }
    if (u.ril > 0.0) {
        let E = 0.004 / sqrt(fre);
        let r = st(p + vec2<f32>(E, 0.0));
        let t = st(p + vec2<f32>(0.0, E));
        let hx = clamp(cg.h + dot(cg.g, vec3<f32>(dom(p + vec2<f32>(E, 0.0)) + r.xy - m, r.z - s.z)), -1.6, 1.6) - n.w;
        let hy = clamp(cg.h + dot(cg.g, vec3<f32>(dom(p + vec2<f32>(0.0, E)) + t.xy - m, t.z - s.z)), -1.6, 1.6) - n.w;
        var g = vec2<f32>(hx, hy) / E / fre;
        g /= 1.0 + 0.35 * length(g);
        L *= max(0.12, 1.0 + u.ril * 0.55 * dot(g, vec2<f32>(-0.6, 0.8)));
    }
    let H = n.w * 0.5 + 0.5;
    if (u.spe > 0.0) { L *= 1.0 + u.spe * (1.5 * spettro(H) - 0.35); }
    col = mix(col, nc, nk);
    L = mix(L, max(L, 0.9), nk);
    col = mix(C4, col, clamp(L, 0.0, 1.0)) * max(L, 1.0);
    col = mix(C4, col, u.riem * (1.0 - u.bor * fro));
    let x = H * u.isn;
    let w = length(vec2<f32>(dpdx(x), dpdy(x)));
    if (u.iso > 0.0) {
        let l = abs(fract(x) - 0.5) / max(w, 1e-5);
        let k = clamp(max(u.iss * u.resy / 1080.0, 1.2) * 0.5 + 0.5 - l, 0.0, 1.0) * ss(1.1, 0.35, w) * (1.0 - fro) * (1.0 - ss(0.4, 2.5, tz));
        var t = tav(n);
        t /= max(max(t.r, max(t.g, t.b)), 0.2);
        col = mix(col, mix(t, C4, u.riem * 0.8), k * u.iso);
    }
    return vec4<f32>(max(col, vec3<f32>(0.0)) * u.inte, fro);
}
"#;

/// i bordi, sfocati, dicono quanto si e' vicini all'orlo di una massa: da li' ombra, luce e lucido
const SH_ORLO: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_orlo(i: VOut) -> @location(0) vec4<f32> {
    var c = 0.0;
    // media di 4x4 punti con quattro letture a meta' fra due punti
    for (var y = -1; y < 2; y += 2) { for (var x = -1; x < 2; x += 2) { c += tx(A, smp, i.uv + vec2<f32>(f32(x), f32(y)) * vec2<f32>(u.dx, u.dy)).a; } }
    return vec4<f32>(vec3<f32>(c / 4.0), 1.0);
}
"#;
const SH_VOL: &str = r#"
struct U { ldx: f32, ldy: f32, vol: f32, vola: f32, luc: f32 };
fn H(q: vec2<f32>) -> f32 { return 1.0 - exp(-tx(B, smp, q).r * (2.2 + u.vola * 1.6)); }
@fragment fn fs_vol(i: VOut) -> @location(0) vec4<f32> {
    var c = tx(A, smp, i.uv).rgb;
    let e = 2.0 / vec2<f32>(textureDimensions(B));
    let f = H(i.uv);
    let g = vec2<f32>(H(i.uv + vec2<f32>(e.x, 0.0)) - H(i.uv - vec2<f32>(e.x, 0.0)), H(i.uv + vec2<f32>(0.0, e.y)) - H(i.uv - vec2<f32>(0.0, e.y))) * (1.2 + u.vola);
    var l = dot(g, vec2<f32>(u.ldx, u.ldy));
    l /= 1.0 + abs(l) * 0.9;
    c *= (1.0 - min(u.vol, 1.0) * 0.62 * f * f) * max(0.1, 1.0 + u.vol * 1.05 * l);
    let m = max(c.r, max(c.g, c.b));
    c += mix(c / max(m, 0.05), vec3<f32>(1.0), 0.25) * pow(max(l * 1.35 - 0.12, 0.0), 2.5) * u.luc * 1.3 * ss(0.02, 0.3, m);
    return vec4<f32>(c, 1.0);
}
"#;
/// rosso da una parte, blu dall'altra: lo scarto cambia lungo l'immagine
const SH_SEP: &str = r#"
struct U { dx: f32, dy: f32, ir: f32, tt: f32, sf: f32 };
fn n1(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2<f32>(1.0, 0.0)), f.x), mix(h2(i + vec2<f32>(0.0, 1.0)), h2(i + 1.0), f.x), f.y);
}
@fragment fn fs_sep(i: VOut) -> @location(0) vec4<f32> {
    let k = max(0.0, 1.0 + u.ir * (1.9 * pow(n1(i.uv * vec2<f32>(3.2, 4.0) + u.tt), 3.0) - 0.6));
    let e = vec2<f32>(u.dx, u.dy) * k;
    var c = vec3<f32>(0.0);
    for (var j = 0; j < 9; j++) {
        let t = f32(j) / 8.0;
        let a = mix(0.5, mix(0.15, 1.0, t), u.sf);
        c += vec3<f32>(min(tx(A, smp, i.uv - e * a).r, 6.0), min(tx(A, smp, i.uv - e * mix(0.05, mix(-0.45, 0.65, t), u.sf)).g, 6.0), min(tx(A, smp, i.uv + e * a).b, 6.0));
    }
    return vec4<f32>(c / 9.0, 1.0);
}
"#;
const SH_DIR: &str = r#"
struct U { resx: f32, resy: f32, r: f32, tp: f32, an: f32 };
@fragment fn fs_dir(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    var w = 0.0;
    let res = vec2<f32>(u.resx, u.resy);
    var d = vec2<f32>(cos(u.an), sin(u.an));
    if (u.tp > 1.5) { d = (i.uv - 0.5) * 2.2 * res / min(res.x, res.y); }
    for (var j = 0; j < 48; j++) {
        let t = (f32(j) - 23.5) / 23.5;
        let k = 1.0 - 0.6 * t * t;
        c += k * min(tx(A, smp, i.uv + d * t * u.r / res).rgb, vec3<f32>(6.0));
        w += k;
    }
    return vec4<f32>(c / w, 1.0);
}
"#;
const SH_MOSH: &str = r#"
struct U { resx: f32, resy: f32, mos: f32, mosb: f32, sl: f32 };
@fragment fn fs_mosh(i: VOut) -> @location(0) vec4<f32> {
    var c = tx(A, smp, i.uv).rgb;
    let b = floor(i.pos.xy / u.mosb);
    let z = floor(b / vec2<f32>(9.0, 4.0));
    let s = floor(u.sl * 0.7 + h2(z) * 7.0);
    let k = 0.75 * h2(z + s * 3.1) + 0.25 * h2(b + s);
    if (k < u.mos * 0.8) {
        let mv = vec2<f32>(h2(z + s + 5.0) - 0.5, (h2(z + s + 9.0) - 0.5) * 0.5);
        c = mix(c, tx(B, smp, i.uv + mv * u.mosb * 0.35 / vec2<f32>(u.resx, u.resy)).rgb, 0.955);
    }
    return vec4<f32>(c, 1.0);
}
"#;
const SH_SCIA: &str = r#"
struct U { dec: f32, zo: f32, ro: f32, asp: f32 };
@fragment fn fs_scia(i: VOut) -> @location(0) vec4<f32> {
    let ax = vec2<f32>(u.asp, 1.0);
    let p = mat2x2<f32>(cos(u.ro), sin(u.ro), -sin(u.ro), cos(u.ro)) * ((i.uv - 0.5) * ax) / u.zo / ax + 0.5;
    return vec4<f32>(mix(tx(A, smp, i.uv).rgb, tx(B, smp, p).rgb, u.dec), 1.0);
}
"#;
const SH_GIU: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_giu(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    for (var y = 0; y < 2; y++) { for (var x = 0; x < 2; x++) { c += min(tx(A, smp, i.uv + (vec2<f32>(f32(x), f32(y)) - 0.5) * vec2<f32>(u.dx, u.dy) * 2.0).rgb, vec3<f32>(4.0)); } }
    return vec4<f32>(c * 0.25, 1.0);
}
"#;
const SH_BLUR: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_blur(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    var w = 0.0;
    for (var k = -8; k <= 8; k++) {
        let x = f32(k);
        let g = exp(-x * x / 22.0);
        c += g * tx(A, smp, i.uv + vec2<f32>(u.dx, u.dy) * x).rgb;
        w += g;
    }
    return vec4<f32>(c / w, 1.0);
}
"#;
const SH_SHOW: &str = r#"
struct U { bag: f32, sat: f32, con: f32, lum: f32, tin: f32, sd: f32, im: f32, iq: f32 };
fn inverti(c0: vec3<f32>) -> vec3<f32> {
    if (u.iq <= 0.0) { return c0; }
    let c = clamp(c0, vec3<f32>(0.0), vec3<f32>(1.0));
    let a = max(c.r, max(c.g, c.b));
    let b = min(c.r, min(c.g, c.b));
    var n = 1.0 - c;
    if (u.im > 1.5) { n = a + b - c; }
    if (u.im > 2.5) { n = 1.0 - a - b + c; }
    let w = min(n.r, min(n.g, n.b));
    if (u.im < 1.5 || u.im > 2.5) { n -= w * 0.75 * ss(0.12, 0.6, w); }
    return mix(c, n, u.iq);
}
fn hue(c: vec3<f32>, a: f32) -> vec3<f32> {
    let k = vec3<f32>(0.57735);
    return c * cos(a) + cross(k, c) * sin(a) + k * dot(k, c) * (1.0 - cos(a));
}
@fragment fn fs_show(i: VOut) -> @location(0) vec4<f32> {
    // la pagina ha la y in su
    let uv = vec2<f32>(i.uv.x, 1.0 - i.uv.y);
    var c = tx(A, smp, uv).rgb;
    if (u.bag > 0.0) { c += u.bag * (tx(B, smp, uv).rgb * 0.6 + tx(D, smp, uv).rgb * 0.7); }
    var m = max(c.r, max(c.g, c.b));
    if (m > 0.85) { c *= (0.85 + 0.15 * (1.0 - exp(-(m - 0.85) / 0.15))) / m; }
    c = max(hue(c, u.tin), vec3<f32>(0.0));
    c = max(mix(vec3<f32>(dot(c, vec3<f32>(0.3, 0.59, 0.11))), c, u.sat), vec3<f32>(0.0));
    c = pow(c, vec3<f32>(u.con)) * u.lum;
    c = inverti(c);
    m = max(c.r, max(c.g, c.b));
    if (m > 1.0) { c /= m; }
    return vec4<f32>(c + (h1(dot(i.pos.xy, vec2<f32>(1.37, 113.7)) + u.sd) - 0.5) / 255.0, 1.0);
}
"#;

// passaggi, nell'ordine di `passi`
const CAM: usize = 0;
const SFU: usize = 1;
const FLU: usize = 2;
const MAT: usize = 3;
const ORLO: usize = 4;
const VOL: usize = 5;
const SEP: usize = 6;
const DIR: usize = 7;
const MOSH: usize = 8;
const SCIA: usize = 9;
const GIU: usize = 10;
const BLUR: usize = 11;
const SHOW: usize = 12;
const TUR: usize = 13;

const OUTF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const F16: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

fn passi(fl: wgpu::TextureFormat) -> Vec<Passo> {
    let p = |fs: &'static str, src: &str, tex: usize, campo: bool, fmt| {
        let mut s = String::from(pagina::VS);
        for (i, n) in ["A", "B", "D", "T"].iter().take(tex).enumerate() { s += &format!("@group(0) @binding({i}) var {n}: texture_2d<f32>;\n"); }
        s += &format!("@group(0) @binding({tex}) var smp: sampler;\n@group(0) @binding({}) var<uniform> u: U;\n", tex + 1);
        s += COMMON;
        if campo { s += CAMPO; }
        s += src;
        Passo { fs, src: s, tex, fmt }
    };
    vec![
        p("fs_cam", SH_CAM, 1, true, F16), p("fs_sfu", SH_SFU, 1, false, F16), p("fs_flu", SH_FLU, 4, false, fl), p("fs_mat", SH_MAT, 1, true, F16),
        p("fs_orlo", SH_ORLO, 1, false, F16), p("fs_vol", SH_VOL, 2, false, F16), p("fs_sep", SH_SEP, 1, false, F16), p("fs_dir", SH_DIR, 1, false, F16),
        p("fs_mosh", SH_MOSH, 2, false, F16), p("fs_scia", SH_SCIA, 2, false, F16), p("fs_giu", SH_GIU, 1, false, F16), p("fs_blur", SH_BLUR, 1, false, F16),
        p("fs_show", SH_SHOW, 3, false, OUTF), p("fs_tur", SH_TUR, 0, false, F16),
    ]
}

#[derive(Clone, Copy)]
struct Goccia {
    onda: bool,
    x: f32,
    y: f32,
    r: f32,
    t: f32,
    /// goccia: raggio finale; onda: forza
    max: f32,
    /// tempo di apertura
    dur: f32,
    tag: f32,
    w: f32,
}

// texture di disegno: a piena misura, a un quarto, a un sedicesimo
const TS: usize = 0;
const TA: usize = 1;
const TB: usize = 2;
const TC: usize = 3;
const TD: usize = 4;
const TE: usize = 5;
const TV: usize = 6;
const TM: usize = 7;
const TM1: usize = 8;
const TH: usize = 9;
const TH1: usize = 10;
const TQ: usize = 11;
const TQ1: usize = 12;
const TG: usize = 13;
const TG1: usize = 14;
const TL: usize = 15;
const TL1: usize = 16;
const NT: usize = 17;

/// passi con cui la materia nasce gia' formata, e quanti se ne fanno per fotogramma
const PREP: u32 = 120;
const PREP_F: u32 = 3;

struct Ch {
    m: [Tx; 2],
    c: Tx,
    d: Tx,
    e: Tx,
    tur: Tx,
    t: [Option<Tx>; NT],
    dis: (u32, u32),
    out: Tx,
    asp: f32,
    qual: usize,
    z: [f32; MAXP],
    te: f64,
    tm: f64,
    dv: [f64; 2],
    gt: f64,
    or: f64,
    tcam: f64,
    fa: f32,
    fda: f32,
    fm: f32,
    cg: f32,
    gocce: Vec<Goccia>,
    tinte: Tinte,
    pg: f32,
    po: f32,
    ult_g: f64,
    ult_o: f64,
    prep: u32,
    memoria: bool,
    last: f32,
    orol: f64,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}

impl Ch {
    fn zg(&self, k: &str) -> f32 { self.z[Cellule::ix(k)] }
    fn goccia(&mut self, d: f32) {
        if self.gocce.len() >= NG {
            let i = self.gocce.iter().position(|g| !g.onda).unwrap_or(0);
            self.gocce.remove(i);
        }
        let (max, dur, gocc) = (self.zg("gocd"), self.zg("gocv"), self.zg("gocc"));
        let k = &mut self.caso;
        let (x, y) = ((k.n() - 0.5) * self.asp, k.n() - 0.5);
        let segno = if k.n() < 0.5 { -1.0 } else { 1.0 };
        self.gocce.push(Goccia { onda: false, x, y, r: 0.0, t: 0.0, max: max * d * (0.45 + k.n() * 0.9), dur, tag: segno * (0.35 + k.n() * 0.65) * gocc * 2.0, w: k.n() * 1.6 - 0.9 });
    }
    fn onda(&mut self, q: f32) {
        if self.gocce.len() >= NG { self.gocce.remove(0); }
        let k = &mut self.caso;
        let (x, y) = ((k.n() - 0.5) * self.asp * 0.5, (k.n() - 0.5) * 0.5);
        self.gocce.push(Goccia { onda: true, x, y, r: 0.01, t: 0.0, max: q, dur: 0.0, tag: 0.0, w: 0.0 });
    }
    /// cinque numeri della materia: frequenza, ruvidita', tempo, deriva
    fn base(&self) -> [f32; 5] { [2.3 / self.zg("cel"), self.zg("ruv"), self.te as f32, self.dv[0] as f32, self.dv[1] as f32] }
    /// gocce e onde di questo passo: gli array K e J dello shader
    fn colpi(&mut self, s: f32) -> ([f32; NG * 8], usize) {
        let mut o = [0f32; NG * 8];
        let mut i = 0;
        self.gocce.retain_mut(|g| {
            g.t += s;
            let (k, j) = if g.onda {
                g.r = 0.02 + g.t * 0.9;
                ([g.x, g.y, g.r, 0.55 * g.max * s * (-g.t * 1.6).exp()], [1.0, 0.0, 0.0, 0.0])
            } else {
                let r0 = g.r;
                g.r = g.max * (1.0 - (-g.t * 3.2 / g.dur).exp());
                ([g.x, g.y, g.r.max(1e-4), r0], [0.0, g.tag, g.w, if g.t < g.dur * 0.4 { 1.0 } else { 0.0 }])
            };
            if i < NG {
                o[i * 4..i * 4 + 4].copy_from_slice(&k);
                o[(NG + i) * 4..(NG + i) * 4 + 4].copy_from_slice(&j);
            }
            i += 1;
            g.t < if g.onda { 1.8 } else { g.dur * 1.5 }
        });
        (o, i.min(NG))
    }
    fn semina(&mut self, p: &Cellule) {
        self.z = p.v;
        self.te = self.caso.n() as f64 * 500.0;
        self.tm = self.caso.n() as f64 * 200.0;
        self.dv = [0.0; 2];
        self.gocce.clear();
        self.prep = PREP;
    }
}

pub struct Gpu {
    kit: Option<Kit>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: std::sync::mpsc::Receiver<Kit>,
    fl: wgpu::TextureFormat,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
    picco: f32,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let fl = if device.features().contains(wgpu::Features::FLOAT32_FILTERABLE) { wgpu::TextureFormat::Rgba32Float } else { F16 };
        let (tx, pronto) = std::sync::mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader cellule".into()).spawn(move || { let _ = tx.send(Kit::new(&dev, &passi(fl))); });
        Self { kit: None, pronto, fl, chans: HashMap::new(), spettro: None, picco: 0.2 }
    }

    /// a ogni frame, prima dei canali
    pub fn begin(&mut self) {
        if self.kit.is_none() { self.kit = self.pronto.try_recv().ok(); }
        if let Some(k) = &mut self.kit { k.begin(); }
    }
    /// aspetta gli shader (prove)
    #[cfg(test)]
    pub fn aspetta(&mut self) { if self.kit.is_none() { self.kit = self.pronto.recv().ok(); } }

    /// prepara il frame del canale nella sua texture di uscita. `ear`: bassi, medi, alti, kick
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Cellule, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some(kit) = self.kit.as_mut() else { return };
        let mut g = Ctx { device, queue, enc };
        let qual = (p.g("res") as usize).min(2);
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440][qual]);
        let a = out_res.0.max(1) as f32 / out_res.1.max(1) as f32;
        // il flusso ha una sua risoluzione: stesso comportamento a ogni misura di uscita
        if self.chans.get(&ch).is_none_or(|c| c.qual != qual || (c.asp - a).abs() > 0.01) {
            let old = self.chans.remove(&ch);
            let lato = [620.0f32, 900.0, 1300.0][qual];
            let sh = (if a >= 1.0 { lato } else { lato * (1.0 / a).min(1.5) }).round();
            let sw = (sh * a).round().min(2600.0);
            let q = |d: u32, f| mk(device, (sw as u32 / d).max(8), (sh as u32 / d).max(8), f);
            let mut c = Ch {
                m: [q(1, self.fl), q(1, self.fl)], c: q(4, F16), d: q(4, F16), e: q(4, F16), tur: q(4, F16),
                t: Default::default(), dis, out: mk(device, dis.0, dis.1, OUTF), asp: a, qual,
                z: p.v, te: 0.0, tm: 0.0, dv: [0.0; 2],
                gt: old.as_ref().map_or(0.0, |o| o.gt), or: old.as_ref().map_or(0.0, |o| o.or), tcam: 0.0,
                fa: p.g("forma"), fda: p.g("forma"), fm: 1.0, cg: 0.0, gocce: Vec::new(),
                tinte: old.as_ref().map_or(Tinte::new(p), |o| o.tinte), pg: 0.0, po: 0.0, ult_g: -9.0, ult_o: -9.0, prep: 0, memoria: false,
                last: t, orol: 0.0, seq: p.seq, cmd: p.cmd, caso: Caso::new(0x9E37_79B9 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            };
            c.tcam = c.caso.n() as f64 * 90.0;
            c.semina(p);
            self.chans.insert(ch, c);
        }
        let c = self.chans.get_mut(&ch).unwrap();
        if c.dis != dis {
            c.dis = dis;
            c.t = Default::default();
            c.memoria = false;
            c.out = mk(device, dis.0, dis.1, OUTF);
        }
        if c.seq != p.seq { c.seq = p.seq; c.semina(p); }
        let m = p.mods(ear);
        let mm = |k: &str| m[ti(k)];
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.orol += sec as f64;
        c.tinte.insegui(p, p.g("dis2"), sec);

        // i cursori si inseguono (come nella pagina), gli interi no
        let s = sec.min(0.05);
        let k = 1.0 - (-s * 5.0).exp();
        for (i, q) in PARAMS.iter().enumerate() { c.z[i] = if q.4 { p.v[i] } else { c.z[i] + (p.v[i] - c.z[i]) * k }; }
        if p.g("forma") != c.fa {
            c.fda = if c.fm < 0.5 { c.fda } else { c.fa };
            c.fa = p.g("forma");
            c.fm = if p.g("morf") < 0.05 { 1.0 } else { 0.0 };
        }
        c.fm = (c.fm + s / p.g("morf").max(0.05)).min(1.0);

        // comandi della Regia, poi i colpi dell'audio
        if c.cmd != p.cmd {
            if c.cmd[0] != p.cmd[0] { c.goccia(1.2); }
            if c.cmd[1] != p.cmd[1] { c.onda(1.0); }
            // taglio di inquadratura: la vista ci va di colpo
            if c.cmd[2] != p.cmd[2] {
                for k in ["zoom", "rol", "panx", "pany"] { let i = Cellule::ix(k); c.z[i] = p.v[i]; }
                c.or = 0.0;
            }
            c.cmd = p.cmd;
        }
        let (q, w) = (mm("goc"), mm("onda"));
        if q > c.pg + 0.12 && c.orol - c.ult_g > 0.11 { c.goccia(0.6 + q); c.ult_g = c.orol; }
        if w > c.po + 0.12 && c.orol - c.ult_o > 0.11 { c.onda((w * 1.6).min(1.6)); c.ult_o = c.orol; }
        c.pg = q;
        c.po = w;

        let mut fa = c.prep.min(PREP_F);
        c.prep -= fa;
        while fa > 0 { Self::passo(kit, &mut g, c, p, &[0.0; MAXT], 0.035); fa -= 1; }
        let sv = s * p.g("speed");
        if sv > 0.0 {
            let tt = sv * (1.0 + mm("vel") * 2.5);
            let n = ((tt / 0.035).ceil() as u32).min(4);
            for _ in 0..n { Self::passo(kit, &mut g, c, p, &m, tt / n as f32); }
        }
        c.gt = (c.gt + (p.g("giro") * sv) as f64) % 360.0;
        c.or += ((c.zg("gir") + mm("rot") * 90.0) * sv) as f64;
        c.tcam += sv as f64;

        // spettro nelle celle, normalizzato sul picco recente
        let spe = mm("spe");
        let mut sp = [0f32; 64];
        if let Some(x) = self.spettro.filter(|_| spe > 0.0) {
            self.picco = x.iter().fold((self.picco * 0.998).max(0.2), |a, b| a.max(*b));
            for i in 0..64 { let y = x[i] / self.picco; sp[i] = y * y * (spe * 1.8).min(1.4); }
            for _ in 0..2 {
                let mut p = sp[0];
                for i in 0..64 { let y = sp[i]; sp[i] = (p + 2.0 * y + sp[(i + 1).min(63)]) / 4.0; p = y; }
            }
        }
        let spe = if self.spettro.is_some() { spe } else { 0.0 };
        Self::disegna(kit, &mut g, c, p, &m, spe, &sp, s);
    }

    /// un passo di flusso: campo, due sfocature, trasporto
    fn passo(kit: &mut Kit, g: &mut Ctx, c: &mut Ch, p: &Cellule, m: &[f32; MAXT], s: f32) {
        let b = c.base();
        let mm = |k: &str| m[ti(k)];
        c.te += (c.zg("evo") * 0.12 * s) as f64;
        c.tm += s as f64;
        let d = c.zg("dera").to_radians();
        let der = c.zg("der") * 0.12 * s;
        c.dv[0] -= (d.cos() * der) as f64;
        c.dv[1] -= (d.sin() * der) as f64;
        c.cg += c.zg("gocr") * s;
        while c.cg > 1.0 { c.cg -= 1.0; c.goccia(1.0); }
        let (kj, ng) = c.colpi(s);
        let a = c.asp;
        kit.pass(g, CAM, &c.c.view, &[&c.m[0].view], &[b[0], b[1], b[2], b[3], b[4], a, 0.0, 0.0]);
        let r = 0.35 + c.zg("mor") * 2.2;
        let (x, y) = (1.0 / c.c.w as f32, 1.0 / c.c.h as f32);
        kit.pass(g, SFU, &c.d.view, &[&c.c.view], &[x * r, 0.0, 0.0, 0.0]);
        kit.pass(g, SFU, &c.c.view, &[&c.d.view], &[0.0, y * r, 0.0, 0.0]);
        kit.pass(g, SFU, &c.d.view, &[&c.c.view], &[x * r * 2.6, 0.0, 0.0, 0.0]);
        kit.pass(g, SFU, &c.e.view, &[&c.d.view], &[0.0, y * r * 2.6, 0.0, 0.0]);
        let dis = c.zg("dis") + mm("dis") * 1.3;
        if dis > 0.0 { kit.pass(g, TUR, &c.tur.view, &[], &[a, c.zg("cel"), c.tm as f32, 0.0]); }
        let fm = c.fm;
        let mut u = vec![
            b[0], b[1], b[2], b[3], b[4], a, s, c.zg("amp") * (1.0 + mm("amp") * 2.2),
            c.zg("mem"), c.zg("nit"), c.zg("tw") + mm("tw") * 1.6, dis, c.tm as f32, c.fda, p.g("forma"), p.g("formaB"),
            fm * fm * (3.0 - 2.0 * fm), (c.zg("fus") + mm("fus")).min(1.0), c.zg("cel"), 1.0 / c.m[0].w as f32, 1.0 / c.m[0].h as f32, x, y, ng as f32,
        ];
        u.extend_from_slice(&kj);
        kit.pass(g, FLU, &c.m[1].view, &[&c.m[0].view, &c.c.view, &c.e.view, &c.tur.view], &u);
        c.m.swap(0, 1);
    }

    #[allow(clippy::too_many_arguments)]
    fn disegna(kit: &mut Kit, g: &mut Ctx, c: &mut Ch, p: &Cellule, m: &[f32; MAXT], spe: f32, sp: &[f32; 64], s: f32) {
        let mm = |k: &str| m[ti(k)];
        let z = |k: &str| c.z[Cellule::ix(k)];
        let (w, h) = c.dis;
        let res = [w as f32, h as f32];
        let px = w.min(h) as f32 / 1080.0;
        // le texture nascono quando servono
        let dev = g.device;
        let mut tex = std::mem::take(&mut c.t);
        let mut di = |i: usize| -> (wgpu::TextureView, f32, f32) {
            let n = if i < TH { 1 } else if i < TL { 4 } else { 16 };
            let x = tex[i].get_or_insert_with(|| mk(dev, (w / n).max(4), (h / n).max(4), F16));
            (x.view.clone(), x.w as f32, x.h as f32)
        };
        let la = z("luz").to_radians();
        let ld = [la.cos(), la.sin()];
        let b = c.base();
        // vista
        let va = z("vaga");
        let q = mm("scossa") * 0.03;
        let sx = [(c.caso.n() - 0.5) * q, (c.caso.n() - 0.5) * q];
        let tc = c.tcam;
        let zo = z("zoom") * (1.0 + va * 0.12 * (1.0 + (tc * 0.17).sin() as f32)) * (1.0 + mm("zoom") * 0.35);
        let ro = -((z("rol") as f64 + c.or) as f32 + va * 7.0 * (tc * 0.13 + 4.0).sin() as f32).to_radians();
        let pan = [z("panx") + va * 0.05 * (tc * 0.21).sin() as f32 + sx[0], z("pany") + va * 0.05 * (tc * 0.16 + 2.0).sin() as f32 + sx[1]];
        let mut u = vec![
            b[0], b[1], b[2], b[3], b[4], c.asp, p.g("copie"), zo, ro, pan[0], pan[1], res[0], res[1], ld[0], ld[1],
            z("celq"), (z("bor") + mm("bor") * 0.8).min(1.0), z("bsp") * (1.0 + mm("bor") * 2.5), z("bgr"), (z("vela") + mm("vela") * 0.6).min(1.0), z("vene"), z("venes"), z("ril") + mm("ril") * 1.2,
            (z("iso") + mm("iso")).min(1.0), p.g("isn"), z("iss"), z("riem"), p.g("mis"), z("stac"), z("ban"), z("inte") * (1.0 + mm("inte") * 0.8), spe, (c.tm * 8.0) as f32, (c.te * 0.05) as f32,
            z("tes"), 2.9 / z("tesd"), (z("tesm") + mm("tesm") * 0.4).min(1.0), z("tesw") * (1.0 + mm("tesm") * 2.0), z("tesv"), (z("nuc") + mm("nuc") * 0.6).min(1.0), z("tesc"), mm("nuc"), 0.0, 0.0,
        ];
        u.extend_from_slice(&c.tinte.mix((p.g("mix") + mm("mix")).min(1.0)));
        u.extend_from_slice(sp);
        let mut src = di(TS);
        kit.pass(g, MAT, &src.0, &[&c.m[0].view], &u);
        // volume e luce
        let vo = z("vol") + mm("vol") * 0.8;
        if vo > 0.01 || z("luc") > 0.01 {
            let r = (0.35 + z("vola") * 0.4) * px * 1.5;
            let (a, b, v) = (di(TQ), di(TQ1), di(TV));
            kit.pass(g, ORLO, &a.0, &[&src.0], &[1.0 / res[0], 1.0 / res[1], 0.0, 0.0]);
            kit.pass(g, BLUR, &b.0, &[&a.0], &[r / a.1, 0.0, 0.0, 0.0]);
            kit.pass(g, BLUR, &a.0, &[&b.0], &[0.0, r / a.2, 0.0, 0.0]);
            kit.pass(g, VOL, &v.0, &[&src.0, &a.0], &[ld[0], ld[1], vo, z("vola"), z("luc"), 0.0, 0.0, 0.0]);
            src = v;
        }
        // blur
        let blur_on = p.g("blu") > 0.0 || p.punta(ti("blu"));
        let rb = (z("blu") + mm("blu") * 28.0) * px;
        if rb > 0.3 {
            if p.g("blut") > 0.5 {
                let (d, e) = (di(TD), di(TE));
                let an = -z("blua").to_radians();
                kit.pass(g, DIR, &d.0, &[&src.0], &[res[0], res[1], rb, p.g("blut"), an, 0.0, 0.0, 0.0]);
                kit.pass(g, DIR, &e.0, &[&d.0], &[res[0], res[1], rb * 0.12, p.g("blut"), an, 0.0, 0.0, 0.0]);
                src = e;
            } else if rb < 9.0 {
                let q = rb / 6.6;
                let (d, e) = (di(TD), di(TE));
                kit.pass(g, BLUR, &d.0, &[&src.0], &[q / res[0], 0.0, 0.0, 0.0]);
                kit.pass(g, BLUR, &e.0, &[&d.0], &[0.0, q / res[1], 0.0, 0.0]);
                src = e;
            } else {
                // largo: si sfoca a un quarto e si legge da li'
                let q = rb / 6.6 / 4.0;
                let (a, b) = (di(TH), di(TH1));
                kit.pass(g, GIU, &a.0, &[&src.0], &[1.0 / res[0], 1.0 / res[1], 0.0, 0.0]);
                kit.pass(g, BLUR, &b.0, &[&a.0], &[q / a.1, 0.0, 0.0, 0.0]);
                kit.pass(g, BLUR, &a.0, &[&b.0], &[0.0, q / a.2, 0.0, 0.0]);
                src = a;
            }
        }
        // mosh e scia tengono il fotogramma di prima
        let mo = (z("mos") + mm("mos")).min(1.0);
        let mut giri = [false; 2];
        if mo > 0.01 {
            let (a, b) = (di(TM), di(TM1));
            kit.pass(g, MOSH, &b.0, &[&src.0, &a.0], &[res[0], res[1], if c.memoria { mo } else { 0.0 }, (z("mosb") * px).max(2.0), (tc * 2.0) as f32, 0.0, 0.0, 0.0]);
            giri[0] = true;
            src = b;
        }
        let sc = (z("scia") + mm("scia") * 0.6).min(0.985);
        if sc > 0.01 {
            let k = s * 60.0;
            let (a, b) = (di(TA), di(TB));
            if k > 0.0 {
                kit.pass(g, SCIA, &b.0, &[&src.0, &a.0], &[sc.powf(k), z("sciaz").powf(k), z("sciar").to_radians() * k, c.asp]);
                giri[1] = true;
                src = b;
            } else { src = a; }
        }
        let se = (z("sep") + mm("sep") * 28.0) * px;
        if se > 0.05 {
            let a = z("sepa").to_radians();
            let d = di(TC);
            kit.pass(g, SEP, &d.0, &[&src.0], &[a.cos() * se / res[0], a.sin() * se / res[1], z("sepv"), (tc * 0.11) as f32, if blur_on { z("sfu") } else { 0.0 }, 0.0, 0.0, 0.0]);
            src = d;
        }
        // bagliore
        let bag = z("bag") + mm("bag") * 0.8;
        let mut lu = [src.0.clone(), src.0.clone()];
        if bag > 0.01 {
            let (a, b, l, l1) = (di(TG), di(TG1), di(TL), di(TL1));
            kit.pass(g, GIU, &a.0, &[&src.0], &[1.0 / src.1, 1.0 / src.2, 0.0, 0.0]);
            kit.pass(g, BLUR, &b.0, &[&a.0], &[1.0 / a.1, 0.0, 0.0, 0.0]);
            kit.pass(g, BLUR, &a.0, &[&b.0], &[0.0, 1.0 / a.2, 0.0, 0.0]);
            kit.pass(g, GIU, &l.0, &[&a.0], &[1.0 / a.1, 1.0 / a.2, 0.0, 0.0]);
            kit.pass(g, BLUR, &l1.0, &[&l.0], &[1.0 / l.1, 0.0, 0.0, 0.0]);
            kit.pass(g, BLUR, &l.0, &[&l1.0], &[0.0, 1.0 / l.2, 0.0, 0.0]);
            lu = [a.0, l.0];
        }
        let (im, iq) = p.inversione(mm("inv"));
        let tin = ((p.g("tinta") as f64 + c.gt + mm("tinta") as f64 * 120.0).to_radians()) as f32;
        let u = [if bag > 0.01 { bag } else { 0.0 }, z("sat"), z("contr"), z("lum"), tin, c.caso.n() * 99.0, im, iq];
        kit.pass(g, SHOW, &c.out.view, &[&src.0, &lu[0], &lu[1]], &u);
        if giri[0] { tex.swap(TM, TM1); }
        if giri[1] { tex.swap(TA, TB); }
        c.memoria = giri[0];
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
    fn parametri_e_comandi() {
        let mut p = Cellule::default();
        assert_eq!((p.g("cel"), p.g("tes"), p.g("res")), (0.8, 0.85, 1.0));
        p.apply(&json!({ "forma": 9, "panx": -5, "inv": 1.6, "nonc": 3, "col": ["#ff0000", "rosso"], "colB": ["#00ff00"], "goccia": true }));
        assert_eq!((p.g("forma"), p.g("panx"), p.g("inv"), p.cmd), (6.0, -1.0, 2.0, [1, 0, 0, 0]));
        assert_eq!((p.json()["col"][0].as_str(), p.json()["col"][1].as_str()), (Some("#ff0000"), Some("#ff0012")));
        p.apply(&json!({ "swap": true, "invert": true, "restart": true }));
        assert_eq!((p.col[0], p.g("inv"), p.seq), ([0.0, 1.0, 0.0], 0.0, 1));
        p.apply(&json!({ "invert": true }));
        assert_eq!(p.g("inv"), 2.0);
        // lo stato torna uguale da un set salvato
        let mut q = Cellule::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col, q.colb), (p.v, p.col, p.colb));
        p.apply(&json!("reset"));
        assert_eq!((p.seq, p.cmd, p.v), (1, [1, 0, 0, 0], Cellule::default().v));
    }

    #[test]
    fn audio_sui_bersagli() {
        let mut p = Cellule::default();
        assert_eq!(p.mods(&[1.0; 4]), [0.0; MAXT]);
        p.apply(&json!({ "abass": 0.5, "akick": 1.0, "dkick": 1 }));
        assert_eq!(p.mods(&[1.0, 0.0, 0.0, 1.0])[ti("amp")], 2.0);
        assert_eq!(TARGETS[SPE], "spe");
        assert!(p.punta(ti("amp")) && !p.punta(ti("blu")));
    }

    #[test]
    fn shader_validi() {
        for p in passi(F16) {
            let m = naga::front::wgsl::parse_str(&p.src).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
        }
    }
}

/// misure e foto sulla scheda vera, senza finestra: `cargo test --release misura_cellule -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::{json, Value};
    use std::time::Instant;

    fn giro(g: &mut Gpu, dev: &wgpu::Device, q: &wgpu::Queue, p: &Cellule, t: f32, res: (u32, u32)) {
        g.begin();
        let mut enc = dev.create_command_encoder(&Default::default());
        g.frame(dev, q, &mut enc, 0, p, &[0.0; 4], t, res);
        q.submit([enc.finish()]);
    }

    #[test]
    #[ignore]
    fn misura_cellule() {
        let (dev, q) = crate::tessuto::misure::device();
        let t0 = Instant::now();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        eprintln!("shader pronti in {} ms", t0.elapsed().as_millis());
        let casi = std::env::var("CELLULE_MISURE").ok().and_then(|x| serde_json::from_str::<Value>(&x).ok()).unwrap_or_else(|| json!({
            "iniziale": {}, "leggera": { "res": 0 }, "alta": { "res": 2 }, "Marmo": { "forma": 3 }, "Correnti": { "forma": 6, "dis": 0.25 },
            "tutto acceso": { "ril": 1, "iso": 0.6, "blu": 6, "mos": 0.5, "scia": 0.6, "sep": 8, "bag": 0.5 }, "zoom sfocato": { "blu": 14, "blut": 2 } }));
        for (name, v) in casi.as_object().unwrap() {
            let mut p = Cellule::default();
            p.apply(v);
            g.chans.clear();
            let mut t = 1.0f32;
            let mut serie = |n: u32| {
                let t0 = Instant::now();
                for _ in 0..n { giro(&mut g, &dev, &q, &p, t, (3840, 2160)); t += 1.0 / 60.0; }
                dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                t0.elapsed().as_secs_f64() * 1000.0 / n as f64
            };
            let nasce = serie(40);
            let best = (0..3).map(|_| serie(30)).fold(f64::MAX, f64::min);
            eprintln!("cellule {name:14} 3840x2160  {best:6.2} ms  (primi 40 fotogrammi {nasce:.1})");
        }
    }

    /// quanto costa ogni passaggio (saltandolo) a 4K, coi parametri di CELLULE_P
    #[test]
    #[ignore]
    fn misura_passaggi() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        let mut p = Cellule::default();
        if let Ok(v) = std::env::var("CELLULE_P") { p.apply(&serde_json::from_str(&v).unwrap()); }
        let nomi: Vec<&str> = passi(F16).iter().map(|p| p.fs).collect();
        let mut t = 1.0f32;
        let mut serie = |salta: usize, n: u32| {
            pagina::SALTA.with(|s| s.set(salta));
            let t0 = Instant::now();
            for _ in 0..n { giro(&mut g, &dev, &q, &p, t, (3840, 2160)); t += 1.0 / 60.0; }
            dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            t0.elapsed().as_secs_f64() * 1000.0 / n as f64
        };
        serie(99, 20);
        let mut best = vec![f64::MAX; nomi.len() + 1];
        for _ in 0..5 { for k in 0..=nomi.len() { best[k] = best[k].min(serie(if k == nomi.len() { 99 } else { k }, 12)); } }
        let tot = best[nomi.len()];
        eprintln!("cellule tutto {tot:.2} ms");
        for (k, n) in nomi.iter().enumerate() { eprintln!("cellule {n:8} {:6.2} ms", tot - best[k]); }
    }

    /// foto grezze RGBA in CELLULE_FOTO, dai casi di CELLULE_CASI (nome -> parametri), senza
    /// numeri a caso: si confrontano con la pagina
    #[test]
    #[ignore]
    fn foto_cellule() {
        let dir = std::path::PathBuf::from(std::env::var("CELLULE_FOTO").unwrap());
        let casi: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("casi.json")).unwrap()).unwrap();
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        let (w, h) = (1280u32, 720u32);
        for (name, v) in casi.as_object().unwrap() {
            let mut p = Cellule::default();
            p.apply(v);
            g.chans.clear();
            giro(&mut g, &dev, &q, &p, 0.0, (w, h));
            // da capo con gli stessi numeri della pagina, poi 60 fotogrammi
            let c = g.chans.get_mut(&0).unwrap();
            (c.te, c.tm, c.tcam, c.dv, c.prep, c.cg, c.memoria, c.t) = (125.0, 50.0, 22.5, [0.0; 2], 0, 0.0, false, Default::default());
            c.gocce.clear();
            if v["gocr"].as_f64() != Some(0.0) { c.gocce.push(Goccia { onda: false, x: 0.2, y: 0.1, r: 0.0, t: 0.0, max: 0.2, dur: 2.4, tag: 0.5, w: 0.3 }); }
            c.m = [mk(&dev, c.m[0].w, c.m[0].h, g.fl), mk(&dev, c.m[0].w, c.m[0].h, g.fl)];
            let nf: u32 = std::env::var("CELLULE_N").ok().and_then(|x| x.parse().ok()).unwrap_or(60);
            for i in 1..=nf { giro(&mut g, &dev, &q, &p, i as f32 / 40.0, (w, h)); }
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
