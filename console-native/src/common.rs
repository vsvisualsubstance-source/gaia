//! Pezzi comuni: immagini, avvisi in alto, timer con nome.

use crate::*;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, SharedString};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

thread_local! {
    /// timer dei pulsanti tenuti premuti (fase fine che ripete, hot cue lungo = cancella, rotella)
    pub(crate) static TIMERS: RefCell<HashMap<String, slint::Timer>> = RefCell::new(HashMap::new());
}

pub(crate) fn img(px: &[u8], w: usize, h: usize) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(px, w as u32, h as u32))
}

/// messaggio informativo (verde) nella barra in alto: sparisce dopo 6 s
pub(crate) fn info(ui: &AppWindow, m: String) {
    ui.set_info(m.into());
    let w = ui.as_weak();
    timer_start("info", slint::TimerMode::SingleShot, 6000, move || {
        if let Some(ui) = w.upgrade() {
            ui.set_info(SharedString::new());
        }
    });
}

/// errore (rosso) nella barra in alto: sparisce dopo 8 s
pub(crate) fn err(ui: &AppWindow, m: String) {
    ui.set_error(m.into());
    let w = ui.as_weak();
    timer_start("err", slint::TimerMode::SingleShot, 8000, move || {
        if let Some(ui) = w.upgrade() {
            ui.set_error(SharedString::new());
        }
    });
}

/// timer col nome: un solo timer per nome, quello vecchio si ferma
pub(crate) fn timer_start(name: &str, mode: slint::TimerMode, ms: u64, f: impl FnMut() + 'static) {
    let t = slint::Timer::default();
    t.start(mode, Duration::from_millis(ms), f);
    TIMERS.with(|m| m.borrow_mut().insert(name.to_string(), t));
}

pub(crate) fn timer_stop(name: &str) {
    TIMERS.with(|m| m.borrow_mut().remove(name));
}
