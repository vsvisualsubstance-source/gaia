//! Testo disegnato dal motore (2/12/2026, Regia nativa): sorgente "text" di un canale, con lo stile
//! della Regia web (defTxt, GEN.text in plancia/regia/index.html): carattere, peso, dimensione in %
//! dell'altezza, interlinea, colore, contorno, allineamento, posizione, sfondo, maiuscolo e le
//! animazioni (pulsa, macchina da scrivere, una riga o una parola alla volta, scorrimento, titoli di
//! coda). Esce un'immagine RGBA con la trasparenza, come quella che la Regia web manda in WebP.
//!
//! Caratteri: quelli della Regia web in fonts/ (convertiti da woff2, licenza OFL), compilati dentro
//! l'eseguibile; Georgia, Helvetica (Arial) e Courier New da Windows. Un carattere che manca: Inter.

use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};
use std::collections::HashMap;

/// stile del testo di un canale (defTxt della Regia web)
#[derive(Clone, Debug, PartialEq)]
pub struct Txt {
    pub t: String,
    pub font: String,
    pub w: u32,
    /// dimensione in % dell'altezza dell'uscita
    pub size: f32,
    pub col: [u8; 3],
    /// contorno in % della dimensione (spessore della linea = 2 volte)
    pub ol: f32,
    pub olc: [u8; 3],
    /// "none", "band" (fascia dietro al testo), "full"
    pub bg: String,
    pub bgc: [u8; 3],
    pub align: String,
    pub valign: String,
    pub lh: f32,
    pub up: bool,
    pub anim: String,
}

impl Default for Txt {
    fn default() -> Self {
        Txt { t: "TESTO".into(), font: "Barlow Condensed".into(), w: 700, size: 12.0, col: [255; 3], ol: 0.0, olc: [0; 3], bg: "none".into(), bgc: [0; 3],
              align: "center".into(), valign: "middle".into(), lh: 1.15, up: false, anim: "none".into() }
    }
}

pub const FONTS: [&str; 10] = ["Barlow Condensed", "Bebas Neue", "Inter", "Space Grotesk", "Playfair Display", "Archivo Black", "JetBrains Mono", "Georgia", "Helvetica", "Courier New"];
pub const ANIMS: [&str; 7] = ["none", "pulse", "type", "lines", "words", "crawl", "roll"];

fn hex(c: [u8; 3]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim_start_matches('#');
    if h.len() != 6 { return None; }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([p(0)?, p(2)?, p(4)?])
}

impl Txt {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({ "t": self.t, "font": self.font, "w": self.w, "size": self.size, "col": hex(self.col), "ol": self.ol, "olc": hex(self.olc),
                            "bg": self.bg, "bgc": hex(self.bgc), "align": self.align, "valign": self.valign, "lh": self.lh, "up": self.up, "anim": self.anim })
    }
    /// solo le chiavi date, nei limiti della Regia web
    pub fn apply(&mut self, v: &serde_json::Value) {
        if let Some(x) = v["t"].as_str() { self.t = x.chars().take(4000).collect(); }
        if let Some(x) = v["font"].as_str() { if FONTS.contains(&x) { self.font = x.into(); } }
        if let Some(x) = v["w"].as_u64() { self.w = if x >= 600 { 700 } else { 400 }; }
        if let Some(x) = v["size"].as_f64() { self.size = (x as f32).clamp(1.5, 40.0); }
        if let Some(x) = v["col"].as_str().and_then(parse_hex) { self.col = x; }
        if let Some(x) = v["ol"].as_f64() { self.ol = (x as f32).clamp(0.0, 20.0); }
        if let Some(x) = v["olc"].as_str().and_then(parse_hex) { self.olc = x; }
        if let Some(x) = v["bg"].as_str() { if ["none", "band", "full"].contains(&x) { self.bg = x.into(); } }
        if let Some(x) = v["bgc"].as_str().and_then(parse_hex) { self.bgc = x; }
        if let Some(x) = v["align"].as_str() { if ["left", "center", "right"].contains(&x) { self.align = x.into(); } }
        if let Some(x) = v["valign"].as_str() { if ["top", "middle", "bottom"].contains(&x) { self.valign = x.into(); } }
        if let Some(x) = v["lh"].as_f64() { self.lh = (x as f32).clamp(0.8, 2.2); }
        if let Some(x) = v["up"].as_bool() { self.up = x; }
        if let Some(x) = v["anim"].as_str() { if ANIMS.contains(&x) { self.anim = x.into(); } }
    }
    pub fn animated(&self) -> bool { self.anim != "none" }
}

pub struct Fonts {
    map: HashMap<(String, u32), FontArc>,
}

