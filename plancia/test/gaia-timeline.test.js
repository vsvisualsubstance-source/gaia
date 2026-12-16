'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const { crossedCues, stepFrom, cueMessage, startGaiaTimeline } = require('../gaia-timeline');

const cues = [
  { time: 0, label: 'Benvenuti', action: 'say', text: 'Buonasera' },
  { time: 10, label: 'Energia', action: 'mood', dim: 'energy', delta: 20 },
  { time: 10.5, label: 'Ricordo', action: 'remember', text: 'Il pubblico canta' },
  { time: 30, label: 'Sogno', action: 'dream' },
  { time: 40, label: 'senza azione' },
];

test('Gaia: solo le cue attraversate suonando, in ordine di tempo', () => {
  assert.deepEqual(crossedCues(cues, 9.95, 10.05, 60, false), [1]);
  assert.deepEqual(crossedCues(cues, 9.9, 10.6, 60, false), [1, 2]);
  assert.deepEqual(crossedCues(cues, 10, 10.1, 60, false), [], 'la cue esattamente a prev e\' gia\' partita');
  assert.deepEqual(crossedCues(cues, 39.9, 40.1, 60, false), [], 'cue senza azione ignorata');
});

test('Gaia: seek, salti e indietro non fanno partire niente', () => {
  assert.deepEqual(crossedCues(cues, 5, 35, 60, false), [], 'seek in avanti');
  assert.deepEqual(crossedCues(cues, 35, 5, 60, false), [], 'indietro');
  assert.deepEqual(crossedCues(cues, null, 10.05, 60, false), [], 'prima posizione: niente');
  assert.deepEqual(crossedCues(cues, 59.95, 0.05, 60, false), [], 'senza loop il ritorno a 0 e\' uno stop');
});

test('Gaia: il giro del loop attraversa la cue a 0', () => {
  assert.deepEqual(crossedCues(cues, 59.95, 0.05, 60, true), [0]);
  assert.deepEqual(crossedCues(cues, 50, 0.05, 60, true), [], 'salto lungo dentro il loop');
});

test('Gaia: il jitter dell\'orologio non fa ripartire una cue', () => {
  let prev = 10.05;                        // la cue a 10 e' appena partita
  let t = stepFrom(prev, 9.98);            // nuovo stato dell'orologio un filo indietro
  assert.equal(t, 10.05);
  assert.deepEqual(crossedCues(cues, prev, t, 60, false), []);
  prev = t; t = stepFrom(prev, 10.15);
  assert.deepEqual(crossedCues(cues, prev, t, 60, false), [], 'la cue a 10 non riparte');
  assert.equal(stepFrom(30, 5), 5, 'indietro di molto (seek) si segue');
});

test('Gaia: messaggio della cue', () => {
  const m = cueMessage({ time: 10, label: 'Energia', action: 'mood', dim: 'calm', delta: '-0.2', text: '' }, { show: 'Primo' });
  assert.equal(m.action, 'mood'); assert.equal(m.dim, 'calm'); assert.equal(m.delta, -0.2); assert.equal(m.show, 'Primo');
  assert.equal('text' in m, false);
  assert.equal(cueMessage({ action: 'say', text: 'x'.repeat(900) }).text.length, 500);
});

test('Gaia: il bridge segue l\'orologio e manda le cue a gaia/show/gaia/cue', async () => {
  const sent = [], states = [];
  class FakeClient extends EventEmitter {
    constructor() { super(); this.connected = true; setImmediate(() => this.emit('connect')); }
    subscribe() {} end() {}
    publish(topic, payload) { sent.push({ topic, m: JSON.parse(payload) }); }
  }
  const client = new FakeClient();
  const doc = { active: true, cues };
  const tl = startGaiaTimeline({ getDoc: () => doc, broadcast: s => states.push(s), mqttLib: { connect: () => client }, tickMs: 20, log: () => {} });
  const clock = (seq, pos, playing = true) => client.emit('message', 'gaia/show/clock/state', Buffer.from(JSON.stringify({ master: 'a', seq, pos, playing, length: 60, loop: false, rate: 1, name: 'Primo' })));
  const wait = ms => new Promise(r => setTimeout(r, ms));
  clock(1, 9.8); clock(2, 9.8); await wait(60);
  clock(3, 10.2); await wait(60);
  assert.deepEqual(sent.map(s => s.m.label), ['Energia']);
  assert.equal(sent[0].topic, 'gaia/show/gaia/cue');
  assert.equal(sent[0].m.show, 'Primo');
  clock(4, 30.5); await wait(60);   // salto: il sogno a 30 non parte
  assert.equal(sent.length, 1);
  doc.active = false; clock(5, 0.0); clock(6, 0.2); await wait(60);
  assert.equal(sent.length, 1, 'timeline spenta: niente');
  assert.equal(tl.test({ action: 'say', label: 'Prova', text: 'ciao' }), true);
  assert.equal(sent[1].m.prova, true);
  assert.ok(states.some(s => s.type === 'gaia_tl' && s.state.mqtt));
  tl.stop();
});
