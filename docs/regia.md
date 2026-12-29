# Regia video (web)

> **Stato al 28/12/2026.** La Regia web (`plancia/regia/index.html`) è attiva e vive in tre modi:
>
> 1. **Sul sito, da sola** (dal 23/12): `node plancia/regia/build-web.js` scrive
>    `dist/avtools/regia/private/` (`regia.html`, `fonts/`), da pubblicare via FTP così
>    com'è. Niente bridge e niente motore: file locali, set salvati su disco, generatori nel browser.
>    Questa `regia.html` ha i Tessuti dentro il file e funziona anche con un doppio clic.
> 2. **Servita dal bridge** (`http://<macchina>:8080/regia/`): in più cartella video, NDI,
>    orologio dello show e, se c'è, il **motore video** (WS `/video-engine` del bridge → gaia-video
>    :8791). Con il motore collegato il video vero lo fa il motore, la pagina comanda e mostra.
> 3. **Aperta come file** (`file://`): come la versione originale, senza le tre cose del punto 2.
>
> La pagina si accorge del bridge chiedendo `GET /api/video/library` (JSON con `ok` e `files`);
> `?standalone` la forza da sola anche sotto il bridge. Ogni chiamata al bridge o al motore passa da
> `onBridge` / `ENG.st`: una funzione nuova deve funzionare anche senza.
>
> È la **v66 di Nicola (29/12) + lo strato Gaia** (motore, NDI, libreria, orologio dello show), unite con un
> merge a tre vie sulla base della v56. La Regia di Gaia Show resta quella nativa
> (`gaia-regia`, `docs/regia-standalone.md`); questa è la stessa idea nel browser e il riferimento
> dell'interfaccia.
>
> **Non si modifica `index.html`:** si costruisce da `plancia/regia/src/` con `node plancia/regia/build.js`
> (vedi "File della pagina"; `npm test` controlla che sia aggiornata).

Regia è il mixer video nel browser fatto da Nicola: canali, bus A/B, effetti, scene, scaletta con GO,
timeline, uscite mappate sui proiettori, registrazione, annulla/ripeti.

## Generatori

| Generatore | Dove gira |
|---|---|
| Plasma, Tunnel, Barre, Particelle, Rumore, Gradiente, Griglia, Test card, Colore, Nero, Strobo | nel browser (shader); con il motore, nel motore |
| Testo | canvas nel browser; con il motore, mandato come sorgente `canvas:` |
| Spectra (analisi audio, 11 viste) | nel browser dall'audio della pagina; con il motore lo disegna il motore (`spectra.rs`, `ch.set {spx}`) |
| **Tessuto** (`tes_v8`) | nella pagina; con il motore lo disegna il motore (`tessuto.rs`, pannello parametri, `ch.set {tes}`, valori in `ch.etes`) |
| **Gli altri 20 Tessuti** (`tes_*`: Griglie, Processi, Dati, Spectra, Cellule, Lava, Curve, Rette, Tavole, Veli, Testi, Rilievo, Creste, Corde, Blob, Fluido, Cristalli, Plexus, Wireframe, Micelio) | nella pagina, compressi nel blocco `tesdata`; con il motore il fotogramma va come sorgente `canvas:` |

**Novità della v66** (29/12/2026), portate lo stesso giorno nel motore video, in Regia App e nella Standalone:

| Cosa | Nel motore e nelle app |
|---|---|
| Tre Tessuti nuovi: Griglie, Processi, Dati | `griglie.rs`, `processi.rs`, `dati.rs` (coda comune in `trio.rs`), una pagina ciascuno nelle app. Questa pagina, col motore, manda ancora il suo disegno come `canvas:` |
| Wireframe: pesce San Pietro, polpo, cavalluccio, medusa che nuotano | anche nel motore, forme 8-11 (`data/mari.bin`). `nuoto` sta in mezzo ai bersagli dell'audio: nei set di prima quelli dopo slittano di uno |
| Tavole ridotto a PCB, città e città a volo d'uccello | "Tessuto PCB e città"; il motore tiene anche le forme della v56, per i set di prima |
| "Limite dei bianchi" in Cellule, Creste, Lava, Micelio, Veli | anche nel motore (`lim`) |
| Palette nei casuali: miste, predefinite, casuali, ferme, una per tutti i layer | anche nella griglia VJ delle app e nel pannello del Tessuto (`regia-native/src/tinte.rs`) |
| Master: "Bianchi in colore", Shift Glitch rifatto sui valori di Resolume | anche nel motore (`programma.rs`, `docs/motore-video.md`) |

