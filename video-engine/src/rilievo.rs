//! Tessuto Rilievo (26/12/2026): la pagina "Tessuto Rilievo v4" di Mauro (plancia/regia/gen/rilievo.html)
//! portata nel motore come generatore "rilievo". Un paesaggio in controluce visto da una camera in 3D:
//! sette forme (colline, dune, creste, crateri, pieghe, interferenze, terrazze) che passano una
//! nell'altra, ombre portate, quattro tipi di grana, scintille, linee. Poi la catena comune (catena.rs).
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "rilievo" in ch.set). L'audio viene dalle bande
//! del motore (niente snare) e parte a zero. Non ci sono trascinamento, SVG e "comandi a colpi".
//!
//! Come funziona: una mappa d'altezza davanti alla camera, le sue pendenze con le ombre, poi la
//! superficie (480 x 620 quadretti). La grana si calcola una volta per tipo e la usano tutti i canali; sta in due byte
//! per punto invece degli otto della pagina: leggerla e' la meta' del lavoro, cosi' costa un terzo in meno.

use crate::catena::{self, Catena, Colpi, Dati, F16, OUTF};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 80] = [
    // Forma. forma e formaB: 0 colline, 1 dune, 2 creste affilate, 3 crateri, 4 pieghe, 5 interferenze, 6 terrazze
    n("forma", 0.0, 0.0, 6.0), n("formaB", 1.0, 0.0, 6.0), f("fus", 0.0, 0.0, 1.0), f("morf", 2.0, 0.0, 10.0), f("amp", 1.35, 0.0, 3.0), f("fr", 0.95, 0.2, 4.0),
    f("ruv", 0.05, 0.0, 1.5), f("tor", 0.2, 0.0, 2.0), f("picc", 0.0, -1.0, 1.0),
    // Superficie. gty: 0 scaglie, 1 roccia, 2 fibre, 3 carta. ldir: 0 orizzontali, 1 verticali, 2 griglia, 3 curve di livello
    n("gty", 0.0, 0.0, 3.0), f("gra", 1.0, 0.0, 3.0), f("gdm", 1.0, 0.2, 5.0), f("gst", 1.5, 0.25, 8.0), f("gan", 0.0, -90.0, 90.0), f("gfi", 0.45, 0.0, 1.0),
    f("lin", 0.0, 0.0, 1.0), n("ldir", 0.0, 0.0, 3.0), f("lnn", 14.0, 1.0, 60.0), f("lsp", 0.3, 0.03, 0.95),
    // Luce
    f("laz", 8.0, -180.0, 180.0), f("lel", 16.0, 2.0, 89.0), f("lor", 0.0, -60.0, 60.0), f("dif", 1.25, 0.0, 3.0), f("sci", 1.0, 0.0, 4.0), f("niti", 0.5, 0.0, 1.0),
    f("omb", 0.6, 0.0, 1.0), f("lu2", 0.0, 0.0, 3.0), f("az2", 150.0, -180.0, 180.0), f("inte", 1.0, 0.1, 3.0), f("neb", 0.05, 0.0, 1.0),
    // Movimento
    f("ava", -0.45, -3.0, 3.0), f("der", 0.08, -3.0, 3.0), f("evo", 0.3, 0.0, 3.0),
    // Camera
    f("yaw", 0.0, -180.0, 180.0), f("pit", 38.0, 4.0, 89.0), f("rol", 0.0, -180.0, 180.0), f("dist", 3.6, 0.4, 12.0), f("fov", 46.0, 15.0, 110.0),
    f("orb", 0.0, -60.0, 60.0), f("gir", 0.0, -60.0, 60.0), f("vaga", 0.15, 0.0, 1.0),
    // RGB e mosh (onm = la spunta della pagina)
    f("sep", 8.0, 0.0, 60.0), f("sepa", 90.0, -180.0, 180.0), f("sepv", 0.7, 0.0, 2.0), n("onm", 0.0, 0.0, 1.0), f("mos", 0.0, 0.0, 1.0), f("mosb", 16.0, 4.0, 96.0),
    // Blur (onb = la spunta). blut: 0 uniforme, 1 direzionale, 2 zoom
    n("onb", 0.0, 0.0, 1.0), n("blut", 0.0, 0.0, 2.0), f("blu", 0.0, 0.0, 60.0), f("blua", 0.0, -180.0, 180.0), f("blud", 0.0, 0.0, 3.0), f("bluf", 1.0, 0.3, 3.0),
    f("sfu", 1.0, 0.0, 1.0), f("morb", 0.5, 0.0, 1.0),
    // Scia e bagliore
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 1.0, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.08, 0.0, 2.0), f("nucleo", 0.1, 0.0, 1.0),
    // Colore. inv: 0 nessuna, 1 negativo, 2 tinta complementare, 3 solo luce
    f("cre", 0.3, 0.0, 1.0), n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0), f("sat", 1.0, 0.0, 2.0), f("contr", 1.0, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5),
    f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0),
    // Palette, velocita' generale
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("speed", 0.9, 0.0, 3.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 24.0), f("abass", 0.0, 0.0, 1.0), n("dmid", 3.0, 0.0, 24.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 5.0, 0.0, 24.0), f("ahigh", 0.0, 0.0, 1.0), n("dkick", 4.0, 0.0, 24.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 25] = [
    "", "amp", "vel", "spe", "onda", "sci", "gra", "inte", "luce", "lel", "lu2", "lin", "sep", "mos", "tor", "fus", "zoom", "rot", "scossa", "bag", "scia", "tinta", "inv", "mix", "blu",
];
/// "Spettro nel rilievo"
pub const SPE: usize = 3;
const ONDA: usize = 4;
fn ti(k: &str) -> usize { TARGETS.iter().position(|t| *t == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// luce, conche, scintille, seconda luce, fondo
    const COL_A: &'static [&'static str] = &["#bcb8b4", "#6c7480", "#f6f8ff", "#b01420", "#000000"];
    const COL_B: &'static [&'static str] = &["#46f0e2", "#14807e", "#a8fff4", "#c00c18", "#000000"];
    const CMD: &'static [&'static str] = &["taglio", "onda", "dritta"];
    fn dopo(o: &Map<String, Value>, v: &mut [f32]) { catena::spunte::<Self>(o, v, ti("blu"), ti("mos")); }
}
pub type Rilievo = Pag<D>;

/// lato della mappa d'altezza; quadretti della superficie, di lato e in profondita'; lato della grana
const NT: u32 = 768;
const NC: u32 = 480;
const NR: u32 = 620;
const LG: u32 = 2048;
/// storia dello spettro: 256 righe da 64 fasce, 40 al secondo
const NS: usize = 256;
const SB: usize = 64;

