'use strict';
// Come si mixa (song-mix.js), registrato dal vivo (audio-learn.js) e rifatto dalla timeline (audio-timeline.js).
// I numeri di ritmo e passaggi sono gli stessi di show-native/src/engines/audio.rs
const test = require('node:test'), assert = require('node:assert'), fs = require('fs'), os = require('os'), path = require('path');
const { schema, valore, impara, stili, passaggio, parametri, startComeMixi } = require('../song-mix');
const { ritmo, audioSegments, audioDesired, audioCommands, audioRilascia } = require('../audio-timeline');
const { nuovo, passo } = require('../audio-learn');
const vicino = (a, b, d = 1e-6) => assert.ok(Math.abs(a - b) <= d, `${a} invece di ${b}`);

test('schema: chi entra ha solo i medi, poi gli alti, poi i bassi; mai due bassi insieme', () => {
  const s = schema(), v = (l, k, b) => valore(s[l][k], b / 16);
  assert.deepEqual([v('in', 'f', 0), v('in', 'f', 4), v('in', 'hi', 3), v('in', 'mid', 3), v('in', 'lo', 7)], [0, 1, -1, 0, -1]);
  assert.deepEqual([v('in', 'hi', 8), v('out', 'hi', 8), v('in', 'lo', 9), v('out', 'lo', 9)], [0, -1, 0, -1]);
  for (let b = 0; b <= 16; b += 0.25) vicino(v('in', 'lo', b) + v('out', 'lo', b), -1);
  for (const p of [{ battute: 4 }, { battute: 32, alti: 0, bassi: 31, netto: false }, { battute: 99, bassi: 'x' }]) {
    const q = schema(parametri(p)); assert.deepEqual([q.in.f[0], q.in.f[16], q.out.f[16], q.in.lo[16], q.in.hi[16]], [0, 1, 0, 0, 0]);
  }
  assert.equal(parametri(null), null);
});
test('ritmo: BPM dello show, anche a meta\' o doppio, entro il 25%', () => {
  assert.deepEqual(ritmo(125, 125), { rate: 1, ok: true }); assert.deepEqual(ritmo(120, 100), { rate: 1.2, ok: true });
  assert.deepEqual(ritmo(126, 63), { rate: 1, ok: true }); assert.deepEqual(ritmo(75, 150), { rate: 1, ok: true });
  assert.deepEqual(ritmo(125, 100), { rate: 1.25, ok: true }); assert.deepEqual(ritmo(130, 95), { rate: 1, ok: false });
  assert.deepEqual(ritmo(0, 120), { rate: 1, ok: false }); assert.deepEqual(ritmo(120, 0), { rate: 1, ok: false });
});

const lens = new Map([['x', 240], ['y', 200], ['z', 200]]), bpms = new Map([['x', 120], ['y', 100], ['z', 85]]), mix = schema();
const CUE = [{ time: 0, fade: 0, src: { kind: 'track', id: 'x' } }, { time: 100, in: 12, fade: 32, src: { kind: 'track', id: 'y' } }];
test('timeline ai BPM dello show: posizioni, durata, curve del passaggio', () => {
  const s = audioSegments(CUE, lens, new Map(), { bpm: 120, mix, bpms });
  assert.deepEqual(s.map(x => [x.start, x.rate, x.tempo]), [[0, 1, true], [100, 1.2, true]]); vicino(s[1].len, 188 / 1.2);
  assert.equal(s[0].stile, null); assert.ok(s[1].stile);
  let w = audioDesired(s, 80, true).want; assert.deepEqual([w.B.pos, w.B.playing, w.B.eq.lo, w.B.eq.hi, w.B.eq.mid], [12, false, -1, -1, 0]); assert.equal(w.A.eq, undefined);
  w = audioDesired(s, 112, true).want;   // battuta 6 di 16
  vicino(w.B.pos, 26.4); assert.deepEqual([w.A.fader, w.B.fader, w.A.eq.hi, w.B.eq.hi, w.A.eq.lo, w.B.eq.lo], [1, 1, -0.5, -0.5, 0, -1]);
  w = audioDesired(s, 118, true).want; assert.deepEqual([w.A.eq.lo, w.B.eq.lo], [-1, 0]);
  w = audioDesired(s, 140, true).want; assert.equal(w.A, null); assert.equal(w.B.eq, undefined);
  // brano fuori dal 25%, dissolvenza corta, nessuno stile: come prima
  const lineare = (c, r) => { const q = audioDesired(audioSegments(c, lens, new Map(), r), c[1].time + c[1].fade / 2, true).want; assert.equal(q.B.eq, undefined); vicino(q.B.fader, 0.5); };
  lineare([CUE[0], { ...CUE[1], src: { kind: 'track', id: 'z' } }], { bpm: 120, mix, bpms }); lineare([CUE[0], { ...CUE[1], fade: 7 }], { bpm: 120, mix, bpms });
  lineare(CUE, { bpm: 120, bpms }); lineare(CUE, {});
  // playlist: l'uscita conta in secondi di show
  const pl = audioSegments([{ time: 0, fade: 8, src: { kind: 'playlist', id: 'p', punti: { y: [0, 164] } } }], lens, new Map([['p', ['y', 'x']]]), { bpm: 120, mix, bpms });
  vicino(pl[1].start, 164 / 1.2);
});

