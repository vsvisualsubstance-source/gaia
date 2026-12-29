'use strict';
// Mappa dei brani (29/12/2026, docs/mappa-brani.md): si ascolta dal browser, non dai deck della Console
const $ = s => document.querySelector(s), esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const TIPI = { intro: ['Intro', '#7fa6c9'], pieno: ['Pieno', '#4fb8a0'], break: ['Break', '#a88be0'], salita: ['Salita', '#e8c04a'], drop: ['Drop', '#ff7b54'], uscita: ['Uscita', '#8a94a3'] };
const PUNTI = { in: 'Ingresso', out: 'Uscita' }, DA = { mano: 'a mano', live: 'imparato dal vivo', auto: 'calcolato' };
const ora = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
const audio = new Audio(); audio.preload = 'auto';
let tutti = [], fatte = {}, M = null, sez = [], scelta = 0, cambiato = false, timer = 0;

const api = async (u, body) => { const r = await fetch(u, body ? { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) } : { cache: 'no-store' }), j = await r.json(); if (!j.ok) throw new Error(j.error || 'errore'); return j; };
function avviso(t, err) { const a = $('#avviso'); a.textContent = t; a.className = err ? 'err' : ''; a.hidden = false; clearTimeout(timer); timer = setTimeout(() => { a.hidden = true; }, err ? 6000 : 2500); }

