# Regia video nativa (`gaia-regia`, Slint)

> 1/12/2026, prima parte: **uscite e mapping** (scelta dell'1/12: prima uscite e mapping, poi canali e
> mixer, effetti, scene, scaletta, timeline, registrazione). Stessi componenti della Console Audio
> nativa (`ui-kit/widgets.slint`), stesso motore video della Regia web.

## Cosa è

Un programma a parte (`regia-native/`, eseguibile `gaia-regia.exe`) che comanda il motore video
(`ws://127.0.0.1:8791`), come il pannello "Uscite e mapping" della Regia web
(`plancia/regia/index.html`).

- **Manda solo le uscite:** `regia.model` con la sola chiave `outputs`, nello stesso formato della
  Regia web (`engModel`). Il motore unisce i messaggi al modello che ha, chiave per chiave, quindi i
  canali impostati dalla Regia web restano anche dopo un riavvio del motore.
- **Parte dalle uscite in onda:** le prende dallo stato del motore (`outputs`). Se il motore non
  ne ha, mostra un'uscita "Proiettore 1" sul monitor predefinito, ma non manda niente finché non si
  cambia qualcosa.
- **Convive con la Regia web:** se un'altra Regia cambia le uscite, questa le riprende quando qui
  non si sta toccando niente (ferma da 1,5 s). Meglio comunque una sola Regia per volta sulle uscite.
- **Non disegna l'uscita:** la fa il motore. Se la Regia si chiude, le uscite restano come sono.

## Cosa c'è

- **Elenco delle uscite:** nome, sorgente (PGM, bus A, bus B, un canale) e monitor del motore.
  Per il monitor c'è "nessuno", "predefinito" (dice su quale va) e i monitor collegati per nome vero
  (EDID): il nome resta giusto anche quando Windows rinumera gli schermi. Lo stato dice se la finestra
  è aperta e a che risoluzione. C'è anche Elimina, con conferma.
- **+ Uscita**, **Split su 2/3/4** con sovrapposizione in % (bordi sfumati nella parte comune,
  monitor non principali assegnati in ordine; con conferma, perché rifà tutte le uscite),
  **Identifica** (griglia e punti accesi su tutte le uscite per 3 s).
- **Editor del mapping:**
  - l'anteprima della sorgente dell'uscita, chiesta al motore, deformata come sull'uscita vera:
    mapping, ritaglio, bordi sfumati, specchio e luminosità. Il disegno è in software
    (`src/raster.rs`); senza anteprima si vede una scacchiera;
  - sopra, la griglia deformata e i punti; il punto scelto è più grande e pieno;
  - **trascinare un punto** lo sposta; in corner pin, trascinare fuori dai punti sposta tutto;
  - **frecce** = 1 pixel del monitor dell'uscita (Maiusc = 10), **Tab** = punto dopo
    (Maiusc+Tab = prima), **G** = griglia sull'uscita vera;
  - le proporzioni dell'editor sono quelle del monitor dell'uscita; sotto c'è la posizione del punto
    in pixel veri.
- **Comandi del mapping:**
  - CORNER PIN o MESH, punti della mesh da 2×2 a 8×8 (cambiando i punti la deformazione resta);
  - griglia sull'uscita (G);
  - Reset corner e Reset mesh, tutti e due con conferma, e Ruota 180°;
  - area della sorgente X, Y, larghezza, altezza (%), bordi sfumati Sx, Dx, Su, Giù (%),
    luminosità (0-150 %), specchio per la retroproiezione. Ogni numero si trascina in orizzontale o
    si cambia con − e +; doppio tocco = valore di casa.

## Motore video (1/12)

- `regia.model` **si unisce** al modello salvato, chiave per chiave: prima lo sostituiva, e chi
  mandava solo le uscite cancellava i canali della Regia web dal modello salvato.
- Lo stato ha `outputs` (le uscite come le ha mandate la Regia) e `regia_res`.
- Test `scena_dalla_regia` esteso: le sole uscite non cancellano i canali e tornano nello stato.

## Prove (1/12)

- **Motore vero:** la Regia ha letto l'uscita in onda (Proiettore 1, PGM, PC Monitor, aperta in
  3840×2160, mesh 4×4). Non ho toccato niente: è l'uscita del proiettore.
- **Motore di prova** (`gaia-video --windowed --monitor principale --port 8799`, col cartello di
  prova sul canale 1) con una seconda Regia collegata:
  - l'anteprima arriva e si vede nell'editor;
  - trascinando l'angolo in alto a destra l'angolo va lì (0,86 e 0,14), diventa il punto scelto e
    gli altri restano fermi; l'editor mostra il cartello deformato.
- **Durante la prova:** un primo tentativo aveva dato spostamenti enormi, perché il mouse si muoveva
  anche a mano. Ho comunque dato all'area dei tocchi dell'editor la misura esplicita dell'editor.
- **Attenzione per le prove:** il motore di prova va avviato con `--monitor principale`. Col
  predefinito "esterno" la prima modifica aprirebbe una finestra a tutto schermo sul proiettore.

**Sfarfallio dell'editor (1/12).** Il motore manda le anteprime a tutti i client collegati. Con
la Regia web aperta arrivano anche bus e canali, e la Regia nativa sostituiva la sua anteprima con
quella di un'altra sorgente, mostrando la scacchiera a intermittenza. Ora tiene un'anteprima per
sorgente e ridisegna solo quando arriva quella dell'uscita nell'editor. Provato dall'utente sul
monitor 4K: uscita, mapping e mesh funzionano.

## Avvio

```
regia-native\target\release\gaia-regia.exe [--ws ws://127.0.0.1:8791] [--finestra]
```

- Parte ingrandita; `--finestra` = misura normale.
- Collegamento "Regia video" sul desktop e nel menu Start: `ops/setup/console-shortcut.ps1`.
- Compilare: `cargo build --release` in `regia-native/`.

## Da fare

- canali (sorgenti, fader, bus A/B/T) e mixer (crossfader, transizioni, master, FTB) con i
  monitor del programma e dei bus;
- effetti, testo, reattività all'audio;
- scene, scaletta con GO, timeline;
- registrazione;
- miniatura di ogni uscita nell'elenco; importare i set della Regia web ("Esporta set").
