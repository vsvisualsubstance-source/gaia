'use strict';
// Catalogo di Gaia (29/12/2026, docs/catalogo-gaia.md): tutto quello che Gaia puo' usare in uno show, in un
// posto solo. Look della Regia, patch ed effetti di PatchDeck, luci DMX, laser, umori, e le azioni con i loro
// limiti. Qui NON si comanda niente: si elenca, si approva (pagina /catalogo/) e si controlla una richiesta.
//
//   catalogo/regia.json    scritto dalla Regia: gaia-regia --catalogo (preset, parametri, effetti)
//   catalogo/misure.json   misurato dal motore: luce, movimento, colore, lampi, peso (tools/misura-catalogo.js)
//   catalogo/luci.json     palette di partenza di DMX Master e umori del Gaia VJ (Node-RED del Core)
//   data/catalogo.json     le scelte di chi approva e l'ultima volta che si sono visti PatchDeck e DMX Master

const fs = require('fs');
const path = require('path');
const http = require('http');

const DIR = path.join(__dirname, 'catalogo');
const leggi = f => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return null; } };
const num = (v, d) => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const lim = (v, a, b) => Math.max(a, Math.min(b, v));

/* ---------- etichette ---------- */
const COLORI = ['rosso', 'arancio', 'giallo', 'lime', 'verde', 'menta', 'ciano', 'azzurro', 'blu', 'viola', 'magenta', 'rosa'];
const CALDI = new Set(['rosso', 'arancio', 'giallo', 'rosa']), FREDDI = new Set(['menta', 'ciano', 'azzurro', 'blu', 'viola']);
// 12 spicchi della ruota in percento -> nomi dei colori che contano e temperatura
function daRuota(ruota, sat = 1, soglia = 0.05) {
  if (!Array.isArray(ruota) || sat < soglia) return { colori: ['bianco e nero'], temperatura: 'neutro' };
  const colori = ruota.map((p, i) => [p, COLORI[i]]).filter(x => x[0] >= 15).sort((a, b) => b[0] - a[0]).slice(0, 3).map(x => x[1]);
  const somma = s => ruota.reduce((t, p, i) => t + (s.has(COLORI[i]) ? p : 0), 0), c = somma(CALDI), f = somma(FREDDI);
  return { colori: colori.length ? colori : ['tutti'], temperatura: c >= 60 ? 'caldo' : f >= 60 ? 'freddo' : 'misto' };
}
// colori rgb 0-1 di una palette -> ruota
function ruotaDi(rgb) {
  const r = Array(12).fill(0); let sat = 0;
  for (const c of rgb || []) {
    const [a, b, g] = [c[0], c[1], c[2]], mx = Math.max(a, b, g), d = mx - Math.min(a, b, g);
    if (d < 0.04) continue;
    const h = mx === a ? (((b - g) / d) % 6 + 6) % 6 : mx === b ? (g - a) / d + 2 : (a - b) / d + 4;
    r[Math.round(h * 2) % 12] += d; sat += d;
  }
  const t = r.reduce((x, y) => x + y, 0) || 1;
  return { ruota: r.map(x => Math.round(x / t * 100)), sat: sat / Math.max(1, (rgb || []).length) };
}
const hexRgb = h => [1, 3, 5].map(i => parseInt(String(h).slice(i, i + 2), 16) / 255);

// Energia 0-100 dalle misure: quanto si muove (scala logaritmica: 0.02 fermo, 2 frenetico) e quanta luce fa
function energiaDi(m) {
  const moto = lim((Math.log10(Math.max(m.moto, 1e-4)) + 1.7) / 2, 0, 1), luce = lim(m.luce / 0.55, 0, 1);
  return Math.round(lim(moto * 78 + luce * 22, 0, 100));
}
const FRAME = 1000 / 60;          // ms per fotogramma: oltre, un look da solo non regge i 60
const pesoDi = ms => (ms >= 9 ? 'pesante' : ms >= 4 ? 'medio' : 'leggero');

/* ---------- limiti: nel codice, non nel testo del modello ---------- */
const LAMPI_MAX = 3;           // lampi al secondo
const FEEDBACK_MAX = 0.65;     // famiglia feedback di PatchDeck: sopra si va a bianco (regola del Gaia VJ)
const FEEDBACK = new Set(['feedback', 'fb_scale', 'fb_blur']);

