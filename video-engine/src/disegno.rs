//! Disegno a tratti sulla scheda video, come un canvas 2D (28/12/2026): linee spezzate, rettangoli e aree con
//! sfumatura, dischi, archi, scritte, riquadri che tagliano. Serve al Tessuto Spectra (spectra2.rs).
//!
//! Ogni segno e' un'istanza da 64 byte e si disegnano nell'ordine in cui arrivano. I bordi sono sfumati sulla
//! copertura del punto, come fa il browser. Nelle spezzate ogni punto appartiene a un solo tratto (si taglia sulla
//! bisettrice): cosi' una linea trasparente non si scurisce nei gomiti.

use crate::catena::F16;
use crate::pagina::{Ctx, Tx};
use ab_glyph::{point, Font, FontArc, PxScale};
use std::collections::HashMap;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Segno { a: [f32; 4], b: [f32; 4], g: [f32; 4], c: [[u8; 4]; 2], k: [u32; 2] }
const TRATTO: u32 = 0;
const DISCO: u32 = 1;
const LETTERA: u32 = 2;
const RETT: u32 = 3;
const AREA: u32 = 4;
const FETTA: u32 = 5;
const STORIA: u32 = 6;

pub type Col = [u8; 4];
/// sfumatura da un punto all'altro
#[derive(Clone, Copy)]
pub struct Sfuma { pub p: [f32; 4], pub c: [Col; 2] }
impl From<Col> for Sfuma { fn from(c: Col) -> Self { Sfuma { p: [0.0; 4], c: [c, c] } } }
#[derive(Clone, Copy, PartialEq)]
pub enum Lato { Sx, Centro, Dx }
#[derive(Clone, Copy, PartialEq)]
pub enum Riga { Alto, Mezzo, Base, Basso }

/// riquadri che tagliano: al massimo dieci
pub const RIQ: usize = 10;

