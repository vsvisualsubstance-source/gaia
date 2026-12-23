'use strict';
// regia/index.html si costruisce da regia/src (regia/build.js): deve essere quella di src/
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { build } = require('../regia/build');

test('regia/index.html uguale a quella costruita da regia/src', () => {
  const cur = fs.readFileSync(path.join(__dirname, '..', 'regia', 'index.html'), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(cur === build().replace(/\r\n/g, '\n'), 'lanciare: node regia/build.js');
});

test('ogni blocco di Gaia ha il suo segnaposto e nessuno resta nella pagina finita', () => {
  const html = build();
  assert.ok(!/\/\*@gaia [\w-]+\*\//.test(html));
  assert.ok(html.includes('/* ---------- Gaia: cartella video, NDI, orologio dello show'));
});
