'use strict';
// Libreria della Console Audio per le pagine: legge la cache dell'analisi di
// gaia-audio (audio-engine/cache, un JSON per traccia: BPM, griglia, forma
// d'onda) e la serve al bridge (docs/console-audio.md).
//   library()  -> elenco tracce senza forma d'onda di dettaglio (per la tabella)
//   track(id)  -> una traccia intera (griglia, panoramica, dettaglio a 3 bande)
// Finche' il motore Rust non gira e' anche l'unica fonte delle forme d'onda
// per il motore simulato della pagina.

const fs = require('fs');
const path = require('path');

const CACHE = process.env.AUDIO_CACHE || path.join(__dirname, '..', 'audio-engine', 'cache');
const RESCAN_MS = 30000;

let index = null;   // { at, list }
// analisi gia' lette: nome file -> { mtimeMs, size, t: solo i campi che servono a summary() }
const slimCache = new Map();
const slim = t => ({ path: t.path, artist: t.artist, title: t.title, seconds: t.seconds, locked: t.locked, rms_db: t.rms_db, tag_bpm: t.tag_bpm,
  key: t.key, tag_key: t.tag_key, lufs: t.lufs,
  grid: t.grid ? { bpm: t.grid.bpm, first_beat: t.grid.first_beat, confidence: t.grid.confidence, variable: t.grid.variable, residual_ms: t.grid.residual_ms } : undefined });

// "Artista - Titolo myfreemp3.vip .mp3" / "12345678_Titolo_(Remix).mp3" -> artista, titolo
function fromFilename(rel) {
  let base = rel.split('/').pop().replace(/\.(mp3|flac|wav)$/i, '');
  // firma del sito e "(1)" delle copie scaricate due volte
  base = base.replace(/\s*myfreemp3\.vip\s*/gi, ' ').replace(/\s*\(\d+\)\s*$/, '').replace(/^\d+_/, '').replace(/_/g, ' ').trim();
  const i = base.indexOf(' - ');
  return i > 0 ? { artist: base.slice(0, i).trim(), title: base.slice(i + 3).trim() } : { artist: '', title: base };
}

function summary(t, id) {
  const f = fromFilename(t.path);
  const artist = t.artist || f.artist;
  let title = (t.title || '').replace(/\s*myfreemp3\.vip.*$/i, '').trim();
  // firma del sito nel tag, anche tagliata a meta' ("… m", "… myfreemp3.")
  const tail = title.match(/\s(\S+)$/);
  if (tail && 'myfreemp3.vip'.startsWith(tail[1].toLowerCase())) title = title.slice(0, tail.index).trim();
  title = title || f.title;
  // tag "Artista - Titolo" nel titolo: l'artista sta gia' nella sua colonna
  if (artist && title.toLowerCase().startsWith(artist.toLowerCase() + ' - ')) title = title.slice(artist.length + 3);
  // tag ID3v1 tagliato a 30 caratteri: se e' l'inizio del titolo del nome file, vale quello intero
  if (f.title.toLowerCase().startsWith(title.toLowerCase()) && f.title.length > title.length) title = f.title;
  // 20/11: brani di una cartella musica in piu' (USB, altro disco): percorso assoluto "E:/Musica/..."
  const ext = isAbs(t.path), folder = t.path.includes('/') ? t.path.slice(0, t.path.lastIndexOf('/')) : '';
  return {
    id, path: t.path, folder, ...(ext ? { ext: true, offline: !dirOnline(folder) } : {}),
    title, artist, seconds: t.seconds,
    bpm: t.grid?.bpm || 0, first_beat: t.grid?.first_beat || 0, confidence: t.grid?.confidence || 0,
    locked: !!t.locked, rms_db: t.rms_db,
    // analisi 2: tempo che cambia (dal vivo) e scarto dei colpi dalla griglia
    variable: !!t.grid?.variable, residual_ms: t.grid?.residual_ms ?? null, tag_bpm: t.tag_bpm || null,
    // analisi 3 (22/12/2026): tonalita' (nome e ruota Camelot) e volume integrato
    key: t.key?.name || null, camelot: t.key?.camelot || null, key_conf: t.key?.confidence ?? null, tag_key: t.tag_key || null, lufs: t.lufs ?? null,
  };
}

