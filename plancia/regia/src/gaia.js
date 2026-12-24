// Regia web: lo strato Gaia (cartella video, NDI, motore video, orologio dello show, Tessuto,
// generatori-pagina). regia/build.js mette ogni sezione al posto del suo /*@gaia nome*/ in
// src/regia.html, nello stesso <script>: le sezioni vedono tutto quello della pagina e viceversa.
//@@ tessuto
/* ---------- TESSUTO (22/12, generatore del motore: video-engine/src/tessuto.rs) ----------
   La materia che cresce di Tessuto v8 la simula il motore sulla GPU: qui i parametri (stessi nomi e
   limiti della Regia nativa, regia-native/src/mixer.rs TES), mandati al motore con ch.set "tes".
   Senza motore l'anteprima del canale e' solo un'idea del tessuto, disegnata qui. */
const TES=[['Movimento',[['speed','Velocità',0,3,1],['zoom','Zoom',-1,1,.35],['rot','Rotazione',0,1,.3],['drift','Deriva del centro',0,1,.5],['flow','Flusso',0,1,.12]]],
  ['Struttura',[['min','Dettaglio minimo',0,5,0],['max','Dettaglio massimo',2,7,4],['bal','Celle piccole / masse grandi',0,1,.5],['zone','Separazione tra zone',0,1,1],['grain','Grana',0,1,.5]]],
  ['Luce',[['relief','Contrasto rilievo',0,1,.5],['height','Altezza rilievo',0,1.5,.45],['mass','Ombre grandi',0,1,.5],['angle','Direzione della luce',0,360,180],['lum','Luminosità',0,1,.55],['vig','Caduta della luce',0,1,.5]]],
  ['Colore',[['inten','Intensità colore',0,1,.4],['tri','Mix dei tre colori',0,1,0]]],
  ['Particelle',[['parts','Quantità particelle',0,1,.55],['psize','Dimensione particelle',0,1,.15],['dep','Deposito nei solchi',0,1,.25],['pag','Agitazione particelle',0,1,.35]]],
  ['Texture',[['txa','Rilievo texture',0,1,.5],['txd','Chiaroscuro texture',0,1,.35],['tsc','Finezza texture',.4,5,1.6],['tso','Texture solo sulle zone lisce',0,1,.5],['tfl','Texture segue la materia',0,1,1]]],
  ['Granuli',[['gran','Granulosità',0,1,0],['gsize','Dimensione granuli',0,1,.25]]],
  ['Audio',[['abass','Bassi: quantità',0,1,0],['amid','Medi: quantità',0,1,0],['ahigh','Alti: quantità',0,1,0],['akick','Kick: quantità',0,1,0]]]];
// bersagli dell'audio (dbass...), nell'ordine del motore; valori iniziali della pagina
const TES_TGT=['Nessuno','Spinta','Altezza rilievo','Contrasto rilievo','Granuli','Particelle','Texture','Rotazione','Luminosità','Mix colori'];
const TES_AUD=[['dbass','Bassi',1],['dmid','Medi',2],['dhigh','Alti',4],['dkick','Kick',1]];
const TES_TEX=['Nessuna','Pietra','Carta','Tela','Crepe','Pori','Fibre','Metallo spazzolato'];
const TES_PRE=[['Base',{}],['Cellule',{min:2.2,max:4.6,bal:.45,zoom:.2,flow:.2,relief:.6,tex:2}],['Pelle',{min:0,max:6.5,bal:.75,zoom:.12,speed:.5,relief:.38,flow:.5,tex:5,tsc:2}],
  ['Lava',{min:1.4,max:6,bal:.6,zoom:.6,flow:.9,relief:.62,speed:.8,height:1,tex:4,txd:.6}],['Polvere',{min:0,max:3.6,bal:.25,zoom:.5,relief:.55,flow:.4,tex:1,tsc:3,parts:1,psize:.2,pag:.7,gran:.8,gsize:.15}],['Risucchio',{zoom:-.6,rot:.8,flow:.3}]];
function defTes(){const o={res:0,tex:1};for(const[k,,d]of TES_AUD)o[k]=d;for(const[,l]of TES)for(const[k,,,,d]of l)o[k]=d;return o}
// un preset: tutto ai valori iniziali, poi quelli del preset; qualita' e audio restano come sono
function tesPreset(i,k){const c=S.ch[i],old=c.tes||defTes();c.tes={...defTes(),gran:.4,...TES_PRE[k][1]};for(const q of['res','abass','amid','ahigh','akick',...TES_AUD.map(x=>x[0])])if(old[q]!=null)c.tes[q]=old[q];dirty();buildInsp()}
function tesPanel(i){const p=`ch.${i}.tes`,eng=!!(S.eng.on&&ENG.st);
  return `<div class="sect">CH${i+1} · Tessuto <span class="hint">${eng?'lo simula il motore sulla GPU; colori dalla tinta del canale (Mix dei tre colori: tinta, +120°, +240°)':'lo simula il motore: accendi "Uscite dal motore" per vederlo vero, qui c\'è solo un\'idea'}</span></div>
  <div class="row" style="flex-wrap:wrap;gap:4px;margin-bottom:6px">${TES_PRE.map(([n],k)=>`<button class="btn sm" data-act="tespre" data-ch="${i}" data-k="${k}">${n}</button>`).join('')}</div>
  <div class="tfields" style="margin-bottom:6px"><label>Texture della materia<select data-path="${p}.tex" data-num>${TES_TEX.map((n,k)=>`<option value="${k}">${n}</option>`).join('')}</select></label>
  <label>Qualità<select data-path="${p}.res" data-num><option value="0">540 righe (leggera)</option><option value="1">720 righe</option></select></label></div>
  <div class="tfields" style="margin-bottom:6px">${TES_AUD.map(([k,n])=>`<label>Audio ${n.toLowerCase()}: agisce su<select data-path="${p}.${k}" data-num>${TES_TGT.map((x,j)=>`<option value="${j}">${x}</option>`).join('')}</select></label>`).join('')}</div>
  ${TES.map(([g,l])=>`<div class="hint" style="margin:6px 0 2px">${g}</div><div class="pgrid">${l.map(([k,n,mn,mx,d])=>`<label class="prow"><span>${n}</span><input type="range" min="${mn}" max="${mx}" step="${k==='angle'?1:(mx-mn)/200}" data-path="${p}.${k}" data-def="${d}"><output data-out="${p}.${k}" data-fmt="${k==='angle'?'deg':'f2'}"></output></label>`).join('')}</div>`).join('')}`}


//@@ pagegen
/* ---------- generatori-pagina (23/12): Tessuto v5, Corde cinetiche, Creste V13 ----------
   Le pagine dell'utente, intatte, in gen/: la Regia le apre fuori vista (1280x720, sempre la stessa misura
   cosi' la simulazione non riparte) e ne copia la tela nel canale a ogni frame. I controlli sono quelli della
   pagina: "Controlli" la mostra in primo piano, scalata. Vanno anche senza bridge e senza motore (sito web);
   col motore il frame va al motore come Testo e Spectra (canvas:). Tessuto col motore lo disegna il motore. */
