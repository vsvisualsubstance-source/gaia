//! Tessuto Griglie (29/12/2026, Regia web v66): sette griglie di celle che scattano a tempo. Ogni cella ha un
//! bersaglio sulla griglia e i suoi bordi lo inseguono a velocita' diverse; ogni colore e' una maschera, e dove due
//! colori si toccano il risultato e' gia' scelto, quindi non si arriva mai al bianco. La coda e' in `trio.rs`.

use crate::catena::OUTF;
use crate::pagina::{Ctx, Def, Kit, Pag, Par, Tx, mk, passo};
use crate::trio::{self, at, buf, noi, hh, ub, Coda, Comune, Dado, PASSI, SU};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }
pub const PARAMS: [Par; 73] = [
    // Griglia
    n("fan", 0.0, 0.0, 6.0), f("quan", 1.0, 0.3, 3.0), f("cel", 1.0, 0.35, 3.0), n("kol", 3.0, 1.0, 10.0), f("vari", 0.5, 0.0, 1.0), f("den", 0.85, 0.05, 1.0), n("vers", 3.0, 0.0, 3.0), f("seg", 0.0, 0.0, 0.8), f("gro", 1.0, 0.1, 2.0),
    // Segno
    n("riem", 0.0, 0.0, 5.0), f("th", 3.0, 0.5, 14.0), f("mor", 1.0, 0.0, 30.0),
    // Ritmo
    n("scat", 1.0, 0.0, 2.0), n("bat", 104.0, 30.0, 180.0), f("qua2", 0.4, 0.05, 1.0), f("vel", 11.0, 1.0, 40.0), f("rit", 0.7, 0.0, 1.0), f("bri", 0.5, 0.0, 3.0), n("acc", 8.0, 0.0, 16.0), n("snr", 4.0, 0.0, 4.0),
    // Movimento e regia
    f("sx", 0.0, -1.0, 1.0), f("sy", 0.0, -1.0, 1.0), f("gvel", 0.0, -60.0, 60.0), f("nsca", 1.0, 0.3, 4.0), f("vnoi", 1.0, 0.0, 4.0), n("camb", 0.0, 0.0, 120.0), n("regia", 1.0, 0.0, 1.0), f("dis3", 0.8, 0.0, 4.0),
    // Scia
    f("sci", 0.25, 0.0, 1.0), f("sdx", 0.0, -1.0, 1.0), f("sdy", 0.0, -1.0, 1.0), f("szo", 0.0, -1.0, 1.0),
    // Inquadratura
    f("zoom", 1.0, 0.5, 5.0), f("avv", 0.0, 0.0, 2.0), n("rol", 0.0, -180.0, 180.0), f("cx", 0.0, -1.0, 1.0), f("cy", 0.0, -1.0, 1.0), n("spec", 0.0, 0.0, 6.0), f("asse", 0.0, -1.0, 1.0), n("ruo", 0.0, -180.0, 180.0),
    // Blur
    f("dof", 0.0, 0.0, 2.0),
    // Mosh
    f("mcon", 0.0, 0.0, 1.0), f("mdur", 1.0, 0.2, 8.0), n("mblo", 24.0, 4.0, 80.0), f("mvel", 1.2, 0.0, 4.0),
    // Immagine
    f("lumi", 1.0, 0.2, 2.0), f("con", 1.0, 0.6, 2.5), f("lim", 0.3, 0.0, 1.0), f("abe", 0.0, 0.0, 12.0), f("bag", 0.1, 0.0, 1.5), f("gra", 0.0, 0.0, 1.0), f("vig", 0.0, 0.0, 1.0),
    // Colore
    n("lays", 2.0, 0.0, 2.0), n("sov", 0.0, 0.0, 3.0), n("inv", 0.0, 0.0, 1.0), n("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 90.0),
    // Palette
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0),
    f("vrate", 1.0, 0.05, 4.0),
    // spunte
    n("sblur", 1.0, 0.0, 1.0), n("smosh", 1.0, 0.0, 1.0), n("srot", 1.0, 0.0, 1.0), n("orto", 0.0, 0.0, 1.0),
    // audio
    n("dbass", 1.0, 0.0, 20.0), f("abass", 0.0, 0.0, 1.0), n("dmid", 2.0, 0.0, 20.0), f("amid", 0.0, 0.0, 1.0), n("dhigh", 4.0, 0.0, 20.0), f("ahigh", 0.0, 0.0, 1.0), n("dkick", 10.0, 0.0, 20.0), f("akick", 0.0, 0.0, 1.0),
    // res
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 21] = ["", "gro", "spet", "den", "bri", "th", "seg", "lumi", "sci", "szo", "zoom", "rol", "scorri", "scossa", "dof", "mcon", "abe", "bag", "tinta", "mix", "inv"];
/// cursori che rifanno la griglia
const STRUT: [&str; 7] = ["fan", "quan", "cel", "kol", "vari", "vers", "lays"];
const TRALICCI: usize = 5;
const TRAMA: usize = 6;
const FANTASIE: usize = 7;
const CAP: usize = 15000;
/// mattonelle della ripetizione: al massimo 13 x 13
const MATT: usize = 169;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    const COL_A: &'static [&'static str] = &["#000000", "#ff4a0a", "#1a34ff", "#00a878", "#ffc400"];
    const COL_B: &'static [&'static str] = &["#000000", "#e0106a", "#00a0c8", "#5a1cff", "#ff8a1f"];
    const CMD: &'static [&'static str] = &["scatto", "accento"];
}
pub type Griglie = Pag<D>;