function lista() {
  const w = $('#q').value.toLowerCase().split(/\s+/).filter(Boolean), f = $('#f').value;
  const l = tutti.filter(t => (!f || (f === 'ok') === !!fatte[t.id]) && w.every(x => `${t.title} ${t.artist} ${t.folder}`.toLowerCase().includes(x)));
  $('#conto').textContent = `${l.length} brani · ${Object.keys(fatte).length} controllati`;
  $('#lista').innerHTML = l.slice(0, 400).map(t => `<li><button data-id="${t.id}" aria-current="${M?.id === t.id}"><b>${esc(t.title)}</b><i class="${fatte[t.id] ? 'fatto' : ''}">${fatte[t.id] === 'mano' ? '✓ corretto' : fatte[t.id] ? '✓' : ''}</i><small>${esc(t.artist || '—')}</small><i>${Math.round(t.bpm) || '?'} · ${ora(t.seconds)}</i></button></li>`).join('') + (l.length > 400 ? '<li class="dim" style="padding:10px 16px">Cerca per vedere gli altri.</li>' : '');
}
async function apri(id) {
  if (id === M?.id) return;
  if (cambiato && !confirm('Le modifiche a questo brano non sono salvate. Le lascio perdere?')) return;
  try { carica(await api('/api/brani/mappa?id=' + id)); audio.pause(); audio.src = '/api/audio/file?id=' + id; lista(); } catch (e) { avviso('Mappa non letta: ' + e.message, true); }
}
// Come mixi (song-mix.js): fader e manopole di un passaggio, imparati dal vivo o decisi qui. Vale per i brani nuovi
// messi in timeline: quelle gia' fatte tengono lo stile con cui sono nate
let S = null;
const SDA = { mano: 'Vale lo schema messo a mano.', live: 'Vale quello imparato da come mixi.', base: 'Vale lo schema di partenza.' };
async function come() {
  if (cambiato && !confirm('Le modifiche a questo brano non sono salvate. Le lascio perdere?')) return;
  try { S = await api('/api/brani/stile'); } catch (e) { return avviso('Non letto: ' + e.message, true); }
  M = null; cambiato = false; audio.pause(); lista(); $('#come').setAttribute('aria-current', 'true'); disegnaStile();
}
// battuta in cui chi entra riprende una banda (a meta' strada), null = non l'aveva tolta
const scambio = (s, k) => { const c = s.in[k], i = c.findIndex(v => v > -0.5); return i > 0 ? Math.round(i / (c.length - 1) * s.battute) : null; };
const LUNGHI = [4, 8, 16, 24, 32, 48];
function disegnaStile() {
  const s = S.stile, N = s.battute, X = b => 76 + b / N * 800, H = 74, m = S.mano || { battute: N, alti: N / 4, bassi: N / 2, netto: true };
  const riga = ([k, n], i) => { const y0 = 26 + i * H, y = v => y0 + H - 16 - (k === 'f' ? v : (v + 1) / 2) * (H - 24);
    const l = q => `<polyline class="${q}" points="${s[q][k].map((v, j) => `${X(j / (s[q][k].length - 1) * N).toFixed(1)},${y(v).toFixed(1)}`).join(' ')}"/>`;
    return `<text class="n" x="12" y="${y0 + H / 2}">${n}</text>${l('out')}${l('in')}`; };
  const passo = N <= 16 ? 2 : N <= 32 ? 4 : 8, tacche = Array.from({ length: Math.floor(N / passo) + 1 }, (_, i) => i * passo).map(b => `<line x1="${X(b)}" x2="${X(b)}" y1="22" y2="${26 + 4 * H}"/><text x="${X(b)}" y="16" text-anchor="middle">${b}</text>`).join('');
  const sel = (id, max, v) => `<select id="${id}">${Array.from({ length: max }, (_, i) => `<option${i === v ? ' selected' : ''}>${i}</option>`).join('')}</select>`;
  $('#corpo').innerHTML = `<h2>Come mixi</h2>
    <p class="sotto">Come Gaia passa da un brano all'altro nella timeline: ${N} battute. ${[['hi', 'alti'], ['lo', 'bassi']].map(([k, n]) => [n, scambio(s, k)]).filter(x => x[1]).map(([n, b]) => `${n} alla ${b}`).join(', ').replace(/^./, c => c.toUpperCase())}. ${SDA[S.da]}</p>
    <svg class="stile" viewBox="0 0 900 ${34 + 4 * H}" role="img" aria-label="Fader, alti, medi e bassi del brano che entra e di quello che esce, battuta per battuta">${tacche}${[['f', 'Fader'], ['hi', 'Alti'], ['mid', 'Medi'], ['lo', 'Bassi']].map(riga).join('')}</svg>
    <p class="leg"><b class="in">Brano che entra</b> · <b class="out">brano che esce</b> · numeri in alto: battute</p>
    <div class="riga"><button class="sc" data-stile="live" aria-pressed="${!S.mano}">Impara da come mixo</button><button class="sc" data-stile="mano" aria-pressed="${!!S.mano}">Decido io</button></div>
    ${S.mano ? `<div class="riga" id="sm"><label>Lungo<select id="sb">${LUNGHI.map(b => `<option value="${b}"${b === m.battute ? ' selected' : ''}>${b} battute</option>`).join('')}</select></label>
      <label>Alti dalla battuta ${sel('sa', m.battute, m.alti)}</label><label>Bassi dalla battuta ${sel('sl', m.battute, m.bassi)}</label>
      <label><input type="checkbox" id="sn"${m.netto ? ' checked' : ''}> bassi scambiati in una battuta</label></div>`
    : `<p class="dim">${S.n < 3 ? `Passaggi registrati: ${S.n}. Ne servono almeno 3 simili: mixa a mano dalla Console o dal controller, con timeline e autoplay spenti.` : `Passaggi registrati: ${S.n}.${S.live ? '' : ' Sono troppo diversi fra loro per lunghezza: ne servono 3 simili.'}`}</p>`}
    ${Object.keys(S.brani).length ? `<p class="dim">Mixati a modo loro: ${Object.keys(S.brani).map(id => esc(tutti.find(t => t.id === id)?.title || 'brano fuori libreria')).join(', ')}.</p>` : ''}
    <div class="riga fondo">${S.n ? '<button data-stile="scorda">Dimentica i passaggi registrati</button>' : ''}<span class="dim">Le timeline già fatte restano com'erano.</span></div>`;
}
async function salvaStile(corpo, detto) { try { S = await api('/api/brani/stile', corpo); disegnaStile(); avviso(detto); } catch (e) { avviso('Non salvato: ' + e.message, true); } }
document.addEventListener('change', e => {
  if (!e.target.closest('#sm')) return; const id = e.target.id, N = +$('#sb').value, lungo = id === 'sb';
  salvaStile({ mano: { battute: N, alti: lungo ? N / 4 : +$('#sa').value, bassi: lungo ? N / 2 : +$('#sl').value, netto: $('#sn').checked } }, 'Salvato.').then(() => $('#' + id)?.focus());
});
function carica(m) { S = null; $('#come').removeAttribute('aria-current'); M = m; sez = m.sezioni.map(s => ({ t: s.t, tipo: s.tipo })); scelta = 0; cambiato = false; pagina(); }
const fine = i => (i + 1 < sez.length ? sez[i + 1].t : M.seconds);
// aggancio alla battuta piu' vicina
const battuta = t => Math.max(0, Math.min(M.seconds, M.battuta ? M.inizio + Math.round((t - M.inizio) / M.battuta) * M.battuta : t));

