//! Griglia VJ (28/12/2026): il pannello "Clip VJ" della Regia web v56 nelle due app. Qui c'e' il ponte: le
//! regole (lanci a tempo, autopiloti, Mix, visibilita') stanno in gaia_link::vj, che dice cosa fare; questo
//! modulo lo fa fare al motore, tiene aggiornato il pannello (ui/vj.slint) e la griglia nel set (`vj`).
//!
//! Le azioni degli automatismi non sono modifiche del set: vanno al motore con send_quiet, e con la griglia
//! accesa l'annulla non tocca i canali (non deve riportare in onda una clip di prima).

use crate::{AppWindow, Mix, Vj as VjUi, VjCell, VjChip, VjRow, bins, common, engine, layout, mixer, mixer_ui, undo};
use gaia_link::vj::{self, Atto, Canale, Vj};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

/// chi sceglie una sorgente per una cella usa la scelta dei canali, con un numero di canale da qui in su
pub const PICK: i32 = 1000;
/// colonne per pagina, come i pad dell'APC
pub const PAG: usize = 8;
const LAYER: usize = 10;

struct St {
    v: Vj,
    t0: Instant,
    kick: Option<u64>,
    giri: u64,
    /// ultima visibilita' e glitch mandati: si ripetono ogni secondo (motore riavviato, glitch che scade)
    vis: Vec<f64>,
    gli: f64,
    mandato: f64,
    /// cambiata: va scritta su disco (vj.json), per ritrovarla se si riapre senza aver salvato il set
    sporca: bool,
    scritta: f64,
    righe: Rc<VecModel<VjRow>>,
    celle: Vec<Rc<VecModel<VjCell>>>,
    compo: Rc<VecModel<VjChip>>,
    pre: Rc<VecModel<VjChip>>,
    /// nome della palette comune in uso
    pal_n: String,
    /// da quando l'immagine del layer e' tutta della clip nuova (dissolvenza finita)
    pulito: HashMap<usize, f64>,
    /// miniature gia' lette, per impronta
    minia: HashMap<u64, Option<slint::Image>>,
}
thread_local! {
    static ST: RefCell<St> = RefCell::new(St { v: Vj::default(), t0: Instant::now(), kick: None, giri: 0, vis: vec![], gli: 0.0, mandato: 0.0, sporca: false, scritta: 0.0, righe: Rc::new(VecModel::default()), celle: vec![],
        compo: Rc::new(VecModel::default()), pre: Rc::new(VecModel::default()), pal_n: String::new(), pulito: HashMap::new(), minia: HashMap::new() });
}
fn st<R>(f: impl FnOnce(&mut St) -> R) -> R { ST.with(|s| f(&mut s.borrow_mut())) }
fn ora(s: &St) -> f64 { s.t0.elapsed().as_secs_f64() * 1000.0 + 1000.0 }
/// la griglia e l'ora
fn vj<R>(f: impl FnOnce(&mut Vj, f64) -> R) -> R { st(|s| { let t = ora(s); f(&mut s.v, t) }) }

/// il tempo della griglia (Tap o kick)
pub fn bpm() -> f64 { st(|s| s.v.bpm) }
pub fn accesa() -> bool { st(|s| s.v.on) }

// ---------- set ----------

/// file fuori dalla libreria: nel set la cella ha il nome (come nella pagina) e accanto il percorso
fn per_set(mut o: Value) -> Value {
    for (_, q) in o["cells"].as_object_mut().into_iter().flatten() {
        let Some(p) = q["src"].as_str().and_then(|s| s.strip_prefix("m:")).filter(|p| p.contains(['/', '\\'])).map(String::from) else { if let Some(m) = q.as_object_mut() { m.remove("file"); } continue };
        q["src"] = json!(format!("m:{}", p.rsplit(['/', '\\']).next().unwrap_or(&p)));
        q["file"] = json!(p);
    }
    o
}
fn dal_set(v: &Value, trova: impl Fn(&str) -> Option<String>) -> Value {
    let mut o = v.clone();
    for (_, q) in o.get_mut("cells").and_then(Value::as_object_mut).into_iter().flatten() {
        let Some(n) = q["src"].as_str().and_then(|s| s.strip_prefix("m:")).map(String::from) else { continue };
        if let Some(p) = q["file"].as_str().map(String::from).or_else(|| trova(&n)) { q["src"] = json!(format!("m:{p}")); }
    }
    o
}
/// `vj` del set; Null = mai usata
pub fn to_value() -> Value {
    st(|s| if s.v.on || !s.v.celle.is_empty() { per_set(s.v.json()) } else { Value::Null })
}
pub fn from_set(v: &Value) {
    let n = Vj::da(&dal_set(v, bins::find_by_name));
    st(|s| { s.v = n; s.vis.clear(); s.gli = 0.0; s.sporca = true; });
    engine::send_quiet(json!({ "cmd": "vj" }));
}
/// quello che l'annulla ricorda della griglia: le celle e gli autopiloti, non cosa e' in onda
pub fn per_undo(v: &Value) -> Value {
    if !v.is_object() { return Value::Null; }
    let mut o = json!({ "on": v["on"], "cols": v["cols"], "cells": v["cells"], "ap": v["ap"], "comps": v["comps"], "cpres": v["cpres"] });
    // le miniature pesano e si rifanno da sole
    for (_, q) in o["cells"].as_object_mut().into_iter().flatten() { if let Some(q) = q.as_object_mut() { q.remove("th"); } }
    o
}
pub fn restore(v: &Value) {
    let mut n = Vj::da(&dal_set(v, bins::find_by_name));
    st(|s| {
        for (k, q) in &mut n.celle {
            if let Some(th) = s.v.celle.get(k).filter(|o| o.src == q.src).and_then(|o| o.altro.get("th")) { q.altro.insert("th".into(), th.clone()); }
        }
        (s.v.celle, s.v.auto, s.v.cols, s.v.compo, s.v.pre) = (n.celle, n.auto, n.cols, n.compo, n.pre);
        let Vj { live, celle, .. } = &mut s.v;
        live.retain(|l, c| celle.contains_key(&(*l, *c)));
        s.sporca = true;
    });
}

