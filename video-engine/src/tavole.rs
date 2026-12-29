//! Tessuto Tavole (28/12/2026): la pagina "Tessuto Tavole" della Regia web v56 (blocco tesdata, tes_tavole) portata
//! nel motore come generatore "tavole". Dalla v66 (29/12/2026, "PCB e città") c'e' la città a volo d'uccello (11), le città stanno
//! sul nero vero e i PCB su un fondo scuro; la pagina ha tolto piante, prospetti ed edifici, qui restano. Dodici disegni tecnici che si tracciano da soli: circuiti, piante, prospetti,
//! sezioni, edifici, citta', tavola completa. La geometria e' in `tavole_geo.rs`.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "tavole" in ch.set). Se arriva `forma` senza la camera,
//! l'inquadratura si mette a posto per quel generatore. L'audio viene dalle bande del motore (niente snare) e parte a
//! zero; col kick sull'onda d'urto parte un'onda. Non ci sono il tocco, l'uscita SVG e i "comandi a colpi".
//!
//! Il disegno si calcola in un thread per canale e sale sulla scheda a pezzi: il motore mostra il foglio di prima
//! finche' quello nuovo non e' pronto, e non aspetta mai.

use crate::catena::F16;
use crate::chiusa::{self, Chiusa, Fine};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Spettro, Tinte, Tx, MAXP};
use crate::tavole_geo::{costruisci, due, Disegno, Pianta};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 97] = [
    // Forma
    n("forma", 0.0, 0.0, 11.0), n("seme", 1.0, 0.0, 999.0), f("gpro", 1.6, 0.5, 3.0), f("dens", 0.5, 0.0, 1.0), f("det", 0.5, 0.0, 1.0), f("alt", 1.0, 0.05, 4.0), f("stac", 0.45, 0.0, 1.5), n("copie", 1.0, 1.0, 8.0),
    // Circuiti
    n("nic", 5.0, 0.0, 14.0), n("pas", 70.0, 0.0, 220.0), n("ram", 0.0, 0.0, 2.0), f("rams", 1.0, 0.2, 2.0), f("pour", 0.4, 0.0, 1.0), f("lam", 0.6, 0.0, 1.0),
    // Architettura
    n("stile", 0.0, 0.0, 3.0), n("stanze", 9.0, 3.0, 40.0), n("piani", 5.0, 1.0, 24.0), n("muri", 1.0, 0.0, 2.0), n("arr", 1.0, 0.0, 1.0),
    // Segno tecnico
    n("quo", 1.0, 0.0, 1.0), n("tes", 1.0, 0.0, 1.0), f("ret", 0.5, 0.0, 1.0), n("grit", 0.0, 0.0, 2.0), f("grig", 0.25, 0.0, 1.0), f("grip", 0.1, 0.02, 0.5),
    // Disegno
    n("cicl", 2.0, 0.0, 2.0), f("cdur", 7.0, 0.2, 60.0), f("cten", 9.0, 0.0, 120.0), f("morf", 1.4, 0.1, 10.0), f("pun", 0.8, 0.0, 2.0),
    // Linee
    f("spess", 1.4, 0.3, 8.0), f("prosp", 0.35, 0.0, 1.0), n("nasc", 2.0, 0.0, 2.0), f("tratl", 0.025, 0.005, 0.2), f("som", 0.3, 0.0, 1.0), f("gvc", 0.0, 0.0, 1.0),
    // Impulsi
    f("imp", 0.35, 0.0, 1.0), f("impv", 0.8, 0.0, 4.0), f("impl", 0.18, 0.02, 1.0), f("impf", 1.5, 0.0, 4.0),
    // Facce e luce
    f("riem", 0.25, 0.0, 1.0), f("luc", 0.9, 0.0, 2.0), f("laz", 40.0, -180.0, 180.0), f("lel", 50.0, -20.0, 89.0), f("lor", 0.0, -60.0, 60.0),
    // Camera
    f("orto", 0.0, 0.0, 1.0), f("yaw", 0.0, -180.0, 180.0), f("pit", 0.0, -89.0, 89.0), f("rol", 0.0, -180.0, 180.0), f("dist", 2.6, 0.15, 12.0), f("fov", 50.0, 15.0, 120.0), f("mirx", 0.0, -2.0, 2.0), f("miry", 0.0, -1.5, 1.5), f("esp", 0.0, 0.0, 1.0),
    f("orb", 0.0, -60.0, 60.0), f("gir", 0.0, -60.0, 60.0), f("vaga", 0.08, 0.0, 1.0), f("fuoco", 2.6, 0.15, 12.0), f("sfoc", 0.0, 0.0, 2.0),
    // RGB e mosh
    f("sep", 0.0, 0.0, 60.0), f("sepa", 0.0, -180.0, 180.0), f("sepv", 0.7, 0.0, 2.0), f("mos", 0.0, 0.0, 1.0), f("mosb", 16.0, 4.0, 96.0),
    // Blur
    n("blut", 0.0, 0.0, 2.0), f("blu", 0.0, 0.0, 60.0), f("blua", 0.0, -180.0, 180.0), f("sfu", 1.0, 0.0, 1.0),
    // Scia e bagliore
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 0.985, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.2, 0.0, 2.0), f("nucleo", 0.15, 0.0, 1.0), f("inte", 1.0, 0.1, 3.0), f("neb", 0.1, 0.0, 2.0),
    // Colore
    n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0), f("sat", 1.0, 0.0, 2.0), f("contr", 1.0, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0),
    // palette, velocita' generale, quali generatori nel casuale
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("speed", 0.9, 0.0, 3.0), n("tipo", 0.0, 0.0, 4.0),
    // spunte: blur, mosh
    n("onb", 0.0, 0.0, 1.0), n("onm", 0.0, 0.0, 1.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 26.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 3.0, 0.0, 26.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 6.0, 0.0, 26.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 2.0, 0.0, 26.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 27] = ["", "alt", "gdim", "spe", "stac", "onda", "imp", "vel", "rams", "spess", "dis", "gcol", "riem", "grig", "luce", "inte", "zoom", "rot", "scossa", "bag", "scia", "tinta", "inv", "mix", "sep", "mos", "blu"];
