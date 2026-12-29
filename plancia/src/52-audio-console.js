/* ---------- Console Audio: deck, mixer, libreria (docs/console-audio.md) ---------- */
// Console stile Traktor per la libreria musicale. Il motore vero (gaia-audio,
// Rust, su OPS/touring) e' l'unica fonte di verita' e manda lo stato al
// bridge; finche' non c'e', un motore SIMULATO qui nella pagina muove le
// testine, segue fader e crossfader e fa il sync sulle griglie, cosi' la
// console si prova gia' coi dati veri: tracce, BPM, griglie e forme d'onda
// arrivano dall'analisi (bridge /api/audio/*, audio-lib.js).
// Nessun suono nella pagina: l'audio esce solo dal motore, sull'impianto.
// Col motore collegato (stato audio_state dal bridge, ~15/s) la pagina manda
// i comandi e mostra lo stato che riceve; la testina si interpola tra uno
// stato e l'altro. Senza stato per 2,5 s si torna al motore simulato.
// forma d'onda di dettaglio: punti/s della traccia (analisi 3 = 150, prima 50), vedi auWave
// vista: 'rgb' = un'onda colorata dalle frequenze (rosso basse, verde medie, blu alte),
// '3b' = tre bande sovrapposte (basse blu, medie ambra, alte bianche). Scelta salvata nel browser
const AU_WMODES={rgb:'RGB','3b':'3 BANDE'};
const AU_RANGES=[.08,.16,.5];          // escursione del fader del tempo
const AU_HOT=4;                        // hot cue mostrati per deck
const AU_HOT_SAVED=8;                  // hot cue salvati con la traccia (audio-lib.js)
const auDeck=()=>({track:null,wave:null,overImg:null,pos:0,playing:false,tempo:0,range:.08,keylock:true,sync:false,
  cue:0,hot:Array(AU_HOT_SAVED).fill(null),nudge:0,preview:false,loading:false,zoom:8,snap:true,scrub:false});
const AU_ZOOMS=[1,2,4,8,16,32];           // secondi visibili nella forma d'onda del deck
const auCh=()=>({gain:1,hi:0,mid:0,lo:0,filter:0,fader:1,cue:false,meter:0});
const AU={waveMode:(()=>{try{return localStorage.getItem('au.wave')==='3b'?'3b':'rgb'}catch{return'rgb'}})(),tracks:[],playlists:[],libState:'',live:false,liveAt:0,out:null,meterM:0,phones:null,last:0,master:'A',
  decks:{A:auDeck(),B:auDeck()},mix:{A:auCh(),B:auCh(),xfader:0,xf_curve:2,autogain:false,master:.9,cue_mix:.5,cue_level:.8,line:.8,line_on:true},
  lib:{q:'',folder:'',sort:'folder',dir:1,target:'A',view:'',lastPl:''}};

/* ----- libreria (dal bridge) ----- */
async function auLoadLibrary(refresh){
  AU.libState='Carico la libreria…';
  try{const r=await(await fetch('/api/audio/library'+(refresh?'?refresh=1':''))).json();
    AU.tracks=r.ok?r.tracks:[];AU.libState=AU.tracks.length?'':'Nessuna traccia analizzata: tocca "Analizza…".'}
  catch{AU.tracks=[];AU.libState='Libreria non raggiungibile dal bridge.'}
}
// Forma d'onda per il disegno: Float32Array di 4 valori a punto [basse, medie, alte, tutto], 0..1 pronti
// da disegnare. Analisi 3 (audio-lib.js): 150 punti/s, 4 byte in radice (255*sqrt del picco); analisi
// vecchie: 50 punti/s, 3 byte lineari (il "tutto" e' la somma delle bande). Scala della traccia: i picchi
// forti (98° percentile) arrivano al bordo, poi curva ^0,7: un brano masterizzato forte non e' un muro
// pieno e uno piano non resta piccolo
const AU_WCURVE=.7;
function auWave(t){
  const raw=auB64(t.wave?.detail_b64||''),f=t.wave_fields===4?4:3,n=Math.floor(raw.length/f),lin=new Float32Array(n*4);
  for(let i=0;i<n;i++){const o=i*f;
    if(f===4){for(let j=0;j<4;j++){const x=raw[o+j]/255;lin[i*4+j]=x*x}}
    else{const l=raw[o]/255,m=raw[o+1]/255,h=raw[o+2]/255;lin[i*4]=l;lin[i*4+1]=m;lin[i*4+2]=h;lin[i*4+3]=Math.min(1,l+m+h)}}
  const pk=[];for(let i=0;i<n;i+=Math.max(1,Math.floor(n/4000)))pk.push(lin[i*4+3]);pk.sort((a,b)=>a-b);
  const ref=Math.max(.05,pk[Math.floor(pk.length*.98)]||1),v=new Float32Array(n*4);
  for(let i=0;i<n*4;i++)v[i]=Math.pow(Math.min(1,lin[i]/ref),AU_WCURVE);
  return{rate:t.wave_rate||50,n,v,overview:t.wave?.overview||[]}
}
// valori della forma d'onda fra ta e tb secondi in out[0..3]: il massimo dei punti dentro (zoom largo,
// non si perdono i colpi), o fra due punti la retta che li unisce (zoom stretto: niente scalini);
// in out[4..6] la media delle bande, per il colore (il massimo di tutto fa bianco a zoom largo)
function auWaveAt(w,ta,tb,out){
  const fa=ta*w.rate,fb=tb*w.rate,ia=Math.ceil(fa),ib=Math.floor(fb);for(let j=0;j<7;j++)out[j]=0;
  if(fb<0||fa>=w.n-1)return false;
  if(ib>=ia){const a=Math.max(0,ia),b=Math.min(w.n-1,ib);
    for(let i=a;i<=b;i++)for(let j=0;j<4;j++){const x=w.v[i*4+j];if(x>out[j])out[j]=x;if(j<3)out[4+j]+=x}
    for(let j=4;j<7;j++)out[j]/=b-a+1;return true}
  const c=(fa+fb)/2,i=Math.max(0,Math.floor(c)),u=Math.min(1,Math.max(0,c-i)),k=Math.min(w.n-1,i+1);
  for(let j=0;j<4;j++)out[j]=w.v[i*4+j]*(1-u)+w.v[k*4+j]*u;
  for(let j=0;j<3;j++)out[4+j]=out[j];return true
}
// colore RGB dalle bande (medie): energia di basse/medie/alte (il valore riportato in lineare), alte un po' spinte
function auRgb(p,dim,c){
  const e=x=>Math.pow(x,2/AU_WCURVE),L=e(p[4]),M=e(p[5]),Hh=e(p[6])*1.8,mx=Math.max(L,M,Hh,1e-6),k=(dim?.5:1)*255;
  // un po' di bianco dove ci sono tutte e tre (piatti pieni): come nelle console
  const w=Math.min(L,M,Hh)/mx*.5;c[0]=(L/mx*(1-w)+w)*k;c[1]=(M/mx*(1-w)+w)*k;c[2]=(Hh/mx*(1-w)+w)*k;return c
}
const AU_3B=[[[29,79,138],[47,127,220]],[[138,96,32],[255,178,62]],[[136,136,136],[255,255,255]]],AU_3B_H=[.95,.75,.55];
// una colonna della forma d'onda in un ImageData: sopra e sotto il centro, bordo sfumato (mezzo pixel).
// Senza closure ne' array nuovi: ogni frame sono centinaia di migliaia di pixel, la spazzatura fa scatti
function auSpan(px,W,H,x,y0,y1,r,g,b){
  const a=y0<0?0:y0,e=y1>H?H:y1;if(e<=a)return;
  for(let y=Math.floor(a),ye=Math.ceil(e);y<ye;y++){const cov=Math.min(1,Math.min(e,y+1)-Math.max(a,y)),i=(y*W+x)*4;
    if(cov>=.999){px[i]=r;px[i+1]=g;px[i+2]=b}else if(cov>0){px[i]+=(r-px[i])*cov;px[i+1]+=(g-px[i+1])*cov;px[i+2]+=(b-px[i+2])*cov}
    px[i+3]=255}
}
const AU_C=[0,0,0];
function auWaveCol(px,W,H,x,p,mode,dim,yc,half){
  if(mode==='3b'){for(let b=0;b<3;b++){const hh=Math.max(.5,p[b]*half*AU_3B_H[b]),c=AU_3B[b][dim?0:1];auSpan(px,W,H,x,yc-hh,yc+hh,c[0],c[1],c[2])}return}
  const hh=Math.max(.5,p[3]*half*.95),c=auRgb(p,dim,AU_C);auSpan(px,W,H,x,yc-hh,yc+hh,c[0],c[1],c[2])
}
// Panoramica della traccia intera: per colonna la MEDIA dei punti (il massimo su 2-3 s fa un muro pieno),
// poi stirata fra le parti piu' piane (3° percentile) e le piu' forti: si vedono stacchi, break e drop
function auOverCols(w,W,sec){
  const cols=new Float32Array(W*7),p=new Array(7).fill(0);
  for(let x=0;x<W;x++){const fa=x/W*sec*w.rate,fb=(x+1)/W*sec*w.rate,a=Math.max(0,Math.floor(fa)),b=Math.min(w.n,Math.max(a+1,Math.ceil(fb)));
    if(a>=w.n)continue;for(let j=0;j<7;j++)p[j]=0;
    for(let i=a;i<b;i++)for(let j=0;j<4;j++)p[j]+=w.v[i*4+j];
    for(let j=0;j<4;j++)cols[x*7+j]=p[j]/(b-a);for(let j=0;j<3;j++)cols[x*7+4+j]=cols[x*7+j]}
  const m=[];for(let x=0;x<W;x++)m.push(cols[x*7+3]);m.sort((a,b)=>a-b);
  const lo=m[Math.floor(m.length*.03)]||0,hi=Math.max(lo+.05,m[m.length-1]||1);
  for(let x=0;x<W;x++){const o=x*7,v=cols[o+3];if(v<=0)continue;
    const t=Math.min(1,Math.max(0,(v-lo)/(hi-lo))),h=.1+.9*Math.pow(t,1.5),k=h/v;
    for(let j=0;j<3;j++)cols[o+j]=Math.min(1,cols[o+j]*k);cols[o+3]=h}
  return cols
}
function auB64(s){const b=atob(s),u=new Uint8Array(b.length);for(let i=0;i<b.length;i++)u[i]=b.charCodeAt(i);return u}
async function auLoad(deck,id,via){
  const d=AU.decks[deck];if(d.playing){showError(`Deck ${deck} in onda: fermalo prima di caricare.`);return}
  // col motore: carica lui (e legge i punti salvati); la pagina prende solo cio' che serve a disegnare
  if(AU.live)emit({type:'audio',cmd:'deck.load',deck,track:id,...(via?{via}:{})},true);
  await auFetchTrack(deck,id);
}
async function auFetchTrack(deck,id){
  const d=AU.decks[deck];d.loading=true;
  try{const r=await(await fetch('/api/audio/track?id='+encodeURIComponent(id))).json();if(!r.ok)throw new Error(r.error);
    const t=r.track;Object.assign(d,{track:t,wave:auWave(t),overImg:null,mappa:null});auFetchMappa(deck,id);
    if(!AU.live){Object.assign(d,{pos:0,cue:t.first_beat||0,hot:Array(AU_HOT_SAVED).fill(null),playing:false,preview:false,nudge:0});
      // punti salvati con la traccia: si riparte dal cue
      if(t.cues){d.cue=t.cues.cue??d.cue;d.hot=Array.from({length:AU_HOT_SAVED},(_,i)=>t.cues.hot?.[i]??null)}
      d.pos=d.cue}}
  catch(e){showError('Console Audio: traccia non caricata ('+e.message+').')}
  d.loading=false;
}
// 29/12: sezioni del brano, Ingresso e Uscita (bridge: song-map.js, song-points.js); stesso archivio della pagina /brani/
const AU_SEZ={intro:'#7fa6c9',pieno:'#4fb8a0',break:'#a88be0',salita:'#e8c04a',drop:'#ff7b54',uscita:'#8a94a3'},AU_PUNTO={mano:'#ffb23e',live:'#6fd0ff',auto:'#98a0ad'};
async function auFetchMappa(deck,id){
  try{const r=await(await fetch('/api/brani/mappa?id='+encodeURIComponent(id),{cache:'no-store'})).json(),d=AU.decks[deck];if(r.ok&&d.track?.id===id)d.mappa={sezioni:r.sezioni||[],mix:r.mix||null}}catch{/* senza mappa il deck funziona lo stesso */}
}
function auMixDetto(id){for(const k of['A','B'])if(AU.decks[k].track?.id===id)auFetchMappa(k,id)}
// come gli hot cue: non messo a mano = salva qui; messo a mano = salta li'; tenuto = toglie quello a mano
function auPunto(k,q,via){
  const d=AU.decks[k],id=d.track?.id,x=d.mappa?.mix;if(!id)return;
  if(!via&&x?.da[q]==='mano'){auCmd({cmd:'deck.seek',deck:k,pos:x[q]});return}
  if(via&&x?.da[q]!=='mano')return;
  const nome=q==='in'?'Ingresso':'Uscita';
  fetch('/api/brani/mix?id='+encodeURIComponent(id),{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({[q]:via?null:d.pos,libero:!d.snap})}).then(r=>r.json())
    .then(r=>{if(!r.ok)throw new Error(r.error);if(d.track?.id===id)d.mappa={sezioni:r.sezioni,mix:r.mix};showInfo(via?`${nome} a mano tolto: vale ${r.mix.da[q]==='live'?'quello imparato dal vivo':'quello calcolato'} (${auFmt(r.mix[q])}).`:`${nome} a ${auFmt(r.mix[q])}.`)})
    .catch(e=>showError(`${nome} non salvato: ${e.message}`));
}
// stato dal motore vero: e' lui la fonte di verita'
function auApplyState(s){
  const now=performance.now();AU.liveAt=now;AU.live=true;AU.master=s.master==='B'?'B':'A';AU.out=s.outputs?.[0]||null;AU.cueOut=(s.outputs||[]).find(o=>o.role==='cue')||null;AU.lightsOut=(s.outputs||[]).find(o=>o.role==='lights')||null;AU.netOut=(s.outputs||[]).find(o=>o.role==='network')||null;AU.lightsIn=(s.inputs||[]).find(o=>o.role==='lights_in')||null;AU.phones=!!s.headphones;AU.meterM=+s.meters?.master||0;AU.meterL=+(s.meters?.master_l??s.meters?.master)||0;AU.meterR=+(s.meters?.master_r??s.meters?.master)||0;
  for(const k of['A','B']){const sd=s.decks?.[k],d=AU.decks[k];if(!sd)continue;
    for(const f of['playing','tempo','range','keylock','sync','cue','nudge','preview','scrub','snap'])if(sd[f]!=null)d[f]=sd[f];
    d.phaseErr=sd.phase_err??null;d.autoDb=sd.auto_db??null;
    // fase fine a mano (ms, + = anticipa); appena toccata vale quella della pagina (lo stato puo' essere di prima)
    if(!(d.trimAt&&now-d.trimAt<400))d.trimMs=sd.trim_ms??0;
    d.hot=Array.from({length:AU_HOT_SAVED},(_,i)=>sd.hot?.[i]??null);
    if(!d.localScrub)d.pos=sd.pos;d.basePos=sd.pos;d.baseAt=now;
    // traccia caricata da un altro tablet (o tolta): la pagina prende forma d'onda e griglia
    const id=sd.track||null;
    if(id!==(d.track?.id||null)&&!d.loading){if(!id)Object.assign(d,{track:null,wave:null,overImg:null});else auFetchTrack(k,id)}
    if(s.mix?.[k])Object.assign(AU.mix[k],s.mix[k])}
  for(const f of['xfader','xf_curve','autogain','master','cue_mix','cue_level'])if(s.mix?.[f]!=null)AU.mix[f]=s.mix[f];
  // striscia VIDEO (1/12): audio delle sorgenti NDI dal motore video, in VBAN; c'e' solo se il motore ha l'ingresso
  const ln=s.mix?.line;AU.line=ln?{fader:+ln.fader,on:!!ln.on,meter:+ln.meter||0,input:(s.inputs||[]).find(o=>o.role==='video_in')||null}:null;
  if(ln){AU.mix.line=+ln.fader;AU.mix.line_on=!!ln.on}
}