// Azioni: campi con tipo e limiti; ogni = secondi minimi fra due azioni uguali sullo stesso bersaglio
const AZIONI = {
  'regia.look': { reparto: 'regia', nome: 'Porta in onda un look', campi: { look: 'voce:look', canale: [0, 15, 'intero'], dissolvenza: [1, 16] }, ogni: 8, via: 'motore video: prepara sul canale coperto, poi dissolve' },
  'regia.clip': { reparto: 'regia', nome: 'Porta in onda un video della libreria', campi: { file: 'testo', canale: [0, 15, 'intero'], dissolvenza: [0.5, 16] }, ogni: 4, via: 'motore video' },
  'regia.gesto': { reparto: 'regia', nome: 'Gesto pronto sull\'immagine', campi: { gesto: 'voce:gesto', canale: [0, 15, 'intero'], quanto: [0, 1], dissolvenza: [0.5, 16] }, ogni: 2, via: 'effetti del canale' },
  'regia.effetto': { reparto: 'regia', nome: 'Un effetto di canale', campi: { effetto: 'voce:effetto', canale: [0, 15, 'intero'], valore: 'dell\'effetto' }, ogni: 1, via: 'effetti del canale' },
  'regia.programma': { reparto: 'regia', nome: 'Un effetto su tutto il programma', campi: { effetto: 'voce:programma', valore: 'dell\'effetto' }, ogni: 4, via: 'effetti del programma' },
  'regia.crossfader': { reparto: 'regia', nome: 'Passa da A a B', campi: { verso: [0, 1], dissolvenza: [1, 16], transizione: 'voce:transizione' }, ogni: 4, via: 'crossfader' },
  'regia.reattivita': { reparto: 'regia', nome: 'Lega un effetto al suono', campi: { bersaglio: 'voce:bersaglio', banda: 'voce:banda', canale: [0, 15, 'intero'], quanto: [0, 1] }, ogni: 8, via: 'reattività audio del canale' },
  'regia.testo': { reparto: 'regia', nome: 'Un testo sullo schermo', campi: { testo: 'testo', stile: 'voce:stile', dissolvenza: [0.5, 8] }, ogni: 8, via: 'testo del motore' },
  'regia.sfuma': { reparto: 'regia', nome: 'Sfuma il video verso il nero e ritorno', campi: { dissolvenza: [2, 16], buio: [0, 6] }, ogni: 60, via: 'master della Regia' },
  'patchdeck.patch': { reparto: 'patchdeck', nome: 'Carica una patch su un deck', campi: { patch: 'voce:patch', deck: ['A', 'B'] }, ogni: 8, via: 'load_x<n>_<a|b>, sul deck coperto' },
  'patchdeck.mostra': { reparto: 'patchdeck', nome: 'Mostra un deck', campi: { deck: ['A', 'B', 'AB'], dissolvenza: [1, 16] }, ogni: 4, via: 'deck_mix' },
  'patchdeck.effetto': { reparto: 'patchdeck', nome: 'Un effetto di PatchDeck', campi: { effetto: 'voce:pdfx', valore: [0, 1] }, ogni: 2, via: 'parametri di PatchDeck' },
  'luci.scena': { reparto: 'luci', nome: 'Una scena luci', campi: { scena: 'voce:scena', dissolvenza: [0.5, 16] }, ogni: 4, via: 'DMX Master' },
  'luci.palette': { reparto: 'luci', nome: 'Una palette sui gruppi di luci', campi: { palette: 'voce:palette', gruppo: 'testo?' }, ogni: 4, via: 'DMX Master, dmx_<gruppo>_palette' },
  'luci.stanza': { reparto: 'luci', nome: 'Una palette sulle luci della stanza', campi: { palette: 'voce:palettepi', stanza: 'testo', dissolvenza: [1, 16] }, ogni: 8, via: 'gaia/dmx/<stanza>/command' },
  'luci.sequenza': { reparto: 'luci', nome: 'Una sequenza di scene (chase)', campi: { sequenza: 'voce:chase' }, ogni: 8, via: 'motore dei chase' },
  'luci.effetto': { reparto: 'luci', nome: 'Un effetto sulle luci', campi: { effetto: 'voce:lucifx' }, ogni: 8, via: 'effetti luci' },
  'luci.movimento': { reparto: 'luci', nome: 'Un movimento delle teste', campi: { movimento: 'voce:movimento' }, ogni: 8, via: 'motore delle teste' },
  'luci.livello': { reparto: 'luci', nome: 'Alza o abbassa un gruppo', campi: { gruppo: 'testo', livello: [0.1, 0.9], dissolvenza: [1, 16] }, ogni: 4, via: 'livello del gruppo' },
  'laser.scena': { reparto: 'laser', nome: 'Una scena laser approvata', campi: { scena: 'voce:laser', dissolvenza: [0.5, 8] }, ogni: 8, persona: true, via: 'traccia laser; il laser lo arma una persona' },
  'laser.spegni': { reparto: 'laser', nome: 'Toglie il laser', campi: {}, ogni: 0, via: 'traccia laser' },
  'audio.brano': { reparto: 'audio', nome: 'Un brano della libreria', campi: { brano: 'testo', dissolvenza: [2, 16] }, ogni: 60, via: 'motore audio' },
  'gaia.parla': { reparto: 'gaia', nome: 'Gaia dice una frase', campi: { testo: 'testo' }, ogni: 30, via: 'traccia GAIA' },
  'gaia.umore': { reparto: 'gaia', nome: 'Sposta l\'umore di Gaia', campi: { dimensione: ['energy', 'calm', 'social', 'curiosity', 'stress'], quanto: [-0.3, 0.3] }, ogni: 10, via: 'traccia GAIA' },
  'gaia.sogno': { reparto: 'gaia', nome: 'Racconta un sogno', campi: {}, ogni: 300, via: 'traccia GAIA' },
  'gaia.ricorda': { reparto: 'gaia', nome: 'Tiene un ricordo dello show', campi: { testo: 'testo' }, ogni: 10, via: 'traccia GAIA' },
  'gaia.evento': { reparto: 'gaia', nome: 'Manda un evento a TouchDesigner', campi: { testo: 'testo' }, ogni: 2, via: 'traccia GAIA' },
};
// Mai a Gaia: si rifiutano sempre, anche se qualcuno le chiede
const MAI = {
  'laser.arma': ['Armare il laser', 'lo fa una persona, sempre'],
  'laser.zone': ['Zone, potenza e allineamento del laser', 'sicurezza del pubblico'],
  'luci.strobo': ['Strobo delle luci', 'lampi: solo una persona'],
  'luci.blackout': ['Blackout secco delle luci', 'Gaia può solo sfumare'],
  'regia.blackout': ['Blackout secco del video', 'Gaia può solo sfumare'],
  'regia.uscite': ['Uscite, proiettore, mapping, risoluzione', 'accendere o spostare un\'uscita è di una persona'],
  'audio.volume': ['Volume generale', 'lo tiene una persona'],
  'show.panic': ['PANIC e stop dello show', 'sono i comandi per fermare anche lei'],
};
// quante azioni al minuto per reparto
const RITMO = { regia: 12, patchdeck: 8, luci: 10, laser: 4, audio: 1, gaia: 3 };

