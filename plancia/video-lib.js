'use strict';
// Libreria video per Regia (plancia/regia, docs/regia.md): i file stanno in una cartella su disco
// (VIDEO_DIR, di default C:\gaia\media\video, sottocartelle comprese) e il bridge li serve con le
// richieste a pezzi (Range), cosi' il browser salta nel video senza scaricarlo tutto.
//   list()          -> [{ rel, name, folder, type, size, mtime }]  (rel con "/" come separatore)
//   resolve(rel)    -> percorso assoluto, solo dentro la cartella (niente "..")
//   serve(req,res,rel) risposta HTTP 200/206/404/416
//
// Cartelle in piu' (3/12/2026): dischi esterni o altre cartelle della macchina, come le cartelle
// musica della Console Audio. data/video-roots.json = {roots: [{path, name}]}. I loro file hanno come
// rel il percorso assoluto con "/" ("E:/Clip/a.mp4"): il motore video lo apre cosi' ("m:E:/..."), la
// Regia web lo chiede a /media/video/<rel>. Un disco staccato: la cartella resta, senza file.

const fs = require('fs');
const path = require('path');

const DIR = path.resolve(process.env.VIDEO_DIR || path.join(__dirname, '..', 'media', 'video'));
const TYPES = {
  mp4: 'video/mp4', m4v: 'video/mp4', mov: 'video/quicktime', qt: 'video/quicktime', webm: 'video/webm', mkv: 'video/x-matroska', ogv: 'video/ogg',
  png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', avif: 'image/avif', bmp: 'image/bmp'
};
const MAX_FILES = 5000, MAX_DEPTH = 6, MAX_ROOTS = 20;
const ROOTS_FILE = process.env.VIDEO_ROOTS_FILE || path.join(__dirname, 'data', 'video-roots.json');
const slash = p => p.split(path.sep).join('/');
const normDir = p => { let d = path.resolve(String(p || '')); if (/^[a-z]:/.test(d)) d = d[0].toUpperCase() + d.slice(1); return d; };
const isAbsRel = rel => /^[A-Za-z]:\//.test(rel) || rel.startsWith('//');

const typeOf = name => TYPES[(name.split('.').pop() || '').toLowerCase()] || null;

function cleanRoots(list, dir = DIR) {
  if (!Array.isArray(list) || list.length > MAX_ROOTS) throw new Error('cartelle video: elenco non valido');
  const seen = new Set([normDir(dir).toLowerCase()]), out = [];
  for (const r of list) {
    const p = String(r?.path || '').trim();
    if (!p || !path.isAbsolute(p) || p.length > 260) throw new Error('cartella non valida: ' + p);
    const d = normDir(p), k = d.toLowerCase();
    if (seen.has(k)) continue;
    seen.add(k);
    out.push({ path: d, name: String(r?.name || '').trim().slice(0, 60) || path.basename(d) || d });
  }
  return out;
}
async function roots(file = ROOTS_FILE) {
  try { return cleanRoots(JSON.parse(await fs.promises.readFile(file, 'utf8')).roots || []); } catch { return []; }
}
async function saveRoots(list, file = ROOTS_FILE) {
  const clean = cleanRoots(list);
  await fs.promises.mkdir(path.dirname(file), { recursive: true });
  await fs.promises.writeFile(file + '.tmp', JSON.stringify({ roots: clean }, null, 1));
  await fs.promises.rename(file + '.tmp', file);
  return clean;
}
// cartelle in piu' per resolve (sincrona): lette all'avvio, aggiornate a ogni list() e saveRoots()
let rootsCache = [];
roots().then(r => { rootsCache = r; });

/// file della cartella principale e delle cartelle in piu'. withRoots: torna {files, roots} con lo
/// stato di ogni cartella in piu' (online, quanti file)
async function list(dir = DIR, file = ROOTS_FILE, withRoots = false) {
  await fs.promises.mkdir(dir, { recursive: true });
  const out = [];
  async function walk(abs, rel, depth, ext) {
    let entries = [];
    try { entries = await fs.promises.readdir(abs, { withFileTypes: true }); } catch { return; }
    for (const e of entries) {
      if (out.length >= MAX_FILES || e.name.startsWith('.')) continue;
      const r = rel ? rel + '/' + e.name : e.name;
      if (e.isDirectory()) { if (depth < MAX_DEPTH) await walk(path.join(abs, e.name), r, depth + 1, ext); continue; }
      const type = typeOf(e.name);
      if (!e.isFile() || !type) continue;
      try {
        const st = await fs.promises.stat(path.join(abs, e.name));
        const item = { rel: r, name: e.name, folder: rel, type: type.startsWith('image/') ? 'image' : 'video', size: st.size, mtime: Math.round(st.mtimeMs) };
        // cartella in piu': rel = percorso assoluto, folder = nome della cartella e sottocartella
        if (ext) Object.assign(item, { rel: slash(path.join(abs, e.name)), folder: ext.name + (rel ? '/' + rel : ''), ext: true });
        out.push(item);
      } catch { /* sparito nel frattempo */ }
    }
  }
  await walk(dir, '', 0, null);
  const main = out.length;
  const rs = await roots(file);
  rootsCache = rs;
  const state = [];
  for (const r of rs) {
    let online = false;
    try { online = (await fs.promises.stat(r.path)).isDirectory(); } catch { /* disco staccato */ }
    const n0 = out.length;
    if (online) await walk(r.path, '', 0, r);
    state.push({ ...r, online, count: out.length - n0 });
  }
  const files = out.slice(0, main).sort((a, b) => a.rel.localeCompare(b.rel, 'it', { numeric: true }))
    .concat(out.slice(main).sort((a, b) => (a.folder + '/' + a.name).localeCompare(b.folder + '/' + b.name, 'it', { numeric: true })));
  return withRoots ? { files, roots: state } : files;
}

