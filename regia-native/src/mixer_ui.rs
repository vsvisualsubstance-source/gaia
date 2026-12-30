//! Pannello del mixer (global Mix di ui/mixer.slint): righe dei canali, monitor e miniature,
//! effetti, testo, reattivita' audio, scene, e cosa fanno i tasti. La logica del mixer (stato,
//! comandi al motore) e' in mixer.rs; qui solo dallo stato all'interfaccia e ritorno.

use crate::mixer::{self, Mixer};
use crate::{AppWindow, AudRow, ChanRow, CrsCol, CrsSw, FxRow, Mix, PagBtn, ManCell, PagCell, PagGrp, PagStrip, TxtRow, common, engine, sources};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

thread_local! {
    static MIX: RefCell<Mixer> = RefCell::new(Mixer::default());
    /// righe dei canali: modello fisso (le righe si cambiano, non si ricreano: un fader sotto il dito resta)
    static CH_MODEL: Rc<VecModel<ChanRow>> = Rc::new(VecModel::default());
    static THUMBS: RefCell<HashMap<usize, slint::Image>> = RefCell::new(HashMap::new());
    /// indirizzi NDI gia' messi nel campo
    static NDI_SEEN: RefCell<String> = const { RefCell::new(String::new()) };
    /// miniature dei canali come fermo immagine: sorgente chiesta e (sorgente, quando) dell'ultima arrivata
    static SNAPS: RefCell<HashMap<usize, (String, Instant)>> = RefCell::new(HashMap::new());
    static SNAP_ASK: RefCell<HashMap<usize, String>> = RefCell::new(HashMap::new());
    /// righe del pannello Effetti: modello fisso come i canali (un cursore sotto il dito resta)
    static PROG_MODEL: Rc<VecModel<FxRow>> = Rc::new(VecModel::default());
    static FX_MODEL: Rc<VecModel<FxRow>> = Rc::new(VecModel::default());
    static CRS_MODEL: Rc<VecModel<FxRow>> = Rc::new(VecModel::default());
    static CRS_COLS_MODEL: Rc<VecModel<CrsCol>> = Rc::new(VecModel::default());
    /// pagina mostrata nel pannello (posizione in pagina::PAGINE), 99 = nessuna
    static PAG_NOW: std::cell::Cell<usize> = const { std::cell::Cell::new(99) };
    static PAG_COLS_MODEL: Rc<VecModel<CrsCol>> = Rc::new(VecModel::default());
    /// pannello a schede: cursori del gruppo aperto, della scheda Colori e della scheda Audio
    static MAN: Rc<VecModel<ManCell>> = Rc::new(VecModel::default());
    static CELLS: [Rc<VecModel<PagCell>>; 3] = std::array::from_fn(|_| Rc::new(VecModel::default()));
    static GRPS: Rc<VecModel<PagGrp>> = Rc::new(VecModel::default());
    /// cursori della vista Modificati, tenuti fermi finche' non si riapre: canale, pagina, posizioni
    static MODIF: RefCell<Option<(i32, usize, Vec<usize>)>> = const { RefCell::new(None) };
    static STELLE: RefCell<Value> = RefCell::new(crate::gruppi::leggi());
    static AUD_MODEL: Rc<VecModel<AudRow>> = Rc::new(VecModel::default());
}

/// ogni quanto si rifà il fermo immagine di un canale che non ha cambiato sorgente
const SNAP_EVERY: Duration = Duration::from_secs(30);

/// lo stato del mixer, in prestito
pub fn with<R>(f: impl FnOnce(&mut Mixer) -> R) -> R {
    MIX.with(|m| f(&mut m.borrow_mut()))
}

/// stato del motore: mixer e formato dell'uscita
pub fn adopt(ui: &AppWindow, v: &Value) {
    with(|m| m.adopt(v));
    if let Some((w, h)) = v["res"].as_str().and_then(|r| r.split_once('x')).and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))) {
        if w > 0.0 && h > 0.0 {
            ui.global::<Mix>().set_aspect(w / h);
        }
    }
    if let Some(r) = v["res"].as_str() {
        ui.global::<Mix>().set_res(r.into());
    }
}

/// anteprime da chiedere per il mixer: programma, bus e fermi immagine dei canali
pub fn preview_wants(want: &mut serde_json::Map<String, Value>) {
    want.insert("pgm".into(), json!([15, 640]));
    want.insert("A".into(), json!([8, 400]));
    want.insert("B".into(), json!([8, 400]));
    // canali: non video dal vivo ma un fermo immagine, chiesto quando cambia la sorgente
    // e ogni SNAP_EVERY (costa al motore e alla scheda video, condivisa con TouchDesigner)
    // la chiave e' sorgente + effetti: cambiati gli effetti si rifa' il fermo immagine
    let srcs: Vec<String> = with(|m| m.chans.iter().map(|c| format!("{}|{:?}", c.src, c.fx)).collect());
    for (i, src) in srcs.into_iter().enumerate() {
        let due = SNAPS.with(|s| s.borrow().get(&i).is_none_or(|(got, at)| *got != src || at.elapsed() >= SNAP_EVERY));
        if due {
            want.insert(format!("c{i}"), json!([2, 256]));
            SNAP_ASK.with(|a| a.borrow_mut().insert(i, src));
        }
    }
}

fn strs<T: Into<SharedString>>(a: impl IntoIterator<Item = T>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(a.into_iter().map(Into::into).collect::<Vec<SharedString>>()))
}
/// funzione MIDI di un pulsante del pannello (Impara): i casuali, avanti e indietro
fn con_midi(v: &mut [PagBtn]) {
    let mut rnd = false;
    for b in v {
        let t = b.text.as_str();
        let k = if t == crate::pagina::HIST[0] { "hprev:s" } else if t == crate::pagina::HIST[1] { "hnext:s" }
            else if !rnd && (t.starts_with("Casuale") || t == "A caso" || t == "Nuovo seed") { rnd = true; "rnd:s" } else { "" };
        b.midi = k.into();
    }
}

/// il pannello passa a un'altra pagina Tessuto: titolo, pulsanti, preset, palette
fn pag_page(g: &Mix, p: &crate::pagina::Pagina) {
    g.set_pag_title(p.title.into());
    g.set_pag_note(p.note.into());
    g.set_pag_presets(strs(p.names()));
    g.set_pag_preset_index(0);
    schede_page(g, p);
}

/// pulsanti (cinque o sei per riga, i casuali avanti e indietro in testa) e palette del pannello a schede
fn schede_page(g: &Mix, p: &crate::pagina::Pagina) {
    let b = |t: &str, hist, k: usize| PagBtn { text: t.into(), hist, k: k as i32, midi: "".into() };
    let mut v = vec![b(crate::pagina::HIST[0], true, 0), b(crate::pagina::HIST[1], true, 1)];
    v.extend(p.act.iter().enumerate().map(|(k, a)| b(a.0, false, k)));
    // il primo Casuale fra Precedente e Successivo
    if let Some(c) = v.iter().position(|x| x.text.starts_with("Casuale")) {
        let c = v.remove(c);
        v.insert(1, c);
    }
    con_midi(&mut v);
    g.set_pag_righe(ModelRc::new(VecModel::from(v.chunks(if v.len() > 10 { 6 } else { 5 }).map(|r| ModelRc::new(VecModel::from(r.to_vec()))).collect::<Vec<_>>())));
    let col = |h: &String| { let c = mixer::hex_rgb(h); slint::Color::from_rgb_u8(c[0], c[1], c[2]) };
    g.set_pag_strips(ModelRc::new(VecModel::from((p.palettes)().iter().map(|(n, c)| PagStrip { name: (*n).into(), cols: ModelRc::new(VecModel::from(c.iter().map(col).collect::<Vec<_>>())) }).collect::<Vec<_>>())));
    g.set_pag_grp(2);
}

