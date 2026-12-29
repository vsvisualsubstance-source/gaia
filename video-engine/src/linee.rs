//! Tessuto Linee (26/12/2026): la pagina "Tessuto Linee v5" di Mauro (plancia/regia/gen/linee.html)
//! portata nel motore come generatore "linee". Fili di luce in 3D che nascono davanti e arretrano: sette
//! forme (nastro, anelli, terreno, griglie, globo, nodo, fibre), parti nascoste, tratteggio, luce radente.
//! Poi la catena comune (catena.rs), col suo blur.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "linee" in ch.set). L'audio viene dalle bande
//! del motore (niente snare) e parte a zero. Non ci sono trascinamento, SVG e "comandi a colpi".
//!
//! Come funziona: un passaggio scrive la posizione di ogni punto di ogni linea in una texture (una riga
//! per linea), un altro disegna i segmenti. Nella pagina lo shader delle posizioni contiene le sette forme
//! tre volte (adesso, prima, B) e il browser ci mette minuti; qui c'e' una volta sola in un ciclo, e le
//! griglie, che non si mescolano mai con le altre, stanno per conto loro.

use crate::catena::{self, Catena, Colpi, Dati, F16, OUTF};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 103] = [
    // Forma
    n("forma", 0.0, 0.0, 6.0), n("formaB", 1.0, 0.0, 6.0), f("fus", 0.0, 0.0, 1.0), f("morf", 1.5, 0.0, 10.0), f("amp", 1.0, 0.0, 3.0), f("fr", 1.0, 0.1, 4.0),
    f("ruv", 0.35, 0.0, 2.0), f("larg", 1.0, 0.2, 3.0), f("all", 1.4, 0.3, 3.0), f("tw", 0.0, -2.0, 2.0), f("dis", 0.0, 0.0, 2.0), f("sca", 0.0, 0.0, 0.5),
    n("copie", 1.0, 1.0, 8.0),
    // Terreno
    n("pro", 0.0, 0.0, 7.0), f("tor", 0.0, 0.0, 2.0), f("picc", 0.0, -1.0, 1.0),
    // Griglie
    n("gq", 36.0, 1.0, 80.0), n("gx", 8.0, 1.0, 40.0), n("gy", 6.0, 1.0, 40.0), f("gdim", 1.0, 0.1, 4.0), f("gpro", 1.1, 0.1, 8.0), f("gvar", 0.6, 0.0, 1.0),
    f("gcel", 0.5, 0.0, 1.0), f("gbor", 0.6, 0.0, 4.0), f("gvc", 0.0, 0.0, 1.0), n("gvol", 0.0, 0.0, 1.0), f("gprz", 1.0, 0.05, 4.0), n("gor", 0.0, 0.0, 3.0),
    n("gdis", 0.0, 0.0, 1.0), f("gspa", 1.0, 0.2, 3.0), f("grot", 0.0, 0.0, 60.0),
    // Linee
    f("n", 110.0, 2.0, 1000.0), n("punti", 240.0, 4.0, 400.0), f("passo", 0.045, 0.005, 0.4), f("spess", 1.5, 0.3, 14.0), f("prosp", 0.4, 0.0, 1.0), f("cro", 0.0, 0.0, 80.0),
    n("nasc", 0.0, 0.0, 2.0), f("trat", 0.0, 0.0, 1.0), f("tratl", 0.05, 0.01, 0.5), f("imp", 0.0, 0.0, 1.0), f("nodi", 0.0, 0.0, 10.0),
    // Luce
    f("luc", 0.0, 0.0, 1.0), f("laz", 40.0, -180.0, 180.0), f("lel", 35.0, -20.0, 89.0), f("lor", 0.0, -60.0, 60.0), f("sci", 0.0, 0.0, 4.0), f("niti", 0.5, 0.0, 1.0),
    f("lu2", 0.0, 0.0, 3.0), f("az2", -120.0, -180.0, 180.0),
    // Movimento
    f("vel", 24.0, 0.0, 120.0), f("evo", 0.8, 0.0, 3.0), f("vivo", 0.1, 0.0, 2.0),
    // Camera
    f("yaw", 0.0, -180.0, 180.0), f("pit", 0.0, -89.0, 89.0), f("rol", 0.0, -180.0, 180.0), f("dist", 2.6, 0.2, 12.0), f("fov", 50.0, 15.0, 120.0), f("mira", 0.0, 0.0, 1.0),
    f("orb", 0.0, -60.0, 60.0), f("gir", 0.0, -60.0, 60.0), f("vaga", 0.15, 0.0, 1.0), f("fuoco", 2.6, 0.2, 12.0), f("sfoc", 0.25, 0.0, 2.0),
    // RGB e mosh
    f("sep", 0.0, 0.0, 60.0), f("sepa", 0.0, -180.0, 180.0), f("sepv", 0.7, 0.0, 2.0), n("onm", 0.0, 0.0, 1.0), f("mos", 0.0, 0.0, 1.0), f("mosb", 16.0, 4.0, 96.0),
    // Blur
    n("onb", 0.0, 0.0, 1.0), n("blut", 0.0, 0.0, 2.0), f("blu", 0.0, 0.0, 60.0), f("blua", 0.0, -180.0, 180.0), f("sfu", 1.0, 0.0, 1.0),
    // Scia e bagliore
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 0.985, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.2, 0.0, 2.0), f("nucleo", 0.15, 0.0, 1.0), f("inte", 1.0, 0.1, 3.0),
    f("coda", 1.6, 0.0, 5.0), f("neb", 0.1, 0.0, 2.0),
    // Colore
    f("cre", 0.5, 0.0, 1.0), n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0), f("sat", 1.0, 0.0, 2.0), f("contr", 1.0, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5),
    f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0),
    // Palette, velocita' generale
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("speed", 0.9, 0.0, 3.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 30.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 19.0, 0.0, 30.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 8.0, 0.0, 30.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 9.0, 0.0, 30.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 31] = [
    "", "amp", "vel", "spess", "inte", "tw", "dis", "sca", "imp", "zoom", "rot", "scossa", "bag", "scia", "cre", "tinta", "inv", "mix", "fus", "spe", "gdim", "gpro", "gcol", "onda", "sep", "mos", "blu", "luce", "luc", "sci", "lu2",
];
pub const SPE: usize = 19;
const ONDA: usize = 23;
fn ti(k: &str) -> usize { TARGETS.iter().position(|t| *t == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// testa, coda, creste, tratto, fondo
    const COL_A: &'static [&'static str] = &["#f2f2f4", "#8c8c96", "#ffffff", "#b01420", "#000000"];
    const COL_B: &'static [&'static str] = &["#46f0e2", "#14807e", "#a8fff4", "#c00c18", "#000000"];
    const CMD: &'static [&'static str] = &["taglio", "onda", "dritta"];
    fn dopo(o: &Map<String, Value>, v: &mut [f32]) { catena::spunte::<Self>(o, v, ti("blu"), ti("mos")); }
}
pub type Linee = Pag<D>;

/// memoria delle nascite: quante linee; fasce dello spettro; punti per linea e righe delle posizioni
const MAXN: usize = 1024;
const SB: usize = 64;
const MAXPT: u32 = 401;
const MAXR: usize = 4096;
/// la forma "Piani a griglia"
const GRI: f32 = 3.0;
const FIB: f32 = 6.0;

/// numeri dello shader, uno per nome; poi quattro onde d'urto, cinque colori, tre assi della camera
const CAMPI: [&str; 84] = [
    "head", "fr0", "n", "np", "passo", "g0", "g1", "g2", "mo", "fus", "amp", "fr", "ruv", "larg", "all", "tw", "dis", "T", "Tv", "sca", "spe", "zc", "pro", "tor", "picc", // forma
    "gx", "gy", "lato", "gdim", "gpro", "gvar", "gcel", "gspa", "gprz", "gvol", "gor", "gdis", "ge1", "ge2", "rg", // griglie
    "ex", "ey", "ez", "F", "asp", "resx", "resy", "px", // camera
    "chiuso", "copie", "ncr", "sal", "spess", "prosp", "fuoco", "sfoc", "neb", "coda", "cre", "trat", "tratl", "imp", "inte", "tp", "nodi", "pia", "gbor", "gvc", "gcol", "fib", // linee
    "luc", "sci", "niti", "lu2", "lux", "luy", "luz", "l2x", "l2y", "l2z", "z0", "z1", "z2", "z3", // luce
];
const NU: usize = CAMPI.len() + (4 + 5 + 3) * 4;

