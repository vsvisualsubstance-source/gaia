//! Tessuto Rette (28/12/2026): la pagina "Tessuto Rette" della Regia web v56 (blocco tesdata, tes_rette) portata
//! nel motore come generatore "rette". Segmenti di retta in 3D: rete di punti, struttura laser, rettangoli
//! annidati, griglie, cubi, tunnel, fasci. E' la sorella di linee.rs: stessa camera, stessa luce, stessa
//! catena finale.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "rette" in ch.set). L'audio viene dalle bande del
//! motore (niente snare) e parte a zero. Non ci sono trascinamento, SVG e "comandi a colpi".
//!
//! Come funziona: un passaggio scrive in una texture 12 punti per ogni segmento (una riga a testa), un altro
//! disegna i pezzi. Da una forma all'altra niente metamorfosi: una si chiude e l'altra si apre. Lo spettro
//! per modulo e' quello di adesso (la pagina lo aggiorna solo quando nasce una cornice del tunnel).

use crate::catena::{self, Catena, Colpi, Dati, F16, OUTF};
use crate::linee::{at, camera};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 105] = [
    // Forma
    n("forma", 0.0, 0.0, 6.0), f("morf", 1.0, 0.0, 10.0), f("gdim", 1.0, 0.1, 4.0), f("gpro", 1.0, 0.1, 8.0), f("gspa", 1.0, 0.2, 3.0), n("copie", 1.0, 1.0, 8.0),
    // Punti e laser
    n("pn", 52.0, 3.0, 120.0), f("coll", 1.05, 0.1, 4.0), f("dens", 1.0, 0.0, 1.0), f("sfum", 1.0, 0.0, 1.0), f("vol", 0.3, 0.0, 2.0), f("nodi", 34.0, 0.0, 80.0),
    f("pvar", 0.7, 0.0, 1.0), f("ext", 0.0, 0.0, 6.0), f("exts", 0.3, 0.05, 1.0), f("trv", 0.0, 0.0, 1.5),
    // Rettangoli, griglie e cubi
    n("gq", 30.0, 1.0, 125.0), n("seme", 0.0, 0.0, 99.0), n("ann", 1.0, 1.0, 24.0), f("annp", 0.8, 0.2, 0.98), f("annr", 0.0, -45.0, 45.0), f("annz", 0.0, -1.0, 1.0),
    n("con", 1.0, 0.0, 1.0), f("gprz", 1.0, 0.05, 4.0), n("gx", 8.0, 1.0, 40.0), n("gy", 6.0, 1.0, 40.0), f("gcel", 0.0, 0.0, 1.0), n("gvol", 0.0, 0.0, 1.0),
    f("gvar", 0.5, 0.0, 1.0), n("gor", 0.0, 0.0, 3.0), n("gdis", 0.0, 0.0, 1.0), f("grot", 0.0, 0.0, 90.0), f("gbor", 0.6, 0.0, 4.0), f("vert", 0.0, 0.0, 30.0),
    // Tunnel e fasci
    n("n", 60.0, 4.0, 400.0), f("passo", 0.2, 0.01, 1.0), f("tunr", 0.0, -20.0, 20.0), f("tunc", 0.3, 0.0, 2.0), n("rf", 60.0, 2.0, 200.0), f("fap", 1.0, 0.05, 2.0),
    // Linee
    f("spess", 1.8, 0.3, 20.0), f("prosp", 0.3, 0.0, 1.0), n("nasc", 0.0, 0.0, 2.0), f("trat", 0.0, 0.0, 1.0), f("tratl", 0.05, 0.01, 0.5), f("imp", 0.0, 0.0, 1.0),
    f("gvc", 0.0, 0.0, 1.0),
    // Luce
    f("luc", 0.0, 0.0, 1.0), f("laz", 40.0, -180.0, 180.0), f("lel", 35.0, -20.0, 89.0), f("lor", 0.0, -60.0, 60.0), f("sci", 0.0, 0.0, 4.0), f("niti", 0.5, 0.0, 1.0),
    f("lu2", 0.0, 0.0, 3.0), f("az2", -120.0, -180.0, 180.0),
    // Movimento
    f("evo", 0.5, 0.0, 3.0), f("vel", 6.0, 0.0, 60.0),
    // Camera
    f("yaw", 0.0, -180.0, 180.0), f("pit", 0.0, -89.0, 89.0), f("rol", 0.0, -180.0, 180.0), f("dist", 2.6, 0.2, 12.0), f("fov", 50.0, 15.0, 120.0), f("mira", 0.0, 0.0, 1.0),
    f("orb", 0.0, -60.0, 60.0), f("gir", 0.0, -60.0, 60.0), f("vaga", 0.1, 0.0, 1.0), f("fuoco", 2.6, 0.2, 12.0), f("sfoc", 0.05, 0.0, 2.0),
    // RGB e mosh
    f("sep", 0.0, 0.0, 60.0), f("sepa", 0.0, -180.0, 180.0), f("sepv", 0.7, 0.0, 2.0), n("onm", 0.0, 0.0, 1.0), f("mos", 0.0, 0.0, 1.0), f("mosb", 16.0, 4.0, 96.0),
    // Blur
    n("onb", 0.0, 0.0, 1.0), n("blut", 0.0, 0.0, 2.0), f("blu", 0.0, 0.0, 60.0), f("blua", 0.0, -180.0, 180.0), f("sfu", 1.0, 0.0, 1.0),
    // Scia e bagliore
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 0.985, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.2, 0.0, 2.0), f("nucleo", 0.15, 0.0, 1.0), f("inte", 1.0, 0.1, 3.0),
    f("neb", 0.1, 0.0, 2.0),
    // Colore
    n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0), f("sat", 1.0, 0.0, 2.0), f("contr", 1.0, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5),
    f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0),
    // Palette, velocita' generale
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("speed", 0.9, 0.0, 3.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 29.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 4.0, 0.0, 29.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 14.0, 0.0, 29.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 5.0, 0.0, 29.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 30] = [
    "", "gdim", "gpro", "gcol", "spe", "nod", "coll", "ext", "ann", "gro", "vel", "onda", "spess", "inte", "imp", "zoom", "rot", "scossa", "bag", "scia", "tinta", "inv", "mix", "sep", "mos", "blu", "luce", "luc", "sci", "lu2",
];
pub const SPE: usize = 4;
const ONDA: usize = 11;
fn ti(k: &str) -> usize { TARGETS.iter().position(|t| *t == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// vicino, lontano, accento, secondo accento, fondo
    const COL_A: &'static [&'static str] = &["#f2f2f4", "#8c8c96", "#ffffff", "#b01420", "#000000"];
    const COL_B: &'static [&'static str] = &["#46f0e2", "#14807e", "#a8fff4", "#c00c18", "#000000"];
    const CMD: &'static [&'static str] = &["taglio", "onda", "dritta"];
    fn dopo(o: &Map<String, Value>, v: &mut [f32]) { catena::spunte::<Self>(o, v, ti("blu"), ti("mos")); }
}
pub type Rette = Pag<D>;

