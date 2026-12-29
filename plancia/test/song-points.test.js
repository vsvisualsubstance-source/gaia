'use strict';
// Ingresso e Uscita: precedenze, punti imparati dal vivo, timeline che li usa (song-points.js, audio-learn.js)
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs'), os = require('node:os'), path = require('node:path');
const { punti, aggancia, imparato } = require('../song-points');
const { nuovo, passo } = require('../audio-learn');
const { audioSegments, audioDesired } = require('../audio-timeline');
const { planMusic } = require('../src/64-timeline-music');

const M = { seconds: 240, inizio: 0.5, battuta: 2, sicura: true, sezioni: [{ t: 0, d: 32.5, tipo: 'intro', energia: 20 }, { t: 32.5, d: 160, tipo: 'pieno', energia: 90 }, { t: 192.5, d: 47.5, tipo: 'uscita', energia: 30 }] };
const prove = (k, ...v) => v.map(x => ({ [k]: x }));

test('vale il punto a mano, poi quello imparato, poi quello calcolato, uno per volta', () => {
  let p = punti(M, null);
  assert.deepEqual([p.in, p.out, p.da], [0.5, 192.5, { in: 'auto', out: 'auto' }]);
  p = punti(M, { prove: prove('in', 32.1, 33, 31.9) });
  assert.deepEqual([p.in, p.da], [32.5, { in: 'live', out: 'auto' }]);
  p = punti(M, { mano: { in: 16.5 }, prove: [...prove('in', 32, 32, 32), ...prove('out', 160, 161, 160.4)] });
  assert.deepEqual([p.in, p.out, p.da, p.vivo], [16.5, 160.5, { in: 'mano', out: 'live' }, { in: 32.5, out: 160.5 }]);
  // punti che non stanno insieme: cede quello meno sicuro; dati rotti ignorati
  p = punti(M, { mano: { in: 100 }, prove: prove('out', 60, 60, 60) });
  assert.deepEqual([p.in, p.out, p.da.out], [100, 192.5, 'auto']);
  p = punti(M, { mano: { out: 40.5 }, prove: prove('in', 32, 32, 32) });
  assert.deepEqual([p.in, p.out, p.da], [0.5, 40.5, { in: 'auto', out: 'mano' }]);
  assert.equal(punti(M, { mano: { in: 'x', out: 9999 }, prove: [null, { in: null }] }).da.in, 'auto');
  p = punti({ seconds: 100, sezioni: [], sicura: false }, null);
  assert.ok(p.in === 0 && p.out > 20 && p.out <= 100, 'brano senza mappa');
});
test('un punto si impara quando torna: tre volte e almeno la meta\'; sta sulla battuta', () => {
  assert.equal(imparato(prove('in', 32, 32), 'in', M), null);
  assert.equal(imparato(prove('in', 32, 64, 96, 128), 'in', M), null);
  assert.equal(imparato(prove('in', 32, 64, 33, 120, 32.2), 'in', M), 32.5);
  assert.equal(imparato(prove('in', 0, 0, 0, 0, 90, 91, 90, 92, 90), 'in', M), 90.5);
  assert.equal(aggancia(M, 9999), 238.5); assert.equal(aggancia(M, 0), 0.5); assert.equal(aggancia({ ...M, sicura: false }, 7.77), 7.77);
});