// percorso dell'analisi: relativo alla cartella principale, oppure assoluto (cartelle in piu')
const isAbs = p => /^[A-Za-z]:\//.test(String(p || '')) || String(p || '').startsWith('//');
// disco non collegato: le sue cartelle non esistono (controllo una volta per cartella a ogni lettura)
let dirSeen = new Map();
function dirOnline(dir) {
  if (!dirSeen.has(dir)) { let ok = false; try { ok = fs.statSync(dir).isDirectory(); } catch { /* staccato */ } dirSeen.set(dir, ok); }
  return dirSeen.get(dir);
}

async function library(force) {
  if (!force && index && Date.now() - index.at < RESCAN_MS) return index.list;
  dirSeen = new Map();
  let names = [];
  try { names = (await fs.promises.readdir(CACHE)).filter(n => n.endsWith('.json') && !/\.(sezioni|mix)\.json$/.test(n)); } catch { /* nessuna analisi ancora */ }
  // 2/12/2026: 6000 analisi = 460 MB di JSON (forme d'onda, griglie) rilette per intero ogni 30 s:
  // il bridge si fermava mezzo secondo a liberare la memoria. Ora si rilegge solo un file cambiato
  // e si tengono i campi del riassunto; il riassunto si rifa' sempre (dischi collegati o no)
  const list = [], seen = new Set();
  for (const n of names) {
    const file = path.join(CACHE, n);
    try {
      const st = await fs.promises.stat(file);
      let c = slimCache.get(n);
      if (!c || c.mtimeMs !== st.mtimeMs || c.size !== st.size) {
        c = { mtimeMs: st.mtimeMs, size: st.size, t: slim(JSON.parse(await fs.promises.readFile(file, 'utf8'))) };
        slimCache.set(n, c);
      }
      seen.add(n);
      list.push(summary(c.t, n.slice(0, -5)));
    } catch { /* file a meta' scrittura */ }
  }
  for (const n of slimCache.keys()) if (!seen.has(n)) slimCache.delete(n);
  list.sort((a, b) => a.folder.localeCompare(b.folder) || a.artist.localeCompare(b.artist) || a.title.localeCompare(b.title));
  index = { at: Date.now(), list };
  return list;
}

const validId = id => { if (!/^[0-9a-f]{16}$/.test(id)) throw new Error('id non valido'); return id; };

// Forma d'onda fine dell'analisi 3: <id>.wave = "GWV1", punti/s (u32), punti (u32), 4 byte a punto
// [basse, medie, alte, tutto] in scala radice (255*sqrt). Alla pagina va come detail_b64 con
// wave_rate 150, wave_fields 4, wave_sqrt; le analisi vecchie restano 50 punti/s, 3 byte, lineari.
async function hiresWave(id) {
  const b = await fs.promises.readFile(path.join(CACHE, id + '.wave'));
  if (b.length < 12 || b.toString('latin1', 0, 4) !== 'GWV1') throw new Error('forma d\'onda non valida');
  const rate = b.readUInt32LE(4), n = b.readUInt32LE(8);
  return { rate, data: b.subarray(12, 12 + n * 4) };
}

async function track(id) {
  validId(id);
  const t = JSON.parse(await fs.promises.readFile(path.join(CACHE, id + '.json'), 'utf8'));
  if (t.wave?.hires) {
    try {
      const w = await hiresWave(id);
      return { ...summary(t, id), wave: { overview: t.wave.overview, detail_b64: w.data.toString('base64') }, wave_rate: w.rate, wave_fields: 4, wave_sqrt: true, cues: await cues(id) };
    } catch { /* file mancante: solo la panoramica */ }
  }
  return { ...summary(t, id), wave: { overview: t.wave?.overview || [], detail_b64: t.wave?.detail_b64 || '' }, wave_rate: 50, wave_fields: 3, cues: await cues(id) };
}

