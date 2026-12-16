/* ---------- GDTF e MVR (via bridge, gdtf-mvr.js) ---------- */
// GDTF: dall'editor modelli, un .gdtf del produttore -> un modello per modo DMX.
// MVR:  dagli Strumenti del palco, il rig di Vectorworks / grandMA3 / Capture
//       (luci con patch e posizione) entra nella Pianta; e il nostro rig esce
//       come .mvr. I .gdtf letti restano nella libreria del bridge (data/gdtf-lib).
// Coordinate MVR: metri, z in alto, y verso il fondo del palco. In Plancia
// y=0 e' il fondo e cresce verso il pubblico: y = profondita' palco - Y.
function pickFile(accept){
  return new Promise(res=>{const inp=document.createElement('input');inp.type='file';inp.accept=accept;
    inp.onchange=()=>res(inp.files?.[0]||null);inp.click()});
}
async function postFile(url,file){
  const r=await fetch(url,{method:'POST',headers:{'content-type':'application/octet-stream'},body:file});
  let out;try{out=await r.json()}catch{throw new Error(`risposta non valida dal bridge (${r.status})`)}
  if(!out.ok)throw new Error(out.error||r.status);
  return out;
}
// modello -> file e modo GDTF, per riesportare in MVR il riferimento giusto
function rememberGdtfRefs(models){
  const refs={...(L.gdtfRefs||{})};
  for(const m of models||[])if(m.gdtf)refs[m.model]={file:m.gdtf,mode:m.gdtfMode||''};
  L.gdtfRefs=refs;
}

// ---- GDTF -> modelli ----
async function importGdtfModels(back){
  const f=await pickFile('.gdtf');if(!f)return;
  let out;try{out=await postFile(`/api/gdtf?name=${encodeURIComponent(f.name)}`,f)}
  catch(e){showError('GDTF: '+e.message);return}
  rememberGdtfRefs(out.models);save();
  showModelCandidates(out.models,{title:`Da GDTF · ${out.name}`,from:'da GDTF',back,
    hint:`${out.models.length>1?'Un modello per ogni modo DMX: scegli quello impostato sulla luce vera. ':''}"Prepara modello" apre l'editor già compilato (ruoli dei canali, ruota colori e gobo, range pan/tilt): controlla e premi "Crea su DMX Master". Il .gdtf resta nella libreria del bridge per gli MVR.`});
}

// ---- MVR -> Pianta ----
const MVR_TYPE=[[/haze|hazer|fog|smoke|nebbia/i,'haze'],[/laser/i,'laser'],[/blind|molefay|audience/i,'blinder'],
  [/bar|batten|strip|pixel|linear/i,'bar'],[/spot|beam|wash|profile|moving|head|robin|mac\b|sharpy|pointe|bmfl|ispot|iwash/i,'mh']];
function mvrFixtureType(f,model){
  if(model){if(model.kind==='heads')return'mh';if(model.kind==='chase')return /bar|batten|strip|pixel|linear/i.test(model.model)?'bar':'par';
    return /haze|fog|smoke/i.test(model.model)?'haze':'blinder'}
  const s=`${f.gdtf} ${f.name}`;for(const[re,t]of MVR_TYPE)if(re.test(s))return t;
  return'par';
}
// posizioni MVR -> Plancia; ricentra se il rig e' lontano dal palco (origine in un angolo della sala)
function mvrPlace(list,center){
  const st=L.stage||STAGE_DEFAULT,D=st.depth||8;
  let pts=list.map(f=>({x:f.x,y:D-f.y,z:f.z}));
  if(center&&pts.length){
    const xs=pts.map(p=>p.x),ys=pts.map(p=>p.y),cx=(Math.min(...xs)+Math.max(...xs))/2,cy=(Math.min(...ys)+Math.max(...ys))/2;
    pts=pts.map(p=>({...p,x:p.x-cx,y:p.y-cy+D/2}));
  }
  return pts.map(p=>({x:+p.x.toFixed(2),y:+p.y.toFixed(2),z:+Math.max(0,p.z).toFixed(2)}));
}
const mvrFar=list=>{const st=L.stage||STAGE_DEFAULT,D=st.depth||8,W=st.width||12;
  return list.some(f=>Math.abs(f.x)>W/2+15||D-f.y<-15||D-f.y>D+25)};
