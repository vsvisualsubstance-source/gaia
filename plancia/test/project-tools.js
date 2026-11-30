'use strict';
// Strumenti di progetto (30/11): progetto guidato coi gruppi che DMX Master ha gia',
// 🧹 Ottimizza progetto, tracce laser/video/audio visibili quando il progetto le ha.
//   node test/project-tools.js   (incluso in npm run check)
const { startPlancia } = require('./browser-harness');

async function main() {
  const p = await startPlancia({ hooks: true });
  const fail = [];
  const check = (ok, msg) => { console.log(`${ok ? 'ok    ' : 'ERRORE'} ${msg}`); if (!ok) fail.push(msg); };
  try {
    const r = JSON.parse(await p.ev(`(async()=>{try{const T=window.__planciaTest,z=ms=>new Promise(r=>setTimeout(r,ms)),pub=[],out={};
      const d=T.G.devices['td-dmx-win']={...(T.G.devices['td-dmx-win']||{}),ts:Date.now(),_seen:Date.now()};
      d.params={...(d.params||{}),
        dmx_types:[{type:'par',group:'front'},{type:'bar',group:'ledbar'},{type:'blinder',group:'blinder'},{type:'haze',group:'fumi'},{type:'mh',group:'mh'}],
        dmx_groups:[{group:'front',kind:'chase',builtin:true,fixtures:0,source:'builtin'},{group:'ledbar',kind:'chase',fixtures:12,source:'td'},{group:'mh',kind:'heads',builtin:true,fixtures:0},
          {group:'blinder',kind:'level',fixtures:0,source:'td'},{group:'par9',kind:'chase',fixtures:0,source:'plancia'},{group:'consolle',kind:'chase',fixtures:3,source:'plancia'}]};
      const was={ok:T.G.ok,client:T.G.client};T.G.ok=true;T.G.client={publish:(t,b)=>{const m=JSON.parse(b);if(m.param==='dmx_groups')pub.push(m.value)}};
      const counts={bar:2,par:2,mh:0,blinder:1,haze:1,laser:1,wall:0,projector:0,speaker:0};
      out.plan=T.wzGroupPlan(counts).map(x=>x.type+'>'+x.group+':'+x.inTd);
      T.wzCreate('Prova gruppi',{mode:'lights',stage:'small',counts,extra:{consoleaudio:false,render3d:false},indep:false});
      out.groups=[...new Set(T.L.fixtures.filter(f=>f.address>0).map(f=>f.type+'>'+f.group))].sort();
      out.layoutGroups=(T.L.groups||[]).map(g=>g.group).sort();
      // timeline: il progetto ha un laser -> traccia Laser visibile anche vuota; nascosta con Tracce resta nascosta
      const tl=T.L.pages.flatMap(p=>p.widgets).find(w=>w.type==='timeline'&&w.addr==='/show'&&!w.readonly);
      const vis=()=>T.tlTrackDefs().filter(x=>T.tlTrackVisible(x,tl)).map(x=>x.id);
      out.tracks=vis();tl.tracksHidden=['laser'];out.tracksHidden=vis();delete tl.tracksHidden;
      // ottimizza: un gruppo senza luci nel progetto, un backup, il gruppo vuoto par9 in TD
      T.L.groups.push({group:'vuoto',kind:'chase',label:'Vuoto'});T.L.pagesBackup={x:{a:1}};
      out.items=T.optimizeItems().map(x=>x.id);
      T.openProjectOptimize();await z(200);
      document.querySelector('#opGo').click();await z(600);
      out.after={groups:T.L.groups.some(g=>g.group==='vuoto'),backup:'pagesBackup' in T.L};
      out.tdSent=pub.length?pub[0].map(g=>g.group).sort():null;
      // fader dei gruppi dal livello vero di TD (teste a 0 in TD, fader a 1 nella Plancia)
      const fd={id:'zf1',type:'fader',addr:'/dmx/group/mh',min:0,max:1,value:1};T.L.pages[0].widgets.push(fd);
      T.syncGroupFadersFromTD({heads_level:0,dmx_a_level:.5});out.faderTD=fd.value;
      T.SH.gAt={...(T.SH.gAt||{}),mh:Date.now()};T.syncGroupFadersFromTD({heads_level:.8});out.faderTouched=fd.value;
      // valore di TD invariato (status vecchio ripubblicato): il fader mosso qui resta dove l'ha messo chi lo usa
      T.SH.gAt.mh=0;fd.value=.6;T.syncGroupFadersFromTD({heads_level:.8});out.faderStale=fd.value;
      T.syncGroupFadersFromTD({heads_level:.4});out.faderChanged=fd.value;
      T.L.pages[0].widgets=T.L.pages[0].widgets.filter(w=>w!==fd);
      T.G.ok=was.ok;T.G.client=was.client;return JSON.stringify(out)}catch(e){return JSON.stringify({err:String(e.stack)})}})()`));
    if (r.err) console.log(r.err);
    check(JSON.stringify(r.plan) === JSON.stringify(['bar>ledbar:true', 'par>front:true', 'blinder>blinder:true', 'haze>fumi:false']), `riepilogo gruppi: ${r.plan}`);
    check(JSON.stringify(r.groups) === JSON.stringify(['bar>ledbar', 'blinder>blinder', 'haze>fumi', 'par>front']), `luci nei gruppi di DMX Master (dmx_types): ${r.groups}`);
    check(['ledbar', 'front', 'blinder', 'fumi'].every(g => r.layoutGroups.includes(g)) && !r.layoutGroups.some(g => /^(bar|par)\d/.test(g)), `nessun gruppo per luce: ${r.layoutGroups}`);
    check(r.tracks.includes('laser') && !r.tracks.includes('video'), `timeline: Laser visibile (c'e' un laser), Video no: ${r.tracks}`);
    check(!r.tracksHidden.includes('laser'), 'timeline: Laser nascosta con Tracce resta nascosta');
    check(['groups', 'tdgroups', 'pagesBackup'].every(i => r.items.includes(i)), `ottimizza propone: ${r.items}`);
    check(!r.after.groups && !r.after.backup, 'ottimizza: gruppo senza luci e copia di sicurezza tolti');
    check(r.tdSent && !r.tdSent.includes('par9') && r.tdSent.includes('consolle') && r.tdSent.includes('ledbar'), `DMX Master: tolto solo par9 (${r.tdSent})`);
    check(r.faderTD === 0 && r.faderTouched === 0, `fader Teste segue heads_level di TD (${r.faderTD}), non mentre lo si tocca (${r.faderTouched})`);
    check(r.faderStale === 0.6 && Math.abs(r.faderChanged - 0.4) < 1e-9, `valore di TD invariato: il fader resta (${r.faderStale}); cambiato in TD: segue (${r.faderChanged})`);
    check(!p.problems.length, `nessun errore nella pagina ${p.problems.join(' ').slice(0, 300)}`);
  } finally { p.close(); }
  if (fail.length) { console.error(`project-tools: ${fail.length} errori`); process.exit(1); }
}
main().catch(e => { console.error(e); process.exit(1); });
