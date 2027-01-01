'use strict';
// Timeline VIDEO di PatchDeck eseguita dal bridge della Plancia (GAIA_INTERFACE
// "OPS, 16"; nota TD 41). Il bridge segue l'orologio dello show di DMX Master
// (gaia/show/clock/state, retained, >=1/s e subito a ogni salto) come follower
// e, ai tempi delle cue, manda a PatchDeck gli stessi comandi del tablet:
// load_x<n>_<a|b> (enable), deck_a/deck_b (enable/disable), FX (set).
// Il documento sta nel layout condiviso: layout.videoTimeline =
//   {active: bool, cues: [{time, label, deck: 'A'|'B', patch: n|null,
//                          show: 'A'|'B'|'AB'|'none'|null, fx: {edge: 0-1, ...}}]}
// A strati come le scene: ogni campo vale l'ultima cue <= t che lo imposta,
// quindi dopo un seek o un loop lo stato si ricalcola da solo. 'active' del
// clock riguarda solo le luci (nota 41): per il video conta videoTimeline.active.
// Dissolvenze (2026-10-27, deck_mix di PatchDeck: 0 = solo A, 1 = solo B): una cue
// con show 'A' o 'B' e fade > 0 tiene accesi entrambi i deck per fade secondi e
// porta deck_mix al deck scelto; il valore si calcola dal tempo, quindi regge seek
// e loop. Senza fade lo stacco porta subito deck_mix sul deck mostrato.
// Precarica (nota TD 46): una patch "fredda" riparte da zero e i primi frame
// possono scattare; se una cue carica una patch su un deck che in quel momento
// e' NASCOSTO (spento, o con deck_mix a peso 0), la si manda opts.preload
// secondi prima (default del bridge 2 s). Sul deck visibile resta al tempo esatto.

const FX = ['edge', 'feedback', 'fb_scale', 'fb_blur', 'mirror'];
const MIX_OF = { A: 0, B: 1, AB: 0.5 };

// stato video al tempo t: {patchA, patchB, showA, showB, fx: {...}, cue, mix}
function layeredVideoState(cues, t, opts = {}) {
  const st = { patchA: null, patchB: null, showA: null, showB: null, fx: {}, cue: -1, mix: null };
  const list = (Array.isArray(cues) ? cues : []).map((c, i) => ({ ...c, i })).filter(c => Number.isFinite(+c.time))
    .sort((a, b) => a.time - b.time || a.i - b.i);
  let next = list.length;
  for (const [k, c] of list.entries()) {
    if (+c.time > t + 1e-6) { next = k; break; }
    st.cue = c.i;
    const deck = String(c.deck || '').toUpperCase();
    if (Number.isInteger(+c.patch) && +c.patch > 0 && (deck === 'A' || deck === 'B')) st['patch' + deck] = +c.patch;
    if (['A', 'B', 'AB', 'none'].includes(c.show)) {
      const fade = Number.isFinite(+c.fade) && +c.fade > 0 ? +c.fade : 0, target = MIX_OF[c.show];
      if (fade && (c.show === 'A' || c.show === 'B') && t < +c.time + fade) {
        // in dissolvenza: si parte dal mix di prima (o dal deck che si vedeva)
        const from = st.mix ?? (st.showB && !st.showA ? 1 : st.showA && !st.showB ? 0 : 1 - target);
        const k = Math.max(0, Math.min(1, (t - +c.time) / fade));
        st.showA = true; st.showB = true; st.mix = +(from + (target - from) * k).toFixed(3);
      } else {
        st.showA = c.show === 'A' || c.show === 'AB'; st.showB = c.show === 'B' || c.show === 'AB';
        if (target != null) st.mix = target;
      }
    }
    for (const k of FX) if (c.fx && Number.isFinite(+c.fx[k])) st.fx[k] = Math.max(0, Math.min(1, +c.fx[k]));
  }
  const pre = Number.isFinite(+opts.preload) && +opts.preload > 0 ? +opts.preload : 0;
  if (pre) {
    // nascosto = spento, oppure acceso ma con peso 0 nel mix (A pesa 1-mix, B pesa mix)
    const hidden = d => st['show' + d] === false || (st['show' + d] === true && st.mix != null && (d === 'A' ? 1 - st.mix : st.mix) <= 0.001);
    const done = {};
    for (const c of list.slice(next)) {
      if (+c.time > t + pre) break;
      const d = String(c.deck || '').toUpperCase();
      if ((d === 'A' || d === 'B') && !done[d] && Number.isInteger(+c.patch) && +c.patch > 0) {
        done[d] = true; // solo la prima cue del deck nella finestra
        if (hidden(d)) st['patch' + d] = +c.patch;
      }
    }
  }
  return st;
}