async function importMvr(){
  const f=await pickFile('.mvr');if(!f)return;
  showInfo(`Leggo ${f.name}…`);
  let out;try{out=await postFile(`/api/mvr?name=${encodeURIComponent(f.name)}`,f)}
  catch(e){showError('MVR: '+e.message);return}
  if(!out.fixtures.length){showError(`MVR: nessuna luce in ${f.name}${Object.keys(out.other||{}).length?' (solo '+Object.entries(out.other).map(([k,n])=>n+' '+k).join(', ')+')':''}.`);return}
  showMvrPreview(out,f.name);
}
function showMvrPreview(out,file){
  const s=$('#scrim');s.hidden=false;
  const models={};for(const g of Object.values(out.gdtf))for(const m of g.models||[])models[m.model]=m;
  const specs=Object.entries(out.gdtf),unis=[...new Set(out.fixtures.map(f=>f.universe).filter(Boolean))].sort((a,b)=>a-b);
  const noPatch=out.fixtures.filter(f=>!f.universe).length,far=mvrFar(out.fixtures);
  const state=g=>g.models?`<b>ok</b> (${g.from==='mvr'?'nel file':'libreria'})`:g.missing?'<b>manca il .gdtf</b>: tipo dedotto dal nome, modello da scegliere':`<b>errore</b>: ${esc(g.error)}`;
  const count=spec=>out.fixtures.filter(f=>f.gdtf===spec).length;
  s.innerHTML=`<div class="sheet" role="dialog" aria-label="Importa MVR">
    <div class="top"><h3>Importa MVR · ${esc(file)}</h3><button class="btn ghost" id="mvClose">Chiudi</button></div>
    <p class="hint">${out.fixtures.length} luci${unis.length?` · universi ${unis.join(', ')}`:''}${noPatch?` · ${noPatch} senza indirizzo (ne prendono uno libero)`:''}${Object.keys(out.other||{}).length?` · ignorati: ${Object.entries(out.other).map(([k,n])=>n+' '+k).join(', ')}`:''}</p>
    <div class="md-list">${specs.map(([spec,g])=>`<div class="md-row"><b>${esc(spec)}</b><span class="hint">${count(spec)} luci · ${state(g)}${g.models?' · '+g.models.map(m=>esc(m.gdtfMode||m.model)).join(', '):''}</span></div>`).join('')}</div>
    <label class="chk"><input type="checkbox" id="mvCenter"${far?' checked':''}> Ricentra il rig sul palco${far?' (le posizioni nel file sono lontane dal palco)':''}</label>
    <p class="hint">Le luci entrano nella Pianta con nome, patch, posizione e altezza; i modelli dai .gdtf vanno nel progetto. Poi "⇪ TD" manda a DMX Master modelli mancanti e patch (gli indirizzi occupati vengono rifiutati, non sovrascritti).</p>
    <div class="row"><button class="btn" id="mvAdd">＋ Aggiungi alla Pianta</button><button class="btn ghost danger" id="mvReplace" title="Toglie le luci DMX della Pianta (LED wall, schermi e casse restano) e mette quelle dell'MVR">Sostituisci le luci DMX</button></div>
  </div>`;
  const apply=async replace=>{
    if(replace&&!await uiConfirm(`Togliere le ${(L.fixtures||[]).filter(x=>FIX_TYPES[x.type]?.ch).length} luci DMX della Pianta e mettere le ${out.fixtures.length} dell'MVR? DMX Master non cambia finché non premi "⇪ TD".`,{ok:'Sostituisci'}))return;
    const n=applyMvr(out,{replace,center:s.querySelector('#mvCenter').checked,models});
    closeSheet();render();
    showInfo(`${n} luci dall'MVR nella Pianta. Controlla e premi "⇪ TD" per mandarle a DMX Master.`);
  };
  s.querySelector('#mvClose').onclick=closeSheet;
  s.querySelector('#mvAdd').onclick=()=>apply(false);
  s.querySelector('#mvReplace').onclick=()=>apply(true);
}
function applyMvr(out,{replace=false,center=false,models={}}={}){
  if(replace)L.fixtures=(L.fixtures||[]).filter(f=>!FIX_TYPES[f.type]?.ch);
  const used=new Set();
  for(const f of out.fixtures){const m=f.model&&models[f.model];if(m&&!used.has(m.model)){used.add(m.model);rememberModel(m)}}
  rememberGdtfRefs([...used].map(n=>models[n]));
  const names=new Set((L.fixtures||[]).map(f=>f.name)),pos=mvrPlace(out.fixtures,center),added=[];
  out.fixtures.forEach((src,i)=>{
    const model=src.model&&models[src.model],type=mvrFixtureType(src,model);
    const name=(src.name||'').trim()||`${type.toUpperCase()}${i+1}`;
    const f=mkFix(type,names.has(name)?nextFixtureName(name,names):name,pos[i].x,pos[i].y,src.universe||1,src.address||1);
    names.add(f.name);f.z=pos[i].z;
    if(model)f.model=model.model;
    if(src.gdtf){f.gdtf=/\.gdtf$/i.test(src.gdtf)?src.gdtf:src.gdtf+'.gdtf';f.gdtfMode=src.mode||''}
    if(src.uuid)f.mvrUuid=src.uuid;
    if(src.fixtureId)f.mvrId=src.fixtureId;
    if(!src.universe)f.address=freeAddressFor(f,added);
    added.push(f);
  });
  L.fixtures=[...(L.fixtures||[]),...added];
  save();
  return added.length;
}

