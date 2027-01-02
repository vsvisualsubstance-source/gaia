'use strict';
/* ---------- controller dal vivo (bridge): mappature, LED, motore video ---------- */
// Esegue le mappature del progetto (control-map.js) a ogni messaggio MIDI, apre l'uscita MIDI
// dei controller con profilo (APC: messaggio d'avvio e LED), tiene i LED allineati allo stato
// dello show e parla col motore video (ws://127.0.0.1:8791) per i comandi della Regia e il suo
// stato. Funziona a tablet chiusi, come midi-in.js.
const C = require('./control-map');
const P = require('./control-profiles');

function startControl({ getLayout, sendOsc, publish, log = console.log, timed = (w, f) => f(), videoPort = 8791, onVideoUp = () => {}, ledMs = 80, refreshMs = 10000, WebSocket = null, easymidi = null }) {
  const st = C.createState();
  let cacheRef = null, maps = [];
  const currentMaps = () => {
    const c = getLayout()?.control;
    if (c !== cacheRef) { cacheRef = c; maps = C.cleanMaps(c?.maps); st.changed++; }
    return maps;
  };

  /* uscite MIDI dei controller con profilo */
  try { easymidi = easymidi || require('easymidi'); } catch { easymidi = null; }
  // 02/01: i LED si toccano solo se almeno un controllo e' assegnato qui (mio). Su msi la Plancia di Gaia Audio,
  // senza assegnazioni, ogni 10 s spegneva i LED dell'APC40 che PatchDeck (TouchDesigner) aveva acceso
  const outs = new Map();   // porta in ingresso -> {out, name, profile, sent:{}, mio}
  const assegnato = (port, o, ms) => ms.some(m => m.t && o.profile.controls.some(c => C.srcMatches(m.src, { kind: c.kind, ch: c.ch, n: c.n }, port)));
  const bare = s => String(s).replace(/^\d+\s*-\s*/, '').trim().toLowerCase();
  function openOut(port, profile) {
    if (!easymidi) return null;
    let list = [];
    try { list = timed('MIDI elenco uscite', () => easymidi.getOutputs()); } catch { return null; }
    const name = list.find(n => n === port) || list.find(n => bare(n) === bare(port)) || list.find(n => profile.match.test(n) && bare(n).startsWith(bare(port).split(' ')[0]));
    if (!name) { log(`Controller: "${port}" (${profile.name}) senza uscita MIDI: niente LED`); return null; }
    try {
      const out = new easymidi.Output(name);
      const o = { out, name, profile, sent: {}, mio: false };
      outs.set(port, o);
      prendi(port, o, currentMaps());
      log(`Controller: ${profile.name} su "${port}" (LED su "${name}")`);
      return o;
    } catch (e) { log(`Controller: uscita "${name}" non si apre (${e.message})`); return null; }
  }
  function raw(o, b) {
    try {
      timed('MIDI LED', () => {
        if (b[0] === 0xF0) o.out.send('sysex', b);
        else {
          const type = b[0] & 0xF0, channel = b[0] & 0x0F;
          if (type === 0x90) o.out.send('noteon', { note: b[1], velocity: b[2], channel });
          else if (type === 0x80) o.out.send('noteoff', { note: b[1], velocity: b[2], channel });
          else if (type === 0xB0) o.out.send('cc', { controller: b[1], value: b[2], channel });
        }
      });
    } catch (e) { o.err = (o.err || 0) + 1; if (o.err === 1) log(`Controller: LED su "${o.name}" non mandati (${e.message})`); }
  }
  function prendi(port, o, ms) {
    if (o.maps === ms) return;
    o.maps = ms; const mio = assegnato(port, o, ms);
    if (mio !== o.mio) { o.mio = mio; o.sent = {}; for (const b of mio ? o.profile.init() : P.allOff(o.profile)) raw(o, b); }
  }
  function closeOut(port) {
    const o = outs.get(port); if (!o) return;
    if (o.mio) for (const b of P.allOff(o.profile)) raw(o, b);
    try { o.out.close(); } catch { /* gia' chiusa */ }
    outs.delete(port);
  }
  // porte in ingresso aperte (midi-in.js): apre e chiude le uscite dei controller con profilo
  function onPorts(inputs) {
    for (const port of inputs) { const p = P.forPort(port); if (p && !outs.has(port)) openOut(port, p); }
    for (const port of [...outs.keys()]) if (!inputs.includes(port)) closeOut(port);
  }
  let lastFull = Date.now();
  function paintLeds(force) {
    if (!outs.size) return;
    const ms = currentMaps();
    if (force || Date.now() - lastFull > refreshMs) { lastFull = Date.now(); for (const o of outs.values()) o.sent = {}; }
    for (const [port, o] of outs) {
      prendi(port, o, ms);
      if (!o.mio) continue;
      for (const { control, st: s } of C.ledsFor(port, ms, st)) {
        const msgs = o.profile.led(control, s), k = JSON.stringify(msgs);
        if (!msgs.length || o.sent[control.id] === k) continue;
        o.sent[control.id] = k;
        for (const b of msgs) raw(o, b);
      }
    }
  }
  const ledTimer = setInterval(() => paintLeds(false), ledMs);
  ledTimer.unref?.();

  /* motore video */
  let ws = null, wsTimer = null, videoUp = false, videoSt = null;
  try { WebSocket = WebSocket || require('ws'); } catch { WebSocket = null; }
  function connectVideo() {
    if (!WebSocket) return;
    try { ws = new WebSocket(`ws://127.0.0.1:${videoPort}`); } catch { ws = null; return retry(); }
    ws.on('open', () => { videoUp = true; log('Controller: motore video collegato'); onVideoUp(); });
    ws.on('message', d => { let j; try { j = JSON.parse(d); } catch { return; } if (j?.type === 'state') { videoSt = { blackout: !!j.blackout, follow: !!j.vtl?.follow }; C.observeVideo(st, j, currentMaps()); } });
    ws.on('close', () => { if (videoUp) log('Controller: motore video scollegato'); videoUp = false; videoSt = null; ws = null; retry(); });
    ws.on('error', () => { /* chiude e riprova */ });
  }
  function retry() { clearTimeout(wsTimer); wsTimer = setTimeout(connectVideo, 3000); wsTimer.unref?.(); }
  connectVideo();
  const sendVideo = cmd => { if (ws && videoUp) ws.send(JSON.stringify(cmd)); else return false; return true; };

  function onMidi(m, port) {
    const ms = currentMaps(); if (!ms.length) return null;
    const r = C.handle(m, port, ms, getLayout(), st, {});
    for (const o of r.osc) sendOsc(o.address, o.args, o.channel || 'default');
    for (const q of r.mqtt) publish(q.topic, q.payload);
    let lost = 0;
    for (const v of r.video) if (!sendVideo(v)) lost++;
    if (lost) log(`Controller: comando per la Regia perso (motore video non collegato)`);
    if (r.hits.length) paintLeds(false);
    return r;
  }

  return {
    onMidi, onPorts,
    // per mano-mia.js: comando al motore video (false = non collegato), nero e orologio, LED dei pad
    video: sendVideo, videoStato: () => (videoUp ? videoSt || { blackout: false, follow: false } : null),
    mano: s => { st.mano = s; st.changed++; },
    observeOsc: (address, args) => C.observeOsc(st, address, args, currentMaps()),
    status: () => ({ ports: [...outs.entries()].map(([port, o]) => ({ port, profile: o.profile.id, out: o.name })), video: videoUp, maps: currentMaps().length }),
    stop() { clearInterval(ledTimer); clearTimeout(wsTimer); try { ws?.close(); } catch { /* */ } for (const p of [...outs.keys()]) closeOut(p); },
    _state: st,
  };
}

module.exports = { startControl };