/// numeri dello shader, uno per nome; poi quattro onde d'urto, cinque colori, tre assi della camera
const CAMPI: [&str; 72] = [
    "ex", "ey", "ez", "F", "asp", "d0", "d1", "lk", "cex", "cey", "hex", "hey", "rix", "riy", "fwx", "fwy", // camera
    "offx", "offy", "da", "a", "sm", "gb", "fus", "ampz", "fr", "ruv", "tor", "picc", "T", "spe", "head", "nonde", // forma
    "omb", "lfx", "lfy", "lfz", "lx", "ly", "lz", "l2x", "l2y", "l2z", "m1a", "m1b", "m1c", "m1d", "m2a", "m2b", "m2c", "m2d", "o1x", "o1y", "o2x", "o2y", "olx", "oly", "bias",
    "gra", "gfi", "dif", "sci", "niti", "lu2", "inte", "neb", "cre", "lin", "ldir", "lnn", "lsp", "amp", "gmax",
];
const NU: usize = CAMPI.len() + (4 + 5 + 3) * 4;

const SH_ALT: &str = r#"
@group(0) @binding(1) var<storage, read> Q: array<f32>;
fn h3(p0: vec3<f32>) -> vec3<f32> { var p = fract(p0 * vec3<f32>(0.1031, 0.1030, 0.0973)); p += dot(p, p.yxz + 33.33); return fract((p.xxy + p.yxx) * p.zyx) * 2.0 - 1.0; }
fn gn(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let e = vec2<f32>(0.0, 1.0);
    return 1.7 * mix(mix(mix(dot(h3(i), f), dot(h3(i + e.yxx), f - e.yxx), w.x), mix(dot(h3(i + e.xyx), f - e.xyx), dot(h3(i + e.yyx), f - e.yyx), w.x), w.y),
        mix(mix(dot(h3(i + e.xxy), f - e.xxy), dot(h3(i + e.yxy), f - e.yxy), w.x), mix(dot(h3(i + e.xyy), f - e.xyy), dot(h3(i + e.yyy), f - e.yyy), w.x), w.y), w.z);
}
fn g2(p: vec2<f32>, z: f32) -> f32 { return gn(vec3<f32>(p, z)); }
fn forma(g: i32, p: vec2<f32>, l: vec2<f32>) -> f32 {
    let T = u.T;
    switch g {
        case 0: { return g2(p * 0.62, T) * 1.15 + 0.25 * g2(p * 1.25 + 9.0, T * 1.3); }
        case 1: {
            let w = p.y * 2.1 + 1.7 * g2(p * vec2<f32>(0.33, 0.42), T * 0.5) + 0.35 * sin(p.x * 0.9);
            let s0 = fract(w / 6.2832);
            var s = 1.0 - ss(0.68, 1.0, s0);
            if (s0 < 0.68) { s = ss(0.0, 0.68, s0); }
            return (s - 0.45) * (0.75 + 0.7 * g2(p * 0.35 + 20.0, T * 0.4)) * 1.3;
        }
        case 2: {
            let a = g2(p * 0.55, T * 0.7);
            let r = 1.0 - sqrt(a * a + 0.0015);
            let b = g2(p * 1.15 + 5.0, T * 0.8);
            return r * r * 1.5 - 1.0 + 0.35 * r * (1.0 - sqrt(b * b + 0.004));
        }
        case 3: {
            let i = floor(p);
            let f = p - i;
            var s = 0.0;
            for (var y = -1; y <= 1; y++) {
                for (var x = -1; x <= 1; x++) {
                    let c = vec2<f32>(f32(x), f32(y));
                    let h = h3(vec3<f32>(i + c, 3.0));
                    let d = length(c + 0.5 + 0.32 * sin(T * 0.9 + 6.28 * h.xy) - f);
                    let R = 0.42 + 0.16 * h.z;
                    let q = (d - R * 1.05) / (R * 0.22);
                    s += -0.75 * ss(R, R * 0.25, d) * R * 2.0 + 0.42 * exp(-q * q) * R * 1.6;
                }
            }
            return s * 0.9 + 0.18 * g2(p * 0.6, T * 0.5);
        }
        case 4: {
            let q = p * 0.5 + 0.75 * vec2<f32>(g2(p * 0.4, T * 0.6), g2(p * 0.4 + 31.0, T * 0.6));
            let a = g2(q * 1.1, T * 0.5);
            return 0.62 * sin(q.x * 3.1 + q.y * 4.3 + a * 4.2) * (0.6 + 0.5 * g2(p * 0.45 + 50.0, T * 0.4)) + 0.45 * a;
        }
        case 5: {
            var s = 0.0;
            for (var i = 0; i < 4; i++) {
                let k = f32(i);
                let d = length(l * u.fr - 2.3 * vec2<f32>(sin(T * 0.31 + k * 1.9), cos(T * 0.27 + k * 2.6)));
                s += sin(d * 5.0 - T * 3.0) * exp(-d * 0.16);
            }
            return s * 0.32;
        }
        default: {
            let a = (g2(p * 0.55, T * 0.7) * 1.2 + 0.2 * g2(p * 1.1 + 4.0, T)) * 4.5;
            let i = floor(a);
            return (i + ss(0.62, 0.98, a - i)) / 4.5;
        }
    }
}
fn rq(i: i32, r: f32) -> f32 { let m = u.head - r; return Q[i32(m - 256.0 * floor(m / 256.0)) * 64 + i]; }
// spettro: basse al centro, scorre dalla camera verso il fondo
fn sp(l: vec2<f32>) -> f32 {
    let x = clamp(abs(l.x) / 3.2, 0.0, 1.0) * 63.0;
    let r0 = clamp((l.y + 4.0) * 18.0, 0.0, 253.0);
    let i = i32(x);
    let j = min(i + 1, 63);
    let a = ss(0.0, 1.0, fract(x));
    let r = floor(r0);
    return mix(mix(rq(i, r), rq(j, r), a), mix(rq(i, r + 1.0), rq(j, r + 1.0), a), fract(r0)) * ss(3.6, 2.4, abs(l.x));
}
// l'altezza due volte: precisa per le pendenze, leggera (si legge sfumata) per le ombre
struct AO { @location(0) h: f32, @location(1) m: f32 };
@fragment fn fs_alt(i0: VOut) -> AO {
    let ri = vec2<f32>(u.rix, u.riy);
    let fw = vec2<f32>(u.fwx, u.fwy);
    let k = (i0.uv * 2.0 - 1.0) * vec2<f32>(u.hex, u.hey);
    let l = vec2<f32>(u.cex, u.cey) + ri * k.x + fw * k.y;
    var p = l * u.fr + vec2<f32>(u.offx, u.offy);
    if (u.tor > 0.0) { p += u.tor * 0.9 * vec2<f32>(g2(p * 0.45 + 70.0, u.T * 0.6), g2(p * 0.45 + 90.0, u.T * 0.6)); }
    // quanto pesano la forma di adesso, quella di prima e la B
    var pesi = vec3<f32>(u.sm, 1.0 - u.sm, 0.0);
    if (u.fus > 0.0) { pesi = vec3<f32>(pesi.xy * (1.0 - u.fus), u.fus); }
    let quali = vec3<i32>(i32(u.a), i32(u.da), i32(u.gb));
    var h = 0.0;
    for (var j = 0; j < 3; j++) { if (pesi[j] > 0.0) { h += pesi[j] * forma(quali[j], p, l); } }
    if (u.ruv > 0.0) { h += u.ruv * (0.5 * g2(p * 2.3 + 7.0, u.T) + 0.25 * g2(p * 5.1 + 3.0, u.T) + 0.12 * g2(p * 11.0, u.T)); }
    h += u.picc * 0.55 * (h * h - 0.3);
    h *= u.ampz * 0.72;
    if (u.spe > 0.0) { h += u.spe * 0.5 * sp(vec2<f32>(dot(l, ri), dot(l, fw))); }
    for (var j = 0; j < i32(u.nonde); j++) {
        let o = u.on[j];
        let q = (length(l - o.xy) - o.z * 3.4) * 2.4;
        h += o.w * 0.6 * exp(-q * q) * exp(-o.z * 1.3) * ss(0.0, 0.12, o.z);
    }
    return AO(h, h);
}
"#;
/// pendenze e ombre portate
const SH_PEN: &str = r#"
@group(0) @binding(1) var A: texture_2d<f32>;
@group(0) @binding(2) var B: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
fn al(i: vec2<i32>) -> f32 { return textureLoad(A, clamp(i, vec2<i32>(0), vec2<i32>(767)), 0).r; }
@fragment fn fs_pen(i0: VOut) -> @location(0) vec4<f32> {
    let i = vec2<i32>(i0.pos.xy);
    let he = vec2<f32>(u.hex, u.hey);
    let h = al(i);
    let g = vec2<f32>(al(i + vec2<i32>(1, 0)) - al(i - vec2<i32>(1, 0)), al(i + vec2<i32>(0, 1)) - al(i - vec2<i32>(0, 1))) / (4.0 * he / 768.0);
    var s = 0.0;
    if (u.omb > 0.0) {
        let L = max(length(vec2<f32>(u.lfx, u.lfy)), 1e-3);
        let d = vec2<f32>(u.lfx, u.lfy) / L;
        let t0 = u.lfz / L;
        for (var k = 1; k <= 26; k++) {
            let q = f32(k) / 26.0;
            let t = q * q * 4.5 + 0.05;
            let v = i0.uv + d * t / (2.0 * he);
            if (v.x < 0.0 || v.y < 0.0 || v.x > 1.0 || v.y > 1.0) { break; }
            s = max(s, (tx(B, smp, v).r - h - t * t0) / t);
        }
    }
    return vec4<f32>(h, g, 1.0 - u.omb * ss(0.0, 0.22, s));
}
"#;
const SH_SUP: &str = r#"
@group(0) @binding(1) var A: texture_2d<f32>;
@group(0) @binding(2) var K: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
@group(0) @binding(4) var gsm: sampler;
struct SO { @builtin(position) pos: vec4<f32>, @location(0) w: vec3<f32>, @location(1) v: vec2<f32>, @location(2) z: f32 };
@vertex fn vs_sup(@builtin(vertex_index) i: u32, @builtin(instance_index) r: u32) -> SO {
    let t = pow(f32(r + (i & 1u)) / f32(NR), 1.7);
    let s = f32(i >> 1u) / f32(NC) * 2.0 - 1.0;
    let d = mix(u.d0, u.d1, t);
    let ri = vec2<f32>(u.rix, u.riy);
    let fw = vec2<f32>(u.fwx, u.fwy);
    let eye = vec3<f32>(u.ex, u.ey, u.ez);
    let l = eye.xz + fw * d + ri * s * (u.lk * length(vec2<f32>(d, u.ey)) + 0.6);
    let k = l - vec2<f32>(u.cex, u.cey);
    var o: SO;
    o.v = vec2<f32>(dot(k, ri), dot(k, fw)) / vec2<f32>(u.hex, u.hey) * 0.5 + 0.5;
    o.w = vec3<f32>(l.x, tx(A, smp, o.v).r, l.y);
    let e = o.w - eye;
    let q = vec3<f32>(dot(u.V[0].xyz, e), dot(u.V[1].xyz, e), dot(u.V[2].xyz, e));
    o.z = -q.z;
    // la riga 0 della texture e' il basso della pagina
    o.pos = vec4<f32>(q.x * u.F / u.asp, -q.y * u.F, -q.z - 0.05, -q.z);
    return o;
}
fn gr(c: vec4<f32>) -> vec2<f32> { return (c.xy * 255.0 - 128.0) * u.gmax / 127.0; }
fn riga(c: f32) -> f32 {
    let f = fwidth(c);
    let d = abs(fract(c) - 0.5);
    let h = u.lsp * 0.5;
    return mix(ss(h + f * 0.75, h - f * 0.75, d), u.lsp, ss(0.4, 1.1, f));
}
@fragment fn fs_sup(i: SO) -> @location(0) vec4<f32> {
    let w = i.w;
    let q = textureSample(A, smp, i.v);
    let m1 = mat2x2<f32>(u.m1a, u.m1b, u.m1c, u.m1d);
    let m2 = mat2x2<f32>(u.m2a, u.m2b, u.m2c, u.m2d);
    let a = gr(textureSampleBias(K, gsm, m1 * w.xz + vec2<f32>(u.o1x, u.o1y), u.bias)) * m1 / max(length(m1[0]), length(m1[1]));
    let b = gr(textureSampleBias(K, gsm, m2 * w.xz + vec2<f32>(u.o2x, u.o2y), u.bias)) * m2 / max(length(m2[0]), length(m2[1]));
    let m = u.gra * 0.52 * (a + b * u.gfi * 1.2);
    let g = vec2<f32>(u.rix, u.riy) * q.y + vec2<f32>(u.fwx, u.fwy) * q.z + m;
    let L = vec3<f32>(u.lx, u.ly, u.lz);
    let N = normalize(vec3<f32>(-g.x, 1.0, -g.y));
    let E = normalize(vec3<f32>(u.ex, u.ey, u.ez) - w);
    let H = normalize(L + E);
    let Ns = normalize(vec3<f32>(-g.x + m.x * 0.25, 1.0, -g.y + m.y * 0.25));
    let nl = max(dot(N, L), 0.0);
    let ex = mix(10.0, 260.0, u.niti * u.niti);
    let D = 1.0 - exp(-max(nl - 0.05, 0.0) * u.dif * 2.0);
    let fr = 1.0 - max(dot(H, E), 0.0);
    let S = pow(max(dot(Ns, H), 0.0), ex) * (0.35 + 0.65 * fr * fr) * ss(0.02, 0.2, nl) * u.sci * 5.0;
    var c = mix(u.C[0].rgb, u.C[1].rgb, clamp(u.cre * (0.55 - w.y / max(u.amp, 0.2)), 0.0, 1.0)) * D * 0.6 * q.w + u.C[2].rgb * min(S, 3.0) * q.w;
    if (u.lu2 > 0.0) {
        let L2 = vec3<f32>(u.l2x, u.l2y, u.l2z);
        c += u.C[3].rgb * u.lu2 * (0.55 * (1.0 - exp(-max(dot(N, L2), 0.0) * 1.6)) + 2.0 * pow(max(dot(N, normalize(L2 + E)), 0.0), ex));
    }
    if (u.lin > 0.0) {
        var l = 0.0;
        if (u.ldir < 0.5) { l = riga(w.z * u.lnn + u.oly); }
        else if (u.ldir < 1.5) { l = riga(w.x * u.lnn + u.olx); }
        else if (u.ldir < 2.5) { l = max(riga(w.z * u.lnn + u.oly), riga(w.x * u.lnn + u.olx)); }
        else { l = riga(w.y * u.lnn); }
        c *= mix(1.0, l * 1.25, u.lin);
    }
    return vec4<f32>(c * u.inte * exp(-u.neb * i.z) * ss(1.0, 0.82, i.v.y), i.z);
}
"#;
/// grana: pendenze di una texture che si ripete senza giunte. TY e' il tipo
const SH_GRA: &str = r#"
fn md(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return a - b * floor(a / b); }
fn r2(p: vec2<f32>) -> vec2<f32> { return vec2<f32>(h2(p + 0.5), h2(p + 77.7)) * 2.0 - 1.0; }
fn an(i: vec2<f32>, f: vec2<f32>, c: vec2<f32>, P: vec2<f32>) -> f32 { return dot(r2(md(i + c, P)), f - c); }
// rumore che si ripete ogni P
fn pi2(p0: vec2<f32>, P: vec2<f32>) -> f32 {
    let p = md(p0, P);
    let i = floor(p);
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return 1.5 * mix(mix(an(i, f, vec2<f32>(0.0, 0.0), P), an(i, f, vec2<f32>(1.0, 0.0), P), w.x), mix(an(i, f, vec2<f32>(0.0, 1.0), P), an(i, f, vec2<f32>(1.0, 1.0), P), w.x), w.y);
}
// celle: distanza dal bordo e nome della cella
fn vo(p: vec2<f32>, P: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    let f = p - i;
    var a = 9.0;
    var b = 9.0;
    var id = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = vec2<f32>(f32(x), f32(y));
            let q = md(i + c, P);
            let d = length(c + 0.5 + 0.45 * r2(q) - f);
            if (d < a) { b = a; a = d; id = h2(q + 9.0); } else { b = min(b, d); }
        }
    }
    return vec2<f32>(b - a, id);
}
fn v2(x: f32) -> vec2<f32> { return vec2<f32>(x); }
fn H(v: vec2<f32>) -> f32 {
    if (TY == 0) {
        let P = v2(40.0);
        let p = v * 40.0 + 0.9 * vec2<f32>(pi2(v * 20.0, v2(20.0)), pi2(v * 20.0 + 7.0, v2(20.0)));
        let e = vo(p, P);
        let k = vec2<f32>(e.y - 0.5, fract(e.y * 17.0) - 0.5);
        return 0.5 * min(e.x, 0.45) + 0.62 * k.x * (p.x - floor(p.x) - 0.5) * ss(0.0, 0.3, e.x) + 0.55 * pi2(p, P) + 0.34 * pi2(p * 2.0 + 3.0, P * 2.0) + 0.16 * pi2(p * 4.0, P * 4.0);
    }
    if (TY == 1) {
        var s = 0.0;
        var a = 0.6;
        var f = 20.0;
        for (var i = 0; i < 5; i++) { s += a * abs(pi2(v * f + f32(i) * 3.0, v2(f))); a *= 0.55; f *= 2.0; }
        return s * 1.25;
    }
    if (TY == 2) {
        let q = v + 0.012 * vec2<f32>(0.0, pi2(v * 8.0, v2(8.0)));
        return 0.45 * pi2(q * vec2<f32>(10.0, 90.0), vec2<f32>(10.0, 90.0)) + 0.25 * pi2(q * vec2<f32>(24.0, 180.0), vec2<f32>(24.0, 180.0)) + 0.12 * pi2(q * 60.0, v2(60.0));
    }
    let q = v * 18.0 + 1.3 * vec2<f32>(pi2(v * 9.0, v2(9.0)), pi2(v * 9.0 + 4.0, v2(9.0)));
    return 0.9 * min(vo(q, v2(18.0)).x, 0.35) + 1.1 * abs(pi2(q, v2(18.0))) + 0.35 * abs(pi2(q * 2.0, v2(36.0))) + 0.05 * pi2(q * 6.0, v2(108.0));
}
@fragment fn fs_gra(i: VOut) -> @location(0) vec4<f32> {
    let e = 0.6 / 2048.0;
    let x = vec2<f32>(e, 0.0);
    return vec4<f32>(vec2<f32>(H(i.uv + x) - H(i.uv - x), H(i.uv + x.yx) - H(i.uv - x.yx)) / (2.0 * e) / 40.0, 0.0, 1.0);
}
"#;
/// il livello sotto della grana: media di quattro punti
const SH_MIP: &str = "struct U { z: f32 };\n@fragment fn fs_mip(i: VOut) -> @location(0) vec4<f32> { return tx(A, smp, i.uv); }\n";

