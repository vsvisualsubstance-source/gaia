'use strict';
// Mappa dei brani (song-map.js) e piano sulla musica (src/64-timeline-music.js), con brani finti
const test = require('node:test');
const assert = require('node:assert/strict');
const { mappa, correggi } = require('../song-map');
const { planMusic, tmPassaggio, tmUscita } = require('../src/64-timeline-music');
const { expandTimelinePlan } = require('../src/65-timeline-ai');
const { audioCommands } = require('../audio-timeline');

// onda finta a 150 punti/s: parti = [[battute, bassi, medi, alti]], cassa a ogni battito
function brano(parti, bpm = 120, first = 0.3) {
  const rate = 150, bar = 240 / bpm, tot = first + parti.reduce((a, p) => a + p[0], 0) * bar, n = Math.floor(tot * rate), data = Buffer.alloc(n * 4);
  for (let i = 0; i < n; i++) {
    const t = i / rate - first; let b = t / bar, p = parti[0]; if (t >= 0) for (const x of parti) { p = x; if (b < x[0]) break; b -= x[0]; }
    const f = ((t / bar * 4) % 1 + 1) % 1, k = f < 0.2 ? 1 : 0.35, v = [p[1] * k, p[2] * (0.8 + 0.2 * Math.sin(i)), p[3] * (f > 0.4 && f < 0.6 ? 1 : 0.5)];
    v.forEach((x, j) => { data[i * 4 + j] = Math.round(255 * Math.min(1, t < 0 ? 0 : x)); }); data[i * 4 + 3] = Math.round(255 * Math.min(1, t < 0 ? 0 : Math.max(...v)));
  }
  return { t: { seconds: tot, bpm, first_beat: first, confidence: 0.9 }, onda: { data, rate, fields: 4, sqrt: true } };
}
const TIPICO = [[16, 0.3, 0.4, 0.4], [32, 1, 0.8, 0.8], [16, 0.2, 0.7, 0.3], [32, 1, 1, 1], [16, 0.7, 0.3, 0.3]];

test('intro, cassa che entra, break, drop e uscita, con i confini sulle battute giuste', () => {
  const b = brano(TIPICO), m = mappa(b.t, b.onda);
  assert.deepEqual(m.sezioni.map(s => s.tipo), ['intro', 'drop', 'break', 'drop', 'uscita']);
  assert.deepEqual(m.sezioni.map(s => s.battute), [16, 32, 16, 32, 16]);
  [0, 32.3, 96.3, 128.3, 192.3].forEach((t, i) => assert.ok(Math.abs(m.sezioni[i].t - t) < 0.01, `${m.sezioni[i].t}`));
  assert.ok(m.sezioni[3].energia > 90 && m.sezioni[2].energia < 45);
  assert.ok(Math.abs(m.sezioni.reduce((a, s) => a + s.d, 0) - b.t.seconds) < 0.01);
  assert.equal(m.sicura, true); assert.equal(m.inizio, 0.3); assert.equal(m.battuta, 2);
});
test('un brano sempre uguale resta intero; griglia incerta e analisi mancante sono dette', () => {
  const b = brano([[96, 1, 0.8, 0.8]]), m = mappa(b.t, b.onda);
  assert.equal(m.sezioni.length, 1); assert.equal(m.sezioni[0].tipo, 'pieno');
  assert.equal(mappa({ ...b.t, confidence: 0.1 }, b.onda).sicura, false);
  assert.deepEqual(mappa(b.t, null).sezioni, []);
});
test('correzioni a mano: tempi interi, energie dal calcolo, dati strani scartati', () => {
  const b = brano(TIPICO), m = mappa(b.t, b.onda), c = correggi(m, [{ t: 128.3, tipo: 'drop' }, { t: 5, tipo: 'intro' }, { t: 9, tipo: '__proto__' }, { t: 9999, tipo: 'break' }], b.t.seconds);
  assert.deepEqual(c.map(s => [s.t, s.tipo]), [[0, 'intro'], [128.3, 'drop']]);
  assert.ok(Math.abs(c[0].d + c[1].d - b.t.seconds) < 0.01); assert.ok(c[1].energia > c[0].energia);
  assert.equal(correggi(m, [], b.t.seconds), null);
});

const M = {}, T = [];
['a', 'b', 'c', 'd'].forEach((k, i) => { const b = brano(TIPICO, 120, 0.3 + i * 0.1); M[k] = { ...mappa(b.t, b.onda), seconds: b.t.seconds, bpm: 120 }; T.push({ id: k, title: 'Brano ' + k, artist: '', seconds: b.t.seconds, bpm: 120, lufs: -9 - i, camelot: '8A' }); });
const OL = { bpm: 120, sections: [{ name: 'Inizio', seconds: 200, energy: 30, colors: 'blu' }, { name: 'Festa', seconds: 400, energy: 90, colors: 'rosso' }] };

