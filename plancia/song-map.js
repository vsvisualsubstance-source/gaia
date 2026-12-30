'use strict';
// Mappa di un brano (29/12/2026, fase 3 di docs/brief-gaia-show-autonomo.md, docs/mappa-brani.md):
// intro, pieno, break, salita, drop, uscita, con i confini sulle battute. Si calcola dalla forma
// d'onda dell'analisi (bassi, medi, alti, tutto) e dalla griglia: niente nuova analisi, niente audio.
//   battute(w, g, secondi) -> valori per battuta (0..1, rispetto al brano)
//   mappa({seconds, bpm, first_beat, ...}, onda) -> { sezioni: [{t, d, battute, tipo, energia}], sicura, note,
//     inizio: secondi della prima battuta, battuta: secondi di una battuta, bassi: [quanti per battuta, 0..1] }
// Funzioni pure; le correzioni a mano stanno in <cache>/<id>.sezioni.json (audio-lib.js).

const TIPI = { intro: 'Intro', pieno: 'Pieno', break: 'Break', salita: 'Salita', drop: 'Drop', uscita: 'Uscita' };
const PESI = [1.6, 0.8, 1, 0.8];   // bassi, medi, alti, tutto
const MIN_BATT = 4;                // sezione piu' corta
const COSTO = 0.55;                // costo di un taglio: piu' alto = meno sezioni

const media = a => a.reduce((x, y) => x + y, 0) / Math.max(1, a.length);
const quantile = (a, q) => { const s = [...a].sort((x, y) => x - y); return s.length ? s[Math.min(s.length - 1, Math.floor(q * s.length))] : 0; };
const tondo = (v, n = 1000) => Math.round(v * n) / n;

// onda = { data, rate, fields: 3|4, sqrt } (audio-lib.js). Per battuta e banda: media dei picchi dei 4 battiti
function battute(onda, { bpm, first_beat = 0, seconds }) {
  const { data, rate, fields } = onda, n = Math.floor(data.length / fields);
  const lung = 4 * 60 / bpm;
  let t0 = first_beat % lung; if (t0 < 0) t0 += lung;
  if (t0 > lung - 0.05) t0 -= lung;                    // battuta che inizia un soffio prima dello zero
  const tot = Math.max(0, Math.floor((Math.min(seconds, n / rate) - t0) / lung + 0.05)), righe = [];
  const val = onda.sqrt ? b => b / 255 : b => Math.sqrt(b / 255);
  for (let i = 0; i < tot; i++) {
    const v = [0, 0, 0, 0];
    for (let q = 0; q < 4; q++) {
      const a = Math.max(0, Math.round((t0 + (i + q / 4) * lung) * rate)), b = Math.min(n, Math.round((t0 + (i + (q + 1) / 4) * lung) * rate));
      const m = [0, 0, 0, 0], s = [0, 0, 0, 0];
      for (let p = a; p < b; p++) {
        let tutto = 0;
        for (let f = 0; f < 3; f++) { const x = val(data[p * fields + f]); if (x > m[f]) m[f] = x; s[f] += x; if (x > tutto) tutto = x; }
        const x = fields > 3 ? val(data[p * fields + 3]) : tutto; if (x > m[3]) m[3] = x; s[3] += x;
      }
      // picco (cassa, colpi) e media (tappeti, bassi lunghi) insieme
      for (let f = 0; f < 4; f++) v[f] += (0.6 * m[f] + 0.4 * s[f] / Math.max(1, b - a)) / 4;
    }
    righe.push(v);
  }
  // rispetto alla parte forte del brano: un brano piano ha comunque il suo drop
  const alto = [0, 1, 2, 3].map(f => Math.max(0.08, quantile(righe.map(r => r[f]), 0.9)));
  return { lung, t0, righe: righe.map(r => r.map((x, f) => Math.min(1.15, x / alto[f]))) };
}

// taglio migliore in assoluto (programmazione dinamica): dentro una sezione i valori restano simili,
// ogni taglio costa, e costa meno se la sezione dura 8 o 4 battute giuste
function tagli(righe, costo = COSTO) {
  const n = righe.length; if (n < MIN_BATT * 2) return n ? [0] : [];
  const D = PESI.length, S = [new Float64Array(D)], Q = [0];
  for (let i = 0; i < n; i++) {
    const s = Float64Array.from(S[i]); let q = Q[i];
    for (let f = 0; f < D; f++) { s[f] += righe[i][f]; q += PESI[f] * righe[i][f] * righe[i][f]; }
    S.push(s); Q.push(q);
  }
  const err = (a, b) => { let e = Q[b] - Q[a]; for (let f = 0; f < D; f++) { const s = S[b][f] - S[a][f]; e -= PESI[f] * s * s / (b - a); } return Math.max(0, e); };
  const best = new Float64Array(n + 1).fill(Infinity), da = new Int32Array(n + 1).fill(-1); best[0] = 0;
  for (let b = MIN_BATT; b <= n; b++) for (let a = 0; a <= b - MIN_BATT; a++) {
    if (!Number.isFinite(best[a])) continue;
    const l = b - a, bordo = a === 0 || b === n;
    const c = best[a] + err(a, b) + costo * (l % 8 === 0 || bordo ? 1 : l % 4 === 0 ? 1.12 : 1.6);
    if (c < best[b]) { best[b] = c; da[b] = a; }
  }
  const out = []; for (let b = n; b > 0; b = da[b]) out.push(da[b]);
  return out.reverse();
}