/// il pannello passa a un generatore di prima delle pagine (o a un canale senza generatore)
fn prima_page(g: &Mix, key: &str) {
    let b = |t: &str, hist, k: usize| PagBtn { text: t.into(), hist, k: k as i32, midi: "".into() };
    let (title, note, presets, mut riga): (&str, &str, Vec<&str>, Vec<PagBtn>) = match key {
        "spectra" => ("Spectra", "Analizza il suono scelto nel pannello Audio: clip, cue audio, ingresso.", vec![], vec![]),
        "tessuto" => ("Tessuto", "Le bande muovono la materia; la sorgente si sceglie nel pannello Audio.", vec![],
            vec![b("‹ Precedente", false, 1), b("Casuale", false, 0), b("Successivo ›", false, 2)]),
        "corde" => ("Corde cinetiche", "A caso: quattro movimenti a caso.", vec![], mixer::CDE_MIX.iter().enumerate().map(|(k, p)| b(p.0, false, k)).collect()),
        "creste" => ("Creste", "Forme dal seed: le calcola il motore, un attimo per ognuno.", vec![], mixer::CRS_ACT.iter().enumerate().map(|(k, p)| b(p, false, k)).collect()),
        _ => ("", "", vec![], vec![]),
    };
    con_midi(&mut riga);
    g.set_pag_title(title.into());
    g.set_pag_note(note.into());
    if key == "tessuto" { g.set_pag_presets(strs(crate::preset_web::tes_nomi())); } else { g.set_pag_presets(strs(presets)); }
    g.set_pag_preset_index(0);
    g.set_pag_righe(ModelRc::new(VecModel::from(if riga.is_empty() { vec![] } else { vec![ModelRc::new(VecModel::from(riga))] })));
    g.set_pag_grp(2);
}

/// scheda Suona: le 8 manopole del Tessuto aperto
fn man_sync(g: &Mix, p: crate::gruppi::Fonte, m: Option<[Option<f64>; 8]>) {
    use gaia_link::manopole as man;
    g.set_man_ok(m.is_some());
    let Some(m) = m else { return };
    g.set_man_girate(m.iter().flatten().any(|p| *p != 0.5));
    let righe = m.iter().enumerate().map(|(k, v)| {
        let nomi: Vec<String> = man::voci(p.key(), k).iter().filter(|x| x.1 != man::Modo::On).filter_map(|x| p.par().iter().find(|f| f.0 == x.0)).map(|f| crate::gruppi::corto(f.1)).collect();
        let v = v.unwrap_or(0.5);
        let q = ((v - 0.5) * 200.0).round();
        ManCell {
            name: man::NOMI[k].into(), c_e: !nomi.is_empty(), value: v as f32,
            muove: if nomi.is_empty() { "questo Tessuto non l'ha".into() } else { nomi.join(" · ").into() },
            text: if nomi.is_empty() { "".into() } else if v == 0.5 { "look".into() } else { format!("{q:+.0}").replace('-', "−").into() },
        }
    }).collect();
    MAN.with(|x| common::model_sync(x, righe));
}

/// cursori e gruppi del pannello a schede
fn schede_sync(g: &Mix, p: crate::gruppi::Fonte, n: usize, fc: i32, v: &[f64]) {
    use crate::gruppi;
    let par = p.par();
    let pos = |k: &str| par.iter().position(|f| f.0 == k).filter(|k| p.visibile(*k, v));
    // un gruppo senza niente da mostrare non si vede (Nuvole delle Creste)
    let grps: Vec<&gruppi::Gruppo> = gruppi::di(p.key()).iter().filter(|x| x.1.iter().any(|k| pos(k).is_some())).collect();
    let diverso = |k: usize| (v[k] - par[k].4).abs() > 1e-4;
    let stelle = STELLE.with(|s| gruppi::stelle(&s.borrow(), p.key()));
    let cell = |k: usize, intero: bool| {
        let f = par[k];
        PagCell { i: k as i32, label: if intero { f.1.into() } else { gruppi::corto(f.1).into() }, lo: f.2 as f32, hi: f.3 as f32, home: f.4 as f32, value: v[k] as f32, text: p.text(k, v[k]).into(), n: p.scelte(k).len() as i32, star: stelle.iter().any(|s| s == f.0) }
    };
    let mut names = vec![PagGrp { name: "★ Preferiti".into(), on: false }, PagGrp { name: "Modificati".into(), on: false }];
    names.extend(grps.iter().map(|x| PagGrp { name: x.0.into(), on: x.1.iter().filter_map(|k| pos(k)).any(diverso) }));
    GRPS.with(|m| common::model_sync(m, names));
    let grp = g.get_pag_grp().max(0) as usize;
    let list: Vec<usize> = match grp {
        gruppi::PREFERITI => stelle.iter().filter_map(|k| pos(k)).collect(),
        gruppi::MODIFICATI => MODIF.with(|m| {
            let mut m = m.borrow_mut();
            let ora: Vec<usize> = grps.iter().flat_map(|x| x.1).chain(gruppi::colori(p.key())).filter_map(|k| pos(k)).filter(|k| diverso(*k)).collect();
            let prima = m.take().filter(|x| x.0 == fc && x.1 == n).map(|x| x.2).unwrap_or_default();
            let l = gruppi::modificati(&prima, &ora);
            *m = Some((fc, n, l.clone()));
            l
        }),
        _ => grps.get(grp - 2).map(|x| x.1.iter().filter_map(|k| pos(k)).collect()).unwrap_or_default(),
    };
    let righe = |l: Vec<usize>, intero: bool| {
        // due nomi corti uguali nello stesso gruppo ("Quantità" di due cose): tutti e due interi
        let doppio = |k: usize| l.iter().filter(|j| gruppi::corto(par[**j].1) == gruppi::corto(par[k].1)).count() > 1;
        l.iter().map(|k| cell(*k, intero || doppio(*k))).collect::<Vec<_>>()
    };
    CELLS.with(|c| {
        common::model_sync(&c[0], righe(list, grp < 2));
        common::model_sync(&c[1], righe(gruppi::colori(p.key()).iter().filter_map(|k| pos(k)).collect(), false));
        common::model_sync(&c[2], righe(gruppi::audio(p.key()).iter().filter_map(|k| pos(k)).collect(), false));
    });
}