/// celle: rettangoli, triangoli e linee, ognuno sul canale del suo livello (tre colori e l'accento)
const SH_CELLE: &str = r#"
struct U { v: vec4<f32>, x: vec4<f32>, o: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) l: vec2<f32>, @location(1) @interpolate(flat) s: vec2<f32>, @location(2) @interpolate(flat) i: vec4<f32> };
@vertex fn vs(@builtin(vertex_index) vi: u32, @location(0) r: vec4<f32>, @location(1) i: vec4<f32>, @location(2) w: f32) -> VO {
    let k = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let pd = u.x.y + 1.5;
    var o: VO;
    var p: vec2<f32>;
    if (i.y < 5.5) {
        p = mix(r.xy - pd / u.x.x, r.zw + pd / u.x.x, k);
        o.l = (p - r.xy) * u.x.x;
        o.s = (r.zw - r.xy) * u.x.x;
    } else {
        var d = r.zw - r.xy;
        let l = max(length(d), 1e-5);
        let h = u.x.z * w * 0.5 / u.x.x;
        d /= l;
        let q = mix(vec2<f32>(-h - pd / u.x.x), vec2<f32>(l + h, h) + pd / u.x.x, k);
        p = r.xy + d * q.x + vec2<f32>(-d.y, d.x) * q.y;
        o.l = (q + h) * u.x.x;
        o.s = vec2<f32>(l + 2.0 * h, 2.0 * h) * u.x.x;
    }
    o.i = i;
    p += u.o.xy;
    p = mat2x2<f32>(u.v.z, u.v.w, -u.v.w, u.v.z) * p * u.v.y + u.o.zw;
    o.pos = vec4<f32>(p.x / u.v.x, p.y, 0.0, 1.0);
    if (i.z < 0.004) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    return o;
}
fn C(v: VO, n: f32) -> f32 {
    let m = u.x.y;
    let a = clamp((v.l - n) / m + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) + clamp((v.s - n - v.l) / m + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) - 1.0;
    var c = max(a.x, 0.0) * max(a.y, 0.0);
    let t = i32(v.i.y + 0.5);
    if (t > 0 && t < 5) {
        let s = max(v.s, vec2<f32>(0.01));
        let q = v.l / s;
        var d = q.y - q.x;
        if (t == 1) { d = 1.0 - q.x - q.y; } else if (t == 2) { d = q.x + q.y - 1.0; } else if (t == 3) { d = q.x - q.y; }
        d /= length(1.0 / s);
        c *= clamp((d - n) / m + 0.5, 0.0, 1.0);
    }
    return c;
}
fn R(x: f32) -> f32 { let w = u.x.w; return clamp((abs(fract(x / w) - 0.5) * w - w * 0.25) / max(1.0, u.x.y * 0.5) + 0.5, 0.0, 1.0); }
@fragment fn fs(v: VO) -> @location(0) vec4<f32> {
    var c = C(v, 0.0);
    let s = i32(v.i.w + 0.5);
    if (s == 1) { c = max(0.0, c - C(v, min(u.x.z, min(v.s.x, v.s.y) * 0.5))); }
    else if (s == 2) { c *= R(v.l.x + v.l.y); }
    else if (s == 3) { c *= R(v.l.y); }
    else if (s == 4) { let w = u.x.w; c *= clamp(w * 0.33 - length((fract(v.l / w) - 0.5) * w) + 0.5, 0.0, 1.0); }
    c *= v.i.z;
    let l = i32(v.i.x + 0.5);
    return vec4<f32>(select(0.0, c, l == 0), select(0.0, c, l == 1), select(0.0, c, l == 2), select(0.0, c, l == 3));
}
"#;
/// scia: ogni livello si spegne per conto suo
const SH_TR: &str = r#"
struct U { t: f32, x: f32, y: f32, z: f32 };
@fragment fn fs_tr(i: VOut) -> @location(0) vec4<f32> {
    let p = (i.uv - 0.5) * (1.0 - u.z) + 0.5 - vec2<f32>(u.x, -u.y);
    var q = tx(B, smp, p) * u.t - 0.006;
    if (p.x < 0.0 || p.y < 0.0 || p.x > 1.0 || p.y > 1.0) { q = vec4<f32>(0.0); }
    return max(tx(A, smp, i.uv), q);
}
"#;
/// da quattro maschere a colori: le otto combinazioni arrivano gia' scelte
const SH_CL: &str = r#"
struct U { k: array<vec4<f32>, 8>, a: vec4<f32> };
@fragment fn fs_cl(i: VOut) -> @location(0) vec4<f32> {
    let m = tx(A, smp, i.uv);
    var c = vec3<f32>(0.0);
    for (var k = 0; k < 8; k++) {
        let w = select(1.0 - m.r, m.r, (k & 1) == 1) * select(1.0 - m.g, m.g, (k & 2) == 2) * select(1.0 - m.b, m.b, (k & 4) == 4);
        c += u.k[k].rgb * w;
    }
    return vec4<f32>(mix(c, u.a.rgb, m.a), 1.0);
}
"#;
const TR: usize = PASSI;
const CL: usize = PASSI + 1;

/// com'e' fatta la griglia: i cursori che servono a chi genera
struct Fo { fan: usize, a: f32, quan: f32, cel: f32, kol: usize, vari: f32, vers: usize, riem: usize, nsca: f32, orto: bool }
impl Fo {
    fn stile(&self, r: &mut Dado) -> u8 { match self.riem { 0 => 0, 1 => 1, 2 => r.un(&[0, 0, 1, 2, 3]), x => x as u8 - 1 } }
}

#[derive(Clone, Copy, Default)]
struct Cella { x: [f32; 4], m: [f32; 4], kr: [f32; 4], va: f32, vt: f32, li: u8, ty: u8, st: u8, ax: u8, ha: f32, we: f32, me: [f32; 4] }

struct Mondo {
    n: Vec<Cella>,
    r: Dado,
    seme: u32,
    orz: bool,
    perm: usize,
    turno: usize,
    fig: usize,
    tn: f64,
    albero: Vec<[f32; 4]>,
    nx: Vec<f32>,
    ny: usize,
    /// trama: giro e passo, con l'inseguimento
    ang: [f32; 2],
    ph: [f32; 2],
    giro: f32,
    sc: [f32; 2],
    /// orto: 0..1, le diagonali si raddrizzano
    ko: f32,
    riem: usize,
    asp: f32,
    te: f32,
    d: Vec<[f32; 9]>,
}

