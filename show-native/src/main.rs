//! gaia-show: lo show dal vivo (Slint, 2/12/2026; docs/show-nativo.md). La timeline dello show
//! caricato (o del progetto aperto nella Plancia), con tutte le tracce, la testina che segue
//! l'orologio dello show, trasporto, GO / BACK, scene e LIVE / TIMELINE per traccia; i motori dello
//! show eseguiti qui (fase 2).
//!
//! Le cue si preparano nella Plancia (web, progettazione); qui si fa andare lo show.
//!   - collegamenti (orologio, broker, bridge) e tracce: crate gaia-link (li usa anche la Regia);
//!   - engines/: i motori dello show (video, PatchDeck, laser, teste, audio), senza interfaccia;
//!   - state.rs: stato dell'app; view.rs: dai dati alle righe e ai testi; screen.rs: aggiornamento
//!     dell'interfaccia 30 volte al secondo; actions.rs: cosa fanno i tasti; ui/show.slint.
//!
//!   gaia-show [--bridge 127.0.0.1:8080] [--mqtt 127.0.0.1:11883] [--finestra] [--motori-bridge]
//!             [--engine ws://127.0.0.1:8791] [--patchdeck td-pd-pc-win] [--laser laser-ops]
//!             [--osc-port 7020] [--audio ws://127.0.0.1:8790] [--audio-cache <cartella>]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ableton;
mod actions;
mod engines;
mod mano;
mod screen;
mod state;
mod tc;
mod view;

use gaia_link::link::Link;
use slint::ComponentHandle;
use std::sync::Arc;
use std::time::Duration;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    let has = |k: &str| args.iter().any(|a| a == k);
    if std::env::var_os("SLINT_BACKEND").is_none() {
        // SAFETY: all'avvio, prima di ogni altro thread
        unsafe { std::env::set_var("SLINT_BACKEND", "winit-software") };
    }
    let ui = AppWindow::new()?;
    // Informazioni (ui-kit InfoPanel): versione, sito e LICENZE.txt dell'installazione (C:\GaiaShow)
    ui.set_app_version(concat!(env!("CARGO_PKG_VERSION"), " (", env!("GAIA_COMMIT"), ")").into());
    let licenses = std::env::current_exe().ok()
        .and_then(|e| e.parent()?.parent()?.parent().map(|d| d.join("LICENZE.txt")))
        .filter(|p| p.exists());
    ui.set_has_licenses(licenses.is_some());
    ui.on_open_site(|| { let _ = std::process::Command::new("explorer").arg("https://visualsubstance.xyz").spawn(); });
    ui.on_open_licenses(move || { if let Some(p) = &licenses { let _ = std::process::Command::new("notepad").arg(p).spawn(); } });
    screen::attach(&ui);

    let bridge = get("--bridge").unwrap_or_else(|| "127.0.0.1:8080".into());
    let mqtt = get("--mqtt").unwrap_or_else(|| "127.0.0.1:11883".into());
    let link: Arc<Link> = Link::start(&bridge, &mqtt, "gaia-show");
    state::set_engines(engines::Engines::start(
        engines::Opts {
            engine_url: get("--engine").unwrap_or_else(|| "ws://127.0.0.1:8791".into()),
            patchdeck: get("--patchdeck").unwrap_or_else(|| "td-pd-pc-win".into()),
            laser: get("--laser").unwrap_or_else(|| "laser-ops".into()),
            // porta OSC della DMX Master (come OSC_PORT del bridge)
            osc_port: get("--osc-port").and_then(|p| p.parse().ok()).unwrap_or(7020),
            // motore audio gaia-audio e cache dell'analisi (durate dei brani, playlist)
            audio_url: get("--audio").unwrap_or_else(|| "ws://127.0.0.1:8790".into()),
            audio_cache: get("--audio-cache").map(std::path::PathBuf::from).unwrap_or_else(engines::audio::default_cache),
        },
        has("--motori-bridge"),
    ));
    // PANIC diretto (mano.rs): stessi dispositivi dei motori
    let _ = mano::DOVE.set(mano::Dove {
        engine_url: get("--engine").unwrap_or_else(|| "ws://127.0.0.1:8791".into()),
        patchdeck: get("--patchdeck").unwrap_or_else(|| "td-pd-pc-win".into()),
        laser: get("--laser").unwrap_or_else(|| "laser-ops".into()),
        osc_port: get("--osc-port").and_then(|p| p.parse().ok()).unwrap_or(7020),
    });
    // Ableton Link (ableton.rs): l'orologio dello show nella sessione Link della rete
    let _ = ableton::ABL.set(ableton::Abl::start(link.clone()));
    actions::wire(&ui, &link);

    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(33), {
        let w = ui.as_weak();
        let l = link.clone();
        move || {
            if let Some(ui) = w.upgrade() {
                screen::tick(&ui, &l);
            }
        }
    });
    if !has("--finestra") {
        let w = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(150), move || {
            if let Some(ui) = w.upgrade() {
                ui.window().set_maximized(true);
            }
        });
    }
    ui.run()
}
