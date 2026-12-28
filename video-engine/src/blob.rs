//! Tessuto Blob (28/12/2026): la pagina "Tessuto Blob" della Regia web v56 (blocco tesdata, tes_blob) portata nel
//! motore come generatore "blob". Guarda il video degli altri canali, trova le macchie, le numera e ci disegna sopra
//! punti, riquadri, linee e scritte. Il rilevamento e' in `blob_vede.rs`.
//!
//! `can` dice che cosa guarda: 0 il master (tutti i canali in onda tranne i Blob), 1.. un canale. Il mixer prepara
//! l'immagine e la passa a `frame`. Non ci sono file, webcam e cattura della pagina: si usano i canali. L'audio viene
//! dalle bande del motore (niente snare) e parte a zero.
//!
//! L'immagine piccola torna dalla scheda qualche fotogramma dopo e si analizza in un thread per canale: il motore
//! disegna sempre l'ultimo risultato pronto e non aspetta mai.

use crate::blob_vede::{Occhio, Regole, Traccia, Vista};
use crate::catena::{F16, OUTF};
use crate::coda::colore;
use crate::pagina::{self, mk, Caso, Ctx, Def, Kit, Pag, Par, Tinte, Tx, MAXP};
use ab_glyph::{point, Font, FontArc, PxScale, ScaleFont};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{mpsc, Arc};

const fn f(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, false) }
const fn n(k: &'static str, v: f32, a: f32, b: f32) -> Par { (k, v, a, b, true) }

pub const PARAMS: [Par; 63] = [
    // Rilevatore (`forme`: 0 scure su fondo chiaro, 1 chiare su fondo scuro, come nella pagina dentro la Regia)
    n("can", 0.0, 0.0, 16.0), n("modo", 0.0, 0.0, 1.0), n("vista", 0.0, 0.0, 2.0), n("dh", 288.0, 144.0, 720.0), n("ogni", 1.0, 1.0, 4.0), n("blur", 9.0, 0.0, 31.0), n("blk", 151.0, 3.0, 301.0), f("adc", 6.0, -20.0, 20.0), n("forme", 1.0, 0.0, 1.0),
    n("morph", 7.0, 0.0, 25.0), n("msens", 24.0, 2.0, 120.0), f("mmem", 3.0, 0.2, 20.0), f("amin", 0.0006, 0.0, 0.01), f("amax", 0.03, 0.001, 0.5), n("maxb", 40.0, 1.0, 200.0),
    // Tracking
    f("match", 0.06, 0.005, 0.3), n("miss", 8.0, 0.0, 120.0), n("minage", 2.0, 0.0, 60.0), f("smooth", 0.5, 0.0, 0.99),
    // Video
    f("dim", 0.35, 0.0, 1.0), f("vlum", 1.0, 0.2, 2.0), f("vsat", 1.0, 0.0, 2.0), f("vcon", 1.0, 0.5, 2.0), n("spec", 0.0, 0.0, 3.0),
    // Punti, riquadri, linee
    n("spt", 1.0, 0.0, 4.0), f("prag", 6.0, 1.0, 40.0), f("parea", 0.5, 0.0, 1.0), n("sbox", 1.0, 0.0, 4.0), f("bpad", 4.0, 0.0, 40.0), f("clen", 0.3, 0.05, 0.5), n("slin", 1.0, 0.0, 3.0), f("ldist", 0.569, 0.0, 1.0), n("lmax", 3.0, 1.0, 10.0), f("lfade", 0.0, 0.0, 1.0),
    // Testi
    n("stxt", 2.0, 0.0, 4.0), f("fsz", 11.0, 6.0, 40.0), f("toff", 10.0, 0.0, 40.0), n("lead", 1.0, 0.0, 1.0), n("sctr", 1.0, 0.0, 4.0), n("sgra", 1.0, 0.0, 1.0), n("sgrid", 0.0, 0.0, 3.0), n("gmax", 16.0, 4.0, 40.0),
    // Tratto
    f("th", 1.2, 0.5, 8.0), f("alfa", 1.0, 0.05, 1.0), f("bsz", 1.0, 0.3, 4.0),
    // Effetti
    f("scia", 0.0, 0.0, 0.97), f("bag", 0.0, 0.0, 2.0), f("sep", 0.0, 0.0, 30.0), f("zoom", 1.0, 1.0, 3.0),
    // Colore, palette
    n("inv", 0.0, 0.0, 1.0), f("tinta", 0.0, 0.0, 360.0), f("giro", 0.0, 0.0, 60.0), f("mix", 0.0, 0.0, 1.0), f("dis2", 0.6, 0.0, 10.0),
    // audio: bersaglio (indice di TARGETS) e quantita'
    n("dbass", 4.0, 0.0, 17.0), f("abass", 0.0, 0.0, 1.0),
    n("dmid", 13.0, 0.0, 17.0), f("amid", 0.0, 0.0, 1.0),
    n("dhigh", 5.0, 0.0, 17.0), f("ahigh", 0.0, 0.0, 1.0),
    n("dkick", 1.0, 0.0, 17.0), f("akick", 0.0, 0.0, 1.0),
    // risultato inverso della pagina: finezza del disegno a 720, 1080, 1440 o 2160 righe
    n("res", 3.0, 0.0, 3.0),
];
/// bersagli dell'audio, nell'ordine della pagina
pub const TARGETS: [&str; 18] = ["", "bsz", "prag", "th", "ldist", "alfa", "vlum", "dim", "zoom", "scossa", "scia", "bag", "sep", "tinta", "mix", "inv", "adc", "fsz"];
const ALFA: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D;
impl Def for D {
    const P: &'static [Par] = &PARAMS;
    /// punti, riquadri, linee, testi, contatore e maschera
    const COL_A: &'static [&'static str] = &["#f2efe6", "#33f2bf", "#ff2a2a", "#ffffff", "#33f2bf"];
    const COL_B: &'static [&'static str] = &["#46f0e2", "#ff2a3c", "#2ab8b0", "#e4e0f2", "#ff2a3c"];
    const CMD: &'static [&'static str] = &["azzera"];
    fn dopo(_o: &Map<String, Value>, _v: &mut [f32]) {}
}
pub type Blob = Pag<D>;
impl Blob {
    /// il canale che guarda, None = il master
    pub fn canale(&self) -> Option<usize> { (self.g("can") as usize).checked_sub(1) }
}

// ---------- caratteri ----------

