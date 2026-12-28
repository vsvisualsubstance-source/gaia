//! Nomi veri dei monitor. Windows numera gli schermi (\\.\DISPLAY1, 2...) e la numerazione cambia
//! ricollegando i cavi (1/12: l'HDMI da DISPLAY2 e' diventato DISPLAY1 e il motore e' finito a schermo
//! intero sul monitor principale). Qui, per ogni \\.\DISPLAYn: il codice del monitor (es. IWB0000,
//! dall'ID del dispositivo) e il nome scritto nell'EDID (es. "PC Monitor"), che non cambiano.

#[derive(Clone, Debug, Default)]
pub struct MonInfo {
    pub device: String, // \\.\DISPLAY1
    pub code: String,   // IWB0000
    pub name: String,   // PC Monitor (nome dall'EDID; vuoto se non si legge)
}

#[cfg(windows)]
mod win {
    use super::MonInfo;

    #[repr(C)]
    struct DisplayDevice {
        cb: u32,
        device_name: [u16; 32],
        device_string: [u16; 128],
        state_flags: u32,
        device_id: [u16; 128],
        device_key: [u16; 128],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumDisplayDevicesW(device: *const u16, i: u32, dd: *mut DisplayDevice, flags: u32) -> i32;
    }
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(key: isize, sub: *const u16, opts: u32, sam: u32, out: *mut isize) -> i32;
        fn RegEnumKeyExW(key: isize, i: u32, name: *mut u16, len: *mut u32, r: *mut u32, c: *mut u16, cl: *mut u32, t: *mut u64) -> i32;
        fn RegQueryValueExW(key: isize, name: *const u16, r: *mut u32, typ: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }
    const HKLM: isize = 0x8000_0002u32 as i32 as isize;
    const KEY_READ: u32 = 0x20019;
    const ATTACHED: u32 = 1;

    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
    fn s(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]) }

    fn dd() -> DisplayDevice {
        DisplayDevice { cb: std::mem::size_of::<DisplayDevice>() as u32, device_name: [0; 32], device_string: [0; 128], state_flags: 0, device_id: [0; 128], device_key: [0; 128] }
    }

    struct Key(isize);
    impl Drop for Key { fn drop(&mut self) { unsafe { RegCloseKey(self.0); } } }
    fn open(parent: isize, path: &str) -> Option<Key> {
        let mut k = 0isize;
        (unsafe { RegOpenKeyExW(parent, w(path).as_ptr(), 0, KEY_READ, &mut k) } == 0).then_some(Key(k))
    }
    fn value(k: &Key, name: &str) -> Option<Vec<u8>> {
        let n = w(name);
        let mut len = 0u32;
        if unsafe { RegQueryValueExW(k.0, n.as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut len) } != 0 { return None; }
        let mut buf = vec![0u8; len as usize];
        (unsafe { RegQueryValueExW(k.0, n.as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), buf.as_mut_ptr(), &mut len) } == 0).then(|| { buf.truncate(len as usize); buf })
    }
    fn subkeys(k: &Key) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = 256u32;
            if unsafe { RegEnumKeyExW(k.0, i, name.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) } != 0 { break; }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        out
    }

    /// nome del monitor dall'EDID (descrittore 0xFC) dell'istanza con quel "Driver"
    fn edid_name(code: &str, driver: &str) -> String {
        let Some(base) = open(HKLM, &format!("SYSTEM\\CurrentControlSet\\Enum\\DISPLAY\\{code}")) else { return String::new() };
        for inst in subkeys(&base) {
            let Some(ik) = open(base.0, &inst) else { continue };
            let drv = value(&ik, "Driver").map(|b| { let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(); s(&u) }).unwrap_or_default();
            if !drv.eq_ignore_ascii_case(driver) { continue; }
            let Some(pk) = open(ik.0, "Device Parameters") else { continue };
            let Some(e) = value(&pk, "EDID") else { continue };
            for off in [54usize, 72, 90, 108] {
                if e.len() >= off + 18 && e[off] == 0 && e[off + 1] == 0 && e[off + 3] == 0xFC {
                    return String::from_utf8_lossy(&e[off + 5..off + 18]).split('\n').next().unwrap_or("").trim().to_string();
                }
            }
        }
        String::new()
    }

    pub fn list() -> Vec<MonInfo> {
        let mut out = Vec::new();
        for i in 0..16 {
            let mut a = dd();
            if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut a, 0) } == 0 { break; }
            if a.state_flags & ATTACHED == 0 { continue; }
            let mut m = dd();
            let mut info = MonInfo { device: s(&a.device_name), ..Default::default() };
            if unsafe { EnumDisplayDevicesW(a.device_name.as_ptr(), 0, &mut m, 0) } != 0 {
                // "MONITOR\IWB0000\{4d36e96e-...}\0017": codice e chiave del driver
                let id = s(&m.device_id);
                let parts: Vec<&str> = id.split('\\').collect();
                if parts.len() >= 4 {
                    info.code = parts[1].to_string();
                    info.name = edid_name(parts[1], &parts[2..].join("\\"));
                }
            }
            out.push(info);
        }
        out
    }
}

