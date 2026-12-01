//! Disegno dell'editor del mapping, in software (come renderTo2D + drawOverlay della Regia web):
//! la sorgente (anteprima del motore) deformata dalla maglia del mapping, con ritaglio, bordi
//! sfumati, specchio e luminosita' come sull'uscita vera; sopra la griglia deformata e i punti.

use crate::mapping::{Map, homog};

/// impostazioni di un'uscita che contano per il disegno (percentuali come nella Regia)
pub struct Look {
    pub crop: [f64; 4],    // x, y, w, h  0..1
    pub feather: [f64; 4], // sx, dx, su, giu  0..1
    pub mirror: bool,
    pub bri: f64,
}

/// immagine RGBA (w x h)
pub struct Img<'a> {
    pub w: usize,
    pub h: usize,
    pub px: &'a [u8],
}

/// quadrati della maglia per lato (il motore ne usa 32: qui basta meno, e' un'anteprima)
const T: usize = 24;

fn ramp(x: f64, w: f64) -> f64 {
    if w <= 0.0 { 1.0 } else { (x / w).clamp(0.0, 1.0).powf(1.0 / 2.2) }
}

/// sorgente deformata in `out` (RGBA w x h, gia' allocato): nero dove non arriva niente
pub fn warp(out: &mut [u8], w: usize, h: usize, src: Option<&Img>, map: &Map, look: &Look) {
    for p in out.chunks_exact_mut(4) {
        p.copy_from_slice(&[0, 0, 0, 255]);
    }
    let hm = homog(&map.corners);
    let n = T + 1;
    // vertici della maglia in pixel dell'uscita, con (u, v) della sorgente
    let mut vx = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            let (u, v) = (i as f64 / T as f64, j as f64 / T as f64);
            let p = map.warp(&hm, u, v);
            vx.push((p[0] * w as f64, p[1] * h as f64, u, v));
        }
    }
    let shade = |u: f64, v: f64| -> [u8; 3] {
        let a = ramp(u, look.feather[0]) * ramp(1.0 - u, look.feather[1]) * ramp(v, look.feather[2]) * ramp(1.0 - v, look.feather[3]) * look.bri;
        let uu = if look.mirror { 1.0 - u } else { u };
        let (sx, sy) = (look.crop[0] + uu * look.crop[2], look.crop[1] + v * look.crop[3]);
        let c = match src {
            Some(s) if s.w > 0 && s.h > 0 => {
                let x = ((sx.clamp(0.0, 1.0) * s.w as f64) as usize).min(s.w - 1);
                let y = ((sy.clamp(0.0, 1.0) * s.h as f64) as usize).min(s.h - 1);
                let k = (y * s.w + x) * 4;
                [s.px[k] as f64, s.px[k + 1] as f64, s.px[k + 2] as f64]
            }
            // senza anteprima: una scacchiera, cosi' si vede la deformazione
            _ => {
                let ch = ((u * 16.0) as i64 + (v * 9.0) as i64) % 2 == 0;
                if ch { [70.0, 74.0, 82.0] } else { [40.0, 43.0, 50.0] }
            }
        };
        [(c[0] * a).min(255.0) as u8, (c[1] * a).min(255.0) as u8, (c[2] * a).min(255.0) as u8]
    };
    let mut tri = |a: (f64, f64, f64, f64), b: (f64, f64, f64, f64), c: (f64, f64, f64, f64)| {
        let (x0, x1) = (a.0.min(b.0).min(c.0).floor().max(0.0) as i64, a.0.max(b.0).max(c.0).ceil().min(w as f64 - 1.0) as i64);
        let (y0, y1) = (a.1.min(b.1).min(c.1).floor().max(0.0) as i64, a.1.max(b.1).max(c.1).ceil().min(h as f64 - 1.0) as i64);
        let den = (b.1 - c.1) * (a.0 - c.0) + (c.0 - b.0) * (a.1 - c.1);
        if den.abs() < 1e-9 {
            return;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let l1 = ((b.1 - c.1) * (px - c.0) + (c.0 - b.0) * (py - c.1)) / den;
                let l2 = ((c.1 - a.1) * (px - c.0) + (a.0 - c.0) * (py - c.1)) / den;
                let l3 = 1.0 - l1 - l2;
                if l1 < -1e-6 || l2 < -1e-6 || l3 < -1e-6 {
                    continue;
                }
                let (u, v) = (l1 * a.2 + l2 * b.2 + l3 * c.2, l1 * a.3 + l2 * b.3 + l3 * c.3);
                let k = (y as usize * w + x as usize) * 4;
                let col = shade(u, v);
                out[k..k + 3].copy_from_slice(&col);
            }
        }
    };
    for j in 0..T {
        for i in 0..T {
            let k = j * n + i;
            tri(vx[k], vx[k + 1], vx[k + n]);
            tri(vx[k + 1], vx[k + n + 1], vx[k + n]);
        }
    }
}

