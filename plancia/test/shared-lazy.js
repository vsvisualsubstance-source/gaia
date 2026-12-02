'use strict';
// Apertura leggera (30/11, bridge.js + src/00-core-state.js): la pagina riceve layout, elenco
// e progetto aperto; gli altri progetti arrivano dopo da /api/shared/project-data (gzip).
//   node test/shared-lazy.js   (incluso in npm run check)
const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const http = require('http');
const WebSocket = require('ws');
const { startPlancia, sleep } = require('./browser-harness');

const heavy = n => Array.from({ length: n }, (_, i) => ({ id: 'ls' + i, pts: Array.from({ length: 50 }, (_, j) => [i, j, 0.5]) }));
const base = JSON.parse(fs.readFileSync(path.join(__dirname, 'fixtures', 'state.json'), 'utf8'));

(async () => {
  const layout = base && base.state && base.state.layout;
  assert.ok(layout, 'fixture di stato senza layout');
  const ids = ['proj-a', 'proj-b', 'proj-c', 'proj-d'];
  const projectData = Object.fromEntries(ids.map(id => [id, { ...layout, _projectId: id, _projectName: id, laserScenes: heavy(1500) }]));
  const state = { revision: 3, state: { layout: { ...layout, _projectId: 'proj-a', _projectName: 'proj-a' }, projects: ids.map(id => ({ id, name: id, updated: 1 })), projectData } };
  const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'plancia-lazy-')), 'state.json');
  fs.writeFileSync(file, JSON.stringify(state));
  const total = fs.statSync(file).size;
  const p = await startPlancia({ hooks: true, state: file });
  const ok = m => console.log('ok     ' + m);
  try {
    const html = await new Promise((r, j) => http.get(`http://127.0.0.1:${p.port}/`, res => { let n = 0; res.on('data', d => n += d.length); res.on('end', () => r(n)); }).on('error', j));
    assert.ok(html < total / 3, `pagina ${html} byte su uno stato di ${total}`);
    const htmlGz = await new Promise((r, j) => http.get({ host: '127.0.0.1', port: p.port, path: '/', headers: { 'accept-encoding': 'gzip, deflate' } }, res => { let n = 0; res.on('data', d => n += d.length); res.on('end', () => r({ n, enc: res.headers['content-encoding'] })); }).on('error', j));
    assert.equal(htmlGz.enc, 'gzip');
    ok(`pagina compressa: ${(htmlGz.n / 1e6).toFixed(2)} MB`);
    ok(`pagina ${(html / 1e6).toFixed(2)} MB invece di ${(total / 1e6).toFixed(2)} MB (stato intero)`);

    const gz = await new Promise((r, j) => http.get({ host: '127.0.0.1', port: p.port, path: '/api/shared/project-data', headers: { 'accept-encoding': 'gzip' } }, res => { let n = 0; res.on('data', d => n += d.length); res.on('end', () => r({ n, enc: res.headers['content-encoding'] })); }).on('error', j));
    assert.equal(gz.enc, 'gzip');
    ok(`progetti compressi: ${(gz.n / 1e6).toFixed(2)} MB`);

    await sleep(2500);
    const loaded = await p.ev(`(()=>{const T=window.__planciaTest;return ${JSON.stringify(ids)}.map(id=>!!T.store.get('plancia.project.'+id))})()`);
    assert.deepEqual(loaded, [true, true, true, true]);
    ok('dopo l\'apertura arrivano tutti i progetti');

    // la pagina apre un altro progetto e lo salva: patch con solo quel progetto
    await p.ev(`(()=>{window.__sent=[];const s=WebSocket.prototype.send;WebSocket.prototype.send=function(d){try{const m=JSON.parse(d);if(/^shared_/.test(m.type))window.__sent.push({type:m.type,data:Object.keys(m.patch?.projectData?.set||{}),size:d.length})}catch{}return s.call(this,d)};return 1})()`);
    await p.ev(`(()=>{const T=window.__planciaTest;T.projLoad('proj-c');T.projUpdate('proj-c');return 1})()`);
    await sleep(800);
    const sent = await p.ev('window.__sent');
    assert.ok(sent.length >= 1 && sent.every(x => x.type === 'shared_patch') && sent.some(x => x.data.join() === 'proj-c'), JSON.stringify(sent));
    ok('aperto e salvato proj-c: patch con solo quel progetto');

    // un altro tablet manda lo stato intero ma con un solo progetto nei dati: gli altri restano
    const other = new WebSocket(`ws://127.0.0.1:${p.port}/`);
    const hello = await new Promise(r => other.on('message', d => { const m = JSON.parse(d); if (m.type === 'hello') r(m); }));
    assert.deepEqual(Object.keys(hello.sharedState.projectData), []);
    ok('hello con layout ed elenco, senza i dati dei progetti');
    const same = new WebSocket(`ws://127.0.0.1:${p.port}/?rev=${hello.sharedRevision}`);
    const hello2 = await new Promise(r => same.on('message', d => { const m = JSON.parse(d); if (m.type === 'hello') r(m); }));
    same.close();
    assert.ok(!hello2.sharedState && hello2.sharedRevision === hello.sharedRevision);
    ok('hello senza stato a chi ha gia l ultima revisione');
    const st = hello.sharedState; delete st.partial;
    other.send(JSON.stringify({ type: 'shared_state', state: st, clientRevision: 1 }));
    await sleep(1500);
    const projOnDisk = () => fs.readdirSync(path.join(p.tmp, 'projects')).filter(n => n.endsWith('.json')).map(n => decodeURIComponent(n.slice(0, -5))).sort();
    const disk = JSON.parse(fs.readFileSync(path.join(p.tmp, 'state.json'), 'utf8'));
    assert.ok(disk.projectFiles && !Object.keys(disk.state.projectData).length, 'state.json senza i dati dei progetti');
    assert.deepEqual(projOnDisk(), ids);
    ok('stato intero con dati parziali: gli altri progetti restano sul bridge');

    // eliminato un progetto dall'elenco: via anche i suoi dati
    await p.ev(`(()=>{window.__planciaTest.projDelete('proj-d');return 1})()`);
    await sleep(1500);
    assert.deepEqual(projOnDisk(), ['proj-a', 'proj-b', 'proj-c']);
    ok('progetto eliminato: dati tolti anche dal bridge');

    // bridge riavviato sui file divisi: tornano tutti i progetti, con le scene laser
    const p2 = await startPlancia({ state: path.join(p.tmp, 'state.json') });
    try {
      const back = await new Promise((r, j) => http.get(`http://127.0.0.1:${p2.port}/api/shared/project-data`, res => { let b = ''; res.on('data', d => b += d); res.on('end', () => r(JSON.parse(b))); }).on('error', j));
      assert.deepEqual(Object.keys(back.projectData).sort(), ['proj-a', 'proj-b', 'proj-c']);
      assert.equal(back.projectData['proj-b'].laserScenes.length, 1500);
      ok('bridge riavviato: progetti riletti dai loro file');
    } finally { p2.close(); }
    other.close();
    assert.deepEqual(p.problems, []);
  } finally { p.close(); }
})().catch(e => { console.error('apertura leggera:', e.message); process.exitCode = 1; });
