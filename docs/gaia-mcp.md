# gaia-mcp — server MCP di Gaia

Un agente (Claude Code, Codex, un modello locale in un harness MCP) legge lo stato della piattaforma
show. Voce 3 di `docs/da-fare-show.md`. Codice: `gaia-mcp/` (Rust, nel workspace).
Exe: `target\release\gaia-mcp.exe`.

## Fase 1 (14/12/2026): sola lettura

Nessun tool cambia lo show. Il server:
- legge i file del bridge (`plancia/data`: `state.json`, `projects/`, `regia/`);
- fa solo GET al bridge (`/api/show/run`);
- ascolta i motori sul loro WebSocket senza mandare niente;
- si iscrive a `gaia/device/+/status` per 2,5 s.

| Tool | Cosa |
|---|---|
| `gaia_status` | bridge e show caricato, progetto aperto, motori audio e video (orologio, timeline della Regia), servizi degli agenti, modalità show; `in_scena` = show caricato o modalità show accesa |
| `gaia_project` | `list` · `summary` · `get path=/…` (JSON pointer) · `timelines` (cue di ogni traccia + montaggio della Regia). Senza `id`: il progetto aperto, letto dal layout corrente; gli altri dal file salvato |
| `gaia_regia` | `summary` (canali, clip in ordine di tempo, audio, scene) · `get path=/…` |
| `gaia_engine` | stato grezzo di `audio` o `video`, con `path` per restringere |
| `gaia_docs` | `list` · `read name=… from=…` (la cartella `docs`) |

- Le risposte oltre 40.000 caratteri si troncano, con l'indicazione di come restringere.
- Un errore interno di un tool torna come errore, senza far cadere il server.

## Collegarlo

- **Claude Code in questo repo:** `.mcp.json` alla radice. Al primo avvio Claude Code chiede di approvare
  il server "gaia".
- **Altri harness:** comando `C:\gaia\target\release\gaia-mcp.exe`, trasporto stdio.

Variabili d'ambiente:

| Variabile | Default | Note |
|---|---|---|
| `GAIA_ROOT` | cartella sopra l'exe con `plancia/data` | radice del repo |
| `GAIA_BRIDGE` | `127.0.0.1:8080` | |
| `GAIA_AUDIO_WS` | `ws://127.0.0.1:8790` | |
| `GAIA_VIDEO_WS` | `ws://127.0.0.1:8791` | per le prove: `ws://127.0.0.1:8799` |
| `GAIA_MQTT` | `127.0.0.1:11883` | |

## L'assistente dello show nella Plancia (14/12/2026)

Il widget **Gaia** ha un interruttore **Gaia | Show** sopra il campo di testo:

| | Gaia | Show |
|---|---|---|
| Chi risponde | Node-RED → Ollama, come prima | l'assistente dello show |
| Strada | MQTT `gaia/voice/command/<stanza>` | il bridge fa da agente: Ollama `/api/chat` con gli strumenti di gaia-mcp |
| Per cosa | casa, mood, voce nelle stanze | progetti, cue, montaggio della Regia, motori, servizi |

- Codice: `plancia/show-assistant.js` (client MCP verso `gaia-mcp.exe`, avviato alla prima domanda, e il giro
  modello ↔ strumenti, massimo 8 passaggi) e `plancia/src/74-show-assistant.js` (il widget).
- Rotte del bridge: `GET /api/assistant/info` (modelli di Ollama, quello di default),
  `POST /api/assistant/chat {messages, model}` → `{reply, steps, model, seconds}`.
- Il modello Ollama si sceglie nel menu accanto all'interruttore; con "Ollama · auto" va il primo adatto, in quest'ordine:
  qwen3, qwen2.5 7B+, llama3.x, mistral, qwen2.5. I modelli per le immagini sono esclusi.
- Scelta e modello stanno nel `localStorage` del dispositivo, non nel layout condiviso.
- Serve Ollama acceso: servizio "ollama" dell'agente.
- Variabili: `SHOW_AI_OLLAMA` (default `http://127.0.0.1:11434`), `GAIA_MCP_EXE`.
- Prova del 14/12 con `qwen2.5:3b`: risponde giusto alle domande semplici (progetto aperto, fixture, motori),
  ma è al limite. Un modello 7–8B con strumenti (`qwen2.5:7b`, `qwen3:8b`) è consigliato.

### Claude con l'abbonamento (14/12/2026)

Nel menu del widget ci sono tre scelte:
- **Ollama · …**: in locale, offline.
- **Claude · il tuo account**: Claude Code in background con l'abbonamento (Pro/Max) di chi è collegato a
  Claude Code su questo PC. Niente chiave API, niente consumo a pagamento.
- **Auto**: Ollama, e se non risponde (spento, nessun modello adatto) Claude.

Come lo lancia il bridge:
- Comando: `claude -p` con `--output-format stream-json --tools "" --strict-mcp-config --mcp-config <solo gaia-mcp>
  --allowedTools mcp__gaia --permission-prompts none --no-session-persistence --system-prompt <istruzioni>`.
- Quindi solo gli strumenti di gaia-mcp. Nessuno strumento di Claude Code (file, comandi, web); tutto il resto
  si rifiuta da solo. Nessuna sessione salvata.
- La domanda arriva su stdin. La conversazione precedente diventa un testo nella domanda.
- Dal processo figlio si tolgono `ANTHROPIC_API_KEY` / `ANTHROPIC_AUTH_TOKEN` (sempre l'abbonamento) e le
  variabili di una sessione di Claude Code. Cartella di lavoro: `%TEMP%\gaia-assistente`.
- **Non usare `--bare`:** non legge il login dell'abbonamento.
- `CLAUDE_EXE` per un percorso diverso da `%USERPROFILE%\.local\bin\claude.exe`.

Regole:
- **Mai cloud in scena.** Se c'è uno show caricato nel bridge o la modalità show dell'agente è accesa, Claude
  si rifiuta e Auto resta su Ollama.
- Il modello è quello predefinito di Claude Code (oggi `claude-opus-5-5`).
- Una risposta tipica arriva in 8–17 s.
- L'uso conta sull'abbonamento, insieme a quello di Claude Code.
- L'abbonamento è per l'uso personale di chi lo paga. Se la Plancia la usassero clienti o terzi, serve l'API a
  consumo.

## Prossime fasi

1. **Scrittura, spenta di default.**
   - Modifiche: cue e scene, montaggio della Regia (PUT `/api/show/regia-set`), comandi ai motori da una
     lista bianca, play/stop/seek dell'orologio.
   - Si rifiuta se `in_scena`; mai uscite sul proiettore; niente scritture in `data/projects` senza
     conferma.
2. **Cartella di lavoro per l'agente**, come quella di Sentinel: regole (`AGENTS.md`), `knowledge/` e
   qualche skill (preparare uno show, convertire VIDEO MOTORE → Regia, controllo prima dello show).
