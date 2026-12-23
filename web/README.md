# Pagine web di Gaia

Le stesse pagine per tutti i posti che le servono (dal 23/12/2026; prima OPS aveva una copia
adattata a mano in `ops/gaia-portable/web/`):

| Posto | Chi le serve | Cartella | Node-RED | Broker MQTT (WebSocket) |
|---|---|---|---|---|
| Core | Node-RED `httpStatic` | `/media/core/D/gaia-web` | :1880 | :9001 |
| OPS | container `gaia-portable-nodered` (`ops/gaia-portable/docker-compose.yml`) | `C:\gaia-docker-cfg\gaia-portable-web` | :1881 | :19001 |
| Pi DMX | `pi/dmx` (webserver locale) | `pi/dmx/www` (solo `dmx-touch`, `dmx-editor`) | - | :9001 locale |

`gaia-config.js` (caricato per primo da ogni pagina) riconosce il posto dalla porta della pagina
(1881 = OPS, 8099 = Pi, altrimenti Core) o da `?site=core|ops|pi`, e dà a tutte le pagine
`window.GAIA`:
- `GAIA.nr` / `GAIA.nrWs('/gaia')`: Node-RED di questo posto;
- `GAIA.brokers`: broker da provare in ordine: l'host della pagina, poi LAN, poi Tailscale
  (le pagine con il watchdog passano al successivo dopo 10 s scollegate); `GAIA.mqttWs` la porta;
- `GAIA.core.lan` / `GAIA.core.ts`: il backend admin (:8765, :8766), che sta solo sul Core.

IP e porte nuovi si cambiano solo in `gaia-config.js`.

- `dmx-touch.html`, `dmx-editor.html` e `gaia-config.js` hanno una copia in `pi/dmx/www`:
  si modifica quella di `web/` e si lancia `python scripts/sync_common.py` (`--check` controlla).
- `qr/` non è nel repo (può contenere dati della rete).
- Deploy su OPS: `bash scripts/deploy_ops_web.sh` (solo i file cambiati, Node-RED li serve subito).
- Core: la cartella live è fuori da git; copiare i file cambiati in `/media/core/D/gaia-web`.
