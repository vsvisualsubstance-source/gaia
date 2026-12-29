'use strict';
/* ---------- mappature dei controller: MIDI -> funzioni dello show ---------- */
// Le mappature stanno nel progetto (layout.control.maps), si esportano e importano come file.
// Una mappatura: {id, src, t, ...opzioni}
//   src  {kind:'cc'|'note', ch:1-16, n, port?, profile?, control?, rel?}
//        profile = vale per ogni porta di quel controller (es. 'apc40'), port = solo quella porta,
//        nessuno dei due = qualsiasi porta; control = id del controllo nel profilo (per il nome);
//        rel = manopola senza fine (valori relativi, 1-63 su, 65-127 giu')
//   t    funzione dello show, {type, ...}: vedi TARGETS
//   opzioni: min, max (in 0-1, o secondi per il fade), invert, mode ('toggle'|'momentary') per
//        blackout/strobo, pickup (il fader agisce solo dopo aver "preso" il valore di adesso),
//        color (LED: nome della tavolozza di control-profiles.js)
// Esegue il bridge, una volta sola e anche a tablet chiusi (come midi-in.js). Le uscite
// (effetti) sono: osc (a DMX Master, come dai tablet), mqtt (orologio dello show, laser), video
// (comandi del motore video, docs/motore-video.md).

const profiles = require('./control-profiles');

// funzioni dello show. kind: trig (un colpo), value (0-1 continuo), switch (acceso/spento)
const TARGETS = {
  'show.go': { kind: 'trig', label: 'Show · GO' },
  'show.back': { kind: 'trig', label: 'Show · BACK' },
  'show.play': { kind: 'trig', label: 'Show · play' },
  'show.pause': { kind: 'trig', label: 'Show · pausa' },
  'show.toggle': { kind: 'trig', label: 'Show · play/pausa' },
  'show.stop': { kind: 'trig', label: 'Show · stop' },
  // mano-mia.js: le esegue il bridge (out.azioni)
  'panic': { kind: 'trig', label: 'PANIC (nero luci, laser e video)' },
  'panic.off': { kind: 'trig', label: 'PANIC · togli il nero' },
  'mano': { kind: 'trig', label: 'MANO MIA · tutto' },
  'mano.luci': { kind: 'trig', label: 'MANO MIA · luci' },
  'mano.laser': { kind: 'trig', label: 'MANO MIA · laser' },
  'mano.video': { kind: 'trig', label: 'MANO MIA · video' },
  'mano.audio': { kind: 'trig', label: 'MANO MIA · musica' },
  'mano.riprendi': { kind: 'trig', label: 'MANO MIA · riprendi la timeline' },
  'dmx.scene': { kind: 'trig', label: 'Scena DMX' },
  'dmx.master': { kind: 'value', label: 'Luci · master' },
  'dmx.group': { kind: 'value', label: 'Luci · gruppo' },
  'dmx.fade': { kind: 'value', label: 'Luci · tempo di fade (0-10 s)', scale: 10 },
  'dmx.blackout': { kind: 'switch', label: 'Luci · blackout', mode: 'toggle' },
  'dmx.strobe': { kind: 'switch', label: 'Luci · strobo', mode: 'momentary' },
  'video.fader': { kind: 'value', label: 'Regia · fader canale' },
  'video.xf': { kind: 'value', label: 'Regia · crossfader A/B' },
  'video.master': { kind: 'value', label: 'Regia · master' },
  'video.blackout': { kind: 'switch', label: 'Regia · blackout', mode: 'toggle' },
  'video.cue.go': { kind: 'trig', label: 'Regia · cue GO' },
  'video.cue.back': { kind: 'trig', label: 'Regia · cue BACK' },
  'video.scene': { kind: 'trig', label: 'Regia · scena' },
  'video.panic': { kind: 'trig', label: 'Regia · tutto a zero (2 s)' },
  'widget': { kind: 'widget', label: 'Widget della Plancia' },
};
const CLOCK_ACTION = { 'show.go': 'go', 'show.back': 'back', 'show.play': 'play', 'show.pause': 'pause', 'show.toggle': 'toggle', 'show.stop': 'stop' };
const WIDGET_TYPES = new Set(['fader', 'knob', 'button']);
const num = (v, d) => (Number.isFinite(+v) ? +v : d);
const clamp01 = v => Math.max(0, Math.min(1, v));

