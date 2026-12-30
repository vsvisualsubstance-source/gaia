//! gaia-regia: Regia video nativa (Slint, 1/12/2026; docs/regia-nativa.md): mixer (canali, bus A/B/T,
//! crossfader con transizioni, master, monitor del programma e dei bus: mixer.rs, ui/mixer.slint) e
//! uscite con mapping, come il pannello "Uscite e mapping" della Regia web.
//!
//! Comanda il motore video (gaia-video, ws://127.0.0.1:8791) con `regia.model` che contiene solo le
//! uscite: il motore le unisce al modello che ha (i canali della Regia web restano). Parte dalle
//! uscite in onda (stato del motore, `outputs`). Se un'altra Regia le cambia, le riprende quando qui
//! non si sta toccando niente. L'editor mostra l'anteprima della sorgente dell'uscita (dal motore)
//! deformata come sull'uscita vera.
//!
//! Mixer: comandi singoli al motore (ch.set, xf, master, ch.count), che fa anche le dissolvenze.
//!
//!   gaia-regia [--ws ws://127.0.0.1:8791] [--bridge 127.0.0.1:8080] [--finestra]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod abin;
mod bins;
mod bridge;
mod catalogo;
mod clipaud;
mod common;
mod cronologia;
mod crs_preset;
mod lava;
mod cellule;
mod testi;
mod pagina;
mod engine;
mod layout;
mod local;
mod mapping;
mod midi;
mod midi_map;
mod mixer;
mod mixer_ui;
mod outputs;
mod player;
mod raster;
mod forme;
mod rec;
mod set;
mod show;
mod tl;
mod undo;
mod veli;
mod corde2;
mod creste2;
mod rilievo;
mod linee;
mod rette;
mod griglie;
mod processi;
mod dati;
mod tinte;
mod trio;
mod fluido;
mod plexus;
mod preset_web;
mod wireframe;
mod cristalli;
mod micelio;
mod tavole;
mod blob;
mod spectra2;
mod gruppi;
mod single;
mod sources;
mod standalone;
mod vj;

