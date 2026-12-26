//! Tessuto Corde (26/12/2026): la pagina "Tessuto Corde" di Mauro (plancia/regia/gen/corde.html)
//! portata nel motore come generatore "corde2". Ventagli di corde tese in un cerchio (o in una
//! cornice che cambia): dieci figure che passano una nell'altra, nodi che si muovono in otto modi,
//! corde con rilievo e trefoli, camera in 3D; poi specchio, blur, scia, mosh, separazione RGB,
//! bagliore. Le vecchie "Corde cinetiche" (corde.rs) restano com'erano, con la loro chiave.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "corde2" in ch.set). L'audio viene dalle
//! bande del motore (niente snare) e parte a zero. Non ci sono "Segui dito o mouse", SVG e "comandi
//! a colpi". I rimbalzi della gravita' e gli scatti seguono i colpi finche' ne arrivano.
//!
//! Rispetto alla pagina, a parita' d'immagine: tutti gli strati (fino a otto) in un disegno solo; con
//! lo specchio si disegna solo la meta' (o il quarto) che si vede; una corda che si sta tessendo e'
//! corta davvero, invece di scartare i pixel; la separazione senza sbavatura fa tre letture e non 27;
//! le corde si disegnano in un formato piu' leggero. Il fuori fuoco cambia lungo la corda (nella pagina
//! vale quello di un capo solo), e si vedono tutti i ventagli e le corde pizzicate: la pagina manda male
//! l'elenco delle corde pizzicate allo shader, cosi' perde il primo ventaglio e "pizzica" non fa nulla.

use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Passo, Tinte, Tx, MAXP};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 85] = [
    // Figura. forma: 0 tutte in sequenza, 1-9, 10 libera; ton: 0 piena, 1 tonda
    n("forma", 0.0, 0.0, 10.0), f("morf", 21.0, 0.0, 30.0), f("hold", 3.0, 0.0, 30.0), n("fans", 6.0, 2.0, 48.0), n("lines", 36.0, 8.0, 400.0),
    n("ton", 0.0, 0.0, 1.0), f("lA", 120.0, 10.0, 360.0), f("lD", 144.0, -180.0, 180.0), f("lR", 0.6, 0.0, 1.0),
    // Corde
    f("width", 1.0, 0.1, 8.0), f("white", 0.06, 0.0, 1.0), f("sfuc", 0.0, 0.0, 1.0), f("hue", 0.0, -1.0, 1.0), f("tondo", 0.0, 0.0, 1.0), f("laz", -40.0, -180.0, 180.0),
    f("sci", 0.6, 0.0, 2.0), f("tre", 0.0, 0.0, 1.0), f("passo", 3.0, 0.5, 12.0), f("som", 0.0, 0.0, 1.0), f("inte", 1.0, 0.1, 3.0),
    // Nodi
    f("breath", 0.0, 0.0, 1.0), f("wave", 0.5, 0.0, 1.0), f("orbit", 0.0, 0.0, 1.0), f("wander", 0.0, 0.0, 1.0), f("spring", 0.0, 0.0, 1.0), f("burst", 0.0, 0.0, 1.0),
    f("grav", 0.0, 0.0, 1.0), f("snap", 0.0, 0.0, 1.0),
    // Linee
    f("fan", 0.0, 0.0, 1.0), f("drift", 0.3, -1.0, 1.0), f("weave", 0.0, 0.0, 1.0), f("pluck", 0.0, 0.0, 1.0), f("pulse", 0.0, 0.0, 1.0), f("frame", 0.0, 0.0, 1.0), f("harp", 0.0, 0.0, 1.0),
    // Movimento e camera. spec: 0 nessuno, 1 destra e sinistra, 2 alto e basso, 3 quattro parti
    f("rot", 0.15, -1.0, 1.0), f("tunnel", 0.0, -1.0, 1.0), f("twin", 0.0, 0.0, 1.0), f("deep", 0.0, 0.0, 1.0), f("stretch", 0.0, 0.0, 1.0), f("zoom", 0.96, 0.2, 4.0),
    f("yaw", 0.0, -180.0, 180.0), f("pit", 0.0, -85.0, 85.0), f("dist", 2.6, 1.5, 8.0), f("orb", 0.0, -60.0, 60.0), f("vaga", 0.0, 0.0, 1.0), f("neb", 0.0, 0.0, 3.0), n("spec", 0.0, 0.0, 3.0),
    // RGB e mosh (onm = la spunta della pagina)
    f("sep", 0.0, 0.0, 60.0), f("sepa", 90.0, -180.0, 180.0), f("sepv", 0.7, 0.0, 2.0), n("onm", 0.0, 0.0, 1.0), f("mos", 0.0, 0.0, 1.0), f("mosb", 16.0, 4.0, 96.0),
    // Blur (onb = la spunta). blut: 0 uniforme, 1 direzionale, 2 zoom
    n("onb", 0.0, 0.0, 1.0), n("blut", 0.0, 0.0, 2.0), f("blu", 0.0, 0.0, 60.0), f("blua", 0.0, -180.0, 180.0), f("blud", 0.0, 0.0, 3.0), f("bluf", 1.0, 0.4, 2.0), f("sfu", 1.0, 0.0, 1.0),
    // Scia e bagliore
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 1.0, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.0, 0.0, 2.0), f("nucleo", 0.0, 0.0, 1.0),
    // Colore. inv: 0 nessuna, 1 negativo, 2 tinta complementare, 3 solo luce
    n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0), f("sat", 1.0, 0.0, 2.0), f("contr", 1.0, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0),
    // Palette, velocita' generale
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("speed", 1.0, 0.0, 3.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 25.0), f("abass", 0.0, 0.0, 1.0), n("dmid", 18.0, 0.0, 25.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 7.0, 0.0, 25.0), f("ahigh", 0.0, 0.0, 1.0), n("dkick", 5.0, 0.0, 25.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 26] = [
    "", "nodi", "vel", "spe", "onda", "piz", "imp", "wid", "hue", "sci", "inte", "bia", "fan", "prof", "str", "sep", "mos", "zoom", "rot", "scossa", "bag", "scia", "tinta", "inv", "mix", "blu",
];
/// "Spettro sulle corde"
pub const SPE: usize = 3;
const ONDA: usize = 4;
fn ti(k: &str) -> usize { TARGETS.iter().position(|t| *t == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// otto tinte e il fondo
    const COL_A: &'static [&'static str] = &["#ff0000", "#ff6a00", "#ffe600", "#22ff00", "#00ffa8", "#0000ff", "#aa00ff", "#ff00ff", "#000000"];
    const COL_B: &'static [&'static str] = &["#00ffff", "#00ccff", "#0099ff", "#5544ff", "#9944ff", "#dd33ff", "#ff00cc", "#ff0077", "#000000"];
    const CMD: &'static [&'static str] = &["taglio", "onda"];
    /// come la pagina: chi alza il blur o il mosh (anche con un preset, o puntandoci l'audio) accende
    /// la sua spunta. Se il messaggio dice gia' com'e' la spunta (stato salvato) vale quella
    fn dopo(o: &Map<String, Value>, v: &mut [f32]) {
        let x = |k: &str| o.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
        for (spunta, chiavi, t) in [("onb", &["blu", "blud"][..], "blu"), ("onm", &["mos"][..], "mos")] {
            let audio = ["dbass", "dmid", "dhigh", "dkick"].iter().any(|k| x(k) as usize == ti(t));
            if !o.contains_key(spunta) && (audio || chiavi.iter().any(|k| x(k) > 0.0)) { v[Corde2::ix(spunta)] = 1.0; }
        }
    }
}
pub type Corde2 = Pag<D>;

