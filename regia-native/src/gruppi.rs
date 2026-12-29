//! Pannello Effetti a schede (27/12/2026): i cursori di una pagina Tessuto divisi in gruppi, come
//! nella pagina web, e i preferiti dell'utente. Un generatore nuovo va aggiunto qui (lo dicono i test).

use crate::mixer;
use serde_json::{json, Value};
use std::path::PathBuf;

/// nome del gruppo e chiavi del motore
pub type Gruppo = (&'static str, &'static [&'static str]);
/// posizioni fisse prima dei gruppi della pagina
pub const PREFERITI: usize = 0;
pub const MODIFICATI: usize = 1;

// per ogni pagina: i gruppi della scheda Generatore, poi (_COL) la scheda Colori
const LINEE: &[Gruppo] = &[
    ("Forma", &["forma", "formaB", "fus", "morf", "amp", "fr", "ruv", "larg", "all", "tw", "dis", "sca", "copie"]),
    ("Terreno", &["pro", "tor", "picc"]),
    ("Griglie", &["gq", "gx", "gy", "gdim", "gpro", "gvar", "gcel", "gbor", "gvc", "gvol", "gprz", "gor", "gdis", "gspa", "grot"]),
    ("Linee", &["n", "punti", "passo", "spess", "prosp", "cro", "nasc", "trat", "tratl", "imp", "nodi"]),
    ("Luce", &["luc", "laz", "lel", "lor", "sci", "niti", "lu2", "az2"]),
    ("Movimento", &["speed", "vel", "evo", "vivo", "res"]),
    ("Camera", &["yaw", "pit", "rol", "dist", "fov", "mira", "orb", "gir", "vaga", "fuoco", "sfoc"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "onm", "mos", "mosb"]),
    ("Blur", &["onb", "blut", "blu", "blua", "sfu"]),
    ("Scia e luce", &["scia", "sciaz", "sciar", "bag", "nucleo", "inte", "coda", "neb"]),
];
const LINEE_COL: &[&str] = &["mix", "dis2", "cre", "sat", "contr", "lum", "tinta", "giro", "inv", "invq"];
const RETTE: &[Gruppo] = &[
    ("Forma", &["forma", "morf", "gdim", "gpro", "gspa", "copie"]),
    ("Punti e laser", &["pn", "coll", "dens", "sfum", "vol", "nodi", "pvar", "ext", "exts", "trv"]),
    ("Moduli", &["gq", "seme", "ann", "annp", "annr", "annz", "con", "gprz", "gx", "gy", "gcel", "gvol", "gvar", "gor", "gdis", "grot", "gbor", "vert"]),
    ("Tunnel e fasci", &["n", "passo", "tunr", "tunc", "rf", "fap"]),
    ("Linee", &["spess", "prosp", "nasc", "trat", "tratl", "imp", "gvc"]),
    ("Luce", &["luc", "laz", "lel", "lor", "sci", "niti", "lu2", "az2"]),
    ("Movimento", &["speed", "evo", "vel", "res"]),
    ("Camera", &["yaw", "pit", "rol", "dist", "fov", "mira", "orb", "gir", "vaga", "fuoco", "sfoc"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "onm", "mos", "mosb"]),
    ("Blur", &["onb", "blut", "blu", "blua", "sfu"]),
    ("Scia e luce", &["scia", "sciaz", "sciar", "bag", "nucleo", "inte", "neb"]),
];
const RETTE_COL: &[&str] = &["mix", "dis2", "sat", "contr", "lum", "tinta", "giro", "inv", "invq"];
const GRIGLIE: &[Gruppo] = &[
    ("Griglia", &["fan", "quan", "cel", "kol", "vari", "den", "vers", "seg", "gro"]),
    ("Segno", &["riem", "th", "mor", "lays", "sov"]),
    ("Ritmo", &["scat", "bat", "qua2", "vel", "rit", "bri", "acc", "snr"]),
    ("Movimento", &["vrate", "srot", "sx", "sy", "gvel", "nsca", "vnoi", "camb", "regia", "dis3"]),
    ("Scia", &["sci", "sdx", "sdy", "szo"]),
    ("Inquadratura", &["zoom", "avv", "rol", "orto", "cx", "cy", "spec", "asse", "ruo"]),
    ("Sfocatura e mosh", &["sblur", "dof", "smosh", "mcon", "mdur", "mblo", "mvel"]),
    ("Immagine", &["lumi", "con", "lim", "abe", "bag", "gra", "vig", "res"]),
];
const GRIGLIE_COL: &[&str] = &["mix", "dis2", "tinta", "giro", "inv"];
const PROCESSI: &[Gruppo] = &[
    ("Processo", &["fan", "quan", "rag", "vari", "disp", "campo", "bordo"]),
    ("Comportamento", &["vel", "cont", "forz", "err", "nsca", "centri"]),
    ("Segno", &["th", "opa", "cur", "scu", "mem", "fre", "ele", "ril", "segue", "stac"]),
    ("Ritmo", &["kck", "snr", "imp", "bat", "acc", "camb", "regia", "dis3"]),
    ("Inquadratura", &["vrate", "srot", "zoom", "avv", "rol", "gvel", "orto", "cx", "cy", "spec", "asse", "ruo"]),
    ("Sfocatura e mosh", &["sblur", "dof", "smosh", "mcon", "mdur", "mblo", "mvel"]),
    ("Immagine", &["espo", "lumi", "con", "lim", "abe", "bag", "gra", "vig", "res"]),
];
const PROCESSI_COL: &[&str] = &["mix", "dis2", "tinta", "giro", "inv"];
const DATI: &[Gruppo] = &[
    ("Dati", &["fan", "quan", "sca", "den", "sez", "vsc", "ordi", "tes", "lin"]),
    ("Segno e pannelli", &["th", "dim", "amp", "pan", "pav", "rit", "sfal"]),
    ("Ritmo", &["scat", "bat", "acc", "snr", "imp", "camb", "regia", "dis3"]),
    ("Movimento", &["vrate", "srot", "turb", "nsca", "esp", "taglio", "vita", "gvel", "inc"]),
    ("Inquadratura", &["zoom", "avv", "orto", "rol", "cx", "cy", "spec", "asse", "ruo"]),
    ("Scia, blur e mosh", &["sci", "sblur", "dof", "smosh", "mcon", "mdur", "mblo", "mvel"]),
    ("Immagine", &["lumi", "con", "lim", "mac", "abe", "bag", "gra", "vig", "res"]),
];
const DATI_COL: &[&str] = &["mix", "dis2", "tinta", "giro", "inv"];
const FLUIDO: &[Gruppo] = &[
    ("Superficie", &["tipo", "sw", "amp", "scala", "vonde", "cres", "det", "warp", "stira", "vento", "vdir", "sim"]),
    ("Gocce", &["sg", "gdis", "pio", "gk", "gr", "gf", "anelli", "vanel", "dur", "visc", "gar"]),
    ("Schizzi", &["ss", "cad", "nsch", "hsch"]),
    ("Materia", &["mate", "rim", "bw", "corpo", "liv", "neb"]),
    ("Luce", &["luce", "cop", "mor", "cavo", "piat", "laz", "lel", "luce2"]),
    ("Camera", &["elev", "dist", "fov", "yaw", "incl", "giroc", "ond"]),
    ("Movimento", &["vel", "res"]),
    ("Effetti", &["zoom", "scia", "bag", "sep", "cont", "grana", "vign", "lim"]),
];
const FLUIDO_COL: &[&str] = &["mix", "dis2", "tinta", "giro", "inv"];
const PLEXUS: &[Gruppo] = &[
    ("Forma", &["forma", "np", "seme", "corpo", "sim", "irr", "amp", "freq", "racc", "nraz", "stretto", "allx", "allz", "scorri"]),
    ("Collegamenti", &["lega", "ldist", "lmax", "lhub", "nhub"]),
    ("Linee", &["sl", "sp", "esp", "tmin", "luce", "alfa", "sfum", "fus"]),
    ("Punti e facce", &["sp_", "tipop", "prag", "sf", "opf"]),
    ("Impulsi", &["urto", "lampo", "vlam"]),
    ("Movimento", &["vel", "res"]),
    ("Camera", &["dist", "fov", "yaw", "elev", "posx", "posy", "giroy", "girox", "ond", "neb"]),
    ("Effetti", &["zoom", "scia", "bag", "sep", "cont", "grana", "vign", "lim"]),
];
const PLEXUS_COL: &[&str] = &["mix", "dis2", "tinta", "giro", "inv"];
const WIREFRAME: &[Gruppo] = &[
    ("Forma", &["fan", "quan", "det", "irr", "rug", "slan", "vari", "copie"]),
    ("Linee", &["tratto", "th", "hid", "rim", "lon", "dlim", "corpo", "liv", "vliv", "vari2", "eco"]),
    ("Movimento", &["vrate", "vita", "nuoto", "nvel", "indip", "nois", "nsca", "vnoi", "gon", "spet", "onda", "vond", "ondA", "tor", "esp"]),
    ("Nascita e regia", &["dur", "gini", "camb", "regia", "dis3"]),
    ("Inquadratura", &["srot", "zoom", "avv", "gvel", "yaw", "inc", "rol", "orb", "cx", "cy", "spec", "asse", "ruo"]),
    ("Sfocatura e mosh", &["sblur", "dof", "foc", "smosh", "mcon", "mdur", "mblo", "mvel"]),
    ("Immagine", &["lumi", "con", "bit", "sog", "lim", "abe", "bag", "gra", "vig", "res"]),
];
const WIREFRAME_COL: &[&str] = &["mix", "dis2", "tinta", "giro", "inv"];
const CRISTALLI: &[Gruppo] = &[
    ("Cristalli", &["fan", "dens", "alt", "spe", "ram", "ang", "reg", "dis", "nod", "cro", "lati"]),
    ("Crescita", &["vrate", "cic", "regia", "dur", "ten", "gini", "dis3"]),
    ("Filo e ghiaccio", &["sfilo", "fspe", "fstr", "flu", "ori", "las", "fra", "fin"]),
    ("Inquadratura", &["zoom", "cx", "cy", "scor", "orb", "spec", "asse", "ruo"]),
    ("Luce e materia", &["lumi", "lang", "lgir", "rif", "sci", "vsci", "facc", "tras", "irr", "omb", "vari"]),
    ("Sfocatura e mosh", &["sblur", "dof", "foc", "smosh", "mcon", "mdur", "mblo", "mvel"]),
    ("Immagine", &["con", "bit", "sog", "lim", "abe", "bag", "gra", "vig", "res"]),
];
const CRISTALLI_COL: &[&str] = &["mix", "dis2", "tinta", "giro", "inv"];
const MICELIO: &[Gruppo] = &[
    ("Forma", &["speed", "vari", "num", "seme", "der", "auto", "autot", "pas", "tipo", "peso"]),
    ("Velo", &["mot", "amp", "pie", "mol", "curs", "rug", "gra", "cur", "curv", "att", "fog"]),
    ("Fisario", &["sd0", "sd1", "sde", "sa0", "sa1", "ra0", "ra1", "md0", "md1", "tre", "folla"]),
    ("Traccia e nascita", &["tris", "dec", "dif", "varz", "vars", "spec", "ost", "nas", "spo", "ric", "bor"]),
    ("Nutrimento", &["nut", "nutf", "nutd"]),
    ("Aspetto", &["dimp", "veli", "corpo", "riv", "laz", "lel", "vol", "ril", "scin", "puls"]),
    ("Camera", &["orto", "yaw", "pit", "rol", "dist", "fov", "mirx", "miry", "esp", "orb", "gir", "vaga", "fuoco", "sfoc", "copie"]),
    ("RGB, mosh e blur", &["sep", "sepa", "sepv", "onm", "mos", "mosb", "onb", "blut", "blu", "blua", "sfu"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "nucleo", "inte", "neb", "inv", "invq", "sat", "contr", "lum", "lim", "res"]),
];
const MICELIO_COL: &[&str] = &["mix", "dis2", "nero", "colm", "cols", "colv", "nod", "tinta", "giro"];
const TAVOLE: &[Gruppo] = &[
    ("Forma", &["speed", "forma", "seme", "gpro", "dens", "det", "alt", "stac", "copie", "tipo"]),
    ("Disegno", &["cicl", "cdur", "cten", "morf", "pun"]),
    ("Circuiti", &["nic", "pas", "ram", "rams", "pour", "lam"]),
    ("Architettura", &["stile", "stanze", "piani", "muri", "arr", "quo", "tes", "ret", "grit", "grig", "grip"]),
    ("Linee e impulsi", &["spess", "prosp", "nasc", "tratl", "som", "gvc", "imp", "impv", "impl", "impf"]),
    ("Facce e luce", &["riem", "luc", "laz", "lel", "lor"]),
    ("Camera", &["orto", "yaw", "pit", "rol", "dist", "fov", "mirx", "miry", "esp", "orb", "gir", "vaga", "fuoco", "sfoc"]),
    ("RGB, mosh e blur", &["sep", "sepa", "sepv", "onm", "mos", "mosb", "onb", "blut", "blu", "blua", "sfu"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "nucleo", "inte", "neb", "inv", "invq", "sat", "contr", "lum", "res"]),
];
const TAVOLE_COL: &[&str] = &["mix", "dis2", "tinta", "giro"];
const BLOB: &[Gruppo] = &[
    ("Che cosa guarda", &["can", "modo", "vista", "forme", "dh", "ogni"]),
    ("Rilevatore", &["blur", "blk", "adc", "morph", "msens", "mmem", "amin", "amax", "maxb"]),
    ("Tracking", &["match", "miss", "minage", "smooth"]),
    ("Video", &["dim", "vlum", "vsat", "vcon", "spec"]),
    ("Punti e riquadri", &["spt", "prag", "parea", "sbox", "bpad", "clen"]),
    ("Linee", &["slin", "ldist", "lmax", "lfade", "th", "alfa", "bsz"]),
    ("Testi", &["stxt", "fsz", "toff", "lead", "sctr", "sgra", "sgrid", "gmax"]),
    ("Effetti", &["scia", "bag", "sep", "zoom", "inv", "res"]),
];
const BLOB_COL: &[&str] = &["mix", "dis2", "tinta", "giro"];
const SPECTRA2: &[Gruppo] = &[
    ("Schermata", &["grig", "vista", "vari", "seme", "gap", "dis3", "vrate"]),
    ("Riquadri della griglia", &["q1", "q2", "q3", "q4", "q5", "q6", "q7", "q8", "q9"]),
    ("Lettura", &["pend", "equi", "dina", "amp", "sala", "cad", "lisc", "fmin", "fmax"]),
    ("Forma", &["zoom", "dett", "mem", "fvel", "pros", "giroF", "spec", "fasm"]),
    ("Linee e luce", &["spe", "riem", "lumi", "con", "bag", "scia", "grl", "etd", "setic", "sgrid", "spicc"]),
    ("Effetti", &["inv", "res"]),
];
const SPECTRA2_COL: &[&str] = &["mix", "dis2", "tinta", "giro"];
const LAVA: &[Gruppo] = &[
    ("Movimento", &["vel", "spinta", "deriva", "derivax", "turb", "respiro", "res"]),
    ("Materia", &["rilievo", "scala", "allunga", "gonfia", "pieghe", "focolai", "grinze", "passo", "morbido"]),
    ("Texture", &["grana", "granadim", "fibra", "pelle"]),
    ("Particelle", &["pquant", "pdim", "pvel", "pint"]),
];
const LAVA_COL: &[&str] = &["mix", "dis", "inv", "invq", "sat", "contr", "lum", "lim", "tinta", "giro", "luce", "solchi", "lucido"];
const CELLULE: &[Gruppo] = &[
    ("Forma", &["forma", "formaB", "fus", "morf", "cel", "ruv", "amp", "mor", "mem", "nit", "tw", "dis"]),
    ("Gocce", &["gocr", "gocd", "gocv", "gocc"]),
    ("Materia", &["bor", "bsp", "bgr", "celq", "vela", "vene", "venes", "ril"]),
    ("Cellule del tessuto", &["tes", "tesd", "tesm", "tesw", "tesv", "nuc", "tesc"]),
    ("Volume e luce", &["vol", "vola", "luz", "luc"]),
    ("Curve di livello", &["iso", "isn", "iss", "riem"]),
    ("Movimento", &["speed", "evo", "der", "dera", "res"]),
    ("Vista", &["zoom", "rol", "panx", "pany", "gir", "vaga", "copie"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "mos", "mosb"]),
    ("Blur", &["blut", "blu", "blua", "sfu"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "inte"]),
];
const CELLULE_COL: &[&str] = &["mix", "dis2", "mis", "stac", "ban", "inv", "invq", "sat", "contr", "lum", "lim", "tinta", "giro"];
const TESTI: &[Gruppo] = &[
    ("Testi", &["mie", "miec", "voc", "font", "camb", "scr", "glit"]),
    ("Forma", &["forma", "morf", "n", "car", "prof", "larg", "vuoto", "mur", "vert", "scor", "colo", "lati", "par", "onda", "tors"]),
    ("Carattere", &["corpo", "cvar", "cond", "condv", "trk", "peso", "gras", "cont", "barr", "evid", "gig", "gigx", "gigl"]),
    ("Movimento", &["speed", "vel", "vvar", "evo", "res"]),
    ("Datamosh", &["onm", "mosh", "moshc", "moshb", "moshv", "moshr", "moshd"]),
    ("Tagli", &["tagm", "tag", "tagn", "tagv", "spec", "specz"]),
    ("Camera", &["yaw", "pit", "rol", "dist", "fov", "orb", "gir", "vaga", "fuoco", "sfoc"]),
    ("Scia e luce", &["scia", "sciaz", "sciar", "bag", "nucleo", "inte", "lvar", "neb", "filo", "freno"]),
];
const TESTI_COL: &[&str] = &["mix", "dis2", "cmod", "tvar", "inv", "invq", "sat", "contr", "lum", "tinta", "giro"];
const VELI: &[Gruppo] = &[
    ("Forma", &["forma", "formaB", "fus", "morf", "veli", "dv", "larg", "amp", "fr", "piega", "ruv", "all", "strap", "pizz", "tw", "dis", "copie"]),
    ("Materia", &["modo", "np", "n", "spess", "prosp", "irr", "buchi", "fsal", "luce", "imp", "scin"]),
    ("Movimento", &["speed", "evo", "vel", "onda", "res"]),
    ("Camera", &["yaw", "pit", "rol", "dist", "fov", "lat", "orb", "gir", "vaga", "fuoco", "sfoc"]),
    ("Mosh", &["mon", "mosh", "mbl", "mtr", "mdur", "mlab", "mrit"]),
    ("Scia e luce", &["scia", "sciaz", "sciar", "bag", "nucleo", "inte", "freno", "neb"]),
];
const VELI_COL: &[&str] = &["mix", "dis2", "cvar", "cmac", "csep", "cre", "inv", "invq", "sat", "contr", "lum", "lim", "tinta", "giro"];
const CORDE2: &[Gruppo] = &[
    ("Figura", &["forma", "morf", "hold", "fans", "lines", "ton", "lA", "lD", "lR"]),
    ("Corde", &["width", "white", "sfuc", "hue", "tondo", "laz", "sci", "tre", "passo", "som", "inte"]),
    ("Nodi", &["breath", "wave", "orbit", "wander", "spring", "burst", "grav", "snap"]),
    ("Linee", &["fan", "drift", "weave", "pluck", "pulse", "frame", "harp"]),
    ("Movimento e camera", &["speed", "rot", "tunnel", "twin", "deep", "stretch", "zoom", "yaw", "pit", "dist", "orb", "vaga", "neb", "spec", "res"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "onm", "mos", "mosb"]),
    ("Blur", &["onb", "blut", "blu", "blua", "blud", "bluf", "sfu"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "nucleo"]),
];
const CORDE2_COL: &[&str] = &["mix", "dis2", "inv", "invq", "sat", "contr", "lum", "tinta", "giro"];
const CRESTE2: &[Gruppo] = &[
    ("Forma", &["seme", "morf", "liv", "amp", "dis", "fr", "ruv", "det", "aff", "bor"]),
    ("Colore delle creste", &["flu", "ban", "sta", "gra0", "ondc", "neb", "net", "fase"]),
    ("Superficie", &["ril", "laz", "filo", "filos", "omb", "gra", "gdm", "gst", "lin", "ldir", "lnn", "lsp", "inte"]),
    ("Movimento", &["speed", "ava", "par", "mar", "evo", "res"]),
    ("Inquadratura", &["zoom", "px", "py", "rol", "gir", "vaga", "spec"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "onm", "mos", "mosb"]),
    ("Blur", &["onb", "blut", "blu", "blua", "blud", "bluf", "sfu"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "nucleo"]),
];
const CRESTE2_COL: &[&str] = &["mix", "dis2", "inv", "invq", "sat", "contr", "lum", "lim", "tinta", "giro"];
const RILIEVO: &[Gruppo] = &[
    ("Forma", &["forma", "formaB", "fus", "morf", "amp", "fr", "ruv", "tor", "picc"]),
    ("Superficie", &["gty", "gra", "gdm", "gst", "gan", "gfi", "lin", "ldir", "lnn", "lsp"]),
    ("Luce", &["laz", "lel", "lor", "dif", "sci", "niti", "omb", "lu2", "az2", "inte", "neb"]),
    ("Movimento", &["speed", "ava", "der", "evo", "res"]),
    ("Camera", &["yaw", "pit", "rol", "dist", "fov", "orb", "gir", "vaga"]),
    ("RGB e mosh", &["sep", "sepa", "sepv", "onm", "mos", "mosb"]),
    ("Blur", &["onb", "blut", "blu", "blua", "blud", "bluf", "sfu", "morb"]),
    ("Scia e bagliore", &["scia", "sciaz", "sciar", "bag", "nucleo"]),
];
const RILIEVO_COL: &[&str] = &["mix", "dis2", "cre", "inv", "invq", "sat", "contr", "lum", "tinta", "giro"];
// generatori di prima delle pagine: Spectra, il primo Tessuto, Corde cinetiche, Creste
const SPECTRA: &[Gruppo] = &[("Vista", &["view", "pal", "log", "gain", "speed", "labels"])];
const TESSUTO: &[Gruppo] = &[
    ("Movimento", &["speed", "zoom", "rot", "drift", "flow", "res"]),
    ("Dettaglio", &["min", "max", "bal", "zone", "grain"]),
    ("Rilievo e luce", &["relief", "height", "mass", "angle", "lum", "vig", "inten", "tri"]),
    ("Texture", &["tex", "txa", "txd", "tsc", "tso", "tfl", "gran", "gsize"]),
    ("Particelle", &["parts", "psize", "dep", "pag"]),
];
const CORDE: &[Gruppo] = &[
    ("Base", &["speed", "zoom", "lines", "fans", "width", "pal", "white", "round", "lock"]),
    ("Nodi", &["breath", "wave", "orbit"]),
    ("Linee", &["fan", "drift", "weave", "pluck"]),
    ("Figura", &["rot", "tunnel", "twin", "deep", "hue"]),
    ("Forme", &["wander", "spring", "burst", "grav", "snap", "frame", "harp", "stretch", "pulse", "mirror"]),
];
const CRESTE: &[Gruppo] = &[
    ("Forma", &["shape", "seed", "plate", "relief", "fog", "power", "seq", "every", "loop"]),
    ("Nuvole", &["cover", "size", "detail", "sun", "wind", "dir"]),
    ("Particelle", &["px", "pxsrc", "pxcol", "count", "psize", "pmove", "opac", "gate", "base"]),
];
const CRESTE_COL: &[&str] = &["mix", "con", "bri", "period", "amp", "phase"];
/// scheda Audio: per ogni banda "agisce su" e quantita'
pub const AUDIO: [&str; 8] = ["dbass", "abass", "dmid", "amid", "dhigh", "ahigh", "dkick", "akick"];
/// cursori della scheda Audio: le Corde cinetiche hanno solo le quantita', Spectra e Creste niente
pub fn audio(key: &str) -> &'static [&'static str] {
    match key {
        "corde" => &["akick", "abass", "amid", "ahigh"],
        "spectra" | "creste" | "" => &[],
        _ => &AUDIO,
    }
}

/// da dove vengono i cursori del pannello: una pagina Tessuto, un generatore di prima, o niente
/// (video, sorgenti dal vivo, testi, generatori semplici: solo audio ed effetti del canale)
#[derive(Clone, Copy)]
pub enum Fonte {
    Pag(&'static crate::pagina::Pagina),
    Prima(&'static str),
    Niente,
}
/// numero della fonte: le pagine hanno il loro indice, gli altri stanno dopo
pub const PRIMA: [&str; 4] = ["spectra", "tessuto", "corde", "creste"];
pub const N_PRIMA: usize = 90;
pub const N_NIENTE: usize = 98;

impl Fonte {
    pub fn di(n: usize) -> Fonte {
        if let Some(p) = crate::pagina::PAGINE.get(n) { return Fonte::Pag(p); }
        n.checked_sub(N_PRIMA).and_then(|k| PRIMA.get(k)).map_or(Fonte::Niente, |k| Fonte::Prima(k))
    }
    pub fn key(&self) -> &'static str {
        match self { Fonte::Pag(p) => p.key, Fonte::Prima(k) => k, Fonte::Niente => "" }
    }
    pub fn par(&self) -> &'static [crate::pagina::Par] {
        match self {
            Fonte::Pag(p) => p.par,
            Fonte::Prima("spectra") => &mixer::SPX,
            Fonte::Prima("tessuto") => &mixer::TES,
            Fonte::Prima("corde") => &mixer::CDE,
            Fonte::Prima("creste") => &mixer::CRS,
            _ => &[],
        }
    }
    pub fn text(&self, k: usize, v: f64) -> String {
        match self {
            Fonte::Pag(p) => p.text(k, v),
            Fonte::Prima("spectra") => mixer::spx_text(k, v),
            Fonte::Prima("tessuto") => mixer::tes_text(k, v),
            Fonte::Prima("corde") => mixer::cde_text(k, v),
            Fonte::Prima("creste") => mixer::crs_text(k, v),
            _ => String::new(),
        }
    }
    /// voci di un cursore che e' una scelta (vuoto = numero)
    pub fn scelte(&self, k: usize) -> Vec<String> {
        let Some(f) = self.par().get(k) else { return vec![] };
        match self {
            Fonte::Pag(p) => (p.scelte)(f.5).iter().map(|s| s.to_string()).collect(),
            Fonte::Prima(_) if matches!(f.5, "view" | "pal" | "log" | "onoff" | "res" | "tex" | "tgt" | "round" | "lock" | "shape" | "plate" | "seq" | "pxmode" | "pxsrc" | "pxcol") =>
                (0..=f.3 as usize).map(|i| self.text(k, i as f64)).collect(),
            _ => vec![],
        }
    }
    /// i cursori che adesso servono (le Creste ne nascondono secondo forma e particelle)
    pub fn visibile(&self, k: usize, v: &[f64]) -> bool {
        match self {
            Fonte::Prima("creste") => v.try_into().is_ok_and(|v| mixer::crs_keys(true, v).contains(&k)),
            _ => true,
        }
    }
}

pub fn di(key: &str) -> &'static [Gruppo] {
    match key {
        "lava" => LAVA,
        "cellule" => CELLULE,
        "testi" => TESTI,
        "veli" => VELI,
        "corde2" => CORDE2,
        "creste2" => CRESTE2,
        "rilievo" => RILIEVO,
        "linee" => LINEE,
        "rette" => RETTE,
        "fluido" => FLUIDO,
        "griglie" => GRIGLIE,
        "processi" => PROCESSI,
        "dati" => DATI,
        "plexus" => PLEXUS,
        "wireframe" => WIREFRAME,
        "cristalli" => CRISTALLI,
        "micelio" => MICELIO,
        "tavole" => TAVOLE,
        "blob" => BLOB,
        "spectra2" => SPECTRA2,
        "spectra" => SPECTRA,
        "tessuto" => TESSUTO,
        "corde" => CORDE,
        "creste" => CRESTE,
        _ => &[],
    }
}
pub fn colori(key: &str) -> &'static [&'static str] {
    match key {
        "lava" => LAVA_COL,
        "cellule" => CELLULE_COL,
        "testi" => TESTI_COL,
        "veli" => VELI_COL,
        "corde2" => CORDE2_COL,
        "creste2" => CRESTE2_COL,
        "rilievo" => RILIEVO_COL,
        "linee" => LINEE_COL,
        "rette" => RETTE_COL,
        "fluido" => FLUIDO_COL,
        "griglie" => GRIGLIE_COL,
        "processi" => PROCESSI_COL,
        "dati" => DATI_COL,
        "plexus" => PLEXUS_COL,
        "wireframe" => WIREFRAME_COL,
        "cristalli" => CRISTALLI_COL,
        "micelio" => MICELIO_COL,
        "tavole" => TAVOLE_COL,
        "blob" => BLOB_COL,
        "spectra2" => SPECTRA2_COL,
        "creste" => CRESTE_COL,
        _ => &[],
    }
}