// Mappa del brano (song-map.js, 29/12): intro, break, drop... calcolata dall'onda e tenuta in memoria
// finche' l'analisi non cambia; le correzioni a mano stanno in <id>.sezioni.json = {sezioni: [{t, tipo}], ok}
const songMap = require('./song-map');
const mappe = new Map();   // id -> { mtimeMs, t, m, onda }
async function mappaCalcolata(id) {
  validId(id);
  const file = path.join(CACHE, id + '.json'), st = await fs.promises.stat(file), c = mappe.get(id);
  if (c && c.mtimeMs === st.mtimeMs) return c;
  const j = JSON.parse(await fs.promises.readFile(file, 'utf8')), t = summary(j, id);
  let onda = null;
  if (j.wave?.hires) { try { const w = await hiresWave(id); onda = { data: w.data, rate: w.rate, fields: 4, sqrt: true }; } catch { /* solo la panoramica */ } }
  if (!onda && j.wave?.detail_b64) onda = { data: Buffer.from(j.wave.detail_b64, 'base64'), rate: 50, fields: 3, sqrt: false };
  const m = songMap.mappa(t, onda), r = { mtimeMs: st.mtimeMs, t, m, onda: ondaPiccola(onda) };
  mappe.set(id, r); if (mappe.size > 1500) mappe.delete(mappe.keys().next().value);
  return r;
}
// per il disegno: 1200 punti, [bassi, tutto] 0..255 (picco del punto)
function ondaPiccola(o, punti = 1200) {
  if (!o) return [];
  const n = Math.floor(o.data.length / o.fields), N = Math.min(punti, n), out = [];
  const v = o.sqrt ? b => b : b => Math.round(Math.sqrt(b / 255) * 255);
  for (let i = 0; i < N; i++) {
    let l = 0, a = 0;
    for (let p = Math.floor(i * n / N); p < Math.floor((i + 1) * n / N); p++) { const x = p * o.fields; if (o.data[x] > l) l = o.data[x]; for (let f = 0; f < o.fields; f++) if (o.data[x + f] > a) a = o.data[x + f]; }
    out.push(v(l), v(a));
  }
  return out;
}
const sezioniFile = id => path.join(CACHE, validId(id) + '.sezioni.json');
async function mappa(id, { onda = false } = {}) {
  const c = await mappaCalcolata(id); let mano = null;
  try { mano = JSON.parse(await fs.promises.readFile(sezioniFile(id), 'utf8')); } catch { /* nessuna correzione */ }
  const s = mano ? songMap.correggi(c.m, mano.sezioni, c.t.seconds) : null;
  const m = { id, title: c.t.title, artist: c.t.artist, seconds: c.t.seconds, bpm: c.t.bpm, ...c.m, ...(s ? { sezioni: s, sicura: true, note: [], mano: true } : {}), controllata: !!mano?.ok };
  // la griglia dice se un punto si aggancia: correggere le sezioni a mano non la rende sicura
  m.mix = songPoints.punti({ ...m, sicura: c.m.sicura }, await leggiMix(id));
  return { ...m, ...(onda ? { onda: c.onda, auto: c.m.sezioni } : {}) };
}
// Ingresso e Uscita (song-points.js): a mano dalla pagina /brani/ e dalle Console, imparati dal vivo (audio-learn.js)
const songPoints = require('./song-points');
const mixFile = id => path.join(CACHE, validId(id) + '.mix.json');
async function leggiMix(id) { try { return JSON.parse(await fs.promises.readFile(mixFile(id), 'utf8')); } catch { return null; } }
let codaMix = Promise.resolve();   // una scrittura per volta: mano e dal vivo toccano lo stesso file
const cambiaMix = (id, f) => { const p = codaMix.then(async () => {
  const s = (await leggiMix(id)) || {}, j = { mano: { ...s.mano }, prove: Array.isArray(s.prove) ? s.prove : [] };
  await f(j);
  const file = mixFile(id);
  if (!Object.keys(j.mano).length && !j.prove.length) { await fs.promises.rm(file, { force: true }); return; }
  await fs.promises.writeFile(file + '.tmp', JSON.stringify({ ...j, updated: new Date().toISOString() }));
  await fs.promises.rename(file + '.tmp', file);
}); codaMix = p.catch(() => {}); return p; };
// j = {in?, out?: secondi, null = toglie il punto a mano; libero: non agganciare alla battuta; scorda: via le prove dal vivo}
async function salvaMix(id, j) {
  const c = await mappaCalcolata(id), g = { ...c.m, seconds: c.t.seconds };
  await cambiaMix(id, s => {
    for (const k of ['in', 'out']) {
      if (!j || !(k in j)) continue;
      const v = songPoints.secondi(j[k]);
      if (v == null) delete s.mano[k];
      else if (v > g.seconds) throw new Error('punto oltre la fine del brano');
      else s.mano[k] = j.libero ? Math.round(v * 1000) / 1000 : songPoints.aggancia(g, v);
    }
    if (s.mano.in != null && s.mano.out != null && s.mano.out < s.mano.in + songPoints.MIN_DURATA) throw new Error(`l'Uscita deve stare almeno ${songPoints.MIN_DURATA} secondi dopo l'Ingresso`);
    if (j?.scorda) s.prove = [];
  });
  return mappa(id, { onda: true });
}
// una volta suonato dal vivo: {id, in?, out?}
async function aggiungiProva({ id, in: a, out: b }) {
  await mappaCalcolata(id);
  const p = { at: new Date().toISOString() }, x = songPoints.secondi(a), y = songPoints.secondi(b);
  if (x != null) p.in = Math.round(x * 100) / 100;
  if (y != null) p.out = Math.round(y * 100) / 100;
  await cambiaMix(id, s => { s.prove = [...s.prove, p].slice(-songPoints.MAX_PROVE); });
}
// punti a mano o imparati (non quelli calcolati) di piu' brani, per le playlist della timeline: {id: [in, out]}
async function puntiDi(ids) {
  const out = {};
  for (const id of new Set((Array.isArray(ids) ? ids : []).map(String).filter(x => /^[0-9a-f]{16}$/.test(x)).slice(0, 2000))) {
    if (!await leggiMix(id)) continue;
    try { const { mix, seconds } = await mappa(id); if (mix.da.in !== 'auto' || mix.da.out !== 'auto') out[id] = [mix.da.in === 'auto' ? 0 : mix.in, mix.da.out === 'auto' ? seconds : mix.out]; } catch { /* senza analisi */ }
  }
  return out;
}
// j = {sezioni: [{t, tipo}] (vuoto = quelle automatiche), ok: controllata da una persona}
async function salvaMappa(id, j) {
  const c = await mappaCalcolata(id), s = songMap.correggi(c.m, j?.sezioni, c.t.seconds), p = sezioniFile(id);
  if (!s && !j?.ok) { await fs.promises.rm(p, { force: true }); return mappa(id, { onda: true }); }
  await fs.promises.writeFile(p + '.tmp', JSON.stringify({ sezioni: s ? s.map(x => ({ t: x.t, tipo: x.tipo })) : [], ok: !!j?.ok, updated: new Date().toISOString() }));
  await fs.promises.rename(p + '.tmp', p);
  return mappa(id, { onda: true });
}
// brani gia' controllati o corretti a mano: {id: 'ok' | 'mano'}
async function mappeFatte() {
  const out = {}; let l = []; try { l = await fs.promises.readdir(CACHE); } catch { /* niente */ }
  for (const n of l) if (n.endsWith('.sezioni.json')) { try { const j = JSON.parse(await fs.promises.readFile(path.join(CACHE, n), 'utf8')); out[n.slice(0, 16)] = j.sezioni?.length ? 'mano' : 'ok'; } catch { /* a meta' scrittura */ } }
  return out;
}