use serde_json::json;
use slint::ComponentHandle;
use std::time::Duration;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    // solo il catalogo per la Plancia e Gaia (catalogo.rs), senza aprire niente
    if let Some(f) = get("--catalogo") {
        std::process::exit(catalogo::scrivi(&f).is_err() as i32);
    }
    // Regia Standalone (standalone.rs): il suo motore su una porta privata, niente Plancia
    // player bloccato (player.rs): un file .regia-player, sempre nella Standalone
    let player = player::detect(&args);
    // modalita' progetto (12/12/2026, punto d'unione Plancia / Show / Regia): l'interfaccia della
    // Standalone sul motore dello show (8791), col set del progetto aperto nella Plancia (bridge,
    // data/regia/<progetto>.regia.json). Non accende e non spegne il motore, non tocca uscite e mapping
    // 12/12: e' anche la Regia di Gaia Show (la vecchia "Regia video" a schede MIXER / USCITE /
    // SHOW non c'e' piu'): senza --standalone (o nome dell'exe) si parte in modalita' progetto
    let progetto = player.is_none() && (args.iter().any(|a| a == "--progetto") || !standalone::detect(&args));
    set::set_project_mode(progetto);
    let solo = standalone::detect(&args) || player.is_some() || progetto;
    // il player ha il suo motore (porta dopo quella della Standalone): aperti insieme non si mischiano
    let url = get("--ws").unwrap_or_else(|| if solo && !progetto { format!("ws://127.0.0.1:{}", standalone::PORT + player.is_some() as u16) } else { "ws://127.0.0.1:8791".into() });
    // il motore e' nostro (lo si spegne uscendo): Standalone senza --ws e senza progetto
    let own_engine = solo && !progetto && get("--ws").is_none();
    // una sola Regia per motore (single.rs): se c'e' gia', la si porta davanti e si esce. Prima di
    // tutto il resto: una seconda Standalone non deve accendere un secondo motore
    let engine_port = url.rsplit(':').next().and_then(|p| p.trim_end_matches('/').parse::<u16>().ok()).unwrap_or(8791);
    if !single::claim(single::lock_port(engine_port)) {
        return Ok(());
    }
    let plancia = get("--bridge").unwrap_or_else(|| "127.0.0.1:8080".into());
    // libreria e sfoglia dischi: dal disco (local.rs), anche in modalita' progetto
    let bridge = local::HOST.to_string();
    // renderer software: ridisegna solo le zone cambiate (come la Console Audio)
    if std::env::var_os("SLINT_BACKEND").is_none() {
        // SAFETY: all'avvio, prima di ogni altro thread
        unsafe { std::env::set_var("SLINT_BACKEND", "winit-software") };
    }
    let ui = AppWindow::new()?;
    // Informazioni (ui-kit InfoPanel): versione, sito e LICENZE.txt dell'installazione (C:\GaiaShow)
    ui.set_app_version(if !progetto { format!("{} ({})", standalone::VERSION, env!("GAIA_COMMIT")) } else { concat!(env!("CARGO_PKG_VERSION"), " (", env!("GAIA_COMMIT"), ")").to_string() }.into());
    // accanto all'exe (setup della Regia Standalone) o tre cartelle sopra (C:\GaiaShow\target\release)
    let licenses = std::env::current_exe().ok()
        .and_then(|e| e.ancestors().skip(1).take(3).map(|d| d.join("LICENZE.txt")).find(|p| p.exists()));
    ui.set_has_licenses(licenses.is_some());
    // upscaler NVIDIA del motore (video-engine/src/rtx.rs): la sua DLL e' accanto agli exe solo nel
    // setup della Standalone. La licenza dell'SDK chiede di citare NVIDIA RTX
    if std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("nvngx_vsr.dll").exists())).unwrap_or(false) {
        ui.set_credits("Upscaler video: NVIDIA RTX Video Super Resolution. NVIDIA e RTX sono marchi di NVIDIA Corporation.".into());
    }
    ui.on_open_site(|| { let _ = std::process::Command::new("explorer").arg("https://visualsubstance.xyz").spawn(); });
    // Guida della Standalone: guida\index.html accanto all'exe (Setup) o nel sorgente (prove)
    ui.on_prot_toggle({ let w = ui.as_weak(); move || { if let Some(ui) = w.upgrade() { engine::send(serde_json::json!({ "cmd": "prot", "on": !ui.get_prot_on() })); } } });
    ui.on_guide_open(|| {
        let near = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("guida").join("index.html")));
        let dev = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("guida").join("index.html");
        if let Some(p) = near.filter(|p| p.exists()).or_else(|| dev.exists().then_some(dev)) {
            let _ = std::process::Command::new("explorer").arg(p).spawn();
        }
    });
    ui.on_open_licenses(move || { if let Some(p) = &licenses { let _ = std::process::Command::new("notepad").arg(p).spawn(); } });
    ui.set_status("Collegamento al motore video...".into());
    ui.set_standalone(solo);
    ui.set_project_mode(progetto);
    ui.global::<Tl>().set_can_follow(progetto);
    if solo {
        if own_engine {
            let port = url.rsplit(':').next().and_then(|p| p.parse().ok()).unwrap_or(standalone::PORT);
            ui.set_status(standalone::ensure_engine(port, &args).into());
            // motore video acceso e spento dalla barra in alto (spento: l'uscita si chiude, il modello resta)
            ui.set_engine_own(true);
            ui.on_engine_power({
                let w = ui.as_weak();
                let url = url.clone();
                move |on| {
                    let Some(ui) = w.upgrade() else { return };
                    ui.set_engine_busy(true);
                    ui.set_status(if on { "Avvio il motore video..." } else { "Spengo il motore video..." }.into());
                    let w = w.clone();
                    standalone::power(on, url.clone(), move |st| {
                        let _ = w.upgrade_in_event_loop(move |ui| {
                            ui.set_engine_busy(false);
                            ui.set_status(st.into());
                        });
                    });
                }
            });
            // NDI: i PC in cui cercare le sorgenti (scelta della sorgente, "Dal vivo")
            let g = ui.global::<Mix>();
            g.set_ndi_edit(true);
            g.set_ndi_ips(standalone::ndi_ips().into());
            g.on_ndi_set({
                let w = ui.as_weak();
                let url = url.clone();
                move |t| {
                    let Some(ui) = w.upgrade() else { return };
                    let ips = standalone::clean_ips(&t);
                    ui.global::<Mix>().set_ndi_ips(ips.clone().into());
                    common::info(&ui, if ips.is_empty() { "NDI: solo la ricerca automatica · riavvio il motore…".into() } else { format!("NDI: cerco anche in {ips} · riavvio il motore…") });
                    let w = w.clone();
                    standalone::set_ndi_ips(&ips, url.clone(), move |st| {
                        let _ = w.upgrade_in_event_loop(move |ui| ui.set_status(st.into()));
                    });
                }
            });
        }
        // Regia App: gli indirizzi li tiene il motore dello show, e per usarli va riavviato (lo si chiede:
        // le uscite diventano nere per qualche secondo)
        if progetto {
            ui.global::<Mix>().set_ndi_edit(true);
            ui.global::<Mix>().on_ndi_set({
                let w = ui.as_weak();
                move |t| {
                    let Some(ui) = w.upgrade() else { return };
                    let ips = standalone::clean_ips(&t);
                    ui.global::<Mix>().set_ndi_ips(ips.clone().into());
                    engine::send(serde_json::json!({ "cmd": "ndi.ips", "ips": ips }));
                    common::ask(&ui, "Ricerca NDI", "Indirizzi salvati. Per usarli il motore video deve ripartire: le uscite restano nere per qualche secondo.\n\nRiavviarlo adesso? Con No valgono dal prossimo avvio.".into(),
                        rfd::MessageButtons::YesNo, rfd::MessageLevel::Warning, |ui, r| {
                            if r != rfd::MessageDialogResult::Yes { return common::info(ui, "NDI: indirizzi salvati, valgono dal prossimo avvio del motore video".into()); }
                            common::info(ui, "NDI: riavvio il motore video…".into());
                            let w = ui.as_weak();
                            std::thread::spawn(move || {
                                let ok = standalone::restart_show_engine();
                                let _ = w.upgrade_in_event_loop(move |ui| if ok { common::info(&ui, "Motore video riavviato".into()) } else { common::err(&ui, "Motore video non riavviato (agente e avviatore non rispondono): riavvialo a mano".into()) });
                            });
                        });
                }
            });
        }
        set::init(&ui, &plancia);
        ui.on_set_new({ let w = ui.as_weak(); move || { if let Some(ui) = w.upgrade() { set::new_set(&ui); } } });
        ui.on_set_demo({ let w = ui.as_weak(); move || { if let Some(ui) = w.upgrade() { set::demo_set(&ui); } } });
        ui.on_set_open({ let w = ui.as_weak(); move || { if let Some(ui) = w.upgrade() { set::open(&ui); } } });
        ui.on_set_save({ let w = ui.as_weak(); move |as_new| { if let Some(ui) = w.upgrade() { set::save(&ui, as_new); } } });
        // annulla / ripeti (undo.rs, v15)
        ui.on_set_undo({ let w = ui.as_weak(); move |re| { if let Some(ui) = w.upgrade() { if re { undo::redo(&ui) } else { undo::undo(&ui) } } } });
        undo::reset();
        let wu = ui.as_weak();
        common::timer_start("undo", slint::TimerMode::Repeated, 200, move || {
            if let Some(ui) = wu.upgrade() {
                undo::tick(&ui);
            }
        });
        ui.window().on_close_requested({
            let w = ui.as_weak();
            move || {
                let ok = w.upgrade().map(|ui| set::confirm_close(&ui)).unwrap_or(true);
                if ok { slint::CloseRequestResponse::HideWindow } else { slint::CloseRequestResponse::KeepWindowShown }
            }
        });
        let w = ui.as_weak();
        common::timer_start("set", slint::TimerMode::Repeated, 500, move || {
            if let Some(ui) = w.upgrade() {
                set::refresh(&ui);
            }
        });
    }
    engine::start(url.clone(), ui.as_weak());
    let w = ui.as_weak();
    outputs::attach(&ui);
    mixer_ui::wire(&ui, bridge);
    if solo {
        abin::init();
        bins::wire(&ui);
        vj::wire(&ui);
        show::init(&ui);
        tl::init(&ui);
        rec::init(&ui);
        match &player {
            Some(Ok(())) => player::start(&ui),
            Some(Err(e)) => common::err(&ui, format!("Player non aperto: {e}")),
            None => {}
        }
    }
    outputs::wire(&ui);
    // controller MIDI: nella Regia App li gestisce la Plancia (una porta MIDI la apre un programma solo)
    if solo && !progetto {
        midi::init(&ui);
    }

    let tick = slint::Timer::default();
    tick.start(slint::TimerMode::Repeated, Duration::from_millis(33), {
        let w = w.clone();
        // Standalone: FX o TESTO aperti su un canale mostrano il pannello "Canale selezionato"
        let mut insp = (-1, -1);
        move || {
            if let Some(ui) = w.upgrade() {
                outputs::tick(&ui);
                if solo {
                    vj::tick(&ui);
                    let m = ui.global::<Mix>();
                    let now = (m.get_fx_ch(), m.get_txt_ch());
                    if now != insp && (now.0 != -1 || now.1 != -1) {
                        layout::reveal("insp");
                    }
                    insp = now;
                }
            }
        }
    });
    // anteprime: nel mixer programma, bus e canali; nelle uscite la sorgente dell'uscita nell'editor.
    // Il motore unisce le richieste di chi le fa (from): la Regia web aperta non le toglie
    let pv = slint::Timer::default();
    pv.start(slint::TimerMode::Repeated, Duration::from_millis(1000), {
        let w = w.clone();
        move || {
            if w.upgrade().is_none() {
                return;
            }
            let mut want = serde_json::Map::new();
            // i pannelli che si vedono
            if layout::shown("pgm") || layout::shown("ch") {
                mixer_ui::preview_wants(&mut want);
            }
            if layout::shown("vj") {
                vj::anteprime(&mut want);
            }
            if layout::shown("out") {
                outputs::preview_wants(&mut want);
            }
            engine::send(json!({"cmd": "preview", "from": "regia-nativa", "want": want}));
        }
    });

    ui.invoke_focus_mixer();
    if !args.iter().any(|a| a == "--finestra") {
        let w2 = w.clone();
        common::timer_start("max", slint::TimerMode::SingleShot, 150, move || {
            if let Some(ui) = w2.upgrade() {
                ui.window().set_maximized(true);
            }
        });
    }
    // l'HWND alla prima Regia, per chi la apre una seconda volta (single.rs)
    {
        let w3 = w.clone();
        common::timer_start("single", slint::TimerMode::SingleShot, 300, move || {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let Some(ui) = w3.upgrade() else { return };
            if let Ok(h) = ui.window().window_handle().window_handle() {
                if let RawWindowHandle::Win32(x) = h.as_raw() {
                    single::set_window(x.hwnd.get());
                }
            }
        });
    }
    let r = ui.run();
    midi::fine();
    if solo && !player::locked() { vj::salva(); }
    if solo && !progetto {
        standalone::quit_engine(&url);
    }
    r
}
