/* ---------- render del palco ---------- */
const ro=new ResizeObserver(es=>es.forEach(e=>{const c=e.target.querySelector('canvas');if(!c)return;const d=Math.min(2,devicePixelRatio||1);
  c.width=Math.max(1,e.contentRect.width*d|0);c.height=Math.max(1,e.contentRect.height*d|0);c._d=d}));
function sizeCanvas(el){ro.observe(el.querySelector('.ga-orbw')||el.querySelector('.box'))}
const GOBO=[[[0,1,1]],[[-.05,.16,.9],[-.017,.16,.9],[.017,.16,.9],[.05,.16,.9]],[[-.045,.22,.95],[.045,.22,.95],[0,1,.18]],null,
  [[-.14,.65,.75],[0,.65,.75],[.14,.65,.75]],[[-.07,.1,.85],[-.035,.1,.85],[0,.1,.85],[.035,.1,.85],[.07,.1,.85]]];
function chaseK(i,n,t,level){
  switch(SH.chase){case 1:return .3+.7*(.5+.5*Math.sin(t*.002+i*.8));case 2:return((Math.floor(t/110)+i)%Math.max(2,n)===0)?1:.1;
    case 4:return hash(i,Math.floor(t/90))>.5?1:.08;case 5:return .12+.88*level;default:return 1}}
const chaseCol=(c,i,n,t)=>SH.chase===3?hsv2rgb((t*.00018+i/Math.max(1,n))%1,1,Math.max(...c,.6)):c;
// rig di barre senza DMX Master (simulazione): il rig LED bar ha il colore delle barre,
// gli altri rig la stessa tinta girata di un terzo di giro ciascuno, per distinguerli nel Render
// DMX Master accesa ma senza uscita per quella luce (modello coi canali ancora da compilare):
// il Render la simula col rig di TD, cioe' la sua palette attiva (che cambia con le scene)
// fatta girare come la fa girare TD, e il suo livello; null = TD non dice niente di quel rig
// palette di un rig adesso, dalla fonte piu' fresca: la scena appena richiamata (dmx_live,
// ~1/s), la config dei rig (~ogni 3 s) o lo stato di TD (ogni 10 s): col solo stato il Render
// restava indietro di secondi rispetto alle cue (2026-11-07)
let _simScene={k:'',at:0};
// livello del rig adesso: fader appena mosso qui (SH.g), config dei rig (~2/s) o stato TD (10 s)
function rigLevelNow(id,r,key,group){
  const p=G.devices[id]?.params||{},c=[],num=v=>Number.isFinite(+v)&&v!==null&&v!==''?+v:null;
  if(num(p['dmx_'+r+'_level'])!=null)c.push({v:+p['dmx_'+r+'_level'],at:G.devices[id]?._seen||0});
  const rc=G.tdState?.[id]?.dmx_rig_config,rv=num(rc?.params?.dmx_rig_config?.[key]?.level);if(rv!=null)c.push({v:rv,at:rc.at||0});
  if(SH.gAt?.[group]&&group in SH.g)c.push({v:SH.g[group],at:SH.gAt[group]});
  const best=c.sort((a,b)=>b.at-a.at)[0];return best?best.v:1;
}
function rigPaletteNow(id,r,key){
  const p=G.devices[id]?.params||{},c=[{pal:p['dmx_'+r+'_palette'],at:G.devices[id]?._seen||0}];
  const rc=G.tdState?.[id]?.dmx_rig_config,rv=rc?.params?.dmx_rig_config?.[key]?.palette;if(rv)c.push({pal:rv,at:rc.at||0});
  const sc=DMX_OUTPUT.scene;
  if(sc?.scene){const k=sc.scene+'|'+sc.ts;if(_simScene.k!==k)_simScene={k,at:Date.now()};
    const x=tdScenes().find(t=>t.id===sc.scene),cell=x&&smCell(x,{key,kind:'color'});if(cell?.palette)c.push({pal:cell.palette,at:_simScene.at})}
  return c.filter(x=>x.pal).sort((a,b)=>b.at-a.at)[0]?.pal;
}
function tdRigSim(group,t,i,n){const id=dmxId(),p=G.devices[id]?.params;if(!p||!dmxOutputFresh())return null;
  const g=(L.groups||[]).find(x=>x.group===group),r=g?.bind==='rig_a'?'a':g?.bind==='rig_b'?'b':group,pn=`dmx_${r}_palette`,name=rigPaletteNow(id,r,r==='a'||r==='b'?'rig_'+r:group);
  const cols=(name==='Custom'?[1,2,3,4,5].map(k=>p[`dmx_${r}_custom_color${k}`]):dmxPaletteColors(G.dxm?.[id],pn)?.colors?.[name])?.filter(Array.isArray);
  if(!cols?.length)return null;const sp=+(rigConfigValues()[r==='a'||r==='b'?'rig_'+r:r]?.color_speed)||.2;
  const u=((t/1000*sp*.5+i/Math.max(1,n))%1+1)%1*cols.length,k=Math.floor(u)%cols.length,f=u-Math.floor(u),c0=cols[k],c1=cols[(k+1)%cols.length];
  const lv=rigLevelNow(id,r,r==='a'||r==='b'?'rig_'+r:group,group);
  return{color:c0.map((v,j)=>v+(c1[j]-v)*f),level:lv*(DMX_OUTPUT.master??1)*(DMX_OUTPUT.blackout?0:1)}}
function rigTint(c,n){if(!n)return c;const[h,sa,v]=rgb2hsv(...c);return hsv2rgb((h+n*.37)%1,Math.max(sa,.85),Math.max(v,.8))}
function beam(g,x,y,ang,len,wd,col,a){
  const dx=Math.sin(ang),dy=Math.cos(ang),ex=x+dx*len,ey=y+dy*len,px=-dy,py=dx;
  const gr=g.createLinearGradient(x,y,ex,ey);gr.addColorStop(0,rgba(col,a));gr.addColorStop(.55,rgba(col,a*.32));gr.addColorStop(1,rgba(col,0));
  g.fillStyle=gr;g.beginPath();g.moveTo(x+px*1.5,y+py*1.5);g.lineTo(x-px*1.5,y-py*1.5);g.lineTo(ex-px*wd,ey-py*wd);g.lineTo(ex+px*wd,ey+py*wd);g.closePath();g.fill();
}
// ---- orientamento delle luci (PAR, barre, blinder) ----
// f.aim = direzione in pianta in gradi: 0 verso il pubblico (+y), 180 verso il fondo,
// 90 destra, -90 sinistra. f.pitch = inclinazione: 90 in alto, 0 orizzontale, -90 in basso.
// Non impostato = default del tipo (PAR in alto, il resto verso il pubblico), ma nella
// Pianta la freccia resta tratteggiata con "?": non si da' per scontato.
const AIM_TYPES=new Set(['par','bar','blinder']);
const AIM_DEFAULT={par:{aim:0,pitch:90}};
function fixtureAim(f){const d=AIM_DEFAULT[f.type]||{aim:0,pitch:0},a=+f.aim,p=+f.pitch;
  return{aim:f.aim!=null&&Number.isFinite(a)?a:d.aim,pitch:f.pitch!=null&&Number.isFinite(p)?p:d.pitch,set:f.aim!=null||f.pitch!=null}}
// vettore 3D (x destra, y verso il pubblico, z in alto)
function aimVec(a){const h=a.aim*Math.PI/180,v=a.pitch*Math.PI/180;return[Math.sin(h)*Math.cos(v),Math.cos(h)*Math.cos(v),Math.sin(v)]}
// apertura del fascio (gradi) e intensita' nel Render (0..3, 1 = normale) di ogni luce
const BEAM_DEFAULT={par:25,bar:40,blinder:60};
const fixtureBeamDeg=f=>clamp(Number.isFinite(+f.beamDeg)&&f.beamDeg!=null?+f.beamDeg:BEAM_DEFAULT[f.type]||30,2,120);
const fixturePower=f=>clamp(Number.isFinite(+f.power)&&f.power!=null?+f.power:1,0,3);
// fascio nel Render da una luce orientata: angolo e lunghezza a schermo; se punta in
// basso finisce sul pavimento (hit = punto in metri, r = raggio della pozza di luce)
function aimBeam(project,f,z,H){
  const v=aimVec(fixtureAim(f)),half=fixtureBeamDeg(f)*Math.PI/360;
  let L=4,hit=null;
  if(v[2]<-.05&&z>0){const t=z/-v[2];if(t<12){L=t;hit={x:f.x+v[0]*t,y:f.y+v[1]*t,r:Math.max(.15,t*Math.tan(half))}}}
  const p=project(f.x,f.y,z),q=project(f.x+v[0]*L,f.y+v[1]*L,z+v[2]*L);
  const dx=q.x-p.x,dy=q.y-p.y,len=hit?Math.hypot(dx,dy):clamp(Math.hypot(dx,dy)*1.3,H*.1,H*.6);
  const cd=project.camDir||[0,1,0];
  return{p,ang:Math.atan2(dx,dy),len:Math.max(4,len),toward:Math.max(0,v[0]*cd[0]+v[1]*cd[1]+v[2]*cd[2]),v,hit,wd:Math.max(3,len*Math.tan(half)*.9)};
}
// pozza di luce sul pavimento (ellisse schiacciata dalla prospettiva)
function floorPool(g,project,hit,col,a){
  if(!hit||a<.01)return;const c=project(hit.x,hit.y,0),rx=Math.max(4,hit.r*c.scale),ry=rx*.32;
  g.save();g.translate(c.x,c.y);g.scale(1,ry/rx);glow(g,0,0,rx,col,a);g.restore();
}
function glow(g,x,y,r,col,a){const gr=g.createRadialGradient(x,y,0,x,y,r);gr.addColorStop(0,rgba(col,a));gr.addColorStop(1,rgba(col,0));g.fillStyle=gr;g.fillRect(x-r,y-r,r*2,r*2)}
// sorgente di una luce (2026-11-11): nucleo pieno e nitido, poi l'alone cade in fretta.
// glow() resta per nebbia, riflessi e pozze, che devono essere morbidi.
function lamp(g,x,y,r,col,a){const gr=g.createRadialGradient(x,y,0,x,y,r);
  gr.addColorStop(0,rgba(col,a));gr.addColorStop(.16,rgba(col,a*.92));gr.addColorStop(.3,rgba(col,a*.32));
  gr.addColorStop(.55,rgba(col,a*.08));gr.addColorStop(1,rgba(col,0));g.fillStyle=gr;g.fillRect(x-r,y-r,r*2,r*2)}