// ---------- motore ----------

/// stato del motore: i colpi della musica, con l'ora in cui sono arrivati
pub fn adopt(v: &Value) {
    // quello che e' in onda resta fluido: motore in affanno = meno layer dal Mix
    if let (Some(f), Some(r), true) = (v["out"]["fps"].as_f64(), v["out"]["refresh"].as_f64(), v["out"]["windows"].as_array().is_some_and(|w| !w.is_empty())) { vj(|v, t| v.sforzo(f, r.min(60.0), t)); }
    let a = &v["audio_in"];
    let Some(k) = a["kick"].as_u64() else { return };
    let ms = a["kick_ms"].as_f64().unwrap_or(0.0);
    st(|s| {
        let t = ora(s);
        if s.kick.is_some_and(|p| k > p) && ms < 1000.0 { s.v.kick(t - ms); }
        s.kick = Some(k);
    });
}

fn manda(m: Option<Value>) { if let Some(m) = m { engine::send_quiet(m); } }
fn con_dis(m: Option<Value>, dis: f64) -> Option<Value> { m.map(|mut m| { if dis > 0.0 { m["dis"] = json!(dis); } m }) }

/// il comando per caricare una clip: i generatori con il loro aspetto, i file da capo e in loop
fn carica(m: &mut mixer::Mixer, l: usize, src: &str, par: &Value, dis: f64) -> Option<Value> {
    let mut msg = m.set_ch(l, "src", json!(src))?;
    if src.starts_with("m:") {
        if let Some(c) = m.chans.get_mut(l) { c.looping = true; }
        msg = json!({ "cmd": "ch.load", "ch": l, "src": src, "loop": true, "start": 0 });
    } else if par.is_object() || m.pal_tema.is_some() && vj::tessuto(src) && src != "tessuto" {
        let par = if par.is_object() { par } else { &json!({}) };
        for (k, x) in m.vj_aspetto(l, par.clone())?.as_object()? { msg[k] = x.clone(); }
    }
    con_dis(Some(msg), dis)
}

fn fai(ui: &AppWindow, a: Atto) {
    let mix = |f: &mut dyn FnMut(&mut mixer::Mixer) -> Option<Value>| mixer_ui::with(|m| f(m));
    match a {
        Atto::Carica { l, src, par, dis } => {
            manda(mix(&mut |m| carica(m, l, &src, &par, dis)));
            st(|s| { let t = ora(s); s.pulito.insert(l, t + dis * 1000.0 + 1500.0); });
            bins::note_src(l, &src);
            mixer_ui::forget_thumb(l);
        }
        Atto::Svuota { l } => { manda(mix(&mut |m| m.set_ch(l, "src", json!("")))); mixer_ui::forget_thumb(l); }
        Atto::Caso { l, tutto, dis } => manda(con_dis(mix(&mut |m| m.vj_caso(l, tutto)), dis)),
        Atto::Aspetto { l, par, dis } => manda(con_dis(mix(&mut |m| m.vj_aspetto(l, par.clone())), dis)),
        Atto::Fusione { l, blend } => manda(mix(&mut |m| m.set_ch(l, "blend", json!(blend)))),
        // solo se cambia: arriva a ogni lancio
        Atto::Bus { l, bus } => manda(mix(&mut |m| if m.chans.get(l)?.bus == bus { None } else { m.set_ch(l, "bus", json!(bus)) })),
        Atto::Fader { l, v } => manda(mix(&mut |m| m.set_fader(l, v))),
        Atto::Visibili(v) => { engine::send_quiet(json!({ "cmd": "vj", "vis": v, "on": accesa() })); st(|s| s.vis = v); }
        Atto::Glitch(g) => { engine::send_quiet(json!({ "cmd": "vj", "gli": g })); st(|s| s.gli = g); }
        Atto::Caleido(k) => manda(mix(&mut |m| {
            let mut o = json!({ "cmd": "prog" });
            for (n, x) in KAL.iter().zip(k) {
                let i = mixer::PROG.iter().position(|p| p.0 == *n)?;
                if (m.prog[i] - x).abs() > 0.0005 { m.set_prog(i, x)?; o[*n] = json!(m.prog[i]); }
            }
            (o.as_object()?.len() > 1).then_some(o)
        })),
        Atto::Palette { auto } => palette(ui, auto),
        Atto::Dico(t) => common::info(ui, t),
    }
}

/// il modo della palette nei casuali va al mixer; "una per tutti" vale solo a griglia accesa. Il tema che manca
/// (Regia riaperta, set caricato) si sceglie senza ridipingere: quel che e' in onda non cambia da solo
fn pal_modo() {
    let (m, tut, k, prima) = st(|s| (s.v.pal_m.clone(), s.v.on && s.v.pal_m == "tut", s.v.pal_k.clone(), s.pal_n.clone()));
    let manca = mixer_ui::with(|x| {
        if x.pal_modo != m { x.pal_modo = m; }
        if !tut { x.pal_tema = None; }
        tut && (x.pal_tema.is_none() || !k.is_empty() && k != prima)
    });
    if manca {
        let (t, n) = crate::tinte::comune(&k, &prima);
        mixer_ui::with(|x| x.pal_tema = Some(t));
        st(|s| s.pal_n = n);
    }
}
/// palette nuova a tutti i Tessuti: la stessa, o ognuno la sua
fn palette(ui: &AppWindow, auto: bool) {
    let tut = st(|s| (s.v.on && s.v.pal_m == "tut").then(|| (s.v.pal_k.clone(), s.pal_n.clone())));
    if let Some((k, prima)) = tut {
        let (t, n) = crate::tinte::comune(&k, &prima);
        mixer_ui::with(|m| m.pal_tema = Some(t));
        st(|s| s.pal_n = n);
    }
    let fermi: Vec<usize> = if auto { vj(|v, t| v.tieni.iter().filter(|x| *x.1 > t).map(|x| *x.0).collect()) } else { Vec::new() };
    let msg = mixer_ui::with(|m| (0..m.chans.len()).filter(|l| !fermi.contains(l)).filter_map(|l| m.pal_cambia(l)).collect::<Vec<_>>());
    let n = msg.len();
    for x in msg { manda(Some(x)); }
    if !auto { common::info(ui, if n == 0 { "Nessun Tessuto sui layer".into() } else { match st(|s| s.pal_n.clone()) { p if st(|s| s.v.pal_m == "tut") => format!("Palette: {p}"), _ => format!("Nuova palette su {n} Tessuti") } }); }
}