function pagina() {
  $('#corpo').innerHTML = `<h2>${esc(M.title)}</h2>
    <p class="sotto">${esc(M.artist || '—')} · ${Math.round(M.bpm * 10) / 10} BPM · ${ora(M.seconds)}${M.mano ? ' · corretta a mano' : ''}${M.note?.length ? ` · <span class="nota">${esc(M.note.join('; '))}</span>` : ''}</p>
    ${sez.length ? `<div class="brano" id="br"><div class="fascia" id="fa"></div><canvas id="cv"></canvas><div class="testina" id="te"></div></div>
    <div class="riga"><button class="primo" id="play">▶ Ascolta</button><span class="ora" id="ora">0:00</span>
      <button id="prima">Cambio prima</button><button id="dopo">Cambio dopo</button><span class="dim">parte 2 battute prima del cambio</span></div>
    <div class="riga tipi" id="tipi" role="group" aria-label="Tipo della sezione scelta">${Object.entries(TIPI).map(([k, [n, c]]) => `<button data-tipo="${k}" style="--c:${c}">${n}</button>`).join('')}</div>
    <div class="riga"><button id="taglia">Taglia alla testina</button><button id="unisci">Togli il confine a sinistra</button></div>
    ${M.mix ? `<div class="punti" role="group" aria-label="Ingresso e Uscita"></div>` : ''}
    <div class="riga fondo"><button class="primo" id="ok">Va bene così</button><button id="auto">Rimetti quella automatica</button><span class="dim" id="stato"></span></div>`
    : '<p class="vuoto">Per questo brano manca l\'analisi: falla dalla Console Audio, "Analizza…".</p>'}`;
  if (sez.length) disegna();
}
function disegna() {
  const D = M.seconds, fa = $('#fa');
  fa.innerHTML = sez.map((s, i) => { const b = Math.round((fine(i) - s.t) / (M.battuta || 2)); return `<button class="sez" data-i="${i}" aria-pressed="${i === scelta}" title="${TIPI[s.tipo][0]} · ${ora(s.t)} · ${b} battute" style="left:${s.t / D * 100}%;width:${(fine(i) - s.t) / D * 100}%;--c:${TIPI[s.tipo][1]}">${TIPI[s.tipo][0]}<small>${ora(s.t)} · ${b}</small></button>`; }).join('');
  document.querySelectorAll('.conf').forEach(x => x.remove());
  sez.forEach((s, i) => { if (i) $('#br').insertAdjacentHTML('beforeend', `<button class="conf" data-c="${i}" style="left:${s.t / D * 100}%" aria-label="Confine a ${ora(s.t)}: frecce per spostarlo di una battuta"></button>`); });
  punti(); onda();
  document.querySelectorAll('[data-tipo]').forEach(b => b.setAttribute('aria-pressed', b.dataset.tipo === sez[scelta].tipo));
  $('#unisci').disabled = !scelta; $('#auto').disabled = !M.mano && !cambiato;
  $('#stato').textContent = cambiato ? 'Modifiche da salvare: premi "Va bene così".' : fatte[M.id] ? 'Controllato.' : '';
}
// Ingresso e Uscita: valgono anche nelle Console e per la timeline; si salvano subito, da soli
function punti() {
  document.querySelectorAll('.pt').forEach(x => x.remove()); const x = M.mix, box = $('.punti'); if (!x || !box) return;
  for (const k in PUNTI) $('#br').insertAdjacentHTML('beforeend', `<button class="pt ${k} ${x.da[k]}" data-p="${k}" style="left:${x[k] / M.seconds * 100}%" aria-label="${PUNTI[k]} a ${ora(x[k])}, ${DA[x.da[k]]}: frecce per spostarlo di una battuta">${PUNTI[k]}</button>`);
  box.innerHTML = Object.entries(PUNTI).map(([k, n]) => `<div class="riga"><b class="${x.da[k]}">${n} ${ora(x[k])}</b><span class="dim">${DA[x.da[k]]}</span>
    <button data-sente="${k}">Ascolta</button><button data-metti="${k}">Metti alla testina</button>${x.da[k] === 'mano' ? `<button data-togli="${k}">Togli</button>` : ''}</div>`).join('')
    + `<p class="dim">${x.prove ? `Suonato dal vivo ${x.prove === 1 ? 'una volta' : x.prove + ' volte'}${x.vivo.in == null && x.vivo.out == null ? ': i punti si imparano quando tornano almeno 3 volte.' : '.'} <button data-scorda>Dimentica</button>` : 'Mai suonato a mano dalla Console: quando lo mixi, i punti si imparano da soli.'}</p>`;
}
async function salvaPunto(corpo, detto) {
  const id = M.id;
  try { const m = await api('/api/brani/mix?id=' + id, corpo); if (M.id !== id) return; M.mix = m.mix; punti(); avviso(detto(m.mix)); }
  catch (e) { if (M.id === id) punti(); avviso('Non salvato: ' + e.message, true); }
}
const metti = (k, t) => salvaPunto({ [k]: t }, x => `${PUNTI[k]} a ${ora(x[k])}.`);
function onda() {
  const c = $('#cv'), r = devicePixelRatio || 1, W = c.width = Math.round(c.clientWidth * r), H = c.height = Math.round(190 * r), g = c.getContext('2d'), n = M.onda.length / 2;
  for (let x = 0; x < W; x++) {
    const p = Math.min(n - 1, Math.floor(x * n / W)), t = x / W * M.seconds; let i = 0; while (i + 1 < sez.length && sez[i + 1].t <= t) i++;
    const a = (M.onda[p * 2 + 1] / 255) ** 1.5 * H * 0.94, l = (M.onda[p * 2] / 255) ** 1.5 * H * 0.94;
    g.globalAlpha = 0.38; g.fillStyle = TIPI[sez[i].tipo][1]; g.fillRect(x, H - a, 1, a); g.globalAlpha = 1; g.fillRect(x, H - l, 1, l);
  }
}
function modifica() { cambiato = true; sez.sort((a, b) => a.t - b.t); disegna(); }
const salta = i => { if (i < 0 || i >= sez.length) return; scelta = i; audio.currentTime = Math.max(0, sez[i].t - (i ? 2 * (M.battuta || 2) : 0)); audio.play().catch(e => avviso('Il brano non si sente: ' + e.message, true)); disegna(); };
async function salva(corpo, detto) { try { carica(await api('/api/brani/mappa?id=' + M.id, corpo)); fatte = (await api('/api/brani/fatte')).fatte; lista(); disegna(); avviso(detto); } catch (e) { avviso('Non salvato: ' + e.message, true); } }

