'use strict';
// Assistente dello show (14/12/2026, docs/gaia-mcp.md): un agente che risponde sulla piattaforma
// show guardando lo stato vero con gli strumenti di gaia-mcp (stato, progetti, Regia, motori, docs).
// Due modelli, stessi strumenti:
// - ollama: in locale. Il bridge fa da agente: passa a Ollama l'elenco degli strumenti, esegue quelli
//   che il modello chiede via gaia-mcp (stdio, JSON-RPC) e gli rimanda i risultati.
// - claude: Claude Code in background (`claude -p`) con l'abbonamento di chi e' collegato a Claude Code
//   su questo PC, niente chiave API. Solo gli strumenti di gaia-mcp: nessuno strumento di Claude Code
//   (file, comandi), il resto si rifiuta da solo. Mai quando si e' in scena (show caricato o modalita'
//   show): li' solo locale.
// - auto: Ollama, e se non risponde (spento, nessun modello adatto) Claude.
// Sola lettura come gaia-mcp: nessuno strumento cambia lo show.

const http = require('http');
const path = require('path');
const fs = require('fs');
const { spawn } = require('child_process');

const OLLAMA_URL = process.env.SHOW_AI_OLLAMA || process.env.STAGE_AI_OLLAMA || 'http://127.0.0.1:11434';
const MCP_EXE = process.env.GAIA_MCP_EXE || path.join(__dirname, '..', 'target', 'release', 'gaia-mcp.exe');
const MAX_STEPS = 8;          // giri modello -> strumenti al massimo per una domanda
const TOOL_TEXT_MAX = 6000;   // risultato di uno strumento passato al modello (contesto piccolo)
const HISTORY_MAX = 12;       // messaggi della conversazione che si rimandano
const CLAUDE_TIMEOUT_MS = 180000;

// Claude Code: CLAUDE_EXE, o l'installazione standard nella cartella dell'utente
function claudeExe() {
  if (process.env.CLAUDE_EXE) return process.env.CLAUDE_EXE;
  const home = process.env.USERPROFILE || process.env.HOME || '';
  const cands = [path.join(home, '.local', 'bin', 'claude.exe'), path.join(home, '.local', 'bin', 'claude')];
  return cands.find(f => { try { return fs.statSync(f).isFile(); } catch { return false; } }) || null;
}

// modalita' show dell'agente di questa macchina (ops/agent/agent_config.json)
function liveshowOn() {
  const f = process.env.GAIA_AGENT_CONFIG || path.join(__dirname, '..', 'ops', 'agent', 'agent_config.json');
  try { return JSON.parse(fs.readFileSync(f, 'utf8')).liveshow?.on === true; } catch { return false; }
}

const SYSTEM = [
  'Sei l\'assistente dello show di Gaia, la piattaforma di Visual Substance: Plancia (prepara lo show), Regia (video), Show (esegue), motori audio e video, DMX Master per le luci.',
  'La risposta va in una chat piccola: testo semplice, frasi corte, al massimo elenchi con il trattino. Niente tabelle, niente titoli, niente blocchi di codice.',
  'Rispondi in italiano, breve e concreto. Prima di rispondere guarda lo stato vero con gli strumenti: non inventare nomi, numeri o stati.',
  'Parti da gaia_status per lo stato generale; gaia_project per i progetti (list, summary, timelines); gaia_regia per il montaggio video; gaia_engine per i dettagli dei motori; gaia_docs per come funziona il sistema.',
  'Nomi delle tracce: videoTimeline = VIDEO (PatchDeck in TD); engineVideoTimeline = VIDEO MOTORE, traccia vecchia in sola lettura, NON e\' la Regia; il montaggio video vero e\' quello della Regia (gaia_regia, corsie REGIA); audioTimeline = AUDIO; headTimeline = teste mobili; laserTimeline = LASER; chaseTimeline = CHASE; fxTimeline = FX luci.',
  'Sei in sola lettura: non puoi cambiare niente. Se ti chiedono una modifica, spiega dove si fa (Plancia, Regia, Show, Console) e come.',
  'Se in_scena e\' vero c\'e\' uno show in corso: rispondi e basta, senza proporre modifiche.',
  'Se uno strumento risponde con un errore o non hai il dato, dillo chiaramente: non inventare mai id, nomi o numeri. Gli id dei progetti sono come proj-jd4jqcm.',
].join('\n');

