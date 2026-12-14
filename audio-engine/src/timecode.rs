//! Timecode per l'orologio dello show (14/12/2026, docs/da-fare-show.md voce 1).
//!
//! L'orologio (clock.rs) puo' INSEGUIRE un timecode esterno invece di andare da solo:
//!   - MTC: quarter frame (F1 xx) e full frame (SysEx F0 7F .. 01 01 hh mm ss ff F7) da una porta MIDI;
//!   - LTC: il segnale SMPTE audio (biphase mark, 80 bit per frame) da un ingresso audio;
//!   - Art-Net timecode (OpTimeCode 0x9700) sulla UDP 6454.
//! Qui c'e' la parte pura (decodifica, codifica per prove e generazione, logica d'inseguimento),
//! senza I/O: i thread che leggono MIDI, audio e rete stanno in tc_io.rs.

/// frequenza del timecode
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fps {
    F24,
    F25,
    /// 29,97 drop frame
    F2997,
    F30,
}

impl Fps {
    /// frame per secondo nominali (contatore dei frame)
    pub fn nominal(self) -> u32 {
        match self {
            Fps::F24 => 24,
            Fps::F25 => 25,
            Fps::F2997 | Fps::F30 => 30,
        }
    }
    /// frame per secondo veri
    pub fn rate(self) -> f64 {
        match self {
            Fps::F24 => 24.0,
            Fps::F25 => 25.0,
            Fps::F2997 => 30000.0 / 1001.0,
            Fps::F30 => 30.0,
        }
    }
    /// codice a 2 bit di MTC e Art-Net: 0=24, 1=25, 2=29,97df, 3=30
    pub fn from_code(c: u8) -> Fps {
        match c & 3 {
            0 => Fps::F24,
            1 => Fps::F25,
            2 => Fps::F2997,
            _ => Fps::F30,
        }
    }
    pub fn code(self) -> u8 {
        match self {
            Fps::F24 => 0,
            Fps::F25 => 1,
            Fps::F2997 => 2,
            Fps::F30 => 3,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Fps::F24 => "24",
            Fps::F25 => "25",
            Fps::F2997 => "29.97df",
            Fps::F30 => "30",
        }
    }
    pub fn parse(s: &str) -> Option<Fps> {
        match s.trim().to_lowercase().as_str() {
            "24" => Some(Fps::F24),
            "25" => Some(Fps::F25),
            "29.97" | "29.97df" | "2997" | "df" => Some(Fps::F2997),
            "30" => Some(Fps::F30),
            _ => None,
        }
    }
}

/// un timecode ore:minuti:secondi:frame
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tc {
    pub h: u8,
    pub m: u8,
    pub s: u8,
    pub f: u8,
    pub fps: Fps,
}

impl Tc {
    pub fn valid(&self) -> bool {
        self.h < 24 && self.m < 60 && self.s < 60 && (self.f as u32) < self.fps.nominal()
    }

    /// numero del frame dall'inizio (con i salti del drop frame)
    pub fn frame_number(&self) -> u64 {
        let n = self.fps.nominal() as u64;
        let base = ((self.h as u64 * 3600) + self.m as u64 * 60 + self.s as u64) * n + self.f as u64;
        if self.fps == Fps::F2997 {
            let mins = self.h as u64 * 60 + self.m as u64;
            base - 2 * (mins - mins / 10)
        } else {
            base
        }
    }

    pub fn seconds(&self) -> f64 {
        self.frame_number() as f64 / self.fps.rate()
    }

    /// il frame che contiene questo istante (secondi >= 0, sotto le 24 ore)
    pub fn from_seconds(secs: f64, fps: Fps) -> Tc {
        let day = 86400.0;
        let secs = secs.rem_euclid(day);
        Tc::from_frames((secs * fps.rate() + 1e-6).floor() as u64, fps)
    }

