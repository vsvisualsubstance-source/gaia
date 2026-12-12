# App native e motori su più macchine (touring e OPS gemelli)

> 2/12/2026. Touring e OPS sono gemelle: ognuna deve poter fare tutto. Possono lavorare **da sole**
> in posti diversi o **insieme** con compiti diversi (per esempio una audio e luci, l'altra video).

## Cosa c'è su ogni macchina

| programma | cartella | cosa fa |
|---|---|---|
| `gaia-audio.exe` | `audio-engine/` | motore audio (Console, orologio dello show) — servizio dell'agent `audio` |
| `gaia-video.exe` | `video-engine/` | motore video (uscite, mixer, timeline video) — servizi `video` e `video_curtain` |
| `gaia-console.exe` | `console-native/` | Console Audio |
| `gaia-regia.exe` | `regia-native/` | Regia (canali, mixer, uscite e mapping, scaletta, montaggio del progetto; dal 12/12/2026 senza vista SHOW) |
| `gaia-show.exe` | `show-native/` | lo show dal vivo: timeline, GO, scene |

Più la Plancia (bridge, `plancia/`) e l'agent (`ops/agent/`), come prima.

## Installare (o aggiornare) una macchina

1. Codice: `git pull` nella cartella `C:\gaia` (la touring deve aver mandato i commit con `git push`).
2. Prerequisiti (lo script li controlla e dice cosa manca):
   - Rust: `winget install Rustlang.Rustup` e Visual Studio Build Tools con C++;
   - GStreamer MSVC x86_64, runtime e sviluppo: `winget install gstreamerproject.gstreamer`;
   - NDI 6 Runtime (ndi.video/tools), per PatchDeck e le altre sorgenti NDI;
   - runtime Visual C++ (`vcruntime140.dll`): di solito c'è già.
3. Chiudere le app native e fermare i servizi `audio`, `video`, `video_curtain` se girano (un
   eseguibile aperto non si sovrascrive), poi:

   ```
   powershell -NoProfile -ExecutionPolicy Bypass -File C:\gaia\ops\setup\native-setup.ps1 [-NoClock] [-AudioDevice "Nome scheda"] [-NdiIps 192.168.1.73]
   ```

   Compila i 5 programmi, crea i collegamenti (Console Audio, Regia, Show) e aggiunge all'agent
   i servizi `audio`, `video`, `video_curtain` se mancano (`ops/agent/services.local.json`, copia di
   prima accanto). Quelli che ci sono già non li tocca. `-SkipBuild` salta la compilazione,
   `-NoServices` i servizi.
4. Riavviare l'agent (legge i servizi solo all'avvio) e accendere `audio`, `video`, `video_curtain`.
   Riavvio dell'agent senza fermare i servizi: chiudere solo i processi `pythonw.exe` di `agent.py`
   (non con `/T`) e `schtasks /run /tn GAIA-OPS-Agent`; l'agent ritrova da solo i servizi accesi.

Servizi scritti dallo script:
- `audio`: `serve --cache ... --vban 127.0.0.1:6982 --vban-name Gaia` (il mix va anche al motore
  video per la reattività audio), `--device` se dato, `--clock <id>-audio` se non c'è `-NoClock`;
- `video`: `--monitor esterno --id <device_id dell'agent> --log ...`, `--ndi-ips` se dato;
- `video_curtain`: sipario nero sul monitor esterno.

Le schede audio della touring (Traktor Z1, CABLE per le luci, ingresso VBAN "Controller") sono sue:
su OPS vanno aggiunte a mano nel servizio `audio` se servono le stesse cose.

## Da sole o insieme

- **Da sole** (posti diversi): ogni macchina ha i suoi motori, la sua Plancia e il suo orologio. Lo
  script va lanciato senza `-NoClock`.
- **Insieme**: ognuna fa girare i motori del suo compito. **Un solo orologio dello show**: il motore
  audio che fa da orologio è uno (`--clock`); sull'altra macchina il servizio `audio`, se serve, va
  senza `--clock` (script con `-NoClock`). Con due orologi principali si contendono il comando.
  Le app native di una macchina possono comandare i motori dell'altra:

  | app | parametri per comandare l'altra macchina (ALTRA = suo indirizzo) |
  |---|---|
  | Regia | `--ws ws://ALTRA:8080/video-engine --bridge ALTRA:8080 --mqtt ALTRA:11883` |
  | Show | `--bridge ALTRA:8080 --mqtt ALTRA:11883` |
  | Console Audio | `--ws ws://ALTRA:8080/audio-engine` |

  - I motori ascoltano solo sulla loro macchina: da fuori si passa dalla Plancia (porta 8080), che
    gira i collegamenti `/video-engine` e `/audio-engine` (dal 2/12).
  - L'orologio arriva anche in multicast sulla rete (UDP 47810, gruppo 239.255.42.99): sulla
    macchina che lo riceve il firewall deve lasciar entrare UDP 47810.
  - La Console Audio legge le forme d'onda dalla cartella delle analisi (`--cache`): da un'altra
    macchina vede le sue, non quelle dell'altra, finché le cartelle non sono condivise.
  - Un collegamento sul desktop con questi parametri si fa a mano (proprietà del collegamento →
    Destinazione) o si aggiunge una voce in `ops/setup/console-shortcut.ps1`.
