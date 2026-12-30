# Da fare — piattaforma show

Elenco aperto il 14/12/2026, dopo aver guardato Sentinel (OOD Labs, v0.7.5, installato su msi).
Ordine = priorità. Ogni voce: cosa, dove nel codice, come lo fa Sentinel (riferimento, non da copiare).

## 1. Clock: MTC, MIDI clock, LTC (e Art-Net timecode)

**Stato (14/12/2026): fatto.** Nel motore audio: inseguimento MTC / LTC / Art-Net (offset,
freewheel, spia) e uscite MTC / MIDI clock / LTC, scelte salvate; scheda TC nell'app Show
(`docs/show-clock.md`, "Timecode esterno"). Da provare con apparecchi veri (interfaccia MIDI,
LTC da un registratore); manca la scelta nella Plancia web.

**Cosa.** L'orologio dello show (gaia-audio, `audio-engine/src/clock.rs`, UDP 47810) oggi è solo
interno. Serve:
- **inseguire** un timecode esterno: MTC (MIDI), LTC (audio SMPTE su un ingresso), Art-Net timecode;
- **generare** MTC / MIDI clock (24 ppqn, dal BPM) / LTC per agganciare altre macchine (Ableton, console luci,
  mixer, TD).

**Come.**
- Sorgente dell'orologio: `interna` | `mtc:<porta>` | `ltc:<ingresso>:<L|R|mix>` | `artnet`, con
  `offset`, `fps` (24/25/29.97df/30), `freewheel` (quanti frame tenere se il segnale cade) e una spia
  (ok / perso / da quanto).
- In inseguimento il resto non cambia: gaia-video, bridge e TD seguono già l'UDP 47810.
- La sorgente si sceglie dalla Console e dall'app Show; si salva nello show.
- Art-Net arriva sulla UDP 6454, che TD usa già sulla stessa macchina: aprirla con riuso della porta, oppure
  farsela girare da TD.

**Sentinel.** Tre nodi ricevono il timecode (`dmxin` Art-Net, `midiin` MTC, `audio` LTC con `ltc_input`).
Il transport del progetto ha `clock = internal | video:<id> | timecode:<nodo>` con `tc_rate`, `tc_offset`,
`tc_freewheel` e una spia; espone `tc_hours…tc_frames`, `tc_fps`, `tc_drop_frame` e `tc_age_ms`.
Riferimento sul msi: `C:\Users\nicol\Sentinel\workspace\knowledge\timecode.md`.

## 2. GDTF e MVR

**Stato (16/12/2026): fatto nella Plancia**, provato con file sintetici (test e pagina); manca la prova
con un GDTF e un MVR veri (da gdtf-share.com o esportati da Vectorworks / grandMA3).
- `plancia/gdtf-mvr.js`: zip letto e scritto senza dipendenze; GDTF → un modello di DMX Master per modo DMX
  (ruoli dagli attributi, 16/24 bit come `_fine`, canali virtuali saltati, pixel delle barre dai
  `GeometryReference`, ruote colori con colore CIE → rgb, gobo, shutter "open", lampada, range pan/tilt);
  MVR → luci con nome, patch (assoluta o `u.a`), posizione composta tra layer e gruppi, modello dal .gdtf
  incluso o dalla libreria; export MVR 1.6 con uuid stabili e i .gdtf della libreria dentro.
- Bridge: `POST /api/gdtf?name=`, `POST /api/mvr`, `POST /api/mvr/export`. I .gdtf letti restano in
  `plancia/data/gdtf-lib` (fuori dal repo).