/// cornici del tunnel nate (in tondo), fasce dello spettro, punti per segmento, segmenti
const MAXN: usize = 1024;
const SB: usize = 64;
const NP: usize = 12;
const MAXR: usize = 8192;
const LASER: usize = 1;
const TUNNEL: usize = 5;

/// numeri dello shader, uno per nome; poi quattro onde d'urto, cinque colori, tre assi della camera
const CAMPI: [&str; 84] = [
    "head", "fr0", "n", "g", "ve", "T", "aspm", "gdim", "gpro", "gspa", "pn", "coll", "dens", "sfum", "vol", "ext", "exts", "trv", // punti e laser
    "gq", "ann", "annp", "annr", "annz", "con", "gprz", "gx", "gy", "gcel", "gvol", "gvar", "gor", "gdis", "gbor", "rg", "seme", // moduli
    "passo", "tunr", "tunc", "rf", "fap", "spe", // tunnel e fasci
    "ex", "ey", "ez", "F", "asp", "resx", "resy", "px", "copie", // camera
    "spess", "prosp", "fuoco", "sfoc", "neb", "trat", "tratl", "imp", "inte", "tp", "pia", "gvc", "gcol", "rete", "nodi", "pvar", // linee e punti
    "luc", "sci", "niti", "lu2", "lux", "luy", "luz", "l2x", "l2y", "l2z", "z0", "z1", "z2", "z3", "z4", "z5", "z6", "z7", // luce
];
const NU: usize = CAMPI.len() + (4 + 5 + 3) * 4;