// File audio di una traccia (per l'audio del video del Render): percorso
// dell'analisi sotto la cartella della musica, la stessa del motore
// (GAIA_MUSIC, default di gaia-audio). Mai fuori da quella cartella.
const ROOT = path.resolve(process.env.GAIA_MUSIC || 'C:\\gaia-docker-cfg\\core-node-0\\musica');
const AUDIO_TYPES = { '.mp3': 'audio/mpeg', '.flac': 'audio/flac', '.wav': 'audio/wav', '.m4a': 'audio/mp4', '.ogg': 'audio/ogg', '.aiff': 'audio/aiff', '.aif': 'audio/aiff' };
const under = (file, base) => file.toLowerCase().startsWith(path.resolve(base).toLowerCase().replace(/[\\/]$/, '') + path.sep);
async function trackFile(id, root = ROOT) {
  validId(id);
  const t = JSON.parse(await fs.promises.readFile(path.join(CACHE, id + '.json'), 'utf8'));
  const base = path.resolve(root), file = path.resolve(base, String(t.path || ''));
  // solo dentro la cartella principale o una delle cartelle musica aggiunte
  const extra = (await musicRoots()).map(r => r.path);
  if (!under(file, base) && !extra.some(r => under(file, r))) throw new Error('percorso fuori dalla cartella della musica');
  const st = await fs.promises.stat(file);
  return { file, size: st.size, type: AUDIO_TYPES[path.extname(file).toLowerCase()] || 'application/octet-stream' };
}

// Punti salvati con la traccia (come la collezione di Traktor): cue e hot cue
// in <id>.cues.json accanto all'analisi, cosi' una nuova analisi non li tocca
// e li legge anche il motore.
const HOT = 8;
async function cues(id) {
  try { return JSON.parse(await fs.promises.readFile(path.join(CACHE, validId(id) + '.cues.json'), 'utf8')); } catch { return null; }
}
async function saveCues(id, c) {
  validId(id);
  await fs.promises.access(path.join(CACHE, id + '.json'));   // solo tracce analizzate
  const num = v => (Number.isFinite(+v) && +v >= 0 ? Math.round(+v * 10000) / 10000 : null);
  const clean = { cue: num(c?.cue) ?? 0, hot: Array.from({ length: HOT }, (_, i) => num(c?.hot?.[i])), updated: new Date().toISOString() };
  const p = path.join(CACHE, id + '.cues.json');
  await fs.promises.writeFile(p + '.tmp', JSON.stringify(clean));
  await fs.promises.rename(p + '.tmp', p);
  return clean;
}