/// posizioni: una riga di texture per linea, una colonna per punto.
/// R = memoria delle nascite (tempo della forma, ampiezza, scarto, profondita'), Q = spettro alla nascita
const SH_POS: &str = r#"
@group(0) @binding(1) var<storage, read> R: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> Q: array<f32>;
const PI = 3.14159265;
fn h3(p0: vec3<f32>) -> vec3<f32> { var p = fract(p0 * vec3<f32>(0.1031, 0.1030, 0.0973)); p += dot(p, p.yxz + 33.33); return fract((p.xxy + p.yxx) * p.zyx) * 2.0 - 1.0; }
fn gn(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let e = vec2<f32>(0.0, 1.0);
    return 1.7 * mix(mix(mix(dot(h3(i), f), dot(h3(i + e.yxx), f - e.yxx), w.x), mix(dot(h3(i + e.xyx), f - e.xyx), dot(h3(i + e.yyx), f - e.yyx), w.x), w.y),
        mix(mix(dot(h3(i + e.xxy), f - e.xxy), dot(h3(i + e.yxy), f - e.yxy), w.x), mix(dot(h3(i + e.xyy), f - e.xyy), dot(h3(i + e.yyy), f - e.yyy), w.x), w.y), w.z);
}
fn md(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn urto(p: vec3<f32>) -> f32 {
    var s = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = u.on[i];
        if (o.w > 0.0) {
            let q = (length(p - vec3<f32>(o.xy, -0.6)) - o.z * 3.4) * 2.4;
            s += o.w * exp(-q * q - o.z * 1.3) * ss(0.0, 0.12, o.z);
        }
    }
    return s;
}
// posizione, lunghezza per il tratto; a: eta' (-1 = usa la profondita'), altezza, tratteggio, visibilita'
struct Fo { p: vec3<f32>, L: f32, a: vec4<f32> };
struct Uscita { @location(0) p: vec4<f32>, @location(1) a: vec4<f32> };
fn riga(k: i32) -> i32 { return (i32(u.head) - k) & 1023; }
"#;
/// le sei forme che si mescolano
const SH_FORME: &str = r#"
fn g2(p: vec2<f32>, z: f32) -> f32 { return gn(vec3<f32>(p, z)); }
fn fb(p: vec3<f32>) -> f32 {
    // in un ciclo: scritto per esteso lo shader ci mette il doppio a prepararsi
    var s = 0.0;
    for (var i = 0; i < 3; i++) {
        let o = array<vec3<f32>, 3>(vec3<f32>(1.0, 0.0, 1.0), vec3<f32>(2.1, 7.0, 0.45 * u.ruv), vec3<f32>(4.7, 3.0, 0.2 * u.ruv))[i];
        if (o.z > 0.0) { s += o.z * gn(p * o.x + o.y); }
    }
    return s;
}
fn sp(x0: f32, r: i32) -> f32 {
    if (u.spe <= 0.0) { return 0.0; }
    let x = clamp(x0, 0.0, 1.0) * 63.0;
    let i = i32(x);
    return mix(Q[r * 64 + i], Q[r * 64 + min(i + 1, 63)], ss(0.0, 1.0, x - f32(i)));
}
fn rilievo(g: i32, p: vec2<f32>, T: f32) -> f32 {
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
                let d = length(p - 1.6 * vec2<f32>(sin(T * 0.31 + k * 1.9), cos(T * 0.27 + k * 2.6)));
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
fn kn(t: f32) -> vec3<f32> { return vec3<f32>((2.0 + cos(3.0 * t)) * cos(2.0 * t), (2.0 + cos(3.0 * t)) * sin(2.0 * t), 1.3 * sin(3.0 * t)) * 0.42; }
fn forma(g: i32, s: f32, k: f32, r: vec4<f32>, row: i32) -> Fo {
    let te = r.x + u.Tv;
    let spin = r.z >= 1.0 - u.sca;
    let A = u.amp * r.y * select(1.0, 2.6, spin);
    let age = (k + u.fr0) / u.n;
    let z = -(k + u.fr0) * u.passo;
    let e = ss(0.0, 1.0, k + u.fr0) * ss(1.0, 0.93, age);
    let spe = u.spe * sp(abs(s - 0.5) * 2.0, row);
    let t = s * 2.0 * PI;
    var o: Fo;
    o.L = 5.0;
    switch g {
        case 0: {
            let x = (s - 0.5) * 5.6 * u.larg;
            let w = fb(vec3<f32>(x * u.fr * 0.85, te, 3.0));
            let y = A * 1.25 * w * (0.45 + 1.3 * abs(w)) + r.y * spe;
            o.p = vec3<f32>(x, y, z);
            o.a = vec4<f32>(age, abs(y), 0.0, e);
        }
        case 1: {
            let d = vec2<f32>(cos(t + PI * 0.25), sin(t + PI * 0.25));
            let w = fb(vec3<f32>(d * u.fr * 1.15, te));
            let y = A * 0.75 * w * (0.5 + abs(w));
            var v = 0.8 * u.larg * select(1.0 + y, exp(y), y < 0.0) + select(0.0, 0.35, spin) + 0.5 * spe;
            v = max(v, 0.02);
            o.p = vec3<f32>(d * v * vec2<f32>(sqrt(u.all), 1.0 / sqrt(u.all)), z);
            o.a = vec4<f32>(age, abs(w) * A, 0.0, e);
        }
        case 2: {
            let x = (s - 0.5) * 7.0 * u.larg;
            var y = 0.0;
            if (u.pro < 0.5) {
                let w = 1.0 - abs(fb(vec3<f32>(x * u.fr * 0.8, r.w * u.fr * 0.8, te * 0.4)));
                y = A * 0.95 * w * w * mix(0.18, 1.0, ss(0.02, 0.32, abs(s - 0.5)));
            } else {
                var v = vec2<f32>(x, r.w) * u.fr;
                if (u.pro > 5.5 && u.pro < 6.5) { v.y = (z + 3.0) * u.fr; }
                if (u.tor > 0.0) { v += u.tor * 0.9 * vec2<f32>(g2(v * 0.45 + 70.0, te * 0.6), g2(v * 0.45 + 90.0, te * 0.6)); }
                var h = rilievo(i32(u.pro) - 1, v, te);
                if (u.ruv > 0.0) { h += u.ruv * 0.25 * g2(v * 2.3 + 7.0, te); }
                h += u.picc * 0.55 * (h * h - 0.3);
                y = A * 0.6 * h + 0.15;
            }
            y += 0.8 * spe;
            o.p = vec3<f32>(x, y - 0.55, z);
            o.a = vec4<f32>(age, y * 0.9, 0.0, e);
        }
        case 4: {
            let la = PI * (k + s) / u.n;
            let d = vec3<f32>(sin(la) * cos(t), cos(la), sin(la) * sin(t));
            let w = fb(d * u.fr * 1.4 + vec3<f32>(0.0, te, 0.0));
            o.p = d * u.larg * 1.05 * (1.0 + A * 0.6 * w + 0.5 * spe);
            o.a = vec4<f32>(-1.0, max(w, 0.0) * A * 1.6, 0.0, 1.0);
            o.L = 6.0 * sin(la) + 0.01;
        }
        case 5: {
            let ph = k / u.n * 2.0 * PI + t * 3.0;
            let c = kn(t);
            let d = normalize(kn(t + 0.01) - c);
            let x = normalize(cross(d, vec3<f32>(0.03, 0.02, 1.0)));
            let rr = x * cos(ph) + cross(d, x) * sin(ph);
            let w = fb(c * u.fr * 1.6 + vec3<f32>(0.0, 0.0, u.T + u.Tv) + rr * 0.35);
            o.p = c + rr * u.larg * 0.24 * max(0.08, 1.0 + A * 1.5 * w + 2.0 * spe);
            o.a = vec4<f32>(-1.0, max(w, 0.0) * A * 1.7, 0.0, 1.0);
            o.L = 14.0;
        }
        default: {
            let a1 = h1(k * 3.7 + 2.0) * 2.0 * PI;
            let r1 = sqrt(h1(k * 5.3 + 9.0));
            let x = (s - 0.5) * 6.0 * u.larg;
            let tt = u.T + u.Tv;
            let j = vec3<f32>(x * u.fr * 1.2, te, k * 0.37);
            // cinque rumori uguali in posti diversi
            var q = array<vec3<f32>, 5>(vec3<f32>(x * u.fr * 0.45, tt, 9.0), vec3<f32>(x * 0.5 * u.fr, tt * 0.8, 20.0), vec3<f32>(x * 0.5 * u.fr, tt * 0.8, 40.0), j, j + vec3<f32>(0.0, 30.0, 0.0));
            var w: array<f32, 5>;
            for (var i = 0; i < 5; i++) { w[i] = fb(q[i]); }
            let b = r1 * (0.1 + 1.1 * abs(w[0]));
            let v = a1 + x * 1.1 * u.fr + tt * 0.6;
            o.p = vec3<f32>(x, cos(v) * b, sin(v) * b) + vec3<f32>(0.0, 0.45 * w[1], 0.45 * w[2]) * u.amp + A * 0.16 * vec3<f32>(0.0, w[3], w[4]) + vec3<f32>(0.0, spe * (h1(k) - 0.5), 0.0);
            o.a = vec4<f32>(-1.0, abs(w[3]) * A * 1.2, 0.0, 1.0);
        }
    }
    var q = u.tw * o.p.y;
    if (g < 3) { q = u.tw * o.p.z; }
    let m = mat2x2<f32>(cos(q), sin(q), -sin(q), cos(q));
    if (g < 3) { o.p = vec3<f32>(m * o.p.xy, o.p.z); } else { let v = m * o.p.xz; o.p = vec3<f32>(v.x, o.p.y, v.y); }
    return o;
}
@fragment fn fs_pos(v: VOut) -> Uscita {
    let i = vec2<i32>(v.pos.xy);
    let k = f32(i.y);
    let s = f32(i.x) / (u.np - 1.0);
    let row = riga(i.y);
    let r = R[row];
    var o: Fo;
    // la forma di adesso, quella di prima, la B
    let quali = vec3<i32>(i32(u.g1), i32(u.g0), i32(u.g2));
    let serve = vec3<f32>(1.0, 1.0 - u.mo, u.fus);
    for (var j = 0; j < 3; j++) {
        if (serve[j] <= 0.0) { continue; }
        let q = forma(quali[j], s, k, r, row);
        if (j == 0) { o = q; continue; }
        if (j == 1) {
            var x = o.a.x;
            if ((o.a.x < 0.0) != (q.a.x < 0.0) && u.mo < 0.5) { x = q.a.x; }
            o.p = mix(q.p, o.p, u.mo);
            o.a = vec4<f32>(x, mix(q.a.yzw, o.a.yzw, u.mo));
            o.L = mix(q.L, o.L, u.mo);
        } else {
            o.p = mix(o.p, q.p, u.fus);
            o.a = vec4<f32>(o.a.x, mix(o.a.y, q.a.y, u.fus), o.a.z, mix(o.a.w, q.a.w, u.fus));
        }
    }
    if (u.dis > 0.0) {
        let q = o.p * 7.0 + u.T * 3.0;
        o.p += u.dis * 0.16 * vec3<f32>(gn(q), gn(q + 31.0), gn(q + 67.0));
    }
    if (u.on[0].w > 0.0) {
        let w = urto(o.p) * 0.6;
        if (u.g1 < 0.5 || (u.g1 > 1.5 && u.g1 < 2.5)) { o.p.y += w; } else { o.p += normalize(o.p - vec3<f32>(u.on[0].xy, -0.6) + 1e-4) * w; }
    }
    o.a.z = h1(f32(row) + 0.5);
    return Uscita(vec4<f32>(o.p, s * o.L), o.a);
}
"#;
/// griglie rigide: ogni modulo e' chiuso, l'audio ne cambia solo misura, proporzione e colore
const SH_GRI: &str = r#"
@fragment fn fs_gri(i0: VOut) -> Uscita {
    let i = vec2<i32>(i0.pos.xy);
    let s = f32(i.x) / (u.np - 1.0);
    // modulo, linea e faccia si contano con gli interi: le divisioni con la virgola sbagliano posto
    let SL = i32(u.gx + u.gy) + 2;
    var li = i.y / SL;
    let j = f32(i.y % SL);
    var fi = 0;
    if (u.gvol > 0.5) { fi = li % 6; li = li / 6; }
    let l = f32(li);
    let fc = f32(fi);
    let h = l * 7.13 + 1.0;
    let nu = max(1.0, floor(u.gx * mix(1.0, 0.2 + 0.8 * h1(h), u.gcel) + 0.5));
    let nv = max(1.0, floor(u.gy * mix(1.0, 0.2 + 0.8 * h1(h + 1.0), u.gcel) + 0.5));
    let ve = j < u.gx + 0.5;
    let jj = select(j - u.gx - 1.0, j, ve);
    let m = select(nv, nu, ve);
    let t = min(jj / m, 1.0);
    let q = select(vec2<f32>(s, t), vec2<f32>(t, s), ve) - 0.5;
    let w8 = 0.35 + 0.65 * h1(h + 8.0);
    let D = u.gdim * exp((h1(h + 2.0) - 0.5) * 1.8 * u.gvar) * (1.0 + u.ge1 * w8);
    let pr = u.gpro * exp((h1(h + 3.0) - 0.5) * 2.6 * u.gvar + select(1.0, -1.0, h1(h + 9.0) < 0.5) * u.ge2 * w8 * 1.5);
    let z3 = vec3<f32>(D * sqrt(pr), D / sqrt(pr), D * u.gprz);
    let o0 = h1(h + 4.0);
    var o = 2.0;
    if (u.gor < 0.5) { o = select(select(2.0, 1.0, o0 < 0.76), 0.0, o0 < 0.38); }
    else if (u.gor < 1.5) { o = 0.0; }
    else if (u.gor < 2.5) { o = select(1.0, 0.0, o0 < 0.5); }
    var p: vec3<f32>;
    var L: f32;
    if (u.gvol < 0.5) {
        let v = q * z3.xy;
        if (o < 0.5) { p = vec3<f32>(v, 0.0); } else if (o < 1.5) { p = vec3<f32>(0.0, v.y, v.x); } else { p = vec3<f32>(v.x, 0.0, v.y); }
        L = select(z3.x, z3.y, ve);
    } else {
        let sg = f32(fi % 2) - 0.5;
        if (fc < 1.5) { p = vec3<f32>(q * z3.xy, sg * z3.z); } else if (fc < 3.5) { p = vec3<f32>(sg * z3.x, q.y * z3.y, q.x * z3.z); } else { p = vec3<f32>(q.x * z3.x, sg * z3.y, q.y * z3.z); }
        L = select(select(z3.x, z3.z, fc > 1.5 && fc < 3.5), select(z3.z, z3.y, fc < 3.5), ve);
    }
    let an = u.rg * (h1(h + 10.0) - 0.5) * 2.0;
    let v = mat2x2<f32>(cos(an), sin(an), -sin(an), cos(an)) * p.xz;
    p = vec3<f32>(v.x, p.y, v.y);
    var c: vec3<f32>;
    var vz = 1.0;
    if (u.gdis < 0.5) {
        c = (vec3<f32>(h1(h + 5.0), h1(h + 6.0), h1(h + 7.0)) - 0.5) * vec3<f32>(5.4, 3.4, 6.0);
        c.z = md(c.z + u.zc / u.gspa + 3.0, 6.0) - 3.0;
        vz = ss(3.0, 2.8, abs(c.z));
        c += vec3<f32>(0.25 * vec2<f32>(gn(vec3<f32>(l * 3.0, u.T * 0.3, 1.0)), gn(vec3<f32>(l * 3.0, u.T * 0.3, 5.0))), 0.0);
        c *= u.gspa;
    } else {
        let Q0 = i32(u.lato);
        c = (vec3<f32>(vec3<i32>(li % Q0, li / Q0 % Q0, li / (Q0 * Q0))) - (u.lato - 1.0) * 0.5) * 1.5 * u.gspa;
    }
    p = p * (1.0 + urto(c) * 1.1) + c;
    let bordo = select(0.0, 1.0, jj < 0.5 || abs(jj - m) < 0.1);
    return Uscita(vec4<f32>(p, s * L), vec4<f32>(-1.0, bordo, h1(l * 3.1 + 0.5), select(0.0, vz, jj <= m + 0.1)));
}
"#;
const SH_VISTA: &str = r#"
@group(0) @binding(1) var A: texture_2d<f32>;
@group(0) @binding(2) var B: texture_2d<f32>;
const NEAR = 0.05;
fn pt(i: vec2<i32>) -> vec3<f32> { return textureLoad(A, i, 0).xyz; }
// una copia della raggiera: coseno e seno del suo giro
fn giro(c: i32) -> vec2<f32> { let a = f32(c) * 6.2831853 / u.copie; return vec2<f32>(cos(a), sin(a)); }
fn vis(p: vec3<f32>, r: vec2<f32>) -> vec3<f32> {
    let e = vec3<f32>(mat2x2<f32>(r.x, r.y, -r.y, r.x) * p.xy, p.z) - vec3<f32>(u.ex, u.ey, u.ez);
    return vec3<f32>(dot(u.V[0].xyz, e), dot(u.V[1].xyz, e), dot(u.V[2].xyz, e));
}
"#;
const SH_LIN: &str = r#"
// questo giro: linee trasversali? parti nascoste?
struct G { cro: f32, nas: f32, a: f32, b: f32 };
@group(1) @binding(0) var<uniform> w: G;
fn id(l: i32, j0: i32) -> vec2<i32> {
    let N = i32(u.np);
    if (w.cro > 0.5) { return vec2<i32>(i32(f32(l) * (u.np - 1.0) / select(max(u.ncr - 1.0, 1.0), u.ncr, u.chiuso > 0.5) + 0.5), clamp(j0, 0, i32(u.n) - 1)); }
    var j = j0;
    if (u.chiuso > 0.5) { if (j < 0) { j = N - 2; } else if (j > N - 1) { j = 1; } }
    return vec2<i32>(clamp(j, 0, N - 1), l);
}
// normale della superficie tesa tra le linee vicine; le fibre si illuminano come capelli
fn nor(i: vec2<i32>, E: vec3<f32>) -> vec3<f32> {
    let t = pt(vec2<i32>(min(i.x + 1, i32(u.np) - 1), i.y)) - pt(vec2<i32>(max(i.x - 1, 0), i.y));
    if (u.fib > 0.5) { let q = normalize(t + 1e-6); return normalize(E - q * dot(E, q) + 1e-5); }
    var a = min(i.y + 1, i32(u.n) - 1);
    var b = max(i.y - 1, 0);
    if (u.pia > 0.5) {
        let gx = i32(u.gx);
        let s = gx + i32(u.gy) + 2;
        let j = i.y % s;
        if (j == gx || j == s - 1) { a = i.y; }
        if (j == 0 || j == gx + 1) { b = i.y; }
    }
    let c = cross(t, pt(vec2<i32>(i.x, a)) - pt(vec2<i32>(i.x, b)));
    let l = length(c);
    if (l < 1e-7) { return E; }
    return c / l * select(1.0, -1.0, dot(c, E) < 0.0);
}
fn sc(q: vec3<f32>) -> vec2<f32> { return q.xy / -q.z * u.F * u.resy * 0.5; }
struct LO { @builtin(position) pos: vec4<f32>, @location(0) c: vec4<f32>, @location(1) d: vec3<f32>, @location(2) t: vec2<f32> };
@vertex fn vs_lin(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> LO {
    let cro = w.cro > 0.5;
    let S = i32(select(u.np, u.n, cro)) - 1;
    let linee = i32(select(u.n, u.ncr, cro));
    let tot = i32(ii);
    let rot = giro(tot / (S * linee));
    let l = (tot / S) % linee;
    let j = tot % S;
    let e = i32(vi >> 1u);
    let sd = f32(vi & 1u) * 2.0 - 1.0;
    let i1 = id(l, j);
    let i2 = id(l, j + 1);
    let a1 = textureLoad(A, i1, 0);
    let a2 = textureLoad(A, i2, 0);
    let ie = select(i2, i1, e == 0);
    let ae = select(a2, a1, e == 0);
    let b = textureLoad(B, ie, 0);
    var q1 = vis(a1.xyz, rot);
    var q2 = vis(a2.xyz, rot);
    var o: LO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    if (q1.z > -NEAR && q2.z > -NEAR) { return o; }
    var cut = false;
    if (q1.z > -NEAR) { q1 = mix(q1, q2, (-NEAR - q1.z) / (q2.z - q1.z)); cut = e == 0; }
    else if (q2.z > -NEAR) { q2 = mix(q2, q1, (-NEAR - q2.z) / (q1.z - q2.z)); cut = e == 1; }
    let s1 = sc(q1);
    let s2 = sc(q2);
    var d = s2 - s1;
    let ln = length(d);
    // le linee spente non si disegnano
    if (ln < 1e-4 || b.w <= 0.0 && textureLoad(B, select(i1, i2, e == 0), 0).w <= 0.0) { return o; }
    d /= ln;
    var m = vec2<f32>(-d.y, d.x);
    let q = select(q2, q1, e == 0);
    var s = select(s2, s1, e == 0);
    if (!cut) {
        let v = vis(pt(id(l, select(j + 2, j - 1, e == 0))), rot);
        if (v.z < -NEAR) {
            let g = select(sc(v) - s, s - sc(v), e == 0);
            let lg = length(g);
            if (lg > 1e-3) {
                let h = vec2<f32>(-g.y, g.x) / lg + m;
                let lh = length(h);
                if (lh > 0.8) { m = h / lh / dot(h / lh, m); }
            }
        }
    }
    let D = -q.z;
    let wi = u.spess * u.px * (1.0 + u.pia * b.y * u.gbor) * mix(1.0, clamp(u.fuoco / D, 0.15, 8.0), u.prosp);
    let co = u.sfoc * u.px * 22.0 * min(abs(1.0 - u.fuoco / D), 2.5);
    var W = wi + co;
    var I = u.inte * wi / W;
    if (W < 1.0) { I *= W; W = 1.0; }
    let hw = W * 0.5 + 1.0;
    s += m * sd * hw;
    if (u.pia > 0.5 && !cut) {
        if (e == 0 && j == 0) { s -= d * wi * 0.5; }
        if (e == 1 && j == S - 1) { s += d * wi * 0.5; }
    }
    // la riga 0 della texture e' il basso della pagina
    o.pos = vec4<f32>(s.x / (u.resx * 0.5), -s.y / (u.resy * 0.5), 1.0 - NEAR / D, 1.0);
    let age = select(b.x, clamp((D - u.fuoco * 0.45) / (u.fuoco * 1.3), 0.0, 1.0), b.x < 0.0);
    let gh = w.nas > 0.5 || b.z < u.trat;
    var c = mix(u.C[0].rgb, u.C[1].rgb, ss(0.0, 0.75, age));
    if (u.pia > 0.5) {
        let v = fract(b.z * 7.31);
        let z = fract(b.z * 13.7);
        let c1 = select(select(u.C[3].rgb, u.C[2].rgb, v < 0.67), u.C[1].rgb, v < 0.34);
        c = mix(c, c1, step(fract(b.z * 29.3), u.gvc * 0.999 - 0.0005));
        c = mix(c, select(u.C[3].rgb, u.C[2].rgb, v < 0.7), ss(z * 0.75, z * 0.75 + 0.12, u.gcol - 0.03));
        if (gh) { c = mix(u.C[3].rgb, u.C[2].rgb, ss(0.3, 0.5, u.gcol)); }
    } else {
        c = mix(c, u.C[2].rgb, clamp(b.y, 0.0, 1.0) * u.cre);
        if (gh) { c = u.C[3].rgb; }
    }
    I *= b.w * exp(-u.neb * D * 0.7) * select(pow(max(1.0 - age, 0.0), u.coda), 1.0, b.x < 0.0) * select(1.0, 0.75, gh) * select(1.0, 0.6, cro) * ss(NEAR, 0.25, D);
    if (u.luc > 0.0 || u.sci > 0.0 || u.lu2 > 0.0) {
        let ro = mat2x2<f32>(rot.x, rot.y, -rot.y, rot.x);
        let Lu = vec3<f32>(u.lux, u.luy, u.luz);
        let ey = vec3<f32>(vec2<f32>(u.ex, u.ey) * ro, u.ez);
        let E0 = normalize(ey - ae.xyz);
        var En = E0;
        if (u.fib > 0.5) { En = normalize(E0 * 0.6 + vec3<f32>(Lu.xy * ro, Lu.z)); }
        let n0 = nor(ie, En);
        let nn = vec3<f32>(ro * n0.xy, n0.z);
        let E = vec3<f32>(ro * E0.xy, E0.z);
        let x = mix(8.0, 160.0, u.niti * u.niti);
        c = c * mix(1.0, 0.2 + 1.6 * max(dot(nn, Lu), 0.0), u.luc) + u.C[2].rgb * pow(max(dot(nn, normalize(Lu + E)), 0.0), x) * u.sci * 1.6;
        if (u.lu2 > 0.0) {
            let L2 = vec3<f32>(u.l2x, u.l2y, u.l2z);
            c += u.C[3].rgb * u.lu2 * (0.9 * max(dot(nn, L2), 0.0) + pow(max(dot(nn, normalize(L2 + E)), 0.0), x));
        }
    }
    let hh = h1(f32(l) * 1.7 + 3.0);
    if (u.imp > 0.0 && hh < u.imp * 1.2) {
        let z = fract(f32(j + e) / f32(S) - u.tp * (0.12 + 0.35 * h1(f32(l) + 8.0)) + hh * 9.0);
        I *= 1.0 + 7.0 * pow(z, 26.0) * u.imp;
    }
    o.c = vec4<f32>(c, I);
    o.d = vec3<f32>(sd * hw, W * 0.5, co / W);
    o.t = vec2<f32>(select(ae.w, f32(j + e) * 0.12, cro), select(0.0, 1.0, gh));
    return o;
}
@fragment fn fs_lin(i: LO) -> @location(0) vec4<f32> {
    let x = abs(i.d.x);
    var a = mix(clamp(i.d.y + 0.5 - x, 0.0, 1.0), exp(-3.5 * x * x / (i.d.y * i.d.y)) * 1.25, ss(0.0, 0.6, i.d.z));
    let p = i.t.x / u.tratl;
    let g = max(fwidth(p), 1e-4);
    if (i.t.y > 0.5) { a *= mix(ss(-g, g, 0.27 - abs(fract(p) - 0.5)), 0.5, ss(0.35, 0.9, g)); }
    return vec4<f32>(i.c.rgb * i.c.a * a, 1.0);
}
"#;
/// superficie invisibile tra linee vicine: serve a sapere cosa sta dietro
const SH_SUP: &str = r#"
@vertex fn vs_sup(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    let S = i32(u.np) - 1;
    let M = i32(u.n) - 1;
    let tot = i32(ii);
    let l = (tot / S) % M;
    let j = tot % S;
    let gx = i32(u.gx);
    if (u.pia > 0.5 && l % (gx + i32(u.gy) + 2) >= gx) { return vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    let q = vis(pt(vec2<i32>(j + i32(vi & 1u), l + i32(vi >> 1u))), giro(tot / (S * M)));
    return vec4<f32>(q.x * u.F / u.asp, -q.y * u.F, -q.z - NEAR, -q.z);
}
"#;
/// punti luminosi sui nodi
const SH_NOD: &str = r#"
struct NO { @builtin(position) pos: vec4<f32>, @location(0) c: vec3<f32>, @location(1) v: vec2<f32> };
@vertex fn vs_nod(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> NO {
    let N = i32(u.n);
    let col = i32(ceil(u.np / u.sal));
    let tot = i32(ii);
    let i = vec2<i32>(min((tot / N) % col * i32(u.sal), i32(u.np) - 1), tot % N);
    let b = textureLoad(B, i, 0);
    let q = vis(pt(i), giro(tot / (N * col)));
    let D = -q.z;
    var o: NO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    if (D < NEAR || b.w <= 0.0) { return o; }
    let g = select(b.x, clamp((D - u.fuoco * 0.45) / (u.fuoco * 1.3), 0.0, 1.0), b.x < 0.0);
    let c = mix(mix(u.C[0].rgb, u.C[1].rgb, g), u.C[2].rgb, clamp(b.y, 0.0, 1.0) * u.cre * (1.0 - u.pia));
    o.c = c * u.inte * b.w * exp(-u.neb * D * 0.7) * select(pow(max(1.0 - g, 0.0), u.coda), 1.0, b.x < 0.0);
    o.v = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let r = max(1.0, u.nodi * u.px * clamp(u.fuoco / D, 0.2, 5.0));
    o.pos = vec4<f32>(q.x * u.F / u.asp, -q.y * u.F, D - NEAR, D);
    o.pos += vec4<f32>(o.v * r / vec2<f32>(u.resx, u.resy) * D, 0.0, 0.0);
    return o;
}
@fragment fn fs_nod(i: NO) -> @location(0) vec4<f32> { return vec4<f32>(i.c * ss(1.0, 0.5, dot(i.v, i.v)), 1.0); }
"#;

const PF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
const ZF: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// le linee si sommano sul nero
const TF: wgpu::TextureFormat = F16;

fn sorgente(src: &[&str]) -> String {
    let mut s = String::from("struct U {\n");
    for c in CAMPI { s += &format!("    {c}: f32,\n"); }
    s += "    on: array<vec4<f32>, 4>,\n    C: array<vec4<f32>, 5>,\n    V: array<vec4<f32>, 3>,\n};\n@group(0) @binding(0) var<uniform> u: U;\n";
    s = s + pagina::VS + pagina::BASE;
    for x in src { s += x; }
    s
}

/// i passaggi del generatore
struct Filo {
    bgl: [wgpu::BindGroupLayout; 2],
    forme: wgpu::RenderPipeline,
    griglie: wgpu::RenderPipeline,
    sup: wgpu::RenderPipeline,
    /// senza profondita', davanti alla superficie, dietro
    lin: [wgpu::RenderPipeline; 3],
    nod: [wgpu::RenderPipeline; 2],
    /// i giri di linee: [trasversali][nascoste]
    giri: [[wgpu::BindGroup; 2]; 2],
}
impl Filo {
    fn new(device: &wgpu::Device) -> Self {
        let (v, f) = (wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT);
        let e = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let tex = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let buf = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let (uni, sto) = (buf(wgpu::BufferBindingType::Uniform), buf(wgpu::BufferBindingType::Storage { read_only: true }));
        let layout = |x: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("linee"), entries: x });
        let bgl = [layout(&[e(0, f, uni), e(1, f, sto), e(2, f, sto)]), layout(&[e(0, v | f, uni), e(1, v, tex), e(2, v, tex)])];
        let bg1 = layout(&[e(0, v, uni)]);
        let somma = Some(wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::REPLACE });
        #[cfg(test)]
        let t0 = std::time::Instant::now();
        // `prof`: come si confronta la distanza, e se la si scrive
        let pipe = |g: &[Option<&wgpu::BindGroupLayout>], src: &[&str], vs: &str, fs: Option<&str>, formati: &[wgpu::TextureFormat], prof: Option<(wgpu::CompareFunction, bool)>| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(vs), source: wgpu::ShaderSource::Wgsl(sorgente(src).into()) });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: g, ..Default::default() });
            let t: Vec<_> = formati.iter().map(|x| Some(wgpu::ColorTargetState { format: *x, blend: if prof.is_some() { somma } else { None }, write_mask: wgpu::ColorWrites::ALL })).collect();
            let p = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs.unwrap_or(vs)),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                fragment: fs.map(|fs| wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &t }),
                primitive: wgpu::PrimitiveState { topology: if prof.is_some() { wgpu::PrimitiveTopology::TriangleStrip } else { Default::default() }, ..Default::default() },
                depth_stencil: prof.map(|(c, scrive)| wgpu::DepthStencilState {
                    format: ZF,
                    depth_write_enabled: Some(scrive),
                    depth_compare: Some(c),
                    stencil: Default::default(),
                    // la superficie sta un pelo dietro alle sue linee
                    bias: if scrive { wgpu::DepthBiasState { constant: 40, slope_scale: 2.0, clamp: 0.0 } } else { Default::default() },
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
            #[cfg(test)]
            eprintln!("  {} fino a {} ms", fs.unwrap_or(vs), t0.elapsed().as_millis());
            p
        };
        use wgpu::CompareFunction::{Always, Greater, LessEqual};
        let (g0, g1, g2) = ([Some(&bgl[0])], [Some(&bgl[1])], [Some(&bgl[1]), Some(&bg1)]);
        let forme = pipe(&g0, &[SH_POS, SH_FORME], "vs_full", Some("fs_pos"), &[PF, F16], None);
        let griglie = pipe(&g0, &[SH_POS, SH_GRI], "vs_full", Some("fs_gri"), &[PF, F16], None);
        let sup = pipe(&g1, &[SH_VISTA, SH_SUP], "vs_sup", None, &[], Some((LessEqual, true)));
        let lin = [Always, LessEqual, Greater].map(|c| pipe(&g2, &[SH_VISTA, SH_LIN], "vs_lin", Some("fs_lin"), &[TF], Some((c, false))));
        let nod = [Always, LessEqual].map(|c| pipe(&g1, &[SH_VISTA, SH_NOD], "vs_nod", Some("fs_nod"), &[TF], Some((c, false))));
        let giri = std::array::from_fn(|c| std::array::from_fn(|n| {
            use wgpu::util::DeviceExt;
            let b = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("linee giro"), contents: bytemuck::cast_slice(&[c as f32, n as f32, 0.0, 0.0]), usage: wgpu::BufferUsages::UNIFORM });
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bg1, entries: &[wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() }] })
        }));
        Self { bgl, forme, griglie, sup, lin, nod, giri }
    }
}
pub fn at(view: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })
}

