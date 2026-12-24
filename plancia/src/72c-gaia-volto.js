/* ---------- Volto di Gaia (23/12/2026) ---------- */
// Il volto di particelle di web/volto (GNM Head v4, docs/AVATAR-VOLTO.md di TD4Gaia) dentro la
// Plancia. La pagina e' la stessa delle pagine web di Gaia: il bridge la serve su /volto/ dalla
// cartella web/volto del repo. Come il Render 3D, l'iframe e' uno solo, fuori dalla griglia, e
// viene posato sopra il widget a ogni fotogramma: cosi' non ricarica il modello (2 MB) a ogni
// ridisegno. I dati glieli passa la Plancia (postMessage), dalla stessa anima del widget Gaia:
// funziona anche in simulazione.
// Due posti: il widget "Volto di Gaia" (pagina intera, sfera di particelle compresa) e il widget
// Gaia, dove dal 24/12 il volto prende il posto dell'orbe (sempre visibile, senza tocchi). L'orbe
// (gOrb) resta solo finche' il volto non e' pronto, o se non parte (niente WebGL).
const VOLTO={frames:{},timer:0,k:0,modo:null,orbeOk:false};
const VOLTO_SRC={pagina:'/volto/?embed=1',orbe:'/volto/?embed=1&modo=volto&testo=0&n=10000'};
function voltoFrame(key){
  let v=VOLTO.frames[key];if(v)return v;
  const f=document.createElement('iframe');f.title='Volto di Gaia';f.src=VOLTO_SRC[key];
  if(key==='pagina')f.className='r3d-frame vo-frame';
  else Object.assign(f.style,{position:'fixed',display:'none',border:'0',zIndex:'5',background:'transparent',pointerEvents:'none'});
  f.setAttribute('allowtransparency','true');
  document.body.appendChild(f);v=VOLTO.frames[key]={f,seen:0,sig:'',sent:0};
  if(!VOLTO.timer)VOLTO.timer=setInterval(()=>{const t=performance.now();for(const x of Object.values(VOLTO.frames))if(t-x.seen>250&&x.f.style.display!=='none'){x.f.style.display='none';if(x===VOLTO.frames.orbe)VOLTO.k=0}},200);
  if(key==='orbe')f.addEventListener('load',()=>{VOLTO.orbeOk=false});
  return v;
}
addEventListener('message',e=>{
  if(e.origin!==location.origin||!e.data)return;
  const key=Object.keys(VOLTO.frames).find(k=>VOLTO.frames[k].f.contentWindow===e.source);if(!key)return;
  const v=VOLTO.frames[key];
  if(e.data.gaiaVolto==='pronto'){v.sig='';if(key==='orbe')VOLTO.orbeOk=true;if(key==='pagina'&&VOLTO.modo)voltoPost(v,{gaiaVolto:'modo',modo:VOLTO.modo})}
  else if(e.data.gaiaVolto==='modo'&&key==='pagina')VOLTO.modo=e.data.modo;
  else if(e.data.gaiaVolto==='k'&&key==='orbe')VOLTO.k=+e.data.k||0;
});
function voltoPost(v,m){try{v.f.contentWindow?.postMessage(m,location.origin)}catch{}}
// posa l'iframe sopra un elemento della pagina e gli passa l'anima (al massimo 4 volte al secondo)
// sopra: elemento da lasciare scoperto sotto (nell'orbe, il nome del mood)
function voltoPlace(key,target,sopra){
  const v=voltoFrame(key),f=v.f,r0=target.getBoundingClientRect();v.seen=performance.now();
  const b=sopra?Math.min(r0.bottom,sopra.getBoundingClientRect().top):r0.bottom,r={left:r0.left,top:r0.top,width:r0.width,height:b-r0.top};
  if(editing||r.width<20||r.height<20){f.style.display='none';return}
  const st=f.style,px=[r.left,r.top,r.width,r.height].map(x=>Math.round(x)+'px');
  if(st.left!==px[0])st.left=px[0];if(st.top!==px[1])st.top=px[1];if(st.width!==px[2])st.width=px[2];if(st.height!==px[3])st.height=px[3];if(st.display!=='block')st.display='block';
  const t=performance.now();if(t-v.sent<250)return;v.sent=t;
  const s=voltoStato(),sig=JSON.stringify(s);
  if(sig!==v.sig){v.sig=sig;voltoPost(v,{gaiaVolto:'stato',stato:s})}
}
// l'ultima frase di Gaia: tts del Node-RED o della tela di TD, oppure la chat (gaia/voice/tts/+)
function voltoTts(){
  const c=[];
  const nr=G.nr?.tts;if(nr?.text)c.push({text:nr.text,ts:+nr.ts||0});
  const cv=G.canvas;if(cv&&typeof cv.tts==='string'&&cv.tts)c.push({text:cv.tts,ts:+cv.ttsTs||0});
  // voce: true = la dice la Plancia (gvSpeak), la bocca segue il suono e non il testo
  for(let i=G.chat.length-1;i>=0;i--)if(G.chat[i].who==='gaia'){if(!G.chat[i].voce)c.push({text:G.chat[i].text,ts:G.chat[i].ts});break}
  const ms=t=>t<1e12?t*1000:t;
  return c.sort((a,b)=>ms(b.ts)-ms(a.ts))[0]||null;
}
function voltoStato(){
  const soul=G.canvas?.soul||G.brain?.soul||G.nr?.soul||null;
  const vs=G.nr?.voiceStatus||G.brain?.voiceStatus||G.canvas?.voiceStatus||null;
  return{soul,voiceStatus:vs,tts:voltoTts()};
}
registerWidget('volto',{oscAddress:false,size:[8,8],label:'Volto di Gaia',showsValue:false,showsAddr:false,
  inner:()=>`<div class="r3d-box"><div class="r3d-bar"><span></span><a class="btn sm ghost vo-ext" target="_blank" rel="noopener" title="Apri il volto in una scheda a parte">⤢ Scheda a parte</a></div><div class="r3d-slot vo-slot"></div></div>`,
  onPointer:ignorePointer,
  tick(el){
    const slot=el.querySelector('.vo-slot');if(!slot)return;
    const a=el.querySelector('.vo-ext'),n=net(),href=n.nodered?`/volto/?ws=${encodeURIComponent(`ws://${n.nodered}:${n.noderedPort}/gaia`)}`:'/volto/';
    if(a.getAttribute('href')!==href)a.setAttribute('href',href);
    voltoPlace('pagina',slot);
  },
  help:()=>['Volto di Gaia','Le particelle della sfera dell’anima diventano il viso di Gaia quando ascolta o parla, e tornano sfera quando tace. Il colore è il suo mood, l’espressione segue stress, calma, socialità e curiosità; la bocca segue le frasi che dice. Tocca il volto per passare da automatico a volto sempre visibile a sola sfera. Modello: GNM Head v4 di Google (Apache 2.0).']});