const KAL: [&str; 4] = ["kal", "kseg", "krot", "kzoom"];

/// 30 volte al secondo (main.rs)
pub fn tick(ui: &AppWindow) {
    if !ui.get_connected() || ui.get_locked() { return; }
    // la Regia web aperta nella Plancia comanda lei il mixer
    let (web, livello, canali, aspetti, kal) = mixer_ui::with(|m| {
        let giro = st(|s| { s.giri += 1; s.giri % 8 == 0 && s.v.on });
        (m.web, m.aud_env[3], m.chans.iter().map(|c| Canale { src: c.src.clone(), fader: c.fader, blend: c.blend.clone() }).collect::<Vec<_>>(),
         giro.then(|| (0..m.chans.len()).filter(|l| vj::tessuto(&m.chans[*l].src)).filter_map(|l| Some((l, m.vj_look(l)?))).collect()),
         KAL.map(|k| mixer::PROG.iter().position(|p| p.0 == k).map_or(0.0, |i| m.prog[i])))
    });
    if web { return; }
    pal_modo();
    let atti = vj(|v, t| {
        if let Some(a) = aspetti { v.aspetti = a; }
        v.vedi(canali, t);
        v.caleido(kal);
        v.giro(t, livello)
    });
    let fatto = atti.iter().any(|a| !matches!(a, Atto::Visibili(_) | Atto::Glitch(_) | Atto::Dico(_)));
    for a in atti { fai(ui, a); }
    if fatto { mixer_ui::refresh(ui); }
    // di nuovo ogni secondo: un motore ripartito, o il glitch che se no si spegne da solo
    let ripeti = st(|s| {
        let t = ora(s);
        if !s.v.on || t - s.mandato < 1000.0 { return None; }
        s.mandato = t;
        let mut m = json!({ "cmd": "vj", "gli": s.gli, "on": true });
        if !s.vis.is_empty() { m["vis"] = json!(s.vis); }
        Some(m)
    });
    manda(ripeti);
    // la scelta dei colori sta anche nel pannello del Tessuto
    ui.global::<VjUi>().set_pal_m(st(|s| indice(&vj::PAL_MODI, &s.v.pal_m)));
    if layout::shown("vj") { refresh(ui); }
    // su disco quando le modifiche si calmano: al piu' una volta ogni due secondi
    let scrivi = st(|s| { let t = ora(s); let si = s.sporca && t - s.scritta > 2000.0; if si { s.sporca = false; s.scritta = t; } si });
    if scrivi { salva(); }
}
pub fn salva() { let _ = std::fs::write(file(), to_value().to_string()); }

// ---------- miniature ----------

/// il layer ha in onda una cella senza miniatura, e si vede gia' solo lei
fn da_fare(s: &St, l: usize) -> Option<(usize, usize)> {
    let k = (l, *s.v.live.get(&l)?);
    let q = s.v.celle.get(&k)?;
    (s.v.on && !q.altro.contains_key("th") && s.v.ch.get(l)?.src == q.src && ora(s) > s.pulito.get(&l).copied().unwrap_or(0.0)).then_some(k)
}
/// anteprime da chiedere al motore: solo i layer con la miniatura da fare
pub fn anteprime(want: &mut serde_json::Map<String, Value>) {
    st(|s| for l in 0..s.v.ch.len() { if da_fare(s, l).is_some() { want.entry(format!("c{l}")).or_insert(json!([2, 160])); } });
}
/// anteprima di un canale arrivata: e' gia' un JPEG piccolo, si tiene cosi'
pub fn anteprima(key: &str, jpg: &[u8], rgba: &[u8]) {
    let Some(l) = key.strip_prefix('c').and_then(|n| n.parse::<usize>().ok()) else { return };
    st(|s| {
        let Some(k) = da_fare(s, l) else { return };
        // ancora nera (un generatore che nasce, un video che comincia dal nero): si riprova, per dieci secondi
        let n = rgba.len() / 4;
        let luce: u64 = rgba.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2]) as u64).sum();
        if jpg.len() > 40_000 || luce < n as u64 * 4 && ora(s) < s.pulito.get(&l).copied().unwrap_or(0.0) + 10_000.0 { return; }
        if let Some(q) = s.v.celle.get_mut(&k) { q.altro.insert("th".into(), json!(format!("data:image/jpeg;base64,{}", gaia_link::link::in_b64(jpg)))); }
        s.sporca = true;
    });
}
/// l'immagine di una miniatura del set (JPEG in base64)
fn leggi_minia(th: &str) -> Option<slint::Image> {
    let r = gaia_link::link::jpeg_rgba(&gaia_link::link::b64(th.split_once("base64,")?.1)?)?;
    Some(common::img(r.2, r.0 as usize, r.1 as usize))
}
fn impronta(th: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let b = th.as_bytes();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (b.len(), &b[b.len() / 2..(b.len() / 2 + 64).min(b.len())], &b[b.len().saturating_sub(64)..]).hash(&mut h);
    h.finish()
}

// ---------- pannello ----------

fn indice(l: &[(&str, &str)], k: &str) -> i32 { l.iter().position(|x| x.0 == k).unwrap_or(0) as i32 }

