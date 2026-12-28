//! Lettere del generatore "testi" (24/12/2026, pagina "Tessuto Testi v2" di Mauro): le righe di
//! testo (400 generate, a gruppi di cinque, piu' le frasi dell'utente) e l'atlante dei caratteri a
//! campo di distanza. Tutto si prepara in un thread a parte: il canale continua col testo di prima
//! finche' quello nuovo non e' pronto, cosi' cambiare carattere non fa perdere fotogrammi.

use ab_glyph::{point, Font, FontArc, PxScale};
use std::collections::HashMap;
use std::sync::{mpsc, Arc};

/// lettere al massimo in una riga, righe generate, frasi dell'utente al massimo
pub const MAXT: usize = 95;
pub const NC: usize = 400;
pub const MAXF: usize = 600;
/// texture delle righe: colonna 0 = lunghezza e larghezza della riga, poi una lettera per colonna
pub const RW: usize = MAXT + 1;
pub const RH: usize = 1024;
/// cella dell'atlante, corpo del carattere nella cella, raggio del campo di distanza (pixel)
pub const CEL: usize = 128;
pub const EM: usize = 80;
pub const RAG: usize = 12;
/// lato dell'atlante (16 x 16 celle) e livelli
pub const LATO: usize = CEL * 16;
pub const LIV: usize = 5;
/// caratteri di base: i primi 95 sono l'ASCII, usati anche per i "caratteri impazziti"
const EXTRA: &str = "àèéìòùÀÈÉÌÒÙ’‘“”«»–—…°·";
pub fn nbase() -> usize { 95 + EXTRA.chars().count() }

pub const FRASI: &str = "Is it a dream?\nlook, breath, think\nfeel free.\nhave no regrets.\nis this reality?\nAm I awake?\ndeeper and deeper,\nfeel feel feel";
pub const PAROLE: &str = "while for if let const return break switch void time x y z dx dy noise hash node signal buffer stream frame cache clock index field";

/// quel che decide il testo di un canale
#[derive(Clone, Debug, PartialEq)]
pub struct Chiesto {
    pub font: usize,
    /// file .ttf/.otf del "Font caricato"
    pub file: Arc<str>,
    pub voc: usize,
    pub seme: u32,
    pub frasi: Arc<str>,
    pub parole: Arc<str>,
}

pub struct Atlante {
    /// diverso per ogni atlante: chi disegna sa se l'ha gia' caricato
    pub id: u64,
    chars: Vec<char>,
    adv: Vec<f32>,
    /// un byte per pixel, dal livello intero ai ridotti
    pub liv: Vec<Vec<u8>>,
}
pub struct Fatto {
    pub ch: usize,
    pub chiesto: Chiesto,
    pub righe: Vec<f32>,
    pub atl: Arc<Atlante>,
    /// frasi dell'utente, e la piu' lunga
    pub nmie: usize,
    pub maxmie: usize,
}

// ---------- righe ----------
struct Dado(u64);
impl Dado {
    fn n(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn i(&mut self, n: usize) -> usize { ((self.n() * n as f64) as usize).min(n - 1) }
    fn un<'a>(&mut self, a: &[&'a str]) -> &'a str { a[self.i(a.len())] }
}

const SNIP: [[&str; 5]; 10] = [
    ["for index = 0; index < n {", "    buffer[index] = signal", "    index += 1", "}", "return data"],
    ["let dx = p0 - q0", "let dy = p1 - q1", "error = abs(dx) + abs(dy)", "if error > 0.75 {", "    sync(clock, stream) }"],
    ["stream.push(frame)", "cache[offset] = buffer", "clock += 1", "scan(node)", "offset = hash(clock) % 255"],
    ["if signal != 0 {", "    return frame", "} else {", "    signal = noise(time)", "}"],
    ["const field = map(node, 128)", "field.mod(pulse, 1.0)", "while (time < 64) {", "    field.load(read(time))", "}"],
    ["void main() {", "  vec2 p = uv * 2.0 - 1.0;", "  float d = length(p);", "  color = fbm(p * 6.15);", "}"],
    ["let packet = channel.read()", "if (!packet) break", "queue.push(packet.data)", "output = lerp(output, packet, 0.16)", "emit(output)"],
    ["switch (state) {", "  case 0: wait(1.0)", "  case 1: drift(dx, dy)", "  default: return 0", "}"],
    ["memory[0x3F] = 9.34", "memory[0x40] = memory[0x3F]", "trace(memory)", "free(memory)", "return 0"],
    ["const x = sqrt(dx * dx + dy * dy)", "const a = atan2(dy, dx)", "rotate(a + time * 0.2)", "scale(1.0 / x)", "draw(glyph[a])"],
];
const SEG: [&str; 16] = ["{", "}", "(", ")", "=>", "&&", "||", "!==", "<=", ">=", "+", "-", "*", "/", "=", ";"];
const KW: [&str; 20] = ["while", "for", "if", "else", "let", "const", "return", "break", "switch", "case", "default", "void", "float", "vec2", "new", "function", "var", "int", "import", "from"];

