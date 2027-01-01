'use strict';
// Ingresso e Uscita imparati da chi suona (29/12/2026, docs/mappa-brani.md): quando i brani li mixa una
// persona dalla Console o dalla Z1 si annota dove ogni brano e' stato aperto e dove e' entrato quello dopo.
// Con timeline AUDIO o autoplay accesi non si impara niente: sarebbero i punti di Gaia che tornano indietro.
//   passo(st, stato del motore, adesso in ms, a mano) -> [{id, in, out?}] brani finiti in questo passo
// 29/12: anche COME si passa da un brano all'altro. Da quando il secondo si apre a quando il primo si chiude si
// tengono fader (col crossfader dentro) e manopole dei due canali, letti dal motore: vale per Z1, Console e ogni
// controller. I passaggi finiti stanno in st.passaggi (song-mix.js li trasforma in stile).
// Il brano "si sente" come in audio-played.js (onAir): play, fader aperto, crossfader non tutto di la'.

const { onAir } = require('./audio-played');

const MIN_ONDA_S = 60;    // un brano sentito meno non insegna niente
const FERMO_S = 4;        // fuori onda per meno (pausa, fader chiuso per gioco) il brano continua

const MAX_CAMPIONI = 1200; // 4 minuti: piu' lungo non e' un passaggio

const nuovo = () => ({ A: null, B: null, at: 0, pass: null, passaggi: [] });

// [fader 0..1 col crossfader (al centro = aperto), alti, medi, bassi, filtro] del canale d
function canale(s, d) {
  const m = s.mix?.[d] || {}, t = ((+s.mix?.xfader || 0) + 1) / 2, q = d === 'A' ? 1 - t : t, c = Math.round(+s.mix?.xf_curve || 0);
  const x = c === 1 ? 1 : c === 2 ? Math.min(1, q / 0.05) : Math.min(1, Math.sin(q * Math.PI / 2) * Math.SQRT2);
  return [Math.max(0, Math.min(1, (+m.fader || 0) * x)), ...['hi', 'mid', 'lo', 'filter'].map(k => Math.max(-1, Math.min(1, +m[k] || 0)))];
}

function passo(st, s, now, mano) {
  const out = [], dt = st.at ? Math.min(1, (now - st.at) / 1000) : 0; st.at = now;
  if (!s || !mano) { st.A = st.B = st.pass = null; st.salta = true; return out; }
  const su = { A: onAir(s, 'A'), B: onAir(s, 'B') };
  // ripresa del comando a mano: un brano gia' in onda non l'ha aperto una persona
  if (st.salta) { st.salta = false; for (const d of ['A', 'B']) if (su[d]) st[d] = { id: s.decks[d].track, in: null, onda: 0, pos: +s.decks[d].pos || 0, via: null, uscita: null }; }
  const chiudi = d => {
    const x = st[d]; st[d] = null;
    if (!x || x.onda < MIN_ONDA_S) return;
    const r = { id: x.id };
    if (x.in != null) r.in = x.in;
    if (x.uscita) r.out = x.uscita.pos;
    if (r.in != null || r.out != null) out.push(r);
  };
  for (const d of ['A', 'B']) {
    const dk = s.decks?.[d], id = dk?.track || null;
    if (st[d] && st[d].id !== id) chiudi(d);
    if (su[d]) {
      if (!st[d]) st[d] = { id, in: +dk.pos || 0, onda: 0, pos: 0, via: null, uscita: null, nuovo: true };
      const x = st[d]; x.onda += dt; x.pos = +dk.pos || 0; x.via = null;
    } else if (st[d]) {
      const x = st[d]; x.via ??= now;
      if (now - x.via > FERMO_S * 1000) chiudi(d);
    }
  }
  for (const d of ['A', 'B']) {
    const x = st[d], o = st[d === 'A' ? 'B' : 'A'];
    if (!x) continue;
    // l'altro brano entra mentre questo si sente (o si e' appena chiuso, taglio netto): esce da qui
    if (o?.nuovo && !x.nuovo) x.uscita = { pos: x.pos, id: o.id };
    // l'altro se n'e' andato e questo continua: era un assaggio
    if (x.uscita && su[d] && !o) x.uscita = null;
  }
  registra(st, s, now, su);
  for (const d of ['A', 'B']) if (st[d]) delete st[d].nuovo;
  return out;
}

// passaggio in corso: comincia quando un brano si apre sopra l'altro, finisce quando quello di prima si chiude
function registra(st, s, now, su) {
  let p = st.pass;
  if (!p) {
    const d = ['A', 'B'].find(k => st[k]?.nuovo && su[k]), e = d === 'A' ? 'B' : 'A';
    if (!d || !su[e] || !st[e] || st[e].nuovo) return;
    p = st.pass = { d, e, a: st[e].id, b: st[d].id, rate: +s.decks[d].rate || 1, campioni: [], fine: null };
  }
  // chi entra se n'e' andato (assaggio) o ha cambiato brano: non era un passaggio
  if (st[p.d]?.id !== p.b) { st.pass = null; return; }
  if (su[p.e] && st[p.e]?.id === p.a) p.fine = null; else p.fine ??= p.campioni.length + 1;   // il primo campione da chiuso e' l'ultimo che conta
  p.campioni.push([now / 1000, ...canale(s, p.d), ...canale(s, p.e)]);
  if (p.campioni.length > MAX_CAMPIONI) { st.pass = null; return; }
  if (p.fine && st[p.e]?.id !== p.a) { st.pass = null; st.passaggi.push({ a: p.a, b: p.b, rate: p.rate, campioni: p.campioni.slice(0, p.fine) }); }
}

// suona una persona? traccia AUDIO dello show o del progetto spenta (anche se l'app Show ha preso le tracce) e niente autoplay
const suonaLui = (traccia, autoplay) => !traccia?.active && !autoplay;

function startAudioLearn({ engine, isManual, salva, salvaPassaggio = () => {}, log = console.log, now = () => Date.now() }) {
  const st = nuovo();
  const timer = setInterval(() => {
    for (const p of passo(st, engine.state(), now(), isManual())) Promise.resolve(salva(p)).catch(e => log('Ingresso e Uscita dal vivo non salvati: ' + e.message));
    for (const p of st.passaggi.splice(0)) Promise.resolve(salvaPassaggio(p)).catch(e => log('Passaggio dal vivo non salvato: ' + e.message));
  }, 200);
  return { stop: () => clearInterval(timer) };
}

module.exports = { nuovo, passo, suonaLui, canale, startAudioLearn, MIN_ONDA_S, FERMO_S };
