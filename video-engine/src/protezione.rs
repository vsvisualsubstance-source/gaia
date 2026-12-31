//! Protezione fps (30/12/2026): quando l'uscita non tiene i fotogrammi, i Tessuti in onda passano a 720 righe,
//! uno alla volta dal piu' pesante per la scheda video; tornano come prima quando c'e' di nuovo spazio.
//! Il set non cambia mai: si riduce solo il quadro su cui il compositore li disegna (`ChanDraw::lite`).
//! 30/12, dopo un set di 74 minuti con 347 riduzioni: chi e' stato ridotto se lo ricorda (un Tessuto pesante che
//! torna in onda parte gia' leggero, senza i 3 secondi a scatti); sotto la meta' dei fotogrammi si reagisce in un
//! secondo; se a 720 righe la scheda video non ci sta ancora, il piu' pesante scende a 540.

/// righe di un Tessuto ridotto: la "Leggera" della loro Qualita'
pub const RIGHE: u32 = 720;
/// secondo gradino, solo quando sono gia' tutti a `RIGHE` e la scheda video e' ancora piena
pub const POCHE: u32 = 540;
/// righe del quadro a un livello di riduzione (0 = intero)
pub fn righe(liv: u8) -> u32 { match liv { 0 => u32::MAX, 1 => RIGHE, _ => POCHE } }
/// secondi sotto il 90% prima di ridurre, e fra una riduzione e l'altra
const LENTO: f64 = 3.0;
/// lo stesso quando si perde piu' di meta' dei fotogrammi
const CROLLO: f64 = 1.0;
/// secondi buoni prima di restituire; se poi si ricade entro `RICADE` raddoppia, fino a `TETTO`
const BUONO: f64 = 12.0;
const RICADE: f64 = 25.0;
const TETTO: f64 = 120.0;
/// se la misura dice che non c'e' posto si riprova lo stesso, ma molto piu' di rado
const RARO: f64 = 25.0;
/// ms sotto i quali ridurre un Tessuto non serve (o non disegna ancora: shader in preparazione)
const NIENTE: f64 = 0.3;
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
    r: Rid,
}
/// quanto e' ridotto, e i ms che costava prima di ogni gradino
#[derive(Clone, Copy, Debug, Default)]
struct Rid { liv: u8, prima: [Option<f64>; 2] }

#[derive(Clone, Debug, PartialEq)]
pub enum Mossa {
    /// canale, livello a cui passa
    Giu(usize, u8),
    Su(usize, u8),
}

#[derive(Default)]
pub struct Protezione {
    giu: Vec<Giu>,
    /// Tessuti gia' ridotti una volta, finche' uno non torna intero: rientrano in onda leggeri
    memoria: std::collections::HashMap<u32, Rid>,
    lento: Option<f64>,
    liscio: Option<f64>,
    cambio: Option<f64>,
    su: Option<f64>,
    attesa: f64,
}

impl Protezione {
    /// 0 = intero, 1 = `RIGHE`, 2 = `POCHE`. Vale dal primo fotogramma, senza aspettare il secondo
    pub fn livello(&self, ch: usize, gk: u32) -> u8 {
        self.giu.iter().find(|g| g.ch == ch && g.gk == gk).map(|g| g.r).or_else(|| self.memoria.get(&gk).copied()).map_or(0, |r| r.liv)
    }
    /// tutti i ridotti, anche quelli usciti dall'onda
    pub fn canali(&self) -> Vec<usize> { self.giu.iter().map(|g| g.ch).collect() }
    pub fn spegni(&mut self) { *self = Self::default(); }