fn taglia(s: &str, n: usize) -> String { s.chars().take(n).collect() }

/// le frasi dell'utente: una per riga, spezzate a 64 lettere
pub fn frasi(t: &str) -> Vec<String> {
    let mut o = Vec::new();
    for r in t.lines() {
        let mut r: Vec<char> = r.replace('\t', "  ").trim().chars().collect();
        while r.len() > 64 {
            let i = r[..=64].iter().rposition(|c| *c == ' ').filter(|i| *i >= 20).unwrap_or(64);
            o.push(r[..i].iter().collect());
            r = r[i..].iter().collect::<String>().trim().chars().collect();
        }
        if !r.is_empty() { o.push(r.into_iter().collect()); }
        if o.len() >= MAXF { break; }
    }
    o.truncate(MAXF);
    o
}
fn camel(f: &str) -> String {
    let p: String = f.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    p.split_whitespace().take(4).enumerate().map(|(i, w)| {
        let mut c = w.chars();
        if i == 0 { w.to_lowercase() } else { c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
    }).collect()
}
/// 400 righe di testo a gruppi di cinque
fn genera(voc: usize, seme: u32, fr: &[String], parole: &str) -> Vec<String> {
    let mut d = Dado(seme as u64 * 7919 + 17);
    let pa: Vec<&str> = parole.split(|c: char| c.is_whitespace() || c == ',').filter(|x| !x.is_empty()).collect();
    let mp: Vec<&str> = fr.iter().flat_map(|f| f.split_whitespace()).collect();
    fn num(d: &mut Dado) -> String { if d.n() < 0.5 { format!("{:.2}", d.n() * 10.0) } else { d.i(256).to_string() } }
    let tok = |d: &mut Dado, tipo: usize| -> String {
        match tipo {
            2 => num(d),
            3 => format!("{:08b}", d.i(256)),
            4 if !mp.is_empty() => d.un(&mp).into(),
            _ => {
                let r = d.n();
                if r < 0.5 && !pa.is_empty() { d.un(&pa).into() } else if r < 0.92 { d.un(&SEG).into() } else { num(d) }
            }
        }
    };
    let riga = |d: &mut Dado, tipo: usize| {
        let mut s = String::new();
        while s.chars().count() < 78 {
            if !s.is_empty() { s.push(' '); }
            s += &tok(d, tipo);
        }
        taglia(&s, MAXT)
    };
    let mut o = Vec::with_capacity(NC);
    for _ in 0..NC / 5 {
        let q = d.n();
        if voc == 0 && q < 0.62 {
            let k = d.i(SNIP.len());
            o.extend(SNIP[k].iter().map(|x| x.to_string()));
        } else if voc == 0 && q < 0.82 && !fr.is_empty() {
            for _ in 0..5 {
                let f = &fr[d.i(fr.len())];
                let c = Some(camel(f)).filter(|c| !c.is_empty()).unwrap_or("feel".into());
                o.push(taglia(&[format!("{c}();"), format!("const dream = query('{f}')"), format!("if (state !== '{c}') return"), format!("{c}(); {c}();")][d.i(4)], MAXT));
            }
        } else {
            for _ in 0..5 { o.push(riga(&mut d, voc)); }
        }
    }
    o
}
/// colore di ogni lettera: 0 testo, 1 parola chiave, 2 funzione, 3 numero o segno
fn classi(s: &[char]) -> Vec<u8> {
    let w = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut o = vec![0u8; s.len()];
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let mut j = i + 1;
        if c.is_ascii_digit() {
            while j < s.len() && (w(s[j]) || s[j] == '.') { j += 1; }
            o[i..j].fill(3);
        } else if c.is_alphabetic() || c == '_' || c == '$' {
            while j < s.len() && (s[j].is_alphabetic() || w(s[j]) || s[j] == '$') { j += 1; }
            let p: String = s[i..j].iter().collect();
            let dopo = s[j..].iter().find(|c| !c.is_whitespace());
            let k = if KW.contains(&p.as_str()) { 1 } else if dopo == Some(&'(') { 2 } else { 0 };
            o[i..j].fill(k);
        } else if !c.is_whitespace() && !"(){}[],.;".contains(c) {
            o[i] = 3;
        }
        i = j;
    }
    o
}

