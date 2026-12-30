/* ---------- Timeline da descrizione: prima la musica, poi le sezioni vere dei brani ---------- */
// 29/12/2026, fase 3 di docs/brief-gaia-show-autonomo.md (docs/mappa-brani.md). La scaletta di Ollama da' la curva
// di energia; il codice sceglie i brani; intro, break e drop veri dei brani (bridge song-map.js) diventano le sezioni,
// cosi' luci e video cambiano sulla musica. Funzioni pure: le mappe arrivano da getMappa(id).
const TM_NOMI={intro:'Intro',pieno:'Pieno',break:'Break',salita:'Salita',drop:'Drop',uscita:'Uscita'};
// energia della sezione: quella chiesta dalla scaletta, modellata dal brano (un break scende, un drop sale)
function tmEnergy(E,s){return Math.max(0,Math.min(100,Math.round(E*(.35+.65*s.energia/100)+(s.tipo==='drop'?8:0))))}
const tmModuli=t=>[1,.5,2].map(m=>t*m);

// dove il brano lascia il posto al prossimo: secondi del brano. want = quando servirebbe (salto di energia), o null.
// Un'Uscita messa a mano o imparata dal vivo (m.mix, bridge song-points.js) vale sempre
// lungo = secondi del passaggio: un'uscita calcolata si anticipa finche' ci sta
function tmUscita(m,want=null,lungo=0){
  const S=m.sezioni,min=tmIngresso(m)+Math.min(45,m.seconds*.3);
  if(m.mix&&m.mix.da.out!=='auto')return m.mix.out;
  if(want!=null){const c=S.filter(s=>s.t>=min).sort((a,b)=>Math.abs(a.t-want)-Math.abs(b.t-want))[0];if(c&&Math.abs(c.t-want)<=20)return c.t}
  const b=m.battuta||2,i0=m.inizio||0,sta=lungo?i0+Math.floor((m.seconds-lungo-i0)/b+.01)*b:Infinity;
  const u=S.find(s=>s.tipo==='uscita'&&s.t>=m.seconds*.5);
  if(u&&u.t>=min)return sta>=min?Math.min(u.t,sta):u.t;
  // senza uscita: 8 battute prima della fine, sulla battuta
  return Math.max(min,Math.min(sta,i0+(Math.floor((m.seconds-i0)/b)-8)*b));
}
// da dove parte il brano: l'Ingresso, o la sua prima battuta
const tmIngresso=m=>m.mix?m.mix.in:m.inizio||0;
// mappa di un brano ai BPM dello show: tutti i tempi in secondi di show (rate = velocita' del brano)
function tmScala(m,rate,bpm){
  const s=v=>v/rate;
  return{...m,bpm,seconds:s(m.seconds),inizio:s(m.inizio||0),battuta:s(m.battuta||240/m.bpm),sezioni:m.sezioni.map(z=>({...z,t:s(z.t),d:s(z.d)})),...(m.mix?{mix:{...m.mix,in:s(m.mix.in),out:s(m.mix.out)}}:{})};
}
// passaggio dal brano a al brano b: con lo stesso tempo si sovrappongono max battute (quante ne
// vuole lo stile, song-mix.js) o, se non ci stanno, 32, 16, 8 o 4, se no una sola
function tmPassaggio(a,b,coda,secco,max=8){
  const diff=Math.min(...tmModuli(b.bpm).map(x=>Math.abs(x-a.bpm)/a.bpm)),ok=a.sicura&&b.sicura&&diff<=.004,bar=240/a.bpm||2;
  if(secco)return{fade:Math.min(1,bar),mix:false};
  for(const n of ok?[max,...[32,16,8,4].filter(x=>x<max)]:[])if(n*bar<=coda+.01&&n*bar<=128)return{fade:n*bar,mix:true};
  return{fade:Math.max(.5,Math.min(ok?2*bar:bar,coda)),mix:false};
}
// Dove si scambiano i bassi (30/12/2026, da 39 passaggi suonati dal vivo, docs/mappa-brani.md): su un multiplo di 8
// battute contate dall'inizio del brano che ENTRA. Fra 24, 32 e 40 si preferisce dove i bassi di chi esce finiscono o
// quelli di chi entra arrivano; se no 24 o 32, la piu' vicina a come si mixa; se non ci stanno, il multiplo di 8 che ci sta.
// a = {m, t}: brano che esce e i suoi secondi quando si apre l'altro; b uguale per chi entra (mappe ai BPM dello show);
// T = secondi del passaggio, di = secondi a cui li scambia lo stile. -> {t: secondi nel passaggio, n: battuta, evento} o null
function tmScambio(a,b,T,bar,di){
  const c=[];for(let n=8;n<=64;n+=8){const t=n*b.m.battuta-(b.t-(b.m.inizio||0));if(t>=2*bar-.01&&t<=T-bar+.01)c.push({n,t})}
  if(!c.length)return null;
  // quattro battute prima e dopo; i valori sono in radice, al quadrato si separano meglio
  const salto=(x,t)=>{const l=x.m.bassi||[],q=Math.round((x.t+t-(x.m.inizio||0))/x.m.battuta),k=(i,j)=>{const v=l.slice(Math.max(0,i),Math.max(0,j));return v.length?v.reduce((s,y)=>s+y*y,0)/v.length:0};return[k(q-4,q),k(q,q+4)]};
  const evento=x=>{const[a0,a1]=salto(a,x.t),[b0,b1]=salto(b,x.t);return a0>.6&&a1<a0*.6?'esce':b1>.6&&b0<b1*.6?'entra':''};
  const vicino=l=>l.slice().sort((x,y)=>Math.abs(x.t-di)-Math.abs(y.t-di)||x.n-y.n)[0];
  const su=c.filter(x=>x.n>=24&&x.n<=40).map(x=>({...x,evento:evento(x)})),e=su.filter(x=>x.evento),f=su.filter(x=>x.n<40);
  return{evento:'',...vicino(e.length?e:f.length?f:c)};
}
// secondi a cui uno stile scambia i bassi: quando chi entra passa la meta'
function tmBassiStile(s,T){const l=s.in.lo,i=l.findIndex(v=>v>-.5);return i<0?T/2:i/(l.length-1)*T}
// lo stile con i bassi scambiati a t secondi su T: mezza battuta di corsa, si arriva giusti sul battere
function tmStileBassi(s,t,T,bar){
  const n=Math.max(16,Math.round(T/bar*4)),c=(a,b)=>Array.from({length:n+1},(_,i)=>{const x=Math.max(0,Math.min(1,(i/n*T-t+bar/2)/(bar/2)));return Math.round((a+(b-a)*x)*1000)/1000||0});
  return{...s,in:{...s.in,lo:c(-1,0)},out:{...s.out,lo:c(0,-1)}};
}
// Tutto ai BPM dello show (bpm; senza, quelli del primo brano): si scelgono solo brani che ci arrivano entro il 25%.
// stile = come si mixa, da /api/brani/stile {stile, brani:{id: stile}}; torna anche {bpm, mix} per layout.audioTimeline
async function planMusic(outline,tracks,getMappa,{bpm=0,prompt='',duration=0,rnd=0,seed=1,stile=null}={}){
  const secs=(outline?.sections||[]).filter(s=>+s.seconds>0),warnings=[],D=+duration||secs.reduce((a,s)=>a+ +s.seconds,0),sum=secs.reduce((a,s)=>a+ +s.seconds,0)||1;
  const tutti=tlMusicPool(tracks,prompt,warnings),vuoto={cues:[],picks:[],outline:null,warnings};
  if(!tutti.length||!secs.length)return vuoto;
  const B=+bpm>0?+bpm:tlBpmShow(tutti,+(secs[0].energy??50)),pool=tlAlTempo(tutti,B,warnings);if(!pool.length)return vuoto;
  let r=seed>>>0||1;const rand=()=>(r=(Math.imul(r,1664525)+1013904223)>>>0)/4294967296;
  const bounds=[];{let t=0;for(const s of secs){bounds.push({t,s});t+=+s.seconds*D/sum}}
  const at=t=>{let b=bounds[0];for(const x of bounds)if(x.t<=t+.01)b=x;return b.s},en=t=>+(at(t).energy??50);
  const picks=[],cues=[],used=new Set();let X=0,prev=null,coda=0,secco=false,senza=0;
  while(X<D-20&&picks.length<60){
    let e=0,n=0;for(let u=X;u<Math.min(D,X+60);u+=5){e+=en(u);n++}const E=e/Math.max(1,n);
    // i migliori per energia, BPM e tonalita'; tra quelli il primo con una mappa buona
    const ranked=pool.filter(x=>!used.has(x.id)).map(x=>[tlTrackScore(x,{E,B,prev:prev?.t,used}),x]).sort((a,b)=>a[0]-b[0]).slice(0,rnd?6:4);
    if(!ranked.length)break;
    if(rnd){const k=Math.floor(rand()*Math.min(4,ranked.length));ranked.unshift(ranked.splice(k,1)[0])}
    let t=null,m=null;for(const[,x]of ranked){const y=await getMappa(x.id);if(y?.sezioni?.length&&(y.sicura||!m)){t=x;m=y;if(y.sicura)break}}
    if(!t){senza+=ranked.length;ranked.forEach(([,x])=>used.add(x.id));continue}
    used.add(t.id);const grezza=m,st=stile?.brani?.[t.id];m=tmScala(m,t.rate,B);
    // l'Ingresso del brano nuovo cade sul confine X del brano prima. start = dove sarebbe il secondo 0 del brano
    const p=prev?tmPassaggio(prev.m,m,coda,secco,(st||stile?.stile)?.battute):{fade:0,mix:false},da=+tmIngresso(grezza).toFixed(3),start=X-da/t.rate;
    const k={time:+X.toFixed(3),da,zero:start,punti:m.mix?.da||null,id:t.id,title:t.title,artist:t.artist,bpm:t.bpm,rate:t.rate,camelot:t.camelot,energy:tlTrackEnergy(t),match:prev?tlCamelotOk(t.camelot,prev.t.camelot):null,mix:p.mix,fade:+p.fade.toFixed(3),sicura:!!m.sicura};
    picks.push(k);cues.push({time:k.time,label:at(X).name||`Musica ${cues.length+1}`,fade:k.fade,...(da>0?{in:da}:{}),...(st?{mix:st}:{}),src:{kind:'track',id:t.id}});
    // un salto forte di energia nella scaletta (40 o piu') cambia brano al confine piu' vicino
    const jump=bounds.find(b=>b.t>=X+45&&b.t<start+m.seconds-15&&b.t<=D-45&&Math.abs(+b.s.energy-E)>=40);
    const out=tmUscita(m,jump?jump.t-start:null,m.sicura?(stile?.stile?.battute||0)*240/B:0);
    prev={t,m,start};X=start+out;coda=m.seconds-out;secco=!!jump&&Math.abs(X-jump.t)<=20&&+jump.s.energy>E;k.out=X;
  }
  if(!picks.length){warnings.push(senza?'musica: i brani adatti non hanno una mappa, rifai "Analizza…" nella Console Audio.':'musica: nessun brano adatto.');return vuoto}
  // il passaggio finisce prima che entri il brano dopo
  picks.forEach((p,i)=>{const g=(picks[i+1]?.time??Infinity)-p.time;while(p.fade>g&&p.fade>1)p.fade/=2;cues[i].fade=p.fade=+p.fade.toFixed(3)});
  // bassi sulle battute del brano che entra. "Decido io" nella pagina Come mixi vale cosi' com'e'
  if(stile?.stile&&stile.da!=='mano')for(let i=1;i<picks.length;i++){
    const p=picks[i],o=picks[i-1],bar=240/B,s=cues[i].mix||stile.stile;if(!p.mix||p.fade<4*bar-.01)continue;
    const a=tmScala(await getMappa(o.id),o.rate,B),b=tmScala(await getMappa(p.id),p.rate,B),k=tmScambio({m:a,t:p.time-o.zero},{m:b,t:p.da/p.rate},p.fade,bar,tmBassiStile(s,p.fade));
    if(k){cues[i].mix=tmStileBassi(s,k.t,p.fade,bar);p.bassi={battuta:k.n,evento:k.evento,t:+k.t.toFixed(3)}}
  }
  // fine dello show: sul confine di battuta piu' vicino, con la sfumatura; se la musica finisce prima resta silenzio
  const ult=prev.start+prev.m.seconds;
  if(ult>D+.5)cues.push({time:+Math.max(0,D-4).toFixed(3),label:'Fine musica',fade:4,src:{kind:'stop',id:''}});
  else if(ult<D-2)warnings.push(`musica: l'ultimo brano finisce ${Math.round(D-ult)} s prima della fine.`);
  tlVeloci(picks,B,warnings);
  const inc=picks.filter(p=>!p.sicura);if(inc.length)warnings.push(`musica: battiti poco sicuri in ${inc.map(p=>`"${p.title}"`).join(', ')}: controlla i cambi nella Mappa dei brani.`);
  const sez=await tmSezioni(picks,getMappa,D,at);
  return{cues,picks,warnings,bpm:B,mix:stile?.stile||null,outline:{...outline,bpm:B,esatta:true,sections:sez}};
}
// sezioni dei brani -> sezioni dello show, senza buchi: corte unite, lunghe divise a 32 battute
async function tmSezioni(picks,getMappa,D,at,{min=12,max=100,tetto=60}={}){
  let l=[];
  for(let i=0;i<picks.length;i++){
    const p=picks[i],y=await getMappa(p.id),m=p.rate?tmScala(y,p.rate,y.bpm*p.rate):y,da=i?picks[i-1].out:0,a=i+1<picks.length?Math.min(D,p.out):D;
    for(const s of m.sezioni){
      const t=Math.max(da,p.zero+s.t),f=Math.min(a,p.zero+s.t+s.d);if(f-t<.05)continue;
      // tratti lunghi uguali: un cambio ogni 32 battute (il pubblico lo sente li')
      const b32=32*(m.battuta||2),pezzi=f-t>Math.max(max,b32*1.5)?Math.max(1,Math.round((f-t)/b32)):1;
      for(let k=0;k<pezzi;k++){const x=t+k*b32,y=k+1<pezzi?t+(k+1)*b32:f;l.push({t:x,f:y,tipo:k&&s.tipo==='drop'?'pieno':s.tipo,energia:s.energia,brano:p.id,titolo:p.title})}
    }
    // brano finito prima: la sua ultima sezione arriva fin li'
    if(l.length&&l[l.length-1].f<a-.05)l[l.length-1].f=a;
  }
  const unisci=(i,j)=>{const a=l[i],b=l[j],A=a.f-a.t,Bb=b.f-b.t,g=b.tipo==='drop'&&a.tipo!=='drop'?b:a.tipo==='drop'&&b.tipo!=='drop'?a:A>=Bb?a:b;l.splice(i,2,{...g,t:a.t,f:b.f,energia:Math.round((a.energia*A+b.energia*Bb)/(A+Bb))})};
  // corte: con la vicina che le somiglia di piu', ma un drop non anticipa mai (il suo inizio resta il suo)
  for(;;){
    const i=l.reduce((b,s,k)=>s.f-s.t<min&&(b<0||s.f-s.t<l[b].f-l[b].t)?k:b,-1);if(i<0||l.length<2)break;
    const su=i>0?Math.abs(l[i-1].energia-l[i].energia)+(l[i].tipo==='drop'?200:0):Infinity,giu=i+1<l.length?Math.abs(l[i+1].energia-l[i].energia)+(l[i+1].tipo==='drop'&&l[i].tipo!=='drop'?200:0):Infinity;
    su<=giu?unisci(i-1,i):unisci(i,i+1);
  }
  while(l.length>tetto){let b=0,v=Infinity;for(let i=0;i+1<l.length;i++){const d=Math.abs(l[i].energia-l[i+1].energia)+(l[i+1].tipo==='drop'?100:0)+(l[i+1].f-l[i].t)/10;if(d<v){v=d;b=i}}unisci(b,b+1)}
  return l.map(s=>{const o=at((s.t+s.f)/2);
    return{name:`${String(o.name||'').slice(0,28)} · ${TM_NOMI[s.tipo]}`.replace(/^ · /,''),seconds:+(s.f-s.t).toFixed(3),energy:tmEnergy(+(o.energy??50),s),mood:o.mood||'',colors:o.colors||'',tipo:s.tipo,brano:s.brano,titolo:s.titolo}});
}
if(typeof module==='object'&&module.exports){const T=require('./65-timeline-ai');globalThis.tlMusicPool??=T.tlMusicPool;globalThis.tlTrackScore??=T.tlTrackScore;globalThis.tlTrackEnergy??=T.tlTrackEnergy;globalThis.tlCamelotOk??=T.tlCamelotOk;globalThis.tlAlTempo??=T.tlAlTempo;globalThis.tlBpmShow??=T.tlBpmShow;globalThis.tlVeloci??=T.tlVeloci;module.exports={planMusic,tmScala,tmSezioni,tmUscita,tmIngresso,tmPassaggio,tmEnergy,tmScambio,tmStileBassi}}