    /// dal numero del frame contato dall'inizio (inverso di frame_number)
    pub fn from_frames(n: u64, fps: Fps) -> Tc {
        let mut n = n;
        if fps == Fps::F2997 {
            // da frame contati a etichetta: si rimettono i frame saltati (2 al minuto, non ogni 10)
            let d = n / 17982;
            let m = n % 17982;
            n += 18 * d + if m < 2 { 0 } else { 2 * ((m - 2) / 1798) };
        }
        let nom = fps.nominal() as u64;
        Tc {
            f: (n % nom) as u8,
            s: ((n / nom) % 60) as u8,
            m: ((n / (nom * 60)) % 60) as u8,
            h: ((n / (nom * 3600)) % 24) as u8,
            fps,
        }
    }

    pub fn text(&self) -> String {
        let sep = if self.fps == Fps::F2997 { ';' } else { ':' };
        format!("{:02}:{:02}:{:02}{sep}{:02}", self.h, self.m, self.s, self.f)
    }
}

/// una lettura del timecode: `secs` = istante del timecode quando e' arrivata la lettura
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub tc: Tc,
    pub secs: f64,
    /// true per le letture "ferme" (MTC full frame = locate): non dicono che il tempo corre
    pub locate: bool,
}

/// scarto "hh:mm:ss:ff" o secondi: i frame si contano con il fps della lettura
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Offset {
    pub secs: f64,
    pub frames: f64,
}

impl Offset {
    pub fn parse(s: &str) -> Option<Offset> {
        let s = s.trim();
        if s.is_empty() {
            return Some(Offset::default());
        }
        if let Ok(x) = s.parse::<f64>() {
            return Some(Offset { secs: x, frames: 0.0 });
        }
        let neg = s.starts_with('-');
        let parts: Vec<&str> = s.trim_start_matches('-').split([':', ';', '.']).collect();
        if !(3..=4).contains(&parts.len()) {
            return None;
        }
        let n: Vec<f64> = parts.iter().map(|p| p.trim().parse::<f64>().ok()).collect::<Option<_>>()?;
        let secs = n[0] * 3600.0 + n[1] * 60.0 + n[2];
        let frames = n.get(3).copied().unwrap_or(0.0);
        let k = if neg { -1.0 } else { 1.0 };
        Some(Offset { secs: secs * k, frames: frames * k })
    }
    pub fn at(&self, fps: Fps) -> f64 {
        self.secs + self.frames / fps.rate()
    }
    #[allow(dead_code)] // per le prove e le interfacce
    pub fn text(&self) -> String {
        if self.frames == 0.0 && self.secs.fract() != 0.0 {
            return format!("{}", self.secs);
        }
        let neg = self.secs < 0.0 || self.frames < 0.0;
        let s = self.secs.abs().round() as u64;
        let f = self.frames.abs().round() as u64;
        format!("{}{:02}:{:02}:{:02}:{:02}", if neg { "-" } else { "" }, s / 3600, s / 60 % 60, s % 60, f)
    }
}

/* ---------------------------------------------------------------- MTC */

/// decodifica MTC: quarter frame e full frame
#[derive(Default)]
pub struct MtcDecoder {
    pieces: [u8; 8],
    seen: u8,
}

impl MtcDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// un messaggio MIDI -> una lettura quando c'e' un timecode completo
    pub fn feed(&mut self, msg: &[u8]) -> Option<Reading> {
        match msg {
            [0xF1, d, ..] => {
                let piece = (d >> 4) & 7;
                if piece == 0 {
                    self.seen = 0;
                }
                self.pieces[piece as usize] = d & 0x0F;
                self.seen |= 1 << piece;
                if piece != 7 || self.seen != 0xFF {
                    return None;
                }
                self.seen = 0;
                let p = &self.pieces;
                let fps = Fps::from_code((p[7] >> 1) & 3);
                let tc = Tc { f: p[0] | (p[1] & 1) << 4, s: p[2] | (p[3] & 3) << 4, m: p[4] | (p[5] & 3) << 4, h: p[6] | (p[7] & 1) << 4, fps };
                if !tc.valid() {
                    return None;
                }
                // gli 8 quarti coprono 2 frame: il timecode e' quello del primo quarto, l'ultimo
                // arriva 7/4 di frame dopo
                Some(Reading { tc, secs: tc.seconds() + 1.75 / fps.rate(), locate: false })
            }
            [0xF0, 0x7F, _, 0x01, 0x01, hr, mn, sc, fr, ..] => {
                let fps = Fps::from_code((hr >> 5) & 3);
                let tc = Tc { h: hr & 0x1F, m: *mn, s: *sc, f: *fr, fps };
                self.seen = 0;
                tc.valid().then(|| Reading { tc, secs: tc.seconds(), locate: true })
            }
            _ => None,
        }
    }
}

