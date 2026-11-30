#!/usr/bin/env node
'use strict';
// Plancia in una finestra Chrome dedicata (prova del 30/11 prima di un'app Electron).
//
//   node tools/regia-chrome.js            finestra "app" (senza schede e barra degli indirizzi)
//   node tools/regia-chrome.js --kiosk    schermo intero, si esce con Alt+F4
//   node tools/regia-chrome.js --url http://192.168.1.240:8080/?profilo=ops
// Senza --url: http://localhost:8080/?profilo=ops (la Plancia sulla stessa macchina del bridge;
// il profilo ops la collega a Gaia, il profilo Chrome separato non ha le impostazioni del browser).
//
// - Profilo Chrome separato (%LOCALAPPDATA%\GaiaPlancia\chrome): sempre un'istanza nuova, quindi
//   i flag valgono anche se il Chrome di tutti i giorni e' gia' aperto.
// - Niente rallentamento quando la finestra e' dietro o ridotta a icona: senza questi flag
//   Chrome fa girare i timer una volta al secondo e la Plancia segue l'orologio con ~1 s di ritardo.
// - Controllo ogni 5 s via DevTools (solo 127.0.0.1): pagina andata in crash o ferma per
//   15 s -> ricaricata. Chrome chiuso per un crash -> riaperto. Chiuso a mano (Alt+F4, X) -> fine.
const { spawn } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
const http = require('http');
const WebSocket = require('ws');

const arg = (name, def) => { const i = process.argv.indexOf(name); return i > 0 ? process.argv[i + 1] : def; };
const KIOSK = process.argv.includes('--kiosk');
const URL_ = arg('--url', process.env.PLANCIA_URL || 'http://localhost:8080/?profilo=ops');
const PORT = +arg('--debug-port', 9333);
const PROFILE = path.join(process.env.LOCALAPPDATA || os.tmpdir(), 'GaiaPlancia', 'chrome');
const CHROME = [process.env.PLANCIA_CHROME,
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe'].find(p => p && fs.existsSync(p));
const LOG = path.join(__dirname, '..', 'regia-chrome.log');
const log = m => { const line = `${new Date().toISOString()} ${m}`; console.log(line); try { fs.appendFileSync(LOG, line + '\n'); } catch { /* niente log */ } };

if (!CHROME) { log('Chrome/Edge non trovato (PLANCIA_CHROME=percorso)'); process.exit(1); }
fs.mkdirSync(PROFILE, { recursive: true });

const FLAGS = [
  `--user-data-dir=${PROFILE}`, `--remote-debugging-port=${PORT}`, '--remote-debugging-address=127.0.0.1',
  '--no-first-run', '--no-default-browser-check', '--disable-session-crashed-bubble', '--disable-infobars',
  // mai rallentata in secondo piano
  '--disable-background-timer-throttling', '--disable-renderer-backgrounding', '--disable-backgrounding-occluded-windows',
  '--disable-features=CalculateNativeWinOcclusion,IntensiveWakeUpThrottling',
  // audio e video della Console e del Render senza dover toccare prima la pagina
  '--autoplay-policy=no-user-gesture-required',
  KIOSK ? '--kiosk' : '--start-maximized', KIOSK ? URL_ : `--app=${URL_}`,
];

const getJson = p => new Promise((res, rej) => {
  const r = http.get({ host: '127.0.0.1', port: PORT, path: p, timeout: 3000 }, s => { let b = ''; s.on('data', d => b += d); s.on('end', () => { try { res(JSON.parse(b)); } catch (e) { rej(e); } }); });
  r.on('timeout', () => r.destroy(new Error('timeout'))); r.on('error', rej);
});

let chrome = null, stopping = false, watch = null, restarts = 0;
function launch() {
  log(`apro ${path.basename(CHROME)} ${KIOSK ? 'kiosk' : 'app'} su ${URL_}`);
  const started = Date.now();
  chrome = spawn(CHROME, FLAGS, { stdio: 'ignore' });
  chrome.on('exit', code => {
    clearInterval(watch); watch = null;
    if (stopping) return process.exit(0);
    // chiusura normale (X, Alt+F4) = codice 0: la Plancia l'ha chiusa qualcuno, non la riapro
    if (code === 0) { log('Chrome chiuso a mano: fine'); return process.exit(0); }
    restarts++;
    const wait = Date.now() - started < 10000 ? 5000 : 1000;   // se cade subito, non in un giro stretto
    log(`Chrome uscito (codice ${code}): lo riapro tra ${wait / 1000} s (riavvio ${restarts})`);
    setTimeout(launch, wait);
  });
  setTimeout(startWatch, 4000);
}

// controllo della pagina: crash del renderer o pagina ferma -> ricarica
function startWatch() {
  let ws = null, id = 0, pending = new Map(), misses = 0;
  const call = (method, params = {}) => new Promise((res, rej) => {
    if (!ws || ws.readyState !== 1) return rej(new Error('non collegato'));
    const n = ++id; pending.set(n, { res, rej }); ws.send(JSON.stringify({ id: n, method, params }));
    setTimeout(() => { if (pending.delete(n)) rej(new Error('nessuna risposta')); }, 5000);
  });
  const attach = async () => {
    try {
      const page = (await getJson('/json/list')).find(t => t.type === 'page' && t.url.startsWith(new URL(URL_).origin));
      if (!page) return;
      ws = new WebSocket(page.webSocketDebuggerUrl);
      ws.on('message', d => {
        const m = JSON.parse(d);
        if (m.id && pending.has(m.id)) { const p = pending.get(m.id); pending.delete(m.id); m.error ? p.rej(new Error(m.error.message)) : p.res(m.result); }
        if (m.method === 'Inspector.targetCrashed') { log('pagina andata in crash: ricarico'); reload(); }
      });
      ws.on('close', () => { ws = null; });
      await new Promise(r => ws.once('open', r));
      await call('Inspector.enable');
    } catch { ws = null; }
  };
  const reload = async () => {
    misses = 0;
    try { await call('Page.reload', { ignoreCache: true }); } catch {
      // DevTools non risponde neanche lui: riapro Chrome da capo
      log('ricarica non riuscita: riapro Chrome'); try { chrome.kill(); } catch { /* gia' chiuso */ }
    }
  };
  watch = setInterval(async () => {
    if (!ws) return attach();
    try { const r = await call('Runtime.evaluate', { expression: '1', timeout: 4000 }); if (r) misses = 0; }
    catch (e) { misses++; if (misses >= 3) { log(`pagina ferma da ~15 s (${e.message}): ricarico`); reload(); } }
  }, 5000);
}

for (const sig of ['SIGINT', 'SIGTERM']) process.on(sig, () => { stopping = true; try { chrome.kill(); } catch { /* niente */ } setTimeout(() => process.exit(0), 1500); });
launch();
