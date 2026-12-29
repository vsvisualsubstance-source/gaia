//! Finale comune a Tessuto Micelio e Tavole (28/12/2026): le due pagine finiscono con gli stessi passaggi. Blur, scia
//! e mosh, separazione RGB, bagliore, colore. La scia conta lo scarto dal fondo, quindi va bene anche sui fondi chiari.
//! Le due pagine usano gli stessi nomi per i cursori: i valori si leggono per nome.

use crate::catena::{F16, OUTF};
use crate::pagina::{self, mk, Ctx, Kit, Tx};

/// A quadro, B la scia di prima: conta lo scarto dal fondo; col mosh i blocchi si trascinano
const SH_SCIA: &str = r#"
struct U { rx: f32, ry: f32, dec: f32, zo: f32, ro: f32, asp: f32, mos: f32, mosb: f32, sl: f32, z0: f32, z1: f32, z2: f32, fo: vec4<f32> };
@fragment fn fs_scia(i: VOut) -> @location(0) vec4<f32> {
    let a = vec2<f32>(u.asp, 1.0);
    let k = cos(u.ro);
    let s = sin(u.ro);
    let p = mat2x2<f32>(k, s, -s, k) * ((i.uv - 0.5) * a) / u.zo / a + 0.5;
    let g = bg(i.uv);
    var c = tx(A, smp, i.uv).rgb - g;
    var q = (tx(B, smp, p).rgb - bg(p)) * step(abs(p.x - 0.5), 0.5) * step(abs(p.y - 0.5), 0.5) * u.dec;
    q -= sign(q) * min(abs(q), vec3<f32>(0.0008));
    if (dot(q, q) > dot(c, c)) { c = q; }
    c += g;
    if (u.mos > 0.0) {
        let b = floor(i.pos.xy / u.mosb);
        let z = floor(b / vec2<f32>(9.0, 4.0));
        let t = floor(u.sl * 0.7 + h2(z) * 7.0);
        if (0.75 * h2(z + t * 3.1) + 0.25 * h2(b + t) < u.mos * 0.8) {
            let m = vec2<f32>(h2(z + t + 5.0) - 0.5, (h2(z + t + 9.0) - 0.5) * 0.35);
            c = mix(c, tx(B, smp, i.uv + m * u.mosb * 0.35 / vec2<f32>(u.rx, u.ry)).rgb, 0.955);
        }
    }
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
"#;
/// rosso da una parte, blu dall'altra: lo scarto cambia lungo l'immagine
const SH_SEP: &str = r#"
struct U { dx: f32, dy: f32, ir: f32, tt: f32, sf: f32 };
fn n(p: vec2<f32>) -> f32 { let i = floor(p); var f = p - i; f = f * f * (3.0 - 2.0 * f); return mix(mix(h2(i), h2(i + vec2<f32>(1.0, 0.0)), f.x), mix(h2(i + vec2<f32>(0.0, 1.0)), h2(i + 1.0), f.x), f.y); }
@fragment fn fs_sep(i: VOut) -> @location(0) vec4<f32> {
    let e = vec2<f32>(u.dx, u.dy) * max(0.0, 1.0 + u.ir * (1.9 * pow(n(i.uv * vec2<f32>(3.2, 4.0) + u.tt), 3.0) - 0.6));
    var c = vec3<f32>(0.0);
    for (var k = 0; k < 9; k++) {
        let t = f32(k) / 8.0;
        let x = mix(0.5, mix(0.15, 1.0, t), u.sf);
        c += min(vec3<f32>(tx(A, smp, i.uv - e * x).r, tx(A, smp, i.uv - e * mix(0.05, mix(-0.45, 0.65, t), u.sf)).g, tx(A, smp, i.uv + e * x).b), vec3<f32>(6.0));
    }
    return vec4<f32>(c / 9.0, 1.0);
}
"#;
const SH_DIR: &str = r#"
struct U { rx: f32, ry: f32, R: f32, tp: f32, an: f32 };
@fragment fn fs_dir(i: VOut) -> @location(0) vec4<f32> {
    let r = vec2<f32>(u.rx, u.ry);
    var c = vec3<f32>(0.0);
    var w = 0.0;
    for (var k = 0; k < 48; k++) {
        let t = (f32(k) - 23.5) / 23.5;
        let g = 1.0 - 0.6 * t * t;
        let q = select((i.uv - 0.5) * 2.2 * t * u.R * r / min(r.x, r.y), vec2<f32>(cos(u.an), sin(u.an)) * t * u.R, u.tp < 1.5);
        c += g * min(tx(A, smp, i.uv + q / r).rgb, vec3<f32>(6.0));
        w += g;
    }
    return vec4<f32>(c / w, 1.0);
}
"#;
const SH_COPIA: &str = "struct U { z: f32 };\n@fragment fn fs_copia(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(tx(A, smp, i.uv).rgb, 1.0); }\n";
const SH_GIU: &str = r#"
struct U { dx: f32, dy: f32, th: f32 };
@fragment fn fs_giu(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    for (var y = 0; y < 2; y++) { for (var x = 0; x < 2; x++) { c += min(tx(A, smp, i.uv + (vec2<f32>(f32(x), f32(y)) - 0.5) * vec2<f32>(u.dx, u.dy) * 2.0).rgb, vec3<f32>(4.0)); } }
    c *= 0.25;
    let m = max(c.r, max(c.g, c.b));
    return vec4<f32>(c * max(m - u.th, 0.0) / max(m, 1e-4) * select(1.0, 1.4, u.th > 0.0), 1.0);
}
"#;
const SH_BLUR: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_blur(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    var w = 0.0;
    for (var k = -8; k <= 8; k++) { let g = exp(-f32(k * k) / 22.0); c += g * tx(A, smp, i.uv + vec2<f32>(u.dx, u.dy) * f32(k)).rgb; w += g; }
    return vec4<f32>(c / w, 1.0);
}
"#;
/// A quadro, B bagliore vicino, D bagliore largo
const SH_SHOW: &str = r#"
struct U { bag: f32, nucleo: f32, sat: f32, con: f32, lum: f32, tin: f32, sd: f32, im: f32, iq: f32, a: f32, b: f32, c: f32, tl: vec4<f32> };
@fragment fn fs_show(i: VOut) -> @location(0) vec4<f32> {
    var c = tx(A, smp, i.uv).rgb;
    if (u.bag > 0.0) { c += u.bag * (tx(B, smp, i.uv).rgb * 1.1 + tx(D, smp, i.uv).rgb * 1.3); }
    var m = max(c.r, max(c.g, c.b));
    let k = select(0.6 + 0.4 * (1.0 - exp(-(m - 0.6) / 0.4)), m, m < 0.6);
    c = c / max(m, 1e-6) * k;
    c = mix(c, vec3<f32>(k), u.nucleo * (1.0 - exp(-max(m - 1.0, 0.0) * 0.5)));
    c = max(hue(c, u.tin), vec3<f32>(0.0));
    c = max(mix(vec3<f32>(dot(c, vec3<f32>(0.3, 0.59, 0.11))), c, u.sat), vec3<f32>(0.0));
    c = inverti(pow(c, vec3<f32>(u.con)) * u.lum);
    m = max(c.r, max(c.g, c.b));
    if (m > 1.0) { c /= m; }
    c = bia(c, u.tl.w, u.tl.rgb);
    return vec4<f32>(c + (h1(dot(i.pos.xy, vec2<f32>(1.37, 113.7)) + u.sd) - 0.5) / 255.0, 1.0);
}
"#;
const SCIA: usize = 0;
const SEP: usize = 1;
const DIR: usize = 2;
const COPIA: usize = 3;
pub const GIU: usize = 4;
pub const BLUR: usize = 5;
const SHOW: usize = 6;
/// i passaggi, nell'ordine; nel Kit di chi li usa stanno in fila da `base`. `fondo` e' la funzione `bg(uv)` dello
/// shader, `tex` quante texture legge la scia (3 se il fondo e' la texture D)
pub fn passi(fondo: &str, tex: usize) -> [pagina::Passo; 7] {
    let p = pagina::passo;
    [p("fs_scia", &[SH_SCIA, fondo], tex, F16), p("fs_sep", &[SH_SEP], 1, F16), p("fs_dir", &[SH_DIR], 1, F16), p("fs_copia", &[SH_COPIA], 1, F16), p("fs_giu", &[SH_GIU], 1, F16), p("fs_blur", &[SH_BLUR], 1, F16),
     p("fs_show", &[SH_SHOW, pagina::COLORE], 3, OUTF)]
}

/// quel che serve in un fotogramma: cursori mostrati, cursori scelti, spinta dell'audio
pub struct Fine<'a> {
    pub z: &'a dyn Fn(&str) -> f64, pub p: &'a dyn Fn(&str) -> f64, pub m: &'a dyn Fn(&str) -> f64,
    /// secondi del fotogramma, tempo della camera, giro di tinta, numero a caso
    pub s: f64, pub tcam: f64, pub gt: f64, pub sd: f64,
    pub fondo: [f64; 4],
    /// inversione: modo e quantita'
    pub im: f64, pub iq: f64,
    /// limite dei bianchi: il colore vivo della palette e il limite (1 = spento)
    pub bianchi: [f64; 4],
}