/// gli 8 quarter frame (F1 xx) di un timecode: si mandano 4 per frame, a partire da questo
pub fn mtc_quarter_frames(tc: &Tc) -> [[u8; 2]; 8] {
    let v = [tc.f & 0x0F, (tc.f >> 4) & 1, tc.s & 0x0F, (tc.s >> 4) & 3, tc.m & 0x0F, (tc.m >> 4) & 3, tc.h & 0x0F, ((tc.h >> 4) & 1) | (tc.fps.code() << 1)];
    let mut out = [[0u8; 2]; 8];
    for (i, x) in v.iter().enumerate() {
        out[i] = [0xF1, ((i as u8) << 4) | x];
    }
    out
}

/// SysEx full frame (locate)
pub fn mtc_full_frame(tc: &Tc) -> [u8; 10] {
    [0xF0, 0x7F, 0x7F, 0x01, 0x01, (tc.fps.code() << 5) | (tc.h & 0x1F), tc.m, tc.s, tc.f, 0xF7]
}

/* ---------------------------------------------------------------- Art-Net */

/// pacchetto ArtTimeCode (OpCode 0x9700) -> lettura
pub fn artnet_timecode(b: &[u8]) -> Option<Reading> {
    if b.len() < 19 || &b[0..8] != b"Art-Net\0" || u16::from_le_bytes([b[8], b[9]]) != 0x9700 {
        return None;
    }
    let tc = Tc { f: b[14], s: b[15], m: b[16], h: b[17], fps: Fps::from_code(b[18]) };
    tc.valid().then(|| Reading { tc, secs: tc.seconds(), locate: false })
}

#[allow(dead_code)] // per le prove
pub fn artnet_packet(tc: &Tc) -> Vec<u8> {
    let mut b = b"Art-Net\0".to_vec();
    b.extend_from_slice(&0x9700u16.to_le_bytes());
    b.extend_from_slice(&[0, 14, 0, 0, tc.f, tc.s, tc.m, tc.h, tc.fps.code()]);
    b
}

/* ---------------------------------------------------------------- LTC */

const SYNC: [u8; 16] = [0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1];

/// gli 80 bit di un frame LTC (bit 0 per primo)
pub fn ltc_bits(tc: &Tc) -> [u8; 80] {
    let mut b = [0u8; 80];
    let mut put = |at: usize, n: usize, v: u8| {
        for i in 0..n {
            b[at + i] = (v >> i) & 1;
        }
    };
    put(0, 4, tc.f % 10);
    put(8, 2, tc.f / 10);
    put(10, 1, (tc.fps == Fps::F2997) as u8);
    put(16, 4, tc.s % 10);
    put(24, 3, tc.s / 10);
    put(32, 4, tc.m % 10);
    put(40, 3, tc.m / 10);
    put(48, 4, tc.h % 10);
    put(56, 2, tc.h / 10);
    b[64..80].copy_from_slice(&SYNC);
    b
}

fn ltc_parse(bits: &[u8; 80], fps_guess: Fps) -> Option<Tc> {
    let get = |at: usize, n: usize| (0..n).fold(0u8, |a, i| a | (bits[at + i] << i));
    let (fu, ft, su, st, mu, mt, hu, ht) = (get(0, 4), get(8, 2), get(16, 4), get(24, 3), get(32, 4), get(40, 3), get(48, 4), get(56, 2));
    if fu > 9 || su > 9 || mu > 9 || hu > 9 {
        return None;
    }
    let fps = if bits[10] == 1 { Fps::F2997 } else { fps_guess };
    let tc = Tc { f: ft * 10 + fu, s: st * 10 + su, m: mt * 10 + mu, h: ht * 10 + hu, fps };
    tc.valid().then_some(tc)
}

