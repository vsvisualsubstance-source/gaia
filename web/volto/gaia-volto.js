/**
 * gaia-volto.js - il volto di Gaia nel browser: mood, parlato, vita a riposo, emersione.
 *
 * Porting in JS di docs/avatar/gaia_volto.py (TD4Gaia, Mauro 23/12/2026), stesse tabelle e
 * stessi numeri: cosi' il volto della pagina web e quello di TouchDesigner si muovono uguali.
 * Sta sopra gnm-head.js (GNM Head v4 di Google, Apache 2.0) e non legge la rete: i valori
 * dell'anima glieli passa la pagina a ogni frame.
 *
 * Il labiale: Piper sul Core non da' le durate dei fonemi e l'audio suona dalle casse del Core,
 * non nel browser. Qui si usa quindi la sorgente 3 della specifica (il testo, ~6,5 sillabe/s),
 * oppure l'inviluppo (sorgente 2) se un giorno arriva in rete.
 */
import { rng } from './gnm-head.js';

export const VISEMI = {
  rest: {},
  AA: { jaw_drop: 0.60 },
  EE: { lip_stretcher_l: 0.60, lip_stretcher_r: 0.60, jaw_drop: 0.15 },
  OO: { lip_pucker_l: 0.80, lip_pucker_r: 0.80, lips_toward: 0.50, jaw_drop: 0.20 },
  OH: { lip_funneler_lt: 0.50, lip_funneler_rt: 0.50, lip_funneler_lb: 0.50, lip_funneler_rb: 0.50, jaw_drop: 0.35 },
  MM: { lip_pressor_l: 0.70, lip_pressor_r: 0.70, lips_toward: 0.30 },
  FF: { lip_suck_lb: 0.50, upper_lip_raiser_l: 0.20, upper_lip_raiser_r: 0.20 },
  LN: { jaw_drop: 0.25, tongue_up: 0.40 },
  SS: { lip_stretcher_l: 0.30, lip_stretcher_r: 0.30, jaw_drop: 0.10 },
  RR: { lip_pucker_l: 0.30, lip_pucker_r: 0.30, jaw_drop: 0.20 },
};

export const LETTERA_VISEME = {
  a: 'AA', e: 'EE', i: 'EE', o: 'OH', u: 'OO',
  m: 'MM', b: 'MM', p: 'MM', f: 'FF', v: 'FF',
  l: 'LN', n: 'LN', t: 'LN', d: 'LN',
  s: 'SS', z: 'SS', c: 'SS', g: 'SS', r: 'RR',
};

// Nota sul sorriso: lip_corner_puller senza cheek_raiser e' una smorfia, non un sorriso.
export const UMORI = {
  stress: { inner_brow_raiser_l: 0.50, inner_brow_raiser_r: 0.50, brow_lowerer_l: 0.30, brow_lowerer_r: 0.30,
    lid_tightener_l: 0.40, lid_tightener_r: 0.40, lip_pressor_l: 0.30, lip_pressor_r: 0.30 },
  calm: { eyes_closed_l: 0.10, eyes_closed_r: 0.10 },
  social: { lip_corner_puller_l: 0.50, lip_corner_puller_r: 0.50, cheek_raiser_l: 0.35, cheek_raiser_r: 0.35 },
  curiosity: { outer_brow_raiser_l: 0.45, outer_brow_raiser_r: 0.45, upper_lid_raiser_l: 0.25, upper_lid_raiser_r: 0.25 },
};

// La mascella appartiene al parlato: quando Gaia parla, il mood non la tocca.
export const MASCELLA = new Set(['jaw_drop', 'jaw_thrust', 'jaw_sideways_left', 'jaw_sideways_right']);

const clamp01 = v => (v < 0 ? 0 : v > 1 ? 1 : v);

/**
 * Normalizza l'anima come arriva da Node-RED/MQTT: energy e lifeIndex sono 0..100,
 * le altre dimensioni 0..1. Qui esce tutto 0..1.
 */