const motore = () => ({ decks: { A: { track: 'x', pos: 112, playing: true, tempo: 0, range: 0.08, rate: 1 }, B: { track: 'y', pos: 26.4, playing: true, tempo: 0.4, range: 0.5, rate: 1.2 } },
  mix: { xfader: 0, A: { fader: 1, hi: 0, mid: 0, lo: 0, filter: 0 }, B: { fader: 1, hi: -1, mid: 0, lo: -1, filter: 0 } } });
const applica = (e, l) => { for (const c of l) if (c.cmd === 'mix.set' && c.ch) Object.assign(e.mix[c.ch], c.values); };
test('comandi: tempo giusto, manopole nel passaggio, a zero alla fine; la mano vince', () => {
  const segs = audioSegments(CUE, lens, new Map(), { bpm: 120, mix, bpms }), pend = {}, e = motore(), gira = (t, mano) => {
    const { want } = audioDesired(segs, t, true); for (const k of ['A', 'B']) if (want[k]) e.decks[k].pos = want[k].pos; mano?.();
    const l = audioCommands(want, e, t * 1000, pend); applica(e, l); return l; };
  e.decks.B.tempo = 0; let l = gira(112); assert.deepEqual(l.filter(c => /tempo|range/.test(c.cmd)).map(c => [c.cmd, c.deck, +c.value.toFixed(6)]), [['deck.tempo', 'B', 0.4]]); e.decks.B.tempo = 0.4;
  assert.deepEqual([e.mix.A.hi, e.mix.B.hi], [-0.5, -0.5]);
  for (let t = 112.1; t < 115; t += 0.1) gira(t);
  gira(115, () => { e.mix.B.lo = 0.4; });      // i bassi di chi entra li muove una persona
  for (let t = 115.1; t < 132; t += 0.1) gira(t);
  assert.equal(e.mix.B.lo, 0.4); assert.equal(e.mix.A.lo, -1);
  for (let t = 132; t < 133; t += 0.1) gira(t);
  assert.deepEqual([e.mix.A.hi, e.mix.A.lo, e.mix.B.hi, e.mix.B.lo], [0, 0, 0, 0.4]);
  gira(134, () => { e.mix.B.hi = 0.3; }); assert.equal(e.mix.B.hi, 0.3, 'fuori dai passaggi le manopole sono di chi suona');
  // timeline spenta a meta' passaggio
  const p2 = {}, e2 = motore(); applica(e2, audioCommands(audioDesired(segs, 112, true).want, e2, 0, p2));
  applica(e2, audioRilascia(p2)); assert.deepEqual([e2.mix.A.hi, e2.mix.B.hi, e2.mix.B.lo], [0, 0, 0]);
  // corsa del tempo: la piu' stretta che basta
  const e3 = motore(); l = audioCommands({ A: { track: 'x', pos: 112, playing: true, fader: 1, rate: 1.05 }, B: null }, e3, 0, {});
  assert.deepEqual(l.map(c => c.cmd), ['deck.tempo']); vicino(l[0].value, 0.625);
});