document.addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return;
  if (b.dataset.id) apri(b.dataset.id);
  else if (b.id === 'come') come();
  else if (b.dataset.stile === 'live') { if (S.mano) salvaStile({ mano: null }, 'Vale quello che imparo da te.'); }
  else if (b.dataset.stile === 'mano') { if (!S.mano) { const s = S.stile; salvaStile({ mano: { battute: s.battute, alti: Math.max(0, (scambio(s, 'hi') ?? s.battute * 3 / 8 + 1) - 1 - Math.round(Math.max(1, s.battute / 4) / 2)), bassi: Math.max(0, (scambio(s, 'lo') ?? s.battute / 2) - 1) } }, 'Schema a mano.'); }; }
  else if (b.dataset.stile === 'scorda') { if (confirm(`Dimentico ${S.n === 1 ? 'il passaggio registrato' : `i ${S.n} passaggi registrati`}?`)) salvaStile({ scorda: true }, 'Dimenticati.'); }
  else if (b.dataset.i) { scelta = +b.dataset.i; disegna(); }
  else if (b.dataset.metti) metti(b.dataset.metti, audio.currentTime);
  else if (b.dataset.togli) salvaPunto({ [b.dataset.togli]: null }, x => `${PUNTI[b.dataset.togli]}: ${DA[x.da[b.dataset.togli]]}, ${ora(x[b.dataset.togli])}.`);
  else if ('scorda' in b.dataset) salvaPunto({ scorda: true }, () => 'Dimenticati i punti imparati dal vivo.');
  else if (b.dataset.sente) { audio.currentTime = M.mix[b.dataset.sente]; audio.play().catch(x => avviso('Il brano non si sente: ' + x.message, true)); }
  else if (b.dataset.tipo) { if (sez[scelta].tipo !== b.dataset.tipo) { sez[scelta].tipo = b.dataset.tipo; modifica(); } }
  else if (b.id === 'play') { if (audio.paused) audio.play().catch(x => avviso('Il brano non si sente: ' + x.message, true)); else audio.pause(); }
  else if (b.id === 'prima' || b.id === 'dopo') salta(scelta + (b.id === 'dopo' ? 1 : -1));
  else if (b.id === 'taglia') {
    const t = battuta(audio.currentTime), i = sez.findLastIndex(s => s.t <= t);
    if (i < 0 || t - sez[i].t < 1 || fine(i) - t < 1) return avviso('Sposta la testina dentro una sezione.', true);
    sez.splice(i + 1, 0, { t, tipo: sez[i].tipo }); scelta = i + 1; modifica();
  } else if (b.id === 'unisci' && scelta) { sez.splice(scelta, 1); scelta--; modifica(); }
  else if (b.id === 'ok') { const u = sez.length === M.auto.length && sez.every((s, i) => s.tipo === M.auto[i].tipo && Math.abs(s.t - M.auto[i].t) < 0.01); salva({ sezioni: u ? [] : sez, ok: true }, 'Salvato.'); }
  else if (b.id === 'auto') salva({ sezioni: [], ok: false }, 'Rimessa la mappa automatica.');
});
let tira = null;
document.addEventListener('pointerdown', e => {
  const c = e.target.closest('.conf'), q = e.target.closest('.pt');
  if (q) { tira = { p: q.dataset.p, el: q, t: null, r: $('#br').getBoundingClientRect() }; q.classList.add('su'); q.focus(); e.preventDefault(); return; }
  if (c) { tira = { i: +c.dataset.c, r: $('#br').getBoundingClientRect() }; c.classList.add('su'); e.preventDefault(); }
  else if (e.target.id === 'cv') { const r = e.target.getBoundingClientRect(); audio.currentTime = (e.clientX - r.left) / r.width * M.seconds; scelta = Math.max(0, sez.findLastIndex(s => s.t <= audio.currentTime)); disegna(); }
});
const sposta = (i, t) => { t = battuta(t); if (t <= sez[i - 1].t + 1 || t >= fine(i) - 1 || t === sez[i].t) return; sez[i].t = t; scelta = i; modifica(); document.querySelector(`[data-c="${i}"]`).focus(); };
document.addEventListener('pointermove', e => {
  if (!tira) return; const t = (e.clientX - tira.r.left) / tira.r.width * M.seconds;
  if (tira.p) { tira.t = battuta(t); tira.el.style.left = tira.t / M.seconds * 100 + '%'; } else sposta(tira.i, t);
});
document.addEventListener('pointerup', () => { if (tira) { const x = tira; tira = null; if (x.p) { x.el.classList.remove('su'); if (x.t != null && x.t !== M.mix[x.p]) metti(x.p, x.t); } document.querySelectorAll('.conf.su').forEach(x => x.classList.remove('su')); } });
document.addEventListener('keydown', e => {
  if (/INPUT|SELECT/.test(e.target.tagName) || !M) return;
  const c = e.target.dataset?.c, q = e.target.dataset?.p;
  if (e.code === 'Space') { e.preventDefault(); $('#play')?.click(); }
  else if (q && /^Arrow(Left|Right)$/.test(e.key)) { e.preventDefault(); metti(q, battuta(M.mix[q] + (e.key === 'ArrowRight' ? 1 : -1) * M.battuta)).then(() => document.querySelector(`.pt[data-p="${q}"]`)?.focus()); }
  else if (c && /^Arrow(Left|Right)$/.test(e.key)) { e.preventDefault(); sposta(+c, sez[+c].t + (e.key === 'ArrowRight' ? 1 : -1) * M.battuta); }
});
audio.onplay = audio.onpause = () => { const p = $('#play'); if (p) p.textContent = audio.paused ? '▶ Ascolta' : '❚❚ Pausa'; };
audio.onerror = () => { if (audio.src) avviso('File del brano non trovato o non leggibile.', true); };
(function passo() { const te = $('#te'); if (te) { te.style.left = audio.currentTime / M.seconds * 100 + '%'; $('#ora').textContent = ora(audio.currentTime); } requestAnimationFrame(passo); })();
addEventListener('resize', () => { if (M && sez.length) onda(); });
// punti cambiati intanto da una Console
addEventListener('focus', () => { if (M?.mix) { const id = M.id; api('/api/brani/mappa?id=' + id).then(m => { if (M.id === id && !tira && m.mix) { M.mix = m.mix; punti(); } }, () => {}); } });
addEventListener('beforeunload', e => { if (cambiato) e.preventDefault(); });
$('#q').oninput = $('#f').onchange = lista;
Promise.all([api('/api/audio/library'), api('/api/brani/fatte')]).then(([l, f]) => { tutti = l.tracks.filter(t => !t.offline && t.bpm > 0); fatte = f.fatte; lista(); const u = new URLSearchParams(location.search), id = u.get('id'); if (id) apri(id);
  // un bridge vecchio non ha lo stile: il pulsante resta nascosto
  api('/api/brani/stile').then(() => { $('#come').hidden = false; if (u.has('stile') && !id) come(); }, () => {}); }).catch(e => { $('#conto').textContent = 'Libreria non letta: ' + e.message; });