function mappa(t, onda) {
  const seconds = +t.seconds || 0, bpm = +t.bpm || 0, note = [];
  if (!(seconds >= 20) || !(bpm > 0) || !onda?.data?.length) return { sezioni: [], sicura: false, note: ['analisi mancante'] };
  const { lung, t0, righe } = battute(onda, { bpm, first_beat: +t.first_beat || 0, seconds });
  if (righe.length < MIN_BATT * 2) return { sezioni: [], sicura: false, note: ['brano troppo corto'] };
  if (t.variable) note.push('tempo che cambia: confini indicativi');
  else if ((+t.confidence || 0) < 0.3) note.push('griglia poco sicura: confini indicativi');
  const cut = tagli(righe), n = righe.length;
  const sez = cut.map((a, i) => {
    const b = cut[i + 1] ?? n, r = righe.slice(a, b), m = [0, 1, 2, 3].map(f => media(r.map(x => x[f])));
    // quanto sale dall'inizio alla fine della sezione (medi, alti, tutto): la salita prima del drop
    const k = Math.max(1, Math.floor(r.length / 3)), su = f => media(r.slice(-k).map(x => x[f])) - media(r.slice(0, k).map(x => x[f]));
    return { a, b, m, sale: (su(1) + su(2) + su(3)) / 3, forza: 0.45 * m[0] + 0.15 * m[1] + 0.2 * m[2] + 0.2 * m[3] };
  });
  const max = Math.max(...sez.map(s => s.forza)), min = Math.min(...sez.map(s => s.forza));
  const pieno = s => s.m[0] >= 0.78 && s.forza >= max - 0.18;
  const vuoto = s => s.m[0] < 0.72 || s.forza < max - 0.3;
  // intro: dall'inizio alla prima parte piena; uscita: dall'ultima parte piena alla fine (mai oltre un terzo)
  let i0 = 0; while (i0 < sez.length && !pieno(sez[i0]) && sez[i0].a < n / 3) i0++;
  let i1 = sez.length; while (i1 > i0 + 1 && !pieno(sez[i1 - 1]) && sez[i1 - 1].b > n * 2 / 3 && sez[i1 - 1].a > n / 2) i1--;
  // intro con la sola cassa (e uscita uguale): cassa piena ma il resto del brano non e' ancora entrato
  const corpo = s => (s.m[1] + s.m[2]) / 2, spoglio = (s, r) => s.b - s.a <= 48 && (r.forza - s.forza >= 0.07 || corpo(r) - corpo(s) >= 0.1);
  if (i0 === 0 && sez.length > 1 && sez[0].b < n / 3 && spoglio(sez[0], sez[1])) i0 = 1;
  if (i1 === sez.length && i1 > i0 + 1 && sez[i1 - 1].a > n / 2 && spoglio(sez[i1 - 1], sez[i1 - 2])) i1--;
  sez.forEach((s, i) => { s.tipo = i < i0 ? 'intro' : i >= i1 ? 'uscita' : vuoto(s) ? 'break' : 'pieno'; });
  sez.forEach((s, i) => {
    const p = sez[i - 1], q = sez[i + 1];
    if (s.tipo === 'break' && q && (q.tipo === 'pieno') && s.sale > 0.1 && p && p.tipo === 'break') s.tipo = 'salita';
    if (s.tipo === 'pieno' && p && (p.tipo === 'break' || p.tipo === 'salita') && s.forza - p.forza > 0.12) s.tipo = 'drop';
  });
  // il primo drop puo' venire subito dopo l'intro, se l'intro finisce vuota (niente cassa) e il salto e' netto
  if (i0 > 0 && i0 < sez.length && sez[i0 - 1].m[0] < 0.6 && sez[i0].forza - sez[i0 - 1].forza > 0.25) sez[i0].tipo = 'drop';
  const T = i => Math.max(0, t0 + i * lung), sezioni = sez.map((s, i) => {
    const da = i ? T(s.a) : 0, a = i + 1 < sez.length ? T(s.b) : seconds;
    return { t: tondo(da), d: tondo(a - da), battute: s.b - s.a, tipo: s.tipo, energia: Math.round(100 * Math.max(0, Math.min(1, max - min < 0.08 ? 0.75 : 0.15 + 0.85 * (s.forza - Math.min(min, max - 0.5)) / Math.max(0.5, max - min)))) };
  });
  // bassi = quanta cassa e basso c'e' in ogni battuta: dove finiscono o entrano si scambiano volentieri (scambio dei bassi)
  return { sezioni, sicura: !note.length, note, inizio: tondo(Math.max(0, t0)), battuta: tondo(lung, 1e6), bassi: righe.map(r => tondo(r[0], 100)) };
}

// correzioni a mano: [{t, tipo}] in ordine -> sezioni intere, con le energie prese da quelle calcolate
function correggi(m, mano, seconds) {
  const l = (Array.isArray(mano) ? mano : []).filter(x => x && Number.isFinite(+x.t) && +x.t >= 0 && +x.t < seconds - 1 && Object.hasOwn(TIPI, x.tipo)).sort((a, b) => a.t - b.t).slice(0, 64);
  if (!l.length) return null;
  l[0] = { ...l[0], t: 0 };
  const tipica = { intro: 45, pieno: 85, break: 35, salita: 60, drop: 100, uscita: 35 };
  return l.map((x, i) => {
    const t = +x.t, f = i + 1 < l.length ? +l[i + 1].t : seconds; let e = 0, peso = 0;
    for (const s of m.sezioni) { const c = Math.min(f, s.t + s.d) - Math.max(t, s.t); if (c > 0) { e += c * s.energia; peso += c; } }
    return { t: tondo(t), d: tondo(f - t), battute: Math.round((f - t) / (m.battuta || 2)), tipo: x.tipo, energia: Math.round(peso ? e / peso : tipica[x.tipo]) };
  });
}

module.exports = { TIPI, battute, tagli, mappa, correggi };