pub struct Foglio {
    pub v: Vec<Segno>,
    pub riq: [[f32; 4]; RIQ],
    n: u32,
    /// spostamento e rotazione di quello che segue
    pub o: [f32; 2],
    co: f32,
    si: f32,
    /// scritte da disegnare: segno e lettera (la texture si riempie dopo)
    lettere: Vec<(usize, char, bool, u16)>,
    /// passo di una lettera, salita e discesa, sul corpo
    car: [f32; 3],
}
impl Foglio {
    pub fn new(m: &Mano) -> Self { Foglio { v: Vec::new(), riq: [[0.0; 4]; RIQ], n: 0, o: [0.0; 2], co: 1.0, si: 0.0, lettere: Vec::new(), car: m.car } }
    /// da qui in poi si disegna solo in questo riquadro
    pub fn taglia(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.n = (self.n + 1).min(RIQ as u32);
        self.riq[self.n as usize - 1] = [x, y, x + w, y + h];
        self.centro(x, y, 0.0);
    }
    /// zero degli assi e giro
    pub fn centro(&mut self, x: f32, y: f32, giro: f32) { (self.o, self.co, self.si) = ([x, y], giro.cos(), giro.sin()); }
    fn t(&self, p: (f32, f32)) -> [f32; 2] { [self.o[0] + p.0 * self.co - p.1 * self.si, self.o[1] + p.0 * self.si + p.1 * self.co] }
    fn metti(&mut self, a: [f32; 4], b: [f32; 4], g: [f32; 4], c: [Col; 2], tipo: u32) {
        if c[0][3] == 0 && c[1][3] == 0 || self.v.len() >= 600_000 { return; }
        self.v.push(Segno { a, b, g, c, k: [tipo, self.n.max(1) - 1] });
    }
    /// spezzata con colore e spessore per ogni tratto; `chiudi`: torna al primo punto; `tonda`: capi tondi
    pub fn tratti(&mut self, p: &[(f32, f32)], chiudi: bool, tonda: bool, f: impl Fn(usize) -> (Col, f32)) {
        // i punti uguali al precedente non danno una direzione
        let mut q: Vec<([f32; 2], usize)> = Vec::with_capacity(p.len() + 1);
        for (i, x) in p.iter().enumerate() { let t = self.t(*x); if q.last().is_none_or(|(u, _)| (u[0] - t[0]).abs() + (u[1] - t[1]).abs() > 1e-3) { q.push((t, i)); } }
        if chiudi && q.len() > 2 { let a = q[0].0; let z = q[q.len() - 1].0; if (a[0] - z[0]).abs() + (a[1] - z[1]).abs() > 1e-3 { q.push((a, p.len())); } }
        if q.len() < 2 { return; }
        let n = q.len() - 1;
        let d: Vec<[f32; 2]> = q.windows(2).map(|w| { let (x, y) = (w[1].0[0] - w[0].0[0], w[1].0[1] - w[0].0[1]); let l = x.hypot(y); [x / l, y / l] }).collect();
        // piano del gomito fra due direzioni; se la linea torna indietro ognuna tiene il suo
        let bis = |a: [f32; 2], b: [f32; 2], sua: [f32; 2]| { let s = [a[0] + b[0], a[1] + b[1]]; let l = s[0].hypot(s[1]); if l < 0.2 { sua } else { [s[0] / l, s[1] / l] } };
        for i in 0..n {
            let prima = if i > 0 { Some(d[i - 1]) } else if chiudi { Some(d[n - 1]) } else { None };
            let dopo = if i + 1 < n { Some(d[i + 1]) } else if chiudi { Some(d[0]) } else { None };
            let (a, b) = (prima.map_or([0.0; 2], |x| bis(x, d[i], d[i])), dopo.map_or([0.0; 2], |x| bis(d[i], x, d[i])));
            let (c, w) = f(q[i + 1].1.max(1) - 1);
            self.metti([q[i].0[0], q[i].0[1], q[i + 1].0[0], q[i + 1].0[1]], [w / 2.0, if tonda { 1.0 } else { 0.0 }, 0.0, 0.0], [a[0], a[1], b[0], b[1]], [c, c], TRATTO);
        }
    }
    pub fn linea(&mut self, p: &[(f32, f32)], chiudi: bool, c: Col, w: f32) { self.tratti(p, chiudi, false, |_| (c, w)); }
    pub fn segm(&mut self, a: (f32, f32), b: (f32, f32), c: Col, w: f32) { self.linea(&[a, b], false, c, w); }
    /// arco di `lungo` radianti; `tr`: tratto pieno e vuoto lungo l'arco
    pub fn arco(&mut self, x: f32, y: f32, r: f32, da: f32, lungo: f32, c: Col, w: f32, tr: Option<(f32, f32)>) {
        let pezzo = |s: &mut Self, a: f32, l: f32| {
            let tutto = l >= std::f32::consts::TAU - 1e-4;
            let n = ((l * (r.max(1.0) * 1.2).sqrt()).ceil() as usize).clamp(1, 400);
            let p: Vec<_> = (0..if tutto { n } else { n + 1 }).map(|i| { let t = a + l * i as f32 / n as f32; (x + t.cos() * r, y + t.sin() * r) }).collect();
            s.linea(&p, tutto, c, w);
        };
        let Some((on, off)) = tr else { return pezzo(self, da, lungo) };
        if r < 0.5 || on + off < 0.5 { return; }
        let (mut a, on, passo) = (0.0, on / r, (on + off.max(0.0)) / r);
        while a < lungo { pezzo(self, da + a, on.min(lungo - a)); a += passo; }
    }
    /// ellisse vuota, senza giro
    pub fn ellisse(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: Col, w: f32) {
        let n = 200;
        let p: Vec<_> = (0..n).map(|i| { let t = i as f32 / n as f32 * std::f32::consts::TAU; (x + t.cos() * rx, y + t.sin() * ry) }).collect();
        self.linea(&p, true, c, w);
    }
    pub fn disco(&mut self, x: f32, y: f32, r: f32, c: Col) { let p = self.t((x, y)); self.metti([p[0], p[1], r, 0.0], [0.0; 4], [0.0; 4], [c, c], DISCO); }
    /// rettangolo pieno (senza giro)
    pub fn rett(&mut self, x: f32, y: f32, w: f32, h: f32, c: impl Into<Sfuma>) {
        let s = c.into();
        let (a, b) = (self.t((x, y)), self.t((x + w, y + h)));
        let g = self.asse(s.p);
        self.metti([a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])], [0.0; 4], g, s.c, RETT);
    }
    fn asse(&self, p: [f32; 4]) -> [f32; 4] { let (a, b) = (self.t((p[0], p[1])), self.t((p[2], p[3]))); [a[0], a[1], b[0], b[1]] }
    /// area fra una spezzata che va da un lato all'altro e un'altra con le stesse ascisse (senza giro)
    pub fn area(&mut self, p: &[(f32, f32)], sotto: impl Fn(usize) -> f32, c: impl Into<Sfuma>) {
        let s = c.into();
        let g = self.asse(s.p);
        for i in 1..p.len() {
            let mut q = [(p[i - 1].0, p[i - 1].1, sotto(i - 1)), (p[i].0, p[i].1, sotto(i))];
            if q[0].0 > q[1].0 { q.swap(0, 1); }
            let [ox, oy] = self.o;
            self.metti([q[0].0 + ox, q[1].0 + ox, 0.0, 0.0], [q[0].1 + oy, q[1].1 + oy, q[0].2 + oy, q[1].2 + oy], g, s.c, AREA);
        }
    }
    /// poligono attorno allo zero, sfumato dal raggio `r0` al raggio `r1`
    pub fn ventaglio(&mut self, p: &[(f32, f32)], r0: f32, r1: f32, c: [Col; 2]) {
        let z = self.t((0.0, 0.0));
        for i in 0..p.len() { let (a, b) = (self.t(p[i]), self.t(p[(i + 1) % p.len()])); self.metti([z[0], z[1], a[0], a[1]], [b[0], b[1], 0.0, 0.0], [r0, r1, 0.0, 0.0], c, FETTA); }
    }
    /// la storia dello spettro come immagine: variante e quanti passi mostra
    pub fn storia(&mut self, w: f32, h: f32, var: u32, quanti: f32, ultima: usize) {
        let [x, y] = self.o;
        self.metti([x, y, x + w, y + h], [var as f32, quanti, ultima as f32, 0.0], [0.0; 4], [[255; 4]; 2], STORIA);
    }

    pub fn largo(&self, s: &str, corpo: f32) -> f32 { s.chars().count() as f32 * self.car[0] * corpo }
    #[allow(clippy::too_many_arguments)]
    pub fn testo(&mut self, s: &str, x: f32, y: f32, corpo: f32, nero: bool, lato: Lato, riga: Riga, c: Col) {
        let [passo, su, giu] = self.car;
        let k = 1.0 / (su + giu);
        let x = x - self.largo(s, corpo) * match lato { Lato::Sx => 0.0, Lato::Centro => 0.5, Lato::Dx => 1.0 };
        let y = y + corpo * match riga { Riga::Alto => su * k, Riga::Mezzo => (su - giu) * k / 2.0, Riga::Base => 0.0, Riga::Basso => -giu * k };
        // sopra i 400 punti si ingrandisce
        let lato = (corpo.round() as u16).clamp(4, 400);
        for (i, ch) in s.chars().enumerate() {
            if ch == ' ' { continue; }
            let p = self.t((x + i as f32 * passo * corpo, y));
            let q = corpo / lato as f32;
            self.lettere.push((self.v.len(), ch, nero, lato));
            // la misura vera si scrive quando la lettera ha un posto nella texture
            self.metti([p[0], p[1], q, 0.0], [0.0; 4], [0.0; 4], [c, c], LETTERA);
            if self.lettere.last().is_some_and(|l| l.0 == self.v.len()) { self.lettere.pop(); }
        }
    }
}

