//! Parte comune a Tessuto Griglie, Processi e Dati (29/12/2026, Regia web v66): le tre pagine hanno la stessa
//! macchina attorno a disegni diversi. Qui ci sono i valori mostrati che inseguono i cursori, i colori, i colpi, le
//! sedici bande, il cambio di fantasia, e la coda: sfocatura, bagliore, specchio, aberrazione, mosh, dissolvenza.
//!
//! Dal vivo non c'e' lo snare: quello che la pagina gli fa fare arriva ogni tanti kick (cursore "ogni").
//!
//! Gli shader ragionano come la pagina, con la y in su: `su(i)` da' la posizione, `ts` legge una texture cosi'.

use crate::catena::OUTF;
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Passo, Tinte, Tx, MAXP, MAXT};

pub const BAN: usize = 16;

/// posizione e lettura con la y in su, modulo del GLSL, rumore della pagina
pub const SU: &str = r#"
fn su(i: VOut) -> vec2<f32> { return vec2<f32>(i.uv.x, 1.0 - i.uv.y); }
fn ts(t: texture_2d<f32>, p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(t, smp, vec2<f32>(p.x, 1.0 - p.y), 0.0); }
fn md(x: vec2<f32>, y: f32) -> vec2<f32> { return x - y * floor(x / y); }
fn h21(q: vec2<f32>) -> f32 { var p = fract(q * vec2<f32>(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
fn mn(c: vec3<f32>) -> f32 { return min(c.r, min(c.g, c.b)); }
fn mx(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)); }
"#;
const SH_BL: &str = r#"
struct U { dx: f32, dy: f32, so: f32, z: f32 };
@fragment fn fs_bl(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    var W = 0.0;
    for (var k = -7; k <= 7; k++) {
        let x = f32(k);
        let w = exp(-x * x / 18.0);
        var q = min(tx(A, smp, i.uv + vec2<f32>(u.dx, u.dy) * x).rgb, vec3<f32>(4.0));
        if (u.so > 0.0) { q *= ss(u.so, u.so + 0.5, mx(q)); }
        c += q * w;
        W += w;
    }
    return vec4<f32>(c / W, 1.0);
}
"#;
/// A quadro, B sfocato, D bagliore. `k` colore dato alle macchie bianche (Dati); zo, cr, sr, jx, jy vista (Processi)
const SH_CO: &str = r#"
struct U { sp: f32, asp: f32, abe: f32, bag: f32, con: f32, lumi: f32, mac: f32, lim: f32, gra: f32, vig: f32, sem: f32, sf: f32, ra: f32, asse: f32, zo: f32, cr: f32, sr: f32, jx: f32, jy: f32, z0: f32, k: vec4<f32> };
fn spe(q: vec2<f32>) -> vec2<f32> {
    let m = i32(u.sp + 0.5);
    if (m == 0) { return q; }
    var p = q;
    p.x *= u.asp;
    let c = cos(u.ra);
    let s = sin(u.ra);
    if (m == 1 || m == 3) { p.x = abs(p.x); }
    if (m == 2 || m == 3) { p.y = abs(p.y); }
    if (m >= 4) {
        let n = select(select(12.0, 8.0, m == 5), 6.0, m == 4);
        let k = 6.28318 / n;
        let b = atan2(p.y, p.x) + k * 0.5;
        let a = abs(b - k * floor(b / k) - k * 0.5);
        p = vec2<f32>(sin(a), cos(a)) * length(p);
        p.y -= 0.8;
    }
    p = mat2x2<f32>(c, s, -s, c) * p;
    p.x /= u.asp;
    if (m == 1 || m == 3) { p.x = p.x + u.asse * (1.0 - p.x * 0.5); }
    return p;
}
fn S(q: vec2<f32>) -> vec3<f32> {
    var p = spe(q) - vec2<f32>(u.jx, u.jy);
    p.x *= u.asp;
    p = mat2x2<f32>(u.cr, -u.sr, u.sr, u.cr) * p / u.zo;
    p.x /= u.asp;
    p = 1.0 - abs(md(p + 1.0, 4.0) - 2.0);
    let k = p * 0.5 + 0.5;
    var a = ts(A, k).rgb;
    if (u.sf > 0.0) { a = mix(a, ts(B, k).rgb, u.sf); }
    return a + ts(D, k).rgb * u.bag;
}
@fragment fn fs_co(i: VOut) -> @location(0) vec4<f32> {
    let p = su(i) * 2.0 - 1.0;
    let ca = u.abe;
    var c: vec3<f32>;
    if (ca > 0.00005) {
        let d = p * ca * (0.4 + 0.6 * dot(p, p)) + vec2<f32>(ca * 0.35, ca * 0.2);
        c = vec3<f32>(S(p + d).r, S(p).g, S(p - d).b);
    } else { c = S(p); }
    c = max(c, vec3<f32>(0.0));
    if (u.mac > 0.0) {
        // i fili restano bianchi, le macchie prendono colore
        let k = 1.0 - abs(md(spe(p) + 1.0, 4.0) - 2.0);
        let a = ss(0.3, 0.6, mn(ts(D, k * 0.5 + 0.5).rgb)) * u.mac;
        let m = mn(c);
        c = mix(c, c - m * 0.85 + u.k.rgb * m * 0.6, a);
    }
    var l = mx(c);
    c *= pow(max(l, 1e-4), u.con - 1.0) * u.lumi;
    l = mx(c);
    if (l > 1.0) { c /= l; }
    c *= 1.0 - u.vig * ss(0.5, 1.9, dot(p, p));
    l = mn(c);
    if (l > u.lim) { c *= max(u.lim, 0.02) / l; }
    c += (h21(i.pos.xy + u.sem) - 0.5) * u.gra * 0.4 * ss(0.0, 0.3, mx(c));
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;
/// mosh: di quanto si e' mosso ogni blocco fra il quadro di prima (B) e quello di adesso (A)
const SH_FL: &str = r#"
struct U { px: f32, py: f32, bx: f32, by: f32 };
fn L(t: texture_2d<f32>, p: vec2<f32>) -> f32 { return dot(tx(t, smp, p).rgb, vec3<f32>(0.3, 0.59, 0.11)); }
@fragment fn fs_fl(i: VOut) -> @location(0) vec4<f32> {
    var n = vec2<f32>(0.0);
    var g = 0.004;
    let x = vec2<f32>(u.px * 2.0, 0.0);
    let y = vec2<f32>(0.0, u.py * 2.0);
    for (var k = 0; k < 25; k++) {
        let p = i.uv + (vec2<f32>(f32(k % 5), f32(k / 5)) - 2.0) * vec2<f32>(u.bx, u.by) * 0.2;
        let it = L(A, p) - L(B, p);
        let d = vec2<f32>(L(A, p + x) - L(A, p - x), L(A, p + y) - L(A, p - y)) * 0.25;
        n -= it * d;
        g += dot(d, d);
    }
    return vec4<f32>(clamp(n / g / 24.0, vec2<f32>(-1.0), vec2<f32>(1.0)) * 0.5 + 0.5, 0.0, 1.0);
}
"#;
/// A quadro, B l'ultima immagine uscita, D i movimenti dei blocchi
const SH_MO: &str = r#"
struct U { q: f32, t: f32, bx: f32, by: f32, px: f32, py: f32, sp: f32, z: f32 };
@fragment fn fs_mo(i: VOut) -> @location(0) vec4<f32> {
    let n = vec2<f32>(u.bx, u.by);
    let b = floor(i.uv * n);
    var v = (tx(D, smp, (b + 0.5) / n).xy - 0.5) * 2.0;
    v *= step(0.02, length(v));
    let q = tx(B, smp, i.uv - v * vec2<f32>(u.px, u.py) * 24.0 * u.sp).rgb;
    let r = h21(b + floor(u.t * 12.0) * 0.37);
    var m = u.q * (0.82 + 0.18 * u.q);
    if (r > mix(0.3, 0.985, sqrt(u.q))) { m = 0.0; } else { m = mix(m, 1.0, 0.65 * step(0.02, u.q)); }
    return vec4<f32>(mix(tx(A, smp, i.uv).rgb, q, clamp(m, 0.0, 1.0)), 1.0);
}
"#;
const SH_CP: &str = r#"
struct U { m: f32 };
@fragment fn fs_cp(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(mix(tx(A, smp, i.uv).rgb, tx(B, smp, i.uv).rgb, u.m), 1.0); }
"#;
const BL: usize = 0;
const CO: usize = 1;
const FL: usize = 2;
const MO: usize = 3;
pub const CP: usize = 4;
pub const PASSI: usize = 5;
/// i passaggi della coda; quelli del disegno vengono dopo, da `PASSI`
pub fn passi() -> Vec<Passo> {
    let p = pagina::passo;
    vec![p("fs_bl", &[SU, SH_BL], 1, OUTF), p("fs_co", &[SU, SH_CO], 3, OUTF), p("fs_fl", &[SU, SH_FL], 2, OUTF), p("fs_mo", &[SU, SH_MO], 3, OUTF), p("fs_cp", &[SH_CP], 2, OUTF)]
}

/// rumore delle pagine, sul processore: valori a caso sui nodi interi, -1..1
pub fn hh(x: i32, y: i32, z: i32) -> f32 {
    let mut n = (x.wrapping_mul(374761393)).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(z.wrapping_mul(1274126177)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) as f64 / 4294967296.0) as f32
}
pub fn noi(x: f64, y: f64, z: f64) -> f32 {
    let (a, b, c) = (x.floor(), y.floor(), z.floor());
    let s = |t: f64| (t * t * (3.0 - 2.0 * t)) as f32;
    let (u, v, w) = (s(x - a), s(y - b), s(z - c));
    let (a, b, c) = (a as i32, b as i32, c as i32);
    let l = |p: f32, q: f32, t: f32| p + (q - p) * t;
    let piano = |c: i32| l(l(hh(a, b, c), hh(a + 1, b, c), u), l(hh(a, b + 1, c), hh(a + 1, b + 1, c), u), v);
    l(piano(c), piano(c + 1), w) * 2.0 - 1.0
}
/// caso a seme della pagina: lo stesso seme da' lo stesso disegno
pub struct Dado(pub u32);
impl Dado {
    pub fn n(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (((t ^ (t >> 14)) as f64 / 4294967296.0) as f32).min(0.999_999_9)
    }
    /// intero 0..n
    pub fn i(&mut self, n: usize) -> usize { (self.n() * n as f32) as usize }
    pub fn un<T: Copy>(&mut self, a: &[T]) -> T { a[self.i(a.len())] }
}

/// numeri della coda che il disegno decide
pub struct Coda {
    pub spec: f32, pub asp: f32, pub abe: f32, pub bag: f32, pub lumi: f32, pub mac: f32, pub lim: f32, pub dof: f32, pub ruo: f32,
    /// luce da cui parte il bagliore
    pub so: f32,
    /// vista: ingrandimento, giro, spostamento (Processi)
    pub zo: f32, pub ro: f32, pub j: [f32; 2],
    pub k: [f32; 3],
}

#[derive(Clone, Copy, PartialEq)]
enum Qui { Cp, M1, Fi }

/// quello che e' successo in questo fotogramma
pub struct Passato { pub s: f32, pub v: f32, pub kick: bool, pub nuovo: bool, pub cambi: usize }

/// texture della coda; quelle del mosh e della dissolvenza nascono quando servono
struct Tele { aa: Tx, d: Option<[Tx; 2]>, b: [Tx; 2], co: Tx, cp: Tx, m: Option<[Tx; 2]>, sn: Option<Tx>, fi: Option<Tx>, fl: Option<(u32, Tx)> }

/// memoria di un canale
pub struct Comune<D: Def> {
    pub dis: (u32, u32),
    te: Tele,
    /// valori mostrati: inseguono i cursori
    pub z: [f32; MAXP],
    m: [f32; MAXT],
    targets: &'static [&'static str],
    strut: &'static [&'static str],
    /// cursori che rifanno il disegno, com'erano
    prima: Vec<f32>,
    /// fantasia di adesso: quella del cursore, o quella scelta dal cambio automatico
    pub fan: usize,
    pfan: usize,
    tinte: Tinte,
    giro: f32,
    pub tl: f64,
    pub ban: [f32; BAN],
    pbk: [f32; BAN],
    /// c'e' un ingresso audio, e quanto conta (sale e scende piano); secondi dall'ultimo kick
    pub audio: bool,
    pub pres: f32,
    pub tk: f32,
    pk: f32,
    pub tb: f32,
    pub cb: u32,
    tenuta: f32,
    moshe: f32,
    sfuma: f32,
    primo: bool,
    taglia: bool,
    ul: Qui,
    /// l'ultima immagine e' uscita dal mosh
    mosso: bool,
    fuori: Qui,
    last: f32,
    seq: u32,
    pub cmd: [u32; 4],
    pub caso: Caso,
    d: std::marker::PhantomData<D>,
}

