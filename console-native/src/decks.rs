//! Disegno dei deck a 60 fps (dettaglio che scorre, fase, hot cue) e stato del motore
//! sull'interfaccia (apply). Nel thread dell'interfaccia.

use crate::*;
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

/// quello che serve al thread dell'interfaccia per disegnare il dettaglio a 60 fps
pub(crate) struct Render {
    pub(crate) data: Option<Arc<library::Loaded>>,
    pub(crate) overview: Image,
    /// ultima posizione del motore, quando e' arrivata, a che velocita'
    pub(crate) pos: f64,
    pub(crate) rate: f64,
    pub(crate) playing: bool,
    pub(crate) at: Instant,
    /// posizione mostrata: segue quella stimata senza scatti (gli stati arrivano a intervalli irregolari)
    pub(crate) disp: f64,
    pub(crate) last_frame: Instant,
    pub(crate) cue: f64,
    pub(crate) hot: Vec<f64>,
    pub(crate) zoom: usize,
    pub(crate) trim_ms: f64,
    /// trascinamento del dettaglio: posizione di partenza e ultima mandata
    pub(crate) scrub: Option<(f64, f64)>,
    /// ultimo disegno: (pixel della testina, zoom, larghezza, altezza, versione, tacche); uguale = non si ridisegna
    pub(crate) drawn: Option<(i64, usize, usize, usize, u64, i64)>,
    /// cambia con traccia, cue e hot cue: obbliga a ridisegnare
    pub(crate) rev: u64,
    /// fase mostrata (smorzata, come la lancetta della Plancia)
    pub(crate) ph_show: Option<f64>,
    /// battiti battuti con TAP (correzione della griglia)
    pub(crate) taps: Vec<Instant>,
}

impl Render {
    pub(crate) fn new() -> Self {
        let now = Instant::now();
        Render { data: None, overview: Image::default(), pos: 0.0, rate: 1.0, playing: false, at: now, disp: 0.0, last_frame: now, cue: 0.0, hot: Vec::new(), zoom: ZOOM_HOME, trim_ms: 0.0, scrub: None, drawn: None, rev: 0, ph_show: None, taps: Vec::new() }
    }
    /// posizione adesso secondo il motore: l'ultima piu' il tempo passato, se suona
    pub(crate) fn target(&self) -> f64 {
        if let Some((_, p)) = self.scrub {
            return p;
        }
        if self.playing { self.pos + self.at.elapsed().as_secs_f64().min(0.25) * self.rate } else { self.pos }
    }
    /// un passo della posizione mostrata: avanza alla velocita' del deck e corregge piano lo scarto
    pub(crate) fn step(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        let target = self.target();
        if !self.playing || self.scrub.is_some() {
            self.disp = target;
            return;
        }
        let pred = self.disp + dt * self.rate;
        let err = target - pred;
        self.disp = if err.abs() > 0.08 { target } else { pred + err * 0.1 };
    }
    pub(crate) fn period(&self) -> Option<f64> {
        self.data.as_ref().filter(|l| l.track.bpm > 0.0).map(|l| 60.0 / l.track.bpm)
    }
    pub(crate) fn grid_ok(&self) -> bool {
        self.data.as_ref().is_some_and(|l| l.grid_ok && l.track.bpm > 0.0)
    }
    /// battito nella battuta (0-3) alla testina; -1 senza griglia
    pub(crate) fn beat_in_bar(&self) -> i32 {
        match (self.period(), &self.data) {
            (Some(p), Some(l)) if self.grid_ok() => (((self.disp - l.first_beat) / p + 1e-6).floor() as i64).rem_euclid(4) as i32,
            _ => -1,
        }
    }
}

