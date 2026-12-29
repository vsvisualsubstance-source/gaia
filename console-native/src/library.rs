//! Tracce analizzate dal motore audio: un file <id>.json per traccia nella cache di gaia-audio
//! (titolo, artista, durata, griglia, forma d'onda). La console le legge da li', sulla stessa
//! macchina del motore: niente bridge in mezzo.

use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub folder: String,
    pub bpm: f64,
    pub seconds: f64,
    /// percorso del file (relativo alla musica principale, o assoluto per le cartelle in piu')
    pub path: String,
    /// cartella musica scollegata (disco USB tolto): il brano non si carica
    pub offline: bool,
    /// analisi 3 (22/12/2026): tonalita' (ruota Camelot "8A" e nome "Am"), sicurezza 0..1, volume integrato
    pub camelot: String,
    pub key: String,
    pub key_conf: f64,
    pub lufs: Option<f64>,
}

/// tonalita' compatibili sulla ruota Camelot: stessa, ±1 con la stessa lettera, o relativa (stesso numero)
pub fn key_match(a: &str, b: &str) -> bool {
    let p = |c: &str| -> Option<(i32, char)> {
        let l = c.chars().last()?;
        (l == 'A' || l == 'B').then_some(())?;
        Some((c[..c.len() - 1].parse().ok()?, l))
    };
    match (p(a), p(b)) {
        (Some((x, la)), Some((y, lb))) => {
            let d = (x - y).rem_euclid(12);
            if la == lb { d == 0 || d == 1 || d == 11 } else { d == 0 }
        }
        _ => false,
    }
}

/// ordine della ruota per la libreria: 1A 1B 2A ... 12B, senza tonalita' in fondo
pub fn camelot_rank(c: &str) -> f64 {
    let l = c.chars().last().unwrap_or(' ');
    match c.get(..c.len().saturating_sub(1)).and_then(|n| n.parse::<f64>().ok()) {
        Some(n) if l == 'A' || l == 'B' => n * 2.0 + if l == 'B' { 1.0 } else { 0.0 },
        _ => 99.0,
    }
}

/// id valido: 16 cifre esadecimali (come lo vuole il motore)
pub fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// "Artista - Titolo myfreemp3.vip .mp3" / "12345678_Titolo_(Remix).mp3" -> (artista, titolo)
fn from_filename(path: &str) -> (String, String) {
    let file = path.rsplit('/').next().unwrap_or(path);
    let lower = file.to_lowercase();
    let mut base = [".mp3", ".flac", ".wav"].iter().find(|e| lower.ends_with(*e)).map(|e| &file[..file.len() - e.len()]).unwrap_or(file).to_string();
    // firma del sito, "(1)" delle copie scaricate due volte, prefisso numerico, trattini bassi
    while let Some(i) = base.to_lowercase().find("myfreemp3.vip") {
        base.replace_range(i..i + "myfreemp3.vip".len(), " ");
    }
    let mut b = base.trim().to_string();
    if b.ends_with(')') {
        if let Some(i) = b.rfind('(') {
            if i + 2 < b.len() && b[i + 1..b.len() - 1].chars().all(|c| c.is_ascii_digit()) {
                b = b[..i].trim_end().to_string();
            }
        }
    }
    if let Some(i) = b.find('_') {
        if i > 0 && b[..i].chars().all(|c| c.is_ascii_digit()) {
            b = b[i + 1..].to_string();
        }
    }
    let b = b.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    match b.find(" - ") {
        Some(i) if i > 0 => (b[..i].trim().to_string(), b[i + 3..].trim().to_string()),
        _ => (String::new(), b),
    }
}