/// "Spettro: una banda per modulo" e "Onda d'urto"
pub const SPE: usize = 3;
const ONDA: usize = 5;
/// cursori della camera: al cambio di generatore saltano, mentre il foglio e' vuoto
const CAM: [&str; 10] = ["yaw", "pit", "rol", "dist", "fov", "orto", "mirx", "miry", "fuoco", "stac"];
/// le citta': fatta di chip, vista da fuori, a volo d'uccello
fn citta(f: usize) -> bool { matches!(f, 3 | 9 | 11) }
/// l'inquadratura di ogni generatore; le citta' partono a sole linee, senza griglia
fn vista(forma: usize) -> Vec<(&'static str, f32)> {
    let v = |orto, yaw, pit, dist, orb, vaga| vec![("orto", orto), ("yaw", yaw), ("pit", pit), ("rol", 0.0), ("dist", dist), ("fuoco", dist), ("orb", orb), ("vaga", vaga), ("esp", 0.0), ("mirx", 0.0), ("miry", 0.0)];
    let mut o = if due(forma) { v(0.0, 0.0, 0.0, 2.6, 0.0, 0.08) } else if forma == 7 || forma == 8 { v(1.0, -45.0, 35.0, 3.2, 0.0, 0.0) } else if forma == 11 { v(0.0, 20.0, 34.0, 1.7, 5.0, 0.2) } else { v(0.0, -32.0, 36.0, 3.1, 4.0, 0.2) };
    if forma == 11 { o[8].1 = 0.7; }
    if citta(forma) { o.extend([("riem", 0.0), ("nasc", 2.0), ("grig", 0.0)]); }
    o
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// segno principale, segno leggero, accento, note e quote, fondo
    const COL_A: &'static [&'static str] = &["#ffb84a", "#1f9a5a", "#f4e6a8", "#8fe0b0", "#021a10"];
    const COL_B: &'static [&'static str] = &["#cfe4ff", "#4f86d8", "#ffcf5a", "#7fb4ff", "#06204a"];
    const CMD: &'static [&'static str] = &["ridisegna", "variante", "taglio"];
    fn dopo(o: &Map<String, Value>, v: &mut [f32]) {
        let ix = Tavole::ix;
        if o.contains_key("forma") && !o.contains_key("yaw") {
            for (k, x) in vista(v[ix("forma")] as usize) { if !o.contains_key(k) { v[ix(k)] = x; } }
        }
        // come le spunte della pagina: chi chiede blur o mosh li accende
        for (k, on, t) in [("blu", "onb", 26.0), ("mos", "onm", 25.0)] {
            if o.contains_key(on) { continue; }
            if (o.contains_key(k) && v[ix(k)] > 0.0) || ["dbass", "dmid", "dhigh", "dkick"].iter().any(|d| o.contains_key(*d) && v[ix(d)] == t) { v[ix(on)] = 1.0; }
        }
    }
}
pub type Tavole = Pag<D>;

fn pianta(p: &Tavole) -> Pianta {
    let (g, u) = (|k: &str| ((p.g(k) as f64) * 1e4).round() / 1e4, |k: &str| p.g(k) as usize);
    Pianta { forma: u("forma"), seme: g("seme"), gpro: g("gpro"), dens: g("dens"), det: g("det"), nic: u("nic"), pas: u("pas"), pour: g("pour"), stile: u("stile"), stanze: u("stanze"), piani: u("piani"), muri: u("muri"), arr: u("arr") > 0, quo: u("quo") > 0, tes: u("tes") > 0, ret: g("ret") }
}

// ---------- shader ----------

/// numeri sciolti dello shader; `lun` e' `impl` della pagina (parola riservata)
const CAMPI: [&str; 36] = [
    "rx", "ry", "F", "asp", "orto", "dist", "spe", "gd", "ga", "alt", "stac", "pr", "er", "gvc", "gcol", "neb", "fuoco", "inte", "tt", "spess", "prosp", "sfoc", "px", "tratl", "imp", "impv", "lun", "impf", "pun", "tp", "som", "ram", "rams", "lam", "riem", "luc",
];
/// numeri, 8 vettori della camera e della luce, colori, onde, spettro
const NU: usize = CAMPI.len() + (8 + 5 + 4 + 16) * 4;
const SH: &str = r#"
struct J { rx: f32, ry: f32, nas: f32, z: f32 };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<uniform> j: J;
@group(0) @binding(2) var BG: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
const N: f32 = 0.02;
fn ve(p: vec3<f32>) -> vec3<f32> { let q = p - u.eye.xyz; return vec3<f32>(dot(u.v0.xyz, q), dot(u.v1.xyz, q), dot(u.v2.xyz, q)); }
fn fondo(p: vec4<f32>) -> vec3<f32> { return tx(BG, smp, p.xy / vec2<f32>(u.rx, u.ry)).rgb; }
fn ban(m: f32) -> f32 { if (u.spe <= 0.0) { return 0.0; } let k = u32(h1(m * 2.3 + 5.0) * 52.0); return u.Q[k / 4u][k % 4u]; }
fn urto(p: vec3<f32>) -> f32 {
    let q = vec2<f32>(dot(p, u.ex.xyz), dot(p, u.ey.xyz));
    var s = 0.0;
    for (var i = 0; i < 4; i++) { let o = u.on[i]; if (o.w > 0.0) { let x = (length(q - o.xy * vec2<f32>(1.2, 0.8)) - o.z * 2.6) * 4.5; s += o.w * exp(-x * x - o.z * 1.4); } }
    return s;
}
// tutto cio' che si muove passa da qui: i moduli cambiano misura e altezza restando chiusi. In w quanta luce prende
fn tr(p0: vec3<f32>, lev: f32, c: vec3<f32>, md: f32, mode: f32) -> vec4<f32> {
    let up = u.up.xyz;
    var p = p0;
    var b = 0.0;
    var w = p;
    if (mode > 0.5) { b = ban(md); w = c; }
    let o = urto(w);
    if (mode > 0.5) {
        let h = h1(md * 1.7 + 3.0);
        var d = p - c;
        let H = dot(d, up);
        d -= up * H;
        p = c + d * (1.0 + u.gd * (0.25 + 0.75 * h)) + up * H * u.alt * (1.0 + u.ga * (0.3 + 1.7 * h) + b * 2.2);
    }
    p += up * (lev * u.stac + o * 0.16);
    let a = dot(p, u.ex.xyz);
    let e = dot(p, u.ey.xyz);
    return vec4<f32>(p + u.ex.xyz * (a * j.rx - e * j.ry - a) + u.ey.xyz * (a * j.ry + e * j.rx - e), o + b);
}
fn proj(q: vec3<f32>) -> vec4<f32> { let d = -q.z; return vec4<f32>(q.x * u.F / u.asp, q.y * u.F, mix(d - N, d / 30.0 * u.dist, u.orto), mix(d, u.dist, u.orto)); }
fn tinta(col: f32, md: f32) -> vec3<f32> {
    let k = min(i32(col + 0.5), 4);
    var c = u.C[k].rgb;
    if (k < 4) {
        let v = h1(md * 7.31 + 1.0);
        let z = h1(md * 13.7 + 2.0);
        if (h1(md * 29.3) <= u.gvc * 0.999 - 0.0005) { c = u.C[select(select(3, 2, v < 0.67), 1, v < 0.34)].rgb; }
        c = mix(c, u.C[select(3, 2, v < 0.7)].rgb, ss(z * 0.75, z * 0.75 + 0.12, u.gcol - 0.03));
    }
    return c;
}
// quanto e' gia' disegnato di questo tratto
fn taglio(a3: vec4<f32>) -> vec2<f32> { let d = max(a3.w - a3.z, 1e-4); return clamp((vec2<f32>(u.er, u.pr) - a3.z) / d, vec2<f32>(0.0), vec2<f32>(1.0)); }
// impulsi lungo i tratti e punta luminosa di chi sta disegnando
fn corr(s: f32, net: f32) -> f32 {
    let h = h1(net * 3.7 + 0.5);
    if (h > u.imp * 1.001) { return 0.0; }
    let per = 1.2 + 1.6 * h1(net + 8.0);
    let z = fract((s - u.tp * u.impv * (0.6 + 0.8 * h1(net + 4.0))) / per + h * 9.0);
    return exp(-(1.0 - z) * per / max(u.lun, 0.01) * 2.5) * u.impf;
}
fn punta(t: f32) -> f32 { if (u.pr >= 1.05) { return 0.0; } return u.pun * exp(-max(u.pr - t, 0.0) * 90.0) * 1.6; }