fn cella(v: &Vj, mini: &mut HashMap<u64, Option<slint::Image>>, l: usize, c: usize) -> VjCell {
    let Some(q) = v.cella(l, c) else { return VjCell { c: c as i32, e: -1, sel: v.sel == Some((l, c)), ..Default::default() } };
    let th = q.altro.get("th").and_then(Value::as_str).and_then(|t| mini.entry(impronta(t)).or_insert_with(|| leggi_minia(t)).clone());
    VjCell {
        c: c as i32,
        mini: th.is_some(),
        th: th.unwrap_or_default(),
        nome: if q.name.is_empty() { vj::nome(&q.src) } else { q.name.clone() }.into(),
        k: match vj::specie(&q.src) { 'v' => 2, 'c' => 3, _ => 1 },
        off: q.off,
        e: q.e.map_or(-1, |e| e as i32),
        live: v.live.get(&l) == Some(&c),
        coda: v.coda.get(&l).is_some_and(|x| x.0 == c),
        sel: v.sel == Some((l, c)),
        asp: q.par.is_object(),
    }
}

pub fn refresh(ui: &AppWindow) {
    let g = ui.global::<VjUi>();
    let blend: Vec<i32> = mixer_ui::with(|m| m.chans.iter().map(|c| mixer::index_of(&mixer::BLENDS, &c.blend) as i32).collect());
    let audio = mixer_ui::with(|m| m.aud_src != "off");
    let tes: Vec<bool> = mixer_ui::with(|m| m.chans.iter().map(|c| crate::pagina::di(&c.src).is_some()).collect());
    let tema = mixer_ui::with(|m| m.pal_tema.clone()).unwrap_or_default();
    st(|s| {
        let t = ora(s);
        let v = &s.v;
        let n = v.ch.len();
        while s.celle.len() < n { s.celle.push(Rc::new(VecModel::default())); }
        let pagine = v.cols.div_ceil(PAG).max(1);
        let da = v.cpg.min(pagine - 1) * PAG;
        // il layer piu' alto in cima, come una pila
        let righe: Vec<VjRow> = (0..n).rev().map(|l| {
            let mini = &mut s.minia;
            common::model_sync(&s.celle[l], (da..da + PAG).map(|c| cella(v, mini, l, c)).collect());
            let a = v.auto_di(l);
            VjRow {
                l: l as i32,
                pieno: !v.ch[l].src.is_empty(),
                tes: !v.ch[l].src.is_empty() && tes.get(l) == Some(&true),
                vis: v.visibile(l) as f32,
                perche: v.perche(l).into(),
                fader: v.ch[l].fader as f32,
                blend: blend.get(l).copied().unwrap_or(0),
                tieni: v.tieni.get(&l).is_some_and(|x| *x > t),
                on: a.on,
                ev: indice(&vj::EVS, &a.ev),
                m: indice(&vj::MODI, &a.m),
                pr: indice(&vj::PRESENZE, &a.pr),
                p: a.p as f32,
                celle: ModelRc::from(s.celle[l].clone()),
            }
        }).collect();
        common::model_sync(&s.righe, righe);
        g.set_on(v.on);
        g.set_layer(n as i32);
        g.set_da(da as i32);
        g.set_cols(v.cols as i32);
        g.set_bpm(format!("{:.1}", v.bpm).into());
        let p = v.posizione(t);
        g.set_batte(p.rem_euclid(1.0) < 0.18);
        g.set_uno(p.floor().rem_euclid(4.0) < 1.0);
        g.set_kick(v.dal_kick);
        g.set_q(vj::LANCI.iter().position(|x| x.0 == v.q).unwrap_or(1) as i32);
        g.set_livello(v.livello() as f32);
        g.set_energia(if audio { vj::ENERGIE[v.energia.min(2)] } else { "audio spento" }.into());
        g.set_fermo(v.fermo);
        g.set_int_on(v.int_on);
        g.set_int(v.int as f32);
        g.set_maxv([0, 2, 3, 4, 5, 6].iter().position(|x| *x == v.maxv).unwrap_or(0) as i32);
        g.set_rot(if v.rot_on { indice(&vj::ROTAZIONI, &v.rot_m) } else { 0 });
        g.set_rot_ev(indice(&vj::EVS, &v.rot_ev));
        g.set_fondo(v.fondo_fisso);
        g.set_fondo1(v.fondo1);
        g.set_ecol(v.ecol);
        g.set_mx_on(v.mx_on);
        g.set_mx_w(indice(&vj::MIX_COSA, &v.mx_w));
        g.set_mx_col(v.mx_colonne);
        g.set_mx_ev(indice(&vj::EVS, &v.mx_ev));
        g.set_mx_s(v.mix_testo().into());
        g.set_xfd(indice(&vj::DISSOLVENZE, &v.xfd));
        g.set_pal_m(indice(&vj::PAL_MODI, &v.pal_m));
        g.set_pal_k(vj::PAL_LIB.iter().position(|x| x.0 == v.pal_k).map_or(0, |k| k as i32 + 1));
        g.set_pal_ev(match v.pal_ev.as_str() { "" => 0, "mix" => 1, e => indice(&vj::EVS, e) + 2 });
        let tinte = tema.iter().map(|h| { let c = mixer::hex_rgb(h); slint::Color::from_rgb_u8(c[0], c[1], c[2]) }).collect::<Vec<_>>();
        g.set_pal_t(ModelRc::new(VecModel::from(tinte)));
        g.set_pal_n(if tema.is_empty() { "" } else { s.pal_n.as_str() }.into());
        g.set_genere(vj::GENERI.iter().position(|x| x.k == v.gen_k).map_or(-1, |k| k as i32));
        g.set_gl(vj::GLITCH.iter().position(|x| x.0 == v.gl_m).unwrap_or(0) as i32);
        g.set_gl_max(v.gl_max as f32);
        // salvati
        g.set_uso(indice(&vj::USI, &v.uso));
        common::model_sync(&s.compo, v.compo.iter().map(|c| VjChip { id: c.id.as_str().into(), n: c.n.as_str().into(), off: c.off, on: v.cp.as_ref() == Some(&c.id) }).collect());
        g.set_compo_ult(v.compo_ult.as_deref().and_then(|i| v.compo(i)).map_or("", |c| &c.n).into());
        let tes = v.sel.and_then(|(l, _)| v.tes_di(l).map(|t| (l, t)));
        g.set_pre_s(tes.map_or(String::new(), |(l, t)| format!("L{} · {}", l + 1, mixer::src_label(t))).into());
        let ult = tes.and_then(|t| v.preset_ultimo(t.1));
        common::model_sync(&s.pre, tes.map_or(&[][..], |t| v.preset_di(t.1)).iter().map(|p| VjChip { id: p.id.as_str().into(), n: p.n.as_str().into(), off: p.off, on: ult == Some(&p.id) }).collect());
        // cella scelta
        let q = v.sel.map(|(l, c)| (l, c, v.cella(l, c)));
        g.set_sel_s(q.as_ref().map_or(String::new(), |q| format!("L{} · {}", q.0 + 1, q.1 + 1)).into());
        g.set_sel_piena(q.as_ref().is_some_and(|q| q.2.is_some()));
        let c = q.and_then(|q| q.2);
        g.set_sel_src(c.map_or(String::new(), |c| if c.src.starts_with("m:") { c.src[2..].to_string() } else { mixer::src_label(&c.src) }).into());
        g.set_sel_off(c.is_some_and(|c| c.off));
        g.set_sel_e(c.and_then(|c| c.e).map_or(0, |e| e as i32 + 1));
        g.set_sel_kd(match c.and_then(|c| c.kd) { Some('L') => 1, Some('D') => 2, Some('F') => 3, _ => 0 });
        g.set_sel_asp(c.is_some_and(|c| c.par.is_object()));
        g.set_sel_tes(c.is_some_and(|c| vj::tessuto(&c.src)));
        g.set_sel_live(v.sel.is_some_and(|(l, c)| v.live.get(&l) == Some(&c)));
    });
}

