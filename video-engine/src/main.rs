//! gaia-video, fase 0 (docs/motore-video.md): un file, un'uscita a schermo intero, segue l'orologio
//! dello show. Serve a misurare sulla macchina vera frame persi e scarto dall'orologio.
//!
//!   gaia-video --file C:\video\x.mp4 [--monitor 1] [--windowed] [--free] [--offset 0]
//!              [--test 1800] [--report 10] [--log video-engine.log]
//!
//!   --monitor N   monitor (0 = il primo) o parte del nome (DISPLAY2); --windowed: finestra 1280x720 invece dello schermo intero
//!   --free        orologio locale invece di quello dello show
//!   --offset S    il video parte quando l'orologio vale S secondi
//!   --test S      esce dopo S secondi con il riepilogo
//! Esc chiude.

mod clock;
mod player;
mod render;

use std::io::Write;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, WindowId};

struct Opts {
    file: String,
    monitor: String,
    windowed: bool,
    free: bool,
    offset: f64,
    test: Option<f64>,
    report: f64,
    log: String,
}

fn opts() -> anyhow::Result<Opts> {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    Ok(Opts {
        file: get("--file").ok_or_else(|| anyhow::anyhow!("manca --file <video>"))?,
        monitor: get("--monitor").unwrap_or_else(|| "0".into()),
        windowed: a.iter().any(|x| x == "--windowed"),
        free: a.iter().any(|x| x == "--free"),
        offset: get("--offset").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        test: get("--test").and_then(|v| v.parse().ok()),
        report: get("--report").and_then(|v| v.parse().ok()).unwrap_or(10.0),
        log: get("--log").unwrap_or_else(|| "video-engine.log".into()),
    })
}

/// misure di una finestra di tempo (e del totale)
#[derive(Default, Clone)]
struct Stats {
    redraws: u64,
    new_frames: u64,
    skipped: u64,
    err_n: u64,
    err_sum: f64,
    err_max: f64,
    gap_max: f64,
    late_redraws: u64, // refresh arrivati con piu' di 1,5 intervalli di ritardo
}

impl Stats {
    fn add(&mut self, o: &Stats) {
        self.redraws += o.redraws;
        self.new_frames += o.new_frames;
        self.skipped += o.skipped;
        self.err_n += o.err_n;
        self.err_sum += o.err_sum;
        self.err_max = self.err_max.max(o.err_max);
        self.gap_max = self.gap_max.max(o.gap_max);
        self.late_redraws += o.late_redraws;
    }
}

struct App {
    o: Opts,
    clock: clock::ShowClock,
    player: player::Player,
    out: Option<render::Output>,
    current: Option<f64>,
    win: Stats,
    total: Stats,
    started: Instant,
    last_report: Instant,
    last_redraw: Option<Instant>,
    refresh: f64,
    log: std::fs::File,
}

impl App {
    fn line(&mut self, s: &str) {
        println!("{s}");
        let _ = writeln!(self.log, "{s}");
    }

    fn report(&mut self, final_: bool) {
        let st = if final_ { self.total.clone() } else { self.win.clone() };
        let secs = if final_ { self.started.elapsed().as_secs_f64() } else { self.last_report.elapsed().as_secs_f64() };
        let (decoded, seeks, loops, q) = self.player.stats();
        let (pos, playing, src) = self.clock.now();
        let mean = if st.err_n > 0 { st.err_sum / st.err_n as f64 } else { 0.0 };
        let s = format!(
            "{}{:>7.1}s | orologio {} {:.2}s {} | refresh {:.1}/s ritardi {} (max {:.1} ms) | frame nuovi {:.1}/s saltati {} | scarto medio {:.2} ms max {:.2} ms | decodificati {} seek {} loop {} coda {}",
            if final_ { "RIEPILOGO " } else { "" },
            self.started.elapsed().as_secs_f64(), src, pos, if playing { "play" } else { "fermo" },
            st.redraws as f64 / secs, st.late_redraws, st.gap_max * 1000.0,
            st.new_frames as f64 / secs, st.skipped, mean, st.err_max, decoded, seeks, loops, q
        );
        self.line(&s);
        self.total.add(&self.win);
        self.win = Stats::default();
        self.last_report = Instant::now();
    }

