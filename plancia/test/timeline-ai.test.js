'use strict';
// Controlli sui piani di Ollama (stage-ai.js) e timeline (src/65-timeline-ai.js), senza Ollama.
const test = require('node:test');
const assert = require('node:assert/strict');
const { checkPlan, checkTimeline, countsInText, timelineSchema } = require('../stage-ai');
const { auditTimeline, auditRegia, auditStage, expandTimelinePlan } = require('../src/65-timeline-ai');
const { expandStagePlan } = require('../src/65-stage-ai');

test('counts in the text: words, digits, sums, "con schermo"', () => {
  assert.deepEqual(countsInText('sei par e due teste'), { par: 6, mh: 2 });
  assert.deepEqual(countsInText('Quattro PAR davanti, quattro PAR dietro, 2 barre LED'), { par: 8, bar: 2 });
  assert.deepEqual(countsInText('una strobo, un proiettore con schermo'), { blinder: 1, projector: 1, screen: 1 });
  assert.deepEqual(countsInText('palco 10 per 6'), {});
  assert.deepEqual(countsInText('Palco 10 per 6. Otto PAR, una haze e due blinder'), { par: 8, haze: 1, blinder: 2 });
  assert.deepEqual(countsInText('un led wall e due grandi casse'), { wall: 1, speaker: 2 });
});

test('the plan is corrected against the text and what is uncertain is reported', () => {
  const r = checkPlan('sei par e due teste', { groups: [{ type: 'par', count: 1, row: 'front' }, { type: 'mh', count: 2, row: 'truss' }] });
  assert.equal(r.plan.groups[0].count, 6); assert.equal(r.corrections.length, 1);
  const m = checkPlan('una strobo e un proiettore', { groups: [] });
  assert.deepEqual(m.plan.groups.map(g => g.type).sort(), ['blinder', 'projector']);
  const two = checkPlan('due casse', { groups: [{ type: 'speaker', count: 2, row: 'side_left' }, { type: 'speaker', count: 2, row: 'side_right' }] });
  assert.deepEqual(two.plan.groups.map(g => g.count), [1, 1]);
  const odd = checkPlan('sette par', { groups: [{ type: 'par', count: 2, row: 'front' }, { type: 'par', count: 2, row: 'back' }] });
  assert.equal(odd.plan.groups[0].count, 2); assert.match(odd.corrections[0], /controlla/);
  assert.match(checkPlan('due par', { groups: [{ type: 'par', count: 2, row: 'front' }, { type: 'haze', count: 1, row: 'back' }] }).corrections[0], /haze/);
});

test('objects are configured: model, units, mirror, projector and screen without DMX', () => {
  const r = expandStagePlan({ stage: { width: 12, depth: 8 }, groups: [{ type: 'par', count: 3, row: 'front', group: 'front' }, { type: 'par', count: 2, row: 'back', group: 'back', mirror: true },
    { type: 'mh', count: 1, row: 'truss', model: 'X 11ch' }, { type: 'projector', count: 1, row: 'audience' }, { type: 'screen', count: 1, row: 'back' }] },
  { footprint: t => (typeof t === 'object' ? 11 : ({ par: 4 })[t] || 0), knownGroups: ['front', 'back', 'mh'] });
  assert.deepEqual(r.fixtures.filter(f => f.group === 'front').map(f => f.unit), [1, 2, 3]);
  assert.deepEqual(r.fixtures.filter(f => f.group === 'back').map(f => f.unit), [1, 1]);
  const mh = r.fixtures.find(f => f.type === 'mh'); assert.equal(mh.model, 'X 11ch'); assert.equal(mh.unit, undefined); assert.equal(mh.address, 21);
  assert.equal(r.fixtures.find(f => f.type === 'screen').address, 0);
});

test('LED wall and screen go to the back unless the text says otherwise', () => {
  const g = (p, row) => checkPlan(p, { groups: [{ type: 'wall', count: 1, row }] }).plan.groups[0].row;
  assert.equal(g('un led wall', 'front'), 'back');
  assert.equal(g('un led wall davanti', 'front'), 'front');
});