/// righe dei canali e controlli del mix, dallo stato del mixer
pub fn refresh(ui: &AppWindow) {
    let g = ui.global::<Mix>();
    MIX.with(|m| {
        let m = m.borrow();
        let rows: Vec<ChanRow> = THUMBS.with(|t| {
            let t = t.borrow();
            m.chans
                .iter()
                .enumerate()
                .map(|(i, c)| ChanRow {
                    i: i as i32,
                    src: mixer::src_label(&c.src).into(),
                    status: c.status.clone().into(),
                    info: c.info.clone().into(),
                    bus: c.bus.clone().into(),
                    blend_index: mixer::index_of(&mixer::BLENDS, &c.blend) as i32,
                    fit_index: mixer::index_of(&mixer::FITS, &c.fit) as i32,
                    looping: c.looping,
                    is_file: mixer::is_file(&c.src),
                    is_gen: mixer::is_gen(&c.src),
                    is_text: c.src == "text",
                    hue: c.hue as f32,
                    fader: c.fader as f32,
                    fading: c.fader_to.is_some(),
                    on_air: m.on_air(i),
                    bad: c.status.starts_with("errore") || c.src.starts_with("x:") || c.status.starts_with("non supportato"),
                    thumb: t.get(&i).cloned().unwrap_or_default(),
                    has_thumb: t.contains_key(&i) && !matches!(c.src.as_str(), "" | "none"),
                    aud_on: m.aud_on(i),
                    fx_n: m.fx_mod(i).len() as i32,
                })
                .collect()
        });
        CH_MODEL.with(|cm| common::model_sync(cm, rows));
        g.set_trans_index(mixer::index_of(&mixer::TRANS, &m.trans) as i32);
        g.set_tblend_index(mixer::index_of(&mixer::BLENDS, &m.tblend) as i32);
        // pannello Effetti del canale aperto
        // reattivita' audio
        let srcs = mixer::audio_sources(&m.mics, m.aout.is_object());
        // uscita audio del motore (Standalone)
        let ao = &m.aout;
        g.set_ao_on(ao.is_object());
        // indirizzi NDI del motore dello show: nel campo solo quando cambiano (non mentre si scrive)
        if m.acon.is_object() && NDI_SEEN.with(|n| *n.borrow() != m.ndi_ips) {
            NDI_SEEN.with(|n| *n.borrow_mut() = m.ndi_ips.clone());
            g.set_ndi_ips(m.ndi_ips.clone().into());
        }
        // audio dei file verso la Console (Regia App)
        g.set_con_on(m.acon.is_object());
        g.set_con_clips(m.acon["clips"].as_bool().unwrap_or(false));
        g.set_con_tracks(m.acon["tracks"].as_bool().unwrap_or(false));
        g.set_con_peak(m.acon["peak"].as_f64().unwrap_or(0.0) as f32);
        if ao.is_object() {
            let devs: Vec<String> = ao["devices"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).filter(|d| !d.starts_with("Default ")).map(String::from).collect();
            let cur = ao["device"].as_str().unwrap_or("");
            let mut labels: Vec<SharedString> = vec!["Predefinita di Windows".into()];
            // driver ASIO ("asio:NOME" nel motore): "ASIO · NOME"
            let nice = |d: &str| d.strip_prefix("asio:").map(|n| format!("ASIO · {n}")).unwrap_or_else(|| d.to_string());
            labels.extend(devs.iter().map(|d| SharedString::from(nice(d))));
            let mut di = if cur.is_empty() { Some(0) } else { devs.iter().position(|d| d == cur).map(|k| k + 1) };
            if di.is_none() {
                labels.push(format!("{} (non trovata)", nice(cur)).into());
                di = Some(labels.len() - 1);
            }
            if g.get_ao_devs().row_count() != labels.len() || (0..labels.len()).any(|k| g.get_ao_devs().row_data(k).as_ref() != Some(&labels[k])) {
                g.set_ao_devs(ModelRc::new(VecModel::from(labels)));
            }
            g.set_ao_dev(di.unwrap_or(0) as i32);
            if m.touch_ao.is_none_or(|t| t.elapsed().as_millis() > 800) {
                g.set_ao_vol(ao["vol"].as_f64().unwrap_or(1.0) as f32);
            }
            g.set_ao_mon(ao["mon"].as_bool().unwrap_or(true));
            g.set_ao_peak(ao["peak"].as_f64().unwrap_or(0.0) as f32);
            let err = ao["err"].as_str().unwrap_or("");
            g.set_ao_note(if !err.is_empty() { err.into() } else { ao["open"].as_str().map(|o| format!("Suona su: {o}")).unwrap_or_else(|| "Uscita chiusa".into()).into() });
            g.set_ao_ok(err.is_empty() && ao["open"].as_str().is_some_and(|o| !o.is_empty()));
        }
        let mut si = srcs.iter().position(|x| x.0 == m.aud_src);
        let mut labels: Vec<SharedString> = srcs.iter().map(|x| SharedString::from(x.1.as_str())).collect();
        if si.is_none() {
            // ingresso scelto ma non trovato adesso (staccato): resta in elenco
            labels.push(format!("{} (non trovato)", m.aud_src.trim_start_matches("in:")).into());
            si = Some(labels.len() - 1);
        }
        if g.get_aud_src_opts().row_count() != labels.len() || (0..labels.len()).any(|k| g.get_aud_src_opts().row_data(k).as_ref() != Some(&labels[k])) {
            g.set_aud_src_opts(ModelRc::new(VecModel::from(labels)));
        }
        g.set_aud_src_index(si.unwrap_or(0) as i32);
        g.set_aud_env(ModelRc::new(VecModel::from(m.aud_env.iter().map(|x| *x as f32).collect::<Vec<_>>())));
        g.set_aud_ok(m.aud_ok);
        g.set_aud_note(m.aud_note.clone().into());
        g.set_aud_gain(m.aud_gain as f32);
        g.set_aud_release(m.aud_release as f32);
        g.set_aud_beat(m.aud_beat as f32);
        let fc0 = g.get_fx_ch();
        if fc0 >= 0 {
            if let Some(c) = m.chans.get(fc0 as usize) {
                AUD_MODEL.with(|am| {
                    for (k, t) in mixer::ATGT.iter().enumerate() {
                        let r = AudRow { label: t.1.into(), band: c.aud[k].0 as i32, amount: c.aud[k].1 as f32 };
                        if k < am.row_count() {
                            if am.row_data(k).as_ref() != Some(&r) {
                                am.set_row_data(k, r);
                            }
                        } else {
                            am.push(r);
                        }
                    }
                });
            }
        }
        // pannello Testo del canale aperto
        let tc = g.get_txt_ch();
        if tc >= 0 {
            match m.chans.get(tc as usize).filter(|c| c.src == "text") {
                None => g.set_txt_ch(-1),
                Some(c) => {
                    let t = &c.txt;
                    let s = |k: &str, d: &str| t[k].as_str().unwrap_or(d).to_string();
                    let f = |k: &str, d: f64| t[k].as_f64().unwrap_or(d) as f32;
                    g.set_txt(TxtRow {
                        font_index: mixer::TFONTS.iter().position(|x| *x == s("font", "Barlow Condensed")).unwrap_or(0) as i32,
                        bold: t["w"].as_u64().unwrap_or(700) >= 600,
                        size: f("size", 12.0),
                        lh: f("lh", 1.15),
                        col: s("col", "#ffffff").into(),
                        ol: f("ol", 0.0),
                        olc: s("olc", "#000000").into(),
                        bg_index: mixer::TBG.iter().position(|x| x.0 == s("bg", "none")).unwrap_or(0) as i32,
                        bgc: s("bgc", "#000000").into(),
                        align: s("align", "center").into(),
                        valign: s("valign", "middle").into(),
                        anim_index: mixer::TANIM.iter().position(|x| x.0 == s("anim", "none")).unwrap_or(0) as i32,
                        up: t["up"].as_bool().unwrap_or(false),
                    });
                }
            }
        }
        g.set_scene_full(ModelRc::new(VecModel::from(m.scene_full.to_vec())));
        g.set_scene_last(m.scene_last.map(|k| k as i32).unwrap_or(-1));
        g.set_scene_running(m.scene_running);
        g.set_scene_rec(m.scene_rec);
        g.set_scene_clear(m.scene_clear);
        let fc = g.get_fx_ch();
        if fc >= m.chans.len() as i32 {
            g.set_fx_ch(-1);
        } else if fc >= 0 {
            let vals = m.chans[fc as usize].fx;
            // Creste: su ogni canale (il generatore con tutte le sue righe)
            {
                let c = &m.chans[fc as usize];
                let is_gen = c.src == "creste";
                g.set_crs_gen(is_gen);
                let keys = mixer::crs_keys(is_gen, &c.crs);
                CRS_MODEL.with(|tm| {
                    for (p, &k) in keys.iter().enumerate() {
                        let f = &mixer::CRS[k];
                        let r = FxRow { label: f.1.into(), lo: f.2 as f32, hi: f.3 as f32, home: f.4 as f32, value: c.crs[k] as f32, text: mixer::crs_text(k, c.crs[k]).into() };
                        if p < tm.row_count() {
                            if tm.row_data(p).as_ref() != Some(&r) {
                                tm.set_row_data(p, r);
                            }
                        } else {
                            tm.push(r);
                        }
                    }
                    while tm.row_count() > keys.len() {
                        tm.remove(tm.row_count() - 1);
                    }
                });
                let cols: Vec<CrsCol> = mixer::crs_cols(c)
                    .into_iter()
                    .map(|(k, l, hex)| {
                        let rgb = mixer::hex_rgb(&hex);
                        let (h, s, v) = mixer::rgb_hsv(rgb);
                        CrsCol { key: k.into(), label: l.into(), col: slint::Color::from_rgb_u8(rgb[0], rgb[1], rgb[2]), hex: hex.into(), h: h as f32, s: s as f32, v: v as f32 }
                    })
                    .collect();
                CRS_COLS_MODEL.with(|cm| {
                    if cm.iter().collect::<Vec<_>>() != cols {
                        if cm.row_count() == cols.len() {
                            for (p, r) in cols.into_iter().enumerate() {
                                if cm.row_data(p).as_ref() != Some(&r) {
                                    cm.set_row_data(p, r);
                                }
                            }
                        } else {
                            cm.set_vec(cols);
                        }
                    }
                });
            }
            let pag = if fc >= 0 { m.pagina(fc as usize) } else { None };
            {
                use crate::gruppi::{self, Fonte};
                let c = &m.chans[fc as usize];
                let n = pag.map(|p| p.0).or_else(|| gruppi::PRIMA.iter().position(|k| *k == c.src).map(|k| gruppi::N_PRIMA + k)).unwrap_or(gruppi::N_NIENTE);
                let fonte = Fonte::di(n);
                // tipo per la vista: 0 nessun generatore, 1 pagina Tessuto, 2.. generatori di prima
                let tipo = match fonte { Fonte::Pag(_) => 1, Fonte::Prima(_) => (n - gruppi::N_PRIMA) as i32 + 2, Fonte::Niente => 0 };
                let prima = PAG_NOW.with(|p| p.replace(n));
                if prima != n {
                    match pag { Some((_, pg)) => pag_page(&g, pg), None => prima_page(&g, fonte.key()) }
                    g.set_pag_tipo(tipo);
                    // la scheda aperta resta, se c'e' anche qui; da un video a un generatore si apre il generatore
                    let tab = g.get_pag_tab();
                    g.set_pag_tab(match tipo {
                        0 if tab < 2 || tab == 4 => 3,
                        // da qualcosa senza manopole a un Tessuto: Suona; fra due Tessuti resta la scheda di prima
                        1 | 3 if tab == 4 || (tab == 0 && !gaia_link::manopole::ha(Fonte::di(prima).key())) || (tab == 3 && prima == gruppi::N_NIENTE) => 4,
                        _ if tab == 4 => 0,
                        1 | 5 if tab == 1 => 1,
                        1.. if tab == 1 || (tab == 3 && prima == gruppi::N_NIENTE) => 0,
                        _ => tab,
                    });
                }
                g.set_rampa_index(m.rampa as i32);
                g.set_rampa_manca(c.ramp.filter(|x| *x > 0.0).map(|x| if x < 10.0 { format!("{x:.1} s") } else { format!("{x:.0} s") }).unwrap_or_default().into());
                if tipo == 0 { g.set_pag_title(mixer::src_label(&c.src).into()); }
                let v: &[f64] = match (pag, fonte.key()) {
                    (Some((n, _)), _) => &c.pag[n].v,
                    (_, "spectra") => &c.spx,
                    (_, "tessuto") => &c.tes,
                    (_, "corde") => &c.cde,
                    (_, "creste") => &c.crs,
                    _ => &[],
                };
                schede_sync(&g, fonte, n, fc, v);
                man_sync(&g, fonte, m.man(fc as usize));
            }
            if let Some((n, pg)) = pag {
                let c = &m.chans[fc as usize].pag[n];
                // frasi e parole: si riscrivono solo se diverse, cosi' il cursore resta dov'e' mentre si scrive
                let t = |k: usize| SharedString::from(c.testi.get(k).map_or("", |t| t.as_str()));
                g.set_pag_testi(pg.testi.len() >= 2);
                let grp = crate::gruppi::di(pg.key).iter().position(|x| x.0 == "Nutrimento").filter(|_| pg.testi.len() == 1);
                g.set_pag_scritta_grp(grp.map_or(-1, |x| x as i32 + 2));
                if g.get_pag_frasi() != t(0) { g.set_pag_frasi(t(0)); }
                if g.get_pag_parole() != t(1) { g.set_pag_parole(t(1)); }
                g.set_pag_file(std::path::Path::new(t(2).as_str()).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default().into());
                let b = g.get_pag_bank().clamp(0, 1) as usize;
                let cols: Vec<CrsCol> = (0..pg.cols.len())
                    .map(|n| {
                        let hex = c.cols[b * pg.cols.len() + n].clone();
                        let rgb = mixer::hex_rgb(&hex);
                        let (h, s, v) = mixer::rgb_hsv(rgb);
                        let key = format!("{}{n}", if b == 0 { "a" } else { "b" });
                        CrsCol { key: key.into(), label: pg.cols[n].into(), col: slint::Color::from_rgb_u8(rgb[0], rgb[1], rgb[2]), hex: hex.into(), h: h as f32, s: s as f32, v: v as f32 }
                    })
                    .collect();
                PAG_COLS_MODEL.with(|cm| {
                    if cm.row_count() == cols.len() {
                        for (p, r) in cols.into_iter().enumerate() {
                            if cm.row_data(p).as_ref() != Some(&r) {
                                cm.set_row_data(p, r);
                            }
                        }
                    } else {
                        cm.set_vec(cols);
                    }
                });
            }
            g.set_fx_mod(m.fx_mod(g.get_fx_ch().max(0) as usize).join(", ").into());
            FX_MODEL.with(|fm| {
                for (k, f) in mixer::FX.iter().enumerate() {
                    let r = FxRow { label: f.1.into(), lo: f.2 as f32, hi: f.3 as f32, home: f.4 as f32, value: vals[k] as f32, text: mixer::fx_text(k, vals[k]).into() };
                    if k < fm.row_count() {
                        if fm.row_data(k).as_ref() != Some(&r) {
                            fm.set_row_data(k, r);
                        }
                    } else {
                        fm.push(r);
                    }
                }
            });
        }
        g.set_xf(m.xf as f32);
        g.set_bus_usati(m.chans.iter().any(|c| !matches!(c.src.as_str(), "" | "none") && (c.bus == "A" || c.bus == "B")));
        g.set_xf_fading(m.xf_to.is_some());
        g.set_master(m.master as f32);
        g.set_prog_ok(m.prog_ok);
        g.set_prog_n(m.prog_n() as i32);
        g.set_prog_giu(m.prog_giu as f32);
        g.set_prog_dir(m.prog[mixer::PROG_MODO] as i32);
        g.set_prog_uni(m.prog[mixer::PROG_MODO + 1] as i32);
        g.set_prog_nero(m.prog[mixer::PROG_MODO + 2] > 0.5);
        let fin = if m.prog[mixer::PROG_MODO] == 3.0 { mixer::PROG_MODO } else { mixer::PROG_SHIFT };
        PROG_MODEL.with(|pm| common::model_sync(pm, mixer::PROG[..fin].iter().zip(m.prog).enumerate()
            .map(|(k, (f, v))| FxRow { label: f.1.into(), lo: f.2 as f32, hi: f.3 as f32, home: f.4 as f32, value: v as f32, text: mixer::prog_text(k, v).into() }).collect()));
        g.set_master_fading(m.master_to.is_some());
        g.set_blackout(m.blackout);
        g.set_web(m.web);
        g.set_fade_time(m.fade_time as f32);
    });
    if crate::bins::on() {
        crate::bins::refresh(ui);
    }
}

