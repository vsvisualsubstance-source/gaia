'use strict';
// Console Audio (src/52-audio-console.js) nel browser, col motore simulato:
// libreria dal bridge (cache dell'analisi di gaia-audio), due tracce con BPM
// diversi su A e B, A in onda, SYNC su B -> B prende il BPM di A ed e' in fase.
// Senza analisi in cache (macchina senza audio-engine/cache) salta.
//   node test/audio-console.js [--shot file.png]

const fs = require('fs');
const path = require('path');
const os = require('os');
const CACHE = process.env.AUDIO_CACHE || path.join(__dirname, '..', '..', 'audio-engine', 'cache');
const { startPlancia, sleep } = require('./browser-harness');

const arg = (name, def) => { const i = process.argv.indexOf(name); return i > 0 ? process.argv[i + 1] : def; };

async function main() {
  if (!fs.existsSync(CACHE) || !fs.readdirSync(CACHE).some(n => n.endsWith('.json'))) {
    console.log(`console audio: saltato (nessuna analisi in ${CACHE})`);
    return;
  }
  // copia della cache: la prova salva cue e hot cue, mai sulle tracce vere
  const tmpCache = fs.mkdtempSync(path.join(os.tmpdir(), 'plancia-audio-'));
  // 22/12: anche le forme d'onda fini dell'analisi 3 (<id>.wave)
  for (const n of fs.readdirSync(CACHE)) if ((n.endsWith('.json') && !n.endsWith('.cues.json')) || n.endsWith('.wave')) fs.copyFileSync(path.join(CACHE, n), path.join(tmpCache, n));
  process.env.AUDIO_CACHE = tmpCache;   // letto dal bridge della prova
  process.env.AUDIO_ENGINE_URL = 'ws://127.0.0.1:9';   // nessun motore: questa prova e' col simulato
  const p = await startPlancia({ hooks: true });
  const fail = [];
  const check = (ok, msg) => { console.log(`${ok ? 'ok    ' : 'ERRORE'} ${msg}`); if (!ok) fail.push(msg); };
  try {
    await p.ev(`(()=>{const t=window.__planciaTest;t.L.pages.push(...t.TPL.consoleaudio.pages());t.render();
      const tabs=document.querySelectorAll('#tabs > *');tabs[tabs.length-1].click();return 1})()`);
    let n = 0;
    for (let i = 0; i < 20 && !n; i++) { await sleep(300); n = await p.ev('window.__planciaTest.AU.tracks.length'); }
    check(n > 0, `libreria dal bridge: ${n} tracce`);
    // due tracce affidabili con BPM diversi (entro il ±8%)
    const pick = await p.ev(`(()=>{const ts=window.__planciaTest.AU.tracks.filter(t=>t.confidence>=.6&&t.seconds>120);
      const a=ts.find(t=>Math.round(t.bpm)===126)||ts[0];const b=ts.find(t=>t.id!==a.id&&t.bpm!==a.bpm&&Math.abs(t.bpm/a.bpm-1)<.05);
      return b?[a.id,b.id,a.bpm,b.bpm]:null})()`);
    check(!!pick, `tracce scelte: ${pick ? `${pick[2]} e ${pick[3]} BPM` : 'nessuna coppia'}`);
    if (pick) {
      await p.ev(`Promise.all([window.__planciaTest.auLoad('A','${pick[0]}'),window.__planciaTest.auLoad('B','${pick[1]}')]).then(()=>1)`);
      await sleep(500);
      // analisi 3 (22/12): forma d'onda fine, tonalita' e LUFS sul deck, vista RGB / 3 BANDE
      const w = await p.ev(`(()=>{const t=window.__planciaTest,A=t.AU.decks.A,tr=A.track;
        return{rate:A.wave.rate,n:A.wave.n,v3:!!tr.camelot,key:document.querySelector('.au-deck[data-deck=A] .au-key b').textContent,
          lufs:document.querySelector('.au-deck[data-deck=A] .au-key i').textContent,mode:t.AU.waveMode,th:[...document.querySelectorAll('.au-lib th')].map(e=>e.textContent).join('|')}})()`);
      if (w.v3) {
        check(w.rate === 150 && w.n > 1000, `forma d'onda fine: ${w.rate} punti/s, ${w.n} punti`);
        check(/^\d{1,2}[AB] · [A-G]/.test(w.key) && /LUFS/.test(w.lufs), `tonalità e volume sul deck: "${w.key}", "${w.lufs}"`);
      } else check(w.rate === 50, `analisi vecchia: ${w.rate} punti/s`);
      const ws = arg('--shot-wave');
      if (ws) { await p.shot(path.resolve(ws.replace(/\.png$/, '-' + w.mode + '.png'))); }
      { const b = await p.ev(`(()=>{const r=document.querySelector('.au-deck[data-deck=A] [data-au=wmode]').getBoundingClientRect();return{x:r.left+r.width/2,y:r.top+r.height/2}})()`);
        await p.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: b.x, y: b.y, button: 'left', buttons: 1, clickCount: 1 });
        await p.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: b.x, y: b.y, button: 'left', buttons: 0, clickCount: 1 }); }
      await sleep(300);
      const m2 = await p.ev(`window.__planciaTest.AU.waveMode`);
      check(m2 !== w.mode, `vista della forma d'onda: ${w.mode} -> ${m2}`);
      if (ws) { await p.shot(path.resolve(ws.replace(/\.png$/, '-' + m2 + '.png'))); console.log('screenshot: ' + ws); }
      { const b = await p.ev(`(()=>{const r=document.querySelector('.au-deck[data-deck=A] [data-au=wmode]').getBoundingClientRect();return{x:r.left+r.width/2,y:r.top+r.height/2}})()`);
        await p.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: b.x, y: b.y, button: 'left', buttons: 1, clickCount: 1 });
        await p.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: b.x, y: b.y, button: 'left', buttons: 0, clickCount: 1 }); }
      await p.ev(`(()=>{const t=window.__planciaTest;t.auCmd({cmd:'deck.seek',deck:'A',pos:60});t.auCmd({cmd:'deck.play',deck:'A'});
        t.auCmd({cmd:'deck.seek',deck:'B',pos:45.123});t.auCmd({cmd:'deck.sync',deck:'B'});t.auCmd({cmd:'deck.play',deck:'B'});
        t.auCmd({cmd:'mix.set',values:{xfader:-.3}});return 1})()`);
      await sleep(2500);
      const s = await p.ev(`(()=>{const t=window.__planciaTest,A=t.AU.decks.A,B=t.AU.decks.B;
        return{a:t.auBpm(A),b:t.auBpm(B),pa:t.auPhase(A),pb:t.auPhase(B),posA:A.pos,play:A.playing&&B.playing,master:t.AU.master}})()`);
      check(s.master === 'A', `master resta A quando parte B (master: ${s.master})`);
      check(s.play && s.posA > 61.5, `A e B in onda, testina A avanzata (${s.posA.toFixed(2)} s)`);
      check(Math.abs(s.a - s.b) < 0.01, `SYNC: BPM di B = A (${s.a.toFixed(2)} / ${s.b.toFixed(2)})`);
      let dp = Math.abs(s.pa - s.pb); dp = Math.min(dp, 1 - dp);
      check(dp < 0.01, `SYNC: B in fase con A (scarto ${(dp * 100).toFixed(2)}% di battito)`);
      // misuratore di fase: ~0 col SYNC; FINE +6 si legge come +6 ms; due tocchi rapidi = +2 (non piu' azzerati)
      const ph0 = await p.ev(`window.__planciaTest.auPhaseMs('B')`);
      check(ph0 != null && Math.abs(ph0) < 1.5, `fase di B dal misuratore: ${ph0?.toFixed(2)} ms`);
      await p.ev(`(()=>{window.__planciaTest.auCmd({cmd:'deck.trim',deck:'B',ms:6});return 1})()`);
      const ph6 = await p.ev(`window.__planciaTest.auPhaseMs('B')`);
      check(Math.abs(ph6 - 6 - ph0) < 0.5, `FINE +6 ms si vede: ${ph6.toFixed(2)} ms`);
      await p.ev(`(()=>{window.__planciaTest.auCmd({cmd:'deck.trim',deck:'B',ms:0});return 1})()`);
      const tb = await p.ev(`(()=>{const r=document.querySelector('.au-deck[data-deck=B] [data-au=trim][data-v="1"]').getBoundingClientRect();return{x:r.left+r.width/2,y:r.top+r.height/2}})()`);
      for (let i = 0; i < 2; i++) {
        await p.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: tb.x, y: tb.y, button: 'left', buttons: 1, clickCount: 1 });
        await p.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: tb.x, y: tb.y, button: 'left', buttons: 0, clickCount: 1 });
        await sleep(120);
      }
      await sleep(200);
      const fine = await p.ev(`[window.__planciaTest.AU.decks.B.trimMs,document.querySelector('.au-deck[data-deck=B] [data-au=trim0]').textContent]`);
      check(fine[0] === 2 && /\+2 ms/.test(fine[1]), `due tocchi rapidi su FINE ›: ${fine[0]} ms ("${fine[1]}")`);
      const phShot = arg('--shot-phase');
      if (phShot) { await p.shot(path.resolve(phShot)); console.log('screenshot: ' + path.resolve(phShot)); }
    }
    if (pick) {
      // trascinare la forma d'onda del deck A (fermo, zoom 4 s): 120 px a sinistra = traccia avanti
      await p.ev(`(()=>{const t=window.__planciaTest;const A=t.AU.decks.A;if(A.playing)t.auCmd({cmd:'deck.play',deck:'A'});
        t.auCmd({cmd:'deck.zoom',deck:'A',value:4});A.snap=true;t.auCmd({cmd:'deck.snap',deck:'A'});return 1})()`);
      await sleep(300);
      const g = await p.ev(`(()=>{const c=document.querySelector('.au-deck[data-deck=A] .au-wave').getBoundingClientRect();
        return{x:c.left+c.width/2,y:c.top+c.height/2,w:c.width,pos:window.__planciaTest.AU.decks.A.pos}})()`);
      const mouse = (type, x) => p.send('Input.dispatchMouseEvent', { type, x, y: g.y, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1 });
      await mouse('mousePressed', g.x);
      for (let i = 1; i <= 6; i++) { await mouse('mouseMoved', g.x - 20 * i); await sleep(30); }
      await mouse('mouseReleased', g.x - 120);
      await sleep(200);
      const after = await p.ev('window.__planciaTest.AU.decks.A.pos');
      const want = g.pos + 120 / g.w * 4;
      check(Math.abs(after - want) < 0.01, `trascinamento della forma d'onda: ${g.pos.toFixed(3)} -> ${after.toFixed(3)} s (atteso ${want.toFixed(3)})`);
      await p.ev(`(()=>{const t=window.__planciaTest;t.auCmd({cmd:'deck.cue_down',deck:'A'});t.auCmd({cmd:'deck.cue_up',deck:'A'});return 1})()`);
      const cue = await p.ev('window.__planciaTest.AU.decks.A.cue');
      check(Math.abs(cue - after) < 1e-6, `CUE con SNAP spento salvato esattamente li' (${cue.toFixed(3)} s)`);
      // salvati con la traccia: hot cue 2 piu' avanti, poi si ricarica la traccia
      await p.ev(`(()=>{const t=window.__planciaTest;t.auCmd({cmd:'deck.scrub',deck:'A',active:false,pos:90.25});t.auCmd({cmd:'deck.hotcue',deck:'A',n:1,op:'go'});return 1})()`);
      await sleep(600);
      await p.ev(`window.__planciaTest.auLoad('A','${pick[0]}').then(()=>1)`);
      const back = await p.ev(`(()=>{const A=window.__planciaTest.AU.decks.A;return{cue:A.cue,pos:A.pos,hot:A.hot[1]}})()`);
      check(Math.abs(back.cue - cue) < 1e-3 && Math.abs(back.hot - 90.25) < 1e-3 && Math.abs(back.pos - back.cue) < 1e-6,
        `punti salvati con la traccia: ricaricata riparte dal cue ${back.cue.toFixed(3)}, hot cue 2 a ${back.hot?.toFixed(3)}`);
      const jumps = await p.ev(`(()=>{const t=window.__planciaTest,A=t.AU.decks.A,r=[];
        t.auCmd({cmd:'deck.jump',deck:'A',dir:1});r.push(A.pos);t.auCmd({cmd:'deck.jump',deck:'A',dir:-1});r.push(A.pos);
        t.auCmd({cmd:'deck.jump',deck:'A',dir:-1});r.push(A.pos);return r})()`);
      check(Math.abs(jumps[0] - 90.25) < 1e-3 && Math.abs(jumps[1] - back.cue) < 1e-3 && jumps[2] === 0,
        `⏭ ⏮: cue -> hot cue ${jumps[0].toFixed(2)} -> cue ${jumps[1].toFixed(2)} -> inizio ${jumps[2]}`);
    }
    const shot = arg('--shot');
    if (shot) { await p.shot(path.resolve(shot)); console.log('screenshot: ' + path.resolve(shot)); }
    check(!p.problems.length, `nessun errore nella pagina${p.problems.length ? ': ' + p.problems.join('; ') : ''}`);
  } finally { p.close(); fs.rmSync(tmpCache, { recursive: true, force: true }); }
  process.exitCode = fail.length ? 1 : 0;
}
main().catch(e => { console.error('console audio: prova fallita:', e.message); process.exitCode = 2; });