const PAGEGEN={tessuto:'gen/tessuto.html',corde:'gen/corde.html',creste:'gen/creste.html',lava:'gen/lava.html',cellule:'gen/cellule.html',linee:'gen/linee.html',rilievo:'gen/rilievo.html',testi:'gen/testi.html',veli:'gen/veli.html'};
/* Un generatore di pagina si aggiunge qui e basta: etichetta in GENS, voce in
   PAGEGEN, riga in GEN, e il file in private/gen/ piu' la chiave in $GEN di
   tools/regia-assembla.php. Tutto il resto del programma chiede a PAGEGEN,
   non ha piu' elenchi di nomi scritti a mano. */
const pgIspeziona = s => s==='text' || s==='spectra' || !!PAGEGEN[s];   // ha un suo pannello
const pgTela      = s => s==='text' || s==='spectra' || (!!PAGEGEN[s] && s!=='tessuto'); // disegna in una tela propria
                                      // (Tessuto no: col motore acceso lo disegna il motore)
const PG_W=1280,PG_H=720;
function pgHost(){let h=document.getElementById('pgHost');if(!h){h=document.createElement('div');h.id='pgHost';document.body.appendChild(h)}return h}
function pgEnsure(i,key){const r=RT[i];if(r.pg&&r.pgKey===key)return r.pg;pgDrop(i);
  const w=document.createElement('div');w.className='pgw';w.dataset.ch=i;
  w.innerHTML=`<div class="pgbar"><b>CH${i+1} · ${esc(GENS[key]||key)}</b><span>i controlli sono quelli della pagina · Esc chiude</span><button class="btn" data-act="pgclose" data-ch="${i}">Chiudi</button></div>`;
  const f=document.createElement('iframe');f.src=PAGEGEN[key];f.width=PG_W;f.height=PG_H;f.setAttribute('allow','microphone; autoplay; fullscreen');f.title=GENS[key]||key;
  w.appendChild(f);pgHost().appendChild(w);r.pg={w,f,cv:null,at:0};r.pgKey=key;return r.pg}
function pgDrop(i){const r=RT[i];if(!r||!r.pg)return;r.pg.w.remove();r.pg=null;r.pgKey=null}
// la tela della pagina: la piu' grande (le pagine hanno anche tele piccole per i livelli audio)
function pgCanvas(pg){if(pg.cv&&pg.cv.isConnected&&performance.now()-pg.at<3000)return pg.cv;pg.at=performance.now();
  try{const d=pg.f.contentDocument;if(!d)return null;let best=null,a=0;for(const c of d.querySelectorAll('canvas')){const k=c.width*c.height;if(k>a){a=k;best=c}}pg.cv=best}catch(e){pg.cv=null}return pg.cv}
function pgOpen(i){const r=RT[i];if(!r.pg)return;document.querySelectorAll('.pgw.open').forEach(x=>x.classList.remove('open'));r.pg.w.classList.add('open');pgFit();try{r.pg.f.focus()}catch(e){}}
function pgClose(){document.querySelectorAll('.pgw.open').forEach(x=>x.classList.remove('open'))}
function pgFit(){const w=document.querySelector('.pgw.open');if(!w)return;const k=Math.min(innerWidth*.94/PG_W,(innerHeight*.9-40)/PG_H,1.5);w.style.setProperty('--k',k.toFixed(3))}
addEventListener('resize',pgFit);addEventListener('keydown',e=>{if(e.key==='Escape'&&document.querySelector('.pgw.open'))pgClose()});
function pageGen(key){return function(g,W,H,t,c,r){const i=RT.indexOf(r),pg=pgEnsure(i,key),cv=pgCanvas(pg);
  g.fillStyle='#000';g.fillRect(0,0,W,H);
  if(!cv||!cv.width){g.fillStyle='rgba(207,214,224,.7)';g.font=`600 ${H*.05}px sans-serif`;g.textAlign='center';g.textBaseline='middle';g.fillText(`${GENS[key]} · carico la pagina…`,W/2,H/2);return}
  const fw=cv.width,fh=cv.height,f=c.fit||'cover';let dw=W,dh=H;
  if(f!=='stretch'){const k=f==='contain'?Math.min(W/fw,H/fh):Math.max(W/fw,H/fh);dw=fw*k;dh=fh*k}
  try{g.drawImage(cv,(W-dw)/2,(H-dh)/2,dw,dh)}catch(e){}}}
function pgPanel(i){const k=S.ch[i].src;return `<div class="sect">CH${i+1} · ${esc(GENS[k])} <span class="hint">la pagina gira qui nel browser, senza motore; i suoi controlli (preset, cursori, microfono) sono nella pagina</span><button class="btn sm" data-act="pgopen" data-ch="${i}">Controlli</button></div>`}

//@@ gen
  corde:pageGen('corde'),creste:pageGen('creste'),lava:pageGen('lava'),
  cellule:pageGen('cellule'),linee:pageGen('linee'),rilievo:pageGen('rilievo'),
  testi:pageGen('testi'),veli:pageGen('veli'),_tesPage:pageGen('tessuto'),
  // Tessuto: la simulazione vera e' nel motore; qui rilievo finto (onde a piu' scale con luce radente)
  tessuto(g,W,H,t,c,r){if(!(S.eng.on&&ENG.st))return GEN._tesPage(g,W,H,t,c,r);const s=r.scr,o={...defTes(),...(c.tes||{})},w=112,h=63;if(!s.tc){s.tc=mk(w,h);s.tx=s.tc.getContext('2d');s.ti=s.tx.createImageData(w,h);s.f=new Float32Array(w*h)}
    const f=s.f,d=s.ti.data,sp=t*(.2+.5*o.speed),sc=.05+.03*(7-o.max)+.02*o.min,la=o.angle*Math.PI/180,lx=Math.cos(la),ly=Math.sin(la);
    for(let y=0;y<h;y++)for(let x=0;x<w;x++){const u=x*sc,v=y*sc;f[y*w+x]=Math.sin(u+sp)*Math.cos(v-sp*.7)+.5*Math.sin(u*2.1-v*1.7+sp*1.3)+.25*Math.sin(u*4.3+v*3.9-sp)*o.grain*2}
    const [R,G,B]=hslRgb(c.hue,.35+.6*o.inten,.5);let i=0;
    for(let y=0;y<h;y++)for(let x=0;x<w;x++){const a=f[y*w+Math.min(w-1,x+1)]-f[y*w+Math.max(0,x-1)],b=f[Math.min(h-1,y+1)*w+x]-f[Math.max(0,y-1)*w+x];
      const sh=Math.max(0,Math.min(1,.5+(a*lx+b*ly)*(1+2*o.relief)*o.height*2)),vg=1-o.vig*.6*Math.hypot(x/w-.5,y/h-.5)*2,L=sh*vg*(.5+o.lum);
      d[i++]=255*Math.min(1,R*L*1.6);d[i++]=255*Math.min(1,G*L*1.6);d[i++]=255*Math.min(1,B*L*1.6);d[i++]=255}
    s.tx.putImageData(s.ti,0,0);g.imageSmoothingEnabled=true;g.drawImage(s.tc,0,0,W,H);
    if(!(S.eng.on&&ENG.st)){g.fillStyle='rgba(0,0,0,.55)';g.fillRect(0,H-H*.11,W,H*.11);g.fillStyle='#cfd6e0';g.font=`600 ${H*.05}px sans-serif`;g.textAlign='center';g.textBaseline='middle';g.fillText('TESSUTO · anteprima: quello vero lo disegna il motore',W/2,H-H*.055)}},