// 24/12: il controllo della timeline fatto dal codice nella Plancia (auditTimeline), mandato con la
// domanda. Le correzioni le applica chi chiede, coi pulsanti sotto la risposta: il modello le cita col numero.
const CONTEXT_MAX = 8000;
function systemWith(context) {
  const c = typeof context === 'string' ? context.trim().slice(0, CONTEXT_MAX) : '';
  if (!c) return SYSTEM;
  return SYSTEM + '\n\n' + [
    'Qui sotto c\'e\' il controllo della timeline dello show appena fatto dal codice della Plancia: e\' affidabile, usalo per domande su errori, problemi, cosa correggere.',
    'Non ricopiare le righe del controllo. Per ogni problema importante scrivi una riga col trattino: il numero tra parentesi quadre, per esempio [2], poi con parole tue cosa succede nello show e cosa fare. Prima gli errori, poi il resto in breve.',
    'Dove c\'e\' "correzione:" la Plancia mostra un pulsante sotto la tua risposta: di\' che si puo\' correggere col pulsante. Non dire mai che l\'hai corretto tu. Dove non c\'e\', spiega dove si corregge a mano.',
    '', c].join('\n');
}

/* ---------- client MCP verso gaia-mcp (stdio, una riga per messaggio) ---------- */
class Mcp {
  constructor(exe = MCP_EXE) { this.exe = exe; this.proc = null; this.next = 1; this.pending = new Map(); this.buf = ''; this.tools = null; this.ready = null; }

