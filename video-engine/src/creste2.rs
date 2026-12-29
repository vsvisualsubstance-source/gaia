//! Tessuto Creste (26/12/2026): la pagina "Tessuto Creste" di Mauro (plancia/regia/gen/creste.html)
//! portata nel motore come generatore "creste2". File di creste montuose viste di lato, dalla piu'
//! lontana alla piu' vicina: profili col rumore di Creste V13, otto tinte in cerchio, luce sui versanti,
//! grana, linee; si puo' camminarci dentro. Poi la catena comune (catena.rs). Le vecchie creste
//! (creste.rs, sorgente "creste", anche effetto) restano com'erano.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "creste2" in ch.set). L'audio viene dalle
//! bande del motore (niente snare) e parte a zero. Non ci sono trascinamento, SVG e "comandi a colpi".
//!
//! Rispetto alla pagina, a parita' d'immagine: ogni punto parte dalla cresta piu' vicina e si ferma alla
//! prima che lo copre del tutto, invece di passarle sempre tutte; la tabella del rumore tiene insieme i
//! quattro vicini (una lettura e non quattro); con lo specchio si disegna solo la parte che si ripete.

use crate::catena::{self, Catena, Colpi, Dati, F16, OUTF};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 80] = [
    // Forma
    n("seme", 71.0, 0.0, 999.0), f("morf", 2.5, 0.0, 10.0), n("liv", 7.0, 2.0, 18.0), f("amp", 1.0, 0.0, 3.0), f("dis", 1.0, 0.2, 2.5), f("fr", 1.0, 0.15, 4.0),
    f("ruv", 1.0, 0.0, 3.0), f("det", 0.5, 0.0, 1.0), f("aff", 0.0, 0.0, 1.0), f("bor", 1.0, 0.0, 4.0),
    // Colore delle creste
    f("flu", 0.083, -1.0, 1.0), f("ban", 1.0, 0.1, 5.0), f("sta", 1.0, 0.0, 3.0), f("gra0", 1.0, -2.0, 3.0), f("ondc", 1.0, 0.0, 4.0), f("neb", 1.0, 0.0, 4.0),
    f("net", 0.0, 0.0, 1.0), f("fase", 0.0, 0.0, 1.0),
    // Superficie. ldir: 0 contorni del colore, 1 parallele alla cresta, 2 verticali
    f("ril", 0.0, 0.0, 1.0), f("laz", -35.0, -90.0, 90.0), f("filo", 0.0, 0.0, 3.0), f("filos", 1.0, 0.1, 6.0), f("omb", 0.0, 0.0, 1.0), f("gra", 0.0, 0.0, 2.0),
    f("gdm", 1.0, 0.25, 6.0), f("gst", 6.0, 0.5, 20.0), f("lin", 0.0, 0.0, 1.0), n("ldir", 0.0, 0.0, 2.0), f("lnn", 14.0, 1.0, 60.0), f("lsp", 0.3, 0.03, 0.95), f("inte", 1.0, 0.1, 3.0),
    // Movimento
    f("ava", 0.0, -2.0, 2.0), f("par", 0.6, 0.0, 2.0), f("mar", 0.0, -3.0, 3.0), f("evo", 0.15, 0.0, 3.0),
    // Inquadratura. spec: 0 nessuno, 1 destra e sinistra, 2 alto e basso, 3 quattro parti
    f("zoom", 1.0, 0.3, 6.0), f("px", 0.0, -1.0, 1.0), f("py", 0.0, -1.0, 1.0), f("rol", 0.0, -180.0, 180.0), f("gir", 0.0, -60.0, 60.0), f("vaga", 0.0, 0.0, 1.0), n("spec", 0.0, 0.0, 3.0),
    // RGB e mosh (onm = la spunta della pagina)
    f("sep", 0.0, 0.0, 60.0), f("sepa", 90.0, -180.0, 180.0), f("sepv", 0.7, 0.0, 2.0), n("onm", 0.0, 0.0, 1.0), f("mos", 0.0, 0.0, 1.0), f("mosb", 16.0, 4.0, 96.0),
    // Blur (onb = la spunta). blut: 0 uniforme, 1 direzionale, 2 zoom. bluf: cresta a fuoco, 0 vicina, 1 lontana
    n("onb", 0.0, 0.0, 1.0), n("blut", 0.0, 0.0, 2.0), f("blu", 0.0, 0.0, 60.0), f("blua", 0.0, -180.0, 180.0), f("blud", 0.0, 0.0, 3.0), f("bluf", 0.2, 0.0, 1.0), f("sfu", 1.0, 0.0, 1.0),
    // Scia e bagliore
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 1.0, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.0, 0.0, 2.0), f("nucleo", 0.0, 0.0, 1.0),
    // Colore. inv: 0 nessuna, 1 negativo, 2 tinta complementare, 3 solo luce
    n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0), f("sat", 1.0, 0.0, 2.0), f("contr", 1.0, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5), f("lim", 0.28, 0.0, 1.0), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0),
    // Palette, velocita' generale
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0), f("speed", 1.0, 0.0, 3.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 24.0), f("abass", 0.0, 0.0, 1.0), n("dmid", 3.0, 0.0, 24.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 8.0, 0.0, 24.0), f("ahigh", 0.0, 0.0, 1.0), n("dkick", 4.0, 0.0, 24.0), f("akick", 0.0, 0.0, 1.0),
    // qualita': disegno a 720, 1080, 1440 o 2160 righe
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 25] = [
    "", "amp", "vel", "spe", "onda", "mar", "flu", "ban", "filo", "gra", "neb", "ruv", "inte", "lin", "sep", "mos", "zoom", "rot", "scossa", "bag", "scia", "tinta", "inv", "mix", "blu",
];
/// "Spettro nelle creste"
pub const SPE: usize = 3;
const ONDA: usize = 4;
fn ti(k: &str) -> usize { TARGETS.iter().position(|t| *t == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    const COL_A: &'static [&'static str] = &["#041116", "#06373e", "#312f3f", "#852e39", "#e42b32", "#ff9d7e", "#d34c47", "#6a1b29"];
    const COL_B: &'static [&'static str] = &["#00020a", "#081a50", "#10309a", "#3c50ff", "#00c8ff", "#40ffd0", "#0a7ab0", "#062a5a"];
    const CMD: &'static [&'static str] = &["taglio", "onda", "dritta"];
    fn dopo(o: &Map<String, Value>, v: &mut [f32]) { catena::spunte::<Self>(o, v, ti("blu"), ti("mos")); }
}
pub type Creste2 = Pag<D>;

