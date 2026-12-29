# Setup.exe di Gaia Show (5/12/2026)

Un Setup.exe da installare su qualsiasi PC Windows 10/11 a 64 bit per fare lo show senza il repo:
app **Show**, **Console Audio** e **Regia**, con broker MQTT, bridge della Plancia e motori audio
e video accesi in background dall'avviatore ([gaia-show-host.md](gaia-show-host.md)). Gli show si
prendono dalla Plancia di un altro PC (rete o file, scheda SHOW: [show-nativo.md](show-nativo.md)).
TouchDesigner non è compreso.

## Cosa fa l'installazione

- Cartella `C:\GaiaShow` (si può cambiare), con la stessa forma di `C:\gaia`: `plancia`, `host`, `node`
  (Node 24 portatile), `target\release` (i 5 programmi e `gaia-mcp`, che serve alla chat della Plancia),
  `web\volto` (volto di Gaia), `tools\piper` (voce di Gaia), `shows`, `musica`, `audio-engine\cache`, `data`,
  `logs`. L'utente normale può scriverci (il bridge e i motori girano con lui).
- Runtime Visual C++ di Microsoft (servono a tutti gli exe), se non c'è già.
- **Motore video e Regia** (scelta): GStreamer 1.28 per tutti gli utenti, solo se non c'è già.
- **Esecuzione automatica** (scelta): l'avviatore parte senza finestra all'accesso di qualunque utente.
- **Firewall** (scelta): regola "Gaia Show" in ingresso per node.exe (Plancia 8080, broker 11883 / 19001,
  bridge per gli altri PC), gaia-audio.exe e gaia-video.exe, su ogni profilo di rete.
- Menu Start → Gaia Show: Show, Console Audio, Regia (fino al 12/12/2026 "Regia video": il Setup toglie il collegamento vecchio), Plancia (http://localhost:8080), Servizi
  (http://127.0.0.1:8797), Avvia servizi, Cartella degli show. Icone sul desktop a scelta.
- Aggiornamento: si lancia il Setup nuovo sopra; prima di copiare chiede all'avviatore di fermare tutto.
  Show, analisi, playlist e configurazione della macchina restano.
- Disinstallazione: ferma l'avviatore, toglie programmi e regole del firewall; show, musica, dati e
  log restano in `C:\GaiaShow`.

**DMX Master (TouchDesigner), se gira sulla stessa macchina:** prenderlo dal kit sul Drive
aggiornato o da TD4DMX `main`, mai da una copia vecchia: serve `show_clock.py` 1.5 o più nuovo
(dal 13/11). Le versioni vecchie non si mettono in riserva e litigano col motore audio (Play che
si ferma ogni secondo; note TD4Gaia touring 5, 78, 79). `Clockrole = master`; aperto il progetto,
`Clockstatus` deve dire "riserva di <nome della macchina>-audio". Ingressi audio A e B di DMX
Master su CABLE Output, scelti di nuovo sulla macchina.

Dopo l'installazione, per una macchina diversa dal solito (scheda audio, niente sipario...):
`C:\GaiaShow\data\host.local.json`, vedi [gaia-show-host.md](gaia-show-host.md).

## Come si prepara (su touring)

1. `cargo build --release` del workspace (gli exe si prendono da `target\release` così come sono).
2. In `dist\downloads` (fuori da git), verificati con le firme ufficiali:
   - `node-v24.*-win-x64.zip` da nodejs.org (SHASUMS256.txt);
   - `gstreamer-1.0-msvc-x86_64-<versione>.exe` da gstreamer.freedesktop.org (`.sha256sum`);
   - `vc_redist.x64.exe` da https://aka.ms/vs/17/release/vc_redist.x64.exe (firma Microsoft).
   L'upscaler NVIDIA (`nvngx_vsr.dll`) lo mette `cargo build` accanto agli exe se c'è l'RTX Video SDK;
   `stage.ps1` lo copia nel Setup, o avvisa se manca.
3. Inno Setup 6 (`winget install JRSoftware.InnoSetup`).
4. `powershell -NoProfile -ExecutionPolicy Bypass -File C:\gaia\installer\stage.ps1 -Setup`
   → `dist\stage` (i file dell'installazione: sorgenti tracciati da git di `plancia` e `host` senza
   prove, `npm ci --omit=dev`, `build-app.js`, node.exe, exe, icone) e
   `dist\out\GaiaShow-Setup-<versione>-<commit>.exe` (circa 600 MB, quasi tutto GStreamer).

5. Solo audio: lo stesso comando con `-Audio` → `dist\stage-audio` e
   `dist\out\GaiaAudio-Setup-<versione>-<commit>.exe` (vedi sotto).

La voce (`tools\piper`) non è nel repo: `stage.ps1` si ferma se manca su questo PC.

La libreria laser (`plancia\data\laser-lib`) non c'è: il laser lo comanda OPS.

## Gaia Audio: solo Console Audio (29/12/2026)

`GaiaAudio-Setup` installa in `C:\GaiaAudio` solo la **Console Audio** e il motore audio. Niente
GStreamer, motore video, Regia, Show.

- In background restano anche il broker e il bridge della Plancia: alla Console servono per analisi,
  cartelle musica, playlist, sezioni, Ingresso e Uscita. Nel menu Start: Console Audio, Mappa dei
  brani, Cartella della musica, Servizi, Avvia servizi.
- Differenze dei servizi in `installer\host-audio.json` (prende il posto di `host\host.json`): broker
  solo su 127.0.0.1, motore audio senza orologio dello show e senza VBAN al motore video, OSC solo
  verso questa macchina.
- Usa le stesse porte di Gaia Show: su un PC ne va uno solo, e il Setup si ferma se trova l'altro.
  Non va installato nemmeno sui PC che lavorano dal repo `C:\gaia` (touring, OPS): il Setup non se ne
  accorge.
- Per passare da Gaia Audio a Gaia Show: disinstallare il primo (i dati restano in `C:\GaiaAudio`),
  installare il secondo e copiare `musica`, `audio-engine\cache` e `plancia\data`.

## Licenze, icona e Informazioni (9/12/2026)

- `stage.ps1` genera `LICENZE.txt` nella cartella dell'installazione con `installer\notices.js`:
  le librerie Rust che entrano negli exe (`cargo tree -e normal`, Windows x64, senza proc-macro) e
  i pacchetti Node di `plancia` e `host`, con i testi di licenza (quelli uguali una volta sola),
  più le note su Slint, GStreamer, NDI, Node.js, Visual C++, i caratteri (OFL) e ASIO.
  Nel menu Start: "Licenze" e il collegamento al sito di Visual Substance.
- Icona del Setup: `installer\visualsubstance.ico`, ricavata dalla `favicon.svg` di
  visualsubstance.xyz a 16-256 px (le app tengono le loro icone).
- Slint (licenza Royalty-free 2.0) chiede il riquadro AboutSlint in una schermata Informazioni:
  pulsante "i" in alto a destra in Show, Console Audio e Regia (`ui-kit` InfoPanel), con versione,
  commit, link al sito e "Licenze dei componenti di terze parti" (apre `LICENZE.txt`).
- ASIO: il motore audio compila l'ASIO SDK di Steinberg (feature `asio` di gaia-audio, di default).
  L'SDK si usa con la licenza GPL 3 oppure con la Steinberg ASIO License, che va firmata con
  Steinberg prima di distribuire il programma (www.steinberg.net/en/company/developers.html).
