//! Geometria del mapping di un'uscita, uguale alla Regia web (plancia/regia/index.html: homog,
//! evalOff, getGeo): quattro angoli (omografia) piu' una griglia n x n di spostamenti interpolata
//! con Catmull-Rom. La maglia ha TESS x TESS quadrati; ogni vertice e' [x, y, z, w, u, v] in
//! coordinate clip omogenee (cosi' la prospettiva dell'omografia resta giusta sulla GPU).

use serde_json::Value;

pub const TESS: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub corners: [[f64; 2]; 4],
    pub n: usize,
    pub off: Vec<[f64; 2]>,
}

impl Default for Map {
    fn default() -> Self {
        Self { corners: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], n: 4, off: vec![[0.0, 0.0]; 16] }
    }
}

impl Map {
    /// dal JSON della Regia (fixMap): valori mancanti o sbagliati -> quelli di default
    pub fn from_json(v: &Value) -> Self {
        let mut m = Map::default();
        if let Some(c) = v["corners"].as_array().filter(|c| c.len() == 4) {
            for (k, p) in c.iter().enumerate() {
                if let (Some(x), Some(y)) = (p[0].as_f64(), p[1].as_f64()) { m.corners[k] = [x, y]; }
            }
        }
        m.n = v["n"].as_f64().map(|n| (n.round() as usize).clamp(2, 8)).unwrap_or(4);
        let off: Vec<[f64; 2]> = v["off"].as_array().map(|a| a.iter().map(|p| [p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0)]).collect()).unwrap_or_default();
        m.off = if off.len() == m.n * m.n { off } else { vec![[0.0, 0.0]; m.n * m.n] };
        m
    }

    fn has_off(&self) -> bool { self.off.iter().any(|p| p[0] != 0.0 || p[1] != 0.0) }

    fn eval_off(&self, u: f64, v: f64) -> [f64; 2] {
        let n = self.n as i64;
        let fx = (u * (n - 1) as f64).clamp(0.0, (n - 1) as f64 - 1e-6);
        let fy = (v * (n - 1) as f64).clamp(0.0, (n - 1) as f64 - 1e-6);
        let (i, j) = (fx.floor() as i64, fy.floor() as i64);
        let (tx, ty) = (fx - i as f64, fy - j as f64);
        let p = |a: i64, b: i64, k: usize| self.off[(b.clamp(0, n - 1) * n + a.clamp(0, n - 1)) as usize][k];
        let mut res = [0.0; 2];
        for (k, r) in res.iter_mut().enumerate() {
            let rows: Vec<f64> = (-1..=2).map(|q| cr(p(i - 1, j + q, k), p(i, j + q, k), p(i + 1, j + q, k), p(i + 2, j + q, k), tx)).collect();
            *r = cr(rows[0], rows[1], rows[2], rows[3], ty);
        }
        res
    }

    /// vertici della maglia: [x, y, z, w, u, v] per (TESS+1)^2 punti
    pub fn mesh(&self) -> Vec<f32> {
        let h = homog(&self.corners);
        let off = self.has_off();
        let cw = h[6] * 0.5 + h[7] * 0.5 + h[8];
        let sg = if cw < 0.0 { -1.0 } else { 1.0 };
        let n = TESS + 1;
        let mut out = Vec::with_capacity(n * n * 6);
        for j in 0..n {
            for i in 0..n {
                let (u, v) = (i as f64 / TESS as f64, j as f64 / TESS as f64);
                let d = if off { self.eval_off(u, v) } else { [0.0, 0.0] };
                let (s, t) = (u + d[0], v + d[1]);
                let x = (h[0] * s + h[1] * t + h[2]) * sg;
                let y = (h[3] * s + h[4] * t + h[5]) * sg;
                let w = (h[6] * s + h[7] * t + h[8]) * sg;
                out.extend_from_slice(&[(2.0 * x - w) as f32, (w - 2.0 * y) as f32, 0.0, w as f32, u as f32, v as f32]);
            }
        }
        out
    }
}

