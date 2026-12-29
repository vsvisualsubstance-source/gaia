'use strict';
// Regia web v66: i Tessuti dentro la pagina e i set salvati coi nomi di prima
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { controlla, spezza } = require('../regia/build-web');

const dir = path.join(__dirname, '..', 'regia');
const index = require('../regia/build').build();

test('i 21 Tessuti sono dentro la pagina e sul sito nessuna riga supera il limite dell\'hosting', () => {
  const sito = spezza(index), { tessuti, max } = controlla(sito);
  assert.equal(tessuti.length, 21);
  // ricuciti come fa la pagina sono identici
  const dati = (h, f) => JSON.parse(h.match(/id="tesdata">([^<]*)</)[1], f);
  assert.deepEqual(dati(sito, (k, v) => (Array.isArray(v) ? v.join('') : v)), dati(index));
  assert.ok(sito.includes("Array.isArray(v)?v.join(''):v"));
  for (const [k] of tessuti) assert.ok(index.includes(`${k}:'Tessuto`), k + ' non e\' nel menu');
  assert.ok(max < 1048576);
  assert.throws(() => controlla(sito + '\n' + 'x'.repeat(1048577)), /supera il limite/);
  assert.throws(() => controlla('<html></html>'), /tesdata/);
});

test('niente da internet all\'apertura: i font sono i nostri', () => {
  assert.ok(!/fonts\.googleapis/.test(index));
  assert.ok(index.includes('href="fonts/fonts.css"'));
});

test('un set di prima diventa della v56, coi suoi valori', () => {
  const js = fs.readFileSync(path.join(dir, 'src', 'gaia.js'), 'utf8').replace(/\r\n/g, '\n').split('//@@ vecchi\n')[1].split('\n//@@ ')[0];
  const nomiVecchi = new Function(js + ';return nomiVecchi')();
  const o = nomiVecchi({
    ch: [
      { src: 'lava', lava: { contr: 1.5, col: ['#ff0000'] }, tes: { speed: 1, zoom: 0.3 } },
      { src: 'tessuto', tes: { speed: 0.5, relief: 0.7 } },
      { src: 'linee', linee: { forma: 2 } },
      { src: 'm:uno.mp4' }, { src: 'spectra', tes: { speed: 1 } }, null,
    ],
    scenes: [null, { ch: [{ src: 'veli' }] }],
    show: { cues: [{ src: 'tessuto' }, { src: 'a:brano.wav' }] },
    tl: { tracks: [{ type: 'clip', items: [{ src: 'corde2' }, { src: 'plasma' }] }, { type: 'param' }] },
  });
  assert.deepEqual(o.ch.map(c => c && c.src), ['tes_lava', 'tes_v8', 'tes_curve', 'm:uno.mp4', 'spectra', null]);
  assert.deepEqual(JSON.parse(o.ch[0].tes.tes_lava), { contr: 1.5, col: ['#ff0000'] });
  assert.equal(JSON.parse(o.ch[1].tes.tes_v8).relief, 0.7);
  assert.deepEqual(o.ch[1].etes, { speed: 0.5, relief: 0.7 });
  assert.equal(JSON.parse(o.ch[2].tes.tes_curve).forma, 2);
  assert.deepEqual(o.ch[4].tes, {});
  assert.deepEqual([o.scenes[1].ch[0].src, o.show.cues[0].src, o.show.cues[1].src, o.tl.tracks[0].items[0].src, o.tl.tracks[0].items[1].src], ['tes_veli', 'tes_v8', 'a:brano.wav', 'tes_corde', 'plasma']);
  // ogni Tessuto che le App salvano col nome del motore torna alla sua pagina
  const rs = fs.readFileSync(path.join(__dirname, '..', '..', 'gaia-link', 'src', 'regia.rs'), 'utf8');
  const v56 = [...rs.split('pub const V56:')[1].split('];')[0].matchAll(/\("(tes_\w+)", "(\w+)"\)/g)].filter(m => m[1] !== 'tes_linee');
  assert.equal(v56.length, 21);
  for (const [, pagina, app] of v56) {
    const c = nomiVecchi({ ch: [{ src: app, ...(app === 'tessuto' ? {} : { [app]: { uno: 1 } }) }] }).ch[0];
    assert.equal(c.src, pagina);
    if (app !== 'tessuto') assert.equal(c.tes[pagina], '{"uno":1}', app);
  }
  // la seconda volta non cambia niente
  const a = JSON.stringify(o); nomiVecchi(o); assert.equal(JSON.stringify(o), a);
  // salvato dalla Regia App: i valori dei Tessuti che lei non fa ancora (tes56) tornano al loro posto
  const r = nomiVecchi({ ch: [{ src: 'tes_blob', tes: { speed: 1 }, tes56: { tes_blob: '{"a":2}' }, lava: { contr: 1 } }] }).ch[0];
  assert.deepEqual([r.src, r.tes.tes_blob, r.tes.tes_lava, r.tes56, r.etes.speed], ['tes_blob', '{"a":2}', '{"contr":1}', undefined, 1]);
});
