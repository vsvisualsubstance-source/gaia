//! Misura del giro VBAN (8/12/2026): Console della touring -> VBAN "Gaia" -> PC del Controller ->
//! VBAN "Controller" -> di nuovo qui. Si tengono gli inviluppi (RMS per pacchetto, con l'ora) degli
//! ultimi WINDOW_S secondi di quello che parte e di quello che torna; il comando `net.rtt` li confronta
//! e trova lo spostamento in cui si somigliano di piu' (variazioni dell'inviluppo, cioe' i colpi).
//! Il risultato e' il tempo dall'invio del pacchetto all'arrivo del ritorno: rete + tutto il PC del
//! Controller (ricevitore VBAN, cavo virtuale, Controller, invio). Non comprende la riserva
//! dell'ingresso di qui (lights.buffer) ne' la scheda di uscita.
//! Serve musica con colpi: col silenzio o un tono fisso non c'e' niente da confrontare.

use std::collections::VecDeque;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

const WINDOW_S: f64 = 12.0;
const STEP_S: f64 = 0.002;
const MAX_LAG_S: f64 = 1.0;

pub struct Probe {
    t0: Instant,
    out: Mutex<VecDeque<(f64, f32)>>,
    inp: Mutex<VecDeque<(f64, f32)>>,
    pub last: Mutex<Option<serde_json::Value>>,
}

pub static PROBE: LazyLock<Probe> = LazyLock::new(|| Probe {
    t0: Instant::now(),
    out: Mutex::new(VecDeque::new()),
    inp: Mutex::new(VecDeque::new()),
    last: Mutex::new(None),
});

fn rms(s: &[f32]) -> f32 {
    if s.is_empty() { return 0.0; }
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

fn add(q: &Mutex<VecDeque<(f64, f32)>>, t: f64, v: f32) {
    if let Ok(mut d) = q.lock() {
        d.push_back((t, v));
        while d.front().is_some_and(|x| t - x.0 > WINDOW_S) { d.pop_front(); }
    }
}

impl Probe {
    pub fn sent(&self, now: Instant, samples: &[f32]) { add(&self.out, now.duration_since(self.t0).as_secs_f64(), rms(samples)); }
    pub fn received(&self, now: Instant, samples: &[f32]) { add(&self.inp, now.duration_since(self.t0).as_secs_f64(), rms(samples)); }

    /// confronta gli ultimi secondi e salva il risultato (anche nello stato del motore)
    pub fn measure(&self) -> serde_json::Value {
        let out: Vec<(f64, f32)> = self.out.lock().map(|d| d.iter().copied().collect()).unwrap_or_default();
        let inp: Vec<(f64, f32)> = self.inp.lock().map(|d| d.iter().copied().collect()).unwrap_or_default();
        let v = match lag(&out, &inp) {
            Ok((ms, corr, conf)) => serde_json::json!({"ok": true, "ms": (ms * 10.0).round() / 10.0, "corr": (corr * 100.0).round() / 100.0, "confidence": (conf * 100.0).round() / 100.0}),
            Err(e) => serde_json::json!({"ok": false, "error": e}),
        };
        if let Ok(mut l) = self.last.lock() { *l = Some(v.clone()); }
        v
    }
}

/// inviluppo su una griglia regolare: media dei pacchetti di ogni passo, buchi riempiti col precedente
fn grid(pts: &[(f64, f32)], from: f64, n: usize) -> Vec<f32> {
    let mut sum = vec![0f32; n];
    let mut cnt = vec![0u32; n];
    for &(t, v) in pts {
        let i = ((t - from) / STEP_S).floor();
        if i >= 0.0 && (i as usize) < n { sum[i as usize] += v; cnt[i as usize] += 1; }
    }
    let mut last = 0f32;
    (0..n).map(|i| { if cnt[i] > 0 { last = sum[i] / cnt[i] as f32; } last }).collect()
}

/// (ritardo in ms, correlazione al ritardo migliore, distacco dal secondo picco lontano)
pub fn lag(out: &[(f64, f32)], inp: &[(f64, f32)]) -> Result<(f64, f64, f64), String> {
    let (Some(o0), Some(o1), Some(i1)) = (out.first(), out.last(), inp.last()) else { return Err("niente in uscita o niente di ritorno".into()) };
    let from = o0.0.max(inp.first().map(|x| x.0).unwrap_or(0.0) - MAX_LAG_S);
    let to = o1.0.max(i1.0);
    if to - from < 4.0 { return Err("servono almeno 4 s di audio nei due versi".into()); }
    let n = ((to - from) / STEP_S) as usize;
    let d = |v: Vec<f32>| -> Vec<f32> { let mut p = 0f32; v.into_iter().map(|x| { let r = x - p; p = x; r }).collect() };
    let a = d(grid(out, from, n));
    let b = d(grid(inp, from, n));
    let max_lag = (MAX_LAG_S / STEP_S) as usize;
    let corr_at = |k: usize| -> f64 {
        let m = n.saturating_sub(k);
        if m < 1000 { return 0.0; }
        let (mut sab, mut saa, mut sbb) = (0f64, 0f64, 0f64);
        for i in 0..m { let (x, y) = (a[i] as f64, b[i + k] as f64); sab += x * y; saa += x * x; sbb += y * y; }
        if saa <= 0.0 || sbb <= 0.0 { 0.0 } else { sab / (saa * sbb).sqrt() }
    };
    let cs: Vec<f64> = (0..=max_lag).map(corr_at).collect();
    let (best, c) = cs.iter().copied().enumerate().fold((0, f64::MIN), |m, (k, c)| if c > m.1 { (k, c) } else { m });
    if c < 0.2 { return Err(format!("andata e ritorno non si somigliano (correlazione {c:.2}): serve musica con colpi, e il ritorno deve essere lo stesso audio")); }
    // secondo picco ad almeno 20 ms: se e' quasi alto come il primo la misura e' incerta (ritmo regolare)
    let far = (20.0e-3 / STEP_S) as usize;
    let second = cs.iter().enumerate().filter(|(k, _)| k.abs_diff(best) > far).map(|(_, c)| *c).fold(0f64, f64::max);
    Ok((best as f64 * STEP_S * 1000.0, c, if c > 0.0 { 1.0 - second / c } else { 0.0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_delay() {
        // "musica": colpi irregolari; ritorno uguale ma 137 ms dopo, a pacchetti di altra durata
        let mut out = Vec::new();
        let mut inp = Vec::new();
        let env = |t: f64| -> f32 { let x = (t * 7.31).sin() * (t * 2.17).cos() + (t * 13.7).sin().powi(9); (x.abs() as f32) + 0.05 };
        let mut t = 0.0;
        while t < 8.0 { out.push((t, env(t))); t += 256.0 / 48000.0; }
        let mut t = 0.137;
        while t < 8.2 { inp.push((t, env(t - 0.137) * 0.6)); t += 256.0 / 44100.0; }
        let (ms, c, _) = lag(&out, &inp).unwrap();
        assert!((ms - 137.0).abs() <= 6.0, "ritardo {ms} ms (corr {c})");
    }

    #[test]
    fn silence_is_an_error() {
        let out: Vec<(f64, f32)> = (0..2000).map(|i| (i as f64 * 0.005, 0.0)).collect();
        assert!(lag(&out, &out).is_err());
    }
}
