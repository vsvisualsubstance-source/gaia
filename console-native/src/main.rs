//! gaia-console: Console Audio nativa (pilota Slint, 1/12/2026; docs/console-nativa.md).
//!
//! Comanda il motore audio (gaia-audio, ws://127.0.0.1:8790) con gli stessi comandi della Console
//! della Plancia e mostra il suo stato (15 volte al secondo). Non suona niente: se si chiude, la
//! musica continua. Titoli e forme d'onda vengono dalla cache delle analisi del motore.
//!
//!   gaia-console [--ws ws://127.0.0.1:8790] [--cache C:\gaia\audio-engine\cache]
//!                [--bridge ws://127.0.0.1:8080/ | off] [--finestra = non ingrandita]
//!
//! Codice: view.rs (dallo stato del motore ai dati), engine.rs (collegamento al motore), decks.rs
//! (disegno dei deck), points.rs (sezioni, Ingresso e Uscita), mode.rs, lib_ui.rs (libreria e playlist), bridge.rs (Plancia), common.rs;
//! actions_deck.rs e actions_lib.rs (cosa fanno i tasti); library.rs (cache delle analisi).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions_deck;
mod actions_lib;
mod bridge;
mod common;
mod decks;
mod engine;
mod lib_ui;
mod library;
mod mode;
mod points;
mod view;

// i moduli si vedono fra loro con `use crate::*`
use bridge::*;
use common::*;
use decks::*;
use engine::*;
use lib_ui::*;
use mode::*;
use view::*;

use library::Track;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    let url = get("--ws").unwrap_or_else(|| "ws://127.0.0.1:8790".into());
    let cache = get("--cache").map(PathBuf::from).unwrap_or_else(default_cache);
    // bridge della Plancia (brani suonati, playlist): "off" = senza
    let bridge = get("--bridge").unwrap_or_else(|| "ws://127.0.0.1:8080/".into());

    // renderer software di Slint: ridisegna solo le zone cambiate (le due forme d'onda), meno CPU
    // dei renderer GPU che a 60 fps rifanno tutta la finestra (misura dell'1/12 con due deck in onda:
    // software 22 % di un core, femtovg 33 %, skia 35 %). SLINT_BACKEND lo cambia a mano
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
    ui.set_status("Collegamento al motore audio...".into());
    let (tx, rx): (Sender<String>, Receiver<String>) = mpsc::channel();
    let seconds = Arc::new(Mutex::new([0.0f64; 2]));
    link(url, cache.clone(), ui.as_weak(), rx, seconds.clone());

    actions_deck::wire(&ui, &tx, &seconds);
    // un frame ogni 16 ms: dettaglio che scorre e fase
    let frame_timer = slint::Timer::default();
    frame_timer.start(slint::TimerMode::Repeated, Duration::from_millis(16), {
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                let t = Instant::now();
                frame(&ui);
                prof(t.elapsed().as_secs_f64());
            }
        }
    });

    let (btx, brx): (Sender<String>, Receiver<String>) = mpsc::channel();
    LIB.with(|l| l.borrow_mut().btx = Some(btx));
    actions_lib::wire(&ui, &tx, &cache);
    mode_refresh(&ui);
    if bridge != "off" {
        bridge_link(bridge, ui.as_weak(), brx);
    }

    // finestra ingrandita: sullo schermo della regia la libreria ha piu' righe (--finestra = no)
    // (dopo la comparsa: chiesto prima, Slint rimette la misura preferita)
    if !args.iter().any(|a| a == "--finestra") {
        let w = ui.as_weak();
        timer_start("max", slint::TimerMode::SingleShot, 150, move || {
            if let Some(ui) = w.upgrade() {
                ui.window().set_maximized(true);
            }
        });
    }
    ui.run()
}

/// misura del disegno (GAIA_CONSOLE_PROF=file): media ogni 5 s
fn prof(dt: f64) {
    thread_local! { static P: RefCell<(f64, u32, Option<Instant>)> = const { RefCell::new((0.0, 0, None)) }; }
    let Ok(path) = std::env::var("GAIA_CONSOLE_PROF") else { return };
    P.with(|p| {
        let mut p = p.borrow_mut();
        p.0 += dt;
        p.1 += 1;
        let t0 = *p.2.get_or_insert_with(Instant::now);
        if t0.elapsed().as_secs_f64() >= 5.0 {
            let line = format!("{} frame in 5 s, disegno medio {:.2} ms\n", p.1, p.0 / p.1 as f64 * 1000.0);
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
            *p = (0.0, 0, Some(Instant::now()));
        }
    });
}
