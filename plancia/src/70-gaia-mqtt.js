/* ---------- Gaia: MQTT su WebSocket, stesso schema di patchdeck.html / dmx.html / mixeraudio.html ---------- */
const GKEY='plancia.gaia.v1';
// video/videoPort: Plancia Video Service (NDI->WebRTC, PoC 2026-10-16),
// gira sempre sulla stessa macchina fisica (OPS/SILVERMINI2, li' dove
// vive TouchDesigner/PatchDeck) indipendentemente dal profilo di rete
// scelto in Plancia -- per questo e' lo stesso valore in entrambi.
const NET_DEFAULT={
  casa:{name:'Casa',broker:'192.168.1.142',wsPort:9001,fallback:'100.94.220.65',nodered:'192.168.1.142',noderedPort:1880,admin:'192.168.1.142',adminPort:8765,osc:'192.168.1.142',oscPort:9008,video:'192.168.1.240',videoPort:8788},
  ops:{name:'Portatile (OPS)',broker:'192.168.1.240',wsPort:19001,fallback:'',nodered:'192.168.1.240',noderedPort:1881,admin:'192.168.1.240',adminPort:1881,osc:'192.168.1.240',oscPort:9008,video:'192.168.1.240',videoPort:8788}};
let GC=Object.assign({on:true,stanza:'studio',profile:'casa',profiles:JSON.parse(JSON.stringify(NET_DEFAULT))},store.get(GKEY)||{});
if(GC.broker){GC.profiles.casa={...GC.profiles.casa,broker:GC.broker,wsPort:GC.port||9001,fallback:GC.fallback??''};delete GC.broker;delete GC.port;delete GC.fallback}   // migrazione dal formato precedente
for(const k in NET_DEFAULT)if(!GC.profiles[k])GC.profiles[k]=JSON.parse(JSON.stringify(NET_DEFAULT[k]));
// 16/12/2026: a casa Gaia e' il Node-RED del Core (con il tab Show), non piu' quello portatile di
// OPS sul .240:1881 (ora spento a casa). Migrazione una tantum di chi aveva ancora il vecchio valore.
{const c=GC.profiles.casa;if(c&&c.nodered==='192.168.1.240'&&+c.noderedPort===1881){c.nodered='192.168.1.142';c.noderedPort=1880;store.set(GKEY,GC)}}
if(!GC.profiles[GC.profile])GC.profile='casa';
// avvio da URL (kiosk, tablet): ?profilo=ops  oppure  ?broker=192.168.1.240&nodered=…&admin=…&osc=…&stanza=…
(()=>{try{const q=new URLSearchParams(location.search);if(!q.toString())return;
  if(q.get('profilo')&&GC.profiles[q.get('profilo')])GC.profile=q.get('profilo');
  const n=GC.profiles[GC.profile];[['broker','broker'],['nodered','nodered'],['admin','admin'],['osc','osc'],['ws','wsPort']].forEach(([a,b])=>{if(q.get(a))n[b]=b==='wsPort'?+q.get(a):q.get(a)});
  if(q.get('stanza'))GC.stanza=q.get('stanza');store.set(GKEY,GC)}catch{}})();
