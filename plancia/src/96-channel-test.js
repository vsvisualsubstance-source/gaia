/* ---------- test canali: forzare qualche canale DMX per provare una luce nuova (nota TD 71) ---------- */
// Come il channel check di una console. dmx_channel_test {port_id, values:{indirizzo:valore}, ttl}
// forza quei canali SOPRA tutto (anche il blackout) fino alla scadenza; ogni scrittura
// sostituisce il test precedente; null lo spegne. Lettura: {port_id, values, until_ms} | null.
// Serve a trovare l'ordine dei canali di una luce senza toccare il catalogo.
const CT={port:null,start:1,count:8,ttl:120,vals:{},fix:null,timer:null};
function ctPorts(){const p=G.dxm[dmxId()]?.patch?.ports;return Array.isArray(p)?p.filter(x=>x.kind!=='usb'||x.online==='1'):[]}
function ctState(){const s=tdParams().dmx_channel_test;return s&&typeof s==='object'&&s.values&&Object.keys(s.values).length?s:null}
const ctMax=()=>+G.dxm[dmxId()]?.patch?.channel_test?.ttl_max_s||600;
// luci in patch sulla porta: per riempire indirizzo e numero di canali e dare un nome ai canali
function ctFixtures(){return(tdParams().dmx_fixtures||[]).filter(f=>f.port_id===CT.port&&+f.address>0)}
function ctChannelName(addr){
  for(const f of ctFixtures()){const m=tdModels().find(x=>x.model===f.profile),n=addr-f.address;
    if(m&&n>=0&&n<(m.channels||[]).length)return`${f.name} · ${m.channels[n]}`}
  return'';
}
function ctSend(){
  clearTimeout(CT.timer);CT.timer=setTimeout(()=>{
    const values=Object.fromEntries(Object.entries(CT.vals).filter(([a])=>+a>=CT.start&&+a<CT.start+CT.count).map(([a,v])=>[a,Math.round(v)]));
    if(!CT.port){showError('Test canali: scegli la porta.');return}
    if(!devCmd(dmxId(),{action:'set',param:'dmx_channel_test',value:{port_id:CT.port,values,ttl:CT.ttl}}))showError('Test canali: non collegata a Gaia.');
  },100);
}
function ctOff(){CT.vals={};clearTimeout(CT.timer);devCmd(dmxId(),{action:'set',param:'dmx_channel_test',value:null})}
function ctStatusText(){
  const s=ctState();if(!s)return'spento: le luci seguono la patch';
  const left=Math.max(0,Math.round(((+s.until_ms||0)-Date.now())/1000)),n=Object.keys(s.values).length;
  return`▶ attivo su ${s.port_id}: ${n} canal${n===1?'e':'i'} forzat${n===1?'o':'i'}, scade tra ${left} s`;
}
function paintChannelTest(el,w,force){
  const box=el.querySelector('.ct');if(!box)return;
  const ports=ctPorts();if(!CT.port||!ports.some(p=>p.port_id===CT.port))CT.port=ports.find(p=>p.online==='1')?.port_id||ports[0]?.port_id||null;
  const st=box.querySelector('.ct-st');if(st){const t=ctStatusText();if(st.textContent!==t){st.textContent=t;st.classList.toggle('on',t.startsWith('▶'))}}
  const sig=JSON.stringify([ports.map(p=>[p.port_id,p.online]),CT.port,CT.start,CT.count,CT.ttl,ctFixtures().map(f=>[f.name,f.address,f.profile])]);
  if(!force&&box._sig===sig)return;box._sig=sig;
  if(!ports.length){box.innerHTML='<p class="hint">DMX Master non pubblica le porte di uscita (dmx_matrix.patch.ports): Gaia collegata?</p>';return}
  const fx=ctFixtures(),chans=Array.from({length:CT.count},(_,i)=>CT.start+i).filter(a=>a<=512);
  box.innerHTML=`<div class="ct-top">
      <label>Porta<select data-ct="port">${ports.map(p=>`<option value="${esc(p.port_id)}"${p.port_id===CT.port?' selected':''}>${esc(p.label||p.port_id)}${p.online==='1'?'':' (offline)'}</option>`).join('')}</select></label>
      <label>Dal canale<input data-ct="start" type="number" min="1" max="512" value="${CT.start}" inputmode="numeric"></label>
      <label>Canali<select data-ct="count">${[4,8,12,16].map(n=>`<option${n===CT.count?' selected':''}>${n}</option>`).join('')}</select></label>
      <label>Dura<select data-ct="ttl">${[60,120,300,600].filter(s=>s<=ctMax()).map(s=>`<option value="${s}"${s===CT.ttl?' selected':''}>${s<120?s+' s':s/60+' min'}</option>`).join('')}</select></label>
      ${fx.length?`<label>Luce in patch<select data-ct="fix"><option value="">—</option>${fx.map(f=>`<option value="${esc(f.uid)}"${f.uid===CT.fix?' selected':''}>${esc(f.name)} · ${f.address} · ${esc(f.profile)}</option>`).join('')}</select></label>`:''}
    </div>
    <div class="ct-act"><button class="btn sm" data-ct-act="all">Tutti 255</button><button class="btn sm" data-ct-act="zero">Tutti 0</button>
      <button class="btn sm danger" data-ct-act="off">■ Spegni test</button><span class="ct-st hint"></span></div>
    <p class="hint warn">Forza i canali sopra tutto, anche il blackout e la timeline. Non usarlo durante lo show: alla scadenza tornano da soli alla patch.</p>
    <div class="ct-faders">${chans.map(a=>{const v=CT.vals[a]??0,nm=ctChannelName(a);
      return`<div class="ct-ch"><output>${Math.round(v)}</output><input type="range" orient="vertical" min="0" max="255" step="1" value="${v}" data-ct-ch="${a}"><b>${a}</b><small title="${esc(nm)}">${esc(nm.split(' · ')[1]||'')}</small></div>`}).join('')}</div>`;
  st&&(box.querySelector('.ct-st').textContent=ctStatusText());
  box.oninput=e=>{const c=e.target;
    if(c.dataset.ctCh){const a=+c.dataset.ctCh;CT.vals[a]=+c.value;c.parentElement.querySelector('output').textContent=c.value;ctSend();return}
    if(c.dataset.ct==='start'&&e.type==='change'){CT.start=clamp(Math.round(+c.value||1),1,512);paintChannelTest(el,w,true)}};
  box.onchange=e=>{const c=e.target,k=c.dataset.ct;if(!k)return;
    if(k==='port'){CT.port=c.value;CT.vals={};CT.fix=null}else if(k==='start')CT.start=clamp(Math.round(+c.value||1),1,512);else if(k==='count')CT.count=+c.value;else if(k==='ttl')CT.ttl=+c.value;
    else if(k==='fix'){CT.fix=c.value||null;const f=ctFixtures().find(x=>x.uid===c.value),m=f&&tdModels().find(x=>x.model===f.profile);if(f){CT.start=+f.address;CT.count=[4,8,12,16].find(n=>n>=(m?.footprint||8))||16}}
    paintChannelTest(el,w,true)};
}
function channelTestDown(e,el,w){
  if(e.target.closest('input,select'))return;
  const b=e.target.closest('[data-ct-act]');if(!b)return;e.preventDefault();
  const act=b.dataset.ctAct,chans=Array.from({length:CT.count},(_,i)=>CT.start+i).filter(a=>a<=512);
  if(act==='off'){ctOff();el.querySelectorAll('[data-ct-ch]').forEach(c=>{c.value=0;c.parentElement.querySelector('output').textContent='0'});return}
  const v=act==='all'?255:0;chans.forEach(a=>CT.vals[a]=v);el.querySelectorAll('[data-ct-ch]').forEach(c=>{c.value=v;c.parentElement.querySelector('output').textContent=v});ctSend();
}
registerWidget('chtest',{size:[16,10],label:'Test canali',showsValue:false,showsAddr:false,
  inner:()=>'<div class="ct"></div>',
  onPointer:channelTestDown,
  tick:(el,w,{repaint})=>{if(repaint)paintChannelTest(el,w);const st=el.querySelector('.ct-st');if(st&&ctState()){const t=ctStatusText();if(st.textContent!==t)st.textContent=t}},
  help:()=>['Test canali','Per provare una luce nuova: scegli porta e canale di partenza (o la luce in patch) e muovi un canale alla volta guardando la luce. I canali sono forzati sopra tutto finché non premi "Spegni test" o scade il tempo.']});