//@@ gaia
/* ---------- Gaia: cartella video, NDI, orologio dello show (docs/regia.md) ---------- */
// bridge della Plancia: si chiede a lui (/api/video/library), non si deduce dall'indirizzo: sul sito web
// (es. /avtools/regia/private/regia.html) la pagina e' servita in http(s) ma il bridge non c'e'.
// ?standalone forza la modalita' senza bridge.
let onBridge=false;
const bridgeProbe=/^https?:$/.test(location.protocol)&&!/[?&]standalone\b/.test(location.search)
  ?fetch('/api/video/library',{cache:'no-store'}).then(r=>r.ok&&/json/.test(r.headers.get('content-type')||'')?r.json():null).then(j=>{onBridge=!!(j&&j.ok&&Array.isArray(j.files))}).catch(()=>{}):Promise.resolve();
function fmtSize(b){return b>=1e9?(b/1e9).toFixed(1)+' GB':b>=1e6?Math.round(b/1e6)+' MB':Math.round(b/1e3)+' kB'}
/* cartella video sul server della Plancia (bridge: /api/video/library, file in /media/video/...) */
const LIB={files:[],dir:'',roots:[],ok:false,err:'',at:0,loading:null,bad:new Set()};
function libLoad(force){if(!onBridge)return Promise.resolve(LIB.files);if(LIB.loading)return LIB.loading;
  if(!force&&LIB.at&&performance.now()-LIB.at<15000)return Promise.resolve(LIB.files);
  LIB.loading=fetch('/api/video/library',{cache:'no-store'}).then(r=>r.json()).then(j=>{if(!j.ok)throw new Error(j.error||'errore');
      const was=LIB.files.map(f=>f.rel+f.mtime).join('|');LIB.files=j.files||[];LIB.dir=j.dir||'';LIB.roots=j.roots||[];LIB.ok=true;LIB.err='';LIB.at=performance.now();
      if(was!==LIB.files.map(f=>f.rel+f.mtime).join('|')){LIB.bad.clear();if(typeof buildShowEdit==='function')buildShowEdit()}return LIB.files})
    .catch(e=>{LIB.ok=false;LIB.err=e.message||String(e);return LIB.files}).finally(()=>{LIB.loading=null});return LIB.loading}
const libURL=rel=>'/media/video/'+rel.split('/').map(encodeURIComponent).join('/');
const libFind=n=>LIB.files.find(f=>f.rel===n)||LIB.files.find(f=>f.name===n);
/* carica un file della cartella nel canale i (una volta sola), col nome che usano cue e clip */
function libAdd(i,f,name=f.rel){const r=RT[i],have=r.bin.findIndex(b=>b.name===name);if(have>=0)return Promise.resolve(have);
  r.libP=r.libP||{};if(r.libP[name])return r.libP[name];
  const url=libURL(f.rel);
  const p=(f.type==='image'?new Promise((res,rej)=>{const el=new Image();el.onload=()=>res(el);el.onerror=()=>rej(new Error('immagine non leggibile'));el.src=url})
      .then(el=>{r.bin.push({name,url,type:'image',el,info:'immagine · cartella video'});return r.bin.length-1})
    :probeSrc(url,false).then(v=>{if(!v)throw new Error('il browser non decodifica questo file: convertilo in H.264 (mp4)');
      return pushVideo(i,name,v,`cartella · ${v.el.videoWidth}×${v.el.videoHeight} · ${fmtT(v.el.duration)}`)}))
    .then(k=>{if(S.sel===i)buildInsp();return k});
  r.libP[name]=p;p.catch(e=>{LIB.bad.add(name);toast(`${f.rel}: ${e.message||e}`)}).finally(()=>{delete r.libP[name]});return p}
function libWant(i,n){const f=libFind(n);if(!f||LIB.bad.has(n)||!RT[i])return false;libAdd(i,f,n).catch(()=>{});return true}
/* cue e clip che puntano a file non caricati: li prende dalla cartella video se ci sono (nome o percorso uguale) */
function libRelinkAll(){let n=0;
  for(const q of S.show.cues)if(cueMissing(q)&&libWant(q.ch>=0&&q.ch<RT.length?q.ch:0,q.src.slice(2)))n++;
  for(const tr of S.tl.tracks)if(tr.type==='clip'&&RT[tr.ch])for(const it of tr.items)if(it.src.startsWith('m:')&&!RT[tr.ch].bin.some(b=>b.name===it.src.slice(2))&&libWant(tr.ch,it.src.slice(2)))n++;
  return n}
function modal(title,html,wide){let m=$('#rgModal');if(!m){m=document.createElement('div');m.id='rgModal';document.body.appendChild(m);m.addEventListener('click',e=>{if(e.target===m)m.hidden=true})}
  m.innerHTML=`<div class="rgm${wide?' wide':''}" role="dialog" aria-label="${esc(title)}"><div class="rgmh"><b>${esc(title)}</b><button class="btn sm" data-act="mclose">Chiudi</button></div><div class="rgmb">${html}</div></div>`;m.hidden=false;return m}
const modalOpen=id=>{const m=$('#rgModal');return m&&!m.hidden&&m.dataset.k===id};
function openLib(){if(!onBridge){toast('La cartella video c’è solo aprendo Regia dalla Plancia: http://<OPS>:8080/regia/');return}
  const m=modal('Cartella video','<div class="rgbar"><input id="libQ" placeholder="Cerca per nome o cartella" aria-label="Cerca nella cartella video"><button class="btn sm" data-act="libref">Aggiorna</button></div><div id="libList" class="hint">Leggo la cartella…</div>',true);
  m.dataset.k='lib';$('#libQ').addEventListener('input',libRender);libLoad(true).then(libRender);setTimeout(()=>$('#libQ')&&$('#libQ').focus(),0)}
