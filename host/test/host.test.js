'use strict';
// Avviatore Gaia Show: broker (TCP e WebSocket), servizi che cadono e ripartono, configurazione della
// macchina, avviatore intero con servizi finti. Porte libere a caso: mai quelle vere (11883, 19001, 8797).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const net = require('net');
const { spawn } = require('child_process');
const mqtt = require('mqtt');
const { startBroker } = require('../broker');
const { Supervisor } = require('../supervisor');
const { loadConfig } = require('../host');

const freePort = () => new Promise(r => { const s = net.createServer().listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => r(p)); }); });
const until = async (f, ms = 8000) => { const t = Date.now(); while (Date.now() - t < ms) { const v = await f(); if (v) return v; await new Promise(r => setTimeout(r, 50)); } throw new Error('scaduto'); };
const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'gaiahost-'));

test('broker: un messaggio dal TCP arriva al WebSocket, il trattenuto anche dopo', async () => {
  const [tcp, ws] = [await freePort(), await freePort()];
  const b = await startBroker({ tcp, ws, host: '127.0.0.1', log: () => {} });
  try {
    assert.strictEqual(b.own, true);
    const pub = await mqtt.connectAsync(`mqtt://127.0.0.1:${tcp}`);
    await pub.publishAsync('gaia/prova/trattenuto', 'si', { retain: true });
    const sub = await mqtt.connectAsync(`ws://127.0.0.1:${ws}`);
    const got = [];
    sub.on('message', (t, m) => got.push(`${t}=${m}`));
    await sub.subscribeAsync('gaia/prova/#');
    await pub.publishAsync('gaia/prova/x', 'ciao');
    await until(() => got.length >= 2);
    assert.deepStrictEqual(got.sort(), ['gaia/prova/trattenuto=si', 'gaia/prova/x=ciao']);
    // porta gia' occupata: non ne parte un secondo
    const b2 = await startBroker({ tcp, ws: false, log: () => {} });
    assert.strictEqual(b2.own, false);
    await pub.endAsync(); await sub.endAsync();
  } finally { await b.close(); }
});

test('servizio che cade riparte; spento resta spento; senza eseguibile non parte', async () => {
  const dir = tmp(), logs = [];
  const killed = [];
  const sup = new Supervisor({
    breve: { cmd: process.execPath, args: ['-e', 'console.log("ciao"); setTimeout(() => process.exit(3), 100)'] },
    lungo: { cmd: process.execPath, args: ['-e', 'setInterval(() => {}, 1000)'] },
    manca: { cmd: path.join(dir, 'non-esiste.exe') },
  }, { logDir: dir, log: m => logs.push(m), find: async () => [], kill: async pid => { killed.push(pid); try { process.kill(pid); } catch { /* chiuso */ } } });
  await sup.startAll();
  const s = sup.get('breve');
  await until(() => s.restarts >= 1 && s.child);
  assert.strictEqual(s.lastExit, 'codice 3');
  assert.match(fs.readFileSync(path.join(dir, 'breve.log'), 'utf8'), /ciao[\s\S]*uscito: 3/);
  assert.match(sup.get('manca').status().missing[0], /non-esiste\.exe/);
  assert.strictEqual(sup.get('lungo').status().running, true);
  const pid = sup.get('lungo').child.pid;
  await sup.action('disable', 'lungo');
  assert.ok(killed.includes(pid));
  await new Promise(r => setTimeout(r, 300));
  assert.strictEqual(sup.get('lungo').status().running, false);
  assert.strictEqual(sup.get('lungo').restarts, 0);
  await sup.action('enable', 'lungo');
  assert.strictEqual(sup.get('lungo').status().running, true);
  await assert.rejects(sup.action('boh', 'lungo'), /azione/);
  await sup.stopAll();
});

test('processo rimasto con la stessa firma: si chiude prima di avviare', async () => {
  const dir = tmp(), asked = [], killed = [];
  const sup = new Supervisor({
    v: { cmd: 'C:\\X\\gaia-video.exe', signature: ['C:\\X\\gaia-video.exe', '--id'] },
    b: { cmd: process.execPath, args: [path.join(dir, 'bridge.js')] },
  }, { logDir: dir, log: () => {}, find: async sig => { asked.push(sig); return sig[0].endsWith('bridge.js') ? [999999] : []; },
    kill: async pid => { killed.push(pid); try { process.kill(pid); } catch { /* il finto 999999 */ } } });
  fs.writeFileSync(path.join(dir, 'bridge.js'), 'setInterval(() => {}, 1000)');
  sup.get('v').missing = () => [];
  sup.get('v').def.cmd = process.execPath; sup.get('v').def.args = ['-e', '0'];
  await sup.get('v').start();
  await sup.get('b').start();
  assert.deepStrictEqual(asked, [['C:\\X\\gaia-video.exe', '--id'], [path.join(dir, 'bridge.js')]]);
  assert.deepStrictEqual(killed, [999999]);
  sup.get('v').enabled = false;
  await sup.stopAll();
  assert.strictEqual(sup.get('b').status().running, false);
});