// cue e hot cue salvati con la traccia (bridge -> <id>.cues.json): li ritrova chi la ricarica
function auSaveCues(k){const d=AU.decks[k];if(!d.track)return;
  fetch('/api/audio/cues?id='+encodeURIComponent(d.track.id),{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({cue:d.cue,hot:d.hot})})
    .then(r=>r.json()).then(r=>{if(!r.ok)throw new Error(r.error)}).catch(e=>showError('Console Audio: punti non salvati ('+e.message+').'))}

/* ----- correzione della griglia (GRID): la fa il motore e la salva nella cache ----- */
const auTaps={A:[],B:[]};
function auGridEdit(k,op,value){
  const d=AU.decks[k];if(!d.track)return;
  if(!AU.live){showError('Correggere la griglia richiede il motore audio collegato.');return}
  emit({type:'audio',cmd:'grid.edit',deck:k,op,...(value!=null?{value}:{})},true);
}
// griglia corretta (audio_grid dal motore): vale per i deck e la libreria
function auGridUpdate(m){
  const g={bpm:+m.bpm||0,first_beat:+m.first_beat||0,confidence:+m.confidence||0,locked:!!m.locked};
  for(const k of['A','B']){const d=AU.decks[k];if(d.track?.id===m.id)Object.assign(d.track,g)}
  const t=AU.tracks.find(x=>x.id===m.id);if(t)Object.assign(t,g);
  showInfo(`Griglia: ${g.bpm.toFixed(2)} BPM, battito 1 a ${g.first_beat.toFixed(3)} s${g.locked?' (bloccata: una nuova analisi non la cambia)':''}.`);
}

/* ----- tempo, griglia, sync ----- */
const auRate=d=>1+d.tempo*d.range+d.nudge;                     // velocita' di riproduzione
const auBpm=d=>(d.track?.bpm||0)*(1+d.tempo*d.range);           // BPM in uscita (senza nudge)
const auPeriod=d=>d.track?.bpm?60/d.track.bpm:0;                 // secondi di traccia per battito
const auGridOk=d=>!!d.track?.bpm&&(d.track.locked||d.track.confidence>=.4);
function auPhase(d){const p=auPeriod(d);return p?(((d.pos-d.track.first_beat)/p)%1+1)%1:0}
function auSnap(d,t){const p=auPeriod(d);if(!d.snap||!p||!auGridOk(d))return t;const fb=d.track.first_beat;return fb+Math.round((t-fb)/p)*p}
function auOther(k){return k==='A'?'B':'A'}
// il master del tempo: il deck scelto se suona, altrimenti l'altro che suona
function auMasterOf(k){const m=AU.decks[AU.master];return AU.master!==k&&m.track&&m.playing?m:null}
function auSyncTempo(k){
  const d=AU.decks[k],m=auMasterOf(k);if(!d.sync||!m||!d.track?.bpm||!m.track?.bpm)return;
  // tempo uguale al master, anche a meta'/doppio (70 contro 140)
  let target=auBpm(m);const r=d.track.bpm;while(target/r>1.5)target/=2;while(target/r<.67)target*=2;
  d.tempo=Math.max(-1,Math.min(1,(target/r-1)/d.range));
}
// scarto di fase vero dall'altro deck in onda, in ms di traccia (+ = questo deck in anticipo), calcolato
// come nel motore (anche a tempo meta'/doppio). E' lo scarto che si sente: comprende la fase fine (FINE)
// e il riferimento lasciato da un nudge, a differenza di phase_err del motore (scarto dall'obiettivo).
// null = niente da confrontare (l'altro deck fermo, griglia incerta).
function auPhaseMs(k){
  const d=AU.decks[k],m=AU.decks[auOther(k)];
  if(!d.track||!m.track||!d.playing||!m.playing||!auGridOk(d)||!auGridOk(m))return null;
  const pd=auPeriod(d),pm=auPeriod(m);
  let f=auBpm(m)*auRate(m)/Math.max(1e-9,auBpm(d)*auRate(d));f=[.5,1,2].reduce((a,b)=>Math.abs(b-f)<Math.abs(a-f)?b:a);
  let g=(m.pos-m.track.first_beat)/pm/f-(d.pos-d.track.first_beat)/pd;g-=Math.round(g);
  return -g*pd*1000;
}
// battito nella battuta (0-3) alla testina; -1 senza griglia
function auBeatInBar(d){const p=auPeriod(d);if(!p||!auGridOk(d))return-1;return((Math.floor((d.pos-d.track.first_beat)/p+1e-6)%4)+4)%4}
function auSyncPhase(k){
  const d=AU.decks[k],m=auMasterOf(k);if(!m||!auGridOk(d)||!auGridOk(m))return;
  let dp=auPhase(m)-auPhase(d);if(dp>.5)dp-=1;if(dp<-.5)dp+=1;
  d.pos+=dp*auPeriod(d);
}

/* ----- motore simulato (solo finche' il motore vero non c'e') ----- */
function auStep(now){
  if(AU.live){
    if(now-AU.liveAt>2500){AU.live=false;AU.out=null}   // motore sparito: si torna alla simulazione
    else{AU.last=now;for(const k of['A','B']){const d=AU.decks[k];
      if(d.playing&&!d.scrub&&!d.localScrub&&d.track&&d.baseAt)d.pos=Math.min(d.track.seconds,d.basePos+(now-d.baseAt)/1000*auRate(d))}
      return}}
  if(now===AU.last)return;
  const dt=Math.min(.1,(now-(AU.last||now))/1000);AU.last=now;
  for(const k of['A','B']){const d=AU.decks[k],ch=AU.mix[k];
    if(d.sync)auSyncTempo(k);
    if(d.playing&&d.track&&!d.scrub){d.pos+=dt*auRate(d);if(d.pos>=d.track.seconds){d.pos=d.track.seconds;d.playing=false}}
    // livello dal dettaglio della forma d'onda, per i meter
    let lv=0;if(d.playing&&d.wave){const p=new Array(7);auWaveAt(d.wave,d.pos,d.pos+.02,p);lv=p[3]}
    // meter del canale prima del fader (come sui mixer DJ e nel motore); in uscita conta anche fader e crossfader
    ch.meter=Math.max(lv*ch.gain,ch.meter*.86);ch.out=lv*ch.gain*auXGain(k)*ch.fader}
}
// crossfader: -1 = tutto A, +1 = tutto B; curva xf_curve come il motore (engine.rs xf_gain):
// 0 escluso, 1 pesante (si chiude nell'ultimo 5%), 2 armonico (potenza costante)
const AU_XF=[['X OFF','Crossfader escluso: A e B sempre pieni'],['PESANTE','Taglio secco: pieni fino in fondo, si chiudono solo agli estremi'],['ARMONICO','Potenza costante: dissolvenza morbida, -3 dB al centro']];
function auXGain(k){const x=Math.min(1,Math.max(0,(AU.mix.xfader+1)/2)),c=AU.mix.xf_curve??2;
  if(c===0)return 1;if(c===1)return Math.min(1,(k==='A'?1-x:x)/.05);
  return k==='A'?Math.cos(x*Math.PI/2):Math.sin(x*Math.PI/2)}

/* ----- comandi: un posto solo, poi al motore vero o a quello simulato ----- */
function auCmd(c){
  if(AU.live){const d=c.deck&&AU.decks[c.deck];
    if(c.cmd==='deck.zoom'){d.zoom=c.value;return}
    if(c.cmd==='deck.scrub'&&d.track){d.localScrub=!!c.active;d.pos=Math.max(0,Math.min(d.track.seconds,c.pos))}
    if(c.cmd==='deck.tempo')d.tempo=c.value;
    if(c.cmd==='deck.trim'){d.trimMs=c.ms;d.trimAt=performance.now()}
    if(c.cmd==='mix.set')Object.assign(c.ch?AU.mix[c.ch]:AU.mix,c.values);
    emit({type:'audio',...c},true);return}
  const d=c.deck&&AU.decks[c.deck];
  switch(c.cmd){
    // CUE tenuto (preascolto) + PLAY: continua, e lasciando CUE non si ferma (come i CDJ)
    case'deck.play':{if(!d.track)return;d.playing=d.preview?true:!d.playing;d.preview=false;if(d.playing&&d.sync)auSyncPhase(c.deck);
      // diventa master solo se il master attuale non e' un altro deck in onda
      const o=AU.decks[c.deck==='A'?'B':'A'];if(d.playing&&!(o.playing&&o.track))AU.master=c.deck;break}
    case'deck.cue_down':if(!d.track)return;
      if(d.playing){d.playing=false;d.pos=d.cue}
      else if(Math.abs(d.pos-d.cue)>.02){d.cue=auSnap(d,d.pos);auSaveCues(c.deck)}
      else{d.preview=true;d.playing=true}break;
    case'deck.cue_up':if(d.preview){d.preview=false;d.playing=false;d.pos=d.cue}break;
    case'deck.scrub':if(d.track){d.scrub=!!c.active;d.pos=Math.max(0,Math.min(d.track.seconds,c.pos));if(!c.active&&d.playing&&d.sync)auSyncPhase(c.deck)}break;
    case'deck.zoom':d.zoom=c.value;break;
    case'deck.jump':{if(!d.track)return;
      // punto precedente/successivo: inizio traccia, cue, hot cue (a meno di 0,3 s indietro si salta a quello prima)
      const pts=[0,d.cue,...d.hot.filter(t=>t!=null)].sort((a,b)=>a-b);
      const t=c.dir<0?[...pts].reverse().find(t=>t<d.pos-.3)??0:pts.find(t=>t>d.pos+.05);
      if(t!=null){d.pos=t;if(d.playing&&d.sync)auSyncPhase(c.deck)}break}
    case'deck.snap':d.snap=!d.snap;break;
    case'deck.seek':if(d.track)d.pos=Math.max(0,Math.min(d.track.seconds,c.pos));if(d.playing&&d.sync)auSyncPhase(c.deck);break;
    case'deck.hotcue':if(!d.track)return;
      if(c.op==='clear'){d.hot[c.n]=null;auSaveCues(c.deck)}
      else if(d.hot[c.n]==null){d.hot[c.n]=auSnap(d,d.pos);auSaveCues(c.deck)}
      else{d.pos=d.hot[c.n];if(d.playing&&d.sync)auSyncPhase(c.deck)}break;
    case'deck.tempo':d.tempo=Math.max(-1,Math.min(1,c.value));
      // deck agganciato: regolarlo a mano lo toglie dal SYNC, l'altro deck non cambia mai
      if(d.sync&&auMasterOf(c.deck))d.sync=false;break;
    case'deck.trim':{const v=Math.max(-50,Math.min(50,+c.ms||0));if(d.track)d.pos=Math.max(0,d.pos+(v-(d.trimMs||0))/1000);d.trimMs=v;break}
    case'deck.range':d.range=c.value;break;
    case'deck.nudge':d.nudge=c.value;break;
    case'deck.sync':d.sync=!d.sync;if(d.sync){auSyncTempo(c.deck);if(d.playing)auSyncPhase(c.deck)}break;
    case'deck.master':AU.master=c.deck;AU.decks[c.deck].sync=false;break;
    case'deck.keylock':d.keylock=!d.keylock;break;
    case'mix.set':if(c.ch)Object.assign(AU.mix[c.ch],c.values);else Object.assign(AU.mix,c.values);break;
  }
}