// Plancia aperta SU OPS (o sulla touring, stesso IP): la macchina non raggiunge se
// stessa sul proprio IP di LAN (WSL mirrored, porte pubblicate da Docker: broker
// 19001, Node-RED 1881), quindi la pagina restava in "simulazione" e ogni 10 s
// chiedeva a DMX Master l'uscita OSC (2026-10-28). Da localhost: localhost.
// Plancia aperta da un ALTRO indirizzo di OPS (hotspot di Windows 192.168.137.1,
// Tailscale): da li' l'IP di LAN puo' non essere raggiungibile, quindi i servizi
// di OPS si cercano allo stesso indirizzo da cui e' arrivata la pagina (il bridge
// della Plancia gira solo su OPS). Dalla LAN (.240) tutto invariato.
const OPS_LAN_IP='192.168.1.240';
const LOCAL_HOSTS=['localhost','127.0.0.1','::1','[::1]'];
// Il broker in Docker pero' non si vede da li': passa dal bridge della Plancia,
// stessa porta della pagina, percorso /mqtt (bridge.js, proxyMqtt).
function netLocalize(n,host=location.hostname,port=location.port){
  if(!host||host===OPS_LAN_IP)return n;
  const local=LOCAL_HOSTS.includes(host),o={...n};
  if(!local&&o.broker===OPS_LAN_IP){o.wsPort=+port||80;o.wsPath='/mqtt'}
  for(const k of local?['broker','nodered','admin']:['broker','nodered','admin','osc','video'])
    if(o[k]===OPS_LAN_IP)o[k]=local?'localhost':host;
  return o;
}
const net=()=>netLocalize(GC.profiles[GC.profile]||NET_DEFAULT.casa);
const videoGatewayUrl=()=>{const n=net();return n.video?`http://${n.video}:${n.videoPort||8788}`:null};
const bridgeCfg=()=>({type:'config',host:C.host,port:+C.port,gaiaHost:net().osc,gaiaPort:+net().oscPort,channels:C.oscChannels});
const G={client:null,ok:false,host:null,sim:false,nr:null,nrWs:null,nrOk:false,dirty:true,lastPaint:0,devices:{},pdm:{},pdThumb:{},tdState:{},dxm:{},dmx:{},levels:{},canvas:null,brain:null,dream:null,chat:[],chatV:0,lastSent:null,offSince:null,tdAutoSynced:false};
function tdHeadEntries(){
  const params=G.devices[dmxId()]?.params||{};
  const listed=Array.isArray(params.heads_list)?params.heads_list:Object.values(params.heads_list||{});
  const fixtures=Array.isArray(params.dmx_fixtures)?params.dmx_fixtures.filter(f=>
    ['heads','mh'].includes(String(f.group||'').toLowerCase())||String(f.group||'').toLowerCase().startsWith('heads_')||f.type==='mh'):[];
  const source=listed.length?listed:fixtures;
  const entries=source.map(h=>{
    const id=h.uid||(h.unit!=null?`u${h.unit}`:h.id!=null?`id:${h.id}`:h.name||h.key);
    if(id==null)return null;
    const aliases=[h.uid,h.key,h.name,h.unit,`u${h.unit}`,h.id,`id:${h.id}`].filter(x=>x!=null).map(String);
    return{id:String(id),label:String(h.name||`Testa ${h.unit??h.id??''}`),aliases};
  }).filter(Boolean);
  const matrix=G.dxm[dmxId()]||{},programmer=matrix.heads?.programmer||matrix.dmx_matrix?.heads?.programmer;
  const order=programmer?.order;
  if(!Array.isArray(order))return entries;
  return order.map(item=>{
    const token=String(item?.uid||item?.key||item?.name||item?.unit||item);
    return entries.find(h=>h.aliases.includes(token)||h.id===token);
  }).filter(Boolean);
}
// Selettori delle teste <- elenco delle teste di DMX Master. Il risultato sta nel
// layout CONDIVISO: lo scrive solo una pagina collegata a MQTT (in simulazione o
// scollegata avrebbe dati vecchi), e solo quando arrivano dati da TD (persist).
// Dal render() dopo un layout ricevuto dal server si aggiorna e basta: se due
// pagine non erano d'accordo, salvando ogni volta si rimbalzavano il layout
// all'infinito e ogni pagina si ricostruiva una volta al secondo (lampeggio di
// timeline e Render, 2026-10-29).
function syncHeadSelectors({persist=true}={}){
  if(!G.ok)return;
  const entries=tdHeadEntries();if(!entries.length)return;
  for(const w of allW()){
    if(w.type!=='scenes'||w.mode!=='head-select'||w.addr!=='/mh/select/heads')continue;
    const before=JSON.stringify([w.headValues,w.items,w.value,w.selectedHeads]);
    const selected=new Set(Array.isArray(w.selectedHeads)?w.selectedHeads:[]);
    if(!w._headsInitialized){
      if(Array.isArray(w._headSelectedIndices))entries.forEach((h,i)=>{if(w._headSelectedIndices[i])selected.add(h.id)});
      else if(!selected.size)entries.forEach(h=>selected.add(h.id));
      delete w._headSelectedIndices;w._headsInitialized=true;
    }
    w.headValues=entries.map(h=>h.id);
    w.items=entries.map(h=>h.label).join('\n');
    w.selectedHeads=w.headValues.filter(id=>selected.has(id));
    w.value=w.headValues.map(id=>selected.has(id)?1:0);
    if(before!==JSON.stringify([w.headValues,w.items,w.value,w.selectedHeads])){
      if(persist)save();
      if(page().widgets.includes(w))refresh(w);
    }
  }
}
function migrateLegacyHeadSelectors(){
  let changed=false;
  for(const w of allW()){
    if(w.type!=='scenes'||w.addr!=='/mh/select'||w.mode!=='multi')continue;
    const names=items(w);
    if(names.length!==8||!names.every((name,i)=>name===`MH ${i+1}`))continue;
    w._headSelectedIndices=Array.isArray(w.value)?w.value.slice():[];
    w.mode='head-select';w.addr='/mh/select/heads';w.items='';w.headValues=[];w.selectedHeads=[];w._headsInitialized=false;
    changed=true;
  }
  if(changed)save();
}
function migrateHeadPresetWidgets(){
  let changed=false;
  for(const p of L.pages||[]){
    const widgets=p.widgets||[];
    if(widgets.some(w=>w.type==='scenes'&&w.mode==='head-presets'))continue;
    const hasHeadSelector=widgets.some(w=>w.type==='scenes'&&(w.mode==='head-select'||w.addr==='/mh/select/heads'));
    const positions=widgets.find(w=>w.type==='scenes'&&w.addr==='/mh/position');
    if(!hasHeadSelector||!positions||positions.w<4)continue;
    const presetW=Math.max(2,Math.floor(positions.w/2));
    const originalW=positions.w;
    positions.w=originalW-presetW;
    positions.cols=Math.min(4,positions.cols||4);
    widgets.push(W('scenes',positions.x+positions.w,positions.y,presetW,positions.h,{
      label:'Preset PTZ',mode:'head-presets',headPresets:[],color:SWATCH[4]
    }));
    changed=true;
  }
  if(changed)save();
}
const MOOD_INKS={neutra:[0,255,204],calm:[80,230,190],stress:[255,115,85],social:[255,195,100],curiosity:[190,135,255]};
const MOOD_ALIAS={serena:'calm',sofferente:'stress',instabile:'stress',viva:'social',stabile:'neutra',neutrale:'neutra'};
const MOOD_IT={neutra:'Neutra',calm:'Calma',stress:'Stress',social:'Sociale',curiosity:'Curiosità'};
const DIMS=[['stress','Stress',1],['calm','Calma',1],['social','Socialità',1],['curiosity','Curiosità',1],['energy','Energia',100]];
const FAM_IT={patchdeck:'PatchDeck',mixeraudio:'Controller',dmx:'DMX V8',laser:'Laser'};

