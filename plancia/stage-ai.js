'use strict';
// "Palco da descrizione" con Ollama (sul PC OPS): il modello produce solo un
// PIANO COMPATTO (dimensioni + gruppi di fixture uguali con una posizione);
// la Plancia lo espande in modo deterministico (src/65-stage-ai.js).
// Provato 2026-10-21: qwen2.5-coder:7b ~40 s e piano corretto; qwen2.5:3b
// ~15 s ma dimentica fixture e sbaglia posizioni.

const http = require('http');

const OLLAMA_URL = process.env.STAGE_AI_OLLAMA || 'http://127.0.0.1:11434';
const MODEL = process.env.STAGE_AI_MODEL || 'qwen2.5-coder:7b';
const TYPES = ['par', 'bar', 'mh', 'blinder', 'haze', 'wall', 'laser', 'speaker', 'projector', 'screen'];
const ROWS = ['back', 'mid', 'front', 'truss', 'side_left', 'side_right', 'audience', 'center'];

const SCHEMA = {
  type: 'object',
  properties: {
    stage: { type: 'object', properties: { width: { type: 'number' }, depth: { type: 'number' } }, required: ['width', 'depth'] },
    groups: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          type: { type: 'string', enum: TYPES },
          count: { type: 'integer', minimum: 1, maximum: 48 },
          row: { type: 'string', enum: ROWS },
          group: { type: 'string' },
          model: { type: 'string' },
          mirror: { type: 'boolean' }
        },
        required: ['type', 'count', 'row']
      }
    },
    notes: { type: 'string' }
  },
  required: ['stage', 'groups']
};

const SYSTEM = [
  'Sei un assistente per il design luci di club e palchi. Trasformi la descrizione dell\'utente in un PIANO COMPATTO del rig, in JSON.',
  'Tipi di fixture (campo "type"): par = PAR/wash/uplight; bar = barra LED; mh = testa mobile (spot/beam/wash motorizzate); blinder; haze = macchina del fumo/haze; wall = LED wall/schermo; laser; speaker = cassa.',
  'Altri tipi: blinder = anche strobo, flash, stroboscopica; projector = proiettore; screen = schermo di proiezione ("proiettore con schermo" sono due elementi). I numeri in lettere contano: sei = 6, otto = 8.',
  '"mirror": true solo se l\'utente chiede luci a specchio, che fanno tutte la stessa cosa. "model": solo se l\'utente nomina un modello tra quelli elencati.',
  'Posizioni (campo "row"): back = fondo palco; mid = centro palco; front = bordo palco verso il pubblico; truss = americana sopra il palco; side_left / side_right = lati del palco; audience = sopra o verso il pubblico; center = un punto al centro.',
  'Un elemento di "groups" per ogni insieme di luci uguali nella stessa posizione. "count" = quante.',
  '"group" e\' facoltativo: front/back per i PAR davanti/dietro, mh per le teste, ledbar, haze, blinder; inventa un nome breve minuscolo (es. side, floor) solo se l\'utente chiede un gruppo che si comporta diversamente dagli altri.',
  '"stage": larghezza e profondita\' del palco in metri (se non detto: 12 x 8).',
  'Non inventare luci che l\'utente non ha chiesto. In "notes" scrivi in UNA frase breve cosa hai interpretato o cosa e\' ambiguo.'
].join('\n');

// Controllo fatto dal codice: i numeri scritti nel testo contro il piano. Il modello
// sbaglia (provato 2026-11-03: "sei par" -> 1) e tace su quello che scarta.
const NUM = { un: 1, uno: 1, una: 1, due: 2, tre: 3, quattro: 4, cinque: 5, sei: 6, sette: 7, otto: 8, nove: 9, dieci: 10, undici: 11, dodici: 12, sedici: 16, venti: 20, ventiquattro: 24 };
const TERMS = [['screen', /^scherm[oi]$/], ['projector', /^proiettor[ei]$/], ['par', /^(par|pars|wash|uplights?)$/], ['bar', /^(barr[ae]|bars?)$/], ['mh', /^(test[ae]|moving)$/],
  ['blinder', /^(blinders?|strob[oi]|stroboscopic[ah]e?|flash)$/], ['haze', /^(haze|hazer|fumo)$/], ['laser', /^lasers?$/], ['speaker', /^(cass[ae]|speakers?)$/], ['wall', /^(ledwall|wall)$/]];