/// punti di un profilo, creste massime
const NW: u32 = 4096;
const NLM: usize = 24;
/// storia dello spettro: 256 righe da 64 fasce, 40 al secondo
const NS: usize = 256;
const SB: usize = 64;
/// le sette creste di Creste V13 (seme 71): undici quote ciascuna
const P7: [f64; 77] = [
    0.12, 0.04, 0.16, 0.07, 0.17, 0.22, 0.11, 0.17, 0.06, 0.12, 0.02,
    0.08, 0.22, 0.32, 0.27, 0.15, 0.25, 0.36, 0.25, 0.19, 0.28, 0.14,
    0.36, 0.26, 0.41, 0.38, 0.28, 0.44, 0.49, 0.39, 0.32, 0.16, 0.29,
    0.27, 0.39, 0.51, 0.45, 0.57, 0.61, 0.53, 0.36, 0.47, 0.33, 0.23,
    0.38, 0.22, 0.075, 0.29, 0.58, 0.72, 0.68, 0.59, 0.51, 0.39, 0.52,
    0.54, 0.68, 0.77, 0.71, 0.83, 0.88, 0.79, 0.69, 0.58, 0.63, 0.45,
    0.62, 0.81, 0.86, 0.92, 0.89, 0.98, 0.91, 0.85, 0.77, 0.73, 0.68,
];
/// quota media della cresta `i`
fn med(i: usize) -> f64 { P7[i * 11..][..11].iter().sum::<f64>() / 11.0 }
/// quota di una cresta: `t` da 0 (lontana) a 7 (vicina)
fn quota(t: f64) -> f64 {
    if t < 0.0 { return med(0) + t * 0.116; }
    if t >= 6.0 { return med(6) + (t - 6.0) * 0.116; }
    let i = t as usize;
    med(i) + (med(i + 1) - med(i)) * (t % 1.0)
}

/// numeri dello shader, uno per nome; poi creste (tre vec4 l'una), quattro onde d'urto e otto colori
const CAMPI: [&str; 44] = [
    "ux", "uw", "asp", "z", "co", "si", "panx", "pany", "nl", "liv", "t", "ev", // vista
    "da", "a", "sm", "amp", "ruv", "det", "aff", "fr", "dis", "spe", "head", "bor", "ban", "sta", "gra0", "ondc", "neb", "net", "ril", "laz", "filo", "filos", "omb", "gra", "gdm", "gst", "lin", "ldir",
    "lnn", "lsp", "inte", "nonde",
];
const NU: usize = CAMPI.len() + (NLM * 3 + 4 + 8) * 4;