Gli altri dodici Tessuti sono identici alla v56. I set salvati prima passano al nuovo Shift Glitch da soli.

**Dalla v56 i generatori-pagina di `gen/` non si usano più** (`PAGEGEN` e la sua descrizione qui sotto valgono come
storia): la cartella resta come riferimento per i generatori del motore. I set di prima si aprono lo stesso:
`nomiVecchi` (`src/gaia.js`) converte nomi e valori, anche quelli salvati da Regia App e Standalone; il contrario
lo fa `gaia_link::regia::da_v56` (`docs/regia-standalone.md`). Linee è diventata Curve + Rette: la forma "Piani a
griglia" si apre come "Nastro d'onda".

Le pagine sono quelle consegnate da Mauro il 24/12 (TD4Gaia `docs/regia/`, spiegate in `docs/REGIA.md`).
La Regia nativa usa invece i generatori del motore, riscritti uno per uno dalle stesse pagine (finiti il 26/12):

| Generatore | Pagina web | Motore (Regia nativa) |
|---|---|---|
| Tessuto | v8 | v8 (`tessuto.rs`), senza lo snare e senza i comandi a tempo |
| Lava | v3 | v3 (`lava.rs`: il disegno è lo stesso della v2, la v3 aggiunge solo la cronologia dei casuali) |
| Corde | "Tessuto Corde", nuova (i preset vecchi non passano) | "Tessuto Corde" (`corde2.rs`, sorgente `corde2`) e, a parte, le "Corde cinetiche" di prima (`corde.rs`, sorgente `corde`) |
| Creste | "Tessuto Creste", **un altro strumento** | "Tessuto Creste" (`creste2.rs`, sorgente `creste2`) e, a parte, le "Creste" di prima (`creste.rs`, sorgente `creste`) |
| Rilievo | "Tessuto Rilievo" | "Tessuto Rilievo" (`rilievo.rs`, sorgente `rilievo`) |
| Cellule | v2 | v2 (`cellule.rs`) |
| Testi | v2 | v2 (`testi.rs`, `lettere.rs`) |
| Veli | v3 | v3 (`veli.rs`) |
| Linee | "Tessuto Linee" | "Tessuto Linee" (`linee.rs`, sorgente `linee`) |

I **generatori-pagina** (`PAGEGEN` nel codice) sono le pagine HTML di Nicola copiate senza modifiche in
`plancia/regia/gen/`. La Regia le carica in un iframe fuori schermo a 1280×720 e a ogni fotogramma
copia nel canale il loro canvas più grande; "Controlli" mostra la pagina stessa, in scala, davanti.
**Un generatore-pagina nuovo** = il file in `gen/<chiave>.html`, una voce in `GENS` (`src/regia.html`), una in
`PAGEGEN` e una in `GEN` (`src/gaia.js`), poi `node plancia/regia/build.js`. Il resto chiede a `pgIspeziona` e
`pgTela`, che si ricavano da `PAGEGEN`.

**Pagine dentro `regia.html`** (solo la versione per il sito, le mette `build-web.js`): da cartella locale Chrome
dà a ogni file un'origine opaca, `contentDocument` di un iframe con `src` torna null e il canale resta nero senza
errori; con `srcdoc` l'iframe eredita l'origine della Regia. Sono in base64 a righe da 120 caratteri perché il
filtro HTML dell'hosting mozza le righe oltre 1 MiB, e stanno subito dopo `<body>` perché i primi fotogrammi
partono mentre la pagina si legge ancora. Senza i blocchi la Regia ripiega su `src`.

## Storia

> **17/11: in pausa** (superato il 30/11 dal motore video nativo e il 22/12 dalla v15). Allora il
> video dello show restava sui motori nativi (PatchDeck/TouchDesigner, Resolume): un'uscita video da
> browser ha limiti da show (uscite legate alla finestra di controllo, niente HAP, nessuna sincronia
> garantita). Da qui è nato `gaia-video` (`docs/motore-video.md`). Le sezioni qui sotto descrivono lo
> strato Gaia della pagina e valgono ancora.

