//! Richieste HTTP al bridge della Plancia (127.0.0.1:8080): JSON in risposta, anche a pezzi (chunked).

use serde_json::Value;
use std::time::Duration;

/// GET http semplice verso il bridge (127.0.0.1): corpo JSON (come la Console Audio)
pub fn http_get(host: &str, path: &str) -> Option<Value> {
    http_req(host, "GET", path, None)
}

pub fn http_req(host: &str, method: &str, path: &str, body: Option<&str>) -> Option<Value> {
    use std::io::{Read, Write};
    // Regia Standalone: niente Plancia, risponde il disco (local.rs)
    if host == crate::local::HOST {
        return crate::local::handle(method, path, body);
    }
    let addr = host.parse().ok()?;
    let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(20))).ok()?;
    match body {
        Some(b) => write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len()).ok()?,
        None => write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").ok()?,
    }
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).ok()?;
    let i = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
    let mut body = buf[i + 4..].to_vec();
    if head.contains("transfer-encoding: chunked") {
        let mut out = Vec::new();
        let mut p = 0;
        while let Some(e) = body[p..].windows(2).position(|w| w == b"\r\n") {
            let n = usize::from_str_radix(String::from_utf8_lossy(&body[p..p + e]).trim(), 16).ok()?;
            if n == 0 {
                break;
            }
            let a = p + e + 2;
            out.extend_from_slice(body.get(a..a + n)?);
            p = a + n + 2;
        }
        body = out;
    }
    serde_json::from_slice(&body).ok()
}