/// linee e ventagli massimi, come nella pagina; strati massimi (figura, doppio strato, tunnel)
const NJ: u32 = 512;
const NSM: usize = 48;
const COPIE: usize = 8;
/// pezzi di una corda quando si piega
const SEG: u32 = 32;
/// storia dello spettro: 256 righe da 64 fasce, 40 al secondo
const NS: usize = 256;
const SB: usize = 64;
/// numeri di uno strato: due vec4 (scala e centro del tunnel, trasparenza; giro) poi due per ventaglio
const STRATO: usize = 2 + NSM * 2;

/// numeri dello shader, uno per nome; poi quattro onde d'urto e nove colori
const CAMPI: [&str; 44] = [
    "W", "H", "rx", "ry", "cyc", "cys", "cpc", "cps", "fA", "fp", "nl", "ns", "dri", "drv", "frame", "harp", "strx", "ton", "vis", "dist", "wt", "wh", // geometria
    "lw", "hue", "white", "neb", "blud", "fu", "imp", "pulse", "spe", "head", "ki", "sfuc", "tondo", "sci", "tre", "passo", "som", "inte", "lx", "ly", "nonde", "z",
];
const NU: usize = CAMPI.len() + (4 + 9) * 4;

/// un punto della texture = una corda: i due estremi sullo schermo. Righe: strato per strato
const SH_COR: &str = r#"
@group(0) @binding(1) var<storage, read> N: array<vec4<f32>>;
const PI = 3.14159265;
fn poly(e: f32, k: f32) -> f32 { let a = 2.0 * PI / k; return 1.15 * cos(PI / k) / cos(md(e, a) - PI / k); }
fn rho(e: f32) -> f32 {
    return mix(1.0, mix(poly(e + PI / 4.0, 4.0), poly(e, 3.0), 0.5 + 0.5 * sin(u.wt * 0.12)) + 0.07 * sin(5.0 * e + u.wt * 0.8), u.frame);
}
fn bo(a: vec2<f32>, d: vec2<f32>, t: f32) -> f32 { let p = a + d * t; return length(p) - rho(atan2(p.x, -p.y)); }
// dove la corda esce dal cerchio (o dalla cornice)
fn hit(a: vec2<f32>, d: vec2<f32>) -> f32 {
    let l = dot(d, d);
    let b = dot(a, d);
    let q = b * b - l * (dot(a, a) - 1.0);
    if (u.frame <= 0.0) { if (q > 0.0) { return (-b + sqrt(q)) / l; } return 1.0; }
    let T = 2.6 / sqrt(l);
    var lo = 0.0;
    var dentro = false;
    for (var i = 1; i <= 20; i++) {
        let t = T * f32(i) / 20.0;
        if (bo(a, d, t) < 0.0) { dentro = true; }
        else if (dentro) {
            var hi = t;
            for (var k = 0; k < 9; k++) { let m = (lo + hi) * 0.5; if (bo(a, d, m) < 0.0) { lo = m; } else { hi = m; } }
            return hi;
        }
        lo = t;
    }
    return 1.0;
}
fn pt(p: vec2<f32>, e: vec4<f32>, tun: vec4<f32>, turn: vec2<f32>) -> vec3<f32> {
    var q = vec3<f32>(p.x * e.x, p.y, p.x * e.y);
    q = vec3<f32>(q.x, q.y * e.z - q.z * e.w, q.y * e.w + q.z * e.z);
    q = vec3<f32>(vec2<f32>(q.x * turn.x - q.y * turn.y, q.x * turn.y + q.y * turn.x) * vec2<f32>(u.strx, 1.0 / u.strx), q.z);
    q = vec3<f32>(q.x * u.cyc + q.z * u.cys, q.y, -q.x * u.cys + q.z * u.cyc);
    q = vec3<f32>(q.x, q.y * u.cpc - q.z * u.cps, q.y * u.cps + q.z * u.cpc);
    let c = tun.yz + (q.xy - tun.yz) * tun.x;
    let iz = 1.0 / max(0.25, u.dist + q.z);
    return vec3<f32>(c * u.dist * iz * vec2<f32>(u.rx, u.ry) + vec2<f32>(u.W, u.H) * 0.5, iz);
}
struct CO { @location(0) a: vec4<f32>, @location(1) b: vec4<f32> };
@fragment fn fs_cor(i0: VOut) -> CO {
    var o: CO;
    let j = floor(i0.pos.x);
    let riga = i32(i0.pos.y);
    let S = i32(u.ns);
    let base = riga / S * STRATO;
    let si = riga % S;
    let s = f32(si);
    let n = N[base + 2 + si];
    let n2 = N[base + 50 + si];
    let tun = N[base];
    let turn = N[base + 1].xy;
    let uu = (j + u.dri) / u.nl * 2.0 - 1.0;
    let e = u.fp + s * u.fA + uu * n.z * u.fA * 0.5;
    var a = vec2<f32>(sin(e), -cos(e));
    if (u.frame > 0.0) { a *= rho(e); }
    let hy = -tanh(cos(e) * 5.0);
    if (u.harp > 0.0) { a = mix(a, vec2<f32>(sin(e) * 1.15 + u.wh, hy), u.harp); }
    let d = n.xy - a;
    if (dot(d, d) < 1e-9) { return o; }
    var m = 1.0;
    if (u.ton > 0.5) {
        m = hit(a, d);
        if (u.harp > 0.0 && abs(d.y) > 1e-4) {
            let th = (-select(-1.0, 1.0, hy >= 0.0) - a.y) / d.y;
            if (th > 0.0) { m = mix(m, th, u.harp); }
        }
    }
    var A = pt(a, n2, tun, turn);
    var B = pt(a + d * m, n2, tun, turn);
    let v = B - A;
    if (length(v.xy) < 1e-3) { return o; }
    if (u.ton < 0.5) {
        // piena: la corda continua fino ai bordi del quadro
        let scr = vec2<f32>(u.W, u.H);
        var lo = -1e9;
        var hi = 1e9;
        let pad = 0.02 * u.H;
        let g = (-pad - A.xy) / v.xy;
        let h = (scr + pad - A.xy) / v.xy;
        if (abs(v.x) < 1e-5) { if (A.x < -pad || A.x > scr.x + pad) { return o; } } else { lo = max(lo, min(g.x, h.x)); hi = min(hi, max(g.x, h.x)); }
        if (abs(v.y) < 1e-5) { if (A.y < -pad || A.y > scr.y + pad) { return o; } } else { lo = max(lo, min(g.y, h.y)); hi = min(hi, max(g.y, h.y)); }
        if (lo >= hi) { return o; }
        B = A + v * hi;
        A = A + v * lo;
        A.z = clamp(A.z, 0.12, 1.2);
        B.z = clamp(B.z, 0.12, 1.2);
    }
    let part = clamp(u.vis * (u.nl + 1.0) - j, 0.0, 1.0);
    if (part <= 0.0) { return o; }
    o.a = vec4<f32>(A.xy, B.xy);
    o.b = vec4<f32>(A.z, B.z, uu, part);
    return o;
}
"#;

