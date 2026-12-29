'use strict';
// MANO MIA e PANIC (29/12/2026, docs/mano-mia.md): riprendere il controllo dello show in un colpo.
// Un posto solo, nel bridge: lo usano la Plancia, l'app Show e i pad MIDI.
//   MANO MIA (tutto o un reparto): le tracce che stanno in TIMELINE vanno in LIVE. Quello che e' in
//     onda resta; ci si ricorda quali erano, e RIPRENDI rimette solo quelle.
//   PANIC: nero SUBITO su luci, laser, motore video e PatchDeck, piu' MANO MIA di tutto tranne la
//     musica, che continua. Si toglie con un comando a parte; il laser resta disarmato: lo riarma
//     una persona.
// Il PANIC vale finche' non lo si toglie: se il motore video riparte, o la DMX Master cambia, il
// nero si rimanda. Se invece una persona toglie il nero a mano da un reparto, non si combatte.

const fs = require('fs');
const path = require('path');

const REPARTI = {
  luci: { nome: 'Luci', doc: ['headTimeline'], td: 'show_active' },
  laser: { nome: 'Laser', doc: ['laserTimeline'] },
  video: { nome: 'Video', doc: ['regiaTimeline', 'videoTimeline'] },
  audio: { nome: 'Musica', doc: ['audioTimeline'] },
  gaia: { nome: 'Voce di Gaia', doc: ['gaiaTimeline'] },
};
const TUTTI = Object.keys(REPARTI);
const DA_PANIC = TUTTI.filter(r => r !== 'audio');
const VIVO_MS = 120000;      // un dispositivo che tace da di piu' non c'e'
const CONFERMA_MS = 2000;    // lo status arrivato prima di cosi' puo' essere ancora quello vecchio
const VECCHIO_MS = 6 * 3600 * 1000;   // un PANIC salvato da piu' di cosi' non si riprende all'avvio
const TOPIC = 'gaia/show/mano';

// da {reparti} della richiesta: solo quelli veri; niente = tutti
function scegli(lista) {
  if (lista == null) return TUTTI;
  const l = (Array.isArray(lista) ? lista : [lista]).filter(r => REPARTI[r]);
  return l;
}

