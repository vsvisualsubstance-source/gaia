#!/usr/bin/env node
// Plancia bridge: serve l'interfaccia e traduce WebSocket <-> OSC (UDP) e, se disponibile, MIDI.
//
//   PORT=8080        porta http/websocket (il tablet apre http://<ip-del-pc>:8080)
//   OSC_HOST=192.168.1.73 OSC_PORT=7020   destinazione di default dell'OSC in uscita
//     (DMX Master -- teste mobili/LED/show, vedi plancia/GAIA_PLANCIA_INTEGRATION.md)
//   OSC_IN=9000      porta UDP su cui ricevere OSC (per il feedback verso l'interfaccia)
//   MIDI_OUT="nome"  porta MIDI in uscita (richiede il pacchetto opzionale easymidi)
//   GAIA_OSC_HOST=192.168.1.142 GAIA_OSC_PORT=9008   ingresso OSC di Gaia: gli indirizzi /gaia/... vanno lì

const http = require('http');
const fs = require('fs');
const zlib = require('zlib');
const path = require('path');
const os = require('os');
const dgram = require('dgram');
const net = require('net');
const { WebSocketServer } = require('ws');
const stageAI = require('./stage-ai');
const showAssistant = require('./show-assistant');
const gaiaVoice = new (require('./gaia-voice').Voice)();
let showMcp = null; // gaia-mcp per l'assistente dello show, avviato alla prima domanda
const { createLibrary } = require('./fixture-lib');

const PORT = +process.env.PORT || 8080;
const OSC_IN = +process.env.OSC_IN || 9000;
const STATE_FILE = process.env.PLANCIA_STATE_FILE || path.join(__dirname, 'data', 'state.json');
// planimetrie caricate dalla Pianta (sfondo), accanto allo stato
const PLAN_DIR = path.join(path.dirname(STATE_FILE), 'plans'), PLAN_MAX = 20 * 1024 * 1024;
const fixtureLib = createLibrary({ dir: path.join(path.dirname(STATE_FILE), 'fixture-lib') });
// GDTF e MVR: i .gdtf importati (anche quelli dentro un MVR) restano in data/gdtf-lib
const gdtfMvrRoute = require('./gdtf-mvr').route({ dir: path.join(path.dirname(STATE_FILE), 'gdtf-lib') });
const audioLib = require('./audio-lib');
const laserLib = require('./laser-lib');
const videoLib = require('./video-lib');
const REGIA_DIR = path.join(__dirname, 'regia');
// Render 3D (render3d/): pagina e librerie nel repo, scansioni e video pesanti in data/render3d (fuori da git)
const R3D_DIR = path.join(__dirname, 'render3d'), R3D_DATA = path.join(path.dirname(STATE_FILE), 'render3d');
const VOLTO_DIR = path.join(__dirname, '..', 'web', 'volto');  // volto di Gaia, condiviso con le pagine web
const lightFrames = require('./light-frames').create(path.join(path.dirname(STATE_FILE), 'light-frames'));
const STATIC_ASSETS = {
  '/app.js': { file: 'app.js', contentType: 'text/javascript; charset=utf-8' },
  '/plancia.css': { file: 'plancia.css', contentType: 'text/css; charset=utf-8' },
  '/mapping/mapping-core.js': { file: 'mapping/mapping-core.js', contentType: 'text/javascript; charset=utf-8' }
};
// OSC di regia verso DMX Master. host 'auto' = la DMX Master accesa (dmx-master.js):
// la .73 se gira li', 127.0.0.1 se gira su questa macchina (OPS, touring).
const dmxMaster = require('./dmx-master').startDmxMaster();
let target = { host: process.env.OSC_HOST || 'auto', port: +process.env.OSC_PORT || 7020 };
const resolveHost = h => (h === 'auto' ? dmxMaster.host() || '127.0.0.1' : h);
const defaultTarget = () => ({ host: resolveHost(target.host), port: target.port });
// Gaia: osc_bridge.py sul Core ascolta /gaia/td/... sulla 9008 e lo ripubblica su MQTT gaia/touchdesigner/...
let gaiaOsc = { host: process.env.GAIA_OSC_HOST || '192.168.1.142', port: +process.env.GAIA_OSC_PORT || 9008 };
let oscChannels = new Map();
function validSharedState(value) {
  return value && typeof value === 'object' &&
    (value.layout === null || (value.layout && Array.isArray(value.layout.pages) && value.layout.pages.length > 0)) &&
    Array.isArray(value.projects) &&
    value.projectData && typeof value.projectData === 'object' && !Array.isArray(value.projectData);
}
// 2/12/2026: i dati dei progetti (decine di MB con le scene laser) stanno in un file per progetto
// in data/projects/, accanto a state.json (layout ed elenco). Prima ogni modifica riscriveva tutti i
// 17 MB, fino a 6 volte al secondo: il bridge e' arrivato a 4 GB e si fermava per secondi.
const PROJ_DIR = path.join(path.dirname(STATE_FILE), 'projects');
const projFile = id => path.join(PROJ_DIR, encodeURIComponent(id).replace(/\*/g, '%2A') + '.json');
function loadSharedState() {
  try {
    const saved = JSON.parse(fs.readFileSync(STATE_FILE, 'utf8'));
    if (!validSharedState(saved.state) || !Number.isSafeInteger(saved.revision) || saved.revision < 0) {
      throw new Error(`Invalid Plancia state file: ${STATE_FILE}`);
    }
    if (saved.projectFiles) {
      for (const p of saved.state.projects) {
        if (!p || typeof p.id !== 'string') continue;
        try { saved.state.projectData[p.id] = JSON.parse(fs.readFileSync(projFile(p.id), 'utf8')); }
        catch (e) { if (e.code !== 'ENOENT') console.error(`Progetto ${p.id} non leggibile: ${e.message}`); }
      }
    }
    // formato vecchio (tutto in state.json): al primo salvataggio si dividono tutti i progetti
    return { state: saved.state, revision: saved.revision, split: !!saved.projectFiles };
  } catch (error) {
    if (error.code === 'ENOENT') return { state: { layout: null, projects: [], projectData: {} }, revision: 0, split: true };
    throw error;
  }
}
const loadedState = loadSharedState();
let sharedState = loadedState.state;
let sharedRevision = loadedState.revision;
let persistedState = loadedState.state;
let persistedRevision = loadedState.revision;
// progetti da riscrivere al prossimo salvataggio; projAll = tutti, projPrune = togli i file dei progetti eliminati
const projDirty = new Set();
let projAll = !loadedState.split, projPrune = false;
const encodeForScript = value => JSON.stringify(value)
  .replace(/</g, '\\u003c').replace(/>/g, '\\u003e').replace(/&/g, '\\u0026')
  .replace(/\u2028/g, '\\u2028').replace(/\u2029/g, '\\u2029');
// Stato per la pagina e per hello: layout ed elenco progetti (30/11).
// Gli altri progetti (decine di MB con le scene laser) la pagina li chiede dopo, compressi,
// a /api/shared/project-data: l'apertura della Plancia non aspetta piu' tutti i progetti.
// 09/12/2026: nella pagina HTML anche le scene laser del layout (punti ILDA, ~830 KB su 870) arrivano dopo, da
// /api/shared/laser-scenes: un display Android lento non finiva nemmeno di leggere la pagina.
// La pagina non le salva finche' non le ha (laserLazy) e il bridge non si fa cancellare quelle
// che ha da chi non le ha ricevute (keepLaserScenes).
// lazyLaser solo per la pagina HTML: hello e shared_update (websocket) restano interi, li leggono
// anche le app native (gaia-link: nomi delle scene nelle timeline).
function publicSharedState(state = sharedState, { lazyLaser = false } = {}) {
  // nemmeno la copia salvata del progetto aperto: e' quasi uguale al layout, arriva con gli altri
  const lay = state.layout;
  if (lazyLaser && lay && 'laserScenes' in lay) {
    const { laserScenes, ...rest } = lay;
    return { layout: rest, projects: state.projects, projectData: {}, partial: true, laserLazy: true };
  }
  return { layout: lay, projects: state.projects, projectData: {}, partial: true };
}
let laserScenesGz = { revision: -1, buf: null };
function laserScenesBody(gz) {
  const make = () => JSON.stringify({ revision: sharedRevision, laserScenes: sharedState.layout?.laserScenes ?? null });
  if (!gz) return make();
  if (laserScenesGz.revision !== sharedRevision) laserScenesGz = { revision: sharedRevision, buf: zlib.gzipSync(make(), { level: 3 }) };
  return laserScenesGz.buf;
}
// un layout senza la chiave laserScenes viene da una pagina che non le ha ancora: restano quelle di prima
function keepLaserScenes(layout) {
  if (layout && !('laserScenes' in layout) && sharedState.layout && 'laserScenes' in sharedState.layout)
    layout.laserScenes = sharedState.layout.laserScenes;
}
// progetti che non sono piu' nell'elenco: via anche i loro dati
function pruneProjectData(state) {
  const ids = new Set((state.projects || []).map(p => p && p.id).filter(Boolean));
  for (const id of Object.keys(state.projectData || {})) if (!ids.has(id)) delete state.projectData[id];
}
let projectDataGz = { revision: -1, buf: null };
function projectDataGzip() {
  if (projectDataGz.revision !== sharedRevision)
    projectDataGz = { revision: sharedRevision, buf: zlib.gzipSync(JSON.stringify({ revision: sharedRevision, projectData: sharedState.projectData || {} }), { level: 3 }) };
  return projectDataGz.buf;
}
// Scrittura di state.json: una alla volta e solo l'ultima versione. Con lo stato sui 18 MB una
// raffica di modifiche dai tablet non deve diventare una raffica di file interi (30/11).
let stateWriting = false, stateWritePending = null;
// anteprime fatte dalla Plancia (/api/thumbs) e quelle dei pacchetti show caricati
const THUMB_DIR = path.join(path.dirname(STATE_FILE), 'thumb-cache');
const thumbFile = key => path.join(THUMB_DIR, require('crypto').createHash('sha1').update(key).digest('hex').slice(0, 24) + '.jpg');
function persistSharedState(ack) {
  if (stateWritePending) { if (ack) stateWritePending.acks.push(ack); return; }
  stateWritePending = { acks: ack ? [ack] : [] };
  if (!stateWriting) setTimeout(writeSharedStateNow, 150);
}
async function writeSharedStateNow() {
  if (stateWriting || !stateWritePending) return;
  stateWriting = true;
  const job = stateWritePending; stateWritePending = null;
  const pd = sharedState.projectData || {};
  const ids = projAll ? Object.keys(pd) : [...projDirty], prune = projAll || projPrune;
  projAll = false; projPrune = false; projDirty.clear();
  // tutto in stringa adesso: le modifiche che arrivano durante la scrittura vanno al giro dopo
  const parts = ids.filter(id => pd[id]).map(id => [id, JSON.stringify(pd[id])]), gone = ids.filter(id => !pd[id]);
  const keep = new Set(Object.keys(pd));
  const revision = sharedRevision, snapshot = JSON.stringify({ revision, projectFiles: true, state: { ...sharedState, projectData: {} } });
  try {
    await fs.promises.mkdir(PROJ_DIR, { recursive: true });
    for (const [id, s] of parts) {
      const tmp = `${projFile(id)}.${process.pid}.tmp`;
      await fs.promises.writeFile(tmp, s, 'utf8');
      await fs.promises.rename(tmp, projFile(id));
    }
    for (const id of gone) await fs.promises.rm(projFile(id), { force: true });
    if (prune) {
      for (const n of await fs.promises.readdir(PROJ_DIR)) {
        if (!n.endsWith('.json')) continue;
        let id; try { id = decodeURIComponent(n.slice(0, -5)); } catch { continue; }
        if (!keep.has(id)) await fs.promises.rm(path.join(PROJ_DIR, n), { force: true });
      }
    }
    // state.json per ultimo: punta a file gia' scritti
    const tempFile = `${STATE_FILE}.${process.pid}.tmp`;
    await fs.promises.writeFile(tempFile, snapshot, 'utf8');
    await fs.promises.rename(tempFile, STATE_FILE);
    persistedRevision = revision;
    for (const { ws, clientRevision, revision: r } of job.acks)
      if (ws?.readyState === 1) ws.send(JSON.stringify({ type: 'shared_saved', revision: r, clientRevision }));
  } catch (error) {
    projAll = true;   // al prossimo giro si riscrive tutto
    console.error(`Plancia state save failed (${STATE_FILE}):`, error.message);
    for (const { ws } of job.acks)
      if (ws?.readyState === 1) ws.send(JSON.stringify({ type: 'shared_error', message: `Salvataggio condiviso fallito: ${error.message}` }));
  } finally {
    stateWriting = false;
    if (stateWritePending) setTimeout(writeSharedStateNow, 150);
  }
}
// stato intero da un tablet (primo salvataggio, ritorno dopo modifiche offline)
function saveSharedState(state, ws, clientRevision) {
  // la pagina puo' avere solo una parte dei progetti (quelli caricati): gli altri restano quelli del bridge
  state.projectData = { ...(sharedState.projectData || {}), ...(state.projectData || {}) };
  keepLaserScenes(state.layout);
  pruneProjectData(state);
  sharedState = state; persistedState = sharedState;   // appena letto dal messaggio: nessun altro lo tiene
  projAll = true;
  const revision = ++sharedRevision;
  broadcast({ type: 'shared_update', state: publicSharedState(), revision }, ws);
  persistSharedState({ ws, clientRevision, revision });
}
// solo le parti cambiate: chiavi del layout, elenco progetti, singoli progetti
function validSharedPatch(p) {
  const part = x => x === undefined || (x && typeof x === 'object' && x.set && typeof x.set === 'object' && !Array.isArray(x.set) && (x.del === undefined || Array.isArray(x.del)));
  return p && typeof p === 'object' && part(p.layout) && part(p.projectData) && (p.projects === undefined || Array.isArray(p.projects));
}
function applySharedPatch(patch, ws, clientRevision) {
  const st = sharedState;
  if (!st.layout && patch.layout) st.layout = {};
  // la chiave sparita = pagina che non ha ancora le scene laser, non "cancellale tutte"
  if (patch.layout?.del?.includes('laserScenes')) patch.layout.del = patch.layout.del.filter(k => k !== 'laserScenes');
  if (patch.layout) { for (const k of patch.layout.del || []) delete st.layout[k]; Object.assign(st.layout, patch.layout.set); }
  if (patch.projects) { st.projects = patch.projects; pruneProjectData(st); projPrune = true; }
  if (patch.projectData) {
    for (const id of patch.projectData.del || []) { delete st.projectData[id]; projDirty.add(id); }
    Object.assign(st.projectData, patch.projectData.set);
    for (const id of Object.keys(patch.projectData.set)) projDirty.add(id);
  }
  persistedState = st;
  const revision = ++sharedRevision;
  broadcast({ type: 'shared_patch', patch, revision }, ws);
  persistSharedState({ ws, clientRevision, revision });
}
// ── pacchetti SHOW (show-package.js, 3/12/2026) ─────────────────────────
const showPkg = require('./show-package');
const showImport = require('./show-import');
const regiaExport = require('./regia-export');
const regiaSets = require('./regia-sets').create(path.dirname(STATE_FILE));
// SHOW IN CORSO: il pacchetto caricato e' uno slot a parte. Le timeline del bridge (PatchDeck, laser,
// audio, motore video, teste) eseguono lui e l'app Show mostra lui, qualunque progetto si apra nella
// Plancia per lavorarci. Finche' non si scarica (anche dopo un riavvio: data/show-run.json).
const SHOW_RUN_FILE = path.join(path.dirname(STATE_FILE), 'show-run.json');
let showRun = null;
try { const j = JSON.parse(fs.readFileSync(SHOW_RUN_FILE, 'utf8')); if (j && j.layout && typeof j.layout === 'object') showRun = j; } catch { /* nessuno show caricato */ }
function runLayout() { return showRun ? showRun.layout : persistedState?.layout; }
// 21/12: il montaggio su cui lavora la Regia. Con uno show caricato e' il suo (quello che l'app Show
// manda al motore: aprire la Regia su un altro progetto sovrascriverebbe i canali dello show),
// altrimenti quello del progetto aperto nella Plancia
function regiaCurrent() {
  const find = id => id && (sharedState.projects || []).find(x => x && x.id === id);
  if (showRun?.project && find(showRun.project)) return { project: { id: showRun.project, name: find(showRun.project).name || showRun.name }, show: showRun.name };
  const id = sharedState.layout?._projectId, e = find(id);
  return e ? { project: { id, name: e.name || sharedState.layout?._projectName || id }, show: null } : { project: null, show: null };
}
const showRunMsg = () => JSON.stringify({ type: 'show_run', name: showRun?.name || null, rev: showRun?.rev || 0, file: showRun?.file || null, sig: showRun?.sig || null });
let showRunScrive = Promise.resolve();   // una scrittura alla volta: due cambi di fila usano lo stesso .tmp
function setShowRun(run) {
  showRun = run;
  const testo = run ? JSON.stringify(run) : null;
  showRunScrive = showRunScrive.then(() => (testo ? fs.promises.writeFile(SHOW_RUN_FILE + '.tmp', testo).then(() => fs.promises.rename(SHOW_RUN_FILE + '.tmp', SHOW_RUN_FILE)) : fs.promises.rm(SHOW_RUN_FILE, { force: true }))).catch(e => console.error('show-run:', e.message));
  const m = showRunMsg();
  for (const c of wss.clients) if (c.readyState === 1) c.send(m);
}
// tracce dello show eseguite dall'app Show (fase 2, motori in Rust): chiave -> scadenza del permesso.
// L'app Show lo rinnova ogni pochi secondi; se si chiude o si blocca, il bridge riprende da solo
const nativeLease = new Map();
const nativeRuns = key => !!showRun && (nativeLease.get(key) || 0) > Date.now();
const RUN_KEYS = ['videoTimeline', 'laserTimeline', 'audioTimeline', 'headTimeline'];
// LIVE / TIMELINE di una o piu' tracce: nello show caricato, se c'e', altrimenti nel progetto aperto
function attivaTracce(keys, on) {
  const lay = runLayout(); if (!lay) return;
  const set = {};
  for (const k of keys) {
    set[k] = { ...(lay[k] && typeof lay[k] === 'object' ? lay[k] : { cues: [] }), active: !!on };
    if (k === 'headTimeline' && on) set[k].engine = 'ops';
  }
  if (showRun) setShowRun({ ...showRun, layout: { ...showRun.layout, ...set }, rev: showRun.rev + 1 });
  else applySharedPatch({ layout: { set, del: [] } }, null, 0);
}
const showMedia = {
  // clip su un disco (m:E:/...): il motore le apre anche fuori dalle cartelle video scelte
  // solo se il file c'e' davvero: su un'altra macchina il clip relativo va preso dalla copia
  videoFile: rel => {
    const f = /^[A-Za-z]:\//.test(rel) ? (videoLib.typeOf(rel) ? path.resolve(rel) : null) : videoLib.resolve(rel);
    return f && fs.existsSync(f) ? f : null;
  },
  audioFile: async id => (await audioLib.trackFile(id)).file,
};
// un file intero in risposta (pacchetti e file degli show per le altre macchine)
function sendFile(res, file, type) {
  fs.stat(file, (err, st) => {
    if (err || !st.isFile()) { res.writeHead(404, { 'content-type': 'application/json' }); res.end(JSON.stringify({ ok: false, error: 'file non trovato' })); return; }
    res.writeHead(200, { 'content-type': type, 'content-length': st.size, 'cache-control': 'no-store' });
    fs.createReadStream(file).pipe(res);
  });
}