/// il nastro di ogni corda, con curva, spettro e onde
const SH_FUN: &str = r#"
@group(0) @binding(1) var<storage, read> N: array<vec4<f32>>;
@group(0) @binding(2) var A: texture_2d<f32>;
@group(0) @binding(3) var B: texture_2d<f32>;
@group(0) @binding(4) var<storage, read> Q: array<f32>;
struct FO {
    @builtin(position) pos: vec4<f32>,
    // distanza dall'asse, posto lungo la corda, spessore, lunghezza
    @location(0) k: vec4<f32>,
    // verso della corda, profondita', fuori fuoco
    @location(1) d: vec4<f32>,
    // inizio e larghezza dell'impulso, trasparenza
    @location(2) @interpolate(flat) kb: vec3<f32>,
    @location(3) @interpolate(flat) col: vec3<f32>,
};
fn fascia(c: i32, g: i32) -> f32 { return Q[g * 64 + c]; }
@vertex fn vs_fun(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> FO {
    var o: FO;
    o.pos = vec4<f32>(9.0, 9.0, 9.0, 1.0);
    let n = i32(u.nl);
    let S = i32(u.ns);
    let strato = i32(ii) / (n * S);
    let i = i32(ii) % (n * S);
    let r = i / S;
    let s = i % S;
    // dal centro del ventaglio verso i lati
    let j = select(n / 2 - 1 - r / 2, n / 2 + r / 2, (r & 1) == 0);
    if (j < 0 || j >= n) { return o; }
    let e = vec2<i32>(j, strato * S + s);
    let b = textureLoad(B, e, 0);
    if (b.w <= 0.0) { return o; }
    let a = textureLoad(A, e, 0);
    let sf = f32(s);
    let jf = f32(j);
    let t = f32(vi >> 1u) / u.ki * b.w;
    let sd = f32(vi & 1u) * 2.0 - 1.0;
    let L = length(a.zw - a.xy);
    let v = (a.zw - a.xy) / L;
    let nn = vec2<f32>(-v.y, v.x);
    let bend = N[strato * STRATO + 2 + s].w * sin(u.wt * 26.0 + jf * 0.35) * 2.0;
    var off = 2.0 * t * (1.0 - t) * bend;
    let dof = 2.0 * (1.0 - 2.0 * t) * bend / L;
    if (u.spe > 0.0) {
        let x = t * 30.0;
        let c = i32(x);
        let g = i32(md(u.head - sf * 5.0, 256.0));
        off += u.H * 0.09 * u.spe * mix(fascia(c * 2, g), fascia(min(c * 2 + 2, 63), g), ss(0.0, 1.0, x - f32(c))) * sin(t * 40.0 + u.wt * 7.0 + sf * 2.0) * sin(t * 3.14159);
    }
    var p = a.xy + v * L * t + nn * off;
    for (var w = 0; w < i32(u.nonde); w++) {
        let on = u.on[w];
        let q = p - vec2<f32>(u.W, u.H) * 0.5 - on.xy * u.H * 0.22;
        let d = length(q) / u.H;
        let g = (d - on.z * 0.9) * 9.0;
        p += q / max(d * u.H, 1.0) * u.H * 0.09 * on.w * exp(-g * g) * exp(-on.z * 1.3) * ss(0.0, 0.08, on.z);
    }
    let iz = mix(b.x, b.y, t);
    let per = iz * u.dist;
    let w = u.lw * mix(1.0, per, 0.85);
    let coc = u.blud * min(abs(1.0 - u.fu * per), 1.6) * u.H * 0.012;
    let id = md(jf - floor(u.drv), 997.0) * 0.618034 + sf * 0.37;
    let hh = fract(id * 7.13);
    let pu = step(hh, u.imp) * step(1e-4, u.imp);
    // la copertura finisce qui: oltre sarebbero pixel vuoti
    let ww = w * (1.0 + 1.6 * pu) * 0.5 + max(0.5, coc * 0.8);
    let tn = normalize(v + nn * dof);
    p += vec2<f32>(-tn.y, tn.x) * sd * ww;
    var c = md(abs(b.z) * 8.0 + u.hue, 16.0);
    if (c >= 8.0) { c = 15.999 - c; }
    o.col = u.C[i32(c)].rgb;
    if (fract(id) < u.white) { o.col = vec3<f32>(0.86); }
    else if (u.sfuc > 0.0) {
        let x = clamp(c - 0.5, 0.0, 6.999);
        let y = i32(x);
        o.col = mix(o.col, mix(u.C[y].rgb, u.C[y + 1].rgb, fract(x)), u.sfuc);
    }
    o.k = vec4<f32>(sd * ww, t, w, t * L);
    o.d = vec4<f32>(tn, iz, coc);
    o.kb = vec3<f32>(select(-9.0, fract(u.wt * 0.45 * (0.6 + hh * 0.8) + hh * 5.0), pu > 0.0), 0.05 + 0.04 * hh, N[strato * STRATO].w);
    // la pagina ha la y in su: la riga 0 della texture e' in basso
    o.pos = vec4<f32>(p.x / u.W * 2.0 - 1.0, p.y / u.H * 2.0 - 1.0, 0.0, 1.0);
    return o;
}
@fragment fn fs_fun(i: FO) -> @location(0) vec4<f32> {
    let k = i.k;
    let pu = pow(max(sin(3.14159 * clamp((k.y - i.kb.x) / i.kb.y, 0.0, 1.0)), 0.0), 1.5);
    let w = k.z * (1.0 + 1.6 * pu) * 0.5;
    let c = i.d.w;
    let sm = max(1.0, c * 1.6);
    var cov = clamp((w + 0.5 * sm - abs(k.x)) / sm, 0.0, 1.0);
    if (c > 0.5) { cov = cov * cov * (3.0 - 2.0 * cov) * w / (w + c * 0.55); }
    cov *= min(1.0, k.z / 0.8);
    if (cov <= 0.002) { discard; }
    var cc = i.col * mix(1.0, 1.15, pu);
    if (u.tondo > 0.0) {
        let y = clamp(k.x / max(w, 0.6), -1.0, 1.0);
        let nz = sqrt(1.0 - y * y);
        let l = dot(vec2<f32>(-i.d.y, i.d.x), vec2<f32>(u.lx, u.ly));
        var df = max(0.0, y * l * 0.75 + nz * 0.7);
        var sp = pow(max(0.0, y * l * 0.55 + nz * 0.83), 24.0);
        if (u.tre > 0.0) {
            let f = fract(k.w / max(w * u.passo, 1.0) + y * 1.1);
            let g = 2.0 * f - 1.0;
            let st = sqrt(max(0.0, 1.0 - g * g));
            df *= mix(1.0, 0.25 + 0.95 * st, u.tre);
            sp *= mix(1.0, ss(0.55, 1.0, st) * 1.3, u.tre);
        }
        cc = mix(cc, i.col * (0.1 + 1.05 * df) + (i.col * 0.75 + 0.12) * sp * u.sci, u.tondo * ss(0.8, 2.2, k.z));
    }
    let al = i.kb.z * cov * mix(1.0, mix(0.45, 1.0, pu), u.pulse);
    cc *= u.inte * exp(-u.neb * max(0.0, 1.0 / (i.d.z * u.dist) - 0.72) * 2.2);
    return vec4<f32>(cc * al, al * (1.0 - u.som));
}
"#;

/// specchio: si tiene la meta' (o il quarto) buona e la si ripete
const SH_SPE: &str = r#"
struct U { mo: f32, a: f32, b: f32, c: f32 };
@fragment fn fs_spe(i: VOut) -> @location(0) vec4<f32> {
    var v = i.uv;
    if (u.mo != 2.0) { v.x = 0.5 + abs(v.x - 0.5); }
    if (u.mo > 1.5) { v.y = 0.5 + abs(v.y - 0.5); }
    return tx(A, smp, v);
}
"#;
const SH_BLU: &str = r#"
struct U { rx: f32, ry: f32, r: f32, tp: f32, an: f32, px: f32, gi: f32, z: f32 };
@fragment fn fs_blu(i: VOut) -> @location(0) vec4<f32> {
    let res = vec2<f32>(u.rx, u.ry);
    let R = u.r;
    let c = tx(A, smp, i.uv).rgb;
    if (R < 0.4) { return vec4<f32>(c, 1.0); }
    var s = min(c, vec3<f32>(6.0));
    var w = 1.0;
    let dir = vec2<f32>(cos(u.an), sin(u.an)) * R / res;
    let zo = (i.uv - 0.5) * R * 0.0035 / u.px;
    for (var n = 1; n <= 44; n++) {
        let x = f32(n);
        let t = sqrt(x / 44.0);
        let a = x * 2.39996 + u.gi;
        let l = (x - 22.5) / 22.0;
        var q = zo * l;
        var k = 1.0;
        if (u.tp < 0.5) { q = vec2<f32>(cos(a), sin(a)) * t * R / res; k = ss(-1.0, 1.0, R * (1.35 - t)) + 0.02; }
        else if (u.tp < 1.5) { q = dir * l; }
        s += min(tx(A, smp, i.uv + q).rgb, vec3<f32>(6.0)) * k;
        w += k;
    }
    return vec4<f32>(s / w, 1.0);
}
"#;
const SH_SCIA: &str = r#"
struct U { dec: f32, zo: f32, ro: f32, asp: f32, mos: f32, mosb: f32, sl: f32, z: f32 };
@fragment fn fs_scia(i: VOut) -> @location(0) vec4<f32> {
    let ax = vec2<f32>(u.asp, 1.0);
    let p = mat2x2<f32>(cos(u.ro), sin(u.ro), -sin(u.ro), cos(u.ro)) * ((i.uv - 0.5) * ax) / u.zo / ax + 0.5;
    var c = tx(A, smp, i.uv).rgb;
    let q = tx(B, smp, p).rgb * step(abs(p.x - 0.5), 0.5) * step(abs(p.y - 0.5), 0.5);
    if (u.mos > 0.0) {
        let b = floor(i.pos.xy / u.mosb);
        let z = floor(b / vec2<f32>(9.0, 4.0));
        let s = floor(u.sl * 0.7 + h2(z) * 7.0);
        if (0.75 * h2(z + s * 3.1) + 0.25 * h2(b + s) < u.mos * 0.8) {
            let mv = vec2<f32>(h2(z + s + 5.0) - 0.5, (h2(z + s + 9.0) - 0.5) * 0.35);
            c = max(mix(c, tx(B, smp, i.uv + mv * u.mosb * 0.35 / vec2<f32>(textureDimensions(B))).rgb, 0.955), c * 0.35);
        }
    }
    return vec4<f32>(max(c, q * u.dec - 0.0008), 1.0);
}
"#;
/// rosso da una parte, blu dall'altra: lo scarto cambia lungo l'immagine
const SH_SEP: &str = r#"
struct U { dx: f32, dy: f32, ir: f32, tt: f32, sf: f32, a: f32, b: f32, c: f32 };
fn n2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let q = p - i;
    let f = q * q * (3.0 - 2.0 * q);
    return mix(mix(h2(i), h2(i + vec2<f32>(1.0, 0.0)), f.x), mix(h2(i + vec2<f32>(0.0, 1.0)), h2(i + 1.0), f.x), f.y);
}
@fragment fn fs_sep(i: VOut) -> @location(0) vec4<f32> {
    let e = vec2<f32>(u.dx, u.dy) * max(0.0, 1.0 + u.ir * (1.9 * pow(n2(i.uv * vec2<f32>(3.2, 4.0) + u.tt), 3.0) - 0.6));
    var c = vec3<f32>(0.0);
    // senza sbavatura le nove letture cadono tutte nello stesso posto
    var n = 9;
    if (u.sf <= 0.0) { n = 1; }
    for (var k = 0; k < n; k++) {
        let t = f32(k) / 8.0;
        let l = mix(0.5, mix(0.15, 1.0, t), u.sf);
        c.r += min(tx(A, smp, i.uv - e * l).r, 6.0);
        c.g += min(tx(A, smp, i.uv - e * mix(0.05, mix(-0.45, 0.65, t), u.sf)).g, 6.0);
        c.b += min(tx(A, smp, i.uv + e * l).b, 6.0);
    }
    return vec4<f32>(c / f32(n), 1.0);
}
"#;
const SH_SHOW: &str = r#"
struct U { bag: f32, nucleo: f32, sat: f32, con: f32, lum: f32, tin: f32, sd: f32, im: f32, iq: f32, a: f32, b: f32, c: f32, fondo: vec4<f32> };
@fragment fn fs_show(i: VOut) -> @location(0) vec4<f32> {
    // la pagina ha la y in su
    let uv = vec2<f32>(i.uv.x, 1.0 - i.uv.y);
    var c = tx(A, smp, uv).rgb;
    if (u.bag > 0.0) { c += u.bag * (tx(B, smp, uv).rgb * 1.1 + tx(D, smp, uv).rgb * 1.3); }
    var m = max(c.r, max(c.g, c.b));
    var k = m;
    if (m >= 0.88) { k = 0.88 + 0.12 * (1.0 - exp(-(m - 0.88) / 0.12)); }
    if (m > 0.0) { c = c / m * k; }
    c = mix(c, vec3<f32>(k), u.nucleo * (1.0 - exp(-max(m - 1.0, 0.0) * 0.5)));
    c += u.fondo.rgb * (1.0 - k);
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
const SPEC: usize = 0;
const BLU: usize = 1;
const SCIA: usize = 2;
const SEP: usize = 3;
const GIU: usize = 4;
const BLUR: usize = 5;
const SHOW: usize = 6;
const OUTF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const F16: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const F32: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// formato in cui si disegnano le corde: quattro byte per pixel invece di otto quasi dimezzano il
/// costo (e' quasi tutto memoria); la differenza e' in media sotto 2 su 255
fn somma_fmt(device: &wgpu::Device) -> wgpu::TextureFormat {
    if device.features().contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE) { wgpu::TextureFormat::Rg11b10Ufloat } else { F16 }
}