  start() {
    if (this.ready) return this.ready;
    if (!fs.existsSync(this.exe)) return Promise.reject(new Error(`gaia-mcp non trovato (${this.exe}): cargo build --release -p gaia-mcp`));
    const p = spawn(this.exe, [], { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
    this.proc = p;
    p.stdout.setEncoding('utf8');
    p.stdout.on('data', d => {
      this.buf += d;
      let i;
      while ((i = this.buf.indexOf('\n')) >= 0) {
        const line = this.buf.slice(0, i).trim(); this.buf = this.buf.slice(i + 1);
        if (!line) continue;
        let m; try { m = JSON.parse(line); } catch { continue; }
        const w = this.pending.get(m.id);
        if (!w) continue;
        this.pending.delete(m.id); clearTimeout(w.timer);
        m.error ? w.reject(new Error(m.error.message || 'errore MCP')) : w.resolve(m.result);
      }
    });
    p.stderr.on('data', () => { /* panico o log: la risposta arriva comunque come errore */ });
    const dead = err => {
      for (const w of this.pending.values()) { clearTimeout(w.timer); w.reject(err); }
      this.pending.clear(); this.proc = null; this.ready = null; this.tools = null; this.buf = '';
    };
    p.on('error', e => dead(new Error('gaia-mcp: ' + e.message)));
    p.on('exit', code => dead(new Error(`gaia-mcp uscito (${code})`)));
    this.ready = this.request('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'plancia', version: '1' } })
      .then(r => { this.notify('notifications/initialized'); return r; })
      .catch(e => { this.stop(); throw e; });
    return this.ready;
  }

  request(method, params, timeoutMs = 20000) {
    if (!this.proc) return Promise.reject(new Error('gaia-mcp non avviato'));
    const id = this.next++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => { this.pending.delete(id); reject(new Error(`gaia-mcp: ${method} senza risposta`)); }, timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      this.proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
    });
  }

  notify(method, params) { if (this.proc) this.proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', method, ...(params ? { params } : {}) }) + '\n'); }

  async listTools() {
    await this.start();
    if (!this.tools) this.tools = (await this.request('tools/list', {})).tools || [];
    return this.tools;
  }

  /** -> { text, isError } */
  async call(name, args) {
    await this.start();
    const r = await this.request('tools/call', { name, arguments: args || {} }, 30000);
    const text = (r.content || []).filter(c => c.type === 'text').map(c => c.text).join('\n');
    return { text, isError: !!r.isError };
  }

  stop() { if (this.proc) { try { this.proc.kill(); } catch { /* gia' uscito */ } } this.proc = null; this.ready = null; this.tools = null; }
}

/* ---------- Ollama ---------- */
function ollama(pathname, body, timeoutMs = 240000) {
  return new Promise((resolve, reject) => {
    const data = body ? JSON.stringify(body) : null;
    const url = new URL(pathname, OLLAMA_URL);
    const req = http.request(url, {
      method: data ? 'POST' : 'GET', timeout: timeoutMs,
      headers: data ? { 'content-type': 'application/json', 'content-length': Buffer.byteLength(data) } : {},
    }, res => {
      let out = '';
      res.on('data', c => out += c);
      res.on('end', () => {
        let j; try { j = JSON.parse(out); } catch { return reject(new Error(`Ollama: risposta non valida (HTTP ${res.statusCode})`)); }
        if (res.statusCode !== 200) return reject(new Error(j.error || `Ollama HTTP ${res.statusCode}`));
        resolve(j);
      });
    });
    req.on('timeout', () => req.destroy(new Error('Ollama non ha risposto in tempo')));
    req.on('error', e => reject(new Error(`Ollama non raggiungibile (${e.message}): e' acceso? (servizio "ollama" dell'agente)`)));
    req.end(data || undefined);
  });
}

// modelli adatti agli strumenti, in ordine di preferenza; quelli per le immagini no
const VISION = /moondream|llava|bakllava|minicpm-v|-vl\b|vision/i;
const PREFER = [/^qwen3/i, /^qwen2\.5:(7|14|32)b/i, /^qwen2\.5-coder:(7|14|32)b/i, /^llama3\.[123]/i, /^mistral/i, /^qwen2\.5/i];

function pickModel(names, wanted) {
  if (wanted && names.includes(wanted)) return wanted;
  const ok = names.filter(n => !VISION.test(n));
  for (const re of PREFER) { const m = ok.find(n => re.test(n)); if (m) return m; }
  return ok[0] || null;
}

async function info() {
  const out = { provider: 'ollama', ollama: OLLAMA_URL, models: [], model: null, mcp: fs.existsSync(MCP_EXE), claude: !!claudeExe(), inScena: liveshowOn() };
  try {
    const t = await ollama('/api/tags', null, 4000);
    out.models = (t.models || []).map(m => m.name).filter(n => !VISION.test(n));
    out.model = pickModel(out.models);
  } catch (e) { out.error = e.message; }
  return out;
}

/* ---------- l'agente ---------- */
const toOllamaTools = tools => tools.map(t => ({ type: 'function', function: { name: t.name, description: t.description, parameters: t.inputSchema || { type: 'object', properties: {} } } }));

function cleanHistory(messages) {
  return (Array.isArray(messages) ? messages : [])
    .filter(m => m && (m.role === 'user' || m.role === 'assistant') && typeof m.content === 'string' && m.content.trim())
    .slice(-HISTORY_MAX)
    .map(m => ({ role: m.role, content: m.content.slice(0, 4000) }));
}

/**
 * Una domanda: messages = conversazione [{role:'user'|'assistant', content}], l'ultima e' la domanda.
 * -> { reply, steps:[{tool, args, error}], model, seconds }
 */
async function askOllama(mcp, { messages, model, context }, chat = ollama) {
  const hist = cleanHistory(messages);
  if (!hist.length || hist[hist.length - 1].role !== 'user') throw new Error('Manca la domanda.');
  const tools = toOllamaTools(await mcp.listTools());
  if (!model) {
    const names = ((await chat('/api/tags', null, 4000)).models || []).map(m => m.name);
    model = pickModel(names);
    if (!model) throw new Error('Nessun modello in Ollama: ollama pull qwen2.5:7b');
  }
  const msgs = [{ role: 'system', content: systemWith(context) }, ...hist];
  const steps = [], t0 = Date.now();
  for (let i = 0; i < MAX_STEPS; i++) {
    let d;
    try {
      d = await chat('/api/chat', { model, messages: msgs, tools, stream: false, keep_alive: '10m', options: { temperature: 0.2, num_ctx: 8192 } });
    } catch (e) {
      if (/does not support tools/i.test(e.message)) throw new Error(`Il modello ${model} non sa usare gli strumenti: scegline un altro (es. qwen2.5:7b, qwen3:8b).`);
      throw e;
    }
    const m = d.message || {};
    const calls = Array.isArray(m.tool_calls) ? m.tool_calls : [];
    msgs.push({ role: 'assistant', content: m.content || '', ...(calls.length ? { tool_calls: calls } : {}) });
    if (!calls.length) {
      const reply = String(m.content || '').replace(/<think>[\s\S]*?<\/think>/g, '').trim();
      return { reply: reply || '(nessuna risposta)', steps, model, provider: 'ollama', seconds: Math.round((Date.now() - t0) / 1000) };
    }
    for (const c of calls) {
      const name = c.function?.name || '';
      let args = c.function?.arguments ?? {};
      if (typeof args === 'string') { try { args = JSON.parse(args); } catch { args = {}; } }
      let r;
      try { r = await mcp.call(name, args); } catch (e) { r = { text: 'errore: ' + e.message, isError: true }; }
      let text = r.text;
      if (text.length > TOOL_TEXT_MAX) text = text.slice(0, TOOL_TEXT_MAX) + `\n[tagliato: ${r.text.length} caratteri; chiedi una parte con path]`;
      steps.push({ tool: name, args, error: r.isError });
      msgs.push({ role: 'tool', content: text, tool_name: name });
    }
  }
  return { reply: 'Mi sono fermato: troppi passaggi con gli strumenti. Prova a chiedere qualcosa di più preciso.', steps, model, provider: 'ollama', seconds: Math.round((Date.now() - t0) / 1000) };
}

/* ---------- Claude Code in background (abbonamento) ---------- */
// la conversazione diventa un testo solo: ogni domanda e' una chiamata a se', senza sessioni salvate
function transcript(hist) {
  const q = hist[hist.length - 1].content;
  if (hist.length === 1) return q;
  const prev = hist.slice(0, -1).map(m => (m.role === 'user' ? 'UTENTE: ' : 'ASSISTENTE: ') + m.content).join('\n\n');
  return `Conversazione finora:\n\n${prev}\n\nNuova domanda dell'utente:\n${q}`;
}

function claudeArgs(model, context) {
  const mcp = { mcpServers: { gaia: { type: 'stdio', command: MCP_EXE, args: [] } } };
  const a = ['-p', '--output-format', 'stream-json', '--verbose',
    '--tools', '',                       // nessuno strumento di Claude Code (file, comandi, web)
    '--strict-mcp-config', '--mcp-config', JSON.stringify(mcp),
    '--allowedTools', 'mcp__gaia',       // solo gli strumenti di gaia-mcp
    '--permission-prompts', 'none',      // tutto il resto si rifiuta da solo
    '--no-session-persistence',
    '--system-prompt', systemWith(context)];
  if (model) a.push('--model', model);
  return a;
}

/** righe stream-json di `claude -p` -> { reply, steps, error, model } */
function parseClaudeStream(text) {
  const steps = [], byId = new Map();
  let reply = '', error = null, model = null;
  for (const line of String(text).split('\n')) {
    let e; try { e = JSON.parse(line); } catch { continue; }
    if (e.type === 'system' && e.subtype === 'init') model = e.model || model;
    const content = e.message && Array.isArray(e.message.content) ? e.message.content : [];
    if (e.type === 'assistant') {
      for (const c of content) if (c.type === 'tool_use') {
        const st = { tool: String(c.name || '').replace(/^mcp__gaia__/, ''), args: c.input || {}, error: false };
        byId.set(c.id, st); steps.push(st);
      }
    } else if (e.type === 'user') {
      for (const c of content) if (c.type === 'tool_result' && c.is_error && byId.has(c.tool_use_id)) byId.get(c.tool_use_id).error = true;
    } else if (e.type === 'result') {
      if (e.is_error || (e.subtype && e.subtype !== 'success')) error = String(e.result || e.subtype || 'errore di Claude Code');
      else reply = String(e.result || '').trim();
    }
  }
  return { reply, steps, error, model };
}

function askClaude({ messages, model, context }, run = runClaude) {
  const hist = cleanHistory(messages);
  if (!hist.length || hist[hist.length - 1].role !== 'user') return Promise.reject(new Error('Manca la domanda.'));
  const t0 = Date.now();
  return run(claudeArgs(model, context), transcript(hist)).then(out => {
    const r = parseClaudeStream(out);
    if (r.error) throw new Error('Claude: ' + r.error);
    if (!r.reply) throw new Error('Claude non ha risposto (è collegato a Claude Code su questo PC?)');
    return { reply: r.reply, steps: r.steps, model: r.model ? 'Claude · ' + r.model : 'Claude', provider: 'claude', seconds: Math.round((Date.now() - t0) / 1000) };
  });
}

// lancia claude -p: la domanda su stdin, l'uscita stream-json su stdout
function runClaude(args, prompt) {
  const exe = claudeExe();
  if (!exe) return Promise.reject(new Error('Claude Code non trovato su questo PC (CLAUDE_EXE)'));
  if (!fs.existsSync(MCP_EXE)) return Promise.reject(new Error(`gaia-mcp non trovato (${MCP_EXE})`));
  const env = { ...process.env };
  delete env.ANTHROPIC_API_KEY; delete env.ANTHROPIC_AUTH_TOKEN; // sempre l'abbonamento, mai a consumo
  // niente variabili di una sessione di Claude Code (se il bridge parte da dentro una): il figlio e' una
  // sessione a se'. Restano la cartella di configurazione (login) e il percorso di Git Bash.
  for (const k of Object.keys(env)) if (/^(CLAUDECODE|CLAUDE_CODE_|CLAUDE_AGENT_SDK|CLAUDE_PID|CLAUDE_EFFORT)/.test(k) && !/^CLAUDE_CODE_GIT_BASH_PATH$/.test(k)) delete env[k];
  const cwd = path.join(require('os').tmpdir(), 'gaia-assistente'); // niente CLAUDE.md di progetto
  fs.mkdirSync(cwd, { recursive: true });
  return new Promise((resolve, reject) => {
    const p = spawn(exe, args, { cwd, env, windowsHide: true, stdio: ['pipe', 'pipe', 'pipe'] });
    let out = '', err = '';
    const timer = setTimeout(() => { p.kill(); reject(new Error('Claude non ha risposto in 3 minuti')); }, CLAUDE_TIMEOUT_MS);
    p.stdout.setEncoding('utf8'); p.stdout.on('data', d => { out += d; });
    p.stderr.setEncoding('utf8'); p.stderr.on('data', d => { err += d; });
    p.on('error', e => { clearTimeout(timer); reject(new Error('Claude Code: ' + e.message)); });
    p.on('close', code => {
      clearTimeout(timer);
      if (out.includes('"type":"result"')) return resolve(out);
      const msg = (err || out).trim().split('\n').slice(-3).join(' ').slice(0, 300);
      reject(new Error(`Claude Code uscito (${code})${msg ? ': ' + msg : ''}`));
    });
    p.stdin.end(prompt);
  });
}

/* ---------- scelta del modello ---------- */
/**
 * provider: 'ollama' (default) | 'claude' | 'auto'. inScena: show caricato o modalita' show (allora
 * niente cloud). -> { reply, steps, model, provider, seconds, fallback? }
 */
async function ask(mcp, { messages, model, provider = 'ollama', inScena = false, context = '' }, chat = ollama, run = runClaude) {
  const scena = inScena || liveshowOn();
  if (provider === 'claude') {
    if (scena) throw new Error('In scena (show caricato o modalità show) il cloud è spento: usa Ollama.');
    return askClaude({ messages, model, context }, run);
  }
  if (provider === 'auto') {
    try { return await askOllama(mcp, { messages, model: '', context }, chat); } catch (e) {
      if (scena || /Manca la domanda/.test(e.message)) throw e;
      const r = await askClaude({ messages, context }, run);
      return { ...r, fallback: 'Ollama: ' + e.message };
    }
  }
  return askOllama(mcp, { messages, model, context }, chat);
}

module.exports = { Mcp, ask, askOllama, askClaude, info, pickModel, cleanHistory, toOllamaTools, transcript, claudeArgs, parseClaudeStream, claudeExe, SYSTEM, MCP_EXE, systemWith };
