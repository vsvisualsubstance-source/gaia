/* ---------- timeline: controllo dei difetti e timeline base con Ollama ---------- */
// auditTimeline: regole nel codice, stesse risposte ogni volta, niente modello.
// expandTimelinePlan: dal piano a sezioni di Ollama alle cue delle tracce, calcolo
// deterministico. Le prime due funzioni sono pure: anche modulo Node per i test.
const AUDIT_CHANNELS_HEADS=['dimmer','strobe'];
// d = {cues:[{t,name,sceneId,fade}], duration, bpm, scenes, chases, chaseCues, fx, fxCues, motions, motionCues, laserScenes, laserCues, videoCues, fixtures, groups, footprint}
function auditTimeline(d){
  // fix (24/12): correzione decisa dal codice, la applica chi guarda col pulsante (tlFixApply).
  // op: lightDel {t} | lightFade {t,fade} | lightAdd {t,sceneId,name} | docDel {doc,time,m} | fxDrop {time,id} | motionOff {time};
  // doc: chase | fx | motion | laser | video; m = campi che la cue deve avere (stesso tempo, piu' cue)
  const out=[],add=(level,track,t,msg,fix)=>out.push(fix?{level,track,t,msg,fix}:{level,track,t,msg}),D=+d.duration||0,bpm=+d.bpm>0?+d.bpm:120;
  const del=(doc,c,m)=>({op:'docDel',doc,time:c.time,...(m?{m}:{}),label:'Togli la cue'}),lightDel=c=>({op:'lightDel',t:c.t,label:'Togli la cue'});
  const has=(list,id)=>(list||[]).some(x=>x.id===id),scene=id=>(d.scenes||[]).find(s=>s.id===id);
  const cats=id=>scene(id)?.categories||[],isHeads=id=>{const c=cats(id);return c.length>0&&c.every(x=>x==='heads'||x==='heads_color')};
  const secs=h=>h?.unit==='s'?+h.value||0:(+h?.value||0)*60/bpm;
  const sorted=l=>[...(l||[])].filter(c=>Number.isFinite(+c.time)).sort((a,b)=>a.time-b.time);
  const past=(track,list,doc)=>sorted(list).forEach(c=>{if(D&&c.time>=D)add('errore',track,c.time,`Cue oltre la fine della timeline (${D} s): non partirà mai.`,del(doc,c))});
  // LUCI e TESTE POS.
  const cues=[...(d.cues||[])].sort((a,b)=>a.t-b.t);
  cues.forEach((c,i)=>{
    const track=isHeads(c.sceneId)?'TESTE POS.':'LUCI';
    if(D&&c.t>=D)add('errore',track,c.t,`"${c.name}": oltre la fine della timeline (${D} s), non partirà mai.`,lightDel(c));
    if(c.sceneId&&(d.scenes||[]).length&&!scene(c.sceneId))add('errore',track,c.t,`"${c.name}": la scena "${c.sceneId}" non esiste in DMX Master.`,lightDel(c));
    if(!c.sceneId&&c.scene==null&&!(c.params||[]).length)add('info',track,c.t,`"${c.name}": cue senza scena (solo un segnaposto).`);
    // stesso strato: una cue che tocca le stesse categorie interrompe il fade
    const cc=cats(c.sceneId),next=cues.slice(i+1).find(n=>cats(n.sceneId).some(x=>cc.includes(x)));
    const fade=c.fade!=null?+c.fade:2;
    if(next&&cc.length&&fade>next.t-c.t+.001)add('attenzione',track,c.t,`"${c.name}": il fade di ${fade} s non finisce, "${next.name}" arriva dopo ${(next.t-c.t).toFixed(1)} s.`,
      {op:'lightFade',t:c.t,fade:Math.max(0,Math.floor((next.t-c.t)*10)/10),label:`Fade a ${Math.max(0,Math.floor((next.t-c.t)*10)/10)} s`});
  });
  // scena colore che sulle luci in patch e' uguale alla precedente (2026-11-04: pal_* salvate
  // solo per rig_a, e il progetto ha luci solo su rig_b e ledbar: "sempre azzurre")
  const pg=(d.patchGroups||[]).filter(Boolean);let prevCol=null;
  if(pg.length)cues.forEach(c=>{const sc=scene(c.sceneId),pv=sc?.preview;if(!pv||!cats(c.sceneId).some(x=>x==='palette'||x==='rigs'))return;
    const parts=pg.filter(g=>pv[g]?.palette).map(g=>`${g}: ${pv[g].palette}`);if(!parts.length)return;const sig=parts.join(', ');
    if(prevCol&&prevCol.sig===sig&&prevCol.id!==c.sceneId){const other=Object.keys(pv).filter(g=>!pg.includes(g)&&pv[g]?.palette).join(', ');
      add('attenzione','LUCI',c.t,`"${c.name}" sulle luci in patch è uguale a "${prevCol.name}" (${sig}): ${other?`cambia solo ${other}, che non ${other.includes(',')?'hanno':'ha'} luci. `:''}Ricrea la scena da "Scene dalle palette" con tutti i rig.`)}
    prevCol={sig,id:c.sceneId,name:c.name}});
  if(cues.length&&cues[0].t>0.5)add('info','LUCI',0,`Prima della prima cue (${cues[0].t} s) le luci restano come sono.`);
  // SEQUENZE
  past('SEQUENZE',d.chaseCues,'chase');
  sorted(d.chaseCues).forEach((c,i,l)=>{if(c.chase==='off')return;const ch=(d.chases||[]).find(x=>x.id===c.chase);
    if(!ch){add('errore','SEQUENZE',c.time,'Il chase di questa cue non esiste più.',del('chase',c,{chase:c.chase}));return}
    const bad=ch.steps.filter(s=>s.scene&&(d.scenes||[]).length&&!scene(s.scene)).map(s=>s.scene);
    if(bad.length)add('errore','SEQUENZE',c.time,`"${ch.name}": scene che non esistono: ${[...new Set(bad)].join(', ')}.`);
    if(!ch.steps.some(s=>s.scene))add('errore','SEQUENZE',c.time,`"${ch.name}": nessuna scena negli step.`);
    const fast=Math.min(...ch.steps.map(s=>secs(s.hold||ch.hold)));
    if(fast<.25)add('attenzione','SEQUENZE',c.time,`"${ch.name}": step di ${fast.toFixed(2)} s: dal vivo, via rete, sotto 0,25 s non è preciso.`);
    const end=l[i+1]?.time??D,n=end>c.time&&ch.steps.length?Math.ceil((end-c.time)/Math.max(.05,secs(ch.hold))):0;
    if(n>200&&!d.chasesInTd)add('attenzione','SEQUENZE',c.time,`"${ch.name}": circa ${n} cue in DMX Master, lista molto lunga.`);
    // colori della traccia LUCI coperti dal chase
    const lay=new Set(ch.steps.flatMap(s=>cats(s.scene))),over=cues.filter(q=>q.t>c.time&&q.t<end&&cats(q.sceneId).some(x=>lay.has(x)));
    // dopo "Fermo" resta acceso l'ultimo step finche' una cue luci non cambia quelle categorie
    if(l[i+1]?.chase==='off'){const nx=cues.find(q=>q.t>=end-.001&&cats(q.sceneId).some(x=>lay.has(x))),gap=(nx?nx.t:D)-end;
      // correzione: dopo il Fermo torna la scena luci che c'era prima del chase (sugli stessi strati)
      const prev=[...cues].reverse().find(q=>q.t<=c.time+.001&&q.sceneId&&cats(q.sceneId).some(x=>lay.has(x)));
      if(gap>5)add('attenzione','SEQUENZE',end,`"${ch.name}" si ferma ma resta acceso il suo ultimo step per ${Math.round(gap)} s, fino a ${nx?`"${nx.name}"`:'la fine'}: metti una cue luci dopo il Fermo.`,
        prev?{op:'lightAdd',t:end,sceneId:prev.sceneId,name:prev.name,label:`Rimetti "${prev.name}" dopo il Fermo`}:null)}
    if(over.length)add('attenzione','SEQUENZE',c.time,`"${ch.name}" e la traccia LUCI si sovrappongono: ${over.map(q=>`"${q.name}"`).join(', ')} durerà solo fino allo step dopo.`);
  });
  const total=(d.cues||[]).length+sorted(d.chaseCues).reduce((a,c,i,l)=>{const ch=(d.chases||[]).find(x=>x.id===c.chase);if(!ch)return a;const end=l[i+1]?.time??D;return a+Math.max(0,Math.ceil((end-c.time)/Math.max(.05,secs(ch.hold))))},0);
  if(total>200&&!d.chasesInTd)add('attenzione','SEQUENZE',0,`Circa ${total} cue in DMX Master, quasi tutte dai chase: lista lunga, GO e BACK diventano scomodi.`);
  // EFFETTI
  past('EFFETTI',d.fxCues,'fx');
  const lightsOf=g=>(d.fixtures||[]).filter(f=>f.group===g&&(+f.address>0));
  sorted(d.fxCues).forEach(c=>(c.effects||[]).forEach(id=>{const f=(d.fx||[]).find(x=>x.id===id);
    if(!f){add('errore','EFFETTI',c.time,'Un effetto di questa cue non esiste più.',{op:'fxDrop',time:c.time,id,label:'Togli l\'effetto'});return}
    const g=f.target?.group;if(!g)return;
    const kind=(d.groups||[]).find(x=>x.group===g)?.kind;
    if(!(d.groups||[]).some(x=>x.group===g))add('errore','EFFETTI',c.time,`"${f.name}": il gruppo "${g}" non è in questo progetto.`);
    else if(!lightsOf(g).length)add('attenzione','EFFETTI',c.time,`"${f.name}": il gruppo "${g}" non ha luci, non si vedrà niente.`);
    if(kind==='heads'&&!AUDIT_CHANNELS_HEADS.includes(f.channel||'dimmer'))add('attenzione','EFFETTI',c.time,`"${f.name}": sulle teste funziona il dimmer, non il canale ${f.channel}.`);
    if(kind==='level'&&(f.channel==='color'||f.channel==='white'))add('attenzione','EFFETTI',c.time,`"${f.name}": il gruppo "${g}" ha solo il livello, niente colore.`);
    if(f.channel==='color'&&!f.palette&&!(f.colors||[]).length)add('errore','EFFETTI',c.time,`"${f.name}": effetto colore senza colori.`);
  }));
  // TESTE MOV.
  past('TESTE MOV.',d.motionCues,'motion');
  const mo=sorted(d.motionCues);
  mo.forEach((c,i)=>{if(c.scene==='off')return;const sc=(d.motions||[]).find(x=>x.id===c.scene);
    if(!sc){add('errore','TESTE MOV.',c.time,'Il movimento di questa cue non esiste più.',del('motion',c,{scene:c.scene}));return}
    if(!(d.fixtures||[]).some(f=>f.type==='mh'))add('attenzione','TESTE MOV.',c.time,`"${sc.name}": nel progetto non ci sono teste.`);
    const end=mo[i+1]?.time??D,over=cues.filter(q=>q.t>=c.time&&q.t<end&&isHeads(q.sceneId));
    // correzione: il movimento si ferma quando arriva la prima posizione (se non arriva insieme al movimento)
    const stop=over.find(q=>q.t>c.time+.5);
    if(over.length)add('attenzione','TESTE MOV.',c.time,`"${sc.name}": mentre gira, il movimento vince su pan e tilt: ${over.map(q=>`"${q.name}"`).join(', ')} cambierà solo colore, gobo e dimmer.`,
      stop?{op:'motionOff',time:stop.t,label:`Ferma il movimento a "${stop.name}"`}:null);
  });
  if(mo.length&&mo[mo.length-1].scene!=='off')add('info','TESTE MOV.',mo[mo.length-1].time,'L\'ultimo movimento continua fino alla fine e, in loop, oltre: manca un Fermo.',
    D&&mo[mo.length-1].time<D-1?{op:'motionOff',time:Math.round((D-1)*2)/2,label:'Aggiungi un Fermo alla fine'}:null);
  // LASER e VIDEO
  past('LASER',d.laserCues,'laser');past('PATCHDECK',d.videoCues,'video');
  sorted(d.laserCues).forEach(c=>{if(c.scene&&!has(d.laserScenes,c.scene))add('errore','LASER',c.time,'La scena laser di questa cue non esiste più.',del('laser',c,{scene:c.scene}));
    if(!c.mode&&!c.scene)add('errore','LASER',c.time,'Cue laser senza sorgente né scena.')});
  sorted(d.videoCues).forEach(c=>{if(!c.deck&&!c.show&&c.show!=='')add('info','PATCHDECK',c.time,'Cue PatchDeck senza deck né uscita.')});
  // patch: palette fissata sulla singola luce, vince su quella del rig e le scene non la cambiano
  // (2026-11-04: PAR1 e BAR1 con "Fire Inverted", "sempre azzurre" con qualunque scena)
  const fixed=(d.patchFixtures||[]).filter(f=>f.palette&&f.group!=='heads');
  if(fixed.length&&cues.some(c=>cats(c.sceneId).some(x=>x==='palette'||x==='rigs')))
    add('attenzione','PATCH',0,`${fixed.map(f=>`${f.name} ("${f.palette}")`).join(', ')}: palette fissata sulla luce, le scene colore non la cambiano. Se la luce deve seguire il suo gruppo: pagina Luci, tocca la luce, "Segue il rig".`);
  // patch: indirizzi sovrapposti nello stesso universo
  const fp=d.footprint||(()=>0),spans=(d.fixtures||[]).filter(f=>+f.address>0&&fp(f)>0).map(f=>({f,a:+f.address,b:+f.address+fp(f)-1,u:f.universe}));
  spans.forEach((x,i)=>spans.slice(i+1).forEach(y=>{if(x.u===y.u&&x.a<=y.b&&y.a<=x.b)add('errore','PATCH',0,`${x.f.name} (${x.a}-${x.b}) e ${y.f.name} (${y.a}-${y.b}) si sovrappongono nell'universo ${x.u}.`)}));
  const rank={errore:0,attenzione:1,info:2};
  return out.sort((a,b)=>rank[a.level]-rank[b.level]||a.t-b.t);
}
// montaggio della Regia del progetto (24/12): stesse righe di auditTimeline (level, track, t, msg, fix).
// set = set della Regia v8 (tl.tracks: black | clip (ch) | audio, items {id,t,d,fi,fo,src,txt});
// duration = durata dello show (la timeline della Plancia); files = cartella video (percorsi relativi), null = non letta.
// fix: rgDel {tr,it} | rgTrim {tr,it,d} | rgFades {tr,it,fi,fo} (tr/it = id di traccia e clip) | rgLane {tr} | rgThru {ch}
function auditRegia(set,{duration=0,files=null}={}){
  const out=[],add=(level,track,t,msg,fix)=>out.push(fix?{level,track,t,msg,fix}:{level,track,t,msg}),D=+duration||0;
  const tracks=set&&set.tl&&Array.isArray(set.tl.tracks)?set.tl.tracks:[];
  const r1=v=>Math.floor(v*10)/10,name=x=>x.type==='black'?'REGIA NERO':x.type==='audio'?'REGIA AUDIO':'REGIA CH'+((+x.ch||0)+1);
  const lbl=it=>{if(it.txt&&it.txt.text)return String(it.txt.text);const s=String(it.src||'');const n=/^[ma]:/.test(s)?s.slice(2).split(/[\\/]/).pop().replace(/\.[a-z0-9]{2,4}$/i,'').trim():(s||'clip')+(it.look&&it.look.nome?' '+it.look.nome:'');return n.length>32?n.slice(0,30).trim()+'…':n};
  for(const x of tracks){
    const items=(Array.isArray(x.items)?x.items:[]).filter(it=>Number.isFinite(+it.t)).sort((a,b)=>a.t-b.t),trk=name(x);
    if(!items.length)continue;
    if(x.mute&&x.type!=='black')add('info',trk,+items[0].t,`La traccia è muta: le sue ${items.length} clip non ${x.type==='audio'?'si sentono':'si vedono'}.`);
    items.forEach((it,i)=>{
      const t=+it.t,d=Math.max(0,+it.d||0),nm=`"${lbl(it)}"`,ref={tr:x.id,it:it.id},next=items[i+1];
      if(D&&t>=D)add('errore',trk,t,`${nm} parte dopo la fine dello show (${D} s): non ${x.type==='audio'?'si sentirà':'si vedrà'} mai.`,{op:'rgDel',...ref,label:'Togli la clip'});
      else if(D&&t+d>D+.5)add('info',trk,t,`${nm} va oltre la fine dello show di ${Math.round(t+d-D)} s.`,{op:'rgTrim',...ref,d:r1(D-t),label:'Accorciala alla fine dello show'});
      // sull'AUDIO i brani che si accavallano sono il mix (dissolvenza incrociata): voluto
      if(x.type!=='audio'&&next&&+next.t<t+d-.05&&+next.t>t)add('attenzione',trk,+next.t,`${nm} e "${lbl(next)}" si sovrappongono per ${(t+d-next.t).toFixed(1)} s sullo stesso canale.`,{op:'rgTrim',...ref,d:r1(next.t-t),label:`Accorcia ${nm} fino a "${lbl(next)}"`});
      const fi=Math.max(0,+it.fi||0),fo=Math.max(0,+it.fo||0);
      if(x.type!=='black'&&d>0&&fi+fo>d+.01){const k=d/(fi+fo);
        add('attenzione',trk,t,`${nm}: le dissolvenze (entra ${fi} s, esce ${fo} s) sono più lunghe della clip (${d} s).`,{op:'rgFades',...ref,fi:r1(fi*k),fo:r1(fo*k),label:`Dissolvenze a ${r1(fi*k)} + ${r1(fo*k)} s`})}
      if(Array.isArray(files)&&files.length&&/^m:/.test(String(it.src||''))){const f=String(it.src).slice(2).replace(/\\/g,'/');
        if(!files.some(r=>{r=String(r).replace(/\\/g,'/');return r===f||r.endsWith('/'+f)}))add('errore',trk,t,`${nm}: il file non c'è nella cartella video del motore.`)}
    });
  }
  // 29/12: canali accesi dalla timeline senza clip, e clip a mezza luce per il crossfader
  const lanes=tracks.filter(x=>x.type==='auto'&&!x.mute).map(x=>({x,keys:(Array.isArray(x.keys)?x.keys:[]).filter(k=>k&&Number.isFinite(+k.t)&&Number.isFinite(+k.v)).sort((a,b)=>a.t-b.t)})).filter(l=>l.keys.length);
  const conClip=i=>tracks.some(x=>x.type==='clip'&&+x.ch===i&&(x.items||[]).length),chs=set&&Array.isArray(set.ch)?set.ch:[];
  for(const {x,keys} of lanes){const m=/^ch\.(\d+)\.fader$/.exec(x.path||'');if(!m||conClip(+m[1]))continue;
    const i=+m[1],src=chs[i]?.src,k=keys.find(k=>+k.v>.01);if(!k||!chs[i]||!src||src==='none'||src==='black')continue;
    // la salita parte dalla chiave prima
    const j=keys.indexOf(k),da=j>0&&x.mode!=='step'?keys[j-1].t:k.t;
    add('attenzione','REGIA CH'+(i+1),+da,`L'automazione del fader alza CH${i+1} fino a ${Math.round(Math.max(...keys.map(k=>+k.v))*100)}%, ma sul canale non ci sono clip: si vede la sua sorgente (${src}).`,{op:'rgLane',tr:x.id,label:`Togli l'automazione del fader di CH${i+1}`})}
  const xl=lanes.find(l=>l.x.path==='xf'),mosso=xl&&new Set(xl.keys.map(k=>+k.t)).size>1&&Math.max(...xl.keys.map(k=>+k.v))-Math.min(...xl.keys.map(k=>+k.v))>.05;
  if(!mosso){const xf=xl?+xl.keys[xl.keys.length-1].v:+(set&&set.xf)||0,giu=chs.map((c,i)=>i).filter(i=>conClip(i)&&(chs[i].ab==='A'&&xf>.05||chs[i].ab==='B'&&xf<.95));
    if(giu.length)add('attenzione','REGIA',0,`Clip più scure: ${giu.map(i=>`CH${i+1} è su ${chs[i].ab} e si vede al ${Math.round((chs[i].ab==='A'?1-xf:xf)*100)}%`).join(', ')}, per il crossfader fermo a ${Math.round(xf*100)}%.`,{op:'rgThru',ch:giu,label:`Metti ${giu.map(i=>'CH'+(i+1)).join(' e ')} su THRU`})}
  const rank={errore:0,attenzione:1,info:2};
  return out.sort((a,b)=>rank[a.level]-rank[b.level]||a.t-b.t);
}
// palco (24/12): le luci del progetto e la patch di DMX Master, stesse righe (level, track 'PALCO', t 0, msg, fix).
// d = {fixtures, groups:[{group,label}], isDmx(f), footprint(f) -> canali o null (modello sconosciuto),
//      patch: {missing,extra,changed,noRig} (projectPatchIssues) o null se DMX Master non e' collegato}
// fix: patchSend = ⇪ TD della Pianta (syncAllFixtures: aggiunge e aggiorna, non toglie niente). Indirizzi,
// gruppi e modelli no: l'indirizzo deve essere quello della luce vera, gruppo e modello sono una scelta.
function auditStage(d){
  const out=[],add=(level,msg,fix)=>out.push(fix?{level,track:'PALCO',t:0,msg,fix}:{level,track:'PALCO',t:0,msg});
  const nm=f=>f.name||f.id||'luce',few=a=>a.slice(0,6).join(', ')+(a.length>6?` e altre ${a.length-6}`:''),isDmx=d.isDmx||(()=>true);
  const all=(d.fixtures||[]).filter(f=>f&&isDmx(f)),on=all.filter(f=>f.enabled!==false),groups=d.groups||[];
  const noAddr=on.filter(f=>!(+f.address>0));
  if(noAddr.length)add('errore',`${noAddr.length===1?'Una luce è':noAddr.length+' luci sono'} senza indirizzo DMX e non si accendono: ${few(noAddr.map(nm))}. L'indirizzo si mette nella Pianta, uguale a quello della luce vera.`);
  on.filter(f=>+f.address>0).forEach(f=>{const fp=d.footprint?d.footprint(f):null;
    if(fp==null)add('attenzione',`${nm(f)}: il modello "${f.model||'?'}" non c'è né in DMX Master né nel progetto, non so quanti canali usa.`);
    else if(+f.address+fp-1>512)add('errore',`${nm(f)} (${f.address}-${+f.address+fp-1}) esce dall'universo ${f.universe||1}: i canali oltre il 512 non esistono.`)});
  const known=new Set(groups.map(g=>g.group)),noGroup=on.filter(f=>!f.group),badGroup=on.filter(f=>f.group&&groups.length&&!known.has(f.group));
  if(noGroup.length)add('attenzione',`${few(noGroup.map(nm))}: senza gruppo, scene ed effetti per gruppo non ${noGroup.length>1?'le':'la'} toccano.`);
  [...new Set(badGroup.map(f=>f.group))].forEach(g=>add('attenzione',`Il gruppo "${g}" (${few(badGroup.filter(f=>f.group===g).map(nm))}) non è tra i gruppi del progetto.`));
  const empty=groups.filter(g=>!on.some(f=>f.group===g.group)).map(g=>g.label||g.group);
  if(empty.length&&on.length)add('info',`Gruppi senza luci: ${few(empty)}. Le scene su ${empty.length>1?'questi gruppi':'questo gruppo'} non si vedono.`);
  const off=all.filter(f=>f.enabled===false);
  if(off.length)add('info',`${off.length===1?'Una luce è spenta':off.length+' luci sono spente'} nel progetto: ${few(off.map(nm))}.`);
  const p=d.patch;
  if(p===null&&all.length)add('info','DMX Master non è collegato: la patch non è confrontata con quella vera.');
  if(p){const send={op:'patchSend',label:'Manda la Pianta a DMX Master (⇪ TD)'};
    if(p.missing.length)add('errore',`${p.missing.length===1?'Una luce del progetto non è':p.missing.length+' luci del progetto non sono'} in DMX Master e non si accendono: ${few(p.missing)}.`,send);
    if(p.changed.length)add('errore',`${few(p.changed)}: indirizzo o gruppo diverso in DMX Master, le scene vanno sui canali sbagliati.`,send);
    if(p.noRig.length)add('attenzione',`${few(p.noRig)}: in DMX Master senza rig, le scene per rig non ${p.noRig.length>1?'le':'la'} toccano.`);
    if(p.extra.length)add('info',`${p.extra.length===1?'Una luce c\'è':p.extra.length+' luci ci sono'} solo in DMX Master (forse di un altro show): ⇪ TD non le toglie, ⇩ TD le importa nel progetto.`)}
  const rank={errore:0,attenzione:1,info:2};
  return out.sort((a,b)=>rank[a.level]-rank[b.level]);
}
// piano a sezioni -> cue. Una traccia riceve una cue solo quando cambia qualcosa.
function expandTimelinePlan(plan,{duration=null,videoOut=false}={}){
  const warnings=[],secs=(Array.isArray(plan?.sections)?plan.sections:[]).filter(s=>+s?.seconds>0);
  if(!secs.length)return{duration:duration||180,bpm:+plan?.bpm||120,cues:[],chaseCues:[],fxCues:[],motionCues:[],laserCues:[],videoCues:[],evCues:[],gaiaCues:[],warnings:['Il piano non contiene sezioni.']};
  const sum=secs.reduce((a,s)=>a+ +s.seconds,0),D=plan.esatta?sum:Math.max(10,Math.min(3600,+duration||sum)),k=D/sum;
  if(duration&&Math.abs(k-1)>.05)warnings.push(`Il modello ha previsto ${Math.round(sum)} s: sezioni adattate ai ${D} s chiesti.`);
  // 29/12: sezioni prese dai brani (planMusic): i cambi stanno sulle battute, niente mezzi secondi
  const round=plan.esatta?t=>Math.round(t*1000)/1000:t=>Math.round(t*2)/2,cues=[],chaseCues=[],fxCues=[],motionCues=[],laserCues=[],videoCues=[],evCues=[],gaiaCues=[];
  let t=0,chase='',fx='[]',motion='',laser='',scene='',heads='',patch=null,deck='B',ev='',gE=null;
  secs.forEach((s,i)=>{
    const at=round(t),name=String(s.name||`Sezione ${i+1}`).replace(/>/g,'›').trim().slice(0,40);
    if(s.scene&&s.scene!==scene){cues.push({t:at,name,targets:`@${s.scene}`});scene=s.scene}
    // col movimento acceso il motore vince su pan e tilt: la posizione non servirebbe
    if(s.heads&&!s.motion&&s.heads!==heads){cues.push({t:+(at+.5).toFixed(2),name:`${name}: teste`,targets:`@${s.heads}`});heads=s.heads}
    if((s.chase||'')!==chase){chaseCues.push({time:at,label:s.chase?name:'',chase:s.chase||'off'});chase=s.chase||''}
    const e=[...new Set((s.effects||[]).filter(Boolean))],ek=JSON.stringify(e);
    if(ek!==fx){fxCues.push({time:at,label:e.length?name:'',effects:e});fx=ek}
    if((s.motion||'')!==motion){motionCues.push({time:at,label:s.motion?name:'',scene:s.motion||'off'});motion=s.motion||''}
    if((s.laser||'')!==laser){laserCues.push(s.laser?{time:at,label:name,cube:'all',mode:'scene',scene:s.laser}:{time:at,label:'Spento',cube:'all',mode:'off',scene:''});laser=s.laser||''}
    // PatchDeck: la patch nuova va sul deck libero e si dissolve (lenta nelle parti calme, secca nei picchi)
    if(+s.patch>0&&+s.patch!==patch){deck=deck==='A'?'B':'A';const e=+s.energy;
      videoCues.push({time:at,label:name,deck,patch:+s.patch,show:deck,fade:!videoCues.length?0:s.tipo==='drop'?.25:e<40?4:e<70?2:.5,fx:{}});patch=+s.patch}
    // VIDEO MOTORE: dissolvenza incrociata come PatchDeck; le clip in loop finche' non cambia
    // sul drop il taglio e' netto: con la dissolvenza arriverebbe dopo
    if(s.video&&s.video!==ev){const e=+s.energy;evCues.push({time:at,label:name,fade:!evCues.length?0:s.tipo==='drop'?.25:e<40?4:e<70?2:.5,src:s.video,...(String(s.video).startsWith('m:')?{in:0,loop:true}:{})});ev=s.video}
    // GAIA: l'umore segue la curva dell'energia (salti di 25 o piu', meta' del salto), poi la battuta
    if(Number.isFinite(+s.energy)){const e=+s.energy;if(gE!=null&&Math.abs(e-gE)>=25)gaiaCues.push({time:at,label:`${name}: umore`,action:'mood',dim:'energy',delta:Math.round((e-gE)/2)});gE=e}
    if(s.say)gaiaCues.push({time:+(at+1).toFixed(1),label:name,action:'say',text:String(s.say)});
    t+=+s.seconds*k;
  });
  if(videoOut&&evCues.length)evCues.push({time:Math.max(0,round(D-4)),label:'Fine',fade:4,src:'stop'});
  return{duration:Math.round(D),bpm:+plan?.bpm>0?+plan.bpm:null,cues,chaseCues,fxCues,motionCues,laserCues,videoCues,evCues,gaiaCues,sections:secs.map(s=>({...s,seconds:plan.esatta?+s.seconds:Math.round(+s.seconds*k)})),warnings};
}
// Musica per la timeline: la sceglie il CODICE dalla libreria analizzata, non il modello (che non la
// conosce). Per ogni brano: energia dal volume (LUFS, o RMS per le analisi vecchie) e dal BPM, vicino al
// tempo dello show (anche meta'/doppio), tonalita' che si mixa col brano prima (Camelot), mai lo stesso
// due volte. Un brano suona fino alla sua fine (agganciata al confine di sezione vicino), poi il successivo
// con dissolvenza; in fondo sfuma. rnd: 0 = sempre il migliore, >0 = uno a caso tra i migliori (↻).
function tlTrackEnergy(t){
  const loud=t.lufs!=null?(+t.lufs+16)/8:t.rms_db!=null?(+t.rms_db+20)/12:.5;
  return Math.max(0,Math.min(100,Math.round(loud*80+(+t.bpm>0?(+t.bpm-118)*1.2:0)+10)));
}
function tlCamelotOk(a,b){const m=/^(\d{1,2})([AB])$/,x=m.exec(a||''),y=m.exec(b||'');if(!x||!y)return null;
  const d=((+x[1]-+y[1])%12+12)%12;return x[2]===y[2]?d===0||d===1||d===11:d===0}