/// scarto di fase vero dall'altro deck in onda, in ms di traccia (+ = questo deck in anticipo),
/// come la Plancia (auPhaseMs): anche a tempo meta'/doppio. None = niente da confrontare
pub(crate) fn phase_ms(d: &Render, m: &Render) -> Option<f64> {
    if !d.playing || !m.playing || !d.grid_ok() || !m.grid_ok() {
        return None;
    }
    let (ld, lm) = (d.data.as_ref()?, m.data.as_ref()?);
    let (pd, pm) = (60.0 / ld.track.bpm, 60.0 / lm.track.bpm);
    let f = (lm.track.bpm * m.rate) / (ld.track.bpm * d.rate).max(1e-9);
    let f = [0.5, 1.0, 2.0].into_iter().fold(1.0f64, |a, b| if (b - f).abs() < (a - f).abs() { b } else { a });
    let mut g = (m.disp - lm.first_beat) / pm / f - (d.disp - ld.first_beat) / pd;
    g -= g.round();
    Some(-g * pd * 1000.0)
}

thread_local! {
    /// stato del disegno dei deck, nel thread dell'interfaccia (Image non passa fra thread)
    pub(crate) static RENDER: RefCell<[Render; 2]> = RefCell::new([Render::new(), Render::new()]);
    /// hot cue gia' cancellati dalla pressione lunga: al rilascio non si salta
    pub(crate) static FIRED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// liste degli hot cue dei deck: sempre le stesse, si cambiano solo i valori. Una lista nuova a
    /// ogni stato ricreava i pulsanti sotto il dito (15 volte al secondo) e la pressione lunga non finiva mai
    pub(crate) static HOT_MODELS: [(Rc<VecModel<bool>>, Rc<VecModel<f32>>); 2] = std::array::from_fn(|_| (Rc::new(VecModel::from(vec![false; 8])), Rc::new(VecModel::from(vec![-1.0f32; 8]))));
}

/// un frame: posizioni mostrate, fase, dettaglio dei due deck (solo se si e' mosso qualcosa)
pub(crate) fn frame(ui: &AppWindow) {
    let scale = ui.window().scale_factor();
    let w = ((ui.get_detail_width() * scale) as usize).clamp(64, 4096);
    let h = ((ui.get_detail_height() * scale) as usize).clamp(16, 400);
    RENDER.with(|r| {
        let mut r = r.borrow_mut();
        r[0].step();
        r[1].step();
        let raw = [phase_ms(&r[0], &r[1]), phase_ms(&r[1], &r[0])];
        let beats = [r[0].beat_in_bar(), r[1].beat_in_bar()];
        for k in 0..2 {
            // lancetta della fase smorzata (salti oltre 15 ms: subito)
            let ph = raw[k].map(|v| match r[k].ph_show {
                Some(s) if (v - s).abs() <= 15.0 => s + (v - s) * 0.2,
                _ => v,
            });
            r[k].ph_show = ph;
            let o = 1 - k;
            let pv = PhaseView {
                valid: ph.is_some(),
                ms: ph.unwrap_or(0.0) as f32,
                beat: beats[k],
                other_beat: if r[o].playing { beats[o] } else { -1 },
                playing: r[k].playing,
            };
            if k == 0 { ui.set_phase_a(pv) } else { ui.set_phase_b(pv) }
        }
        // nella lista lunga il dettaglio non si vede: non si disegna
        for k in 0..if ui.get_long_list() { 0 } else { 2 } {
            let d = &r[k];
            let span = ZOOMS[d.zoom] * d.rate.max(0.1); // secondi di traccia = secondi veri x velocita'
            let ticks = r[k].ph_show.map(|ms| ms / 1000.0);
            let key = ((d.disp * w as f64 / span).round() as i64, d.zoom, w, h, d.rev, ticks.map(|t| (t * 2000.0) as i64).unwrap_or(i64::MIN));
            if d.drawn == Some(key) {
                continue;
            }
            let image = match &d.data {
                Some(l) => {
                    let pt = points::di(&l.track.id).and_then(|p| p.pt).map(|p| p.map(|(t, da)| (t, points::COL_PUNTO[da])));
                    let c = library::DetailCtx { pt, l, pos: d.disp, span, bpm: l.track.bpm, cue: d.cue, hot: &d.hot, head: HEAD[k], ticks };
                    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
                    library::detail_into(&c, w, h, buf.make_mut_bytes());
                    Image::from_rgba8(buf)
                }
                None => Image::default(),
            };
            r[k].drawn = Some(key);
            if k == 0 { ui.set_detail_a(image) } else { ui.set_detail_b(image) }
        }
    });
}

