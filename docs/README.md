# Documenti di Gaia: indice

Aggiornato al 23/12/2026. Molti documenti sono **diari**: le sezioni sono in ordine di data e lo
stato attuale è in fondo, o nelle note in cima. Questo indice dice da dove partire.

**Punti aperti di tutta la piattaforma show:** [da-fare-show.md](da-fare-show.md), sezione
"Punti aperti".

## Partire da qui

| Documento | Cosa |
|---|---|
| [schema-comunicazione.md](schema-comunicazione.md) | la mappa: chi parla con chi, porte, chi comanda cosa (cervello e show) |
| [architettura.md](architettura.md) | il cervello di casa: Core, OPS, Pi, TouchDesigner, protocollo degli agenti |
| [regia-standalone.md](regia-standalone.md) | punto d'unione Plancia / Regia / Show ("Una Regia sola", 12/12) e storia della Regia nativa |

## Piattaforma show

| Documento | Cosa | Stato |
|---|---|---|
| [../plancia/README.md](../plancia/README.md) | Plancia web: avvio, struttura del codice, test, timeline da descrizione | attuale |
| [motore-video.md](motore-video.md) | motore video `gaia-video`: protocollo, effetti, generatori, standby, Verifica show | attuale (sezione "Dicembre") |
| [regia.md](regia.md) | Regia web (`plancia/regia/index.html`): v15 + strato Gaia, versione per il sito | attuale |
| [regia-standalone.md](regia-standalone.md) | Regia nativa (`gaia-regia`), Standalone e modalità progetto | attuale |
| [regia-nativa.md](regia-nativa.md) | prime schede della Regia nativa (1-3/12) | storia |
| [console-audio.md](console-audio.md) | motore audio `gaia-audio`: deck, mixer, uscite, analisi 3 (forma d'onda, tonalità, LUFS) | attuale |
| [audio-sync-bpm.md](audio-sync-bpm.md) | note teoriche su BPM, beat tracking e time-stretch | riferimento |
| [console-nativa.md](console-nativa.md) | Console Audio nativa `gaia-console` (Slint) | attuale |
| [show-nativo.md](show-nativo.md) | app Show `gaia-show`, pacchetto show, Ableton Link | attuale |
| [show-clock.md](show-clock.md) | orologio dello show (UDP 47810), timecode esterno | attuale |
| [controller-midi.md](controller-midi.md) | mappature MIDI dello show (APC40 e simili) | attuale |
| [mapping.md](mapping.md) | mapping dei proiettori nella Plancia | attuale |
| [render3d.md](render3d.md) | Render 3D delle luci nello spazio | attuale |
| [gaia-mcp.md](gaia-mcp.md) | server MCP `gaia-mcp` (sola lettura) | attuale |
| [gaia-show-setup.md](gaia-show-setup.md), [gaia-show-host.md](gaia-show-host.md) | Setup.exe di Gaia Show e avviatore `host/host.js` | attuale |
| [installazione-nativa.md](installazione-nativa.md) | app native e motori su touring e OPS gemelle | attuale |
| [agent-windows-contract.md](agent-windows-contract.md) | contratto degli agenti Windows (servizi, watchdog, modalità show) | attuale |
| [note-touring-laser-2026-11-09.md](note-touring-laser-2026-11-09.md) | allineamento touring, DMX e laser del 9/11 | storia |

## Cervello di casa e dispositivi

| Documento | Cosa |
|---|---|
| [discovery-protocol.md](discovery-protocol.md) | protocollo di discovery (contratto: non cambiare senza alzare `proto`) |
| [mqtt-distribuito.md](mqtt-distribuito.md) | gaia-mesh: i broker di Core, touring, OPS e Pi in uno solo sulla stessa rete (fase 1 il 23/12) |
| [provisioning-wifi.md](provisioning-wifi.md) | Pi senza rete: hotspot e captive portal |
| [pi-moduli-futuri.md](pi-moduli-futuri.md) | contratto dei moduli del Pi, Herbarium, LiveStream |
| [installation-touring.md](installation-touring.md) | ruolo macchina "installation" (Windows in trasferta) |
| [demo-portatile.md](demo-portatile.md) | demo fuori casa con Core, OPS e Pi |
| [core-distribuito.md](core-distribuito.md), [gaia-semantico.md](gaia-semantico.md) | più macchine core; base semantica dei device |
| [automazioni.md](automazioni.md), [maggiordomo.md](maggiordomo.md), [pet-disability.md](pet-disability.md) | automazioni di Node-RED |
| [pensieri-profondi.md](pensieri-profondi.md), [rpg-engine.md](rpg-engine.md), [vocabolario-asemico.md](vocabolario-asemico.md) | brain, memoria, progressione, scrittura asemica |
| [web-sections.md](web-sections.md) | pagine web di Gaia (gaia-web) |
| [alexa-echo.md](alexa-echo.md), [dante-dsp-audio.md](dante-dsp-audio.md), [esp32-roadmap.md](esp32-roadmap.md) | idee e integrazioni (non tutte iniziate) |
| [audit-2026-07-23.md](audit-2026-07-23.md) | audit di luglio (storia) |

Altri README vicino al codice: `plancia/README.md`, `plancia/REFACTOR.md` (storia del refactor di
ottobre), `ops/laser/README.md`, `pi/mediapipe/README.md`, `minipc/*/README.md`, `node-red/README.md`,
`esp/README.md`, `web/README.md`.
