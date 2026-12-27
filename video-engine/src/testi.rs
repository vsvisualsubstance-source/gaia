//! Testi (24/12/2026): "Tessuto Testi v2" (pagina WebGL2 di Mauro) portata nel motore come
//! generatore "testi". Fino a 800 righe di testo volano nello spazio in nove forme (Flux, Trama,
//! Listato, Cascata, Tunnel, Globo, Onda, Eco gigante, Vortice): un rettangolo per lettera, con la
//! posizione che dipende solo dal tempo, quindi se ne conosce anche il moto. Sopra: tagli e
//! riquadri specchiati, datamosh lungo il moto vero, scia, bagliore, freno alle aree chiare.
//!
//! I parametri hanno nomi e limiti della pagina (oggetto "testi" in ch.set), piu' le stringhe
//! "frasi" (una per riga), "parole" (per i testi generati) e "file" (il "Font caricato"). Righe e
//! atlante dei caratteri li prepara un altro thread (lettere.rs). L'audio viene dalle bande del
//! motore (niente snare) e parte a zero. Non ci sono mouse, SVG e "comandi a colpi".
//!
//! Le lettere costano poco: il disegno arriva a 1080, 1440 o 2160 righe (qualita' leggera, normale,
//! alta), piu' degli altri tessuti, perche' il testo si legge meglio.

use crate::lettere::{self, Chiesto, Fatto};
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Passo, Tinte, Tx, MAXP, MAXT};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{mpsc, Arc};

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 92] = [
    // Testi
    f("mie", 0.2, 0.0, 1.0), f("miec", 1.0, 0.3, 6.0), n("voc", 0.0, 0.0, 4.0), n("font", 1.0, 0.0, 6.0), f("camb", 0.3, 0.0, 3.0),
    f("scr", 0.0, 0.0, 1.0), f("glit", 0.02, 0.0, 1.0),
    // Forma (colo: il cursore della pagina arriva a 6, ma il suo preset Trama usa 8)
    n("forma", 0.0, 0.0, 8.0), f("morf", 1.5, 0.0, 10.0), n("n", 170.0, 2.0, 800.0), n("car", 40.0, 4.0, 96.0), f("prof", 9.0, 0.5, 20.0),
    f("larg", 1.0, 0.2, 3.0), f("vuoto", 0.35, 0.0, 1.5), f("mur", 0.25, 0.0, 1.0), f("vert", 0.45, 0.0, 1.0), f("scor", 0.0, 0.0, 1.0),
    n("colo", 2.0, 1.0, 8.0), n("lati", 0.0, 0.0, 8.0), f("par", 0.6, 0.0, 1.0), f("onda", 0.3, 0.0, 3.0), f("tors", 0.0, -3.0, 3.0),
    // Carattere
    f("corpo", 1.0, 0.1, 8.0), f("cvar", 0.3, 0.0, 1.0), f("cond", 1.0, 0.3, 2.5), f("condv", 0.75, 0.3, 1.5), f("trk", 1.0, 0.6, 4.0),
    f("peso", 0.0, -0.5, 1.0), f("gras", 0.12, 0.0, 1.0), f("cont", 0.0, 0.0, 1.0), f("barr", 0.0, 0.0, 1.0), f("evid", 0.0, 0.0, 1.0),
    f("gig", 0.04, 0.0, 0.5), f("gigx", 4.0, 1.0, 14.0), f("gigl", 0.3, 0.0, 1.0),
    // Movimento
    f("speed", 0.9, 0.0, 3.0), f("vel", 1.0, -4.0, 4.0), f("vvar", 0.6, 0.0, 1.0), f("evo", 0.5, 0.0, 3.0),
    // Datamosh. onm = la spunta: spento, resta spento anche con l'audio e i preset
    n("onm", 1.0, 0.0, 1.0), f("mosh", 0.25, 0.0, 1.0), f("moshc", 0.4, 0.0, 1.0), n("moshb", 26.0, 6.0, 160.0), f("moshv", 1.2, 0.0, 4.0),
    f("moshr", 1.2, 0.05, 12.0), f("moshd", 0.985, 0.8, 1.0),
    // Tagli
    n("tagm", 0.0, 0.0, 2.0), f("tag", 0.0, 0.0, 1.0), n("tagn", 14.0, 2.0, 80.0), f("tagv", 3.0, 0.0, 20.0), f("spec", 0.0, 0.0, 1.0), f("specz", 2.4, 1.0, 6.0),
    // Camera
    f("yaw", 0.0, -180.0, 180.0), f("pit", 0.0, -89.0, 89.0), f("rol", 0.0, -180.0, 180.0), f("dist", 2.6, 0.2, 12.0), f("fov", 50.0, 15.0, 120.0),
    f("orb", 0.0, -60.0, 60.0), f("gir", 0.0, -60.0, 60.0), f("vaga", 0.15, 0.0, 1.0), f("fuoco", 2.6, 0.2, 12.0), f("sfoc", 0.15, 0.0, 2.0),
    // Scia e luce
    f("scia", 0.0, 0.0, 0.99), f("sciaz", 0.985, 0.94, 1.06), f("sciar", 0.0, -3.0, 3.0), f("bag", 0.2, 0.0, 2.0), f("nucleo", 0.1, 0.0, 1.0),
    f("inte", 1.0, 0.1, 3.0), f("lvar", 0.35, 0.0, 1.0), f("neb", 0.15, 0.0, 2.0), f("filo", 0.0, 0.0, 1.0), f("freno", 1.0, 0.0, 2.0),
    // Colore. inv: 0 nessuna, 1 negativo, 2 tinta complementare, 3 solo luce
    n("cmod", 0.0, 0.0, 3.0), f("tvar", 0.0, 0.0, 1.0), n("inv", 0.0, 0.0, 3.0), f("invq", 1.0, 0.0, 1.0),
    f("sat", 1.1, 0.0, 2.0), f("contr", 1.0, 0.5, 2.0), f("lum", 1.0, 0.2, 1.5), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 90.0),
    // Palette
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 1.0, 0.0, 23.0), f("abass", 0.0, 0.0, 1.0), n("dmid", 15.0, 0.0, 23.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 6.0, 0.0, 23.0), f("ahigh", 0.0, 0.0, 1.0), n("dkick", 16.0, 0.0, 23.0), f("akick", 0.0, 0.0, 1.0),
    n("res", 1.0, 0.0, 2.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 24] = ["", "corpo", "vel", "peso", "inte", "mie", "glit", "mosh", "tag", "spec", "barr", "evid", "cont", "trk", "onda", "spe", "zoom", "rot", "scossa", "bag", "scia", "tinta", "inv", "mix"];
/// "Spettro nei caratteri"
pub const SPE: usize = 15;
fn ti(k: &str) -> usize { TARGETS.iter().position(|t| *t == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    // testo, parole chiave, funzioni, numeri e segni, frasi mie, fondo
    const COL_A: &'static [&'static str] = &["#d6f5d0", "#a868ff", "#3c7cff", "#ff8a1e", "#46ff1e", "#000000"];
    const COL_B: &'static [&'static str] = &["#14e6a0", "#58d860", "#ffe100", "#ff2a1e", "#e8f4ff", "#000000"];
    const CMD: &'static [&'static str] = &["nuovi", "pulisci", "taglio"];
}
type P = Pag<D>;

/// parametri di un canale: i cursori, le palette e i testi dell'utente
#[derive(Clone, Debug, PartialEq)]
pub struct Testi {
    pub p: P,
    pub frasi: Arc<str>,
    pub parole: Arc<str>,
    pub file: Arc<str>,
}
impl Default for Testi {
    fn default() -> Self { Self { p: P::default(), frasi: lettere::FRASI.into(), parole: lettere::PAROLE.into(), file: "".into() } }
}
impl Testi {
    /// come le altre pagine; "reset" lascia i testi dell'utente
    pub fn apply(&mut self, v: &Value) {
        self.p.apply(v);
        for (k, dst, max) in [("frasi", &mut self.frasi, 16000), ("parole", &mut self.parole, 4000), ("file", &mut self.file, 1000)] {
            if let Some(s) = v[k].as_str() {
                if **dst != *s { *dst = s.chars().take(max).collect::<String>().into(); }
            }
        }
    }
    pub fn json(&self) -> Value {
        let mut v = self.p.json();
        v["frasi"] = json!(&*self.frasi);
        v["parole"] = json!(&*self.parole);
        v["file"] = json!(&*self.file);
        v
    }
}

// ---------- lettere ----------
/// numeri dello shader delle lettere, in fila; poi i vec4
const CAMPI: [&str; 62] = [
    "n", "nc", "car", "NM", "seme", "g0", "g1", "mo", "Ta", "Tb", "T0a", "T0b", "Te", "Te0", "Tc", "Tg", "F", "asp", "hh", "prof", "larg", "vuoto", "mur", "vert", "scor", "colo", "lati", "par", "onda",
    "tors", "corpo", "cvar", "cond", "condv", "trk", "gras", "barr", "evid", "gig", "gigx", "gigl", "vvar", "mie", "miec", "miek", "scr", "glit", "spe", "inte", "lvar", "neb", "fuoco", "sfoc", "cmod",
    "tvar", "tin", "gt", "dz", "nch", "peso", "cont", "dett",
];
/// V, eye, V0, eye0, colori, spettro
/// colori mandati allo shader (`C` in `struct U`): non MAXC, che e' della pagina che ne ha di piu'
const NCOL: usize = 6;
const VEC: usize = 3 + 1 + 3 + 1 + NCOL + 16;
const NU: usize = CAMPI.len().next_multiple_of(4) + VEC * 4;

