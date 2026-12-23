/* ---------- traccia VIDEO MOTORE (vecchia): solo da vedere e da convertire ---------- */
// L.engineVideoTimeline = {active, cues:[{time, label, fade, until?, src, in?, loop?}]}
// 23/12/2026: nessuno la esegue piu' (il motore non ha piu' tl.*). Il video si monta nella Regia:
// CONVERTI nella corsia REGIA (55-regia-lanes.js) fa il montaggio da queste cue, e l'esportazione
// dello show lo fa da sola se il progetto non ha un montaggio. evDoc, EV_GENS, evSrcText ed
// evLoadFiles restano anche per la timeline da descrizione (65-timeline-ai.js).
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
  return`<div class="tl-trk"><div class="tl-vhead"><span class="k">VIDEO MOTORE · vecchia</span></div>
    <div class="tl-vlane tl-evlane" title="Traccia vecchia: non si vede piu'. Il video si monta nella Regia: CONVERTI (corsia REGIA) ne fa il montaggio, e l'esportazione dello show lo fa da sola se manca"><div class="tl-cues">${blocks}</div><span class="tl-vst tl-evst">non si vede: CONVERTI nella corsia REGIA</span><div class="tl-ph tl-evph"></div></div></div>`;
}
function paintEngineVideoLane(el,w,D,t){
  const ph=el.querySelector('.tl-evph');if(ph&&D>0)ph.style.left=Math.max(0,Math.min(1,t/D))*100+'%';
}
