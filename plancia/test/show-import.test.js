'use strict';
// Show da un'altra macchina (5/12/2026): pacchetto con analisi e playlist, importazione dalla rete e
// da file, installazione dei brani nella cache della macchina che lo apre.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const http = require('http');
const sp = require('../show-package');
const si = require('../show-import');

const ID = 'aaaaaaaaaaaaaaaa';
const layout = {
  _projectName: 'Tour 26', pages: [{ widgets: [] }],
  engineVideoTimeline: { cues: [{ time: 0, src: 'm:intro.mp4' }] },
  audioTimeline: { cues: [{ time: 0, src: { kind: 'playlist', id: 'pl-uno' } }, { time: 60, src: { kind: 'track', id: ID } }] },
};

// macchina A: Plancia con un video, un brano analizzato e una playlist
function machineA(tmp) {
  const src = path.join(tmp, 'A-src'), cache = path.join(tmp, 'A-cache'), shows = path.join(tmp, 'A-shows');
  for (const d of [src, cache, shows]) fs.mkdirSync(d, { recursive: true });
  fs.writeFileSync(path.join(src, 'intro.mp4'), 'video!');
  fs.writeFileSync(path.join(src, 'brano.mp3'), 'audio!!');
  fs.writeFileSync(path.join(cache, ID + '.json'), JSON.stringify({ path: 'D:/musica/brano.mp3', title: 'Brano', grid: { bpm: 126 } }));
  fs.writeFileSync(path.join(cache, ID + '.cues.json'), JSON.stringify({ cue: 1.5, hot: [] }));
  return { src, cache, shows,
    here: { videoFile: rel => rel === 'intro.mp4' ? path.join(src, 'intro.mp4') : null,
      audioFile: async id => { if (id === ID) return path.join(src, 'brano.mp3'); throw new Error('no'); } } };
}

async function exportA(A) {
  return sp.exportShow({ format: 'gaia-show', name: 'Tour 26', layout, td: { cues: [] } }, { ...A.here, dir: A.shows, media: true, analysisDir: A.cache,
    playlists: [{ id: 'pl-uno', name: 'Apertura', tracks: [ID] }, { id: 'pl-altra', name: 'Altra', tracks: [] }] });
}

// il bridge di A, solo le strade per le altre macchine (come in bridge.js)
function serveA(A) {
  return http.createServer(async (req, res) => {
    const u = new URL(req.url, 'http://x'), q = u.searchParams;
    const json = (c, o) => { res.writeHead(c, { 'content-type': 'application/json' }); res.end(JSON.stringify(o)); };
    try {
      if (u.pathname === '/api/show/list') return json(200, { ok: true, shows: await sp.listShows(A.shows) });
      if (u.pathname === '/api/show/files') return json(200, { ok: true, files: await si.mediaFiles(q.get('file'), A.shows) });
      const f = u.pathname === '/api/show/pkg' ? path.join(A.shows, si.pkgName(q.get('file'))) : si.mediaPath(q.get('file'), q.get('rel'), A.shows);
      res.writeHead(200); fs.createReadStream(f).pipe(res);
    } catch (e) { json(400, { ok: false, error: e.message }); }
  });
}

test('il pacchetto porta analisi, punti e solo le playlist usate', async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'gaiaimp-'));
  const A = machineA(tmp);
  await exportA(A);
  const { pkg, file } = await sp.readShow('Tour_26.gaiashow.json', A.shows);
  assert.deepStrictEqual(pkg.playlists.map(p => p.id), ['pl-uno']);
  const audio = pkg.media.find(m => m.type === 'audio');
  assert.strictEqual(audio.analysis, `analysis/${ID}.json`);
  assert.ok(fs.existsSync(path.join(sp.mediaDirOf(file), 'analysis', ID + '.cues.json')));
  const files = await si.mediaFiles('Tour_26.gaiashow.json', A.shows);
  assert.deepStrictEqual(files.map(f => f.rel).sort(), ['analysis/' + ID + '.cues.json', 'analysis/' + ID + '.json', 'audio/brano.mp3', 'video/intro.mp4']);
});

