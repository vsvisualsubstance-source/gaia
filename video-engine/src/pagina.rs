//! Base comune dei generatori portati dalle pagine Tessuto (24/12/2026; la prima e' Cellule).
//! Qui ci sono le cose uguali per tutte: la tabella dei parametri coi limiti della pagina, le due
//! palette A e B con la dissolvenza, l'inversione, i bersagli dell'audio, e i passaggi a tutto
//! quadro (texture, un campionatore, un blocco di numeri).

use serde_json::{json, Map, Value};
use std::marker::PhantomData;

/// parametro: chiave, valore iniziale, minimo, massimo, intero
pub type Par = (&'static str, f32, f32, f32, bool);
/// quanti parametri al massimo ha una pagina
pub const MAXP: usize = 120;
/// quanti bersagli dell'audio al massimo
pub const MAXT: usize = 32;
/// quanti colori al massimo ha una palette
pub const MAXC: usize = 9;

/// com'e' fatta una pagina
pub trait Def: Copy + Clone + PartialEq + std::fmt::Debug + 'static {
    const P: &'static [Par];
    const COL_A: &'static [&'static str];
    const COL_B: &'static [&'static str];
    /// comandi che il canale esegue una volta sola ("goccia", ...)
    const CMD: &'static [&'static str];
    /// ritocco dopo i valori arrivati (`o` il messaggio, `v` i valori gia' nei limiti)
    fn dopo(_o: &Map<String, Value>, _v: &mut [f32]) {}
}