// brani adatti: analizzati, col disco collegato e, se il testo nomina cartelle, artisti o titoli, solo quelli
function tlMusicPool(tracks,prompt,warnings){
  let pool=(tracks||[]).filter(t=>+t.seconds>=60&&!t.offline&&+t.bpm>0);
  if(!pool.length){warnings.push('Nessun brano analizzato in libreria (o i dischi sono scollegati): fai "Analizza…" nella Console Audio.');return pool}
  // parole del testo che sono cartelle, artisti o titoli: restringono la scelta (es. "techno", "Art Of Tones")
  const words=String(prompt).toLowerCase().match(/[a-zà-ù0-9]{4,}/g)||[],STOP=new Set(['show','minuti','secondi','intro','strofa','break','drop','finale','lenta','lento','veloce','teste','laser','strobo','movimento','colori','calda','caldo','fredda','bianco','rosso','blu','verde','ambra','magenta','viola','giallo','luci','musica','brano','brani','sezione','che','spegne','dopo','prima','poi','con','senza']);
  const hit=t=>words.filter(w=>!STOP.has(w)&&`${t.folder||''} ${t.artist||''} ${t.title||''}`.toLowerCase().includes(w));
  const narrowed=pool.filter(t=>hit(t).length);
  if(narrowed.length>=2){pool=narrowed;warnings.push(`musica: ${narrowed.length} brani che corrispondono a "${[...new Set(narrowed.flatMap(hit))].join(', ')}".`)}
  if(pool.every(t=>t.lufs==null))warnings.push('musica: libreria senza LUFS (analisi vecchia), energia stimata dall\'RMS: fai "Analizza…" per l\'analisi 3.');
  return pool;
}
// quanto un brano sta male in un punto (0 = perfetto): energia, BPM (anche meta' e doppio), tonalita', gia' usato
function tlTrackScore(x,{E,B,prev,used}){
  const bp=B?Math.min(...[1,.5,2].map(m=>Math.abs(x.bpm*m-B)/B))*100:0,k=prev?tlCamelotOk(x.camelot,prev.camelot):null;
  return Math.abs(tlTrackEnergy(x)-E)+bp*6+(k===false?25:0)+(used.has(x.id)?1e4:0);
}
// velocita' di un brano ai BPM dello show, anche a meta' o doppio; null = piu' del 25% (come ritmo() in audio-timeline.js)
function tlRitmo(show,bpm){
  if(!(show>0)||!(bpm>0))return null;
  let r=Infinity;for(const m of[1,.5,2]){const x=show/(bpm*m);if(Math.abs(x-1)<Math.abs(r-1)-1e-9)r=x}
  return Math.abs(r-1)<=.25+1e-9?r:null;
}
// tonalita' che si sente a quella velocita': il motore non la tiene ferma (KEY e' solo la scelta), un semitono = 7 posti
function tlTonalita(c,rate){const m=/^(\d{1,2})([AB])$/.exec(c||''),s=Math.round(12*Math.log2(rate||1));return m&&s?((+m[1]-1+7*s)%12+12)%12+1+m[2]:c}
// BPM dello show quando nessuno li ha scritti: quelli del brano piu' adatto all'inizio
function tlBpmShow(pool,E){return Math.round(pool.map(x=>[tlTrackScore(x,{E,B:0,prev:null,used:new Set()}),x]).sort((a,b)=>a[0]-b[0])[0][1].bpm)}
// brani che arrivano ai BPM dello show, con velocita' e tonalita' che si sentira'
function tlAlTempo(pool,B,warnings){
  const l=pool.map(x=>({...x,rate:tlRitmo(B,+x.bpm)})).filter(x=>x.rate).map(x=>({...x,camelot:tlTonalita(x.camelot,x.rate)}));
  if(!l.length)warnings.push(`musica: nessun brano arriva a ${B} BPM (entro il 25%): cambia i BPM dello show.`);
  return l;
}
function tlVeloci(picks,B,warnings){const l=picks.filter(p=>Math.abs(p.rate-1)>.06);
  if(l.length)warnings.push(`musica: a ${B} BPM ${l.slice(0,3).map(p=>`"${p.title}" va ${tlPerc(p.rate)}`).join(', ')}${l.length>3?` e altri ${l.length-3}`:''}: cambia anche la tonalità, si sente. Non c'era di più vicino.`)}