fn passi() -> Vec<Passo> {
    let p = pagina::passo;
    vec![
        p("fs_spe", &[SH_SPE], 1, F16), p("fs_blu", &[SH_BLU], 1, F16), p("fs_scia", &[SH_SCIA], 2, F16), p("fs_sep", &[SH_SEP], 1, F16),
        p("fs_giu", &[pagina::SH_GIU], 1, F16), p("fs_blur", &[pagina::SH_BLUR], 1, F16), p("fs_show", &[pagina::COLORE, SH_SHOW], 3, OUTF),
    ]
}
fn sorgente(src: &str) -> String {
    let mut s = String::from("struct U {\n");
    for c in CAMPI { s += &format!("    {c}: f32,\n"); }
    s += &format!("    on: array<vec4<f32>, 4>,\n    C: array<vec4<f32>, 9>,\n}};\n@group(0) @binding(0) var<uniform> u: U;\nconst STRATO = {STRATO};\n");
    s += "fn md(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }\n";
    s + pagina::VS + pagina::BASE + src
}

/// i passaggi che non sono a tutto quadro: estremi delle corde e nastri
struct Corda {
    bgl: [wgpu::BindGroupLayout; 2],
    cor: wgpu::RenderPipeline,
    fun: wgpu::RenderPipeline,
}
impl Corda {
    fn new(device: &wgpu::Device) -> Self {
        let (v, f) = (wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT);
        let e = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let tex = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let buf = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let (uni, sto) = (buf(wgpu::BufferBindingType::Uniform), buf(wgpu::BufferBindingType::Storage { read_only: true }));
        let bgl = [vec![e(0, f, uni), e(1, f, sto)], vec![e(0, v | f, uni), e(1, v, sto), e(2, v, tex), e(3, v, tex), e(4, v, sto)]]
            .map(|x| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("corde2"), entries: &x }));
        let pipe = |k: usize, src: &str, vs: &str, fs: &str, topology, targets: &[Option<wgpu::ColorTargetState>]| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("corde2"), source: wgpu::ShaderSource::Wgsl(sorgente(src).into()) });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl[k])], ..Default::default() });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets }),
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let t = |format, blend| Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL });
        let cor = pipe(0, SH_COR, "vs_full", "fs_cor", wgpu::PrimitiveTopology::TriangleList, &[t(F32, None), t(F32, None)]);
        let fun = pipe(1, SH_FUN, "vs_fun", "fs_fun", wgpu::PrimitiveTopology::TriangleStrip, &[t(somma_fmt(device), Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING))]);
        Self { bgl, cor, fun }
    }
}