function gLoadLib(cb){
  if(window.mqtt)return cb();
  const add=(src,ok,ko)=>{const s=document.createElement('script');s.src=src;s.onload=ok;s.onerror=ko;document.head.appendChild(s)};
  add('vendor/mqtt.min.js',cb,()=>add('https://unpkg.com/mqtt@5.16.0/dist/mqtt.min.js',cb,()=>gSim()));
}
function gStart(){gStatus();nrConnect();if(!GC.on){gSim();return}gLoadLib(()=>gConnect(net().broker));setTimeout(()=>{if(!G.ok)gSim()},4500)}
function gConnect(host){
  try{G.client&&G.client.end(true)}catch{}
  G.client=null;G.host=host;G.ok=false;gStatus();
  if(!GC.on||!window.mqtt)return;
  let c;try{c=mqtt.connect(`ws://${host}:${net().wsPort}${host===net().broker?net().wsPath||'':''}`,{connectTimeout:4000,reconnectPeriod:3000})}catch{G.offSince=G.offSince??Date.now();return}
  G.client=c;
  c.on('connect',()=>{G.ok=true;G.offSince=null;if(G.sim)gSimOff();gStatus();
    mqttTopics().forEach(t=>c.subscribe(t))});   // i topic dichiarati con onMqtt (06-message-bus.js)
  const off=()=>{if(G.client!==c)return;G.ok=false;G.offSince=G.offSince??Date.now();gStatus()};
  c.on('offline',off);c.on('error',off);c.on('close',off);
  c.on('message',(t,raw)=>{if(!raw||!raw.length)return;let p;const s=raw.toString();try{p=JSON.parse(s)}catch{p=s}gIn(t,p)});
}
// fallback LAN <-> Tailscale solo dopo 10s consecutivi scollegati (non a ogni blip), come le pagine di Gaia
setInterval(()=>{const n=net();if(!GC.on||G.ok||G.offSince==null||!n.fallback||!window.mqtt)return;
  if(Date.now()-G.offSince>10000){G.offSince=Date.now();gConnect(G.host===n.broker?n.fallback:n.broker)}},2000);
