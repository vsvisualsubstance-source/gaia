//! Corde cinetiche (23/12/2026): la pagina "Corde cinetiche" dell'utente (plancia/regia/gen/corde.html)
//! portata nel motore, come generatore "corde". String art: ogni linea e' una corda del cerchio che
//! passa per il nodo del suo ventaglio; le figure (stelle, triangoli, nodi) si trasformano una
//! nell'altra ogni 24 s, e 22 movimenti si mescolano sopra (respiro, onda, molla, gravita'...).
//!
//! La geometria (le corde come segmenti) si calcola sulla CPU a ogni frame, in meno di un
//! millisecondo; la GPU le disegna come quadrilateri con antialias (comp.rs, generatore 14), nello
//! stesso ordine della pagina. Prima si disegnava tutto su CPU (tiny-skia, poi un tracciatore
//! proprio): 40 ms a frame gia' con le impostazioni di base, fino a 2 s con tunnel e doppio strato.
//! Tolti rispetto alla pagina: "Segui dito o mouse" (non c'e' un puntatore), i colori personalizzati,
//! l'export.
//! Audio: le bande della reattivita' del motore (bassi, medi, alti, colpo) al posto del microfono.
//! Parametri (ch.set "cde"): stessi nomi degli id della pagina, piu' "round", "lock" e "mix"
//! (combinazione pronta: proiezione, live, libero, caso, zero).

use serde_json::{Map, Value, json};
use std::f32::consts::{PI, TAU};
use std::time::Instant;

const R: f32 = PI / 180.0;
const HOLD: f32 = 3.0;
const MORPH: f32 = 21.0;

/// figure: A apertura del ventaglio, D passo tra i nodi, r distanza del nodo dal centro, p1 p2
/// fasi, bump quanto r si gonfia a meta' morph (angoli in gradi)
struct Fig {
    a: f32,
    d: f32,
    r: f32,
    p1: f32,
    p2: f32,
    bump: f32,
}
const FIG: [Fig; 6] = [
    Fig { a: 180.0, d: 180.0, r: 0.05, p1: 0.0, p2: 90.0, bump: 0.93 },
    Fig { a: 120.0, d: 240.0, r: 0.05, p1: 180.0, p2: 0.0, bump: 0.0 },
    Fig { a: 60.0, d: 240.0, r: 1.0, p1: 180.0, p2: 0.0, bump: -0.12 },
    Fig { a: 180.0, d: 60.0, r: 0.05, p1: 0.0, p2: 90.0, bump: 0.9 },
    Fig { a: 72.0, d: 144.0, r: 0.04, p1: 0.0, p2: 180.0, bump: 0.0 },
    Fig { a: 60.0, d: -120.0, r: 1.0, p1: 0.0, p2: 180.0, bump: -0.12 },
];

#[allow(dead_code)] // i nomi sono nella Regia (regia-native/src/mixer.rs CDE_PAL)
pub const PAL_NAMES: [&str; 12] = ["Arcobaleno", "Fuoco", "Ghiaccio", "Rosso", "Bianco", "Bianco e rosso", "Neon", "Oro", "Bosco", "Tramonto", "Oceano", "Ultravioletto"];
const PAL: [[&str; 8]; 12] = [
    ["#f00", "#ff6a00", "#ffe600", "#2f0", "#00ffa8", "#00f", "#a0f", "#f0f"],
    ["#500", "#900", "#d10", "#f40", "#f70", "#fa0", "#fc3", "#f06"],
    ["#013", "#026", "#04a", "#07d", "#0ae", "#0dd", "#4ec", "#84f"],
    ["#300", "#500", "#700", "#900", "#b00", "#d00", "#f00", "#f24"],
    ["#444", "#666", "#888", "#aaa", "#bbb", "#ccc", "#ddd", "#fff"],
    ["#fff", "#fcc", "#f88", "#f44", "#f00", "#d00", "#a00", "#700"],
    ["#0ff", "#0cf", "#09f", "#54f", "#94f", "#d3f", "#f0c", "#f07"],
    ["#310", "#520", "#840", "#b60", "#d80", "#fa1", "#fc4", "#fe9"],
    ["#021", "#042", "#063", "#184", "#3a3", "#6c2", "#ad2", "#ef5"],
    ["#204", "#516", "#926", "#d34", "#f63", "#f93", "#fc5", "#fe9"],
    ["#013", "#025", "#048", "#07a", "#0ac", "#1dc", "#6fc", "#cfe"],
    ["#103", "#206", "#40a", "#60d", "#80f", "#a3f", "#c6f", "#eaf"],
];

/// i movimenti della pagina (senza "pull", che segue il mouse)
pub const MOVES: [&str; 22] = [
    "breath", "wave", "orbit", "fan", "drift", "weave", "pluck", "rot", "tunnel", "twin", "deep", "hue", "wander", "spring", "burst", "grav", "snap", "frame", "harp",
    "stretch", "pulse", "mirror",
];
/// combinazioni pronte della pagina ("caso" ne sceglie 4 a caso)
#[allow(dead_code)] // i nomi sono nella Regia (regia-native/src/mixer.rs CDE_MIX)
pub const MIXES: [&str; 5] = ["proiezione", "live", "libero", "caso", "zero"];