impl<D: Def> Comune<D> {
    pub fn new(device: &wgpu::Device, p: &Pag<D>, ch: usize, t: f32, dis: (u32, u32), targets: &'static [&'static str], strut: &'static [&'static str]) -> Self {
        let mut c = Self {
            dis, te: Tele::new(device, dis), z: p.v, m: [0.0; MAXT], targets, strut, prima: vec![], fan: p.g("fan") as usize, pfan: p.g("fan") as usize, tinte: Tinte::new(p), giro: 0.0, tl: 0.0,
            ban: [0.0; BAN], pbk: [0.12; BAN], audio: false, pres: 0.0, tk: 99.0, pk: 0.0, tb: 0.0, cb: 0, tenuta: 0.0, moshe: 0.0, sfuma: 0.0, primo: true, taglia: false, ul: Qui::Cp, mosso: false, fuori: Qui::Cp,
            last: t, seq: p.seq, cmd: p.cmd, caso: Caso::new(0x51F1_5EED ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()), d: Default::default(),
        };
        c.prima = c.leggi(p);
        for _ in 0..8 { c.caso.n(); }
        c
    }
    fn leggi(&self, p: &Pag<D>) -> Vec<f32> { self.strut.iter().map(|k| p.g(k)).collect() }
    pub fn zg(&self, k: &str) -> f32 { self.z[Pag::<D>::ix(k)] }
    /// spinta dell'audio su un bersaglio
    pub fn mm(&self, k: &str) -> f32 { self.targets.iter().position(|t| *t == k).map_or(0.0, |i| self.m[i]) }
    pub fn aa(&self) -> &wgpu::TextureView { &self.te.aa.view }
    /// un numero intero a caso, 0..n
    pub fn ri(&mut self, n: usize) -> usize { ((self.caso.n() * n as f32) as usize).min(n.max(1) - 1) }

    /// tempo, audio, cursori. `eco` = bande finte per quando non c'e' audio (Dati)
    pub fn passo(&mut self, device: &wgpu::Device, p: &Pag<D>, ear: &[f32; 4], t: f32, dis: (u32, u32), spettro: &Option<[f32; 64]>, fantasie: usize, eco: Option<f32>) -> Passato {
        let s = (t - self.last).clamp(0.0, 0.1);
        self.last = t;
        let mut nuovo = self.seq != p.seq;
        self.seq = p.seq;
        if self.dis != dis { self.dis = dis; self.te = Tele::new(device, dis); self.primo = true; self.moshe = 0.0; self.sfuma = 0.0; self.taglia = false; nuovo = true; }
        self.m = p.mods(ear);
        let k = 1.0 - (-s * 6.0).exp();
        for (i, q) in D::P.iter().enumerate() { self.z[i] = if q.4 { p.v[i] } else { self.z[i] + (p.v[i] - self.z[i]) * k }; }
        self.tinte.insegui(p, p.g("dis2"), s);
        let v = s * p.g("vrate");
        self.giro = (self.giro + p.g("giro") * v) % 360.0;
        self.tl += v as f64;
        // colpi
        self.audio = spettro.is_some();
        self.tk += s;
        let kick = ear[3] > self.pk + 0.12 && self.tk > 0.11;
        self.pk = ear[3];
        if kick { self.tk = 0.0; }
        self.pres += ((if self.audio { 1.0 } else { 0.0 }) - self.pres) * (s * 3.0).min(1.0);
        self.bande(s, ear[3], spettro, eco);
        // la fantasia cambia dal cursore o da sola
        let pf = p.g("fan") as usize;
        if pf != self.pfan { self.pfan = pf; self.fan = pf; nuovo = true; }
        let camb = p.g("camb");
        if camb >= 1.0 {
            self.tenuta += s;
            if self.tenuta >= camb {
                nuovo = true;
                if p.g("regia") > 0.0 && fantasie > 1 { self.fan = (self.fan + 1 + self.ri(fantasie - 1)) % fantasie; }
            }
        }
        let ora = self.leggi(p);
        let cambi = ora.iter().zip(&self.prima).filter(|(a, b)| a != b).count();
        self.prima = ora;
        // un preset cambia tante cose insieme: stacco, come nella pagina
        if nuovo || cambi > 1 { self.taglio(p); }
        if nuovo { self.tenuta = 0.0; }
        Passato { s, v, kick, nuovo, cambi }
    }

    /// un comando della pagina e' arrivato in questo fotogramma?
    pub fn comando(&mut self, p: &Pag<D>, k: usize) -> bool { let si = self.cmd[k] != p.cmd[k]; self.cmd[k] = p.cmd[k]; si }

    fn bande(&mut self, s: f32, kick: f32, x: &Option<[f32; 64]>, eco: Option<f32>) {
        for i in 0..BAN {
            let mut v = 0.0;
            if let Some(x) = x {
                // da 1,5 righe da 47 Hz in su, ognuna larga 1,4 volte quella prima; le 64 fasce partono da 40 Hz
                let f = |k: f32| (64.0 * (70.0 * 1.4f32.powf(k) / 40.0).ln() / 300f32.ln()).clamp(0.0, 63.0);
                let (a, b) = (f(i as f32) as usize, (f(i as f32 + 1.0).ceil() as usize).min(64));
                let b = b.max(a + 1);
                let m = x[a..b].iter().sum::<f32>() / (b - a) as f32;
                self.pbk[i] = m.max(0.12).max(self.pbk[i] * (-s / 7.0).exp());
                v = ((m / self.pbk[i] - 0.35).max(0.0) / 0.65).powf(1.6);
            } else if let Some(imp) = eco { v = 0.3 * noi(i as f64 * 1.7, self.tl * 2.2, 3.0).max(0.0) + imp * 0.35 * (-(i as f32) * 0.25).exp(); }
            if i < 5 { v = v.max(kick * (1.0 - i as f32 * 0.12)); }
            self.ban[i] += (v - self.ban[i]) * (1.0 - (-s * if v > self.ban[i] { 32.0 } else { 7.0 }).exp());
        }
    }

    /// battito dell'orologio, per quando la musica non comanda. `sempre`: anche coi kick (scatti "a tempo" e "tutti e due")
    pub fn orologio(&mut self, v: f32, bat: f32, sempre: bool) -> bool {
        self.tb += v * bat / 60.0;
        if self.tb < 1.0 { return false; }
        self.tb %= 1.0;
        sempre || !self.audio || self.tk > 4.0
    }

    /// i cinque colori di adesso: mix A/B, giro di tinta, complementari
    pub fn colori(&self, p: &Pag<D>) -> [[f32; 3]; 5] {
        let c = self.tinte.mix((self.zg("mix") + self.mm("mix")).min(1.0));
        let (inv, hr) = ((p.g("inv") > 0.0) != (self.mm("inv") > 0.5), (p.g("tinta") + self.giro + self.mm("tinta") * 120.0).to_radians());
        std::array::from_fn(|i| {
            let mut v = [c[i * 4], c[i * 4 + 1], c[i * 4 + 2]];
            if hr != 0.0 {
                let (co, si) = (hr.cos(), hr.sin());
                let dt = (v[0] + v[1] + v[2]) / 3.0 * (1.0 - co);
                v = std::array::from_fn(|k| v[k] * co + 0.57735 * (v[(k + 2) % 3] - v[(k + 1) % 3]) * si + dt);
            }
            if inv { let s = v[0].max(v[1]).max(v[2]) + v[0].min(v[1]).min(v[2]); v = v.map(|x| s - x); }
            v.map(|x| x.clamp(0.0, 1.0))
        })
    }

    /// stacco: l'immagine di prima resta e svanisce, o si trascina nel mosh se e' continuo
    pub fn taglio(&mut self, p: &Pag<D>) {
        if self.primo { return; }
        if p.g("smosh") > 0.0 && p.g("mcon") > 0.02 { self.moshe = 1.0; } else { self.taglia = true; }
    }

    /// dalla tela `aa` all'uscita
    pub fn finisci(&mut self, kit: &mut Kit, g: &mut Ctx, p: &Pag<D>, s: f32, k: &Coda) {
        let (w, h) = (self.dis.0 as f32, self.dis.1 as f32);
        let u1 = w.min(h) / 1080.0;
        let sem = self.caso.n() * 99.0;
        let mosh = if p.g("smosh") > 0.0 { (self.moshe * 1.6).min(1.0).max(self.zg("mcon") + self.mm("mcon")).clamp(0.0, 1.0) } else { 0.0 };
        self.moshe = (self.moshe - s / p.g("mdur").max(0.1)).max(0.0);
        let (con, gra, vig, asse, mblo, mvel) = (self.zg("con"), self.zg("gra"), self.zg("vig"), self.zg("asse"), p.g("mblo"), p.g("mvel"));
        let (d, dis, te) = (g.device, self.dis, &mut self.te);
        let nuova = || mk(d, dis.0, dis.1, OUTF);
        if std::mem::take(&mut self.taglia) {
            // l'ultima immagine uscita diventa quella da cui si dissolve
            let sn = te.sn.get_or_insert_with(nuova);
            let ul = match (&te.m, self.ul) { (Some(m), Qui::M1) => &m[0], _ => &te.cp };
            kit.pass(g, CP, &sn.view, &[&ul.view, &ul.view], &[0.0; 4]);
            self.sfuma = 1.0;
        }
        let df = if p.g("sblur") > 0.0 { k.dof } else { 0.0 };
        if df > 0.01 {
            let r = df * 1.6 * u1;
            let x = te.d.get_or_insert_with(|| std::array::from_fn(|_| mk(d, dis.0 / 2, dis.1 / 2, OUTF)));
            kit.pass(g, BL, &x[0].view, &[&te.aa.view], &[r * 2.0 / w, 0.0, 0.0, 0.0]);
            kit.pass(g, BL, &x[1].view, &[&x[0].view], &[0.0, r * 2.0 / h, 0.0, 0.0]);
        }
        kit.pass(g, BL, &te.b[0].view, &[&te.aa.view], &[1.4 / te.b[0].w as f32, 0.0, k.so, 0.0]);
        kit.pass(g, BL, &te.b[1].view, &[&te.b[0].view], &[0.0, 1.4 / te.b[0].h as f32, 0.0, 0.0]);
        let sf = te.d.as_ref().filter(|_| df > 0.01).map_or(&te.aa, |x| &x[1]);
        kit.pass(g, CO, &te.co.view, &[&te.aa.view, &sf.view, &te.b[1].view], &[
            k.spec, k.asp, k.abe * 0.0011, k.bag, con, k.lumi, k.mac, k.lim, gra, vig, sem, (df * 6.0).min(1.0), k.ruo, asse, k.zo.max(0.05), k.ro.cos(), k.ro.sin(), k.j[0], k.j[1], 0.0, k.k[0], k.k[1], k.k[2], 0.0,
        ]);
        self.ul = Qui::Cp;
        self.fuori = Qui::Cp;
        if mosh > 0.01 && !self.primo {
            let b = (mblo * u1).round().max(4.0) as u32;
            if te.fl.as_ref().is_none_or(|f| f.0 != b) { te.fl = Some((b, mk(d, dis.0.div_ceil(b), dis.1.div_ceil(b), OUTF))); }
            let f = &te.fl.as_ref().unwrap().1;
            kit.pass(g, FL, &f.view, &[&te.co.view, &te.cp.view], &[1.0 / w, 1.0 / h, b as f32 / w, b as f32 / h]);
            let nata = te.m.is_none();
            let m = te.m.get_or_insert_with(|| [nuova(), nuova()]);
            let pr = if nata || !self.mosso { &te.cp } else { &m[0] };
            kit.pass(g, MO, &m[1].view, &[&te.co.view, &pr.view, &f.view], &[mosh, self.last % 600.0, f.w as f32, f.h as f32, 1.0 / w, 1.0 / h, mvel, 0.0]);
            m.swap(0, 1);
            self.ul = Qui::M1;
            self.fuori = Qui::M1;
        }
        self.mosso = self.ul == Qui::M1;
        if self.sfuma > 0.0 {
            let x = self.sfuma;
            let a = if self.mosso { &te.m.as_ref().unwrap()[0] } else { &te.co };
            let fi = te.fi.get_or_insert_with(nuova);
            kit.pass(g, CP, &fi.view, &[&a.view, &te.sn.as_ref().unwrap().view], &[x * x * (3.0 - 2.0 * x), 0.0, 0.0, 0.0]);
            self.sfuma -= s / p.g("dis3").max(0.9);
            self.fuori = Qui::Fi;
        }
        std::mem::swap(&mut te.co, &mut te.cp);
        self.primo = false;
    }

    pub fn out(&self) -> Option<&wgpu::TextureView> {
        Some(match self.fuori { Qui::Cp => &self.te.cp.view, Qui::M1 => &self.te.m.as_ref()?[0].view, Qui::Fi => &self.te.fi.as_ref()?.view })
    }
}

