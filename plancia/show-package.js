'use strict';
// Pacchetto SHOW (3/12/2026, fase 1 di "show senza Plancia aperta"): uno show finito in un file.
// La Plancia lo esporta (pagina: layout del progetto + documento della timeline per DMX Master,
// costruito con il catalogo delle scene di TD), il bridge lo salva nella cartella degli show con le
// anteprime delle scene luci e laser e l'elenco dei file multimediali usati; a richiesta copia anche
// i file (cartella "<nome>-media" accanto al pacchetto). L'app Show nativa (o la Plancia) lo carica:
// il bridge lo apre come progetto (le timeline PatchDeck, laser, audio, motore video e teste le esegue
// lui, come sempre) e manda la timeline a DMX Master. Fase 2: le timeline nell'app Show, senza bridge.
//
// File: <cartella>/<nome>.gaiashow.json = {format:'gaia-show', version:1, name, exported, host,
//   layout, td, thumbs:{'scene:<id>'|'laser:<id>': 'data:image/jpeg;base64,...'},
//   media:[{type:'video'|'audio', ref, file, size, copy?, analysis?}], playlists:[...]}
//   ref: per il video la sorgente del motore ("m:<rel o assoluto>"), per l'audio l'id del brano.
//   5/12: con la copia dei file anche l'analisi dei brani (BPM, griglia, forma d'onda: "analysis/<id>.json"
//   e i punti "<id>.cues.json"), e nel pacchetto le playlist usate dalla traccia AUDIO: su un'altra
//   macchina i brani suonano subito, senza rianalisi, e le cue "playlist" trovano la loro playlist.
const fs = require('fs');
const path = require('path');

const DIR = path.resolve(process.env.GAIA_SHOWS || path.join(__dirname, '..', 'shows'));
const EXT = '.gaiashow.json';
const slug = name => String(name || '').normalize('NFKD').replace(/[̀-ͯ]/g, '').replace(/[^\w.-]+/g, '_').replace(/^[_.]+|[_.]+$/g, '').slice(0, 80) || 'show';
const fileOf = (name, dir = DIR) => path.join(dir, slug(name) + EXT);
const mediaDirOf = (file) => file.slice(0, -EXT.length) + '-media';

// montaggio della Regia (regiaSet, 12/12/2026): file usati dalle clip della timeline e dai canali,
// risolti come la Regia (nome -> percorso dai bin dei canali e dal bin audio), e il carattere da file di
// Tessuto Testi (24/12/2026). {video:[...], audio:[...], font:[...]}
const isAbs = p => /^[A-Za-z]:[\\/]/.test(p) || p.startsWith('/') || p.startsWith('\\\\');
const baseName = p => String(p).split(/[\\/]/).pop();
function regiaFiles(set) {
  const video = new Set(), audio = new Set(), font = new Set();
  if (!set || typeof set !== 'object') return { video: [], audio: [], font: [] };
  const testiClip = (set.tl?.tracks || []).some(tr => tr?.type === 'clip' && (tr.items || []).some(it => it?.src === 'testi'));
  const bins = [], abin = (Array.isArray(set.abin) ? set.abin : []).map(x => typeof x === 'string' ? x : x?.path).filter(Boolean);
  for (const c of Array.isArray(set.ch) ? set.ch : []) {
    for (const p of Array.isArray(c?.bin) ? c.bin : []) if (typeof p === 'string') bins.push(p);
    if (typeof c?.file === 'string' && c.file) { bins.push(c.file); if (isAbs(c.file)) video.add(c.file); }
    const f = c?.testi?.file;
    if (typeof f === 'string' && isAbs(f) && (c.src === 'testi' || testiClip)) font.add(f);
  }
  const find = (n, list) => isAbs(n) ? n : list.find(p => p === n || baseName(p) === n) || null;
  for (const tr of set.tl?.tracks || []) for (const it of tr?.items || []) {
    const src = String(it?.src || '');
    if (tr.type === 'clip' && src.startsWith('m:')) { const f = find(src.slice(2), bins); if (f) video.add(f); }
    if (tr.type === 'audio' && src.startsWith('a:')) { const f = find(src.slice(2), abin); if (f) audio.add(f); }
  }
  return { video: [...video], audio: [...audio], font: [...font] };
}
// riscrive i percorsi del montaggio verso le copie accanto al pacchetto (map: vecchio -> nuovo)
function remapRegia(set, map) {
  if (!set || !map.size) return;
  const re = p => map.get(p) ?? p;
  for (const c of Array.isArray(set.ch) ? set.ch : []) {
    if (Array.isArray(c?.bin)) c.bin = c.bin.map(p => typeof p === 'string' ? re(p) : p);
    if (typeof c?.file === 'string') c.file = re(c.file);
    if (typeof c?.testi?.file === 'string') c.testi.file = re(c.testi.file);
  }
  if (Array.isArray(set.abin)) set.abin = set.abin.map(x => typeof x === 'string' ? re(x) : x && x.path ? { ...x, path: re(x.path) } : x);
  for (const tr of set.tl?.tracks || []) for (const it of tr?.items || []) {
    const src = String(it?.src || ''), k = src.slice(0, 2);
    if ((k === 'm:' || k === 'a:') && map.has(src.slice(2))) it.src = k + map.get(src.slice(2));
  }
}