struct IL { @location(0) a0: vec4<f32>, @location(1) a1: vec4<f32>, @location(2) a2: vec4<f32>, @location(3) a3: vec4<f32>, @location(4) a4: vec4<f32> };
struct IP { @location(0) a0: vec4<f32>, @location(1) a1: vec4<f32>, @location(2) a2: vec4<f32> };

// ---- tratti: larghi in pixel, con la sfocatura ----
struct LO { @builtin(position) pos: vec4<f32>, @location(0) c: vec4<f32>, @location(1) d: vec3<f32>, @location(2) s: vec3<f32>, @location(3) @interpolate(flat) net: f32 };
fn sc(q: vec3<f32>) -> vec2<f32> { return q.xy / mix(-q.z, u.dist, u.orto) * u.F * u.ry * 0.5; }
@vertex fn vs_lin(@builtin(vertex_index) vi: u32, i: IL) -> LO {
    var o: LO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let t = taglio(i.a3);
    if (t.y <= t.x) { return o; }
    let e = vi >> 1u;
    let sd = f32(vi & 1u) * 2.0 - 1.0;
    let A = tr(mix(i.a0.xyz, i.a1.xyz, t.x), mix(i.a0.w, i.a1.w, t.x), i.a2.xyz, i.a2.w, i.a4.w);
    let B = tr(mix(i.a0.xyz, i.a1.xyz, t.y), mix(i.a0.w, i.a1.w, t.y), i.a2.xyz, i.a2.w, i.a4.w);
    var q1 = ve(A.xyz);
    var q2 = ve(B.xyz);
    if (u.orto < 0.5) {
        if (q1.z > -N && q2.z > -N) { return o; }
        if (q1.z > -N) { q1 = mix(q1, q2, (-N - q1.z) / (q2.z - q1.z)); } else if (q2.z > -N) { q2 = mix(q2, q1, (-N - q2.z) / (q1.z - q2.z)); }
    }
    let s1 = sc(q1);
    let s2 = sc(q2);
    var d = s2 - s1;
    let ln = length(d);
    if (ln < 1e-4) { d = vec2<f32>(1.0, 0.0); } else { d /= ln; }
    var s = select(s2, s1, e == 0u);
    let q = select(q2, q1, e == 0u);
    let De = mix(max(-q.z, N), u.dist, u.orto);
    let w = u.spess * u.px * i.a4.y * mix(1.0, clamp(u.fuoco / De, 0.12, 6.0), u.prosp);
    let co = u.sfoc * u.px * 22.0 * min(abs(1.0 - u.fuoco / De), 2.5) * (1.0 - u.orto);
    var W = w + co;
    var I = w / W;
    if (W < 1.0) { I *= W; W = 1.0; }
    let hw = W * 0.5 + 1.0;
    s += vec2<f32>(-d.y, d.x) * sd * hw + d * select(1.0, -1.0, e == 0u) * w * 0.35;
    let g = proj(q);
    let k = select(t.y, t.x, e == 0u);
    o.pos = vec4<f32>(s / (vec2<f32>(u.rx, u.ry) * 0.5) * g.w, g.zw);
    o.c = vec4<f32>(tinta(i.a4.x, i.a2.w) * u.inte * (1.0 + select(B.w, A.w, e == 0u) * 1.4), I * exp(-u.neb * De * 0.35) * select(1.0, 0.4, j.nas > 0.5));
    o.d = vec3<f32>(sd * hw, W * 0.5, co / W);
    o.s = vec3<f32>(mix(i.a3.x, i.a3.y, k), select(i.a4.z, u.tratl, j.nas > 0.5), mix(i.a3.z, i.a3.w, k));
    o.net = i.a2.w;
    return o;
}
@fragment fn fs_lin(i: LO) -> @location(0) vec4<f32> {
    let p = i.s.x / max(i.s.y, 1e-6);
    let g = max(fwidth(p), 1e-4);
    let x = abs(i.d.x);
    var a = mix(clamp(i.d.y + 0.5 - x, 0.0, 1.0), exp(-3.5 * x * x / (i.d.y * i.d.y)) * 1.25, ss(0.0, 0.6, i.d.z));
    if (i.s.y > 0.0) { a *= mix(ss(-g, g, 0.3 - abs(fract(p) - 0.5)), 0.6, ss(0.35, 0.9, g)); }
    let k = corr(i.s.x, i.net) * 0.8;
    a = min(a * i.c.a, 1.0);
    return vec4<f32>((i.c.rgb * (1.0 + k) + u.C[2].rgb * (k * 0.25 + punta(i.s.z))) * a, a * (1.0 - u.som));
}

// ---- nastri di rame, larghi nel disegno ----
struct NO { @builtin(position) pos: vec4<f32>, @location(0) c: vec4<f32>, @location(1) d: vec4<f32>, @location(2) s: vec2<f32>, @location(3) @interpolate(flat) net: f32 };
@vertex fn vs_nas(@builtin(vertex_index) vi: u32, i: IL) -> NO {
    var o: NO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let t = taglio(i.a3);
    if (t.y <= t.x) { return o; }
    let e = vi >> 1u;
    let sd = f32(vi & 1u) * 2.0 - 1.0;
    let A = tr(mix(i.a0.xyz, i.a1.xyz, t.x), i.a0.w, i.a2.xyz, i.a2.w, 0.0);
    let B = tr(mix(i.a0.xyz, i.a1.xyz, t.y), i.a0.w, i.a2.xyz, i.a2.w, 0.0);
    let d = normalize(B.xyz - A.xyz + 1e-7);
    let n = normalize(cross(u.up.xyz, d));
    let p = select(B, A, e == 0u);
    let D = max(mix(-ve(p.xyz).z, u.dist, u.orto), N);
    let pw = D / (u.F * u.ry * 0.5);
    var w = i.a4.y * u.rams;
    if (u.ram > 1.5) { w = u.spess * u.px * pw * 1.2; }
    let W = max(w, 1.3 * pw);
    let L = length(B.xyz - A.xyz);
    let ez = select(0.5, 0.21, u.ram > 0.5 && u.ram < 1.5) * W;
    let k = select(t.y, t.x, e == 0u);
    o.pos = proj(ve(p.xyz + n * sd * W * 0.5 + d * select(1.0, -1.0, e == 0u) * ez));
    o.c = vec4<f32>(tinta(i.a4.x, i.a2.w) * u.inte * (1.0 + p.w * 1.6), min(1.0, w / W) * exp(-u.neb * D * 0.35));
    o.d = vec4<f32>(sd, W * 0.5 / pw, select(L + ez, -ez, e == 0u) / (W * 0.5), L / (W * 0.5));
    o.s = vec2<f32>(mix(i.a3.x, i.a3.y, k), mix(i.a3.z, i.a3.w, k));
    o.net = i.a2.w;
    return o;
}
@fragment fn fs_nas(i: NO) -> @location(0) vec4<f32> {
    let z = select(max(i.d.z - i.d.w, 0.0), -i.d.z, i.d.z < 0.0);
    if (u.ram < 0.5 && z * z + i.d.x * i.d.x > 1.02) { discard; }
    var a = 1.0;
    if (u.ram > 0.5 && u.ram < 1.5) { a = ss(-0.5, 0.5, abs(i.d.x) * i.d.y - i.d.y + u.spess * u.px * 0.8); }
    let k = corr(i.s.x, i.net);
    let x = 1.0 - abs(i.d.x);
    var c = i.c.rgb;
    if (u.ram < 0.5) { c *= 0.62 + 0.3 * ss(0.15, 0.7, x); }
    c += c * k * 1.5 + u.C[2].rgb * (k * 0.35 * x + punta(i.s.y));
    return vec4<f32>(mix(fondo(i.pos), c, i.c.a * mix(0.12, 1.0, a)), 1.0);
}