/// lettere ASCII a passo fisso in una texture: 16 colonne, 6 righe
struct Lettere { tx: Tx, lato: f32, cella: [f32; 2], passo: f32, sale: f32, scende: f32 }
const BORDO: usize = 2;
fn lettere(g: &Ctx, font: &FontArc, lato: usize) -> Lettere {
    // la misura della pagina e' quella del carattere (em), ab_glyph vuole l'altezza della riga
    let px = lato as f32 * font.height_unscaled() / font.units_per_em().unwrap_or(1000.0);
    let s = font.as_scaled(PxScale::from(px));
    let (passo, sale, scende) = (s.h_advance(font.glyph_id('0')), s.ascent(), -s.descent());
    let (cw, ch) = (passo.ceil() as usize + BORDO * 2, (sale + scende).ceil() as usize + BORDO * 2);
    let (w, h) = (cw * 16, ch * 6);
    let mut d = vec![0u8; w * h];
    for i in 0..95usize {
        let (cx, cy) = (i % 16 * cw, i / 16 * ch);
        let gl = font.glyph_id((32 + i as u8) as char).with_scale_and_position(PxScale::from(px), point((cx + BORDO) as f32, (cy + BORDO) as f32 + sale));
        let Some(o) = font.outline_glyph(gl) else { continue };
        let b = o.px_bounds();
        o.draw(|x, y, v| {
            let (x, y) = (b.min.x as i32 + x as i32, b.min.y as i32 + y as i32);
            if x >= cx as i32 && x < (cx + cw) as i32 && y >= cy as i32 && y < (cy + ch) as i32 { let z = &mut d[y as usize * w + x as usize]; *z = (*z).max((v * 255.0) as u8); }
        });
    }
    let size = wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 };
    let tex = g.device.create_texture(&wgpu::TextureDescriptor { label: Some("lettere blob"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
    g.queue.write_texture(tex.as_image_copy(), &d, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w as u32), rows_per_image: None }, size);
    Lettere { tx: Tx { view: tex.create_view(&Default::default()), w: w as u32, h: h as u32 }, lato: lato as f32, cella: [cw as f32, ch as f32], passo, sale, scende }
}

// ---------- segni ----------

/// un segno: posizione, forma (mezzo spessore, tipo, inizio e unita' del tratteggio), pezzo di texture, colore
type Segno = [f32; 16];
const TRATTO: f32 = 0.0;
const ANELLO: f32 = 1.0;
const DISCO: f32 = 2.0;
const LETTERA: f32 = 3.0;
struct Penna<'a> { v: Vec<Segno>, col: [f32; 3], alfa: f64, th: f64, l: &'a Lettere, k: f64 }
impl Penna<'_> {
    fn metti(&mut self, a: [f64; 4], b: [f32; 4], c: [f32; 4]) {
        let mut s = [0f32; 16];
        s[..4].copy_from_slice(&a.map(|x| x as f32));
        s[4..8].copy_from_slice(&b);
        s[8..12].copy_from_slice(&c);
        s[12..15].copy_from_slice(&self.col);
        s[15] = self.alfa as f32;
        self.v.push(s);
    }
    fn linea(&mut self, a: (f64, f64), b: (f64, f64)) { self.metti([a.0, a.1, b.0, b.1], [self.th as f32 / 2.0, TRATTO, 0.0, 0.0], [0.0; 4]); }
    fn spezzata(&mut self, p: &[(f64, f64)]) { for w in p.windows(2) { self.linea(w[0], w[1]); } }
    /// quattro lati; `px` > 0: tratteggio di sei e cinque, continuo sugli angoli
    fn rett(&mut self, x: f64, y: f64, w: f64, h: f64, px: f64) {
        let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)];
        let mut s = 0.0;
        for k in p.windows(2) {
            self.metti([k[0].0, k[0].1, k[1].0, k[1].1], [self.th as f32 / 2.0, TRATTO, s as f32, px as f32], [0.0; 4]);
            s += (k[1].0 - k[0].0).abs() + (k[1].1 - k[0].1).abs();
        }
    }
    fn tondo(&mut self, x: f64, y: f64, rx: f64, ry: f64, pieno: bool) { self.metti([x, y, rx, ry], [self.th as f32 / 2.0, if pieno { DISCO } else { ANELLO }, 0.0, 0.0], [0.0; 4]); }
    fn largo(&self, s: &str) -> f64 { s.chars().count() as f64 * self.l.passo as f64 * self.k }
    /// scrive con la riga di base in `y`
    fn scrivi(&mut self, s: &str, x: f64, y: f64) {
        let (k, l) = (self.k, self.l);
        let [cw, ch] = l.cella;
        let bo = BORDO as f64 * k;
        for (i, c) in s.chars().enumerate() {
            if c == ' ' { continue; }
            let g = if c.is_ascii_graphic() { c as u32 - 32 } else { 31 };
            let x = x + i as f64 * l.passo as f64 * k - bo;
            let y = y - l.sale as f64 * k - bo;
            let (u, v) = ((g % 16) as f32 * cw / l.tx.w as f32, (g / 16) as f32 * ch / l.tx.h as f32);
            self.metti([x, y, x + cw as f64 * k, y + ch as f64 * k], [0.0, LETTERA, 0.0, 0.0], [u, v, u + cw / l.tx.w as f32, v + ch / l.tx.h as f32]);
        }
    }
}

/// valori gia' con la spinta dell'audio, e quello che la grafica legge dai cursori
struct Aspetto<'a> { g: &'a dyn Fn(&str) -> f64, z: &'a dyn Fn(&str) -> f64, eff: &'a dyn Fn(&str) -> f64, col: [[f32; 3]; 5], w: f64, h: f64 }