function showRoute(req, res) {
  const p = req.url.split('?')[0];
  const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
  const body = (max, done) => {
    const parts = []; let n = 0;
    req.on('data', c => { n += c.length; if (n > max) { reply(413, { ok: false, error: 'pacchetto troppo grande' }); req.destroy(); } else parts.push(c); });
    req.on('end', () => { let j; try { j = JSON.parse(Buffer.concat(parts).toString('utf8') || '{}'); } catch { return reply(400, { ok: false, error: 'JSON non valido' }); } done(j); });
  };
  const fail = e => reply(400, { ok: false, error: e.message });
  if (p === '/api/show/list' && req.method === 'GET') {
    showPkg.listShows().then(shows => reply(200, { ok: true, dir: showPkg.DIR, shows }), fail);
  } else if (p === '/api/show/export' && req.method === 'POST') {
    body(96 * 1024 * 1024, j => {
      // 12/12: il montaggio della Regia del progetto (data/regia) va nel pacchetto, senza la copia
      // del modello del motore che la Regia ci mette dentro (gaia.engine)
      const pid = j.pkg?.layout?._projectId;
      (pid ? regiaSets.read(pid).catch(() => null) : Promise.resolve(null)).then(rs => {
        if (rs?.set && j.pkg?.layout) {
          const set = { ...rs.set };
          if (set.gaia && typeof set.gaia === 'object') { const { engine, ...g } = set.gaia; set.gaia = g; }
          j.pkg.layout = { ...j.pkg.layout, regiaSet: set };
          return null;
        }
        // 23/12: progetto senza montaggio ma con la traccia VIDEO MOTORE vecchia (che non si esegue
        // piu'): il montaggio si fa qui, solo video (l'audio resta sulla traccia AUDIO dello show)
        const ev = j.pkg?.layout?.engineVideoTimeline;
        if (!ev?.active || !(ev.cues || []).length) return null;
        const lay = j.pkg.layout;
        return regiaExport.regiaSet({ _projectName: lay._projectName, showBpm: lay.showBpm, engineVideoTimeline: ev }, { name: lay._projectName, videoFile: showMedia.videoFile })
          .then(r => { j.pkg.layout = { ...lay, regiaSet: r.set }; });
      }).then(() => audioLib.playlists()).then(playlists => showPkg.exportShow(j.pkg, { ...showMedia, media: !!j.media, playlists, host: require('os').hostname(), analysisDir: audioLib.CACHE,
        thumb: async k => { try { return await fs.promises.readFile(thumbFile(k)); } catch { return null; } } }))
        .then(r => reply(200, { ok: true, ...r }), fail);
    });
  } else if (p === '/api/show/regia-export' && req.method === 'POST') {
    // Esporta per Regia Standalone (regia-export.js): {layout, name} -> set della Regia v8 con i percorsi veri
    body(96 * 1024 * 1024, j => {
      Promise.all([audioLib.library(), audioLib.playlists()]).then(([tracks, pls]) => regiaExport.regiaSet(j.layout || {}, {
        name: j.name, videoFile: showMedia.videoFile, audioFile: showMedia.audioFile,
        lens: new Map(tracks.map(t => [t.id, t.seconds])), bpms: new Map(tracks.map(t => [t.id, t.bpm])), titles: new Map(tracks.map(t => [t.id, t.title])), lists: new Map(pls.map(x => [x.id, x.tracks])),
      })).then(r => reply(200, { ok: true, ...r }), fail);
    });
  } else if (p === '/api/show/regia-current' && req.method === 'GET') {
    // 21/12: quale montaggio deve avere la Regia adesso (la Regia lo chiede ogni pochi secondi)
    reply(200, { ok: true, ...regiaCurrent() });
  } else if (p === '/api/show/regia-set' && (req.method === 'GET' || req.method === 'PUT')) {
    // set della Regia del progetto (regia-sets.js): ?id=, se no quello di regiaCurrent() (lo show
    // caricato, o il progetto aperto nella Plancia).
    // GET -> {project, show, path, set (null se non c'e' ancora), mtime}; PUT {set} lo scrive
    const q = new URL(req.url, 'http://x').searchParams;
    const id = q.get('id') || regiaCurrent().project?.id || null;
    const entry = id && (sharedState.projects || []).find(x => x && x.id === id);
    if (!id || !entry) return reply(200, { ok: true, project: null, show: null, set: null });
    const project = { id, name: entry.name || sharedState.layout?._projectName || id };
    // il montaggio dello show caricato: salvarlo lo manda anche allo show (l'app Show lo rimanda al motore)
    const show = showRun && showRun.project === id ? showRun.name : null;
    // ?since=<mtime>: la Plancia lo chiede ogni pochi secondi, il set (grande) solo se e' cambiato
    const since = Number(q.get('since'));
    if (req.method === 'GET' && since > 0) {
      fs.promises.stat(regiaSets.file(id)).then(st => st.mtimeMs === since ? reply(200, { ok: true, project, unchanged: true, mtime: since }) : regiaSets.read(id).then(r => reply(200, { ok: true, project, ...r })),
        e => e.code === 'ENOENT' ? reply(200, { ok: true, project, set: null, mtime: 0 }) : fail(e));
    } else if (req.method === 'GET') regiaSets.read(id).then(r => reply(200, { ok: true, project, show, ...r }), fail);
    // ?backup=1 (correzioni del controllo, 24/12): prima la copia per Annulla (/api/show/regia-restore)
    else body(96 * 1024 * 1024, j => (q.get('backup') === '1' ? regiaSets.backup(id) : Promise.resolve()).then(() => regiaSets.write(id, j.set)).then(r => {
      if (show && showRun && showRun.project === id && j.set && typeof j.set === 'object') {
        // come nel pacchetto: senza la copia del modello del motore
        const set = { ...j.set };
        if (set.gaia && typeof set.gaia === 'object') { const { engine, ...g } = set.gaia; set.gaia = g; }
        setShowRun({ ...showRun, layout: { ...showRun.layout, regiaSet: set }, rev: showRun.rev + 1 });
      }
      reply(200, { ok: true, project, show, ...r });
    }, fail));
  } else if (p === '/api/show/regia-running' && req.method === 'GET') {
    // 24/12: la Regia nativa e' aperta in modalita' progetto su questo PC? Le correzioni del montaggio
    // dalla Plancia si fanno solo a Regia chiusa: la Regia non rilegge il file e al suo Salva le cancellerebbe
    if (process.platform !== 'win32') return reply(200, { ok: true, running: false, checked: false });
    require('child_process').execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
      "Get-CimInstance Win32_Process -Filter \"Name='gaia-regia.exe'\" | ForEach-Object { $_.CommandLine }"],
    { timeout: 10000, windowsHide: true }, (err, out) => {
      if (err) return reply(200, { ok: false, error: 'non so se la Regia è aperta: ' + err.message });
      const lines = String(out).split(/\r?\n/).filter(l => /--progetto/.test(l));
      reply(200, { ok: true, running: lines.length > 0, checked: true });
    });
  } else if (p === '/api/show/regia-convert' && req.method === 'POST') {
    // "Converti in timeline Regia": dalla traccia VIDEO MOTORE (e AUDIO) del progetto aperto il suo
    // montaggio della Regia (regia-export.js). Non sostituisce un montaggio che c'e' gia'
    // 23/12: {id, cues} = video della timeline da descrizione (cue come VIDEO MOTORE): solo il video,
    // l'audio resta sulla traccia AUDIO; se il montaggio c'e' gia' cambiano solo le clip di CH1/CH2
    // (regiaExport.mergeVideo), con la copia di riserva per Annulla (/api/show/regia-restore)
    body(4 * 1024 * 1024, j => {
      const lay = sharedState.layout, fromAi = Array.isArray(j?.cues);
      const id = (fromAi && j.id) || lay?._projectId;
      if (!id) return reply(200, { ok: false, error: 'nessun progetto aperto' });
      if (fromAi && !(sharedState.projects || []).some(x => x && x.id === id)) return reply(200, { ok: false, error: 'progetto non salvato' });
      const src = fromAi ? { _projectName: lay?._projectName, showBpm: lay?.showBpm, engineVideoTimeline: { cues: j.cues } } : lay;
      regiaSets.read(id).then(cur => {
        if (cur.set && !fromAi) return reply(200, { ok: false, error: 'il progetto ha già un montaggio della Regia' });
        return Promise.all([audioLib.library(), audioLib.playlists()]).then(([tracks, pls]) => regiaExport.regiaSet(src, {
          name: lay?._projectName, videoFile: showMedia.videoFile, audioFile: showMedia.audioFile, look: id => catalogo.perClip(id),
          lens: new Map(tracks.map(t => [t.id, t.seconds])), bpms: new Map(tracks.map(t => [t.id, t.bpm])), titles: new Map(tracks.map(t => [t.id, t.title])), lists: new Map(pls.map(x => [x.id, x.tracks])),
        })).then(async r => {
          const backup = fromAi ? await regiaSets.backup(id) : false;
          const set = cur.set ? regiaExport.mergeVideo(cur.set, r.set) : r.set;
          const w = await regiaSets.write(id, set);
          reply(200, { ok: true, ...w, report: r.report, merged: !!cur.set, backup });
        });
      }).catch(fail);
    });
  } else if (p === '/api/show/regia-restore' && req.method === 'POST') {
    // Annulla della timeline da descrizione: il montaggio di prima (o nessuno, se non c'era)
    body(4096, j => {
      const id = j?.id || sharedState.layout?._projectId;
      if (!id) return reply(200, { ok: false, error: 'nessun progetto aperto' });
      regiaSets.restore(id).then(r => reply(200, { ok: true, ...r }), fail);
    });
  } else if (p === '/api/show/regia-open' && req.method === 'POST') {
    // "Apri in Regia" dalla timeline: la Regia nativa in modalita' progetto, su questo PC
    const exe = process.env.GAIA_REGIA_EXE || path.resolve(__dirname, '..', 'target', 'release', 'gaia-regia.exe');
    if (!fs.existsSync(exe)) return reply(200, { ok: false, error: `Regia non trovata (${exe})` });
    try {
      const ch = require('child_process').spawn(exe, ['--progetto', '--bridge', `127.0.0.1:${PORT}`], { detached: true, stdio: 'ignore', windowsHide: false });
      ch.on('error', e => console.error(`Regia non avviata: ${e.message}`));
      ch.unref();
      reply(200, { ok: true, exe });
    } catch (e) { fail(e); }
  } else if (p === '/api/show/pkg' && req.method === 'GET') {
    // show da un'altra macchina (show-import.js): pacchetto, elenco dei file copiati, un file
    let f; try { f = path.join(showPkg.DIR, showImport.pkgName(new URL(req.url, 'http://x').searchParams.get('file'))); } catch (e) { return fail(e); }
    sendFile(res, f, 'application/json');
  } else if (p === '/api/show/files' && req.method === 'GET') {
    showImport.mediaFiles(new URL(req.url, 'http://x').searchParams.get('file')).then(files => reply(200, { ok: true, files }), fail);
  } else if (p === '/api/show/media' && req.method === 'GET') {
    const q = new URL(req.url, 'http://x').searchParams;
    let f; try { f = showImport.mediaPath(q.get('file'), q.get('rel')); } catch (e) { return fail(e); }
    sendFile(res, f, 'application/octet-stream');
  } else if (p === '/api/show/remote' && req.method === 'GET') {
    // elenco degli show della Plancia di un altro PC (?from=indirizzo)
    showImport.remoteList(new URL(req.url, 'http://x').searchParams.get('from')).then(r => reply(200, { ok: true, ...r }), fail);
  } else if (p === '/api/show/import' && req.method === 'GET') {
    reply(200, { ok: true, ...showImport.status() });
  } else if (p === '/api/show/import' && req.method === 'POST') {
    // {from, file}: dalla rete; {path}: da un file. Risponde subito, l'avanzamento in show_import (ws) e GET
    body(8192, j => {
      const onProgress = st => broadcast({ type: 'show_import', ...st });
      const run = j.path ? showImport.importLocal(j.path, { onProgress }) : showImport.importRemote(j.from, j.file, { onProgress });
      run.then(r => broadcast({ type: 'show_import', running: false, ok: true, ...r }), e => console.log('Import show: ' + e.message));
      reply(200, { ok: true, started: true });
    });
  } else if (p === '/api/show/load' && req.method === 'POST') {
    body(4096, j => loadShow(j.file).then(r => reply(200, { ok: true, ...r }), fail));
  } else if (p === '/api/show/run' && req.method === 'GET') {
    reply(200, showRun ? { ok: true, ...showRun, native: RUN_KEYS.filter(nativeRuns) } : { ok: true, name: null, rev: 0 });
  } else if (p === '/api/show/unload' && req.method === 'POST') {
    setShowRun(null);
    reply(200, { ok: true });
  } else if (p === '/api/show/run/native' && req.method === 'POST') {
    // {keys:[...], ttl:s}: queste tracce le esegue l'app Show per ttl secondi (max 30)
    body(4096, j => {
      if (!showRun) return reply(409, { ok: false, error: 'nessuno show caricato' });
      const ttl = Math.max(2, Math.min(30, +j.ttl || 10)) * 1000, keys = (Array.isArray(j.keys) ? j.keys : []).filter(k => RUN_KEYS.includes(k));
      for (const k of RUN_KEYS) if (!keys.includes(k)) nativeLease.delete(k);
      for (const k of keys) nativeLease.set(k, Date.now() + ttl);
      reply(200, { ok: true, keys });
    });
  } else if (p === '/api/show/run/active' && req.method === 'POST') {
    // interruttore LIVE / TIMELINE di una traccia dello show caricato (app Show)
    body(4096, j => {
      if (!showRun) return reply(409, { ok: false, error: 'nessuno show caricato' });
      // regiaTimeline (12/12): la traccia REGIA, la esegue l'app Show (vtl.follow nel motore)
      if (!RUN_KEYS.includes(j.key) && j.key !== 'regiaTimeline') return reply(400, { ok: false, error: 'traccia sconosciuta' });
      attivaTracce([j.key], !!j.on);
      reply(200, { ok: true });
    });
  } else if (p === '/api/show/mano' && req.method === 'GET') {
    reply(200, { ok: true, stato: mano.stato() });
  } else if (p === '/api/show/mano' && req.method === 'POST') {
    // {on: true|false, reparti: ['luci', ...]}: MANO MIA o RIPRENDI; senza reparti = tutti (mano-mia.js)
    body(4096, j => { const r = j.on === false ? mano.riprendi(j.reparti, j.da) : mano.prendi(j.reparti, j.da, j.prima); reply(r.ok ? 200 : 409, r); });
  } else if (p === '/api/show/panic' && req.method === 'POST') {
    // {} = nero subito su luci, laser, video e PatchDeck; {on: false} = togli il nero
    body(4096, j => reply(200, j.on === false ? mano.togli(j.da) : mano.panic(j.da, j.prima)));
  } else {
    reply(404, { ok: false, error: 'non trovato' });
  }
}
// carica un pacchetto: file al loro posto, anteprime, progetto aperto (le timeline del bridge lo
// seguono), timeline mandata a DMX Master. Il layout di prima resta in data/layout-before-show.json
async function loadShow(fileName) {
  const { pkg, file } = await showPkg.readShow(fileName);
  const sig = showPkg.showSig(pkg.layout, pkg.td);   // prima di ricollocare i file: come nel progetto della Plancia
  const media = await showPkg.placeMedia(pkg, file, showMedia);
  // brani copiati con il pacchetto (show da un'altra macchina): analisi nella cache, cartella fra
  // quelle della musica; playlist della traccia AUDIO che qui mancano
  if (media.audio.length) {
    await showPkg.installAudio(media.audio, audioLib.CACHE);
    const roots = await audioLib.musicRoots();
    // una cartella sola per tutti gli show (le cartelle musica sono al massimo 20)
    const showsDir = path.resolve(showPkg.DIR).toLowerCase() + path.sep;
    if (!roots.some(r => showsDir.startsWith(path.resolve(r.path).toLowerCase() + path.sep))) {
      await audioLib.saveMusicRoots([...roots, { path: showPkg.DIR, name: 'Show importati' }]);
    }
    await audioLib.library(true);
    broadcast({ type: 'audio_roots_changed' });
  }
  const pl = showPkg.mergePlaylists(await audioLib.playlists(), pkg.playlists);
  if (pl.added.length) broadcast({ type: 'audio_playlists', playlists: await audioLib.savePlaylists(pl.list) });
  media.playlists = pl.added;
  delete media.audio;
  if (media.mediaDir) {
    // una cartella sola per tutti gli show (le cartelle video sono al massimo 20)
    const list = await videoLib.roots();
    const under = d => (path.resolve(media.mediaDir).toLowerCase() + path.sep).startsWith(path.resolve(d).toLowerCase() + path.sep);
    if (!list.some(r => under(r.path))) {
      await videoLib.setRoots([...list, { path: showPkg.DIR, name: 'Show importati' }]);
      broadcast({ type: 'video_library_changed' });
    }
  }
  await fs.promises.mkdir(THUMB_DIR, { recursive: true });
  for (const [k, url] of Object.entries(pkg.thumbs || {})) {
    const m = /^data:image\/jpeg;base64,(.+)$/.exec(String(url));
    if (m) await fs.promises.writeFile(thumbFile(k), Buffer.from(m[1], 'base64'));
  }
  // nell'elenco dei progetti della Plancia (per ritoccarlo), senza aprirlo: il progetto aperto non cambia
  const id = 'show-' + showPkg.slug(pkg.name).toLowerCase().replace(/[^a-z0-9-]/g, '-').slice(0, 40);
  const lay = { ...pkg.layout, _projectId: id };
  // montaggio della Regia del pacchetto: diventa quello del progetto dello show (corsie REGIA della
  // Plancia, Regia in modalita' progetto); l'app Show lo legge dallo show caricato
  if (lay.regiaSet && typeof lay.regiaSet === 'object') await regiaSets.write(id, lay.regiaSet).catch(e => console.error(`Montaggio della Regia non scritto: ${e.message}`));
  const projects = (sharedState.projects || []).filter(x => x.id !== id).concat([{ id, name: 'SHOW · ' + pkg.name, updated: Date.now() }]);
  applySharedPatch({ projects, projectData: { set: { [id]: lay }, del: [] } }, null, 0);
  setShowRun({ name: pkg.name, file: path.basename(file), project: id, rev: (showRun?.rev || 0) + 1, loaded: new Date().toISOString(), sig, td: pkg.td || null, layout: lay });
  // la timeline delle luci in DMX Master (come ⇪ TD dalla Plancia, senza base_rev: si sostituisce)
  let td = 'assente nel pacchetto';
  if (pkg.td && Array.isArray(pkg.td.cues)) {
    const doc = { ...pkg.td }; delete doc.base_rev;
    const tdId = dmxMaster.id();
    if (!tdId) td = 'DMX Master non trovata';
    else if (!midiMqtt?.connected) td = 'broker non collegato: rimandala dalla Plancia (⇪ TD)';
    else { midiMqtt.publish(`gaia/device/${tdId}/command`, JSON.stringify({ action: 'set', param: 'show_timeline', value: doc })); td = 'mandata a ' + tdId; }
  }
  broadcast({ type: 'show_loaded', name: pkg.name, project: id, td, media });
  return { name: pkg.name, project: id, td, media };
}
const routeOf = (address, channel) => {
  if (address.startsWith('/gaia/')) return gaiaOsc;
  if (!channel || channel === 'default') return defaultTarget();
  return oscChannels.get(channel) || null;
};
const validPort = port => Number.isInteger(port) && port > 0 && port <= 65535;
function channelsFromConfig(channels) {
  if (!Array.isArray(channels)) return new Map();
  return new Map(channels
    .filter(c => c && typeof c.id === 'string' && c.id && typeof c.host === 'string' && c.host.trim() && validPort(+c.port))
    .map(c => [c.id, { host: c.host.trim(), port: +c.port }]));
}
function channelFromSource(address) {
  const matches = [];
  if (defaultTarget().host === address) matches.push('default');
  for (const [id, channel] of oscChannels) if (channel.host === address) matches.push(id);
  return matches.length > 1 ? null : matches[0];
}

