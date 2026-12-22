//! Generatore Spectra (22/12/2026): l'analisi dell'audio disegnata dal motore, come il generatore
//! "spectra" della Regia v15 (GEN.spectra, SPV, spxUpdate in plancia/regia/index.html).
//!
//! L'audio e' quello della reattivita' (audio_in.rs: motore audio, ingresso, audio delle clip), con
//! spettro e forma d'onda dell'ultima analisi (FFT 2048 come AnalyserNode). Il disegno e' su CPU
//! (tiny-skia, come il canvas 2D della v15) in un thread a parte, 30 volte al secondo, e arriva al
//! canale come le immagini del testo (Kind::Canvas). Le velocita' della v15 sono per frame a 60 Hz:
//! qui, a 30, scorrimento e decadimenti valgono il doppio per frame.
//!
//! Viste: 1 spettrogramma, 2 waterfall, 3 spettro, 4 oscilloscopio, 5 bande nel tempo, 6 barre,
//! 7 radiale, 8 fase (Lissajous), 9 strumenti, 10 livello nel tempo, 11 matrice bande; gA griglia
//! di 4 viste, gB di 6. Parametri (ch.set "spx"): view, pal (0-4), log, gain, speed, labels.

use crate::audio_in::Spec;
use crate::text::Fonts;
use ab_glyph::{Font, PxScale, ScaleFont, point};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point, Rect, SpreadMode, Stroke,
    StrokeDash, Transform,
};

/// lato lungo massimo del disegno (il compositore lo porta alla risoluzione dell'uscita)
const MAX_SIDE: u32 = 1280;
const N_FFT: f32 = 2048.0;

/// parametri di un canale Spectra (defSpx della v15)
#[derive(Clone, Debug, PartialEq)]
pub struct Spx {
    pub view: String,
    pub pal: u8,
    pub log: bool,
    pub gain: f32,
    pub speed: f32,
    pub labels: bool,
}

impl Default for Spx {
    fn default() -> Self {
        Spx { view: "1".into(), pal: 0, log: true, gain: 1.2, speed: 2.0, labels: true }
    }
}

pub const VIEWS: [(&str, &str); 13] = [
    ("1", "Spettrogramma"), ("2", "Waterfall"), ("3", "Spettro"), ("4", "Oscilloscopio"), ("5", "Bande nel tempo"), ("6", "Barre"),
    ("7", "Radiale"), ("8", "Fase (Lissajous)"), ("9", "Strumenti"), ("10", "Livello nel tempo"), ("11", "Matrice bande"),
    ("gA", "Griglia 4 viste"), ("gB", "Griglia 6 viste"),
];

impl Spx {
    pub fn apply(&mut self, v: &Value) {
        if let Some(x) = v["view"].as_str().or(v["view"].as_u64().map(|_| "")) {
            let x = if x.is_empty() { v["view"].to_string() } else { x.to_string() };
            if VIEWS.iter().any(|(k, _)| *k == x) {
                self.view = x;
            }
        }
        if let Some(x) = v["pal"].as_f64().or_else(|| v["pal"].as_str().and_then(|s| s.parse().ok())) {
            self.pal = (x.round() as i64).clamp(0, PAL.len() as i64 - 1) as u8;
        }
        match &v["log"] {
            Value::Bool(b) => self.log = *b,
            Value::String(s) => self.log = s != "false",
            _ => {}
        }
        if let Some(x) = v["gain"].as_f64().or_else(|| v["gain"].as_str().and_then(|s| s.parse().ok())) {
            self.gain = (x as f32).clamp(0.1, 8.0);
        }
        if let Some(x) = v["speed"].as_f64().or_else(|| v["speed"].as_str().and_then(|s| s.parse().ok())) {
            self.speed = (x as f32).clamp(1.0, 8.0);
        }
        if let Some(b) = v["labels"].as_bool() {
            self.labels = b;
        }
    }
    pub fn json(&self) -> Value {
        json!({ "view": self.view, "pal": self.pal, "log": self.log, "gain": self.gain, "speed": self.speed, "labels": self.labels })
    }
}

/// palette della v15 (SPXPAL): punti della scala 0..1
const PAL: [&[(f32, u32)]; 5] = [
    &[(0.0, 0x02060c), (0.35, 0x0b3a6e), (0.7, 0x19a6d9), (1.0, 0xbdeefc)],
    &[(0.0, 0x080402), (0.35, 0x5a1e06), (0.7, 0xe07a12), (1.0, 0xffd99a)],
    &[(0.0, 0x010603), (0.4, 0x0b4a1f), (0.75, 0x2fd06b), (1.0, 0xc8f7d6)],
    &[(0.0, 0x05030a), (0.3, 0x3b0f5e), (0.6, 0xb7356b), (0.85, 0xf6884a), (1.0, 0xfbd9a6)],
    &[(0.0, 0x05030c), (0.2, 0x26107a), (0.4, 0x0f7bd1), (0.6, 0x20c07a), (0.8, 0xe8c22a), (1.0, 0xff6a3d)],
];

