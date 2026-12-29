//! Finale comune a Tessuto Wireframe e Cristalli (28/12/2026): le due pagine finiscono uguali. Bordi puliti,
//! profondita' di campo, bagliore, specchi e caleidoscopi, aberrazione, bitono, poi il mosh (i blocchi trascinano il
//! fotogramma di prima) e la dissolvenza quando la forma cambia.

use crate::catena::{F16, OUTF};
use crate::pagina::{self, mk, Ctx, Kit, Tx};

const SH_AA: &str = r#"
struct U { px: f32, py: f32 };
fn L(c: vec3<f32>) -> f32 { return sqrt(dot(min(c, vec3<f32>(1.0)), vec3<f32>(0.299, 0.587, 0.114))); }
fn T(p: vec2<f32>) -> vec3<f32> { return tx(A, smp, p).rgb; }
@fragment fn fs_aa(i: VOut) -> @location(0) vec4<f32> {
    let px = vec2<f32>(u.px, u.py);
    let m = tx(A, smp, i.uv);
    let a = L(T(i.uv - px));
    let b = L(T(i.uv + px * vec2<f32>(1.0, -1.0)));
    let c = L(T(i.uv + px * vec2<f32>(-1.0, 1.0)));
    let d = L(T(i.uv + px));
    let e = L(m.rgb);
    let lo = min(e, min(min(a, b), min(c, d)));
    let hi = max(e, max(max(a, b), max(c, d)));
    if (hi - lo < 0.06) { return m; }
    var g = vec2<f32>(-((a + b) - (c + d)), (a + c) - (b + d));
    let k = 1.0 / (min(abs(g.x), abs(g.y)) + max((a + b + c + d) * 0.03, 0.008));
    g = clamp(g * k, vec2<f32>(-6.0), vec2<f32>(6.0)) * px;
    let q1 = 0.5 * (T(i.uv - g / 6.0) + T(i.uv + g / 6.0));
    let q2 = q1 * 0.5 + 0.25 * (T(i.uv - g * 0.5) + T(i.uv + g * 0.5));
    let q = L(q2);
    return vec4<f32>(select(q2, q1, q < lo || q > hi), m.a);
}
"#;
/// profondita' di campo a disco; nell'alfa della scena c'e' la distanza dal piano di fuoco (0,5 = a fuoco)
const SH_DF: &str = r#"
struct U { R: f32, asp: f32 };
fn C(a: f32) -> f32 { if (a < 0.01) { return 1.0; } return clamp((abs(a - 0.5) - 0.02) * 3.4, 0.0, 1.0); }
@fragment fn fs_df(i: VOut) -> @location(0) vec4<f32> {
    let m = tx(A, smp, i.uv);
    let cm = C(m.a);
    var W = 1.0;
    var fA = 0.0;
    var fw = 0.0;
    var s = min(m.rgb, vec3<f32>(3.0));
    var fs = vec3<f32>(0.0);
    var an = 6.2831 * fract(52.98 * fract(dot(i.pos.xy, vec2<f32>(0.0671, 0.00584))));
    for (var k = 1; k < 44; k++) {
        let r = sqrt(f32(k) / 44.0);
        an += 2.39996;
        let q = tx(A, smp, i.uv + vec2<f32>(cos(an) / u.asp, sin(an)) * r * u.R);
        var c = C(q.a);
        // davanti al punto: copre anche chi e' a fuoco
        let da = q.a > m.a + 0.012;
        if (!da) { c = min(c, cm); }
        if (q.a < 0.01) { c = cm; }
        let w = ss(r - 0.06, r + 0.06, c);
        if (da) { let z = max(c, 0.13); fs += min(q.rgb, vec3<f32>(3.0)) * w; fw += w; fA += w / (z * z); } else { s += min(q.rgb, vec3<f32>(3.0)) * w; W += w; }
    }
    fA = min(1.0, fA / 44.0 * 1.15);
    var a = s / W;
    if (fw > 0.0) { a = mix(a, fs / fw, fA); }
    return vec4<f32>(a, clamp(max(select(cm * 2.2, 0.0, m.a < 0.01), fA * 4.0), 0.0, 1.0));
}
"#;
const SH_DS: &str = r#"
struct U { px: f32, py: f32 };
@fragment fn fs_ds(i: VOut) -> @location(0) vec4<f32> {
    var s = tx(A, smp, i.uv) * 0.2;
    for (var k = 0; k < 8; k++) { let a = f32(k) * 0.7854; s += tx(A, smp, i.uv + vec2<f32>(cos(a), sin(a)) * vec2<f32>(u.px, u.py) * select(2.4, 1.3, k % 2 == 0)) * 0.1; }
    return s;
}
"#;
const SH_BL: &str = r#"
struct U { dx: f32, dy: f32, so: f32 };
@fragment fn fs_bag(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    var W = 0.0;
    for (var k = -7; k <= 7; k++) {
        let w = exp(-f32(k * k) / 18.0);
        var q = min(tx(A, smp, i.uv + vec2<f32>(u.dx, u.dy) * f32(k)).rgb, vec3<f32>(4.0));
        if (u.so > 0.0) { q *= ss(u.so, u.so + 0.5, max(q.r, max(q.g, q.b))); }
        c += q * w;
        W += w;
    }
    return vec4<f32>(c / W, 1.0);
}
"#;
/// A scena, B sfocata, D bagliore. Le coordinate degli specchi vanno in su, come nella pagina
const SH_CO: &str = r#"
struct U { spec: f32, asp: f32, abe: f32, bag: f32, con: f32, bit: f32, sog: f32, lim: f32, gra: f32, vig: f32, sem: f32, sfo: f32, ruo: f32, asse: f32, jx: f32, jy: f32, C: array<vec4<f32>, 5> };
fn h21(q: vec2<f32>) -> f32 { var p = fract(q * vec2<f32>(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
fn md(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn sp(p0: vec2<f32>) -> vec2<f32> {
    var p = vec2<f32>(p0.x * u.asp, p0.y);
    let c = cos(u.ruo);
    let s = sin(u.ruo);
    let m = i32(u.spec + 0.5);
    if (m == 1 || m == 3) { p.x = abs(p.x); }
    if (m == 2 || m == 3) { p.y = abs(p.y); }
    if (m >= 4) {
        let k = 6.28318 / select(select(12.0, 8.0, m == 5), 6.0, m == 4);
        let a = abs(md(atan2(p.y, p.x) + k * 0.5, k) - k * 0.5);
        p = vec2<f32>(sin(a), cos(a)) * length(p);
        p.y -= 0.8;
    }
    p = mat2x2<f32>(c, s, -s, c) * p;
    p.x /= u.asp;
    if (m == 1 || m == 3) { p.x += u.asse * (1.0 - p.x * 0.5); }
    return p + vec2<f32>(u.jx, u.jy);
}
fn S(p0: vec2<f32>) -> vec3<f32> {
    let q = sp(p0) + 1.0;
    let p = 1.0 - abs(q - 4.0 * floor(q / 4.0) - 2.0);
    let k = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    var a = tx(A, smp, k).rgb;
    if (u.sfo > 0.0) { let b = tx(B, smp, k); a = mix(a, b.rgb, b.a); }
    return a + tx(D, smp, k).rgb * u.bag;
}
@fragment fn fs_co(i: VOut) -> @location(0) vec4<f32> {
    let p = vec2<f32>(i.uv.x * 2.0 - 1.0, 1.0 - i.uv.y * 2.0);
    let d = p * u.abe * (0.4 + 0.6 * dot(p, p)) + vec2<f32>(u.abe * 0.35, u.abe * 0.2);
    var c = S(p);
    if (u.abe > 0.00005) { c = vec3<f32>(S(p + d).r, c.g, S(p - d).b); }
    c = max(c, vec3<f32>(0.0));
    c *= pow(max(dot(c, vec3<f32>(0.3, 0.59, 0.11)), 1e-4) / 0.35, u.con - 1.0);
    // bitono: quattro fasce fra fondo, corpo, linee e accento
    let l = dot(c, vec3<f32>(0.34, 0.44, 0.22)) / max(0.05, dot(u.C[2].rgb, vec3<f32>(0.34, 0.44, 0.22))) * 0.62;
    let s0 = u.sog;
    var bt = mix(u.C[0].rgb, mix(u.C[0].rgb, u.C[1].rgb, 0.55), ss(0.02, 0.1, l));
    bt = mix(bt, u.C[1].rgb, ss(s0 * 0.55, s0 * 0.8, l));
    bt = mix(bt, u.C[2].rgb, ss(s0 * 0.8, s0 + 0.02, l) * 0.8);
    bt = mix(bt, u.C[3].rgb, ss(s0 - 0.09, s0 + 0.12, l));
    c = mix(c, bt, u.bit) * (1.0 - u.vig * ss(0.5, 1.9, dot(p, p)));
    // dove le linee si ammucchiano in una macchia bianca (solo Wireframe): si spegne verso il colore lontano
    if (u.C[4].w > 1.5) {
        let q = sp(p) + 1.0;
        let k = 1.0 - abs(q - 4.0 * floor(q / 4.0) - 2.0);
        let z = tx(D, smp, vec2<f32>(k.x * 0.5 + 0.5, 0.5 - k.y * 0.5)).rgb;
        let a = ss(0.3, 0.62, min(z.r, min(z.g, z.b))) * ss(0.25, 0.6, min(c.r, min(c.g, c.b)));
        c = mix(c, min(c, vec3<f32>(1.0)) * 0.16 + u.C[4].rgb * 0.5, a);
    }
    // spalla morbida
    let mx = max(c.r, max(c.g, c.b));
    if (mx > 0.8) {
        c *= (0.8 + (1.0 - exp(-(mx - 0.8) * 2.2)) * 0.45) / mx;
        c = mix(c, u.C[3].rgb, ss(0.95, 2.1, mx) * 0.8 * (1.0 - u.bit));
    }
    let mm = max(c.r, max(c.g, c.b));
    c = min(c, vec3<f32>(1.0)) * min(1.0, u.lim / max(mm, 0.001));
    c += (h21(i.pos.xy + u.sem) - 0.5) * u.gra * 0.25;
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;
/// quanto si e' mosso ogni blocco fra il fotogramma di prima (B) e questo (A)
const SH_FL: &str = r#"
struct U { px: f32, py: f32, bx: f32, by: f32 };
fn La(p: vec2<f32>) -> f32 { return dot(tx(A, smp, p).rgb, vec3<f32>(0.3, 0.59, 0.11)); }
@fragment fn fs_fl(i: VOut) -> @location(0) vec4<f32> {
    var n = vec2<f32>(0.0);
    var g = 0.004;
    let dx = vec2<f32>(u.px * 2.0, 0.0);
    let dy = vec2<f32>(0.0, u.py * 2.0);
    for (var j = 0; j < 5; j++) {
        for (var k = 0; k < 5; k++) {
            let p = i.uv + (vec2<f32>(f32(k), f32(j)) - 2.0) * vec2<f32>(u.bx, u.by) * 0.2;
            let t = La(p) - dot(tx(B, smp, p).rgb, vec3<f32>(0.3, 0.59, 0.11));
            let d = vec2<f32>(La(p + dx) - La(p - dx), La(p + dy) - La(p - dy)) * 0.25;
            n -= t * d;
            g += dot(d, d);
        }
    }
    return vec4<f32>(clamp(n / g / 24.0, vec2<f32>(-1.0), vec2<f32>(1.0)) * 0.5 + 0.5, 0.0, 1.0);
}
"#;
/// A adesso, B l'uscita di prima, D i movimenti
const SH_MO: &str = r#"
struct U { q: f32, sem: f32, nx: f32, ny: f32, px: f32, py: f32, sp: f32 };
fn h21(q: vec2<f32>) -> f32 { var p = fract(q * vec2<f32>(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
@fragment fn fs_mo(i: VOut) -> @location(0) vec4<f32> {
    let k = vec2<f32>(u.nx, u.ny);
    let b = floor(i.uv * k);
    var v = (tx(D, smp, (b + 0.5) / k).xy - 0.5) * 2.0;
    v *= step(0.02, length(v));
    let q = tx(B, smp, i.uv - v * vec2<f32>(u.px, u.py) * 24.0 * u.sp).rgb;
    var m = u.q * (0.82 + 0.18 * u.q);
    m = select(mix(m, 1.0, 0.65 * step(0.02, u.q)), 0.0, h21(b + floor(u.sem * 12.0) * 0.37) > mix(0.3, 0.985, sqrt(u.q)));
    return vec4<f32>(mix(tx(A, smp, i.uv).rgb, q, clamp(m, 0.0, 1.0)), 1.0);
}
"#;
const SH_CP: &str = "struct U { m: f32 };\n@fragment fn fs_cp(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(mix(tx(A, smp, i.uv).rgb, tx(B, smp, i.uv).rgb, u.m), 1.0); }\n";

const AA: usize = 0;
const DF: usize = 1;
const DS: usize = 2;
const BL: usize = 3;
const CO: usize = 4;
const FL: usize = 5;
const MO: usize = 6;
const CP: usize = 7;

/// i passaggi, nell'ordine; nel Kit di chi li usa stanno in fila da `base`
pub fn passi() -> [pagina::Passo; 8] {
    let p = pagina::passo;
    [p("fs_aa", &[SH_AA], 1, F16), p("fs_df", &[SH_DF], 1, F16), p("fs_ds", &[SH_DS], 1, F16), p("fs_bag", &[SH_BL], 1, F16), p("fs_co", &[SH_CO], 3, OUTF), p("fs_fl", &[SH_FL], 2, OUTF),
     p("fs_mo", &[SH_MO], 3, OUTF), p("fs_cp", &[SH_CP], 2, OUTF)]
}

/// valori di un fotogramma, con la spinta dell'audio
pub struct Val {
    /// secondi dall'ultimo fotogramma
    pub s: f64,
    pub colori: [[f32; 4]; 5],
    pub spec: f64, pub ruo: f64, pub asse: f64, pub abe: f64, pub bag: f64, pub con: f64, pub bit: f64, pub sog: f64, pub lim: f64, pub gra: f64, pub vig: f64,
    /// da che luce parte il bagliore; spostamento del quadro
    pub so: f64, pub scossa: [f64; 2],
    /// sfocatura (0 = spenta)
    pub dof: f64,
    /// mosh continuo, durata ai cambi, lato dei blocchi, trascinamento; dissolvenza senza mosh
    pub mcon: f64, pub mdur: f64, pub mblo: f64, pub mvel: f64, pub dis: f64,
    pub caso: f32,
}

/// texture grandi quanto il quadro: la scena si disegna in `sc` (alfa = distanza dal fuoco), il risultato sta in `out`
pub struct Lente {
    pub dis: (u32, u32),
    pub sc: Tx,
    pub out: Tx,
    aa: Tx,
    df: [Tx; 2],
    b: [Tx; 2],
    /// immagine composta: questa e quella di prima
    co: [Tx; 2],
    mosh: [Tx; 2],
    /// foto dell'uscita al momento del cambio
    foto: Tx,
    mov: (u32, Tx),
    /// l'ultima uscita sta in `mosh[0]` (se no in `co[1]`)
    ul: bool,
    primo: bool,
    /// quanto resta di mosh e di dissolvenza, 1..0
    m: f64,
    sfuma: f64,
    ora: f64,
}
impl Lente {
    pub fn new(d: &wgpu::Device, dis: (u32, u32)) -> Self {
        let (w, h) = dis;
        let m = |k: u32, f| mk(d, (w / k).max(4), (h / k).max(4), f);
        Self {
            dis, sc: m(1, F16), out: m(1, OUTF), aa: m(1, F16), df: [m(2, F16), m(2, F16)], b: [m(6, F16), m(6, F16)], co: [m(1, OUTF), m(1, OUTF)], mosh: [m(1, OUTF), m(1, OUTF)], foto: m(1, OUTF),
            mov: (0, mk(d, 4, 4, OUTF)), ul: false, primo: true, m: 0.0, sfuma: 0.0, ora: 0.0,
        }
    }
    fn ultima(&self) -> &wgpu::TextureView { if self.ul { &self.mosh[0].view } else { &self.co[1].view } }
    /// la forma sta cambiando: col mosh acceso i blocchi si trascinano, se no si dissolve dall'ultima immagine
    pub fn taglio(&mut self, kit: &mut Kit, g: &mut Ctx, base: usize, mosh: bool) {
        if self.primo { return; }
        if mosh { self.m = 1.0; return; }
        kit.pass(g, base + CP, &self.foto.view, &[self.ultima(), self.ultima()], &[0.0; 4]);
        self.sfuma = 1.0;
    }
    pub fn finisci(&mut self, kit: &mut Kit, g: &mut Ctx, base: usize, v: &Val) {
        let (w, h) = (self.dis.0 as f64, self.dis.1 as f64);
        let mut fai = |g: &mut Ctx, k: usize, t: &wgpu::TextureView, x: &[&wgpu::TextureView], u: &[f64]| { let mut u: Vec<f32> = u.iter().map(|x| *x as f32).collect(); u.resize(u.len().next_multiple_of(4), 0.0); kit.pass(g, base + k, t, x, &u); };
        self.ora = (self.ora + v.s) % 600.0;
        fai(g, AA, &self.aa.view, &[&self.sc.view], &[1.0 / w, 1.0 / h]);
        if v.dof > 0.01 {
            fai(g, DF, &self.df[0].view, &[&self.aa.view], &[v.dof * 0.05, w / h]);
            fai(g, DS, &self.df[1].view, &[&self.df[0].view], &[1.0 / self.df[1].w as f64, 1.0 / self.df[1].h as f64]);
        }
        fai(g, BL, &self.b[0].view, &[&self.aa.view], &[1.4 / self.b[0].w as f64, 0.0, v.so]);
        fai(g, BL, &self.b[1].view, &[&self.b[0].view], &[0.0, 1.4 / self.b[1].h as f64, 0.0]);
        let mut u = vec![v.spec, w / h, v.abe * 0.0011, v.bag, v.con, v.bit, v.sog, v.lim, v.gra, v.vig, v.caso as f64 * 99.0, if v.dof > 0.01 { 1.0 } else { 0.0 }, v.ruo.to_radians(), v.asse, v.scossa[0], v.scossa[1]];
        u.extend(v.colori.iter().flatten().map(|x| *x as f64));
        fai(g, CO, &self.co[0].view, &[&self.aa.view, &self.df[1].view, &self.b[1].view], &u);
        let q = v.mcon.max((self.m * 1.6).min(1.0)).min(1.0);
        self.m = (self.m - v.s / v.mdur.max(0.1)).max(0.0);
        let mosso = q > 0.01 && !self.primo;
        if mosso {
            let b = (v.mblo * w.min(h) / 1080.0).round().max(4.0);
            if self.mov.0 != b as u32 { self.mov = (b as u32, mk(g.device, (w / b).ceil() as u32, (h / b).ceil() as u32, OUTF)); }
            let m = &self.mov.1;
            fai(g, FL, &m.view, &[&self.co[0].view, &self.co[1].view], &[1.0 / w, 1.0 / h, b / w, b / h]);
            fai(g, MO, &self.mosh[1].view, &[&self.co[0].view, if self.ul { &self.mosh[0].view } else { &self.co[1].view }, &m.view], &[q, self.ora, m.w as f64, m.h as f64, 1.0 / w, 1.0 / h, v.mvel]);
            self.mosh.swap(0, 1);
        }
        let out = if mosso { &self.mosh[0].view } else { &self.co[0].view };
        let k = if self.sfuma > 0.0 { self.sfuma * self.sfuma * (3.0 - 2.0 * self.sfuma) } else { 0.0 };
        fai(g, CP, &self.out.view, &[out, &self.foto.view], &[k]);
        if self.sfuma > 0.0 { self.sfuma -= v.s / v.dis.max(0.9); }
        self.co.swap(0, 1);
        self.ul = mosso;
        self.primo = false;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shader_validi() {
        for p in super::passi() {
            let m = naga::front::wgsl::parse_str(&p.src).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
        }
    }
}