struct Ch {
    cat: Catena,
    /// posizioni e attributi dei punti
    pos: [Tx; 2],
    prof: Tx,
    ub: wgpu::Buffer,
    rb: wgpu::Buffer,
    qb: wgpu::Buffer,
    /// linee nate, in tondo: l'ultima e' `testa`; `nuove`: quante mandarne alla scheda
    righe: Vec<[f32; 4]>,
    storia: Vec<f32>,
    testa: usize,
    nuove: usize,
    /// quante linee nate da quando lo spettro tace (oltre MAXN: non serve leggerlo)
    muto: usize,
    dis: (u32, u32),
    out: Tx,
    /// valori mostrati: inseguono i cursori
    z: [f32; MAXP],
    /// frazione di linea che sta nascendo, tempo della forma, vita dopo la nascita, strada fatta
    fr0: f64,
    ts: f64,
    tv: f64,
    zp: f64,
    zc: f64,
    tp: f64,
    tcam: f64,
    /// giri automatici: tinta, orbita, rollio, griglie, luce
    gt: f64,
    oy: f64,
    or: f64,
    rg: f64,
    lg: f64,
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
    fn zg(&self, k: &str) -> f64 { self.z[Linee::ix(k)] as f64 }
    fn nasce(&mut self, te: f64, zp: f64, amp: f64, sca: f64, sp: &[f32; SB]) {
        self.testa = (self.testa + 1) % MAXN;
        let scoppia = self.caso.n() < sca as f32 * 0.7;
        let scarto = if scoppia { 2.0 } else { self.caso.n() * 0.999 };
        self.righe[self.testa] = [te as f32, amp as f32, scarto, zp as f32];
        self.storia[self.testa * SB..][..SB].copy_from_slice(sp);
        self.muto = if sp.iter().any(|x| *x != 0.0) { 0 } else { self.muto + 1 };
        self.nuove = (self.nuove + 1).min(MAXN);
    }
    fn semina(&mut self, p: &Linee) {
        self.z = p.v;
        self.ts = self.caso.n() as f64 * 200.0;
        self.tv = 0.0;
        self.colpi.onde.clear();
        self.cat.memoria = false;
        let d = p.g("evo") as f64 / (p.g("vel") as f64).max(4.0);
        for k in (1..=MAXN).rev() { self.nasce(self.ts - k as f64 * d, self.zp - k as f64 * p.g("passo") as f64, 1.0, 0.0, &[0.0; SB]); }
        self.muto = MAXN + 1;
    }
    /// da e verso le griglie niente metamorfosi: si spengono e si riaccendono intere
    fn stacco(&self) -> bool { self.fda != self.fa && (self.fda == GRI || self.fa == GRI) && self.fm < 1.0 }
    fn att(&self) -> f32 { if self.stacco() && self.fm < 0.5 { self.fda } else { self.fa } }
    fn velo(&self) -> f64 { if self.stacco() { (2.0 * self.fm as f64 - 1.0).abs() } else { 1.0 } }
}

