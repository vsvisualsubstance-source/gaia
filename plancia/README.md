# Plancia

> **23/12/2026.** Oggi la Plancia è il **banco di preparazione** di Gaia Show: progetti, palco e
> luci, timeline a tracce (luci, chase, effetti, teste, laser, PatchDeck, audio, video motore,
> Gaia), Console Audio, scene, mapping, Render 3D. Lo show dal vivo si fa con le app native (Show,
> Regia, Console): `docs/schema-comunicazione.md`. La Regia web sta in `regia/` (`docs/regia.md`).
> Indice di tutti i documenti: `docs/README.md`.

Superficie di controllo OSC/MIDI che gira nel browser di qualsiasi tablet o telefono. Un piccolo bridge Node sul computer serve la pagina e traduce i messaggi in OSC (UDP) e MIDI.

```
tablet (browser) ──WebSocket──► bridge.js ──OSC/UDP──► TouchDesigner, Resolume, Ableton (via M4L/Max), …
                 ◄─────────────           ◄──OSC/UDP── feedback sulla porta 9000
                                          ──MIDI CC──► porta MIDI (opzionale)
```

## Gaia

Plancia parla con l'ecosistema Gaia nello stesso modo delle pagine web del repo `gaia` (`patchdeck.html`, `dmx.html`, `mixeraudio.html`): **MQTT su WebSocket** direttamente dal browser al broker di Core, senza backend in mezzo. Il contratto di riferimento è `GAIA_INTERFACE.md` nel repo TD4Gaia.

| Widget | Ascolta | Comanda |
|---|---|---|
| **Gaia** | `gaia/td/canvas`, `gaia/brain/state` (mood, pensieri), `gaia/voice/tts/+`, `gaia/voice/command/+` | chat: `gaia/voice/command/<stanza>` `{text, stanza, ts}`; mood −/+: `gaia/touchdesigner/mood/<dim>` (delta) |
| **PatchDeck** | `gaia/device/+/status`, `gaia/devices/+/patchdeck_matrix` | `gaia/device/<id>/command` `{action:"enable", service:"load_xN_a"}`, toggle deck |
| **Device TD** | status + `patchdeck_matrix` (`fx_params`) / `dmx_matrix` (piatta o multi-rig) | servizi `enable`/`disable`, parametri `{action:"set", param, value}` |
| **DMX stanza** | `gaia/dmx/+/status` | `gaia/dmx/<stanza>/command`: `set_palette`, `set_brightness`, `blackout`, `timeline_load`/`start`/`stop`, `audio_reactive_start`/`stop` |
| **Laser** | status del laser gateway (`gaia/device/laser-ops/status`, family `laser`), `gaia/devices/+/laser_preview` | `gaia/device/laser-ops/command`: `arm`/`disarm`/`blackout`, `set` (`c1_mode`, `c1_zone`, …), `scene`, `mode`, `add_cube`/`remove_cube`/`scan` (vedi sezione Laser) |

- I device non sono scritti nel codice: vengono scoperti da chi pubblica davvero status e matrici retained, come fanno le pagine di Gaia. Dall'ispettore puoi fissare un device o una stanza precisa.
- **Profili di rete** (`⋯` → Gaia): *Casa* (broker e Admin su Core `.142`, Node-RED su OPS `.240`) e *Portatile (OPS)* (tutto su `.240`). Ogni profilo contiene broker MQTT (porta WebSocket), fallback, Node-RED (HTTP e WS `/gaia`), Gaia Admin e ingresso OSC di Gaia. Si possono modificare, duplicare e verificare con **Verifica connessioni**. Dopo 10 s scollegato si prova il fallback.
- Avvio diretto da URL, utile per tablet e kiosk: `http://<bridge>:8080/?profilo=ops`, oppure singoli indirizzi con `?broker=…&nodered=…&admin=…&osc=…&stanza=…`.
- **Aperta sul PC OPS stesso** (o sulla macchina touring) da `http://localhost:8080`: broker, Node-RED e Admin del profilo che puntano a `192.168.1.240` diventano `localhost`, perché la macchina non raggiunge le porte Docker sul proprio IP di LAN (WSL mirrored). Prima la pagina restava in simulazione e, senza MQTT, ogni 10 s chiedeva a DMX Master l'uscita di riserva OSC, che saltava avanti e indietro. I tablet in rete non cambiano.
- **Aperta da un altro indirizzo di OPS**: hotspot di Windows (`http://192.168.137.1:8080`) o Tailscale (`http://100.91.251.83:8080`). Da lì le porte Docker non si vedono, quindi il broker passa **dal bridge stesso**: `ws://<indirizzo della pagina>:8080/mqtt`, inoltrato da `bridge.js` al broker su `127.0.0.1:19001` (`MQTT_WS_HOST`/`MQTT_WS_PORT`). Node-RED, Admin e Video Service seguono lo stesso indirizzo. In Connessioni si lascia il profilo OPS con `192.168.1.240`: la traduzione è automatica (`netLocalize` in `src/70-gaia-mqtt.js`). Scrivere a mano `192.168.137.1` come broker non funziona, perché cercherebbe la porta 19001. Dall'hotspot Node-RED e Admin (in Docker) non sono ancora raggiungibili; per la Plancia Node-RED è solo una riserva.
- Node-RED (WS `/gaia`, lo stesso flusso della dashboard) fa da fonte di riserva per mood e pensieri se `gaia/td/canvas` non arriva.
- I tasti mood richiedono il consumer **touchdesignerMood** acceso in Admin → Automazioni.
- Senza broker raggiungibile i widget Gaia mostrano una simulazione (pallino ambra "Gaia · simulazione").
- Lato OSC il bridge instrada ogni indirizzo che inizia con `/gaia/` all'ingresso OSC di Gaia (`osc_bridge.py`, porta 9008, variabili `GAIA_OSC_HOST`/`GAIA_OSC_PORT`). Così un qualsiasi fader di Plancia può mandare, per esempio, `/gaia/td/lighting/<ItemOpenHAB>/Luminosita` o `/gaia/td/mood/calm`.
- `vendor/mqtt.min.js` è lo stesso file delle pagine di Gaia ed è servito dal bridge: niente dipendenza da internet in club.

