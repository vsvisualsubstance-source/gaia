'use strict';
// Mappa dei brani (29/12/2026, docs/mappa-brani.md): si ascolta dal browser, non dai deck della Console
const $ = s => document.querySelector(s), esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const TIPI = { intro: ['Intro', '#7fa6c9'], pieno: ['Pieno', '#4fb8a0'], break: ['Break', '#a88be0'], salita: ['Salita', '#e8c04a'], drop: ['Drop', '#ff7b54'], uscita: ['Uscita', '#8a94a3'] };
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
function carica(m) { M = m; sez = m.sezioni.map(s => ({ t: s.t, tipo: s.tipo })); scelta = 0; cambiato = false; pagina(); }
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
    <div class="riga fondo"><button class="primo" id="ok">Va bene così</button><button id="auto">Rimetti quella automatica</button><span class="dim" id="stato"></span></div>`
    : '<p class="vuoto">Per questo brano manca l\'analisi: falla dalla Console Audio, "Analizza…".</p>'}`;
  if (sez.length) disegna();
}
function disegna() {
  const D = M.seconds, fa = $('#fa');
  fa.innerHTML = sez.map((s, i) => { const b = Math.round((fine(i) - s.t) / (M.battuta || 2)); return `<button class="sez" data-i="${i}" aria-pressed="${i === scelta}" title="${TIPI[s.tipo][0]} · ${ora(s.t)} · ${b} battute" style="left:${s.t / D * 100}%;width:${(fine(i) - s.t) / D * 100}%;--c:${TIPI[s.tipo][1]}">${TIPI[s.tipo][0]}<small>${ora(s.t)} · ${b}</small></button>`; }).join('');
  document.querySelectorAll('.conf').forEach(x => x.remove());
  sez.forEach((s, i) => { if (i) $('#br').insertAdjacentHTML('beforeend', `<button class="conf" data-c="${i}" style="left:${s.t / D * 100}%" aria-label="Confine a ${ora(s.t)}: frecce per spostarlo di una battuta"></button>`); });
  onda();
  document.querySelectorAll('[data-tipo]').forEach(b => b.setAttribute('aria-pressed', b.dataset.tipo === sez[scelta].tipo));
  $('#unisci').disabled = !scelta; $('#auto').disabled = !M.mano && !cambiato;
  $('#stato').textContent = cambiato ? 'Modifiche da salvare: premi "Va bene così".' : fatte[M.id] ? 'Controllato.' : '';
}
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
  else if (b.dataset.i) { scelta = +b.dataset.i; disegna(); }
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
  const c = e.target.closest('.conf');
  if (c) { tira = { i: +c.dataset.c, r: $('#br').getBoundingClientRect() }; c.classList.add('su'); e.preventDefault(); }
  else if (e.target.id === 'cv') { const r = e.target.getBoundingClientRect(); audio.currentTime = (e.clientX - r.left) / r.width * M.seconds; scelta = Math.max(0, sez.findLastIndex(s => s.t <= audio.currentTime)); disegna(); }
});
const sposta = (i, t) => { t = battuta(t); if (t <= sez[i - 1].t + 1 || t >= fine(i) - 1 || t === sez[i].t) return; sez[i].t = t; scelta = i; modifica(); document.querySelector(`[data-c="${i}"]`).focus(); };
document.addEventListener('pointermove', e => { if (tira) sposta(tira.i, (e.clientX - tira.r.left) / tira.r.width * M.seconds); });
document.addEventListener('pointerup', () => { if (tira) { tira = null; document.querySelectorAll('.conf.su').forEach(x => x.classList.remove('su')); } });
document.addEventListener('keydown', e => {
  if (/INPUT|SELECT/.test(e.target.tagName) || !M) return;
  const c = e.target.dataset?.c;
  if (e.code === 'Space') { e.preventDefault(); $('#play')?.click(); }
  else if (c && /^Arrow(Left|Right)$/.test(e.key)) { e.preventDefault(); sposta(+c, sez[+c].t + (e.key === 'ArrowRight' ? 1 : -1) * M.battuta); }
});
audio.onplay = audio.onpause = () => { const p = $('#play'); if (p) p.textContent = audio.paused ? '▶ Ascolta' : '❚❚ Pausa'; };
audio.onerror = () => { if (audio.src) avviso('File del brano non trovato o non leggibile.', true); };
(function passo() { const te = $('#te'); if (te) { te.style.left = audio.currentTime / M.seconds * 100 + '%'; $('#ora').textContent = ora(audio.currentTime); } requestAnimationFrame(passo); })();
addEventListener('resize', () => { if (M && sez.length) onda(); });
addEventListener('beforeunload', e => { if (cambiato) e.preventDefault(); });
$('#q').oninput = $('#f').onchange = lista;
Promise.all([api('/api/audio/library'), api('/api/brani/fatte')]).then(([l, f]) => { tutti = l.tracks.filter(t => !t.offline && t.bpm > 0); fatte = f.fatte; lista(); const id = new URLSearchParams(location.search).get('id'); if (id) apri(id); }).catch(e => { $('#conto').textContent = 'Libreria non letta: ' + e.message; });