const SH_LET: &str = r#"
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var X: texture_2d<f32>;
@group(0) @binding(2) var A: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
const PI = 3.14159265;
const NEAR = 0.05;
fn md(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn sq(i: i32) -> f32 { let k = clamp(i, 0, 63); return u.Q[k / 4][k % 4]; }
fn sp(x0: f32) -> f32 { let x = clamp(x0, 0.0, 1.0) * 63.0; let i = i32(x); return mix(sq(i), sq(i + 1), x - f32(i)); }
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2<f32>(1.0, 0.0)), f.x), mix(h2(i + vec2<f32>(0.0, 1.0)), h2(i + 1.0), f.x), f.y) * 2.0 - 1.0;
}
fn riga(c: f32, row: f32) -> vec4<f32> { return textureLoad(X, vec2<i32>(i32(c), i32(row)), 0); }
fn rip(g: f32) -> bool { return (g > 2.5 && g < 6.5) || g > 7.5; }
fn vr(l: f32) -> f32 { return mix(1.0, 0.35 + 1.5 * h1(l * 1.31 + 4.0), u.vvar); }
// fase 0-1 nel percorso e giro. Il tempo e' in due pezzi (T.x fermo per 64 secondi): dopo ore il
// movimento resta liscio
fn avanti(h: f32, k: f32, T: vec2<f32>) -> vec2<f32> {
    let a = h + T.x * k;
    let b = fract(a) + T.y * k;
    return vec2<f32>(fract(b), md(floor(a) + floor(b), 997.0));
}
fn fase(g: f32, l: f32, T: vec2<f32>) -> vec2<f32> {
    if ((g > 4.5 && g < 5.5) || (g > 6.5 && g < 7.5)) { return vec2<f32>(1.0, 0.0); }
    var h = l / u.n;
    var k = 0.05;
    if (g < 3.5) {
        var b = l;
        if (g > 1.5 && g < 2.5) { b = floor(l / 5.0); }
        h = h1(b * 1.7 + 2.0);
        k = 0.13;
        if (g < 0.5) { k = 0.11; } else if (g < 1.5) { k = 0.095; } else if (g < 2.5) { k = 0.075; }
        k *= vr(b);
    } else if (g < 4.5) { k = 0.09; } else if (g < 6.5) { k = 0.07; }
    return avanti(h, k, T);
}
struct R { row: f32, len: f32, W: f32, Wr: f32, rl: f32, wt: f32, mia: f32, S: f32, gg: f32 };
struct K { c: vec3<f32>, r: vec3<f32>, u: vec3<f32>, a: f32 };
fn xc(q: R, c: f32, rp: bool) -> f32 {
    if (rp) { return floor(c / q.len) * q.Wr + riga(md(c, q.len) + 1.0, q.row).y; }
    return riga(min(c, q.len - 1.0) + 1.0, q.row).y;
}
fn giro(th: f32, R0: f32) -> vec3<f32> {
    var k = 1.0;
    if (u.lati > 2.5) {
        let s = 2.0 * PI / u.lati;
        let m = md(th + PI / u.lati, s) - s * 0.5;
        k = cos(s * 0.5) / cos(m) * 1.12;
    }
    return vec3<f32>(cos(th), sin(th), 0.0) * R0 * k;
}
fn forma(g: f32, l: f32, c: f32, q: R, T: vec2<f32>, Te: f32) -> K {
    var o: K;
    o.a = 1.0;
    let f = fase(g, l, T);
    var t = f.x;
    let e = h1(l * 2.3 + f.y * 3.7 + 1.0);
    let e2 = h1(l * 4.1 + f.y * 1.9 + 5.0);
    let e3 = h1(l * 5.7 + f.y * 2.3 + 8.0);
    let S = q.S;
    var ax = S * u.cond * u.trk;
    var H = u.hh * u.larg;
    var Wd = u.hh * u.asp * u.larg;
    let rp = rip(g);
    let x0 = xc(q, c, rp);
    var x = x0 * ax;
    var w = q.wt * ax;
    o.r = vec3<f32>(1.0, 0.0, 0.0);
    o.u = vec3<f32>(0.0, 1.0, 0.0);
    if (g < 0.5) {
        let z = mix(-u.prof, u.dz + 0.6, t);
        o.a = ss(0.0, 0.18, t) * ss(1.0, 0.93, t);
        let la = max(u.asp / 1.78, 0.6);
        if (e3 < u.mur) {
            let s = floor(e * 4.0);
            let k = (e2 - 0.5) * 2.0;
            let b = vec2<f32>(1.95, 1.12) * u.larg * vec2<f32>(la, 1.0);
            x -= w * 0.5;
            if (s < 1.0) { o.r = vec3<f32>(0.0, 0.0, -1.0); o.c = vec3<f32>(-b.x, k * b.y, z - x); }
            else if (s < 2.0) { o.r = vec3<f32>(0.0, 0.0, 1.0); o.c = vec3<f32>(b.x, k * b.y, z + x); }
            else {
                let y = select(1.0, -1.0, s < 3.0);
                o.u = vec3<f32>(0.0, 0.0, y);
                o.c = vec3<f32>(k * b.x * 0.9 + x, y * b.y, z);
            }
        } else {
            var d = vec2<f32>(e, e2) * 2.0 - 1.0;
            let m = max(abs(d.x), abs(d.y));
            if (u.vuoto >= m) { d *= max(m, u.vuoto) / max(m, 0.02); }
            o.c = vec3<f32>(d * vec2<f32>(2.7 * la, 1.7) * u.larg + vec2<f32>(x - w * 0.5, 0.0), z);
            o.c.y += u.onda * 0.25 * vn(vec2<f32>(o.c.x * 0.8, Te + l));
        }
    } else if (g < 1.5) {
        let z = (e3 - 0.5) * u.prof;
        let k = max((u.dz - z) / u.dz, 0.15);
        H *= k;
        Wd *= k;
        o.a = ss(0.0, 0.03, t) * ss(1.0, 0.97, t);
        if (h1(l * 6.3 + 3.0) < u.vert) {
            ax *= u.condv;
            o.r = vec3<f32>(0.0, -1.0, 0.0) * u.condv;
            o.u = vec3<f32>(1.0, 0.0, 0.0);
            x = x0 * ax;
            w = q.wt * ax;
            o.c = vec3<f32>((h1(l * 3.3) * 2.0 - 1.0) * Wd, mix(H + w, -H, t) - x, z);
        } else if (h1(l * 8.9 + 1.0) < u.scor) {
            o.c = vec3<f32>(mix(Wd, -Wd - w, t) + x, (e * 2.0 - 1.0) * H, z);
        } else {
            o.c = vec3<f32>((e * 2.0 - 1.0) * Wd * 1.05 - w * 0.5 + x, mix(H + S, -H - S, t), z);
        }
        let p = o.c.xy;
        o.c.x += u.onda * 0.12 * vn(vec2<f32>(p.y, Te + l));
        o.c.y += u.onda * 0.12 * vn(vec2<f32>(p.x, Te + l + 9.0));
    } else if (g < 2.5) {
        let b = floor(l / 5.0);
        let j = md(l, 5.0);
        t = fase(g, b * 5.0, T).x;
        let k = md(b, u.colo);
        let cw = 2.0 * Wd / u.colo;
        var lh = u.hh * 0.062 * 1.75;
        if (q.gg > 0.5) { lh = S * 1.3; }
        o.c = vec3<f32>(-Wd + (k + 0.075) * cw + x, mix(H + 0.1, -H - lh * 5.0, t) - j * lh, (h1(b * 3.0) - 0.5) * u.prof * 0.6);
        o.a = ss(0.0, 0.03, t) * ss(1.0, 0.96, t);
        if (q.mia < 0.5 && q.gg < 0.5 && x > cw * 0.95) { o.a = 0.0; }
    } else if (g < 3.5) {
        let z = -floor(e3 * 4.0) / 4.0 * u.prof;
        let k = (u.dz - z) / u.dz;
        let d = 2.0 * H * k / u.car;
        let y = H * k - (c + 0.5) * d;
        let p = t * 2.0 - (c + 0.5) / u.car;
        o.c = vec3<f32>((floor(h1(l * 3.3) * 64.0) / 32.0 - 1.0 + 0.015) * Wd * k, y, z);
        o.a = 0.0;
        if (p > 0.0 && c <= u.car - 0.5) { o.a = exp(-p * 2.0) + 1.2 * ss(1.6 / u.car, 0.0, p); }
    } else if (g < 5.5) {
        let gl = g > 4.5;
        let la = PI * (l + 0.7) / (u.n + 0.4);
        var nr = max(1.0, floor(u.car / q.len));
        if (gl) { nr = max(1.0, floor(u.car * sin(la) / q.len + 0.3)); }
        let tot = nr * q.Wr;
        var a = x0 / tot * 2.0 * PI;
        o.a = select(0.0, 1.0, c < nr * q.len);
        if (!gl) {
            let z = mix(-u.prof, u.dz + 0.4, t);
            let R0 = u.larg * (1.0 + u.onda * 0.5 * vn(vec2<f32>(z * 0.7, Te + l * 0.02)));
            a = -a + u.tors * z + (md(l, 2.0) - 0.5) * Te * 0.5;
            if (u.lati <= 2.5) { a += h1(l) * 6.0; }
            let p = giro(a, R0);
            let p2 = giro(a - 0.01, R0);
            o.c = vec3<f32>(p.xy, z);
            o.r = normalize(p2 - p);
            o.u = normalize(mix(vec3<f32>(-o.r.y, o.r.x, 0.0), vec3<f32>(0.0, 0.0, 1.0), u.par));
            let m = max(1.0, tot * S * u.cond * 0.95 / (2.0 * PI * R0 * select(1.0, 1.1, u.lati > 2.5)));
            o.r /= m;
            o.u /= m;
            o.a *= ss(0.0, 0.15, t) * ss(1.0, 0.94, t);
        } else {
            let R0 = 1.05 * u.larg;
            a += (h1(l) - 0.5) * Te * 1.2 + h1(l + 3.0) * 6.0 + u.tors * la;
            let d = vec3<f32>(sin(la) * sin(a), cos(la), sin(la) * cos(a));
            let k = 1.0 + u.onda * 0.45 * vn(d.xy * 2.0 + d.z + Te);
            o.c = d * R0 * k;
            o.r = vec3<f32>(cos(a), 0.0, -sin(a));
            o.u = vec3<f32>(-cos(la) * sin(a), sin(la), -cos(la) * cos(a));
            let m = max(1.0, max(tot * S * u.cond * 0.95 / (2.0 * PI * R0 * max(sin(la), 0.02)), S / (PI * R0 / u.n) * 1.05));
            o.r /= m;
            o.u /= m;
        }
    } else if (g < 6.5) {
        let nr = max(1.0, floor(u.car / q.len));
        let tot = nr * q.Wr * ax;
        x -= tot * 0.5;
        let z = mix(-u.prof, u.dz + 0.3, t);
        let b = vec2<f32>(x * 0.55, z * 0.55);
        let y = u.onda * 0.62 * vn(b + vec2<f32>(0.0, Te * 0.35));
        let y2 = u.onda * 0.62 * vn(b + vec2<f32>(0.02, Te * 0.35));
        o.c = vec3<f32>(x, y - 0.35 * u.larg, z);
        o.r = normalize(vec3<f32>(0.02 / 0.55, y2 - y, 0.0));
        o.u = normalize(mix(vec3<f32>(-o.r.y, o.r.x, 0.0), vec3<f32>(0.0, 0.0, -1.0), u.par));
        o.a = select(0.0, 1.0, c < nr * q.len) * ss(0.0, 0.2, t) * ss(1.0, 0.93, t);
    } else if (g < 7.5) {
        let k = l / max(u.n - 1.0, 1.0);
        let s = min(1.75 * Wd / max(q.wt * u.cond * u.trk, 0.01), 1.5 * H) * u.corpo;
        x = (riga(c + 1.0, q.row).y - q.wt * 0.5) * s * u.cond * u.trk;
        let an = u.tors * k * 3.0 + u.onda * 0.12 * sin(Te * 0.9 + k * 4.0) * k;
        let ca = cos(an);
        let sa = sin(an);
        var p = mat2x2<f32>(ca, sa, -sa, ca) * vec2<f32>(x, u.onda * 0.18 * s * sin(x * 1.3 + Te * 2.0 - k * 5.0) * k);
        p += u.onda * 0.5 * k * vec2<f32>(sin(Te * 1.1 + k * 3.5), cos(Te * 0.83 + k * 2.9) * 0.6);
        o.c = vec3<f32>(p, -k * u.prof);
        o.r = vec3<f32>(ca, sa, 0.0) * s / S;
        o.u = vec3<f32>(-sa, ca, 0.0) * s / S;
        o.a = select(0.5 * exp(-k * 2.2), 1.0, l < 0.5);
    } else {
        let Ls = u.car * S * 0.62 * u.cond * u.trk;
        let s = max(t * u.n * Ls + x, 0.0001);
        let aa = S * 1.7 / (2.0 * PI);
        let th = sqrt(2.0 * s / aa);
        let R1 = aa * th;
        let ph = -th;
        o.a = select(0.0, ss(0.0, 0.06, t) * ss(1.0, 0.9, t), x < Ls);
        o.c = vec3<f32>(cos(ph) * R1 * u.larg, sin(ph) * R1 * u.larg, -u.prof * exp(-R1 * 1.3));
        o.r = vec3<f32>(sin(ph), -cos(ph), 0.0);
        o.u = vec3<f32>(cos(ph), sin(ph), 0.0);
        o.c.z += u.onda * 0.4 * vn(o.c.xy * 1.5 + Te);
    }
    return o;
}
fn tinta(c: vec3<f32>, a: f32) -> vec3<f32> {
    let k = vec3<f32>(0.57735);
    return max(c * cos(a) + cross(k, c) * sin(a) + k * dot(k, c) * (1.0 - cos(a)), vec3<f32>(0.0));
}
fn vista(v: array<vec4<f32>, 3>, p: vec3<f32>) -> vec3<f32> { return vec3<f32>(dot(v[0].xyz, p), dot(v[1].xyz, p), dot(v[2].xyz, p)); }

