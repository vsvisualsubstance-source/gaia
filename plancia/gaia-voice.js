'use strict';
// Voce di Gaia nella Plancia (24/12/2026): Piper sul PC della Plancia, la stessa voce del Core
// (it_IT-paola-medium, Core: say.sh). Piper resta acceso (--json-input: una riga {text, output_file}
// per frase, stampa il percorso quando il wav e' pronto): niente 2 s di caricamento a ogni frase.
// Programma e voce in tools/piper (non nel repo: .gitignore). Le frasi vanno una alla volta.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

const DIR = process.env.GAIA_PIPER_DIR || path.join(__dirname, '..', 'tools', 'piper');
const EXE = process.env.GAIA_PIPER_EXE || path.join(DIR, process.platform === 'win32' ? 'piper.exe' : 'piper');
const MODEL = process.env.GAIA_PIPER_MODEL || path.join(DIR, 'it_IT-paola-medium.onnx');
const TEXT_MAX = 1200;
const TIMEOUT_MS = 30000;

// testo da dire: senza markup, link, emoji e spazi doppi
function clean(text) {
  return String(text || '')
    .replace(/<[^>]*>/g, ' ')
    .replace(/https?:\/\/\S+/g, ' ')
    .replace(/[*_`#~|>]+/g, ' ')
    .replace(/[\u{1F000}-\u{1FAFF}\u{2600}-\u{27BF}\u{FE0F}\u{200D}]/gu, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, TEXT_MAX);
}

class Voice {
  constructor({ exe = EXE, model = MODEL, outDir = path.join(os.tmpdir(), 'gaia-voce'), spawnFn = spawn } = {}) {
    Object.assign(this, { exe, model, outDir, spawnFn });
    this.proc = null; this.buf = ''; this.queue = []; this.cur = null; this.n = 0;
  }

  available() { return fs.existsSync(this.exe) && fs.existsSync(this.model); }

  info() { return { available: this.available(), exe: this.exe, model: path.basename(this.model), running: !!this.proc }; }

  start() {
    if (this.proc) return;
    fs.mkdirSync(this.outDir, { recursive: true });
    const p = this.spawnFn(this.exe, ['-m', this.model, '--json-input'], { cwd: path.dirname(this.exe), windowsHide: true, stdio: ['pipe', 'pipe', 'pipe'] });
    this.proc = p;
    p.stdout.setEncoding('utf8');
    p.stdout.on('data', d => {
      this.buf += d;
      let i;
      while ((i = this.buf.indexOf('\n')) >= 0) {
        const line = this.buf.slice(0, i).trim(); this.buf = this.buf.slice(i + 1);
        if (line && this.cur) this.finish(null);
      }
    });
    p.stderr.on('data', () => { /* log di piper: non servono */ });
    const dead = msg => {
      if (this.proc !== p) return;
      this.proc = null; this.buf = '';
      if (this.cur) this.finish(new Error(msg));
      for (const job of this.queue.splice(0)) job.reject(new Error(msg));
    };
    p.on('error', e => dead('Piper non parte: ' + e.message));
    p.on('exit', code => dead(`Piper si è fermato (${code})`));
  }

  // una frase -> Buffer wav
  say(text) {
    const t = clean(text);
    if (!t) return Promise.reject(new Error('niente da dire'));
    if (!this.available()) return Promise.reject(new Error(`Piper o la voce mancano in ${path.dirname(this.exe)}`));
    return new Promise((resolve, reject) => { this.queue.push({ text: t, resolve, reject }); this.next(); });
  }

  next() {
    if (this.cur || !this.queue.length) return;
    try { this.start(); } catch (e) { for (const job of this.queue.splice(0)) job.reject(e); return; }
    const job = this.queue.shift();
    job.file = path.join(this.outDir, `voce-${process.pid}-${++this.n}.wav`);
    job.timer = setTimeout(() => {
      // bloccata: si riparte da capo alla prossima frase
      const p = this.proc; this.finish(new Error('Piper non ha risposto in 30 s'));
      if (p) { this.proc = null; try { p.kill(); } catch { /* gia' fermo */ } }
    }, TIMEOUT_MS);
    this.cur = job;
    this.proc.stdin.write(JSON.stringify({ text: job.text, output_file: job.file }) + '\n');
  }

  finish(err) {
    const job = this.cur; if (!job) return;
    this.cur = null; clearTimeout(job.timer);
    if (err) { fs.rm(job.file, { force: true }, () => {}); job.reject(err); }
    else fs.readFile(job.file, (e, buf) => { fs.rm(job.file, { force: true }, () => {}); e ? job.reject(e) : job.resolve(buf); });
    this.next();
  }

  stop() { const p = this.proc; this.proc = null; if (p) try { p.kill(); } catch { /* gia' fermo */ } }
}

module.exports = { Voice, clean, EXE, MODEL };