/// rumore: la tabella di Creste V13; un punto tiene i quattro vicini, cosi' basta una lettura
const RUM: &str = r#"
@group(0) @binding(1) var Z0: texture_2d<f32>;
fn n(p: vec2<f32>, sx: i32) -> f32 {
    let i = floor(p);
    var f = p - i;
    f *= f * (3.0 - 2.0 * f);
    let k = (i32(i.x) + sx + 256 * i32(i.y)) & 65535;
    let v = textureLoad(Z0, vec2<i32>(k & 255, k >> 8u), 0);
    return mix(mix(v.x, v.y, f.x), mix(v.z, v.w, f.x), f.y);
}
"#;
/// una riga per cresta: lungo x il profilo, dalla piu' lontana alla piu' vicina
const SH_PRO: &str = r#"
@group(0) @binding(2) var<storage, read> Q: array<f32>;
@group(0) @binding(3) var<storage, read> P7: array<f32>;
fn md(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn prof(sd: f32, id: f32, b: f32, bi: i32, U: f32, a: vec4<f32>, l: vec4<f32>) -> f32 {
    let i = floor(b);
    let f = b - i;
    let j = i32(i) + bi;
    let q = i32(md(id, 7.0));
    var z = 0.0;
    var r = 0;
    var lvl = l.x;
    if (sd == 71.0) {
        let j0 = ((j % 11) + 11) % 11;
        z = mix(P7[q * 11 + j0], P7[q * 11 + (j0 + 1) % 11], f);
    } else {
        r = i32(sd) * 37;
        lvl = l.y;
        let y = vec2<f32>(id + 2.0, md(id, 512.0) * 0.5) + f32(r);
        let w0 = f32(j);
        let w1 = w0 + 1.0;
        z = mix(0.38 * n(vec2<f32>(w0 * 0.58 + 8.0, y.x), 0) + 0.18 * n(vec2<f32>(w0 * 0.22, y.y), 0), 0.38 * n(vec2<f32>(w1 * 0.58 + 8.0, y.x), 0) + 0.18 * n(vec2<f32>(w1 * 0.22, y.y), 0), f);
    }
    var s = 0.0;
    var F = 8.0;
    var k = 0.125;
    let I = i32(a.x);
    let kk = pow(0.5, mix(1.18, 0.5, u.det));
    for (var o = 0u; o < 8u; o++) {
        let v = n(vec2<f32>((U + a.y) * F, md(id * 17.0 + F + u.ev, 256.0) + f32(r)), I << o);
        s += k * mix(v, 0.17 - abs(v) * 1.5, u.aff);
        F *= 2.0;
        k *= kk;
    }
    return 0.48 + (lvl - 0.48) * u.dis + u.amp * (z + u.ruv * s);
}
fn rq(i: i32, r: f32) -> f32 { return Q[i32(md(u.head - r, 256.0)) * 64 + i]; }
@fragment fn fs_pro(i0: VOut) -> @location(0) f32 {
    let l = i32(i0.pos.y);
    let X = u.ux + i0.uv.x * u.uw;
    let U = (X - 0.5) * u.fr + 0.5;
    let a = u.cr[l * 3];
    let e = u.cr[l * 3 + 1];
    let v = u.cr[l * 3 + 2];
    let b = U * 10.0 + 0.08 * sin(U * 37.0 + e.y + e.x) + e.w;
    var h = prof(u.a, e.x, b, i32(e.z), U, a, v);
    if (u.sm < 1.0) { h = mix(prof(u.da, e.x, b, i32(e.z), U, a, v), h, u.sm); }
    h += v.z;
    if (u.spe > 0.0) {
        let x = clamp(abs(X - 0.5) * 1.7, 0.0, 1.0) * 63.0;
        let r = clamp((u.liv - a.w) * 9.0, 0.0, 254.0);
        let i = i32(x);
        h -= u.spe * 0.16 * mix(rq(i, r), rq(min(i + 1, 63), r), ss(0.0, 1.0, fract(x))) * (0.5 + 0.5 * a.w / u.liv);
    }
    for (var i = 0; i < i32(u.nonde); i++) {
        let o = u.on[i];
        let d = abs(X - 0.5 - o.x * 0.35) - o.z * 0.85 + (u.liv - a.w) * 0.03;
        h -= o.w * 0.11 * exp(-d * d * 180.0) * exp(-o.z * 1.4) * ss(0.0, 0.08, o.z);
    }
    return h;
}
"#;
/// tutto il quadro. Nell'alfa la distanza (1 vicino, 3 lontano) per il blur di profondita'
const SH_CRE: &str = r#"
@group(0) @binding(2) var H: texture_2d<f32>;
// tinta nel cerchio delle otto; w: quanto cambia da un punto all'altro (solo per le bande nette)
fn ramp(q0: f32, w: f32) -> vec3<f32> {
    let q = fract(q0) * 8.0;
    let j = floor(q);
    var b = q - j;
    b = mix(b * 0.4 + 0.6 * b * b * (3.0 - 2.0 * b), ss(0.5 - w * 0.7 - 0.01, 0.5 + w * 0.7 + 0.01, b), u.net);
    let k = i32(j) & 7;
    return mix(u.C[k].rgb, u.C[(k + 1) & 7].rgb, b);
}
fn hh(l: i32, x: f32) -> f32 {
    let i = floor(x);
    return mix(textureLoad(H, vec2<i32>(i32(i), l), 0).r, textureLoad(H, vec2<i32>(i32(i) + 1, l), 0).r, x - i);
}
@fragment fn fs_cre(i0: VOut) -> @location(0) vec4<f32> {
    let NW = 4096.0;
    let p0 = (i0.uv - 0.5) * vec2<f32>(u.asp, 1.0);
    let p = vec2<f32>(u.co * p0.x - u.si * p0.y, u.si * p0.x + u.co * p0.y) / u.z + vec2<f32>(u.panx, u.pany);
    let X = p.x / 1.77778 + 0.5;
    let Y = 0.5 - p.y;
    let x = clamp((X - u.ux) / u.uw * NW - 0.5, 0.0, NW - 2.0);
    // dalla piu' vicina: quel che sta dietro una cresta piena non si vede
    let nl = i32(u.nl);
    var r = 0.0;
    var T = 1.0;
    var D = Y + 0.3;
    var top = -1;
    var da = 0;
    for (var l = nl - 1; l >= 0; l--) {
        let c = u.cr[l * 3];
        let d = Y - hh(l, x);
        let s = ss(0.0, 1.0, 0.5 + d / c.z) * u.cr[l * 3 + 2].w;
        if (s > 0.5 && top < 0) { D = max(d, 0.0); top = l; }
        r += T * s * (c.w + 1.0) * 7.0 / u.liv;
        T *= 1.0 - s;
        if (s >= 1.0) { da = l; break; }
    }
    var sh = 0.0;
    if (u.omb > 0.0) {
        for (var l = da; l < nl; l++) {
            let d = Y - hh(l, x);
            let s = ss(0.0, 1.0, 0.5 + d / u.cr[l * 3].z) * u.cr[l * 3 + 2].w;
            sh = min(1.0, sh + exp(min(d, 0.0) * 16.0) * 0.8) * (1.0 - s);
        }
    }
    var sl = 0.0;
    if (top >= 0 && (u.ril > 0.0 || u.gra > 0.0)) {
        let e = max(3.0, 0.011 / u.uw * NW);
        sl = (hh(top, min(x + e, NW - 2.0)) - hh(top, max(x - e, 0.0))) / (2.0 * e * u.uw / NW * 1.77778);
    }
    let m = n(vec2<f32>(X * 5.0, Y * 5.0 + u.ev * 2.0), 0) + 0.46 * n(vec2<f32>(X * 12.0, Y * 15.0 + u.ev * 3.0), 0) + 0.21 * n(vec2<f32>(X * 26.0, Y * 31.0 + u.ev * 4.0), 0)
        + 0.095 * n(vec2<f32>(X * 62.0, Y * 72.0 + u.ev * 5.0), 0) + 0.04 * n(vec2<f32>(X * 140.0, Y * 153.0 + u.ev * 6.0), 0);
    let ph = u.t * 6.28318;
    let qc = (0.073 * r * u.sta + 0.45 * Y * u.gra0 + 0.054 * sin(6.0 * X + 2.0 * Y) + u.neb * 0.045 * m
        + (0.036 * sin(ph) + 0.01526 * sin(ph + Y * 6.48) + u.neb * 0.1038 * m * sin(ph)) * u.ondc) * u.ban;
    let q = qc + u.t;
    // quel che cambia fra punti vicini si calcola fuori dai rami
    var cc = X * u.lnn * 6.0;
    if (u.ldir < 0.5) { cc = qc * u.lnn * 1.6; } else if (u.ldir < 1.5) { cc = D * u.lnn * 4.0; }
    let fc = fwidth(cc);
    var c = ramp(q, fwidth(fract(q) * 8.0));
    let q2 = q + 0.1;
    let w2 = fwidth(fract(q2) * 8.0);
    if (u.gra > 0.0 && top >= 0) {
        let S = 8.0 * max(1.0, floor(24.0 / u.gdm + 0.5));
        let U = X + u.cr[top * 3].y + sl * D * 0.25;
        let I = i32(u.cr[top * 3].x) * i32(S / 8.0);
        let k = n(vec2<f32>(U * S, D * S * 1.8 / u.gst + f32(top) * 7.0), I) + 0.6 * n(vec2<f32>(U * S * 2.0, D * S * 4.0 / u.gst + f32(top) * 11.0), I * 2)
            + 0.35 * n(vec2<f32>(U * S * 4.0, D * S * 8.0 / u.gst), I * 4);
        c *= max(0.0, 1.0 + u.gra * 2.2 * k * exp(-D * 2.5));
    }
    if (u.ril > 0.0 && top >= 0) {
        let nl = dot(normalize(vec2<f32>(sl * 0.9, 1.0)), vec2<f32>(sin(u.laz), cos(u.laz)));
        c *= mix(1.0, 0.22 + 1.5 * nl * nl * step(0.0, nl), u.ril * (0.35 + 0.65 * exp(-D * 5.0)));
    }
    c *= 1.0 - u.omb * 0.85 * sh;
    if (u.lin > 0.0) {
        let d = abs(fract(cc) - 0.5);
        let h = u.lsp * 0.5;
        c *= mix(1.0, mix(ss(h + fc * 0.75, h - fc * 0.75, d), u.lsp, ss(0.4, 1.1, fc)) * 1.25, u.lin);
    }
    if (u.filo > 0.0 && top >= 0) { c += (ramp(q2, w2) * 1.5 + u.C[5].rgb * 0.4) * u.filo * exp(-D * 330.0 / u.filos); }
    return vec4<f32>(c * u.inte, 1.0 + 2.0 * (1.0 - clamp(r / 7.0, 0.0, 1.0)));
}
"#;

const F32: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
fn sorgente(src: &str) -> String {
    let mut s = String::from("struct U {\n");
    for c in CAMPI { s += &format!("    {c}: f32,\n"); }
    s += &format!("    cr: array<vec4<f32>, {}>,\n    on: array<vec4<f32>, 4>,\n    C: array<vec4<f32>, 8>,\n}};\n@group(0) @binding(0) var<uniform> u: U;\n", NLM * 3);
    s + pagina::VS + pagina::BASE + RUM + src
}

/// i due passaggi del generatore: profili e quadro
struct Creste {
    bgl: [wgpu::BindGroupLayout; 2],
    p: [wgpu::RenderPipeline; 2],
    rum: wgpu::Texture,
    p7: wgpu::Buffer,
    /// la tabella del rumore e' gia' sulla scheda
    piena: bool,
}
impl Creste {
    fn new(device: &wgpu::Device) -> Self {
        let f = wgpu::ShaderStages::FRAGMENT;
        let e = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: f, ty, count: None };
        let tex = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let buf = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let (uni, sto) = (buf(wgpu::BufferBindingType::Uniform), buf(wgpu::BufferBindingType::Storage { read_only: true }));
        let bgl = [vec![e(0, uni), e(1, tex), e(2, sto), e(3, sto)], vec![e(0, uni), e(1, tex), e(2, tex)]]
            .map(|x| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("creste2"), entries: &x }));
        let pipe = |k: usize, src: &str, fs: &str, format| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("creste2"), source: wgpu::ShaderSource::Wgsl(sorgente(src).into()) });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl[k])], ..Default::default() });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let p = [pipe(0, SH_PRO, "fs_pro", F32), pipe(1, SH_CRE, "fs_cre", F16)];
        let rum = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("creste2 rumore"),
            size: wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let p7 = device.create_buffer(&wgpu::BufferDescriptor { label: Some("creste2 quote"), size: 77 * 4, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Self { bgl, p, rum, p7, piena: false }
    }
    fn riempi(&mut self, queue: &wgpu::Queue) {
        if std::mem::replace(&mut self.piena, true) { return; }
        let quote: Vec<f32> = (0..77).map(|i| (P7[i] - med(i / 11)) as f32).collect();
        queue.write_buffer(&self.p7, 0, bytemuck::cast_slice(&quote));
        let size = wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 };
        queue.write_texture(self.rum.as_image_copy(), bytemuck::cast_slice(&rumore()), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256 * 16), rows_per_image: None }, size);
    }
}
/// la tabella di Creste V13 (seme 71), coi quattro vicini
fn rumore() -> Vec<[f32; 4]> {
    let mut s = 71u32;
    let a: Vec<f32> = (0..65536).map(|_| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s as f64 / 4294967296.0 - 0.5) as f32 }).collect();
    (0..65536usize).map(|k| [0, 1, 256, 257].map(|d| a[(k + d) & 65535])).collect()
}