/// stessa pulizia della Plancia (plancia/audio-lib.js, summary)
fn track_of(id: &str, v: &Value) -> Track {
    let path = v["path"].as_str().unwrap_or("");
    let folder = path.rsplit_once('/').map(|(f, _)| f).unwrap_or("");
    let (fa, ft) = from_filename(path);
    let artist = v["artist"].as_str().map(str::trim).filter(|a| !a.is_empty()).map(String::from).unwrap_or(fa);
    let mut title = v["title"].as_str().unwrap_or("").to_string();
    if let Some(i) = title.to_lowercase().find("myfreemp3.vip") {
        title.truncate(i);
    }
    let mut title = title.trim().to_string();
    // firma del sito tagliata a meta' in fondo al tag ("... m", "... myfreemp3.")
    if let Some(i) = title.rfind(' ') {
        let tail = title[i + 1..].to_lowercase();
        if !tail.is_empty() && "myfreemp3.vip".starts_with(&tail) {
            title = title[..i].trim().to_string();
        }
    }
    if title.is_empty() {
        title = ft.clone();
    }
    // tag "Artista - Titolo": l'artista ha gia' la sua riga
    if !artist.is_empty() && title.to_lowercase().starts_with(&format!("{} - ", artist.to_lowercase())) {
        title = title[artist.len() + 3..].to_string();
    }
    // tag ID3v1 tagliato a 30 caratteri: se e' l'inizio del titolo del nome file, vale quello intero
    if ft.to_lowercase().starts_with(&title.to_lowercase()) && ft.len() > title.len() {
        title = ft;
    }
    Track {
        id: id.to_string(),
        title,
        artist,
        folder: folder.to_string(),
        bpm: v["grid"]["bpm"].as_f64().unwrap_or(0.0),
        seconds: v["seconds"].as_f64().unwrap_or(0.0),
        path: path.to_string(),
        offline: false,
        camelot: v["key"]["camelot"].as_str().unwrap_or("").to_string(),
        key: v["key"]["name"].as_str().unwrap_or("").to_string(),
        key_conf: v["key"]["confidence"].as_f64().unwrap_or(0.0),
        lufs: v["lufs"].as_f64(),
    }
}

