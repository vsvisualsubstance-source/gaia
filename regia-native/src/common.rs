//! Pezzi comuni dell'interfaccia della Regia: immagini, modelli fissi, timer con nome, avvisi.

use crate::AppWindow;
use slint::{ComponentHandle, Model, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

thread_local! {
    static TIMERS: RefCell<HashMap<String, slint::Timer>> = RefCell::new(HashMap::new());
}

pub fn img(px: Vec<u8>, w: usize, h: usize) -> slint::Image {
    let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
    b.make_mut_bytes().copy_from_slice(&px);
    slint::Image::from_rgba8(b)
}

/// modello fisso allineato alle righe nuove: toglie in fondo, cambia solo le righe diverse
pub fn model_sync<T: Clone + PartialEq + 'static>(m: &VecModel<T>, rows: Vec<T>) {
    while m.row_count() > rows.len() {
        m.remove(m.row_count() - 1);
    }
    for (i, r) in rows.into_iter().enumerate() {
        if i < m.row_count() {
            if m.row_data(i).as_ref() != Some(&r) {
                m.set_row_data(i, r);
            }
        } else {
            m.push(r);
        }
    }
}

pub fn timer_start(name: &str, mode: slint::TimerMode, ms: u64, f: impl FnMut() + 'static) {
    let t = slint::Timer::default();
    t.start(mode, Duration::from_millis(ms), f);
    TIMERS.with(|m| m.borrow_mut().insert(name.to_string(), t));
}

pub fn info(ui: &AppWindow, m: String) {
    ui.set_info(m.into());
    let w = ui.as_weak();
    timer_start("info", slint::TimerMode::SingleShot, 6000, move || {
        if let Some(ui) = w.upgrade() {
            ui.set_info(SharedString::new());
        }
    });
}

pub fn err(ui: &AppWindow, m: String) {
    ui.set_error(m.into());
    let w = ui.as_weak();
    timer_start("err", slint::TimerMode::SingleShot, 8000, move || {
        if let Some(ui) = w.upgrade() {
            ui.set_error(SharedString::new());
        }
    });
}
