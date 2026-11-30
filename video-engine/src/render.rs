//! Uscita: una finestra (a schermo intero sul monitor scelto) disegnata con wgpu.
//! Un livello per canale: il frame NV12 va in due texture (Y e UV) e diventa RGB nello shader
//! (BT.709, range limitato). Colore e cartello di prova si disegnano nello shader, senza texture.
//! I livelli si sovrappongono con l'opacita' del canale (fader x master).

use crate::engine::{Kind, Layer};
use crate::player::Frame;
use std::sync::Arc;
use winit::window::Window;

const SHADER: &str = r#"
struct Out { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
struct L { color: vec4<f32>, scale: vec2<f32>, mode: f32, op: f32 };
@group(0) @binding(0) var ty: texture_2d<f32>;
@group(0) @binding(1) var tuv: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var<uniform> u: L;
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    // triangolo che copre lo schermo
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: Out;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
fn bars(uv: vec2<f32>) -> vec3<f32> {
    // barre al 75% sopra, scala di grigi sotto
    if (uv.y > 0.8) { return vec3<f32>(floor(uv.x * 11.0) / 10.0); }
    let k = u32(floor(uv.x * 7.0));
    var c = array<vec3<f32>, 7>(vec3<f32>(.75,.75,.75), vec3<f32>(.75,.75,0.), vec3<f32>(0.,.75,.75), vec3<f32>(0.,.75,0.), vec3<f32>(.75,0.,.75), vec3<f32>(.75,0.,0.), vec3<f32>(0.,0.,.75));
    return c[min(k, 6u)];
}
@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    if (u.mode > 1.5) { return vec4<f32>(bars(i.uv), u.op); }
    if (u.mode > 0.5) { return vec4<f32>(u.color.rgb, u.op); }
    // video: scala per cover/contain, fuori dall'immagine trasparente
    let uv = (i.uv - vec2<f32>(0.5)) * u.scale + vec2<f32>(0.5);
    let inside = f32(all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)));
    let y = (textureSampleLevel(ty, smp, uv, 0.0).r - 16.0 / 255.0) * (255.0 / 219.0);
    let c = (textureSampleLevel(tuv, smp, uv, 0.0).rg - vec2<f32>(128.0 / 255.0)) * (255.0 / 224.0);
    let rgb = vec3<f32>(y + 1.5748 * c.y, y - 0.1873 * c.x - 0.4681 * c.y, y + 1.8556 * c.x);
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), u.op * inside);
}
"#;

struct Slot {
    ubuf: wgpu::Buffer,
    bg: wgpu::BindGroup,
    tex: Option<(wgpu::Texture, wgpu::Texture, u32, u32)>,
}

pub struct Output {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    dummy: (wgpu::Texture, wgpu::Texture),
    slots: Vec<Slot>,
    pub adapter_name: String,
}