fn lut(p: usize) -> [[u8; 3]; 256] {
    let st = PAL[p.min(PAL.len() - 1)];
    let mut l = [[0u8; 3]; 256];
    for (i, o) in l.iter_mut().enumerate() {
        let v = i as f32 / 255.0;
        let mut k = 0;
        while k < st.len() - 2 && v > st[k + 1].0 {
            k += 1;
        }
        let ((a, ca), (b, cb)) = (st[k], st[k + 1]);
        let u = ((v - a) / if b - a == 0.0 { 1.0 } else { b - a }).clamp(0.0, 1.0);
        for j in 0..3 {
            let (x, y) = (((ca >> (16 - 8 * j)) & 255) as f32, ((cb >> (16 - 8 * j)) & 255) as f32);
            o[j] = (x + (y - x) * u) as u8;
        }
    }
    l
}

const BANDS: [(f32, f32); 6] = [(30.0, 120.0), (120.0, 350.0), (350.0, 1000.0), (1000.0, 3000.0), (3000.0, 7000.0), (7000.0, 16000.0)];
const BAND_NAMES: [&str; 6] = ["SUB", "BASSI", "MEDI-BASSI", "MEDI", "ALTI", "ARIA"];

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// analisi di adesso (SPX della v15) e disegni che restano fra un frame e l'altro
pub struct State {
    f: u64,
    db: Vec<f32>,
    wave: Vec<f32>,
    prev: Vec<f32>,
    sr: f32,
    rms: f32,
    pk: f32,
    cent: f32,
    flux: f32,
    bands: [f32; 6],
    bhist: VecDeque<[f32; 6]>,
    lvl: VecDeque<[f32; 3]>,
    wh: VecDeque<Vec<f32>>,
    /// per posto nella griglia: spettrogramma, Lissajous, picchi dello spettro e delle barre
    sg: Vec<Option<Pixmap>>,
    lj: Vec<Option<Pixmap>>,
    ph: Vec<Vec<f32>>,
    bk: Vec<Vec<f32>>,
    have: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            f: 0, db: vec![], wave: vec![], prev: vec![], sr: 48000.0, rms: 0.0, pk: 0.0, cent: 0.0, flux: 0.0, bands: [0.0; 6],
            bhist: VecDeque::new(), lvl: VecDeque::new(), wh: VecDeque::new(),
            sg: (0..6).map(|_| None).collect(), lj: (0..6).map(|_| None).collect(), ph: vec![vec![]; 6], bk: vec![vec![]; 6], have: false,
        }
    }
}

fn spx_n(db: f32) -> f32 {
    ((db + 100.0) / 80.0).clamp(0.0, 1.0)
}

impl State {
    fn bin(&self) -> f32 {
        self.sr / N_FFT
    }
    fn range(&self, f0: f32, f1: f32) -> f32 {
        let d = &self.db;
        if d.is_empty() {
            return 0.0;
        }
        let a = ((f0 / self.bin()).floor() as usize).max(1).min(d.len() - 1);
        let z = ((f1 / self.bin()).ceil() as usize).max(a).min(d.len() - 1);
        spx_n(d[a..=z].iter().copied().fold(-200.0, f32::max))
    }
    fn cols(&self, n: usize, log: bool) -> Vec<f32> {
        let (f0, f1) = (30.0f32, (self.sr / 2.0).min(16000.0));
        (0..n)
            .map(|k| {
                let (u0, u1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                if log { self.range(f0 * (f1 / f0).powf(u0), f0 * (f1 / f0).powf(u1)) } else { self.range(f0 + (f1 - f0) * u0, f0 + (f1 - f0) * u1) }
            })
            .collect()
    }
    fn fx(&self, log: bool, f: f32) -> f32 {
        let (f0, f1) = (30.0f32, (self.sr / 2.0).min(16000.0));
        if log { (f / f0).ln() / (f1 / f0).ln() } else { (f - f0) / (f1 - f0) }
    }

    /// spxUpdate: un frame nuovo di analisi
    fn update(&mut self, s: &Spec, beat: f32) {
        self.have = true;
        self.f += 1;
        self.sr = s.rate;
        self.db.clear();
        self.db.extend_from_slice(&s.db);
        self.wave.clear();
        self.wave.extend_from_slice(&s.wave);
        let n = self.db.len();
        if self.prev.len() != n {
            self.prev = vec![-100.0; n];
        }
        let (mut s2, mut pk) = (0.0f32, 0.0f32);
        for v in &self.wave {
            s2 += v * v;
            pk = pk.max(v.abs());
        }
        self.rms = (s2 / self.wave.len().max(1) as f32).sqrt();
        self.pk = pk;
        let (mut num, mut den, mut fl) = (0.0f32, 0.0f32, 0.0f32);
        let bin = self.bin();
        for i in 1..n {
            let dv = if self.db[i].is_finite() { self.db[i] } else { -200.0 };
            let m = 10f32.powf(dv / 20.0);
            num += m * i as f32 * bin;
            den += m;
            let d = dv - self.prev[i];
            if d > 0.0 {
                fl += d;
            }
            self.prev[i] = dv;
        }
        self.cent = if den > 0.0 { num / den } else { 0.0 };
        self.flux = fl / n.max(1) as f32;
        for (k, (a, b)) in BANDS.iter().enumerate() {
            self.bands[k] = self.range(*a, *b);
        }
        self.bhist.push_back(self.bands);
        if self.bhist.len() > 900 {
            self.bhist.pop_front();
        }
        self.lvl.push_back([self.rms, self.pk, beat]);
        if self.lvl.len() > 900 {
            self.lvl.pop_front();
        }
        self.wh.push_back(self.cols(128, true));
        if self.wh.len() > 64 {
            self.wh.pop_front();
        }
    }
}

/// strumenti di disegno su una tela (pixmap), con la scala delle linee
struct G<'a> {
    pm: &'a mut Pixmap,
    w: f32,
    h: f32,
    /// spessore delle linee: tela rimpicciolita rispetto all'uscita
    k: f32,
    fonts: &'a Fonts,
    lut: [[u8; 3]; 256],
}

