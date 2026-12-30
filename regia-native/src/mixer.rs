//! Canali e mixer della Regia nativa (seconda parte, 1/12/2026): lo stato come lo dice il motore,
//! i comandi da mandargli e le etichette delle sorgenti. Niente interfaccia qui.
//!
//! Il motore fa tutto da solo, anche le dissolvenze (a ogni frame): la Regia manda comandi singoli
//! (`ch.set` con fader e `fade`, `xf`, `master`, `regia.model` per la transizione) e mostra lo stato
//! che torna 4 volte al secondo. Un controllo toccato qui da meno di un secondo non si fa
//! riportare indietro dallo stato (arriva in ritardo).

use serde_json::{Map, Value, json};
use std::time::{Duration, Instant};

/// generatori del motore, nell'ordine e con i nomi della Regia web (GENS, senza "Testo")
pub const GENS: [(&str, &str); 35] = [
    ("spectra", "Spectra (analisi audio)"),
    ("plasma", "Plasma"),
    ("tessuto", "Tessuto"),
    ("corde2", "Tessuto Corde"),
    ("corde", "Corde cinetiche"),
    ("creste2", "Tessuto Creste"),
    ("creste", "Creste"),
    ("rilievo", "Tessuto Rilievo"),
    ("linee", "Tessuto Linee"),
    ("rette", "Tessuto Rette"),
    ("fluido", "Tessuto Fluido"),
    ("plexus", "Tessuto Plexus"),
    ("wireframe", "Tessuto Wireframe"),
    ("cristalli", "Tessuto Cristalli"),
    ("micelio", "Tessuto Micelio"),
    ("tavole", "Tessuto PCB e città"),
    ("blob", "Tessuto Blob"),
    ("spectra2", "Tessuto Spectra"),
    ("griglie", "Tessuto Griglie"),
    ("processi", "Tessuto Processi"),
    ("dati", "Tessuto Dati"),
    ("lava", "Tessuto Lava"),
    ("cellule", "Tessuto Cellule"),
    ("testi", "Tessuto Testi"),
    ("veli", "Tessuto Veli"),
    ("tunnel", "Tunnel"),
    ("bars", "Barre"),
    ("particles", "Particelle"),
    ("noise", "Rumore"),
    ("gradient", "Gradiente"),
    ("grid", "Griglia"),
    ("testcard", "Test card"),
    ("solid", "Colore"),
    ("black", "Nero"),
    ("strobe", "Strobo"),
];

/// effetti per canale (terza parte, 2/12): chiave del motore, etichetta, minimo, massimo, valore
/// iniziale, unita' per il numero. Limiti dei cursori della Regia web (PARAMS); "pct" = 0..1 in %
/// effetti sul programma (28/12, la "Composition" della Regia web v56): chiave del motore (comando `prog`,
/// `comp` nel set), etichetta, minimo, massimo, valore iniziale. I primi quattro accendono, gli altri regolano
/// (29/12, v66: bianchi in colore, Shift Glitch). `gbl` e' un nome nel motore e nel set, qui la posizione in PROG_UNIONI
pub const NPROG: usize = 17;
pub const PROG: [(&str, &str, f64, f64, f64); NPROG] = [
    ("con", "Contrasto", 0.0, 1.0, 0.0),
    ("lim", "Abbassa tutto", 0.0, 1.0, 0.0),
    ("gli", "Glitch", 0.0, 1.0, 0.0),
    ("kal", "Caleidoscopio", 0.0, 1.0, 0.0),
    ("wht", "Bianchi in colore (VJ)", 0.0, 1.0, 0.7),
    ("gaud", "Glitch · Segue l'audio", 0.0, 3.0, 1.0),
    ("kseg", "Caleido · Spicchi", 2.0, 24.0, 6.0),
    ("krot", "Caleido · Giro", -0.3, 0.3, 0.03),
    ("kzoom", "Caleido · Zoom", 0.5, 3.0, 1.0),
    ("gf", "Shift · Frequenza", 0.0, 1.0, 0.77),
    ("gv", "Shift · Verticale", 0.0, 1.0, 1.0),
    ("gh", "Shift · Orizzontale", 0.0, 1.0, 0.07),
    ("gs", "Shift · Misura", 0.0, 1.0, 0.36),
    ("gfall", "Shift · Discesa", 0.0, 1.0, 0.47),
    ("gmode", "Glitch · Direzione", 0.0, 3.0, 3.0),
    ("gbl", "Shift · Unione", 0.0, 4.0, 0.0),
    ("gbk", "Shift · Sfondo nero", 0.0, 1.0, 0.0),
];
/// da qui in poi non sono cursori; quelli dello shift (gli ultimi cinque cursori) si vedono solo con quel glitch
pub const PROG_MODO: usize = 14;
pub const PROG_SHIFT: usize = 9;
pub const PROG_UNIONI: [&str; 5] = ["lighter", "screen", "difference", "lighten", "source-over"];
fn prog_da(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(b) => Some(*b as u8 as f64),
        Value::String(s) => PROG_UNIONI.iter().position(|u| u == s).map(|i| i as f64),
        n => n.as_f64(),
    }
}
pub fn prog_text(k: usize, v: f64) -> String {
    match k {
        0..=4 | 9..=13 => format!("{:.0} %", v * 100.0),
        6 => format!("{v:.0}"),
        _ => format!("{v:.2}"),
    }
}

pub const NFX: usize = 16;
pub const FX: [(&str, &str, f64, f64, f64, &str); NFX] = [
    ("zoom", "Scala", 0.25, 4.0, 1.0, "x"),
    ("rot", "Rotazione", -180.0, 180.0, 0.0, "°"),
    ("fhue", "Colore", -180.0, 180.0, 0.0, "°"),
    ("hspin", "Rotazione colore", -360.0, 360.0, 0.0, "°/s"),
    ("sat", "Saturazione", 0.0, 300.0, 100.0, "%"),
    ("bri", "Luminosità", 0.0, 200.0, 100.0, "%"),
    ("con", "Contrasto", 0.0, 300.0, 100.0, "%"),
    ("inv", "Inversione", 0.0, 1.0, 0.0, "pct"),
    ("blur", "Sfocatura", 0.0, 40.0, 0.0, "px"),
    ("noise", "Rumore", 0.0, 1.0, 0.0, "pct"),
    ("deform", "Deforma", 0.0, 1.0, 0.0, "pct"),
    ("dfreq", "Onde della deformazione", 1.0, 20.0, 4.0, ""),
    // 22/12: profondita' finta (dalla luminosita') e stereoscopia, passaggi del motore dopo il canale
    ("depth", "Profondità", 0.0, 1.0, 0.0, "pct"),
    ("dsty", "Stile profondità", 0.0, 2.0, 0.0, "dsty"),
    ("stereo", "Stereoscopia", 0.0, 1.0, 0.0, "pct"),
    ("smode", "Modo stereo", 0.0, 1.0, 0.0, "smode"),
];

/// generatore "tessuto" (22/12, video-engine/src/tessuto.rs): chiave del motore, etichetta, limiti,
/// valore iniziale, unita'. Stessi nomi e limiti della pagina Tessuto v8
pub const NTES: usize = 39;
pub const TES: [(&str, &str, f64, f64, f64, &str); NTES] = [
    ("speed", "Velocità", 0.0, 3.0, 1.0, ""),
    ("zoom", "Zoom", -1.0, 1.0, 0.35, ""),
    ("rot", "Rotazione", 0.0, 1.0, 0.3, ""),
    ("drift", "Deriva del centro", 0.0, 1.0, 0.5, ""),
    ("flow", "Flusso", 0.0, 1.0, 0.12, ""),
    ("min", "Dettaglio minimo", 0.0, 5.0, 0.0, ""),
    ("max", "Dettaglio massimo", 2.0, 7.0, 4.0, ""),
    ("bal", "Celle piccole / masse grandi", 0.0, 1.0, 0.5, ""),
    ("zone", "Separazione tra zone", 0.0, 1.0, 1.0, ""),
    ("grain", "Grana", 0.0, 1.0, 0.5, ""),
    ("relief", "Contrasto rilievo", 0.0, 1.0, 0.5, ""),
    ("height", "Altezza rilievo", 0.0, 1.5, 0.45, ""),
    ("mass", "Ombre grandi", 0.0, 1.0, 0.5, ""),
    ("angle", "Direzione della luce", 0.0, 360.0, 180.0, "°"),
    ("lum", "Luminosità", 0.0, 1.0, 0.55, ""),
    ("vig", "Caduta della luce", 0.0, 1.0, 0.5, ""),
    ("inten", "Intensità colore", 0.0, 1.0, 0.4, ""),
    ("tri", "Mix dei tre colori", 0.0, 1.0, 0.0, ""),
    ("res", "Qualità", 0.0, 1.0, 0.0, "res"),
    ("parts", "Quantità particelle", 0.0, 1.0, 0.55, ""),
    ("psize", "Dimensione particelle", 0.0, 1.0, 0.15, ""),
    ("dep", "Deposito nei solchi", 0.0, 1.0, 0.25, ""),
    ("pag", "Agitazione particelle", 0.0, 1.0, 0.35, ""),
    ("tex", "Texture della materia", 0.0, 7.0, 1.0, "tex"),
    ("txa", "Rilievo texture", 0.0, 1.0, 0.5, ""),
    ("txd", "Chiaroscuro texture", 0.0, 1.0, 0.35, ""),
    ("tsc", "Finezza texture", 0.4, 5.0, 1.6, ""),
    ("tso", "Texture solo sulle zone lisce", 0.0, 1.0, 0.5, ""),
    ("tfl", "Texture segue la materia", 0.0, 1.0, 1.0, ""),
    ("gran", "Granulosità", 0.0, 1.0, 0.0, ""),
    ("gsize", "Dimensione granuli", 0.0, 1.0, 0.25, ""),
    ("dbass", "Audio bassi · Agisce su", 0.0, 9.0, 1.0, "tgt"),
    ("abass", "Audio bassi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dmid", "Audio medi · Agisce su", 0.0, 9.0, 2.0, "tgt"),
    ("amid", "Audio medi · Quantità", 0.0, 1.0, 0.0, ""),
    ("dhigh", "Audio alti · Agisce su", 0.0, 9.0, 4.0, "tgt"),
    ("ahigh", "Audio alti · Quantità", 0.0, 1.0, 0.0, ""),
    ("dkick", "Audio kick · Agisce su", 0.0, 9.0, 1.0, "tgt"),
    ("akick", "Audio kick · Quantità", 0.0, 1.0, 0.0, ""),
];
/// bersagli dell'audio (tessuto::TARGETS del motore)
pub const TES_TGT: [&str; 10] = ["Nessuno", "Spinta", "Altezza rilievo", "Contrasto rilievo", "Granuli", "Particelle", "Texture", "Rotazione", "Luminosità", "Mix colori"];
/// i granuli dei preset che non li dicono: il valore iniziale della pagina (nel motore e' 0, per i
/// set salvati prima della v8)
pub const TES_GRAN: f64 = 0.4;
/// audio e qualita': i preset e i casuali non li toccano
pub fn tes_fisso(k: &str) -> bool {
    matches!(k, "res" | "abass" | "amid" | "ahigh" | "akick" | "dbass" | "dmid" | "dhigh" | "dkick")
}
/// "Casuale" della pagina: forma, movimento, granuli, texture, particelle e luce (non i colori)
fn tes_random() -> Vec<(&'static str, f64)> {
    let r = |a: f64, b: f64| (crate::pagina::r(a, b) * 100.0).round() / 100.0;
    vec![
        ("speed", r(0.4, 1.4)), ("zoom", r(-0.5, 0.8)), ("rot", r(0.0, 0.9)), ("drift", r(0.2, 1.0)), ("flow", r(0.0, 1.0)),
        ("min", r(0.0, 2.5)), ("max", r(4.0, 6.8)), ("bal", r(0.2, 0.8)), ("relief", r(0.35, 0.65)), ("height", r(0.1, 1.1)),
        ("gran", r(0.0, 0.9)), ("gsize", r(0.0, 0.7)), ("tex", r(0.0, 7.99).floor()), ("txa", r(0.2, 0.9)), ("txd", r(0.1, 0.7)),
        ("tsc", r(0.7, 3.5)), ("tso", r(0.0, 1.0)), ("parts", r(0.0, 1.0)), ("psize", r(0.05, 0.5)), ("dep", r(0.0, 0.8)),
        ("pag", r(0.1, 0.8)), ("angle", r(0.0, 360.0).round()),
    ]
}
/// tipi di texture della materia (come la pagina, senza "Immagine tua")
pub const TES_TEX: [&str; 8] = ["Nessuna", "Pietra", "Carta", "Tela", "Crepe", "Pori", "Fibre", "Metallo spazzolato"];
/// preset della pagina (le chiavi che il motore non ha ancora, texture e particelle, restano fuori)
pub const TES_PRE: [(&str, &[(&str, f64)]); 6] = [
    ("Base", &[]),
    ("Cellule", &[("min", 2.2), ("max", 4.6), ("bal", 0.45), ("zoom", 0.2), ("flow", 0.2), ("relief", 0.6), ("tex", 2.0)]),
    ("Pelle", &[("min", 0.0), ("max", 6.5), ("bal", 0.75), ("zoom", 0.12), ("speed", 0.5), ("relief", 0.38), ("flow", 0.5), ("tex", 5.0), ("tsc", 2.0)]),
    ("Lava", &[("min", 1.4), ("max", 6.0), ("bal", 0.6), ("zoom", 0.6), ("flow", 0.9), ("relief", 0.62), ("speed", 0.8), ("height", 1.0), ("tex", 4.0), ("txd", 0.6)]),
    ("Polvere", &[("min", 0.0), ("max", 3.6), ("bal", 0.25), ("zoom", 0.5), ("relief", 0.55), ("flow", 0.4), ("tex", 1.0), ("tsc", 3.0), ("parts", 1.0), ("psize", 0.2), ("pag", 0.7), ("gran", 0.8), ("gsize", 0.15)]),
    ("Risucchio", &[("zoom", -0.6), ("rot", 0.8), ("flow", 0.3)]),
];
/// generatore "spectra" (22/12, video-engine/src/spectra.rs, Spectra della Regia v15): chiave,
/// etichetta, limiti, valore iniziale, tipo. Vista, palette, scala e interruttori come numeri
pub const NSPX: usize = 6;
pub const SPX: [(&str, &str, f64, f64, f64, &str); NSPX] = [
    ("view", "Vista", 0.0, 12.0, 0.0, "view"),
    ("pal", "Palette", 0.0, 4.0, 0.0, "pal"),
    ("log", "Frequenze", 0.0, 1.0, 1.0, "log"),
    ("gain", "Guadagno", 0.3, 4.0, 1.2, "x"),
    ("speed", "Velocità spettrogramma", 1.0, 8.0, 2.0, "int"),
    ("labels", "Etichette e scale", 0.0, 1.0, 1.0, "onoff"),
];
pub const SPX_VIEWS: [(&str, &str); 13] = [
    ("1", "1 · Spettrogramma"), ("2", "2 · Waterfall"), ("3", "3 · Spettro"), ("4", "4 · Oscilloscopio"), ("5", "5 · Bande nel tempo"),
    ("6", "6 · Barre"), ("7", "7 · Radiale"), ("8", "8 · Fase (Lissajous)"), ("9", "9 · Strumenti"), ("10", "10 · Livello nel tempo"),
    ("11", "11 · Matrice bande"), ("gA", "Griglia 4 viste"), ("gB", "Griglia 6 viste"),
];
pub const SPX_PAL: [&str; 5] = ["Ghiaccio", "Ambra", "Fosforo", "Magma", "Spettrale"];
pub fn spx_home() -> [f64; NSPX] {
    SPX.map(|f| f.4)
}
pub fn spx_text(k: usize, v: f64) -> String {
    let i = v.round().max(0.0) as usize;
    match SPX.get(k).map(|f| f.5).unwrap_or("") {
        "view" => SPX_VIEWS[i.min(SPX_VIEWS.len() - 1)].1.into(),
        "pal" => SPX_PAL[i.min(SPX_PAL.len() - 1)].into(),
        "log" => if v > 0.5 { "Logaritmiche".into() } else { "Lineari".into() },
        "onoff" => if v > 0.5 { "Sì".into() } else { "No".into() },
        "int" => format!("{i}"),
        _ => format!("{v:.2}×"),
    }
}
/// valore per il motore (vista come chiave, interruttori come vero/falso)
fn spx_value(k: usize, v: f64) -> Value {
    let i = v.round().max(0.0) as usize;
    match SPX[k].5 {
        "view" => json!(SPX_VIEWS[i.min(SPX_VIEWS.len() - 1)].0),
        "pal" | "int" => json!(i),
        "log" | "onoff" => json!(v > 0.5),
        _ => json!(v),
    }
}
/// stato del motore -> numeri dei cursori
fn spx_from(o: &Value) -> [f64; NSPX] {
    let mut v = spx_home();
    for (k, f) in SPX.iter().enumerate() {
        let x = &o[f.0];
        v[k] = match f.5 {
            "view" => x.as_str().map(String::from).or(x.as_u64().map(|n| n.to_string())).and_then(|s| SPX_VIEWS.iter().position(|z| z.0 == s)).map(|p| p as f64).unwrap_or(f.4),
            "log" | "onoff" => x.as_bool().map(|b| if b { 1.0 } else { 0.0 }).unwrap_or(f.4),
            _ => x.as_f64().unwrap_or(f.4),
        };
    }
    v
}