/// una cresta in vista: nome, posto in fila (0 la piu' lontana), quanto e' entrata
struct Cresta { id: i64, rk: f64, al: f64 }

struct Ch {
    cat: Catena,
    /// profili: una riga per cresta
    pro: Tx,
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
    ev: f64,
    fl: f64,
    /// cammino fra le creste; quanto si e' avanzato (0: le creste in piu' restano sotto il quadro)
    mc: f64,
    me: f64,
    or: f64,
    gt: f64,
    tcam: f64,
    /// scarto laterale di ogni cresta
    scarti: HashMap<i64, f64>,
    /// seme di adesso, di partenza, passaggio 0..1
    sa: f32,
    sda: f32,
    sm: f32,
    colpi: Colpi,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f64 { self.z[Creste2::ix(k)] as f64 }
    fn semina(&mut self, p: &Creste2) {
        self.z = p.v;
        (self.ev, self.fl, self.mc, self.tcam, self.or) = (0.0, 0.0, 0.0, 0.0, 0.0);
        self.me = if p.g("mar") != 0.0 { 1.0 } else { 0.0 };
        self.scarti.clear();
        self.colpi.onde.clear();
        self.cat.memoria = false;
    }
    /// le creste in vista, dalla piu' lontana
    fn fila(&self) -> Vec<Cresta> {
        let (f, x) = (self.mc.floor(), self.mc.rem_euclid(1.0));
        let nl = ((self.zg("liv") * 1.35).ceil() as i64 + 4).min(NLM as i64);
        (-1..nl - 1).map(|l| Cresta { id: l - f as i64, rk: l as f64 + x, al: if l < 0 { x } else { 1.0 } }).collect()
    }
}