// chiave della funzione (stessa funzione = stesso valore, stesso LED)
function targetKey(t) {
  if (!t || !TARGETS[t.type]) return '';
  const k = t.type === 'dmx.scene' ? t.index : t.type === 'dmx.group' ? t.group : t.type === 'video.fader' ? t.ch : t.type === 'video.scene' ? t.k : t.type === 'widget' ? t.id : '';
  return `${t.type}:${k ?? ''}`;
}
function targetLabel(t) {
  const d = TARGETS[t?.type]; if (!d) return '—';
  if (t.type === 'dmx.scene') return `Scena DMX ${t.index}${t.label ? ' · ' + t.label : ''}`;
  if (t.type === 'dmx.group') return `Luci · gruppo ${t.label || t.group}`;
  if (t.type === 'video.fader') return `Regia · CH${(+t.ch || 0) + 1}`;
  if (t.type === 'video.scene') return `Regia · scena ${(+t.k || 0) + 1}`;
  if (t.type === 'widget') return `Widget · ${t.label || t.id}`;
  return d.label;
}

// mappature lette dal progetto o da un file: solo quelle valide
function cleanTarget(t) {
  if (!t || typeof t !== 'object' || !TARGETS[t.type]) return null;
  const o = { type: t.type };
  if (t.type === 'dmx.scene') { o.index = Math.round(num(t.index, NaN)); if (!Number.isFinite(o.index) || o.index < 0) return null; }
  if (t.type === 'dmx.group') { o.group = String(t.group || ''); if (!/^[a-z0-9_]+$/.test(o.group)) return null; }
  if (t.type === 'video.fader') { o.ch = Math.round(num(t.ch, -1)); if (o.ch < 0 || o.ch > 15) return null; }
  if (t.type === 'video.scene') { o.k = Math.round(num(t.k, -1)); if (o.k < 0 || o.k > 7) return null; }
  if (t.type === 'widget') { o.id = String(t.id || ''); if (!o.id) return null; }
  if (t.label) o.label = String(t.label).slice(0, 80);
  return o;
}
function cleanMap(m, i = 0) {
  if (!m || typeof m !== 'object' || !m.src) return null;
  const s = m.src, kind = s.kind === 'cc' ? 'cc' : s.kind === 'note' ? 'note' : null;
  const ch = Math.round(num(s.ch, 0)), n = Math.round(num(s.n, -1));
  if (!kind || ch < 1 || ch > 16 || n < 0 || n > 127) return null;
  const src = { kind, ch, n };
  if (s.port) src.port = String(s.port);
  if (s.profile && profiles.byId(s.profile)) src.profile = s.profile;
  if (s.control) src.control = String(s.control);
  if (s.rel) src.rel = true;
  const out = { id: String(m.id || `m${i}-${kind}${ch}-${n}`), src, t: m.t ? cleanTarget(m.t) : null };
  if (m.min != null && Number.isFinite(+m.min)) out.min = clamp01(+m.min);
  if (m.max != null && Number.isFinite(+m.max)) out.max = clamp01(+m.max);
  if (m.invert) out.invert = true;
  if (m.mode === 'toggle' || m.mode === 'momentary') out.mode = m.mode;
  if (m.pickup === false) out.pickup = false;
  if (m.color && profiles.COLORS.includes(m.color)) out.color = m.color;
  if (m.page != null && Number.isInteger(+m.page)) out.page = +m.page;
  return out;
}
const cleanMaps = list => {
  const out = [], ids = new Set();
  (Array.isArray(list) ? list : []).forEach((m, i) => { const c = cleanMap(m, i); if (c && !ids.has(c.id)) { ids.add(c.id); out.push(c); } });
  return out;
};