impl Fonts {
    pub fn load() -> Fonts {
        let mut map = HashMap::new();
        let mut put = |name: &str, w: u32, bytes: Vec<u8>| {
            if let Ok(f) = FontArc::try_from_vec(bytes) { map.insert((name.to_string(), w), f); }
        };
        macro_rules! emb { ($n:expr, $w:expr, $f:expr) => { put($n, $w, include_bytes!(concat!("../fonts/", $f)).to_vec()) }; }
        emb!("Archivo Black", 400, "ArchivoBlack-400.ttf");
        emb!("Barlow Condensed", 400, "BarlowCondensed-500.ttf"); // come il browser: 400 non c'e', vale il 500
        emb!("Barlow Condensed", 700, "BarlowCondensed-700.ttf");
        emb!("Bebas Neue", 400, "BebasNeue-400.ttf");
        emb!("Inter", 400, "Inter-400.ttf");
        emb!("Inter", 700, "Inter-700.ttf");
        emb!("JetBrains Mono", 400, "JetBrainsMono-400.ttf");
        emb!("JetBrains Mono", 700, "JetBrainsMono-700.ttf");
        emb!("Playfair Display", 400, "PlayfairDisplay-400.ttf");
        emb!("Playfair Display", 700, "PlayfairDisplay-700.ttf");
        emb!("Space Grotesk", 400, "SpaceGrotesk-400.ttf");
        emb!("Space Grotesk", 700, "SpaceGrotesk-700.ttf");
        let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        for (n, w, f) in [("Georgia", 400, "georgia.ttf"), ("Georgia", 700, "georgiab.ttf"), ("Helvetica", 400, "arial.ttf"), ("Helvetica", 700, "arialbd.ttf"),
                          ("Courier New", 400, "cour.ttf"), ("Courier New", 700, "courbd.ttf")] {
            if let Ok(b) = std::fs::read(format!("{win}\\Fonts\\{f}")) { put(n, w, b); }
        }
        Fonts { map }
    }
    /// carattere e peso, o il peso che c'e', o Inter
    pub(crate) fn get(&self, name: &str, w: u32) -> Option<&FontArc> {
        let other = if w >= 600 { 400 } else { 700 };
        self.map.get(&(name.to_string(), w)).or_else(|| self.map.get(&(name.to_string(), other))).or_else(|| self.map.get(&("Inter".to_string(), w)))
    }
}

/// immagine RGBA (non premoltiplicata) dove si compone il testo
struct Img { w: usize, h: usize, px: Vec<u8> }

impl Img {
    /// colore sopra quello che c'e', con copertura a (0..1)
    fn over(&mut self, x: usize, y: usize, c: [u8; 3], a: f32) {
        if a <= 0.0 || x >= self.w || y >= self.h { return; }
        let i = (y * self.w + x) * 4;
        let p = &mut self.px[i..i + 4];
        let da = p[3] as f32 / 255.0;
        let oa = a + da * (1.0 - a);
        if oa <= 0.0 { return; }
        for k in 0..3 { p[k] = ((c[k] as f32 * a + p[k] as f32 * da * (1.0 - a)) / oa).round().clamp(0.0, 255.0) as u8; }
        p[3] = (oa * 255.0).round() as u8;
    }
    fn rect(&mut self, y0: f32, y1: f32, c: [u8; 3], a: f32) {
        let (y0, y1) = (y0.max(0.0) as usize, (y1.max(0.0) as usize).min(self.h));
        for y in y0..y1 { for x in 0..self.w { self.over(x, y, c, a); } }
    }
}

/// maschera di copertura del testo (0..1) con il suo riquadro
struct Mask { w: usize, h: usize, v: Vec<f32>, bb: Option<(usize, usize, usize, usize)> }

impl Mask {
    fn new(w: usize, h: usize) -> Mask { Mask { w, h, v: vec![0.0; w * h], bb: None } }
    fn put(&mut self, x: i32, y: i32, c: f32) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || c <= 0.0 { return; }
        let (x, y) = (x as usize, y as usize);
        let i = y * self.w + x;
        if c > self.v[i] { self.v[i] = c.min(1.0); }
        self.bb = Some(match self.bb { None => (x, y, x, y), Some((a, b, c2, d)) => (a.min(x), b.min(y), c2.max(x), d.max(y)) });
    }
    /// contorno: la maschera allargata di r pixel (massimo su un quadrato, separabile)
    fn dilate(&self, r: usize) -> Mask {
        let mut out = Mask::new(self.w, self.h);
        let Some((x0, y0, x1, y1)) = self.bb else { return out };
        let (x0, y0) = (x0.saturating_sub(r), y0.saturating_sub(r));
        let (x1, y1) = ((x1 + r).min(self.w - 1), (y1 + r).min(self.h - 1));
        let mut tmp = vec![0.0f32; self.w * self.h];
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (a, b) = (x.saturating_sub(r), (x + r).min(self.w - 1));
                let mut m = 0.0f32;
                for k in a..=b { m = m.max(self.v[y * self.w + k]); }
                tmp[y * self.w + x] = m;
            }
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (a, b) = (y.saturating_sub(r), (y + r).min(self.h - 1));
                let mut m = 0.0f32;
                for k in a..=b { m = m.max(tmp[k * self.w + x]); }
                out.v[y * self.w + x] = m;
            }
        }
        out.bb = Some((x0, y0, x1, y1));
        out
    }
}