// mix finto: [secondo, {A: [brano, pos, fader], B: ...}] tenuto fino al prossimo; pos avanza se il deck suona
function suona(fasi, fine, mano = () => true) {
  const st = nuovo(), out = [], pos = {}; let f = null;
  for (let t = 0; t <= fine; t += 0.2) {
    const q = fasi.filter(x => x[0] <= t).pop(); if (q !== f) { f = q; for (const d of ['A', 'B']) if (q[1][d]?.[1] != null) pos[d] = q[1][d][1]; }
    const s = { decks: {}, mix: { xfader: 0 } };
    for (const d of ['A', 'B']) { const x = f[1][d]; s.decks[d] = { track: x?.[0] || null, playing: !!x, pos: pos[d] || 0 }; s.mix[d] = { fader: x ? x[2] : 0 }; if (x) pos[d] = (pos[d] || 0) + 0.2; }
    out.push(...passo(st, s, 1e6 + t * 1000, mano(t)).map(p => ({ ...p, in: p.in == null ? undefined : Math.round(p.in), out: p.out == null ? undefined : Math.round(p.out) })));
  }
  return out;
}
test('dal vivo: ingresso quando il fader si apre, uscita quando entra il brano dopo', () => {
  const l = suona([[0, { A: ['a', 16, 1] }], [90, { A: ['a', null, 1], B: ['b', 0, 0] }], [100, { A: ['a', null, 1], B: ['b', null, 0.5] }], [130, { A: ['a', null, 0], B: ['b', null, 1] }], [220, { B: ['b', null, 0] }]], 240);
  assert.deepEqual(l, [{ id: 'a', in: 16, out: 116 }, { id: 'b', in: 10, out: undefined }].map(x => x.out === undefined ? { id: x.id, in: x.in, out: undefined } : x));
});
test('dal vivo: un assaggio non e\' un\'uscita, la pausa breve non chiude, il brano corto non conta, taglio netto', () => {
  const l = suona([[0, { A: ['a', 0, 1] }], [70, { A: ['a', null, 1], B: ['b', 0, 1] }], [75, { A: ['a', null, 1] }], [100, { A: ['a', null, 0] }], [102, { A: ['a', null, 1] }], [140, { A: ['a', null, 0] }], [141, { A: ['a', null, 0], B: ['c', 30, 1] }], [230, { A: ['a', null, 0] }]], 250);
  assert.equal(l.length, 2); assert.equal(l[0].id, 'a'); assert.equal(l[0].in, 0); assert.ok(Math.abs(l[0].out - 140) <= 1, String(l[0].out));
  assert.equal(l[1].id, 'c'); assert.equal(l[1].in, 30);
});
test('dal vivo: timeline e autoplay non insegnano; ripresa a mano a brano gia\' aperto = niente ingresso', () => {
  const f = [[0, { A: ['a', 0, 1] }], [100, { A: ['a', null, 1], B: ['b', 0, 1] }], [110, { B: ['b', null, 1] }], [200, {}]];
  assert.deepEqual(suona(f, 210, () => false), []);
  const l = suona(f, 210, t => t > 20);
  assert.equal(l[0].in, undefined); assert.equal(l[0].out, 100); assert.equal(l[1].in, 0);
});