const DEFAULT_ROW = { par: 'front', bar: 'back', mh: 'truss', blinder: 'front', haze: 'back', wall: 'back', laser: 'back', speaker: 'front', projector: 'audience', screen: 'back' };
const NATURAL_ROW = { wall: 'back', screen: 'back', projector: 'audience' };
function countsInText(text) {
  // la punteggiatura resta come separatore: in "palco 10 per 6. Otto PAR" il 6 non e' dei PAR
  const w = String(text).toLowerCase().replace(/[.,;:!?()]+/g, ' | ').replace(/[^a-z0-9àèéìòù| ]+/g, ' ').split(/\s+/).filter(Boolean), out = {};
  const isNum = t => /^\d+$/.test(t) || NUM[t] != null, stop = t => t == null || t === '|' || t === 'e' || t === 'per' || isNum(t);
  const typeOf = t => TERMS.find(([, re]) => re.test(t))?.[0];
  w.forEach((t, i) => { const n = /^\d+$/.test(t) ? +t : NUM[t]; if (!n || n > 96) return;
    // il nome subito dopo il numero, o dopo un aggettivo ("due grandi casse", "un led wall")
    const ty = typeOf(w[i + 1]) || (stop(w[i + 1]) ? null : typeOf(w[i + 2])); if (ty) out[ty] = (out[ty] || 0) + n; });
  w.forEach((t, i) => { if (t === 'con' && typeOf(w[i + 1]) && !out[typeOf(w[i + 1])]) out[typeOf(w[i + 1])] = 1; });
  return out;
}
// corregge il piano dove si puo' farlo con certezza; ritorna {plan, corrections}
function checkPlan(prompt, plan) {
  const want = countsInText(prompt), corrections = [], groups = Array.isArray(plan?.groups) ? plan.groups : [];
  for (const [type, n] of Object.entries(want)) {
    const mine = groups.filter(g => g.type === type), have = mine.reduce((a, g) => a + (+g.count || 0), 0);
    if (have === n) continue;
    if (!mine.length) { groups.push({ type, count: n, row: DEFAULT_ROW[type] }); corrections.push(`${type}: il modello non le aveva messe, aggiunte ${n} (controlla la posizione).`); }
    else if (mine.length === 1) { corrections.push(`${type}: il modello ne aveva messe ${have}, corrette a ${n} come nel testo.`); mine[0].count = n; }
    else if (n % mine.length === 0) { mine.forEach(g => { g.count = n / mine.length; }); corrections.push(`${type}: il modello ne aveva messe ${have}, ora ${n} divise in ${mine.length} posizioni.`); }
    else corrections.push(`${type}: nel testo ${n}, nel piano ${have}: controlla.`);
  }
  for (const g of groups) {
    const place = NATURAL_ROW[g.type], word = { wall: 'wall', screen: 'scherm', projector: 'proiettor' }[g.type];
    if (place && g.row !== place && !new RegExp(word + '[^.,;]{0,25}(davanti|bordo|lato|centro|fondo|dietro|americana|pubblico)').test(String(prompt).toLowerCase())) { corrections.push(`${g.type}: spostato da ${g.row} a ${place}, il testo non dice dove.`); g.row = place; }
  }
  for (const g of groups) if (Object.keys(want).length && !want[g.type]) corrections.push(`${g.type}: non è nel testo, le ha aggiunte il modello (${g.count}): controlla.`);
  return { plan: { ...plan, groups }, corrections };
}
// POST a Ollama /api/chat con output strutturato; callback(err, {plan, model, seconds, tokens})
function generatePlan(prompt, callback, model = MODEL, { models = [] } = {}) {
  const schema = JSON.parse(JSON.stringify(SCHEMA));
  if (models.length) schema.properties.groups.items.properties.model.enum = ['', ...models];
  const sys = models.length ? `${SYSTEM}\nModelli disponibili: ${models.join(', ')}.` : SYSTEM;
  chat(sys, schema, prompt, model, (err, out) => { if (err) return callback(err); const c = checkPlan(prompt, out.plan); callback(null, { ...out, plan: c.plan, corrections: c.corrections }); });
}
// Timeline base: il modello sceglie solo tra cose che esistono (enum dello schema);
// tempi e tracce li calcola la Plancia (expandTimelinePlan). lib = {scenes, heads, chases, effects, motions, laser}: [{id, name}]
function timelineSchema(lib) {
  const pick = list => ({ type: 'string', enum: ['', ...(list || []).map(x => x.id)] });
  return { type: 'object', required: ['sections'], properties: {
    bpm: { type: 'number' }, notes: { type: 'string' },
    sections: { type: 'array', items: { type: 'object', required: ['name', 'seconds'], properties: {
      name: { type: 'string' }, seconds: { type: 'number' }, scene: pick(lib.scenes), heads: pick(lib.heads), chase: pick(lib.chases),
      effects: { type: 'array', items: { type: 'string', enum: (lib.effects || []).map(x => x.id).concat(['']) } }, motion: pick(lib.motions), laser: pick(lib.laser) } } } } };
}
function generateTimeline(prompt, lib, callback, model = MODEL) {
  const list = (t, l) => `${t}: ${(l || []).map(x => `${x.id} (${x.name})`).join(', ') || 'nessuno'}`;
  const sys = ['Sei un assistente per il design luci. Dividi lo show descritto dall\'utente in SEZIONI in ordine, in JSON.',
    'Ogni sezione: "name" breve, "seconds" durata, e cosa succede. Usa SOLO gli id elencati qui, esattamente come scritti; stringa vuota se quella cosa non serve.',
    list('scene (colori e look)', lib.scenes), list('heads (posizione teste)', lib.heads), list('chase (scene in sequenza)', lib.chases), list('effects (effetti luci, anche piu\' di uno)', lib.effects), list('motion (movimento teste)', lib.motions), list('laser', lib.laser),
    'La somma dei "seconds" deve essere la durata chiesta. Variare da una sezione all\'altra.',
    'Se il testo chiede chase, effetti, strobo, movimento o laser DEVI metterli nelle sezioni giuste: "chase" => un id di chase; "effetti" o "strobo" => "effects" con gli id adatti; "teste che girano" o "movimento" => "motion". Se il testo dice "niente X" o non nomina il laser, lascia vuoto.',
    'Se una sezione ha "motion", lascia vuoto "heads". Scrivi in "bpm" il tempo se e\' nel testo. In "notes" una frase breve su cosa hai scelto.'].join('\n');
  chat(sys, timelineSchema(lib), prompt, model, (err, out) => { if (err) return callback(err); const c = checkTimeline(prompt, out.plan, lib); callback(null, { ...out, plan: c.plan, corrections: c.corrections }); });
}
// Stessa idea di checkPlan: quello che il testo dice e il modello ignora. Il modello
// (provato 2026-11-03) mette il laser non chiesto, perde bpm, strobo, chase ed effetti.
function checkTimeline(prompt, plan, lib = {}) {
  const text = String(prompt).toLowerCase(), corrections = [], sections = Array.isArray(plan?.sections) ? plan.sections : [];
  const asked = word => new RegExp(word).test(text), negated = word => new RegExp(`(niente|senza|no)\\s+(?:[a-zàèéìòù]+\\s+)?(?:${word})`).test(text);
  const isStrobe = id => /strob/i.test(id) || /strob/i.test((lib.effects || []).find(x => x.id === id)?.name || '');
  const clear = (label, used, wipe) => { if (sections.some(used)) { sections.forEach(wipe); corrections.push(label); } };
  const fields = [['laser', 'laser', s => s.laser, s => { s.laser = ''; }], ['movimento', 'moviment|girano|ruotano', s => s.motion, s => { s.motion = ''; }],
    ['chase', 'chase|sequenz', s => s.chase, s => { s.chase = ''; }], ['effetti', 'effett', s => (s.effects || []).some(Boolean), s => { s.effects = []; }]];
  for (const [name, word, used, wipe] of fields) {
    if (negated(word)) clear(`${name}: tolto, il testo dice di no.`, used, wipe);
    else if (asked(word)) { if (!sections.some(used)) corrections.push(`${name}: chiesto nel testo ma il modello non l'ha messo. Aggiungilo a mano o rigenera.`); }
    else if (name === 'laser') clear('laser: tolto, il testo non lo chiede.', used, wipe);
  }
  if (negated('strob')) clear('strobo: tolta, il testo dice di no.', s => (s.effects || []).some(isStrobe), s => { s.effects = (s.effects || []).filter(e => !isStrobe(e)); });
  else if (asked('strob') && !sections.some(s => (s.effects || []).some(isStrobe))) corrections.push("strobo: chiesta nel testo ma il modello non l'ha messa. Aggiungila a mano o rigenera.");
  const bpm = text.match(/(\d{2,3})\s*bpm/);
  if (bpm && +plan?.bpm !== +bpm[1]) { corrections.push(`bpm: ${bpm[1]} come nel testo.`); plan = { ...plan, bpm: +bpm[1] }; }
  return { plan: { ...plan, sections }, corrections };
}
// ---- Timeline da descrizione in due passi (2026-12-23) ----
// 1) scaletta: solo sezioni, durate, energia, umore e colori (schema piccolo: va anche coi modelli da 3B)
// 2) un reparto alla volta (luci, laser): per ogni sezione della scaletta sceglie tra cio' che esiste
//    sul palco vero. Le cue le calcola sempre la Plancia (expandTimelinePlan).
const OUTLINE_SCHEMA = { type: 'object', required: ['sections'], properties: {
  bpm: { type: 'number' }, notes: { type: 'string' },
  sections: { type: 'array', items: { type: 'object', required: ['name', 'seconds', 'energy'], properties: {
    name: { type: 'string' }, seconds: { type: 'number' }, energy: { type: 'integer' }, mood: { type: 'string' }, colors: { type: 'string' } } } } } };