/// parametri di un canale Corde: tutto numeri (round e lock 0/1), nomi della pagina
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cde {
    pub speed: f32,
    pub zoom: f32,
    pub lines: f32,
    pub fans: f32,
    pub width: f32,
    pub pal: f32,
    pub white: f32,
    pub round: f32,
    pub lock: f32,
    pub mv: [f32; 22],
    pub akick: f32,
    pub abass: f32,
    pub amid: f32,
    pub ahigh: f32,
}

impl Default for Cde {
    fn default() -> Self {
        let mut c = Cde { speed: 1.0, zoom: 0.96, lines: 36.0, fans: 6.0, width: 1.0, pal: 0.0, white: 0.08, round: 0.0, lock: 0.0, mv: [0.0; 22], akick: 0.7, abass: 0.6, amid: 0.5, ahigh: 0.4 };
        c.set_mix("proiezione", &mut 1);
        c
    }
}

fn mi(name: &str) -> usize {
    MOVES.iter().position(|m| *m == name).unwrap_or(0)
}

impl Cde {
    fn m(&self, name: &str) -> f32 {
        self.mv[mi(name)]
    }
    /// (nome, valore, minimo, massimo) di ogni parametro tranne i movimenti
    fn fields(&mut self) -> [(&'static str, &mut f32, f32, f32); 13] {
        [
            ("speed", &mut self.speed, 0.1, 4.0),
            ("zoom", &mut self.zoom, 0.4, 2.2),
            ("lines", &mut self.lines, 8.0, 90.0),
            ("fans", &mut self.fans, 2.0, 24.0),
            ("width", &mut self.width, 0.3, 4.0),
            ("pal", &mut self.pal, 0.0, 11.0),
            ("white", &mut self.white, 0.0, 1.0),
            ("round", &mut self.round, 0.0, 1.0),
            ("lock", &mut self.lock, 0.0, 1.0),
            ("akick", &mut self.akick, 0.0, 1.0),
            ("abass", &mut self.abass, 0.0, 1.0),
            ("amid", &mut self.amid, 0.0, 1.0),
            ("ahigh", &mut self.ahigh, 0.0, 1.0),
        ]
    }
    /// combinazione pronta: i movimenti che non nomina vanno a zero
    pub fn set_mix(&mut self, name: &str, seed: &mut u32) {
        let m: Vec<(&str, f32)> = match name {
            "proiezione" => vec![("wave", 0.5), ("drift", 0.3), ("rot", 0.15)],
            "live" => vec![("breath", 0.6), ("pluck", 0.7), ("hue", 0.4), ("twin", 0.3)],
            "libero" => vec![("spring", 0.85), ("pulse", 0.6), ("frame", 0.7), ("wander", 0.3), ("drift", 0.2)],
            "zero" => vec![],
            "caso" => {
                let mut pool: Vec<&str> = MOVES.to_vec();
                let mut v = Vec::new();
                for _ in 0..4 {
                    let k = pool.remove((rnd(seed) * pool.len() as f32) as usize % pool.len());
                    let sign = if k == "rot" && rnd(seed) < 0.5 { -1.0 } else { 1.0 };
                    v.push((k, (0.25 + rnd(seed) * 0.6) * sign));
                }
                v
            }
            _ => return,
        };
        self.mv = [0.0; 22];
        for (k, x) in m {
            self.mv[mi(k)] = x;
        }
    }
    /// solo le chiavi date (numeri, anche come testo; round e lock anche bool)
    pub fn apply(&mut self, v: &Value) {
        let num = |x: &Value| x.as_f64().or_else(|| x.as_bool().map(|b| if b { 1.0 } else { 0.0 })).or_else(|| x.as_str().and_then(|s| s.parse().ok())).map(|f| f as f32);
        if let Some(name) = v["mix"].as_str() {
            let mut seed = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(7)) | 1;
            self.set_mix(name, &mut seed);
        }
        for (k, f, lo, hi) in self.fields() {
            if let Some(x) = num(&v[k]) {
                *f = x.clamp(lo, hi);
            }
        }
        for (i, k) in MOVES.iter().enumerate() {
            if let Some(x) = num(&v[*k]) {
                self.mv[i] = x.clamp(if *k == "rot" { -1.0 } else { 0.0 }, 1.0);
            }
        }
        self.lines = (self.lines / 2.0).round() * 2.0;
        self.fans = self.fans.round();
        self.pal = self.pal.round();
        self.round = self.round.round();
        self.lock = self.lock.round();
    }
    pub fn json(&self) -> Value {
        let mut o = Map::new();
        let mut c = self.clone();
        for (k, f, _, _) in c.fields() {
            o.insert(k.into(), json!((*f as f64 * 1000.0).round() / 1000.0));
        }
        for (i, k) in MOVES.iter().enumerate() {
            o.insert((*k).into(), json!((self.mv[i] as f64 * 1000.0).round() / 1000.0));
        }
        Value::Object(o)
    }
}

