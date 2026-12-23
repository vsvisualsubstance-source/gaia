# GAIA Discovery Protocol — v1

Contratto condiviso tra Gaia Core (miniPC) e tutti i client (Raspberry Pi,
in futuro ESP32/Arduino). **Non modificare senza incrementare `proto` e
mantenere la compatibilità all'indietro.**

## Componenti

| Ruolo | Implementazione | Dove |
|---|---|---|
| Server (beacon) | `minipc/beacon/gaia_beacon.py` | miniPC, UDP 8899 |
| Server (beacon) + mesh | `common/gaia_mesh.py` (23/12, proto 2: stessi campi + `node`, `prio`, `hub`) | accanto a ogni broker, UDP 8899 (docs/mqtt-distribuito.md) |
| Annuncio mDNS | `minipc/beacon/avahi-gaia.service` | `/etc/avahi/services/gaia.service` |
| Client | `common/discovery.py` (copiato accanto a ogni servizio da `scripts/sync_common.py`) | chiamato da `agent.py` prima della connect MQTT |

## Protocollo beacon (UDP)

**Richiesta** — datagramma UDP verso porta `8899` (broadcast `255.255.255.255`
o unicast), payload che inizia con:

```
GAIA_DISCOVER
```

Byte successivi al magic sono riservati a estensioni future (v1 li ignora).

**Risposta** — singolo datagramma JSON al mittente:

```json
{
  "service":    "gaia-core",
  "proto":      1,
  "mqtt_host":  "192.168.1.142",
  "mqtt_port":  1883,
  "admin_port": 8765,
  "version":    "1.0.2",
  "hostname":   "core-node-0"
}
```

Regole per i client:
- validare `service == "gaia-core"` prima di usare la risposta (ignora
  eventuali altri responder sulla porta);
- `mqtt_host` è l'IP del miniPC **visto dal richiedente** (il beacon lo
  calcola per-richiesta, corretto anche su host multi-interfaccia);
- campi sconosciuti vanno ignorati (forward-compat);
- `proto` > 1 con `service` corretto: usare i campi v1, ignorare il resto.

## Cascata di discovery (lato client)

Ordine implementato in `common/discovery.py::discover()` — da replicare
sui futuri client ESP32:

1. **Cache** — ultimo `mqtt_host` trovato (`pi/agent/gaia_core.json`,
   gitignored), poi l'host di config/env. Probe unicast al beacon (1.5s);
   se il beacon non risponde, fallback probe TCP sulla porta 1883
   (compatibilità con un Gaia Core senza beacon installato).
2. **Broadcast UDP** — 3 tentativi, timeout 2s ciascuno.
3. **mDNS** — risolve i nomi in `GAIA_MDNS_NAMES` (default
   `gaia.local,core-node-0.local`) e conferma con probe beacon/TCP.
4. **Tailscale** (2026-08-21) — solo se `GAIA_CORE_TAILSCALE_HOST` è
   impostato (IP 100.x.x.x o hostname MagicDNS `*.ts.net` di Core),
   altrimenti `None` immediato, zero I/O di rete. Ultimo tier, provato
   solo dopo che broadcast e mDNS hanno fallito entrambi — mai anticipato,
   per non violare "LAN preferita" quando la rete locale funziona.
   Stesso probe beacon/TCP degli altri tier. Verificato dal vivo
   (2026-08-21) con un Pi realmente su una rete diversa da quella di
   Core: broadcast/mDNS falliscono (reti diverse), il tier Tailscale
   risolve correttamente `mqtt_host` all'IP tailscale di Core.

   **Limite di cold-bootstrap**: un device che non ha *mai* raggiunto
   Core via LAN non può scoprire il suo IP Tailscale da solo — non può
   contattare `/api/provision` (livello 3 sotto) senza già conoscere un
   host raggiungibile. Serve quindi un'ancora statica scritta al
   provisioning (`/etc/gaia/device.conf`), esattamente come oggi esiste
   per il default LAN in `pi/agent/config.py`. Non risolvibile lato
   codice, è una disciplina di provisioning.
5. Nessun risultato → il chiamante ritenta con backoff (agent: 5s→60s).

Ogni successo aggiorna la cache.

## Override e disattivazione

| Variabile | Effetto |
|---|---|
| `MQTT_HOST` (env, lato Pi) | Salta completamente la discovery: l'host esplicito vince (layering config: env > conf > default) |
| `GAIA_DISCOVERY=0` | Disattiva la discovery nell'agent |
| `GAIA_BEACON_PORT` | Porta beacon lato client (default 8899) |
| `GAIA_MDNS_NAMES` | Lista nomi mDNS, separati da virgola |
| `GAIA_CORE_TAILSCALE_HOST` | IP/hostname Tailscale di Core per il tier 4 — non impostata di default, nessun costo se assente |
| `BEACON_PORT` / `MQTT_PORT` / `ADMIN_PORT` / `GAIA_VERSION` (lato beacon) | Config del responder |

