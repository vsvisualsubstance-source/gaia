# Motore video nativo (`gaia-video`)

> **Stato al 23/12/2026:** in uso sulla touring (servizio `video` dell'agente, con sipario e
> watchdog veloce), comandato dalla Regia nativa, dall'app Show e dalla Regia web. Fasi 0–5 fatte.
> Le aggiunte di dicembre (ritaglio, profondità e stereo, Tessuto, Spectra, standby, Verifica show)
> sono nella sezione "Dicembre 2026". Il resto del documento è il contratto e il diario di novembre.

> 30/11/2026, contratto; fase 0 provata, fase 1 fatta (vedi sotto). Il video dello show esce da un processo nativo, non dal
> browser. Le interfacce (oggi Regia web, poi un'interfaccia nativa) lo comandano e basta.
> Stesso schema del motore audio (`audio-engine/`, Rust).

## Perché

Regia web (`plancia/regia/index.html`) decodifica, mixa e manda in uscita dentro il browser. Per uno
show questo vuol dire:

- le uscite sono legate alla finestra di controllo;
- Chrome rallenta le finestre nascoste;
- non c'è sincronia garantita con l'orologio;
- se la pagina si blocca, il video si ferma.

Vedi anche [regia.md](regia.md), in pausa dal 17/11.

**Principio:** il motore fa lo show anche senza interfacce aperte. Un'interfaccia che cade non tocca
le uscite.

## Requisiti

| | |
|---|---|
| Piattaforma | Windows ora; Mac dopo, senza riscrivere (niente codice Windows fuori da un modulo) |
| Macchine | portatili con NVIDIA RTX; touring (Minisforum, AMD Radeon 780M integrata) |
| Uscite | 1 o 2 a schermo intero, una per monitor/proiettore, fino a 1080p60 ciascuna |
| Formati | H.264 e HEVC in mp4/mov, immagini. HAP non serve per ora |
| Sorgenti | file, NDI, schede di acquisizione, generatori semplici (colore, test) |
| Orologio | segue l'orologio dello show ([show-clock.md](show-clock.md)) |

## Tecnologie

- **Rust**, come il motore audio.
- **GStreamer** (`gstreamer-rs`) per tutto quello che entra:
  - decodifica hardware: `d3d11h264dec`/`d3d11h265dec` su Windows (AMD e NVIDIA), `vtdec` su Mac;
  - `gst-libav` (ffmpeg) per i formati che l'hardware non fa;
  - `ndisrc`/`ndisink` per NDI;
  - i frame escono da `appsink`.
- **wgpu** per mix, effetti, transizioni e mapping (D3D12/Vulkan su Windows, Metal su Mac).
- **winit**: una finestra a schermo intero senza bordi per ogni uscita.

**Misure sulla touring (30/11, GStreamer 1.28.9).** File di prova 1080p60 H.264 a circa 32 Mbit/s
(rumore, caso peggiore):

| Decoder | Velocità |
|---|---|
| `d3d11h264dec` (Radeon 780M) | 787 fps, circa 13× il tempo reale |
| `avdec_h264` (CPU) | 728 fps |

Due uscite con due video in mix ciascuna (4 flussi a 60 fps) stanno dentro con margine. Da rifare con
l'upload in texture e le uscite vere.

## Fase 0: prova di 30 minuti (30/11/2026)

**Condizioni:** touring, Radeon 780M, backend DX12, decoder `d3d12h264dec`. File 1080p60 H.264 di
circa 32 Mbit/s in loop (15 s). Uscita a schermo intero sul monitor HDMI (`--monitor DISPLAY2`,
3840×2160 a 59 Hz). Orologio vero dello show via UDP, con lo show in play. TouchDesigner (DMX Master)
acceso sulla stessa GPU. Log completo in `video-engine/prova-30min.log` (non nel repo).

| | 31 min |
|---|---|
| Crash, seek, blocchi | nessuno; 124 loop del file |
| Scarto dall'orologio | medio **4,63 ms**, massimo **12,50 ms**: sempre sotto un frame (16,9 ms a 59 Hz) |
| Frame saltati di base | circa 10-12 al minuto: un video a 60 fps su un monitor a 59 Hz deve perderne circa 1 ogni 60 refresh per restare a tempo |
| Refresh in ritardo, TD in modalità editor | 6-9 al minuto (0,2%), un vsync (circa 35 ms) |
| Refresh in ritardo, TD bloccato o in cambio di modalità | fino a 314 al minuto (minuti 7-9 e 20-25), massimo 55 ms |
| Refresh in ritardo, TD in **Perform mode** | **0** al minuto (dal minuto 26 alla fine) |

**Esito.**
- **Sincronia:** il criterio "scarto sotto 1 frame" è rispettato per tutta la prova. Anche nei
  minuti peggiori il motore perde frame ma non va mai fuori tempo.
- **Frame persi:** "nessun frame perso" vale solo con TD in Perform mode. Sulla touring la GPU
  integrata è condivisa: TouchDesigner in modalità editor, o quando si blocca, ruba refresh al
  motore video.

**Da fare in fase 1:**
- coda della GPU ad alta priorità e processo a priorità alta;
- frame dal decoder D3D12 direttamente in texture wgpu, senza passare dalla memoria di sistema
  (oggi c'è `d3d11download`);
- in esercizio, TD sulla touring in Perform mode.

## Fase 1 (30/11/2026)

**Fatto:**
- `video-engine/`: canali (fino a 16), scaletta con GO, comandi WebSocket, stato su WebSocket e
  MQTT, modello salvato su disco. Prova della fase 0 sempre possibile con `--file`.
- Priorità alta per il processo e per la GPU (`SetPriorityClass`,
  `D3DKMTSetProcessSchedulingPriorityClass`): sulla touring Windows le concede tutte e due.
- Superficie non sRGB: prima i colori del video venivano codificati due volte (immagine slavata).
- Bridge: proxy `/video-engine` e pagina `/regia/motore` (`plancia/regia/motore.html`, link
  "Stato motore →" dalla Regia). Dall'1/12 è **solo stato e diagnostica**, non manda comandi: uscita
  (refresh, ritardi, grafico degli ultimi 2 minuti), monitor con nome vero e principale, orologio,
  canali, sorgenti dal vivo trovate, registrazione, eventi (errori dei canali, monitor cambiati,
  Regia collegata o persa, motore ripartito, picchi di ritardi). Il motore si comanda dalla Regia.
- Servizio `video` dell'agente sulla touring (`ops/agent/services.local.json`, spento): schermo
  intero su `DISPLAY2`. Se cade l'agente lo riavvia e il motore riprende dal modello salvato.

**Provato sulla touring** (finestra 1280×720, file 1080p60 H.264, `d3d12h264dec`): scaletta di
5 cue con GO, `next`, `out`, file mancante (canale in errore, il motore va avanti), blackout,
master con dissolvenza, pausa, panic; un file si apre in circa 0,6 s. Motore chiuso a forza con un
cue in onda e riavviato: in 3 s di nuovo in onda, con il video alla posizione giusta. 0 refresh in
ritardo durante le prove. Test della logica: `cargo test` (4 test in `engine.rs`).

**Da fare per chiudere la fase 1:** prova lunga a schermo intero sul monitor HDMI comandata dalla
pagina; frame dal decoder D3D12 direttamente in texture (oggi `d3d11download` e copia in memoria).

## La Regia web comanda il motore (30/11/2026)

La Regia web (`/regia/`) resta l'interfaccia e il cervello: dissolvenze, scaletta, timeline, scene,
audio. Con **Uscite dal motore** (pannello Uscite e mapping) l'immagine la fa il motore sulla GPU e
il browser non apre finestre di uscita. Ogni uscita ha il suo **Monitor motore** ("predefinito" =
quello di `--monitor`, cioè DISPLAY2 sulla touring).

| Messaggio (Regia -> motore) | Quando | Contenuto |
|---|---|---|
| `regia.model` | quando cambia | risoluzione, transizione e blend della transizione, uscite (sorgente, ritaglio, bordi sfumati, specchio, luminosità, monitor, mapping), canali (sorgente, bus, blend, adattamento, loop) |
| `regia.frame` | a ogni frame | crossfader, master, e per canale `[fader×timeline, zoom, rotazione, hue, invert, blur, brightness, contrast, saturate, rumore, deformazione, frequenza, tempo, posizione del video, pausa, tinta, velocità]`: gli effetti arrivano già calcolati, audio compreso |

Il motore rifà la catena della Regia (`video-engine/src/comp.rs`): canale (sorgente, zoom,
rotazione, deformazione, rumore, filtri colore) -> bus A e B con i 20 blend mode -> le 7 transizioni
col crossfader -> canali T sopra -> master -> uscite con ritaglio, bordi, specchio, luminosità e
maglia del mapping (omografia + griglia Catmull-Rom, `mapping.rs`). Una finestra per uscita.

- **Video:** solo i file della cartella video (`m:<percorso>`). Il motore segue la posizione del
  video nella Regia e si riallinea oltre 0,4 s.
- **Generatori sulla GPU:** black, solid, testcard (senza la scritta), bars, gradient, plasma,
  tunnel, grid, noise, strobe, particles (700 punti nel campo di flusso della Regia, scie che
  sfumano del 10% a ogni frame).
- **Testo:** lo disegna la Regia, con i suoi font e le sue animazioni, e lo manda al motore come
  WebP con la trasparenza (messaggio binario `[67][canale][WebP]`, sorgente `canvas:text`): fino a
  30 al secondo se è animato, solo quando cambia (e ogni 2 s) se è fermo. Se la Regia si chiude
  resta l'ultima immagine.
- **Webcam e schede di acquisizione** (`cam:<nome>`): il motore le apre con GStreamer (Media
  Foundation) cercando il dispositivo per nome; nome vuoto = la prima. Su Windows una webcam di solito
  la usa un programma alla volta: con il motore collegato la Regia rilascia la sua e la riprende
  spegnendo "Uscite dal motore".
- **NDI** (`ndi:<MACCHINA (Sorgente)>`): `ndisrc` di GStreamer con il runtime NDI 6, direttamente,
  senza il gateway WebRTC; l'audio NDI si scarta.
- **Sorgenti dal vivo:** solo l'ultimo frame arrivato (niente ritardo che si accumula). Se cadono
  (webcam staccata, NDI sparito) il canale va in "errore (riprovo)" e il motore le riapre ogni 3 s.
  Prova del 30/11 sulla touring: mittente NDI di prova con `ndisink`, fermato e riacceso, il canale
  è tornato da solo; uscita a 60 Hz senza ritardi.
- **Ricerca NDI e webcam** (`devices.rs`): il motore cerca di continuo e mette le sorgenti nello stato
  (`sources.ndi`: nome e indirizzo); con le uscite sul motore il selettore NDI della Regia mostra queste
  e la scelta va al motore (niente WebRTC nel browser). L'NDI si apre con nome e indirizzo insieme,
  senza aspettare la ricerca; `ndi:ip:porta` va diretto. Sulla touring la ricerca da sola non trova il
  .73 (troppe interfacce di rete): `--ndi-ips 192.168.1.73` (o `GAIA_NDI_IPS`) la fa cercare anche lì,
  con un file di configurazione NDI solo per il motore (`NDI_CONFIG_DIR`, in `video-engine/cache/ndi`).
- **Prova dell'1/12 con i dispositivi veri:** webcam Logitech C920 trovata dal nome del browser, 1080p30
  in circa 1 s; dal .73 trovate PatchDeck, previewA e previewB, PatchDeck aperta in circa 1 s a 720p30;
  uscita a 60 Hz senza ritardi.
- **Non ancora nel motore** (sull'uscita restano neri, la Regia lo dice): file importati da fuori
  dalla cartella video.
- Se la Regia si chiude il motore tiene l'ultimo stato; lo salva su disco e lo riprende dopo un riavvio.
- Monitor che manca: finestra normale (mai a schermo intero sul monitor della regia) e nuovo tentativo
  ogni 5 s; quando torna, schermo intero.
- Finestra della Regia nascosta: il ciclo continua con un timer (il launcher della Regia toglie il
  rallentamento dei timer di Chrome).

**Anteprime dal motore.** La Regia chiede ogni secondo `{cmd:"preview", want:{pgm:[15,640], A:[6,320],
B:[6,320], c0:[6,240], ...}}` (chiave -> al secondo e larghezza). Il motore le riduce sulla GPU, le
rilegge senza aspettare la GPU, le comprime in JPEG in un thread a parte e le manda come messaggi
binari `[lunghezza chiave][chiave][JPEG]`, solo ai client che le hanno chieste; a un client lento va
solo l'ultima per chiave. Con le anteprime la Regia non compone più niente da sola (programma, bus,
miniature dei canali, uscite ed editor del mapping partono dalle immagini del motore): il suo lavoro
per frame scende da 4,8 a 1,4 ms (prova del 30/11).

**Anteprime NDI (8/12/2026, `src/ndi_preview.rs`).** Con la chiave `ndi:<nome>` (nome come nell'elenco
`sources.ndi`, oppure `ip:porta`) il motore apre un ricevitore NDI solo per l'anteprima, anche se la
sorgente non è in nessun canale: flusso ridotto del mittente (`bandwidth=0`), RGBA alla larghezza e al
ritmo chiesti, poi la stessa coda JPEG delle altre anteprime. Senza GPU e senza toccare il giro di
disegno. Si chiude 5 s dopo l'ultima richiesta, e se cade si riapre dopo 5 s. Lo stato ha
`ndi_previews` (nome -> "ok" / "in attesa" / errore). La Plancia lo usa per proiettori e LED wall con
sorgente NDI (prima passava dal Video Service, che nelle installazioni Gaia Show non c'è). Provato con
una sorgente NDI di GStreamer: 12 al secondo a 640×360, anche attraverso il bridge.

**Più richiedenti (3/12/2026).** Ogni richiesta porta `from` (`regia-nativa`, `regia-web`,
`plancia-<id>`): il motore tiene le richieste di ciascuno per 3 s e fa l'unione (per chiave il ritmo e
la larghezza più alti), così la Plancia che mostra il programma su un LED wall o un proiettore del
Palco (sorgente **Motore video**, `sourceType:"engine"`, riferimento vuoto = `pgm`, oppure `A`, `B`,
`c0`…) non toglie le anteprime alla Regia. Senza `from` vale come un richiedente unico (motori e Regie
vecchie). Senza anteprime da 1,5 s torna a comporre nel
browser. 

**Tempo dei video senza il browser.** Con le immagini dal motore l'elemento `<video>` della Regia
resta in pausa (il browser non decodifica più) e sopra ci va un orologio con la stessa interfaccia:
`currentTime`, `paused`, `ended`, `seeking`, `play()`, `pause()`; `loop` e `duration` restano quelli
veri, la velocità è quella del canale. Scaletta, timeline e scrub non cambiano. Il motore segue la
posizione: oltre 0,4 s salta, sotto la recupera poco alla volta (circa 1 s). Se le immagini del
motore smettono di arrivare, il video vero riparte dalla stessa posizione. Prova del 30/11 con la
Regia vera: 0 frame decodificati dal browser in 2 s (98 con il motore spento), scarto tra Regia e
motore 0,03 s, salto a 12 s seguito.

**Registrazione dal motore** (`video-engine/src/rec.rs`). Con le uscite sul motore il pannello
Registrazione della Regia registra dal motore: `{cmd:"rec.start", src, fps, br, audio, name}` e
`{cmd:"rec.stop"}`, stato in `state.rec`. Sorgente: programma, bus A/B, un canale o un'uscita come
esce (ritaglio, bordi, mapping; alla risoluzione della sua finestra, al massimo 3840). La GPU
converte in NV12 e i frame si rileggono da 3 buffer senza fermare il disegno (encoder lento: si
perde un frame, il motore va avanti). Encoder H.264 hardware (`amfh264enc` sulla touring, poi
NVIDIA, Intel, Media Foundation, `x264enc`), MP4 frammentato (leggibile anche se il motore cade),
in `media/video/registrazioni/`: si scarica dal link nel pannello e si rimette su un canale. Un nome
che c'è già diventa `_2`, `_3`... Audio facoltativo: quello che suona la scheda predefinita di
Windows (loopback), mescolato a un silenzio continuo (in silenzio il loopback non manda dati e il
muxer si fermerebbe), senza usarne l'orologio; se la cattura audio cade la registrazione continua
con il video. Alla chiusura del motore il file si chiude. Prova dell'1/12 dalla Regia: programma
1280×720 e uscita mappata 1440×810 a 30 fps con audio, file completi; 30 s senza frame persi.

**Griglia del mapping sull'uscita** (tasto G e "Identifica" della Regia): linee a 8 divisioni
disegnate nelle coordinate della maglia, quindi seguono prospettiva e deformazioni, e i punti da
regolare (quattro angoli nel corner pin, i punti della griglia nella mesh) con il punto selezionato
nell'editor più grande e pieno. Non finisce nelle registrazioni.

**Scelta del monitor** (`--monitor`, `monitors.rs`). Windows numera gli schermi (`\.\DISPLAY1`,
`2`...) e la numerazione cambia ricollegando i cavi: l'1/12 l'HDMI è passato da DISPLAY2 a DISPLAY1 e il
motore, puntato su "DISPLAY2", è finito a schermo intero sul monitor principale della regia. Ora:

- `esterno` (predefinito): il primo monitor che non è il principale; senza monitor esterni finestra
  normale e nuovo tentativo ogni 5 s, mai a schermo intero sul desktop;
- `principale`, un numero (ordine di winit), il **nome vero** dall'EDID (es. `PC Monitor`), il
  codice del monitor (es. `IWB0000`) o `\.\DISPLAYn`. Nome vero e codice non cambiano quando Windows
  rinumera;
- ogni 5 s il motore controlla che ogni uscita sia sul monitor giusto: se Windows rinumera, rimette
  le finestre al loro posto; se il monitor sparisce, finestra normale finché non torna;
- nello stato `monitors` ha nome vero, codice, dimensioni e principale; nella Regia la scelta del
  monitor salva il nome vero.

Sulla touring l'1/12: principale = ASUS MB16AMTR (portatile), esterno = "PC Monitor" HDMI 4K.

**Audio NDI (1/12).** L'audio delle sorgenti NDI passa dal motore audio, come dice il contratto:
il motore video non suona niente.

- Ogni sorgente NDI con audio ha un ramo `ndisrcdemux` → 48 kHz stereo float → appsink, che riempie
  una coda (`video-engine/src/audio.rs`).
- Un thread a orologio (48 kHz di tempo reale) mescola le code a pacchetti di 128 frame e manda il
  flusso VBAN **"Video"** (float 32) a `127.0.0.1:6981`. Senza sorgenti NDI aperte non manda niente.
- **L'audio segue l'immagine:** guadagno = fader del canale × peso del bus (A = 1 − crossfader,
  B = crossfader, T e timeline del motore = pieno) × master video; blackout = muto. Legge
  quadratica, come i fader della Console.
- Deriva fra l'orologio della sorgente NDI e quello del PC: quando la coda esce da 40 ± 10 ms si
  legge un frame in più o in meno per pacchetto.
- Opzioni: `--audio-out [IP:]PORTA` (default `127.0.0.1:6981`, `off` = l'audio si scarta),
  `--audio-name NOME`. Stato: `audio` {to, name, packets, feeds, level}.
- Nel motore audio diventa la striscia **VIDEO** della Console (vedi docs/console-audio.md).

Provato sulla touring con una sorgente NDI di prova con un tono a 440 Hz (0,3):
- nella striscia arriva 0,3 e sul master 0,173 (0,3 × 0,8² × 0,9), senza pacchetti persi;
- fader 0,5 → 0,043; blackout e fader 0 → silenzio.

### Audio dei file verso la Console (27/12/2026)

La stessa striscia porta anche l'audio dei file, se lo si accende nella Regia App (pannello Audio,
**Audio verso la Console**). Due interruttori, spenti di base e salvati nel set (`ao.con`):

| interruttore | cosa passa | segue |
|---|---|---|
| **Audio dei video** (`clips`) | il suono dentro i file video dei canali, della scaletta e della timeline | fader × bus × crossfader × master × volume del canale; muto del canale; "Audio del video: no" della clip |
| **Cue e tracce audio** (`tracks`) | i cue audio della scaletta e le tracce audio della timeline | il loro volume e le loro dissolvenze × master |

- Spenti: tutto come prima, alla Console non arriva niente e i file audio non si aprono.
- **Doppio brano:** se una traccia audio della Regia è anche nella Console, con `tracks` acceso si sente
  due volte. Il motore non lo può sapere: si sceglie chi la suona.
- I file sono a legge lineare (come nella Standalone: un set suona uguale), l'NDI quadratica.
- L'app Show manda gli interruttori del set insieme al montaggio: un set che non li ha li spegne.
- Anticipo sull'immagine 60 ms (`LEAD_CON`), stimato dalle code: da controllare a orecchio.
- Comando `{cmd:"aout", con:{clips, tracks}}`, stato `au.con` {clips, tracks, peak}.
- Provato con un motore audio di prova: 0,5 nel file, 0,5 al meter della striscia, nessun pacchetto perso.

**Ricerca NDI dalla Regia App (27/12).** `{cmd:"ndi.ips", ips:"a,b"}` salva gli indirizzi in
`cache/ndi/regia-ips.json`; valgono dal riavvio del motore e da lì vincono su `--ndi-ips`
(campo vuoto = solo la ricerca automatica). Stato: `sources.ndi_ips`.

Ritardo aggiunto all'audio: circa 80 ms (due code da 40 ms), da controllare a occhio con una
sorgente vera. Una ghost pad automatica agganciava l'ingresso della coda audio e l'audio NDI non si
collegava ("Delayed linking failed"): ora c'è solo la ghost pad del video, creata a mano.

**Meno lavoro per frame (1/12).** I frame decodificati non si copiano più in memoria del motore:
il buffer di GStreamer resta mappato e si carica sulla GPU direttamente da lì. Lo scaricamento dalla
GPU usa `d3d12download` (il decoder hardware sulla touring è `d3d12h264dec`), con `d3d11download` come
riserva (`GAIA_VIDEO_DOWNLOAD` lo sceglie a mano). Misura: dissolvenza a metà tra due video 1080p60
(uno a 32 Mbit/s), uscita 4K, TouchDesigner acceso, 30 s.

| | CPU del motore | refresh | in ritardo | saltati |
|---|---|---|---|---|
| prima | 11,6 % | 59,9/s | 0 | 2-4 |
| senza copia, `d3d11download` | 5,6 % | 59,9/s | 0 | 4 |
| senza copia, `d3d12download` | 4,5 % | 59,9/s | 0-1 | 4-6 |

Lo zero copie vero (frame che restano sulla GPU, GStreamer e wgpu sullo stesso dispositivo D3D12) per
ora non serve: l'uscita era già a regime e la CPU è scesa del 61 %. Da riprendere se la touring va
in affanno con più video insieme.

**Da fare:** audio NDI (sopra).
## Traccia VIDEO MOTORE nella timeline della Plancia (1/12/2026)

> **Tolta il 23/12/2026.** Il motore accetta ancora `tl.set` / `tl.fx` ma non fa niente; il bridge,
> l'app Show, la Regia nativa e gaia-link non li mandano più. Il video dello show è il montaggio della
> Regia (`vtl.*`): CONVERTI nella corsia REGIA, la timeline da descrizione e l'export ne fanno uno dalla
> vecchia traccia. Sotto resta la storia.

Il video dello show si monta nella timeline della Plancia, accanto a luci, laser e audio, e lo esegue
il **motore da solo** seguendo l'orologio dello show: non serve la Regia aperta, né la pagina della
Plancia, né il bridge una volta mandato l'elenco.

- **Cue** (`layout.engineVideoTimeline = {active, cues:[{time, label, fade, until?, src, in?, loop?}]}`):
  all'istante `time` parte `src` (file della cartella video `m:…`, generatore, `ndi:…`, `cam:…`) con
  una dissolvenza incrociata di `fade` secondi su quella prima; `stop` sfuma a nero; `until` (bordo
  destro del blocco) la fa finire prima della cue dopo; per i file `in` (punto di partenza) e `loop`.
- **TIMELINE / LIVE** come le altre tracce: in LIVE la traccia non si vede.
- **Bridge** (`plancia/engine-video-timeline.js`): trasforma le cue in clip a tempo `{t, d, fi, fo, src,
  in, loop}` e li manda al motore (`tl.set`) quando cambiano e quando il motore si ricollega; manda
  alle pagine lo stato (`engine_vtl`: motore collegato, clip in onda, sorgenti NDI e webcam per la
  scelta della sorgente).
- **Motore**: un gruppo di 4 canali tutto suo (numeri da 100, separati da quelli della Regia); apre
  ogni clip un secondo prima, lo chiude finito; un elenco rimandato uguale non riapre i file già
  aperti. La traccia si disegna **sopra** il mix della Regia. Salvata nel modello del motore: dopo un
  riavvio riprende da sola.
- **Effetti sulla timeline** (2/12): gli effetti dei canali della Regia non valgono per le clip della
  timeline (sono canali a parte, disegnati sopra). `{cmd:"tl.fx", fx?:{...}|"reset", on?}` mette gli
  stessi effetti di `ch.set` su tutte le clip, applicati solo con `on:true`; stato in `tl.fx` /
  `tl.fx_on`, salvati nel modello (anche `tl.set` accetta `fx` e `fx_on`; quello del bridge non li
  manda e non li tocca). Nella Regia nativa: striscia TIMELINE.
- La traccia compare nella timeline quando il motore è collegato (o se ha già delle cue).

## Modello (ripreso da Regia)

- **Canale** (fino a 8):
  - sorgente: `file` (percorso in `VIDEO_DIR`), `ndi` (nome), `capture` (dispositivo),
    `color`, `test`;
  - parametri: bus `A`/`B`/`T` (sempre sopra), opacità, blend, loop, punto di inizio e di fine,
    velocità.
- **Bus A/B:** crossfader `xf` 0..1, transizione (`cut`, `dissolve`, più avanti altre), durata,
  `master` 0..1.
- **Scena:** fotografia di canali e bus (8 posti, come Regia).
- **Scaletta:** cue `{name, src|ch, bus, fi, xo, fo, end: hold|loop|next|out, dur, scene}` con GO e
  BACK.
- **Timeline:** clip per canale `{t, d, src, fi, fo, in, op}` e automazioni `{path, keys}`. Il tempo
  è quello dell'orologio dello show.
- **Uscita:** `{id, name, monitor, res, src: pgm|A|B|ch:N, map: {corners[4], n, off[n*n]}}`, cioè un
  quad con quattro angoli più una griglia di deformazione n×n, la stessa di `plancia/mapping/mapping-core.js`.

Il motore salva il suo modello in `video-engine/cache/model.json` (a ogni cambio, e ogni 5 s con un
cue in onda) e dopo un riavvio riparte da lì: canali alla loro posizione e cue in onda senza rifare
il GO. Da fare: salvarlo anche nel progetto della Plancia (`layout.video`), che lo manda al motore
quando si apre un progetto.

## Protocollo

**Comandi:** WebSocket JSON su `127.0.0.1:8791`. I tablet e le pagine passano dal bridge della
Plancia: `ws://<plancia>:8080/video-engine` (proxy verso il motore). Più avanti gli stessi comandi
via OSC, per MIDI e APC40.

Fatti nella fase 1 (`video-engine/src/engine.rs`):

| Comando | Effetto |
|---|---|
| `{cmd:"model.set", model:{channels, cues, sb, master}}` | modello; ogni parte è facoltativa. `channels` è un array di canali (1-16) con i campi di `ch.set`: un campo che manca non cambia |
| `{cmd:"model.get"}` | risponde `{type:"model", model}` |
| `{cmd:"ch.set", ch, src?, fader?, fade?, bus?, fit?, loop?, speed?, color?, hue?, blend?, fx?, sync?, t?, in?}` | parametri di un canale; `fx` = effetti (2/12, Regia nativa): oggetto con solo le chiavi da cambiare tra `zoom` (0,25-4), `rot` e `fhue` (±180), `hspin` (±360 gradi al secondo, la rotazione della tinta la anima il motore), `sat` e `con` (0-300), `bri` (0-200), `inv`, `noise`, `deform` (0-1), `blur` (0-40 px), `dfreq` (1-20), oppure `"reset"`; un `regia.frame` della Regia web li sovrascrive con i suoi; `fade` = secondi della dissolvenza del fader; `hue` = tinta dei generatori in gradi (dà anche il colore di `solid`), `blend` = modo di fusione (nomi della Regia web: `screen`, `difference`...); `sync:"clock"` aggancia il canale all'orologio dello show (`pos = clock - t + in`) |
| clip a tempo: `ch.set` con `sync:"clock", t, d, fi?, fo?, op?, in?` | timeline: il canale si accende da solo da `t` a `t+d` secondi dell'orologio dello show, entra in `fi` e sfuma in `fo`; regge play, pausa e salti della Plancia. Prova del 30/11: 3 video a 0, 8 e 16 s con 2 s di dissolvenza, comandati dal play della Plancia |
| `{cmd:"ch.load", ch, src, start?, loop?, ...}` | carica una sorgente da capo (o da `start`); il file si apre in un thread, la dissolvenza parte quando è pronto |
| `{cmd:"master", v, fade?}` / `{cmd:"blackout", on?}` | master con dissolvenza; nero subito (senza `on` inverte) |
| `{cmd:"xf", v, fade?}` | crossfader A/B (0 = A, 1 = B), con dissolvenza fatta dal motore a ogni frame (1/12, Regia nativa: AUTO e CUT) |
| `{cmd:"ch.count", n}` | numero dei canali (1-16) |
| `{cmd:"cue.go", i?}` | lancia il cue in standby, o il cue `i` |
| `{cmd:"cue.back"}` | rilancia il cue prima di quello in onda |
| `{cmd:"cue.goto", i}` | sposta lo standby senza lanciare |
| `{cmd:"cue.pause", on?}` | pausa del cue in onda (tempo del canale e del cue) |
| `{cmd:"panic", t?}` | tutti i canali a zero in `t` secondi (2 di default), nessun cue in onda |
| `{cmd:"state"}` | risponde subito con lo stato |

**Stato per il mixer (1/12):** ogni canale ha anche `blend`, `hue`, `fx` (2/12) e `fader_to` (dove sta andando la
dissolvenza del fader, `null` se ferma); `mix` ha `xf`, `xf_to`, `master_to`, `trans` e `tblend`.
Il modello salvato tiene i valori di adesso anche quando arrivano da comandi singoli, e durante una
dissolvenza tiene dove sta andando: al riavvio non tornano quelli dell'ultimo `regia.frame`.

Ogni comando risponde `{type:"ok", cmd, id}` o `{type:"error", cmd, id, error}` (`id` è quello del comando, se c'è).

**Sorgenti:** `m:<percorso>` nella cartella video della Plancia (`VIDEO_DIR`, `media/video`; niente
`..`), un percorso assoluto, `black`, `solid` (colore `color` `#rrggbb`), `testcard`. Video
H.264/HEVC e immagini (png, jpg, bmp, gif, webp, tif). Gli altri generatori della Regia web
(plasma, tunnel, testo…), webcam e NDI: il canale resta nero e lo stato dice "non supportato dal motore".

**Scaletta:** stessi cue della Regia web (`{name, src, ch, bus, fi, xo, op, end, fo, dur}`) e stessa
logica di `showGo`/`showTick`: il cue va sul suo canale o sul primo libero, il fader va a `op` in
`fi` secondi, gli altri canali si spengono in `xo` (`-1` = restano). Fine: `hold` resta (con `dur`
si ferma sul frame), `loop`, `next` lancia il cue dopo in anticipo del suo `fi`, `out` sfuma a nero
in `fo`. `dur` 0 = tutto il file.

**Livelli:** bus A e B per indice di canale, poi T sopra; opacità = fader × master. Il crossfader
A/B è della fase 2. Adattamento `cover` (Riempi), `contain` (Intero), `stretch`.

**Stato:**

- `{type:"state"}` sul WebSocket 4 volte al secondo (e subito dopo ogni comando);
- retained su MQTT `gaia/devices/<id>/video_state` ogni secondo;
- salute dell'orologio su `gaia/show/clock/report/<id>-video` ogni 2 s (pannello ⏱ della Plancia);
- contenuto: canali (`src, status, fader, bus, fit, loop, pos, dur, fps, size, decoder, skipped`),
  `live` (cue in onda: `i, ch, name, el, dur, paused, held`), `sb`, `master`, `blackout`, `out`
  (`monitor, res, refresh, fps, late` nell'ultimo secondo, totali, GPU), `clock` (`master, via,
  pos, playing, err_ms`).

**Da fare:** `xf`, `take`/`cut` (fase 2), scene (`scene.recall`/`scene.store`), `out.set`/`out.map`
(fase 3), anteprime.

**Anteprime (da fare):**

- JPEG piccoli (320 px) a richiesta, al massimo 5 al secondo per canale e per PGM;
- oppure un'uscita NDI di anteprima a bassa risoluzione.

Le interfacce non decodificano mai il video vero.

## Scene del mixer (2/12/2026)

8 scene come la Regia web (snap/recallScene), tenute dal motore e salvate nel modello (`scenes`):
- `{cmd:"scene.save", k}`: foto di adesso: crossfader, master, transizione e per ogni canale fader,
  blend, bus (`ab`), tinta, velocità, effetti e reattività audio. La sorgente dei canali no.
- `{cmd:"scene.go", k, fade}`: bus, blend e bande della reattività subito; fader, crossfader e master
  con le loro dissolvenze; tinta, velocità, effetti e quantità della reattività animati dal motore
  nello stesso tempo (curva come le altre dissolvenze). Un canale toccato a mano durante il richiamo
  (`ch.set` con fx, hue, speed o aud) smette di animarsi.
- `{cmd:"scene.clear", k}`; `{cmd:"scene.set", k, scene}` mette una scena nel formato della Regia web
  (per importare i suoi set).
- Stato: `scenes: {full:[8 bool], last, running}`.

## Testo disegnato dal motore (2/12/2026)

Sorgente `"text"` di un canale (`ch.set` con `src:"text"` e `txt:{...}`): il motore disegna il testo
da solo (`src/text.rs`) con lo stile della Regia web (defTxt): `t`, `font` (i 10 della Regia web),
`w` (400/700), `size` (% dell'altezza, 1,5-40), `lh`, `col`, `ol` (contorno), `olc`, `bg` (none, band,
full), `bgc`, `align`, `valign`, `up` (maiuscolo), `anim` (none, pulse, type, lines, words, crawl,
roll). Fermo: si ridisegna quando cambia; animato: 30 volte al secondo, in un thread a parte ("testo"),
e l'immagine va nel canale come quelle della Regia web. Resta a Regia chiusa e nel modello salvato
(`channels[].txt`). Caratteri in `fonts/` compilati nell'eseguibile (fonts/LEGGIMI.txt). La Regia web
continua a mandare il suo testo come prima (`canvas:text`, WebP).

## Reattività audio (2/12/2026)

Il suono muove gli effetti dei canali dentro il motore (prima lo faceva solo la Regia web nel browser):
resta anche a Regia chiusa. `src/audio_in.rs`, regolazioni in `engine.rs`.

- **Sorgente** (`{cmd:"audio.in", src}`), scelta per show:
  - `"motore"`: il mix della Console dal motore audio in VBAN sulla porta UDP **6982**
    (`--audio-in-port`). Il motore audio lo manda con `--vban ...,127.0.0.1:6982` (la stessa copia
    che va alle luci: dopo fader e crossfader, prima del master). Qualunque flusso su quella porta.
  - `"in:NOME"`: un ingresso della scheda (microfono, linea), aperto col DeviceMonitor di GStreamer;
    `"in:"` = quello predefinito di Windows. Gli ingressi trovati sono nello stato, `sources.mics`.
  - `"off"`: spenta.
- **Analisi** come l'AnalyserNode della Regia web: FFT di 2048 campioni (Blackman), ampiezze smussate
  0,35, dB tra -90 e -20, bande bassi 30-150 Hz, medi 150-2000, alti 2000-12000 (circa 47 volte al
  secondo). A ogni frame (audioTick): guadagno sopra 0,06 (`gain`, 1,8), rilascio (`release`, 0,6),
  livello = 0,45 bassi + 0,35 medi + 0,2 alti, colpo quando i bassi superano la media per `beat`
  (1,4) + 0,03, al massimo ogni 180 ms, poi si spegne.
- **Per canale** (`ch.set` con `aud: {scale|noise|deform|color|spin: {b, a}}`, `b` tra off, low, mid,
  high, level, beat; `"reset"`): scala ×(1 + v), rumore e deforma + v, colore + v × 180°, rotazione
  del colore fino a 720°/s in più (computeEff della Regia web). Un `regia.frame` della Regia web la
  spegne (manda gli effetti già calcolati).
- **Stato:** `audio_in: {src, gain, release, beat, env:[bassi, medi, alti, livello, colpo], ok, err,
  from}`; ogni canale `aud`. Salvati nel modello (`audio_in` e `regia.model.ch[].aud`).
- Prova (2/12, motore di prova): VBAN finto con un colpo di 60 Hz ogni mezzo secondo: bassi 0,46-0,79,
  colpo a ogni battuta, plasma di CH2 con scala e rumore che seguono.

## Orologio

Il motore è un follower dell'orologio dello show: UDP `47810`, o `gaia/show/clock/state` come
riserva.

- **Posizione di un clip:** `pos = clock.pos - clip.t + clip.in`.
- **Scarto sotto 1 frame:** correzione lenta di velocità (±0,5%).
- **Scarto oltre 2 frame:** seek preciso.
- **Pausa o stop del master:** il motore si ferma sul frame.
- **Health:** manda `report/<id>` come gli altri follower, così compare nel pannello ⏱ della
  Plancia.

## Fasi e criteri

| Fase | Cosa | Fatta quando |
|---|---|---|
| 0 | prova tecnica: file → `d3d11h264dec` → `appsink` → texture → finestra a schermo intero, segue l'orologio | 1080p60 senza frame persi per 30 min sulla touring; scarto dall'orologio sotto 1 frame |
| 1 | un'uscita, canali, scaletta con GO, comandi WS, stato | Regia web comanda il motore e non mostra più video vero |
| 2 | bus A/B, transizioni, master, blackout | transizione senza scatti con due 1080p60 |
| 3 | 2 uscite e mapping (angoli + griglia) | due proiettori, mapping salvato nel progetto |
| 4 | NDI in ingresso e anteprima NDI | sorgente NDI dal PC .73 in un canale |
| 5 | interfaccia nativa (Qt/QML o Slint) | stessa interfaccia della Console Audio nativa |
| — | Mac | compila e gira con `vtdec` e Metal |

**Solidità, da rispettare in ogni fase:**

- Il motore parte da solo con il servizio della macchina (come `gaia-audio` in `ops/agent`).
- Se cade, si riavvia e riprende dall'orologio entro 3 s.
  - **Stato sulla touring (1/12):** servizio `video` dell'agente (`--monitor esterno --ndi-ips
    192.168.1.73`), acceso.
  - **Riavvio automatico:** lo fa il watchdog dell'agente, acceso l'1/12 (prima era spento per
    tutti i servizi). Per il motore video c'è il **watchdog veloce** (`"watchdog_fast": true` nel
    manifest): controllo ogni secondo e rilancio immediato, senza lo stop che cercava l'orfano con
    PowerShell. Gli altri servizi restano a 30 s.
  - **Avvio del motore da 2,1–2,7 s a 0,7–0,9 s:** il blur è un passaggio separato. Prima lo shader
    dei canali chiamava la sorgente 13 volte e il compilatore DirectX (FXC) duplicava tutti i
    generatori: 2 s di compilazione a ogni avvio, ora 0,45 s. DXC sarebbe più veloce, ma vuole la
    libreria ATL dei Build Tools, assente sulla touring. Il log del motore scrive i tempi di avvio
    (GPU e shader).
  - **Misure (1/12, chiusura forzata con il motore in onda):**
    - comandi di nuovo raggiungibili in 1,9–2,3 s;
    - uscita a regime (un secondo intero sopra 50 refresh) in 3,1–3,5 s, quindi immagine di nuovo
      sul monitor in circa 2–2,5 s.
    - Prima: 33 s.
  - **Sipario nero** (`gaia-video --curtain --monitor esterno`, `curtain.rs`, servizio dell'agente
    `video_curtain` con watchdog veloce): finestra nera a schermo intero sul monitor delle uscite,
    sempre **sotto** le altre. Se il motore cade, al posto del desktop si vede nero. Non apre porte e
    si ridisegna solo quando serve; segue il monitor se Windows rinumera gli schermi.
  - **Prova dell'1/12, chiusura forzata con il sipario acceso:** monitor esterno nero da 0,1 a 1,2 s,
    poi di nuovo l'uscita del motore da 1,4 s.
- Un file che manca o non si apre lascia il canale nero e lo dice nello stato; non ferma il motore.
- Nessuna allocazione o I/O di disco nel thread di render.

## Prerequisiti sulle macchine

- **GStreamer 1.28.9 MSVC x86_64**, runtime e sviluppo. Installato sulla touring il 30/11 con
  `winget install gstreamerproject.gstreamer`, per l'utente, in
  `%LOCALAPPDATA%\Programs\gstreamer\1.0\msvc_x86_64`. Per compilare `gstreamer-rs` serve `pkg-config`
  che punta a `lib\pkgconfig`.
- **NDI Runtime** per i plugin NDI.
- **Rust + MSVC Build Tools** solo dove si compila; sulle macchine dello show basta l'eseguibile.

## Dicembre 2026: effetti, generatori, standby, verifica

Sezione di riferimento per le aggiunte dopo il 10/12 (Regia Standalone 0.8 e seguenti). Tutto passa
da `ch.set` sul canale, come gli altri campi; le interfacce sono la Regia nativa e la Regia web.

| Cosa | Dove | Comando / stato |
|---|---|---|
| **Ritaglio per canale** (22/12, 0.8.5) | `engine.rs` `apply_crop`, prima del riempimento | `ch.set {crop:{l,t,r,b}}`, fino al 45% per lato |
| **Profondità** (22/12): finta, dalla luminanza | `comp.rs` `SH_DEPTH`, passaggio dopo il blur | `fx.depth` 0..1, `fx.dsty` 0 Kinect, 1 Linee, 2 Punti |
| **Stereo** (22/12) | stesso passaggio | `fx.stereo` 0..1, `fx.smode` 0 anaglifo, 1 affiancato |
| **Tessuto** (22/12): la pagina `tessuto_v5` di Nicola portata in WGSL, dal 24/12 la **v8** (granuli `gran`/`gsize`, bersagli dell'audio `dbass`… e kick `akick`) | `tessuto.rs` (generatore 13) | `ch.set {tes:{...}}`, stessi nomi e limiti della pagina; colori dalla tinta del canale; audio dalle bande del motore |
| **Spectra** (22/12): analisi audio, 11 viste + griglie | `spectra.rs`, CPU con tiny-skia in un thread a 30 fps, arriva come `Kind::Canvas` | sorgente `spectra`, `ch.set {spx:{view,pal,log,gain,speed,labels}}`; audio da `audio_in.rs` |
| **Corde cinetiche** (23/12): la pagina `gen/corde.html` (string art, 6 figure che si trasformano, 22 movimenti) | `corde.rs` (generatore 14): i segmenti si calcolano sulla CPU a ogni frame (0,03 ms di base, 0,2 ms con 2160 linee), la GPU li disegna come quadrilateri con antialias, in ordine | `ch.set {cde:{...}}` con i nomi della pagina (`speed`, `lines`, `fans`, `pal` 0-11, `round`, `lock`, i 22 movimenti, `akick`/`abass`/`amid`/`ahigh`); `cde:{mix:"proiezione"\|"live"\|"libero"\|"caso"\|"zero"}` = combinazione pronta. Audio: bande del motore se l'audio è acceso (al posto del microfono). Tolti: segui il mouse, colori personalizzati, export. Prima su CPU: 40 ms a frame di base, fino a 2 s |
| **Creste** fase 1 (23/12): la pagina `gen/creste.html` (Creste Video V13) | `creste.rs` (generatore 15): il campo di ogni seed si calcola in Rust su un thread (0,15-1 s, stessi numeri della pagina: stesso seed = stessa immagine), sale sulla GPU in 6 strisce (niente scatti) e lo shader lo anima con l'onda della pagina; le 13 tavole SU/P sono in `video-engine/data/creste_tavole.bin` (dalla riga `pages` della pagina). L'onda di colore è anche un effetto su ogni canale (`p_crs`, dopo il canale e prima del blur) | `ch.set {crs:{...}}`: effetto `fx` 0/1, `mix`, `con`, `bri`, `period` (s), `amp`, `phase`, `duo`, `dark`/`light` (#rrggbb), `mode:"classic"\|"duo"` (valori di partenza dei due pulsanti), `swap:true`; generatore `shape` 0-8 (6 Casuale, 7 SU/P, 8 Nuvole), `seed`, `plate` (0 dal seed, 1-13), `relief`, `fog`, `power`, nuvole `cover`/`size`/`detail`/`sun`/`wind`/`dir`, `loop` (s), `seq` 0 fisso / 1 temporizzato / 2 a ogni loop, `every` (s). La sequenza è deterministica (stessi seed su ogni macchina) e il campo del passo dopo si prepara prima. **Fase 2** (23/12): particelle della pagina su ogni sorgente (`creste::Px`, dopo l'onda e prima del blur; stessi numeri a caso della pagina, istanze sulla GPU): `px` 0 spente / 1 sulla superficie / 2 solo particelle, `pxsrc` 0 superficie / 1 contorni / 2 luci / 3 ombre, `pxcol` 0 dalla superficie / 1 `tint`, `count` 1-100 (x 1700), `psize`, `pmove`, `opac`, `gate`, `base`. Sul 780M: densità 44 senza ritardi, 100 con raggio 6 qualche frame perso |
| **Tessuto Lava** (23/12): la pagina `tessuto_lava_v2.html` (Tessuto Lava v2) | `lava.rs` (generatore 16, sorgente `lava`): la simulazione della pagina passo per passo in WGSL (semina, tre sfocature separabili, velocità con turbolenza, aggiornamento dell'altezza, luce a cinque colori, particelle 256×256 a istanze), stesse coordinate della pagina (solo il disegno finale capovolge la y). Altezza e sfocature a 32 bit filtrabili se la scheda ha `FLOAT32_FILTERABLE` (il motore lo chiede), se no a 16 come la pagina senza `OES_texture_float_linear`. Audio dalle bande del motore (bassi, medi, alti, kick: lo snare il motore non lo ha), quantità a zero di partenza | `ch.set {lava:{...}}` con i nomi e i limiti della pagina: `vel` `spinta` `deriva` `derivax` `turb` `respiro`, `rilievo` `scala` `allunga` `gonfia` `pieghe` `focolai` `grinze` `passo` `morbido`, `grana` `granadim` `fibra` `pelle`, `inv` 0-3 `invq` `sat` `contr` `lum` `tinta` `giro` `luce` `solchi` `lucido`, `pquant` `pdim` `pvel` `pint`, `mix` `dis` (s), `col`/`colB` (5 colori: piano, alto, basso, destra, sinistra), audio `dbass`/`dmid`/`dhigh`/`dkick` (bersaglio 0-14 della pagina, 7 = bolla nuova a ogni kick) e `abass`/`amid`/`ahigh`/`akick`, `res` 0 540 / 1 720 / 2 1080 righe; comandi `restart`, `swap`, `invert`, `"reset"`. Sul 780M 60/s senza ritardi a 720 con tutte le particelle e a 1080 senza; 1080 più tutte le particelle grandi è troppo |
| **Tessuto Cellule** (24/12): la pagina Tessuto Cellule v2 | `cellule.rs` (generatore 17, sorgente `cellule`, parametri nell'oggetto `cellule`): flusso con stato sulla GPU, sette forme, gocce e onde, tessuto a cellule, volume, blur, mosh, scia, RGB, bagliore. Base comune delle pagine in `pagina.rs` (parametri, palette, passaggi). Comandi: `restart`, `goccia`, `onda`, `taglio`, `swap`, `invert`. Non portati: mouse, SVG, snare, comandi a colpi, preset audio |
| **Tessuto Testi** (24/12): la pagina Tessuto Testi v2 | `testi.rs` (generatore 18, sorgente `testi`, parametri nell'oggetto `testi`, più le stringhe `frasi`, `parole` e `file`): fino a 800 righe di lettere nello spazio in nove forme, un rettangolo per lettera; tagli, riquadri specchiati, datamosh lungo il moto vero, scia, bagliore. Righe e atlante dei caratteri in `lettere.rs`, in un thread a parte. Comandi: `restart`, `nuovi` (testi nuovi), `pulisci` (datamosh), `taglio`, `swap`, `invert`. Non portati: mouse, SVG, snare, comandi a colpi, preset audio, libreria dei testi salvati |
| **Tessuto Veli** (24/12): la pagina Tessuto Veli v3 | `veli.rs` (generatore 19, sorgente `veli`, parametri nell'oggetto `veli`): fino a tre milioni di punti in uno o più veli, otto forme di partenza piegate dal rumore, con strappi, nodi e buchi; si vedono come punti, fili o trama; scia, mosh, bagliore. Comandi: `restart`, `swap`, `invert`, `taglio` |
| **Tessuto Corde** (26/12): la pagina nuova `gen/corde.html` | `corde2.rs` (generatore 20, sorgente `corde2`, parametri nell'oggetto `corde2`): ventagli di corde tese, dieci figure che passano una nell'altra, corde con rilievo e trefoli, camera in 3D, specchio; blur, scia, mosh, separazione RGB, bagliore. Nove colori per palette (otto e il fondo). Comandi: `restart`, `swap`, `invert`, `taglio`, `onda`. Le "Corde cinetiche" (`corde`) restano com'erano |
| **Tessuto Creste** (26/12): la pagina nuova `gen/creste.html` | `creste2.rs` (generatore 21, sorgente `creste2`, parametri nell'oggetto `creste2`): file di creste dalla lontana alla vicina, col rumore di Creste V13; luce sui versanti, filo di luce, grana, linee, cammino fra le creste, specchio; blur anche di profondità, scia, mosh, separazione RGB, bagliore. Otto colori per palette. Comandi: `restart`, `swap`, `invert`, `taglio`, `dritta`, `onda`. Le creste di prima (`creste`, anche effetto su ogni sorgente) restano com'erano |
| **Tessuto Rilievo** (26/12): la pagina nuova `gen/rilievo.html` | `rilievo.rs` (generatore 22, sorgente `rilievo`, parametri nell'oggetto `rilievo`): paesaggio in controluce visto da una camera 3D; sette forme che si fondono e passano una nell'altra, ombre portate, quattro tipi di grana, scintille, seconda luce, nebbia, linee; blur anche di profondità, scia, mosh, separazione RGB, bagliore. Cinque colori per palette (luce, conche, scintille, seconda luce, fondo). Comandi: `restart`, `swap`, `invert`, `taglio`, `dritta`, `onda` |
| **Tessuto Linee** (26/12): la pagina nuova `gen/linee.html` (v5) | `linee.rs` (generatore 23, sorgente `linee`, parametri nell'oggetto `linee`): fili di luce in 3D che nascono davanti e arretrano; sette forme (nastro, anelli, terreno, piani a griglia, globo, nodo, fibre) che si fondono e passano una nell'altra, parti nascoste, tratteggio, nodi, luce radente e scintille, scia, mosh, separazione RGB, bagliore. Cinque colori per palette (testa, coda, creste, tratto, fondo). Comandi: `restart`, `swap`, `invert`, `taglio`, `dritta`, `onda` |
| **Tessuto Rette** (28/12): la pagina `tes_rette` della Regia web v56 | `rette.rs` (generatore 24, sorgente `rette`, parametri nell'oggetto `rette`): rete di punti, laser, rettangoli, griglie, cubi, tunnel, fasci; camera, luce e catena finale di `linee.rs`. 12 punti per segmento, al massimo 8192 segmenti. A 4K circa 2 ms sul portatile touring, 14 con 120 punti tutti collegati |
| **Tessuto Fluido** (28/12): la pagina `tes_fluido` della Regia web v56 | `fluido.rs` (generatore 25, sorgente `fluido`, parametri nell'oggetto `fluido`): sette superfici generative piu' le onde vere delle gocce (equazione delle onde su una griglia da 384 a 1024), schizzi, cinque materie. Comandi `goccia` e `dieci`; col kick cadono gocce grosse. A 4K circa 6 ms sul portatile touring, 24 con la qualita' "4K pieno" |
| **Tessuto Plexus** (28/12): la pagina `tes_plexus` della Regia web v56 | `plexus.rs` (generatore 26, sorgente `plexus`, parametri nell'oggetto `plexus`): fino a 2500 punti su nove forme, collegati ai vicini o a raggiera, con facce. La rete si calcola in un thread per canale e il motore disegna l'ultima pronta: una rete pesante si aggiorna meno spesso ma non ferma le uscite. Comandi `urto` e `lampo`. A 4K circa 3 ms sul portatile touring. Il finale (`coda.rs`) e' in comune con Fluido |
| **Tessuto Wireframe** (28/12): la pagina `tes_wireframe` della Regia web v56 | `wireframe.rs` (generatore 27, sorgente `wireframe`, parametri nell'oggetto `wireframe`): otto forme organiche di triangoli (coppa, cavolfiore, anemoni, dita, rami, cervello, radiolario, barriera) a fil di ferro, punti o curve di livello. Le maglie si costruiscono in un thread per canale (fino a 50 ms) e salgono sulla scheda 6 MB a fotogramma: intanto si vede quella di prima. Comandi `nuovo` e `ondata`. Manca il modello caricato (OBJ, STL, GLB). A 4K circa 4 ms sul portatile touring, 9 con sfocatura e mosh. Il finale (`lente.rs`) e' in comune con Cristalli |
| **Animali del Wireframe** (29/12, v66) | forme 8 pesce San Pietro, 9 polpo, 10 cavalluccio, 11 medusa: maglie della pagina in `data/mari.bin`, mosse nello shader (`nuoto`, `nvel`; `indip` = ogni copia per conto suo). A 4K circa 4 ms sul portatile touring, 8 con sei meduse, 17 con nove e le linee nascoste |
| **Tessuto Griglie, Processi, Dati** (29/12, v66): le pagine `tes_griglie`, `tes_processi`, `tes_dati` | `griglie.rs`, `processi.rs`, `dati.rs` (sorgenti e oggetti con lo stesso nome, coda comune in `trio.rs`): celle che scattano a tempo; segni lasciati da elementi che si muovono, su una tela che svanisce; undici modi di vedere numeri che scorrono. Dove due colori si toccano il risultato è già scelto: non si arriva al bianco |
| **Tessuto Cristalli** (28/12): la pagina `tes_cristalli` della Regia web v56 | `cristalli.rs` (generatore 28, sorgente `cristalli`, parametri nell'oggetto `cristalli`): cristalli che crescono su un filo, a foresta, aghi, felci, da vicino, a stella, e una lastra di ghiaccio con brina, fratture e bolle. Fino a 80 mila cristalli, seminati in un thread per canale (pochi ms). Comando `nuovo`. Con l'uscita a 4K 7-9 ms sul portatile touring, 10 il ghiaccio; il ghiaccio con qualita' 4K pieno ne chiede 42, troppi per 60 fotogrammi al secondo |
| **Tessuto Micelio** (28/12) | `micelio.rs` | generatore `micelio`, dalla pagina della v56: 112 parametri, 12 varianti (ognuna cambia 32 valori insieme), 23 preset. Fino a 4 milioni di particelle mosse dalla scheda video, "velo che si piega" o "fisario che cammina"; la mappa del nutrimento (punti, anelli, griglia, linee, scritta) si prepara in un thread a parte. Comandi `rinasci` e `taglio`, testo `scritta`. In 4K: 8 ms con 260 mila particelle, 16 con 1 milione, 24 con 2 milioni; 49 con cinque copie a raggiera e 41 con qualità "4K pieno": troppo pesanti per il live. Mancano il nutrimento da immagine, il tocco col mouse e lo snare. |
| **Tessuto Tavole** (28/12) | `tavole.rs` | generatore `tavole`, dalla pagina della v56: 97 parametri, 18 preset. Circuiti, piante, prospetti, sezioni, edifici, città e tavola completa che si tracciano da soli (undici generatori, geometria identica alla pagina in `tavole_geo.rs`). Il disegno si calcola in un thread e sale a pezzi da 6 MB; comandi `ridisegna`, `variante`, `taglio`. Uscita 4K: 6-8 ms, 19 ms con cinque copie |
| **Tessuto Blob** (28/12) | `blob.rs` | generatore `blob`, dalla pagina della v56: 63 parametri, 9 preset. Guarda il master senza i Blob (`can` 0) o un canale (`can` 1..16, anche col fader giù), trova le macchie per contorni o movimento, le numera e disegna punti, riquadri, linee, etichette, contatore e griglia dei dati. Il mixer prepara i Blob per ultimi (`Comp::guardata`). Il rilevamento (`blob_vede.rs`, uguale alla pagina) lavora in un thread su una copia piccola che torna dalla scheda 1-3 fotogrammi dopo. Comando `azzera`. In 4K 3 ms, 5 con tutto acceso. Mancano file, webcam, cattura e velocità del video: si usano i canali. La maschera segue rotazione tinta e inversione (nella pagina no) |
| **Tessuto Spectra** (28/12) | `spectra2.rs`, `disegno.rs` | generatore `spectra2`, dalla pagina della v56 (il vecchio `spectra` resta): 58 parametri, 13 preset. 13 viste con 4 varianti, da sole o in 9 griglie fino a tre per tre. Legge il suono in stereo (`AudioIn::suono`, 8192 campioni) con gli stessi numeri della pagina: bande, picco, livello, centroide, BPM dai kick. `disegno.rs` rifà sulla scheda il disegno 2D del canvas (linee, dischi, aree, scritte JetBrains Mono). Comando `riparti`. In 4K 3,5-6 ms una vista, 6 nove riquadri, 14 nove riquadri in 4K pieno; nove "Fase" con memoria 2 pesano sul processore (fino a 60 ms: da evitare). Il bersaglio audio Zoom qui funziona, nella pagina no |
| **Standby (preload)** (22/12) | `engine.rs` `Pre`, `PRE_ID`, `preload_tick` | il file del cue in standby (il prossimo GO) resta aperto e decodificato; stato `pre: {src, status: carico \| pronto \| errore: …}` |
| **Verifica show** (22/12) | `check.rs` | `show.check` → `{type:"check", running, done, total}` poi `items:[{what, k, name, src, level ok\|warn\|bad, msg}]` |
| **Una Regia per motore** (22/12) | Regia nativa | lock TCP sulla porta del motore + 20000: la seconda apertura porta davanti la prima |

Note:
- **Standby**: un H.264 già in cache si apre in 100–150 ms, al primo accesso in 450–750 ms; con lo
  standby il GO non aspetta. Cambiato lo standby (GO, salto, scaletta modificata) il vecchio si chiude.
- **Verifica show** apre una volta ogni file di scaletta, timeline della Regia e timeline dello show,
  uno alla volta in un thread a parte (lo show in onda non si ferma). Segnala file mancanti, formati
  non decodificabili, apertura oltre 1 s (`SLOW_MS`), decodifica sul processore, bitrate oltre 80 Mbit/s
  (`HEAVY_MBPS`). Aprendoli li lascia nella cache del disco.
- **Formati**: si resta su **H.264** (decisione del 22/12). DXV3 (il codec di Resolume, gran parte della
  libreria VJ su E:) il nostro GStreamer non lo decodifica: "missing a plug-in". HAP e ProRes sì.
- **WGSL**: `naga` è una dipendenza di sviluppo che valida gli shader nei test (`cargo test`); una
  parola riservata (per esempio `of`) altrimenti rompe solo a runtime.
- **Tessuto e Lava sull'AMD 780M** (24/12, tempi di GPU per fotogramma, misurati col motore vero acceso
  accanto: valgono i confronti). La luce si disegna al massimo a 1080 righe (1440 con la qualità alta;
  Lava: 1080, 1440 o piena secondo "Simulazione") e il canale la ingrandisce: a 4K il Tessuto passa da
  21,8 a 9,9 ms, la Lava da 10,5 a 6,6. Sotto le 1080 righe non cambia niente. I conti delle particelle
  del Tessuto si fanno una volta per particella (`SH_PREP`). Con tutte le particelle (`parts=1`) il
  Tessuto resta sui 24 ms: sulla 780M sotto i 60 fps. Per misurare:
  `cargo test --release -p gaia-video misura_ -- --ignored --nocapture --test-threads=1`

**Mix a 4K piu' leggero (24/12).** Il compositore salta i passaggi che copiano soltanto (`comp.rs`):
- un generatore senza effetti va dritto al mix, senza passare dalla texture del canale;
- un canale pieno, opaco e in blend normale copre quello che ha sotto: si parte da li'. Bus vuoti e
  crossfader tutto da una parte non costano niente; blend normale e dissolvenza hanno uno shader loro;
- canali e bus che si vedono solo nelle anteprime (fader giu', bus nascosto dal crossfader) si disegnano
  piccoli (640x360 a 4K) e solo quando l'anteprima e' scaduta, al massimo una per frame
  (`Scene::lighten`). Uscite e registrazione che mostrano un canale o un bus lo tengono pieno.

Sulla 780M, set vero a 4K con la Lava in onda (motore dal vivo acceso accanto): da 26,6 a 12,6 ms per
frame; con le anteprime di tutti i canali da 91-97 a 17 ms. L'immagine e' identica: 13 casi confrontati
pixel per pixel con `cargo test --release -p gaia-video scorciatoie -- --ignored --nocapture`.
La riga del log (`refresh ...`) ora dice anche i ms della scheda video per tappa:
`GPU 12.6 ms (generatori canali mix anteprime uscite)`.

**Tessuto Cellule nel motore (24/12).** Confrontato con la pagina partendo dagli stessi numeri (15 casi:
sette forme ed effetti, 60 passi, 1280x720): differenza media 0,2-0,6 su 255. Solo "Dita" si allontana
(3,6): si ramifica, e gli arrotondamenti crescono col tempo (0,8 dopo 10 passi). Alleggerito rispetto
alla pagina:
- turbolenza a un quarto di misura, letture ripetute tolte dal trasporto, rilievo dalla pendenza del
  rumore invece che da altri due rumori, bordi con 4 letture invece di 16;
- i 120 passi con cui nasce si dividono in 40 fotogrammi (22 ms l'uno invece di 43);
- shader preparati in un altro thread (circa 3 s dopo l'avvio; fino ad allora il canale e' nero);
- le texture degli effetti nascono quando servono.

Generatore a 4K sulla 780M, col motore dal vivo acceso accanto: normale 11 ms, leggera 5,3, alta 20, tutti gli
effetti accesi 19 (la Lava, misurata allo stesso modo, 6). Normale regge i 59 fps solo da sola e col
crossfader tutto da una parte; con altri canali pesanti usare "Leggera". Misure: `misura_cellule`,
`misura_passaggi` (quanto costa ogni passaggio), `foto_cellule` (immagini da confrontare).

**Tessuto Testi nel motore (24/12).** Confrontato con la pagina con le stesse righe di testo e gli stessi
numeri (20 casi: i 14 preset e sei di effetti, 40 passi, 1280x720): differenza media 0,2-1,2 su 255, 2,2 per
"Flux datamosh" (i blocchi si trascinano dietro ogni piccola differenza). Rispetto alla pagina:
- i caratteri sono quelli che la pagina trova su Windows (Courier New, Consolas, Arial, Arial Black, Times);
  senza, quelli dentro l'eseguibile. "Font caricato" = un file .ttf o .otf (`file`);
- il primo atlante di un carattere costa 0,2-0,3 s, nel suo thread: intanto resta il testo di prima. Gli
  altri caratteri si preparano a riposo, come nella pagina;
- colore e moto dei blocchi del datamosh si calcolano una volta per blocco e non per ogni pixel; il moto
  delle lettere solo se il datamosh e' acceso;
- il tempo va allo shader in due pezzi: il movimento resta liscio anche dopo ore.

Le lettere costano poco, quindi il disegno arriva a 1080, 1440 o 2160 righe (leggera, normale, alta).
Generatore a 4K sulla 780M: normale 5-9 ms, leggera 3, alta 10; 800 righe con tutti gli effetti 15.
Misure e immagini: `misura_testi`, `foto_testi`.

**Tessuto Veli nel motore (24/12).** Confrontato con la pagina con gli stessi numeri (24 casi: i 14 preset e
dieci di effetti, 40 passi, 1280x720): differenza media 0,4-1,8 su 255; "Datamosh" 17, uguale a occhio (i
blocchi trascinano la grana dei punti, e ogni piccola differenza cresce). Rispetto alla pagina:
- colore e luce di ogni punto si calcolano una volta, in un passaggio loro; un punto è un triangolo solo;
- i punti si sommano in un formato a 4 byte per pixel (`Rg11b10Ufloat`, se la scheda lo sa fare) e si
  disegnano a quadretti di 16x16: il costo era tutto scrittura in memoria, ora è circa la metà;
- il moto del mosh si stima una volta per blocco, non per ogni pixel;
- un filo che entra in un buco o passa dietro la camera si spegne dov'è (nella pagina tira una riga verso
  l'angolo).

Qualità: disegno a 720, 1080, 1440 o 2160 righe (leggera, normale, alta, 4K pieno). Generatore a 4K sulla
780M, a scheda libera: normale 4-7 ms (fili 2-3), leggera 4, alta 10, 4K pieno 18 (da solo in onda); tre
milioni di punti 16. Misure e immagini: `misura_veli`, `foto_veli`.

**Tessuto Corde nel motore (26/12).** Confrontato con la pagina con gli stessi numeri (34 casi: i 14 preset e
venti di effetti e audio, 40 passi, 1280x720): differenza media sotto 2 su 255, quasi sempre sotto 1 (11 nella sfocatura
di profondità, che qui è fatta diversamente: vedi sotto).
Rispetto alla pagina:
- la pagina ha un difetto: `usa()` manda allo shader l'elenco `pz` (48 numeri) come un numero solo. Così il
  primo ventaglio non si vede mai, e "Corda pizzicata" e "Pizzica le corde" (il bersaglio di partenza del
  kick) non fanno nulla. Nel motore funzionano; il confronto è fatto con la pagina corretta al volo;
- la sfocatura di profondità cambia lungo la corda (nella pagina vale quella di un capo solo);
- tutti gli strati (doppio strato, tunnel: fino a otto) stanno in un disegno solo; con lo specchio si
  disegna solo la parte che si ripete; le corde si sommano in un formato a 4 byte per pixel, che quasi
  dimezza il costo;
- le spunte Blur e Mosh si accendono da sole quando un messaggio alza `blu`, `blud` o `mos` (o ci punta
  l'audio), come nella pagina; se il messaggio dice anche `onb`/`onm` vale quello;
- gravità e scatti seguono i colpi di kick (se il kick ha una quantità) finché ne arrivano, poi vanno da soli.

Generatore a 4K sulla 780M, a scheda libera, qualità normale: i preset 1-4 ms ("Seta tesa",
2200 linee sottili, 10), leggera 1, alta 2, 4K pieno 4; blur 6. Troppi per la scheda: 24 ventagli da 200
linee (20 ms), 48 da 400 (67 ms).
Le corde costano a numero: ventagli × linee × strati. Misure e immagini: `misura_corde2`, `foto_corde2`.

**Tessuto Creste nel motore (26/12).** Confrontato con la pagina con gli stessi numeri (36 casi: i 14 preset e
ventidue di effetti, semi, cammino e audio, 40 passi, 1280x720): differenza media 0,33 su 255, cioè solo la
grana antibanda dell'uscita. Rispetto alla pagina:
- ogni punto parte dalla cresta più vicina e si ferma alla prima che lo copre del tutto; la pagina le passa
  sempre tutte (fino a 24). L'immagine è la stessa;
- la tabella del rumore tiene insieme i quattro vicini: una lettura invece di quattro;
- con lo specchio si disegna solo la parte che si ripete;
- non ci sono trascinamento col mouse, SVG e "comandi a colpi"; l'audio parte a zero.

Generatore a 4K sulla 780M, a scheda libera, qualità normale: i preset da 1,2 a 3,8 ms, blur 4,5, fuoco di
profondità 5,5; 4K pieno 4,1, e 7,5 con 18 creste, ombra, luce, grana e filo insieme. Misure e immagini:
`misura_creste2`, `foto_creste2`.

**Catena finale comune (26/12).** Tessuto Corde e Tessuto Creste finiscono allo stesso modo nelle due pagine:
specchio, blur, scia e mosh, separazione RGB, bagliore, colore. Nel motore sta una volta sola in `catena.rs`,
con i colpi di kick, le onde d'urto e le spunte Blur e Mosh. Le 34 immagini di Corde prima e dopo lo
spostamento sono identiche, punto per punto.

**Tessuto Rilievo nel motore (26/12).** Confrontato con la pagina con gli stessi numeri (40 casi: i 14 preset e
ventisei di forme, grane, camera, luci, effetti e audio, 1280x720): differenza media fra 0,4 e 1,2 su 255. Quello
che resta sono singole scintille più o meno accese. Rispetto alla pagina:
- la grana si calcola una volta per tipo e la usano tutti i canali; sta in due byte per punto invece di otto,
  perché leggerla era metà del lavoro: i preset costano circa un quarto in meno. Le pendenze più ripide sono
  tagliate (`GMAX`, un limite per ogni tipo di grana);
- gli shader si preparano in un filo a parte, circa 3 secondi all'avvio (nel browser 21); intanto il canale è nero;
- usa la catena finale comune (`catena.rs`), senza specchio e coi chiari che si comprimono da più in basso (0,6);
- non ci sono trascinamento col mouse, SVG e "comandi a colpi"; l'audio parte a zero.

Generatore a 4K sulla 780M, a scheda libera, qualità normale: i preset da 5,8 a 8,4 ms, fuoco di profondità 8,8,
vista dall'alto 10,9; "Leggera" 3,7. Dal vivo con la Regia aperta: 60 al secondo, 9 ms il generatore, 12 in tutto.
"4K pieno" va da 12 a 20 ms, e dal vivo con un aspetto a caso 31 (29 al secondo): sulla 780M non usarlo. Due
canali di Rilievo insieme non sono provati: dai conti stanno nei 60 solo in "Leggera". Misure e immagini:
`misura_rilievo`, `foto_rilievo`.

**Tessuto Linee nel motore (26/12).** È l'ultima delle nove pagine. Confrontato con la pagina con gli stessi
numeri (56 casi: preset, forme, camera, luci, effetti e audio, 1280x720): differenza media 0,6 su 255. I casi più
lontani sono il nodo mosso dallo spettro (2,7), la torsione (1,8) e i crateri (1,5): sono linee sottilissime spostate
di meno di un punto, a occhio le immagini sono uguali. Rispetto alla pagina:
- la posizione dei punti si calcola una volta per linea in una texture, poi si disegnano i segmenti. Nella pagina lo
  shader delle posizioni contiene tutte le forme tre volte (adesso, prima, forma B) e il browser ci mette più di due
  minuti e mezzo; qui c'è una volta sola in un ciclo, con le griglie a parte: circa 5 secondi all'avvio, in un filo
  a parte. Intanto il canale è nero;
- moduli, linee e facce delle griglie si contano con numeri interi, così non finiscono nel posto sbagliato;
- usa la catena finale comune (`catena.rs`), col blur suo (`Dati.linee`);
- non ci sono trascinamento col mouse, SVG e "comandi a colpi"; l'audio parte a zero e non c'è lo snare.

Generatore a 4K sulla 780M, a scheda libera, qualità normale: i preset da 1,3 a 3,9 ms, "Leggera" 0,9; mille linee
3,4, mille nastri in tre copie 10,2. "4K pieno" 5,0, le dune 8,9, le fibre 10,7. Dal vivo con la Regia aperta: 60 al
secondo, 5,6 ms in tutto; in "4K pieno" da 9,7 a 13,5, sempre 60.
Nelle anteprime piccole le linee molto sottili possono sembrare spezzate o a puntini: è la riduzione, non l'uscita.
Misure e immagini: `misura_linee`, `foto_linee`.

- Tessuto: manca "Immagine tua" fra le texture.
- Profondità vera (modello AI sulla GPU NVIDIA) al posto di quella finta dalla luminanza: idea.
- Mac: `vtdec` e Metal, mai provato.
- Decisi (storia): l'interfaccia nativa è Slint (`docs/console-nativa.md`, `docs/regia-standalone.md`);
  l'audio dei file video passa dal motore audio (VBAN :6981, striscia VIDEO della Console).

## Serve una modalità leggera? (30/12/2026)

La Regia web ha tre cose: **Leggera** (Tessuti a 30 fps e risoluzione al 75%, massimo 3 layer), **Risparmio** (chi non si
vede riposa) e **Protezione fps** (sotto 45 cala la risoluzione, sotto 30 toglie un layer). Servono perché lì ogni Tessuto è
una pagina del browser. Nel motore:

- **Risparmio:** c'è già ed è sempre acceso ("Priorità a chi è in onda", qui sotto).
- **Leggera:** non serve. I Tessuti si disegnano già al massimo a 1080 righe anche con l'uscita 4K, e ognuno ha la sua
  **Qualità** (Leggera, Normale, Alta, 4K pieno).
- **Meno layer quando cala:** c'è, solo per gli automatismi della griglia VJ (`Vj::sforzo`, sotto l'80% per 4 s).
- **Mancava:** abbassare da sola la qualità dei Tessuti messi a mano. Ora c'è la **Protezione fps**, qui sotto.

### Protezione fps

Pulsante in alto nelle due Regie, **spenta di casa**. Verde = accesa; arancio con i canali = li sta riducendo.

- Sotto il 90% degli fps dello schermo (al massimo 60) per 3 s, un Tessuto in onda passa a 720 righe. Se non basta, dopo
  altri 3 s il prossimo. Si parte dal più pesante, misurato sulla scheda video.
- Con 12 s buoni (sopra il 95%) torna alla sua Qualità chi ci sta: serve posto entro l'85% del tempo di un fotogramma. Se
  la misura dice di no riprova dopo 5 minuti. Se ricade entro 25 s l'attesa raddoppia, fino a 2 minuti.
- Chi esce dall'onda resta pronto ridotto, così rientrando non fa scatti.
- **Dopo il set del 30/12** (0.9.24): 74 minuti, 347 riduzioni, perché ogni cambio di clip ricominciava da capo.
  - Un Tessuto già ridotto se lo ricorda: quando torna, su qualunque canale, è leggero dal primo fotogramma. Lo dimentica
    quando torna intero o si spegne la Protezione.
  - Sotto la metà dei fotogrammi reagisce in 1 s invece di 3.
  - **Secondo gradino, 540 righe:** solo se in onda sono già tutti a 720 e la scheda video è ancora sopra l'85%. Micelio si ferma a 720:
    a 540 perde un quarto della luce. Chi pesa meno di 0,3 ms non si tocca.
  - Controllo del 31/12 su tutti i 21 Tessuti (`peso_di_ogni_tessuto`, `tessuti_ridotti_uguali`): la misura per canale torna, e
    ridotti hanno la stessa luce a meno dell'animazione. Appena avviato il motore un Tessuto può segnare 0 ms: sta preparando gli shader.
  - **Micelio** ridotto disegna anche meno particelle (al massimo 262.144, copie comprese) con la stessa luce, e fa un passo solo
    per fotogramma. La colonia non riparte. Due Micelio in onda insieme sono ridotti subito tutti e due.
  - Il registro scrive a ogni mossa chi era in onda e i ms di ognuno: `| GPU 19.2 ms | in onda: CH1 rilievo 8.1 ms (720), ...`.
- **Mai due Micelio nella griglia VJ:** se un layer ce l'ha già, autopiloti, Mix e composizioni non ne fanno partire un altro e un
  lancio a mano non parte, con l'avviso. Una colonna che lo sposta da un layer all'altro funziona (`da_solo` in gaia-link/src/vj.rs).
- **Il set non cambia:** la Qualità scritta nei cursori resta quella. Il compositore disegna su un quadro più piccolo
  (`ChanDraw::lite`), le simulazioni non ripartono; la scia riparte in un fotogramma.
- Non tocca video, immagini, sorgenti semplici, le vecchie Corde e Creste, né le esportazioni.
- Codice `video-engine/src/protezione.rs`; comando `{"cmd":"prot","on":true}`, stato `prot: {on, giu: [canali]}`. Resta
  accesa al riavvio del motore, ma non entra nei set.

Prova su touring (780M, quattro Tessuti "4K pieno", uscita 4K in finestra): da 12 a 34 fps in 12 secondi. Il
peggio possibile: a quel punto sono i Tessuti a essere troppi. Rimasto un canale solo, torna pieno da sé e resta a 60.

Gli fps dell'uscita sono in alto nelle due Regie: `docs/regia-standalone.md`.

## Rampe dei Tessuti (30/12/2026)

Una rampa porta i parametri di un Tessuto da dove sono a dove li vuoi, in un certo tempo. La fa il motore a ogni
fotogramma. Comando: `{cmd:"ch.set", ch, linee:{amp:0.8}, ramp:4}`, con `ramp` in secondi (massimo 600) accanto al blocco
di uno o più generatori. Senza `ramp` tutto arriva subito, come prima.

- **Numeri:** partono e arrivano morbidi. Se il parametro era già in viaggio, prosegue da dove si trova.
- **Colori:** sfumano. **Angoli** (tinta): prendono la strada corta.
- **Elenchi e quantità intere** (Forma, Tipo, seme): non si possono sfumare, scattano subito.
- **Interruttori:** si accendono subito e si spengono all'arrivo.
- **La mano vince:** un comando senza `ramp` sullo stesso parametro ferma la sua rampa. Le altre continuano.
- `ramp:"stop"` lascia tutto dov'è in quel momento. Cambiando sorgente le rampe finiscono.
- Stato e modello danno i valori **di arrivo**; `ramp` nello stato dice i secondi che mancano (null = ferma).
- Un look di clip della timeline prende il posto delle rampe di quel Tessuto.

Codice: `video-engine/src/rampe.rs`. Misura: test ignorato `rampe_misura` in `comp.rs`, da un look a un altro, confrontando
la differenza fra due fotogrammi vicini. Dei 19 Tessuti misurati, 18 non fanno scatti. **Wireframe** scatta quando il look
nuovo ha un'altra forma, perché la rete va ricostruita. Due parametri si muovono a piccoli gradini: `liv` di Creste e `sci`
di Griglie. Blob e Spectra non sono misurati.

## Priorità a chi è in onda (27/12/2026)

In onda = fader su con il bus che arriva al pubblico, crossfader in movimento, clip nella sua finestra,
oppure un'uscita o la registrazione che mostra il canale (`Engine::on_air`).

- **Aperture** (`App::open_next`): chi è in onda e le sorgenti dal vivo subito; i file fuori onda uno alla
  volta, a priorità bassa, il cue in standby per primo. Un canale che va in onda passa davanti.
- **Scheda video**: i fotogrammi salgono solo quando il canale si disegna in quel giro (`take_frame`).
- **Decodifica** (`Engine::pace_off_air`, `player::Pace`): a fader giù pochi fotogrammi; oltre il tetto del
  decoder (`DECODE_MAX`, misurato sulla 780M) l'anteprima diventa una foto al secondo. Da una foto si va in
  onda con un seek: 0,6-1,2 s con un 4K60.
- **Affanno**: tre ritardi in un secondo e chi è fuori onda va a foto per 5 s, poi il doppio se ci si ricade.
- **Seek**: uno solo, mirato avanti di quanto dura. Prima si richiedeva a ogni giro e, oltre i 100 ms, il
  canale poteva restare fermo per secondi.

Touring, uscita in finestra, 4K60 + Lava in onda e due 4K60 in anteprima: da 67 ritardi e 40 fps a 0-1
ritardi e 59-60 fps.

### Prova a schermo intero sul proiettore (28/12/2026)

Touring, proiettore 4K a 59,94 Hz, programma 4K60 + Lava a 1080p. In finestra andava tutto bene, sul
proiettore no. Ritardi per fase di 4-5 s, motore del 27/12 -> ora (due avvii):

| Fase | 27/12 | ora |
|---|---|---|
| riposo | 1 | 0 / 0 |
| due file 4K fuori onda | 12 | 0 / 0 |
| dieci cambi rapidi | 70 | 1 / 1 |
| un 4K in anteprima | 9 | 1 / 1 |
| due 4K in anteprima | 23 | 9 / 2 |
| Tessuto in anteprima | 14 | 0 / 1 |

- **Aperto fuori onda e mai mostrato** (`Pace::Ready`): un solo frame pronto e decoder fermo. I file fuori
  onda si aprono dopo 250 ms senza altre richieste (`load_calm`).
- **Un refresh perso ogni 1,06 s, anche a riposo**: 59,94 - 59,00. Windows dichiara 59 Hz tondi e in certi
  avvii il motore consegna 59,0 frame al secondo invece di 59,94. Succede quasi sempre con la finestra
  che copre esatta lo schermo; ora è un pixel più alta (`comp::SBORDO`, la riga in più non si disegna).
  Non è una garanzia: 1 avvio su 12 è rimasto a 59,0. Il perché esatto (consegna diretta) è un'ipotesi.
- Sugli schermi con la barra delle applicazioni resta il tutto schermo di prima, senza questo rimedio:
  la barra starebbe davanti alla finestra.
- **Tre frame in coda** invece di due: con due, dopo un intoppo da anteprime 4K, restava a circa 51 fps
  (2 giri su 5). Costa fino a 17 ms di ritardo in più sull'immagine.
- **Monitor a 1920x1080**: anche il motore del 27/12 va bene (0 ritardi, 2 con due 4K in anteprima). Finestra
  più alta e terzo frame in coda valgono quindi solo sopra 1920x1200.
- Quadro 4K con 4K60 + Lava: a riposo regge, ma la 780M è al 96% e caricando altro si perdono frame.

### Zoom di Windows diverso fra gli schermi (28/12/2026)

Con il portatile al 100 % e il monitor 4K al 225 %, Windows ingrandiva la finestra delle uscite a
8640x4862: oltre il massimo della scheda (8192), e il motore cadeva a ogni avvio (msi). `make_window`
rimette la misura esatta, `ScaleFactorChanged` la tiene (`App::fixed`) e la superficie non supera mai il
massimo della scheda. Se Windows non accetta la misura si usa il tutto schermo normale.

### Ritardi e fotogrammi persi (28/12/2026)

`giro.rs`. Nel log, ogni minuto: `ritardi 5 (max 32.4 ms; schermo 4, disegno 1) persi 0`.

- **Ritardo**: un giro partito oltre 1,5 intervalli dopo quello prima. Se in coda c'è ancora un fotogramma
  pronto, sullo schermo non si vede.
- **Perso**: il giro è rimasto indietro e non ha recuperato. Si accerta dopo 1-2 secondi. Nello stato:
  `out.lost_total`, accanto a `late_total`.
- **Causa**: la tappa che in quel giro è cresciuta di più rispetto al solito (`giro::TAPPE`: comandi, scena,
  disegno, schermo, invio, coda del giro, Windows). "schermo" è l'attesa di un fotogramma libero, "Windows"
  il tempo fuori dal nostro giro. I primi 10 ritardi di ogni minuto hanno anche la loro riga, con i tempi.
- Un blocco dell'intero processo finisce nella tappa in cui capita, quasi sempre "schermo", la più lunga.
- Anche la scheda video sovraccarica si vede come "schermo": in quel caso i ms di GPU della stessa riga
  superano l'intervallo (16,7 a 60 Hz). Se sono bassi, il ritardo viene da fuori.
- Limite: il conto si basa sul refresh dichiarato da Windows. Con uno schermo da 59,94 dichiarato 59, il
  fotogramma perso ogni 1,06 s (vedi sopra) non si conta.
- Prova su touring congelando il processo: 35 ms = 0 persi, 107 ms = 5, 250 ms = 13; nel minuto 23 persi e
  59,6 fotogrammi al secondo, cioè gli stessi 23.

### "Motore spento" per un attimo (28/12/2026)

Il motore era acceso: cadeva il collegamento con la Regia, circa una volta al minuto mentre si lavora, e si
riagganciava dopo 2 secondi (nel log `model.set` + `vtl.set` insieme, senza un avvio prima).
Su Windows una lettura con `set_read_timeout` può tornare l'errore 997 se i dati arrivano proprio quando
l'attesa scade, e veniva presa per un guasto. Ora si usa `gaia_link::attesa::Attesa` (WSAPoll, poi lettura):
motore video, motore audio, Regia, app Show, Console nativa, gaia-mcp. Prova: `cargo test --release collegamento -- --ignored`, da 13
cadute in 50 s a 0.

## Effetti sul programma (28/12/2026)

`programma.rs`: caleidoscopio, glitch, contrasto e limite del bianco, fra il mix e il master (uscite `pgm`,
anteprima e registrazione li prendono; i bus A e B no). Comando `{cmd:"prog", con, lim, gli, gmode, gaud, kal, kseg,
krot, kzoom}`, solo le chiavi che cambiano, `reset:true` = tutto iniziale; `regia.model {comp}` li imposta tutti. Stato
in `prog.v`, e `prog.giu` = quanto sta abbassando il limite del bianco.

- **Un passaggio solo:** ogni pixel risale da dove arriva; gli spostamenti del glitch stanno in una texture
  2048x2 (riga 0 le strisce, riga 1 i blocchi). A 4K circa 2 ms sul portatile touring con tutto acceso, zero da spento.
- **Shift Glitch** (29/12, dalla v66; `gmode` 3, ora quello di partenza): una copia dell'immagine tagliata in riquadri
  spostati, unita all'originale. `gli` è l'opacità, `gf` quanto spesso cambia il taglio, `gv` e `gh` gli spostamenti, `gs` i
  riquadri, `gfall` la discesa, più modo di unione e sfondo nero. Un set senza `gf` è di prima e ci passa da solo.
- **Bianchi in colore** (`wht`, 29/12): solo con la griglia VJ accesa, le aree bianche prendono la tinta vicina e i fili
  bianchi restano. Diverso dal "Limite dei bianchi" (`lim`) di Cellule, Creste, Lava, Micelio e Veli, che è del Tessuto.
- **Glitch e musica:** usa l'ascolto del motore (`aenv`): il colpo cambia il disegno, bassi = righe e blocchi,
  medi = colonne, alti = strisce sottili. Senza audio resta alla portata del fader.
- **Limite del bianco:** la luminosita' si misura su 32x18 riletta dalla scheda video. La pagina v56, sopra
  la soglia, scendeva sempre fino al minimo (divideva due volte per il guadagno): corretta anche nella nostra copia.

## Griglia VJ: fusioni, dissolvenze, visibilità (28/12/2026)

- **Fusioni nuove:** `add50`, `diff50`, `subtract` (in tutto 20).
- **Dissolvenza nel canale:** `dis` = secondi in `ch.set` e `ch.load`. Il motore tiene una foto dell'ultima immagine e la
  sfuma sopra la clip nuova, che comincia a vedersi quando c'è davvero.
- **`{cmd:"vj", vis?:[0..1 per canale], gli?}`**: `vis` abbassa i canali senza toccare i fader, `gli` è il glitch degli
  automatismi (vale il più alto fra questo e il cursore, e si spegne dopo 3 s senza rinnovo). Senza chiavi: tutto come prima.
  Un canale a `vis` 0 non viene disegnato.
- **`audio_in.kick` e `kick_ms`** nello stato: quanti colpi di cassa e da quanto l'ultimo.
- Prova: `cargo test --release -p gaia-video dissolvenza_nel_canale -- --ignored`.

## Uscite: slice, maschere, contrasto (28/12/2026)

- **`regia.model`, per ogni uscita:** `con` (contrasto), `mainOn`, `sl` (slice), `mk` (maschere), nel formato del set. Chi non
  li manda ha l'uscita di prima. `el` = `["s"|"m", indice]` dice quale elemento ha la griglia e i punti (`sel`).
- **Disegno:** slice principale e poi le altre, ognuna con la sua maglia; la maschera è una texture sola (lato lungo 1024 o
  2048) letta nelle coordinate dell'uscita. Vale anche per la registrazione di un'uscita.
- **Mai un salto in onda:** le maschere le disegna un filo a parte (fino a 30 ms). Intanto l'uscita tiene la maschera di
  prima; se non ne aveva, resta tutta com'era; se non si era mai vista, è nera.
- Prova: `cargo test --release -p gaia-video slice_e_maschere -- --ignored`; tempi: `cargo test --release -p gaia-link
  tempi_maschere -- --ignored --nocapture`.

## Tessuti vuoti con un effetto di canale (corretto il 28/12/2026)

Dal 24/12 un canale con Cellule, Testi, Veli, Tessuto Corde, Tessuto Creste, Rilievo o Linee diventava vuoto appena
aveva un effetto acceso (zoom, tinta, contrasto...): il passaggio degli effetti leggeva la loro texture solo per i
generatori 13-16. Con l'inversione accesa il vuoto si vedeva bianco. Ora vale per tutti i generatori con una texture
loro; prova: `cargo test --release -p gaia-video effetti_su_ogni -- --ignored --nocapture`.
