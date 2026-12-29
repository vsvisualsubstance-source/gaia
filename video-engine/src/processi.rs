//! Tessuto Processi (29/12/2026, Regia web v66): elementi con comportamenti semplici (girano, si allontanano, si
//! inseguono...); non si vedono loro, ma i segni delle loro relazioni, che si sommano in un disegno che resta e
//! svanisce piano. Il disegno sta in una tela a virgola mobile, l'ultimo attimo in uno strato fresco. La coda e' in
//! `trio.rs`.

use crate::catena::{F16, OUTF};
use crate::pagina::{Ctx, Def, Kit, Pag, Par, Tx, mk, passo};
use crate::trio::{self, at, buf, noi, ub, Coda, Comune, Dado, PASSI, SU};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::mpsc;

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }
pub const PARAMS: [Par; 72] = [
    // Processo
    n("fan", 0.0, 0.0, 6.0), f("quan", 1.0, 0.2, 3.0), f("rag", 1.0, 0.3, 2.5), f("vari", 0.6, 0.0, 1.0), n("disp", 0.0, 0.0, 5.0), n("campo", 0.0, 0.0, 3.0), n("bordo", 0.0, 0.0, 1.0),
    // Comportamento
    f("vel", 1.0, 0.0, 4.0), n("cont", 0.0, 0.0, 6.0), f("forz", 1.0, 0.0, 2.0), f("err", 0.4, 0.0, 2.0), f("nsca", 1.0, 0.3, 4.0), n("centri", 5.0, 1.0, 14.0),
    // Segno
    f("th", 1.3, 0.3, 8.0), f("opa", 1.0, 0.02, 2.0), f("cur", 0.3, -1.5, 1.5), f("scu", 0.3, 0.0, 0.8), f("mem", 0.62, 0.0, 1.0), f("fre", 0.6, 0.0, 2.0), n("ele", 0.0, 0.0, 2.0),
    // Ritmo e regia
    n("kck", 4.0, 0.0, 4.0), n("snr", 4.0, 0.0, 4.0), f("imp", 1.0, 0.0, 2.0), n("bat", 96.0, 30.0, 180.0), n("acc", 4.0, 0.0, 16.0), n("camb", 45.0, 0.0, 180.0), n("regia", 1.0, 0.0, 1.0), f("dis3", 1.6, 0.0, 6.0),
    // Inquadratura
    f("zoom", 1.0, 0.5, 4.0), f("avv", 0.0, 0.0, 2.0), f("gvel", 0.0, -60.0, 60.0), n("rol", 0.0, -180.0, 180.0), f("cx", 0.0, -1.0, 1.0), f("cy", 0.0, -1.0, 1.0), n("spec", 0.0, 0.0, 6.0), f("asse", 0.0, -1.0, 1.0), n("ruo", 0.0, -180.0, 180.0),
    // Blur
    f("dof", 0.0, 0.0, 2.0),
    // Mosh
    f("mcon", 0.0, 0.0, 1.0), f("mdur", 1.0, 0.2, 8.0), n("mblo", 24.0, 4.0, 80.0), f("mvel", 1.2, 0.0, 4.0),
    // Immagine
    f("ril", 0.5, 0.0, 2.0), f("espo", 1.0, 0.0, 1.0), f("lumi", 1.15, 0.2, 2.5), f("con", 1.35, 0.6, 2.5), f("lim", 0.35, 0.0, 1.0), f("abe", 0.0, 0.0, 12.0), f("bag", 0.15, 0.0, 1.5), f("gra", 0.0, 0.0, 1.0), f("vig", 0.0, 0.0, 1.0),
    // Colore
    n("segue", 1.0, 0.0, 3.0), f("stac", 0.35, 0.0, 1.0), n("inv", 0.0, 0.0, 1.0), n("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 90.0),
    // Palette
    f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0),
    f("vrate", 1.0, 0.05, 4.0),
    // spunte
    n("sblur", 1.0, 0.0, 1.0), n("smosh", 1.0, 0.0, 1.0), n("srot", 1.0, 0.0, 1.0), n("orto", 0.0, 0.0, 1.0),
    // audio
    n("dbass", 1.0, 0.0, 21.0), f("abass", 0.0, 0.0, 1.0), n("dmid", 5.0, 0.0, 21.0), f("amid", 0.0, 0.0, 1.0), n("dhigh", 4.0, 0.0, 21.0), f("ahigh", 0.0, 0.0, 1.0), n("dkick", 4.0, 0.0, 21.0), f("akick", 0.0, 0.0, 1.0),
    // res
    n("res", 1.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 22] = ["", "rag", "vel", "opa", "fre", "cur", "th", "err", "scu", "obl", "ril", "lumi", "zoom", "rol", "scossa", "dof", "mcon", "abe", "bag", "tinta", "mix", "inv"];
/// cursori che rifanno il processo
const STRUT: [&str; 5] = ["fan", "quan", "disp", "campo", "centri"];
const FANTASIE: usize = 7;
const SINAPSI: usize = 2;
const FASCI: usize = 3;
const NUCLEI: usize = 4;
const CRESCITA: usize = 5;
const MEMBRANA: usize = 6;
/// segni per fotogramma, ed elementi
const CAP: usize = 16000;
const NM: usize = 2600;
/// vertici di un segno: 25 punti lungo il filo
const VERT: u32 = 50;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    const COL_A: &'static [&'static str] = &["#000000", "#ff4a0a", "#1a34ff", "#00a878", "#ffc400"];
    const COL_B: &'static [&'static str] = &["#000000", "#e0106a", "#00a0c8", "#5a1cff", "#ff8a1f"];
    const CMD: &'static [&'static str] = &["scatto", "accento"];
}
pub type Processi = Pag<D>;