const SRC: &str = r#"
struct U { res: vec2<f32>, al: f32, z: f32, fondo: vec4<f32>, riq: array<vec4<f32>, 10>, lut: array<vec4<f32>, 256> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var F: texture_2d<f32>;
@group(0) @binding(2) var S: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) p: vec2<f32>, @location(1) @interpolate(flat) a: vec4<f32>, @location(2) @interpolate(flat) b: vec4<f32>, @location(3) @interpolate(flat) g: vec4<f32>, @location(4) @interpolate(flat) c: vec4<f32>, @location(5) @interpolate(flat) d: vec4<f32>, @location(6) @interpolate(flat) k: vec2<u32>, @location(7) t: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) vi: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>, @location(2) g: vec4<f32>, @location(3) c: vec4<f32>, @location(4) d: vec4<f32>, @location(5) k: vec2<u32>) -> VO {
    let q = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let s = q * 2.0 - 1.0;
    var o: VO;
    var p = mix(a.xy, a.zw, q);
    o.t = q;
    if (k.x == 0u) {
        let e = a.zw - a.xy;
        let l = max(length(e), 1e-4);
        let n = e / l;
        p = select(a.xy, a.zw, q.x > 0.5) + n * s.x * (b.x + 1.0) + vec2<f32>(-n.y, n.x) * s.y * (b.x + 1.0);
    } else if (k.x == 1u) { p = a.xy + s * (a.z + 1.0); }
    else if (k.x == 2u) { p = mix(a.xy, a.zw, q); o.t = mix(g.xy, g.zw, q); }
    else if (k.x == 3u) { p += s; }
    else if (k.x == 4u) {
        // le colonne si toccano: nessun bordo sfumato ai lati
        let m = 1.0 + vec2<f32>(abs(b.y - b.x), abs(b.w - b.z)) / max(a.y - a.x, 0.01);
        p = vec2<f32>(mix(a.x, a.y, q.x), select(select(b.x, b.y, q.x > 0.5) - min(m.x, 400.0), select(b.z, b.w, q.x > 0.5) + min(m.y, 400.0), q.y > 0.5));
    } else if (k.x == 5u) { p = select(select(a.xy, a.zw, vi == 1u), b.xy, vi >= 2u); }
    o.pos = vec4<f32>(p.x / u.res.x * 2.0 - 1.0, 1.0 - p.y / u.res.y * 2.0, 0.0, 1.0);
    o.p = p; o.a = a; o.b = b; o.g = g; o.c = c; o.d = d; o.k = k;
    return o;
}
// quanto di un punto largo uno copre una striscia di mezza larghezza w, a distanza d dal centro
fn striscia(d: f32, w: f32) -> f32 { return clamp(w + 0.5 - d, 0.0, 1.0) - clamp(0.5 - w - d, 0.0, 1.0); }
fn colonna(k: i32) -> i32 { return ((k >> 1u) + 256) % 256; }
fn valore(x: i32, r: i32, ultima: i32, v: i32) -> vec3<f32> {
    let ny = select(256, 48, v == 3);
    let y = clamp(r, 0, ny - 1);
    var i = ny - 1 - y;
    if (v == 2) { i = i32(abs(f32(y) / 255.0 * 2.0 - 1.0) * 255.0); }
    let k = textureLoad(S, vec2<i32>((colonna(clamp(x, 0, 511)) + ultima + 1) % 256, i + select(0, 256, v == 3)), 0).r;
    return u.lut[i32(k * 255.0 + 0.5)].rgb;
}
@fragment fn fs(i: VO) -> @location(0) vec4<f32> {
    let r = u.riq[i.k.y];
    if (any(i.p < r.xy) || any(i.p >= r.zw)) { discard; }
    var k = 0.0;
    var f = 0.0;
    if (i.k.x == 0u) {
        let e = i.a.zw - i.a.xy;
        let l = max(length(e), 1e-4);
        let n = e / l;
        let q = i.p - i.a.xy;
        let s = dot(q, n);
        let v = abs(dot(q, vec2<f32>(-n.y, n.x)));
        let ga = any(i.g.xy != vec2<f32>(0.0));
        let gb = any(i.g.zw != vec2<f32>(0.0));
        if (ga && dot(q, i.g.xy) < 0.0) { discard; }
        if (gb && dot(i.p - i.a.zw, i.g.zw) >= 0.0) { discard; }
        let fuori = max(-s, s - l);
        k = striscia(v, i.b.x);
        if (fuori > 0.0 && (i.b.y > 0.5 || select(gb, ga, s < 0.0))) { k = striscia(length(vec2<f32>(fuori, v)), i.b.x); }
        else {
            if (!ga) { k *= clamp(s + 0.5, 0.0, 1.0); }
            if (!gb) { k *= clamp(l - s + 0.5, 0.0, 1.0); }
        }
    } else if (i.k.x == 1u) { k = clamp(i.a.z + 0.5 - length(i.p - i.a.xy), 0.0, 1.0); }
    else if (i.k.x == 2u) { k = pow(textureSampleLevel(F, smp, i.t, 0.0).r, 0.7); }
    else if (i.k.x == 3u) {
        let q = clamp(min(i.p + 0.5, i.a.zw) - max(i.p - 0.5, i.a.xy), vec2<f32>(0.0), vec2<f32>(1.0));
        k = q.x * q.y;
    } else if (i.k.x == 4u) {
        let w = max(i.a.y - i.a.x, 0.01);
        let x = clamp((i.p.x - i.a.x) / w, 0.0, 1.0);
        let m = vec2<f32>(i.b.y - i.b.x, i.b.w - i.b.z) / w;
        k = clamp((i.p.y - mix(i.b.x, i.b.y, x)) / sqrt(1.0 + m.x * m.x) + 0.5, 0.0, 1.0) * clamp((mix(i.b.z, i.b.w, x) - i.p.y) / sqrt(1.0 + m.y * m.y) + 0.5, 0.0, 1.0);
    } else if (i.k.x == 5u) { k = 1.0; f = clamp((length(i.p - i.a.xy) - i.g.x) / max(i.g.y - i.g.x, 1e-3), 0.0, 1.0); }
    else {
        // storia: tempo e frequenza scambiati nella variante in verticale
        let v = i32(i.b.x);
        var q = (i.p - i.a.xy) / (i.a.zw - i.a.xy);
        if (v == 1) { q = vec2<f32>(1.0 - q.y, 1.0 - q.x); }
        let ny = select(256.0, 48.0, v == 3);
        let z = vec2<f32>(512.0 - i.b.y + q.x * i.b.y, q.y * ny);
        let u0 = i32(i.b.z);
        if (v == 3) { let n = vec2<i32>(floor(z)); return vec4<f32>(valore(n.x, n.y, u0, v), 1.0); }
        let y = z - 0.5;
        let n = vec2<i32>(floor(y));
        let t = fract(y);
        return vec4<f32>(mix(mix(valore(n.x, n.y, u0, v), valore(n.x + 1, n.y, u0, v), t.x), mix(valore(n.x, n.y + 1, u0, v), valore(n.x + 1, n.y + 1, u0, v), t.x), t.y), 1.0);
    }
    if (i.k.x == 3u || i.k.x == 4u) {
        let e = i.g.zw - i.g.xy;
        let l = dot(e, e);
        if (l > 0.0) { f = clamp(dot(i.p - i.g.xy, e) / l, 0.0, 1.0); }
    }
    let c = mix(i.c, i.d, f);
    let a = c.a * k;
    return vec4<f32>(c.rgb * a, a);
}
@vertex fn vs_velo(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(f32((i << 1u) & 2u) * 2.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0); }
@fragment fn fs_velo() -> @location(0) vec4<f32> { return vec4<f32>(u.fondo.rgb * u.al, u.al); }
"#;