// ---- Pianta -> MVR ----
function mvrExportFixtures(){
  const D=(L.stage||STAGE_DEFAULT).depth||8,refs=L.gdtfRefs||{};
  return(L.fixtures||[]).filter(f=>FIX_TYPES[f.type]?.ch&&f.enabled!==false).map(f=>{
    const model=f.model||typeDefaultModel(f.type)||'',ref=refs[model];
    return{id:f.mvrUuid||f.id,name:f.name,x:+f.x||0,y:+(D-(+f.y||0)).toFixed(3),z:+f.z||0,rot:f.rot||0,universe:+f.universe||0,address:+f.address||0,
      model,gdtf:f.gdtf||ref?.file||'',gdtfMode:f.gdtfMode||ref?.mode||'',fixtureId:f.mvrId||undefined};
  });
}
async function exportMvr(){
  const fixtures=mvrExportFixtures();
  if(!fixtures.length){showError('Nessuna luce DMX nella Pianta da esportare.');return}
  const name=(L._projectName||'gaia').trim()||'gaia';
  try{
    const r=await fetch('/api/mvr/export',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({name,fixtures})});
    if(!r.ok){let e='';try{e=(await r.json()).error}catch{}throw new Error(e||r.status)}
    const blob=await r.blob(),a=document.createElement('a');
    a.href=URL.createObjectURL(blob);a.download=name.replace(/[^\w.-]+/g,'_')+'.mvr';document.body.appendChild(a);a.click();a.remove();
    setTimeout(()=>URL.revokeObjectURL(a.href),5000);
    const emb=+r.headers.get('x-gdtf-embedded')||0,noRef=fixtures.filter(f=>!f.gdtf).length;
    showInfo(`MVR esportato: ${fixtures.length} luci, ${emb} .gdtf inclusi${noRef?` · ${noRef} luci senza GDTF (citate col nome del modello: nel programma di destinazione va scelto il tipo)`:''}.`);
  }catch(e){showError('MVR: '+e.message)}
}