function libRender(){const el=$('#libList');if(!el)return;const q=($('#libQ')||{}).value?.trim().toLowerCase()||'';
  if(!LIB.ok){el.innerHTML=`<p class="hint">Cartella video non leggibile: ${esc(LIB.err||'bridge non raggiungibile')}</p>`;return}
  const fs=LIB.files.filter(f=>!q||f.rel.toLowerCase().includes(q));
  if(!LIB.files.length){el.innerHTML=`<p class="hint">Cartella vuota. Copia video (H.264 mp4 o webm) e immagini in<br><b>${esc(LIB.dir)}</b><br>anche in sottocartelle, poi Aggiorna.</p>`;return}
  const ch=S.sel+1;let html=`<p class="hint">${esc(LIB.dir)} · ${LIB.files.length} file · canale selezionato CH${ch}</p>`+libRootsHtml(),dir=null;
  for(const f of fs.slice(0,600)){if(f.folder!==dir){dir=f.folder;const n=fs.filter(x=>x.folder===dir).length;
      html+=`<div class="lbf">${esc(dir||'(cartella principale)')} <button class="btn sm" data-act="libdir" data-dir="${esc(dir)}" title="Carica tutte le ${n} clip di questa cartella nel canale ${ch}">+ tutte in CH${ch} (${n})</button></div>`}
    const r=esc(f.rel);html+=`<div class="lbr"><span class="lbn" title="${r}">${esc(f.name)}<small>${f.type==='image'?'immagine':'video'} · ${fmtSize(f.size)}</small></span>
      <button class="btn sm" data-act="libch" data-rel="${r}" title="Carica nel canale ${ch} e mettilo in uso">CH${ch}</button><button class="btn sm" data-act="libcue" data-rel="${r}" title="Nuovo cue in scaletta">+ Cue</button><button class="btn sm" data-act="libtl" data-rel="${r}" title="Clip sulla traccia CH${ch} al cursore">+ Timeline</button></div>`}
  if(!fs.length)html+='<p class="hint">Nessun file corrisponde.</p>';el.innerHTML=html}
/* cartelle in piu' (dischi esterni, 3/12): come le cartelle musica della Console Audio; i file hanno
   il percorso completo e il motore li apre cosi' */
function libRootsHtml(){const rs=LIB.roots||[];
  return `<div class="lbf">Cartelle in più (dischi esterni)</div>${rs.map(r=>`<div class="lbr"><span class="lbn">${esc(r.name)}<small>${esc(r.path)} · ${r.online?`${r.count} file`:'<b style="color:var(--warn,#ffb23e)">disco staccato</b>'}</small></span><button class="btn sm" data-act="librootdel" data-path="${esc(r.path)}">Togli</button></div>`).join('')}
  <div class="rgbar"><input id="libRootP" placeholder="Percorso, es. E:\\Video show" aria-label="Percorso della cartella"><input id="libRootN" placeholder="Nome (facoltativo)" aria-label="Nome della cartella" style="max-width:160px"><button class="btn sm" data-act="librootadd">Aggiungi cartella</button><button class="btn sm" data-act="libbrowse" data-path="">Sfoglia dischi…</button></div>`}
/* sfoglia dischi e cartelle della macchina della Plancia per aggiungere una cartella alla libreria */
function libBrowse(p){fetch('/api/fs/browse?path='+encodeURIComponent(p||''),{cache:'no-store'}).then(r=>r.json()).then(j=>{
  const m=modal('Sfoglia dischi',`<div class="rgbar"><button class="btn sm" data-act="libbrowse" data-path="${esc(j.parent||'')}"${j.parent==null?' disabled':''}>↑ Su</button><button class="btn sm" data-act="libbrowse" data-path="">Dischi</button><b style="margin-left:8px">${esc(j.path||'Dischi')}</b></div>
    ${j.ok?'':`<p class="hint">${esc(j.error||'errore')}</p>`}
    ${j.path?`<p class="hint">${(j.files||[]).length} video e immagini in questa cartella · <button class="btn sm" data-act="librootpick" data-path="${esc(j.path)}">Aggiungi questa cartella alla libreria</button> <button class="btn sm" data-act="libopen">Torna alla cartella video</button></p>`:'<p class="hint">Tocca un disco per aprirlo.</p>'}
    ${(j.dirs||[]).map(d=>`<div class="lbr"><span class="lbn">▸ ${esc(d.name)}</span><button class="btn sm" data-act="libbrowse" data-path="${esc(d.path)}">Apri</button></div>`).join('')}
    ${(j.files||[]).slice(0,200).map(f=>`<div class="lbr"><span class="lbn">${esc(f.name)}<small>${f.type==='image'?'immagine':'video'} · ${fmtSize(f.size)}</small></span></div>`).join('')}`,true);
  m.dataset.k='browse'}).catch(e=>toast('Sfoglia dischi: '+(e.message||e)))}
function libRootsSave(roots){return fetch('/api/video/roots',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({roots})}).then(r=>r.json())
  .then(j=>{if(!j.ok)throw new Error(j.error||'errore');LIB.files=j.files||[];LIB.roots=j.roots||[];LIB.at=performance.now();libRender();return j})
  .catch(e=>toast('Cartelle video: '+(e.message||e)))}
/* tutte le clip di una cartella nel canale selezionato, una dopo l'altra */
async function libAddDir(dir){const i=S.sel,fs=LIB.files.filter(f=>f.folder===dir);let ok=0;
  toast(`CH${i+1}: carico ${fs.length} clip…`);
  for(const f of fs){try{await libAdd(i,f);ok++}catch(e){/* il motivo lo dice libAdd */}}
  toast(`CH${i+1}: ${ok} clip di ${dir||'cartella principale'} caricate`)}
function libAct(a,rel){const f=LIB.files.find(x=>x.rel===rel),i=S.sel;if(!f)return;
  libAdd(i,f).then(k=>{const b=RT[i].bin[k];
    if(a==='libch'){selectClip(i,k);toast(`CH${i+1}: ${f.name}`)}
    else if(a==='libcue'){showInsert(cueFromMedia(b));toast(`Cue: ${f.name}`)}
    else{const tr=S.tl.tracks.find(x=>x.type==='clip'&&x.ch===i);if(!tr)return;const t=snapT(TLV.t),d=b.type==='video'&&isFinite(b.el.duration)?b.el.duration:8;
      const it={id:++S.tl.nid,t,d,src:'m:'+b.name,fi:0,fo:0,op:1,in:0};tr.items.push(it);if(t+d>S.tl.dur)S.tl.dur=Math.ceil(t+d);tlSelect({k:'clip',tr,it});dirty();toast(`Timeline CH${i+1}: ${f.name} a ${fmtTL(t)}`)}}).catch(()=>{})}