// la mappatura vale per questo messaggio da questa porta?
function srcMatches(src, m, port) {
  if (src.kind !== m.kind || src.ch !== m.ch || src.n !== m.n) return false;
  if (src.profile) return profiles.forPort(port)?.id === src.profile;
  if (src.port) return src.port === port;
  return true;
}

// stato condiviso: valori delle funzioni (da qui, dai tablet, dal motore video), interruttori,
// pulsanti premuti, "presa" dei fader
function createState() {
  return { values: {}, switches: {}, pressed: {}, caught: {}, prev: {}, dmxScene: null, video: null, mano: null, changed: 0 };
}

// un messaggio MIDI -> effetti {osc:[], mqtt:[], video:[], hits:[]}
function handle(m, port, maps, layout, st, { clockTopic = 'gaia/show/clock/command', laserId = 'laser-ops' } = {}) {
  const out = { osc: [], mqtt: [], video: [], azioni: [], hits: [] };
  if (!m || !Array.isArray(maps)) return out;
  for (const map of maps) {
    if (!map.t || !srcMatches(map.src, m, port)) continue;
    const t = map.t, def = TARGETS[t.type], key = targetKey(t), pk = `${map.id}`;
    // fronte di salita (pulsanti, o CC che passa 64)
    const was = !!st.pressed[pk], on = m.kind === 'note' ? m.on : m.v >= 64;
    st.pressed[pk] = on;
    const rising = on && !was, falling = !on && was;
    if (def.kind === 'trig') {
      if (!rising) continue;
      fireTrig(t, out, st, { clockTopic, laserId });
    } else if (def.kind === 'switch') {
      const mode = map.mode || def.mode;
      let v;
      if (mode === 'toggle') { if (!rising) continue; v = !st.switches[key]; }
      else { if (!rising && !falling) continue; v = on; }
      st.switches[key] = v;
      fireSwitch(t, v, out);
    } else if (def.kind === 'value') {
      let v;
      if (m.kind === 'note') { if (!rising && !falling) continue; v = on ? 1 : 0; }
      else if (map.src.rel) {
        const d = m.v === 0 ? 0 : m.v < 64 ? m.v : m.v - 128;
        v = clamp01(num(st.values[key], 0) + d / 100);
      } else {
        v = m.v / 127;
        if (map.invert) v = 1 - v;
        const lo = num(map.min, 0), hi = num(map.max, 1); v = lo + v * (hi - lo);
        // presa: con un valore noto diverso, il fader agisce solo quando lo raggiunge o lo attraversa
        const cur = st.values[key];
        if (map.pickup !== false && Number.isFinite(cur) && !st.caught[pk]) {
          const prev = st.prev[pk]; st.prev[pk] = v;
          if (Math.abs(v - cur) > 0.03 && !(prev != null && (prev - cur) * (v - cur) <= 0)) continue;
        }
        st.caught[pk] = true; st.prev[pk] = v;
      }
      setValue(st, key, v, pk, maps);
      fireValue(t, v, out);
    } else if (def.kind === 'widget') {
      fireWidget(t, m, map, layout, st, out, { rising, falling, on });
    }
    out.hits.push(map.id);
  }
  if (out.hits.length) st.changed++;
  return out;
}
function setValue(st, key, v, fromMap, maps) {
  st.values[key] = v;
  // un altro fader sulla stessa funzione deve riprenderla
  for (const m of maps || []) if (m.id !== fromMap && targetKey(m.t) === key) { st.caught[m.id] = false; delete st.prev[m.id]; }
}
function fireTrig(t, out, st, { clockTopic, laserId }) {
  if (CLOCK_ACTION[t.type]) out.mqtt.push({ topic: clockTopic, payload: { action: CLOCK_ACTION[t.type], from: 'bridge-control' } });
  else if (t.type === 'panic') {
    out.osc.push({ address: '/dmx/blackout', args: [1] });
    out.mqtt.push({ topic: `gaia/device/${laserId}/command`, payload: { action: 'blackout' } });
    out.video.push({ cmd: 'blackout', on: true });   // subito nero, senza dissolvenza
    out.azioni.push('panic');                         // il resto (PatchDeck, tracce in LIVE): mano-mia.js
  } else if (t.type === 'panic.off' || t.type === 'mano' || t.type.startsWith('mano.')) out.azioni.push(t.type);
  else if (t.type === 'dmx.scene') { out.osc.push({ address: '/dmx/scene', args: [t.index] }); st.dmxScene = t.index; }
  else if (t.type === 'video.cue.go') out.video.push({ cmd: 'cue.go' });
  else if (t.type === 'video.cue.back') out.video.push({ cmd: 'cue.back' });
  else if (t.type === 'video.scene') out.video.push({ cmd: 'scene.go', k: t.k, fade: 1 });
  else if (t.type === 'video.panic') out.video.push({ cmd: 'panic', t: 2 });
}
function fireSwitch(t, on, out) {
  if (t.type === 'dmx.blackout') out.osc.push({ address: '/dmx/blackout', args: [on ? 1 : 0] });
  else if (t.type === 'dmx.strobe') out.osc.push({ address: '/dmx/strobe', args: [on ? 1 : 0] });
  else if (t.type === 'video.blackout') out.video.push({ cmd: 'blackout', on });
}
function fireValue(t, v, out) {
  const r = +v.toFixed(4);
  if (t.type === 'dmx.master') out.osc.push({ address: '/dmx/master', args: [r] });
  else if (t.type === 'dmx.group') out.osc.push({ address: `/dmx/group/${t.group}`, args: [r] });
  else if (t.type === 'dmx.fade') out.osc.push({ address: '/dmx/fade', args: [+(v * TARGETS['dmx.fade'].scale).toFixed(2)] });
  else if (t.type === 'video.fader') out.video.push({ cmd: 'ch.set', ch: t.ch, fader: r });
  else if (t.type === 'video.xf') out.video.push({ cmd: 'xf', v: r });
  else if (t.type === 'video.master') out.video.push({ cmd: 'master', v: r });
}
// widget della Plancia (fader, manopola, pulsante): come "Impara MIDI" del widget (midi-in.js)
function fireWidget(t, m, map, layout, st, out, { rising, falling, on }) {
  let w = null;
  for (const p of layout?.pages || []) for (const x of p.widgets || []) if (x.id === t.id) w = x;
  if (!w || !WIDGET_TYPES.has(w.type) || !w.addr) return;
  const min = num(w.min, 0), max = num(w.max, 1), channel = w.oscChannel || 'default', key = targetKey(t);
  if (w.type === 'button') {
    let v;
    if (w.mode === 'toggle') { if (!rising) return; v = st.switches[key] = !(key in st.switches ? st.switches[key] : !!w.value); }
    else { if (!rising && !falling) return; v = on; }
    out.osc.push({ address: w.addr, args: [v ? max : min], channel });
  } else {
    const v = m.kind === 'cc' ? m.v / 127 : on ? 1 : 0;
    st.values[key] = v;
    out.osc.push({ address: w.addr, args: [+(min + v * (max - min)).toFixed(4)], channel });
  }
}

