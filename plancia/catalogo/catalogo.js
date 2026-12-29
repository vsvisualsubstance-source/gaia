'use strict';
// Pagina "Cosa può fare Gaia" (docs/catalogo-gaia.md): si guarda e si approva. Non comanda niente.
const $ = s => document.querySelector(s), esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const SCHEDE = [['regia', 'Regia'], ['patchdeck', 'PatchDeck'], ['luci', 'Luci'], ['laser', 'Laser'], ['umori', 'Umori'], ['azioni', 'Azioni e limiti']];
const LIBERE = new Set(['gesto', 'effetto', 'programma', 'transizione', 'fusione', 'bersaglio', 'banda', 'stile', 'pdfx']);
const F = { scheda: 'regia', testo: '', gruppo: '', energia: '', colore: '', peso: '', stato: '' };
let D = null, V = new Map(), ultime = [];
const COL = { rosso: '#ff2a2a', arancio: '#ff8a1c', giallo: '#ffe02a', lime: '#a8f02a', verde: '#2ae04a', menta: '#2af0a0', ciano: '#2ae8f0', azzurro: '#2a9cff', blu: '#2a40ff', viola: '#8a3aff', magenta: '#f02af0', rosa: '#ff3a92' };

function errore(t) { const a = $('#avviso'); a.textContent = t; a.hidden = false; clearTimeout(errore.t); errore.t = setTimeout(() => { a.hidden = true; }, 6000); }
async function carica() {
  try {
    const j = await (await fetch('/api/catalogo', { cache: 'no-store' })).json();
    if (!j.ok) throw new Error(j.error);
    D = j; V = new Map(j.voci.map(v => [v.id, v])); disegna();
  } catch (e) { $('#conto').textContent = ''; $('#corpo').innerHTML = `<h2>Il catalogo non si apre</h2><p class="nota">${esc(e.message)}. Controlla che la Plancia sia accesa, poi ricarica la pagina.</p>`; }
}
async function scegli(m) {
  const prima = Object.fromEntries(Object.keys(m).map(id => [id, V.get(id).scelta]));
  for (const id in m) V.get(id).scelta = m[id];
  aggiorna(Object.keys(m));
  try {
    const j = await (await fetch('/api/catalogo/scelte', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ scelte: m }) })).json();
    if (!j.ok) throw new Error(j.error);
    ultime = [prima, ...ultime].slice(0, 30);
  } catch (e) { for (const id in prima) V.get(id).scelta = prima[id]; aggiorna(Object.keys(prima)); errore('Scelta non salvata: ' + e.message); }
  conta(); barra();
}
function aggiorna(ids) { for (const id of ids) for (const el of document.querySelectorAll(`[data-id="${CSS.escape(id)}"]`)) { const v = V.get(id); el.classList.toggle('si', v.scelta === 'si'); el.classList.toggle('no', v.scelta === 'no'); el.querySelector('.s')?.setAttribute('aria-pressed', v.scelta === 'si'); el.querySelector('.n')?.setAttribute('aria-pressed', v.scelta === 'no'); } }
const daApprovare = v => !LIBERE.has(v.tipo) && !v.escluso;
function conta() {
  const l = D.voci.filter(daApprovare), si = l.filter(v => v.scelta === 'si').length, no = l.filter(v => v.scelta === 'no').length;
  $('#conto').textContent = `${si} approvate, ${no} scartate, ${l.length - si - no} da guardare. Gaia userà solo quelle approvate.`;
  $('#schede').innerHTML = SCHEDE.map(([k, n]) => { const q = l.filter(v => v.reparto === k), s = q.filter(v => v.scelta === 'si').length; return `<button role="tab" data-s="${k}" aria-selected="${F.scheda === k}">${n}${q.length ? `<small>${s}/${q.length}</small>` : ''}</button>`; }).join('');
}
const quadro = v => v.img ? `<img loading="lazy" src="${esc(v.img)}" alt="">` : v.rgb?.length ? `<span class="strisce">${v.rgb.slice(0, 12).map(c => `<i style="background:rgb(${c.slice(0, 3).map(x => Math.round(x * 255)).join()})"></i>`).join('')}</span>` : `<span class="vuoto">${v.tipo === 'look' ? 'senza miniatura: disegna la musica dal vivo' : v.tipo === 'patch' ? 'miniatura quando PatchDeck è acceso' : esc(v.gruppo)}</span>`;
function carta(v, piccola) {
  const dett = [v.colori?.join(', '), v.peso && v.peso !== 'leggero' ? `scheda video: ${v.peso}` : ''].filter(Boolean).join(' · ');
  return `<article class="voce ${v.scelta || ''}" data-id="${esc(v.id)}"><button class="quadro" data-a="apri" aria-label="Dettagli di ${esc(v.nome)}">${quadro(v)}</button><div class="testo"><b>${esc(v.nome)}</b>${piccola ? `<small>${esc(v.gruppo)}</small>` : ''}${v.energia != null ? `<div class="en" title="Energia ${v.energia} su 100"><i style="width:${v.energia}%"></i></div>` : ''}${dett ? `<small>${esc(dett)}</small>` : ''}${v.nota ? `<small>${esc(v.nota)}</small>` : ''}${v.gaiaVj ? '<small>già scelta per il Gaia VJ</small>' : ''}${v.avviso ? `<small class="avv">${esc(v.avviso)}</small>` : ''}${v.escluso ? `<small class="esc">Mai: ${esc(v.escluso)}</small>` : ''}</div>${v.escluso ? '' : `<div class="due"><button class="s" data-a="si" aria-pressed="${v.scelta === 'si'}">Sì</button><button class="n" data-a="no" aria-pressed="${v.scelta === 'no'}">No</button></div>`}</article>`;
}
function visibili() {
  const t = F.testo.trim().toLowerCase();
  return D.voci.filter(v => v.reparto === F.scheda && (!t || `${v.nome} ${v.gruppo}`.toLowerCase().includes(t)) && (!F.gruppo || v.gruppo === F.gruppo)
    && (!F.energia || (v.energia != null && (F.energia === 'b' ? v.energia < 35 : F.energia === 'm' ? v.energia >= 35 && v.energia < 65 : v.energia >= 65)))
    && (!F.colore || v.temperatura === F.colore || v.colori?.includes(F.colore)) && (!F.peso || v.peso === F.peso)
    && (!F.stato || (F.stato === 'x' ? v.escluso : F.stato === '-' ? !v.scelta : v.scelta === F.stato && !v.escluso)));
}
const opz = (k, prima, l) => `<select data-f="${k}" aria-label="${prima}"><option value="">${prima}</option>${l.map(([v, n]) => `<option value="${esc(v)}"${F[k] === v ? ' selected' : ''}>${esc(n)}</option>`).join('')}</select>`;
function filtri() {
  const f = $('#filtri'), q = D.voci.filter(v => v.reparto === F.scheda); f.hidden = !q.length; if (!q.length) return;
  f.innerHTML = `<input type="search" data-f="testo" placeholder="Cerca un nome" aria-label="Cerca" value="${esc(F.testo)}">` + opz('gruppo', 'Tutti i gruppi', [...new Set(q.map(v => v.gruppo))].map(g => [g, g]))
    + (q.some(v => v.energia != null) ? opz('energia', 'Ogni energia', [['b', 'Calma'], ['m', 'Media'], ['a', 'Forte']]) : '')
    + (q.some(v => v.colori) ? opz('colore', 'Ogni colore', [['caldo', 'Caldi'], ['freddo', 'Freddi'], ['misto', 'Misti'], ...Object.keys(COL).map(c => [c, c[0].toUpperCase() + c.slice(1)])]) : '')
    + (q.some(v => v.peso) ? opz('peso', 'Ogni peso', [['leggero', 'Leggeri'], ['medio', 'Medi'], ['pesante', 'Pesanti']]) : '')
    + opz('stato', 'Tutte', [['-', 'Da guardare'], ['si', 'Approvate'], ['no', 'Scartate'], ['x', 'Mai a Gaia']]);
}
function reparto() {
  const l = visibili(), g = new Map(); l.forEach(v => { if (!g.has(v.gruppo)) g.set(v.gruppo, []); g.get(v.gruppo).push(v); });
  const quando = t => new Date(t).toLocaleString('it-IT', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' });
  const nota = F.scheda === 'patchdeck' ? (D.visti.patchdeck ? `Nomi ed effetti visti l'ultima volta il ${quando(D.visti.patchdeck)}.` : 'PatchDeck non si è ancora fatto vedere: nomi e miniature arrivano quando lo accendi, le scelte valgono già.')
    : F.scheda === 'luci' ? (D.visti.dmx ? `Scene e palette di DMX Master viste il ${quando(D.visti.dmx)}. Sequenze, effetti e movimenti sono del progetto aperto nella Plancia.` : 'DMX Master non si è ancora fatto vedere: qui ci sono le palette di partenza. Le scene arrivano quando lo accendi. Sequenze, effetti e movimenti sono del progetto aperto nella Plancia.')
    : F.scheda === 'laser' ? 'Le scene laser del progetto aperto nella Plancia. Anche quelle approvate partono solo con una persona presente, che arma il laser.' : '';
  return (nota ? `<p class="nota">${esc(nota)}</p>` : '') + ([...g].map(([n, vs]) => `<section><h2>${esc(n)} <small>${vs.length}</small></h2><div class="griglia">${vs.map(v => carta(v)).join('')}</div></section>`).join('')
    || `<h2>Niente da mostrare</h2><p class="nota">${D.voci.some(v => v.reparto === F.scheda) ? 'Nessuna voce con questi filtri.' : 'Il progetto aperto nella Plancia non ha scene di questo reparto.'}</p>`);
}
function umori() {
  const pal = (n, tipo) => { const v = V.get(`${tipo}:${n}`); return `<span class="pal"><i style="background:${v?.rgb ? (v.rgb.length > 1 ? `linear-gradient(90deg,${v.rgb.map(c => `rgb(${c.slice(0, 3).map(x => Math.round(x * 255)).join()})`).join()})` : `rgb(${v.rgb[0].map(x => Math.round(x * 255)).join()})`) : '#333'}"></i>${esc(n)}</span>`; };
  return `<p class="nota">L'umore di Gaia sceglie che cosa, l'energia quanto. Palette e luci di casa sono quelle che usa già il Gaia VJ sul Core. I look della Regia sono la proposta nuova, presa dalle misure: scarta quelli che non c'entrano.</p>` + Object.entries(D.umori).map(([, u]) => `<section class="umore"><h2>${esc(u.nome)} <small>energia ${u.energia[0]}-${u.energia[1]}, colori ${esc(u.temperature.join(', '))}</small></h2><p>Palco: ${(u.dmx || []).map(n => pal(n, 'palette')).join('')}</p><p>Stanza: ${(u.pi || []).map(n => pal(n, 'palettepi')).join('')}</p>${u.casa ? `<p class="nota">Luci di casa: ${u.casa.luce}%, ${u.casa.kelvin} K</p>` : ''}<div class="griglia">${u.look.map(id => V.get(id)).filter(Boolean).map(v => carta(v, true)).join('')}</div></section>`).join('');
}
function azioni() {
  const R = Object.fromEntries(SCHEDE), campo = ([k, d]) => k + (typeof d === 'string' ? (d.startsWith('voce:') ? ' (dal catalogo)' : d === 'testo?' ? ' (facoltativo)' : '') : typeof d[0] === 'string' ? ': ' + d.join(' / ') : ` ${d[0]}-${d[1]}`);
  return `<p class="nota">Tutto quello che Gaia può chiedere. Una richiesta fuori dai limiti viene rifiutata dal codice, non dal modello.</p><h2>Permesse</h2><div class="scorri"><table><tr><th>Azione</th><th>Reparto</th><th>Cosa si può dire</th><th>Ogni quanto</th></tr>${Object.values(D.azioni).map(a => `<tr><td>${esc(a.nome)}${a.persona ? '<br><small class="avv">serve una persona presente</small>' : ''}</td><td>${esc(R[a.reparto] || a.reparto[0].toUpperCase() + a.reparto.slice(1))}</td><td>${esc(Object.entries(a.campi).map(campo).join(', ') || 'niente')}</td><td class="num">${a.ogni ? a.ogni + ' s' : 'sempre'}</td></tr>`).join('')}</table></div><h2>Mai a Gaia</h2><div class="scorri"><table>${Object.values(D.mai).map(([n, p]) => `<tr><td>${esc(n)}</td><td>${esc(p)}</td></tr>`).join('')}</table></div><h2>Azioni al minuto, al massimo</h2><div class="scorri"><table>${Object.entries(D.ritmo).map(([k, n]) => `<tr><td>${esc(R[k] || k[0].toUpperCase() + k.slice(1))}</td><td class="num">${n}</td></tr>`).join('')}</table></div>`;
}
function barra() {
  const b = $('#barra'), l = D.voci.some(v => v.reparto === F.scheda) ? visibili().filter(v => daApprovare(v)) : [], q = l.filter(v => !v.scelta), ok = q.filter(v => !v.scatta), lente = q.length - ok.length; // quelle che scattano si approvano solo a mano
  b.hidden = !l.length && !ultime.length;
  b.innerHTML = `<span>${l.length ? `${l.length} voci mostrate, ${q.length} da guardare` : ''}</span>${ultime.length ? '<button class="btn" data-a="annulla">Annulla l\'ultima scelta</button>' : ''}${q.length ? `<button class="btn" data-a="tutte-no">Scarta le ${q.length} da guardare</button>${ok.length ? `<button class="btn ok" data-a="tutte-si">${lente ? `Approva le ${ok.length} che non scattano` : `Approva le ${q.length} da guardare`}</button>` : ''}` : ''}`;
}
function corpo() { $('#corpo').innerHTML = F.scheda === 'umori' ? umori() : F.scheda === 'azioni' ? azioni() : reparto(); barra(); }
function disegna() { conta(); filtri(); corpo(); }
function apri(v) {
  const d = $('#grande'), r = [['Gruppo', v.gruppo], ['Energia', v.energia != null ? `${v.energia} su 100` : ''], ['Colori', v.colori?.join(', ')], ['Luce media', v.luce != null ? `${Math.round(v.luce * 100)}%` : ''], ['Lampi', v.lampi != null ? `${v.lampi} al secondo` : ''], ['Scheda video', v.gpu_ms != null ? `${v.peso}, ${v.gpu_ms.toFixed(1)} ms a 1920×1080` : ''], ['Valori', v.dati?.max != null ? `da ${v.dati.min} a ${v.dati.max}` : ''], ['Attenzione', v.avviso], ['Mai a Gaia', v.escluso]].filter(x => x[1]);
  d.innerHTML = `<h2 style="margin-top:0">${esc(v.nome)}</h2>${v.img ? `<img src="${esc(v.img)}" alt="">` : ''}<dl>${r.map(([a, b]) => `<dt>${a}</dt><dd>${esc(b)}</dd>`).join('')}</dl><button class="btn" data-a="chiudi">Chiudi</button>`; d.showModal();
}
document.addEventListener('click', e => {
  const s = e.target.closest('[data-s]'); if (s) { Object.assign(F, { scheda: s.dataset.s, testo: '', gruppo: '', energia: '', colore: '', peso: '', stato: '' }); disegna(); scrollTo(0, 0); return; }
  const a = e.target.closest('[data-a]')?.dataset.a; if (!a) return;
  const v = V.get(e.target.closest('[data-id]')?.dataset.id);
  if (a === 'apri') apri(v); else if (a === 'chiudi') $('#grande').close();
  else if (a === 'si' || a === 'no') scegli({ [v.id]: v.scelta === a ? null : a });
  else if (a === 'tutte-si' || a === 'tutte-no') scegli(Object.fromEntries(visibili().filter(x => daApprovare(x) && !x.scelta && (a === 'tutte-no' || !x.scatta)).map(x => [x.id, a.slice(6)])));
  else if (a === 'annulla') { const m = ultime.shift(); scegli(m).then(() => { ultime.shift(); barra(); }); }
});
document.addEventListener('input', e => { const k = e.target.dataset?.f; if (!k) return; F[k] = e.target.value; corpo(); });
carica();