/* NDI: il browser non lo riceve, passa dal gateway NDI -> WebRTC (video-gateway, porta 8788) con il profilo "program" */
const NDI={sources:[],err:''};
const ndiBase=()=>(S.ndiUrl||(onBridge?`http://${location.hostname}:8788`:'http://127.0.0.1:8788')).replace(/\/+$/,'');
function ndiList(){return fetch(ndiBase()+'/api/sources',{cache:'no-store'}).then(r=>r.json()).then(j=>{NDI.sources=j.sources||[];NDI.err='';return NDI.sources},e=>{NDI.err=e.message||String(e);throw e})}
function ndiPick(i){const m=modal(`NDI · CH${i+1}`,`<div class="rgbar"><input id="ndiUrl" value="${esc(S.ndiUrl)}" placeholder="${esc(ndiBase())}" aria-label="Indirizzo del gateway NDI"><button class="btn sm" data-act="ndiref">Aggiorna</button></div><div id="ndiList" class="hint">Cerco le sorgenti NDI…</div>`);
  m.dataset.k='ndi';m.dataset.ch=i;$('#ndiUrl').addEventListener('change',e=>{S.ndiUrl=e.target.value.trim();dirty();ndiRender(i)});ndiRender(i)}
function ndiRender(i){const el=$('#ndiList');if(!el)return;el.textContent='Cerco le sorgenti NDI…';
  /* con le uscite sul motore: le sorgenti le cerca il motore (--ndi-ips), insieme a quelle del gateway */
  const engN=S.eng.on&&ENG.st&&ENG.st.sources?ENG.st.sources.ndi.map(x=>x.name):null;
  if(engN){ndiList().catch(()=>[]).then(g=>{const l=[...new Set([...engN,...g])];el.innerHTML=l.length?l.map(n=>`<div class="lbr"><span class="lbn">${esc(n)}</span><button class="btn sm" data-act="ndigo" data-rel="${esc(n)}">In CH${i+1}</button></div>`).join(''):'<p class="hint">Nessuna sorgente NDI trovata dal motore. Sulla macchina del motore: --ndi-ips con gli indirizzi dei PC NDI.</p>'});return}
  ndiList().then(l=>{el.innerHTML=l.length?l.map(n=>`<div class="lbr"><span class="lbn">${esc(n)}</span><button class="btn sm" data-act="ndigo" data-rel="${esc(n)}">In CH${i+1}</button></div>`).join(''):'<p class="hint">Nessuna sorgente NDI in rete.</p>'},
    e=>{el.innerHTML=`<p class="hint">Gateway NDI non raggiungibile su ${esc(ndiBase())} (${esc(e.message||e)}). Gira su OPS come GAIA-OPS-VideoGateway.</p>`})}
async function startNdi(i,name){const r=RT[i];r.ndiName=name;
  if(S.eng.on&&ENG.st){/* la sorgente la apre il motore: niente WebRTC nel browser */
    stopCam(r);if(r.media&&r.mtype==='video')r.media.pause();r.media=null;r.mtype='ndi';r.mname='NDI '+name;r.ndiFail=null;S.ch[i].src='ndi';S.ch[i].ndi=name;dirty();if(S.sel===i)buildInsp();return}
  if(r.ndiP||(r.ndiFail&&r.ndiFail.name===name&&performance.now()-r.ndiFail.at<8000))return;r.ndiP=true;let pc=null;
  try{pc=new RTCPeerConnection();pc.addTransceiver('video',{direction:'recvonly'});
    const got=new Promise(res=>{pc.ontrack=e=>res(e.streams[0]||new MediaStream([e.track]))});
    await pc.setLocalDescription(await pc.createOffer());
    await new Promise(res=>{if(pc.iceGatheringState==='complete')return res();const t=setTimeout(res,2000);pc.addEventListener('icegatheringstatechange',()=>{if(pc.iceGatheringState==='complete'){clearTimeout(t);res()}})});
    const resp=await fetch(ndiBase()+'/api/previews',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({source:name,profile:'program',offer:{sdp:pc.localDescription.sdp,type:pc.localDescription.type}})});
    const j=await resp.json().catch(()=>({}));if(!resp.ok)throw new Error(j.error||('HTTP '+resp.status));
    await pc.setRemoteDescription(j.answer);
    const st=await Promise.race([got,new Promise((_,rej)=>setTimeout(()=>rej(new Error('nessun video dal gateway')),8000))]);
    const v=document.createElement('video');v.muted=true;v.playsInline=true;v.srcObject=st;await v.play().catch(()=>{});
    if(r.media&&r.mtype==='video')r.media.pause();stopCam(r);
    const n={pc,id:j.id,name,live:true,dec:0,decAt:performance.now()};r.ndi=n;r.stream=st;r.media=v;r.mtype='ndi';r.mname='NDI '+name;r.ndiFail=null;S.ch[i].src='ndi';S.ch[i].ndi=name;pc=null;
    n.pc.addEventListener('connectionstatechange',()=>{if(['failed','closed','disconnected'].includes(n.pc.connectionState)&&r.ndi===n&&n.live){n.live=false;toast(`NDI ${name}: collegamento perso`)}});
    dirty();if(S.sel===i)buildInsp();toast(`CH${i+1}: NDI ${name}`)}
  catch(e){const k=r.ndiFail&&r.ndiFail.name===name?r.ndiFail.k+1:1;r.ndiFail={name,at:performance.now(),k};if(k===1)toast(`NDI ${name}: ${e.message||e} (riprovo da solo)`)}
  finally{r.ndiP=false;if(pc)try{pc.close()}catch(_){}}}
function ndiClose(n){n.live=false;try{n.pc.close()}catch(_){}if(n.id)fetch(ndiBase()+'/api/previews/'+n.id,{method:'DELETE'}).catch(()=>{})}
/* 17/11: l'NDI si ricollega da solo: all'apertura (canale rimasto su NDI), se il collegamento cade
   o se non arrivano fotogrammi per 4 s. Il canale ricorda la sorgente in S.ch[i].ndi. */
async function ndiWatch(){const now=performance.now();
  for(let i=0;i<RT.length;i++){const c=S.ch[i],r=RT[i];if(!r||c.src!=='ndi'||!c.ndi||r.ndiP)continue;
    const n=r.ndi;if(!n){startNdi(i,c.ndi);continue}
    let dec=n.dec;try{(await n.pc.getStats()).forEach(x=>{if(x.type==='inbound-rtp'&&x.kind==='video')dec=x.framesDecoded||0})}catch(_){}
    if(dec!==n.dec){n.dec=dec;n.decAt=now}
    if(r.ndi===n&&(!n.live||now-n.decAt>4000)){toast(`CH${i+1}: NDI ${n.name} fermo, lo ricollego`);ndiClose(n);r.ndi=null;startNdi(i,c.ndi)}}}
