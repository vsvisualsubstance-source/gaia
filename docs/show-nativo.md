# Show nativo (gaia-show)

> 2/12/2026, prima parte. Scelta del 2/12: la Plancia web serve a **progettare** (cue, scene,
> sorgenti, mapping), lo show **dal vivo** si fa andare con le app native: Console Audio, Regia video
> e questa. Più avanti, una vista semplificata con le sole tracce video anche nella Regia video.

## Cosa è

Un programma a parte (`show-native/`, eseguibile `gaia-show.exe`, collegamento "Show" sul desktop)
per chi chiama lo show. Mostra la timeline dello show del progetto aperto nella Plancia, con tutte le
tracce, e la fa andare. Non modifica le cue: quelle si preparano nella Plancia.

- **Trasporto:** tempo grande (verde quando suona), durata, BPM, loop; **INIZIO** (salto a 0),
  **PLAY / PAUSA**, **STOP** (chiede conferma: un secondo tocco entro 3 s), **BACK**, **GO**.
  Toccando il righello si salta in quel punto.
- **Tracce:** LUCI, SEQUENZE, EFFETTI, TESTE MOV., VIDEO (PatchDeck), VIDEO MOTORE, AUDIO, LASER
  (e REGIA, il montaggio della Regia, se lo show ce l'ha: 12/12, docs/regia-standalone.md "Punto d'unione"),
  con i blocchi come nella Plancia (un blocco dura fino alla cue dopo, o fino al suo bordo destro).
  Il blocco in onda si accende; sotto il nome della traccia c'è cosa sta andando. Testina rossa.
- **LIVE / TIMELINE** per traccia, con conferma (secondo tocco):
  - LUCI: servizio `show_active` di DMX Master (come il pulsante della Plancia; tornando in
    TIMELINE DMX Master riapplica subito, senza fade, la scena del tempo corrente);
  - SEQUENZE, EFFETTI: mute di DMX Master (`show_mute_chases`, `show_mute_effects`): MUTO / TIMELINE;
  - REGIA: `regiaTimeline.active`; l'app manda al motore il montaggio e `vtl.follow` (TIMELINE =
    segue l'orologio dello show, LIVE = banco della Regia; di base LIVE);
  - TESTE MOV., VIDEO, VIDEO MOTORE, AUDIO, LASER: flag `active` della traccia nel progetto,
    mandato al bridge come modifica del layout condiviso: lo segue il bridge (che esegue quelle
    tracce) e lo vedono subito i tablet.
- **Colonna destra, due schede:**
  - **CUE TIMELINE:** le cue della traccia LUCI (l'elenco del GO), con quella in onda (la dice
    l'orologio) e quella dopo; doppio tocco su una cue = vai lì.
  - **SCENE** (2/12): la scaletta delle scene del progetto (`sceneSetlist` scelta nella Plancia,
    Scene GO → ☰ Scaletta; senza scaletta tutte le scene tranne le nascoste), come Scene GO della
    Plancia: la scena attiva (▶, la dice DMX Master), la PROSSIMA (tocco su una scena = la prepari),
    **GO SCENA** (la richiama e prepara quella dopo, in giro), **BACK** (quella prima dell'attiva),
    **Fade** 0 / 0,5 / 1 / 2 / 4 / 8 s. Scena e fade vanno a DMX Master in OSC (`/dmx/scene`,
    `/dmx/fade`) attraverso il bridge, come dalla Plancia. GO SCENA è diverso dal GO in alto (che
    va alla cue dopo della timeline).
- **Tasti:** Spazio play/pausa, Invio GO, Backspace BACK.
- In alto: progetto, collegamenti (Plancia, orologio con UDP o MQTT e nome del master, broker) e
  gli avvisi (comando non mandato perché il broker o la Plancia non sono collegati).

## Da dove prende i dati, dove manda i comandi

| cosa | da / verso |
|---|---|
| posizione dell'orologio | UDP 47810 dal master (motore audio, 50 al secondo, unicast e multicast 239.255.42.99); se tace da 2 s, `gaia/show/clock/state` su MQTT (solo se di adesso) |
| codice comune | crate `gaia-link`: `link.rs` (orologio, broker, bridge) e `timeline.rs` (tracce): li usa anche la vista SHOW della Regia video |
| codice dell'app | `engines/` motori dello show (senza interfaccia), `state.rs` stato, `view.rs` dai dati alle righe e ai testi (funzioni pure), `screen.rs` aggiornamento 30/s, `actions.rs` tasti, `main.rs` avvio |
| comandi all'orologio | MQTT `gaia/show/clock/command` `{action: toggle / stop / seek / go / back / cue, value}` (docs/show-clock.md) |
| tracce e cue | bridge della Plancia `ws://127.0.0.1:8080/`: `hello` (layout), poi `shared_patch` / `shared_update` |
| LIVE / TIMELINE delle tracce del progetto | `shared_patch` al bridge (`layout.set.<traccia>.active`) |
| scene | catalogo `gaia/devices/<DMX Master>/show_scenes` (`params.show_scene_catalog`), scena attiva da `params.show_active_scene` dello status; richiamo e fade: messaggio `osc` al bridge |
| LUCI, SEQUENZE, EFFETTI | `gaia/device/<DMX Master>/command` `{action: enable/disable, service}`; stato da `gaia/device/td-dmx-*/status` (`services`) |

DMX Master: tra le `td-dmx-*` vive (status da meno di 2 minuti) quella con più parametri, come la
Plancia (`plancia/dmx-master.js`).

## Avvio

```
target\release\gaia-show.exe [--bridge 127.0.0.1:8080] [--mqtt 127.0.0.1:11883] [--finestra]
```

- Parte ingrandita; `--finestra` = misura normale.
- Compilare: `cargo build --release -p gaia-show` (workspace Cargo in `C:\gaia`, eseguibile in `target\release`). Collegamento sul desktop:
  `ops/setup/console-shortcut.ps1`. Icona: `show-native/ui/make_icon.py`.

## Prove (2/12)

- Collegata al sistema vero solo in lettura: progetto t1, orologio in UDP da touring-audio, 3 cue
  luci con quella in onda e la dopo, tracce con blocchi e stato (luci, audio, laser in TIMELINE,
  video motore in LIVE). Prove automatiche delle tracce (`cargo test`).
- I comandi (play, GO, stop, LIVE/TIMELINE) non sono stati provati da qui: farebbero partire
  musica, luci e laser veri. Provati dall'utente il 2/12: funzionano.
- Scene (2/12): catalogo e scena attiva da DMX Master, tocco = PROSSIMA provato; GO SCENA, BACK e
  fade non provati da qui (cambiano le luci vere).

## Pacchetto show (3/12/2026, fase 1)

Lo show finito si esporta dalla Plancia e si carica dall'app Show, senza pagine web aperte.

- **Esporta:** Plancia → 📁 Progetti → **🎬 Esporta show**. La pagina costruisce la timeline per DMX
  Master (scene per nome, dal catalogo di TD) e manda il progetto al bridge (`POST /api/show/export`,
  `plancia/show-package.js`), che lo salva in `C:\gaia\shows\<nome>.gaiashow.json` (`GAIA_SHOWS` per
  un'altra cartella) con le anteprime delle scene luci e laser e l'elenco dei file usati (clip del
  motore video, brani e playlist dell'audio). Le playlist usate dalla traccia AUDIO viaggiano nel
  pacchetto. Scelta **con la copia dei file**: video, audio e analisi dei brani (con cue e hot cue) vanno
  in `<nome>-media/video`, `/audio`, `/analysis` accanto al pacchetto.
- **Da un altro PC (5/12/2026, `plancia/show-import.js`):** app Show → scheda **SHOW**:
  - **rete:** indirizzo del PC con la Plancia (es. `192.168.1.10`, porta 8080 se manca) → **ELENCO** →
    **IMPORTA**. Il bridge di questa macchina scarica dal bridge dell'altra (`GET /api/show/files`,
    `/api/show/media`, `/api/show/pkg`) prima i file e poi il pacchetto; i file già presenti con la
    stessa misura non si riscaricano, quindi dopo un'interruzione basta rilanciare;
  - **file:** **APRI FILE…** sceglie un `.gaiashow.json` (chiavetta, cartella condivisa); si copiano lui e
    la cartella `-media` accanto. Il percorso è di questa macchina: serve il bridge in locale;
  - avanzamento: `POST /api/show/import` (`{from, file}` o `{path}`) risponde subito; l'avanzamento è in
    `GET /api/show/import` e nel messaggio ws `show_import`. Poi **CARICA** come sempre.
- **Carica:** app Show → scheda **SHOW** → **CARICA** (`POST /api/show/load`). Il bridge apre il pacchetto
  come progetto `SHOW · <nome>` (il layout di prima resta in `plancia/data/layout-before-show.json`),
  manda la timeline a DMX Master (come ⇪ TD, senza controllo di rev) e da lì le tracce PatchDeck,
  laser, audio, motore video e teste le esegue lui, come sempre. Le clip che non ci sono su questa
  macchina ma sono nella copia accanto al pacchetto si riscrivono verso la copia; i file che mancano del
  tutto si segnalano. I brani che non ci sono si prendono dalla copia: l'analisi va nella cache di questa
  macchina con il percorso della copia (cue e hot cue se qui non ci sono). Le playlist che qui mancano si
  aggiungono, quelle con lo stesso id restano come sono. La cartella degli show entra una volta sola fra
  le cartelle video e musica (ne sono ammesse al massimo 20).
- **Show in corso:** il pacchetto caricato è uno slot a parte nel bridge (`data/show-run.json`, resta dopo
  un riavvio). Le timeline del bridge eseguono lui e l'app Show (e la vista SHOW della Regia) mostrano
  lui, qualunque progetto si apra nella Plancia per lavorarci; nella Plancia un'etichetta "🎬 In show"
  lo ricorda. Gli interruttori LIVE / TIMELINE dell'app Show cambiano lo show caricato
  (`/api/show/run/active`). **SCARICA** (app Show, o l'etichetta nella Plancia) torna a seguire il
  progetto aperto. Il pacchetto compare anche fra i progetti della Plancia (`SHOW · <nome>`), per
  ritoccarlo e riesportarlo.
- **Plancia agganciata o sganciata:** il bridge tiene l'impronta dello show (timeline per DMX Master e
  cue delle tracce, senza gli interruttori LIVE / TIMELINE; `showSig` in `show-package.js`, stesso
  codice nella pagina). Se il progetto aperto ha la stessa impronta la Plancia è **agganciata**, se no
  è **sganciata** e ⇪ TD è bloccato. Con uno show caricato l'orologio si comanda solo dall'app Show
  (trasporto della Plancia bloccato). Per portare le modifiche nello show: etichetta "🎬 In show" →
  **Aggiorna lo show con questo progetto** (riesporta con lo stesso nome e ricarica). Le modifiche al
  contenuto delle scene laser o delle teste non cambiano l'impronta (solo le cue).
  Da sganciata la timeline dello show della Plancia va **in prova**: non segue l'orologio dello show,
  play / stop / salti sono suoi, la testina, i widget e il Render si muovono, ma niente esce verso TD
  (`FIRE_DRY` in `fire()`, niente parametri DMX V8); gli interruttori LIVE / TIMELINE e i muti di DMX
  Master si usano dall'app Show.
- **Fase 2, motori nell'app Show (3/12/2026, in corso).** Con uno show caricato l'app Show esegue lei
  le tracce che sa eseguire e lo dice al bridge con un permesso (`POST /api/show/run/native
  {keys, ttl:10}`, rinnovato ogni 3 s): finché vale, il bridge non esegue quelle tracce; se l'app Show
  si chiude o si blocca, dopo al massimo 10 s il bridge riprende da solo (`native` in
  `/api/show/run` = tracce in mano all'app Show). Se il bridge non risponde, l'app Show legge lo show
  caricato da `plancia/data/show-run.json` (o `GAIA_SHOW_RUN`) e va avanti da sola. Scheda SHOW:
  interruttore **APP SHOW / BRIDGE** (`--motori-bridge` per partire col bridge).
  - **VIDEO MOTORE** (`src/engines/engine_video.rs`, da `engine-video-timeline.js`): clip a tempo al motore
    video (`tl.set`, `--engine ws://127.0.0.1:8791`), rimandate a ogni ricollegamento. Provato
    3/12: passaggio al permesso, motore riavviato senza bridge (clip rimandate dall'app Show), app
    Show chiusa (il bridge riprende).
  - **VIDEO PatchDeck** (`src/engines/patchdeck.rs`, da `video-timeline.js`, stessi test): stato a strati,
    dissolvenze con deck_mix, precarica 2 s sul deck nascosto, patch in errore, tabella delle patch
    retained (`gaia/show/video/cue_table`); comandi a `gaia/device/<--patchdeck, default
    td-pd-pc-win>/command`. Segue l'orologio dello show come l'app (UDP, poi MQTT) e va avanti in
    volano fino a 10 minuti se tace. Provato 3/12 con broker e PatchDeck finti: passaggio dal bridge
    (stato completo all'arrivo, bridge zitto) e ritorno al bridge 11 s dopo la chiusura dell'app.
  - **LASER** (`src/engines/laser.rs`, da `laser-timeline.js` e `laser-compose.js`, stessi test): stato per
    cubo a strati, al gateway (`--laser`, default laser-ops) prima la scena (composte con le scene
    dentro, preset master come `render`) poi la modalità; cubi dallo status del gateway. ARMARE resta
    manuale. Provato 3/12 con broker e gateway finti: passaggio e ritorno al bridge.
  - **TESTE** (`src/engines/heads.rs`, da `src/63-head-motion.js` e `head-motion-engine.js`, stessi test): solo
    con `headTimeline.engine = 'ops'` (col motore DMX Master la traccia è nella show_timeline di TD).
    All'avvio di una scena `/mh/select/all` e, se la scena lo dice, `heads_speed` via MQTT; poi
    `/mh/pantilt [x, y]` della testa 0 a ogni giro (30 al secondo) quando cambia. L'OSC va diretto in
    UDP alla DMX Master accesa (IP dal suo status, 127.0.0.1 se è questa macchina; porta `--osc-port`,
    default 7020), senza passare dal bridge. La prova dal vivo dalla Plancia resta del bridge, che con
    il permesso dell'app Show non esegue la traccia (stato `native`). Provato 3/12 con broker, orologio
    e DMX Master finti: passaggio e ritorno al bridge 10 s dopo la chiusura dell'app, con la scena che
    riparte.
  - **AUDIO** (`src/engines/audio.rs`, da `audio-timeline.js`, stessi test): cue brano/playlist/stop in
    segmenti sui deck A e B; 10 volte al secondo confronta cosa dovrebbe suonare con lo stato del
    motore gaia-audio (`--audio`, default ws://127.0.0.1:8790) e corregge (carica, riposiziona,
    play/pausa, fader, tempo naturale, crossfader al centro). Durate e playlist dalla cache
    dell'analisi (`--audio-cache`, default `audio-engine/cache` sopra l'eseguibile), lette solo per i
    brani dello show. Provato 3/12 con il motore audio di prova (porta 8798, `--no-audio`) e un
    orologio finto: l'app Show prende la traccia a metà brano, fa la dissolvenza A→B, e 10 s dopo la
    sua chiusura il bridge riprende riallineando i deck.
- Il chase non serve allo show: la traccia CHASE va nella show_timeline di TD (pacchetto) e la
  esegue DMX Master. `chase-engine.js` nel bridge e' solo il chase dal vivo dal tablet.
- Prove: `GAIA_CLOCK_UDP=off` fa seguire all'app Show solo l'orologio via MQTT (un orologio finto
  su un broker di prova).

## Ableton Link (11/12/2026)

Il pulsante **LINK** accanto a GO mette l'orologio dello show nella sessione Link della rete
(Ableton Live, Resolume, TouchDesigner, la Regia Standalone...). Sotto il pulsante si vedono i
peer, il tempo della sessione e la battuta. Lo fa un thread dell'app (`src/ableton.rs`), che lega
la sessione Link all'orologio (gaia-audio `--clock`, comandi via MQTT):

- start da un altro → PLAY dell'orologio quando parte la sessione;
- stop da un altro → PAUSA dell'orologio: lo show resta dov'è;
- l'orologio parte o si ferma da qualunque parte (Show, Plancia, TD) → la sessione fa lo stesso;
- PLAY dell'app Show (pulsante o Spazio) con altri collegati → la sessione parte e l'orologio
  con lei al prossimo inizio di battuta (4/4). Da soli si parte subito; PLAY durante l'attesa la
  annulla;
- il BPM dello show diventa il tempo della sessione quando cambia. Lo show è scritto in secondi
  e non si stira sul tempo degli altri: è lo show che dà il tempo.

L'app Show deve essere aperta: Link vive lì, non nel motore audio. Acceso o spento resta in
`%LOCALAPPDATA%\GaiaShow\show-app.json`. Il Setup aggiunge la regola del firewall per
gaia-show.exe, che serve per Link e per l'orologio in UDP da un altro PC. Per compilare serve
CMake: `.cargo/config.toml` punta a quello dei Build Tools di Visual Studio, che c'è anche su OPS.

Prova (11/12/2026): broker privato, gaia-audio di prova con `--no-audio --clock-udp none`, un peer
Link di prova. Start/stop in tutte e due le direzioni sono corretti; PLAY dalla Show parte
esattamente a inizio battuta (battuta 16,0); il BPM 100 dello show arriva alla sessione.

Licenza: Ableton Link è GPL 2 o successiva; per distribuire un'app chiusa fuori casa serve la
licenza di Ableton (vedi `docs/regia-standalone.md`).

Il chase sta ancora nel bridge, che non è in Link: prende il BPM che gli dà la Plancia (`play` / `tempo`), come prima.

## Da fare

- tracce nascoste o mostrate come nella Plancia; zoom della timeline per show lunghi.
- chase dal vivo senza Plancia: `chase-engine.js` (53 righe, `/dmx/fade` + `/dmx/scene` a ogni step,
  indice dal catalogo show_scenes) in un'app nativa, probabilmente la Regia: elenco chase, play/stop,
  BPM/TAP.
