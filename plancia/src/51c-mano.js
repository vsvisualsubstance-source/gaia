/* ---------- MANO MIA e PANIC: riprendere il controllo dello show ---------- */
// Li esegue il bridge (mano-mia.js): qui i pulsanti nella barra, sempre sopra a finestre ed editor.
// MANO MIA: un tocco. PANIC: due tocchi entro 3 s (deciso il 29/12). Senza bridge la pagina manda da sola quello che puo' sul broker.
const MANO_NOMI={luci:'Luci',laser:'Laser',video:'Video',audio:'Musica',gaia:'Voce di Gaia'};
let MANO={mano:{},panic:null},PANIC_ASK=0;
function manoApply(s){if(!s)return;MANO=s;manoPaint()}
function manoPaint(){
  let box=$('#manoBox');
  if(!box){const bar=document.querySelector('header.bar');if(!bar)return;
    box=document.createElement('div');box.id='manoBox';
    box.innerHTML='<button id="manoBtn" class="btn"></button><button id="manoPiu" class="btn" title="Un reparto alla volta, e RIPRENDI" aria-label="Reparti">▾</button><button id="panicBtn" class="btn"></button>';
    bar.insertBefore(box,document.getElementById('gconn'));
    const giu=(id,f)=>box.querySelector(id).addEventListener('pointerdown',e=>{if(e.button)return;e.preventDefault();f()});
    giu('#manoBtn',()=>Object.keys(MANO.mano).length?manoMenu():manoSend('mano',{on:true}));
    giu('#manoPiu',manoMenu);
    giu('#panicBtn',()=>{if(MANO.panic)return panicMenu();
      if(PANIC_ASK){clearTimeout(PANIC_ASK);PANIC_ASK=0;manoPaint();manoSend('panic',{});return}
      PANIC_ASK=setTimeout(()=>{PANIC_ASK=0;manoPaint()},3000);manoPaint()});
  }
  const r=Object.keys(MANO.mano),m=box.querySelector('#manoBtn'),p=box.querySelector('#panicBtn');
  m.textContent=!r.length?'✋ MANO MIA':r.length>=5?'✋ TUTTO MIO':'✋ '+r.map(x=>MANO_NOMI[x]).join(', ');
  m.classList.toggle('on',!!r.length);
  m.title=r.length?'Questi reparti sono in mano tua. Tocca per ridarli alla timeline':'Prendi subito il controllo di tutto: le tracce vanno in LIVE, quello che è in onda resta';
  p.textContent=MANO.panic?'■ NERO: TOGLI':PANIC_ASK?'NERO? ANCORA':'PANIC';p.classList.toggle('on',!!MANO.panic);p.classList.toggle('ask',!!PANIC_ASK&&!MANO.panic);
  p.title=MANO.panic?panicEsito():'Due tocchi: nero SUBITO su luci, laser, video e PatchDeck. La musica continua';
}
const PANIC_DICE={nero:'nero',acceso:'ANCORA ACCESO',attesa:'comando mandato, attendo conferma',assente:'non risponde'};
const panicEsito=()=>Object.entries(MANO.panic?.esito||{}).map(([k,v])=>`${k==='patchdeck'?'PatchDeck':MANO_NOMI[k]}: ${PANIC_DICE[v]||v}`).join(' · ');
async function manoSend(cosa,body){
  try{
    const ctl=new AbortController(),t=setTimeout(()=>ctl.abort(),2500);
    const r=await fetch('/api/show/'+cosa,{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({...body,da:'Plancia'}),signal:ctl.signal}).then(x=>x.json()).finally(()=>clearTimeout(t));
    if(!r.ok)return showError(r.error||'Comando non riuscito');
    manoApply(r.stato);
    if(r.note?.length)showError(r.note.join(' · '));
    else if(cosa==='mano')showInfo(body.on===false?'La timeline ha ripreso il controllo.':'MANO MIA: quello che è in onda resta, da qui comandi tu.');
    else if(body.on===false)showInfo('Nero tolto. Le tracce sono in LIVE: RIPRENDI dal pulsante ✋. Il laser è disarmato.');
  }catch{
    // bridge muto: laser, luci e PatchDeck dal broker, il video no
    if(body.on===false)return showError('Bridge non raggiungibile: comando non inviato.');
    // in simulazione (broker non collegato) devCmd dice comunque di si': qui conta solo il broker vero
    const ok=G.ok;devCmd(dmxId(),{action:'disable',service:'show_active'});
    if(cosa==='panic'){lzCmd({action:'blackout'});devCmd(dmxId(),{action:'enable',service:'dmx_blackout'});
      for(const d of['a','b'])devCmd('td-pd-pc-win',{action:'disable',service:'deck_'+d})}
    showError(ok?`Bridge non raggiungibile: ${cosa==='panic'?'nero a luci, laser e PatchDeck mandato':'luci in LIVE'} dal broker. Il VIDEO va fermato dalla Regia.`:'Bridge e broker non raggiungibili: usa i comandi sulle macchine.');
  }
}
async function manoMenu(){
  const r=Object.keys(MANO.mano),items=[];
  if(r.length)items.push({label:'▶ RIPRENDI: ridai tutto alla timeline',value:'su:',cls:'primary',off:!!MANO.panic});
  if(r.length<5)items.push({label:'✋ Tutto in mano mia',value:'giu:'});
  for(const k in MANO_NOMI)items.push(MANO.mano[k]?{label:`▶ ${MANO_NOMI[k]}: ridai alla timeline`,value:'su:'+k,off:!!MANO.panic&&k!=='audio'}:{label:`✋ ${MANO_NOMI[k]} in mano mia`,value:'giu:'+k});
  const v=await uiChoose('Chi comanda',items,{hint:MANO.panic?'PANIC acceso: prima togli il nero.':'Prendere: quello che è in onda resta. Ridare: la timeline riapplica subito, senza dissolvenza, il punto in cui è l’orologio.'});
  if(!v)return;const [a,k]=v.split(':');manoSend('mano',{on:a==='giu',...(k?{reparti:[k]}:{})});
}
async function panicMenu(){
  const v=await uiChoose('PANIC acceso',[{label:'Togli il nero (luci, video e PatchDeck)',value:'togli',cls:'primary'},{label:'Manda di nuovo il nero a tutti',value:'nero',cls:'danger'}],
    {hint:panicEsito()+'. Il laser resta disarmato: lo riarma una persona. Le tracce restano in LIVE finché non premi RIPRENDI.'});
  if(v)manoSend('panic',v==='togli'?{on:false}:{});
}
manoPaint();