/* ----- disegno ----- */
const auFmtFine=s=>{s=Math.max(0,s||0);return`${Math.floor(s/60)}:${(s%60).toFixed(2).padStart(5,'0')}`};
const auFmt=s=>{s=Math.max(0,s||0);return`${Math.floor(s/60)}:${String(Math.floor(s%60)).padStart(2,'0')}`};
function auCanvas(cv){const r=cv.getBoundingClientRect(),dpr=devicePixelRatio||1,w=Math.round(r.width*dpr),h=Math.round(r.height*dpr);
  if(w&&h&&(cv.width!==w||cv.height!==h)){cv.width=w;cv.height=h}return cv.getContext('2d')}
// forma d'onda di dettaglio attorno alla testina, nella vista scelta (AU.waveMode): RGB o 3 bande
function auDrawWave(cv,d,col,dk){
  const g=auCanvas(cv),W=cv.width,H=cv.height;if(!W)return;g.clearRect(0,0,W,H);
  if(!d.track||!d.wave){g.fillStyle='#868e9b';g.font=`${12*(devicePixelRatio||1)}px sans-serif`;g.fillText(d.loading?'carico…':'nessuna traccia',8,H/2);return}
  const span=d.zoom,pps=W/span,t0=d.pos-span/2,mid=H/2;
  if(!d.wImg||d.wImg.width!==W||d.wImg.height!==H)d.wImg=g.createImageData(W,H);
  const img=d.wImg,px=img.data,pt=d.wPt||(d.wPt=new Array(7));px.fill(0);
  for(let x=0;x<W;x++){if(!auWaveAt(d.wave,t0+x/pps,t0+(x+1)/pps,pt))continue;auWaveCol(px,W,H,x,pt,AU.waveMode,x<W/2,mid,mid)}
  g.putImageData(img,0,0);
  const p=auPeriod(d);
  if(p){const fb=d.track.first_beat,ok=auGridOk(d);let k=Math.ceil((t0-fb)/p);
    for(let t=fb+k*p;t<t0+span;t+=p,k++){const x=(t-t0)*pps;g.fillStyle=!ok?'rgba(255,93,93,.35)':k%4===0?'rgba(255,255,255,.75)':'rgba(255,255,255,.22)';g.fillRect(x,0,k%4===0?2:1,H)}
    // battiti dell'altro deck in onda, portati sulla traccia di questo (tacche azzurre in basso):
    // a fase giusta coincidono con le linee della griglia; a zoom 1 s si vedono pochi ms
    const ms=dk?AU.decks[dk].phShow??auPhaseMs(dk):null;
    if(ms!=null&&ok){const sh=ms/1000;let j=Math.ceil((t0-fb-sh)/p);g.fillStyle='#3fe0d0';
      for(let t=fb+j*p+sh;t<t0+span;t+=p){const x=(t-t0)*pps;g.fillRect(x-1,H*.78,2,H*.22)}}}
  const mark=(t,c)=>{const x=(t-t0)*pps;if(x<0||x>W)return;g.fillStyle=c;g.beginPath();g.moveTo(x-6,0);g.lineTo(x+6,0);g.lineTo(x,9);g.fill()};
  const mx=d.mappa?.mix;if(mx)for(const q of['in','out']){const x=(mx[q]-t0)*pps;if(x>=-2&&x<=W){g.fillStyle=AU_PUNTO[mx.da[q]];g.fillRect(x-1,0,2,H);g.fillRect(q==='in'?x:x-10,H-5,10,5)}}
  mark(d.cue,'#ff5d5d');d.hot.forEach(t=>t!=null&&mark(t,'#4fd18b'));
  g.fillStyle=col;g.fillRect(W/2-1,0,2,H);
}
// Misuratore di fase (14/11): a sinistra i 4 battiti della battuta (rossi se l'altro deck in onda e' su un
// battito diverso), al centro la lancetta dello scarto dall'altro deck (±40 ms, tacche a 1 2 5 10 20 40; verde
// entro 2 ms, ambra entro 8), triangolo giallo = FINE impostata, a destra il valore. Lancetta smorzata.
const AU_PH_RANGE=40;
function auDrawPhase(cv,k,col){
  const g=auCanvas(cv),W=cv.width,H=cv.height;if(!W)return;
  const dpr=devicePixelRatio||1,d=AU.decks[k],o=AU.decks[auOther(k)];
  g.clearRect(0,0,W,H);
  const bw=13*dpr,gap=3*dpr,bi=d.track?auBeatInBar(d):-1,oi=o.track&&o.playing?auBeatInBar(o):-1;
  for(let i=0;i<4;i++){g.fillStyle=i!==bi?'#272c35':d.playing&&oi>=0&&oi!==bi?'#ff5d5d':col;g.fillRect(i*(bw+gap),2*dpr,bw,H-4*dpr)}
  // scala espansa al centro (radice): 1 ms ~ 1/6 della mezza barra, si vede ogni passo di FINE
  const x0=4*(bw+gap)+8*dpr,x1=W-64*dpr,cx=(x0+x1)/2,half=(x1-x0)/2,X=v=>cx+Math.sign(v)*Math.sqrt(Math.min(1,Math.abs(v)/AU_PH_RANGE))*half;
  if(half<20)return;
  g.fillStyle='#3a414d';g.fillRect(Math.round(cx)-dpr,0,2*dpr,H);
  for(const v of[1,2,5,10,20,40])for(const s of[-1,1])g.fillRect(Math.round(X(s*v)),H*(v===2||v===10?.45:.62),dpr,H*(v===2||v===10?.55:.38));
  g.font=`600 ${11*dpr}px ui-monospace,monospace`;g.textBaseline='middle';
  if(d.trimMs){const x=X(d.trimMs);g.fillStyle='#ffd23e';g.beginPath();g.moveTo(x-5*dpr,0);g.lineTo(x+5*dpr,0);g.lineTo(x,7*dpr);g.fill()}
  const raw=auPhaseMs(k);
  if(raw==null){d.phShow=null;g.fillStyle='#868e9b';g.textAlign='center';
    g.fillText(!d.track?'':!d.playing?'fase: fermo':!o.playing||!o.track?`fase: ${auOther(k)} non suona`:'fase: griglia incerta',cx,H/2);return}
  // smorzata per leggerla (lo stato arriva a 10 Hz); un salto grande si mostra subito
  d.phShow=d.phShow==null||Math.abs(raw-d.phShow)>15?raw:d.phShow+(raw-d.phShow)*.2;
  const v=d.phShow,a=Math.abs(v),c=a<=2?'#4fd18b':a<=8?'#ffb23e':'#ff5d5d',x=X(v);
  g.fillStyle=c;g.fillRect(Math.round(x)-2*dpr,1*dpr,4*dpr,H-2*dpr);
  if(a>AU_PH_RANGE){g.beginPath();const s=Math.sign(v),e=s>0?x1:x0;g.moveTo(e+s*8*dpr,H/2);g.lineTo(e,2*dpr);g.lineTo(e,H-2*dpr);g.fill()}
  g.textAlign='right';g.fillText(`${v>=0?'+':'−'}${a.toFixed(1)} ms`,W-2*dpr,H/2);
}
// Griglia per frasi della panoramica (12/11): una riga ogni N battute (4 battiti), con N tra 4 e 64
// scelto perche' le righe stiano ad almeno 9 px; ogni quarta riga piu' marcata (sezioni lunghe).
// Senza griglia affidabile (BPM incerto) niente righe: meglio nessuna che sbagliata.
const AU_PHRASE_BARS=[4,8,16,32,64];
function auPhraseGrid(d,W,minPx=9){
  const p=auPeriod(d),sec=d.track?.seconds;if(!p||!sec||!W||!auGridOk(d))return[];
  const pxBar=4*p/sec*W,n=AU_PHRASE_BARS.find(b=>b*pxBar>=minPx)||64,step=n*4*p,fb=d.track.first_beat;
  const out=[];let k=Math.ceil(-fb/step);
  for(let t=fb+k*step;t<sec;t+=step,k++)if(t>=0)out.push({x:t/sec*W,strong:k%4===0,bars:n});
  return out;
}
function auDrawOver(cv,d,col){
  const g=auCanvas(cv),W=cv.width,H=cv.height;if(!W)return;g.clearRect(0,0,W,H);
  if(!d.track||!d.wave)return;
  const gsig=[W,d.track.bpm,d.track.first_beat,auGridOk(d),AU.waveMode].join();
  if(!d.overImg||d.overImg.width!==W||d.overImg._g!==gsig){const o=document.createElement('canvas');o.width=W;o.height=H;o._g=gsig;const og=o.getContext('2d'),ov=d.wave.overview;
    // colorata come il dettaglio (dall'analisi 3 anche le basse/medie/alte); senza dettaglio grigia
    if(d.wave.n){const im=og.createImageData(W,H),sec=d.track.seconds||d.wave.n/d.wave.rate,cols=auOverCols(d.wave,W,sec);
      for(let x=0;x<W;x++){const p=cols.subarray(x*7,x*7+7);if(p[3]>0)auWaveCol(im.data,W,H,x,p,AU.waveMode,false,H/2,H/2)}
      og.putImageData(im,0,0)}
    else{og.fillStyle='#5b6372';for(let x=0;x<W;x++){const v=ov[Math.floor(x/W*ov.length)]/255;og.fillRect(x,H/2-v*H/2,1,v*H)}}
    const ph=auPhraseGrid(d,W);
    for(const l of ph)og.fillStyle=l.strong?'rgba(255,255,255,.9)':'rgba(110,185,255,.55)',og.fillRect(Math.round(l.x)-(l.strong?1:0),0,l.strong?2:1,H);
    d.overImg=o}
  g.drawImage(d.overImg,0,0);
  const px=d.pos/d.track.seconds*W;g.fillStyle='rgba(12,14,17,.55)';g.fillRect(0,0,px,H);
  // sezioni: fascia colorata in basso; Ingresso e Uscita: bandierine (ambra a mano, azzurre imparate, grigie calcolate)
  const mp=d.mappa,sec=d.track.seconds;
  if(mp){const h=Math.max(3,Math.round(H*.14));for(const s of mp.sezioni){g.fillStyle=AU_SEZ[s.tipo]||'#8a94a3';g.fillRect(s.t/sec*W,H-h,Math.max(1,s.d/sec*W-1),h)}
    if(mp.mix)for(const q of['in','out']){const x=mp.mix[q]/sec*W,l=Math.round(H*.3);g.fillStyle=AU_PUNTO[mp.mix.da[q]];g.fillRect(x-1,0,2,H);g.beginPath();g.moveTo(x,0);g.lineTo(x+(q==='in'?l:-l),0);g.lineTo(x,l);g.fill()}}
  g.fillStyle='#ff5d5d';g.fillRect(d.cue/d.track.seconds*W,0,2,H);
  g.fillStyle='#4fd18b';d.hot.forEach(t=>t!=null&&g.fillRect(t/d.track.seconds*W,0,2,H));
  g.fillStyle=col;g.fillRect(px-1,0,2,H);
  if(d.track.seconds-d.pos<30&&d.playing&&Math.floor(performance.now()/400)%2){g.strokeStyle='#ff5d5d';g.lineWidth=3;g.strokeRect(0,0,W,H)}
}

// tonalita' compatibili sulla ruota Camelot: stessa, ±1 con la stessa lettera, o relativa (stesso numero)
function auKeyMatch(a,b){const m=/^(\d{1,2})([AB])$/,x=m.exec(a),y=m.exec(b);if(!x||!y)return false;
  const d=((+x[1]-+y[1])%12+12)%12;return x[2]===y[2]?d===0||d===1||d===11:d===0}
// ordine della ruota per ordinare la libreria: 1A 1B 2A ... 12B
const auCamelotRank=c=>{const x=/^(\d{1,2})([AB])$/.exec(c||'');return x?+x[1]*2+(x[2]==='B'?1:0):99};

