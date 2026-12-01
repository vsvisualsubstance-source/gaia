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
  - striscia della traccia intera: un tocco salta lì; segni del cue (rosso) e degli hot cue (arancio);
  - tempo trascorso e mancante, rosso negli ultimi 30 s;
  - **misuratore di fase** come la Plancia: 4 battiti della battuta (rosso = battuta sfasata
    rispetto all'altro deck), lancetta dello scarto in ms (verde entro 2, ambra entro 8), valore;
  - CUE (tenuto premuto, come sui CDJ), PLAY/PAUSA, |◀ ▶| (punto precedente/successivo), SNAP,
    SYNC, MASTER, KEY, GRID;
  - 8 hot cue: tocco = salva (vuoto) o salta (pieno); tenuto 0,6 s = cancella;
  - **GRID** al posto degli hot cue: ⌖ 1 QUI, ‹5ms, 5ms›, ÷2, ×2, BPM esatto (si scrive e Invio),
    TAP (6 colpi);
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
  - **cartelle musica in più** (disco USB, altro disco): percorso, poi "Aggiungi e analizza"; Togli
    con conferma (i file non si toccano);
  - **RIAN.** nel pannello GRID di un deck rianalizza quel brano (BPM e griglia da capo).
- **Barra in alto:**
  - **LIVE / PLAYLIST / TIMELINE**, cioè chi comanda i deck, come nella Plancia:
    - LIVE: a mano; se l'autoplay era acceso lo ferma, sfumando il brano in onda;
    - PLAYLIST: apre il pannello AUTOPLAY, con sorgente (la playlist mostrata o tutta la
      libreria), in ordine o a caso, dissolvenza (taglio, 4, 8, 12, 20 s), Avvia, Prossimo, Ferma;
      il testo dice cosa è in onda e cosa viene dopo;
    - TIMELINE: si accende quando la traccia AUDIO dello show comanda; si accende e si spegne
      dalla pagina Timeline della Plancia;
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

## Da fare

- accendere e spegnere la traccia AUDIO della timeline anche da qui (oggi solo dalla Plancia);
- gamma di BPM per la rianalisi di un brano (es. 60-100), scelta delle cartelle con un elenco
  invece che scrivendo il percorso;
- tastiera e controller MIDI;
- servizio dell'agente o collegamento sul desktop della touring;
- poi la Regia video con gli stessi componenti.
