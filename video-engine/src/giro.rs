//! Misure del giro di disegno (28/12/2026): fotogrammi davvero persi e dove va il tempo di un ritardo.
//!
//! Un "ritardo" e' un giro partito oltre 1,5 intervalli dopo quello prima: se in coda c'e' ancora un
//! fotogramma pronto, sullo schermo non si vede. Un fotogramma e' perso quando il giro resta indietro
//! di un intervallo e non lo recupera piu'.

/// le tappe di un giro, nell'ordine
pub const TAPPE: [&str; 7] = ["comandi", "scena", "disegno", "schermo", "invio", "coda del giro", "Windows"];
pub const COMANDI: usize = 0;
/// canali, testi, audio in, anteprime da preparare
pub const SCENA: usize = 1;
/// passaggi della GPU preparati dalla CPU
pub const DISEGNO: usize = 2;
/// attesa di un fotogramma libero (il vsync): normale che sia lunga
pub const SCHERMO: usize = 3;
pub const INVIO: usize = 4;
/// anteprime finite, stato alle interfacce, salvataggi
pub const RESTO: usize = 5;
/// fuori dal nostro giro: messaggi della finestra, o il processo fermo
pub const WINDOWS: usize = 6;
pub type Tempi = [f64; 7];

/// quanto dura di solito ogni tappa, per dire quale si e' allungata in un giro in ritardo
#[derive(Default)]
pub struct Cause { solito: Tempi, giri: u32 }
impl Cause {
    /// un giro finito. In ritardo: la tappa cresciuta di piu' e di quanto (s)
    pub fn giro(&mut self, t: &Tempi, tardi: bool) -> Option<(usize, f64)> {
        if !tardi {
            self.giri = self.giri.saturating_add(1);
            let k = (1.0 / self.giri as f64).max(0.02);
            for (s, x) in self.solito.iter_mut().zip(t) { *s += (x - *s) * k; }
            return None;
        }
        (0..t.len()).map(|i| (i, t[i] - self.solito[i])).max_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// fotogrammi persi: il distacco minimo di ogni secondo fra i giri fatti e quelli dovuti
pub struct Persi {
    int: f64,
    da: f64,
    giri: u64,
    /// minimo di questo secondo, inizio del secondo, giri del secondo
    min: f64,
    sec: f64,
    nel_sec: u32,
    /// minimo del secondo prima, e riferimento (minimo dei due prima)
    prima: Option<f64>,
    rif: Option<f64>,
}
impl Persi {
    pub fn new(hz: f64, t: f64) -> Self { Self { int: 1.0 / hz.max(1.0), da: t, giri: 0, min: f64::MAX, sec: t, nel_sec: 0, prima: None, rif: None } }
    /// un giro parte al tempo `t` (s). Torna i persi appena accertati, con 1-2 secondi di ritardo:
    /// prima si vede se il giro recupera
    pub fn giro(&mut self, t: f64) -> u64 {
        self.giri += 1;
        self.nel_sec += 1;
        self.min = self.min.min(t - self.da - self.giri as f64 * self.int);
        let secs = t - self.sec;
        if secs < 1.0 { return 0; }
        let hz = self.nel_sec as f64 / secs;
        // lo schermo va piu' svelto di quanto dichiarato (finestra su un altro monitor): si riparte da li'
        if hz * self.int > 1.1 { *self = Self::new(hz, t); return 0; }
        let mm = self.prima.map(|p| p.min(self.min));
        let n = match (self.rif, mm) { (Some(r), Some(m)) => ((m - r) / self.int + 0.4).floor().max(0.0) as u64, _ => 0 };
        self.rif = mm;
        self.prima = Some(self.min);
        (self.min, self.sec, self.nel_sec) = (f64::MAX, t, 0);
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// giri ai tempi dati in intervalli di 1/60; torna i persi in tutto
    fn conta(hz: f64, tempi: impl Iterator<Item = f64>) -> u64 {
        let mut p = Persi::new(hz, 0.0);
        tempi.map(|t| p.giro(t / 60.0)).sum()
    }

    #[test]
    fn un_ritardo_recuperato_non_e_perso() {
        // ogni 100 giri uno parte 0,8 intervalli dopo, il successivo e' di nuovo puntuale
        assert_eq!(conta(60.0, (1..1800).map(|i| i as f64 + if i % 100 == 0 { 0.8 } else { 0.0 })), 0);
        // indietro di due per mezzo secondo, poi la coda si riempie
        assert_eq!(conta(60.0, (1..1800).map(|i| i as f64 + if (600..630).contains(&i) { 2.0 } else { 0.0 })), 0);
    }

    #[test]
    fn i_persi_si_contano() {
        assert_eq!(conta(60.0, (1..1800).map(|i| i as f64 + if i >= 700 { 1.0 } else { 0.0 })), 1);
        assert_eq!(conta(60.0, (1..1800).map(|i| i as f64 + if i >= 700 { 4.0 } else { 0.0 } + if i >= 1200 { 1.0 } else { 0.0 })), 5);
        // uno ogni 20 giri: circa 3 al secondo, 85 in 30 secondi meno quelli ancora da accertare
        let n = conta(60.0, (1..1800).map(|i| i as f64 + (i / 20) as f64));
        assert!((78..=90).contains(&n), "{n}");
    }

    #[test]
    fn schermo_poco_diverso_dal_dichiarato() {
        // 59,94 veri dichiarati 60, e 60 dichiarati 59,94
        assert_eq!(conta(60.0, (1..36000).map(|i| i as f64 * 60.0 / 59.94)), 0);
        assert_eq!(conta(59.94, (1..36000).map(|i| i as f64)), 0);
        // 144 veri dichiarati 60: si adatta, e poi vede i persi
        assert_eq!(conta(60.0, (1..7200).map(|i| (i + if i >= 4000 { 2 } else { 0 }) as f64 * 60.0 / 144.0)), 2);
    }

    #[test]
    fn la_causa_e_la_tappa_cresciuta_non_la_piu_lunga() {
        let mut c = Cause::default();
        for _ in 0..200 { assert!(c.giro(&[0.0001, 0.001, 0.002, 0.012, 0.0005, 0.0002, 0.0008], false).is_none()); }
        let (i, s) = c.giro(&[0.0001, 0.001, 0.014, 0.012, 0.0005, 0.0002, 0.0008], true).unwrap();
        assert_eq!(TAPPE[i], "disegno");
        assert!((s - 0.012).abs() < 1e-6);
    }
}
