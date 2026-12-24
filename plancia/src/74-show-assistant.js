/* ---------- assistente dello show nel widget Gaia (14/12/2026, show-assistant.js nel bridge) ---------- */
// L'interruttore Gaia | Show del widget sceglie chi risponde: Gaia (Node-RED via MQTT, come prima) o
// l'assistente dello show (strumenti di gaia-mcp, sola lettura) con Ollama in locale o Claude con
// l'abbonamento di Claude Code (mai in scena). Scelta e modello restano in questo browser
// (localStorage, 'provider|modello'), non nel layout condiviso.
const SA={who:localStorage.getItem('plancia.gaiaWho')==='show'?'show':'gaia',pick:saPickLoad(),models:null,def:null,err:'',claude:false,inScena:false,msgs:[],busy:false,v:0,t0:0};
// 'provider|modello'; un valore vecchio (solo il nome di un modello Ollama) vale come ollama
function saPickLoad(){const v=localStorage.getItem('plancia.saModel')||'';return /^(ollama|claude|auto)\|/.test(v)?v:'ollama|'+v}
function saSetWho(w){
  SA.who=w==='show'?'show':'gaia';localStorage.setItem('plancia.gaiaWho',SA.who);SA.v++;G.dirty=true;
  if(SA.who==='show'&&!SA.models)saInfo();
}
function saInfo(){
  fetch('/api/assistant/info').then(r=>r.json()).then(j=>{SA.models=j.models||[];SA.def=j.model||null;SA.err=j.error||'';SA.claude=!!j.claude;SA.inScena=!!j.inScena})
    .catch(e=>{SA.models=[];SA.err=e.message}).finally(()=>{SA.v++;G.dirty=true});
}
function saSetModel(v){SA.pick=v||'ollama|';localStorage.setItem('plancia.saModel',SA.pick);SA.v++;G.dirty=true}
// 24/12: il controllo della timeline dello show va con la domanda (il modello lo cita come [n]); sotto
// la risposta i pulsanti delle correzioni citate, o tutte se la domanda e' un controllo
const SA_CHECK=/c+o+n+t+r+o+l+|ver+if+ic|er+or+|probl|sbagl|cor+eg|cor+ez+ion|sistem|non va/i; // anche con le lettere doppie sbagliate
function saAudit(){
  const w=typeof tlShowWidget==='function'?tlShowWidget():null;if(!w)return{list:[],text:'',w:null};
  if(!EVL.files)evLoadFiles();
  let list=[];try{list=showAuditList(w)}catch(e){return{list:[],text:'',w:null}}
  const D=timelineDuration(w),rows=list.slice(0,40).map((x,i)=>`[${i+1}] ${x.level} · ${x.track} · ${formatCueTime(x.t)} · ${x.msg}${x.fix?' · correzione: '+x.fix.label:''}`);
  const text=`CONTROLLO DELLO SHOW: timeline, montaggio della Regia (righe REGIA) e palco (righe PALCO, PATCH) (progetto "${L._projectName||'senza nome'}", durata ${formatCueTime(D)}): ${list.length?list.length+' problemi'+(list.length>40?', qui i primi 40':''):'nessun problema'}.\n`+rows.join('\n');
  return{list:list.slice(0,40),text,w};
}
function saCheckReply(ctl){
  const l=ctl.list,n=k=>l.filter(x=>x.level===k).length,fixable=l.filter(x=>x.fix).length;
  if(!l.length)return`Ho controllato timeline, montaggio della Regia e palco: nessun problema.`;
  const row=(x,i)=>`- [${i+1}] ${x.track} ${formatCueTime(x.t)}: ${x.msg}`;
  const err=l.map((x,i)=>[x,i]).filter(([x])=>x.level==='errore'),rest=l.map((x,i)=>[x,i]).filter(([x])=>x.level!=='errore');
  return`Ho controllato timeline${RGS.set&&RGS.id===L._projectId?', montaggio della Regia':''} e palco: **${n('errore')} errori**, ${n('attenzione')} da guardare, ${n('info')} note.\n`
    +[...err,...rest].slice(0,8).map(([x,i])=>row(x,i)).join('\n')+(l.length>8?`\n- …e altri ${l.length-8}: Controllo completo.`:'')
    +(fixable?`\n${fixable===1?'Uno si corregge':fixable+' si correggono'} col pulsante qui sotto; il resto va sistemato a mano.`:'\nNessuno si corregge da solo: vanno sistemati a mano.');
}
function saFixesFor(list,reply,check){
  const cited=new Set([...String(reply||'').matchAll(/\[(\d{1,2})\]/g)].map(m=>+m[1]));
  return list.map((x,i)=>({n:i+1,item:x})).filter(f=>f.item.fix&&(cited.has(f.n)||check)).slice(0,8);
}
async function saFix(mi,n){
  const m=SA.msgs[mi],f=m&&(m.fixes||[]).find(f=>f.n===n),w=tlShowWidget();
  if(!f||!w){showError('Timeline dello show non trovata.');return}
  if(await tlFixApply(w,f.item))m.done.push(n);
  SA.v++;G.dirty=true;
}
async function saAsk(text){
  text=String(text||'').trim();if(!text||SA.busy)return;
  SA.msgs.push({who:'tu',text,ts:Date.now()});SA.busy=true;SA.t0=Date.now();SA.v++;G.dirty=true;
  const tick=setInterval(()=>{SA.v++;G.dirty=true},1000);
  const hist=SA.msgs.filter(m=>m.who==='tu'||m.who==='show').map(m=>({role:m.who==='tu'?'user':'assistant',content:m.text}));
  // montaggio della Regia e cartella video: si caricano dalla timeline; se la Plancia e' partita sulla
  // pagina Gaia non ci sono ancora (al massimo 3 s, poi si controlla con quello che c'e')
  const wait=ms=>new Promise(r=>setTimeout(r,ms));
  if(L._projectId&&RGS.id!==L._projectId&&!RGS.loading)rgEnsure(true);
  await Promise.race([Promise.all([EVL.files?null:evLoadFiles(),(async()=>{for(let i=0;i<30&&RGS.loading;i++)await wait(100)})()]),wait(3000)]);
  const ctl=saAudit(),check=SA_CHECK.test(text);
  // domanda di controllo: risponde il codice, subito e senza modello (il 3B di touring ricopia l'elenco
  // e basta); le domande libere vanno al modello, col controllo nel contesto
  if(check&&ctl.w){SA.msgs.push({who:'show',text:saCheckReply(ctl),steps:[],model:'controllo della Plancia',sec:0,ts:Date.now(),fixes:saFixesFor(ctl.list,'',true),done:[]});
    clearInterval(tick);SA.busy=false;SA.v++;G.dirty=true;return}
  try{
    const r=await fetch('/api/assistant/chat',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({messages:hist,provider:SA.pick.split('|')[0],model:SA.pick.split('|').slice(1).join('|'),context:ctl.text})});
    const j=await r.json();
    if(j.ok)SA.msgs.push({who:'show',text:j.reply,steps:j.steps||[],model:j.model,sec:j.seconds,fallback:j.fallback||'',ts:Date.now(),fixes:saFixesFor(ctl.list,j.reply,check),done:[]});
    else SA.msgs.push({who:'err',text:j.error||'errore',ts:Date.now()});
  }catch(e){SA.msgs.push({who:'err',text:'Bridge non raggiungibile: '+e.message,ts:Date.now()})}
  clearInterval(tick);SA.busy=false;
  if(SA.msgs.length>40)SA.msgs.splice(0,SA.msgs.length-40);
  SA.v++;G.dirty=true;
}
// testo della risposta: HTML escapato, poi solo **grassetto** e `codice` (il resto resta testo)
const saFmt=t=>esc(t).replace(/\*\*([^*\n]+)\*\*/g,'<b>$1</b>').replace(/`([^`\n]+)`/g,'<code>$1</code>');
const SA_TOOL={gaia_status:'stato',gaia_project:'progetto',gaia_regia:'Regia',gaia_engine:'motore',gaia_docs:'documenti'};
function saChatHtml(){
  const hm=ts=>new Date(ts).toLocaleTimeString('it-IT',{hour:'2-digit',minute:'2-digit'});
  const rows=SA.msgs.slice(-14).map(m=>{
    if(m.who==='tu')return `<div class="msg tu"><em>TU · ${hm(m.ts)}</em>${esc(m.text)}</div>`;
    if(m.who==='err')return `<div class="msg show err"><em>SHOW · errore</em>${esc(m.text)}</div>`;
    const steps=m.steps&&m.steps.length?`<small class="sa-steps">guardato: ${m.steps.map(s=>esc(SA_TOOL[s.tool]||s.tool)+(s.args&&s.args.action?' '+esc(s.args.action):'')+(s.error?' ✗':'')).join(' · ')}</small>`:'';
    const fb=m.fallback?`<small class="sa-steps" title="${esc(m.fallback)}">Ollama non disponibile: ha risposto Claude</small>`:'';
    const mi=SA.msgs.indexOf(m),fx=(m.fixes||[]).length?`<div class="sa-fixes">${m.fixes.map(f=>m.done.includes(f.n)?`<span class="sa-done">✓ [${f.n}] ${esc(f.item.fix.label)}</span>`:`<button class="btn sm" data-safix="${mi}:${f.n}" title="${esc(f.item.track+' '+formatCueTime(f.item.t)+': '+f.item.msg)}">[${f.n}] ${esc(f.item.fix.label)}</button>`).join('')}<button class="btn sm ghost" data-sactl="1">✓ Controllo completo</button></div>`:'';
    return `<div class="msg show"><em>SHOW · ${hm(m.ts)}${m.model?' · '+esc(m.model):''}${m.sec!=null?' · '+m.sec+' s':''}</em>${saFmt(m.text)}${fx}${steps}${fb}</div>`;
  });
  if(SA.busy)rows.push(`<div class="msg show"><em>SHOW</em>sto guardando… ${Math.round((Date.now()-SA.t0)/1000)} s</div>`);
  if(TLFIX.undo&&SA.msgs.some(m=>(m.done||[]).length))rows.push(`<div class="sa-fixes"><button class="btn sm" data-saundo="1">↶ Annulla: ${esc(TLFIX.undo.label)}</button></div>`);
  return rows.join('')||'<p class="dv-empty">Chiedi allo show: stato dei motori, progetti, cue, montaggio della Regia. Risponde guardando lo stato vero, in sola lettura.</p>';
}
/* barra Gaia | Show + modello, aggiornata da gPaint */
function saPaintBar(el){
  el.querySelectorAll('[data-gwho]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.gwho===SA.who)));
  const inp=el.querySelector('.ga-in input');
  if(inp){const ph=SA.who==='show'?'Chiedi allo show…':'Scrivi a Gaia…';if(inp.placeholder!==ph){inp.placeholder=ph;inp.setAttribute('aria-label',SA.who==='show'?'Domanda per l\'assistente dello show':'Messaggio per Gaia')}}
  const vs=el.querySelector('.ga-voce');if(vs){vs.hidden=SA.who!=='gaia';if(typeof GV==='object'&&vs.value!==GV.mode)vs.value=GV.mode;const tt=GV.err?'Voce di Gaia: '+GV.err:'Dove si sente la voce di Gaia';if(vs.title!==tt)vs.title=tt}
  const sel=el.querySelector('.ga-model');if(!sel)return;
  sel.hidden=SA.who!=='show';
  const list=SA.models||[],sig=list.join('|')+'#'+SA.pick+'#'+SA.def+'#'+SA.err+'#'+SA.claude+'#'+SA.inScena;
  if(sel._sig!==sig){sel._sig=sig;
    const opt=(v,t,dis)=>`<option value="${esc(v)}"${v===SA.pick?' selected':''}${dis?' disabled':''}>${esc(t)}</option>`;
    const noCloud=!SA.claude||SA.inScena,why=!SA.claude?' (Claude Code non trovato)':SA.inScena?' (spento in scena)':'';
    sel.innerHTML=opt('auto|','Auto · Ollama, se no Claude')
      +opt('ollama|',SA.models&&!list.length?(SA.err?'Ollama · non raggiungibile':'Ollama · nessun modello'):`Ollama · auto${SA.def?' ('+SA.def+')':''}`)
      +list.map(n=>opt('ollama|'+n,'Ollama · '+n)).join('')
      +opt('claude|','Claude · il tuo account'+why,noCloud);
    sel.title='Chi risponde: Ollama su questo PC (offline) o Claude con l\'abbonamento di Claude Code (internet; mai in scena)'+(SA.err?'\nOllama: '+SA.err:'');
  }
}
document.addEventListener('click',e=>{const b=e.target.closest('[data-gwho]');if(!b)return;saSetWho(b.dataset.gwho)});
document.addEventListener('click',async e=>{
  const f=e.target.closest('[data-safix]'),u=e.target.closest('[data-saundo]'),c=e.target.closest('[data-sactl]');
  if(f){const[mi,n]=f.dataset.safix.split(':').map(Number);f.disabled=true;await saFix(mi,n)}
  else if(u){await tlFixUndo();SA.v++;G.dirty=true}
  else if(c){const w=tlShowWidget();if(w)openTimelineAudit(w)}
});
document.addEventListener('change',e=>{if(e.target.matches('.ga-model'))saSetModel(e.target.value)});
if(SA.who==='show')saInfo();