pub fn hex(s: &str) -> Option<[f32; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 || !s.is_ascii() { return None; }
    let c = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok().map(|x| x as f32 / 255.0);
    Some([c(0)?, c(2)?, c(4)?])
}
fn hex_of(c: [f32; 3]) -> String {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}
fn pal(h: &[&str]) -> [[f32; 3]; MAXC] { std::array::from_fn(|i| h.get(i).map_or([0.0; 3], |x| hex(x).unwrap())) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pag<D: Def> {
    pub v: [f32; MAXP],
    pub col: [[f32; 3]; MAXC],
    pub colb: [[f32; 3]; MAXC],
    /// cresce a ogni "restart": il canale ricomincia
    pub seq: u32,
    /// quante volte e' arrivato ogni comando di D::CMD
    pub cmd: [u32; 4],
    /// ultima inversione accesa (per "invert" e per l'inversione dall'audio)
    pub last_inv: f32,
    d: PhantomData<D>,
}

impl<D: Def> Default for Pag<D> {
    fn default() -> Self {
        let mut v = [0.0; MAXP];
        for (i, p) in D::P.iter().enumerate() { v[i] = p.1; }
        Self { v, col: pal(D::COL_A), colb: pal(D::COL_B), seq: 0, cmd: [0; 4], last_inv: 1.0, d: PhantomData }
    }
}

impl<D: Def> Pag<D> {
    pub fn ix(k: &str) -> usize { D::P.iter().position(|p| p.0 == k).unwrap_or_else(|| panic!("parametro {k}")) }
    pub fn g(&self, k: &str) -> f32 { self.v[Self::ix(k)] }

    /// solo le chiavi date, nei limiti; "reset" = tutti ai valori iniziali.
    /// Comandi: restart, swap (scambia A e B), invert (accende/spegne l'inversione) e quelli di D::CMD
    pub fn apply(&mut self, v: &Value) {
        if v.as_str() == Some("reset") { *self = Self { seq: self.seq, cmd: self.cmd, ..Self::default() }; return; }
        let Some(o) = v.as_object() else { return };
        for (k, x) in o {
            let (Some(i), Some(x)) = (D::P.iter().position(|p| p.0 == k), x.as_f64()) else { continue };
            let p = D::P[i];
            let x = (x as f32).clamp(p.2, p.3);
            self.v[i] = if p.4 { x.round() } else { x };
        }
        D::dopo(o, &mut self.v);
        if self.g("inv") > 0.0 { self.last_inv = self.g("inv"); }
        for (k, dst) in [("col", &mut self.col), ("colB", &mut self.colb)] {
            let Some(a) = o.get(k).and_then(|a| a.as_array()) else { continue };
            for (i, c) in a.iter().take(D::COL_A.len()).enumerate() {
                if let Some(c) = c.as_str().and_then(hex) { dst[i] = c; }
            }
        }
        let on = |k: &str| o.get(k).and_then(|x| x.as_bool()) == Some(true);
        if on("swap") { std::mem::swap(&mut self.col, &mut self.colb); }
        if on("invert") {
            let i = Self::ix("inv");
            self.v[i] = if self.v[i] > 0.0 { 0.0 } else { self.last_inv };
        }
        if on("restart") { self.seq = self.seq.wrapping_add(1); }
        for (i, k) in D::CMD.iter().enumerate() {
            if on(k) { self.cmd[i] = self.cmd[i].wrapping_add(1); }
        }
    }

    pub fn json(&self) -> Value {
        let mut m = Map::new();
        for (i, p) in D::P.iter().enumerate() { m.insert(p.0.into(), json!((self.v[i] as f64 * 1e5).round() / 1e5)); }
        m.insert("col".into(), json!(self.col[..D::COL_A.len()].iter().map(|c| hex_of(*c)).collect::<Vec<_>>()));
        m.insert("colB".into(), json!(self.colb[..D::COL_A.len()].iter().map(|c| hex_of(*c)).collect::<Vec<_>>()));
        Value::Object(m)
    }

    /// spinte dell'audio sui bersagli (la M della pagina), 0..2. `ear`: bassi, medi, alti, kick
    pub fn mods(&self, ear: &[f32; 4]) -> [f32; MAXT] {
        let mut m = [0f32; MAXT];
        for (d, a, e) in [("dbass", "abass", ear[0]), ("dmid", "amid", ear[1]), ("dhigh", "ahigh", ear[2]), ("dkick", "akick", ear[3])] {
            let (d, a) = (self.g(d) as usize, self.g(a));
            if d > 0 && d < MAXT { m[d] += e * a * if a > 0.5 { 1.0 + (a - 0.5) } else { 1.0 }; }
        }
        m.map(|x| x.min(2.0))
    }
    /// un ingresso audio agisce sul bersaglio `t`
    pub fn punta(&self, t: usize) -> bool {
        [("dbass", "abass"), ("dmid", "amid"), ("dhigh", "ahigh"), ("dkick", "akick")].iter().any(|(d, a)| self.g(d) as usize == t && self.g(a) > 0.0)
    }

    /// inversione da disegnare: modo e quantita'
    pub fn inversione(&self, m: f32) -> (f32, f32) {
        let inv = self.g("inv");
        let q0 = if inv > 0.0 { self.g("invq") } else { 0.0 };
        (if inv > 0.0 { inv } else { self.last_inv }, q0 + (1.0 - 2.0 * q0) * m.min(1.0))
    }
}

/// colori mostrati: inseguono le palette A e B con la dissolvenza
#[derive(Clone, Copy)]
pub struct Tinte([[[f32; 3]; MAXC]; 2]);
impl Tinte {
    pub fn new<D: Def>(p: &Pag<D>) -> Self { Self([p.col, p.colb]) }
    pub fn insegui<D: Def>(&mut self, p: &Pag<D>, dis: f32, sec: f32) {
        let k = if dis < 0.05 { 1.0 } else { 1.0 - (-sec / dis * 3.0).exp() };
        for (j, target) in [p.col, p.colb].iter().enumerate() {
            for i in 0..MAXC {
                for z in 0..3 { self.0[j][i][z] += (target[i][z] - self.0[j][i][z]) * k; }
            }
        }
    }
    /// il colore piu' vivo della palette A, a piena luce
    pub fn viva(&self) -> [f32; 3] { viva(&self.0[0]) }
    /// un vec4 per colore, col mix A/B
    pub fn mix(&self, m: f32) -> [f32; MAXC * 4] {
        let mut o = [0f32; MAXC * 4];
        for i in 0..MAXC {
            for z in 0..3 { o[i * 4 + z] = self.0[0][i][z] + (self.0[1][i][z] - self.0[0][i][z]) * m; }
        }
        o
    }
}

/// il colore piu' vivo di una palette, a piena luce e senza grigio (la TCOL della pagina)
pub fn viva(col: &[[f32; 3]]) -> [f32; 3] {
    let (mut b, mut m) = ([1.0, 0.0, 0.0], -1.0);
    for v in col {
        let a = v[0].max(v[1]).max(v[2]);
        let d = a - v[0].min(v[1]).min(v[2]);
        if d > m { m = d; b = v.map(|x| x / a.max(0.001)); }
    }
    let n = b[0].min(b[1]).min(b[2]);
    b.map(|x| (x - n) / (1.0 - n).max(0.001))
}

/// numeri a caso, 0..1
#[derive(Clone, Copy)]
pub struct Caso(u32);
impl Caso {
    pub fn new(seed: u32) -> Self { Self(seed | 1) }
    /// sempre zero (prove)
    #[cfg(test)]
    pub fn fermo() -> Self { Self(0) }
    pub fn n(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
}

pub const VS: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
"#;

/// numeri a caso dello shader, smoothstep del GLSL (anche coi limiti alla rovescia), lettura senza mip
pub const BASE: &str = r#"
fn h1(q: f32) -> f32 { var p = fract(q * 0.1031); p *= p + 33.33; p *= p + p; return fract(p); }
fn h2(q: vec2<f32>) -> f32 { var p = fract(q.xyx * 0.1031); p += dot(p, p.yzx + 33.33); return fract((p.x + p.y) * p.z); }
// come smoothstep del GLSL, anche coi limiti alla rovescia
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn tx(t: texture_2d<f32>, s: sampler, p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(t, s, p, 0.0); }
"#;
/// inversione (u.im modo, u.iq quantita') e giro di tinta
pub const COLORE: &str = r#"
fn inverti(c0: vec3<f32>) -> vec3<f32> {
    if (u.iq <= 0.0) { return c0; }
    let c = clamp(c0, vec3<f32>(0.0), vec3<f32>(1.0));
    let a = max(c.r, max(c.g, c.b));
    let b = min(c.r, min(c.g, c.b));
    var n = 1.0 - c;
    if (u.im > 1.5) { n = a + b - c; }
    if (u.im > 2.5) { n = 1.0 - a - b + c; }
    let w = min(n.r, min(n.g, n.b));
    if (u.im < 1.5 || u.im > 2.5) { n -= w * 0.75 * ss(0.12, 0.6, w); }
    return mix(c, n, u.iq);
}
fn hue(c: vec3<f32>, a: f32) -> vec3<f32> {
    let k = vec3<f32>(0.57735);
    return c * cos(a) + cross(k, c) * sin(a) + k * dot(k, c) * (1.0 - cos(a));
}
// limite dei bianchi (v66): il grigio in eccesso torna colore, della tinta vicina o della palette
fn bia(c: vec3<f32>, lim: f32, tc: vec3<f32>) -> vec3<f32> {
    let a = min(c.r, min(c.g, c.b));
    let b = max(c.r, max(c.g, c.b));
    let e = max(0.0, a - lim);
    let d = mix(tc, (c - a) / max(b - a, 0.001), ss(0.05, 0.2, b - a));
    return min(c - e + e * 0.75 * d, vec3<f32>(1.0));
}
"#;
/// a meta' (o meno), quattro letture
pub const SH_GIU: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_giu(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    for (var y = 0; y < 2; y++) { for (var x = 0; x < 2; x++) { c += min(tx(A, smp, i.uv + (vec2<f32>(f32(x), f32(y)) - 0.5) * vec2<f32>(u.dx, u.dy) * 2.0).rgb, vec3<f32>(4.0)); } }
    return vec4<f32>(c * 0.25, 1.0);
}
"#;
/// sfocatura gaussiana in una direzione, 17 letture
pub const SH_BLUR: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_blur(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    var w = 0.0;
    for (var k = -8; k <= 8; k++) {
        let x = f32(k);
        let g = exp(-x * x / 22.0);
        c += g * tx(A, smp, i.uv + vec2<f32>(u.dx, u.dy) * x).rgb;
        w += g;
    }
    return vec4<f32>(c / w, 1.0);
}
"#;

pub struct Tx {
    pub view: wgpu::TextureView,
    pub w: u32,
    pub h: u32,
}
pub fn mk(device: &wgpu::Device, w: u32, h: u32, fmt: wgpu::TextureFormat) -> Tx {
    let (w, h) = (w.max(1), h.max(1));
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pagina"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | if cfg!(test) { wgpu::TextureUsages::COPY_SRC } else { wgpu::TextureUsages::empty() },
        view_formats: &[],
    });
    Tx { view: tex.create_view(&Default::default()), w, h }
}

