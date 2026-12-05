'use strict';
// Avviatore di una macchina Gaia Show (5/12/2026): broker MQTT, bridge della Plancia e motori audio e
// video, in background, da soli all'accesso a Windows (l'installazione lo mette in esecuzione
// automatica). Le app Show, Console e Regia si aprono dalle icone e trovano tutto acceso.
//
//   node host.js                  avvia tutto (host.json + <data>/host.local.json)
//   http://127.0.0.1:8797/        stato dei servizi; POST /service {action: restart|enable|disable, name}
//                                 POST /quit ferma tutto (disinstallazione, aggiornamento)
//
// Variabili per le prove: GAIA_HOST_ROOT (cartella dell'installazione), GAIA_HOST_DATA, GAIA_HOST_CONFIG.
const fs = require('fs');
const os = require('os');
const path = require('path');
const http = require('http');
const { startBroker } = require('./broker');
const { Supervisor } = require('./supervisor');

const ROOT = path.resolve(process.env.GAIA_HOST_ROOT || path.join(__dirname, '..'));
const DATA = path.resolve(process.env.GAIA_HOST_DATA || path.join(ROOT, 'data'));
const CONFIG = process.env.GAIA_HOST_CONFIG || path.join(__dirname, 'host.json');
const LOGS = path.join(ROOT, 'logs');

// cartella bin di GStreamer: quella dell'installazione, poi quelle dell'installatore ufficiale
function gstreamerBin(root = ROOT) {
  const c = [path.join(root, 'gstreamer', 'bin'),
    process.env.GSTREAMER_1_0_ROOT_MSVC_X86_64 && path.join(process.env.GSTREAMER_1_0_ROOT_MSVC_X86_64, 'bin'),
    process.env.LOCALAPPDATA && path.join(process.env.LOCALAPPDATA, 'Programs', 'gstreamer', '1.0', 'msvc_x86_64', 'bin'),
    'C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\bin'].filter(Boolean);
  // nessuna: quella dell'installazione, che risulta mancante (il video non parte e lo dice)
  return c.find(d => fs.existsSync(path.join(d, 'gst-launch-1.0.exe')) || fs.existsSync(path.join(d, 'gstreamer-1.0-0.dll'))) || c[0];
}

const readJson = f => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch (e) { if (e.code !== 'ENOENT') throw new Error(`${f}: ${e.message}`); return {}; } };

// configurazione: host.json, poi host.local.json di questa macchina campo per campo
function loadConfig({ config = CONFIG, data = DATA, root = ROOT } = {}) {
  const base = readJson(config), local = readJson(path.join(data, 'host.local.json'));
  const id = String(local.id || base.id || os.hostname()).toLowerCase().replace(/[^a-z0-9-]+/g, '-');
  const vars = { root, node: process.execPath, id, gst: gstreamerBin(root), data, PATH: process.env.PATH || '' };
  const fill = v => typeof v === 'string' ? v.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? vars[k] : m))
    : Array.isArray(v) ? v.map(fill) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, fill(x)])) : v;
  const env = { ...base.env, ...local.env };
  const services = {};
  for (const name of Object.keys({ ...base.services, ...local.services })) {
    const d = { ...base.services?.[name], ...local.services?.[name] };
    if (!d.cmd || name.startsWith('_')) continue;
    services[name] = fill({ ...d, env: { ...env, ...d.env } });
  }
  return { id, root, data, control: { ...base.control, ...local.control }, broker: local.broker === false ? false : { ...base.broker, ...local.broker }, services, gst: vars.gst };
}

