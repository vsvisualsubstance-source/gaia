'use strict';
// Show da un'altra macchina (5/12/2026): una macchina con l'installazione Gaia Show prende i pacchetti
// esportati dalla Plancia che vive su un altro PC, dalla rete o da un file (chiavetta, cartella
// condivisa), e li mette nella sua cartella degli show; poi si caricano come sempre (/api/show/load).
//
// Rete: il bridge dell'altra macchina serve pacchetto e file copiati
//   GET /api/show/pkg?file=<nome>.gaiashow.json      il pacchetto
//   GET /api/show/files?file=<nome>.gaiashow.json    i file della cartella "<nome>-media": [{rel, size}]
//   GET /api/show/media?file=<nome>&rel=video/x.mp4  un file
// e questo li scarica (importRemote). File: importLocal copia il pacchetto e la cartella accanto.
const fs = require('fs');
const path = require('path');
const { pipeline } = require('stream/promises');
const { Readable } = require('stream');
const sp = require('./show-package');

const pkgName = n => {
  const b = path.basename(String(n || ''));
  if (!b.endsWith(sp.EXT) || b.length > 200) throw new Error('nome del pacchetto non valido');
  return b;
};

// file della cartella "-media" (percorsi relativi con /)
async function mediaFiles(file, dir = sp.DIR) {
  const root = sp.mediaDirOf(path.join(dir, pkgName(file)));
  const out = [];
  const walk = async (d, rel) => {
    let ents = [];
    try { ents = await fs.promises.readdir(d, { withFileTypes: true }); } catch { return; }
    for (const e of ents) {
      const r = rel ? rel + '/' + e.name : e.name;
      if (e.isDirectory()) await walk(path.join(d, e.name), r);
      else if (e.isFile()) out.push({ rel: r, size: (await fs.promises.stat(path.join(d, e.name))).size });
    }
  };
  await walk(root, '');
  return out;
}

// percorso di un file della cartella "-media", senza uscirne
function mediaPath(file, rel, dir = sp.DIR) {
  const root = sp.mediaDirOf(path.join(dir, pkgName(file)));
  const parts = String(rel || '').split('/').filter(Boolean);
  if (!parts.length || parts.some(p => p === '..' || p.includes('\\') || p.includes(':'))) throw new Error('percorso non valido');
  return path.join(root, ...parts);
}