/* ----- widget: deck ----- */
function auDeckHtml(w){
  const k=w.deck||'A';
  return`<div class="au au-deck" data-deck="${k}">
  <div class="au-head"><b class="au-letter">${k}</b><div class="au-title"><span class="t"></span><span class="a"></span></div>
    <div class="au-dur" title="Tempo che manca alla fine (con il tempo del deck) e durata del brano"><b></b><i></i></div>
    <div class="au-key" title="Tonalità (ruota Camelot e nome) e volume del brano. Verde: si mixa bene con l'altro deck (stessa tonalità, ±1 o relativa)"><b></b><i></i></div>
    <div class="au-bpm"><b></b><i></i></div></div>
  <canvas class="au-wave" data-au="wave" title="Trascina per spostare la traccia sotto la testina; rotella: scorri, Ctrl+rotella: zoom. Tacche azzurre in basso: i battiti dell'altro deck in onda"></canvas><canvas class="au-over" data-au="seek"></canvas>
  <canvas class="au-ph" title="Fase rispetto all'altro deck in onda: 4 battiti della battuta (rossi = battuta sfasata), lancetta = scarto in ms (verde entro 2, ambra entro 8, + = questo deck in anticipo), triangolo giallo = FINE"></canvas>
  <div class="au-time"><span class="el"></span><span class="st"></span>
    <button class="au-btn sm" data-au="jump" data-v="-1" title="Punto precedente: hot cue, cue o inizio traccia">⏮</button><button class="au-btn sm" data-au="jump" data-v="1" title="Punto successivo: cue o hot cue">⏭</button>
    <button class="au-btn sm" data-au="snap" title="Acceso: cue e hot cue sul battito. Spento: dove metti la testina">SNAP</button>
    <button class="au-btn sm" data-au="wmode" title="Vista della forma d'onda: RGB (colori dalle frequenze: rosso basse, verde medie, blu alte) o 3 BANDE (basse blu, medie ambra, alte bianche)"></button>
    <button class="au-btn sm" data-au="zoom" data-v="-1" title="Zoom: piu' traccia">−</button><span class="zm"></span><button class="au-btn sm" data-au="zoom" data-v="1" title="Zoom: piu' preciso">+</button>
    <span class="rem"></span></div>
  <div class="au-ctl">
    <button class="au-btn cue" data-au="cue">CUE</button><button class="au-btn play" data-au="play">▶</button>
    <button class="au-btn" data-au="sync">SYNC</button><button class="au-btn" data-au="master">MASTER</button><button class="au-btn" data-au="keylock">KEY</button>
    <button class="au-btn" data-au="grid" title="Correggi la griglia dei battiti di questa traccia (BPM e battito 1)">GRID</button>
  </div>
  <div class="au-hot">${Array.from({length:AU_HOT},(_,i)=>`<button class="au-btn" data-au="hot" data-n="${i}" title="Vuoto: salva qui. Pieno: salta. Tieni premuto: cancella.">${i+1}</button>`).join('')}<button class="au-btn pt" data-au="punto" data-q="in">INGRESSO</button><button class="au-btn pt" data-au="punto" data-q="out">USCITA</button></div>
  <div class="au-grid" hidden>
    <button class="au-btn" data-au="gop" data-op="anchor" title="Il battito 1 della battuta (la cassa) è dove sta la testina: porta la testina sul colpo (trascina la forma d'onda) e tocca qui">⌖ 1 QUI</button>
    <button class="au-btn" data-au="gop" data-op="move" data-v="-0.005" title="Griglia 5 ms prima">‹ 5ms</button>
    <button class="au-btn" data-au="gop" data-op="move" data-v="0.005" title="Griglia 5 ms dopo">5ms ›</button>
    <button class="au-btn" data-au="gop" data-op="half" title="BPM a metà">÷2</button>
    <button class="au-btn" data-au="gop" data-op="double" title="BPM doppio">×2</button>
    <button class="au-btn" data-au="gbpm" title="Scrivi il BPM esatto">BPM</button>
    <button class="au-btn" data-au="gtap" title="Batti a tempo (almeno 4 colpi): diventa il BPM della traccia">TAP</button>
  </div>
  <div class="au-tempo"><button class="au-btn" data-au="nudge" data-v="-1" title="Tieni premuto: rallenta">‹‹</button>
    <input type="range" min="-1" max="1" step="0.001" value="0" data-au-r="tempo" data-deck="${k}" title="Tempo (doppio tocco: 0)">
    <button class="au-btn" data-au="nudge" data-v="1" title="Tieni premuto: accelera">››</button>
    <button class="au-btn au-trim" data-au="trim" data-v="-1" title="Fase fine: 1 ms indietro (resta). Tieni premuto: continua">‹</button>
    <button class="au-btn au-fine" data-au="trim0" title="Fase fine in ms (+ = in anticipo), resta finché non la cambi. Tocca: torna a 0"></button>
    <button class="au-btn au-trim" data-au="trim" data-v="1" title="Fase fine: 1 ms avanti (resta). Tieni premuto: continua">›</button>
    <select data-au-s="range" data-deck="${k}">${AU_RANGES.map(r=>`<option value="${r}">±${r*100}%</option>`).join('')}</select></div>
</div>`}
function auPaintDeck(el,w){
  const box=el.querySelector('.au-deck');if(!box)return;const k=box.dataset.deck,d=AU.decks[k],col=w.color||SWATCH[0];
  auDrawWave(box.querySelector('.au-wave'),d,col,k);auDrawOver(box.querySelector('.au-over'),d,col);
  const ph=box.querySelector('.au-ph');if(ph)auDrawPhase(ph,k,col);
  {const fb=box.querySelector('[data-au=trim0]'),t=d.trimMs||0;if(fb){const s=`FINE ${t>0?'+':t<0?'−':''}${Math.abs(t)} ms`;if(fb.textContent!==s)fb.textContent=s;fb.classList.toggle('on',!!t)}}
  const set=(sel,txt)=>{const e=box.querySelector(sel);if(e&&e.textContent!==txt)e.textContent=txt};
  set('.au-title .t',d.track?d.track.title:(d.loading?'carico…':'Scegli una traccia dalla libreria: pulsante A o B'));
  set('.au-title .a',d.track?d.track.artist:'');
  // conto alla rovescia: secondi di traccia che mancano diviso la velocita' del deck (accelerato finisce prima)
  {const rate=Math.max(.01,1+d.tempo*d.range),left=d.track?Math.max(0,(d.track.seconds-d.pos)/rate):0;
    set('.au-dur b',d.track?'-'+auFmt(left):'');set('.au-dur i',d.track?auFmt(d.track.seconds):'');
    box.querySelector('.au-dur')?.classList.toggle('end',!!d.track&&left<30)}
  set('.au-bpm b',d.track?.bpm?auBpm(d).toFixed(2):'—');
  {const t=d.track,o=AU.decks[auOther(k)].track,kb=box.querySelector('.au-key');
    set('.au-key b',t?.camelot?`${t.camelot} · ${t.key}`:'');
    set('.au-key i',t?.lufs!=null?`${t.lufs.toFixed(1)} LUFS${d.autoDb!=null?` · AUTO ${d.autoDb>=0?'+':'−'}${Math.abs(d.autoDb).toFixed(1)} dB`:''}`:'');
    kb?.classList.toggle('match',!!(t?.camelot&&o?.camelot&&auKeyMatch(t.camelot,o.camelot)));kb?.classList.toggle('weak',!!t&&(t.key_conf??1)<.25)}
  set('[data-au=wmode]',AU_WMODES[AU.waveMode]);
  set('.au-bpm i',`${d.tempo*d.range>=0?'+':''}${(d.tempo*d.range*100).toFixed(1)}%`);
  set('.au-time .el',d.playing?auFmt(d.pos):auFmtFine(d.pos));set('.au-time .zm',d.zoom+' s');
  box.querySelector('[data-au=snap]')?.classList.toggle('on',d.snap);set('.au-time .rem','-'+auFmt((d.track?.seconds||0)-d.pos));
  set('.au-time .st',d.gridEdit&&d.track?`GRID · ${d.track.bpm?d.track.bpm.toFixed(2):'—'} BPM${d.track.locked?' · bloccata':''}${AU.live?'':' · serve il motore'}`:audioDoc().active&&G.audioTlSt?.engine?'TIMELINE: comanda la traccia AUDIO':!d.track?'':!auGridOk(d)?'griglia incerta: sync solo tempo':d.sync&&!auMasterOf(k)?'sync: nessun master in onda':AU.live&&d.sync&&d.phaseErr!=null?`SYNC · fase ${d.phaseErr>=0?'+':''}${d.phaseErr.toFixed(1)} ms${d.trimMs?` · fine ${d.trimMs>0?'+':''}${d.trimMs} ms`:''}${Math.abs(d.phaseErr)>5?' · aggancio…':''}`:AU.live?(d.track?.variable?'tempo variabile: controlla la griglia':''):'simulazione');
  const on=(sel,v)=>box.querySelector(sel)?.classList.toggle('on',!!v);
  on('[data-au=grid]',d.gridEdit);
  const hotRow=box.querySelector('.au-hot'),gridRow=box.querySelector('.au-grid');if(gridRow&&gridRow.hidden===!!d.gridEdit){gridRow.hidden=!d.gridEdit;hotRow.hidden=!!d.gridEdit}
  on('[data-au=play]',d.playing);on('[data-au=sync]',d.sync);on('[data-au=master]',AU.master===k&&d.playing);on('[data-au=keylock]',d.keylock);
  box.querySelector('[data-au=play]').textContent=d.playing?'❚❚':'▶';
  box.querySelectorAll('[data-au=hot]').forEach(b=>b.classList.toggle('on',d.hot[+b.dataset.n]!=null));
  box.querySelectorAll('[data-au=punto]').forEach(b=>{const x=d.mappa?.mix,q=b.dataset.q,da=x?.da[q];b.classList.toggle('on',da==='mano');b.classList.toggle('vivo',da==='live');
    const t=(q==='in'?'Dove entra il brano':'Dove lascia il posto al prossimo')+(x?`: ${auFmt(x[q])}, ${da==='mano'?'messo a mano. Tocca: salta lì. Tieni premuto: toglie':(da==='live'?'imparato da come lo suoni':'calcolato')+'. Tocca: mettilo dove sta la testina'}`:'');if(b.title!==t)b.title=t});
  const r=box.querySelector('[data-au-r=tempo]');if(r&&document.activeElement!==r&&+r.value!==d.tempo)r.value=d.tempo;
  const s=box.querySelector('[data-au-s=range]');if(s&&document.activeElement!==s&&+s.value!==d.range)s.value=d.range;
}

/* ----- widget: mixer ----- */
// manopola rotativa: dentro c'e' l'input range di sempre (nascosto), la manopola lo muove
// trascinando in verticale (su = destra); doppio tocco: torna al centro. bip = arco dal centro.
const AU_ROT=135;
function auRot(key,label,min,max,v,ch,title){
  const bip=min<0||key==='gain';
  return`<div class="au-rot${bip?' bip':''}" data-au="rot" title="${title||label} (trascina su/giù, doppio tocco: centro)">
    <svg viewBox="0 0 40 40"><path class="tr" d="${auArc(-AU_ROT,AU_ROT)}"/><path class="val" d=""/><circle class="cap" cx="20" cy="20" r="10.5"/><line class="ptr" x1="20" y1="20" x2="20" y2="10.5"/></svg>
    <span>${label}</span><input type="range" hidden min="${min}" max="${max}" step="0.01" value="${v}" data-au-r="mix" ${ch?`data-ch="${ch}" `:''}data-key="${key}"></div>`}
function auArc(a1,a2){const R=16,p=a=>{const r=(a-90)*Math.PI/180;return`${(20+R*Math.cos(r)).toFixed(2)} ${(20+R*Math.sin(r)).toFixed(2)}`};
  if(Math.abs(a2-a1)<.5)return'';return`M${p(a1)} A${R} ${R} 0 ${a2-a1>180?1:0} 1 ${p(a2)}`}
function auPaintRot(box){
  box.querySelectorAll('.au-rot').forEach(el=>{const r=el.querySelector('input'),f=(+r.value-+r.min)/(+r.max-+r.min);
    if(el._f===f)return;el._f=f;const a=-AU_ROT+2*AU_ROT*f,b=el.classList.contains('bip')?0:-AU_ROT;
    el.querySelector('.val').setAttribute('d',auArc(Math.min(a,b),Math.max(a,b)));
    el.querySelector('.ptr').setAttribute('transform',`rotate(${a.toFixed(1)} 20 20)`)})}
function auStripHtml(k){
  const knob=(key,label,min,max,v)=>auRot(key,label,min,max,v,k);
  return`<div class="au-strip" data-ch="${k}"><b class="au-letter">${k}</b>
    <div class="au-body"><div class="au-rots">${knob('gain','GAIN',0,2,1)}${knob('hi','HI',-1,1,0)}${knob('mid','MID',-1,1,0)}${knob('lo','LOW',-1,1,0)}${knob('filter','FILTRO',-1,1,0)}</div>
    <div class="au-fadcol"><div class="au-fadrow"><canvas class="au-meter" data-ch="${k}"></canvas><input class="au-vfader" type="range" min="0" max="1" step="0.01" value="1" data-au-r="mix" data-ch="${k}" data-key="fader"></div>
    <button class="au-btn au-hp" data-au="chcue" data-ch="${k}" title="Preascolto in cuffia">🎧</button></div></div></div>`}
function auMixerHtml(){
  return`<div class="au au-mixer"><div class="au-strips">${auStripHtml('A')}
    <div class="au-strip au-mid"><b class="au-letter">M</b>
      <div class="au-body"><div class="au-rots">${auRot('master','MASTER',0,1,.9)}${auRot('cue_mix','CUE · MIX',0,1,.5,null,'Cuffia: a sinistra solo i canali con 🎧, a destra solo il master')}${auRot('cue_level','CUE · VOL',0,1,.8,null,'Volume della cuffia')}</div>
      <div class="au-fadcol"><div class="au-fadrow au-mst" title="Uscita master: sinistro e destro"><canvas class="au-meter" data-ch="L"></canvas><canvas class="au-meter" data-ch="R"></canvas></div>
      <div class="au-lr au-hp"><span>L</span><span>R</span></div>
      <button class="au-btn au-hp au-ag" data-au="autogain" title="AUTO GAIN: ogni brano portato allo stesso volume (−10 LUFS, dall'analisi), sopra la manopola GAIN. Serve l'analisi nuova dei brani">AUTO</button></div></div></div>
    ${auStripHtml('B')}
    <div class="au-strip au-line" hidden title="Audio delle sorgenti NDI dal motore video: segue l'immagine (fader del canale, crossfader A/B, master video)"><b class="au-letter">V</b>
      <div class="au-fadcol"><div class="au-fadrow"><canvas class="au-meter" data-ch="V"></canvas><input class="au-vfader" type="range" min="0" max="1" step="0.01" value="0.8" data-au-r="mix" data-key="line" title="VIDEO: volume dell'audio NDI"></div>
      <button class="au-btn au-hp" data-au="lineon" title="VIDEO acceso/spento">ON</button></div></div></div>
    <label class="au-xf"><button class="au-btn au-xfc" data-au="xfcurve" title="Curva del crossfader">ARMONICO</button><span>A</span><input type="range" min="-1" max="1" step="0.01" value="0" data-au-r="mix" data-key="xfader" title="Crossfader (doppio tocco: centro)"><span>B</span></label></div>`}