- **Dove sta:** `plancia/regia/index.html`.
- **Chi la serve:** il bridge della Plancia, oppure un qualsiasi server statico (versione per il sito).
- **Che rapporto ha con la Plancia:** non fa parte del bundle della Plancia, che resta il pannello di comando.

## Aprirla

Si apre da `http://<macchina>:8080/regia/`, per esempio `http://192.168.1.240:8080/regia/` su OPS.

Aperta così ha la cartella video, l'orologio dello show e NDI. Aperta come file (`file://`) funziona come la versione originale, senza queste tre cose.

## File della pagina (23/12/2026)

`plancia/regia/index.html` resta un file solo (lo servono il bridge e il sito, e il player esportato
copia la pagina stessa), ma si costruisce da `plancia/regia/src/` con `node plancia/regia/build.js`:

| File | Cosa |
|---|---|
| `src/regia.html` | la v66 di Nicola con i piccoli agganci di Gaia (55 punti, ~100 righe: una sorgente in più in un menu, un `if(S.eng.on)` in una funzione...) e 4 segnaposto `/*@gaia nome*/` |
| `src/gaia.js` | i blocchi JS di Gaia, sezioni `//@@ nome`: `vecchi` (set di prima della v56), `tessuto`, `gaia` (cartella video, NDI, motore, orologio dello show) |
| `src/gaia.css` | i blocchi CSS di Gaia: `css-modal` |
| `src/v66-arrivata.html` | la v66 com'è arrivata dal Mac (29/12), già con gli innesti Gaia: la base per unire la prossima |

Il build è testo per testo: ogni segnaposto (una riga intera) diventa la sua sezione, nello stesso
`<script>`; `--check` esce con 1 se `index.html` non è quella di `src/` (`test/regia-build.test.js`).

**Nuova versione di Nicola** (es. `v67.html`, come arriva dal Mac, già con gli innesti):

```
cd plancia/regia/src
git merge-file -p regia.html v66-arrivata.html v67.html > regia.new.html   # conflitti: titolo, font, blocchi già in gaia.js (vale il nostro)
# risolti i conflitti: regia.new.html -> regia.html, v67.html -> v67-arrivata.html (nuova base)
node ../build.js
```

Gli agganci si vedono con `git diff --no-index src/v66-arrivata.html src/regia.html`.

## Sorgenti

| Sorgente | Come arriva |
|---|---|
| Generatori, testo | nel browser, come prima |
| File dalla cartella video | il bridge li serve da `VIDEO_DIR`, di default `C:\gaia\media\video`, sottocartelle comprese |
| File scelti a mano | selettore del browser o trascinamento sul canale, come prima |
| Webcam, schede di acquisizione | `getUserMedia`, come prima |
| NDI | gateway NDI → WebRTC su OPS (`video-gateway/video_gateway.py`, porta 8788) con il profilo `program` (1280×720, banda NDI piena) |
| RTSP | da fare: stesso gateway, convertito in WebRTC come l'NDI |

### Cartella video

- **Endpoint del bridge:**
  - `GET /api/video/library` restituisce l'elenco dei file;
  - `GET /media/video/<percorso>` restituisce il file, anche a pezzi (Range), così il browser salta nel video senza scaricarlo tutto;
  - i percorsi fuori dalla cartella non passano.
- **Formati:** video H.264 in mp4 oppure webm, e immagini.
  - ProRes, HAP e HEVC il browser di solito non li decodifica. Vanno convertiti prima con ffmpeg.
  - La conversione nel browser (ffmpeg.wasm) scarica circa 30 MB da internet al primo uso, quindi in show non si conta su quella.
- **Come si usa:**
  - **Scaletta:** pulsante "Cartella video".
  - **Timeline:** pulsante "+ Dalla cartella".
  - **Sorgente del canale:** voce "Dalla cartella video…".
  - Ogni file si può mandare nel canale selezionato, in un nuovo cue oppure come clip sulla traccia del canale, al cursore.
- **File ritrovati per nome.** Cue e clip ricordano il file con il nome (`m:<nome>`).
  - Se il file non è caricato, Regia lo prende dalla cartella quando il percorso o il nome del file coincidono.
  - Lo fa all'apertura, ogni 30 s se manca qualcosa, e con "Ricarica file mancanti".
  - Così uno show preparato su OPS si riapre sulla touring con gli stessi file nella stessa cartella.