/// texture grandi quanto il quadro: la scena si disegna in `s`, il risultato sta in `out`
pub struct Chiusa { pub s: Tx, a: Tx, b: Tx, c: Tx, e: Tx, h: [Tx; 2], g: [Tx; 2], l: [Tx; 2], pub out: Tx, memoria: bool }
impl Chiusa {
    pub fn new(d: &wgpu::Device, (w, h): (u32, u32)) -> Self {
        let m = |k: u32| mk(d, (w / k).max(4), (h / k).max(4), F16);
        let due = |k| [m(k), m(k)];
        Self { s: m(1), a: m(1), b: m(1), c: m(1), e: m(1), h: due(4), g: due(4), l: due(16), out: mk(d, w, h, OUTF), memoria: false }
    }
    /// `bg`: la texture del fondo, per chi l'ha
    pub fn finisci(&mut self, kit: &mut Kit, g: &mut Ctx, base: usize, bg: Option<&Tx>, f: &Fine) {
        let mut fai = |g: &mut Ctx, k: usize, t: &Tx, x: &[&Tx], u: &[f64]| {
            let mut u: Vec<f32> = u.iter().map(|x| *x as f32).collect();
            u.resize(u.len().next_multiple_of(4), 0.0);
            let x: Vec<_> = x.iter().map(|x| &x.view).collect();
            kit.pass(g, base + k, &t.view, &x, &u);
        };
        let (z, p, mm, te) = (f.z, f.p, f.m, &*self);
        let di = |t: &Tx| (t.w as f64, t.h as f64);
        let (wf, hf) = di(&te.s);
        let (px, rad) = (wf.min(hf) / 1080.0, std::f64::consts::PI / 180.0);
        let mut src = &te.s;
        let sc = (z("scia") + mm("scia") * 0.6).min(0.985);
        let mo = if p("onm") > 0.0 { (z("mos") + mm("mos")).min(1.0) } else { 0.0 };
        let rb = if p("onb") > 0.0 { (z("blu") + mm("blu") * 28.0) * px } else { 0.0 };
        if rb > 0.3 {
            if p("blut") > 0.0 {
                let u = |r| [wf, hf, r, p("blut"), p("blua") * rad];
                fai(g, DIR, &te.c, &[src], &u(rb));
                fai(g, DIR, &te.e, &[&te.c], &u(rb * 0.12));
            } else if rb < 9.0 {
                fai(g, BLUR, &te.c, &[src], &[rb / 6.6 / wf, 0.0]);
                fai(g, BLUR, &te.e, &[&te.c], &[0.0, rb / 6.6 / hf]);
            } else {
                let q = rb / 26.4;
                let (w, h) = di(&te.h[0]);
                fai(g, GIU, &te.h[0], &[src], &[1.0 / wf, 1.0 / hf, 0.0]);
                fai(g, BLUR, &te.h[1], &[&te.h[0]], &[q / w, 0.0]);
                fai(g, BLUR, &te.h[0], &[&te.h[1]], &[0.0, q / h]);
                fai(g, COPIA, &te.e, &[&te.h[0]], &[0.0]);
            }
            src = &te.e;
        }
        let con_scia = sc > 0.01 || mo > 0.01;
        if con_scia {
            let k = f.s * 60.0;
            let mut u = vec![wf, hf, if te.memoria && sc > 0.01 { sc.powf(k) } else { 0.0 }, z("sciaz").powf(k), -z("sciar") * rad * k, wf / hf, if te.memoria { mo } else { 0.0 }, (z("mosb") * px).max(2.0), f.tcam * 2.0, 0.0, 0.0, 0.0];
            u.extend(f.fondo);
            let mut x = vec![src, &te.a];
            x.extend(bg);
            fai(g, SCIA, &te.b, &x, &u);
            src = &te.b;
        }
        let se = (z("sep") + mm("sep") * 28.0) * px;
        if se > 0.05 {
            let a = z("sepa") * rad;
            fai(g, SEP, &te.c, &[src], &[a.cos() * se / wf, -a.sin() * se / hf, z("sepv"), f.tcam * 0.11, if p("onb") > 0.0 { z("sfu") } else { 0.0 }]);
            src = &te.c;
        }
        // il bagliore parte dai tratti, non dal fondo
        let bag = z("bag") + mm("bag");
        if bag > 0.01 {
            let ((gw, gh), (lw, lh)) = (di(&te.g[0]), di(&te.l[0]));
            fai(g, GIU, &te.g[0], &[src], &[1.0 / wf, 1.0 / hf, 0.12]);
            fai(g, BLUR, &te.g[1], &[&te.g[0]], &[1.0 / gw, 0.0]);
            fai(g, BLUR, &te.g[0], &[&te.g[1]], &[0.0, 1.0 / gh]);
            fai(g, GIU, &te.l[0], &[&te.g[0]], &[1.0 / gw, 1.0 / gh, 0.0]);
            fai(g, BLUR, &te.l[1], &[&te.l[0]], &[1.0 / lw, 0.0]);
            fai(g, BLUR, &te.l[0], &[&te.l[1]], &[0.0, 1.0 / lh]);
        }
        fai(g, SHOW, &te.out, &[src, &te.g[0], &te.l[0]], &[if bag > 0.01 { bag } else { 0.0 }, z("nucleo"), z("sat"), z("contr"), z("lum"), (p("tinta") + f.gt + mm("tinta") * 120.0) * rad, f.sd, f.im, f.iq, 0.0, 0.0, 0.0, f.bianchi[0], f.bianchi[1], f.bianchi[2], f.bianchi[3]]);
        if con_scia { std::mem::swap(&mut self.a, &mut self.b); }
        self.memoria = con_scia;
    }
}
