'use strict';
/* ---------- profili dei controller (Akai APC) ---------- */
// Ogni profilo dice quali controlli ha il controller (nome, messaggio MIDI, posizione) e
// come si accendono i suoi LED. Serve a:
//   - dare un nome ai controlli ("Fader 3", "Pad 2·5") nella tabella delle mappature;
//   - preparare una mappatura di partenza (control-map.js, defaultMaps);
//   - mandare i LED (stato dello show sui pulsanti) e il messaggio d'avvio.
// I controller senza profilo funzionano lo stesso con "Impara": solo niente LED.
//
// Fonti:
//   APC40 (e APC20, stessa disposizione senza manopole): "Communications Protocol for Akai
//     APC40 Controller", rev 1, 1/5/2009 (Akai). Modo 2 "Alternate Ableton Live": tutti i
//     pulsanti momentanei, tutti i LED li comanda il computer. Griglia: note 0x35-0x39
//     (riga 1 in alto), canale = colonna. LED 0 spento, 1 verde, 2 verde lampeggiante,
//     3 rosso, 4 rosso lamp., 5 giallo, 6 giallo lamp.
//   APC20: product id 0x7B (NON verificato su un apparecchio: se non risponde all'avvio
//     resta nel modo 0 e i pulsanti funzionano lo stesso).
//   APC40 mkII: "APC40Mk2 Communications Protocol" v1.2, 19/1/2015 (Akai): product id 0x29,
//     griglia note 0x00-0x27 su canale 1, LED RGB = velocity (tavolozza), canale = modo
//     (1 fisso, 2-6 un colpo, 7-11 pulsa, 12-16 lampeggia). Riga in basso = note 0-7 (come gli
//     altri Akai; da verificare sull'apparecchio).
//   APC mini (mk1): griglia note 0-63 (0 in basso a sinistra), pulsanti sotto 64-71, a destra
//     82-89, shift 98, fader CC 48-56; LED come l'APC40. Da verificare sull'apparecchio.
//   APC mini mk2: griglia note 0-63 (0 in basso a sinistra), LED RGB = velocity sul canale 7
//     (100%), canali 1-6 meno luminosi, 8-16 pulsano/lampeggiano; pulsanti sotto 100-107
//     (LED rosso), a destra 112-119 (LED verde), shift 122, fader CC 48-56 (fonte: Bome,
//     12/2022, letta sull'apparecchio; fader da verificare).

const RYG = { green: 1, red: 3, yellow: 5 };            // +1 = lampeggia
// tavolozza RGB (mini mk2 letta da Bome sull'apparecchio; stessa tavolozza dell'APC40 mkII)
const RGB = { white: 3, red: 72, orange: 61, amber: 96, yellow: 74, green: 87, turquoise: 33, cyan: 78, blue: 41, purple: 67, pink: 95, brown: 83 };
const RGB_HEX = { white: [255, 255, 255], red: [255, 0, 0], orange: [255, 128, 0], amber: [255, 170, 0], yellow: [255, 230, 0], green: [0, 255, 0], turquoise: [0, 200, 160], cyan: [0, 200, 255], blue: [0, 60, 255], purple: [130, 0, 255], pink: [255, 60, 160], brown: [140, 80, 20] };
const COLORS = Object.keys(RGB);
// colore #rrggbb -> nome piu' vicino della tavolozza
function nearestColor(hex) {
  const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || '').trim()); if (!m) return null;
  const v = parseInt(m[1], 16), c = [v >> 16 & 255, v >> 8 & 255, v & 255];
  if (Math.max(...c) < 40) return null;
  let best = null, bd = Infinity;
  for (const [k, rgb] of Object.entries(RGB_HEX)) { const d = rgb.reduce((s, x, i) => s + (x - c[i]) ** 2, 0); if (d < bd) { bd = d; best = k; } }
  return best;
}
const ryg = c => c === 'red' || c === 'pink' || c === 'purple' ? 'red' : c === 'yellow' || c === 'orange' || c === 'amber' || c === 'brown' ? 'yellow' : 'green';

const note = (ch, n) => ({ kind: 'note', ch, n });
const cc = (ch, n) => ({ kind: 'cc', ch, n });
const sysexMode = (pid, mode = 0x42) => [0xF0, 0x47, 0x7F, pid, 0x60, 0x00, 0x04, mode, 0x01, 0x00, 0x00, 0xF7];