/// libreria dal bridge della Plancia (/api/audio/library): titoli gia' puliti, cartelle musica in piu'
pub fn from_bridge(v: &Value) -> Vec<Track> {
    v["tracks"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    let id = t["id"].as_str()?;
                    valid_id(id).then(|| Track {
                        id: id.to_string(),
                        title: t["title"].as_str().unwrap_or("").to_string(),
                        artist: t["artist"].as_str().unwrap_or("").to_string(),
                        folder: t["folder"].as_str().unwrap_or("").to_string(),
                        bpm: t["bpm"].as_f64().unwrap_or(0.0),
                        seconds: t["seconds"].as_f64().unwrap_or(0.0),
                        path: t["path"].as_str().unwrap_or("").to_string(),
                        offline: t["offline"].as_bool().unwrap_or(false),
                        camelot: t["camelot"].as_str().unwrap_or("").to_string(),
                        key: t["key"].as_str().unwrap_or("").to_string(),
                        key_conf: t["key_conf"].as_f64().unwrap_or(0.0),
                        lufs: t["lufs"].as_f64(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// dati di una traccia caricata su un deck: forme d'onda e griglia
pub struct Loaded {
    pub track: Track,
    pub overview: Vec<u8>,
    /// dettaglio pronto da disegnare (vedi Wave)
    pub wave: Wave,
    pub first_beat: f64,
    /// griglia affidabile (bloccata o confidenza >= 0,4, come nel motore)
    pub grid_ok: bool,
}

/// Forma d'onda di dettaglio come la Plancia (auWave): `rate` punti al secondo, 4 valori a punto
/// [basse, medie, alte, tutto] 0..1 pronti da disegnare. Analisi 3: file <id>.wave a 150 punti/s,
/// byte in radice (255*sqrt del picco); prima: detail_b64 nel JSON a 50 punti/s, 3 byte lineari.
/// Scala della traccia: i picchi forti (98° percentile) al bordo, poi curva ^0,7
#[derive(Default)]
pub struct Wave {
    pub rate: f64,
    pub n: usize,
    pub v: Vec<f32>,
}

/// curva della scala (come AU_WCURVE della Plancia)
const WCURVE: f32 = 0.7;

impl Wave {
    /// da valori lineari (4 a punto)
    fn from_linear(rate: f64, lin: Vec<f32>) -> Wave {
        let n = lin.len() / 4;
        let mut pk: Vec<f32> = (0..n).step_by((n / 4000).max(1)).map(|i| lin[i * 4 + 3]).collect();
        pk.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let r = pk.get(pk.len() * 98 / 100).copied().unwrap_or(1.0).max(0.05);
        Wave { rate, n, v: lin.iter().map(|x| (x / r).min(1.0).powf(WCURVE)).collect() }
    }

    /// file <id>.wave dell'analisi 3: "GWV1", punti/s, punti, poi 4 byte a punto
    pub fn from_file(b: &[u8]) -> Option<Wave> {
        if b.len() < 12 || &b[..4] != b"GWV1" {
            return None;
        }
        let rate = u32::from_le_bytes(b[4..8].try_into().ok()?) as f64;
        let n = (u32::from_le_bytes(b[8..12].try_into().ok()?) as usize).min((b.len() - 12) / 4);
        Some(Wave::from_linear(rate, b[12..12 + n * 4].iter().map(|&x| (x as f32 / 255.0).powi(2)).collect()))
    }

    /// dettaglio vecchio: 3 byte lineari a punto, 50 punti/s (il "tutto" e' la somma delle bande)
    pub fn from_old(d: &[u8]) -> Wave {
        let lin = d.chunks_exact(3).flat_map(|c| {
            let (l, m, h) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
            [l, m, h, (l + m + h).min(1.0)]
        });
        Wave::from_linear(50.0, lin.collect())
    }

    /// valori fra ta e tb secondi: [0..3] il massimo dei punti dentro (o la retta fra due punti a zoom
    /// stretto), [4..6] la media delle bande per il colore. None fuori dalla traccia
    pub fn at(&self, ta: f64, tb: f64) -> Option<[f32; 7]> {
        let (fa, fb) = (ta * self.rate, tb * self.rate);
        if fb < 0.0 || fa >= self.n as f64 - 1.0 || self.n < 2 {
            return None;
        }
        let mut o = [0f32; 7];
        let (ia, ib) = (fa.ceil() as i64, fb.floor() as i64);
        if ib >= ia {
            let (a, b) = (ia.max(0) as usize, (ib as usize).min(self.n - 1));
            for i in a..=b {
                for j in 0..4 {
                    let x = self.v[i * 4 + j];
                    o[j] = o[j].max(x);
                    if j < 3 {
                        o[4 + j] += x;
                    }
                }
            }
            for j in 4..7 {
                o[j] /= (b - a + 1) as f32;
            }
        } else {
            let c = (fa + fb) / 2.0;
            let i = (c.floor().max(0.0) as usize).min(self.n - 1);
            let u = (c - i as f64).clamp(0.0, 1.0) as f32;
            let k = (i + 1).min(self.n - 1);
            for j in 0..4 {
                o[j] = self.v[i * 4 + j] * (1.0 - u) + self.v[k * 4 + j] * u;
            }
            for j in 0..3 {
                o[4 + j] = o[j];
            }
        }
        Some(o)
    }
}

/// vista della forma d'onda: RGB (colori dalle frequenze) o 3 bande sovrapposte
pub static WAVE_3B: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// colore RGB dalle medie delle bande: energia (riportata in lineare) di basse rosse, medie verdi,
/// alte blu (un po' spinte); dove ci sono tutte e tre un po' di bianco. dim = parte gia' suonata
fn rgb_of(p: &[f32; 7], dim: bool) -> [u8; 3] {
    let e = |x: f32| x.powf(2.0 / WCURVE);
    let (l, m, h) = (e(p[4]), e(p[5]), e(p[6]) * 1.8);
    let mx = l.max(m).max(h).max(1e-6);
    let w = l.min(m).min(h) / mx * 0.5;
    let k = if dim { 0.5 } else { 1.0 } * 255.0;
    [((l / mx * (1.0 - w) + w) * k) as u8, ((m / mx * (1.0 - w) + w) * k) as u8, ((h / mx * (1.0 - w) + w) * k) as u8]
}

const B3: [[[u8; 3]; 2]; 3] = [[[29, 79, 138], [47, 127, 220]], [[138, 96, 32], [255, 178, 62]], [[136, 136, 136], [255, 255, 255]]];
const B3_H: [f32; 3] = [0.95, 0.75, 0.55];

/// una colonna della forma d'onda attorno a yc (mezza altezza half): pieno in mezzo, i due pixel del
/// bordo sfumati (mezzo pixel). Interi e copia diretta: ogni frame sono ~300 mila pixel per deck
fn span_col(px: &mut [u8], w: usize, h: usize, x: usize, y0: f32, y1: f32, rgb: [u8; 3]) {
    let (a, b) = (y0.max(0.0), y1.min(h as f32));
    if b <= a {
        return;
    }
    let (ia, ib) = (a.floor() as usize, (b.ceil() as usize).min(h));
    let full = [rgb[0], rgb[1], rgb[2], 255];
    for y in ia..ib {
        let cov = (b.min(y as f32 + 1.0) - a.max(y as f32)).clamp(0.0, 1.0);
        let i = (y * w + x) * 4;
        if cov >= 0.999 {
            px[i..i + 4].copy_from_slice(&full);
        } else {
            let k = (cov * 256.0) as u32;
            for j in 0..3 {
                px[i + j] = ((px[i + j] as u32 * (256 - k) + rgb[j] as u32 * k) >> 8) as u8;
            }
            px[i + 3] = 255;
        }
    }
}

fn wave_col(px: &mut [u8], w: usize, h: usize, x: usize, p: &[f32; 7], three: bool, dim: bool, yc: f32, half: f32) {
    if three {
        for b in 0..3 {
            let hh = (p[b] * half * B3_H[b]).max(0.5);
            span_col(px, w, h, x, yc - hh, yc + hh, B3[b][if dim { 0 } else { 1 }]);
        }
    } else {
        let hh = (p[3] * half * 0.95).max(0.5);
        span_col(px, w, h, x, yc - hh, yc + hh, rgb_of(p, dim));
    }
}

pub fn read(cache: &Path, id: &str) -> Option<Loaded> {
    if !valid_id(id) {
        return None;
    }
    let v: Value = serde_json::from_str(&std::fs::read_to_string(cache.join(format!("{id}.json"))).ok()?).ok()?;
    let overview = v["wave"]["overview"].as_array().map(|a| a.iter().map(|x| x.as_u64().unwrap_or(0).min(255) as u8).collect()).unwrap_or_default();
    // analisi 3: dettaglio nel file <id>.wave; senza, quello vecchio nel JSON
    let wave = (v["wave"]["hires"].as_u64().unwrap_or(0) > 0)
        .then(|| std::fs::read(cache.join(format!("{id}.wave"))).ok().and_then(|b| Wave::from_file(&b)))
        .flatten()
        .unwrap_or_else(|| Wave::from_old(&v["wave"]["detail_b64"].as_str().map(b64).unwrap_or_default()));
    let conf = v["grid"]["confidence"].as_f64().unwrap_or(0.0);
    let locked = v["locked"].as_bool().unwrap_or(false);
    Some(Loaded { track: track_of(id, &v), overview, wave, first_beat: v["grid"]["first_beat"].as_f64().unwrap_or(0.0), grid_ok: locked || conf >= 0.4 })
}

/// base64 standard (quello del motore), caratteri sconosciuti ignorati
pub fn b64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for v in s.bytes().filter_map(val) {
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

/// forma d'onda di dettaglio attorno a `pos` (al centro), `span` secondi su `w` pixel, come la
/// Plancia: RGB o 3 bande (WAVE_3B); a sinistra (gia' suonato) piu' scuro; griglia
/// dei battiti (battuta piu' chiara, rossa se incerta); cue (rosso) e hot cue (verde) in alto
pub struct DetailCtx<'a> {
    pub l: &'a Loaded,
    pub pos: f64,
    pub span: f64,
    pub bpm: f64,
    pub cue: f64,
    pub hot: &'a [f64],
    pub head: [u8; 3],
    /// Ingresso e Uscita (points.rs): secondi e colore
    pub pt: Option<[(f64, [u8; 3]); 2]>,
    /// battiti dell'altro deck in onda portati su questa traccia: scarto di fase in secondi (come
    /// la Plancia, tacche azzurre in basso; a fase giusta coincidono con la griglia)
    pub ticks: Option<f64>,
}

#[cfg(test)]
pub fn detail_rgba(c: &DetailCtx, w: usize, h: usize) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 4];
    detail_into(c, w, h, &mut px);
    px
}

/// come detail_rgba, scrivendo in un buffer RGBA gia' pronto (w * h * 4 byte)
pub fn detail_into(c: &DetailCtx, w: usize, h: usize, px: &mut [u8]) {
    let put = |px: &mut [u8], x: usize, y0: usize, y1: usize, rgb: [u8; 3], a: u8| {
        let px4 = [rgb[0], rgb[1], rgb[2], 255];
        for y in y0.min(h)..y1.min(h) {
            let i = (y * w + x) * 4;
            if a == 255 {
                px[i..i + 4].copy_from_slice(&px4);
                continue;
            }
            let k = a as u32;
            for j in 0..3 {
                px[i + j] = ((px[i + j] as u32 * (255 - k) + rgb[j] as u32 * k) / 255) as u8;
            }
            px[i + 3] = 255;
        }
    };
    // fondo
    for p in px.chunks_exact_mut(4) {
        p.copy_from_slice(&[17, 20, 25, 255]);
    }
    let t0 = c.pos - c.span / 2.0;
    let pps = w as f64 / c.span;
    let mid = h as f32 / 2.0;
    let three = WAVE_3B.load(std::sync::atomic::Ordering::Relaxed);
    for x in 0..w {
        // punti che cadono nella colonna: il massimo, cosi' a zoom largo non si perdono i colpi
        let ta = t0 + x as f64 / pps;
        if let Some(p) = c.l.wave.at(ta, ta + 1.0 / pps) {
            wave_col(px, w, h, x, &p, three, x < w / 2, mid, mid);
        }
    }
    // griglia dei battiti
    if c.bpm > 0.0 {
        let p = 60.0 / c.bpm;
        let mut k = ((t0 - c.l.first_beat) / p).ceil() as i64;
        loop {
            let t = c.l.first_beat + k as f64 * p;
            if t > t0 + c.span {
                break;
            }
            let x = ((t - t0) * pps) as i64;
            if x >= 0 && (x as usize) < w {
                let bar = k.rem_euclid(4) == 0;
                let (rgb, a) = if !c.l.grid_ok { ([255, 93, 93], 90) } else if bar { ([255, 255, 255], 190) } else { ([255, 255, 255], 56) };
                put(px, x as usize, 0, h, rgb, a);
                if bar && c.l.grid_ok && (x as usize) + 1 < w {
                    put(px, x as usize + 1, 0, h, rgb, a);
                }
            }
            k += 1;
        }
    }
    if let (Some(sh), true) = (c.ticks, c.bpm > 0.0 && c.l.grid_ok) {
        let p = 60.0 / c.bpm;
        let mut j = ((t0 - c.l.first_beat - sh) / p).ceil() as i64;
        loop {
            let t = c.l.first_beat + j as f64 * p + sh;
            if t > t0 + c.span {
                break;
            }
            let x = ((t - t0) * pps) as i64;
            for xx in [x - 1, x] {
                if xx >= 0 && (xx as usize) < w {
                    put(px, xx as usize, h * 78 / 100, h, [63, 224, 208], 255);
                }
            }
            j += 1;
        }
    }
    // Ingresso e Uscita: riga intera, con il piede verso la parte che suona
    for (q, &(t, rgb)) in c.pt.iter().flatten().enumerate() {
        let x = ((t - t0) * pps).round() as i64;
        for dx in 0..12i64 {
            let xx = if q == 0 { x + dx } else { x - dx };
            if xx >= 0 && (xx as usize) < w {
                put(px, xx as usize, if dx < 2 { 0 } else { h.saturating_sub(6) }, h, rgb, 255);
            }
        }
    }
    // cue e hot cue: triangoli in alto
    let mark = |px: &mut [u8], t: f64, rgb: [u8; 3]| {
        let xc = (t - t0) * pps;
        for dy in 0..9usize {
            let half = (9 - dy) as f64 * 0.67;
            let (xa, xb) = ((xc - half).round() as i64, (xc + half).round() as i64);
            for x in xa.max(0)..=xb.min(w as i64 - 1) {
                put(px, x as usize, dy, dy + 1, rgb, 255);
            }
        }
    };
    mark(px, c.cue, [255, 93, 93]);
    for &t in c.hot {
        mark(px, t, [79, 209, 139]);
    }
    // testina al centro, col colore del deck
    let xc = w / 2;
    for x in xc.saturating_sub(1)..(xc + 1).min(w) {
        put(px, x, 0, h, c.head, 255);
    }
}

/// tutte le tracce analizzate, in ordine di cartella e titolo
pub fn scan(cache: &Path) -> Vec<Track> {
    let mut out: Vec<Track> = std::fs::read_dir(cache)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let id = name.strip_suffix(".json")?;
                    if !valid_id(id) {
                        return None; // .cues.json, devices.json, playlists.json...
                    }
                    let v: Value = serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok()?;
                    v["path"].as_str()?;
                    Some(track_of(id, &v))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.folder.to_lowercase().cmp(&b.folder.to_lowercase()).then(a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    out
}

/// filtro della ricerca: tutte le parole devono comparire in titolo, artista o cartella
pub fn matches(t: &Track, q: &str) -> bool {
    let hay = format!("{} {} {}", t.title, t.artist, t.folder).to_lowercase();
    q.split_whitespace().all(|w| hay.contains(&w.to_lowercase()))
}

/// forma d'onda intera (picchi 0..255) -> immagine RGBA w x h, specchiata attorno al centro
pub fn wave_rgba(over: &[u8], w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 4];
    if over.is_empty() {
        return px;
    }
    let mid = h as f32 / 2.0;
    // i brani masterizzati stanno quasi sempre al massimo: si allarga la fascia fra il piu' basso
    // e il piu' alto, cosi' si vedono pause, break e drop
    let (lo, hi) = (*over.iter().min().unwrap_or(&0) as f32, *over.iter().max().unwrap_or(&255) as f32);
    let span = (hi - lo).max(1.0);
    for x in 0..w {
        // picco massimo dei punti che cadono in questa colonna
        let a = x * over.len() / w;
        let b = ((x + 1) * over.len() / w).max(a + 1).min(over.len());
        let p = 0.12 + 0.88 * ((over[a..b].iter().copied().max().unwrap_or(0) as f32 - lo) / span).powf(1.5);
        let half = (p * mid).max(0.5);
        for y in 0..h {
            if (y as f32 + 0.5 - mid).abs() <= half {
                let i = (y * w + x) * 4;
                px[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    }
    px
}

/// passo della griglia sulla traccia intera: ogni battuta (4 battiti) se c'e' spazio, se no ogni
/// frase (16, 32, 64, 128 battiti), cosi' le righe non diventano un muro. `ppb` = pixel per battito
pub fn overview_step(ppb: f64) -> u32 {
    [4u32, 16, 32, 64, 128].into_iter().find(|s| *s as f64 * ppb >= 10.0).unwrap_or(256)
}

/// traccia intera con la griglia: righe ogni `overview_step` battiti, piu' chiare ogni 4 passi;
/// rosse se la griglia e' incerta (come nel dettaglio)
/// Panoramica della traccia intera: per colonna la MEDIA dei punti (il massimo su 2-3 s fa un muro
/// pieno), poi stirata fra le parti piu' piane (3° percentile) e le piu' forti: si vedono stacchi e drop
fn over_cols(wv: &Wave, w: usize, secs: f64) -> Vec<[f32; 7]> {
    let mut cols = vec![[0f32; 7]; w];
    for (x, c) in cols.iter_mut().enumerate() {
        let fa = x as f64 / w as f64 * secs * wv.rate;
        let fb = (x + 1) as f64 / w as f64 * secs * wv.rate;
        let a = fa.floor().max(0.0) as usize;
        if a >= wv.n {
            continue;
        }
        let b = (fb.ceil() as usize).max(a + 1).min(wv.n);
        for i in a..b {
            for j in 0..4 {
                c[j] += wv.v[i * 4 + j];
            }
        }
        for j in 0..4 {
            c[j] /= (b - a) as f32;
        }
        for j in 0..3 {
            c[4 + j] = c[j];
        }
    }
    let mut m: Vec<f32> = cols.iter().map(|c| c[3]).collect();
    m.sort_by(|a, b| a.total_cmp(b));
    let lo = m.get(m.len() * 3 / 100).copied().unwrap_or(0.0);
    let hi = m.last().copied().unwrap_or(1.0).max(lo + 0.05);
    for c in cols.iter_mut() {
        let v = c[3];
        if v <= 0.0 {
            continue;
        }
        let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
        let hh = 0.1 + 0.9 * t.powf(1.5);
        for j in 0..3 {
            c[j] = (c[j] * hh / v).min(1.0);
        }
        c[3] = hh;
    }
    cols
}

pub fn overview_rgba(l: &Loaded, w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
    // colorata come il dettaglio (RGB o 3 bande); senza dettaglio la panoramica a un colore
    let mut px = if l.wave.n > 1 {
        let mut px = vec![0u8; w * h * 4];
        let secs = if l.track.seconds > 0.0 { l.track.seconds } else { l.wave.n as f64 / l.wave.rate };
        let three = WAVE_3B.load(std::sync::atomic::Ordering::Relaxed);
        for (x, p) in over_cols(&l.wave, w, secs).iter().enumerate() {
            if p[3] > 0.0 {
                wave_col(&mut px, w, h, x, p, three, false, h as f32 / 2.0, h as f32 / 2.0);
            }
        }
        px
    } else {
        wave_rgba(&l.overview, w, h, rgb)
    };
    let secs = l.track.seconds;
    if l.track.bpm <= 0.0 || secs <= 0.0 {
        return px;
    }
    let p = 60.0 / l.track.bpm;
    let ppb = w as f64 * p / secs;
    let step = overview_step(ppb);
    let mut k = (-l.first_beat / p).ceil() as i64; // primo battito dentro la traccia
    k = k.div_euclid(step as i64) * step as i64;
    loop {
        let t = l.first_beat + k as f64 * p;
        if t > secs {
            break;
        }
        let x = (t / secs * w as f64) as i64;
        if t >= 0.0 && x >= 0 && (x as usize) < w {
            let strong = k.rem_euclid(step as i64 * 4) == 0;
            let (c, a): ([u8; 3], u32) = if !l.grid_ok { ([255, 93, 93], 110) } else if strong { ([255, 255, 255], 170) } else { ([255, 255, 255], 70) };
            for y in 0..h {
                let i = (y * w + x as usize) * 4;
                if px[i + 3] == 0 {
                    // fondo trasparente: la riga da sola, semitrasparente
                    px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], a as u8]);
                } else {
                    for j in 0..3 {
                        px[i + j] = ((px[i + j] as u32 * (255 - a) + c[j] as u32 * a) / 255) as u8;
                    }
                }
            }
        }
        k += step as i64;
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titolo_cartella_e_filtro() {
        let v: Value = serde_json::json!({"path": "BEAT 1024/Artista - Brano (Mix).mp3", "title": null, "artist": "Steve", "seconds": 300.5, "grid": {"bpm": 128.0}});
        let t = track_of("00c78a5a9b75f547", &v);
        assert_eq!((t.title.as_str(), t.folder.as_str(), t.bpm), ("Brano (Mix)", "BEAT 1024", 128.0));
        // tag ID3v1 tagliato e firma del sito: vale il nome del file
        let v: Value = serde_json::json!({"path": "BEAT 0225/Baldo, Third Son - Highways for Daze (Original Mix) myfreemp3.vip .mp3", "title": "Baldo, Third Son - Highways fo", "artist": null});
        let t2 = track_of("00c78a5a9b75f547", &v);
        assert_eq!((t2.artist.as_str(), t2.title.as_str()), ("Baldo, Third Son", "Highways for Daze (Original Mix)"));
        assert_eq!(from_filename("x/12345678_Un_Brano_(1).mp3"), (String::new(), "Un Brano".to_string()));
        assert!(matches(&t, "beat steve"));
        assert!(!matches(&t, "techno"));
        assert!(valid_id("00c78a5a9b75f547") && !valid_id("devices") && !valid_id("../../x"));
    }

    #[test]
    fn base64_del_motore() {
        assert_eq!(b64("TWFu"), b"Man");
        assert_eq!(b64("TWE="), b"Ma");
        assert_eq!(b64("AAEC/w=="), vec![0, 1, 2, 255]);
    }

    #[test]
    fn dettaglio_centrato_con_griglia() {
        // 10 s di dettaglio pieno sulle basse, griglia a 120 bpm da 0
        WAVE_3B.store(true, std::sync::atomic::Ordering::Relaxed);
        let l = Loaded { track: Track::default(), overview: vec![], wave: Wave::from_old(&[255u8, 0, 0].repeat(500)), first_beat: 0.0, grid_ok: true };
        let c = DetailCtx { l: &l, pt: None, pos: 5.0, span: 4.0, bpm: 120.0, cue: 5.0, hot: &[], head: [1, 2, 3], ticks: None };
        let px = detail_rgba(&c, 400, 40);
        let at = |x: usize, y: usize| { let i = (y * 400 + x) * 4; [px[i], px[i + 1], px[i + 2]] };
        assert_eq!(at(200, 20), [1, 2, 3], "testina al centro");
        // fuori dalla riga centrale (dove medie e alte a zero lasciano un filo) e fuori dai battiti (ogni 50 px)
        assert_eq!(at(320, 10), [47, 127, 220], "basse non ancora suonate");
        assert_eq!(at(60, 10), [29, 79, 138], "gia' suonato piu' scuro");
        assert_eq!(at(200, 0), [1, 2, 3]);
        // battito a 4.5 s: x = (4.5 - 3) * 100 = 150, linea chiara sopra il blu
        assert_ne!(at(150, 10), [29, 79, 138]);
    }

    #[test]
    fn griglia_sulla_traccia_intera() {
        // 120 bpm = 0,5 s a battito; 400 s su 800 px = 1 px a battito: ogni battuta sarebbe 4 px, troppo fitta
        assert_eq!(overview_step(1.0), 16);
        assert_eq!(overview_step(3.0), 4);
        assert_eq!(overview_step(0.1), 128);
        let l = Loaded { track: Track { bpm: 120.0, seconds: 400.0, ..Default::default() }, overview: vec![0; 1000], wave: Wave::default(), first_beat: 0.0, grid_ok: true };
        let px = overview_rgba(&l, 800, 10, [1, 2, 3]);
        // righe ogni 16 battiti = 8 s = 16 px; la prima (x 0) e' una frase forte
        let a = |x: usize| px[(0 * 800 + x) * 4 + 3];
        assert_eq!((a(0), a(16), a(8)), (170, 70, 0));
    }

    #[test]
    fn onda_fine_e_colori() {
        // file dell'analisi 3: 150 punti/s; 1 s di sole basse poi 1 s di sole alte
        let mut b = b"GWV1".to_vec();
        b.extend_from_slice(&150u32.to_le_bytes());
        b.extend_from_slice(&300u32.to_le_bytes());
        for i in 0..300 {
            b.extend_from_slice(if i < 150 { &[200, 10, 0, 200] } else { &[0, 10, 200, 200] });
        }
        let w = Wave::from_file(&b).unwrap();
        assert_eq!((w.rate, w.n), (150.0, 300));
        let p = w.at(0.5, 0.51).unwrap();
        assert!((p[3] - 1.0).abs() < 1e-3, "picchi forti al bordo: {}", p[3]);
        let (lo, hi) = (rgb_of(&p, false), rgb_of(&w.at(1.5, 1.51).unwrap(), false));
        assert!(lo[0] > 200 && lo[2] < 40, "basse rosse {lo:?}");
        assert!(hi[2] > 200 && hi[0] < 40, "alte blu {hi:?}");
        // zoom stretto: fra due punti la retta, niente scalini
        let q = w.at(0.0, 0.001).unwrap();
        assert!(q[3] > 0.9);
        assert!(Wave::from_file(b"XXXX00000000").is_none());
        assert!(key_match("8A", "9A") && key_match("8A", "8B") && key_match("12A", "1A") && !key_match("8A", "9B") && !key_match("8A", ""));
        assert_eq!((camelot_rank("1A"), camelot_rank("12B"), camelot_rank("")), (2.0, 25.0, 99.0));
    }

    #[test]
    fn forma_d_onda() {
        let px = wave_rgba(&[0, 255, 0, 255], 4, 10, [1, 2, 3]);
        // colonna 1 piena, colonna 0 solo la fascia minima al centro
        let at = |x: usize, y: usize| px[(y * 4 + x) * 4 + 3];
        assert_eq!((at(1, 0), at(1, 9)), (255, 255));
        assert_eq!((at(0, 0), at(0, 9)), (0, 0));
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    #[test]
    #[ignore]
    fn tempo_dettaglio() {
        let mut b = b"GWV1".to_vec();
        b.extend_from_slice(&150u32.to_le_bytes());
        b.extend_from_slice(&45000u32.to_le_bytes());
        let mut s = 1u32;
        for _ in 0..45000 * 4 { s = s.wrapping_mul(1664525).wrapping_add(1013904223); b.push((s >> 24) as u8); }
        let l = Loaded { track: Track { bpm: 128.0, seconds: 300.0, ..Default::default() }, overview: vec![], wave: Wave::from_file(&b).unwrap(), first_beat: 0.0, grid_ok: true };
        for three in [false, true] {
            WAVE_3B.store(three, std::sync::atomic::Ordering::Relaxed);
            let mut px = vec![0u8; 1800 * 160 * 4];
            let t = std::time::Instant::now();
            for i in 0..100 {
                let c = DetailCtx { l: &l, pt: None, pos: 60.0 + i as f64 * 0.01, span: 8.0, bpm: 128.0, cue: 0.0, hot: &[], head: [1, 2, 3], ticks: None };
                detail_into(&c, 1800, 160, &mut px);
            }
            println!("3b={three}: {:.2} ms a frame", t.elapsed().as_secs_f64() * 10.0);
        }
    }
}
