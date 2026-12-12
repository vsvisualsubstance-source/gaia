# Regia video nativa (`gaia-regia`, Slint)

> **12/12/2026: una Regia sola.** Le schede MIXER, USCITE E MAPPING e SHOW descritte qui sotto non
> ci sono più: la Regia di Gaia Show è l'interfaccia a pannelli della Regia Standalone in modalità
> progetto (canali, mixer, uscite e mapping, scaletta, montaggio, registrazione sul motore dello
> show, set del progetto della Plancia). Lo show si fa andare dall'app Show. Vedi
> docs/regia-standalone.md, "Una Regia sola". Questo documento resta per la storia del codice.

> 1/12/2026: **uscite e mapping** (prima parte) e **canali e mixer** (seconda parte). Poi effetti,
> scene, scaletta, timeline, registrazione. Stessi componenti della Console Audio nativa
> (`ui-kit/widgets.slint`), stesso motore video della Regia web.

## Cosa è

Un programma a parte (`regia-native/`, eseguibile `gaia-regia.exe`) che comanda il motore video
(`ws://127.0.0.1:8791`), come la Regia web (`plancia/regia/index.html`). Due viste, scelte in alto:
**MIXER** (canali e mixer), **USCITE E MAPPING** e **SHOW** (2/12).

## Vista SHOW (2/12)

La timeline dello show semplificata per chi fa la regia video (tutte le tracce: app Show,
docs/show-nativo.md, stesso codice: crate `gaia-link` (`link.rs` e `timeline.rs`)). Trasporto (play /
pausa, STOP con conferma, BACK, GO, salto dal righello), la cue luci in onda e quella dopo, la
traccia LUCI in sola lettura (per sapere dove si è), VIDEO (PatchDeck) e VIDEO MOTORE con LIVE /
TIMELINE (secondo tocco di conferma) e l'opzione "Effetti sulla timeline del motore". Orologio in UDP
dal motore audio, comandi su MQTT (`--mqtt`, default 127.0.0.1:11883), tracce dal bridge
(`--bridge`). Si aggiorna solo con la vista aperta.

## Mixer (seconda parte, 1/12)

- **Monitor:** bus A, programma (grande) e bus B, dalle anteprime del motore. Il bordo si accende
  sul bus che è in onda.
- **Risoluzione del motore** (2/12): 720p, 1080p o 4K, nel pannello del mix. Sulla 780M del touring
  (scheda video integrata, condivisa con TouchDesigner) in 4K il motore arrivava a ~34 fotogrammi al
  secondo; in 1080p va a 60. Con la Regia web collegata vale la sua risoluzione (preset nella barra in alto).
- **Miniature dei canali** (2/12): fermo immagine, non video dal vivo. Si rifà quando cambia la sorgente
  e ogni 30 s; lo stesso nella Regia web.
- **Strisce dei canali** (fino a 16, **+ Canale** / **− Ultimo** con conferma): miniatura, sorgente,
  misura e posizione del file, bus **A / B / T** (T sta sopra il crossfader), modo di fusione,
  riempimento (riempi, intera, stirata), fader verticale (doppio tocco = 100 %), **AUTO** (sale o
  scende nel tempo della transizione; premuto durante la dissolvenza torna indietro), **In loop / Una
  volta** per i file, **Tinta** per i generatori. "IN ONDA" in rosso quando il canale si vede in
  programma.
- **Sorgente:** toccando il nome si apre la scelta: generatori del motore (Plasma, Tunnel, Barre,
  Particelle, Rumore, Gradiente, Griglia, Test card, Colore, Nero, Strobo), sorgenti dal vivo trovate dal
  motore (webcam, NDI, prova) e la cartella video, letta dalla Plancia (`/api/video/library`, la stessa
  lista della Regia web) con la ricerca. Esc chiude.