// OSC passato dal bridge (dai tablet, dalla timeline): tiene i valori per presa e LED
function observeOsc(st, address, args, maps) {
  const v = +args?.[0]; if (!Number.isFinite(v)) return;
  let key = null, val = v;
  if (address === '/dmx/master') key = 'dmx.master:';
  else if (address.startsWith('/dmx/group/')) key = `dmx.group:${address.slice(11)}`;
  else if (address === '/dmx/fade') { key = 'dmx.fade:'; val = clamp01(v / TARGETS['dmx.fade'].scale); }
  else if (address === '/dmx/blackout') { st.switches['dmx.blackout:'] = v > 0.5; st.changed++; return; }
  else if (address === '/dmx/strobe') { st.switches['dmx.strobe:'] = v > 0.5; st.changed++; return; }
  else if (address === '/dmx/scene') { st.dmxScene = Math.round(v); st.changed++; return; }
  if (!key || st.values[key] === val) return;
  setValue(st, key, val, null, maps); st.changed++;
}
// stato del motore video ({type:'state', ...}, docs/motore-video.md)
function observeVideo(st, s, maps) {
  if (!s || typeof s !== 'object') return;
  st.video = { scenes: s.scenes || null, live: s.live || null, blackout: !!s.blackout };
  const set = (key, v) => { if (!Number.isFinite(+v)) return; v = +v; if (st.values[key] == null || Math.abs(st.values[key] - v) > 0.005) { setValue(st, key, v, null, maps); st.changed++; } };
  set('video.xf:', s.mix?.xf_to ?? s.mix?.xf);
  set('video.master:', s.mix?.master_to ?? s.master);
  (Array.isArray(s.ch) ? s.ch : []).forEach((c, i) => set(`video.fader:${i}`, c?.fader_to ?? c?.fader));
  if (st.switches['video.blackout:'] !== !!s.blackout) { st.switches['video.blackout:'] = !!s.blackout; st.changed++; }
}