function auPaintMixer(el){
  const box=el.querySelector('.au-mixer');if(!box)return;
  box.querySelectorAll('.au-meter').forEach(cv=>{const g=auCanvas(cv),W=cv.width,H=cv.height;if(!W)return;
    const k=cv.dataset.ch,sim=()=>Math.max(AU.mix.A.out||0,AU.mix.B.out||0)*AU.mix.master,v=Math.min(1,k==='L'?(AU.live?AU.meterL:sim()):k==='R'?(AU.live?AU.meterR:sim()):k==='V'?(AU.line?.meter||0):AU.mix[k].meter);
    g.clearRect(0,0,W,H);g.fillStyle='#272c35';g.fillRect(0,0,W,H);
    const h=v*H;const grd=g.createLinearGradient(0,H,0,0);grd.addColorStop(0,'#4fd18b');grd.addColorStop(.75,'#ffb23e');grd.addColorStop(1,'#ff5d5d');
    g.fillStyle=grd;g.fillRect(0,H-h,W,h)});
  box.querySelectorAll('[data-au-r=mix]').forEach(r=>{if(document.activeElement===r||r.parentNode.classList.contains('drag'))return;
    const v=r.dataset.ch?AU.mix[r.dataset.ch][r.dataset.key]:AU.mix[r.dataset.key];if(+r.value!==v)r.value=v});
  auPaintRot(box);
  // striscia VIDEO: solo col motore vero che ha l'ingresso; ON verde se acceso, rosso se spento
  const ln=AU.live?AU.line:null,lv=box.querySelector('.au-line');
  if(lv){lv.hidden=!ln;box.querySelector('.au-strips').classList.toggle('has-line',!!ln);
    if(ln){const b=lv.querySelector('[data-au=lineon]'),inp=ln.input;b.classList.toggle('on',ln.on);b.classList.toggle('off',!ln.on);b.textContent=ln.on?'ON':'OFF';
      const t=`Audio delle sorgenti NDI dal motore video (segue l'immagine). ${inp?.ok?`Arriva: ${Math.round(inp.rate/1000)} kHz${inp.lost?`, ${inp.lost} pacchetti persi`:''}`:'Nessun audio NDI in onda adesso'}`;if(lv.title!==t)lv.title=t}}
  box.querySelector('[data-au=autogain]')?.classList.toggle('on',!!AU.mix.autogain);
  // curva del crossfader: giro armonico -> pesante -> escluso
  const xc=box.querySelector('[data-au=xfcurve]');if(xc){const c=AU.mix.xf_curve??2,[t,h]=AU_XF[c]||AU_XF[2];
    if(xc.textContent!==t){xc.textContent=t;xc.title='Curva del crossfader: '+h+' (tocca per cambiare)'}xc.classList.toggle('on',c!==0);xc.classList.toggle('warn',c===1);
    box.querySelector('.au-xf input')?.classList.toggle('au-dim',c===0)}
  // 🎧: senza canali cuffia sull'uscita del motore (scheda a 2 canali) il preascolto non si sente
  const noPh=AU.live&&AU.phones===false;
  box.querySelectorAll('[data-au=chcue]').forEach(b=>{b.classList.toggle('on',AU.mix[b.dataset.ch].cue);b.classList.toggle('na',noPh);
    const t=noPh?'Preascolto in cuffia: l\'uscita del motore non ha i canali 3-4 (cuffia)':'Preascolto in cuffia (canali 3-4 della scheda)';if(b.title!==t)b.title=t});
}