struct Pipe {
    bgl: wgpu::BindGroupLayout,
    p: wgpu::RenderPipeline,
}

/// passaggi a tutto quadro. Nello shader: le texture ai binding 0.., poi il campionatore `smp`,
/// poi le uniform `u` (tutti f32 in fila, le matrici di vec4 in fondo)
pub struct Kit {
    pipes: Vec<Pipe>,
    smp: wgpu::Sampler,
    ubufs: Vec<wgpu::Buffer>,
    upos: usize,
}
#[cfg(test)]
thread_local! {
    /// misure: il passaggio da saltare, per sapere quanto costa
    pub static SALTA: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
}
/// misura massima delle uniform di un passaggio
const UMAX: usize = 1024;

/// un passaggio da preparare: nome della funzione, sorgente completo, quante texture, formato
pub struct Passo {
    pub fs: &'static str,
    pub src: String,
    pub tex: usize,
    pub fmt: wgpu::TextureFormat,
}

impl Kit {
    pub fn new(device: &wgpu::Device, passi: &[Passo]) -> Self {
        let pipes = passi.iter().map(|p| {
            let f = wgpu::ShaderStages::FRAGMENT;
            let mut e: Vec<wgpu::BindGroupLayoutEntry> = (0..p.tex as u32)
                .map(|i| wgpu::BindGroupLayoutEntry { binding: i, visibility: f, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None })
                .collect();
            e.push(wgpu::BindGroupLayoutEntry { binding: p.tex as u32, visibility: f, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None });
            e.push(wgpu::BindGroupLayoutEntry { binding: p.tex as u32 + 1, visibility: f, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None });
            let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(p.fs), entries: &e });
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(p.fs), source: wgpu::ShaderSource::Wgsl(p.src.as_str().into()) });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
            let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(p.fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(p.fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: p.fmt, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
            Pipe { bgl, p: pipe }
        }).collect();
        let lin = wgpu::FilterMode::Linear;
        let smp = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: lin, min_filter: lin, ..Default::default() });
        Self { pipes, smp, ubufs: Vec::new(), upos: 0 }
    }

    /// a ogni frame, prima dei canali: le uniform si riusano
    pub fn begin(&mut self) { self.upos = 0; }

    pub fn pass(&mut self, g: &mut Ctx, k: usize, target: &wgpu::TextureView, tex: &[&wgpu::TextureView], data: &[f32]) {
        debug_assert!(data.len() * 4 <= UMAX);
        #[cfg(test)]
        if SALTA.with(|s| s.get()) == k { return; }
        if self.upos >= self.ubufs.len() {
            self.ubufs.push(g.device.create_buffer(&wgpu::BufferDescriptor { label: Some("pagina"), size: UMAX as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        let ub = &self.ubufs[self.upos];
        self.upos += 1;
        g.queue.write_buffer(ub, 0, bytemuck::cast_slice(data));
        let mut e: Vec<wgpu::BindGroupEntry> = tex.iter().enumerate().map(|(i, v)| wgpu::BindGroupEntry { binding: i as u32, resource: wgpu::BindingResource::TextureView(v) }).collect();
        e.push(wgpu::BindGroupEntry { binding: tex.len() as u32, resource: wgpu::BindingResource::Sampler(&self.smp) });
        e.push(wgpu::BindGroupEntry { binding: tex.len() as u32 + 1, resource: ub.as_entire_binding() });
        let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.pipes[k].bgl, entries: &e });
        let mut p = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pagina"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        p.set_pipeline(&self.pipes[k].p);
        p.set_bind_group(0, &bg, &[]);
        p.draw(0..3, 0..1);
    }
}

/// passaggio con le texture A, B, D, T ai primi posti, poi `smp` e `u` (la `struct U` sta in `src`)
pub fn passo(fs: &'static str, src: &[&str], tex: usize, fmt: wgpu::TextureFormat) -> Passo {
    let mut s = String::from(VS);
    for (i, n) in ["A", "B", "D", "T"].iter().take(tex).enumerate() { s += &format!("@group(0) @binding({i}) var {n}: texture_2d<f32>;\n"); }
    s += &format!("@group(0) @binding({tex}) var smp: sampler;\n@group(0) @binding({}) var<uniform> u: U;\n", tex + 1);
    s += BASE;
    for x in src { s += x; }
    Passo { fs, src: s, tex, fmt }
}

/// spettro mostrato: normalizzato sul picco recente e ammorbidito, come nelle pagine
pub struct Spettro {
    picco: f32,
}
impl Default for Spettro {
    fn default() -> Self { Self { picco: 0.2 } }
}
impl Spettro {
    /// `spe`: quanto l'audio spinge sul bersaglio. Torna la spinta (0 senza audio) e le 64 fasce
    pub fn fasce(&mut self, x: &Option<[f32; 64]>, spe: f32) -> (f32, [f32; 64]) {
        let mut sp = [0f32; 64];
        let Some(x) = x.as_ref().filter(|_| spe > 0.0) else { return (0.0, sp) };
        self.picco = x.iter().fold((self.picco * 0.998).max(0.2), |a, b| a.max(*b));
        for i in 0..64 { let y = x[i] / self.picco; sp[i] = y * y * (spe * 1.8).min(1.4); }
        for _ in 0..2 {
            let mut p = sp[0];
            for i in 0..64 { let y = sp[i]; sp[i] = (p + 2.0 * y + sp[(i + 1).min(63)]) / 4.0; p = y; }
        }
        (spe, sp)
    }
}

/// quel che serve per disegnare in questo frame
pub struct Ctx<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub enc: &'a mut wgpu::CommandEncoder,
}