    /// una volta al secondo. `q` = fps su quelli dello schermo (al massimo 60), `gpu` = ms della scheda video per
    /// fotogramma, `budget` = ms a disposizione, `tes` = i Tessuti dei canali
    pub fn secondo(&mut self, ora: f64, q: f64, gpu: Option<f64>, budget: f64, tes: &[Tes]) -> Option<Mossa> {
        if self.attesa < BUONO { self.attesa = BUONO; }
        // il canale ora ha altro: niente da restituire
        self.giu.retain(|g| tes.iter().any(|t| t.ch == g.ch && t.gk == g.gk));
        for t in tes {
            if let (Some(r), false) = (self.memoria.get(&t.gk), self.giu.iter().any(|g| g.ch == t.ch)) { self.giu.push(Giu { ch: t.ch, gk: t.gk, r: *r }); }
        }
        if q < 0.9 {
            self.liscio = None;
            let da = *self.lento.get_or_insert(ora);
            let (attesa, fra) = if q < 0.5 { (CROLLO, CROLLO * 2.0) } else { (LENTO, LENTO) };
            if ora - da < attesa || self.cambio.is_some_and(|c| ora - c < fra) { return None; }
            let peso = |t: &Tes| (t.ms.unwrap_or(0.0), t.righe);
            // prima tutti a 720; poi, solo se il limite e' davvero la scheda video, a 540. Micelio no: a 540 perde un
            // quarto della luce e risparmia poco
            let scelto = |liv: u8| tes.iter().filter(|t| t.onda && (liv < 2 || t.gk != crate::engine::GK_MICELIO) && t.ms.is_none_or(|m| m > NIENTE) && t.righe > righe(liv) && self.livello(t.ch, t.gk) < liv)
                .max_by(|a, b| peso(a).0.total_cmp(&peso(b).0).then(a.righe.cmp(&b.righe)).then(b.ch.cmp(&a.ch))).map(|t| (*t, liv));
            let (t, liv) = scelto(1).or_else(|| if gpu.is_some_and(|g| g > budget * PIENO) { scelto(2) } else { None })?;
            if self.su.is_some_and(|s| ora - s < RICADE) { self.attesa = (self.attesa * 2.0).min(TETTO); }
            self.su = None;
            self.cambio = Some(ora);
            let mut r = self.giu.iter().find(|g| g.ch == t.ch).map_or(Rid::default(), |g| g.r);
            r.liv = liv;
            r.prima[liv as usize - 1] = t.ms;
            self.giu.retain(|g| g.ch != t.ch);
            self.giu.push(Giu { ch: t.ch, gk: t.gk, r });
            self.memoria.insert(t.gk, r);
            return Some(Mossa::Giu(t.ch, liv));
        }
        self.lento = None;
        if q < 0.95 { self.liscio = None; return None; }
        let bene = ora - *self.liscio.get_or_insert(ora);
        // si restituisce solo a chi e' in onda (gli altri restano pronti ridotti): prima l'ultimo ridotto, il piu'
        // leggero, fra quelli che ci stanno
        let onda: Vec<(usize, bool)> = self.giu.iter().enumerate().rev().filter_map(|(k, g)| {
            let t = tes.iter().find(|t| t.ch == g.ch && t.onda)?;
            Some((k, match (gpu, g.r.prima[g.r.liv as usize - 1], t.ms) { (Some(tot), Some(p), Some(a)) => tot + (p - a).max(0.0) < budget * PIENO, _ => true }))
        }).collect();
        let Some(&(k, ci_sta)) = onda.iter().find(|x| x.1).or(onda.first()) else {
            if bene > TETTO { self.attesa = BUONO; }
            return None;
        };
        if bene < self.attesa * if ci_sta { 1.0 } else { RARO } { return None; }
        let mut g = self.giu.remove(k);
        // da 540 a 720 (se 720 sono meno di quelle che ha di suo), poi intero
        let sue = tes.iter().find(|t| t.ch == g.ch).map_or(0, |t| t.righe);
        g.r.liv = if g.r.liv > 1 && sue > RIGHE { 1 } else { 0 };
        if g.r.liv > 0 { self.memoria.insert(g.gk, g.r); self.giu.insert(k, g); } else { self.memoria.remove(&g.gk); }
        self.liscio = Some(ora);
        (self.cambio, self.su) = (Some(ora), Some(ora));
        Some(Mossa::Su(g.ch, g.r.liv))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(ch: usize, righe: u32, ms: f64) -> Tes { Tes { ch, gk: 23 + ch as u32, onda: true, righe, ms: Some(ms) } }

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
        assert_eq!(gira(&mut p, 20, 40, 0.7, 14.0, &v), [(23, Mossa::Giu(1, 1)), (26, Mossa::Giu(0, 1))]);
        assert_eq!(p.canali(), [1, 0]);
        // bene: prima il piu' leggero, 12 s l'uno
        assert_eq!(gira(&mut p, 40, 70, 1.0, 5.0, &v), [(52, Mossa::Su(0, 0)), (64, Mossa::Su(1, 0))]);
    }

    #[test]
    fn senza_misura_vale_la_misura_del_quadro() {
        let mut p = Protezione::default();
        let v = [Tes { ms: None, ..t(0, 1080, 0.0) }, Tes { ms: None, ..t(1, 2160, 0.0) }];
        assert_eq!(gira(&mut p, 0, 5, 0.5, 0.0, &v), [(3, Mossa::Giu(1, 1))]);
    }