TPL.volto={name:'Volto di Gaia',desc:'Il volto di particelle di Gaia: emerge dalla sfera dell’anima quando parla.',pages:()=>[{id:uid(),name:'Volto',widgets:[W('volto',0,0,8,8,{label:'Volto di Gaia'})]}]};
/* ---------- voce di Gaia nella Plancia (24/12/2026) ---------- */
// Le risposte della chat di Gaia si sentono da questo PC: il bridge le dice con Piper, la stessa voce
// del Core (gaia-voice.js), e la Plancia le suona. La bocca del volto segue il suono vero (livello
// della voce, ~30 volte al secondo), non piu' il testo. Dove parla lo sceglie il widget Gaia, ed e'
// di questo browser (localStorage): Plancia, casse del Core, o tutte e due. La scelta va anche al
// Node-RED (/gaia/chat voce=...), che sulle casse del Core tace se gli si dice "plancia".
// Senza Piper, o se la frase non arriva, la bocca segue il testo come prima.
const GV={mode:['core','plancia','entrambe'].includes(localStorage.getItem('plancia.gaiaVoce'))?localStorage.getItem('plancia.gaiaVoce'):'plancia',
  ctx:null,src:null,an:null,buf:null,raf:0,lv:0,sent:0,err:'',info:null,n:0};