function generateOutline(prompt, duration, callback, model) {
  const D = +duration > 0 ? +duration : 0;
  const sys = ['Sei un regista di show live. Dividi lo show descritto in SEZIONI in ordine (intro, strofa, break, drop, finale...), in JSON.',
    'Per ogni sezione: "name" breve (2-3 parole), "seconds" durata, "energy" da 0 (buio, calmo) a 100 (picco, tutto acceso), "mood" in 2-4 parole, "colors" i colori in 1-3 parole.',
    D ? `La somma dei "seconds" deve essere ${Math.round(D)}.` : 'Se il testo non dice la durata, fai circa 3 minuti.',
    'Le sezioni sono MOMENTI della musica (intro, strofa, break, drop, finale), non effetti: "strobo", "laser", "movimento" vanno nell\'umore della sezione dove il testo li mette, non sono sezioni.',
    'Segui l\'ordine e i momenti del testo; se il testo non li dice, costruisci un arco: si parte bassi, si sale, picco, si chiude. Da 3 a 12 sezioni.',
    'Scrivi in "bpm" il tempo se e\' nel testo (altrimenti 0). In "notes" una frase sull\'idea dello show.'].join('\n');
  chat(sys, OUTLINE_SCHEMA, prompt, model, (err, out) => { if (err) return callback(err); const c = checkOutline(prompt, out.plan, D); callback(null, { ...out, plan: c.plan, corrections: c.corrections }); });
}
// sezioni pulite, energia 0-100, durate portate alla durata chiesta (a mezzi secondi)
function checkOutline(prompt, plan, duration) {
  const corrections = [];
  let secs = (Array.isArray(plan?.sections) ? plan.sections : []).filter(s => s && +s.seconds > 0).slice(0, 16).map((s, i) => ({
    name: String(s.name || `Sezione ${i + 1}`).replace(/[>\n;]/g, ' ').trim().slice(0, 40), seconds: +s.seconds,
    energy: Math.max(0, Math.min(100, Math.round(+s.energy || 0))), mood: String(s.mood || '').slice(0, 60), colors: String(s.colors || '').slice(0, 60) }));
  // una "sezione" che e' solo il nome di un effetto (Strobo, Laser...) e' parte di quella prima: unita
  const fx = /^(strob\w*|laser|moviment\w*|effett\w*|teste|luci|fumo|chase)(\s+\d+)?$/i;
  let merged = 0;
  secs = secs.reduce((out, s) => { const prev = out[out.length - 1];
    if (prev && fx.test(s.name)) { prev.seconds += s.seconds; prev.energy = Math.max(prev.energy, s.energy); prev.mood = [prev.mood, s.name.toLowerCase()].filter(Boolean).join(', ').slice(0, 60); merged++; }
    else out.push(s); return out; }, []);
  if (merged) corrections.push(`sezioni: ${merged} che erano solo un effetto unite alla sezione prima.`);
  const sum = secs.reduce((a, s) => a + s.seconds, 0);
  if (secs.length && duration && Math.abs(sum - duration) > 1) {
    const k = duration / sum; let t = 0;
    secs = secs.map((s, i) => { const end = i === secs.length - 1 ? duration : Math.round((t + s.seconds * k) * 2) / 2, out = { ...s, seconds: Math.max(1, +(end - Math.round(t * 2) / 2).toFixed(1)) }; t += s.seconds * k; return out; });
    corrections.push(`durate: il modello ha previsto ${Math.round(sum)} s, adattate ai ${Math.round(duration)} s chiesti.`);
  }
  // l'energia dai nomi: i modelli piccoli danno 80 a un "break". Calme: intro, break, outro, "si spegne"; picchi: drop, climax
  let fixed = 0;
  secs.forEach((s, i) => {
    const n = `${s.name} ${s.mood}`.toLowerCase(), last = i === secs.length - 1;
    const cap = /\b(intro|break|breakdown|pausa|outro|calm|lent)/.test(n) || (last && /spegn|sfum|chiude|fade/.test(String(prompt).toLowerCase())) ? 35 : null;
    const floor = /\b(drop|climax|picco|esplo)/.test(n) ? 85 : null;
    if (cap != null && s.energy > cap) { s.energy = cap; fixed++; } else if (floor != null && s.energy < floor) { s.energy = floor; fixed++; }
  });
  if (fixed) corrections.push(`energia: corretta in ${fixed} sezion${fixed === 1 ? 'e' : 'i'} dal nome (intro/break/finale che si spegne calmi, drop al massimo).`);
  const bpm = String(prompt).toLowerCase().match(/(\d{2,3})\s*bpm/);
  return { plan: { bpm: bpm ? +bpm[1] : (+plan?.bpm > 40 && +plan?.bpm < 220 ? Math.round(+plan.bpm) : 0), notes: String(plan?.notes || '').slice(0, 300), sections: secs }, corrections };
}
const outlineText = sections => sections.map((s, i) => `${i + 1}. ${s.name} · ${Math.round(s.seconds)} s · energia ${s.energy}${s.mood ? ` · ${s.mood}` : ''}${s.colors ? ` · colori: ${s.colors}` : ''}`).join('\n');
const libText = (t, l) => `${t}: ${(l || []).map(x => `${x.id} (${x.name}${x.desc ? ': ' + x.desc : ''})`).join(', ') || 'nessuno'}`;
const pick = list => ({ type: 'string', enum: ['', ...(list || []).map(x => x.id)] });
const DEPTS = {
  lights: {
    fields: ['scene', 'heads', 'chase', 'effects', 'motion'],
    item: lib => ({ scene: pick(lib.scenes), heads: pick(lib.heads), chase: pick(lib.chases),
      effects: { type: 'array', items: { type: 'string', enum: (lib.effects || []).map(x => x.id).concat(['']) } }, motion: pick(lib.motions) }),
    system: lib => ['Sei il light designer. Per OGNI sezione della scaletta, nello stesso ordine, scegli le luci. Usa SOLO gli id elencati (sono sul palco vero), esattamente come scritti; stringa vuota se non serve.',
      libText('scene (colori e look)', lib.scenes), libText('heads (posizione delle teste mobili)', lib.heads), libText('chase (scene in sequenza)', lib.chases),
      libText('effects (effetti, anche piu\' di uno)', lib.effects), libText('motion (movimento delle teste)', lib.motions),
      'Regole: scegli la scena coi colori della sezione. Energia bassa (sotto 35): solo una scena, niente effetti, chase o strobo. Energia media: scena e magari movimento lento. Energia alta (sopra 70): chase o effetti, movimento, strobo solo nei picchi.',
      'Cambia qualcosa a ogni sezione. Se c\'e\' "motion", lascia vuoto "heads". Se il testo dice "niente X", non usare X.'].join('\n'),
  },
  laser: {
    fields: ['laser'],
    item: lib => ({ laser: pick(lib.laser) }),
    system: lib => ['Sei il laserista. Per OGNI sezione della scaletta, nello stesso ordine, scegli la scena laser. Usa SOLO gli id elencati, esattamente come scritti; stringa vuota = laser spento.',
      libText('laser', lib.laser),
      'Regole: il laser e\' un accento: spento nelle sezioni calme (energia sotto 50), acceso nei momenti forti, al massimo in meta\' delle sezioni. Se il testo dice "niente laser", tutto vuoto.'].join('\n'),
  },
  patchdeck: {
    fields: ['patch'],
    item: lib => ({ patch: pick(lib.patches) }),
    system: lib => ['Sei il VJ. Per OGNI sezione della scaletta, nello stesso ordine, scegli la patch video di PatchDeck adatta all\'umore e ai colori. Usa SOLO gli id elencati, esattamente come scritti; stringa vuota = resta quella prima.',
      libText('patch (visual)', lib.patches),
      'Regole: la prima sezione ha sempre una patch. Cambia patch quando cambia il momento (break, drop, finale); nei picchi i visual piu\' forti, nelle parti calme i piu\' morbidi. Non ripetere la stessa patch in due sezioni di fila.'].join('\n'),
  },
  video: {
    fields: ['video'],
    item: lib => ({ video: pick(lib.video) }),
    system: lib => ['Sei il VJ del motore video. Per OGNI sezione della scaletta, nello stesso ordine, scegli la sorgente video: una clip della cartella video o un look della Regia (id "look:..."). Usa SOLO gli id elencati, esattamente come scritti; stringa vuota = resta quella prima.',
      libText('video (clip e look, con energia e colori)', lib.video),
      'Regole: la prima sezione ha sempre una sorgente. Scegli cio\' che va con energia, umore e colori della sezione; cambia quando cambia il momento; nei picchi le clip piu\' forti o veloci, nelle parti calme le piu\' lente. Non la stessa in due sezioni di fila.'].join('\n'),
  },
  gaia: {
    fields: ['say'],
    item: () => ({ say: { type: 'string' } }),
    system: () => ['Sei Gaia, la presenza digitale che vive nello spazio dello show: curiosa, poetica, breve. Per OGNI sezione della scaletta, nello stesso ordine, scrivi in "say" cosa dici al pubblico in quel momento, in italiano, al massimo 12 parole; stringa vuota se stai zitta.',
      'Regole: parli in poche sezioni (all\'inizio per accogliere, prima del momento forte, alla fine per salutare), zitta nelle altre. Niente emoji, niente virgolette. Segui l\'umore della sezione.'].join('\n'),
  },
};
// scalette lunghe (sezioni prese dai brani, 29/12): a blocchi, un modello piccolo oltre le 12 sezioni perde il filo.
// rose[i] = id adatti alla sezione i: ogni blocco vede solo i suoi
const BLOCCO = 10;
function generateDept(dept, { prompt, outline, lib, rose }, callback, model) {
  const D = DEPTS[dept];
  if (!D) return callback(new Error(`Reparto sconosciuto: ${dept}`));
  const sections = Array.isArray(outline?.sections) ? outline.sections : [];
  if (!sections.length) return callback(new Error('Manca la scaletta: fai prima il passo 1.'));
  // una voce per sezione, ogni campo presente (i modelli piccoli altrimenti danno [] o tolgono campi)
  const n = Math.ceil(sections.length / (sections.length > 12 ? BLOCCO : 12)), passo = Math.ceil(sections.length / n), fatte = [], tot = { seconds: 0 };
  const blocco = k => {
    const sez = sections.slice(k * passo, (k + 1) * passo);
    const mie = n > 1 && rose ? new Set(rose.slice(k * passo, (k + 1) * passo).flat()) : null;
    const l = mie ? { ...lib, video: (lib.video || []).filter(x => mie.has(x.id) || !String(x.id).startsWith('look:')) } : lib || {};
    const schema = { type: 'object', required: ['sections'], properties: { sections: { type: 'array', minItems: sez.length, maxItems: sez.length, items: { type: 'object', required: D.fields, properties: D.item(l) } } } };
    const user = `Show: ${String(prompt || '').slice(0, 1200)}\n\nScaletta (${n > 1 ? `parte ${k + 1} di ${n}, ` : ''}${sez.length} sezioni):\n${outlineText(sez)}\n\nRispondi con ${sez.length} sezioni, nello stesso ordine.`;
    chat(D.system(l), schema, user, model, (err, out) => {
      if (err) return callback(err);
      const g = Array.isArray(out.plan?.sections) ? out.plan.sections : [];
      // un blocco corto non deve spostare quelli dopo
      if (k + 1 < n) while (g.length < sez.length) g.push({});
      fatte.push(...g.slice(0, sez.length)); tot.seconds += +out.seconds || 0;
      if (k + 1 < n) return blocco(k + 1);
      fine({ ...out, plan: { ...out.plan, sections: fatte }, seconds: Math.round(tot.seconds * 10) / 10 });
    }, { num_ctx: 8192 });
  };
  const fine = out => {
    const c = checkDept(dept, prompt, sections, out.plan, lib || {});
    callback(null, { ...out, plan: c.plan, corrections: c.corrections });
  };
  blocco(0);
}
// stesso numero di sezioni della scaletta, solo id che esistono, regole del testo (checkTimeline) e dell'energia
function checkDept(dept, prompt, outline, plan, lib) {
  const D = DEPTS[dept], got = Array.isArray(plan?.sections) ? plan.sections : [], corrections = [];
  if (got.length !== outline.length) corrections.push(`${dept === 'lights' ? 'luci' : dept}: il modello ha dato ${got.length} sezioni su ${outline.length}${got.length < outline.length ? ', le mancanti restano come la precedente' : ''}.`);
  const ok = (list, id) => (list || []).some(x => x.id === id) ? id : '';
  const lists = { scene: lib.scenes, heads: lib.heads, chase: lib.chases, motion: lib.motions, laser: lib.laser, patch: lib.patches, video: lib.video };
  let sections = outline.map((o, i) => {
    const g = got[i] || {}, r = { name: o.name, seconds: o.seconds, energy: o.energy };
    for (const f of D.fields) r[f] = f === 'say' ? String(g.say || '').replace(/["“”«»]/g, '').replace(/[\u{1F300}-\u{1FAFF}\u{2600}-\u{27BF}]/gu, '').replace(/\s+/g, ' ').trim().split(' ').slice(0, 16).join(' ').slice(0, 120) : f === 'effects' ? [...new Set((Array.isArray(g.effects) ? g.effects : []).map(e => ok(lib.effects, e)).filter(Boolean))] : ok(lists[f], g[f]);
    return r;
  });
  // chiesto nel testo ma dimenticato dal modello: va nei picchi (energia piu' alta), col primo elemento adatto
  const text = String(prompt).toLowerCase(), peaks = (() => { const mx = Math.max(...sections.map(s => s.energy)); return sections.filter(s => s.energy >= Math.max(70, mx - 10)); })();
  const negated = w => new RegExp(`(niente|senza|no)\\s+(?:[a-zàèéìòù]+\\s+)?(?:${w})`).test(text);
  const isStrobe = id => /strob/i.test(id) || /strob/i.test((lib.effects || []).find(x => x.id === id)?.name || '');
  const add = (label, word, has, put) => { if (!new RegExp(word).test(text) || negated(word) || sections.some(has) || !peaks.length) return false;
    peaks.forEach(put); corrections.push(`${label}: chiesto nel testo, messo nei picchi (${peaks.map(s => s.name).join(', ')}).`); return true; };
  if (dept === 'lights') {
    const strobe = (lib.effects || []).find(x => isStrobe(x.id)), mv = (lib.motions || []).slice(-1)[0], ch = (lib.chases || [])[0];
    if (mv) add('movimento', 'moviment|girano|ruotano', s => s.motion, s => { s.motion = mv.id; s.heads = ''; });
    if (strobe) add('strobo', 'strob', s => (s.effects || []).some(isStrobe), s => { s.effects = [...new Set([...(s.effects || []), strobe.id])]; });
    if (ch) add('chase', 'chase|sequenz', s => s.chase, s => { s.chase = ch.id; });
  } else if (dept === 'laser' && (lib.laser || []).length) add('laser', 'laser', s => s.laser, (s, i) => { s.laser = lib.laser[i % lib.laser.length].id; });
  const c = checkTimeline(prompt, { sections }, lib);
  sections = c.plan.sections;
  corrections.push(...c.corrections.filter(m => !/^bpm/.test(m) && !/chiest. nel testo ma il modello/.test(m) && (dept === 'laser' ? /^laser/.test(m) : dept === 'lights' ? !/^laser/.test(m) : false)));
  if (dept === 'lights') {
    let calm = 0;
    sections.forEach(s => { if (s.energy <= 35 && (s.chase || (s.effects || []).length)) { s.chase = ''; s.effects = []; calm++; }
      else if (s.energy < 70 && (s.effects || []).some(isStrobe)) { s.effects = s.effects.filter(e => !isStrobe(e)); calm++; } });
    // effetti: al massimo 2 (3 nei picchi), un muro di effetti non si legge
    let many = 0;
    sections.forEach(s => { const max = s.energy >= 85 ? 3 : 2; if ((s.effects || []).length > max) { s.effects = s.effects.slice(0, max); many++; } });
    if (many) corrections.push(`luci: effetti ridotti a 2-3 in ${many} sezion${many === 1 ? 'e' : 'i'}.`);
    if (calm) corrections.push(`luci: tolti chase, effetti o strobo da ${calm} sezion${calm === 1 ? 'e calma' : 'i calme'} (energia bassa).`);
    sections.forEach(s => { if (s.motion) s.heads = ''; });
  } else if (dept === 'video') {
    const vs = lib.video || [];
    if (vs.length && !sections[0].video) { sections[0].video = vs[0].id; corrections.push(`video: la prima sezione senza sorgente, messa "${vs[0].name || vs[0].id}".`); }
    sections.forEach((s, i) => { if (i && s.video && s.video === sections[i - 1].video) s.video = ''; });
    let st = 0;
    sections.forEach(s => { if (s.video === 'strobe' && s.energy < 70) { s.video = ''; st++; } });
    if (st) corrections.push(`video: tolto il generatore Strobo da ${st} sezion${st === 1 ? 'e calma' : 'i calme'}.`);
  } else if (dept === 'gaia') {
    // Gaia parla poco: al massimo meta' delle sezioni; restano la prima, l'ultima e le piu' forti
    const said = sections.map((s, i) => [i, s]).filter(([, s]) => s.say), sec = outline.reduce((a, o) => a + (+o.seconds || 0), 0),
      // con le sezioni prese dai brani sarebbero troppe: una battuta ogni 2 minuti circa
      max = outline.some(o => o.tipo) ? Math.max(2, Math.round(sec / 120)) : Math.max(1, Math.ceil(sections.length / 2));
    if (said.length > max) {
      const via = [said[0][0], said[said.length - 1][0], ...said.slice(1, -1).sort((a, b) => b[1].energy - a[1].energy).map(([i]) => i)], keep = new Set();
      // sulla musica: almeno 75 s tra una battuta e l'altra, se no parla in tre sezioni di fila
      const quando = i => outline.slice(0, i).reduce((a, o) => a + (+o.seconds || 0), 0), largo = i => !outline.some(o => o.tipo) || [...keep].every(k => Math.abs(quando(k) - quando(i)) >= 75);
      for (const i of via) if (keep.size < max && largo(i)) keep.add(i);
      said.forEach(([i, s]) => { if (!keep.has(i)) s.say = ''; });
      corrections.push(`gaia: parlava in ${said.length} sezioni su ${sections.length}, tenute ${keep.size}.`);
    }
  } else if (dept === 'patchdeck') {
    // senza patch all'inizio PatchDeck resta su quello che c'era: la prima in elenco; due uguali di fila = una
    const ps = lib.patches || [];
    if (ps.length && !sections[0].patch) { sections[0].patch = ps[0].id; corrections.push(`patchdeck: la prima sezione senza patch, messa "${ps[0].name || ps[0].id}".`); }
    sections.forEach((s, i) => { if (i && s.patch && s.patch === sections[i - 1].patch) s.patch = ''; });
  } else {
    let off = 0;
    sections.forEach(s => { if (s.energy < 50 && s.laser) { s.laser = ''; off++; } });
    if (off) corrections.push(`laser: spento in ${off} sezion${off === 1 ? 'e calma' : 'i calme'} (energia sotto 50).`);
  }
  return { plan: { sections: sections.map(s => { const o = {}; for (const f of D.fields) o[f] = s[f]; return o; }) }, corrections };
}
// modello: quello chiesto se c'e' in Ollama, altrimenti il migliore installato (testo, non visione)
const PREFER = [/qwen2\.5:14b/, /qwen2\.5:7b/, /qwen2\.5-coder:7b/, /llama3\.1:8b/, /qwen2\.5:3b/, /qwen/, /llama/];
let tagsCache = { at: 0, list: [] };
function listModels(callback) {
  if (Date.now() - tagsCache.at < 30000) return callback(null, tagsCache.list);
  const req = http.get(new URL('/api/tags', OLLAMA_URL), { timeout: 4000 }, res => {
    let data = ''; res.on('data', c => data += c);
    res.on('end', () => { try { const list = (JSON.parse(data).models || []).filter(m => !(m.details?.families || []).includes('clip') && !(m.capabilities || []).includes('vision') && !/embed/.test(m.name)).map(m => m.name); tagsCache = { at: Date.now(), list }; callback(null, list); } catch (e) { callback(e); } });
  });
  req.on('timeout', () => req.destroy(new Error('timeout')));
  req.on('error', e => callback(new Error(`Ollama non raggiungibile (${e.message})`)));
}
function resolveModel(want, callback) {
  listModels((err, list) => {
    if (err) return callback(err);
    if (want && list.includes(want)) return callback(null, want);
    if (!want && list.includes(MODEL)) return callback(null, MODEL);
    for (const re of PREFER) { const m = list.find(n => re.test(n)); if (m) return callback(null, m); }
    if (list.length) return callback(null, list[0]);
    callback(new Error('Ollama non ha modelli di testo installati (es. ollama pull qwen2.5:7b).'));
  });
}
function chat(system, format, prompt, model, callback, opts = {}) {
  if (!model || opts.resolved !== true) return resolveModel(model, (err, m) => err ? callback(err) : chat(system, format, prompt, m, callback, { ...opts, resolved: true }));
  const numCtx = opts.num_ctx || 4096;
  const body = JSON.stringify({
    model, stream: false, format, keep_alive: '10m',
    options: { temperature: 0.2, num_ctx: numCtx },
    messages: [{ role: 'system', content: system }, { role: 'user', content: String(prompt).slice(0, 2000) }]
  });
  const url = new URL('/api/chat', OLLAMA_URL), t0 = Date.now();
  const req = http.request(url, { method: 'POST', headers: { 'content-type': 'application/json', 'content-length': Buffer.byteLength(body) }, timeout: 240000 }, res => {
    let data = '';
    res.on('data', c => data += c);
    res.on('end', () => {
      try {
        const d = JSON.parse(data);
        if (res.statusCode !== 200) throw new Error(d.error || `Ollama HTTP ${res.statusCode}`);
        callback(null, { plan: JSON.parse(d.message.content), model, seconds: Math.round((Date.now() - t0) / 1000), tokens: d.eval_count });
      } catch (e) { callback(e); }
    });
  });
  req.on('timeout', () => req.destroy(new Error('Ollama non ha risposto entro 4 minuti')));
  req.on('error', e => callback(new Error(`Ollama non raggiungibile (${e.message}): e' acceso sul PC OPS?`)));
  req.end(body);
}

module.exports = { SCHEMA, SYSTEM, TYPES, ROWS, MODEL, generatePlan, generateTimeline, timelineSchema, checkPlan, checkTimeline, countsInText,
  generateOutline, checkOutline, generateDept, checkDept, listModels, resolveModel, DEPTS };
