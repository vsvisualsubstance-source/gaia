'use strict';
const assert = require('node:assert/strict');
const { test } = require('node:test');
const EventEmitter = require('node:events');
const { mancanti, startLuciPalette } = require('../luci-palette');

const P = p => ({ palette: p, colors: [] });
const viola = { id: 'pal_viola', only: [], preview: { rig_a: P('Viola'), ledbar: P('Viola') } };
const params = () => ({ dmx_a_palette: 'Viola', dmx_ledbar_palette: 'Warm', dmx_par_palette: 'Warm', dmx_bar_palette: 'Blue', dmx_palette_set: null, dmx_a_level: 1 });

test('i gruppi che la scena non conosce prendono la palette degli altri', () => {
  assert.deepEqual(mancanti(viola, params()), [{ param: 'dmx_par_palette', value: 'Viola' }, { param: 'dmx_bar_palette', value: 'Viola' }]);
  assert.deepEqual(mancanti({ ...viola, only: ['ledbar'] }, params()), []);                                        // scena per pochi gruppi
  assert.deepEqual(mancanti({ ...viola, preview: { rig_a: P('Viola'), ledbar: P('Fire') } }, params()), []);       // palette diverse: non si indovina
  assert.deepEqual(mancanti({ ...viola, preview: { heads: [], haze: { level: 0 } } }, params()), []);              // niente colore
});

test('una volta per cue, mai a mano o col blackout, solo sul DMX Master in uso', () => {
  const m = new EventEmitter(), out = []; m.connected = true; m.subscribe = () => {}; m.publish = (t, x) => out.push([t, JSON.parse(x)]);
  startLuciPalette({ mqtt: m, id: () => 'td', log() {} });
  const dai = (t, o) => m.emit('message', t, Buffer.from(JSON.stringify(o)));
  const live = (d, scene, extra) => dai(`gaia/devices/${d}/dmx_live`, { scene: { scene: 'pal_viola', cue: 3, ts: 1, source: 'cue', ...scene }, ...extra });
  live('td');                                   // catalogo non ancora arrivato
  dai('gaia/devices/td/show_scenes', { params: { show_scene_catalog: [viola] } });
  dai('gaia/device/td/status', { params: params() });
  live('altro'); live('td', { source: 'recall' }); live('td', {}, { blackout: true });
  assert.deepEqual(out, []);
  live('td'); live('td');
  assert.deepEqual(out, ['dmx_par_palette', 'dmx_bar_palette'].map(param => ['gaia/device/td/command', { action: 'set', param, value: 'Viola' }]));
});
