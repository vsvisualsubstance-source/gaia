'use strict';
// Timeline AUDIO eseguita dal bridge della Plancia, come quelle laser e video:
// segue l'orologio dello show (gaia/show/clock/state) e guida il motore
// gaia-audio (audio-engine-link.js) sui deck A e B.
// Documento nel layout condiviso:
//   layout.audioTimeline = {active, cues: [{time, label, fade,
//                           src: {kind: 'track'|'playlist'|'stop', id}}]}
// 29/12: `in` = secondi del brano da cui parte (Ingresso, song-points.js), senza = dall'inizio; in una
// playlist src.punti = {id: [ingresso, uscita]}, il brano dopo entra all'uscita. I punti si scrivono nella
// cue quando la si salva: se poi cambiano nell'archivio, uno show gia' fatto non si sposta.
// 29/12: `bpm` nel documento = BPM dello show: ogni brano con la griglia suona a quel tempo (ritmo(): anche a meta'
// o doppio, entro RITMO_MAX; piu' lontano resta naturale). `mix` = come si fanno i passaggi (song-mix.js), o c.mix per
// una cue sola: con i due brani a tempo e almeno 4 battute la dissolvenza segue le curve di fader e manopole.
// Una manopola mossa a mano durante il passaggio resta a chi l'ha mossa fino al brano dopo.
// Una cue "track" un brano, una "playlist" i suoi brani uno dopo l'altro
// (dissolvenza incrociata di `fade` secondi tra un brano e il successivo), "stop"
// sfuma e ferma. Una cue nuova interrompe quella prima, con la sua dissolvenza.
// I brani si alternano sui deck A e B. Il bridge non manda una sequenza di
// comandi: a ogni passo confronta cosa dovrebbe suonare adesso con lo stato del
// motore e corregge, quindi salti avanti/indietro, pausa dello show e motore
// riavviato si sistemano da soli. Con la timeline in TIMELINE il bridge comanda
// deck e fader (tempo naturale o dello show, niente sync, crossfader al centro).

const { clockPosition, clockReceive, clockAlive, clockUsable } = require('./video-timeline');

const { valore } = require('./song-mix');

const DECKS = ['A', 'B'];
const PRELOAD_S = 30;        // il brano successivo si carica (fermo) sull'altro deck
const SEEK_TOL_S = 0.3;      // scarto oltre il quale si riposiziona il deck
const MIX_TOL_S = 0.012;     // 29/12: il brano che entra (ancora muto) si mette sul battito di quello che esce
const LOAD_WAIT_MS = 4000;   // dopo un caricamento non si rimanda per questo tempo

const MAX_FADE = 128;        // 64 battute a 120 BPM
const RITMO_MAX = 0.25;      // quanto si puo' accelerare o rallentare un brano per i BPM dello show
const RANGE = [0.08, 0.16, 0.5];   // corse del fader del tempo nel motore
const EQ = [['hi', 'hi'], ['mid', 'mid'], ['lo', 'lo'], ['filter', 'fi']];   // [nel motore, nello stile]
const EQ_TOL = 0.005, MANO_TOL = 0.03, MANO_MS = 1000, PRESA_MS = 1500;

// velocita' di un brano ai BPM dello show, {rate, ok}; ok = false: niente griglia o troppo lontano, resta naturale
function ritmo(show, bpm) {
  if (!(show > 0) || !(bpm > 0)) return { rate: 1, ok: false };
  let r = Infinity; for (const m of [1, 0.5, 2]) { const x = show / (bpm * m); if (Math.abs(x - 1) < Math.abs(r - 1) - 1e-9) r = x; }
  return Math.abs(r - 1) <= RITMO_MAX + 1e-9 ? { rate: r, ok: true } : { rate: 1, ok: false };
}
const stileOk = s => !!s && ['in', 'out'].every(v => ['f', 'hi', 'mid', 'lo', 'fi'].every(k => Array.isArray(s[v]?.[k]) && s[v][k].length > 1 && s[v][k].every(Number.isFinite)));

