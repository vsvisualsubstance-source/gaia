//! Catena finale comune a Tessuto Corde, Creste, Rilievo e Linee (26/12/2026): specchio, blur, scia e mosh,
//! separazione RGB, bagliore, colore. Nelle pagine e' la stessa (Rilievo non ha lo specchio e comprime i
//! chiari da piu' in basso, Linee anche, e ha il suo blur); qui sta una volta sola. In piu' le cose piccole che le pagine hanno uguali: le spunte Blur e Mosh, i colpi di kick,
//! le onde d'urto. I parametri si cercano per nome: chi la usa li ha tutti (spec, blu, scia, sep, ...).

use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Passo, Tx, MAXP};
use serde_json::{Map, Value};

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
/// blur di profondita': la distanza e' nell'alfa del disegno (D), da 1 vicino a 3 lontano
const SH_BLUD: &str = r#"
struct U { rx: f32, ry: f32, r: f32, tp: f32, an: f32, px: f32, gi: f32, rd: f32, fu: f32, a: f32, b: f32, c: f32 };
fn cr(p: vec2<f32>) -> f32 { return min(u.r + u.rd * min(abs(1.0 - u.fu / tx(D, smp, p).a), 1.6), 90.0 * u.px); }
@fragment fn fs_blud(i: VOut) -> @location(0) vec4<f32> {
    let res = vec2<f32>(u.rx, u.ry);
    let R = cr(i.uv);
    let c = tx(A, smp, i.uv).rgb;
    if (R < 0.4) { return vec4<f32>(c, 1.0); }
    var s = min(c, vec3<f32>(6.0));
    var w = 1.0;
    let dir = vec2<f32>(cos(u.an), sin(u.an)) * R / res;
    let zo = (i.uv - 0.5) * R * 0.0035 / u.px;
    for (var n = 1; n <= 44; n++) {
        let x = f32(n);
        let l = (x - 22.5) / 22.0;
        var q = zo * l;
        var k = 1.0;
        if (u.tp < 0.5) {
            let t = sqrt(x / 44.0);
            let a = x * 2.39996 + u.gi;
            q = vec2<f32>(cos(a), sin(a)) * t * R / res;
            // un punto piu' nitido di quanto e' lontano non sporca questo
            k = ss(-1.0, 1.0, cr(i.uv + q) - t * R + R * 0.35) + 0.02;
        } else if (u.tp < 1.5) { q = dir * l; }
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
struct U { bag: f32, nucleo: f32, sat: f32, con: f32, lum: f32, tin: f32, sd: f32, im: f32, iq: f32, gin: f32, b: f32, c: f32, fondo: vec4<f32>, tl: vec4<f32> };
@fragment fn fs_show(i: VOut) -> @location(0) vec4<f32> {
    // la pagina ha la y in su
    let uv = vec2<f32>(i.uv.x, 1.0 - i.uv.y);
    var c = tx(A, smp, uv).rgb;
    if (u.bag > 0.0) { c += u.bag * (tx(B, smp, uv).rgb * 1.1 + tx(D, smp, uv).rgb * 1.3); }
    var m = max(c.r, max(c.g, c.b));
    var k = m;
    if (m >= u.gin) { k = u.gin + (1.0 - u.gin) * (1.0 - exp(-(m - u.gin) / (1.0 - u.gin))); }
    if (m > 0.0) { c = c / m * k; }
    c = mix(c, vec3<f32>(k), u.nucleo * (1.0 - exp(-max(m - 1.0, 0.0) * 0.5)));
    c += u.fondo.rgb * (1.0 - k);
    c = max(hue(c, u.tin), vec3<f32>(0.0));
    c = max(mix(vec3<f32>(dot(c, vec3<f32>(0.3, 0.59, 0.11))), c, u.sat), vec3<f32>(0.0));
    c = pow(c, vec3<f32>(u.con)) * u.lum;
    c = inverti(c);
    m = max(c.r, max(c.g, c.b));
    if (m > 1.0) { c /= m; }
    c = bia(c, u.tl.w, u.tl.rgb);
    return vec4<f32>(c + (h1(dot(i.pos.xy, vec2<f32>(1.37, 113.7)) + u.sd) - 0.5) / 255.0, 1.0);
}
"#;

/// il blur di Linee: le linee sottili sfocate si spengono, e il guadagno `gu` ne tiene viva la luce
const SH_DIR: &str = r#"
struct U { rx: f32, ry: f32, r: f32, tp: f32, an: f32, gu: f32, a: f32, b: f32 };
@fragment fn fs_dir(i: VOut) -> @location(0) vec4<f32> {
    let res = vec2<f32>(u.rx, u.ry);
    var passo = vec2<f32>(cos(u.an), sin(u.an)) * u.r;
    if (u.tp >= 1.5) { passo = (i.uv - 0.5) * 2.2 * u.r * res / min(res.x, res.y); }
    var c = vec3<f32>(0.0);
    var w = 0.0;
    for (var n = 0; n < 48; n++) {
        let t = (f32(n) - 23.5) / 23.5;
        let k = 1.0 - 0.6 * t * t;
        c += k * min(tx(A, smp, i.uv + passo * t / res).rgb, vec3<f32>(6.0));
        w += k;
    }
    return vec4<f32>(c / w * u.gu, 1.0);
}
"#;
const SH_COPIA: &str = r#"
struct U { gu: f32 };
@fragment fn fs_copia(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(tx(A, smp, i.uv).rgb * u.gu, 1.0); }
"#;

// passaggi, nell'ordine di `passi`
const SPEC: usize = 0;
const BLU: usize = 1;
const SCIA: usize = 2;
const SEP: usize = 3;
const GIU: usize = 4;
const BLUR: usize = 5;
const SHOW: usize = 6;
const BLUD: usize = 7;
const DIR: usize = 8;
const COPIA: usize = 9;
pub const OUTF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const F16: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub fn passi() -> Vec<Passo> {
    let p = pagina::passo;
    vec![
        p("fs_spe", &[SH_SPE], 1, F16), p("fs_blu", &[SH_BLU], 1, F16), p("fs_scia", &[SH_SCIA], 2, F16), p("fs_sep", &[SH_SEP], 1, F16),
        p("fs_giu", &[pagina::SH_GIU], 1, F16), p("fs_blur", &[pagina::SH_BLUR], 1, F16), p("fs_show", &[pagina::COLORE, SH_SHOW], 3, OUTF), p("fs_blud", &[SH_BLUD], 3, F16),
    ]
}

/// Linee: in piu' i due del suo blur
pub fn passi_linee() -> Vec<Passo> {
    let mut v = passi();
    v.extend([pagina::passo("fs_dir", &[SH_DIR], 1, F16), pagina::passo("fs_copia", &[SH_COPIA], 1, F16)]);
    v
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

/// come la pagina: chi alza il blur o il mosh (anche con un preset, o puntandoci l'audio) accende la sua
/// spunta. Se il messaggio dice gia' com'e' la spunta (stato salvato) vale quella
pub fn spunte<D: Def>(o: &Map<String, Value>, v: &mut [f32], t_blu: usize, t_mos: usize) {
    let x = |k: &str| o.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
    for (spunta, chiavi, t) in [("onb", &["blu", "blud"][..], t_blu), ("onm", &["mos"][..], t_mos)] {
        let audio = ["dbass", "dmid", "dhigh", "dkick"].iter().any(|k| x(k) as usize == t);
        if !o.contains_key(spunta) && (audio || chiavi.iter().any(|k| x(k) > 0.0)) { v[Pag::<D>::ix(spunta)] = 1.0; }
    }
}

/// i colpi di kick e le onde d'urto che lanciano (centro, eta', forza)
pub struct Colpi {
    pub pk: f32,
    orol: f64,
    ult: f64,
    pub onde: Vec<[f32; 4]>,
}
impl Default for Colpi {
    fn default() -> Self { Self { pk: 0.0, orol: 0.0, ult: -99.0, onde: Vec::new() } }
}
impl Colpi {
    pub fn onda(&mut self, caso: &mut Caso, forza: f32) {
        let mut q = || (caso.n() - 0.5) * 2.4;
        self.onde.push([q(), q(), 0.0, forza]);
        if self.onde.len() > 8 { self.onde.remove(0); }
    }
    /// un colpo adesso? Solo se il kick ha una quantita'; `onda`: il kick e' puntato sull'onda d'urto
    pub fn batte(&mut self, caso: &mut Caso, kick: f32, akick: f32, onda: bool, sec: f32) -> bool {
        self.orol += sec as f64;
        let si = kick > self.pk + 0.12 && akick > 0.0 && self.orol - self.ult > 0.11;
        self.pk = kick;
        if si {
            self.ult = self.orol;
            if onda { self.onda(caso, kick * akick * 1.3); }
        }
        si
    }
    /// i colpi stanno arrivando
    pub fn musica(&self) -> bool { self.orol - self.ult < 4.0 }
    /// le onde invecchiano e dopo `vita` secondi spariscono
    pub fn passa(&mut self, s: f32, vita: f32) {
        for o in &mut self.onde { o[2] += s; }
        self.onde.retain(|o| o[2] < vita);
    }
    /// le ultime quattro, per lo shader
    pub fn ultime(&self) -> [[f32; 4]; 4] { std::array::from_fn(|i| self.onde.iter().rev().nth(i).copied().unwrap_or([0.0; 4])) }
}

/// numeri del frame per la catena
pub struct Dati {
    pub dis: (u32, u32),
    /// secondi passati, senza la velocita' generale; orologio della camera
    pub reale: f32,
    pub tcam: f32,
    /// giro di tinta automatico, gradi
    pub giro: f32,
    pub caso: f32,
    /// distanza a fuoco, se l'alfa del disegno e' una distanza
    pub fuoco: Option<f32>,
    pub fondo: [f32; 4],
    /// da che luce in su i chiari si comprimono invece di bruciarsi
    pub ginocchio: f32,
    /// limite dei bianchi: il colore vivo della palette e il limite (1 = spento)
    pub bianchi: [f32; 4],
    /// il blur e' quello di Linee (serve `passi_linee`)
    pub linee: bool,
}

/// texture e memoria di un canale
#[derive(Default)]
pub struct Catena {
    t: [Option<Tx>; NT],
    pub memoria: bool,
}
impl Catena {
    fn di(&mut self, device: &wgpu::Device, (iw, ih): (u32, u32), i: usize, fmt: wgpu::TextureFormat) -> (wgpu::TextureView, f32, f32) {
        let q = |n: u32| ((iw / n).max(4), (ih / n).max(4));
        let (tw, th) = match i { TG | TG1 => q(4), TL | TL1 => q(16), _ => (iw, ih) };
        let x = self.t[i].get_or_insert_with(|| mk(device, tw, th, fmt));
        (x.view.clone(), x.w as f32, x.h as f32)
    }
    /// dove disegna il generatore
    pub fn tela(&mut self, device: &wgpu::Device, dis: (u32, u32), fmt: wgpu::TextureFormat) -> wgpu::TextureView { self.di(device, dis, TS, fmt).0 }

    /// la parte del quadro che serve: con lo specchio meta' o un quarto (x, y, larghezza, altezza)
    pub fn ritaglio(spec: f32, (iw, ih): (u32, u32)) -> [u32; 4] {
        let x0 = if spec == 1.0 || spec == 3.0 { iw / 2 - 1 } else { 0 };
        let y0 = if spec > 1.0 { ih / 2 - 1 } else { 0 };
        [x0, y0, iw - x0, ih - y0]
    }

    /// dalla tela all'uscita. `z`: valori mostrati; `mm`: spinta dell'audio su un bersaglio
    #[allow(clippy::too_many_arguments)]
    pub fn finale<D: Def>(&mut self, kit: &mut Kit, g: &mut Ctx, p: &Pag<D>, z: &[f32; MAXP], mm: &dyn Fn(&str) -> f32, d: &Dati, out: &wgpu::TextureView) {
        let device = g.device;
        let z = |k: &str| z[Pag::<D>::ix(k)];
        let (w, h) = (d.dis.0 as f32, d.dis.1 as f32);
        let (px, asp) = (w.min(h) / 1080.0, w / h);
        let memoria = self.memoria;
        let mut di = |i: usize| self.di(device, d.dis, i, F16);
        let mut src = di(TS).0;
        // chi non ha lo specchio non ha il parametro
        let spec = if D::P.iter().any(|q| q.0 == "spec") { p.g("spec") } else { 0.0 };
        if spec > 0.0 {
            let b = di(TB).0;
            kit.pass(g, SPEC, &b, &[&src], &[spec, 0.0, 0.0, 0.0]);
            src = b;
        }
        // --- blur ---
        let onb = p.g("onb") > 0.0;
        let r0 = if onb { (z("blu") + mm("blu") * 28.0) * px } else { 0.0 };
        let rd = if onb && d.fuoco.is_some() { z("blud") * 22.0 * px } else { 0.0 };
        if d.linee && r0 > 0.3 {
            let (b, e) = (di(TD).0, di(TE).0);
            let gu = 1.0 + (r0 / px * 0.09).min(1.8);
            let q = r0 / 6.6;
            if p.g("blut") > 0.0 {
                let u = |r: f32, gu: f32| [w, h, r, p.g("blut"), -z("blua").to_radians(), gu, 0.0, 0.0];
                kit.pass(g, DIR, &b, &[&src], &u(r0, gu));
                kit.pass(g, DIR, &e, &[&b], &u(r0 * 0.12, 1.0));
            } else if r0 < 9.0 {
                let c = di(TC).0;
                kit.pass(g, BLUR, &b, &[&src], &[q / w, 0.0, 0.0, 0.0]);
                kit.pass(g, BLUR, &c, &[&b], &[0.0, q / h, 0.0, 0.0]);
                kit.pass(g, COPIA, &e, &[&c], &[gu, 0.0, 0.0, 0.0]);
            } else {
                // largo: a un quarto (le texture sono quelle del bagliore, che viene dopo)
                let (a, a1) = (di(TG), di(TG1));
                kit.pass(g, GIU, &a.0, &[&src], &[1.0 / w, 1.0 / h, 0.0, 0.0]);
                kit.pass(g, BLUR, &a1.0, &[&a.0], &[q / 4.0 / a.1, 0.0, 0.0, 0.0]);
                kit.pass(g, BLUR, &a.0, &[&a1.0], &[0.0, q / 4.0 / a.2, 0.0, 0.0]);
                kit.pass(g, COPIA, &e, &[&a.0], &[gu, 0.0, 0.0, 0.0]);
            }
            src = e;
        } else if r0 + rd > 0.3 {
            let (a, b) = (di(TD).0, di(TE).0);
            let an = -z("blua").to_radians();
            if rd > 0.0 {
                let fu = d.fuoco.unwrap_or(1.0);
                let u = |k: f32, gi: f32| [w, h, r0 * k, p.g("blut"), an, px, gi, rd * k, fu, 0.0, 0.0, 0.0];
                kit.pass(g, BLUD, &a, &[&src, &src, &src], &u(1.0, 0.0));
                kit.pass(g, BLUD, &b, &[&a, &src, &src], &u(0.4, 1.3));
            } else {
                let u = |r: f32, gi: f32| [w, h, r.min(90.0 * px), p.g("blut"), an, px, gi, 0.0];
                kit.pass(g, BLU, &a, &[&src], &u(r0, 0.0));
                kit.pass(g, BLU, &b, &[&a], &u(r0 * 0.4, 1.3));
            }
            src = b;
        }
        // --- scia e mosh ---
        let sc = (z("scia") + mm("scia") * 0.6).min(0.985);
        let mo = if p.g("onm") > 0.0 { (z("mos") + mm("mos")).min(1.0) } else { 0.0 };
        let k = d.reale * 60.0;
        let gira = sc > 0.01 || mo > 0.01;
        if gira {
            // la scia di prima sta in TA, la nuova in TC: TB puo' essere l'immagine specchiata
            let (a, b) = (di(TA).0, di(TC).0);
            let dec = if memoria && sc > 0.01 { sc.powf(k) } else { 0.0 };
            let u = [dec, z("sciaz").powf(k), z("sciar").to_radians() * k, asp, if memoria { mo } else { 0.0 }, (z("mosb") * px).max(2.0), d.tcam * 2.0, 0.0];
            kit.pass(g, SCIA, &b, &[&src, &a], &u);
            src = b;
        }
        // --- separazione ---
        let se = (z("sep") + mm("sep") * 28.0) * px;
        if se > 0.05 {
            let t = di(TD).0;
            let a = z("sepa").to_radians();
            kit.pass(g, SEP, &t, &[&src], &[a.cos() * se / w, a.sin() * se / h, z("sepv"), d.tcam * 0.11, if onb { z("sfu") } else { 0.0 }, 0.0, 0.0, 0.0]);
            src = t;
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
        let mut u = vec![
            if bag > 0.01 { bag } else { 0.0 }, z("nucleo"), z("sat"), z("contr"), z("lum"), (p.g("tinta") + d.giro + mm("tinta") * 120.0).to_radians(), d.caso * 99.0, im, iq, d.ginocchio, 0.0, 0.0,
        ];
        u.extend_from_slice(&d.fondo);
        u.extend(d.bianchi);
        kit.pass(g, SHOW, out, &[&src, &b1, &b2], &u);
        if gira { self.t.swap(TA, TC); }
        self.memoria = gira;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_validi() {
        for p in passi_linee() {
            let m = naga::front::wgsl::parse_str(&p.src).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
        }
    }

    #[test]
    fn colpi_e_ritaglio() {
        let (mut c, mut r) = (Colpi::default(), Caso::new(7));
        // senza quantita' il kick non conta
        assert!(!c.batte(&mut r, 1.0, 0.0, true, 0.1) && !c.musica());
        c.batte(&mut r, 0.0, 0.5, true, 0.1);
        assert!(c.batte(&mut r, 1.0, 0.5, true, 0.1) && c.musica());
        assert!(!c.batte(&mut r, 0.9, 0.5, true, 0.1));
        assert_eq!((c.onde.len(), c.ultime()[0][3], c.ultime()[1]), (1, 0.65, [0.0; 4]));
        c.passa(3.1, 3.0);
        assert!(c.onde.is_empty());
        for _ in 0..9 { c.onda(&mut r, 1.0); }
        assert_eq!(c.onde.len(), 8);
        assert_eq!((Catena::ritaglio(0.0, (100, 60)), Catena::ritaglio(1.0, (100, 60)), Catena::ritaglio(2.0, (100, 60))), ([0, 0, 100, 60], [49, 0, 51, 60], [0, 29, 100, 31]));
    }
}