/// un segno: filo curvo (Bezier) oppure arco di cerchio, sempre la stessa striscia. `f`: colore del fondo e quanto
/// il disegno ci torna in questo fotogramma
const SH_SEGNI: &str = r#"
struct U { x: vec4<f32>, f: vec4<f32>, c: array<vec4<f32>, 5> };
@group(0) @binding(0) var<uniform> u: U;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) d: f32, @location(1) @interpolate(flat) h: f32, @location(2) @interpolate(flat) c: vec4<f32> };
fn tin(q: f32) -> vec3<f32> { let t = clamp(q, 0.0, 4.0); let i = i32(min(t, 3.0)); return mix(u.c[i].rgb, u.c[i + 1].rgb, t - f32(i)); }
@vertex fn vs(@builtin(vertex_index) vi: u32, @location(0) r: vec4<f32>, @location(1) i: vec4<f32>, @location(2) sw: f32) -> VO {
    let t = f32(vi >> 1u) / 24.0;
    let q = f32(vi & 1u) * 2.0 - 1.0;
    var p: vec2<f32>;
    var d: vec2<f32>;
    if (i.y < 0.5) {
        let e = r.zw - r.xy;
        let m = (r.xy + r.zw) * 0.5 + vec2<f32>(-e.y, e.x) * i.x;
        p = mix(mix(r.xy, m, t), mix(m, r.zw, t), t);
        d = mix(m - r.xy, r.zw - m, t);
    } else {
        let a = r.w + i.x * t;
        p = r.xy + r.z * vec2<f32>(cos(a), sin(a));
        d = vec2<f32>(-sin(a), cos(a));
    }
    d = normalize(d + vec2<f32>(1e-7, 0.0));
    let w = u.x.z * sw;
    var o: VO;
    o.h = max(w, 1.0) * 0.5;
    o.d = q * (o.h + 1.0);
    p += vec2<f32>(-d.y, d.x) * o.d / u.x.y;
    o.c = vec4<f32>(tin(i.z), i.w * min(1.0, w));
    o.pos = vec4<f32>(p.x / u.x.x, p.y, 0.0, 1.0);
    return o;
}
@fragment fn fs(v: VO) -> @location(0) vec4<f32> { let a = v.c.a * clamp(v.h + 0.5 - abs(v.d), 0.0, 1.0); return vec4<f32>(v.c.rgb * a, a); }
@vertex fn vs_ob(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(f32(i & 1u) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0, 0.0, 1.0); }
@fragment fn fs_ob() -> @location(0) vec4<f32> { return vec4<f32>(u.f.rgb * u.f.a, u.f.a); }
"#;
/// esposizione: quanto e' luminoso, in media, cio' che e' disegnato (il nero non conta). B: quella di prima
const SH_EX: &str = r#"
struct U { k: f32 };
@fragment fn fs_ex(v: VOut) -> @location(0) vec4<f32> {
    var a = 0.0004;
    var b = 0.0001;
    for (var i = 0; i < 18; i++) { for (var j = 0; j < 18; j++) {
        let m = mx(ts(A, (vec2<f32>(f32(i), f32(j)) + 0.5 + 0.3 * vec2<f32>(sin(f32(j) * 3.0), cos(f32(i) * 5.0))) / 18.0).rgb);
        a += m;
        b += m * m;
    } }
    return vec4<f32>(mix(tx(B, smp, vec2<f32>(0.5)).rgb, vec3<f32>(clamp(0.62 / (b / a), 0.8, 8.0)), u.k), 1.0);
}
"#;
/// disegno (A) + segno fresco (B), con il rilievo dei fili; D l'esposizione
const SH_CL: &str = r#"
struct U { fre: f32, ril: f32, px: f32, py: f32, es: f32, gr: f32 };
fn H(p: vec2<f32>) -> f32 { return mx(ts(A, p).rgb); }
@fragment fn fs_cl(i: VOut) -> @location(0) vec4<f32> {
    let uv = su(i);
    let e = mix(1.0, tx(D, smp, vec2<f32>(0.5)).r, u.es);
    var c = ts(A, uv).rgb * e;
    let o = vec2<f32>(u.px, u.py);
    if (u.ril > 0.005) {
        let g = H(uv + o * vec2<f32>(-1.2, 1.2)) - H(uv - o * vec2<f32>(-1.2, 1.2));
        c *= clamp(1.0 - g * u.ril * 2.2, 0.25, 1.9);
    }
    // un filo bianco resta bianco; dove i fili si fanno macchia il bianco torna colore
    var fw = 0.0;
    for (var k = 0; k < 12; k++) {
        let a = f32(k) * 2.4;
        fw += mn(ts(A, uv + vec2<f32>(cos(a), sin(a)) * (5.0 + f32(k) * 1.7) * o).rgb);
    }
    fw *= e / 12.0;
    c -= mn(c) * mix(u.gr, 0.8, ss(0.18, 0.45, fw));
    c += ts(B, uv).rgb * u.fre;
    let m = mx(c);
    if (m > 1.0) { c /= m; }
    return vec4<f32>(c, 1.0);
}
"#;
const EX: usize = PASSI;
const CL: usize = PASSI + 1;

/// una fantasia: quanti elementi, raggio, contatto naturale (1 gira, 2 allontana, 3 allinea, 4 insegue, 5 orbita,
/// 6 niente), opacita'
const FM: [(f32, f32, usize, f32); FANTASIE] = [(300.0, 0.105, 1, 0.05), (110.0, 0.17, 2, 0.075), (850.0, 0.03, 6, 0.5), (64.0, 0.23, 1, 0.075), (330.0, 0.085, 2, 0.055), (950.0, 0.022, 3, 0.5), (900.0, 0.05, 6, 0.055)];

#[derive(Clone, Copy, Default)]
struct El { x: f32, y: f32, a: f32, r: f32, u: f32, sp: f32, hx: f32, hy: f32, vi: f32, av: f32 }
#[derive(Clone, Copy)]
struct Centro { x: f32, y: f32, tx: f32, ty: f32, f: f32, s: f32, q: f32, xx: f32, yy: f32 }

/// cursori e spinte di questo fotogramma, per chi simula
struct Fo {
    fan: usize, a: f32, quan: f32, vari: f32, disp: usize, campo: usize, bordo: bool, centri: usize, orto: bool,
    cont: usize, forz: f32, nsca: f32, imp: f32, vel0: f32, rag: f32, vel: f32, err: f32, ele: usize,
    segue: usize, sta: f32, scu: f32, opa: f32, cur: f32,
}