## Avvio

```bash
npm install
npm start
```

Il bridge stampa l'indirizzo da aprire sul tablet (es. `http://192.168.1.20:8080`). Tablet e computer devono essere sulla stessa rete. Su OPS la Plancia in esercizio parte dall'attività pianificata `GAIA-OPS-Plancia` (`run_plancia_hidden.vbs` → `run_plancia.bat`), che ricompila `app.js` a ogni avvio: dopo un aggiornamento basta riavviarla e ricaricare le pagine aperte.

### Struttura del codice

- `index.html`, `plancia.css`: pagina e stili.
- `src/*.js`: la logica del browser, in moduli numerati. `build-app.js` li concatena nell'ordine dell'elenco `appModules` in un unico `app.js` (scope condiviso, niente framework, niente compilatore: funziona offline in club).
- `bridge.js`: server HTTP/WebSocket, relay OSC/MIDI, layout condiviso, ponte `/mqtt` verso il broker, esecuzione delle tracce VIDEO (`video-timeline.js`) e LASER (`laser-timeline.js`).

Le parti che contano quando si cambia qualcosa (refactor del 2026-10-29, storia in [REFACTOR.md](REFACTOR.md)):

- **Avvio esplicito**: i moduli contengono solo dichiarazioni, listener e timer; l'app parte da `init()` (in `90-settings-and-bootstrap.js`), chiamata da `999-start.js`, l'ultimo modulo. Un test impedisce di tornare indietro.
- **Registro dei widget** (`05-widget-registry.js`): ogni tipo dichiara in un posto solo dimensioni e nome, contenuto (`inner`), disegno del valore (`paint`), argomenti OSC (`args`), tocco (`onPointer`), aggiornamento a ogni fotogramma (`tick`), ricezione OSC (`receive`), aiuto della visita guidata (`help`) e campi propri dell'ispettore (`inspector`). I tipi stanno in `42-control-widgets.js` (fader, manopola, pad XY, pulsante, indicatore, colore, testo, orologio), `43-timeline-widget.js`, `44-scene-widgets.js`, `61-stage-fixtures.js` (Palco), `72-gaia-interactions.js` (famiglia Gaia), `94-console-widgets.js`, `96-audio-rigs.js`, `99-laser.js`. **Un widget nuovo** = un `registerWidget('tipo',{…})` nel suo modulo; nessuno switch da toccare altrove.
- **OSC in arrivo**: va solo ai widget di quell'indirizzo (indice in `05`), ognuno col proprio `receive`.
- **MQTT in arrivo** (`06-message-bus.js`): ogni modulo dichiara i topic che ascolta con `onMqtt('gaia/devices/+/laser_preview', fn)`, accanto al codice che li usa; le iscrizioni al broker sono proprio quei pattern. **Un topic nuovo** = una riga `onMqtt`.
- **Reale o simulato** (`fixtureOutput(f)` in `49-dmx-output.js`): l'uscita vera di una fixture se DMX Master è fresco e la conosce, altrimenti `null` e vale la simulazione locale. È l'unico punto in cui Render e griglia Luci scelgono.