impl Mondo {
    fn new(seme: u32) -> Self {
        Self { n: vec![], r: Dado(seme ^ 0x9E37_79B9), seme, orz: false, perm: 0, turno: 0, fig: 0, tn: 0.0, albero: vec![], nx: vec![], ny: 0, ang: [0.0; 2], ph: [0.0; 2], giro: 0.0, sc: [0.0; 2], ko: 0.0, riem: 9, asp: 0.0, te: 9.0, d: vec![] }
    }
    /// quello che le celle hanno in comune: l'albero del mosaico, i nodi dei tralicci, la figura della trama
    fn prepara(&mut self, f: &Fo) {
        let (a, r) = (f.a, &mut self.r);
        match f.fan {
            3 => {
                let gy = ((26.0 / f.cel).round() as usize).max(4);
                let gx = ((gy as f32 * a).round() as usize).max(4);
                let lim = ((330.0 * f.quan / f.cel).round() as usize).min(3800);
                let (mut fatti, mut q) = (vec![], vec![[0, 0, gx, gy]]);
                while !q.is_empty() && fatti.len() + q.len() < lim {
                    let i = if r.n() < 0.72 { (1..q.len()).fold(0, |m, k| if q[k][2] * q[k][3] > q[m][2] * q[m][3] { k } else { m }) } else { r.i(q.len()) };
                    let [x, y, w, h] = q.remove(i);
                    if w * h <= 2 || (w * 4 < gx && h * 3 < gy && r.n() < 0.16 * f.vari) { fatti.push([x, y, w, h]); continue; }
                    let v = w >= 2 && (h < 2 || r.n() < w as f32 / (w + h) as f32 * 0.7 + if self.orz { 0.3 } else { 0.0 });
                    let s = 1 + r.i(if v { w } else { h } - 1);
                    if v { q.push([x, y, s, h]); q.push([x + s, y, w - s, h]); } else { q.push([x, y, w, s]); q.push([x, y + s, w, h - s]); }
                }
                fatti.extend(q);
                let (ux, uy) = (2.0 * a / gx as f32, 2.0 / gy as f32);
                self.albero = fatti.iter().map(|q| q.map(|z| z as f32)).map(|[x, y, w, h]| [-a + x * ux, -1.0 + y * uy, -a + (x + w) * ux, -1.0 + (y + h) * uy]).collect();
                self.albero.sort_by(|p, q| (p[1], p[0]).partial_cmp(&(q[1], q[0])).unwrap());
            }
            TRALICCI => {
                let g = (14.0 * a).round() as usize;
                self.nx = vec![-a, a];
                for _ in 0..f.kol * 2 + 1 { self.nx.push(-a + (1 + r.i(g - 1)) as f32 * 2.0 * a / g as f32); }
                self.nx.sort_by(|p, q| p.total_cmp(q));
                self.ny = ((8.0 / f.cel).round() as usize).max(2);
            }
            TRAMA => self.fig = r.i(6),
            _ => {}
        }
    }
    fn quante(&self, f: &Fo) -> usize {
        let q = f.quan;
        (match f.fan {
            0 => ((13 + 9 * f.kol) as f32 * q / f.cel.sqrt()).round() as usize,
            1 => ((9.0 * q / f.cel).round() as usize).max(8),
            2 => ((1500.0 * q / f.cel).round() as usize).min(9000),
            3 => self.albero.len(),
            4 => (46.0 * q / f.cel).round() as usize,
            TRALICCI => self.nx.len() + self.ny + 1 + (30.0 * q).round() as usize,
            _ => 0,
        }).min(CAP)
    }
    /// un'asta dei tralicci fra i suoi nodi
    fn lega(&self, me: [f32; 4]) -> [f32; 4] {
        let x = |k: f32| { let a = k.floor() as usize; self.nx[a] + if k > a as f32 { (self.nx[a + 1] - self.nx[a]) * (k - a as f32) } else { 0.0 } };
        let y = |r: f32| -1.0 + r * 2.0 / self.ny as f32;
        [x(me[0]), y(me[1]), x(me[2]), y(me[3])]
    }
    /// dove va la cella `i`
    fn mira(&mut self, f: &Fo, i: usize, tutto: bool) {
        let a = f.a;
        let mut c = self.n[i];
        let r = &mut self.r;
        match f.fan {
            0 => {
                let kk = f.kol;
                let k = if r.n() < 0.1 { r.i(kk) } else { i % kk };
                let o = if f.vers == 2 { k & 1 == 1 } else { self.orz };
                let nr = (if o { a } else { 1.0 } * 40.0 / f.cel).round().max(6.0);
                let l = [0, 0, 1, 0, 1, 2][i % 6];
                c.li = l;
                let mut t = if r.n() < if l == 1 { 0.5 } else { 0.2 } { 1.0 + (r.n() * (1.0 + nr * 0.42 * f.vari)).floor() } else { 1.0 };
                if r.n() < 0.12 { t = 0.12; }
                let q = (r.n() * (nr - t + 1.0).max(1.0)).floor();
                let la = if o { 1.0 } else { a };
                let w = 2.0 * la / kk as f32;
                let c0 = -la + k as f32 * w;
                let c1 = la.min(c0 + w * if r.n() < 0.12 { 2.0 } else { 1.0 });
                let lb = if o { a } else { 1.0 };
                let h = 2.0 * lb / nr;
                let y0 = -lb + q * h;
                c.ax = if o { 1 } else { 2 };
                c.m = if o { [y0, c0, y0 + t * h, c1] } else { [c0, y0, c1, y0 + t * h] };
            }
            1 => {
                let gy = (5.0 / f.cel).round().max(2.0);
                let gx = (gy * a).round().max(2.0);
                c.li = [0, 1, 0, 2, 1, 0, 1][i % 7];
                c.ax = 0;
                let mut lato = |g: f32, l: f32| {
                    let mut w = 1.0 + (r.n() * (1.0 + g * 0.55 * f.vari * 1.3)).floor();
                    if r.n() < 0.16 { w = 0.12; }
                    let p = (r.n() * (g - w + 1.0).max(1.0)).floor();
                    [-l + p * 2.0 * l / g, -l + (p + w) * 2.0 * l / g]
                };
                let (x, y) = (lato(gx, a), lato(gy, 1.0));
                let q = if tutto { 2 } else { r.i(2) };
                if q != 1 { c.m[0] = x[0]; c.m[2] = x[1]; }
                if q != 0 { c.m[1] = y[0]; c.m[3] = y[1]; }
            }
            2 => {
                let ny = (46.0 / f.cel).round().max(6.0);
                let nx = (ny * a).round();
                let l = [0, 0, 0, 1, 1, 2][i % 6];
                let (z, k) = (self.tn * 0.22 + l as f64 * 11.0 + (self.seme % 97) as f64, 2.1 * f.nsca as f64);
                (c.li, c.ax) = (l, 0);
                let (mut co, mut ri, mut ok) = (0.0, 0.0, false);
                for _ in 0..7 {
                    (co, ri) = ((r.n() * nx).floor(), (r.n() * ny).floor());
                    let (x, y) = ((co / ny * 2.0) as f64, (ri / ny * 2.0) as f64);
                    ok = noi(x * k, y * k * if self.orz { 0.35 } else { 1.5 }, z) + 0.5 * noi(x * k * 2.7, y * k * 2.7, z * 1.6) > 0.16 + 0.1 * l as f32;
                    if ok { break; }
                }
                c.vt = if ok || r.n() < 0.05 { 1.0 } else { 0.0 };
                let w = if r.n() < f.vari * 0.35 { 1.0 + r.i(3) as f32 } else { 1.0 };
                let h = if w > 1.0 && r.n() < 0.5 { 2.0 } else { 1.0 };
                let s = 2.0 / ny;
                let ux = 2.0 * a / nx;
                let x = -a + co * ux;
                c.m = [x, -1.0 + ri * s, a.min(x + w * ux), 1f32.min(-1.0 + (ri + h) * s)];
                (c.x, c.va) = (c.m, c.vt);
            }
            3 => {
                c.ax = 0;
                match self.albero.get(i) {
                    None => c.vt = 0.0,
                    Some(q) => {
                        let n = noi(q[0] as f64 * 1.5 + (self.seme % 31) as f64, q[1] as f64 * 1.5, self.tn * 0.25);
                        c.li = if n > 0.12 { 0 } else if n < -0.12 { 1 } else { r.i(3) as u8 };
                        c.vt = if r.n() < 0.6 { 1.0 } else { 0.0 };
                        c.m = *q;
                    }
                }
            }
            4 => {
                let u = 2.0 / (2.0 * (4.0 / f.cel).round()).max(2.0);
                let (gx, gy) = ((2.0 * a / u).round(), (2.0 / u).round());
                let z = [1f32, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 4.0][i % 10].min(gy);
                let ux = 2.0 * a / gx;
                c.li = if z == 1.0 { if i % 5 == 4 { 2 } else { 0 } } else if z == 2.0 { 2 } else { 1 };
                c.ax = 0;
                if tutto || c.me[2] != z { c.me[0] = (r.n() * gx / z).floor(); c.me[1] = (r.n() * gy / z).floor(); }
                else {
                    let e = r.i(2);
                    let g = if e == 1 { (gy / z).floor() } else { (gx / z).ceil() };
                    c.me[e] = (c.me[e] + r.un(&[-2.0, -1.0, 1.0, 2.0])).min(g - 1.0).max(0.0);
                }
                c.me[2] = z;
                if tutto || r.n() < 0.25 { c.ty = if r.n() < 1.0 - f.vari { 0 } else { 1 + r.i(4) as u8 }; }
                let (x, y) = (-a + c.me[0] * z * ux, -1.0 + c.me[1] * z * u);
                c.m = [x, y, x + z * ux, y + z * u];
            }
            TRALICCI => {
                let (n, ny) = (self.nx.len(), self.ny);
                (c.ty, c.ax, c.we, c.li) = (6, 0, 1.0, [0, 0, 1, 2][i % 4]);
                let r = &mut self.r;
                c.me = if i < n {
                    if i % 4 == 2 { (c.li, c.we) = (3, 1.7); }
                    [i as f32, 0.0, i as f32, if r.n() < 0.3 { 1 + r.i(ny) } else { ny } as f32]
                } else if i < n + ny + 1 {
                    let b = (i - n) as f32;
                    if i % 5 == 1 { c.li = 3; }
                    if r.n() < 0.45 { let q = r.i(n - 1); [q as f32, b, (q + 1 + r.i(n - 1 - q)) as f32, b] } else { [0.0, b, (n - 1) as f32, b] }
                } else {
                    let (mut p, mut b) = (r.i(n - 1) as f32, r.i(ny) as f32);
                    let (mut q, mut d) = (p + 1.0, b + 1.0);
                    match r.i(5) {
                        1 => (b, d) = (d, b),
                        2 => q = p + 0.5,
                        3 => { p += 0.5; (b, d) = (d, b); }
                        4 if ny > 2 && b < ny as f32 - 1.0 => d = b + 2.0,
                        _ => {}
                    }
                    [p, b, q, d]
                };
                c.m = self.lega(c.me);
                (c.x, c.va) = (c.m, 0.0);
            }
            _ => {}
        }
        self.n[i] = c;
    }
    fn ritocca(&mut self, f: &Fo, i: usize, tutto: bool) {
        let c = &mut self.n[i];
        for e in 0..4 { c.kr[e] = if f.fan == TRALICCI { 1.0 } else { 0.12 + 0.88 * self.r.n() }; }
        c.st = f.stile(&mut self.r);
        if f.fan != TRALICCI { c.we = 1.0; }
        c.ha = if i < 6 && f.fan != 2 { 0.0 } else { self.r.n() };
        self.mira(f, i, tutto);
    }
    /// la cella appena nata si apre da una linea in mezzo al suo posto
    fn nasce(&mut self, f: &Fo, i: usize) {
        let b = if f.fan == 0 { self.n[i].ax as usize } else { self.r.i(2) + 1 };
        let c = &mut self.n[i];
        if f.fan == TRALICCI { c.va = 0.0; return; }
        let (x, y) = ((c.m[0] + c.m[2]) / 2.0, (c.m[1] + c.m[3]) / 2.0);
        c.x = [if b == 2 { c.m[0] } else { x }, if b == 1 { c.m[1] } else { y }, if b == 2 { c.m[2] } else { x }, if b == 1 { c.m[3] } else { y }];
        c.va = 1.0;
    }
    fn riempi(&mut self, f: &Fo, da_capo: bool) {
        self.prepara(f);
        let (n0, n) = (self.n.len(), self.quante(f));
        self.n.resize(n, Cella::default());
        for i in 0..n {
            if da_capo { if f.fan < 4 { self.n[i].ty = 0; } self.n[i].vt = 1.0; } else if i >= n0 { self.n[i].vt = 1.0; }
            self.ritocca(f, i, true);
            if i >= n0 { self.nasce(f, i); }
        }
    }
    /// griglia dal suo seme: gli stessi cursori danno lo stesso disegno
    fn genera(&mut self, f: &Fo) {
        let r = std::mem::replace(&mut self.r, Dado(self.seme));
        self.orz = match f.vers { 1 => true, 0 => false, _ => self.orz };
        self.riempi(f, true);
        self.r = r;
    }
    fn nuova(&mut self, f: &Fo) {
        self.seme = (self.r.n() * 1e9) as u32;
        self.n.clear();
        if f.vers == 3 { self.orz = self.r.n() < 0.5; }
        self.genera(f);
    }
    /// uno scatto muove una parte delle celle
    fn scatto(&mut self, f: &Fo, q: f32) {
        if f.fan == TRAMA {
            if !f.orto { self.ang[1] += if self.r.n() < 0.5 { -0.4 } else { 0.4 } * q; }
            self.ph[1] += 0.5 + self.r.i(2) as f32;
            return;
        }
        if f.fan == TRALICCI && self.nx.len() > 2 {
            let g = (14.0 * f.a).round();
            for i in 1..self.nx.len() - 1 {
                if self.r.n() < q { let p = self.nx[i] + self.r.un(&[-2.0, -1.0, 1.0, 2.0]) * 2.0 * f.a / g; self.nx[i] = p.min(self.nx[i + 1]).max(self.nx[i - 1]); }
            }
            for i in 0..self.n.len() { self.n[i].m = self.lega(self.n[i].me); }
        }
        let tot = self.n.len();
        if tot == 0 { return; }
        let n = ((q * tot as f32 * if f.fan == 2 { 0.6 } else { 1.0 }).round() as usize).max(1);
        if n >= tot { for i in 0..tot { self.ritocca(f, i, false); } } else { for _ in 0..n { let i = self.r.i(tot); self.ritocca(f, i, false); } }
    }
    /// l'accento cambia tutto l'impianto
    fn accento(&mut self, f: &Fo, snr: usize) {
        if self.te < 0.7 || snr == 0 { return; }
        self.te = 0.0;
        let a = if snr == 4 { self.turno += 1; 1 + (self.turno - 1) % 3 } else { snr };
        match a {
            1 => {
                if f.vers == 3 { self.orz = !self.orz; }
                if f.fan == TRAMA { self.ang[1] += if f.orto { FRAC_PI_2 } else { 0.785 }; } else { self.riempi(f, false); }
            }
            2 => self.perm = (self.perm + 1) % 3,
            _ if f.fan == TRAMA => self.fig = (self.fig + 1) % 6,
            _ => self.riempi(f, false),
        }
    }
    fn dritto(&self, a: f32) -> f32 { a + ((a / FRAC_PI_2).round() * FRAC_PI_2 - a) * self.ko }

