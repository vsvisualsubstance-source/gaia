'use strict';
// Set della Regia dei progetti (12/12/2026, punto d'unione Plancia / Show / Regia,
// docs/regia-standalone.md): il montaggio video di un progetto e' un set della Regia v8 in un file a
// parte, data/regia/<progetto>.regia.json. Lo apre e lo salva la Regia nativa in modalita' progetto
// (gaia-regia --progetto) attraverso il bridge; la Plancia lo mostra in sola lettura.
// Non in data/projects/: li' il bridge toglie i file .json che non sono progetti.
const fs = require('fs');
const path = require('path');

function create(dataDir) {
  const DIR = path.join(dataDir, 'regia');
  const file = id => {
    if (typeof id !== 'string' || !id || id.length > 200) throw new Error('progetto non valido');
    return path.join(DIR, encodeURIComponent(id).replace(/\*/g, '%2A') + '.regia.json');
  };
  async function read(id) {
    const f = file(id);
    try {
      const [buf, st] = await Promise.all([fs.promises.readFile(f, 'utf8'), fs.promises.stat(f)]);
      return { path: f, set: JSON.parse(buf), mtime: st.mtimeMs };
    } catch (e) {
      if (e.code === 'ENOENT') return { path: f, set: null, mtime: 0 };
      throw e;
    }
  }
  async function write(id, set) {
    if (!set || typeof set !== 'object' || Array.isArray(set) || !(Array.isArray(set.ch) || set.tl))
      throw new Error('non e\' un set della Regia');
    const f = file(id);
    await fs.promises.mkdir(DIR, { recursive: true });
    const tmp = `${f}.${process.pid}.tmp`;
    await fs.promises.writeFile(tmp, JSON.stringify(set, null, 1), 'utf8');
    await fs.promises.rename(tmp, f);
    const st = await fs.promises.stat(f);
    return { path: f, mtime: st.mtimeMs };
  }
  // copia di riserva prima di cambiare il montaggio da fuori della Regia (timeline da descrizione):
  // <id>.regia.json.prev, una sola. Se il montaggio non c'era la copia e' "null": restore allora
  // toglie quello fatto dopo. Senza copia restore non fa niente (due Annulla non cancellano nulla).
  async function backup(id) {
    const f = file(id);
    try { await fs.promises.copyFile(f, f + '.prev'); return true; }
    catch (e) {
      if (e.code !== 'ENOENT') throw e;
      await fs.promises.mkdir(DIR, { recursive: true });
      await fs.promises.writeFile(f + '.prev', 'null', 'utf8');
      return false;
    }
  }
  async function restore(id) {
    const f = file(id);
    let prev;
    try { prev = await fs.promises.readFile(f + '.prev', 'utf8'); } catch (e) { if (e.code === 'ENOENT') return { restored: false }; throw e; }
    if (prev.trim() === 'null') { await fs.promises.rm(f, { force: true }); await fs.promises.rm(f + '.prev', { force: true }); return { restored: true, removed: true }; }
    await fs.promises.rename(f + '.prev', f);
    return { restored: true };
  }
  return { DIR, file, read, write, backup, restore };
}

module.exports = { create };
