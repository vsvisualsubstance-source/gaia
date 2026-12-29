'use strict';
// Ingresso e Uscita di un brano (29/12/2026, docs/mappa-brani.md): dove entra e dove lascia il posto al
// prossimo. Separati dal CUE e dagli hot cue, che restano di chi suona. Un solo archivio per la pagina
// /brani/, la Console e Gaia: <cache>/<id>.mix.json = {mano: {in?, out?}, prove: [{in?, out?, at}]} (audio-lib.js).
// Vale il punto messo a mano; se no quello imparato da come il brano e' suonato dal vivo; se no quello
// calcolato dalla mappa. Ingresso e Uscita si decidono uno per volta. Funzioni pure.

const MIN_PROVE = 3;      // volte che un punto deve tornare prima di valere
const MAX_PROVE = 12;     // si tengono le ultime
const MIN_DURATA = 20;    // secondi fra Ingresso e Uscita
const VICINO = 4;         // battute: due volte cosi' vicine sono lo stesso punto

const tondo = v => Math.round(v * 1000) / 1000;
const secondi = v => (v === null || v === undefined || v === '' || !Number.isFinite(+v) || +v < 0 ? null : +v);

// battuta piu' vicina (con la griglia incerta il punto resta dov'e')
function aggancia(m, t) {
  if (!m.sicura || !(m.battuta > 0)) return tondo(t);
  const n = Math.round((t - m.inizio) / m.battuta), max = Math.floor((m.seconds - m.inizio) / m.battuta);
  return tondo(m.inizio + Math.max(0, Math.min(max, n)) * m.battuta);
}
// uscita calcolata: l'inizio della parte che si svuota; senza, 8 battute prima della fine
function uscitaAuto(m) {
  const u = (m.sezioni || []).find(s => s.tipo === 'uscita' && s.t >= m.seconds * 0.5);
  if (u) return u.t;
  const b = m.battuta || 2, i = m.inizio || 0;
  return tondo(Math.max(Math.min(45, m.seconds * 0.3), i + (Math.floor((m.seconds - i) / b) - 8) * b));
}
// il punto che torna piu' spesso nelle prove: almeno MIN_PROVE volte e almeno la meta'. null = non ancora
function imparato(prove, k, m) {
  const l = (prove || []).map(p => secondi(p?.[k])).filter(v => v != null && v <= m.seconds), w = VICINO * (m.battuta || 2) + 0.01;
  let g = [];
  for (const v of l) { const x = l.filter(y => Math.abs(y - v) <= w); if (x.length >= g.length) g = x; }   // a pari merito il piu' recente
  if (g.length < MIN_PROVE || g.length * 2 < l.length) return null;
  g.sort((a, b) => a - b);
  return aggancia(m, g[Math.floor((g.length - 1) / 2)]);
}
// m: mappa del brano con `seconds`; s: contenuto di <id>.mix.json o null
// -> { in, out, da: {in, out}: 'mano' | 'live' | 'auto', prove, vivo: {in, out} }
function punti(m, s) {
  const mano = s?.mano || {}, vivo = { in: imparato(s?.prove, 'in', m), out: imparato(s?.prove, 'out', m) };
  const auto = { in: m.inizio || 0, out: uscitaAuto(m) }, r = { da: {} };
  for (const k of ['in', 'out']) {
    const a = secondi(mano[k]);
    if (a != null && a <= m.seconds) { r[k] = a; r.da[k] = 'mano'; }
    else if (vivo[k] != null) { r[k] = vivo[k]; r.da[k] = 'live'; }
    else { r[k] = auto[k]; r.da[k] = 'auto'; }
  }
  // punti che non stanno insieme: cede quello meno sicuro
  const peso = { mano: 2, live: 1, auto: 0 };
  if (r.out < r.in + MIN_DURATA && peso[r.da.in] < peso[r.da.out]) { r.in = Math.min(auto.in, Math.max(0, r.out - MIN_DURATA)); r.da.in = 'auto'; }
  if (r.out < r.in + MIN_DURATA) { r.out = auto.out >= r.in + MIN_DURATA ? auto.out : m.seconds; r.da.out = 'auto'; }
  return { in: r.in, out: r.out, da: r.da, prove: (s?.prove || []).length, vivo };
}

module.exports = { MIN_PROVE, MAX_PROVE, MIN_DURATA, secondi, aggancia, uscitaAuto, imparato, punti };