    /// celle da disegnare: 9 numeri ciascuna
    fn celle(&mut self, f: &Fo, c: &Comune<D>, kv: f32, rit: f32, lays: usize, th: f32) {
        if self.riem != f.riem { self.riem = f.riem; for i in 0..self.n.len() { self.n[i].st = f.stile(&mut self.r); } }
        let (den, gro, seg, sp) = (eff(c, "den"), eff(c, "gro"), eff(c, "seg"), c.mm("spet"));
        let (perm, ko) = (self.perm, self.ko);
        let so = |x: u8| if f.orto && x == 2 { 3.0 } else { x as f32 };
        let li = |l: u8| if l > 2 { 3.0 } else { ((l as usize + perm) % 3 % (lays + 1)) as f32 };
        self.d.clear();
        if f.fan == TRAMA {
            let a = f.a;
            let ny = (42.0 / f.cel).round().clamp(8.0, 66.0) as usize;
            let nx = ((ny as f32 * a).round() as usize).min(150);
            let (u, ux) = (2.0 / ny as f32, 2.0 * a / nx as f32);
            let an = self.dritto(self.ang[0]);
            let fg = if f.orto { [0, 0, 0, 3, 4, 4][self.fig] } else { self.fig };
            let (co, si, fr) = (an.cos(), an.sin(), 1.1 + 2.6 * f.vari * f.quan);
            let g = (self.tn * 3.0).floor() as i32;
            let st = if f.riem == 2 { None } else { Some(f.stile(&mut self.r)) };
            let k = (1.0 - seg) * gro.min(1.2) * 0.5;
            let la = 0.3 + 0.7 * (th / 6.0).min(1.0);
            let ns = 2.5 * f.nsca as f64;
            for r in 0..ny { for q in 0..nx {
                let (x, y) = (-a + (q as f32 + 0.5) * ux, -1.0 + (r as f32 + 0.5) * u);
                let h = hh(q as i32, r as i32, self.seme as i32);
                let (xx, yy) = (x * co - y * si, x * si + y * co);
                let (ax, ay) = (xx.abs(), yy.abs());
                let mut d = match fg {
                    0 => ax.max(ay),
                    1 => (ax * 0.866 + yy * 0.5).max(-yy),
                    2 => xx.hypot(yy),
                    3 => xx + 9.0,
                    4 => ax.min(ay),
                    _ => ((xx * 1.1 + 9.0).rem_euclid(1.6) - 0.8).abs() + ay * 0.5,
                };
                d += noi(x as f64 * ns, y as f64 * ns, self.tn * 0.4 + (self.seme % 50) as f64) * 0.16 + (h - 0.5) * 0.03;
                let b = (d * fr - self.ph[0]).floor() as i32;
                let lv = if sp > 0.0 { c.ban[b.rem_euclid(8) as usize] * sp } else { 0.0 };
                if self.d.len() > CAP - 3 { return; }
                let tutta = |l: f32, luce: f32| [x - ux * 0.5, y - u * 0.5, x + ux * 0.5, y + u * 0.5, l, 0.0, luce, 1.0, 1.0];
                if b & 1 == 1 {
                    if hh(q as i32, r as i32, g.wrapping_add((h * 7.0) as i32)) < den * 0.9 {
                        let z = k * (1.0 + lv * 0.5);
                        self.d.push([x - ux * z, y - u * z, x + ux * z, y + u * z, li(((b >> 1) & 1) as u8), 0.0, 1.0, so(st.unwrap_or((h * 4.0) as u8)), 1.0]);
                    }
                    if h < 0.5 && f.riem != 1 { self.d.push(tutta(3.0, la * (0.25 + lv))); }
                } else { self.d.push(tutta(li(2), 0.45 * la)); }
            } }
            return;
        }
        let nd = self.nx.len() + self.ny;
        let kva = 1.0 - (-kv * 2.2).exp();
        let stretta = if sp > 0.0 { 1.0 - 0.35 * sp.min(1.0) * c.pres } else { 1.0 };
        for (i, q) in self.n.iter_mut().enumerate() {
            for e in 0..4 {
                let z = q.m[e] - q.x[e];
                if z != 0.0 { q.x[e] += z * (1.0 - (-kv * (1.0 - rit + rit * q.kr[e])).exp()); }
            }
            q.va += (if q.ha < den { q.vt } else { 0.0 } - q.va) * kva;
            if q.va < 0.02 { continue; }
            let ([mut a, mut b, mut cc, mut d], mut we) = (q.x, q.we);
            let lv = if sp > 0.0 { c.ban[i % 16] * sp } else { 0.0 };
            if q.ty < 6 {
                let z = gro * (1.0 + lv * 1.1) * stretta;
                let (x, y, g) = ((a + cc) / 2.0, (b + d) / 2.0, seg * (cc - a).min(d - b) * 0.5);
                let (mut hx, mut hy) = ((cc - a) / 2.0, (d - b) / 2.0);
                if q.ax != 2 { hx *= z; }
                if q.ax != 1 { hy *= z; }
                (hx, hy) = (hx - g, hy - g);
                if hx <= 0.0 || hy <= 0.0 { continue; }
                [a, b, cc, d] = [x - hx, y - hy, x + hx, y + hy];
            } else {
                we *= gro * (1.0 + lv * 2.5);
                if ko > 0.0 && i > nd { if i & 1 == 1 { cc += (a - cc) * ko; } else { d += (b - d) * ko; } }
            }
            let segno = q.ty < 6;
            self.d.push([a, b, cc, d, li(q.li), if f.orto && segno { 0.0 } else { q.ty as f32 }, q.va, if segno { so(q.st) } else { 0.0 }, we]);
        }
    }
}