impl Map {
    /// punti da regolare, in coordinate dell'uscita 0..1 (handles della Regia): i quattro angoli
    /// nel corner pin, i punti della griglia n x n nella mesh
    pub fn handles(&self, mesh: bool) -> Vec<[f64; 2]> {
        if !mesh { return self.corners.to_vec(); }
        let h = homog(&self.corners);
        let n = self.n;
        let mut out = Vec::with_capacity(n * n);
        for j in 0..n {
            for i in 0..n {
                let d = self.off[j * n + i];
                let (s, t) = (i as f64 / (n - 1) as f64 + d[0], j as f64 / (n - 1) as f64 + d[1]);
                let w = h[6] * s + h[7] * t + h[8];
                out.push([(h[0] * s + h[1] * t + h[2]) / w, (h[3] * s + h[4] * t + h[5]) / w]);
            }
        }
        out
    }
}

/// indici dei triangoli della maglia (uguali per tutte le uscite)
pub fn indices() -> Vec<u16> {
    let n = (TESS + 1) as u16;
    let mut a = Vec::with_capacity(TESS * TESS * 6);
    for j in 0..TESS as u16 {
        for i in 0..TESS as u16 {
            let k = j * n + i;
            a.extend_from_slice(&[k, k + 1, k + n, k + 1, k + n + 1, k + n]);
        }
    }
    a
}

fn cr(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * (2.0 * p1 + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// omografia dal quadrato unitario ai quattro angoli (come homog della Regia)
pub fn homog(c: &[[f64; 2]; 4]) -> [f64; 9] {
    let ([x0, y0], [x1, y1], [x2, y2], [x3, y3]) = (c[0], c[1], c[2], c[3]);
    let (sx, sy) = (x0 - x1 + x2 - x3, y0 - y1 + y2 - y3);
    let (dx1, dx2, dy1, dy2) = (x1 - x2, x3 - x2, y1 - y2, y3 - y2);
    let den = dx1 * dy2 - dx2 * dy1;
    let (mut g, mut h) = (0.0, 0.0);
    if den.abs() > 1e-12 {
        g = (sx * dy2 - dx2 * sy) / den;
        h = (dx1 * sy - sx * dy1) / den;
    }
    [x1 - x0 + g * x1, x3 - x0 + h * x3, x0, y1 - y0 + g * y1, y3 - y0 + h * y3, y0, g, h, 1.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identita_e_angoli() {
        let m = Map::default();
        let v = m.mesh();
        // primo vertice (u,v = 0,0): in alto a sinistra -> clip (-1, 1)
        assert_eq!(&v[0..6], &[-1.0, 1.0, 0.0, 1.0, 0.0, 0.0]);
        // ultimo (1,1): in basso a destra -> clip (1, -1)
        let k = v.len() - 6;
        assert_eq!(&v[k..k + 6], &[1.0, -1.0, 0.0, 1.0, 1.0, 1.0]);
        // un angolo spostato: il punto (1,0) va dove dice l'angolo
        let mut m2 = Map::default();
        m2.corners[1] = [0.8, 0.1];
        let v2 = m2.mesh();
        let i = TESS * 6; // vertice (u=1, v=0)
        let (x, y, w) = (v2[i] / v2[i + 3], v2[i + 1] / v2[i + 3], 1.0);
        assert!((x - (2.0 * 0.8 - w)).abs() < 1e-5 && (y - (w - 2.0 * 0.1)).abs() < 1e-5, "{x} {y}");
        assert_eq!(indices().len(), TESS * TESS * 6);
        // punti da regolare: corner pin = gli angoli; mesh senza spostamenti = griglia regolare
        assert_eq!(m2.handles(false)[1], [0.8, 0.1]);
        let hm = Map::default().handles(true);
        assert_eq!(hm.len(), 16);
        assert!((hm[5][0] - 1.0 / 3.0).abs() < 1e-9 && (hm[5][1] - 1.0 / 3.0).abs() < 1e-9);
    }
}
