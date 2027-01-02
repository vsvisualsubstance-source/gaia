'use strict';
// MIDI in ingresso: controller fisici (fader, pad, pedale) e MIDI in rete
// (rtpMIDI) verso la Plancia.
//
// I comandi li esegue il BRIDGE, una volta sola e anche con tutti i tablet
// chiusi: se ogni pagina aperta eseguisse il MIDI, lo stesso fader partirebbe
// N volte e ogni pagina salverebbe il layout. Le pagine ricevono il ritorno
// (lo stesso OSC, come da un altro tablet) e il messaggio grezzo per
// "Impara MIDI".
//
// Mappature, tutte nel layout condiviso (state.json):
//   widget fader/knob/button: w.midi = {ch, cc} oppure {ch, note} (pulsanti)
//   azioni: layout.midiActions = {panic, go, back}: {ch, cc} o {ch, note}
//     panic = /dmx/blackout 1 a DMX Master + blackout del laser gateway; video, PatchDeck e tracce: mano-mia.js
//     go/back = gaia/show/clock/command (come i pulsanti della timeline)
//
// Porte: MIDI_IN non impostata = tutte; "off" = nessuna; altrimenti nomi
// (anche parziali) separati da virgola. Con una porta virtuale di loopback
// (loopMIDI usata anche come MIDI_OUT) limitare MIDI_IN per non rientrare. Le porte collegate dopo si aprono da sole (controllo
// ogni 3 s), quelle scollegate si chiudono.

const ACTIONS = ['panic', 'go', 'back'];

// evento easymidi -> {kind:'cc'|'note', ch:1..16, n, v:0..127, on}
function normalize(type, msg) {
  const ch = ((msg.channel | 0) & 15) + 1;
  if (type === 'cc') return { kind: 'cc', ch, n: msg.controller & 127, v: msg.value & 127, on: (msg.value & 127) >= 64 };
  if (type === 'noteon') return { kind: 'note', ch, n: msg.note & 127, v: msg.velocity & 127, on: (msg.velocity & 127) > 0 };
  if (type === 'noteoff') return { kind: 'note', ch, n: msg.note & 127, v: 0, on: false };
  return null;
}

// mappatura {ch, cc} o {ch, note}: cc '' o assente = nessuna
function matches(map, m) {
  if (!map || typeof map !== 'object' || (+map.ch || 1) !== m.ch) return false;
  if (m.kind === 'cc') return map.cc !== '' && map.cc != null && +map.cc === m.n;
  return map.note !== '' && map.note != null && +map.note === m.n;
}

const MIDI_TYPES = new Set(['fader', 'knob', 'button']);
const num = (v, d) => (Number.isFinite(+v) ? +v : d);

// Un messaggio MIDI -> cosa fare. state ricorda pulsanti premuti e
// interruttori (id -> bool) tra un messaggio e l'altro.
//   {osc: [{address, args, channel}], mqtt: [{topic, payload}], hits: [...]}
function midiActions(m, layout, state, { laserId = 'laser-ops', clockTopic = 'gaia/show/clock/command' } = {}) {
  const out = { osc: [], mqtt: [], hits: [] };
  if (!m || !layout) return out;
  const pressed = state.pressed || (state.pressed = {});
  const toggles = state.toggles || (state.toggles = {});
  // fronte di salita per pulsanti e azioni: premuto adesso e non prima
  const rising = key => { const was = !!pressed[key]; pressed[key] = m.on; return m.on && !was; };

  for (const page of layout.pages || []) for (const w of page.widgets || []) {
    if (!MIDI_TYPES.has(w.type) || !w.addr || !matches(w.midi, m)) continue;
    const min = num(w.min, 0), max = num(w.max, 1), channel = w.oscChannel || 'default';
    if (w.type === 'button') {
      let on;
      if (w.mode === 'toggle') {
        if (!rising('w:' + w.id)) continue;
        if (!(w.id in toggles)) toggles[w.id] = !!w.value;
        on = toggles[w.id] = !toggles[w.id];
      } else {
        const before = !!pressed['w:' + w.id];
        pressed['w:' + w.id] = m.on;
        if (before === m.on) continue;   // ripetizioni dello stesso stato
        on = m.on;
      }
      out.osc.push({ address: w.addr, args: [on ? max : min], channel });
      out.hits.push(w.id);
    } else if (m.kind === 'cc') {   // fader e manopole: solo CC, 0..127 nel range
      out.osc.push({ address: w.addr, args: [+(min + (m.v / 127) * (max - min)).toFixed(4)], channel });
      out.hits.push(w.id);
    }
  }

  const acts = layout.midiActions || {};
  for (const a of ACTIONS) {
    if (!matches(acts[a], m) || !rising('a:' + a)) continue;
    out.hits.push(a);
    if (a === 'panic') {
      out.osc.push({ address: '/dmx/blackout', args: [1], channel: 'default' });
      out.mqtt.push({ topic: `gaia/device/${laserId}/command`, payload: { action: 'blackout' } });
    } else out.mqtt.push({ topic: clockTopic, payload: { action: a, from: 'bridge-midi' } });
  }
  return out;
}