/// la camera: destra, su, indietro; posto; apertura
pub struct Camera {
    pub v: [[f64; 3]; 3],
    pub eye: [f64; 3],
    pub f: f64,
}
pub fn camera([y, p, r]: [f64; 3], dist: f64, fov: f64, asp: f64, scossa: [f64; 3]) -> Camera {
    let of = [y.sin() * p.cos(), p.sin(), y.cos() * p.cos()];
    let a = [y.cos(), 0.0, -y.sin()];
    let u = [of[1] * a[2] - of[2] * a[1], of[2] * a[0] - of[0] * a[2], of[0] * a[1] - of[1] * a[0]];
    let (s, c) = r.sin_cos();
    let v = [std::array::from_fn(|i| a[i] * c + u[i] * s), std::array::from_fn(|i| u[i] * c - a[i] * s), of];
    Camera { v, eye: std::array::from_fn(|i| of[i] * dist + scossa[i]), f: (asp * 0.8).min(1.0) / (fov / 2.0).tan() }
}
impl Camera {
    /// luce agganciata alla camera, in gradi: 0 = da chi guarda, 180 = controluce
    pub fn luce(&self, az: f64, el: f64) -> [f64; 3] {
        let ((sa, ca), (se, ce)) = (az.to_radians().sin_cos(), el.to_radians().sin_cos());
        std::array::from_fn(|i| self.v[0][i] * sa * ce + self.v[1][i] * se + self.v[2][i] * ca * ce)
    }
}