// 2026-11-05: pagina "Test canali" nel gruppo Sistema (uiRev 18)
function migrateUiChannelTest(){
  if((L.uiRev||0)>=18)return;
  if(!L.pages.some(p=>p.widgets.some(w=>w.type==='chtest'))){const at=L.pages.findIndex(p=>p.name==='Palco')+1||L.pages.length;L.pages.splice(at,0,TPL.chtest.pages()[0])}
  L.uiRev=18;save();
}

/* ---------- strobo per singola luce (27/11/2026, show Lowtopic; TD/Win-PD 76) ----------
   Pulsanti e fader con indirizzo /plancia/strobe/... comandano la strobo di una luce sola
   (/dmx/strobe fa lampeggiare tutte le luci):
     /plancia/strobe/go/<NOME LUCE>     pulsante: premuto = lampeggia alla velocita' di speed
     /plancia/strobe/speed/<NOME LUCE>  fader: frequenza 0..1
     /plancia/strobe/flash/<NOME LUCE>  pulsante: piena alla frequenza massima
     /plancia/strobe/level/<NOME LUCE>  fader d'intensita' (frequenza massima)
   Rilasciata, la luce torna a quello che dice DMX Master (scene, fader Strobo).
   Comando dmx_fixture_strobe di DMX Master: un posto e una scadenza per ogni luce, sopra
   scene ed effetti, sotto il Blackout. Senza canale strobe nel modello TD fa una strobo
   software sull'intensita'. Prima passava da dmx_channel_test (un solo posto, sopra anche
   il blackout) e allo show del 28/11 rallentava tutto. Ora:
   - al massimo un comando ogni STROBE_GAP ms, sempre con l'ultimo stato (il primo parte subito);
   - lo stato intero (tutte le strobo accese) in ogni comando, ttl corto rinnovato ogni
     STROBE_RENEW ms mentre una strobo e' accesa: se la Plancia si pianta, la luce si ferma
     da sola in pochi secondi;
   - null quando l'ultima si spegne. */