// un passaggio suonato a mano: 32 s (16 battute a 120), alti a 8 s, bassi a 16 s
function dalVivo({ torna = false, mano = true } = {}) {
  const st = nuovo();
  for (let t = 0; t <= 120; t += 0.2) {
    const x = t - 60, fuori = torna ? x > 5 : false, dentro = x >= 0 && !fuori;
    const A = { fader: x >= 32 ? 0 : 1, hi: x >= 8 ? -1 : 0, mid: 0, lo: x >= 16 ? -1 : 0, filter: 0 }, B = { fader: dentro ? Math.min(1, x / 8 + 0.06) : 0, hi: x >= 8 ? 0 : -1, mid: 0, lo: x >= 16 ? 0 : -1, filter: 0 };
    if (torna) A.fader = 1;
    passo(st, { decks: { A: { track: 'a', pos: t, playing: true, rate: 1 }, B: { track: dentro || x > 0 ? 'b' : null, pos: x, playing: x >= 0, rate: 1.2 } }, mix: { xfader: 0, xf_curve: 0, A, B } }, 1e6 + t * 1000, mano);
  }
  return st.passaggi;
}
test('dal vivo: si registra il passaggio, non l\'assaggio ne\' la timeline', () => {
  const l = dalVivo(); assert.equal(l.length, 1); assert.deepEqual([l[0].a, l[0].b, l[0].rate], ['a', 'b', 1.2]);
  const p = passaggio(l[0], 100); vicino(p.battute, 16, 0.3);
  const v = (q, k, b) => valore(p[q][k], b / 16); assert.deepEqual([v('in', 'hi', 2), v('in', 'hi', 6), v('out', 'hi', 6), v('in', 'lo', 6), v('out', 'lo', 6), v('in', 'lo', 10), v('out', 'lo', 10)], [-1, 0, -1, -1, 0, 0, -1]);
  assert.deepEqual(dalVivo({ torna: true }), []); assert.deepEqual(dalVivo({ mano: false }), []);
  assert.equal(passaggio(l[0], 0), null); assert.equal(passaggio({ ...l[0], campioni: l[0].campioni.slice(0, 5) }, 100), null);
});
test('stile imparato: tre passaggi simili, il valore di mezzo; brano col suo stile; la mano vince', async () => {
  const p = passaggio(dalVivo()[0], 100), strano = { ...p, in: { ...p.in, lo: p.in.lo.map(() => 0.5) } }, corto = { ...p, battute: 4, b: 'c' };
  assert.equal(impara([p, p]), null); assert.equal(impara([p, p, corto]), null);
  const s = impara([p, strano, p, corto]); assert.equal(s.battute, 16); assert.equal(s.in.lo[4], -1); assert.deepEqual([s.in.f[0], s.in.f[16], s.out.f[16]], [0, 1, 0]);
  assert.equal(stili(null).da, 'base'); let q = stili({ passaggi: [p, p, p, { rotto: 1 }] }); assert.deepEqual([q.da, q.n, Object.keys(q.brani)], ['live', 3, ['b']]);
  q = stili({ mano: { battute: 8, alti: 2, bassi: 4 }, passaggi: [p, p, p] }); assert.deepEqual([q.da, q.stile.battute, !!q.live, Object.keys(q.brani)], ['mano', 8, true, []]);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gaia-stile-')), c = startComeMixi({ file: path.join(dir, 'd', 'come-mixi.json'), bpmDi: async () => 100 });
  try {
    assert.equal((await c.stato()).da, 'base'); const r = dalVivo()[0];
    await Promise.all([c.aggiungi(r), c.aggiungi(r), c.aggiungi(r)]); assert.equal((await c.stato()).da, 'live');
    assert.equal((await c.salva({ mano: { battute: 32 } })).stile.battute, 32); assert.equal((await c.salva({ mano: null })).da, 'live');
    assert.deepEqual([(await c.salva({ scorda: true })).da, (await c.stato()).n], ['base', 0]);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

// scelta dei brani ai BPM dello show
const { planMusic, tmPassaggio } = require('../src/64-timeline-music'), { planAudio, tlRitmo, tlTonalita } = require('../src/65-timeline-ai');
const canzone = (id, bpm, battute = 128) => { const b = 240 / bpm, D = battute * b; return { t: { id, title: id, artist: '', seconds: D, bpm, lufs: -9, camelot: '8A' },
  m: { seconds: D, bpm, battuta: b, inizio: 0, sicura: true, sezioni: [{ t: 0, d: b * 96, tipo: 'pieno', energia: 80 }, { t: b * 96, d: b * 32, tipo: 'uscita', energia: 40 }] } }; };
test('brani: solo entro il 25%, prima i piu\' vicini; cambi e sezioni sulle battute dello show', async () => {
  const l = [canzone('p', 120), canzone('q', 126), canzone('r', 114), canzone('meta', 60, 64), canzone('lento', 90), canzone('veloce', 170)], M = Object.fromEntries(l.map(x => [x.t.id, x.m]));
  const stile = { stile: schema(), brani: { q: schema({ battute: 8, alti: 2, bassi: 4, netto: true }) } };
  const r = await planMusic({ sections: [{ name: 'x', seconds: 700, energy: 80 }] }, l.map(x => x.t), async id => M[id], { bpm: 120, duration: 700, stile });
  assert.equal(r.bpm, 120); assert.equal(r.outline.bpm, 120); assert.deepEqual(r.mix, stile.stile);
  assert.deepEqual(r.picks.map(p => p.id).sort(), ['meta', 'p', 'q', 'r'].slice(0, r.picks.length).sort());
  r.cues.filter(c => c.src.kind === 'track').forEach((c, i) => { const b = c.time / 2; vicino(b, Math.round(b), 0.002); if (i) assert.equal(c.fade, c.src.id === 'q' ? 16 : 32); assert.equal(!!c.mix, i > 0 && c.src.id !== 'meta'); if (c.mix) assert.equal(c.mix.battute, c.src.id === 'q' ? 8 : 16); });
  let t = 0; for (const s of r.outline.sections) { vicino(t / 2, Math.round(t / 2), 0.01); t += s.seconds; }
  // il motore fa davvero quello che il piano ha contato: a ogni cambio il brano prima e' alla sua Uscita
  const segs = audioSegments(r.cues, new Map(l.map(x => [x.t.id, x.t.seconds])), new Map(), { bpm: r.bpm, mix: r.mix, bpms: new Map(l.map(x => [x.t.id, x.t.bpm])) }).filter(s => !s.stop);
  for (let i = 1; i < segs.length; i++) { const p = segs[i - 1]; vicino((segs[i].start - p.start) * p.rate, M[p.track].sezioni[1].t, 0.01); assert.ok(segs[i].stile); }
  const z = await planMusic({ sections: [{ name: 'x', seconds: 300, energy: 80 }] }, [canzone('lento', 90).t], async id => M[id], { bpm: 124, duration: 300 });
  assert.equal(z.outline, null); assert.match(z.warnings.join(), /nessun brano arriva a 124 BPM/);
  assert.equal(planAudio({ sections: [{ seconds: 300, energy: 80 }] }, l.map(x => x.t), { duration: 300 }).bpm, 120, 'senza BPM scritti: quelli del primo brano');
});
test('bassi scambiati su un multiplo di 8 battute del brano che entra', async () => {
  const { tmScambio, tmStileBassi } = require('../src/64-timeline-music');
  const m = (bassi, x = {}) => ({ inizio: 0.5, battuta: 2, bassi, ...x }), pieno = Array(200).fill(1), con = (da, a, v) => pieno.map((x, i) => (i >= da && i < a ? v : x));
  const sc = (a, b, T = 96, di = 52) => { const k = tmScambio(a, b, T, 2, di); return k && [k.n, k.t, k.evento]; };
  const A = { m: m(pieno), t: 200.5 }, B = { m: m(pieno), t: 0.5 };
  assert.deepEqual(sc(A, B), [24, 48, '']); assert.deepEqual(sc(A, B, 96, 60), [32, 64, '']);
  assert.deepEqual(sc(A, { m: m(pieno), t: 8.5 }), [32, 56, ''], 'conta dal brano, non da quando si apre');
  assert.deepEqual(sc({ m: m(con(140, 200, 0.2)), t: 200.5 }, B), [40, 80, 'esce'], 'i bassi di chi esce finiscono alla 40');
  assert.deepEqual(sc(A, { m: m(con(0, 32, 0.2)), t: 0.5 }), [32, 64, 'entra']);
  assert.deepEqual(sc(A, B, 32, 16), [8, 16, ''], 'passaggio corto'); assert.equal(sc(A, B, 14, 8), null);
  assert.deepEqual(sc(A, { m: { inizio: 0.5, battuta: 2 }, t: 0.5 }), [24, 48, ''], 'mappa vecchia, senza bassi');
  const s = tmStileBassi(schema(), 48, 96, 2), v = (l, t) => valore(s[l].lo, t / 96);
  assert.deepEqual([v('in', 46), v('out', 46), v('in', 48), v('out', 48), s.in.hi], [-1, 0, 0, -1, schema().in.hi]);
  // dentro il piano: a mano non si tocca
  const l = [canzone('p', 120), canzone('q', 120)], M = Object.fromEntries(l.map(x => [x.t.id, x.m])), piano = da => planMusic({ sections: [{ seconds: 400, energy: 80 }] }, l.map(x => x.t), async id => M[id], { bpm: 120, duration: 400, stile: { da, stile: schema({ battute: 32, alti: 8, bassi: 13, netto: true }) } });
  let r = await piano('live'); assert.equal(r.picks[1].bassi.battuta % 8, 0); vicino(valore(r.cues[1].mix.in.lo, r.picks[1].bassi.t / r.cues[1].fade), 0);
  r = await piano('mano'); assert.equal(r.cues[1].mix, undefined);
});
test('si contano le battute: lo scambio alla 23 resta alla 23 con passaggi di lunghezza diversa', () => {
  const p = (battute, bassi) => { const n = battute * 2, c = f => Array.from({ length: n + 1 }, (_, i) => f(i / 2)), z = c(() => 0); return { a: 'a', b: 'b', battute, in: { f: c(b => Math.min(1, b / 4)), hi: z, mid: z, lo: c(b => (b < bassi ? -1 : 0)), fi: z }, out: { f: c(b => (b < battute ? 1 : 0)), hi: z, mid: z, lo: c(b => (b < bassi ? 0 : -1)), fi: z } }; };
  const s = impara([p(31, 23), p(45, 22), p(33, 23), p(8, 4)]); assert.equal(s.battute, 32); assert.equal(s.in.lo.length, 33);
  assert.deepEqual([s.in.lo[22], s.in.lo[23], s.out.lo[21], s.out.lo[23]], [-1, 0, 0, -1]);
  const basso = p(32, 23); for (const v of ['in', 'out']) basso[v].f = basso[v].f.map(x => x * 0.8); basso.in.hi = basso.in.hi.map(() => -0.016);
  const q = impara([basso, basso, basso]); assert.deepEqual([q.in.f[8], q.out.f[0], q.in.hi[8]], [1, 1, 0], 'fader a mezza corsa: niente scalini');
  assert.equal(impara([p(8, 4), p(32, 16), p(16, 8)]), null, 'lunghezze troppo diverse');
  assert.equal(parametri({ battute: 44 }).battute, 48);
});
test('ritmo e tonalita\' nella pagina come nel bridge', () => {
  for (const [s, b] of [[125, 125], [120, 100], [126, 63], [75, 150], [125, 100], [130, 95], [0, 120], [120, 0]]) { const r = ritmo(s, b); assert.equal(tlRitmo(s, b), r.ok ? r.rate : null); }
  assert.deepEqual([tlTonalita('8A', 1), tlTonalita('8A', 1.02), tlTonalita('8A', 1.06), tlTonalita('8A', 0.944), tlTonalita('?', 1.06)], ['8A', '8A', '3A', '1A', '?']);
  const a = { bpm: 120, sicura: true }; assert.equal(tmPassaggio(a, a, 64, false, 32).fade, 64); assert.equal(tmPassaggio(a, a, 33, false, 32).fade, 32); assert.equal(tmPassaggio(a, a, 64, false, 16).fade, 32);
});

test('si impara anche con l\'app Show aperta, se la traccia AUDIO dello show e\' spenta', () => {
  const { suonaLui } = require('../audio-learn');
  assert.equal(suonaLui({ active: false, cues: [] }, false), true);
  assert.equal(suonaLui(undefined, false), true);
  assert.equal(suonaLui({ active: true, cues: [] }, false), false);
  assert.equal(suonaLui({ active: false }, true), false);
});