setInterval(()=>{
  if(!G.ok||!G.client)return;
  const seq=++showClock.pingSeq,t0=now(),payload={from:showClock.id,n:seq,t0};
  showClock.pings.set(seq,{at:t0,t0});
  for(const[k,v]of showClock.pings)if(t0-v.at>30000)showClock.pings.delete(k);
  G.client.publish('gaia/show/clock/ping',JSON.stringify(payload));
  // rapporto sulla salute dell'orologio di questo tablet (pannello ⏱, 31-clock-health.js)
  G.client.publish('gaia/show/clock/report/'+showClock.id,JSON.stringify({...chReport(showClock.health,now(),{id:showClock.id,name:chDeviceName(),kind:'tablet'}),ts:Date.now()}));
},2000);
// Node-RED: WebSocket /gaia (stesso flusso della dashboard) — fonte di riserva per mood e pensieri se gaia/td/canvas tace
function nrConnect(){
  try{G.nrWs&&(G.nrWs.onclose=null,G.nrWs.close())}catch{}G.nrWs=null;G.nrOk=false;
  if(!GC.on||!net().nodered)return;const url=`ws://${net().nodered}:${net().noderedPort}/gaia`;let w;
  try{w=new WebSocket(url)}catch{return}G.nrWs=w;
  w.onopen=()=>{G.nrOk=true;G.dirty=true};
  w.onmessage=ev=>{let p;try{p=JSON.parse(ev.data)}catch{return}const d=p&&(p.payload||p);if(d&&(d.soul||d.thought)){G.nr=d;G.dirty=true}};
  w.onclose=()=>{if(G.nrWs!==w)return;G.nrOk=false;setTimeout(()=>{if(G.nrWs===w)nrConnect()},5000)};
}
function gStatus(){
  const p=$('#gconn');if(!p)return;p.classList.toggle('on',G.ok);p.classList.toggle('sim',!G.ok&&G.sim);
  // macchine in modalita' LiveShow (agent Windows, 8/12/2026: servizi non da show spenti)
  const live=G.ok?Object.entries(G.devices).filter(([,d])=>d?.liveshow?.on&&devAge(d)<180000).map(([id])=>id):[];
  p.classList.toggle('live',live.length>0);
  const full=(G.ok?`Gaia · ${net().name} · ${G.host}`:G.sim?'Gaia · simulazione':GC.on?'Gaia · offline':'Gaia · spenta')+(live.length?` · LIVE SHOW: ${live.join(', ')}`:'');
  $('#gconnTxt').textContent=G.ok?(live.length?'Gaia · LIVE SHOW':'Gaia'):full;p.title=full;
}
function gChat(who,text,room){
  text=String(text||'').trim();if(!text)return;
  const L0=G.lastSent;if(who==='voce'&&L0&&L0.text===text&&Date.now()-L0.ts<8000)return;   // eco del nostro stesso invio
  const last=G.chat[G.chat.length-1];if(last&&last.who===who&&last.text===text&&Date.now()-last.ts<4000)return;
  G.chat.push({who,text,room,ts:Date.now()});if(G.chat.length>40)G.chat.shift();G.chatV++;G.dirty=true;
}
function gPub(topic,obj){
  const body=JSON.stringify(obj);
  if(G.ok)G.client.publish(topic,body);else if(G.sim)simCmd(topic,obj);else return false;
  log('out',{address:'mqtt '+topic,args:[body.length>70?body.slice(0,70)+'…':body]});G.dirty=true;return true;
}
const devAge=d=>Date.now()-(d?.ts||d?._seen||0);
const devDot=d=>!d?'':devAge(d)<180000?'on':devAge(d)<1800000?'idle':'';
// ---- stato di DMX Master su piu' topic (nota TD 47) ----
// status "slim" = heartbeat; modelli, patch, scene e teste su topic retained con rev.
// I loro params si fondono in G.devices[id].params: tutto il resto della Plancia
// continua a leggere tdParams() come prima. Senza i topic nuovi vale lo status pieno.
const TD_STATE_TOPICS=['dmx_catalog','dmx_patch','show_scenes','heads_state','audio_devices','heads_motion','dmx_effects','dmx_chase','dmx_rig_config','dmx_palettes'];
function mergeTdState(id){
  const d=G.devices[id],st=G.tdState[id];if(!d||!st)return;
  d.params=d.params||{};for(const s of Object.values(st))Object.assign(d.params,s.params);
}
const tdParamsBefore=id=>{const q=G.devices[id]?.params;return{cues:JSON.stringify(q?.show_cues),scenes:JSON.stringify(q?.show_scene_catalog)}};
function tdParamsChanged(id,old){
  if(id!==dmxId())return;
  const p=G.devices[id];
  // reimport automatico della patch di TD all'apertura, ma MAI sopra
  // fixture della Pianta non ancora mandate (palco AI, fixture nuove):
  // le cancellerebbe dal layout condiviso al primo tablet che si apre
  if(!G.tdAutoSynced&&Array.isArray(p.params?.dmx_fixtures)){G.tdAutoSynced=true;
    const pending=(L.fixtures||[]).filter(f=>FIX_TYPES[f.type]?.ch&&!f._synced).length;
    if(pending)showInfo(`Pianta con ${pending} fixture non ancora mandate a DMX Master: non la reimporto da TD (⇩ TD per farlo a mano).`);
    else{const local=(L.fixtures||[]).filter(f=>FIX_TYPES[f.type]?.ch),diff=tdPatchDiff(local,p.params.dmx_fixtures);
      if(local.length&&(diff.missing.length||diff.extra.length))showInfo(`La patch di DMX Master è diversa dalla Pianta (${diff.missing.length} luci mancano in TD, ${diff.extra.length} ci sono solo in TD): non la reimporto da sola. ⇩ TD la importa, ⇪ TD manda la Pianta.`);
      else importFromTD(true)}}
  syncHeadSelectors();
  if(old.cues!==JSON.stringify(p.params?.show_cues))refreshShowTimelines();
  if(old.scenes!==JSON.stringify(p.params?.show_scene_catalog))refreshTdSceneWidgets();
  syncGroupFadersFromTD(p.params||{});
}
// Fader dei gruppi (/dmx/group/<g>) dal livello vero di DMX Master (30/11): un fader poteva
// dire 1,00 con il gruppo a 0 in TD (scena richiamata, TD riaperto) e le teste restavano
// spente senza capire perche'. front/back = dmx_a/b_level, teste = heads_level, gli altri
// dmx_<g>_level. Un fader toccato negli ultimi 2 s non si muove: comanda chi lo sta usando.
function groupLevelParam(g){const b=(L.groups||[]).find(x=>x.group===g)?.bind||{front:'rig_a',back:'rig_b',mh:'heads'}[g];
  return b==='rig_a'?'dmx_a_level':b==='rig_b'?'dmx_b_level':b==='heads'?'heads_level':`dmx_${g}_level`}
