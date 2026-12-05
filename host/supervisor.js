'use strict';
// Servizi di una macchina Gaia Show (5/12/2026): li avvia, li riavvia se cadono (attesa che cresce
// fino a 30 s, si azzera dopo un minuto in piedi), scrive l'uscita in logs/<nome>.log (5 MB, poi
// .1). Prima di avviare un servizio chiude i processi rimasti da un avviatore di prima con la stessa
// riga di comando (la "firma": percorso completo dell'eseguibile o dello script, quindi solo quelli di
// questa installazione).
const fs = require('fs');
const path = require('path');
const { spawn, execFile } = require('child_process');

const LOG_MAX = 5 * 1024 * 1024;
const BACKOFF_MAX = 30000, STABLE_MS = 60000;

// processi con tutti i pezzi della firma nella riga di comando (Windows: CIM; altrove nessuno)
function findByCommandLine(sig) {
  if (process.platform !== 'win32' || !sig?.length) return Promise.resolve([]);
  const ps = `$s = $env:GAIA_SIG.ToLower().Split([char]10); Get-CimInstance Win32_Process | Where-Object { $c = $_.CommandLine; $c -and -not ($s | Where-Object { -not $c.ToLower().Contains($_) }) } | ForEach-Object { $_.ProcessId }`;
  return new Promise(resolve => {
    execFile('powershell', ['-NoProfile', '-NonInteractive', '-Command', ps], { windowsHide: true, timeout: 20000, env: { ...process.env, GAIA_SIG: sig.join('\n') } },
      (err, out) => resolve(err ? [] : String(out).split(/\s+/).map(Number).filter(p => p && p !== process.pid)));
  });
}

function killTree(pid) {
  return new Promise(resolve => {
    if (process.platform === 'win32') execFile('taskkill', ['/PID', String(pid), '/T', '/F'], { windowsHide: true }, () => resolve());
    else { try { process.kill(pid, 'SIGTERM'); } catch { /* gia' chiuso */ } resolve(); }
  });
}

class Service {
  constructor(name, def, { logDir, log, find = findByCommandLine, kill = killTree }) {
    Object.assign(this, { name, def, logDir, log, find, kill });
    this.child = null;
    this.enabled = def.enabled !== false;
    this.restarts = 0;
    this.backoff = 1000;
    this.timer = null;
    this.startedAt = 0;
    this.lastExit = null;
    this.stopping = false;
  }

  // firma: i pezzi dati, o il percorso completo dello script (node x.js) o dell'eseguibile
  get sig() {
    if (this.def.signature) return [].concat(this.def.signature);
    const script = this.def.args?.find(a => path.isAbsolute(a) && /\.(c?js|py)$/i.test(a));
    return [script || this.def.cmd];
  }

  status() {
    return { name: this.name, enabled: this.enabled, running: !!this.child, pid: this.child?.pid || null,
      since: this.child ? new Date(this.startedAt).toISOString() : null, restarts: this.restarts, lastExit: this.lastExit, missing: this.missing() };
  }

  // file che devono esserci (eseguibile, GStreamer...): senza, il servizio resta spento
  missing() {
    return [this.def.cmd, ...(this.def.needs || [])].filter(f => path.isAbsolute(f) && !fs.existsSync(f));
  }

  logStream() {
    fs.mkdirSync(this.logDir, { recursive: true });
    const f = path.join(this.logDir, this.name + '.log');
    try { if (fs.statSync(f).size > LOG_MAX) fs.renameSync(f, f + '.1'); } catch { /* nuovo */ }
    return fs.createWriteStream(f, { flags: 'a' });
  }

  async start() {
    clearTimeout(this.timer);
    this.timer = null;
    if (this.child || !this.enabled) return;
    const miss = this.missing();
    if (miss.length) {
      this.lastExit = 'manca ' + miss.join(', ');
      this.log(`${this.name}: non parte, manca ${miss.join(', ')}`);
      return;
    }
    this.stopping = false;
    for (const pid of await this.find(this.sig)) {
      this.log(`${this.name}: chiudo il processo rimasto ${pid}`);
      await this.kill(pid);
    }
    if (this.child || !this.enabled) return;
    const out = this.logStream();
    out.write(`\n=== ${new Date().toISOString()} avvio: ${this.def.cmd} ${(this.def.args || []).join(' ')}\n`);
    let child;
    try {
      child = spawn(this.def.cmd, this.def.args || [], { cwd: this.def.cwd, env: { ...process.env, ...(this.def.env || {}) }, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    } catch (e) {
      out.end(`=== non avviato: ${e.message}\n`);
      return this.exited(null, e.message);
    }
    this.child = child;
    this.startedAt = Date.now();
    child.stdout.pipe(out, { end: false });
    child.stderr.pipe(out, { end: false });
    child.once('error', e => { out.write(`=== errore: ${e.message}\n`); });
    child.once('close', (code, signal) => {
      out.end(`=== ${new Date().toISOString()} uscito: ${signal || code}\n`);
      if (this.child === child) this.exited(code, signal);
    });
    this.log(`${this.name}: avviato (pid ${child.pid})`);
  }

  exited(code, signal) {
    const up = this.startedAt ? Date.now() - this.startedAt : 0;
    this.child = null;
    this.lastExit = signal ? String(signal) : `codice ${code}`;
    if (this.stopping || !this.enabled) return;
    if (up > STABLE_MS) this.backoff = 1000;
    this.restarts++;
    this.log(`${this.name}: caduto (${this.lastExit}), riavvio fra ${this.backoff / 1000} s`);
    this.timer = setTimeout(() => this.start(), this.backoff);
    this.backoff = Math.min(this.backoff * 2, BACKOFF_MAX);
  }

  async stop() {
    clearTimeout(this.timer);
    this.timer = null;
    this.stopping = true;
    const c = this.child;
    if (!c) return;
    const gone = new Promise(resolve => c.once('close', resolve));
    await this.kill(c.pid);
    await Promise.race([gone, new Promise(r => setTimeout(r, 5000))]);
    this.child = null;
  }
}

class Supervisor {
  constructor(defs, opts) {
    this.services = new Map(Object.entries(defs).map(([n, d]) => [n, new Service(n, d, opts)]));
  }
  get(name) {
    const s = this.services.get(name);
    if (!s) throw new Error('servizio sconosciuto: ' + name);
    return s;
  }
  status() { return [...this.services.values()].map(s => s.status()); }
  async startAll() { for (const s of this.services.values()) await s.start(); }
  async stopAll() { await Promise.all([...this.services.values()].map(s => s.stop())); }
  async action(action, name) {
    const s = this.get(name);
    if (action === 'restart') { await s.stop(); s.enabled = true; s.backoff = 1000; await s.start(); }
    else if (action === 'enable') { s.enabled = true; s.backoff = 1000; await s.start(); }
    else if (action === 'disable') { s.enabled = false; await s.stop(); }
    else throw new Error('azione sconosciuta: ' + action);
    return s.status();
  }
}

module.exports = { Supervisor, Service, findByCommandLine, killTree };