/// posizioni: una riga di texture per segmento, NP colonne. Attributi: colore (-1 = dalla distanza, 0, 1),
/// spessore, casuale del modulo (+4 = faccia piena con la riga dopo), visibilita'.
/// R = misura di ogni cornice alla nascita, Q = spettro di adesso. Gli indici si contano con gli interi:
/// le divisioni con la virgola sbagliano posto
const SH_POS: &str = r#"
@group(0) @binding(1) var<storage, read> R: array<f32>;
@group(0) @binding(2) var<storage, read> Q: array<f32>;
const PI = 3.14159265;
fn banda(h: f32) -> f32 { return u.spe * Q[i32(h * 52.0)]; }
fn urto(p: vec3<f32>) -> f32 {
    var s = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = u.on[i];
        if (o.w > 0.0) {
            let q = (length(p - vec3<f32>(o.xy, 0.0)) - o.z * 3.4) * 2.4;
            s += o.w * exp(-q * q - o.z * 1.3) * ss(0.0, 0.12, o.z);
        }
    }
    return s;
}
// punti che vanno dritti e rimbalzano ai bordi
fn nodo(i: f32) -> vec3<f32> {
    let h = vec3<f32>(h1(i * 3.1 + 1.0), h1(i * 5.7 + 2.0), h1(i * 9.3 + 3.0));
    var v = vec3<f32>(h1(i * 1.7 + 0.5), h1(i * 2.3 + 0.7), h1(i * 4.1 + 0.9)) - 0.5;
    v += sign(v) * 0.12;
    let p = (abs(fract(h + v * u.T * 0.11) * 2.0 - 1.0) * 2.0 - 1.0) * vec3<f32>(1.08 * u.aspm, 1.08, u.vol) * u.gspa;
    let w = urto(p);
    if (w <= 0.0) { return p; }
    return p + normalize(p - vec3<f32>(u.on[0].xy, 0.0) + 1e-4) * w * 0.35;
}
fn ru(a: f32) -> mat2x2<f32> { let c = cos(a); let s = sin(a); return mat2x2<f32>(c, s, -s, c); }
fn xz(p: vec3<f32>, m: mat2x2<f32>) -> vec3<f32> { let v = m * p.xz; return vec3<f32>(v.x, p.y, v.y); }
fn xy(p: vec3<f32>, m: mat2x2<f32>) -> vec3<f32> { return vec3<f32>(m * p.xy, p.z); }
struct Mo { c: vec3<f32>, d: vec3<f32>, o: f32, h: f32, r: mat3x3<f32> };
// modulo rigido: l'audio ne cambia solo misura, proporzione e colore
fn modulo(li: i32) -> Mo {
    var m: Mo;
    let l = f32(li);
    let h = l * 7.13 + 1.0 + u.seme * 3.71;
    m.h = h;
    var D = u.gdim * u.ve * exp((h1(h + 2.0) - 0.5) * 1.8 * u.gvar) * (1.0 + banda(h1(h + 11.0)) * 0.9);
    let pr = u.gpro * exp((h1(h + 3.0) - 0.5) * 2.2 * u.gvar);
    let o = h1(h + 4.0);
    m.o = 2.0;
    if (u.gor < 0.5) { m.o = select(select(2.0, 1.0, o < 0.76), 0.0, o < 0.38); }
    else if (u.gor < 1.5) { m.o = 0.0; }
    else if (u.gor < 2.5) { m.o = select(1.0, 0.0, o < 0.5); }
    if (u.gq < 1.5) { m.c = vec3<f32>(0.0); }
    else if (u.gdis < 0.5) {
        m.c = (vec3<f32>(h1(h + 5.0), h1(h + 6.0), h1(h + 7.0)) - 0.5) * vec3<f32>(5.4, 3.4, 5.4);
        m.c += 0.3 * sin(u.T * 0.35 * vec3<f32>(1.0, 0.8, 0.6) + 6.28 * vec3<f32>(h1(h + 12.0), h1(h + 13.0), h1(h + 14.0)));
        m.c *= u.gspa;
    } else {
        let q = i32(ceil(pow(u.gq, 1.0 / 3.0) - 0.001));
        m.c = (vec3<f32>(vec3<i32>(li % q, li / q % q, li / (q * q))) - f32(q - 1) * 0.5) * 1.5 * u.gspa;
    }
    D *= 1.0 + urto(m.c) * 1.1;
    m.d = vec3<f32>(D * sqrt(pr), D / sqrt(pr), D * u.gprz);
    let an = u.rg * select(1.0, -1.0, h1(h + 10.0) < 0.5) * (0.4 + 0.6 * h1(h + 15.0));
    let t = select(0.0, 1.0, u.g > 3.5 && u.gor < 0.5);
    let a = ru(an + t * 6.28 * h1(h + 16.0));
    let b = ru(an * 0.6 * t + t * 3.0 * h1(h + 17.0));
    m.r = mat3x3<f32>(a[0].x, 0.0, a[0].y, 0.0, 1.0, 0.0, a[1].x, 0.0, a[1].y) * mat3x3<f32>(1.0, 0.0, 0.0, 0.0, b[0].x, b[0].y, 0.0, b[1].x, b[1].y);
    return m;
}
fn volta(p: vec3<f32>, o: f32) -> vec3<f32> { if (o < 0.5) { return p; } if (o < 1.5) { return p.zyx; } return p.xzy; }
fn lato(e: i32, s: f32) -> vec2<f32> { switch e { case 0: { return vec2<f32>(s, 0.0); } case 1: { return vec2<f32>(s, 1.0); } case 2: { return vec2<f32>(0.0, s); } default: { return vec2<f32>(1.0, s); } } }
// tunnel: ogni cornice conserva la misura che aveva alla nascita
fn corn(k: i32, q: vec2<f32>) -> vec3<f32> {
    let kf = f32(k) + u.fr0;
    let z = -kf * u.passo;
    let D = u.gdim * R[(i32(u.head) - k) & 1023] * u.ve;
    let v = ru(u.tunr * kf + sin(u.T * 0.2) * u.tunr * 4.0) * ((q - 0.5) * D * vec2<f32>(sqrt(u.gpro), 1.0 / sqrt(u.gpro)));
    return vec3<f32>(v + u.tunc * vec2<f32>(sin(z * 0.55 + u.T * 0.5) - sin(u.T * 0.5), 0.6 * (cos(z * 0.43 + u.T * 0.37) - cos(u.T * 0.37))), z);
}
struct Uscita { @location(0) p: vec4<f32>, @location(1) a: vec4<f32> };
struct Se { p: vec3<f32>, L: f32, a: vec4<f32>, id: f32, su: f32 };
"#;
/// una funzione per famiglia: cosi' lo shader si prepara in fretta
const SH_FORME: &str = r#"
fn punti(k: i32, s: f32) -> Se {
    var o: Se;
    o.L = 1.0;
    let laser = u.g > 0.5;
    let du = select(1, 2, laser);
    let pn = i32(u.pn);
    let P = pn * (pn - 1) / 2 * du;
    if (k < P) {
        let q = k / du;
        var i = i32(floor((1.0 + sqrt(1.0 + 8.0 * f32(q))) * 0.5));
        if (i * (i - 1) / 2 > q) { i -= 1; }
        if ((i + 1) * i / 2 <= q) { i += 1; }
        let j = q - i * (i - 1) / 2;
        o.id = f32(i) * 31.7 + f32(j) * 3.3;
        let A = nodo(f32(i));
        let B = nodo(f32(j));
        let l = length(B - A);
        let d = (B - A) / max(l, 1e-4);
        let x = l / max(u.coll * u.ve, 1e-3);
        var al = 0.0;
        if (x < 1.0 && h1(o.id + 0.3) <= u.dens) { al = mix(ss(1.0, 0.9, x), min(1.0, (1.0 - x) * 1.15), u.sfum); }
        if (k == q * du) {
            o.p = mix(A, B, s);
            o.a = vec4<f32>(select(-1.0, 0.0, laser), 1.0, 0.0, al);
            o.L = l;
        } else {
            let e = u.ext * (0.35 + 0.65 * h1(o.id + 5.0));
            o.L = l + 2.0 * e;
            o.p = mix(A - d * e, B + d * e, s);
            let y = s * o.L;
            o.a = vec4<f32>(0.0, u.exts, 0.0, select(0.0, al * 0.85 * ss(0.0, max(e, 0.01), min(y, o.L - y)), u.ext > 0.0));
        }
        return o;
    }
    // traversine del laser
    let i = f32((k - P) / 3);
    let e = (k - P) % 3;
    o.id = i * 17.3 + 900.0;
    let A = nodo(i);
    let t = 6.28 * h1(o.id) + u.T * 0.25 * (h1(o.id + 2.0) - 0.5);
    let v = vec3<f32>(cos(t), sin(t), 0.4 * (h1(o.id + 3.0) - 0.5));
    let w = normalize(vec3<f32>(-sin(t), cos(t), 0.3 * (h1(o.id + 4.0) - 0.5)));
    let r = u.trv * (0.35 + 0.65 * h1(o.id + 6.0)) * 0.6;
    if (e == 0) {
        o.p = A + v * r * s;
        o.a = vec4<f32>(1.0, 1.15, 0.0, 0.8);
        o.L = r;
    } else {
        let m = (1.0 + u.ext) * 0.8 * (0.5 + 0.5 * h1(o.id + f32(e)));
        let c = s * 2.0 - 1.0;
        o.p = A + v * r * f32(e - 1) + w * m * c;
        o.a = vec4<f32>(1.0, u.exts, 0.0, 0.8 * (1.0 - c * c));
        o.L = 2.0 * m;
    }
    o.a.w *= select(0.0, u.ve, u.trv > 0.0);
    return o;
}
fn rettangoli(k: i32, s: f32) -> Se {
    var o: Se;
    let SL = i32(u.ann) * 4;
    let l = k / SL;
    let fi = k % SL / 4;
    let e = k % 4;
    let fr = f32(fi);
    let m = modulo(l);
    let z = pow(u.annp, fr);
    let q = ru(u.annr * fr) * ((lato(e, s) - 0.5) * m.d.xy * z);
    o.p = m.r * volta(vec3<f32>(q, -u.annz * fr * m.d.y), m.o) + m.c;
    o.a = vec4<f32>(-1.0, select(1.0, 1.0 + u.gbor, fi == 0), 0.0, 1.0);
    o.su = select(0.0, 1.0, fi == 0 && e == 0);
    o.L = select(m.d.y, m.d.x, e < 2) * z;
    o.id = f32(l);
    return o;
}
fn griglie(k: i32, s: f32) -> Se {
    var o: Se;
    let SL = i32(u.gx + u.gy) + 2;
    var l = k / SL;
    let j = f32(k % SL);
    var fi = 0;
    if (u.gvol > 0.5) { fi = l % 6; l = l / 6; }
    let fc = f32(fi);
    let m = modulo(l);
    let nu = max(1.0, floor(u.gx * mix(1.0, 0.2 + 0.8 * h1(m.h), u.gcel) + 0.5));
    let nv = max(1.0, floor(u.gy * mix(1.0, 0.2 + 0.8 * h1(m.h + 1.0), u.gcel) + 0.5));
    let ve = j < u.gx + 0.5;
    let jj = select(j - u.gx - 1.0, j, ve);
    let mx = select(nv, nu, ve);
    let t = min(jj / mx, 1.0);
    let q = select(vec2<f32>(s, t), vec2<f32>(t, s), ve) - 0.5;
    var p: vec3<f32>;
    if (u.gvol < 0.5) {
        p = volta(vec3<f32>(q * m.d.xy, 0.0), m.o);
        o.L = select(m.d.x, m.d.y, ve);
    } else {
        let sg = f32(fi % 2) - 0.5;
        if (fc < 1.5) { p = vec3<f32>(q, sg); } else if (fc < 3.5) { p = vec3<f32>(sg, q.y, q.x); } else { p = vec3<f32>(q.x, sg, q.y); }
        p *= m.d;
        o.L = select(select(m.d.x, m.d.z, fc > 1.5 && fc < 3.5), select(m.d.z, m.d.y, fc < 3.5), ve);
    }
    o.p = m.r * p + m.c;
    o.a = vec4<f32>(-1.0, select(1.0, 1.0 + u.gbor, jj < 0.5 || abs(jj - mx) < 0.1), 0.0, select(0.0, 1.0, jj <= mx + 0.1));
    o.su = select(0.0, 1.0, jj < mx - 0.1);
    o.id = f32(l);
    return o;
}
fn cubi(k: i32, s: f32) -> Se {
    var o: Se;
    let SL = i32(u.ann) * 20;
    let l = k / SL;
    let fi = k % SL / 20;
    let e = k % 20;
    let fr = f32(fi);
    let m = modulo(l);
    let z = pow(u.annp, fr);
    let g1 = ru(u.annr * fr);
    let g2 = ru(u.annr * fr * 0.7);
    o.a = vec4<f32>(-1.0, 1.0, 0.0, 1.0);
    var q: vec3<f32>;
    if (e < 12) {
        let t = e % 4;
        let x = select(1.0, 0.0, t == 0 || t == 3);
        let y = select(1.0, 0.0, t < 2);
        if (e < 4) { q = vec3<f32>(s, x, y); o.L = m.d.x; }
        else if (e < 8) { q = vec3<f32>(y, s, x); o.L = m.d.y; }
        else { q = vec3<f32>(x, y, s); o.L = m.d.z; }
        o.L *= z;
        q = xy(xz((q - 0.5) * z * m.d, g1), g2);
        o.su = select(0.0, 1.0, fi == 0 && t < 3);
        o.a.y = select(1.0, 1.0 + u.gbor, fi == 0);
    } else {
        // spigoli fra un cubo e quello dentro
        let c = e - 12;
        let A0 = (vec3<f32>(vec3<i32>(c % 2, c / 2 % 2, c / 4)) - 0.5) * m.d * z;
        let A = xy(xz(A0, g1), g2);
        let B = xy(xz(A0 * u.annp, ru(u.annr * (fr + 1.0))), ru(u.annr * (fr + 1.0) * 0.7));
        q = mix(A, B, s);
        o.a.w = select(0.0, 0.7, u.con > 0.5 && fr < u.ann - 1.5);
        o.L = length(B - A);
    }
    o.p = m.r * q + m.c;
    o.id = f32(l);
    return o;
}
fn tunnel(k: i32, s: f32) -> Se {
    var o: Se;
    let fi = k / 8;
    let e = k % 8;
    let N = u.n / 8.0;
    let y = f32(fi) + u.fr0;
    let al = ss(0.0, 1.0, y) * ss(1.0, 0.85, y / N);
    o.id = f32((i32(u.head) - fi) & 1023) * 1.3;
    if (e < 4) {
        o.p = corn(fi, lato(e, s));
        o.a = vec4<f32>(-1.0, 1.0 + u.gbor * 0.5, 0.0, al);
        o.L = 2.0;
    } else {
        let c = vec2<f32>(f32(e % 2), f32((e - 4) / 2));
        o.p = mix(corn(fi, c), corn(fi + 1, c), s);
        o.a = vec4<f32>(-1.0, 0.8, 0.0, select(0.0, al * 0.8, u.con > 0.5 && f32(fi) < N - 1.5));
        o.L = u.passo;
        o.id = 3.0;
    }
    return o;
}
fn fasci(k: i32, s: f32) -> Se {
    var o: Se;
    let rf = i32(u.rf);
    let l = f32(k / rf);
    let t = f32(k % rf) / max(u.rf - 1.0, 1.0);
    o.id = l;
    let v = (t - 0.5) * u.fap * u.gdim * (1.0 + banda(h1(l * 3.0 + 5.0))) + 0.5;
    let e = u.ext * 0.15;
    let x = mix(-e, 1.0 + e, s);
    let A = mix(nodo(l * 4.0 + 200.0), nodo(l * 4.0 + 201.0), v);
    let B = mix(nodo(l * 4.0 + 202.0), nodo(l * 4.0 + 203.0), v);
    o.p = mix(A, B, 0.5 + (x - 0.5) * u.ve);
    o.a = vec4<f32>(-1.0, 1.0, 0.0, 1.0);
    if (e > 0.0) { o.a.w = ss(0.0, e, min(x + e, 1.0 + e - x)); }
    o.su = select(0.0, 1.0, k % rf < rf - 1);
    o.L = 2.0;
    return o;
}
@fragment fn fs_pos(v: VOut) -> Uscita {
    let k = i32(v.pos.y);
    let s = f32(i32(v.pos.x)) / 11.0;
    var o: Se;
    switch i32(u.g) {
        case 0, 1: { o = punti(k, s); }
        case 2: { o = rettangoli(k, s); }
        case 3: { o = griglie(k, s); }
        case 4: { o = cubi(k, s); }
        case 5: { o = tunnel(k, s); }
        default: { o = fasci(k, s); }
    }
    o.a.z = floor(h1(o.id * 3.1 + 0.5 + select(0.0, u.seme * 5.3, u.g > 1.5 && u.g < 4.5)) * 255.0) / 256.0 + o.su * 4.0;
    return Uscita(vec4<f32>(o.p, s * o.L), o.a);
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
// questo giro: parti nascoste?
struct G { nas: f32, a: f32, b: f32, c: f32 };
@group(1) @binding(0) var<uniform> w: G;
const S = 11;
// normale della faccia piena, se la linea ne ha una; le altre si illuminano come capelli
fn nor(i: vec2<i32>, E: vec3<f32>, H: vec3<f32>) -> vec3<f32> {
    let o = pt(i);
    let t = normalize(pt(vec2<i32>(S, i.y)) - pt(vec2<i32>(0, i.y)) + 1e-6);
    var b = 0;
    if (textureLoad(B, i, 0).z > 3.5) { b = 1; } else if (i.y > 0 && textureLoad(B, vec2<i32>(i.x, max(i.y - 1, 0)), 0).z > 3.5) { b = -1; }
    if (b != 0) {
        let c = cross(t, pt(vec2<i32>(i.x, i.y + b)) - o);
        let l = length(c);
        if (l > 1e-6) { return c / l * select(1.0, -1.0, dot(c, E) < 0.0); }
    }
    return normalize(H - t * dot(H, t) + 1e-5);
}
fn sc(q: vec3<f32>) -> vec2<f32> { return q.xy / -q.z * u.F * u.resy * 0.5; }
struct LO { @builtin(position) pos: vec4<f32>, @location(0) c: vec4<f32>, @location(1) d: vec3<f32>, @location(2) t: vec2<f32> };
@vertex fn vs_lin(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> LO {
    let tot = i32(ii);
    let N = i32(u.n);
    let rot = giro(tot / (S * N));
    let l = (tot / S) % N;
    let j = tot % S;
    let e = i32(vi >> 1u);
    let sd = f32(vi & 1u) * 2.0 - 1.0;
    let i1 = vec2<i32>(j, l);
    let i2 = vec2<i32>(j + 1, l);
    let ie = select(i2, i1, e == 0);
    let b = textureLoad(B, ie, 0);
    var o: LO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    // i segmenti spenti non si disegnano
    if (b.w + textureLoad(B, select(i1, i2, e == 0), 0).w <= 0.002) { return o; }
    let a1 = textureLoad(A, i1, 0);
    let a2 = textureLoad(A, i2, 0);
    let ae = select(a2, a1, e == 0);
    var q1 = vis(a1.xyz, rot);
    var q2 = vis(a2.xyz, rot);
    if (q1.z > -NEAR && q2.z > -NEAR) { return o; }
    var cut = false;
    if (q1.z > -NEAR) { q1 = mix(q1, q2, (-NEAR - q1.z) / (q2.z - q1.z)); cut = e == 0; }
    else if (q2.z > -NEAR) { q2 = mix(q2, q1, (-NEAR - q2.z) / (q1.z - q2.z)); cut = e == 1; }
    let s1 = sc(q1);
    let s2 = sc(q2);
    var d = s2 - s1;
    let ln = length(d);
    if (ln < 1e-4) { return o; }
    d /= ln;
    // i pezzi di un segmento sono in fila: niente giunte da smussare
    let m = vec2<f32>(-d.y, d.x);
    let q = select(q2, q1, e == 0);
    var s = select(s2, s1, e == 0);
    let D = -q.z;
    let wi = u.spess * u.px * b.y * mix(1.0, clamp(u.fuoco / D, 0.15, 8.0), u.prosp);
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
    let age = clamp((D - u.fuoco * 0.45) / (u.fuoco * 1.3), 0.0, 1.0);
    let hz = fract(b.z);
    let gh = w.nas > 0.5 || hz < u.trat;
    var c = u.C[1].rgb;
    if (b.x < -0.5) { c = mix(u.C[0].rgb, u.C[1].rgb, ss(0.0, 0.75, age)); } else if (b.x < 0.5) { c = u.C[0].rgb; }
    let v = fract(hz * 7.31);
    let z = fract(hz * 13.7);
    c = mix(c, select(select(u.C[3].rgb, u.C[2].rgb, v < 0.67), u.C[1].rgb, v < 0.34), step(fract(hz * 29.3), u.gvc * 0.999 - 0.0005));
    c = mix(c, select(u.C[3].rgb, u.C[2].rgb, v < 0.7), ss(z * 0.75, z * 0.75 + 0.12, u.gcol - 0.03));
    if (gh) { c = mix(u.C[3].rgb, u.C[2].rgb, ss(0.3, 0.5, u.gcol)); }
    I *= b.w * exp(-u.neb * D * 0.7) * select(1.0, 0.75, gh) * ss(NEAR, 0.25, D);
    if (u.luc > 0.0 || u.sci > 0.0 || u.lu2 > 0.0) {
        let ro = mat2x2<f32>(rot.x, rot.y, -rot.y, rot.x);
        let Lu = vec3<f32>(u.lux, u.luy, u.luz);
        let ey = vec3<f32>(vec2<f32>(u.ex, u.ey) * ro, u.ez);
        let E0 = normalize(ey - ae.xyz);
        let n0 = nor(ie, E0, normalize(E0 * 0.6 + vec3<f32>(Lu.xy * ro, Lu.z)));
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
        let y = fract(f32(j + e) / f32(S) - u.tp * (0.12 + 0.35 * h1(f32(l) + 8.0)) + hh * 9.0);
        I *= 1.0 + 7.0 * pow(y, 26.0) * u.imp;
    }
    o.c = vec4<f32>(c, I);
    o.d = vec3<f32>(sd * hw, W * 0.5, co / W);
    o.t = vec2<f32>(ae.w, select(0.0, 1.0, gh));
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
/// facce piene invisibili: servono a sapere cosa sta dietro
const SH_SUP: &str = r#"
const S = 11;
@vertex fn vs_sup(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    let M = i32(u.n) - 1;
    let tot = i32(ii);
    let l = (tot / S) % M;
    let j = tot % S;
    let sb = textureLoad(B, vec2<i32>(1, l), 0);
    if (sb.z < 3.5 || sb.w < 0.002) { return vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    let q = vis(pt(vec2<i32>(j + i32(vi & 1u), l + i32(vi >> 1u))), giro(tot / (S * M)));
    return vec4<f32>(q.x * u.F / u.asp, -q.y * u.F, -q.z - NEAR, -q.z);
}
"#;
/// punti luminosi: quelli della rete, o i due capi di ogni segmento
const SH_NOD: &str = r#"
@group(1) @binding(0) var<storage, read> Q: array<f32>;
struct NO { @builtin(position) pos: vec4<f32>, @location(0) c: vec3<f32>, @location(1) v: vec3<f32> };
@vertex fn vs_nod(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> NO {
    let rete = u.rete > 0.5;
    let quanti = select(i32(u.n) * 2, i32(u.pn), rete);
    let c = i32(ii) % quanti;
    var i = vec2<i32>(c % 2 * 11, c / 2);
    if (rete) { i = select(vec2<i32>(0, c * (c - 1) / 2 * select(2, 1, u.g < 0.5)), vec2<i32>(11, 0), c == 0); }
    let q = vis(pt(i), giro(i32(ii) / quanti));
    let D = -q.z;
    let al = select(textureLoad(B, i, 0).w, 1.0, rete);
    var o: NO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    if (D < NEAR || al < 0.01) { return o; }
    let h = select(0.0, h1(f32(c) * 7.7 + 3.0), rete);
    let e = clamp((D - u.fuoco * 0.45) / (u.fuoco * 1.3), 0.0, 1.0);
    o.c = mix(u.C[0].rgb, u.C[1].rgb, ss(0.3, 1.0, e)) * min(u.inte, 1.0) * al * exp(-u.neb * D * 0.7);
    let r = u.nodi * (1.0 - u.pvar * h) * (1.0 + 1.4 * u.spe * Q[i32(h1(f32(c) * 3.3 + 1.0) * 52.0)]);
    let ps = max(1.5, r * u.px * clamp(u.fuoco / D, 0.2, 3.0));
    o.v = vec3<f32>(vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0, ps);
    o.pos = vec4<f32>(q.x * u.F / u.asp, -q.y * u.F, D - NEAR, D);
    o.pos += vec4<f32>(o.v.xy * ps / vec2<f32>(u.resx, u.resy) * D, 0.0, 0.0);
    return o;
}
@fragment fn fs_nod(i: NO) -> @location(0) vec4<f32> { return vec4<f32>(i.c * ss(1.0, 1.0 - min(0.9, 3.0 / i.v.z), length(i.v.xy)), 1.0); }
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
    sup: wgpu::RenderPipeline,
    /// senza profondita', davanti alla superficie, dietro
    lin: [wgpu::RenderPipeline; 3],
    nod: [wgpu::RenderPipeline; 2],
    /// i giri di linee: davanti, nascoste
    giri: [wgpu::BindGroup; 2],
    bgq: wgpu::BindGroupLayout,
}
impl Filo {
    fn new(device: &wgpu::Device) -> Self {
        let (v, f) = (wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT);
        let e = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let tex = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let buf = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let (uni, sto) = (buf(wgpu::BufferBindingType::Uniform), buf(wgpu::BufferBindingType::Storage { read_only: true }));
        let layout = |x: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("rette"), entries: x });
        let bgl = [layout(&[e(0, f, uni), e(1, f, sto), e(2, f, sto)]), layout(&[e(0, v | f, uni), e(1, v, tex), e(2, v, tex)])];
        let bg1 = layout(&[e(0, v, uni)]);
        let bgq = layout(&[e(0, v, sto)]);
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
        let (g0, g1, g2, g3) = ([Some(&bgl[0])], [Some(&bgl[1])], [Some(&bgl[1]), Some(&bg1)], [Some(&bgl[1]), Some(&bgq)]);
        let forme = pipe(&g0, &[SH_POS, SH_FORME], "vs_full", Some("fs_pos"), &[PF, F16], None);
        let sup = pipe(&g1, &[SH_VISTA, SH_SUP], "vs_sup", None, &[], Some((LessEqual, true)));
        let lin = [Always, LessEqual, Greater].map(|c| pipe(&g2, &[SH_VISTA, SH_LIN], "vs_lin", Some("fs_lin"), &[TF], Some((c, false))));
        let nod = [Always, LessEqual].map(|c| pipe(&g3, &[SH_VISTA, SH_NOD], "vs_nod", Some("fs_nod"), &[TF], Some((c, false))));
        let giri = std::array::from_fn(|n| {
            use wgpu::util::DeviceExt;
            let b = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("rette giro"), contents: bytemuck::cast_slice(&[n as f32, 0.0, 0.0, 0.0]), usage: wgpu::BufferUsages::UNIFORM });
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bg1, entries: &[wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() }] })
        });
        Self { bgl, forme, sup, lin, nod, giri, bgq }
    }
}
struct Ch {
    cat: Catena,
    /// posizioni e attributi dei punti
    pos: [Tx; 2],
    prof: Tx,
    ub: wgpu::Buffer,
    rb: wgpu::Buffer,
    qb: wgpu::Buffer,
    /// misura delle cornici del tunnel alla nascita, in tondo: l'ultima e' `testa`
    righe: Vec<f32>,
    testa: usize,
    nate: bool,
    dis: (u32, u32),
    out: Tx,
    /// valori mostrati: inseguono i cursori
    z: [f32; MAXP],
    /// frazione di cornice che sta nascendo, tempo delle forme, degli impulsi, della camera
    fr0: f64,
    ts: f64,
    tp: f64,
    tcam: f64,
    /// giri automatici: tinta, orbita, rollio, moduli, luce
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
    fn zg(&self, k: &str) -> f64 { self.z[Rette::ix(k)] as f64 }
    fn semina(&mut self, p: &Rette) {
        self.z = p.v;
        self.ts = self.caso.n() as f64 * 200.0;
        self.colpi.onde.clear();
        self.cat.memoria = false;
        self.righe.fill(1.0);
        self.nate = true;
    }
    fn stacco(&self) -> bool { self.fda != self.fa && self.fm < 1.0 }
    fn att(&self) -> usize { (if self.stacco() && self.fm < 0.5 { self.fda } else { self.fa }) as usize }
    fn velo(&self) -> f64 { if self.stacco() { (2.0 * self.fm as f64 - 1.0).abs() } else { 1.0 } }
}