test('configurazione: segnaposti, modifiche della macchina, GStreamer mancante', () => {
  const root = tmp(), data = path.join(root, 'data');
  fs.mkdirSync(data);
  fs.writeFileSync(path.join(data, 'host.local.json'), JSON.stringify({ id: 'Palco Due', services: { video: { enabled: false }, audio: { args: ['serve', '--device', 'MOTU'] } }, broker: { tcp: 21883 } }));
  const cfg = loadConfig({ config: path.join(__dirname, '..', 'host.json'), data, root });
  assert.strictEqual(cfg.id, 'palco-due');
  assert.strictEqual(cfg.broker.tcp, 21883);
  assert.strictEqual(cfg.broker.ws, 19001);
  assert.strictEqual(cfg.services.bridge.cmd, process.execPath);
  assert.strictEqual(cfg.services.bridge.args[0], path.join(root, 'plancia', 'bridge.js'));
  assert.strictEqual(cfg.services.bridge.env.GAIA_DEVICE_ID, 'palco-due');
  assert.strictEqual(cfg.services.video.enabled, false);
  assert.deepStrictEqual(cfg.services.audio.args, ['serve', '--device', 'MOTU']);
  assert.ok(cfg.services.video.env.PATH.startsWith(cfg.gst + ';'));
  assert.ok(cfg.services.video.signature.includes('--id') && cfg.services.video_curtain.signature.includes('--curtain'));
});

test('avviatore intero: stato, comandi, uno solo, fermata', async () => {
  const root = tmp(), data = path.join(root, 'data');
  fs.mkdirSync(data);
  const [ctl, tcp] = [await freePort(), await freePort()];
  const svc = path.join(root, 'servizio.js');
  fs.writeFileSync(svc, 'setInterval(() => {}, 1000)');
  fs.writeFileSync(path.join(root, 'host.json'), JSON.stringify({ control: { port: ctl }, broker: { tcp, ws: false, host: '127.0.0.1' }, services: { finto: { cmd: '{node}', args: [svc] } } }));
  const env = { ...process.env, GAIA_HOST_ROOT: root, GAIA_HOST_DATA: data, GAIA_HOST_CONFIG: path.join(root, 'host.json') };
  const host = spawn(process.execPath, [path.join(__dirname, '..', 'host.js')], { env, stdio: 'ignore' });
  const url = `http://127.0.0.1:${ctl}`;
  try {
    const st = await until(async () => { try { const j = await (await fetch(url + '/status')).json(); return j.services[0].running && j; } catch { return null; } });
    assert.strictEqual(st.broker.own, true);
    assert.strictEqual(st.broker.tcp, tcp);
    const pid = st.services[0].pid;
    // un secondo avviatore esce subito
    const second = spawn(process.execPath, [path.join(__dirname, '..', 'host.js')], { env, stdio: 'ignore' });
    assert.strictEqual(await new Promise(r => second.once('exit', r)), 0);
    const r = await (await fetch(url + '/service', { method: 'POST', body: JSON.stringify({ action: 'restart', name: 'finto' }) })).json();
    assert.ok(r.ok && r.service.running && r.service.pid !== pid);
    const bad = await fetch(url + '/service', { method: 'POST', headers: { origin: 'http://esempio.it' }, body: '{}' });
    assert.strictEqual(bad.status, 403);
    assert.match(await (await fetch(url + '/')).text(), /Gaia Show/);
    const last = r.service.pid;
    await fetch(url + '/quit', { method: 'POST' });
    assert.strictEqual(await new Promise(res => host.once('exit', res)), 0);
    await until(() => { try { process.kill(last, 0); return false; } catch { return true; } });
    assert.match(fs.readFileSync(path.join(root, 'logs', 'host.log'), 'utf8'), /fermo tutto/);
  } finally { try { host.kill(); } catch { /* gia' uscito */ } }
});