struct Ctx<'a> { font: &'a FontArc, scale: PxScale }

impl Ctx<'_> {
    fn width(&self, s: &str) -> f32 {
        let f = self.font.as_scaled(self.scale);
        let mut w = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            let g = f.glyph_id(ch);
            if let Some(p) = prev { w += f.kern(p, g); }
            w += f.h_advance(g);
            prev = Some(g);
        }
        w
    }
    /// una riga con l'ancora x (sinistra, centro, destra come textAlign) e il centro verticale y
    fn line(&self, m: &mut Mask, s: &str, x: f32, y: f32, align: &str) {
        let f = self.font.as_scaled(self.scale);
        let w = self.width(s);
        let mut cx = match align { "left" => x, "right" => x - w, _ => x - w / 2.0 };
        // textBaseline "middle": a meta' tra ascendente e discendente
        let base = y + (f.ascent() + f.descent()) / 2.0;
        let mut prev = None;
        for ch in s.chars() {
            let id = f.glyph_id(ch);
            if let Some(p) = prev { cx += f.kern(p, id); }
            let adv = f.h_advance(id);
            if cx + adv >= 0.0 && cx <= m.w as f32 {
                if let Some(og) = self.font.outline_glyph(id.with_scale_and_position(self.scale, point(cx, base))) {
                    let b = og.px_bounds();
                    og.draw(|gx, gy, c| m.put(b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, c));
                }
            }
            cx += adv;
            prev = Some(id);
        }
    }
    fn wrap(&self, s: &str, mw: f32) -> Vec<String> {
        let mut out = Vec::new();
        for para in s.split('\n') {
            let mut line = String::new();
            for w in para.split(' ').filter(|w| !w.is_empty()) {
                let t = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
                if !line.is_empty() && self.width(&t) > mw { out.push(std::mem::replace(&mut line, w.to_string())); } else { line = t; }
            }
            out.push(line);
        }
        out
    }
}