function tlPerc(r){const p=Math.round((r-1)*100);return(p>0?'+':'')+p+'%'}
function planAudio(outline,tracks,{bpm=0,prompt='',duration=0,rnd=0,seed=1}={}){
  const secs=(outline?.sections||[]).filter(s=>+s.seconds>0),warnings=[];
  const D=+duration||secs.reduce((a,s)=>a+ +s.seconds,0);
  const tutti=tlMusicPool(tracks,prompt,warnings);
  if(!tutti.length)return{cues:[],picks:[],warnings};
  const B=+bpm>0?+bpm:tlBpmShow(tutti,+(secs[0]?.energy??50)),pool=tlAlTempo(tutti,B,warnings).map(x=>({...x,seconds:x.seconds/x.rate}));
  if(!pool.length)return{cues:[],picks:[],warnings};
  let r=seed>>>0||1;const rand=()=>(r=(r*1664525+1013904223)>>>0)/4294967296;
  const bounds=[];{let t=0;secs.forEach(s=>{bounds.push({t,s});t+=+s.seconds})}
  const secAt=t=>{let b=bounds[0];for(const x of bounds)if(x.t<=t+.01)b=x;return b?.s};
  const cues=[],picks=[],used=new Set();let t=0,prev=null;
  while(t<D-30&&cues.length<40){
    // energia media dei prossimi 60 s: il brano deve reggere la parte che copre
    let eSum=0,n=0;for(let u=t;u<Math.min(D,t+60);u+=5){eSum+=+(secAt(u)?.energy??50);n++}const E=eSum/Math.max(1,n);
    const ranked=pool.map(x=>[tlTrackScore(x,{E,B,prev,used}),x]).sort((a,b)=>a[0]-b[0]),top=ranked.slice(0,rnd?Math.min(4,ranked.length):1);
    const pick=top[Math.floor(rand()*top.length)][1];
    const fade=cues.length?4:0,sec=secAt(t);
    cues.push({time:Math.round(t*2)/2,label:sec?.name||`Musica ${cues.length+1}`,fade,src:{kind:'track',id:pick.id}});
    picks.push({time:t,id:pick.id,title:pick.title,artist:pick.artist,bpm:pick.bpm,rate:pick.rate,camelot:pick.camelot,energy:tlTrackEnergy(pick),match:prev?tlCamelotOk(pick.camelot,prev.camelot):null});
    used.add(pick.id);prev=pick;
    // fine del brano: al confine di sezione entro 30 s prima della fine, se c'e'
    // ...ma un salto d'energia forte (break -> drop) cambia brano li', se il brano ha suonato almeno 45 s
    const end=t+(+pick.seconds)-8,jump=bounds.find(b=>b.t>=t+45&&b.t<end&&b.t<=D-45&&Math.abs(+b.s.energy-E)>=40);
    const near=bounds.filter(b=>b.t>t+30&&b.t<=end&&b.t>=end-30).pop();
    t=jump?jump.t:near?near.t:end;
  }
  const last=picks[picks.length-1],lastEnd=last?last.time+(+(pool.find(x=>x.id===last.id)?.seconds)||0):0;
  // il brano finisce dopo lo show: sfuma; se finisce prima resta silenzio (avviso)
  if(lastEnd<D-2)warnings.push(`musica: l'ultimo brano finisce a ${Math.floor(lastEnd/60)}:${String(Math.round(lastEnd%60)).padStart(2,"0")}, ${Math.round(D-lastEnd)} s prima della fine.`);
  if(lastEnd>D)cues.push({time:Math.max(0,Math.round((D-4)*2)/2),label:'Fine musica',fade:4,src:{kind:'stop',id:''}});
  tlVeloci(picks,B,warnings);
  return{cues,picks,warnings,bpm:B};
}
if(typeof module==='object'&&module.exports)module.exports={auditTimeline,auditRegia,auditStage,expandTimelinePlan,planAudio,tlMusicPool,tlTrackScore,tlTrackEnergy,tlCamelotOk,tlRitmo,tlTonalita,tlAlTempo,tlBpmShow,tlVeloci};
// ---- UI (solo nel browser)
function timelineAuditData(w){
  const scenes=tdScenes(),cues=L.tlTdDirty||w.cues?parseCues(w):timelineCues(w); // quello che partirebbe con ⇪ TD
  return{cues,duration:timelineDuration(w),bpm:+w.bpm||hmBpm(),scenes,chases:chases(),chaseCues:chaseDoc().cues,fx:lightFx(),fxCues:fxDoc().cues,motions:hmScenes(),motionCues:hmDoc().cues,
    chasesInTd:chaseTdReady(),patchFixtures:(tdParams().dmx_fixtures||[]).filter(f=>f.enabled!==0),patchGroups:[...new Set((tdParams().dmx_fixtures||[]).filter(f=>f.enabled!==0&&f.group!=='heads').map(f=>f.group))],laserScenes:laserScenes(),laserCues:laserDoc().cues,videoCues:videoDoc().cues,fixtures:L.fixtures,groups:groupsOf(),footprint:f=>modelFootprint(f.model||typeDefaultModel(f.type))||0};
}
// timeline + montaggio della Regia del progetto (corsie REGIA), in un elenco solo
const rgAuditOpts=w=>({duration:timelineDuration(w),files:EVL.files&&EVL.files.length?EVL.files:null});
// palco: luci del progetto e patch vera di DMX Master (se collegato da meno di 2 minuti)
function stageAuditData(){
  const isDmx=f=>!!FIX_TYPES[f.type]?.ch,d=G.devices[dmxId()],td=d?.params?.dmx_fixtures,local=(L.fixtures||[]).filter(isDmx);
  const live=Array.isArray(td)&&devAge(d)<120000;
  return{fixtures:L.fixtures||[],groups:groupsOf(),isDmx,footprint:f=>modelFootprint(f.model||typeDefaultModel(f.type)),
    patch:live?projectPatchIssues(local,td,DMX_LAYOUT.fixtures,g=>normGroupName(g,groupsOf())):null};
}
function showAuditList(w){
  const tl=auditTimeline(timelineAuditData(w)),rg=RGS.set&&RGS.id===L._projectId?auditRegia(RGS.set,rgAuditOpts(w)):[],st=auditStage(stageAuditData());
  const rank={errore:0,attenzione:1,info:2};
  return[...tl,...rg,...st].sort((a,b)=>rank[a.level]-rank[b.level]||a.t-b.t);
}
function openTimelineAudit(w){
  if(!EVL.files)evLoadFiles();
  const list=showAuditList(w),s=$('#scrim');s.hidden=false;
  const n=l=>list.filter(x=>x.level===l).length,dirty=L.tlTdDirty&&isShowTimeline(w)&&showClock.authority;
  s.innerHTML=`<div class="sheet" role="dialog" aria-label="Controllo timeline">
    <div class="top"><h3>✓ Controllo dello show</h3><button class="btn ghost" id="auClose">Chiudi</button></div>
    <p class="hint"><b>${n('errore')} errori</b> · ${n('attenzione')} da guardare · ${n('info')} note. Il controllo non cambia niente.${dirty?' <b class="pr-dirty">Ci sono modifiche non ancora mandate a DMX Master (⇪ TD).</b>':''}</p>
    ${TLFIX.undo?`<div class="row"><button class="btn sm" id="auUndo">↶ Annulla: ${esc(TLFIX.undo.label)}</button></div>`:''}
    <div class="tla-list">${list.map((x,i)=>`<div class="tla-row ${x.level}"><i>${x.level}</i><b>${esc(x.track)}</b><span>${formatCueTime(x.t)}</span><p>${esc(x.msg)}${x.fix?` <button class="btn sm tla-fix" data-aufix="${i}">${esc(x.fix.label)}</button>`:''}</p></div>`).join('')||'<p class="hint">Nessun problema trovato.</p>'}</div>
  </div>`;
  s.querySelector('#auClose').onclick=closeSheet;
  s.querySelectorAll('[data-aufix]').forEach(b=>b.onclick=async()=>{await tlFixApply(w,list[+b.dataset.aufix]);openTimelineAudit(w)});
  if(s.querySelector('#auUndo'))s.querySelector('#auUndo').onclick=async()=>{await tlFixUndo();openTimelineAudit(w)};
}
/* ---------- correzioni del controllo (24/12): le decide il codice (fix di auditTimeline), le applica
   chi guarda col pulsante, dal controllo o dalla chat dello show. Una alla volta, con Annulla.
   Mai in scena o con la timeline che va. ---------- */