impl Tele {
    fn new(d: &wgpu::Device, (w, h): (u32, u32)) -> Self {
        let m = |k: u32| mk(d, (w / k).max(4), (h / k).max(4), OUTF);
        Self { aa: m(1), d: None, b: [m(6), m(6)], co: m(1), cp: m(1), m: None, sn: None, fi: None, fl: None }
    }
}

/// segni disegnati a istanze (strisce di `vert` vertici), sommati o in trasparenza
pub fn pipeline(d: &wgpu::Device, nome: &'static str, m: &wgpu::ShaderModule, pl: &wgpu::PipelineLayout, (vs, fs): (&'static str, &'static str), passo: u64, attributi: &[wgpu::VertexAttribute], fmt: wgpu::TextureFormat, dietro: wgpu::BlendFactor) -> wgpu::RenderPipeline {
    let c = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: dietro, operation: wgpu::BlendOperation::Add };
    let b = [Some(wgpu::VertexBufferLayout { array_stride: passo, step_mode: wgpu::VertexStepMode::Instance, attributes: attributi })];
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(nome), layout: Some(pl),
        vertex: wgpu::VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: if attributi.is_empty() { &[] } else { &b } },
        fragment: Some(wgpu::FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState { color: c, alpha: c }), write_mask: wgpu::ColorWrites::ALL })] }),
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
    })
}
/// uniform al suo binding, col passo dinamico se `din`
pub fn ub(binding: u32, din: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: din, min_binding_size: None }, count: None }
}
pub fn buf(d: &wgpu::Device, nome: &'static str, byte: usize, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    d.create_buffer(&wgpu::BufferDescriptor { label: Some(nome), size: byte as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}
pub fn at(view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })
}