test('timeline: la cue parte dall\'ingresso, nella playlist il brano dopo entra all\'uscita', () => {
  const lens = new Map([['x', 200], ['y', 300]]), lists = new Map([['pl', ['x', 'y']]]);
  let s = audioSegments([{ time: 10, in: 30, fade: 0, src: { kind: 'track', id: 'x' } }, { time: 100, in: 16.5, fade: 8, src: { kind: 'track', id: 'y' } }], lens, lists);
  assert.deepEqual(s.map(x => [x.start, x.in, x.len, x.end]), [[10, 30, 170, 108], [100, 16.5, 283.5, 383.5]]);
  let d = audioDesired(s, 90, true); assert.equal(d.want.A.pos, 110); assert.equal(d.want.B.pos, 16.5); assert.equal(d.want.B.playing, false);
  d = audioDesired(s, 104, true); assert.equal(d.want.A.pos, 124); assert.equal(d.want.B.pos, 20.5);
  s = audioSegments([{ time: 0, fade: 4, src: { kind: 'playlist', id: 'pl', punti: { x: [20, 150] } } }], lens, lists);
  assert.deepEqual(s.map(x => [x.start, x.in, x.end]), [[0, 20, 134], [130, 0, 430]]);
  // senza punti, o con punti fuori dal brano, come prima
  const senza = audioSegments([{ time: 0, fade: 4, src: { kind: 'playlist', id: 'pl' } }], lens, lists);
  assert.deepEqual(senza.map(x => [x.start, x.in, x.end]), [[0, 0, 200], [196, 0, 496]]);
  assert.deepEqual(audioSegments([{ time: 0, fade: 4, src: { kind: 'playlist', id: 'pl', punti: { x: [500, 700], y: 'z' } } }], lens, lists), senza);
  assert.equal(audioSegments([{ time: 0, in: 900, src: { kind: 'track', id: 'x' } }], lens, lists)[0].in, 0);
});
test('piano sulla musica: ingresso e uscita a mano si rispettano, le sezioni seguono', async () => {
  const mappe = {}, T = ['a', 'b', 'c'].map((id, i) => { mappe[id] = { ...M, bpm: 120, mix: punti(M, i === 1 ? null : { mano: { in: 32.5, out: 160.5 } }) }; return { id, title: id, artist: '', seconds: 240, bpm: 120, lufs: -9, camelot: '8A' }; });
  const r = await planMusic({ bpm: 120, sections: [{ name: 'x', seconds: 400, energy: 80 }] }, T, async id => mappe[id], { bpm: 120, duration: 400 });
  r.picks.forEach((p, i) => {
    const m = mappe[p.id].mix, c = r.cues[i]; assert.equal(c.in, m.in); assert.equal(c.time, i ? r.cues[i - 1].time + mappe[r.picks[i - 1].id].mix.out - r.cues[i - 1].in : 0);
  });
  assert.ok(r.picks.length >= 3);
  assert.ok(Math.abs(r.outline.sections.reduce((a, s) => a + s.seconds, 0) - 400) < 0.05);
  const i = r.picks.findIndex(p => p.id === 'a'), s0 = r.outline.sections.find(s => s.brano === 'a');
  assert.equal(s0.tipo, 'pieno', 'l\'intro saltata non fa sezione'); assert.ok(i >= 0);
});

test('archivio: si salva, si toglie, si rifiuta, e la libreria non lo vede come un brano', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gaia-mix-')), id = '0123456789abcdef', prima = process.env.AUDIO_CACHE;
  const n = 240 * 50, w = Buffer.alloc(n * 3); for (let i = 0; i < n; i++) w.fill((i % 25) < 5 ? 220 : 60, i * 3, i * 3 + 3);
  fs.writeFileSync(path.join(dir, id + '.json'), JSON.stringify({ path: 'x/uno.mp3', seconds: 240, grid: { bpm: 120, first_beat: 0.5, confidence: 0.9 }, wave: { detail_b64: w.toString('base64') } }));
  process.env.AUDIO_CACHE = dir; delete require.cache[require.resolve('../audio-lib')];
  const lib = require('../audio-lib');
  try {
    let m = await lib.salvaMix(id, { in: 31.7 }); assert.deepEqual([m.mix.in, m.mix.da.in, m.mix.da.out], [32.5, 'mano', 'auto']);
    m = await lib.salvaMix(id, { in: 31.7, libero: true }); assert.equal(m.mix.in, 31.7);
    await assert.rejects(lib.salvaMix(id, { out: 40 }), /almeno 20 secondi/); await assert.rejects(lib.salvaMix(id, { out: 999 }), /oltre la fine/);
    await Promise.all([160, 160.6, 159.9].map(o => lib.aggiungiProva({ id, in: 0, out: o })).concat(lib.salvaMix(id, { in: 48.5 })));
    m = await lib.mappa(id); assert.deepEqual([m.mix.in, m.mix.out, m.mix.da, m.mix.prove], [48.5, 160.5, { in: 'mano', out: 'live' }, 3]);
    assert.deepEqual(await lib.puntiDi([id, 'nonvalido', 'ffffffffffffffff']), { [id]: [48.5, 160.5] });
    assert.equal((await lib.library(true)).length, 1);
    await lib.salvaMix(id, { in: null, scorda: true }); assert.equal(fs.existsSync(path.join(dir, id + '.mix.json')), false);
    await assert.rejects(lib.salvaMix('../x', { in: 1 }), /id non valido/);
  } finally { if (prima === undefined) delete process.env.AUDIO_CACHE; else process.env.AUDIO_CACHE = prima; delete require.cache[require.resolve('../audio-lib')]; fs.rmSync(dir, { recursive: true, force: true }); }
});
