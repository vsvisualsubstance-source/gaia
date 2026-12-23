# Schema di comunicazione — Gaia complessivo

Come si parlano i pezzi di Gaia: la casa/cervello (Pi, Core, Node-RED, Ollama, TouchDesigner) e la
piattaforma show (Plancia, motori, Regia, Show, Console). Aggiornato al 23/12/2026.
Dettagli: `docs/architettura.md` (cervello, agenti, TD), `docs/regia-standalone.md` (punto d'unione
Plancia / Regia / Show), `docs/show-nativo.md`, `docs/motore-video.md`.

## 1. Due strati, un solo sistema nervoso

```
                         ┌──────────────── STRATO CERVELLO (casa / installazioni) ────────────────┐
  Pi (stanze)            │  Node-RED :1880/1881 brain, Device Registry, gaia-web, Telegram         │
  yolo·mediapipe·voice ──┤  Ollama :11434   ── LLM locale (risposte, pensieri, Stage AI)          │
  pi/agent               │  Qdrant · OpenHAB · Piper (Core)                                       │
                         └───────────────▲────────────────────────────────────────────────────────┘
                                         │ MQTT  gaia/#   (Core :1883, touring/OPS :11883, WS :19001)
                         ┌───────────────┴──────────────── AGENTI ─────────────────────────────────┐
                         │  ops/agent (agent.py)  pagina servizi :8796                              │
                         │  avvia/ferma/sorveglia i servizi: gaia-video, gaia-audio, TD, Ollama…    │
                         │  comandi:  gaia/device/<id>/command  {action: enable|disable|restart|    │
                         │            liveshow|set_config, service}  ·  stato: gaia/device/<id>/status│
                         └───────────────▲────────────────────────────────────────────────────────┘
                                         │ processi locali
                         ┌───────────────┴──────────── STRATO SHOW (una macchina: OPS / touring) ──┐
                         │                                                                          │
  browser ── HTTP :8080 ─┤  Plancia bridge (node plancia/bridge.js)   ← PREPARA (web)               │
                         │     progetti, timeline, scene, export show, data/regia/<id>.regia.json   │
                         │        │ WS 8790            │ WS 8791           │ MQTT / OSC             │
                         │        ▼                    ▼                   ▼                        │
                         │  gaia-audio (motore audio)  gaia-video (motore video)   TD DMX Master     │
                         │   OROLOGIO DELLO SHOW ──UDP 47810──▶ (segue)  ──────▶  (luci, DMX)       │
                         │   VBAN in :6981 ◀── audio NDI/clip ── gaia-video                         │
                         │   VBAN out ──▶ :6982 (mix Console) ──▶ gaia-video / Regia                │
                         │        ▲                    ▲  ▲                                          │
                         │        │ WS 8790            │  │ WS 8791                                  │
                         │  Console Audio        Regia (gaia-regia)    Show (gaia-show)  ← ESEGUE   │
                         │  (gaia-console)       monta il video        tracce in lease, GO, Link    │
                         └──────────────────────────────────────────────────────────────────────────┘
```

Regola d'uso (2/12/2026): **si prepara nel web (Plancia), si va in scena con le app native**
(Regia, Show, Console). Il bridge resta il deposito dei progetti; i motori sono la verità del suono e
dell'immagine.

## 2. Porte e canali