/* ---------- codec OSC minimale ---------- */
const pad4 = n => Math.ceil(n / 4) * 4;
function oscStr(s) {
  const b = Buffer.from(String(s), 'utf8');
  const out = Buffer.alloc(pad4(b.length + 1));
  b.copy(out);
  return out;
}
function encode(address, args = []) {
  let tags = ',';
  const parts = [];
  for (const a of args) {
    if (typeof a === 'number') {
      tags += 'f';
      const b = Buffer.alloc(4); b.writeFloatBE(a); parts.push(b);
    } else if (typeof a === 'boolean') {
      tags += a ? 'T' : 'F';
    } else {
      tags += 's'; parts.push(oscStr(a));
    }
  }
  return Buffer.concat([oscStr(address), oscStr(tags), ...parts]);
}
function readStr(buf, o) {
  const end = buf.indexOf(0, o);
  return [buf.toString('utf8', o, end), pad4(end + 1)];
}
function decode(buf, out = []) {
  if (buf.length >= 8 && buf.toString('ascii', 0, 7) === '#bundle') {
    let o = 16;
    while (o + 4 <= buf.length) {
      const size = buf.readInt32BE(o); o += 4;
      decode(buf.subarray(o, o + size), out); o += size;
    }
    return out;
  }
  let [address, o] = readStr(buf, 0);
  let tags = '';
  if (o < buf.length && buf[o] === 44) [tags, o] = readStr(buf, o);
  const args = [];
  for (const t of tags.slice(1)) {
    switch (t) {
      case 'i': args.push(buf.readInt32BE(o)); o += 4; break;
      case 'f': args.push(buf.readFloatBE(o)); o += 4; break;
      case 'd': args.push(buf.readDoubleBE(o)); o += 8; break;
      case 'h': args.push(Number(buf.readBigInt64BE(o))); o += 8; break;
      case 's': case 'S': { const [s, n] = readStr(buf, o); args.push(s); o = n; break; }
      case 'b': { const n = buf.readInt32BE(o); o += 4 + pad4(n); break; }
      case 'T': args.push(1); break;
      case 'F': case 'N': args.push(0); break;
      default: break;
    }
  }
  out.push({ address, args });
  return out;
}

