'use strict';
// Colore delle scene sui gruppi che la scena non conosce (02/01/2027). Una scena di DMX Master salvata prima
// che esistesse un gruppo (es. PAR e BAR) non ne porta la palette: lo show cambiava colore e quelle luci no.
// Qui, a ogni cue della timeline luci, i gruppi di colore rimasti fuori prendono la palette degli altri.
// Non si toccano: le scene limitate ad alcuni gruppi (only), quelle senza palette o con palette diverse
// fra i gruppi, i richiami a mano, le luci con blackout.
//   mancanti(scena del catalogo, params di DMX Master) -> [{param, value}]
function mancanti(scena, params) {
  if (!scena || scena.only?.length || !params) return [];
  const pal = [...new Set(Object.values(scena.preview || {}).map(x => x?.palette).filter(p => typeof p === 'string' && p))];
  if (pal.length !== 1) return [];
  const out = [];
  for (const [param, ora] of Object.entries(params)) {
    const m = /^dmx_(.+)_palette$/.exec(param); if (!m || typeof ora !== 'string') continue;
    if (scena.preview[m[1]] || scena.preview['rig_' + m[1]] || ora === pal[0]) continue;
    out.push({ param, value: pal[0] });
  }
  return out;
}

// mqtt = client gia' collegato; id() = DMX Master in uso
function startLuciPalette({ mqtt, id, log = console.log }) {
  if (!mqtt) return { stop() {} };
  const st = new Map();   // dispositivo -> {scene, params, ultima}
  const di = d => { if (!st.has(d)) st.set(d, { scene: null, params: null, ultima: null }); return st.get(d); };
  const TEMI = ['gaia/devices/+/show_scenes', 'gaia/devices/+/dmx_live', 'gaia/device/+/status'];
  const abbona = () => mqtt.subscribe(TEMI);
  const onMsg = (topic, buf) => {
    const t = topic.split('/'), d = t[2], che = t[3];
    if (t[0] !== 'gaia' || !['show_scenes', 'dmx_live', 'status'].includes(che) || d !== id()) return;
    let j; try { j = JSON.parse(buf); } catch { return; }
    const s = di(d);
    if (che === 'show_scenes') { s.scene = Object.fromEntries((j.params?.show_scene_catalog || []).map(x => [x.id, x])); return; }
    if (che === 'status') { s.params = j.params || null; return; }
    const a = j.scene; if (!a || a.source !== 'cue' || j.blackout || !s.scene || !s.params) return;
    const k = a.scene + '#' + a.cue + '#' + a.ts; if (k === s.ultima) return;
    s.ultima = k;
    for (const c of mancanti(s.scene[a.scene], s.params)) {
      mqtt.publish(`gaia/device/${d}/command`, JSON.stringify({ action: 'set', ...c }));
      s.params[c.param] = c.value;
      log(`Luci: scena ${a.scene}, ${c.param} -> ${c.value} (gruppo che la scena non conosce)`);
    }
  };
  if (mqtt.connected) abbona();
  mqtt.on('connect', abbona); mqtt.on('message', onMsg);
  return { stop() { mqtt.off?.('connect', abbona); mqtt.off?.('message', onMsg); } };
}

module.exports = { mancanti, startLuciPalette };
