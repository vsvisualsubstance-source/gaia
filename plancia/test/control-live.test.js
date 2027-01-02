'use strict';

const assert = require('node:assert/strict');
const { test } = require('node:test');
const { WebSocketServer } = require('ws');
const { startControl } = require('../control-live');

const sleep = ms => new Promise(r => setTimeout(r, ms));

test('live: APC40 output gets init + LEDs, MIDI drives OSC, MQTT and the video engine', async () => {
  const sent = [];
  class Output { constructor(name) { this.name = name; } send(type, msg) { sent.push([type, msg]); } close() { sent.push(['close']); } }
  const easymidi = { getOutputs: () => ['GS Wavetable', '2- Akai APC40'], Output };
  // finto motore video
  const wss = new WebSocketServer({ port: 0, host: '127.0.0.1' });
  await new Promise(r => wss.on('listening', r));
  const got = [];
  wss.on('connection', s => {
    s.on('message', d => got.push(JSON.parse(d)));
    s.send(JSON.stringify({ type: 'state', blackout: false, mix: { xf: 0 }, master: 1, ch: [{ fader: 0 }], scenes: { full: [true], last: 0, running: false } }));
  });
  const layout = { control: { maps: [
    { id: 'p', src: { kind: 'note', ch: 1, n: 0x35, profile: 'apc40' }, t: { type: 'dmx.scene', index: 3 } },
    { id: 'f', src: { kind: 'cc', ch: 1, n: 7, profile: 'apc40' }, t: { type: 'video.fader', ch: 0 } },
    { id: 'g', src: { kind: 'note', ch: 1, n: 0x5B, profile: 'apc40' }, t: { type: 'show.go' } },
    { id: 'v', src: { kind: 'note', ch: 1, n: 0x52, profile: 'apc40' }, t: { type: 'video.scene', k: 0 } },
  ] } };
  const osc = [], mqtt = [], logs = [];
  const c = startControl({ getLayout: () => layout, sendOsc: (a, args) => osc.push([a, args]), publish: (t, p) => mqtt.push([t, p]), log: m => logs.push(m), easymidi, videoPort: wss.address().port, ledMs: 20 });
  try {
    c.onPorts(['Akai APC40']);
    assert.equal(c.status().ports[0].out, '2- Akai APC40');
    assert.deepEqual(sent[0], ['sysex', [0xF0, 0x47, 0x7F, 0x73, 0x60, 0x00, 0x04, 0x42, 0x01, 0x00, 0x00, 0xF7]]);
    for (let i = 0; i < 50 && !c.status().video; i++) await sleep(20);
    assert.equal(c.status().video, true);
    await sleep(80);
    // LED: scena DMX mappata in giallo (in attesa), scene launch 1 acceso (scena video 0 = ultima)
    const led = (n, ch = 0) => sent.filter(([t, m]) => t === 'noteon' && m.note === n && m.channel === ch).pop()?.[1].velocity;
    assert.equal(led(0x35), 5);
    assert.equal(led(0x52), 1);
    assert.equal(led(0x36), 0);   // non mappato: spento
    c.onMidi({ kind: 'note', ch: 1, n: 0x35, v: 127, on: true }, 'Akai APC40');
    assert.deepEqual(osc, [['/dmx/scene', [3]]]);
    await sleep(60);
    assert.equal(led(0x35), 1);   // scena attiva: verde
    c.onMidi({ kind: 'cc', ch: 1, n: 7, v: 127, on: true }, 'Akai APC40');   // presa: il fader video e' a 0, ignorato
    c.onMidi({ kind: 'cc', ch: 1, n: 7, v: 1, on: false }, 'Akai APC40');
    c.onMidi({ kind: 'cc', ch: 1, n: 7, v: 127, on: true }, 'Akai APC40');
    c.onMidi({ kind: 'note', ch: 1, n: 0x5B, v: 127, on: true }, 'Akai APC40');
    assert.deepEqual(mqtt, [['gaia/show/clock/command', { action: 'go', from: 'bridge-control' }]]);
    await sleep(60);
    assert.deepEqual(got, [{ cmd: 'ch.set', ch: 0, fader: 0.0079 }, { cmd: 'ch.set', ch: 0, fader: 1 }]);
    // altra porta senza profilo: le mappature 'apc40' non valgono
    c.onMidi({ kind: 'note', ch: 1, n: 0x5B, v: 127, on: true }, 'LPD8');
    assert.equal(mqtt.length, 1);
    // controller scollegato: LED spenti e uscita chiusa
    c.onPorts([]);
    assert.deepEqual(sent[sent.length - 1], ['close']);
    assert.equal(c.status().ports.length, 0);
  } finally { c.stop(); wss.close(); }
});

test('live: no maps, no output, no video engine: nothing breaks', async () => {
  const c = startControl({ getLayout: () => ({}), sendOsc: () => assert.fail(), publish: () => assert.fail(), log: () => {}, easymidi: { getOutputs: () => [], Output: class {} }, videoPort: 1, ledMs: 20 });
  try {
    c.onPorts(['Akai APC40']);
    assert.equal(c.onMidi({ kind: 'cc', ch: 1, n: 7, v: 1 }, 'Akai APC40'), null);
    assert.deepEqual(c.status(), { ports: [], video: false, maps: 0 });
  } finally { c.stop(); }
});

test('senza controlli assegnati i LED non si toccano: possono essere di un altro programma', async () => {
  const sent = [];
  class Output { send(type, msg) { sent.push([type, msg]); } close() { sent.push(['close']); } }
  let layout = {};
  const c = startControl({ getLayout: () => layout, sendOsc() {}, publish() {}, log() {}, easymidi: { getOutputs: () => ['APC40 mkII'], Output }, videoPort: 1, ledMs: 5, refreshMs: 10 });
  try {
    c.onPorts(['APC40 mkII']);
    await sleep(60);
    assert.deepEqual(sent, []);
    layout = { control: { maps: [{ id: 'p', src: { kind: 'note', ch: 1, n: 0, profile: 'apc40mk2' }, t: { type: 'dmx.scene', index: 3 } }] } };
    await sleep(40);
    assert.ok(sent.some(x => x[0] === 'sysex') && sent.some(x => x[0] === 'noteon'));
    layout = {}; await sleep(40);           // tolta l'assegnazione: si spengono una volta, poi basta
    const n = sent.length; await sleep(40);
    assert.equal(sent.length, n);
    c.onPorts([]);
    assert.deepEqual(sent.slice(n), [['close']]);
  } finally { c.stop(); }
});