/// motore scollegato o spento: monitor e miniature neri (niente ultima immagine ferma che sembra in onda)
pub fn blank(ui: &AppWindow) {
    let g = ui.global::<Mix>();
    g.set_has_pgm(false);
    g.set_has_a(false);
    g.set_has_b(false);
    THUMBS.with(|t| t.borrow_mut().clear());
    refresh(ui);
}

/// la miniatura del canale si rifa' (sorgente cambiata)
pub fn forget_thumb(i: usize) {
    THUMBS.with(|t| t.borrow_mut().remove(&i));
}

/// anteprima arrivata: monitor del mixer o miniatura di un canale
pub fn preview(ui: &AppWindow, key: &str, w: usize, h: usize, rgba: &[u8]) {
    let g = ui.global::<Mix>();
    let im = || common::img(rgba.to_vec(), w, h);
    match key {
        "pgm" => {
            g.set_pgm(im());
            g.set_has_pgm(true);
        }
        "A" => {
            g.set_bus_a(im());
            g.set_has_a(true);
        }
        "B" => {
            g.set_bus_b(im());
            g.set_has_b(true);
        }
        k => {
            let Some(i) = k.strip_prefix('c').and_then(|n| n.parse::<usize>().ok()) else { return };
            let image = im();
            if let Some(src) = SNAP_ASK.with(|a| a.borrow().get(&i).cloned()) {
                SNAPS.with(|s| s.borrow_mut().insert(i, (src, Instant::now())));
            }
            THUMBS.with(|t| t.borrow_mut().insert(i, image.clone()));
            CH_MODEL.with(|cm| {
                if let Some(mut r) = cm.row_data(i) {
                    r.thumb = image;
                    r.has_thumb = with(|m| m.chans.get(i).is_some_and(|c| !matches!(c.src.as_str(), "" | "none")));
                    cm.set_row_data(i, r);
                }
            });
        }
    }
}

// ---------- per i controller MIDI (midi.rs) ----------

/// cursore n fra quelli che si vedono nel pannello FX: canale, posizione, corsa, valore, effetto del canale
pub fn cursore(ui: &AppWindow, n: usize) -> Option<(usize, usize, f64, f64, f64, bool)> {
    let g = ui.global::<Mix>();
    let c = usize::try_from(g.get_fx_ch()).ok()?;
    let tab = g.get_pag_tab();
    if tab == 4 { return None; } // le manopole: midi.rs, Vera::vero
    if tab == 3 {
        let f = mixer::FX.get(n)?;
        return Some((c, n, f.2, f.3, with(|m| m.chans.get(c).map(|x| x.fx[n]))?, true));
    }
    let r = CELLS.with(|x| x[tab.clamp(0, 2) as usize].row_data(n))?;
    Some((c, r.i as usize, r.lo as f64, r.hi as f64, r.value as f64, false))
}