fn eff(c: &Comune<D>, k: &str) -> f32 {
    let (m, z) = (c.mm(k), c.zg(k));
    match k {
        "gro" => z * (1.0 + m * 0.9),
        "den" => (z + m * (1.0 - z)).min(1.0),
        "bri" => z + m * 2.5,
        "th" => z * (1.0 + m * 2.0),
        "seg" => (z + m * 0.6).min(0.9),
        "lumi" => z * (1.0 + m * 0.6),
        "sci" => (z + m * 0.6).min(1.0),
        "szo" => z + m * 0.6,
        "zoom" => z * (1.0 + m * 0.4),
        "rol" => z + m * 30.0,
        "abe" => z + m * 14.0,
        "bag" => z + m * 0.9,
        "dof" => z + m * 0.8,
        _ => z,
    }
}

/// le otto combinazioni di livelli: quando la somma perde colore entra l'accento, mai il bianco
fn combina(c: &[[f32; 3]; 5], sov: usize) -> [[f32; 3]; 8] {
    std::array::from_fn(|i| {
        let l: Vec<usize> = (0..3).filter(|b| i >> b & 1 == 1).collect();
        match (l.len(), sov) {
            (0, _) => c[0],
            (1, _) => c[l[0] + 1],
            (_, 1) => c[4],
            (n, 2) => if n == 2 { c[0] } else { c[4] },
            (_, 3) => c[l[l.len() - 1] + 1],
            _ => {
                let s: [f32; 3] = std::array::from_fn(|k| l.iter().map(|b| c[b + 1][k]).sum::<f32>().min(1.0));
                let sa = s[0].max(s[1]).max(s[2]) - s[0].min(s[1]).min(s[2]);
                let m = ((sa - 0.3) / 0.3).clamp(0.0, 1.0);
                std::array::from_fn(|k| c[4][k] + (s[k] - c[4][k]) * m)
            }
        }
    })
}