// Solo quando il valore di TD CAMBIA: lo status di TD non si ripubblica dopo un fader mosso via
// OSC, e rileggere lo stesso valore vecchio a ogni aggiornamento riportava indietro il fader.
const GF_SEEN={};
function syncGroupFadersFromTD(params){
  const fresh={};
  for(const pg of L.pages||[])for(const w of pg.widgets){
    if(!String(w.addr||'').startsWith('/dmx/group/')||w.type!=='fader')continue;
    const g=w.addr.slice(11),k=groupLevelParam(g),v=+params[k];if(!Number.isFinite(v))continue;
    if(!(k in fresh))fresh[k]=GF_SEEN[k]!==v;   // tutti i fader dello stesso gruppo vedono lo stesso cambio
    GF_SEEN[k]=v;if(!fresh[k])continue;
    if(Date.now()-(SH.gAt?.[g]||0)<2000)continue;
    const n=clamp((v-(+w.min||0))/((+w.max||1)-(+w.min||0)||1));
    if(Math.abs((+w.value||0)-n)<.004)continue;
    w.value=n;SH.g[g]=v;const el=elOf(w.id);if(el)paint(el,w);
  }
}
function gFam(id,d){if(d?.family)return d.family;if(G.pdm[id])return'patchdeck';if(G.dxm[id])return'dmx';if(/controller|mixer/i.test(id+' '+(d?.name||'')))return'mixeraudio';return d?.role||''}
function devIds(fam){
  const ids=new Set([...Object.keys(G.devices),...(fam==='patchdeck'?Object.keys(G.pdm):[]),...(fam==='dmx'?Object.keys(G.dxm):[])]);
  return[...ids].filter(id=>!fam||gFam(id,G.devices[id])===fam).sort(devOrder);
}
// Ordine STABILE dei device (2026-10-27): prima ordinava per "status piu' recente",
// e con due DMX (DMX Master td-dmx-win, status ogni 30 s, e PD_DMX td-pddmx-win
// sul PC di PatchDeck, ogni 10 s) il "primo" cambiava a ogni status: pannello,
// palette e comandi saltavano da uno all'altro. Ora: online prima (status < 2 min),
// poi il piu' completo (piu' rig, piu' parametri), poi per id.
const devWeight=id=>Object.keys(G.dxm[id]?.rigs||{}).length*1000+Object.keys(G.devices[id]?.params||{}).length;
const devOrder=(a,b)=>(devAge(G.devices[a])<120000?0:1)-(devAge(G.devices[b])<120000?0:1)||devWeight(b)-devWeight(a)||a.localeCompare(b);
const pickDev=(w,fam)=>(w.device&&(G.devices[w.device]||G.pdm[w.device]||G.dxm[w.device]))?w.device:(devIds(fam)[0]||null);
const pickRoom=w=>(w.stanza&&G.dmx[w.stanza])?w.stanza:(Object.keys(G.dmx).sort()[0]||null);
const devCmd=(id,o)=>id&&gPub(`gaia/device/${id}/command`,o);
function moodOf(){
  const s=G.canvas?.soul||G.brain?.soul||G.nr?.soul||G.brain||{};const raw=s.mood||'neutra';const key=MOOD_ALIAS[raw]||(MOOD_INKS[raw]?raw:'neutra');
  const m=s.mood_rgb;const rgb=m&&m.r!=null?[m.r,m.g,m.b]:MOOD_INKS[key];
  return{s,key,label:MOOD_IT[key]||raw,rgb:rgb.map(v=>v/255),hex:hex(rgb.map(v=>v/255))};
}
function nudge(dim,d){
  if(G.ok||G.sim)gPub('gaia/touchdesigner/mood/'+dim,d);   // = /gaia/td/mood/<dim> via osc_bridge sul Core
  else emit({type:'osc',address:'/gaia/td/mood/'+dim,args:[d]});   // senza broker: OSC dal bridge di Plancia verso la 9008 di Gaia
}
// 24/12: la chat parla con la conversazione vera di Gaia (Node-RED POST /gaia/chat, via il bridge:
// Ollama col contesto della casa, azioni, voce dalle casse del Core). Prima andava sui comandi vocali
// (gaia/voice/command), che capiscono solo parole chiave: "ciao" -> "Non ho capito".
// In simulazione, o senza Node-RED nel profilo, resta il comando vocale di prima.
function gSay(text){
  text=text.trim();if(!text)return;
  const n=net();
  if(G.sim||!n.nodered){
    const o={text,stanza:GC.stanza,ts:Date.now()};
    if(!gPub(`gaia/voice/command/${GC.stanza}`,o)){gChat('gaia','Non sono collegata: imposta il broker di Gaia in ⋯ → Gaia.');return}
    G.lastSent={text,ts:Date.now()};G.chat.push({who:'tu',text,room:GC.stanza,ts:Date.now()});G.chatV++;
    return;
  }
  G.lastSent={text,ts:Date.now()};G.chat.push({who:'tu',text,room:GC.stanza,ts:Date.now()});G.chatV++;G.gaiaBusy=(G.gaiaBusy||0)+1;G.dirty=true;
  fetch('/api/gaia/chat',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({host:n.nodered,port:+n.noderedPort||1880,text,stanza:GC.stanza,voce:typeof GV==='object'?GV.mode:undefined})})
    .then(r=>r.json().catch(()=>({ok:false,error:'risposta non valida'})))
    .then(o=>{if(o.ok){gChat('gaia',o.message,GC.stanza);const m=G.chat[G.chat.length-1];if(m&&m.who==='gaia'&&typeof gvSpeak==='function'){m.voce=true;gvSpeak(o.message)}}else gChat('gaia','('+(o.error||'Gaia non risponde')+')',GC.stanza)},
      e=>gChat('gaia','(Plancia: il bridge non risponde, '+e.message+')',GC.stanza))
    .finally(()=>{G.gaiaBusy=Math.max(0,(G.gaiaBusy||1)-1);G.dirty=true});
}

