//! Rilevamento e aggancio del Tessuto Blob (28/12/2026): dalla pagina `tes_blob` della Regia web v56, con gli stessi
//! passaggi sugli stessi numeri (test `come_la_pagina`). Lavora su un'immagine piccola in scala di grigi, nel thread
//! del canale: sfocatura, soglia adattiva o differenza dallo sfondo, pulizia, macchie collegate, numeri che restano.

/// cursori che servono a vedere
#[derive(Clone, Copy, Debug)]
pub struct Regole {
    pub moto: bool, pub blur: f64, pub blk: f64, pub adc: f64, pub chiare: bool, pub morph: f64, pub msens: f64, pub mmem: f64, pub amin: f64, pub amax: f64, pub maxb: usize,
    pub aggancio: f64, pub miss: u32, pub minage: u32, pub smooth: f64,
}
/// macchia seguita: posto, misura e area in frazioni del quadro (y verso il basso), eta', velocita' al secondo
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Traccia { pub id: u32, pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub a: f64, pub age: u32, pub miss: u32, pub v: f64 }

#[derive(Clone, Debug)]
pub struct Vista {
    pub tr: Vec<Traccia>,
    /// prossimo numero, quanti nuovi in tutto, massimo insieme, ultimi 180 conteggi
    pub next: u32, pub nuovi: u32, pub picco: usize, pub sto: Vec<u16>,
}
impl Default for Vista { fn default() -> Self { Self { tr: vec![], next: 1, nuovi: 0, picco: 0, sto: vec![] } } }

#[derive(Default)]
pub struct Occhio { w: usize, h: usize, gr: Vec<u8>, tmp: Vec<u8>, ii: Vec<u32>, pub msk: Vec<u8>, lab: Vec<u32>, par: Vec<u32>, sfondo: Vec<f32>, pub vista: Vista }

/// media su 2r+1 caselle; ai bordi si ripete l'ultima
fn media(s: &[u8], d: &mut [u8], n: usize, o: usize, passo: usize, r: usize) {
    let k = 2 * r as u32 + 1;
    let g = |i: isize| s[o + i.clamp(0, n as isize - 1) as usize * passo] as u32;
    let r = r as isize;
    let mut a: u32 = (-r..=r).map(g).sum();
    for x in 0..n as isize { d[o + x as usize * passo] = (a / k) as u8; a = a + g(x + r + 1) - g(x - r); }
}
/// erosione o dilatazione su una riga: resta 1 se nella finestra sono tutti 1, o se ce n'e' almeno uno
fn morfa(s: &[u8], d: &mut [u8], n: usize, o: usize, passo: usize, r: usize, dil: bool) {
    let (mut a, mut b, mut c) = (0usize, 0usize, 0u32);
    for x in 0..n {
        let (da, fino) = (x.saturating_sub(r), (x + r + 1).min(n));
        while b < fino { c += s[o + b * passo] as u32; b += 1; }
        while a < da { c -= s[o + a * passo] as u32; a += 1; }
        d[o + x * passo] = if dil { c > 0 } else { c as usize == b - a } as u8;
    }
}
fn trova(par: &mut [u32], mut i: u32) -> u32 { while par[i as usize] != i { par[i as usize] = par[par[i as usize] as usize]; i = par[i as usize]; } i }
/// come Math.round per i positivi
fn jr(x: f64) -> usize { (x + 0.5).floor().max(0.0) as usize }

impl Occhio {
    /// ricomincia i numeri, e lo sfondo del movimento
    pub fn azzera(&mut self) { self.vista = Vista::default(); self.sfondo.clear(); }

    fn pulisci(&mut self, r: usize, dil: bool) {
        let (w, h) = (self.w, self.h);
        for y in 0..h { morfa(&self.msk, &mut self.tmp, w, y * w, 1, r, dil); }
        for x in 0..w { morfa(&self.tmp, &mut self.msk, h, x, w, r, dil); }
    }

