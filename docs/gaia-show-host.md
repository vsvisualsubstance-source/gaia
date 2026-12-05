# Gaia Show: avviatore di una macchina (5/12/2026)

Una macchina con l'installazione Gaia Show (Setup.exe, fase 3) non ha Docker, Python né l'agent: tutto
quello che serve allo show lo accende `host/host.js`, con il Node portatile dell'installazione, in
background all'accesso a Windows. Le app Show, Console e Regia si aprono dalle icone e trovano tutto
acceso. Gli show arrivano dalla Plancia di un altro PC (scheda SHOW dell'app Show, vedi
[show-nativo.md](show-nativo.md)).

## Cosa accende

| servizio | cosa | note |
|---|---|---|
| broker | MQTT 11883 (TCP) e 19001 (WebSocket, pagine della Plancia), dentro l'avviatore (`host/broker.js`, aedes) | se la porta è già occupata (un Mosquitto c'è già) usa quello; trattenuti solo in memoria |
| bridge | `node plancia/bridge.js` | la Plancia su http://localhost:8080 |
| audio | `gaia-audio.exe serve`, orologio dello show `<id>-audio` | scheda predefinita di Windows; `--device` in host.local.json |
| video | `gaia-video.exe --monitor esterno --id <id>` | solo se c'è GStreamer (cartella `gstreamer\bin` dell'installazione o l'installatore ufficiale) |
| video_curtain | `gaia-video.exe --curtain` | sipario nero sotto le uscite |

L'installazione ricalca `C:\gaia` (`plancia`, `target\release`, `audio-engine\cache`, `shows`,
`video-engine`, `musica`), così bridge e motori trovano le loro cartelle senza altro.

## Come lavora (`host/supervisor.js`)

- Un servizio che cade riparte dopo 1 s, poi 2, 4… fino a 30 s; dopo un minuto in piedi si torna a 1 s.
- Uscita di ogni servizio in `logs\<nome>.log` (a 5 MB diventa `.log.1`); l'avviatore in `logs\host.log`.
- Prima di avviare un servizio chiude i processi rimasti da un avviatore di prima con la stessa firma
  nella riga di comando: tutti i pezzi di `signature`, o il percorso completo dello script o
  dell'eseguibile. Solo processi di questa installazione; video e sipario hanno firme diverse
  (`--id` / `--curtain`).
- Senza l'eseguibile o GStreamer il servizio non parte e lo dice (stato "manca …").

## Controllo

- http://127.0.0.1:8797/: stato dei servizi, riavvia / spegni / accendi.
- `GET /status`, `POST /service {"action": "restart|enable|disable", "name": "video"}`,
  `POST /quit` (ferma tutto ed esce: disinstallazione, aggiornamento). Solo da questa macchina; i POST
  con un'origine diversa da localhost sono rifiutati.
- La porta di controllo fa anche da "uno solo": un secondo avviatore esce subito.

## Configurazione di una macchina

`host/host.json` è uguale per tutti. Le differenze vanno in `data\host.local.json`, campo per campo:

```json
{
  "id": "palco-due",
  "services": {
    "audio": { "args": ["serve", "--cache", "{root}\\audio-engine\\cache", "--clock", "{id}-audio", "--device", "MOTU"] },
    "video_curtain": { "enabled": false }
  }
}
```

Segnaposti: `{root}` installazione, `{node}`, `{id}` (nome della macchina in minuscolo se manca),
`{gst}` bin di GStreamer, `{data}`, `{PATH}`. `"broker": false` per non accenderlo.

## Prove

`cd host && npm test`: broker TCP → WebSocket con trattenuti, servizio che cade e riparte, spento,
eseguibile mancante, chiusura dei processi rimasti, configurazione, avviatore intero (stato, comandi,
secondo avviatore, `/quit`). Sempre su porte libere a caso, mai 11883 / 19001 / 8797.