/// modifica del set fatta dal pannello
fn cambia<R>(f: impl FnOnce(&mut Vj, f64) -> R) -> R { undo::mark(); st(|s| s.sporca = true); vj(f) }

fn file() -> std::path::PathBuf { crate::local::data_dir().join("vj.json") }

/// i 10 layer pronti: la griglia si accende
fn prepara() {
    if mixer_ui::with(|m| m.chans.len()) < LAYER { engine::send(mixer_ui::with(|m| m.count(LAYER))); }
    // subito, nello stesso giro: uno stato vecchio del motore (con meno canali) puo' arrivare prima degli atti della griglia,
    // che sui canali non ancora visti andrebbero persi (layer nuovi sul bus A in Normal)
    for l in 0..LAYER {
        for (k, x) in [("bus", "T"), ("blend", if l == 0 { "source-over" } else { "screen" })] { manda(mixer_ui::with(|m| m.set_ch(l, k, json!(x)))); }
    }
    engine::send(mixer_ui::with(|m| m.set_xf(0.0)));
    let v = mixer_ui::with(|m| m.chans.iter().map(|c| Canale { src: c.src.clone(), fader: c.fader, blend: c.blend.clone() }).collect::<Vec<_>>());
    cambia(|g, t| { g.vedi(v, t); g.prepara(); });
}

/// lancia una cella; vuota = svuota il layer (come il pad del controller)
pub fn pad(k: usize) {
    vj(|v, t| {
        let (l, c) = (v.lpg + k / PAG, v.cpg * PAG + k % PAG);
        if !v.on || l >= v.ch.len() { return; }
        if v.cella(l, c).is_some() { v.lancia(l, c, t) } else { v.svuota(l) }
    });
}
/// luce di un pad: 0 vuoto, 1 file, 2 dal vivo, 3 generatore, 4 esclusa, 5 in coda, 6 in onda
pub fn luce(k: usize) -> u8 {
    st(|s| {
        let v = &s.v;
        let (l, c) = (v.lpg + k / PAG, v.cpg * PAG + k % PAG);
        let Some(q) = v.cella(l, c).filter(|_| l < v.ch.len()) else { return 0 };
        if v.coda.get(&l).is_some_and(|x| x.0 == c) { 5 } else if v.live.get(&l) == Some(&c) { 6 } else if q.off { 4 } else { match vj::specie(&q.src) { 'v' => 1, 'c' => 2, _ => 3 } }
    })
}
pub fn intensita() -> f64 { st(|s| if s.v.int_on { s.v.int } else { 1.0 }) }
/// per i LED: battito, fermo, autopilota del layer, mix acceso
pub fn stato(k: &str, l: usize) -> bool {
    vj(|v, t| match k { "tap" => v.posizione(t).rem_euclid(1.0) < 0.25, "fermo" => v.fermo, "auto" => v.auto_di(l).on, "mix" => v.mx_on, _ => v.on })
}

/// una mano sulle regolazioni del layer: per un minuto gli automatismi non lo cambiano (il pulsante Tieni si accende)
pub fn a_mano(l: i32) {
    let Ok(l) = usize::try_from(l) else { return };
    vj(|v, t| if v.on { let x = v.tieni.entry(l).or_insert(0.0); *x = x.max(t + 60_000.0); });
}

