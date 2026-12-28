//! Maschere delle uscite (28/12/2026, come `mk` della Regia v56): forme chiuse di curve di Bezier in
//! coordinate dell'uscita 0..1. Normale = dentro la forma e' nero; inversa = si vede solo dentro.
//! Il disegno (un byte per punto, 255 = si vede) serve al motore, che lo carica come texture, e
//! all'editor della Regia nativa: stesso codice, stesso risultato.

use serde_json::{Value, json};

pub type P = [f64; 2];

/// un vertice con le maniglie d'ingresso e d'uscita della curva
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nodo {
    pub p: P,
    pub i: P,
    pub o: P,
}

impl Nodo {
    /// un vertice ad angolo: maniglie sul punto
    pub fn angolo(p: P) -> Self {
        Nodo { p, i: p, o: p }
    }
    pub fn muovi(&mut self, f: impl Fn(P) -> P) {
        (self.p, self.i, self.o) = (f(self.p), f(self.i), f(self.o));
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Maschera {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub inv: bool,
    /// sfumatura del bordo, percento del lato corto (0..10 nell'editor)
    pub fe: f64,
    pub nodi: Vec<Nodo>,
}

fn punto(v: &Value) -> Option<P> {
    let a = v.as_array().filter(|a| a.len() == 2)?;
    let f = |k: usize| a[k].as_f64().filter(|x| x.is_finite()).map(|x| x.clamp(-20.0, 20.0));
    Some([f(0)?, f(1)?])
}

/// dal JSON della Regia (fixMk): si scartano le forme con meno di 2 vertici
pub fn da_json(v: &Value) -> Vec<Maschera> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["nodes"].as_array().is_some_and(|n| n.len() >= 2))
        .take(200)
        .enumerate()
        .map(|(k, m)| Maschera {
            id: m["id"].as_str().map(str::to_string).unwrap_or_else(|| format!("m{k}")),
            name: m["name"].as_str().unwrap_or("Maschera").into(),
            on: m["on"].as_bool().unwrap_or(true),
            inv: m["inv"].as_bool().unwrap_or(false),
            fe: m["fe"].as_f64().unwrap_or(0.0).clamp(0.0, 50.0),
            nodi: m["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .take(1000)
                .map(|n| {
                    let p = punto(&n["p"]).unwrap_or([0.5, 0.5]);
                    Nodo { p, i: punto(&n["i"]).unwrap_or(p), o: punto(&n["o"]).unwrap_or(p) }
                })
                .collect(),
        })
        .collect()
}

pub fn in_json(ms: &[Maschera]) -> Value {
    let r = |p: P| p.map(|x| (x * 1e5).round() / 1e5);
    json!(
        ms.iter()
            .map(|m| json!({ "id": m.id, "name": m.name, "on": m.on, "inv": m.inv, "fe": (m.fe * 1000.0).round() / 1000.0,
                             "nodes": m.nodi.iter().map(|n| json!({ "p": r(n.p), "i": r(n.i), "o": r(n.o) })).collect::<Vec<_>>() }))
            .collect::<Vec<_>>()
    )
}

/// ovale (ellNodes)
pub fn ovale(cx: f64, cy: f64, rx: f64, ry: f64) -> Vec<Nodo> {
    const K: f64 = 0.5523;
    [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]]
        .iter()
        .map(|&[a, b]: &P| {
            let (p, t) = ([cx + a * rx, cy + b * ry], [-b * rx * K, a * ry * K]);
            Nodo { p, i: [p[0] - t[0], p[1] - t[1]], o: [p[0] + t[0], p[1] + t[1]] }
        })
        .collect()
}

