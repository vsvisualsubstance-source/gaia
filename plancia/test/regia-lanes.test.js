'use strict';

// Corsie REGIA della timeline (src/55-regia-lanes.js): il montaggio della Regia in sola lettura.

const assert = require('node:assert/strict');
const { test } = require('node:test');
const fs = require('fs');
const path = require('path');
const vm = require('vm');

function load(L, set) {
  const ctx = {
    L, refreshed: 0, fetched: [],
    now: () => 1e9,
    esc: s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c])),
    formatCueTime: t => `${Math.floor(t / 60)}:${String(Math.round(t % 60)).padStart(2, '0')}`,
    showInfo() {}, showError() {},
    fetch: url => { ctx.fetched.push(url); return new Promise(() => {}); },
  };
  ctx.refreshShowTimelines = () => { ctx.refreshed++; };
  vm.createContext(ctx);
  vm.runInContext(fs.readFileSync(path.join(__dirname, '..', 'src', '55-regia-lanes.js'), 'utf8'), ctx);
  if (set !== undefined) vm.runInContext('RGS', ctx).id = L._projectId, vm.runInContext('RGS', ctx).set = set, vm.runInContext('RGS', ctx).at = 1e9;
  return ctx;
}

const set = { ch: [{}, {}], tl: { dur: 60, tracks: [
  { type: 'clip', ch: 1, items: [{ t: 12, d: 32, src: 'm:C:/video/giro.mp4', fi: 2, fo: 4 }] },
  { type: 'black', items: [] },
  { type: 'clip', ch: 0, items: [{ t: 0, d: 20, src: 'plasma', aud: { gain: 1 } }, { t: 30, d: 10, src: 'text', txt: { text: 'Titolo <b>' } }] },
  { type: 'auto', path: 'xf', keys: [{ t: 0, v: 0 }] },
  { type: 'audio', items: [{ t: 0, d: 50, src: 'a:D:/musica/brano.wav' }] },
  { type: 'cue', items: [{ t: 25, k: 2, f: 3 }] },
] } };

test('una corsia per traccia con contenuto, in ordine, sola lettura', () => {
  const c = load({ _projectId: 'p1', _projectName: 'Prova' }, set);
  const html = c.rgLaneHtml({ readonly: false }, 100);
  const heads = [...html.matchAll(/REGIA · ([A-Z0-9]+)/g)].map(m => m[1]);
  assert.deepEqual(heads, ['CH1', 'CH2', 'AUDIO', 'SCENE']);
  assert.match(html, /Plasma/);
  assert.match(html, /FX audio/);
  assert.match(html, /giro\.mp4/);
  assert.match(html, /brano\.wav/);
  assert.match(html, /Scena 3/);
  assert.match(html, /Titolo &lt;b&gt;/);
  // una sola volta il pulsante per aprire la Regia; niente parti che si toccano o trascinano
  assert.equal((html.match(/data-act="rgopen"/g) || []).length, 1);
  assert.doesNotMatch(html, /tl-tlane|data-ci=|tl-rz/);
  // posizione e larghezza in percentuale della durata dello show
  assert.match(html, /left:12%;width:32%/);
  assert.equal(c.rgCount(), 5);
});

test('senza progetto o senza set: una corsia con il messaggio', () => {
  let c = load({}, null);
  assert.match(c.rgLaneHtml({}, 60), /nessun progetto aperto/);
  c = load({ _projectId: 'p1' }, null);
  assert.match(c.rgLaneHtml({}, 60), /nessun montaggio/);
  // pagina in sola lettura: niente pulsante
  assert.doesNotMatch(c.rgLaneHtml({ readonly: true }, 60), /rgopen/);
});

test('chiede il set del progetto al bridge, poi solo se e\' cambiato', () => {
  const c = load({ _projectId: 'proj x' });
  c.rgEnsure();
  assert.equal(c.fetched[0], '/api/show/regia-set?id=proj%20x');
  const RGS = vm.runInContext('RGS', c);
  Object.assign(RGS, { id: 'proj x', mtime: 123, loading: false, at: 0 });
  c.rgEnsure();
  assert.equal(c.fetched[1], '/api/show/regia-set?id=proj%20x&since=123');
});

test('CONVERTI solo con VIDEO MOTORE e senza montaggio', () => {
  const c = load({ _projectId: 'p1' }, null);
  assert.doesNotMatch(c.rgLaneHtml({}, 60), /rgconvert/);
  c.evDoc = () => ({ cues: [{ time: 0, src: 'plasma' }] });
  assert.match(c.rgLaneHtml({}, 60), /data-act="rgconvert"/);
  assert.doesNotMatch(c.rgLaneHtml({ readonly: true }, 60), /rgconvert/);
  const c2 = load({ _projectId: 'p1' }, set);
  c2.evDoc = () => ({ cues: [{ time: 0, src: 'plasma' }] });
  assert.doesNotMatch(c2.rgLaneHtml({}, 60), /rgconvert/);
});
