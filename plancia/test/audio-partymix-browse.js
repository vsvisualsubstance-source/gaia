'use strict';
// Manopola browse e LOAD della Numark Party Mix nella Console Audio (16/12, src/52-audio-console.js):
// il cursore scorre la lista della pagina, LOAD carica il brano evidenziato, e il bridge scarta un
// secondo LOAD MIDI dello stesso deck entro 0,8 s (piu' tablet aperti). Bridge e browser di prova
// (browser-harness) su una copia della cache, motore audio finto (nessun suono).
// Salta senza analisi in cache.
//   node test/audio-partymix-browse.js
const fs = require('fs');
const path = require('path');
const os = require('os');
const WS = require('ws');
const CACHE = process.env.AUDIO_CACHE || path.join(__dirname, '..', '..', 'audio-engine', 'cache');
const { startPlancia, sleep } = require('./browser-harness');

(async () => {
  if (!fs.existsSync(CACHE) || !fs.readdirSync(CACHE).some(n => n.endsWith('.json'))) { console.log(`partymix browse: saltato (nessuna analisi in ${CACHE})`); return; }
  const tmpCache = fs.mkdtempSync(path.join(os.tmpdir(), 'plancia-pm-'));
  for (const n of fs.readdirSync(CACHE)) if (n.endsWith('.json') && !n.endsWith('.cues.json') && n !== 'playlists.json') fs.copyFileSync(path.join(CACHE, n), path.join(tmpCache, n));
  process.env.AUDIO_CACHE = tmpCache;
  process.env.AUDIO_ENGINE_URL = 'ws://127.0.0.1:9';
  const p = await startPlancia({ hooks: true });
  const fail = [];
  const check = (ok, what) => { console.log((ok ? 'ok  ' : 'NO  ') + what); if (!ok) fail.push(what); };
  try {
    await p.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
    await p.ev(`(()=>{const t=window.__planciaTest;t.L.pages.push(...t.TPL.consoleaudio.pages());t.render();
      const tabs=document.querySelectorAll('#tabs > *');tabs[tabs.length-1].click();return 1})()`);
    let n = 0;
    for (let i = 0; i < 100 && !n; i++) { await sleep(300); n = await p.ev('window.__planciaTest.AU.tracks.length'); }
    check(n > 3, `libreria caricata (${n} brani)`);
    await sleep(600);
    const r = JSON.parse(await p.ev(`(async()=>{const T=window.__planciaTest,z=ms=>new Promise(r=>setTimeout(r,ms)),
      mi=(kind,n,v,port='Party Mix MKII')=>T.auMidiBrowse({type:'midi_in',port,kind,ch:16,n,v,on:v>0}),
      ids=()=>[...document.querySelectorAll('.au-libtab tbody tr')].map(r=>r.dataset.id),cur=()=>document.querySelector('.au-libtab tr.au-cur')?.dataset.id||null;
      const out={};
      mi('note',2,127);await z(300);out.noCursor=T.AU.decks.A.track?.id||null;
      mi('cc',0,1);mi('cc',0,1);mi('cc',0,1);await z(100);out.third=cur()===ids()[2];
      mi('cc',0,127);await z(100);out.back=cur()===ids()[1];
      mi('cc',0,1,'Altro controller');await z(100);out.otherPort=cur()===ids()[1];
      mi('note',3,127);for(let i=0;i<20&&!T.AU.decks.B.track;i++)await z(200);
      out.loadedB=T.AU.decks.B.track?.id===ids()[1];
      for(let i=0;i<5;i++)mi('cc',0,127);await z(100);out.top=cur()===ids()[0];
      return JSON.stringify(out)})()`));
    check(r.noCursor === null, 'LOAD senza cursore: niente caricato');
    check(r.third, 'browse avanti di 3 scatti: terzo brano evidenziato');
    check(r.back, 'browse indietro: secondo brano');
    check(r.otherPort, 'un altro controller non muove il cursore');
    check(r.loadedB, 'LOAD B carica il brano evidenziato');
    check(r.top, 'browse oltre l\'inizio: resta sul primo');
    // bridge: due LOAD MIDI dello stesso deck ravvicinati -> solo il primo va al motore (qui: un solo errore "non collegato")
    const errs = await new Promise(res => {
      const ws = new WS(`ws://127.0.0.1:${p.port}`); let n = 0;
      ws.on('message', d => { try { if (JSON.parse(d).type === 'audio_error') n++; } catch { /* altro */ } });
      ws.on('open', async () => {
        const load = { type: 'audio', cmd: 'deck.load', deck: 'A', track: 'x', via: 'midi' };
        ws.send(JSON.stringify(load)); ws.send(JSON.stringify(load));
        await sleep(300); ws.send(JSON.stringify({ ...load, deck: 'B' }));
        await sleep(1000); ws.send(JSON.stringify(load));
        await sleep(400); ws.close(); res(n);
      });
    });
    check(errs === 3, `bridge: LOAD MIDI doppio scartato (${errs} arrivati al motore su 4, attesi 3)`);
    check(!p.problems.length, `nessun errore nella pagina ${p.problems.join(' ').slice(0, 200)}`);
  } finally { p.close(); fs.rmSync(tmpCache, { recursive: true, force: true }); }
  if (fail.length) { console.error(`audio-partymix-browse: ${fail.length} errori`); process.exit(1); }
})().catch(e => { console.error(e); process.exit(1); });