- **Mix e transizioni:** transizione (dissolvenza, additiva, dip to black, blend mode con il suo modo,
  wipe orizzontale e verticale, iris), durata (0-60 s, con i tasti rapidi 0 / 0,5 / 1 / 2 / 4 / 8 s),
  crossfader A/B, **CUT** e **AUTO**, master con **FTB** (dissolvenza a nero e ritorno). Se il motore
  è in blackout c'è il pulsante per toglierlo.
- **Tasti:** Spazio AUTO, Invio CUT, 1-9 AUTO del canale, K FTB.
- **Come comanda il motore:** comandi singoli (`ch.set` con `fade`, `xf`, `master`, `ch.count`,
  `regia.model` con la sola transizione). Le dissolvenze le fa il motore a ogni frame (60 al secondo),
  non la Regia: se la Regia si chiude a metà di un AUTO la dissolvenza arriva in fondo lo stesso.
  La Regia mostra lo stato che torna dal motore 4 volte al secondo; un controllo toccato qui da meno di
  un secondo non si fa riportare indietro.
- **Con la Regia web aperta:** la Regia web manda il mixer al motore a ogni frame e sovrascrive i
  comandi di qui. La Regia nativa lo dice nel pannello del mix: chiudere la Regia web (o spegnere le
  sue "Uscite dal motore"). Il motore tiene anche una sola richiesta di anteprime per tutti.
- **Effetti (terza parte, 2/12):** pulsante **FX** su ogni striscia (acceso se il canale ha un effetto):
  il pannello Effetti prende il posto di quello del mix, i monitor restano davanti. Scala, rotazione,
  colore, rotazione colore (gradi al secondo), saturazione, luminosità, contrasto, inversione,
  sfocatura, rumore, deforma e onde della deformazione, con i limiti della Regia web; doppio tocco =
  valore iniziale, **Azzera tutti**, Esc chiude. Li tiene e li anima il motore (`ch.set` con `fx`):
  restano a Regia chiusa e dopo un riavvio. La miniatura del canale si rifà quando cambiano.
  Provati sul motore di prova (2/12): scala, inversione, rumore, rotazione colore, azzera, riavvio
  della Regia.
- **Video da dischi esterni** (3/12): nella scelta della sorgente due schede. **Libreria video**: la
  cartella video della Plancia più le **cartelle in più** (dischi esterni o altre cartelle), con il
  nome della cartella accanto a ogni file; se un disco è staccato lo dice la nota. **Sfoglia dischi**:
  dischi e cartelle della macchina della Plancia (↑ Su, Dischi); tocco su una cartella = la apre, su
  un video o un'immagine = va nel canale (il motore lo apre dal suo percorso, `m:E:/...`); **Aggiungi
  questa cartella alla libreria video** la mette tra le cartelle in più (le stesse della Regia web).
  Provato (3/12) con il disco E: (cartella "Resolume clip": mp4 1080p aperto con la decodifica hardware).