// Playlist: globali (come la collezione di Traktor), non del progetto. Un file
// accanto all'analisi: <cache>/playlists.json = {playlists: [{id, name, tracks: [id...], updated}]}
const PL_FILE = () => path.join(CACHE, 'playlists.json');
const MAX_PL = 200, MAX_PL_TRACKS = 2000;
function cleanPlaylists(list) {
  if (!Array.isArray(list) || list.length > MAX_PL) throw new Error('playlist: elenco non valido');
  const seen = new Set();
  return list.map(p => {
    const id = String(p?.id || '');
    if (!/^pl-[a-z0-9]{3,24}$/.test(id) || seen.has(id)) throw new Error('playlist: id non valido');
    seen.add(id);
    const name = String(p.name || '').trim().slice(0, 80) || 'Playlist';
    const tracks = Array.isArray(p.tracks) ? p.tracks.filter(t => typeof t === 'string' && /^[0-9a-f]{16}$/.test(t)).slice(0, MAX_PL_TRACKS) : [];
    // folder: cartella da cui e' nata (17/11), per riaggiornarla quando ci si copiano brani nuovi
    const folder = typeof p.folder === 'string' && p.folder.trim() ? { folder: p.folder.trim().slice(0, 300) } : {};
    return { id, name, tracks, ...folder, updated: typeof p.updated === 'string' ? p.updated.slice(0, 30) : new Date().toISOString() };
  });
}
async function playlists() {
  try { return cleanPlaylists(JSON.parse(await fs.promises.readFile(PL_FILE(), 'utf8')).playlists || []); } catch { return []; }
}
async function savePlaylists(list) {
  const clean = cleanPlaylists(list);
  await fs.promises.mkdir(CACHE, { recursive: true });
  await fs.promises.writeFile(PL_FILE() + '.tmp', JSON.stringify({ playlists: clean }, null, 1));
  await fs.promises.rename(PL_FILE() + '.tmp', PL_FILE());
  return clean;
}

// Cartelle musica in piu' (20/11): oltre a quella principale (ROOT, nel docker) dischi USB o altre
// cartelle di OPS. <cache>/music-roots.json = {roots: [{path, name}]}. I brani analizzati li' hanno
// nell'analisi il percorso assoluto (il motore li carica cosi'): se il disco cambia lettera vanno rianalizzati.
const ROOTS_FILE = () => path.join(CACHE, 'music-roots.json');
const normDir = p => { let d = path.resolve(String(p || '')); if (/^[a-z]:/.test(d)) d = d[0].toUpperCase() + d.slice(1); return d; };
function cleanRoots(list) {
  if (!Array.isArray(list) || list.length > 20) throw new Error('cartelle musica: elenco non valido');
  const seen = new Set(), main = normDir(ROOT).toLowerCase();
  const out = [];
  for (const r of list) {
    const p = String(r?.path || '').trim();
    if (!p || !path.isAbsolute(p) || p.length > 260) throw new Error('cartella non valida: ' + p);
    const d = normDir(p), k = d.toLowerCase();
    if (k === main || seen.has(k)) continue;
    seen.add(k);
    out.push({ path: d, name: String(r.name || '').trim().slice(0, 40) || path.basename(d) || d });
  }
  return out;
}
async function musicRoots() {
  try { return cleanRoots(JSON.parse(await fs.promises.readFile(ROOTS_FILE(), 'utf8')).roots || []); } catch { return []; }
}
async function saveMusicRoots(list) {
  const clean = cleanRoots(list);
  await fs.promises.mkdir(CACHE, { recursive: true });
  await fs.promises.writeFile(ROOTS_FILE() + '.tmp', JSON.stringify({ roots: clean }, null, 1));
  await fs.promises.rename(ROOTS_FILE() + '.tmp', ROOTS_FILE());
  return clean;
}

module.exports = { CACHE, ROOT, isAbs, normDir, musicRoots, saveMusicRoots, cleanRoots, library, track, mappa, salvaMappa, mappeFatte, salvaMix, aggiungiProva, puntiDi, trackFile, cues, saveCues, fromFilename, playlists, savePlaylists, cleanPlaylists };
