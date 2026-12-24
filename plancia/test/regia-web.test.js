'use strict';
// regia/build-web.js: i generatori-pagina finiscono dentro regia.html, identici, a righe corte
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { assembla } = require('../regia/build-web');

const dir = path.join(__dirname, '..', 'regia');
const index = fs.readFileSync(path.join(dir, 'index.html'), 'utf8');
const leggi = k => { const f = path.join(dir, 'gen', k + '.html'); return fs.existsSync(f) ? fs.readFileSync(f, 'utf8') : null; };

test('ogni pagina di gen/ e\' in PAGEGEN e torna identica dal blocco incorporato', () => {
  const { html, conti, max } = assembla(index, leggi);
  const pagine = fs.readdirSync(path.join(dir, 'gen')).filter(f => f.endsWith('.html')).map(f => f.slice(0, -5)).sort();
  assert.deepEqual(Object.keys(conti).sort(), pagine);
  for (const k of pagine) {
    const m = html.match(new RegExp(`<script type="text/plain" id="gen-${k}">([^<]*)</script>`));
    assert.ok(m, k);
    assert.ok(Buffer.from(m[1], 'base64').toString('utf8') === leggi(k), k + ' diverso');
    assert.ok(m.index < html.indexOf('const PAGEGEN='), k + ' va prima dello script');
  }
  assert.ok(max < 1048576);
  assert.ok(html.includes('f.srcdoc=inc'));
});

test('si ferma se manca una pagina, se pgEnsure e\' cambiata o se e\' gia\' assemblata', () => {
  assert.throws(() => assembla(index, () => null), /manca il generatore/);
  assert.throws(() => assembla(index.replace('f.src=PAGEGEN[key];', ''), leggi), /compare 0 volte/);
  assert.throws(() => assembla(assembla(index, leggi).html, leggi), /gia' assemblata/);
});