// texture di disegno: a piena misura, a un quarto, a un sedicesimo
const TS: usize = 0;
const TA: usize = 1;
const TB: usize = 2;
const TC: usize = 3;
const TD: usize = 4;
const TE: usize = 5;
const TG: usize = 6;
const TG1: usize = 7;
const TL: usize = 8;
const TL1: usize = 9;
const NT: usize = 10;

/// una figura: A apertura del ventaglio, D passo dei nodi, r distanza dal centro, p1 e p2 fasi (gradi)
#[derive(Clone, Copy)]
struct Fig { a: f64, d: f64, r: f64, p1: f64, p2: f64 }
const fn fig(a: f64, d: f64, r: f64, p1: f64, p2: f64) -> Fig { Fig { a, d, r, p1, p2 } }
const FIG: [Fig; 9] = [
    fig(180.0, 180.0, 0.05, 0.0, 90.0), fig(120.0, 240.0, 0.05, 180.0, 0.0), fig(60.0, 240.0, 1.0, 180.0, 0.0), fig(180.0, 60.0, 0.05, 0.0, 90.0), fig(72.0, 144.0, 0.04, 0.0, 180.0),
    fig(60.0, -120.0, 1.0, 0.0, 180.0), fig(90.0, 90.0, 1.0, 45.0, 225.0), fig(72.0, 144.0, 1.0, 0.0, 180.0), fig(45.0, 135.0, 1.0, 0.0, 180.0),
];
/// quanto r si gonfia a meta' del passaggio dalla figura alla prossima, in sequenza
const BUMP: [f64; 6] = [0.93, 0.0, -0.12, 0.9, 0.0, -0.12];
const RAD: f64 = std::f64::consts::PI / 180.0;
fn mix(a: f64, b: f64, k: f64) -> f64 { a + (b - a) * k }

struct Ch {
    t: [Option<Tx>; NT],
    /// estremi delle corde
    est: [Tx; 2],
    ub: wgpu::Buffer,
    nb: wgpu::Buffer,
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
    w: f64,
    tcam: f64,
    og: f64,
    gt: f64,
    ph_rot: f64,
    ph_dri: f64,
    ph_hue: f64,
    ph_tun: f64,
    /// figura in sequenza, tempo sulla figura, figura di partenza del passaggio, gonfiore
    i_f: usize,
    t_f: f64,
    da: Option<Fig>,
    scelta: f32,
    bump: f64,
    gy: [f64; NSM],
    gv: [f64; NSM],
    gti: [f64; NSM],
    snap_t: f64,
    held: Vec<[f64; 2]>,
    /// onde d'urto: centro, eta', forza
    onde: Vec<[f32; 4]>,
    /// kick di prima, orologio, ultimo colpo
    pk: f32,
    orol: f64,
    ult: f64,
    memoria: bool,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f64 { self.z[Corde2::ix(k)] as f64 }
    fn semina(&mut self, p: &Corde2) {
        self.z = p.v;
        (self.w, self.tcam, self.og) = (0.0, 0.0, 0.0);
        self.t_f = if p.g("forma") > 0.0 { 0.0 } else { p.g("morf") as f64 };
        (self.i_f, self.da, self.scelta) = (0, None, p.g("forma"));
        (self.ph_rot, self.ph_dri, self.ph_hue, self.ph_tun) = (0.0, 0.0, 0.0, 0.0);
        self.held.clear();
        self.onde.clear();
        self.memoria = false;
    }
    fn onda(&mut self, forza: f32) {
        let mut q = || (self.caso.n() - 0.5) * 2.4;
        let o = [q(), q(), 0.0, forza];
        self.onde.push(o);
        if self.onde.len() > 8 { self.onde.remove(0); }
    }
    fn meta(&self) -> Fig {
        match self.scelta as usize {
            0 => FIG[self.i_f],
            10 => fig(self.zg("lA"), self.zg("lD"), self.zg("lR"), 0.0, 180.0),
            k => FIG[k - 1],
        }
    }
    /// figura di adesso, a meta' strada durante un passaggio
    fn posa(&self, p: &Corde2) -> Fig {
        let g = self.meta();
        let Some(d) = self.da else { return g };
        let morf = p.g("morf") as f64;
        let q = if morf < 0.05 { 1.0 } else { (self.t_f / morf).min(1.0) };
        let k0 = mix(q, q * q * (3.0 - 2.0 * q), 0.75);
        let z = (q * 3.0).min(1.0);
        let ks = if z >= 1.0 { 1.0 } else { 1.0 - (-5.0 * z).exp() * (13.0 * z).cos() };
        let k = mix(k0, ks, self.zg("spring"));
        let giro = |a: f64, b: f64| a + (((b - a) % 360.0 + 540.0) % 360.0 - 180.0) * k;
        Fig { a: mix(d.a, g.a, k), d: giro(d.d, g.d), p1: giro(d.p1, g.p1), p2: giro(d.p2, g.p2), r: (mix(d.r, g.r, k) + self.bump * (std::f64::consts::PI * k).sin().powi(2)).clamp(0.0, 1.0) }
    }
    /// il nodo del ventaglio `s`, `spinta`: "nodi dentro e fuori" dall'audio
    fn nodo(&self, v: &Fig, s: usize, n: usize, spinta: f64) -> [f64; 2] {
        let (w, si) = (self.w, s as f64);
        let mut q = v.r;
        q = mix(q, 0.5 + 0.48 * (w * 0.9).sin(), self.zg("breath"));
        q = mix(q, 0.5 + 0.48 * (w * 1.1 - si * std::f64::consts::TAU / n as f64).sin(), self.zg("wave"));
        q = mix(q, 1.0 - q, (spinta * 0.6).min(1.0));
        let h = (v.p2 + si * v.d) * RAD;
        let (mut x, mut y) = (q * h.sin(), -q * h.cos());
        let o = w * (0.5 + 0.09 * si) + si * 1.7;
        x += self.zg("orbit") * 0.45 * o.sin();
        y += self.zg("orbit") * 0.4 * (2.0 * o).sin();
        let burst = self.zg("burst");
        if burst > 0.001 {
            let p = (w * 0.22 + si * 0.09) % 1.0;
            let q = std::f64::consts::FRAC_PI_2;
            let fuori = if p < 0.3 { (p / 0.3 * q).sin() } else { ((p - 0.3) / 0.7 * q).cos().powi(2) };
            let n = if x.hypot(y) > 0.0 { x.hypot(y) } else { 1.0 };
            let k = 1.0 + burst * 2.2 * fuori / n;
            (x, y) = (x * k, y * k);
        }
        let a = self.zg("wander") * 0.5;
        x += a * (0.6 * (w * 0.31 + si * 2.1).sin() + 0.4 * (w * 0.53 + si * 3.7).sin());
        y += a * (0.6 * (w * 0.27 + si * 1.3).sin() + 0.4 * (w * 0.61 + si * 4.9).sin());
        x += self.zg("harp") * 0.35 * (w * 0.5 + si * 1.3).sin();
        [x, mix(y, self.gy[s], self.zg("grav"))]
    }
    fn salto(&mut self) -> f64 { -(2.3 + self.caso.n() as f64 * 1.1) }
}

