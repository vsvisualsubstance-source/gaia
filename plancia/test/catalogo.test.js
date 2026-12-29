'use strict';
const test = require('node:test'), assert = require('node:assert'), fs = require('fs'), os = require('os'), path = require('path');
const C = require('../catalogo');
const DIR = path.join(__dirname, '..', 'catalogo'), leggi = f => JSON.parse(fs.readFileSync(path.join(DIR, f), 'utf8'));
const layout = {
  chases: [{ id: 'c1', name: 'Colori', steps: [1, 2] }, { id: 'c2', name: 'Strobo a colpi', steps: [] }],
  lightFx: [{ id: 'f1', name: 'Respiro', shape: 'sine', channel: 'dimmer', target: { group: 'back' } }, { id: 'f2', name: 'A tempo', shape: 'square', channel: 'strobe', target: { group: 'front' } }],
  headMotions: [{ id: 'h1', name: 'Cerchio' }], laserScenes: [{ id: 'l1', name: 'Onda' }],
};
const nuovo = () => C.create({ dataDir: fs.mkdtempSync(path.join(os.tmpdir(), 'cat-')), getLayout: () => layout, gaia: 'http://127.0.0.1:9', log: () => {} });

test('ogni look ha un\'etichetta, una miniatura e un id solo', () => {
  const l = nuovo().voci(), looks = l.filter(v => v.tipo === 'look');
  assert.equal(new Set(l.map(v => v.id)).size, l.length);
  assert.ok(looks.length > 280);
  for (const v of looks.filter(v => v.dati.gen !== 'spectra')) {
    assert.ok(v.energia >= 0 && v.energia <= 100 && v.peso && v.colori.length, v.id);
    if (v.gpu_ms > 17) assert.ok(v.scatta && v.avviso, v.id);
    if (v.id === 'look:linee/pieghe-di-seta-a-linee') assert.equal(v.temperatura, 'caldo', 'scura ma rossa');
    assert.ok(fs.existsSync(path.join(DIR, v.img)), v.img);
  }
});
test('i nomi degli umori sono quelli del Gaia VJ del Core', () => {
  const flussi = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'node-red', 'flows.json'), 'utf8'));
  const f = flussi.find(n => n.id === 'vj_mood_fn').func, casa = flussi.find(n => n.id === 'mood_scene_sync_01').func, luci = leggi('luci.json');
  const ogg = (t, nome) => Function(`return ${new RegExp(`const ${nome} = (\\{[\\s\\S]*?\\n\\s*\\});`).exec(t)[1]}`)();
  const dmx = ogg(f, 'MOOD_PALETTES'), pi = ogg(f, 'MOOD_PALETTES_PI'), sc = ogg(casa, 'MOOD_SCENES');
  assert.deepEqual(Object.keys(luci.umori).sort(), Object.keys(C.UMORI).sort());
  for (const [k, u] of Object.entries(luci.umori)) {
    assert.deepEqual(u.dmx, dmx[k]); assert.deepEqual(u.pi, pi[k]); assert.deepEqual(u.casa, { luce: sc[k].brightness, kelvin: sc[k].ct });
    for (const n of u.dmx) assert.ok(luci.palette.some(p => p.nome === n), n);
    for (const n of u.pi) assert.ok(luci.palettePi.some(p => p.nome === n), n);
  }
});
test('si approva, si scarta, si ritrova; le voci vietate no', async () => {
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'cat-')), o = { dataDir, getLayout: () => layout, gaia: 'http://127.0.0.1:9' }, c = C.create(o);
  const id = c.voci().find(v => v.tipo === 'look' && !v.escluso).id;
  assert.equal(c.voci().find(v => v.id === id).scelta, null);
  await c.scegli({ [id]: 'si', 'laser:l1': 'no' });
  assert.equal(C.create(o).voci().find(v => v.id === id).scelta, 'si');
  await assert.rejects(c.scegli({ 'look:strobe/base': 'si' }), /strobo/);
  await assert.rejects(c.scegli({ 'chase:c2': 'si' }), /strobo/);
  await assert.rejects(c.scegli({ 'lucifx:f2': 'si' }), /strobo/);
  await assert.rejects(c.scegli({ '__proto__x': 'si' }), /sconosciuta/);
  await assert.rejects(c.scegli({ [id]: 'forse' }), /non valida/);
  await c.scegli({ [id]: null });
  assert.equal(C.create(o).voci().find(v => v.id === id).scelta, null);
});
test('una richiesta fuori dai limiti si rifiuta', async () => {
  const c = nuovo(), look = c.voci().find(v => v.tipo === 'look' && v.peso === 'leggero' && !v.escluso).id;
  const r = { azione: 'regia.look', look, canale: 1, dissolvenza: 4 }, ko = (x, o, re) => { const e = c.controlla(x, o); assert.equal(e.ok, false); assert.match(e.errori.join(), re); };
  ko(r, {}, /non è approvato/);
  await c.scegli({ [look]: 'si', 'laser:l1': 'si' });
  assert.deepEqual(c.controlla(r), { ok: true, errori: [] });
  ko({ ...r, dissolvenza: 0.2 }, {}, /dissolvenza/);
  ko({ ...r, canale: 1.5 }, {}, /canale/);
  ko({ ...r, dissolvenza: NaN }, {}, /dissolvenza/);
  ko({ ...r, uscita: 2 }, {}, /campo sconosciuto/);
  ko({ ...r, look: 'look:lava/inventato' }, {}, /non è nel catalogo/);
  ko({ azione: 'constructor' }, {}, /sconosciuta/);
  ko(null, {}, /sconosciuta/);
  for (const m of Object.keys(C.MAI)) ko({ azione: m }, {}, /mai a Gaia/);
  ko({ azione: 'patchdeck.effetto', effetto: 'feedback', valore: 0.9 }, {}, /0\.65/);
  ko({ azione: 'patchdeck.effetto', effetto: 'edge', valore: 1.2 }, {}, /valore/);
  ko({ azione: 'regia.effetto', effetto: 'inv', canale: 0, valore: 0 }, {}, /lampo/);
  ko({ azione: 'regia.effetto', effetto: 'bri', canale: 0, valore: 200 }, {}, /130/);
  assert.ok(c.controlla({ azione: 'regia.effetto', effetto: 'bri', canale: 0, valore: 120 }).ok);
  ko({ azione: 'laser.scena', scena: 'laser:l1', dissolvenza: 1 }, {}, /persona presente/);
  assert.ok(c.controlla({ azione: 'laser.scena', scena: 'laser:l1', dissolvenza: 1 }, { persona: true }).ok);
});
test('ritmo: non troppo presto, non troppe al minuto, un solo look pesante', async () => {
  const c = nuovo(), l = c.voci().filter(v => v.tipo === 'look' && !v.escluso), [p1, p2] = l.filter(v => v.peso === 'pesante');
  await c.scegli({ [p1.id]: 'si', [p2.id]: 'si' });
  const r = { azione: 'regia.look', look: p1.id, canale: 0, dissolvenza: 2 };
  assert.match(c.controlla(r, { t: 105, storia: [{ t: 100, ...r }] }).errori.join(), /troppo presto/);
  assert.ok(c.controlla({ ...r, canale: 1 }, { t: 105, storia: [{ t: 100, ...r }] }).ok);
  const molte = Array.from({ length: C.RITMO.regia }, (_, i) => ({ t: 100 + i, azione: 'regia.effetto', canale: 5 }));
  assert.match(c.controlla(r, { t: 130, storia: molte }).errori.join(), /troppe azioni/);
  assert.ok(c.controlla(r, { t: 200, storia: molte }).ok);
  assert.match(c.controlla(r, { inOnda: [p2.id] }).errori.join(), /uno alla volta/);
});
test('gli umori scelgono look diversi, sempre gli stessi a parita\' di dati', () => {
  const c = nuovo(), o = { soloApprovate: false }, calma = c.perUmore('serena', o), tesa = c.perUmore('stress', o);
  assert.equal(calma.length, 12); assert.deepEqual(calma.map(v => v.id), c.perUmore('calm', o).map(v => v.id));
  const med = l => l.reduce((t, v) => t + v.energia, 0) / l.length;
  assert.ok(med(tesa) > med(calma) + 20, `${med(tesa)} ${med(calma)}`);
  assert.ok(!calma.some(v => tesa.includes(v)));
  assert.equal(c.perUmore('calm').length, 0);   // senza approvazioni non sceglie niente
});
test('PatchDeck e DMX Master si ricordano da spenti', async () => {
  const c = nuovo(), mx = JSON.parse(fs.readFileSync(path.join(__dirname, 'fixtures', 'td-dmx-win.json'), 'utf8'));
  assert.equal(c.voci().filter(v => v.tipo === 'patch').length, 42);
  c.visto('gaia/devices/pd/patchdeck_matrix', { patches: [1, 2, 3], patch_labels: ['Nebbia', 'Onde', 'Cubo'], fx_params: { edge: { label: 'Bordi' }, deck_mix: {} } });
  c.visto('gaia/devices/td-dmx-win/show_scenes', mx['gaia/devices/td-dmx-win/show_scenes']);
  const l = c.voci(), n = id => l.find(v => v.id === id);
  assert.equal(n('patch:2').nome, 'Onde'); assert.equal(n('pdfx:edge').nome, 'Bordi'); assert.ok(!n('pdfx:deck_mix') && !n('patch:4'));
  assert.deepEqual(n('scena:colore_rosso').temperatura, 'caldo');
  c.visto('gaia/devices/x/show_scenes', null); c.visto('gaia/devices/x/patch_thumb/1', { data: '"><script>' });
  assert.equal(c.voci().find(v => v.id === 'patch:1').img, '');
});