// layout() = layout dello show in corso; quale() = che show o progetto e'; attiva(keys, on) =
// interruttore LIVE / TIMELINE di una o piu' tracce, in un colpo solo; dmxId(), stato(id) = {j, at} ultimo status di un dispositivo; osc, mqtt = comandi;
// video = {send(cmd), stato() -> {blackout, follow} o null se il motore non c'e'}; auto = autoplay
function startManoMia({ layout, quale = () => '', attiva, dmxId, stato, osc, mqtt, video, auto = null, broadcast = () => {},
  laserId = 'laser-ops', patchdeckId = 'td-pd-pc-win', file = null, log = console.log, ora = Date.now, giroMs = 500 }) {
  let mano = {}, panic = null, ultimo = '', ultimoMqtt = '';
  if (file) try {
    const j = JSON.parse(fs.readFileSync(file, 'utf8'));
    for (const r of TUTTI) if (j.mano?.[r] && Array.isArray(j.mano[r].tracce)) mano[r] = j.mano[r];
    if (j.panic && ora() - j.panic.quando < VECCHIO_MS) panic = j.panic;
  } catch { /* mai usato */ }
  let coda = Promise.resolve();
  const salva = () => {
    if (!file) return;
    const s = JSON.stringify({ mano, panic });
    coda = coda.then(async () => { await fs.promises.mkdir(path.dirname(file), { recursive: true }); await fs.promises.writeFile(file + '.tmp', s); await fs.promises.rename(file + '.tmp', file); }).catch(e => log('MANO MIA, stato non salvato:', e.message));
  };
  // un passo che fallisce non ferma gli altri: in emergenza deve partire tutto il resto
  const prova = (cosa, f) => { try { return f(); } catch (e) { log(`MANO MIA, ${cosa}: ${e.message}`); return undefined; } };
  const comando = (id, o) => mqtt(`gaia/device/${id}/command`, o);
  const vivo = id => { const s = stato(id); return s && ora() - s.at < VIVO_MS ? s : null; };
  const servizio = (id, nome) => { const v = vivo(id)?.j?.services?.[nome]; return v === 'active' ? true : v === 'inactive' ? false : null; };
  const segue = key => !!layout()?.[key]?.active;

  function prendiUno(r, tracce) {
    const def = REPARTI[r], rec = mano[r] || { da: ora(), di: quale(), tracce: [] }, note = [];
    rec.tracce = [...new Set([...rec.tracce, ...tracce])];
    mano[r] = rec;
    if (def.td) {
      const s = servizio(dmxId(), def.td);
      const ok = s !== false ? comando(dmxId(), { action: 'disable', service: def.td }) : true;
      if (s === true) rec.td = true;
      if (s === null) note.push('DMX Master non risponde: comando mandato, non confermato');
      else if (!ok) note.push('broker non collegato: luci non raggiunte');
    }
    if (r === 'video') {
      const v = video.stato();
      if (v?.follow) { rec.follow = true; video.send({ cmd: 'vtl.follow', on: false }); }
    }
    if (r === 'audio' && auto) {
      const a = auto.lascia();
      if (a) rec.auto = a;
    }
    return note;
  }
  // prima = com'era prima, detto da chi ha agito a bridge spento (app Show): {luci: true, deck: ['a']}
  function prendi(lista, chi = '', prima = null) {
    const rs = scegli(lista), note = [];
    if (!rs.length) return { ok: false, error: 'reparto sconosciuto' };
    const accese = Object.fromEntries(rs.map(r => [r, REPARTI[r].doc.filter(segue)])), keys = Object.values(accese).flat();
    if (keys.length) prova('tracce', () => attiva(keys, false));
    for (const r of rs) for (const n of prova(r, () => prendiUno(r, accese[r])) || []) note.push(n);
    if (prima?.luci && rs.includes('luci') && mano.luci) mano.luci.td = true;
    log(`MANO MIA${chi ? ' da ' + chi : ''}: ${rs.map(r => REPARTI[r].nome).join(', ')}`);
    salva(); giro(true);
    return { ok: true, note, stato: leggi() };
  }
  function riprendi(lista, chi = '') {
    const rs = scegli(lista).filter(r => mano[r]), note = [];
    if (panic && rs.some(r => r !== 'audio')) return { ok: false, error: 'PANIC acceso: prima togli il nero.' };
    const keys = [];
    for (const r of rs) prova(r, () => {
      const rec = mano[r]; delete mano[r];
      if (rec.di !== quale()) { note.push(`${REPARTI[r].nome}: lo show è cambiato, niente da riprendere`); return; }
      keys.push(...rec.tracce.filter(k => layout()?.[k]));
      if (rec.td && !comando(dmxId(), { action: 'enable', service: REPARTI[r].td })) note.push('broker non collegato: luci non raggiunte');
      if (rec.follow && !video.send({ cmd: 'vtl.follow', on: true })) note.push('motore video non collegato');
      if (rec.auto) { const e = auto?.riprendi(rec.auto); if (e) note.push(`Autoplay: ${e}`); }
    });
    if (keys.length) prova('tracce', () => attiva(keys, true));
    if (rs.length) log(`RIPRENDI${chi ? ' da ' + chi : ''}: ${rs.map(r => REPARTI[r].nome).join(', ')}`);
    salva(); giro(true);
    return { ok: true, note, stato: leggi() };
  }

  function neroLuci(on) { osc('/dmx/blackout', [on ? 1 : 0]); comando(dmxId(), { action: on ? 'enable' : 'disable', service: 'dmx_blackout' }); }
  const neroVideo = on => video.send({ cmd: 'blackout', on });
  function fai(chi = '', prima = null) {
    // prima il nero ovunque, poi il resto
    prova('luci', () => neroLuci(true));
    prova('laser', () => comando(laserId, { action: 'blackout' }));
    prova('video', () => neroVideo(true));
    const deck = panic?.deck || (Array.isArray(prima?.deck) ? prima.deck.filter(d => d === 'a' || d === 'b') : null) || ['a', 'b'].filter(d => prova('deck', () => servizio(patchdeckId, 'deck_' + d)) === true);
    prova('PatchDeck', () => { for (const d of ['a', 'b']) comando(patchdeckId, { action: 'disable', service: 'deck_' + d }); });
    panic = { quando: ora(), deck };
    log(`PANIC${chi ? ' da ' + chi : ''}: nero su luci, laser, video e PatchDeck`);
    return prendi(DA_PANIC, 'PANIC', prima);
  }
  // via il nero; le tracce restano in LIVE (RIPRENDI a parte) e il laser disarmato
  function togli(chi = '') {
    if (!panic) return { ok: true, note: [], stato: leggi() };
    const p = panic; panic = null;
    prova('luci', () => neroLuci(false));
    prova('video', () => neroVideo(false));
    prova('PatchDeck', () => { for (const d of p.deck || []) comando(patchdeckId, { action: 'enable', service: 'deck_' + d }); });
    log(`PANIC tolto${chi ? ' da ' + chi : ''}: il laser resta disarmato`);
    salva(); giro(true);
    return { ok: true, note: [], stato: leggi() };
  }

  // com'e' andata davvero, reparto per reparto: nero | acceso | attesa (non ancora confermato) | assente
  function esito() {
    if (!panic) return null;
    const di = (id, f) => { const s = vivo(id); if (!s) return 'assente'; return s.at < panic.quando ? 'attesa' : f(s.j) ? 'nero' : ora() - panic.quando < CONFERMA_MS ? 'attesa' : 'acceso'; };
    const v = video.stato();
    return {
      luci: di(dmxId(), j => j.services?.dmx_blackout === 'active'),
      laser: di(laserId, j => !(j.laser?.cubes || []).some(c => c && c.armed)),
      video: !v ? 'assente' : v.blackout ? 'nero' : ora() - panic.quando < CONFERMA_MS ? 'attesa' : 'acceso',
      patchdeck: di(patchdeckId, j => j.services?.deck_a !== 'active' && j.services?.deck_b !== 'active'),
    };
  }
  function leggi() {
    return { mano: Object.fromEntries(Object.entries(mano).map(([r, x]) => [r, { da: x.da, riprende: x.tracce.length + (x.td ? 1 : 0) + (x.follow ? 1 : 0) + (x.auto ? 1 : 0) }])),
      panic: panic ? { quando: panic.quando, esito: esito() } : null };
  }
  // un reparto rimesso in TIMELINE a mano, o un altro show: non e' piu' "mano mia"
  function giro(forza) {
    let via = false;
    for (const r of Object.keys(mano)) {
      const x = mano[r], s = x.td ? stato(dmxId()) : null;
      if (x.di !== quale() || REPARTI[r].doc.some(segue) || (s && s.at > x.da + CONFERMA_MS && s.j?.services?.[REPARTI[r].td] === 'active')) { delete mano[r]; via = true; }
    }
    if (via) salva();
    const st = leggi(), k = JSON.stringify(st);
    if (!forza && k === ultimo) return;
    ultimo = k;
    broadcast({ type: 'mano', state: st });
    // per chi agisce da fuori (Node-RED di Gaia, il futuro Regista): cosa non deve toccare
    const m = JSON.stringify({ panic: !!panic, mano: Object.keys(mano) });
    if (m !== ultimoMqtt && mqtt(TOPIC, { ...JSON.parse(m), ts: ora() }, { retain: true })) ultimoMqtt = m;
  }
  const timer = setInterval(() => prova('giro', () => giro(false)), giroMs);
  timer.unref?.();
  return {
    prendi, riprendi, panic: fai, togli, stato: leggi,
    videoSu: () => { if (panic) prova('video', () => neroVideo(true)); },
    // DMX Master diversa, o broker tornato: chi non ha sentito il PANIC lo sente adesso
    ridillo: () => { if (panic) { prova('luci', () => neroLuci(true)); prova('laser', () => comando(laserId, { action: 'blackout' })); for (const d of ['a', 'b']) prova('PatchDeck', () => comando(patchdeckId, { action: 'disable', service: 'deck_' + d })); } },
    stop: () => clearInterval(timer), _salvato: () => coda,
  };
}

module.exports = { REPARTI, TUTTI, DA_PANIC, TOPIC, scegli, startManoMia };
