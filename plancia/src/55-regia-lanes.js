/* ---------- corsie REGIA della timeline dello show: il montaggio della Regia, in sola lettura ---------- */
// 12/12/2026, punto d'unione Plancia / Show / Regia (docs/regia-standalone.md): il montaggio video del
// progetto si fa nella Regia nativa (gaia-regia --progetto, "Apri in Regia") e sta in un file a parte,
// data/regia/<progetto>.regia.json (bridge /api/show/regia-set). Qui si vede allineato alle altre
// tracce: Nero, una corsia per canale con le clip, audio, cue di scena. Non si modifica dalla Plancia.
// Dichiarazioni function: il primo render avviene prima che i moduli siano valutati.
var RGS = RGS || { id: null, set: null, mtime: 0, at: 0, loading: false, err: '' };
const RG_COLORS = ['#3a8fd8', '#e0703a', '#3ab070', '#d04a8a', '#8a6ad8', '#c0b030', '#30b0b8', '#d85050'];
const RG_GENS = { plasma: 'Plasma', tunnel: 'Tunnel', bars: 'Barre', particles: 'Particelle', noise: 'Rumore', gradient: 'Gradiente', grid: 'Griglia', testcard: 'Test card', solid: 'Colore', black: 'Nero', text: 'Testo', strobe: 'Strobo' };
function rgSrcText(src) {
  src = String(src || '');
  if (src.startsWith('m:') || src.startsWith('a:')) return src.slice(2).split(/[\\/]/).pop();
  if (src.startsWith('ndi:')) return 'NDI ' + src.slice(4);
  if (src.startsWith('cam:')) return 'Webcam';
  return RG_GENS[src] || src || '—';
}
// il set del progetto aperto: chiesto al bridge ogni 5 s (solo la data, il set se e' cambiato)
function rgEnsure(force) {
  const id = L._projectId || null;
  if (RGS.loading || (!force && id === RGS.id && now() - RGS.at < 5000)) return;
  if (id !== RGS.id) { RGS.set = null; RGS.mtime = 0; }
  RGS.loading = true; RGS.at = now();
  const same = id === RGS.id && RGS.mtime > 0;
  fetch('/api/show/regia-set' + (id ? '?id=' + encodeURIComponent(id) + (same ? '&since=' + RGS.mtime : '') : ''), { cache: 'no-store' })
    .then(r => r.json()).then(j => {
      const before = RGS.id + ':' + RGS.mtime;
      RGS.id = id; RGS.err = j.ok ? '' : (j.error || 'errore');
      if (!j.unchanged) { RGS.set = j.set || null; RGS.mtime = j.mtime || 0; }
      if (before !== RGS.id + ':' + RGS.mtime) refreshShowTimelines();
    })
    .catch(e => { RGS.err = e.message; })
    .finally(() => { RGS.loading = false; });
}
function rgTracks() {
  const tr = RGS.set && RGS.set.tl && Array.isArray(RGS.set.tl.tracks) ? RGS.set.tl.tracks : [];
  const has = x => Array.isArray(x.items) && x.items.length > 0;
  return [
    ...tr.filter(x => x.type === 'black' && has(x)),
    ...tr.filter(x => x.type === 'clip' && has(x)).sort((a, b) => (a.ch || 0) - (b.ch || 0)),
    ...tr.filter(x => x.type === 'audio' && has(x)),
    ...tr.filter(x => x.type === 'cue' && has(x)),
  ];
}
function rgCount() { rgEnsure(); return rgTracks().reduce((n, x) => n + x.items.length, 0); }
function rgBlocks(x, D) {
  const ic = x.type === 'black' ? '#5d6573' : x.type === 'audio' ? '#c9a640' : x.type === 'cue' ? '#e0a030' : RG_COLORS[(x.ch || 0) % RG_COLORS.length];
  return x.items.map(it => {
    const t = +it.t || 0;
    if (x.type === 'cue') return `<div class="tl-blk" style="left:${t / D * 100}%;width:${Math.max(.4, Math.max(+it.f || 0, 1) / D * 100)}%;--ic:${ic}"><span>Scena ${(+it.k || 0) + 1}</span><em>${it.f ? `dissolvenza ${it.f} s` : ''}</em></div>`;
    const d = Math.max(.05, +it.d || 1);
    const name = x.type === 'black' ? 'Nero' : it.txt && it.txt.text ? it.txt.text : rgSrcText(it.src) + (it.look?.nome ? ' · ' + it.look.nome : '');
    // look del catalogo di Gaia: la sua miniatura come sfondo
    const th = /^[\w/-]+$/.test(it.look?.id || '') ? `/catalogo/img/${it.look.id.replace('/', '--')}.jpg` : '';
    const info = [it.fi ? `entra ${it.fi} s` : '', it.fo ? `esce ${it.fo} s` : '', it.ar === false ? 'non audioreattiva' : it.aud ? 'FX audio' : ''].filter(Boolean).join(' · ');
    return `<div class="tl-blk${th ? ' tl-th' : ''}" style="left:${t / D * 100}%;width:${Math.max(.4, d / D * 100)}%;--ic:${ic}${th ? `;--th:url('${th}')` : ''}" title="${esc(name)} · ${formatCueTime(t)} → ${formatCueTime(t + d)}${info ? ' · ' + esc(info) : ''}"><span>${esc(name)}</span><em>${esc(info)}</em></div>`;
  }).join('');
}
function rgLaneHtml(w, D) {
  rgEnsure();
  const tracks = rgTracks(), name = x => x.type === 'black' ? 'NERO' : x.type === 'audio' ? 'AUDIO' : x.type === 'cue' ? 'SCENE' : 'CH' + ((x.ch || 0) + 1);
  const open = w.readonly ? '' : '<button class="tl-vcue" data-act="rgopen" title="Apri il montaggio del progetto nella Regia (su questo PC della Plancia)">REGIA ↗</button>';
  const msg = !L._projectId ? 'nessun progetto aperto: il montaggio della Regia è per progetto'
    : RGS.err ? 'set della Regia non letto: ' + RGS.err
    : RGS.id !== L._projectId ? 'carico il montaggio…'
    : !RGS.set ? 'nessun montaggio: REGIA ↗ apre la Regia, Salva lo crea'
    : 'montaggio vuoto';
  const ph = '<div class="tl-ph tl-rgph"></div>';
  const tip = ' title="Montaggio della Regia, sola lettura: si cambia nella Regia (REGIA ↗)"';
  // progetto con la traccia VIDEO MOTORE e senza montaggio: si puo' convertire (bridge regia-export.js)
  const conv = !w.readonly && L._projectId && RGS.id === L._projectId && !RGS.set && !RGS.err && typeof evDoc === 'function' && evDoc().cues.length
    ? '<button class="tl-vcue" data-act="rgconvert" title="Crea il montaggio della Regia dalla traccia VIDEO MOTORE (e AUDIO) di questo progetto">CONVERTI</button>' : '';
  if (!tracks.length) return `<div class="tl-trk tl-rg"><div class="tl-vhead"><span class="k">REGIA</span>${open}${conv}</div><div class="tl-vlane tl-rglane"${tip}><div class="tl-cues"></div><span class="tl-vst">${esc(msg)}</span>${ph}</div></div>`;
  return tracks.map((x, i) => `<div class="tl-trk tl-rg"><div class="tl-vhead"><span class="k">REGIA · ${name(x)}</span>${i === 0 ? open : ''}</div><div class="tl-vlane tl-rglane"${tip}><div class="tl-cues">${rgBlocks(x, D)}</div>${ph}</div></div>`).join('');
}
function paintRegiaLane(el, w, D, t) {
  // 24/12: il controllo dei 5 s si faceva solo ridisegnando la timeline (rgLaneHtml/rgCount): un
  // montaggio salvato nella Regia non arrivava finche' qualcos'altro non la ridisegnava. Qui gira a
  // ogni fotogramma (rgEnsure chiede al bridge al massimo ogni 5 s, e solo la data del file).
  if (el.querySelector('.tl-rg')) rgEnsure();
  if (D > 0) el.querySelectorAll('.tl-rgph').forEach(p => { p.style.left = Math.max(0, Math.min(1, t / D)) * 100 + '%'; });
}
// tornando sulla Plancia (di solito dopo "Salva" nella Regia): subito, senza aspettare i 5 s
if (typeof addEventListener === 'function') { // nei test (vm) non c'e' window
  addEventListener('focus', () => { if (L && L._projectId) rgEnsure(true); });
  document.addEventListener('visibilitychange', () => { if (!document.hidden && L && L._projectId) rgEnsure(true); });
}
async function regiaConvert() {
  if (!await uiConfirm(`Creo il montaggio della Regia di "${L._projectName || 'progetto'}" dalla traccia VIDEO MOTORE?\nLe clip vanno su CH1 e CH2 alternati, con le stesse dissolvenze; la traccia AUDIO diventa l'audio della Regia. VIDEO MOTORE resta nel progetto, ma non si vede più: il video è quello del montaggio.`, { ok: 'CONVERTI' })) return;
  try {
    const j = await fetch('/api/show/regia-convert', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}' }).then(r => r.json());
    if (!j.ok) { showError('Montaggio non creato: ' + (j.error || 'errore')); return; }
    const r = j.report || {}, miss = (r.missing || []).length, pd = r.skipped?.patchdeck || 0;
    showInfo(`Montaggio creato: ${r.clips || 0} clip video, ${r.audio || 0} audio${miss ? `, ${miss} file non trovati` : ''}${pd ? `, ${pd} cue PatchDeck non passano` : ''}${r.veloci?.length ? `, ${r.veloci.length} brani nella Regia restano a velocità naturale` : ''}. Si cambia nella Regia (REGIA ↗).`);
    rgEnsure(true);
  } catch (e) { showError('Montaggio non creato: ' + e.message); }
}
async function regiaOpen() {
  if (!L._projectId) { showError('Apri o salva prima un progetto: il montaggio della Regia è del progetto.'); return; }
  try {
    const j = await fetch('/api/show/regia-open', { method: 'POST' }).then(r => r.json());
    if (!j.ok) { showError(j.error || 'Regia non avviata'); return; }
    showInfo(`Regia aperta sul PC della Plancia, col montaggio di "${L._projectName || 'progetto'}". Salva nella Regia e qui si aggiorna.`);
    RGS.at = 0;
  } catch (e) { showError('Regia non avviata: ' + e.message); }
}