// punti validi di un brano lungo `len`: [ingresso, uscita]
function cuePunti(c, id, len) {
  const p = c.src.kind === 'playlist' ? c.src.punti?.[id] : [c.in, null];
  const a = +p?.[0] > 0 && +p[0] < len - 1 ? +p[0] : 0;
  return [a, +p?.[1] > a + 1 && +p[1] < len ? +p[1] : len];
}
// cue -> segmenti in ordine: {start, end, track, in, len, fade, deck, cue, stop}; len = secondi di show da `in`
// lens: Map id -> secondi; lists: Map id playlist -> [id brano]; ritmi: {bpm dello show, mix, bpms: Map id -> BPM}
// con i BPM dello show: rate = velocita', tempo = a tempo, stile = curve del passaggio dal brano prima (o null)
function audioSegments(cues, lens, lists, ritmi = {}) {
  const sorted = (cues || []).map((c, i) => ({ ...c, _i: i })).filter(c => Number.isFinite(+c.time) && c.src && c.src.kind).sort((a, b) => a.time - b.time);
  const segs = [];
  sorted.forEach((c, ci) => {
    const until = ci + 1 < sorted.length ? +sorted[ci + 1].time : Infinity;
    const fade = Math.max(0, Math.min(MAX_FADE, +c.fade || 0));
    if (c.src.kind === 'stop') { segs.push({ start: +c.time, stop: true, fade, cue: c._i, len: 0 }); return; }
    const ids = c.src.kind === 'playlist' ? (lists.get(c.src.id) || []) : [c.src.id];
    let at = +c.time, coda = 0;
    ids.forEach((id, k) => {
      const tot = lens.get(id);
      if (!(tot > 0) || at >= until) return;
      const [da, a] = cuePunti(c, id, tot), { rate, ok } = ritmo(+ritmi.bpm, ritmi.bpms?.get(id)), len = (tot - da) / rate;
      // dentro una playlist la dissolvenza tra i brani non supera meta' brano
      const f = k === 0 ? fade : Math.min(fade, len / 2);
      if (k > 0) at -= Math.max(f, coda);
      segs.push({ start: at, track: id, in: da, len, fade: f, cue: c._i, item: k, ...(+ritmi.bpm > 0 ? { rate, tempo: ok, stile: stileOk(c.mix) ? c.mix : stileOk(ritmi.mix) ? ritmi.mix : null } : {}) });
      at += len; coda = (tot - a) / rate;
    });
  });
  // fine: il brano finisce, oppure il segmento dopo lo sostituisce dopo la sua dissolvenza
  let d = 0;
  segs.forEach((s, i) => {
    const next = segs[i + 1];
    s.end = Math.min(s.start + s.len, next ? next.start + next.fade : Infinity);
    if (!s.stop) { s.deck = DECKS[d % 2]; d++; }
    if (s.stile && !(s.tempo && segs[i - 1]?.tempo && s.fade >= 960 / ritmi.bpm - 0.01)) s.stile = null;
  });
  return segs;
}