async function main() {
  const cfg = loadConfig();
  fs.mkdirSync(LOGS, { recursive: true });
  const logFile = fs.createWriteStream(path.join(LOGS, 'host.log'), { flags: 'a' });
  const log = m => { const line = `${new Date().toISOString()} ${m}`; logFile.write(line + '\n'); try { console.log(line); } catch { /* nessuna console */ } };

  // la porta di controllo fa anche da "uno solo": se e' occupata un avviatore c'e' gia'
  const ctl = http.createServer();
  try {
    await new Promise((resolve, reject) => { ctl.once('error', reject); ctl.listen(cfg.control.port ?? 8797, cfg.control.host || '127.0.0.1', resolve); });
  } catch (e) {
    log(`avviatore gia' acceso (porta di controllo ${cfg.control.port}: ${e.code}), esco`);
    process.exit(0);
  }
  log(`avvio ${cfg.id} da ${cfg.root} (GStreamer: ${cfg.gst})`);

  const broker = cfg.broker ? await startBroker({ ...cfg.broker, log }) : null;
  const sup = new Supervisor(cfg.services, { logDir: LOGS, log });

  let quitting = false;
  const quit = async why => {
    if (quitting) return;
    quitting = true;
    log(`fermo tutto (${why})`);
    await sup.stopAll();
    await broker?.close();
    ctl.close();
    logFile.end(() => process.exit(0));
  };

  ctl.on('request', (req, res) => {
    const reply = (code, o) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(o)); };
    const url = req.url.split('?')[0];
    if (req.method === 'GET' && url === '/status') {
      return reply(200, { ok: true, id: cfg.id, root: cfg.root, broker: broker && { own: broker.own, tcp: broker.tcp, ws: broker.ws, clients: broker.clients?.() ?? null }, services: sup.status() });
    }
    if (req.method === 'GET' && url === '/') {
      res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
      return res.end(PAGE);
    }
    if (req.method === 'POST' && (url === '/service' || url === '/quit')) {
      // solo da questa macchina e non da una pagina di un altro sito
      if (req.headers.origin && !/^https?:\/\/(127\.0\.0\.1|localhost)(:\d+)?$/.test(req.headers.origin)) return reply(403, { ok: false, error: 'origine non ammessa' });
      let body = '';
      req.on('data', c => { body += c; if (body.length > 4096) req.destroy(); });
      req.on('end', async () => {
        if (url === '/quit') { reply(200, { ok: true }); return quit('richiesta'); }
        try {
          const j = JSON.parse(body || '{}');
          reply(200, { ok: true, service: await sup.action(j.action, j.name) });
        } catch (e) { reply(400, { ok: false, error: e.message }); }
      });
      return;
    }
    reply(404, { ok: false, error: 'non trovato' });
  });

  for (const sig of ['SIGINT', 'SIGTERM', 'SIGBREAK']) process.on(sig, () => quit(sig));
  await sup.startAll();
  log('servizi: ' + sup.status().map(s => `${s.name} ${s.running ? 'acceso' : s.enabled ? 'NON partito' : 'spento'}`).join(', '));
}

const PAGE = `<!doctype html><meta charset="utf-8"><title>Gaia Show - servizi</title>
<style>body{font:14px system-ui;background:#0b0d10;color:#dde;margin:24px}table{border-collapse:collapse}td,th{padding:6px 12px;border-bottom:1px solid #222;text-align:left}
.ok{color:#4fd18b}.no{color:#ff6b5e}.dim{color:#778}button{background:#1b2230;color:#dde;border:1px solid #334;border-radius:4px;padding:4px 10px;cursor:pointer}</style>
<h2 id=t>Gaia Show</h2><p id=b class=dim></p><table id=s></table>
<script>
async function act(a,n){await fetch('/service',{method:'POST',body:JSON.stringify({action:a,name:n})});load()}
async function load(){const j=await (await fetch('/status')).json();t.textContent='Gaia Show · '+j.id;
b.textContent=j.broker?(j.broker.own?'Broker MQTT '+j.broker.tcp+(j.broker.ws?' · WebSocket '+j.broker.ws:''):'Broker MQTT: quello gia\\' acceso su '+j.broker.tcp):'Broker MQTT: spento';
s.innerHTML='<tr><th>servizio<th>stato<th>riavvii<th>ultima uscita<th>';
for(const x of j.services){const r=s.insertRow();const st=x.running?'<span class=ok>acceso</span> · pid '+x.pid:x.missing.length?'<span class=no>manca '+x.missing.join(', ')+'</span>':x.enabled?'<span class=no>giù</span>':'<span class=dim>spento</span>';
r.innerHTML='<td>'+x.name+'<td>'+st+'<td>'+x.restarts+'<td class=dim>'+(x.lastExit||'')+'<td>';
const c=r.cells[4];for(const a of x.enabled?['restart','disable']:['enable']){const k=document.createElement('button');k.textContent={restart:'riavvia',disable:'spegni',enable:'accendi'}[a];k.onclick=()=>act(a,x.name);c.append(k,' ')}}}
load();setInterval(load,2000)</script>`;

if (require.main === module) main().catch(e => { console.error(e); process.exit(1); });

module.exports = { loadConfig, gstreamerBin };
