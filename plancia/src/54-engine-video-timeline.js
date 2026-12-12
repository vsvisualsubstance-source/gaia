/* ---------- traccia VIDEO MOTORE della timeline dello show (la esegue il motore video: video-engine) ---------- */
// L.engineVideoTimeline = {active, cues:[{time, label, fade, until?, src, in?, loop?}]}
// Il bridge (engine-video-timeline.js) trasforma le cue in clip a tempo e le manda al motore video, che le
// esegue da solo seguendo l'orologio dello show, anche senza pagine aperte. Una cue fa partire una sorgente
// (file della cartella video, generatore, NDI, webcam) con una dissolvenza incrociata su quella prima;
// "Stop" sfuma a nero. Si disegna sopra il mix della Regia.
// Dichiarazioni function: il primo render avviene prima che i moduli siano valutati.
function evDoc(){return L.engineVideoTimeline&&Array.isArray(L.engineVideoTimeline.cues)?L.engineVideoTimeline:{active:false,cues:[]}}
const EV_GENS=[['plasma','Plasma'],['tunnel','Tunnel'],['gradient','Gradiente'],['bars','Barre'],['grid','Griglia'],['particles','Particelle'],['noise','Rumore'],['strobe','Strobo'],['testcard','Test card'],['solid','Colore'],['black','Nero (copre)']];
const EVL={files:null,roots:[],loading:null};
function evLoadFiles(){
  if(EVL.loading)return EVL.loading;
  EVL.loading=fetch('/api/video/library',{cache:'no-store'}).then(r=>r.json()).then(j=>{EVL.files=(j.files||[]).filter(f=>/^(video|image)/.test(f.type||'')).map(f=>f.rel);EVL.roots=j.roots||[]})
    .catch(()=>{EVL.files=[]}).finally(()=>{EVL.loading=null});
  return EVL.loading;
}
function evSrcText(src){
  if(!src)return'— scegli la sorgente —';if(src==='stop')return'■ Stop';
  if(src.startsWith('m:'))return src.slice(2).split('/').pop();
  if(src.startsWith('ndi:'))return'NDI '+src.slice(4);
  if(src.startsWith('cam:'))return'Webcam '+(src.slice(4)||'');
  const g=EV_GENS.find(x=>x[0]===src);return g?g[1]:src;
}
function evLaneHtml(w,D){
  const cues=[...evDoc().cues].sort((a,b)=>a.time-b.time);
  const blocks=cues.map((c,i)=>{const nx=cues[i+1]?.time??D,u=+c.until,e=Number.isFinite(u)&&u>c.time&&u<nx?u:(c.src==='stop'?Math.min(nx,c.time+Math.max(.5,+c.fade||0)):nx);
    // 3/12: un fotogramma della clip come sfondo (come le scene delle luci); generatori e dal vivo no
    const th=String(c.src||'').startsWith('m:')||EV_GENS.some(g=>g[0]===c.src)?`/api/video/thumb?src=${encodeURIComponent(c.src)}`:'';
    return`<div class="tl-blk tl-vblk${th?' tl-th':''}" data-ci="${evDoc().cues.indexOf(c)}" style="left:${c.time/D*100}%;width:${Math.max(.4,(e-c.time)/D*100)}%;--ic:${c.src==='stop'?'#5d6573':'#b98cff'}${th?`;--th:url('${th}')`:''}"><span>${esc(c.label||evSrcText(c.src))}</span><em>${esc(c.label?evSrcText(c.src):(c.fade?`dissolvenza ${c.fade} s`:''))}</em></div>`}).join('');
  // 12/12/2026: sola lettura. Il video si monta nella Regia (corsie REGIA, CONVERTI porta qui le cue
  // di questa traccia); resta l'interruttore LIVE / TIMELINE per i progetti che la usano ancora
  return`<div class="tl-trk"><div class="tl-vhead"><span class="k">VIDEO MOTORE</span>
    <button class="tl-live tl-evlive" data-act="evlive"${w.readonly?' disabled':''} title="VIDEO MOTORE · TIMELINE: il motore video mostra i clip di questa traccia seguendo l'orologio dello show, sopra il mix della Regia. LIVE: la traccia non si vede">—</button>
    </div>
    <div class="tl-vlane tl-evlane" title="Traccia vecchia, sola lettura: il video ora si monta nella Regia. CONVERTI (corsia REGIA) ne fa il montaggio; poi mettila in LIVE"><div class="tl-cues">${blocks}</div><span class="tl-vst tl-evst"></span><div class="tl-ph tl-evph"></div></div></div>`;
}
function paintEngineVideoLane(el,w,D,t){
  const b=el.querySelector('.tl-evlive');if(!b)return;
  const on=!!evDoc().active,txt=on?'TIMELINE':'LIVE';
  if(b.textContent!==txt){b.textContent=txt;b.classList.toggle('is-tl',on);b.classList.toggle('is-live',!on)}
  const st=G.evTlSt,msg=!st?'bridge: nessuno stato':!st.engine?'motore video non collegato':!on?'non si vede (LIVE)':
    st.on&&st.on.length?st.on.map(x=>`${x.label||evSrcText(x.src)}${/^(pronto|dal vivo)$/.test(x.status)?'':' · '+x.status}`).join(' + '):'nessun clip adesso';
  const s=el.querySelector('.tl-evst');if(s&&s.textContent!==msg)s.textContent=msg;
  const ph=el.querySelector('.tl-evph');if(ph&&D>0)ph.style.left=Math.max(0,Math.min(1,t/D))*100+'%';
}
async function toggleEngineVideoActive(){
  const doc=evDoc(),on=!!doc.active;
  if(!on&&!await uiConfirm('Il motore video mostra i clip della traccia VIDEO MOTORE?\nSeguono l\'orologio dello show e si disegnano sopra il mix della Regia, sulle uscite del motore.',{ok:'TIMELINE'}))return;
  L.engineVideoTimeline={...doc,active:!on};save();refreshShowTimelines();
  showInfo(on?'VIDEO MOTORE LIVE: la traccia non si vede.':'VIDEO MOTORE TIMELINE: il motore video segue la traccia.');
}
// sorgente di una cue: file della cartella video, generatore, NDI o webcam trovati dal motore, stop.
// Scelta dentro la pagina (tendine native non affidabili su tablet e kiosk). Promise<src|null>
function evPickSource(cur){
  return new Promise(resolve=>{
    const MAX=80,st=G.evTlSt||{},so=st.sources||{};
    const box=document.createElement('div');box.className='ui-confirm';box.setAttribute('role','dialog');
    box.innerHTML=`<div class="ui-confirm-card ac-pick-card"><p>Sorgente del video</p><div class="row"><button class="btn sm primary" data-mode="lib">Libreria</button><button class="btn sm" data-mode="browse">Sfoglia dischi…</button></div><input class="ac-find" placeholder="scrivi per cercare un file" autocomplete="off"><div class="ac-list"></div><div class="row"><button class="btn ghost" data-x>Annulla</button></div></div>`;
    /* 3/12: sfoglia dischi e cartelle della macchina della Plancia (anche dischi esterni): un video
       va nella cue col suo percorso (il motore lo apre cosi'), una cartella si puo' aggiungere alla
       libreria video (le stesse cartelle in piu' di Regia nativa e Regia web) */
    let mode='lib',bro=null;
    const browse=p=>fetch('/api/fs/browse?path='+encodeURIComponent(p||''),{cache:'no-store'}).then(r=>r.json()).then(j=>{bro=j;paint()}).catch(e=>{bro={ok:false,error:e.message,path:p};paint()});
    const paintBrowse=()=>{const j=bro;if(!j){list.innerHTML='<p class="hint">Leggo i dischi…</p>';return}
      const inLib=j.path&&(EVL.roots||[]).some(r=>j.path.toLowerCase().startsWith(r.path.replace(/\\/g,'/').toLowerCase()));
      list.innerHTML=`<div class="row"><button class="btn sm" data-dir="${esc(j.parent||'')}"${j.parent==null?' disabled':''}>↑ Su</button><button class="btn sm" data-dir="">Dischi</button><b>${esc(j.path||'Dischi')}</b></div>`
        +(j.ok?'':`<p class="hint">${esc(j.error||'errore')}</p>`)
        +(j.path&&!inLib?`<button class="btn sm" data-broot="${esc(j.path)}">Aggiungi questa cartella alla libreria video</button>`:'')
        +(j.dirs||[]).map(d=>`<button class="btn" data-dir="${esc(d.path)}">› ${esc(d.name)}</button>`).join('')
        +(j.files||[]).slice(0,300).map(f=>btn('m:'+f.path,f.name)).join('')
        +(j.path&&!(j.files||[]).length&&!(j.dirs||[]).length?'<p class="hint">Cartella vuota.</p>':'')};
    const list=box.querySelector('.ac-list'),find=box.querySelector('.ac-find');
    const btn=(v,t)=>`<button class="btn${v===cur?' primary':''}" data-v="${esc(v)}">${esc(t)}</button>`;
    const paint=()=>{find.hidden=mode!=='lib';box.querySelectorAll('[data-mode]').forEach(b=>b.classList.toggle('primary',b.dataset.mode===mode));if(mode==='browse'){paintBrowse();return}
      const words=(find.value||'').toLowerCase().split(/\s+/).filter(Boolean),files=(EVL.files||[]).filter(f=>words.every(k=>f.toLowerCase().includes(k)));
      list.innerHTML=(words.length?'':`<p class="hint">Generatori</p>${EV_GENS.map(([v,t])=>btn(v,t)).join('')}
        ${(so.ndi||[]).length?`<p class="hint">NDI (trovate dal motore)</p>${so.ndi.map(n=>btn('ndi:'+n.name,n.name)).join('')}`:''}
        ${(so.cams||[]).length?`<p class="hint">Webcam (del motore)</p>${so.cams.map(n=>btn('cam:'+n,n)).join('')}`:''}
        <p class="hint">Fine</p>${btn('stop','■ Stop: sfuma a nero')}`)
        +`<p class="hint">Cartella video${EVL.files?` (${EVL.files.length})`:': carico…'}</p>`+files.slice(0,MAX).map(f=>btn('m:'+f,f)).join('')
        +(files.length>MAX?`<p class="hint">Altri ${files.length-MAX}: scrivi per restringere.</p>`:'')
        +(EVL.files&&!files.length?'<p class="hint">Nessun file: si caricano nella cartella video (media/video).</p>':'')};
    const end=v=>{box.remove();document.removeEventListener('keydown',key);resolve(v)},key=e=>{if(e.key==='Escape')end(null)};
    box.addEventListener('click',e=>{const b=e.target.closest('[data-v]');if(b){end(b.dataset.v);return}if(e.target.closest('[data-x]')||e.target===box){end(null);return}
      const m=e.target.closest('[data-mode]');if(m){mode=m.dataset.mode;if(mode==='browse'&&!bro)browse('');paint();return}
      const d=e.target.closest('[data-dir]');if(d&&!d.disabled){browse(d.dataset.dir);return}
      const r=e.target.closest('[data-broot]');if(r){const path=r.dataset.broot,name=path.replace(/\/+$/,'').split('/').pop();
        fetch('/api/video/roots',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({roots:[...(EVL.roots||[]).map(x=>({path:x.path,name:x.name})),{path,name}]})})
          .then(x=>x.json()).then(j=>{if(!j.ok)throw new Error(j.error||'errore');EVL.files=(j.files||[]).filter(f=>/^(video|image)/.test(f.type||'')).map(f=>f.rel);EVL.roots=j.roots||[];showInfo('Cartella aggiunta alla libreria video: '+name);paint()})
          .catch(err=>showError('Cartella non aggiunta: '+(err.message||err)))}});
    find.oninput=paint;document.addEventListener('keydown',key);document.body.appendChild(box);paint();
    if(!EVL.files)evLoadFiles().then(()=>{if(document.body.contains(box))paint()});
  });
}
function openEngineVideoCueEditor(w,cues,meta={}){
  const D=meta.duration||timelineDuration(w),s=$('#scrim');s.hidden=false;
  if(!EVL.files)evLoadFiles();
  cues=cues||evDoc().cues.map(c=>({...c}));
  const rows=cues.map((c,i)=>`<div class="vcue-row acue-row evcue-row" data-v="${i}">
    <label>Posizione<input class="ac-time ev-time" value="${esc(formatCueTime(+c.time||0))}" inputmode="decimal"></label>
    <label>Nome<input class="ac-label ev-label" value="${esc(c.label||'')}" placeholder="es. Apertura"></label>
    <div class="ac-f ac-what">Sorgente<button class="btn sm ac-src ev-src" data-v="${esc(c.src||'')}" title="${esc(c.src||'')}">${esc(c.src?evSrcText(c.src):'Scegli…')}</button></div>
    <label>Dissolvenza (s)<input class="ac-fade ev-fade" type="number" min="0" max="30" step="0.5" value="${+c.fade||0}"></label>
    <label title="Da che punto del file parte (secondi)">Inizio nel file (s)<input class="ev-in" type="number" min="0" step="0.5" value="${+c.in||0}"${c.src&&c.src.startsWith('m:')?'':' disabled'}></label>
    <label class="chk" title="Se il file finisce prima della cue dopo, riparte da capo"><input type="checkbox" class="ev-loop"${c.loop===false?'':' checked'}${c.src&&c.src.startsWith('m:')?'':' disabled'}> Loop</label>
    <button class="btn sm danger ac-del ev-del" title="Togli">×</button></div>`).join('');
  s.innerHTML=`<div class="sheet" role="dialog" aria-label="Timeline video del motore">
    <div class="top"><h3>Timeline video del motore</h3><button class="btn ghost" id="evClose">Chiudi</button></div>
    <p class="hint">Ogni cue, all'istante indicato, fa partire una sorgente sulle uscite del <b>motore video</b>: un file della cartella video, un generatore, una sorgente NDI o la webcam. La cue sostituisce quella prima con la sua dissolvenza; <b>Stop</b> sfuma a nero. Il motore la esegue da solo seguendo l'orologio dello show, sopra il mix della Regia. Per farla finire prima della cue dopo, tira il bordo destro del blocco nella timeline.</p>
    <div class="vcue-list">${rows||'<p class="hint">Nessuna cue video del motore.</p>'}</div>
    <div class="row"><button class="btn" id="evAdd">＋ Aggiungi cue video</button></div>
    <div class="cue-editor-actions"><button class="btn ghost" id="evCancel">Annulla</button><button class="btn primary" id="evSave">Salva</button></div>
  </div>`;
  function read(){return[...s.querySelectorAll('.evcue-row')].map((r,i)=>{const o=cues[i]||{},src=r.querySelector('.ev-src').dataset.v||'';
    const c={...o,time:parseCueTime(r.querySelector('.ev-time').value),label:r.querySelector('.ev-label').value.trim(),fade:Math.max(0,Math.min(30,+r.querySelector('.ev-fade').value||0)),src};
    if(src.startsWith('m:')){c.in=Math.max(0,+r.querySelector('.ev-in').value||0);c.loop=r.querySelector('.ev-loop').checked}else{delete c.in;delete c.loop}
    return c})}
  const redo=cur=>{const sh=s.querySelector('.sheet'),li=s.querySelector('.vcue-list'),a=sh?.scrollTop||0,b=li?.scrollTop||0;openEngineVideoCueEditor(w,cur,meta);s.querySelector('.sheet').scrollTop=a;s.querySelector('.vcue-list').scrollTop=b};
  s.querySelectorAll('.ev-src').forEach(b=>b.onclick=async()=>{const i=+b.closest('.evcue-row').dataset.v,cur=read(),v=await evPickSource(cur[i].src);
    if(v==null||!document.body.contains(b))return;const now=read();now[i].src=v;if(!now[i].label&&v.startsWith('m:'))now[i].label='';redo(now)});
  s.querySelector('#evClose').onclick=s.querySelector('#evCancel').onclick=closeSheet;
  s.querySelector('#evAdd').onclick=()=>{const cur=read(),last=cur.reduce((m,c)=>Number.isFinite(c.time)?Math.max(m,c.time):m,-10);
    cur.push({time:Math.min(Math.max(0,D-1),last+10),label:'',fade:2,src:''});openEngineVideoCueEditor(w,cur,meta)};
  s.querySelectorAll('.ev-del').forEach(b=>b.onclick=()=>{const cur=read();cur.splice(+b.closest('.evcue-row').dataset.v,1);openEngineVideoCueEditor(w,cur,meta)});
  s.querySelector('#evSave').onclick=()=>{
    const cur=read(),bad=cur.find(c=>!Number.isFinite(c.time)||c.time<0||c.time>=D);
    if(bad){showError(`Cue video "${bad.label||evSrcText(bad.src)}": posizione tra 0:00 e prima di ${formatCueTime(D)}.`);return}
    const empty=cur.find(c=>!c.src);if(empty){showError(`Cue video a ${formatCueTime(empty.time)}: scegli la sorgente.`);return}
    L.engineVideoTimeline={...evDoc(),cues:cur.sort((a,b)=>a.time-b.time)};
    save();refreshShowTimelines();closeSheet();showInfo(`Timeline del motore video salvata: ${cur.length} cue.${evDoc().active?'':' Metti VIDEO MOTORE in TIMELINE per farla vedere.'}`);
  };
}