// sorgenti usate dal pacchetto: clip del motore video, brani e playlist dell'audio, file del montaggio
function mediaRefs(layout, playlists = []) {
  const video = new Set(), audio = new Set();
  for (const c of layout?.engineVideoTimeline?.cues || []) if (typeof c?.src === 'string' && c.src.startsWith('m:')) video.add(c.src);
  for (const c of layout?.audioTimeline?.cues || []) {
    const s = c?.src || {};
    if (s.kind === 'track' && s.id) audio.add(String(s.id));
    if (s.kind === 'playlist') for (const id of (playlists.find(p => p.id === s.id)?.tracks || [])) audio.add(String(id));
  }
  const rg = regiaFiles(layout?.regiaSet);
  return { video: [...video], audio: [...audio], regia: [...rg.video.map(f => ({ type: 'video', f })), ...rg.audio.map(f => ({ type: 'audio', f })), ...rg.font.map(f => ({ type: 'font', f }))] };
}

// playlist usate dalla traccia AUDIO (per id)
function usedPlaylists(layout, playlists = []) {
  const ids = new Set((layout?.audioTimeline?.cues || []).filter(c => c?.src?.kind === 'playlist' && c.src.id).map(c => String(c.src.id)));
  return playlists.filter(p => ids.has(p.id));
}

// chiavi delle anteprime (come show-native/src/timeline.rs Block.thumb)
function thumbKeys(pkg) {
  const keys = new Set();
  for (const c of pkg?.td?.cues || []) if (typeof c?.scene === 'string' && c.scene) keys.add('scene:' + c.scene);
  for (const c of pkg?.layout?.laserTimeline?.cues || []) if (c?.mode === 'scene' && c.scene) keys.add('laser:' + c.scene);
  return [...keys];
}

function validPackage(p) {
  return p && typeof p === 'object' && p.format === 'gaia-show' && p.layout && typeof p.layout === 'object' &&
    Array.isArray(p.layout.pages) && p.layout.pages.length > 0;
}

// file di ogni sorgente: {type, ref, file|null, size}
async function resolveMedia(refs, { videoFile, audioFile }) {
  const out = [];
  const stat = async f => { try { return (await fs.promises.stat(f)).size; } catch { return null; } };
  for (const ref of refs.video) {
    const file = videoFile(ref.slice(2));
    out.push({ type: 'video', ref, file: file || null, size: file ? await stat(file) : null });
  }
  for (const ref of refs.audio) {
    let file = null;
    try { file = await audioFile(ref); } catch { file = null; }
    out.push({ type: 'audio', ref, file, size: file ? await stat(file) : null });
  }
  // file del montaggio della Regia: percorso assoluto ("r:<percorso>")
  for (const { type, f } of refs.regia || []) {
    const size = await stat(f);
    out.push({ type, ref: 'r:' + f, file: size == null ? null : f, size });
  }
  return out;
}