struct Ch { c: Comune<D>, m: Mondo, ma: Tx, s: [Tx; 2], ub: wgpu::Buffer, vb: wgpu::Buffer }

struct Celle { p: wgpu::RenderPipeline, bgl: wgpu::BindGroupLayout }
impl Celle {
    fn new(d: &wgpu::Device) -> Self {
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("griglie"), entries: &[ub(0, true)] });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("griglie"), source: wgpu::ShaderSource::Wgsl(SH_CELLE.into()) });
        let p = trio::pipeline(d, "griglie", &m, &pl, ("vs", "fs"), 36, &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32], OUTF, wgpu::BlendFactor::One);
        Self { p, bgl }
    }
}

fn passi() -> Vec<crate::pagina::Passo> {
    let mut v = trio::passi();
    v.push(passo("fs_tr", &[SU, SH_TR], 2, OUTF));
    v.push(passo("fs_cl", &[SH_CL], 1, OUTF));
    v
}

pub struct Gpu {
    kit: Option<(Kit, Celle)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Celle)>,
    chans: HashMap<usize, Ch>,
    /// spettro di adesso (64 fasce, 0..1), None senza audio
    pub spettro: Option<[f32; 64]>,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader griglie".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Celle::new(&dev))); });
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Griglie, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, celle)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let tela = || mk(device, dis.0, dis.1, OUTF);
        let Ch { c, m, ma, s: sc, ub: ubuf, vb } = self.chans.entry(ch).or_insert_with(|| {
            let mut c = Comune::new(device, p, ch, t, dis, &TARGETS, &STRUT);
            let seme = (c.caso.n() * 1e9) as u32;
            Ch { c, m: Mondo::new(seme), ma: tela(), s: [tela(), tela()], ub: buf(device, "griglie", MATT * 256, wgpu::BufferUsages::UNIFORM), vb: buf(device, "griglie", CAP * 36, wgpu::BufferUsages::VERTEX) }
        });
        if (ma.w, ma.h) != dis { *ma = tela(); *sc = [tela(), tela()]; }
        let pas = c.passo(device, p, ear, t, dis, &self.spettro, FANTASIE, None);
        let (s, v) = (pas.s, pas.v);
        let (w, h) = (dis.0 as f32, dis.1 as f32);
        let (asp, u1) = (w / h, w.min(h) / 1080.0);
        let orto = p.g("orto") > 0.0;
        let f = Fo { fan: c.fan, a: asp, quan: p.g("quan"), cel: p.g("cel"), kol: p.g("kol") as usize, vari: p.g("vari"), vers: p.g("vers") as usize, riem: p.g("riem") as usize, nsca: p.g("nsca"), orto };
        if pas.nuovo || m.asp == 0.0 { m.nuova(&f); } else if pas.cambi > 0 || (m.asp - asp).abs() > 0.01 { m.genera(&f); }
        m.asp = asp;
        m.te += s;
        let vel = p.g("vel");
        m.tn += (v * p.g("vnoi")) as f64;
        m.ko += (p.g("orto") - m.ko) * (1.0 - (-s * 9.0).exp());
        if (p.g("orto") - m.ko).abs() < 0.002 { m.ko = p.g("orto"); }
        if p.g("srot") > 0.0 {
            let (sx, sy, e) = (p.g("sx"), p.g("sy"), c.mm("scorri") * 0.8);
            if !orto { m.giro = (m.giro + v * p.g("gvel").to_radians()) % std::f32::consts::TAU; }
            let vx = if sx < 0.0 { -1.0 } else if sx > 0.0 || sy == 0.0 { 1.0 } else { 0.0 };
            m.sc[0] = (m.sc[0] + v * (sx + e * vx)).rem_euclid(2.0 * asp);
            m.sc[1] = (m.sc[1] + v * (sy + e * if sy == 0.0 { 0.0 } else { sy.signum() })).rem_euclid(2.0);
        }
        if !orto { m.ang[1] += v * 0.1; }
        let k = 1.0 - (-v * vel * 0.5).exp();
        m.ang[0] += (m.ang[1] - m.ang[0]) * k;
        m.ph[0] += (m.ph[1] - m.ph[0]) * k;
        // le fasce della trama si ripetono ogni otto
        if m.ph[0] > 8.0 { m.ph = m.ph.map(|x| x - 8.0); }
        // scatti: sul kick, a tempo, o tutti e due
        let scat = p.g("scat") as usize;
        let mut colpi = (pas.kick && (scat > 0 || !c.audio)) as u32 + c.orologio(v, p.g("bat"), scat != 1) as u32;
        if c.comando(p, 0) { colpi += 1; }
        let (snr, acc) = (p.g("snr") as usize, p.g("acc") as u32);
        for _ in 0..colpi {
            m.scatto(&f, p.g("qua2"));
            c.cb += 1;
            if acc > 0 && c.cb % acc == 0 { m.accento(&f, snr); }
        }
        if c.comando(p, 1) { m.te = 9.0; m.accento(&f, snr.max(1)); }
        // brulichio: poche celle alla volta, sempre
        let tot = m.n.len();
        let mut q = eff(c, "bri") * [0.05, 0.05, 1.0, 0.35, 0.05, 0.04, 0.0][f.fan] * tot as f32 * v + m.r.n();
        while q >= 1.0 && tot > 0 { let i = m.r.i(tot); m.ritocca(&f, i, false); q -= 1.0; }

        m.celle(&f, c, v * vel, p.g("rit"), p.g("lays") as usize, p.g("th"));
        let zo = eff(c, "zoom") * (1.0 + 0.4 * p.g("avv") * (1.0 - (c.tl * 0.2).cos() as f32));
        let ro = m.dritto(m.giro + if orto { c.zg("rol") } else { eff(c, "rol") }.to_radians());
        let scossa = c.mm("scossa") * 0.08;
        let (cx, cy) = ((c.zg("cx") + (m.r.n() - 0.5) * scossa) * asp, c.zg("cy") + (m.r.n() - 0.5) * scossa);
        let th = eff(c, "th") * u1;
        // la griglia si ripete all'infinito: scorrimento, rotazione e zoom non scoprono mai un bordo
        let (co, si) = (ro.cos(), ro.sin());
        let (rx, ry) = (-cx / zo, -cy / zo);
        let (qx, qy) = (rx * co + ry * si, -rx * si + ry * co);
        let (ex, ey) = ((asp * co.abs() + si.abs()) / zo, (asp * si.abs() + co.abs()) / zo);
        let mut u = vec![];
        for i in -6..=6 { for j in -6..=6 {
            let (x, y) = (m.sc[0] + i as f32 * 2.0 * asp, m.sc[1] + j as f32 * 2.0);
            if (x - qx).abs() >= ex + asp - 1e-4 || (y - qy).abs() >= ey + 1.0 - 1e-4 { continue; }
            u.extend([asp, zo, co, si, h / 2.0 * zo, (c.zg("mor") * u1).max(1.0), th.max(1.0), (th * 4.0).max(4.0), x, y, cx, cy]);
            u.resize(u.len().next_multiple_of(64), 0.0);
        } }
        if !m.d.is_empty() { queue.write_buffer(vb, 0, bytemuck::cast_slice(&m.d)); }
        if !u.is_empty() { queue.write_buffer(ubuf, 0, bytemuck::cast_slice(&u)); }
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &celle.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: ubuf, offset: 0, size: wgpu::BufferSize::new(48) }) }] });
        {
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("griglie"), color_attachments: &[at(&ma.view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT))], ..Default::default() });
            r.set_pipeline(&celle.p);
            r.set_vertex_buffer(0, vb.slice(..));
            for i in 0..u.len() / 64 { r.set_bind_group(0, &bg, &[i as u32 * 256]); r.draw(0..4, 0..m.d.len() as u32); }
        }
        let (te, fk) = (eff(c, "sci"), s * 60.0);
        kit.pass(g, TR, &sc[1].view, &[&ma.view, &sc[0].view], &[if te > 0.004 { (0.55 + 0.435 * te).powf(fk) } else { 0.0 }, c.zg("sdx") * 0.03 * fk, c.zg("sdy") * 0.03 * fk, eff(c, "szo") * 0.06 * fk]);
        sc.swap(0, 1);
        let col = c.colori(p);
        let mut k: Vec<f32> = combina(&col, p.g("sov") as usize).iter().flat_map(|x| [x[0], x[1], x[2], 0.0]).collect();
        k.extend([col[4][0], col[4][1], col[4][2], 0.0]);
        kit.pass(g, CL, c.aa(), &[&sc[0].view], &k);
        // fili bianchi: il limite si apre solo per tralicci e contorni con un bianco in palette
        let bianco = (f.fan == TRALICCI || f.riem == 1) && p.col[..5].iter().any(|x| x.iter().all(|y| *y > 140.0 / 255.0));
        let (lim, spec) = (c.zg("lim"), p.g("spec"));
        let k = Coda {
            spec: if orto { spec.min(3.0) } else { spec }, asp, abe: eff(c, "abe"), bag: eff(c, "bag"), lumi: eff(c, "lumi"), mac: 0.0, lim: if bianco { lim.max(0.85) } else { lim },
            dof: eff(c, "dof"), ruo: m.dritto(c.zg("ruo").to_radians()), so: 0.1, zo: 1.0, ro: 0.0, j: [0.0; 2], k: [0.0; 3],
        };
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
        let mut p = Griglie::default();
        p.apply(&json!({ "fan": 9, "cel": 0.1, "vrate": 2, "scatto": true, "col": ["#ff0000"] }));
        assert_eq!((p.g("fan"), p.g("cel"), p.g("vrate"), p.cmd), (6.0, 0.35, 2.0, [1, 0, 0, 0]));
        let mut q = Griglie::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col, q.colb), (p.v, p.col, p.colb));
        for k in STRUT { Griglie::ix(k); }
        for t in &TARGETS[1..] { assert!(["spet", "scorri", "scossa"].contains(t) || PARAMS.iter().any(|p| p.0 == *t), "{t}"); }
    }
    #[test]
    fn shader_validi() {
        trio::valida("celle", SH_CELLE);
        for p in passi() { trio::valida(p.fs, &p.src); }
    }
    /// ogni fantasia nasce, scatta e cambia impianto restando nei limiti, anche coi cursori agli estremi
    #[test]
    fn griglie_nei_limiti() {
        for fan in 0..7 { for (quan, cel, kol) in [(1.0, 1.0, 3), (3.0, 0.35, 10), (0.3, 3.0, 1)] {
            let f = Fo { fan, a: 16.0 / 9.0, quan, cel, kol, vari: 1.0, vers: 3, riem: 2, nsca: 1.0, orto: false };
            let mut m = Mondo::new(7);
            m.nuova(&f);
            for k in 0..12 { m.te = 9.0; m.tn += 1.0; m.scatto(&f, 0.7); m.accento(&f, 1 + k % 4); }
            assert!(m.n.len() <= CAP && (fan == 6) == m.n.is_empty(), "{fan} {}", m.n.len());
            for c in &m.n { assert!(c.m.iter().all(|x| x.abs() < 5.0) && c.li < 4 && c.m[0] >= -1.778, "{fan} {:?}", c.m); }
        } }
    }
    #[test]
    fn stesso_seme_stesso_disegno() {
        let f = Fo { fan: 3, a: 1.5, quan: 1.0, cel: 1.0, kol: 3, vari: 0.5, vers: 0, riem: 0, nsca: 1.0, orto: false };
        let mut m = Mondo::new(7);
        m.genera(&f);
        let a: Vec<_> = m.n.iter().map(|c| c.m).collect();
        m.genera(&f);
        assert!(a.len() > 100 && a == m.n.iter().map(|c| c.m).collect::<Vec<_>>());
    }
    #[test]
    fn mai_bianco() {
        let c = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.7, 0.0]];
        let k = combina(&c, 0);
        assert_eq!((k[0], k[1], k[3], k[7]), (c[0], c[1], [1.0, 1.0, 0.0], c[4]));
        assert_eq!((combina(&c, 2)[3], combina(&c, 3)[5]), (c[0], c[3]));
    }
}