| Chi | Ascolta / parla | Protocollo | Per cosa |
|---|---|---|---|
| mosquitto (Core) | :1883, WS :9001 | MQTT | cervello di casa, Pi, OpenHAB |
| mosquitto (OPS / touring, Docker) | :11883, WS :19001 | MQTT | agenti, TD, orologio di riserva, Plancia `/mqtt` |
| Node-RED | :1880 (OPS), :1881 sulla touring (Docker `gaia-portable-nodered`) | HTTP / MQTT | brain, Device Registry, web statico |
| Ollama | :11434 | HTTP | LLM (Node-RED; nella Plancia "Palco da descrizione" e "Timeline da descrizione", `/api/timeline-ai`) |
| ops/agent | :8796 | HTTP | pagina servizi; comandi via MQTT |
| Plancia bridge | :8080 | HTTP + WS | pagina Plancia, `/api/...`, `/api/show/regia-set` |
| gaia-audio | :8790 | WS JSON | Console, Plancia, Show: mixer, tracce audio, orologio |
| gaia-audio → tutti | UDP 47810 (127.0.0.1 + multicast 239.255.42.99) | UDP 50 Hz | **orologio dello show** (MQTT come riserva) |
| gaia-video | :8791 | WS JSON | Regia, Show, Plancia: canali, mix, scene, `tl.set`, `vtl.*` |
| gaia-video → gaia-audio | VBAN :6981 | UDP | audio delle clip / NDI sulla striscia VIDEO della Console |
| gaia-audio → gaia-video | VBAN :6982 | UDP | mix della Console come ingresso del motore video |
| TD DMX Master | OSC (IP da `dmx-master.js`) + MQTT | OSC / MQTT | luci; timeline TD dalla Plancia |
| gaia-mcp (agente) | stdio | MCP (JSON-RPC) | un agente legge progetti, Regia, motori, servizi; sola lettura per ora (`docs/gaia-mcp.md`) |

## 3. Chi comanda cosa

| Cosa | Si prepara in | Si esegue in | Strada |
|---|---|---|---|
| Cue luci, scene, palette | Plancia | Show (o Plancia) | bridge → TD DMX Master |
| Audio dello show | Plancia (traccia AUDIO) | Show / Console | WS 8790 → gaia-audio |
| Video / montaggio | **Regia** (set del progetto) | Regia o Show (traccia REGIA) | WS 8791 → gaia-video |
| Orologio | — | gaia-audio | UDP 47810 → gaia-video, bridge, TD |
| Servizi (avvio, crash, modalità show) | — | ops/agent | MQTT `gaia/device/<id>/command` |

**Il montaggio della Regia** (`data/regia/<id>.regia.json` nel bridge):

```
Regia (Salva) ──PUT /api/show/regia-set──▶ bridge ──GET (ogni 5 s)──▶ Plancia: corsie REGIA (sola lettura)
                                             │
                                Esporta show ▼ (layout.regiaSet + media in video/ audio/)
                                       pacchetto show ──▶ app Show: traccia REGIA
                                                           TIMELINE = vtl.follow (segue l'orologio)
                                                           LIVE     = banco della Regia
```

Nel motore video ci sono due timeline: `tl.*` (VIDEO MOTORE della Plancia, vecchia, sola lettura) e
`vtl.*` (montaggio della Regia; `vtl.follow {on, offset}` la aggancia all'orologio dello show).

## 4. Modalità show

`{"action":"liveshow","value":true}` su `gaia/device/<id>/command`: l'agente ferma i servizi
non da palco (elenco `liveshow.stop` / `liveshow.docker` nel manifest: oggi Ollama e il container
Node-RED `gaia-portable-nodered`) e lo ricorda in `agent_config.json` → `liveshow`. Con `false` li
riaccende. Durante lo show quindi **il cervello (Node-RED, Ollama) tace**; la piattaforma show non
dipende da loro (Palco e Timeline da descrizione della Plancia restano senza LLM).

## 5. Regia web fuori dalla piattaforma

La Regia web (`plancia/regia/index.html`) vive anche **da sola sul sito** (`/avtools/regia/private/`,
cartella fatta da `node plancia/regia/build-web.js`): niente bridge, niente motore, niente MQTT.
Servita dal bridge (`:8080/regia/`) usa invece cartella video, NDI, orologio dello show e il motore
video (WS `/video-engine` del bridge → gaia-video :8791). Dettagli in `docs/regia.md`.