addEventListener('pagehide',()=>{for(const r of RT)if(r.ndi&&r.ndi.id)try{navigator.sendBeacon(ndiBase()+'/api/previews/'+r.ndi.id+'/close')}catch(_){}});
document.addEventListener('click',e=>{const el=e.target.closest('[data-act]');if(!el)return;const a=el.dataset.act;
  if(a==='mclose'){$('#rgModal').hidden=true}
  else if(a==='slib'||a==='tllib')openLib();
  else if(a==='libref')libLoad(true).then(libRender);
  else if(a==='libch'||a==='libcue'||a==='libtl')libAct(a,el.dataset.rel);
  else if(a==='libdir')libAddDir(el.dataset.dir);
  else if(a==='pgopen')pgOpen(+el.dataset.ch);
  else if(a==='pgclose')pgClose();
  else if(a==='tespre')tesPreset(+el.dataset.ch,+el.dataset.k);
  else if(a==='libbrowse')libBrowse(el.dataset.path);
  else if(a==='libopen')openLib();
  else if(a==='librootpick'){const p=el.dataset.path,n=p.replace(/\/+$/,'').split('/').pop();
    libRootsSave([...(LIB.roots||[]).map(r=>({path:r.path,name:r.name})),{path:p,name:n}]).then(j=>{if(j){toast('Cartella aggiunta: '+n);openLib()}})}
  else if(a==='librootdel')libRootsSave((LIB.roots||[]).filter(r=>r.path!==el.dataset.path).map(r=>({path:r.path,name:r.name})));
  else if(a==='librootadd'){const p=($('#libRootP')||{}).value?.trim(),n=($('#libRootN')||{}).value?.trim();if(!p){toast('Scrivi il percorso della cartella');return}
    libRootsSave([...(LIB.roots||[]).map(r=>({path:r.path,name:r.name})),{path:p,name:n||''}]).then(j=>{if(j)toast('Cartella aggiunta')})}
  else if(a==='ndiref')ndiRender(+$('#rgModal').dataset.ch);
  else if(a==='ndigo'){startNdi(+$('#rgModal').dataset.ch,el.dataset.rel);$('#rgModal').hidden=true}});
document.addEventListener('keydown',e=>{if(e.key==='Escape'&&$('#rgModal')&&!$('#rgModal').hidden){$('#rgModal').hidden=true;e.stopImmediatePropagation()}},true);
/* orologio dello show: gaia/show/clock/state via il bridge (/mqtt), come i follower del bridge (video-timeline.js).
   Vale uno stato "vivo" (due seq dallo stesso master); se il master tace si continua a contare (volano) per 10 min. */
/* ---------- motore video nativo (video-engine/, docs/motore-video.md) ----------
   Con "Uscite dal motore" acceso la Regia resta il cervello (dissolvenze, scaletta, timeline, scene,
   audio) e il motore fa l'immagine sulla GPU: riceve lo stato lento quando cambia (regia.model:
   risoluzione, transizione, uscite e mapping, sorgenti e blend) e quello veloce a ogni frame
   (regia.frame: crossfader, master, fader ed effetti gia' calcolati, audio compreso, tempo dei
   generatori e posizione dei video). Le finestre di uscita del browser restano chiuse. Se la Regia
   si chiude il motore tiene l'ultimo stato: le uscite non si fermano. */
const ENG={ws:null,st:null,last:'',tes:{},warned:new Set(),monSig:'',img:{},ver:{},drawn:{},imgAt:0,pvAt:0,snapAsk:{},snap:{}};
const EGENS=new Set(['black','solid','testcard','bars','gradient','plasma','tunnel','grid','noise','strobe','particles','tessuto']);
/* testo: lo disegna la Regia (font e animazioni sono suoi) e lo manda al motore come WebP con la
   trasparenza: fino a 30 al secondo se e' animato, solo quando cambia (e ogni 2 s) se e' fermo.
   Messaggio binario [67 'C'][canale][WebP]. Se la Regia si chiude il motore tiene l'ultima immagine. */
const TXS={};
function engStream(i){const ws=ENG.ws;if(!ws||ws.readyState!==1)return;const c=S.ch[i],r=RT[i],T=c.txt||{},now=performance.now(),st=TXS[i]||(TXS[i]={busy:false,sig:'',at:0});
  if(st.busy||ws.bufferedAmount>1048576)return;const sig=JSON.stringify(T)+'|'+S.res.w+'x'+S.res.h;
  if(c.src==='text'&&T.anim==='none'?(sig===st.sig&&now-st.at<2000):now-st.at<33)return;
  st.busy=true;st.sig=sig;st.at=now;
  r.raw.toBlob(b=>{if(!b){st.busy=false;return}b.arrayBuffer().then(ab=>{st.busy=false;if(!ENG.ws||ENG.ws.readyState!==1)return;
    const u=new Uint8Array(ab.byteLength+2);u[0]=67;u[1]=i;u.set(new Uint8Array(ab),2);ENG.ws.send(u)},()=>{st.busy=false})},'image/webp',0.92)}
const monName=n=>String(n||'').split('\\').pop();
/* monitor del motore: si salva il nome vero (EDID, es. "PC Monitor"), che resta uguale quando Windows
   rinumera gli schermi; DISPLAYn solo se due monitor hanno lo stesso nome */
function engMonOpts(){const st=ENG.st,ms=(st&&st.monitors)||[],def=st?st.default_monitor:'';
  const val=m=>m.label&&ms.filter(x=>x.label===m.label).length===1?m.label:m.name;
  const defOn=def==='esterno'?ms.find(m=>!m.primary):ms.find(m=>val(m)===def||m.name===def);
  return `<option value="">— nessuno —</option><option value="*">predefinito (${esc(def||'?')}${defOn?' → '+esc(defOn.label||monName(defOn.name)):''})</option>`+
    ms.map(m=>`<option value="${esc(val(m))}">${esc(m.label||monName(m.name))} ${m.w}×${m.h} · ${esc(monName(m.name))}${m.primary?' · principale':''}</option>`).join('')}
function engSrc(i){const c=S.ch[i],r=RT[i];if(EGENS.has(c.src))return c.src;
  if(c.src==='text')return 'canvas:text';
  if(c.src==='spectra')return 'canvas:spectra';
  if(PAGEGEN[c.src])return 'canvas:'+c.src;   // Tessuto e' gia' uscito sopra con EGENS
  if(c.src==='webcam')return 'cam:'+(r.camLabel||'');
  if(c.src==='ndi'){const n=r.ndiName||c.ndi;return n?'ndi:'+n:'x:ndi'}
  if((c.src==='video'||c.src==='image')&&r.mname)return LIB.files.some(f=>f.rel===r.mname)?'m:'+r.mname:'x:file';
  return 'x:'+c.src}