#[derive(Clone, Copy)]
enum Base {
    Top,
    Bottom,
    Middle,
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Right,
    Center,
}

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

fn poly(pts: &[(f32, f32)], close: bool) -> Option<Path> {
    let mut b = PathBuilder::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        if i == 0 { b.move_to(*x, *y) } else { b.line_to(*x, *y) }
    }
    if close {
        b.close();
    }
    b.finish()
}

impl G<'_> {
    fn pcol(&self, v: f32, a: f32) -> Color {
        let c = self.lut[(v.clamp(0.0, 1.0) * 255.0).round() as usize];
        rgba(c[0], c[1], c[2], a)
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        if let Some(r) = Rect::from_xywh(x, y, w.max(0.01), h.max(0.01)) {
            self.pm.fill_rect(r, &paint(c), Transform::identity(), None);
        }
    }
    fn fill(&mut self, p: &Option<Path>, c: Color) {
        if let Some(p) = p {
            self.pm.fill_path(p, &paint(c), FillRule::Winding, Transform::identity(), None);
        }
    }
    fn fill_vgrad(&mut self, p: &Option<Path>, y0: f32, c0: Color, y1: f32, c1: Color) {
        let Some(p) = p else { return };
        let Some(sh) = LinearGradient::new(Point::from_xy(0.0, y0), Point::from_xy(0.0, y1), vec![GradientStop::new(0.0, c0), GradientStop::new(1.0, c1)], SpreadMode::Pad, Transform::identity())
        else {
            return self.fill(&Some(p.clone()), c0);
        };
        let mut pa = Paint::default();
        pa.shader = sh;
        pa.anti_alias = true;
        self.pm.fill_path(p, &pa, FillRule::Winding, Transform::identity(), None);
    }
    fn stroke(&mut self, p: &Option<Path>, c: Color, w: f32, dash: Option<[f32; 2]>) {
        let Some(p) = p else { return };
        let st = Stroke {
            width: (w * self.k).max(0.5),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            dash: dash.and_then(|d| StrokeDash::new(vec![d[0] * self.k, d[1] * self.k], 0.0)),
            ..Default::default()
        };
        self.pm.stroke_path(p, &paint(c), &st, Transform::identity(), None);
    }
    /// testo in JetBrains Mono (il carattere della v15)
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32, weight: u32, c: Color, al: Align, base: Base) {
        let Some(font) = self.fonts.get("JetBrains Mono", weight) else { return };
        // glifi che JetBrains Mono non ha (∞, ●): da Inter, come il ripiego del browser
        let alt = self.fonts.get("Inter", weight).unwrap_or(font);
        let sc = PxScale::from(size.max(1.0));
        let sf = font.as_scaled(sc);
        let pick = |ch: char| if font.glyph_id(ch).0 == 0 && alt.glyph_id(ch).0 != 0 { alt } else { font };
        let width: f32 = s.chars().map(|ch| { let f = pick(ch).as_scaled(sc); f.h_advance(f.glyph_id(ch)) }).sum();
        let mut px = match al {
            Align::Left => x,
            Align::Right => x - width,
            Align::Center => x - width / 2.0,
        };
        let by = match base {
            Base::Top => y + sf.ascent(),
            Base::Bottom => y + sf.descent(),
            Base::Middle => y + (sf.ascent() + sf.descent()) / 2.0,
        };
        let (cr, cg, cb, ca) = (c.red(), c.green(), c.blue(), c.alpha());
        let (pw, ph) = (self.pm.width() as i32, self.pm.height() as i32);
        let data = self.pm.data_mut();
        for ch in s.chars() {
            let f = pick(ch);
            let fs = f.as_scaled(sc);
            let id = fs.glyph_id(ch);
            let g = id.with_scale_and_position(sc, point(px, by));
            px += fs.h_advance(id);
            let Some(o) = f.outline_glyph(g) else { continue };
            let b = o.px_bounds();
            o.draw(|gx, gy, cov| {
                let (xx, yy) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if xx < 0 || yy < 0 || xx >= pw || yy >= ph {
                    return;
                }
                let a = (cov * ca).clamp(0.0, 1.0);
                let i = (yy * pw + xx) as usize * 4;
                for (j, v) in [cr, cg, cb].iter().enumerate() {
                    data[i + j] = (v * a * 255.0 + data[i + j] as f32 * (1.0 - a)).round() as u8;
                }
                data[i + 3] = (a * 255.0 + data[i + 3] as f32 * (1.0 - a)).round() as u8;
            });
        }
    }
    fn grid(&mut self) {
        let c = rgba(124, 133, 146, 0.16);
        let mut b = PathBuilder::new();
        for k in 1..10 {
            let x = (self.w * k as f32 / 10.0).round() + 0.5;
            b.move_to(x, 0.0);
            b.line_to(x, self.h);
        }
        for k in 1..6 {
            let y = (self.h * k as f32 / 6.0).round() + 0.5;
            b.move_to(0.0, y);
            b.line_to(self.w, y);
        }
        self.stroke(&b.finish(), c, 1.0, None);
    }
    fn hz_labels(&mut self, st: &State, log: bool, vert: bool) {
        let fs = (9.0 * self.k).max(self.w.min(self.h) * 0.028);
        let c = rgba(160, 170, 184, 0.55);
        for (f, l) in [(50.0, "50"), (100.0, "100"), (250.0, "250"), (500.0, "500"), (1000.0, "1k"), (2000.0, "2k"), (5000.0, "5k"), (10000.0, "10k")] {
            let u = st.fx(log, f);
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            if vert {
                let y = self.h - u * self.h;
                self.text(l, 4.0 * self.k, y - 2.0 * self.k, fs, 500, c, Align::Left, Base::Bottom);
                self.rect(0.0, y, 6.0 * self.k, self.k.max(1.0), c);
            } else {
                let x = u * self.w;
                self.text(l, x + 3.0 * self.k, self.h - 3.0 * self.k, fs, 500, c, Align::Left, Base::Bottom);
                self.rect(x, self.h - 6.0 * self.k, self.k.max(1.0), 6.0 * self.k, c);
            }
        }
    }
    fn frame(&mut self, name: &str) {
        let r = PathBuilder::from_rect(Rect::from_xywh(0.5, 0.5, self.w - 1.0, self.h - 1.0).unwrap_or(Rect::from_xywh(0.0, 0.0, 1.0, 1.0).unwrap()));
        self.stroke(&Some(r), rgba(124, 133, 146, 0.25), 1.0, None);
        let fs = (9.0 * self.k).max(self.w.min(self.h) * 0.032);
        self.text(name, 8.0 * self.k, 6.0 * self.k, fs, 600, rgba(170, 180, 194, 0.6), Align::Left, Base::Top);
    }
}