/// disegna tutto, nell'ordine della pagina
fn grafica(o: &mut Penna, a: &Aspetto, s: &Vista) {
    let (g, z, eff, (w, h)) = (a.g, a.z, a.eff, (a.w, a.h));
    let px = w.min(h) / 1080.0;
    let bs = eff("bsz");
    let th = (eff("th") * px * 1.4).max(0.5);
    let vis: Vec<&Traccia> = s.tr.iter().filter(|t| t.age as f64 >= g("minage")).collect();
    let po = |t: &Traccia| (t.x * w, t.y * h);
    let di = |a: &Traccia, b: &Traccia| (a.x - b.x).hypot(a.y - b.y);
    let nn = vis.len().max(1) as f64;
    o.th = th;
    // linee
    if g("slin") > 0.0 && vis.len() > 1 {
        let ld = eff("ldist");
        o.col = a.col[2];
        let fade = |d: f64| (1.0 - g("lfade") * d / ld.max(1e-3)).max(0.0);
        match g("slin") as usize {
            1 => {
                let mut fatte = std::collections::HashSet::new();
                for (i, t) in vis.iter().enumerate() {
                    let mut dd: Vec<(f64, usize)> = vis.iter().enumerate().filter(|(j, _)| *j != i).map(|(j, u)| (di(t, u), j)).collect();
                    dd.sort_by(|a, b| a.0.total_cmp(&b.0));
                    for (d, j) in dd.into_iter().take(g("lmax") as usize) {
                        if d > ld { break; }
                        if fatte.insert((i.min(j), i.max(j))) { o.alfa = fade(d); o.linea(po(t), po(vis[j])); }
                    }
                }
            }
            2 => for k in vis.windows(2) { let d = di(k[0], k[1]); if d <= ld { o.alfa = fade(d); o.linea(po(k[0]), po(k[1])); } },
            _ => {
                let (cx, cy) = (vis.iter().map(|t| t.x).sum::<f64>() / nn, vis.iter().map(|t| t.y).sum::<f64>() / nn);
                for t in &vis { let d = (t.x - cx).hypot(t.y - cy); if d <= ld { o.alfa = fade(d); o.linea((cx * w, cy * h), po(t)); } }
            }
        }
        o.alfa = 1.0;
    }
    // riquadri
    let sbox = g("sbox") as usize;
    if sbox > 0 {
        o.col = a.col[1];
        for t in &vis {
            let (x, y) = po(t);
            let (hw, hh) = (t.w * w * 0.5 * bs + z("bpad") * px, t.h * h * 0.5 * bs + z("bpad") * px);
            match sbox {
                2 => { let (lx, ly) = (hw * 2.0 * z("clen"), hh * 2.0 * z("clen")); for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] { let (x, y) = (x - hw * sx, y - hh * sy); o.spezzata(&[(x + sx * lx, y), (x, y), (x, y + sy * ly)]); } }
                3 => o.tondo(x, y, hw, hh, false),
                _ => o.rett(x - hw, y - hh, hw * 2.0, hh * 2.0, if sbox == 4 { px } else { 0.0 }),
            }
        }
    }
    // punti
    let spt = g("spt") as usize;
    if spt > 0 {
        let am = (vis.iter().map(|t| t.a).sum::<f64>() / nn).max(1e-9);
        let r0 = eff("prag") * px * bs;
        o.col = a.col[0];
        for t in &vis {
            let r = (r0 * (1.0 - z("parea") + z("parea") * (t.a / am).sqrt()).clamp(0.3, 3.0)).max(1.0);
            let (x, y) = po(t);
            match spt {
                1 | 2 => o.tondo(x, y, r, r, spt == 2),
                3 => { o.linea((x - r, y), (x + r, y)); o.linea((x, y - r), (x, y + r)); }
                _ => { o.tondo(x, y, r, r, false); for k in [-1.0, 1.0] { o.linea((x + k * r * 1.8, y), (x + k * r * 0.5, y)); o.linea((x, y + k * r * 1.8), (x, y + k * r * 0.5)); } }
            }
        }
    }
    // etichette
    let fs = o.l.lato as f64 * o.k;
    if g("stxt") > 0.0 {
        o.col = a.col[3];
        let off = z("toff") * px * bs;
        for t in &vis {
            let s = match g("stxt") as usize { 1 => format!("ID{}", t.id), 2 => format!("ID{}  A{:.4}", t.id, t.a), 3 => format!("ID{}  {:.3} {:.3}", t.id, t.x, 1.0 - t.y), _ => format!("ID{}  {}f  v{:.2}", t.id, t.age, t.v) };
            let (x, y) = po(t);
            if g("lead") > 0.0 && off > 2.0 {
                (o.alfa, o.th) = (0.6, (th * 0.6).max(0.5));
                let l = o.largo(&s);
                o.spezzata(&[(x, y), (x + off, y - off), (x + off + l, y - off)]);
                (o.alfa, o.th) = (1.0, th);
            }
            o.scrivi(&s, x + off, y - off - 2.0 * px - o.l.scende as f64 * o.k);
        }
    }
    let mar = 14.0 * px;
    o.col = a.col[4];
    // contatore, col grafico degli ultimi conteggi
    let sctr = g("sctr") as usize;
    if sctr > 0 {
        let t = format!("BLOB {}   NUOVI {}   PICCO {}   TOT {}", vis.len(), s.nuovi, s.picco, s.next - 1);
        let (tw, destra, alto) = (o.largo(&t), sctr == 1 || sctr == 3, sctr >= 3);
        let y = if alto { mar + fs } else { h - mar };
        o.scrivi(&t, if destra { w - mar - tw } else { mar }, y);
        if g("sgra") > 0.0 && s.sto.len() > 1 {
            let (gh, gw) = (50.0 * px, tw.max(200.0 * px));
            let (gy, gx) = (if alto { y + 8.0 * px } else { y - fs - 8.0 * px - gh }, if destra { w - mar - gw } else { mar });
            let m = s.sto.iter().copied().max().unwrap_or(0).max(4) as f64;
            (o.th, o.alfa) = (px.max(0.5), 0.35);
            o.rett(gx, gy, gw, gh, 0.0);
            o.alfa = 1.0;
            let p: Vec<_> = s.sto.iter().enumerate().map(|(i, v)| (gx + i as f64 / 179.0 * gw, gy + gh - *v as f64 / m * gh)).collect();
            o.spezzata(&p);
            o.th = th;
        }
    }
    // griglia dei dati
    let sgrid = g("sgrid") as usize;
    if sgrid > 0 {
        let mut r = vec!["ID   X     Y".to_string()];
        r.extend(vis.iter().take(g("gmax") as usize).map(|t| format!("{:03} {:.3} {:.3}", t.id, t.x, 1.0 - t.y)));
        r.push(format!("N={}", vis.len()));
        let (lin, largo) = (fs * 1.3, r.iter().map(|s| o.largo(s)).fold(0.0, f64::max));
        let (x, y) = (if sgrid == 3 { w - mar - largo } else { mar }, if sgrid == 1 { h - mar - (r.len() - 1) as f64 * lin } else { mar + fs });
        for (i, s) in r.iter().enumerate() { o.scrivi(s, x, y + i as f64 * lin); }
    }
}

// ---------- shader ----------