/// numero a caso 0..1 (generatore lineare congruenziale, come i seed delle pagine)
fn rnd(s: &mut u32) -> f32 {
    *s = s.wrapping_mul(1664525).wrapping_add(1013904223);
    (*s >> 8) as f32 / (1u32 << 24) as f32
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// stato di un canale: tempi, fasi accumulate (cambiare un cursore non fa saltare l'immagine),
/// gravita' dei nodi, posizioni degli scatti
pub struct State {
    t: f32,
    w: f32,
    ph_rot: f32,
    ph_drift: f32,
    ph_hue: f32,
    ph_tunnel: f32,
    gy: [f32; 32],
    gv: [f32; 32],
    gt: [f32; 32],
    held: Vec<(f32, f32)>,
    snap_t: f32,
    seed: u32,
    kick_prev: f32,
}

impl Default for State {
    fn default() -> Self {
        let mut s = State { t: 0.0, w: 0.0, ph_rot: 0.0, ph_drift: 0.0, ph_hue: 0.0, ph_tunnel: 0.0, gy: [0.0; 32], gv: [0.0; 32], gt: [0.0; 32], held: Vec::new(), snap_t: 0.0, seed: 0x2545f491, kick_prev: 0.0 };
        for i in 0..32 {
            s.gy[i] = -0.6 + ((i as f32 * 0.37) % 1.0) * 0.5;
            s.gt[i] = 1.0 + i as f32 * 0.45;
        }
        s
    }
}

/// audio di adesso: bassi, medi, alti, colpo (0..1, gia' con l'inviluppo del motore); `on` = il
/// canale ascolta (se no i colpi li danno i tempi della pagina, come con l'audio spento)
#[derive(Clone, Copy, Debug, Default)]
pub struct Ear {
    pub val: [f32; 3],
    pub kick: f32,
    pub on: bool,
}

/// figura del momento (morph tra due figure)
#[derive(Clone, Copy)]
struct Pose {
    a: f32,
    d: f32,
    r: f32,
    p1: f32,
    p2: f32,
}

struct Ctx<'a> {
    o: &'a Cde,
    st: &'a State,
    ear: Ear,
}

impl Ctx<'_> {
    fn pose(&self) -> Pose {
        let (o, t) = (self.o, self.st.t);
        let l = HOLD + MORPH;
        let i = ((t / l).floor() as usize) % FIG.len();
        let q = ((t % l - HOLD) / MORPH).max(0.0);
        let k0 = mix(q, q * q * (3.0 - 2.0 * q), 0.75);
        let (f, g) = (&FIG[i], &FIG[(i + 1) % FIG.len()]);
        let z = (q * 3.0).min(1.0);
        let ks = if z >= 1.0 { 1.0 } else { 1.0 - (-5.0 * z).exp() * (13.0 * z).cos() }; // MOLLA
        let k = mix(k0, ks, o.m("spring"));
        // p1, p2 e D fanno il giro piu' corto, cosi' la figura non salta mai
        let short = |a: f32, b: f32| a + (((b - a).rem_euclid(360.0) + 540.0) % 360.0 - 180.0) * k;
        Pose {
            a: mix(f.a, g.a, k),
            d: short(f.d, g.d),
            p1: short(f.p1, g.p1),
            p2: short(f.p2, g.p2),
            r: (mix(f.r, g.r, k) + f.bump * (PI * k).sin().powi(2)).clamp(0.0, 1.0),
        }
    }

    /// posizione del nodo s nel cerchio di raggio 1
    fn node(&self, v: &Pose, s: usize, n: usize) -> (f32, f32) {
        let (o, w, sf) = (self.o, self.st.w, s as f32);
        let mut q = v.r;
        q = mix(q, 0.5 + 0.48 * (w * 0.9).sin(), o.m("breath")); // RESPIRO
        q = mix(q, 0.5 + 0.48 * (w * 1.1 - sf * TAU / n as f32).sin(), o.m("wave")); // ONDA
        q = mix(q, 1.0 - q, self.ear.val[0] * o.abass * 0.5); // BASSI
        let h = (v.p2 + sf * v.d) * R;
        let (mut fx, mut fy) = (q * h.sin(), -q * h.cos());
        let ob = w * (0.5 + 0.09 * sf) + sf * 1.7;
        fx += o.m("orbit") * 0.45 * ob.sin(); // ORBITE
        fy += o.m("orbit") * 0.4 * (2.0 * ob).sin();
        let burst = o.m("burst");
        if burst != 0.0 {
            // ESPLOSIONE: fuori dritti, poi ricadono
            let p = (w * 0.22 + sf * 0.09) % 1.0;
            let out = if p < 0.3 { (p / 0.3 * PI / 2.0).sin() } else { ((p - 0.3) / 0.7 * PI / 2.0).cos().powi(2) };
            let nn = { let x = fx.hypot(fy); if x == 0.0 { 1.0 } else { x } };
            fx += fx / nn * burst * 2.2 * out;
            fy += fy / nn * burst * 2.2 * out;
        }
        let wa = o.m("wander"); // CORRENTE
        fx += wa * 0.5 * (0.6 * (w * 0.31 + sf * 2.1).sin() + 0.4 * (w * 0.53 + sf * 3.7).sin());
        fy += wa * 0.5 * (0.6 * (w * 0.27 + sf * 1.3).sin() + 0.4 * (w * 0.61 + sf * 4.9).sin());
        fx += o.m("harp") * 0.35 * (w * 0.5 + sf * 1.3).sin(); // ARPA
        fy = mix(fy, self.st.gy[s % 32], o.m("grav")); // GRAVITA'
        (fx, fy)
    }

    /// CORNICE: il bordo passa da cerchio a quadrato e triangolo che ondeggiano
    fn rho(&self, e: f32) -> f32 {
        let w = self.st.w;
        let poly = |e: f32, k: f32| {
            let a = TAU / k;
            let m = ((e % a) + a) % a;
            1.15 * (PI / k).cos() / (m - PI / k).cos()
        };
        mix(1.0, mix(poly(e + PI / 4.0, 4.0), poly(e, 3.0), 0.5 + 0.5 * (w * 0.12).sin()) + 0.07 * (5.0 * e + w * 0.8).sin(), self.o.m("frame"))
    }

    /// dove la retta esce dal bordo (versione Tonda)
    fn hit(&self, ax: f32, ay: f32, dx: f32, dy: f32) -> f32 {
        let l = dx * dx + dy * dy;
        let b = ax * dx + ay * dy;
        let c = ax * ax + ay * ay - 1.0;
        let d = b * b - l * c;
        if self.o.m("frame") == 0.0 {
            return if d > 0.0 { (-b + d.sqrt()) / l } else { 1.0 };
        }
        let f = |t: f32| {
            let (x, y) = (ax + dx * t, ay + dy * t);
            x.hypot(y) - self.rho(x.atan2(-y))
        };
        let tt = 2.6 / l.sqrt();
        let (mut a, mut inside) = (0.0, false);
        for i in 1..=20 {
            let t = tt * i as f32 / 20.0;
            let q = f(t);
            if q < 0.0 {
                inside = true;
            } else if inside {
                let (mut lo, mut hi) = (a, t);
                for _ in 0..10 {
                    let m = (lo + hi) / 2.0;
                    if f(m) < 0.0 { lo = m } else { hi = m }
                }
                return hi;
            }
            a = t;
        }
        1.0
    }
}

