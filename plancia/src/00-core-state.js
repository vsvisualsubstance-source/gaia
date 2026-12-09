const COLS=16, ROWS=10;
const SWATCH=['#ffb23e','#3ec9ff','#ff5fa2','#9be15d','#b18cff','#e9ebef'];
// dimensioni di default e nome di ogni tipo di widget: li riempie registerWidget (05-widget-registry.js)
const DEF={}, NAMES={};
const KEY='plancia.layout.v3', CKEY='plancia.conn.v1';
const $=s=>document.querySelector(s);
const uid=()=>Math.random().toString(36).slice(2,9);
const clamp=(v,a=0,b=1)=>Math.min(b,Math.max(a,v));
const esc=s=>String(s??'').replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const bootstrap=window.__PLANCIA_SHARED__||{state:{layout:null,projects:[],projectData:{}},revision:0};
let sharedState=bootstrap.state||{layout:null,projects:[],projectData:{}},sharedRevision=bootstrap.revision||0;
let serverHasLayout=!!sharedState.layout,applyingSharedState=false,sharedSaveTimer=0,clientRevision=0,sharedDirty=false;
// Salvataggio a pezzi (30/11): lo stato condiviso e' sui 18 MB (tutti i progetti, scene laser
// da MB). Prima ogni save() lo trasformava tutto in testo due volte, lo scriveva nel browser e lo
// mandava intero al bridge, che lo rimandava intero agli altri tablet: la UI si bloccava a ogni
// modifica. Ora lo stato e' diviso in parti (ogni chiave del layout, l'elenco progetti, ogni
// progetto): save() segna solo cosa e' cambiato, dopo SHARED_DEBOUNCE ms si confrontano quelle
// parti con l'ultima versione salvata e si manda al bridge solo la differenza (shared_patch).
const SHARED_DEBOUNCE=200,LOCAL_CACHE_DELAY=2000;
let sharedAckRev=0,sharedFull=false,sharedBase=new Map(),sharedTouched={layout:false,projects:false,data:new Set()},localCacheTimer=0;
const partStr=v=>v===undefined?undefined:JSON.stringify(v);
function rebuildSharedBase(){
  sharedBase=new Map();const st=sharedState;
  for(const[k,v]of Object.entries(st.layout||{}))sharedBase.set('L:'+k,partStr(v));
  sharedBase.set('projects',partStr(st.projects||[]));
  for(const[id,v]of Object.entries(st.projectData||{}))sharedBase.set('P:'+id,partStr(v));
  sharedTouched={layout:false,projects:false,data:new Set()};
}
rebuildSharedBase();
// I dati dei progetti non aperti arrivano dopo l'apertura (30/11): la pagina parte con layout,
// elenco e progetto aperto, poi chiede gli altri al bridge, compressi. Fino ad allora
// store.get di un progetto non caricato da' null: chi ne ha bisogno aspetta whenProjData().
let projDataComplete=!sharedState.partial,projDataJob=null,projDataWaiters=[];
delete sharedState.partial;
if(!projDataComplete)setTimeout(loadProjectData,800);   // dopo il primo disegno della pagina
function whenProjData(){return projDataComplete?Promise.resolve():new Promise(r=>{projDataWaiters.push(r);loadProjectData()})}
function loadProjectData(){
  if(projDataComplete||projDataJob)return projDataJob;
  projDataJob=fetch('/api/shared/project-data',{cache:'no-store'}).then(r=>{if(!r.ok)throw new Error('HTTP '+r.status);return r.json()}).then(j=>{
    const st=sharedState,ids=new Set((st.projects||[]).map(p=>p?.id));
    // quelli gia' qui sono aggiornati (progetto aperto, patch arrivate nel frattempo): non si toccano
    for(const[id,v]of Object.entries(j.projectData||{}))if(ids.has(id)&&!(id in st.projectData)){st.projectData[id]=v;sharedBase.set('P:'+id,partStr(v))}
    projDataComplete=true;projDataJob=null;scheduleLocalCache(null);
    projDataWaiters.splice(0).forEach(f=>f());
  }).catch(e=>{projDataJob=null;console.info('Plancia: progetti non caricati, riprovo',e.message);setTimeout(loadProjectData,3000)});
  return projDataJob;
}
// Scene laser dopo l'apertura (09/12/2026): ~830 KB di punti ILDA su 870 di layout; un display
// Android lento non finiva nemmeno di leggere la pagina. Il bridge le toglie dal layout
// (laserLazy) e la pagina le chiede a /api/shared/laser-scenes. Finche' non sono arrivate
// sharedDiff non manda la chiave laserScenes (ne' set ne' del) e i progetti non si salvano.
let laserComplete=true,laserJob=null;
function laserLazyFrom(state){if(state&&state.laserLazy){delete state.laserLazy;laserComplete=false;return true}if(state)delete state.laserLazy;return false}
if(laserLazyFrom(sharedState))setTimeout(loadLaserScenes,300);
function loadLaserScenes(){
  if(laserComplete||laserJob)return laserJob;
  laserJob=fetch('/api/shared/laser-scenes',{cache:'no-store'}).then(r=>{if(!r.ok)throw new Error('HTTP '+r.status);return r.json()}).then(j=>{
    laserJob=null;if(laserComplete)return;laserComplete=true;
    const lay=sharedState.layout,srv=j.laserScenes;
    if(!lay||srv==null)return;
    sharedBase.set('L:laserScenes',partStr(srv));
    if(!('laserScenes' in lay)){lay.laserScenes=srv;sharedBase.set('L:laserScenes',partStr(srv))}
    else if(Array.isArray(lay.laserScenes)&&Array.isArray(srv)){
      // scene aggiunte qui prima dell'arrivo: si tengono, insieme a quelle del bridge
      const have=new Set(srv.map(s=>s&&s.id));lay.laserScenes=[...srv,...lay.laserScenes.filter(s=>!have.has(s&&s.id))];
      sharedTouched.layout=true;if(!applyingSharedState)sharedStateChanged();
    }
    if(typeof L!=='undefined'&&L===lay&&typeof render==='function')render();
  }).catch(e=>{laserJob=null;console.info('Plancia: scene laser non caricate, riprovo',e.message);setTimeout(loadLaserScenes,3000)});
  return laserJob;
}
// differenza tra lo stato e l'ultima versione salvata, solo nelle parti toccate (all = tutte)
function sharedDiff(all){
  const t=sharedTouched,st=sharedState,patch={},base=new Map();
  const cmp=(key,val,put,del)=>{const s=partStr(val);if(s===sharedBase.get(key))return;base.set(key,s);if(s===undefined)del();else put(s)};
  if(all||t.layout){const lay=st.layout||{},keys=new Set([...Object.keys(lay)]);
    for(const k of sharedBase.keys())if(k.startsWith('L:'))keys.add(k.slice(2));
    if(!laserComplete)keys.delete('laserScenes');
    for(const k of keys)cmp('L:'+k,lay[k],()=>{(patch.layout=patch.layout||{set:{},del:[]}).set[k]=lay[k]},()=>{(patch.layout=patch.layout||{set:{},del:[]}).del.push(k)})}
  if(all||t.projects)cmp('projects',st.projects||[],()=>{patch.projects=st.projects||[]},()=>{});
  const ids=new Set(all?[...Object.keys(st.projectData||{}),...[...sharedBase.keys()].filter(k=>k.startsWith('P:')).map(k=>k.slice(2))]:t.data);
  for(const id of ids)cmp('P:'+id,st.projectData?.[id],()=>{(patch.projectData=patch.projectData||{set:{},del:[]}).set[id]=st.projectData[id]},()=>{(patch.projectData=patch.projectData||{set:{},del:[]}).del.push(id)});
  return{patch,base,empty:!Object.keys(patch).length};
}
// copia nel browser: tutta dopo uno stato intero, se no solo layout/elenco/progetti toccati
let localTouched={layout:false,projects:false,data:new Set()};   // null = tutto
// save() all'avvio segna il layout come toccato anche se non cambia: prima di mandare lo stato
// intero al collegamento si guarda se c'e' davvero qualcosa di diverso
// una patch gia' partita ma non ancora confermata conta come modifica: lo stato del hello e' piu' vecchio
let sharedSentRev=0;
// connessione caduta con un salvataggio non confermato: puo' essersi perso, al prossimo giro tutto lo stato
function sharedConnectionLost(){if(sharedSentRev>sharedAckRev){sharedFull=true;sharedDirty=true;sharedSentRev=sharedAckRev}}
function sharedReallyDirty(){if(!sharedDirty)return false;if(sharedFull||sharedSentRev>sharedAckRev||!sharedDiff(false).empty)return true;sharedDirty=false;sharedTouched={layout:false,projects:false,data:new Set()};return false}
function scheduleLocalCache(parts){
  if(!parts)localTouched=null;
  else if(localTouched){if(parts.layout)localTouched.layout=true;if(parts.projects)localTouched.projects=true;for(const id of parts.data||[])localTouched.data.add(id)}
  clearTimeout(localCacheTimer);localCacheTimer=setTimeout(()=>{const t=localTouched;localTouched={layout:false,projects:false,data:new Set()};
    try{t?cacheSharedPartsLocally(t):cacheSharedLocally()}catch(e){console.info('Plancia: copia locale non aggiornata',e.message)}},LOCAL_CACHE_DELAY);
}
function cacheSharedPartsLocally(t){
  const PK='plancia.project.',data=sharedState.projectData||{};
  if(t.layout)localStorage.setItem(KEY,JSON.stringify(sharedState.layout));
  if(t.projects)localStorage.setItem('plancia.projects.v1',JSON.stringify(sharedState.projects||[]));
  for(const id of t.data){if(id in data){try{localStorage.setItem(PK+id,JSON.stringify(data[id]))}catch{localStorage.removeItem(PK+id)}}else localStorage.removeItem(PK+id)}
}
function saveStatus(text,ok=false){
  const button=$('#saveStatus');
  if(!button)return;
  button.classList.toggle('on',ok);$('#saveStatusTxt').textContent=ok?'Auto ✓':text;button.title='Salvataggio automatico del layout su OPS: '+text;
}
function localGet(key){try{return JSON.parse(localStorage.getItem(key))}catch{return null}}
function importLocalProjects(){
  const projects=localGet('plancia.projects.v1');
  if(Array.isArray(projects))sharedState.projects=projects;
  sharedState.projectData={};
  for(const project of sharedState.projects){
    if(!project||typeof project.id!=='string')continue;
    const snapshot=localGet(`plancia.project.${project.id}`);
    if(snapshot)sharedState.projectData[project.id]=snapshot;
  }
}
function sharedStateChanged(){
  sharedDirty=true;clientRevision++;scheduleLocalCache({layout:sharedTouched.layout,projects:sharedTouched.projects,data:[...sharedTouched.data]});
  saveStatus(ws&&ws.readyState===1?'Salvataggio layout…':'Layout in attesa del server');
  clearTimeout(sharedSaveTimer);
  sharedSaveTimer=setTimeout(sendSharedState,SHARED_DEBOUNCE);
}
// manda le parti cambiate; full = tutto lo stato (bridge appena ricollegato con modifiche offline)
function sendSharedState(full){
  if(!sharedDirty)return;
  clearTimeout(sharedSaveTimer);
  if(!ws||ws.readyState!==1){saveStatus('Offline · layout in copia locale');return}
  if(full===true||sharedFull||!serverHasLayout){
    sharedFull=false;
    ws.send(JSON.stringify({type:'shared_state',state:sharedState,clientRevision}));
    sharedSentRev=clientRevision;rebuildSharedBase();saveStatus('Salvataggio layout…');return;
  }
  const d=sharedDiff(false);
  sharedTouched={layout:false,projects:false,data:new Set()};
  if(d.empty){sharedDirty=false;saveStatus('Layout salvato · OPS',true);return}
  for(const[k,v]of d.base)if(v===undefined)sharedBase.delete(k);else sharedBase.set(k,v);
  ws.send(JSON.stringify({type:'shared_patch',patch:d.patch,clientRevision}));
  sharedSentRev=clientRevision;
  saveStatus('Salvataggio layout…');
}
// Copia nel browser dello stato del server (serve solo offline). Il browser tiene ~5 MB e lo
// stato puo' essere piu' grande (16/11: due progetti con scene ILDA da 1,7 MB l'uno, 7,7 MB in
// tutto): prima il layout aperto e l'elenco, poi i progetti dal piu' leggero, quelli che non ci
// stanno restano solo sul server, senza errore. Errore solo se non entra nemmeno il layout.
function cacheSharedLocally(){
  const PK='plancia.project.',data=sharedState.projectData||{};
  const projectKeys=()=>Object.keys(localStorage).filter(k=>k.startsWith(PK));
  const listed=new Set((sharedState.projects||[]).map(p=>p?.id));
  for(const k of projectKeys())if(!listed.has(k.slice(PK.length)))localStorage.removeItem(k);
  const head=()=>{localStorage.setItem(KEY,JSON.stringify(sharedState.layout));localStorage.setItem('plancia.projects.v1',JSON.stringify(sharedState.projects||[]))};
  try{head()}catch{for(const k of projectKeys())localStorage.removeItem(k);head()}
  let left=0;
  for(const [id,s] of Object.entries(data).map(([id,p])=>[id,JSON.stringify(p)]).sort((a,b)=>a[1].length-b[1].length)){
    try{localStorage.setItem(PK+id,s)}catch{localStorage.removeItem(PK+id);left++}
  }
  if(left)console.info(`Plancia: ${left} progetti solo sul server (copia nel browser piena)`);
}
function acceptSharedState(state,revision){
  if(!state||!state.layout)return false;
  const partial=!!state.partial;delete state.partial;
  sharedState=state;   // appena letto dal messaggio: nessun altro lo tiene, niente copia
  if(partial){projDataComplete=false;setTimeout(loadProjectData,500)}
  if(laserLazyFrom(state)){laserJob=null;setTimeout(loadLaserScenes,300)}
  else if('laserScenes' in state.layout)laserComplete=true;   // stato intero dal websocket
  sharedRevision=revision;serverHasLayout=true;sharedDirty=false;
  clearTimeout(sharedSaveTimer);
  rebuildSharedBase();scheduleLocalCache(null);
  L=sharedState.layout;pi=Math.min(pi,L.pages.length-1);selId=null;
  render();initShow();
  if($('#pList'))renderProjList();
  saveStatus('Layout salvato · OPS',true);
  return true;
}
const store={
  get(key){
    if(serverHasLayout){
      if(key===KEY)return sharedState.layout;
      if(key==='plancia.projects.v1')return sharedState.projects;
      if(key.startsWith('plancia.project.'))return sharedState.projectData[key.slice('plancia.project.'.length)]??null;
    }
    return localGet(key);
  },
  set(key,value){
    const projectKey='plancia.project.';
    if(key===KEY){
      if(!serverHasLayout)importLocalProjects();
      sharedState.layout=value;sharedTouched.layout=true;
    }else if(key==='plancia.projects.v1'){
      if(!serverHasLayout)importLocalProjects();
      sharedState.projects=value;sharedTouched.projects=true;
      const projectIds=new Set(value.map(project=>project?.id).filter(id=>typeof id==='string'));
      for(const id of Object.keys(sharedState.projectData))if(!projectIds.has(id)){delete sharedState.projectData[id];sharedTouched.data.add(id)}
    }else if(key.startsWith(projectKey)){
      if(!serverHasLayout)importLocalProjects();
      const id=key.slice(projectKey.length);sharedState.projectData[id]=value;sharedTouched.data.add(id);
    }else{try{localStorage.setItem(key,JSON.stringify(value))}catch{}return}
    if(!applyingSharedState)sharedStateChanged();
  }
};
// patch dal bridge (modifica di un altro tablet): applicata parte per parte
function applySharedPatch(patch,revision){
  if(!patch||!sharedState.layout)return false;
  const st=sharedState;let layout=false;
  if(patch.layout){layout=true;for(const k of patch.layout.del||[]){delete st.layout[k];sharedBase.delete('L:'+k)}
    for(const[k,v]of Object.entries(patch.layout.set||{})){st.layout[k]=v;sharedBase.set('L:'+k,partStr(v))}}
  if(patch.projects){st.projects=patch.projects;sharedBase.set('projects',partStr(patch.projects))}
  if(patch.projectData){for(const id of patch.projectData.del||[]){delete st.projectData[id];sharedBase.delete('P:'+id)}
    for(const[id,v]of Object.entries(patch.projectData.set||{})){st.projectData[id]=v;sharedBase.set('P:'+id,partStr(v))}}
  sharedRevision=revision;scheduleLocalCache({layout:!!patch.layout,projects:!!patch.projects,data:[...(patch.projectData?.del||[]),...Object.keys(patch.projectData?.set||{})]});
  if(layout){L=st.layout;pi=Math.min(pi,L.pages.length-1);if(selId&&!L.pages.some(p=>p.widgets.some(w=>w.id===selId)))selId=null;render();initShow()}
  if((patch.projects||patch.projectData)&&$('#pList'))renderProjList();
  return true;
}
const hsv2rgb=(h,s,v=1)=>{const f=n=>{const k=(n+h*6)%6;return v-v*s*Math.max(0,Math.min(k,4-k,1))};return[f(5),f(3),f(1)]};
const rgb2hsv=(r,g,b)=>{const mx=Math.max(r,g,b),mn=Math.min(r,g,b),d=mx-mn;let h=0;if(d){if(mx===r)h=((g-b)/d)%6;else if(mx===g)h=(b-r)/d+2;else h=(r-g)/d+4;h/=6;if(h<0)h+=1}return[h,mx?d/mx:0,mx]};
const hex=c=>'#'+c.map(v=>Math.round(clamp(v)*255).toString(16).padStart(2,'0')).join('');
const rgba=(c,a=1,k=1)=>`rgba(${Math.min(255,c[0]*k*255)|0},${Math.min(255,c[1]*k*255)|0},${Math.min(255,c[2]*k*255)|0},${clamp(a)})`;
const hash=(a,b)=>{const x=Math.sin(a*127.1+b*311.7)*43758.5453;return x-Math.floor(x)};
const now=()=>performance.now();