    /// un'immagine: `gr` ha w x h grigi, riga 0 in alto; `dt` secondi dall'ultima
    pub fn vede(&mut self, gr: &[u8], w: usize, h: usize, q: &Regole, dt: f64) {
        let n = w * h;
        if (self.w, self.h) != (w, h) { *self = Self { w, h, tmp: vec![0; n], ii: vec![0; (w + 1) * (h + 1)], msk: vec![0; n], lab: vec![0; n], vista: std::mem::take(&mut self.vista), ..Default::default() }; }
        self.gr.clear();
        self.gr.extend_from_slice(&gr[..n]);
        let k = h as f64 / 1080.0;
        let r = jr(q.blur * k * if q.moto { 0.25 } else { 0.5 });
        if r > 0 {
            for y in 0..h { media(&self.gr, &mut self.tmp, w, y * w, 1, r); }
            for x in 0..w { media(&self.tmp, &mut self.gr, h, x, w, r); }
        }
        let m = jr(q.morph * k * 0.5);
        if !q.moto {
            // soglia adattiva: ogni punto contro la media del suo riquadro, con l'immagine integrale
            for y in 0..h { let mut a = 0u32; for x in 0..w { a += self.gr[y * w + x] as u32; self.ii[(y + 1) * (w + 1) + x + 1] = self.ii[y * (w + 1) + x + 1] + a; } }
            // lato dispari, come nella pagina
            let hb = ((jr(q.blk * k) | 1) >> 1).max(1);
            for y in 0..h {
                let (y0, y1) = (y.saturating_sub(hb), (y + hb + 1).min(h));
                for x in 0..w {
                    let (x0, x1) = (x.saturating_sub(hb), (x + hb + 1).min(w));
                    let s = (self.ii[y1 * (w + 1) + x1] + self.ii[y0 * (w + 1) + x0]) as i64 - self.ii[y0 * (w + 1) + x1] as i64 - self.ii[y1 * (w + 1) + x0] as i64;
                    let (m, g) = (s as f64 / ((x1 - x0) * (y1 - y0)) as f64, self.gr[y * w + x] as f64);
                    self.msk[y * w + x] = if q.chiare { g > m + q.adc } else { g <= m - q.adc } as u8;
                }
            }
            if m > 0 { self.pulisci(m, false); self.pulisci(m, true); }
        } else {
            // movimento: differenza da uno sfondo che si adatta piano
            if self.sfondo.len() != n { self.sfondo = self.gr.iter().map(|x| *x as f32).collect(); }
            let a = (dt / q.mmem).min(1.0);
            for i in 0..n {
                let (g, b) = (self.gr[i] as f64, self.sfondo[i] as f64);
                self.msk[i] = ((g - b).abs() > q.msens) as u8;
                self.sfondo[i] = (b + (g - b) * a) as f32;
            }
            if m > 0 { self.pulisci(m, false); self.pulisci(m * 2, true); }
        }
        let d = self.macchie(q);
        self.segui(&d, q, dt);
    }

    /// macchie collegate a otto vicini: x, y, larghezza, altezza, area; le piu' grandi per prime
    fn macchie(&mut self, q: &Regole) -> Vec<[f64; 5]> {
        let (w, h) = (self.w, self.h);
        self.par.clear();
        self.par.push(0);
        for y in 0..h { for x in 0..w {
            let i = y * w + x;
            if self.msk[i] == 0 { self.lab[i] = 0; continue; }
            let mut l = 0;
            let v = |c: bool, j: usize| if c { self.lab[i - j] } else { 0 };
            for q in [v(x > 0, 1), v(y > 0 && x > 0, w + 1), v(y > 0, w), v(y > 0 && x < w - 1, w.wrapping_sub(1))] {
                if q == 0 { continue; }
                let rq = trova(&mut self.par, q);
                if l == 0 { l = rq; } else if rq < l { self.par[l as usize] = rq; l = rq; } else { self.par[rq as usize] = l; }
            }
            if l == 0 { l = self.par.len() as u32; self.par.push(l); }
            self.lab[i] = l;
        } }
        // area, somme, riquadro
        let mut s = vec![(0u32, 0f64, 0f64, w, 0usize, h, 0usize); self.par.len()];
        for y in 0..h { for x in 0..w {
            let l = self.lab[y * w + x];
            if l == 0 { continue; }
            let s = &mut s[trova(&mut self.par, l) as usize];
            *s = (s.0 + 1, s.1 + x as f64, s.2 + y as f64, s.3.min(x), s.4.max(x), s.5.min(y), s.6.max(y));
        } }
        let (wf, hf) = (w as f64, h as f64);
        let mut o: Vec<[f64; 5]> = s.iter().filter(|s| s.0 > 0).map(|s| { let a = s.0 as f64; [s.1 / a / wf, s.2 / a / hf, (s.4 - s.3 + 1) as f64 / wf, (s.6 - s.5 + 1) as f64 / hf, a / wf / hf] }).filter(|d| d[4] >= q.amin && d[4] <= q.amax).collect();
        o.sort_by(|a, b| b[4].total_cmp(&a[4]));
        o.truncate(q.maxb);
        o
    }

