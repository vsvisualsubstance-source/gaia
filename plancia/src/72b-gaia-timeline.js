/* ---------- traccia GAIA della timeline (16/12/2026) ---------- */
// Battute, umore, sogni, ricordi ed eventi per TouchDesigner, al tempo giusto dello show. Le esegue
// il bridge (gaia-timeline.js): quando il tempo dello show PASSA su una cue mentre suona, la manda al
// Node-RED di Gaia (tab Show) su gaia/show/gaia/cue. Un seek non fa partire quello che salta.
// Documento: L.gaiaTimeline = {active, cues:[{time,label,action,text,room,dim,delta}]}
const GAIA_ACTIONS=[['say','🗣 Parla'],['mood','🌡 Umore'],['dream','🌙 Racconta il sogno'],['remember','🧠 Ricorda'],['event','✨ Evento per TD']];
const GAIA_DIMS=[['energy','Energia (0-100)'],['calm','Calma (0-1)'],['curiosity','Curiosità (0-1)'],['social','Socialità (0-1)'],['stress','Stress (0-1)']];
function gaiaDoc(){return L.gaiaTimeline&&Array.isArray(L.gaiaTimeline.cues)?L.gaiaTimeline:{active:false,cues:[]}}
function gaiaCueText(c){
  const a=GAIA_ACTIONS.find(x=>x[0]===c.action)?.[1]||'?';
  if(c.action==='mood')return`${a} ${GAIA_DIMS.find(d=>d[0]===c.dim)?.[0]||c.dim} ${+c.delta>0?'+':''}${+c.delta||0}`;
  return c.text?`${a}: ${c.text}`:a;
}
function gaiaLaneHtml(w,D){
  const cues=[...gaiaDoc().cues].sort((a,b)=>a.time-b.time);
  // eventi, non stati: un blocco corto (fino alla cue dopo, al massimo 4% della timeline)
  const blocks=cues.map((c,i)=>{const e=Math.min(cues[i+1]?.time??D,+c.time+D*.04);
    return`<div class="tl-blk tl-vblk" data-ci="${gaiaDoc().cues.indexOf(c)}" style="left:${c.time/D*100}%;width:${Math.max(0,e-c.time)/D*100}%;--ic:#b48cff" title="${esc(gaiaCueText(c))}"><span>${esc(c.label||'Gaia')}</span><em>${esc(gaiaCueText(c))}</em></div>`}).join('');
  return`<div class="tl-trk"><div class="tl-vhead"><span class="k">GAIA</span>
    <button class="tl-live tl-glive" data-act="glive"${w.readonly?' disabled':''} title="GAIA · TIMELINE: il bridge manda a Gaia le cue quando lo show le attraversa suonando. LIVE: nessuna cue parte">—</button>
    ${w.readonly?'':'<button class="tl-vcue" data-act="gcue" title="Elenco delle cue di Gaia">CUE</button>'}
    </div>
    <div class="tl-vlane tl-tlane" data-trk="gaia"${w.readonly?'':' title="Tocca un punto o un blocco per le cue di Gaia, trascina un blocco per spostarlo"'}><div class="tl-cues">${blocks}</div><span class="tl-vst tl-gst"></span><div class="tl-ph tl-gph"></div></div></div>`;
}
function paintGaiaLane(el,w,D,t){
  const b=el.querySelector('.tl-glive');if(!b)return;
  const on=!!gaiaDoc().active,txt=on?'TIMELINE':'LIVE';
  if(b.textContent!==txt){b.textContent=txt;b.classList.toggle('is-tl',on);b.classList.toggle('is-live',!on)}
  const st=G.gaiaTlSt,last=st?.last&&Date.now()-st.last.at<8000?` · ${st.last.prova?'prova':'mandata'}: ${st.last.label||st.last.action}`:'';
  const msg=(!st?'bridge: nessuno stato':!st.mqtt?'bridge senza MQTT':!st.clock?'nessun orologio dello show':!on?'nessuna cue parte (LIVE)':st.playing?'segue lo show':'show fermo')+last;
  const s=el.querySelector('.tl-gst');if(s&&s.textContent!==msg)s.textContent=msg;
  const ph=el.querySelector('.tl-gph');if(ph&&D>0)ph.style.left=Math.max(0,Math.min(1,t/D))*100+'%';
}
async function toggleGaiaActive(){
  const doc=gaiaDoc(),on=!!doc.active;
  if(!on&&!await uiConfirm('Gaia segue la timeline?\nQuando lo show suona e passa su una cue di Gaia, il bridge la manda a Gaia (parla, umore, sogno, ricordo, evento). Un salto o un seek non fa partire le cue in mezzo.',{ok:'TIMELINE'}))return;
  L.gaiaTimeline={...doc,active:!on};save();refreshShowTimelines();
  showInfo(on?'GAIA LIVE: nessuna cue parte dalla timeline.':'GAIA TIMELINE: il bridge manda le cue a Gaia quando lo show le attraversa.');
}
function openGaiaCueEditor(w,cues,meta={}){
  const D=meta.duration||timelineDuration(w),s=$('#scrim');s.hidden=false;
  cues=cues||gaiaDoc().cues.map(c=>({...c}));
  const rooms=Object.keys(G.brain?.rooms||{}).sort();
  const opt=(v,cur,t)=>`<option value="${esc(v)}"${String(v)===String(cur??'')?' selected':''}>${esc(t)}</option>`;
  const rows=cues.map((c,i)=>`<div class="vcue-row gcue-row" data-v="${i}">
    <label>Posizione<input class="gc-time" value="${esc(formatCueTime(+c.time||0))}" inputmode="decimal"></label>
    <label>Nome<input class="gc-label" value="${esc(c.label||'')}" placeholder="es. Saluto"></label>
    <label>Azione<select class="gc-action">${GAIA_ACTIONS.map(([k,t])=>opt(k,c.action||'say',t)).join('')}</select></label>
    <label class="gc-f gc-f-text">Testo<input class="gc-text" value="${esc(c.text||'')}" placeholder="${c.action==='remember'?'cosa ricordare':c.action==='event'?'nome o testo dell\'evento':'cosa dice Gaia'}"></label>
    <label class="gc-f gc-f-room">Stanza<input class="gc-room" list="gcRooms" value="${esc(c.room||'')}" placeholder="vuoto = casse del Core"></label>
    <label class="gc-f gc-f-dim">Dimensione<select class="gc-dim">${GAIA_DIMS.map(([k,t])=>opt(k,c.dim||'energy',t)).join('')}</select></label>
    <label class="gc-f gc-f-dim">Quanto<input class="gc-delta" value="${esc(c.delta??'')}" inputmode="decimal" placeholder="es. 20 o -0.2"></label>
    <button class="btn sm gc-try" title="Prova adesso: la cue va subito a Gaia">▶</button>
    <button class="btn sm danger gc-del" title="Togli">×</button></div>`).join('');
  s.innerHTML=`<div class="sheet" role="dialog" aria-label="Timeline Gaia">
    <div class="top"><h3>Timeline Gaia</h3><button class="btn ghost" id="gcClose">Chiudi</button></div>
    <p class="hint">Ogni cue parte quando lo show, <b>suonando</b>, passa su quel punto: Gaia <b>parla</b> (in una stanza o dalle casse del Core), sposta il suo <b>umore</b>, <b>racconta</b> l'ultimo sogno, <b>ricorda</b> il momento nella sua memoria o manda un <b>evento</b> alla tela di TouchDesigner. Un salto o un seek non fa partire le cue saltate. Il ▶ prova la cue subito. Queste battute sono scritte: Gaia le dice anche quando è in scena.</p>
    <datalist id="gcRooms">${rooms.map(r=>`<option value="${esc(r)}">`).join('')}</datalist>
    <div class="vcue-list">${rows||'<p class="hint">Nessuna cue di Gaia.</p>'}</div>
    <div class="row"><button class="btn" id="gcAdd">＋ Aggiungi cue di Gaia</button></div>
    <div class="cue-editor-actions"><button class="btn ghost" id="gcCancel">Annulla</button><button class="btn primary" id="gcSave">Salva</button></div>
  </div>`;
  const readRow=r=>{const action=r.querySelector('.gc-action').value,c={time:parseCueTime(r.querySelector('.gc-time').value),label:r.querySelector('.gc-label').value.trim(),action};
    const text=r.querySelector('.gc-text').value.trim(),room=r.querySelector('.gc-room').value.trim();
    if(action==='mood'){c.dim=r.querySelector('.gc-dim').value;c.delta=+String(r.querySelector('.gc-delta').value).replace(',','.')||0}
    else{if(text)c.text=text;if(room&&(action==='say'||action==='dream'))c.room=room}
    return c};
  const read=()=>[...s.querySelectorAll('.gcue-row')].map(readRow);
  // solo i campi che servono all'azione scelta
  const fields=r=>{const a=r.querySelector('.gc-action').value;
    r.querySelector('.gc-f-text').hidden=a==='mood'||a==='dream';r.querySelector('.gc-f-room').hidden=!(a==='say'||a==='dream');
    r.querySelectorAll('.gc-f-dim').forEach(x=>x.hidden=a!=='mood')};
  s.querySelectorAll('.gcue-row').forEach(r=>{fields(r);r.querySelector('.gc-action').onchange=()=>fields(r)});
  s.querySelector('#gcClose').onclick=s.querySelector('#gcCancel').onclick=closeSheet;
  s.querySelector('#gcAdd').onclick=()=>{const cur=read(),last=cur.reduce((m,c)=>Number.isFinite(c.time)?Math.max(m,c.time):m,-10);
    cur.push({time:Math.min(Math.max(0,D-1),last+10),label:`Gaia ${cur.length+1}`,action:'say',text:''});openGaiaCueEditor(w,cur,meta)};
  s.querySelectorAll('.gc-del').forEach(b=>b.onclick=()=>{const cur=read();cur.splice(+b.closest('.gcue-row').dataset.v,1);openGaiaCueEditor(w,cur,meta)});
  s.querySelectorAll('.gc-try').forEach(b=>b.onclick=()=>{const c=readRow(b.closest('.gcue-row')),bad=gaiaCueProblem(c);
    if(bad){showError(bad);return}emit({type:'gaia_cue_test',cue:c},true);showInfo(`Mandata a Gaia: ${gaiaCueText(c)}`)});
  s.querySelector('#gcSave').onclick=()=>{
    const cur=read(),bad=cur.find(c=>!Number.isFinite(c.time)||c.time<0||c.time>=D);
    if(bad){showError(`Cue di Gaia "${bad.label||'?'}": posizione tra 0:00 e prima di ${formatCueTime(D)}.`);return}
    const wrong=cur.map(gaiaCueProblem).find(Boolean);if(wrong){showError(wrong);return}
    L.gaiaTimeline={...gaiaDoc(),cues:cur.sort((a,b)=>a.time-b.time)};
    save();refreshShowTimelines();closeSheet();showInfo(`Timeline Gaia salvata: ${cur.length} cue.`);
  };
}
function gaiaCueProblem(c){
  const n=`Cue di Gaia "${c.label||'?'}"`;
  if((c.action==='say'||c.action==='remember')&&!c.text)return`${n}: scrivi il testo.`;
  if(c.action==='mood'&&!(+c.delta))return`${n}: di quanto si sposta l'umore (es. 20 per l'energia, 0.2 per la calma).`;
  return'';
}