test('timeline plan against the text: what is refused goes away, what is asked is reported', () => {
  const lib = { effects: [{ id: 'fx-a', name: 'Strobo' }, { id: 'fx-b', name: 'Onda' }] };
  const sec = o => ({ sections: [{ name: 'A', seconds: 10, ...o }] }), run = (p, o) => checkTimeline(p, sec(o), lib);
  assert.equal(run('intro blu', { laser: 'l' }).plan.sections[0].laser, '');
  assert.equal(run('drop con laser', { laser: 'l' }).plan.sections[0].laser, 'l');
  assert.equal(run('niente laser ma laser spento', { laser: 'l' }).plan.sections[0].laser, '');
  assert.equal(run('niente movimento, niente effetti', { motion: 'm' }).plan.sections[0].motion, '');
  assert.deepEqual(run('senza strobo', { effects: ['fx-a', 'fx-b'] }).plan.sections[0].effects, ['fx-b']);
  assert.match(run('finale con strobo', { effects: ['fx-b'] }).corrections.join(), /strobo: chiesta/);
  assert.equal(run('finale con strobo', { effects: ['fx-a'] }).corrections.length, 0);
  assert.match(run('drop con chase', {}).corrections.join(), /chase: chiesto/);
  assert.equal(run('a 128 bpm', {}).plan.bpm, 128);
});

test('timeline schema allows only what exists', () => {
  const s = timelineSchema({ scenes: [{ id: 'rosso' }], chases: [], effects: [{ id: 'onda' }] }).properties.sections.items.properties;
  assert.deepEqual(s.scene.enum, ['', 'rosso']); assert.deepEqual(s.chase.enum, ['']); assert.deepEqual(s.effects.items.enum, ['onda', '']);
});

test('a plan becomes cues only when something changes, scaled to the duration', () => {
  const x = expandTimelinePlan({ sections: [{ name: 'Intro', seconds: 30, scene: 'blu', motion: 'cerchio', effects: ['onda'] }, { name: 'Strofa', seconds: 30, scene: 'blu', heads: 'pub', chase: 'c1', effects: ['onda'] }, { name: 'Fine', seconds: 60, scene: 'rosso', effects: [] }] }, { duration: 60 });
  assert.equal(x.duration, 60); assert.ok(x.warnings.length);
  assert.deepEqual(x.cues.map(c => [c.t, c.targets]), [[0, '@blu'], [15.5, '@pub'], [30, '@rosso']]);
  assert.deepEqual(x.chaseCues.map(c => [c.time, c.chase]), [[15, 'c1'], [30, 'off']]);
  assert.deepEqual(x.fxCues.map(c => [c.time, c.effects.length]), [[0, 1], [30, 0]]);
  assert.deepEqual(x.motionCues.map(c => [c.time, c.scene]), [[0, 'cerchio'], [15, 'off']]);
  assert.equal(expandTimelinePlan({ sections: [] }).warnings.length, 1);
  assert.equal(expandTimelinePlan({ sections: [{ name: 'A', seconds: 10, heads: 'pub', motion: 'm' }] }).cues.length, 0);
});

const BASE = { duration: 60, bpm: 120, scenes: [{ id: 'rosso', categories: ['rigs'] }, { id: 'blu', categories: ['rigs'] }, { id: 'pos', categories: ['heads'] }], groups: [{ group: 'front', kind: 'chase' }, { group: 'mh', kind: 'heads' }, { group: 'hz', kind: 'level' }],
  fixtures: [{ name: 'P1', type: 'par', group: 'front', address: 1, universe: 1 }, { name: 'M1', type: 'mh', group: 'mh', address: 9, universe: 1 }] };
const msgs = d => auditTimeline({ ...BASE, ...d }).map(x => x.level + ': ' + x.msg).join(' | ');

