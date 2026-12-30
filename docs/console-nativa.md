# Console Audio nativa (`gaia-console`, Slint)

> 1/12/2026, pilota. È la prima interfaccia nativa: si sceglie Slint qui e poi si usa anche per la
> Regia video (docs/motore-video.md, fase 5).

## Cosa è

Un programma a parte (`console-native/`, eseguibile `gaia-console.exe`) che comanda il motore audio,
come fa la Console della Plancia nel browser.

- **Non suona niente.** Se si chiude o si blocca, la musica continua: il motore audio è un altro
  processo.
- **Si collega direttamente al motore** (`ws://127.0.0.1:8790`), senza passare dal bridge della
  Plancia. Funziona anche con il bridge spento.
- **Si può usare insieme alla Plancia:** il motore accetta più client e manda lo stesso stato a tutti.
- **Si ricollega da solo** ogni 2 s se il motore si riavvia.
- **Bridge della Plancia** (`ws://127.0.0.1:8080/`, `--bridge URL`, `off` = senza): brani
  suonati, playlist, analisi e cartelle musica. Con il bridge la libreria arriva da
  `/api/audio/library` (comprende le cartelle musica in più e quelle scollegate); senza, dalla
  cache del motore. Deck e mixer non ne hanno bisogno.

## Cosa c'è nel pilota

- **Dettaglio dei due deck in alto** (1/12), lungo e basso per tutta la larghezza, A sopra e B sotto:
  - scorre a 60 fotogrammi al secondo: tra un aggiornamento del motore e l'altro (15 al secondo) la
    posizione si stima dalla velocità del deck;
  - tre bande come nella Plancia: basse blu, medie arancio, alte bianche; il già suonato è più scuro;
  - griglia dei battiti con la battuta più marcata, rossa se il motore la segna come incerta;
  - cue (triangolo rosso) e hot cue (verdi) in alto, testina al centro col colore del deck;
  - **asse a tempo vero:** lo zoom dice i secondi reali visibili, e la traccia scorre alla sua
    velocità (secondi di traccia = secondi veri × velocità del deck). Due deck in SYNC hanno i
    battiti allo stesso passo anche con BPM originali diversi. Prima si mostravano i secondi di
    traccia e due deck sincronizzati sembravano scorrere a velocità diverse;
  - **trascinare** sposta la traccia sotto la testina, per metterla in battuta (scrub, come la
    Plancia: a sinistra = avanti); la rotella scorre la traccia a deck fermo, Ctrl+rotella = zoom;
  - **tacche azzurre in basso:** i battiti dell'altro deck in onda portati su questa traccia; a fase
    giusta coincidono con le linee della griglia;
  - posizione mostrata smorzata: avanza alla velocità del deck e corregge piano lo scarto dagli
    stati del motore, senza scatti;
  - zoom da 1 a 32 secondi visibili: pulsanti + e −, Ctrl+rotella;
  - bordo colorato sul deck MASTER.