// Gesti: combinazioni di effetti gia' provate, con un solo cursore (0 = riposo, 1 = pieno)
const GESTI = [
  { id: 'gesto:apri', nome: 'Apri', nota: 'più luce e colore, l\'immagine respira', energia: 65, fx: { zoom: [1, 0.85], sat: [100, 135], bri: [100, 118] } },
  { id: 'gesto:stringi', nome: 'Stringi', nota: 'si entra dentro l\'immagine', energia: 70, fx: { zoom: [1, 1.7], con: [100, 130] } },
  { id: 'gesto:sporca', nome: 'Sporca', nota: 'grana e onde', energia: 75, fx: { noise: [0, 0.35], deform: [0, 0.4] } },
  { id: 'gesto:sciogli', nome: 'Sciogli', nota: 'sfoca e ondeggia', energia: 30, fx: { blur: [0, 12], deform: [0, 0.25], dfreq: [4, 2] } },
  { id: 'gesto:gira', nome: 'Gira i colori', nota: 'la tinta scorre piano', energia: 50, fx: { hspin: [0, 40] } },
  { id: 'gesto:scolora', nome: 'Scolora', nota: 'verso il bianco e nero', energia: 25, fx: { sat: [100, 0], bri: [100, 85] } },
  { id: 'gesto:riposa', nome: 'Riposa', nota: 'tutti gli effetti tornano a zero', energia: 20, fx: {} },
];
// effetti che Gaia non spinge fino in fondo: tetto sotto il massimo della Regia
const TETTI = { bri: 130, con: 180, inv: 0, noise: 0.5, hspin: 90, stereo: 0, blur: 24, sat: 180, zoom: 2.5, 'p.gli': 0.5 };