export function animaDa(soul) {
  const s = soul || {}, n = (v, d) => { v = +v; return Number.isFinite(v) ? v : d; };
  const e = n(s.energy, 50), l = n(s.lifeIndex, 50);
  return {
    stress: clamp01(n(s.stress, 0)), calm: clamp01(n(s.calm, 0)), social: clamp01(n(s.social, 0)),
    curiosity: clamp01(n(s.curiosity, 0)), energy: clamp01(e > 1 ? e / 100 : e), life: clamp01(l > 1 ? l / 100 : l),
  };
}

/** Un volto che respira, guarda in giro, ha un umore e ogni tanto parla. */
export class VoltoDiGaia {
  /** head: un GNMHead. seme: quale faccia ha Gaia (fissala e non cambiarla). carattere: 1 = naturale. */
  constructor(head, { seme = 7, carattere = 0.9, semeVita = 1 } = {}) {
    this.head = head;
    this.seme = seme;
    this.coef = head.randomIdentity(seme, carattere);
    this.identita = head.buildIdentity(this.coef);
    this._caso = rng(semeVita);
    this.t = 0;
    this._pesi = {};
    this._occhioT = this._uni(3, 7);
    this._occhioFase = -1;
    this._saccade = [0, 0];
    this._saccadeT = this._uni(0.4, 1.6);
    this._coda = [];          // [[viseme, quando finisce], ...]
    this._parlaFino = 0;
  }

  _uni(a, b) { return a + (b - a) * this._caso(); }

  /** Labiale stimato dal solo testo. Ritorna la durata stimata in secondi. */
  parlaTesto(testo, sillabeAlSecondo = 6.5, da = null) {
    const t0 = da == null ? this.t : da, passo = 1 / Math.max(0.5, sillabeAlSecondo);
    this._coda = [];
    let q = t0;
    for (const ch of String(testo || '').toLowerCase()) {
      const v = LETTERA_VISEME[ch];
      if (!v) { if (ch === ' ') q += passo * 0.6; continue; }
      q += passo;
      this._coda.push([v, q]);
    }
    this._parlaFino = q;
    return q - t0;
  }

  tace() { this._coda = []; this._parlaFino = 0; }

  /** true mentre il labiale stimato dal testo sta ancora andando. */
  get parla() { return this.t < this._parlaFino; }

  /** Quanto manca alla fine della frase, in secondi. */
  get restaDaDire() { return Math.max(0, this._parlaFino - this.t); }