/// comandi del pannello e del controller: chiave, due numeri
pub fn act(ui: &AppWindow, k: &str, a: i32, b: i32) {
    let (l, c) = (a.max(0) as usize, b.max(0) as usize);
    let i = a.max(0) as usize;
    let nome = |t: &[(&str, &str)], i: usize| t.get(i).map_or(String::new(), |x| x.0.to_string());
    match k {
        "on" => if accesa() { cambia(|v, _| v.on = false); } else { prepara() },
        // tutto da capo: layer vuoti, le celle restano
        "reset" => { cambia(|v, _| { for l in 0..v.ch.len() { v.svuota(l); } }); prepara(); }
        "cella" => vj(|v, t| { v.sel = Some((l, c)); if v.cella(l, c).is_some() && v.on { v.lancia(l, c, t); } }),
        "scegli" => vj(|v, _| v.sel = Some((l, c))),
        "colonna" => vj(|v, t| v.lancia_colonna(i, t)),
        "svuota" => vj(|v, _| v.svuota(l)),
        "caso" => vj(|v, t| v.casuale(l, b == 1, t)),
        "tieni" => vj(|v, _| if v.tieni.remove(&l).is_none() { v.tieni.insert(l, f64::MAX); }),
        "tap" => vj(|v, t| v.tap(t)),
        "uno" => vj(|v, t| v.battere(t)),
        "bpm+" => cambia(|v, t| { let x = v.bpm + a as f64; v.metti_bpm(x, t) }),
        "bpm*" => cambia(|v, t| { let x = if a > 0 { v.bpm * 2.0 } else { v.bpm / 2.0 }; v.metti_bpm(x, t) }),
        "kick" => cambia(|v, _| v.dal_kick = !v.dal_kick),
        "q" => cambia(|v, _| v.q = vj::LANCI.get(i).map_or(1, |x| x.0)),
        "fermo" => { let f = vj(|v, _| { v.fermo = !v.fermo; v.fermo }); common::info(ui, if f { "Autopiloti fermi" } else { "Autopiloti ripartiti" }.into()); }
        "int" => vj(|v, _| v.int_on = !v.int_on),
        "maxv" => cambia(|v, _| v.maxv = [0, 2, 3, 4, 5, 6].get(i).copied().unwrap_or(0)),
        "rot" => cambia(|v, _| { v.rot_on = i > 0; if i > 0 { v.rot_m = nome(&vj::ROTAZIONI, i); } }),
        "rot-ev" => cambia(|v, _| v.rot_ev = nome(&vj::EVS, i)),
        "fondo" => cambia(|v, _| v.fondo_fisso = !v.fondo_fisso),
        "fondo1" => cambia(|v, _| v.fondo1 = !v.fondo1),
        "ecol" => cambia(|v, _| v.ecol = !v.ecol),
        "mix-on" => cambia(|v, t| { v.mx_on = !v.mx_on; if v.mx_on && v.on { v.mix_nuovo(true, t); } }),
        "mix-w" => cambia(|v, _| v.mx_w = nome(&vj::MIX_COSA, i)),
        "mix-col" => cambia(|v, _| v.mx_colonne = !v.mx_colonne),
        "mix-ev" => cambia(|v, _| v.mx_ev = nome(&vj::EVS, i)),
        "mix" => vj(|v, t| match a { 0 => v.mix_nuovo(false, t), 1 => v.mix_vai(true, t), _ => v.mix_vai(false, t) }),
        "mix-via" => cambia(|v, _| v.mix_fuori()),
        "xfd" => cambia(|v, _| v.xfd = nome(&vj::DISSOLVENZE, i)),
        // con delle composizioni salvate serve il Mix che le fa girare
        "uso" => cambia(|v, t| { v.uso = nome(&vj::USI, i); if i > 0 && !v.compo.is_empty() && !v.mx_on { v.mx_on = true; if v.on { v.mix_nuovo(true, t); } } }),
        "pal-m" => { cambia(|v, _| v.pal_m = nome(&vj::PAL_MODI, i)); pal_modo(); if mixer_ui::with(|m| m.pal_tema.is_some()) { palette(ui, true); } }
        "pal-k" => { cambia(|v, _| v.pal_k = i.checked_sub(1).and_then(|i| vj::PAL_LIB.get(i)).map_or("", |x| x.0).into()); pal_modo(); if mixer_ui::with(|m| m.pal_tema.is_some()) { palette(ui, true); } }
        "pal-ev" => cambia(|v, _| v.pal_ev = match i { 0 => String::new(), 1 => "mix".into(), _ => nome(&vj::EVS, i - 2) }),
        "pal" => palette(ui, false),
        "pal-l" => {
            let r = mixer_ui::with(|m| m.pal_cambia(l));
            common::info(ui, if r.is_some() { format!("L{}: nuova palette", l + 1) } else { format!("L{}: la palette si cambia solo sui Tessuti", l + 1) });
            manda(r);
        }
        "genere" => cambia(|v, t| if let Some(g) = vj::GENERI.get(i) { v.genere(g.k, t) }),
        "preset" => cambia(|v, _| v.preset(i)),
        "gl" => cambia(|v, _| v.gl_m = vj::GLITCH.get(i).map_or("", |x| x.0).into()),
        "cpg" => vj(|v, _| { let n = v.cols.div_ceil(PAG).max(1) as i32; v.cpg = (v.cpg as i32 + a).rem_euclid(n) as usize }),
        "cols" => cambia(|v, _| { v.cols = (v.cols + PAG).min(64); v.cpg = v.cols.div_ceil(PAG) - 1; }),
        "lpg" => {
            let (d, n) = vj(|v, _| { let m = v.ch.len().saturating_sub(8) as i32; v.lpg = (v.lpg as i32 + a * 2).clamp(0, m) as usize; (v.lpg, v.ch.len()) });
            common::info(ui, format!("Controller: layer {}-{}", d + 1, (d + 8).min(n)));
        }
        // autopilota del layer: a = layer, b = voce
        "ap-on" | "ap-ev" | "ap-m" | "ap-pr" => cambia(|v, _| {
            let mut x = v.auto_di(l);
            match k { "ap-on" => x.on = !x.on, "ap-ev" => x.ev = nome(&vj::EVS, c), "ap-m" => x.m = nome(&vj::MODI, c), _ => x.pr = nome(&vj::PRESENZE, c) }
            v.metti_auto(l, x);
        }),
        // cella scelta
        "sel-off" => cambia(|v, _| if let Some((l, c)) = v.sel { v.escludi(l, c) }),
        "sel-via" => cambia(|v, _| if let Some((l, c)) = v.sel { v.togli(l, c) }),
        "sel-e" => cambia(|v, _| if let Some(q) = v.sel.and_then(|k| v.celle.get_mut(&k)) { q.e = i.checked_sub(1) }),
        "sel-kd" => cambia(|v, _| if let Some(q) = v.sel.and_then(|k| v.celle.get_mut(&k)) { q.kd = [None, Some('L'), Some('D'), Some('F')][i.min(3)] }),
        // l'aspetto di adesso resta nella cella: al lancio torna quello
        "sel-asp" => {
            let Some((l, c)) = vj(|v, _| v.sel) else { return };
            let look = mixer_ui::with(|m| m.vj_look(l));
            let r = cambia(|v, _| {
                let onda = v.live.get(&l) == Some(&c);
                let q = v.celle.get_mut(&(l, c))?;
                if q.par.is_object() && a == 0 { q.par = Value::Null; return Some("La cella non porta più un aspetto suo"); }
                if !onda { return Some("Prima lancia la clip: si salva l'aspetto che si vede"); }
                q.par = look?;
                q.altro.remove("th"); // la miniatura si rifa' con questo aspetto
                Some("Aspetto salvato nella cella: al lancio torna questo")
            });
            if let Some(t) = r { common::info(ui, t.into()); }
        }
        "sel-src" => {
            let Some((l, c)) = vj(|v, _| v.sel) else { return };
            let g = ui.global::<Mix>();
            let sel = g.get_sel_ch();
            g.invoke_open_pick(PICK + (l * 64 + c) as i32);
            g.set_sel_ch(sel);
            g.set_pick_cur(vj(|v, _| v.cella(l, c).map(|q| q.src.clone()).unwrap_or_default()).into());
        }
        "sel-file" => importa(ui),
        _ => {}
    }
    refresh(ui);
    mixer_ui::refresh(ui);
}