/// rettangolo (rectNodes)
pub fn rettangolo(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Nodo> {
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(Nodo::angolo).to_vec()
}

impl Maschera {
    /// contorno chiuso a tratti dritti: `per` punti per ogni curva (uno solo se il tratto e' dritto)
    pub fn contorno(&self, per: usize) -> Vec<P> {
        let n = self.nodi.len();
        let mut v = Vec::with_capacity(n * per);
        for k in 0..n {
            let (a, b) = (&self.nodi[k], &self.nodi[(k + 1) % n]);
            v.push(a.p);
            if a.o == a.p && b.i == b.p {
                continue;
            }
            for s in 1..per {
                let t = s as f64 / per as f64;
                let u = 1.0 - t;
                let (c0, c1, c2, c3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                v.push([0, 1].map(|q| c0 * a.p[q] + c1 * a.o[q] + c2 * b.i[q] + c3 * b.p[q]));
            }
        }
        v
    }

    /// il punto e' dentro la forma (regola del giro, come fill() della pagina)
    pub fn dentro(&self, x: f64, y: f64) -> bool {
        let c = self.contorno(24);
        let mut giro = 0;
        for k in 0..c.len() {
            let (a, b) = (c[k], c[(k + 1) % c.len()]);
            if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
                giro += if b[1] > a[1] { 1 } else { -1 };
            }
        }
        giro != 0
    }
}

/// riempie la forma (coordinate in punti dell'immagine) con i bordi morbidi: 0..1 per punto.
/// 4 righe sottili per riga, copertura orizzontale esatta
fn riempi(c: &[P], w: usize, h: usize) -> Vec<f32> {
    const S: usize = 4;
    let mut out = vec![0f32; w * h];
    let n = c.len();
    let mut lati: Vec<(f64, f64, f64, f64, i32)> = Vec::with_capacity(n); // y0, y1, x a y0, pendenza, verso
    for k in 0..n {
        let (a, b) = (c[k], c[(k + 1) % n]);
        if a[1] == b[1] {
            continue;
        }
        let (p, q, d) = if a[1] < b[1] { (a, b, 1) } else { (b, a, -1) };
        lati.push((p[1], q[1], p[0], (q[0] - p[0]) / (q[1] - p[1]), d));
    }
    lati.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut attivi: Vec<usize> = Vec::new();
    let mut pross = 0;
    let mut tagli: Vec<(f64, i32)> = Vec::new();
    let peso = 1.0 / S as f32;
    for y in 0..h {
        let riga = &mut out[y * w..(y + 1) * w];
        for s in 0..S {
            let yy = y as f64 + (s as f64 + 0.5) / S as f64;
            while pross < lati.len() && lati[pross].0 <= yy {
                attivi.push(pross);
                pross += 1;
            }
            attivi.retain(|&k| lati[k].1 > yy);
            if attivi.is_empty() {
                continue;
            }
            tagli.clear();
            tagli.extend(attivi.iter().map(|&k| (lati[k].2 + (yy - lati[k].0) * lati[k].3, lati[k].4)));
            tagli.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut giro = 0;
            for t in 0..tagli.len() - 1 {
                giro += tagli[t].1;
                if giro == 0 {
                    continue;
                }
                let (x0, x1) = (tagli[t].0.clamp(0.0, w as f64), tagli[t + 1].0.clamp(0.0, w as f64));
                if x1 <= x0 {
                    continue;
                }
                let (i0, i1) = (x0 as usize, (x1.ceil() as usize).min(w));
                if i1 - i0 == 1 {
                    riga[i0] += (x1 - x0) as f32 * peso;
                    continue;
                }
                riga[i0] += (i0 as f64 + 1.0 - x0) as f32 * peso;
                for v in &mut riga[i0 + 1..i1 - 1] {
                    *v += peso;
                }
                riga[i1 - 1] += (x1 - (i1 - 1) as f64) as f32 * peso;
            }
        }
    }
    for v in &mut out {
        *v = v.min(1.0);
    }
    out
}

/// media mobile di raggio `r` lungo una riga (fuori = 0)
fn media(src: &[f32], dst: &mut [f32], r: usize) {
    let n = src.len();
    let k = 1.0 / (2 * r + 1) as f32;
    let mut s: f32 = src[..r.min(n)].iter().sum();
    for x in 0..n {
        if x + r < n {
            s += src[x + r];
        }
        dst[x] = s.max(0.0) * k;
        if x >= r {
            s -= src[x - r];
        }
    }
}

/// sfocatura quasi gaussiana (3 medie mobili per verso); `sigma` in punti
fn sfoca(a: &mut Vec<f32>, w: usize, h: usize, sigma: f64) {
    let r = ((((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0).round() as usize).max(1);
    // orizzontale, poi girata: la seconda volta torna diritta
    let (mut w, mut h) = (w, h);
    for _ in 0..2 {
        let mut t = vec![0f32; w];
        let mut g = vec![0f32; w * h];
        for (y, riga) in a.chunks_exact_mut(w).enumerate() {
            for _ in 0..3 {
                media(riga, &mut t, r);
                riga.copy_from_slice(&t);
            }
            for (x, v) in riga.iter().enumerate() {
                g[x * h + y] = *v;
            }
        }
        *a = g;
        (w, h) = (h, w);
    }
}

/// la maschera di un'uscita, `w` x `h` punti (255 = si vede). None = nessuna maschera accesa.
/// Con almeno una inversa si parte dal nero: prima le inverse aprono, poi le normali coprono.
pub fn disegna(ms: &[Maschera], w: usize, h: usize) -> Option<Vec<u8>> {
    let on: Vec<&Maschera> = ms.iter().filter(|m| m.on && m.nodi.len() >= 2).collect();
    if on.is_empty() || w == 0 || h == 0 {
        return None;
    }
    let mut out = vec![if on.iter().any(|m| m.inv) { 0f32 } else { 1.0 }; w * h];
    for m in on.iter().filter(|m| m.inv).chain(on.iter().filter(|m| !m.inv)) {
        let sigma = m.fe * w.min(h) as f64 / 100.0;
        let c: Vec<P> = m.contorno(48).iter().map(|p| [p[0] * w as f64, p[1] * h as f64]).collect();
        let meta = if m.inv { 1.0 } else { 0.0 };
        // si lavora solo nel riquadro della forma (con la sfumatura)
        let mar = if sigma < 0.3 { 1.0 } else { sigma * 3.2 + 1.0 };
        let lim = |q: usize, max: usize| {
            let (lo, hi) = c.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[q]), a.1.max(p[q])));
            ((lo - mar).floor().clamp(0.0, max as f64) as usize, (hi + mar).ceil().clamp(0.0, max as f64) as usize)
        };
        let ((x0, x1), (y0, y1)) = (lim(0, w), lim(1, h));
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let (rw, rh) = (x1 - x0, y1 - y0);
        if sigma < 0.3 {
            let a = riempi(&c.iter().map(|p| [p[0] - x0 as f64, p[1] - y0 as f64]).collect::<Vec<_>>(), rw, rh);
            for y in 0..rh {
                for (o, a) in out[(y + y0) * w + x0..(y + y0) * w + x1].iter_mut().zip(&a[y * rw..]) {
                    *o += (meta - *o) * a;
                }
            }
            continue;
        }
        // sfumata: in piccolo (la sfocatura copre la differenza) e con un margine, perche' la forma
        // che esce dal quadro non si deve scurire sul bordo. Medie di raggio 2: sigma = radice di 6
        let k = (sigma / 6f64.sqrt()).max(1.0);
        let mar = 10.0;
        let (pw, ph) = ((rw as f64 / k).ceil() as usize + 21, (rh as f64 / k).ceil() as usize + 21);
        let pic: Vec<P> = c.iter().map(|p| [(p[0] - x0 as f64) / k + mar, (p[1] - y0 as f64) / k + mar]).collect();
        let mut a = riempi(&pic, pw, ph);
        sfoca(&mut a, pw, ph, sigma / k);
        for y in 0..rh {
            let fy = (y as f64 + 0.5) / k + mar - 0.5;
            let (j, ty) = (fy as usize, fy.fract() as f32);
            let (r0, r1) = (&a[j * pw..(j + 1) * pw], &a[(j + 1) * pw..(j + 2) * pw]);
            for (x, o) in out[(y + y0) * w + x0..(y + y0) * w + x1].iter_mut().enumerate() {
                let fx = (x as f64 + 0.5) / k + mar - 0.5;
                let (i, tx) = (fx as usize, fx.fract() as f32);
                let s = r0[i] + (r0[i + 1] - r0[i]) * tx;
                let t = r1[i] + (r1[i + 1] - r1[i]) * tx;
                *o += (meta - *o) * (s + (t - s) * ty);
            }
        }
    }
    Some(out.iter().map(|v| (v * 255.0 + 0.5) as u8).collect())
}

