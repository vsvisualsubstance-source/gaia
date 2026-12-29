'use strict';
// Come si mixa un passaggio (29/12/2026, docs/mappa-brani.md): fader, alti, medi, bassi e filtro del brano che
// entra e di quello che esce. Schema di partenza: chi entra ha solo i medi, poi si scambiano gli alti, poi i bassi.
//   stile = {battute, in: {f, hi, mid, lo, fi}, out: {...}}, ogni curva = valori a distanza uguale sul passaggio
//   (f 0..1, le altre -1..1 come le manopole). La timeline lo porta con se' (layout.audioTimeline.mix).
// Archivio <dati>/come-mixi.json = {mano: {battute, alti, bassi, netto} | null, passaggi: [gli ultimi, da audio-learn.js]}
// Vale lo schema messo a mano; se no quello imparato (almeno MIN_PASSAGGI simili, contando le
// battute da quando si apre il secondo brano: uno scambio alla 24 resta alla 24 anche se il passaggio e' piu' lungo); se no quello di partenza.
// Senza schema a mano, un brano mixato cosi' tante volte a modo suo ha il suo stile. In fondo: startComeMixi legge e scrive l'archivio.

const fs = require('fs');
const path = require('path');

const PUNTI = 17, MIN_PASSAGGI = 3, ULTIMI = 12, MAX_PASSAGGI = 60;
const SIMILI = 1.5;      // passaggi dello stesso tipo: il piu' lungo non supera una volta e mezza il piu' corto
const LUNGHI = [4, 8, 16, 24, 32, 48], BANDE = ['hi', 'mid', 'lo', 'fi'], CURVE = ['f', ...BANDE];
const BASE = { battute: 16, alti: 4, bassi: 8, netto: true };

