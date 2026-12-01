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

## Cosa c'è nel pilota

- **Dettaglio dei due deck in alto** (1/12), lungo e basso per tutta la larghezza, A sopra e B sotto:
  - scorre a 60 fotogrammi al secondo: tra un aggiornamento del motore e l'altro (15 al secondo) la
    posizione si stima dalla velocità del deck;
  - tre bande come nella Plancia: basse blu, medie arancio, alte bianche; il già suonato è più scuro;
  - griglia dei battiti con la battuta più marcata, rossa se il motore la segna come incerta;
  - cue (triangolo rosso) e hot cue (verdi) in alto, testina al centro col colore del deck;
  - zoom da 1 a 32 secondi visibili: pulsanti + e −, rotella; doppio clic = 8 s;
  - bordo colorato sul deck MASTER.
- **Due deck:**
  - titolo e artista;
  - BPM a tempo attuale e MASTER;
  - striscia della traccia intera: un tocco salta lì; segni del cue (rosso) e degli hot cue (arancio);
  - tempo trascorso e mancante, rosso negli ultimi 30 s;
  - CUE (tenuto premuto, come sui CDJ), PLAY/PAUSA, salti ◀◀ ▶▶, SYNC, MASTER, KEY;
  - 8 hot cue: vuoto = lo fissa qui, pieno = ci salta;
  - fader del tempo con la percentuale.
- **Mixer:**
  - **A e B:** GAIN, HI, MID, LOW, FILTRO, fader, meter prima del fader, 🎧;
  - **M:** MASTER, CUE·MIX, CUE·VOL, meter L/R, limitatore;
  - **V:** l'audio NDI dal motore video, con fader e ON/OFF; c'è solo se il motore ha l'ingresso;
  - crossfader.
- **Libreria:** tutte le tracce analizzate, con ricerca per parole (titolo, artista, cartella) e
  pulsanti per caricare su A o B.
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

## Avvio

```
console-native\target\release\gaia-console.exe [--ws ws://127.0.0.1:8790] [--cache C:\gaia\audio-engine\cache]
```

Senza `--cache` usa `GAIA_AUDIO_CACHE`, poi `audio-engine/cache` accanto alla cartella del programma,
poi `C:\gaia\audio-engine\cache`.

Compilare: `cargo build --release` in `console-native/`. La prima volta ci vogliono circa 7 minuti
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

## Da fare

- trascinare il dettaglio per lo scrub, tacche di fase dell'altro deck (come la Plancia);
- playlist, modalità LIVE/PLAYLIST/TIMELINE, scelta delle uscite, VBAN, sorgente luci;
- correzione della griglia, nudge, fase fine;
- tastiera e controller MIDI;
- servizio dell'agente o collegamento sul desktop della touring;
- poi la Regia video con gli stessi componenti.