const wallVideoPlayers=new Map();
// sorgenti video dal vivo dei LED wall e dei proiettori: URL, NDI (Video Service), motore video nativo
const WALL_LIVE_SRC=['url','ndi','engine'];
function wallLiveSrc(f){const s=f.sourceType||'procedural';return WALL_LIVE_SRC.includes(s)&&(s==='engine'||!!f.sourceRef?.trim())}
function wallPreviewMessage(f,state=wallVideoPlayers.get(f.id)){
  if(f.sourceType==='procedural'||!f.sourceType)return f.type==='projector'?'Immagine di prova (barre colorate e nome).':'Contenuto LED procedurale.';
  if(f.sourceType==='engine'&&!engvKey(f.sourceRef))return'Motore video: scrivi pgm (programma), A, B o c0…c7 (canale), oppure lascia vuoto per il programma.';
  if(!WALL_LIVE_SRC.includes(f.sourceType))return`${f.sourceType.toUpperCase()}: preview in attesa del Video Service.`;
  if(f.sourceType==='url'&&!f.sourceRef?.trim())return'Inserisci un URL diretto HTTP(S) a un video MP4/WebM.';
  if(f.sourceType==='ndi'&&!f.sourceRef?.trim())return'Inserisci il nome esatto della sorgente NDI (vedi "Cerca sorgenti NDI").';
  if(!state)return'Preview disponibile nella vista Render.';
  return state.message;
}
function setWallPreviewState(f,state,status,message){
  if(wallVideoPlayers.get(f.id)!==state)return;
  state.status=status;state.message=message;
  const hint=$('#fePreviewStatus');
  if(hint?.dataset.wallId===f.id){
    hint.textContent=message;
    hint.className=`hint preview-status ${status}`;
  }
}
function disposeWallVideo(state){
  if(state.engv){engvRelease(state);return}
  if(state.pc){try{state.pc.close()}catch{}}
  if(state.previewId&&state.gatewayUrl)fetch(`${state.gatewayUrl}/api/previews/${state.previewId}`,{method:'DELETE'}).catch(()=>{});
  if(!state.video)return;
  state.video.pause();state.video.srcObject=null;state.video.removeAttribute('src');state.video.load();
}
function createWallVideoState(f){
  const s=f.sourceType==='engine'?createWallEngineState(f):f.sourceType==='ndi'?(engvNdi()?createWallEngineNdiState(f):createWallNdiState(f)):createWallUrlState(f);
  s.kind=f.sourceType;return s;
}
// 8/12/2026: le sorgenti NDI le apre il motore video solo per l'anteprima (video-engine/src/ndi_preview.rs),
// cosi' non serve il Video Service (che nelle installazioni Gaia Show non c'e'). Un motore vecchio, senza
// "ndi_previews" nello stato, lascia la strada di prima
const engvNdi=()=>!!(G.evTlSt?.engine&&G.evTlSt.ndiPv);
function createWallEngineNdiState(f){
  const raw=String(f.sourceRef||'').trim(),key='ndi:'+raw;
  const state={raw,key,engv:true,status:'loading',message:`Motore video: apro la sorgente NDI "${raw}"…`,video:null,f};
  state.video=engvCanvas(key);ENGV.users.set(state,key);engvStart();return state;
}
/* 3/12/2026: il motore video nativo (video-engine, GStreamer) come sorgente: quello che esce dal
   motore (pgm = programma, A/B = i due lati del mixer, cN = un canale) visto sul LED wall o sul
   proiettore del Palco. Una sola connessione per pagina al motore attraverso il bridge
   (ws://<plancia>/video-engine), che manda i fotogrammi JPEG delle anteprime ([lunghezza][chiave][JPEG]);
   ogni chiave finisce in una tela che si disegna come un <video> (readyState, videoWidth). Il motore
   unisce le richieste di chi le fa ("from"), cosi' le anteprime delle Regie restano. */
const ENGV={ws:null,users:new Map(),cv:new Map(),got:new Map(),busy:new Set(),timer:0,retry:0,
  from:'plancia-'+Math.random().toString(36).slice(2,8)};
function engvKey(ref){const k=String(ref||'').trim()||'pgm';return /^(pgm|A|B|c\d{1,2})$/.test(k)?k:null}
function engvCanvas(k){let c=ENGV.cv.get(k);
  if(!c){c=document.createElement('canvas');c.width=16;c.height=9;c.readyState=0;c.videoWidth=0;c.videoHeight=0;ENGV.cv.set(k,c)}return c}
function createWallEngineState(f){
  const raw=String(f.sourceRef||'').trim(),key=engvKey(raw);
  const state={raw,key,status:'loading',message:'Collegamento al motore video…',video:null};
  if(!key){state.status='invalid';state.message=wallPreviewMessage(f);return state}
  state.f=f;state.engv=true;state.video=engvCanvas(key);ENGV.users.set(state,key);engvStart();return state;
}
function engvRelease(state){ENGV.users.delete(state);if(!ENGV.users.size)engvStop()}
function engvStop(){clearInterval(ENGV.timer);ENGV.timer=0;clearTimeout(ENGV.retry);ENGV.retry=0;
  const ws=ENGV.ws;ENGV.ws=null;if(ws){ws.onclose=null;try{ws.send(JSON.stringify({cmd:'preview',from:ENGV.from,want:{}}))}catch{}try{ws.close()}catch{}}}
function engvStatus(status,message,key){
  for(const [st,k] of ENGV.users)if((!key||k===key)&&(st.status!==status||st.message!==message))setWallPreviewState(st.f,st,status,message)}