/* ---------- voci ---------- */
function vociRegia(regia, misure) {
  const out = [], gen = new Map((regia?.generatori || []).map(g => [g.key, g]));
  for (const l of regia?.look || []) {
    const g = gen.get(l.gen), m = misure?.look?.[l.id];
    if (!g || g.tipo === 'servizio') continue;
    const v = { id: 'look:' + l.id, tipo: 'look', reparto: 'regia', gruppo: g.nome, nome: l.nome, img: m ? `img/${l.id.replace('/', '--')}.jpg` : '', dati: { gen: l.gen, campo: l.campo, valori: l.valori } };
    if (m) Object.assign(v, { energia: energiaDi(m), ...daRuota(m.ruota, m.sat / Math.max(m.luce, 0.005), 0.22), luce: m.luce, moto: m.moto, lampi: m.lampi_s, peso: pesoDi(m.gpu_ms), gpu_ms: m.gpu_ms });
    if (l.gen === 'strobe') v.escluso = 'è uno strobo: lo accende solo una persona';
    else if (m && m.lampi_s > LAMPI_MAX) v.escluso = `troppi lampi: ${m.lampi_s} al secondo`;
    else if (m && m.luce < 0.004) v.avviso = 'nella misura è quasi nero: serve qualcosa da mostrare (musica o un altro canale)';
    if (m && m.gpu_ms > FRAME) v.scatta = true;
    if (v.scatta && !v.escluso && !v.avviso) v.avviso = `scatta: da solo fa ${Math.round(1000 / m.gpu_ms)} fotogrammi al secondo (misurato su ${misure.scheda || 'questa scheda'})`;
    out.push(v);
  }
  out.sort((a, b) => !a.img - !b.img); // senza miniatura (la vecchia Spectra) in fondo
  for (const g of GESTI) out.push({ ...g, tipo: 'gesto', reparto: 'regia', gruppo: 'Gesti' });
  const tetto = (k, p) => (TETTI[k] == null ? p.max : Math.min(p.max, TETTI[k]));
  for (const p of regia?.effetti || []) {
    const v = { id: 'effetto:' + p.k, tipo: 'effetto', reparto: 'regia', gruppo: 'Effetti di canale', nome: p.nome, dati: { k: p.k, min: p.min, max: tetto(p.k, p), base: p.base, unita: p.unita || '' } };
    if (['inv', 'stereo', 'smode'].includes(p.k)) v.escluso = p.k === 'inv' ? 'inverte tutto di colpo: fa un lampo' : 'serve solo con gli occhiali 3D';
    out.push(v);
  }
  for (const p of regia?.programma || []) out.push({ id: 'programma:' + p.k, tipo: 'programma', reparto: 'regia', gruppo: 'Effetti sul programma', nome: p.nome, dati: { k: p.k, min: p.min, max: tetto('p.' + p.k, p), base: p.base } });
  const lista = (l, tipo, gruppo) => (l || []).forEach(x => out.push({ id: `${tipo}:${x.k || x.nome}`, tipo, reparto: 'regia', gruppo, nome: x.nome, dati: x }));
  lista(regia?.transizioni, 'transizione', 'Transizioni A/B');
  lista(regia?.fusioni, 'fusione', 'Fusioni fra canali');
  lista(regia?.reattivita?.bersagli, 'bersaglio', 'Reattività: cosa si muove');
  lista(regia?.reattivita?.bande, 'banda', 'Reattività: con che suono');
  lista(regia?.testo?.stili, 'stile', 'Stili del testo');
  return out;
}
function vociPatchdeck(visto, curate) {
  const m = visto?.matrice, lab = m?.patch_labels, out = [];
  const nome = n => (Array.isArray(lab) ? lab[n - 1] : lab?.[n]) || `patch ${n}`;
  const patches = Array.isArray(m?.patches) && m.patches.length ? m.patches : Array.from({ length: 42 }, (_, i) => i + 1);
  for (const n of patches) out.push({ id: 'patch:' + n, tipo: 'patch', reparto: 'patchdeck', gruppo: 'Patch', nome: nome(n), img: visto?.miniature?.[n] || '', dati: { patch: n }, ...(curate?.includes(n) ? { gaiaVj: true } : {}) });
  const fx = m?.fx_params && Object.keys(m.fx_params).length ? m.fx_params : { edge: {}, feedback: {}, fb_scale: {}, fb_blur: {}, mirror: {} };
  for (const k of Object.keys(fx)) if (k !== 'deck_mix') out.push({ id: 'pdfx:' + k, tipo: 'pdfx', reparto: 'patchdeck', gruppo: 'Effetti di PatchDeck', nome: fx[k].label || k, dati: { k, min: 0, max: FEEDBACK.has(k) ? FEEDBACK_MAX : 1 }, ...(FEEDBACK.has(k) ? { avviso: `tetto ${FEEDBACK_MAX}: sopra va a bianco` } : {}) });
  return out;
}
const ENERGIA_FX = { sine: 35, pulse: 60, saw: 55, square: 70, random: 65 };
function vociLuci(visto, layout, luci) {
  const out = [], cat = visto?.palette || luci?.palette || [];
  const colora = rgb => { const r = ruotaDi(rgb); return { ...daRuota(r.ruota, r.sat), rgb }; };
  for (const p of cat) out.push({ id: 'palette:' + p.nome, tipo: 'palette', reparto: 'luci', gruppo: 'Palette (DMX Master)', nome: p.nome, ...colora(p.colori), dati: { palette: p.nome } });
  for (const p of luci?.palettePi || []) out.push({ id: 'palettepi:' + p.nome, tipo: 'palettepi', reparto: 'luci', gruppo: 'Palette della stanza (Raspberry)', nome: p.nome, ...colora(p.colori), dati: { palette: p.nome }, ...(p.nome === 'Off' ? { escluso: 'spegne di colpo: Gaia può solo sfumare' } : {}) });
  const esclusoStrobo = t => (/strob/i.test(t) ? { escluso: 'strobo: lo accende solo una persona' } : {});
  for (const s of visto?.scene || []) {
    const rgb = Object.values(s.preview || {}).flatMap(g => (Array.isArray(g?.colors) ? g.colors : [])), c = s.categories || [];
    out.push({ id: 'scena:' + s.id, tipo: 'scena', reparto: 'luci', gruppo: 'Scene (DMX Master)', nome: s.label || s.id, ...(rgb.length ? colora(rgb) : {}), dati: { scena: s.id }, ...(c.length === 1 && c[0] === 'strobe' ? { escluso: 'strobo: lo accende solo una persona' } : esclusoStrobo(s.label || s.id)) });
  }
  for (const c of layout?.chases || []) out.push({ id: 'chase:' + c.id, tipo: 'chase', reparto: 'luci', gruppo: 'Sequenze del progetto', nome: c.name, energia: 65, dati: { passi: (c.steps || []).length }, ...esclusoStrobo(c.name) });
  for (const f of layout?.lightFx || []) out.push({ id: 'lucifx:' + f.id, tipo: 'lucifx', reparto: 'luci', gruppo: 'Effetti luci del progetto', nome: f.name, energia: ENERGIA_FX[f.shape] || 50, dati: { gruppo: f.target?.group || '', canale: f.channel }, ...(f.channel === 'strobe' ? { escluso: 'strobo: lo accende solo una persona' } : esclusoStrobo(f.name)) });
  for (const h of layout?.headMotions || []) out.push({ id: 'movimento:' + h.id, tipo: 'movimento', reparto: 'luci', gruppo: 'Movimenti delle teste', nome: h.name, energia: /lent|vaga/i.test(h.name) ? 25 : 55, dati: {} });
  return out;
}
function vociLaser(layout) {
  return (layout?.laserScenes || []).map(s => ({ id: 'laser:' + s.id, tipo: 'laser', reparto: 'laser', gruppo: 'Scene laser del progetto', nome: s.name || s.id, energia: 75, dati: { scena: s.id }, avviso: 'il laser lo arma una persona presente' }));
}

