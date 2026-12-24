//! Cronologia dei "Casuale" (24/12/2026), come nelle pagine Tessuto dalla v3 della Lava: ‹ Precedente
//! e Successivo › scorrono gli aspetti usciti a caso, coi ritocchi fatti prima di lasciarli; oltre
//! l'ultimo se ne fa uno nuovo. Un aspetto e' l'oggetto dei parametri del generatore senza audio e
//! simulazione: questo modulo non sa di quale generatore si tratta.

use serde_json::Value;

const MAX: usize = 200;

#[derive(Default, Debug)]
pub struct Cronologia {
    items: Vec<Value>,
    /// aspetto corrente (vale solo con items non vuoto)
    at: usize,
    /// sul canale c'e' un aspetto della cronologia (falso all'inizio e dopo un preset)
    dentro: bool,
}

#[derive(Debug, PartialEq)]
pub enum Passo {
    /// niente da scorrere, col motivo da mostrare
    Fermo(&'static str),
    /// serve un casuale nuovo (da dare a `nuovo`)
    Casuale,
    /// l'aspetto da mettere, posizione (da 1) e quanti sono
    Vai(Value, usize, usize),
}

impl Cronologia {
    fn inserisci(&mut self, v: Value) {
        self.at = if self.items.is_empty() { 0 } else { self.at + 1 };
        self.items.insert(self.at, v);
        if self.items.len() > MAX {
            self.items.remove(0);
            self.at = self.at.saturating_sub(1);
        }
    }
    fn ricorda(&mut self, ora: Value) {
        if self.dentro {
            self.items[self.at] = ora;
        } else {
            self.inserisci(ora);
        }
        self.dentro = true;
    }
    /// un casuale nuovo al posto dell'aspetto `ora`
    pub fn nuovo(&mut self, ora: Value, v: Value) {
        self.ricorda(ora);
        self.inserisci(v);
    }
    /// si carica un preset: i ritocchi restano nell'aspetto che si lascia
    pub fn esci(&mut self, ora: Value) {
        if self.dentro {
            self.items[self.at] = ora;
        }
        self.dentro = false;
    }
    pub fn scorri(&mut self, avanti: bool, ora: Value) -> Passo {
        if self.items.is_empty() {
            return if avanti { Passo::Casuale } else { Passo::Fermo("Nessun casuale precedente") };
        }
        self.ricorda(ora);
        if avanti {
            if self.at + 1 >= self.items.len() {
                return Passo::Casuale;
            }
            self.at += 1;
        } else {
            if self.at == 0 {
                return Passo::Fermo("Sei al primo della cronologia");
            }
            self.at -= 1;
        }
        Passo::Vai(self.items[self.at].clone(), self.at + 1, self.items.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn avanti_indietro_e_ritocchi() {
        let mut c = Cronologia::default();
        assert_eq!(c.scorri(false, json!(0)), Passo::Fermo("Nessun casuale precedente"));
        assert_eq!(c.scorri(true, json!(0)), Passo::Casuale);
        c.nuovo(json!(0), json!(1));
        c.nuovo(json!(1), json!(2));
        // lasciando il 2 ritoccato (22) resta il ritocco
        assert_eq!(c.scorri(false, json!(22)), Passo::Vai(json!(1), 2, 3));
        assert_eq!(c.scorri(true, json!(1)), Passo::Vai(json!(22), 3, 3));
        assert_eq!(c.scorri(true, json!(22)), Passo::Casuale);
        assert_eq!(c.scorri(false, json!(22)), Passo::Vai(json!(1), 2, 3));
        assert_eq!(c.scorri(false, json!(1)), Passo::Vai(json!(0), 1, 3));
        assert_eq!(c.scorri(false, json!(0)), Passo::Fermo("Sei al primo della cronologia"));
    }

    #[test]
    fn preset_in_mezzo_e_limite() {
        let mut c = Cronologia::default();
        c.nuovo(json!(0), json!(1));
        c.esci(json!(11)); // si carica il preset "p"
        assert_eq!(c.scorri(false, json!("p")), Passo::Vai(json!(11), 2, 3));
        assert_eq!(c.scorri(true, json!(11)), Passo::Vai(json!("p"), 3, 3));
        for n in 0..500 {
            c.nuovo(json!(n), json!(n + 1));
        }
        assert_eq!(c.items.len(), MAX);
        assert_eq!(c.scorri(false, json!(500)), Passo::Vai(json!(499), MAX - 1, MAX));
    }
}