/// "Griglie · Colonne" dentro il gruppo diventa "Colonne"; nei Preferiti resta intero
pub fn corto(label: &str) -> String {
    // "Mosh · Acceso" sta accanto a "Mosh": qui il nome serve intero
    let s = label.split_once(" · ").map_or(label, |x| if x.1 == "Acceso" { label } else { x.1 });
    let mut c = s.chars();
    c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// cursori della vista Modificati: quelli gia' mostrati restano al loro posto (non spariscono sotto
/// il mouse quando tornano al valore iniziale), i nuovi vanno in fondo
pub fn modificati(prima: &[usize], ora: &[usize]) -> Vec<usize> {
    let mut v = prima.to_vec();
    v.extend(ora.iter().filter(|k| !prima.contains(k)));
    v
}

// ---------- preferiti: chiave della pagina -> chiavi dei cursori ----------
fn path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("RegiaStandalone").join("preferiti.json")
}
pub fn leggi() -> Value {
    std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}
pub fn scrivi(v: &Value) -> Result<(), String> {
    let p = path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v).unwrap()).and_then(|_| std::fs::rename(&tmp, &p)).map_err(|e| e.to_string())
}
pub fn stelle(v: &Value, page: &str) -> Vec<String> {
    v[page].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}
/// mette o toglie la stella
pub fn stella(v: &mut Value, page: &str, key: &str) {
    let mut s = stelle(v, page);
    match s.iter().position(|x| x == key) {
        Some(i) => { s.remove(i); }
        None => s.push(key.into()),
    }
    v[page] = json!(s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ogni_cursore_sta_in_un_posto_solo() {
        for n in (0..crate::pagina::PAGINE.len()).chain(N_PRIMA..N_PRIMA + PRIMA.len()) {
            let p = Fonte::di(n);
            let tutte: Vec<&str> = di(p.key()).iter().flat_map(|g| g.1).chain(colori(p.key())).chain(audio(p.key())).copied().collect();
            // "fx" delle Creste accende l'onda sugli altri canali: qui non serve
            let par: Vec<_> = p.par().iter().filter(|f| (p.key(), f.0) != ("creste", "fx")).collect();
            for f in &par {
                assert_eq!(tutte.iter().filter(|k| **k == f.0).count(), 1, "{} {}", p.key(), f.0);
            }
            assert!(tutte.len() == par.len() && !par.is_empty(), "{}", p.key());
        }
    }

    #[test]
    fn generatori_di_prima() {
        let t = Fonte::di(N_PRIMA + 1);
        assert_eq!((t.key(), t.scelte(23).len(), t.scelte(0).len()), ("tessuto", 8, 0));
        assert_eq!(Fonte::di(N_PRIMA).scelte(0)[0], mixer::spx_text(0, 0.0));
        assert_eq!((Fonte::di(N_NIENTE).key(), Fonte::di(N_NIENTE).par().len()), ("", 0));
        // Creste: le Nuvole solo con quella forma, il resto delle particelle solo se accese
        let c = Fonte::di(N_PRIMA + 3);
        let k = |x: &str| c.par().iter().position(|f| f.0 == x).unwrap();
        let mut v: Vec<f64> = c.par().iter().map(|f| f.4).collect();
        assert!(!c.visibile(k("cover"), &v) && !c.visibile(k("count"), &v) && c.visibile(k("px"), &v));
        v[k("shape")] = 8.0;
        v[k("px")] = 1.0;
        assert!(c.visibile(k("cover"), &v) && c.visibile(k("count"), &v));
    }

    #[test]
    fn stelle_e_modificati() {
        let mut v = json!({});
        stella(&mut v, "linee", "amp");
        stella(&mut v, "linee", "fr");
        stella(&mut v, "linee", "amp");
        assert_eq!((stelle(&v, "linee"), stelle(&v, "lava")), (vec!["fr".to_string()], vec![]));
        assert_eq!(modificati(&[5, 2], &[2, 7]), vec![5, 2, 7]);
        assert_eq!((corto("Griglie · Colonne"), corto("Forma")), ("Colonne".into(), "Forma".into()));
    }
}
