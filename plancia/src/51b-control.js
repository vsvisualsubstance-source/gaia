/* ---------- mappature dei controller (APC e MIDI generico) ---------- */
// L.control.maps: controllo MIDI -> funzione dello show (Show, luci, Regia, widget). Le esegue il
// bridge (control-map.js / control-live.js), anche a tablet chiusi, e accende i LED degli APC.
// Qui: impara (muovi un controllo, scegli la funzione), mappatura di partenza per un APC
// collegato, esporta / importa il file delle mappature. Stanno nel progetto.
const CTL={profiles:null,targets:null,status:null,flash:{},pendingImport:null};
const ctlMaps=()=>(L.control&&Array.isArray(L.control.maps))?L.control.maps:[];
function ctlSetMaps(maps){L.control={...(L.control||{}),maps};save()}
async function ctlLoad(){
  try{
    if(!CTL.profiles){const r=await fetch('/api/control/profiles').then(x=>x.json());if(!r.ok)throw new Error(r.error);CTL.profiles=r.profiles;CTL.targets=r.targets}
    const s=await fetch('/api/control/status').then(x=>x.json());if(s.ok)CTL.status=s;
  }catch(e){showError('Controller: bridge non raggiungibile ('+e.message+')')}
}
const ctlProfile=id=>CTL.profiles?.find(p=>p.id===id)||null;
const ctlPortProfile=port=>CTL.status?.inputs?.find(i=>i.name===port)?.profile||null;
const ctlControl=src=>{const p=ctlProfile(src.profile||ctlPortProfile(src.port));return p?.controls.find(c=>c.id===src.control||(c.kind===src.kind&&c.ch===src.ch&&c.n===src.n))||null};
function ctlSrcText(src){
  const c=ctlControl(src),p=ctlProfile(src.profile);
  const raw=`${src.kind==='cc'?'CC':'Nota'} ${src.n} · ch ${src.ch}`;
  return c?`<b>${esc(c.label)}</b> <span class="hint">${esc(p?.name||src.port||'')} · ${raw}</span>`:`<b>${raw}</b> <span class="hint">${esc(src.port||'qualsiasi porta')}</span>`;
}
// funzioni dello show che si possono scegliere: [{group, label, t}]
function ctlTargetList(){
  const out=[],add=(group,label,t)=>out.push({group,label,t});
  [['show.go','GO'],['show.back','BACK'],['show.toggle','play/pausa'],['show.play','play'],['show.pause','pausa'],['show.stop','stop']].forEach(([type,l])=>add('Show',l,{type}));
  add('Luci','master',{type:'dmx.master'});add('Luci','tempo di fade (0-10 s)',{type:'dmx.fade'});
  add('Luci','blackout',{type:'dmx.blackout'});add('Luci','strobo (finché tieni premuto)',{type:'dmx.strobe'});
  for(const g of groupsOf())add('Luci · gruppi',g.label||g.group,{type:'dmx.group',group:g.group,label:g.label||g.group});
  for(const s of projScenes())add('Luci · scene',`${String(s.index).padStart(2,'0')} · ${s.label||s.id}`,{type:'dmx.scene',index:s.index,label:s.label||s.id});
  for(let i=0;i<16;i++)add('Regia · fader',`CH${i+1}`,{type:'video.fader',ch:i});
  add('Regia','crossfader A/B',{type:'video.xf'});add('Regia','master',{type:'video.master'});add('Regia','blackout',{type:'video.blackout'});
  add('Regia','cue GO',{type:'video.cue.go'});add('Regia','cue BACK',{type:'video.cue.back'});add('Regia','tutto a zero (2 s)',{type:'video.panic'});
  for(let k=0;k<8;k++)add('Regia · scene',`scena ${k+1}`,{type:'video.scene',k});
  for(const p of L.pages||[])for(const w of p.widgets||[])if(['fader','knob','button'].includes(w.type)&&w.addr)add('Widget',`${p.name} · ${w.label||NAMES[w.type]}`,{type:'widget',id:w.id,label:`${p.name} · ${w.label||NAMES[w.type]}`});
  add('Emergenza','PANIC (nero luci, laser e video)',{type:'panic'});add('Emergenza','PANIC: togli il nero',{type:'panic.off'});
  add('Emergenza','MANO MIA: tutto',{type:'mano'});for(const [k,l] of [['luci','luci'],['laser','laser'],['video','video'],['audio','musica']])add('Emergenza','MANO MIA: '+l,{type:'mano.'+k});
  add('Emergenza','MANO MIA: riprendi la timeline',{type:'mano.riprendi'});
  return out;
}
const ctlKey=t=>!t?'':[t.type,t.index??t.group??t.ch??t.k??t.id??''].join(':');
function ctlTargetSelect(map,list){
  const cur=ctlKey(map.t);let groups='',last=null,found=!map.t;
  list.forEach((x,i)=>{if(x.group!==last){groups+=(last!=null?'</optgroup>':'')+`<optgroup label="${esc(x.group)}">`;last=x.group}
    const sel=ctlKey(x.t)===cur;if(sel)found=true;groups+=`<option value="${i}"${sel?' selected':''}>${esc(x.group.split(' · ')[0]+' · '+x.label)}</option>`});
  if(last!=null)groups+='</optgroup>';
  // funzione che qui non c'è più (scena tolta dalla scaletta, widget cancellato): resta visibile
  const miss=!found?`<option value="keep" selected>⚠ ${esc(map.t.label||map.t.type)} (non trovata)</option>`:'';
  return`<select class="ctl-t"><option value="">— nessuna funzione —</option>${miss}${groups}</select>`;
}
function ctlOptions(map){
  const k=CTL.targets?.[map.t?.type]?.kind,c=ctlControl(map.src),bits=[];
  if(k==='value'&&map.src.kind==='cc'&&!map.src.rel){
    bits.push(`<label class="chk" title="Il fader agisce solo dopo aver raggiunto il valore di adesso (niente salti)"><input type="checkbox" class="ctl-pick"${map.pickup===false?'':' checked'}> presa</label>`);
    bits.push(`<label class="chk"><input type="checkbox" class="ctl-inv"${map.invert?' checked':''}> inverti</label>`);
  }
  if(k==='switch'){const def=CTL.targets[map.t.type].mode;bits.push(`<select class="ctl-mode"><option value="toggle"${(map.mode||def)==='toggle'?' selected':''}>premi = acceso/spento</option><option value="momentary"${(map.mode||def)==='momentary'?' selected':''}>acceso finché premi</option></select>`)}
  if(c?.led&&c.led!=='ring'&&c.led!=='mono')bits.push(`<select class="ctl-col" title="Colore del LED">${['','green','red','yellow','orange','amber','cyan','turquoise','blue','purple','pink','white'].map(x=>`<option value="${x}"${(map.color||'')===x?' selected':''}>${x?x:'colore auto'}</option>`).join('')}</select>`);
  return bits.join('');
}
function openControlMaps(){
  const s=$('#scrim');s.hidden=false;
  s.innerHTML=`<div class="sheet ctl-sheet" role="dialog" aria-label="Mappature controller"><div class="top"><h3>Mappature controller</h3><button class="btn ghost" id="ctlClose">Chiudi</button></div><p class="hint">Carico…</p></div>`;
  s.querySelector('#ctlClose').onclick=closeSheet;
  ctlLoad().then(ctlPaint);
}
function ctlPaint(){
  const s=$('#scrim');if(s.hidden||!s.querySelector('.ctl-sheet'))return;
  const maps=ctlMaps(),list=ctlTargetList(),inputs=CTL.status?.inputs||[];
  const known=inputs.filter(i=>i.profile),profIds=[...new Set(known.map(i=>i.profile))];
  const pick=CTL.profiles?`<select id="ctlProf">${CTL.profiles.map(p=>`<option value="${p.id}"${profIds[0]===p.id?' selected':''}>${esc(p.name)}${profIds.includes(p.id)?' (collegato)':''}</option>`).join('')}</select>`:'';
  s.innerHTML=`<div class="sheet ctl-sheet" role="dialog" aria-label="Mappature controller">
    <div class="top"><h3>Mappature controller</h3><button class="btn ghost" id="ctlClose">Chiudi</button></div>
    <p class="hint">Collegati: ${inputs.length?inputs.map(i=>`<b>${esc(i.name)}</b>${i.profile?` (${esc(ctlProfile(i.profile)?.name||i.profile)}${CTL.status.ports?.some(p=>p.port===i.name)?', LED':''})`:''}`).join(' · '):'nessun controller MIDI'} · motore video ${CTL.status?.video?'collegato':'<b>non collegato</b> (i comandi della Regia non partono)'}.
      Le mappature stanno nel progetto e le esegue il bridge, anche a tablet chiusi.</p>
    <div class="row"><button class="btn primary" id="ctlLearn" title="Muovi un fader o premi un tasto sul controller, poi scegli la funzione">＋ Impara</button>
      ${pick}<button class="btn" id="ctlDefaults" title="Prepara una mappatura di partenza per questo controller: sostituisce le sue mappature">Mappa di partenza</button>
      <button class="btn ghost" id="ctlExport">⇩ Esporta</button><button class="btn ghost" id="ctlImport">⇪ Importa</button>
      <button class="btn ghost danger" id="ctlClear"${maps.length?'':' disabled'}>Svuota</button></div>
    ${CTL.pendingImport?`<div class="row ctl-imp"><span class="hint">File <b>${esc(CTL.pendingImport.file)}</b>: ${CTL.pendingImport.maps.length} mappature.</span><button class="btn sm" id="ctlImpAdd">Aggiungi</button><button class="btn sm danger" id="ctlImpRep">Sostituisci tutte</button><button class="btn sm ghost" id="ctlImpNo">Annulla</button></div>`:''}
    <div class="md-list ctl-list">${maps.length?maps.map((m,i)=>`<div class="md-row ctl-row${CTL.flash[m.id]?' pr-on':''}" data-i="${i}">
      <span class="ctl-src" style="min-width:210px">${ctlSrcText(m.src)}</span>${ctlTargetSelect(m,list)}<span class="ctl-opt">${m.t?ctlOptions(m):''}</span>
      <button class="btn sm ghost danger ctl-del" title="Togli">×</button></div>`).join(''):'<p class="hint">Nessuna mappatura. "＋ Impara" e muovi un controllo, oppure "Mappa di partenza" per un APC.</p>'}</div>
  </div>`;
  s.querySelector('#ctlClose').onclick=()=>{CTL.pendingImport=null;closeSheet()};
  s.querySelector('#ctlLearn').onclick=ctlLearn;
  s.querySelector('#ctlDefaults').onclick=()=>ctlDefaults(s.querySelector('#ctlProf')?.value);
  s.querySelector('#ctlExport').onclick=ctlExport;
  s.querySelector('#ctlImport').onclick=ctlImport;
  s.querySelector('#ctlClear').onclick=async()=>{if(await uiConfirm(`Togliere tutte le ${maps.length} mappature dei controller di questo progetto?`,{ok:'Svuota'})){ctlSetMaps([]);ctlPaint()}};
  if(CTL.pendingImport){
    s.querySelector('#ctlImpAdd').onclick=()=>{const ids=new Set(maps.map(m=>m.id));ctlSetMaps([...maps,...CTL.pendingImport.maps.map(m=>ids.has(m.id)?{...m,id:m.id+'-'+uid()}:m)]);CTL.pendingImport=null;ctlPaint()};
    s.querySelector('#ctlImpRep').onclick=()=>{ctlSetMaps(CTL.pendingImport.maps);CTL.pendingImport=null;ctlPaint()};
    s.querySelector('#ctlImpNo').onclick=()=>{CTL.pendingImport=null;ctlPaint()};
  }
  s.querySelectorAll('.ctl-row').forEach(row=>{
    const i=+row.dataset.i,upd=f=>{const all=ctlMaps().slice();all[i]=f({...all[i]});ctlSetMaps(all)};
    row.querySelector('.ctl-t').onchange=e=>{const v=e.target.value;if(v==='keep')return;upd(m=>{const x=list[+v];if(v===''){m.t=null;delete m.color}else m.t=x.t;delete m.mode;return m});ctlPaint()};
    row.querySelector('.ctl-pick')?.addEventListener('change',e=>upd(m=>{if(e.target.checked)delete m.pickup;else m.pickup=false;return m}));
    row.querySelector('.ctl-inv')?.addEventListener('change',e=>upd(m=>{if(e.target.checked)m.invert=true;else delete m.invert;return m}));
    row.querySelector('.ctl-mode')?.addEventListener('change',e=>upd(m=>{m.mode=e.target.value;return m}));
    row.querySelector('.ctl-col')?.addEventListener('change',e=>upd(m=>{if(e.target.value)m.color=e.target.value;else delete m.color;return m}));
    row.querySelector('.ctl-del').onclick=()=>{const all=ctlMaps().slice();all.splice(i,1);ctlSetMaps(all);ctlPaint()};
  });
}
// impara: prossimo messaggio -> riga nuova (o quella che c'è già per quel controllo)
function ctlLearn(){
  midiLearn('nuova mappatura',m=>{
    const prof=ctlPortProfile(m.port),p=ctlProfile(prof),c=p?.controls.find(x=>x.kind===m.kind&&x.ch===m.ch&&x.n===m.n)||null;
    const src={kind:m.kind,ch:m.ch,n:m.n,...(prof?{profile:prof}:{port:m.port}),...(c?{control:c.id}:{}),...(c?.type==='encoder'?{rel:true}:{})};
    const maps=ctlMaps(),same=maps.findIndex(x=>x.src.kind===src.kind&&x.src.ch===src.ch&&x.src.n===src.n&&(x.src.profile||x.src.port||'')===(src.profile||src.port||''));
    if(same>=0){showInfo(`${c?.label||'Questo controllo'} è già mappato: cambia la sua funzione nella riga evidenziata.`);ctlFlash(maps[same].id);return}
    const id='m-'+uid();ctlSetMaps([...maps,{id,src,t:null}]);ctlPaint();ctlFlash(id);
    const row=[...document.querySelectorAll('.ctl-row')].pop();row?.querySelector('.ctl-t')?.focus();
    showInfo(`${c?.label||(m.kind==='cc'?'CC '+m.n:'Nota '+m.n)}: scegli la funzione nella riga nuova.`);
  });
}
function ctlFlash(id){CTL.flash[id]=1;ctlPaint();setTimeout(()=>{delete CTL.flash[id];ctlPaint()},1200)}
// dal bridge (51-midi.js): evidenzia le righe toccate dal controller
function ctlMidiIn(m){
  if($('#scrim').hidden||!document.querySelector('.ctl-sheet')||(m.kind==='note'&&!m.on))return;
  const prof=ctlPortProfile(m.port);
  ctlMaps().forEach((x,i)=>{if(x.src.kind!==m.kind||x.src.ch!==m.ch||x.src.n!==m.n)return;
    if(x.src.profile?x.src.profile!==prof:x.src.port&&x.src.port!==m.port)return;
    const row=document.querySelector(`.ctl-row[data-i="${i}"]`);if(row){row.classList.add('pr-on');clearTimeout(row._t);row._t=setTimeout(()=>row.classList.remove('pr-on'),400)}});
}
async function ctlDefaults(profile){
  if(!profile)return;
  const p=ctlProfile(profile),maps=ctlMaps(),mine=maps.filter(m=>m.src.profile===profile);
  if(mine.length&&!await uiConfirm(`Sostituire le ${mine.length} mappature di ${p?.name||profile} con quella di partenza?`,{ok:'Sostituisci'}))return;
  const scenes=projScenes().map(s=>({index:s.index,label:s.label||s.id,color:tdSceneLook(s).ic||''}));
  const groups=groupsOf().map(g=>({group:g.group,label:g.label||g.group}));
  try{const r=await fetch('/api/control/defaults',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({profile,scenes,groups})}).then(x=>x.json());
    if(!r.ok)throw new Error(r.error);
    ctlSetMaps([...maps.filter(m=>m.src.profile!==profile),...r.maps]);ctlPaint();
    showInfo(`${p?.name||profile}: ${r.maps.length} mappature di partenza${scenes.length?'':' (nessuna scena DMX in scaletta: la griglia resta libera)'}. Cambiale riga per riga.`);
  }catch(e){showError('Mappa di partenza: '+e.message)}
}
function ctlExport(){
  const maps=ctlMaps();if(!maps.length){showError('Nessuna mappatura da esportare.');return}
  const name=(L._projectName||'gaia').trim()||'gaia',doc={gaia:'control-map',v:1,name,maps};
  const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([JSON.stringify(doc,null,1)],{type:'application/json'}));
  a.download=`${name.replace(/[^\w.-]+/g,'_')}.controller.json`;document.body.appendChild(a);a.click();a.remove();setTimeout(()=>URL.revokeObjectURL(a.href),5000);
  showInfo(`Esportate ${maps.length} mappature.`);
}
function ctlImport(){
  const inp=document.createElement('input');inp.type='file';inp.accept='.json,application/json';
  inp.onchange=async()=>{const f=inp.files?.[0];if(!f)return;
    let doc;try{doc=JSON.parse(await f.text())}catch{showError('Importa: il file non è JSON.');return}
    const list=Array.isArray(doc)?doc:doc?.gaia==='control-map'?doc.maps:null;
    const maps=(list||[]).filter(m=>m&&m.src&&(m.src.kind==='cc'||m.src.kind==='note')&&+m.src.ch>=1&&+m.src.ch<=16&&+m.src.n>=0&&+m.src.n<=127);
    if(!maps.length){showError('Importa: non è un file di mappature dei controller di Gaia.');return}
    CTL.pendingImport={file:f.name,maps};ctlPaint()};
  inp.click();
}