const TLFIX={undo:null,v:0};
const TLFIX_DOCS={chase:'chaseTimeline',fx:'fxTimeline',motion:'headTimeline',laser:'laserTimeline',video:'videoTimeline'};
const tlFixKey=x=>x&&x.fix?JSON.stringify([x.track,x.msg,x.fix]):'';
// la timeline dello show, anche se non e' nella pagina aperta (la chat sta nella pagina Gaia)
function tlShowWidget(){for(const p of L.pages||[])for(const o of p.widgets||[])if(o.type==='timeline'&&isShowTimeline(o))return o;return null}
function tlFixBlocked(w){
  if(typeof SA==='object'&&SA.inScena)return'in scena (show caricato o modalità show): niente correzioni';
  if(G.showRun)return`show in corso ("${G.showRun.name}"): niente correzioni`;
  if(rt(w).playing)return'la timeline sta andando: fermala prima di correggere';
  return'';
}
async function tlFixApply(w,item){
  const fix=item&&item.fix;if(!w||!fix)return false;
  const why=tlFixBlocked(w);if(why){showError('Correzione non fatta: '+why+'.');return false}
  // il controllo si rifà adesso: se il problema non c'e' piu' (gia' corretto, timeline cambiata) non si tocca niente
  if(/^rg/.test(fix.op))return rgFixApply(w,item);
  if(fix.op==='patchSend'){
    // ⇪ TD della Pianta, come il pulsante del Palco: aggiunge e aggiorna le luci in DMX Master, non ne toglie
    if(!auditStage(stageAuditData()).some(x=>tlFixKey(x)===tlFixKey(item))){showInfo('Già a posto: progetto e DMX Master coincidono.');return false}
    const n=(L.fixtures||[]).filter(f=>FIX_TYPES[f.type]?.ch).length;
    if(!await uiConfirm(`Mando a DMX Master le ${n} luci della Pianta (indirizzi, gruppi, modelli)? Le luci che ci sono solo in DMX Master restano. Non si annulla da qui: ⇩ TD riporta nel progetto la patch di DMX Master.`,{ok:'⇪ TD'}))return false;
    await syncAllFixtures();TLFIX.v++;G.dirty=true;
    return true;
  }
  if(!auditTimeline(timelineAuditData(w)).some(x=>tlFixKey(x)===tlFixKey(item))){showInfo('Già a posto: il problema non c\'è più nella timeline.');return false}
  const near=(a,b)=>Math.abs(+a-+b)<.01;
  if(fix.op==='lightDel'||fix.op==='lightFade'||fix.op==='lightAdd'){
    const doc=tdFollows(w)?tdTimelineDoc():null;
    const list=doc?timelineFromTD(doc):parseCues(w).map(c=>({t:c.t,name:c.name,targets:cueTargets(c)}));
    const i=fix.op==='lightAdd'?-2:list.findIndex(c=>near(c.t,fix.t));
    if(i===-1){showError('Cue non trovata: riprova dopo che la timeline si è aggiornata.');return false}
    TLFIX.undo={label:fix.label,cues:w.cues,duration:w.duration,bpm:w.bpm,td:!!doc};
    if(fix.op==='lightDel')list.splice(i,1);
    else if(fix.op==='lightAdd'){let t=+(+fix.t).toFixed(2);while(list.some(c=>Math.abs(c.t-t)<.005))t=+(t+.01).toFixed(2);list.push({t,name:fix.name,targets:`@${fix.sceneId}`})}
    else{const parts=String(list[i].targets||'').split(';').map(s=>s.trim()).filter(s=>s&&!/^fade\s*=/i.test(s));parts.push(`fade=${fix.fade}`);list[i].targets=parts.join('; ')}
    w.cues=serializeCues(list.sort((a,b)=>a.t-b.t));
    if(doc){w.duration=Math.max(1,+doc.length||w.duration);if(+doc.bpm>0)w.bpm=+doc.bpm;w.tdBaseRev=doc.rev}
    syncShowWidgets(w);save();refreshShowTimelines();TLFIX.v++;G.dirty=true;
    if(doc){await sendTimelineToTD(w);return true}
  }else{
    const doc=fix.op==='fxDrop'?'fx':fix.op==='motionOff'?'motion':fix.doc,key=TLFIX_DOCS[doc];
    if(!key){showError('Correzione sconosciuta.');return false}
    const cur=L[key]&&Array.isArray(L[key].cues)?L[key]:{cues:[]},cues=cur.cues.map(c=>({...c}));
    const hit=c=>near(c.time,fix.time)&&Object.entries(fix.m||{}).every(([k,v])=>c[k]===v);
    if(fix.op==='docDel'){const i=cues.findIndex(hit);if(i<0){showError('Cue non trovata.');return false}cues.splice(i,1)}
    else if(fix.op==='fxDrop'){const c=cues.find(c=>near(c.time,fix.time)&&(c.effects||[]).includes(fix.id));if(!c){showError('Cue non trovata.');return false}c.effects=c.effects.filter(id=>id!==fix.id)}
    else if(fix.op==='motionOff')cues.push({time:fix.time,label:'',scene:'off'});
    TLFIX.undo={label:fix.label,key,doc:L[key]};
    L[key]={...cur,cues:cues.sort((a,b)=>a.time-b.time)};
    save();refreshShowTimelines();TLFIX.v++;G.dirty=true;
  }
  if(clockFollow(w))tlMarkTd();
  showInfo(`Fatto: ${fix.label.toLowerCase()} (${item.track} ${formatCueTime(item.t)}).${clockFollow(w)?' ⇪ TD per mandarla a DMX Master.':''}`);
  return true;
}
// montaggio della Regia: si cambia il file del progetto dal bridge (con la copia per Annulla), solo a
// Regia chiusa su questo PC: la Regia non rilegge il file, al suo Salva cancellerebbe la correzione
async function rgRunning(){
  try{const j=await fetch('/api/show/regia-running',{cache:'no-store'}).then(r=>r.json());
    if(!j.ok)return j.error||'non so se la Regia è aperta';
    return j.running?'la Regia è aperta su questo PC: salva lì e chiudila, poi riprova (al suo prossimo Salva cancellerebbe la correzione)':''}
  catch(e){return'bridge non raggiungibile: '+e.message}
}
async function rgFixApply(w,item){
  const fix=item.fix,id=L._projectId;
  if(!id){showError('Nessun progetto aperto.');return false}
  const busy=await rgRunning();if(busy){showError('Correzione non fatta: '+busy+'.');return false}
  let j;try{j=await fetch('/api/show/regia-set?id='+encodeURIComponent(id),{cache:'no-store'}).then(r=>r.json())}catch(e){showError('Montaggio non letto: '+e.message);return false}
  if(!j.ok||!j.set){showError('Montaggio della Regia non letto'+(j.error?': '+j.error:'.'));return false}
  if(!auditRegia(j.set,rgAuditOpts(w)).some(x=>tlFixKey(x)===tlFixKey(item))){showInfo('Già a posto: il problema non c\'è più nel montaggio.');rgEnsure(true);return false}
  const set=JSON.parse(JSON.stringify(j.set)),tr=(set.tl.tracks||[]).find(x=>x.id===fix.tr),k=tr?(tr.items||[]).findIndex(x=>x.id===fix.it):-1,clip=fix.op!=='rgLane'&&fix.op!=='rgThru';
  if(clip&&k<0){showError('Clip non trovata nel montaggio.');return false}
  if(fix.op==='rgLane')set.tl.tracks=set.tl.tracks.filter(x=>x.id!==fix.tr||x.type!=='auto');
  else if(fix.op==='rgThru')fix.ch.forEach(i=>{if(set.ch[i])set.ch[i].ab='T'});
  else if(fix.op==='rgDel')tr.items.splice(k,1);
  else if(fix.op==='rgTrim'){const it=tr.items[k];it.d=Math.max(.1,+fix.d);const f=(+it.fi||0)+(+it.fo||0);if(f>it.d){const q=it.d/f;it.fi=Math.floor((+it.fi||0)*q*10)/10;it.fo=Math.floor((+it.fo||0)*q*10)/10}}
  else if(fix.op==='rgFades'){tr.items[k].fi=+fix.fi;tr.items[k].fo=+fix.fo}
  else{showError('Correzione sconosciuta.');return false}
  try{const r=await fetch('/api/show/regia-set?id='+encodeURIComponent(id)+'&backup=1',{method:'PUT',headers:{'content-type':'application/json'},body:JSON.stringify({set})}).then(r=>r.json());
    if(!r.ok){showError('Montaggio non salvato: '+(r.error||'errore'));return false}}
  catch(e){showError('Montaggio non salvato: '+e.message);return false}
  TLFIX.undo={label:fix.label,regia:id};TLFIX.v++;G.dirty=true;rgEnsure(true);
  showInfo(`Fatto nel montaggio della Regia: ${fix.label.toLowerCase()} (${item.track} ${formatCueTime(item.t)}). Si vede alla prossima apertura della Regia.`);
  return true;
}
async function tlFixUndo(){
  const u=TLFIX.undo,w=tlShowWidget();if(!u||!w)return;
  const why=tlFixBlocked(w);if(why){showError('Annulla non fatto: '+why+'.');return}
  if(u.regia){const busy=await rgRunning();if(busy){showError('Annulla non fatto: '+busy+'.');return}
    try{const r=await fetch('/api/show/regia-restore',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({id:u.regia})}).then(r=>r.json());
      if(!r.ok||!r.restored){showError('Annulla non fatto: '+(r.error||'copia del montaggio non trovata'));return}}
    catch(e){showError('Annulla non fatto: '+e.message);return}
    TLFIX.undo=null;TLFIX.v++;G.dirty=true;rgEnsure(true);showInfo(`Annullato nel montaggio: ${u.label.toLowerCase()}.`);return}
  TLFIX.undo=null;
  if(u.key){if(u.doc===undefined)delete L[u.key];else L[u.key]=u.doc}
  else{w.cues=u.cues;w.duration=u.duration;w.bpm=u.bpm;syncShowWidgets(w)}
  save();refreshShowTimelines();TLFIX.v++;G.dirty=true;
  if(u.td){await sendTimelineToTD(w);return}
  if(clockFollow(w))tlMarkTd();
  showInfo(`Annullato: ${u.label.toLowerCase()}.`);
}
// Ollama e' spento di solito: si offre di accenderlo dall'agent che lo gestisce
async function aiRequest(path,body){
  const call=async()=>{const r=await fetch(path,{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify(body)});const d=await r.json();if(!d.ok)throw new Error(d.error||'errore');return d};
  try{return await call()}catch(e){
    const dev=Object.keys(G.devices).find(id=>G.devices[id]?.services?.ollama!==undefined);
    if(!/raggiungibile/.test(e.message)||!dev)throw e;
    if(!await uiConfirm('Ollama è spento. Lo accendo?',{ok:'Accendi'}))throw e;
    devCmd(dev,{action:'enable',service:'ollama'});await new Promise(ok=>setTimeout(ok,6000));
    return call();
  }
}
let lastTlPlan=null;
// Cio' che il modello puo' scegliere, preso dal palco vero: scene che si vedono sulle luci in patch (coi loro
// colori), effetti su gruppi che hanno luci, teste e movimenti solo se ci sono teste. Senza patch: tutto.
function timelineLibrary(){
  const sc=tdScenes(),P=x=>({id:x.id,name:x.name||x.label||x.id}),fx=(tdParams().dmx_fixtures||[]).filter(f=>f.enabled!==0);
  const pg=[...new Set(fx.filter(f=>f.group!=='heads').map(f=>f.group).filter(Boolean))],heads=!fx.length||fx.some(f=>f.group==='heads');
  const kind=s=>sceneKind(s.categories)?.id,stat={scenes:0,scenesAll:0,effects:0,effectsAll:0,heads};
  const pal=v=>String(v||'').replace(/^pal_/,'').replace(/_/g,' ');
  const scenes=sc.filter(s=>kind(s)!=='heads'&&kind(s)!=='strobe').map(s=>{const pv=s.preview&&typeof s.preview==='object'?s.preview:null;
    const on=pv&&pg.length?pg.filter(g=>pv[g]&&(pv[g].palette||pv[g].colors)):null;
    return{...P(s),desc:on?.length?on.map(g=>`${g} ${pal(pv[g].palette)||'colore'}`).join(', ').slice(0,80):'',off:!!(on&&!on.length&&Object.keys(pv).length)}});
  const scenesIn=scenes.filter(s=>!s.off);stat.scenesAll=scenes.length;stat.scenes=scenesIn.length;
  const effects=lightFx().map(f=>({...P(f),off:!!(pg.length&&f.target?.group&&f.target.group!=='heads'&&!pg.includes(f.target.group))||(f.target?.group==='heads'&&!heads),desc:f.target?.group||''}));
  const effectsIn=effects.filter(e=>!e.off);stat.effectsAll=effects.length;stat.effects=effectsIn.length;
  const clean=l=>l.map(({off,...x})=>x);
  return{scenes:clean(scenesIn.length?scenesIn:scenes),heads:heads?sc.filter(s=>kind(s)==='heads').map(P):[],chases:chases().map(P),effects:clean(effectsIn),
    motions:heads?hmScenes().map(P):[],laser:laserScenes().map(P),patches:tlPatches(),video:tlVideoSources(),stat,patched:pg};
}
// patch di PatchDeck coi nomi (patch_labels); quelle in errore di precarico o chiamate "NonAttivo" no. named = quante hanno un nome vero
function tlPatches(){
  if(!devIds('patchdeck').length&&!Object.keys(G.pdm||{}).length)return[];
  const list=pdPatches().map(n=>({id:String(n),name:pdPatchInfo(n).label})).filter(x=>videoPatchState(+x.id)?.state!=='error'&&!/non\s*attiv/i.test(x.name));
  return list;
}
// sorgenti del motore video: generatori e clip della cartella video (al massimo 120 nomi: prima quelle con
// parole della descrizione o della scaletta, poi sparse su tutta la cartella)
function tlVideoSources(words=[]){
  const gens=EV_GENS.filter(g=>!['testcard','black','solid'].includes(g[0])).map(([id,name])=>({id,name:`generatore ${name}`}));
  const files=(EVL.files||[]).filter(f=>/\.(mp4|mov|mkv|webm|avi|m4v)$/i.test(f)),nm=f=>f.split('/').pop().replace(/\.[^.]+$/,'').replace(/[_-]+/g,' ');
  const hit=files.filter(f=>words.some(w=>f.toLowerCase().includes(w))),rest=files.filter(f=>!hit.includes(f)),n=Math.max(0,120-hit.length);
  const spread=rest.length<=n?rest:Array.from({length:n},(_,i)=>rest[Math.floor(i*rest.length/n)]);
  return[...hit.slice(0,120),...spread].map(f=>({id:'m:'+f,name:nm(f)})).concat(gens);
}
const tlPatchesNamed=l=>l.filter(x=>!/^patch \d+$/.test(x.name)).length;
// id: reparto; ai: lo sceglie Ollama (altrimenti il codice)
const TL_DEPTS=[{id:'lights',label:'Luci',hint:'scene, teste, chase, effetti, movimento',ai:true},{id:'laser',label:'Laser',hint:'scene laser',ai:true},
  {id:'patchdeck',label:'PatchDeck',hint:'patch video per sezione, deck alternati con dissolvenza',ai:true},{id:'audio',label:'Audio',hint:'brani dalla libreria per BPM, tonalità ed energia (li sceglie il codice)'},
  {id:'video',label:'Video (Regia)',hint:'look approvati in "Cosa può fare Gaia" e clip della cartella video, con dissolvenza, nel montaggio della Regia (corsie REGIA)',ai:true},{id:'gaia',label:'Gaia',hint:'battute di Gaia nei momenti chiave; il suo umore segue l\'energia',ai:true}];