// esporta: pkg dalla pagina, completato qui (anteprime, file usati, copia dei file se media)
async function exportShow(pkg, { media = false, dir = DIR, videoFile, audioFile, playlists = [], thumb, host = '', analysisDir = null } = {}) {
  if (!validPackage(pkg)) throw new Error('pacchetto show non valido');
  const name = String(pkg.name || pkg.layout._projectName || 'Show').trim().slice(0, 120) || 'Show';
  await fs.promises.mkdir(dir, { recursive: true });
  const file = fileOf(name, dir);
  const out = { format: 'gaia-show', version: 1, name, exported: new Date().toISOString(), host, layout: pkg.layout, td: pkg.td || null, thumbs: {}, media: [],
    playlists: usedPlaylists(pkg.layout, playlists) };
  for (const k of thumbKeys(out)) {
    const jpg = thumb ? await thumb(k) : null;
    if (jpg) out.thumbs[k] = 'data:image/jpeg;base64,' + jpg.toString('base64');
  }
  out.media = await resolveMedia(mediaRefs(out.layout, playlists), { videoFile, audioFile });
  let copied = 0, bytes = 0;
  if (media) {
    const mdir = mediaDirOf(file);
    for (const m of out.media) {
      if (!m.file) continue;
      const sub = m.type === 'video' || m.type === 'font' ? m.type : 'audio';
      const rel = `${sub}/${path.basename(m.file)}`;
      const dst = path.join(mdir, sub, path.basename(m.file));
      await fs.promises.mkdir(path.dirname(dst), { recursive: true });
      let same = false;
      try { same = (await fs.promises.stat(dst)).size === m.size; } catch { /* non c'e' */ }
      if (!same) { await fs.promises.copyFile(m.file, dst); copied++; bytes += m.size || 0; }
      m.copy = rel;
      // analisi del brano accanto (e i suoi punti, se ci sono)
      if (m.type === 'audio' && analysisDir && !m.ref.startsWith('r:')) {
        const a = path.join(analysisDir, m.ref + '.json');
        if (fs.existsSync(a)) {
          await fs.promises.mkdir(path.join(mdir, 'analysis'), { recursive: true });
          await fs.promises.copyFile(a, path.join(mdir, 'analysis', m.ref + '.json'));
          const c = path.join(analysisDir, m.ref + '.cues.json');
          if (fs.existsSync(c)) await fs.promises.copyFile(c, path.join(mdir, 'analysis', m.ref + '.cues.json'));
          m.analysis = `analysis/${m.ref}.json`;
        }
      }
    }
  }
  // senza i percorsi di questa macchina: sull'altra non valgono
  const saved = { ...out, media: out.media.map(({ file: f, ...m }) => ({ ...m, name: f ? path.basename(f) : null })) };
  await fs.promises.writeFile(file + '.tmp', JSON.stringify(saved), 'utf8');
  await fs.promises.rename(file + '.tmp', file);
  const missing = out.media.filter(m => !m.file).map(m => m.ref);
  return { file, name, size: (await fs.promises.stat(file)).size, media: out.media.length, missing, copied, bytes };
}

async function listShows(dir = DIR) {
  let names = [];
  try { names = (await fs.promises.readdir(dir)).filter(n => n.endsWith(EXT)); } catch { return []; }
  const out = [];
  for (const n of names) {
    const f = path.join(dir, n);
    try {
      const st = await fs.promises.stat(f);
      // solo l'intestazione: i pacchetti con le scene laser sono di qualche MB
      const j = JSON.parse(await fs.promises.readFile(f, 'utf8'));
      if (!validPackage(j)) continue;
      out.push({ file: n, name: j.name, exported: j.exported, host: j.host || '', size: st.size, media: (j.media || []).length,
        withMedia: fs.existsSync(mediaDirOf(f)), cues: (j.td?.cues || []).length, length: j.td?.length || null });
    } catch { /* file rotto: si salta */ }
  }
  return out.sort((a, b) => String(b.exported).localeCompare(String(a.exported)));
}

async function readShow(file, dir = DIR) {
  const n = path.basename(String(file || ''));
  if (!n.endsWith(EXT)) throw new Error('nome del pacchetto non valido');
  const f = path.join(dir, n);
  const j = JSON.parse(await fs.promises.readFile(f, 'utf8'));
  if (!validPackage(j)) throw new Error('non è un pacchetto show');
  return { pkg: j, file: f };
}

// prima di aprirlo: ogni file c'e' su questa macchina? Se no e c'e' la copia accanto al pacchetto,
// le clip del motore video si riscrivono verso la copia (m:<assoluto>; la cartella va fra quelle video)
async function placeMedia(pkg, file, { videoFile, audioFile }) {
  const mdir = mediaDirOf(file), ok = [], moved = [], missing = [], audio = [];
  const remap = new Map();
  const rmap = new Map();
  for (const m of pkg.media || []) {
    // file del montaggio della Regia: al suo percorso, o la copia accanto al pacchetto
    if (String(m.ref).startsWith('r:')) {
      const p = m.ref.slice(2), copy = m.copy ? path.join(mdir, ...m.copy.split('/')) : null;
      if (fs.existsSync(p)) ok.push(m.ref);
      else if (copy && fs.existsSync(copy)) { rmap.set(p, copy.replace(/\\/g, '/')); moved.push(m.ref); }
      else missing.push({ type: m.type, ref: m.ref, name: m.name || baseName(p), copy: null });
      continue;
    }
    let here = null;
    if (m.type === 'video') here = videoFile(m.ref.slice(2));
    else { try { here = await audioFile(m.ref); } catch { here = null; } }
    if (here) { ok.push(m.ref); continue; }
    const copy = m.copy ? path.join(mdir, ...m.copy.split('/')) : null;
    // brano: copia + analisi accanto al pacchetto = si installa l'analisi (con il percorso della copia)
    const analysis = m.analysis ? path.join(mdir, ...m.analysis.split('/')) : null;
    if (copy && fs.existsSync(copy) && m.type === 'audio' && analysis && fs.existsSync(analysis)) {
      const cues = analysis.replace(/[.]json$/, '.cues.json');
      audio.push({ id: m.ref, file: copy, analysis, cues: fs.existsSync(cues) ? cues : null });
      moved.push(m.ref); continue;
    }
    if (copy && fs.existsSync(copy) && m.type === 'video') { remap.set(m.ref, 'm:' + copy.replace(/\\/g, '/')); moved.push(m.ref); continue; }
    missing.push({ type: m.type, ref: m.ref, name: m.name || null, copy: copy && fs.existsSync(copy) ? copy : null });
  }
  if (remap.size) {
    const cues = pkg.layout?.engineVideoTimeline?.cues || [];
    for (const c of cues) if (remap.has(c.src)) c.src = remap.get(c.src);
  }
  remapRegia(pkg.layout?.regiaSet, rmap);
  return { ok, moved, missing, mediaDir: remap.size ? mdir : null, audio, audioDir: audio.length ? path.join(mdir, 'audio') : null };
}