/// traccia intera di un deck, con le sezioni e i punti del brano se la Plancia li ha dati
fn panoramica(l: &library::Loaded, k: usize) -> Image {
    let mut px = library::overview_rgba(l, WAVE_W, WAVE_H, HEAD[k]);
    if let Some(p) = points::di(&l.track.id) {
        points::sulla_panoramica(&mut px, WAVE_W, WAVE_H, l.track.seconds, &p);
    }
    img(&px, WAVE_W, WAVE_H)
}

/// vista della forma d'onda cambiata: panoramiche rifatte e dettaglio ridisegnato al prossimo frame
pub(crate) fn redraw_waves(ui: &AppWindow) {
    RENDER.with(|r| {
        let mut r = r.borrow_mut();
        for (k, rd) in r.iter_mut().enumerate() {
            rd.rev += 1;
            rd.drawn = None;
            rd.overview = match &rd.data {
                Some(l) => panoramica(l, k),
                None => Image::default(),
            };
        }
    });
    let (a, b) = RENDER.with(|r| (r.borrow()[0].overview.clone(), r.borrow()[1].overview.clone()));
    let mut da = ui.get_deck_a();
    da.wave = a;
    ui.set_deck_a(da);
    let mut db = ui.get_deck_b();
    db.wave = b;
    ui.set_deck_b(db);
}

/// aggiorna le liste fisse degli hot cue (solo le righe cambiate) e le restituisce
pub(crate) fn hot_model(k: usize, hot: &[bool], frac: &[f32]) -> (ModelRc<bool>, ModelRc<f32>) {
    use slint::Model;
    HOT_MODELS.with(|m| {
        let (h, f) = &m[k];
        for i in 0..8 {
            let (a, b) = (hot.get(i).copied().unwrap_or(false), frac.get(i).copied().unwrap_or(-1.0));
            if h.row_data(i) != Some(a) {
                h.set_row_data(i, a);
            }
            if f.row_data(i) != Some(b) {
                f.set_row_data(i, b);
            }
        }
        (ModelRc::from(h.clone()), ModelRc::from(f.clone()))
    })
}

