'use strict';

// Esporta per Regia Standalone (regia-export.js): dal progetto della Plancia il set della Regia v8.

const assert = require('node:assert/strict');
const { test } = require('node:test');
const { regiaSet } = require('../regia-export');

const layout = {
  _projectName: 'Prova', showBpm: 100,
  engineVideoTimeline: { active: true, cues: [
    { time: 0, src: 'plasma', fade: 2, label: 'Apertura' },
    { time: 10, src: 'm:prove/a.mp4', fade: 3, in: 4 },
    { time: 30, src: 'm:altro/a.mp4', fade: 1 },
    { time: 50, src: 'm:manca.mp4', fade: 1 },
    { time: 70, src: 'ndi:PC (Uscita)', fade: 0 },
  ] },
  audioTimeline: { active: true, cues: [
    { time: 0, fade: 2, src: { kind: 'playlist', id: 'pl-x' } },
    { time: 500, fade: 4, src: { kind: 'track', id: 't3' } },
  ] },
  videoTimeline: { cues: [{ time: 0, deck: 'A', patch: 1 }, { time: 5, deck: 'B', patch: 2 }] },
};
const files = { 'prove/a.mp4': 'C:\\media\\video\\prove\\a.mp4', 'altro/a.mp4': 'D:\\clip\\altro\\a.mp4' };
const opt = {
  videoFile: rel => files[rel] || null,
  audioFile: async id => ({ t1: 'C:/musica/uno.mp3', t2: 'C:/musica/due.mp3', t3: 'C:/musica/tre.mp3' })[id],
  lens: new Map([['t1', 200], ['t2', 400], ['t3', 100]]),
  lists: new Map([['pl-x', ['t1', 't2']]]),
};

test('video del motore: clip alternate su CH1 e CH2, file nei bin, mancanti nel resoconto', async () => {
  const { set, report } = await regiaSet(layout, opt);
  assert.equal(set.ch.length, 2);
  const [c1, c2] = [set.tl.tracks[1], set.tl.tracks[2]];
  assert.deepEqual([c1.type, c1.ch, c2.type, c2.ch], ['clip', 0, 'clip', 1]);
  // plasma (0) e a.mp4 (1) entrano; la terza clip va su CH1 di nuovo
  assert.deepEqual(c1.items[0], { id: c1.items[0].id, t: 0, d: 13, src: 'plasma', fi: 2, fo: 3, op: 1, in: 0, label: 'Apertura' });
  assert.equal(c2.items[0].src, 'm:a.mp4');
  assert.equal(c2.items[0].in, 4);
  assert.deepEqual(set.ch[1].bin, ['C:/media/video/prove/a.mp4']);
  // stesso nome di un altro file: percorso intero
  assert.equal(c1.items[1].src, 'm:D:/clip/altro/a.mp4');
  assert.ok(report.missing.includes('manca.mp4'));
  // ultima clip (NDI) senza fine: 60 s
  const last = [...c1.items, ...c2.items].find(x => x.src.startsWith('ndi:'));
  assert.equal(last.d, 60);
  assert.equal(report.skipped.patchdeck, 2);
  assert.equal(set.tl.bpm, 100);
  assert.equal(set.tl.tracks[0].type, 'black');
});

test('audio: playlist in fila, cue dopo che sostituisce con la sua dissolvenza', async () => {
  const { set, report } = await regiaSet(layout, opt);
  const au = set.tl.tracks.find(t => t.type === 'audio');
  assert.equal(report.audio, 3);
  assert.deepEqual(au.items.map(i => [i.src, i.t, i.d, i.fi, i.fo]), [
    ['a:uno.mp3', 0, 200, 2, 0],
    ['a:due.mp3', 198, 306, 2, 4],   // entra 2 s prima della fine di uno; tre a 500 + 4 di dissolvenza
    ['a:tre.mp3', 500, 100, 4, 0],
  ]);
  assert.deepEqual(set.abin, ['C:/musica/uno.mp3', 'C:/musica/due.mp3', 'C:/musica/tre.mp3']);
  assert.ok(set.tl.dur >= 600);
});

test('audio che non c\'e\': playlist sconosciuta e brano senza analisi nel resoconto', async () => {
  const lay = { audioTimeline: { cues: [{ time: 0, src: { kind: 'playlist', id: 'pl-no' } }, { time: 10, src: { kind: 'track', id: 'zz' } }] } };
  const { report } = await regiaSet(lay, { ...opt, titles: new Map([['zz', 'Brano Z']]) });
  assert.deepEqual(report.missing, ['playlist pl-no', 'Brano Z']);
  assert.equal(report.audio, 0);
});

test('progetto senza video e audio: set vuoto ma valido', async () => {
  const { set, report } = await regiaSet({ _projectName: 'Vuoto' }, {});
  assert.equal(report.clips + report.audio, 0);
  assert.equal(set.setname, 'Vuoto');
  assert.ok(Array.isArray(set.ch) && set.tl.tracks.some(t => t.type === 'cue'));
  assert.ok(!set.tl.tracks.some(t => t.type === 'audio'));
});