pub struct Gpu {
    kit: Option<(Kit, Filo)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Filo)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
    fasce: pagina::Spettro,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader linee".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &catena::passi_linee()), Filo::new(&dev))); });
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Linee, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, filo)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let posti = |righe: usize| [mk(device, MAXPT, righe as u32, PF), mk(device, MAXPT, righe as u32, F16)];
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("linee"), size: size as u64 * 4, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let sto = wgpu::BufferUsages::STORAGE;
            let mut c = Ch {
                cat: Default::default(), pos: posti(MAXN), prof: mk(device, dis.0, dis.1, ZF),
                ub: buf(NU, wgpu::BufferUsages::UNIFORM), rb: buf(MAXN * 4, sto), qb: buf(MAXN * SB, sto),
                righe: vec![[0.0; 4]; MAXN], storia: vec![0.0; MAXN * SB], testa: 0, nuove: 0, muto: 0, dis, out: mk(device, dis.0, dis.1, OUTF), z: p.v,
                fr0: 0.0, ts: 0.0, tv: 0.0, zp: 0.0, zc: 0.0, tp: 0.0, tcam: 0.0, gt: 0.0, oy: 0.0, or: 0.0, rg: 0.0, lg: 0.0, fa: p.g("forma"), fda: p.g("forma"), fm: 1.0,
                colpi: Default::default(), tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd,
                caso: Caso::new(0x5D3A_91E7 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            };
            c.tcam = c.caso.n() as f64 * 90.0;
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
            for k in ["yaw", "pit", "rol", "dist", "fuoco"] { let i = Linee::ix(k); c.z[i] = p.v[i]; }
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
        let (v, evo, passo) = (c.zg("vel") * (1.0 + mm("vel") * 2.5), c.zg("evo"), c.zg("passo"));
        c.ts += evo * s * (1.0 + mm("vel") * 0.8);
        c.tv += evo * c.zg("vivo") * s;
        c.tp += s * (1.0 + mm("vel"));
        c.zc += v * passo * s;
        // le linee nascono davanti e arretrano, ognuna con lo spettro del suo istante
        let (_, sp) = self.fasce.fasce(&self.spettro, m[SPE]);
        c.fr0 += v * s;
        let nate = c.fr0.floor();
        c.fr0 -= nate;
        for i in (0..nate as usize).rev() {
            c.zp += passo;
            c.nasce(c.ts - i as f64 * evo / v.max(1.0), c.zp, 1.0 + mm("amp") * 1.5, mm("sca"), &sp);
        }
        c.gt = (c.gt + p.g("giro") as f64 * s) % 360.0;
        c.oy = (c.oy + (c.zg("orb") + mm("rot") * 90.0) * s) % 360.0;
        c.or = (c.or + c.zg("gir") * s) % 360.0;
        c.tcam += s;
        c.rg += c.zg("grot").to_radians() * s;
        c.lg = (c.lg + c.zg("lor") * s) % 360.0;
        c.colpi.passa(s as f32, 3.5);
        // alla scheda vanno solo le linee appena nate
        for (a, b) in [(c.testa + 1 - c.nuove.min(c.testa + 1), c.testa + 1), (MAXN + c.testa + 1 - c.nuove.max(c.testa + 1), MAXN)] {
            if a < b {
                queue.write_buffer(&c.rb, a as u64 * 16, bytemuck::cast_slice(&c.righe[a..b]));
                queue.write_buffer(&c.qb, (a * SB) as u64 * 4, bytemuck::cast_slice(&c.storia[a * SB..b * SB]));
            }
        }
        c.nuove = 0;

        // --- quante linee ---
        let (att, stacco, velo) = (c.att(), c.stacco(), c.velo());
        let gri = att == GRI;
        let (gx, gy, facce) = (p.g("gx") as usize, p.g("gy") as usize, if p.g("gvol") > 0.0 { 6 } else { 1 });
        let ng = (p.g("gq") as usize).min(MAXR / (gx + gy + 2) / facce).max(1);
        let (n, np) = if gri { (ng * (gx + gy + 2) * facce, 8) } else { ((c.zg("n").round() as usize).max(2), p.g("punti") as usize) };
        if n > c.pos[0].h as usize { c.pos = posti(MAXR); }
        let ncr = if gri || att == FIB { 0 } else { c.zg("cro").round() as usize };
        let nasc = if att == FIB { 0 } else { p.g("nasc") as usize };
        let copie = p.g("copie") as usize;
        let sal = if gri { np - 1 } else { ((np as f64 / 40.0).round() as usize).max(1) };
        let fus = if gri || p.g("formaB") == GRI { 0.0 } else { (c.zg("fus") + mm("fus")).min(1.0) };
        let tonda = |f: f32| f == 1.0 || f == 5.0;
        let chiuso = tonda(att) && (c.fm >= 1.0 || stacco) && !(c.zg("fus") + mm("fus") > 0.0 && !tonda(p.g("formaB")));

        // --- vista e luci ---
        let vaga = c.zg("vaga");
        let q = mm("scossa") * 0.06;
        let mut scossa: [f64; 3] = std::array::from_fn(|_| (c.caso.n() as f64 - 0.5) * q);
        if att < GRI { scossa[2] -= c.zg("mira") * c.zg("n") * passo; }
        let asp = dis.0 as f64 / dis.1 as f64;
        let ang = [
            c.zg("yaw") + c.oy + vaga * (38.0 * (c.tcam * 0.23).sin() + 14.0 * (c.tcam * 0.61 + 1.0).sin()),
            (c.zg("pit") + vaga * 20.0 * (c.tcam * 0.19 + 2.0).sin()).clamp(-89.0, 89.0),
            c.zg("rol") + c.or + vaga * 9.0 * (c.tcam * 0.13 + 4.0).sin(),
        ];
        let cam = camera(ang.map(f64::to_radians), c.zg("dist") * (1.0 - (mm("zoom") * 0.38).min(0.75)), c.zg("fov").to_radians(), asp, scossa);
        let l = cam.luce(c.zg("laz") + c.lg + mm("luce") * 80.0, c.zg("lel"));
        let l2 = cam.luce(c.zg("az2") + c.lg, 25.0);

        // --- numeri ---
        let col = c.tinte.mix((p.g("mix") as f64 + mm("mix")).min(1.0) as f32);
        let si = |b: bool| if b { 1.0 } else { 0.0 };
        let val = |k: &str| -> f64 {
            match k {
                "head" => c.testa as f64,
                "fr0" => c.fr0,
                "n" => n as f64,
                "np" => np as f64,
                "g0" => c.fda as f64, "g1" => att as f64, "g2" => p.g("formaB") as f64,
                "mo" => { let x = c.fm as f64; if stacco { 1.0 } else { x * x * (3.0 - 2.0 * x) } }
                "fus" => fus,
                "amp" => c.zg(k) + mm(k) * 0.35,
                "tw" => c.zg(k) + mm(k) * 0.8,
                "dis" => c.zg(k) + mm(k) * 0.9,
                "T" => c.ts, "Tv" => c.tv,
                "spe" => si(c.muto <= MAXN && ["dbass", "dmid", "dhigh", "dkick"].iter().any(|k| p.g(k) as usize == SPE)),
                "zc" => c.zc,
                // lato del reticolo ordinato
                "lato" => ((ng as f64).cbrt() - 0.001).ceil(),
                "gdim" => c.zg(k) * velo.max(0.02),
                "ge1" => mm("gdim") + mm("amp") * 0.8,
                "ge2" => mm("gpro") + mm("spe") * 0.7,
                "rg" => c.rg,
                "ex" => cam.eye[0], "ey" => cam.eye[1], "ez" => cam.eye[2],
                "F" => cam.f, "asp" => asp,
                "resx" => dis.0 as f64, "resy" => dis.1 as f64,
                "px" => dis.0.min(dis.1) as f64 / 1080.0,
                "chiuso" => si(chiuso),
                "copie" => copie as f64,
                "ncr" => ncr as f64,
                "sal" => sal as f64,
                "spess" => c.zg(k) * (1.0 + mm(k) * 3.0),
                "cre" | "imp" | "luc" => (c.zg(k) + mm(k)).min(1.0),
                "inte" => c.zg(k) * (1.0 + mm(k) * 1.5) * velo,
                "gcol" => mm("gcol") + mm("sca") * 0.8,
                "tp" => c.tp,
                "pia" => si(gri),
                "fib" => si(att == FIB),
                "sci" => c.zg(k) + mm(k) * 2.5,
                "lu2" => c.zg(k) + mm(k) * 1.5,
                "lux" => l[0], "luy" => l[1], "luz" => l[2],
                "l2x" => l2[0], "l2y" => l2[1], "l2z" => l2[2],
                "z0" | "z1" | "z2" | "z3" => 0.0,
                k => c.zg(k),
            }
        };
        let mut u: Vec<f32> = CAMPI.iter().map(|k| val(k) as f32).collect();
        // qui le onde nascono in uno spazio piu' stretto che nelle altre pagine
        u.extend(c.colpi.ultime().map(|o| [o[0] / 1.2, o[1] * 0.5, o[2], o[3]]).as_flattened());
        u.extend_from_slice(&col[..20]);
        for a in cam.v { u.extend([a[0], a[1], a[2], 0.0].map(|x| x as f32)); }
        debug_assert_eq!(u.len(), NU);
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&u));

        // --- disegno ---
        let ts = c.cat.tela(device, dis, TF);
        let b = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let bg = |k: usize, e: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &filo.bgl[k], entries: e });
        {
            let bg = bg(0, &[b(0, c.ub.as_entire_binding()), b(1, c.rb.as_entire_binding()), b(2, c.qb.as_entire_binding())]);
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("linee posizioni"), color_attachments: &[at(&c.pos[0].view), at(&c.pos[1].view)], ..Default::default() });
            r.set_viewport(0.0, 0.0, np as f32, n as f32, 0.0, 1.0);
            r.set_pipeline(if gri { &filo.griglie } else { &filo.forme });
            r.set_bind_group(0, &bg, &[]);
            r.draw(0..3, 0..1);
        }
        let bg = bg(1, &[b(0, c.ub.as_entire_binding()), b(1, wgpu::BindingResource::TextureView(&c.pos[0].view)), b(2, wgpu::BindingResource::TextureView(&c.pos[1].view))]);
        let prof = |load| Some(wgpu::RenderPassDepthStencilAttachment { view: &c.prof.view, depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }), stencil_ops: None });
        if nasc > 0 {
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("linee superficie"), color_attachments: &[], depth_stencil_attachment: prof(wgpu::LoadOp::Clear(1.0)), ..Default::default() });
            r.set_pipeline(&filo.sup);
            r.set_bind_group(0, &bg, &[]);
            r.draw(0..4, 0..((n - 1) * (np - 1) * copie) as u32);
        }
        {
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("linee"), color_attachments: &[at(&ts)], depth_stencil_attachment: prof(if nasc > 0 { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(1.0) }), ..Default::default() });
            r.set_bind_group(0, &bg, &[]);
            for nas in 0..if nasc == 1 { 2 } else { 1 } {
                r.set_pipeline(&filo.lin[if nasc == 0 { 0 } else { 1 + nas }]);
                r.set_bind_group(1, &filo.giri[0][nas], &[]);
                r.draw(0..4, 0..(n * (np - 1) * copie) as u32);
                if ncr > 0 {
                    r.set_bind_group(1, &filo.giri[1][nas], &[]);
                    r.draw(0..4, 0..(ncr * (n - 1) * copie) as u32);
                }
            }
            if c.zg("nodi") > 0.05 {
                r.set_pipeline(&filo.nod[nasc.min(1)]);
                r.draw(0..4, 0..(n * np.div_ceil(sal) * copie) as u32);
            }
        }

        let d = Dati { dis, reale: reale as f32, tcam: c.tcam as f32, giro: c.gt as f32, caso: c.caso.n(), fuoco: None, fondo: std::array::from_fn(|i| col[16 + i]), ginocchio: 0.6, bianchi: [0.0, 0.0, 0.0, 1.0], linee: true };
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
        let mut p = Linee::default();
        assert_eq!((p.g("n"), p.g("speed"), p.g("passo"), p.g("bag"), p.g("onb"), p.g("onm")), (110.0, 0.9, 0.045, 0.2, 0.0, 0.0));
        p.apply(&json!({ "forma": 9, "pit": 100, "taglio": true, "onda": true, "dritta": true, "blu": 6, "col": ["#ff0000", "x", "#010203", "", "#040506"] }));
        assert_eq!((p.g("forma"), p.g("pit"), p.cmd, p.g("onb"), p.g("onm")), (6.0, 89.0, [1, 1, 1, 0], 1.0, 0.0));
        let mut q = Linee::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col, q.colb), (p.v, p.col, p.colb));
        for (k, i) in [("dbass", "amp"), ("dmid", "spe"), ("dhigh", "imp"), ("dkick", "zoom")] { assert_eq!(TARGETS[q.g(k) as usize], i); }
        assert_eq!((TARGETS[SPE], TARGETS[ONDA]), ("spe", "onda"));
    }

    #[test]
    fn camera_e_luce() {
        let c = camera([0.3, 0.5, 0.2], 2.6, 50f64.to_radians(), 16.0 / 9.0, [0.0; 3]);
        for a in 0..3 { for b in 0..3 { let d: f64 = (0..3).map(|i| c.v[a][i] * c.v[b][i]).sum(); assert!((d - if a == b { 1.0 } else { 0.0 }).abs() < 1e-9); } }
        // da chi guarda: la luce viene da dove sta la camera
        let l = c.luce(0.0, 0.0);
        assert!((0..3).all(|i| (l[i] * 2.6 - c.eye[i]).abs() < 1e-9));
    }

    #[test]
    fn shader_validi() {
        for (n, s) in [("forme", sorgente(&[SH_POS, SH_FORME])), ("griglie", sorgente(&[SH_POS, SH_GRI])), ("lin", sorgente(&[SH_VISTA, SH_LIN])), ("sup", sorgente(&[SH_VISTA, SH_SUP])), ("nod", sorgente(&[SH_VISTA, SH_NOD]))] {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
        assert_eq!(CAMPI.len() % 4, 0);
    }
}