/// testo del canale al tempo t (secondi, per le animazioni), w x h pixel RGBA
pub fn render(fonts: &Fonts, t: &Txt, time: f64, w: u32, h: u32) -> Vec<u8> {
    let (wu, hu) = (w as usize, h as usize);
    let (wf, hf) = (w as f32, h as f32);
    let mut img = Img { w: wu, h: hu, px: vec![0; wu * hu * 4] };
    if t.bg == "full" { img.rect(0.0, hf, t.bgc, 1.0); }
    let mut src = t.t.clone();
    if t.up { src = src.to_uppercase(); }
    let Some(font) = fonts.get(&t.font, t.w) else { return img.px };
    if src.trim().is_empty() { return img.px; }
    let tm = time as f32;
    let fs0 = (t.size / 100.0 * hf).max(4.0);
    let pulse = if t.anim == "pulse" { 1.0 + 0.06 * (tm * 4.0).sin() } else { 1.0 };
    let fs = fs0 * pulse;
    // PxScale e' l'altezza ascendente-discendente; la dimensione del browser e' quella dell'em
    let upem = font.units_per_em().unwrap_or(1000.0);
    let scale = PxScale::from(fs * font.height_unscaled() / upem);
    let cx = Ctx { font, scale };
    let pad = wf.max(hf) * 0.04;
    let mw = wf - 2.0 * pad;
    let lh = fs * t.lh;
    let ax = match t.align.as_str() { "left" => pad, "right" => wf - pad, _ => wf / 2.0 };
    let ytop = |bh: f32| match t.valign.as_str() { "top" => pad, "bottom" => hf - pad - bh, _ => (hf - bh) / 2.0 };
    let mut mask = Mask::new(wu, hu);
    let mut alpha = 1.0f32;
    let mut band: Option<(f32, f32)> = None;
    match t.anim.as_str() {
        "crawl" => {
            let s1 = src.split('\n').filter(|x| !x.trim().is_empty()).collect::<Vec<_>>().join("   •   ");
            let tw = cx.width(&s1);
            let per = tw + wf;
            let x = wf - ((tm * wf * 0.18) % per + per) % per;
            let y0 = ytop(lh);
            band = Some((y0, lh));
            cx.line(&mut mask, &s1, x, y0 + lh / 2.0, "left");
        }
        "roll" => {
            let l = cx.wrap(&src, mw);
            let bh = l.len() as f32 * lh;
            let off = ((tm * hf * 0.08) % (bh + hf) + (bh + hf)) % (bh + hf);
            for (k, ln) in l.iter().enumerate() { cx.line(&mut mask, ln, ax, hf - off + lh * k as f32 + lh / 2.0, &t.align); }
        }
        _ => {
            let l: Vec<String> = match t.anim.as_str() {
                "type" => {
                    let n = src.chars().count();
                    let cyc = n as f32 / 20.0 + 2.5;
                    let vis = (((tm % cyc) * 20.0).floor() as usize).min(n);
                    let full = cx.wrap(&src, mw).len();
                    let mut l = cx.wrap(&src.chars().take(vis).collect::<String>(), mw);
                    // il blocco resta dove sara' a testo intero
                    while l.len() < full { l.push(String::new()); }
                    l
                }
                "lines" => {
                    let ps: Vec<&str> = src.split('\n').filter(|x| !x.trim().is_empty()).collect();
                    if ps.is_empty() { return img.px; }
                    let per = 3.0;
                    let idx = ((tm / per).floor() as usize) % ps.len();
                    let ph = (tm % per) / per;
                    alpha = (ph * 6.0).min((1.0 - ph) * 6.0).min(1.0);
                    cx.wrap(ps[idx], mw)
                }
                "words" => {
                    let ws: Vec<&str> = src.split_whitespace().collect();
                    if ws.is_empty() { return img.px; }
                    vec![ws[((tm * 2.0).floor() as usize) % ws.len()].to_string()]
                }
                _ => cx.wrap(&src, mw),
            };
            let bh = l.len() as f32 * lh;
            let y0 = ytop(bh);
            band = Some((y0, bh));
            for (k, ln) in l.iter().enumerate() { cx.line(&mut mask, ln, ax, y0 + lh * k as f32 + lh / 2.0, &t.align); }
        }
    }
    if let (true, Some((y0, bh))) = (t.bg == "band", band) { img.rect(y0 - fs * 0.3, y0 + bh + fs * 0.3, t.bgc, alpha); }
    if t.ol > 0.0 {
        let r = (fs * t.ol / 100.0).round().max(1.0) as usize;
        let o = mask.dilate(r);
        if let Some((x0, y0, x1, y1)) = o.bb {
            for y in y0..=y1 { for x in x0..=x1 { img.over(x, y, t.olc, o.v[y * wu + x] * alpha); } }
        }
    }
    if let Some((x0, y0, x1, y1)) = mask.bb {
        for y in y0..=y1 { for x in x0..=x1 { img.over(x, y, t.col, mask.v[y * wu + x] * alpha); } }
    }
    img.px
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(px: &[u8], w: usize, x0: usize, x1: usize, y0: usize, y1: usize) -> usize {
        let mut n = 0;
        for y in y0..y1 { for x in x0..x1 { if px[(y * w + x) * 4 + 3] > 128 { n += 1; } } }
        n
    }

    #[test]
    fn testo_al_centro_e_in_basso() {
        let f = Fonts::load();
        let mut t = Txt::default();
        t.t = "CIAO".into();
        let px = render(&f, &t, 0.0, 640, 360);
        // al centro c'e' il testo, gli angoli sono trasparenti
        assert!(cover(&px, 640, 200, 440, 150, 210) > 500);
        assert_eq!(cover(&px, 640, 0, 100, 0, 60), 0);
        // in basso a sinistra, con il contorno nero: c'e' testo vicino al bordo basso
        t.valign = "bottom".into();
        t.align = "left".into();
        t.ol = 6.0;
        let px = render(&f, &t, 0.0, 640, 360);
        assert!(cover(&px, 640, 0, 320, 260, 360) > 300);
        assert_eq!(cover(&px, 640, 0, 640, 0, 150), 0);
    }

    #[test]
    fn stile_nei_limiti() {
        let mut t = Txt::default();
        t.apply(&serde_json::json!({ "size": 99, "font": "Comic", "col": "#ff0000", "anim": "roll", "w": 400 }));
        assert_eq!((t.size, t.font.as_str(), t.col, t.anim.as_str(), t.w), (40.0, "Barlow Condensed", [255, 0, 0], "roll", 400));
        assert_eq!(t.json()["col"], "#ff0000");
        // tutti i caratteri della Regia web si trovano (quelli di Windows se ci sono)
        let f = Fonts::load();
        for n in FONTS { assert!(f.get(n, 700).is_some(), "{n}"); }
        // testo vuoto: tutto trasparente
        t.t = "  ".into();
        assert!(render(&f, &t, 0.0, 64, 36).iter().all(|b| *b == 0));
    }
}