test('piano sulla musica: la prima battuta del brano nuovo cade sull\'uscita di quello prima', async () => {
  const r = await planMusic(OL, T, async id => M[id], { bpm: 120, duration: 600 });
  assert.ok(r.picks.length >= 3); assert.equal(new Set(r.picks.map(p => p.id)).size, r.picks.length);
  for (let i = 1; i < r.picks.length; i++) {
    const p = r.picks[i - 1], n = r.picks[i], battuta = (n.time - p.time) / 2;   // le cue partono dall'ingresso, sulla battuta
    assert.equal(r.cues[i].in, M[n.id].inizio);
    assert.ok(Math.abs(battuta - Math.round(battuta)) < 0.002, `fuori battuta: ${battuta}`);
  }
  assert.ok(r.picks.some(p => p.mix && p.fade === 16));
  const S = r.outline.sections; assert.ok(Math.abs(S.reduce((a, s) => a + s.seconds, 0) - 600) < 0.05); assert.ok(S.every(s => s.seconds >= 11.9));
  assert.ok(S.every((s, i) => s.energy <= 100 && (s.tipo !== 'break' || !S[i + 1] || S[i + 1].brano !== s.brano || S[i + 1].energy > s.energy)));
  assert.equal(S[0].colors, 'blu'); assert.equal(S[S.length - 1].colors, 'rosso');
  // le cue del video sul drop: tempo esatto e taglio netto
  const x = expandTimelinePlan({ ...r.outline, sections: S.map((s, i) => ({ ...s, video: 'look:' + i })) }, { duration: 999 });
  assert.equal(x.duration, 600);
  let t = 0; S.forEach((s, i) => { assert.ok(Math.abs(x.evCues[i].time - t) < 0.002); if (i && s.tipo === 'drop') assert.equal(x.evCues[i].fade, 0.25); t += s.seconds; });
});
test('senza mappe o senza brani non si inventa niente', async () => {
  assert.equal((await planMusic(OL, T, async () => null, {})).outline, null);
  assert.equal((await planMusic(OL, [], async id => M[id], {})).outline, null);
});
test('passaggio: 8 battute solo con lo stesso tempo e battiti sicuri', () => {
  const a = { bpm: 120, sicura: true, battuta: 2 };
  assert.deepEqual(tmPassaggio(a, a, 40), { fade: 16, mix: true }); assert.deepEqual(tmPassaggio(a, a, 10), { fade: 8, mix: true });
  assert.equal(tmPassaggio(a, { ...a, bpm: 123 }, 40).mix, false); assert.equal(tmPassaggio(a, { ...a, sicura: false }, 40).mix, false);
  assert.equal(tmPassaggio(a, a, 40, true).fade, 1); assert.ok(Math.abs(tmUscita(M.a) - 192.3) < 0.01);
});
test('timeline audio: il brano che entra, ancora muto, va sul battito dell\'altro', () => {
  const want = f => ({ A: { track: 'x', pos: 90, playing: true, fader: 1 - f }, B: { track: 'y', pos: 1, playing: true, fader: f } });
  const eng = { decks: { A: { track: 'x', pos: 90.1, playing: true }, B: { track: 'y', pos: 0.92, playing: true } }, mix: { A: { fader: 0.95 }, B: { fader: 0.05 }, xfader: 0 } }, pend = {};
  const c = audioCommands(want(0.05), eng, 9000, pend); assert.equal(c.length, 1); assert.equal(c[0].deck, 'B'); assert.ok(Math.abs(c[0].pos - 1.1) < 1e-9);
  assert.equal(audioCommands(want(0.05), eng, 9200, pend).length, 0);
  assert.ok(audioCommands(want(0.5), eng, 19000, pend).every(x => x.cmd === 'mix.ramp'), 'gia\' udibile: non si tocca');
});
test('Gaia sulla musica: poche battute e distanziate', () => {
  const { checkDept } = require('../stage-ai'); assert.ok(checkDept, 'checkDept esportata');
  const ol = Array.from({ length: 20 }, (_, i) => ({ name: 'S' + i, seconds: 30, energy: i === 10 || i === 11 ? 100 : 50, tipo: 'pieno' }));
  const r = checkDept('gaia', 'show', ol, { sections: ol.map(() => ({ say: 'ciao a tutti' })) }, {}), i = r.plan.sections.flatMap((s, k) => (s.say ? [k] : []));
  assert.ok(i.length >= 2 && i.length <= 5); i.forEach((k, n) => { if (n) assert.ok((k - i[n - 1]) * 30 >= 75); });
});