## Capacità di rete auto-riportate (heartbeat, 2026-08-21)

Ogni agent (`pi/agent/agent.py`, `ops/agent/agent.py`, `minipc/local_agent.py`)
pubblica, dentro `gaia/device/{id}/status` e `gaia/devices/{id}/profile`,
due fatti auto-osservati (non un elenco derivato di "come sono
raggiungibile" — quello lo stabilisce chi prova a connettersi, non il
device stesso):

```jsonc
"tailscale_ip": "100.76.11.49",  // null se tailscale non installato/non su
"internet":     true              // raggiungibilità di 1.1.1.1/8.8.8.8:53, cache 90s
```

Calcolati da `net_resolve.py` (`local_tailscale_ip()`, `has_internet()`),
copiato identico in `pi/agent/`, `ops/agent/`, `minipc/`, `minipc/script/`
(nessun meccanismo di import cross-directory nel repo, ogni agent è
un'unità di deploy indipendente — sync manuale se lo si modifica). Contiene
anche `resolve_best(purpose, candidates)`: prova candidati LAN prima, poi
Tailscale, con cache per-processo — pensato per chi deve raggiungere un
host generico via TCP (non il protocollo beacon di questo documento).

## mDNS (complementare)

Il miniPC annuncia `_gaia._tcp` porta 1883 con TXT record
`proto`, `admin_port`, `beacon_port`, `version`. Utile per browser e
tooling (`avahi-browse -rt _gaia._tcp`); la cascata client lo usa come
terzo tentativo risolvendo i nomi host, senza dipendenze da librerie
zeroconf.

## Note per ESP32/Arduino (futuro)

- Richiesta: `WiFiUDP.beginPacket(IPAddress(255,255,255,255), 8899)` +
  `write("GAIA_DISCOVER")` — nessuna libreria extra.
- Parsing risposta: ArduinoJson, validare `service`.
- Stessa cascata: NVS/EEPROM come cache dell'ultimo host.
- mDNS opzionale via ESPmDNS (`MDNS.queryService("gaia", "tcp")`).

## Livello 3 — Bootstrap: registrazione device (`/api/provision`)

Dopo la discovery, l'agent si registra presso gaia_admin
(`http://{mqtt_host}:{admin_port}/api/provision`, porta dal beacon,
default 8765). Implementazione: `pi/agent/agent.py::_provision_register`
(client, best effort — ogni errore lascia la config locale invariata) e
`minipc/script/gaia_admin.py` (server, registry in
`provision_registry.json`, gitignored).

**Richiesta** `POST /api/provision`:

```json
{
  "device_id":    "pi-fd75d8",
  "mac":          "dc:a6:32:fd:75:d8",
  "hw":           "Raspberry Pi 4 Model B Rev 1.4",
  "sw_version":   "1.0.2",
  "stanza":       "ingresso",
  "capabilities": {"camera": true, "mic": true}
}
```

`stanza` è il *claim* locale del device (da `device.json`), non
autoritativo finché l'admin non lo conferma.

**Risposta**:

```json
{
  "ok":             true,
  "assigned":       true,
  "stanza":         "ingresso",
  "name":           null,
  "mqtt_host":      "192.168.1.142",
  "mqtt_port":      1883,
  "server_version": "1.0.2"
}
```

Regole client:
- `assigned: true` → la `stanza` della risposta è autoritativa: se
  diversa da quella locale, il device la adotta e la persiste **prima**
  di avviare i servizi;
- `assigned: false` → il device mantiene la config locale e compare in
  admin.html (tab Pi → "Device registrati") come "da assegnare".

**Endpoint di gestione** (usati da admin.html):
- `GET  /api/provision/devices` — registry completo;
- `POST /api/provision/assign` `{device_id, stanza, name?}` — rende la
  stanza autoritativa e la applica subito via MQTT
  (`gaia/device/{id}/command` con `set_config`) se il device è online;
- `POST /api/provision/forget` `{device_id}` — rimuove dal registry.

## Roadmap (fuori da questo contratto)

- **Livello 2 — provisioning WiFi**: AP mode + captive portal
  (`gaia-provision.service`), da definire in un documento separato.
- **OTA bundle**: aggiornamento a tarball dell'intero `pi/` guidato dal
  confronto `sw_version`/`server_version` del provision (oggi l'OTA è
  per-file); lo schema andrà versionato qui accanto.