/* ---------- MIDI opzionale ---------- */
// Controller MIDI scelti dalla Plancia (devices-config.js, data/devices.json): ruolo di ogni porta
// in ingresso e porta in uscita. MIDI_OUT, se impostata, vale ancora piu' della scelta.
const devCfgLib = require('./devices-config');
const DEVICES_FILE = path.join(path.dirname(STATE_FILE), 'devices.json');
let devCfg = devCfgLib.load(DEVICES_FILE);
let midiOut = null, midiOutName = null, midiLib = false, midiOutList = [];
function openMidiOut() {
  let easymidi;
  try { easymidi = require('easymidi'); midiLib = true; } catch { return; /* easymidi non installato: MIDI disattivato */ }
  try { midiOutList = easymidi.getOutputs(); } catch { midiOutList = []; }
  // mai il sintetizzatore di Windows come predefinito: suonerebbe dagli altoparlanti di OPS
  const name = process.env.MIDI_OUT || devCfgLib.pickOut(midiOutList, devCfg);
  if (name === midiOutName && midiOut) return;
  try { midiOut?.close(); } catch { /* gia' chiusa */ }
  midiOut = null; midiOutName = null;
  if (!name) return;
  try { midiOut = new easymidi.Output(name); midiOutName = name; console.log(`MIDI out: ${name}`); } catch (e) { console.log(`MIDI out: "${name}" non si apre (${e.message})`); }
}
openMidiOut();