/// generatore del canale coi valori dei suoi cursori
pub fn valori(c: usize) -> Option<(crate::gruppi::Fonte, Vec<f64>)> {
    use crate::gruppi::{self, Fonte};
    with(|m| {
        let x = m.chans.get(c)?;
        if let Some((n, _)) = m.pagina(c) { return Some((Fonte::di(n), x.pag[n].v.clone())); }
        let k = gruppi::PRIMA.iter().position(|k| *k == x.src)?;
        let v = match k { 0 => x.spx.to_vec(), 1 => x.tes.to_vec(), 2 => x.cde.to_vec(), _ => x.crs.to_vec() };
        Some((Fonte::di(gruppi::N_PRIMA + k), v))
    })
}

/// casuale (0), quello di prima (-1) o quello dopo (1): gli stessi pulsanti del pannello
pub fn casuale(ui: &AppWindow, c: usize, d: i32) {
    use crate::gruppi::Fonte;
    let Some((f, _)) = valori(c) else { return };
    let (g, i) = (ui.global::<Mix>(), c as i32);
    match (f, d) {
        (Fonte::Pag(p), 0) => if let Some(k) = p.act.iter().position(|a| a.0.starts_with("Casuale")) { g.invoke_pag_act(i, k as i32) },
        (Fonte::Pag(_), _) => g.invoke_pag_hist(i, (d > 0) as i32),
        (Fonte::Prima("tessuto"), _) => g.invoke_pag_act(i, match d { 0 => 0, 1 => 2, _ => 1 }),
        (Fonte::Prima("corde"), 0) => if let Some(k) = mixer::CDE_MIX.iter().position(|x| x.1 == "caso") { g.invoke_pag_act(i, k as i32) },
        (Fonte::Prima("creste"), 0) => g.invoke_pag_act(i, mixer::CRS_ACT.len() as i32 - 1),
        _ => {}
    }
}

/// il generatore del canale ha casuale e preset? (per i LED: senza leggere i file)
pub fn ha_casuale(c: usize) -> bool {
    with(|m| m.chans.get(c).is_some_and(|x| crate::pagina::di(&x.src).is_some() || ["tessuto", "creste", "corde"].contains(&x.src.as_str())))
}

/// preset del generatore del canale: chiave e nomi
pub fn preset_nomi(c: usize) -> Option<(String, Vec<String>)> {
    let src = with(|m| m.chans.get(c).map(|x| x.src.clone()))?;
    if let Some(k) = crate::pagina::di(&src) { return Some((src, crate::pagina::PAGINE[k].names())); }
    match src.as_str() {
        "tessuto" => Some((src, crate::preset_web::tes_nomi())),
        "creste" => Some((src, crate::crs_preset::names())),
        "corde" => Some((src, vec![])),
        _ => None,
    }
}

/// comando del mixer: aggiorna lo stato qui, lo manda al motore, ridisegna
fn mix_act(w: &slint::Weak<AppWindow>, f: impl FnOnce(&mut Mixer) -> Option<Value>) {
    let msg = MIX.with(|m| f(&mut m.borrow_mut()));
    if let Some(v) = msg {
        engine::send(v);
    }
    if let Some(ui) = w.upgrade() {
        refresh(&ui);
    }
}

/// il bpm della griglia al mixer, per le rampe in battute
pub fn tempo() { let b = crate::vj::bpm(); MIX.with(|m| m.borrow_mut().bpm = b); }