/// composizioni e preset: cosa fare e su quale
pub fn salvato(ui: &AppWindow, k: &str, id: &str) {
    let l = vj(|v, _| v.sel.map(|s| s.0));
    let tes = vj(|v, _| l.and_then(|l| v.tes_di(l).map(String::from))).unwrap_or_default();
    match k {
        "cp-salva" => { cambia(|v, _| v.compo_salva(id, false)); }
        "cp-agg" => { cambia(|v, _| v.compo_salva("", true)); }
        "cp-vai" => { vj(|v, t| if v.on { v.compo_vai(id, false, t); }); }
        "cp-giro" => cambia(|v, _| v.compo_giro(id)),
        "cp-togli" => cambia(|v, _| v.compo_togli(id)),
        "pr-salva" => if let Some(l) = l {
            if let Some(o) = mixer_ui::with(|m| m.vj_look(l)) { cambia(|v, _| v.pre_salva(l, id, o)); }
        },
        "pr-vai" => if let Some(l) = l { vj(|v, t| v.pre_vai(l, id, t)); },
        "pr-giro" => cambia(|v, _| v.pre_giro(&tes, id)),
        "pr-togli" => cambia(|v, _| v.pre_togli(&tes, id)),
        _ => {}
    }
    refresh(ui);
}
/// dal controller: la composizione numero k
pub fn compo_n(ui: &AppWindow, k: usize) {
    match vj(|v, _| v.compo.get(k).map(|c| c.id.clone())) { Some(id) => salvato(ui, "cp-vai", &id), None => common::info(ui, format!("Composizione {} non salvata", k + 1)) }
}
/// c'e'? e' in onda?
pub fn compo_luce(k: usize) -> (bool, bool) { st(|s| s.v.compo.get(k).map_or((false, false), |c| (true, s.v.cp.as_ref() == Some(&c.id)))) }

pub fn val(ui: &AppWindow, k: &str, l: i32, x: f32) {
    let x = x as f64;
    match k {
        "int" => vj(|v, _| { v.int_on = true; v.int = x.clamp(0.0, 1.0) }),
        "gl-max" => cambia(|v, _| v.gl_max = x.clamp(0.05, 1.0)),
        "ap-p" => cambia(|v, _| { let l = l.max(0) as usize; let mut a = v.auto_di(l); a.p = x.clamp(0.0, 1.0); v.auto.insert(l, a); }),
        _ => {}
    }
    refresh(ui);
}

/// nome mostrato di una sorgente nuova
fn etichetta(src: &str) -> String {
    if src.starts_with("m:") { vj::nome(src) } else { mixer::src_label(src) }
}

/// sorgente scelta per una cella (numero di canale da PICK in su); true = era per la griglia
pub fn scelta(ui: &AppWindow, i: i32, src: &str) -> bool {
    if i < PICK { return false; }
    let k = (i - PICK) as usize;
    cambia(|v, _| v.metti(k / 64, k % 64, src, &etichetta(src)));
    refresh(ui);
    true
}

/// file dal disco: riempiono le celle dalla scelta verso destra
fn importa(ui: &AppWindow) {
    let Some((l, c)) = vj(|v, _| v.sel) else { return };
    let w = ui.as_weak();
    std::thread::spawn(move || {
        let Some(mut f) = rfd::FileDialog::new().set_title("Clip per la griglia").add_filter("Video e immagini", &["mp4", "mov", "m4v", "webm", "mkv", "avi", "png", "jpg", "jpeg", "webp", "gif"]).pick_files() else { return };
        f.sort();
        let _ = w.upgrade_in_event_loop(move |ui| {
            let v: Vec<String> = f.iter().map(|p| p.to_string_lossy().replace('\\', "/")).collect();
            for p in &v { bins::add(l, p); }
            cambia(|g, _| {
                let mut c = c;
                for (k, p) in v.iter().enumerate() {
                    if k > 0 { while g.cella(l, c).is_some() { c += 1; } }
                    let s = format!("m:{p}");
                    g.metti(l, c, &s, &vj::nome(&s));
                    g.sel = Some((l, c));
                    c += 1;
                }
                g.cpg = g.sel.map_or(0, |s| s.1) / PAG;
            });
            refresh(&ui);
        });
    });
}

