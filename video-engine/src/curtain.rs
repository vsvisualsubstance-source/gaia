//! Sipario nero (`gaia-video --curtain --monitor esterno`): una finestra nera a schermo intero sul
//! monitor delle uscite, sempre SOTTO le altre finestre. Se il motore cade, per i 2-3 secondi del
//! riavvio il pubblico vede nero invece del desktop di Windows.
//!
//! Gira come servizio a parte (agente, `video_curtain`), cosi' non cade insieme al motore. Non apre
//! porte e non disegna di continuo: si ridisegna nero solo quando Windows lo chiede. Ogni 5 s
//! controlla il monitor (Windows puo' rinumerare gli schermi ricollegando i cavi) e ci si sposta.

use crate::monitors;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId, WindowLevel};

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

struct Curtain {
    want: String,
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    mon: Option<MonitorHandle>,
    next_check: Instant,
}

fn log(s: &str) {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() % 86400).unwrap_or(0);
    println!("{:02}:{:02}:{:02}Z sipario: {s}", t / 3600, (t / 60) % 60, t % 60);
}

impl Curtain {
    fn open(&mut self, el: &ActiveEventLoop, m: MonitorHandle) {
        let attrs = Window::default_attributes()
            .with_title("gaia-video sipario")
            .with_window_level(WindowLevel::AlwaysOnBottom)
            .with_fullscreen(Some(Fullscreen::Borderless(Some(m.clone()))));
        let Ok(w) = el.create_window(attrs) else { log("finestra non creata"); return };
        let w = Arc::new(w);
        w.set_cursor_visible(false);
        match gpu(w.clone()) {
            Ok(g) => self.gpu = Some(g),
            Err(e) => log(&format!("GPU: {e}")),
        }
        log(&format!("nero su {}", m.name().unwrap_or_default()));
        w.request_redraw();
        self.window = Some(w);
        self.mon = Some(m);
    }

    fn draw(&mut self) {
        let Some(g) = self.gpu.as_mut() else { return };
        let frame = match g.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => { g.surface.configure(&g.device, &g.config); return; }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = g.device.create_command_encoder(&Default::default());
        {
            let _p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
        }
        g.queue.submit([enc.finish()]);
        g.queue.present(frame);
    }
}

fn gpu(window: Arc<Window>) -> anyhow::Result<Gpu> {
    let backends = if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::PRIMARY };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let surface = instance.create_surface(window.clone())?;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let size = window.inner_size();
    let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or_else(|| anyhow::anyhow!("superficie non configurabile"))?;
    config.present_mode = wgpu::PresentMode::Fifo;
    surface.configure(&device, &config);
    Ok(Gpu { surface, device, queue, config })
}

impl ApplicationHandler for Curtain {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_none() {
            match monitors::pick(el, &self.want) {
                Some(m) => self.open(el, m),
                None => log(&format!("monitor \"{}\" assente: aspetto", self.want)),
            }
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_check));
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(s) => {
                if let Some(g) = self.gpu.as_mut() {
                    if s.width > 0 && s.height > 0 {
                        g.config.width = s.width;
                        g.config.height = s.height;
                        g.surface.configure(&g.device, &g.config);
                    }
                }
                if let Some(w) = &self.window { w.request_redraw(); }
            }
            // il sipario non si chiude dalla finestra: lo ferma l'agente
            WindowEvent::CloseRequested => {}
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if Instant::now() >= self.next_check {
            self.next_check = Instant::now() + Duration::from_secs(5);
            let target = monitors::pick(el, &self.want);
            match (&self.window, target) {
                (None, Some(m)) => self.open(el, m),
                (Some(w), Some(m)) if self.mon.as_ref() != Some(&m) => {
                    // Windows ha rinumerato gli schermi: il sipario va sul monitor giusto
                    log(&format!("monitor cambiato: ora {}", m.name().unwrap_or_default()));
                    w.set_fullscreen(Some(Fullscreen::Borderless(Some(m.clone()))));
                    w.request_redraw();
                    self.mon = Some(m);
                }
                _ => {}
            }
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_check));
    }
}

pub fn run(monitor: &str) -> anyhow::Result<()> {
    log(&format!("avvio, monitor \"{monitor}\""));
    let el = EventLoop::new()?;
    let mut c = Curtain { want: monitor.to_string(), window: None, gpu: None, mon: None, next_check: Instant::now() + Duration::from_secs(5) };
    el.run_app(&mut c)?;
    Ok(())
}