/* parametri di un device: matrice reale se c'è (fx_params PatchDeck, dmx_matrix piatta o multi-rig), altrimenti i valori in status */
function devParams(id){
  const d=G.devices[id]||{},out=[],seen=new Set();
  const fx=G.pdm[id]?.fx_params||{};
  for(const[n,m]of Object.entries(fx)){seen.add(n);out.push({n,label:m.label||n.replace(/_/g,' '),min:typeof m.min==='number'?m.min:0,max:typeof m.max==='number'?m.max:1})}
  const dm=G.dxm[id];
  // Quick patch del rig (nota TD 38): scriverli RISCRIVE l'intero gruppo
  // come blocco consecutivo e puo' sovrapporlo ad altre fixture. Con la
  // patch per fixture (Pianta) non vanno mai offerti come controlli.
  for(const[rig]of Object.entries(dm?.rigs||{}))for(const q of DMX_QUICK_PATCH)seen.add(`dmx_${rig}_${q}`);
  // anche le teste: heads_start_address / heads_output_port / heads_profile
  for(const n of Object.keys(d.params||{}))if(/^(dmx_.+|heads)_(fixture_count|start_address|output_port|fixture_profile|profile)$/.test(n))seen.add(n);
  const addDx=(params,rig)=>{for(const[n0,m]of Object.entries(params||{})){const n=rig?n0.replace(/^dmx_/,`dmx_${rig}_`):n0;if(seen.has(n))continue;seen.add(n);
    const lab=(rig?rig.toUpperCase()+' · ':'')+n0.replace(/^dmx_/,'').replace(/_/g,' ');
    if(Array.isArray(m.options))out.push({n,label:lab,options:m.options,...(Array.isArray(m.labels)?{labels:m.labels}:{})});
    else if(m.type==='bool'||m.type==='toggle')out.push({n,label:lab,options:[0,1],labels:['off','on']});
    else{const r=m.range||[m.min??0,m.max??1];out.push({n,label:lab,min:+r[0],max:+r[1]})}}};
  if(dm?.rigs)for(const[rig,r]of Object.entries(dm.rigs))addDx(r.params,rig);else if(dm)addDx(dm.params,null);
  // sorgenti audio A/B (TD/Win-PD 6): tipo, mittente, driver e scheda sono enum
  // solo qui, nello status sono stringhe e senza questo non comparivano
  for(const s of Object.values(dm?.audio?.sources||{}))addDx(s.params,null);
  for(const[n,v]of Object.entries(d.params||{}))if(!seen.has(n)&&typeof v==='number'){seen.add(n);out.push({n,label:n.replace(/_/g,' '),min:0,max:Math.max(1,Math.abs(v)>1?Math.ceil(Math.abs(v)):1)})}
  return out;
}
function devServices(id){
  const d=G.devices[id]||{},pm=G.pdm[id]?.services||{},dm=G.dxm[id];
  let keys=Object.keys(d.services||{});
  if(dm?.rigs)for(const[rig,r]of Object.entries(dm.rigs))for(const k of Object.keys(r.services||{}))keys.push(k.replace(/^dmx_/,`dmx_${rig}_`));
  else if(dm?.services)keys.push(...Object.keys(dm.services));
  // apply_fixture_profile = quick patch del rig (riscrive il profilo di
  // tutto il gruppo, nota TD 38): non offerto come pulsante
  return[...new Set(keys)].filter(k=>!['load_patch','deck_toggle'].includes(pm[k]?.kind)&&!/^dmx_.+_apply_fixture_profile$/.test(k)).sort();
}
const enumParams=id=>devParams(id).filter(p=>Array.isArray(p.options));
function tdEnumInfo(w){
  const devices=w.device?[w.device]:devIds('dmx');
  const id=devices.find(device=>!w.param||enumParams(device).some(p=>p.n===w.param))||devices[0]||null;
  const params=enumParams(id);
  const meta=w.param?params.find(p=>p.n===w.param):params.find(p=>/palette/i.test(p.n));
  return{id,meta,missing:!!w.param&&!meta,noPalette:!w.param&&!meta,value:meta?(G.devices[id]?.params||{})[meta.n]:undefined};
}
function paintTdEnum(el,w){
  const sc=el.querySelector('.sc'),info=tdEnumInfo(w);
  const opts=info.meta?.options||[],labels=info.meta?.labels||[];
  const sig=JSON.stringify([info.id,info.meta?.n,opts,labels]);
  if(sc._sig!==sig){
    sc._sig=sig;
    if(!info.meta||!opts.length)sc.innerHTML=`<p class="dv-empty">${info.missing?'Il parametro DMX V8 configurato non è più pubblicato.':info.meta?'Il parametro DMX V8 non pubblica opzioni.':info.noPalette?'DMX V8 non pubblica un parametro enum palette. Seleziona un parametro dall’ispettore.':'In attesa di un parametro enum DMX V8.'}</p>`;
    else{
      sc.style.gridTemplateColumns=`repeat(${colsOf(w,opts.length)},minmax(0,1fr))`;
      sc.innerHTML=opts.map((o,i)=>`<div class="si" data-i="${i}" data-opt="${esc(o)}" data-opt-type="${typeof o}" title="${esc(labels[i]??o)}"><span class="no">${String(i+1).padStart(2,'0')}</span><span class="nm">${esc(labels[i]??o)}</span><i class="chip"></i><i class="pal"></i></div>`).join('');
    }
  }
  // Colori veri (nota TD 37): la striscia in basso mostra i colori della
  // palette come li fa girare il rig (dmx_matrix ... dmx_palette.colors,
  // a scatti se "stepped"); "Custom" i 5 custom_color del rig, che
  // cambiano dal vivo. La palette attiva prende anche la tinta che il rig
  // sta emettendo adesso (dmx_output, media degli rgb_out del gruppo).
  const pp=String(info.meta?.n||''),params=G.devices[info.id]?.params||{};
  const pal=dmxPaletteColors(G.dxm[info.id],pp);
  const custom=[1,2,3,4,5].map(k=>params[pp.replace(/_palette$/,`_custom_color${k}`)]).filter(Array.isArray);
  const group=dmxPaletteGroup(pp),live=group&&dmxOutputFresh()?dmxGroupColor(group,tdGroupOf):null;
  // palette accesa adesso dalla fonte piu' fresca (scena appena richiamata, config dei rig), non
  // solo dallo stato di TD che arriva ogni 10 s
  const pm=/^dmx_(.+)_palette$/.exec(pp),curPal=(pm&&rigPaletteNow(info.id,pm[1],pm[1]==='a'||pm[1]==='b'?'rig_'+pm[1]:pm[1]))??info.value;
  sc.querySelectorAll('.si').forEach((n,i)=>{
    const o=String(opts[i]),on=String(curPal)===o;n.classList.toggle('on',on);
    const cols=o==='Custom'?custom:pal?.colors?.[o]||null;
    const grad=cols?.length?dmxGradient([[cols,o==='Custom'||pal?.stepped.has(o)]]):'';
    const strip=n.querySelector('.pal');if(strip&&strip._g!==grad){strip._g=grad;strip.style.background=grad}
    const col=on&&live?live:cols?.[0]||null;
    const hx=col?hex(col):'';if(n._ic!==hx){n._ic=hx;hx?n.style.setProperty('--ic',hx):n.style.removeProperty('--ic')}
  });
  const addr=el.querySelector('.addr');if(addr)addr.textContent=info.meta?`${info.id} · ${info.meta.n}`:'DMX V8 · parametro non disponibile';
}