/// quanti segmenti, e quanti moduli o fasci: i moduli entrano sempre interi
fn segmenti(p: &Rette, forma: usize) -> (usize, usize) {
    let g = |k: &str| p.g(k) as usize;
    let q = if forma == LASER { g("pn").min(60) } else { g("pn") };
    let per = match forma {
        0 => return (q * (q - 1) / 2, 1),
        LASER => return (q * (q - 1) + q * 3, 1),
        TUNNEL => return (g("n") * 8, 1),
        2 => g("ann") * 4,
        3 => (g("gx") + g("gy") + 2) * if g("gvol") > 0 { 6 } else { 1 },
        4 => g("ann") * 20,
        _ => g("rf"),
    };
    let m = g("gq").min(MAXR / per).max(1);
    (m * per, m)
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
        let _ = std::thread::Builder::new().name("shader rette".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &catena::passi_linee()), Filo::new(&dev))); });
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Rette, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, filo)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("rette"), size: size as u64 * 4, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let sto = wgpu::BufferUsages::STORAGE;
            let mut c = Ch {
                cat: Default::default(), pos: [mk(device, NP as u32, MAXR as u32, PF), mk(device, NP as u32, MAXR as u32, F16)], prof: mk(device, dis.0, dis.1, ZF),
                ub: buf(NU, wgpu::BufferUsages::UNIFORM), rb: buf(MAXN, sto), qb: buf(SB, sto),
                righe: vec![1.0; MAXN], testa: 0, nate: true, dis, out: mk(device, dis.0, dis.1, OUTF), z: p.v,
                fr0: 0.0, ts: 0.0, tp: 0.0, tcam: 0.0, gt: 0.0, oy: 0.0, or: 0.0, rg: 0.0, lg: 0.0, fa: p.g("forma"), fda: p.g("forma"), fm: 1.0,
                colpi: Default::default(), tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd,
                caso: Caso::new(0x7B1F_4C2D ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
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
            for k in ["yaw", "pit", "rol", "dist", "fuoco"] { let i = Rette::ix(k); c.z[i] = p.v[i]; }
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
        c.ts += c.zg("evo") * s * (1.0 + mm("vel") * 0.8);
        c.tp += s * (1.0 + mm("vel"));
        c.fr0 += c.zg("vel") * (1.0 + mm("vel") * 2.5) * s;
        let nate = c.fr0.floor();
        c.fr0 -= nate;
        for _ in 0..nate as usize {
            c.testa = (c.testa + 1) % MAXN;
            c.righe[c.testa] = 1.0 + mm("gdim") as f32 * 0.8;
            c.nate = true;
        }
        c.gt = (c.gt + p.g("giro") as f64 * s) % 360.0;
        c.oy = (c.oy + (c.zg("orb") + mm("rot") * 90.0) * s) % 360.0;
        c.or = (c.or + c.zg("gir") * s) % 360.0;
        c.tcam += s;
        c.rg += ((c.zg("grot") + mm("gro") * 140.0) * s).to_radians();
        c.lg = (c.lg + c.zg("lor") * s) % 360.0;
        c.colpi.passa(s as f32, 3.5);
        if std::mem::take(&mut c.nate) { queue.write_buffer(&c.rb, 0, bytemuck::cast_slice(&c.righe)); }
        let (_, sp) = self.fasce.fasce(&self.spettro, m[SPE]);
        queue.write_buffer(&c.qb, 0, bytemuck::cast_slice(&sp[..]));

        // --- quante linee ---
        let (att, velo) = (c.att(), c.velo());
        let (n, moduli) = segmenti(p, att);
        let copie = p.g("copie") as usize;
        let rete = att < 2;
        let pn = if att == LASER { p.g("pn").min(60.0) } else { p.g("pn") } as usize;
        // solo le forme con facce piene possono nascondere quello che hanno dietro
        let nasc = if matches!(att, 2 | 3 | 4 | 6) { p.g("nasc") as usize } else { 0 };
        let nodi = if rete { c.zg("nodi") * (1.0 + mm("nod") * 1.6) } else if c.zg("vert") > 0.05 { c.zg("vert") * (1.0 + mm("nod") * 1.6) } else { mm("nod") * 9.0 };

        // --- vista e luci ---
        let vaga = c.zg("vaga");
        let q = mm("scossa") * 0.06;
        let mut scossa: [f64; 3] = std::array::from_fn(|_| (c.caso.n() as f64 - 0.5) * q);
        if att == TUNNEL { scossa[2] -= c.zg("mira") * p.g("n") as f64 * c.zg("passo"); }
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
                "g" => att as f64,
                "ve" => velo.max(0.001),
                "T" => c.ts,
                "aspm" => asp.max(0.7),
                "gdim" => c.zg(k) * (1.0 + mm(k) * if att == TUNNEL { 0.15 } else { 0.6 }),
                "gpro" => c.zg(k) * (mm(k) * 0.9).exp(),
                "pn" => pn as f64,
                "coll" => c.zg(k) * (1.0 + mm(k) * 0.7),
                "ext" => c.zg(k) + mm(k) * 2.5,
                "gq" => moduli as f64,
                "annr" => (c.zg(k) + mm("ann") * 14.0).to_radians(),
                "tunr" => (c.zg(k) + mm("ann") * 4.0).to_radians(),
                "spe" => si(mm("spe") > 0.0),
                "rg" => c.rg,
                "ex" => cam.eye[0], "ey" => cam.eye[1], "ez" => cam.eye[2],
                "F" => cam.f, "asp" => asp,
                "resx" => dis.0 as f64, "resy" => dis.1 as f64,
                "px" => dis.0.min(dis.1) as f64 / 1080.0,
                "copie" => copie as f64,
                "spess" => c.zg(k) * (1.0 + mm(k) * 2.5),
                "imp" | "luc" => (c.zg(k) + mm(k)).min(1.0),
                "inte" => c.zg(k) * (1.0 + mm(k) * 1.5) * velo,
                "gcol" => mm("gcol"),
                "tp" => c.tp,
                "pia" => si((2..=TUNNEL).contains(&att)),
                "rete" => si(rete),
                "nodi" => nodi,
                "sci" => c.zg(k) + mm(k) * 2.5,
                "lu2" => c.zg(k) + mm(k) * 1.5,
                "lux" => l[0], "luy" => l[1], "luz" => l[2],
                "l2x" => l2[0], "l2y" => l2[1], "l2z" => l2[2],
                "z0" | "z1" | "z2" | "z3" | "z4" | "z5" | "z6" | "z7" => 0.0,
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
        let bg = |layout: &wgpu::BindGroupLayout, e: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: e });
        {
            let bg = bg(&filo.bgl[0], &[b(0, c.ub.as_entire_binding()), b(1, c.rb.as_entire_binding()), b(2, c.qb.as_entire_binding())]);
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("rette posizioni"), color_attachments: &[at(&c.pos[0].view), at(&c.pos[1].view)], ..Default::default() });
            r.set_viewport(0.0, 0.0, NP as f32, n as f32, 0.0, 1.0);
            r.set_pipeline(&filo.forme);
            r.set_bind_group(0, &bg, &[]);
            r.draw(0..3, 0..1);
        }
        let bgq = bg(&filo.bgq, &[b(0, c.qb.as_entire_binding())]);
        let bg = bg(&filo.bgl[1], &[b(0, c.ub.as_entire_binding()), b(1, wgpu::BindingResource::TextureView(&c.pos[0].view)), b(2, wgpu::BindingResource::TextureView(&c.pos[1].view))]);
        let prof = |load| Some(wgpu::RenderPassDepthStencilAttachment { view: &c.prof.view, depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }), stencil_ops: None });
        if nasc > 0 {
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("rette facce"), color_attachments: &[], depth_stencil_attachment: prof(wgpu::LoadOp::Clear(1.0)), ..Default::default() });
            r.set_pipeline(&filo.sup);
            r.set_bind_group(0, &bg, &[]);
            r.draw(0..4, 0..((n - 1) * (NP - 1) * copie) as u32);
        }
        {
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("rette"), color_attachments: &[at(&ts)], depth_stencil_attachment: prof(if nasc > 0 { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(1.0) }), ..Default::default() });
            r.set_bind_group(0, &bg, &[]);
            for nas in 0..if nasc == 1 { 2 } else { 1 } {
                r.set_pipeline(&filo.lin[if nasc == 0 { 0 } else { 1 + nas }]);
                r.set_bind_group(1, &filo.giri[nas], &[]);
                r.draw(0..4, 0..(n * (NP - 1) * copie) as u32);
            }
            if nodi > 0.05 {
                r.set_pipeline(&filo.nod[nasc.min(1)]);
                r.set_bind_group(1, &bgq, &[]);
                r.draw(0..4, 0..(if rete { pn } else { n * 2 } * copie) as u32);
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
        let mut p = Rette::default();
        assert_eq!((p.g("pn"), p.g("speed"), p.g("nodi"), p.g("con"), p.g("onb")), (52.0, 0.9, 34.0, 1.0, 0.0));
        p.apply(&json!({ "forma": 9, "annr": -80, "taglio": true, "mos": 0.4, "col": ["#ff0000", "x"] }));
        assert_eq!((p.g("forma"), p.g("annr"), p.cmd, p.g("onm")), (6.0, -45.0, [1, 0, 0, 0], 1.0));
        let mut q = Rette::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col, q.colb), (p.v, p.col, p.colb));
        for (k, i) in [("dbass", "gdim"), ("dmid", "spe"), ("dhigh", "imp"), ("dkick", "nod")] { assert_eq!(TARGETS[q.g(k) as usize], i); }
        assert_eq!((TARGETS[SPE], TARGETS[ONDA]), ("spe", "onda"));
        assert!(PARAMS.len() <= MAXP);
    }

    #[test]
    fn quanti_segmenti() {
        let mut p = Rette::default();
        assert_eq!(segmenti(&p, 0), (1326, 1));
        p.apply(&json!({ "pn": 120, "gq": 125, "ann": 24, "gx": 40, "gy": 40, "gvol": 1, "n": 400, "rf": 200 }));
        assert_eq!((segmenti(&p, 0).0, segmenti(&p, LASER), segmenti(&p, TUNNEL).0), (7140, (3720, 1), 3200));
        // al massimo tutto entra nella texture, a moduli interi
        for f in 0..7 { let (n, m) = segmenti(&p, f); assert!(n <= MAXR && m >= 1, "{f}: {n}"); }
        assert_eq!(segmenti(&p, 4), (17 * 480, 17));
    }

    #[test]
    fn shader_validi() {
        for (n, s) in [("forme", sorgente(&[SH_POS, SH_FORME])), ("lin", sorgente(&[SH_VISTA, SH_LIN])), ("sup", sorgente(&[SH_VISTA, SH_SUP])), ("nod", sorgente(&[SH_VISTA, SH_NOD]))] {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
        assert_eq!(CAMPI.len() % 4, 0);
    }
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_rette -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn misura_rette() {
        let (dev, q) = crate::tessuto::misure::device();
        let t0 = Instant::now();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        eprintln!("shader pronti in {} ms", t0.elapsed().as_millis());
        for (name, v) in [
            ("rete", json!({})),
            ("rete 120 punti", json!({ "pn": 120, "coll": 4 })),
            ("laser", json!({ "forma": 1, "pn": 60, "ext": 3, "spess": 7 })),
            ("cubi nascosti", json!({ "forma": 4, "gq": 64, "nasc": 2, "luc": 1 })),
            ("cubi al massimo", json!({ "forma": 4, "gq": 125, "ann": 24 })),
            ("griglie", json!({ "forma": 3, "gq": 40, "gx": 16, "gy": 16 })),
            ("tunnel", json!({ "forma": 5 })),
            ("fasci", json!({ "forma": 6, "gq": 9, "rf": 130 })),
        ] {
            let mut p = Rette::default();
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
            serie(10);
            let best = (0..3).map(|_| serie(20)).fold(f64::MAX, f64::min);
            eprintln!("rette {name:18} 3840x2160 {best:6.2} ms");
        }
    }
}
