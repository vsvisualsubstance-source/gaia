'use strict';

const assert = require('node:assert/strict');
const { test } = require('node:test');
const P = require('../control-profiles');
const C = require('../control-map');

const cc = (ch, n, v) => ({ kind: 'cc', ch, n, v, on: v >= 64 });
const on = (ch, n) => ({ kind: 'note', ch, n, v: 127, on: true });
const off = (ch, n) => ({ kind: 'note', ch, n, v: 0, on: false });

test('profiles: port names, controls from the Akai tables, LED messages', () => {
  assert.equal(P.forPort('Akai APC40').id, 'apc40');
  assert.equal(P.forPort('APC40 mkII').id, 'apc40mk2');
  assert.equal(P.forPort('Akai APC20').id, 'apc20');
  assert.equal(P.forPort('APC MINI').id, 'apcmini');
  assert.equal(P.forPort('APC mini mk2 Control').id, 'apcminimk2');
  assert.equal(P.forPort('APC mini mk2 Notes').id, 'apcmini');   // porta note della mk2: non e' quella di controllo
  assert.equal(P.forPort('Traktor Kontrol Z1 MIDI'), null);
  const a = P.byId('apc40');
  // griglia: riga 1 in alto = nota 0x35, canale = colonna
  assert.deepEqual(P.controlOf(a, on(3, 0x35)).id, 'pad-1-3');
  assert.equal(P.controlOf(a, on(1, 0x39)).id, 'pad-5-1');
  assert.equal(P.controlOf(a, cc(8, 7, 0)).id, 'fader-8');
  assert.equal(P.controlOf(a, cc(1, 0x0E, 0)).id, 'master');
  assert.equal(P.controlOf(a, cc(1, 0x0F, 0)).id, 'crossfader');
  assert.equal(P.controlOf(a, on(1, 0x5B)).id, 'play');
  assert.deepEqual(a.init()[0], [0xF0, 0x47, 0x7F, 0x73, 0x60, 0x00, 0x04, 0x42, 0x01, 0x00, 0x00, 0xF7]);
  assert.equal(P.byId('apc20').controls.some(c => c.type === 'knob'), false);
  assert.equal(P.byId('apc20').init()[0][3], 0x7B);
  const pad = P.controlOf(a, on(2, 0x36));
  assert.deepEqual(a.led(pad, { s: 'on', color: 'red' }), [[0x91, 0x36, 3]]);
  assert.deepEqual(a.led(pad, { s: 'blink', color: 'green' }), [[0x91, 0x36, 2]]);
  assert.deepEqual(a.led(pad, { s: 'idle' }), [[0x91, 0x36, 5]]);
  assert.deepEqual(a.led(pad, { s: 'off' }), [[0x91, 0x36, 0]]);
  const knob = P.byId('apc40').controls.find(c => c.id === 'tknob-2');
  assert.deepEqual(a.led(knob, { v: 0.5 }), [[0xB0, 0x31, 64]]);
  // mini mk2: RGB, 100% sul canale 7, fioco sul 2
  const mk2 = P.byId('apcminimk2'), bl = P.controlOf(mk2, on(1, 0));
  assert.equal(bl.id, 'pad-8-1');
  assert.deepEqual(mk2.led(bl, { s: 'on', color: 'red' }), [[0x96, 0, 72]]);
  assert.deepEqual(mk2.led(bl, { s: 'idle', color: 'red' }), [[0x91, 0, 72]]);
  assert.deepEqual(mk2.led(P.controlOf(mk2, on(1, 112)), { s: 'on' }), [[0x90, 112, 1]]);
  // APC40 mkII: griglia in basso = note 0-7, pulsanti di traccia sul canale della traccia
  const m2 = P.byId('apc40mk2');
  assert.equal(P.controlOf(m2, on(1, 32)).id, 'pad-1-1');
  assert.deepEqual(m2.led(P.controlOf(m2, on(4, 0x34)), { s: 'on' }), [[0x93, 0x34, 1]]);
  assert.equal(P.nearestColor('#ff1010'), 'red');
  assert.equal(P.nearestColor('#000000'), null);
  assert.ok(P.allOff(a).length >= 40);
});