struct VO {
    @builtin(position) pos: vec4<f32>,
    @location(0) vc: vec4<f32>,
    @location(1) uv: vec4<f32>,
    @location(2) vd: vec3<f32>,
    @location(3) vm: vec4<f32>,
};
@vertex fn vs_let(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VO {
    var o: VO;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let nc = u32(u.nc);
    let l = f32(ii / nc);
    let c = f32(ii % nc);
    let cn = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let gg = select(u.g1, u.g0, u.mo < 0.5);
    let eco = gg > 6.5 && gg < 7.5;
    let lis = gg > 1.5 && gg < 2.5;
    var lb = l;
    if (lis) { lb = floor(l / 5.0); }
    let T = vec2<f32>(u.Ta, u.Tb);
    let f = fase(gg, l, T);
    var hc = 0.0;
    if (eco) { lb = 0.0; } else { hc = h1(lb * 7.7 + 3.0); }
    let k2 = md(floor(u.Tc + hc), 997.0);
    let vita = fract(u.Tc + hc);
    let h = h1(lb * 3.13 + f.y * 7.7 + k2 * 1.37 + u.seme * 0.71 + 11.0);
    var q: R;
    if (u.NM > 0.5 && ((eco && u.mie > 0.0) || (!eco && h < u.mie))) { q.mia = 1.0; }
    let rp = rip(gg);
    var kk = floor(lb * 7.0 + f.y + k2 * 3.0 + u.seme);
    if (eco) { kk = k2 + u.seme; }
    if (q.mia > 0.5) {
        var i = kk;
        if (lis) { i = kk + md(l, 5.0); }
        else if (!eco) { i = select(floor(h1(l * 9.1 + 2.0) * u.NM), l, rp) + f.y + k2; }
        q.row = 400.0 + md(i, u.NM);
    } else {
        var i = floor(h1(l * 2.7 + f.y) * 5.0);
        if (lis) { i = md(l, 5.0); }
        if (eco) { i = 0.0; }
        q.row = floor(h1(kk * 1.17 + h * 31.0) * 80.0) * 5.0 + i;
    }
    var t0 = riga(0.0, q.row);
    if (rp && q.mia < 0.5) {
        for (var i = 1; i < 5 && t0.x < 9.0; i++) {
            q.row = floor(q.row / 5.0) * 5.0 + md(q.row + 1.0, 5.0);
            t0 = riga(0.0, q.row);
        }
    }
    q.len = t0.x;
    q.W = t0.y;
    q.Wr = t0.z;
    q.rl = q.len;
    if (q.mia < 0.5 && !eco) { q.rl = min(q.len, max(3.0, floor(u.car * select(0.4 + 0.6 * h1(l * 5.1 + f.y), 1.0, lis)))); }
    if (!rp && c >= q.rl) { return o; }
    let te = riga(q.rl, q.row);
    q.wt = te.y + te.w * 0.5;
    let ci = select(c, md(c, q.len), rp);
    let tx0 = riga(ci + 1.0, q.row);
    if (!eco && h1(lb * 9.7 + f.y * 1.1 + 6.0) < u.gig) { q.gg = 1.0; }
    q.S = 0.075 * u.corpo * exp((h1(lb * 2.9 + f.y) - 0.5) * 2.0 * u.cvar) * select(1.0, u.miec * (1.0 + u.miek * 1.2), q.mia > 0.5) * select(1.0, u.gigx, q.gg > 0.5);
    let bn = u.spe * sp(fract(ci * 0.031 + h1(l + 3.0)));
    var a = forma(u.g1, l, c, q, T, u.Te);
    if (u.mo < 1.0) {
        let a2 = forma(u.g0, l, c, q, T, u.Te);
        a.c = mix(a2.c, a.c, u.mo);
        a.r = mix(a2.r, a.r, u.mo);
        a.u = mix(a2.u, a.u, u.mo);
        a.a = mix(a2.a, a.a, u.mo);
    }
    let p = vista(u.V, a.c - u.eye.xyz);
    let Dz = -p.z;
    if (Dz < NEAR || a.a <= 0.002) { return o; }
    // scrittura a macchina, con il cursore in punta
    var cur = 0.0;
    if (u.scr > 0.0) {
        let av = vita / max(u.scr * 0.6, 0.001) * select(q.rl, q.len, rp);
        let w = select(c, ci, rp);
        if (w > av) { return o; }
        if (w > av - 1.0) { cur = 1.0; }
    }
    var gi = tx0.x;
    let sm = h1(l * 13.7 + c * 3.1 + floor(u.Tg * (6.0 + 10.0 * h1(c + l))) * 0.77);
    if (sm < u.glit && gi > 0.5) { gi = 1.0 + floor(h1(sm * 977.0 + c) * min(u.nch - 1.0, 94.0)); }
    let W = q.S * (1.0 + bn * 1.6);
    // mezza cella: 128 pixel per un corpo di 80
    let e = cn * 0.8;
    let v = p + vista(u.V, a.r * W * u.cond) * e.x + vista(u.V, a.u * W) * e.y;
    let vz = -v.z;
    if (vz < NEAR) { return o; }
    let s = v.xy / vz * u.F;
    // la pagina ha la y in su: la riga 0 della texture e' in basso
    o.pos = vec4<f32>(s.x / u.asp * vz, -s.y * vz, vz - NEAR, vz);
    // moto della lettera dal fotogramma di prima, solo se serve al datamosh
    if (u.dett > 0.5) {
        var b = a.c;
        if (u.mo >= 1.0) { b = forma(u.g1, l, c, q, vec2<f32>(u.T0a, u.T0b), u.Te0).c; }
        let p0 = vista(u.V0, b - u.eye0.xyz);
        if (p0.z < -NEAR) { o.vm = vec4<f32>(clamp((p.xy / Dz - p0.xy / -p0.z) * u.F * vec2<f32>(1.0 / u.asp, 1.0) * 0.5, vec2<f32>(-0.12), vec2<f32>(0.12)), 0.0, 0.0); }
    }
    o.uv = vec4<f32>((vec2<f32>(md(gi, 16.0), floor(gi / 16.0)) + vec2<f32>(cn.x, -cn.y) * 0.5 + 0.5) / 16.0, e);
    let lr = h1(lb * 11.3 + f.y * 2.1);
    var lz = mix(1.0, 0.12 + 0.88 * lr * lr * 1.4, u.lvar);
    if (q.mia > 0.5) { lz = max(lz, 0.75); }
    if (q.gg > 0.5) { lz = u.gigl; }
    if (eco) { lz = 1.0; }
    let tra = gg > 0.5 && gg < 1.5;
    let ve2 = tra && h1(l * 6.3 + 3.0) < u.vert;
    let hr = h1(l * 17.3 + f.y * 3.0 + 1.0);
    let cl = tx0.z;
    var k = u.C[0].xyz;
    if (u.cmod < 0.5) { k = u.C[i32(cl)].xyz; }
    else if (u.cmod < 1.5) {
        var i = i32(hr * 4.0);
        if (tra) { i = select(2, 0, hr < 0.8) + select(0, 1, ve2); }
        k = u.C[i].xyz;
    } else if (u.cmod < 2.5) {
        let z = clamp((Dz - u.fuoco * 0.4) / (u.fuoco * 1.6), 0.0, 1.0);
        if (z < 0.5) { k = mix(u.C[2].xyz, u.C[0].xyz, z * 2.0); } else { k = mix(u.C[0].xyz, u.C[1].xyz, z * 2.0 - 1.0); }
    }
    if (cl > 3.5 && (u.cmod < 0.5 || (u.cmod < 1.5 && (tra || fract(hr * 13.0) < 0.35)))) { k = u.C[4].xyz; }
    k = tinta(k, u.tin + select(u.gt, 0.0, ve2 || q.mia > 0.5) + u.tvar * (hr - 0.5) * 6.28);
    let co = u.sfoc * min(abs(1.0 - u.fuoco / Dz), 2.5) * 0.06;
    var bo = 0.0;
    if (h1(l * 19.1 + f.y) < u.gras || (u.cmod > 0.5 && u.cmod < 1.5 && tra && hr >= 0.8 && !ve2 && u.gras > 0.0)) { bo = 1.0; }
    o.vc = vec4<f32>(k, u.inte * a.a * lz * exp(-u.neb * Dz * 0.45) * ss(NEAR, 0.45, Dz) * (1.0 + bn * 1.5));
    var ev = cur;
    if (!eco && h1(l * 29.0 + f.y * 1.3 + k2) < u.evid) { ev = 1.0; }
    o.vd = vec3<f32>(tx0.w * 0.5 * u.trk, select(0.0, 1.0, h1(l * 23.0 + f.y * 1.7 + k2) < u.barr), ev);
    o.vm.z = bo;
    o.vm.w = co * u.hh / W * 0.12;
    return o;
}
fn luce(i: VO) -> vec4<f32> {
    let s = textureSample(A, smp, i.uv.xy).r;
    let y = i.uv.w;
    let e = max(length(vec2<f32>(dpdx(y), dpdy(y))), 1e-5);
    let aw = clamp(e + i.vm.w, 1e-4, 0.28);
    let dd = (s - 0.5) * 0.3 + u.peso * 0.055 + i.vm.z * 0.022;
    var a = clamp(dd / aw + 0.5, 0.0, 1.0);
    let th = max(0.018 + max(u.peso, 0.0) * 0.02, e * 1.3);
    let in2 = clamp((dd - th) / aw + 0.5, 0.0, 1.0);
    a = mix(a, a - in2, u.cont) * ss(0.0, 0.1, s);
    let ix = step(abs(i.uv.z), i.vd.x + e * 0.5);
    if (i.vd.z > 0.5) { a = ix * step(abs(y - 0.03), 0.56) * (1.0 - a) * 0.62; }
    if (i.vd.y > 0.5) { a = max(a, ix * clamp((max(0.022, e * 0.6) - abs(y)) / e + 0.5, 0.0, 1.0) * 0.75); }
    a /= 1.0 + i.vm.w * 3.0;
    return vec4<f32>(i.vc.rgb * i.vc.a * a, a);
}
@fragment fn fs_let(i: VO) -> @location(0) vec4<f32> {
    let c = luce(i);
    if (c.a * i.vc.a < 0.0005) { discard; }
    return vec4<f32>(c.rgb, 1.0);
}
struct FO { @location(0) c: vec4<f32>, @location(1) m: vec4<f32> };
@fragment fn fs_let2(i: VO) -> FO {
    let c = luce(i);
    if (c.a * i.vc.a < 0.0005) { discard; }
    var o: FO;
    o.c = vec4<f32>(c.rgb, 1.0);
    o.m = vec4<f32>(i.vm.xy * c.a, c.a, 1.0);
    return o;
}
"#;

fn sorgente_lettere() -> String {
    let mut s = String::from("struct U {\n");
    for c in CAMPI { s += &format!("    {c}: f32,\n"); }
    for k in CAMPI.len()..CAMPI.len().next_multiple_of(4) { s += &format!("    vuoto{k}: f32,\n"); }
    s += "    V: array<vec4<f32>, 3>,\n    eye: vec4<f32>,\n    V0: array<vec4<f32>, 3>,\n    eye0: vec4<f32>,\n    C: array<vec4<f32>, 6>,\n    Q: array<vec4<f32>, 16>,\n};\n";
    s + pagina::BASE + SH_LET
}

// ---------- effetti ----------
/// tagli: strisce, colonne o quadrati spostati; riquadri grandi specchiati e ingranditi
const SH_TAGLIO: &str = r#"
struct U { tagm: f32, tag: f32, tagn: f32, tk: f32, spec: f32, specz: f32, asp: f32, z: f32 };
@fragment fn fs_taglio(i: VOut) -> @location(0) vec4<f32> {
    var p = i.uv;
    if (u.spec > 0.0) {
        let g = vec2<f32>(5.0, 4.0);
        let c = floor(p * g);
        let h = h2(c + floor(u.tk * 0.23 + h2(c) * 4.0) * vec2<f32>(7.1, 3.3) + 40.0);
        if (h < u.spec * 0.5) {
            let f = fract(p * g) - 0.5;
            let k = floor(u.tk * 0.23);
            let o = vec2<f32>(h2(c + k * 1.7 + 3.0), h2(c * 2.0 + k * 2.1 + 9.0));
            p = mix(vec2<f32>(0.2), vec2<f32>(0.8), o) + vec2<f32>(-f.x, f.y) / g / u.specz;
        }
    }
    if (u.tag > 0.0) {
        let k = floor(u.tk);
        var g = vec2<f32>(1.0, u.tagn);
        if (u.tagm > 0.5) { g = vec2<f32>(u.tagn, 1.0); }
        if (u.tagm > 1.5) { g = vec2<f32>(floor(u.tagn * u.asp * 0.6) + 1.0, floor(u.tagn * 0.6) + 1.0); }
        let c = floor(p * g);
        let h = h2(c + k * vec2<f32>(3.7, 9.1) + 1.0);
        if (h < 0.2 + u.tag * 0.55) {
            let d = vec2<f32>(h2(c + k * 1.3 + 20.0), h2(c + k * 2.9 + 60.0)) - 0.5;
            var q = vec2<f32>(d.x, 0.0);
            if (u.tagm > 0.5) { q = vec2<f32>(0.0, d.x); }
            if (u.tagm > 1.5) { q = d; }
            p += q * u.tag * 0.7;
        }
    }
    return vec4<f32>(tx(A, smp, fract(p)).rgb, 1.0);
}
"#;
/// colore dei blocchi: aggiornato di rado, resta indietro rispetto alle lettere. Un pixel per blocco
/// (nella pagina ogni pixel del blocco rifa' lo stesso conto)
const SH_CROMA: &str = r#"
struct U { resx: f32, resy: f32, bs: f32, tk: f32, pr: f32, a: f32, b: f32, c: f32 };
@fragment fn fs_croma(i: VOut) -> @location(0) vec4<f32> {
    let b = floor(i.pos.xy);
    let v = textureLoad(B, vec2<i32>(i.pos.xy), 0);
    if (u.pr < 0.5 && h2(b + floor(u.tk + h2(b) * 7.0) * vec2<f32>(1.7, 5.3)) > 0.12) { return v; }
    var s = vec3<f32>(0.0);
    for (var y = 0; y < 6; y++) { for (var x = 0; x < 6; x++) { s += tx(A, smp, (b + (vec2<f32>(f32(x), f32(y)) + 0.5) / 6.0) * u.bs / vec2<f32>(u.resx, u.resy)).rgb; } }
    let m = max(s.r, max(s.g, s.b));
    if (m > 0.05) { return vec4<f32>(s / m, 1.0); }
    return select(v, vec4<f32>(0.0), u.pr > 0.5);
}
"#;
/// moto medio di ogni blocco, un pixel per blocco: a sinistra i blocchi normali, a destra i doppi
const SH_MOTO: &str = r#"
struct U { resx: f32, resy: f32, bs: f32, nx: f32 };
@fragment fn fs_moto(i: VOut) -> @location(0) vec4<f32> {
    var b = floor(i.pos.xy);
    var z = u.bs;
    if (b.x >= u.nx) { b.x -= u.nx; z *= 2.0; }
    var s = vec3<f32>(0.0);
    for (var y = 0; y < 5; y++) { for (var x = 0; x < 5; x++) { s += tx(A, smp, (b + (vec2<f32>(f32(x), f32(y)) + 0.5) / 5.0) * z / vec2<f32>(u.resx, u.resy)).rgb; } }
    if (s.z > 0.001) { return vec4<f32>(s.xy / s.z, 0.0, 1.0); }
    return vec4<f32>(0.0);
}
"#;
/// datamosh: i blocchi fermi trascinano il fotogramma prima lungo il moto vero dei testi
const SH_MOSH: &str = r#"
struct U { resx: f32, resy: f32, mosh: f32, moshc: f32, bs: f32, drag: f32, dec: f32, tk: f32, pr: f32, nx: f32, a: f32, b: f32 };
@fragment fn fs_mosh(i: VOut) -> @location(0) vec4<f32> {
    let px = i.pos.xy;
    let doppio = h2(floor(px / u.bs / 2.0) + 5.0) < 0.3;
    let z = u.bs * select(1.0, 2.0, doppio);
    let b = floor(px / z);
    var c = tx(A, smp, i.uv).rgb;
    if (u.pr < 0.5 && h2(b + floor(u.tk + h2(b + 17.0)) * vec2<f32>(3.1, 7.7)) < u.mosh * 0.92) {
        let mv = textureLoad(D, vec2<i32>(b) + vec2<i32>(select(0, i32(u.nx), doppio), 0), 0).xy;
        let q = tx(B, smp, i.uv - mv * u.drag).rgb * u.dec;
        c = max(q - 0.0006, c * (1.0 - 0.8 * u.mosh));
    }
    if (u.moshc > 0.0) {
        let b2 = floor(px / u.bs);
        let k = textureLoad(T, vec2<i32>(b2), 0);
        if (k.a > 0.5 && h2(b2 + 91.0 + floor(u.tk * 0.5 + h2(b2) * 3.0)) < u.moshc * 0.6) {
            c = mix(c, k.rgb * max(c.r, max(c.g, c.b)), 0.9);
        }
    }
    return vec4<f32>(c, 1.0);
}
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
const SH_SHOW: &str = r#"
struct U { bag: f32, nucleo: f32, sat: f32, con: f32, lum: f32, sd: f32, im: f32, iq: f32, filo: f32, colo: f32, freno: f32, resx: f32, resy: f32, a: f32, b: f32, c: f32, fondo: vec4<f32>, fc: vec4<f32> };
@fragment fn fs_show(i: VOut) -> @location(0) vec4<f32> {
    // la pagina ha la y in su
    let uv = vec2<f32>(i.uv.x, 1.0 - i.uv.y);
    var c = tx(A, smp, uv).rgb;
    let w = tx(D, smp, uv).rgb;
    if (u.bag > 0.0) { c += u.bag * (tx(B, smp, uv).rgb * 1.1 + w * 1.3); }
    let fy = min(w.r, min(w.g, w.b)) + 0.22 * max(w.r, max(w.g, w.b));
    c /= 1.0 + u.freno * 9.0 * max(fy - 0.2, 0.0);
    if (u.filo > 0.0) {
        let n = vec2<f32>(u.colo, select(1.0, 6.0, u.colo > 3.0));
        var g = abs(fract(uv * n + 0.5) - 0.5) * vec2<f32>(u.resx, u.resy) / n;
        if (u.colo <= 3.0) { g.y = 9.0; }
        let q = uv * vec2<f32>(u.colo, 6.0);
        let e = step(vec2<f32>(0.5), q) * step(q, vec2<f32>(u.colo - 0.5, 5.5));
        c += u.fc.rgb * u.filo * 0.3 * max(clamp(1.1 - g.x, 0.0, 1.0) * e.x, clamp(1.1 - g.y, 0.0, 1.0) * e.y);
    }
    var m = max(c.r, max(c.g, c.b));
    var k = m;
    if (m >= 0.6) { k = 0.6 + 0.4 * (1.0 - exp(-(m - 0.6) / 0.4)); }
    if (m > 0.0) { c = c / m * k; }
    c = mix(c, vec3<f32>(k), u.nucleo * (1.0 - exp(-max(m - 1.0, 0.0) * 0.5)));
    c = max(c + u.fondo.rgb * (1.0 - k), vec3<f32>(0.0));
    c = max(mix(vec3<f32>(dot(c, vec3<f32>(0.3, 0.59, 0.11))), c, u.sat), vec3<f32>(0.0));
    c = pow(c, vec3<f32>(u.con)) * u.lum;
    c = inverti(c);
    m = max(c.r, max(c.g, c.b));
    if (m > 1.0) { c /= m; }
    return vec4<f32>(c + (h1(dot(i.pos.xy, vec2<f32>(1.37, 113.7)) + u.sd) - 0.5) / 255.0, 1.0);
}
"#;

// passaggi, nell'ordine di `passi`
const TAGLIO: usize = 0;
const CROMA: usize = 1;
const MOTO: usize = 2;
const MOSH: usize = 3;
const SCIA: usize = 4;
const GIU: usize = 5;
const BLUR: usize = 6;
const SHOW: usize = 7;

const OUTF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const F16: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

fn passi() -> Vec<Passo> {
    let p = pagina::passo;
    // il giro di tinta della pagina qui e' gia' nelle lettere
    vec![
        p("fs_taglio", &[SH_TAGLIO], 1, F16), p("fs_croma", &[SH_CROMA], 2, F16), p("fs_moto", &[SH_MOTO], 1, F16), p("fs_mosh", &[SH_MOSH], 4, F16),
        p("fs_scia", &[SH_SCIA], 2, F16), p("fs_giu", &[pagina::SH_GIU], 1, F16), p("fs_blur", &[pagina::SH_BLUR], 1, F16), p("fs_show", &[pagina::COLORE, SH_SHOW], 3, OUTF),
    ]
}

/// disegno delle lettere: senza e con il moto (il secondo bersaglio)
struct Lettere {
    bgl: wgpu::BindGroupLayout,
    smp: wgpu::Sampler,
    p: [wgpu::RenderPipeline; 2],
}
impl Lettere {
    fn new(device: &wgpu::Device) -> Self {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let e = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let tex = |filterable| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lettere"),
            entries: &[
                e(0, vf, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                e(1, wgpu::ShaderStages::VERTEX, tex(false)),
                e(2, wgpu::ShaderStages::FRAGMENT, tex(true)),
                e(3, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("lettere"), source: wgpu::ShaderSource::Wgsl(sorgente_lettere().into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let somma = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let t = Some(wgpu::ColorTargetState { format: F16, blend: Some(wgpu::BlendState { color: somma, alpha: somma }), write_mask: wgpu::ColorWrites::ALL });
        let due = [t.clone(), t];
        let p = [("fs_let", 1), ("fs_let2", 2)].map(|(fs, nt)| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_let"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &due[..nt] }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        }));
        let lin = wgpu::FilterMode::Linear;
        let smp = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: lin, min_filter: lin, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        Self { bgl, smp, p }
    }
}

/// una texture di numeri scritta dalla CPU
fn carica(g: &Ctx, fmt: wgpu::TextureFormat, w: u32, h: u32, bpp: u32, liv: &[&[u8]]) -> wgpu::TextureView {
    let t = g.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("testi"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: liv.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (l, d) in liv.iter().enumerate() {
        let (w, h) = (w >> l, h >> l);
        g.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &t, mip_level: l as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            d,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: None },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
    t.create_view(&Default::default())
}

// texture di disegno: a piena misura, a un quarto, a un sedicesimo
const TS: usize = 0;
const TV: usize = 1;
const TT: usize = 2;
const TM: usize = 3;
const TM1: usize = 4;
const TA: usize = 5;
const TB: usize = 6;
const TK: usize = 7;
const TK1: usize = 8;
const TQ: usize = 9;
const TG: usize = 10;
const TG1: usize = 11;
const TL: usize = 12;
const TL1: usize = 13;
const NT: usize = 14;

#[derive(Clone, Copy)]
struct Vista {
    /// destra, su, indietro: le righe della matrice
    v: [[f32; 3]; 3],
    eye: [f32; 3],
}

struct Ch {
    t: [Option<Tx>; NT],
    dis: (u32, u32),
    out: Tx,
    z: [f32; MAXP],
    tt: f64,
    te: f64,
    t0: (f64, f64),
    vis0: Option<Vista>,
    tc: f64,
    tg: f64,
    tk: f64,
    tm: f64,
    gt: f64,
    oy: f64,
    or: f64,
    tcam: f64,
    fa: f32,
    fda: f32,
    fm: f32,
    /// il datamosh e la scia hanno il fotogramma di prima
    memoria: [bool; 2],
    bs: f32,
    tinte: Tinte,
    seme: u32,
    chiesto: Option<Chiesto>,
    righe: Option<wgpu::TextureView>,
    atl: u64,
    nmie: usize,
    maxmie: usize,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}
impl Ch {
    fn zg(&self, k: &str) -> f32 { self.z[P::ix(k)] }
    fn semina(&mut self, p: &P) {
        self.z = p.v;
        self.tt = self.caso.n() as f64 * 300.0;
        self.te = self.caso.n() as f64 * 200.0;
        self.t0 = (self.tt, self.te);
        self.vis0 = None;
        self.memoria = [false; 2];
        (self.gt, self.oy, self.or) = (0.0, 0.0, 0.0);
    }
    /// camera di adesso, con la scossa dell'audio
    fn camera(&mut self, scossa: f32, zoom: f32) -> Vista {
        let w = self.zg("vaga") as f64;
        let t = self.tcam;
        let y = (self.zg("yaw") as f64 + self.oy + w * 38.0 * (t * 0.23).sin() + w * 14.0 * (t * 0.61 + 1.0).sin()).to_radians();
        let p = (self.zg("pit") as f64 + w * 20.0 * (t * 0.19 + 2.0).sin()).clamp(-89.0, 89.0).to_radians();
        let r = (self.zg("rol") as f64 + self.or + w * 9.0 * (t * 0.13 + 4.0).sin()).to_radians();
        let q = scossa as f64 * 0.05;
        let d = self.zg("dist") as f64 * (1.0 - (zoom as f64 * 0.32).min(0.6));
        let of = [y.sin() * p.cos(), p.sin(), y.cos() * p.cos()];
        let ri = [y.cos(), 0.0, -y.sin()];
        let up = [of[1] * ri[2] - of[2] * ri[1], of[2] * ri[0] - of[0] * ri[2], of[0] * ri[1] - of[1] * ri[0]];
        let (s, c) = r.sin_cos();
        let v = [std::array::from_fn(|i| (ri[i] * c + up[i] * s) as f32), std::array::from_fn(|i| (up[i] * c - ri[i] * s) as f32), of.map(|x| x as f32)];
        Vista { v, eye: std::array::from_fn(|i| (of[i] * d + (self.caso.n() as f64 - 0.5) * q) as f32) }
    }
}

pub struct Gpu {
    kit: Option<(Kit, Lettere)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Lettere)>,
    chans: HashMap<usize, Ch>,
    /// il thread delle lettere nasce col primo canale che le usa
    sarto: Option<(mpsc::Sender<(usize, Chiesto)>, mpsc::Receiver<Fatto>)>,
    atl: HashMap<u64, wgpu::TextureView>,
    ubufs: Vec<wgpu::Buffer>,
    upos: usize,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
    fasce: pagina::Spettro,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader testi".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Lettere::new(&dev))); });
        Self { kit: None, pronto, chans: HashMap::new(), sarto: None, atl: HashMap::new(), ubufs: Vec::new(), upos: 0, spettro: None, fasce: Default::default() }
    }

    /// a ogni frame, prima dei canali
    pub fn begin(&mut self) {
        if self.kit.is_none() { self.kit = self.pronto.try_recv().ok(); }
        if let Some(k) = &mut self.kit { k.0.begin(); }
        self.upos = 0;
    }
    /// aspetta gli shader (prove)
    #[cfg(test)]
    pub fn aspetta(&mut self) { if self.kit.is_none() { self.kit = self.pronto.recv().ok(); } }

    /// testo pronto: righe e atlante sulla GPU
    fn vesti(&mut self, g: &Ctx, x: Fatto) {
        let Some(c) = self.chans.get_mut(&x.ch) else { return };
        c.righe = Some(carica(g, wgpu::TextureFormat::Rgba32Float, lettere::RW as u32, lettere::RH as u32, 16, &[bytemuck::cast_slice(&x.righe)]));
        c.atl = x.atl.id;
        (c.nmie, c.maxmie) = (x.nmie, x.maxmie);
        let l = lettere::LATO as u32;
        self.atl.entry(x.atl.id).or_insert_with(|| carica(g, wgpu::TextureFormat::R8Unorm, l, l, 1, &x.atl.liv.iter().map(|v| &v[..]).collect::<Vec<_>>()));
        // restano gli atlanti in uso
        let usati: Vec<u64> = self.chans.values().map(|c| c.atl).collect();
        self.atl.retain(|k, _| usati.contains(k));
    }

    /// prepara il frame del canale nella sua texture di uscita. `ear`: bassi, medi, alti, kick
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, w: &Testi, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        if self.kit.is_none() { return; }
        let p = &w.p;
        let mut g = Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [1080, 1440, 2160][(p.g("res") as usize).min(2)]);
        if !self.chans.contains_key(&ch) {
            let mut c = Ch {
                t: Default::default(), dis, out: mk(device, dis.0, dis.1, OUTF), z: p.v, tt: 0.0, te: 0.0, t0: (0.0, 0.0), vis0: None,
                tc: 0.0, tg: 0.0, tk: 0.0, tm: 0.0, gt: 0.0, oy: 0.0, or: 0.0, tcam: 0.0, fa: p.g("forma"), fda: p.g("forma"), fm: 1.0, memoria: [false; 2], bs: 0.0,
                tinte: Tinte::new(p), seme: 0, chiesto: None, righe: None, atl: 0, nmie: 0, maxmie: 1, last: t, seq: p.seq, cmd: p.cmd,
                caso: Caso::new(0x9E37_79B9 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            };
            c.tc = c.caso.n() as f64 * 50.0;
            c.tcam = c.caso.n() as f64 * 90.0;
            c.semina(p);
            self.chans.insert(ch, c);
        }
        let c = self.chans.get_mut(&ch).unwrap();
        if c.dis != dis {
            c.dis = dis;
            c.t = Default::default();
            c.memoria = [false; 2];
            c.out = mk(device, dis.0, dis.1, OUTF);
        }
        if c.seq != p.seq { c.seq = p.seq; c.semina(p); }
        if c.cmd != p.cmd {
            if c.cmd[0] != p.cmd[0] { c.seme = (c.caso.n() * 900.0) as u32; }
            if c.cmd[1] != p.cmd[1] { c.memoria[0] = false; }
            // taglio di camera: la vista ci va di colpo
            if c.cmd[2] != p.cmd[2] {
                for k in ["yaw", "pit", "rol", "dist", "fuoco"] { let i = P::ix(k); c.z[i] = p.v[i]; }
                (c.oy, c.or) = (0.0, 0.0);
            }
            c.cmd = p.cmd;
        }
        // il testo: si chiede quando cambia, si mette quando e' pronto
        let q = Chiesto { font: p.g("font") as usize, file: w.file.clone(), voc: p.g("voc") as usize, seme: c.seme, frasi: w.frasi.clone(), parole: w.parole.clone() };
        if c.chiesto.as_ref() != Some(&q) {
            let s = self.sarto.get_or_insert_with(lettere::avvia);
            let _ = s.0.send((ch, q.clone()));
            c.chiesto = Some(q);
        }
        let pronti: Vec<Fatto> = self.sarto.iter().flat_map(|s| s.1.try_iter()).collect();
        for x in pronti {
            // uno arrivato tardi non copre il testo chiesto dopo
            if self.chans.get(&x.ch).is_some_and(|c| c.chiesto.as_ref() == Some(&x.chiesto)) { self.vesti(&g, x); }
        }

        let c = self.chans.get_mut(&ch).unwrap();
        let m = p.mods(ear);
        let mm = |k: &str| m[ti(k)];
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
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
        let sv = s * p.g("speed");
        let d = sv as f64;
        c.t0 = (c.tt, c.te);
        c.tt += (c.zg("vel") * (1.0 + mm("vel") * 2.5) * sv) as f64;
        c.te += (c.zg("evo") * sv * (1.0 + mm("vel") * 0.8)) as f64;
        c.tc += c.zg("camb") as f64 * 0.12 * d;
        c.tg += d;
        c.tk += c.zg("tagv") as f64 * d;
        c.tm += c.zg("moshr") as f64 * d;
        // orbita e rollio automatici: spenti, tornano piano al centro
        let torna = (-d * 1.5).exp();
        let centro = |x: f64| (x + 180.0).rem_euclid(360.0) - 180.0;
        c.gt = if p.g("giro") > 0.0 { (c.gt + p.g("giro") as f64 * d) % 360.0 } else { c.gt * (-d * 3.0).exp() };
        c.oy += (c.zg("orb") + mm("rot") * 90.0) as f64 * d;
        c.or += c.zg("gir") as f64 * d;
        c.oy = if p.g("orb") == 0.0 { centro(c.oy) * torna } else { c.oy % 360.0 };
        c.or = if p.g("gir") == 0.0 { centro(c.or) * torna } else { c.or % 360.0 };
        c.tcam += d;

        let (spe, sp) = self.fasce.fasce(&self.spettro, mm("spe"));
        let Some(atl) = self.atl.get(&c.atl).filter(|_| c.righe.is_some()) else { return };
        if self.upos >= self.ubufs.len() {
            self.ubufs.push(device.create_buffer(&wgpu::BufferDescriptor { label: Some("testi"), size: (NU * 4) as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        let ub = &self.ubufs[self.upos];
        self.upos += 1;
        let (kit, let_) = self.kit.as_mut().unwrap();
        Self::disegna(kit, let_, &mut g, c, p, &m, spe, &sp, s, atl, ub);
    }

    #[allow(clippy::too_many_arguments)]
    fn disegna(kit: &mut Kit, le: &Lettere, g: &mut Ctx, c: &mut Ch, p: &P, m: &[f32; MAXT], spe: f32, sp: &[f32; 64], s: f32, atl: &wgpu::TextureView, ub: &wgpu::Buffer) {
        let mm = |k: &str| m[ti(k)];
        let (w, h) = c.dis;
        let res = [w as f32, h as f32];
        let asp = res[0] / res[1];
        let vis = c.camera(mm("scossa"), mm("zoom"));
        let vis0 = c.vis0.replace(vis).unwrap_or(vis);
        let z = |k: &str| c.z[P::ix(k)];
        let col = c.tinte.mix((p.g("mix") + mm("mix")).min(1.0));

        let mo = if p.g("onm") > 0.5 { (z("mosh") + mm("mosh") * 0.7).min(1.0) } else { 0.0 };
        let moc = if p.g("onm") > 0.5 { z("moshc") } else { 0.0 };
        let mosh = mo > 0.005 || moc > 0.005;

        // --- lettere ---
        let nr = p.g("n");
        let nc = p.g("car").max(if c.nmie > 0 && p.g("mie") > 0.0 { c.maxmie as f32 } else { 1.0 });
        let fm = c.fm;
        let due = |t: f64| { let a = (t / 64.0).floor() * 64.0; [a as f32, (t - a) as f32] };
        // l'istante di prima sta nello stesso pezzo di 64 secondi, cosi' il moto e' giusto
        let ta = due(c.tt);
        let t0 = [ta[0], (c.t0.0 - ta[0] as f64) as f32];
        let val = |k: &str| -> f32 {
            match k {
                "n" => nr,
                "nc" => nc,
                "NM" => c.nmie as f32,
                "seme" => c.seme as f32,
                "g0" => c.fda,
                "g1" => c.fa,
                "mo" => fm * fm * (3.0 - 2.0 * fm),
                "Ta" => ta[0],
                "Tb" => ta[1],
                "T0a" => t0[0],
                "T0b" => t0[1],
                "Te" => c.te as f32,
                "Te0" => c.t0.1 as f32,
                "Tc" => c.tc as f32,
                "Tg" => c.tg as f32,
                "F" => (asp * 0.8).min(1.0) / (z("fov").to_radians() / 2.0).tan(),
                "asp" => asp,
                "hh" => 2.6 * 25f32.to_radians().tan() / (asp * 0.8).min(1.0),
                "dz" => z("dist"),
                "spe" => spe,
                "miek" => mm("mie"),
                "tin" => (p.g("tinta") + mm("tinta") * 120.0).to_radians(),
                "gt" => c.gt.to_radians() as f32,
                "nch" => lettere::nbase() as f32,
                "onda" => z("onda") + mm("onda") * 0.8,
                "corpo" => z("corpo") * (1.0 + mm("corpo") * 0.55),
                "trk" => z("trk") * (1.0 + mm("trk") * 0.7),
                "barr" => (z("barr") + mm("barr") * 0.5).min(1.0),
                "evid" => (z("evid") + mm("evid") * 0.25).min(0.6),
                "glit" => (z("glit") + mm("glit") * 0.4 + if fm < 1.0 { (std::f32::consts::PI * fm).sin() * 0.6 } else { 0.0 }).min(1.0),
                "inte" => z("inte") * (1.0 + mm("inte") * 1.2) * 1.05,
                "peso" => z("peso") + mm("peso") * 0.8,
                "cont" => (z("cont") + mm("cont")).min(1.0),
                "dett" => if mosh { 1.0 } else { 0.0 },
                k => z(k),
            }
        };
        let mut u: Vec<f32> = CAMPI.iter().map(|k| val(k)).collect();
        u.resize(CAMPI.len().next_multiple_of(4), 0.0);
        for v in [vis, vis0] {
            for r in v.v.iter().chain([&v.eye]) { u.extend_from_slice(&[r[0], r[1], r[2], 0.0]); }
        }
        u.extend_from_slice(&col[..NCOL * 4]);
        u.extend_from_slice(sp);
        debug_assert_eq!(u.len(), NU);
        g.queue.write_buffer(ub, 0, bytemuck::cast_slice(&u));

        // le texture nascono quando servono
        let dev = g.device;
        let bs = (p.g("moshb") * w.min(h) as f32 / 1080.0).round().max(4.0);
        // blocchi del datamosh per riga e per colonna
        let (bx, by) = ((res[0] / bs).ceil() as u32 + 1, (res[1] / bs).ceil() as u32 + 1);
        if c.bs != bs {
            for i in [TK, TK1, TQ] { c.t[i] = None; }
            c.memoria[0] &= c.bs == 0.0;
            c.bs = bs;
        }
        let mut tex = std::mem::take(&mut c.t);
        let mut di = |i: usize| -> (wgpu::TextureView, f32, f32) {
            let (tw, th) = match i {
                TK | TK1 => (bx, by),
                TQ => (bx * 2, by),
                TG | TG1 => (w.div_ceil(4), h.div_ceil(4)),
                TL | TL1 => (w.div_ceil(16), h.div_ceil(16)),
                _ => (w, h),
            };
            let x = tex[i].get_or_insert_with(|| mk(dev, tw.max(4), th.max(4), F16));
            (x.view.clone(), x.w as f32, x.h as f32)
        };
        let ts = di(TS);
        let mut src = ts.0.clone();
        {
            let tv = mosh.then(|| di(TV).0);
            let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &le.bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(c.righe.as_ref().unwrap()) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(atl) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&le.smp) },
                ],
            });
            let at = |view| Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } });
            let mut a = vec![at(&ts.0)];
            if let Some(v) = &tv { a.push(at(v)); }
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("lettere"), color_attachments: &a, ..Default::default() });
            r.set_pipeline(&le.p[mosh as usize]);
            r.set_bind_group(0, &bg, &[]);
            r.draw(0..4, 0..(nr * nc) as u32);
        }

        // --- tagli ---
        let on = |x: f32| if x > 0.005 { x } else { 0.0 };
        let (tag, spec) = (on((z("tag") + mm("tag") * 0.6).min(1.0)), on((z("spec") + mm("spec") * 0.7).min(1.0)));
        if tag > 0.0 || spec > 0.0 {
            let d = di(TT).0;
            kit.pass(g, TAGLIO, &d, &[&src], &[p.g("tagm"), tag, p.g("tagn"), c.tk as f32, spec, z("specz"), asp, 0.0]);
            src = d;
        }
        // --- datamosh ---
        let mut giri = [false; 2];
        if mosh {
            let (m0, m1, k0, k1, q) = (di(TM).0, di(TM1).0, di(TK).0, di(TK1).0, di(TQ).0);
            let pr = if c.memoria[0] { 0.0 } else { 1.0 };
            kit.pass(g, CROMA, &k1, &[&src, &k0], &[res[0], res[1], bs, (c.tm * 1.3) as f32, pr, 0.0, 0.0, 0.0]);
            kit.pass(g, MOTO, &q, &[&di(TV).0], &[res[0], res[1], bs, bx as f32]);
            kit.pass(g, MOSH, &m1, &[&src, &m0, &q, &k1], &[res[0], res[1], mo, moc, bs, z("moshv"), z("moshd").powf(s * 60.0), c.tm as f32, pr, bx as f32, 0.0, 0.0]);
            giri[0] = true;
            src = m1;
        }
        // --- scia ---
        let sc = (z("scia") + mm("scia") * 0.6).min(0.985);
        if sc > 0.01 {
            let k = s * 60.0;
            let (a, b) = (di(TA).0, di(TB).0);
            kit.pass(g, SCIA, &b, &[&src, &a], &[if c.memoria[1] { sc.powf(k) } else { 0.0 }, z("sciaz").powf(k), z("sciar").to_radians() * k, asp]);
            giri[1] = true;
            src = b;
        }
        // --- bagliore e freno ---
        let bag = z("bag") + mm("bag");
        let mut lu = [src.clone(), src.clone()];
        if bag > 0.01 || z("freno") > 0.01 {
            let (a, b, l, l1) = (di(TG), di(TG1), di(TL), di(TL1));
            kit.pass(g, GIU, &a.0, &[&src], &[1.0 / res[0], 1.0 / res[1], 0.0, 0.0]);
            kit.pass(g, BLUR, &b.0, &[&a.0], &[1.0 / a.1, 0.0, 0.0, 0.0]);
            kit.pass(g, BLUR, &a.0, &[&b.0], &[0.0, 1.0 / a.2, 0.0, 0.0]);
            kit.pass(g, GIU, &l.0, &[&a.0], &[1.0 / a.1, 1.0 / a.2, 0.0, 0.0]);
            kit.pass(g, BLUR, &l1.0, &[&l.0], &[1.0 / l.1, 0.0, 0.0, 0.0]);
            kit.pass(g, BLUR, &l.0, &[&l1.0], &[0.0, 1.0 / l.2, 0.0, 0.0]);
            lu = [a.0, l.0];
        }
        let (im, iq) = p.inversione(mm("inv"));
        let sd = c.caso.n() * 99.0;
        let z = |k: &str| c.z[P::ix(k)];
        let mut u = vec![
            if bag > 0.01 { bag } else { 0.0 }, z("nucleo"), z("sat"), z("contr"), z("lum"), sd, im, iq,
            z("filo"), p.g("colo"), if z("freno") > 0.01 { z("freno") } else { 0.0 }, res[0], res[1], 0.0, 0.0, 0.0,
        ];
        u.extend_from_slice(&col[20..24]);
        u.extend_from_slice(&col[..4]);
        kit.pass(g, SHOW, &c.out.view, &[&src, &lu[0], &lu[1]], &u);
        if giri[0] { tex.swap(TM, TM1); tex.swap(TK, TK1); }
        if giri[1] { tex.swap(TA, TB); }
        c.memoria = giri;
        c.t = tex;
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parametri_testi_e_comandi() {
        let mut p = Testi::default();
        assert_eq!((p.p.g("n"), p.p.g("moshd"), p.p.g("res")), (170.0, 0.985, 1.0));
        p.apply(&json!({ "forma": 12, "vel": -9, "col": ["#ff0000", "x", "#010203", "#000000", "#000000", "#0000ff"], "frasi": "uno\ndue", "nuovi": true, "pulisci": true }));
        assert_eq!((p.p.g("forma"), p.p.g("vel"), p.p.cmd, &*p.frasi), (8.0, -4.0, [1, 1, 0, 0], "uno\ndue"));
        // sei colori, anche nello stato; lo stato torna uguale da un set salvato
        let j = p.json();
        assert_eq!((j["col"].as_array().unwrap().len(), j["col"][5].as_str(), j["col"][1].as_str()), (6, Some("#0000ff"), Some("#a868ff")));
        let mut q = Testi::default();
        q.apply(&j);
        assert_eq!((q.p.v, q.p.col, &q.frasi, &q.parole), (p.p.v, p.p.col, &p.frasi, &p.parole));
        // "reset" non tocca i testi dell'utente
        p.apply(&json!("reset"));
        assert_eq!((p.p.v, &*p.frasi), (P::default().v, "uno\ndue"));
        p.apply(&json!({ "frasi": "à".repeat(20000) }));
        assert_eq!(p.frasi.chars().count(), 16000);
        assert_eq!(TARGETS[SPE], "spe");
    }

    #[test]
    fn shader_validi() {
        for (n, s) in passi().into_iter().map(|p| (p.fs, p.src)).chain([("lettere", sorgente_lettere())]) {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
        // ogni numero dello shader o e' calcolato o e' un cursore
        let calcolati = ["nc", "NM", "seme", "g0", "g1", "mo", "Ta", "Tb", "T0a", "T0b", "Te", "Te0", "Tc", "Tg", "F", "asp", "hh", "dz", "spe", "miek", "tin", "gt", "nch", "dett"];
        for k in CAMPI { assert!(calcolati.contains(&k) || PARAMS.iter().any(|p| p.0 == k), "{k}"); }
    }
}