/// generatore LTC: campioni audio (biphase mark) frame dopo frame, senza salti di fase
pub struct LtcEncoder {
    sr: f64,
    level: f32,
    amp: f32,
    /// frazione di campione avanzata dal frame precedente
    frac: f64,
}

impl LtcEncoder {
    pub fn new(sr: f64, amp: f32) -> Self {
        LtcEncoder { sr, level: 1.0, amp, frac: 0.0 }
    }

    /// i campioni di un frame
    pub fn frame(&mut self, tc: &Tc) -> Vec<f32> {
        let bits = ltc_bits(tc);
        let half = self.sr / (tc.fps.rate() * 160.0);
        let mut out = Vec::with_capacity((half * 160.0) as usize + 2);
        let mut t = self.frac;
        let mut n = 0usize;
        for bit in bits {
            for k in 0..2 {
                // transizione a inizio bit; per un 1 anche a meta'
                if k == 0 || bit == 1 {
                    self.level = -self.level;
                }
                t += half;
                while (n as f64) + 1.0 <= t {
                    out.push(self.level * self.amp);
                    n += 1;
                }
            }
        }
        self.frac = t - n as f64;
        out
    }
}

/// decodifica LTC da campioni audio
pub struct LtcDecoder {
    sr: f64,
    peak: f32,
    hi: bool,
    since: f64,
    /// periodo di un bit stimato (campioni); 0 = ancora sconosciuto
    bit: f64,
    half_pending: bool,
    bits: [u8; 80],
    count: u64,
    /// campioni dall'ultimo frame decodificato (per il fps)
    last_frame: Option<f64>,
    fps: Fps,
    /// campioni letti finora
    total: f64,
    pub frames: u64,
}

impl LtcDecoder {
    pub fn new(sr: f64) -> Self {
        LtcDecoder { sr, peak: 0.0, hi: false, since: 0.0, bit: 0.0, half_pending: false, bits: [0; 80], count: 0, last_frame: None, fps: Fps::F25, total: 0.0, frames: 0 }
    }

    fn push_bit(&mut self, b: u8, pos: f64, out: &mut Vec<(Reading, usize)>, idx: usize) {
        self.bits.copy_within(1.., 0);
        self.bits[79] = b;
        self.count += 1;
        if self.count < 80 || self.bits[64..80] != SYNC {
            return;
        }
        // fps dalla durata del frame (campioni tra due sync), corretto dal bit di drop frame;
        // il primo frame dopo l'aggancio serve solo a misurarlo
        let Some(prev) = self.last_frame.replace(pos) else { return };
        let r = self.sr / (pos - prev);
        if !(20.0..35.0).contains(&r) {
            return;
        }
        self.fps = if r < 24.5 { Fps::F24 } else if r < 27.5 { Fps::F25 } else { Fps::F30 };
        if let Some(tc) = ltc_parse(&self.bits, self.fps) {
            self.frames += 1;
            // la parola di sync chiude il frame: siamo all'inizio del frame dopo
            out.push((Reading { tc, secs: tc.seconds() + 1.0 / tc.fps.rate(), locate: false }, idx));
        }
    }

    /// un blocco di campioni (mono) -> letture, con l'indice del campione in cui finisce il frame
    pub fn feed(&mut self, x: &[f32]) -> Vec<(Reading, usize)> {
        let mut out = Vec::new();
        for (i, &v) in x.iter().enumerate() {
            self.peak = (self.peak * 0.9995).max(v.abs());
            let th = (self.peak * 0.15).max(0.002);
            let flip = if self.hi { v < -th } else { v > th };
            self.since += 1.0;
            if !flip {
                if self.bit > 0.0 && self.since > self.bit * 4.0 {
                    // silenzio o segnale perso: si riparte a stimare
                    self.bit = 0.0;
                    self.half_pending = false;
                    self.count = 0;
                    self.last_frame = None;
                }
                continue;
            }
            self.hi = !self.hi;
            let n = self.since;
            self.since = 0.0;
            let pos = self.total + i as f64;
            if self.bit == 0.0 {
                self.bit = n;
                continue;
            }
            if n > self.bit * 0.75 {
                // intervallo lungo: un bit 0
                self.bit += 0.1 * (n - self.bit);
                if self.half_pending {
                    self.half_pending = false; // mezzo bit spaiato: si riallinea
                }
                self.push_bit(0, pos, &mut out, i);
            } else {
                self.bit += 0.1 * (2.0 * n - self.bit);
                if self.half_pending {
                    self.half_pending = false;
                    self.push_bit(1, pos, &mut out, i);
                } else {
                    self.half_pending = true;
                }
            }
        }
        self.total += x.len() as f64;
        out
    }
}