test('clean: invalid maps and targets are dropped, ids unique', () => {
  const maps = C.cleanMaps([
    { id: 'a', src: { kind: 'cc', ch: 1, n: 7 }, t: { type: 'dmx.master' } },
    { id: 'a', src: { kind: 'cc', ch: 1, n: 8 }, t: { type: 'dmx.master' } },
    { id: 'b', src: { kind: 'xx', ch: 1, n: 7 } },
    { id: 'c', src: { kind: 'note', ch: 1, n: 7 }, t: { type: 'dmx.group', group: '../x' } },
    { id: 'd', src: { kind: 'note', ch: 17, n: 7 }, t: { type: 'panic' } },
    { id: 'e', src: { kind: 'note', ch: 2, n: 1, profile: 'nope' }, t: { type: 'nope' }, color: 'gold' },
  ]);
  assert.deepEqual(maps.map(m => m.id), ['a', 'c', 'e']);
  assert.equal(maps[1].t, null);
  assert.equal(maps[2].t, null);
  assert.equal(maps[2].src.profile, undefined);
  assert.equal(maps[2].color, undefined);
});

test('triggers fire once per press; profile maps match only that controller', () => {
  const maps = C.cleanMaps([
    { id: 's', src: { kind: 'note', ch: 1, n: 0x35, profile: 'apc40' }, t: { type: 'dmx.scene', index: 4 } },
    { id: 'g', src: { kind: 'note', ch: 1, n: 0x5B, port: 'Akai APC40' }, t: { type: 'show.go' } },
    { id: 'v', src: { kind: 'cc', ch: 1, n: 20 }, t: { type: 'video.scene', k: 2 } },
  ]);
  const st = C.createState();
  let r = C.handle(on(1, 0x35), 'Akai APC40', maps, null, st);
  assert.deepEqual(r.osc, [{ address: '/dmx/scene', args: [4] }]);
  assert.equal(st.dmxScene, 4);
  assert.equal(C.handle(on(1, 0x35), 'Akai APC40', maps, null, st).osc.length, 0);   // ancora premuto
  C.handle(off(1, 0x35), 'Akai APC40', maps, null, st);
  assert.equal(C.handle(on(1, 0x35), 'Altro', maps, null, st).osc.length, 0);        // altro controller
  r = C.handle(on(1, 0x5B), 'Akai APC40', maps, null, st);
  assert.deepEqual(r.mqtt, [{ topic: 'gaia/show/clock/command', payload: { action: 'go', from: 'bridge-control' } }]);
  r = C.handle(cc(1, 20, 127), 'X', maps, null, st);
  assert.deepEqual(r.video, [{ cmd: 'scene.go', k: 2, fade: 1 }]);
  assert.equal(C.handle(cc(1, 20, 100), 'X', maps, null, st).video.length, 0);
});

test('values: range, invert, video commands, relative encoders, pickup', () => {
  const maps = C.cleanMaps([
    { id: 'f1', src: { kind: 'cc', ch: 1, n: 7 }, t: { type: 'video.fader', ch: 0 }, pickup: false },
    { id: 'm', src: { kind: 'cc', ch: 1, n: 14 }, t: { type: 'dmx.master' }, min: 0.2, max: 0.6 },
    { id: 'i', src: { kind: 'cc', ch: 1, n: 15 }, t: { type: 'video.xf' }, invert: true, pickup: false },
    { id: 'e', src: { kind: 'cc', ch: 1, n: 47, rel: true }, t: { type: 'dmx.group', group: 'front' } },
    { id: 'fa', src: { kind: 'cc', ch: 1, n: 16 }, t: { type: 'dmx.fade' }, pickup: false },
  ]);
  const st = C.createState();
  assert.deepEqual(C.handle(cc(1, 7, 127), 'X', maps, null, st).video, [{ cmd: 'ch.set', ch: 0, fader: 1 }]);
  assert.deepEqual(C.handle(cc(1, 14, 127), 'X', maps, null, st).osc, [{ address: '/dmx/master', args: [0.6] }]);
  assert.deepEqual(C.handle(cc(1, 15, 0), 'X', maps, null, st).video, [{ cmd: 'xf', v: 1 }]);
  C.handle(cc(1, 47, 10), 'X', maps, null, st);
  assert.deepEqual(C.handle(cc(1, 47, 125), 'X', maps, null, st).osc, [{ address: '/dmx/group/front', args: [0.07] }]);
  assert.deepEqual(C.handle(cc(1, 16, 127), 'X', maps, null, st).osc, [{ address: '/dmx/fade', args: [10] }]);
  // presa: il master e' cambiato dal tablet a 0.5; il fader a 0 non agisce finche' non ci arriva
  C.observeOsc(st, '/dmx/master', [0.5], maps);
  assert.equal(C.handle(cc(1, 14, 0), 'X', maps, null, st).osc.length, 0);    // 0.2
  assert.equal(C.handle(cc(1, 14, 50), 'X', maps, null, st).osc.length, 0);   // 0.357
  assert.equal(C.handle(cc(1, 14, 100), 'X', maps, null, st).osc.length, 1);  // 0.515: attraversato
  assert.equal(C.handle(cc(1, 14, 10), 'X', maps, null, st).osc.length, 1);   // preso: segue
});