// brani del pacchetto nella cache delle analisi di questa macchina: l'analisi col percorso della copia
// (assoluto, come per le cartelle musica in piu') e i punti se qui non ci sono. I brani gia'
// analizzati qui con il file al suo posto non arrivano fin qui (placeMedia li trova)
async function installAudio(list, cacheDir) {
  await fs.promises.mkdir(cacheDir, { recursive: true });
  let n = 0;
  for (const a of list || []) {
    if (!/^[0-9a-f]{16}$/.test(a.id)) continue;
    const j = JSON.parse(await fs.promises.readFile(a.analysis, 'utf8'));
    j.path = a.file.split(path.sep).join('/');
    const dst = path.join(cacheDir, a.id + '.json');
    await fs.promises.writeFile(dst + '.tmp', JSON.stringify(j));
    await fs.promises.rename(dst + '.tmp', dst);
    const cues = path.join(cacheDir, a.id + '.cues.json');
    if (a.cues && !fs.existsSync(cues)) await fs.promises.copyFile(a.cues, cues);
    n++;
  }
  return n;
}

// playlist del pacchetto che qui mancano (per id): quelle che ci sono gia' restano come sono
function mergePlaylists(local, fromPkg) {
  const have = new Set((local || []).map(p => p.id));
  const add = (fromPkg || []).filter(p => p && p.id && !have.has(p.id));
  return { list: [...(local || []), ...add], added: add.map(p => p.name || p.id) };
}

// IMPRONTA dello show (3/12/2026): la parte che va in scena, per sapere se il progetto aperto nella
// Plancia e' identico allo show caricato (Plancia "agganciata") o no ("sganciata": niente ⇪ TD).
// Timeline per DMX Master (senza nome, rev e campi d'invio) e cue delle tracce del bridge, senza gli
// interruttori LIVE/TIMELINE. STESSO CODICE in src/50-bridge-sync.js (showSigOf): tenerli uguali.
const SIG_DOCS = ['videoTimeline', 'laserTimeline', 'audioTimeline', 'engineVideoTimeline', 'headTimeline'];
function stableStr(v) {
  if (Array.isArray(v)) return '[' + v.map(stableStr).join(',') + ']';
  if (v && typeof v === 'object') return '{' + Object.keys(v).filter(k => v[k] !== undefined).sort().map(k => JSON.stringify(k) + ':' + stableStr(v[k])).join(',') + '}';
  return JSON.stringify(v ?? null);
}
function hash53(str) {
  let h1 = 0xdeadbeef, h2 = 0x41c6ce57;
  for (let i = 0; i < str.length; i++) { const c = str.charCodeAt(i); h1 = Math.imul(h1 ^ c, 2654435761); h2 = Math.imul(h2 ^ c, 1597334677); }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return (4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(36);
}
function showSig(layout, td) {
  const t = td && typeof td === 'object' ? { ...td } : null;
  if (t) for (const k of ['name', 'base_rev', 'dry_run', 'force', 'source']) delete t[k];
  const docs = {};
  for (const k of SIG_DOCS) { const d = layout?.[k]; if (d && typeof d === 'object') { const { active, engine, ...rest } = d; docs[k] = rest; } }
  return hash53(stableStr({ td: t, docs }));
}

module.exports = { regiaFiles, remapRegia, showSig, stableStr, hash53, DIR, EXT, slug, fileOf, mediaDirOf, mediaRefs, usedPlaylists, thumbKeys, validPackage, exportShow, listShows, readShow, placeMedia, installAudio, mergePlaylists };
