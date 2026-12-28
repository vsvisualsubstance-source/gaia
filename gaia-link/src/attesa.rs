//! Letture con attesa per i collegamenti ws (28/12/2026).
//!
//! `set_read_timeout` su Windows non e' affidabile: se i dati arrivano proprio quando l'attesa scade,
//! la lettura torna l'errore 997 invece di "tempo scaduto", e il collegamento si chiudeva da solo
//! (la Regia mostrava "motore spento" per 2 secondi, circa una volta al minuto). Qui si chiede prima
//! se c'e' qualcosa da leggere (WSAPoll) e solo allora si legge.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub struct Attesa {
    s: TcpStream,
    max: Option<Duration>,
}

impl Attesa {
    pub fn new(s: TcpStream, max: Option<Duration>) -> io::Result<Self> {
        let mut a = Self { s, max: None };
        a.set_read_timeout(max)?;
        Ok(a)
    }
    /// quanto aspetta una lettura; poi torna WouldBlock. None: aspetta sempre
    pub fn set_read_timeout(&mut self, max: Option<Duration>) -> io::Result<()> {
        #[cfg(not(windows))]
        self.s.set_read_timeout(max)?;
        self.max = max;
        Ok(())
    }
    pub fn set_nodelay(&self, si: bool) -> io::Result<()> { self.s.set_nodelay(si) }
}

impl Read for Attesa {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        #[cfg(windows)]
        if let Some(d) = self.max {
            if !pronto(&self.s, d)? { return Err(io::ErrorKind::WouldBlock.into()); }
        }
        self.s.read(buf)
    }
}
impl Write for Attesa {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> { self.s.write(buf) }
    fn flush(&mut self) -> io::Result<()> { self.s.flush() }
}

/// c'e' da leggere (o il collegamento e' chiuso) entro `d`?
#[cfg(windows)]
fn pronto(s: &TcpStream, d: Duration) -> io::Result<bool> {
    use std::os::windows::io::AsRawSocket;
    #[repr(C)]
    struct PollFd { fd: usize, events: i16, revents: i16 }
    #[link(name = "ws2_32")]
    unsafe extern "system" { fn WSAPoll(fds: *mut PollFd, n: u32, ms: i32) -> i32; }
    const POLLIN: i16 = 0x0300;
    let mut p = PollFd { fd: s.as_raw_socket() as usize, events: POLLIN, revents: 0 };
    // SAFETY: un solo elemento valido, e il socket resta aperto finche' `s` e' in prestito
    match unsafe { WSAPoll(&mut p, 1, d.as_millis().clamp(1, i32::MAX as u128) as i32) } {
        0 => Ok(false),
        n if n > 0 => Ok(true),
        _ => Err(io::Error::last_os_error()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aspetta_legge_e_vede_la_chiusura() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let mut a = Attesa::new(l.accept().unwrap().0, Some(Duration::from_millis(20))).unwrap();
        let mut b = [0u8; 8];
        let t = std::time::Instant::now();
        assert!(matches!(a.read(&mut b).unwrap_err().kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut));
        assert!(t.elapsed().as_millis() >= 10);
        c.write_all(b"ciao").unwrap();
        assert_eq!(a.read(&mut b).unwrap(), 4);
        drop(c);
        assert_eq!(a.read(&mut b).unwrap(), 0);
    }
}
