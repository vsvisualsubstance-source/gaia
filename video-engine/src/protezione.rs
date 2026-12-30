//! Protezione fps (30/12/2026): quando l'uscita non tiene i fotogrammi, i Tessuti in onda passano a 720 righe,
//! uno alla volta dal piu' pesante per la scheda video; tornano come prima quando c'e' di nuovo spazio.
//! Il set non cambia mai: si riduce solo il quadro su cui il compositore li disegna (`ChanDraw::lite`).

/// righe di un Tessuto ridotto: la "Leggera" della loro Qualita'
pub const RIGHE: u32 = 720;
/// secondi sotto il 90% prima di ridurre, e fra una riduzione e l'altra
const LENTO: f64 = 3.0;
/// secondi buoni prima di restituire; se poi si ricade entro `RICADE` raddoppia, fino a `TETTO`
const BUONO: f64 = 12.0;
const RICADE: f64 = 25.0;
const TETTO: f64 = 120.0;
/// se la misura dice che non c'e' posto si riprova lo stesso, ma molto piu' di rado
const RARO: f64 = 25.0;
/// quota del fotogramma che la scheda video puo' usare dopo aver restituito la qualita'
const PIENO: f64 = 0.85;

/// un canale con un Tessuto che si puo' alleggerire
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tes {
    pub ch: usize,
    pub gk: u32,
    /// lo vede il pubblico
    pub onda: bool,
    /// righe che disegna senza protezione
    pub righe: u32,
    /// ms della scheda video per fotogramma, se misurati
    pub ms: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
struct Giu {
    ch: usize,
    gk: u32,
    /// ms che costava prima di ridurlo
    prima: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mossa {
    Giu(usize),
    Su(usize),
}

#[derive(Default)]
pub struct Protezione {
    giu: Vec<Giu>,
    lento: Option<f64>,
    liscio: Option<f64>,
    cambio: Option<f64>,
    su: Option<f64>,
    attesa: f64,
}

impl Protezione {
    pub fn ridotto(&self, ch: usize, gk: u32) -> bool { self.giu.iter().any(|g| g.ch == ch && g.gk == gk) }
    /// tutti i ridotti, anche quelli usciti dall'onda
    pub fn canali(&self) -> Vec<usize> { self.giu.iter().map(|g| g.ch).collect() }
    pub fn spegni(&mut self) { *self = Self::default(); }

    /// una volta al secondo. `q` = fps su quelli dello schermo (al massimo 60), `gpu` = ms della scheda video per
    /// fotogramma, `budget` = ms a disposizione, `tes` = i Tessuti dei canali
    pub fn secondo(&mut self, ora: f64, q: f64, gpu: Option<f64>, budget: f64, tes: &[Tes]) -> Option<Mossa> {
        if self.attesa < BUONO { self.attesa = BUONO; }
        // il canale ora ha altro: niente da restituire
        self.giu.retain(|g| tes.iter().any(|t| t.ch == g.ch && t.gk == g.gk));
        if q < 0.9 {
            self.liscio = None;
            let da = *self.lento.get_or_insert(ora);
            if ora - da < LENTO || self.cambio.is_some_and(|c| ora - c < LENTO) { return None; }
            let peso = |t: &Tes| (t.ms.unwrap_or(0.0), t.righe);
            let t = *tes.iter().filter(|t| t.onda && t.righe > RIGHE && !self.ridotto(t.ch, t.gk))
                .max_by(|a, b| peso(a).0.total_cmp(&peso(b).0).then(a.righe.cmp(&b.righe)).then(b.ch.cmp(&a.ch)))?;
            if self.su.is_some_and(|s| ora - s < RICADE) { self.attesa = (self.attesa * 2.0).min(TETTO); }
            self.su = None;
            self.cambio = Some(ora);
            self.giu.push(Giu { ch: t.ch, gk: t.gk, prima: t.ms });
            return Some(Mossa::Giu(t.ch));
        }
        self.lento = None;
        if q < 0.95 { self.liscio = None; return None; }
        let bene = ora - *self.liscio.get_or_insert(ora);
        // si restituisce solo a chi e' in onda (gli altri restano pronti ridotti): prima l'ultimo ridotto, il piu'
        // leggero, fra quelli che ci stanno
        let onda: Vec<(usize, bool)> = self.giu.iter().enumerate().rev().filter_map(|(k, g)| {
            let t = tes.iter().find(|t| t.ch == g.ch && t.onda)?;
            Some((k, match (gpu, g.prima, t.ms) { (Some(tot), Some(p), Some(a)) => tot + (p - a).max(0.0) < budget * PIENO, _ => true }))
        }).collect();
        let Some(&(k, ci_sta)) = onda.iter().find(|x| x.1).or(onda.first()) else {
            if bene > TETTO { self.attesa = BUONO; }
            return None;
        };
        if bene < self.attesa * if ci_sta { 1.0 } else { RARO } { return None; }
        let g = self.giu.remove(k);
        self.liscio = Some(ora);
        (self.cambio, self.su) = (Some(ora), Some(ora));
        Some(Mossa::Su(g.ch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(ch: usize, righe: u32, ms: f64) -> Tes { Tes { ch, gk: 23, onda: true, righe, ms: Some(ms) } }

    /// secondi da `da` a `a`: le mosse con il loro secondo
    fn gira(p: &mut Protezione, da: u32, a: u32, q: f64, gpu: f64, tes: &[Tes]) -> Vec<(u32, Mossa)> {
        (da..a).filter_map(|s| p.secondo(s as f64, q, Some(gpu), 16.7, tes).map(|m| (s, m))).collect()
    }

    #[test]
    fn dal_piu_pesante_uno_alla_volta() {
        let mut p = Protezione::default();
        let v = [t(0, 1080, 3.0), t(1, 1080, 9.0), t(2, 720, 20.0), Tes { onda: false, ..t(3, 1080, 30.0) }];
        assert!(gira(&mut p, 0, 20, 0.92, 10.0, &v).is_empty(), "fra 90 e 95% non si tocca nulla");
        // il 2 e' gia' leggero e il 3 e' fuori onda
        assert_eq!(gira(&mut p, 20, 40, 0.7, 20.0, &v), [(23, Mossa::Giu(1)), (26, Mossa::Giu(0))]);
        assert_eq!(p.canali(), [1, 0]);
        // bene: prima il piu' leggero, 12 s l'uno
        assert_eq!(gira(&mut p, 40, 70, 1.0, 5.0, &v), [(52, Mossa::Su(0)), (64, Mossa::Su(1))]);
    }

    #[test]
    fn senza_misura_vale_la_misura_del_quadro() {
        let mut p = Protezione::default();
        let v = [Tes { ms: None, ..t(0, 1080, 0.0) }, Tes { ms: None, ..t(1, 2160, 0.0) }];
        assert_eq!(gira(&mut p, 0, 5, 0.5, 0.0, &v), [(3, Mossa::Giu(1))]);
    }

    #[test]
    fn se_non_ci_sta_non_lo_restituisce_subito() {
        let mut p = Protezione::default();
        let v = [t(0, 1080, 12.0)];
        assert_eq!(gira(&mut p, 0, 5, 0.6, 20.0, &v).len(), 1);
        // ridotto costa 5 ms: tornare ne aggiunge 7 a 11, non ci sta
        let r = [t(0, 1080, 5.0)];
        assert_eq!(gira(&mut p, 5, 700, 1.0, 11.0, &r), [(305, Mossa::Su(0))]);
        // se si libera la scheda video torna dopo 12 s
        let mut p = Protezione::default();
        gira(&mut p, 0, 5, 0.6, 20.0, &v);
        gira(&mut p, 5, 60, 1.0, 11.0, &r);
        assert_eq!(gira(&mut p, 60, 62, 1.0, 6.0, &r), [(60, Mossa::Su(0))]);
    }

    #[test]
    fn chi_esce_dall_onda_resta_pronto_e_non_blocca() {
        let mut p = Protezione::default();
        let v = [t(0, 1080, 9.0), t(1, 1080, 4.0)];
        gira(&mut p, 0, 10, 0.6, 20.0, &v);
        assert_eq!(p.canali(), [0, 1]);
        let v = [t(0, 1080, 3.0), Tes { onda: false, ms: None, ..t(1, 1080, 0.0) }];
        assert_eq!(gira(&mut p, 10, 60, 1.0, 3.0, &v), [(22, Mossa::Su(0))]);
        assert_eq!(p.canali(), [1]);
    }

    #[test]
    fn se_ricade_aspetta_il_doppio() {
        let mut p = Protezione::default();
        let v = [t(0, 1080, 5.0)];
        gira(&mut p, 0, 5, 0.6, 5.0, &v);
        assert_eq!(gira(&mut p, 5, 18, 1.0, 5.0, &v), [(17, Mossa::Su(0))]);
        assert_eq!(gira(&mut p, 18, 24, 0.6, 5.0, &v), [(21, Mossa::Giu(0))]);
        assert_eq!(gira(&mut p, 24, 60, 1.0, 5.0, &v), [(48, Mossa::Su(0))]);
    }

    #[test]
    fn sorgente_cambiata_o_spenta() {
        let mut p = Protezione::default();
        gira(&mut p, 0, 5, 0.6, 5.0, &[t(0, 1080, 5.0)]);
        assert!(p.ridotto(0, 23));
        p.secondo(6.0, 1.0, None, 16.7, &[Tes { gk: 24, ..t(0, 1080, 5.0) }]);
        assert!(p.canali().is_empty());
        gira(&mut p, 10, 15, 0.6, 5.0, &[t(0, 1080, 5.0)]);
        p.spegni();
        assert!(p.canali().is_empty());
    }
}