// cosa deve suonare al tempo t: per deck {track, pos, playing, fader, rate?, eq?} (null = non usato); eq solo in un passaggio
function audioDesired(segs, t, running) {
  const want = { A: null, B: null };
  let cur = -1;
  for (let i = 0; i < segs.length; i++) if (segs[i].start <= t) cur = i;
  const vel = s => (s.rate && s.rate !== 1 ? { rate: s.rate } : {});
  const eq = (c, x) => (c ? { eq: Object.fromEntries(EQ.map(([k, q]) => [k, valore(c[q], x)])) } : {});
  const set = (s, fader, c, x) => { want[s.deck] = { track: s.track, pos: (t - s.start) * (s.rate || 1) + (s.in || 0), playing: running, fader: Math.max(0, Math.min(1, fader)), ...vel(s), ...eq(c, x) }; };
  if (cur >= 0) {
    const s = segs[cur], prev = segs[cur - 1];
    const x = s.fade > 0 ? (t - s.start) / s.fade : 1;
    if (!s.stop && t < s.start + s.len) { const c = x < 1 && s.stile?.in; set(s, c ? valore(c.f, x) : x < 1 ? x : 1, c, x); }
    // dissolvenza in corso: il precedente scende (anche verso uno stop)
    if (prev && !prev.stop && x < 1 && t < prev.start + prev.len && prev.deck !== (s.stop ? null : s.deck)) { const c = s.stile?.out; set(prev, c ? valore(c.f, x) : 1 - x, c, x); }
  }
  // il prossimo brano, fermo al suo ingresso, sull'altro deck (si carica prima: parte senza attese)
  const next = segs.slice(cur + 1).find(s => !s.stop);
  if (next && next.start - t < PRELOAD_S && !want[next.deck]) want[next.deck] = { track: next.track, pos: next.in || 0, playing: false, fader: 0, ...vel(next), ...eq(next.stile?.in, 0) };
  return { want, seg: cur };
}

// manopole del canale k: si toccano solo nei passaggi e poi tornano a zero. p.eq[banda] = {da: presa da, log: [[quando, valore]]}
// (nostra) o {mano: true} (mossa da una persona: fuori da cio' che le abbiamo mandato nell'ultimo secondo)
function audioEq(k, want, m, p, now, out) {
  const vals = {}; p.eq ??= {};
  for (const [b] of EQ) {
    const x = p.eq[b], cur = +m?.[b] || 0;
    if (x?.mano || (!x && !want)) continue;
    const v = want ? want[b] : 0;
    if (x) {
      while (x.log.length > 1 && x.log[1][0] < now - MANO_MS) x.log.shift();
      const l = x.log.map(q => q[1]);
      if (now - x.da > PRESA_MS && (cur < Math.min(...l) - MANO_TOL || cur > Math.max(...l) + MANO_TOL)) { p.eq[b] = { mano: true }; continue; }
      if (!want && Math.abs(cur) <= EQ_TOL) { delete p.eq[b]; continue; }
    } else p.eq[b] = { da: now, log: [[now, cur]] };
    if (Math.abs(cur - v) > EQ_TOL) vals[b] = Math.round(v * 1000) / 1000;
    p.eq[b].log.push([now, v]);
  }
  if (Object.keys(vals).length) out.push({ cmd: 'mix.set', ch: k, values: vals });
}
// la timeline lascia i deck: le manopole che teneva tornano a zero
function audioRilascia(pend) {
  return DECKS.map(k => [k, Object.keys(pend[k]?.eq || {}).filter(b => !pend[k].eq[b].mano)]).filter(x => x[1].length)
    .map(([k, l]) => ({ cmd: 'mix.set', ch: k, values: Object.fromEntries(l.map(b => [b, 0])) }));
}
// tempo del deck per la velocita' voluta: 0 (naturale) o corsa e posizione del fader del tempo
function audioTempo(k, e, rate, out) {
  const d = rate - 1, r = Math.abs(d) < 1e-9 ? null : RANGE.find(x => x >= Math.abs(d) - 1e-9);
  if (e.sync) out.push({ cmd: 'deck.sync', deck: k, value: false });
  if (r && Math.abs((e.range || 0) - r) > 1e-6) out.push({ cmd: 'deck.range', deck: k, value: r });
  const v = r ? d / r : 0;
  if (Math.abs((e.tempo || 0) - v) > 1e-6) out.push({ cmd: 'deck.tempo', deck: k, value: v });
}