/* ---------- topic MQTT ascoltati da Gaia, dai device TD e da DMX Master ---------- */
// gaia_client 1.4.1 (30/11): last_error e' {context, message, ts}. Il resto della Plancia lo
// confronta e lo mostra come testo: qui diventa "messaggio (contesto)", uguale finche' non cambia ts
const lastErrorText=e=>e&&typeof e==='object'?`${e.message||JSON.stringify(e)} (${[e.context,e.ts?new Date(e.ts).toLocaleTimeString('it-IT'):''].filter(Boolean).join(', ')})`:e;   // l'ora distingue due errori uguali
onMqtt('gaia/device/+/status',(p,seg,obj)=>{if(obj){const old=tdParamsBefore(seg[2]);p._seen=Date.now();
  if(p.last_error&&typeof p.last_error==='object'){const prev=G.devices[seg[2]]?._errTs,e=p.last_error;p._errTs=e.ts;
    // stesso errore ripubblicato: stessa stringa di prima (chi aspetta un errore NUOVO non lo scambia per nuovo)
    p.last_error=prev===e.ts?G.devices[seg[2]].last_error:lastErrorText(e)}
  const wasLive=!!G.devices[seg[2]]?.liveshow?.on;G.devices[seg[2]]=p;if(wasLive!==!!p.liveshow?.on)gStatus();
  mergeTdState(seg[2]);tdParamsChanged(seg[2],old)}});
