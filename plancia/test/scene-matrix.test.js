// scene come tabella: colonne del progetto, caselle, piano della modifica
const test = require('node:test'), assert = require('node:assert/strict');
const { smColumns, smCell, smRelevant, smPlanEdit, smPaletteParam } = require('../src/63-scene-matrix.js');

const groups = [{ group: 'front', kind: 'chase', label: 'Front', bind: 'rig_a' }, { group: 'mh', kind: 'heads', label: 'Teste', bind: 'heads' },
  { group: 'ledbar', kind: 'chase', label: 'LED bar' }, { group: 'consolle', kind: 'chase', label: 'Consolle' }, { group: 'haze', kind: 'level', label: 'Haze' }];
const fixtures = [{ group: 'ledbar' }, { group: 'consolle' }, { group: 'haze' }];
const red = { palette: 'Red', colors: [[1, 0, 0]] };
const SG = ['rig_a', 'rig_b', 'ledbar', 'haze', 'blinder', 'consolle', 'heads'];

test('scaletta del progetto: ordine suo, scene sparite ignorate, senza scaletta tutte tranne le nascoste', () => {
  const { projSceneList } = require('../src/63-scene-matrix.js');
  const sc = ['a', 'b', 'c'].map((id, index) => ({ id, index }));
  assert.deepEqual(projSceneList(sc, ['c', 'zzz', 'a'], ['c']).map(s => s.id), ['c', 'a']);
  assert.deepEqual(projSceneList(sc, undefined, ['b']).map(s => s.id), ['a', 'c']);
  assert.deepEqual(projSceneList(sc, [], []), []);
});

test('BACK: la riga sopra la scena attiva; fuori scaletta la riga sopra NEXT', () => {
  const { csBackPos } = require('../src/63-scene-matrix.js');
  const l = [{ index: 7 }, { index: 2 }, { index: 5 }];
  assert.equal(csBackPos(l, 2, 7), 1);
  assert.equal(csBackPos(l, 0, 2), -1);
  assert.equal(csBackPos(l, -1, 5), 1);
  assert.equal(csBackPos(l, -1, 7), 2);
  assert.equal(csBackPos([], -1, null), -1);
});

test('export su Raspberry: un colore per passo, le cue senza colore allungano il passo prima', () => {
  const { piTimelineFrom } = require('../src/63-scene-matrix.js');
  const sc = [{ id: 'a', label: 'Rosso', categories: ['palette'], preview: { ledbar: { palette: 'R', colors: [[1, 0, 0], [0, 1, 0]] } } },
    { id: 'b', label: 'Blu', categories: ['palette'], preview: { ledbar: { palette: 'B', colors: [[0, 0, 255]] } } },
    { id: 'h', label: 'Teste', categories: ['heads'], preview: { heads: [] } }];
  const col = { key: 'ledbar', kind: 'color', label: 'LED' };
  const r = piTimelineFrom([{ time: 30, scene: 'b', fade: 50 }, { time: 0, scene: 'a', fade: 1 }, { time: 10, scene: 'h', fade: 0 }], sc, col, { lastSeconds: 5 });
  assert.deepEqual(r.steps, [{ palette: 'Rosso · LED', duration: 30, fade: 1 }, { palette: 'Blu · LED', duration: 5, fade: 5 }]);
  assert.deepEqual(r.palettes, { 'Rosso · LED': [255, 0, 0], 'Blu · LED': [0, 0, 255] });
  assert.deepEqual(piTimelineFrom([], sc, col), { steps: [], palettes: {}, t0: 0 });
  assert.equal(r.t0, 0);
  // SEGUE LO SHOW (22/12): t0 = la prima cue che da' un colore, non la prima cue
  assert.equal(piTimelineFrom([{ time: 5, scene: 'h' }, { time: 12, scene: 'a' }], sc, col).t0, 12);
});

test('colonne: solo i gruppi a colori con luci nel progetto, strobo se serve', () => {
  const cols = smColumns(groups, fixtures, [{ categories: ['strobe'] }]);
  assert.deepEqual(cols.map(c => c.key), ['ledbar', 'consolle', 'strobe']);
  assert.equal(smPaletteParam('rig_a'), 'dmx_a_palette');
  assert.equal(smPaletteParam('consolle'), 'dmx_consolle_palette');
});