#[cfg(windows)]
pub fn list() -> Vec<MonInfo> { win::list() }

/// monitor scelto: "esterno" (il primo non principale), "principale", un numero (ordine di winit),
/// il nome vero (EDID, es. "PC Monitor"), il codice (es. IWB0000) o DISPLAYn. Nome vero e codice
/// restano uguali quando Windows rinumera gli schermi; DISPLAYn no.
pub fn pick(el: &winit::event_loop::ActiveEventLoop, want: &str) -> Option<winit::monitor::MonitorHandle> {
    let all: Vec<_> = el.available_monitors().collect();
    let primary = el.primary_monitor();
    let is_primary = |m: &winit::monitor::MonitorHandle| primary.as_ref() == Some(m);
    let lw = want.trim().to_lowercase();
    match lw.as_str() {
        "esterno" | "external" => all.iter().find(|m| !is_primary(m)).cloned(),
        "principale" | "primary" => primary.clone(),
        _ => {
            if let Ok(i) = lw.parse::<usize>() { return all.get(i).cloned(); }
            let info = list();
            let dev = |m: &winit::monitor::MonitorHandle| m.name().unwrap_or_default();
            all.iter().find(|m| info.iter().any(|x| x.device.eq_ignore_ascii_case(&dev(m))
                    && ((!x.name.is_empty() && x.name.to_lowercase() == lw) || x.code.to_lowercase() == lw))).cloned()
                .or_else(|| all.iter().find(|m| info.iter().any(|x| x.device.eq_ignore_ascii_case(&dev(m)) && !x.name.is_empty() && x.name.to_lowercase().contains(&lw))).cloned())
                .or_else(|| all.iter().find(|m| dev(m).to_lowercase().contains(&lw)).cloned())
        }
    }
}


#[cfg(not(windows))]
pub fn list() -> Vec<MonInfo> { Vec::new() }

/// c'e' una barra delle applicazioni su questo schermo? Sta sempre davanti: la copre solo una finestra
/// a tutto schermo vera, non quella un pixel piu' alta (comp::SBORDO)
#[cfg(windows)]
pub fn taskbar_on(x: i32, y: i32, w: u32, h: u32) -> bool {
    #[repr(C)]
    #[derive(Default)]
    struct Rect { l: i32, t: i32, r: i32, b: i32 }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowExW(parent: isize, after: isize, class: *const u16, name: *const u16) -> isize;
        fn GetWindowRect(h: isize, r: *mut Rect) -> i32;
        fn IsWindowVisible(h: isize) -> i32;
    }
    ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"].iter().any(|c| {
        let c: Vec<u16> = c.encode_utf16().chain([0]).collect();
        let mut win = 0;
        loop {
            // SAFETY: stringa terminata da zero e rettangolo locale validi per tutta la chiamata
            win = unsafe { FindWindowExW(0, win, c.as_ptr(), std::ptr::null()) };
            if win == 0 { return false; }
            let mut r = Rect::default();
            if unsafe { IsWindowVisible(win) != 0 && GetWindowRect(win, &mut r) != 0 }
                && r.l < x + w as i32 && r.r > x && r.t < y + h as i32 && r.b > y { return true; }
        }
    })
}
#[cfg(not(windows))]
pub fn taskbar_on(_: i32, _: i32, _: u32, _: u32) -> bool { false }

#[cfg(test)]
mod tests {
    /// su questo PC: barra solo sul principale (0,0), non fuori da ogni schermo
    #[test]
    #[ignore]
    fn barra() {
        assert!(super::taskbar_on(0, 0, 1920, 1080));
        assert!(!super::taskbar_on(1920, -1080, 3840, 2160));
    }
}
