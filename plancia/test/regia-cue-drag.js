'use strict';
// 16/12: la traccia "Cue scene" (luci) della Regia web si trascina col mouse come le clip,
// anche con l'orologio dello show acceso. Bridge e browser di prova (browser-harness):
// niente esce verso il motore vero o DMX Master.
//   node test/regia-cue-drag.js
const { startPlancia, sleep } = require('./browser-harness');

(async () => {
  const p = await startPlancia();
  const fail = [];
  const check = (ok, what) => { console.log((ok ? 'ok  ' : 'NO  ') + what); if (!ok) fail.push(what); };
  try {
    await p.send('Emulation.setDeviceMetricsOverride', { width: 1600, height: 1000, deviceScaleFactor: 1, mobile: false });
    await p.send('Page.navigate', { url: `http://127.0.0.1:${p.port}/regia/?clock=${encodeURIComponent('gaia/test/regia-cue-drag/clock')}` });
    await sleep(4000);
    // pannello Timeline visibile, una cue di scena a 5 s
    await p.ev(`(()=>{const tr=S.tl.tracks.find(t=>t.type==='cue');tr.items.length=0;tr.items.push({id:++S.tl.nid,t:5,k:0,f:1});TLV.sx=0;dirty();return 1})()`);
    const vis = await p.ev(`(()=>{const c=$('#tlCv'),r=c.getBoundingClientRect();return r.width>0&&r.height>0})()`);
    if (!vis) await p.ev(`(()=>{const b=[...document.querySelectorAll('.pnl')].find(x=>x.dataset.pnl==='tl');if(b){b.hidden=false;b.classList.remove('hid','col')}return 1})()`);
    await sleep(500);
    // trascina dalla bandierina: giu' sulla bandierina, sposta di 140 px, su
    const drag = (ext) => p.ev(`(async()=>{TLV.ext=${ext};$('#tlCv').scrollIntoView({block:'center'});$('#tlCv').focus();await new Promise(r=>setTimeout(r,200));const c=$('#tlCv'),b=c.getBoundingClientRect(),row=tlRows().find(r=>r.tr.type==='cue'),it=row.tr.items[0];
      if(!b.width)return {err:'timeline non visibile'};
      const x=b.left+tx(it.t)+10,y=b.top+row.y+10,o=x=>({bubbles:true,clientX:x,clientY:y,pointerId:1,button:0,buttons:1});
      const h=tlHit(x-b.left,y-b.top);
      c.dispatchEvent(new PointerEvent('pointerdown',o(x)));c.dispatchEvent(new PointerEvent('pointermove',o(x+70)));c.dispatchEvent(new PointerEvent('pointermove',o(x+140)));c.dispatchEvent(new PointerEvent('pointerup',o(x+140)));
      return {zone:h.zone,hit:!!h.it,t:it.t,zoom:S.tl.zoom}})()`);
    const a = await drag(false);
    check(a.zone === 'cue' && a.hit && a.t > 5, `Cue scene trascinata: ${JSON.stringify(a)}`);
    const t0 = a.t, b = await drag(true);
    check(b.hit && b.t > t0, `con l'orologio dello show: ${JSON.stringify(b)}`);
    check(!p.problems.length, `nessun errore nella pagina ${p.problems.join(' ').slice(0, 200)}`);
  } finally { p.close(); }
  if (fail.length) { console.error(`regia-cue-drag: ${fail.length} errori`); process.exit(1); }
})().catch(e => { console.error(e); process.exit(1); });