/// immagine piccola in grigio per il rilevamento, gia' specchiata; sedici letture a punto, per non saltare niente
const SH_GRIGI: &str = r#"
struct U { w: f32, h: f32, fx: f32, fy: f32 };
@fragment fn fs_grigi(i: VOut) -> @location(0) vec4<f32> {
    let p = mix(i.uv, 1.0 - i.uv, vec2<f32>(u.fx, u.fy));
    var c = vec3<f32>(0.0);
    for (var y = 0; y < 4; y++) { for (var x = 0; x < 4; x++) { c += tx(A, smp, p + (vec2<f32>(f32(x), f32(y)) - 1.5) * 0.25 / vec2<f32>(u.w, u.h)).rgb; } }
    return vec4<f32>(floor(dot(c / 16.0 * 255.0, vec3<f32>(77.0, 150.0, 29.0)) / 256.0 + 0.02) / 255.0, 0.0, 0.0, 1.0);
}
"#;
/// A video, B grafica (premoltiplicata), D la stessa sfocata, T maschera
const SH_FINE: &str = r#"
struct U { zm: f32, jx: f32, jy: f32, fx: f32, fy: f32, vista: f32, lum: f32, sat: f32, con: f32, alfa: f32, bag: f32, sx: f32, sy: f32, z0: f32, z1: f32, z2: f32, cm: vec4<f32> };
fn sa(c: vec3<f32>) -> vec3<f32> { return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)); }
@fragment fn fs_fine(i: VOut) -> @location(0) vec4<f32> {
    let p = (i.uv - vec2<f32>(u.jx, u.jy) - 0.5) / u.zm + 0.5;
    if (any(p < vec2<f32>(0.0)) || any(p > vec2<f32>(1.0))) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    var c = vec3<f32>(0.0);
    if (u.vista != 1.0) {
        c = sa(tx(A, smp, mix(p, 1.0 - p, vec2<f32>(u.fx, u.fy))).rgb * u.lum);
        c = sa(mix(vec3<f32>(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722))), c, u.sat));
        c = sa((c - 0.5) * u.con + 0.5);
    }
    if (u.vista > 0.0) {
        let d = vec2<f32>(textureDimensions(T));
        c = mix(c, u.cm.rgb, step(0.001, textureLoad(T, vec2<i32>(min(p * d, d - 1.0)), 0).r) * 0.784 * select(0.55, 1.0, u.vista == 1.0));
    }
    if (u.sx != 0.0) {
        let s = vec2<f32>(u.sx, u.sy);
        c += vec3<f32>(1.0, 0.0, 0.0) * tx(B, smp, p + s).a * u.alfa * 0.85;
        c = min(c, vec3<f32>(1.0)) + vec3<f32>(0.0, 0.314, 1.0) * tx(B, smp, p - s).a * u.alfa * 0.85;
        c = min(c, vec3<f32>(1.0));
    }
    let o = tx(B, smp, p);
    c = o.rgb * u.alfa + c * (1.0 - o.a * u.alfa);
    if (u.bag > 0.0) { c += tx(D, smp, p).rgb * u.bag * u.alfa * 0.9; }
    return vec4<f32>(sa(c), 1.0);
}
"#;
const GRIGI: usize = 0;
const GIU: usize = 1;
const SFOCA: usize = 2;
const FINE: usize = 3;
fn passi() -> [pagina::Passo; 4] {
    let p = pagina::passo;
    [p("fs_grigi", &[SH_GRIGI], 1, wgpu::TextureFormat::R8Unorm), p("fs_giu", &[pagina::SH_GIU], 1, F16), p("fs_blur", &[pagina::SH_BLUR], 1, F16), p("fs_fine", &[SH_FINE], 4, OUTF)]
}
const SH_SEGNI: &str = r#"
struct U { rx: f32, ry: f32, px: f32, z: f32 };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var F: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) p: vec2<f32>, @location(1) @interpolate(flat) a: vec4<f32>, @location(2) @interpolate(flat) b: vec4<f32>, @location(3) t: vec2<f32>, @location(4) @interpolate(flat) c: vec4<f32> };
@vertex fn vs_segni(@builtin(vertex_index) vi: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>, @location(2) t: vec4<f32>, @location(3) c: vec4<f32>) -> VO {
    let q = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let s = q * 2.0 - 1.0;
    let m = b.x + 1.0;
    var p = mix(a.xy, a.zw, q);
    if (b.y < 0.5) {
        var d = a.zw - a.xy;
        let l = length(d);
        if (l < 1e-4) { d = vec2<f32>(1.0, 0.0); } else { d /= l; }
        p = select(a.xy, a.zw, q.x > 0.5) + d * s.x * m + vec2<f32>(-d.y, d.x) * s.y * m;
    } else if (b.y < 2.5) { p = a.xy + (a.zw + m) * s; }
    var o: VO;
    o.pos = vec4<f32>(p.x / u.rx * 2.0 - 1.0, 1.0 - p.y / u.ry * 2.0, 0.0, 1.0);
    o.p = p;
    o.a = a;
    o.b = b;
    o.t = mix(t.xy, t.zw, q);
    o.c = c;
    return o;
}
@fragment fn fs_segni(i: VO) -> @location(0) vec4<f32> {
    var k = 0.0;
    if (i.b.y > 2.5) { k = pow(textureSampleLevel(F, smp, i.t, 0.0).r, 0.6); }  // tratto pieno come nel browser
    else if (i.b.y > 0.5) {
        let q = (i.p - i.a.xy) / i.a.zw;
        let l = max(length(q), 1e-5);
        // distanza dall'ellisse, buona vicino al bordo
        let d = (l - 1.0) * l / max(length(q / i.a.zw), 1e-6);
        k = clamp(0.5 - select(abs(d) - i.b.x, d, i.b.y > 1.5), 0.0, 1.0);
    } else {
        let e = i.a.zw - i.a.xy;
        let l = length(e);
        let d = e / max(l, 1e-4);
        let r = i.p - i.a.xy;
        let s = dot(r, d);
        var x = max(max(-s, s - l), 0.0);
        if (i.b.w > 0.0) { let g = clamp(s, 0.0, l) + i.b.z; let m = g - floor(g / (11.0 * i.b.w)) * 11.0 * i.b.w; x = max(x, min(max(m - 6.0 * i.b.w, 0.0), 11.0 * i.b.w - m)); }
        k = clamp(0.5 + i.b.x - length(vec2<f32>(x, dot(r, vec2<f32>(-d.y, d.x)))), 0.0, 1.0);
    }
    k *= i.c.a;
    return vec4<f32>(i.c.rgb * k, k);
}
@vertex fn vs_velo(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(f32((i << 1u) & 2u) * 2.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0); }
@fragment fn fs_velo() -> @location(0) vec4<f32> { return vec4<f32>(0.0); }
"#;
struct Mano { bgl: wgpu::BindGroupLayout, smp: wgpu::Sampler, segni: wgpu::RenderPipeline, velo: wgpu::RenderPipeline, font: FontArc }
impl Mano {
    fn new(d: &wgpu::Device) -> Self {
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blob"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("blob"), source: wgpu::ShaderSource::Wgsl(SH_SEGNI.into()) });
        use wgpu::BlendFactor as B;
        let pipe = |vs, fs, buffers: &[Option<wgpu::VertexBufferLayout>], topology, src_factor, dst_factor| {
            let b = wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs), layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: F16, blend: Some(wgpu::BlendState { color: b, alpha: b }), write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: wgpu::PrimitiveState { topology, ..Default::default() }, depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
            })
        };
        let l = wgpu::FilterMode::Linear;
        Self {
            segni: pipe("vs_segni", "fs_segni", &[Some(wgpu::VertexBufferLayout { array_stride: 64, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4] })], wgpu::PrimitiveTopology::TriangleStrip, B::One, B::OneMinusSrcAlpha),
            velo: pipe("vs_velo", "fs_velo", &[], wgpu::PrimitiveTopology::TriangleList, B::Zero, B::Constant),
            smp: d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: l, min_filter: l, ..Default::default() }), bgl,
            // Consolas, come nella pagina su Windows
            font: crate::lettere::carica(1, "").swap_remove(0),
        }
    }
}