// stato del motore (audio_state) -> comandi per arrivare a `want`.
// pend: {A: {loadAt, track, seekAt}, B: ...} (modificato), now in ms
function audioCommands(want, eng, now, pend, ageMs = 0) {
  const out = [];
  for (const k of DECKS) {
    const w = want[k], e = eng?.decks?.[k], m = eng?.mix?.[k], p = pend[k] || (pend[k] = {});
    if (!w) {
      // deck non usato dalla timeline: si ferma (era un brano della timeline finito o interrotto)
      if (e?.playing && p.owned) out.push({ cmd: 'deck.play', deck: k, value: false });
      if (m) audioEq(k, null, m, p, now, out);
      continue;
    }
    p.owned = true;
    if (!e) continue;
    if (e.track !== w.track) {
      if (p.track === w.track && now - p.loadAt < LOAD_WAIT_MS) continue;   // caricamento in corso
      p.track = w.track; p.loadAt = now; p.seekAt = now;
      if (w.rate) audioTempo(k, e, w.rate || 1, out);
      for (const b in p.eq || {}) if (p.eq[b].mano) delete p.eq[b];   // brano nuovo: la mano non vale piu'
      out.push({ cmd: 'deck.load', deck: k, track: w.track, pos: w.pos + (w.playing ? 0.25 * (w.rate || 1) : 0), play: w.playing, force: true });
      out.push({ cmd: 'mix.ramp', ch: k, fader: w.fader, seconds: 0.05 });
      if (m) audioEq(k, w.eq || null, m, p, now, out);
      continue;
    }
    // velocita' esatta e non SYNC: la posizione nel brano segue l'orologio dello show, come luci e video
    audioTempo(k, e, w.rate || 1, out);
    if (Math.abs(e.nudge || 0) > 1e-6) out.push({ cmd: 'deck.nudge', deck: k, value: 0 });
    const epos = e.pos + (e.playing ? ageMs / 1000 * (e.rate || 1) : 0);
    // in un passaggio contano i battiti: finche' il fader e' basso si corregge anche uno scarto piccolo,
    // misurato sull'altro deck (che puo' essere qualche centesimo avanti o indietro sullo show)
    const o = DECKS.find(x => x !== k), ow = want[o], oe = eng.decks[o];
    let off = 0;
    if (w.playing && e.playing && w.fader < 0.15 && ow?.playing && oe?.playing && oe.track === ow.track) {
      off = (oe.pos + ageMs / 1000 * (oe.rate || 1) - ow.pos) / (ow.rate || 1) * (w.rate || 1);
      if (Math.abs(off) <= SEEK_TOL_S && ow.fader > 0.85 && Math.abs(epos - w.pos - off) > MIX_TOL_S && now - (p.seekAt || 0) > 500) {
        p.seekAt = now; out.push({ cmd: 'deck.seek', deck: k, pos: Math.max(0, w.pos + off) }); off = NaN;
      }
    }
    if (!Number.isNaN(off) && Math.abs(epos - w.pos) > SEEK_TOL_S && now - (p.seekAt || 0) > 500) { p.seekAt = now; out.push({ cmd: 'deck.seek', deck: k, pos: w.pos }); }
    if (!!e.playing !== w.playing) out.push({ cmd: 'deck.play', deck: k, value: w.playing });
    if (m && Math.abs((m.fader ?? 1) - w.fader) > 0.005) out.push({ cmd: 'mix.ramp', ch: k, fader: w.fader, seconds: 0.12 });
    if (m) audioEq(k, w.eq || null, m, p, now, out);
  }
  if (eng?.mix && Math.abs(eng.mix.xfader || 0) > 0.005 && (want.A || want.B)) out.push({ cmd: 'mix.set', values: { xfader: 0 } });
  return out;
}