test('casella: colore se la scena lo tocca, null se no', () => {
  const [ledbar, consolle] = smColumns(groups, fixtures);
  const vecchia = { categories: ['rigs', 'palette'], only: [], preview: { rig_a: red, ledbar: { palette: 'Fire', colors: [[1, .4, 0]] } } };
  assert.equal(smCell(vecchia, ledbar).palette, 'Fire');
  assert.equal(smCell(vecchia, consolle), null, 'catturata prima che la consolle esistesse');
  const solo = { categories: ['palette'], only: ['consolle'], preview: { ledbar: red, consolle: red } };
  assert.equal(smCell(solo, ledbar), null, 'fuori da only');
  assert.equal(smCell(solo, consolle).palette, 'Red');
  assert.equal(smCell({ categories: ['heads'], preview: { heads: [] } }, ledbar), null);
  assert.ok(smRelevant(vecchia, [ledbar, consolle]));
  assert.ok(!smRelevant({ categories: ['heads'] }, [ledbar, consolle]));
});

test('piano: aggiungo la consolle a una scena vecchia', () => {
  const vecchia = { categories: ['rigs', 'palette'], only: [], preview: { rig_a: red, rig_b: red, ledbar: { palette: 'Fire' }, haze: {} } };
  const p = smPlanEdit(vecchia, 'consolle', 'Forest', SG);
  assert.deepEqual(p.set, { dmx_a_palette: 'Red', dmx_b_palette: 'Red', dmx_ledbar_palette: 'Fire', dmx_consolle_palette: 'Forest' });
  assert.deepEqual(p.only, [], 'una scena su tutto resta su tutto (haze, blinder compresi)');
  assert.deepEqual(p.categories, ['rigs', 'palette']);
});

test('piano: tolgo un gruppo, e non si toglie l\'ultimo', () => {
  const s = { categories: ['palette'], only: ['ledbar', 'consolle'], preview: { ledbar: red, consolle: red } };
  const p = smPlanEdit(s, 'consolle', null, SG);
  assert.deepEqual(p.only, ['ledbar']);
  assert.deepEqual(p.set, { dmx_ledbar_palette: 'Red' });
  assert.ok(smPlanEdit({ categories: ['palette'], only: ['ledbar'], preview: { ledbar: red } }, 'ledbar', null, SG).error);
});

test('piano: aggiungo a una scena limitata, tolgo da una su tutto', () => {
  const lim = { categories: ['palette'], only: ['ledbar'], preview: { ledbar: red } };
  assert.deepEqual(smPlanEdit(lim, 'consolle', 'Red', SG).only, ['ledbar', 'consolle']);
  const tutto = { categories: ['rigs'], only: [], preview: { rig_a: red, ledbar: red } };
  const p = smPlanEdit(tutto, 'ledbar', null, SG);
  assert.deepEqual(p.only, ['rig_a', 'rig_b', 'haze', 'blinder', 'consolle']);
  assert.deepEqual(p.set, { dmx_a_palette: 'Red' });
});

test('gruppi delle fixture fuori dalla lista del progetto: colonna colore se una scena li colora (22/12, progetto VS)', () => {
  const { piTimelineFrom } = require('../src/63-scene-matrix.js');
  // lista vecchia del progetto (front, back, mh, strobo), fixture su ledbar/consolle/haze, scene di DMX Master su ledbar
  const old = [{ group: 'front', kind: 'chase', label: 'Front', bind: 'rig_a' }, { group: 'back', kind: 'chase', label: 'Back', bind: 'rig_b' },
    { group: 'mh', kind: 'heads', label: 'Teste', bind: 'heads' }, { group: 'strobo', kind: 'level', label: 'STROBO' }];
  const fx = [{ group: 'ledbar' }, { group: 'ledbar' }, { group: 'consolle' }, { group: 'haze' }, { group: 'ledbar', enabled: false }];
  const sc = [{ id: 'kkkkk', categories: ['palette'], only: ['consolle', 'ledbar'], preview: { ledbar: { palette: 'Fire', colors: [[1, 0, 0]] } } },
    { id: 'Scena Rosso&Verde', categories: ['palette'], only: ['ledbar'], preview: { ledbar: { palette: 'Deep Purple', colors: [[0.235, 0, 0.471]] } } }];
  const cols = smColumns(old, fx, sc);
  assert.deepEqual(cols.map(c => [c.key, c.kind]), [['ledbar', 'color']]);   // consolle e haze: nessuna scena li colora
  const r = piTimelineFrom([{ time: 0, scene: 'kkkkk', fade: 2 }, { time: 40, scene: 'Scena Rosso&Verde', fade: 2 }], sc, cols[0], { lastSeconds: 10 });
  assert.deepEqual(r.steps.map(s => [s.palette, s.duration]), [['kkkkk · ledbar', 40], ['Scena Rosso&Verde · ledbar', 10]]);
  assert.deepEqual(r.palettes['kkkkk · ledbar'], [255, 0, 0]);
  // un gruppo gia' nella lista resta com'era (niente doppioni)
  assert.equal(smColumns(groups, fixtures, sc).filter(c => c.key === 'ledbar').length, 1);
});
