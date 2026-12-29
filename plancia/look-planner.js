'use strict';
// Quali look della Regia vanno in ogni sezione della "Timeline da descrizione" (fase 2, 29/12/2026, docs/catalogo-gaia.md).
// Il codice fa la rosa per ogni sezione dal catalogo approvato; Ollama sceglie dalla rosa (e dalle clip della cartella
// video); poi il codice ricontrolla. Regole: solo voci approvate, mai quelle che scattano, energia e colori della
// sezione, mai due look pesanti di fila (in dissolvenza si vedono insieme), mai lo stesso look due volte.
// L'umore viene dalla traccia GAIA della timeline, se e' accesa e ne ha uno; altrimenti dalle parole della sezione.
const { UMORI } = require('./catalogo');

// parole intere o radici, in italiano e in inglese: i modelli piccoli mescolano ("Violeto", "Mysterious")
const PAROLE = {
  calm: /\b(calm|lent[oaie]\b|morbid|dolc|seren|sospes|respir|quiet|rilass|delicat|notturn|soft|slow|gentle|relax|peace)/,
  stress: /\b(tes[oaie]\b|tension|cup[oaie]\b|aggress|cattiv|violen(t|z)|ansi|minaccios|dur[oaie]\b|industrial|tense|dark|harsh)/,
  social: /\b(fest[aeo]|allegr|social|gioi|ball[oi]\b|balla|euforic|insieme|solar|happy|joy|party|cheer)/,
  curiosity: /\b(curio|mister|myster|sogn|dream|stran[oaie]\b|ipnotic|hypnotic|psichedel|psychedel|esplor|magi[ca]|oniric)/,
};
// radici del testo -> colori del catalogo; caldo e freddo a parte
const COLORE = [
  [/^(ross|red$)/, ['rosso']], [/^(aranc|orang)/, ['arancio']], [/^(ambra|amber|oro$|dorat|gold)/, ['arancio', 'giallo']], [/^(fuoco|fire)/, ['rosso', 'arancio']],
  [/^(giall|yellow)/, ['giallo']], [/^lime/, ['lime']], [/^(verd|green)/, ['verde', 'menta', 'lime']], [/^(turches|turquois|menta)/, ['ciano', 'menta']],
  [/^(cian|cyan|acqua|azzurr|celest)/, ['azzurro', 'ciano']], [/^(blu$|blue)/, ['blu', 'azzurro']], [/^(viol(a$|et)|porpor|purpl)/, ['viola', 'magenta']],
  [/^(magent|fucsi|fuchsi|ros[ae]$|pink)/, ['magenta', 'rosa']], [/^(bianc|white|ner[oaie]$|black|grigi|gr[ae]y)/, ['bianco e nero']],
];
const parole = s => String(s || '').toLowerCase().match(/[a-zà-ù]+/g) || [];
function coloriChiesti(testo) {
  const w = parole(testo);
  return { colori: [...new Set(w.flatMap(x => COLORE.filter(c => c[0].test(x)).flatMap(c => c[1])))], temperatura: w.some(x => /^(cald[oaie]|warm)$/.test(x)) ? 'caldo' : w.some(x => /^(fredd[oaie]|cold|cool)$/.test(x)) ? 'freddo' : null };
}
// umore di Gaia a un certo punto: l'ultima cue "umore" con una dimensione che non sia l'energia
function umoreTraccia(gaia, fine) {
  if (!gaia?.active || !Array.isArray(gaia.cues)) return null;
  const c = gaia.cues.filter(c => c && c.action === 'mood' && Object.hasOwn(UMORI, c.dim) && +c.delta > 0 && +c.time < fine - 0.5).sort((a, b) => a.time - b.time).pop();
  return c ? c.dim : null;
}
const umoreParole = s => { const t = `${s.name || ''} ${s.mood || ''}`.toLowerCase(); return Object.keys(PAROLE).find(k => PAROLE[k].test(t)) || null; };

// caso ripetibile
const dado = seme => { let r = (seme >>> 0) || 1; return () => (r = (Math.imul(r, 1664525) + 1013904223) >>> 0) / 4294967296; };

/**
 * voci: quelle del catalogo; sezioni: scaletta [{name, seconds, energy, mood, colors}]; gaia = layout.gaiaTimeline
 * -> {sezioni: [{umore, da, rosa: [id...]}], lib: [{id, name, desc}], nomi: {id: nome}, note: []}; id = "look:lava/magma"
 */