- **Cartelle in più e dischi esterni (3/12/2026).** In cima alla finestra "Cartella video":
  - le **cartelle in più** (dischi esterni o altre cartelle della macchina della Plancia), ognuna con
    lo stato (quanti file, o "disco staccato") e **Togli**; il percorso si scrive o si sceglie con
    **Sfoglia dischi…** (dischi e cartelle, ↑ Su, "Aggiungi questa cartella alla libreria");
  - i loro file compaiono nell'elenco col nome della cartella e hanno come percorso quello completo
    (`E:/Clip/a.mp4`): il bridge li serve solo se stanno in una cartella scelta, il motore video li
    apre così (`m:E:/...`). Sono le stesse cartelle della Regia nativa;
  - su ogni cartella **+ tutte in CHn**: carica tutte le sue clip nel canale selezionato, poi si
    scelgono dal canale.
  - Endpoint: `POST /api/video/roots {roots:[{path, name}]}` (salvate in `plancia/data/video-roots.json`),
    `GET /api/fs/browse?path=` (dischi, sottocartelle e video di una cartella, solo nomi);
    `/api/video/library` ha anche `roots: [{path, name, online, count}]`.

### NDI

- **Scelta della sorgente:**
  - "NDI…" nella sorgente del canale elenca le sorgenti del gateway;
  - nei cue le sorgenti NDI compaiono nel gruppo "NDI";
  - nelle clip della timeline la sorgente si scrive `ndi:<nome>`.
- **Indirizzo del gateway:** di default `http://<host della pagina>:8788`. Si cambia dalla finestra NDI e resta salvato (`ndiUrl`).
- **Ricollegamento:** il canale ricorda la sorgente NDI (`S.ch[i].ndi`). Regia si ricollega da sola all'apertura, se il collegamento cade o se non arrivano fotogrammi per 4 s. Il gateway, se la sorgente sparisce o tace per 5 s, ricrea il ricevitore NDI e scrive nel log i fps ricevuti ogni minuto.
- **Profili del gateway:**
  - `preview` resta quello dei tablet (640×360, banda minima);
  - `program` è quello di Regia.

## Orologio dello show

L'opzione **Orologio show** nella barra della timeline fa seguire alla timeline `gaia/show/clock/state` (vedi [show-clock.md](show-clock.md)). Funziona come i follower del bridge:

- **Stato valido:** conta solo uno stato vivo, cioè due `seq` diversi dallo stesso master. Lo stato rimasto nel broker da solo non muove niente.
- **Cosa arriva dal master:** posizione, play e pausa, e BPM. I video si riallineano quando lo scarto supera 0,3 s. Le cue di scena della timeline scattano quando la posizione le passa.
- **Master muto:** si continua a contare dall'ultima posizione (volano) fino a 10 min, e l'etichetta mostra "volano".
- **Comandi locali:** finché è attiva, play e stop della timeline di Regia non fanno nulla. Lo show si comanda dalla Plancia. Togliendo l'opzione la timeline torna al banco.
- **Prove:** per provare senza toccare l'orologio vero si apre `/regia/?clock=<topic di prova>`. È quello che fa `plancia/test/regia-smoke.js`.

## Da fare

1. **RTSP:** passa dal gateway.
2. **Tessuto senza motore:** "Immagine tua" fra le texture manca anche nel motore.
3. **Prestazioni:** provare i generatori-pagina su tablet e iGPU (sono pagine WebGL intere).
4. Fatti: stato nel progetto (set del progetto, `data/regia/<id>.regia.json`, via la Regia nativa);
   destinazione video dalla Plancia (corsie REGIA); audio reattivo dal motore (Spectra, Tessuto).

## Prova

```
node plancia/test/regia-smoke.js [video.mp4]
```

Versione per il sito: `node plancia/regia/build-web.js`, poi un server statico qualsiasi sulla
cartella `dist/avtools/regia/private/` (per esempio `npx http-server`), e aprire `regia.html`: la
console del browser non deve avere errori e i nove generatori-pagina devono disegnare. Va provata anche con un doppio clic, da cartella.

Avvia un bridge di prova con una cartella video temporanea e Regia in Edge headless. Controlla font, cartella, Range, file nel canale, cue ripresi per nome, clip in timeline, orologio sul topic di prova e NDI con il gateway assente.