- **Due deck:**
  - titolo e artista;
  - BPM a tempo attuale e MASTER;
  - striscia della traccia intera: un tocco salta lì; segni del cue (rosso) e degli hot cue (verde);
    **griglia** con il passo scelto dallo spazio, ogni battuta (4 battiti) se le righe stanno
    larghe almeno ~6 px, altrimenti ogni frase (16, 32, 64 battiti). Ogni 4 passi la riga è più
    chiara; rossa se la griglia è incerta;
  - tempo trascorso e mancante, rosso negli ultimi 30 s;
  - **misuratore di fase** come la Plancia: 4 battiti della battuta (rosso = battuta sfasata
    rispetto all'altro deck), lancetta dello scarto in ms (verde entro 2, ambra entro 8), valore;
  - CUE (tenuto premuto, come sui CDJ), PLAY/PAUSA, |◀ ▶| (punto precedente/successivo), SNAP,
    SYNC, MASTER, KEY, GRID;
  - 8 hot cue: tocco = salva (vuoto) o salta (pieno); tenuto 0,6 s = cancella;
  - INGRESSO e USCITA (`points.rs`, [mappa-brani.md](mappa-brani.md)): stessi gesti degli hot cue; sulla traccia intera anche le sezioni del brano. Serve il bridge della Plancia;
  - **GRID** al posto degli hot cue: 1 QUI, −5ms, +5ms, ÷2, ×2, campo BPM, TAP (6 colpi), RIAN.
    Nel campo: un numero e Invio = BPM esatto; una gamma come `60-100` e Invio = rianalisi del brano
    cercando i BPM solo lì (dub letto al doppio, ecc.). RIAN. = rianalisi con la gamma normale;
  - tempo: fader, **nudge ‹‹ ››** tenuto (più lento/più veloce finché si tiene), percentuale;
  - **fase fine ‹ ›:** 1 ms a tocco, tenuto ripete; FINE mostra il valore, tocco = 0;
    escursione del tempo ±8/16/50 %.
- **Mixer:**
  - **A e B:** GAIN, HI, MID, LOW, FILTRO, fader, meter prima del fader, 🎧;
  - **M:** MASTER, CUE·MIX, CUE·VOL, meter L/R, limitatore;
  - **V:** l'audio NDI dal motore video, con fader e ON/OFF; c'è solo se il motore ha l'ingresso;
  - crossfader.
- **Libreria:**
  - tutte le tracce analizzate, con ricerca per parole (titolo, artista, cartella);
  - filtro per cartella e ordine per titolo, artista, cartella, BPM o durata (tocco
    sull'intestazione; di nuovo = al contrario);
  - **brani suonati** (dal bridge della Plancia: almeno 30 s in onda), con ✓ e titolo più scuro;
    "✓ N suonati" li nasconde e li rimostra, "Nuova sessione" li azzera (secondo tocco entro 3 s
    per confermare). Senza bridge questi due pulsanti restano spenti;
  - brani caricati con la lettera del deck e una barra del suo colore;
  - BPM in verde se è vicino a quello del master (entro il 6 %, anche a metà o al doppio);
  - pulsanti A e B per caricare, ＋ per aggiungere alla playlist scelta.
- **Playlist** (pulsante PLAYLIST; le stesse della Plancia, salvate dal bridge):
  - la tendina a sinistra sceglie tutta la libreria o una playlist; una playlist si mostra nel suo
    ordine, con ▲ ▼ × su ogni brano;
  - nel pannello: nome, **Nuova** (vuota) o **Dalla cartella** (la cartella del filtro, comprese le
    sottocartelle, nell'ordine dei file), destinazione del ＋;
  - sulla playlist mostrata: Rinomina (col nome scritto nel campo), Duplica, Aggiorna (brani nuovi
    della sua cartella in fondo), Svuota ed Elimina, questi due con conferma.
- **Analisi** (pulsante ANALISI; la fa il bridge con `gaia-audio analyze`, a priorità bassa):
  - cartelle musica con quanti brani sono analizzati; **Nuovi** = solo quelli nuovi o cambiati,
    **Da capo** = tutti (con conferma); **Analizza "cartella"** per quella del filtro;
  - avanzamento nel pulsante (ANALISI n/tot) e nel pannello, **Ferma**; a fine analisi la libreria
    si rilegge;
  - **cartelle musica in più** (disco USB, altro disco): percorso scritto, oppure **Sfoglia…**
    (dischi e cartelle dal bridge, `/api/audio/dirs`: tocco = entra, ↑ Su, "Aggiungi questa"),
    poi l'analisi parte subito. Togli con conferma (i file non si toccano);
  - **RIAN.** nel pannello GRID di un deck rianalizza quel brano (BPM e griglia da capo).
- **Barra in alto:**
  - **LIVE / PLAYLIST / TIMELINE**, cioè chi comanda i deck, come nella Plancia:
    - LIVE: a mano; se l'autoplay era acceso lo ferma, sfumando il brano in onda;
    - PLAYLIST: apre il pannello AUTOPLAY, con sorgente (la playlist mostrata o tutta la
      libreria), in ordine o a caso, dissolvenza (taglio, 4, 8, 12, 20 s), Avvia, Prossimo, Ferma;
      il testo dice cosa è in onda e cosa viene dopo;
    - TIMELINE: acceso quando la traccia AUDIO dello show comanda. Si accende da qui toccando
      TIMELINE due volte entro 3 s (il secondo tocco conferma, come la domanda della Plancia: il
      mix a mano viene sostituito); con la timeline accesa, LIVE due volte la spegne. La console
      manda al bridge la modifica del layout condiviso (`shared_patch` di `layout.audioTimeline`
      con `active` cambiato), come la Plancia; la traccia la segue da `hello`, `shared_update` e
      `shared_patch`. Senza traccia AUDIO nella timeline lo dice (si crea dalla Plancia);
  - **VBAN ON/OFF**: la copia del mix in rete, col livello (`net.vban`);
  - **LUCI ← CONSOLE/RETE**: la sorgente delle luci (`lights.source`); verde se la rete è viva,
    rosso se è scelta la rete ma è muta (le luci prendono la Console);
  - **SCHEDE**: master, cuffia e copia per le luci del motore (`out.list` / `out.set`).
    "Applica" chiede conferma, perché il suono si ferma un attimo, e avvisa se le luci non vanno
    su un cavo virtuale.
  - Stato e messaggi hanno la stessa larghezza: i pulsanti in mezzo non si spostano quando cambia
    il testo.
- **Messaggi:** in alto a destra, verdi (si cancellano dopo 6 s) o rossi per gli errori (dopo 8 s).
- **Barra in alto:** collegamento, scheda d'uscita, ultimo errore del motore (sparisce dopo 8 s).

## Controlli pensati per il touch

- Manopole e fader **si trascinano dal punto toccato**, in modo relativo: toccare non fa saltare il
  valore.
- **Doppio tocco** = valore di casa (EQ e filtro al centro, gain 1, fader V a 0,8).
- Mentre il dito trascina si vede il suo valore; quando lo si lascia, quello che conferma il motore.
  Così due interfacce aperte insieme non si contraddicono.

## Da dove prende i dati

- **Stato:** messaggi `audio_state` del motore (15 al secondo).
- **Comandi:** gli stessi della Plancia (`deck.play`, `deck.cue_down`/`cue_up`, `deck.seek`,
  `deck.hotcue`, `deck.tempo`, `deck.sync`, `deck.load`, `mix.set`...). Vedi docs/console-audio.md.
- **Titoli, durata, BPM e forma d'onda:** dalla cache delle analisi del motore (`<id>.json`), sulla
  stessa macchina. I titoli si puliscono come nella Plancia (`plancia/audio-lib.js`):
  - tag ID3v1 tagliato a 30 caratteri → vale il nome del file;
  - firma del sito tolta;
  - "Artista - Titolo" diviso in artista e titolo.
- La forma d'onda allarga la fascia fra il punto più basso e il più alto del brano: i brani
  masterizzati stanno quasi sempre al massimo e altrimenti sarebbe un blocco pieno.

## Codice (3/12)

`console-native/src/`, un file per parte; i moduli si vedono fra loro con `use crate::*`.

| File | Cosa |
|---|---|
| `main.rs` | argomenti, finestra, collegamenti, timer del frame |
| `engine.rs` | collegamento al motore audio (ws), si ricollega da solo |
| `view.rs` | dallo stato del motore ai dati dei deck e dei canali (nel thread del collegamento) |
| `points.rs` | sezioni del brano, Ingresso e Uscita (dal bridge) |
| `decks.rs` | disegno dei deck a 60 fps, hot cue, `apply` dello stato sull'interfaccia |
| `mode.rs` | LIVE / autoplay / timeline AUDIO, schede del motore |
| `lib_ui.rs` | libreria, filtri, playlist, lista mostrata |
| `bridge.rs` | collegamento al bridge della Plancia (libreria, playlist, analisi, cartelle) |
| `common.rs` | immagini, avvisi, timer con nome |
| `actions_deck.rs` | tasti dei deck e del mixer |
| `actions_lib.rs` | tasti di libreria, playlist, analisi, cartelle, modalità, schede |
| `library.rs` | cache delle analisi: tracce e forme d'onda |

## Avvio

- **Collegamento "Console Audio"** sul desktop e nel menu Start (cartella Gaia), con l'icona
  (`console-native/ui/icon.ico`, generata da `ui/make_icon.py`, due piatti A/B e il crossfader).
  Si rifà con `ops/setup/console-shortcut.ps1`.
- La finestra parte **ingrandita**; `--finestra` = misura normale.
- **Controller Z1:** lo gestisce il bridge (`plancia/audio-midi.js`), che manda i comandi al
  motore. Funziona con qualunque interfaccia aperta, anche con questa.

```
target\release\gaia-console.exe [--ws ws://127.0.0.1:8790] [--cache C:\gaia\audio-engine\cache]
```

Senza `--cache` usa `GAIA_AUDIO_CACHE`, poi `audio-engine/cache` accanto alla cartella del programma,
poi `C:\gaia\audio-engine\cache`.

Compilare: `cargo build --release -p gaia-console` (workspace Cargo in `C:\gaia`, eseguibile in `target\release`). La prima volta ci vogliono circa 7 minuti
(Slint e il suo renderer). Lo stile dei controlli standard è `fluent-dark`, scelto in `build.rs`.

## Scelte

- **Renderer software di Slint** (predefinito, `SLINT_BACKEND=winit-software`): ridisegna solo le
  zone che cambiano. Misura dell'1/12 con due deck in onda:

  | renderer | CPU (un core) |
  |---|---|
  | software | 22 % |
  | femtovg (OpenGL, quello di serie) | 33 % |
  | skia | 35 % |

  Il disegno di un frame di dettaglio costa 0,3 ms: il resto è il lavoro del renderer. Con i deck
  fermi non si ridisegna niente. `GAIA_CONSOLE_PROF=file` scrive ogni 5 s il tempo medio di disegno.

- **Slint 1.19** (scelta dell'1/12): stesso linguaggio dei motori, un eseguibile unico, niente
  runtime da installare sulle macchine dello show.
- **Interfaccia in `ui/console.slint`:** componenti fatti per il touch (`Knob`, `VFader`, `HFader`,
  `Meter`, `Btn`) e i pannelli `Deck` e `Strip`.
- **Logica in `src/main.rs`:**
  - un thread tiene il collegamento al motore e prepara lo stato;
  - il thread dell'interfaccia lo applica;
  - le immagini delle forme d'onda restano nel thread dell'interfaccia.

## Prove (1/12)

Su un secondo motore senza scheda (`--no-audio --port 8798`), con una seconda console collegata:
- due tracce a 122 e 127,9 BPM con B in SYNC: righe dei battiti allo stesso passo, tacche azzurre
  sulla griglia, fase ±0,3 ms, battuta sfasata segnata in rosso;
- mouse simulato:
  - il trascinamento sposta la traccia;
  - la fase fine fa 1 ms a tocco e 10 ms tenendo premuto 1,2 s; FINE la azzera;
  - escursione e SNAP cambiano;
  - hot cue: tocco salva, tenuto cancella.

Bug trovato e corretto: le liste degli hot cue si ricreavano a ogni stato (15 al secondo), quindi
Slint ricreava i pulsanti sotto il dito e la pressione lunga ripartiva sempre. Ora le liste sono
fisse e cambiano solo i valori.

Playlist (1/12), sul bridge vero con una playlist di prova poi eliminata: creata, due brani
aggiunti col ＋, spostati con ▼, uno tolto con ×, eliminata con conferma; il file delle playlist
del bridge è tornato com'era. Il pannello ANALISI mostra la cartella principale (617 di 644
analizzati); un'analisi vera non l'ho avviata durante la prova.

Barra in alto (1/12): sulla console vera VBAN ON e LUCI ← RETE col livello. Sul motore di prova
il pannello SCHEDE mostra le schede attuali e l'elenco completo; "Applica" non l'ho premuto,
perché il motore di prova legge lo stesso `devices.json` del motore vero. L'autoplay non l'ho
avviato (suonerebbe in sala).

Correzione LIVE ↔ TIMELINE (1/12): il pulsante sembrava non funzionare.
- **Il difetto:** lo stato della timeline (`audio_tl`) si confrontava, per non ripeterlo, con una
  variabile del thread dell'interfaccia letta dal thread del bridge, dove valeva sempre "spenta".
  Quando la timeline si spegneva la console non lo sapeva e restava su TIMELINE; la modifica al
  bridge invece partiva.
- **La correzione:** ora l'ultimo valore sta nel thread del bridge.
- **Conferma visibile:** il primo tocco fa diventare il pulsante rosso con "CONFERMA?" per 3 s,
  invece del solo messaggio in alto.
- **Prova:** con un bridge finto (`hello` con la traccia AUDIO, `shared_patch` → `audio_tl`),
  TIMELINE due volte la accende, LIVE due volte la spegne e la console torna su LIVE. Sul bridge
  vero ho provato solo una modifica con lo stesso stato, che risponde `shared_saved`.

## Lista lunga, filtri e Prossimi (29/12)

- **LISTA** (barra in alto): deck ridotti con traccia intera, CUE, play e SYNC, crossfader in mezzo e tutto il
  resto dello schermo ai brani. A 1366×863 le righe passano da 3 a 22. EQ e fader restano nella vista di prima.
- **Righe Fitte** (28 px) o **Comode** (40 px). Titolo, artista, cartella, BPM, tonalità, LUFS e durata hanno
  colonne vere, allineate all'intestazione; Cartella e LUFS spariscono se la finestra è stretta.
- **A sinistra**, nella lista lunga: libreria, playlist e cartelle ad albero. Una cartella mostra anche le
  sottocartelle (vale anche per la tendina della vista di prima).
- **Filtri:** `BPM ±6%` e `Tonalità` rispetto al brano master, `Collegati` (nasconde i dischi assenti), `1 copia`.
- **1 copia** (acceso di casa) unisce lo stesso brano in cartelle diverse: artista, titolo e durata al secondo uguali.
  Mostra `×N`; resta la copia che si può caricare. Senza artista non unisce niente. Suonata una copia, risultano
  suonate tutte.
- **PROSSIMI** è la playlist `pl-prossimi` del bridge: la vedono anche Plancia e autoplay, e resta alla
  prossima apertura. Il ＋ della libreria va lì, se non si sceglie un'altra playlist.
- **Suggerisci** aggiunge 6 brani. Ognuno si sceglie rispetto a quello prima: BPM entro il 6% del master,
  tonalità compatibile, volume simile. Mai suonati, mai doppioni, mai su un disco assente. Se è scelta una
  cartella, cerca solo lì.
- **Tastiera** (dopo un tocco su una riga, o Invio nella ricerca): frecce e pagina scorrono, Invio carica sul
  deck libero, `A` / `B` su quel deck, `+` nei Prossimi. Da tastiera non si sostituisce mai un brano che suona.
- **Playlist al sicuro:** finché quelle del bridge non sono arrivate, la console non ne salva nessuna. Prima una
  modifica fatta in quel momento poteva cancellarle.
- L'elenco non si ferma più a 3.000 brani.
- Vista, righe, Prossimi aperti e `1 copia` restano in `console.json`.

## Da fare

- colonne energia, voto e ultima volta suonato;
- preascolto in cuffia dalla lista;
- poi la Regia video con gli stessi componenti.