pub struct Gpu {
    kit: Option<(Kit, Corda)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Corda)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
    fasce: pagina::Spettro,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader corde2".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Corda::new(&dev))); });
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Corde2, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, corda)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("corde2"), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let mut c = Ch {
                t: Default::default(), est: std::array::from_fn(|_| mk(device, NJ, (NSM * COPIE) as u32, F32)),
                ub: buf(NU as u64 * 4, wgpu::BufferUsages::UNIFORM), nb: buf((COPIE * STRATO * 16) as u64, wgpu::BufferUsages::STORAGE), qb: buf((NS * SB * 4) as u64, wgpu::BufferUsages::STORAGE),
                storia: vec![0.0; NS * SB], suona: 0, testa: 0, fr: 0.0, dis, out: mk(device, dis.0, dis.1, OUTF), z: p.v,
                w: 0.0, tcam: 0.0, og: 0.0, gt: 0.0, ph_rot: 0.0, ph_dri: 0.0, ph_hue: 0.0, ph_tun: 0.0, i_f: 0, t_f: 0.0, da: None, scelta: 0.0, bump: 0.0,
                gy: std::array::from_fn(|s| -0.6 + (s as f64 * 0.37) % 1.0 * 0.5), gv: [0.0; NSM], gti: std::array::from_fn(|s| 1.0 + (s as f64 * 0.45) % 6.0),
                snap_t: 0.0, held: Vec::new(), onde: Vec::new(), pk: 0.0, orol: 0.0, ult: -99.0, memoria: false, tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd,
                caso: Caso::new(0x7A3C_55E1 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            };
            c.semina(p);
            c
        });
        if c.dis != dis {
            c.dis = dis;
            c.t = Default::default();
            c.memoria = false;
            c.out = mk(device, dis.0, dis.1, OUTF);
        }
        if c.seq != p.seq { c.seq = p.seq; c.semina(p); }
        let mut colpo = false;
        if c.cmd[0] != p.cmd[0] {
            // taglio di camera: la vista ci va di colpo
            for k in ["yaw", "pit", "zoom", "dist"] { let i = Corde2::ix(k); c.z[i] = p.v[i]; }
            c.og = 0.0;
        }
        if c.cmd[1] != p.cmd[1] { c.onda(1.0); colpo = true; }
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
        if p.g("forma") != c.scelta {
            c.da = Some(c.posa(p));
            (c.scelta, c.t_f, c.bump) = (p.g("forma"), 0.0, 0.0);
        }
        // un colpo di kick (solo se il kick e' usato): onda d'urto, rimbalzi, scatti
        c.orol += sec as f64;
        if ear[3] > c.pk + 0.12 && p.g("akick") > 0.0 && c.orol - c.ult > 0.11 {
            colpo = true;
            c.ult = c.orol;
            if p.g("dkick") as usize == ONDA { c.onda(ear[3] * p.g("akick") * 1.3); }
        }
        c.pk = ear[3];
        // finche' i colpi arrivano comandano loro; se tacciono da un po' si va a tempo proprio
        let musica = c.orol - c.ult < 4.0;
        let s = reale * p.g("speed") as f64;
        let d = s * (1.0 + mm("vel") * 3.0);
        c.tcam += s;
        c.w += d;
        c.t_f += d;
        if c.scelta == 0.0 && c.t_f > (p.g("morf") + p.g("hold")) as f64 {
            c.da = Some(c.posa(p));
            (c.bump, c.i_f, c.t_f) = (BUMP[c.i_f], (c.i_f + 1) % 6, 0.0);
        }
        let passi = (d / 0.02).ceil().max(1.0);
        let h = d / passi;
        for _ in 0..passi as usize {
            for s in 0..NSM {
                c.gv[s] += 4.0 * h;
                c.gy[s] += c.gv[s] * h;
                if c.gy[s] > 0.93 {
                    c.gy[s] = 0.93;
                    c.gv[s] *= -0.72;
                    if c.gv[s].abs() < 0.3 { c.gv[s] = 0.0; }
                }
                c.gti[s] -= h;
                if !musica && c.gti[s] <= 0.0 { c.gv[s] = c.salto(); c.gti[s] = 2.5 + c.caso.n() as f64 * 2.5; }
            }
        }
        if colpo { for s in 0..NSM { if c.gy[s] > 0.4 { c.gv[s] = c.salto(); } } }
        let ns = p.g("fans") as usize;
        let nl = (p.g("lines") as u32 & !1).clamp(8, 400);
        let nodi = mm("nodi");
        c.snap_t -= d;
        if c.zg("snap") > 0.001 && (colpo || (!musica && c.snap_t <= 0.0) || c.held.len() < ns) {
            c.snap_t = 0.6;
            let q = c.posa(p);
            c.held = (0..ns).map(|s| c.nodo(&q, s, ns, nodi).map(|x| (x * 3.0).round() / 3.0)).collect();
        }
        c.ph_rot = (c.ph_rot + d * c.zg("rot") * 0.6 + reale * mm("rot") * 2.2 * if c.zg("rot") < 0.0 { -1.0 } else { 1.0 }) % std::f64::consts::TAU;
        // lo shader usa la parte frazionaria e l'intero modulo 997
        c.ph_dri = (c.ph_dri + d * c.zg("drift") * 5.0).rem_euclid(997.0);
        c.ph_hue = (c.ph_hue + d * c.zg("hue") * 6.0 + reale * mm("hue") * 9.0).rem_euclid(16.0);
        c.ph_tun = (c.ph_tun + d * c.zg("tunnel") * 0.35).rem_euclid(1.0);
        c.og = (c.og + c.zg("orb") * s) % 360.0;
        c.gt = (c.gt + p.g("giro") as f64 * s) % 360.0;
        for o in &mut c.onde { o[2] += s as f32; }
        c.onde.retain(|o| o[2] < 3.0);
        // storia dello spettro: entra dal primo ventaglio e scorre verso gli altri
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

        // --- numeri ---
        let (iw, ih) = dis;
        let (w, h) = (iw as f64, ih as f64);
        let asp = w / h;
        let lato = w.min(h);
        let px = lato / 1080.0;
        let v = c.posa(p);
        let col = c.tinte.mix((p.g("mix") as f64 + mm("mix")).min(1.0) as f32);
        // camera
        let vaga = c.zg("vaga");
        let q = mm("scossa") * 0.07 * 60.0;
        let zoom = c.zg("zoom") * (1.0 + mm("zoom") * 0.35);
        let r = lato / 2.0 * zoom;
        let yaw = (c.zg("yaw") + c.og + vaga * 40.0 * (c.tcam * 0.23).sin() + (c.caso.n() as f64 - 0.5) * q) * RAD;
        let pit = (c.zg("pit") + vaga * 28.0 * (c.tcam * 0.19 + 2.0).sin() + (c.caso.n() as f64 - 0.5) * q) * RAD;
        let tonda = p.g("ton") > 0.0;
        // corde pizzicate, un numero per ventaglio
        let pz: Vec<f64> = (0..ns).map(|s| {
            let t = (c.w + s as f64 * 0.37) % 2.4;
            lato * (c.zg("pluck") * 0.16 * (-1.9 * t).exp() * (t * 12.0).min(1.0) + mm("piz") * 0.13)
        }).collect();

        // --- strati ---
        let mut strati: Vec<f32> = Vec::with_capacity(COPIE * STRATO * 4);
        let mut quanti = 0usize;
        let deep = (c.zg("deep") + mm("prof")).min(1.0);
        let pitch = deep * 0.7 * (c.w * 0.3).sin();
        let fan = (c.zg("fan") + mm("fan")).min(1.0);
        let snap = c.zg("snap");
        let mut strato = |giro: f64, scala: f64, alfa: f64, cx: f64, cy: f64| {
            if alfa < 0.01 || quanti >= COPIE { return; }
            quanti += 1;
            let base = strati.len();
            strati.extend([scala, cx, cy, alfa, giro.cos(), giro.sin(), 0.0, 0.0].map(|x| x as f32));
            for s in 0..ns {
                let [mut x, mut y] = c.nodo(&v, s, ns, nodi);
                if let Some(h) = c.held.get(s).filter(|_| snap > 0.001) { (x, y) = (mix(x, h[0], snap), mix(y, h[1], snap)); }
                strati.extend([x, y, mix(1.0, 0.06 + 0.94 * (0.5 + 0.5 * (c.w * 0.8 + s as f64 * 0.5).cos()), fan), pz[s]].map(|x| x as f32));
            }
            strati.resize(base + (2 + NSM) * 4, 0.0);
            for s in 0..ns {
                let a = deep * (s as f64 * std::f64::consts::PI / ns as f64 + c.w * 0.35);
                strati.extend([a.cos(), a.sin(), pitch.cos(), pitch.sin()].map(|x| x as f32));
            }
            strati.resize(base + STRATO * 4, 0.0);
        };
        let mut figura = |giro: f64, alfa: f64| {
            let k = (c.zg("tunnel").abs() * 8.0).min(1.0);
            if k < 1.0 { strato(giro, 1.0, alfa * (1.0 - k), 0.0, 0.0); }
            if k > 0.01 {
                let [x, y] = c.nodo(&v, 0, ns, nodi);
                let (s, o) = giro.sin_cos();
                for i in [2.0, 1.0, 0.0] {
                    let q = i + c.ph_tun;
                    strato(giro, 4f64.powf(q - 1.5), alfa * k * (std::f64::consts::PI * q / 3.0).sin().max(0.0).powf(1.3), (x * o - y * s) * 0.5, (x * s + y * o) * 0.5);
                }
            }
        };
        let twin = c.zg("twin");
        if twin > 0.005 { figura(-c.ph_rot - c.w * 0.12 + std::f64::consts::PI / (ns as f64).max(2.0), twin); }
        figura(c.ph_rot, 1.0);
        queue.write_buffer(&c.nb, 0, bytemuck::cast_slice(&strati));

        let spe = p.punta(SPE) && self.spettro.is_some();
        let ki = if spe || !c.onde.is_empty() || pz.iter().any(|x| *x > 0.2) { SEG } else { 1 };
        let onb = p.g("onb") > 0.0;
        let az = c.zg("laz") * RAD;
        let str_ = mm("str");
        let val = |k: &str| -> f64 {
            let sotto = |k: &str| if c.zg(k) < 0.002 { 0.0 } else { c.zg(k) };
            match k {
                "W" => w,
                "H" => h,
                "rx" => if tonda { r } else { w / 2.0 * zoom },
                "ry" => if tonda { r } else { h / 2.0 * zoom },
                "cyc" => yaw.cos(),
                "cys" => yaw.sin(),
                "cpc" => pit.cos(),
                "cps" => pit.sin(),
                "fA" => v.a * RAD,
                "fp" => v.p1 * RAD,
                "nl" => nl as f64,
                "ns" => ns as f64,
                "dri" => (c.ph_dri + 0.5) % 1.0,
                "drv" => c.ph_dri + 0.5,
                "frame" | "harp" => sotto(k),
                "strx" => 1.0 + 0.45 * (c.zg("stretch") + str_).min(1.0) * (c.w * 0.6 + str_).sin(),
                "vis" => 1.0 - c.zg("weave") * (0.97 * (0.5 - 0.5 * (c.w * 0.45).cos())),
                "wt" => c.w,
                "wh" => 0.25 * (c.w * 0.35).sin(),
                "lw" => (r * 0.0065 * c.zg("width") * (1.0 + mm("wid") * 1.2)).max(0.35),
                "hue" => c.ph_hue,
                "white" => (c.zg("white") + mm("bia") * 0.4).min(1.0),
                "blud" => if onb { c.zg("blud") } else { 0.0 },
                "fu" => c.zg("bluf"),
                "imp" => (c.zg("pulse") + mm("imp")).min(1.0),
                "spe" => if spe { 1.0 } else { 0.0 },
                "head" => c.testa as f64,
                "ki" => ki as f64,
                "sci" => c.zg("sci") + mm("sci") * 1.5,
                "inte" => c.zg("inte") * (1.0 + mm("inte") * 0.8),
                "lx" => az.sin(),
                "ly" => -az.cos(),
                "nonde" => c.onde.len().min(4) as f64,
                "z" => 0.0,
                k => c.zg(k),
            }
        };
        let mut u: Vec<f32> = CAMPI.iter().map(|k| val(k) as f32).collect();
        for i in 0..4 { u.extend(c.onde.iter().rev().nth(i).copied().unwrap_or([0.0; 4])); }
        u.extend_from_slice(&col[..36]);
        debug_assert_eq!(u.len(), NU);
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&u));

        // --- disegno ---
        let mut tex = std::mem::take(&mut c.t);
        // le texture nascono quando servono
        let mut di = |i: usize| -> (wgpu::TextureView, f32, f32) {
            let q = |n: u32| ((iw / n).max(4), (ih / n).max(4));
            let (tw, th) = match i { TG | TG1 => q(4), TL | TL1 => q(16), _ => (iw, ih) };
            let x = tex[i].get_or_insert_with(|| mk(device, tw, th, if i == TS { somma_fmt(device) } else { F16 }));
            (x.view.clone(), x.w as f32, x.h as f32)
        };
        let spec = p.g("spec");
        let ts = di(TS).0;
        {
            let b = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let bg = |k: usize, e: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &corda.bgl[k], entries: e });
            let at = |view| Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } });
            let bg0 = bg(0, &[b(0, c.ub.as_entire_binding()), b(1, c.nb.as_entire_binding())]);
            let tv = |i: usize| wgpu::BindingResource::TextureView(&c.est[i].view);
            let bg1 = bg(1, &[b(0, c.ub.as_entire_binding()), b(1, c.nb.as_entire_binding()), b(2, tv(0)), b(3, tv(1)), b(4, c.qb.as_entire_binding())]);
            {
                let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("corde2 estremi"), color_attachments: &[at(&c.est[0].view), at(&c.est[1].view)], ..Default::default() });
                r.set_pipeline(&corda.cor);
                r.set_bind_group(0, &bg0, &[]);
                r.set_scissor_rect(0, 0, nl, (ns * quanti) as u32);
                r.draw(0..3, 0..1);
            }
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("corde2 disegno"), color_attachments: &[at(&ts)], ..Default::default() });
            r.set_pipeline(&corda.fun);
            r.set_bind_group(0, &bg1, &[]);
            // con lo specchio serve solo la parte che si ripete
            let x0 = if spec == 1.0 || spec == 3.0 { iw / 2 - 1 } else { 0 };
            let y0 = if spec > 1.0 { ih / 2 - 1 } else { 0 };
            r.set_scissor_rect(x0, y0, iw - x0, ih - y0);
            r.draw(0..2 * (ki + 1), 0..nl * (ns * quanti) as u32);
        }

        let z = |k: &str| c.z[Corde2::ix(k)];
        let mm = |k: &str| m[ti(k)];
        let (w, h, px, asp) = (w as f32, h as f32, px as f32, asp as f32);
        let mut src = ts;
        if spec > 0.0 {
            let b = di(TB).0;
            kit.pass(g, SPEC, &b, &[&src], &[spec, 0.0, 0.0, 0.0]);
            src = b;
        }
        // --- blur ---
        let r0 = if onb { (z("blu") + mm("blu") * 28.0) * px } else { 0.0 };
        if r0 > 0.3 {
            let (d, e) = (di(TD).0, di(TE).0);
            let u = |r: f32, gi: f32| [w, h, r.min(90.0 * px), p.g("blut"), -z("blua").to_radians(), px, gi, 0.0];
            kit.pass(g, BLU, &d, &[&src], &u(r0, 0.0));
            kit.pass(g, BLU, &e, &[&d], &u(r0 * 0.4, 1.3));
            src = e;
        }
        // --- scia e mosh ---
        let sc = (z("scia") + mm("scia") * 0.6).min(0.985);
        let mo = if p.g("onm") > 0.0 { (z("mos") + mm("mos")).min(1.0) } else { 0.0 };
        let k = reale as f32 * 60.0;
        let gira = sc > 0.01 || mo > 0.01;
        if gira {
            // la scia di prima sta in TA, la nuova in TC: TB puo' essere l'immagine specchiata
            let (a, b) = (di(TA).0, di(TC).0);
            let dec = if c.memoria && sc > 0.01 { sc.powf(k) } else { 0.0 };
            let u = [dec, z("sciaz").powf(k), z("sciar").to_radians() * k, asp, if c.memoria { mo } else { 0.0 }, (z("mosb") * px).max(2.0), c.tcam as f32 * 2.0, 0.0];
            kit.pass(g, SCIA, &b, &[&src, &a], &u);
            src = b;
        }
        // --- separazione ---
        let se = (z("sep") + mm("sep") * 28.0) * px;
        if se > 0.05 {
            let d = di(TD).0;
            let a = z("sepa").to_radians();
            kit.pass(g, SEP, &d, &[&src], &[a.cos() * se / w, a.sin() * se / h, z("sepv"), c.tcam as f32 * 0.11, if onb { z("sfu") } else { 0.0 }, 0.0, 0.0, 0.0]);
            src = d;
        }
        // --- bagliore e colore ---
        let bag = z("bag") + mm("bag");
        let (mut b1, mut b2) = (src.clone(), src.clone());
        if bag > 0.01 {
            let (a, b, l, l1) = (di(TG), di(TG1), di(TL), di(TL1));
            kit.pass(g, GIU, &a.0, &[&src], &[1.0 / w, 1.0 / h, 0.0, 0.0]);
            kit.pass(g, BLUR, &b.0, &[&a.0], &[1.0 / a.1, 0.0, 0.0, 0.0]);
            kit.pass(g, BLUR, &a.0, &[&b.0], &[0.0, 1.0 / a.2, 0.0, 0.0]);
            kit.pass(g, GIU, &l.0, &[&a.0], &[1.0 / a.1, 1.0 / a.2, 0.0, 0.0]);
            kit.pass(g, BLUR, &l1.0, &[&l.0], &[1.0 / l.1, 0.0, 0.0, 0.0]);
            kit.pass(g, BLUR, &l.0, &[&l1.0], &[0.0, 1.0 / l.2, 0.0, 0.0]);
            (b1, b2) = (a.0, l.0);
        }
        let (im, iq) = p.inversione(mm("inv"));
        let sd = c.caso.n() * 99.0;
        let z = |k: &str| c.z[Corde2::ix(k)];
        let mut u = vec![
            if bag > 0.01 { bag } else { 0.0 }, z("nucleo"), z("sat"), z("contr"), z("lum"), (p.g("tinta") + c.gt as f32 + mm("tinta") * 120.0).to_radians(), sd, im, iq, 0.0, 0.0, 0.0,
        ];
        u.extend_from_slice(&col[32..36]);
        kit.pass(g, SHOW, &c.out.view, &[&src, &b1, &b2], &u);
        if gira { tex.swap(TA, TC); }
        c.memoria = gira;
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
    fn parametri_e_spunte() {
        let mut p = Corde2::default();
        assert_eq!((p.g("fans"), p.g("lines"), p.g("zoom"), p.g("onb"), p.g("onm")), (6.0, 36.0, 0.96, 0.0, 0.0));
        p.apply(&json!({ "forma": 99, "lines": 9999, "taglio": true, "onda": true, "col": ["#ff0000", "x", "#010203", "", "", "", "", "", "#040506"] }));
        assert_eq!((p.g("forma"), p.g("lines"), p.cmd[0], p.cmd[1]), (10.0, 400.0, 1, 1));
        assert_eq!(p.json()["col"].as_array().unwrap().len(), 9);
        assert_eq!(p.json()["col"][8], json!("#040506"));
        let mut q = Corde2::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col, q.colb), (p.v, p.col, p.colb));
        for (k, i) in [("dbass", "nodi"), ("dmid", "rot"), ("dhigh", "wid"), ("dkick", "piz")] { assert_eq!(TARGETS[q.g(k) as usize], i); }
        assert_eq!((TARGETS[SPE], TARGETS[ONDA]), ("spe", "onda"));
        // alzare il blur o il mosh accende la spunta, come nella pagina; anche puntandoci l'audio
        let on = |v: Value| { let mut p = Corde2::default(); p.apply(&v); (p.g("onb"), p.g("onm")) };
        assert_eq!(on(json!({ "blud": 0.5 })), (1.0, 0.0));
        assert_eq!(on(json!({ "mos": 0.5, "blu": 0 })), (0.0, 1.0));
        assert_eq!(on(json!({ "dkick": ti("mos") })), (0.0, 1.0));
        // uno stato salvato con la spunta tolta resta com'era
        assert_eq!(on(json!({ "mos": 0.5, "onm": 0, "blu": 3, "onb": 0 })), (0.0, 0.0));
    }

    #[test]
    fn shader_validi() {
        for (n, s) in passi().into_iter().map(|p| (p.fs, p.src)).chain([("cor", sorgente(SH_COR)), ("fun", sorgente(SH_FUN))]) {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
        // ogni numero dello shader e' un parametro o e' calcolato in frame
        let calcolati = ["W", "H", "rx", "ry", "cyc", "cys", "cpc", "cps", "fA", "fp", "nl", "ns", "dri", "drv", "strx", "vis", "wt", "wh", "lw", "fu", "imp", "spe", "head", "ki", "lx", "ly", "nonde", "z"];
        for k in CAMPI { assert!(calcolati.contains(&k) || PARAMS.iter().any(|p| p.0 == k), "{k}"); }
        assert_eq!(CAMPI.len() % 4, 0);
    }
}