/// misura della texture del motore per un'uscita `w` x `h` (mkCanvas): lato lungo 2048 o 1024
pub fn misura(w: u32, h: u32) -> (u32, u32) {
    let (w, h) = (w.max(1), h.max(1));
    let big = if w.max(h) > 1100 { 2048 } else { 1024 };
    let c = |a: u32, b: u32| ((big as f64 * a as f64 / b as f64).round() as u32).max(16);
    if w >= h { (big, c(h, w)) } else { (c(w, h), big) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(inv: bool, fe: f64, nodi: Vec<Nodo>) -> Maschera {
        Maschera { id: "a".into(), name: "Maschera 1".into(), on: true, inv, fe, nodi }
    }

    #[test]
    fn forme_e_ordine() {
        let (w, h) = (100, 80);
        let at = |a: &[u8], x: usize, y: usize| a[y * w + x];
        assert!(disegna(&[], w, h).is_none());
        let mut spenta = m(true, 0.0, rettangolo(0.3, 0.3, 0.7, 0.7));
        spenta.on = false;
        assert!(disegna(&[spenta], w, h).is_none());
        // inversa: si vede solo dentro. La normale copre anche dentro l'inversa, in qualunque ordine
        let a = disegna(&[m(false, 0.0, rettangolo(0.45, 0.45, 0.55, 0.55)), m(true, 0.0, rettangolo(0.3, 0.3, 0.7, 0.7))], w, h).unwrap();
        assert_eq!((at(&a, 5, 5), at(&a, 35, 30), at(&a, 50, 40)), (0, 255, 0));
        // solo normale: fuori si vede
        let b = disegna(&[m(false, 0.0, ovale(0.5, 0.5, 0.2, 0.2))], w, h).unwrap();
        assert_eq!((at(&b, 5, 5), at(&b, 50, 40), at(&b, 32, 26)), (255, 0, 255));
        // area dell'ovale: pi r r
        let coperti: f64 = b.iter().map(|v| 1.0 - *v as f64 / 255.0).sum::<f64>() / (w * h) as f64;
        assert!((coperti - std::f64::consts::PI * 0.04).abs() < 0.001, "{coperti}");
    }

    #[test]
    fn sfumatura() {
        // mezzo quadro, sfumato: sul bordo della forma e' a meta', lontano e' pieno, sul bordo del
        // quadro (la forma prosegue fuori) non si scurisce
        for (w, h) in [(200, 200), (1920, 1080)] {
            let a = disegna(&[m(true, 5.0, rettangolo(-1.0, -1.0, 0.5, 2.0))], w, h).unwrap();
            let r = h / 2 * w;
            assert!((a[r + w / 2] as i32 - 128).abs() < 6, "{}", a[r + w / 2]);
            assert!(a[r] >= 254 && a[0] >= 254 && a[r + w - 1] <= 1);
            // a un sigma dal bordo: 84 % (curva della gaussiana)
            let s = 0.05 * h as f64;
            let v = a[r + (w as f64 / 2.0 - s) as usize] as i32;
            assert!((v - 214).abs() < 8, "{w}: {v}");
        }
    }

    #[test]
    fn json_e_dentro() {
        let v = json!([{ "id": "1.m1", "name": "A", "inv": true, "nodes": [{ "p": [0.1, 0.1] }, { "p": [0.9, 0.1], "i": [0.8, 0], "o": [0.9, 0.1] }, { "p": [0.5, 0.9] }] },
                       { "nodes": [{ "p": [0, 0] }] }, 3]);
        let a = da_json(&v);
        assert_eq!((a.len(), a[0].on, a[0].inv, a[0].nodi[0].i), (1, true, true, [0.1, 0.1]));
        assert_eq!(da_json(&in_json(&a)), a);
        assert!(a[0].dentro(0.5, 0.4) && !a[0].dentro(0.1, 0.8));
        assert_eq!((misura(1920, 1080), misura(800, 600), misura(1080, 1920)), ((2048, 1152), (1024, 768), (1152, 2048)));
    }

    /// quanto costa rifarla mentre si trascina: cargo test --release -p gaia-link tempi_maschere -- --ignored --nocapture
    #[test]
    #[ignore]
    fn tempi_maschere() {
        for fe in [0.0, 0.3, 2.0, 10.0] {
            let ms: Vec<_> = (0..4).map(|k| m(k < 2, fe, ovale(0.2 + 0.2 * k as f64, 0.5, 0.2, 0.3))).collect();
            let t = std::time::Instant::now();
            disegna(&ms, 2048, 1152);
            println!("sfumatura {fe}: 4 maschere {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
        }
    }
}