/// lato della texture delle lettere
const CASSA: u32 = 2048;
/// quello che serve per disegnare, comune a tutti i canali
pub struct Mano {
    bgl: wgpu::BindGroupLayout,
    smp: wgpu::Sampler,
    segni: wgpu::RenderPipeline,
    velo: wgpu::RenderPipeline,
    font: [FontArc; 2],
    car: [f32; 3],
    cassa: (wgpu::Texture, wgpu::TextureView),
    /// dove sta ogni lettera: angolo e misura nella texture, distanza dalla penna
    posti: HashMap<(char, bool, u16), [f32; 6]>,
    libero: [u32; 3],
}
impl Mano {
    pub fn new(d: &wgpu::Device) -> Self {
        let tex = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("disegno"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                tex(1), tex(2),
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("disegno"), source: wgpu::ShaderSource::Wgsl(SRC.into()) });
        let pipe = |vs, fs, buffers: &[Option<wgpu::VertexBufferLayout>], topology| d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: F16, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
            primitive: wgpu::PrimitiveState { topology, ..Default::default() }, depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
        });
        let l = wgpu::FilterMode::Linear;
        let font: [FontArc; 2] = [&include_bytes!("../fonts/JetBrainsMono-400.ttf")[..], &include_bytes!("../fonts/JetBrainsMono-700.ttf")[..]].map(|b| FontArc::try_from_slice(b).expect("carattere incluso"));
        let (f, em) = (&font[0], font[0].units_per_em().unwrap_or(1000.0));
        let car = [f.h_advance_unscaled(f.glyph_id('0')) / em, f.ascent_unscaled() / em, -f.descent_unscaled() / em];
        let t = d.create_texture(&wgpu::TextureDescriptor { label: Some("lettere"), size: wgpu::Extent3d { width: CASSA, height: CASSA, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        let v = t.create_view(&Default::default());
        Self {
            segni: pipe("vs", "fs", &[Some(wgpu::VertexBufferLayout { array_stride: 64, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Unorm8x4, 4 => Unorm8x4, 5 => Uint32x2] })], wgpu::PrimitiveTopology::TriangleStrip),
            velo: pipe("vs_velo", "fs_velo", &[], wgpu::PrimitiveTopology::TriangleList),
            smp: d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: l, min_filter: l, ..Default::default() }),
            bgl, font, car, cassa: (t, v), posti: HashMap::new(), libero: [0; 3],
        }
    }
    /// posto di una lettera nella texture; None se la texture e' piena
    fn posto(&mut self, q: &wgpu::Queue, k: (char, bool, u16)) -> Option<[f32; 6]> {
        if let Some(p) = self.posti.get(&k) { return Some(*p); }
        let f = &self.font[k.1 as usize];
        let px = PxScale::from(k.2 as f32 * f.height_unscaled() / f.units_per_em().unwrap_or(1000.0));
        let Some(o) = f.outline_glyph(f.glyph_id(k.0).with_scale_and_position(px, point(0.0, 0.0))) else { self.posti.insert(k, [0.0; 6]); return Some([0.0; 6]) };
        let b = o.px_bounds();
        // un punto di margine per la lettura sfumata
        let (w, h) = (b.width().ceil() as u32 + 2, b.height().ceil() as u32 + 2);
        let [mut x, mut y, mut alta] = self.libero;
        if x + w > CASSA { (x, y, alta) = (0, y + alta, 0); }
        if y + h > CASSA { return None; }
        let mut d = vec![0u8; (w * h) as usize];
        o.draw(|gx, gy, v| if gx + 1 < w && gy + 1 < h { d[((gy + 1) * w + gx + 1) as usize] = (v * 255.0) as u8 });
        q.write_texture(wgpu::TexelCopyTextureInfo { texture: &self.cassa.0, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All }, &d, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: None }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        self.libero = [x + w, y, alta.max(h)];
        let p = [x as f32, y as f32, w as f32, h as f32, b.min.x - 1.0, b.min.y - 1.0];
        self.posti.insert(k, p);
        Some(p)
    }
}