/// spettro della pagina: 64 fasce logaritmiche 40 Hz - 12 kHz, 0..1, dal dB delle righe della FFT
pub fn spettro64(db: &[f32], hz: f32) -> [f32; 64] {
    let mut o = [0f32; 64];
    if db.is_empty() || hz <= 0.0 { return o; }
    for (i, x) in o.iter_mut().enumerate() {
        let f = |k: f32| 40.0 * 300f32.powf(k / 64.0) / hz;
        let (a, b) = ((f(i as f32) as usize).min(db.len() - 1), (f(i as f32 + 1.0).ceil() as usize).min(db.len() - 1));
        // come getByteFrequencyData: da -100 a -30 dB
        let m = db[a..=b].iter().fold(-200f32, |m, v| m.max(*v));
        *x = ((m + 100.0) / 70.0).clamp(0.0, 1.0);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spettro_nelle_fasce() {
        assert_eq!(spettro64(&[], 23.4), [0.0; 64]);
        // un tono a 1 kHz (48 kHz, 2048 campioni): piena solo la sua fascia, il resto in silenzio
        let hz = 48000.0 / 2048.0;
        let mut db = vec![-120f32; 1024];
        db[(1000.0 / hz) as usize] = -30.0;
        let s = spettro64(&db, hz);
        let k = (64.0 * (1000f32 / 40.0).ln() / 300f32.ln()) as usize;
        assert!(s[k - 1..=k + 1].contains(&1.0), "{s:?}");
        assert!(s[..k - 2].iter().chain(&s[k + 3..]).all(|x| *x == 0.0));
    }
}