/* ---------------------------------------------------------------- inseguimento */

/// cosa fare sul trasporto
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    None,
    /// salta qui e corre (o resta fermo)
    Seek { pos: f64, play: bool },
    Pause,
    /// allineato: velocita' corretta di poco per seguire la deriva senza salti
    Rate(f64),
}

/// L'orologio che segue il timecode. Si chiama a ogni giro dell'orologio con l'ultima lettura.
pub struct Chase {
    pub offset: Offset,
    /// secondi in cui si continua a correre se il segnale cade
    pub freewheel: f64,
    last: Option<(Reading, f64)>,
    prev: Option<(Reading, f64)>,
    running: bool,
    /// scarto filtrato (timecode - show), per la correzione di velocita'
    err: f64,
}

/// massima correzione di velocita' (1000 ppm) e guadagno (per secondo di scarto)
const TRIM_MAX: f64 = 0.001;
const TRIM_GAIN: f64 = 0.1;

/// scarto oltre il quale si risalta sul timecode mentre corre (2 frame a 25)
const RELOCK_S: f64 = 0.08;

impl Chase {
    pub fn new(offset: Offset, freewheel: f64) -> Self {
        Chase { offset, freewheel, last: None, prev: None, running: false, err: 0.0 }
    }

    /// una lettura arrivata all'istante `at` (secondi monotoni)
    pub fn input(&mut self, r: Reading, at: f64) {
        if let Some((l, lat)) = self.last {
            let dt = at - lat;
            let dtc = r.secs - l.secs;
            // corre se il timecode avanza circa come l'orologio (anche a +-50%)
            self.running = !r.locate && dt > 0.0 && dtc > 0.0 && (dtc / dt - 1.0).abs() < 0.5;
        } else {
            self.running = false;
        }
        self.prev = self.last;
        self.last = Some((r, at));
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn last(&self) -> Option<Reading> {
        self.last.map(|(r, _)| r)
    }

    /// eta' dell'ultima lettura
    pub fn age(&self, now: f64) -> Option<f64> {
        self.last.map(|(_, at)| now - at)
    }

    /// dove dovrebbe essere lo show adesso (None = nessuna lettura)
    pub fn target(&self, now: f64) -> Option<f64> {
        let (r, at) = self.last?;
        let run = if self.running { (now - at).max(0.0) } else { 0.0 };
        Some(r.secs + run - self.offset.at(r.tc.fps))
    }

    /// decisione per il trasporto
    pub fn decide(&mut self, now: f64, pos: f64, playing: bool) -> Act {
        let Some((r, at)) = self.last else { return Act::None };
        let age = now - at;
        let frame = 1.0 / r.tc.fps.rate();
        if self.running && age > self.freewheel.max(4.0 * frame) {
            // segnale caduto e finito il freewheel: si ferma li'
            self.running = false;
            return if playing { Act::Pause } else { Act::None };
        }
        let target = self.target(now).unwrap_or(pos).max(0.0);
        if self.running {
            if !playing || (pos - target).abs() > RELOCK_S {
                self.err = 0.0;
                return Act::Seek { pos: target, play: true };
            }
            self.err += 0.05 * ((target - pos) - self.err);
            Act::Rate(1.0 + (self.err * TRIM_GAIN).clamp(-TRIM_MAX, TRIM_MAX))
        } else {
            // fermo: si posiziona sulla lettura (locate) senza correre
            if playing && age > 4.0 * frame {
                return Act::Seek { pos: target, play: false };
            }
            if !playing && (pos - target).abs() > frame / 2.0 {
                return Act::Seek { pos: target, play: false };
            }
            Act::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_e_secondi() {
        let tc = Tc { h: 1, m: 2, s: 3, f: 12, fps: Fps::F25 };
        assert_eq!(tc.seconds(), 3723.0 + 12.0 / 25.0);
        assert_eq!(Tc::from_seconds(tc.seconds(), Fps::F25), tc);
        assert_eq!(tc.text(), "01:02:03:12");
        // drop frame: dopo 00:00:59;29 viene 00:01:00;02
        let a = Tc { h: 0, m: 0, s: 59, f: 29, fps: Fps::F2997 };
        let b = Tc { h: 0, m: 1, s: 0, f: 2, fps: Fps::F2997 };
        assert_eq!(b.frame_number(), a.frame_number() + 1);
        assert_eq!(Tc::from_seconds(b.seconds(), Fps::F2997), b);
        // ogni 10 minuti niente salto
        let c = Tc { h: 0, m: 10, s: 0, f: 0, fps: Fps::F2997 };
        assert_eq!(Tc::from_seconds(c.seconds(), Fps::F2997), c);
        assert_eq!(c.text(), "00:10:00;00");
        // un'ora di drop frame dura 3600 s veri (quasi)
        assert!((Tc { h: 1, m: 0, s: 0, f: 0, fps: Fps::F2997 }.seconds() - 3600.0).abs() < 0.01);
        for x in [0.0, 1.234, 59.99, 600.5, 3599.9, 7322.01] {
            for fps in [Fps::F24, Fps::F25, Fps::F2997, Fps::F30] {
                let t = Tc::from_seconds(x, fps);
                assert!(t.valid(), "{x} {fps:?}");
                assert!(x - t.seconds() >= -1e-6 && x - t.seconds() < 1.0 / fps.rate() + 1e-6, "{x} {fps:?} {}", t.text());
            }
        }
    }

    #[test]
    fn offset() {
        assert_eq!(Offset::parse("01:00:00:00").unwrap().at(Fps::F25), 3600.0);
        assert_eq!(Offset::parse("00:00:01:05").unwrap().at(Fps::F25), 1.2);
        assert_eq!(Offset::parse("-10").unwrap().at(Fps::F30), -10.0);
        assert_eq!(Offset::parse("").unwrap().at(Fps::F25), 0.0);
        assert!(Offset::parse("1:2").is_none());
        assert_eq!(Offset::parse("01:00:00:00").unwrap().text(), "01:00:00:00");
    }

    #[test]
    fn mtc_andata_e_ritorno() {
        let tc = Tc { h: 10, m: 59, s: 58, f: 23, fps: Fps::F25 };
        let mut d = MtcDecoder::new();
        let mut got = None;
        for q in mtc_quarter_frames(&tc) {
            if let Some(r) = d.feed(&q) {
                got = Some(r);
            }
        }
        let r = got.unwrap();
        assert_eq!(r.tc, tc);
        assert!((r.secs - (tc.seconds() + 1.75 / 25.0)).abs() < 1e-9);
        assert!(!r.locate);
        // a meta' sequenza nessuna lettura; una sequenza incompleta non vale
        let mut d = MtcDecoder::new();
        assert!(mtc_quarter_frames(&tc)[4..].iter().all(|q| d.feed(q).is_none()));
        let full = d.feed(&mtc_full_frame(&Tc { fps: Fps::F2997, ..tc })).unwrap();
        assert!(full.locate && full.tc.fps == Fps::F2997 && full.tc.h == 10);
        assert!(d.feed(&[0x90, 60, 100]).is_none());
    }

    #[test]
    fn artnet() {
        let tc = Tc { h: 1, m: 0, s: 0, f: 7, fps: Fps::F30 };
        let r = artnet_timecode(&artnet_packet(&tc)).unwrap();
        assert_eq!(r.tc, tc);
        assert!(artnet_timecode(b"Art-Net\0\x00\x50").is_none());
    }

    fn ltc_signal(start: &Tc, frames: usize, sr: f64, amp: f32) -> Vec<f32> {
        let mut e = LtcEncoder::new(sr, amp);
        let mut v = Vec::new();
        let t0 = start.seconds();
        for i in 0..frames {
            v.extend(e.frame(&Tc::from_seconds(t0 + (i as f64 + 0.5) / start.fps.rate(), start.fps)));
        }
        v
    }

    #[test]
    fn ltc_andata_e_ritorno() {
        for (fps, sr) in [(Fps::F25, 48000.0), (Fps::F24, 44100.0), (Fps::F30, 48000.0), (Fps::F2997, 48000.0)] {
            let start = Tc { h: 1, m: 0, s: 0, f: 0, fps };
            let x = ltc_signal(&start, 60, sr, 0.3);
            let mut d = LtcDecoder::new(sr);
            let mut got = Vec::new();
            for blk in x.chunks(256) {
                got.extend(d.feed(blk).into_iter().map(|(r, _)| r));
            }
            // i primi frame servono ad agganciarsi, poi tutti
            assert!(got.len() >= 55, "{fps:?}: {} frame", got.len());
            let last = got.last().unwrap();
            assert_eq!(last.tc.fps, fps, "fps riconosciuto");
            assert_eq!(last.tc, Tc::from_seconds(start.seconds() + 58.5 / fps.rate(), fps), "l'ultimo bit si chiude col fronte del frame dopo");
            for w in got.windows(2) {
                assert_eq!(w[1].tc.frame_number(), w[0].tc.frame_number() + 1, "{fps:?} frame consecutivi");
            }
        }
    }

    #[test]
    fn ltc_con_rumore_e_livello_basso() {
        let sr = 48000.0;
        let start = Tc { h: 0, m: 5, s: 0, f: 0, fps: Fps::F25 };
        let mut x = ltc_signal(&start, 40, sr, 0.05);
        // rumore pseudo-casuale al 10% e un po' di DC
        let mut s: u32 = 1;
        for v in x.iter_mut() {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            *v += ((s >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 0.01 + 0.002;
        }
        let mut d = LtcDecoder::new(sr);
        let n = d.feed(&x).len();
        assert!(n >= 35, "{n} frame");
    }

    #[test]
    fn chase_segue_e_si_ferma() {
        let fps = Fps::F25;
        let mk = |secs: f64, locate: bool| Reading { tc: Tc::from_seconds(secs, fps), secs, locate };
        let mut c = Chase::new(Offset::parse("01:00:00:00").unwrap(), 0.5);
        // fermo su 01:00:10:00 (locate): si posiziona a 10 s senza correre
        c.input(mk(3610.0, true), 0.0);
        assert_eq!(c.decide(0.01, 0.0, false), Act::Seek { pos: 10.0, play: false });
        assert_eq!(c.decide(0.02, 10.0, false), Act::None);
        // parte: letture che avanzano come l'orologio
        c.input(mk(3610.0, false), 1.0);
        c.input(mk(3610.08, false), 1.08);
        assert!(c.running());
        match c.decide(1.10, 10.0, false) {
            Act::Seek { pos, play: true } => assert!((pos - 10.10).abs() < 1e-6),
            a => panic!("{a:?}"),
        }
        // corre ed e' allineato: niente; scarto grande: risalta
        assert!(matches!(c.decide(1.12, 10.12, true), Act::Rate(r) if (r - 1.0).abs() < 1e-6));
        // show 20 ms indietro: accelera di poco, mai oltre il massimo
        assert!(matches!(c.decide(1.12, 10.10, true), Act::Rate(r) if r > 1.0 && r <= 1.0 + TRIM_MAX));
        assert!(matches!(c.decide(1.12, 11.0, true), Act::Seek { play: true, .. }));
        // segnale perso: entro il freewheel continua, dopo si ferma
        assert!(matches!(c.decide(1.5, 10.5, true), Act::Rate(_)));
        assert_eq!(c.decide(1.7, 10.7, true), Act::Pause);
        // timecode prima dell'offset: lo show resta a 0
        let mut c = Chase::new(Offset::parse("01:00:00:00").unwrap(), 0.5);
        c.input(mk(3500.0, true), 0.0);
        assert_eq!(c.decide(0.0, 5.0, false), Act::Seek { pos: 0.0, play: false });
    }
}