// Porte MIDI in ingresso, aperte da un processo a parte (midi-in-proc.js): se la libreria MIDI cade o una porta
// resta sorda si rifa' solo quello, in meno di un secondo, e la Plancia resta su. Senza easymidi (pacchetto
// opzionale) non fa niente. isOff(nome): porta spenta dalla Plancia (devices-config.js).
// avvia(porte): fa partire il processo (i test ne danno uno finto)
const RIAPRI_MAX = 4;   // tentativi su una porta muta: dopo si smette, per non disturbare gli altri controller
function avviaProc(porte, { pollMs, provaMs }) {
  return require('child_process').fork(require('path').join(__dirname, 'midi-in-proc.js'), [JSON.stringify({ porte, pollMs, provaMs })], { windowsHide: true });
}
function startMidiIn({ onMessage, onPorts = () => {}, exclude = [], isOff = () => false, log = console.log, pollMs = 3000, provaMs = 30000, ripresaMs = 1000, avvia = avviaProc }) {
  const none = { ports: () => [], available: () => [], rescan() {}, stop() {} };
  if (avvia === avviaProc) { try { require.resolve('easymidi'); } catch { return none; } }
  const want = (process.env.MIDI_IN ?? '').trim();
  if (want.toLowerCase() === 'off') return none;
  const names = want ? want.split(',').map(s => s.trim().toLowerCase()).filter(Boolean) : null;
  const ex = exclude.filter(Boolean).map(s => s.toLowerCase());
  const wanted = name => !ex.includes(name.toLowerCase()) && (!names || names.some(n => name.toLowerCase().includes(n))) && !isOff(name);
  let proc = null, timer = null, fermo = false, cadute = 0;
  let lista = [], prima = null, base = null, chieste = [];   // base = elenco con cui il processo di adesso ha aperto le porte
  const aperte = new Set(), prove = new Map();
  const avvisa = () => onPorts([...aperte]);
  function parti(porte) {
    clearTimeout(timer); timer = null;
    const vecchio = proc; proc = null;
    if (vecchio) { vecchio.removeAllListeners(); vecchio.on('error', () => {}); vecchio.kill(); }
    chieste = porte; aperte.clear();
    const p = proc = avvia(porte, { pollMs, provaMs });
    let attese = porte.length;
    p.on('message', x => {
      if (p !== proc) return;
      if (x.t === 'm') { const m = normalize(x.type, x.msg); if (m) onMessage(m, x.name); }
      else if (x.t === 'elenco') elenco(x.list);
      else if (x.t === 'aperta') { aperte.add(x.name); log(`MIDI in: aperta "${x.name}"`); if (--attese <= 0) avvisa(); }
      else if (x.t === 'errore') { log(`MIDI in: "${x.name}" non si apre (${x.e})`); if (--attese <= 0) avvisa(); }
      else if (x.t === 'vivo') { cadute = 0; prove.delete(x.name); }
      else if (x.t === 'muto') {
        const n = (prove.get(x.name) || 0) + 1; prove.set(x.name, n);
        if (n <= RIAPRI_MAX) { log(`MIDI in: "${x.name}" non risponde, riapro le porte (${n})`); parti(chieste); }
        else if (n === RIAPRI_MAX + 1) log(`MIDI in: "${x.name}" ancora muta dopo ${RIAPRI_MAX} tentativi: stacca e riattacca il controller`);
      }
    });
    p.on('error', e => { if (p === proc) log('MIDI in: ' + e.message); });
    p.on('exit', code => {
      if (p !== proc || fermo) return;
      proc = null; cadute++;
      log(`MIDI in: processo MIDI uscito (${code}), riparte`);
      // il controller staccato puo' non esserci piu': si riparte dall'elenco nuovo, non dalle porte di prima
      base = prima = null;
      timer = setTimeout(() => parti([]), Math.min(15000, ripresaMs * cadute));
    });
    if (!porte.length) avvisa();
  }
  function elenco(list) {
    lista = list;
    // si apre solo un elenco fermo da un giro (mentre un dispositivo si collega Windows mostra per un
    // attimo nomi illeggibili); alla partenza subito
    const key = list.join('|'), stabile = prima === null || key === prima; prima = key;
    if (!stabile) return;
    const volute = list.filter(wanted);
    // elenco cambiato (staccato e riattaccato, porte rinumerate): le porte aperte restano legate al
    // dispositivo vecchio -> si riaprono tutte
    if (volute.join('|') === chieste.join('|') && (base === null || key === base)) { base = key; return; }
    if (base !== null && key !== base) { log('MIDI in: elenco porte cambiato, riapro'); prove.clear(); }
    base = key;
    parti(volute);
  }
  parti([]);
  return {
    ports: () => [...aperte], available: () => lista.slice(),
    rescan: () => { prove.clear(); elenco(lista); },
    stop() { fermo = true; clearTimeout(timer); if (proc) { proc.removeAllListeners(); proc.kill(); proc = null; } },
  };
}

module.exports = { ACTIONS, normalize, matches, midiActions, startMidiIn };