// ---- piazzole e spie ----
struct PO { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32>, @location(1) c: vec4<f32>, @location(2) @interpolate(flat) i: vec3<f32>, @location(3) @interpolate(flat) z: vec2<f32> };
@vertex fn vs_paz(@builtin(vertex_index) vi: u32, i: IP) -> PO {
    var o: PO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let t = ss(i.a2.w, i.a2.w + 0.03, u.pr) * (1.0 - ss(i.a2.w, i.a2.w + 0.03, u.er));
    if (t < 0.01) { return o; }
    let q = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let k = select(1.12, 2.6, i.a1.w > 2.5);
    let p = tr(i.a0.xyz, i.a0.w, i.a0.xyz, i.a2.z, 0.0);
    let v = ve(p.xyz + (u.ex.xyz * q.x * i.a1.x + u.ey.xyz * q.y * i.a1.y) * t * k * (1.0 + u.gd * 0.25 * select(0.0, 1.0, i.a1.w > 0.5)));
    o.pos = proj(v);
    o.q = q * k;
    o.c = vec4<f32>(tinta(i.a2.y, i.a2.z) * u.inte * (1.0 + p.w * 1.6), exp(-u.neb * mix(-v.z, u.dist, u.orto) * 0.35));
    o.i = vec3<f32>(i.a1.w, i.a2.x, h1(i.a2.z * 1.9 + 4.0));
    o.z = i.a1.xy;
    return o;
}
@fragment fn fs_paz(i: PO) -> @location(0) vec4<f32> {
    let l = length(i.q);
    let s = i.z / min(i.z.x, i.z.y);
    let m = select(0.12, 0.5, i.i.x > 1.5);
    let r = abs(i.q) * s - s + m;
    let d = select(length(max(r, vec2<f32>(0.0))) + min(max(r.x, r.y), 0.0) - m, l - 1.0, i.i.x < 0.5);
    let w = fwidth(d);
    let b = fondo(i.pos);
    if (i.i.x > 2.5) {
        let ac = mix(1.0, step(0.5, fract(u.tt * (0.6 + 2.0 * i.i.z) + i.i.z * 7.0)), u.lam);
        let g = exp(-l * l * 1.1) * ac;
        if (g < 0.03 && l > 1.0) { discard; }
        if (l < 1.0) { return vec4<f32>(u.C[2].rgb * (0.3 + 2.2 * ac), 1.0); }
        return vec4<f32>(b + u.C[2].rgb * g * 0.5, 1.0);
    }
    if (d > w * 0.5) { discard; }
    var f = 1.0;
    if (i.i.y > 0.0) { f = ss(-w, w, l - i.i.y); }
    if (u.ram > 0.5) { f *= ss(-2.2 * w, -1.2 * w, d); }
    return vec4<f32>(mix(b * 0.45, i.c.rgb * 0.85, f * i.c.a), 1.0);
}

// ---- facce ----
struct FO { @builtin(position) pos: vec4<f32>, @location(0) w: vec3<f32>, @location(1) c: vec4<f32>, @location(2) @interpolate(flat) om: f32 };
@vertex fn vs_fac(i: IP) -> FO {
    var o: FO;
    let p = tr(i.a0.xyz, i.a0.w, i.a1.xyz, i.a1.w, i.a2.z);
    let q = ve(p.xyz);
    let t = ss(i.a2.y, i.a2.y + 0.08, u.pr) * (1.0 - ss(i.a2.y, i.a2.y + 0.08, u.er));
    o.w = p.xyz;
    o.c = vec4<f32>(tinta(i.a2.x, i.a1.w) * (1.0 + p.w * 0.9), exp(-u.neb * mix(-q.z, u.dist, u.orto) * 0.35) * t);
    o.om = i.a2.w;
    o.pos = proj(q);
    if (t < 0.004) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    return o;
}
@fragment fn fs_fac(i: FO) -> @location(0) vec4<f32> {
    let n = normalize(cross(dpdx(i.w), dpdy(i.w)));
    let l = 0.35 + u.luc * abs(dot(n, u.lu.xyz)) * 0.8;
    var c = i.c.rgb * l;
    var r = u.riem;
    if (i.om < 0.5) { c = u.C[4].rgb * 0.8 + u.C[1].rgb * (0.12 + 0.22 * u.riem) * l; r = min(1.0, u.riem * 2.0); } else if (i.om > 1.5) { r = min(1.0, u.riem * 1.4 + 0.3); }
    return vec4<f32>(mix(fondo(i.pos), c * u.inte, r * i.c.a), 1.0);
}
@fragment fn fs_carta(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(tx(BG, smp, i.uv).rgb, 1.0); }
"#;
fn sorgente() -> String {
    let campi: String = CAMPI.iter().map(|k| format!("{k}: f32, ")).collect();
    format!("{}{}struct U {{ {campi}v0: vec4<f32>, v1: vec4<f32>, v2: vec4<f32>, eye: vec4<f32>, up: vec4<f32>, ex: vec4<f32>, ey: vec4<f32>, lu: vec4<f32>, C: array<vec4<f32>, 5>, on: array<vec4<f32>, 4>, Q: array<vec4<f32>, 16> }};{SH}", pagina::VS, pagina::BASE)
}
/// fondo e griglia sul piano del disegno, in prospettiva con lui
const SH_FONDO: &str = r#"
struct U { F: f32, asp: f32, orto: f32, dist: f32, grig: f32, grip: f32, grit: f32, px: f32, v0: vec4<f32>, v1: vec4<f32>, v2: vec4<f32>, eye: vec4<f32>, up: vec4<f32>, ex: vec4<f32>, ey: vec4<f32>, c1: vec4<f32>, c4: vec4<f32> };
fn li(p: vec2<f32>, w: vec2<f32>) -> f32 { let q = abs(fract(p - 0.5) - 0.5) / w; return 1.0 - min(1.0, min(q.x, q.y)); }
fn giu(v: vec3<f32>) -> vec3<f32> { return u.v0.xyz * v.x + u.v1.xyz * v.y + u.v2.xyz * v.z; }
@fragment fn fs_fondo(i: VOut) -> @location(0) vec4<f32> {
    let n = vec2<f32>(i.uv.x * 2.0 - 1.0, 1.0 - i.uv.y * 2.0);
    let k = vec2<f32>(n.x * u.asp, n.y) / u.F;
    let o0 = u.eye.xyz + giu(vec3<f32>(k * u.dist * u.orto, 0.0));
    let d = giu(vec3<f32>(k * (1.0 - u.orto), -1.0));
    var c = u.c4.rgb * (1.08 - 0.35 * dot(n, n) * 0.5);
    let a = dot(d, u.up.xyz);
    var t = -1.0;
    if (abs(a) > 1e-4) { t = -dot(o0, u.up.xyz) / a; }
    let h = o0 + d * t;
    let p = vec2<f32>(dot(h, u.ex.xyz), dot(h, u.ey.xyz)) / u.grip;
    let w = max(fwidth(p) * max(1.0, u.px), vec2<f32>(1e-5));
    if (u.grig > 0.0 && t > 0.0) {
        let fa = ss(0.55, 0.1, max(w.x, w.y)) * exp(-max(length(h) - 1.5, 0.0) * 0.7);
        let q = abs(fract(p - 0.5) - 0.5);
        let z = q / w;
        var l = li(p, w) * 0.6 + li(p / 5.0, w / 5.0 * 1.3);
        if (u.grit > 1.5) { l = max((1.0 - min(1.0, z.x)) * step(q.y, 0.12), (1.0 - min(1.0, z.y)) * step(q.x, 0.12)) * 1.3; } else if (u.grit > 0.5) { l = ss(1.8, 0.8, length(z)) * 1.4; }
        c += u.c1.rgb * l * fa * u.grig * 0.6;
    }
    return vec4<f32>(c, 1.0);
}
"#;
const FONDO: usize = 0;
const FINALE: usize = 1;
fn passi() -> Vec<pagina::Passo> {
    let mut v = vec![pagina::passo("fs_fondo", &[SH_FONDO], 0, F16)];
    v.extend(chiusa::passi("fn bg(p: vec2<f32>) -> vec3<f32> { return tx(D, smp, p).rgb; }\n", 3));
    v
}