// getDoc: layout.audioTimeline; engine: audio-engine-link; lib: audio-lib
function startAudioTimeline({ getDoc, engine, lib, broadcast, paused = () => false, url = process.env.AUDIO_TL_MQTT || process.env.PLANCIA_MQTT || 'mqtt://127.0.0.1:11883', clockTopic = process.env.SHOW_CLOCK_TOPIC || 'gaia/show/clock/state', log = console.log }) {
  let mqtt;
  try { mqtt = require('mqtt'); } catch { log('Timeline audio: pacchetto mqtt mancante (npm install), disattivata'); return null; }
  const client = mqtt.connect(url, { clientId: `plancia-bridge-audio-${process.pid}`, reconnectPeriod: 3000, connectTimeout: 5000 });
  let clock = null, lens = new Map(), bpms = new Map(), lists = new Map(), titles = new Map(), pend = {}, status = {}, lastKey = '', lastSentAt = 0, wasActive = false;
  client.on('connect', () => client.subscribe(clockTopic));
  client.on('error', e => log('Timeline audio MQTT:', e.message));
  client.on('message', (topic, payload) => {
    try { const p = JSON.parse(payload); if (topic === clockTopic && Number.isFinite(+p.pos)) clock = clockReceive(clock, p); } catch { /* ignora */ }
  });
  // durate e playlist: dalla cache dell'analisi, ogni 2 s (sono in memoria nel modulo)
  const refresh = async () => {
    try {
      const [tracks, pls] = await Promise.all([lib.library(), lib.playlists()]);
      lens = new Map(tracks.map(t => [t.id, t.seconds]));
      bpms = new Map(tracks.map(t => [t.id, t.bpm]));
      titles = new Map(tracks.map(t => [t.id, t.title]));
      lists = new Map(pls.map(p => [p.id, p.tracks]));
    } catch { /* riprova */ }
  };
  refresh();
  const libTimer = setInterval(refresh, 2000);
  const timer = setInterval(() => {
    // la traccia la esegue l'app Show (permesso /api/show/run/native): niente al motore; alla ripresa
    // si riparte dallo stato del motore
    if (paused()) {
      if (engine.up()) for (const c of audioRilascia(pend)) engine.send(c);
      pend = {}; wasActive = false;
      if (status.native !== true) { status = { native: true, active: !!(getDoc() || {}).active, engine: engine.up(), label: '', seg: -1, cue: -1, segments: 0 }; broadcast({ type: 'audio_tl', state: status }); }
      return;
    }
    const doc = getDoc() || {}, active = !!doc.active, now = Date.now();
    const fresh = clockAlive(clock, now);
    const t = clockUsable(clock, now) ? clockPosition(clock, now) : null;
    const eng = engine.state(), up = engine.up() && !!eng;
    let cmds = [], seg = -1, segs = null;
    if (active && t != null && up) {
      if (!wasActive) pend = {};
      segs = audioSegments(doc.cues, lens, lists, { bpm: doc.bpm, mix: doc.mix, bpms });
      const d = audioDesired(segs, t, !!clock.playing);
      seg = d.seg;
      cmds = audioCommands(d.want, eng, now, pend, now - engine.stateAt());
      for (const c of cmds) engine.send(c);
    }
    if (wasActive && !active && up) { for (const c of audioRilascia(pend)) engine.send(c); pend = {}; }
    wasActive = active && t != null && up;
    const s = seg >= 0 ? segs[seg] : null;
    status = { active, engine: up, clock: fresh, t: t == null ? null : +t.toFixed(2), seg, cue: s ? s.cue : -1,
      label: s ? (s.stop ? 'stop' : `${s.deck} · ${titles.get(s.track) || s.track}`) : '', segments: segs ? segs.length : 0 };
    const key = JSON.stringify({ ...status, t: null });
    if (key !== lastKey || cmds.length || now - lastSentAt > 500) { lastKey = key; lastSentAt = now; broadcast({ type: 'audio_tl', state: status }); }
  }, 100);
  return { stop: () => { clearInterval(timer); clearInterval(libTimer); client.end(true); }, status: () => status };
}

module.exports = { MAX_FADE, ritmo, audioRilascia, cuePunti, audioSegments, audioDesired, audioCommands, startAudioTimeline };