#[cfg(test)]
pub fn valida(nome: &str, src: &str) {
    let m = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| panic!("{nome}: {}", e.emit_to_string(src)));
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{nome}: {}", e.emit_to_string(src)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_validi() { for p in passi() { valida(p.fs, &p.src); } }

    #[test]
    fn rumore_come_la_pagina() {
        // hh(3,-2,7) e noi(1.3,-0.4,2.2) calcolati nella pagina
        assert!((hh(3, -2, 7) - HH).abs() < 1e-6 && (noi(1.3, -0.4, 2.2) - NOI).abs() < 1e-5, "{} {}", hh(3, -2, 7), noi(1.3, -0.4, 2.2));
    }
    const HH: f32 = 0.2422112;
    const NOI: f32 = 0.3836096;
}

/// misure sulla scheda vera, senza finestra: `cargo test --release misura_trio -- --ignored --nocapture`
#[cfg(test)]
mod misure {
    use serde_json::json;
    use std::time::Instant;

    macro_rules! misura {
        ($mod:ident, $tipo:ident, $casi:expr) => {{
            let (dev, q) = crate::tessuto::misure::device();
            let t0 = Instant::now();
            let mut g = crate::$mod::Gpu::new(&dev);
            g.aspetta();
            eprintln!("{}: shader pronti in {} ms", stringify!($mod), t0.elapsed().as_millis());
            for (i, (nome, v)) in $casi.into_iter().enumerate() {
                let mut p = crate::$mod::$tipo::default();
                p.apply(&v);
                let mut t = 1.0f32;
                let mut cpu = 0.0;
                let mut serie = |n: u32| {
                    let t0 = Instant::now();
                    cpu = 0.0;
                    for _ in 0..n {
                        g.begin();
                        let mut enc = dev.create_command_encoder(&Default::default());
                        let c0 = Instant::now();
                        g.frame(&dev, &q, &mut enc, i, &p, &[0.0; 4], t, (3840, 2160));
                        cpu += c0.elapsed().as_secs_f64() * 1000.0 / n as f64;
                        q.submit([enc.finish()]);
                        t += 1.0 / 60.0;
                    }
                    dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                    t0.elapsed().as_secs_f64() * 1000.0 / n as f64
                };
                serie(40);
                let best = (0..3).map(|_| serie(20)).fold(f64::MAX, f64::min);
                eprintln!("{} {nome:18} {best:6.2} ms (di cui processore {cpu:5.2})", stringify!($mod));
            }
        }};
    }