    #[test]
    fn se_non_ci_sta_non_lo_restituisce_subito() {
        let mut p = Protezione::default();
        let v = [t(0, 1080, 12.0)];
        assert_eq!(gira(&mut p, 0, 5, 0.6, 20.0, &v).len(), 1);
        // ridotto costa 5 ms: tornare ne aggiunge 7 a 11, non ci sta
        let r = [t(0, 1080, 5.0)];
        assert_eq!(gira(&mut p, 5, 700, 1.0, 11.0, &r), [(305, Mossa::Su(0, 0))]);
        // se si libera la scheda video torna dopo 12 s
        let mut p = Protezione::default();
        gira(&mut p, 0, 5, 0.6, 20.0, &v);
        gira(&mut p, 5, 60, 1.0, 11.0, &r);
        assert_eq!(gira(&mut p, 60, 62, 1.0, 6.0, &r), [(60, Mossa::Su(0, 0))]);
    }

    #[test]
    fn chi_esce_dall_onda_resta_pronto_e_non_blocca() {
        let mut p = Protezione::default();
        let v = [t(0, 1080, 9.0), t(1, 1080, 4.0)];
        gira(&mut p, 0, 10, 0.6, 14.0, &v);
        assert_eq!(p.canali(), [0, 1]);
        let v = [t(0, 1080, 3.0), Tes { onda: false, ms: None, ..t(1, 1080, 0.0) }];
        assert_eq!(gira(&mut p, 10, 60, 1.0, 3.0, &v), [(22, Mossa::Su(0, 0))]);
        assert_eq!(p.canali(), [1]);
    }

    #[test]
    fn se_ricade_aspetta_il_doppio() {
        let mut p = Protezione::default();
        let v = [t(0, 1080, 5.0)];
        gira(&mut p, 0, 5, 0.6, 5.0, &v);
        assert_eq!(gira(&mut p, 5, 18, 1.0, 5.0, &v), [(17, Mossa::Su(0, 0))]);
        assert_eq!(gira(&mut p, 18, 24, 0.6, 5.0, &v), [(21, Mossa::Giu(0, 1))]);
        assert_eq!(gira(&mut p, 24, 60, 1.0, 5.0, &v), [(48, Mossa::Su(0, 0))]);
    }

    #[test]
    fn sorgente_cambiata_o_spenta() {
        let mut p = Protezione::default();
        gira(&mut p, 0, 5, 0.6, 5.0, &[t(0, 1080, 5.0)]);
        assert_eq!(p.livello(0, 23), 1);
        p.secondo(6.0, 1.0, None, 16.7, &[Tes { gk: 24, ..t(0, 1080, 5.0) }]);
        assert!(p.canali().is_empty());
        gira(&mut p, 10, 15, 0.6, 5.0, &[t(0, 1080, 5.0)]);
        p.spegni();
        assert!(p.canali().is_empty());
    }

    #[test]
    fn chi_torna_in_onda_e_gia_leggero() {
        let mut p = Protezione::default();
        gira(&mut p, 0, 5, 0.6, 5.0, &[Tes { gk: 23, ..t(1, 1080, 9.0) }]);
        // la clip cambia, poi lo stesso Tessuto torna su un altro canale
        p.secondo(6.0, 0.92, Some(5.0), 16.7, &[t(1, 1080, 5.0)]);
        assert_eq!((p.livello(1, 24), p.livello(0, 23)), (0, 1));
        // con 12 s buoni torna intero e non se lo ricorda piu'
        assert_eq!(gira(&mut p, 7, 30, 1.0, 5.0, &[t(0, 1080, 3.0)]), [(19, Mossa::Su(0, 0))]);
        assert_eq!(p.livello(2, 23), 0);
    }

    #[test]
    fn crollo_e_secondo_gradino() {
        let mut p = Protezione::default();
        let v = [t(0, 1080, 9.0), t(1, 1080, 4.0)];
        // a meta' dei fotogrammi si aspetta un secondo solo; poi 540, ma solo se la scheda e' piena
        assert_eq!(gira(&mut p, 0, 10, 0.3, 30.0, &v), [(1, Mossa::Giu(0, 1)), (3, Mossa::Giu(1, 1)), (5, Mossa::Giu(0, 2)), (7, Mossa::Giu(1, 2))]);
        assert_eq!(gira(&mut p, 10, 60, 1.0, 1.0, &v), [(22, Mossa::Su(1, 1)), (34, Mossa::Su(1, 0)), (46, Mossa::Su(0, 1)), (58, Mossa::Su(0, 0))]);
        let mut p = Protezione::default();
        assert!(gira(&mut p, 0, 30, 0.7, 8.0, &[t(0, 1080, 0.0)]).is_empty(), "chi non pesa non si riduce");
        let m = Tes { gk: crate::engine::GK_MICELIO, ..t(0, 1080, 20.0) };
        assert_eq!(gira(&mut Protezione::default(), 0, 30, 0.7, 30.0, &[m]), [(3, Mossa::Giu(0, 1))]);
        assert_eq!(gira(&mut p, 30, 60, 0.7, 8.0, &v).len(), 2, "la scheda video ha posto: il limite e' altrove");
    }
}