fn mk_tex(device: &wgpu::Device, w: u32, h: u32, fmt: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

impl Output {
    pub fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        // Windows: DirectX 12 (il backend nativo, e quello dei decoder D3D di GStreamer); altrove i default
        let backends = std::env::var("GAIA_VIDEO_BACKEND").ok().map(|b| wgpu::Backends::from_comma_list(&b))
            .unwrap_or(if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::PRIMARY });
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))?;
        let adapter_name = format!("{} ({:?})", adapter.get_info().name, adapter.get_info().backend);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or_else(|| anyhow::anyhow!("superficie non configurabile"))?;
        // formato non sRGB: i valori del video sono gia' in gamma (BT.709); su una superficie sRGB
        // verrebbero codificati due volte (immagine slavata) e le dissolvenze sarebbero in lineare
        if let Some(f) = surface.get_capabilities(&adapter).formats.iter().find(|f| !f.is_srgb()) { config.format = *f; }
        config.present_mode = wgpu::PresentMode::Fifo; // vsync: un frame per refresh, niente tearing
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("livelli"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                tex_entry(0),
                tex_entry(1),
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], ..Default::default() });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("video"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: config.format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let dummy = (mk_tex(&device, 1, 1, wgpu::TextureFormat::R8Unorm), mk_tex(&device, 1, 1, wgpu::TextureFormat::Rg8Unorm));
        Ok(Self { window, surface, device, queue, config, pipeline, layout, sampler, dummy, slots: Vec::new(), adapter_name })
    }

    pub fn size(&self) -> (u32, u32) { (self.config.width, self.config.height) }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w > 0 && h > 0 {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
        }
    }

    fn bind(&self, ubuf: &wgpu::Buffer, ty: &wgpu::Texture, tuv: &wgpu::Texture) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&ty.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&tuv.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: ubuf.as_entire_binding() },
            ],
        })
    }

    fn slot(&mut self, i: usize) -> &mut Slot {
        while self.slots.len() <= i {
            let ubuf = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 32, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let bg = self.bind(&ubuf, &self.dummy.0, &self.dummy.1);
            self.slots.push(Slot { ubuf, bg, tex: None });
        }
        &mut self.slots[i]
    }

    /// carica un frame nel livello del canale `i`
    pub fn upload(&mut self, i: usize, f: &Frame) {
        self.slot(i);
        if !matches!(&self.slots[i].tex, Some((_, _, w, h)) if *w == f.width && *h == f.height) {
            let ty = mk_tex(&self.device, f.width, f.height, wgpu::TextureFormat::R8Unorm);
            let tuv = mk_tex(&self.device, f.width.div_ceil(2), f.height.div_ceil(2), wgpu::TextureFormat::Rg8Unorm);
            let bg = self.bind(&self.slots[i].ubuf, &ty, &tuv);
            let s = &mut self.slots[i];
            s.bg = bg;
            s.tex = Some((ty, tuv, f.width, f.height));
        }
        let (ty, tuv, ..) = self.slots[i].tex.as_ref().unwrap();
        let put = |t: &wgpu::Texture, data: &[u8], stride: u32, w: u32, h: u32| {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        };
        put(ty, &f.y, f.y_stride, f.width, f.height);
        put(tuv, &f.uv, f.uv_stride, f.width.div_ceil(2), f.height.div_ceil(2));
    }

    /// disegna i livelli (nero se non ce ne sono) e presenta al prossimo refresh.
    /// false se la finestra non si puo' disegnare (ridotta, occupata)
    pub fn present(&mut self, layers: &[Layer]) -> bool {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) => f,
            wgpu::CurrentSurfaceTexture::Suboptimal(f) => {
                self.surface.configure(&self.device, &self.config);
                f
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return false,
            _ => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
        };
        let ao = self.config.width as f32 / self.config.height.max(1) as f32;
        for l in layers {
            let (mode, scale) = match l.kind {
                Kind::Test => (2.0, [1.0, 1.0]),
                Kind::Black | Kind::Color => (1.0, [1.0, 1.0]),
                _ => {
                    let va = self.slots.get(l.ch).and_then(|s| s.tex.as_ref()).map(|t| t.2 as f32 / t.3.max(1) as f32).unwrap_or(ao);
                    let r = ao / va;
                    let s = match l.fit { 1 => [r.max(1.0), (1.0 / r).max(1.0)], 2 => [1.0, 1.0], _ => [r.min(1.0), (1.0 / r).min(1.0)] };
                    (0.0, s)
                }
            };
            let data: [f32; 8] = [l.color[0], l.color[1], l.color[2], 1.0, scale[0], scale[1], mode, l.op.clamp(0.0, 1.0)];
            self.slot(l.ch);
            self.queue.write_buffer(&self.slots[l.ch].ubuf, 0, bytemuck::cast_slice(&data));
        }
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            for l in layers {
                if let Some(s) = self.slots.get(l.ch) {
                    pass.set_bind_group(0, &s.bg, &[]);
                    pass.draw(0..3, 0..1);
                }
            }
        }
        self.queue.submit([enc.finish()]);
        self.window.pre_present_notify();
        self.queue.present(frame);
        true
    }
}
