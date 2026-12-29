/* ---------- Prepara tutto lo show: un comando solo (fase 4 del brief Gaia show autonomo) ---------- */
// Dalla descrizione: scaletta, brani, luci, laser, PatchDeck, video della Regia e battute di Gaia, in fila,
// coi passi di 65-timeline-ai.js. Alla fine c'e' un PIANO da guardare: niente va sulla timeline, a DMX Master
// o ai motori finche' una persona non preme Applica.
// Un reparto che non riesce si riprova una volta e non ferma gli altri. Scaletta e brani invece sono la base:
// senza quelli ci si ferma, perche' le sezioni degli altri reparti vengono da li'.
const PREP_ORDINE=['outline','audio','lights','laser','patchdeck','video','gaia'];
const PREP_NOMI={outline:'Scaletta',audio:'Brani e sezioni',lights:'Luci',laser:'Laser',patchdeck:'PatchDeck',video:'Video (Regia)',gaia:'Gaia'};
// scelti = {reparto:bool}; manca = {reparto:'perche' non si puo''} -> passi in ordine
function prepPassi(scelti,manca={}){
  return PREP_ORDINE.filter(k=>k==='outline'||scelti?.[k]).map(id=>manca[id]?{id,stato:'saltato',nota:manca[id]}:{id,stato:'attesa'});
}
// lo stato vero viene dal piano: un reparto rifatto o cancellato a mano (↻ Altri brani li cancella) conta
function prepRiallinea(passi,piano){
  return(passi||[]).map(s=>{
    const c=s.id==='outline'?!!piano?.outline:!!piano?.fill?.[s.id];
    if(c)return s.stato==='fatto'?s:{id:s.id,stato:'fatto'};
    return s.stato==='fatto'||s.stato==='corso'?{id:s.id,stato:'attesa'}:s;
  });
}
const prepDaFare=passi=>(passi||[]).filter(s=>s.stato==='attesa'||s.stato==='errore');
// esegui(id) fa un passo o lancia un errore; dopo() a ogni cambio; ferma() vero = ci si ferma dopo il passo
// in corso, che resta buono. Ritorna 'fatto' | 'parziale' | 'errore' | 'fermato'
async function prepCorri(passi,esegui,{dopo=()=>{},ferma=()=>false,ora=Date.now}={}){
  for(const s of passi){
    if(s.stato!=='attesa'&&s.stato!=='errore')continue;
    if(ferma())return'fermato';
    s.stato='corso';delete s.nota;s.da=ora();dopo();let err=null;
    // i brani li sceglie il codice: riprovare darebbe lo stesso risultato
    for(let n=0;n<(s.id==='audio'?1:2);n++){
      try{await esegui(s.id);err=null;break}catch(e){err=e;if(prepSenzaOllama(e)||ferma())break}
    }
    s.secondi=Math.round((ora()-s.da)/1000);delete s.da;s.stato=err?'errore':'fatto';if(err)s.nota=String(err.message||err);dopo();
    if(err&&(s.id==='outline'||s.id==='audio'||prepSenzaOllama(err)))return'errore';
  }
  return passi.some(s=>s.stato==='errore')?'parziale':'fatto';
}
const prepSenzaOllama=e=>/raggiungibile|ECONNREFUSED/i.test(e?.message||'');
// il controllo della timeline guarda il piano come se fosse gia' applicato: tracce fatte dal piano, le altre
// quelle di adesso. base = dati di auditTimeline (timelineAuditData), x = expandTimelinePlan
function prepDatiAudit(base,x,fill,cueLuci){
  return{...base,duration:x.duration,bpm:x.bpm||base.bpm,...(fill.lights?{cues:cueLuci,chaseCues:x.chaseCues,fxCues:x.fxCues,motionCues:x.motionCues}:{}),
    ...(fill.laser?{laserCues:x.laserCues}:{}),...(fill.patchdeck?{videoCues:x.videoCues}:{})};
}
if(typeof module==='object'&&module.exports)module.exports={PREP_ORDINE,prepPassi,prepRiallinea,prepDaFare,prepCorri,prepDatiAudit,prepSenzaOllama};
// ---- UI (solo nel browser)
const PREP={corre:false,ferma:false,passi:null,piano:null,tick:null};
// cosa oggi non si puo' preparare, e perche'
function prepManca(lib){
  const m={};
  if(!lib.scenes.length)m.lights='DMX Master non pubblica scene: collega Gaia, poi riprova.';
  if(!lib.laser.length)m.laser='Nessuna scena laser nel progetto.';
  if(!lib.patches.length)m.patchdeck='PatchDeck non collegato: nessuna patch.';
  if(!L._projectId)m.video='Il montaggio della Regia è del progetto: apri o salva prima un progetto.';
  return m;
}
// il piano resta nel browser: ricaricare la pagina non butta via i minuti di Ollama
const PREP_CHIAVE='tl.piano';
function tlPianoSalva(){try{if(lastTlPlan)localStorage.setItem(PREP_CHIAVE,JSON.stringify(lastTlPlan))}catch{}}
// il piano e' di un progetto solo: con un altro aperto non si vede e non si applica
function tlPianoCarica(){
  const mio=p=>p&&p.outline&&(p.progetto||'')===(L._projectId||'');if(mio(lastTlPlan))return;
  lastTlPlan=null;try{const p=JSON.parse(localStorage.getItem(PREP_CHIAVE)||'null');if(mio(p))lastTlPlan={...p,fill:p.fill||{},meta:p.meta||{},corrections:p.corrections||{}}}catch{}
}
const prepPassiOra=()=>PREP.corre?PREP.passi:prepRiallinea(lastTlPlan?.passi,lastTlPlan);
function prepElenco(){
  const l=prepPassiOra();if(!l.length)return'';
  const segno={attesa:'○',corso:'◌',fatto:'✓',errore:'✕',saltato:'–'};
  return`<ol class="prep-list">${l.map(s=>`<li class="${s.stato}"><b>${segno[s.stato]}</b> ${esc(PREP_NOMI[s.id])}${s.stato==='corso'?` <span class="hint">${Math.round((Date.now()-s.da)/1000)} s</span>`:''}${s.nota?` <span class="hint${s.stato==='errore'||s.stato==='saltato'?' warn':''}">${esc(s.nota)}</span>`:''}</li>`).join('')}</ol>`;
}
// la finestra puo' essere chiusa mentre lavora: si aggiorna solo se e' quella aperta
const prepAperta=()=>!$('#scrim').hidden&&!!$('#taPrep');
function prepMostra(){if(!prepAperta())return;$('#taPrep').innerHTML=prepElenco();const f=$('#taFerma');if(f){f.disabled=PREP.ferma;f.textContent=PREP.ferma?'Mi fermo alla fine di questo passo…':'■ Ferma'}}
// d = {prompt,duration,bpm,model,depts}; riprendi = tiene il piano e fa solo quello che manca
async function prepAvvia(w,d,{riprendi=false}={}){
  if(PREP.corre)return;
  const progetto=L._projectId||'',lib=timelineLibrary(),manca=prepManca(lib);
  let p=riprendi?lastTlPlan:{prompt:d.prompt,duration:d.duration,bpm:d.bpm,outline:null,fill:{},depts:d.depts,meta:{},corrections:{},progetto};
  // chi era saltato si riprova se adesso si puo'
  PREP.passi=riprendi?prepRiallinea(p.passi,p).map(s=>s.stato==='saltato'&&!manca[s.id]?{id:s.id,stato:'attesa'}:s.stato!=='fatto'&&manca[s.id]?{id:s.id,stato:'saltato',nota:manca[s.id]}:s):prepPassi(d.depts,manca);
  PREP.corre=true;PREP.ferma=false;PREP.piano=p;PREP.tick=setInterval(prepMostra,1000);
  const conGaia=PREP.passi.some(s=>s.id==='gaia'&&s.stato!=='saltato');let esito='errore';
  if(prepAperta())openTimelineAI(w);
  const vivo=()=>{if((L._projectId||'')!==progetto)throw new Error('hai aperto un altro progetto: preparazione fermata')};
  try{
    esito=await prepCorri(PREP.passi,async k=>{vivo();
      if(k==='outline')await tlFaiScaletta(p,{bpm:d.bpm,model:d.model});
      else if(k==='audio')await tlFaiMusica(p,{bpm:d.bpm});
      else await tlFaiReparto(p,k,{model:d.model,lib,conGaia});
      vivo();
    },{ferma:()=>PREP.ferma||(L._projectId||'')!==progetto,dopo:()=>{
      // il piano di prima resta finche' la scaletta nuova non c'e'
      if(p.outline&&(L._projectId||'')===progetto){p.passi=PREP.passi.map(({da,...s})=>s);lastTlPlan=p;tlPianoSalva()}prepMostra()}});
  }finally{clearInterval(PREP.tick);PREP.corre=false}
  const err=PREP.passi.filter(s=>s.stato==='errore');
  if(prepAperta())openTimelineAI(w);
  if(esito==='fatto')showInfo('Show preparato: guarda il piano in "Timeline da descrizione". Niente è ancora sulla timeline.');
  else if(esito==='fermato')showInfo('Preparazione fermata: quello che è fatto resta, "Riprendi" fa il resto.');
  else showError(`Preparazione: ${err.map(s=>`${PREP_NOMI[s.id]}: ${s.nota}`).join(' · ')||'non finita'}`);
}
// problemi che il piano avrebbe una volta applicato
function prepControllo(w,p,x){
  const luci=p.fill.lights?parseCues({cues:serializeCues(x.cues)}):null;
  return auditTimeline(prepDatiAudit(timelineAuditData(w),x,p.fill,luci)).filter(y=>y.level!=='info');
}