/// generatore "corde" (23/12, video-engine/src/corde.rs, la pagina Corde cinetiche): chiave, etichetta,
/// limiti, valore iniziale, tipo. Stessi nomi e limiti della pagina; i movimenti partono da "Proiezione"
pub const NCDE: usize = 35;
pub const CDE: [(&str, &str, f64, f64, f64, &str); NCDE] = [
    ("speed", "Velocità", 0.1, 4.0, 1.0, "x"),
    ("zoom", "Zoom", 0.4, 2.2, 0.96, "x"),
    ("lines", "Linee per ventaglio", 8.0, 90.0, 36.0, "int2"),
    ("fans", "Ventagli", 2.0, 24.0, 6.0, "int"),
    ("width", "Spessore", 0.3, 4.0, 1.0, "x"),
    ("pal", "Colori", 0.0, 11.0, 0.0, "pal"),
    ("white", "Linee bianche", 0.0, 1.0, 0.08, "pct"),
    ("round", "Forma", 0.0, 1.0, 0.0, "round"),
    ("lock", "Figura", 0.0, 1.0, 0.0, "lock"),
    ("breath", "Nodi · Respiro", 0.0, 1.0, 0.0, "pct"),
    ("wave", "Nodi · Onda", 0.0, 1.0, 0.5, "pct"),
    ("orbit", "Nodi · Orbite", 0.0, 1.0, 0.0, "pct"),
    ("fan", "Linee · Ventaglio", 0.0, 1.0, 0.0, "pct"),
    ("drift", "Linee · Deriva moiré", 0.0, 1.0, 0.3, "pct"),
    ("weave", "Linee · Tessitura", 0.0, 1.0, 0.0, "pct"),
    ("pluck", "Linee · Corda pizzicata", 0.0, 1.0, 0.0, "pct"),
    ("rot", "Figura · Rotazione ← →", -1.0, 1.0, 0.15, "pct"),
    ("tunnel", "Figura · Tunnel", 0.0, 1.0, 0.0, "pct"),
    ("twin", "Figura · Doppio strato", 0.0, 1.0, 0.0, "pct"),
    ("deep", "Figura · 3D", 0.0, 1.0, 0.0, "pct"),
    ("hue", "Figura · Scorrimento colore", 0.0, 1.0, 0.0, "pct"),
    ("wander", "Forme · Corrente", 0.0, 1.0, 0.0, "pct"),
    ("spring", "Forme · Molla", 0.0, 1.0, 0.0, "pct"),
    ("burst", "Forme · Esplosione", 0.0, 1.0, 0.0, "pct"),
    ("grav", "Forme · Gravità", 0.0, 1.0, 0.0, "pct"),
    ("snap", "Forme · Scatti", 0.0, 1.0, 0.0, "pct"),
    ("frame", "Forme · Cornice", 0.0, 1.0, 0.0, "pct"),
    ("harp", "Forme · Arpa", 0.0, 1.0, 0.0, "pct"),
    ("stretch", "Forme · Stiramento", 0.0, 1.0, 0.0, "pct"),
    ("pulse", "Forme · Impulsi", 0.0, 1.0, 0.0, "pct"),
    ("mirror", "Forme · Specchio", 0.0, 1.0, 0.0, "pct"),
    ("akick", "Audio · Cassa → pizzica le corde", 0.0, 1.0, 0.7, "pct"),
    ("abass", "Audio · Bassi → muovono i nodi", 0.0, 1.0, 0.6, "pct"),
    ("amid", "Audio · Medi → rotazione", 0.0, 1.0, 0.5, "pct"),
    ("ahigh", "Audio · Alti → colore e spessore", 0.0, 1.0, 0.4, "pct"),
];
/// Creste (23/12, video-engine/src/creste.rs, la pagina Creste Video): l'onda di colore va su ogni
/// canale ("fx"), il generatore "creste" la ha sempre. Chiave, etichetta, limiti, iniziale, tipo
pub const NCRS: usize = 31;
pub const CRS: [(&str, &str, f64, f64, f64, &str); NCRS] = [
    ("fx", "Onda Creste sul canale", 0.0, 1.0, 0.0, "onoff"),
    ("shape", "Forma", 0.0, 8.0, 7.0, "shape"),
    ("seed", "Seed", 0.0, 9999.0, 71.0, "int"),
    ("plate", "Tavola SU/P", 0.0, 13.0, 0.0, "plate"),
    ("relief", "Rilievo", 0.5, 1.25, 1.0, "pct"),
    ("fog", "Foschia", 0.0, 1.8, 1.0, "pct"),
    ("power", "Luce", 0.5, 1.3, 1.0, "pct"),
    ("seq", "Sequenza", 0.0, 2.0, 0.0, "seq"),
    ("every", "Sequenza · Intervallo", 2.0, 60.0, 8.0, "sec"),
    ("loop", "Loop (vento, nuovo a ogni loop)", 1.0, 60.0, 12.0, "sec"),
    ("mix", "Effetto", 0.0, 1.0, 0.94, "pct"),
    ("con", "Contrasto", 0.0, 3.0, 1.0, "pct"),
    ("bri", "Luminosità", -1.0, 1.0, 0.0, "pct"),
    ("period", "Passaggio onda", 1.0, 120.0, 12.0, "sec"),
    ("amp", "Onda", 0.0, 1.0, 1.0, "pct"),
    ("phase", "Fase", 0.0, 1.0, 0.0, "deg"),
    ("cover", "Nuvole · Copertura", 0.0, 1.0, 0.54, "pct"),
    ("size", "Nuvole · Scala", 0.3, 2.5, 1.0, "pct"),
    ("detail", "Nuvole · Dettaglio", 0.0, 1.0, 0.72, "pct"),
    ("sun", "Nuvole · Angolo luce", 0.0, 360.0, 135.0, "deg360"),
    ("wind", "Nuvole · Vento", 0.0, 1.0, 0.46, "pct"),
    ("dir", "Nuvole · Direzione vento", 0.0, 360.0, 10.0, "deg360"),
    ("px", "Particelle", 0.0, 2.0, 0.0, "pxmode"),
    ("pxsrc", "Particelle · Distribuzione", 0.0, 3.0, 0.0, "pxsrc"),
    ("pxcol", "Particelle · Colore", 0.0, 1.0, 0.0, "pxcol"),
    ("count", "Particelle · Densità", 1.0, 100.0, 44.0, "int"),
    ("psize", "Particelle · Raggio", 0.3, 6.0, 1.5, "pxr"),
    ("pmove", "Particelle · Movimento", 0.0, 120.0, 14.0, "int"),
    ("opac", "Particelle · Opacità", 0.0, 1.0, 0.85, "pct"),
    ("gate", "Particelle · Soglia", 0.0, 1.0, 0.12, "pct"),
    ("base", "Particelle · Immagine sotto", 0.0, 1.0, 0.42, "pct"),
];
/// colori delle Creste scelti nella Regia: chiave, etichetta, valore iniziale
pub const CRS_COLS: [(&str, &str, &str); 3] = [("dark", "Ombre", "#061f2a"), ("light", "Luci", "#ff795c"), ("tint", "Tinta particelle", "#ffd8b4")];
/// tavolozza rapida (scuri per le ombre, chiari per le luci)
pub const CRS_PAL: [&str; 12] = ["#000000", "#061f2a", "#101828", "#2b0f3a", "#0a2a1f", "#3a0b0b", "#ff795c", "#ffd166", "#7fdbff", "#f4f1de", "#ff4fd8", "#ffffff"];
/// "#rrggbb" valido, in minuscolo
pub fn hex_norm(s: &str) -> Option<String> {
    let t = s.trim().trim_start_matches('#');
    (t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{}", t.to_ascii_lowercase()))
}
pub fn hex_rgb(s: &str) -> [u8; 3] {
    let t = hex_norm(s).unwrap_or_else(|| "#000000".into());
    let p = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).unwrap_or(0);
    [p(1), p(3), p(5)]
}
/// tinta 0..360, saturazione e valore 0..1
pub fn rgb_hsv(c: [u8; 3]) -> (f64, f64, f64) {
    let [r, g, b] = c.map(|x| x as f64 / 255.0);
    let mx = r.max(g).max(b);
    let d = mx - r.min(g).min(b);
    let h = if d == 0.0 { 0.0 } else if mx == r { 60.0 * ((g - b) / d).rem_euclid(6.0) } else if mx == g { 60.0 * ((b - r) / d + 2.0) } else { 60.0 * ((r - g) / d + 4.0) };
    (h, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}
pub fn hsv_hex(h: f64, s: f64, v: f64) -> String {
    let (h, s, v) = (h.rem_euclid(360.0), s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let m = v - c;
    let f = |y: f64| ((y + m) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", f(r), f(g), f(b))
}
/// colori da mostrare per il canale: Ombre e Luci col Duotone, la tinta con le particelle a tinta
pub fn crs_cols(c: &Chan) -> Vec<(&'static str, &'static str, String)> {
    let duo = c.crs_raw["duo"].as_f64().unwrap_or(0.0) > 0.5;
    let tint = c.crs[22] > 0.5 && c.crs[24] > 0.5;
    CRS_COLS
        .iter()
        .filter(|(k, ..)| if *k == "tint" { tint } else { duo })
        .map(|(k, l, d)| (*k, *l, c.crs_raw[*k].as_str().and_then(hex_norm).unwrap_or_else(|| d.to_string())))
        .collect()
}
pub const CRS_PX: [&str; 3] = ["Spente", "Sulla superficie", "Solo particelle"];
pub const CRS_PXSRC: [&str; 4] = ["Superficie", "Contorni", "Luci", "Ombre"];
pub const CRS_SHAPES: [&str; 9] = ["Creste", "Marezzature", "Strappi", "Scansioni", "Sedimenti", "Filamenti", "Casuale", "SU/P · Décollage", "Nuvole"];
pub const CRS_SEQ: [&str; 3] = ["Fisso", "Temporizzato", "Nuovo a ogni loop"];
/// pulsanti della sezione: etichetta (l'ultimo solo col generatore)
pub const CRS_ACT: [&str; 4] = ["Creste", "Duotone", "Scambia colori", "Nuovo seed"];
pub fn crs_home() -> [f64; NCRS] {
    CRS.map(|f| f.4)
}
/// righe da mostrare: col generatore tutto tranne l'interruttore (i cursori delle nuvole solo con
/// Nuvole), sulle altre sorgenti l'interruttore e i colori; le particelle dappertutto (i dettagli
/// solo se accese)
pub fn crs_keys(is_gen: bool, v: &[f64; NCRS]) -> Vec<usize> {
    let shape = v[1].round() as i64;
    let px = v[22] > 0.5;
    (0..NCRS)
        .filter(|&k| {
            let key = CRS[k].0;
            if k == 22 { return true; }
            if k > 22 { return px; }
            if !is_gen { return k == 0 || (10..16).contains(&k); }
            if k == 0 { return false; }
            if k >= 16 { return shape == 8; }
            !(key == "plate" && shape != 7)
        })
        .collect()
}
pub fn crs_text(k: usize, v: f64) -> String {
    let i = v.round().max(0.0) as usize;
    match CRS.get(k).map(|f| f.5).unwrap_or("") {
        "onoff" => if v > 0.5 { "Acceso".into() } else { "Spento".into() },
        "shape" => CRS_SHAPES[i.min(8)].into(),
        "seq" => CRS_SEQ[i.min(2)].into(),
        "plate" => if i == 0 { "Dal seed".into() } else { format!("Tavola {i}") },
        "int" => format!("{i}"),
        "sec" => format!("{v:.1} s"),
        "deg" => format!("{:.0}°", v * 360.0),
        "deg360" => format!("{v:.0}°"),
        "pxmode" => CRS_PX[i.min(2)].into(),
        "pxsrc" => CRS_PXSRC[i.min(3)].into(),
        "pxcol" => if i == 0 { "Dalla superficie".into() } else { "Tinta".into() },
        "pxr" => format!("{v:.1} px"),
        _ => format!("{:.0}%", v * 100.0),
    }
}
fn crs_from(o: &Value) -> [f64; NCRS] {
    let mut v = crs_home();
    for (k, f) in CRS.iter().enumerate() {
        v[k] = o[f.0].as_f64().unwrap_or(f.4);
    }
    v
}

pub const CDE_PAL: [&str; 12] = ["Arcobaleno", "Fuoco", "Ghiaccio", "Rosso", "Bianco", "Bianco e rosso", "Neon", "Oro", "Bosco", "Tramonto", "Oceano", "Ultravioletto"];
/// combinazioni pronte della pagina: etichetta, chiave per il motore
pub const CDE_MIX: [(&str, &str); 5] = [("Proiezione", "proiezione"), ("Live", "live"), ("Libero", "libero"), ("A caso", "caso"), ("Azzera", "zero")];
pub fn cde_home() -> [f64; NCDE] {
    CDE.map(|f| f.4)
}
pub fn cde_text(k: usize, v: f64) -> String {
    let i = v.round().max(0.0) as usize;
    match CDE.get(k).map(|f| f.5).unwrap_or("") {
        "pal" => CDE_PAL[i.min(CDE_PAL.len() - 1)].into(),
        "round" => if v > 0.5 { "Tonda".into() } else { "Piena".into() },
        "lock" => if v > 0.5 { "Bloccata".into() } else { "Cambia".into() },
        "int" | "int2" => format!("{i}"),
        "pct" => format!("{:.0}%", v * 100.0),
        _ => format!("{v:.2}×"),
    }
}
fn cde_from(o: &Value) -> [f64; NCDE] {
    let mut v = cde_home();
    for (k, f) in CDE.iter().enumerate() {
        v[k] = o[f.0].as_f64().unwrap_or(f.4);
    }
    v
}

pub fn tes_home() -> [f64; NTES] {
    TES.map(|f| f.4)
}
pub fn tes_text(k: usize, v: f64) -> String {
    match TES.get(k).map(|f| f.5).unwrap_or("") {
        "res" => if v > 0.5 { "720 righe".into() } else { "540 righe (leggera)".into() },
        "tgt" => TES_TGT[(v.round().max(0.0) as usize).min(TES_TGT.len() - 1)].into(),
        "tex" => TES_TEX[(v.round().max(0.0) as usize).min(TES_TEX.len() - 1)].into(),
        "°" => format!("{v:.0}°"),
        _ => format!("{v:.2}"),
    }
}

/// reattivita' audio (2/12): effetti mossi dal suono (ATGT della Regia web) e bande (ABANDS)
pub const ATGT: [(&str, &str); 5] = [("scale", "Scala"), ("noise", "Rumore"), ("deform", "Deforma"), ("color", "Colore"), ("spin", "Rotazione colore")];
pub const ABANDS: [(&str, &str); 6] = [("off", "Spento"), ("low", "Bassi"), ("mid", "Medi"), ("high", "Alti"), ("level", "Livello"), ("beat", "Colpo")];
const AUD_HOME: [(usize, f64); 5] = [(0, 0.4), (0, 0.6), (0, 0.5), (0, 0.5), (0, 0.5)];

/// sorgente del suono: chiave del motore ("off", "motore", "in:", "in:NOME") ed etichetta
pub fn audio_sources(mics: &[String], local: bool) -> Vec<(String, String)> {
    let mut v = vec![("off".to_string(), "Spenta".to_string())];
    if local {
        // Standalone: il motore suona le clip, si analizza quello (come "Analizza" della v8)
        v.push(("clip".into(), "Audio delle clip e dei cue".into()));
        v.push(("both:".into(), "Clip + ingresso predefinito".into()));
        v.extend(mics.iter().map(|m| (format!("both:{m}"), format!("Clip + {m}"))));
    } else {
        v.push(("motore".into(), "Motore audio (mix della Console)".into()));
    }
    v.push(("in:".into(), "Ingresso predefinito di Windows".into()));
    v.extend(mics.iter().map(|m| (format!("in:{m}"), format!("Ingresso: {m}"))));
    v
}

/// testo disegnato dal motore (2/12): caratteri, animazioni e sfondi della Regia web (TFONTS, TANIM)
pub const TFONTS: [&str; 10] = ["Barlow Condensed", "Bebas Neue", "Inter", "Space Grotesk", "Playfair Display", "Archivo Black", "JetBrains Mono", "Georgia", "Helvetica", "Courier New"];
pub const TANIM: [(&str, &str); 7] = [("none", "Fisso"), ("pulse", "Pulsa"), ("type", "Macchina da scrivere"), ("lines", "Una riga alla volta"), ("words", "Una parola alla volta"), ("crawl", "Scorrimento orizzontale"), ("roll", "Titoli di coda")];
pub const TBG: [(&str, &str); 3] = [("none", "Trasparente"), ("band", "Fascia dietro al testo"), ("full", "Pieno")];

/// stili rapidi della Regia web (TPRE): nome e chiavi da cambiare
pub fn text_presets() -> Vec<(&'static str, Value)> {
    vec![
        ("Titolo", json!({ "font": "Bebas Neue", "w": 400, "size": 16, "align": "center", "valign": "middle", "anim": "none", "ol": 0, "up": true, "bg": "none", "lh": 1.05 })),
        ("Sopratitolo", json!({ "font": "Inter", "w": 700, "size": 5.5, "align": "center", "valign": "bottom", "anim": "none", "ol": 6, "olc": "#000000", "up": false, "bg": "none", "lh": 1.2 })),
        ("Scorrimento", json!({ "font": "Barlow Condensed", "w": 700, "size": 7, "valign": "bottom", "anim": "crawl", "bg": "band", "bgc": "#000000", "ol": 0, "up": false })),
        ("Parole", json!({ "font": "Archivo Black", "w": 400, "size": 24, "align": "center", "valign": "middle", "anim": "words", "up": true, "ol": 0, "bg": "none" })),
        ("Titoli di coda", json!({ "font": "Inter", "w": 400, "size": 4.5, "align": "center", "anim": "roll", "lh": 1.6, "ol": 0, "up": false, "bg": "none" })),
    ]
}

/// valore di un effetto come si legge accanto al cursore
pub fn fx_text(k: usize, v: f64) -> String {
    match FX.get(k).map(|f| f.5).unwrap_or("") {
        "x" => format!("{v:.2}x"),
        "pct" => format!("{:.0} %", v * 100.0),
        "%" => format!("{v:.0} %"),
        "px" => format!("{v:.1} px"),
        "dsty" => ["Kinect", "Linee", "Punti"][(v.round() as usize).min(2)].into(),
        "smode" => ["Anaglifo rosso/ciano", "Affiancato"][(v.round() as usize).min(1)].into(),
        "" => format!("{v:.1}"),
        u => format!("{v:.0}{u}"),
    }
}

fn fx_home() -> [f64; NFX] {
    FX.map(|f| f.4)
}

/// transizioni A/B (TRANS della Regia web)
pub const TRANS: [(&str, &str); 7] = [
    ("dissolve", "Dissolvenza"),
    ("add", "Additiva"),
    ("dip", "Dip to black"),
    ("blend", "Blend mode"),
    ("wipeL", "Wipe orizzontale"),
    ("wipeV", "Wipe verticale"),
    ("iris", "Iris"),
];

/// modi di fusione (BLENDS della Regia web)
pub const BLENDS: [(&str, &str); 20] = [
    ("source-over", "Normal"),
    ("add50", "Add 50"),
    ("lighter", "Add"),
    ("diff50", "Difference 50"),
    ("difference", "Difference"),
    ("subtract", "Subtract"),
    ("screen", "Screen"),
    ("multiply", "Multiply"),
    ("overlay", "Overlay"),
    ("exclusion", "Exclusion"),
    ("lighten", "Lighten"),
    ("darken", "Darken"),
    ("color-dodge", "Color dodge"),
    ("color-burn", "Color burn"),
    ("hard-light", "Hard light"),
    ("soft-light", "Soft light"),
    ("hue", "Hue"),
    ("saturation", "Saturation"),
    ("color", "Color"),
    ("luminosity", "Luminosity"),
];

/// lati del ritaglio, nell'ordine del motore (ChanCfg::crop)
pub const CROP: [(&str, &str); 4] = [("l", "Sinistra"), ("t", "Sopra"), ("r", "Destra"), ("b", "Sotto")];
pub const FITS: [(&str, &str); 3] = [("cover", "Riempi"), ("contain", "Intera"), ("stretch", "Stirata")];

pub const MAXCH: usize = 16;
const HOLD: Duration = Duration::from_millis(1000);

pub fn index_of(list: &[(&str, &str)], k: &str) -> usize {
    list.iter().position(|x| x.0 == k).unwrap_or(0)
}

/// nome leggibile di una sorgente del motore
pub fn src_label(s: &str) -> String {
    if s.is_empty() {
        return "— vuoto —".into();
    }
    if s == "text" {
        return "Testo".into();
    }
    if let Some(g) = GENS.iter().find(|g| g.0 == s) {
        return g.1.into();
    }
    if let Some(r) = s.strip_prefix("m:") {
        return r.rsplit('/').next().unwrap_or(r).into();
    }
    if let Some(n) = s.strip_prefix("ndi:") {
        return format!("NDI {n}");
    }
    if let Some(n) = s.strip_prefix("cam:") {
        return if n.is_empty() { "Webcam".into() } else { format!("Webcam {n}") };
    }
    // Tessuti della Regia web v56 che il motore non fa ancora
    if let Some(n) = gaia_link::regia::V56_NUOVI.iter().find(|x| x.0 == s) {
        return format!("{} (solo Regia web)", n.1);
    }
    match s {
        "live:test" => "Prova dal vivo".into(),
        "test" => "Test card".into(),
        _ if s.starts_with("canvas:") => "Testo (Regia web)".into(),
        _ if s.starts_with("x:") => format!("non nel motore ({})", &s[2..]),
        _ => s.rsplit(['/', '\\']).next().unwrap_or(s).into(),
    }
}

pub fn is_gen(s: &str) -> bool {
    GENS.iter().any(|g| g.0 == s)
}

pub fn is_file(s: &str) -> bool {
    s.starts_with("m:") || std::path::Path::new(s).is_absolute()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chan {
    pub src: String,
    pub status: String,
    pub bus: String,
    pub blend: String,
    pub fit: String,
    pub looping: bool,
    pub hue: f64,
    pub fader: f64,
    pub fader_to: Option<f64>,
    pub info: String, // misura e decoder, se e' un file o dal vivo
    pub fx: [f64; NFX], // nell'ordine di FX
    pub aud: [(usize, f64); 5], // per ogni effetto di ATGT: banda (indice in ABANDS) e quanto
    pub txt: Value,             // stile del testo (sorgente "text"), come lo dice il motore
    pub tes: [f64; NTES],       // parametri del Tessuto, nell'ordine di TES
    pub spx: [f64; NSPX],       // parametri di Spectra, nell'ordine di SPX
    pub crs: [f64; NCRS],       // Creste, nell'ordine di CRS
    pub crs_raw: Value,         // Creste come le manda il motore (anche i colori), per i preset
    pub cde: [f64; NCDE],       // parametri delle Corde, nell'ordine di CDE
    /// pagine Tessuto (Lava, Cellule...), nell'ordine di pagina::PAGINE
    pub pag: Vec<crate::pagina::Vals>,
    /// trasporto del canale: posizione e durata del video (0 = non e' un video), in pausa
    pub pos: f64,
    pub dur: f64,
    pub paused: bool,
    /// audio del file nel canale (Standalone): volume 0..2, muto, se il file ha l'audio
    pub vol: f64,
    pub amute: bool,
    pub has_audio: bool,
    /// upscaler del video (motore): 0 spento, poi la nitidezza 0..1
    pub up: f64,
    /// ritaglio della sorgente (19/12): sinistra, sopra, destra, sotto, 0..0.45
    pub crop: [f64; 4],
    /// misura della sorgente dal motore ("1280x720"), "" per i generatori
    pub size: String,
    /// parametri del Tessuto in movimento (rampe del motore): secondi che mancano
    pub ramp: Option<f64>,
}

/// "Arriva in": in quanto le manopole e i look arrivano al valore scelto. Le battute col bpm della griglia VJ
pub const RAMPE: [(&str, f64, bool); 10] = [
    ("subito", 0.0, false), ("1 s", 1.0, false), ("2 s", 2.0, false), ("4 s", 4.0, false), ("8 s", 8.0, false), ("16 s", 16.0, false), ("30 s", 30.0, false),
    ("4 battute", 4.0, true), ("8 battute", 8.0, true), ("16 battute", 16.0, true),
];

/// manopole girate su un canale: per ognuna la posizione e i parametri (posizione, valore del look, valore messo)
struct Mano {
    tessuto: &'static str,
    pos: [f64; 8],
    par: [Vec<(usize, f64, f64)>; 8],
    /// "Ferma qui" premuto: alla prossima lettura la manopola si mette dove sono rimasti i suoi parametri
    ferma: [bool; 8],
}
impl Default for Mano {
    fn default() -> Self { Mano { tessuto: "", pos: [0.5; 8], par: Default::default(), ferma: [false; 8] } }
}

impl Default for Chan {
    fn default() -> Self {
        Chan { src: String::new(), status: String::new(), bus: "A".into(), blend: "source-over".into(), fit: "cover".into(), looping: true, hue: 0.0, fader: 0.0, fader_to: None, info: String::new(), fx: fx_home(), aud: AUD_HOME, txt: Value::Null, tes: tes_home(), spx: spx_home(), cde: cde_home(), crs: crs_home(), crs_raw: Value::Null, pag: crate::pagina::home(), pos: 0.0, dur: 0.0, paused: false, vol: 1.0, amute: false, has_audio: false, up: 0.0, crop: [0.0; 4], size: String::new(), ramp: None }
    }
}

pub struct Mixer {
    /// posizione in RAMPE
    pub rampa: usize,
    pub bpm: f64,
    mano: std::collections::HashMap<usize, Mano>,
    pub chans: Vec<Chan>,
    pub xf: f64,
    pub xf_to: Option<f64>,
    pub master: f64,
    pub master_to: Option<f64>,
    pub trans: String,
    pub tblend: String,
    pub blackout: bool,
    pub fade_time: f64,
    /// uscita audio del motore (Standalone: scheda, volume, ascolto, livello); null = in show (VBAN)
    pub aout: Value,
    /// audio dei file verso la Console (Regia App): {clips, tracks, peak}; null nella Standalone
    pub acon: Value,
    /// PC in cui il motore cerca le sorgenti NDI
    pub ndi_ips: String,
    pub touch_ao: Option<Instant>,
    /// la Regia web manda i frame al motore (stato "regia"): comanda lei il mixer
    pub web: bool,
    pub got_state: bool,
    /// reattivita' audio: sorgente, regolazioni, inviluppi [bassi, medi, alti, livello, colpo],
    /// se il suono arriva, da dove o perche' no; ingressi trovati dal motore
    pub aud_src: String,
    pub aud_gain: f64,
    pub aud_release: f64,
    pub aud_beat: f64,
    pub aud_env: [f64; 5],
    pub aud_ok: bool,
    pub aud_note: String,
    pub mics: Vec<String>,
    touch_aud: Option<Instant>,
    /// scene (8, nel motore): piene, l'ultima richiamata, in corso; REC e Svuota = cosa fa il tocco
    pub scene_full: [bool; 8],
    pub scene_last: Option<usize>,
    pub scene_running: bool,
    pub scene_rec: bool,
    pub scene_clear: bool,
    touch_ch: Vec<Option<Instant>>,
    touch_fx: Vec<Option<Instant>>,
    /// i casuali usciti su ogni canale, per pagina (non si salvano), e l'ultimo pulsante usato
    /// palette nei casuali (vj.rs: modo, e il tema comune quando ce n'e' uno), l'ultima pronta di ogni canale
    pub pal_modo: String,
    pub pal_tema: Option<crate::tinte::Tema>,
    pal_ult: std::collections::HashMap<usize, String>,
    pag_hist: std::collections::HashMap<(usize, usize), (crate::cronologia::Cronologia, usize)>,
    /// i casuali del Tessuto
    tes_hist: std::collections::HashMap<usize, crate::cronologia::Cronologia>,
    touch_xf: Option<Instant>,
    touch_master: Option<Instant>,
    /// effetti sul programma, nell'ordine di PROG; quanto abbassa adesso il limite del bianco
    pub prog: [f64; NPROG],
    pub prog_giu: f64,
    /// il motore li sa fare
    pub prog_ok: bool,
    touch_prog: Option<Instant>,
    touch_trans: Option<Instant>,
}

impl Default for Mixer {
    fn default() -> Self {
        Mixer {
            rampa: 0,
            bpm: 120.0,
            mano: Default::default(),
            chans: Vec::new(),
            xf: 0.0,
            xf_to: None,
            master: 1.0,
            master_to: None,
            trans: "dissolve".into(),
            tblend: "difference".into(),
            blackout: false,
            fade_time: 2.0,
            aout: Value::Null,
            acon: Value::Null,
            ndi_ips: String::new(),
            touch_ao: None,
            web: false,
            got_state: false,
            aud_src: "off".into(),
            aud_gain: 1.8,
            aud_release: 0.6,
            aud_beat: 1.4,
            aud_env: [0.0; 5],
            aud_ok: false,
            aud_note: String::new(),
            mics: Vec::new(),
            touch_aud: None,
            scene_full: [false; 8],
            scene_last: None,
            scene_running: false,
            scene_rec: false,
            scene_clear: false,
            touch_ch: Vec::new(),
            touch_fx: Vec::new(),
            pal_modo: "mix".into(),
            pal_tema: None,
            pal_ult: Default::default(),
            pag_hist: Default::default(),
            tes_hist: Default::default(),
            touch_xf: None,
            touch_master: None,
            touch_trans: None,
            prog: PROG.map(|p| p.4),
            prog_giu: 0.0,
            prog_ok: false,
            touch_prog: None,
        }
    }
}

fn fresh(t: Option<Instant>) -> bool {
    t.is_some_and(|t| t.elapsed() < HOLD)
}

impl Mixer {
    /// stato del motore (4 volte al secondo)
    pub fn adopt(&mut self, v: &Value) {
        let Some(chs) = v["ch"].as_array() else { return };
        self.got_state = true;
        self.chans.resize_with(chs.len(), Chan::default);
        self.touch_ch.resize(chs.len(), None);
        self.touch_fx.resize(chs.len(), None);
        for (i, c) in chs.iter().enumerate() {
            let s = |k: &str, d: &str| c[k].as_str().unwrap_or(d).to_string();
            let mut info = Vec::new();
            if let Some(z) = c["size"].as_str() {
                info.push(z.to_string());
            }
            if let (Some(p), Some(d)) = (c["pos"].as_f64(), c["dur"].as_f64()) {
                if d > 0.0 {
                    info.push(format!("{} / {}", mmss(p), mmss(d)));
                }
            }
            let ch = &mut self.chans[i];
            ch.src = s("src", "");
            ch.status = s("status", "");
            ch.ramp = c["ramp"].as_f64();
            ch.bus = s("bus", "A");
            ch.blend = s("blend", "source-over");
            ch.fit = s("fit", "cover");
            ch.looping = c["loop"].as_bool().unwrap_or(true);
            ch.hue = c["hue"].as_f64().unwrap_or(0.0);
            ch.info = info.join(" · ");
            ch.dur = c["dur"].as_f64().unwrap_or(0.0);
            ch.pos = c["pos"].as_f64().unwrap_or(0.0);
            ch.paused = c["paused"].as_bool().unwrap_or(false);
            ch.has_audio = c["has_audio"].as_bool().unwrap_or(false);
            if !fresh(self.touch_fx[i]) {
                ch.vol = c["vol"].as_f64().unwrap_or(1.0);
                ch.amute = c["amute"].as_bool().unwrap_or(false);
                ch.up = c["up"].as_f64().unwrap_or(0.0);
                for (k, key) in CROP.iter().enumerate() { ch.crop[k] = c["crop"][key.0].as_f64().unwrap_or(0.0); }
            }
            ch.size = c["size"].as_str().unwrap_or("").to_string();
            if !fresh(self.touch_fx[i]) && c["txt"].is_object() {
                ch.txt = c["txt"].clone();
            }
            if !fresh(self.touch_fx[i]) && c["aud"].is_object() {
                for (k, t) in ATGT.iter().enumerate() {
                    let x = &c["aud"][t.0];
                    let b = x["b"].as_str().and_then(|b| ABANDS.iter().position(|z| z.0 == b)).unwrap_or(0);
                    ch.aud[k] = (b, x["a"].as_f64().unwrap_or(AUD_HOME[k].1));
                }
            }
            if !fresh(self.touch_fx[i]) && c["tes"].is_object() {
                for (k, f) in TES.iter().enumerate() {
                    ch.tes[k] = c["tes"][f.0].as_f64().unwrap_or(f.4);
                }
            }
            if !fresh(self.touch_fx[i]) && c["spx"].is_object() {
                ch.spx = spx_from(&c["spx"]);
            }
            if !fresh(self.touch_fx[i]) && c["cde"].is_object() {
                ch.cde = cde_from(&c["cde"]);
            }
            for (k, p) in crate::pagina::PAGINE.iter().enumerate() {
                if !fresh(self.touch_fx[i]) && c[p.key].is_object() {
                    ch.pag[k] = p.from(&c[p.key]);
                }
            }
            if !fresh(self.touch_fx[i]) && c["crs"].is_object() {
                ch.crs = crs_from(&c["crs"]);
                ch.crs_raw = c["crs"].clone();
            }
            if !fresh(self.touch_fx[i]) && c["fx"].is_object() {
                for (k, f) in FX.iter().enumerate() {
                    ch.fx[k] = c["fx"][f.0].as_f64().unwrap_or(f.4);
                }
            }
            if !fresh(self.touch_ch[i]) {
                ch.fader = c["fader"].as_f64().unwrap_or(0.0);
                ch.fader_to = c["fader_to"].as_f64();
            }
        }
        for i in 0..self.chans.len() { self.man_fermate(i); }
        let m = &v["mix"];
        if !fresh(self.touch_xf) {
            if let Some(x) = m["xf"].as_f64() {
                self.xf = x;
            }
            self.xf_to = m["xf_to"].as_f64();
        }
        if !fresh(self.touch_master) {
            if let Some(x) = v["master"].as_f64() {
                self.master = x;
            }
            self.master_to = m["master_to"].as_f64();
        }
        if !fresh(self.touch_trans) {
            if let Some(t) = m["trans"].as_str() {
                self.trans = t.into();
            }
            if let Some(t) = m["tblend"].as_str() {
                self.tblend = t.into();
            }
        }
        let p = &v["prog"];
        self.prog_ok = p.is_object();
        self.prog_giu = p["giu"].as_f64().unwrap_or(0.0);
        if self.prog_ok && !fresh(self.touch_prog) {
            self.prog = PROG.map(|x| prog_da(&p["v"][x.0]).unwrap_or(x.4));
        }
        self.blackout = v["blackout"].as_bool().unwrap_or(false);
        self.web = v["regia"].as_bool().unwrap_or(false);
        let sc = &v["scenes"];
        if let Some(f) = sc["full"].as_array() {
            for (k, x) in f.iter().take(8).enumerate() {
                self.scene_full[k] = x.as_bool().unwrap_or(false);
            }
        }
        self.scene_last = sc["last"].as_u64().map(|k| k as usize);
        self.scene_running = sc["running"].as_bool().unwrap_or(false);
        let a = &v["audio_in"];
        if a.is_object() {
            if !fresh(self.touch_aud) {
                self.aud_src = a["src"].as_str().unwrap_or("off").into();
                self.aud_gain = a["gain"].as_f64().unwrap_or(1.8);
                self.aud_release = a["release"].as_f64().unwrap_or(0.6);
                self.aud_beat = a["beat"].as_f64().unwrap_or(1.4);
            }
            if let Some(e) = a["env"].as_array() {
                for (k, x) in e.iter().take(5).enumerate() {
                    self.aud_env[k] = x.as_f64().unwrap_or(0.0);
                }
            }
            self.aud_ok = a["ok"].as_bool().unwrap_or(false);
            let err = a["err"].as_str().unwrap_or("");
            self.aud_note = if self.aud_src == "off" {
                String::new()
            } else if !err.is_empty() {
                err.to_string()
            } else if self.aud_ok {
                a["from"].as_str().unwrap_or("").to_string()
            } else if self.aud_src == "clip" {
                "Nessun suono dalle clip".into()
            } else if self.aud_src == "motore" {
                "Nessun suono dal motore audio (gaia-audio --vban 127.0.0.1:6982)".into()
            } else {
                "Nessun suono dall'ingresso".into()
            };
        }
        self.aout = v["au"]["out"].clone();
        self.acon = v["au"]["con"].clone();
        self.ndi_ips = v["sources"]["ndi_ips"].as_str().unwrap_or("").to_string();
        self.mics = v["sources"]["mics"].as_array().map(|m| m.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    }

    fn touch(&mut self, i: usize) {
        if let Some(t) = self.touch_ch.get_mut(i) {
            *t = Some(Instant::now());
        }
    }

    /// il canale si vede in programma (come la Regia web); uno vuoto non e' mai in onda (29/12/2026)
    pub fn on_air(&self, i: usize) -> bool {
        let Some(c) = self.chans.get(i) else { return false };
        let lvl = c.fader_to.unwrap_or(0.0).max(c.fader);
        !c.src.is_empty() && lvl > 0.001 && self.master > 0.001 && (c.bus == "T" || (c.bus == "A" && self.xf < 1.0) || (c.bus == "B" && self.xf > 0.0))
    }

    // ---- comandi: aggiornano lo stato qui e tornano il messaggio per il motore ----

    pub fn set_fader(&mut self, i: usize, v: f64) -> Option<Value> {
        let c = self.chans.get_mut(i)?;
        c.fader = v.clamp(0.0, 1.0);
        c.fader_to = None;
        let f = c.fader;
        self.touch(i);
        Some(json!({ "cmd": "ch.set", "ch": i, "fader": (f * 1000.0).round() / 1000.0 }))
    }

    /// AUTO del canale: dissolvenza a 1 o a 0 nel tempo della transizione; se e' gia' in
    /// dissolvenza torna indietro
    pub fn auto_ch(&mut self, i: usize) -> Option<Value> {
        let ft = self.fade_time;
        let c = self.chans.get_mut(i)?;
        let to = match c.fader_to {
            Some(t) => if t > 0.5 { 0.0 } else { 1.0 },
            None => if c.fader > 0.5 { 0.0 } else { 1.0 },
        };
        c.fader_to = if ft > 0.0 { Some(to) } else { None };
        if ft <= 0.0 {
            c.fader = to;
        }
        self.touch(i);
        Some(json!({ "cmd": "ch.set", "ch": i, "fader": to, "fade": ft }))
    }

    pub fn set_ch(&mut self, i: usize, k: &str, v: Value) -> Option<Value> {
        let c = self.chans.get_mut(i)?;
        match k {
            "bus" => c.bus = v.as_str()?.into(),
            "blend" => c.blend = v.as_str()?.into(),
            "fit" => c.fit = v.as_str()?.into(),
            "loop" => c.looping = v.as_bool()?,
            "hue" => c.hue = v.as_f64()?,
            "paused" => c.paused = v.as_bool()?,
            "seek" => c.pos = v.as_f64()?,
            "vol" => c.vol = v.as_f64()?.clamp(0.0, 2.0),
            "amute" => c.amute = v.as_bool()?,
            "up" => c.up = v.as_f64()?.clamp(0.0, 1.0),
            // {l, t, r, b} (solo i lati dati) o "reset"
            "crop" => {
                if v.as_str() == Some("reset") {
                    c.crop = [0.0; 4];
                } else {
                    for (k, key) in CROP.iter().enumerate() {
                        if let Some(x) = v[key.0].as_f64() { c.crop[k] = x.clamp(0.0, 0.45); }
                    }
                }
            }
            "src" => {
                c.src = v.as_str()?.into();
                c.status = "carico".into();
            }
            _ => return None,
        }
        Some(json!({ "cmd": "ch.set", "ch": i, k: v }))
    }

    pub fn set_xf(&mut self, v: f64) -> Value {
        self.xf = v.clamp(0.0, 1.0);
        self.xf_to = None;
        self.touch_xf = Some(Instant::now());
        json!({ "cmd": "xf", "v": (self.xf * 1000.0).round() / 1000.0 })
    }

    /// CUT: il crossfader salta dall'altra parte
    pub fn cut(&mut self) -> Value {
        let to = if self.xf_to.unwrap_or(self.xf) < 0.5 { 1.0 } else { 0.0 };
        self.set_xf(to)
    }

    /// AUTO: il crossfader va dall'altra parte nel tempo della transizione
    pub fn auto_x(&mut self) -> Value {
        let to = match self.xf_to {
            Some(t) => if t > 0.5 { 0.0 } else { 1.0 },
            None => if self.xf < 0.5 { 1.0 } else { 0.0 },
        };
        self.touch_xf = Some(Instant::now());
        if self.fade_time > 0.0 {
            self.xf_to = Some(to);
        } else {
            self.xf = to;
            self.xf_to = None;
        }
        json!({ "cmd": "xf", "v": to, "fade": self.fade_time })
    }

    /// un effetto sul programma (k = posizione in PROG)
    pub fn set_prog(&mut self, k: usize, v: f64) -> Option<Value> {
        let f = PROG.get(k)?;
        let v = v.clamp(f.2, f.3);
        self.prog[k] = match f.0 { "gmode" | "gbl" | "gbk" => v.round(), "kseg" => (v / 2.0).round() * 2.0, _ => (v * 1000.0).round() / 1000.0 };
        self.touch_prog = Some(Instant::now());
        Some(json!({ "cmd": "prog", f.0: self.prog[k] }))
    }

    /// spegne gli effetti sul programma; le regolazioni (spicchi, giro...) restano
    pub fn prog_zero(&mut self) -> Value {
        for k in 0..4 { self.prog[k] = PROG[k].4; }
        self.touch_prog = Some(Instant::now());
        json!({ "cmd": "prog", "con": 0, "lim": 0, "gli": 0, "kal": 0 })
    }

    /// quanti effetti sul programma sono accesi
    pub fn prog_n(&self) -> usize { self.prog[..4].iter().filter(|v| **v > 0.002).count() }

    pub fn set_master(&mut self, v: f64) -> Value {
        self.master = v.clamp(0.0, 1.0);
        self.master_to = None;
        self.touch_master = Some(Instant::now());
        json!({ "cmd": "master", "v": (self.master * 1000.0).round() / 1000.0 })
    }

    /// FTB: master a nero (o di nuovo su) nel tempo della transizione
    pub fn ftb(&mut self) -> Value {
        let to = match self.master_to {
            Some(t) => if t > 0.5 { 0.0 } else { 1.0 },
            None => if self.master > 0.5 { 0.0 } else { 1.0 },
        };
        self.touch_master = Some(Instant::now());
        if self.fade_time > 0.0 {
            self.master_to = Some(to);
        } else {
            self.master = to;
            self.master_to = None;
        }
        json!({ "cmd": "master", "v": to, "fade": self.fade_time })
    }

    pub fn set_trans(&mut self, t: &str, tb: &str) -> Value {
        self.trans = t.into();
        self.tblend = tb.into();
        self.touch_trans = Some(Instant::now());
        json!({ "cmd": "regia.model", "trans": t, "transBlend": tb })
    }

    /// il canale e' stato toccato qui: per un attimo lo stato del motore non lo riporta indietro
    pub fn touch_fx(&mut self, i: usize) {
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
    }

    /// un effetto del canale (k = posizione in FX)
    pub fn set_fx(&mut self, i: usize, k: usize, v: f64) -> Option<Value> {
        let f = FX.get(k)?;
        let c = self.chans.get_mut(i)?;
        let v = if matches!(f.5, "dsty" | "smode") { v.round().clamp(f.2, f.3) } else { (v.clamp(f.2, f.3) * 1000.0).round() / 1000.0 };
        c.fx[k] = v;
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "fx": { f.0: v } }))
    }

    /// un parametro del Tessuto (k = posizione in TES)
    pub fn set_tes(&mut self, i: usize, k: usize, v: f64) -> Option<Value> {
        let f = TES.get(k)?;
        let c = self.chans.get_mut(i)?;
        let v = if matches!(f.5, "res" | "tex" | "tgt") { v.round().clamp(f.2, f.3) } else { (v.clamp(f.2, f.3) * 1000.0).round() / 1000.0 };
        c.tes[k] = v;
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "tes": { f.0: v } }))
    }

    /// un parametro di Spectra (k = posizione in SPX)
    pub fn set_spx(&mut self, i: usize, k: usize, v: f64) -> Option<Value> {
        let f = SPX.get(k)?;
        let c = self.chans.get_mut(i)?;
        let v = if f.5 == "x" { (v.clamp(f.2, f.3) * 100.0).round() / 100.0 } else { v.round().clamp(f.2, f.3) };
        c.spx[k] = v;
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "spx": { f.0: spx_value(k, v) } }))
    }

    /// un parametro delle Corde (k = posizione in CDE)
    pub fn set_cde(&mut self, i: usize, k: usize, v: f64) -> Option<Value> {
        let f = CDE.get(k)?;
        let c = self.chans.get_mut(i)?;
        let v = match f.5 {
            "x" | "pct" => (v.clamp(f.2, f.3) * 100.0).round() / 100.0,
            "int2" => ((v / 2.0).round() * 2.0).clamp(f.2, f.3),
            _ => v.round().clamp(f.2, f.3),
        };
        c.cde[k] = v;
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "cde": { f.0: v } }))
    }

    /// un parametro delle Creste (k = posizione in CRS)
    pub fn set_crs(&mut self, i: usize, k: usize, v: f64) -> Option<Value> {
        let f = CRS.get(k)?;
        let c = self.chans.get_mut(i)?;
        let v = match f.5 {
            "pct" | "deg" => (v.clamp(f.2, f.3) * 100.0).round() / 100.0,
            "sec" => (v.clamp(f.2, f.3) * 10.0).round() / 10.0,
            _ => v.round().clamp(f.2, f.3),
        };
        c.crs[k] = v;
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "crs": { f.0: v } }))
    }

    /// la pagina Tessuto della sorgente del canale: posizione in pagina::PAGINE e tabella
    pub fn pagina(&self, i: usize) -> Option<(usize, &'static crate::pagina::Pagina)> {
        let k = crate::pagina::di(&self.chans.get(i)?.src)?;
        Some((k, crate::pagina::PAGINE[k]))
    }
    fn pag_msg(&mut self, i: usize, key: &str, o: Value) -> Option<Value> {
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, key: o }))
    }
    /// lo stesso comando, ma ci arriva nel tempo scelto (il motore fa la strada; qui i cursori sono gia' all'arrivo)
    fn piano(&self, m: Option<Value>) -> Option<Value> {
        let (_, t, battute) = RAMPE[self.rampa.min(RAMPE.len() - 1)];
        let d = if battute { t * 240.0 / self.bpm.clamp(30.0, 300.0) } else { t };
        m.map(|mut m| { if d > 0.0 { m["ramp"] = json!((d * 1000.0).round() / 1000.0); } m })
    }
    /// un cursore della pagina
    pub fn set_pag(&mut self, i: usize, k: usize, v: f64) -> Option<Value> {
        let (n, p) = self.pagina(i)?;
        let f = p.par.get(k)?;
        let v = p.clean(k, v);
        self.chans[i].pag[n].v[k] = v;
        self.pag_msg(i, p.key, json!({ f.0: v }))
    }
    /// un testo della pagina (frasi, parole, file del carattere)
    pub fn pag_testo(&mut self, i: usize, k: usize, t: &str) -> Option<Value> {
        let (n, p) = self.pagina(i)?;
        let key = p.testi.get(k)?.0;
        let c = &mut self.chans[i].pag[n].testi[k];
        if c == t {
            return None;
        }
        *c = t.to_string();
        self.pag_msg(i, p.key, json!({ key: t }))
    }
    /// passa al carattere caricato dall'utente (l'ultimo dell'elenco)
    pub fn pag_font(&mut self, i: usize) -> Option<Value> {
        let k = self.pagina(i)?.1.par.iter().position(|f| f.0 == "font")?;
        self.set_pag(i, k, 6.0)
    }
    /// i parametri del canale, palette comprese (per salvare un preset)
    pub fn pag_snapshot(&self, i: usize) -> Option<Value> {
        let (n, p) = self.pagina(i)?;
        Some(p.snapshot(&self.chans[i].pag[n]))
    }
    /// un colore: key "a0", "a1"... (palette A) o "b0"... (palette B), "#rrggbb"
    pub fn pag_color(&mut self, i: usize, key: &str, hex: &str) -> Option<Value> {
        let (p, pg) = self.pagina(i)?;
        let hex = hex_norm(hex)?;
        let (bank, n) = key.split_at(1);
        let n: usize = n.parse().ok().filter(|n| *n < pg.cols.len())?;
        let nc = pg.cols.len();
        let b = match bank { "a" => 0, "b" => 1, _ => return None };
        let c = &mut self.chans[i].pag[p].cols;
        c[b * nc + n] = hex;
        let o = json!({ if b == 0 { "col" } else { "colB" }: c[b * nc..(b + 1) * nc] });
        self.pag_msg(i, pg.key, o)
    }
    /// palette (bank 0 = A, 1 = B): 0 metti quella dell'elenco, 1 casuale, 2 mescola,
    /// 3 successiva, 4 scambia A e B
    pub fn pag_pal(&mut self, i: usize, bank: usize, a: usize, idx: usize) -> Option<Value> {
        let (p, pg) = self.pagina(i)?;
        let b = bank.min(1);
        let c = &mut self.chans[i].pag[p].cols;
        let nc = pg.cols.len();
        let cur = c[b * nc..(b + 1) * nc].to_vec();
        let new: Vec<String> = match a {
            0 => (pg.palettes)().get(idx)?.1.clone(),
            1 => (pg.pal_random)(),
            2 => crate::pagina::pal_shuffle(&cur),
            3 => pg.pal_next(&cur),
            4 => {
                let (x, y) = c.split_at_mut(nc);
                x.swap_with_slice(y);
                return self.pag_msg(i, pg.key, json!({ "swap": true }));
            }
            _ => return None,
        };
        for (k, h) in new.iter().enumerate() {
            c[b * nc + k] = h.clone();
        }
        self.pag_msg(i, pg.key, json!({ if b == 0 { "col" } else { "colB" }: new }))
    }
    /// i colori di un casuale: secondo la scelta "palette nei casuali"
    fn pal_caso(&mut self, i: usize, o: &mut Value) {
        let (Some((_, pg)), Some(mut tutto), Some(m)) = (self.pagina(i), self.pag_snapshot(i), o.as_object_mut()) else { return };
        for k in ["col", "colB"] { m.remove(k); }
        if self.pal_modo == "no" && self.pal_tema.is_none() { return; }
        for (k, x) in m.iter() { tutto[k] = x.clone(); }
        if let Value::Object(c) = crate::tinte::nuova(pg, &tutto, &self.pal_modo, self.pal_tema.as_ref(), self.pal_ult.entry(i).or_default()) { m.extend(c); }
    }
    /// solo colori nuovi, senza toccare la forma (anche quando i casuali li lasciano stare)
    pub fn pal_cambia(&mut self, i: usize) -> Option<Value> {
        let (_, pg) = self.pagina(i)?;
        let c = crate::tinte::nuova(pg, &self.pag_snapshot(i)?, &self.pal_modo, self.pal_tema.as_ref(), self.pal_ult.entry(i).or_default());
        self.pag_put(i, c)
    }
    /// le 8 manopole del Tessuto sul canale (gaia-link/src/manopole.rs): cursori del generatore, None = non ne ha
    fn man_par(&self, i: usize) -> Option<(&'static str, &'static [crate::pagina::Par], &[f64])> {
        let c = self.chans.get(i)?;
        if c.src == "tessuto" { return Some(("tessuto", &TES, &c.tes)); }
        self.pagina(i).map(|(n, p)| (p.key, p.par, &c.pag[n].v[..]))
    }
    /// posizioni 0..1 (0,5 = il look com'e'; None = manopola spenta). Se un parametro e' cambiato da un'altra parte
    /// (preset, casuale, cursore) la sua manopola torna al centro: quello di adesso e' il nuovo look
    pub fn man(&self, i: usize) -> Option<[Option<f64>; 8]> {
        let (g, par, v) = self.man_par(i)?;
        let m = self.mano.get(&i).filter(|m| m.tessuto == g);
        Some(std::array::from_fn(|k| {
            if gaia_link::manopole::voci(g, k).is_empty() { return None; }
            let Some(m) = m else { return Some(0.5) };
            let mio = m.par[k].iter().all(|(j, _, x)| (v[*j] - x).abs() <= (par[*j].3 - par[*j].2) * 2e-3);
            Some(if mio { m.pos[k] } else { 0.5 })
        }))
    }
    pub fn man_set(&mut self, i: usize, k: usize, p: f64) -> Option<Value> {
        use gaia_link::manopole as man;
        let ora = (*self.man(i)?.get(k)?)?;
        let (g, par, v) = self.man_par(i)?;
        // dal centro: il look di partenza e' quello di adesso
        let base: Vec<(usize, f64)> = match self.mano.get(&i).filter(|m| m.tessuto == g && ora != 0.5) {
            Some(m) => m.par[k].iter().map(|x| (x.0, x.1)).collect(),
            None => man::voci(g, k).iter().filter_map(|x| par.iter().position(|f| f.0 == x.0)).map(|j| (j, v[j])).collect(),
        };
        let p = if (p - 0.5).abs() < man::SCATTO { 0.5 } else { p.clamp(0.0, 1.0) };
        let mut o = Map::new();
        let mut messi = Vec::new();
        for (j, b) in base {
            let m = man::voci(g, k).iter().find(|x| x.0 == par[j].0)?.1;
            let x = man::valore(m, b, p);
            let x = match self.pagina(i) { Some((_, pg)) => pg.clean(j, x), None => (x.clamp(par[j].2, par[j].3) * 1000.0).round() / 1000.0 };
            o.insert(par[j].0.into(), json!(x));
            messi.push((j, b, x));
        }
        let e = self.mano.entry(i).or_default();
        if e.tessuto != g { *e = Mano { tessuto: g, ..Mano::default() }; }
        e.pos[k] = p;
        e.par[k] = messi.clone();
        e.ferma[k] = false;
        if g != "tessuto" { let m = self.pag_put(i, Value::Object(o)); return self.piano(m); }
        for (j, _, x) in messi { self.chans[i].tes[j] = x; }
        let m = self.pag_msg(i, "tes", Value::Object(o));
        self.piano(m)
    }
    /// "Ferma qui": il motore lascia i parametri dove sono; le manopole girate tengono il loro look di partenza
    pub fn man_ferma(&mut self, i: usize) -> Option<Value> {
        let g = self.man_par(i).map(|x| x.0);
        let pos = self.man(i);
        self.chans.get(i)?;
        if let (Some(e), Some(pos)) = (self.mano.get_mut(&i).filter(|e| Some(e.tessuto) == g), pos) {
            // una manopola superata da un altro comando (preset, cursore) non ha piu' un look suo
            for k in 0..8 { e.ferma[k] = !e.par[k].is_empty() && pos[k] == Some(e.pos[k]); }
        }
        self.touch_fx[i] = None;
        Some(json!({ "cmd": "ch.set", "ch": i, "ramp": "stop" }))
    }
    /// rampa ferma: posizione della manopola che somiglia di piu' ai valori rimasti a meta' strada
    fn man_fermate(&mut self, i: usize) {
        use gaia_link::manopole as man;
        if self.chans[i].ramp.is_some() || !self.mano.get(&i).is_some_and(|e| e.ferma.contains(&true)) { return; }
        let Some((g, par, v)) = self.man_par(i) else { return };
        let v = v.to_vec();
        let Some(e) = self.mano.get_mut(&i) else { return };
        let ferma = std::mem::take(&mut e.ferma);
        if e.tessuto != g { return; }
        for k in (0..8).filter(|k| ferma[*k]) {
            for x in &mut e.par[k] { x.2 = v[x.0]; }
            let largo = |j: usize| (par[j].3 - par[j].2).max(1e-9);
            let err = |p: f64| e.par[k].iter().filter_map(|(j, b, x)| {
                let m = man::voci(g, k).iter().find(|f| f.0 == par[*j].0)?.1;
                Some(((man::valore(m, *b, p).clamp(par[*j].2, par[*j].3) - x) / largo(*j)).powi(2))
            }).sum::<f64>();
            let casa = e.par[k].iter().all(|(j, b, x)| (b - x).abs() <= largo(*j) * 2e-3);
            let p = (0..=200).map(|n| n as f64 / 200.0).filter(|p| (p - 0.5).abs() >= man::SCATTO).min_by(|a, b| err(*a).total_cmp(&err(*b)));
            e.pos[k] = if casa { 0.5 } else { p.unwrap_or(0.5) };
        }
    }
    /// tutte al centro: torna il look di partenza
    pub fn man_centro(&mut self, i: usize) -> Vec<Value> {
        let Some(m) = self.man(i) else { return vec![] };
        (0..8).filter(|k| m[*k].is_some_and(|p| p != 0.5)).filter_map(|k| self.man_set(i, k, 0.5)).collect()
    }
    /// pulsanti della sezione (Pagina::act)
    pub fn pag_act(&mut self, i: usize, a: usize) -> Option<Value> {
        use crate::pagina::Act;
        let (p, pg) = self.pagina(i)?;
        match &pg.act.get(a)?.1 {
            Act::Cmd(c) => {
                let m = self.pag_msg(i, pg.key, json!({ *c: true }));
                // i cursori seguono lo stato che torna dal motore
                if let Some(t) = self.touch_fx.get_mut(i) {
                    *t = None;
                }
                m
            }
            Act::Caso(f) => {
                let ora = self.pag_look(i)?;
                // al casuale servono anche le spunte (blur, mosh), che nell'aspetto non ci sono
                let mut o = f(&self.pag_snapshot(i)?);
                self.pal_caso(i, &mut o);
                let msg = self.pag_put(i, o);
                let new = self.pag_look(i)?;
                let h = self.pag_hist.entry((i, p)).or_default();
                h.0.nuovo(ora, new);
                h.1 = a;
                msg
            }
            Act::Metti(f) => {
                let ora = self.pag_look(i)?;
                let o = f(&ora);
                self.pag_hist.entry((i, p)).or_default().0.esci(ora);
                self.pag_put(i, o)
            }
        }
    }
    /// l'aspetto del canale: tutto tranne audio e qualita'
    fn pag_look(&self, i: usize) -> Option<Value> {
        let (_, p) = self.pagina(i)?;
        self.pag_snapshot(i).map(|s| p.keep(&s))
    }
    /// mette un aspetto sul canale. Anche i cursori, subito: due clic di fila non devono ricordare
    /// i valori vecchi mentre lo stato torna dal motore
    fn pag_put(&mut self, i: usize, o: Value) -> Option<Value> {
        let (n, p) = self.pagina(i)?;
        let c = &mut self.chans[i].pag[n];
        for (k, f) in p.par.iter().enumerate() {
            if let Some(v) = o[f.0].as_f64() {
                c.v[k] = p.clean(k, v);
            }
        }
        let nc = p.cols.len();
        for (key, b) in [("col", 0), ("colB", nc)] {
            for n in 0..nc {
                if let Some(h) = o[key][n].as_str().and_then(hex_norm) {
                    c.cols[b + n] = h;
                }
            }
        }
        self.pag_msg(i, p.key, o)
    }
    /// ‹ Precedente / Successivo › fra i casuali: il comando per il motore e cosa dire
    pub fn pag_scorri(&mut self, i: usize, avanti: bool) -> (Option<Value>, String) {
        use crate::{cronologia::Passo, pagina::Act};
        let (Some((p, pg)), Some(ora)) = (self.pagina(i), self.pag_look(i)) else { return (None, String::new()) };
        let h = self.pag_hist.entry((i, p)).or_default();
        // oltre l'ultimo: un altro casuale come l'ultimo fatto (o il primo della sezione)
        let caso = |a: &usize| matches!(pg.act.get(*a), Some((_, Act::Caso(_))));
        let a = Some(h.1).filter(caso).or_else(|| (0..pg.act.len()).find(caso)).unwrap_or(0);
        match h.0.scorri(avanti, ora) {
            Passo::Fermo(m) => (None, m.into()),
            Passo::Casuale => (self.pag_act(i, a), "Casuale nuovo".into()),
            Passo::Vai(mut o, n, tot) => {
                // le spunte restano come sono adesso (il motore le accenderebbe da solo)
                if let (Some(m), Some(s)) = (o.as_object_mut(), self.pag_snapshot(i)) {
                    m.extend(pg.fissi.iter().map(|k| (k.to_string(), s[*k].clone())));
                }
                (self.pag_put(i, o), format!("Casuale {n} di {tot}"))
            }
        }
    }
    /// richiama un preset (Pagina::get: tutti i parametri tranne audio e qualita')
    pub fn pag_preset(&mut self, i: usize, o: &Value) -> Option<Value> {
        let (p, _) = self.pagina(i)?;
        let ora = self.pag_look(i)?;
        self.pag_hist.entry((i, p)).or_default().0.esci(ora);
        let m = self.pag_put(i, o.clone());
        self.piano(m)
    }

    /// i parametri Creste del canale per un preset (colori compresi, i cursori appena mossi sopra)
    pub fn crs_snapshot(&self, i: usize) -> Option<Value> {
        let c = self.chans.get(i)?;
        let mut o = c.crs_raw.as_object().cloned().unwrap_or_default();
        for (k, f) in CRS.iter().enumerate() {
            o.insert(f.0.into(), json!(c.crs[k]));
        }
        o.remove("fx");
        Some(Value::Object(o))
    }

    /// un colore delle Creste ("dark", "light", "tint") da "#rrggbb"
    pub fn crs_color(&mut self, i: usize, key: &str, hex: &str) -> Option<Value> {
        CRS_COLS.iter().find(|c| c.0 == key)?;
        let hex = hex_norm(hex)?;
        let c = self.chans.get_mut(i)?;
        if !c.crs_raw.is_object() {
            c.crs_raw = json!({});
        }
        c.crs_raw[key] = json!(hex);
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "crs": { key: hex } }))
    }

    /// richiama un preset (tutti i parametri): sulle altre sorgenti accende anche l'onda
    pub fn crs_preset(&mut self, i: usize, p: &Value) -> Option<Value> {
        let c = self.chans.get(i)?;
        let mut p = p.clone();
        if c.src != "creste" {
            p["fx"] = json!(1);
        }
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = None;
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "crs": p }))
    }

    /// pulsanti delle Creste (CRS_ACT): modo Creste o Duotone (coi valori di partenza della pagina),
    /// scambia i due colori, seed nuovo a caso. I cursori seguono lo stato che torna dal motore
    pub fn crs_act(&mut self, i: usize, a: usize) -> Option<Value> {
        let c = self.chans.get(i)?;
        let o = match a {
            0 => json!({ "mode": "classic" }),
            1 => json!({ "mode": "duo" }),
            2 => json!({ "swap": true }),
            3 => {
                let old = c.crs[2] as u64;
                let mut s = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(7) as u64) % 10000;
                if s == old { s = (s + 1) % 10000; }
                json!({ "seed": s })
            }
            _ => return None,
        };
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = None;
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "crs": o }))
    }

    /// una combinazione pronta delle Corde: la sceglie il motore (anche "A caso"), i cursori seguono
    /// lo stato che torna
    pub fn cde_mix(&mut self, i: usize, p: usize) -> Option<Value> {
        let m = CDE_MIX.get(p)?;
        self.chans.get(i)?;
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = None;
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "cde": { "mix": m.1 } }))
    }

    /// un preset del Tessuto: tutti i parametri ai valori iniziali, poi quelli del preset (qualita' e
    /// audio restano come sono)
    pub fn tes_preset(&mut self, i: usize, p: &Value) -> Option<Value> {
        let ora = self.tes_look(i)?;
        self.tes_hist.entry(i).or_default().esci(ora);
        let m = self.tes_put(i, p.clone());
        self.piano(m)
    }
    /// l'aspetto del Tessuto del canale: tutto tranne audio e qualita'
    pub fn tes_look(&self, i: usize) -> Option<Value> {
        let c = self.chans.get(i)?;
        Some(Value::Object(TES.iter().zip(c.tes).filter(|(f, _)| !tes_fisso(f.0)).map(|(f, x)| (f.0.to_string(), json!(x))).collect()))
    }
    /// mette i parametri sul canale e, subito, sui cursori (come pag_put)
    fn tes_put(&mut self, i: usize, o: Value) -> Option<Value> {
        let c = self.chans.get_mut(i)?;
        for (j, f) in TES.iter().enumerate() {
            if let Some(v) = o[f.0].as_f64() {
                c.tes[j] = v;
            }
        }
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "tes": o }))
    }
    fn tes_casuale(&mut self, i: usize) -> Option<Value> {
        let ora = self.tes_look(i)?;
        let o: serde_json::Map<String, Value> = tes_random().into_iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
        let msg = self.tes_put(i, Value::Object(o));
        let new = self.tes_look(i)?;
        self.tes_hist.entry(i).or_default().nuovo(ora, new);
        msg
    }
    /// pulsanti del Tessuto: 0 casuale, 1 ‹ precedente, 2 successivo ›; il comando e cosa dire
    pub fn tes_act(&mut self, i: usize, a: usize) -> (Option<Value>, String) {
        use crate::cronologia::Passo;
        if a == 0 {
            return (self.tes_casuale(i), String::new());
        }
        let Some(ora) = self.tes_look(i) else { return (None, String::new()) };
        match self.tes_hist.entry(i).or_default().scorri(a == 2, ora) {
            Passo::Fermo(m) => (None, m.into()),
            Passo::Casuale => (self.tes_casuale(i), "Casuale nuovo".into()),
            Passo::Vai(o, n, tot) => (self.tes_put(i, o), format!("Casuale {n} di {tot}")),
        }
    }

    // ---- griglia VJ (vj.rs) ----
    /// casuale del Tessuto nel canale: tutto, o solo la fantasia coi colori di adesso (chi ne ha uno solo fa quello)
    pub fn vj_caso(&mut self, i: usize, tutto: bool) -> Option<Value> {
        use crate::pagina::Act;
        let Some((_, pg)) = self.pagina(i) else { return if self.chans.get(i)?.src == "tessuto" { self.tes_casuale(i) } else { None } };
        let caso: Vec<usize> = (0..pg.act.len()).filter(|k| matches!(pg.act[*k].1, Act::Caso(_))).collect();
        let stessi = |k: &&usize| { let n = pg.act[**k].0; n.contains("stess") || n.contains("griglia") };
        let k = if tutto { caso.iter().find(|k| !stessi(k)) } else { caso.iter().find(stessi) };
        let k = *k.or(caso.first())?;
        self.pag_act(i, k)
    }
    /// l'aspetto del generatore nel canale
    pub fn vj_look(&self, i: usize) -> Option<Value> {
        let c = self.chans.get(i)?;
        match c.src.as_str() {
            "tessuto" => self.tes_look(i),
            "spectra" => Some(Value::Object(SPX.iter().zip(c.spx).map(|(f, x)| (f.0.to_string(), json!(x))).collect())),
            _ => self.pag_look(i),
        }
    }
    pub fn vj_aspetto(&mut self, i: usize, o: Value) -> Option<Value> {
        match self.chans.get(i)?.src.as_str() {
            "tessuto" => self.tes_put(i, o),
            "spectra" => Some(json!({ "cmd": "ch.set", "ch": i, "spx": o })),
            // una palette per tutti: anche chi arriva col suo aspetto prende quei colori
            _ => { let mut o = o; if self.pal_tema.is_some() { self.pal_caso(i, &mut o); } self.pag_put(i, o) }
        }
    }

    /// tutti gli effetti del canale ai valori iniziali
    pub fn fx_reset(&mut self, i: usize) -> Option<Value> {
        let c = self.chans.get_mut(i)?;
        c.fx = fx_home();
        if let Some(t) = self.touch_fx.get_mut(i) {
            *t = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "fx": "reset" }))
    }

    /// reattivita' audio di un canale: banda (indice in ABANDS) o quanto (k = posizione in ATGT)
    pub fn set_aud(&mut self, i: usize, k: usize, band: Option<usize>, amount: Option<f64>) -> Option<Value> {
        let t = ATGT.get(k)?.0;
        let c = self.chans.get_mut(i)?;
        let mut o = serde_json::Map::new();
        if let Some(b) = band.filter(|b| *b < ABANDS.len()) {
            c.aud[k].0 = b;
            o.insert("b".into(), json!(ABANDS[b].0));
        }
        if let Some(a) = amount {
            let a = (a.clamp(0.0, 1.0) * 1000.0).round() / 1000.0;
            c.aud[k].1 = a;
            o.insert("a".into(), json!(a));
        }
        if let Some(x) = self.touch_fx.get_mut(i) {
            *x = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "aud": { t: o } }))
    }

    /// sorgente e regolazioni del suono (k: "src", "gain", "release", "beat")
    pub fn set_audio(&mut self, k: &str, v: Value) -> Option<Value> {
        match k {
            "src" => self.aud_src = v.as_str()?.into(),
            "gain" => self.aud_gain = v.as_f64()?,
            "release" => self.aud_release = v.as_f64()?,
            "beat" => self.aud_beat = v.as_f64()?,
            _ => return None,
        }
        self.touch_aud = Some(Instant::now());
        Some(json!({ "cmd": "audio.in", k: v }))
    }

    /// stile del testo: le chiavi date (una o uno stile rapido intero)
    pub fn set_txt(&mut self, i: usize, keys: Value) -> Option<Value> {
        let c = self.chans.get_mut(i)?;
        let o = keys.as_object()?;
        if !c.txt.is_object() {
            c.txt = json!({});
        }
        for (k, v) in o {
            c.txt[k] = v.clone();
        }
        if let Some(x) = self.touch_fx.get_mut(i) {
            *x = Some(Instant::now());
        }
        Some(json!({ "cmd": "ch.set", "ch": i, "txt": keys }))
    }

    /// tocco su una scena: con REC la salva, con Svuota la svuota, se no la richiama nel tempo della
    /// transizione (recallScene della Regia web: lo fa il motore)
    pub fn scene_hit(&mut self, k: usize) -> Option<Value> {
        if k >= 8 {
            return None;
        }
        if self.scene_rec {
            self.scene_rec = false;
            self.scene_full[k] = true;
            return Some(json!({ "cmd": "scene.save", "k": k }));
        }
        if self.scene_clear {
            self.scene_clear = false;
            self.scene_full[k] = false;
            return Some(json!({ "cmd": "scene.clear", "k": k }));
        }
        if !self.scene_full[k] {
            return None;
        }
        self.scene_last = Some(k);
        Some(json!({ "cmd": "scene.go", "k": k, "fade": self.fade_time }))
    }

    /// il canale ha la reattivita' audio accesa
    pub fn aud_on(&self, i: usize) -> bool {
        self.chans.get(i).is_some_and(|c| c.aud.iter().any(|(b, _)| *b > 0))
    }

    /// i nomi degli effetti del canale diversi dal valore iniziale
    pub fn fx_mod(&self, i: usize) -> Vec<&'static str> {
        self.chans.get(i).map_or(vec![], |c| c.fx.iter().zip(FX.iter()).filter(|(v, f)| (**v - f.4).abs() > 1e-6).map(|(_, f)| f.1).collect())
    }

    pub fn count(&mut self, n: usize) -> Value {
        let n = n.clamp(1, MAXCH);
        self.chans.resize_with(n, Chan::default);
        self.touch_ch.resize(n, None);
        self.touch_fx.resize(n, None);
        json!({ "cmd": "ch.count", "n": n })
    }
}

fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// le manopole muovono parametri veri, numerici, e ogni Tessuto le ha
    #[test]
    fn manopole_e_tessuti() {
        use gaia_link::manopole as man;
        for (g, t) in man::TUTTI {
            let (par, scelte): (&[crate::pagina::Par], fn(&str) -> &'static [&'static str]) = match crate::pagina::di(g) {
                Some(k) => (crate::pagina::PAGINE[k].par, crate::pagina::PAGINE[k].scelte),
                None => (&TES, |u| if matches!(u, "res" | "tex" | "tgt") { &["x"] } else { &[] }),
            };
            for (k, m) in t.iter().flat_map(|x| x.iter()) {
                let f = par.iter().find(|f| f.0 == *k).unwrap_or_else(|| panic!("{g}: {k}"));
                assert_eq!(!scelte(f.5).is_empty(), *m == man::Modo::On, "{g}: {k}");
            }
        }
        assert!(crate::pagina::PAGINE.iter().all(|p| man::ha(p.key)));
    }

    #[test]
    fn manopole_sul_canale() {
        let mut m = Mixer::default();
        m.chans.push(Chan { src: "linee".into(), ..Default::default() });
        m.touch_fx.push(None);
        let (n, p) = m.pagina(0).unwrap();
        let k = |x: &str| p.par.iter().position(|f| f.0 == x).unwrap();
        assert_eq!(m.man(0).unwrap(), [Some(0.5); 8]);
        // Forma in su: fusione, onde e torsione insieme, in un messaggio solo
        let o = m.man_set(0, 2, 1.0).unwrap();
        assert_eq!(o["linee"], json!({ "fus": 1.0, "amp": 1.7, "tw": 0.8 }));
        assert_eq!(m.man(0).unwrap()[2], Some(1.0));
        // indietro: i valori tornano quelli del look, senza deriva
        m.man_set(0, 2, 0.3);
        m.man_set(0, 2, 0.505);
        assert_eq!((m.chans[0].pag[n].v[k("amp")], m.chans[0].pag[n].v[k("fus")], m.man(0).unwrap()[2]), (1.0, 0.0, Some(0.5)));
        // un cursore mosso a mano (o un preset): quella manopola torna al centro e riparte da li', le altre restano
        m.man_set(0, 2, 1.0);
        m.man_set(0, 0, 1.0);
        m.set_pag(0, k("amp"), 0.5);
        assert_eq!((m.man(0).unwrap()[2], m.man(0).unwrap()[0]), (Some(0.5), Some(1.0)));
        m.man_set(0, 2, 1.0);
        assert_eq!(m.chans[0].pag[n].v[k("amp")], 0.85);
        assert_eq!(m.man_centro(0).len(), 2);
        assert_eq!((m.chans[0].pag[n].v[k("amp")], m.man(0).unwrap()), (0.5, [Some(0.5); 8]));
        // il primo Tessuto; un altro generatore non ne ha; la Lava non ha la Camera
        m.chans[0].src = "tessuto".into();
        assert_eq!(m.man_set(0, 3, 1.0).unwrap()["tes"], json!({ "zoom": 0.95 }));
        m.chans[0].src = "plasma".into();
        assert!(m.man(0).is_none() && m.man_set(0, 0, 1.0).is_none());
        m.chans[0].src = "lava".into();
        assert!(m.man(0).unwrap()[3].is_none() && m.man_set(0, 3, 1.0).is_none());
    }

    #[test]
    fn manopole_con_la_rampa() {
        let mut m = Mixer::default();
        m.chans.push(Chan { src: "linee".into(), ..Default::default() });
        m.touch_fx.push(None);
        assert!(m.man_set(0, 2, 1.0).unwrap().get("ramp").is_none());
        m.rampa = 3;
        assert_eq!(m.man_set(0, 2, 0.8).unwrap()["ramp"], 4.0);
        // 8 battute a 120 = 16 secondi; qui la manopola e' gia' all'arrivo
        m.rampa = 8;
        assert_eq!(m.man_set(0, 2, 0.6).unwrap()["ramp"], 16.0);
        assert_eq!(m.man(0).unwrap()[2], Some(0.6));
    }

    #[test]
    fn ferma_qui_tiene_il_look_di_partenza() {
        let mut m = Mixer::default();
        m.chans.push(Chan { src: "linee".into(), ..Default::default() });
        m.touch_fx.push(None);
        let n = crate::pagina::PAGINE.iter().position(|p| p.key == "linee").unwrap();
        let casa = m.chans[0].pag[n].v.clone();
        m.rampa = 3;
        m.man_set(0, 2, 1.0);
        let arrivo = m.chans[0].pag[n].v.clone();
        let stato = |v: &[f64], ramp: Value| {
            let o: Map<String, Value> = crate::pagina::PAGINE[n].par.iter().zip(v).map(|(f, x)| (f.0.to_string(), json!(x))).collect();
            json!({ "ch": [{ "src": "linee", "ramp": ramp, "linee": o }] })
        };
        assert_eq!(m.man_ferma(0).unwrap()["ramp"], "stop");
        // uno stato partito prima del comando non conta
        m.adopt(&stato(&arrivo, json!(2.0)));
        assert_eq!(m.man(0).unwrap()[2], Some(1.0));
        let meta: Vec<f64> = casa.iter().zip(&arrivo).map(|(a, b)| (a + b) / 2.0).collect();
        m.adopt(&stato(&meta, Value::Null));
        let p = m.man(0).unwrap()[2].unwrap();
        assert!(p > 0.6 && p < 0.95, "manopola a {p}");
        m.man_centro(0);
        assert_eq!(m.chans[0].pag[n].v, casa);
    }

    #[test]
    fn lava_casuali_avanti_e_indietro() {
        let mut m = Mixer::default();
        m.chans.push(Chan { src: "lava".into(), ..Default::default() });
        m.touch_fx.push(None);
        let k = |key: &str| crate::lava::LAVA.iter().position(|f| f.0 == key).unwrap();
        m.set_pag(0, k("abass"), 0.4);
        assert_eq!(m.pag_scorri(0, false).0, None);
        let start = m.pag_look(0).unwrap();
        m.pag_act(0, 1).unwrap();
        m.set_pag(0, k("lucido"), 0.7); // ritocco sul primo casuale
        let first = m.pag_look(0).unwrap();
        assert!(start != first);
        m.pag_act(0, 1).unwrap();
        // senza aspettare il motore: torna il ritocco, poi la partenza; l'audio non si tocca
        let (msg, say) = m.pag_scorri(0, false);
        assert_eq!((msg.unwrap()["lava"].clone(), say.as_str()), (first.clone(), "Casuale 2 di 3"));
        assert!(first.get("abass").is_none());
        m.pag_scorri(0, false);
        assert_eq!(m.pag_look(0).unwrap(), start);
        assert_eq!(m.chans[0].pag[0].v[k("abass")], 0.4);
        // un preset in mezzo, poi indietro
        m.pag_preset(0, &crate::lava::PAGINA.get("Magma").unwrap()).unwrap();
        assert_eq!(m.chans[0].pag[0].v[k("vel")], 0.7);
        assert_eq!(m.pag_scorri(0, false).1, "Casuale 1 di 4");
    }

    #[test]
    fn testi_colori_e_frasi() {
        let mut m = Mixer::default();
        m.chans.push(Chan { src: "testi".into(), ..Default::default() });
        m.touch_fx.push(None);
        let act = |n: &str| crate::testi::PAGINA.act.iter().position(|a| a.0 == n).unwrap();
        // sei colori per palette
        assert_eq!(m.pag_color(0, "b5", "#010203").unwrap()["testi"]["colB"], json!(["#14e6a0", "#58d860", "#ffe100", "#ff2a1e", "#e8f4ff", "#010203"]));
        assert_eq!((m.pag_color(0, "a6", "#010203"), m.chans[0].pag[2].cols.len()), (None, 12));
        m.pag_pal(0, 0, 4, 0).unwrap();
        assert_eq!(m.chans[0].pag[2].cols[5], "#010203");
        // le frasi: al motore solo quando cambiano, e i casuali non le toccano
        assert_eq!(m.pag_testo(0, 0, "ciao\nmondo").unwrap()["testi"], json!({ "frasi": "ciao\nmondo" }));
        assert_eq!((m.pag_testo(0, 0, "ciao\nmondo"), m.pag_testo(0, 9, "x")), (None, None));
        assert!(m.pag_act(0, act("Casuale tutto")).unwrap()["testi"].get("frasi").is_none());
        assert_eq!(m.chans[0].pag[2].testi[0], "ciao\nmondo");
        assert_eq!(m.pag_act(0, act("Testi nuovi")).unwrap()["testi"], json!({ "nuovi": true }));
        assert_eq!(m.pag_font(0).unwrap()["testi"], json!({ "font": 6.0 }));
    }

    #[test]
    fn corde_spunte_e_casuali() {
        let mut m = Mixer::default();
        m.chans.push(Chan { src: "corde2".into(), ..Default::default() });
        m.touch_fx.push(None);
        let act = |n: &str| crate::corde2::PAGINA.act.iter().position(|a| a.0 == n).unwrap();
        let k = |key: &str| crate::corde2::CORDE.iter().position(|f| f.0 == key).unwrap();
        let mos = |v: &Value| v["corde2"]["mos"].as_f64().unwrap();
        // mosh spento: niente mosh a caso; acceso: si'
        assert_eq!(mos(&m.pag_act(0, act("Casuale tutto")).unwrap()), 0.0);
        m.set_pag(0, k("onm"), 1.0).unwrap();
        let v = m.pag_act(0, act("Casuale tutto")).unwrap();
        assert!(mos(&v) >= 0.2 && v["corde2"].get("onm").is_none());
        // spento a mano, tornando fra i casuali resta spento
        m.pag_act(0, act("Casuale tutto")).unwrap();
        m.set_pag(0, k("onm"), 0.0).unwrap();
        let v = m.pag_scorri(0, false).0.unwrap();
        assert!(mos(&v) >= 0.2);
        assert_eq!(v["corde2"]["onm"], json!(0.0));
        // nove colori per palette
        assert_eq!(m.pag_color(0, "b8", "#010203").unwrap()["corde2"]["colB"][8], json!("#010203"));
        assert_eq!(m.pag_act(0, act("Onda d'urto")).unwrap()["corde2"], json!({ "onda": true }));
    }

    fn mixer_rosso(c: &[String]) -> bool { c.iter().map(|h| hex_rgb(h)).all(|[r, g, b]| r >= g && r >= b) }

    #[test]
    fn cellule_pulsanti() {
        let mut m = Mixer::default();
        m.chans.push(Chan { src: "cellule".into(), ..Default::default() });
        m.touch_fx.push(None);
        let act = |n: &str| crate::cellule::PAGINA.act.iter().position(|a| a.0 == n).unwrap();
        let k = |key: &str| crate::cellule::CELLULE.iter().position(|f| f.0 == key).unwrap();
        assert_eq!(m.pag_act(0, act("Goccia")).unwrap()["cellule"], json!({ "goccia": true }));
        m.pag_act(0, act("Forma successiva")).unwrap();
        assert_eq!(m.chans[0].pag[1].v[k("forma")], 1.0);
        // il casuale della stessa forma tiene la forma, e la palette se si e' scelto di non cambiarla; la Lava del canale non si tocca
        m.pal_modo = "no".into();
        let (lava, cols) = (m.chans[0].pag[0].clone(), m.chans[0].pag[1].cols.clone());
        m.pag_act(0, act("Casuale stessa forma")).unwrap();
        assert_eq!((m.chans[0].pag[1].v[k("forma")], &m.chans[0].pag[1].cols, &m.chans[0].pag[0]), (1.0, &cols, &lava));
        // Successivo ripete lo stesso tipo di casuale
        m.pag_scorri(0, true);
        assert_eq!((m.chans[0].pag[1].v[k("forma")], &m.chans[0].pag[1].cols), (1.0, &cols));
        assert_eq!(m.pag_act(0, act("Cambia inquadratura")).unwrap()["cellule"]["taglio"], json!(true));
        // se no la palette e' nuova, e con un tema per tutti prende quello; "Cambia" non tocca la forma
        m.pal_modo = "mix".into();
        m.pag_act(0, act("Casuale stessa forma")).unwrap();
        assert!(m.chans[0].pag[1].v[k("forma")] == 1.0 && m.chans[0].pag[1].cols != cols);
        m.pal_tema = Some(crate::tinte::comune("Rosso laser", "").0);
        let (v, o) = (m.chans[0].pag[1].v.clone(), m.pal_cambia(0).unwrap());
        assert_eq!((&m.chans[0].pag[1].v, o["cellule"].as_object().unwrap().len()), (&v, 2));
        let c = mixer_rosso(&m.chans[0].pag[1].cols);
        assert!(c, "{:?}", m.chans[0].pag[1].cols);
        // una sorgente che non e' una pagina
        m.chans[0].src = "plasma".into();
        assert_eq!((m.set_pag(0, 0, 1.0), m.pag_act(0, 0), m.pag_scorri(0, true).0), (None, None, None));
    }

    #[test]
    fn scene() {
        let mut m = Mixer::default();
        m.adopt(&json!({ "ch": [], "scenes": { "full": [true, false, false, false, false, false, false, false], "last": 0, "running": false } }));
        assert!(m.scene_full[0] && m.scene_last == Some(0));
        assert_eq!(m.scene_hit(0).unwrap(), json!({ "cmd": "scene.go", "k": 0, "fade": 2.0 }));
        assert!(m.scene_hit(1).is_none()); // vuota: niente
        m.scene_rec = true;
        assert_eq!(m.scene_hit(1).unwrap(), json!({ "cmd": "scene.save", "k": 1 }));
        assert!(!m.scene_rec && m.scene_full[1]);
        m.scene_clear = true;
        assert_eq!(m.scene_hit(1).unwrap()["cmd"], "scene.clear");
    }

    #[test]
    fn testo() {
        let mut m = Mixer::default();
        m.adopt(&json!({ "ch": [{ "src": "text", "txt": { "t": "Ciao", "font": "Inter", "size": 12 } }] }));
        assert_eq!(m.chans[0].txt["t"], "Ciao");
        assert_eq!(src_label("text"), "Testo");
        assert_eq!(m.set_txt(0, json!({ "t": "Buonasera" })).unwrap(), json!({ "cmd": "ch.set", "ch": 0, "txt": { "t": "Buonasera" } }));
        // appena scritto: lo stato vecchio non lo riporta indietro
        m.adopt(&json!({ "ch": [{ "src": "text", "txt": { "t": "Ciao" } }] }));
        assert_eq!((m.chans[0].txt["t"].as_str(), m.chans[0].txt["font"].as_str()), (Some("Buonasera"), Some("Inter")));
        assert_eq!(text_presets()[0].1["font"], "Bebas Neue");
    }

    #[test]
    fn reattivita_audio() {
        let mut m = Mixer::default();
        m.adopt(&json!({ "ch": [{ "src": "plasma", "aud": { "scale": { "b": "low", "a": 0.5 }, "noise": { "b": "off", "a": 0.6 } } }],
                         "audio_in": { "src": "motore", "gain": 2.0, "env": [0.5, 0.1, 0, 0.2, 1], "ok": true, "from": "VBAN \"Gaia\" da 127.0.0.1" },
                         "sources": { "mics": ["Microfono (USB)"] } }));
        assert_eq!((m.chans[0].aud[0], m.chans[0].aud[1]), ((1, 0.5), (0, 0.6)));
        assert!(m.aud_on(0) && m.aud_ok && m.aud_env[4] == 1.0 && m.aud_note.contains("Gaia"));
        assert_eq!(audio_sources(&m.mics, false)[3].0, "in:Microfono (USB)");
        assert_eq!(m.set_aud(0, 4, Some(5), None).unwrap(), json!({ "cmd": "ch.set", "ch": 0, "aud": { "spin": { "b": "beat" } } }));
        assert_eq!(m.set_aud(0, 0, None, Some(3.0)).unwrap()["aud"]["scale"]["a"], 1.0);
        assert_eq!(m.set_audio("src", json!("in:")).unwrap(), json!({ "cmd": "audio.in", "src": "in:" }));
        // appena toccato: lo stato vecchio non lo riporta indietro
        m.adopt(&json!({ "ch": [{ "src": "plasma" }], "audio_in": { "src": "motore" } }));
        assert_eq!(m.aud_src, "in:");
    }

    #[test]
    fn effetti_sul_programma() {
        let mut m = Mixer::default();
        m.adopt(&json!({ "ch": [], "prog": { "v": { "con": 0.4, "kseg": 8 }, "giu": 0.2 } }));
        assert_eq!((m.prog[0], m.prog[6], m.prog[8], m.prog_giu, m.prog_n(), m.prog_ok), (0.4, 8.0, 1.0, 0.2, 1, true));
        assert_eq!(m.set_prog(6, 11.0).unwrap(), json!({ "cmd": "prog", "kseg": 12.0 }));
        assert_eq!(m.set_prog(2, 7.0).unwrap(), json!({ "cmd": "prog", "gli": 1.0 }));
        assert!(m.set_prog(NPROG, 1.0).is_none());
        m.prog_zero();
        assert_eq!((m.prog_n(), m.prog[6]), (0, 12.0));
        // modo di unione e sfondo nero arrivano come li scrive la pagina
        let mut n = Mixer::default();
        n.adopt(&json!({ "ch": [], "prog": { "v": { "gbl": "lighten", "gbk": true } } }));
        assert_eq!((n.prog[PROG_MODO], n.prog[PROG_MODO + 1], n.prog[PROG_MODO + 2], n.prog_n()), (3.0, 3.0, 1.0, 0));
        assert_eq!((PROG[PROG_MODO].0, PROG[PROG_SHIFT].0), ("gmode", "gf"));
        // un motore di prima non li ha: il pannello lo dice
        m.adopt(&json!({ "ch": [] }));
        assert!(!m.prog_ok);
    }

    #[test]
    fn effetti() {
        let mut m = Mixer::default();
        m.adopt(&json!({ "ch": [{ "src": "plasma", "fader": 1.0, "fx": { "zoom": 1.5, "hspin": 90, "bri": 100 } }] }));
        assert_eq!((m.chans[0].fx[0], m.chans[0].fx[3], m.chans[0].fx[5]), (1.5, 90.0, 100.0));
        assert_eq!(m.fx_mod(0), ["Scala", "Rotazione colore"]);
        // nei limiti e solo la chiave toccata
        assert_eq!(m.set_fx(0, 8, 99.0).unwrap(), json!({ "cmd": "ch.set", "ch": 0, "fx": { "blur": 40.0 } }));
        // appena toccato: lo stato vecchio del motore non lo riporta indietro
        m.adopt(&json!({ "ch": [{ "src": "plasma", "fader": 1.0, "fx": { "zoom": 1.5, "blur": 0 } }] }));
        assert_eq!(m.chans[0].fx[8], 40.0);
        assert_eq!(m.fx_reset(0).unwrap()["fx"], "reset");
        assert!(m.fx_mod(0).is_empty() && m.fx_mod(9).is_empty());
        assert_eq!((fx_text(0, 1.5), fx_text(7, 0.25), fx_text(3, -90.0)), ("1.50x".into(), "25 %".into(), "-90°/s".into()));
    }

    fn state() -> Value {
        json!({ "ch": [
            { "src": "plasma", "status": "pronto", "bus": "A", "blend": "source-over", "fit": "cover", "loop": true, "hue": 200, "fader": 1.0 },
            { "src": "m:clip/uno.mp4", "status": "pronto", "bus": "B", "blend": "screen", "fit": "contain", "loop": false, "fader": 0.4, "fader_to": 1.0, "size": "1920x1080", "pos": 65.2, "dur": 130.0 },
            { "src": "", "status": "vuoto", "bus": "T", "fader": 0 }
        ], "master": 1.0, "blackout": false, "regia": false, "mix": { "xf": 0.25, "xf_to": null, "trans": "iris", "tblend": "screen" } })
    }

    #[test]
    fn etichette() {
        assert_eq!(src_label("plasma"), "Plasma");
        assert_eq!(src_label("m:clip/uno.mp4"), "uno.mp4");
        assert_eq!(src_label("ndi:PC (Out)"), "NDI PC (Out)");
        assert_eq!(src_label("cam:Logitech"), "Webcam Logitech");
        assert_eq!(src_label(""), "— vuoto —");
        assert_eq!(src_label("x:webcam"), "non nel motore (webcam)");
        assert!(is_gen("solid") && !is_gen("m:a.mp4") && is_file("m:a.mp4"));
    }

    #[test]
    fn stato_dal_motore() {
        let mut m = Mixer::default();
        m.adopt(&state());
        assert_eq!(m.chans.len(), 3);
        assert_eq!((m.chans[1].bus.as_str(), m.chans[1].fit.as_str(), m.chans[1].looping), ("B", "contain", false));
        assert_eq!(m.chans[1].info, "1920x1080 · 1:05 / 2:10");
        assert_eq!((m.xf, m.trans.as_str(), m.tblend.as_str()), (0.25, "iris", "screen"));
        // in onda: CH1 su A (xf < 1), CH2 su B che sta salendo; CH3 a zero no
        assert!(m.on_air(0) && m.on_air(1) && !m.on_air(2));
        // un canale vuoto non e' mai in onda, nemmeno col fader su
        m.chans[2].fader = 1.0;
        assert!(!m.on_air(2));
        // un fader toccato qui non torna indietro con lo stato vecchio
        m.set_fader(0, 0.3).unwrap();
        m.adopt(&state());
        assert_eq!(m.chans[0].fader, 0.3);
    }

    #[test]
    fn spectra_parametri() {
        let mut m = Mixer::default();
        m.adopt(&json!({ "ch": [{ "src": "spectra", "spx": { "view": "gB", "pal": 3, "log": false, "gain": 2.0, "speed": 4, "labels": true } }] }));
        assert_eq!(m.chans[0].spx, [12.0, 3.0, 0.0, 2.0, 4.0, 1.0]);
        assert_eq!(spx_text(0, 12.0), "Griglia 6 viste");
        let cmd = m.set_spx(0, 0, 7.4).unwrap();
        assert_eq!(cmd["spx"]["view"], json!("8"));
        assert_eq!(m.set_spx(0, 2, 1.0).unwrap()["spx"]["log"], json!(true));
        assert_eq!(GENS[0].0, "spectra");
    }

    #[test]
    fn corde_parametri() {
        let mut m = Mixer::default();
        m.adopt(&json!({ "ch": [{ "src": "corde", "cde": { "lines": 50, "pal": 6, "round": 1, "rot": -0.4 } }] }));
        let k = |n: &str| CDE.iter().position(|f| f.0 == n).unwrap();
        assert_eq!(m.chans[0].cde[k("lines")], 50.0);
        assert_eq!(m.chans[0].cde[k("wave")], 0.5); // manca nello stato: valore iniziale
        assert_eq!(cde_text(k("pal"), 6.0), "Neon");
        assert_eq!(cde_text(k("round"), 1.0), "Tonda");
        assert_eq!(m.set_cde(0, k("lines"), 41.0).unwrap()["cde"]["lines"], json!(42.0));
        assert_eq!(m.set_cde(0, k("rot"), -3.0).unwrap()["cde"]["rot"], json!(-1.0));
        assert_eq!(m.cde_mix(0, 3).unwrap()["cde"]["mix"], json!("caso"));
        assert!(GENS.iter().any(|g| g.0 == "corde"));
    }

    #[test]
    fn creste_parametri() {
        let mut m = Mixer::default();
        m.adopt(&json!({ "ch": [{ "src": "creste", "crs": { "shape": 8, "seed": 12, "period": 30 } }, { "src": "test" }] }));
        let k = |n: &str| CRS.iter().position(|f| f.0 == n).unwrap();
        assert_eq!(m.chans[0].crs[k("shape")], 8.0);
        assert_eq!(m.chans[1].crs[k("fx")], 0.0);
        assert_eq!(crs_text(k("shape"), 7.0), "SU/P · Décollage");
        assert_eq!(crs_text(k("plate"), 0.0), "Dal seed");
        assert_eq!(m.set_crs(0, k("period"), 33.333).unwrap()["crs"]["period"], json!(33.3));
        assert_eq!(m.set_crs(1, k("fx"), 0.8).unwrap()["crs"]["fx"], json!(1.0));
        assert_eq!(m.crs_act(0, 1).unwrap()["crs"]["mode"], json!("duo"));
        assert!(m.crs_act(0, 3).unwrap()["crs"]["seed"].as_u64().unwrap() < 10000);
        // righe: generatore con le nuvole, senza la tavola; altre sorgenti solo interruttore e colori
        let mut v = crs_home();
        v[1] = 8.0;
        let g: Vec<&str> = crs_keys(true, &v).iter().map(|k| CRS[*k].0).collect();
        assert!(g.contains(&"wind") && !g.contains(&"plate") && !g.contains(&"fx") && g.contains(&"px") && !g.contains(&"count"));
        v[1] = 7.0;
        let g: Vec<&str> = crs_keys(true, &v).iter().map(|k| CRS[*k].0).collect();
        assert!(g.contains(&"plate") && !g.contains(&"wind"));
        let f: Vec<&str> = crs_keys(false, &v).iter().map(|k| CRS[*k].0).collect();
        assert_eq!(f, ["fx", "mix", "con", "bri", "period", "amp", "phase", "px"]);
        v[22] = 1.0;
        assert_eq!(crs_keys(false, &v).len(), 16);
        assert_eq!(crs_text(22, 2.0), "Solo particelle");
        // preset: sulle altre sorgenti accende l'onda, sul generatore no
        assert_eq!(m.crs_preset(1, &json!({ "shape": 2 })).unwrap()["crs"]["fx"], json!(1));
        assert!(m.crs_preset(0, &json!({ "shape": 2 })).unwrap()["crs"].get("fx").is_none());
        // colori: Duotone acceso -> Ombre e Luci; hex e hsv avanti e indietro
        assert!(crs_cols(&m.chans[0]).is_empty());
        assert_eq!(m.crs_color(0, "dark", "#ABCDEF").unwrap()["crs"]["dark"], json!("#abcdef"));
        assert!(m.crs_color(0, "dark", "#12345").is_none() && m.crs_color(0, "mix", "#000000").is_none());
        m.chans[0].crs_raw["duo"] = json!(1.0);
        let cols = crs_cols(&m.chans[0]);
        assert_eq!((cols.len(), cols[0].2.as_str(), cols[1].2.as_str()), (2, "#abcdef", "#ff795c"));
        for h in ["#ff795c", "#061f2a", "#ffffff", "#000000", "#7fdbff"] {
            let (a, b, c) = rgb_hsv(hex_rgb(h));
            assert_eq!(hsv_hex(a, b, c), h);
        }
        let s = m.crs_snapshot(0).unwrap();
        assert!(s.get("fx").is_none() && s["shape"] == json!(8.0));
        assert!(GENS.iter().any(|g| g.0 == "creste"));
    }

    #[test]
    fn preset_del_tessuto() {
        let mut m = Mixer::default();
        m.adopt(&state());
        let k = |key: &str| TES.iter().position(|f| f.0 == key).unwrap();
        m.set_tes(0, k("abass"), 0.8).unwrap();
        m.set_tes(0, k("res"), 1.0).unwrap();
        m.set_tes(0, k("tex"), 3.4).unwrap();
        assert_eq!(m.chans[0].tes[k("tex")], 3.0);
        let cmd = m.tes_preset(0, &crate::preset_web::tes_get("Lava").unwrap()).unwrap();
        assert_eq!((cmd["tes"]["tex"].as_f64(), cmd["tes"]["flow"].as_f64()), (Some(4.0), Some(0.9)));
        // qualita' e audio restano, il resto torna ai valori iniziali piu' il preset
        assert_eq!((m.chans[0].tes[k("abass")], m.chans[0].tes[k("res")], m.chans[0].tes[k("tri")]), (0.8, 1.0, 0.0));
        assert_eq!(tes_text(k("tex"), 4.0), "Crepe");
        // granuli: accesi dai preset, 0 per i set di prima; i bersagli dell'audio restano
        assert_eq!((m.chans[0].tes[k("gran")], tes_home()[k("gran")]), (0.4, 0.0));
        m.set_tes(0, k("dkick"), 8.3).unwrap();
        assert_eq!(tes_text(k("dkick"), m.chans[0].tes[k("dkick")]), "Luminosità");
        let lava = m.tes_look(0).unwrap();
        let cmd = m.tes_act(0, 0).0.unwrap();
        assert!(cmd["tes"].get("abass").is_none() && cmd["tes"].get("tri").is_none());
        for (key, v) in cmd["tes"].as_object().unwrap() {
            let f = TES[k(key)];
            assert!((f.2..=f.3).contains(&v.as_f64().unwrap()), "{key} {v}");
        }
        assert!(m.tes_look(0).unwrap() != lava);
        assert_eq!(m.tes_act(0, 1).1, "Casuale 1 di 2");
        assert_eq!(m.tes_look(0).unwrap(), lava);
        assert_eq!((m.chans[0].tes[k("abass")], m.chans[0].tes[k("dkick")]), (0.8, 8.0));
    }

    #[test]
    fn auto_cut_ftb() {
        let mut m = Mixer::default();
        m.adopt(&state());
        // AUTO del canale 2, che sta gia' salendo: torna a zero
        assert_eq!(m.auto_ch(1).unwrap(), json!({ "cmd": "ch.set", "ch": 1, "fader": 0.0, "fade": 2.0 }));
        // AUTO del canale 3, a zero: sale
        assert_eq!(m.auto_ch(2).unwrap()["fader"], 1.0);
        // crossfader a 0,25: AUTO va su B, di nuovo AUTO torna su A
        assert_eq!(m.auto_x(), json!({ "cmd": "xf", "v": 1.0, "fade": 2.0 }));
        assert_eq!(m.auto_x()["v"], 0.0);
        // CUT dopo un AUTO verso A: va su B subito
        assert_eq!(m.cut(), json!({ "cmd": "xf", "v": 1.0 }));
        assert_eq!(m.xf, 1.0);
        assert_eq!(m.ftb()["v"], 0.0);
        assert_eq!(m.ftb()["v"], 1.0);
        // tempo zero: subito, senza dissolvenza in corso
        m.fade_time = 0.0;
        m.auto_x();
        assert_eq!((m.xf, m.xf_to), (0.0, None));
        assert_eq!(m.count(20)["n"], 16);
        assert_eq!(m.chans.len(), 16);
        assert_eq!(m.set_ch(0, "bus", json!("T")).unwrap(), json!({ "cmd": "ch.set", "ch": 0, "bus": "T" }));
    }
}