### Test

| Comando | Cosa controlla |
|---|---|
| `npm test` | test unitari (Node, niente browser) |
| `npm run check` | tutto, da lanciare prima di ogni commit: unitari, caratterizzazione, smoke di tutte le pagine, widget, ispettore, scene palette, rimbalzo del layout |
| `npm run characterize` | confronta il comportamento con `test/snapshots/characterization.json`: argomenti OSC di ogni widget, messaggi spediti, template, migrazioni `uiRev`, OSC e MQTT in arrivo, ispettore, **Render del palco al pixel** (simulato, reale, misto). Un cambio voluto si registra con `-- --update` |
| `npm run smoke` | apre ogni pagina, raccoglie eccezioni ed errori, salva uno screenshot per pagina in `test-output/smoke/` |
| `npm run perf` | tempo del ciclo di disegno per pagina, con traffico MQTT come dal vivo |

I test nel browser usano Edge o Chrome senza schermo, un bridge di prova su una porta libera e un **layout fisso** (`test/fixtures/state.json`), non `data/`. `PLANCIA_STATE=<file>` prova un altro layout, per esempio quello vero: `PLANCIA_STATE=data/state.json npm run smoke`. `test/fixtures/td-dmx-win.json` sono status, matrice, scene e teste veri di DMX Master (senza IP), per i test che simulano TD.

### Istanza di prova

`run_dev.bat` avvia una seconda Plancia sulla **8092** accanto a quella vera: dati suoi (`data/` della copia), OSC in ingresso sulla 9010, tracce VIDEO e LASER verso device inesistenti. Attenzione: il broker MQTT è quello vero (i comandi MQTT dei widget arrivano davvero), e appena una pagina si collega il bridge prende il bersaglio OSC dalle sue Connessioni. Per una prova isolata si apre con `?broker=0.0.0.0`. Durante uno show va chiusa. Da PowerShell le variabili si impostano con `$env:OSC_HOST="…"` (`set` non basta).