/// pendenza massima di ogni tipo di grana che sta in un byte
const GMAX: [f32; 4] = [8.0, 3.5, 4.0, 3.5];
/// un livello finito in un byte: lo zero cade giusto su 128, e un po' di caso nell'arrotondamento toglie i gradini
const SH_BYTE: &str = r#"
struct U { gmax: f32 };
@fragment fn fs_byte(i: VOut) -> @location(0) vec4<f32> {
    let g = textureLoad(A, vec2<i32>(i.pos.xy), 0).xy;
    let q = vec2<f32>(h2(i.pos.xy), h2(i.pos.xy + 311.7)) - 0.5;
    return vec4<f32>((g * 127.0 / u.gmax + 128.0 + q) / 255.0, 0.0, 1.0);
}
"#;

const F32: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const R16: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
const GRF: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;
const GR16: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const ZF: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
fn sorgente(src: &str) -> String {
    let mut s = String::from("struct U {\n");
    for c in CAMPI { s += &format!("    {c}: f32,\n"); }
    s += "    on: array<vec4<f32>, 4>,\n    C: array<vec4<f32>, 5>,\n    V: array<vec4<f32>, 3>,\n};\n@group(0) @binding(0) var<uniform> u: U;\n";
    s += &format!("const NC = {NC}u;\nconst NR = {NR}u;\n");
    s + pagina::VS + pagina::BASE + src
}
fn sorgente_grana(ty: usize) -> String { format!("const TY = {ty};\n") + pagina::VS + pagina::BASE + SH_GRA }