pub struct Gpu {
    kit: Option<(Kit, Creste)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Creste)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
    fasce: pagina::Spettro,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader creste2".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &catena::passi()), Creste::new(&dev))); });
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Creste2, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, cre)) = &mut self.kit else { return };
        cre.riempi(queue);
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let c = self.chans.entry(ch).or_insert_with(|| {
            let buf = |size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("creste2"), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let mut c = Ch {
                cat: Default::default(), pro: mk(device, NW, NLM as u32, F32), ub: buf(NU as u64 * 4, wgpu::BufferUsages::UNIFORM), qb: buf((NS * SB * 4) as u64, wgpu::BufferUsages::STORAGE),
                storia: vec![0.0; NS * SB], suona: 0, testa: 0, fr: 0.0, dis, out: mk(device, dis.0, dis.1, OUTF), z: p.v,
                ev: 0.0, fl: 0.0, mc: 0.0, me: 0.0, or: 0.0, gt: 0.0, tcam: 0.0, scarti: HashMap::new(), sa: p.g("seme"), sda: p.g("seme"), sm: 1.0,
                colpi: Default::default(), tinte: Tinte::new(p), last: t, seq: p.seq, cmd: p.cmd,
                caso: Caso::new(0x51C3_9A2F ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            };
            c.semina(p);
            c
        });
        if c.dis != dis {
            c.dis = dis;
            c.cat = Default::default();
            c.out = mk(device, dis.0, dis.1, OUTF);
        }
        if c.seq != p.seq { c.seq = p.seq; c.semina(p); }
        if c.cmd[0] != p.cmd[0] {
            // taglio di inquadratura: ci si va di colpo
            for k in ["zoom", "px", "py", "rol"] { let i = Creste2::ix(k); c.z[i] = p.v[i]; }
            c.or = 0.0;
        }
        if c.cmd[1] != p.cmd[1] { c.colpi.onda(&mut c.caso, 1.0); }
        if c.cmd[2] != p.cmd[2] { c.or = 0.0; }
        c.cmd = p.cmd;

        // --- tempo ---
        let m = p.mods(ear);
        let mm = |k: &str| m[ti(k)] as f64;
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.tinte.insegui(p, p.g("dis2"), sec);
        let reale = sec.min(0.05) as f64;
        let k = 1.0 - (-reale * 5.0).exp() as f32;
        // il numero di creste scorre anche fra un intero e l'altro
        for (i, q) in PARAMS.iter().enumerate() { c.z[i] = if q.4 && q.0 != "liv" { p.v[i] } else { c.z[i] + (p.v[i] - c.z[i]) * k }; }
        let morf = p.g("morf");
        if p.g("seme") != c.sa {
            if c.sm >= 0.5 { c.sda = c.sa; }
            c.sa = p.g("seme");
            c.sm = if morf < 0.05 { 1.0 } else { 0.0 };
        }
        c.sm = (c.sm + reale as f32 / morf.max(0.05)).min(1.0);
        c.colpi.batte(&mut c.caso, ear[3], p.g("akick"), p.g("dkick") as usize == ONDA, sec);
        let s = reale * p.g("speed") as f64;
        let v = 1.0 + mm("vel") * 3.0;
        c.tcam += s;
        c.ev = (c.ev + c.zg("evo") * 0.5 * v * s) % 256.0;
        c.fl = (c.fl + (c.zg("flu") * v + mm("flu") * 0.9) * s).rem_euclid(1.0);
        let passo = (c.zg("mar") * 0.5 * v + mm("mar") * 2.2) * s;
        c.mc += passo;
        if passo != 0.0 { c.me = (c.me + passo.abs() * 2.0 + s * 0.5).min(1.0); }
        let fila = c.fila();
        let (ava, par, liv) = (c.zg("ava"), c.zg("par"), c.zg("liv"));
        // chi esce di scena perde il suo scarto
        c.scarti = fila.iter().map(|x| (x.id, c.scarti.get(&x.id).unwrap_or(&0.0) + ava * 0.12 * v * s * (1.0 + par * (2.0 * (x.rk / liv).min(1.0) - 1.0) * 0.8))).collect();
        c.colpi.passa(s as f32, 3.5);
        c.gt = (c.gt + p.g("giro") as f64 * s) % 360.0;
        c.or = (c.or + (c.zg("gir") + mm("rot") * 90.0) * s) % 360.0;
        // storia dello spettro: entra dalla cresta vicina e scorre verso il fondo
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

        // --- vista ---
        let asp = dis.0 as f64 / dis.1 as f64;
        let vaga = c.zg("vaga");
        let zoom = c.zg("zoom") * (1.0 + vaga * 0.12 * (1.0 + (c.tcam * 0.17).sin())) * (1.0 + mm("zoom") * 0.35);
        let (si, co) = (c.zg("rol") + c.or + vaga * 8.0 * (c.tcam * 0.13).sin()).to_radians().sin_cos();
        let q = mm("scossa") * 0.03;
        let pan = [
            c.zg("px") + vaga * 0.12 * (c.tcam * 0.21).sin() + (c.caso.n() as f64 - 0.5) * q,
            c.zg("py") + vaga * 0.07 * (c.tcam * 0.16 + 2.0).sin() + (c.caso.n() as f64 - 0.5) * q,
        ];
        // da dove a dove servono i profili
        let mezzo = ((co * asp / 2.0).abs() + (si / 2.0).abs()) / zoom / 1.77778;
        let cx = pan[0] / 1.77778 + 0.5;
        let (ux, uw) = (cx - mezzo - 0.02, 2.0 * mezzo + 0.04);

        // --- numeri ---
        let col = c.tinte.mix((p.g("mix") as f64 + mm("mix")).min(1.0) as f32);
        let val = |k: &str| -> f64 {
            match k {
                "ux" => ux,
                "uw" => uw,
                "asp" => asp,
                "z" => zoom,
                "co" => co,
                "si" => si,
                "panx" => pan[0],
                "pany" => pan[1],
                "nl" => fila.len() as f64,
                "t" => c.fl + c.zg("fase"),
                "ev" => c.ev,
                "da" => c.sda as f64,
                "a" => c.sa as f64,
                "sm" => { let x = c.sm as f64; x * x * (3.0 - 2.0 * x) }
                "amp" => c.zg(k) * (1.0 + mm(k) * 0.9),
                "ruv" => c.zg(k) * (1.0 + mm(k) * 2.0),
                "spe" => if p.punta(SPE) && self.spettro.is_some() { 1.0 } else { 0.0 },
                "head" => c.testa as f64,
                "sta" => c.zg(k) * (1.0 + mm("ban") * 1.2),
                "neb" => c.zg(k) + mm(k) * 2.0,
                "laz" => c.zg(k).to_radians(),
                "filo" => c.zg(k) + mm(k) * 1.6,
                "gra" => c.zg(k) + mm(k) * 1.2,
                "gdm" => p.g(k) as f64,
                "lin" => (c.zg(k) + mm(k)).min(1.0),
                "inte" => c.zg(k) * (1.0 + mm(k) * 0.8),
                "nonde" => c.colpi.onde.len().min(4) as f64,
                k => c.zg(k),
            }
        };
        let mut u: Vec<f32> = CAMPI.iter().map(|k| val(k) as f32).collect();
        for i in 0..NLM {
            let Some(x) = fila.get(i) else { u.extend([0.0; 12]); continue };
            let o = c.scarti.get(&x.id).copied().unwrap_or(0.0);
            let (a, b) = ((o * 8.0).floor(), (o * 10.0).floor());
            let t = x.rk * 7.0 / liv;
            // terzo numero: quanto e' morbido il bordo della cresta
            let bordo = 0.0012 / zoom + (0.0048 + 0.008 * (6.0 - t).max(0.0)) * c.zg("bor");
            u.extend([a.rem_euclid(8192.0), o - a / 8.0, bordo, x.rk].map(|x| x as f32));
            u.extend([x.id.rem_euclid(3584) as f64, (o * 37.0).rem_euclid(std::f64::consts::TAU), b.rem_euclid(110000.0), o * 10.0 - b].map(|x| x as f32));
            // oltre il numero scelto le creste restano sotto il quadro finche' non si avanza
            u.extend([quota(t), 0.12 + t * 0.116, (x.rk - (liv - 1.0)).clamp(0.0, 1.0) * (1.0 - c.me) * 1.4, x.al].map(|x| x as f32));
        }
        u.extend(c.colpi.ultime().as_flattened());
        u.extend_from_slice(&col[..32]);
        debug_assert_eq!(u.len(), NU);
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&u));

        // --- disegno ---
        let ts = c.cat.tela(device, dis, F16);
        let rum = cre.rum.create_view(&Default::default());
        let b = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let tv = wgpu::BindingResource::TextureView;
        let bg = |k: usize, e: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &cre.bgl[k], entries: e });
        let gruppi = [
            bg(0, &[b(0, c.ub.as_entire_binding()), b(1, tv(&rum)), b(2, c.qb.as_entire_binding()), b(3, cre.p7.as_entire_binding())]),
            bg(1, &[b(0, c.ub.as_entire_binding()), b(1, tv(&rum)), b(2, tv(&c.pro.view))]),
        ];
        for (k, view, [x, y, lx, ly]) in [(0, &c.pro.view, [0, 0, NW, fila.len() as u32]), (1, &ts, Catena::ritaglio(p.g("spec"), dis))] {
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("creste2"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            r.set_pipeline(&cre.p[k]);
            r.set_bind_group(0, &gruppi[k], &[]);
            r.set_scissor_rect(x, y, lx, ly);
            r.draw(0..3, 0..1);
        }

        let tc = c.tinte.viva();
        let d = Dati { dis, reale: reale as f32, tcam: c.tcam as f32, giro: c.gt as f32, caso: c.caso.n(), fuoco: Some(1.0 + 2.0 * c.zg("bluf") as f32), fondo: [0.0; 4], ginocchio: 0.88, bianchi: [tc[0], tc[1], tc[2], p.g("lim")], linee: false };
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
        let mut p = Creste2::default();
        assert_eq!((p.g("seme"), p.g("liv"), p.g("flu"), p.g("onb"), p.g("onm")), (71.0, 7.0, 0.083, 0.0, 0.0));
        p.apply(&json!({ "seme": 9999, "liv": 30, "taglio": true, "onda": true, "dritta": true, "blud": 0.6, "col": ["#ff0000", "x", "#010203", "", "", "", "", "#040506"] }));
        assert_eq!((p.g("seme"), p.g("liv"), p.cmd, p.g("onb"), p.g("onm")), (999.0, 18.0, [1, 1, 1, 0], 1.0, 0.0));
        assert_eq!((p.json()["col"].as_array().unwrap().len(), &p.json()["col"][7]), (8, &json!("#040506")));
        let mut q = Creste2::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col, q.colb), (p.v, p.col, p.colb));
        for (k, i) in [("dbass", "amp"), ("dmid", "spe"), ("dhigh", "filo"), ("dkick", "onda")] { assert_eq!(TARGETS[q.g(k) as usize], i); }
        assert_eq!((TARGETS[SPE], TARGETS[ONDA]), ("spe", "onda"));
        p.apply(&json!({ "dkick": ti("mos") }));
        assert_eq!(p.g("onm"), 1.0);
    }

    #[test]
    fn tabelle_della_pagina() {
        // primi numeri del generatore della pagina (seme 71) e vicini in giro sulla tabella
        let r = rumore();
        assert_eq!(r[0][1], r[1][0]);
        assert_eq!((r[65535][1], r[65535][2], r[7][3]), (r[0][0], r[255][0], r[264][0]));
        let s = 71u32.wrapping_mul(1664525).wrapping_add(1013904223);
        assert_eq!(r[0][0], (s as f64 / 4294967296.0 - 0.5) as f32);
        // la quota cresce verso chi guarda e non fa salti
        for i in -20..120 { let t = i as f64 / 10.0; assert!((quota(t + 0.1) - quota(t)).abs() < 0.03, "{t}"); }
    }

    #[test]
    fn shader_validi() {
        for (n, s) in [("pro", sorgente(SH_PRO)), ("cre", sorgente(SH_CRE))] {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
        // ogni numero dello shader e' un parametro o e' calcolato in frame
        let calcolati = ["ux", "uw", "asp", "z", "co", "si", "panx", "pany", "nl", "t", "ev", "da", "a", "sm", "spe", "head", "nonde"];
        for k in CAMPI { assert!(calcolati.contains(&k) || PARAMS.iter().any(|p| p.0 == k), "{k}"); }
        assert_eq!(CAMPI.len() % 4, 0);
    }
}