function engvStart(){
  if(!ENGV.timer)ENGV.timer=setInterval(engvTick,1000);
  if(ENGV.ws||ENGV.retry||typeof WebSocket!=='function')return;
  let ws;try{ws=new WebSocket(`${location.protocol==='https:'?'wss':'ws'}://${location.host}/video-engine`)}catch{return}
  ENGV.ws=ws;ws.binaryType='arraybuffer';
  ws.onopen=()=>{engvTick();engvStatus('buffering','Motore video collegato, in attesa dell\'immagine…')};
  ws.onclose=()=>{if(ENGV.ws!==ws)return;ENGV.ws=null;
    engvStatus('error','Motore video non raggiungibile (spento o in riavvio): riprovo…');
    if(ENGV.users.size)ENGV.retry=setTimeout(()=>{ENGV.retry=0;if(ENGV.users.size)engvStart()},3000)};
  ws.onmessage=e=>{if(typeof e.data==='string')return;
    const u=new Uint8Array(e.data),n=u[0],key=new TextDecoder().decode(u.subarray(1,1+n));
    if(ENGV.busy.has(key)||![...ENGV.users.values()].includes(key))return;   // una decodifica per volta
    ENGV.busy.add(key);
    createImageBitmap(new Blob([u.subarray(1+n)],{type:'image/jpeg'})).then(bmp=>{
      const c=engvCanvas(key);if(c.width!==bmp.width||c.height!==bmp.height){c.width=bmp.width;c.height=bmp.height}
      c.getContext('2d').drawImage(bmp,0,0);bmp.close?.();c.readyState=4;c.videoWidth=c.width;c.videoHeight=c.height;
      ENGV.got.set(key,Date.now());engvStatus('live',key.startsWith('ndi:')?`NDI "${key.slice(4)}" in diretta dal motore video (anteprima ~12 al secondo).`:`Motore video: ${key==='pgm'?'programma':key} in diretta (anteprima ~12 al secondo).`,key);
    }).catch(()=>{}).finally(()=>ENGV.busy.delete(key))};
}
function engvTick(){
  const ws=ENGV.ws;if(!ws||ws.readyState!==1)return;
  const want={};for(const k of ENGV.users.values())want[k]=[12,640];
  try{ws.send(JSON.stringify({cmd:'preview',from:ENGV.from,want}))}catch{}
  const now=Date.now();for(const k of new Set(ENGV.users.values())){const t=ENGV.got.get(k)||0;
    if(now-t>3000){const c=ENGV.cv.get(k);if(c)c.readyState=0;
      if(k.startsWith('ndi:')){const why=G.evTlSt?.ndiPv?.[k.slice(4)];
        engvStatus('buffering',`NDI "${k.slice(4)}": nessuna immagine${why&&why!=='ok'?` (${why})`:''}. Controlla che la sorgente sia accesa e visibile al motore (Regia → sorgenti NDI).`,k);continue}
      engvStatus('buffering',k==='pgm'||k==='A'||k==='B'?'Motore video collegato ma nessuna immagine: il motore è fermo o va aggiornato.':`Motore video: nessuna immagine dal canale ${k}.`,k)}}
}
function createWallUrlState(f){
  const raw=f.sourceRef.trim(),state={raw,status:'loading',message:'Avvio preview…',video:null};
  let url;
  try{url=new URL(raw,location.href)}catch{
    state.status='invalid';state.message='URL non valido. Inserisci un indirizzo HTTP(S) diretto a un video MP4/WebM.';
    return state;
  }
  if(url.protocol!=='http:'&&url.protocol!=='https:'){
    state.status='invalid';state.message='Protocollo non supportato: usa un URL HTTP(S) diretto a un video MP4/WebM.';
    return state;
  }
  const video=document.createElement('video');
  state.video=video;video.muted=true;video.loop=true;video.autoplay=true;video.playsInline=true;
  video.preload='auto';video.disablePictureInPicture=true;
  video.addEventListener('loadeddata',()=>setWallPreviewState(f,state,'ready','Video caricato; connessione in avvio…'));
  video.addEventListener('playing',()=>setWallPreviewState(f,state,'live','Preview attiva · audio disattivato.'));
  video.addEventListener('waiting',()=>setWallPreviewState(f,state,'buffering','La preview sta attendendo dati video…'));
  video.addEventListener('error',()=>{
    const unsupported=video.error?.code===4;
    setWallPreviewState(f,state,unsupported?'unsupported':'error',unsupported?
      'Formato o codec non supportato dal browser. Usa un MP4/H.264 o un WebM compatibile.':
      'Preview non disponibile: verifica URL e connessione.');
  });
  // un altro sito passa dal bridge (/api/video-proxy): senza, la tela del Render non si puo' piu' registrare
  video.src=url.origin===location.origin?url.href:'/api/video-proxy?url='+encodeURIComponent(url.href);video.load();
  video.play().catch(error=>{
    if(error?.name==='NotAllowedError')setWallPreviewState(f,state,'blocked','Avvio automatico bloccato; fai clic sul pannello Render per avviare la preview.');
    else if(error?.name==='NotSupportedError')setWallPreviewState(f,state,'unsupported','Formato o codec non supportato dal browser. Usa un MP4/H.264 o un WebM compatibile.');
    else setWallPreviewState(f,state,'error','Avvio preview non riuscito: verifica URL e connessione.');
  });
  return state;
}
// Plancia Video Service (PoC 2026-10-16, ops/video-gateway): NDI->WebRTC
// via aiortc, API di segnalazione {GET /api/sources, POST /api/previews,
// DELETE /api/previews/:id} -- stessa forma della proposta in TD4PatchDeck
// (docs/architecture/plancia-video-service.md), implementazione diversa
// (Python/aiortc invece di GStreamer+webrtcbin). Il video arriva come
// MediaStream su un <video> nascosto, drawVideoCover() lo disegna esattamente
// come un video URL -- stesso percorso di rendering, nessuna duplicazione.
function createWallNdiState(f){
  const raw=f.sourceRef.trim(),gatewayUrl=videoGatewayUrl();
  const state={raw,status:'loading',message:'Connessione al Video Service…',video:null,pc:null,previewId:null,gatewayUrl};
  if(!gatewayUrl){state.status='error';state.message='Nessun Video Service configurato per questo profilo di rete.';return state}
  (async()=>{
    try{
      const pc=new RTCPeerConnection();state.pc=pc;
      const video=document.createElement('video');
      video.muted=true;video.autoplay=true;video.playsInline=true;video.disablePictureInPicture=true;
      state.video=video;
      pc.ontrack=e=>{video.srcObject=e.streams[0];video.play().catch(()=>{});};
      pc.onconnectionstatechange=()=>{
        if(wallVideoPlayers.get(f.id)!==state)return;
        if(pc.connectionState==='connected')setWallPreviewState(f,state,'live','Preview NDI attiva · audio disattivato.');
        else if(pc.connectionState==='connecting')setWallPreviewState(f,state,'buffering','Negoziazione WebRTC in corso…');
        else if(pc.connectionState==='failed'||pc.connectionState==='disconnected')setWallPreviewState(f,state,'error','Connessione al Video Service persa.');
      };
      pc.addTransceiver('video',{direction:'recvonly'});
      const offer=await pc.createOffer();await pc.setLocalDescription(offer);
      const r=await fetch(`${gatewayUrl}/api/previews`,{method:'POST',headers:{'Content-Type':'application/json'},
        body:JSON.stringify({source:raw,offer:{sdp:offer.sdp,type:offer.type}})});
      const j=await r.json();
      if(wallVideoPlayers.get(f.id)!==state)return; // la fixture e' cambiata/sparita mentre aspettavamo
      if(j.error){state.status='error';state.message=`Video Service: ${j.error}`;setWallPreviewState(f,state,'error',state.message);return}
      state.previewId=j.id;
      await pc.setRemoteDescription(new RTCSessionDescription(j.answer));
    }catch(err){
      if(wallVideoPlayers.get(f.id)!==state)return;
      state.status='error';state.message=`Video Service non raggiungibile: ${err.message}`;
      setWallPreviewState(f,state,'error',state.message);
    }
  })();
  return state;
}
async function pickNdiSource(f){
  // le sorgenti trovate dal motore video (stesso elenco della Regia), se il motore fa le anteprime NDI
  if(engvNdi()){
    const names=(G.evTlSt.sources?.ndi||[]).map(n=>n.name).filter(Boolean);
    if(!names.length){alert('Il motore video non vede nessuna sorgente NDI in questo momento.');return}
    const pick=names.length===1?names[0]:await uiChoose('Sorgenti NDI trovate dal motore video',names.map(s=>({label:s,value:s})));
    if(pick&&names.includes(pick)){val2('#feSourceRef',pick);$('#feSourceRef').dispatchEvent(new Event('input'))}
    return;
  }
  const gatewayUrl=videoGatewayUrl();
  if(!gatewayUrl){alert('Nessun Video Service configurato per questo profilo di rete.');return}
  try{
    const r=await fetch(`${gatewayUrl}/api/sources`);const j=await r.json();
    if(!j.sources?.length){alert('Nessuna sorgente NDI trovata sulla rete al momento.');return}
    const pick=j.sources.length===1?j.sources[0]:await uiChoose('Sorgenti NDI trovate',j.sources.map(s=>({label:s,value:s})));
    if(pick&&j.sources.includes(pick)){val2('#feSourceRef',pick);$('#feSourceRef').dispatchEvent(new Event('input'))}
  }catch(err){alert('Video Service non raggiungibile: '+err.message)}
}
function syncWallVideoPlayers(fixtures){
  const wanted=new Map(fixtures.filter(f=>(f.type==='wall'||f.type==='projector')&&f.enabled!==false&&wallLiveSrc(f)).map(f=>[f.id,f]));
  for(const [id,state] of wallVideoPlayers){
    const f=wanted.get(id);
    // NDI: si riapre se nel frattempo e' cambiato chi la fa (stato del motore arrivato dopo, motore aggiornato)
    if(f&&state.raw===String(f.sourceRef||'').trim()&&state.kind===f.sourceType&&(f.sourceType!=='ndi'||!!state.engv===engvNdi()))continue;
    disposeWallVideo(state);wallVideoPlayers.delete(id);
  }
  for(const f of wanted.values()){
    if(wallVideoPlayers.has(f.id))continue;
    const state=createWallVideoState(f);wallVideoPlayers.set(f.id,state);
  }
}
function retryWallVideo(f){
  const old=wallVideoPlayers.get(f.id);if(old){disposeWallVideo(old);wallVideoPlayers.delete(f.id)}
  if(f.enabled!==false&&wallLiveSrc(f)){
    const state=createWallVideoState(f);wallVideoPlayers.set(f.id,state);
  }
}
// contenuto LED procedurale (widget "Contenuto LED", /led/mode): griglia cols x rows nel rettangolo,
// colore c, livello b (live = uscita vera di DMX Master). Ritorna il livello medio. Lo usano il
// Render del Palco e il contenuto registrato col ⏺ per il Render 3D (62-light-frames.js).
function drawLedProcedural(g,x0,y0,w,h,cols,rows,c,b,live,t,level,gap=1.2){
  const pw=w/cols,ph=h/rows,hsv=rgb2hsv(...c),hue=hsv[0],sat=hsv[1],val=Math.max(...c),timeHue=Math.sin(t*.0006)*.05;
  let avg=0;
  for(let y=0;y<rows;y++)for(let x=0;x<cols;x++){
    let col=c,k=1;
    if(live)k=b;
    else switch(SH.led.mode){
      case 1:col=hsv2rgb((hue+x/cols*.18+timeHue+1)%1,sat,val);k=.55+.45*Math.sin(x*.18+t*.0015);break;
      case 2:k=Math.pow(.5+.5*Math.sin(x*.32+y*.22-t*.003),1.6);break;
      case 3:k=hash(x*7+y,Math.floor(t/120))>.82?1:.06;break;
      case 4:k=(Math.floor(t/80)%2)?1:0;break;
      case 5:{const dx=(x-cols/2+.5)/(rows/2),dy=(y-rows/2+.5)/(rows/2),d=Math.hypot(dx,dy),an=Math.atan2(dy,dx);
        k=Math.exp(-Math.pow((d-.62)*7,2))*(.6+.4*Math.sin(an*3+t*.002))+(d<.18?.9:0);k*=.85+.15*level;break}
    }
    k*=b;avg+=k;if(k<.02)continue;
    g.fillStyle=rgba(col,1,k);g.fillRect(x0+x*pw+gap*.42,y0+y*ph+gap*.42,Math.max(1,pw-gap),Math.max(1,ph-gap));
  }
  return avg/(cols*rows);
}
// colore e livello del LED wall: uscita vera di DMX Master se c'e', altrimenti la simulazione
function ledParams(f){const live=fixtureOutput(f,{model:null}),b=live?live.level:SH.led.bright*SH.g.ledwall*(SH.blackout?0:SH.master);return{live,b,c:live?live.color:SH.wall.c}}
function drawVideoCover(g,video,x,y,w,h,alpha){
  if(!video||video.readyState<2||!video.videoWidth||!video.videoHeight)return false;
  const sourceAspect=video.videoWidth/video.videoHeight,targetAspect=w/h;
  let sx=0,sy=0,sw=video.videoWidth,sh=video.videoHeight;
  if(sourceAspect>targetAspect){sw=sh*targetAspect;sx=(video.videoWidth-sw)/2}
  else{sh=sw/targetAspect;sy=(video.videoHeight-sh)/2}
  g.save();g.globalCompositeOperation='source-over';g.globalAlpha=alpha;
  g.drawImage(video,sx,sy,sw,sh,x,y,w,h);g.restore();
  return true;
}
// ---- telecamera del Render: prospettiva vera attorno al palco ----
// cam = {yaw, elev} in gradi (0, 0 = la vista di sempre dal pubblico, proiezione invariata).
// Coordinate: x destra, y verso il pubblico, z in alto. La telecamera guarda il centro
// del palco da una distanza che contiene tutto; yaw gira attorno, elev sale.
// pannello piatto (LED wall, schermo) in prospettiva: dopo questa trasformazione si
// disegna nel rettangolo locale 0..Wl x 0..Hl (y=0 in alto), che finisce sui quattro
// angoli veri del pannello nello spazio (rot = rotazione in pianta, come nella Pianta)
function panelTransform(g,project,f,z,wM,hM,Wl=360){
  const r=(f.rot||0)*Math.PI/180,ax=Math.cos(r)*wM/2,ay=Math.sin(r)*wM/2,Hl=Wl*hM/wM;
  const bl=project(f.x-ax,f.y-ay,z),br=project(f.x+ax,f.y+ay,z),tl=project(f.x-ax,f.y-ay,z+hM);
  g.transform((br.x-bl.x)/Wl,(br.y-bl.y)/Wl,(bl.x-tl.x)/Hl,(bl.y-tl.y)/Hl,tl.x,tl.y);
  return{Wl,Hl};
}
function makeCamProject(W,H,geom,cam,halfStage,depth){
  const T=[0,depth*.45,Math.min(2,geom.trussHeight*.3)],D=Math.max(halfStage*2,depth)*1.25+5;
  const yaw=cam.yaw*Math.PI/180,ph=clamp(14+cam.elev,-5,85)*Math.PI/180;
  const pos=[T[0]+D*Math.sin(yaw)*Math.cos(ph),T[1]+D*Math.cos(yaw)*Math.cos(ph),T[2]+D*Math.sin(ph)];
  const sub=(a,b)=>[a[0]-b[0],a[1]-b[1],a[2]-b[2]],dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
  const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]],norm=a=>{const l=Math.hypot(...a)||1;return a.map(v=>v/l)};
  const fw=norm(sub(T,pos)),up=Math.abs(fw[2])>.98?[0,1,0]:[0,0,1],rt=norm(cross(up,fw)),u=cross(fw,rt);
  const F=Math.min(W,H*1.7)*.95,cy=H*.56;
  const project=(x,y,z=0)=>{
    const v=[x-pos[0],y-pos[1],z-pos[2]],zc=Math.max(.3,dot(v,fw)),k=F/zc;
    const g0=[x-pos[0],y-pos[1],-pos[2]],zg=Math.max(.3,dot(g0,fw));
    return{x:W/2+dot(v,rt)*k,y:cy-dot(v,u)*k,groundY:cy-dot(g0,u)*F/zg,scale:k,zs:k};
  };
  project.camDir=norm(sub(pos,T));project.cam3d=true;
  return project;
}
function drawRender(g,W,H,t,level,w){
  const fixtures=(L.fixtures||[]).filter(f=>f.enabled!==false);
  const fixturesOf=type=>fixtures.filter(f=>f.type===type);
  // uscita reale di DMX Master per fixture (null = simulazione locale)
  const outputOf=f=>fixtureOutput(f,{model:f.type==='mh'?tdModelFor(f):null});
  const wallFixtures=fixturesOf('wall'), uplights=fixturesOf('par'), bars=fixturesOf('bar');
  const headsF=fixturesOf('mh'), blinderF=fixturesOf('blinder'), speakers=fixturesOf('speaker'), lasers=fixturesOf('laser');
  const geom=L.stage, depth=Math.max(1,geom.depth), halfStage=Math.max(1,geom.width/2,...fixtures.filter(f=>f.type!=='speaker'&&Number.isFinite(+f.x)).map(f=>Math.abs(+f.x)+(f.type==='wall'||f.type==='screen'?(f.w||5)/2:.6)));  // anche le luci fuori dal palco restano in vista
  // nebbia: con il feedback, l'uscita reale della macchina haze (nota 33)
  const hazeOut=fixturesOf('haze').map(outputOf).find(o=>o?.record.sent&&o.record.intensity!=null)?.record;
  const gate=SH.strobe?(((t/1000*SH.rate)%1)<.22?1:0):1, M=(SH.blackout?0:SH.master)*gate, hz=.3+.9*(hazeOut?hazeOut.intensity:SH.g.haze);
  g.globalCompositeOperation='source-over';
  const bg=g.createLinearGradient(0,0,0,H);bg.addColorStop(0,'#04050a');bg.addColorStop(1,'#090b10');g.fillStyle=bg;g.fillRect(0,0,W,H);
  const fb=H*.66,ff=H*.86,zScale=H*.48/Math.max(1,geom.trussHeight);
  const cam=w?_stageUI[w.id]?.cam:null;
  const project=cam&&(cam.yaw||cam.elev)?makeCamProject(W,H,geom,cam,halfStage,depth):(x,y,z=0)=>{
    const d=clamp(y/depth,-.2,1.8),halfWidth=W*(.34+.13*d);
    return{x:W/2+x/halfStage*halfWidth,y:fb+(ff-fb)*d-z*zScale,groundY:fb+(ff-fb)*d,scale:halfWidth/halfStage,zs:zScale};
  };
  if(!project.camDir)project.camDir=[0,1,0];   // vista dal pubblico
  const fixtureZ=f=>f.mountToTruss?geom.trussHeight:f.z;
  // luci accese di questo fotogramma (posizione in metri, colore, forza): servono a
  // riflessi sul pavimento lucido e nebbia, disegnati dopo tutte le luci
  const lit=[],addLit=(x,y,z,col,k,r)=>{if(k>.02&&col)lit.push({x:+x||0,y:+y||0,z:+z||0,col,k:Math.min(1.5,k),r})};
  lfBegin(t);   // stato delle luci per il Render 3D, solo mentre si registra (62-light-frames.js)
  g.globalCompositeOperation='lighter';
  glow(g,W/2,H*.35,W*.6,SH.back.c,.12*hz*M*SH.g.back);
  drawScreensRender(g,project,zScale,t,level);drawProjectorsRender(g,project,zScale);g.globalCompositeOperation='lighter';
  for(const wallF of wallFixtures){
    const wp=project(wallF.x,wallF.y,wallF.z),rot=(wallF.rot||0)*Math.PI/180;
    let wx0,wx1,wy0,wy1,panel=false;
    if(project.cam3d){g.save();const P=panelTransform(g,project,wallF,wallF.z||0,wallF.w||6,wallF.h||3.5);wx0=0;wx1=P.Wl;wy0=0;wy1=P.Hl;panel=true}
    else{const wallWidth=(wallF.w||6)*wp.scale*Math.max(.08,Math.abs(Math.cos(rot))),wallHeight=(wallF.h||3.5)*wp.zs;
      wx0=wp.x-wallWidth/2;wx1=wp.x+wallWidth/2;wy1=wp.y;wy0=wy1-wallHeight}
    g.globalCompositeOperation='source-over';g.fillStyle='#07080b';g.fillRect(wx0-4,wy0-4,wx1-wx0+8,wy1-wy0+8);
    const cols=36,rows=Math.max(8,Math.round(cols*(wy1-wy0)/(wx1-wx0))),pw=(wx1-wx0)/cols,ph=(wy1-wy0)/rows;
    const {live,b,c}=ledParams(wallF);
    let avg=0;
    if(WALL_LIVE_SRC.includes(wallF.sourceType)){
      const preview=wallVideoPlayers.get(wallF.id);
      g.fillStyle='#101319';g.fillRect(wx0,wy0,wx1-wx0,wy1-wy0);
      if(!drawVideoCover(g,preview?.video,wx0,wy0,wx1-wx0,wy1-wy0,clamp(b))){
        const message=renderRec?'':preview?.message||wallPreviewMessage(wallF);
        g.fillStyle='#c9ced8';g.font='10px JetBrains Mono, monospace';g.textAlign='center';
        g.fillText(message.slice(0,64),wp.x,(wy0+wy1)/2);
      }
    }else if(wallF.sourceType&&wallF.sourceType!=='procedural'){
      g.fillStyle='#101319';g.fillRect(wx0,wy0,wx1-wx0,wy1-wy0);
      g.fillStyle='#c9ced8';g.font='10px JetBrains Mono, monospace';g.textAlign='center';
      if(!renderRec)g.fillText(wallPreviewMessage(wallF).slice(0,64),wp.x,(wy0+wy1)/2);
    }else{
      g.globalCompositeOperation='lighter';
      avg=drawLedProcedural(g,wx0,wy0,wx1-wx0,wy1-wy0,cols,rows,c,b,live,t,level);
      if(panel){g.restore();panel=false}glow(g,wp.x,wp.y,W*.42,c,.35*avg*hz);
      addLit(wallF.x,wallF.y,(wallF.z||0)+(wallF.h||3.5)/2,c,avg,(wallF.w||6)*.45);lfSet(wallF,{c,k:avg});
    }
    if(panel)g.restore();
    g.globalCompositeOperation='lighter';
  }
  // pavimento
  g.globalCompositeOperation='source-over';
  const fl=g.createLinearGradient(0,fb,0,ff);fl.addColorStop(0,'#0c0d11');fl.addColorStop(1,'#15171d');g.fillStyle=fl;
  const rearL=project(-halfStage,0),rearR=project(halfStage,0),frontL=project(-halfStage,depth),frontR=project(halfStage,depth);
  g.beginPath();g.moveTo(frontL.x,frontL.y);g.lineTo(frontR.x,frontR.y);g.lineTo(rearR.x,rearR.y);g.lineTo(rearL.x,rearL.y);g.closePath();g.fill();
  g.fillStyle='#050608';g.beginPath();g.moveTo(frontL.x,frontL.y);g.lineTo(frontR.x,frontR.y);g.lineTo(frontR.x,frontR.y+H*.025);g.lineTo(frontL.x,frontL.y+H*.025);g.closePath();g.fill();
  const fascia=Math.min(H*.08,Math.max(0,geom.floorHeight)*zScale*.35);
  if(fascia>0){g.fillStyle='#090a0d';g.beginPath();g.moveTo(frontL.x,frontL.y);g.lineTo(frontR.x,frontR.y);g.lineTo(frontR.x,frontR.y+fascia);g.lineTo(frontL.x,frontL.y+fascia);g.closePath();g.fill()}
  g.strokeStyle='#2a2e37';g.lineWidth=1;g.beginPath();g.moveTo(frontL.x,frontL.y+.5);g.lineTo(frontR.x,frontR.y+.5);g.stroke();
  drawStructuresRender(g,project);   // americane, pedane, pilastri, quinte
  g.globalCompositeOperation='lighter';
  // front wash
  const fw=SH.wash.c,fk=SH.g.front*M*(SH.chase===5?.4+.6*level:1);lfGlobal('wash',fw,fk);
  if(fk>.01){g.save();g.beginPath();g.moveTo(frontL.x,frontL.y);g.lineTo(frontR.x,frontR.y);g.lineTo(rearR.x,rearR.y);g.lineTo(rearL.x,rearL.y);g.closePath();g.clip();
    if(project.cam3d){const c0=project(0,depth/2,0),rr=Math.max(40,halfStage*1.4*c0.scale),pg=g.createRadialGradient(c0.x,c0.y,0,c0.x,c0.y,rr);pg.addColorStop(0,rgba(fw,.55*fk));pg.addColorStop(1,rgba(fw,0));g.fillStyle=pg;g.fillRect(0,0,W,H);g.restore()}
    else{const pg=g.createRadialGradient(W/2,(fb+ff)/2,0,W/2,(fb+ff)/2,W*.42);pg.addColorStop(0,rgba(fw,.55*fk));pg.addColorStop(1,rgba(fw,0));g.fillStyle=pg;g.fillRect(0,fb,W,ff-fb);g.restore()}}
  // uplight
  for(let i=0;i<uplights.length;i++){
    const f=uplights[i],group=f.group==='back'||f.group==='rig_b'?'back':'front',p=project(f.x,f.y,f.z);
    const live=outputOf(f),col=live?live.color:chaseCol(group==='back'?SH.back.c:SH.wash.c,i,uplights.length,t);
    const k=live?live.level:SH.g[group]*M*chaseK(i,uplights.length,t,level);
    lfSet(f,{c:col,k});
    if(k<.01)continue;
    // fascio nella direzione vera della luce; rivolta al pubblico: si vede la sorgente piu' forte
    const ab=aimBeam(project,f,f.z||0,H),pw=fixturePower(f);
    beam(g,p.x,p.y,ab.ang,ab.len,ab.wd,col,.22*k*pw*hz*(1-.6*ab.toward));lamp(g,p.x,p.y,10+18*ab.toward,col,.9*Math.min(1,k*pw));
    floorPool(g,project,ab.hit,col,.45*k*pw);addLit(f.x,f.y,f.z,col,k*pw,.5);
  }
  // truss fisso di sempre, solo se il progetto non ha americane sue
  g.globalCompositeOperation='source-over';g.strokeStyle='#30353f';g.lineWidth=1.5;
  if(!trusses().length){const trussL=project(-halfStage*.92,0,geom.trussHeight),trussR=project(halfStage*.92,0,geom.trussHeight);
  g.beginPath();g.moveTo(trussL.x,trussL.y);g.lineTo(trussR.x,trussR.y);
  g.moveTo(trussL.x,trussL.y+8);g.lineTo(trussR.x,trussR.y+8);
  for(let x=trussL.x;x<trussR.x;x+=12){g.moveTo(x,trussL.y);g.lineTo(x+6,trussL.y+8);g.lineTo(x+12,trussL.y)}g.stroke()}
  // teste mobili
  const n=headsF.length;ensureHeadPool(n);const heads=[];
  for(let i=0;i<n;i++){const f=headsF[i],h=SH.heads[i],p=h.T.c,pos=project(f.x,f.y,fixtureZ(f)),x=pos.x,y=pos.y,size=clamp(pos.scale*.7,8,18),live=outputOf(f);heads.push([x,y,h,p,size,live,f]);
    g.fillStyle='#1c2027';g.strokeStyle='#3a404c';g.lineWidth=1;
    g.beginPath();g.roundRect(x-size,y-size*.35,size*2,size*.7,2);g.fill();g.stroke();
    // corpo della testa: pan reale di DMX Master se c'e', come il fascio (prima ruotava
    // con la simulazione locale e non coincideva con il fascio)
    const realPan=live?.angles?.[0];
    g.save();g.translate(x,y);g.rotate(-(realPan??p[0])*.9);g.beginPath();g.roundRect(-size*.45,-size*.4,size*.9,size*.9,3);g.fill();g.stroke();g.restore()}
  g.globalCompositeOperation='lighter';
  // etichette feedback: se le teste sono vicine si sfalsano in altezza (una si', una no)
  const byX=heads.map(hd=>hd[0]).sort((a,b)=>a-b),minGap=byX.slice(1).reduce((m,v,i)=>Math.min(m,v-byX[i]),Infinity);
  for(const [x,y,h,p,size,live,hf] of heads){
    const feedback=live?.record,k=live?live.level:p[5]*SH.g.mh*M*(h.strobe?(((t/1000*13)%1)<.3?1:0):1);
    // con il feedback: colore e livello da rgb_out, posizione da pan/tilt
    // reali in gradi (nota 33), zoom e focus reali da dmx_live; il gobo arriva
    // come valore DMX grezzo, non come slot: fascio aperto
    const real=live?live.angles:null;
    const col=live?live.color:[p[2],p[3],p[4]],pan=real?real[0]:p[0],tl=real?real[1]:p[1],z=feedback?.zoom??p[6],soft=1-(feedback?.focus??p[7])*.5;
    lfSet(hf,{c:col,k,pan,tl,z});
    if(k>.01){
      if(feedback&&!real)lamp(g,x,y,size,col,.95*k);
      else{
        let ang,len,floorAt=null; if(tl>=0){ang=pan*1.15;len=H*(.42+.45*tl)}else{ang=Math.PI-pan*1.15;len=H*(.3+.4*-tl)}
        if(project.cam3d){   // stessa direzione della vista dal pubblico, ma nello spazio
          const hf=headsF[heads.findIndex(hd=>hd[0]===x&&hd[1]===y)],hz0=hf?fixtureZ(hf):geom.trussHeight,a=pan*1.15;
          let v=tl>=0?[Math.sin(a),.25+.6*tl,-Math.cos(a)*(.4+.6*tl)]:[Math.sin(a),.2,Math.cos(a)*(.4+.6*-tl)];const l=Math.hypot(...v);v=v.map(c=>c/l);
          let Lb=hz0*1.6;if(v[2]<-.05)Lb=Math.min(Lb,hz0/-v[2]);
          const q=project((hf?.x||0)+v[0]*Lb,(hf?.y||0)+v[1]*Lb,hz0+v[2]*Lb);ang=Math.atan2(q.x-x,q.y-y);len=Math.max(8,Math.hypot(q.x-x,q.y-y));
          if(v[2]<-.05)floorAt=q}
        const gobo=feedback?0:h.gobo,wd=len*(.035+z*.22), subs=gobo===3?[0,1,2].map(j=>[Math.sin(t*.0012+j*2.1)*.06,.35+.2*j,.7]):GOBO[gobo]||GOBO[0];
        for(const [o,wf,a] of subs)beam(g,x,y,ang+o*(.6+z*2.2),len,wd*wf*(.8+soft*.4),col,.42*k*hz*a);
        lamp(g,x,y,size,col,.95*k);addLit(hf.x,hf.y,fixtureZ(hf),col,k,.4);
        const ex=x+Math.sin(ang)*len,ey=y+Math.cos(ang)*len;
        if(floorAt){g.save();g.translate(floorAt.x,floorAt.y);g.scale(1,.32);glow(g,0,0,wd*1.1,col,.5*k);g.restore()}
        else if(!project.cam3d&&tl>=0&&ey>fb&&ey<ff+H*.05){g.save();g.translate(ex,ey);g.scale(1,.32);glow(g,0,0,wd*1.1,col,.5*k);g.restore()}
      }
    }
    if(feedback&&!PREVIEW_OVR&&!renderRec){   // nei video del Render niente scritte (17/11)
      // due righe corte e centrate: livello (o OFF) e posizione
      const l1=[feedback.sent?(feedback.intensity==null?'OUT':`${Math.round(feedback.intensity*100)}%`):'OFF',
        // ruota colori con slot senza colore nel catalogo: TD manda bianco (nota 34)
        feedback.colorSource==='unknown'?'col ?':null].filter(Boolean).join(' '),
        l2=[feedback.pan==null?null:`P${Math.round(feedback.pan)}`,feedback.tilt==null?null:`T${Math.round(feedback.tilt)}`].filter(Boolean).join(' ');
      g.save();g.globalCompositeOperation='source-over';g.font='9px JetBrains Mono, monospace';g.textAlign='center';
      const w=Math.max(g.measureText(l1).width,g.measureText(l2).width),dy=w+4>minGap&&byX.indexOf(x)%2?22:0;
      g.fillStyle='#dce4f2';g.shadowColor='#000';g.shadowBlur=3;g.fillText(l1,x,y+size+11+dy);if(l2)g.fillText(l2,x,y+size+21+dy);g.restore();
    }
  }
  // casse
  g.globalCompositeOperation='source-over';
  for(const f of speakers){
    const p=project(f.x,f.y,f.z),sx=clamp(p.x,W*.025,W*.975),sy=p.y,sw=clamp(W*.07*p.scale,.025*W,.085*W),sh=H*.07;
    g.fillStyle='#101216';g.strokeStyle='#2c313b';g.lineWidth=1;g.beginPath();g.roundRect(sx-sw/2,sy-sh/2,sw,sh,3);g.fill();g.stroke();
    g.strokeStyle='#1d2128';for(let i=1;i<4;i++){g.beginPath();g.moveTo(sx-sw*.4,sy-sh*.5+sh*i/4);g.lineTo(sx+sw*.4,sy-sh*.5+sh*i/4);g.stroke()}
    const rr=sh*.34;g.strokeStyle='#3a404c';g.lineWidth=2;g.beginPath();g.arc(sx,sy,rr,0,Math.PI*2);g.stroke();
    g.fillStyle='#181b21';g.beginPath();g.arc(sx,sy,rr*.35,0,Math.PI*2);g.fill();
  }
  const foh=geom.foh,fohP=project(foh.x,foh.y+foh.depth/2,.8),fohW=foh.width*fohP.scale,fohH=Math.max(6,H*.014);
  g.fillStyle='#111318';g.strokeStyle='#ffb23e';g.lineWidth=1.2;
  g.fillRect(fohP.x-fohW/2,fohP.y-fohH/2,fohW,fohH);g.strokeRect(fohP.x-fohW/2,fohP.y-fohH/2,fohW,fohH);
  for(const f of lasers){
    if(PREVIEW_OVR)break;   // anteprima di una scena: niente laser simulati
    const origin=project(f.x,f.y,fixtureZ(f)),spread=(f.spread||28)*Math.PI/180,base=(f.angle||0)*Math.PI/180;
    // collegata a un LaserCube che proietta: raggi veri dal gateway. Altrimenti (nessun
    // cubo, gateway assente, cubo spento o fermo) simulazione animata; lo stato del cubo
    // (puntino colorato) lo disegna drawRealLaser
    if(f.cube&&drawRealLaser(g,f,origin,fixtureZ(f),spread,base,depth*1.8,project)){lfSet(f,{p:laserPreviewPts(f.cube)});continue}
    // simulazione: la scena della timeline o del tablet, se c'e'; altrimenti il ventaglio di prova
    const sim=laserSimScene(f);
    if(sim&&sim!=='off'&&M>.02){const pts=laserSimPts(sim,t);drawLaserPts(g,f,origin,fixtureZ(f),spread,base,depth*1.8,project,pts,!!renderRec);lfSet(f,{p:pts})}
    else if(!sim)drawSimLaser(g,f,origin,fixtureZ(f),spread,base,depth*1.8,project,t,M);
    if(!f.cube){g.fillStyle='#ff365c';g.beginPath();g.arc(origin.x,origin.y,3,0,Math.PI*2);g.fill()}
  }
  // barre LED
  g.globalCompositeOperation='lighter';
  if(bars.length){const px=8,rigs=[...new Set(bars.map(f=>f.group||'ledbar'))].sort((a,b)=>(b==='ledbar')-(a==='ledbar'));
    for(let i=0;i<bars.length;i++){const f=bars[i],rig=f.group||'ledbar',rn=rigs.indexOf(rig),rk=SH.g[rig]??SH.g.ledbar;
      const live=outputOf(f),col=live?live.color:null,fixtureLevel=live?live.level:0;
      const span=f.w||(f.vertical?1:1.8),a=fixtureAim(f),h=a.aim*Math.PI/180;
      // orientamento: rivolta al pubblico i LED si vedono pieni, rivolta altrove se ne vede
      // il fianco o il retro (piu' scuri) e la luce va dove punta (fascio morbido)
      const ab=aimBeam(project,f,(f.z||0)+(f.vertical?span/2:0),H),vis=.18+.82*ab.toward;
      const ux=Math.cos(h),uy=-Math.sin(h); // asse di una barra orizzontale: perpendicolare alla direzione
      let kSum=0,cSum=null;const pxs=LF?[]:null;
      for(let j=0;j<px;j++){const idx=i*px+j,sim=live?null:tdRigSim(rig,t,i,bars.length),color=col||sim?.color||rigTint(chaseCol(SH.bar.c,idx,bars.length*px,t),rn),k=live?fixtureLevel:sim?sim.level:rk*M*chaseK(SH.chase===2?idx:i,SH.chase===2?bars.length*px:bars.length,t,level);
        kSum+=k;cSum=cSum||color;const kv=k*vis;if(pxs)pxs.push([color,k]);
        // in piedi (f.vertical): i pixel salgono da f.z verso l'alto, una colonna di luce
        if(f.vertical){const p=project(f.x,f.y,(f.z||0)+(j+.5)*span/px),x=p.x,y=p.y,hh=Math.max(1,p.zs*span/px-1);
          g.fillStyle=kv>.02?rgba(color,1,kv):'#15171c';g.fillRect(x-2,y-hh/2,4,hh);
          if(kv>.02)lamp(g,x,y,10,color,.5*kv);continue}
        const o=(j+.5-px/2)*span/px,p=project(f.x+ux*o,f.y+uy*o,f.z),x=p.x,y=p.y,sw=Math.max(1,p.scale*span/px*Math.abs(ux)-1);
        g.fillStyle=kv>.02?rgba(color,1,kv):'#15171c';g.fillRect(x-sw/2,y-2,Math.max(2,sw),4);
        if(kv>.02)lamp(g,x,y,10,color,.5*kv)}
      const kAvg=kSum/px,pw=fixturePower(f);if(pxs)lfSet(f,{px:pxs});
      if(kAvg>.02&&ab.toward<.9)beam(g,ab.p.x,ab.p.y,ab.ang,ab.len,ab.wd+ab.p.zs*span*.25,cSum,.16*kAvg*pw*hz*(1-ab.toward));
      floorPool(g,project,ab.hit,cSum,.35*kAvg*pw);addLit(f.x,f.y,(f.z||0)+(f.vertical?span/2:0),cSum,kAvg*pw*vis,f.vertical?.35:span*.4);
    }
  }
  // pubblico e blinder
  const bl=SH.g.blinder*(SH.blackout?0:1);
  if(bl>.01||blinderF.some(f=>outputOf(f)?.record.sent)){
    for(const f of blinderF){const live=outputOf(f),actual=live?live.level:bl;
      lfSet(f,{c:live?live.color:[1,.85,.6],k:actual});
      if(actual<=.01)continue;
      const ab=aimBeam(project,f,f.z||0,H),c=live?live.color:[1,.85,.6],pw=fixturePower(f);
      lamp(g,ab.p.x,ab.p.y,Math.max(12,ab.p.scale*1.5)*(.5+.5*ab.toward),c,.55*Math.min(1,actual*pw)*(.3+.7*ab.toward));
      if(ab.toward<.9)beam(g,ab.p.x,ab.p.y,ab.ang,ab.len,ab.wd,c,.25*actual*pw*(1-ab.toward));
      floorPool(g,project,ab.hit,c,.4*actual*pw);addLit(f.x,f.y,f.z,c,actual*pw,.6)}
    if(!blinderF.length)glow(g,W/2,H*1.05,W*.7,[1,.85,.6],.55*bl);
  }
  g.globalCompositeOperation='source-over';
  // pavimento lucido: ogni luce si specchia sotto il palco (z -> -z), riflesso allungato
  // e limitato al palco. stage.floorGloss 0 = opaco, 1 = specchio (di partenza 0,5)
  const gloss=clamp(geom.floorGloss??.5,0,1);
  if(gloss>.01&&lit.length&&M>.01){
    g.save();g.beginPath();g.moveTo(frontL.x,frontL.y);g.lineTo(frontR.x,frontR.y);g.lineTo(rearR.x,rearR.y);g.lineTo(rearL.x,rearL.y);g.closePath();g.clip();
    g.globalCompositeOperation='lighter';
    for(const l of lit){if(l.z<.05||l.y<0||l.y>depth)continue;
      const m=project(l.x,l.y,-l.z),base=project(l.x,l.y,0),rx=Math.max(6,l.r*base.scale),ry=Math.max(rx*1.6,Math.abs(m.y-base.y)*.6);
      g.save();g.translate(m.x,(m.y+base.y)/2);g.scale(1,ry/rx);glow(g,0,0,rx,l.col,.22*gloss*l.k);g.restore()}
    g.restore();
  }
  // nebbia: con l'haze alto, nuvole morbide che girano piano, col colore medio delle luci accese
  if(hz>.5&&lit.length&&M>.01){
    const sum=[0,0,0];let kk=0;for(const l of lit){l.col.forEach((v,i)=>sum[i]+=v*l.k);kk+=l.k}
    const avgc=sum.map(v=>v/Math.max(.001,kk)),mx=Math.max(...avgc)||1,col=avgc.map(v=>v/mx),a=.04*(hz-.5)*2*Math.min(1,kk/4)*M;
    g.save();g.globalCompositeOperation='lighter';
    for(let i=0;i<6;i++){const ph=t*.00003*(1+i*.31)+i*1.7,cx=W*(.5+.38*Math.sin(ph)),cy=H*(.42+.16*Math.cos(ph*1.3+i));glow(g,cx,cy,W*(.22+.05*i),col,a)}
    g.restore();
  }
  const audience=geom.audience,seatCols=12,seatRows=4;
  for(let row=0;row<seatRows;row++)for(let col=0;col<seatCols;col++){
    const xw=audience.x-audience.width/2+(col+.5)*audience.width/seatCols;
    const yw=audience.y+(row+.5)*audience.depth/seatRows,p=project(xw,yw,0),x=p.x,y=p.y,r=clamp(H*.003,1,3),idx=row*seatCols+col;
    g.fillStyle='#020203';g.beginPath();g.arc(x,y,r,0,Math.PI*2);g.fill();g.beginPath();g.ellipse(x,y+r*2.4,r*2,r*1.6,0,0,Math.PI*2);g.fill();
    if(showPlaying&&level>.75&&hash(idx,Math.floor(t/400))>.8){g.strokeStyle='#020203';g.lineWidth=4;g.beginPath();g.moveTo(x+r,y+r);g.lineTo(x+r*2,y-r*2.5);g.stroke()}
    g.strokeStyle=rgba(bl>.05?[1,.9,.75]:fw,bl>.05?.6*bl:.3*fk);g.lineWidth=1.2;g.beginPath();g.arc(x,y,r,Math.PI*1.1,Math.PI*1.9);g.stroke();
  }
  lfEnd(t,level);
}
// Stato di interazione della Pianta per widget id -- MAI dentro l'oggetto
// w stesso: w vive in L (salvato via JSON.stringify), hits/proj/selFix sono
// usa-e-getta (ricalcolati ogni frame, legati solo a questa sessione).
const _stageUI={};
function plotProjection(W,H,stage,fixtures){
  const xs=[-stage.width/2-2,stage.width/2+2],ys=[-1,stage.depth+1];
  for(const area of [stage.audience,stage.foh]){
    xs.push(area.x-area.width/2-1,area.x+area.width/2+1);
    ys.push(area.y-1,area.y+area.depth+1);
  }
  {const v=venueRect(stage);xs.push(v.x0,v.x0+v.width);ys.push(v.y0,v.y0+v.depth)} // la sala intera nella vista
  // e la planimetria, tranne mentre la si trascina (la vista resta ferma)
  if(planEdit?.mode!=='move'){const b=planBounds(stage.plan);if(b){xs.push(b.x0,b.x0+b.w);ys.push(b.y0,b.y0+b.h)}}
  for(const f of fixtures){xs.push(f.x-1,f.x+1);ys.push(f.y-1,f.y+1)}
  for(const f of tdFixtures())if(Number.isFinite(f.x)&&Number.isFinite(f.y)){xs.push(f.x-1,f.x+1);ys.push(f.y-1,f.y+1)}
  const minX=Math.min(...xs),maxX=Math.max(...xs),minY=Math.min(...ys),maxY=Math.max(...ys);
  const s=Math.max(.1,Math.min((W-28)/(maxX-minX),(H-48)/(maxY-minY)));
  return{s,cx:W/2,oy:24-minY*s,minX,maxX,minY,maxY};
}
function drawPlot(g,W,H,t,w){
  g.globalCompositeOperation='source-over';g.fillStyle='#0b0d11';g.fillRect(0,0,W,H);
  const geom=L.stage;
  const sproj=plotProjection(W,H,geom,L.fixtures||[]);
  // vista del tablet (zoom e spostamento, 61-stage-fixtures.js): punto = base * z + (x, y)
  if(w){const v=stageViewOf(w);sproj.s*=v.z;sproj.cx=sproj.cx*v.z+v.x;sproj.oy=sproj.oy*v.z+v.y}
  const{s,cx,oy}=sproj;
  const ui=w&&(_stageUI[w.id]||(_stageUI[w.id]={}));
  if(ui)ui.proj=sproj;
  g.strokeStyle='#161a20';g.lineWidth=1;
  const gx=((cx%s)+s)%s,gy=((oy%s)+s)%s;
  for(let x=gx;x<W;x+=s){g.beginPath();g.moveTo(x,0);g.lineTo(x,H);g.stroke()}
  for(let y=gy;y<H;y+=s){g.beginPath();g.moveTo(0,y);g.lineTo(W,y);g.stroke()}
  const X=m=>cx+m*s,Y=m=>oy+m*s;
  const txt=(t,x,y,c='#868e9b',al='center',sz=10)=>{g.fillStyle=c;g.font=`${sz*(W>700?1.1:1)}px JetBrains Mono, monospace`;g.textAlign=al;g.fillText(t,x,y)};
  const stageX=-geom.width/2,stageY=0,stageW=geom.width,stageD=geom.depth;
  const drawArea=(area,label,color)=>{
    const left=X(area.x-area.width/2),top=Y(area.y);
    g.fillStyle=color+'18';g.strokeStyle=color;g.lineWidth=1.2;g.setLineDash([4,3]);
    g.fillRect(left,top,area.width*s,area.depth*s);g.strokeRect(left,top,area.width*s,area.depth*s);g.setLineDash([]);
    txt(label,left+5,top+13,color,'left',9);
  };
  drawPlanPlot(g,X,Y,s);
  drawVenuePlot(g,X,Y,s,txt);
  drawArea(geom.audience,'PLATEA','#7b8493');
  drawArea(geom.foh,'FOH','#ffb23e');
  // con la planimetria sotto il palco e' trasparente: si vede dove cade nel locale
  g.fillStyle=planBounds(geom.plan)?'rgba(18,21,26,.3)':'#12151a';g.strokeStyle=planBounds(geom.plan)?'#00ffcc':'#4a515e';g.lineWidth=1.5;
  g.fillRect(X(stageX),Y(stageY),stageW*s,stageD*s);g.strokeRect(X(stageX),Y(stageY),stageW*s,stageD*s);
  txt(`PALCO ${stageW.toFixed(1)} × ${stageD.toFixed(1)} m · quota ${geom.floorHeight.toFixed(1)} m`,X(stageX)+5,Y(stageY)+14,'#5d6573','left');
  g.strokeStyle='#5d6573';g.lineWidth=1;g.beginPath();g.moveTo(X(stageX),Y(stageD+.35));g.lineTo(X(-stageX),Y(stageD+.35));g.stroke();
  txt(`${stageW.toFixed(2)} m`,cx,Y(stageD+.35)-4,'#868e9b');
  const trussY=stageD*.25;
  if(!trusses().length){g.setLineDash([5,4]);g.strokeStyle='#6b7280';g.beginPath();g.moveTo(X(stageX*.92),Y(trussY));g.lineTo(X(-stageX*.92),Y(trussY));g.stroke();g.setLineDash([]);
  txt(`TRUSS +${geom.trussHeight.toFixed(1)} m`,X(-stageX*.92),Y(trussY)-3,'#5d6573','left',9)}
  // Fixture già in TD, non create da Plancia -- SOLO LETTURA (tratteggio
  // grigio, nessun drag/edit): evita di ricrearle per sbaglio (vedi
  // tdFixtures()). Posizione reale (x/y pubblicati da TD).
  const tdHits=[];
  for(const tf of tdFixtures()){
    if(typeof tf.x!=='number'||typeof tf.y!=='number')continue;
    const x=X(tf.x),y=Y(tf.y),r=s*.24;
    g.globalAlpha=.55;g.setLineDash([3,3]);g.strokeStyle='#5d6573';g.lineWidth=1.3;
    g.beginPath();g.arc(x,y,r,0,Math.PI*2);g.stroke();g.setLineDash([]);g.globalAlpha=1;
    txt((tf.name||'TD '+tf.id)+' (TD)',x,y-r-6,'#5d6573',undefined,9);
    tdHits.push({tf,x,y,r:Math.max(r,s*.35)});
  }
  if(ui)ui.tdHits=tdHits;
  // fixture vere (patch editabile) -- ogni fixture ha una posizione propria
  // in L.fixtures, non piu' un conteggio con disposizione automatica.
  const hits=[],sel=ui&&ui.selFix;
  // blocco impilato (stesso blocco, stesso punto: colonna di barre in piedi): un segno e un'etichetta sola
  const stacked=new Map();for(const f of (L.fixtures||[]))if(f.block){const k=f.block+'@'+(+f.x||0).toFixed(2)+','+(+f.y||0).toFixed(2);stacked.set(k,[...(stacked.get(k)||[]),f])}
  const stackOf=f=>f.block?stacked.get(f.block+'@'+(+f.x||0).toFixed(2)+','+(+f.y||0).toFixed(2)):null;
  for(const f of (L.fixtures||[])){
    const st=stackOf(f);if(st&&st.length>1&&st[0]!==f)continue;   // gia' disegnata col primo del blocco
    const x=X(f.x),y=Y(f.y),col=FIX_COLOR[f.type]||'#c9ced8',r=s*.26,on=f.enabled!==false;
    g.globalAlpha=on?1:.35;
    if(f.type==='wall'){
      // lunghezza vera (f.w, metri) + rotazione in pianta; l'altezza
      // (f.h) non ha una dimensione visiva in una pianta vista dall'alto
      // -- mostrata solo nell'etichetta, conta per il Render.
      const ww=(f.w||6)*s,hh=.3*s;
      g.save();g.translate(x,y);g.rotate((f.rot||0)*Math.PI/180);
      g.fillStyle=col+'40';g.fillRect(-ww/2,-hh/2,ww,hh);g.strokeStyle=col;g.lineWidth=f.id===sel?2.4:1.3;g.strokeRect(-ww/2,-hh/2,ww,hh);
      g.restore();
    }
    else if(f.type==='screen')drawScreenPlot(g,f,x,y,s,col,f.id===sel);
    else if(f.type==='projector')drawProjectorPlot(g,f,x,y,s,col,f.id===sel,X,Y);
    else if(f.type==='bar'&&f.vertical){g.fillStyle='#1c2027';g.strokeStyle=col;g.lineWidth=st?.some(x=>x.id===sel)?2.6:1.5;g.fillRect(x-s*.17,y-s*.17,s*.34,s*.34);g.strokeRect(x-s*.17,y-s*.17,s*.34,s*.34);
      g.fillStyle=col;g.fillRect(x-s*.06,y-s*.06,s*.12,s*.12)}
    else if(f.type==='bar'){const bl=(f.w||1.8)*s;g.save();g.translate(x,y);g.rotate(-fixtureAim(f).aim*Math.PI/180);g.fillStyle=col;g.fillRect(-bl/2,-.08*s,bl,.16*s);g.restore()}
    else if(isStruct(f))drawStructPlot(g,f,x,y,s,col,f.id===sel||!!ui?.sel?.has(f.id));
    else if(f.type==='speaker'){g.fillStyle='#1b1f26';g.strokeStyle=col;g.lineWidth=1.2;g.fillRect(x-s*.32,y-s*.4,s*.64,s*.8);g.strokeRect(x-s*.32,y-s*.4,s*.64,s*.8)}
    else{g.fillStyle='#1c2027';g.strokeStyle=col;g.lineWidth=f.id===sel?2.6:1.3;g.beginPath();g.arc(x,y,r,0,Math.PI*2);g.fill();g.stroke();
      g.fillStyle=col;g.beginPath();g.arc(x,y,r*.4,0,Math.PI*2);g.fill()}
    // direzione della luce (PAR, barre, blinder): freccia; tratteggiata con ? se non impostata
    if(AIM_TYPES.has(f.type)){const a=fixtureAim(f),h=a.aim*Math.PI/180,flat=Math.cos(a.pitch*Math.PI/180),len=s*(.25+.55*flat),dx=Math.sin(h),dy=Math.cos(h);
      const x0=x+dx*s*.2,y0=y+dy*s*.2,x1=x0+dx*len,y1=y0+dy*len;g.save();g.strokeStyle=a.set?'#00ffcc':'#868e9b';g.fillStyle=g.strokeStyle;g.lineWidth=1.4;if(!a.set)g.setLineDash([3,3]);
      if(len>s*.3){g.beginPath();g.moveTo(x0,y0);g.lineTo(x1,y1);g.stroke();g.setLineDash([]);g.beginPath();g.moveTo(x1,y1);g.lineTo(x1-dx*6+dy*4,y1-dy*6-dx*4);g.lineTo(x1-dx*6-dy*4,y1-dy*6+dx*4);g.closePath();g.fill()}
      if(a.pitch>30){g.setLineDash([]);g.beginPath();g.arc(x,y,s*.3,0,Math.PI*2);g.stroke();g.font='9px JetBrains Mono, monospace';g.textAlign='center';g.fillText(a.pitch>=80?'su':'↗'+Math.round(a.pitch),x+s*.42,y-s*.3)}
      if(!a.set){g.font='bold 10px JetBrains Mono, monospace';g.textAlign='center';g.fillText('?',x1+dx*7,y1+dy*7+3)}g.restore()}
    // selezione multipla (editor oggetti): anello tratteggiato
    if(ui?.sel?.size&&(st&&st.length>1?st.some(x=>ui.sel.has(x.id)):ui.sel.has(f.id))){g.save();g.strokeStyle='#00ffcc';g.lineWidth=1.6;g.setLineDash([4,3]);g.beginPath();g.arc(x,y,Math.max(r,s*.3)+8,0,Math.PI*2);g.stroke();g.restore()}
    if(f.id===sel&&f.type!=='wall'&&f.type!=='screen'){g.strokeStyle='#00ffcc';g.lineWidth=1.5;g.beginPath();g.arc(x,y,r+5,0,Math.PI*2);g.stroke()}
    g.globalAlpha=1;
    const flat=f.type==='wall'||f.type==='screen'||isStruct(f),labelR=flat?.18*s:r,fw=f.w||(f.type==='wall'?6:5),fh=f.h||(f.type==='wall'?3.5:2.8);
    if(st&&st.length>1){const a=st.map(x=>x.address).sort((p,q)=>p-q);txt(`${f.block} · ${st.length}×`,x,y-labelR-6,'#e9ebef');txt(`${f.universe}.${String(a[0]).padStart(3,'0')}–${String(a[a.length-1]).padStart(3,'0')}`,x,y+r+12,'#5d6573')}
    else{txt(isStruct(f)?structLabel(f):flat?`${f.name} · ${fw}×${fh}m`:f.type==='projector'&&projectorInfo(f)?`${f.name} · ${projectorInfo(f).dist.toFixed(1)} m`:f.name,x,y-labelR-6,'#e9ebef');
    if(FIX_TYPES[f.type].ch)txt(f.universe+'.'+String(f.address).padStart(3,'0'),x,y+r+12,'#5d6573')}
    if(f.type==='laser'&&f.cube){const c=laserCubeState(f.cube);txt(`${f.cube} · ${laserStateText(c)}`,x,y+r+12,laserStateColor(c))}
    hits.push({f,x,y,r:flat?Math.max(fw*s/2,s*.4):Math.max(r,s*.4)});
  }
  if(ui)ui.hits=hits;
  // legenda patch (conteggi reali, non piu' da L.rig)
  const cnt=fixCounts();
  // canali dal modello di ogni fixture (es. iSpot 22 ch), non da quello di default del tipo
  const fpOf=k=>{const v=[...new Set((L.fixtures||[]).filter(f=>f.type===k).map(f=>footprintFor(f)))].sort((a,b)=>a-b);return v.length>1?`${v[0]}–${v[v.length-1]}`:v[0]};
  const lg=Object.entries(FIX_TYPES).filter(([k,ft])=>cnt[k]&&ft.ch).map(([k,ft])=>[`${ft.label} ×${cnt[k]}`,fpOf(k)+' ch']);
  const lx=10,ly=H-10-Math.max(1,lg.length)*14;
  // Testo corto apposta: visto dal vivo (screenshot Playwright) che la
  // versione lunga di prima si sovrapponeva al marcatore FOH, disegnato
  // su questa stessa fascia verticale del palco.
  txt('Trascina=sposta · tocca=proprietà · Shift o ⬚=selezione · vuoto=aggiungi',lx,ly-8,'#e9ebef','left',9);
  lg.forEach((r,i)=>{txt(r[0],lx,ly+10+i*14,'#c9ced8','left');txt(r[1],lx+s*3.4,ly+10+i*14,'#868e9b','left')});
  if(ui?.box){const bx=ui.box;g.save();g.fillStyle='rgba(0,255,204,.08)';g.strokeStyle='#00ffcc';g.setLineDash([5,4]);g.lineWidth=1;
    g.fillRect(Math.min(bx.x0,bx.x1),Math.min(bx.y0,bx.y1),Math.abs(bx.x1-bx.x0),Math.abs(bx.y1-bx.y0));g.strokeRect(Math.min(bx.x0,bx.x1),Math.min(bx.y0,bx.y1),Math.abs(bx.x1-bx.x0),Math.abs(bx.y1-bx.y0));g.restore()}
  drawPlanEdit(g,X,Y,W,txt);
}