    fn frame(&mut self) {
        let now = Instant::now();
        if let Some(l) = self.last_redraw {
            let gap = now.duration_since(l).as_secs_f64();
            self.win.gap_max = self.win.gap_max.max(gap);
            if gap > 1.5 / self.refresh { self.win.late_redraws += 1; }
        }
        self.last_redraw = Some(now);
        self.win.redraws += 1;
        let (pos, playing, _) = self.clock.now();
        let t = pos - self.o.offset;
        let (f, skipped) = self.player.frame_for(t, self.current);
        self.win.skipped += skipped;
        if let Some(f) = f {
            self.current = Some(f.t);
            self.win.new_frames += 1;
            if let Some(out) = self.out.as_mut() { out.upload(&f); }
        }
        // scarto: frame a schermo contro l'orologio, solo in play e a regime
        if let (Some(c), true) = (self.current, playing) {
            let err = ((t - c) * 1000.0).abs();
            if err < 1000.0 {
                self.win.err_n += 1;
                self.win.err_sum += err;
                self.win.err_max = self.win.err_max.max(err);
            }
        }
        if let Some(out) = self.out.as_mut() { out.present(); }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.out.is_some() { return; }
        let mut attrs = winit::window::Window::default_attributes().with_title("gaia-video");
        if self.o.windowed {
            attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));
        } else {
            // --monitor N (ordine di winit) oppure parte del nome (DISPLAY2): l'ordine puo' non essere quello di Windows
            let all: Vec<_> = el.available_monitors().collect();
            for (i, m) in all.iter().enumerate() {
                let s = m.size();
                self.line(&format!("monitor {i}: {} {}x{} @ {:?}", m.name().unwrap_or_default(), s.width, s.height, m.position()));
            }
            let m = match self.o.monitor.parse::<usize>() {
                Ok(i) => all.get(i).cloned(),
                Err(_) => all.iter().find(|m| m.name().unwrap_or_default().to_lowercase().contains(&self.o.monitor.to_lowercase())).cloned(),
            }.or_else(|| el.primary_monitor());
            if let Some(m) = &m { self.line(&format!("uscita su {}", m.name().unwrap_or_default())); }
            if let Some(m) = &m {
                self.refresh = m.refresh_rate_millihertz().map(|r| r as f64 / 1000.0).unwrap_or(60.0);
            }
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(m)));
        }
        let window = Arc::new(el.create_window(attrs).expect("finestra"));
        window.set_cursor_visible(false);
        match render::Output::new(window) {
            Ok(o) => {
                let s = format!("GPU {} | decoder {} | {:.3} fps, durata {:.2} s | refresh monitor {:.2} Hz | orologio {}",
                    o.adapter_name, self.player.decoder, self.player.fps, self.player.duration, self.refresh, self.clock.master());
                self.out = Some(o);
                self.line(&s);
            }
            Err(e) => {
                eprintln!("uscita: {e}");
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key: Key::Named(NamedKey::Escape), state: ElementState::Pressed, .. }, .. } => el.exit(),
            WindowEvent::Resized(s) => { if let Some(o) = self.out.as_mut() { o.resize(s.width, s.height); } }
            WindowEvent::RedrawRequested => {
                self.frame();
                if self.last_report.elapsed().as_secs_f64() >= self.o.report { self.report(false); }
                if self.o.test.is_some_and(|t| self.started.elapsed().as_secs_f64() >= t) { el.exit(); }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(o) = &self.out { o.window.request_redraw(); }
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.report(false);
        self.report(true);
    }
}

fn main() -> anyhow::Result<()> {
    let o = opts()?;
    let clock = clock::ShowClock::start(47810, std::net::Ipv4Addr::new(239, 255, 42, 99), o.free)?;
    let player = player::Player::open(&o.file)?;
    let log = std::fs::OpenOptions::new().create(true).append(true).open(&o.log)?;
    let el = EventLoop::new()?;
    el.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        o, clock, player, out: None, current: None, win: Stats::default(), total: Stats::default(),
        started: Instant::now(), last_report: Instant::now(), last_redraw: None, refresh: 60.0, log,
    };
    app.line(&format!("--- gaia-video fase 0, file {}", app.o.file));
    el.run_app(&mut app)?;
    Ok(())
}