test('audit finds what would go wrong', () => {
  assert.match(msgs({ cues: [{ t: 70, name: 'Tardi', sceneId: 'rosso' }] }), /errore: "Tardi": oltre la fine/);
  assert.match(msgs({ cues: [{ t: 0, name: 'A', sceneId: 'manca' }] }), /errore: .*"manca" non esiste/);
  assert.match(msgs({ cues: [{ t: 0, name: 'A', sceneId: 'rosso', fade: 5 }, { t: 2, name: 'B', sceneId: 'blu' }] }), /il fade di 5 s non finisce/);
  assert.doesNotMatch(msgs({ cues: [{ t: 0, name: 'A', sceneId: 'rosso', fade: 5 }, { t: 2, name: 'B', sceneId: 'pos' }] }), /non finisce/);
  assert.match(msgs({ chases: [{ id: 'c', name: 'C', steps: [{ scene: 'rosso' }, { scene: 'manca' }], hold: { value: .1, unit: 's' } }], chaseCues: [{ time: 0, chase: 'c' }] }), /scene che non esistono: manca.*|step di 0.10/);
  assert.match(msgs({ cues: [{ t: 5, name: 'L', sceneId: 'rosso' }], chases: [{ id: 'c', name: 'C', steps: [{ scene: 'blu' }], hold: { value: 4, unit: 'beats' } }], chaseCues: [{ time: 0, chase: 'c' }] }), /si sovrappongono: "L"/);
  assert.match(msgs({ fx: [{ id: 'f', name: 'F', target: { group: 'mh' }, channel: 'color', colors: [[1, 0, 0]] }], fxCues: [{ time: 0, effects: ['f'] }] }), /sulle teste funziona il dimmer/);
  assert.match(msgs({ fx: [{ id: 'f', name: 'F', target: { group: 'hz' } }], fxCues: [{ time: 0, effects: ['f'] }] }), /non ha luci/);
  assert.match(msgs({ cues: [{ t: 5, name: 'Pos', sceneId: 'pos' }], motions: [{ id: 'm', name: 'M' }], motionCues: [{ time: 0, scene: 'm' }] }), /il movimento vince.*"Pos"/);
  assert.match(msgs({ motions: [{ id: 'm', name: 'M' }], motionCues: [{ time: 0, scene: 'm' }] }), /manca un Fermo/);
  assert.match(msgs({ chases: [{ id: 'c', name: 'C', steps: [{ scene: 'rosso' }], hold: { value: .25, unit: 's' } }], chaseCues: [{ time: 0, chase: 'c' }] }), /Circa 240 cue/);
  assert.doesNotMatch(msgs({ chasesInTd: true, chases: [{ id: 'c', name: 'C', steps: [{ scene: 'rosso' }], hold: { value: .25, unit: 's' } }], chaseCues: [{ time: 0, chase: 'c' }] }), /Circa/);
  assert.match(msgs({ cues: [{ t: 40, name: 'Dopo', sceneId: 'blu' }], chases: [{ id: 'c', name: 'C', steps: [{ scene: 'rosso' }], hold: { value: 4, unit: 'beats' } }], chaseCues: [{ time: 0, chase: 'c' }, { time: 10, chase: 'off' }] }), /resta acceso il suo ultimo step per 30 s, fino a "Dopo"/);
  assert.doesNotMatch(msgs({ cues: [{ t: 12, name: 'Dopo', sceneId: 'blu' }], chases: [{ id: 'c', name: 'C', steps: [{ scene: 'rosso' }], hold: { value: 4, unit: 'beats' } }], chaseCues: [{ time: 0, chase: 'c' }, { time: 10, chase: 'off' }] }), /ultimo step/);
  assert.match(msgs({ patchFixtures: [{ name: 'PAR1', group: 'rig_b', palette: 'Fire Inverted' }, { name: 'MH1', group: 'heads', palette: '' }], cues: [{ t: 0, name: 'R', sceneId: 'rosso' }] }), /PAR1 [(]"Fire Inverted"[)]: palette fissata/);
  const pal = (id, a, b) => ({ id, categories: ['palette'], preview: { rig_a: { palette: a }, rig_b: { palette: b } } });
  const same = { patchGroups: ['rig_b'], scenes: [pal('p1', 'Forest', 'Blue'), pal('p2', 'Deep Purple', 'Blue'), pal('p3', 'Red', 'Red')] };
  assert.match(msgs({ ...same, cues: [{ t: 0, name: 'Forest', sceneId: 'p1' }, { t: 10, name: 'Purple', sceneId: 'p2' }] }), /"Purple" sulle luci in patch è uguale a "Forest" [(]rig_b: Blue[)]: cambia solo rig_a/);
  assert.doesNotMatch(msgs({ ...same, cues: [{ t: 0, name: 'Forest', sceneId: 'p1' }, { t: 10, name: 'Rosso', sceneId: 'p3' }] }), /uguale/);
  assert.match(msgs({ footprint: () => 10 }), /si sovrappongono nell'universo 1/);
});

test('audit stays quiet on a clean timeline', () => {
  assert.equal(auditTimeline({ ...BASE, footprint: () => 4, cues: [{ t: 0, name: 'A', sceneId: 'rosso', fade: 2 }, { t: 10, name: 'B', sceneId: 'blu', fade: 2 }] }).length, 0);
});

// ---- timeline in due passi (2026-12-23): scaletta e reparti
{
  const { checkOutline, checkDept } = require('../stage-ai');
  const { expandTimelinePlan: expand } = require('../src/65-timeline-ai');
  // scaletta reale di qwen2.5:3b su touring: break a energia 80, 180 s su 240 chiesti
  const RAW = { bpm: 124, sections: [{ name: 'Intro', seconds: 40, energy: 20 }, { name: 'Strofa', seconds: 40, energy: 60 }, { name: 'Break', seconds: 40, energy: 80 },
    { name: 'Drop', seconds: 30, energy: 70 }, { name: 'Finale', seconds: 30, energy: 70 }] };
  const P = 'Show di 4 minuti a 124 bpm: intro lenta blu, break bianco, drop con movimento delle teste, strobo e laser, finale rosso che si spegne.';
  test('scaletta: durate alla durata chiesta, energia dai nomi', () => {
    const { plan, corrections } = checkOutline(P, RAW, 240);
    assert.equal(plan.sections.reduce((a, s) => a + s.seconds, 0), 240);
    const e = Object.fromEntries(plan.sections.map(s => [s.name, s.energy]));
    assert.ok(e.Break <= 35 && e.Finale <= 35 && e.Drop >= 85, JSON.stringify(e));
    assert.equal(plan.bpm, 124);
    assert.ok(corrections.some(m => /durate/.test(m)) && corrections.some(m => /energia/.test(m)));
  });
  const LIB = { scenes: [{ id: 'blu' }, { id: 'rosso' }], heads: [{ id: 'centro' }], chases: [{ id: 'ch' }], effects: [{ id: 'fx_strobo', name: 'Strobo' }, { id: 'onda' }],
    motions: [{ id: 'otto' }], laser: [{ id: 'tunnel' }] };
  test('luci: id inventati via, calme senza effetti, movimento chiesto nei picchi', () => {
    const outline = checkOutline(P, RAW, 240).plan.sections;
    const got = { sections: outline.map(() => ({ scene: 'blu', heads: 'centro', chase: 'ch', effects: ['fx_strobo', 'nonesiste'], motion: '' })).slice(0, 4) };
    const { plan, corrections } = checkDept('lights', P, outline, got, LIB);
    assert.equal(plan.sections.length, outline.length);
    const drop = plan.sections[3], intro = plan.sections[0];
    assert.equal(drop.motion, 'otto'); assert.equal(drop.heads, '');
    assert.deepEqual(intro.effects, []); assert.equal(intro.chase, '');
    assert.ok(!plan.sections.some(s => (s.effects || []).includes('nonesiste')));
    assert.ok(corrections.some(m => /movimento/.test(m)) && corrections.some(m => /4 sezioni su 5/.test(m)));
  });
  test('laser: spento nelle calme, chiesto e dimenticato va nei picchi', () => {
    const outline = checkOutline(P, RAW, 240).plan.sections;
    const { plan } = checkDept('laser', P, outline, { sections: outline.map(() => ({ laser: '' })) }, LIB);
    assert.deepEqual(plan.sections.map(s => s.laser), ['', '', '', 'tunnel', '']);
    const off = checkDept('laser', 'show senza laser', outline, { sections: outline.map(() => ({ laser: 'tunnel' })) }, LIB).plan;
    assert.ok(off.sections.every(s => !s.laser));
  });
  test('scaletta + reparti -> cue', () => {
    const outline = checkOutline(P, RAW, 240).plan;
    const lights = checkDept('lights', P, outline.sections, { sections: outline.sections.map((s, i) => ({ scene: i % 2 ? 'rosso' : 'blu' })) }, LIB).plan.sections;
    const x = expand({ bpm: 124, sections: outline.sections.map((s, i) => ({ ...s, ...lights[i] })) }, { duration: 240 });
    assert.equal(x.duration, 240); assert.equal(x.cues.length, 5); assert.equal(x.motionCues[0].scene, 'otto');
  });
}
test('scaletta: "Strobo" e "Laser" non sono sezioni, vanno in quella prima', () => {
  const { checkOutline } = require('../stage-ai');
  const { plan } = checkOutline('drop con strobo e laser', { sections: [{ name: 'Intro', seconds: 30, energy: 20 }, { name: 'Drop', seconds: 30, energy: 90 }, { name: 'Strobo', seconds: 15, energy: 80 }, { name: 'Laser', seconds: 15, energy: 95 }, { name: 'Fine', seconds: 30, energy: 30 }] }, 120);
  assert.deepEqual(plan.sections.map(s => s.name), ['Intro', 'Drop', 'Fine']);
  assert.equal(plan.sections[1].seconds, 60); assert.equal(plan.sections[1].energy, 95); assert.match(plan.sections[1].mood, /strobo, laser/);
});

// ---- PatchDeck e Audio nella timeline (2026-12-23)
{
  const { planAudio, expandTimelinePlan: expand, tlCamelotOk, tlTrackEnergy } = require('../src/65-timeline-ai');
  const { checkDept } = require('../stage-ai');
  const OUT = { sections: [{ name: 'Intro', seconds: 30, energy: 20 }, { name: 'Strofa', seconds: 60, energy: 35 }, { name: 'Break', seconds: 30, energy: 30 }, { name: 'Drop', seconds: 60, energy: 95 }, { name: 'Fine', seconds: 60, energy: 30 }] };
  const TR = Array.from({ length: 40 }, (_, i) => ({ id: 't' + i, title: 'T' + i, folder: i < 5 ? 'TECHNO' : 'HOUSE', seconds: 200 + i * 7, bpm: 118 + i % 14, camelot: ((i % 12) + 1) + (i % 2 ? 'A' : 'B'), lufs: -14 + i % 7 }));
  test('musica: energia, BPM, mai due volte, cambio al drop, sfuma in fondo', () => {
    assert.ok(tlTrackEnergy({ lufs: -7, bpm: 128 }) > tlTrackEnergy({ lufs: -14, bpm: 118 }));
    assert.equal(tlCamelotOk('8A', '9A'), true); assert.equal(tlCamelotOk('8A', '8B'), true); assert.equal(tlCamelotOk('8A', '3B'), false);
    const r = planAudio(OUT, TR, { bpm: 124, duration: 240 });
    const tracks = r.cues.filter(c => c.src.kind === 'track');
    assert.equal(tracks[0].time, 0); assert.equal(tracks[0].fade, 0);
    assert.ok(tracks.some(c => c.time === 120 && c.label === 'Drop'), JSON.stringify(r.cues));
    assert.equal(new Set(tracks.map(c => c.src.id)).size, tracks.length);
    const drop = r.picks.find(p => p.time === 120), intro = r.picks[0];
    assert.ok(drop.energy > intro.energy + 20, `${intro.energy} -> ${drop.energy}`);
    assert.ok(r.picks.every(p => Math.abs(p.bpm - 124) / 124 <= .06));
    assert.equal(r.cues.at(-1).src.kind, 'stop');
  });
  test('musica: parole del testo restringono la libreria; libreria vuota avvisa', () => {
    const r = planAudio(OUT, TR, { prompt: 'show techno di 4 minuti', duration: 240 });
    assert.ok(r.cues.filter(c => c.src.kind === 'track').every(c => +c.src.id.slice(1) < 5));
    assert.ok(r.warnings.some(m => /techno/.test(m)));
    const none = planAudio(OUT, [{ id: 'x', seconds: 30, bpm: 120 }], { duration: 240 });
    assert.equal(none.cues.length, 0); assert.match(none.warnings[0], /Analizza/);
  });
  test('PatchDeck: patch nuova sul deck libero, dissolvenza secondo l\'energia', () => {
    const x = expand({ sections: OUT.sections.map((s, i) => ({ ...s, patch: ['3', '', '7', '9', '9'][i] })) }, { duration: 240 });
    assert.deepEqual(x.videoCues.map(c => [c.time, c.deck, c.patch, c.show, c.fade]), [[0, 'A', 3, 'A', 0], [90, 'B', 7, 'B', 4], [120, 'A', 9, 'A', .5]]);
  });
  test('PatchDeck: prima sezione sempre con una patch, niente doppioni di fila', () => {
    const lib = { patches: [{ id: '1', name: 'Tunnel blu' }, { id: '2', name: 'Fuoco' }] };
    const { plan, corrections } = checkDept('patchdeck', 'show', OUT.sections, { sections: [{ patch: '' }, { patch: '2' }, { patch: '2' }, { patch: '9' }, { patch: '1' }] }, lib);
    assert.deepEqual(plan.sections.map(s => s.patch), ['1', '2', '', '', '1']);
    assert.ok(corrections.some(m => /prima sezione/.test(m)));
  });
}
test('musica: niente brano nuovo negli ultimi 45 s, il brano in onda sfuma', () => {
  const { planAudio } = require('../src/65-timeline-ai');
  const out = { sections: [{ name: 'Intro', seconds: 60, energy: 30 }, { name: 'Drop', seconds: 90, energy: 95 }, { name: 'Finale', seconds: 30, energy: 10 }] };
  const tr = Array.from({ length: 20 }, (_, i) => ({ id: 't' + i, title: 'T' + i, seconds: 300, bpm: 124, camelot: '8A', lufs: -16 + i * .5 }));
  const r = planAudio(out, tr, { bpm: 124, duration: 180 });
  assert.deepEqual(r.cues.map(c => [c.time, c.src.kind]), [[0, 'track'], [60, 'track'], [176, 'stop']]);
});

// ---- Video motore e Gaia nella timeline (2026-12-23)
{
  const { expandTimelinePlan: expand } = require('../src/65-timeline-ai');
  const { checkDept } = require('../stage-ai');
  const OUT = [{ name: 'Intro', seconds: 30, energy: 20 }, { name: 'Strofa', seconds: 30, energy: 35 }, { name: 'Drop', seconds: 30, energy: 95 }, { name: 'Fine', seconds: 30, energy: 15 }];
  test('video motore: clip in loop, generatori, dissolvenze dall\'energia, nero in fondo se si spegne', () => {
    const x = expand({ sections: OUT.map((s, i) => ({ ...s, video: ['m:a/blu.mp4', '', 'tunnel', 'm:a/blu.mp4'][i] })) }, { duration: 120, videoOut: true });
    assert.deepEqual(x.evCues.map(c => [c.time, c.src, c.fade, !!c.loop]), [[0, 'm:a/blu.mp4', 0, true], [60, 'tunnel', .5, false], [90, 'm:a/blu.mp4', 4, true], [116, 'stop', 4, false]]);
    assert.equal(expand({ sections: OUT.map(s => ({ ...s, video: 'plasma' })) }, { duration: 120 }).evCues.length, 1);
  });
  test('gaia: umore dai salti d\'energia, battute un secondo dopo l\'inizio della sezione', () => {
    const x = expand({ sections: OUT.map((s, i) => ({ ...s, say: ['Benvenuti', '', 'Adesso', 'Grazie'][i] })) }, { duration: 120 });
    assert.deepEqual(x.gaiaCues.map(c => [c.time, c.action, c.text || c.delta]), [[1, 'say', 'Benvenuti'], [60, 'mood', 30], [61, 'say', 'Adesso'], [90, 'mood', -40], [91, 'say', 'Grazie']]);
  });
  test('gaia: parla al massimo in meta\' delle sezioni (prima, ultima, picchi), testo pulito', () => {
    const { plan, corrections } = checkDept('gaia', 'x', OUT, { sections: OUT.map((s, i) => ({ say: `"Frase ${i}" 🌙` })) }, {});
    assert.deepEqual(plan.sections.map(s => s.say), ['Frase 0', '', '', 'Frase 3']);
    assert.ok(corrections.some(m => /tenute 2/.test(m)));
  });
  test('video: prima sezione sempre con una sorgente, niente doppioni di fila', () => {
    const lib = { video: [{ id: 'plasma' }, { id: 'm:x.mp4' }] };
    const { plan } = checkDept('video', 'x', OUT, { sections: [{ video: '' }, { video: 'm:x.mp4' }, { video: 'm:x.mp4' }, { video: 'inventato' }] }, lib);
    assert.deepEqual(plan.sections.map(s => s.video), ['plasma', 'm:x.mp4', '', '']);
  });
}

test('audit: the fixes are decided by the code, one per finding that has a safe correction', () => {
  const fx = d => auditTimeline({ ...BASE, ...d }).filter(x => x.fix).map(x => x.fix);
  // cue oltre la fine e scena che non c'e': si toglie la cue (riconosciuta dal tempo)
  assert.deepEqual(fx({ cues: [{ t: 70, name: 'Tardi', sceneId: 'rosso' }] }), [{ op: 'lightDel', t: 70, label: 'Togli la cue' }]);
  assert.deepEqual(fx({ cues: [{ t: 5, name: 'X', sceneId: 'manca' }] }).map(f => f.op), ['lightDel']);
  // fade che non finisce: si accorcia a quanto c'e' prima della cue dopo
  assert.deepEqual(fx({ cues: [{ t: 0, name: 'A', sceneId: 'rosso', fade: 5 }, { t: 2.35, name: 'B', sceneId: 'blu', fade: 1 }] }), [{ op: 'lightFade', t: 0, fade: 2.3, label: 'Fade a 2.3 s' }]);
  // chase sparito: si toglie quella cue (stesso tempo + stesso chase); effetto sparito: solo l'effetto
  assert.deepEqual(fx({ chases: [], chaseCues: [{ time: 4, chase: 'vecchio' }] }), [{ op: 'docDel', doc: 'chase', time: 4, m: { chase: 'vecchio' }, label: 'Togli la cue' }]);
  assert.deepEqual(fx({ fx: [], fxCues: [{ time: 8, effects: ['via'] }] }), [{ op: 'fxDrop', time: 8, id: 'via', label: "Togli l'effetto" }]);
  // movimento senza Fermo: Fermo un secondo prima della fine; laser oltre la fine
  assert.deepEqual(fx({ motions: [{ id: 'm', name: 'Cerchio' }], motionCues: [{ time: 10, scene: 'm' }] }), [{ op: 'motionOff', time: 59, label: 'Aggiungi un Fermo alla fine' }]);
  assert.deepEqual(fx({ laserScenes: [{ id: 'z' }], laserCues: [{ time: 61, scene: 'z' }] }).map(f => [f.op, f.doc]), [['docDel', 'laser']]);
  // niente correzione dove serve una scelta (sovrapposizioni, patch)
  assert.deepEqual(fx({ fixtures: [{ name: 'A', address: 1, universe: 1, model: 'x' }, { name: 'B', address: 2, universe: 1, model: 'x' }], footprint: () => 4 }), []);
});

test('audit: chase that stops puts back the scene from before; movement stops at the heads position', () => {
  const fx = d => auditTimeline({ ...BASE, ...d }).filter(x => x.fix).map(x => x.fix);
  const ch = { chases: [{ id: 'c', name: 'Colori', hold: { value: 1, unit: 's' }, steps: [{ scene: 'blu' }] }] };
  assert.deepEqual(fx({ ...ch, cues: [{ t: 0, name: 'Rosso', sceneId: 'rosso' }], chaseCues: [{ time: 10, chase: 'c' }, { time: 20, chase: 'off' }] }),
    [{ op: 'lightAdd', t: 20, sceneId: 'rosso', name: 'Rosso', label: 'Rimetti "Rosso" dopo il Fermo' }]);
  // senza una scena prima del chase non si sa cosa rimettere: niente pulsante
  assert.deepEqual(fx({ ...ch, cues: [], chaseCues: [{ time: 10, chase: 'c' }, { time: 20, chase: 'off' }] }), []);
  // dopo la correzione il problema sparisce
  assert.equal(auditTimeline({ ...BASE, ...ch, cues: [{ t: 0, name: 'Rosso', sceneId: 'rosso' }, { t: 20, name: 'Rosso', sceneId: 'rosso' }], chaseCues: [{ time: 10, chase: 'c' }, { time: 20, chase: 'off' }] }).filter(x => /si ferma/.test(x.msg)).length, 0);
  const mv = { motions: [{ id: 'm', name: 'Cerchio' }], motionCues: [{ time: 10, scene: 'm' }, { time: 50, scene: 'off' }] };
  assert.deepEqual(fx({ ...mv, cues: [{ t: 30, name: 'Pubblico', sceneId: 'pos' }] }), [{ op: 'motionOff', time: 30, label: 'Ferma il movimento a "Pubblico"' }]);
  // posizione insieme al movimento: e' voluta, niente pulsante
  assert.deepEqual(fx({ ...mv, cues: [{ t: 10, name: 'Pubblico', sceneId: 'pos' }] }), []);
});

test('auditRegia: clips past the end, overlaps on a channel, fades, missing files; the audio mix is wanted', () => {
  const set = tracks => ({ tl: { tracks } });
  const r = (tracks, o) => auditRegia(set(tracks), { duration: 60, ...o });
  // oltre la fine: si toglie; che finisce dopo: si accorcia
  assert.deepEqual(r([{ id: 1, type: 'clip', ch: 0, items: [{ id: 7, t: 61, d: 5, src: 'lava' }] }]).map(x => [x.level, x.track, x.fix.op]), [['errore', 'REGIA CH1', 'rgDel']]);
  assert.deepEqual(r([{ id: 1, type: 'clip', ch: 1, items: [{ id: 7, t: 50, d: 20, src: 'm:clip/onde.mp4' }] }])[0].fix, { op: 'rgTrim', tr: 1, it: 7, d: 10, label: 'Accorciala alla fine dello show' });
  // due clip sullo stesso canale: la prima si accorcia fino alla seconda
  const ov = r([{ id: 2, type: 'clip', ch: 0, items: [{ id: 1, t: 0, d: 20, src: 'lava' }, { id: 2, t: 15, d: 10, src: 'tessuto' }] }]);
  assert.deepEqual(ov.map(x => x.fix), [{ op: 'rgTrim', tr: 2, it: 1, d: 15, label: 'Accorcia "lava" fino a "tessuto"' }]);
  // sull'AUDIO i brani accavallati sono il mix: niente
  assert.equal(r([{ id: 3, type: 'audio', items: [{ id: 1, t: 0, d: 20, src: 'a:A.mp3' }, { id: 2, t: 15, d: 10, src: 'a:B.mp3' }] }]).length, 0);
  // dissolvenze piu' lunghe della clip: si riducono in proporzione
  assert.deepEqual(r([{ id: 4, type: 'clip', ch: 0, items: [{ id: 1, t: 0, d: 4, fi: 3, fo: 3, src: 'lava' }] }])[0].fix, { op: 'rgFades', tr: 4, it: 1, fi: 2, fo: 2, label: 'Dissolvenze a 2 + 2 s' });
  // file che non c'e' nella cartella video (solo se la cartella e' stata letta); nessun pulsante
  const miss = [{ id: 5, type: 'clip', ch: 0, items: [{ id: 1, t: 0, d: 5, src: 'm:via.mp4' }, { id: 2, t: 6, d: 5, src: 'm:onde.mp4' }] }];
  assert.deepEqual(r(miss, { files: ['clip/onde.mp4'] }).map(x => [x.level, x.msg.slice(0, 5), !!x.fix]), [['errore', '"via"', false]]);
  assert.equal(r(miss, { files: null }).length, 0);
  // traccia muta con clip: una nota; nomi lunghi accorciati
  assert.match(r([{ id: 6, type: 'clip', ch: 2, mute: true, items: [{ id: 1, t: 0, d: 5, src: 'lava' }] }])[0].msg, /muta/);
  assert.match(r([{ id: 1, type: 'clip', ch: 0, items: [{ id: 7, t: 70, d: 5, src: 'm:' + 'x'.repeat(60) + '.mp4' }] }])[0].msg, /^"x{30}…"/);
  assert.deepEqual(auditRegia(null), []);
  // 29/12: automazione del fader su un canale senza clip, clip su A/B col crossfader a meta'
  const demo = { xf: 0.47, ch: [{ ab: 'A', src: 'black' }, { ab: 'B', src: 'black' }, { ab: 'T', src: 'spectra' }], tl: { tracks: [
    { id: 2, type: 'clip', ch: 0, items: [{ id: 1, t: 0, d: 5, src: 'plasma' }] }, { id: 3, type: 'clip', ch: 1, items: [] },
    { id: 5, type: 'auto', path: 'xf', keys: [{ t: 0, v: 0 }, { t: 0, v: 0.47 }] }, { id: 6, type: 'auto', path: 'ch.2.fader', mode: 'linear', keys: [{ t: 24, v: 0 }, { t: 30, v: 0.8 }] }] } };
  const q = auditRegia(demo, { duration: 60 });
  assert.deepEqual(q.map(x => [x.track, x.t, x.fix]), [
    ['REGIA', 0, { op: 'rgThru', ch: [0], label: 'Metti CH1 su THRU' }],
    ['REGIA CH3', 24, { op: 'rgLane', tr: 6, label: "Togli l'automazione del fader di CH3" }]]);
  demo.ch[0].ab = 'T'; demo.tl.tracks[3].mute = true;
  assert.deepEqual(auditRegia(demo, { duration: 60 }), []);
  demo.ch[0].ab = 'A'; demo.tl.tracks[2].keys = [{ t: 0, v: 0 }, { t: 9, v: 1 }];
  assert.deepEqual(auditRegia(demo, { duration: 60 }), [], 'crossfader mosso apposta');
});

test('auditStage: address, universe, groups, models, project vs DMX Master; only ⇪ TD has a button', () => {
  const G2 = [{ group: 'front', label: 'Front' }, { group: 'back', label: 'Back' }];
  const fp = f => ({ 'D+RGB 4CH': 4, 'Dimmer 1CH': 1 })[f.model] ?? null;
  const s = (fixtures, patch = null) => auditStage({ fixtures, groups: G2, isDmx: f => f.type !== 'laser', footprint: fp, patch });
  const P = (name, o) => ({ id: 'p-' + name, name, type: 'par', group: 'front', model: 'D+RGB 4CH', universe: 1, address: 1, ...o });
  const all = s([P('A', { address: 0 }), P('B', { address: 510 }), P('C', { model: 'Boh' }), P('D', { group: '' }), P('E', { group: 'side' }), P('F', { enabled: false }), { id: 'l', name: 'L', type: 'laser' }]);
  const m = all.map(x => x.level + ': ' + x.msg).join(' | ');
  assert.match(m, /errore: Una luce è senza indirizzo DMX e non si accendono: A/);
  assert.match(m, /errore: B \(510-513\) esce dall'universo 1/);
  assert.match(m, /attenzione: C: il modello "Boh"/);
  assert.match(m, /attenzione: D: senza gruppo/);
  assert.match(m, /attenzione: Il gruppo "side" \(E\)/);
  assert.match(m, /info: Gruppi senza luci: Back/);
  assert.match(m, /info: Una luce è spenta nel progetto: F/);
  assert.match(m, /DMX Master non è collegato/);
  assert.doesNotMatch(m, /\bL\b:/);                    // il laser non e' DMX
  assert.ok(all.every(x => !x.fix && x.track === 'PALCO'));
  // contro DMX Master: mancanti e cambiate -> ⇪ TD; quelle solo in TD restano una nota
  const p = s([P('A'), P('B', { group: 'back', address: 5 })], { missing: ['A'], changed: ['B'], noRig: [], extra: ['p-x'] });
  assert.deepEqual(p.map(x => [x.level, x.fix ? x.fix.op : '']), [['errore', 'patchSend'], ['errore', 'patchSend'], ['info', '']]);
  assert.equal(s([P('A'), P('B', { group: 'back', address: 5 })], { missing: [], changed: [], noRig: [], extra: [] }).length, 0);
});