/* ---------- umori ---------- */
// l'umore di Gaia sceglie CHE COSA, l'energia QUANTO: come il Gaia VJ, esteso ai look della Regia
const UMORI = {
  neutra: { nome: 'Neutra', energia: [25, 60], temperature: ['misto', 'neutro', 'caldo'] },
  calm: { nome: 'Calma', energia: [0, 40], temperature: ['freddo', 'neutro'] },
  stress: { nome: 'Tesa', energia: [55, 100], temperature: ['caldo'] },
  social: { nome: 'Sociale', energia: [45, 90], temperature: ['misto', 'caldo'] },
  curiosity: { nome: 'Curiosa', energia: [30, 75], temperature: ['freddo', 'misto'] },
};
const ALIAS = { serena: 'calm', sofferente: 'stress', instabile: 'stress', viva: 'social', stabile: 'neutra', neutrale: 'neutra', calma: 'calm', tesa: 'stress', sociale: 'social', curiosa: 'curiosity' };
const umoreDi = u => { const k = ALIAS[u] || u; return UMORI[k] ? k : 'neutra'; };
// voci adatte a un umore, dalla piu' vicina; energia 0-100 (senza: il centro dell'umore)
function perUmore(voci, umore, { energia = null, tipo = 'look', n = 12, soloApprovate = true } = {}) {
  const U = UMORI[umoreDi(umore)], [a, b] = U.energia, e = energia == null ? (a + b) / 2 : lim(a + (b - a) * energia / 100, a, b);
  return voci.filter(v => v.tipo === tipo && !v.escluso && !v.scatta && v.energia != null && (!soloApprovate || v.scelta === 'si'))
    .map(v => ({ v, d: Math.abs(v.energia - e) + (U.temperature.includes(v.temperatura) ? 0 : 35) }))
    .sort((x, y) => x.d - y.d || x.v.id.localeCompare(y.v.id)).slice(0, n).map(x => x.v);
}

