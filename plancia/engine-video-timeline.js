'use strict';
// Traccia VIDEO MOTORE della timeline dello show (Plancia, src/54-engine-video-timeline.js).
// Il bridge trasforma le cue in clip a tempo e le manda al motore video (video-engine, comando
// tl.set, ws://127.0.0.1:8791): il motore le esegue da solo seguendo l'orologio dello show, anche
// senza pagine aperte e anche se il bridge cade. Il bridge rimanda l'elenco quando cambia e quando
// il motore si ricollega (riavvio del servizio).
// Documento nel layout condiviso:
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

function startEngineVideoTimeline({ getDoc, broadcast, paused = () => false, url = process.env.VIDEO_ENGINE_WS || 'ws://127.0.0.1:8791', reconnectMs = 2000, sendMs = 500 }) {
  let ws = null, lastSent = '', lastBc = '', lastBcAt = 0, stopped = false;
  let st = { engine: false, active: false, clips: 0, on: [], sources: { ndi: [], cams: [] } };

  const send = () => {
    if (!ws || ws.readyState !== 1) return;
    // la traccia la esegue l'app Show (permesso /api/show/run/native): niente al motore; a permesso
    // scaduto (app Show chiusa o ferma) si rimanda tutto
    if (paused()) { lastSent = ''; return; }
    const doc = getDoc() || {};
    const msg = JSON.stringify({ cmd: 'tl.set', active: !!doc.active, clips: engineClips(doc.cues) });
    if (msg === lastSent) return;
    ws.send(msg);
    lastSent = msg;
  };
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
    sock.on('open', () => { lastSent = ''; send(); });
    sock.on('message', d => {
      let m; try { m = JSON.parse(d); } catch { return; }
      if (m.type !== 'state') return;
      const tl = m.tl || {};
      st = { engine: true, active: !!tl.active, clips: tl.clips || 0,
        on: (tl.on || []).map(x => ({ label: x.label, src: x.src, status: x.status })), sources: m.sources || { ndi: [], cams: [] },
        // anteprime NDI fatte dal motore (8/12/2026, video-engine/src/ndi_preview.rs): null = motore che non le sa fare
        ndiPv: m.ndi_previews || null };
      bc(false);
    });
    sock.on('close', () => {
      if (ws === sock) ws = null;
      if (st.engine) { st = { ...st, engine: false, on: [] }; bc(false); }
      if (!stopped) setTimeout(connect, reconnectMs);
    });
    sock.on('error', () => { /* close arriva subito dopo */ });
  };
  const t1 = setInterval(send, sendMs);       // la timeline cambia nel layout condiviso: si confronta e si rimanda
  const t2 = setInterval(() => bc(true), 5000); // le pagine aperte dopo ricevono lo stato
  connect();
  return {
    state: () => st,
    clips: () => engineClips((getDoc() || {}).cues),
    stop: () => { stopped = true; clearInterval(t1); clearInterval(t2); if (ws) ws.terminate(); },
  };
}

module.exports = { startEngineVideoTimeline, engineClips };