/// i passaggi del generatore
struct Terra {
    bgl: [wgpu::BindGroupLayout; 3],
    alt: wgpu::RenderPipeline,
    pen: wgpu::RenderPipeline,
    sup: wgpu::RenderPipeline,
    gra: [wgpu::RenderPipeline; 4],
    mip: Kit,
    smp: wgpu::Sampler,
    gsm: wgpu::Sampler,
    /// grana gia' calcolata, per tipo
    grana: [Option<wgpu::TextureView>; 4],
}
impl Terra {
    fn new(device: &wgpu::Device) -> Self {
        let (v, f) = (wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT);
        let e = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let tex = |filterable| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let buf = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let (uni, sto) = (buf(wgpu::BufferBindingType::Uniform), buf(wgpu::BufferBindingType::Storage { read_only: true }));
        let sam = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let bgl = [vec![e(0, f, uni), e(1, f, sto)], vec![e(0, f, uni), e(1, f, tex(false)), e(2, f, tex(true)), e(3, f, sam)], vec![e(0, v | f, uni), e(1, v | f, tex(true)), e(2, f, tex(true)), e(3, v | f, sam), e(4, f, sam)]]
            .map(|x| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("rilievo"), entries: &x }));
        let pipe = |k: Option<usize>, src: String, vs: &str, fs: &str, formati: &[wgpu::TextureFormat], superficie: bool| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(fs), source: wgpu::ShaderSource::Wgsl(src.into()) });
            let g: Vec<_> = k.iter().map(|k| Some(&bgl[*k])).collect();
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &g, ..Default::default() });
            let t: Vec<_> = formati.iter().map(|x| Some(wgpu::ColorTargetState { format: *x, blend: None, write_mask: wgpu::ColorWrites::ALL })).collect();
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &t }),
                primitive: wgpu::PrimitiveState { topology: if superficie { wgpu::PrimitiveTopology::TriangleStrip } else { Default::default() }, ..Default::default() },
                depth_stencil: superficie.then(|| wgpu::DepthStencilState { format: ZF, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::LessEqual), stencil: Default::default(), bias: Default::default() }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        #[cfg(test)]
        let t0 = std::time::Instant::now();
        let dopo = |_n: &str| {
            #[cfg(test)]
            eprintln!("  {_n} fino a {} ms", t0.elapsed().as_millis());
        };
        let alt = pipe(Some(0), sorgente(SH_ALT), "vs_full", "fs_alt", &[F32, R16], false);
        dopo("altezza");
        let pen = pipe(Some(1), sorgente(SH_PEN), "vs_full", "fs_pen", &[F16], false);
        dopo("pendenze");
        let sup = pipe(Some(2), sorgente(SH_SUP), "vs_sup", "fs_sup", &[F16], true);
        dopo("superficie");
        let gra = std::array::from_fn(|ty| { let p = pipe(None, sorgente_grana(ty), "vs_full", "fs_gra", &[GR16], false); dopo("grana"); p });
        let l = wgpu::FilterMode::Linear;
        let smp = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: l, min_filter: l, ..Default::default() });
        let r = wgpu::AddressMode::Repeat;
        let gsm = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: r, address_mode_v: r, mag_filter: l, min_filter: l, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 8, ..Default::default() });
        Self { bgl, alt, pen, sup, gra, mip: Kit::new(device, &[pagina::passo("fs_mip", &[SH_MIP], 1, GR16), pagina::passo("fs_byte", &[SH_BYTE], 1, GRF)]), smp, gsm, grana: Default::default() }
    }
    /// la grana di un tipo: la prima volta si calcola, con tutti i suoi livelli
    fn grana(&mut self, g: &mut Ctx, ty: usize) -> wgpu::TextureView {
        if let Some(v) = &self.grana[ty] { return v.clone(); }
        let livelli = LG.ilog2() + 1;
        let nuova = |format| g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rilievo grana"),
            size: wgpu::Extent3d { width: LG, height: LG, depth_or_array_layers: 1 },
            mip_level_count: livelli,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        // i livelli si fanno precisi, e solo alla fine vanno in un byte
        let (fine, t) = (nuova(GR16), nuova(GRF));
        let vista = |t: &wgpu::Texture, k| t.create_view(&wgpu::TextureViewDescriptor { base_mip_level: k, mip_level_count: Some(1), ..Default::default() });
        {
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("rilievo grana"), color_attachments: &[at(&vista(&fine, 0), wgpu::Color::TRANSPARENT)], ..Default::default() });
            r.set_pipeline(&self.gra[ty]);
            r.draw(0..3, 0..1);
        }
        self.mip.begin();
        for k in 0..livelli {
            if k > 0 { self.mip.pass(g, 0, &vista(&fine, k), &[&vista(&fine, k - 1)], &[0.0; 4]); }
            self.mip.pass(g, 1, &vista(&t, k), &[&vista(&fine, k)], &[GMAX[ty], 0.0, 0.0, 0.0]);
        }
        let v = t.create_view(&Default::default());
        self.grana[ty] = Some(v.clone());
        v
    }
}
fn at(view: &wgpu::TextureView, c: wgpu::Color) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(c), store: wgpu::StoreOp::Store } })
}