// LED di un controllo mappato: {s, color} o {v} per gli anelli delle manopole
function ledState(map, st) {
  const t = map.t; if (!t) return { s: 'off' };
  const key = targetKey(t), def = TARGETS[t.type], color = map.color;
  if (def.kind === 'value') return { v: num(st.values[key], 0), s: num(st.values[key], 0) > 0.5 ? 'on' : 'idle', color: color || 'green' };
  if (def.kind === 'switch') return st.switches[key] ? { s: t.type.endsWith('blackout') ? 'blink' : 'on', color: color || 'red' } : { s: 'idle', color: color || 'red' };
  if (t.type === 'dmx.scene') return { s: st.dmxScene === t.index ? 'on' : 'idle', color: color || 'green' };
  if (t.type === 'video.scene') {
    const sc = st.video?.scenes; if (!sc) return { s: 'idle', color: color || 'cyan' };
    if (sc.last === t.k) return { s: sc.running ? 'blink' : 'on', color: color || 'cyan' };
    return { s: sc.full?.[t.k] ? 'idle' : 'off', color: color || 'cyan' };
  }
  if (t.type === 'video.cue.go') return { s: st.video?.live ? 'on' : 'idle', color: color || 'green' };
  if (t.type === 'panic') return { s: st.mano?.panic ? 'blink' : 'idle', color: color || 'red' };
  if (t.type === 'panic.off') return { s: st.mano?.panic ? 'on' : 'off', color: color || 'green' };
  if (t.type === 'mano.riprendi') return { s: Object.keys(st.mano?.mano || {}).length ? 'on' : 'off', color: color || 'green' };
  if (t.type === 'mano') return { s: Object.keys(st.mano?.mano || {}).length ? 'on' : 'idle', color: color || 'yellow' };
  if (t.type.startsWith('mano.')) return { s: st.mano?.mano?.[t.type.slice(5)] ? 'on' : 'idle', color: color || 'yellow' };
  if (t.type === 'video.panic') return { s: 'idle', color: color || 'red' };
  if (t.type === 'widget') return { s: st.switches[key] || num(st.values[key], 0) > 0.5 ? 'on' : 'idle', color: color || 'green' };
  return { s: 'idle', color: color || 'green' };
}
// LED di tutti i controlli di un controller con profilo, per questa porta: [{control, st}]
function ledsFor(port, maps, st) {
  const p = profiles.forPort(port); if (!p) return [];
  return p.controls.filter(c => c.led).map(c => {
    const map = (maps || []).find(x => x.t && srcMatches(x.src, { kind: c.kind, ch: c.ch, n: c.n }, port));
    return { control: c, st: map ? ledState(map, st) : { s: 'off' } };
  });
}