const STROBE_LOCAL={};
const STROBE_GAP=60,STROBE_TTL=5,STROBE_RENEW=1500;
const STROBE_TX={last:0,timer:null,renew:null,sent:false};
function strobeLocal(w){
  const [,,,kind,...rest]=String(w.addr).split('/'),name=decodeURIComponent(rest.join('/'));
  const st=STROBE_LOCAL[name]||(STROBE_LOCAL[name]={speed:.5,on:false,flash:false,level:0});
  const v=Math.max(0,Math.min(1,+w.value||0));
  if(kind==='speed'){st.speed=v;if(!st.on)return}
  else if(kind==='go')st.on=v>.5;
  else if(kind==='flash')st.flash=v>.5;
  else if(kind==='level')st.level=v;
  else return;
  strobeLocalSend();
}
// voce di dmx_fixture_strobe per una luce accesa, o null se e' spenta
function strobeEntry(name){
  const st=STROBE_LOCAL[name],level=st.on||st.flash?1:st.level,rate=st.on?st.speed:1;
  if(level<=0.004)return null;
  const f=(L.fixtures||[]).find(x=>x.name===name),t=f&&tdFixtureByUid(f.id);
  if(!t){if(!st.warned){st.warned=true;showError(`Strobo: "${name}" non è in DMX Master.`)}return null}
  st.warned=false;
  return{fixtures:[t.uid],rate:+rate.toFixed(3),level:+level.toFixed(3)};
}
// chiamata a ogni cambio: invia subito se e' passato STROBE_GAP, se no una volta sola alla fine
function strobeLocalSend(){
  if(STROBE_TX.timer)return;
  const wait=STROBE_TX.last+STROBE_GAP-Date.now();
  if(wait>0){STROBE_TX.timer=setTimeout(()=>{STROBE_TX.timer=null;strobeFlush()},wait);return}
  strobeFlush();
}
function strobeFlush(){
  STROBE_TX.last=Date.now();
  const on=Object.keys(STROBE_LOCAL).map(strobeEntry).filter(Boolean);
  if(!on.length){
    clearInterval(STROBE_TX.renew);STROBE_TX.renew=null;
    if(STROBE_TX.sent){STROBE_TX.sent=false;devCmd(dmxId(),{action:'set',param:'dmx_fixture_strobe',value:null})}
    return;
  }
  // stato intero: restano accese solo queste; rimandato uguale rinnova il ttl
  if(!devCmd(dmxId(),{action:'set',param:'dmx_fixture_strobe',value:{strobes:on,ttl:STROBE_TTL}})){showError('Strobo: non collegata a Gaia.');return}
  STROBE_TX.sent=true;
  if(!STROBE_TX.renew)STROBE_TX.renew=setInterval(strobeLocalSend,STROBE_RENEW);
}