/// callback del mixer (global Mix)
pub fn wire(ui: &AppWindow, bridge: String) {
    let g = ui.global::<Mix>();
    let w = ui.as_weak();
    g.set_chans(CH_MODEL.with(|cm| ModelRc::from(cm.clone())));
    g.set_trans_opts(ModelRc::new(VecModel::from(mixer::TRANS.iter().map(|t| SharedString::from(t.1)).collect::<Vec<_>>())));
    g.set_blend_opts(ModelRc::new(VecModel::from(mixer::BLENDS.iter().map(|t| SharedString::from(t.1)).collect::<Vec<_>>())));
    g.set_fit_opts(ModelRc::new(VecModel::from(mixer::FITS.iter().map(|t| SharedString::from(t.1)).collect::<Vec<_>>())));
    g.on_fader({
        let w = w.clone();
        move |i, v| mix_act(&w, |m| m.set_fader(i as usize, v as f64))
    });
    g.on_auto({
        let w = w.clone();
        move |i| mix_act(&w, |m| m.auto_ch(i as usize))
    });
    g.on_bus({
        let w = w.clone();
        move |i, b| mix_act(&w, |m| m.set_ch(i as usize, "bus", json!(b.as_str())))
    });
    g.on_blend({
        let w = w.clone();
        move |i, k| {
            mix_act(&w, |m| m.set_ch(i as usize, "blend", json!(mixer::BLENDS.get(k.max(0) as usize)?.0)));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_fit({
        let w = w.clone();
        move |i, k| {
            mix_act(&w, |m| m.set_ch(i as usize, "fit", json!(mixer::FITS.get(k.max(0) as usize)?.0)));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_toggle_loop({
        let w = w.clone();
        move |i| {
            mix_act(&w, |m| {
                let l = !m.chans.get(i as usize)?.looping;
                m.set_ch(i as usize, "loop", json!(l))
            })
        }
    });
    g.on_hue({
        let w = w.clone();
        move |i, v| mix_act(&w, |m| m.set_ch(i as usize, "hue", json!(v.round())))
    });
    g.on_open_pick({
        let w = w.clone();
        let bridge = bridge.clone();
        move |i| {
            let Some(ui) = w.upgrade() else { return };
            ui.global::<Mix>().set_pick_ch(i);
            ui.global::<Mix>().set_sel_ch(i);
            sources::pick_refresh(&ui);
            // la cartella si rilegge se e' vecchia di 15 s (come la Regia web)
            if sources::with(|s| s.loaded.is_none_or(|t| t.elapsed() > Duration::from_secs(15))) {
                sources::fetch_files(bridge.clone(), w.clone());
            }
        }
    });
    g.on_reload_files({
        let w = w.clone();
        let bridge = bridge.clone();
        move || sources::fetch_files(bridge.clone(), w.clone())
    });
    g.on_filter({
        let w = w.clone();
        move |t| {
            sources::with(|s| s.filter = t.to_string());
            if let Some(ui) = w.upgrade() {
                sources::pick_refresh(&ui);
            }
        }
    });
    g.on_browse({
        let w = w.clone();
        let bridge = bridge.clone();
        move |p| sources::fetch_browse(bridge.clone(), p.to_string(), w.clone())
    });
    g.on_browse_open({
        let w = w.clone();
        let bridge = bridge.clone();
        move || {
            let p = sources::with(|s| s.browse_path.clone());
            sources::fetch_browse(bridge.clone(), p, w.clone())
        }
    });
    g.on_browse_up({
        let w = w.clone();
        let bridge = bridge.clone();
        move || {
            let up = sources::with(|s| s.browse_parent.clone()).unwrap_or_default();
            sources::fetch_browse(bridge.clone(), up, w.clone())
        }
    });
    g.on_browse_add_root({
        let w = w.clone();
        let bridge = bridge.clone();
        move || sources::add_root(bridge.clone(), w.clone())
    });
    g.on_pick({
        let w = w.clone();
        let bridge = bridge.clone();
        move |i, k| {
            // sfoglia dischi: una cartella si apre, non va nel canale
            if let Some(p) = k.strip_prefix("dir:") {
                sources::fetch_browse(bridge.clone(), p.to_string(), w.clone());
                return;
            }
            // era per una cella della griglia VJ
            if let Some(ui) = w.upgrade() {
                if crate::vj::scelta(&ui, i, &k) {
                    ui.global::<Mix>().set_pick_ch(-1);
                    ui.invoke_focus_mixer();
                    return;
                }
            }
            mix_act(&w, |m| m.set_ch(i as usize, "src", json!(k.as_str())));
            crate::bins::note_src(i as usize, k.as_str());
            THUMBS.with(|t| t.borrow_mut().remove(&(i as usize)));
            if let Some(ui) = w.upgrade() {
                ui.global::<Mix>().set_pick_ch(-1);
                refresh(&ui);
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_set_xf({
        let w = w.clone();
        move |v| mix_act(&w, |m| Some(m.set_xf(v as f64)))
    });
    g.on_cut({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.cut()))
    });
    g.on_auto_x({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.auto_x()))
    });
    g.set_prog_rows(PROG_MODEL.with(|m| ModelRc::from(m.clone())));
    g.on_set_prog({
        let w = w.clone();
        move |k, v| mix_act(&w, |m| m.set_prog(k.max(0) as usize, v as f64))
    });
    g.on_prog_zero({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.prog_zero()))
    });
    g.on_set_master({
        let w = w.clone();
        move |v| mix_act(&w, |m| Some(m.set_master(v as f64)))
    });
    g.on_ftb({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.ftb()))
    });
    g.on_set_trans({
        let w = w.clone();
        move |t, b| {
            mix_act(&w, |m| Some(m.set_trans(mixer::TRANS.get(t.max(0) as usize)?.0, mixer::BLENDS.get(b.max(0) as usize)?.0)));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.set_fx_rows(FX_MODEL.with(|fm| ModelRc::from(fm.clone())));
    g.set_crs_rows(CRS_MODEL.with(|tm| ModelRc::from(tm.clone())));
    g.set_crs_cols(CRS_COLS_MODEL.with(|tm| ModelRc::from(tm.clone())));
    g.set_pag_cols(PAG_COLS_MODEL.with(|tm| ModelRc::from(tm.clone())));
    CELLS.with(|c| {
        g.set_pag_cells(ModelRc::from(c[0].clone()));
        g.set_pag_col_cells(ModelRc::from(c[1].clone()));
        g.set_pag_aud_cells(ModelRc::from(c[2].clone()));
    });
    g.set_pag_grps(GRPS.with(|m| ModelRc::from(m.clone())));
    // scheda o gruppo aperti: la vista Modificati si rifa' da capo
    g.on_pag_vista({
        let w = w.clone();
        move || { MODIF.with(|m| m.borrow_mut().take()); if let Some(ui) = w.upgrade() { refresh(&ui) } }
    });
    g.on_pag_star({
        let w = w.clone();
        move |k| {
            let p = crate::gruppi::Fonte::di(PAG_NOW.with(|p| p.get()));
            let Some(f) = p.par().get(k.max(0) as usize) else { return };
            let r = STELLE.with(|s| { crate::gruppi::stella(&mut s.borrow_mut(), p.key(), f.0); crate::gruppi::scrivi(&s.borrow()) });
            let Some(ui) = w.upgrade() else { return };
            if let Err(e) = r { crate::common::info(&ui, format!("Preferiti non salvati: {e}")); }
            refresh(&ui);
        }
    });
    // Impara MIDI: questo cursore, sul canale selezionato
    g.on_pag_midi(|k| {
        let p = crate::gruppi::Fonte::di(PAG_NOW.with(|p| p.get()));
        p.par().get(k.max(0) as usize).map_or(String::new(), |f| format!("par:s:{}:{}", p.key(), f.0)).into()
    });
    g.on_fx_midi(|k| mixer::FX.get(k.max(0) as usize).map_or(String::new(), |f| format!("fx:s:{}", f.0)).into());
    g.on_pag_scelte(|k| {
        strs(crate::gruppi::Fonte::di(PAG_NOW.with(|p| p.get())).scelte(k.max(0) as usize))
    });
    g.set_pag_pal_acts(strs(crate::pagina::PAL_ACT));
    g.set_crs_pal(ModelRc::new(VecModel::from(
        mixer::CRS_PAL.iter().map(|h| { let c = mixer::hex_rgb(h); CrsSw { hex: (*h).into(), col: slint::Color::from_rgb_u8(c[0], c[1], c[2]) } }).collect::<Vec<_>>(),
    )));
    g.set_crs_presets(ModelRc::new(VecModel::from(crate::crs_preset::names().into_iter().map(SharedString::from).collect::<Vec<_>>())));
    g.set_crs_acts(ModelRc::new(VecModel::from(mixer::CRS_ACT.iter().map(|p| SharedString::from(*p)).collect::<Vec<_>>())));
    g.set_aud_rows(AUD_MODEL.with(|am| ModelRc::from(am.clone())));
    g.set_aud_band_opts(ModelRc::new(VecModel::from(mixer::ABANDS.iter().map(|b| SharedString::from(b.1)).collect::<Vec<_>>())));
    g.set_txt_font_opts(ModelRc::new(VecModel::from(mixer::TFONTS.iter().map(|x| SharedString::from(*x)).collect::<Vec<_>>())));
    g.set_txt_anim_opts(ModelRc::new(VecModel::from(mixer::TANIM.iter().map(|x| SharedString::from(x.1)).collect::<Vec<_>>())));
    g.set_txt_bg_opts(ModelRc::new(VecModel::from(mixer::TBG.iter().map(|x| SharedString::from(x.1)).collect::<Vec<_>>())));
    g.set_txt_presets(ModelRc::new(VecModel::from(mixer::text_presets().iter().map(|x| SharedString::from(x.0)).collect::<Vec<_>>())));
    g.on_open_txt({
        let w = w.clone();
        move |i| {
            let Some(ui) = w.upgrade() else { return };
            let g = ui.global::<Mix>();
            if g.get_txt_ch() == i {
                g.set_txt_ch(-1);
            } else {
                g.set_fx_ch(-1);
                g.set_txt_ch(i);
                g.set_sel_ch(i);
                // il testo da scrivere si prende solo all'apertura: mentre si scrive non lo riporta indietro lo stato
                let t = MIX.with(|m| m.borrow().chans.get(i.max(0) as usize).and_then(|c| c.txt["t"].as_str().map(String::from)).unwrap_or_default());
                g.set_txt_text(t.into());
            }
            refresh(&ui);
        }
    });
    let txt_send = |w: &slint::Weak<AppWindow>, keys: Value| {
        let Some(ui) = w.upgrade() else { return };
        let i = ui.global::<Mix>().get_txt_ch();
        if i >= 0 {
            mix_act(w, |m| m.set_txt(i as usize, keys));
        }
    };
    g.on_txt_edited({
        let w = w.clone();
        move |t| txt_send(&w, json!({ "t": t.as_str() }))
    });
    g.on_set_txt({
        let w = w.clone();
        move |k, v| txt_send(&w, json!({ k.as_str(): v.as_str() }))
    });
    g.on_set_txt_num({
        let w = w.clone();
        move |k, v| {
            let val = match k.as_str() {
                "anim" => json!(mixer::TANIM.get(v as usize).map(|x| x.0).unwrap_or("none")),
                "bg" => json!(mixer::TBG.get(v as usize).map(|x| x.0).unwrap_or("none")),
                "up" => json!(v > 0.5),
                "w" => json!(v as u32),
                _ => json!((v as f64 * 100.0).round() / 100.0),
            };
            txt_send(&w, json!({ k.as_str(): val }));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_txt_preset({
        let w = w.clone();
        move |k| {
            if let Some((_, keys)) = mixer::text_presets().get(k.max(0) as usize).cloned() {
                txt_send(&w, keys);
            }
        }
    });
    g.on_scene_hit({
        let w = w.clone();
        move |k| {
            mix_act(&w, |m| m.scene_hit(k.max(0) as usize));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_scene_rec_toggle({
        let w = w.clone();
        move || {
            mix_act(&w, |m| {
                m.scene_rec = !m.scene_rec;
                m.scene_clear = false;
                None
            })
        }
    });
    g.on_scene_clear_toggle({
        let w = w.clone();
        move || {
            mix_act(&w, |m| {
                m.scene_clear = !m.scene_clear;
                m.scene_rec = false;
                None
            })
        }
    });
    g.on_set_aud_src({
        let w = w.clone();
        move |k| {
            mix_act(&w, |m| {
                let src = mixer::audio_sources(&m.mics, m.aout.is_object()).get(k.max(0) as usize).map(|x| x.0.clone())?;
                m.set_audio("src", json!(src))
            });
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    // uscita audio (Standalone): scheda, volume, ascolto
    g.on_ao_set_dev({
        let w = w.clone();
        move |k| {
            let dev = with(|m| {
                let devs: Vec<String> = m.aout["devices"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).filter(|d| !d.starts_with("Default ")).map(String::from).collect();
                if k <= 0 { Some(String::new()) } else { devs.get(k as usize - 1).cloned() }
            });
            if let Some(d) = dev {
                crate::engine::send(json!({ "cmd": "aout", "device": d }));
                crate::undo::mark();
            }
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_ao_set_vol(|v| {
        with(|m| m.touch_ao = Some(std::time::Instant::now()));
        crate::engine::send(json!({ "cmd": "aout", "vol": ((v as f64) * 100.0).round() / 100.0 }));
        crate::undo::mark();
    });
    g.on_ao_mon_toggle(|| {
        let mon = with(|m| m.aout["mon"].as_bool()).unwrap_or(true);
        crate::engine::send(json!({ "cmd": "aout", "mon": !mon }));
        crate::undo::mark();
    });
    g.on_con_toggle(|k| {
        let on = with(|m| m.acon[k.as_str()].as_bool()).unwrap_or(false);
        crate::engine::send(json!({ "cmd": "aout", "con": { k.as_str(): !on } }));
        crate::undo::mark();
    });
    g.on_ao_scan(|| {
        crate::engine::send(json!({ "cmd": "aout", "scan": true }));
    });
    g.on_set_audio({
        let w = w.clone();
        move |k, v| mix_act(&w, |m| m.set_audio(k.as_str(), json!((v as f64 * 1000.0).round() / 1000.0)))
    });
    g.on_set_aud_band({
        let w = w.clone();
        move |i, k, b| {
            mix_act(&w, |m| m.set_aud(i.max(0) as usize, k.max(0) as usize, Some(b.max(0) as usize), None));
            if let Some(ui) = w.upgrade() {
                ui.invoke_focus_mixer();
            }
        }
    });
    g.on_set_aud_amount({
        let w = w.clone();
        move |i, k, v| mix_act(&w, |m| m.set_aud(i.max(0) as usize, k.max(0) as usize, None, Some(v as f64)))
    });
    g.on_select_ch({
        let w = w.clone();
        move |i| {
            let Some(ui) = w.upgrade() else { return };
            let g = ui.global::<Mix>();
            g.set_sel_ch(i);
            // effetti o testo aperti passano al canale scelto
            if g.get_fx_ch() >= 0 {
                g.set_fx_ch(i);
            }
            if g.get_txt_ch() >= 0 {
                if MIX.with(|m| m.borrow().chans.get(i.max(0) as usize).is_some_and(|c| c.src == "text")) {
                    g.set_txt_ch(i);
                    let t = MIX.with(|m| m.borrow().chans.get(i.max(0) as usize).and_then(|c| c.txt["t"].as_str().map(String::from)).unwrap_or_default());
                    g.set_txt_text(t.into());
                } else {
                    g.set_txt_ch(-1);
                }
            }
            refresh(&ui);
        }
    });
    g.on_open_fx({
        let w = w.clone();
        move |i| {
            let Some(ui) = w.upgrade() else { return };
            let g = ui.global::<Mix>();
            g.set_fx_ch(if g.get_fx_ch() == i { -1 } else { i });
            g.set_txt_ch(-1);
            if i >= 0 {
                g.set_sel_ch(i);
            }
            refresh(&ui);
        }
    });
    g.on_set_fx({
        let w = w.clone();
        move |i, k, v| mix_act(&w, |m| m.set_fx(i.max(0) as usize, k.max(0) as usize, v as f64))
    });
    g.on_set_crs({
        let w = w.clone();
        // k = riga del pannello: la chiave dipende da sorgente e forma del canale
        move |i, k, v| {
            mix_act(&w, |m| {
                let i = i.max(0) as usize;
                let c = m.chans.get(i)?;
                let key = *mixer::crs_keys(c.src == "creste", &c.crs).get(k.max(0) as usize)?;
                m.set_crs(i, key, v as f64)
            })
        }
    });
    // preset delle Creste: 0 richiama, 1 salva col nome, 2 elimina, 3 importa un file
    g.on_crs_preset({
        let w = w.clone();
        move |i, a, idx, name| {
            let i = i.max(0) as usize;
            let names = crate::crs_preset::names();
            let picked = names.get(idx.max(0) as usize).cloned();
            let say = |m: String| if let Some(ui) = w.upgrade() { crate::common::info(&ui, m) };
            let list = |w: &slint::Weak<AppWindow>| if let Some(ui) = w.upgrade() {
                ui.global::<Mix>().set_crs_presets(ModelRc::new(VecModel::from(crate::crs_preset::names().into_iter().map(SharedString::from).collect::<Vec<_>>())));
            };
            match a {
                0 => {
                    let Some(p) = picked.as_deref().and_then(crate::crs_preset::get) else { return say("Scegli un preset".into()) };
                    mix_act(&w, |m| m.crs_preset(i, &p));
                    say(format!("Preset «{}» su CH{}", picked.unwrap_or_default(), i + 1));
                }
                1 => {
                    let snap = MIX.with(|m| m.borrow().crs_snapshot(i));
                    let Some(s) = snap else { return };
                    match crate::crs_preset::save(&name, &s) {
                        Ok(()) => { list(&w); say(format!("Preset «{}» salvato", name.trim())); }
                        Err(e) => say(format!("Preset non salvato: {e}")),
                    }
                }
                2 => {
                    let Some(n) = picked else { return };
                    match crate::crs_preset::delete(&n) {
                        Ok(()) => { list(&w); say(format!("Preset «{n}» eliminato")); }
                        Err(e) => say(format!("Preset non eliminato: {e}")),
                    }
                }
                3 => {
                    let w = w.clone();
                    std::thread::spawn(move || {
                        let Some(f) = rfd::FileDialog::new().set_title("Preset Creste (JSON della pagina o della Regia)").add_filter("JSON", &["json"]).pick_file() else { return };
                        let r = std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| crate::crs_preset::import(&t));
                        let _ = w.clone().upgrade_in_event_loop(move |ui| {
                            ui.global::<Mix>().set_crs_presets(ModelRc::new(VecModel::from(crate::crs_preset::names().into_iter().map(SharedString::from).collect::<Vec<_>>())));
                            crate::common::info(&ui, match r { Ok(n) => format!("Preset importati: {n}"), Err(e) => format!("Import non riuscito: {e}") });
                        });
                    });
                }
                _ => {}
            }
        }
    });
    g.on_crs_color({
        let w = w.clone();
        move |i, key, hex| mix_act(&w, |m| m.crs_color(i.max(0) as usize, &key, &hex))
    });
    g.on_crs_hsv({
        let w = w.clone();
        move |i, key, h, s, v| mix_act(&w, |m| m.crs_color(i.max(0) as usize, &key, &mixer::hsv_hex(h as f64, s as f64, v as f64)))
    });
    g.on_crs_act({
        let w = w.clone();
        move |i, a| mix_act(&w, |m| m.crs_act(i.max(0) as usize, a.max(0) as usize))
    });
    g.set_man_cells(MAN.with(|m| ModelRc::from(m.clone())));
    g.on_man_set({
        let w = w.clone();
        move |i, k, v| { crate::vj::a_mano(i); tempo(); mix_act(&w, |m| m.man_set(i.max(0) as usize, k.max(0) as usize, v as f64)) }
    });
    g.set_rampa_opts(ModelRc::from(std::rc::Rc::new(VecModel::from(mixer::RAMPE.iter().map(|x| x.0.into()).collect::<Vec<slint::SharedString>>()))));
    g.on_set_rampa({
        let w = w.clone();
        move |k| { MIX.with(|m| m.borrow_mut().rampa = (k.max(0) as usize).min(mixer::RAMPE.len() - 1)); if let Some(ui) = w.upgrade() { refresh(&ui); } }
    });
    g.on_rampa_stop({
        let w = w.clone();
        move |i| mix_act(&w, |m| m.man_ferma(i.max(0) as usize))
    });
    g.on_man_centro({
        let w = w.clone();
        move |i| { crate::vj::a_mano(i); tempo(); for v in MIX.with(|m| m.borrow_mut().man_centro(i.max(0) as usize)) { mix_act(&w, |_| Some(v)); } }
    });
    g.on_set_pag({
        let w = w.clone();
        move |i, k, v| { crate::vj::a_mano(i); mix_act(&w, |m| {
            let (i, k, v) = (i.max(0) as usize, k.max(0) as usize, v as f64);
            match m.chans.get(i)?.src.as_str() {
                "spectra" => m.set_spx(i, k, v),
                "tessuto" => m.set_tes(i, k, v),
                "corde" => m.set_cde(i, k, v),
                "creste" => m.set_crs(i, k, v),
                _ => m.set_pag(i, k, v),
            }
        }) }
    });
    g.on_pag_act({
        let w = w.clone();
        move |i, a| {
            let mut say = String::new();
            mix_act(&w, |m| {
                let (i, a) = (i.max(0) as usize, a.max(0) as usize);
                match m.chans.get(i)?.src.as_str() {
                    "tessuto" => { let (v, s) = m.tes_act(i, a); say = s; v }
                    "corde" => m.cde_mix(i, a),
                    "creste" => m.crs_act(i, a),
                    _ => m.pag_act(i, a),
                }
            });
            if let Some(ui) = w.upgrade().filter(|_| !say.is_empty()) { crate::common::info(&ui, say) }
        }
    });
    g.on_pag_hist({
        let w = w.clone();
        move |i, d| {
            let mut say = String::new();
            mix_act(&w, |m| { let (v, s) = m.pag_scorri(i.max(0) as usize, d > 0); say = s; v });
            if let Some(ui) = w.upgrade() { crate::common::info(&ui, say) }
        }
    });
    g.on_pag_pal({
        let w = w.clone();
        move |i, b, a, idx| mix_act(&w, |m| m.pag_pal(i.max(0) as usize, b.max(0) as usize, a.max(0) as usize, idx.max(0) as usize))
    });
    g.on_pag_color({
        let w = w.clone();
        move |i, key, hex| mix_act(&w, |m| m.pag_color(i.max(0) as usize, &key, &hex))
    });
    g.on_pag_hsv({
        let w = w.clone();
        move |i, key, h, s, v| mix_act(&w, |m| m.pag_color(i.max(0) as usize, &key, &mixer::hsv_hex(h as f64, s as f64, v as f64)))
    });
    g.on_pag_bank_changed({
        let w = w.clone();
        move || if let Some(ui) = w.upgrade() { refresh(&ui) }
    });
    g.on_pag_testo({
        let w = w.clone();
        move |i, k, t| mix_act(&w, |m| m.pag_testo(i.max(0) as usize, k.max(0) as usize, &t))
    });
    // 0 frasi da un file .txt, 1 un carattere dell'utente
    g.on_pag_carica({
        let w = w.clone();
        move |i, a| {
            let i = i.max(0) as usize;
            let w = w.clone();
            std::thread::spawn(move || {
                let d = rfd::FileDialog::new();
                let d = if a == 0 { d.set_title("Frasi (una per riga)").add_filter("Testo", &["txt"]) } else { d.set_title("Carattere per i testi").add_filter("Carattere", &["ttf", "otf"]) };
                let Some(f) = d.pick_file() else { return };
                let letto = if a == 0 { std::fs::read(&f).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()).map_err(|e| e.to_string()) } else { Ok(f.to_string_lossy().to_string()) };
                let nome = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let _ = w.clone().upgrade_in_event_loop(move |ui| {
                    let say = match letto {
                        Err(e) => format!("File non letto: {e}"),
                        Ok(t) if a == 0 => { mix_act(&w, |m| m.pag_testo(i, 0, &t)); format!("Frasi da {nome} su CH{}", i + 1) }
                        Ok(t) => { mix_act(&w, |m| m.pag_testo(i, 2, &t)); mix_act(&w, |m| m.pag_font(i)); format!("Carattere {nome} su CH{}", i + 1) }
                    };
                    crate::common::info(&ui, say);
                });
            });
        }
    });
    // preset della pagina: 0 richiama, 1 salva col nome, 2 elimina, 3 importa un file
    g.on_pag_preset({
        let w = w.clone();
        move |i, a, idx, name| {
            tempo();
            let i = i.max(0) as usize;
            let say = |m: String| if let Some(ui) = w.upgrade() { crate::common::info(&ui, m) };
            // il primo Tessuto: i suoi preset stanno in preset_web.rs
            if a != 3 && MIX.with(|m| m.borrow().chans.get(i).is_some_and(|c| c.src == "tessuto")) {
                use crate::preset_web as pw;
                let picked = pw::tes_nomi().get(idx.max(0) as usize).cloned();
                match a {
                    0 => {
                        let Some(p) = picked.as_deref().and_then(pw::tes_get) else { return say("Scegli un preset".into()) };
                        mix_act(&w, |m| m.tes_preset(i, &p));
                        say(format!("Preset «{}» su CH{}", picked.unwrap_or_default(), i + 1));
                    }
                    1 => {
                        let Some(s) = MIX.with(|m| m.borrow().tes_look(i)) else { return };
                        match pw::tes_salva(&name, &s) { Ok(()) => say(format!("Preset «{}» salvato", name.trim())), Err(e) => say(format!("Preset non salvato: {e}")) }
                    }
                    _ => {
                        let Some(n) = picked else { return };
                        match pw::tes_elimina(&n) { Ok(()) => say(format!("Preset «{n}» eliminato")), Err(e) => say(format!("Preset non eliminato: {e}")) }
                    }
                }
                if a != 0 { if let Some(ui) = w.upgrade() { ui.global::<Mix>().set_pag_presets(strs(pw::tes_nomi())); } }
                return;
            }
            // importa: qualunque pannello, ogni preset va al suo Tessuto
            if a == 3 {
                let Some(src) = MIX.with(|m| m.borrow().chans.get(i).map(|c| c.src.clone())) else { return };
                let w = w.clone();
                std::thread::spawn(move || {
                    let Some(f) = rfd::FileDialog::new().set_title("Preset dei Tessuti (esportati dalla Regia web o dalla Regia) o un set della Regia web").add_filter("JSON", &["json"]).pick_file() else { return };
                    let r = std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| crate::preset_web::importa(&t, &src));
                    let _ = w.upgrade_in_event_loop(move |ui| {
                        // il pannello puo' essere cambiato mentre si sceglieva il file
                        let g = ui.global::<Mix>();
                        if let Some((k, n)) = usize::try_from(g.get_fx_ch()).ok().and_then(preset_nomi) {
                            if k == "tessuto" || crate::pagina::di(&k).is_some() { g.set_pag_presets(strs(n)); }
                        }
                        let titolo = crate::pagina::di(&src).map_or("Tessuto", |k| crate::pagina::PAGINE[k].title);
                        crate::common::info(&ui, match r { Ok(v) => crate::preset_web::detto(&v, titolo), Err(e) => format!("Import non riuscito: {e}") });
                    });
                });
                return;
            }
            let Some((_, pg)) = MIX.with(|m| m.borrow().pagina(i)) else { return };
            let names = pg.names();
            let picked = names.get(idx.max(0) as usize).cloned();
            let list = |w: &slint::Weak<AppWindow>| if let Some(ui) = w.upgrade() {
                ui.global::<Mix>().set_pag_presets(strs(pg.names()));
            };
            match a {
                0 => {
                    let Some(p) = picked.as_deref().and_then(|n| pg.get(n)) else { return say("Scegli un preset".into()) };
                    mix_act(&w, |m| m.pag_preset(i, &p));
                    say(format!("Preset «{}» su CH{}", picked.unwrap_or_default(), i + 1));
                }
                1 => {
                    let snap = MIX.with(|m| m.borrow().pag_snapshot(i));
                    let Some(s) = snap else { return };
                    match pg.save(&name, &s) {
                        Ok(()) => { list(&w); say(format!("Preset «{}» salvato", name.trim())); }
                        Err(e) => say(format!("Preset non salvato: {e}")),
                    }
                }
                2 => {
                    let Some(n) = picked else { return };
                    match pg.delete(&n) {
                        Ok(()) => { list(&w); say(format!("Preset «{n}» eliminato")); }
                        Err(e) => say(format!("Preset non eliminato: {e}")),
                    }
                }
                _ => {}
            }
        }
    });
    g.on_fx_reset({
        let w = w.clone();
        move |i| mix_act(&w, |m| m.fx_reset(i.max(0) as usize))
    });
    g.on_set_res({
        move |w, h| {
            engine::send(json!({"cmd": "regia.model", "res": {"w": w, "h": h}}));
        }
    });
    g.on_set_fade({
        let w = w.clone();
        move |v| {
            mix_act(&w, |m| {
                m.fade_time = ((v as f64).clamp(0.0, 60.0) * 10.0).round() / 10.0;
                None
            })
        }
    });
    g.on_add_ch({
        let w = w.clone();
        move || mix_act(&w, |m| Some(m.count(m.chans.len() + 1)))
    });
    g.on_del_ch({
        let w = w.clone();
        move || {
            mix_act(&w, |m| Some(m.count(m.chans.len().saturating_sub(1))));
            THUMBS.with(|t| {
                let n = MIX.with(|m| m.borrow().chans.len());
                t.borrow_mut().retain(|k, _| *k < n);
            });
        }
    });
    g.on_blackout_off({
        let w = w.clone();
        move || mix_act(&w, |_| Some(json!({ "cmd": "blackout", "on": false })))
    });
    ui.on_mix_key({
        let w = w.clone();
        move |k| {
            if let Ok(n) = k.parse::<usize>() {
                mix_act(&w, |m| m.auto_ch(n.checked_sub(1)?));
            }
        }
    });
}