  /**
   * I pesi delle blendshape per questo frame. anima: 0..1 (vedi animaDa).
   * livello: 0..1 inviluppo della voce (sorgente 2). viseme: nome, se i fonemi ci sono (sorgente 1).
   */
  pesi(dt, anima = {}, { livello = null, viseme = null, morbidezza = 0.06 } = {}) {
    this.t += dt;
    const energia = +(anima.energy ?? 0.5), grezzi = {};
    const aggiungi = (d, k = 1) => { for (const n in d) grezzi[n] = (grezzi[n] || 0) + d[n] * k; };

    // 1. l'umore, sotto a tutto
    for (const dim in UMORI) {
      const v = +(anima[dim] || 0);
      if (v) aggiungi(UMORI[dim], v * (0.55 + 0.45 * energia));
    }

    // 2. il parlato, che sulla mascella comanda lui
    let parlato = null;
    if (viseme) parlato = VISEMI[viseme] || {};
    else if (livello != null && livello > 0.01) {
      const l = clamp01(+livello);
      parlato = { jaw_drop: 0.55 * l, lip_stretcher_l: 0.18 * l, lip_stretcher_r: 0.18 * l };
    } else if (this._coda.length) {
      while (this._coda.length && this._coda[0][1] < this.t) this._coda.shift();
      if (this._coda.length) parlato = VISEMI[this._coda[0][0]] || {};
    }
    if (parlato) {
      for (const n of MASCELLA) delete grezzi[n];
      aggiungi(parlato);
    }

    // 3. la vita a riposo: senza questa il volto sembra morto
    this._occhioT -= dt;
    if (this._occhioFase >= 0) {
      this._occhioFase -= dt;
      if (this._occhioFase <= 0) this._occhioFase = -1;
    } else if (this._occhioT <= 0) {
      this._occhioFase = 0.12;
      const base = 5 - 2 * energia;  // con piu' energia si sbatte piu' spesso
      this._occhioT = this._uni(base * 0.6, base * 1.4);
    }
    if (this._occhioFase >= 0) {
      const k = Math.pow(Math.max(0, Math.sin(Math.PI * (1 - this._occhioFase / 0.12))), 0.6);  // una campana
      grezzi.eyes_closed_l = Math.max(grezzi.eyes_closed_l || 0, k);
      grezzi.eyes_closed_r = Math.max(grezzi.eyes_closed_r || 0, k);
    }

    this._saccadeT -= dt;
    if (this._saccadeT <= 0) {
      const amp = 0.10 + 0.25 * energia;
      this._saccade = [this._uni(-amp, amp), this._uni(-amp, amp)];
      this._saccadeT = this._uni(0.35, 1.8) / (0.6 + energia);
    }
    const [sx, sy] = this._saccade;
    const add = (n, v) => { grezzi[n] = (grezzi[n] || 0) + v; };
    if (sx > 0) { add('eyes_look_left_l', sx); add('eyes_look_left_r', sx); }
    else { add('eyes_look_right_l', -sx); add('eyes_look_right_r', -sx); }
    if (sy > 0) { add('eyes_look_up_l', sy); add('eyes_look_up_r', sy); }
    else { add('eyes_look_down_l', -sy); add('eyes_look_down_r', -sy); }

    // 4. taglio e filtro (senza filtro i visemi scattano e il volto fa il pupazzo)
    for (const n in grezzi) grezzi[n] = clamp01(grezzi[n]);
    const k = morbidezza <= 0 ? 1 : Math.min(1, dt / morbidezza);
    for (const n of new Set([...Object.keys(this._pesi), ...Object.keys(grezzi)])) {
      const vecchio = this._pesi[n] || 0, nuovo = grezzi[n] || 0, v = vecchio + (nuovo - vecchio) * k;
      if (v < 1e-4 && nuovo === 0) delete this._pesi[n];
      else this._pesi[n] = v;
    }
    return this._pesi;
  }

  /** Respiro e inclinazione della testa, in radianti (x>0 in basso, y>0 verso la sua sinistra). */
  posa(anima = {}) {
    const energia = +(anima.energy ?? 0.5), curiosita = +(anima.curiosity || 0);
    const respiro = Math.sin(this.t * 0.45) * 0.012 * (0.6 + 0.8 * energia);
    const deriva = Math.sin(this.t * 0.17 + 1.3) * 0.05;
    return {
      neck: [respiro, deriva * 0.4, 0],
      head: [-respiro * 0.6, deriva, curiosita * 0.12],
      leftEye: [0, 0, 0],
      rightEye: [0, 0, 0],
    };
  }

  /** Pesi + posa + geometria in un colpo solo: ritorna head.positions. */
  frame(dt, anima, opz) {
    const p = this.pesi(dt, anima, opz);
    return this.head.update(this.identita, p, this.posa(anima));
  }
}

/**
 * Dalla sfera dell'anima al volto e ritorno, particella per particella.
 * Ogni particella ha una casa fissa sul volto (niente formicolio mentre parla) e una sua soglia:
 * il viso si forma in un ordine, non tutto in blocco.
 */
