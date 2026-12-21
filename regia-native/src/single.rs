//! Una sola Regia per motore su questa macchina (21/12/2026). "Apri in Regia" della Plancia, il
//! collegamento sul desktop e un doppio clic aprivano ogni volta una Regia nuova: due Regie sullo
//! stesso motore si contendono canali, set e uscite.
//!
//! La prima Regia ascolta su 127.0.0.1, porta del motore + 20000 (8791 -> 28791; Standalone e player
//! hanno motori e quindi porte diverse, possono stare aperti insieme). A chi si collega risponde
//! "gaia-regia <HWND>". Una seconda Regia trova la porta occupata, legge l'HWND, porta davanti la
//! finestra che c'e' gia' (anche se ridotta a icona) ed esce. Se sulla porta risponde altro, la Regia
//! parte normalmente: meglio due Regie che nessuna.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;

const TAG: &str = "gaia-regia ";
/// HWND della finestra di questa Regia, appena c'e' (0 prima)
static HWND: AtomicIsize = AtomicIsize::new(0);

pub fn lock_port(engine_port: u16) -> u16 {
    engine_port.saturating_add(20000)
}

/// true: questa e' la prima Regia (o non si sa: si parte). false: ce n'era gia' una, portata davanti
pub fn claim(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    match TcpListener::bind(addr) {
        Ok(l) => {
            std::thread::spawn(move || serve(l));
            true
        }
        Err(_) => match ask(addr) {
            Some(h) => {
                raise(h);
                false
            }
            // porta occupata da altro, o Regia che non risponde: si parte comunque
            None => true,
        },
    }
}

/// da chiamare quando la finestra esiste (dopo il primo giro del ciclo degli eventi)
pub fn set_window(h: isize) {
    HWND.store(h, Ordering::Relaxed);
}

fn serve(l: TcpListener) {
    for s in l.incoming().flatten() {
        let mut s = s;
        let _ = s.write_all(format!("{TAG}{}\n", HWND.load(Ordering::Relaxed)).as_bytes());
    }
}

fn ask(addr: SocketAddr) -> Option<isize> {
    // la prima Regia puo' non avere ancora la finestra (aperte quasi insieme): si riprova un poco
    for _ in 0..10 {
        let s = TcpStream::connect_timeout(&addr, Duration::from_millis(500)).ok()?;
        s.set_read_timeout(Some(Duration::from_millis(800))).ok()?;
        let mut buf = String::new();
        let _ = s.take(64).read_to_string(&mut buf);
        let h: isize = buf.trim().strip_prefix(TAG.trim_end())?.trim().parse().ok()?;
        if h != 0 {
            return Some(h);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    // c'e' una Regia ma ancora senza finestra: non se ne apre comunque un'altra
    Some(0)
}

fn raise(h: isize) {
    #[cfg(windows)]
    {
        if h == 0 {
            return;
        }
        unsafe extern "system" {
            fn IsIconic(h: isize) -> i32;
            fn ShowWindow(h: isize, cmd: i32) -> i32;
            fn SetForegroundWindow(h: isize) -> i32;
        }
        // SAFETY: HWND avuto dalla prima Regia; se nel frattempo e' stata chiusa le chiamate falliscono e basta
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, 9); // SW_RESTORE
            }
            SetForegroundWindow(h);
        }
    }
    #[cfg(not(windows))]
    let _ = h;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconda_regia_trova_la_prima() {
        // porta libera qualsiasi: la prima prende il lucchetto, la seconda legge l'HWND e non parte
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(claim(port));
        set_window(4242);
        assert_eq!(ask(SocketAddr::from(([127, 0, 0, 1], port))), Some(4242));
        // porta tenuta da altro che non risponde "gaia-regia": si parte
        let other = TcpListener::bind("127.0.0.1:0").unwrap();
        let p2 = other.local_addr().unwrap().port();
        std::thread::spawn(move || { for s in other.incoming().flatten() { let mut s = s; let _ = s.write_all(b"HTTP/1.1 200 OK\r\n"); } });
        assert_eq!(ask(SocketAddr::from(([127, 0, 0, 1], p2))), None);
    }
}
