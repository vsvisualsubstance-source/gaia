'use strict';
// Progetto di prova (src/99-demo-project.js): si crea dal modello e ogni cosa che
// nomina esiste. La pagina gira in simulazione: niente esce verso DMX Master.
const { startPlancia, sleep } = require('./browser-harness');

async function main() {
  const p = await startPlancia({ hooks: true });
  const fail = [];
  const check = (ok, msg) => { console.log(`${ok ? 'ok    ' : 'ERRORE'} ${msg}`); if (!ok) fail.push(msg); };
  try {
    await p.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
    const r = JSON.parse(await p.ev(`(()=>{const T=window.__planciaTest;
      T.G.devices['td-dmx-win']={...(T.G.devices['td-dmx-win']||{}),params:{...(T.G.devices['td-dmx-win']?.params||{}),heads_motion_state:{source:'off'},dmx_effects_state:{live:[]},
        show_scene_catalog:['base','colore_rosso','colore_blu','pal_magenta_cyan','pal_forest','pal_deep_purple','teste_pubblico','teste_cielo','strobo_on','strobo_off'].map((id,index)=>({id,index,label:id,categories:id.startsWith('teste')?['heads']:id.startsWith('strobo')?['strobe']:id==='base'?['rigs','heads']:['rigs']}))}};
      const L=T.demoProjectLayout();T.L=L;T.render();
      const w=L.pages.flatMap(p=>p.widgets).find(x=>x.type==='timeline'&&x.addr==='/show'&&!x.readonly);
      const doc=T.timelineToTD(w).doc;return JSON.stringify({L,doc})})()`));
    const { L, doc } = r;
    const dmx = L.fixtures.filter(f => f.address > 0), types = new Set(L.fixtures.map(f => f.type));
    check(['mh', 'par', 'bar', 'blinder', 'haze', 'wall', 'screen', 'projector', 'speaker', 'laser'].every(t => types.has(t)), `rig con ogni tipo di luce: ${[...types].join(', ')}`);
    const size = { 'D+RGB 4CH': 4, 'Dimmer 1CH': 1, 'Haze 2CH': 2, 'Wecam Moving Head 30W 11ch': 11 };
    const spans = dmx.map(f => [f.address, f.address + size[f.model] - 1, f.name]).sort((a, b) => a[0] - b[0]);
    check(spans.every((s, i) => !i || s[0] > spans[i - 1][1]), `nessun indirizzo sovrapposto (${spans.length} luci, fino a ${spans.at(-1)[1]})`);
    check(L.fixtures.filter(f => f.group === 'front').map(f => f.unit).join() === '1,2,3,4' && L.fixtures.filter(f => f.group === 'back').every(f => f.unit === 1), 'front indipendenti, back a specchio');
    const projector = L.fixtures.find(f => f.type === 'projector');
    check(L.fixtures.some(f => f.id === projector.target), 'il proiettore punta allo schermo');

    const has = (list, id) => list.some(x => x.id === id);
    check(L.chaseTimeline.cues.every(c => c.chase === 'off' || has(L.chases, c.chase)), 'SEQUENZE: i chase esistono');
    check(L.fxTimeline.cues.every(c => c.effects.every(id => has(L.lightFx, id))), 'EFFETTI: gli effetti esistono');
    check(L.headTimeline.cues.every(c => c.scene === 'off' || has(L.headMotions, c.scene)), 'TESTE MOV.: i movimenti esistono');
    check(L.laserTimeline.cues.every(c => !c.scene || has(L.laserScenes, c.scene)), 'LASER: le scene esistono');
    check(!L.videoTimeline.active && !L.laserTimeline.active && !L.headTimeline.active, 'video, laser e movimento su OPS partono in LIVE');

    const groups = new Set(L.groups.map(g => g.group));
    check(L.lightFx.every(f => groups.has(f.target.group)) && dmx.every(f => groups.has(f.group)), 'effetti e luci usano gruppi del progetto');
    const laser = L.laserScenes;
    check(has(laser, 'demo-testo') && laser.find(s => s.id === 'demo-testo').strokes.length > 2, 'laser: scena di testo');
    check(laser.find(s => s.id === 'demo-frame').frames.length === 12 && laser.find(s => s.id === 'demo-tempo').tempo.sync, 'laser: animazione a frame e scena a tempo');

    check(doc.cues.filter(c => String(c.label).startsWith('⟳')).length > 10, `verso DMX Master: ${doc.cues.length} cue, chase compresi`);
    check(doc.motion.cues.length === 7 && doc.effects.cues.length === 6, 'verso DMX Master: tracce movimento ed effetti');
    check(new Set(doc.cues.map(c => c.time)).size === doc.cues.length, 'nessuna cue allo stesso istante');
    check(doc.effects.effects.every(f => !f.template) && doc.motion.scenes.every(s => !s.template), 'niente campi interni della Plancia verso TD');

    const audit = JSON.parse(await p.ev(`(()=>{const T=window.__planciaTest,w=T.L.pages.flatMap(p=>p.widgets).find(x=>x.type==='timeline'&&x.addr==='/show'&&!x.readonly);
      T.G.devices['td-dmx-win'].params.dmx_models=${JSON.stringify(Object.entries({ 'D+RGB 4CH': 4, 'Dimmer 1CH': 1, 'Haze 2CH': 2, 'Wecam Moving Head 30W 11ch': 11 }).map(([model, footprint]) => ({ model, footprint })))};
      const a=T.auditTimeline(T.timelineAuditData(w));T.openTimelineAudit(w);const n=document.querySelectorAll('.tla-row').length;document.querySelector('#auClose').click();
      T.openTimelineAI(w);const ai=!!document.querySelector('#taOut');document.querySelector('#taClose').click();return JSON.stringify({a,n,ai})})()`));
    audit.a.forEach(x => console.log(`      [${x.level}] ${x.track} ${x.t}: ${x.msg}`));
    check(!audit.a.some(x => x.level === 'errore'), `controllo timeline sul Demo: ${audit.a.length} segnalazioni, nessun errore`);
    check(audit.n === audit.a.length && audit.ai, 'fogli Controllo e Timeline con Ollama si aprono');

    // "Applica" di Timeline con Ollama: fetch finta, conferma automatica, poi annulla
    const applied = JSON.parse(await p.ev(`(async()=>{const T=window.__planciaTest,w=T.L.pages.flatMap(p=>p.widgets).find(x=>x.type==='timeline'&&x.addr==='/show'&&!x.readonly),z=ms=>new Promise(r=>setTimeout(r,ms));
      new MutationObserver(()=>{const b=document.querySelector('.ui-confirm [data-v="1"]');if(b)b.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true}))}).observe(document.body,{childList:true,subtree:true});
      const J=x=>JSON.stringify(x),before=J({cues:w.cues,d:w.duration,bpm:w.bpm,c:T.L.chaseTimeline,f:T.L.fxTimeline,m:T.L.headTimeline,l:T.L.laserTimeline,v:T.L.videoTimeline,a:T.L.audioTimeline,e:T.L.engineVideoTimeline,g:T.L.gaiaTimeline});
      const ch=T.L.chases[0].id,fx=T.L.lightFx[0].id,mo=T.L.headMotions[0].id,la=T.L.laserScenes[0].id,realFetch=window.fetch;
      const sents=[];let sent=null;
      const pdId=T.pdDevice();T.G.pdm[pdId]={...(T.G.pdm[pdId]||{}),patches:[1,2,3],patch_labels:['Tunnel blu','Fuoco','Nebbia']};
      const auBefore=T.AU.tracks;T.AU.tracks=Array.from({length:12},(_,i)=>({id:'tr'+i,title:'Brano '+i,seconds:240,bpm:126+i%4,camelot:(i%12+1)+'A',lufs:-12+i%5}));
      window.fetch=async(u,o)=>{if(String(u).includes('/models'))return{json:async()=>({ok:true,models:['finto'],default:'finto'})};const b=JSON.parse(o.body);sents.push(b);if(b.step==='lights')sent={u,body:b};
        const plan=b.step==='outline'?{bpm:128,notes:'prova',sections:[{name:'Intro',seconds:30,energy:20,mood:'calmo',colors:'blu'},{name:'Drop',seconds:30,energy:90,mood:'picco',colors:'rosso'},{name:'Fine',seconds:30,energy:20,mood:'',colors:'blu'}]}
          :b.step==='patchdeck'?{sections:[{patch:'1'},{patch:'2'},{patch:'3'}]}
          :b.step==='video'?{sections:[{video:'plasma'},{video:'tunnel'},{video:''}]}
          :b.step==='gaia'?{sections:[{say:'Benvenuti'},{say:''},{say:'Grazie'}]}
          :b.step==='lights'?{sections:[{scene:'colore_blu',motion:mo},{scene:'colore_rosso',heads:'teste_pubblico',chase:ch,effects:[fx]},{scene:'colore_blu',effects:[]}]}
          :{sections:[{laser:''},{laser:la},{laser:''}]};
        return{json:async()=>({ok:true,model:'finto',seconds:1,corrections:b.step==='lights'?['chase: prova']:[],plan})}};
      T.openTimelineAI(w);document.querySelector('#taPrompt').value='prova';document.querySelector('#taDur').value='1:30';document.querySelector('#taOut').click();await z(300);
      const outRows=document.querySelectorAll('.tl-out tr[data-i]').length,ins=document.querySelector('.tl-out tr[data-i="0"] [data-f=name]');ins.value='Inizio';
      document.querySelectorAll('[data-dept]').forEach(c=>c.checked=true);document.querySelector('#taFill').click();await z(500);window.fetch=realFetch;
      const pdLib=sents.find(b=>b.step==='patchdeck')?.lib.patches.map(x=>x.name).join(),auCol=(()=>{const rows=[...document.querySelectorAll('.ai-table:not(.tl-out) tr')],i=[...rows[0].children].findIndex(c=>/^Audio/.test(c.textContent));return rows.map(r=>r.children[i]?.textContent).join('|')})();
      const steps=sents.map(b=>b.step).join(),renamed=sents.find(b=>b.step==='laser')?.outline.sections[0].name;
      const warned=document.querySelector('.ai-plan:last-of-type')?.textContent.includes('chase: prova'),rows=document.querySelectorAll('.ai-table:not(.tl-out) tr').length;
      // il video va nel montaggio della Regia del progetto: chiamate al bridge finte, progetto di prova
      const rg=[],pid=T.L._projectId,evBefore=J(T.L.engineVideoTimeline)||'';T.L._projectId='proj-prova-ai';
      window.fetch=async(u,o)=>{rg.push([String(u).split('?')[0],o&&o.body?JSON.parse(o.body):null]);return{json:async()=>({ok:true,report:{clips:2,missing:[]},merged:false,backup:false})}};
      document.querySelector('#taApply').click();await z(400);
      const tl=T.L.pages.flatMap(p=>p.widgets).find(x=>x.type==='timeline'&&x.addr==='/show'&&!x.readonly),doc=T.timelineToTD(tl).doc;
      const conv=rg.find(x=>x[0]==='/api/show/regia-convert');
      const after={ev:conv?conv[1].cues:[],evId:conv&&conv[1].id,evSame:(J(T.L.engineVideoTimeline)||'')===evBefore,gaia:T.L.gaiaTimeline.cues,video:T.L.videoTimeline.cues,audio:T.L.audioTimeline.cues,cues:tl.cues,d:tl.duration,bpm:tl.bpm,chase:T.L.chaseTimeline.cues,fx:T.L.fxTimeline.cues,mo:T.L.headTimeline.cues,la:T.L.laserTimeline.cues,dirty:T.L.tlTdDirty,doc};
      T.openTimelineAI(tl);document.querySelector('#taUndo').click();await z(200);T.AU.tracks=auBefore;
      const restored=rg.find(x=>x[0]==='/api/show/regia-restore');after.restore=restored&&restored[1].id;window.fetch=realFetch;T.L._projectId=pid;
      const back=J({cues:tl.cues,d:tl.duration,bpm:tl.bpm,c:T.L.chaseTimeline,f:T.L.fxTimeline,m:T.L.headTimeline,l:T.L.laserTimeline,v:T.L.videoTimeline,a:T.L.audioTimeline,e:T.L.engineVideoTimeline,g:T.L.gaiaTimeline});
      return J({sent,warned,rows,after,undone:back===before,leftover:!!T.L.aiTlBackup,steps,outRows,renamed,pdLib,auCol})})()`));
    const af = applied.after;
    check(applied.sent.u === '/api/timeline-ai' && applied.sent.body.lib.scenes.some(s => s.id === 'colore_blu') && !applied.sent.body.lib.scenes.some(s => s.id === 'teste_pubblico') && applied.sent.body.lib.heads.some(s => s.id === 'teste_pubblico'), 'Ollama riceve le librerie vere, scene e teste separate');
    check(af.evId === 'proj-prova-ai' && af.restore === 'proj-prova-ai' && af.evSame, `video nel montaggio della Regia del progetto (regia-convert ${af.evId}), annulla lo rimette (regia-restore ${af.restore}), VIDEO MOTORE non toccata`);
    check(applied.after.ev.map(c => c.src).join() === 'plasma,tunnel' && applied.after.gaia.filter(c => c.action === 'say').map(c => c.text).join() === 'Benvenuti,Grazie' && applied.after.gaia.some(c => c.action === 'mood'), `applicata: video motore (${applied.after.ev.map(c => c.src)}) e Gaia (${applied.after.gaia.map(c => c.action + ':' + (c.text || c.delta))})`);
    check(applied.steps === 'outline,lights,laser,patchdeck,video,gaia' && applied.outRows === 3, `due passi: scaletta (${applied.outRows} sezioni), poi i reparti (${applied.steps}; audio nel codice)`);
    check(applied.pdLib === 'Tunnel blu,Fuoco,Nebbia', `PatchDeck: Ollama riceve le patch coi nomi (${applied.pdLib})`);
    check(/▶ Brano/.test(applied.auCol), `Audio: brani dalla libreria nella tabella (${applied.auCol})`);
    check(applied.after.video.length === 3 && applied.after.video.map(c => c.deck).join() === 'A,B,A' && applied.after.video[0].patch === 1, `applicata: cue PatchDeck a deck alternati (${JSON.stringify(applied.after.video.map(c => [c.time, c.deck, c.patch, c.fade]))})`);
    check(applied.after.audio.length >= 1 && applied.after.audio[0].src.kind === 'track' && applied.after.audio[0].time === 0, `applicata: cue audio (${JSON.stringify(applied.after.audio.map(c => [c.time, c.src.kind, c.src.id]))})`);
    check(applied.renamed === 'Inizio', 'la scaletta corretta a mano va ai reparti');
    check(applied.warned && applied.rows === 4, 'anteprima con 3 sezioni e correzioni in vista');
    check(af.d === 90 && af.bpm === 128 && af.dirty, 'applicata: durata, bpm, da mandare a TD');
    check(af.cues.split('\n').length === 4 && af.chase.length === 2 && af.fx.length === 2 && af.mo.length === 2 && af.la.length === 2, `applicata: cue su ogni traccia (${JSON.stringify(af.cues)})`);
    check(af.doc.motion.cues.length === 2 && af.doc.effects.cues.length === 2 && af.doc.cues.some(c => String(c.label).startsWith('⟳')), 'il documento per DMX Master contiene tutte le tracce');
    check(applied.undone && !applied.leftover, 'annulla: timeline esattamente come prima');

    // con la nota TD 60: chase nel campo chases, cue di sole teste su "teste", niente cue ⟳
    const n60 = JSON.parse(await p.ev(`(()=>{const T=window.__planciaTest,w=T.L.pages.flatMap(p=>p.widgets).find(x=>x.type==='timeline'&&x.addr==='/show'&&!x.readonly);
      T.G.dxm['td-dmx-win']={...(T.G.dxm['td-dmx-win']||{}),show:{timeline_features:['track','motion','effects','chases','scene_only'],scene_groups:['rig_a','rig_b','heads']}};
      const doc=T.timelineToTD(w).doc;T.openSceneEditor();const only=document.querySelectorAll('.sn-only').length;document.querySelector('#scnClose').click();
      delete T.G.dxm['td-dmx-win'].show;return JSON.stringify({doc,only})})()`));
    const d60 = n60.doc;
    check(!d60.cues.some(c => String(c.label).startsWith('⟳')) && d60.chases.cues.length === 4 && d60.chases.chases.length === 2 && !d60.chases.chases.some(c => c.template), `chase nel campo chases: ${d60.chases.cues.length} cue, ${d60.chases.chases.length} chase, ${d60.cues.length} cue luci`);
    check(d60.cues.filter(c => c.track === 'teste').map(c => c.scene).join() === 'teste_pubblico,teste_cielo,teste_pubblico' && d60.cues.filter(c => !c.track).length === 10, 'cue di sole teste sulla traccia teste, le altre sulla principale');
    check(n60.only === 3, 'editor scene: scelta dei gruppi (only)');

    // ogni pagina si apre senza errori
    const names = await p.ev(`[...document.querySelectorAll('#tabs > *')].map(x=>x.textContent)`);
    for (let i = 0; i < names.length; i++) { await p.ev(`document.querySelectorAll('#tabs > *')[${i}].click()`); await sleep(250); }
    check(names.length >= 15, `${names.length} pagine aperte`);
    const kinds = await p.ev(`(async()=>{[...document.querySelectorAll('#tabs > *')].find(x=>x.textContent==='Timeline').click();await new Promise(z=>setTimeout(z,300));return [...document.querySelectorAll('.tl-tracks .tl-trk .k')].map(k=>k.textContent)})()`);
    // VIDEO MOTORE compare solo col motore video collegato al bridge (dipende dalla macchina)
    check(kinds.length === 9 + (kinds.includes('VIDEO MOTORE') ? 1 : 0) && kinds.includes('AUDIO') && kinds.includes('GAIA'), `pagina Timeline, tutte le tracce: ${kinds.join(', ')}`);
    check(!p.problems.length, `nessun errore nella pagina ${p.problems.join(' ').slice(0, 300)}`);
  } finally { p.close(); }
  if (fail.length) { console.error(`demo-project: ${fail.length} errori`); process.exit(1); }
}
main().catch(e => { console.error(e); process.exit(1); });