struct Mondo {
    e: Vec<El>,
    ce: Vec<Centro>,
    gx: usize,
    gy: usize,
    r: Dado,
    seme: u32,
    tn: f64,
    giro: f32,
    imp: f32,
    dis: f32,
    perm: usize,
    /// contatto diverso, scelto da un accento (0 = quello dei cursori)
    contx: usize,
    tur: [usize; 2],
    te: f32,
    avvio: f32,
    pulisci: bool,
    asp: f32,
    d: Vec<[f32; 9]>,
    griglia: Vec<i32>,
    dopo: Vec<i32>,
    coppie: Vec<(u32, u32, f32, f32, f32, f32)>,
}

impl Mondo {
    fn new(seme: u32) -> Self {
        Self { e: vec![], ce: vec![], gx: 0, gy: 0, r: Dado(seme ^ 0x9E37_79B9), seme, tn: 0.0, giro: 0.0, imp: 0.0, dis: 0.0, perm: 0, contx: 0, tur: [0; 2], te: 9.0, avvio: 1.0, pulisci: true, asp: 0.0, d: vec![], griglia: vec![], dopo: vec![0; NM], coppie: vec![] }
    }
    fn semina(&mut self, f: &Fo, i: usize) {
        let (n, l, r) = (self.e.len(), limiti(f, i), &mut self.r);
        let (w, h, c) = (l[2] - l[0], l[3] - l[1], self.ce[i % self.ce.len()]);
        let mut an = r.n() * TAU;
        let (mut x, mut y);
        match f.disp {
            1 => {
                let q = (((n as f32 * w / h).sqrt()).round() as usize).max(1);
                (x, y) = (l[0] + w * ((i % q) as f32 + 0.5) / q as f32, l[1] + h * ((i / q) as f32 + 0.5) / n.div_ceil(q) as f32);
            }
            2 => {
                let su = f.fan == CRESCITA;
                (x, y) = (l[0] + w * r.n(), l[1] + h * if su { 0.04 } else { 0.5 });
                an = FRAC_PI_2 + if su { (r.n() - 0.5) * 0.7 } else if r.n() < 0.5 { PI } else { 0.0 };
            }
            3 => {
                let q = r.n() * TAU;
                (x, y) = ((l[0] + l[2]) / 2.0 + q.cos() * w.min(h) * 0.33, (l[1] + l[3]) / 2.0 + q.sin() * w.min(h) * 0.33);
                an = q + if r.n() < 0.5 { FRAC_PI_2 } else { 0.0 };
            }
            4 => {
                let (q, z) = (r.n() * TAU, 0.02 + 0.07 * r.n().sqrt());
                (x, y) = (c.x + q.cos() * z, c.y + q.sin() * z);
                an = q;
            }
            5 => {
                let q = r.i(4);
                x = if q < 2 { l[0] + w * r.n() } else if q == 2 { l[0] } else { l[2] };
                y = if q > 1 { l[1] + h * r.n() } else if q == 1 { l[3] } else { l[1] };
                an = ((l[1] + l[3]) / 2.0 - y).atan2((l[0] + l[2]) / 2.0 - x) + (r.n() - 0.5) * 0.8;
            }
            _ => (x, y) = (l[0] + w * r.n(), l[1] + h * r.n()),
        }
        if f.campo == 1 {
            let (d, q) = (x.hypot(y), f.a.min(1.0) * 0.9);
            if d > q { let k = q * r.n().sqrt() / d; x *= k; y *= k; }
        }
        let e = &mut self.e[i];
        (e.x, e.y, e.a) = (x, y, an);
    }
    fn genera(&mut self, f: &Fo) {
        let caso = std::mem::replace(&mut self.r, Dado(self.seme));
        let a = f.a;
        self.ce.clear();
        for i in 0..f.centri {
            // il piu' lontano dagli altri fra otto tentativi
            let (mut b, mut m) = ([0.0; 2], f32::MIN);
            for _ in 0..8 {
                let l = limiti(f, i);
                let (x, y) = (l[0] + (l[2] - l[0]) * (0.1 + 0.8 * self.r.n()), l[1] + (l[3] - l[1]) * (0.1 + 0.8 * self.r.n()));
                let d = self.ce.iter().fold(9f32, |q, c| q.min((c.x - x).hypot(c.y - y))) - if f.campo == 1 && x.hypot(y) > 0.8 * a.min(1.0) { 5.0 } else { 0.0 };
                if d > m { m = d; b = [x, y]; }
            }
            let r = &mut self.r;
            self.ce.push(Centro { x: b[0], y: b[1], tx: b[0], ty: b[1], f: r.n() * TAU, s: if r.n() < 0.5 { -1.0 } else { 1.0 }, q: 0.16 + 0.3 * r.n(), xx: b[0], yy: b[1] });
        }
        let (quanti, raggio, ..) = FM[f.fan];
        let mut n = ((quanti * f.quan * (a / 1.78).clamp(0.35, 1.4)).round() as usize).clamp(4, NM);
        if f.fan == MEMBRANA {
            self.gx = ((n as f32 * a).sqrt().round() as usize).max(4);
            self.gy = ((self.gx as f32 / a).round() as usize).min(NM / self.gx).max(4);
            n = self.gx * self.gy;
        }
        self.e.clear();
        self.e.resize(n, El::default());
        for i in 0..n {
            let r = &mut self.r;
            self.e[i] = El { u: r.n(), r: raggio * (1.0 + f.vari * (r.n().powi(2) * 2.2 - 0.55)), sp: 0.6 + 0.8 * r.n(), vi: r.n(), av: (r.n() - 0.5) * 2.0, ..Default::default() };
            self.semina(f, i);
            if f.fan == MEMBRANA {
                let e = &mut self.e[i];
                e.hx = 1.08 * a * (2.0 * (i % self.gx) as f32 / (self.gx - 1) as f32 - 1.0);
                e.hy = 1.08 * (2.0 * (i / self.gx) as f32 / (self.gy - 1) as f32 - 1.0);
                (e.x, e.y) = (e.hx, e.hy);
            }
        }
        self.r = caso;
    }
    /// il kick agisce sul comportamento, non solo sull'immagine
    fn impulso(&mut self, kck: usize) {
        let k = if kck == 4 { self.tur[0] += 1; 1 + (self.tur[0] - 1) % 3 } else { kck };
        if k == 0 { return; }
        self.imp = 1.0;
        if k == 2 { self.dis = 1.0; }
        if k == 3 {
            let q = if self.r.n() < 0.5 { -1.0 } else { 1.0 } * (0.6 + self.r.n() * 1.4);
            for e in &mut self.e { e.a += q * (0.5 + e.u); }
        }
    }
    fn accento(&mut self, snr: usize) {
        if self.te < 0.35 || snr == 0 { return; }
        self.te = 0.0;
        let k = if snr == 4 { self.tur[1] += 1; 1 + (self.tur[1] - 1) % 3 } else { snr };
        match k {
            1 => self.perm = (self.perm + 1) % 3,
            2 => self.contx = 1 + self.r.i(5),
            _ => for c in &mut self.ce { c.tx = (self.r.n() * 1.7 - 0.85) * self.asp; c.ty = self.r.n() * 1.7 - 0.85; },
        }
    }
    /// tinta 0 = fondo (filo scuro), 1..4 = palette; lo stacco stringe le sfumature in salti
    fn tinta(&self, f: &Fo, e: f32, d: f32, dir: f32, x: f32, y: f32) -> f32 {
        let t = match f.segue {
            0 => e,
            1 => d,
            2 => (dir / PI).rem_euclid(1.0),
            _ => 0.5 + 0.5 * noi((x * 1.1 * f.nsca + 3.0) as f64, (y * 1.1 * f.nsca) as f64, self.tn * 0.05 + (self.seme % 40) as f64),
        }.clamp(0.0, 0.999) * 2.999;
        let i = t as usize;
        let mut q = if f.sta >= 0.99 { 0.0 } else { ((t - i as f32 - 0.5) / (1.0 - f.sta) + 0.5).clamp(0.0, 1.0) };
        if i == 2 { q = if e > 0.86 { 1.0 } else { q * 0.25 }; }
        let p = (i + self.perm) % 3;
        1.0 + p as f32 + if i == 2 || p < 2 { q * (1.0 - f.sta) } else { 0.0 }
    }
    fn segno(&mut self, d: [f32; 9]) { if self.d.len() < CAP { self.d.push(d); } }
    #[allow(clippy::too_many_arguments)]
    fn linea(&mut self, orto: bool, [p, q]: [f32; 2], [v, t]: [f32; 2], b: f32, c: f32, o: f32, s: f32) {
        if !orto { self.segno([p, q, v, t, b, 0.0, c, o, s]); return; }
        let m = if (v - p).abs() > (t - q).abs() { [v, q] } else { [p, t] };
        self.segno([p, q, m[0], m[1], 0.0, 0.0, c, o, s]);
        self.segno([m[0], m[1], v, t, 0.0, 0.0, c, o, s]);
    }

