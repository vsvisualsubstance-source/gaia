'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const sp = require('../show-package');

const layout = {
  _projectName: 'Tour 26', pages: [{ widgets: [] }],
  engineVideoTimeline: { active: true, cues: [{ time: 0, src: 'm:intro.mp4' }, { time: 5, src: 'plasma' }, { time: 9, src: 'm:E:/Clip/fine.mov' }] },
  audioTimeline: { cues: [{ time: 0, src: { kind: 'track', id: 'aaaaaaaaaaaaaaaa' } }, { time: 30, src: { kind: 'playlist', id: 'pl-uno' } }] },
  laserTimeline: { cues: [{ time: 2, mode: 'scene', scene: 'lz1' }, { time: 4, mode: 'off' }] },
};
const td = { v: 1, name: 'Tour 26 · Timeline show', length: 60, cues: [{ time: 0, scene: 'Apertura' }, { time: 10, scene: null }], base_rev: 'x' };

test('file usati e anteprime del pacchetto', () => {
  const r = sp.mediaRefs(layout, [{ id: 'pl-uno', tracks: ['bbbbbbbbbbbbbbbb', 'aaaaaaaaaaaaaaaa'] }]);
  assert.deepStrictEqual(r.video, ['m:intro.mp4', 'm:E:/Clip/fine.mov']);
  assert.deepStrictEqual(r.audio.sort(), ['aaaaaaaaaaaaaaaa', 'bbbbbbbbbbbbbbbb']);
  assert.deepStrictEqual(sp.thumbKeys({ td, layout }).sort(), ['laser:lz1', 'scene:Apertura']);
  assert.strictEqual(sp.slug('Tour 26 · Città/finale'), 'Tour_26_Citta_finale');
});

test('esporta con la copia dei file, elenca e ricolloca su un\'altra macchina', async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'gaiashow-'));
  const src = path.join(tmp, 'src'); fs.mkdirSync(src);
  fs.writeFileSync(path.join(src, 'intro.mp4'), 'video');
  fs.writeFileSync(path.join(src, 'brano.mp3'), 'audio!');
  const here = { videoFile: rel => rel === 'intro.mp4' ? path.join(src, 'intro.mp4') : null,
    audioFile: async id => { if (id === 'aaaaaaaaaaaaaaaa') return path.join(src, 'brano.mp3'); throw new Error('no'); } };
  const dir = path.join(tmp, 'shows');
  const r = await sp.exportShow({ format: 'gaia-show', name: 'Tour 26', layout, td }, { ...here, dir, media: true,
    thumb: async k => k === 'scene:Apertura' ? Buffer.from([0xff, 0xd8]) : null });
  assert.strictEqual(r.copied, 2);
  assert.deepStrictEqual(r.missing.sort(), ['m:E:/Clip/fine.mov']);
  const list = await sp.listShows(dir);
  assert.strictEqual(list.length, 1); assert.strictEqual(list[0].withMedia, true); assert.strictEqual(list[0].cues, 2);
  const { pkg, file } = await sp.readShow(list[0].file, dir);
  assert.ok(pkg.thumbs['scene:Apertura'].startsWith('data:image/jpeg;base64,'));
  assert.ok(!JSON.stringify(pkg).includes(src.replace(/\\/g, '\\\\')), 'niente percorsi di questa macchina');
  // altra macchina: nessun file al suo posto -> la clip va verso la copia, il brano resta da sistemare
  const there = { videoFile: () => null, audioFile: async () => { throw new Error('no'); } };
  const m = await sp.placeMedia(pkg, file, there);
  assert.deepStrictEqual(m.moved, ['m:intro.mp4']);
  assert.ok(pkg.layout.engineVideoTimeline.cues[0].src.startsWith('m:') && pkg.layout.engineVideoTimeline.cues[0].src.endsWith('/video/intro.mp4'));
  assert.ok(m.missing.some(x => x.type === 'audio' && x.copy));
  await assert.rejects(sp.readShow('../state.json', dir));
});

test('impronta dello show: uguale nel bridge e nella pagina, senza gli interruttori', () => {
  const vm = require('vm');
  const src = fs.readFileSync(path.join(__dirname, '..', 'src', '50-bridge-sync.js'), 'utf8');
  const a = src.indexOf('const SHOW_SIG_DOCS'), b = src.indexOf('// documento per DMX Master');
  assert.ok(a > 0 && b > a);
  const ctx = {}; vm.runInNewContext(src.slice(a, b) + ';this.f=showSigOf', ctx);
  const s1 = sp.showSig(layout, td);
  assert.strictEqual(ctx.f(JSON.parse(JSON.stringify(layout)), { ...td }), s1);
  // interruttori LIVE/TIMELINE, nome, rev: non contano
  const l2 = JSON.parse(JSON.stringify(layout)); l2.engineVideoTimeline.active = false; l2.headTimeline = undefined;
  assert.strictEqual(sp.showSig(l2, { ...td, name: 'altro', base_rev: 'y' }), s1);
  // una cue spostata si'
  l2.laserTimeline.cues[0].time = 3;
  assert.notStrictEqual(sp.showSig(l2, td), s1);
});
