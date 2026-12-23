/* ---------- Volto di Gaia (23/12/2026) ---------- */
// Il volto di particelle di web/volto (GNM Head v4, docs/AVATAR-VOLTO.md di TD4Gaia) dentro la
// Plancia. La pagina e' la stessa delle pagine web di Gaia: il bridge la serve su /volto/ dalla
// cartella web/volto del repo. Come il Render 3D, l'iframe e' uno solo, fuori dalla griglia, e
// viene posato sopra il widget a ogni fotogramma: cosi' non ricarica il modello (2 MB) a ogni
// ridisegno. I dati glieli passa la Plancia (postMessage), dalla stessa anima del widget Gaia:
// funziona anche in simulazione.
const VOLTO={frame:null,seen:0,timer:0,sig:'',sent:0,modo:null};
function voltoFrame(){
  if(VOLTO.frame)return VOLTO.frame;
  const f=document.createElement('iframe');f.className='r3d-frame vo-frame';f.title='Volto di Gaia';f.src='/volto/?embed=1';
  document.body.appendChild(f);VOLTO.frame=f;
  VOLTO.timer=setInterval(()=>{if(VOLTO.frame&&performance.now()-VOLTO.seen>250)VOLTO.frame.style.display='none'},200);
  return f;
}
addEventListener('message',e=>{
  if(e.origin!==location.origin||!e.data||!VOLTO.frame||e.source!==VOLTO.frame.contentWindow)return;
  if(e.data.gaiaVolto==='pronto'){VOLTO.sig='';if(VOLTO.modo)voltoPost({gaiaVolto:'modo',modo:VOLTO.modo})}
  else if(e.data.gaiaVolto==='modo')VOLTO.modo=e.data.modo;
});
function voltoPost(m){try{VOLTO.frame?.contentWindow?.postMessage(m,location.origin)}catch{}}
// l'ultima frase di Gaia: tts del Node-RED o della tela di TD, oppure la chat (gaia/voice/tts/+)
function voltoTts(){
  const c=[];
  const nr=G.nr?.tts;if(nr?.text)c.push({text:nr.text,ts:+nr.ts||0});
  const cv=G.canvas;if(cv&&typeof cv.tts==='string'&&cv.tts)c.push({text:cv.tts,ts:+cv.ttsTs||0});
  for(let i=G.chat.length-1;i>=0;i--)if(G.chat[i].who==='gaia'){c.push({text:G.chat[i].text,ts:G.chat[i].ts});break}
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
    const f=voltoFrame(),r=slot.getBoundingClientRect();VOLTO.seen=performance.now();
    const a=el.querySelector('.vo-ext'),n=net(),href=n.nodered?`/volto/?ws=${encodeURIComponent(`ws://${n.nodered}:${n.noderedPort}/gaia`)}`:'/volto/';
    if(a.getAttribute('href')!==href)a.setAttribute('href',href);
    if(editing||r.width<20||r.height<20){f.style.display='none';return}
    const st=f.style,v=[r.left,r.top,r.width,r.height].map(x=>Math.round(x)+'px');
    if(st.left!==v[0])st.left=v[0];if(st.top!==v[1])st.top=v[1];if(st.width!==v[2])st.width=v[2];if(st.height!==v[3])st.height=v[3];if(st.display!=='block')st.display='block';
    // al massimo 4 volte al secondo, e solo se qualcosa e' cambiato
    const t=performance.now();if(t-VOLTO.sent<250)return;VOLTO.sent=t;
    const s=voltoStato(),sig=JSON.stringify(s);
    if(sig!==VOLTO.sig){VOLTO.sig=sig;voltoPost({gaiaVolto:'stato',stato:s})}
  },
  help:()=>['Volto di Gaia','Le particelle della sfera dell’anima diventano il viso di Gaia quando ascolta o parla, e tornano sfera quando tace. Il colore è il suo mood, l’espressione segue stress, calma, socialità e curiosità; la bocca segue le frasi che dice. Tocca il volto per passare da automatico a volto sempre visibile a sola sfera. Modello: GNM Head v4 di Google (Apache 2.0).']});
TPL.volto={name:'Volto di Gaia',desc:'Il volto di particelle di Gaia: emerge dalla sfera dell’anima quando parla.',pages:()=>[{id:uid(),name:'Volto',widgets:[W('volto',0,0,8,8,{label:'Volto di Gaia'})]}]};
