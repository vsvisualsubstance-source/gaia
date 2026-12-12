'use strict';
// Esporta per Regia Standalone (12/12/2026): dal progetto della Plancia un set nel formato della
// Regia v8, quello che la Regia Standalone apre con "Apri…" (regia-native/src/set.rs).
//
// Cosa passa:
//   - traccia VIDEO MOTORE (layout.engineVideoTimeline): le stesse clip che il bridge manda al
//     motore (engineClips: tempi, dissolvenze incrociate, punto di ingresso), sulla timeline della
//     Regia a canali alternati CH1 / CH2. Generatori, file (m:), NDI e webcam come sono.
//   - traccia AUDIO (layout.audioTimeline): gli stessi segmenti della timeline audio del bridge
//     (audioSegments: brani e playlist, dissolvenze) su una traccia audio della Regia.
// Cosa no: la traccia PatchDeck (patch di TouchDesigner, non file), luci, laser, teste.
// I file vanno con il percorso intero: nei bin dei canali (video) e nella bin audio (abin); le clip
// li chiamano per nome, come la v8 ("m:clip.mp4", "a:brano.mp3"), o per percorso se due file
// diversi hanno lo stesso nome.

const path = require('path');
const { engineClips } = require('./engine-video-timeline');
const { audioSegments } = require('./audio-timeline');

const r2 = x => Math.round(x * 100) / 100;
const base = p => p.split(/[\\/]/).pop();

function chan(bin) {
  return {
    src: 'black', hue: 0, ab: 'T', fader: 1, blend: 'source-over', speed: 1, vol: 1, amute: false, fit: 'cover',
    fx: { zoom: 1, rot: 0, fhue: 0, hspin: 0, inv: 0, blur: 0, bri: 100, con: 100, sat: 100, noise: 0, deform: 0, dfreq: 4 },
    bin,
  };
}

// nome per la clip: il nome del file, o il percorso intero se il nome e' gia' di un altro file
function namer(prefix) {
  const used = new Map();
  return abs => {
    const n = base(abs), k = n.toLowerCase(), had = used.get(k);
    if (had === undefined) used.set(k, abs.toLowerCase());
    return prefix + (had === undefined || had === abs.toLowerCase() ? n : abs);
  };
}

/**
 * layout: progetto della Plancia. opt: {name, videoFile(rel) -> percorso|null,
 * audioFile(id) -> Promise<percorso>, lens: Map id -> secondi, lists: Map playlist -> [id], titles}
 * -> {set, report: {clips, audio, missing: [..], skipped: {patchdeck, stop}}}
 */
async function regiaSet(layout, opt = {}) {
  const report = { clips: 0, audio: 0, missing: [], skipped: { patchdeck: 0 } };
  const bins = [[], []], abin = [];
  const vName = namer('m:'), aName = namer('a:');
  let nid = 10, end = 0;

  // video del motore: clip alternate su CH1 e CH2 (la dissolvenza incrociata vuole due canali)
  const clipTracks = [[], []];
  const ev = layout?.engineVideoTimeline?.cues || [];
  const clips = engineClips(ev);
  clips.forEach((c, i) => {
    let src = c.src;
    if (src.startsWith('m:')) {
      const rel = src.slice(2), abs = opt.videoFile ? opt.videoFile(rel) : null;
      if (!abs) { report.missing.push(rel); return; }
      const p = abs.replace(/\\/g, '/');
      if (!bins[i % 2].includes(p)) bins[i % 2].push(p);
      src = vName(p);
    }
    // ultima clip senza fine: 60 s (nella Plancia resta in onda finche' non arriva altro)
    const d = c.d >= 1e5 ? 60 : c.d;
    const it = { id: ++nid, t: r2(c.t), d: r2(d), src, fi: r2(c.fi), fo: r2(Math.min(c.fo, d)), op: 1, in: r2(c.in || 0) };
    if (c.label) it.label = c.label;
    clipTracks[i % 2].push(it);
    end = Math.max(end, c.t + d);
    report.clips++;
  });

  // audio: i segmenti della timeline audio del bridge. Brani senza analisi (durata) e playlist che
  // non ci sono li salta anche il bridge: qui finiscono nel resoconto
  const audioItems = [], lens = opt.lens || new Map(), lists = opt.lists || new Map();
  for (const c of layout?.audioTimeline?.cues || []) {
    const s = c?.src || {};
    if (s.kind === 'playlist' && !lists.has(s.id)) report.missing.push(`playlist ${s.id}`);
    const ids = s.kind === 'playlist' ? (lists.get(s.id) || []) : s.kind === 'track' ? [s.id] : [];
    for (const id of ids) if (!(lens.get(id) > 0)) report.missing.push((opt.titles && opt.titles.get(id)) || `brano ${id}`);
  }
  const segs = audioSegments(layout?.audioTimeline?.cues || [], lens, lists);
  for (const s of segs) {
    if (s.stop || !s.track) continue;
    let abs = null;
    try { abs = opt.audioFile ? await opt.audioFile(s.track) : null; } catch { abs = null; }
    if (!abs) { report.missing.push((opt.titles && opt.titles.get(s.track)) || s.track); continue; }
    const p = abs.replace(/\\/g, '/');
    if (!abin.includes(p)) abin.push(p);
    const d = Math.max(0.05, (Number.isFinite(s.end) ? s.end : s.start + s.len) - s.start);
    const next = segs[segs.indexOf(s) + 1];
    const fo = next && Number.isFinite(s.end) && s.end < s.start + s.len ? Math.min(next.fade || 0, d) : 0;
    audioItems.push({ id: ++nid, t: r2(s.start), d: r2(d), src: aName(p), fi: r2(Math.min(s.fade || 0, d)), fo: r2(fo), vol: 1, in: 0 });
    end = Math.max(end, s.start + d);
    report.audio++;
  }
  report.skipped.patchdeck = (layout?.videoTimeline?.cues || []).length;

  const dur = Math.max(60, Math.ceil(end + 5));
  const tracks = [
    { id: 1, type: 'black', mute: false, items: [] },
    { id: 2, type: 'clip', ch: 0, mute: false, items: clipTracks[0] },
    { id: 3, type: 'clip', ch: 1, mute: false, items: clipTracks[1] },
  ];
  if (audioItems.length) tracks.push({ id: 4, type: 'audio', mute: false, items: audioItems });
  tracks.push({ id: 5, type: 'cue', mute: false, items: [] });
  const set = {
    setname: opt.name || layout?._projectName || 'Plancia',
    from: { app: 'plancia', project: layout?._projectName || '', exported: new Date().toISOString() },
    xf: 0, master: 1, fadeTime: 2,
    ch: [chan(bins[0]), chan(bins[1])],
    scenes: [null, null, null, null, null, null, null, null],
    abin,
    show: { cues: [], sel: -1, sb: 0, nid: 1 },
    tl: { dur, bpm: +layout?.showBpm || 120, snap: 'beat', zoom: Math.max(0.5, Math.min(14, r2(1500 / dur))), loop: false, la: 0, lb: 8, follow: true, nid: nid + 1, tracks },
  };
  return { set, report };
}

module.exports = { regiaSet };
