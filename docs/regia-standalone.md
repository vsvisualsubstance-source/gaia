# Regia Standalone (piano 9/12/2026, stato 10/12/2026)

> Obiettivo: fare **tutto quello che fa la Regia v8** (`regia_v8_2026-12-08.html`, 2301 righe), ma con
> interfaccia nativa (Slint, niente Chrome) e motore nativo (`gaia-video`). Avrà un **setup a parte**,
> che funziona da solo, senza Plancia, MQTT, agente, motore audio della Console o Docker.

## Com'è fatta la v8

È una pagina sola che fa tutto nel browser: canvas 2D per i canali, WebGL per le uscite, WebAudio
per l'audio e MediaRecorder per registrare. È un'evoluzione di `plancia/regia/index.html`, ma non
ha i collegamenti al motore (engConnect, libreria, NDI, orologio dello show). In compenso aggiunge
scaletta con cue audio, timeline con tracce audio, player bloccato, set su file, layout e
finestre libere, export della sequenza, conversione H.264.

## Inventario funzione per funzione

Legenda: **M** = il motore lo fa già · **M+** = il motore va esteso · **UI** = solo interfaccia ·
**R** = c'è già nella Regia nativa (`regia-native/`).

### Canali e sorgenti
| Funzione v8 | Stato |
|---|---|
| Da 1 a 16 canali (+ canale / togli ultimo con conferma) | M, R |
| 12 generatori (plasma, tunnel, barre, particelle, rumore, gradiente, griglia, test card, colore, nero, testo, strobo), tinta | M, R |
| File video e immagini da **qualsiasi cartella** (finestra Apri, trascinamento sul canale), più file per canale ("bin") | M (percorso assoluto). UI: bin per canale, dialogo file, drop |
| Webcam e ingressi video (scelta del dispositivo) | M (`cam:`), R |
| Riconoscimento del codec (H.264/HEVC/ProRes/HAP/DNxHD…, profilo, 8/10 bit) | M+ (GStreamer lo sa: va messo nello stato) |
| Conversione in H.264 dei file non leggibili (ffmpeg.wasm) | M+ (nel nativo GStreamer legge ProRes/DNxHD; la conversione serve solo per HAP e casi rari, va fatta con GStreamer/ffmpeg locale) |
| Trasporto del canale: play/pausa, da capo, loop, scrub con tempo | M (pos/loop), UI per scrub e pausa |
| Velocità, adattamento (riempi/contieni/stira), volume e muto del canale | M (velocità, fit), **M+ volume/muto** (audio) |
| Bus A / THRU / B, 17 blend mode, fader verticale, AUTO, tally | M, R |
| Testo: 10 font, peso, dimensione, interlinea, colore, contorno, allineamento, posizione, 7 animazioni, sfondo, maiuscolo, 5 stili rapidi | M, R |