    #[test]
    #[ignore]
    fn misura_trio() {
        misura!(griglie, Griglie, [("base", json!({})), ("pixel", json!({ "fan": 2, "quan": 3 })), ("trama piccola", json!({ "fan": 6, "cel": 0.35 })), ("blocchi zoom .5", json!({ "fan": 1, "zoom": 0.5, "rol": 45 })), ("mosh e blur", json!({ "dof": 1, "mcon": 0.6 }))]);
        misura!(processi, Processi, [("fibre", json!({})), ("gusci 3x", json!({ "fan": 1, "quan": 3, "rag": 2 })), ("sinapsi 3x", json!({ "fan": 2, "quan": 3 })), ("fasci 3x", json!({ "fan": 3, "quan": 3 })), ("membrana 3x", json!({ "fan": 6, "quan": 3 }))]);
        misura!(dati, Dati, [("codice", json!({})), ("matrice piccola", json!({ "fan": 1, "sca": 0.4 })), ("coordinate 3x", json!({ "fan": 2, "quan": 3 })), ("onde 3x", json!({ "fan": 3, "quan": 3 })), ("frammenti", json!({ "fan": 4 })), ("frammenti 3x", json!({ "fan": 4, "quan": 3 })), ("colate 3x", json!({ "fan": 6, "quan": 3 })), ("sciame 3x", json!({ "fan": 7, "quan": 3 })), ("legami 3x", json!({ "fan": 10, "quan": 3 })), ("nove pannelli", json!({ "fan": 3, "pan": 9, "pav": 2 }))]);
    }
}