    /// un passo di simulazione, coi suoi segni: `e` = fotogrammi a 60
    fn processo(&mut self, f: &Fo, e: f32) {
        let (a, fan, n) = (f.a, f.fan, self.e.len());
        let (_, _, naturale, opaco) = FM[fan];
        let (ra, er) = (f.rag, f.err);
        let v0 = f.vel * (1.0 + self.imp * f.imp * 2.2) * e * 0.0042;
        let k = if self.contx > 0 { self.contx } else if f.cont > 0 { f.cont } else { naturale };
        let fz = f.forz * e;
        let op = 1.0 - (1.0 - (opaco * f.opa).min(0.95)).powf(e);
        for c in &mut self.ce {
            c.x += (c.tx - c.x) * 0.02 * e;
            c.y += (c.ty - c.y) * 0.02 * e;
            c.f = (c.f + 0.004 * e) % (TAU * 5.0);
            c.xx = c.x + c.f.sin() * 0.07;
            c.yy = c.y + (c.f * 0.8).cos() * 0.07;
        }
        // contatti: griglia di ricerca grande quanto due raggi
        self.coppie.clear();
        if (fan != SINAPSI && fan != MEMBRANA) || (fan == SINAPSI && f.cont > 0 && f.cont != 6) {
            let cs = self.e.iter().fold(0.02f32, |m, q| m.max(q.r * ra)) * 2.0;
            let (gx, gy) = ((2.6 * a / cs).ceil() as i32 + 1, (2.6 / cs).ceil() as i32 + 1);
            self.griglia.clear();
            self.griglia.resize((gx * gy) as usize, -1);
            'tutti: for i in 0..n {
                let q = self.e[i];
                let (p, r) = ((((q.x + 1.3 * a) / cs) as i32).clamp(0, gx - 1), (((q.y + 1.3) / cs) as i32).clamp(0, gy - 1));
                for y in (r - 1).max(0)..=(r + 1).min(gy - 1) { for x in (p - 1).max(0)..=(p + 1).min(gx - 1) {
                    let mut j = self.griglia[(y * gx + x) as usize];
                    while j >= 0 {
                        let z = self.e[j as usize];
                        let (dx, dy, s) = (z.x - q.x, z.y - q.y, (q.r + z.r) * ra);
                        let d2 = dx * dx + dy * dy;
                        if d2 < s * s && d2 > 1e-9 && (f.campo != 3 || i % 3 == j as usize % 3) {
                            self.coppie.push((i as u32, j as u32, dx, dy, d2.sqrt(), s));
                            if self.coppie.len() >= 5000 { break 'tutti; }
                        }
                        j = self.dopo[j as usize];
                    }
                } }
                let h = (r * gx + p) as usize;
                self.dopo[i] = self.griglia[h];
                self.griglia[h] = i as i32;
            }
        }
        let coppie = std::mem::take(&mut self.coppie);
        let tir = (if fan == FASCI { 2600.0 } else { 7000.0 } / coppie.len().max(1) as f32).min(1.0);
        for &(i, j, dx, dy, d, s) in &coppie {
            let (i, j) = (i as usize, j as usize);
            let q = 1.0 - d / s;
            let an = dy.atan2(dx);
            let (mut p, mut z) = (self.e[i], self.e[j]);
            match k {
                1 => { p.a += 0.035 * fz * if p.u < 0.5 { -1.0 } else { 1.0 }; z.a += 0.035 * fz * if z.u < 0.5 { -1.0 } else { 1.0 }; }
                2 => {
                    let m = q * 0.010 * fz / d * 0.5 * s;
                    (p.x, p.y, z.x, z.y) = (p.x - dx * m, p.y - dy * m, z.x + dx * m, z.y + dy * m);
                    p.a += (an + PI - p.a).sin() * 0.03 * fz;
                    z.a += (an - z.a).sin() * 0.03 * fz;
                }
                3 => { let m = (z.a - p.a).sin() * 0.05 * fz; p.a += m; z.a -= m; }
                4 => p.a += (an - p.a).sin() * 0.05 * fz,
                5 => { p.a += (an + FRAC_PI_2 - p.a).sin() * 0.06 * fz; z.a += (an - FRAC_PI_2 - z.a).sin() * 0.06 * fz; }
                _ => {}
            }
            (self.e[i], self.e[j]) = (p, z);
            if fan == CRESCITA || fan == SINAPSI || self.r.n() > tir { continue; }
            let co = self.e[(i * 7 + j) % n].u;
            let buio = self.e[(i + j * 13) % n].u < f.scu;
            let c = if buio { 0.0 } else { self.tinta(f, co, d / s, an, p.x, p.y) };
            let o = op * if buio { 0.8 } else { 1.0 } / tir.sqrt();
            match fan {
                0 | NUCLEI => self.linea(f.orto, [p.x, p.y], [z.x, z.y], f.cur * (p.u * 2.0 - 1.0), c, o, 0.5 + 1.1 * q),
                // l'arco di ognuno che sta dentro l'altro
                1 => for (m, w, mi, ni, z0) in [(p, z, i, j, an), (z, p, j, i, an + PI)] {
                    let (a1, b1) = (m.r * ra, w.r * ra);
                    let v = (d * d + a1 * a1 - b1 * b1) / (2.0 * d * a1);
                    if v >= 1.0 || v <= -1.0 { continue; }
                    let h = v.acos();
                    if f.orto {
                        let g = a1 * 0.9;
                        self.segno([m.x - g, m.y - g, m.x + g, m.y - g, 0.0, 0.0, c, o, 1.0]);
                        self.segno([m.x + g, m.y - g, m.x + g, m.y + g, 0.0, 0.0, c, o, 1.0]);
                    } else { let k = self.e[(mi * 3 + ni) % n].u; self.segno([m.x, m.y, a1 * (1.0 - 0.25 * f.cur.abs() * k), z0 - h, 2.0 * h, 1.0, c, o, 0.6 + q]); }
                },
                // due segmenti che si toccano: fili tesi da uno all'altro
                _ => {
                    let (l1, l2) = (p.r * ra * 1.35, z.r * ra * 1.35);
                    let (b1, b2) = (p.a * 0.5 + (p.av as f64 * self.tn * 0.6 % TAU as f64) as f32 + p.u * 9.0, z.a * 0.5 + (z.av as f64 * self.tn * 0.6 % TAU as f64) as f32 + z.u * 9.0);
                    for y in 0..3 {
                        let t1 = (self.tn * (0.35 + 0.5 * self.e[(i + y) % n].u) as f64 + (y as f32 * 2.1 + co * 9.0) as f64).sin() as f32;
                        let t2 = if co < 0.5 { t1 } else { -t1 };
                        let c = if buio { 0.0 } else { self.tinta(f, co, 0.5 + t1 * 0.5, an + b1, p.x, p.y) };
                        self.linea(f.orto, [p.x + b1.cos() * l1 * t1, p.y + b1.sin() * l1 * t1], [z.x + b2.cos() * l2 * t2, z.y + b2.sin() * l2 * t2], f.cur * 0.6, c, o, 0.8);
                    }
                }
            }
        }
        self.coppie = coppie;
        let t = self.tn * 0.35;
        let ns = f.nsca;
        if fan == MEMBRANA {
            let am = (0.10 + 0.16 * er) * (1.0 + self.imp * f.imp * 0.5);
            let (q, sm) = (1.25 * ns as f64, 1.0 - (-0.09 * e * f.vel0 - 0.01).exp());
            for z in &mut self.e {
                let (x, y) = (z.hx as f64 * q, z.hy as f64 * q);
                let g = noi(x, y, t * 0.5 + (self.seme % 50) as f64) * PI * 1.6;
                let m = am * (0.5 + 0.8 * noi(x + 9.0, y, self.tn * 0.14) + 0.5);
                let (mut ax, mut ay) = (z.hx + g.cos() * m * ra, z.hy + g.sin() * m * ra);
                if self.dis > 0.02 {
                    let d = z.hx.hypot(z.hy) + 0.05;
                    let g = (d * 7.0 - self.dis * 9.0).sin() * self.dis * 0.09 * f.imp;
                    ax += z.hx / d * g;
                    ay += z.hy / d * g;
                }
                z.x += (ax - z.x) * sm;
                z.y += (ay - z.y) * sm;
            }
            let (gx, gy) = (self.gx, self.gy);
            let a2 = a * 2.2 / gx as f32;
            for i in 0..n {
                let (c, q, p) = (i % gx, i / gx, self.e[i]);
                for (si, j) in [(c < gx - 1, i + 1), (q < gy - 1, i + gx), (c < gx - 1 && q < gy - 1 && p.u < 0.4, i + gx + 1)] {
                    if !si { continue; }
                    let z = self.e[j];
                    let (dx, dy) = (z.x - p.x, z.y - p.y);
                    let col = if self.e[(i * 3 + j) % n].u < f.scu * 0.8 { 0.0 } else { self.tinta(f, p.u, (dx.hypot(dy) / a2 * 0.55).min(0.99), dy.atan2(dx), p.x, p.y) };
                    self.linea(f.orto, [p.x, p.y], [z.x, z.y], f.cur * (p.u - 0.5) * 1.5, col, op, 0.6 + 0.9 * z.u);
                }
            }
            return;
        }
        let (cresce, scia) = (fan == CRESCITA, fan == SINAPSI || fan == CRESCITA);
        for i in 0..n {
            let l = if f.campo > 1 { limiti(f, i) } else { [-a, -1.0, a, 1.0] };
            let mut q = self.e[i];
            let (ox, oy) = (q.x, q.y);
            if er > 0.0 {
                let k = 1.7 * ns;
                q.a += noi((q.x * k + if cresce { 0.0 } else { q.u * 3.0 }) as f64, (q.y * k) as f64, t + (q.u * if cresce { 0.6 } else { 5.0 }) as f64) * er * if cresce { 0.09 } else { 0.055 } * e;
            }
            let ce = self.ce[i % self.ce.len()];
            if fan == SINAPSI {
                // due sensori: girano verso lo stimolo o lo fuggono
                let (mut sl, mut sr) = (0.0, 0.0);
                let ((s1, c1), (s2, c2)) = ((q.a + 0.6).sin_cos(), (q.a - 0.6).sin_cos());
                for c in &self.ce {
                    sl += 1.0 / (0.02 + (q.x + c1 * 0.05 - c.xx).powi(2) + (q.y + s1 * 0.05 - c.yy).powi(2));
                    sr += 1.0 / (0.02 + (q.x + c2 * 0.05 - c.xx).powi(2) + (q.y + s2 * 0.05 - c.yy).powi(2));
                }
                q.a += ((sl - sr) / (sl + sr) * if q.u < 0.62 { 1.9 } else { -1.1 } * (0.6 + q.sp * 0.5)).clamp(-0.16, 0.16) * e;
            }
            if fan == NUCLEI {
                let (dx, dy) = (ce.xx - q.x, ce.yy - q.y);
                let d = dx.hypot(dy) + 1e-4;
                q.a += (dy.atan2(dx) + if d > ce.q * (0.35 + q.u) { 0.0 } else { ce.s * FRAC_PI_2 * 1.05 } - q.a).sin() * 0.075 * e;
                if self.e[(i * 5) % n].u < 0.16 { let c = self.tinta(f, q.u, d / 0.6, dy.atan2(dx), q.x, q.y); self.linea(f.orto, [ce.xx, ce.yy], [q.x, q.y], f.cur * 0.7 * ce.s, c, op * 0.45, 0.6); }
            }
            let v = v0 * q.sp * match fan { SINAPSI => 1.5, CRESCITA => 1.35, _ => 1.0 };
            let an = if f.orto { (q.a / FRAC_PI_2).round() * FRAC_PI_2 } else { q.a };
            q.x += an.cos() * v;
            q.y += an.sin() * v;
            if self.dis > 0.02 {
                let (dx, dy) = (q.x - ce.xx, q.y - ce.yy);
                let g = self.dis * 0.012 * f.imp * e / (dx.hypot(dy) + 0.08) * 0.5;
                q.x += dx * g;
                q.y += dy * g;
            }
            let mut salto = false;
            if f.campo == 1 {
                let (r, d) = (a.min(1.0) * 0.93, q.x.hypot(q.y));
                if d > r {
                    salto = true;
                    let z = if f.bordo { r / d } else { -r / d * 0.99 };
                    q.x *= z;
                    q.y *= z;
                    if f.bordo { q.a = (-q.y).atan2(-q.x) + (self.r.n() - 0.5) * 1.8; }
                }
            } else {
                for z in 0..2 {
                    let (p, lo, hi) = (if z == 1 { &mut q.y } else { &mut q.x }, l[z], l[z + 2]);
                    if (lo..=hi).contains(p) { continue; }
                    salto = true;
                    let sotto = *p < lo;
                    *p = if sotto == f.bordo { lo } else { hi };
                    if f.bordo { q.a = if z == 1 { -q.a } else { PI - q.a }; }
                }
            }
            q.a %= 2.0 * TAU;
            if cresce { q.vi -= 0.0016 * e * (1.0 + self.imp * 0.8) * (0.6 + q.u); }
            self.e[i] = q;
            if cresce && (q.vi <= 0.0 || salto) { self.semina(f, i); self.e[i].vi = 1.0; continue; }
            if !scia || salto { continue; }
            let lu = if cresce { q.vi } else { 1.0 };
            let c = if self.e[(i * 11 + 3) % n].u < f.scu * 0.7 { 0.0 } else { self.tinta(f, q.u, if cresce { 1.0 - lu } else { 0.5 + 0.5 * q.a.sin() }, q.a, q.x, q.y) };
            let sp = if cresce { 0.4 + 2.2 * lu * self.e[(i * 3) % n].u } else { 0.6 + 1.3 * q.u };
            self.linea(f.orto, [ox, oy], [q.x, q.y], 0.0, c, (opaco * f.opa * 1.4).min(0.95), sp);
        }
    }
    /// gli elementi veri e propri, solo nello strato fresco
    fn elementi(&mut self, f: &Fo) {
        if f.ele == 0 { return; }
        for i in 0..self.e.len() {
            let e = self.e[i];
            let (q, punti) = (if f.ele == 2 { 0.006 } else { e.r * f.rag }, f.ele == 2);
            self.segno(if f.orto { [e.x - q, e.y, e.x + q, e.y, 0.0, 0.0, 1.0 + e.u * 2.9, 0.5, if punti { 4.0 } else { 1.0 }] } else { [e.x, e.y, q, 0.0, TAU, 1.0, 1.0 + e.u * 2.9, 0.45, if punti { 2.5 } else { 0.9 }] });
        }
    }
}