/// numeri delle righe per lo shader. Lettera: indice nell'atlante, centro, classe, avanzamento
fn scrivi(righe: &[String], a: &Atlante) -> (Vec<f32>, usize) {
    let ix: HashMap<char, usize> = a.chars.iter().enumerate().map(|(i, c)| (*c, i)).collect();
    let mut d = vec![0f32; RW * RH * 4];
    let mut maxmie = 1;
    for (k, r) in righe.iter().take(RH).enumerate() {
        let r: Vec<char> = r.chars().take(MAXT).collect();
        let mia = k >= NC;
        let cl = if mia { vec![4; r.len()] } else { classi(&r) };
        let o = k * RW * 4;
        let mut x = 0.0;
        for (i, c) in r.iter().enumerate() {
            let g = ix.get(c).or(ix.get(&'?')).copied().unwrap_or(0);
            let w = a.adv[g];
            d[o + (i + 1) * 4..o + (i + 2) * 4].copy_from_slice(&[g as f32, x + w / 2.0, cl[i] as f32, w]);
            x += w;
        }
        d[o..o + 3].copy_from_slice(&[r.len().max(1) as f32, x, x + a.adv[0] * 2.0]);
        if mia { maxmie = maxmie.max(r.len()); }
    }
    (d, maxmie)
}

// ---------- caratteri ----------
/// i caratteri della pagina: il primo della lista che c'e'
pub fn carica(k: usize, file: &str) -> Vec<FontArc> {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let nomi: &[&str] = match k {
        1 => &["consola.ttf"],
        2 => &["consolab.ttf"],
        3 => &["arial.ttf"],
        4 => &["ariblk.ttf", "arialbd.ttf"],
        5 => &["times.ttf"],
        _ => &["cour.ttf"],
    };
    let leggi = |p: String| std::fs::read(p).ok().and_then(|b| FontArc::try_from_vec(b).ok());
    let mut v = Vec::new();
    if k == 6 && !file.is_empty() { v.extend(leggi(file.into())); }
    if v.is_empty() { v.extend(nomi.iter().find_map(|f| leggi(format!("{win}\\Fonts\\{f}")))); }
    // senza i caratteri di Windows: quelli dentro l'eseguibile
    if v.is_empty() { v.extend(FontArc::try_from_slice(include_bytes!("../fonts/JetBrainsMono-400.ttf")).ok()); }
    // di riserva per le lettere che mancano, come fa il browser
    for f in ["arial.ttf", "seguisym.ttf"] { v.extend(leggi(format!("{win}\\Fonts\\{f}"))); }
    v
}

const CD: usize = CEL * 2;
const INF: f64 = 1e9;
/// trasformata di distanza esatta in una dimensione (Felzenszwalb)
fn edt1(g: &mut [f64], o: usize, st: usize, f: &mut [f64; CD], v: &mut [usize; CD], z: &mut [f64; CD + 1]) {
    for i in 0..CD { f[i] = g[o + i * st]; }
    let mut k = 0;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..CD {
        loop {
            let r = v[k];
            let s = (f[q] - f[r] + (q * q) as f64 - (r * r) as f64) / (q - r) as f64 / 2.0;
            if s <= z[k] { k -= 1; continue; }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f64::INFINITY;
            break;
        }
    }
    k = 0;
    for q in 0..CD {
        while z[k + 1] < q as f64 { k += 1; }
        let r = v[k] as f64;
        g[o + q * st] = (q as f64 - r) * (q as f64 - r) + f[v[k]];
    }
}