// ---------- pipeline ----------

const ZF: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// quattro campioni per pixel; al 4K pieno uno, perche' li' costerebbero 400 MB a canale
fn campioni((w, h): (u32, u32)) -> u32 { if w.min(h) > 1440 { 1 } else { 4 } }
struct Penne { carta: wgpu::RenderPipeline, fac: wgpu::RenderPipeline, nas: wgpu::RenderPipeline, paz: wgpu::RenderPipeline, lin: wgpu::RenderPipeline, dietro: wgpu::RenderPipeline }
struct Tavolo { bgl: wgpu::BindGroupLayout, smp: wgpu::Sampler, uno: Penne, quattro: Penne }
impl Tavolo {
    fn new(d: &wgpu::Device) -> Self {
        let vis = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let ub = |binding, dinamico| wgpu::BindGroupLayoutEntry { binding, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dinamico, min_binding_size: None }, count: None };
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tavole"),
            entries: &[
                ub(0, false), ub(1, true),
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("tavole"), source: wgpu::ShaderSource::Wgsl(sorgente().into()) });
        let (l5, l3) = (wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4], wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4]);
        let (ist, ver) = (wgpu::VertexStepMode::Instance, wgpu::VertexStepMode::Vertex);
        use wgpu::{CompareFunction as C, PrimitiveTopology::{TriangleList, TriangleStrip}};
        let velo = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        };
        let pipe = |count: u32, vs, fs, buf: Option<wgpu::VertexBufferLayout>, topology, cmp, scrive, blend, bias| {
            let b: Vec<_> = buf.into_iter().map(Some).collect();
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs), layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &b },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: F16, blend, write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: ZF, depth_write_enabled: Some(scrive), depth_compare: Some(cmp), stencil: Default::default(), bias }),
                multisample: wgpu::MultisampleState { count, ..Default::default() }, multiview_mask: None, cache: None,
            })
        };
        let penne = |c: u32| {
            let (b5, b3) = (|| Some(wgpu::VertexBufferLayout { array_stride: 80, step_mode: ist, attributes: &l5 }), |step_mode| Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode, attributes: &l3 }));
            let z = wgpu::DepthBiasState::default();
            Penne {
                carta: pipe(c, "vs_full", "fs_carta", None, TriangleList, C::Always, false, None, z),
                // le facce stanno un filo piu' indietro dei loro spigoli
                fac: pipe(c, "vs_fac", "fs_fac", b3(ver), TriangleList, C::LessEqual, true, None, wgpu::DepthBiasState { constant: 30, slope_scale: 1.5, clamp: 0.0 }),
                nas: pipe(c, "vs_nas", "fs_nas", b5(), TriangleStrip, C::LessEqual, true, None, z),
                paz: pipe(c, "vs_paz", "fs_paz", b3(ist), TriangleStrip, C::LessEqual, true, None, z),
                lin: pipe(c, "vs_lin", "fs_lin", b5(), TriangleStrip, C::LessEqual, false, Some(velo), z),
                dietro: pipe(c, "vs_lin", "fs_lin", b5(), TriangleStrip, C::Greater, false, Some(velo), z),
            }
        };
        let l = wgpu::FilterMode::Linear;
        Self { smp: d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: l, min_filter: l, ..Default::default() }), uno: penne(1), quattro: penne(4), bgl }
    }
}

/// uniform per copia: otto copie, due volte (le parti nascoste)
const PASSO: usize = 256;
const COPIE: usize = 8;
/// quanti byte si caricano a fotogramma
const PEZZO: usize = 6_000_000;