/// ogni campo ha i suoi limiti: tutto lo schermo (e il cerchio), una fascia, tre pannelli
fn limiti(f: &Fo, i: usize) -> [f32; 4] {
    let (a, k) = (f.a, (i % 3) as f32);
    match f.campo {
        2 => if a > 1.0 { [-a, -0.45, a, 0.45] } else { [-a * 0.5, -1.0, a * 0.5, 1.0] },
        3 => {
            let w = (2.0 * a - 0.08) / 3.0;
            if a > 1.0 { [-a + 0.08 + k * w + 0.03, -0.86, -a + (k + 1.0) * w - 0.03, 0.86] } else { [-a * 0.88, -0.94 + k * 0.64, a * 0.88, -0.94 + k * 0.64 + 0.58] }
        }
        _ => [-a, -1.0, a, 1.0],
    }
}

fn eff(c: &Comune<D>, k: &str) -> f32 {
    let (m, z) = (c.mm(k), c.zg(k));
    match k {
        "rag" => z * (1.0 + m * 0.8),
        "vel" => z * (1.0 + m * 2.5),
        "opa" => z * (1.0 + m * 2.0),
        "fre" => z + m * 1.4,
        "cur" => z + m * if z < 0.0 { -1.2 } else { 1.2 },
        "th" => z * (1.0 + m * 2.2),
        "err" => z + m * 2.0,
        "scu" => (z + m * 0.5).min(0.9),
        "ril" => z + m * 1.5,
        "lumi" => z * (1.0 + m * 0.6),
        "zoom" => z * (1.0 + m * 0.4),
        "rol" => z + m * 30.0,
        "abe" => z + m * 14.0,
        "bag" => z + m * 0.9,
        "dof" => z + m * 0.8,
        _ => z,
    }
}

