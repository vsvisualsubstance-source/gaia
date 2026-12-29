'use strict';
// "Prepara tutto lo show" (src/65-timeline-prepare.js): la fila dei passi, senza Ollama e senza browser.
const test = require('node:test');
const assert = require('node:assert/strict');
const { prepPassi, prepRiallinea, prepDaFare, prepCorri, prepDatiAudit } = require('../src/65-timeline-prepare');
const { auditTimeline, expandTimelinePlan } = require('../src/65-timeline-ai');

const TUTTI = { lights: true, laser: true, patchdeck: true, audio: true, video: true, gaia: true };
const stati = l => l.map(s => `${s.id}:${s.stato}`).join(' ');
// esecutore finto: guasti[id] = quante volte fallisce, o un messaggio (sempre)
function finto(guasti = {}) {
  const fatti = [];
  return { fatti, esegui: async id => { fatti.push(id); const g = guasti[id]; if (typeof g === 'string') throw new Error(g); if (g > 0) { guasti[id]--; throw new Error('risposta non valida'); } } };
}

test('steps are in order: outline, music, then departments; what is missing is skipped and says why', async () => {
  const p = prepPassi({ ...TUTTI, gaia: false }, { laser: 'nessuna scena laser' });
  assert.equal(stati(p), 'outline:attesa audio:attesa lights:attesa laser:saltato patchdeck:attesa video:attesa');
  const f = finto(); assert.equal(await prepCorri(p, f.esegui), 'fatto');
  assert.deepEqual(f.fatti, ['outline', 'audio', 'lights', 'patchdeck', 'video']);
  assert.equal(p.find(s => s.id === 'laser').nota, 'nessuna scena laser');
});

test('a department that fails is retried once, then the others go on', async () => {
  const p = prepPassi(TUTTI), f = finto({ lights: 1, patchdeck: 'non capisco' });
  assert.equal(await prepCorri(p, f.esegui), 'parziale');
  assert.deepEqual(f.fatti, ['outline', 'audio', 'lights', 'lights', 'laser', 'patchdeck', 'patchdeck', 'video', 'gaia']);
  assert.deepEqual(prepDaFare(p).map(s => [s.id, s.nota]), [['patchdeck', 'non capisco']]);
  const g = finto(); assert.equal(await prepCorri(p, g.esegui), 'fatto'); assert.deepEqual(g.fatti, ['patchdeck']);
  assert.equal(p.find(s => s.id === 'patchdeck').nota, undefined);
});

test('without music or without Ollama it stops: the other departments would have no base', async () => {
  let p = prepPassi(TUTTI), f = finto({ audio: 'nessun brano adatto' });
  assert.equal(await prepCorri(p, f.esegui), 'errore'); assert.deepEqual(f.fatti, ['outline', 'audio']);
  p = prepPassi(TUTTI); f = finto({ laser: 'Ollama non raggiungibile' });
  assert.equal(await prepCorri(p, f.esegui), 'errore'); assert.deepEqual(f.fatti, ['outline', 'audio', 'lights', 'laser']);
  assert.deepEqual(prepDaFare(p).map(s => s.id), ['laser', 'patchdeck', 'video', 'gaia']);
});

test('stop keeps the step in progress, resume does only the rest', async () => {
  const p = prepPassi(TUTTI), f = finto();
  assert.equal(await prepCorri(p, f.esegui, { ferma: () => f.fatti.length >= 3 }), 'fermato');
  assert.equal(stati(p), 'outline:fatto audio:fatto lights:fatto laser:attesa patchdeck:attesa video:attesa gaia:attesa');
  const g = finto(); await prepCorri(p, g.esegui); assert.deepEqual(g.fatti, ['laser', 'patchdeck', 'video', 'gaia']);
});

test('the real state comes from the plan: new songs clear the departments, a page reload clears "in progress"', () => {
  const p = prepPassi(TUTTI).map(s => ({ ...s, stato: 'fatto' })); p.find(s => s.id === 'gaia').stato = 'corso'; p.find(s => s.id === 'laser').stato = 'errore';
  assert.equal(stati(prepRiallinea(p, { outline: {}, fill: { audio: {}, lights: [], laser: [] } })),
    'outline:fatto audio:fatto lights:fatto laser:fatto patchdeck:attesa video:attesa gaia:attesa');
  assert.equal(stati(prepRiallinea(p, null)).includes('fatto'), false);
  assert.deepEqual(prepRiallinea(undefined, null), []);
});

test('the check sees the plan as if applied: old cues of tracks not done that end up outside are reported', () => {
  const x = expandTimelinePlan({ esatta: true, bpm: 124, sections: [{ name: 'A', seconds: 30, laser: 'l1' }, { name: 'B', seconds: 30, laser: 'boh' }] });
  const base = { cues: [], duration: 300, bpm: 120, scenes: [], laserScenes: [{ id: 'l1' }], laserCues: [{ time: 200, cube: 'all', mode: 'scene', scene: 'vecchia' }], chases: [], chaseCues: [{ time: 120, chase: 'off' }] };
  const d = prepDatiAudit(base, x, { laser: [] });
  assert.equal(d.duration, 60); assert.equal(d.laserCues.length, 2); assert.equal(d.chaseCues, base.chaseCues);
  const e = auditTimeline(d).filter(y => y.level === 'errore');
  assert.ok(e.some(y => y.track === 'SEQUENZE' && /oltre la fine/.test(y.msg)));
  assert.ok(e.some(y => y.track === 'LASER' && y.t === 30));
});
