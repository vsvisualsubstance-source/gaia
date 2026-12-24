'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const sa = require('../show-assistant');

test('pickModel: preferisce i modelli da strumenti, mai quelli per immagini', () => {
  assert.equal(sa.pickModel(['moondream:latest', 'qwen2.5:3b-instruct-q4_K_M']), 'qwen2.5:3b-instruct-q4_K_M');
  assert.equal(sa.pickModel(['qwen2.5:3b', 'llama3.1:8b', 'qwen2.5:7b']), 'qwen2.5:7b');
  assert.equal(sa.pickModel(['qwen2.5:3b', 'qwen3:8b']), 'qwen3:8b');
  assert.equal(sa.pickModel(['qwen2.5:3b', 'qwen3:8b'], 'qwen2.5:3b'), 'qwen2.5:3b', 'quello scelto vince');
  assert.equal(sa.pickModel(['qwen2.5:3b'], 'non-esiste'), 'qwen2.5:3b');
  assert.equal(sa.pickModel(['moondream:latest']), null);
});

test('cleanHistory: solo user/assistant con testo, ultimi 12, testi tagliati', () => {
  const many = Array.from({ length: 20 }, (_, i) => ({ role: i % 2 ? 'assistant' : 'user', content: 'm' + i }));
  const h = sa.cleanHistory([{ role: 'system', content: 'x' }, { role: 'tool', content: 'y' }, { role: 'user', content: '  ' }, ...many]);
  assert.equal(h.length, 12);
  assert.equal(h[11].content, 'm19');
  assert.equal(sa.cleanHistory([{ role: 'user', content: 'z'.repeat(5000) }])[0].content.length, 4000);
  assert.deepEqual(sa.cleanHistory(null), []);
});

test('ask: il modello chiede uno strumento, lo riceve e risponde', async () => {
  const calls = [];
  const mcp = {
    listTools: async () => [{ name: 'gaia_status', description: 'stato', inputSchema: { type: 'object', properties: {} } }],
    call: async (name, args) => { calls.push([name, args]); return { text: '{"in_scena": false, "progetto_aperto": "proj-x"}', isError: false }; },
  };
  const seen = [];
  let turn = 0;
  const chat = async (p, body) => {
    if (p === '/api/tags') return { models: [{ name: 'qwen2.5:7b' }] };
    seen.push(JSON.parse(JSON.stringify(body)));
    turn++;
    if (turn === 1) return { message: { role: 'assistant', content: '', tool_calls: [{ function: { name: 'gaia_status', arguments: '{}' } }] } };
    return { message: { role: 'assistant', content: '<think>ok</think>Nessuno show in corso, aperto proj-x.' } };
  };
  const r = await sa.ask(mcp, { messages: [{ role: 'user', content: 'come va?' }] }, chat);
  assert.equal(r.reply, 'Nessuno show in corso, aperto proj-x.');
  assert.equal(r.model, 'qwen2.5:7b');
  assert.deepEqual(r.steps, [{ tool: 'gaia_status', args: {}, error: false }]);
  assert.deepEqual(calls, [['gaia_status', {}]]);
  assert.equal(seen[0].tools[0].function.name, 'gaia_status');
  assert.equal(seen[0].messages[0].role, 'system');
  const last = seen[1].messages;
  assert.equal(last[last.length - 1].role, 'tool');
  assert.equal(last[last.length - 1].tool_name, 'gaia_status');
});

test('ask: errori chiari (niente domanda, modello senza strumenti, troppi giri)', async () => {
  const mcp = { listTools: async () => [], call: async () => ({ text: 'ok', isError: false }) };
  await assert.rejects(sa.ask(mcp, { messages: [] }, async () => ({})), /Manca la domanda/);
  const noTools = async () => { throw new Error('registry.ollama.ai/library/gemma:2b does not support tools'); };
  await assert.rejects(sa.ask(mcp, { messages: [{ role: 'user', content: 'x' }], model: 'gemma:2b' }, noTools), /non sa usare gli strumenti/);
  const loop = async () => ({ message: { content: '', tool_calls: [{ function: { name: 'gaia_docs', arguments: { action: 'list' } } }] } });
  const r = await sa.ask(mcp, { messages: [{ role: 'user', content: 'x' }], model: 'm' }, loop);
  assert.match(r.reply, /troppi passaggi/);
  assert.equal(r.steps.length, 8);
});

/* ---------- Claude Code (abbonamento) ---------- */
const os = require('node:os');
const fsx = require('node:fs');
const pathx = require('node:path');
function agentConfig(on) {
  const f = pathx.join(os.tmpdir(), `gaia-agent-${process.pid}-${on}.json`);
  fsx.writeFileSync(f, JSON.stringify({ liveshow: { on } }));
  process.env.GAIA_AGENT_CONFIG = f;
}
const stream = [
  { type: 'system', subtype: 'init', model: 'claude-opus-5-5' },
  { type: 'assistant', message: { content: [{ type: 'tool_use', id: 't1', name: 'mcp__gaia__gaia_status', input: {} }, { type: 'tool_use', id: 't2', name: 'mcp__gaia__gaia_regia', input: { action: 'summary' } }] } },
  { type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: 't1' }, { type: 'tool_result', tool_use_id: 't2', is_error: true }] } },
  { type: 'result', subtype: 'success', result: ' Tutto spento. ' },
].map(e => JSON.stringify(e)).join('\n');

