//! Le 8 manopole dei Tessuti (30/12/2026, docs/valutazione-ui.md §2): stesso nome e stesso posto su ogni Tessuto,
//! ognuna muove da 1 a 5 parametri veri. A meta' corsa c'e' il look com'e': a sinistra si toglie, a destra si spinge.
//! Qui solo la tabella e i conti: le usano la Regia nativa (scheda Suona, MIDI) e, dopo, le mosse di Gaia.
//!
//! Le voci si controllano con `manopole_misura` (video-engine/src/comp.rs): ogni manopola ai due estremi deve
//! cambiare l'immagine senza spegnerla, bruciarla o appesantirla troppo, e muoversi senza ricostruire la scena.

pub const NOMI: [&str; 8] = ["Energia", "Densità", "Forma", "Camera", "Luce", "Colore", "Scia", "Disturbo"];
/// il centro: una manopola a meno di tanto dal centro e' al centro
pub const SCATTO: f64 = 0.015;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modo {
    /// per n a destra, diviso n a sinistra (n < 1 = al contrario). Da zero non si muove
    Per(f64),
    /// piu' n a destra, meno n a sinistra
    Piu(f64),
    /// solo a destra, nel verso che ha gia' (velocita' dei giri)
    Su(f64),
    /// solo a sinistra, angolo che gira (0-360)
    Giro(f64),
    /// interruttore che si accende appena la manopola va a destra
    On,
}
use Modo::*;
pub type Voce = (&'static str, Modo);

/// valore di un parametro: `b` = quello del look, `p` = posizione della manopola 0..1. I limiti li mette chi chiama
pub fn valore(m: Modo, b: f64, p: f64) -> f64 {
    let t = ((p - 0.5) * 2.0).clamp(-1.0, 1.0);
    if (p - 0.5).abs() < SCATTO { return b; }
    match m {
        Per(k) => b * k.powf(t),
        Piu(d) => b + d * t,
        Su(d) => b + d * t.max(0.0) * if b < 0.0 { -1.0 } else { 1.0 },
        Giro(d) => if t < 0.0 { (b - d * t).rem_euclid(360.0) } else { b },
        On => if t > 0.0 { 1.0 } else { b },
    }
}

type Tab = [&'static [Voce]; 8];
/// a destra la palette B, a sinistra gira la tinta
const MIX: Voce = ("mix", Piu(1.0));
const TIN: Voce = ("tinta", Giro(150.0));

const TESSUTO: Tab = [
    &[("speed", Per(2.2)), ("pag", Piu(0.3))],
    &[("bal", Piu(-0.35)), ("parts", Piu(0.4))],
    &[("flow", Piu(0.3)), ("rot", Piu(0.3)), ("relief", Piu(0.35))],
    &[("zoom", Piu(0.6))],
    &[("lum", Piu(0.3)), ("height", Per(1.6))],
    &[("tri", Piu(1.0)), ("inten", Piu(0.35))],
    &[],
    &[("gran", Piu(0.7)), ("grain", Piu(0.4))],
];
const LAVA: Tab = [
    &[("vel", Per(2.2)), ("spinta", Per(1.5)), ("turb", Per(1.8))],
    &[("scala", Per(0.55)), ("pquant", Piu(0.4))],
    &[("rilievo", Per(1.7)), ("grinze", Per(2.0)), ("pieghe", Per(1.6))],
    &[],
    &[("lum", Per(1.4)), ("lucido", Piu(0.6))],
    &[MIX, TIN],
    &[],
    &[("grana", Piu(1.0)), ("granadim", Per(1.5))],
];
const CELLULE: Tab = [
    &[("speed", Per(1.6)), ("amp", Per(1.6)), ("gocr", Per(3.0))],
    &[("cel", Per(0.55)), ("tesd", Per(0.6))],
    &[("fus", Piu(0.8)), ("ruv", Per(1.8)), ("dis", Piu(0.5))],
    &[("zoom", Per(1.8)), ("gir", Su(12.0))],
    &[("inte", Per(1.4)), ("luc", Piu(0.5)), ("bag", Piu(0.5))],
    &[MIX, TIN],
    &[("scia", Piu(0.9)), ("mem", Per(1.6))],
    &[("sep", Piu(20.0)), ("mos", Piu(0.6)), ("bgr", Piu(1.5))],
];
const TESTI: Tab = [
    &[("speed", Per(2.0)), ("vel", Per(1.6)), ("camb", Per(3.0))],
    &[("n", Per(1.8)), ("car", Per(1.4))],
    &[("onda", Piu(1.0)), ("tors", Piu(1.0)), ("corpo", Per(1.5))],
    &[("dist", Per(0.6)), ("fuoco", Per(0.6)), ("orb", Su(12.0))],
    &[("inte", Per(1.5)), ("bag", Piu(0.6)), ("gigl", Piu(0.4))],
    &[MIX, TIN, ("tvar", Piu(0.6))],
    &[("scia", Piu(0.9))],
    &[("onm", On), ("mosh", Piu(0.6)), ("glit", Piu(0.3)), ("tag", Piu(0.5))],
];
const VELI: Tab = [
    &[("speed", Per(2.0)), ("amp", Per(1.5)), ("evo", Per(1.8))],
    &[("n", Per(1.6)), ("np", Per(1.4))],
    &[("piega", Per(1.8)), ("strap", Per(1.8)), ("pizz", Piu(0.4))],
    &[("dist", Per(0.6)), ("fuoco", Per(0.6)), ("orb", Su(12.0))],
    &[("inte", Per(1.5)), ("bag", Piu(0.5)), ("luce", Piu(0.4))],
    &[MIX, TIN, ("cvar", Piu(0.35))],
    &[("scia", Piu(0.9))],
    &[("mosh", Piu(0.6)), ("irr", Piu(0.8)), ("buchi", Piu(0.35))],
];
const CORDE2: Tab = [
    &[("speed", Per(2.0)), ("wave", Piu(0.4)), ("rot", Per(1.8))],
    &[("lines", Per(1.8))],
    &[("weave", Piu(0.5)), ("fan", Piu(0.5)), ("deep", Piu(0.5))],
    &[("zoom", Per(1.6)), ("orb", Su(15.0))],
    &[("inte", Per(1.5)), ("bag", Piu(0.8)), ("tondo", Piu(0.5))],
    &[MIX, TIN],
    &[("scia", Piu(0.9))],
    &[("sep", Piu(25.0)), ("onm", On), ("mos", Piu(0.6))],
];
const CRESTE2: Tab = [
    &[("speed", Per(2.0)), ("evo", Per(1.8)), ("flu", Per(1.8))],
    &[("liv", Per(1.6)), ("lin", Piu(0.6))],
    &[("amp", Per(1.7)), ("ruv", Per(1.8)), ("aff", Piu(0.5))],
    &[("zoom", Per(1.6)), ("mar", Piu(1.0))],
    &[("inte", Per(1.5)), ("filo", Piu(1.2)), ("bag", Piu(0.6))],
    &[MIX, TIN],
    &[("scia", Piu(0.9))],
    &[("sep", Piu(25.0)), ("onm", On), ("mos", Piu(0.6)), ("gra", Piu(1.0))],
];
const RILIEVO: Tab = [
    &[("speed", Per(2.0)), ("ava", Per(1.6)), ("evo", Per(1.8))],
    &[("fr", Per(1.7)), ("gra", Per(1.8)), ("lin", Piu(0.6))],
    &[("fus", Piu(1.0)), ("amp", Per(1.7)), ("tor", Piu(0.8))],
    &[("dist", Per(0.6)), ("orb", Su(12.0))],
    &[("inte", Per(1.5)), ("sci", Piu(1.2)), ("bag", Piu(0.5))],
    &[MIX, TIN, ("cre", Piu(0.6))],
    &[("scia", Piu(0.9))],
    &[("sep", Piu(25.0)), ("onm", On), ("mos", Piu(0.6)), ("ruv", Piu(0.4))],
];
const LINEE: Tab = [
    &[("speed", Per(1.8)), ("vel", Per(1.8)), ("evo", Per(1.6)), ("imp", Piu(0.4))],
    &[("n", Per(1.9)), ("passo", Per(0.7))],
    &[("fus", Piu(1.0)), ("amp", Per(1.7)), ("tw", Piu(0.8))],
    &[("dist", Per(0.6)), ("fuoco", Per(0.6)), ("orb", Su(12.0))],
    &[("inte", Per(1.5)), ("bag", Piu(0.6)), ("nucleo", Piu(0.4))],
    &[MIX, TIN],
    &[("scia", Piu(0.9)), ("coda", Per(1.6))],
    &[("dis", Piu(0.6)), ("sep", Piu(25.0)), ("onm", On), ("mos", Piu(0.6))],
];
const RETTE: Tab = [
    &[("speed", Per(2.0)), ("evo", Per(1.8)), ("imp", Piu(0.5))],
    &[("pn", Per(1.6)), ("gq", Per(1.7)), ("rf", Per(1.6)), ("coll", Per(1.3))],
    &[("gdim", Per(1.5)), ("vol", Piu(0.6)), ("grot", Su(20.0))],
    &[("dist", Per(0.6)), ("fuoco", Per(0.6)), ("orb", Su(12.0))],
    &[("inte", Per(1.5)), ("bag", Piu(0.6)), ("nodi", Per(1.5))],
    &[MIX, TIN, ("gvc", Piu(0.5))],
    &[("scia", Piu(0.9))],
    &[("trat", Piu(0.5)), ("sep", Piu(25.0)), ("onm", On), ("mos", Piu(0.6))],
];
const FLUIDO: Tab = [
    &[("vel", Per(2.0)), ("pio", Per(2.2)), ("amp", Per(1.5))],
    &[("scala", Per(0.6)), ("det", Piu(1.5))],
    &[("warp", Piu(0.7)), ("cres", Piu(0.5))],
    &[("dist", Per(0.65)), ("giroc", Su(8.0))],
    &[("luce", Per(1.5)), ("luce2", Piu(0.5)), ("bag", Piu(0.5))],
    &[MIX, TIN],
    &[("scia", Piu(0.88))],
    &[("sep", Piu(12.0)), ("grana", Piu(0.25))],
];
const PLEXUS: Tab = [
    &[("vel", Per(2.0)), ("amp", Per(1.5)), ("scorri", Per(1.8)), ("urto", Piu(0.6))],
    &[("np", Per(1.6)), ("ldist", Per(1.3)), ("lmax", Per(1.4))],
    &[("corpo", Per(1.6)), ("racc", Piu(0.4)), ("irr", Piu(0.4))],
    &[("dist", Per(0.6)), ("giroy", Per(2.0))],
    &[("luce", Per(1.5)), ("bag", Piu(0.8)), ("lampo", Piu(0.5))],
    &[MIX, TIN],
    &[("scia", Piu(0.9))],
    &[("sep", Piu(12.0)), ("grana", Piu(0.25))],
];
const WIREFRAME: Tab = [
    &[("vrate", Per(2.0)), ("vita", Per(1.8)), ("nois", Piu(0.2)), ("onda", Per(1.5))],
    &[("det", Per(1.5)), ("liv", Per(1.6))],
    &[("gon", Piu(0.5)), ("tor", Piu(0.8)), ("esp", Su(0.4))],
    &[("zoom", Per(1.6)), ("gvel", Per(2.0))],
    &[("lumi", Per(1.5)), ("bag", Piu(0.5)), ("rim", Per(1.6))],
    &[MIX, TIN],
    &[("eco", Piu(0.6))],
    &[("abe", Piu(5.0)), ("smosh", On), ("mcon", Piu(0.5)), ("gra", Piu(0.4))],
];
const CRISTALLI: Tab = [
    &[("vrate", Per(2.0)), ("scor", Per(2.0)), ("vsci", Per(1.8))],
    &[("dens", Per(1.7)), ("ram", Per(1.6))],
    &[("dis", Per(1.8)), ("nod", Per(1.8)), ("ang", Piu(20.0))],
    &[("zoom", Per(1.6)), ("orb", Per(2.0))],
    &[("lumi", Per(1.4)), ("rif", Per(1.5)), ("sci", Piu(0.8)), ("bag", Piu(0.4))],
    &[MIX, TIN],
    &[],
    &[("abe", Piu(5.0)), ("smosh", On), ("mcon", Piu(0.5)), ("gra", Piu(0.3))],
];
const MICELIO: Tab = [
    &[("speed", Per(2.0)), ("curv", Per(1.8)), ("peso", Piu(0.3))],
    &[("curs", Per(1.6)), ("gra", Per(1.5))],
    &[("amp", Per(1.6)), ("rug", Piu(0.3)), ("cur", Piu(0.5))],
    &[("dist", Per(0.65)), ("fuoco", Per(0.65)), ("orb", Su(10.0))],
    &[("inte", Per(1.5)), ("bag", Piu(0.5)), ("riv", Piu(0.5))],
    &[MIX, TIN, ("nod", Piu(0.5))],
    &[("scia", Piu(0.9)), ("dec", Piu(0.08))],
    &[("tre", Piu(0.3)), ("sep", Piu(25.0)), ("onm", On), ("mos", Piu(0.6))],
];
const TAVOLE: Tab = [
    &[("speed", Per(2.0)), ("imp", Piu(0.4)), ("impv", Per(1.8))],
    &[("spess", Per(1.5)), ("grig", Piu(0.4)), ("ret", Piu(0.4))],
    &[("alt", Per(1.8)), ("stac", Per(1.8))],
    &[("dist", Per(0.6)), ("fuoco", Per(0.6)), ("orb", Su(12.0))],
    &[("bag", Piu(0.6)), ("impf", Per(1.6)), ("luc", Per(1.5)), ("riem", Piu(0.35))],
    &[MIX, TIN, ("gvc", Piu(0.5))],
    &[("scia", Piu(0.9))],
    &[("sep", Piu(25.0)), ("onm", On), ("mos", Piu(0.6))],
];
const BLOB: Tab = [
    &[],
    &[("maxb", Per(2.0)), ("lmax", Per(1.6)), ("ldist", Per(1.5))],
    &[("prag", Per(1.7)), ("th", Per(1.6)), ("bsz", Per(1.5))],
    &[("zoom", Per(1.6))],
    &[("vlum", Per(1.2)), ("dim", Piu(-0.25)), ("bag", Piu(0.8))],
    &[MIX, TIN],
    &[("scia", Piu(0.9))],
    &[("sep", Piu(15.0))],
];
const SPECTRA2: Tab = [
    &[("amp", Per(1.7)), ("fvel", Per(1.8)), ("vrate", Per(1.6)), ("giroF", Per(2.0))],
    &[("dett", Per(1.6))],
    &[("pros", Per(1.7)), ("riem", Piu(0.4))],
    &[("zoom", Per(1.5))],
    &[("lumi", Per(1.4)), ("bag", Piu(0.6)), ("spe", Per(1.5))],
    &[MIX, TIN],
    &[("scia", Piu(0.85)), ("mem", Per(1.5))],
    &[],
];
const GRIGLIE: Tab = [
    &[("vrate", Per(1.6)), ("bri", Per(2.0)), ("qua2", Piu(0.3))],
    &[("quan", Per(1.7)), ("den", Piu(0.25))],
    &[("cel", Per(1.6)), ("vari", Piu(0.4)), ("mor", Piu(6.0))],
    &[("zoom", Per(1.5)), ("srot", On), ("gvel", Su(10.0))],
    &[("lumi", Per(1.4)), ("bag", Piu(0.5))],
    &[MIX, TIN],
    &[("sci", Piu(0.6))],
    &[("abe", Piu(5.0)), ("smosh", On), ("mcon", Piu(0.5)), ("gra", Piu(0.3))],
];
const PROCESSI: Tab = [
    &[("vrate", Per(2.0)), ("vel", Per(1.5)), ("imp", Per(1.5))],
    &[("quan", Per(1.7))],
    &[("forz", Per(1.6)), ("err", Piu(0.6)), ("cur", Piu(0.6))],
    &[("zoom", Per(1.5)), ("srot", On), ("gvel", Su(10.0))],
    &[("lumi", Per(1.4)), ("bag", Piu(0.5)), ("th", Per(1.5))],
    &[MIX, TIN, ("stac", Piu(0.4))],
    &[("mem", Piu(0.35))],
    &[("abe", Piu(5.0)), ("smosh", On), ("mcon", Piu(0.5)), ("gra", Piu(0.3))],
];
const DATI: Tab = [
    &[("vrate", Per(1.7)), ("vsc", Per(1.7)), ("imp", Per(1.5))],
    &[("quan", Per(1.6)), ("den", Piu(0.25))],
    &[("amp", Per(1.6)), ("turb", Piu(0.6)), ("esp", Su(0.5))],
    &[("zoom", Per(1.6)), ("gvel", Per(2.0))],
    &[("lumi", Per(1.4)), ("bag", Piu(0.5)), ("th", Per(1.5))],
    &[MIX, TIN],
    &[("sci", Piu(0.6))],
    &[("ordi", Piu(0.4)), ("abe", Piu(5.0)), ("smosh", On), ("mcon", Piu(0.5))],
];

pub const TUTTI: [(&str, &Tab); 21] = [
    ("tessuto", &TESSUTO), ("lava", &LAVA), ("cellule", &CELLULE), ("testi", &TESTI), ("veli", &VELI), ("corde2", &CORDE2), ("creste2", &CRESTE2),
    ("rilievo", &RILIEVO), ("linee", &LINEE), ("rette", &RETTE), ("fluido", &FLUIDO), ("plexus", &PLEXUS), ("wireframe", &WIREFRAME),
    ("cristalli", &CRISTALLI), ("micelio", &MICELIO), ("tavole", &TAVOLE), ("blob", &BLOB), ("spectra2", &SPECTRA2), ("griglie", &GRIGLIE),
    ("processi", &PROCESSI), ("dati", &DATI),
];

/// i parametri mossi dalla manopola `k` (0-7) di un generatore; vuoto = manopola spenta
pub fn voci(g: &str, k: usize) -> &'static [Voce] {
    TUTTI.iter().find(|t| t.0 == g).and_then(|t| t.1.get(k)).copied().unwrap_or(&[])
}
pub fn ha(g: &str) -> bool { TUTTI.iter().any(|t| t.0 == g) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn al_centro_il_look() {
        for m in [Per(2.0), Piu(1.0), Su(1.0), Giro(90.0), On] {
            assert_eq!((valore(m, 0.7, 0.5), valore(m, 0.7, 0.51)), (0.7, 0.7));
        }
        assert_eq!((valore(Per(2.0), 3.0, 1.0), valore(Per(2.0), 3.0, 0.0)), (6.0, 1.5));
        assert_eq!((valore(Su(10.0), -4.0, 1.0), valore(Su(10.0), -4.0, 0.0)), (-14.0, -4.0));
        assert_eq!((valore(Giro(90.0), 300.0, 0.0), valore(Giro(90.0), 300.0, 1.0)), (30.0, 300.0));
        assert_eq!((valore(On, 0.0, 0.8), valore(On, 0.0, 0.2)), (1.0, 0.0));
    }

    #[test]
    fn un_parametro_una_manopola() {
        for (g, t) in TUTTI {
            let mut v: Vec<&str> = t.iter().flat_map(|x| x.iter().map(|y| y.0)).collect();
            let n = v.len();
            v.sort();
            v.dedup();
            assert_eq!(v.len(), n, "{g}");
        }
    }
}