function engModel(){return {res:S.res,trans:S.trans,transBlend:S.transBlend,
  outputs:S.outputs.map((o,k)=>({id:o.id,name:o.name,src:o.src,x:o.x,y:o.y,w:o.w,h:o.h,fl:o.fl,fr:o.fr,ft:o.ft,fb:o.fb,mirror:!!o.mirror,bri:o.bri,mon:o.emon??(k===0?'*':''),map:{corners:o.map.corners,n:o.map.n,off:o.map.off},
    show:!!o.map.show||performance.now()<identUntil,mode:o.map.mode,sel:SELH.get(o.id)??0})),
  ch:S.ch.map((c,i)=>({src:engSrc(i),ab:c.ab,blend:c.blend,fit:c.fit,crop:c.crop||CROP0,loop:!(RT[i].mtype==='video'&&RT[i].media&&!RT[i].media.loop)}))}}
function engFrame(){const q=x=>Math.round(x*1e4)/1e4;
  return {xf:q(S.xf),master:q(S.master),ch:S.ch.map((c,i)=>{const r=RT[i],e=r.eff,f=c.fx,m=r.media,v=c.src==='video'&&r.mtype==='video'&&m;
    return [q(c.fader*(r.tlA??1)),q(e.zoom),f.rot,q(e.fhue),f.inv,f.blur,f.bri,f.con,f.sat,q(e.noise),q(e.deform),f.dfreq,q(r.time),v?q(m.currentTime):null,v?!!(m.paused||r.frozen):!!r.frozen,c.hue,c.speed]})}}
function engSend(o){const ws=ENG.ws;if(!ws||ws.readyState!==1||ws.bufferedAmount>262144)return false;ws.send(JSON.stringify(o));return true}
function engTick(){if(!S.eng.on||!ENG.ws||ENG.ws.readyState!==1)return;
  const m=engModel(),js=JSON.stringify(m);if(js!==ENG.last&&engSend({cmd:'regia.model',...m}))ENG.last=js;
  engSend({cmd:'regia.frame',...engFrame()});
  // Tessuto: parametri al motore quando cambiano (e alla riconnessione)
  S.ch.forEach((c,i)=>{if(c.src!=='tessuto')return;const t=c.tes||defTes(),js=JSON.stringify(t);if(ENG.tes[i]!==js&&engSend({cmd:'ch.set',ch:i,tes:t}))ENG.tes[i]=js});
  /* webcam: su Windows di solito la usa un programma alla volta. Con il motore collegato la Regia la
     rilascia (il nome resta in camLabel) e la apre il motore; spegnendo "Uscite dal motore" la riprende. */
  if(ENG.st)RT.forEach((r,i)=>{if(S.ch[i].src==='webcam'&&r.stream){r.stream.getTracks().forEach(t=>t.stop());r.stream=null}});
  const now=performance.now();
  if(now-ENG.pvAt>1000){ENG.pvAt=now;const want={pgm:[15,640]};if(monA.offsetParent){want.A=[6,320];want.B=[6,320]}
    /* canali: un fermo immagine, non video dal vivo; si rifà quando cambia la sorgente e ogni 30 s
       (le anteprime costano al motore e alla scheda video, condivisa con TouchDesigner) */
    m.ch.forEach((c,i)=>{const th=document.getElementById('th'+i),k='c'+i,s=ENG.snap[k];if(!th||!th.offsetParent)return;
      if(!s||s.src!==c.src||now-s.at>30000){want[k]=[2,240];ENG.snapAsk[k]=c.src}});engSend({cmd:'preview',from:'regia-web',want})}
  m.ch.forEach((c,i)=>{if(!c.src.startsWith('x:')||S.ch[i].fader<=.001)return;const k=i+'|'+c.src;if(ENG.warned.has(k))return;ENG.warned.add(k);
    toast(c.src==='x:file'?`CH${i+1}: il file non è nella cartella video, sul motore resta nero. Caricalo dalla cartella video.`:`CH${i+1}: "${c.src.slice(2)}" non c'è ancora nel motore, sull'uscita resta nero.`)})}
function engConnect(){if(!onBridge||ENG.ws)return;let ws;try{ws=new WebSocket(`${location.protocol==='https:'?'wss':'ws'}://${location.host}/video-engine`)}catch(e){return}
  ENG.ws=ws;ws.binaryType='arraybuffer';ws.onopen=()=>{ENG.last='';ENG.tes={};ENG.pvAt=0;ENG.snap={};if(S.eng.on)engSend({cmd:'blackout',on:false})};
  ws.onmessage=e=>{if(e.data instanceof ArrayBuffer){const u=new Uint8Array(e.data),n=u[0],key=new TextDecoder().decode(u.subarray(1,1+n));
      createImageBitmap(new Blob([u.subarray(1+n)],{type:'image/jpeg'})).then(b=>{const o=ENG.img[key];if(o&&o.close)o.close();ENG.img[key]=b;ENG.ver[key]=(ENG.ver[key]||0)+1;ENG.imgAt=performance.now();if(key in ENG.snapAsk)ENG.snap[key]={src:ENG.snapAsk[key],at:ENG.imgAt}}).catch(()=>{});return}
    let m;try{m=JSON.parse(e.data)}catch(_){return}if(m.type==='state'){ENG.st=m;const sig=(m.monitors||[]).map(x=>x.name).join('|')+'#'+m.default_monitor;if(sig!==ENG.monSig){ENG.monSig=sig;if(S.eng.on)buildOuts()}}
    else if(m.type==='error'){toast('Motore video: '+m.error);if(m.cmd==='rec.start'&&REC.eng){REC.active=false;REC.eng=false;for(const id of ['recSrc','recFmt'])$('#'+id).disabled=false}}
    else if(m.type==='ok'&&m.cmd==='rec.start')REC.file=m.file};
  ws.onclose=()=>{ENG.ws=null;ENG.st=null;if(S.eng.on)setTimeout(engConnect,2000)}}
/* con le anteprime del motore la Regia non compone piu' niente da sola: programma, bus e canali
   sono le immagini del motore (le miniature delle uscite e l'editor del mapping partono dal programma).
   Senza anteprime da 1,5 s (motore lento o spento) torna a comporre nel browser. */
const engDraw=()=>S.eng.on&&!!ENG.ws&&ENG.ws.readyState===1&&performance.now()-ENG.imgAt<1500;
function engPaint(){const put=(key,cv,g)=>{const b=ENG.img[key];if(!b||ENG.drawn[key]===ENG.ver[key])return;ENG.drawn[key]=ENG.ver[key];
    g.save();g.globalAlpha=1;g.globalCompositeOperation='source-over';g.filter='none';g.imageSmoothingEnabled=true;g.drawImage(b,0,0,cv.width,cv.height);g.restore()};
  put('pgm',pgm,gP);put('A',busA,gA);put('B',busB,gB);RT.forEach((r,i)=>{if(S.ch[i].src!=='text')put('c'+i,r.raw,r.g);r.out=r.raw})}