### Effetti e audioreattività
| Funzione v8 | Stato |
|---|---|
| 14 parametri (velocità, tinta, scala, rotazione, noise, deform, onde, hue, hue rotate, sat, lum, contrasto, inversione, blur), doppio clic = iniziale, Reset FX | M, R |
| Audioreattività per effetto (banda + quantità) e interruttore generale ON/OFF | M, R (manca l'interruttore generale: M+ piccolo) |
| Ingresso audio (dispositivo), indicatori bassi/medi/alti/livello/out, beat e BPM, guadagno/rilascio/soglia beat | M, R (BPM: M+ piccolo) |
| **Analisi su: ingresso / audio delle clip / tutti e due** | **M+** (dipende dall'audio delle clip, sotto) |

### Mix e transizioni
| Funzione v8 | Stato |
|---|---|
| Crossfader, CUT, AUTO, tempo di dissolvenza | M, R |
| 7 transizioni, blend mode della transizione | M, R |
| Master, blackout (FTB) | M, R |
| Risoluzione del master (preset e numeri liberi fino a 7680×4320), FPS | M (`res`), UI per i numeri liberi |

### Programma e monitor
| Funzione v8 | Stato |
|---|---|
| PGM grande con, sotto, uno a scelta tra: bus A/B, cue prima/dopo, anteprime delle uscite, cue+uscite, niente | R (bus); UI per cue e uscite (le anteprime delle uscite già ci sono nell'editor del mapping) |
| Anteprima di un cue non ancora in onda (il primo frame del file) | **M+** (miniatura di un file a richiesta) |
| Timecode, FPS | M |

### Scene
| Funzione v8 | Stato |
|---|---|
| 8 scene, tasti Z X C V B N M ",", REC + scena = salva, clic destro = svuota, richiamo nel tempo di dissolvenza | M, R |

### Uscite e mapping
| Funzione v8 | Stato |
|---|---|
| Uscite: nome, sorgente (PGM/A/B/canale), schermo, luminosità, contrasto | M, R (**contrasto**: M+ piccolo) |
| Rileva schermi, apri tutte, identifica, split N con sovrapposizione | M, R |
| Corner pin / mesh 2-8, griglia sull'uscita (G), frecce e Tab, reset corner/mesh/tutto, ruota 180°, area sorgente, bordi sfumati, specchio | M, R |
| **Salva / richiama mapping** (nel set), **esporta / importa file .json** | UI |

### Scaletta
| Funzione v8 | Stato |
|---|---|
| Cue: nome, sorgente (generatore, file, ingresso video, testo, **audio**), canale (auto o fisso), uscita su bus, entrata, sfuma gli altri, opacità, al termine (ferma/ripeti/sfuma/segue), sfumatura finale, durata, **inizio/fine clip**, scena effetti, note, Exp | M per la base (`cue.go`); **M+**: inizio/fine clip, testo con stile, cue audio, opacità/scene già in parte |
| GO, Prev, Next, Primo, Play/Pausa, Fine cue, Panic, standby su/giù, doppio clic = standby | M (go/back/goto/pause/panic), **M+**: fine cue, play del cue scelto col mouse |
| In onda e standby con barra di avanzamento e **seek trascinando** | **M+** (seek del cue in onda) |
| Contatore totale: rimanente, trascorso, totale, cue stimati | UI (dai dati di stato) |
| Lista e **striscia orizzontale** con zoom, trascina per riordinare, selezione multipla (Ctrl, Maiusc), duplica, elimina con conferma | UI |
| Modifica di gruppo ("vari"), Imposta per tutti, Concatena, Solo questi nell'export | UI |
| Cue di testo da elenco (copione incollato, blocchi separati da riga vuota, stile) | UI |
| Importa video e audio come cue, crea cue dai file caricati, ricollega file mancanti, sostituisci file del cue | UI |
| **Cue audio**: sopra il video o a nero, volume, fade, sfuma gli altri audio, loop/segue/sfuma, pausa, "audio a zero" | **M+ grosso** (riproduzione audio di file) |
| Export della sequenza: cue con Exp in fila e registrati, durata di default, coda finale | fatto (`exp.seq` nel motore) |

### Timeline
| Funzione v8 | Stato |
|---|---|
| Tracce clip per canale (sorgente, inizio, durata, fade in/out, opacità, punto di ingresso, "durata = file", Alt+trascina duplica, trascina tra tracce, bordi per tagliare) | **M+**: il motore ha clip a tempo (`tl.set`), ma solo sull'orologio dello show e su 4 canali suoi. Serve un **trasporto interno** |
| Automazioni (crossfader, master, fader e 14 parametri di ogni canale; lineare, morbida, gradini; + punto dal banco) | **M+** |
| Traccia cue scene (richiamo di una scena a un tempo, con dissolvenza) | **M+** |
| **Tracce audio** con forma d'onda, fade, volume, punto di ingresso | **M+** (audio) + UI (forma d'onda) |
| Play, stop, home, tempo, battuta, rimanente, durata, BPM, snap (off/¼/beat/battuta/0,5 s/1 s), zoom, loop (Maiusc+trascina sul righello), segue | UI + trasporto nel motore |
| Da scaletta (auto, si aggiorna se la scaletta cambia), esporta timeline, svuota | UI + M+ |
| "BANCO MANUALE / TIMELINE ATTIVA": a timeline ferma il controllo torna al banco | M+ |

### Registrazione
| Funzione v8 | Stato |
|---|---|
| Sorgente PGM/A/B/uscita mappata, formato, bitrate, fps, scrittura su disco | fatto (`rec.start`, pannello Registrazione) |
| Audio nella registrazione: clip / ingresso / tutti e due / niente | fatto (mix del motore e/o ingresso) |
| Conversione in H.264 a fine registrazione | non serve: il motore registra già in H.264 |

### Audio delle clip
| Funzione v8 | Stato |
|---|---|
| L'audio dei video segue fader × bus × crossfader × master × volume del canale (muto escluso) | **M+ grosso**: oggi il motore manda solo l'audio NDI, in VBAN |
| Volume generale, ascolto sì/no, **scelta della scheda di uscita**, misura del livello | **M+** |

### Set, layout, player
| Funzione v8 | Stato |
|---|---|
| Nuovo set (tiene uscite, mapping, layout, risoluzione, audio), Salva (Ctrl+S), Salva con nome (Ctrl+Maiusc+S), Apri, stato "modifiche non salvate", salvataggio automatico | UI (file `.json` nel **formato della v8**: si aprono anche i set fatti nel browser) |
| 6 layout pronti (Completo, Live/VJ, Teatro, Teatro+visual, Timeline, Mapping), layout miei, versione modificata, Maiusc+1…9 | UI |
| Pannelli: sposta colonna, comprimi, nascondi, altezza, divisione sinistra/destra, **finestre libere** | UI (vedi la domanda sul layout) |
| **Player bloccato**: crea un player con la scaletta e l'impronta dei file; chi lo apre carica la cartella, può solo andare in scena (GO, prev/next, pausa, panic, FTB), ripristina la scaletta originale | UI + file `.regia-player` (stesso set più l'elenco dei file con l'impronta) |
| Scorciatoie (pannello) | UI |

## Decisioni (9/12/2026)

- **Audio:** lo suona `gaia-video` direttamente sulla scheda scelta (WASAPI), seguendo il mix: audio
  delle clip, cue audio, tracce audio della timeline. Niente gaia-audio né ASIO nel setup Standalone.
  In Gaia Show può continuare ad andare in VBAN alla Console.
- **Layout:** i 6 layout pronti della v8 più quelli salvati; i pannelli si spostano di colonna, si
  comprimono, si nascondono e la divisione si trascina. **Niente finestre libere.**

## Architettura proposta

- **`gaia-regia-sa.exe`** (nuovo crate `regia-standalone/`): parte in **modalità standalone**. Avvia
  da solo il **suo** `gaia-video` come processo figlio su una porta privata, con uscite a finestra e
  modello salvato nella cartella dell'utente; lo chiude quando esce. Non usa bridge, MQTT o
  orologio dello show.
- Le parti già fatte della Regia nativa (uscite e mapping, mixer, sorgenti, raster, ui-kit) passano in
  una **libreria comune**, così le due app non si separano.
- **Il motore fa lo show**, come oggi: scaletta, timeline con il suo trasporto, cue audio, scene e
  registrazione girano in `gaia-video`. Se l'interfaccia si chiude o si blocca, le uscite e il cue in
  onda vanno avanti.
- **Set** in JSON, nel formato della v8. I file restano dove sono (percorso assoluto). Nella v8 i
  file si ricollegano per nome: qui serve solo se la cartella si è spostata (Ricollega).

## Setup a parte

`installer/regia-standalone.iss` → `RegiaStandalone-Setup-<ver>.exe`:

- contenuto: `gaia-regia-sa.exe`, `gaia-video.exe`, il runtime di GStreamer (solo i plugin
  necessari) e il runtime NDI (facoltativo), oltre a font, licenze e icona Visual Substance;
- niente Node, Docker, Mosquitto o agente;
- installazione per utente, collegamento sul desktop, associazione dei file `.regia.json` e
  `.regia-player`;
- `notices.js` riusato per LICENZE.txt.

## Fasi

1. **Base standalone**: libreria comune; app che avvia il suo motore; mixer, canali, effetti, testo,
   scene, uscite e mapping (già fatti) nella nuova finestra; file da qualsiasi cartella con bin per
   canale e trascinamento; set Nuovo/Apri/Salva nel formato v8; layout pronti.
   Primo setup installabile.
2. **Audio nel motore**: audio delle clip che segue il mix; scheda di uscita; volume e ascolto;
   analisi su clip/ingresso; audio nella registrazione.
3. **Scaletta completa**: cue audio, inizio/fine clip, seek, fine cue, testo con stile, lista e
   striscia, selezione multipla e modifica di gruppo, cue da elenco, export della sequenza.
4. **Timeline**: trasporto interno, clip, automazioni, cue scene, tracce audio con forma d'onda, loop,
   snap/BPM, da scaletta, esporta.
5. **Player bloccato**, contatori, anteprime dei cue, mapping su file, finestre libere (se scelte),
   rifiniture e prove lunghe.

Ogni fase si prova sul motore di prova (finestra sul monitor principale, mai sul proiettore).

## Stato (9/12/2026, fase 1 iniziata)

Fatto e compilato (`target/sa`, non installato):
- **Motore** `gaia-video --standalone`: niente MQTT, orologio locale, audio NDI spento; comando
  `{cmd:"quit"}` (solo in standalone) che salva il modello e chiude.
- **Regia** in modalità Standalone (`--standalone`, oppure eseguibile chiamato `regia-standalone.exe`):
  `standalone.rs` avvia il motore privato (porta 8792, dati in `%LOCALAPPDATA%\RegiaStandalone\motore`,
  GStreamer cercato come in host.js), e all'uscita lo chiude; se il motore è già acceso (interfaccia
  riaperta dopo un crash) lo riprende. Niente vista SHOW e niente collegamento allo show (nessuna
  porta di rete aperta dalla Regia).
- `local.rs`: libreria video, Sfoglia dischi e cartelle in più senza Plancia (dal disco; cartelle in
  `libreria.json`).
- `set.rs`: **Nuovo set** (con conferma), **Apri…**, **Salva**, **Salva con nome…** nel formato della
  v8, "● modifiche non salvate", e alla chiusura la domanda Sì/No/Annulla se ci sono modifiche.

- **Layout a pannelli** (`layout.rs`, `ui/workspace.slint`): gli 11 pannelli della v8 in colonna
  sinistra, destra e larghezza piena; per ogni pannello SX/DX/LARGO (sposta), ▲ ▼ (riordina), – / +
  (comprime), × (nasconde); bordo basso trascinabile per l'altezza (doppio clic = automatica); divisore
  tra le colonne (doppio clic = quello del layout); sotto il programma bus A/B o niente. Menu Layout
  con i 6 pronti, i miei (★) e le versioni "modificato"; menu **Pannelli…** con i pannelli visibili,
  Salva con nome, Salva le modifiche, Vai alla base, Elimina. Maiusc+1…9 cambia layout, Ctrl+S salva,
  Ctrl+Maiusc+S salva con nome. Il layout va nel set (`ui`, stesso formato della v8) e in
  `layout.json` (si ritrova alla riapertura). Aprire FX o TESTO su un canale mostra "Canale
  selezionato" se era nascosto o compresso.
- Uscite e mapping ora in `ui/outs.slint` (global `Out`): la stessa vista nella scheda della Regia e
  nel pannello; in un pannello stretto le uscite vanno in fila sopra, editor e comandi sotto.
- Pannello Registrazione: vedi "Registrazione (10/12/2026)" sotto.

Prova: `target\sa\release\gaia-regia.exe --standalone --engine-monitor principale --engine-windowed --finestra`.

- **File del canale e trasporto** (`bins.rs`, "CH · media" nel pannello Canale selezionato): il
  canale si sceglie toccando il suo nome (CH1, CH2…; anche FX, TESTO e la scelta della sorgente lo
  selezionano). + Importa file (più file insieme, carica l'ultimo), Sorgente… (libreria, dischi,
  generatori, dal vivo), Adatta; elenco dei file del canale (tocco = carica, × = toglie, ⚠ se il file
  non c'è più); un file scelto dalla libreria entra anche lui nell'elenco. Trasporto per i video:
  PLAY/PAUSA, DA CAPO, LOOP e la barra della posizione (tocca o trascina). Il motore ha `ch.set`
  con `paused` e `seek` e dice `paused` nello stato. Gli elenchi vanno nel set (`ch[i].bin`, la v8 li
  ignora) e in `bins.json`; Nuovo set li svuota.
- Volume (0–2) e MUTO dell'audio del file nel canale, sotto il trasporto ("Il file non ha audio" se
  non ce l'ha): `ch.set vol/amute`, vanno nel set (`ch[i].vol`, `ch[i].amute`, come la v8).

- **Mapping su file**, come la v8 (nei comandi del mapping, anche nella Regia di Gaia Show): Salva
  mapping (memorizzato nell'uscita con data e ora, `saved`: va nel set), Richiama salvato, Esporta
  file… e Importa file… (`{type:"regia-mapping", v:1, name, data}`, si scambiano con la v8; un file
  con solo i campi del mapping va bene lo stesso). Si applica all'uscita nell'editor: nome, sorgente
  e monitor restano. Il contrasto dell'uscita (`con`) si conserva ma il motore non lo usa ancora.
  La colonna dei comandi del mapping ora scorre, se la finestra o il pannello sono bassi.

- **Scaletta** (10/12, `show.rs`, `ui/scaletta.slint`, global `Sh`): GO, Prec./Succ., Inizio,
  Play/Pausa del cue scelto col mouse, Fine cue, Sfuma tutto a nero; in onda con la barra (tocca o
  trascina = seek nel clip), standby con ▲▼, tempo della scaletta (mancante, trascorso, totale).
  Lista con selezione multipla (Ctrl, Maiusc), doppio clic = standby, Exp; editor del cue (nome,
  sorgente, canale, bus, scena, entrata, sfuma altri, uscita, durata, inizio/fine clip con "segna
  qui", al termine, opacità, note, testo), Per tutti i cue, Concatena / Tutti segue il prossimo,
  Duplica, ▲▼, Elimina, + Importa video, Cue dai file caricati, Cue di testo da elenco (stili
  sottotitolo/titolo/scorrimento/canale), Sostituisci file del cue, Ricarica file mancanti, Usa lo
  stile di CHn, Solo questi nell'export. Tasti G, E, P, Home, ← →, PagSu/PagGiù, Esc. Sotto il
  programma: "cue" (in onda e prossimo). Il motore fa GO e fini dei cue (`model.set`, `cue.*`; nuovi
  `cue.seek`, `cue.end`, in/out del clip, testo con stile, scena del cue). I file `m:nome` si
  risolvono dai bin. Va nel set (`show`) e in `show.json`.
- **Timeline** (10/12, `tl.rs`, `ui/timeline.slint`, global `Tl`; motore `engine/vtl.rs`): come la
  v8, ogni traccia clip comanda il suo canale (sorgente, posizione nel file, inviluppo entrata/uscita
  × opacità che moltiplica il fader), le corsie di automazione scrivono crossfader, master, fader,
  velocità, tinta e i 12 effetti di ogni canale (lineare, morbida, gradini), la traccia cue richiama
  le scene. Trasporto **nel motore** (`vtl.set/play/stop/seek`, stato `vtl`), non sull'orologio dello
  show: Inizio, PLAY/PAUSA (anche Maiusc+Spazio), STOP che restituisce il banco ("BANCO MANUALE /
  TIMELINE ATTIVA"), tempo, battuta, mancante, durata, BPM, snap, zoom (anche Ctrl+rotella), loop
  (Maiusc+trascina sul righello), Segui. Righello (tocca/trascina = posizione), clip trascinabili
  (anche su un'altra traccia), bordi per tagliare, Alt+trascina duplica, doppio clic = nuova clip
  (o nuovo cue di scena; su un punto = lo toglie), clic su una corsia = nuovo punto, M = muto,
  × = togli corsia, Canc, frecce (Maiusc ×4). Ispettore: clip (sorgente fra generatori, ingresso e
  file del bin del canale, inizio, durata, entrata, uscita, opacità, punto di ingresso, Durata =
  file, testo), punto (tempo, valore, parametro, curva, + Punto dal banco, Cancella punti), cue
  (scena, tempo, dissolvenza). + Clip, + Automazione…, ⇐ Da scaletta (con Auto: si rifà quando la
  scaletta cambia), Svuota. Va nel set (`tl`) e in `tl.json`. La vecchia `tl.set` (timeline della
  Plancia sull'orologio dello show) resta com'era.
- **Set di prova** (pulsante in alto, con conferma): carica il set di prova della v8 (`defaults()`):
  4 canali plasma / tunnel / particelle / test card, la scaletta di prova (Preshow, Apertura,
  Quadro 1, Buio finale) e la timeline di prova. Uscite, mapping, risoluzione e audio restano.
- Scaletta e timeline tornano al motore a ogni (ri)collegamento; all'avvio non segnano il set come
  modificato.
- **Audio nel motore** (10/12, fase 2). Il motore Standalone suona lui sulla scheda (uscita locale:
  GStreamer `wasapi2sink`, ~40 ms di buffer; in show resta VBAN/NDI come prima, l'audio dei file non
  passa dal motore audio). `audio.rs` ha i feed "a tempo": seguono il tempo del canale (pausa, seek,
  loop, velocità) e saltano o aspettano se sono avanti/indietro.
  - Audio delle clip: ogni file nel canale ha il suo ramo audio (`player.rs`); il guadagno segue il
    mix (fader × inviluppo della timeline × bus × crossfader × master × volume del canale, muto).
  - Cue audio (`engine/acue.rs`, `aplayer.rs`): `"a:nome.wav"` nella scaletta, file nella bin audio
    (`abin.rs`, `abins.json`, nel set `abin`). Sopra il video o a nero (`mode`), volume 0–2, entrata,
    sfuma gli altri audio, inizio/fine nel file, al termine (ferma, ripeti, sfuma, segue), pausa
    con P, Fine cue; "+ Cue audio…", "■ Sfuma audio" e "♪ nome 0:04 / 0:10" sotto IN ONDA;
    Sostituisci file e Ricarica file mancanti valgono anche per l'audio.
  - Tracce audio della timeline: "+ Traccia audio", "+ Audio…" (al playhead, uno dopo l'altro; un
    nome già usato viene solo ricollegato), doppio clic su una traccia audio = file; ispettore con
    file, inizio, durata, entrata, uscita, volume, punto di ingresso, Durata = file. La durata del file
    la misura il motore (`probe`, risposta in `au.durs`); le clip nuove la prendono da sole.
  - Pannello Audio: Uscita audio (scheda, Aggiorna, Volume 0–200 %, ASCOLTO, livello e stato; nel set
    `ao` con `dev`), Reattività audio da "Audio delle clip e dei cue", "Clip + ingresso" o solo
    ingresso (`audio.in` `clip`, `both:NOME`, `in:NOME`).
  - Provato col motore di prova: cue audio (GO, pausa, Sfuma audio, fine), muto di CH4, traccia
    audio della timeline (entrata, volume 0,8, seek, STOP), analisi che sente il cue.

### Confronto con la v8 (10/12/2026)

Fatto come nella v8: canali e sorgenti, bin e trasporto del canale, effetti, testo con i suoi stili,
audioreattività, mix e transizioni, scene, programma e bus, uscite e mapping (corner pin, mesh,
split, ruota 180°, identifica, mapping su file), scaletta, timeline, set nel formato v8 (Nuovo,
Apri, Salva, Salva con nome, Set di prova), layout a pannelli con i 6 pronti e i miei, scorciatoie.

Manca ancora:
- trascinare i file da Esplora risorse sulla scaletta e sulle tracce (Slint non riceve ancora i file
  trascinati sulla finestra: oggi si usano i pulsanti Importa / + Audio…).
Scelte diverse dalla v8: niente finestre libere (solo layout a pannelli); niente conversione H.264
(il motore registra già in H.264).

### Registrazione (10/12/2026)

- Motore: `rec.start` accetta `asrc` (`clip` = mix del motore prima del volume, `in`, `both`,
  `none`), `adev` (ingresso, "" = predefinito) e `dir` (cartella assoluta). L'audio delle clip
  arriva da `audio::rec_tap()` (uscita locale); in show senza mix locale `clip` resta l'audio di
  Windows. AAC con avenc_aac o mfaacenc. Lo stato `rec` ha anche `path`.
- `exp.seq {list, lens, tail, rec}`: da nero (`panic`), registra e lancia i cue in fila; ogni cue
  dura quanto quello vero in onda (file, cue audio) o la stima della Regia; poi la coda a nero.
  `exp.tl {rec}`: la timeline dal loop (se c'è) o da 0 alla fine. `exp.stop` ferma. Stato `exp`
  (`kind`, `pos`, `n`, `el`, `tot`). La timeline usa i fader del banco com'è (come la v8).
- Regia: `src/rec.rs` + `ui/rec.slint` (global `Rec`). Pannello Registrazione (sorgente, qualità
  8–80 Mbps, fps, audio e ingresso, cartella, Apri, ● REC / ■ STOP, tempo, MB, frame, file);
  riga Esporta sequenza sotto la scaletta (stesse impostazioni, Coda a nero = `expTail`, Exp
  Tutti / Nessuno, "N cue · circa T", avanzamento); ● Esporta timeline nella barra della timeline.
  Tasto R. Le impostazioni vanno nel set (`recCfg`, chiavi della v8 più `adev`, `dir`); cartella
  predefinita Video\Regia Standalone, nomi `regia_`/`sequenza_`/`timeline_` + data e ora.
- Corretto: un frame della registrazione precedente (lettura GPU ancora in volo) entrava nella
  nuova con il tempo vecchio; mp4mux scriveva la traccia video senza tempi (file non leggibile).
  Ora il registratore scarta i frame "dal futuro" o fuori ordine.

### Fase 5 (10/12/2026)

- **Striscia** della scaletta (Lista / Striscia, zoom 2–80 px/s, `show.view` e `show.zoom` della
  v8): video, testo e audio a nero in fila, lunghi quanto durano; audio sopra il video sotto, su più
  righe se si sovrappongono. In onda con la barra che avanza e la testina, standby, selezione, file
  mancanti; il cue in onda resta in vista. Clic, Ctrl/Maiusc+clic, doppio clic = standby.
- **Trascinare i cue** per riordinarli, nella lista e nella striscia (anche più cue selezionati;
  ▲▼ fanno lo stesso). In onda, standby, selezione e cue audio che suonano seguono i loro cue: la
  Regia manda al motore `model.set` con `remap` (vecchio → nuovo), il motore sposta `live` e i cue
  audio. Durante un export non si riordina.
- **Durate vere** dei file nei cue (striscia, tempo della scaletta, stime dell'export): il motore le
  misura (`probe`, anche per i video) e la Regia le tiene (`tl::media_dur`).
- **Player bloccato** (`src/player.rs`): "Crea player…" nella scaletta controlla che tutti i file ci
  siano, chiede nome e cartella (`<titolo> - player.regia-player`), scrive il set intero (layout
  Teatro) con l'elenco dei file e la loro impronta (fileFP della v8: FNV sui primi e ultimi 256 KB
  e la misura), poi propone di copiare i file accanto al player. Il player si apre con
  `regia-standalone.exe "<file>.regia-player"` (o `--player <file>`): dati a parte in
  `RegiaStandalone\player\<id>`, alla prima apertura il set del player; carica dalla sua cartella
  (e sottocartelle) i file con nome, misura e impronta giusti, gli altri li scarta; i canali che
  suonavano un file del regista passano al file trovato. Barra in alto: titolo, "Apri cartella
  spettacolo", file pronti, "Ripristina scaletta originale" (con conferma: sfuma a nero, ordine e
  tempi del regista, standby sul primo). Pannelli Scaletta, Programma, Uscite, Mix, Scorciatoie;
  niente file nuovi né cambio di sorgente, niente set da salvare (Ctrl+S), niente registrazione (R),
  niente layout (Maiusc+1…9, ×). Si possono ancora riordinare i cue e cambiare tempi e note.
  Setup: associare `.regia-player` a `regia-standalone.exe`.
- Provato: striscia e trascinamento (lista e striscia, col cue in onda che resta in onda nel
  motore), player di prova con un video, un audio e un file falsificato (scartato), GO sul video
  dalla cartella del player, ripristino; Crea player… dalla Standalone.

Prossimo passo: forma d'onda sulle clip audio della timeline, poi il setup a parte
(`installer/regia-standalone.iss`, con l'associazione dei `.regia-player`).

## NDI (10/12/2026)

Scelta della sorgente, "Dal vivo": campo "NDI: cerca anche nei PC" (IP separati da virgole, es. 192.168.1.73).
Applica salva in `%LOCALAPPDATA%\RegiaStandalone\ndi.json` e riavvia il motore con `--ndi-ips`
(le uscite si riaprono). Su questo PC la ricerca automatica non trova il .73: serve l'indirizzo.
L'elenco si aggiorna da solo mentre la scelta è aperta; le sorgenti arrivano entro ~30 s.

## Accendi / spegni motore (10/12/2026)

Barra in alto, accanto allo stato: "Spegni motore" (due tocchi, chiude l'uscita; il modello resta salvato)
e "Accendi motore" (lo riavvia con le stesse opzioni e riprende canali e sorgenti). Solo quando il motore
è della Regia (non con `--ws`).

## Monitor neri a motore spento (10/12/2026)

Motore scollegato o spento: Programma, Bus A/B e miniature dei canali diventano neri con "motore
spento" (niente ultima immagine ferma che sembra in onda); anche l'editor delle uscite perde le
anteprime vecchie. Tornano da sole quando il motore riparte.

## Forma d'onda (10/12/2026)

Clip audio della timeline: il motore calcola i picchi del file (`{cmd:"peaks", path}` → risposta
`{type:"peaks", path, pps:50, hex}` solo a chi chiede; decodifica a 8 kHz mono, 30 min in ~3 s).
La Regia li normalizza sul picco del file e disegna solo la parte visibile della clip, dal punto di
ingresso (`in`), con lo zoom della timeline.

## Setup di prova (10/12/2026)

`installer/stage-standalone.ps1 -Setup -Bin C:\gaia\target\sa\release` → `dist\stage-sa` e
`dist\out\RegiaStandalone-Setup-<ver>-<commit>.exe` (~580 MB, quasi tutto GStreamer).
- Contenuto: `regia-standalone.exe` (gaia-regia col nome che accende la Standalone),
  `gaia-video.exe` accanto, icone, LICENZE.txt (`NOTICES=regia-standalone`: solo Regia e motore,
  niente Node e ASIO), VERSION.txt (`-mod` se il codice non è in git).
- Installa in Program Files\Regia Standalone (amministratore: GStreamer e Visual C++ per tutto il
  PC; GStreamer solo se manca). Attività: icona sul desktop, associazione `.regia-player`, regola del
  firewall per gaia-video (NDI).
- Aggiornamento e disinstallazione fermano Regia e motore **di quella cartella** (per percorso: il
  motore dello show ha lo stesso nome). I dati in `%LOCALAPPDATA%\RegiaStandalone` restano.
- Il player apre il suo motore sulla porta 8793: Standalone e player aperti insieme non si mischiano
  (ma usano tutti e due il monitor esterno).
- NDI: serve il runtime NDI 6 (da ndi.video), non incluso.

## Upscaler (10/12/2026)

Canale selezionato → **UPSCALE** (video, immagini, NDI, webcam) e Nitidezza: quando la sorgente è più
piccola dell'uscita (es. NDI 720p su 1080p) il motore ingrandisce la luma con una bicubica
Catmull-Rom senza aloni (limitata ai 4 texel vicini, come EASU di FSR 1) e poi la rende nitida con
CAS (FidelityFX, adattivo al contrasto). Crominanza bilineare. Tutto nel passaggio del canale
(`SH_CH`, `y_up`), su qualsiasi scheda video; se la sorgente non è più piccola non fa niente.
`ch.set {up: 0..1}` (0 spento, poi la nitidezza; il pulsante accende a 0,5), nello stato, nel modello
e nel set (`ch[i].up`, la v8 lo ignora). La riga dice "480x270 → 1920x1080 · ×4,0".
Provato con un PNG 480×270 su uscita 1080p: testo e linee nettamente più definiti; a 100 % compare
un alone scuro sottile sui bordi.

### NVIDIA RTX Video Super Resolution (10/12/2026)

Sulle schede NVIDIA RTX l'ingrandimento lo fa NVIDIA (rete neurale, toglie anche i blocchi della
compressione); sulle altre, o se qualcosa non va, resta quello dello shader, senza fare niente.

- `video-engine/src/rtx.rs` + `rtx_shim.cpp`: NGX su D3D12 con lo stesso device e la stessa coda di
  wgpu (`as_hal`). Avvio in un thread (1-2 s, nel frattempo shader); la valutazione si registra in
  una command list propria e va sulla coda di wgpu, quindi l'ordine con il frame è garantito.
- `comp.rs` `rtx_prepass`: per i canali video NV12 con UPSCALE acceso e sorgente almeno del 5 % più
  piccola di come viene disegnata (fino a ×4, max 7680×4320) converte in RGBA alla risoluzione della
  sorgente, passa da NVIDIA alla dimensione di disegno e il canale campiona il risultato
  (`u.e.w = -1`). Si rifà solo con un frame nuovo. Un errore di NGX spegne NVIDIA per tutti i canali.
- Solo video e sorgenti dal vivo: le immagini ferme restano allo shader (vedi le misure sotto).
- Nitidezza → qualità VSR: fino a 50 % la 1, poi 2 (67 %), 3 (84 %), 4 (100 %). RTX 4050 laptop,
  720p→1080p: q1 2,3 ms, q2 3,0 ms, q3 6,8 ms, q4 9,6 ms per frame.
- Stato: `out.rtx` = "avvio" / "attivo" / "assente" (null senza NVIDIA) e `out.rtx_ch`, i canali
  passati davvero da NVIDIA nell'ultimo frame. La riga UPSCALE della Regia dice "NVIDIA RTX, qualità
  N" solo per quelli; altrimenti "immagine: upscaler dello shader", "oltre ×4: upscaler dello shader"
  o "upscaler dello shader". motore.log: "upscaler NVIDIA RTX pronto in N ms" o il motivo.
- SDK (NVIDIA RTX Video SDK 1.1, licenza NVIDIA: **non va nel repo**): `build.rs` lo cerca in
  `NV_RTX_VIDEO_SDK` o `%USERPROFILE%\sdk\rtx-video`; se c'è compila lo shim (`cfg(gaia_rtx)`) e
  copia `nvngx_vsr.dll` accanto all'exe, altrimenti il motore si compila senza NVIDIA.
  `stage-standalone.ps1` mette la DLL nel Setup (avvisa se manca); il Setup di Gaia Show no.
- Licenza: DLL ridistribuibile dentro l'app; in LICENZE.txt la sezione NVIDIA (con le condizioni
  dell'SDK) e in Informazioni la riga "NVIDIA RTX" se la DLL è installata. **Prima di una vendita
  commerciale va avvisata NVIDIA** (https://developer.nvidia.com/sw-notification: azienda,
  sviluppatore, SDK usato, nome app, piattaforma, data di uscita, link).
- Provato sul msi (RTX 4050): video 1280×720 su 1080p, colori e inquadratura uguali, q4 visibilmente
  più nitido; in play 144 fps senza ritardi a q2, uno da 28 ms in 10 s a q4.

Misure (11/12/2026, sonda `scratch/vsr-probe --ref rif.png F` sul msi): tre immagini nitide 1920×1080
rimpicciolite ×2, ×3, ×4, ×6 e ringrandite con la bicubica di NGX (q0) e con q1-q4, PSNR contro
l'originale. NVIDIA guadagna poco (+0,1..+1,3 dB); sulla foto dettagliata a ×2 q2-q4 sono un po'
sotto q1. A occhio: bordi più puliti ma la trama fine si appiattisce ("dipinta"), e a ×6 le curve
fanno scalini. VSR è fatto per il video compresso (toglie blocchi e rumore): da qui le immagini allo
shader e 50 % = q1. La v0.3 diceva "NVIDIA RTX" anche oltre ×4, dove lavorava lo shader.

## Clip senza audio o non audioreattive, traccia Nero, player con tutti i media (11/12/2026)

- **Per clip** (timeline e scaletta): `audio: false` toglie l'audio del video, `ar: false`
  l'audioreattività. Di base accesi (il campo si scrive solo per il no). Il motore li applica al
  canale mentre il clip è in onda (`Chan::clip_mute`, `clip_aud_off`) senza toccare le impostazioni
  del canale; si azzerano quando il canale carica un'altra sorgente dal banco o la timeline lo lascia.
  Timeline: pulsanti "Audio del video" (solo clip di file) e "Audioreattiva" nell'ispettore, sulla
  clip "· muto" / "· no AR". Scaletta: "Audio del video" e "Audioreattivo" nell'editor del cue.
- **Traccia Nero**, sempre una e in cima alla timeline (`type: "black"`): doppio clic = blocco di
  8 s con entrata e uscita di 1 s. Il motore porta a nero tutta l'uscita video (master × (1 − nero),
  `vtl.black` nello stato), qualunque cosa facciano i canali; l'audio non lo tocca. Per i tratti di
  sola musica. "Da scaletta" mette un blocco per ogni cue audio "A nero". La v8 la ignora (fixTL
  filtra i tipi).
- **Crea player**: raccoglie tutti i media usati (scaletta, clip e audio della timeline, sorgenti
  dei canali), dice quanti file e quanto pesano e propone di copiarli nella cartella del player.
  Prima prendeva solo la scaletta. Il player li cerca per nome come prima.
- **Timeline nel player**: se il set del player ha una timeline con contenuto, il player bloccato
  mostra il pannello Timeline in basso con solo PLAY/PAUSA e STOP. Niente modifica: nascosti
  Inizio, durata/BPM/snap/zoom, la seconda riga e l'ispettore, e tutte le azioni di modifica in
  `tl.rs` escono subito (`read_only()`).

## Timeline, scaletta e mixer: chi comanda (11/12/2026)

Nella v8 la timeline moltiplicava il fader del canale per l'inviluppo del clip, un GO fermava la
timeline ma PLAY non chiudeva il cue in onda, e STOP rimetteva i canali ai loro fader di colpo.
Risultato: clip della timeline invisibili coi fader a 0 (dopo i cue con dissolvenza, e nel player
che non ha i fader dei canali), cue "next" che partivano in mezzo alla timeline, salti allo STOP.
Ora, nel motore:

- **Canale con clip nella timeline** (timeline attiva): è della timeline, si vede secondo il clip;
  il fader non conta. Se una corsia d'automazione muove quel fader, conta (fader × clip, come v8).
- **Canale senza clip** (o traccia muta): resta al banco, decide il fader.
- **PLAY** della timeline chiude il cue in onda della scaletta senza sfumarlo (non conta più e non
  lancia il successivo); l'audio dei cue continua.
- **GO** della scaletta (anche audio, anche "next" automatico) ferma la timeline, come nella v8.
- **STOP** (e il GO che ferma la timeline): ogni fader prende il livello che si vedeva, poi si
  sfuma a mano o col cue. Panico: prima ferma la timeline, poi sfuma tutto.

## Domande che non bloccano (11/12/2026, 0.7)

Le domande Sì/No ("Player creato… li copio adesso?", "salvare prima di uscire?") aperte dentro il
ciclo dell'interfaccia restavano invisibili con un video in anteprima (Windows mostra la finestra
di messaggio solo quando la coda è vuota): la Regia sembrava bloccata a CPU piena (msi, Crea
player). Ora `common::ask` le apre in un thread, con la finestra della Regia come proprietaria
(resta sopra, la Regia continua a disegnarsi) e la risposta torna nel ciclo di Slint.

## Driver ASIO, Audio nel player, Ableton Link (11/12/2026, 0.8)

**Uscita su driver ASIO.** Nel pannello Audio l'elenco delle uscite ha anche i driver ASIO
installati ("ASIO · nome", letti dal registro, `HKLM\SOFTWARE\ASIO`). Il motore apre il driver
con cpal in un thread suo (i driver ASIO vogliono un thread COM STA), a 48 kHz se il driver lo
permette, altrimenti con il suo formato predefinito; i canali 1-2 sono il mix, gli altri muti.
Se il driver non si apre (occupato da un'altra app, scheda staccata) la nota dice perché e si
suona sull'uscita predefinita di Windows; se si ferma mentre suona, il motore riprova.
Un driver ASIO si usa da una sola app alla volta: non scegliere quello di una scheda che sta
usando un'altra app (per esempio il motore audio di Gaia Show).

**Audio nel player.** Il player bloccato ha il pannello Audio ridotto: uscita, volume, ascolto e
meter. Niente reattività audio, che si prepara nella Regia. Il mixer dei canali resta fuori dal
player.

**Ableton Link.** Il pulsante LINK nella barra della Timeline (c'è anche nel player) fa
entrare il motore nella sessione Link della rete (Ableton Live, Resolume, TouchDesigner...), con
la sincronia di start/stop:
- start da un altro → la timeline parte quando parte la sessione;
- stop da un altro → la timeline va in **pausa**: resta dov'è, l'immagine non salta;
- PLAY della Regia → parte la sessione. Da soli si parte subito; con altri, o con la sessione già
  in corsa, si parte al prossimo inizio di battuta (4/4). Durante l'attesa la riga di Link dice
  "attende la battuta" e PAUSA annulla la partenza;
- PAUSA e STOP della Regia fermano la sessione;
- le fermate interne non fermano gli altri: GO della scaletta, panico, esportazione della
  timeline.

All'accensione Link prende il BPM della timeline. Poi conta il tempo della sessione, che si
vede nella riga accanto al pulsante, con i peer e la battuta. Lo stato `vtl.link` (`peers`,
`bpm`, `beat`, `phase`, `playing`, `wait`) è pronto per i controlli futuri, per esempio i cue a
tempo. Link acceso o spento si salva nel set.
Per gli altri PC serve la regola del firewall del Setup per il motore video, la stessa di NDI.
Per compilare serve CMake: `.cargo/config.toml` punta a quello dei Build Tools di Visual Studio.

**Licenze, da sistemare prima di distribuire fuori casa:**
- Ableton Link è GPL 2 o successiva. Per un'app chiusa serve la licenza proprietaria di Ableton
  (link-devs@ableton.com); in alternativa va rilasciata sotto GPL.
- L'ASIO SDK di Steinberg è GPL 3 oppure Steinberg ASIO License: serve la licenza di Steinberg
  firmata (www.steinberg.net/asiosdk).

LICENZE.txt del Setup riporta entrambi i testi.

## FX audio della clip (11/12/2026, 0.8.2)

Oltre la v8: una clip della timeline o un cue della scaletta può avere la sua reattività audio,
diversa da quella del canale.

- **Audioreattiva** ha tre scelte: *Come il canale* (di base), *FX audio della clip*, *No*. Timeline:
  nell'ispettore della clip, con "FX audio della clip" sotto compare una fila con banda e quantità
  per Scala, Rumore, Deforma, Colore, Rotazione colore. Scaletta: nell'editor del cue, in colonna
  (vale per tutti i cue selezionati che li hanno). Sulla clip e nella scaletta "· FX audio".
- **Dati**: campo `aud` della clip o del cue, nello stesso formato di quello del canale
  (`{scale: {b: "low", a: 0.4}, ...}`). La prima volta parte dalla reattività del canale com'è in
  quel momento. "No" scrive `ar: false` e tiene `aud` da parte; "Come il canale" li toglie tutti e
  due. La v8 ignora `aud`: lì la clip segue il canale. La timeline generata dalla scaletta copia `aud`.
- **Motore**: `Chan::clip_aud` (`engine::clip_aud`), letto dal cue (`cue.go`) e dalla clip in onda
  (`vtl.rs`). Finché è in onda vale al posto di `cfg.aud` (anche per la rotazione della tinta);
  si toglie come `clip_aud_off` (sorgente nuova dal banco, timeline che lascia il canale).
  Il canale non cambia. Test `fx_audio_della_clip`, `clipaud::modi_della_clip`.

## Guida (12/12/2026, 0.8.3)

Pulsante **Guida** nella barra in alto (solo Standalone, anche nel player): apre nel browser
`guida\index.html` accanto all'exe; nelle prove quella del sorgente (`regia-native/guida/`).
`stage-standalone.ps1` copia la cartella nel Setup; nel menu Start c'è la voce "Guida". Una pagina
sola in italiano, 15 capitoli (avvio, layout, canali, effetti e reattività, mix e scene, scaletta,
timeline, FX audio della clip, uscite e mapping, audio/ASIO/Link, registrazione, player, set e
progetti v8, scorciatoie, problemi frequenti), immagini in `guida/img`. Va aggiornata con le
funzioni nuove.

0.8.3 corregge anche la riga "FX audio della clip": le tendine non si aprivano (`clip: true` del
contenitore tagliava i popup; il modello delle righe rifatto a ogni ridisegno della timeline le
richiudeva: ora un modello per pannello, `clipaud::model`).

## Dai progetti della Plancia (12/12/2026)

Plancia → 📁 Progetti → **🎞 Esporta per Regia Standalone** (`src/92-projects.js` `regiaExport`):
il bridge (`POST /api/show/regia-export`, `plancia/regia-export.js`) fa un set nel formato v8 e la
pagina lo scarica come `<progetto>.regia.json`; nella Standalone si apre con Apri….
- Traccia VIDEO MOTORE: le clip di `engineClips` (le stesse che il bridge manda al motore: tempi,
  dissolvenze incrociate, punto di ingresso) a canali alternati CH1/CH2 (bus T); l'ultima, senza
  fine nella Plancia, dura 60 s. File con il percorso vero nei bin dei canali, clip per nome
  (`m:nome`; percorso intero se due file hanno lo stesso nome).
- Traccia AUDIO: i segmenti di `audioSegments` (brani, playlist in fila, dissolvenze) su una traccia
  audio, file nella `abin`.
- Non passano: PatchDeck (patch di TD), luci, laser, teste. Resoconto: clip, brani, cue PatchDeck
  saltate, file/brani/playlist non trovati. BPM dello show nella timeline.
- Provato: LT 28/11 Mauro (4 clip, 2 brani; un video su E: e una playlist mancanti su touring) si
  apre nella Standalone con canali, clip e traccia audio al posto giusto. Test
  `plancia/test/regia-export.test.js`.

## Punto d'unione Plancia / Show / Regia (12/12/2026)

(23/12: `tl.set` tolto dal motore, resta solo `vtl.*`; vedi "Una sola timeline video" in fondo.)
Oggi il motore ha due timeline video che non si conoscono: `tl.set` (traccia VIDEO MOTORE della
Plancia, una clip dopo l'altra sull'orologio dello show) e `vtl.set` (timeline della Regia: tracce per
canale, automazioni, scene, Nero, FX audio della clip; trasporto suo o Ableton Link). Per questo il
montaggio della Regia non si vede nella Plancia.

**Decisioni (12/12/2026):**

- **La Regia è l'app di riferimento per il video** (montaggio, timeline, scaletta, mixer). La Plancia
  progetta luci, laser, audio e tiene il progetto; l'app Show fa andare lo show. Eccezione voluta
  alla regola del 2/12 "web per progettare": il montaggio video si fa nella Regia nativa.
- **Il set della Regia è un file a parte**, `<progetto>.regia.json` accanto al progetto della Plancia
  (non dentro il JSON del progetto: i progetti grandi hanno già dato problemi, vedi la perdita di
  memoria del bridge). È lo stesso formato che apre la Regia Standalone.
- **Nella Plancia, corsie REGIA in sola lettura** (clip per canale, scene, Nero) allineate alle altre
  tracce, con "Apri in Regia". Piccole modifiche (spostare una clip) forse più avanti.
- **Una sola app Regia** (`gaia-regia`) con le due modalità, Gaia Show e `--standalone`.

**Fasi:**

1. **Orologio dello show per `vtl`** (fatto, 12/12): comando `vtl.follow {on, offset}`. Tempo =
   orologio − offset, play/pausa dall'orologio; i comandi di trasporto della Regia rispondono
   "la timeline segue l'orologio dello show". Si arma quando l'orologio suona (chiude il cue in onda
   come PLAY); in pausa resta armata; uno STOP dello show (fermo a 0 dopo aver suonato) restituisce
   il banco e continua a seguire. Le scene della traccia cue partono andando avanti senza salti
   (passo ≤ 1 s). Uno STOP della Regia, un GO della scaletta o il panico tolgono il collegamento
   (banco manuale = LIVE). Accendendolo, Link si ferma. Stato: `vtl.follow`, `vtl.offset`.
   Test `segue_l_orologio_dello_show`.
2. **Modalità progetto della Regia** (fatto, 12/12): `gaia-regia --progetto [--bridge host:porta]`,
   (dal 12/12 sera è la Regia di Gaia Show: vedi "Una Regia sola"). È l'interfaccia della
   Standalone (scaletta, timeline, bin, registrazione) sul **motore dello show** (8791, o `--ws`):
   non lo accende, non lo spegne uscendo, non applica uscite, risoluzione e ingresso audio del set
   (sono della Regia di Gaia Show) e Nuovo non tocca la traccia VIDEO MOTORE della Plancia.
   - Il set è quello del **progetto aperto nella Plancia**: bridge `GET /api/show/regia-set`
     (`?id=` per un altro), file `plancia/data/regia/<progetto>.regia.json` (`plancia/regia-sets.js`;
     non in `data/projects`, dove il bridge toglie i `.json` che non sono progetti). Si carica
     all'avvio; **Salva** lo riscrive (`PUT /api/show/regia-set?id=` `{set}`); **Apri…** importa un
     file nel progetto (poi Salva); **Salva con nome…** ne fa una copia su file. Senza Plancia o
     senza progetto aperto lo dice e si lavora su file.
   - Dal 23/12 i pulsanti dicono dove va il set: **Salva nel progetto** (o **Salva nello show** con
     uno show caricato), **Importa file…**, **Copia su file…**; senza progetto **Salva su file**.
     Accanto, il nome e una nota: "uguale a quello della Plancia", "● non salvato: la Plancia vede
     ancora la versione di prima", "salvato alle HH:MM · la Plancia lo vede nelle corsie REGIA".
   - Dati dell'utente a parte (`%LOCALAPPDATA%\RegiaStandalone\progetto`), libreria in comune con
     la Standalone. Titolo "Gaia · Regia · Progetto: <nome>".
   - Barra della Timeline: **SEGUI SHOW** / **SEGUE LO SHOW** (`vtl.follow`): PLAY spento e LINK
     nascosto mentre segue; STOP (o un GO della scaletta) torna al banco manuale.
   - Se si cambia progetto nella Plancia, la Regia va riaperta.
   - Il pannello **Uscite e mapping** non c'è (nel menu Pannelli: "nella Regia di Gaia Show").
   - Corretto anche per la Standalone: aprendo un set con più canali di quelli che il motore aveva,
     uno stato arrivato prima del nuovo `ch.count` toglieva dalla timeline le tracce dei canali in
     più (e Salva le perdeva). Ora la timeline aspetta (al massimo 5 s) che il motore abbia i canali
     del set.
3. **Corsie REGIA nella timeline della Plancia** (fatto, 12/12; `plancia/src/55-regia-lanes.js`):
   traccia "Regia · montaggio (sola lettura)" (si vede da sola con un progetto aperto, si nasconde
   da ☰ Tracce): una corsia per traccia del set con contenuto, nell'ordine Nero, CH1…, AUDIO, SCENE,
   con le clip al loro tempo (nome del file o del generatore, entrata/uscita, "FX audio", "non
   audioreattiva"), la testina dello show, niente da toccare o trascinare. Senza progetto o senza
   set una corsia sola con il messaggio. La pagina chiede il set ogni 5 s
   (`/api/show/regia-set?id=&since=<mtime>`: il set intero solo se il file è cambiato), così dopo
   Salva nella Regia si aggiorna da sola. Pulsante **REGIA ↗** (`POST /api/show/regia-open`):
   apre sul PC della Plancia `target\release\gaia-regia.exe --progetto` (o `GAIA_REGIA_EXE`).
   Il tempo della Regia è quello dello show (offset 0).
4. **Traccia REGIA nello show** (fatto, 12/12):
   - **Pacchetto:** "Esporta show" mette nel layout del pacchetto `regiaSet` (il montaggio del
     progetto da `data/regia`, senza `gaia.engine`); con la copia dei file anche i file usati dalle
     clip del montaggio e il carattere da file di Tessuto Testi (24/12, cartella `font/`) (media
     `r:<percorso>`, `show-package.js` `regiaFiles`). Caricando lo show,
     se i file non ci sono, il montaggio si riscrive verso le copie (`remapRegia`) e diventa il set
     del progetto dello show (`data/regia/show-….regia.json`: corsie della Plancia, Regia).
   - **App Show:** traccia REGIA (gaia-link `timeline.rs`, solo se lo show ha `regiaSet`), interruttore LIVE / TIMELINE = `regiaTimeline.active`
     (`/api/show/run/active`, di base LIVE). I motori dell'app (`engines/mod.rs`) con lo show
     caricato e APP SHOW: un collegamento manda il montaggio al motore quando cambia (gaia-link
     `regia.rs` `engine_commands`: canali, mix, transizione, scene, `vtl.set` con i file risolti dai
     bin; niente uscite, risoluzione, ingresso audio), un altro manda `vtl.follow` (TIMELINE = segue
     l'orologio dello show; LIVE o app spenta = banco). Così cambiare LIVE / TIMELINE non rimanda i
     canali. Riga dei motori: "REGIA: montaggio caricato (N comandi) · segue lo show / LIVE", e
     se un GO o uno STOP nella Regia ha tolto il collegamento: "TIMELINE, ma nel motore è al banco"
     (si riprende con LIVE → TIMELINE). Senza montaggio l'app non manda niente alla Regia.
     Dal 24/12 il comando di un canale è uno solo per l'app Show e per la Regia nativa (`regia.rs`
     `channel_cmd`, con le liste `GENS` e `CH_PARTS`): prima l'app Show mandava vuoti i canali con i
     generatori nuovi (Tessuto, Corde, Creste, Lava, Cellule, Testi, Spectra) e perdeva i loro
     parametri e il ritaglio. Un generatore nuovo si aggiunge a quelle due liste.
   - **Converti:** nella Plancia, corsia REGIA senza montaggio e con cue VIDEO MOTORE: pulsante
     **CONVERTI** (`POST /api/show/regia-convert`, codice di `regia-export.js`): crea il montaggio
     del progetto, mai sopra uno che c'è già. VIDEO MOTORE resta nel progetto ma il motore non la
     esegue più (23/12).
   - Prova del motore con i comandi dell'app Show: `montaggio_dall_app_show` (gaia-video, con
     gaia-link come dev-dependency).

## Una Regia sola (12/12/2026, sera)

C'erano quattro "Regie": la Regia video di Gaia Show (schede MIXER / USCITE E MAPPING / SHOW), il
Montaggio (modalità progetto), la Regia Standalone e la Regia web v8. Le prime tre erano già lo
stesso exe. Decisione del 12/12: **tre app, un nome ciascuna**.

| app | cosa fa | dove |
|---|---|---|
| **Plancia** (web) | progetta luci, laser, audio; tiene il progetto; mostra il montaggio (corsie REGIA, sola lettura) | Gaia Show |
| **Regia** (`gaia-regia`) | tutto il video: canali, mixer, effetti, uscite e mapping, scaletta, montaggio, registrazione | Gaia Show (modalità progetto) e Setup a parte (Standalone) |
| **Show** (`gaia-show`) | fa andare lo show: orologio, tutte le tracce, LIVE / TIMELINE, REGIA compresa | Gaia Show |

- `gaia-regia` senza `--standalone` (e con un nome dell'exe senza "standalone") parte in
  **modalità progetto**: è la Regia di Gaia Show. Le schede MIXER / USCITE E MAPPING / SHOW, il
  pulsante MONTAGGIO ↗ e la vista SHOW (`showview.rs`, `showview.slint`) sono tolti; il pannello
  **Uscite e mapping** torna anche in modalità progetto (le uscite restano della macchina, nel
  modello del motore: il set del progetto non le applica). Collegamenti "Regia" (Setup di Gaia
  Show, `ops/setup/console-shortcut.ps1`), quelli vecchi "Regia video" si tolgono.
- Senza Plancia o senza progetto aperto la Regia lo dice e lavora su file; su un PC dove si
  sistemano solo i proiettori basta non aprire un progetto.
- **VIDEO MOTORE** nella Plancia è in sola lettura (niente tocchi, CUE e trascinamenti; si vede
  solo se ha cue): dal 23/12 niente più LIVE / TIMELINE e nessuno la esegue: CONVERTI nella corsia
  REGIA ne fa il montaggio.
- La **Regia web v8** resta solo come sorgente da importare (Apri… legge i suoi set).

## 0.8.4 (14/12/2026)

Allineamento al codice di main (punto d'unione Plancia / Show / Regia, una Regia sola, etichette),
nessuna funzione nuova nella Standalone. Setup `RegiaStandalone-0.8.4.exe`.

## 0.8.5 (22/12/2026)

- **Ritaglio per canale** (sinistra, sopra, destra, sotto, fino al 45%) prima del riempimento:
  quattro cursori in Canale selezionato e "Azzera ritaglio"; si salva nel set.
- **Una Regia sola per motore** sulla stessa macchina: la seconda apertura porta davanti quella
  gia' aperta (lock TCP su porta del motore + 20000).
Setup `RegiaStandalone-0.8.5.exe`.

## 0.9.0 (27/12/2026)

Tutto quello che la Regia di Gaia Show ha avuto dal 22 al 27/12. Le due app sono lo stesso programma
(`gaia-regia`) e lo stesso motore: una funzione nuova arriva alla Standalone solo col suo setup.

**Confronto fra le due (27/12).** Uguali: pannelli, canali, 24 generatori, effetti, preset (stessa
cartella), scaletta, timeline, uscite, registrazione, player, formato dei set. Diverse:

| | Regia (Gaia Show) | Regia Standalone |
|---|---|---|
| Set | progetto della Plancia o show caricato | file |
| Motore video | quello dello show: lo gestisce l'agente | suo: si accende e si spegne dalla barra |
| SEGUI SHOW | sì | no: non c'è l'orologio dello show (c'è Ableton Link, in tutte e due) |
| Audio di clip, cue audio e tracce audio | alla striscia VIDEO della Console, due interruttori spenti di base (vedi motore-video.md, "Audio dei file verso la Console") | sulla scheda, anche ASIO |
| "NDI: cerca anche nei PC" | nella scelta della sorgente; li tiene il motore, che va riavviato (lo chiede) | nella scelta della sorgente |
| Upscaler NVIDIA | sì, dal prossimo Setup di Gaia Show (`installer/stage.ps1`) | sì, nel Setup |

**Intonazione dell'audio dei file (27/12, in tutte e due).** Alla partenza e dopo ogni salto l'audio
recuperava lo scarto cambiando velocità fino al 4 %: per 2-3 secondi era crescente (456 Hz invece di
440). Ora si aggancia al punto esatto e poi corregge al massimo dello 0,5 %; fra un campione e
l'altro interpola. La 0.9.1 aveva però piccoli scatti sulle schede normali: usare la 0.9.2.

**Uscita sulle schede di Windows (0.9.2, 27/12).** `wasapi2sink` a bassa latenza prendeva ~60 ms di
campioni in più ogni 5 s e li metteva in coda: sulla touring il suono usciva 0,56 s dopo il suo punto,
in crescita. Ora la scheda si apre direttamente con cpal, come i driver ASIO (`card_run`): 30 ms,
nessuno scatto (misurato in loopback). GStreamer resta la riserva per le schede che non vanno a 48 kHz.
Se cambia l'uscita predefinita di Windows il motore la segue. Nelle registrazioni i tempi dell'audio
sono contati sui campioni: niente più buchi.

Corretto il 27/12, in tutte e due: scegliere **Tessuto Testi** chiudeva il motore (dal 26/12: la palette
comune era passata da 6 a 9 colori); il player non portava con sé il **carattere** di Tessuto Testi. Se il
motore cade, il motivo ora resta nel suo log ("CADUTO"). Prova di tutti i generatori sul motore vero:
`node video-engine/prova/generatori.js 8799`.

- **Annulla / Ripeti** (`undo.rs`, come la v15): una fotografia del set 0,7 s dopo l'ultima modifica;
  restano fuori i controlli dal vivo (fader, tinta, velocità, crossfader, master) e le cose della
  macchina (uscite, risoluzione, audio, layout). Annulla manda solo le differenze. Lo spettacolo non
  si annulla: dopo GO, scene, play/stop della timeline la fotografia successiva è il nuovo punto di
  partenza; con la timeline in play non si fotografa.
- **Segui la scaletta** (`show.follow`, come la v15).
- **Generatori Spectra e Tessuto** (v8 dal 24/12: granuli, bersagli dell'audio, Casuale con ‹ Precedente e
  Successivo ›) nel motore, con i loro cursori nel pannello effetti (Spectra per
  primo fra i generatori); dal 23/12 anche **Corde cinetiche** (35 cursori con i nomi della pagina e
  le combinazioni Proiezione, Live, Libero, A caso, Azzera) e **Creste** (forma, seed, tavola SU/P,
  rilievo, foschia, luce, sequenza, nuvole, onda di colore; pulsanti Creste, Duotone, Scambia colori,
  Nuovo seed), **particelle** e **preset** (pronti, salvati in `%LOCALAPPDATA%\RegiaStandalone\creste-preset.json`,
  importati dal JSON esportato dalla pagina Creste), **colori** (Ombre e Luci col Duotone, tinta delle
  particelle: campione, esadecimale, tavolozza rapida, tinta/saturazione/luminosità); l'**Onda Creste** e le particelle ci sono anche fra gli effetti di ogni canale;
  **Tessuto Lava** (44 cursori della pagina Tessuto Lava v3, pulsanti Riparti, Casuale, Inverti colori,
  dal 24/12 ‹ Precedente e Successivo › fra i casuali usciti, coi ritocchi (`cronologia.rs`);
  palette A e B a cinque colori con Casuale, Mescola, Successiva, Scambia A e B e le 21 palette della
  pagina; preset pronti, salvati in `%LOCALAPPDATA%\RegiaStandalone\lava-preset.json` e importati dal
  file che la pagina esporta; i preset non toccano audio e simulazione);
  **Tessuto Cellule** (24/12: 85 cursori della pagina v2, stessa sezione della Lava, `pagina.rs`; pulsanti Goccia,
  Onda d'urto, Casuale tutto o della stessa forma, Forma successiva, Cambia inquadratura; 18 preset
  pronti, i tuoi in `cellule-preset.json`; blur e mosh entrano nel casuale solo se sono accesi);
  **Tessuto Testi** (24/12: 92 cursori della pagina v2, stessa sezione, palette a sei colori; campi "Le mie
  frasi" e "Parole per i testi generati", Frasi da .txt, Carica carattere; pulsanti Testi nuovi, Ripulisci
  il mosh, Casuale, Forma successiva, Taglio di camera; 14 preset pronti, i tuoi in `testi-preset.json`; le
  frasi si salvano nel set, non nei preset);
  **Tessuto Veli** (24/12: 80 cursori della pagina v3, stessa sezione; pulsanti Casuale, Forma successiva,
  Taglio di camera; 14 preset pronti, i tuoi in `veli-preset.json`; quattro qualità);
  **Tessuto Corde** (26/12: 85 cursori della pagina nuova, stessa sezione, nove colori; pulsanti Casuale,
  Figura successiva, Taglio di camera, Onda d'urto; 14 preset pronti, i tuoi in `corde2-preset.json`;
  accanto alle "Corde cinetiche", che restano);
  **Tessuto Creste** (26/12: 79 cursori della pagina nuova, stessa sezione, otto colori; pulsanti Casuale,
  Nuove creste, Taglio di inquadratura, Inquadratura dritta, Onda d'urto; 14 preset pronti, i tuoi in
  `creste2-preset.json`; accanto alle "Creste" di prima, che restano);
  **Tessuto Rilievo** (26/12: 80 cursori della pagina nuova, stessa sezione, cinque colori; pulsanti Casuale tutto,
  Casuale stessa forma, Forma successiva, Taglio di camera, Camera davanti, Onda d'urto; 14 preset pronti, i tuoi
  in `rilievo-preset.json`);
  **Tessuto Linee** (26/12: 103 cursori della pagina v5, stessa sezione, cinque colori; pulsanti Riparti, Casuale
  tutto, Casuale stessa forma, Forma successiva, Inverti colori, Taglio di camera, Camera davanti, Onda d'urto;
  21 preset pronti, i tuoi in `linee-preset.json`);
  **profondità e stereo** fra gli effetti del canale. Dettagli in
  `docs/motore-video.md`, "Dicembre 2026".
- **Standby nella scaletta**: STANDBY · PRONTO / APRO… / MANCA / ERRORE, il motore tiene aperto il
  file del prossimo GO.
- **Verifica show**: apre una volta ogni file di scaletta e timeline e dice cosa non va (mancanti,
  formati, lenti, decodifica sul processore, bitrate alti).

## Una sola timeline video (23/12/2026)

La vecchia timeline del motore (`tl.set` / `tl.fx`, traccia VIDEO MOTORE della Plancia) è tolta:
- **motore** (`engine.rs`): via le clip `TlClip`, i 4 canali da `TL_BASE`, `tl_tick`, gli effetti
  della timeline, `tl` nello stato e nel modello. `tl.set` / `tl.fx` si accettano e non fanno niente.
  Restano le clip a tempo dei canali (`ch.set` con `sync:"clock"`, `CLIP_PREROLL`) e le automazioni
  della `vtl`.
- **bridge**: `engine-video-timeline.js` ora ascolta soltanto il motore (`startEngineWatch`, stato
  `engine_vtl` per la Plancia) e non manda niente; `engineVideoTimeline` non è più tra le tracce che
  esegue. `/api/show/export` di un progetto senza montaggio e con VIDEO MOTORE attiva ne mette uno
  (`layout.regiaSet`) nel pacchetto.
- **timeline da descrizione**: il reparto "Video (Regia)" scrive il montaggio della Regia:
  `POST /api/show/regia-convert {id, cues}`. Se il montaggio c'è già, rimpiazza solo le clip dei
  canali 1 e 2 (`mergeVideo` in `regia-export.js`) dopo una copia `<id>.regia.json.prev`
  (`regia-sets.js` `backup`); **Annulla** chiama `POST /api/show/regia-restore {id}`.
- **Plancia**: VIDEO MOTORE si vede solo se ha cue, in sola lettura, con la scritta "CONVERTI nella
  corsia REGIA". **App Show**: niente più VIDEO MOTORE (motori eseguiti: PatchDeck A/B). **Regia
  nativa**: via la striscia TIMELINE e i suoi effetti. **gaia-link**: via la corsia vmotore.

## Pannello a schede dei Tessuti (0.9.3, 27/12/2026)

Vale per la Regia App e la Standalone. Le otto pagine di `pagina.rs` non usano più la colonna unica di
cursori ma `ui/pannello.slint`:
schede Generatore / Colori / Audio / Effetti canale, barre con nome e valore dentro, 1-3 colonne.

- **Gruppi** in `src/gruppi.rs`, gli stessi delle pagine web. Un generatore nuovo va aggiunto lì: il
  test `ogni_cursore_sta_in_un_posto_solo` fallisce se manca un cursore.
- **Preferiti** in `%LOCALAPPDATA%\RegiaStandalone\preferiti.json` (pagina -> chiavi dei cursori).
- **Modificati**: i cursori già mostrati restano fermi finché non si riapre la vista, così non
  spariscono sotto il mouse quando tornano al valore iniziale.
- **Preset a un clic**, senza "Richiama" (scelta del 27/12). Si torna indietro con Annulla;
  "‹ Precedente" scorre solo i Casuali, come nelle pagine web.

**Dalla 0.9.4** il pannello vale per tutti i canali e `FxPanel` non c'è più. `gruppi::Fonte` dice da dove
vengono i cursori: una pagina, un generatore di prima (Spectra, Tessuto, Corde cinetiche, Creste) o niente
(video, dal vivo, testo). Le schede senza contenuto non si vedono; i gruppi delle Creste compaiono secondo
forma e particelle. Nella 0.9.4 anche la priorità a chi è in onda: `docs/motore-video.md`.

**Effetti modificati (28/12):** sul pulsante FX un bollino arancione dice quanti effetti del canale sono
diversi dal valore iniziale (prima il pulsante si accendeva di blu allo stesso modo per effetti e reattività
audio). Nel pannello il numero è sulla scheda "Effetti canale", accanto al titolo compare **Azzera N effetti** (nelle
colonne strette sta in fondo) e la riga in basso dice quali sono. Nato da un Rilievo tutto bianco per contrasto e inversione lasciati dalle manopole.
Da MIDI: funzione `fxz` "Azzera gli effetti del canale"; il tasto è acceso solo se c'è qualcosa da azzerare.
Non è nelle mappe di partenza: si assegna con Impara o dalla tabella.

## Set della Regia web v56 (28/12/2026)

La v56 chiama i Tessuti `tes_*` e tiene i loro valori come testo JSON in `ch.tes.<nome>`.
`gaia_link::regia::da_v56` riporta il set ai nomi nostri quando si apre (Regia App, Standalone, app Show,
server MCP), valori e colori compresi; al contrario lo fa la pagina (`nomiVecchi`). Dal 28/12 il motore
fa tutti i Tessuti della v56, e dal 29/12 quelli della v66: Griglie, Processi, Dati (`V56_NUOVI` è vuoto; Spectra della pagina è `spectra2`, titolo "Tessuto Spectra").
Un Tessuto che il motore non conosce si vede come "solo Regia web", il canale è nero e i suoi valori restano nel
set (`ch.tes56`), da dove tornano da soli quando il Tessuto entra in `V56`, `GENS` e `CH_PARTS`.

## Effetti sul programma (28/12/2026)

Contrasto, limite del bianco, glitch e caleidoscopio su tutto il programma, come la "Composition" della Regia web
v56. Si trovano in fondo al pannello "Mix e transizioni" (`ProgBody` in `ui/pannello.slint`, `mixer::PROG`); con
qualcosa di acceso il monitor dice "PROGRAMMA · FX" e **Spegni** li toglie lasciando le regolazioni. Stanno nel
set in `comp`, con le chiavi della pagina: un set che non li ha li spegne. Annulla non li tocca, come i fader.
Dal 29/12 (v66) anche **Shift Glitch** e **Bianchi in colore**, quest'ultimo solo con la griglia VJ accesa.
MIDI: `pcon`, `plim`, `pgli`, `pkal`, `pwht` (fader) e `pzero` (tasto). Li fa il motore: `docs/motore-video.md`.

## Griglia VJ (0.9.14, 28/12/2026)

Il pannello "Clip VJ" della v56 nelle due app: 10 layer per fino a 64 colonne, lanci a tempo, autopiloti, generi, Mix.

- **`gaia-link/src/vj.rs`**: tutte le regole, senza interfaccia né motore, con i test. `giro(ora, livello)` dice cosa
  fare (`Atto`): carica, svuota, fusione, visibilità, glitch.
- **`regia-native/src/vj.rs`**: ponte. Esegue gli `Atto` sul motore, aggiorna `ui/vj.slint`, salva la griglia.
- **Set:** in `vj`, nel formato della pagina (nomi `tes_*`; quello che non conosciamo resta com'è, per esempio
  `comps`). I file fuori dalla libreria hanno in più `file`, il percorso intero. Tra un salvataggio e l'altro la
  griglia sta in `vj.json` nella cartella dei dati, e si ritrova riaprendo.
- **Annulla:** celle e autopiloti sì, cosa è in onda no.
- **Motore in affanno:** sotto l'80% dei fotogrammi per 4 s, Mix e rotazione tolgono un layer alla volta fino a due
  (`Vj::sforzo`); dopo 2 minuti lisci torna la scelta dell'utente. Misurato su touring (Radeon 780M, 1080p): due
  Tessuti 60 fps, tre pesanti 24-50.
- **Diverso dalla pagina:** se il kick cade fuori tempo sei volte di fila la griglia si riaggancia (la pagina resta
  sfasata); un layer vuoto riempito da un autopilota aspetta il mix dopo invece di vedersi subito.
- **MIDI:** funzioni `v*` e una seconda mappa di partenza "· griglia VJ" per ogni Akai.
- **Composizioni e preset (0.9.15):** `gaia-link/src/vj/salvati.rs`, nel set in `comps`, `cpres` e `use` come nella pagina.
  Una clip spostata si ritrova nella riga o in una riga libera. L'autopilota salta le composizioni con più layer di
  quanti il motore ne regge (`tetto`). MIDI: `vcmp` (composizione 1-8), da assegnare con Impara.
- **Miniature (0.9.15):** il JPEG dell'anteprima del canale, preso a dissolvenza finita, in `th` della cella come
  nella pagina (circa 5 KB l'una). Non entrano in Annulla.
- **Palette nei casuali (0.9.18, 29/12/2026):** che colori prendono i Tessuti quando cambiano a caso: miste, predefinite,
  casuali, fermi, o una per tutti i layer (28 temi, o a caso, che cambia ogni tanti battiti o a ogni Mix). La stessa scelta è
  in **Colori** nel pannello di ogni Tessuto. Regole in `regia-native/src/tinte.rs`: il tema si adatta a luci e ombre del
  Tessuto, il bianco va solo sulle linee sottili. Nel set in `vj.pal`. MIDI: `vpal` (tutti), `vpll` (un layer).
  Riaprendo la Regia quello che è in onda non cambia colore da solo.
- **Non ancora:** ottimizzatore della griglia, miniature dei file prima del primo lancio.

## Micelio e Protezione fps (0.9.24, 30/12/2026)

- Nella griglia VJ parte **un solo Micelio**: il secondo non parte, né da solo né a mano, e un avviso dice su quale layer è già.
- La Protezione fps si ricorda i Tessuti pesanti, reagisce prima e ha un secondo gradino a 540 righe; Micelio ridotto pesa circa
  la metà. Dettagli in docs/motore-video.md, "Protezione fps".

## Rampe: "Arriva in" (0.9.23, 30/12/2026)

Nella scheda **Suona** dei Tessuti, nelle due app. Il motore: "Rampe dei Tessuti" in `docs/motore-video.md`.

- **Arriva in:** Subito, 1, 2, 4, 8, 16, 30 secondi, oppure 4, 8, 16 battute (al BPM della griglia VJ). Vale per le 8
  manopole, i look e "Torna al look". I cursori di Regola restano immediati. La scelta non entra nel set.
- La manopola mostra subito l'arrivo; accanto si legge "In viaggio: ancora X s".
- **Ferma qui:** i valori restano a metà strada, le manopole si mettono dove sono arrivate e "Torna al look" riporta al look
  di partenza (`Mixer::man_ferma`).
- **Corretto:** scegliendo il layout con le frecce, Invio poteva far partire il CUT. Il menu ora è nostro
  (`ui/tendina.slint`): le frecce spostano la scelta, Invio la applica, e finché è aperto i tasti non passano alla Regia.

## Disposizione (0.9.22, 30/12/2026)

Punto 4 di `docs/valutazione-ui.md`, nelle due app.

- **Fascia in basso** (`ui/fascia.slint`) in tutti i layout: transizione, durata, crossfader, CUT, AUTO, master, nero. Col
  player bloccato non c'è, e questi comandi restano nel pannello Mix.
- **Modifica layout** (menu Pannelli): SX/DX/LARGO, ▲ ▼, × e i bordi da trascinare ci sono solo lì. "–" resta sempre.
- **Misure:** compatta (finestra sotto 1500), normale, larga (oltre 2400), oppure a mano (`misura.txt` nella cartella dei
  dati, per macchina). Il layout salvato non cambia con la misura: `disponi()` in `layout.rs` ricava al momento le schede
  (compatta) e la colonna di mezzo (larga). In modifica si vede sempre il layout vero.
- **Bus A e B** grandi solo se li usa un canale con una sorgente, altrimenti due miniature.
- **Layout Tessuto:** programma grande, manopole e look accanto. È l'ottavo dei pronti: il primo layout salvato passa da
  Maiusc+8 a Maiusc+9.
- **Griglia VJ:** due file di comandi, il resto in "Altro…". "Ferma autopiloti" e i 10 layer si vedono anche a 1366×728.
- **Tieni automatico:** muovere una manopola o un cursore del Tessuto tiene il layer per 60 s (`vj::a_mano`).
- **Corretto:** accendendo la griglia con meno di 10 canali, i layer nuovi restavano sul bus A in Normal. Il canale svuotato
  non tiene più l'ultima miniatura.
- **Provato** in finestre 1366×728 e 1920×1040. La misura larga solo scelta a mano a 1920: manca uno schermo oltre 2400.

## P e FX nella griglia VJ (0.9.21, 30/12/2026)

Accanto a T e F, per ogni layer, come 🎨 e ⚙ della pagina:

- **P:** palette nuova, il resto del Tessuto non cambia. Spento se sul layer non c'è un Tessuto con palette. MIDI `vpll:k`.
- **FX:** apre "Canale selezionato" sul layer in onda, sulla scheda Suona se è un Tessuto. Il pannello si apre da solo anche
  se era chiuso. Con la griglia accesa la parte "media" del canale si nasconde, così le manopole stanno subito sotto il
  programma. MIDI `fxo:k`; col pannello aperto anche "seleziona canale" (`sel:k`) lo porta su un altro layer.

## Protezione fps e scheda Suona (0.9.20, 30/12/2026)

**Protezione fps:** pulsante in alto, accanto agli fps, spento di casa. Se l'uscita rallenta, il motore riduce da solo la
qualità dei Tessuti più pesanti in onda e la rimette quando c'è posto. Verde = accesa, arancione = sta riducendo quei canali.
La Qualità scritta nel set non cambia. Con un motore vecchio il pulsante non si vede. Regole in `docs/motore-video.md`.

**Suona:** nel pannello di ogni Tessuto la prima scheda ha **8 manopole**, le stesse per tutti: Energia, Densità, Forma,
Camera, Luce, Colore, Scia, Disturbo. I cursori uno per uno restano nelle altre schede ("Generatore" ora si chiama "Regola").

- **Al centro c'è il look** così com'è; girando, ogni manopola sposta insieme 1-5 parametri. Tornando al centro, tutto torna
  esatto. Doppio clic = quella al centro; **Torna al look** = tutte.
- Una manopola che per quel Tessuto non ha senso è spenta.
- Scegliere un altro look fa ripartire le manopole dal centro. Toccare a mano un cursore fa ripartire solo la manopola che
  lo muove.
- La posizione delle manopole non entra nel set: nel set ci sono i valori dei parametri.
- **MIDI:** con la scheda Suona aperta, i comandi `slot:0`-`slot:7` (le manopole dell'APC40) muovono le 8 manopole senza
  rifare la mappa. Per averle sempre, anche col pannello chiuso: `man:0`-`man:7`, sul canale aperto o selezionato.
- **Codice:** tabelle in `gaia-link/src/manopole.rs` (le useranno anche le mosse di Gaia), stato in `mixer.rs`, componente
  `Manopola` in `ui/pannello.slint`. Misura: `cargo test --release -p gaia-video manopole_misura -- --ignored --nocapture`.

## Fps e preset della Regia web (0.9.19, 30/12/2026)

**Fps dell'uscita**, sempre in alto nelle due app (anche col player bloccato): quelli mostrati e quelli dello schermo, `60/60 fps`.
Verde va bene; arancione sotto il 95%, o `−3` = fotogrammi persi negli ultimi 5 secondi; rosso sotto l'80%; `uscita spenta`
senza finestre aperte. Li conta il motore sullo schermo, non l'anteprima della Regia.

**Preset dei Tessuti dalla Regia web:** FX del canale → **Salva…** → **Importa…**. Va bene ognuno di questi file:

- **Esporta** del pannello completo di un Tessuto (`tessuto_lava_preset.json`...);
- **Esporta preset** del primo Tessuto: prima l'app non lo leggeva, e di quel Tessuto non salvava niente;
- il **set** salvato dalla Regia web: ci sono dentro i preset fatti con "Salva preset" nelle regolazioni live;
- i file di preset dell'app (`%LOCALAPPDATA%\RegiaStandalone\*-preset.json`).

Ogni preset va al suo Tessuto, qualunque pannello sia aperto, e il messaggio dice quale. Un nome uguale a un preset pronto
diventa "(importato)", quindi il file esportato dalla pagina porta sempre anche "Corrente".

- **Non passano** (come per i preset dell'app): quantità audio, velocità generale, qualità.
- **Il motore non li ha:** snare, SVG caricati a mano, pausa. Nel primo Tessuto nemmeno i colori: vengono dalla tinta del canale.
- **Prova:** 21 file esportati davvero dalle pagine della v66 con i cursori a caso (`regia-native/prove/preset`), confrontati
  valore per valore nei test. Codice: `regia-native/src/preset_web.rs`.

## Slice e maschere per uscita (0.9.16, 28/12/2026)

Come nella Regia v56 e nell'Advanced Output di Resolume, in **Uscite e mapping** delle due app.

- **Slice:** altre parti della sorgente su altre zone dell'uscita, ognuna con area, bordi e mapping suoi. Quelle dopo
  coprono quelle prima. La principale si può spegnere (`mainOn`).
- **Maschere:** forme di Bézier. "dentro" (`inv`) = si vede solo dentro la forma; "copre" = dentro la forma è nero. Sfumatura
  0-10 % del lato corto. Più maschere insieme (Maiusc o Ctrl + clic): sposta, scala, ruota, specchia, duplica.
- **`regia-native/src/forme.rs`**: slice, vertici, gruppi, import da Resolume (`.xml`: il primo screen va
  sull'uscita nell'editor, gli altri su uscite nuove, chiuse). `outputs.rs`: selezione, trascinamento, comandi.
- **`gaia-link/src/maschere.rs`**: dati e disegno delle maschere, lo stesso per motore ed editor.
- **Set:** `sl`, `mk`, `mainOn`, `con`, `sid` dell'uscita, nel formato della pagina. Vanno anche in "Salva mapping" e nel file
  di mapping. Il **contrasto** dell'uscita ora vale davvero (prima si conservava soltanto).
- **Diverso dalla pagina:** si duplicano anche le slice; Centra e Specchia valgono anche per una maschera sola.
- **Annulla:** le uscite non ci entrano (era già così), quindi ✕, Elimina e i Reset chiedono conferma.

## Look delle clip (0.9.17, 29/12/2026)

Una clip con un Tessuto può portare il suo look (casella **Look** nell'inspector della timeline): un look del
catalogo o la copia del canale com'è adesso. Il motore lo applica quando la clip entra e alla prima clip
senza look rimette i valori del canale. Campo `look {id, nome, k, v}`: dettagli in `docs/catalogo-gaia.md`.

## Controller MIDI (0.9.5, 28/12/2026)

Impara, tabella a mano e mappe di partenza per gli Akai (principali: APC mini mk2 e APC40). Solo nella
Standalone: nella Regia App i controller li gestisce la Plancia (`docs/controller-midi.md`, dove sono
anche le fonti dei protocolli e cosa resta da verificare sugli apparecchi).

- **`src/midi_map.rs`**: logica senza porte né interfaccia (profili, LED, mappature, presa morbida, mappe
  di partenza) con i suoi test. Una funzione è un testo: `fader:0`, `auto:s` (s = canale selezionato),
  `slot:3` (quarto cursore visibile nel pannello), `par:s:linee:amp`, `fx:s:zoom`.
- **`src/midi.rs`**: porte (crate `midir`, un thread, collegamento a caldo ogni 2 s), Impara, tabella, LED
  a 10 Hz mandando solo i cambiati. Le funzioni chiamano gli stessi callback dell'interfaccia.
- **`ui/midi.slint`**: finestra, striscia di Impara e `MidiSpot`, che si mette dentro un comando con la sua
  chiave. Per rendere imparabile un comando nuovo: una riga in `FUN` + `colpo` (o `get`/`set`) + lo spot.
- **Porte:** si aprono da sole solo quelle degli APC. Aprirle tutte toglierebbe la Z1 alla Console Audio.
- **File:** `midi.json` nella cartella dei dati, per macchina e non nel set.
- **Prove senza apparecchio:** `GAIA_MIDI_FAKE="9777:APC mini mk2"` = porta finta, messaggi in UDP su
  127.0.0.1:9777, LED rimandati su 9778.