/* ----- widget: libreria e playlist ----- */
// Playlist globali (come la collezione di Traktor): le salva il bridge accanto
// all'analisi (audio-lib.js, <cache>/playlists.json) e le rimanda a tutti i tablet.
// AU.lib.view = '' (tutta la libreria) | id della playlist mostrata.
function auPlaylist(id){return AU.playlists.find(p=>p.id===id)||null}
function auSavePlaylists(list){
  if(!bridgeOnline()){showError('Playlist: server OPS non connesso, modifica non salvata.');return false}
  AU.playlists=list;emit({type:'audio_playlists_set',playlists:list},true);return true;
}
function auSetPlaylist(id,fn){const list=AU.playlists.map(p=>p.id===id?{...fn({...p,tracks:[...p.tracks]}),updated:new Date().toISOString()}:p);return auSavePlaylists(list)}
async function auNewPlaylist(withTrack){
  const name=(await uiPrompt('Nome della nuova playlist',''))?.trim();if(!name)return null;
  const p={id:'pl-'+uid()+uid(),name:name.slice(0,80),tracks:withTrack?[withTrack]:[],updated:new Date().toISOString()};
  if(!auSavePlaylists([...AU.playlists,p]))return null;
  showInfo(`Playlist "${p.name}" creata${withTrack?' con il brano':''}.`);return p;
}
// 17/11: playlist da una cartella della libreria (anche le sottocartelle), nell'ordine dei file
function auFolderTracks(folder,sub=true){
  return AU.tracks.filter(t=>t.folder===folder||(sub&&folder&&t.folder.startsWith(folder+'/'))||(!folder&&sub))
    .sort((a,b)=>String(a.path||a.title).localeCompare(String(b.path||b.title),'it',{numeric:true}));
}
async function auPlaylistFromFolder(folder){
  if(folder==null){
    const folders=[...new Set(AU.tracks.map(t=>t.folder))].filter(Boolean).sort((a,b)=>a.localeCompare(b,'it',{numeric:true}));
    if(!folders.length){showError('Libreria senza cartelle: prima Aggiorna la libreria.');return null}
    folder=await uiChoose('Playlist da quale cartella?',folders.map(f=>({label:`${f} (${auFolderTracks(f).length})`,value:f,on:f===AU.lib.folder})));
    if(folder==null)return null;
  }
  const direct=auFolderTracks(folder,false),all=auFolderTracks(folder);
  let tracks=all;
  if(all.length>direct.length){
    const pick=await uiChoose(`"${folder}"`,[{label:`Con le sottocartelle (${all.length} brani)`,value:'all',on:true},{label:`Solo questa cartella (${direct.length} brani)`,value:'dir',off:!direct.length}]);
    if(pick==null)return null;tracks=pick==='dir'?direct:all;
  }
  if(!tracks.length){showError(`Nessun brano analizzato in "${folder}".`);return null}
  const name=(await uiPrompt('Nome della playlist',folder.split('/').pop()))?.trim();if(!name)return null;
  const p={id:'pl-'+uid()+uid(),name:name.slice(0,80),tracks:tracks.map(t=>t.id),folder,updated:new Date().toISOString()};
  if(!auSavePlaylists([...AU.playlists,p]))return null;
  showInfo(`Playlist "${p.name}" creata con ${tracks.length} brani da "${folder}".`);return p;
}
// 20/11: analisi dei brani dalla Plancia (audio-analyze.js nel bridge: gaia-audio analyze in un processo
// a parte, bassa priorita') e cartelle musica in piu' oltre a quella del docker (USB, altri dischi di OPS)
async function auRoots(){const r=await(await fetch('/api/audio/roots')).json();if(!r.ok)throw new Error(r.error);return r.roots}
// cartella della libreria (relativa alla principale, o assoluta "E:/Musica/..") -> percorso su OPS
function auFolderAbs(f,roots){return /^[A-Za-z]:\//.test(f)?f.replace(/\//g,'\\'):roots.find(r=>r.main).path+'\\'+f.replace(/\//g,'\\')}
async function auAnalyzeMenu(){
  const j=G.audioAnalyze;
  if(j?.running){
    if(await uiConfirm(`Analisi in corso: ${j.n} di ${j.tot||'?'} brani in "${j.folder}".\nFermarla? I brani già analizzati restano.`,{ok:'Ferma l\'analisi',cancel:'Lascia andare'}))emit({type:'audio_analyze',action:'stop'},true);
    return}
  let roots;try{roots=await auRoots()}catch(e){showError('Cartelle musica non raggiungibili: '+e.message);return}
  const cur=AU.lib.folder;
  const items=[...roots.map((r,i)=>({label:`${r.name}: ${r.online?`${r.analyzed} di ${r.files} analizzati`:'non collegata'}`,value:'r'+i,off:!r.online,on:r.online&&r.analyzed<r.files})),
    ...(cur?[{label:`Solo la cartella "${cur}"`,value:'cur'}]:[]),
    {label:'＋ Aggiungi cartella (USB, altro disco)…',value:'add'},
    ...(roots.length>1?[{label:'Togli una cartella…',value:'rm'}]:[])];
  const pick=await uiChoose('Analisi dei brani',items,{hint:'BPM, griglia e forma d\'onda dei brani nuovi o cambiati; quelli già fatti non si rifanno. Gira a parte e a bassa priorità: intanto si può suonare.'});
  if(pick==null)return;
  if(pick==='add'){await auAddRoot();return}
  if(pick==='rm'){await auRemoveRoot(roots.filter(r=>!r.main));return}
  const r=pick==='cur'?null:roots[+pick.slice(1)],folder=r?r.path:auFolderAbs(cur,roots),todo=r?r.files-r.analyzed:null;
  const how=await uiChoose(`Analizzare "${r?r.name:cur}"`,[{label:`Solo i brani nuovi o cambiati${todo!=null?` (${todo})`:''}`,value:'new',on:true},{label:'Tutto da capo (lento; le griglie corrette a mano restano)',value:'force'}]);
  if(!how)return;
  emit({type:'audio_analyze',action:'start',folder,force:how==='force'},true);
}
// sfoglia le cartelle di OPS (dischi, poi sottocartelle) e aggiunge quella scelta come cartella musica
async function auAddRoot(){
  let p='';
  for(;;){
    let r;try{r=await(await fetch('/api/audio/dirs?path='+encodeURIComponent(p))).json()}catch(e){r={ok:false,error:e.message}}
    if(!r.ok){showError('Cartella non leggibile: '+(r.error||'?'));if(!p)return;p='';continue}
    const items=[...(r.path?[{label:`✓ Usa questa cartella${r.audio?` (${r.audio} brani qui)`:''}`,value:'__use',cls:'primary'},{label:'⬆ Su',value:'__up'}]:[]),...r.dirs.map(d=>({label:d.name,value:d.path}))];
    const v=await uiChoose(r.path||'Quale disco? (chiavetta USB, disco esterno…)',items,{hint:'Sono le cartelle di OPS. Entra nella cartella della musica e tocca "Usa questa cartella": vale anche con le sottocartelle.'});
    if(v==null)return;
    if(v==='__up'){p=r.parent||'';continue}
    if(v!=='__use'){p=v;continue}
    const name=(await uiPrompt('Nome della cartella musica',r.path.split(/[\\/]/).filter(Boolean).pop()||r.path))?.trim();if(!name)return;
    let roots;try{roots=(await auRoots()).filter(x=>!x.main).map(x=>({path:x.path,name:x.name}))}catch(e){showError(e.message);return}
    const now=await uiConfirm(`"${name}" aggiunta alle cartelle musica.\nAnalizzare adesso i suoi brani?`,{ok:'Analizza',cancel:'Più tardi'});
    emit({type:'audio_roots_set',roots:[...roots,{path:r.path,name}],...(now?{analyze:r.path}:{})},true);
    return;
  }
}
async function auRemoveRoot(list){
  const v=await uiChoose('Togliere quale cartella musica?',list.map(r=>({label:`${r.name} (${r.path})`,value:r.path})));
  if(v==null)return;const r=list.find(x=>x.path===v);
  if(!await uiConfirm(`Togliere "${r.name}" dalle cartelle musica?\nI file non vengono toccati; i brani già analizzati restano in libreria.`,{ok:'Togli'}))return;
  emit({type:'audio_roots_set',roots:list.filter(x=>x.path!==v).map(x=>({path:x.path,name:x.name}))},true);
}
function auAnaHtml(j){
  if(!j?.running)return'';
  const pct=j.tot?Math.round(j.n/j.tot*100):0;
  const t=`Analisi di ${j.folder}${j.force?' (da capo)':''}: ${j.n} di ${j.tot||'?'} · ${j.analyzed} nuovi, ${j.cached} già fatti${j.failed?`, ${j.failed} errori`:''}${j.last?' · ora: '+j.last:''}. Tocca per fermarla.`;
  return`<button class="au-vban on" data-au="analyze" title="${esc(t)}">ANALISI ${j.n}/${j.tot||'…'}<i style="width:${pct}%"></i></button>`}
async function auAddToPlaylist(id){
  const t=AU.tracks.find(x=>x.id===id);if(!t)return;
  const pick=await uiChoose(`Aggiungi "${t.title}" a…`,[...AU.playlists.map(p=>({label:`${p.name} (${p.tracks.length})`,value:p.id,on:p.id===AU.lib.lastPl})),{label:'＋ Nuova playlist…',value:'__new'}]);
  if(pick==null)return;
  if(pick==='__new'){const p=await auNewPlaylist(id);if(p)AU.lib.lastPl=p.id;return}
  const p=auPlaylist(pick);if(!p)return;AU.lib.lastPl=pick;
  if(p.tracks.includes(id)){showInfo(`"${t.title}" è già in "${p.name}".`);return}
  if(auSetPlaylist(pick,x=>({...x,tracks:[...x.tracks,id]})))showInfo(`"${t.title}" aggiunto a "${p.name}" (${p.tracks.length+1}).`);
}
async function auPlaylistMenu(){
  const p=auPlaylist(AU.lib.view);if(!p)return;
  const pick=await uiChoose(`Playlist "${p.name}"`,[...(p.folder?[{label:`Aggiorna da "${p.folder}"`,value:'refresh'}]:[]),{label:'Rinomina',value:'ren'},{label:'Duplica',value:'dup'},{label:'Svuota',value:'clr'},{label:'Elimina playlist',value:'del',cls:'danger'}]);
  if(pick==='ren'){const n=(await uiPrompt('Nuovo nome',p.name))?.trim();if(n)auSetPlaylist(p.id,x=>({...x,name:n.slice(0,80)}))}
  else if(pick==='refresh'){
    // brani nuovi della cartella in fondo, nell'ordine dei file; quelli gia' presenti restano dove sono
    const have=new Set(p.tracks),add=auFolderTracks(p.folder).filter(t=>!have.has(t.id));
    if(!add.length){showInfo(`Nessun brano nuovo in "${p.folder}".`);return}
    if(auSetPlaylist(p.id,x=>({...x,tracks:[...x.tracks,...add.map(t=>t.id)]})))showInfo(`${add.length} brani aggiunti da "${p.folder}".`)}
  else if(pick==='dup'){const c={...p,id:'pl-'+uid()+uid(),name:(p.name+' (copia)').slice(0,80),tracks:[...p.tracks],updated:new Date().toISOString()};if(auSavePlaylists([...AU.playlists,c]))AU.lib.view=c.id}
  else if(pick==='clr'){if(await uiConfirm(`Togliere tutti i ${p.tracks.length} brani da "${p.name}"?`,{ok:'Svuota'}))auSetPlaylist(p.id,x=>({...x,tracks:[]}))}
  else if(pick==='del'){const used=auTimelineUses(p.id);
    if(!await uiConfirm(`Eliminare la playlist "${p.name}"?${used?`\nÈ usata da ${used} cue della traccia AUDIO: resteranno senza playlist.`:''}\nI brani restano nella libreria.`,{ok:'Elimina'}))return;
    if(auSavePlaylists(AU.playlists.filter(x=>x.id!==p.id))){AU.lib.view='';showInfo(`Playlist "${p.name}" eliminata.`)}}
}
// cue della timeline audio che usano una playlist (pagina Timeline): 0 se il modulo non c'e'
function auTimelineUses(id){return(L.audioTimeline?.cues||[]).filter(c=>c.src?.kind==='playlist'&&c.src.id===id).length}
// 23/11: brani gia' suonati nella sessione (audio-played.js nel bridge: almeno 30 s in onda)
async function auPlayedMenu(){
  const n=Object.keys(G.audioPlayed?.played||{}).length,since=G.audioPlayed?.since;
  const k=await uiChoose(`Brani suonati: ${n}${since?` dalle ${new Date(since).toLocaleString('it-IT',{day:'numeric',month:'short',hour:'2-digit',minute:'2-digit'})}`:''}`,[
    {label:AU.lib.hidePlayed?'Mostra anche i suonati':'Nascondi i suonati',value:'hide',on:true},
    {label:'Nuova sessione (azzera i segni)',value:'reset',cls:'danger'}],{hint:'Un brano è suonato quando resta almeno 30 secondi in onda (play, fader aperto, crossfader dalla sua parte). La sessione resta finché non ne apri una nuova (o dopo 12 ore senza musica).'});
  if(k==='hide'){AU.lib.hidePlayed=!AU.lib.hidePlayed}
  else if(k==='reset'&&await uiConfirm('Nuova sessione: tutti i brani tornano “non suonati”.',{ok:'Nuova sessione'}))emit({type:'audio_played_reset'},true);
}
// 23/11: rianalisi avanzata di un brano letto male (BPM doppio/meta', griglia sbagliata): da capo,
// con la gamma di tempo scelta (gaia-audio analyze --range); la griglia a mano si toglie solo se lo dici
async function auReanalyze(id){
  const t=AU.tracks.find(x=>x.id===id);if(!t)return;
  if(G.audioAnalyze?.running){showError('C’è già un’analisi in corso: aspetta che finisca.');return}
  const tag=t.tag_bpm&&t.tag_bpm>=50&&t.tag_bpm<=220?Math.round(t.tag_bpm):0;
  const items=[
    ...(tag?[{label:`Vicino al BPM scritto nel file: ${tag} (${tag-6}–${tag+6})`,value:`${tag-6}-${tag+6}`,on:true}]:[]),
    {label:'Normale 88–175 (da capo)',value:'88-175',on:!tag},
    {label:'Lento 60–110 · dub, reggae, hip hop, downtempo',value:'60-110'},
    {label:'Medio 85–135 · house, pop, funk',value:'85-135'},
    {label:'Veloce 120–180 · techno, dancehall, trance',value:'120-180'},
    {label:'Molto veloce 150–200 · drum & bass, jungle',value:'150-200'},
    {label:'Scrivo io il BPM giusto…',value:'ask'}];
  let r=await uiChoose(`Rianalisi di “${t.title}” (ora ${t.bpm?t.bpm.toFixed(2):'—'} BPM)`,items,{hint:'Rifà l’analisi di questo brano da capo cercando il tempo solo nella gamma scelta: utile quando il BPM è il doppio o la metà di quello giusto, o la griglia non torna. Se il brano è su un deck, ricaricalo dopo.'});
  if(!r)return;
  if(r==='ask'){const v=parseFloat(String(await uiPrompt('BPM giusto (circa)',t.bpm?t.bpm.toFixed(0):'')||'').replace(',','.'));if(!(v>=50&&v<=220))return;const b=Math.round(v);r=`${Math.max(40,b-4)}-${Math.min(240,b+4)}`}
  let unlock=false;
  if(t.locked){if(!await uiConfirm('La griglia di questo brano è stata corretta a mano.\nLa sostituisco con la nuova analisi?',{ok:'Sostituisci',cancel:'Lascia stare'}))return;unlock=true}
  emit({type:'audio_analyze',action:'track',id,range:r,unlock},true);
  showInfo(`Rianalisi di “${t.title}” con BPM ${r.replace('-','–')}…`);
}
function auLibRows(){
  const q=AU.lib.q.trim().toLowerCase(),match=t=>!q||(t.title+' '+t.artist+' '+t.folder).toLowerCase().includes(q);
  const pl=auPlaylist(AU.lib.view);
  // playlist: nell'ordine della playlist (i brani tolti dalla libreria restano visibili, da togliere)
  if(pl){const byId=new Map(AU.tracks.map(t=>[t.id,t]));
    return pl.tracks.map((id,i)=>({...(byId.get(id)||{id,title:'(brano non più in libreria)',artist:'',folder:'',bpm:0,seconds:0,confidence:0,missing:true}),plIndex:i})).filter(match)}
  const f=AU.lib.folder;
  const pl0=G.audioPlayed?.played||{};
  let list=AU.tracks.filter(t=>(!f||t.folder===f)&&match(t)&&!(AU.lib.hidePlayed&&pl0[t.id]));
  const key=AU.lib.sort,dir=AU.lib.dir,val=t=>key==='bpm'?t.bpm:key==='seconds'?t.seconds:key==='confidence'?t.confidence:key==='camelot'?auCamelotRank(t.camelot):key==='lufs'?(t.lufs??-99):String(t[key]||'').toLowerCase();
  list=[...list].sort((a,b)=>{const x=val(a),y=val(b);return(x<y?-1:x>y?1:0)*dir});
  return list;
}
function auLibHtml(){
  return`<div class="au au-lib"><div class="au-libbar"><span class="au-sim"></span>
    <select data-au-s="view" title="Tutta la libreria o una playlist"></select>
    <button class="btn sm ghost" data-au="plnew" title="Nuova playlist">＋ Playlist</button>
    <button class="btn sm ghost au-plmenu" data-au="plmenu" title="Rinomina, duplica, svuota o elimina la playlist">⋯</button>
    <span class="au-modes"></span>
    <span class="au-auto"></span>
    <input type="search" placeholder="Cerca titolo, artista, cartella" data-au-s="q">
    <select data-au-s="folder"></select>
    <span class="au-ana"></span>
    <span class="au-libn hint"></span>
    <button class="btn sm ghost au-played-btn" data-au="played" title="Brani già suonati in questa sessione: nascondili o apri una sessione nuova">✓ suonati</button>
    <button class="btn sm ghost" data-au="libreload">Aggiorna</button>
    <button class="btn sm ghost" data-au="analyze" title="Analizza i brani nuovi (BPM, griglia, forma d'onda); cartelle musica in più (USB, altri dischi)">Analizza…</button></div>
    <div class="au-libtab"></div></div>`}
// Autoplay (audio-auto.js nel bridge): suona da solo dalla playlist scelta qui sopra o da tutta
// la libreria, in ordine o a caso, con dissolvenza. Indipendente dalla timeline.
// Chi comanda i deck (12/11): LIVE = a mano, PLAYLIST = autoplay, TIMELINE = traccia AUDIO dello
// show. La timeline ha sempre la precedenza: accesa, l'autoplay aspetta e il live non conta.
function auMode(){return L.audioTimeline?.active?'timeline':G.audioAuto?.active?'playlist':'live'}
function auModesHtml(){
  const m=auMode(),n=AU.netOut,b=(k,l,t)=>`<button class="au-mode${m===k?' on':''}" data-au="mode" data-k="${k}" title="${t}">${l}</button>`;
  const lv=n?.on?Math.round(Math.min(1,+n.level||0)*100):0;
  return`<span class="au-mode-seg">${b('live','LIVE','A mano: deck, fader e crossfader li muovi tu')}${b('playlist','PLAYLIST','Autoplay: suona da solo dalla playlist o dalla libreria')}${b('timeline','TIMELINE','La traccia AUDIO della timeline dello show: ha sempre la precedenza')}</span>`+
    (n?`<button class="au-vban${n.on?' on':''}${n.ok===false?' bad':''}" data-au="vban" title="${esc(`Copia del mix in rete (VBAN) per Controller e PatchDeck: ${n.device||''}${n.error?' · '+n.error:''}. Vale in tutti i modi.`)}">VBAN ${n.on?'ON':'OFF'}<i style="width:${lv}%"></i></button>`:'')+
    auLightsHtml();
}
// Sorgente delle luci (copia per DMX Master su VB-Cable): mix della Console o audio dalla rete (VBAN dal
// Controller, nota OPS 62). Con RETE scelta e rete muta il motore torna da solo sulla Console: bordo rosso.
function auLightsHtml(){
  const i=AU.lightsIn;if(!i)return'';
  const net=i.source==='net',live=i.using==='net',lv=Math.round(Math.min(1,+i.level||0)*100);
  const who=i.from?`${i.stream||'?'} da ${i.from}${i.rate?` · ${Math.round(i.rate/100)/10} kHz`:''}`:'nessun flusso ricevuto';
  const t=`Luci (copia per DMX Master): ${net?'dalla RETE':'dalla CONSOLE'}. Ingresso ${i.device}: ${who}${i.lost?` · ${i.lost} pacchetti persi`:''}${i.other?` · ATTENZIONE: anche ${i.other} manda un flusso con questo nome (ignorato)`:''}${net&&!live?' · rete muta: le luci usano la Console':''}. Tocca per cambiare.`;
  return`<button class="au-vban au-lin${net?' on':''}${net&&!live?' bad':''}" data-au="lightsrc" title="${esc(t)}">LUCI ← ${net?'RETE':'CONSOLE'}<i style="width:${i.ok?lv:0}%"></i></button>`;
}
async function auModeSet(k){
  const m=auMode();if(k===m)return;
  if(m==='timeline'){   // la timeline comanda: per uscirne si spegne la traccia AUDIO
    if(!await uiConfirm(`La traccia AUDIO della timeline sta comandando i deck.\nSpegnerla e passare a ${k==='live'?'LIVE (a mano)':'PLAYLIST'}?`,{ok:'Spegni la timeline audio'}))return;
    L.audioTimeline={...audioDoc(),active:false};save();refreshShowTimelines();
  }
  if(k==='live'){if(G.audioAuto?.active)emit({type:'audio_auto',action:'stop'},true);showInfo('AUDIO LIVE: la Console a mano.');return}
  if(k==='playlist'){if(!G.audioAuto?.active)auAutoStart();return}
  if(k==='timeline')toggleAudioActive();
}
function auAutoHtml(){
  const a=G.audioAuto;
  if(!a?.active)return'';   // si parte da PLAYLIST nella barra dei modi
  const who=x=>x?esc(x.title+(x.artist?' – '+x.artist:'')):'';
  const msg=a.stopping?'si ferma…':a.waiting?'in attesa: comanda la traccia AUDIO della timeline':a.error?esc(a.error)
    :a.now?`${a.now.deck} · ${who(a.now)} <span class="dim">${auFmt(a.now.pos)} / ${auFmt(a.now.len)}</span>${a.next?` <span class="dim">→ ${who(a.next)}</span>`:''}`:'carico…';
  return`<span class="au-auto-on" title="${esc(`${a.sourceName} · ${a.mode==='order'?'in ordine':'a caso'} · dissolvenza ${a.fade} s`)}"><b>AUTO</b> ${msg}</span>
    <button class="au-btn" data-au="autonext" title="Brano successivo (con dissolvenza)"${a.stopping||a.waiting?' disabled':''}>⏭</button><button class="au-btn" data-au="autostop" title="Ferma l'autoplay (sfuma il brano in onda)"${a.stopping?' disabled':''}>■</button>`}
async function auAutoStart(){
  const pl=auPlaylist(AU.lib.view),src=pl?`la playlist "${pl.name}" (${pl.tracks.length} brani)`:`tutta la libreria (${AU.tracks.length} brani)`;
  const mode=await uiChoose(`Autoplay da ${src}`,[...(pl?[{label:'In ordine',value:'order'}]:[]),{label:'A caso',value:'shuffle'}],
    {hint:'Suona da solo sui deck A e B, alternandoli, finché non lo fermi. Per cambiare sorgente scegli prima la playlist nella Libreria. Se la traccia AUDIO della timeline è accesa comanda lei e l\'autoplay aspetta.'});
  if(!mode)return;
  const fade=await uiChoose('Dissolvenza tra un brano e l\'altro',[0,4,8,12,20].map(s=>({label:s?`${s} s`:'Nessuna (taglio)',value:String(s),on:s===8})));
  if(fade==null)return;
  emit({type:'audio_auto',action:'start',source:pl?pl.id:'',mode,fade:+fade},true);
}
function auPaintLib(el){
  const box=el.querySelector('.au-lib');if(!box)return;
  {const mb=box.querySelector('.au-modes'),n=AU.netOut,li=AU.lightsIn,msig=JSON.stringify([auMode(),n&&[n.on,n.ok,Math.round((+n.level||0)*20)],li&&[li.source,li.using,li.ok,li.from,li.stream,li.lost,Math.round((+li.level||0)*20)]]);
    if(mb&&mb._sig!==msig){mb._sig=msig;mb.innerHTML=auModesHtml()}}
  {const ab=box.querySelector('.au-auto'),a=G.audioAuto,h=auAutoHtml(),sig=a?.active?JSON.stringify({...a,now:a.now&&{...a.now,pos:Math.floor(a.now.pos)}}):'off';
    if(ab&&ab._sig!==sig){ab._sig=sig;ab.innerHTML=h;ab.classList.toggle('on',!!a?.active)}}
  {const ab=box.querySelector('.au-ana'),j=G.audioAnalyze,sig=JSON.stringify(j?.running?[j.n,j.tot,j.failed]:0);
    if(ab&&ab._sig!==sig){ab._sig=sig;ab.innerHTML=auAnaHtml(j)}}
  if(AU.lib.view&&!auPlaylist(AU.lib.view))AU.lib.view='';   // playlist eliminata da un altro tablet
  const pl=auPlaylist(AU.lib.view);
  const vs=box.querySelector('[data-au-s=view]'),vsig=JSON.stringify([AU.lib.view,AU.playlists.map(p=>[p.id,p.name,p.tracks.length])]);
  if(vs._sig!==vsig){vs._sig=vsig;vs.innerHTML=`<option value="">Tutta la libreria</option>`+AU.playlists.map(p=>`<option value="${esc(p.id)}">▶ ${esc(p.name)} (${p.tracks.length})</option>`).join('');vs.value=AU.lib.view}
  box.querySelector('.au-plmenu').hidden=!pl;
  const folders=[...new Set(AU.tracks.map(t=>t.folder))].sort();
  const fs=box.querySelector('[data-au-s=folder]'),fsig=folders.join('|');
  if(fs._sig!==fsig){fs._sig=fsig;fs.innerHTML=`<option value="">Tutte le cartelle</option>`+folders.map(f=>`<option>${esc(f)}</option>`).join('');fs.value=AU.lib.folder}
  fs.hidden=!!pl;
  const sim=box.querySelector('.au-sim'),o=AU.out;
  const [st,tip]=!AU.live?['SIMULAZIONE · NESSUN SUONO','Il motore audio gaia-audio non è collegato: i comandi si provano qui, ma non esce suono']
    :o?.ok?['MOTORE · '+o.device+(AU.lightsOut?(AU.lightsOut.ok?' · LUCI ✓':' · LUCI ✗'):''),'Motore gaia-audio collegato: uscita '+o.device+(o.rate?' a '+o.rate+' Hz':'')+(AU.cueOut?(AU.cueOut.ok?' · cuffia: '+AU.cueOut.device:' · cuffia NON aperta ('+(AU.cueOut.device||'')+': '+(AU.cueOut.error||'?')+')'):'')+(AU.lightsOut?(AU.lightsOut.ok?' · luci (DMX Master): '+AU.lightsOut.device+' a '+AU.lightsOut.rate+' Hz':' · uscita luci NON aperta ('+(AU.lightsOut.device||'')+': '+(AU.lightsOut.error||'?')+')'):'')]
    :['MOTORE · NESSUNA USCITA','Motore collegato ma senza scheda audio: '+(o?.error||'uscita non aperta')+'. Riprova da solo ogni 5 s.'];
  if(sim.textContent!==st){sim.textContent=st;sim.title=tip;sim.classList.toggle('live',!!(AU.live&&o?.ok))}
  const rows=auLibRows(),loaded=['A','B'].map(k=>AU.decks[k].track?.id||''),played=G.audioPlayed?.played||{},nPlayed=Object.keys(played).length,ana=G.audioAnalyze?.running?G.audioAnalyze.file||'*':'';
  {const pb=box.querySelector('.au-played-btn'),lab=`✓ ${nPlayed} suonat${nPlayed===1?'o':'i'}${AU.lib.hidePlayed?' · nascosti':''}`;if(pb&&pb.textContent!==lab){pb.textContent=lab;pb.classList.toggle('on',!!AU.lib.hidePlayed)}}
  const sig=JSON.stringify([AU.libState,AU.lib,rows.length,rows.map(r=>r.id).join().length,rows[0]?.id,rows[rows.length-1]?.id,loaded,pl?.tracks,nPlayed,G.audioPlayed?.since,ana]);
  const tab=box.querySelector('.au-libtab');if(tab._sig===sig)return;tab._sig=sig;
  const tot=pl?pl.tracks.reduce((s,id)=>s+(AU.tracks.find(t=>t.id===id)?.seconds||0),0):0;
  box.querySelector('.au-libn').textContent=AU.libState||(pl?`${pl.tracks.length} brani · ${auFmt(tot)}`:`${rows.length} di ${AU.tracks.length} tracce`);
  const th=(k,l)=>pl?`<th>${l}</th>`:`<th data-au="sort" data-k="${k}"${AU.lib.sort===k?` class="on"`:''}>${l}${AU.lib.sort===k?(AU.lib.dir>0?' ▲':' ▼'):''}</th>`;
  const n=pl?pl.tracks.length:0;
  const ctl=t=>pl?`<td class="au-plctl"><button class="au-btn" data-au="plup" data-i="${t.plIndex}"${t.plIndex?'':' disabled'} title="Su">▲</button><button class="au-btn" data-au="pldown" data-i="${t.plIndex}"${t.plIndex<n-1?'':' disabled'} title="Giù">▼</button><button class="au-btn" data-au="plrm" data-i="${t.plIndex}" title="Togli dalla playlist">✕</button></td>`
    :`<td class="au-plctl"><button class="au-btn" data-au="pladd" data-id="${t.id}" title="Aggiungi a una playlist">＋</button></td>`;
  // tonalita' che si mixa con quella del deck in onda (o del master): verde
  const onAir=AU.decks[AU.master]?.track?.camelot,keyCls=t=>t.camelot&&onAir&&auKeyMatch(t.camelot,onAir)?' au-kmatch':(t.key_conf??1)<.25?' dim':'';
  tab.innerHTML=`<table><thead><tr><th></th>${pl?'<th>#</th>':''}${th('title','Titolo')}${th('artist','Artista')}${th('bpm','BPM')}${th('camelot','Tonalità')}${th('lufs','LUFS')}${th('seconds','Durata')}${th('confidence','Griglia')}${pl?'':th('folder','Cartella')}<th></th></tr></thead><tbody>
    ${rows.slice(0,400).map(t=>`<tr data-id="${esc(t.id)}"${loaded.includes(t.id)?' class="on"':played[t.id]?' class="au-played"':''}${t.missing||t.offline?' class="au-miss"':''}${t.offline?' title="Disco non collegato"':''}><td class="au-load">${t.missing||t.offline?'':`<button class="au-btn" data-au="load" data-deck="A" data-id="${t.id}">A</button><button class="au-btn" data-au="load" data-deck="B" data-id="${t.id}">B</button>`}</td>
      ${pl?`<td class="num dim">${t.plIndex+1}</td>`:''}<td>${played[t.id]?`<span class="au-pl-tag" title="Già suonato in questa sessione">✓ ${new Date(played[t.id]).toLocaleTimeString('it-IT',{hour:'2-digit',minute:'2-digit'})}</span> `:''}${esc(t.title)}</td><td class="dim">${esc(t.artist)}</td><td class="num">${t.bpm?t.bpm.toFixed(2):'—'}</td><td class="num${keyCls(t)}"${t.key?` title="${esc(t.key)}${t.tag_key?' · nei tag: '+esc(t.tag_key):''}${(t.key_conf??1)<.25?' · tonalità incerta':''}"`:''}>${t.camelot||'—'}</td><td class="num dim">${t.lufs!=null?t.lufs.toFixed(1):'—'}</td><td class="num">${t.missing?'—':auFmt(t.seconds)}</td>
      <td>${t.missing?'':t.locked?'<span class="au-gr ok">a mano</span>':t.variable?'<span class="au-gr bad" title="Il tempo cambia lungo il brano (suonato dal vivo): controlla la griglia">variabile</span>':t.confidence>=.4?`<span class="au-gr ok"${t.residual_ms!=null?` title="colpi di cassa a ${t.residual_ms} ms dalla griglia"`:''}>ok</span>`:'<span class="au-gr bad">incerta</span>'}${t.missing||t.offline?'':` <button class="au-btn au-rean" data-au="reana" data-id="${t.id}" title="Rianalisi avanzata: BPM letto male? Rifà l’analisi di questo brano con la gamma di tempo giusta">⟳</button>`}</td>${pl?'':`<td class="dim">${esc(t.folder)}${t.offline?' · non collegata':''}</td>`}${ctl(t)}</tr>`).join('')}
    </tbody></table>${pl&&!n?'<p class="hint">Playlist vuota: torna a "Tutta la libreria" e aggiungi i brani con ＋.</p>':''}${rows.length>400?`<p class="hint">Prime 400 di ${rows.length}: cerca o scegli una cartella.</p>`:''}`;
  auPaintCursor(box,false);
}

// Manopola browse e LOAD A/B della Numark Party Mix (16/12; il resto della console lo comanda il
// bridge, audio-midi.js): il cursore scorre la lista dei brani COSI' COME E' su questa pagina (ricerca,
// cartella, playlist, ordine) e LOAD carica il brano evidenziato. Solo con la Console Audio a schermo.
// Con piu' tablet aperti carica il primo che arriva: il bridge scarta gli altri LOAD MIDI per 0,8 s.
const AU_PM_PORT=/party ?mix/i;
function auMidiBrowse(m){
  if(m.ch!==16||!AU_PM_PORT.test(m.port||''))return;
  const box=document.querySelector('.au-lib');if(!box||document.visibilityState!=='visible')return;
  const rows=auLibRows().slice(0,400).filter(t=>!t.missing&&!t.offline);if(!rows.length)return;
  let i=rows.findIndex(t=>t.id===AU.cursor);
  if(m.kind==='cc'&&m.n===0){
    const d=m.v<64?m.v:m.v-128;if(!d)return;
    i=i<0?(d>0?0:rows.length-1):Math.max(0,Math.min(rows.length-1,i+d));
    AU.cursor=rows[i].id;auPaintCursor(box,true);return}
  if(m.kind==='note'&&(m.n===2||m.n===3)&&m.v>0){
    if(i<0){showError('Party Mix: scegli prima un brano con la manopola browse.');return}
    if(auMode()==='timeline'){showError('Console Audio in TIMELINE: i deck li comanda la traccia AUDIO.');return}
    auLoad(m.n===2?'A':'B',rows[i].id,'midi')}
}
function auPaintCursor(box,scroll){
  box.querySelectorAll('.au-libtab tr.au-cur').forEach(r=>r.classList.remove('au-cur'));
  const tr=AU.cursor&&box.querySelector(`.au-libtab tr[data-id="${CSS.escape(AU.cursor)}"]`);
  if(tr){tr.classList.add('au-cur');if(scroll)tr.scrollIntoView({block:'nearest'})}
}

/* ----- tocco ----- */
let auHold=null;   // pulsante tenuto (cue, nudge, hot cue lungo)
function auDown(e,el,w){
  if(e.target.closest('input,select'))return;
  const b=e.target.closest('[data-au]');if(!b)return;e.preventDefault();
  const a=b.dataset.au,k=b.closest('[data-deck]')?.dataset.deck||b.dataset.deck;
  if(a==='rot'){const r=b.querySelector('input'),y0=e.clientY,v0=+r.value,span=+r.max-+r.min;b.classList.add('drag');
    // 160 px = corsa intera; con Shift piu' fine
    auHold={move:ev=>{const v=Math.max(+r.min,Math.min(+r.max,v0+(y0-ev.clientY)/(ev.shiftKey?640:160)*span));if(Math.abs(v-+r.value)<.004)return;
        r.value=v;r.dispatchEvent(new Event('input',{bubbles:true}))},up:()=>b.classList.remove('drag')};return}
  if(a==='play')auCmd({cmd:'deck.play',deck:k});
  else if(a==='cue'){auCmd({cmd:'deck.cue_down',deck:k});auHold={up:()=>auCmd({cmd:'deck.cue_up',deck:k})}}
  else if(a==='sync')auCmd({cmd:'deck.sync',deck:k});
  else if(a==='master')auCmd({cmd:'deck.master',deck:k});
  else if(a==='keylock')auCmd({cmd:'deck.keylock',deck:k});
  // fase fine: ogni tocco 1 ms (prima un doppio tocco azzerava: toccando in fretta si tornava a 0);
  // tenuto ripete; 0 si rimette toccando il valore
  else if(a==='trim'){const step=()=>{const d=AU.decks[k];auCmd({cmd:'deck.trim',deck:k,ms:Math.max(-50,Math.min(50,Math.round((d.trimMs||0)+ +b.dataset.v)))})};
    step();let iv=null;const t=setTimeout(()=>{iv=setInterval(step,90)},450);auHold={up:()=>{clearTimeout(t);clearInterval(iv)}}}
  else if(a==='trim0')auCmd({cmd:'deck.trim',deck:k,ms:0});
  else if(a==='nudge'){auCmd({cmd:'deck.nudge',deck:k,value:.04*+b.dataset.v});auHold={up:()=>auCmd({cmd:'deck.nudge',deck:k,value:0})}}
  else if(a==='hot'){const n=+b.dataset.n,t=setTimeout(()=>{auCmd({cmd:'deck.hotcue',deck:k,n,op:'clear'});auHold=null},600);
    auHold={up:()=>{clearTimeout(t);auCmd({cmd:'deck.hotcue',deck:k,n,op:'go'})}}}
  else if(a==='punto'){const q=b.dataset.q,t=setTimeout(()=>{auPunto(k,q,true);auHold=null},600);auHold={up:()=>{clearTimeout(t);auPunto(k,q,false)}}}
  else if(a==='wave'){const d=AU.decks[k];if(!d.track)return;
    // trascinare la forma d'onda sposta la traccia sotto la testina (a sinistra = avanti)
    const r=b.getBoundingClientRect(),x0=e.clientX,p0=d.pos;
    auCmd({cmd:'deck.scrub',deck:k,active:true,pos:p0});
    auHold={move:ev=>auCmd({cmd:'deck.scrub',deck:k,active:true,pos:p0-(ev.clientX-x0)/r.width*d.zoom}),
      up:()=>auCmd({cmd:'deck.scrub',deck:k,active:false,pos:AU.decks[k].pos})}}
  else if(a==='zoom'){const d=AU.decks[k],i=AU_ZOOMS.indexOf(d.zoom);auCmd({cmd:'deck.zoom',deck:k,value:AU_ZOOMS[Math.max(0,Math.min(AU_ZOOMS.length-1,(i<0?3:i)-(+b.dataset.v)))]})}
  else if(a==='snap')auCmd({cmd:'deck.snap',deck:k});
  else if(a==='grid'){const d=AU.decks[k];d.gridEdit=!d.gridEdit;auTaps[k]=[]}
  else if(a==='gop')auGridEdit(k,b.dataset.op,b.dataset.v!=null?+b.dataset.v:undefined);
  else if(a==='gbpm'){const d=AU.decks[k];if(!d.track)return;uiPrompt(`BPM esatto di "${d.track.title}"`,d.track.bpm?d.track.bpm.toFixed(2):'').then(v=>{const b=parseFloat(String(v||'').replace(',','.'));if(b>20&&b<400)auGridEdit(k,'bpm',b);else if(v)showError('BPM tra 20 e 400.')})}
  else if(a==='gtap'){const t=performance.now(),list=(auTaps[k]=(auTaps[k]||[]).filter(x=>t-x<3000).concat(t));
    if(list.length>=4){const iv=(list[list.length-1]-list[0])/(list.length-1)/1000,b=Math.round(60/iv*100)/100;showInfo(`TAP: ${b} BPM (${list.length} colpi)`);
      if(list.length>=6)auGridEdit(k,'bpm',b)}else showInfo(`TAP: ${list.length} colp${list.length===1?'o':'i'}… continua`)}
  else if(a==='jump')auCmd({cmd:'deck.jump',deck:k,dir:+b.dataset.v});
  else if(a==='seek'){const d=AU.decks[k],r=b.getBoundingClientRect();if(d.track)auCmd({cmd:'deck.seek',deck:k,pos:(e.clientX-r.left)/r.width*d.track.seconds})}
  else if(a==='wmode'){AU.waveMode=AU.waveMode==='rgb'?'3b':'rgb';try{localStorage.setItem('au.wave',AU.waveMode)}catch{}for(const d of Object.values(AU.decks))d.overImg=null}
  else if(a==='autogain'){auCmd({cmd:'mix.set',values:{autogain:!AU.mix.autogain}})}
  else if(a==='xfcurve'){const c=AU.mix.xf_curve??2;auCmd({cmd:'mix.set',values:{xf_curve:c===2?1:c===1?0:2}})}
  else if(a==='lineon')auCmd({cmd:'mix.set',values:{line_on:!AU.mix.line_on}});
  else if(a==='chcue'){const ch=b.dataset.ch;auCmd({cmd:'mix.set',ch,values:{cue:!AU.mix[ch].cue}})}
  else if(a==='load')auLoad(b.dataset.deck,b.dataset.id);
  else if(a==='sort'){const s=b.dataset.k;if(AU.lib.sort===s)AU.lib.dir*=-1;else{AU.lib.sort=s;AU.lib.dir=s==='bpm'||s==='confidence'?-1:1}}
  else if(a==='libreload')auLoadLibrary(true);
  else if(a==='analyze')auAnalyzeMenu();
  else if(a==='reana')auReanalyze(b.dataset.id);
  else if(a==='played')auPlayedMenu();
  else if(a==='plnew')uiChoose('Nuova playlist',[...(AU.lib.folder?[{label:`Dalla cartella "${AU.lib.folder}"`,value:'cur',on:true}]:[]),{label:'Da una cartella…',value:'dir',on:!AU.lib.folder},{label:'Vuota',value:'empty'}])
    .then(k=>k==='empty'?auNewPlaylist():k==='dir'?auPlaylistFromFolder():k==='cur'?auPlaylistFromFolder(AU.lib.folder):null).then(p=>{if(p)AU.lib.view=p.id});
  else if(a==='plmenu')auPlaylistMenu();
  else if(a==='autogo')auAutoStart();
  else if(a==='mode')auModeSet(b.dataset.k);
  else if(a==='vban'){if(AU.netOut)auCmd({cmd:'net.vban',value:!AU.netOut.on})}
  else if(a==='lightsrc'){if(AU.lightsIn)auCmd({cmd:'lights.source',value:AU.lightsIn.source==='net'?'console':'net'})}
  else if(a==='autonext')emit({type:'audio_auto',action:'next'},true);
  else if(a==='autostop')emit({type:'audio_auto',action:'stop'},true);
  else if(a==='pladd')auAddToPlaylist(b.dataset.id);
  else if(a==='plup'||a==='pldown'){const i=+b.dataset.i,j=a==='plup'?i-1:i+1;
    auSetPlaylist(AU.lib.view,x=>{if(j<0||j>=x.tracks.length)return x;[x.tracks[i],x.tracks[j]]=[x.tracks[j],x.tracks[i]];return x})}
  else if(a==='plrm'){const i=+b.dataset.i;auSetPlaylist(AU.lib.view,x=>{x.tracks.splice(i,1);return x})}
}
document.addEventListener('pointerup',()=>{const h=auHold;auHold=null;h?.up?.()});
document.addEventListener('pointermove',e=>auHold?.move?.(e));
// rotella sulla forma d'onda del deck: scorre la traccia (fermo); Ctrl+rotella: zoom
document.addEventListener('wheel',e=>{const cv=e.target.closest?.('.au-wave');if(!cv)return;
  const k=cv.closest('[data-deck]').dataset.deck,d=AU.decks[k];if(!d.track)return;e.preventDefault();
  if(e.ctrlKey){const i=AU_ZOOMS.indexOf(d.zoom);auCmd({cmd:'deck.zoom',deck:k,value:AU_ZOOMS[Math.max(0,Math.min(AU_ZOOMS.length-1,(i<0?3:i)+Math.sign(e.deltaY)))]});return}
  if(d.playing)return;
  // col motore la rotella si sente (scrub breve), poi lo scrub si chiude dove si e' arrivati
  const to=Math.max(0,Math.min(d.track.seconds,d.pos+Math.sign(e.deltaY)*d.zoom/80));
  if(!AU.live){auCmd({cmd:'deck.scrub',deck:k,active:false,pos:to});return}
  auCmd({cmd:'deck.scrub',deck:k,active:true,pos:to});clearTimeout(auWheelT);
  auWheelT=setTimeout(()=>auCmd({cmd:'deck.scrub',deck:k,active:false,pos:AU.decks[k].pos}),180)},{passive:false});
let auWheelT=null;
document.addEventListener('pointercancel',()=>{const h=auHold;auHold=null;h?.up?.()});
document.addEventListener('input',e=>{const t=e.target;if(!t.dataset)return;
  if(t.dataset.auR==='tempo')auCmd({cmd:'deck.tempo',deck:t.dataset.deck,value:+t.value});
  else if(t.dataset.auR==='mix'){const v={[t.dataset.key]:+t.value};auCmd(t.dataset.ch?{cmd:'mix.set',ch:t.dataset.ch,values:v}:{cmd:'mix.set',values:v})}
  else if(t.dataset.auS==='q')AU.lib.q=t.value;
});
document.addEventListener('change',e=>{const t=e.target;if(!t.dataset)return;
  if(t.dataset.auS==='range')auCmd({cmd:'deck.range',deck:t.dataset.deck,value:+t.value});
  else if(t.dataset.auS==='folder')AU.lib.folder=t.value;
  else if(t.dataset.auS==='view')AU.lib.view=t.value;
});
// doppio tocco su un controllo: torna al centro (tempo 0, EQ 0, crossfader al centro)
document.addEventListener('dblclick',e=>{const t=e.target.closest?.('.au-rot')?.querySelector('input')||e.target;if(!t.dataset||t.type!=='range')return;
  const home={tempo:0,gain:1,hi:0,mid:0,lo:0,filter:0,xfader:0,cue_mix:.5,master:.9,cue_level:.8,line:.8}[t.dataset.auR==='tempo'?'tempo':t.dataset.key];if(home==null)return;
  t.value=home;t.dispatchEvent(new Event('input',{bubbles:true}))});

/* ----- registrazione ----- */
const auTick=fn=>(el,w,{now})=>{auStep(now??performance.now());fn(el,w)};
registerWidget('audiodeck',{size:[6,6],label:'Deck',showsValue:false,showsAddr:false,oscAddress:false,
  inner:auDeckHtml,onPointer:auDown,tick:auTick(auPaintDeck),refreshOnResize:true,
  inspector:{html:()=>`<label>Deck<select id="auDeckSel"><option>A</option><option>B</option></select></label>`,
    bind:(w,{on,val})=>{val('#auDeckSel',w.deck||'A');on('#auDeckSel',v=>{w.deck=v},'change')}},
  help:()=>['Deck','Forma d\'onda della traccia (basse blu, medie ambra, alte bianche) con la griglia dei battiti: linee forti = inizio battuta, rosse = griglia incerta. Trascina la forma d\'onda per portare il punto preciso sotto la testina (− + per lo zoom, rotella per scorrere), poi CUE o un hot cue lo salvano: con SNAP acceso sul battito, spento esattamente lì. ⏮ ⏭ portano al punto precedente o successivo (inizio traccia, cue, hot cue). La panoramica sotto: tocca per saltare. CUE: da fermo salva il punto (sul battito), tenuto lo fa sentire; in onda torna al cue. SYNC segue il tempo e la fase del MASTER. Il fader del tempo cambia il BPM (±8/16/50%), ‹‹ ›› tenuti spingono o frenano per rimettere a tempo a orecchio. La barra della fase sotto la panoramica confronta col deck in onda: 4 battiti della battuta (rossi = battuta sfasata) e lancetta in ms (verde entro 2, + = questo deck in anticipo); sulla forma d\'onda le tacche azzurre sono i battiti dell\'altro deck. ‹ › FINE sposta la fase di 1 ms (tenuto continua, resta anche nel SYNC), toccare il valore la riporta a 0; dall\'LPD8 i pad 3 (−) e 4 (+) della riga del deck (sopra A, sotto B). Hot cue 1-4: tocca per salvare o saltare, tieni premuto per cancellare.']});
registerWidget('audiomixer',{size:[4,6],label:'Mixer',showsValue:false,showsAddr:false,oscAddress:false,
  inner:auMixerHtml,onPointer:auDown,tick:auTick(auPaintMixer),
  help:()=>['Mixer','Per canale: gain, EQ alti/medi/bassi (tutto a sinistra = taglio), filtro (sinistra passa basso, destra passa alto), 🎧 preascolto in cuffia, fader di volume. Il meter del canale misura prima del fader: si vede il livello anche del brano in preascolto; il meter M è l\'uscita master. Al centro master e mix della cuffia (cue ↔ master). Sotto il crossfader. Doppio tocco su un controllo: torna al centro.']});
registerWidget('audiolib',{size:[16,4],label:'Libreria',showsValue:false,showsAddr:false,oscAddress:false,
  inner:auLibHtml,onPointer:auDown,tick:auTick(auPaintLib),
  mounted:()=>{if(!AU.tracks.length&&!AU.libState)auLoadLibrary()},
  help:()=>['Libreria','Le tracce analizzate (BPM e griglia). Cerca, filtra per cartella, ordina toccando le colonne; A/B carica la traccia sul deck (non su un deck in onda). "Griglia incerta" = BPM o battito da controllare: il sync allinea solo il tempo. ▶ AUTO suona da solo dalla playlist scelta (o da tutta la libreria), in ordine o a caso, alternando i deck con la dissolvenza scelta: ⏭ passa al brano dopo, ■ sfuma e ferma. Con la traccia AUDIO della timeline accesa comanda la timeline e l\'autoplay aspetta.']});

TPL.consoleaudio={name:'Console Audio',desc:'Due deck con forma d\'onda, BPM, griglia e sync; mixer con EQ, filtro e crossfader; libreria musicale analizzata.',pages:()=>[P('Console Audio',[
  W('audiodeck',0,0,6,6,{label:'Deck A',deck:'A',color:SWATCH[1]}),
  W('audiomixer',6,0,4,6,{label:'Mixer',color:SWATCH[4]}),
  W('audiodeck',10,0,6,6,{label:'Deck B',deck:'B',color:SWATCH[0]}),
  W('audiolib',0,6,16,4,{label:'Libreria',color:SWATCH[3]})])]};