// ---------- canale ----------

/// immagine piccola che torna dalla scheda: tre in giro
struct Ritorno { buf: wgpu::Buffer, st: Arc<AtomicU8>, dt: f64 }
/// 0 libero, 1 in lettura, 2 pronto, 3 copiato e non ancora mandato
const LIBERO: u8 = 0;
const LETTURA: u8 = 1;
const PRONTO: u8 = 2;
const COPIATO: u8 = 3;
struct Occhiata { dim: (u32, u32), tex: wgpu::Texture, view: wgpu::TextureView, bpr: u32, giro: Vec<Ritorno> }
impl Occhiata {
    fn new(d: &wgpu::Device, dim: (u32, u32)) -> Self {
        let tex = d.create_texture(&wgpu::TextureDescriptor { label: Some("occhio blob"), size: wgpu::Extent3d { width: dim.0, height: dim.1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
        let bpr = dim.0.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let giro = (0..3).map(|_| Ritorno { buf: d.create_buffer(&wgpu::BufferDescriptor { label: Some("occhio blob"), size: (bpr * dim.1) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }), st: Arc::new(AtomicU8::new(LIBERO)), dt: 0.0 }).collect();
        Self { dim, view: tex.create_view(&Default::default()), tex, bpr, giro }
    }
}
struct Compito { gr: Vec<u8>, dim: (u32, u32), q: Regole, dt: f64, azzera: bool, maschera: bool }

struct Tele { ov: Tx, g: [Tx; 2], out: Tx }
impl Tele { fn new(d: &wgpu::Device, (w, h): (u32, u32)) -> Self { let q = || mk(d, (w / 4).max(4), (h / 4).max(4), F16); Self { ov: mk(d, w, h, F16), g: [q(), q()], out: mk(d, w, h, OUTF) } } }

struct Ch {
    dis: (u32, u32),
    te: Tele,
    ub: wgpu::Buffer,
    vb: wgpu::Buffer,
    occhio: Occhiata,
    chiedi: mpsc::Sender<Compito>,
    arriva: mpsc::Receiver<(Vista, Option<Vec<u8>>, (u32, u32))>,
    attesa: bool,
    azzera: bool,
    /// l'ultimo risultato, e la sua maschera
    vista: Vista,
    maschera: Option<(wgpu::Texture, Tx)>,
    /// maschera appena arrivata, da mandare alla scheda
    nuova: Option<(Vec<u8>, (u32, u32))>,
    /// cosa guardava e come: se cambia si ricomincia
    chi: (usize, usize),
    regole: Regole,
    nfr: u32,
    /// secondi dall'ultima immagine presa, e dall'ultimo suono
    da: f64,
    muto: f64,
    vuota: bool,
    z: [f32; MAXP],
    gt: f64,
    tinte: Tinte,
    last: f32,
    seq: u32,
    cmd: [u32; 4],
    caso: Caso,
}

pub struct Gpu {
    kit: Option<(Kit, Mano)>,
    /// gli shader si preparano in un altro thread: fino ad allora il canale e' nero
    pronto: mpsc::Receiver<(Kit, Mano)>,
    chans: HashMap<usize, Ch>,
    lettere: HashMap<usize, Lettere>,
}

impl Gpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let (tx, pronto) = mpsc::channel();
        let dev = device.clone();
        let _ = std::thread::Builder::new().name("shader blob".into()).spawn(move || { let _ = tx.send((Kit::new(&dev, &passi()), Mano::new(&dev))); });
        Self { kit: None, pronto, chans: HashMap::new(), lettere: HashMap::new() }
    }

    /// a ogni frame, prima dei canali: le immagini tornate dalla scheda vanno ad analizzare
    pub fn begin(&mut self) {
        if self.kit.is_none() { self.kit = self.pronto.try_recv().ok(); }
        if let Some(k) = &mut self.kit { k.0.begin(); }
        for c in self.chans.values_mut() {
            while let Ok((v, m, dim)) = c.arriva.try_recv() { c.attesa = false; if !c.azzera { c.vista = v; } if m.is_some() { c.nuova = m.map(|m| (m, dim)); } }
            let o = &c.occhio;
            for r in &o.giro {
                if r.st.load(Ordering::Acquire) != PRONTO { continue; }
                // una alla volta: se il thread e' indietro questa si salta
                if !c.attesa {
                    if let Ok(d) = r.buf.get_mapped_range(..) {
                        let gr: Vec<u8> = (0..o.dim.1 as usize).flat_map(|y| { let a = y * o.bpr as usize; d[a..a + o.dim.0 as usize].iter().copied() }).collect();
                        c.attesa = c.chiedi.send(Compito { gr, dim: o.dim, q: c.regole, dt: r.dt, azzera: std::mem::take(&mut c.azzera), maschera: c.z[Blob::ix("vista")] > 0.0 }).is_ok();
                    }
                }
                r.buf.unmap();
                r.st.store(LIBERO, Ordering::Release);
            }
        }
    }
    /// aspetta gli shader (prove)
    #[cfg(test)]
    pub fn aspetta(&mut self) { if self.kit.is_none() { self.kit = self.pronto.recv().ok(); } }

    /// dopo queue.submit: si chiede indietro quello che si e' copiato
    pub fn inviato(&mut self) {
        for r in self.chans.values().flat_map(|c| &c.occhio.giro) {
            if r.st.load(Ordering::Acquire) != COPIATO { continue; }
            r.st.store(LETTURA, Ordering::Release);
            let st = r.st.clone();
            r.buf.map_async(wgpu::MapMode::Read, .., move |x| st.store(if x.is_ok() { PRONTO } else { LIBERO }, Ordering::Release));
        }
    }

    /// prepara il frame del canale nella sua texture di uscita. `sorg`: l'immagine da guardare; `ear`: bassi, medi, alti, kick
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, p: &Blob, ear: &[f32; 4], t: f32, out_res: (u32, u32), sorg: &wgpu::TextureView) {
        let Some((kit, mano)) = &mut self.kit else { return };
        let g = &mut Ctx { device, queue, enc };
        let dis = crate::tessuto::light_res(out_res, [720, 1080, 1440, 2160][(p.g("res") as usize).min(3)]);
        let gp = |k: &str| p.g(k) as f64;
        let asp = dis.0 as f64 / dis.1 as f64;
        let dh = (gp("dh") / 2.0).round() as u32 * 2;
        let dim = ((dh as f64 * asp / 2.0).round().max(8.0) as u32 * 2, dh);
        let chi = (p.g("can") as usize, p.g("modo") as usize);
        let regole = |adc: f64| Regole {
            moto: chi.1 == 1, blur: gp("blur"), blk: gp("blk"), adc, chiare: gp("forme") > 0.0, morph: gp("morph"), msens: gp("msens"), mmem: gp("mmem"), amin: gp("amin"), amax: gp("amax"), maxb: gp("maxb") as usize,
            aggancio: gp("match"), miss: gp("miss") as u32, minage: gp("minage") as u32, smooth: gp("smooth"),
        };
        let c = self.chans.entry(ch).or_insert_with(|| {
            let ((chiedi, lavori), (pronta, arriva)) = (mpsc::channel::<Compito>(), mpsc::channel());
            // finisce da solo quando il canale se ne va
            let _ = std::thread::Builder::new().name("occhio blob".into()).spawn(move || {
                let mut o = Occhio::default();
                while let Ok(c) = lavori.recv() {
                    if c.azzera { o.azzera(); }
                    o.vede(&c.gr, c.dim.0 as usize, c.dim.1 as usize, &c.q, c.dt);
                    if pronta.send((o.vista.clone(), c.maschera.then(|| o.msk.iter().map(|x| x * 255).collect()), c.dim)).is_err() { break; }
                }
            });
            Ch {
                dis, te: Tele::new(device, dis), ub: device.create_buffer(&wgpu::BufferDescriptor { label: Some("blob"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }), vb: segni_buf(device, 1000),
                occhio: Occhiata::new(device, dim), chiedi, arriva, attesa: false, azzera: false, vista: Vista::default(), maschera: None, nuova: None, chi, regole: regole(gp("adc")), nfr: 0, da: 0.0, muto: 9.0, vuota: true, z: p.v, gt: 0.0, tinte: Tinte::new(p),
                last: t, seq: p.seq, cmd: p.cmd, caso: Caso::new(0x9B05_688C ^ (ch as u32 + 1).wrapping_mul(2_654_435_761) ^ t.to_bits()),
            }
        });
        if c.dis != dis { c.dis = dis; c.te = Tele::new(device, dis); c.vuota = true; }
        if c.occhio.dim != dim { c.occhio = Occhiata::new(device, dim); }
        if c.chi != chi || c.seq != p.seq || c.cmd[0] != p.cmd[0] { c.azzera = true; c.vista = Vista::default(); }
        (c.chi, c.seq, c.cmd) = (chi, p.seq, p.cmd);

        // --- tempo e valori ---
        let m = p.mods(ear);
        let mm = |k: &str| TARGETS.iter().position(|t| *t == k).map_or(0.0, |i| m[i] as f64);
        let sec = (t - c.last).clamp(0.0, 1.0);
        c.last = t;
        c.tinte.insegui(p, p.g("dis2"), sec);
        let s = sec.min(0.1) as f64;
        let k = 1.0 - (-s * 6.0).exp() as f32;
        for (i, q) in PARAMS.iter().enumerate() { c.z[i] = if q.4 { p.v[i] } else { c.z[i] + (p.v[i] - c.z[i]) * k }; }
        let z = c.z;
        let zg = |k: &str| z[Blob::ix(k)] as f64;
        c.gt = (c.gt + gp("giro") * s) % 360.0;
        c.muto = if ear.iter().any(|x| *x > 0.01) { 0.0 } else { c.muto + s };
        // l'opacita' segue l'audio solo se qualcosa suona: in silenzio la grafica resta
        let suona = p.punta(ALFA) && c.muto < 3.0;
        let eff = |k: &str| {
            let (v, m) = (zg(k), mm(k));
            match k {
                "alfa" => if suona { v * (0.25 + 0.75 * m.min(1.0)) } else { v },
                "bsz" => v * (1.0 + m * 1.5),
                "prag" | "th" => v * (1.0 + m * 2.0),
                "ldist" => v + m * 0.4,
                "vlum" => v * (1.0 + m * 1.2),
                "dim" => (v + m * 0.5).min(1.0),
                "zoom" => v * (1.0 + m * 0.25),
                "scia" => (v + m * 0.5).min(0.97),
                "bag" => v + m,
                "sep" => v + m * 20.0,
                "fsz" => v * (1.0 + m),
                _ => v,
            }
        };
        c.regole = regole(zg("adc") + mm("adc") * 8.0);

        // --- l'occhio: una copia piccola torna indietro ---
        let spec = p.g("spec") as u32;
        let (fx, fy) = ((spec & 1) as f32, (spec >> 1) as f32);
        c.da += sec as f64;
        c.nfr += 1;
        if c.nfr >= p.g("ogni") as u32 {
            let o = &mut c.occhio;
            if let Some(r) = o.giro.iter_mut().find(|r| r.st.load(Ordering::Acquire) == LIBERO) {
                kit.pass(g, GRIGI, &o.view, &[sorg], &[dim.0 as f32, dim.1 as f32, fx, fy]);
                g.enc.copy_texture_to_buffer(o.tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &r.buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(o.bpr), rows_per_image: Some(dim.1) } }, wgpu::Extent3d { width: dim.0, height: dim.1, depth_or_array_layers: 1 });
                (r.dt, c.da, c.nfr) = (c.da.clamp(1e-3, 1.0), 0.0, 0);
                r.st.store(COPIATO, Ordering::Release);
            }
        }