// struttura su topic retained con rev (nota TD 47): si fonde nei params del device
for(const name of TD_STATE_TOPICS)onMqtt('gaia/devices/+/'+name,(p,seg,obj)=>{
  if(obj&&p.params&&typeof p.params==='object'){const id=p.device_id||seg[2],old=tdParamsBefore(id),st=(G.tdState[id]=G.tdState[id]||{});
    if(st[seg[3]]?.rev===p.rev&&p.rev!=null)return false;
    st[seg[3]]={rev:p.rev??null,params:p.params,at:Date.now()};
    if(G.devices[id]){mergeTdState(id);tdParamsChanged(id,old);G.dirty=true}}
});
onMqtt('gaia/devices/+/patchdeck_matrix',(p,seg,obj)=>{if(obj)G.pdm[p.device_id||seg[2]]=p});
// miniatura di una patch PatchDeck (retained, una per topic): JPEG base64 -> data URL
onMqtt('gaia/devices/+/patch_preload',(p,seg,obj)=>{if(obj)(G.pdPreload=G.pdPreload||{})[p.device_id||seg[2]]=p});
onMqtt('gaia/devices/+/patch_thumb/+',(p,seg,obj)=>{if(obj&&p.data){const n=+(p.patch||seg[4]);(G.pdThumb[seg[2]]=G.pdThumb[seg[2]]||{})[n]={label:p.label||'',url:`data:${p.mime||'image/jpeg'};base64,${p.data}`};G.thumbV=(G.thumbV||0)+1;
  // 3/12: le miniature fanno da sfondo ai blocchi della traccia VIDEO: si ridisegna, una volta per gruppo
  clearTimeout(G.thumbT);G.thumbT=setTimeout(()=>{if(typeof refreshShowTimelines==='function')refreshShowTimelines()},600)}});
onMqtt('gaia/devices/+/dmx_layout',(p,seg,obj)=>{if(obj)dmxLayoutApply(p)});
onMqtt('gaia/devices/+/dmx_rigs',(p,seg,obj)=>{if(obj)dmxRigsApply(p)});
// uscita vera di DMX Master: master/blackout/strobe ai widget, scena attiva evidenziata
const dmxOutputIn=(p,seg,obj)=>{
  if(!obj)return;
  const previousScene=dmxNumber(DMX_OUTPUT.scene?.index??DMX_OUTPUT.scene);
  if(!(seg[3]==='dmx_live'?dmxLiveApply(p,seg[2]):dmxOutputApplySnapshot(p,seg[2])))return;
  const updates=[['/dmx/master',DMX_OUTPUT.master],['/dmx/blackout',DMX_OUTPUT.blackout?1:0],['/dmx/strobe',DMX_OUTPUT.strobe?1:0]];
  for(const [address,value]of updates)if(value!=null){
    bus(address,[value],'remote');
    applyWidgets({address,args:[value]},null);
  }
  const scene=dmxNumber(DMX_OUTPUT.scene?.index??DMX_OUTPUT.scene);
  // Solo evidenziare il pulsante: la scena e' gia' applicata in TD e
  // il Render la vede da rgb_out. bus() -> goScene() lancerebbe il
  // look LOCALE con lo stesso indice (TestScene1 -> "Walk-in", nota 33).
  if(scene!=null&&scene>=0&&scene!==previousScene){
    SH.scene=scene;
    applyWidgets({address:'/dmx/scene',args:[scene]},null);
  }
};
onMqtt('gaia/devices/+/dmx_live',dmxOutputIn);
onMqtt('gaia/devices/+/dmx_output',dmxOutputIn);
onMqtt('gaia/devices/+/dmx_matrix',(p,seg,obj)=>{if(obj){G.dxm[p.device_id||seg[2]]=p;syncHeadSelectors()}});
// timeline di DMX Master, retained, ripubblicata a ogni rev nuova
// (nota TD 31): piu' fresca di show_timeline nello status
onMqtt('gaia/devices/+/show_timeline',(p,seg,obj)=>{
  if(obj&&Array.isArray(p.cues)&&seg[2]===dmxId()){
    const old=G.tdTimeline?.rev;G.tdTimeline=p;
    if(old!==p.rev)onTdTimelineRev(p);
  }
});
onMqtt('gaia/device/+/audio_levels',(p,seg)=>{G.levels[seg[2]]=p});
onMqtt('gaia/dmx/+/status',(p,seg,obj)=>{if(obj)G.dmx[p.stanza||seg[2]]=p});
onMqtt('gaia/td/canvas',(p,seg,obj)=>{if(obj)G.canvas=p});
onMqtt('gaia/brain/state',(p,seg,obj)=>{if(obj)G.brain=p});
onMqtt('gaia/brain/dream',p=>{G.dream=p});
onMqtt('gaia/voice/tts/+',(p,seg)=>gChat('gaia',typeof p==='string'?p:(p?.text||p?.message||''),seg[3]));
onMqtt('gaia/voice/command/+',(p,seg,obj)=>gChat('voce',typeof p==='string'?p:p?.text,(obj&&p.stanza)||seg[3]));