/* ---------- controllo di una richiesta ---------- */
// r = {azione, ...campi}; voci = quelle di voci(); storia = [{t, azione, ...campi}] (secondi); t = adesso;
// persona = c'e' qualcuno al laser; inOnda = look accesi adesso (id), per il peso sulla scheda video
function controlla(r, { voci = [], storia = [], t = 0, persona = false, inOnda = [] } = {}) {
  const errori = [], ko = m => { errori.push(m); };
  const az = r && typeof r === 'object' ? r.azione : null;
  if (Object.hasOwn(MAI, String(az))) return { ok: false, errori: [`${MAI[az][0]}: mai a Gaia (${MAI[az][1]})`] };
  const A = Object.hasOwn(AZIONI, String(az)) ? AZIONI[az] : null;
  if (!A) return { ok: false, errori: [`azione sconosciuta: ${az}`] };
  let voce = null;
  for (const [c, def] of Object.entries(A.campi)) {
    const v = r[c];
    if (typeof def === 'string' && def.startsWith('voce:')) {
      const tipo = def.slice(5), x = voci.find(o => o.tipo === tipo && (o.id === v || o.id === `${tipo}:${v}`));
      if (!x) { ko(`${c}: «${v ?? ''}» non è nel catalogo`); continue; }
      if (x.escluso) ko(`${x.nome}: ${x.escluso}`);
      else if (x.scelta !== 'si') ko(`${x.nome}: non è approvato`);
      voce = voce || x;
    } else if (def === 'testo' || def === 'testo?') {
      if (v == null && def === 'testo?') continue;
      if (typeof v !== 'string' || !v.trim() || v.length > 200) ko(`${c}: serve un testo (al massimo 200 caratteri)`);
    } else if (def === 'dell\'effetto') {
      const d = voce?.dati; if (!d) continue;
      if (typeof v !== 'number' || !Number.isFinite(v) || v < d.min || v > d.max) ko(`${voce.nome}: fra ${d.min} e ${d.max}, chiesto ${v}`);
    } else if (typeof def[0] === 'string') {
      if (!def.includes(v)) ko(`${c}: uno fra ${def.join(', ')}`);
    } else if (typeof v !== 'number' || !Number.isFinite(v) || v < def[0] || v > def[1] || (def[2] === 'intero' && !Number.isInteger(v))) ko(`${c}: fra ${def[0]} e ${def[1]}, chiesto ${v ?? 'niente'}`);
  }
  for (const k of Object.keys(r)) if (k !== 'azione' && !(k in A.campi)) ko(`${k}: campo sconosciuto`);
  if (az === 'patchdeck.effetto' && voce && num(r.valore, 0) > voce.dati.max) ko(`${voce.nome}: al massimo ${voce.dati.max}`);
  if (A.persona && !persona) ko('serve una persona presente al laser');
  // ritmo: la stessa azione sullo stesso bersaglio, e quante al minuto per reparto
  const bers = x => [x.azione, x.canale, x.deck, x.gruppo, x.stanza].join('|');
  const prima = storia.filter(x => bers(x) === bers(r)).reduce((m, x) => Math.max(m, x.t), -Infinity);
  if (A.ogni && t - prima < A.ogni) ko(`troppo presto: una ogni ${A.ogni} s, l'ultima ${Math.round((t - prima) * 10) / 10} s fa`);
  if (storia.filter(x => AZIONI[x.azione]?.reparto === A.reparto && t - x.t < 60).length >= RITMO[A.reparto]) ko(`troppe azioni: al massimo ${RITMO[A.reparto]} al minuto per ${A.reparto}`);
  if (az === 'regia.look' && voce?.peso === 'pesante') {
    const altro = inOnda.map(id => voci.find(v => v.id === id)).find(v => v && v.id !== voce.id && v.peso === 'pesante');
    if (altro) ko(`${voce.nome} e ${altro.nome} sono pesanti: uno alla volta`);
  }
  return { ok: !errori.length, errori };
}

