'use strict';
const assert = require('node:assert/strict');
const { test } = require('node:test');
const fs = require('fs'), os = require('os'), path = require('path');
const { startManoMia, TOPIC } = require('../mano-mia');

// banco finto: uno show con tutte le tracce, DMX Master, laser, PatchDeck e motore video che ubbidiscono
function banco(opt = {}) {
  const b = { ora: 1e6, quale: 'show:a', osc: [], mqtt: [], video: [], attiva: [], vst: { blackout: false, follow: true }, broker: true, auto: null, ripreso: null, msg: [],
    lay: { headTimeline: { active: false }, laserTimeline: { active: true }, regiaTimeline: { active: true }, videoTimeline: { active: true }, audioTimeline: { active: true }, gaiaTimeline: { active: false } },
    st: { dmx: { show_active: 'active', dmx_blackout: 'inactive' }, pd: { deck_a: 'active', deck_b: 'inactive' } }, armati: true, muto: {}, vecchi: false };
  b.apri = extra => startManoMia({ ora: () => b.ora, giroMs: 1e6, log: () => {}, layout: () => b.lay, quale: () => b.quale,
    attiva: (keys, on) => { b.attiva.push([keys, on]); for (const k of keys) b.lay[k] = { ...b.lay[k], active: on }; },
    dmxId: () => 'dmx', laserId: 'laser', patchdeckId: 'pd',
    stato: id => b.muto[id] ? null : { at: b.ora, j: id === 'laser' ? { laser: { cubes: [{ armed: b.armati }] } } : { services: b.st[id] } },
    osc: (a, v) => b.osc.push([a, ...v]),
    mqtt: (t, o) => { if (!b.broker) return false; b.mqtt.push([t, o]); const id = t.split('/')[2];
      if (b.st[id] && o.service && !b.muto[id]) b.st[id][o.service] = o.action === 'enable' ? 'active' : 'inactive';
      if (id === 'laser' && o.action === 'blackout') b.armati = false; return true; },
    video: { send: c => { if (!b.vst) return false; b.video.push(c); if (c.cmd === 'blackout') b.vst.blackout = c.on; if (c.cmd === 'vtl.follow') b.vst.follow = c.on; return true; }, stato: () => b.vst },
    auto: { lascia: () => { const a = b.auto; b.auto = null; return a; }, riprendi: a => { b.ripreso = a; return null; } },
    broadcast: m => b.msg.push(m), ...opt, ...extra });
  b.m = b.apri();
  return b;
}

test('MANO MIA: tutto in LIVE in un colpo, RIPRENDI rimette solo quello che seguiva', () => {
  const b = banco(), r = b.m.prendi(null);
  assert.equal(r.ok, true);
  assert.deepEqual(b.attiva, [[['laserTimeline', 'regiaTimeline', 'videoTimeline', 'audioTimeline'], false]]);
  assert.equal(b.st.dmx.show_active, 'inactive');
  assert.deepEqual(b.video, [{ cmd: 'vtl.follow', on: false }]);
  assert.deepEqual(b.osc, []);                      // quello che e' in onda resta: nessun nero
  assert.equal(b.armati, true);
  b.m.prendi(null);                                 // premuto due volte: non dimentica
  b.m.riprendi(null);
  assert.deepEqual(b.attiva.at(-1), [['laserTimeline', 'regiaTimeline', 'videoTimeline', 'audioTimeline'], true]);
  assert.equal(b.lay.headTimeline.active, false);   // era gia' in LIVE: resta
  assert.equal(b.st.dmx.show_active, 'active');
  assert.equal(b.vst.follow, true);
  assert.deepEqual(b.m.stato(), { mano: {}, panic: null });
  assert.equal(b.mqtt.filter(x => x[0] === TOPIC).at(-1)[1].mano.length, 0);
});

test('un reparto solo: la musica alla persona, il resto va avanti; anche l’autoplay si ferma e riparte', () => {
  const b = banco(); b.auto = { source: 'x', mode: 'order', fade: 8 };
  b.m.prendi('audio');
  assert.deepEqual(b.attiva, [[['audioTimeline'], false]]);
  assert.equal(b.st.dmx.show_active, 'active'); assert.equal(b.vst.follow, true);
  assert.deepEqual(Object.keys(b.m.stato().mano), ['audio']);
  b.m.riprendi(['audio']);
  assert.equal(b.lay.audioTimeline.active, true); assert.deepEqual(b.ripreso, { source: 'x', mode: 'order', fade: 8 });
  assert.equal(b.m.prendi(['boh']).ok, false);
});