/// disegno sulla scheda: tratti, nastri, piazzole, facce, e quanti sono
struct Foglio { vb: [wgpu::Buffer; 4], n: [u32; 4], forma: usize }
/// disegno che sale: dati, foglio, byte gia' mandati di ogni lista
struct Salita { d: [Vec<f32>; 4], f: Foglio, fatti: [usize; 4] }
impl Salita {
    fn new(device: &wgpu::Device, d: Disegno, forma: usize) -> Self {
        let d = [d.l, d.n, d.p, d.f];
        let vb = std::array::from_fn(|i| device.create_buffer(&wgpu::BufferDescriptor { label: Some("tavole"), size: (d[i].len() * 4).max(80) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        let n = [(d[0].len() / 20) as u32, (d[1].len() / 20) as u32, (d[2].len() / 12) as u32, (d[3].len() / 12) as u32];
        Self { d, f: Foglio { vb, n, forma }, fatti: [0; 4] }
    }
    /// manda al massimo `resta` byte; vero quando e' tutto su
    fn sali(&mut self, q: &wgpu::Queue, mut resta: usize) -> bool {
        for i in 0..4 {
            let b: &[u8] = bytemuck::cast_slice(&self.d[i]);
            let a = (self.fatti[i] + resta / 4 * 4).min(b.len());
            if a > self.fatti[i] { q.write_buffer(&self.f.vb[i], self.fatti[i] as u64, &b[self.fatti[i]..a]); }
            resta -= a - self.fatti[i];
            self.fatti[i] = a;
        }
        (0..4).all(|i| self.fatti[i] == self.d[i].len() * 4)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Fase { Disegna, Tieni, Cancella }

/// texture del canale: fondo a meta', profondita', e il quadro a quattro campioni
struct Tele { bg: Tx, prof: wgpu::TextureView, ms: Option<wgpu::TextureView>, fin: Chiusa }
impl Tele {
    fn new(d: &wgpu::Device, dis: (u32, u32)) -> Self {
        let n = campioni(dis);
        let t = |format, sample_count| d.create_texture(&wgpu::TextureDescriptor {
            label: Some("tavole"), size: wgpu::Extent3d { width: dis.0.max(1), height: dis.1.max(1), depth_or_array_layers: 1 }, mip_level_count: 1, sample_count, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        }).create_view(&Default::default());
        Self { bg: mk(d, (dis.0 / 2).max(4), (dis.1 / 2).max(4), F16), prof: t(ZF, n), ms: (n > 1).then(|| t(F16, n)), fin: Chiusa::new(d, dis) }
    }
}

struct Ch {
    dis: (u32, u32),
    te: Tele,
    ub: wgpu::Buffer,
    jb: wgpu::Buffer,
    chiedi: mpsc::Sender<Pianta>,
    arriva: mpsc::Receiver<(usize, Disegno)>,
    /// una richiesta e' nel thread; ne serve un'altra
    attesa: bool,
    vuole: bool,
    salita: Option<Salita>,
    pronto: Option<Foglio>,
    foglio: Option<Foglio>,
    /// cursori che hanno fatto l'ultimo disegno, e seme in piu' delle varianti a caso
    chi: Pianta,
    extra: f64,
    fase: Fase,
    tenuto: f64,
    /// quanto e' disegnato e quanto e' gia' cancellato
    pr: f64,
    er: f64,
    /// il prossimo disegno entra a foglio vuoto; o subito, al posto di questo
    pend: bool,
    viva: bool,
    z: [f32; MAXP],
    ts: f64,
    tp: f64,
    tcam: f64,
    oy: f64,
    or: f64,
    lg: f64,
    gt: f64,
    onde: Vec<[f64; 4]>,
    kick: f32,
    spettro: Spettro,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn ridisegna(&mut self) { if !self.pend { (self.fase, self.pr, self.er, self.tenuto) = (Fase::Disegna, 0.0, 0.0, 0.0); } }
    /// quello in viaggio non serve piu'
    fn entra(&mut self) { (self.pend, self.viva, self.vuole, self.salita, self.pronto) = (true, false, true, None, None); }
    fn altra(&mut self) { self.extra = 1000.0 + (self.caso.n() as f64 * 9e5).floor(); self.entra(); }
    fn cancella(&mut self) { if self.fase != Fase::Cancella { self.fase = Fase::Cancella; self.er = if self.pr < 0.02 { 1.05 } else { 0.0 }; } }
    fn salta(&mut self, p: &Tavole) { for k in CAM { self.z[Tavole::ix(k)] = p.g(k); } (self.oy, self.or) = (0.0, 0.0); }
    /// disegna, tieni, cancella
    fn ciclo(&mut self, p: &Tavole, s: f64) {
        let g = |k: &str| p.g(k) as f64;
        match self.fase {
            Fase::Disegna => { self.pr = (self.pr + s / g("cdur").max(0.1)).min(1.12); if self.pr >= 1.12 { (self.fase, self.tenuto) = (Fase::Tieni, 0.0); } }
            Fase::Tieni => {
                self.tenuto += s;
                if g("cicl") > 0.0 && self.tenuto > g("cten") && !self.viva { (self.fase, self.er) = (Fase::Cancella, 0.0); if g("cicl") > 1.0 { self.altra(); } }
            }
            Fase::Cancella => {
                self.er = (self.er + s / g("morf").max(0.05)).min(1.05);
                if self.er >= 1.05 {
                    if self.pend {
                        let Some(f) = self.pronto.take() else { return };
                        let cambia = self.foglio.as_ref().is_none_or(|x| x.forma != f.forma);
                        self.foglio = Some(f);
                        self.pend = false;
                        if cambia { self.salta(p); }
                    }
                    self.ridisegna();
                }
            }
        }
    }
}

pub struct Gpu {
    kit: Option<(Kit, Tavolo)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Tavolo)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
    /// prove: aspetta il disegno
    #[cfg(test)]
    pub in_fila: bool,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader tavole".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Tavolo::new(&dev))); });
        Self { kit: None, pronto, chans: HashMap::new(), spettro: None, #[cfg(test)] in_fila: false }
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Tavole, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, tav)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let ora = pianta(p);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size: usize| device.create_buffer(&wgpu::BufferDescriptor { label: Some("tavole"), size: size as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let ((chiedi, lavori), (pronta, arriva)) = (mpsc::channel::<Pianta>(), mpsc::channel());
            // finisce da solo quando il canale se ne va
            let _ = std::thread::Builder::new().name("disegno tavole".into()).spawn(move || while let Ok(p) = lavori.recv() { if pronta.send((p.forma, costruisci(&p))).is_err() { break; } });
            let mut caso = Caso::new(0x510E_527F ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits());
            Ch {
                dis, te: Tele::new(device, dis), ub: buf(NU * 4), jb: buf(PASSO * COPIE * 2), chiedi, arriva, attesa: false, vuole: true, salita: None, pronto: None, foglio: None, chi: ora, extra: 0.0,
                // il primo disegno entra appena pronto
                fase: Fase::Cancella, tenuto: 0.0, pr: 0.0, er: 1.05, pend: true, viva: false, z: p.v, ts: 0.0, tp: caso.n() as f64 * 50.0, tcam: caso.n() as f64 * 90.0, oy: 0.0, or: 0.0, lg: 0.0, gt: 0.0,
                onde: Vec::new(), kick: 1.0, spettro: Spettro::default(), tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd, caso,
            }
        });
        if c.dis != dis { c.dis = dis; c.te = Tele::new(device, dis); }

        // --- tempo ---
        let m = p.mods(ear);
        // i cursori che non sono un bersaglio non hanno spinta
        let mm = |k: &str| TARGETS.iter().position(|t| *t == k).map_or(0.0, |i| m[i] as f64);
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.tinte.insegui(p, p.g("dis2"), sec);
        let s0 = sec.min(0.05) as f64;
        // --- che cosa si disegna ---
        if c.chi != ora {
            c.extra = 0.0;
            let nuovo = (c.chi.forma, c.chi.seme) != (ora.forma, ora.seme);
            c.chi = ora;
            // un altro disegno aspetta il foglio vuoto, un ritocco si vede subito
            if nuovo { c.entra(); c.cancella(); } else { c.vuole = true; if !c.pend { c.viva = true; } }
        }
        // chi sta per cambiare disegno tiene ferma la camera: salta a foglio vuoto
        let fermi = c.fase == Fase::Cancella && c.pend;
        let k = 1.0 - (-s0 * 5.0).exp() as f32;
        for (i, q) in PARAMS.iter().enumerate() { if !(fermi && CAM.contains(&q.0)) { c.z[i] = if q.4 { p.v[i] } else { c.z[i] + (p.v[i] - c.z[i]) * k }; } }
        if c.cmd[1] != p.cmd[1] { c.altra(); c.cancella(); }
        if c.cmd[0] != p.cmd[0] || c.seq != p.seq { c.ridisegna(); }
        if c.cmd[2] != p.cmd[2] { c.salta(p); }
        (c.cmd, c.seq) = (p.cmd, p.seq);
        // una richiesta alla volta: se intanto i cursori si muovono, vale l'ultima
        if c.vuole && !c.attesa { c.attesa = c.chiedi.send(Pianta { seme: ora.seme + c.extra, ..ora }).is_ok(); c.vuole = false; }
        #[cfg(test)]
        let aspetta = self.in_fila && c.attesa;
        #[cfg(not(test))]
        let aspetta = false;
        if let Some((forma, d)) = if aspetta { c.arriva.recv().ok() } else { c.arriva.try_recv().ok() } {
            c.attesa = false;
            // a foglio vuoto entra solo l'ultimo chiesto
            if !(c.pend && c.vuole) { c.salita = Some(Salita::new(device, d, forma)); }
        }
        if c.salita.as_mut().is_some_and(|x| x.sali(queue, if aspetta { usize::MAX } else { PEZZO })) { c.pronto = c.salita.take().map(|x| x.f); }
        if c.viva && !c.pend && c.pronto.is_some() { c.foglio = c.pronto.take(); c.viva = c.vuole || c.attesa; }

        let z = c.z;
        let zg = |k: &str| z[Tavole::ix(k)] as f64;
        let gp = |k: &str| p.g(k) as f64;
        let s = s0 * gp("speed");
        c.ciclo(p, s);
        c.ts = (c.ts + s) % 1000.0;
        c.tp = (c.tp + s * (1.0 + mm("vel") * 3.0)) % 5000.0;
        c.gt = (c.gt + gp("giro") * s) % 360.0;
        c.oy = (c.oy + (zg("orb") + mm("rot") * 90.0) * s) % 360.0;
        c.or = (c.or + zg("gir") * s) % 360.0;
        c.lg = (c.lg + zg("lor") * s) % 360.0;
        c.tcam += s;
        for o in &mut c.onde { o[2] += s; }
        c.onde.retain(|o| o[2] < 3.5);
        let colpo = ear[3] > c.kick + 0.12;
        c.kick = ear[3];
        if colpo && p.g("dkick") as usize == ONDA && p.g("akick") > 0.0 {
            let mut q = || (c.caso.n() as f64 - 0.5) * 2.0;
            let o = [q(), q() * 0.6, 0.0, ear[3] as f64 * gp("akick") * 1.3];
            c.onde.push(o);
            if c.onde.len() > 8 { c.onde.remove(0); }
        }
        let (spe, sp) = c.spettro.fasce(&self.spettro, mm("spe") as f32);

        // --- camera ---
        let forma = c.foglio.as_ref().map_or(ora.forma, |f| f.forma);
        let piano = due(forma);
        let (up, ex, ey) = if piano { ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]) } else { ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]) };
        let rad = std::f64::consts::PI / 180.0;
        let (va, tc) = (zg("vaga"), c.tcam);
        let (sy, cy) = ((zg("yaw") + c.oy + va * 38.0 * (tc * 0.23).sin() + va * 14.0 * (tc * 0.61 + 1.0).sin()) * rad).sin_cos();
        let (se, ce) = ((zg("pit") + va * 20.0 * (tc * 0.19 + 2.0).sin()).clamp(-89.0, 89.0) * rad).sin_cos();
        let (sr, cr) = ((zg("rol") + c.or + va * 9.0 * (tc * 0.13 + 4.0).sin()) * rad).sin_cos();
        let (of, ri) = ([sy * ce, se, cy * ce], [cy, 0.0, -sy]);
        let al = [of[1] * ri[2] - of[2] * ri[1], of[2] * ri[0] - of[0] * ri[2], of[0] * ri[1] - of[1] * ri[0]];
        let v0: [f64; 3] = std::array::from_fn(|i| ri[i] * cr + al[i] * sr);
        let v1: [f64; 3] = std::array::from_fn(|i| al[i] * cr - ri[i] * sr);
        let dist = zg("dist") * (1.0 - (mm("zoom") * 0.38).min(0.75));
        let e = zg("esp");
        let mx = zg("mirx") + e * 1.05 * (tc * 0.17 + 1.3).sin() + e * 0.25 * (tc * 0.43).sin();
        let my = zg("miry") + e * 0.6 * (tc * 0.13 + 0.4).sin() + e * 0.15 * (tc * 0.37).sin();
        let qz = if matches!(forma, 7 | 9 | 11) { 0.22 } else { 0.0 };
        let sco = mm("scossa") * 0.06;
        let eye: [f64; 3] = std::array::from_fn(|i| of[i] * dist + (c.caso.n() as f64 - 0.5) * sco + ex[i] * mx + ey[i] * my + up[i] * qz);
        let (wf, hf) = (dis.0 as f64, dis.1 as f64);
        let asp = wf / hf;
        let ff = (asp * if piano { 0.58 } else { 0.8 }).min(1.0) / (zg("fov") * rad / 2.0).tan();
        let ((sa, ca), (sl, cl)) = (((zg("laz") + c.lg + mm("luce") * 80.0) * rad).sin_cos(), (zg("lel") * rad).sin_cos());
        let lu: [f64; 3] = std::array::from_fn(|i| v0[i] * sa * cl + v1[i] * sl + of[i] * ca * cl);