// comandi PatchDeck per passare da 'prev' (gia' mandato) a 'next';
// opts.mix: PatchDeck pubblica deck_mix (altrimenti niente dissolvenze)
function videoCommands(prev, next, opts = {}) {
  const out = [];
  for (const d of ['A', 'B']) {
    const p = next['patch' + d], s = next['show' + d], cambia = s != null && s !== prev['show' + d];
    // 31/12: accendendo un deck PatchDeck ci rimette l'ultima patch che aveva, e quella precaricata
    // si perde (show con sempre le stesse due patch): prima si accende, poi si carica, sempre
    if (cambia && s) out.push({ action: 'enable', service: `deck_${d.toLowerCase()}` });
    if (p != null && (p !== prev['patch' + d] || (cambia && s))) out.push({ action: 'enable', service: `load_x${p}_${d.toLowerCase()}` });
    if (cambia && !s) out.push({ action: 'disable', service: `deck_${d.toLowerCase()}` });
  }
  if (opts.mix && next.mix != null && (prev.mix == null || Math.abs(next.mix - prev.mix) >= 0.005))
    out.push({ action: 'set', param: 'deck_mix', value: next.mix });
  for (const k of FX) {
    const v = next.fx[k];
    if (v != null && v !== (prev.fx || {})[k]) out.push({ action: 'set', param: k, value: v });
  }
  return out;
}

// Patch in errore secondo PatchDeck (nome diverso dalla tabella, memoria non allocata; nota TD 74):
// la cue non la carica, il deck resta com'e'. Ritorna i numeri fermati.
function dropBlockedPatches(st, report, sent) {
  const bad = new Set(((report && report.patches) || []).filter(p => p.state === 'error').map(p => +p.patch)), hit = [];
  for (const d of ['A', 'B']) if (bad.has(+st['patch' + d])) { hit.push(+st['patch' + d]); st['patch' + d] = sent['patch' + d] ?? null; }
  return hit;
}

// posizione stimata del clock: estrapolazione dall'ultimo stato ricevuto
// Orologio dello show nei follower del bridge (docs/show-clock.md). Uno stato "vivo" (almeno due seq
// dallo stesso master) continua a contare fino a CLOCK_FLYWHEEL_MS se il master tace: lo show va avanti
// e il prossimo stato riallinea. Quello rimasto nel broker (retained, forse vecchio di ore) vale 5 s.
const CLOCK_FRESH_MS = 5000, CLOCK_FLYWHEEL_MS = 600000;
function clockReceive(prev, p, now = Date.now()) {
  const live = !!prev && prev.master === p.master && (!!prev.live || prev.seq !== p.seq);
  return { ...p, receivedAt: now, live };
}
function clockAlive(clock, now) { return !!clock && now - clock.receivedAt < CLOCK_FRESH_MS; }
function clockUsable(clock, now) {
  return clockAlive(clock, now) || (!!clock && !!clock.live && now - clock.receivedAt < CLOCK_FLYWHEEL_MS);
}
function clockPosition(clock, now) {
  if (!clock) return null;
  let t = +clock.pos || 0;
  if (clock.playing) t += Math.max(0, now - clock.receivedAt) / 1000 * (Number.isFinite(+clock.rate) ? +clock.rate : 1);
  const L = +clock.length;
  if (Number.isFinite(L) && L > 0) t = clock.loop ? t % L : Math.min(t, L);
  return t;
}

// Tabella delle patch dello show per PatchDeck (nota OPS 56): tutte le cue che caricano una
// patch e l'elenco senza doppioni, in ordine di primo uso. Retained: un PatchDeck riavviato la ritrova.
const CUE_TABLE_TOPIC = 'gaia/show/video/cue_table';
function videoCueTable(cues, labelOf = () => '') {
  const list = (Array.isArray(cues) ? cues : []).map(c => ({ time: +c.time, deck: String(c.deck || '').toUpperCase(), patch: +c.patch, label: c.label || '' }))
    .filter(c => Number.isFinite(c.time) && Number.isInteger(c.patch) && c.patch > 0 && (c.deck === 'A' || c.deck === 'B')).sort((a, b) => a.time - b.time);
  const seen = new Map();
  for (const c of list) {
    const p = seen.get(c.patch) || { patch: c.patch, name: labelOf(c.patch) || '', first_time: c.time, uses: 0, decks: [] };
    p.uses++;
    if (!p.decks.includes(c.deck)) p.decks.push(c.deck);
    seen.set(c.patch, p);
  }
  return { cues: list.map(c => ({ ...c, name: labelOf(c.patch) || '' })), patches: [...seen.values()] };
}