fn dbfs(v: f32) -> String {
    if v > 1e-5 { format!("{:.1}", 20.0 * v.log10()) } else { "-∞".into() }
}

/// una vista nella tela `g` (posto `k` nella griglia)
fn view(g: &mut G, st: &mut State, o: &Spx, v: &str, k: usize) {
    let (w, h) = (g.w, g.h);
    let gain = o.gain;
    match v {
        "1" => {
            // spettrogramma: 480x256 che scorre a sinistra, una colonna nuova per frame
            let col = st.cols(256, o.log);
            let sg = st.sg[k].get_or_insert_with(|| {
                let mut p = Pixmap::new(480, 256).unwrap();
                p.fill(Color::from_rgba8(3, 5, 10, 255));
                p
            });
            let sp = ((o.speed.round() as usize).clamp(1, 8) * 2).min(480);
            let lut = g.lut;
            let d = sg.data_mut();
            for y in 0..256 {
                let row = &mut d[y * 480 * 4..(y + 1) * 480 * 4];
                row.copy_within(sp * 4.., 0);
                let c = lut[((col[255 - y] * gain).clamp(0.0, 1.0) * 255.0).round() as usize];
                for x in 480 - sp..480 {
                    row[x * 4..x * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
            let pp = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
            g.pm.draw_pixmap(0, 0, sg.as_ref(), &pp, Transform::from_scale(w / 480.0, h / 256.0), None);
            if o.labels {
                g.hz_labels(st, o.log, true);
            }
        }
        "2" => {
            let n = st.wh.len();
            for (j, a) in st.wh.iter().enumerate() {
                let z = (n - 1 - j) as f32;
                let dd = n as f32;
                let (base, x0, span, amp) = (h * 0.9 - z * (h * 0.55 / dd), w * 0.06 + z * (w * 0.18 / dd), w * 0.76, h * 0.42);
                let mut pts = vec![(x0, base)];
                for (i, v) in a.iter().enumerate() {
                    pts.push((x0 + i as f32 / (a.len() - 1) as f32 * span, base - (v * gain).clamp(0.0, 1.0) * amp));
                }
                pts.push((x0 + span, base));
                let p = poly(&pts, true);
                g.fill(&p, rgba(3, 5, 10, 0.92));
                let fr = 1.0 - z / dd;
                let c = g.pcol(0.35 + 0.6 * fr, 0.25 + 0.75 * fr);
                g.stroke(&p, c, if z == 0.0 { 2.0 } else { 1.0 }, None);
            }
        }
        "3" => {
            g.grid();
            let n = ((w / 3.0 / g.k).floor() as usize).max(64);
            let c = st.cols(n, o.log);
            if st.ph[k].len() != n {
                st.ph[k] = vec![0.0; n];
            }
            let y = |v: f32| h * 0.94 - (v * gain).clamp(0.0, 1.0) * h * 0.86;
            let xs = |i: usize| i as f32 / (n - 1) as f32 * w;
            let mut pts = vec![(0.0, h)];
            for i in 0..n {
                pts.push((xs(i), y(c[i])));
                st.ph[k][i] = c[i].max(st.ph[k][i] - 0.012);
            }
            pts.push((w, h));
            let (c0, c1) = (g.pcol(0.85, 0.55), g.pcol(0.2, 0.05));
            g.fill_vgrad(&poly(&pts, true), h * 0.08, c0, h, c1);
            let line: Vec<(f32, f32)> = (0..n).map(|i| (xs(i), y(c[i]))).collect();
            let cl = g.pcol(0.95, 1.0);
            g.stroke(&poly(&line, false), cl, 1.6, None);
            let pk: Vec<(f32, f32)> = (0..n).map(|i| (xs(i), y(st.ph[k][i]))).collect();
            let cp = g.pcol(0.6, 0.6);
            g.stroke(&poly(&pk, false), cp, 1.0, Some([3.0, 4.0]));
            if o.labels {
                g.hz_labels(st, o.log, false);
            }
        }
        "4" => {
            g.grid();
            let s = &st.wave;
            let nn = 1024.min(s.len() >> 1);
            if nn > 1 {
                let mut t0 = 0;
                for i in 1..s.len() - nn {
                    if s[i - 1] < 0.0 && s[i] >= 0.0 {
                        t0 = i;
                        break;
                    }
                }
                let pts: Vec<(f32, f32)> = (0..nn).map(|i| (i as f32 / (nn - 1) as f32 * w, h / 2.0 - (s[t0 + i] * gain * 2.2).clamp(-1.0, 1.0) * h * 0.44)).collect();
                let p = poly(&pts, false);
                let (a, b) = (g.pcol(0.7, 0.18), g.pcol(0.95, 1.0));
                g.stroke(&p, a, 6.0, None);
                g.stroke(&p, b, 1.5, None);
            }
            g.rect(0.0, h / 2.0, w, g.k.max(1.0), rgba(124, 133, 146, 0.35));
        }
        "5" => {
            let b = &st.bhist;
            let n = b.len().min((w / 2.0 / g.k).floor() as usize);
            let rh = h / 6.0;
            let fs = (9.0 * g.k).max(rh * 0.2);
            let step = w / (n.max(2) - 1) as f32;
            for bb in 0..6 {
                let y0 = bb as f32 * rh;
                g.rect(0.0, y0 + rh - 1.0, w, g.k.max(1.0), rgba(124, 133, 146, 0.12));
                if n > 0 {
                    let mut pts = vec![(w, y0 + rh)];
                    for i in 0..n {
                        let v = (b[b.len() - 1 - i][bb] * gain).clamp(0.0, 1.0);
                        pts.push((w - i as f32 * step, y0 + rh - 2.0 - v * (rh - 6.0)));
                    }
                    pts.push((w - (n - 1) as f32 * step, y0 + rh));
                    let p = poly(&pts, true);
                    let (cf, cs) = (g.pcol(0.3 + bb as f32 * 0.11, 0.45), g.pcol(0.55 + bb as f32 * 0.08, 1.0));
                    g.fill(&p, cf);
                    g.stroke(&p, cs, 1.2, None);
                }
                if o.labels {
                    let l = format!("{} {}–{} Hz", BAND_NAMES[bb], BANDS[bb].0, BANDS[bb].1);
                    g.text(&l, w - 8.0 * g.k, y0 + 4.0 * g.k, fs, 600, rgba(170, 180, 194, 0.65), Align::Right, Base::Top);
                }
            }
        }
        "6" => {
            let n = 48;
            let c = st.cols(n, o.log);
            let gap = (w / n as f32 * 0.18).max(1.0);
            let bw = w / n as f32 - gap;
            if st.bk[k].len() != n {
                st.bk[k] = vec![0.0; n];
            }
            for (i, ci) in c.iter().enumerate() {
                let v = (ci * gain).clamp(0.0, 1.0);
                let x = i as f32 * (bw + gap) + gap / 2.0;
                let bh = v * h * 0.9;
                st.bk[k][i] = v.max(st.bk[k][i] - 0.016);
                let r = Rect::from_xywh(x, h - bh, bw, bh.max(0.01)).map(PathBuilder::from_rect);
                let (c0, c1) = (g.pcol(0.25, 1.0), g.pcol(0.35 + 0.6 * v, 1.0));
                g.fill_vgrad(&r, h, c0, h - bh, c1);
                let cp = g.pcol(0.95, 1.0);
                g.rect(x, h - st.bk[k][i] * h * 0.9 - 2.0 * g.k, bw, 2.0 * g.k, cp);
            }
            if o.labels {
                g.hz_labels(st, o.log, false);
            }
        }
        "7" => {
            let (cx, cy) = (w / 2.0, h / 2.0);
            let r = w.min(h) * 0.46;
            let r0 = r * 0.28;
            let hh = &st.wh;
            for j in hh.len().saturating_sub(12)..hh.len() {
                let a = &hh[j];
                let age = (hh.len() - 1 - j) as f32;
                let fr = 1.0 - age / 12.0;
                let pts: Vec<(f32, f32)> = (0..=256)
                    .map(|i| {
                        let ii = if i <= 128 { i } else { 256 - i };
                        let v = (a[ii.min(127)] * gain).clamp(0.0, 1.0);
                        let ang = i as f32 / 256.0 * TAU - PI / 2.0;
                        let rr = r0 + age * r * 0.03 + v * (r - r0) * 0.9;
                        (cx + ang.cos() * rr, cy + ang.sin() * rr)
                    })
                    .collect();
                let c = g.pcol(0.3 + 0.65 * fr, 0.15 + 0.85 * fr * fr);
                g.stroke(&poly(&pts, true), c, if age > 0.0 { 1.0 } else { 2.0 }, None);
            }
            let c = g.pcol(0.45, 0.35);
            g.fill(&PathBuilder::from_circle(cx, cy, (r0 * (0.6 + st.rms * 2.0)).max(0.5)), c);
        }
        "8" => {
            let lj = st.lj[k].get_or_insert_with(|| {
                let mut p = Pixmap::new(512, 512).unwrap();
                p.fill(Color::from_rgba8(3, 5, 10, 255));
                p
            });
            // la scia della v15 (0,22 a 60 Hz) a 30 frame al secondo
            lj.fill_rect(Rect::from_xywh(0.0, 0.0, 512.0, 512.0).unwrap(), &paint(rgba(3, 5, 10, 0.39)), Transform::identity(), None);
            let s = &st.wave;
            let d = ((st.sr / 1000.0 * 1.5).round() as usize).max(1);
            let nn = 1500.min(s.len().saturating_sub(d));
            if nn > 1 {
                let pts: Vec<(f32, f32)> = (0..nn).map(|i| (256.0 + (s[i] * gain * 2.4).clamp(-1.0, 1.0) * 240.0, 256.0 - (s[i + d] * gain * 2.4).clamp(-1.0, 1.0) * 240.0)).collect();
                let c = g.pcol(0.85, 0.55);
                let st2 = Stroke { width: 1.2, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
                if let Some(p) = poly(&pts, false) {
                    lj.stroke_path(&p, &paint(c), &st2, Transform::identity(), None);
                }
            }
            let s2 = w.min(h);
            let mut b = PathBuilder::new();
            b.move_to(w / 2.0, 0.0);
            b.line_to(w / 2.0, h);
            b.move_to(0.0, h / 2.0);
            b.line_to(w, h / 2.0);
            g.stroke(&b.finish(), rgba(124, 133, 146, 0.18), 1.0, None);
            let pp = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
            let t = Transform::from_row(s2 / 512.0, 0.0, 0.0, s2 / 512.0, (w - s2) / 2.0, (h - s2) / 2.0);
            g.pm.draw_pixmap(0, 0, lj.as_ref(), &pp, t, None);
        }
        "9" => {
            let fs = (w / 9.0).min(h / 7.0);
            let rows = [
                ("RMS", format!("{} dBFS", dbfs(st.rms))),
                ("PICCO", format!("{} dBFS", dbfs(st.pk))),
                ("CENTROIDE", format!("{} Hz", st.cent.round())),
                ("FLUX", format!("{:.2}", st.flux)),
                ("BEAT", if st.lvl.back().is_some_and(|l| l[2] > 0.5) { "●".into() } else { "–".into() }),
            ];
            for (kk, (a, b)) in rows.iter().enumerate() {
                let y = h * 0.06 + kk as f32 * fs * 1.15;
                g.text(a, w * 0.06, y, fs * 0.32, 600, rgba(160, 170, 184, 0.6), Align::Left, Base::Top);
                let c = g.pcol(0.85, 1.0);
                g.text(b, w * 0.06, y + fs * 0.36, fs * 0.62, 600, c, Align::Left, Base::Top);
            }
            let x0 = w * 0.55;
            let bw = w * 0.4 / 6.0;
            for (b, v) in st.bands.iter().enumerate() {
                let vv = (v * gain).clamp(0.0, 1.0);
                let bh = vv * h * 0.7;
                let c = g.pcol(0.3 + 0.6 * vv, 1.0);
                g.rect(x0 + b as f32 * bw + 2.0 * g.k, h * 0.85 - bh, bw - 4.0 * g.k, bh, c);
                let name: String = BAND_NAMES[b].chars().take(4).collect();
                g.text(&name, x0 + b as f32 * bw + 2.0 * g.k, h * 0.87, (8.0 * g.k).max(fs * 0.2), 500, rgba(160, 170, 184, 0.55), Align::Left, Base::Top);
            }
        }
        "10" => {
            g.grid();
            let l = &st.lvl;
            let n = l.len().min((w / 2.0 / g.k).floor() as usize);
            let y = |v: f32| {
                let d = if v > 1e-5 { 20.0 * v.log10() } else { -60.0 };
                h - ((d + 60.0) / 60.0).clamp(0.0, 1.0) * h * 0.92
            };
            let step = w / (n.max(2) - 1) as f32;
            if n > 0 {
                let mut pts = vec![(w, h)];
                for i in 0..n {
                    pts.push((w - i as f32 * step, y(l[l.len() - 1 - i][0])));
                }
                pts.push((w - (n - 1) as f32 * step, h));
                let c = g.pcol(0.45, 0.45);
                g.fill(&poly(&pts, true), c);
                let pk: Vec<(f32, f32)> = (0..n).map(|i| (w - i as f32 * step, y(l[l.len() - 1 - i][1]))).collect();
                let c = g.pcol(0.9, 1.0);
                g.stroke(&poly(&pk, false), c, 1.2, None);
                let cb = g.pcol(1.0, 0.5);
                for i in 0..n {
                    if l[l.len() - 1 - i][2] > 0.9 {
                        g.rect(w - i as f32 * step, 0.0, 1.5 * g.k, h * 0.06, cb);
                    }
                }
            }
            if o.labels {
                let fs = (9.0 * g.k).max(h * 0.03);
                for d in [-48, -36, -24, -12, 0] {
                    let yy = h - ((d as f32 + 60.0) / 60.0) * h * 0.92;
                    g.text(&format!("{d} dB"), 4.0 * g.k, yy - 2.0 * g.k, fs, 500, rgba(160, 170, 184, 0.55), Align::Left, Base::Bottom);
                }
            }
        }
        "11" => {
            let hh = &st.wh;
            let cols = hh.len().min(64);
            let rows = 24;
            let (cw, chh) = (w / 64.0, h / rows as f32);
            for j in 0..cols {
                let a = &hh[hh.len() - 1 - j];
                let x = w - (j + 1) as f32 * cw;
                for r in 0..rows {
                    let (a0, a1) = (r * 128 / rows, (r + 1) * 128 / rows);
                    let m = a[a0..a1].iter().copied().fold(0.0, f32::max);
                    let c = g.pcol((m * gain).clamp(0.0, 1.0), 1.0);
                    g.rect(x + 0.5, h - (r + 1) as f32 * chh + 0.5, cw - 1.0, chh - 1.0, c);
                }
            }
        }
        _ => {}
    }
}

/// un frame del canale: tela RGBA (gia' opaca) e le sue misure
pub fn render(st: &mut State, fonts: &Fonts, o: &Spx, spec: Option<&Arc<Spec>>, beat: f32, out_w: u32, out_h: u32) -> (u32, u32, Vec<u8>) {
    let s = (MAX_SIDE as f32 / out_w.max(out_h).max(1) as f32).min(1.0);
    let (ww, hh) = (((out_w as f32 * s).round() as u32).max(16), ((out_h as f32 * s).round() as u32).max(16));
    let mut pm = Pixmap::new(ww, hh).unwrap();
    pm.fill(Color::from_rgba8(3, 5, 10, 255));
    let lut = lut(o.pal as usize);
    let (wf, hf) = (ww as f32, hh as f32);
    if let Some(sp) = spec {
        st.update(sp, beat);
    }
    if !st.have {
        let mut g = G { pm: &mut pm, w: wf, h: hf, k: s, fonts, lut };
        g.text("SPECTRA · in attesa di audio", wf / 2.0, hf / 2.0, hf * 0.04, 600, rgba(160, 170, 184, 0.6), Align::Center, Base::Middle);
        g.text("Audio: scegli cosa analizzare (ingresso, motore audio, audio delle clip)", wf / 2.0, hf / 2.0 + hf * 0.05, hf * 0.022, 500, rgba(160, 170, 184, 0.45), Align::Center, Base::Middle);
        return (ww, hh, pm.take());
    }
    let views: Vec<&str> = match o.view.as_str() {
        "gA" => vec!["1", "3", "4", "6"],
        "gB" => vec!["1", "2", "3", "4", "6", "8"],
        v if VIEWS.iter().any(|(k, _)| *k == v) => vec![v],
        _ => vec!["1"],
    };
    let cols = match views.len() {
        1 => 1,
        4 => 2,
        _ => 3,
    };
    let rows = views.len().div_ceil(cols);
    let pad = if views.len() > 1 { (wf.min(hf) * 0.012).round() } else { 0.0 };
    for (k, v) in views.iter().enumerate() {
        let w = (wf - pad * (cols + 1) as f32) / cols as f32;
        let h = (hf - pad * (rows + 1) as f32) / rows as f32;
        let x = pad + (k % cols) as f32 * (w + pad);
        let y = pad + (k / cols) as f32 * (h + pad);
        let (iw, ih) = ((w.round() as u32).max(1), (h.round() as u32).max(1));
        let mut sub = Pixmap::new(iw, ih).unwrap();
        sub.fill(Color::from_rgba8(3, 5, 10, 255));
        {
            let mut g = G { pm: &mut sub, w: iw as f32, h: ih as f32, k: s, fonts, lut };
            view(&mut g, st, o, v, k);
            if o.labels {
                let name = VIEWS.iter().find(|(kk, _)| kk == v).map(|(_, n)| n.to_uppercase()).unwrap_or_default();
                g.frame(&name);
            }
        }
        pm.draw_pixmap(x.round() as i32, y.round() as i32, sub.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    (ww, hh, pm.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(f: f32) -> Arc<Spec> {
        let rate = 48000.0;
        let wave: Vec<f32> = (0..2048).map(|i| (i as f32 / rate * f * TAU).sin() * 0.5).collect();
        let mut db = vec![-200.0; 1024];
        let k = (f / (rate / 2048.0)).round() as usize;
        db[k] = -20.0;
        Arc::new(Spec { db, wave, rate })
    }

    #[test]
    fn tutte_le_viste_disegnano() {
        let fonts = Fonts::load();
        let mut st = State::default();
        let (w, h, px) = render(&mut st, &fonts, &Spx::default(), None, 0.0, 640, 360);
        assert_eq!(px.len(), (w * h * 4) as usize);
        for (v, _) in VIEWS {
            let o = Spx { view: v.into(), ..Default::default() };
            for i in 0..3 {
                let (w, h, px) = render(&mut st, &fonts, &o, Some(&spec(440.0 + i as f32 * 100.0)), 1.0, 1920, 1080);
                assert_eq!((w, h), (1280, 720));
                assert_eq!(px.len(), (w * h * 4) as usize);
                // qualcosa di disegnato oltre allo sfondo
                assert!(px.chunks_exact(4).any(|p| p[0] > 40 || p[1] > 40 || p[2] > 40), "vista {v} vuota");
            }
        }
    }

    /// tempi di disegno per vista (cargo test --release tempi -- --ignored --nocapture)
    #[test]
    #[ignore]
    fn tempi() {
        let fonts = Fonts::load();
        for (v, _) in VIEWS {
            let mut st = State::default();
            let o = Spx { view: v.into(), ..Default::default() };
            for i in 0..80 {
                render(&mut st, &fonts, &o, Some(&spec(200.0 + i as f32 * 10.0)), 0.0, 1920, 1080);
            }
            let t = std::time::Instant::now();
            for i in 0..30 {
                render(&mut st, &fonts, &o, Some(&spec(300.0 + i as f32 * 10.0)), 0.0, 1920, 1080);
            }
            println!("vista {v}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0 / 30.0);
        }
    }

    #[test]
    fn analisi_come_la_v15() {
        let mut st = State::default();
        st.update(&spec(1000.0), 0.0);
        // 1 kHz cade nella banda MEDI (1000-3000) e nel centroide
        assert!(st.bands[3] > 0.9 && st.bands[0] < 0.01, "{:?}", st.bands);
        assert!((st.cent - 1000.0).abs() < 60.0, "{}", st.cent);
        assert!((st.rms - 0.3535).abs() < 0.01);
    }

    #[test]
    fn parametri() {
        let mut o = Spx::default();
        o.apply(&json!({ "view": "gB", "pal": "3", "log": "false", "gain": 2, "speed": 20, "labels": false }));
        assert_eq!(o, Spx { view: "gB".into(), pal: 3, log: false, gain: 2.0, speed: 8.0, labels: false });
        o.apply(&json!({ "view": 7 }));
        assert_eq!(o.view, "7");
        o.apply(&json!({ "view": "zz" }));
        assert_eq!(o.view, "7");
    }
}