// stato di un LED: {s:'off'|'idle'|'on'|'blink', color}
//   idle = mappato ma non attivo (fioco / giallo), on = attivo, blink = pronto (es. prossimo)
function ledRyg(c, st) {
  const status = 0x90 + (c.ch - 1);
  if (!st || st.s === 'off') return [[status, c.n, 0]];
  if (c.led === 'mono') return [[status, c.n, st.s === 'blink' ? 2 : st.s === 'on' ? 1 : 0]];
  if (st.s === 'idle') return [[status, c.n, RYG.yellow]];
  const k = RYG[ryg(st.color)] || RYG.green;
  return [[status, c.n, st.s === 'blink' ? k + 1 : k]];
}

function apc40Like({ id, name, match, pid, knobs }) {
  const controls = [];
  for (let r = 0; r < 5; r++) for (let col = 0; col < 8; col++) controls.push({ id: `pad-${r + 1}-${col + 1}`, label: `Pad ${r + 1}·${col + 1}`, type: 'pad', area: 'grid', row: r, col, led: 'ryg', ...note(col + 1, 0x35 + r) });
  for (let r = 0; r < 5; r++) controls.push({ id: `scene-${r + 1}`, label: `Scene launch ${r + 1}`, type: 'button', area: 'scene', row: r, led: 'mono', ...note(1, 0x52 + r) });
  for (let col = 0; col < 8; col++) {
    controls.push({ id: `stop-${col + 1}`, label: `Clip stop ${col + 1}`, type: 'button', area: 'stop', col, led: 'mono', ...note(col + 1, 0x34) });
    controls.push({ id: `select-${col + 1}`, label: `Track select ${col + 1}`, type: 'button', area: 'select', col, led: 'mono', ...note(col + 1, 0x33) });
    controls.push({ id: `activator-${col + 1}`, label: `Activator ${col + 1}`, type: 'button', area: 'activator', col, led: 'mono', ...note(col + 1, 0x32) });
    controls.push({ id: `solo-${col + 1}`, label: `Solo ${col + 1}`, type: 'button', area: 'solo', col, led: 'mono', ...note(col + 1, 0x31) });
    controls.push({ id: `arm-${col + 1}`, label: `Rec arm ${col + 1}`, type: 'button', area: 'arm', col, led: 'mono', ...note(col + 1, 0x30) });
    controls.push({ id: `fader-${col + 1}`, label: `Fader ${col + 1}`, type: 'fader', area: 'fader', col, ...cc(col + 1, 0x07) });
  }
  controls.push({ id: 'master', label: 'Master fader', type: 'fader', area: 'master', ...cc(1, 0x0E) });
  controls.push({ id: 'stop-all', label: 'Stop all clips', type: 'button', area: 'stopall', ...note(1, 0x51) });
  controls.push({ id: 'select-master', label: 'Master select', type: 'button', area: 'select', led: 'mono', ...note(1, 0x50) });
  controls.push({ id: 'shift', label: 'Shift', type: 'button', area: 'shift', ...note(1, 0x62) });
  if (knobs) {
    controls.push({ id: 'crossfader', label: 'Crossfader', type: 'fader', area: 'crossfader', ...cc(1, 0x0F) });
    for (let k = 0; k < 8; k++) {
      controls.push({ id: `tknob-${k + 1}`, label: `Track knob ${k + 1}`, type: 'knob', area: 'tknob', col: k, led: 'ring', ring: 0x38 + k, ...cc(1, 0x30 + k) });
      controls.push({ id: `dknob-${k + 1}`, label: `Device knob ${k + 1}`, type: 'knob', area: 'dknob', col: k, led: 'ring', ring: 0x18 + k, ...cc(1, 0x10 + k) });
    }
    controls.push({ id: 'cue-level', label: 'Cue level', type: 'encoder', area: 'cue', ...cc(1, 0x2F) });
    const btn = [['play', 'Play', 0x5B, 1], ['stop', 'Stop', 0x5C, 1], ['record', 'Record', 0x5D, 1], ['up', 'Su', 0x5E], ['down', 'Giu', 0x5F], ['right', 'Destra', 0x60], ['left', 'Sinistra', 0x61],
      ['tap', 'Tap tempo', 0x63], ['nudge-plus', 'Nudge +', 0x64], ['nudge-minus', 'Nudge −', 0x65], ['pan', 'Pan', 0x57, 1], ['send-a', 'Send A', 0x58, 1], ['send-b', 'Send B', 0x59, 1], ['send-c', 'Send C', 0x5A, 1]];
    for (const [bid, label, n, led] of btn) controls.push({ id: bid, label, type: 'button', area: 'transport', ...(led ? { led: 'mono' } : {}), ...note(1, n) });
  }
  return {
    id, name, match, controls,
    init: () => [sysexMode(pid), ...(knobs ? controls.filter(c => c.led === 'ring').map(c => [0xB0, c.ring, 1]) : [])],
    led: (c, st) => {
      if (c.led === 'ring') return st && Number.isFinite(st.v) ? [[0xB0 + c.ch - 1, c.n, Math.round(Math.max(0, Math.min(1, st.v)) * 127)]] : [];
      return c.led ? ledRyg(c, st) : [];
    },
  };
}