/// misure e foto sulla scheda vera, senza finestra: `cargo test --release misura_creste2 -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use std::time::Instant;

    fn giro(g: &mut Gpu, dev: &wgpu::Device, q: &wgpu::Queue, p: &Creste2, ear: &[f32; 4], t: f32, res: (u32, u32)) {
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
    fn misura_creste2() {
        let (dev, q, mut g) = banco();
        let casi: Value = serde_json::from_str(&std::fs::read_to_string("../scratch/creste2/misure.json").unwrap()).unwrap();
        for (name, v) in casi.as_object().unwrap() {
            if std::env::var("CRESTE_SOLO").is_ok_and(|x| !x.split(',').any(|y| y == name)) { continue; }
            let mut p = Creste2::default();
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
            eprintln!("creste2 {name:22} 3840x2160  {best:6.2} ms");
        }
    }

    /// foto grezze RGBA in CRESTE_FOTO dai casi di casi.json, con gli stessi numeri della pagina
    #[test]
    #[ignore]
    fn foto_creste2() {
        let dir = std::path::PathBuf::from(std::env::var("CRESTE_FOTO").unwrap());
        let casi: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("casi.json")).unwrap()).unwrap();
        let (dev, q, mut g) = banco();
        let (w, h) = (1280u32, 720u32);
        for (name, v) in casi.as_object().unwrap() {
            let mut p = Creste2::default();
            p.apply(v);
            let ear = [v["_ear"].as_f64().unwrap_or(0.0) as f32; 4];
            g.spettro = v["_ear"].is_number().then(|| std::array::from_fn(|i| 0.5 + 0.5 * (i as f32 * 0.4).sin()));
            g.fasce = Default::default();
            g.chans.clear();
            giro(&mut g, &dev, &q, &p, &[0.0; 4], 0.0, (w, h));
            let c = g.chans.get_mut(&0).unwrap();
            (c.ev, c.fl, c.tcam, c.colpi.pk, c.testa, c.fr) = (3.7, 0.21, 22.5, 1.0, 0, 0.0);
            if let Some(x) = v["_mc"].as_f64() { (c.mc, c.me) = (x, 1.0); }
            if let Some(x) = v["_da"].as_f64() { (c.sda, c.sm) = (x as f32, 0.0); }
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