/* ---------- server ---------- */
// pagina e app.js compressi quando il browser li accetta (30/11): sul Wi-Fi dei tablet sono MB
function sendMaybeGzip(req, res, contentType, body) {
  const gz = /\bgzip\b/.test(req.headers['accept-encoding'] || '');
  res.writeHead(200, { 'content-type': contentType, 'cache-control': 'no-store', ...(gz ? { 'content-encoding': 'gzip', vary: 'accept-encoding' } : {}) });
  res.end(gz ? zlib.gzipSync(body, { level: 3 }) : body);
}
// mappa dei brani: GET /api/brani/mappa?id= (con l'onda), POST la stessa {sezioni, ok} = correzione a mano,
// POST /api/brani/mappe {ids} = mappe per la timeline, GET /api/brani/fatte = brani controllati
function braniRotta(req, res) {
  const u = new URL(req.url, 'http://x'), p = u.pathname, id = u.searchParams.get('id') || '';
  const json = (c, o) => { res.writeHead(c, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(o)); };
  const esito = job => job.then(o => json(200, { ok: true, ...o }), e => json(400, { ok: false, error: e.code === 'ENOENT' ? 'brano senza analisi' : e.message }));
  const corpo = fatto => { let b = ''; req.on('data', c => { b += c; if (b.length > 65536) req.destroy(); }); req.on('end', () => { let j; try { j = JSON.parse(b || '{}'); } catch { return json(400, { ok: false, error: 'JSON non valido' }); } fatto(j); }); };
  if (p === '/api/brani/mappa' && req.method === 'GET') return esito(audioLib.mappa(id, { onda: true }));
  // sezioni e punti cambiati: le Console aperte ridisegnano il brano
  const detto = job => job.then(o => { broadcast({ type: 'audio_mix', id }); return o; });
  if (p === '/api/brani/mappa' && req.method === 'POST') return corpo(j => esito(detto(audioLib.salvaMappa(id, j))));
  // Ingresso e Uscita (song-points.js), a mano dalla pagina o da una Console
  if (p === '/api/brani/mix' && req.method === 'POST') return corpo(j => esito(detto(audioLib.salvaMix(id, j))));
  if (p === '/api/brani/punti' && req.method === 'POST') return corpo(j => esito(audioLib.puntiDi(j.ids).then(punti => ({ punti }))));
  // come si mixa (song-mix.js): stile che vale adesso, schema a mano, dimentica
  if (p === '/api/brani/stile' && req.method === 'GET') return esito(comeMixi.stato());
  if (p === '/api/brani/stile' && req.method === 'POST') return corpo(j => esito(comeMixi.salva(j)));
  if (p === '/api/brani/mappe' && req.method === 'POST') return corpo(j => esito(Promise.all((Array.isArray(j.ids) ? j.ids : []).slice(0, 60).map(x => audioLib.mappa(String(x)).catch(() => null))).then(l => ({ mappe: l.filter(Boolean) }))));
  if (p === '/api/brani/fatte' && req.method === 'GET') return esito(audioLib.mappeFatte().then(fatte => ({ fatte })));
  if (p === '/brani') { res.writeHead(301, { location: '/brani/' }); return res.end(); }
  const f = { '/brani/': ['index.html', 'text/html'], '/brani/brani.js': ['brani.js', 'text/javascript'], '/brani/brani.css': ['brani.css', 'text/css'] }[p];
  if (!f || !['GET', 'HEAD'].includes(req.method)) return json(404, { ok: false, error: 'non trovato' });
  fs.promises.readFile(path.join(__dirname, 'brani', f[0])).then(b => { res.writeHead(200, { 'content-type': f[1] + '; charset=utf-8', 'cache-control': 'no-cache' }); res.end(req.method === 'HEAD' ? undefined : b); }, () => json(404, { ok: false, error: 'non trovato' }));
}
// catalogo di Gaia (catalogo.js, 29/12): pagina /catalogo/ e /api/catalogo. Elenca e approva, non comanda
const lookPlanner = require('./look-planner');
const catalogo = require('./catalogo').create({ dataDir: path.dirname(STATE_FILE), getLayout: () => persistedState?.layout });
catalogo.ascolta();
const server = http.createServer((req, res) => {
  if (catalogo.rotta(req, res)) return;
  if (req.url === '/' || req.url.startsWith('/index.html') || req.url.startsWith('/?')) {
    fs.promises.readFile(path.join(__dirname, 'index.html'), 'utf8').then(html => {
      const bootstrap = `window.__PLANCIA_SHARED__=${encodeForScript({ state: publicSharedState(sharedState, { lazyLaser: true }), revision: sharedRevision })};`;
      const scriptTag = '<script>';
      const scriptIndex = html.indexOf(scriptTag);
      if (scriptIndex < 0) throw new Error('Plancia bootstrap script tag not found.');
      const page = `${html.slice(0, scriptIndex + scriptTag.length)}${bootstrap}${html.slice(scriptIndex + scriptTag.length)}`;
      sendMaybeGzip(req, res, 'text/html; charset=utf-8', page);
    }).catch(error => {
      console.error('Plancia page load failed:', error.message);
      res.writeHead(500, { 'content-type': 'text/plain; charset=utf-8' });
      res.end('Plancia page could not be loaded.');
    });
  } else if (req.url.split('?')[0] === '/api/shared/project-data' && req.method === 'GET') {
    const gz = /\bgzip\b/.test(req.headers['accept-encoding'] || '');
    const body = gz ? projectDataGzip() : JSON.stringify({ revision: sharedRevision, projectData: sharedState.projectData || {} });
    res.writeHead(200, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store', ...(gz ? { 'content-encoding': 'gzip' } : {}) });
    res.end(body);
  } else if (req.url.split('?')[0] === '/api/shared/laser-scenes' && req.method === 'GET') {
    const gz = /\bgzip\b/.test(req.headers['accept-encoding'] || '');
    res.writeHead(200, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store', ...(gz ? { 'content-encoding': 'gzip' } : {}) });
    res.end(laserScenesBody(gz));
  } else if (STATIC_ASSETS[req.url.split('?')[0]]) {
    const asset = STATIC_ASSETS[req.url.split('?')[0]];
    fs.promises.readFile(path.join(__dirname, asset.file)).then(content => {
      if (/^text\/|javascript|json|svg/.test(asset.contentType) && content.length > 20000) return sendMaybeGzip(req, res, asset.contentType, content);
      res.writeHead(200, { 'content-type': asset.contentType, 'cache-control': 'no-store' });
      res.end(content);
    }).catch(error => {
      console.error(`Plancia asset load failed (${asset.file}):`, error.message);
      res.writeHead(500, { 'content-type': 'text/plain; charset=utf-8' });
      res.end('Plancia asset could not be loaded.');
    });
  } else if (req.url.split('?')[0] === '/api/plan-image' && req.method === 'POST') {
    // Planimetria del locale (sfondo della Pianta): l'immagine va in un file a
    // parte, nello stato resta solo il suo indirizzo /plans/<hash>.<ext>
    const ext = { 'image/jpeg': 'jpg', 'image/png': 'png', 'image/webp': 'webp' }[String(req.headers['content-type'] || '').split(';')[0]];
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    if (!ext) { req.resume(); return reply(415, { ok: false, error: 'Immagine JPEG, PNG o WebP.' }); }
    const parts = []; let size = 0;
    req.on('data', c => { size += c.length; if (size > PLAN_MAX) { reply(413, { ok: false, error: 'Immagine oltre 20 MB.' }); req.destroy(); } else parts.push(c); });
    req.on('end', () => {
      if (size > PLAN_MAX) return;
      const buf = Buffer.concat(parts);
      if (!buf.length) return reply(400, { ok: false, error: 'Immagine vuota.' });
      const name = require('crypto').createHash('sha1').update(buf).digest('hex').slice(0, 16) + '.' + ext;
      fs.promises.mkdir(PLAN_DIR, { recursive: true }).then(() => fs.promises.writeFile(path.join(PLAN_DIR, name), buf))
        .then(() => reply(200, { ok: true, src: '/plans/' + name }), err => reply(500, { ok: false, error: err.message }));
    });
  } else if (/^\/plans\/[0-9a-f]{16}\.(jpg|png|webp)$/.test(req.url.split('?')[0]) && req.method === 'GET') {
    const name = req.url.split('?')[0].slice(7), type = { jpg: 'image/jpeg', png: 'image/png', webp: 'image/webp' }[name.split('.').pop()];
    fs.promises.readFile(path.join(PLAN_DIR, name)).then(buf => {
      // il nome e' l'hash del contenuto: non cambia mai
      res.writeHead(200, { 'content-type': type, 'cache-control': 'max-age=31536000, immutable' }); res.end(buf);
    }, () => { res.writeHead(404); res.end(); });
  } else if (req.url.split('?')[0] === '/api/assistant/info' && req.method === 'GET') {
    // Assistente dello show (show-assistant.js): modelli di Ollama e quale si usa di default
    showAssistant.info().then(out => { res.writeHead(200, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify({ ok: true, ...out, inScena: out.inScena || !!showRun })); });
  } else if (req.url.split('?')[0] === '/api/assistant/chat' && req.method === 'POST') {
    // una domanda all'assistente: il bridge fa da agente tra Ollama e gli strumenti di gaia-mcp
    let body = '';
    req.on('data', c => { body += c; if (body.length > 65536) req.destroy(); });
    req.on('end', () => {
      const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
      let j = {}; try { j = JSON.parse(body); } catch { /* sotto */ }
      if (!showMcp) showMcp = new showAssistant.Mcp();
      // in scena (show caricato qui, o modalita' show dell'agente): niente cloud, lo decide ask()
      const provider = ['ollama', 'claude', 'auto'].includes(j.provider) ? j.provider : 'ollama';
      showAssistant.ask(showMcp, { messages: j.messages, model: typeof j.model === 'string' ? j.model : '', provider, inScena: !!showRun, context: typeof j.context === 'string' ? j.context : '' })
        .then(out => reply(200, { ok: true, ...out }), err => reply(502, { ok: false, error: err.message }));
    });
  } else if (req.url.split('?')[0] === '/api/gaia/tts') {
    // 24/12: la voce di Gaia nella Plancia (gaia-voice.js: Piper su questo PC, voce del Core).
    // GET -> {available}: e intanto accende Piper, cosi' la prima frase non aspetta il caricamento.
    // POST {text} -> audio/wav
    const reply = (code, obj) => { if (res.headersSent) return; res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    if (req.method === 'GET') {
      const info = gaiaVoice.info();
      if (info.available) try { gaiaVoice.start(); } catch { /* lo dira' la prima frase */ }
      return reply(200, { ok: true, ...info });
    }
    if (req.method !== 'POST') return reply(405, { ok: false, error: 'GET o POST' });
    let body = '';
    req.on('data', c => { body += c; if (body.length > 16384) req.destroy(); });
    req.on('end', () => {
      let j = {}; try { j = JSON.parse(body); } catch { /* sotto */ }
      gaiaVoice.say(j.text).then(wav => { res.writeHead(200, { 'content-type': 'audio/wav', 'cache-control': 'no-store', 'content-length': wav.length }); res.end(wav); },
        e => reply(e.message === 'niente da dire' ? 400 : 503, { ok: false, error: e.message }));
    });
  } else if (req.url.split('?')[0] === '/api/gaia/chat' && req.method === 'POST') {
    // 24/12: la chat di Gaia nella Plancia parla con la conversazione vera di Gaia (POST /gaia/chat
    // del Node-RED, tab Chat: Ollama, contesto, azioni, voce), non piu' con i comandi vocali. Il
    // Node-RED non accetta richieste da altre origini (CORS spento), quindi passa dal bridge: solo
    // /gaia/chat, solo le porte di Node-RED, l'indirizzo e' quello del profilo scelto nella pagina.
    let body = '';
    req.on('data', c => { body += c; if (body.length > 16384) req.destroy(); });
    req.on('end', () => {
      const reply = (code, obj) => { if (res.headersSent) return; res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
      let j = {}; try { j = JSON.parse(body); } catch { /* sotto */ }
      const host = String(j.host || ''), port = +j.port, text = String(j.text || '').trim().slice(0, 2000);
      if (!/^[A-Za-z0-9.-]{1,253}$/.test(host) || ![1880, 1881].includes(port)) return reply(400, { ok: false, error: 'Node-RED di Gaia non valido (⋯ → Gaia).' });
      if (!text) return reply(400, { ok: false, error: 'Messaggio vuoto.' });
      // voce: dove parla Gaia ('core' | 'plancia' | 'entrambe'): al Node-RED, che (se lo sa) tace sulle casse del Core
      const voce = ['core', 'plancia', 'entrambe'].includes(j.voce) ? j.voce : undefined;
      const out = JSON.stringify({ text, stanza: String(j.stanza || '').slice(0, 40) || undefined, voce });
      const r = http.request({ host, port, path: '/gaia/chat', method: 'POST', timeout: 90000, headers: { 'content-type': 'application/json', 'content-length': Buffer.byteLength(out) } }, nr => {
        let d = ''; nr.setEncoding('utf8'); nr.on('data', c => { d += c; if (d.length > 262144) nr.destroy(); });
        nr.on('end', () => {
          let o = null; try { o = JSON.parse(d); } catch { /* testo semplice */ }
          const msg = o && typeof o === 'object' ? (o.message || o.response || o.text || '') : d.trim();
          if (nr.statusCode >= 400 || !msg) return reply(502, { ok: false, error: `Gaia non ha risposto (HTTP ${nr.statusCode}).` });
          reply(200, { ok: true, message: String(msg), person: o?.person || 'Gaia' });
        });
      });
      r.on('timeout', () => r.destroy(new Error('Gaia ci mette troppo (90 s).')));
      r.on('error', e => reply(502, { ok: false, error: `Node-RED di Gaia non raggiungibile: ${e.message}` }));
      r.end(out);
    });
  } else if (req.url.split('?')[0] === '/api/stage-ai' && req.method === 'POST') {
    // "Palco da descrizione": i tablet non possono chiamare Ollama (gira su
    // OPS, origini limitate), quindi passa dal bridge. Vedi stage-ai.js.
    let body = '';
    req.on('data', c => { body += c; if (body.length > 8192) req.destroy(); });
    req.on('end', () => {
      let prompt = '', models = [];
      try { const j = JSON.parse(body); prompt = String(j.prompt || '').trim(); if (Array.isArray(j.models)) models = j.models.filter(m => typeof m === 'string').slice(0, 60); } catch { /* sotto */ }
      const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
      if (!prompt) return reply(400, { ok: false, error: 'Descrizione del palco mancante.' });
      stageAI.generatePlan(prompt, (err, out) => err ? reply(502, { ok: false, error: err.message }) : reply(200, { ok: true, ...out }), undefined, { models });
    });
  } else if (req.url.split('?')[0] === '/api/timeline-ai/models' && req.method === 'GET') {
    // modelli di testo installati in Ollama (per scegliere: su touring il 3B, su msi uno piu' grande)
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    stageAI.listModels((err, list) => err ? reply(502, { ok: false, error: err.message }) : stageAI.resolveModel('', (e2, def) => reply(200, { ok: true, models: list, default: e2 ? '' : def })));
  } else if (req.url.split('?')[0] === '/api/timeline-ai' && req.method === 'POST') {
    // Timeline base da descrizione: stesso giro di /api/stage-ai, con l'elenco di cio' che esiste
    let body = '';
    req.on('data', c => { body += c; if (body.length > 131072) req.destroy(); });
    req.on('end', () => {
      const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
      let j = {}; try { j = JSON.parse(body); } catch { /* sotto */ }
      const prompt = String(j.prompt || '').trim();
      if (!prompt) return reply(400, { ok: false, error: 'Descrizione dello show mancante.' });
      // step: 'outline' (scaletta) | 'lights' | 'laser' (un reparto sulla scaletta) | niente (vecchio giro unico)
      const model = typeof j.model === 'string' ? j.model : '', done = (err, out) => err ? reply(502, { ok: false, error: err.message }) : reply(200, { ok: true, ...out });
      if (j.step === 'outline') return stageAI.generateOutline(prompt, +j.duration || 0, done, model);
      if (j.step === 'video') {
        // 29/12: i look della Regia dal catalogo approvato (look-planner.js); le clip della cartella le manda la pagina
        const sez = Array.isArray(j.outline?.sections) ? j.outline.sections : [], P = lookPlanner.prepara(catalogo.voci(), sez, { gaia: j.gaia, seme: +j.seme || 1 });
        const tutti = Array.isArray(j.lib?.video) ? j.lib.video : [], lib = P.lib.length ? [...P.lib, ...tutti.filter(x => String(x?.id).startsWith('m:'))] : tutti;
        return stageAI.generateDept('video', { prompt, outline: j.outline, lib: { video: lib }, rose: P.lib.length ? P.sezioni.map(s => s.rosa.slice(0, 5)) : null }, (err, out) => {
          if (err) return done(err);
          if (!P.lib.length) return done(null, { ...out, corrections: [...out.corrections, 'video: nessun look approvato nel catalogo di Gaia, usati solo i generatori semplici.'] });
          const r = lookPlanner.sistema(out.plan, P, sez);
          done(null, { ...out, plan: { sections: r.sections }, corrections: [...out.corrections.filter(m => !/prima sezione senza sorgente/.test(m)), ...r.corrections], nomi: r.nomi });
        }, model);
      }
      if (j.step) {
        const a = lookPlanner.soloApprovate(catalogo.voci(), j.step, j.lib || {}, prompt);
        return stageAI.generateDept(j.step, { prompt, outline: j.outline, lib: a.lib }, (err, out) => (err ? done(err) : done(null, { ...out, corrections: [...a.note, ...out.corrections] })), model);
      }
      stageAI.generateTimeline(prompt, j.lib || {}, done, model || undefined);
    });
  } else if (req.url.split('?')[0] === '/api/fixture-lib' || req.url.split('?')[0] === '/api/fixture-lib/fixture') {
    // Libreria fixture (Open Fixture Library + DMXControl DDF): il bridge
    // scarica e tiene in cache, i tablet chiedono solo ricerca e conversione.
    const u = new URL(req.url, 'http://plancia'), q = u.searchParams;
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    const job = u.pathname === '/api/fixture-lib' ? fixtureLib.search(q.get('q') || '', q.get('refresh') === '1') : fixtureLib.fixture(q.get('src') || '', q.get('id') || '').then(models => ({ models }));
    job.then(out => reply(200, { ok: true, ...out }), err => reply(502, { ok: false, error: err.message }));
  } else if (req.url.split('?')[0].startsWith('/api/control/')) {
    // controller MIDI: profili (APC), mappatura di partenza, stato delle porte e del motore video
    const p = req.url.split('?')[0];
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    if (p === '/api/control/profiles' && req.method === 'GET') return reply(200, { ok: true, profiles: require('./control-profiles').describe(), targets: require('./control-map').TARGETS });
    if (p === '/api/control/status' && req.method === 'GET') return reply(200, { ok: true, ...control.status(), inputs: midiPorts.ports().map(name => ({ name, profile: require('./control-profiles').forPort(name)?.id || null })) });
    if (p === '/api/control/defaults' && req.method === 'POST') {
      let body = '';
      req.on('data', c => { body += c; if (body.length > 200000) req.destroy(); });
      req.on('end', () => {
        let j = {}; try { j = JSON.parse(body || '{}'); } catch { return reply(400, { ok: false, error: 'JSON non valido' }); }
        try { reply(200, { ok: true, maps: require('./control-map').defaultMaps(String(j.profile || ''), { scenes: j.scenes, groups: j.groups }) }); } catch (e) { reply(400, { ok: false, error: e.message }); }
      });
      return;
    }
    reply(404, { ok: false, error: 'non trovato' });
  } else if (['/api/gdtf', '/api/mvr', '/api/mvr/export'].includes(req.url.split('?')[0]) && req.method === 'POST') {
    // GDTF -> modelli; MVR -> rig (luci, patch, posizioni); rig -> MVR
    gdtfMvrRoute(req, res);
  } else if (/^\/(api\/)?brani(\/|$|\?)/.test(req.url)) {
    // mappa dei brani (song-map.js, 29/12): pagina /brani/ e /api/brani/*. Non comanda il motore audio
    braniRotta(req, res);
  } else if (req.url.split('?')[0] === '/api/audio/cues' && req.method === 'POST') {
    // Console Audio: cue e hot cue salvati con la traccia
    const id = new URL(req.url, 'http://plancia').searchParams.get('id') || '';
    let body = '';
    req.on('data', c => { body += c; if (body.length > 4096) req.destroy(); });
    req.on('end', () => {
      const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
      let c = null;
      try { c = JSON.parse(body); } catch { return reply(400, { ok: false, error: 'JSON non valido' }); }
      audioLib.saveCues(id, c).then(cues => reply(200, { ok: true, cues }), err => reply(404, { ok: false, error: err.message }));
    });
  } else if (req.url.split('?')[0] === '/api/audio/file') {
    // file audio di una traccia analizzata: l'audio del video del Render (61-stage-fixtures.js)
    const id = new URL(req.url, 'http://plancia').searchParams.get('id') || '';
    audioLib.trackFile(id).then(({ file, size, type }) => {
      const m = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range || '');
      let start = 0, end = size - 1;
      if (m && (m[1] || m[2])) {
        start = m[1] ? +m[1] : Math.max(0, size - +m[2]);
        end = m[1] && m[2] ? Math.min(+m[2], size - 1) : size - 1;
        if (start > end || start >= size) { res.writeHead(416, { 'content-range': `bytes */${size}` }); res.end(); return; }
      }
      const head = { 'content-type': type, 'content-length': end - start + 1, 'accept-ranges': 'bytes', 'cache-control': 'max-age=3600' };
      if (m && (m[1] || m[2])) res.writeHead(206, { ...head, 'content-range': `bytes ${start}-${end}/${size}` }); else res.writeHead(200, head);
      if (req.method === 'HEAD') { res.end(); return; }
      fs.createReadStream(file, { start, end }).on('error', () => res.destroy()).pipe(res);
    }, err => { res.writeHead(404, { 'content-type': 'application/json; charset=utf-8' }); res.end(JSON.stringify({ ok: false, error: err.message })); });
  } else if (req.url.split('?')[0] === '/api/audio/roots' || req.url.split('?')[0] === '/api/audio/dirs') {
    // 20/11: cartelle musica (principale + USB/altri dischi) con quanti brani hanno l'analisi; cartelle di OPS da sfogliare
    const u = new URL(req.url, 'http://plancia');
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    const job = u.pathname === '/api/audio/roots' ? audioAnalyze.roots().then(roots => ({ roots, job: audioAnalyze.state() })) : audioAnalyze.dirs(u.searchParams.get('path') || '');
    job.then(out => reply(200, { ok: true, ...out }), err => reply(404, { ok: false, error: err.message }));
  } else if (req.url.split('?')[0] === '/api/audio/library' || req.url.split('?')[0] === '/api/audio/track') {
    // Console Audio: tracce analizzate da gaia-audio (audio-lib.js)
    const u = new URL(req.url, 'http://plancia'), q = u.searchParams;
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    const job = u.pathname === '/api/audio/library' ? audioLib.library(q.get('refresh') === '1').then(tracks => ({ tracks })) : audioLib.track(q.get('id') || '').then(track => ({ track }));
    job.then(out => reply(200, { ok: true, ...out }), err => reply(404, { ok: false, error: err.message }));
  } else if (req.url.split('?')[0] === '/api/laser-lib') {
    // libreria di scene laser su disco (laser-lib.js): indice, oppure una scena con ?id=
    const id = new URL(req.url, 'http://plancia').searchParams.get('id');
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    (id ? laserLib.scene(id).then(scene => ({ scene })) : laserLib.index()).then(out => reply(200, { ok: true, ...out }), err => reply(404, { ok: false, error: err.message }));
  } else if (/^\/regia\/?$/.test(req.url.split('?')[0])) {
    // Regia video (plancia/regia, docs/regia.md): pagina a se', gira sulla macchina dei proiettori
    if (req.url.split('?')[0] === '/regia') { res.writeHead(301, { location: '/regia/' + (req.url.split('?')[1] ? '?' + req.url.split('?')[1] : '') }); res.end(); return; }
    fs.promises.readFile(path.join(REGIA_DIR, 'index.html')).then(buf => { res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' }); res.end(buf); },
      () => { res.writeHead(404); res.end(); });
  } else if (/^\/regia\/motore\/?$/.test(req.url.split('?')[0])) {
    // comandi del motore video nativo (video-engine/, docs/motore-video.md): non decodifica video
    fs.promises.readFile(path.join(REGIA_DIR, 'motore.html')).then(buf => { res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' }); res.end(buf); },
      () => { res.writeHead(404); res.end(); });
  } else if (/^\/regia\/fonts\/[\w.-]+\.(woff2|css)$/.test(req.url.split('?')[0])) {
    const name = req.url.split('?')[0].slice('/regia/fonts/'.length);
    fs.promises.readFile(path.join(REGIA_DIR, 'fonts', name)).then(buf => {
      res.writeHead(200, { 'content-type': name.endsWith('.css') ? 'text/css; charset=utf-8' : 'font/woff2', 'cache-control': 'max-age=86400' }); res.end(buf);
    }, () => { res.writeHead(404); res.end(); });
  } else if (req.url.split('?')[0] === '/api/light-frames' && req.method === 'POST') {
    // stato delle luci registrato col video del Render (62-light-frames.js), per il Render 3D
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    const parts = []; let size = 0;
    req.on('data', c => { size += c.length; if (size > lightFrames.MAX) { reply(413, { ok: false, error: 'troppo grande' }); req.destroy(); } else parts.push(c); });
    req.on('end', () => {
      if (size > lightFrames.MAX) return;
      lightFrames.save(new URL(req.url, 'http://plancia').searchParams.get('name'), Buffer.concat(parts))
        .then(file => reply(200, { ok: true, file }), err => reply(400, { ok: false, error: err.message }));
    });
  } else if (req.url.split('?')[0] === '/api/light-frames/media' && req.method === 'POST') {
    // video del contenuto di LED wall e proiettori, registrato insieme allo stato delle luci
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    const q = new URL(req.url, 'http://plancia').searchParams, parts = []; let size = 0;
    req.on('data', c => { size += c.length; if (size > lightFrames.MAX) { reply(413, { ok: false, error: 'troppo grande' }); req.destroy(); } else parts.push(c); });
    req.on('end', () => {
      if (size > lightFrames.MAX) return;
      lightFrames.saveMedia(q.get('name'), q.get('ext'), Buffer.concat(parts)).then(file => reply(200, { ok: true, file }), err => reply(400, { ok: false, error: err.message }));
    });
  } else if (req.url.split('?')[0] === '/api/light-frames') {
    lightFrames.list().then(files => { res.writeHead(200, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify({ ok: true, files })); });
  } else if (req.url.startsWith('/api/light-frames/') && (req.method === 'GET' || req.method === 'HEAD')) {
    // stato luci (JSON) o video del contenuto (mp4/webm, a pezzi: il Render 3D ci salta dentro)
    let file = null; try { file = lightFrames.path(decodeURIComponent(req.url.split('?')[0].slice('/api/light-frames/'.length))); } catch { /* 404 */ }
    if (!file) { res.writeHead(404); res.end(); return; }
    const type = { json: 'application/json; charset=utf-8', mp4: 'video/mp4', webm: 'video/webm' }[file.split('.').pop()];
    fs.stat(file, (err, st) => {
      if (err || !st.isFile()) { res.writeHead(404); res.end(); return; }
      const m = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range || ''), ranged = !!(m && (m[1] || m[2]));
      let start = 0, end = st.size - 1;
      if (ranged) { start = m[1] ? +m[1] : Math.max(0, st.size - +m[2]); end = m[1] && m[2] ? Math.min(+m[2], st.size - 1) : st.size - 1; }
      const head = { 'content-type': type, 'content-length': end - start + 1, 'accept-ranges': 'bytes', 'cache-control': 'no-cache' };
      res.writeHead(ranged ? 206 : 200, ranged ? { ...head, 'content-range': `bytes ${start}-${end}/${st.size}` } : head);
      if (req.method === 'HEAD') { res.end(); return; }
      fs.createReadStream(file, { start, end }).on('error', () => res.destroy()).pipe(res);
    });
  } else if (/^\/render3d(\/|$)/.test(req.url.split('?')[0]) && (req.method === 'GET' || req.method === 'HEAD')) {
    // Render 3D: render3d/ nel repo (pagina, vendor) poi data/render3d (scansione, video); niente ".."
    let rel = req.url.split('?')[0].slice('/render3d'.length);
    if (rel === '') { res.writeHead(301, { location: '/render3d/' }); res.end(); return; }
    try { rel = decodeURIComponent(rel); } catch { rel = ''; }
    if (rel === '/' ) rel = '/index.html';
    const TYPES = { html: 'text/html; charset=utf-8', js: 'text/javascript; charset=utf-8', mjs: 'text/javascript; charset=utf-8', json: 'application/json; charset=utf-8', mp4: 'video/mp4', glb: 'model/gltf-binary', css: 'text/css; charset=utf-8', png: 'image/png', jpg: 'image/jpeg', webp: 'image/webp' };
    const type = TYPES[(rel.split('.').pop() || '').toLowerCase()];
    const pick = [R3D_DIR, R3D_DATA].map(d => path.resolve(d, '.' + rel)).find((f, i) => f.startsWith([R3D_DIR, R3D_DATA][i] + path.sep) && fs.existsSync(f));
    if (!type || !pick) { res.writeHead(404); res.end(); return; }
    fs.stat(pick, (err, st) => {
      if (err || !st.isFile()) { res.writeHead(404); res.end(); return; }
      const m = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range || ''), ranged = !!(m && (m[1] || m[2]));
      let start = 0, end = st.size - 1;
      if (ranged) { start = m[1] ? +m[1] : Math.max(0, st.size - +m[2]); end = m[1] && m[2] ? Math.min(+m[2], st.size - 1) : st.size - 1; }
      const head = { 'content-type': type, 'content-length': end - start + 1, 'accept-ranges': 'bytes', 'cache-control': rel === '/index.html' ? 'no-store' : 'max-age=3600' };
      res.writeHead(ranged ? 206 : 200, ranged ? { ...head, 'content-range': `bytes ${start}-${end}/${st.size}` } : head);
      if (req.method === 'HEAD') { res.end(); return; }
      fs.createReadStream(pick, { start, end }).on('error', () => res.destroy()).pipe(res);
    });
  } else if (/^\/volto(\/|$)/.test(req.url.split('?')[0]) && (req.method === 'GET' || req.method === 'HEAD')) {
    // Volto di Gaia (23/12/2026): la pagina di web/volto, la stessa delle pagine web di Gaia, per il
    // widget "Volto di Gaia" (src/72c-gaia-volto.js). Solo i file della cartella, niente ".."
    let rel = req.url.split('?')[0].slice('/volto'.length);
    if (rel === '') { res.writeHead(301, { location: '/volto/' + (req.url.includes('?') ? req.url.slice(req.url.indexOf('?')) : '') }); res.end(); return; }
    try { rel = decodeURIComponent(rel); } catch { rel = ''; }
    if (rel === '/') rel = '/index.html';
    const TYPES = { html: 'text/html; charset=utf-8', js: 'text/javascript; charset=utf-8', bin: 'application/octet-stream', txt: 'text/plain; charset=utf-8' };
    const type = TYPES[(rel.split('.').pop() || '').toLowerCase()], file = path.resolve(VOLTO_DIR, '.' + rel);
    if (!type || !file.startsWith(VOLTO_DIR + path.sep)) { res.writeHead(404); res.end(); return; }
    fs.stat(file, (err, st) => {
      if (err || !st.isFile()) { res.writeHead(404); res.end(); return; }
      res.writeHead(200, { 'content-type': type, 'content-length': st.size, 'cache-control': rel.endsWith('.bin') ? 'max-age=86400' : 'no-cache' });
      if (req.method === 'HEAD') { res.end(); return; }
      fs.createReadStream(file).on('error', () => res.destroy()).pipe(res);
    });
  } else if (req.url.split('?')[0] === '/api/mapping' && req.method === 'GET') {
    // mapping dei proiettori del progetto (pagina Mapping, src/63-mapping.js): lo legge il Render 3D
    res.writeHead(200, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' });
    res.end(JSON.stringify({ ok: true, revision: persistedRevision, mapping: persistedState?.layout?.mapping || { v: 1, out: {} } }));
  } else if (req.url.split('?')[0] === '/api/video-proxy' && (req.method === 'GET' || req.method === 'HEAD')) {
    // video URL di LED wall e proiettori (20/11): passa da qui cosi' e' "della stessa origine" della
    // pagina. Un video di un altro sito senza CORS "sporca" la tela del Render e il browser non la
    // registra piu' (⏺ vuoto). Solo http(s), solo video, Range inoltrato (salti nel video).
    videoProxy(req, res);
  } else if (req.url.split('?')[0].startsWith('/api/show/')) {
    // pacchetti SHOW (show-package.js): esporta (dalla Plancia), elenco, carica (app Show, Plancia)
    showRoute(req, res);
  } else if (req.url.split('?')[0] === '/api/thumbs') {
    // anteprime fatte dalla Plancia (scene luci "scene:<id>", scene laser "laser:<id>"), per l'app
    // Show nativa: POST {key, data: "data:image/jpeg;base64,..."} le salva, GET ?key= le restituisce
    const fileOf = thumbFile;
    const okKey = k => typeof k === 'string' && /^(scene|laser):[^\x00-\x1f]{1,160}$/.test(k);
    if (req.method === 'POST') {
      let body = '';
      req.on('data', c => { body += c; if (body.length > 600000) req.destroy(); });
      req.on('end', () => {
        let j; try { j = JSON.parse(body); } catch { res.writeHead(400); res.end(); return; }
        const m = /^data:image\/jpeg;base64,(.+)$/.exec(String(j.data || ''));
        if (!okKey(j.key) || !m) { res.writeHead(400); res.end(); return; }
        fs.promises.mkdir(THUMB_DIR, { recursive: true }).then(() => fs.promises.writeFile(fileOf(j.key), Buffer.from(m[1], 'base64')))
          .then(() => { res.writeHead(204); res.end(); }, () => { res.writeHead(500); res.end(); });
      });
    } else {
      const key = new URL(req.url, 'http://x').searchParams.get('key') || '';
      const f = okKey(key) ? fileOf(key) : null;
      if (!f || !fs.existsSync(f)) { res.writeHead(404); res.end(); return; }
      res.writeHead(200, { 'content-type': 'image/jpeg', 'cache-control': 'no-cache' });
      fs.createReadStream(f).pipe(res);
    }
  } else if (req.url.split('?')[0] === '/api/video/thumb') {
    // fotogramma di una clip per i blocchi della timeline (video-thumbs.js, 3/12): src "m:<rel>" della
    // libreria o "m:<percorso completo>" scelto sfogliando i dischi (solo file video o immagine)
    const src = new URL(req.url, 'http://x').searchParams.get('src') || '';
    // generatori del motore video: immagini fatte una volta col motore (plancia/thumbs/gen-<nome>.jpg)
    if (/^[a-z]+$/.test(src)) {
      const f = path.join(__dirname, 'thumbs', `gen-${src}.jpg`);
      if (fs.existsSync(f)) { res.writeHead(200, { 'content-type': 'image/jpeg', 'cache-control': 'max-age=86400' }); fs.createReadStream(f).pipe(res); }
      else { res.writeHead(404); res.end(); }
      return;
    }
    const rel = src.startsWith('m:') ? src.slice(2) : '';
    let abs = rel ? videoLib.resolve(rel) : null;
    if (!abs && /^[A-Za-z]:\//.test(rel) && videoLib.typeOf(rel)) abs = path.resolve(rel);
    if (!abs) { res.writeHead(404); res.end(); return; }
    require('./video-thumbs').thumb(abs).then(file => {
      res.writeHead(200, { 'content-type': 'image/jpeg', 'cache-control': 'max-age=86400' });
      fs.createReadStream(file).pipe(res);
    }, () => { res.writeHead(404); res.end(); });
  } else if (req.url.split('?')[0] === '/api/fs/browse') {
    // sfoglia dischi e cartelle per scegliere video o cartelle della libreria (video-lib.js, 3/12)
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    const p = new URL(req.url, 'http://x').searchParams.get('path') || '';
    videoLib.browse(p).then(r => reply(200, { ok: true, ...r }), err => reply(200, { ok: false, path: p, error: err.code === 'ENOENT' ? 'cartella non trovata' : err.code === 'EPERM' || err.code === 'EACCES' ? 'cartella non leggibile' : err.message }));
  } else if (req.url.split('?')[0] === '/api/video/roots' && req.method === 'POST') {
    // cartelle video in piu' (dischi esterni, 3/12): {roots: [{path, name}]} -> elenco aggiornato
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    let body = '';
    req.on('data', c => { body += c; if (body.length > 32768) req.destroy(); });
    req.on('end', () => {
      let j; try { j = JSON.parse(body || '{}'); } catch { return reply(400, { ok: false, error: 'JSON non valido' }); }
      videoLib.setRoots(j.roots).then(() => videoLib.list(undefined, undefined, true))
        .then(({ files, roots }) => { reply(200, { ok: true, dir: videoLib.DIR, files, roots }); broadcast({ type: 'video_library_changed' }); },
              err => reply(400, { ok: false, error: err.message }));
    });
  } else if (req.url.split('?')[0] === '/api/video/library') {
    // cartella video di Regia (video-lib.js): elenco dei file, anche delle cartelle in piu'
    const reply = (code, obj) => { res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    videoLib.list(undefined, undefined, true).then(({ files, roots }) => reply(200, { ok: true, dir: videoLib.DIR, files, roots }), err => reply(500, { ok: false, error: err.message }));
  } else if (req.url.startsWith('/media/video/') && (req.method === 'GET' || req.method === 'HEAD')) {
    let rel = null;
    try { rel = decodeURIComponent(req.url.split('?')[0].slice('/media/video/'.length)); } catch { /* sotto: 404 */ }
    videoLib.serve(req, res, rel);
  } else if (req.url.split('?')[0] === '/vendor/mqtt.min.js') {
    // stesso mqtt.js che usano le pagine web di Gaia: niente CDN, funziona anche senza internet
    res.writeHead(200, { 'content-type': 'text/javascript; charset=utf-8', 'cache-control': 'max-age=86400' });
    fs.createReadStream(path.join(__dirname, 'vendor', 'mqtt.min.js')).pipe(res);
  } else { res.writeHead(404); res.end(); }
});
function videoProxy(req, res, hops = 0, target = null) {
  let url;
  try { url = new URL(target || new URL(req.url, 'http://plancia').searchParams.get('url')); } catch { res.writeHead(400); res.end('url non valido'); return; }
  if (!/^https?:$/.test(url.protocol)) { res.writeHead(400); res.end('solo http/https'); return; }
  const mod = url.protocol === 'https:' ? require('https') : http;
  const headers = { 'user-agent': 'Plancia' };
  if (req.headers.range) headers.range = req.headers.range;
  const up = mod.request(url, { method: req.method, headers, timeout: 15000 }, r => {
    if ([301, 302, 303, 307, 308].includes(r.statusCode) && r.headers.location && hops < 4) { r.resume(); return videoProxy(req, res, hops + 1, new URL(r.headers.location, url).href); }
    const type = String(r.headers['content-type'] || '');
    if (r.statusCode < 400 && !/^(video\/|application\/octet-stream|binary\/)/.test(type)) { r.resume(); res.writeHead(415); res.end('non e\' un video: ' + type); return; }
    const out = { 'content-type': /^video\//.test(type) ? type : 'video/mp4', 'cache-control': 'no-cache' };
    for (const h of ['content-length', 'content-range', 'accept-ranges', 'last-modified', 'etag']) if (r.headers[h]) out[h] = r.headers[h];
    res.writeHead(r.statusCode, out);
    r.pipe(res);
    res.on('close', () => r.destroy());
  });
  up.on('timeout', () => up.destroy(new Error('timeout')));
  up.on('error', err => { if (!res.headersSent) { res.writeHead(502); res.end('video non raggiungibile: ' + err.message); } else res.destroy(); });
  req.on('close', () => up.destroy());
  up.end();
}
const wss = new WebSocketServer({ noServer: true });
dmxMaster.onChange(() => { for (const c of wss.clients) if (c.readyState === 1) c.send(hello()); });
// /mqtt: ponte verso il broker MQTT WebSocket di OPS (Docker, 127.0.0.1:19001).
// Serve alle pagine aperte da un indirizzo di OPS dove le porte di Docker non si
// vedono (hotspot di Windows 192.168.137.1, Tailscale): la 8080 si', quindi
// passano da qui (70-gaia-mqtt.js, netLocalize). Si inoltra la richiesta cosi'
// com'e' e poi i byte nei due sensi.
const MQTT_WS = { host: process.env.MQTT_WS_HOST || '127.0.0.1', port: +process.env.MQTT_WS_PORT || 19001 };
const CRLF = '\r\n';
// motore video nativo (video-engine/, docs/motore-video.md): ascolta solo su 127.0.0.1, i tablet
// passano da qui (ws://<plancia>:8080/video-engine)
const VIDEO_ENGINE = { host: '127.0.0.1', port: +process.env.VIDEO_ENGINE_PORT || 8791 };
// motore audio (gaia-audio, ascolta solo su 127.0.0.1:8790): la Console Audio nativa su un'altra
// macchina (OPS e touring gemelli, 2/12/2026) passa da qui: ws://<plancia>:8080/audio-engine
const AUDIO_ENGINE = { host: '127.0.0.1', port: +process.env.AUDIO_ENGINE_PORT || 8790 };
function proxyMqtt(req, sock, head, to = MQTT_WS) {
  const up = net.connect(to.port, to.host);
  const end = () => { sock.destroy(); up.destroy(); };
  up.on('error', end); sock.on('error', end); up.on('close', end); sock.on('close', end);
  up.on('connect', () => {
    const lines = [`${req.method} / HTTP/1.1`];
    for (let i = 0; i < req.rawHeaders.length; i += 2) lines.push(`${req.rawHeaders[i]}: ${req.rawHeaders[i + 1]}`);
    up.write(lines.join(CRLF) + CRLF + CRLF);
    if (head && head.length) up.write(head);
    sock.pipe(up).pipe(sock);
  });
}
server.on('upgrade', (req, sock, head) => {
  if (req.url === '/mqtt' || req.url.startsWith('/mqtt?')) return proxyMqtt(req, sock, head);
  if (req.url === '/video-engine' || req.url.startsWith('/video-engine?')) return proxyMqtt(req, sock, head, VIDEO_ENGINE);
  if (req.url === '/audio-engine' || req.url.startsWith('/audio-engine?')) return proxyMqtt(req, sock, head, AUDIO_ENGINE);
  wss.handleUpgrade(req, sock, head, ws => wss.emit('connection', ws, req));
});
const udp = dgram.createSocket({ type: 'udp4', reuseAddr: true });

const hello = (rev) => JSON.stringify({ type: 'hello', target, targetResolved: defaultTarget(), dmxMaster: dmxMaster.id(), mano: mano.stato(), gaia: gaiaOsc, channels: [...oscChannels].map(([id, endpoint]) => ({ id, ...endpoint })), listen: OSC_IN, midi: midiOut ? midiOut.name || true : false, ...(rev === sharedRevision ? {} : { sharedState: publicSharedState() }), sharedRevision });
const broadcast = (msg, except) => {
  const s = JSON.stringify(msg);
  for (const c of wss.clients) if (c !== except && c.readyState === 1) c.send(s);
};
// Timeline video di PatchDeck: la esegue il bridge (sempre acceso su OPS),
// seguendo l'orologio dello show. Documento in layout.videoTimeline.
const videoTimeline = require('./video-timeline').startVideoTimeline({ paused: () => nativeRuns('videoTimeline'), getDoc: () => runLayout()?.videoTimeline, broadcast });
// Timeline laser (ops/laser): stessa idea, verso il laser gateway. Scene in layout.laserScenes.
const laserTimeline = require('./laser-timeline').startLaserTimeline({ paused: () => nativeRuns('laserTimeline'), getDoc: () => runLayout()?.laserTimeline, getScenes: () => require('./laser-compose').scenesWithPresets(runLayout()?.laserScenes, runLayout()?.laserPresets), broadcast });
// Traccia GAIA (gaia-timeline.js, 16/12/2026): battute, umore, sogni e ricordi di Gaia, mandati al
// suo Node-RED (tab Show) su gaia/show/gaia/cue quando il tempo dello show li attraversa.
const gaiaTimeline = require('./gaia-timeline').startGaiaTimeline({ getDoc: () => runLayout()?.gaiaTimeline, broadcast });
// Movimento teste (head-motion-engine.js): scene in layout.headMotions, timeline in
// layout.headTimeline, /mh/pantilt verso DMX Master sul canale OSC predefinito.
const headMotion = require('./head-motion-engine').startHeadMotion({ tdId: () => dmxMaster.id(), paused: () => nativeRuns('headTimeline'),
  getDoc: () => runLayout()?.headTimeline, getScenes: () => runLayout()?.headMotions || [], broadcast,
  sendOsc: (address, args) => { const to = routeOf(address, 'default'); if (to) udp.send(encode(address, args), to.port, to.host, () => {}); }
});
// Controlli dal vivo del laser (/laser/fx, /laser/flash, /laser/blackout): comandi al
// laser gateway via MQTT, da fader e pulsanti del tablet o dal MIDI (laser-live.js).
const { laserLiveCommand } = require('./laser-live');
const LASER_CMD_TOPIC = `gaia/device/${process.env.LASER_ID || 'laser-ops'}/command`;
function laserLive(address, args) {
  const cmd = laserLiveCommand(address, args, require('./laser-compose').scenesWithPresets(runLayout()?.laserScenes, runLayout()?.laserPresets));
  if (!cmd) return false;
  if (!cmd.skip && midiMqtt) midiMqtt.publish(LASER_CMD_TOPIC, JSON.stringify(cmd));
  return true;
}
// Chase dal vivo (chase-engine.js): /dmx/fade + /dmx/scene verso DMX Master a ogni step.
// Motore audio (gaia-audio, Rust): stato ed errori del motore a tutte le pagine, cosi' come arrivano
const audioEngine = require('./audio-engine-link').startAudioEngineLink({
  onMessage: s => { for (const c of wss.clients) if (c.readyState === 1) c.send(s); },
});
// diagnostica dei blocchi dei controller (diag.js): MIDI ricevuto, bridge fermo, motore muto
const diag = require('./diag').startDiag({ engineStateAt: () => audioEngine.stateAt() });
// Timeline AUDIO: brani e playlist sui deck del motore, seguendo l'orologio dello show (layout.audioTimeline)
const audioTl = require('./audio-timeline').startAudioTimeline({ paused: () => nativeRuns('audioTimeline'), getDoc: () => runLayout()?.audioTimeline, engine: audioEngine, lib: audioLib, broadcast });
// Stato del motore video per le pagine (sorgenti, anteprime NDI). 23/12: la traccia VIDEO MOTORE non
// si esegue piu': il video dello show e' il montaggio della Regia
require('./engine-video-timeline').startEngineWatch({ broadcast });
// Autoplay della Console Audio (audio-auto.js): playlist o libreria, in ordine o a caso, indipendente
// dalla timeline; se la traccia AUDIO sta guidando i deck (accesa e orologio vivo) aspetta
const audioAuto = require('./audio-auto').startAudioAuto({ engine: audioEngine, lib: audioLib, broadcast,
  timelineActive: () => { const s = audioTl?.status(); return !!(s && s.active && s.clock); } });
// Analisi dei brani dalla Plancia (audio-analyze.js): gaia-audio analyze in un processo a parte
const audioAnalyze = require('./audio-analyze').startAudioAnalyze({ broadcast, onDone: () => audioLib.library(true) });
// Brani gia' suonati nella sessione (audio-played.js): segnati nella libreria della Console Audio
// Salute dell'orologio dello show (clock-health.js): il bridge e' un follower, manda il suo rapporto
const clockReport = require('./clock-health').startClockReport({ id: 'bridge-' + require('os').hostname().toLowerCase(), name: 'Bridge Plancia · ' + require('os').hostname() });
const audioPlayed = require('./audio-played').startAudioPlayed({ engine: audioEngine, broadcast, file: path.join(path.dirname(STATE_FILE), 'audio-played.json') });
const comeMixi = require('./song-mix').startComeMixi({ file: path.join(path.dirname(STATE_FILE), 'come-mixi.json'), bpmDi: async id => (await audioLib.library()).find(t => t.id === id)?.bpm });
// Ingresso e Uscita, e come passa da un brano all'altro, imparati da chi suona a mano (audio-learn.js): mai da timeline o autoplay.
// 01/01: l'app Show aperta non basta a fermarsi, conta se la traccia AUDIO dello show e' accesa (chi la esegue non importa)
require('./audio-learn').startAudioLearn({ engine: { state: () => (audioEngine.up() ? audioEngine.state() : null) },
  isManual: () => require('./audio-learn').suonaLui(runLayout()?.audioTimeline, audioAuto.active()),
  salva: p => audioLib.aggiungiProva(p).then(() => broadcast({ type: 'audio_mix', id: p.id })),
  salvaPassaggio: p => comeMixi.aggiungi(p) });
// Controller DJ (Traktor Kontrol Z1) sulla Console Audio: comandi al motore, LED dallo stato
const audioMidi = require('./audio-midi').startAudioMidi({ engine: audioEngine, timed: diag.timed, note: diag.note,
  z1Out: () => (typeof midiPorts === 'undefined' ? null : midiPorts.available().find(n => devCfgLib.roleOf(n, devCfg) === 'z1') || null), isTimeline: () => !!runLayout()?.audioTimeline?.active || audioAuto.active() });
const chase = require('./chase-engine').startChase({ broadcast, tdId: () => dmxMaster.id(),
  sendOsc: (address, args) => { const to = routeOf(address, 'default'); if (to) udp.send(encode(address, args), to.port, to.host, () => {}); }
});

// MIDI in ingresso (midi-in.js): i comandi si eseguono qui, una volta sola,
// anche senza tablet aperti; le pagine ricevono il ritorno OSC e il messaggio
// grezzo (per "Impara MIDI")
const midiIn = require('./midi-in');
const midiState = {};
const midiLoadAt = {};   // ultimo LOAD MIDI per deck (vedi messaggi 'audio')
let midiMqtt = null;
try {
  midiMqtt = require('mqtt').connect(process.env.PLANCIA_MQTT || 'mqtt://127.0.0.1:11883',
    { clientId: `plancia-bridge-midi-${process.pid}`, reconnectPeriod: 3000, connectTimeout: 5000 });
  midiMqtt.on('error', () => { /* riprova da solo */ });
} catch { /* pacchetto mqtt mancante: PANIC/GO/BACK solo OSC */ }
function onMidi(m, port) {
  const role = devCfgLib.roleOf(port, devCfg);
  if (role === 'off') return;
  diag.midi(port, m);
  broadcast({ type: 'midi_in', port, ...m });
  // la Z1 comanda la Console Audio; le sue mappature "Impara MIDI" restano possibili
  audioMidi.onMidi(m, port, role);
  const r = midiIn.midiActions(m, persistedState?.layout, midiState, { laserId: process.env.LASER_ID || 'laser-ops' });
  for (const o of r.osc) {
    if (laserLive(o.address, o.args)) { broadcast({ type: 'osc', address: o.address, args: o.args, channel: o.channel, echo: true }); continue; }
    const to = routeOf(o.address, o.channel);
    if (to) udp.send(encode(o.address, o.args), to.port, to.host, () => {});
    broadcast({ type: 'osc', address: o.address, args: o.args, channel: o.channel, echo: true });
  }
  for (const q of r.mqtt) if (midiMqtt) midiMqtt.publish(q.topic, JSON.stringify(q.payload));
  // mappature dei controller del progetto (control-map.js): Show, luci, Regia, LED degli APC
  const c = control.onMidi(m, port);
  // MANO MIA e PANIC (mano-mia.js): il nero e' gia' partito qui sopra, il modulo lo completa e lo tiene
  for (const a of new Set([...(r.hits.includes('panic') ? ['panic'] : []), ...(c?.azioni || [])])) {
    if (a === 'panic') mano.panic(`MIDI ${port}`);
    else if (a === 'panic.off') mano.togli(`MIDI ${port}`);
    else if (a === 'mano.riprendi') mano.riprendi(null, `MIDI ${port}`);
    else mano.prendi(a === 'mano' ? null : a.slice(5), `MIDI ${port}`);
  }
  const acts = r.hits.filter(h => midiIn.ACTIONS.includes(h));
  if (acts.length) console.log(`MIDI ${acts.join(', ').toUpperCase()} da "${port}"`);
}
// nessuna esclusione automatica: un controller (es. APC40) ha lo stesso nome in
// ingresso e in uscita, e la Plancia non rimanda in MIDI cio' che arriva dal MIDI
// (niente anelli). Con una porta virtuale di loopback limitare con MIDI_IN.
// mappature dei controller (control-live.js): prima di startMidiIn, che chiama onPorts subito
function sendOscOut(address, args, channel = 'default') {
  if (laserLive(address, args)) { broadcast({ type: 'osc', address, args, channel, echo: true }); return; }
  const to = routeOf(address, channel);
  if (to) udp.send(encode(address, args), to.port, to.host, () => {});
  control.observeOsc(address, args);
  broadcast({ type: 'osc', address, args, channel, echo: true });
}
const control = require('./control-live').startControl({
  getLayout: () => persistedState?.layout, sendOsc: sendOscOut, timed: diag.timed,
  publish: (topic, payload) => { if (midiMqtt) midiMqtt.publish(topic, JSON.stringify(payload)); },
  videoPort: VIDEO_ENGINE.port, onVideoUp: () => mano.videoSu(),
});
// MANO MIA e PANIC completo (mano-mia.js): un posto solo per Plancia, app Show e pad MIDI
const mano = require('./mano-mia').startManoMia({
  layout: runLayout, quale: () => (showRun ? 'show:' + (showRun.file || showRun.name) : 'progetto:' + (persistedState?.layout?._projectId || '')),
  attiva: attivaTracce, dmxId: () => dmxMaster.id(), stato: id => dmxMaster.stato(id), osc: (a, args) => sendOscOut(a, args),
  mqtt: (topic, o, opt) => { if (!midiMqtt?.connected) return false; midiMqtt.publish(topic, JSON.stringify(o), opt || {}); return true; },
  video: { send: c => control.video(c), stato: () => control.videoStato() },
  auto: { lascia: () => audioAuto.lascia(), riprendi: a => audioAuto.command({ action: 'start', ...a }) },
  laserId: process.env.LASER_ID || 'laser-ops', patchdeckId: process.env.PATCHDECK_ID || 'td-pd-pc-win',
  file: path.join(path.dirname(STATE_FILE), 'mano.json'),
  broadcast: m => { broadcast(m); control.mano(m.state); },
});
dmxMaster.onChange(() => mano.ridillo());
midiMqtt?.on('connect', () => mano.ridillo());
// colore delle scene anche sui gruppi luci che la scena non conosce (luci-palette.js)
require('./luci-palette').startLuciPalette({ mqtt: midiMqtt, id: () => dmxMaster.id() });
const midiPorts = midiIn.startMidiIn({ onMessage: onMidi, isOff: name => devCfgLib.roleOf(name, devCfg) === 'off',
  // la prima scansione gira dentro startMidiIn, prima che midiPorts esista: il resto al giro dopo
  // porte cambiate: anche l'uscita dei LED della Z1 si riapre (dopo un riattacco la vecchia non arriva piu')
  onPorts: inputs => { control.onPorts(inputs); broadcast({ type: 'midi_ports', inputs }); setImmediate(() => { if (!midiOut) openMidiOut(); try { audioMidi.reopen(); } catch { /* non ancora pronto */ } broadcast(devicesMsg()); }); } });
// finestra "Controller MIDI e schede audio" della Plancia (src/97-devices.js)
function devicesMsg() {
  const open = midiPorts.ports();
  const names = [...new Set([...midiPorts.available(), ...Object.keys(devCfg.midi.roles)])];
  return { type: 'devices', roles: devCfgLib.ROLES, env: { midiOut: process.env.MIDI_OUT || '', midiIn: process.env.MIDI_IN || '' }, midi: {
    inputs: names.map(name => ({ name, present: midiPorts.available().includes(name), open: open.includes(name), role: devCfgLib.roleOf(name, devCfg), auto: devCfgLib.autoRole(name) })),
    outputs: midiOutList, out: devCfg.midi.out, outActive: midiOutName } };
}

wss.on('connection', (ws, req) => {
  // la pagina dice quale revisione ha gia' (dall'HTML): se e' l'ultima, niente stato nel hello
  const rev = +new URL(req.url, 'http://x').searchParams.get('rev');
  ws.send(hello(Number.isSafeInteger(rev) && rev > 0 ? rev : null));
  ws.send(showRunMsg());
  ws.send(JSON.stringify({ type: 'midi_ports', inputs: midiPorts.ports() }));
  audioLib.playlists().then(playlists => { if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'audio_playlists', playlists })); });
  ws.send(JSON.stringify({ type: 'audio_auto', state: audioAuto.state() }));
  ws.send(JSON.stringify({ type: 'audio_analyze', state: audioAnalyze.state() }));
  ws.send(JSON.stringify({ type: 'audio_played', state: audioPlayed.state() }));
  ws.on('message', data => {
    let m; try { m = JSON.parse(data); } catch { return; }
    if (m.type === 'shared_state') {
      if (!validSharedState(m.state) || !Number.isSafeInteger(m.clientRevision) || m.clientRevision < 0) {
        if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'shared_error', message: 'Stato Plancia condiviso non valido.' }));
        return;
      }
      saveSharedState(m.state, ws, m.clientRevision);
    } else if (m.type === 'shared_patch') {
      if (!validSharedPatch(m.patch) || !Number.isSafeInteger(m.clientRevision) || m.clientRevision < 0 ||
          (m.patch.layout && !sharedState.layout && !Array.isArray(m.patch.layout.set.pages))) {
        if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'shared_error', message: 'Modifica del layout condiviso non valida.' }));
        return;
      }
      applySharedPatch(m.patch, ws, m.clientRevision);
    } else if (m.type === 'gaia_cue_test') {
      gaiaTimeline?.test(m.cue);   // prova di una cue dall'editor della traccia Gaia
    } else if (m.type === 'video_cue_table_send') {
      videoTimeline?.sendTable();
    } else if (m.type === 'head_motion') {
      if (m.action === 'play') headMotion.play(m.scene, m.bpm); else if (m.action === 'stop') headMotion.stop();
    } else if (m.type === 'chase') {
      if (m.action === 'play') chase.play(m.chase, m.bpm); else if (m.action === 'stop') chase.stop();
    } else if (m.type === 'audio_playlists_set') {
      // playlist della Console Audio: salvate dal bridge, rimandate a tutti i tablet
      audioLib.savePlaylists(m.playlists).then(playlists => broadcast({ type: 'audio_playlists', playlists }),
        err => { if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'audio_error', message: err.message })); });
    } else if (m.type === 'audio_analyze') {
      const fail = e => { if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'audio_error', message: 'Analisi: ' + e.message })); };
      if (m.action === 'stop') audioAnalyze.stop();
      else if (m.action === 'start') audioAnalyze.start({ folder: typeof m.folder === 'string' ? m.folder : '', force: !!m.force }).catch(fail);
      else if (m.action === 'track') audioLib.library().then(ts => {   // rianalisi avanzata di un brano
        const t = ts.find(x => x.id === m.id); if (!t) throw new Error('brano non in libreria');
        return audioAnalyze.start({ file: t.path, range: typeof m.range === 'string' ? m.range : '', unlock: !!m.unlock });
      }).catch(fail);
    } else if (m.type === 'audio_played_reset') {
      audioPlayed.reset();
    } else if (m.type === 'audio_roots_set') {
      // analyze: cartella appena aggiunta da analizzare subito (dopo il salvataggio, se no non e' ancora ammessa)
      audioLib.saveMusicRoots(m.roots).then(() => audioLib.library(true)).then(() => { broadcast({ type: 'audio_roots_changed' }); if (typeof m.analyze === 'string') return audioAnalyze.start({ folder: m.analyze }); }).catch(e => { if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'audio_error', message: 'Cartelle musica: ' + e.message })); });
    } else if (m.type === 'audio_auto') {
      const err = audioAuto.command(m);
      if (err && ws.readyState === 1) ws.send(JSON.stringify({ type: 'audio_error', message: 'Autoplay: ' + err }));
    } else if (m.type === 'devices_get') {
      openMidiOut();
      if (ws.readyState === 1) ws.send(JSON.stringify(devicesMsg()));
    } else if (m.type === 'devices_set' && m.midi && typeof m.midi === 'object') {
      try { devCfg = devCfgLib.save(DEVICES_FILE, { midi: { ...devCfg.midi, ...m.midi } }); } catch (e) { if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'audio_error', message: 'Controller MIDI non salvati: ' + e.message })); return; }
      console.log(`Controller MIDI: ruoli ${JSON.stringify(devCfg.midi.roles)}, uscita ${devCfg.midi.out || 'automatica'}`);
      midiPorts.rescan(); openMidiOut(); audioMidi.reopen();
      broadcast(devicesMsg());
    } else if (m.type === 'audio') {
      // LOAD dalla Party Mix (52-audio-console.js): ogni tablet con la Console Audio aperta lo manda;
      // vale il primo, gli altri per 0,8 s si scartano
      if (m.via === 'midi' && m.cmd === 'deck.load') {
        const now = Date.now(), k = 'load' + m.deck;
        if (now - (midiLoadAt[k] || 0) < 800) return;
        midiLoadAt[k] = now;
      }
      if (!audioEngine.send(m) && ws.readyState === 1) ws.send(JSON.stringify({ type: 'audio_error', message: 'Motore audio non collegato.' }));
    } else if (m.type === 'tempo' && +m.bpm > 0) {
      headMotion.tempo(+m.bpm); chase.tempo(+m.bpm);
    } else if (m.type === 'osc' && typeof m.address === 'string' && m.address.startsWith('/')) {
      const args = Array.isArray(m.args) ? m.args : [];
      const channel = typeof m.channel === 'string' ? m.channel : 'default';
      control.observeOsc(m.address, args);
      if (laserLive(m.address, args)) { broadcast({ type: 'osc', address: m.address, args, channel, echo: true }, ws); return; }
      const to = routeOf(m.address, channel);
      if (!to) {
        if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'error', message: `Canale OSC "${channel}" non configurato.` }));
        return;
      }
      udp.send(encode(m.address, args), to.port, to.host, error => {
        if (error && ws.readyState === 1) ws.send(JSON.stringify({ type: 'error', message: `Invio OSC fallito su ${to.host}:${to.port}: ${error.message}` }));
      });
      broadcast({ type: 'osc', address: m.address, args, channel, echo: true }, ws); // altri tablet restano allineati
    } else if (m.type === 'config' && m.host && m.port) {
      if (!validPort(+m.port)) {
        if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'error', message: 'Porta OSC predefinita non valida.' }));
        return;
      }
      target = { host: String(m.host), port: +m.port };
      if (m.gaiaHost && validPort(+m.gaiaPort)) gaiaOsc = { host: String(m.gaiaHost), port: +m.gaiaPort };
      if (Array.isArray(m.channels)) oscChannels = channelsFromConfig(m.channels);
      console.log(`OSC in uscita → ${target.host}${target.host === 'auto' ? ' (' + defaultTarget().host + ')' : ''}:${target.port} · /gaia/... → ${gaiaOsc.host}:${gaiaOsc.port}`);
      for (const c of wss.clients) if (c.readyState === 1) c.send(hello());
    } else if (m.type === 'midi_fake' && process.env.PLANCIA_MIDI_FAKE === '1') {
      // solo per i test (test/midi-learn.js): un messaggio come da un controller
      const n = midiIn.normalize(m.midiType, m.msg || {});
      if (n) onMidi(n, 'finto');
    } else if (m.type === 'midi' && midiOut) {
      midiOut.send('cc', { controller: m.cc & 127, value: m.value & 127, channel: ((m.ch || 1) - 1) & 15 });
    }
  });
});

