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
async function saAsk(text){
  text=String(text||'').trim();if(!text||SA.busy)return;
  SA.msgs.push({who:'tu',text,ts:Date.now()});SA.busy=true;SA.t0=Date.now();SA.v++;G.dirty=true;
  const tick=setInterval(()=>{SA.v++;G.dirty=true},1000);
  const hist=SA.msgs.filter(m=>m.who==='tu'||m.who==='show').map(m=>({role:m.who==='tu'?'user':'assistant',content:m.text}));
  try{
    const r=await fetch('/api/assistant/chat',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({messages:hist,provider:SA.pick.split('|')[0],model:SA.pick.split('|').slice(1).join('|')})});
    const j=await r.json();
    if(j.ok)SA.msgs.push({who:'show',text:j.reply,steps:j.steps||[],model:j.model,sec:j.seconds,fallback:j.fallback||'',ts:Date.now()});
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
    return `<div class="msg show"><em>SHOW · ${hm(m.ts)}${m.model?' · '+esc(m.model):''}${m.sec!=null?' · '+m.sec+' s':''}</em>${saFmt(m.text)}${steps}${fb}</div>`;
  });
  if(SA.busy)rows.push(`<div class="msg show"><em>SHOW</em>sto guardando… ${Math.round((Date.now()-SA.t0)/1000)} s</div>`);
  return rows.join('')||'<p class="dv-empty">Chiedi allo show: stato dei motori, progetti, cue, montaggio della Regia. Risponde guardando lo stato vero, in sola lettura.</p>';
}
/* barra Gaia | Show + modello, aggiornata da gPaint */
function saPaintBar(el){
  el.querySelectorAll('[data-gwho]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.gwho===SA.who)));
  const inp=el.querySelector('.ga-in input');
  if(inp){const ph=SA.who==='show'?'Chiedi allo show…':'Scrivi a Gaia…';if(inp.placeholder!==ph){inp.placeholder=ph;inp.setAttribute('aria-label',SA.who==='show'?'Domanda per l\'assistente dello show':'Messaggio per Gaia')}}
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
document.addEventListener('change',e=>{if(e.target.matches('.ga-model'))saSetModel(e.target.value)});
if(SA.who==='show')saInfo();
