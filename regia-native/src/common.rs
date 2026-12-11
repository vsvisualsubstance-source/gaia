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

/// domanda Si'/No(/Annulla) senza bloccare l'interfaccia. Una finestra di messaggio di Windows
/// aperta dentro il ciclo di Slint resta invisibile finche' la coda non si svuota: con un video in
/// anteprima non si svuota mai e la Regia sembra bloccata (msi, Crea player, 11/12/2026). Qui la
/// domanda gira in un suo thread e la risposta torna nel ciclo dell'interfaccia.
pub fn ask(
    ui: &AppWindow,
    title: &str,
    text: String,
    buttons: rfd::MessageButtons,
    level: rfd::MessageLevel,
    then: impl FnOnce(&AppWindow, rfd::MessageDialogResult) + Send + 'static,
) {
    // la finestra della Regia come proprietaria: la domanda resta sopra e la Regia non si tocca
    // finche' non si risponde (ma continua a disegnarsi)
    let owner = {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        ui.window().window_handle().window_handle().ok().and_then(|h| match h.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
            _ => None,
        })
    };
    let w = ui.as_weak();
    let title = title.to_string();
    std::thread::spawn(move || {
        let mut d = rfd::MessageDialog::new().set_title(title).set_description(text).set_buttons(buttons).set_level(level);
        if let Some(h) = owner {
            d = d.set_parent(&Owner(h));
        }
        let r = d.show();
        let _ = w.upgrade_in_event_loop(move |ui| then(&ui, r));
    });
}

/// finestra proprietaria di una domanda, dal suo HWND (passa tra i thread come numero)
struct Owner(isize);

impl raw_window_handle::HasWindowHandle for Owner {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let h = std::num::NonZeroIsize::new(self.0).ok_or(raw_window_handle::HandleError::Unavailable)?;
        let raw = raw_window_handle::RawWindowHandle::Win32(raw_window_handle::Win32WindowHandle::new(h));
        // SAFETY: la finestra della Regia vive finche' la domanda e' aperta (la disabilita lei)
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

impl raw_window_handle::HasDisplayHandle for Owner {
    fn display_handle(&self) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Ok(raw_window_handle::DisplayHandle::windows())
    }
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