- Plancia: Modelli → **⇪ Da GDTF**; Palco → Strumenti → **⇪ MVR** (anteprima, aggiungi o sostituisci le luci
  DMX, ricentra se l'origine è lontana) e **⇩ MVR**. Coordinate: y Plancia = profondità palco − Y MVR, z = Z.
  Dopo l'import, "⇪ TD" allinea i modelli mancanti e manda la patch.
- Non gestiti: canali su altri break DMX (contati nelle note del modello), truss e oggetti di scena
  dell'MVR (contati e saltati), rotazione delle luci in export (solo yaw).

**Cosa.** Importare i fixture da file **GDTF** (zip con `description.xml`: modi, canali, attributi,
fisica del fascio) e il rig intero da **MVR** (zip con `GeneralSceneDescription.xml`: fixture, patch
universo/indirizzo, posizioni). Oggi i fixture della Plancia si descrivono a mano.

**Come.**
- Parser nel bridge (Node, zip + xml), con un test su un GDTF e un MVR veri.
- GDTF → definizione fixture della Plancia (canali per modo, attributi dimmer/colore/pan/tilt/gobo, 8/16 bit).
- MVR → patch del progetto (fixture, universo, indirizzo, posizione per la vista 3D/stage).
- Export MVR del rig, da portare in console o previs.
- I GDTF dei costruttori restano in una cartella libreria fuori dal repo (licenze), come fa Sentinel con
  `library_dir`.

**Sentinel.** Un nodo `fixturerig` importa l'MVR e risolve i tipi contro una cartella di GDTF; un tool
MCP `sentinel_fixture` copre `import_mvr`, `validate` ed export. "Collect" copia i GDTF nello show solo
se richiesto. Riferimento: `knowledge/fixture-import.md`.

## 3. Server MCP per Gaia

**Stato (14/12/2026):** fase 1, sola lettura, fatta: `gaia-mcp`, vedi `docs/gaia-mcp.md`.

**Cosa.** Un server MCP (`gaia-mcp`, Rust nel workspace, stdio) per far leggere e preparare lo show a un
agente: Claude Code, Codex, o Ollama in un harness MCP.

**Come.**
- Parla con quello che c'è già: bridge HTTP :8080 (progetti, cue, scene, `/api/show/regia-set`), gaia-audio WS
  :8790, gaia-video WS :8791, MQTT :11883 (agente: stato e servizi).
- Tool, prima fase in **sola lettura**:
  - `gaia_state`: motori, orologio, show caricato, servizi;
  - `gaia_project`: elenco, lettura di cue, scene e tracce;
  - `gaia_regia`: il montaggio.
- Tool, seconda fase, in **scrittura**: modificare cue e scene, il montaggio della Regia, comandi ai motori
  (lista bianca), play/stop/seek dell'orologio.
- Sicurezza:
  - scrittura spenta di default;
  - rifiuta tutto se è caricato uno show o la modalità show è accesa;
  - mai uscite sul proiettore;
  - mai toccare `data/projects` senza conferma.
- Accanto al server, una **cartella di lavoro per l'agente**, come quella di Sentinel: `CLAUDE.md`/`AGENTS.md`
  con le regole, `knowledge/` (si parte da `docs/schema-comunicazione.md`) e qualche skill (preparare uno
  show, convertire VIDEO MOTORE → Regia, controllo prima dello show).

**Sentinel.** `sentinel-mcp.exe` (Rust) è un server stdio che parla con l'app C++ via ZeroMQ (porta 5555).
I tool sono raggruppati per area con un parametro `action`: `sentinel_app`, `sentinel_state`
(list/get/set/invoke su percorsi tipo `/sentinel/pipelines/root/actions/seek`), `sentinel_pipeline`,
`sentinel_conductor` e `sentinel_fixture`. La cartella di lavoro ha:
- `.mcp.json`, `CLAUDE.md`/`AGENTS.md`/`GEMINI.md`;
- 23 skill e circa 45 note in `knowledge/`;
- uno spazio `personal/` e `knowledge/user/` che gli aggiornamenti non toccano.

Riferimento: `C:\Users\nicol\Sentinel\workspace` sul msi.

## Punti aperti (23/12/2026)

Raccolti dai "Da fare" dei documenti e dalle note di lavoro. Le voci 1–3 qui sopra sono fatte, salvo
le prove con apparecchi e file veri.

**Priorità (decisa il 23/12):** 1. refactoring; 2. **MQTT distribuito**: broker che si parlano in
LAN, device che si agganciano al primo broker trovato, poi via Tailscale per più show (oggi ogni
collegamento è fatto a mano e ogni trasloco casa/tour rompe qualcosa); 3. avatar di Gaia. La prova
sul msi della timeline da descrizione è poco importante per ora.

**Prove da fare**
- Timecode con apparecchi veri (interfaccia MIDI, LTC da un registratore); GDTF e MVR veri.
- Timeline da descrizione con un modello più grande sul msi (qwen2.5:7b o 14b).
- Libreria musicale su D: all'analisi 3 (disco collegato, "Analizza").
- Latenza (note dell'8/12): buffer VBAN delle luci 40 → 30 → 20 ms, msi a 48 kHz ovunque, "Max Latency"
  di VB-Cable, crash di TD DMX col Setup sul msi.

**Interfaccia (29/12/2026):** Regia, manopole dei Tessuti, mosse per Gaia ed elenco brani della Console:
[valutazione-ui.md](valutazione-ui.md), con l'ordine consigliato.

**TD e Gaia TD da riaprire (29/12/2026):** YOLO, MediaPipe, webcam contesa, copia di TD4Gaia ferma all'8/12. Punti di
partenza nella sezione 7 di [valutazione-ui.md](valutazione-ui.md).

**Da consegnare**
- Setup nuovo della Regia (0.8.6) e di Gaia Show con undo, Spectra, Tessuto, standby e Verifica show:
  oggi ci sono solo sulla touring.
- Modifiche del Pi Ingresso (agent senza attesa del Core, discovery che controlla il broker, pagina
  offline del kiosk): nel repo dal 23/12 (a80ed27), da installare sul Pi e provare staccando il Core.

**Funzioni mancanti**
- Chase dal vivo senza Plancia: `chase-engine.js` gira ancora nel bridge (`docs/show-nativo.md`).
- Sorgente dell'orologio scelta dalla Plancia (oggi solo dall'app Show).
- Show: tracce nascoste/mostrate, zoom per show lunghi.
- gaia-mcp fase 2 (scrittura, con le regole di sicurezza della voce 3).
- Tessuto: "Immagine tua"; Regia web: RTSP.

**Pulizia**
- ~~Due timeline video nel motore~~: fatto il 23/12, resta solo `vtl.*` (docs/regia-standalone.md
  "Una sola timeline video"). Da fare: CONVERTI sui progetti con cue VIDEO MOTORE ("LT 28/11 Mauro",
  "t1").
- ~~`discovery.py` in 8 copie e `net_resolve.py` in 7, in 4 versioni ciascuno~~: fatto il 23/12, copia
  canonica in `common/`, `python scripts/sync_common.py` copia, `--check` controlla.
- ~~`web/` e `ops/gaia-portable/web/` due copie a mano~~: fatto il 23/12, una cartella sola e
  `web/gaia-config.js` (web/README.md). Da fare: deploy su OPS (`bash scripts/deploy_ops_web.sh`) e
  sul Core (`/media/core/D/gaia-web`, fuori da git: prima confrontarlo con web/).
- ~~`plancia/regia/index.html`: v15 di Nicola e strato Gaia nello stesso file~~: fatto il 23/12,
  sorgenti in `plancia/regia/src/` (v15 con gli agganci, `gaia.js`, `gaia.css`, la base
  `v15-nicola.html`), `node plancia/regia/build.js` (docs/regia.md "File della pagina").
- File Rust grandi: `video-engine/src/engine.rs` (2177 righe), `regia-native/src/tl.rs` (2086),
  `show.rs` (1531), `comp.rs` (1577).
- `debug_ingresso.jpg` nella radice del repo, non usato da nessuno.
