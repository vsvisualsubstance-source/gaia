'use strict';
// Traccia GAIA della timeline, eseguita dal bridge della Plancia (16/12/2026). Segue l'orologio
// dello show (gaia/show/clock/state) e, quando il tempo PASSA su una cue mentre lo show suona,
// la manda a Gaia su gaia/show/gaia/cue (il Node-RED di Gaia, tab Show, la esegue).
// Documento nel layout condiviso:
//   layout.gaiaTimeline = {active, cues: [{time, label, action: 'say'|'mood'|'dream'|'remember'|'event',
//                          text, room, dim, delta}]}
// Diversa dalle tracce a strati (laser, video): una battuta o un ricordo sono eventi, non stati.
// Si manda solo quello che il tempo attraversa suonando, in avanti e di poco: un seek o un salto
// non fa recitare a Gaia tutto quello che c'e' in mezzo. Il giro del loop si attraversa.

const { clockPosition, clockReceive, clockAlive, clockUsable } = require('./video-timeline');

const ACTIONS = ['say', 'mood', 'dream', 'remember', 'event'];
const MAX_STEP_S = 1.5;   // piu' di cosi' tra due giri (100 ms) e' un salto, non il tempo che scorre

// cue attraversate andando da prev a t (indici nell'array cues). length/loop per il giro del loop.
function crossedCues(cues, prev, t, length, loop) {
  if (prev == null || t == null || !Array.isArray(cues)) return [];
  const L = +length > 0 ? +length : Infinity;
  let spans;
  if (t >= prev) {
    if (t - prev > MAX_STEP_S) return [];
    spans = [[prev, t]];
  } else if (loop && L < Infinity && (L - prev) + t <= MAX_STEP_S) {
    spans = [[prev, L], [-1e-9, t]];   // giro del loop: la cue a 0 si attraversa
  } else {
    return [];   // indietro: seek o stop
  }
  const out = [];
  cues.forEach((c, i) => {
    const ct = +c.time;
    if (!Number.isFinite(ct) || !ACTIONS.includes(c.action)) return;
    if (spans.some(([a, b]) => ct > a && ct <= b)) out.push(i);
  });
  return out.sort((a, b) => cues[a].time - cues[b].time);
}

// posizione da usare dopo prev: un passo indietro piccolo (jitter dell'orologio, < 0.5 s) non
// sposta indietro, altrimenti una cue appena partita ripartirebbe al giro dopo
const JITTER_S = 0.5;
function stepFrom(prev, t) { return prev != null && t != null && t < prev && prev - t < JITTER_S ? prev : t; }

// il messaggio per Gaia: solo i campi che servono, testo tagliato
function cueMessage(c, extra = {}) {
  const m = { action: c.action, label: String(c.label || '').slice(0, 120), time: +c.time || 0 };
  if (c.text) m.text = String(c.text).slice(0, 500);
  if (c.room) m.room = String(c.room).slice(0, 40);
  if (c.action === 'mood') { m.dim = c.dim || 'energy'; m.delta = Number(c.delta) || 0; }
  return { ...m, ...extra, sent_ms: Date.now() };
}

// GAIA_CUE_TOPIC / SHOW_CLOCK_TOPIC: solo per le prove
function startGaiaTimeline({ getDoc, broadcast, url = process.env.PLANCIA_MQTT || 'mqtt://127.0.0.1:11883',
  clockTopic = process.env.SHOW_CLOCK_TOPIC || 'gaia/show/clock/state', cueTopic = process.env.GAIA_CUE_TOPIC || 'gaia/show/gaia/cue',
  tickMs = 100, log = console.log, mqttLib } = {}) {
  let mqtt = mqttLib;
  if (!mqtt) { try { mqtt = require('mqtt'); } catch { log('Timeline Gaia: pacchetto mqtt mancante (npm install), disattivata'); return null; } }
  const client = mqtt.connect(url, { clientId: `plancia-bridge-gaia-${process.pid}`, reconnectPeriod: 3000, connectTimeout: 5000 });
  let clock = null, prevT = null, status = {}, lastKey = '', lastSentAt = 0, last = null;
  client.on('connect', () => { log(`Timeline Gaia: MQTT ${url} collegato`); client.subscribe(clockTopic); });
  client.on('error', e => log('Timeline Gaia MQTT:', e.message));
  client.on('message', (topic, payload) => {
    try { const p = JSON.parse(payload); if (topic === clockTopic && Number.isFinite(+p.pos)) clock = clockReceive(clock, p); } catch { /* ignora */ }
  });
  const publish = (c, extra) => {
    const m = cueMessage(c, extra);
    if (client.connected) client.publish(cueTopic, JSON.stringify(m), { qos: 1 });
    last = { label: m.label, action: m.action, at: Date.now(), prova: !!extra?.prova };
    return client.connected;
  };
  const timer = setInterval(() => {
    const doc = getDoc() || {}, active = !!doc.active, now = Date.now();
    const usable = clockUsable(clock, now), playing = !!(clock && clock.playing && clock.live);
    const t = usable ? stepFrom(prevT, clockPosition(clock, now)) : null;
    let fired = [];
    if (active && playing && t != null) {
      fired = crossedCues(doc.cues, prevT, t, clock.length, clock.loop);
      for (const i of fired) publish(doc.cues[i], { show: clock.name || clock.timeline || '' });
    }
    prevT = playing ? t : null;   // da fermo non si accumula niente: alla ripartenza si riparte da li'
    status = { active, mqtt: client.connected, clock: clockAlive(clock, now), playing, t: t == null ? null : +t.toFixed(2),
      count: Array.isArray(doc.cues) ? doc.cues.length : 0, last };
    const key = JSON.stringify({ ...status, t: null });
    if (key !== lastKey || fired.length || now - lastSentAt > 1000) {
      lastKey = key; lastSentAt = now;
      broadcast({ type: 'gaia_tl', state: status, sent: fired.map(i => doc.cues[i].label || doc.cues[i].action) });
    }
  }, tickMs);
  return {
    // prova dalla Plancia (editor delle cue): la cue parte subito, anche a timeline spenta
    test: c => (c && ACTIONS.includes(c.action) ? publish(c, { prova: true }) : false),
    stop: () => { clearInterval(timer); client.end(true); },
    status: () => status,
  };
}

module.exports = { ACTIONS, crossedCues, stepFrom, cueMessage, startGaiaTimeline };
