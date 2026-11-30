'use strict';
// Salvataggio a pezzi del layout condiviso (30/11, src/00-core-state.js + bridge.js):
// una modifica manda al bridge solo le parti cambiate (shared_patch), il bridge la rimanda
// agli altri tablet e la scrive in state.json; un tablet applica le patch degli altri.
//   node test/shared-patch.js   (incluso in npm run check)
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const WebSocket = require('ws');
const { startPlancia, sleep } = require('./browser-harness');

(async () => {
  const p = await startPlancia({ hooks: true });
  const ok = m => console.log('ok     ' + m);
  try {
    await p.ev(`(()=>{window.__sent=[];const s=WebSocket.prototype.send;
      WebSocket.prototype.send=function(d){try{const m=JSON.parse(d);if(/^shared_/.test(m.type))window.__sent.push({type:m.type,size:d.length,layout:Object.keys(m.patch?.layout?.set||{}),data:Object.keys(m.patch?.projectData?.set||{})})}catch{}return s.call(this,d)};return 1})()`);
    // scene laser pesanti nel layout: non devono viaggiare quando cambia un widget
    await p.ev(`(()=>{const T=window.__planciaTest;T.L.laserScenes=Array.from({length:3000},(_,i)=>({id:'zz'+i,pts:Array.from({length:40},(_,j)=>[i,j])}));T.save();return 1})()`);
    await sleep(800);
    await p.ev(`window.__sent.length=0;1`);

    const other = new WebSocket(`ws://127.0.0.1:${p.port}/`);
    const got = [];
    await new Promise(r => other.on('message', d => { const m = JSON.parse(d); if (m.type === 'hello') r(); if (/^shared_/.test(m.type)) got.push({ m, size: d.length }); }));

    // 1. un widget cambiato: solo layout.pages, piccolo
    const wid = await p.ev(`(()=>{const T=window.__planciaTest,w=T.L.pages[0].widgets[0];w.label='PROVA PATCH';T.save();T.save();T.save();return w.id})()`);
    await sleep(800);
    const sent = await p.ev(`window.__sent`);
    assert.equal(sent.length, 1, 'tre save() di fila -> un invio: ' + JSON.stringify(sent));
    assert.equal(sent[0].type, 'shared_patch');
    assert.deepEqual(sent[0].layout, ['pages']);
    assert.ok(sent[0].size < 200000, 'patch troppo grande: ' + sent[0].size);
    ok(`un widget cambiato: una patch con solo layout.pages (${sent[0].size} byte)`);
    const rx = got.find(x => x.m.type === 'shared_patch');
    assert.ok(rx && rx.m.patch.layout.set.pages[0].widgets[0].label === 'PROVA PATCH' && !('laserScenes' in rx.m.patch.layout.set), 'l\'altro tablet non ha ricevuto la patch');
    ok(`l'altro tablet riceve la patch (${rx.size} byte, revisione ${rx.m.revision})`);
    const status = await p.ev(`document.querySelector('#saveStatusTxt')?.textContent`);
    assert.equal(status, 'Auto ✓', 'stato del salvataggio: ' + status);
    const disk = JSON.parse(fs.readFileSync(path.join(p.tmp, 'state.json'), 'utf8'));
    assert.equal(disk.state.layout.pages[0].widgets[0].label, 'PROVA PATCH');
    assert.equal(disk.state.layout.laserScenes.length, 3000);
    ok('state.json scritto con la modifica e con le scene laser intatte');

    // 2. patch da un altro tablet: applicata, senza rimbalzo
    await p.ev(`window.__sent.length=0;1`);
    const pages = JSON.parse(JSON.stringify(disk.state.layout.pages));
    pages[0].widgets[0].label = 'DA ALTRO TABLET';
    other.send(JSON.stringify({ type: 'shared_patch', patch: { layout: { set: { pages, provaChiave: 7 }, del: [] } }, clientRevision: 1 }));
    await sleep(1200);
    const applied = await p.ev(`(()=>{const T=window.__planciaTest;return{label:T.L.pages[0].widgets.find(w=>w.id===${JSON.stringify(wid)}).label,k:T.L.provaChiave,laser:T.L.laserScenes.length,sent:window.__sent.length,dom:document.body.textContent.includes('DA ALTRO TABLET')}})()`);
    assert.deepEqual(applied, { label: 'DA ALTRO TABLET', k: 7, laser: 3000, sent: 0, dom: applied.dom });
    ok(`patch di un altro tablet applicata (scene laser intatte, nessun rinvio${applied.dom ? ', ridisegnata' : ''})`);

    // 3. chiave tolta dal layout
    other.send(JSON.stringify({ type: 'shared_patch', patch: { layout: { set: {}, del: ['provaChiave'] } }, clientRevision: 2 }));
    await sleep(600);
    assert.equal(await p.ev(`'provaChiave' in window.__planciaTest.L`), false);
    ok('chiave tolta dal layout');

    // 4. patch non valida: rifiutata
    const err = new Promise(r => other.on('message', d => { const m = JSON.parse(d); if (m.type === 'shared_error') r(m); }));
    other.send(JSON.stringify({ type: 'shared_patch', patch: { layout: { set: 5 } }, clientRevision: 3 }));
    assert.ok(await Promise.race([err, sleep(1500).then(() => null)]), 'patch non valida accettata');
    ok('patch non valida rifiutata');

    // 5. ricarica: la pagina riparte dallo stato del bridge
    await p.reload(); await sleep(1500);
    const after = await p.ev(`(()=>{const T=window.__planciaTest;return[T.L.pages[0].widgets.find(w=>w.id===${JSON.stringify(wid)}).label,T.L.laserScenes.length]})()`);
    assert.deepEqual(after, ['DA ALTRO TABLET', 3000]);
    ok('dopo la ricarica: stato del bridge con tutte le modifiche');
    other.close();
    assert.deepEqual(p.problems, []);
  } finally { p.close(); }
})().catch(e => { console.error('salvataggio a pezzi:', e.message); process.exitCode = 1; });
