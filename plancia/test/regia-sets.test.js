'use strict';

// Set della Regia dei progetti (regia-sets.js): un file per progetto in data/regia.

const assert = require('node:assert/strict');
const { test } = require('node:test');
const fs = require('fs');
const os = require('os');
const path = require('path');
const regiaSets = require('../regia-sets');

test('il set del progetto si scrive e si rilegge', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'regia-sets-'));
  try {
    const r = regiaSets.create(dir);
    const none = await r.read('proj-abc');
    assert.equal(none.set, null);
    assert.ok(none.path.endsWith(path.join('regia', 'proj-abc.regia.json')));
    const set = { setname: 'Prova', ch: [{ src: 'plasma' }], tl: { dur: 60, tracks: [] } };
    await r.write('proj-abc', set);
    const back = await r.read('proj-abc');
    assert.deepEqual(back.set, set);
    assert.ok(back.mtime > 0);
    // niente file temporanei rimasti
    assert.deepEqual(fs.readdirSync(path.join(dir, 'regia')), ['proj-abc.regia.json']);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('rifiuta cio\' che non e\' un set e gli id strani', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'regia-sets-'));
  try {
    const r = regiaSets.create(dir);
    await assert.rejects(r.write('p', null));
    await assert.rejects(r.write('p', [1, 2]));
    await assert.rejects(r.write('p', { foo: 1 }));
    assert.throws(() => r.file(''));
    // un id con barre resta dentro la cartella
    assert.equal(path.dirname(r.file('../../x')), path.join(dir, 'regia'));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
