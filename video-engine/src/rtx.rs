//! Upscaler NVIDIA: RTX Video Super Resolution (NGX) sulla stessa GPU e coda DX12 di wgpu.
//!
//! Solo su schede NVIDIA RTX con il motore compilato con l'SDK (`cfg(gaia_rtx)`, vedi build.rs) e
//! `nvngx_vsr.dll` accanto all'exe. L'avvio di NGX dura 1-2 s: gira in un thread, e finche' non e'
//! pronto (o se non c'e') il canale usa l'upscaler dello shader.
//!
//! Ingresso: texture RGBA8 alla risoluzione della sorgente. Uscita: RGBA8 con STORAGE_BINDING (UAV)
//! alla dimensione in cui il video viene disegnato. Prima della valutazione wgpu deve lasciare
//! l'ingresso come texture e l'uscita come storage (passo "stati" in comp.rs): NGX non cambia gli
//! stati delle risorse.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

pub struct Vsr {
    /// 0 in avvio, 1 pronto, 2 non disponibile
    st: Arc<AtomicU8>,
    /// righe per il log del motore (motore.log lo scrive il giro principale: take_msgs)
    msgs: Arc<Mutex<Vec<String>>>,
}

#[cfg(gaia_rtx)]
mod ffi {
    use std::ffi::c_void;
    unsafe extern "C" {
        pub fn gvsr_init(dev: *mut c_void, q: *mut c_void, path: *const u16, ngx: *mut i32) -> i32;
        pub fn gvsr_eval(i: *mut c_void, o: *mut c_void, iw: u32, ih: u32, ow: u32, oh: u32, q: i32, ngx: *mut i32) -> i32;
    }
}

impl Vsr {
    /// avvia NGX se la GPU e' NVIDIA su DX12 e la DLL c'e'; None altrove
    pub fn start(info: &wgpu::AdapterInfo, device: &wgpu::Device) -> Option<Self> {
        #[cfg(not(gaia_rtx))]
        {
            let _ = (info, device);
            None
        }
        #[cfg(gaia_rtx)]
        {
            use windows_core::Interface;
            if info.vendor != 0x10de || info.backend != wgpu::Backend::Dx12 { return None; }
            let dll = std::env::current_exe().ok()?.parent()?.join("nvngx_vsr.dll");
            if !dll.exists() {
                let l = format!("upscaler NVIDIA: manca {}, resta quello dello shader", dll.display());
                return Some(Self { st: Arc::new(AtomicU8::new(2)), msgs: Arc::new(Mutex::new(vec![l])) });
            }
            let (d, q) = unsafe {
                let h = device.as_hal::<wgpu::hal::api::Dx12>()?;
                (h.raw_device().as_raw() as usize, h.raw_queue().as_raw() as usize)
            };
            let st = Arc::new(AtomicU8::new(0));
            let msgs = Arc::new(Mutex::new(Vec::new()));
            let (s2, m2) = (st.clone(), msgs.clone());
            std::thread::Builder::new().name("rtx-vsr".into()).spawn(move || {
                let dir = std::env::temp_dir().join("gaia-video-ngx");
                let _ = std::fs::create_dir_all(&dir);
                let w: Vec<u16> = dir.to_string_lossy().encode_utf16().chain([0]).collect();
                let t = std::time::Instant::now();
                let mut ngx = 0;
                let rc = unsafe { ffi::gvsr_init(d as _, q as _, w.as_ptr(), &mut ngx) };
                let l = if rc == 0 {
                    format!("upscaler NVIDIA RTX pronto in {} ms", t.elapsed().as_millis())
                } else {
                    format!("upscaler NVIDIA non disponibile (passo {rc}, NGX 0x{ngx:08x}): resta quello dello shader")
                };
                m2.lock().unwrap().push(l);
                s2.store(if rc == 0 { 1 } else { 2 }, Ordering::Release);
            }).ok()?;
            Some(Self { st, msgs })
        }
    }

    /// righe nuove per il log
    pub fn take_msgs(&self) -> Vec<String> { std::mem::take(&mut *self.msgs.lock().unwrap()) }

    pub fn ready(&self) -> bool { self.st.load(Ordering::Acquire) == 1 }

    /// stato per la Regia: "avvio", "attivo", "assente"
    pub fn status(&self) -> &'static str {
        match self.st.load(Ordering::Acquire) { 0 => "avvio", 1 => "attivo", _ => "assente" }
    }

    /// nitidezza della Regia (0..1) -> qualita' VSR: fino a 50 % la 1 (misurata come la migliore
    /// e la meno cara, 11/12/2026), poi 2, 3 e 4 verso il 100 %
    pub fn quality(up: f32) -> i32 { (1 + ((up.clamp(0.0, 1.0) - 0.5).max(0.0) * 6.0 + 1e-3) as i32).min(4) }

    /// accoda sulla coda di wgpu l'ingrandimento di `i` (iw x ih) in `o` (ow x oh). Le texture devono
    /// essere gia' negli stati giusti e il lavoro di wgpu che le prepara gia' inviato (submit)
    #[allow(clippy::too_many_arguments)]
    pub fn eval(&self, i: &wgpu::Texture, o: &wgpu::Texture, iw: u32, ih: u32, ow: u32, oh: u32, q: i32) -> bool {
        #[cfg(not(gaia_rtx))]
        {
            let _ = (i, o, iw, ih, ow, oh, q);
            false
        }
        #[cfg(gaia_rtx)]
        {
            use windows_core::Interface;
            if !self.ready() { return false; }
            type Dx = wgpu::hal::api::Dx12;
            let (Some(ih_), Some(oh_)) = (unsafe { i.as_hal::<Dx>() }, unsafe { o.as_hal::<Dx>() }) else { return false };
            let (ip, op) = unsafe { (ih_.raw_resource().as_raw(), oh_.raw_resource().as_raw()) };
            let mut ngx = 0;
            let rc = unsafe { ffi::gvsr_eval(ip, op, iw, ih, ow, oh, q, &mut ngx) };
            if rc != 0 {
                self.msgs.lock().unwrap().push(format!("upscaler NVIDIA: valutazione fallita (NGX 0x{ngx:08x}), torno allo shader"));
                self.st.store(2, Ordering::Release);
            }
            rc == 0
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn quality_scale() {
        let q = super::Vsr::quality;
        assert_eq!([q(0.0), q(0.3), q(0.5), q(0.67), q(0.84), q(1.0)], [1, 1, 1, 2, 3, 4]);
    }
}