test('transcript: una domanda sola resta com\'e\', con la storia diventa un testo', () => {
  assert.equal(sa.transcript([{ role: 'user', content: 'ciao' }]), 'ciao');
  const t = sa.transcript([{ role: 'user', content: 'a' }, { role: 'assistant', content: 'b' }, { role: 'user', content: 'c' }]);
  assert.match(t, /UTENTE: a\n\nASSISTENTE: b/);
  assert.match(t, /Nuova domanda dell'utente:\nc$/);
});

test('claudeArgs: solo gaia-mcp, nessuno strumento di Claude Code, niente sessioni', () => {
  const a = sa.claudeArgs('');
  assert.equal(a[a.indexOf('--tools') + 1], '');
  assert.equal(a[a.indexOf('--allowedTools') + 1], 'mcp__gaia');
  assert.equal(a[a.indexOf('--permission-prompts') + 1], 'none');
  assert.ok(a.includes('--strict-mcp-config') && a.includes('--no-session-persistence'));
  assert.ok(!a.includes('--bare'), '--bare non legge il login dell\'abbonamento');
  assert.ok(!a.includes('--model'));
  assert.deepEqual(sa.claudeArgs('sonnet').slice(-2), ['--model', 'sonnet']);
  assert.match(a[a.indexOf('--mcp-config') + 1], /gaia-mcp/);
});

test('parseClaudeStream: risposta, passaggi con errori, modello', () => {
  const r = sa.parseClaudeStream(stream + '\nrumore non json');
  assert.equal(r.reply, 'Tutto spento.');
  assert.equal(r.model, 'claude-opus-5-5');
  assert.deepEqual(r.steps, [{ tool: 'gaia_status', args: {}, error: false }, { tool: 'gaia_regia', args: { action: 'summary' }, error: true }]);
  assert.equal(sa.parseClaudeStream(JSON.stringify({ type: 'result', subtype: 'error_max_turns', is_error: true })).error, 'error_max_turns');
});

test('ask: claude risponde, ma mai in scena; auto ripiega su Claude se Ollama non c\'e\'', async () => {
  agentConfig(false);
  const q = { messages: [{ role: 'user', content: 'stato?' }] };
  const run = async (args, prompt) => { assert.equal(prompt, 'stato?'); return stream; };
  const r = await sa.ask(null, { ...q, provider: 'claude' }, undefined, run);
  assert.equal(r.provider, 'claude');
  assert.equal(r.model, 'Claude · claude-opus-5-5');
  assert.equal(r.reply, 'Tutto spento.');

  await assert.rejects(sa.ask(null, { ...q, provider: 'claude', inScena: true }, undefined, run), /In scena/);
  agentConfig(true); // modalita' show dell'agente accesa
  await assert.rejects(sa.ask(null, { ...q, provider: 'claude' }, undefined, run), /In scena/);

  const down = async () => { throw new Error('Ollama non raggiungibile (connect ECONNREFUSED)'); };
  const mcp = { listTools: async () => [], call: async () => ({ text: '', isError: false }) };
  await assert.rejects(sa.ask(mcp, { ...q, provider: 'auto' }, down, run), /ECONNREFUSED/, 'in scena auto non va nel cloud');
  agentConfig(false);
  const fb = await sa.ask(mcp, { ...q, provider: 'auto' }, down, run);
  assert.equal(fb.provider, 'claude');
  assert.match(fb.fallback, /ECONNREFUSED/);
  delete process.env.GAIA_AGENT_CONFIG;
});

test('systemWith: il controllo della timeline va nel prompt, con le regole per citarlo', () => {
  assert.equal(sa.systemWith(''), sa.SYSTEM);
  assert.equal(sa.systemWith(undefined), sa.SYSTEM);
  const s = sa.systemWith('CONTROLLO DELLA TIMELINE: 1 problemi.\n[1] errore · LUCI · 1:10 · oltre la fine · correzione: Togli la cue');
  assert.ok(s.startsWith(sa.SYSTEM));
  assert.match(s, /\[1\] errore · LUCI/);
  assert.match(s, /parentesi quadre/);
  assert.match(s, /Non dire mai che l'hai corretto tu/);
  assert.ok(sa.systemWith('x'.repeat(20000)).length < sa.SYSTEM.length + 9000);
  assert.match(sa.claudeArgs('', 'CONTROLLO X').join(' '), /CONTROLLO X/);
});