pub fn wire(ui: &AppWindow) {
    let g = ui.global::<VjUi>();
    let nomi = |t: Vec<&str>| ModelRc::new(VecModel::from(t.into_iter().map(SharedString::from).collect::<Vec<_>>()));
    let voci = |t: &[(&'static str, &'static str)]| nomi(t.iter().map(|x| x.1).collect());
    g.set_evs(voci(&vj::EVS));
    g.set_modi(voci(&vj::MODI));
    g.set_presenze(voci(&vj::PRESENZE));
    g.set_lanci(nomi(vj::LANCI.iter().map(|x| x.1).collect()));
    g.set_rotazioni(voci(&vj::ROTAZIONI));
    g.set_cosa(voci(&vj::MIX_COSA));
    g.set_dissolvenze(voci(&vj::DISSOLVENZE));
    g.set_pal_modi(voci(&vj::PAL_MODI));
    g.set_pal_lib(nomi(["a caso"].into_iter().chain(vj::PAL_LIB.iter().map(|x| x.0)).collect()));
    g.set_pal_evs(nomi(["solo a mano", "a ogni Mix"].into_iter().chain(vj::EVS.iter().map(|x| x.1)).collect()));
    g.set_glitch(nomi(vj::GLITCH.iter().map(|x| x.1).collect()));
    g.set_generi(nomi(vj::GENERI.iter().map(|x| x.n).collect()));
    g.set_preset(nomi(vj::PRESET.iter().map(|x| x.0).collect()));
    g.set_usi(voci(&vj::USI));
    g.set_righe(st(|s| ModelRc::from(s.righe.clone())));
    g.set_compo(st(|s| ModelRc::from(s.compo.clone())));
    g.set_pre(st(|s| ModelRc::from(s.pre.clone())));
    let v: Value = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    if v.is_object() { from_set(&v); }
    let w = ui.as_weak();
    g.on_act({ let w = w.clone(); move |k, a, b| if let Some(ui) = w.upgrade() { act(&ui, &k, a, b) } });
    g.on_val({ let w = w.clone(); move |k, l, x| if let Some(ui) = w.upgrade() { val(&ui, &k, l, x) } });
    g.on_salvato({ let w = w.clone(); move |k, id| if let Some(ui) = w.upgrade() { salvato(&ui, &k, &id) } });
    g.on_sposta(move |l, c, a, b, copia| {
        let Some(ui) = w.upgrade() else { return };
        let n = |x: i32| x.max(0) as usize;
        cambia(|v, _| if a >= 0 && n(a) < v.ch.len() && b >= 0 { v.sposta((n(l), n(c)), (n(a), n(b)), copia) });
        refresh(&ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i_file_nel_set() {
        let v = json!({ "cells": { "0:0": { "src": "m:C:/video/a.mp4", "name": "a" }, "0:1": { "src": "m:b.mp4", "name": "b" }, "1:0": { "src": "tes_linee" } } });
        let s = per_set(v);
        assert_eq!((&s["cells"]["0:0"]["src"], &s["cells"]["0:0"]["file"]), (&json!("m:a.mp4"), &json!("C:/video/a.mp4")));
        assert!(s["cells"]["0:1"]["file"].is_null());
        // si riapre col percorso; un nome solo si cerca fra i file dei canali, se no resta (cartella video)
        let d = dal_set(&s, |n| (n == "b.mp4").then(|| "D:/x/b.mp4".to_string()));
        assert_eq!((&d["cells"]["0:0"]["src"], &d["cells"]["0:1"]["src"]), (&json!("m:C:/video/a.mp4"), &json!("m:D:/x/b.mp4")));
        assert_eq!(dal_set(&s, |_| None)["cells"]["0:1"]["src"], json!("m:b.mp4"));
        assert_eq!(dal_set(&Value::Null, |_| None), Value::Null);
    }

    #[test]
    fn miniature() {
        for n in 0..5usize { let b: Vec<u8> = (0..n as u8).map(|x| x * 77).collect(); assert_eq!(gaia_link::link::b64(&gaia_link::link::in_b64(&b)).unwrap(), b); }
        assert_eq!(gaia_link::link::in_b64(b"Gaia!"), "R2FpYSE=");
        assert!(leggi_minia("data:x").is_none());
        // l'annulla non se le porta dietro
        let u = per_undo(&json!({ "on": true, "cells": { "0:0": { "src": "tes_lava", "th": "data:x" } }, "comps": [] }));
        assert_eq!((&u["cells"]["0:0"], &u["comps"]), (&json!({ "src": "tes_lava" }), &json!([])));
    }

    #[test]
    fn carica_tutto_in_un_comando() {
        let mut m = mixer::Mixer::default();
        m.count(3);
        // l'aspetto della cella parte insieme alla sorgente, con la dissolvenza
        let o = carica(&mut m, 1, "linee", &json!({ "amp": 0.3 }), 2.0).unwrap();
        assert_eq!((&o["cmd"], &o["ch"], &o["src"], &o["dis"]), (&json!("ch.set"), &json!(1), &json!("linee"), &json!(2.0)));
        assert!(o["linee"].is_object(), "{o}");
        let o = carica(&mut m, 2, "m:a.mp4", &Value::Null, 0.0).unwrap();
        assert_eq!(o, json!({ "cmd": "ch.load", "ch": 2, "src": "m:a.mp4", "loop": true, "start": 0 }));
        // casuale: ogni Tessuto ne ha uno, tutto e fantasia
        for x in gaia_link::regia::V56 {
            m.set_ch(0, "src", json!(x.1));
            for tutto in [true, false] {
                let o = m.vj_caso(0, tutto).unwrap_or_else(|| panic!("{} senza casuale", x.1));
                assert_eq!(o["ch"], json!(0));
            }
            assert!(m.vj_look(0).is_some_and(|l| l.is_object()), "{}", x.1);
        }
    }
}