// mappatura di partenza per un controller. ctx = {scenes:[{index,label,color}], groups:[{group,label}]}
function defaultMaps(profileId, ctx = {}) {
  const p = profiles.byId(profileId); if (!p) throw new Error(`controller sconosciuto: ${profileId}`);
  const scenes = (ctx.scenes || []).filter(s => Number.isFinite(+s.index)), groups = ctx.groups || [];
  const ctl = id => p.controls.find(c => c.id === id);
  const out = [];
  const add = (cid, t, extra = {}) => {
    const c = ctl(cid); if (!c || !t) return;
    out.push({ id: `${profileId}-${cid}`, src: { kind: c.kind, ch: c.ch, n: c.n, profile: profileId, control: cid, ...(c.type === 'encoder' ? { rel: true } : {}) }, t, ...extra });
  };
  const scene = s => s && { type: 'dmx.scene', index: +s.index, label: s.label || '' };
  const sceneColor = s => profiles.nearestColor(s?.color) || undefined;
  if (/^apc(40|40mk2|20)$/.test(profileId)) {
    // Regia sui fader, scene DMX sulla griglia, scene della Regia sui scene launch
    for (let i = 1; i <= 8; i++) add(`fader-${i}`, { type: 'video.fader', ch: i - 1 });
    add('master', { type: 'video.master' });
    add('crossfader', { type: 'video.xf' });
    let k = 0;
    for (let r = 1; r <= 5; r++) for (let c = 1; c <= 8; c++, k++) { const s = scenes[k]; if (s) add(`pad-${r}-${c}`, scene(s), sceneColor(s) ? { color: sceneColor(s) } : {}); }
    for (let r = 1; r <= 5; r++) add(`scene-${r}`, { type: 'video.scene', k: r - 1 });
    add('select-1', { type: 'show.back' }); add('select-2', { type: 'show.go' });
    add('select-3', { type: 'video.cue.back' }); add('select-4', { type: 'video.cue.go' });
    add('stop-all', { type: 'dmx.blackout' });
    add('play', { type: 'show.go' }); add('stop', { type: 'show.back' });
    groups.slice(0, 8).forEach((g, i) => add(`tknob-${i + 1}`, { type: 'dmx.group', group: g.group, label: g.label }));
    add('dknob-1', { type: 'dmx.master' }); add('dknob-2', { type: 'dmx.fade' });
  } else if (/^apcmini/.test(profileId)) {
    // luci sui fader, scene DMX sulla griglia (righe 1-7), scene della Regia sull'ultima riga
    const g = groups.slice(0, 8);
    g.forEach((x, i) => add(`fader-${i + 1}`, { type: 'dmx.group', group: x.group, label: x.label }));
    add('master', { type: 'dmx.master' });
    let k = 0;
    for (let r = 1; r <= 7; r++) for (let c = 1; c <= 8; c++, k++) { const s = scenes[k]; if (s) add(`pad-${r}-${c}`, scene(s), sceneColor(s) ? { color: sceneColor(s) } : {}); }
    for (let c = 1; c <= 8; c++) add(`pad-8-${c}`, { type: 'video.scene', k: c - 1 }, { color: 'cyan' });
    const right = [{ type: 'show.go' }, { type: 'show.back' }, { type: 'video.cue.go' }, { type: 'video.cue.back' }, { type: 'dmx.blackout' }, { type: 'dmx.strobe' }, { type: 'video.blackout' }];
    right.forEach((t, i) => add(`scene-${i + 1}`, t));
  }
  return cleanMaps(out);
}

// file di esportazione
const exportDoc = (maps, name = '') => ({ gaia: 'control-map', v: 1, name, maps: cleanMaps(maps) });
function importDoc(doc) {
  if (!doc || typeof doc !== 'object') throw new Error('file non valido');
  const list = Array.isArray(doc) ? doc : doc.gaia === 'control-map' ? doc.maps : null;
  if (!Array.isArray(list)) throw new Error('non e\' un file di mappature dei controller di Gaia');
  return cleanMaps(list);
}

module.exports = { TARGETS, targetKey, targetLabel, cleanTarget, cleanMap, cleanMaps, srcMatches, createState, handle, observeOsc, observeVideo, ledState, ledsFor, defaultMaps, exportDoc, importDoc };
