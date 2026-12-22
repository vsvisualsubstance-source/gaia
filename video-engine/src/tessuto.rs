//! Tessuto (22/12/2026): la materia che cresce di "Tessuto v5" (pagina WebGL2 dell'utente) portata
//! nel motore, come generatore "tessuto". Fase 1: simulazione multi-scala (McCabe: a ogni pixel vince
//! la scala con la minor differenza attivatore/inibitore) su una piramide di texture float, poi la
//! luce (rilievo, ombre grandi, occlusione) e i colori. Mancano ancora le particelle, le texture della
//! materia e l'audio (fase 2).
//!
//! I parametri sono quelli della pagina, con gli stessi nomi e limiti; i colori vengono dalla tinta
//! del canale (luce = tinta, luce 2 e 3 = tinta + 120 e + 240 per "Mix dei tre colori").

use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// parametro: chiave, valore iniziale, minimo, massimo
pub const PARAMS: [(&str, f32, f32, f32); 19] = [
    ("speed", 1.0, 0.0, 3.0),
    ("zoom", 0.35, -1.0, 1.0),
    ("rot", 0.3, 0.0, 1.0),
    ("drift", 0.5, 0.0, 1.0),
    ("flow", 0.12, 0.0, 1.0),
    ("min", 0.0, 0.0, 5.0),
    ("max", 4.0, 2.0, 7.0),
    ("bal", 0.5, 0.0, 1.0),
    ("zone", 1.0, 0.0, 1.0),
    ("grain", 0.5, 0.0, 1.0),
    ("relief", 0.5, 0.0, 1.0),
    ("height", 0.45, 0.0, 1.5),
    ("mass", 0.5, 0.0, 1.0),
    ("angle", 180.0, 0.0, 360.0),
    ("lum", 0.55, 0.0, 1.0),
    ("vig", 0.5, 0.0, 1.0),
    ("inten", 0.4, 0.0, 1.0),
    ("tri", 0.0, 0.0, 1.0),
    // qualita' della simulazione: 0 = 540 righe (leggera), 1 = 720
    ("res", 0.0, 0.0, 1.0),
];
pub const NP: usize = PARAMS.len();
fn ix(k: &str) -> usize { PARAMS.iter().position(|p| p.0 == k).unwrap() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params(pub [f32; NP]);

impl Default for Params {
    fn default() -> Self { Self(PARAMS.map(|p| p.1)) }
}

impl Params {
    /// solo le chiavi date, nei limiti; "reset" = tutti ai valori iniziali
    pub fn apply(&mut self, v: &Value) {
        if v.as_str() == Some("reset") { *self = Self::default(); return; }
        let Some(o) = v.as_object() else { return };
        for (k, x) in o {
            let (Some(i), Some(x)) = (PARAMS.iter().position(|p| p.0 == k), x.as_f64()) else { continue };
            let p = PARAMS[i];
            let x = (x as f32).clamp(p.2, p.3);
            self.0[i] = if k == "res" { x.round() } else { x };
        }
    }
    pub fn json(&self) -> Value {
        let mut m = Map::new();
        for (i, p) in PARAMS.iter().enumerate() { m.insert(p.0.into(), json!((self.0[i] * 1000.0).round() / 1000.0)); }
        Value::Object(m)
    }
    fn g(&self, k: &str) -> f32 { self.0[ix(k)] }
}

/// livelli usati dalla simulazione, 0 = pieno dettaglio
const N: usize = 9;
const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const COMMON: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
// bicubica B-spline con 4 campioni bilineari (la "cub" della pagina)
fn cub(t: texture_2d<f32>, s: sampler, uu: vec2<f32>) -> vec4<f32> {
    let sz = vec2<f32>(textureDimensions(t));
    var u = uu * sz - 0.5;
    let f = fract(u);
    u -= f;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let a = w0 + w1;
    let b = w2 + w3;
    let p = (u - 0.5 + w1 / a) / sz;
    let q = (u + 1.5 + w3 / b) / sz;
    return (textureSampleLevel(t, s, p, 0.0) * a.x + textureSampleLevel(t, s, vec2<f32>(q.x, p.y), 0.0) * b.x) * a.y
         + (textureSampleLevel(t, s, vec2<f32>(p.x, q.y), 0.0) * a.x + textureSampleLevel(t, s, q, 0.0) * b.x) * b.y;
}
fn h3(pp: vec3<f32>) -> f32 {
    var p = fract(pp * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}
fn ns(p: vec3<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(mix(h3(i), h3(i + vec3<f32>(1.0, 0.0, 0.0)), f.x), mix(h3(i + vec3<f32>(0.0, 1.0, 0.0)), h3(i + vec3<f32>(1.0, 1.0, 0.0)), f.x), f.y),
               mix(mix(h3(i + vec3<f32>(0.0, 0.0, 1.0)), h3(i + vec3<f32>(1.0, 0.0, 1.0)), f.x), mix(h3(i + vec3<f32>(0.0, 1.0, 1.0)), h3(i + vec3<f32>(1.0, 1.0, 1.0)), f.x), f.y), f.z);
}
// campo delle zone: x = scala preferita, y = forza del rilievo
fn zone(q: vec2<f32>, t: f32) -> vec2<f32> {
    let k = q * 2.3 + vec2<f32>(ns(vec3<f32>(q * 3.0, t + 7.0)), ns(vec3<f32>(q * 3.0, t + 19.0))) * 0.9;
    let a = ns(vec3<f32>(k, t)) * 0.75 + ns(vec3<f32>(k * 2.1, t + 40.0)) * 0.25;
    let b = ns(vec3<f32>(k * 1.15 + 31.0, t * 1.2)) * 0.7 + ns(vec3<f32>(k * 2.6 + 11.0, t)) * 0.3;
    return vec2<f32>(smoothstep(0.27, 0.7, a), smoothstep(0.34, 0.66, b));
}
"#;

/// semina e piramide: una texture (t0), il campionatore, le uniform
const SH_BASE: &str = r#"
@group(0) @binding(0) var t0: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
struct U { a: vec4<f32> };
@group(0) @binding(2) var<uniform> u: U;
// a: seme, tempo, aspetto
@fragment fn fs_seed(i: VOut) -> @location(0) vec4<f32> {
    var q = fract(vec3<f32>(i.pos.xyx) * 0.1031 + u.a.x);
    q += dot(q, q.yzx + 33.33);
    let v = fract((q.x + q.y) * q.z) * 2.0 - 1.0;
    return vec4<f32>(v, v * v, zone(i.uv * vec2<f32>(u.a.z, 1.0), u.a.y));
}
@fragment fn fs_down(i: VOut) -> @location(0) vec4<f32> {
    let e = 1.0 / vec2<f32>(textureDimensions(t0));
    return (textureSampleLevel(t0, smp, i.uv + e * vec2<f32>(-1.0, -1.0), 0.0) + textureSampleLevel(t0, smp, i.uv + e * vec2<f32>(1.0, -1.0), 0.0)
          + textureSampleLevel(t0, smp, i.uv + e * vec2<f32>(-1.0, 1.0), 0.0) + textureSampleLevel(t0, smp, i.uv + e, 0.0)) * 0.25;
}
"#;

/// passo della simulazione: L0..L8 della piramide, M = l'ultimo livello (media e varianza)
fn sh_sim() -> String {
    let mut s = String::new();
    for i in 0..N { s += &format!("@group(0) @binding({i}) var L{i}: texture_2d<f32>;\n"); }
    s += &format!("@group(0) @binding({}) var M: texture_2d<f32>;\n@group(0) @binding({}) var smp: sampler;\n", N, N + 1);
    s += &format!("struct U {{ a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, w0: vec4<f32>, w1: vec4<f32> }};\n@group(0) @binding({}) var<uniform> u: U;\n", N + 2);
    s += r#"
// a: centro xy, aspetto xy | b: zoom, rotazione, flusso, dt | c: T, zn, lo, hi | d: bl, bias, rg, grana
@fragment fn fs_sim(i: VOut) -> @location(0) vec4<f32> {
    let uv = i.uv;
    let c = u.a.xy;
    let asp = u.a.zw;
    let z = u.b.x;
    let r = u.b.y;
    let fl = u.b.z;
    let dt = u.b.w;
    let T = u.c.x;
    let zn = u.c.y;
    let lo = u.c.z;
    let hi = u.c.w;
    let bl = u.d.x;
    let bias = u.d.y;
    let rg = u.d.z;
    let gn = u.d.w;
    let w = array<f32, 8>(u.w0.x, u.w0.y, u.w0.z, u.w0.w, u.w1.x, u.w1.y, u.w1.z, u.w1.w);
    var p = (uv - c) * asp;
    let C = cos(r);
    let D = sin(r);
    p = mat2x2<f32>(C, D, -D, C) * p / z;
    var uu = p / asp + c;
    let e = 1.0 / vec2<f32>(textureDimensions(L5));
    let g = vec2<f32>(cub(L5, smp, uu + vec2<f32>(e.x, 0.0)).r - cub(L5, smp, uu - vec2<f32>(e.x, 0.0)).r,
                      cub(L5, smp, uu + vec2<f32>(0.0, e.y)).r - cub(L5, smp, uu - vec2<f32>(0.0, e.y)).r);
    uu += (g * 0.6 + vec2<f32>(-g.y, g.x)) * fl / asp;
    let st = textureSampleLevel(L0, smp, uu, 0.0);
    var v = st.r;
    var b = 1e9;
    var s = 0.0;
    var d = 0.0;
    var q = 0.0;
    let Z = mix(st.ba, zone(uv * asp, T), 1.0 - exp(-rg * dt));
    let ofs = mix(0.034, -0.036, smoothstep(0.45, 0.8, Z.y)) * zn;
    let pf = mix(lo, hi, clamp(pow(Z.x, exp2(1.9 - 2.0 * bl)), 0.0, 1.0));
    let b0 = v;
"#;
    for i in 0..N - 1 {
        s += &format!(
            "    let b{n} = cub(L{n}, smp, uu).r;\n    d = b{i} - b{n};\n    q = {i}.0 - bias - pf;\n    q = w[{i}] * mix(1.0, exp(-q * q * 0.9), zn);\n    if (q > 0.004 && abs(d) < b) {{ b = abs(d); d -= ofs; s = d / (abs(d) + 0.035) * q * 1.5; }}\n",
            n = i + 1
        );
    }
    s += r#"
    let m = textureSampleLevel(M, smp, vec2<f32>(0.5), 0.0).rg;
    let sd = sqrt(max(m.y - m.x * m.x, 1e-5));
    v += (s * 1.4 - v * 0.02) * dt + (h3(vec3<f32>(i.pos.xy, fract(T * 7.3) * 311.0)) - 0.5) * gn * sqrt(dt);
    v = (v - m.x * 0.12 * min(dt, 1.0)) * mix(1.0, 0.5 / sd, 0.5 * min(dt, 1.0));
    v = clamp(v, -1.3, 1.3);
    return vec4<f32>(v, v * v, Z);
}
"#;
    s
}

/// luce e colori: L0, L1, L2, L4 della piramide
const SH_VIEW: &str = r#"
@group(0) @binding(0) var L0: texture_2d<f32>;
@group(0) @binding(1) var L1: texture_2d<f32>;
@group(0) @binding(2) var L2: texture_2d<f32>;
@group(0) @binding(3) var L4: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;
// lt/l2/l3: i tre colori di luce | dk: ombra | a: aspetto xy, direzione della luce xy
// b: rilievo, luminosita', caduta, grana | c: ht, mass, zn, tri | d: intensita'
struct U { lt: vec4<f32>, l2: vec4<f32>, l3: vec4<f32>, dk: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32> };
@group(0) @binding(5) var<uniform> u: U;
fn hf(uv: vec2<f32>) -> f32 {
    let a = textureSampleLevel(L2, smp, uv, 0.0);
    let b = textureSampleLevel(L4, smp, uv, 0.0);
    return a.r * 0.5 * mix(1.0, 0.09 + a.a, u.c.z) - (b.b + b.a * 0.6 - 0.8) * u.c.y * 0.1;
}
// pesi dei tre colori secondo le zone
fn cw(Z: vec2<f32>) -> vec3<f32> {
    let b = u.c.w * smoothstep(0.42, 0.58, Z.x);
    let c = u.c.w * (1.0 - b) * smoothstep(0.42, 0.58, Z.y);
    return vec3<f32>(1.0 - b - c, b, c);
}
fn cc(ww: vec3<f32>) -> vec3<f32> {
    var w = max(ww, vec3<f32>(0.0));
    w *= w;
    w /= w.x + w.y + w.z + 1e-6;
    return w.x * u.lt.rgb + w.y * u.l2.rgb + w.z * u.l3.rgb;
}
fn tone(v: f32) -> f32 { return 1.0 - pow(1.0 - clamp(v, 0.0, 1.0), 1.0 + 2.4 * u.d.x); }
fn sh(uv: vec2<f32>) -> f32 {
    let asp = u.a.xy;
    let dir = u.a.zw;
    let rel = u.b.x;
    let ht = u.c.x;
    let mass = u.c.y;
    let zn = u.c.z;
    let e = vec2<f32>(1.0 / (720.0 * asp.x / asp.y), 1.0 / 720.0);
    let A = mix(1.0, 0.09 + cub(L2, smp, uv).a, zn);
    var a = e;
    var g = vec2<f32>(cub(L0, smp, uv + vec2<f32>(a.x, 0.0)).r - cub(L0, smp, uv - vec2<f32>(a.x, 0.0)).r,
                      cub(L0, smp, uv + vec2<f32>(0.0, a.y)).r - cub(L0, smp, uv - vec2<f32>(0.0, a.y)).r) * u.b.w;
    a = e * 2.0;
    g += vec2<f32>(cub(L1, smp, uv + vec2<f32>(a.x, 0.0)).r - cub(L1, smp, uv - vec2<f32>(a.x, 0.0)).r,
                   cub(L1, smp, uv + vec2<f32>(0.0, a.y)).r - cub(L1, smp, uv - vec2<f32>(0.0, a.y)).r) * 0.8;
    a = e * 10.0;
    let X = cub(L4, smp, uv + vec2<f32>(a.x, 0.0)) - cub(L4, smp, uv - vec2<f32>(a.x, 0.0));
    let Y = cub(L4, smp, uv + vec2<f32>(0.0, a.y)) - cub(L4, smp, uv - vec2<f32>(0.0, a.y));
    var d = -dot(g, dir) * rel * A - dot(vec2<f32>(X.r, Y.r), dir) * rel * 0.18 * A;
    let M = dot(vec2<f32>(X.b + X.a * 0.6, Y.b + Y.a * 0.6), dir) * mass;
    // le ombre vanno a nero, le luci si alzano poco
    var occ = 0.0;
    if (ht > 0.0) {
        let h0 = hf(uv);
        for (var i = 1; i <= 16; i++) {
            var t = f32(i) / 16.0;
            t = t * t * 0.16;
            occ = max(occ, ((hf(uv + dir * t * vec2<f32>(asp.y / asp.x, 1.0)) - h0) * ht * 0.11 - t * 0.42) / (0.006 + t * 0.3));
        }
        d -= max(0.0, cub(L2, smp, uv).r * -0.5 + cub(L4, smp, uv).r * 0.3 - 0.05) * ht * 0.5 * A;
    }
    d += M;
    d = select(d * 1.15, 0.5 * d / (1.0 + d), d > 0.0);
    let q = dot((uv - 0.5) * asp / asp.y, dir);
    return u.b.y * (1.0 + q * u.b.z * 0.8) * max(0.0, 1.0 + d) * (1.0 - 0.93 * smoothstep(0.0, 1.0, occ));
}
@fragment fn fs_view(i: VOut) -> @location(0) vec4<f32> {
    let ht = u.c.x;
    var uv = i.uv;
    for (var k = 0; k < 5; k++) { uv = 0.5 + (i.uv - 0.5) / (1.0 + hf(uv) * ht * 0.16); }
    var v = clamp(sh(uv), 0.0, 1.0);
    v = v * v * (3.0 - 2.0 * v) * 0.55 + v * 0.45;
    let c = mix(u.dk.rgb, cc(cw(cub(L2, smp, uv).ba)), tone(v));
    return vec4<f32>(c, 1.0);
}
"#;

struct Tx {
    view: wgpu::TextureView,
    _tex: wgpu::Texture,
}

fn mk(device: &wgpu::Device, w: u32, h: u32, fmt: wgpu::TextureFormat) -> Tx {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tessuto"),
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    Tx { view: tex.create_view(&Default::default()), _tex: tex }
}

/// stato di un canale: piramide, texture d'appoggio, uscita, movimento
struct Ch {
    sim: (u32, u32),
    out_res: (u32, u32),
    pyr: Vec<Tx>,
    back: Tx,
    out: Tx,
    t: f64,
    ctr: [f32; 2],
    last: f32,
    warm: u32,
    rnd: u32,
}

impl Ch {
    fn rnd(&mut self) -> f32 {
        self.rnd ^= self.rnd << 13;
        self.rnd ^= self.rnd >> 17;
        self.rnd ^= self.rnd << 5;
        self.rnd as f32 / u32::MAX as f32
    }
}

pub struct Gpu {
    base_bgl: wgpu::BindGroupLayout,
    sim_bgl: wgpu::BindGroupLayout,
    view_bgl: wgpu::BindGroupLayout,
    p_seed: wgpu::RenderPipeline,
    p_down: wgpu::RenderPipeline,
    p_sim: wgpu::RenderPipeline,
    p_view: wgpu::RenderPipeline,
    smp: wgpu::Sampler,
    ubufs: Vec<wgpu::Buffer>,
    upos: usize,
    chans: HashMap<usize, Ch>,
}

fn layout(device: &wgpu::Device, ntex: u32) -> wgpu::BindGroupLayout {
    let mut e: Vec<wgpu::BindGroupLayoutEntry> = (0..ntex)
        .map(|b| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        })
        .collect();
    e.push(wgpu::BindGroupLayoutEntry { binding: ntex, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None });
    e.push(wgpu::BindGroupLayoutEntry { binding: ntex + 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None });
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("tessuto"), entries: &e })
}