    /// ogni macchia prende il numero di quella piu' vicina di prima
    fn segui(&mut self, d: &[[f64; 5]], q: &Regole, dt: f64) {
        let v = &mut self.vista;
        let mut cop = Vec::new();
        for (a, t) in v.tr.iter().enumerate() { for (b, d) in d.iter().enumerate() { let z = (t.x - d[0]).hypot(t.y - d[1]); if z <= q.aggancio { cop.push((z, a, b)); } } }
        cop.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut ut, mut ud) = (vec![false; v.tr.len()], vec![false; d.len()]);
        let sm = q.smooth;
        for (_, a, b) in cop {
            if ut[a] || ud[b] { continue; }
            (ut[a], ud[b]) = (true, true);
            let (t, d) = (&mut v.tr[a], &d[b]);
            let (ox, oy) = (t.x, t.y);
            for (x, y) in [&mut t.x, &mut t.y, &mut t.w, &mut t.h].into_iter().zip(d) { *x = *x * sm + y * (1.0 - sm); }
            t.a = d[4];
            t.age += 1;
            t.miss = 0;
            t.v = (t.x - ox).hypot(t.y - oy) / dt.max(1e-3);
        }
        for (t, u) in v.tr.iter_mut().zip(&ut) { if !u { t.miss += 1; } }
        v.tr.retain(|t| t.miss == 0 || t.miss <= q.miss);
        for (d, u) in d.iter().zip(ud) {
            if u { continue; }
            v.tr.push(Traccia { id: v.next, x: d[0], y: d[1], w: d[2], h: d[3], a: d[4], age: 1, miss: 0, v: 0.0 });
            v.next += 1;
            v.nuovi += 1;
        }
        let n = v.tr.iter().filter(|t| t.age >= q.minage).count();
        v.picco = v.picco.max(n);
        v.sto.push(n as u16);
        if v.sto.len() > 180 { v.sto.remove(0); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// la stessa immagine finta di scratch/blob/geo.js
    fn quadro(n: i32, moto: bool) -> Vec<u8> {
        let mut o = vec![0u8; 160 * 90];
        for y in 0..90 { for x in 0..160 {
            let mut v = 60 + (x * 3 + y * 2 + if moto { 0 } else { n }) % 40;
            for k in 0..7 { let (cx, cy, r) = (15 + k * 21 + n * (k % 3 - 1) * 2, 20 + (k * 17) % 50 + n * ((k + 1) % 3 - 1), 3 + k % 4); if (x - cx).pow(2) + (y - cy).pow(2) <= r * r { v += 90 + k * 5; } }
            o[(y * 160 + x) as usize] = v.min(255) as u8;
        } }
        o
    }

    #[test]
    fn come_la_pagina() {
        let attesi: Vec<Value> = serde_json::from_str(include_str!("blob_prova.json")).unwrap();
        for (i, a) in attesi.iter().enumerate() {
            let g = |k: &str| a["p"][k].as_f64().unwrap();
            let q = Regole { moto: g("modo") > 0.0, blur: g("blur"), blk: g("blk"), adc: g("adc"), chiare: g("forme") > 0.0, morph: g("morph"), msens: g("msens"), mmem: g("mmem"), amin: g("amin"), amax: g("amax"), maxb: g("maxb") as usize, aggancio: g("match"), miss: g("miss") as u32, minage: g("minage") as u32, smooth: g("smooth") };
            let mut o = Occhio::default();
            for n in 0..12 { o.vede(&quadro(n, q.moto), 160, 90, &q, 1.0 / 30.0); }
            assert_eq!(o.msk.iter().map(|x| *x as u64).sum::<u64>(), a["mask"].as_u64().unwrap(), "maschera {i}");
            let v = &o.vista;
            assert_eq!((v.next as u64, v.nuovi as u64, v.picco as u64), (a["next"].as_u64().unwrap(), a["nuovi"].as_u64().unwrap(), a["picco"].as_u64().unwrap()), "{i}");
            assert_eq!(v.sto.iter().map(|x| *x as u64).collect::<Vec<_>>(), a["sto"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect::<Vec<_>>());
            let tr = a["tr"].as_array().unwrap();
            assert_eq!(v.tr.len(), tr.len());
            for (t, b) in v.tr.iter().zip(tr) {
                let m = [t.id as f64, t.x, t.y, t.w, t.h, t.a, t.age as f64, t.miss as f64, t.v];
                for (m, b) in m.iter().zip(b.as_array().unwrap()) { assert!((m - b.as_f64().unwrap()).abs() < 1e-6, "{i}: {t:?} {b}"); }
            }
        }
    }

    #[test]
    fn tempi() {
        // il caso piu' pesante: 1280 x 720 con tutto al massimo
        let (w, h) = (1280, 720);
        let gr: Vec<u8> = (0..w * h).map(|i| ((i % w / 9 * 37 + i / w / 7 * 91) % 256) as u8).collect();
        let q = Regole { moto: false, blur: 31.0, blk: 301.0, adc: 0.0, chiare: true, morph: 4.0, msens: 24.0, mmem: 3.0, amin: 0.0, amax: 1.0, maxb: 200, aggancio: 0.3, miss: 8, minage: 2, smooth: 0.5 };
        let mut o = Occhio::default();
        let t = std::time::Instant::now();
        for _ in 0..5 { o.vede(&gr, w, h, &q, 0.033); }
        eprintln!("blob: {} ms a immagine, {} macchie", t.elapsed().as_millis() / 5, o.vista.tr.len());
        assert!(o.vista.tr.len() <= 400);
    }
}