struct Ch {
    cat: Catena,
    /// altezza (precisa e leggera), pendenze con le ombre
    alt: [Tx; 2],
    pen: Tx,
    prof: Tx,
    ub: wgpu::Buffer,
    qb: wgpu::Buffer,
    storia: Vec<f32>,
    /// quante volte ancora la storia va mandata (0: e' tutta a zero anche sulla scheda)
    suona: usize,
    testa: usize,
    fr: f32,
    dis: (u32, u32),
    out: Tx,
    /// valori mostrati: inseguono i cursori
    z: [f32; MAXP],
    /// tempo della forma, orologio della camera, giri automatici (tinta, orbita, rollio, luce)
    ts: f64,
    tcam: f64,
    gt: f64,
    oy: f64,
    or: f64,
    lg: f64,
    /// quanto si sono spostate la forma, le due grane, le linee
    off: [f64; 2],
    o1: [f64; 2],
    o2: [f64; 2],
    ol: [f64; 2],
    /// forma di adesso, di partenza, passaggio 0..1
    fa: f32,
    fda: f32,
    fm: f32,
    colpi: Colpi,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f64 { self.z[Rilievo::ix(k)] as f64 }
    fn semina(&mut self, p: &Rilievo) {
        self.z = p.v;
        let mut q = |k: f64| self.caso.n() as f64 * k;
        (self.ts, self.tcam) = (q(200.0), q(90.0));
        (self.off, self.o1, self.o2) = ([q(400.0), q(400.0)], [q(1.0), q(1.0)], [q(1.0), q(1.0)]);
        self.colpi.onde.clear();
        self.cat.memoria = false;
    }
    /// matrice della grana, per colonne: dimensione, stiramento, direzione
    fn m_grana(&self, z: f64, rot: f64) -> [f64; 4] {
        let (s, c) = (self.zg("gan").to_radians() + rot).sin_cos();
        let y = z / (self.zg("gdm") * 2.3);
        let x = y / self.zg("gst");
        [c * x, -s * y, s * x, c * y]
    }
}
fn mv(m: [f64; 4], v: [f64; 2]) -> [f64; 2] { [m[0] * v[0] + m[2] * v[1], m[1] * v[0] + m[3] * v[1]] }

