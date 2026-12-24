'use strict';
// Voce di Gaia nella Plancia (gaia-voice.js) con un Piper finto: pulizia del testo, una frase alla
// volta, wav letto e cancellato, Piper che si ferma.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { EventEmitter } = require('events');
const { Voice, clean } = require('../gaia-voice');

// Piper finto: per ogni riga JSON scrive il file e stampa il percorso; dead = esce subito
function fakePiper({ dead = false } = {}) {
  const spawned = [];
  const spawnFn = () => {
    const p = new EventEmitter(), lines = [];
    p.stdout = new EventEmitter(); p.stdout.setEncoding = () => {};
    p.stderr = new EventEmitter();
    p.stdin = { write: l => { lines.push(JSON.parse(l)); if (dead) return setImmediate(() => p.emit('exit', 1));
      const j = JSON.parse(l); setTimeout(() => { fs.writeFileSync(j.output_file, 'RIFF' + j.text); p.stdout.emit('data', j.output_file + '\n'); }, 5); } };
    p.kill = () => p.emit('exit', null);
    p.lines = lines; spawned.push(p); return p;
  };
  return { spawned, spawnFn };
}
const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'gvtest'));
const files = () => { const d = tmp(), exe = path.join(d, 'piper.exe'), model = path.join(d, 'v.onnx'); fs.writeFileSync(exe, ''); fs.writeFileSync(model, ''); return { exe, model, outDir: path.join(d, 'out') }; };

test('clean: niente markup, link, emoji, spazi doppi; taglio a 1200', () => {
  assert.equal(clean('**Ciao** <b>a</b> tutti 🌟 https://x.it/y  ok'), 'Ciao a tutti ok');
  assert.equal(clean('  '), '');
  assert.equal(clean('a'.repeat(2000)).length, 1200);
});

test('say: una frase alla volta, un solo Piper, il wav si legge e si cancella', async () => {
  const fp = fakePiper(), v = new Voice({ ...files(), spawnFn: fp.spawnFn });
  const [a, b] = await Promise.all([v.say('Prima.'), v.say('Seconda 🌟')]);
  assert.equal(a.toString(), 'RIFFPrima.'); assert.equal(b.toString(), 'RIFFSeconda');
  assert.equal(fp.spawned.length, 1);
  assert.deepEqual(fp.spawned[0].lines.map(l => l.text), ['Prima.', 'Seconda']);
  await new Promise(r => setTimeout(r, 30));
  assert.equal(fs.readdirSync(v.outDir).length, 0);
});

test('say: errori chiari (testo vuoto, Piper che manca, Piper che si ferma) e si riparte', async () => {
  await assert.rejects(new Voice(files()).say('  '), /niente da dire/);
  await assert.rejects(new Voice({ exe: 'C:/non/c/e/piper.exe', model: 'x' }).say('ciao'), /mancano/);
  const dead = fakePiper({ dead: true }), v = new Voice({ ...files(), spawnFn: dead.spawnFn });
  await assert.rejects(v.say('ciao'), /si è fermato/);
  assert.equal(v.info().running, false);
  // la frase dopo riaccende Piper
  const ok = fakePiper(); v.spawnFn = ok.spawnFn;
  assert.equal((await v.say('di nuovo')).toString(), 'RIFFdi nuovo');
});