// "192.168.1.5", "touring:8080", "http://x:8080/" -> "http://host:porta"
function baseUrl(from) {
  let s = String(from || '').trim().replace(/\/+$/, '');
  if (!s) throw new Error('indirizzo del PC con la Plancia mancante');
  if (!/^https?:\/\//.test(s)) s = 'http://' + s;
  const u = new URL(s);
  if (!u.port) u.port = '8080';
  return u.origin;
}

async function getJson(url, ms = 15000) {
  const r = await fetch(url, { signal: AbortSignal.timeout(ms) });
  if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
  return r.json();
}

async function remoteList(from) {
  const base = baseUrl(from);
  const j = await getJson(base + '/api/show/list');
  if (!j.ok) throw new Error(j.error || 'elenco non disponibile');
  return { from: base, shows: j.shows || [] };
}

// stato dell'importazione in corso (una alla volta)
let job = null;
const status = () => job ? { ...job } : { running: false };

async function download(url, dst, onBytes) {
  const r = await fetch(url, { signal: AbortSignal.timeout(30 * 60 * 1000) });
  if (!r.ok || !r.body) throw new Error(`${path.basename(dst)}: HTTP ${r.status}`);
  await fs.promises.mkdir(path.dirname(dst), { recursive: true });
  const tmp = dst + '.part';
  const src = Readable.fromWeb(r.body);
  src.on('data', c => onBytes(c.length));
  await pipeline(src, fs.createWriteStream(tmp));
  await fs.promises.rename(tmp, dst);
}

const sameSize = async (f, size) => { try { return (await fs.promises.stat(f)).size === size; } catch { return false; } };

// dalla rete: pacchetto e file nella cartella degli show di questa macchina. I file gia' presenti con
// la stessa misura non si riscaricano (si puo' rilanciare dopo un'interruzione)
// nuova importazione: lo stato parte subito, cosi' anche un errore prima di cominciare arriva a chi segue
function begin(from, file) {
  if (job?.running) throw new Error('importazione gia\' in corso');
  job = { running: true, from: String(from || ''), file: path.basename(String(file || '')), done: 0, total: 0, bytes: 0, totalBytes: 0, error: null };
}

async function importRemote(from, file, { dir = sp.DIR, onProgress = () => {} } = {}) {
  begin(from, file);
  const tick = () => onProgress(status());
  try {
    const base = baseUrl(from), name = pkgName(file);
    job.from = base;
    const files = (await getJson(`${base}/api/show/files?file=${encodeURIComponent(name)}`)).files || [];
    job.total = files.length + 1;
    job.totalBytes = files.reduce((a, f) => a + (f.size || 0), 0);
    tick();
    const mdir = sp.mediaDirOf(path.join(dir, name));
    let last = 0;
    for (const f of files) {
      const dst = mediaPath(name, f.rel, dir);
      if (!(await sameSize(dst, f.size))) {
        await download(`${base}/api/show/media?file=${encodeURIComponent(name)}&rel=${encodeURIComponent(f.rel)}`, dst, n => {
          job.bytes += n;
          if (Date.now() - last > 500) { last = Date.now(); tick(); }
        });
      } else job.bytes += f.size || 0;
      job.done++;
      tick();
    }
    // il pacchetto per ultimo: compare nell'elenco solo quando i file ci sono tutti
    await fs.promises.mkdir(dir, { recursive: true });
    await download(`${base}/api/show/pkg?file=${encodeURIComponent(name)}`, path.join(dir, name), () => {});
    job.done++;
    job.running = false;
    tick();
    return { file: name, files: files.length, mediaDir: files.length ? mdir : null };
  } catch (e) {
    job.running = false;
    job.error = e.message;
    tick();
    throw e;
  }
}

// da un file (chiavetta, cartella condivisa): il pacchetto e la cartella "-media" accanto
async function importLocal(src, { dir = sp.DIR, onProgress = () => {} } = {}) {
  begin(path.dirname(String(src || '')), src);
  const tick = () => onProgress(status());
  try {
    if (!src) throw new Error('file del pacchetto mancante');
    const file = path.resolve(String(src));
    const name = pkgName(file);
    let j;
    try { j = JSON.parse(await fs.promises.readFile(file, 'utf8')); } catch (e) { throw new Error(e.code === 'ENOENT' ? 'file non trovato: ' + file : 'non è un pacchetto show'); }
    if (!sp.validPackage(j)) throw new Error('non è un pacchetto show');
    // gia' nella cartella degli show: niente da copiare
    const same = path.resolve(path.dirname(file)).toLowerCase() === path.resolve(dir).toLowerCase();
    const files = same ? [] : await mediaFiles(name, path.dirname(file));
    const srcMedia = sp.mediaDirOf(file);
    Object.assign(job, { total: files.length + 1, totalBytes: files.reduce((a, f) => a + f.size, 0) });
    tick();
    for (const f of files) {
      const dst = mediaPath(name, f.rel, dir);
      if (!(await sameSize(dst, f.size))) {
        await fs.promises.mkdir(path.dirname(dst), { recursive: true });
        await fs.promises.copyFile(path.join(srcMedia, ...f.rel.split('/')), dst + '.part');
        await fs.promises.rename(dst + '.part', dst);
      }
      job.bytes += f.size;
      job.done++;
      tick();
    }
    await fs.promises.mkdir(dir, { recursive: true });
    if (!same) await fs.promises.copyFile(file, path.join(dir, name));
    job.done++;
    job.running = false;
    tick();
    return { file: name, files: files.length, mediaDir: files.length ? sp.mediaDirOf(path.join(dir, name)) : null };
  } catch (e) {
    job.running = false;
    job.error = e.message;
    tick();
    throw e;
  }
}

module.exports = { mediaFiles, mediaPath, baseUrl, remoteList, importRemote, importLocal, status, pkgName };