const stringi = (v, a, b) => Math.max(a, Math.min(b, v));
const r3 = v => Math.round(v * 1000) / 1000 || 0;   // || 0: niente -0
// valore di una curva a x (0..1) del passaggio
function valore(c, x) {
  const n = c.length - 1, p = stringi(x, 0, 1) * n, i = Math.min(n - 1, Math.floor(p));
  return c[i] + (c[i + 1] - c[i]) * (p - i);
}
const rampa = (b, da, a, v0, v1) => v0 + (v1 - v0) * stringi((b - da) / Math.max(1e-6, a - da), 0, 1);
// gli estremi non si discutono: chi entra parte muto e finisce pieno e pulito, chi esce finisce muto
function estremi(s) {
  const u = s.in.f.length - 1;
  s.in.f[0] = 0; s.in.f[u] = 1; s.out.f[u] = 0;
  for (const k of BANDE) s.in[k][u] = 0;
  return s;
}
function schema(p = BASE) {
  const N = p.battute, w = Math.max(1, N / 4), wb = p.netto ? 1 : w, fine = Math.min(N - 1, Math.max(p.bassi + wb, N * 0.75));
  const c = f => Array.from({ length: PUNTI }, (_, i) => r3(f(i / (PUNTI - 1) * N))), zero = () => c(() => 0);
  return estremi({ battute: N,
    in: { f: c(b => rampa(b, 0, Math.min(w, p.alti || w), 0, 1)), hi: c(b => rampa(b, p.alti, p.alti + w, -1, 0)), mid: zero(), lo: c(b => rampa(b, p.bassi, p.bassi + wb, -1, 0)), fi: zero() },
    out: { f: c(b => rampa(b, fine, N, 1, 0)), hi: c(b => rampa(b, p.alti, p.alti + w, 0, -1)), mid: zero(), lo: c(b => rampa(b, p.bassi, p.bassi + wb, 0, -1)), fi: zero() } });
}
// schema a mano dalla pagina: numeri in regola, o null
function parametri(j) {
  if (!j || typeof j !== 'object') return null;
  const battute = +j.battute > 0 ? lungo(+j.battute) : BASE.battute, n = (v, d) => (Number.isFinite(+v) && v !== null && v !== '' ? +v : d);
  return { battute, alti: stringi(Math.round(n(j.alti, battute / 4)), 0, battute - 1), bassi: stringi(Math.round(n(j.bassi, battute / 2)), 0, battute - 1), netto: j.netto !== false };
}
const lungo = b => LUNGHI.reduce((x, y) => (Math.abs(Math.log(y / b)) < Math.abs(Math.log(x / b)) ? y : x));
const buono = p => p && p.battute >= 2 && p.battute <= 64 && ['in', 'out'].every(v => CURVE.every(k => Array.isArray(p[v]?.[k]) && p[v][k].length > 1 && p[v][k].every(Number.isFinite)));
// gli ultimi passaggi simili: battuta per battuta il valore di mezzo. null = ancora pochi
function impara(passaggi) {
  const l = (passaggi || []).filter(buono).slice(-ULTIMI); let m = [];
  for (const p of l) { const g = l.filter(q => q.battute >= p.battute && q.battute <= p.battute * SIMILI); if (g.length > m.length || (g.length === m.length && l.indexOf(g.at(-1)) > l.indexOf(m.at(-1)))) m = g; }
  if (m.length < MIN_PASSAGGI) return null;
  const mezzo = a => a.sort((x, y) => x - y)[(a.length - 1) >> 1];
  const N = Math.max(4, Math.round(mezzo(m.map(p => p.battute)) / 4) * 4);
  // il fader conta rispetto a quanto era aperto quella volta; una manopola quasi al centro e' al centro
  const val = (p, v, k, b) => { const x = valore(p[v][k], b / p.battute); return k === 'f' ? x / (Math.max(...p[v].f) || 1) : Math.abs(x) < 0.04 ? 0 : x; };
  const lato = v => Object.fromEntries(CURVE.map(k => [k, Array.from({ length: N + 1 }, (_, b) => r3(mezzo(m.map(p => val(p, v, k, b)))))]));
  return estremi({ battute: N, in: lato('in'), out: lato('out') });
}
// archivio -> cosa vale adesso
function stili(j) {
  const passaggi = (j?.passaggi || []).filter(buono), mano = parametri(j?.mano), live = impara(passaggi), brani = {};
  if (!mano) for (const id of new Set(passaggi.map(p => p.b))) { const s = impara(passaggi.filter(p => p.b === id)); if (s) brani[id] = s; }
  return { stile: mano ? schema(mano) : live || schema(), da: mano ? 'mano' : live ? 'live' : 'base', n: passaggi.length, mano, live, brani };
}
// passaggio registrato da audio-learn.js {a, b, rate, campioni: [[s, f, hi, mid, lo, fi (entra), f, hi, mid, lo, fi (esce)]]}
// + BPM del brano che entra -> passaggio dell'archivio, o null se troppo corto o lungo
function passaggio(p, bpm) {
  const c = p.campioni, t0 = c[0]?.[0], T = c.length > 1 ? c.at(-1)[0] - t0 : 0, battute = T * bpm * (p.rate || 1) / 240;
  if (!(battute >= 2 && battute <= 64)) return null;
  const n = Math.ceil(battute * 2);   // un punto ogni mezza battuta
  const curva = k => { let i = 0; return Array.from({ length: n + 1 }, (_, q) => { const t = t0 + T * q / n; while (i + 2 < c.length && c[i + 1][0] < t) i++;
    const [a, b] = [c[i], c[i + 1]]; return r3(a[k] + (b[k] - a[k]) * stringi((t - a[0]) / Math.max(1e-6, b[0] - a[0]), 0, 1)); }); };
  const lato = da => Object.fromEntries(CURVE.map((k, i) => [k, curva(da + i)]));
  const r = { a: p.a, b: p.b, battute: Math.round(battute * 10) / 10, in: lato(1), out: lato(6) };
  return buono(r) ? r : null;
}

function startComeMixi({ file, bpmDi }) {
  let coda = Promise.resolve();
  const leggi = async () => { try { const j = JSON.parse(await fs.promises.readFile(file, 'utf8')); return { mano: j.mano || null, passaggi: Array.isArray(j.passaggi) ? j.passaggi : [] }; } catch { return { mano: null, passaggi: [] }; } };
  const cambia = f => { const p = coda.then(async () => {
    const j = await leggi(); f(j);
    await fs.promises.mkdir(path.dirname(file), { recursive: true });
    await fs.promises.writeFile(file + '.tmp', JSON.stringify(j)); await fs.promises.rename(file + '.tmp', file);
    return stili(j);
  }); coda = p.catch(() => {}); return p; };
  return {
    stato: async () => stili(await leggi()),
    // j = {mano: {...} | null, scorda: via i passaggi imparati}
    salva: j => cambia(s => { if (j && 'mano' in j) s.mano = parametri(j.mano); if (j?.scorda) s.passaggi = []; }),
    async aggiungi(p) {
      const x = passaggio(p, +await bpmDi(p.b) || 0); if (!x) return null;
      await cambia(s => { s.passaggi = [...s.passaggi, { at: new Date().toISOString(), ...x }].slice(-MAX_PASSAGGI); });
      return x;
    },
  };
}

module.exports = { PUNTI, MIN_PASSAGGI, BASE, BANDE, valore, schema, parametri, impara, stili, passaggio, startComeMixi };
