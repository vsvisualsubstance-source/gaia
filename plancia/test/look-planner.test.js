'use strict';
// Look della Regia nella "Timeline da descrizione" (look-planner.js) e nelle clip del montaggio (regia-export.js)
const test = require('node:test'), assert = require('node:assert/strict');
const fs = require('fs'), os = require('os'), path = require('path');
const C = require('../catalogo'), P = require('../look-planner'), { regiaSet, mergeVideo } = require('../regia-export');
const cat = async (scarta = () => false) => {
  const c = C.create({ dataDir: fs.mkdtempSync(path.join(os.tmpdir(), 'look-')), getLayout: () => ({}), gaia: 'http://127.0.0.1:9', log: () => {} });
  await c.scegli(Object.fromEntries(c.voci().filter(v => v.tipo === 'look' && !v.escluso && !scarta(v)).map(v => [v.id, 'si'])));
  return c;
};
const SEZ = [{ name: 'Intro', seconds: 40, energy: 15, mood: 'calma', colors: 'blu' }, { name: 'Salita', seconds: 40, energy: 45 }, { name: 'Drop', seconds: 40, energy: 90, colors: 'rosso' }, { name: 'Fine', seconds: 30, energy: 30, colors: 'caldi' }];

test('la rosa segue energia, colori e umore, solo voci approvate che non scattano', async () => {
  const c = await cat(v => v.dati.gen === 'lava'), p = P.prepara(c.voci(), SEZ);
  p.sezioni.forEach((s, i) => {
    assert.ok(s.rosa.length >= 3 && s.rosa.length <= 8);
    const l = s.rosa.map(id => p.voci.get(id));
    assert.ok(l.every(v => v.scelta === 'si' && !v.scatta && !v.escluso && v.dati.gen !== 'lava'));
    assert.ok(Math.abs(l[0].energia - SEZ[i].energy) <= 25, `${SEZ[i].name}: ${l[0].nome} ${l[0].energia}`);
  });
  const primo = i => p.voci.get(p.sezioni[i].rosa[0]);
  assert.ok(primo(0).colori.some(x => ['blu', 'azzurro'].includes(x))); assert.ok(primo(2).colori.includes('rosso')); assert.equal(primo(3).temperatura, 'caldo');
  assert.deepEqual([p.sezioni[0].umore, p.sezioni[0].da], ['calm', 'testo']);
  assert.ok(p.lib.length <= 20 && p.lib.every(x => /energia \d+/.test(x.desc)));
  assert.deepEqual(P.prepara(c.voci(), SEZ).sezioni, p.sezioni, 'stesso seme, stessa rosa');
  assert.notDeepEqual(P.prepara(c.voci(), SEZ, { seme: 7 }).sezioni, p.sezioni, '↻ ne propone altri');
});
test('l\'umore viene dalla traccia GAIA accesa, dalla sua cue in poi', async () => {
  const c = await cat(), cues = [{ time: 50, action: 'mood', dim: 'stress', delta: .3 }, { time: 60, action: 'mood', dim: 'energy', delta: 20 }, { time: 5, action: 'say', text: 'ciao' }];
  const u = g => P.prepara(c.voci(), SEZ.map(s => ({ ...s, mood: '' })), { gaia: g }).sezioni.map(s => s.umore);
  assert.deepEqual(u({ active: true, cues }), [null, 'stress', 'stress', 'stress']);
  assert.deepEqual(u({ active: false, cues }), [null, null, null, null], 'traccia in LIVE: quelle cue non partono');
  assert.equal(P.umoreTraccia({ active: true, cues: [{ time: 1, action: 'mood', dim: 'constructor', delta: 1 }] }, 9), null);
});
test('il piano di Ollama si ricontrolla: inventati, ripetuti, fuori rosa, due pesanti di fila', async () => {
  const c = await cat(), p = P.prepara(c.voci(), SEZ), r0 = p.sezioni[0].rosa[1];
  const r = P.sistema({ sections: [{ video: r0 }, { video: 'look:lava/inventato' }, { video: r0 }, { video: 'm:x.mp4' }] }, p, SEZ), v = r.sections.map(s => s.video);
  assert.equal(v[0], r0); assert.equal(v[3], 'm:x.mp4'); assert.ok(p.sezioni[1].rosa.includes(v[1]) && p.sezioni[2].rosa.includes(v[2])); assert.equal(new Set(v).size, 4);
  assert.ok(r.nomi[r0].nome && r.nomi[r0].img); assert.match(r.corrections.join(), /2 look scelti dal codice/);
  // vuoto = come prima solo se l'energia resta simile
  const q = P.sistema({ sections: [{ video: r0 }, { video: '' }, { video: '' }] }, p, [SEZ[0], { ...SEZ[1], energy: 20 }, SEZ[2]]).sections.map(s => s.video);
  assert.equal(q[1], ''); assert.ok(q[2]);
  const h = { note: [], voci: new Map([['a', { peso: 'pesante' }], ['b', { peso: 'pesante' }], ['c', { peso: 'leggero' }]].map(([k, x]) => ['look:' + k, { ...x, nome: k, gruppo: 'g' }])), sezioni: [{ rosa: ['look:a'] }, { rosa: ['look:b', 'look:c'] }] };
  assert.deepEqual(P.sistema({ sections: [{ video: 'look:a' }, { video: 'look:b' }] }, h, [{ energy: 10 }, { energy: 90 }]).sections.map(s => s.video), ['look:a', 'look:c']);
});
test('la clip del montaggio porta generatore e valori; quello non approvato non passa', async () => {
  const c = await cat(v => v.id === 'look:lava/magma'), id = c.voci().find(v => v.scelta === 'si' && v.dati?.gen === 'veli').id;
  const cues = [{ time: 0, label: 'Intro', fade: 0, src: id }, { time: 20, fade: 2, src: 'look:lava/magma' }, { time: 30, fade: 2, src: 'look:plasma/base' }];
  const { set, report } = await regiaSet({ engineVideoTimeline: { cues } }, { look: c.perClip });
  const it = set.tl.tracks.find(t => t.type === 'clip' && t.ch === 0).items;
  assert.equal(it[0].src, 'veli'); assert.equal('look:' + it[0].look.id, id); assert.equal(it[0].look.k, 'veli'); assert.ok(Object.keys(it[0].look.v).length > 5);
  assert.deepEqual([it[1].src, it[1].look], ['plasma', undefined]); assert.equal(report.clips, 2); assert.match(report.missing[0], /lava\/magma/);
  const m = mergeVideo({ ch: [{ src: 'black', bin: [] }], tl: { dur: 10, tracks: [] } }, set);
  assert.deepEqual(m.tl.tracks.find(t => t.ch === 0).items[0].look, it[0].look);
  assert.equal(c.perClip('strobe/base'), null);
});
test('parole del modello: italiano, inglese, storpiate', () => {
  const c = t => P.coloriChiesti(t).colori[0] || P.coloriChiesti(t).temperatura;
  assert.deepEqual(['Violeto', 'Blu', 'red', 'ambra', 'Bianco e Nero', 'rosa', 'rosso', 'toni caldi', 'oroscopo'].map(c), ['viola', 'blu', 'rosso', 'arancio', 'bianco e nero', 'magenta', 'rosso', 'caldo', null]);
  const u = m => P.umoreParole({ name: 'x', mood: m });
  assert.deepEqual(['Mysterious and intense', 'Calm and cold', 'tesa', 'festa', 'intensa', 'potente'].map(u), ['curiosity', 'calm', 'stress', 'social', null, null]);
});
test('luci, laser e patch: solo le approvate; il laser senza approvazione resta spento', () => {
  const v = (id, scelta, escluso) => ({ id, scelta, ...(escluso ? { escluso } : {}) });
  const voci = [v('scena:blu', 'si'), v('scena:rosso', null), v('lucifx:onda', 'si'), v('lucifx:st', 'no', 'strobo: lo accende solo una persona'), v('patch:3', 'si'), v('patch:4', 'no'), v('laser:x', null)];
  const l = (...i) => i.map(id => ({ id })), ids = x => x.map(y => y.id);
  const lib = { scenes: l('blu', 'rosso', 'ignota'), chases: l('c'), effects: l('onda', 'st'), motions: [] };
  const a = P.soloApprovate(voci, 'lights', lib);
  assert.deepEqual([ids(a.lib.scenes), ids(a.lib.effects), ids(a.lib.chases)], [['blu'], ['onda'], ['c']]); assert.match(a.note.join(), /chase: nessuna approvata/);
  assert.deepEqual(ids(P.soloApprovate(voci, 'lights', lib, 'drop con strobo').lib.effects), ['onda', 'st']);
  assert.deepEqual(ids(P.soloApprovate(voci, 'patchdeck', { patches: l('3', '4') }).lib.patches), ['3']);
  const z = P.soloApprovate(voci, 'laser', { laser: l('x') }); assert.deepEqual(z.lib.laser, []); assert.match(z.note[0], /resta spento/);
  assert.deepEqual(P.soloApprovate(voci, 'gaia', {}), { lib: {}, note: [] });
});