function resolve(rel, dir = DIR, extra = rootsCache) {
  if (typeof rel !== 'string' || !rel || rel.includes('\0')) return null;
  if (isAbsRel(rel)) {
    // file di una cartella in piu': solo dentro una di quelle scelte
    const abs = path.resolve(rel), k = abs.toLowerCase();
    if (!typeOf(abs) || !extra.some(r => k.startsWith(r.path.toLowerCase() + path.sep))) return null;
    return abs;
  }
  const abs = path.resolve(dir, ...rel.split('/'));
  if (!abs.startsWith(dir + path.sep) || !typeOf(abs)) return null;
  return abs;
}

function serve(req, res, rel, dir = DIR) {
  const file = resolve(rel, dir);
  const notFound = () => { res.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' }); res.end('File video non trovato'); };
  if (!file) return notFound();
  fs.stat(file, (err, st) => {
    if (err || !st.isFile()) return notFound();
    const size = st.size, m = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range || ''), ranged = !!(m && (m[1] || m[2]));
    let start = 0, end = size - 1;
    if (ranged) {
      start = m[1] ? +m[1] : Math.max(0, size - +m[2]);
      end = m[1] && m[2] ? Math.min(+m[2], size - 1) : size - 1;
      if (start > end || start >= size) { res.writeHead(416, { 'content-range': `bytes */${size}` }); res.end(); return; }
    }
    const head = { 'content-type': typeOf(file), 'content-length': end - start + 1, 'accept-ranges': 'bytes', 'cache-control': 'no-cache', 'last-modified': st.mtime.toUTCString() };
    res.writeHead(ranged ? 206 : 200, ranged ? { ...head, 'content-range': `bytes ${start}-${end}/${size}` } : head);
    if (req.method === 'HEAD') { res.end(); return; }
    fs.createReadStream(file, { start, end }).on('error', () => res.destroy()).pipe(res);
  });
}

/// sfoglia i dischi della macchina per scegliere video o cartelle (3/12): senza percorso i dischi
/// (lettere che esistono), con un percorso le sottocartelle e i video/immagini che contiene.
/// Solo nomi: i file si leggono solo dalle cartelle della libreria (resolve) o li apre il motore.
async function browse(p) {
  const MAX = 2000;
  if (!p) {
    const drives = [];
    if (process.platform === 'win32') {
      for (const l of 'CDEFGHIJKLMNOPQRSTUVWXYZ') {
        try { await fs.promises.access(l + ':/'); drives.push({ name: l + ':', path: l + ':/' }); } catch { /* lettera libera */ }
      }
    } else drives.push({ name: '/', path: '/' });
    return { path: '', parent: null, dirs: drives, files: [] };
  }
  const abs = path.resolve(String(p));
  const entries = await fs.promises.readdir(abs, { withFileTypes: true });
  const dirs = [], files = [];
  for (const e of entries) {
    if (dirs.length + files.length >= MAX || e.name.startsWith('.') || e.name.startsWith('$')) continue;
    const full = slash(path.join(abs, e.name));
    if (e.isDirectory()) dirs.push({ name: e.name, path: full });
    else if (e.isFile() && typeOf(e.name)) {
      let size = 0; try { size = (await fs.promises.stat(path.join(abs, e.name))).size; } catch { /* sparito */ }
      files.push({ name: e.name, path: full, type: typeOf(e.name).startsWith('image/') ? 'image' : 'video', size });
    }
  }
  const cmp = (a, b) => a.name.localeCompare(b.name, 'it', { numeric: true });
  const up = path.dirname(abs);
  return { path: slash(abs), parent: up === abs ? '' : slash(up), dirs: dirs.sort(cmp), files: files.sort(cmp) };
}

async function setRoots(list, file = ROOTS_FILE) {
  rootsCache = await saveRoots(list, file);
  return rootsCache;
}

module.exports = { DIR, ROOTS_FILE, list, resolve, serve, typeOf, roots, setRoots, cleanRoots, browse };
