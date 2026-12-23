'use strict';
// Collegamento del bridge al motore video (ws://127.0.0.1:8791), solo in ascolto: per le pagine
// lo stato del motore (collegato, sorgenti NDI e webcam, anteprime NDI) come messaggio engine_vtl.
// 23/12/2026: non manda piu' la traccia VIDEO MOTORE (tl.set, tolto dal motore): il video dello show
// e' il montaggio della Regia (vtl.*). engineClips resta: le cue della traccia vecchia diventano clip
// del montaggio (regia-export.js, CONVERTI ed esportazione dello show).
// Documento vecchio nel layout:
//   layout.engineVideoTimeline = {active, cues: [{time, label, fade, until?, src, in?, loop?}]}
// src: "m:<file della cartella video>", generatore (plasma, tunnel...), "ndi:<nome>", "cam:<nome>",
// "stop" (sfuma a nero). Una cue sostituisce quella prima con una dissolvenza incrociata di `fade`
// secondi; `until` = il blocco finisce li' (sfumando in `fade`), poi vuoto.

const WebSocket = require('ws');

const clampFade = v => Math.max(0, Math.min(30, +v || 0));

// cue -> clip del motore {t, d, fi, fo, src, in, loop, label}
function engineClips(cues) {
  const s = (cues || []).filter(c => c && Number.isFinite(+c.time) && typeof c.src === 'string' && c.src)
    .map(c => ({ ...c, time: +c.time })).sort((a, b) => a.time - b.time);
  const out = [];
  s.forEach((c, i) => {
    if (c.src === 'stop') return;
    const f = clampFade(c.fade), next = s[i + 1], u = +c.until;
    let d, fo;
    if (Number.isFinite(u) && u > c.time && (!next || u <= next.time)) { d = u - c.time; fo = f; }       // finisce da sola
    else if (next) { const nf = clampFade(next.fade); d = next.time + nf - c.time; fo = nf; }             // la cue dopo la sostituisce
    else { d = 1e6; fo = 0; }                                                                               // ultima: resta
    out.push({ t: c.time, d: Math.max(0.04, d), fi: f, fo, src: c.src, in: Math.max(0, +c.in || 0), loop: c.loop !== false, label: c.label || '' });
  });
  return out;
}

function startEngineWatch({ broadcast, url = process.env.VIDEO_ENGINE_WS || 'ws://127.0.0.1:8791', reconnectMs = 2000 }) {
  let ws = null, lastBc = '', lastBcAt = 0, stopped = false;
  let st = { engine: false, sources: { ndi: [], cams: [] } };
  // stato per le pagine: solo quello che cambia di rado (niente fader, che cambiano a ogni frame)
  const bc = (force) => {
    const j = JSON.stringify(st), now = Date.now();
    if (j === lastBc && !(force && now - lastBcAt > 5000)) return;
    lastBc = j; lastBcAt = now;
    broadcast({ type: 'engine_vtl', state: st });
  };
  const connect = () => {
    let sock;
    try { sock = new WebSocket(url); } catch { setTimeout(connect, 2000); return; }
    ws = sock;
    sock.on('message', d => {
      let m; try { m = JSON.parse(d); } catch { return; }
      if (m.type !== 'state') return;
      st = { engine: true, sources: m.sources || { ndi: [], cams: [] },
        // anteprime NDI fatte dal motore (8/12/2026, video-engine/src/ndi_preview.rs): null = motore che non le sa fare
        ndiPv: m.ndi_previews || null };
      bc(false);
    });
    sock.on('close', () => {
      if (ws === sock) ws = null;
      if (st.engine) { st = { ...st, engine: false }; bc(false); }
      if (!stopped) setTimeout(connect, reconnectMs);
    });
    sock.on('error', () => { /* close arriva subito dopo */ });
  };
  const t2 = setInterval(() => bc(true), 5000); // le pagine aperte dopo ricevono lo stato
  connect();
  return {
    state: () => st,
    stop: () => { stopped = true; clearInterval(t2); if (ws) ws.terminate(); },
  };
}

module.exports = { startEngineWatch, engineClips };