        // --- grafica ---
        let (w, h) = (dis.0 as f64, dis.1 as f64);
        let px = w.min(h) / 1080.0;
        let col = c.tinte.mix((zg("mix") + mm("mix")).min(1.0) as f32);
        let (giro, inv) = ((gp("tinta") + c.gt + mm("tinta") * 120.0).to_radians() as f32, (gp("inv") > 0.0) != (mm("inv") > 0.5));
        let col: [[f32; 3]; 5] = std::array::from_fn(|i| { let v = colore([col[i * 4], col[i * 4 + 1], col[i * 4 + 2]], giro, inv); [v[0], v[1], v[2]] });
        let fs = (eff("fsz") * px * 1.6).max(6.0);
        // una misura per punto, a passi piu' larghi quando e' l'audio a muoverla
        let lato = if mm("fsz") > 0.0 || fs > 80.0 { (fs / 8.0).ceil() as usize * 8 } else { fs.round() as usize };
        if self.lettere.len() > 24 && !self.lettere.contains_key(&lato) { self.lettere.clear(); }
        let let_ = &*self.lettere.entry(lato).or_insert_with(|| lettere(g, &mano.font, lato));
        let mut o = Penna { v: Vec::new(), col: [1.0; 3], alfa: 1.0, th: 1.0, l: let_, k: fs / lato as f64 };
        grafica(&mut o, &Aspetto { g: &gp, z: &zg, eff: &eff, col, w, h }, &c.vista);
        let segni = o.v;
        if (segni.len() * 64) as u64 > c.vb.size() { c.vb = segni_buf(device, segni.len() * 3 / 2); }
        if !segni.is_empty() { queue.write_buffer(&c.vb, 0, bytemuck::cast_slice(&segni)); }
        queue.write_buffer(&c.ub, 0, bytemuck::cast_slice(&[w as f32, h as f32, px as f32, 0.0]));
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &mano.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: c.ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&let_.tx.view) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&mano.smp) }] });
        let sc = eff("scia");
        let resta = sc > 0.01 && !c.vuota;
        {
            let load = if resta { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) };
            let mut r = g.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("blob"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &c.te.ov.view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })], ..Default::default() });
            r.set_bind_group(0, &bg, &[]);
            if resta {
                let k = sc.powf(s * 60.0);
                r.set_pipeline(&mano.velo);
                r.set_blend_constant(wgpu::Color { r: k, g: k, b: k, a: k });
                r.draw(0..3, 0..1);
            }
            if !segni.is_empty() {
                r.set_pipeline(&mano.segni);
                r.set_vertex_buffer(0, c.vb.slice(..));
                r.draw(0..4, 0..segni.len() as u32);
            }
        }
        c.vuota = false;

        // --- insieme ---
        if let Some((d, (mw, mh))) = c.nuova.take() {
            let size = wgpu::Extent3d { width: mw, height: mh, depth_or_array_layers: 1 };
            if c.maschera.as_ref().is_none_or(|(_, m)| (m.w, m.h) != (mw, mh)) {
                let tex = device.create_texture(&wgpu::TextureDescriptor { label: Some("maschera blob"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
                c.maschera = Some((tex.clone(), Tx { view: tex.create_view(&Default::default()), w: mw, h: mh }));
            }
            if let Some((tex, _)) = &c.maschera { queue.write_texture(tex.as_image_copy(), &d, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(mw), rows_per_image: None }, size); }
        }
        let te = &c.te;
        let bag = eff("bag");
        if bag > 0.01 {
            let (gw, gh) = (te.g[0].w as f32, te.g[0].h as f32);
            // la gaussiana del passaggio ha sigma 3,3 letture
            let k = (gh / 180.0).max(1.0) / 3.3;
            kit.pass(g, GIU, &te.g[0].view, &[&te.ov.view], &[1.0 / w as f32, 1.0 / h as f32, 0.0, 0.0]);
            kit.pass(g, SFOCA, &te.g[1].view, &[&te.g[0].view], &[k / gw, 0.0, 0.0, 0.0]);
            kit.pass(g, SFOCA, &te.g[0].view, &[&te.g[1].view], &[0.0, k / gh, 0.0, 0.0]);
        }
        let se = eff("sep") * px;
        let q = mm("scossa") * 0.03 * w.min(h);
        let (jx, jy) = ((c.caso.n() as f64 - 0.5) * q / w, (c.caso.n() as f64 - 0.5) * q / h);
        let vista = if c.maschera.is_some() { p.g("vista") } else { 0.0 };
        let mut u = [eff("zoom"), jx, jy, fx as f64, fy as f64, vista as f64, eff("vlum") * (1.0 - eff("dim")), zg("vsat"), zg("vcon"), eff("alfa").min(1.0), if bag > 0.01 { bag } else { 0.0 }, if se > 0.3 { se / w } else { 0.0 }, se * 0.25 / h, 0.0, 0.0, 0.0].map(|x| x as f32).to_vec();
        u.extend(col[4]);
        u.push(1.0);
        kit.pass(g, FINE, &te.out.view, &[sorg, &te.ov.view, &te.g[0].view, c.maschera.as_ref().map_or(&te.g[0].view, |m| &m.1.view)], &u);
    }

    /// texture di uscita di un canale gia' preparato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> { self.chans.get(&ch).map(|c| &c.te.out.view) }
}
fn segni_buf(d: &wgpu::Device, n: usize) -> wgpu::Buffer { d.create_buffer(&wgpu::BufferDescriptor { label: Some("segni blob"), size: n as u64 * 64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parametri() {
        assert!(PARAMS.len() <= MAXP);
        let mut p = Blob::default();
        assert_eq!((p.canale(), p.g("forme"), p.json()["amin"].clone()), (None, 1.0, json!(0.0006)));
        p.apply(&json!({ "can": 3, "amin": 0.0012, "col": ["#ff0000"], "azzera": true }));
        assert_eq!((p.canale(), p.json()["amin"].clone(), p.cmd[0]), (Some(2), json!(0.0012), 1));
        for (k, ..) in PARAMS { assert!(k.len() < 9); }
        for (d, t) in [("dbass", "ldist"), ("dmid", "tinta"), ("dhigh", "alfa"), ("dkick", "bsz")] { assert_eq!(TARGETS[Blob::default().g(d) as usize], t); }
        assert_eq!(TARGETS[ALFA], "alfa");
    }

    #[test]
    fn shader_validi() {
        let mut v: Vec<(String, String)> = passi().iter().map(|p| (p.fs.to_string(), p.src.clone())).collect();
        v.push(("segni".into(), SH_SEGNI.into()));
        for (n, s) in v {
            let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{n}: {}", e.emit_to_string(&s)));
        }
    }
}

/// prove sulla scheda vera, senza finestra
#[cfg(test)]
mod misure {
    use super::*;
    use serde_json::json;
    use std::time::Instant;

    /// tondi che girano piano e cinque che corrono; dal fotogramma 34 sono fermi. Uguale in scratch/blob/pagina.js
    fn scena(k: usize, w: usize, h: usize) -> Vec<u8> {
        let k = k.min(34) as f64;
        let fr = |x: f64| x - x.floor();
        let t: Vec<[f64; 6]> = (0..14).map(|i| {
            let i = i as f64;
            let c = |z: f64| 0.65 + 0.35 * (i * 1.3 + z).cos();
            [(0.1 + 0.8 * fr(i * 0.618 + if i >= 9.0 { k * 0.012 } else { 0.0 }) + 0.02 * (k * 0.1 + i).sin()) * w as f64, (0.12 + 0.76 * fr(i * 0.377 + 0.1) + 0.02 * (k * 0.13 + i * 2.0).cos()) * h as f64, (0.02 + 0.04 * fr(i * 0.77)) * h as f64, c(0.0), c(2.1), c(4.2)]
        }).collect();
        let mut d = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let mut c = [0.1 + 0.15 * x as f64 / w as f64, 0.12, 0.2 * y as f64 / h as f64];
                for q in &t {
                    let v = (q[2] - (x as f64 + 0.5 - q[0]).hypot(y as f64 + 0.5 - q[1]) + 0.5).clamp(0.0, 1.0);
                    if v > 0.0 { for z in 0..3 { c[z] += (q[3 + z] - c[z]) * v; } }
                }
                d.extend(c.map(|x| (x * 255.0).round() as u8));
                d.push(255);
            }
        }
        d
    }
    fn tela(d: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
        d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] })
    }

    /// i preset sulla scena di prova, da guardare accanto alla pagina: cargo test --release confronto_blob -- --ignored --nocapture
    #[test]
    #[ignore]
    fn confronto_blob() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../scratch/blob/");
        let (w, h) = (1280usize, 720usize);
        let src = tela(&dev, w as u32, h as u32);
        let size = wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 };
        let riga = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w as u32 * 4), rows_per_image: Some(h as u32) };
        let film: Vec<Vec<u8>> = (0..42).map(|k| scena(k, w, h)).collect();
        let sv = src.create_view(&Default::default());
        let pre: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(format!("{dir}prova.json")).unwrap()).unwrap();
        for (i, v) in pre.iter().enumerate() {
            let mut p = Blob::default();
            p.apply(v);
            g.chans.clear();
            for (k, f) in film.iter().enumerate() {
                g.begin();
                q.write_texture(src.as_image_copy(), f, riga, size);
                let mut enc = dev.create_command_encoder(&Default::default());
                g.frame(&dev, &q, &mut enc, 0, &p, &[0.0; 4], 1.0 + k as f32 / 30.0, (w as u32, h as u32), &sv);
                q.submit([enc.finish()]);
                g.inviato();
                dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                loop { g.begin(); if !g.chans[&0].attesa { break; } std::thread::yield_now(); }
            }
            let buf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (w * h * 4) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            // l'uscita e' in un formato compatto: si ricopia in otto bit
            let fin = tela(&dev, w as u32, h as u32);
            let kit = Kit::new(&dev, &[pagina::passo("fs_cp", &["struct U { a: vec4<f32> };\n@fragment fn fs_cp(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(tx(A, smp, i.uv).rgb, 1.0); }"], 1, wgpu::TextureFormat::Rgba8Unorm)]);
            let mut kit = kit;
            kit.begin();
            let mut enc = dev.create_command_encoder(&Default::default());
            kit.pass(&mut Ctx { device: &dev, queue: &q, enc: &mut enc }, 0, &fin.create_view(&Default::default()), &[g.out(0).unwrap()], &[0.0; 4]);
            enc.copy_texture_to_buffer(fin.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: riga }, size);
            q.submit([enc.finish()]);
            buf.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
            dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            // BMP a 32 bit, dall'alto
            let mut o = b"BM".to_vec();
            for x in [54 + (w * h * 4) as u32, 0, 54, 40, w as u32, (h as u32).wrapping_neg(), 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { o.extend(x.to_le_bytes()); }
            for x in buf.get_mapped_range(..).unwrap().chunks(4) { o.extend([x[2], x[1], x[0], 255]); }
            std::fs::write(format!("{dir}m{i}.bmp"), o).unwrap();
            eprintln!("preset {i}: {} macchie, prossimo ID {}, picco {}", g.chans[&0].vista.tr.len(), g.chans[&0].vista.next, g.chans[&0].vista.picco);
        }
    }

    #[test]
    #[ignore]
    fn misura_blob() {
        let (dev, q) = crate::tessuto::misure::device();
        let mut g = Gpu::new(&dev);
        g.aspetta();
        let src = tela(&dev, 1280, 720);
        q.write_texture(src.as_image_copy(), &scena(0, 1280, 720), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(5120), rows_per_image: None }, wgpu::Extent3d { width: 1280, height: 720, depth_or_array_layers: 1 });
        let sv = src.create_view(&Default::default());
        for (name, v) in [("base", json!({})), ("tutto acceso", json!({ "vista": 2, "scia": 0.9, "bag": 1, "sep": 10, "sgrid": 1, "stxt": 4, "lmax": 10, "dh": 720, "fsz": 30 }))] {
            let mut p = Blob::default();
            p.apply(&v);
            g.chans.clear();
            let mut t = 1.0f32;
            let mut serie = |n: u32| {
                let (t0, mut cpu) = (Instant::now(), 0.0f64);
                for _ in 0..n {
                    let a = Instant::now();
                    g.begin();
                    let mut enc = dev.create_command_encoder(&Default::default());
                    g.frame(&dev, &q, &mut enc, 0, &p, &[0.0; 4], t, (3840, 2160), &sv);
                    q.submit([enc.finish()]);
                    g.inviato();
                    cpu = cpu.max(a.elapsed().as_secs_f64() * 1000.0);
                    t += 1.0 / 60.0;
                    let _ = dev.poll(wgpu::PollType::Poll);
                }
                dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                (t0.elapsed().as_secs_f64() * 1000.0 / n as f64, cpu)
            };
            serie(40);
            let s: Vec<_> = (0..3).map(|_| serie(20)).collect();
            eprintln!("blob {name:14} 3840x2160 {:6.2} ms, processore al peggio {:.2} ms, macchie {}", s.iter().map(|x| x.0).fold(f64::MAX, f64::min), s.iter().map(|x| x.1).fold(0.0, f64::max), g.chans[&0].vista.tr.len());
        }
    }
}