test('PANIC: nero su tutto, la musica continua; si toglie a parte e il laser resta disarmato', () => {
  const b = banco(); b.m.panic('prova');
  assert.deepEqual(b.osc[0], ['/dmx/blackout', 1]);
  assert.deepEqual(b.video[0], { cmd: 'blackout', on: true });   // il nero parte prima delle tracce
  assert.deepEqual(b.m.stato().panic.esito, { luci: 'nero', laser: 'nero', video: 'nero', patchdeck: 'nero' });
  assert.equal(b.lay.audioTimeline.active, true); assert.equal(b.lay.videoTimeline.active, false);
  assert.equal(b.m.riprendi(null).ok, false);        // con il nero acceso niente riparte
  assert.equal(b.m.riprendi(['audio']).ok, true);
  b.m.panic();                                       // di nuovo: i deck da riaccendere restano quelli di prima
  b.m.togli();
  assert.deepEqual(b.st.pd, { deck_a: 'active', deck_b: 'inactive' });
  assert.equal(b.vst.blackout, false); assert.equal(b.osc.at(-1)[1], 0); assert.equal(b.armati, false);
  assert.deepEqual(Object.keys(b.m.stato().mano), ['luci', 'laser', 'video', 'gaia']);   // le tracce aspettano RIPRENDI
  assert.equal(b.m.riprendi(null).ok, true); assert.equal(b.lay.regiaTimeline.active, true);
});

test('PANIC con guasti: motore video spento, DMX Master muta, un comando che si rompe', () => {
  const b = banco({ osc: () => { throw new Error('rete'); } }); b.vst = null; b.muto.dmx = true;
  assert.equal(b.m.panic().ok, true);
  assert.deepEqual(b.m.stato().panic.esito, { luci: 'assente', laser: 'nero', video: 'assente', patchdeck: 'nero' });
  assert.ok(b.mqtt.some(([t, o]) => t === 'gaia/device/dmx/command' && o.service === 'show_active' && o.action === 'disable'));   // si prova lo stesso
  b.vst = { blackout: false, follow: false }; b.m.videoSu();       // il motore torna: subito nero
  assert.equal(b.vst.blackout, true);
  b.vst.blackout = false; b.ora += 5000;                            // tolto a mano dalla Regia: si dice, non si combatte
  assert.equal(b.m.stato().panic.esito.video, 'acceso');
  b.broker = false; assert.equal(b.m.prendi(['luci']).ok, true);
});

test('PANIC gia’ dato dall’app Show a bridge spento: il bridge sa cosa rimettere', () => {
  const b = banco(); b.st.dmx.show_active = 'inactive'; b.st.pd.deck_a = 'inactive';
  b.m.panic('app Show', { luci: true, deck: ['a', 'x'] }); b.m.togli(); b.m.riprendi(null);
  assert.equal(b.st.pd.deck_a, 'active'); assert.equal(b.st.pd.deck_b, 'inactive'); assert.equal(b.st.dmx.show_active, 'active');
});

test('traccia rimessa in TIMELINE a mano, o un altro show: non e’ piu’ mano mia', () => {
  const b = banco({ giroMs: 5 });
  b.m.stop(); const m = b.apri({ giroMs: 5 }); m.prendi(['laser', 'video']);
  b.lay.laserTimeline = { active: true };
  return new Promise(r => setTimeout(r, 40)).then(() => {
    assert.deepEqual(Object.keys(m.stato().mano), ['video']);
    b.quale = 'show:b'; const n = b.attiva.length, r = m.riprendi(null); m.stop();
    assert.equal(b.attiva.length, n); assert.ok(r.ok);              // non accende le tracce di un altro show
  });
});

test('il bridge riparte: si ricorda chi ha il controllo e il PANIC, non uno di ieri', async () => {
  const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'mano-')), 'mano.json');
  const b = banco({ file }); b.m.panic(); await b.m._salvato();
  const m2 = b.apri();
  assert.ok(m2.stato().panic); b.vst.blackout = false; m2.videoSu(); assert.equal(b.vst.blackout, true);
  m2.togli(); m2.riprendi(null); assert.equal(b.lay.laserTimeline.active, true); await m2._salvato();
  b.m.panic(); await b.m._salvato(); b.ora += 7 * 3600e3;
  assert.equal(b.apri().stato().panic, null);
});