/// `pi` il disegno che resta, `vi` lo strato fresco, `ex` l'esposizione
struct Ch { c: Comune<D>, m: Mondo, pi: Tx, vi: Tx, ex: [Tx; 2], ub: wgpu::Buffer, vb: wgpu::Buffer }

struct Segni { p: wgpu::RenderPipeline, ob: wgpu::RenderPipeline, bgl: wgpu::BindGroupLayout }
impl Segni {
    fn new(d: &wgpu::Device) -> Self {
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("processi"), entries: &[ub(0, true)] });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("processi"), source: wgpu::ShaderSource::Wgsl(SH_SEGNI.into()) });
        let sopra = wgpu::BlendFactor::OneMinusSrcAlpha;
        let p = trio::pipeline(d, "processi", &m, &pl, ("vs", "fs"), 36, &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32], F16, sopra);
        let ob = trio::pipeline(d, "processi oblio", &m, &pl, ("vs_ob", "fs_ob"), 0, &[], F16, sopra);
        Self { p, ob, bgl }
    }
}

fn passi() -> Vec<crate::pagina::Passo> {
    let mut v = trio::passi();
    v.push(passo("fs_ex", &[SU, SH_EX], 2, F16));
    v.push(passo("fs_cl", &[SU, SH_CL], 3, OUTF));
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
        let _ = std::thread::Builder::new().name("shader processi".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Segni::new(&dev))); });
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
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Processi, ear: &[f32; 4], t: f32, out_res: (u32, u32)) {
        let Some((kit, segni)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let tela = || mk(device, dis.0, dis.1, F16);
        let Ch { c, m, pi, vi, ex, ub: ubuf, vb } = self.chans.entry(ch).or_insert_with(|| {
            let mut c = Comune::new(device, p, ch, t, dis, &TARGETS, &STRUT);
            let seme = (c.caso.n() * 1e9) as u32;
            let e = || mk(device, 1, 1, F16);
            Ch { c, m: Mondo::new(seme), pi: tela(), vi: tela(), ex: [e(), e()], ub: buf(device, "processi", 512, wgpu::BufferUsages::UNIFORM), vb: buf(device, "processi", CAP * 36, wgpu::BufferUsages::VERTEX) }
        });
        if (pi.w, pi.h) != dis { (*pi, *vi) = (tela(), tela()); m.pulisci = true; m.avvio = 1.0; }
        let pas = c.passo(device, p, ear, t, dis, &self.spettro, FANTASIE, None);
        let (s, v) = (pas.s, pas.v);
        let (w, h) = (dis.0 as f32, dis.1 as f32);
        let (asp, u1) = (w / h, w.min(h) / 1080.0);
        let orto = p.g("orto") > 0.0;
        let u = |k: &str| p.g(k) as usize;
        let f = Fo {
            fan: c.fan, a: asp, quan: p.g("quan"), vari: p.g("vari"), disp: u("disp"), campo: u("campo"), bordo: u("bordo") > 0, centri: u("centri"), orto,
            cont: u("cont"), forz: p.g("forz"), nsca: p.g("nsca"), imp: p.g("imp"), vel0: p.g("vel"), rag: eff(c, "rag"), vel: eff(c, "vel"), err: eff(c, "err"), ele: u("ele"),
            segue: u("segue"), sta: p.g("stac"), scu: eff(c, "scu"), opa: eff(c, "opa"), cur: eff(c, "cur"),
        };
        let prima = m.asp;
        m.asp = asp;
        if pas.nuovo || prima == 0.0 {
            m.seme = (m.r.n() * 1e9) as u32;
            m.genera(&f);
            (m.avvio, m.pulisci, m.contx) = (1.0, true, 0);
        } else if pas.cambi > 0 || (prima - asp).abs() > 0.01 {
            m.genera(&f);
            // un preset riparte da foglio bianco, un cursore solo continua sul disegno
            if pas.cambi > 1 { (m.avvio, m.pulisci) = (1.0, true); }
        }
        m.te += s;
        m.tn += v as f64;
        if p.g("srot") > 0.0 && !orto { m.giro = (m.giro + v * p.g("gvel").to_radians()) % TAU; }
        m.imp *= (-s * 5.0).exp();
        m.dis *= (-s * 3.0).exp();
        // kick dal vivo, o l'orologio quando non c'e' audio
        let (kck, snr, acc) = (u("kck"), u("snr"), p.g("acc") as u32);
        if pas.kick {
            m.impulso(kck);
            c.cb += 1;
            if acc > 0 && c.cb % (acc * 4) == 0 { m.accento(snr); }
        }
        if !c.audio && acc > 0 && c.orologio(v, p.g("bat"), false) {
            c.cb += 1;
            if c.cb % acc == 0 { m.impulso(kck); }
            if c.cb % (acc * 4) == 0 { m.accento(snr); }
        }
        if c.comando(p, 0) { m.impulso(if kck == 0 { 1 } else { kck }); }
        if c.comando(p, 1) { m.te = 9.0; m.accento(if snr == 0 { 4 } else { snr }); }
        // all'inizio il disegno corre, cosi' lo schermo non resta vuoto
        m.d.clear();
        let nn = if m.avvio > 0.0 { 5 } else { 1 };
        m.avvio -= s;
        if v > 0.0 { for _ in 0..nn { m.processo(&f, (v * 60.0).min(2.5)); } }
        let n = m.d.len() as u32;
        m.elementi(&f);
        let n2 = m.d.len() as u32;

        let col = c.colori(p);
        let hl = 0.4 * 300f32.powf(p.g("mem"));
        let obl = c.mm("obl");
        let k = if p.g("mem") > 0.995 { 0.0 } else { 1.0 - 0.5f32.powf(v / hl) } + if obl > 0.0 { 1.0 - (-s * obl * 5.0).exp() } else { 0.0 };
        let fondo = col[0];
        let mut dati = vec![];
        for (z, k) in [(fondo, k.min(1.0)), ([0.0; 3], 1.0 - (-s * 11.0).exp())] {
            dati.extend([asp, h / 2.0, eff(c, "th") * u1, 0.0, z[0], z[1], z[2], k]);
            for q in &col { dati.extend([q[0], q[1], q[2], 0.0]); }
            dati.resize(dati.len().next_multiple_of(64), 0.0);
        }
        queue.write_buffer(ubuf, 0, bytemuck::cast_slice(&dati));
        if n2 > 0 { queue.write_buffer(vb, 0, bytemuck::cast_slice(&m.d)); }
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &segni.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: ubuf, offset: 0, size: wgpu::BufferSize::new(112) }) }] });
        let carica = if m.pulisci { wgpu::LoadOp::Clear(wgpu::Color { r: fondo[0] as f64, g: fondo[1] as f64, b: fondo[2] as f64, a: 1.0 }) } else { wgpu::LoadOp::Load };
        let nuovo_foglio = std::mem::take(&mut m.pulisci);
        for (i, (tela, carica, n)) in [(&*pi, carica, n), (&*vi, wgpu::LoadOp::Load, n2)].into_iter().enumerate() {
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("processi"), color_attachments: &[at(&tela.view, carica)], ..Default::default() });
            r.set_bind_group(0, &bg, &[i as u32 * 256]);
            r.set_pipeline(&segni.ob);
            r.draw(0..4, 0..1);
            r.set_pipeline(&segni.p);
            r.set_vertex_buffer(0, vb.slice(..));
            r.draw(0..VERT, 0..n);
        }
        // trecce bianche: con un bianco in palette i fili restano bianchi
        let bia = f.fan != 1 && f.fan != FASCI && p.col[..5].iter().any(|x| x.iter().all(|y| *y > 140.0 / 255.0));
        kit.pass(g, EX, &ex[1].view, &[&pi.view, &ex[0].view], &[if nuovo_foglio && prima == 0.0 { 1.0 } else { 1.0 - (-s * 2.5).exp() }, 0.0, 0.0, 0.0]);
        ex.swap(0, 1);
        kit.pass(g, CL, c.aa(), &[&pi.view, &vi.view, &ex[0].view], &[eff(c, "fre") * if f.ele > 0 { 1.4 } else { 1.0 }, eff(c, "ril"), u1 * 1.2 / w, u1 * 1.2 / h, c.zg("espo"), if bia { 0.0 } else { 0.6 }, 0.0, 0.0]);
        let dritto = |a: f32| if orto { (a / FRAC_PI_2).round() * FRAC_PI_2 } else { a };
        let q = c.mm("scossa") * 0.06;
        let (lim, spec) = (c.zg("lim"), p.g("spec"));
        let k = Coda {
            spec: if orto { spec.min(3.0) } else { spec }, asp, abe: eff(c, "abe"), bag: eff(c, "bag"), lumi: eff(c, "lumi"), mac: 0.0, lim: if bia { lim.max(0.8) } else { lim },
            dof: eff(c, "dof"), ruo: dritto(c.zg("ruo").to_radians()), so: 0.15, zo: eff(c, "zoom") * (1.0 + 0.4 * p.g("avv") * (1.0 - (c.tl * 0.2).cos() as f32)), ro: dritto(m.giro + eff(c, "rol").to_radians()),
            j: [c.zg("cx") + (m.r.n() - 0.5) * q, c.zg("cy") + (m.r.n() - 0.5) * q], k: [0.0; 3],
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

    fn fo(fan: usize) -> Fo {
        Fo { fan, a: 16.0 / 9.0, quan: 1.0, vari: 0.6, disp: 0, campo: 0, bordo: false, centri: 5, orto: false, cont: 0, forz: 1.0, nsca: 1.0, imp: 1.0, vel0: 1.0, rag: 1.0, vel: 1.0, err: 0.4, ele: 0, segue: 1, sta: 0.35, scu: 0.3, opa: 1.0, cur: 0.3 }
    }
    #[test]
    fn parametri() {
        let mut p = Processi::default();
        p.apply(&json!({ "fan": 9, "rag": 0.1, "accento": true, "col": ["#ff0000"] }));
        assert_eq!((p.g("fan"), p.g("rag"), p.cmd), (6.0, 0.3, [0, 1, 0, 0]));
        let mut q = Processi::default();
        q.apply(&p.json());
        assert_eq!((q.v, q.col, q.colb), (p.v, p.col, p.colb));
        for k in STRUT { Processi::ix(k); }
        for t in &TARGETS[1..] { assert!(["obl", "scossa"].contains(t) || PARAMS.iter().any(|p| p.0 == *t), "{t}"); }
    }
    #[test]
    fn shader_validi() {
        trio::valida("segni", SH_SEGNI);
        for p in passi() { trio::valida(p.fs, &p.src); }
    }
    /// ogni fantasia, coi campi, le partenze e i contatti: numeri sempre buoni e dentro lo schermo
    #[test]
    fn processi_nei_limiti() {
        for fan in 0..7 { for giro in 0..6 {
            let mut f = fo(fan);
            (f.campo, f.disp, f.cont, f.bordo, f.orto) = (giro % 4, giro, giro, giro % 2 == 1, giro == 5);
            if giro == 4 { (f.quan, f.rag, f.vel) = (3.0, 2.5, 4.0); }
            let mut m = Mondo::new(7);
            m.asp = f.a;
            m.genera(&f);
            let mut segni = 0;
            for k in 0..90 { m.d.clear(); m.tn += 0.016; m.te = 9.0; if k % 9 == 0 { m.impulso(4); m.accento(4); } m.processo(&f, 1.0); segni += m.d.len(); }
            assert!(segni > 0, "{fan} {giro}: niente segni");
            assert!(m.d.iter().flatten().all(|x| x.is_finite()), "{fan} {giro}");
            assert!(m.e.iter().all(|e| e.x.abs() < 3.0 && e.y.abs() < 2.2), "{fan} {giro}");
            assert!(m.d.iter().all(|d| (0.0..=4.0).contains(&d[6])), "{fan} {giro}");
        } }
    }
}