/// misure e foto sulla scheda vera, senza finestra: `cargo test --release misura_linee -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use std::time::Instant;

    fn giro(g: &mut Gpu, dev: &wgpu::Device, q: &wgpu::Queue, p: &Linee, ear: &[f32; 4], t: f32, res: (u32, u32)) {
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
    fn misura_linee() {
        let (dev, q, mut g) = banco();
        let casi: Value = serde_json::from_str(&std::fs::read_to_string("../scratch/linee/misure.json").unwrap()).unwrap();
        for (name, v) in casi.as_object().unwrap() {
            if std::env::var("LINEE_SOLO").is_ok_and(|x| !x.split(',').any(|y| y == name)) { continue; }
            let mut p = Linee::default();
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
            eprintln!("linee {name:22} 3840x2160  {best:6.2} ms");
        }
    }

    /// foto grezze RGBA in LINEE_FOTO dai casi di casi.json, con gli stessi numeri della pagina
    #[test]
    #[ignore]
    fn foto_linee() {
        let dir = std::path::PathBuf::from(std::env::var("LINEE_FOTO").unwrap());
        let casi: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("casi.json")).unwrap()).unwrap();
        let (dev, q, mut g) = banco();
        let (w, h) = if std::env::var("LINEE_4K").is_ok() { (3840u32, 2160u32) } else { (1280, 720) };
        for (name, v) in casi.as_object().unwrap() {
            let mut p = Linee::default();
            p.apply(v);
            let ear = [v["_ear"].as_f64().unwrap_or(0.0) as f32; 4];
            g.spettro = v["_ear"].is_number().then(|| std::array::from_fn(|i| 0.5 + 0.5 * (i as f32 * 0.4).sin()));
            g.fasce = Default::default();
            g.chans.clear();
            giro(&mut g, &dev, &q, &p, &[0.0; 4], 0.0, (w, h));
            let c = g.chans.get_mut(&0).unwrap();
            (c.ts, c.tv, c.tcam, c.zp, c.zc, c.tp, c.fr0, c.testa, c.rg) = (31.7, 0.0, 22.5, 0.0, 0.0, 0.0, 0.5037, 0, v["_rg"].as_f64().unwrap_or(0.0));
            c.caso = Caso::fermo();
            c.colpi.pk = 1.0;
            // la memoria delle nascite, uguale a quella della pagina
            let d = p.g("evo") as f64 / (p.g("vel") as f64).max(4.0);
            for k in 0..MAXN {
                let x = k as f64;
                c.righe[(MAXN - k) % MAXN] = [(31.7 - x * d) as f32, 1.0, (x * 0.618034).fract() as f32, (-x * p.g("passo") as f64) as f32];
            }
            c.nuove = MAXN;
            if v["_ear"].is_number() {
                for (i, x) in c.storia.iter_mut().enumerate() { *x = 0.5 + 0.5 * (i as f32 * 0.3).sin(); }
                c.muto = 0;
            }
            if let Some(x) = v["_da"].as_f64() { (c.fda, c.fm) = (x as f32, 0.0); }
            if v["_onde"] == true { c.colpi.onde = vec![[0.36, -1.0, 0.1, 0.8], [-1.08, 1.2, 0.0, 1.0]]; }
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