// piano unito: scaletta + i reparti fatti -> expandTimelinePlan
function tlMergedPlan(p){
  return{bpm:p.outline.bpm,esatta:!!p.outline.esatta,sections:p.outline.sections.map((s,i)=>({...s,...(p.fill.lights?.[i]||{}),...(p.fill.laser?.[i]||{}),...(p.fill.patchdeck?.[i]||{}),...(p.fill.video?.[i]||{}),...(p.fill.gaia?.[i]||{})}))};
}
const tlWhat=f=>[f.lights&&'luci, teste, sequenze, effetti e movimento',f.laser&&'laser',f.patchdeck&&'PatchDeck',f.audio&&'audio',f.video&&'video motore',f.gaia&&'Gaia'].filter(Boolean).join(', ');
const tlVideoOut=p=>/spegn|sfum|buio|nero|chiude|dissolv/i.test(p?.prompt||'');
// cella Audio di una sezione: ▶ dove parte un brano nuovo, ↓ dove continua quello prima
function tlMusicCell(music,z,x){
  const i=(x.sections||[]).indexOf(z),t0=(x.sections||[]).slice(0,i).reduce((a,s)=>a+ +s.seconds,0),t1=t0+ +z.seconds;
  const starts=(lastTlPlan?.fill.audio?.picks||[]).filter(k=>k.time>=t0-.6&&k.time<t1-.6),cur=music(t0+.6);
  const one=k=>`${k.match===false?'<b class="warn" title="Tonalità che non si mixa col brano prima">⚠</b> ':''}▶ ${esc(k.title)} <span class="hint">${Math.round(k.bpm)}${k.rate&&Math.abs(k.rate-1)>.005?` (${tlPerc(k.rate)})`:''} · ${esc(k.camelot||'?')} · en. ${k.energy}${k.time>t0+.5?` · da ${formatCueTime(k.time)}`:''}</span>`;
  return starts.length?starts.map(one).join('<br>'):cur?`<span class="hint">↓ ${esc(cur.title)}</span>`:'—';
}
// cella Video: look del catalogo con la miniatura, o clip
function tlVideoCell(p,lib,id){
  const n=p?.nomi?.[id];if(!n)return esc(lib.video.find(y=>y.id===id)?.name||id);
  return`${n.img?`<img src="/catalogo/${esc(n.img)}" alt="" width="64" height="36" loading="lazy" style="vertical-align:middle;border-radius:3px;margin-right:6px">`:''}${esc(n.nome)}`;
}
// cella Gaia: umore (freccia) e battuta della sezione
function tlGaiaCell(x,z){
  const i=(x.sections||[]).indexOf(z),t0=(x.sections||[]).slice(0,i).reduce((a,s)=>a+ +s.seconds,0),t1=t0+ +z.seconds;
  const cs=(x.gaiaCues||[]).filter(c=>c.time>=t0-.6&&c.time<t1-.6);
  return cs.map(c=>c.action==='mood'?`<span class="hint">${c.delta>0?'▲':'▼'} energia ${c.delta>0?'+':''}${c.delta}</span>`:`🗣 ${esc(c.text)}`).join('<br>')||'—';
}
// ---- i passi, uno per funzione: li usano la finestra (uno alla volta) e "Prepara tutto" (in fila)
async function tlFaiScaletta(p,{bpm=0,model=''}={}){
  const d=await aiRequest('/api/timeline-ai',{step:'outline',prompt:p.prompt,duration:p.duration,model});
  if(!d.plan.sections.length)throw new Error('il modello non ha dato sezioni, riprova');
  if(bpm)d.plan.bpm=bpm;
  Object.assign(p,{bpm,outline:d.plan,fill:{},meta:{outline:{model:d.model,seconds:d.seconds}},corrections:{outline:d.corrections||[]}});delete p.base;
}
async function tlFaiMusica(p,{bpm=0,rnd=false}={}){
  const base=p.base||p.outline;if(!AU.tracks.length)await auLoadLibrary();
  const m=new Map(),get=async id=>{if(!m.has(id)){const d=await fetch('/api/brani/mappe',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({ids:[id]})}).then(r=>r.json());if(!d.ok)throw new Error(d.error||'errore');m.set(id,d.mappe[0]||null)}return m.get(id)};
  const stile=await fetch('/api/brani/stile').then(r=>r.json()).then(d=>d.ok?d:null).catch(()=>null);
  const r=await planMusic(base,AU.tracks,get,{stile,bpm:bpm||base.bpm,prompt:p.prompt,duration:p.duration,rnd:rnd?1:0,seed:Date.now()});
  if(!r.outline)throw new Error(r.warnings[r.warnings.length-1]||'nessun brano adatto');
  p.base=base;p.outline=r.outline;p.bpm=bpm;p.fill={audio:{cues:r.cues,picks:r.picks,bpm:r.bpm,mix:r.mix}};p.corrections={...p.corrections,audio:r.warnings};
}
// un reparto scelto da Ollama sulla scaletta. conGaia = le battute si rifanno insieme: l'umore di adesso non conta
async function tlFaiReparto(p,k,{model='',lib,conGaia=false}){
  if(k==='video'&&EVL.files==null)await evLoadFiles();
  const words=[...new Set(`${p.prompt} ${p.outline.sections.map(z=>`${z.colors} ${z.mood}`).join(' ')}`.toLowerCase().match(/[a-zà-ù]{4,}/g)||[])];
  const dlib=k==='video'?{video:tlVideoSources(words)}:k==='gaia'?{}:lib;
  const d=await aiRequest('/api/timeline-ai',{step:k,prompt:p.prompt,outline:p.outline,lib:dlib,model,
    // look della Regia: ↻ ne propone altri; l'umore lo da' la traccia GAIA, se non la si sta rifacendo
    ...(k==='video'?{seme:p.fill.video?Date.now()%1e6:1,gaia:conGaia||p.fill.gaia?null:{active:!!gaiaDoc().active,cues:gaiaDoc().cues}}:{})});
  p.fill[k]=d.plan.sections;p.meta[k]={model:d.model,seconds:d.seconds};p.corrections[k]=d.corrections||[];if(k==='video')p.nomi=d.nomi||{};
}
function openTimelineAI(w){
  if(!PREP.corre)tlPianoCarica();tlPianoSalva();
  const s=$('#scrim');s.hidden=false;const p=PREP.corre?PREP.piano:lastTlPlan,lib=timelineLibrary(),st=lib.stat;
  const nm=(l,id)=>l.find(y=>y.id===id)?.name||id||'—';
  const models=openTimelineAI.models||[],model=(()=>{try{return localStorage.getItem('tl.aiModel')||''}catch{return''}})();
  const sel=p?.depts||{lights:true,laser:true,patchdeck:true,audio:true,video:true,gaia:true},manca=prepManca(lib),passi=prepPassiOra(),resto=prepDaFare(passi);
  const ol=p?.outline,fill=p?.fill||{},x=ol&&TL_DEPTS.some(d=>fill[d.id])?expandTimelinePlan(tlMergedPlan(p),{duration:p.duration,videoOut:tlVideoOut(p)}):null;
  const music=t=>{const a=fill.audio?.picks||[];let r=null;for(const k of a)if(k.time<=t+.01)r=k;return r};
  const en=v=>`<span class="tl-en" style="--e:${v}%">${v}</span>`;
  const corr=k=>(p?.corrections?.[k]||[]).map(m=>`<p class="hint warn">${esc(m)}</p>`).join('');
  const meta=k=>p?.meta?.[k]?`<span class="hint">(${esc(p.meta[k].model)}, ${p.meta[k].seconds} s)</span>`:'';
  s.innerHTML=`<div class="sheet tl-ai" role="dialog" aria-label="Timeline da descrizione">
    <div class="top"><h3>✨ Timeline da descrizione</h3><button class="btn ghost" id="taClose">Chiudi</button></div>
    <p class="hint">Scrivi come vuoi lo show e premi <b>Prepara tutto</b>: scaletta, brani, luci, laser, PatchDeck, video e battute di Gaia, in fila. Poi guardi il piano e, se ti va, lo applichi. Niente va a DMX Master finché non premi ⇪ TD.</p>
    <label>Descrizione<textarea id="taPrompt" rows="3" placeholder="es. Show di 4 minuti a 124 bpm: intro lenta blu, strofa calda ambra, break con solo bianco, drop con movimento delle teste, strobo e laser, finale rosso che si spegne.">${esc(p?.prompt||'')}</textarea></label>
    <div class="row"><label>Durata (M:SS)<input id="taDur" value="${esc(formatCueTime(p?.duration||timelineDuration(w)))}" inputmode="decimal" style="width:7em"></label>
      <label title="Tutti i brani suonano a questo tempo; si scelgono quelli che ci arrivano entro il 25%. Vuoto = li decide la scaletta">BPM dello show<input id="taBpm" value="${esc(p?.bpm||ol?.bpm||'')}" placeholder="auto" inputmode="decimal" style="width:5em"></label>
      <label>Modello<select id="taModel"><option value="">automatico${openTimelineAI.def?` (${esc(openTimelineAI.def)})`:''}</option>${models.map(m=>`<option${m===model?' selected':''}>${esc(m)}</option>`).join('')}</select></label></div>
    <div class="row">${TL_DEPTS.map(d=>`<label class="chk" title="${esc(manca[d.id]||d.hint)}"><input type="checkbox" data-dept="${d.id}"${sel[d.id]?' checked':''}> ${d.label}${manca[d.id]?' <span class="warn">⚠</span>':''}</label>`).join('')}</div>
    <div class="row">${PREP.corre?'<button class="btn danger" id="taFerma">■ Ferma</button><span class="hint">Puoi chiudere la finestra: continua da solo.</span>':`<button class="btn primary" id="taTutto">✨ Prepara tutto</button>${ol&&resto.length?`<button class="btn" id="taRiprendi" title="Tiene quello che c'è già">▶ Riprendi: ${esc(resto.map(s=>PREP_NOMI[s.id]).join(', '))}</button>`:''}`}<span class="hint" id="taSt"></span></div>
    <div id="taPrep">${prepElenco()}</div>
    <details class="prep-passi"${ol&&!passi.length?' open':''}><summary>Un passo alla volta</summary><p class="hint"><b>1</b> la scaletta, che puoi correggere; <b>2</b> i brani, coi cambi su intro, break e drop veri; <b>3</b> i reparti con la spunta qui sopra.</p>
      <div class="row"><button class="btn" id="taOut">1 · Scaletta</button></div></details>
    ${ol?`<div class="ai-plan"><h4>${ol.esatta?'Scaletta sulla musica':'Scaletta'}: ${ol.sections.length} sezioni · ${formatCueTime(ol.sections.reduce((a,z)=>a+ +z.seconds,0))}${ol.bpm?` · ${ol.bpm} BPM`:''} ${meta('outline')}</h4>
      <table class="ai-table tl-out"><tr><th>Sezione</th>${ol.esatta?'<th>Brano</th>':''}<th>s</th><th>Energia</th><th>Umore</th><th>Colori</th><th></th></tr>${ol.sections.map((z,i)=>`<tr data-i="${i}">
        <td><input data-f="name" value="${esc(z.name)}"></td>${ol.esatta?`<td>${i&&ol.sections[i-1].brano===z.brano?'<span class="hint">↓</span>':`<a href="/brani/?id=${esc(z.brano)}" target="_blank" title="Apri la mappa del brano: ascolta e correggi i cambi">${esc(z.titolo)}</a>`}</td><td>${Math.round(z.seconds)}</td>`:`<td><input data-f="seconds" value="${z.seconds}" inputmode="decimal" style="width:4em"></td>`}
        <td><input data-f="energy" type="range" min="0" max="100" value="${z.energy}"> ${en(z.energy)}</td><td><input data-f="mood" value="${esc(z.mood||'')}"></td><td><input data-f="colors" value="${esc(z.colors||'')}"></td>
        <td><button class="btn ghost sm" data-del="${i}" title="Togli la sezione">✕</button></td></tr>`).join('')}</table>
      ${ol.notes?`<p class="hint">Ollama: ${esc(ol.notes)}</p>`:''}${corr('outline')}
      <div class="row"><button class="btn" id="taMus" title="Sceglie i brani dalla libreria e rifà le sezioni su intro, break e drop veri">${ol.esatta?'↻ Altri brani':'2 · Brani e cambi sulla musica'}</button>
        ${ol.esatta?'<button class="btn ghost" id="taMusNo">Torna alla scaletta di prima</button>':'<span class="hint">Facoltativo: senza, le sezioni restano quelle scritte qui sopra.</span>'} <a class="hint" href="/brani/" target="_blank">Mappa dei brani ↗</a></div>${ol.esatta?corr('audio'):''}
      <p class="hint">Sul palco: ${st.scenes} scene${st.scenesAll>st.scenes?` di ${st.scenesAll} (le altre non si vedono sulle luci in patch)`:''}, ${st.effects} effetti${st.effectsAll>st.effects?` di ${st.effectsAll}`:''}${st.heads?'':', niente teste in patch'}, ${lib.laser.length} scene laser, ${lib.patches.length} patch PatchDeck${lib.patches.length&&!tlPatchesNamed(lib.patches)?' (senza nome: Ollama le sceglie a caso, dai i nomi in PatchDeck)':''}, ${AU.tracks.length||'?'} brani, ${EVL.files==null?'…':EVL.files.length} file video.</p>
      <div class="row"><button class="btn" id="taFill">3 · Riempi i reparti</button><span class="hint">Rifà quelli con la spunta.</span></div></div>`:''}
    ${x?`<div class="ai-plan"><h4>Reparti ${['lights','laser','patchdeck','video','gaia'].map(meta).join(' ')}</h4>
      <table class="ai-table"><tr><th>Sezione</th><th>s</th><th>En.</th>${fill.lights?`<th>Luci <button class="btn ghost sm" data-regen="lights" title="Rigenera le luci">↻</button></th><th>Teste</th><th>Chase</th><th>Effetti</th><th>Movim.</th>`:''}${fill.laser?`<th>Laser <button class="btn ghost sm" data-regen="laser" title="Rigenera il laser">↻</button></th>`:''}${fill.patchdeck?`<th>PatchDeck <button class="btn ghost sm" data-regen="patchdeck" title="Rigenera PatchDeck">↻</button></th>`:''}${fill.audio?`<th>Audio ${ol.esatta?'':'<button class="btn ghost sm" data-regen="audio" title="Altri brani">↻</button>'}</th>`:''}${fill.video?`<th>Video <button class="btn ghost sm" data-regen="video" title="Rigenera il video">↻</button></th>`:''}${fill.gaia?`<th>Gaia <button class="btn ghost sm" data-regen="gaia" title="Rigenera Gaia">↻</button></th>`:''}</tr>
      ${(x.sections||[]).map(z=>`<tr><td>${esc(z.name)}</td><td>${Math.round(z.seconds)}</td><td>${en(z.energy)}</td>${fill.lights?`<td>${esc(nm(lib.scenes,z.scene))}</td><td>${esc(nm(lib.heads,z.heads))}</td><td>${esc(nm(lib.chases,z.chase))}</td><td>${esc((z.effects||[]).filter(Boolean).map(e=>nm(lib.effects,e)).join(' + ')||'—')}</td><td>${esc(nm(lib.motions,z.motion))}</td>`:''}${fill.laser?`<td>${esc(nm(lib.laser,z.laser))}</td>`:''}${fill.patchdeck?`<td>${z.patch?esc(nm(lib.patches,String(z.patch))):'<span class="hint">↓ come prima</span>'}</td>`:''}${fill.audio?`<td>${tlMusicCell(music,z,x)}</td>`:''}${fill.video?`<td>${z.video?tlVideoCell(p,lib,z.video):'<span class="hint">↓ come prima</span>'}</td>`:''}${fill.gaia?`<td>${tlGaiaCell(x,z)}</td>`:''}</tr>`).join('')}</table>
      ${corr('lights')}${corr('laser')}${corr('patchdeck')}${corr('audio')}${corr('video')}${corr('gaia')}${x.warnings.map(m=>`<p class="hint warn">${esc(m)}</p>`).join('')}
      ${(()=>{const c=prepControllo(w,p,x);return c.length?`<div class="tla-list"><p class="hint"><b>Da guardare prima di applicare</b></p>${c.map(y=>`<div class="tla-row ${y.level}"><i>${y.level}</i><b>${esc(y.track)}</b><span>${formatCueTime(y.t)}</span><p>${esc(y.msg)}</p></div>`).join('')}</div>`:'<p class="hint">✓ Controllo del piano: nessun problema.</p>'})()}
      <div class="row"><button class="btn primary" id="taApply">Applica alla timeline</button><span class="hint">Sostituisce solo le tracce dei reparti fatti: ${tlWhat(fill)}.</span></div></div>`:''}
    ${L.aiTlBackup?'<div class="row"><button class="btn ghost" id="taUndo">↶ Rimetti la timeline di prima</button></div>':''}
  </div>`;
  const q=y=>s.querySelector(y),qa=y=>[...s.querySelectorAll(y)];q('#taClose').onclick=closeSheet;
  if(EVL.files==null&&!EVL.loading)evLoadFiles().then(()=>{if(!s.hidden&&q('#taModel'))openTimelineAI(w)});
  if(!openTimelineAI.models)fetch('/api/timeline-ai/models').then(r=>r.json()).then(d=>{if(d.ok){openTimelineAI.models=d.models;openTimelineAI.def=d.default;if(!s.hidden&&q('#taModel'))openTimelineAI(w)}}).catch(()=>{});
  const stTxt=q('#taSt');let tick=null;
  const busy=(on,label)=>{qa('.tl-ai .btn:not(#taClose)').forEach(b=>b.disabled=on);clearInterval(tick);stTxt.textContent='';
    if(on){const t0=Date.now();tick=setInterval(()=>stTxt.textContent=`${label}… ${Math.round((Date.now()-t0)/1000)} s`,1000)}};
  const curModel=()=>{const m=q('#taModel').value;try{localStorage.setItem('tl.aiModel',m)}catch{}return m};
  const saveOutline=()=>{if(!lastTlPlan?.outline)return;qa('.tl-out tr[data-i]').forEach(tr=>{const z=lastTlPlan.outline.sections[+tr.dataset.i];
    tr.querySelectorAll('[data-f]').forEach(inp=>{const f=inp.dataset.f;z[f]=f==='seconds'?Math.max(1,parseFloat(inp.value)||z.seconds):f==='energy'?+inp.value:inp.value.replace(/[>\n;]/g,' ').slice(0,60)})});
    lastTlPlan.prompt=q('#taPrompt').value.trim()};
  qa('.tl-out [data-f=energy]').forEach(r=>r.oninput=()=>{r.nextElementSibling.textContent=r.value;r.nextElementSibling.style.setProperty('--e',r.value+'%')});
  qa('[data-del]').forEach(b=>b.onclick=()=>{saveOutline();const i=+b.dataset.del,S=lastTlPlan.outline.sections;
    // sulla musica i tempi restano: la sezione tolta la prende la vicina
    if(lastTlPlan.outline.esatta&&S.length>1)S[i?i-1:1].seconds+=S[i].seconds;S.splice(i,1);
    for(const k of['lights','laser','patchdeck','video','gaia'])lastTlPlan.fill[k]?.splice(i,1);openTimelineAI(w)});
  // BPM scritti a mano: valgono per scaletta, brani e timeline. null = scritti male
  const bpmShow=()=>{const v=q('#taBpm').value.trim().replace(',','.');if(!v)return 0;if(+v>=60&&+v<=200)return+v;showError('BPM dello show: un numero tra 60 e 200, o vuoto.');return null};
  q('#taOut').onclick=async()=>{const d=letti();if(!d)return;
    const p={prompt:d.prompt,duration:d.duration,bpm:0,outline:null,fill:{},depts:sel,meta:{},corrections:{},progetto:L._projectId||''};
    busy(true,'Ollama scrive la scaletta');
    try{await tlFaiScaletta(p,{bpm:d.bpm&&(!ol||d.bpm!==ol.bpm||lastTlPlan.bpm)?d.bpm:0,model:d.model});lastTlPlan=p;busy(false);openTimelineAI(w)}
    catch(e){busy(false);showError('Timeline AI: '+e.message)}};
  // brani e sezioni vere (64-timeline-music.js). base = la scaletta di Ollama, per rifare o tornare indietro
  const scelti=()=>Object.fromEntries(TL_DEPTS.map(d=>[d.id,!!q(`[data-dept="${d.id}"]`).checked]));
  // descrizione, durata, BPM, modello come sono scritti; null = manca qualcosa (gia' detto)
  const letti=()=>{const prompt=q('#taPrompt').value.trim(),duration=parseCueTime(q('#taDur').value),bpm=bpmShow();if(bpm==null)return null;
    if(!prompt){showError('Scrivi prima la descrizione dello show.');return null}
    if(!(duration>=10)){showError('Durata: scrivi M:SS, almeno 10 s.');return null}
    return{prompt,duration,bpm,model:curModel()}};
  const runMusic=async(rnd)=>{const bpm=bpmShow();if(bpm==null)return;saveOutline();const p=lastTlPlan,duration=parseCueTime(q('#taDur').value);if(duration>=10)p.duration=duration;
    busy(true,'Scelgo i brani e leggo le loro mappe');p.depts={...sel,...p.depts,audio:true};
    try{await tlFaiMusica(p,{bpm,rnd})}catch(e){busy(false);showError('Musica: '+e.message);return}
    busy(false);openTimelineAI(w)};
  if(q('#taMus'))q('#taMus').onclick=()=>runMusic(!!lastTlPlan.outline.esatta);
  if(q('#taMusNo'))q('#taMusNo').onclick=()=>{lastTlPlan.outline=lastTlPlan.base;delete lastTlPlan.base;lastTlPlan.fill={};lastTlPlan.corrections={outline:lastTlPlan.corrections.outline||[]};openTimelineAI(w)};
  const runDept=async(list)=>{const bpm=bpmShow();if(bpm==null)return;if(bpm&&lastTlPlan.outline.esatta&&bpm!==lastTlPlan.outline.bpm){showError('BPM dello show cambiati: premi prima "↻ Altri brani", le sezioni seguono i brani.');return}saveOutline();if(bpm&&!lastTlPlan.outline.esatta)lastTlPlan.outline.bpm=lastTlPlan.bpm=bpm;const p=lastTlPlan,duration=parseCueTime(q('#taDur').value);if(duration>=10)p.duration=duration;
    if(list.includes('lights')&&!lib.scenes.length&&!lib.chases.length){showError('DMX Master non pubblica scene: collega Gaia.');return}
    for(const k of list){
      if(k==='audio'&&p.outline.esatta)continue;   // i brani sono gia' scelti: le sezioni vengono da loro
      if(k==='audio'){busy(true,'Scelgo i brani');if(!AU.tracks.length)await auLoadLibrary();
        const a=planAudio(p.outline,AU.tracks,{bpm:p.outline.bpm,prompt:p.prompt,duration:p.duration,rnd:p.fill.audio?1:0,seed:Date.now()});
        p.fill.audio={cues:a.cues,picks:a.picks,bpm:a.bpm,mix:null};if(a.bpm)p.outline.bpm=a.bpm;p.corrections.audio=a.warnings;if(!a.cues.length){delete p.fill.audio;showError(a.warnings[0]||'Nessun brano adatto.')}continue}
      busy(true,`Ollama sceglie: ${TL_DEPTS.find(d=>d.id===k).label.toLowerCase()}`);
      try{await tlFaiReparto(p,k,{model:curModel(),lib,conGaia:list.includes('gaia')})}
      catch(e){busy(false);showError(`Timeline AI (${k}): ${e.message}`);openTimelineAI(w);return}}
    busy(false);openTimelineAI(w)};
  // un comando solo (65-timeline-prepare.js): tutti i passi in fila, poi il piano da guardare
  if(q('#taTutto'))q('#taTutto').onclick=async()=>{const d=letti();if(!d)return;
    if(Object.keys(lastTlPlan?.fill||{}).length&&!await uiConfirm('Rifare tutto il piano da capo?\nIl piano di adesso si perde; la timeline non cambia.',{ok:'Rifai tutto'}))return;
    prepAvvia(w,{...d,depts:scelti()})};
  if(q('#taRiprendi'))q('#taRiprendi').onclick=()=>{const bpm=bpmShow();if(bpm==null)return;saveOutline();prepAvvia(w,{bpm,model:curModel()},{riprendi:true})};
  if(q('#taFerma'))q('#taFerma').onclick=()=>{PREP.ferma=true;prepMostra()};
  // mentre prepara si guarda e basta (o si chiude la finestra: continua)
  if(PREP.corre)qa('button,input,textarea,select').forEach(e=>{if(e.id!=='taClose'&&e.id!=='taFerma')e.disabled=true});
  if(q('#taFill'))q('#taFill').onclick=()=>{const list=qa('[data-dept]').filter(c=>c.checked&&!(manca[c.dataset.dept]&&c.dataset.dept!=='video')).map(c=>c.dataset.dept);
    lastTlPlan.depts=Object.fromEntries(TL_DEPTS.map(d=>[d.id,list.includes(d.id)]));
    if(!list.length){showError('Scegli almeno un reparto.');return}
    for(const d of TL_DEPTS)if(!list.includes(d.id))delete lastTlPlan.fill[d.id];
    runDept(list)};
  qa('[data-regen]').forEach(b=>b.onclick=()=>runDept([b.dataset.regen]));
  if(q('#taApply'))q('#taApply').onclick=()=>tlApplica(w,x);
  if(q('#taUndo'))q('#taUndo').onclick=()=>{const b=L.aiTlBackup;w.cues=b.cues;w.duration=b.duration;w.bpm=b.bpm;syncShowWidgets(w);L.chaseTimeline=b.chase;L.fxTimeline=b.fx;L.headTimeline=b.motion;L.laserTimeline=b.laser;if(b.va){for(const k of['video','audio','gaia']){const key=k+'Timeline';if(b[k]===undefined)delete L[key];else L[key]=b[k]}}if(b.regia)fetch('/api/show/regia-restore',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({id:b.regia})}).then(()=>rgEnsure(true)).catch(()=>{});delete L.aiTlBackup;tlMarkTd();save();refreshShowTimelines();closeSheet();showInfo('Timeline rimessa come prima.')};
}
// il piano sulle tracce: solo quelle dei reparti fatti, con la copia per ↶ (niente a DMX Master: serve ⇪ TD)
async function tlApplica(w,x){
  const fermo=tlFixBlocked(w).split(':')[0];if(fermo){showError('Piano non applicato: '+fermo+'.');return}
  const fill=lastTlPlan.fill;
  const L1=!!fill.lights,Z=!!fill.laser,V=!!fill.patchdeck,A=!!fill.audio,EV=!!fill.video,GA=!!fill.gaia;
  const has=(L1?timelineCues(w).length+chaseDoc().cues.length+fxDoc().cues.length+hmDoc().cues.length:0)+(Z?laserDoc().cues.length:0)+(V?videoDoc().cues.length:0)+(A?audioDoc().cues.length:0)+(EV&&RGS.id===L._projectId&&RGS.set?1:0)+(GA?gaiaDoc().cues.length:0);
  const what=tlWhat(fill);
  if(has&&!await uiConfirm(`Sostituire le cue di ${what} con quelle del piano? Il resto resta com'è.\nSi può rimettere com'era.`,{ok:'Sostituisci'}))return;
  L.aiTlBackup={cues:w.cues,duration:w.duration,bpm:w.bpm,chase:chaseDoc(),fx:fxDoc(),motion:hmDoc(),laser:laserDoc(),video:L.videoTimeline,audio:L.audioTimeline,gaia:L.gaiaTimeline,va:true};
  w.duration=x.duration;if(x.bpm)w.bpm=x.bpm;
  if(L1){w.cues=serializeCues(x.cues);L.chaseTimeline={cues:x.chaseCues};L.fxTimeline={cues:x.fxCues};L.headTimeline={...hmDoc(),cues:x.motionCues}}
  if(Z)L.laserTimeline={...laserDoc(),cues:x.laserCues};
  // PatchDeck e Audio: solo le cue; LIVE/TIMELINE di quelle tracce resta come l'hai messo tu
  if(V)L.videoTimeline={...videoDoc(),cues:x.videoCues};
  if(A)L.audioTimeline={...audioDoc(),cues:fill.audio.cues.map(c=>({...c,src:{...c.src}})),bpm:fill.audio.bpm||undefined,mix:fill.audio.mix||undefined};
  if(GA)L.gaiaTimeline={...gaiaDoc(),cues:x.gaiaCues};
  syncShowWidgets(w);tlMarkTd();save();refreshShowTimelines();closeSheet();
  // 23/12: il video va nel montaggio della Regia del progetto (corsie REGIA), non piu' in VIDEO MOTORE
  let vmsg='';
  if(EV){const r=await tlVideoToRegia(x.evCues);if(r.ok){L.aiTlBackup.regia=r.id;vmsg=` Video: ${r.report?.clips||0} clip nel montaggio della Regia${r.merged?' (canali, scene e scaletta restano)':''}${r.report?.missing?.length?`, ${r.report.missing.length} file non trovati`:''}.`}else vmsg=` Video non messo nel montaggio: ${r.error}.`}
  showInfo(`Timeline: ${x.sections?.length||0} sezioni (${what}). Controlla${showClock.authority?', poi ⇪ TD per mandarla a DMX Master':''}.${vmsg}`)
}
// video della timeline da descrizione nel montaggio della Regia del progetto (bridge regia-convert)
async function tlVideoToRegia(cues){
  if(!L._projectId)return{ok:false,error:'apri o salva prima un progetto (il montaggio della Regia è del progetto)'};
  try{const j=await fetch('/api/show/regia-convert',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({id:L._projectId,cues})}).then(r=>r.json());
    if(j.ok){rgEnsure(true);return{...j,id:L._projectId}}return{ok:false,error:j.error||'errore'}}
  catch(e){return{ok:false,error:e.message}}
}
async function tlMenu(w){
  const act=await uiChoose('Timeline',[{label:'Tracce da vedere (aggiungi o togli)',value:'tracks'},{label:'✓ Controlla la timeline',value:'audit'},{label:'✨ Timeline da descrizione (Ollama)',value:'ai'}]);
  if(act==='tracks')tlChooseTracks(w);else if(act==='audit')openTimelineAudit(w);else if(act==='ai')openTimelineAI(w);
}