/// la camera e la zona che inquadra
struct Camera {
    /// destra, su, indietro
    v: [[f64; 3]; 3],
    eye: [f64; 3],
    f: f64,
    asp: f64,
    fw: [f64; 2],
    ri: [f64; 2],
    lk: f64,
    d0: f64,
    d1: f64,
    he: [f64; 2],
    ce: [f64; 2],
}
#[allow(clippy::too_many_arguments)]
fn camera(y: f64, p: f64, r: f64, dist: f64, fov: f64, asp: f64, scossa: [f64; 3], alto: f64) -> Camera {
    let of = [y.sin() * p.cos(), p.sin(), y.cos() * p.cos()];
    let a = [y.cos(), 0.0, -y.sin()];
    let u = [of[1] * a[2] - of[2] * a[1], of[2] * a[0] - of[0] * a[2], of[0] * a[1] - of[1] * a[0]];
    let (s, c) = r.sin_cos();
    let mut eye: [f64; 3] = std::array::from_fn(|i| of[i] * dist + scossa[i]);
    eye[1] = eye[1].max(alto);
    let f = (asp * 0.8).min(1.0) / (fov / 2.0).tan();
    let (fw, ri) = ([-y.sin(), -y.cos()], [y.cos(), -y.sin()]);
    // zona coperta: da sotto la camera fino in fondo, larga quanto l'inquadratura
    let lk = 1f64.hypot(asp) / f * if s.abs() > 0.2 { 1.15 } else { 1.0 } * (0.86 + s.abs()).min(1.0);
    let d0 = -eye[1] * 1.1 * (p + (1.1 / f).atan() - std::f64::consts::FRAC_PI_2).max(0.0).tan().max(0.0) - 0.6;
    let d1 = 8.0 + dist * 2.6;
    let v = [std::array::from_fn(|i| a[i] * c + u[i] * s), std::array::from_fn(|i| u[i] * c - a[i] * s), of];
    Camera { v, eye, f, asp, fw, ri, lk, d0, d1, he: [lk * d1.hypot(eye[1]) + 0.7, (d1 - d0) / 2.0], ce: [eye[0] + fw[0] * (d0 + d1) / 2.0, eye[2] + fw[1] * (d0 + d1) / 2.0] }
}
impl Camera {
    /// direzione di una luce (gradi): nel mondo, e rispetto a chi guarda (destra, avanti, su)
    fn luce(&self, az: f64, el: f64) -> ([f64; 3], [f64; 3]) {
        let ((sa, ca), (se, ce)) = (az.to_radians().sin_cos(), el.to_radians().sin_cos());
        let (f, r) = (ca * ce, sa * ce);
        ([self.fw[0] * f + self.ri[0] * r, se, self.fw[1] * f + self.ri[1] * r], [r, f, se])
    }
}