/// misure e foto sulla scheda vera, senza finestra: `cargo test --release misura_corde2 -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use std::time::Instant;

    fn giro(g: &mut Gpu, dev: &wgpu::Device, q: &wgpu::Queue, p: &Corde2, ear: &[f32; 4], t: f32, res: (u32, u32)) {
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
    fn misura_corde2() {
        let (dev, q, mut g) = banco();
        let casi: Value = serde_json::from_str(&std::fs::read_to_string("../scratch/corde2/misure.json").unwrap()).unwrap();
        for (name, v) in casi.as_object().unwrap() {
            if std::env::var("CORDE_SOLO").is_ok_and(|x| !x.split(',').any(|y| y == name)) { continue; }
            let mut p = Corde2::default();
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
            eprintln!("corde2 {name:22} 3840x2160  {best:6.2} ms");
        }
    }

    /// foto grezze RGBA in CORDE_FOTO dai casi di casi.json, con gli stessi numeri della pagina
    #[test]
    #[ignore]
    fn foto_corde2() {
        let dir = std::path::PathBuf::from(std::env::var("CORDE_FOTO").unwrap());
        let casi: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("casi.json")).unwrap()).unwrap();
        let (dev, q, mut g) = banco();
        let (w, h) = (1280u32, 720u32);
        for (name, v) in casi.as_object().unwrap() {
            let mut p = Corde2::default();
            p.apply(v);
            let ear = [v["_ear"].as_f64().unwrap_or(0.0) as f32; 4];
            g.spettro = v["_ear"].is_number().then(|| std::array::from_fn(|i| 0.5 + 0.5 * (i as f32 * 0.4).sin()));
            g.fasce = Default::default();
            g.chans.clear();
            giro(&mut g, &dev, &q, &p, &[0.0; 4], 0.0, (w, h));
            let c = g.chans.get_mut(&0).unwrap();
            (c.w, c.tcam, c.pk, c.testa, c.fr, c.gti) = (37.3, 22.5, 1.0, 0, 0.0, [1e9; NSM]);
            (c.ph_rot, c.ph_dri, c.ph_hue, c.ph_tun) = (0.4, 3.2, 1.7, 0.3);
            if p.g("forma") == 0.0 { (c.i_f, c.t_f, c.da, c.bump) = (1, 9.0, Some(FIG[0]), BUMP[0]); }
            if v["_onde"] == true { c.onde = vec![[0.3, -0.5, 0.1, 0.8], [-0.9, 0.6, 0.0, 1.0]]; }
            (c.memoria, c.t) = (false, Default::default());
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