fn wob(t: f64, k: f64) -> f64 { (t * 0.31 + k).sin() * 0.6 + (t * 0.173 + k * 2.3).sin() * 0.4 }

fn hsl(h: f32, s: f32, l: f32) -> [f32; 3] {
    let hh = (h / 360.0).rem_euclid(1.0);
    let a = s * l.min(1.0 - l);
    let f = |n: f32| { let k = (n + hh * 12.0) % 12.0; l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0) };
    [f(0.0), f(8.0), f(4.0)]
}

impl Gpu {
    pub fn new(device: &wgpu::Device, out_fmt: wgpu::TextureFormat) -> Self {
        let base_bgl = layout(device, 1);
        let sim_bgl = layout(device, N as u32 + 1);
        let view_bgl = layout(device, 4);
        let pipe = |bgl: &wgpu::BindGroupLayout, src: &str, fs: &str, fmt: wgpu::TextureFormat| {
            let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(fs), source: wgpu::ShaderSource::Wgsl(format!("{COMMON}{src}").into()) });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(bgl)], ..Default::default() });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let p_seed = pipe(&base_bgl, SH_BASE, "fs_seed", FMT);
        let p_down = pipe(&base_bgl, SH_BASE, "fs_down", FMT);
        let p_sim = pipe(&sim_bgl, &sh_sim(), "fs_sim", FMT);
        let p_view = pipe(&view_bgl, SH_VIEW, "fs_view", out_fmt);
        let mr = wgpu::AddressMode::MirrorRepeat;
        let smp = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: mr,
            address_mode_v: mr,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self { base_bgl, sim_bgl, view_bgl, p_seed, p_down, p_sim, p_view, smp, ubufs: Vec::new(), upos: 0, chans: HashMap::new() }
    }

    /// a ogni frame, prima dei canali: le uniform si riusano
    pub fn begin(&mut self) { self.upos = 0; }

    fn ubuf(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[f32]) -> usize {
        if self.upos >= self.ubufs.len() {
            self.ubufs.push(device.create_buffer(&wgpu::BufferDescriptor { label: Some("tessuto"), size: 256, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        queue.write_buffer(&self.ubufs[self.upos], 0, bytemuck::cast_slice(data));
        self.upos += 1;
        self.upos - 1
    }

    fn bind(&self, device: &wgpu::Device, bgl: &wgpu::BindGroupLayout, tex: &[&wgpu::TextureView], u: usize) -> wgpu::BindGroup {
        let mut e: Vec<wgpu::BindGroupEntry> = tex.iter().enumerate().map(|(i, v)| wgpu::BindGroupEntry { binding: i as u32, resource: wgpu::BindingResource::TextureView(v) }).collect();
        e.push(wgpu::BindGroupEntry { binding: tex.len() as u32, resource: wgpu::BindingResource::Sampler(&self.smp) });
        e.push(wgpu::BindGroupEntry { binding: tex.len() as u32 + 1, resource: self.ubufs[u].as_entire_binding() });
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: bgl, entries: &e })
    }

    fn pass(enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup) {
        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tessuto"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        p.set_pipeline(pipe);
        p.set_bind_group(0, bg, &[]);
        p.draw(0..3, 0..1);
    }

    fn pyramid(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize) {
        let u = self.ubuf(device, queue, &[0.0; 4]);
        let n = self.chans[&ch].pyr.len();
        for i in 1..n {
            let c = &self.chans[&ch];
            let bg = self.bind(device, &self.base_bgl, &[&c.pyr[i - 1].view], u);
            Self::pass(enc, &c.pyr[i].view, &self.p_down, &bg);
        }
    }

    /// un passo della simulazione (dt in frame a 60 al secondo, come la pagina)
    fn step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Params, dt: f32) {
        let c = self.chans.get_mut(&ch).unwrap();
        c.t += dt as f64 / 60.0;
        let t = c.t;
        let (w, h) = c.sim;
        let asp = [w as f32 / h as f32, 1.0];
        let bias = ((w.min(h) as f32) / 720.0).log2();
        let drift = p.g("drift") as f64;
        let tg = [0.5 + wob(t, 1.0) * 0.33 * drift, 0.5 + wob(t * 1.13, 5.0) * 0.33 * drift];
        for i in 0..2 { c.ctr[i] += (tg[i] as f32 - c.ctr[i]) * (0.05 * dt).min(1.0); }
        let (mn, mx, bal) = (p.g("min"), p.g("max"), p.g("bal"));
        let lo = mn.min(mx - 0.5);
        let mut wv = [0f32; 8];
        for (i, wi) in wv.iter_mut().enumerate() {
            let l = i as f32 - bias;
            let on = (l - lo + 1.0).clamp(0.0, 1.0) * (mx - l + 0.5).clamp(0.0, 1.0);
            let a = 0.012 + 0.0085 * l.max(0.0) * (0.3 + 1.4 * bal) + 0.02 * (1.0 - bal) * if l < 2.5 { 1.0 } else { 0.0 };
            *wi = on * a;
        }
        let z = (p.g("zoom") * 0.02 * dt).exp();
        let rr = wob(t * 0.7, 9.0) as f32 * p.g("rot") * 0.014 * dt;
        let fl = p.g("flow") * 0.012 * dt;
        let ctr = c.ctr;
        let data = [
            ctr[0], ctr[1], asp[0], asp[1],
            z, rr, fl, dt,
            (t * 0.35) as f32, p.g("zone"), lo, mx,
            bal, -bias, 0.012, p.g("grain") * 0.24,
            wv[0], wv[1], wv[2], wv[3], wv[4], wv[5], wv[6], wv[7],
        ];
        let u = self.ubuf(device, queue, &data);
        {
            let c = &self.chans[&ch];
            let mut tex: Vec<&wgpu::TextureView> = c.pyr.iter().take(N).map(|x| &x.view).collect();
            tex.push(&c.pyr.last().unwrap().view);
            let bg = self.bind(device, &self.sim_bgl, &tex, u);
            Self::pass(enc, &c.back.view, &self.p_sim, &bg);
        }
        let c = self.chans.get_mut(&ch).unwrap();
        std::mem::swap(&mut c.pyr[0], &mut c.back);
        self.pyramid(device, queue, enc, ch);
    }

    /// prepara il frame del canale e restituisce la texture da campionare (risoluzione di uscita)
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Params, t: f32, hue: f32, out_res: (u32, u32)) -> &wgpu::TextureView {
        let (ow, oh) = out_res;
        let q = if p.g("res") > 0.5 { 720.0 } else { 540.0 };
        let s = q / ow.min(oh) as f32;
        let lim = (2.4 * q / (ow.max(oh) as f32 * s)).min(1.0);
        let sim = (((ow as f32) * s * lim).round().max(2.0) as u32, ((oh as f32) * s * lim).round().max(2.0) as u32);
        let fresh = self.chans.get(&ch).is_none_or(|c| c.sim != sim);
        if fresh {
            let mut pyr = Vec::new();
            let (mut x, mut y) = sim;
            loop {
                pyr.push(mk(device, x, y, FMT));
                if x == 1 && y == 1 && pyr.len() >= N { break; }
                x = (x >> 1).max(1);
                y = (y >> 1).max(1);
            }
            self.chans.remove(&ch);
            let mut c = Ch {
                sim,
                out_res,
                back: mk(device, sim.0, sim.1, FMT),
                out: mk(device, ow, oh, wgpu::TextureFormat::Rgba8Unorm),
                pyr,
                t: 0.0,
                ctr: [0.5, 0.5],
                last: t,
                warm: 120,
                rnd: 0x9E37_79B9 ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ (t.to_bits()),
            };
            c.t = c.rnd() as f64 * 1000.0;
            let seed = c.rnd();
            let tt = c.t as f32 * 0.35;
            self.chans.insert(ch, c);
            let u = self.ubuf(device, queue, &[seed, tt, sim.0 as f32 / sim.1 as f32, 0.0]);
            let c = &self.chans[&ch];
            let bg = self.bind(device, &self.base_bgl, &[&c.back.view], u);
            Self::pass(enc, &c.pyr[0].view, &self.p_seed, &bg);
            self.pyramid(device, queue, enc, ch);
        }
        if self.chans[&ch].out_res != out_res {
            let c = self.chans.get_mut(&ch).unwrap();
            c.out = mk(device, ow, oh, wgpu::TextureFormat::Rgba8Unorm);
            c.out_res = out_res;
        }
        // tempo del canale in frame a 60 al secondo; i primi frame fanno la semina (120 passi da 1.5,
        // come la pagina) in pezzi da 20 per non bloccare l'uscita
        let c = self.chans.get_mut(&ch).unwrap();
        let dt = ((t - c.last) * 60.0).clamp(0.0, 3.0);
        c.last = t;
        if c.warm > 0 {
            let k = c.warm.min(20);
            c.warm -= k;
            for _ in 0..k { self.step(device, queue, enc, ch, p, 1.5); }
        }
        let d = dt * p.g("speed");
        if d > 0.001 {
            let n = (d / 1.6).ceil() as u32;
            for _ in 0..n { self.step(device, queue, enc, ch, p, d / n as f32); }
        }
        // luce e colori
        let a = p.g("angle").to_radians();
        let (lt, l2, l3) = (hsl(hue, 1.0, 0.5), hsl(hue + 120.0, 1.0, 0.5), hsl(hue + 240.0, 1.0, 0.5));
        let data = [
            lt[0], lt[1], lt[2], 0.0,
            l2[0], l2[1], l2[2], 0.0,
            l3[0], l3[1], l3[2], 0.0,
            0.0, 0.0, 0.0, 0.0,
            ow as f32 / oh as f32, 1.0, a.cos(), a.sin(),
            p.g("relief") * 5.4, 0.1 + p.g("lum") * 0.8, p.g("vig"), 0.8,
            p.g("height"), p.g("mass") * 15.0, p.g("zone"), p.g("tri"),
            p.g("inten"), 0.0, 0.0, 0.0,
        ];
        let u = self.ubuf(device, queue, &data);
        let c = &self.chans[&ch];
        let bg = self.bind(device, &self.view_bgl, &[&c.pyr[0].view, &c.pyr[1].view, &c.pyr[2].view, &c.pyr[4].view], u);
        Self::pass(enc, &c.out.view, &self.p_view, &bg);
        &self.chans[&ch].out.view
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.out.view) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parametri_nei_limiti() {
        let mut p = Params::default();
        p.apply(&json!({ "zoom": 5, "max": 1, "res": 0.7, "nonc": 3, "angle": 90 }));
        assert_eq!((p.g("zoom"), p.g("max"), p.g("res"), p.g("angle")), (1.0, 2.0, 1.0, 90.0));
        p.apply(&json!("reset"));
        assert_eq!(p, Params::default());
        assert_eq!(p.json()["speed"], 1.0);
    }

    #[test]
    fn shader_validi() {
        for (name, src) in [("base", format!("{COMMON}{SH_BASE}")), ("sim", format!("{COMMON}{}", sh_sim())), ("view", format!("{COMMON}{SH_VIEW}"))] {
            let m = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
    }
}