function apcMk2Led(c, st, { brightCh, dimCh, blinkCh }) {
  if (c.led === 'mono') return [[0x90 + c.ch - 1, c.n, !st || st.s === 'off' || st.s === 'idle' ? 0 : st.s === 'blink' ? 2 : 1]];
  if (!st || st.s === 'off') return [[0x90 + brightCh, c.n, 0]];
  const v = RGB[st.color] || RGB.green;
  if (st.s === 'idle') return dimCh != null ? [[0x90 + dimCh, c.n, v]] : [[0x90, c.n, 1]];  // 1 = grigio scuro (APC40 mkII)
  return [[0x90 + (st.s === 'blink' ? blinkCh : brightCh), c.n, v]];
}

const PROFILES = [
  // il piu' specifico prima: "APC40 mkII" contiene "APC40"
  (() => {
    const controls = [];
    // griglia 5x8: riga 1 in alto = note 32-39, riga 5 in basso = note 0-7
    for (let r = 0; r < 5; r++) for (let col = 0; col < 8; col++) controls.push({ id: `pad-${r + 1}-${col + 1}`, label: `Pad ${r + 1}·${col + 1}`, type: 'pad', area: 'grid', row: r, col, led: 'rgb', ...note(1, (4 - r) * 8 + col) });
    for (let r = 0; r < 5; r++) controls.push({ id: `scene-${r + 1}`, label: `Scene launch ${r + 1}`, type: 'button', area: 'scene', row: r, led: 'rgb', ...note(1, 0x52 + r) });
    for (let col = 0; col < 8; col++) {
      controls.push({ id: `stop-${col + 1}`, label: `Clip stop ${col + 1}`, type: 'button', area: 'stop', col, led: 'mono', ...note(col + 1, 0x34) });
      controls.push({ id: `select-${col + 1}`, label: `Track select ${col + 1}`, type: 'button', area: 'select', col, led: 'mono', ...note(col + 1, 0x33) });
      controls.push({ id: `activator-${col + 1}`, label: `Activator ${col + 1}`, type: 'button', area: 'activator', col, led: 'mono', ...note(col + 1, 0x32) });
      controls.push({ id: `solo-${col + 1}`, label: `Solo ${col + 1}`, type: 'button', area: 'solo', col, led: 'mono', ...note(col + 1, 0x31) });
      controls.push({ id: `arm-${col + 1}`, label: `Rec arm ${col + 1}`, type: 'button', area: 'arm', col, led: 'mono', ...note(col + 1, 0x30) });
      controls.push({ id: `fader-${col + 1}`, label: `Fader ${col + 1}`, type: 'fader', area: 'fader', col, ...cc(col + 1, 0x07) });
      controls.push({ id: `tknob-${col + 1}`, label: `Track knob ${col + 1}`, type: 'knob', area: 'tknob', col, led: 'ring', ...cc(1, 0x30 + col) });
      controls.push({ id: `dknob-${col + 1}`, label: `Device knob ${col + 1}`, type: 'knob', area: 'dknob', col, led: 'ring', ...cc(1, 0x10 + col) });
    }
    controls.push({ id: 'master', label: 'Master fader', type: 'fader', area: 'master', ...cc(1, 0x0E) });
    controls.push({ id: 'crossfader', label: 'Crossfader', type: 'fader', area: 'crossfader', ...cc(1, 0x0F) });
    controls.push({ id: 'stop-all', label: 'Stop all clips', type: 'button', area: 'stopall', ...note(1, 0x51) });
    controls.push({ id: 'cue-level', label: 'Cue level', type: 'encoder', area: 'cue', ...cc(1, 0x2F) });
    controls.push({ id: 'tempo', label: 'Tempo', type: 'encoder', area: 'cue', ...cc(1, 0x0D) });
    return {
      id: 'apc40mk2', name: 'Akai APC40 mkII', match: /apc\s*40\s*mk\s*(ii|2)/i, controls,
      init: () => [sysexMode(0x29)],
      led: (c, st) => c.led === 'ring' ? (st && Number.isFinite(st.v) ? [[0xB0 + c.ch - 1, c.n, Math.round(Math.max(0, Math.min(1, st.v)) * 127)]] : [])
        : c.led ? apcMk2Led(c, st, { brightCh: 0, dimCh: null, blinkCh: 14 }) : [],
    };
  })(),
  apc40Like({ id: 'apc40', name: 'Akai APC40', match: /apc\s*40/i, pid: 0x73, knobs: true }),
  apc40Like({ id: 'apc20', name: 'Akai APC20', match: /apc\s*20/i, pid: 0x7B, knobs: false }),
  (() => {
    const controls = [];
    // griglia 8x8: riga 1 in alto = note 56-63, riga 8 in basso = note 0-7
    for (let r = 0; r < 8; r++) for (let col = 0; col < 8; col++) controls.push({ id: `pad-${r + 1}-${col + 1}`, label: `Pad ${r + 1}·${col + 1}`, type: 'pad', area: 'grid', row: r, col, led: 'rgb', ...note(1, (7 - r) * 8 + col) });
    for (let col = 0; col < 8; col++) controls.push({ id: `track-${col + 1}`, label: `Pulsante sotto ${col + 1}`, type: 'button', area: 'track', col, led: 'mono', ...note(1, 100 + col) });
    for (let r = 0; r < 8; r++) controls.push({ id: `scene-${r + 1}`, label: `Pulsante a destra ${r + 1}`, type: 'button', area: 'scene', row: r, led: 'mono', ...note(1, 112 + r) });
    for (let col = 0; col < 8; col++) controls.push({ id: `fader-${col + 1}`, label: `Fader ${col + 1}`, type: 'fader', area: 'fader', col, ...cc(1, 48 + col) });
    controls.push({ id: 'master', label: 'Fader 9 (master)', type: 'fader', area: 'master', ...cc(1, 56) });
    controls.push({ id: 'shift', label: 'Shift', type: 'button', area: 'shift', ...note(1, 122) });
    return {
      // la mk2 ha due porte: "... Control" (questa) e "... Notes" (modo note, non usata)
      id: 'apcminimk2', name: 'Akai APC mini mk2', match: /apc\s*mini\s*mk\s*(ii|2)(?!.*notes)/i, controls,
      init: () => [],
      led: (c, st) => c.led ? apcMk2Led(c, st, { brightCh: 6, dimCh: 1, blinkCh: 14 }) : [],
    };
  })(),
  (() => {
    const controls = [];
    for (let r = 0; r < 8; r++) for (let col = 0; col < 8; col++) controls.push({ id: `pad-${r + 1}-${col + 1}`, label: `Pad ${r + 1}·${col + 1}`, type: 'pad', area: 'grid', row: r, col, led: 'ryg', ...note(1, (7 - r) * 8 + col) });
    for (let col = 0; col < 8; col++) controls.push({ id: `track-${col + 1}`, label: `Pulsante sotto ${col + 1}`, type: 'button', area: 'track', col, led: 'mono', ...note(1, 64 + col) });
    for (let r = 0; r < 8; r++) controls.push({ id: `scene-${r + 1}`, label: `Pulsante a destra ${r + 1}`, type: 'button', area: 'scene', row: r, led: 'mono', ...note(1, 82 + r) });
    for (let col = 0; col < 8; col++) controls.push({ id: `fader-${col + 1}`, label: `Fader ${col + 1}`, type: 'fader', area: 'fader', col, ...cc(1, 48 + col) });
    controls.push({ id: 'master', label: 'Fader 9 (master)', type: 'fader', area: 'master', ...cc(1, 56) });
    controls.push({ id: 'shift', label: 'Shift', type: 'button', area: 'shift', ...note(1, 98) });
    return { id: 'apcmini', name: 'Akai APC mini', match: /apc\s*mini/i, controls, init: () => [], led: (c, st) => c.led ? ledRyg(c, st) : [] };
  })(),
];

const byId = id => PROFILES.find(p => p.id === id) || null;
const forPort = name => PROFILES.find(p => p.match.test(String(name || ''))) || null;
// controllo del profilo che manda questo messaggio
const controlOf = (profile, m) => profile?.controls.find(c => c.kind === m.kind && c.ch === m.ch && c.n === m.n) || null;
// tutti i LED spenti (alla chiusura)
function allOff(profile) { return profile.controls.filter(c => c.led && c.led !== 'ring').flatMap(c => profile.led(c, { s: 'off' })); }
// per la Plancia: profili senza funzioni
const describe = () => PROFILES.map(p => ({ id: p.id, name: p.name, controls: p.controls.map(({ id, label, type, area, row, col, kind, ch, n, led }) => ({ id, label, type, area, row, col, kind, ch, n, led: led || null })) }));

module.exports = { PROFILES, COLORS, byId, forPort, controlOf, allOff, describe, nearestColor, sysexMode };