/// memorie di un canale
pub struct Tavolo { ub: wgpu::Buffer, vb: wgpu::Buffer }
fn segni_buf(d: &wgpu::Device, n: usize) -> wgpu::Buffer { d.create_buffer(&wgpu::BufferDescriptor { label: Some("segni"), size: n as u64 * 64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }) }
impl Tavolo {
    pub fn new(d: &wgpu::Device) -> Self { Self { ub: d.create_buffer(&wgpu::BufferDescriptor { label: Some("disegno"), size: (8 + RIQ * 4 + 1024) as u64 * 4, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }), vb: segni_buf(d, 4000) } }
    /// disegna il foglio su `dst`: prima il fondo con opacita' `al` (1 = si riparte da pulito), poi i segni
    #[allow(clippy::too_many_arguments)]
    pub fn stampa(&mut self, m: &mut Mano, g: &mut Ctx, mut f: Foglio, dst: &Tx, fondo: [u8; 3], al: f32, lut: &[[u8; 3]; 256], storia: &wgpu::TextureView) {
        // la penna di ogni lettera passa in b, in a va il suo rettangolo
        for &(i, ..) in &f.lettere { f.v[i].b = f.v[i].a; }
        for _ in 0..2 {
            let piena = !f.lettere.iter().all(|&(i, c, nero, lato)| {
                let Some(p) = m.posto(g.queue, (c, nero, lato)) else { return false };
                let s = &mut f.v[i];
                let [x, y, q, _] = s.b;
                s.a = [x + p[4] * q, y + p[5] * q, x + (p[4] + p[2]) * q, y + (p[5] + p[3]) * q];
                s.g = [p[0], p[1], p[0] + p[2], p[1] + p[3]].map(|x| x / CASSA as f32);
                true
            });
            if !piena { break; }
            // texture piena: si riparte con le sole lettere di adesso
            m.posti.clear();
            m.libero = [0; 3];
        }
        let mut u = vec![dst.w as f32, dst.h as f32, al, 0.0];
        u.extend(fondo.map(|x| x as f32 / 255.0));
        u.push(1.0);
        u.extend(f.riq.iter().flatten());
        for c in lut { u.extend(c.map(|x| x as f32 / 255.0)); u.push(1.0); }
        g.queue.write_buffer(&self.ub, 0, bytemuck::cast_slice(&u));
        if (f.v.len() * 64) as u64 > self.vb.size() { self.vb = segni_buf(g.device, f.v.len() * 3 / 2); }
        if !f.v.is_empty() { g.queue.write_buffer(&self.vb, 0, bytemuck::cast_slice(&f.v)); }
        let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &m.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&m.cassa.1) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(storia) }, wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&m.smp) }] });
        let c = fondo.map(|x| x as f64 / 255.0);
        let load = if al < 1.0 { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color { r: c[0], g: c[1], b: c[2], a: 1.0 }) };
        let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("disegno"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &dst.view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })], ..Default::default() });
        r.set_bind_group(0, &bg, &[]);
        if al < 1.0 { r.set_pipeline(&m.velo); r.draw(0..3, 0..1); }
        if !f.v.is_empty() {
            r.set_pipeline(&m.segni);
            r.set_vertex_buffer(0, self.vb.slice(..));
            r.draw(0..4, 0..f.v.len() as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shader_valido() {
        let m = naga::front::wgsl::parse_str(super::SRC).unwrap_or_else(|e| panic!("{}", e.emit_to_string(super::SRC)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{}", e.emit_to_string(super::SRC)));
    }
}