| Variabile | Default | A cosa serve |
|---|---|---|
| `PORT` | `8080` | porta della pagina e del WebSocket |
| `OSC_HOST` / `OSC_PORT` | `192.168.1.73` / `7020` | destinazione OSC predefinita, oggi DMX Master (modificabile anche dall'interfaccia) |
| `OSC_IN` | `9000` | porta UDP su cui il bridge riceve OSC per aggiornare i controlli |
| `MIDI_OUT` | prima porta che non sia il sintetizzatore GS di Windows | nome della porta MIDI in uscita (CC dei widget); il sintetizzatore di Windows suonerebbe dagli altoparlanti |
| `MIDI_IN` | tutte | porte MIDI in ingresso: vuota = tutte, `off` = nessuna, oppure nomi (anche parziali) separati da virgola. Con una porta virtuale di loopback usata anche come `MIDI_OUT`, limitarla qui |
| `PATCHDECK_ID` | `td-pd-pc-win` | PatchDeck comandato dalla traccia VIDEO (`video-timeline.js`) |
| `LASER_ID` | `laser-ops` | laser gateway comandato dalla traccia LASER (`laser-timeline.js`) |
| `SHOW_CLOCK_TOPIC` | `gaia/show/clock/state` | orologio dello show seguito dalle tracce VIDEO e LASER (cambiarlo solo per le prove) |
| `PLANCIA_STATE_FILE` | `data/state.json` | dove il bridge salva layout e progetti condivisi |
| `MQTT_WS_HOST` / `MQTT_WS_PORT` | `127.0.0.1` / `19001` | broker MQTT WebSocket raggiunto dal ponte `/mqtt` (pagine aperte da hotspot o Tailscale) |

Il MIDI usa il pacchetto opzionale `easymidi`. Su Windows serve una porta virtuale come loopMIDI.

### MIDI in ingresso e in rete

- **Controller fisici** (fader, pad, pedale) e **MIDI in rete** muovono la Plancia. I comandi li esegue il **bridge** (`midi-in.js`), una volta sola e anche con tutti i tablet chiusi: se ogni pagina aperta li eseguisse, lo stesso fader partirebbe più volte. Le pagine vedono il risultato come da un altro tablet, e il messaggio arrivato compare nella barra **IN**.
- **Impara MIDI**: in Modifica griglia, nell'ispettore di fader, manopole e pulsanti, **🎹 Impara MIDI** prende il prossimo messaggio. Fader e manopole seguono un **CC** (0–127 nel loro min–max). I pulsanti anche una **nota** (pad, pedale): momentaneo = premuto/rilasciato, interruttore = cambia a ogni pressione. La mappatura è la stessa `w.midi` dell'uscita MIDI CC e sta nel layout condiviso.
- **Azioni globali** (`⋯` → MIDI in ingresso, `layout.midiActions`): **PANIC** = nero subito su luci, laser, motore video e PatchDeck (`mano-mia.js`, `docs/mano-mia.md`); **GO** e **BACK** = `gaia/show/clock/command`, come i pulsanti della timeline. Si attivano alla pressione, una volta per pressione.
- **Porte**: il bridge apre tutte le porte in ingresso (vedi `MIDI_IN`), e un controller collegato dopo si apre da solo entro 3 s. Le porte aperte sono in `⋯` → MIDI in ingresso e nella stampa d'avvio del bridge.
- **MIDI in rete (RTP-MIDI)**: su Windows si installa **rtpMIDI** (Tobias Erichsen, gratuito), su macOS è già nel sistema (Configurazione MIDI Audio → Rete). La sessione di rete diventa una porta MIDI normale: in ingresso il bridge la apre da solo, in uscita si mette il suo nome in `MIDI_OUT`.
- **Test**: `test/midi-in.test.js` (logica) e `test/midi-learn.js` (impara, CC eseguito dal bridge, PANIC; con `PLANCIA_MIDI_FAKE=1` il bridge di prova accetta messaggi MIDI finti).
- **Orologio da Link o timecode**: fatto nel motore audio (14/12, `docs/show-clock.md`: MTC, LTC, Art-Net in ingresso; MTC, MIDI clock, LTC in uscita; Ableton Link nell'app Show). Manca la scelta della sorgente dalla Plancia: oggi si fa dall'app Show.

## Interfaccia

- **Modifica griglia**: aggiungi fader, manopole, pulsanti, pad XY, indicatori e testi; trascina i widget per disporli sulla griglia 16×10 e usa l'angolo per ridimensionarli. Questa modalità riguarda solo l'impaginazione dei widget, non le luci nella Pianta.
- **Vista portrait**: fuori dalla modalità Modifica, i widget vengono impilati in ordine di lettura e la pagina scorre verticalmente. È solo un riadattamento visivo: coordinate e dimensioni della griglia salvata restano invariate; ruotando in landscape torna il layout completo.
- **Pianta del palco**: senza attivare "Modifica griglia", trascina una fixture per spostarla, toccala per aprirne le proprietà e tocca uno spazio vuoto per aggiungerne una. Modifiche ai widget, coordinate e proprietà delle fixture vengono salvate automaticamente nel layout corrente condiviso su OPS; non serve un pulsante Salva. La spia in alto conferma quando il server ha ricevuto il layout.
- L'autosalvataggio Plancia non equivale all'invio della patch a TouchDesigner: `⇪ TD` invia le fixture DMX patchabili, mentre LED wall, casse e laser restano gestiti dal layout Plancia. Le modifiche a una fixture DMX già sincronizzata possono richiedere "Aggiorna su DMX Master" nel suo editor.
- Ogni controllo ha indirizzo OSC, range min/max, colore, e per fader/manopole/pulsanti un CC MIDI facoltativo. In modalità **Modifica**, l’ispettore permette di assegnargli un canale OSC.
- Da `⋯` → **Canali OSC per progetto o istanza** puoi definire più destinazioni con nome, famiglia, istanza, host e porta; ad esempio un endpoint distinto per DMX, PatchDeck e Controller Audio. Gli endpoint non sono preconfigurati dove il progetto TD non pubblica ancora un contratto OSC verificato. Le destinazioni sono salvate localmente nel browser; il JSON del layout esporta gli assegnamenti dei widget, non gli host/porte dei canali. Per usare lo stesso layout su un altro browser, ricrea i canali con la stessa famiglia e lo stesso nome o identificativo di istanza: l’identità OSC resta così uguale senza esportare gli endpoint di rete.
- Il canale **Predefinito** mantiene la destinazione OSC storica. Gli indirizzi `/gaia/...` continuano sempre a passare a `osc_bridge.py`, indipendentemente dal canale selezionato. I widget Gaia-nativi continuano a usare MQTT.
- **Pagine**: più layout nello stesso progetto, come tab in alto.
- **Bidirezionale**: l'OSC che arriva sulla porta 9000 con lo stesso indirizzo muove il controllo. Se l’IP sorgente identifica un solo canale configurato, aggiorna i widget di quel canale; altrimenti il feedback resta globale. Per feedback senza ambiguità, assegna IP sorgenti distinti ai canali o indirizzi OSC distinti.
- Layout corrente e progetti salvati sono condivisi dal server Plancia su OPS e aggiornati sugli altri browser connessi. Il bridge li persiste in `plancia/data/state.json` (sovrascrivibile con `PLANCIA_STATE_FILE`): layout ed elenco lì, i dati di ogni progetto in un file a parte in `projects/` accanto (dal 2/12/2026: prima ogni modifica riscriveva tutti i 17 MB e il bridge arrivava a 4 GB di memoria); per copiare o salvare lo stato servono tutti e due; l’indicatore in alto mostra se il salvataggio del layout è arrivato al server. In caso di disconnessione resta una copia locale in attesa di sincronizzazione.
- Il progetto nominato è uno snapshot separato: l'autosalvataggio aggiorna il layout corrente, ma non lo snapshot. In `⋯` → Progetti, usare "Aggiorna" per sostituire lo snapshot del progetto corrente con il layout attuale, oppure "Salva come nuovo" per crearne uno distinto.
- Una pagina che riceve il layout dal server lo applica e non lo risalva. I dati che vengono da DMX Master (per esempio l'elenco delle teste nei selettori) li scrive nel layout solo una pagina collegata a MQTT, quando arrivano dati nuovi. Prima due pagine con elenchi diversi si rimbalzavano il layout una volta al secondo e tutte le pagine si ricostruivano: lampeggio di timeline e Render (2026-10-29, `test/shared-loop.js`).
- Se più device modificano lo stesso layout, prevale l’ultimo salvataggio ricevuto dal server e gli altri browser vengono aggiornati. Apri la Plancia tramite lo stesso bridge OPS (`http://192.168.1.240:8080`): `localhost`, l’IP LAN e ciascun browser sono origini/archivi locali distinti, ma tutti i client collegati allo stesso bridge condividono l’archivio OPS.
- Le preferenze di connessione e i canali OSC (host/porte) restano locali al browser; il layout condiviso conserva gli ID stabili delle assegnazioni widget. Configura gli stessi canali su ciascun device che deve inviare OSC. Da `⋯` puoi ancora copiare o incollare il JSON del layout.

## Formato dei messaggi

- Fader, manopola: `/indirizzo <float>` nel range min–max
- Pulsante: `/indirizzo <min|max>` (momentaneo o interruttore)
- Pad XY: `/indirizzo <x> <y>`
- Scene: `/indirizzo <indice>` (0, 1, 2…); in selezione multipla un elenco di 0/1
- Colore: `/indirizzo <r> <g> <b>` (0–1)
- Timeline: l'editor cue (CUE) importa da DMX Master e invia a DMX Master la timeline (`show_timeline`, con verifica e conferma), vedi GAIA_PLANCIA_INTEGRATION.md 2026-10-20. Richiamo `fade=<s>` per il crossfade in TD.
- Timeline dello show **a tracce**: LUCI (cue di DMX Master), VIDEO (PatchDeck) e LASER, sulla stessa scala dei tempi, con le intestazioni a sinistra. VIDEO e LASER hanno ognuna un interruttore LIVE/TIMELINE e il proprio editor (CUE VIDEO, CUE LASER); le esegue il **bridge** su OPS seguendo l'orologio dello show, anche a tablet chiusi. Dentro la traccia compare lo stato (cue corrente, orologio o gateway assente…).
- Timeline `/show`: quando è disponibile lo stato retained `gaia/show/clock/state`, segue l'orologio master di DMX Master, manda i comandi su `gaia/show/clock/command` e mostra le cue pubblicate da TD. Stima la latenza via ping MQTT; se lo stato MQTT tace per 3,5 s congela la posizione. Senza stato MQTT usa il feedback OSC `/show/*` quando arriva; in pausa OSC non ha heartbeat e non consente di rilevare la disconnessione del master. Senza feedback mantiene il funzionamento locale/OSC precedente.

Tutti i numeri partono come float OSC.

### Scene, palette e cue

- **Palette** (Warm, Cool, Fire, Ocean…): un parametro dal vivo di ogni rig (`dmx_<rig>_palette`). Cambia subito il colore, ma **non va nella timeline**: nei riquadri palette c'è l'etichetta **DAL VIVO**.
- **Scena** di DMX Master: una fotografia dello stato dal vivo, per categorie (Look dei rig, Teste mobili, Accensioni gruppi, Sorgente audio, Strobo generale, Palette). Le cue richiamano solo scene, e le scene si sommano a strati: una cue colore e una cue teste convivono.
- Nel menu della cue le scene sono **raggruppate per tipo**, ricavato dalle categorie: Complete, Colore (palette e/o look dei rig), Teste, Strobo, Accensioni, Audio, Miste. Il tipo compare anche sui blocchi della traccia LUCI.
- **Scene dalle palette** (`＋ Scene…`): per ogni palette scelta crea una scena colore `pal_<nome>` (Warm → `pal_warm`) con la sola categoria **Palette** (nota TD 52): imposta la palette sui rig scelti, cattura, rimette le palette di prima; se la timeline di DMX Master è attiva la spegne durante la composizione e poi la riaccende. Una scena `pal_*` già esistente viene portata alla sola categoria Palette (`show_scene_update`) e ricatturata, senza cancellarla, quindi vale anche se una cue la usa. **Le luci cambiano dal vivo** per qualche secondo per ogni palette: non durante lo show.
- I parametri "Avanzate" di una cue (es. `dmx_a_palette=Warm`) valgono solo per la timeline locale della Plancia: non vanno a DMX Master. Per una palette in timeline si usa una scena palette.

## Timeline da descrizione (Ollama)

Timeline → menu → **✨ Timeline da descrizione (Ollama)**: si descrive lo show a parole e la durata, e
Ollama prepara la timeline. Codice: `stage-ai.js` (bridge, prompt e controlli),
`src/65-timeline-ai.js` (finestra, i singoli passi, espansione in cue) e
`src/65-timeline-prepare.js` (il comando unico).

**✨ Prepara tutto** (29/12/2026) fa tutti i passi in fila: scaletta, brani e sezioni vere, luci, laser,
PatchDeck, video della Regia, battute di Gaia. Alla fine c'è un piano da guardare, con il controllo
della timeline fatto come se fosse già applicato: sulla timeline va solo con **Applica**, a DMX Master
solo con `⇪ TD`.

- Un reparto che non riesce si riprova una volta, poi gli altri vanno avanti. Senza scaletta, senza
  brani o senza Ollama ci si ferma: gli altri non avrebbero una base.
- Un reparto che non si può fare (DMX Master che non pubblica scene, nessuna scena laser, PatchDeck non
  collegato, nessun progetto aperto) si salta e la lista dice perché.
- **Ferma** aspetta la fine del passo in corso e tiene quello che c'è; **Riprendi** fa solo il resto,
  anche i reparti cancellati da "↻ Altri brani".
- Si può chiudere la finestra mentre lavora. Il piano resta nel browser (`tl.piano`), anche ricaricando
  la pagina, e vale solo per il progetto in cui è nato.
- **Applica** è bloccato in scena, con uno show in corso o con la timeline che va.

Gli stessi passi si possono fare uno alla volta ("Un passo alla volta"):

1. **Scaletta**: sezioni con nome, durata ed energia 0–100 (`generateOutline`). La scaletta si può
   correggere a mano prima del passo 2. `checkOutline` sistema quello che un modello piccolo sbaglia:
   energia dal nome della sezione (intro, drop, outro…), sezioni con solo un effetto unite alla
   precedente, durate scalate alla durata chiesta.
2. **Reparti**, a scelta: **luci**, **laser**, **PatchDeck**, **video motore**, **Gaia** via Ollama
   (`generateDept` + `checkDept`), **audio** scelto dal codice (`planAudio`). Ogni reparto si rigenera
   da solo.
   - `checkDept`: solo id che esistono (scene, chase, effetti, patch, clip del palco patchato); quello
     chiesto nella descrizione e dimenticato va sulle sezioni più forti; strobo solo con energia
     ≥ 70; al massimo 2–3 effetti a sezione; laser spento sotto energia 50; Gaia parla al massimo in
     metà delle sezioni, ≤ 16 parole.
   - `planAudio`: tracce della libreria con energia da LUFS/RMS e BPM, tonalità compatibili (Camelot),
     BPM metà/doppio; cambio traccia ai salti di energia ≥ 40, mai negli ultimi 45 s; sfumata a fine
     show.
   - Video (Regia): clip in loop e generatori scritti nel montaggio della Regia
     (`/api/show/regia-convert` con i cue; se c'è già, cambiano solo le clip dei canali 1 e 2).
3. **Applica** scrive le tracce (con copia di riserva: **Annulla** la rimette com'era); poi `⇪ TD` per
   mandare le luci a DMX Master.

Bridge: `GET /api/timeline-ai/models` (modelli di testo installati in Ollama),
`POST /api/timeline-ai {step: outline|lights|laser|patchdeck|video|gaia, ...}`. Ollama:
`STAGE_AI_OLLAMA` (default `http://127.0.0.1:11434`); modello: quello scelto nella finestra, altrimenti
`STAGE_AI_MODEL` se installato, altrimenti il migliore fra quelli installati (qwen2.5 14b → 7b → 3b,
llama3.1). Sulla touring c'è solo `qwen2.5:3b`: scaletta ~30 s, reparti ~45 s; con un modello più
grande (msi) da provare. In modalità show Ollama è spento, quindi la finestra dice che non è
raggiungibile. Test: `test/timeline-ai.test.js`, `test/timeline-prepare.test.js`, `test/demo-project.js`.

## Template

Da `⋯` → Template puoi aggiungere o sostituire pagine pronte:

| Template | Contenuto |
|---|---|
| Show completo | tutte le pagine qui sotto |
| Panoramica show | render del palco, ora, timecode, scene, timeline, master, blackout |
| Luci DMX | 12 scene con crossfade, chase, blackout, strobo, fade time, 8 fader di gruppo |
| Teste mobili | selezione delle teste identificate da TD, pan/tilt, colore, gobo, posizioni, dimmer, zoom, focus, follow/release e home |
| Regia | console luci: scene GO/BACK, palette per gruppo, posizioni teste, strobo e audio dei gruppi in versione compatta |
| Luci · colori singoli | tutte le luci della patch con il colore reale: palette e audio per luce o per gruppo |
| Audio · reattività | per gruppo: audio on/off, kick, sorgente A/B, minimo/massimo, soglia, preset |
| Laser | LaserCube: BLACKOUT, scene laser (template e SVG), modalità e ARM per cubo, zona di sicurezza, allineamento, stato |
| Timeline e clock | cue list a tempo, timecode 25 fps, countdown a fine show, GO/Back; la timeline `/show` segue DMX Master via MQTT/OSC quando disponibile |
| Design palco | pianta con patch DMX e quote, render, contenuti LED wall, blinder |
| Mixer live | fader con CC MIDI, meter, effetti, pad XY |

### Mappa indirizzi dello show

Il widget Palco simula il rig in locale ascoltando questi indirizzi, gli stessi che arrivano al tuo software luci (TouchDesigner, QLC+, Chamsys, grandMA via OSC…):

| Indirizzo | Argomenti | Effetto |
|---|---|---|
| `/dmx/scene` | indice | richiama la scena con crossfade |
| `/dmx/fade` | secondi | tempo di crossfade |
| `/dmx/master` | 0–1 | master generale |
| `/dmx/blackout`, `/dmx/strobe` | 0/1 | blackout, strobo generale |
| `/dmx/strobe/rate` | Hz | velocità strobo |
| `/dmx/chase` | indice | Off, Lento, Veloce, Rainbow, Random, Sound |
| `/dmx/group/front` `back` `mh` `ledbar` `ledwall` `haze` `blinder` | 0–1 | livello di gruppo |
| `/mh/select/heads` | elenco di UID/nome/unità | seleziona le teste identificate dal TD |
| `/mh/select` | elenco 0/1 nell’ordine pubblicato da TD | selezione per maschera (compatibilità) |
| `/mh/pantilt` | x y (−1…1) | pan/tilt delle teste selezionate |
| `/mh/color` | r g b | colore |
| `/mh/dimmer` `zoom` `focus` | 0–1 | parametri |
| `/mh/gobo`, `/mh/position`, `/mh/preset/recall` | indice | gobo, posizione, richiamo preset |
| `/mh/strobe`, `/mh/home` | 0/1 | strobo teste, reset |
| `/led/color`, `/led/mode`, `/led/bright` | r g b / indice / 0–1 | contenuto LED wall |

Il template **Teste mobili** popola la selezione con UID e nomi pubblicati da DMX Master (`heads_list` e ordine della programmer in `dmx_matrix`); se TD non è collegato, mostra l’attesa invece di presumere otto teste. Anche il vecchio selettore standard “MH 1–8” viene migrato preservando la maschera di selezione. La selezione manda `/mh/select/heads` con gli identificativi selezionati, come previsto dal contratto TD/Win-PD 23. Pan/tilt, colore, dimmer, gobo, posizioni, strobo, home, follow e release usano gli indirizzi OSC della tabella.

Il layout del palco include dimensioni in metri (larghezza, profondità, quota del piano e altezza truss) e aree configurabili per platea e FOH. Nella Pianta si possono posizionare le fixture; il Render ne segue le coordinate, le altezze e, per le teste mobili, il truss.

Ogni LED wall può usare il contenuto procedurale, un URL diretto HTTP(S) a un video MP4/H.264 o WebM compatibile col browser, oppure una sorgente **NDI** via il Video Service (`ops/video-gateway`, PoC funzionante dal 2026-10-16): scegli "NDI" come sorgente nell'editor, poi "Cerca sorgenti NDI" per trovare e inserire il nome esatto di una sorgente NDI reale sulla rete. L'anteprima è muta e la luminosità segue master/gruppo LED. Se il browser blocca l'avvio automatico (solo per URL), fai clic sul pannello Render per avviare o riprovare la preview; gli errori di formato/codec/connessione sono indicati sul Render. Pagine web, HLS non supportato dal browser, file locali e RTSP non sono ancora supportati dal Video Service. Le preview non devono diventare una dipendenza del controllo show — il servizio è isolato (processo e porta propri, nessun contatto con TD/DMX/laser). Sono supportate più LED wall nel layout, ciascuna con sorgente indipendente.

## Laser

I LaserCube WiFi (via cavo LAN, modalità LAN Client) sono comandati dal **laser gateway** su OPS (`ops/laser`, servizio `laser` dell'agent, device `laser-ops`): è l'unico mittente verso i cubi e fa tutta la sicurezza (zona, intensità massima, raggio fermo attenuato, buio se la sorgente tace, disarmo su blackout o broker perso, guardiano che spegne i cubi se il gateway muore). Dettagli e protocollo in [`ops/laser/README.md`](../ops/laser/README.md). La Plancia non manda mai punti ai cubi: manda comandi al gateway.

**Pagina Laser** (widget `laser`, aggiunta dopo Audio):
- **BLACKOUT LASER** sempre in alto: disarma subito tutti i cubi. Nel widget basso (compatto) restano blackout e Arma per cubo.
- Una scheda per cubo: stato (modello, firmware, batteria, temperatura, interlock), **modalità** e **ARMA** con conferma. Armare è sempre manuale: né le scene né la timeline accendono un cubo disarmato.
- Modalità: *Spento*, *Test* (cerchio di prova), *Scene* (scene interne del gateway), *PatchDeck* (contorni dell'uscita video) e *Yolo* (grafica proiettata su una superficie, mai il fascio sulle persone). DMX non è una sorgente: lo show laser passa dalle Scene (nota TD 51).
- **Master** e **Intensità massima**; **Zona di sicurezza** con anteprima (fuori dal rettangolo il fascio si spegne); **Allineamento** (dimensione, sposta, specchia, punti al secondo, nome, IP).
- **Contenuto**: per PatchDeck (e Yolo quando li pubblicherà) i parametri `laser_*` della sorgente, costruiti dalla sua matrice (`patchdeck_matrix.laser_params`). Un solo set, condiviso dai cubi in quella modalità.
- **Cerca cubi** (ping in broadcast) e **+ Cubo** con l'IP.

**Scene laser** (in cima alla pagina Laser; libreria `layout.laserScenes`, salvata nel progetto):
- 13 template animati: cerchio, quadrato, triangolo, stella, spirale, onda, Lissajous, tunnel, raggiera, cuore, infinito, scanner, griglia. **Template** rimette quelli mancanti.
- **+ Importa SVG**: il browser misura ogni forma (tracciati con archi, cerchi, rettangoli, gruppi trasformati) e la converte in linee normalizzate, con i colori del file. I testi vanno prima convertiti in tracciati.
- Tocca una scena per mandarla ai cubi scelti (Tutti o un cubo): passano in modalità Scene. **✎** apre l'editor con anteprima animata: colore (fisso, arcobaleno, palette, colori dell'SVG), rotazione, dimensione, pulsazione, orbita, scrittura progressiva e audio dal controller (meter dei gruppi di DMX Master, `dmx_rigs`), che muove dimensione o luminosità.
- Il gateway anima la scena a 30 fps (`ops/laser/laser_scene.py`); l'anteprima della Plancia usa la stessa matematica.

**Traccia LASER della timeline**: ogni cue sceglie per un cubo (o tutti) la sorgente e la scena, a strati come le scene luci (un campo "invariata" lascia com'era). La esegue il bridge (`laser-timeline.js`) quando la traccia è su TIMELINE.

**Laser nel Palco**: una fixture *Laser* si collega a un cubo (c1, c2…) dal suo editor. Il Render disegna i raggi e la figura **veri** dall'anteprima del gateway (`laser_preview`, circa 6 al secondo, solo mentre il cubo è in uscita); il punto d'uscita mostra lo stato (grigio spento, arancio armato, rosso in uscita) e la Pianta ne riporta cubo e stato. Senza cubo collegato resta un disegno di prova. Dall'editor si può armare o disarmare e aprire la pagina Laser.

Con più gateway visibili (per esempio OPS e touring) la Plancia usa quello i cui cubi rispondono.