test('switches: toggle and momentary, observed state from tablets and video engine', () => {
  const maps = C.cleanMaps([
    { id: 'b', src: { kind: 'note', ch: 1, n: 1 }, t: { type: 'dmx.blackout' } },
    { id: 's', src: { kind: 'note', ch: 1, n: 2 }, t: { type: 'dmx.strobe' } },
    { id: 'vb', src: { kind: 'note', ch: 1, n: 3 }, t: { type: 'video.blackout' } },
  ]);
  const st = C.createState();
  assert.deepEqual(C.handle(on(1, 1), 'X', maps, null, st).osc, [{ address: '/dmx/blackout', args: [1] }]);
  assert.equal(C.handle(off(1, 1), 'X', maps, null, st).osc.length, 0);
  assert.deepEqual(C.handle(on(1, 1), 'X', maps, null, st).osc, [{ address: '/dmx/blackout', args: [0] }]);
  assert.deepEqual(C.handle(on(1, 2), 'X', maps, null, st).osc, [{ address: '/dmx/strobe', args: [1] }]);
  assert.deepEqual(C.handle(off(1, 2), 'X', maps, null, st).osc, [{ address: '/dmx/strobe', args: [0] }]);
  C.observeVideo(st, { blackout: true, mix: { xf: 0.25 }, master: 1, ch: [{ fader: 0.4 }] }, maps);
  assert.deepEqual(C.handle(on(1, 3), 'X', maps, null, st).video, [{ cmd: 'blackout', on: false }]);
  assert.equal(st.values['video.fader:0'], 0.4);
  C.observeOsc(st, '/dmx/blackout', [1], maps);
  assert.deepEqual(C.ledState(maps[0], st), { s: 'blink', color: 'red' });
});

test('widgets: fader, momentary and toggle buttons through their OSC address', () => {
  const layout = { pages: [{ widgets: [
    { id: 'w1', type: 'fader', addr: '/x/f', min: 0, max: 10 },
    { id: 'w2', type: 'button', addr: '/x/b', mode: 'toggle' },
    { id: 'w3', type: 'button', addr: '/x/m', oscChannel: 'gaia' },
  ] }] };
  const maps = C.cleanMaps([
    { id: 'a', src: { kind: 'cc', ch: 1, n: 1 }, t: { type: 'widget', id: 'w1' } },
    { id: 'b', src: { kind: 'note', ch: 1, n: 2 }, t: { type: 'widget', id: 'w2' } },
    { id: 'c', src: { kind: 'note', ch: 1, n: 3 }, t: { type: 'widget', id: 'w3' } },
    { id: 'd', src: { kind: 'note', ch: 1, n: 4 }, t: { type: 'widget', id: 'gone' } },
  ]);
  const st = C.createState();
  assert.deepEqual(C.handle(cc(1, 1, 127), 'X', maps, layout, st).osc, [{ address: '/x/f', args: [10], channel: 'default' }]);
  assert.deepEqual(C.handle(on(1, 2), 'X', maps, layout, st).osc[0].args, [1]);
  C.handle(off(1, 2), 'X', maps, layout, st);
  assert.deepEqual(C.handle(on(1, 2), 'X', maps, layout, st).osc[0].args, [0]);
  assert.deepEqual(C.handle(on(1, 3), 'X', maps, layout, st).osc, [{ address: '/x/m', args: [1], channel: 'gaia' }]);
  assert.deepEqual(C.handle(off(1, 3), 'X', maps, layout, st).osc[0].args, [0]);
  assert.equal(C.handle(on(1, 4), 'X', maps, layout, st).osc.length, 0);
});