        // --- numeri ---
        let mut col = c.tinte.mix((gp("mix") + mm("mix")).min(1.0) as f32);
        let m = if citta(forma) { 0.0 } else if forma < 3 { 0.1 / col[16].max(col[17]).max(col[18]).max(0.1) } else { 1.0 };
        for x in &mut col[16..19] { *x *= m; }
        let px = wf.min(hf) / 1080.0 * 1.15;
        let mut u: Vec<f32> = CAMPI.iter().map(|k| match *k {
            "rx" => wf, "ry" => hf, "F" => ff, "asp" => asp, "dist" => dist, "spe" => if spe > 0.0 { 1.0 } else { 0.0 }, "gd" => mm("gdim") * 0.45, "ga" => mm("alt") * 1.5, "stac" => zg("stac") * (1.0 + mm("stac") * 1.1),
            "pr" => c.pr - mm("dis").min(0.95) * c.pr.min(1.0), "er" => c.er, "gcol" => mm("gcol"), "inte" => zg("inte") * (1.0 + mm("inte") * 1.2), "tt" => c.ts, "spess" => zg("spess") * (1.0 + mm("spess") * 2.5), "px" => px,
            "imp" => (zg("imp") + mm("imp") * 0.6).min(1.0), "lun" => zg("impl"), "impf" => zg("impf") * (1.0 + mm("imp") * 1.2), "tp" => c.tp, "rams" => zg("rams") * (1.0 + mm("rams") * 1.2), // citta' a sole linee: l'audio non riempie le facce
            "riem" => if citta(forma) && gp("riem") < 0.01 { zg("riem") } else { (zg("riem") + mm("riem") * 0.8).min(1.0) },
            k => zg(k),
        } as f32).collect();
        let v4 = |v: [f64; 3]| [v[0] as f32, v[1] as f32, v[2] as f32, 0.0];
        for v in [v0, v1, of, eye, up, ex, ey, lu] { u.extend(v4(v)); }
        u.extend_from_slice(&col[..20]);
        for i in 0..4 { u.extend(c.onde.iter().rev().nth(i).unwrap_or(&[0.0; 4]).map(|x| x as f32)); }
        u.extend_from_slice(&sp);
        debug_assert_eq!(u.len(), NU);
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&u));
        let copie = (gp("copie") as usize).clamp(1, COPIE);
        let mut jj = vec![0f32; PASSO / 4 * COPIE * 2];
        for i in 0..copie { for nas in 0..2 { let (s, k) = (i as f64 * std::f64::consts::TAU / copie as f64).sin_cos(); jj[(i + nas * COPIE) * PASSO / 4..][..3].copy_from_slice(&[k as f32, s as f32, nas as f32]); } }
        queue.write_buffer(&c.jb, 0, bytemuck::cast_slice(&jj));

        // --- fondo, solidi, tratti ---
        let te = &c.te;
        let mut b: Vec<f32> = [ff, asp, zg("orto"), dist, zg("grig") * (1.0 + mm("grig") * 3.0), zg("grip"), gp("grit"), px].map(|x| x as f32).to_vec();
        for v in [v0, v1, of, eye, up, ex, ey] { b.extend(v4(v)); }
        b.extend_from_slice(&col[4..8]);
        b.extend_from_slice(&col[16..20]);
        kit.pass(g, FONDO, &te.bg.view, &[], &b);
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None, layout: &tav.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: c.ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &c.jb, offset: 0, size: std::num::NonZeroU64::new(16) }) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&te.bg.view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&tav.smp) },
            ],
        });
        {
            let pen = if te.ms.is_some() { &tav.quattro } else { &tav.uno };
            let (view, resolve_target, store) = match &te.ms { Some(m) => (m, Some(&te.fin.s.view), wgpu::StoreOp::Discard), None => (&te.fin.s.view, None, wgpu::StoreOp::Store) };
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tavole"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &te.prof, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            r.set_pipeline(&pen.carta);
            r.set_bind_group(0, &bg, &[0]);
            r.draw(0..3, 0..1);
            if let Some(f) = c.foglio.as_ref().filter(|_| c.er < 1.05 && c.pr > 0.0) {
                let mut batti = |pipe: &wgpu::RenderPipeline, l: usize, copia: usize, nas: usize| {
                    if f.n[l] == 0 { return; }
                    r.set_pipeline(pipe);
                    r.set_vertex_buffer(0, f.vb[l].slice(..));
                    r.set_bind_group(0, &bg, &[((copia + nas * COPIE) * PASSO) as u32]);
                    if l == 3 { r.draw(0..f.n[l], 0..1); } else { r.draw(0..4, 0..f.n[l]); }
                };
                let nasc = gp("nasc") as usize;
                for i in 0..copie {
                    if nasc > 0 { batti(&pen.fac, 3, i, 0); }
                    batti(&pen.nas, 1, i, 0);
                    batti(&pen.paz, 2, i, 0);
                }
                if nasc == 1 { for i in 0..copie { batti(&pen.dietro, 0, i, 1); } }
                for i in 0..copie { batti(&pen.lin, 0, i, 0); }
            }
        }
        let (im, iq) = p.inversione(mm("inv") as f32);
        let (sd, tcam, gt) = (c.caso.n() as f64 * 99.0, c.tcam, c.gt);
        let Tele { bg, fin, .. } = &mut c.te;
        fin.finisci(kit, g, FINALE, Some(bg), &Fine { z: &zg, p: &gp, m: &mm, s: s0, tcam, gt, sd, fondo: [0.0; 4], im: im as f64, iq: iq as f64, bianchi: [0.0, 0.0, 0.0, 1.0] });
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.te.fin.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parametri() {
        let mut p = Tavole::default();
        assert_eq!((p.g("forma"), p.g("dist"), p.g("sciaz"), p.g("pas")), (0.0, 2.6, 0.985, 70.0));
        // il generatore porta la sua inquadratura, tranne quel che dice il messaggio
        p.apply(&json!({ "forma": 3, "dist": 2 }));
        assert_eq!((p.g("yaw"), p.g("dist"), p.g("fuoco"), p.g("orb")), (-32.0, 2.0, 3.1, 4.0));
        p.apply(&json!({ "forma": 7 }));
        assert_eq!((p.g("orto"), p.g("dist"), p.g("orb")), (1.0, 3.2, 0.0));
        p.apply(&json!({ "forma": 4, "yaw": 10, "variante": true }));
        assert_eq!((p.g("orto"), p.g("yaw"), p.cmd), (1.0, 10.0, [0, 1, 0, 0]));
        // blur e mosh si accendono da soli quando servono
        p.apply(&json!({ "blu": 6, "dkick": 25 }));
        assert_eq!((p.g("onb"), p.g("onm")), (1.0, 1.0));
        let mut q = Tavole::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col), (p.v, p.col));
        assert_eq!((TARGETS[SPE], TARGETS[ONDA], TARGETS[25], TARGETS[26]), ("spe", "onda", "mos", "blu"));
        assert!(PARAMS.len() <= MAXP);
        for c in CAMPI { assert!(PARAMS.iter().any(|q| q.0 == c) || ["rx", "ry", "F", "asp", "spe", "gd", "ga", "pr", "er", "gcol", "tt", "px", "lun", "tp"].contains(&c), "{c}"); }
        assert_eq!(CAMPI.len() % 4, 0);
    }

    #[test]
    fn shader_validi() {
        let mut v = vec![("tavole", sorgente())];
        v.extend(passi().into_iter().map(|p| (p.fs, p.src)));
        for (n, s) in v {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
    }
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_tavole -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    /// il giro del foglio: disegna, tieni, cancella, variante; il generatore nuovo entra a foglio vuoto
    #[test]
    #[ignore]
    fn giro_tavole() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        g.in_fila = true;
        let mut p = Tavole::default();
        p.apply(&json!({ "forma": 4, "cdur": 0.5, "cten": 0.5, "morf": 0.2, "speed": 1 }));
        let mut t = 1.0f32;
        let mut vai = |g: &mut Gpu, p: &Tavole, sec: f32| {
            for _ in 0..(sec * 60.0) as u32 {
                g.begin();
                let mut enc = dev.create_command_encoder(&Default::default());
                g.frame(&dev, &q, &mut enc, 0, p, &[0.0; 4], t, (320, 180));
                q.submit([enc.finish()]);
                t += 1.0 / 60.0;
            }
            let c = &g.chans[&0];
            (c.fase, c.foglio.as_ref().map(|f| f.forma), c.extra > 0.0, c.pend)
        };
        assert_eq!(vai(&mut g, &p, 0.3), (Fase::Disegna, Some(4), false, false));
        assert_eq!(vai(&mut g, &p, 0.6), (Fase::Tieni, Some(4), false, false));
        // dopo la pausa cancella e passa a una variante
        assert_eq!(vai(&mut g, &p, 0.6), (Fase::Disegna, Some(4), true, false));
        // ritocco: resta sul foglio
        p.apply(&json!({ "stanze": 20 }));
        let n = g.chans[&0].foglio.as_ref().unwrap().n;
        vai(&mut g, &p, 0.1);
        assert_ne!(g.chans[&0].foglio.as_ref().unwrap().n, n);
        // generatore nuovo: prima si cancella, e la camera salta solo a foglio vuoto
        p.apply(&json!({ "forma": 9, "cicl": 0 }));
        let x = vai(&mut g, &p, 0.1);
        assert_eq!((x, g.chans[&0].z[Tavole::ix("pit")]), ((Fase::Cancella, Some(4), false, true), 0.0));
        let x = vai(&mut g, &p, 0.3);
        assert_eq!((x, g.chans[&0].z[Tavole::ix("pit")]), ((Fase::Disegna, Some(9), false, false), 36.0));
        assert_eq!(vai(&mut g, &p, 2.0).0, Fase::Tieni);
    }

    #[test]
    #[ignore]
    fn misura_tavole() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        g.in_fila = true;
        for (name, v) in [
            ("scheda", json!({})), ("scheda 3D", json!({ "forma": 1, "nic": 6, "pas": 90 })), ("pianta", json!({ "forma": 4 })), ("edificio", json!({ "forma": 7, "piani": 12 })), ("citta'", json!({ "forma": 9 })),
            ("citta' al massimo", json!({ "forma": 9, "dens": 1, "det": 1 })), ("citta', sfocata", json!({ "forma": 9, "sfoc": 1, "dist": 1.5 })), ("citta', nascoste, 5 copie", json!({ "forma": 9, "nasc": 1, "copie": 5 })), ("tavola, 4K pieno", json!({ "forma": 10, "res": 3 })),
        ] {
            let mut p = Tavole::default();
            p.apply(&v);
            p.apply(&json!({ "cdur": 0.2, "cicl": 0 }));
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
            serie(20);
            let best = (0..3).map(|_| serie(12)).fold(f64::MAX, f64::min);
            eprintln!("tavole {name:26} 3840x2160 {best:6.2} ms, tratti e nastri e piazzole e vertici {:?}", g.chans[&0].foglio.as_ref().unwrap().n);
        }
    }
}
