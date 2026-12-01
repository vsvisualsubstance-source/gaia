//! Geometria del mapping di un'uscita, uguale alla Regia web (plancia/regia/index.html: homog,
//! inv3, evalOff, handles, moveHandle, setMeshN) e al motore (video-engine/src/mapping.rs):
//! quattro angoli (omografia) piu' una griglia n x n di spostamenti interpolata con Catmull-Rom.
//! Coordinate dell'uscita 0..1 (0,0 in alto a sinistra).

use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    /// "corners" (corner pin) o "mesh"
    pub mesh: bool,
    pub corners: [[f64; 2]; 4],
    pub n: usize,
    pub off: Vec<[f64; 2]>,
    /// griglia e punti disegnati sull'uscita vera (tasto G)
    pub show: bool,
}

impl Default for Map {
    fn default() -> Self {
        Map { mesh: false, corners: DEF_CORNERS, n: 4, off: vec![[0.0, 0.0]; 16], show: false }
    }
}

pub const DEF_CORNERS: [[f64; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

impl Map {
    /// dal JSON della Regia (fixMap): valori mancanti o sbagliati -> quelli di default
    pub fn from_json(v: &Value) -> Self {
        let mut m = Map::default();
        if let Some(c) = v["corners"].as_array().filter(|c| c.len() == 4) {
            for (k, p) in c.iter().enumerate() {
                if let (Some(x), Some(y)) = (p[0].as_f64(), p[1].as_f64()) {
                    m.corners[k] = [x, y];
                }
            }
        }
        m.n = v["n"].as_f64().map(|n| (n.round() as usize).clamp(2, 8)).unwrap_or(4);
        let off: Vec<[f64; 2]> = v["off"].as_array().map(|a| a.iter().map(|p| [p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0)]).collect()).unwrap_or_default();
        m.off = if off.len() == m.n * m.n { off } else { vec![[0.0, 0.0]; m.n * m.n] };
        m.mesh = v["mode"].as_str() == Some("mesh");
        m.show = v["show"].as_bool().unwrap_or(false);
        m
    }

    /// JSON della Regia: {mode, corners, n, off, show}
    pub fn to_json(&self) -> Value {
        let r = |x: f64| (x * 1e5).round() / 1e5;
        json!({
            "mode": if self.mesh { "mesh" } else { "corners" },
            "corners": self.corners.iter().map(|c| [r(c[0]), r(c[1])]).collect::<Vec<_>>(),
            "n": self.n,
            "off": self.off.iter().map(|c| [r(c[0]), r(c[1])]).collect::<Vec<_>>(),
            "show": self.show,
        })
    }

    fn has_off(&self) -> bool {
        self.off.iter().any(|p| p[0] != 0.0 || p[1] != 0.0)
    }

    pub fn eval_off(&self, u: f64, v: f64) -> [f64; 2] {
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

    /// punto (u, v) della sorgente -> dove cade sull'uscita (warpPt)
    pub fn warp(&self, h: &[f64; 9], u: f64, v: f64) -> [f64; 2] {
        let d = if self.has_off() { self.eval_off(u, v) } else { [0.0, 0.0] };
        apply_h(h, u + d[0], v + d[1])
    }

    /// punti da regolare, in coordinate dell'uscita: i quattro angoli nel corner pin, la griglia n x n nella mesh
    pub fn handles(&self) -> Vec<[f64; 2]> {
        if !self.mesh {
            return self.corners.to_vec();
        }
        let h = homog(&self.corners);
        let n = self.n;
        let mut out = Vec::with_capacity(n * n);
        for j in 0..n {
            for i in 0..n {
                let d = self.off[j * n + i];
                out.push(apply_h(&h, i as f64 / (n - 1) as f64 + d[0], j as f64 / (n - 1) as f64 + d[1]));
            }
        }
        out
    }

    /// sposta il punto `k` in (x, y) dell'uscita (moveHandle)
    pub fn move_handle(&mut self, k: usize, x: f64, y: f64) {
        if !self.mesh {
            if k < 4 {
                self.corners[k] = [x, y];
            }
            return;
        }
        let n = self.n;
        if k >= n * n {
            return;
        }
        let [s, t] = apply_h(&inv3(&homog(&self.corners)), x, y);
        self.off[k] = [s - (k % n) as f64 / (n - 1) as f64, t - (k / n) as f64 / (n - 1) as f64];
    }

    /// cambia i punti della griglia tenendo la deformazione (setMeshN)
    pub fn set_n(&mut self, n: usize) {
        let n = n.clamp(2, 8);
        if n == self.n {
            return;
        }
        let old = self.clone();
        let mut nw = Vec::with_capacity(n * n);
        for j in 0..n {
            for i in 0..n {
                nw.push(old.eval_off(i as f64 / (n - 1) as f64, j as f64 / (n - 1) as f64));
            }
        }
        self.n = n;
        self.off = nw;
    }

    pub fn reset_corners(&mut self) {
        self.corners = DEF_CORNERS;
    }

    pub fn reset_mesh(&mut self) {
        self.off = vec![[0.0, 0.0]; self.n * self.n];
    }

    /// punti ruotati di 180 gradi (proiettore capovolto)
    pub fn rotate180(&mut self) {
        let c = self.corners;
        self.corners = [c[2], c[3], c[0], c[1]];
    }
}

fn cr(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * (2.0 * p1 + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// omografia dal quadrato unitario ai quattro angoli (homog della Regia)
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

pub fn inv3(m: &[f64; 9]) -> [f64; 9] {
    let [a, b, c, d, e, f, g, h, i] = *m;
    let (aa, bb, cc) = (e * i - f * h, -(d * i - f * g), d * h - e * g);
    let (dd, ee, ff) = (-(b * i - c * h), a * i - c * g, -(a * h - b * g));
    let (gg, hh, ii) = (b * f - c * e, -(a * f - c * d), a * e - b * d);
    let mut det = a * aa + b * bb + c * cc;
    if det == 0.0 {
        det = 1e-12;
    }
    [aa / det, dd / det, gg / det, bb / det, ee / det, hh / det, cc / det, ff / det, ii / det]
}

pub fn apply_h(h: &[f64; 9], u: f64, v: f64) -> [f64; 2] {
    let w = h[6] * u + h[7] * v + h[8];
    [(h[0] * u + h[1] * v + h[2]) / w, (h[3] * u + h[4] * v + h[5]) / w]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_della_regia_avanti_e_indietro() {
        let v = json!({"mode": "mesh", "corners": [[0.1, 0], [1, 0], [1, 1], [0, 1]], "n": 3, "off": vec![[0.0, 0.0]; 9], "show": true});
        let m = Map::from_json(&v);
        assert!(m.mesh && m.show && m.n == 3 && m.corners[0] == [0.1, 0.0]);
        assert_eq!(Map::from_json(&m.to_json()), m);
        // valori sbagliati: quelli di default
        let d = Map::from_json(&json!({"n": 3, "off": [[1, 1]]}));
        assert_eq!((d.off.len(), d.mesh), (9, false));
    }

    #[test]
    fn spostare_un_punto_della_mesh_e_tornare() {
        let mut m = Map { mesh: true, corners: [[0.1, 0.05], [0.9, 0.0], [1.0, 1.0], [0.0, 0.95]], ..Default::default() };
        let hs = m.handles();
        // il punto 5 (riga 1, colonna 1) va dove lo si mette, gli altri restano
        m.move_handle(5, hs[5][0] + 0.02, hs[5][1] - 0.01);
        let h2 = m.handles();
        assert!((h2[5][0] - hs[5][0] - 0.02).abs() < 1e-9 && (h2[5][1] - hs[5][1] + 0.01).abs() < 1e-9);
        assert_eq!(h2[0], hs[0]);
        // piu' punti nella griglia: la deformazione resta dov'era
        let p = m.warp(&homog(&m.corners), 1.0 / 3.0, 1.0 / 3.0);
        m.set_n(7);
        assert_eq!(m.off.len(), 49);
        let q = m.warp(&homog(&m.corners), 1.0 / 3.0, 1.0 / 3.0);
        assert!((p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3, "{p:?} {q:?}");
        m.reset_mesh();
        assert!(m.off.iter().all(|o| *o == [0.0, 0.0]));
    }

    #[test]
    fn angoli_rotazione_e_reset() {
        let mut m = Map::default();
        m.move_handle(1, 0.8, 0.1);
        assert_eq!(m.handles()[1], [0.8, 0.1]);
        m.rotate180();
        assert_eq!(m.corners[3], [0.8, 0.1]);
        m.reset_corners();
        assert_eq!(m.corners, DEF_CORNERS);
        // omografia e inversa
        let h = homog(&[[0.1, 0.1], [0.9, 0.0], [1.0, 0.9], [0.0, 1.0]]);
        let p = apply_h(&h, 0.3, 0.7);
        let back = apply_h(&inv3(&h), p[0], p[1]);
        assert!((back[0] - 0.3).abs() < 1e-9 && (back[1] - 0.7).abs() < 1e-9);
    }
}
