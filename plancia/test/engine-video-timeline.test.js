'use strict';

// Traccia VIDEO MOTORE (vecchia): conversione delle cue in clip (per il montaggio della Regia) e
// collegamento del bridge al motore, solo in ascolto (engine-video-timeline.js), con un motore finto.

const assert = require('node:assert/strict');
const { test } = require('node:test');
const { WebSocketServer } = require('ws');
const { engineClips, startEngineWatch } = require('../engine-video-timeline');

const sleep = ms => new Promise(r => setTimeout(r, ms));

test('cue -> clip: dissolvenza incrociata, stop, fine propria, punto nel file e loop', () => {
  const c = engineClips([
    { time: 20, src: 'testcard', fade: 2 },
    { time: 0, src: 'plasma', fade: 0, label: 'Apertura' },
    { time: 10, src: 'm:prove/a.mp4', fade: 2, in: 5, loop: false },
    { time: 30, src: 'stop', fade: 3 },
    { time: 40, src: 'tunnel', fade: 1, until: 50 },
    { time: 60, src: 'ndi:PC (Uscita)', fade: 99 },
  ]);
  assert.deepEqual(c.map(x => x.src), ['plasma', 'm:prove/a.mp4', 'testcard', 'tunnel', 'ndi:PC (Uscita)']);
  // il plasma resta fino alla fine della dissolvenza della cue dopo (10 + 2), sfumando in 2
  assert.deepEqual([c[0].t, c[0].d, c[0].fi, c[0].fo, c[0].label], [0, 12, 0, 2, 'Apertura']);
  // il file: entra in 2, parte da 5 s nel file, senza loop, sostituito dal cartello a 20 (+2)
  assert.deepEqual([c[1].t, c[1].d, c[1].fi, c[1].fo, c[1].in, c[1].loop], [10, 12, 2, 2, 5, false]);
  // lo stop a 30 sfuma il cartello in 3 s
  assert.deepEqual([c[2].t, c[2].d, c[2].fo], [20, 13, 3]);
  // fine propria (until): finisce a 50 sfumando con la sua dissolvenza, poi vuoto
  assert.deepEqual([c[3].t, c[3].d, c[3].fi, c[3].fo], [40, 10, 1, 1]);
  // l'ultima resta; dissolvenza limitata a 30 s; loop di default
  assert.deepEqual([c[4].d, c[4].fi, c[4].fo, c[4].loop], [1e6, 30, 0, true]);
});

test('cue -> clip: senza fade e' + "'" + ' uno stacco; cue incomplete o fuori ordine ignorate o ordinate', () => {
  const c = engineClips([{ time: 5, src: 'grid' }, { time: 'x', src: 'bars' }, { time: 1, src: '' }, null, { time: 2, src: 'tunnel' }]);
  assert.deepEqual(c.map(x => [x.src, x.t, x.d, x.fi, x.fo]), [['tunnel', 2, 3, 0, 0], ['grid', 5, 1e6, 0, 0]]);
  assert.deepEqual(engineClips(undefined), []);
  // until oltre la cue dopo: vale la cue dopo
  assert.equal(engineClips([{ time: 0, src: 'plasma', until: 20 }, { time: 10, src: 'grid', fade: 1 }])[0].d, 11);
});

test('bridge: ascolta il motore (sorgenti, anteprime NDI) e non gli manda niente, anche dopo una ricollegata', async () => {
  const wss = new WebSocketServer({ port: 0 });
  await new Promise(r => wss.on('listening', r));
  const got = [];
  let conns = 0, last = null;
  wss.on('connection', s => {
    conns++; last = s;
    s.on('message', d => got.push(JSON.parse(d)));
    s.send(JSON.stringify({ type: 'state', sources: { ndi: [{ name: 'PC (Uscita)', url: '1.2.3.4:5961' }], cams: [] }, ndi_previews: { 'PC (Uscita)': 'ok' } }));
  });
  const bcs = [];
  const w = startEngineWatch({ broadcast: m => bcs.push(m), url: `ws://127.0.0.1:${wss.address().port}`, reconnectMs: 50 });
  try {
    await sleep(300);
    const st = bcs.filter(m => m.type === 'engine_vtl').pop().state;
    assert.equal(st.engine, true);
    assert.equal(st.sources.ndi[0].name, 'PC (Uscita)');
    assert.deepEqual(st.ndiPv, { 'PC (Uscita)': 'ok' });
    // il motore si riavvia: si ricollega, sempre senza mandare niente (niente tl.set)
    last.terminate();
    await sleep(400);
    assert.equal(conns, 2);
    assert.equal(got.length, 0);
    assert.equal(w.state().engine, true);
  } finally {
    w.stop();
    await new Promise(r => wss.close(r));
  }
});