pub(crate) fn apply(ui: &AppWindow, v: View) {
    // libreria: deck caricati e BPM del master (si ricostruisce solo se cambiano)
    let ids = [v.decks[0].id.clone(), v.decks[1].id.clone()];
    let mb = v.decks.iter().find(|d| d.master && d.loaded).map(|d| (d.bpm_now * 10.0).round() / 10.0).unwrap_or(0.0);
    let mk = v.decks.iter().find(|d| d.master && d.loaded).map(|d| d.camelot.clone()).unwrap_or_default();
    let changed = LIB.with(|l| {
        let mut l = l.borrow_mut();
        let c = l.decks != ids || (l.master_bpm - mb).abs() > 0.05 || l.master_key != mk;
        l.decks = ids;
        l.master_bpm = mb;
        l.master_key = mk;
        c
    });
    let keys = [v.decks[0].camelot.clone(), v.decks[1].camelot.clone()];
    if changed {
        lib_refresh(ui);
    }
    let mut ds = v.decks.into_iter();
    for k in 0..2 {
        let d = ds.next().unwrap_or_default();
        // brano appena caricato (o griglia corretta: i punti stanno sulle battute): sezioni e punti dalla Plancia
        if d.data.is_some() {
            points::chiedi(ui, &d.id);
        }
        let [pt_in, pt_out] = points::tasti(&d.id);
        let wave = RENDER.with(|r| {
            let mut r = r.borrow_mut();
            let rd = &mut r[k];
            if d.cue != rd.cue || d.hot_t != rd.hot {
                rd.rev += 1;
            }
            if let Some(data) = &d.data {
                rd.rev += 1;
                rd.data = data.clone();
                rd.ph_show = None;
                rd.overview = match data {
                    Some(l) => panoramica(l, k),
                    None => Image::default(),
                };
            }
            rd.pos = d.pos;
            rd.rate = d.rate;
            rd.playing = d.playing && !d.scrub;
            rd.at = Instant::now();
            rd.cue = d.cue;
            rd.hot = d.hot_t.clone();
            rd.trim_ms = d.trim_ms;
            rd.overview.clone()
        });
        let range_i = RANGES.iter().position(|r| (r - d.range).abs() < 1e-3).unwrap_or(0);
        let dv = DeckView {
            loaded: d.loaded,
            title: d.title.into(),
            artist: d.artist.into(),
            bpm: d.bpm.into(),
            time: d.time.into(),
            remain: d.remain.into(),
            frac: d.frac,
            cue_frac: d.cue_frac,
            playing: d.playing,
            sync: d.sync,
            master: d.master,
            keylock: d.keylock,
            snap: d.snap,
            tempo: d.tempo,
            tempo_text: d.tempo_text.into(),
            range_text: format!("±{}%", (RANGES[range_i] * 100.0).round()).into(),
            trim_text: format!("FINE {}{} ms", if d.trim_ms > 0.0 { "+" } else if d.trim_ms < 0.0 { "−" } else { "" }, d.trim_ms.abs().round()).into(),
            trim_on: d.trim_ms.abs() >= 0.5,
            grid_ok: d.grid_ok,
            track_bpm: d.track_bpm.into(),
            hot: hot_model(k, &d.hot, &d.hot_frac).0,
            hot_frac: hot_model(k, &d.hot, &d.hot_frac).1,
            wave,
            ending: d.ending,
            key_text: d.key_text.into(),
            key_match: !keys[1 - k].is_empty() && library::key_match(&keys[k], &keys[1 - k]),
            key_weak: d.key_weak,
            lufs_text: d.lufs_text.into(),
            pt_in,
            pt_out,
        };
        if k == 0 { ui.set_deck_a(dv) } else { ui.set_deck_b(dv) }
    }
    for (k, s) in v.strips.iter().enumerate() {
        let sv = StripView { gain: s.gain, hi: s.hi, mid: s.mid, lo: s.lo, filter: s.filter, fader: s.fader, cue: s.cue, meter: s.meter };
        if k == 0 { ui.set_strip_a(sv) } else { ui.set_strip_b(sv) }
    }
    ui.set_xfader(v.xfader);
    ui.set_xf_curve(v.xf_curve);
    ui.set_autogain(v.autogain);
    ui.set_master(v.master);
    ui.set_cue_mix(v.cue_mix);
    ui.set_cue_level(v.cue_level);
    ui.set_meter_l(v.meter_l);
    ui.set_meter_r(v.meter_r);
    ui.set_limiter(v.limiter.into());
    ui.set_has_line(v.line.is_some());
    if let Some((f, on, m)) = v.line {
        ui.set_line_fader(f);
        ui.set_line_on(on);
        ui.set_line_meter(m);
    }
    ui.set_has_vban(v.net.is_some());
    if let Some((on, ok, lv)) = v.net {
        ui.set_vban_on(on);
        ui.set_vban_ok(ok);
        ui.set_vban_level(lv);
    }
    ui.set_has_lights(v.lights.is_some());
    if let Some((net, live, lv)) = v.lights {
        ui.set_lights_net(net);
        ui.set_lights_live(live);
        ui.set_lights_level(lv);
    }
    ui.set_status(v.status.into());
    ui.set_connected(true);
}