- **Scene** (2/12): nel pannello del mix 8 scene come la Regia web, tasti **Z X C V B N M ,**: tocco
  = richiamo nel tempo della transizione (la scena verde è l'ultima richiamata, blu le piene). **REC**
  poi una scena = salva la foto di adesso (crossfader, master, transizione e per ogni canale fader,
  bus, blend, tinta, velocità, effetti, reattività; la sorgente no); **Svuota** poi una scena = la
  svuota. Le tiene e le esegue il motore (docs/motore-video.md, "Scene del mixer"): restano dopo un
  riavvio e il richiamo arriva in fondo anche a Regia chiusa.
- **Testo** (2/12): sorgente **Testo** in cima ai generatori; la striscia ha il pulsante **TESTO**
  che apre il pannello Testo al posto di quello del mix: campo per scrivere (arriva al motore mentre
  si scrive), stili rapidi della Regia web (Titolo, Sopratitolo, Scorrimento, Parole, Titoli di coda),
  carattere, grassetto, dimensione, interlinea, colore, contorno e suo colore, allineamento, posizione,
  animazione, sfondo e suo colore, tutto maiuscolo. Lo disegna il motore (docs/motore-video.md, "Testo
  disegnato dal motore"): resta a Regia chiusa; effetti e reattività audio del canale valgono anche
  per il testo. Provato sul motore di prova (titolo con contorno e fascia, scorrimento, accenti).
- **Reattività audio** (2/12): nel pannello del mix la sorgente del suono (spenta, motore audio, un
  ingresso della scheda trovato dal motore, o quello predefinito), gli indicatori di bassi, medi,
  alti, livello e colpo, da dove arriva il suono, **Guad.** / **Rilascio** / **Colpo** (trascina;
  doppio tocco = valore iniziale). Nel pannello Effetti di ogni canale: per Scala, Rumore, Deforma,
  Colore e Rotazione colore la banda che lo muove e quanto. La fa il motore (docs/motore-video.md,
  "Reattività audio"): resta a Regia chiusa. Il pulsante FX si accende anche se il canale ha la
  reattività. Per la sorgente "motore audio" il motore audio deve mandare `--vban ...,127.0.0.1:6982`.
- **Striscia TIMELINE** (2/12), dopo i canali: la traccia "Video motore" della timeline dello show
  (si modifica nella Plancia, la suona il motore sopra il mix): se è attiva, quante clip, cosa sta
  andando. Le clip della timeline sono canali a parte, quindi gli effetti dei canali non le toccano:
  la striscia ha il suo **FX** e l'opzione **Effetti sulla timeline: SÌ / NO** (con NO restano
  impostati ma non applicati). Provata sul motore di prova con una clip finta.
- **Serve il motore aggiornato all'1/12** (comandi `xf`, `ch.count`, `hue`, `blend` e stato `mix`).
- **Prove (1/12, motore di prova sulla porta 8799 col monitor principale):** plasma su CH2 nel bus B,
  AUTO del canale, AUTO del crossfader (a metà le due sorgenti sovrapposte), wipe orizzontale, file
  `clip2-palla.mp4` su T con posizione e loop, FTB con K e ritorno, Spazio dopo aver usato un menu,
  quinto canale. CPU della Regia con tutte le anteprime: 42 % di un core (2,6 % della macchina).

## Uscite e mapping (prima parte)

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
target\release\gaia-regia.exe [--ws ws://127.0.0.1:8791] [--bridge 127.0.0.1:8080] [--mqtt 127.0.0.1:11883] [--finestra]
```

- Parte ingrandita, sulla vista MIXER; `--finestra` = misura normale. `--bridge` = Plancia per la
  cartella video.
- Collegamento "Regia" (fino al 12/12/2026 "Regia video") sul desktop e nel menu Start: `ops/setup/console-shortcut.ps1`.
- Compilare: `cargo build --release -p gaia-regia` (workspace Cargo in `C:\gaia`, eseguibile in `target\release`).

## Codice (3/12)

`regia-native/src`, una parte dell'interfaccia per file; i collegamenti allo show nel crate `gaia-link`:

| file | cosa |
|---|---|
| `main.rs` | avvio, timer, richieste delle anteprime |
| `engine.rs` | collegamento al motore video: `send`, stato e anteprime in entrata, girati alle parti |
| `bridge.rs` | richieste HTTP al bridge della Plancia |
| `outputs.rs` | uscite e mapping: stato, uscite in onda, editor, tasti (`mapping.rs` geometria, `raster.rs` disegno) |
| `mixer_ui.rs` | pannello del mixer: righe, monitor e miniature, tasti (`mixer.rs` logica e comandi) |
| `sources.rs` | sorgenti per i canali: dal vivo, cartella video, dischi |
| ~~`showview.rs`~~ | vista SHOW (tolta il 12/12/2026) |
| `common.rs` | immagini, modelli fissi, timer con nome, avvisi |

## Da fare

- reattività all'audio (dal motore audio o da un ingresso, da scegliere per show), testo;
- scene, scaletta con GO, vista della traccia "Video motore" della timeline dello show (la timeline
  si modifica nella Plancia);
- registrazione;
- miniatura di ogni uscita nell'elenco; importare i set della Regia web ("Esporta set").
