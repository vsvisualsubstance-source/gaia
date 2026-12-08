'use strict';
// Modalita' LiveShow dell'avviatore (8/12/2026, come _set_liveshow dell'agent di touring/OPS): durante
// uno show la macchina tiene accesi solo i servizi che servono. Configurazione in host.json, per
// macchina in {data}/host.local.json:
//   "liveshow": { "stop": [servizi dell'avviatore], "close": [programmi, percorso completo dell'exe],
//                 "docker": [container] }
// Accesa: spegne i servizi accesi della lista, chiude i programmi (solo quelli con quel percorso
// esatto) e ferma i container. Spenta: rimette solo quello che aveva spento lei (i programmi
// rilanciati con la loro riga di comando). Stato in {data}/host.liveshow.json: resta dopo un riavvio.
const fs = require('fs');
const path = require('path');
const { execFile, spawn } = require('child_process');

const run = (cmd, args, timeout = 60000) => new Promise(resolve =>
  execFile(cmd, args, { windowsHide: true, timeout }, (err, out, errOut) => resolve({ ok: !err, out: String(out || errOut || (err && err.message) || '').trim() })));

const docker = {
  running: async c => { const r = await run('docker', ['inspect', '-f', '{{.State.Running}}', c], 20000); return r.ok && r.out === 'true'; },
  stop: c => run('docker', ['stop', c]),
  start: c => run('docker', ['start', c]),
};

// processi con quell'eseguibile (percorso completo, maiuscole indifferenti): [{pid, cmdline}]
const procs = {
  find: exe => {
    if (process.platform !== 'win32') return Promise.resolve([]);
    const ps = `Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and $_.ExecutablePath.ToLower() -eq $env:GAIA_EXE.ToLower() } | ForEach-Object { "$($_.ProcessId)\`t$($_.CommandLine)" }`;
    return new Promise(resolve => execFile('powershell', ['-NoProfile', '-NonInteractive', '-Command', ps],
      { windowsHide: true, timeout: 20000, env: { ...process.env, GAIA_EXE: exe } },
      (err, out) => resolve(err ? [] : String(out).split(/\r?\n/).filter(Boolean).map(l => { const [pid, ...c] = l.split('\t'); return { pid: +pid, cmdline: c.join('\t') }; }).filter(p => p.pid && p.pid !== process.pid))));
  },
  kill: pid => run('taskkill', ['/PID', String(pid), '/T', '/F'], 20000),
  launch: cmdline => { const c = spawn(cmdline, { shell: true, detached: true, stdio: 'ignore', windowsHide: true }); c.on('error', () => {}); c.unref(); },
};

class LiveShow {
  constructor({ conf = {}, sup, file, log = () => {}, dockerOps = docker, procOps = procs }) {
    this.stopList = (conf.stop || []).filter(n => sup.services.has(n));
    this.closeList = (conf.close || []).filter(p => typeof p === 'string' && path.isAbsolute(p));
    this.dockerList = (conf.docker || []).filter(c => typeof c === 'string' && /^[\w.-]+$/.test(c));
    Object.assign(this, { sup, file, log, dockerOps, procOps });
    this.state = { on: false };
    try { this.state = JSON.parse(fs.readFileSync(file, 'utf8')); } catch { /* spenta */ }
    this.busy = Promise.resolve();
  }

  save() {
    try { fs.mkdirSync(path.dirname(this.file), { recursive: true }); fs.writeFileSync(this.file, JSON.stringify(this.state, null, 2)); }
    catch (e) { this.log(`liveshow: stato non salvato (${e.message})`); }
  }

  status() {
    const s = this.state;
    return { on: !!s.on, since: s.since || null, stopped: s.stopped || [], closed: (s.closed || []).map(c => c.exe),
      docker_stopped: s.docker_stopped || [], stop: this.stopList, close: this.closeList, docker: this.dockerList };
  }

  // prima di startAll: con LiveShow accesa i servizi spenti da lei restano spenti
  applyBeforeStart() {
    if (!this.state.on) return;
    for (const n of this.state.stopped || []) if (this.sup.services.has(n)) this.sup.get(n).enabled = false;
    this.log(`liveshow: accesa dal ${this.state.since}`);
  }

  // dopo l'avvio: i container ripartiti con Docker si rifermano
  async afterStart() {
    if (!this.state.on) return;
    for (const c of this.state.docker_stopped || []) if (await this.dockerOps.running(c)) await this.dockerOps.stop(c);
  }

  set(on) {
    const job = this.busy.then(() => (on ? this.turnOn() : this.turnOff()));
    this.busy = job.catch(() => {});
    return job;
  }

  async turnOn() {
    const was = this.state.on ? this.state : {};
    const stopped = [...(was.stopped || [])], closed = [...(was.closed || [])], dstopped = [...(was.docker_stopped || [])];
    for (const n of this.stopList) {
      const s = this.sup.get(n);
      if (s.enabled && !stopped.includes(n)) stopped.push(n);
      if (s.enabled || s.child) { this.log(`liveshow: spengo ${n}`); await this.sup.action('disable', n); }
    }
    this.state = { on: true, since: was.since || new Date(Date.now() - new Date().getTimezoneOffset() * 60000).toISOString().slice(0, 19), stopped, closed, docker_stopped: dstopped };
    this.save();
    for (const exe of this.closeList) {
      for (const p of await this.procOps.find(exe)) {
        this.log(`liveshow: chiudo ${exe} (pid ${p.pid})`);
        await this.procOps.kill(p.pid);
        // si rilancia una volta sola per programma, con la prima riga di comando vista
        if (!closed.some(c => c.exe.toLowerCase() === exe.toLowerCase())) closed.push({ exe, cmdline: p.cmdline || `"${exe}"` });
      }
    }
    for (const c of this.dockerList) {
      if (!(await this.dockerOps.running(c))) continue;
      const r = await this.dockerOps.stop(c);
      this.log(`liveshow: docker stop ${c}: ${r.ok ? 'ok' : r.out}`);
      if (r.ok && !dstopped.includes(c)) dstopped.push(c);
    }
    this.save();
    this.log(`liveshow: ACCESA (servizi ${stopped.join(', ') || '-'}; programmi ${closed.map(c => path.basename(c.exe)).join(', ') || '-'}; container ${dstopped.join(', ') || '-'})`);
    return this.status();
  }

  async turnOff() {
    const was = this.state.on ? this.state : {};
    this.state = { on: false };
    this.save();
    for (const c of was.docker_stopped || []) { const r = await this.dockerOps.start(c); this.log(`liveshow: docker start ${c}: ${r.ok ? 'ok' : r.out}`); }
    for (const c of was.closed || []) {
      if ((await this.procOps.find(c.exe)).length) continue;   // gia' riaperto a mano
      this.log(`liveshow: riapro ${c.exe}`);
      this.procOps.launch(c.cmdline);
    }
    for (const n of was.stopped || []) if (this.sup.services.has(n)) { this.log(`liveshow: riaccendo ${n}`); await this.sup.action('enable', n); }
    this.log('liveshow: SPENTA');
    return this.status();
  }
}

module.exports = { LiveShow, procs, docker };