const gvHere=()=>GV.mode!=='core';
function gvSetMode(m){GV.mode=['core','plancia','entrambe'].includes(m)?m:'plancia';localStorage.setItem('plancia.gaiaVoce',GV.mode);if(gvHere())gvWarm();G.dirty=true}
// il contesto audio nasce da un gesto (l'Invia della chat): poi la voce puo' partire da sola
function gvUnlock(){if(!gvHere())return;try{GV.ctx=GV.ctx||new (window.AudioContext||window.webkitAudioContext)();if(GV.ctx.state==='suspended')GV.ctx.resume()}catch{}}
function gvWarm(){if(GV.info)return;fetch('/api/gaia/tts',{cache:'no-store'}).then(r=>r.json()).then(j=>{GV.info=j;GV.err=j.available?'':'Piper non trovato sul PC della Plancia'}).catch(e=>{GV.err=e.message})}
function gvFrames(m){for(const v of Object.values(VOLTO.frames))voltoPost(v,m)}
function gvStop(){if(GV.src){try{GV.src.onended=null;GV.src.stop()}catch{}GV.src=null}cancelAnimationFrame(GV.raf);GV.raf=0;GV.lv=0;gvFrames({gaiaVolto:'livello',livello:0})}
// frase di Gaia: la voce da qui (se scelto), altrimenti o se non va la bocca segue il testo
async function gvSpeak(text){
  const n=++GV.n,fallback=()=>{if(n===GV.n)gvFrames({gaiaVolto:'parla',testo:text})};
  if(!gvHere()){fallback();return}
  gvUnlock();
  try{
    const r=await fetch('/api/gaia/tts',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({text})});
    if(!r.ok){const j=await r.json().catch(()=>({}));throw new Error(j.error||'HTTP '+r.status)}
    const data=await r.arrayBuffer();if(n!==GV.n)return;
    const ctx=GV.ctx||(GV.ctx=new AudioContext()),buf=await ctx.decodeAudioData(data);if(n!==GV.n)return;
    gvStop();
    const src=ctx.createBufferSource(),an=ctx.createAnalyser();an.fftSize=1024;src.buffer=buf;src.connect(an);an.connect(ctx.destination);
    GV.src=src;GV.an=an;GV.buf=new Float32Array(an.fftSize);GV.err='';
    src.onended=()=>{if(GV.src===src)gvStop()};
    src.start();gvLoop();
  }catch(e){GV.err='voce: '+e.message;fallback();G.dirty=true}
}
// livello della voce -> bocca del volto: RMS del suono, salita svelta e discesa morbida
function gvLoop(){
  GV.raf=requestAnimationFrame(gvLoop);
  if(!GV.an)return;GV.an.getFloatTimeDomainData(GV.buf);
  let s=0;for(const x of GV.buf)s+=x*x;const rms=Math.sqrt(s/GV.buf.length),target=Math.min(1,rms*3.2);
  GV.lv+=(target-GV.lv)*(target>GV.lv?.6:.25);
  const t=performance.now();if(t-GV.sent<33)return;GV.sent=t;
  gvFrames({gaiaVolto:'livello',livello:+GV.lv.toFixed(3)});
}
document.addEventListener('change',e=>{if(e.target.matches('.ga-voce'))gvSetMode(e.target.value)});
document.addEventListener('submit',e=>{if(e.target.closest('.ga-in'))gvUnlock()},true);
if(gvHere())gvWarm();