pub struct Gpu {
    kit: Option<(Kit, Terra)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Terra)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
    fasce: pagina::Spettro,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader rilievo".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &catena::passi()), Terra::new(&dev))); });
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Rilievo, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, terra)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let grana = terra.grana(g, (p.g("gty") as usize).min(3));
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("rilievo"), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let mut c = Ch {
                cat: Default::default(), alt: [mk(device, NT, NT, F32), mk(device, NT, NT, R16)], pen: mk(device, NT, NT, F16), prof: mk(device, dis.0, dis.1, ZF),
                ub: buf(NU as u64 * 4, wgpu::BufferUsages::UNIFORM), qb: buf((NS * SB * 4) as u64, wgpu::BufferUsages::STORAGE),
                storia: vec![0.0; NS * SB], suona: 0, testa: 0, fr: 0.0, dis, out: mk(device, dis.0, dis.1, OUTF), z: p.v,
                ts: 0.0, tcam: 0.0, gt: 0.0, oy: 0.0, or: 0.0, lg: 0.0, off: [0.0; 2], o1: [0.0; 2], o2: [0.0; 2], ol: [0.0; 2], fa: p.g("forma"), fda: p.g("forma"), fm: 1.0,
                colpi: Default::default(), tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd,
                caso: Caso::new(0x2E19_B7C5 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            };
            c.semina(p);
            c
        });
        if c.dis != dis {
            c.dis = dis;
            c.cat = Default::default();
            c.out = mk(device, dis.0, dis.1, OUTF);
            c.prof = mk(device, dis.0, dis.1, ZF);
        }
        if c.seq != p.seq { c.seq = p.seq; c.semina(p); }
        if c.cmd[0] != p.cmd[0] {
            // taglio di camera: la vista ci va di colpo
            for k in ["yaw", "pit", "rol", "dist"] { let i = Rilievo::ix(k); c.z[i] = p.v[i]; }
            (c.oy, c.or) = (0.0, 0.0);
        }
        if c.cmd[1] != p.cmd[1] { c.colpi.onda(&mut c.caso, 1.0); }
        if c.cmd[2] != p.cmd[2] { (c.oy, c.or) = (0.0, 0.0); }
        c.cmd = p.cmd;

        // --- tempo ---
        let m = p.mods(ear);
        let mm = |k: &str| m[ti(k)] as f64;
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.tinte.insegui(p, p.g("dis2"), sec);
        let reale = sec.min(0.05) as f64;
        let k = 1.0 - (-reale * 5.0).exp() as f32;
        for (i, q) in PARAMS.iter().enumerate() { c.z[i] = if q.4 { p.v[i] } else { c.z[i] + (p.v[i] - c.z[i]) * k }; }
        let morf = p.g("morf");
        if p.g("forma") != c.fa {
            if c.fm >= 0.5 { c.fda = c.fa; }
            c.fa = p.g("forma");
            c.fm = if morf < 0.05 { 1.0 } else { 0.0 };
        }
        c.fm = (c.fm + reale as f32 / morf.max(0.05)).min(1.0);
        c.colpi.batte(&mut c.caso, ear[3], p.g("akick"), p.g("dkick") as usize == ONDA, sec);
        let s = reale * p.g("speed") as f64;
        c.ts += c.zg("evo") * s * (1.0 + mm("vel") * 1.5);
        c.tcam += s;
        let (sy, cy) = (c.zg("yaw") + c.oy).to_radians().sin_cos();
        let (ava, der, v) = (c.zg("ava"), c.zg("der"), s * (1.0 + mm("vel") * 3.0));
        let d = [(-sy * ava + cy * der) * v, (-cy * ava - sy * der) * v];
        // gli scarti si sommano un passo alla volta: cambiando dimensione la superficie non salta
        let (a, b, fr, lnn) = (mv(c.m_grana(1.0, 0.0), d), mv(c.m_grana(2.3, 0.65), d), c.zg("fr"), c.zg("lnn"));
        for i in 0..2 {
            c.off[i] += d[i] * fr;
            c.o1[i] = (c.o1[i] + a[i]).rem_euclid(1.0);
            c.o2[i] = (c.o2[i] + b[i]).rem_euclid(1.0);
            c.ol[i] = (c.ol[i] + d[i] * lnn).rem_euclid(1.0);
        }
        c.colpi.passa(s as f32, 3.5);
        c.gt = (c.gt + p.g("giro") as f64 * s) % 360.0;
        c.oy = (c.oy + (c.zg("orb") + mm("rot") * 90.0) * s) % 360.0;
        c.or = (c.or + c.zg("gir") * s) % 360.0;
        c.lg = (c.lg + c.zg("lor") * s) % 360.0;
        // storia dello spettro: entra da vicino e scorre verso il fondo
        let (_, sp) = self.fasce.fasce(&self.spettro, m[SPE]);
        c.fr += s as f32 * 40.0;
        while c.fr >= 1.0 {
            c.fr -= 1.0;
            c.testa = (c.testa + 1) % NS;
            c.storia[c.testa * SB..][..SB].copy_from_slice(&sp);
            if sp.iter().any(|x| *x != 0.0) { c.suona = NS + 1; }
        }
        if c.suona > 0 {
            c.suona -= 1;
            queue.write_buffer(&c.qb, 0, bytemuck::cast_slice(&c.storia));
        }

        // --- vista e luci ---
        let vaga = c.zg("vaga");
        let q = mm("scossa") * 0.09;
        let scossa = std::array::from_fn(|_| (c.caso.n() as f64 - 0.5) * q);
        let ampz = c.zg("amp") * (1.0 + mm("amp") * 0.9);
        let cam = camera(
            (c.zg("yaw") + c.oy + vaga * (38.0 * (c.tcam * 0.23).sin() + 14.0 * (c.tcam * 0.61 + 1.0).sin())).to_radians(),
            (c.zg("pit") + vaga * 14.0 * (c.tcam * 0.19 + 2.0).sin()).clamp(4.0, 89.0).to_radians(),
            (c.zg("rol") + c.or + vaga * 9.0 * (c.tcam * 0.13 + 4.0).sin()).to_radians(),
            c.zg("dist") * (1.0 - (mm("zoom") * 0.35).min(0.7)),
            c.zg("fov").to_radians(),
            dis.0 as f64 / dis.1 as f64,
            scossa,
            ampz * 0.8 + 0.2,
        );
        let (l, lf) = cam.luce(c.zg("laz") + c.lg + mm("luce") * 70.0, (c.zg("lel") + mm("lel") * 30.0).min(89.0));
        let (l2, _) = cam.luce(c.zg("az2") + c.lg, 28.0);
        let (m1, m2) = (c.m_grana(1.0, 0.0), c.m_grana(2.3, 0.65));

        // --- numeri ---
        let col = c.tinte.mix((p.g("mix") as f64 + mm("mix")).min(1.0) as f32);
        let val = |k: &str| -> f64 {
            match k {
                "ex" => cam.eye[0], "ey" => cam.eye[1], "ez" => cam.eye[2],
                "F" => cam.f, "asp" => cam.asp, "d0" => cam.d0, "d1" => cam.d1, "lk" => cam.lk,
                "cex" => cam.ce[0], "cey" => cam.ce[1], "hex" => cam.he[0], "hey" => cam.he[1],
                "rix" => cam.ri[0], "riy" => cam.ri[1], "fwx" => cam.fw[0], "fwy" => cam.fw[1],
                "offx" => c.off[0], "offy" => c.off[1],
                "da" => c.fda as f64,
                "a" => c.fa as f64,
                "sm" => { let x = c.fm as f64; x * x * (3.0 - 2.0 * x) }
                "gb" => p.g("formaB") as f64,
                "fus" => (c.zg(k) + mm(k)).min(1.0),
                "ampz" => ampz,
                "tor" => c.zg(k) + mm(k) * 0.8,
                "T" => c.ts,
                "spe" => if p.punta(SPE) && self.spettro.is_some() { 1.0 } else { 0.0 },
                "head" => c.testa as f64,
                "nonde" => c.colpi.onde.len().min(4) as f64,
                "lfx" => lf[0], "lfy" => lf[1], "lfz" => lf[2],
                "lx" => l[0], "ly" => l[1], "lz" => l[2],
                "l2x" => l2[0], "l2y" => l2[1], "l2z" => l2[2],
                "m1a" => m1[0], "m1b" => m1[1], "m1c" => m1[2], "m1d" => m1[3],
                "m2a" => m2[0], "m2b" => m2[1], "m2c" => m2[2], "m2d" => m2[3],
                "o1x" => c.o1[0], "o1y" => c.o1[1], "o2x" => c.o2[0], "o2y" => c.o2[1], "olx" => c.ol[0], "oly" => c.ol[1],
                // col blur la grana si legge piu' morbida
                "bias" => if p.g("onb") > 0.0 { -0.6 + c.zg("morb") * 1.9 } else { -0.6 },
                "gra" => c.zg(k) * (1.0 + mm(k) * 1.5),
                "sci" => c.zg(k) * (1.0 + mm(k) * 2.5),
                "lu2" => c.zg(k) + mm(k) * 1.3,
                "inte" => c.zg(k) * (1.0 + mm(k) * 1.2),
                "lin" => (c.zg(k) + mm(k)).min(1.0),
                "gmax" => GMAX[(p.g("gty") as usize).min(3)] as f64,
                k => c.zg(k),
            }
        };
        let mut u: Vec<f32> = CAMPI.iter().map(|k| val(k) as f32).collect();
        u.extend(c.colpi.ultime().as_flattened());
        u.extend_from_slice(&col[..20]);
        for a in cam.v { u.extend([a[0], a[1], a[2], 0.0].map(|x| x as f32)); }
        debug_assert_eq!(u.len(), NU);
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&u));

        // --- disegno ---
        let ts = c.cat.tela(device, dis, F16);
        let b = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let tv = wgpu::BindingResource::TextureView;
        let sam = wgpu::BindingResource::Sampler;
        let bg = |k: usize, e: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &terra.bgl[k], entries: e });
        let nero = wgpu::Color::TRANSPARENT;
        {
            let bg = bg(0, &[b(0, c.ub.as_entire_binding()), b(1, c.qb.as_entire_binding())]);
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("rilievo altezza"), color_attachments: &[at(&c.alt[0].view, nero), at(&c.alt[1].view, nero)], ..Default::default() });
            r.set_pipeline(&terra.alt);
            r.set_bind_group(0, &bg, &[]);
            r.draw(0..3, 0..1);
        }
        {
            let bg = bg(1, &[b(0, c.ub.as_entire_binding()), b(1, tv(&c.alt[0].view)), b(2, tv(&c.alt[1].view)), b(3, sam(&terra.smp))]);
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("rilievo pendenze"), color_attachments: &[at(&c.pen.view, nero)], ..Default::default() });
            r.set_pipeline(&terra.pen);
            r.set_bind_group(0, &bg, &[]);
            r.draw(0..3, 0..1);
        }
        {
            let bg = bg(2, &[b(0, c.ub.as_entire_binding()), b(1, tv(&c.pen.view)), b(2, tv(&grana)), b(3, sam(&terra.smp)), b(4, sam(&terra.gsm))]);
            // dove non c'e' superficie la distanza e' lontanissima
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rilievo superficie"),
                color_attachments: &[at(&ts, wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1e4 })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &c.prof.view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            r.set_pipeline(&terra.sup);
            r.set_bind_group(0, &bg, &[]);
            r.draw(0..2 * (NC + 1), 0..NR);
        }

        let fuoco = c.zg("bluf") * cam.eye.iter().map(|x| x * x).sum::<f64>().sqrt();
        let d = Dati { dis, reale: reale as f32, tcam: c.tcam as f32, giro: c.gt as f32, caso: c.caso.n(), fuoco: Some(fuoco as f32), fondo: std::array::from_fn(|i| col[16 + i]), ginocchio: 0.6, bianchi: [0.0, 0.0, 0.0, 1.0], linee: false };
        c.cat.finale(kit, g, p, &c.z, &|k| m[ti(k)], &d, &c.out.view);
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parametri_e_spunte() {
        let mut p = Rilievo::default();
        assert_eq!((p.g("amp"), p.g("speed"), p.g("ava"), p.g("bag"), p.g("onb"), p.g("onm")), (1.35, 0.9, -0.45, 0.08, 0.0, 0.0));
        p.apply(&json!({ "forma": 9, "pit": 0, "taglio": true, "onda": true, "dritta": true, "blud": 0.6, "col": ["#ff0000", "x", "#010203", "", "#040506"] }));
        assert_eq!((p.g("forma"), p.g("pit"), p.cmd, p.g("onb"), p.g("onm")), (6.0, 4.0, [1, 1, 1, 0], 1.0, 0.0));
        assert_eq!((p.json()["col"].as_array().unwrap().len(), &p.json()["col"][4]), (5, &json!("#040506")));
        let mut q = Rilievo::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col, q.colb), (p.v, p.col, p.colb));
        for (k, i) in [("dbass", "amp"), ("dmid", "spe"), ("dhigh", "sci"), ("dkick", "onda")] { assert_eq!(TARGETS[q.g(k) as usize], i); }
        assert_eq!((TARGETS[SPE], TARGETS[ONDA]), ("spe", "onda"));
    }

    #[test]
    fn camera_e_luce() {
        // di fronte, a 40 gradi, a distanza 3: si guarda verso -z, un po' dall'alto
        let c = camera(0.0, 40f64.to_radians(), 0.0, 3.0, 46f64.to_radians(), 16.0 / 9.0, [0.0; 3], 0.0);
        assert!((c.eye[1] - 3.0 * 40f64.to_radians().sin()).abs() < 1e-9 && c.eye[2] > 0.0 && c.fw[1] == -1.0);
        for a in 0..3 { for b in 0..3 { let d: f64 = (0..3).map(|i| c.v[a][i] * c.v[b][i]).sum(); assert!((d - if a == b { 1.0 } else { 0.0 }).abs() < 1e-9); } }
        assert!(c.v[1][1] > 0.0 && c.d0 < 0.0 && c.d1 > 10.0);
        // non va mai sotto il rilievo
        assert_eq!(camera(0.0, 0.07, 0.0, 1.0, 0.8, 1.0, [0.0; 3], 1.3).eye[1], 1.3);
        let (l, f) = c.luce(0.0, 30.0);
        assert!(l[2] < 0.0 && f[1] > 0.0 && (l[1] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn shader_validi() {
        let grana = (0..4).map(|k| ("gra", sorgente_grana(k)));
        for (n, s) in [("alt", sorgente(SH_ALT)), ("pen", sorgente(SH_PEN)), ("sup", sorgente(SH_SUP))].into_iter().chain(grana) {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
        assert_eq!(CAMPI.len() % 4, 0);
    }
}

/// misure e foto sulla scheda vera, senza finestra: `cargo test --release misura_rilievo -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use std::time::Instant;

    fn giro(g: &mut Gpu, dev: &wgpu::Device, q: &wgpu::Queue, p: &Rilievo, ear: &[f32; 4], t: f32, res: (u32, u32)) {
        g.begin();
        let mut enc = dev.create_command_encoder(&Default::default());
        g.frame(dev, q, &mut enc, 0, p, ear, t, res);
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
    fn misura_rilievo() {
        let (dev, q, mut g) = banco();
        let casi: Value = serde_json::from_str(&std::fs::read_to_string("../scratch/rilievo/misure.json").unwrap()).unwrap();
        for (name, v) in casi.as_object().unwrap() {
            if std::env::var("RILIEVO_SOLO").is_ok_and(|x| !x.split(',').any(|y| y == name)) { continue; }
            let mut p = Rilievo::default();
            p.apply(v);
            g.chans.clear();
            let mut t = 1.0f32;
            let mut serie = |n: u32| {
                let t0 = Instant::now();
                for _ in 0..n { giro(&mut g, &dev, &q, &p, &[0.0; 4], t, (3840, 2160)); t += 1.0 / 60.0; }
                dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                t0.elapsed().as_secs_f64() * 1000.0 / n as f64
            };
            serie(10);
            let best = (0..3).map(|_| serie(20)).fold(f64::MAX, f64::min);
            eprintln!("rilievo {name:22} 3840x2160  {best:6.2} ms");
        }
    }

    /// foto grezze RGBA in RILIEVO_FOTO dai casi di casi.json, con gli stessi numeri della pagina
    #[test]
    #[ignore]
    fn foto_rilievo() {
        let dir = std::path::PathBuf::from(std::env::var("RILIEVO_FOTO").unwrap());
        let casi: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("casi.json")).unwrap()).unwrap();
        let (dev, q, mut g) = banco();
        let (w, h) = (1280u32, 720u32);
        for (name, v) in casi.as_object().unwrap() {
            let mut p = Rilievo::default();
            p.apply(v);
            let ear = [v["_ear"].as_f64().unwrap_or(0.0) as f32; 4];
            g.spettro = v["_ear"].is_number().then(|| std::array::from_fn(|i| 0.5 + 0.5 * (i as f32 * 0.4).sin()));
            g.fasce = Default::default();
            g.chans.clear();
            giro(&mut g, &dev, &q, &p, &[0.0; 4], 0.0, (w, h));
            let c = g.chans.get_mut(&0).unwrap();
            (c.ts, c.tcam, c.off, c.o1, c.o2, c.ol) = (31.7, 22.5, [12.3, 45.6], [0.3, 0.7], [0.6, 0.2], [0.0; 2]);
            (c.colpi.pk, c.testa, c.fr) = (1.0, 0, 0.5);
            if v["_ear"].is_number() {
                // la storia gia' piena, cosi' lo spettro si vede fino in fondo
                for (i, x) in c.storia.iter_mut().enumerate() { *x = 0.5 + 0.5 * (i as f32 * 0.3).sin(); }
                c.suona = NS + 1;
            }
            if let Some(x) = v["_da"].as_f64() { (c.fda, c.fm) = (x as f32, 0.0); }
            if v["_onde"] == true { c.colpi.onde = vec![[0.3, -0.5, 0.1, 0.8], [-0.9, 0.6, 0.0, 1.0]]; }
            c.cat = Default::default();
            for i in 1..=40 { giro(&mut g, &dev, &q, &p, &ear, i as f32 / 40.0, (w, h)); }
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