// SHOW_CLOCK_TOPIC / PATCHDECK_ID: solo per le prove (orologio simulato, PatchDeck fittizio)
function startVideoTimeline({ preload = +(process.env.VIDEO_PRELOAD_S ?? 2), getDoc, paused = () => false, broadcast, url = process.env.PLANCIA_MQTT || 'mqtt://127.0.0.1:11883', deviceId = process.env.PATCHDECK_ID || 'td-pd-pc-win', clockTopic = process.env.SHOW_CLOCK_TOPIC || 'gaia/show/clock/state', log = console.log }) {
  let mqtt;
  try { mqtt = require('mqtt'); } catch { log('Timeline video: pacchetto mqtt mancante (npm install), disattivata'); return null; }
  const client = mqtt.connect(url, { clientId: `plancia-bridge-video-${process.pid}`, reconnectPeriod: 3000, connectTimeout: 5000 });
  const empty = () => ({ patchA: null, patchB: null, showA: null, showB: null, fx: {}, mix: null });
  const matrixTopic = `gaia/devices/${deviceId}/patchdeck_matrix`, preloadTopic = `gaia/devices/${deviceId}/patch_preload`;
  let clock = null, sent = empty(), wasActive = false, status = {}, lastKey = '', lastSentAt = 0, hasMix = false, labels = null, table = null, tableKey = null, preloadReport = null, blocked = [];
  const labelOf = n => (Array.isArray(labels) ? labels[n - 1] : labels?.[n] ?? labels?.[String(n)]) || '';
  // si pubblica solo se cambia il contenuto; force = anche se uguale (collegamento, pulsante)
  const publishTable = (doc, force) => {
    const body = { active: !!doc.active, preload_s: preload, ...videoCueTable(doc.cues, labelOf) }, key = JSON.stringify(body);
    if ((key === tableKey && !force) || !client.connected) return;
    tableKey = key;
    table = { patches: body.patches.length, cues: body.cues.length, at: Date.now() };
    client.publish(CUE_TABLE_TOPIC, JSON.stringify({ v: 1, ts: table.at, device_id: deviceId, ...body }), { retain: true });
  };
  client.on('connect', () => { log(`Timeline video: MQTT ${url} collegato, PatchDeck = ${deviceId}`); client.subscribe([clockTopic, matrixTopic, preloadTopic]); publishTable(getDoc() || {}, true); });
  client.on('error', e => log('Timeline video MQTT:', e.message));
  client.on('message', (topic, payload) => {
    if (topic === matrixTopic) { try { const m = JSON.parse(payload); hasMix = !!m.fx_params?.deck_mix; labels = m.patch_labels ?? labels; } catch { /* ignora */ } return; }
    if (topic === preloadTopic) { try { preloadReport = JSON.parse(payload); } catch { /* ignora */ } return; }
    if (topic !== clockTopic) return;
    try { const p = JSON.parse(payload); if (Number.isFinite(+p.pos)) clock = clockReceive(clock, p); } catch { /* ignora */ }
  });
  const send = o => client.publish(`gaia/device/${deviceId}/command`, JSON.stringify(o));
  const timer = setInterval(() => {
    // la traccia la esegue l'app Show (permesso /api/show/run/native): niente a PatchDeck; alla ripresa
    // (permesso scaduto) si rimanda tutto lo stato e la tabella
    if (paused()) {
      sent = empty(); wasActive = false; tableKey = null;
      if (status.native !== true) { status = { native: true, active: !!(getDoc() || {}).active, mqtt: client.connected }; broadcast({ type: 'video', state: status, sent: [] }); }
      return;
    }
    const doc = getDoc() || {}, active = !!doc.active, now = Date.now();
    publishTable(doc, false);
    const fresh = clockAlive(clock, now);
    const t = clockUsable(clock, now) ? clockPosition(clock, now) : null;
    let st = null, cmds = [];
    if (active && t != null) {
      // riaccendendo la timeline si riparte da zero: si rimanda tutto lo stato
      if (!wasActive) sent = empty();
      st = layeredVideoState(doc.cues, t, { preload });
      blocked = dropBlockedPatches(st, preloadReport, sent);
      cmds = videoCommands(sent, st, { mix: hasMix });
      if (cmds.length && client.connected) {
        cmds.forEach(send);
        sent = { patchA: st.patchA ?? sent.patchA, patchB: st.patchB ?? sent.patchB, showA: st.showA ?? sent.showA, showB: st.showB ?? sent.showB, fx: { ...sent.fx, ...st.fx }, mix: hasMix ? (st.mix ?? sent.mix) : sent.mix };
      }
    }
    wasActive = active && t != null;
    const cue = st && st.cue >= 0 ? doc.cues[st.cue] : null;
    if (!active) blocked = [];
    status = { table, blocked, active, mqtt: client.connected, clock: fresh, playing: !!clock?.playing, t: t == null ? null : +t.toFixed(2), cue: st ? st.cue : -1, label: cue?.label || '', deck: { a: sent.patchA, b: sent.patchB, showA: sent.showA, showB: sent.showB, mix: sent.mix }, mixReady: hasMix };
    // ai tablet: subito se cambia qualcosa (non il tempo), altrimenti ogni 0,5 s
    const key = JSON.stringify({ ...status, t: null });
    if (key !== lastKey || cmds.length || now - lastSentAt > 500) { lastKey = key; lastSentAt = now; broadcast({ type: 'video', state: status, sent: cmds }); }
  }, 100);
  return { stop: () => { clearInterval(timer); client.end(true); }, status: () => status, sendTable: () => publishTable(getDoc() || {}, true) };
}

module.exports = { FX, MIX_OF, CUE_TABLE_TOPIC, videoCueTable, dropBlockedPatches, layeredVideoState, videoCommands, clockPosition, clockReceive, clockAlive, clockUsable, CLOCK_FLYWHEEL_MS, startVideoTimeline };