export class Emersione {
  /** peso (in piu' rispetto al Python): (x, y, z, regione) del template -> probabilita' 0..1 di
   *  tenere una particella. Sul web serve il viso, non il busto, e la nuca e' coperta: le particelle
   *  si spostano su occhi, bocca e naso. Senza peso e' identico al Python. */
  constructor(head, n, { seme = 99, skip = ['cornea', 'socket'], ordine = 'dal centro', larghezza = 0.35, peso = null } = {}) {
    this.head = head;
    this.n = n;
    this.campioni = peso ? pesate(head, n, seme, skip, peso) : head.sampleSurface(n, seme, skip);
    this.casa = head.gather(this.campioni, head.a.template);
    this.larghezza = Math.max(0, Math.min(0.9, +larghezza));
    const c = this.casa, chiave = new Float32Array(n);
    let mx = 0, my = 0, mz = 0;
    for (let i = 0; i < n; i++) { mx += c[i * 3]; my += c[i * 3 + 1]; mz += c[i * 3 + 2]; }
    this.centro = [mx / n, my / n, mz / n];
    const r = rng(seme);
    for (let i = 0; i < n; i++) {
      if (ordine === 'dal basso') chiave[i] = -c[i * 3 + 1];
      else if (ordine === 'casuale') chiave[i] = r();
      else chiave[i] = Math.hypot(c[i * 3] - this.centro[0], c[i * 3 + 1] - this.centro[1], c[i * 3 + 2] - this.centro[2]);
    }
    const o = Array.from({ length: n }, (_, i) => i).sort((a, b) => chiave[a] - chiave[b]);
    this.soglia = new Float32Array(n);  // 0 = parte per prima
    o.forEach((idx, rank) => { this.soglia[idx] = n > 1 ? rank / (n - 1) : 0; });
    this.b = new Float32Array(n);       // quanto e' arrivata ogni particella, 0..1 (dopo posizioni())
  }

  /**
   * Dove stanno le particelle adesso. sfera, volto: Float32Array n*3. k: 0 = sfera, 1 = volto.
   * curvatura: arco lungo la normale durante il viaggio, in metri (serve normali).
   */
  posizioni(sfera, volto, k, { curvatura = 0, normali = null, out = new Float32Array(this.n * 3) } = {}) {
    k = clamp01(+k);
    const L = this.larghezza, den = Math.max(1e-6, 1 - L), S = this.soglia, B = this.b;
    for (let i = 0; i < this.n; i++) {
      let b = clamp01((k - S[i] * L) / den);
      b = b * b * (3 - 2 * b);
      B[i] = b;
      const o = i * 3, a = 1 - b, arc = curvatura && normali ? Math.sin(Math.PI * b) * curvatura : 0;
      out[o] = sfera[o] * a + volto[o] * b + (arc ? normali[o] * arc : 0);
      out[o + 1] = sfera[o + 1] * a + volto[o + 1] * b + (arc ? normali[o + 1] * arc : 0);
      out[o + 2] = sfera[o + 2] * a + volto[o + 2] * b + (arc ? normali[o + 2] * arc : 0);
    }
    return out;
  }

  quanteEmerse(k) {
    const L = this.larghezza, den = Math.max(1e-6, 1 - L);
    let n = 0;
    for (let i = 0; i < this.n; i++) if ((k - this.soglia[i] * L) / den >= 1) n++;
    return n;
  }
}

// campiona di piu' e tiene le prime n particelle accettate da peso(x, y, z, regione) -> 0..1
// (posizione nel template; stesso seme = stesse particelle)
function pesate(head, n, seme, skip, peso) {
  const T = head.a.template, R = head.regions;
  for (let f = 2; ; f *= 2) {
    const c = head.sampleSurface(n * f, seme, skip), keep = [], caso = rng(seme + 1), q = [0, 0, 0];
    for (let i = 0; i < c.count && keep.length < n; i++) {
      const o = i * 3;
      for (let k = 0; k < 3; k++) q[k] = T[c.idx[o] * 3 + k] * c.bary[o] + T[c.idx[o + 1] * 3 + k] * c.bary[o + 1] + T[c.idx[o + 2] * 3 + k] * c.bary[o + 2];
      if (caso() < peso(q[0], q[1], q[2], R[c.region[i]])) keep.push(i);
    }
    if (keep.length === n || f >= 64) {
      const idx = new Uint16Array(n * 3), bary = new Float32Array(n * 3), region = new Uint8Array(n);
      for (let j = 0; j < n; j++) {
        const i = keep[j % keep.length];
        idx.set(c.idx.subarray(i * 3, i * 3 + 3), j * 3); bary.set(c.bary.subarray(i * 3, i * 3 + 3), j * 3); region[j] = c.region[i];
      }
      return { count: n, idx, bary, region };
    }
  }
}