/* ---------- stato: scelte e ultimi PatchDeck / DMX visti ---------- */
function create({ dataDir, getLayout = () => null, gaia = process.env.GAIA_NODERED || 'http://192.168.1.142:1880', log = console.log } = {}) {
  const FILE = path.join(dataDir, 'catalogo.json');
  const regia = leggi(path.join(DIR, 'regia.json')), misure = leggi(path.join(DIR, 'misure.json')), luci = leggi(path.join(DIR, 'luci.json'));
  const st = { v: 1, scelte: {}, visti: {}, curate: null, ...(leggi(FILE) || {}) };
  let timer = null, scrive = Promise.resolve();
  const scrivi = () => (scrive = scrive.catch(() => {}).then(async () => {
    await fs.promises.mkdir(dataDir, { recursive: true });
    const tmp = `${FILE}.${process.pid}.tmp`;
    await fs.promises.writeFile(tmp, JSON.stringify(st)); await fs.promises.rename(tmp, FILE);
  }));
  const fraPoco = () => { if (!timer) { timer = setTimeout(() => { timer = null; scrivi().catch(e => log('Catalogo:', e.message)); }, 2000); timer.unref?.(); } };

  function voci() {
    const lay = getLayout();
    const l = [...vociRegia(regia, misure), ...vociPatchdeck(st.visti.patchdeck, st.curate), ...vociLuci(st.visti.dmx, lay, luci), ...vociLaser(lay)];
    // effetti, transizioni e gesti valgono gia' (hanno i loro limiti); il resto lo approva una persona.
    // Le patch gia' curate in Admin per il Gaia VJ partono approvate
    const libere = new Set(['gesto', 'effetto', 'programma', 'transizione', 'fusione', 'bersaglio', 'banda', 'stile', 'pdfx']);
    for (const v of l) v.scelta = v.escluso ? 'no' : Object.hasOwn(st.scelte, v.id) ? st.scelte[v.id] : libere.has(v.tipo) || v.gaiaVj ? 'si' : null;
    return l;
  }
  // {id: 'si'|'no'|null}
  async function scegli(m) {
    const tutte = new Map(voci().map(v => [v.id, v])); let n = 0;
    if (!m || typeof m !== 'object' || Array.isArray(m)) throw new Error('scelte non valide');
    for (const [id, x] of Object.entries(m)) {
      const v = tutte.get(id);
      if (!v) throw new Error(`voce sconosciuta: ${id}`);
      if (!['si', 'no', null].includes(x)) throw new Error(`scelta non valida: ${x}`);
      if (v.escluso && x === 'si') throw new Error(`${v.nome}: ${v.escluso}`);
    }
    for (const [id, x] of Object.entries(m)) { if (x === null) delete st.scelte[id]; else st.scelte[id] = x; n++; }
    await scrivi();
    return n;
  }
  // un messaggio del broker: matrici di PatchDeck e DMX Master, per averle anche a TouchDesigner spento
  function visto(topic, obj) {
    const p = topic.split('/'); if (!obj || typeof obj !== 'object') return;
    if (p[1] === 'devices' && p[3] === 'patchdeck_matrix') {
      const { patches, patch_labels, fx_params } = obj;
      st.visti.patchdeck = { ...st.visti.patchdeck, id: p[2], quando: Date.now(), matrice: { patches, patch_labels, fx_params } }; fraPoco();
    } else if (p[1] === 'devices' && p[3] === 'patch_thumb' && obj.data) {
      const n = +(obj.patch || p[4]); if (!Number.isInteger(n) || String(obj.data).length > 60000 || !/^[\w+/=]+$/.test(obj.data)) return;
      const pd = st.visti.patchdeck = { ...st.visti.patchdeck, id: p[2] }; pd.miniature = { ...pd.miniature, [n]: `data:image/jpeg;base64,${obj.data}` }; fraPoco();
    } else if (p[1] === 'devices' && p[3] === 'show_scenes') {
      const s = obj.params?.show_scene_catalog; if (!Array.isArray(s)) return;
      st.visti.dmx = { ...st.visti.dmx, id: p[2], quando: Date.now(), scene: s.map(({ id, label, categories, preview }) => ({ id, label, categories, preview })) }; fraPoco();
    } else if (p[1] === 'devices' && p[3] === 'dmx_palettes') {
      const c = obj.params?.dmx_palette_catalog || obj.dmx_palette_catalog; if (!Array.isArray(c?.palettes)) return;
      st.visti.dmx = { ...st.visti.dmx, id: p[2], quando: Date.now(), palette: c.palettes.map(x => ({ nome: x.name, colori: x.colors || [] })) }; fraPoco();
    }
  }
  // le patch curate in Admin per il Gaia VJ (sola lettura)
  function leggiCurate() {
    return new Promise(done => {
      const r = http.get(gaia + '/gaia/vj/patchdeck-clips', { timeout: 4000 }, res => { let d = ''; res.on('data', c => { d += c; if (d.length > 1e5) r.destroy(); }); res.on('end', () => { try { const c = JSON.parse(d).clips; if (Array.isArray(c)) { st.curate = c.map(Number).filter(Number.isInteger); fraPoco(); } } catch { /* resta l'ultima */ } done(st.curate); }); });
      r.on('timeout', () => r.destroy()); r.on('error', () => done(st.curate));
    });
  }
  function tutto() {
    const l = voci(), quando = k => st.visti[k]?.quando || null;
    const umori = Object.fromEntries(Object.entries(UMORI).map(([k, u]) => [k, { ...u, ...(luci?.umori?.[k] || {}), look: perUmore(l, k, { soloApprovate: false }).map(v => v.id) }]));
    return { v: 1, voci: l.map(({ dati, ...v }) => (v.tipo === 'look' ? v : { ...v, dati })), azioni: AZIONI, mai: MAI, ritmo: RITMO, umori, visti: { patchdeck: quando('patchdeck'), dmx: quando('dmx') }, macchina: misure?.scheda || '', generatori: (regia?.generatori || []).map(g => ({ key: g.key, nome: g.nome, parametri: (g.par || []).length })) };
  }
  // bridge.js: /catalogo/ (pagina) e /api/catalogo
  function rotta(req, res) {
    const u = new URL(req.url, 'http://x'), p = u.pathname;
    if (p !== '/catalogo' && !p.startsWith('/catalogo/') && p !== '/api/catalogo' && !p.startsWith('/api/catalogo/')) return false;
    const json = (c, o) => { res.writeHead(c, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(o)); };
    const corpo = fatto => { let b = ''; req.on('data', c => { b += c; if (b.length > 262144) req.destroy(); }); req.on('end', () => { let j; try { j = JSON.parse(b || '{}'); } catch { return json(400, { ok: false, error: 'JSON non valido' }); } fatto(j); }); };
    if (p === '/api/catalogo' && req.method === 'GET') { leggiCurate().then(() => json(200, { ok: true, ...tutto() })).catch(e => json(500, { ok: false, error: e.message })); return true; }
    if (p === '/api/catalogo/voce' && req.method === 'GET') { const v = voci().find(x => x.id === u.searchParams.get('id')); json(v ? 200 : 404, v ? { ok: true, voce: v } : { ok: false, error: 'voce sconosciuta' }); return true; }
    if (p === '/api/catalogo/scelte' && req.method === 'POST') { corpo(j => scegli(j.scelte).then(n => json(200, { ok: true, n }), e => json(400, { ok: false, error: e.message }))); return true; }
    if (p === '/api/catalogo/controlla' && req.method === 'POST') { corpo(j => { try { json(200, controlla(j.richiesta, { voci: voci(), storia: Array.isArray(j.storia) ? j.storia : [], t: num(j.t, 0), persona: j.persona === true, inOnda: Array.isArray(j.inOnda) ? j.inOnda : [] })); } catch (e) { json(400, { ok: false, errori: [e.message] }); } }); return true; }
    if (p.startsWith('/api/') || !['GET', 'HEAD'].includes(req.method)) { json(404, { ok: false, error: 'non trovato' }); return true; }
    if (p === '/catalogo') { res.writeHead(301, { location: '/catalogo/' }); res.end(); return true; }
    const rel = p.slice('/catalogo/'.length) || 'index.html', ok = /^(index\.html|catalogo\.(js|css)|img\/[\w.-]+\.jpg)$/.test(rel);
    if (!ok) { res.writeHead(404); res.end(); return true; }
    const type = { html: 'text/html; charset=utf-8', js: 'text/javascript; charset=utf-8', css: 'text/css; charset=utf-8', jpg: 'image/jpeg' }[rel.split('.').pop()];
    fs.promises.readFile(path.join(DIR, rel)).then(b => { res.writeHead(200, { 'content-type': type, 'cache-control': type === 'image/jpeg' ? 'max-age=3600' : 'no-cache' }); res.end(req.method === 'HEAD' ? undefined : b); }, () => { res.writeHead(404); res.end(); });
    return true;
  }
  // ascolta il broker (sola lettura): TouchDesigner si accende e si spegne, il catalogo se lo ricorda
  function ascolta(url = process.env.PLANCIA_MQTT || 'mqtt://127.0.0.1:11883') {
    let mqtt; try { mqtt = require('mqtt'); } catch { return null; }
    const c = mqtt.connect(url, { clientId: `plancia-bridge-catalogo-${process.pid}`, reconnectPeriod: 5000, connectTimeout: 5000 });
    c.on('connect', () => c.subscribe(['gaia/devices/+/patchdeck_matrix', 'gaia/devices/+/patch_thumb/+', 'gaia/devices/+/show_scenes', 'gaia/devices/+/dmx_palettes']));
    c.on('error', () => { /* riprova da solo */ });
    c.on('message', (t, b) => { try { visto(t, JSON.parse(b.toString())); } catch { /* messaggio non nostro */ } });
    return c;
  }
  // look approvato per una clip della timeline Regia: {src, look: {id, nome, k, v}} o null. id con o senza "look:"
  function perClip(id) {
    const v = voci().find(v => v.tipo === 'look' && v.id === 'look:' + String(id).replace(/^look:/, ''));
    if (!v || v.escluso || v.scelta !== 'si') return null;
    const { gen, campo, valori } = v.dati;
    return { src: gen, nome: v.nome, ...(campo ? { look: { id: v.id.slice(5), nome: v.nome, k: campo, v: valori } } : {}) };
  }
  return { voci, perClip, scegli, visto, tutto, rotta, ascolta, leggiCurate, fine: () => scrive, controlla: (r, o = {}) => controlla(r, { voci: voci(), ...o }), perUmore: (u, o) => perUmore(voci(), u, o) };
}

module.exports = { create, controlla, perUmore, vociRegia, vociPatchdeck, vociLuci, vociLaser, energiaDi, daRuota, ruotaDi, hexRgb, umoreDi, AZIONI, MAI, RITMO, GESTI, UMORI, TETTI, FEEDBACK_MAX, LAMPI_MAX };