test('LEDs: active scene, video scenes, unmapped controls off', () => {
  const maps = C.cleanMaps([
    { id: 's1', src: { kind: 'note', ch: 1, n: 0x35, profile: 'apc40' }, t: { type: 'dmx.scene', index: 1 }, color: 'red' },
    { id: 's2', src: { kind: 'note', ch: 2, n: 0x35, profile: 'apc40' }, t: { type: 'dmx.scene', index: 2 } },
    { id: 'v', src: { kind: 'note', ch: 1, n: 0x52, profile: 'apc40' }, t: { type: 'video.scene', k: 0 } },
    { id: 'k', src: { kind: 'cc', ch: 1, n: 0x30, profile: 'apc40' }, t: { type: 'dmx.master' } },
  ]);
  const st = C.createState();
  C.observeOsc(st, '/dmx/scene', [2], maps);
  C.observeOsc(st, '/dmx/master', [0.5], maps);
  C.observeVideo(st, { scenes: { full: [true, false], last: 0, running: false } }, maps);
  const leds = Object.fromEntries(C.ledsFor('Akai APC40', maps, st).map(x => [x.control.id, x.st]));
  assert.deepEqual(leds['pad-1-1'], { s: 'idle', color: 'red' });
  assert.deepEqual(leds['pad-1-2'], { s: 'on', color: 'green' });
  assert.deepEqual(leds['pad-1-3'], { s: 'off' });
  assert.deepEqual(leds['scene-1'], { s: 'on', color: 'cyan' });
  assert.equal(leds['tknob-1'].v, 0.5);
  assert.deepEqual(C.ledsFor('Senza profilo', maps, st), []);
});

test('default maps: APC40 = Regia on faders, DMX scenes on grid; APC mini = lights on faders', () => {
  const scenes = Array.from({ length: 45 }, (_, i) => ({ index: i, label: `S${i}`, color: i === 0 ? '#ff0000' : '' }));
  const groups = [{ group: 'front', label: 'Front' }, { group: 'mh', label: 'Teste' }];
  const a = C.defaultMaps('apc40', { scenes, groups });
  const by = id => a.find(m => m.src.control === id);
  assert.deepEqual(by('fader-3').t, { type: 'video.fader', ch: 2 });
  assert.deepEqual(by('crossfader').t, { type: 'video.xf' });
  assert.deepEqual(by('pad-1-1').t, { type: 'dmx.scene', index: 0, label: 'S0' });
  assert.equal(by('pad-1-1').color, 'red');
  assert.deepEqual(by('pad-5-8').t.index, 39);
  assert.deepEqual(by('scene-2').t, { type: 'video.scene', k: 1 });
  assert.deepEqual(by('tknob-2').t, { type: 'dmx.group', group: 'mh', label: 'Teste' });
  assert.equal(by('tknob-3'), undefined);
  assert.ok(a.every(m => m.src.profile === 'apc40'));
  // APC20: niente manopole ne' crossfader
  assert.equal(C.defaultMaps('apc20', { scenes }).some(m => /knob|crossfader/.test(m.src.control)), false);
  const mini = C.defaultMaps('apcminimk2', { scenes: scenes.slice(0, 3), groups });
  const bm = id => mini.find(m => m.src.control === id);
  assert.deepEqual(bm('fader-1').t, { type: 'dmx.group', group: 'front', label: 'Front' });
  assert.deepEqual(bm('master').t, { type: 'dmx.master' });
  assert.deepEqual(bm('pad-8-1').t, { type: 'video.scene', k: 0 });
  assert.equal(bm('pad-1-4'), undefined);
  assert.deepEqual(bm('scene-1').t, { type: 'show.go' });
  assert.throws(() => C.defaultMaps('nope'), /sconosciuto/);
});

test('export / import', () => {
  const maps = C.defaultMaps('apcmini', { groups: [{ group: 'front' }] });
  const doc = JSON.parse(JSON.stringify(C.exportDoc(maps, 'prova')));
  assert.equal(doc.gaia, 'control-map');
  assert.deepEqual(C.importDoc(doc), maps);
  assert.deepEqual(C.importDoc(maps), maps);
  assert.throws(() => C.importDoc({ x: 1 }), /non e' un file/);
});