function prepara(voci, sezioni, { gaia = null, seme = 1, quanti = 8 } = {}) {
  const ok = voci.filter(v => v.tipo === 'look' && v.scelta === 'si' && !v.escluso && !v.scatta && v.energia != null && !v.avviso), rnd = dado(seme), caso = new Map(ok.map(v => [v.id, rnd()]));
  let t = 0; const note = [], traccia = new Set();
  const out = sezioni.map((s, i) => {
    t += +s.seconds || 0;
    const tr = umoreTraccia(gaia, t), umore = tr || umoreParole(s), e = Math.max(0, Math.min(100, Number.isFinite(+s.energy) ? +s.energy : 50));
    if (tr) traccia.add(i);
    const c = coloriChiesti(s.colors), U = umore && UMORI[umore];
    const voto = v => {
      let p = Math.abs(v.energia - e) + caso.get(v.id) * 14;
      if (c.colori.length) p += c.colori.some(x => v.colori.includes(x)) ? (c.colori.includes(v.colori[0]) ? 0 : 12) : 60;
      else if (c.temperatura) p += v.temperatura === c.temperatura ? 0 : 45;
      else if (U) p += U.temperature.includes(v.temperatura) ? 0 : 25;
      if (v.lampi > 1 && e < 70) p += 25;
      if (v.peso === 'pesante') p += 8;
      if (!v.dati.campo) p += 20; // Plasma, Rumore, Barre...: senza parametri, meglio un Tessuto
      return p;
    };
    // al massimo due dello stesso generatore: la rosa deve offrire cose diverse
    // (e niente che stia molto peggio del migliore, purche' ne restino tre)
    const per = {}, rosa = [], fila = ok.map(v => [voto(v), v]).sort((a, b) => a[0] - b[0] || a[1].id.localeCompare(b[1].id));
    for (const [p, v] of fila) {
      if (rosa.length >= 3 && p > fila[0][0] + 18) break;
      const g = v.gruppo; if ((per[g] || 0) >= 2) continue;
      per[g] = (per[g] || 0) + 1; rosa.push(v); if (rosa.length >= quanti) break;
    }
    return { umore, da: tr ? 'traccia Gaia' : umore ? 'testo' : null, rosa };
  });
  if (traccia.size) note.push(`video: in ${traccia.size} sezion${traccia.size === 1 ? 'e' : 'i'} l'umore viene dalla traccia GAIA.`);
  const usati = new Map(); out.forEach(s => s.rosa.slice(0, 5).forEach(v => usati.set(v.id, v)));
  return {
    sezioni: out.map(s => ({ ...s, rosa: s.rosa.map(v => v.id) })), note, voci: new Map(ok.map(v => [v.id, v])),
    lib: [...usati.values()].map(v => ({ id: v.id, name: `${v.gruppo} ${v.nome}`, desc: `energia ${v.energia}, ${v.colori.join(' ')}` })),
  };
}

// il piano di Ollama ({video} per sezione) ricontrollato: -> {sections: [{video}], corrections, nomi}
function sistema(plan, P, sezioni) {
  const usati = new Set(), quando = new Map(), corrections = [...P.note]; let messi = 0, prima = null;
  const pesante = id => P.voci.get(id)?.peso === 'pesante';
  const libero = id => !usati.has(id) && !(pesante(id) && prima && pesante(prima));
  const sections = sezioni.map((s, i) => {
    const rosa = P.sezioni[i]?.rosa || []; let id = String(plan?.sections?.[i]?.video || '');
    const look = id.startsWith('look:');
    // clip della cartella video: la sceglie Ollama dal nome. "Come prima" solo se l'energia non cambia molto
    const resta = !id && i && prima && Math.abs((+s.energy || 0) - (+sezioni[i - 1].energy || 0)) < 20;
    if (resta || (id && !look)) { if (id) prima = id; return { video: id }; }
    if (!(look && rosa.includes(id) && libero(id))) {
      // finita la rosa (show lunghi) torna il look visto da piu' tempo: come un tema che ritorna
      id = rosa.find(libero) || (sezioni.length > 12 ? rosa.filter(x => x !== prima && !(pesante(x) && prima && pesante(prima))).sort((a, b) => (quando.get(a) ?? -1) - (quando.get(b) ?? -1))[0] : '') || '';
      if (id) messi++;
    }
    if (id) { usati.add(id); quando.set(id, i); prima = id; }
    return { video: id };
  });
  if (messi) corrections.push(`video: ${messi} look scelt${messi === 1 ? 'o' : 'i'} dal codice (energia, colori e umore della sezione, niente ripetizioni).`);
  const nomi = {};
  for (const s of sections) { const v = P.voci.get(s.video); if (v) nomi[s.video] = { nome: `${v.gruppo} · ${v.nome}`, img: v.img || '', energia: v.energia }; }
  return { sections, corrections, nomi };
}

// luci, laser e PatchDeck: dall'elenco del palco (lib della pagina) solo cio' che e' approvato nel catalogo.
// Una lista senza nessuna voce approvata resta intera, con un avviso; il laser no: senza approvazione resta spento.
// Lo strobo passa solo se lo chiede chi scrive la descrizione, come prima
const TIPI = { lights: { scenes: 'scena', heads: 'scena', chases: 'chase', effects: 'lucifx', motions: 'movimento' }, laser: { laser: 'laser' }, patchdeck: { patches: 'patch' } };
const NOMI = { scenes: 'scene', heads: 'posizioni delle teste', chases: 'chase', effects: 'effetti', motions: 'movimenti', laser: 'scene laser', patches: 'patch' };
function soloApprovate(voci, reparto, lib, prompt = '') {
  const T = TIPI[reparto], out = { ...lib }, note = []; if (!T) return { lib: out, note };
  const m = new Map(voci.map(v => [v.id, v])), strobo = /strob/i.test(prompt);
  for (const [k, tipo] of Object.entries(T)) {
    const l = Array.isArray(lib?.[k]) ? lib[k] : []; if (!l.length) continue;
    const si = l.filter(x => { const v = m.get(`${tipo}:${x.id}`); return v && (v.escluso ? strobo && /strob/i.test(v.escluso) && tipo !== 'patch' : v.scelta === 'si'); });
    if (si.length || k === 'laser') out[k] = si;
    if (!si.length) note.push(k === 'laser' ? 'laser: nessuna scena approvata in "Cosa può fare Gaia", resta spento.' : `${NOMI[k]}: nessuna approvata in "Cosa può fare Gaia", usate tutte.`);
  }
  return { lib: out, note };
}

module.exports = { soloApprovate, prepara, sistema, coloriChiesti, umoreTraccia, umoreParole };