fn atlante(id: u64, k: usize, file: &str, chars: Vec<char>) -> Atlante {
    let fonts = carica(k, file);
    let mut out = vec![0u8; LATO * LATO];
    let mut adv = Vec::with_capacity(chars.len());
    let (mut f, mut v, mut z) = ([0f64; CD], [0usize; CD], [0f64; CD + 1]);
    for (i, ch) in chars.iter().enumerate() {
        let (font, gid) = fonts.iter().map(|f| (f, f.glyph_id(*ch))).find(|x| x.1.0 != 0).unwrap_or((&fonts[0], fonts[0].glyph_id('?')));
        let upem = font.units_per_em().unwrap_or(1000.0);
        let w = font.h_advance_unscaled(gid) / upem;
        adv.push(w);
        let px = (EM * 2) as f32;
        let scale = PxScale::from(px * font.height_unscaled() / upem);
        let mut m = vec![0f64; CD * CD];
        let mut vuoto = true;
        if let Some(og) = font.outline_glyph(gid.with_scale_and_position(scale, point(CEL as f32 - w * px / 2.0, CEL as f32 + EM as f32 * 0.66))) {
            let b = og.px_bounds();
            og.draw(|x, y, c| {
                let (x, y) = (b.min.x as i32 + x as i32, b.min.y as i32 + y as i32);
                // a 256 gradini come il browser: i resti di arrotondamento nel vuoto non sono inchiostro
                let c = (c * 255.0).round() / 255.0;
                if c > 0.0 && (0..CD as i32).contains(&x) && (0..CD as i32).contains(&y) {
                    m[y as usize * CD + x as usize] = c.min(1.0) as f64;
                    vuoto = false;
                }
            });
        }
        if vuoto { continue; }
        let mut a: Vec<f64> = m.iter().map(|v| if *v >= 1.0 { 0.0 } else if *v <= 0.0 { INF } else { (0.5 - v).max(0.0).powi(2) }).collect();
        let mut b: Vec<f64> = m.iter().map(|v| if *v <= 0.0 { 0.0 } else if *v >= 1.0 { INF } else { (v - 0.5).max(0.0).powi(2) }).collect();
        for g in [&mut a, &mut b] {
            for j in 0..CD { edt1(g, j, CD, &mut f, &mut v, &mut z); }
            for j in 0..CD { edt1(g, j * CD, 1, &mut f, &mut v, &mut z); }
        }
        let (ox, oy) = (i % 16 * CEL, i / 16 * CEL);
        for y in 0..CEL {
            for x in 0..CEL {
                let j = (y * CD + x) * 2;
                let d: f64 = [j, j + 1, j + CD, j + CD + 1].iter().map(|j| b[*j].sqrt() - a[*j].sqrt()).sum();
                out[(oy + y) * LATO + ox + x] = ((d / 8.0 / RAG as f64 * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
    let mut liv = vec![out];
    for l in 1..LIV {
        let (p, n) = (&liv[l - 1], LATO >> l);
        let mut q = vec![0u8; n * n];
        for y in 0..n {
            for x in 0..n {
                let j = (y * n * 2 + x) * 2;
                q[y * n + x] = ((p[j] as u32 + p[j + 1] as u32 + p[j + n * 2] as u32 + p[j + n * 2 + 1] as u32 + 2) / 4) as u8;
            }
        }
        liv.push(q);
    }
    Atlante { id, chars, adv, liv }
}

/// il lavoro del thread, con gli atlanti gia' fatti
#[derive(Default)]
pub struct Sarto {
    atl: Vec<(usize, Arc<str>, Arc<Atlante>)>,
    n: u64,
    /// righe imposte dalle prove di confronto con la pagina
    #[cfg(test)]
    pub righe: Option<Vec<String>>,
}
impl Sarto {
    fn atlante(&mut self, font: usize, file: &Arc<str>, chars: Vec<char>) -> Arc<Atlante> {
        let file: Arc<str> = if font == 6 { file.clone() } else { "".into() };
        if let Some(i) = self.atl.iter().position(|a| a.0 == font && a.1 == file && a.2.chars == chars) {
            let a = self.atl.remove(i);
            let r = a.2.clone();
            self.atl.push(a);
            return r;
        }
        self.n += 1;
        let a = Arc::new(atlante(self.n, font, &file, chars));
        // i piu' vecchi escono: 5 MB l'uno
        if self.atl.len() >= 14 { self.atl.remove(0); }
        self.atl.push((font, file, a.clone()));
        a
    }
    pub fn fai(&mut self, ch: usize, c: Chiesto) -> Fatto {
        let fr = frasi(&c.frasi);
        #[allow(unused_mut)]
        let mut tutte = genera(c.voc, c.seme, &fr, &c.parole);
        #[cfg(test)]
        if let Some(r) = &self.righe { tutte = r.clone(); }
        tutte.extend(fr.iter().cloned());
        let mut chars: Vec<char> = (32u8..127).map(char::from).chain(EXTRA.chars()).collect();
        for c in tutte.iter().flat_map(|r| r.chars()) {
            if chars.len() >= 256 { break; }
            if !chars.contains(&c) { chars.push(c); }
        }
        let atl = self.atlante(c.font, &c.file, chars);
        let (righe, maxmie) = scrivi(&tutte, &atl);
        Fatto { ch, chiesto: c, righe, atl, nmie: fr.len(), maxmie }
    }
    /// un carattere che manca, per i canali visti finora: i preset poi non aspettano
    fn scalda(&mut self) -> bool {
        let Some(chars) = self.atl.last().map(|a| a.2.chars.clone()) else { return false };
        let Some(k) = (0..6).find(|k| !self.atl.iter().any(|a| a.0 == *k)) else { return false };
        self.n += 1;
        let a = Arc::new(atlante(self.n, k, "", chars));
        self.atl.insert(0, (k, "".into(), a));
        true
    }
}

/// avvia il thread: si manda (canale, testo), torna il testo pronto
pub fn avvia() -> (mpsc::Sender<(usize, Chiesto)>, mpsc::Receiver<Fatto>) {
    let (tx, rx) = mpsc::channel::<(usize, Chiesto)>();
    let (txf, rxf) = mpsc::channel();
    let _ = std::thread::Builder::new().name("lettere".into()).spawn(move || {
        let mut s = Sarto::default();
        let mut resta = false;
        loop {
            let primo = if resta {
                match rx.recv_timeout(std::time::Duration::from_millis(500)) {
                    Ok(x) => x,
                    Err(mpsc::RecvTimeoutError::Timeout) => { resta = s.scalda(); continue; }
                    Err(_) => return,
                }
            } else {
                let Ok(x) = rx.recv() else { return };
                x
            };
            // se si scrive in fretta conta solo l'ultimo testo di ogni canale
            let mut da = HashMap::from([primo]);
            da.extend(rx.try_iter());
            for (ch, c) in da {
                if txf.send(s.fai(ch, c)).is_err() { return; }
            }
            resta = true;
        }
    });
    (tx, rxf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chiesto(frasi: &str) -> Chiesto {
        Chiesto { font: 1, file: "".into(), voc: 0, seme: 0, frasi: frasi.into(), parole: PAROLE.into() }
    }

    #[test]
    fn frasi_e_classi() {
        assert_eq!(frasi(" uno \r\n\n\tdue\n"), ["uno", "due"]);
        let l = frasi(&"parola ".repeat(20));
        assert!(l.len() == 3 && l.iter().all(|r| r.chars().count() <= 64 && !r.starts_with(' ')), "{l:?}");
        assert_eq!(frasi(&"x".repeat(130)).iter().map(|r| r.len()).collect::<Vec<_>>(), [64, 64, 2]);
        assert_eq!(frasi(&"a\n".repeat(700)).len(), MAXF);
        let c: String = classi(&"if (map(x1) != 0.5) è;".chars().collect::<Vec<_>>()).iter().map(|k| (b'0' + k) as char).collect();
        assert_eq!(c, "1100222000003303330000");
        assert_eq!(camel("Is it a dream?"), "isItADream");
    }

    #[test]
    fn righe_e_atlante() {
        let mut s = Sarto::default();
        let f = s.fai(3, chiesto("Perché no?\nsì ☃"));
        assert_eq!((f.ch, f.nmie, f.maxmie), (3, 2, 10));
        // la frase dopo le 400 generate: lunghezza, larghezza, classe "mia"
        let o = NC * RW * 4;
        assert_eq!((f.righe[o], f.righe[o + 4 + 2]), (10.0, 4.0));
        assert!((f.righe[o + 1] - 10.0 * f.atl.adv[0]).abs() < 1e-4, "Consolas ha le lettere tutte larghe uguali");
        // la M e' piena, lo spazio vuoto, i livelli si dimezzano
        let cella = |c: char, l: usize| {
            let i = f.atl.chars.iter().position(|x| *x == c).unwrap();
            let (n, e) = (LATO >> l, CEL >> l);
            (0..e * e).map(|k| f.atl.liv[l][(i / 16 * e + k / e) * n + i % 16 * e + k % e]).max().unwrap()
        };
        assert!(cella('M', 0) > 150 && cella(' ', 0) == 0 && cella('☃', 0) > 130 && cella('M', 4) > 100);
        // dentro la O c'e' il vuoto
        let i = f.atl.chars.iter().position(|x| *x == 'O').unwrap();
        let centro = f.atl.liv[0][(i / 16 * CEL + CEL / 2) * LATO + i % 16 * CEL + CEL / 2];
        assert!(centro < 90, "{centro}");
        // stesso carattere e stesse lettere: l'atlante non si rifa'
        let g = s.fai(0, chiesto("sì ☃"));
        assert_eq!(g.atl.id, f.atl.id);
        // stesso seme = stesso testo
        assert_eq!(genera(1, 5, &[], PAROLE), genera(1, 5, &[], PAROLE));
        assert_ne!(genera(1, 5, &[], PAROLE), genera(1, 6, &[], PAROLE));
        for v in 0..5 { assert_eq!(genera(v, 1, &["ciao".into()], "").len(), NC); }
    }
}
