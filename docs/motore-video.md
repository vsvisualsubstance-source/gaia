# Motore video nativo (`gaia-video`)

> 30/11/2026, bozza del contratto. Il video dello show esce da un processo nativo, non dal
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

Lo stato si salva nel progetto della Plancia (`layout.video`). Il motore riceve tutto il modello
all'avvio e poi le modifiche, come oggi le timeline video e laser.

## Protocollo

**Comandi:** WebSocket JSON su `127.0.0.1:8791`. Il bridge e le interfacce native si collegano qui,
e il bridge li inoltra ai tablet. Gli stessi comandi arrivano anche via OSC, per MIDI e APC40.

| Comando | Effetto |
|---|---|
| `{cmd:"model.set", model}` | tutto il modello (progetto aperto) |
| `{cmd:"ch.set", ch, ...campi}` | parametri di un canale |
| `{cmd:"ch.load", ch, src}` | carica una sorgente (prepara la pipeline, pronta senza scatti) |
| `{cmd:"xf", v}`, `{cmd:"master", v}` | crossfader, master |
| `{cmd:"take"}` / `{cmd:"cut"}` | transizione A↔B |
| `{cmd:"scene.recall", i}` / `{cmd:"scene.store", i}` | scene |
| `{cmd:"cue.go"}` / `{cmd:"cue.back"}` / `{cmd:"cue.goto", id}` | scaletta |
| `{cmd:"out.set", id, ...}` / `{cmd:"out.map", id, map}` | uscite e mapping |
| `{cmd:"blackout", on}` | nero su tutte le uscite, subito |

**Stato:**

- `{type:"state"}` sul WebSocket a ogni cambio e almeno 1 volta al secondo;
- retained su MQTT `gaia/devices/<id>/video_state`;
- contenuto:
  - canali con sorgente, posizione, durata, fps veri e frame persi;
  - bus e cue corrente;
  - uscite: monitor, risoluzione, fps e frame persi;
  - orologio: scarto in ms.

**Anteprime:**

- JPEG piccoli (320 px) a richiesta, al massimo 5 al secondo per canale e per PGM;
- oppure un'uscita NDI di anteprima a bassa risoluzione.

Le interfacce non decodificano mai il video vero.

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
- Un file che manca o non si apre lascia il canale nero e lo dice nello stato; non ferma il motore.
- Nessuna allocazione o I/O di disco nel thread di render.

## Prerequisiti sulle macchine

- **GStreamer 1.28.9 MSVC x86_64**, runtime e sviluppo. Installato sulla touring il 30/11 con
  `winget install gstreamerproject.gstreamer`, per l'utente, in
  `%LOCALAPPDATA%\Programs\gstreamer\1.0\msvc_x86_64`. Per compilare `gstreamer-rs` serve `pkg-config`
  che punta a `lib\pkgconfig`.
- **NDI Runtime** per i plugin NDI.
- **Rust + MSVC Build Tools** solo dove si compila; sulle macchine dello show basta l'eseguibile.

## Aperto

- Interfaccia nativa: Qt/QML o Slint. Si decide con la Console Audio, il primo pilota.
- Audio dei video: per ora niente; se servirà, passerà dal motore audio (canale o VBAN), non dal
  motore video.
- Dove compilare: la touring non ha Rust né MSVC.