/// misure e foto sulla scheda vera, senza finestra: `cargo test --release misura_testi -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use super::*;
    use std::time::Instant;

    fn giro(g: &mut Gpu, dev: &wgpu::Device, q: &wgpu::Queue, p: &Testi, t: f32, res: (u32, u32)) {
        g.begin();
        let mut enc = dev.create_command_encoder(&Default::default());
        g.frame(dev, q, &mut enc, 0, p, &[0.0; 4], t, res);
        q.submit([enc.finish()]);
    }
    /// il testo subito, senza il thread
    fn vesti(g: &mut Gpu, dev: &wgpu::Device, q: &wgpu::Queue, s: &mut lettere::Sarto, seme: u32) {
        let c = g.chans.get_mut(&0).unwrap();
        c.seme = seme;
        let mut k = c.chiesto.clone().unwrap();
        k.seme = seme;
        c.chiesto = Some(k.clone());
        let mut enc = dev.create_command_encoder(&Default::default());
        g.vesti(&Ctx { device: dev, queue: q, enc: &mut enc }, s.fai(0, k));
    }
    fn banco() -> (wgpu::Device, wgpu::Queue, Gpu, lettere::Sarto) {
        let (dev, q) = crate::tessuto::misure::device();
        let t0 = Instant::now();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        eprintln!("shader pronti in {} ms", t0.elapsed().as_millis());
        let (a, (_, b)) = (mpsc::channel().0, mpsc::channel());
        g.sarto = Some((a, b));
        (dev, q, g, Default::default())
    }

    #[test]
    #[ignore]
    fn misura_testi() {
        let (dev, q, mut g, mut s) = banco();
        let casi = std::env::var("TESTI_MISURE").ok().and_then(|x| serde_json::from_str::<Value>(&x).ok()).unwrap_or_else(|| {
            serde_json::from_str(&std::fs::read_to_string("../scratch/testi/misure.json").unwrap()).unwrap()
        });
        for (name, v) in casi.as_object().unwrap() {
            let mut p = Testi::default();
            p.apply(v);
            g.chans.clear();
            giro(&mut g, &dev, &q, &p, 1.0, (3840, 2160));
            let t0 = Instant::now();
            vesti(&mut g, &dev, &q, &mut s, 0);
            let ta = t0.elapsed().as_millis();
            let mut t = 1.0f32;
            let mut serie = |n: u32| {
                let t0 = Instant::now();
                for _ in 0..n { giro(&mut g, &dev, &q, &p, t, (3840, 2160)); t += 1.0 / 60.0; }
                dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                t0.elapsed().as_secs_f64() * 1000.0 / n as f64
            };
            serie(20);
            let best = (0..3).map(|_| serie(30)).fold(f64::MAX, f64::min);
            eprintln!("testi {name:22} 3840x2160  {best:6.2} ms  (testo e atlante {ta} ms)");
        }
    }

    /// foto grezze RGBA in TESTI_FOTO dai casi di casi.json, con le righe di testo scritte dalla
    /// pagina (<nome>.righe) e gli stessi numeri: si confrontano con la pagina
    #[test]
    #[ignore]
    fn foto_testi() {
        let dir = std::path::PathBuf::from(std::env::var("TESTI_FOTO").unwrap());
        let casi: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("casi.json")).unwrap()).unwrap();
        let (dev, q, mut g, mut s) = banco();
        let (w, h) = (1280u32, 720u32);
        for (name, v) in casi.as_object().unwrap() {
            let mut p = Testi::default();
            p.apply(v);
            g.chans.clear();
            giro(&mut g, &dev, &q, &p, 0.0, (w, h));
            s.righe = serde_json::from_str(&std::fs::read_to_string(dir.join(format!("{name}.righe"))).unwrap()).unwrap();
            vesti(&mut g, &dev, &q, &mut s, 7);
            let c = g.chans.get_mut(&0).unwrap();
            (c.tt, c.te, c.tc, c.tg, c.tk, c.tm, c.tcam) = (125.0, 50.0, 12.3, 5.0, 3.0, 2.0, 22.5);
            (c.vis0, c.memoria, c.t) = (None, [false; 2], Default::default());
            let nf: u32 = std::env::var("TESTI_N").ok().and_then(|x| x.parse().ok()).unwrap_or(40);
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