fn blend(out: &mut [u8], w: usize, h: usize, x: i64, y: i64, c: [u8; 3], a: f32) {
    if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
        return;
    }
    let k = (y as usize * w + x as usize) * 4;
    for i in 0..3 {
        out[k + i] = (out[k + i] as f32 * (1.0 - a) + c[i] as f32 * a) as u8;
    }
}

fn line(out: &mut [u8], w: usize, h: usize, p: [f64; 2], q: [f64; 2], c: [u8; 3], a: f32) {
    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i64;
    for s in 0..=steps {
        let t = s as f64 / steps as f64;
        blend(out, w, h, (p[0] + dx * t) as i64, (p[1] + dy * t) as i64, c, a);
    }
}

fn disc(out: &mut [u8], w: usize, h: usize, cx: f64, cy: f64, r: f64, fill: [u8; 3], fa: f32, ring: [u8; 3]) {
    let ri = r.ceil() as i64 + 2;
    for y in -ri..=ri {
        for x in -ri..=ri {
            let d = ((x * x + y * y) as f64).sqrt();
            let (px, py) = (cx as i64 + x, cy as i64 + y);
            if d <= r - 1.5 {
                blend(out, w, h, px, py, fill, fa);
            } else if d <= r + 0.5 {
                blend(out, w, h, px, py, ring, 1.0);
            }
        }
    }
}

pub const ORANGE: [u8; 3] = [255, 176, 32];

/// griglia deformata (8 x 8 linee) e punti da regolare, il selezionato piu' grande e pieno
pub fn overlay(out: &mut [u8], w: usize, h: usize, map: &Map, sel: usize) {
    let hm = homog(&map.corners);
    let (l, sx) = (8, 32);
    let pt = |u: f64, v: f64| {
        let p = map.warp(&hm, u, v);
        [p[0] * w as f64, p[1] * h as f64]
    };
    for a in 0..=l {
        let fa = a as f64 / l as f64;
        for s in 0..sx {
            let (s0, s1) = (s as f64 / sx as f64, (s + 1) as f64 / sx as f64);
            line(out, w, h, pt(fa, s0), pt(fa, s1), ORANGE, 0.75);
            line(out, w, h, pt(s0, fa), pt(s1, fa), ORANGE, 0.75);
        }
    }
    let r = (w.min(h) as f64 / 90.0).clamp(5.0, 9.0);
    for (k, p) in map.handles().iter().enumerate() {
        let on = k == sel;
        disc(out, w, h, p[0] * w as f64, p[1] * h as f64, if on { r * 1.4 } else { r }, if on { ORANGE } else { [0, 0, 0] }, if on { 1.0 } else { 0.6 }, ORANGE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look { crop: [0.0, 0.0, 1.0, 1.0], feather: [0.0; 4], mirror: false, bri: 1.0 }
    }

    #[test]
    fn mapping_neutro_copia_la_sorgente() {
        // sorgente 2x1: rosso a sinistra, verde a destra
        let s = [255, 0, 0, 255, 0, 255, 0, 255];
        let src = Img { w: 2, h: 1, px: &s };
        let (w, h) = (40, 20);
        let mut out = vec![0u8; w * h * 4];
        warp(&mut out, w, h, Some(&src), &Map::default(), &look());
        let at = |x: usize, y: usize| [out[(y * w + x) * 4], out[(y * w + x) * 4 + 1], out[(y * w + x) * 4 + 2]];
        assert_eq!(at(5, 10), [255, 0, 0]);
        assert_eq!(at(35, 10), [0, 255, 0]);
        // specchiata: si invertono
        let mut out2 = vec![0u8; w * h * 4];
        warp(&mut out2, w, h, Some(&src), &Map::default(), &Look { mirror: true, ..look() });
        assert_eq!([out2[(10 * w + 5) * 4], out2[(10 * w + 5) * 4 + 1]], [0, 255]);
    }

    #[test]
    fn angolo_spostato_lascia_nero_fuori() {
        let s = [200u8, 200, 200, 255];
        let src = Img { w: 1, h: 1, px: &s };
        let (w, h) = (40, 40);
        let mut m = Map::default();
        m.corners[0] = [0.3, 0.3]; // l'angolo in alto a sinistra rientra (il quadrilatero resta convesso)
        let mut out = vec![0u8; w * h * 4];
        warp(&mut out, w, h, Some(&src), &m, &look());
        assert_eq!(out[(2 * w + 2) * 4], 0, "in alto a sinistra resta nero");
        assert_eq!(out[(37 * w + 37) * 4], 200, "in basso a destra c'e' l'immagine");
        // bordo sfumato a sinistra: piu' scuro vicino al bordo
        let mut o3 = vec![0u8; w * h * 4];
        warp(&mut o3, w, h, Some(&src), &Map::default(), &Look { feather: [0.5, 0.0, 0.0, 0.0], ..look() });
        assert!(o3[(20 * w + 1) * 4] < o3[(20 * w + 30) * 4]);
        // griglia e punti: disegnati sopra
        overlay(&mut o3, w, h, &Map::default(), 0);
        assert_eq!([o3[0], o3[1], o3[2]], ORANGE);
    }
}