udp.on('message', (buf, rinfo) => {
  try {
    for (const msg of decode(buf)) {
      const channel = channelFromSource(rinfo.address);
      if (msg.address) control.observeOsc(msg.address, msg.args);
      broadcast({ type: 'osc', ...msg, ...(channel !== undefined ? { channel } : {}) });
    }
  } catch { /* pacchetto non valido */ }
});
udp.on('error', e => console.error('UDP:', e.message));
udp.bind(OSC_IN, () => udp.setBroadcast(true));

server.listen(PORT, () => {
  const ips = Object.values(os.networkInterfaces()).flat().filter(i => i && i.family === 'IPv4' && !i.internal).map(i => i.address);
  console.log('\nPlancia bridge attivo');
  console.log(`  Apri sul tablet:  ${ips.map(ip => `http://${ip}:${PORT}`).join('  ') || `http://localhost:${PORT}`}`);
  console.log(`  OSC in uscita →  ${target.host}:${target.port}${target.host === 'auto' ? ' (segue la DMX Master accesa)' : ''}`);
  console.log(`  OSC /gaia/... →  ${gaiaOsc.host}:${gaiaOsc.port} (Gaia, osc_bridge)`);
  console.log(`  Stato Plancia:   ${STATE_FILE}`);
  console.log(`  OSC in ingresso: porta UDP ${OSC_IN}`);
  console.log(`  MIDI out:        ${midiOut ? midiOutName : midiLib ? 'nessuna porta in uscita (MIDI_OUT per sceglierla)' : 'disattivato (npm i easymidi per abilitarlo)'}`);
  console.log(`  MIDI in:         ${midiPorts.ports().join(', ') || 'nessuna porta (si aprono da sole quando compaiono)'}\n`);
});

module.exports = { encode, decode };