test('dalla rete: scarica, poi su B i brani si installano con il percorso della copia', async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'gaiaimp-'));
  const A = machineA(tmp);
  await exportA(A);
  const srv = serveA(A);
  await new Promise(r => srv.listen(0, '127.0.0.1', r));
  const from = '127.0.0.1:' + srv.address().port;
  try {
    const list = await si.remoteList(from);
    assert.strictEqual(list.shows[0].name, 'Tour 26');
    const B = path.join(tmp, 'B-shows'), Bcache = path.join(tmp, 'B-cache');
    const steps = [];
    const r = await si.importRemote(from, list.shows[0].file, { dir: B, onProgress: st => steps.push(st) });
    assert.strictEqual(r.files, 4);
    assert.ok(steps.at(-1).done === 5 && steps.at(-1).running === false);
    assert.strictEqual(fs.readFileSync(path.join(B, 'Tour_26-media', 'audio', 'brano.mp3'), 'utf8'), 'audio!!');
    // su B nessun file e nessuna analisi: tutto dalla copia
    const { pkg, file } = await sp.readShow(r.file, B);
    const none = { videoFile: () => null, audioFile: async () => { throw new Error('no'); } };
    const m = await sp.placeMedia(pkg, file, none);
    assert.deepStrictEqual(m.missing, []);
    assert.strictEqual(m.audio.length, 1);
    assert.ok(pkg.layout.engineVideoTimeline.cues[0].src.endsWith('Tour_26-media/video/intro.mp4'));
    assert.strictEqual(await sp.installAudio(m.audio, Bcache), 1);
    const a = JSON.parse(fs.readFileSync(path.join(Bcache, ID + '.json'), 'utf8'));
    assert.ok(a.path.endsWith('Tour_26-media/audio/brano.mp3') && !a.path.includes('\\'));
    assert.strictEqual(a.grid.bpm, 126);
    assert.ok(fs.existsSync(path.join(Bcache, ID + '.cues.json')));
    // playlist: si aggiunge quella che manca, quella che c'e' resta
    const pl = sp.mergePlaylists([{ id: 'pl-mia', name: 'Mia', tracks: [] }], pkg.playlists);
    assert.deepStrictEqual(pl.list.map(p => p.id), ['pl-mia', 'pl-uno']);
    assert.deepStrictEqual(sp.mergePlaylists(pl.list, pkg.playlists).added, []);
    // seconda importazione: i file uguali non si riscaricano
    const again = await si.importRemote(from, list.shows[0].file, { dir: B });
    assert.strictEqual(again.files, 4);
  } finally { srv.close(); }
});

test('da file (chiavetta) e percorsi che escono dalla cartella rifiutati', async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'gaiaimp-'));
  const A = machineA(tmp);
  const r0 = await exportA(A);
  const B = path.join(tmp, 'B-shows');
  const r = await si.importLocal(r0.file, { dir: B });
  assert.strictEqual(r.files, 4);
  assert.strictEqual((await sp.listShows(B))[0].withMedia, true);
  assert.throws(() => si.mediaPath('Tour_26.gaiashow.json', '../A-src/intro.mp4', B), /non valido/);
  assert.throws(() => si.mediaPath('Tour_26.gaiashow.json', 'video/C:/x', B), /non valido/);
  assert.throws(() => si.pkgName('../../x.json'), /non valido/);
  // errori prima di cominciare: nello stato, per chi segue l'avanzamento
  await assert.rejects(si.importRemote('', 'Tour_26.gaiashow.json', { dir: B }), /indirizzo/);
  assert.match(si.status().error, /indirizzo/);
  await assert.rejects(si.importLocal(path.join(tmp, 'nessuno.gaiashow.json'), { dir: B }), /non trovato/);
  assert.strictEqual(si.status().running, false);
  // gia' nella cartella degli show: va bene, niente da copiare
  assert.strictEqual((await si.importLocal(path.join(B, 'Tour_26.gaiashow.json'), { dir: B })).files, 0);
  assert.strictEqual(si.baseUrl('touring'), 'http://touring:8080');
  assert.strictEqual(si.baseUrl('http://10.0.0.2:9000/'), 'http://10.0.0.2:9000');
});