/// un colore della palette ("#f00" o "#ff6a00"), 0..1
fn hex(s: &str) -> [f32; 3] {
    let h = s.trim_start_matches('#');
    let v = |a: usize, n: usize| u8::from_str_radix(&h[a..a + n], 16).unwrap_or(255);
    let (r, g, b) = if h.len() == 3 { (v(0, 1) * 17, v(1, 1) * 17, v(2, 1) * 17) } else { (v(0, 2), v(2, 2), v(4, 2)) };
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// un segmento da disegnare, per la GPU: x0 y0 x1 y1 (pixel), meta' spessore, x visibili [cx0, cx1),
/// 0, colore e alfa
pub type Inst = [f32; 12];

/// curva di Bezier quadratica spezzata in segmenti: pochi se si piega poco (`bend` in pixel)
fn quad(out: &mut Vec<[f32; 4]>, p0: (f32, f32), c: (f32, f32), p1: (f32, f32), bend: f32) {
    let n = (bend.abs().sqrt().ceil() as usize).clamp(2, 10);
    let at = |t: f32| ((1.0 - t).powi(2) * p0.0 + 2.0 * t * (1.0 - t) * c.0 + t * t * p1.0, (1.0 - t).powi(2) * p0.1 + 2.0 * t * (1.0 - t) * c.1 + t * t * p1.1);
    let mut a = p0;
    for i in 1..=n {
        let b = at(i as f32 / n as f32);
        out.push([a.0, a.1, b.0, b.1]);
        a = b;
    }
}

/// un passo di tempo: `d` tempo della figura (gia' per la velocita'), `real` tempo vero
fn step(st: &mut State, o: &Cde, ear: Ear, d: f32, real: f32) {
    let auto = !ear.on;
    let hit = ear.on && ear.kick > 0.95 && st.kick_prev < 0.9;
    st.kick_prev = ear.kick;
    let n = ((d / 0.02).ceil() as usize).max(1);
    for _ in 0..n {
        // GRAVITA': cadono, rimbalzano, ripartono
        let h = d / n as f32;
        for s in 0..32 {
            st.gv[s] += 4.0 * h;
            st.gy[s] += st.gv[s] * h;
            if st.gy[s] > 0.93 {
                st.gy[s] = 0.93;
                st.gv[s] *= -0.72;
                if st.gv[s].abs() < 0.3 { st.gv[s] = 0.0 }
            }
            st.gt[s] -= h;
            if auto && st.gt[s] <= 0.0 {
                st.gv[s] = -(2.3 + rnd(&mut st.seed) * 1.1);
                st.gt[s] = 2.5 + rnd(&mut st.seed) * 2.5;
            }
        }
    }
    if hit {
        // con l'audio li lancia la cassa
        for s in 0..32 {
            if st.gy[s] > 0.4 { st.gv[s] = -(2.3 + rnd(&mut st.seed) * 1.1) }
        }
    }
    st.snap_t -= d;
    let snap = o.m("snap");
    let fans = o.fans as usize;
    if snap != 0.0 && (hit || (auto && st.snap_t <= 0.0) || st.held.len() != fans) {
        // SCATTI: nuova posizione fissa a ogni colpo
        st.snap_t = 0.6;
        let c = Ctx { o, st: &*st, ear };
        let v = c.pose();
        let held: Vec<(f32, f32)> = (0..fans).map(|s| { let (x, y) = c.node(&v, s, fans); ((x * 3.0).round() / 3.0, (y * 3.0).round() / 3.0) }).collect();
        st.held = held;
    }
    let rot = o.m("rot");
    st.ph_rot += real * ear.val[1] * o.amid * 1.4 * if rot < 0.0 { -1.0 } else { 1.0 };
    st.ph_hue += real * ear.val[2] * o.ahigh * 6.0;
    st.w += d;
    if o.lock == 0.0 { st.t += d }
    st.ph_rot += d * rot * 0.6;
    st.ph_drift += d * o.m("drift") * 5.0;
    st.ph_hue += d * o.m("hue") * 6.0;
    st.ph_tunnel += d * o.m("tunnel") * 0.35;
}

/// un frame: i segmenti da disegnare, nell'ordine (quelli dopo sopra). `dt` tempo del canale
/// (velocita' e pausa del canale), `real` tempo vero (per l'audio)
pub fn build(st: &mut State, o: &Cde, ear: Ear, dt: f32, real: f32, w: u32, h: u32) -> Vec<Inst> {
    step(st, o, ear, dt * o.speed, real);
    let mut out = Vec::new();
    let c = Ctx { o, st: &*st, ear };
    let v = c.pose();
    let fans = (o.fans as usize).max(2);
    let twin = o.m("twin");
    let (wf, hf) = (w.max(16) as f32, h.max(16) as f32);
    if twin > 0.0 {
        // DOPPIO STRATO: gira al contrario
        figure(&mut out, &c, &v, -st.ph_rot - st.w * 0.12 + PI / fans as f32, twin, wf, hf);
    }
    figure(&mut out, &c, &v, st.ph_rot, 1.0, wf, hf);
    out
}

#[allow(clippy::too_many_arguments)]
fn figure(out: &mut Vec<Inst>, c: &Ctx, v: &Pose, turn: f32, alpha: f32, wf: f32, hf: f32) {
    let k = (c.o.m("tunnel") * 8.0).min(1.0);
    if k < 1.0 {
        layer(out, c, v, turn, 1.0, alpha * (1.0 - k), 0.0, 0.0, wf, hf);
    }
    if k > 0.0 {
        // TUNNEL: tre copie, una dentro l'altra
        let (a, b) = c.node(v, 0, (c.o.fans as usize).max(2));
        let cx = (a * turn.cos() - b * turn.sin()) * 0.5;
        let cy = (a * turn.sin() + b * turn.cos()) * 0.5;
        let p = c.st.ph_tunnel % 1.0;
        for i in (0..=2).rev() {
            let i = i as f32;
            layer(out, c, v, turn, 4f32.powf(i + p - 1.5), alpha * k * (PI * (i + p) / 3.0).sin().max(0.0).powf(1.3), cx, cy, wf, hf);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn layer(out: &mut Vec<Inst>, c: &Ctx, v: &Pose, turn: f32, scale: f32, alpha: f32, cx: f32, cy: f32, wf: f32, hf: f32) {
    if alpha < 0.01 {
        return;
    }
    let (o, st, ear) = (c.o, c.st, c.ear);
    let w = st.w;
    let round = o.round != 0.0;
    let r = wf.min(hf) / 2.0 * o.zoom;
    let (rx, ry) = if round { (r, r) } else { (wf / 2.0 * o.zoom, hf / 2.0 * o.zoom) };
    let n = (o.lines as usize).max(2);
    let fans = (o.fans as usize).max(2);
    let pal = &PAL[(o.pal as usize).min(PAL.len() - 1)];
    let nc = pal.len();
    let mut paths: Vec<Vec<[f32; 4]>> = vec![Vec::new(); nc + 1];
    let mut pp: Vec<Vec<[f32; 4]>> = vec![Vec::new(); nc + 1];
    let pad = 4.0;
    let (ct, stt) = (turn.cos(), turn.sin());
    let deep = o.m("deep");
    let pitch = deep * 0.7 * (w * 0.3).sin();
    let (cp, sp) = (pitch.cos(), pitch.sin());
    let stretch = o.m("stretch");
    let sxs = 1.0 + 0.45 * stretch * (w * 0.6).sin();
    let sys = 1.0 / sxs;
    let hs = 0.25 * (w * 0.35).sin();
    let pulse = o.m("pulse");
    let pul = pulse * if ear.on { 0.3 + 0.7 * ear.kick } else { 1.0 };
    let vis = 1.0 - o.m("weave") * (0.97 * (0.5 - 0.5 * (w * 0.45).cos())); // TESSITURA
    let (snap, fan, harp, frame, pluck) = (o.m("snap"), o.m("fan"), o.m("harp"), o.m("frame"), o.m("pluck"));
    for s in 0..fans {
        let sf = s as f32;
        let (mut fx, mut fy) = c.node(v, s, fans);
        if snap != 0.0 {
            if let Some(&(hx, hy)) = st.held.get(s) {
                fx = mix(fx, hx, snap);
                fy = mix(fy, hy, snap);
            }
        }
        let open = mix(1.0, 0.06 + 0.94 * (0.5 + 0.5 * (w * 0.8 + sf * 0.5).cos()), fan); // VENTAGLIO
        let yaw = deep * (sf * PI / fans as f32 + w * 0.35);
        let (cy3, sy3) = (yaw.cos(), yaw.sin());
        // cerchio -> (3D) -> rotazione -> schermo
        let pt = |mut x: f32, mut y: f32| -> (f32, f32) {
            if deep != 0.0 {
                let mut z = x * sy3;
                x *= cy3;
                let y2 = y * cp - z * sp;
                z = y * sp + z * cp;
                let f = 2.6 / (2.6 + z);
                x *= f;
                y = y2 * f;
            }
            let a = (x * ct - y * stt) * sxs;
            let b = (x * stt + y * ct) * sys;
            (wf / 2.0 + rx * (cx + (a - cx) * scale), hf / 2.0 + ry * (cy + (b - cy) * scale))
        };
        let beat = (w + sf * 0.37) % 2.4;
        let auto = ear.on && o.akick > 0.0; // con l'audio il colpo lo da' la cassa
        let amp = wf.min(hf) * if auto { o.akick * 0.2 * ear.kick } else { pluck * 0.16 * (-1.9 * beat).exp() * (beat * 12.0).min(1.0) };
        for j in 0..n {
            let jf = j as f32;
            let u = (jf + (st.ph_drift + 0.5) % 1.0) / n as f32 * 2.0 - 1.0; // DERIVA
            let e = (v.p1 + sf * v.a + u * open * v.a / 2.0) * R;
            let (mut ax, mut ay) = (e.sin(), -e.cos());
            if frame != 0.0 {
                let k = c.rho(e);
                ax *= k;
                ay *= k;
            }
            let hy = -(e.cos() * 5.0).tanh(); // ARPA: partenza sul bordo alto o basso
            if harp != 0.0 {
                ax = mix(ax, e.sin() * 1.15 + hs, harp);
                ay = mix(ay, hy, harp);
            }
            let (dx, dy) = (fx - ax, fy - ay);
            if dx * dx + dy * dy < 1e-9 {
                continue;
            }
            let mut m = 1.0;
            if round {
                m = c.hit(ax, ay, dx, dy);
                if harp != 0.0 && dy.abs() > 1e-4 {
                    let th = (-(if hy == 0.0 { 1.0 } else { hy.signum() }) - ay) / dy;
                    if th > 0.0 { m = mix(m, th, harp) }
                }
            }
            let (mut x1, mut y1) = pt(ax, ay);
            let (mut x2, mut y2) = pt(ax + dx * m, ay + dy * m);
            let (vx, vy) = (x2 - x1, y2 - y1);
            if vx.hypot(vy) < 1e-3 {
                continue;
            }
            if !round {
                // prolunga fino ai bordi dello schermo
                let (mut a, mut b) = (-1e9f32, 1e9f32);
                for (p, d, mm) in [(x1, vx, wf), (y1, vy, hf)] {
                    if d.abs() < 1e-6 {
                        if p < -pad || p > mm + pad { b = -1e10 }
                        continue;
                    }
                    let (g, h) = ((-pad - p) / d, (mm + pad - p) / d);
                    a = a.max(g.min(h));
                    b = b.min(g.max(h));
                }
                if a >= b {
                    continue;
                }
                x2 = x1 + vx * b;
                y2 = y1 + vy * b;
                x1 += vx * a;
                y1 += vy * a;
            }
            let part = (vis * (n as f32 + 1.0) - jf).clamp(0.0, 1.0);
            if part == 0.0 {
                continue;
            }
            let ncf = nc as f32;
            let mut col = u.abs() * ncf + st.ph_hue; // SCORRIMENTO COLORE
            if o.pal != 0.0 {
                col %= 2.0 * ncf;
                if col >= ncf { col = 2.0 * ncf - col }
            }
            // il bianco resta sulla stessa linea
            let id = ((j as i64 - (st.ph_drift + 0.5).floor() as i64).rem_euclid(997)) as f32 * 0.618034 + sf * 0.37;
            let pi = if id % 1.0 < o.white { nc } else { ((col % if o.pal != 0.0 { 2.0 * ncf } else { ncf }).floor() as usize).min(nc - 1) };
            let bend = if amp > 0.3 { amp * (w * 26.0 + jf * 0.35).sin() * 2.0 } else { 0.0 };
            let l2 = { let x = (x2 - x1).hypot(y2 - y1); if x == 0.0 { 1.0 } else { x } };
            let mx = (x1 + x2) / 2.0 - (y2 - y1) / l2 * bend;
            let my = (y1 + y2) / 2.0 + (x2 - x1) / l2 * bend;
            if pul > 0.0 {
                // IMPULSI: tratti di luce che corrono sul filo
                let h2 = (id * 7.13) % 1.0;
                if h2 < pul {
                    let a = (w * 0.45 * (0.6 + h2 * 0.8) + h2 * 5.0) % 1.0;
                    let b = a + 0.05 + 0.04 * h2;
                    if b <= part {
                        let q = |t: f32| ((1.0 - t).powi(2) * x1 + 2.0 * t * (1.0 - t) * mx + t * t * x2, (1.0 - t).powi(2) * y1 + 2.0 * t * (1.0 - t) * my + t * t * y2);
                        let (p0, p1, p2) = (q(a), q((a + b) / 2.0), q(b));
                        pp[pi].push([p0.0, p0.1, p1.0, p1.1]);
                        pp[pi].push([p1.0, p1.1, p2.0, p2.1]);
                    }
                }
            }
            if bend != 0.0 {
                // CORDA PIZZICATA
                let (ox, oy) = (mix(x1, mx, part), mix(y1, my, part));
                quad(&mut paths[pi], (x1, y1), (ox, oy), (mix(ox, mix(mx, x2, part), part), mix(oy, mix(my, y2, part), part)), bend);
            } else {
                paths[pi].push([x1, y1, mix(x1, x2, part), mix(y1, y2, part)]);
            }
        }
    }
    let lw = (r * 0.0065 * o.width * (1.0 + ear.val[2] * o.ahigh * 0.9)).max(0.6);
    let colors: Vec<[f32; 3]> = (0..=nc).map(|k| if k < nc { hex(pal[k]) } else { [1.0; 3] }).collect();
    // rosso sotto, magenta e bianco sopra; `flip` = specchio, solo le x [cx0, cx1)
    let mut ink = |f: f32, flip: bool, cx0: f32, cx1: f32| {
        let mut put = |s: &[f32; 4], hw: f32, k: usize, a: f32| {
            let s = if flip { [wf - s[0], s[1], wf - s[2], s[3]] } else { *s };
            let c = colors[k];
            out.push([s[0], s[1], s[2], s[3], hw, cx0, cx1, 0.0, c[0], c[1], c[2], a]);
        };
        let a = (alpha * f * (1.0 - 0.55 * pulse)).clamp(0.0, 1.0);
        for (k, segs) in paths.iter().enumerate() {
            for s in segs {
                put(s, lw / 2.0, k, a);
            }
        }
        if pulse != 0.0 {
            let a = (alpha * f).clamp(0.0, 1.0);
            for (k, segs) in pp.iter().enumerate() {
                for s in segs {
                    put(s, lw * 1.3, k, a);
                }
            }
        }
    };
    let mirror = o.m("mirror");
    if mirror == 0.0 {
        ink(1.0, false, -1e9, 1e9);
        return;
    }
    // SPECCHIO: la meta' sinistra riflette la destra
    let w2 = wf / 2.0;
    ink(1.0, false, w2, 1e9);
    if mirror < 1.0 {
        ink(1.0 - mirror, false, -1e9, w2);
    }
    ink(mirror, true, -1e9, w2);
}

// ---- GPU -------------------------------------------------------------------------------------------

/// un quadrilatero per segmento (istanze in ordine: la fusione rispetta l'ordine), antialias dalla
/// distanza dal segmento, estremi tagliati dritti come il canvas
const SHADER: &str = r#"
struct U { res: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
struct VIn { @location(0) p: vec4<f32>, @location(1) k: vec4<f32>, @location(2) col: vec4<f32> };
struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) px: vec2<f32>,
    @location(1) @interpolate(flat) p: vec4<f32>,
    @location(2) @interpolate(flat) k: vec4<f32>,
    @location(3) @interpolate(flat) col: vec4<f32>,
};
@vertex fn vs(@builtin(vertex_index) vi: u32, i: VIn) -> VOut {
    let a = i.p.xy;
    let b = i.p.zw;
    let d = b - a;
    let len = length(d);
    let dir = select(vec2<f32>(1.0, 0.0), d / max(len, 1e-4), len > 1e-4);
    let n = vec2<f32>(-dir.y, dir.x);
    let r = i.k.x + 1.0;
    let s = f32(vi & 1u);
    let side = f32(vi >> 1u) * 2.0 - 1.0;
    let px = mix(a - dir * r, b + dir * r, s) + n * r * side;
    var o: VOut;
    o.pos = vec4<f32>(px.x / u.res.x * 2.0 - 1.0, 1.0 - px.y / u.res.y * 2.0, 0.0, 1.0);
    o.px = px;
    o.p = i.p;
    o.k = i.k;
    o.col = i.col;
    return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> {
    if (v.px.x < v.k.y || v.px.x >= v.k.z) { discard; }
    let a = v.p.xy;
    let d = v.p.zw - a;
    let len = max(length(d), 1e-4);
    let dir = d / len;
    let r = v.px - a;
    let dist = abs(dot(r, vec2<f32>(-dir.y, dir.x)));
    let t = dot(r, dir);
    let cov = clamp(v.k.x + 0.5 - dist, 0.0, 1.0) * clamp(t + 0.5, 0.0, 1.0) * clamp(len - t + 0.5, 0.0, 1.0);
    return vec4<f32>(v.col.rgb, v.col.a * cov);
}
"#;

struct GCh {
    st: State,
    res: (u32, u32),
    tex: wgpu::Texture,
    view: wgpu::TextureView,
    ubuf: wgpu::Buffer,
    bg: wgpu::BindGroup,
    vbuf: wgpu::Buffer,
    vcap: usize,
    last_t: f32,
    last: Instant,
}

pub struct Gpu {
    fmt: wgpu::TextureFormat,
    bgl: wgpu::BindGroupLayout,
    pipe: wgpu::RenderPipeline,
    chans: std::collections::HashMap<usize, GCh>,
}

fn vbuf(device: &wgpu::Device, n: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some("corde"), size: (n * 48) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}

impl Gpu {
    pub fn new(device: &wgpu::Device, fmt: wgpu::TextureFormat) -> Self {
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("corde"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("corde"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("corde"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &m,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &m,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Gpu { fmt, bgl, pipe, chans: std::collections::HashMap::new() }
    }

    /// disegna il frame del canale `ch` nella sua texture; `t` tempo del canale
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, ch: usize, o: &Cde, ear: Ear, t: f32, res: (u32, u32)) {
        let (w, h) = (res.0.max(16), res.1.max(16));
        let fresh = self.chans.get(&ch).is_none_or(|c| c.res != (w, h));
        if fresh {
            let st = self.chans.remove(&ch).map(|c| c.st).unwrap_or_default();
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("corde"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.fmt,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&Default::default());
            let ubuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("corde"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }] });
            self.chans.insert(ch, GCh { st, res: (w, h), tex, view, ubuf, bg, vbuf: vbuf(device, 1024), vcap: 1024, last_t: t, last: Instant::now() });
        }
        let c = self.chans.get_mut(&ch).unwrap();
        let now = Instant::now();
        let real = now.duration_since(c.last).as_secs_f32().min(0.1);
        let dt = (t - c.last_t).clamp(0.0, 0.1);
        c.last = now;
        c.last_t = t;
        let inst = build(&mut c.st, o, ear, dt, real, w, h);
        if inst.len() > c.vcap {
            c.vcap = inst.len().next_power_of_two();
            c.vbuf = vbuf(device, c.vcap);
        }
        queue.write_buffer(&c.ubuf, 0, bytemuck::cast_slice(&[w as f32, h as f32, 0.0, 0.0]));
        if !inst.is_empty() {
            queue.write_buffer(&c.vbuf, 0, bytemuck::cast_slice(&inst));
        }
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("corde"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &c.view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        if !inst.is_empty() {
            rp.set_pipeline(&self.pipe);
            rp.set_bind_group(0, &c.bg, &[]);
            rp.set_vertex_buffer(0, c.vbuf.slice(..(inst.len() * 48) as u64));
            rp.draw(0..4, 0..inst.len() as u32);
        }
        let _ = &c.tex;
    }

    /// texture di uscita di un canale gia' disegnato in questo frame
    pub fn out(&self, ch: usize) -> Option<&wgpu::TextureView> {
        self.chans.get(&ch).map(|c| &c.view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(st: &mut State, o: &Cde, ear: Ear) -> Vec<Inst> {
        build(st, o, ear, 0.05, 0.05, 1920, 1080)
    }

    #[test]
    fn le_corde_ci_sono() {
        let mut st = State::default();
        let o = Cde::default();
        let v = frame(&mut st, &o, Ear::default());
        // 6 ventagli x 36 linee, a tutto schermo
        assert!(v.len() > 150 && v.len() <= 216, "{}", v.len());
        assert!(v.iter().all(|s| s[4] > 0.3 && s[11] > 0.0 && s.iter().all(|x| x.is_finite())));
    }

    #[test]
    fn parametri_e_combinazioni() {
        let mut o = Cde::default();
        assert_eq!(o.m("wave"), 0.5);
        o.apply(&json!({ "mix": "live", "lines": 37, "fans": 99, "rot": -3, "round": true, "pal": "3" }));
        assert_eq!(o.m("wave"), 0.0);
        assert_eq!(o.m("breath"), 0.6);
        assert_eq!(o.lines, 38.0);
        assert_eq!(o.fans, 24.0);
        assert_eq!(o.m("rot"), -1.0);
        assert_eq!((o.round, o.pal), (1.0, 3.0));
        let j = o.json();
        assert_eq!(j["breath"], json!(0.6));
        let mut b = Cde::default();
        b.apply(&j);
        assert_eq!(b, o);
        o.apply(&json!({ "mix": "caso" }));
        assert_eq!(o.mv.iter().filter(|x| **x != 0.0).count(), 4);
    }

    #[test]
    fn tutti_i_movimenti_insieme() {
        // ogni movimento a meta', tonda e piena, con e senza audio: numeri finiti, qualcosa da disegnare
        let mut o = Cde::default();
        for (i, k) in MOVES.iter().enumerate() {
            o.mv[i] = if *k == "tunnel" { 0.3 } else { 0.5 };
        }
        for round in [0.0, 1.0] {
            o.round = round;
            for on in [false, true] {
                let mut st = State::default();
                let ear = Ear { val: [0.8, 0.5, 0.6], kick: 1.0, on };
                for _ in 0..5 {
                    let v = frame(&mut st, &o, ear);
                    assert!(v.len() > 100, "round {round} audio {on}: {}", v.len());
                    assert!(v.iter().all(|s| s.iter().all(|x| x.is_finite())), "round {round} audio {on}");
                }
            }
        }
    }

    #[test]
    fn specchio_taglia_a_meta() {
        let mut o = Cde::default();
        o.mv[mi("mirror")] = 1.0;
        let v = frame(&mut State::default(), &o, Ear::default());
        assert!(v.iter().all(|s| (s[5] < 0.0 && s[6] == 960.0) || (s[5] == 960.0 && s[6] > 1e8)));
    }

    #[test]
    fn la_figura_cambia_nel_tempo() {
        let o = Cde::default();
        let mut st = State::default();
        let a = Ctx { o: &o, st: &st, ear: Ear::default() }.pose();
        st.t = 13.0;
        let b = Ctx { o: &o, st: &st, ear: Ear::default() }.pose();
        assert!((a.r - b.r).abs() > 0.01 || (a.p1 - b.p1).abs() > 1.0);
    }

    #[test]
    fn shader_valido() {
        let m = naga::front::wgsl::parse_str(SHADER).unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap();
    }

    /// tempo della geometria (cargo test --release corde_tempi -- --ignored --nocapture)
    #[test]
    #[ignore]
    fn corde_tempi() {
        let mut c = Cde::default();
        let mut cases: Vec<(&str, Cde)> = vec![("base", c)];
        c.lines = 90.0;
        c.fans = 24.0;
        cases.push(("90 linee x 24 ventagli", c));
        c.mv[mi("twin")] = 1.0;
        c.mv[mi("tunnel")] = 0.5;
        c.mv[mi("pulse")] = 0.6;
        c.mv[mi("pluck")] = 0.7;
        cases.push(("+ doppio, tunnel, impulsi, pizzico", c));
        let mut l = Cde::default();
        l.set_mix("libero", &mut 1);
        l.round = 1.0;
        cases.push(("libero, tonda (cornice)", l));
        for (name, o) in cases {
            let mut st = State::default();
            let t0 = Instant::now();
            let mut n = 0;
            for _ in 0..20 {
                n = frame(&mut st, &o, Ear::default()).len();
            }
            println!("{name}: {:.2} ms, {n} segmenti", t0.elapsed().as_secs_f64() * 1000.0 / 20.0);
        }
    }
}