/* ---------- tempo dei video senza il browser ----------
   Con le immagini dal motore il browser non deve decodificare i video: l'elemento <video> vero resta
   in pausa e sopra ci va un orologio con la stessa interfaccia (currentTime, paused, ended, seeking,
   play, pause; loop e duration restano quelli veri). Scaletta, timeline, scrub e il riallineamento del
   motore leggono e scrivono currentTime come prima. Velocita' = quella del canale. Se le immagini del
   motore smettono di arrivare si torna al video vero dalla stessa posizione. */
function vClock(el,i){if(el._v)return;
  const v={t:+el.currentTime||0,at:performance.now(),play:!el.paused&&!el.ended,i};el._v=v;
  HTMLMediaElement.prototype.pause.call(el);
  const rate=()=>clamp(+(S.ch[v.i]||{}).speed||1,.1,4),dur=()=>{const d=el.duration;return isFinite(d)&&d>0?d:0};
  const cur=()=>{let t=v.t+(v.play?(performance.now()-v.at)/1000*rate():0);const d=dur();if(d){if(el.loop)t%=d;else t=Math.min(t,d)}return t};
  const ended=()=>{const d=dur();return !el.loop&&d>0&&cur()>=d-1e-3};
  v.fold=()=>{v.t=cur();v.at=performance.now()};
  const def=(k,o)=>Object.defineProperty(el,k,{configurable:true,...o});
  def('currentTime',{get:cur,set(x){v.t=Math.max(0,+x||0);v.at=performance.now()}});
  def('paused',{get:()=>!v.play||ended()});def('ended',{get:ended});def('seeking',{get:()=>false});
  def('play',{value:()=>{v.fold();if(ended())v.t=0;v.play=true;return Promise.resolve()}});
  def('pause',{value:()=>{v.fold();v.play=false}})}
function vRelease(el){if(!el._v)return;const t=el.currentTime,play=!el.paused;
  for(const k of ['currentTime','paused','ended','seeking','play','pause'])delete el[k];el._v=null;
  try{el.currentTime=t}catch(e){}if(play)el.play().catch(()=>{})}
function engVideos(on){RT.forEach((r,i)=>{for(const b of r.bin){if(b.type!=='video')continue;
  if(on){vClock(b.el,i);b.el._v.fold()}else vRelease(b.el)}})}
function engStatus(){const b=$('#btnEng'),el=$('#engSt');if(!b||!el)return;b.classList.toggle('hot',S.eng.on);
  let t='',c='';if(S.eng.on){const st=ENG.st;if(!onBridge){t='solo aprendo la Regia dalla Plancia';c='bad'}else if(!st){t='motore non raggiungibile';c='bad'}
    else{t=`motore ● ${st.out.fps}/${Math.round(st.out.refresh)} Hz · ritardi ${st.out.late}/s`;c=st.out.late>2?'bad':'ok'}}
  if(el.textContent!==t)el.textContent=t;el.className='engst '+c}
function engToggle(){S.eng.on=!S.eng.on;dirty();ENG.warned.clear();
  if(S.eng.on){[...OUT.keys()].forEach(closeOut);S.outputs.forEach((o,k)=>{if(o.emon===undefined)o.emon=k===0?'*':''});engConnect();ENG.last='';engSend({cmd:'blackout',on:false});
    toast(onBridge?'Uscite dal motore video nativo: scegli il monitor di ogni uscita':'Il motore si raggiunge solo aprendo la Regia dalla Plancia')}
  else{engSend({cmd:'blackout',on:true});toast('Motore a nero: ora le uscite si aprono nel browser');
    S.ch.forEach((c,i)=>{const r=RT[i];if(c.src==='webcam'&&!r.stream)startCam(i,r.camDev||undefined)})}
  buildOuts();engStatus()}
/* finestra nascosta o ridotta: requestAnimationFrame si ferma, ma il motore deve continuare a ricevere
   dissolvenze e scaletta. Il launcher della Regia (tools/regia-chrome.js) toglie il rallentamento dei timer. */
setInterval(()=>{if(S.eng.on&&document.hidden)frame(performance.now())},16);

const CLK={c:null,on:false,st:null,err:'',topic:new URLSearchParams(location.search).get('clock')||'gaia/show/clock/state'};/* ?clock=<topic>: solo per le prove */
function clkMsg(p){if(!p||!isFinite(+p.pos))return;const prev=CLK.st;const live=!!prev&&prev.master===p.master&&(!!prev.live||prev.seq!==p.seq);CLK.st={...p,at:performance.now(),live}}
function clkPos(){const c=CLK.st;if(!c||!c.live)return null;const age=performance.now()-c.at;if(age>600000)return null;
  let t=+c.pos||0;if(c.playing)t+=age/1000*(isFinite(+c.rate)?+c.rate:1);const L=+c.length;if(L>0)t=c.loop?t%L:Math.min(t,L);
  return {t,playing:!!c.playing,bpm:+c.bpm||0,fresh:age<5000}}
function clkShow(){const el=$('#tlClk');if(!el)return;let t='',cls='';
  if(S.tl.ext){const c=CLK.st,p=clkPos();
    if(!onBridge)t='solo dalla Plancia';else if(!CLK.on)t='MQTT…';else if(!p)t='nessun orologio';
    else{t=`${c.master||'master'} ${p.playing?'▶':'■'}${p.fresh?'':' · volano'}`;cls=p.fresh?'on':'warn'}}
  if(el.textContent!==t)el.textContent=t;if(el.className!==cls)el.className=cls}
function clkStart(){if(!onBridge||CLK.c)return;const go=()=>{try{
    const c=mqtt.connect(`${location.protocol==='https:'?'wss':'ws'}://${location.host}/mqtt`,{connectTimeout:4000,reconnectPeriod:3000,clientId:'regia-'+Math.random().toString(36).slice(2,8)});
    CLK.c=c;c.on('connect',()=>{CLK.on=true;c.subscribe(CLK.topic)});c.on('close',()=>{CLK.on=false});c.on('error',e=>{CLK.err=e.message});
    c.on('message',(t,b)=>{try{clkMsg(JSON.parse(b))}catch(_){}})}catch(e){CLK.err=e.message}};
  if(window.mqtt)return go();const sc=document.createElement('script');sc.src='/vendor/mqtt.min.js';sc.onload=go;sc.onerror=()=>{CLK.err='mqtt.min.js non trovato'};document.head.appendChild(sc)}
function gaiaInit(){setInterval(ndiWatch,2000);if(!onBridge)return;if(S.eng.on)engConnect();clkStart();libLoad().then(()=>libRelinkAll());ndiList().then(()=>buildShowEdit()).catch(()=>{});
  setInterval(()=>{libLoad().then(()=>{if(S.show.cues.some(cueMissing)||S.tl.tracks.some(tr=>tr.type==='clip'&&tr.items.some(it=>it.src.startsWith('m:')&&RT[tr.ch]&&!RT[tr.ch].bin.some(b=>'m:'+b.name===it.src))))libRelinkAll()})},30000)}

