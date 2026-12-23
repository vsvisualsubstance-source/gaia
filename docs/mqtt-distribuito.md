# MQTT distribuito (gaia-mesh)

Iniziato il 23/12/2026. Obiettivo (22/12): i broker di Core, touring, OPS e dei Pi si passano i
messaggi da soli quando sono sulla stessa rete, e i device si registrano al primo broker che trovano,
non a uno scritto nel codice. Più avanti lo stesso via Tailscale (più show).

## Oggi (prima di gaia-mesh)

| Dove | Broker | Collegamenti |
|---|---|---|
| Core | mosquitto in Docker, 1883 / ws 9001 | beacon `gaia_beacon.py` su UDP 8899 (`service: gaia-core`) |
| touring | `gaia-portable-mosquitto`, 11883 / ws 19001 | bridge a mano verso `192.168.1.142:1883` con 20 topic scelti uno per uno, solo LAN (config fuori dal repo, `C:\gaia-docker-cfg\gaia-portable\mosquitto\config`) |
| OPS | stesso stack portable, 11883 / 19001 | nessuno (è a Genova) |
| Pi DMX | mosquitto locale, 1883 + ws 9001 | bridge fisso `gaia/# both` verso l'host scritto da `pi/dmx/install.sh` |
| device | - | trovano solo il Core (beacon, mDNS, Tailscale), `common/discovery.py` |

Ogni coppia è cablata a mano: il 22/12 l'export al Pi DMX è fallito perché il suo bridge puntava al
touring.

## Come funziona gaia-mesh

`common/gaia_mesh.py`: un processo accanto a ogni broker, al posto dei bridge mosquitto.

1. **Annuncio.** Ogni 2 s `GAIA_MESH {"proto":2,"node","prio","mqtt_port","hub"}` in broadcast sulla
   porta del beacon (8899) e ai peer scritti a mano (`--peer host:porta`). Chi non si sente da 7 s è
   uscito.
2. **Hub.** Tra i nodi vivi vince la priorità più alta (a parità il nome). Priorità proposte:
   Core 100, OPS 80, touring 60, Pi 10. Gli altri nodi inoltrano `gaia/#` tra il proprio broker e
   quello dell'hub: una stella, quindi niente giri e niente doppioni. Se l'hub sparisce, dopo 7 s
   comanda il successivo; quando torna, riprende lui.
3. **Contro i giri.** Ogni messaggio inoltrato porta la proprietà MQTT 5 `gaia-via` con i broker su
   cui è già passato; non si porta mai su un broker che è nell'elenco. Serve nei secondi in cui due
   nodi non sono d'accordo su chi è l'hub (provato: il messaggio non torna indietro né gira).
   I device MQTT 3.1.1 non vedono la proprietà e non devono fare niente.
4. **Retained.** Entrando, un nodo prende i retained dell'hub e non spinge i suoi
   (`retainHandling=2` sul broker locale): dopo una separazione vale lo stato dell'hub. Quello nato
   su una foglia durante la separazione arriva all'hub alla prossima pubblicazione (i device
   ripubblicano lo stato da soli).
5. **Cosa passa.** `gaia/#`, tranne `gaia/local/#` (resta sul suo broker). Configurabile
   (`topics`, `exclude`).
6. **Beacon.** Risponde a `GAIA_DISCOVER` come `gaia_beacon.py` (`service: gaia-core`, `mqtt_host`
   visto dal richiedente, `mqtt_port`) più `node`, `prio`, `hub`: `common/discovery.py` di oggi lo
   capisce già (provato), quindi un device usa il primo broker che risponde. Su una macchina con
   gaia-mesh il beacon vecchio non serve più (stessa porta).
7. **Stato.** `gaia/mesh/<nodo>/state` retained: `{node, prio, hub, role, up, peers, counts, ts,
   site, remotes, fed}`.
8. **Siti lontani (fase 4).** Un nodo che si sente solo via Tailscale (100.64.0.0/10), o che ha un
   altro `--site`, non entra nell'elezione della LAN: è un *remoto*. Gli hub dei siti scelgono tra
   loro un **super-hub** (stessa regola: priorità più alta) e gli si collegano con un TCP diretto
   tra gaia-mesh sulla porta 8898 (`--fed-port`), non tra broker: i broker in Docker di touring e
   OPS non si raggiungono da fuori. Passa tutto `gaia/#` (tranne `gaia/local/#`), come in LAN; il
   super-hub rilancia tra i siti, con lo stesso elenco dei nodi già visitati contro i giri.
   - Basta scrivere i nodi dell'altro sito da una parte sola (sul Core `--remote 100.x.x.x`, o
     `GAIA_MESH_REMOTES`): l'altro impara chi è dagli annunci che riceve e risponde lì.
   - Il sito non va scritto: di base è `lan` per tutti, e un nodo sentito via Tailscale è comunque
     remoto. Se lo stesso nodo si sente anche in LAN vale la LAN (touring a casa col Core).
   - Le foglie (Pi, touring sotto un hub) non hanno collegamenti tra siti: passa tutto dal loro hub.
   - Se il super-hub sparisce, dopo 7 s il successivo prende il posto e gli altri hub si
     collegano a lui; quando torna, si torna a lui.
   - Limite: all'apertura di un collegamento i retained non si riallineano, arrivano alla prossima
     pubblicazione (stato e orologio dello show si ripubblicano da soli). La porta 8898 non ha
     password, come i broker: va aperta solo su Tailscale.

```
python common/gaia_mesh.py --node touring --prio 60 --mqtt 127.0.0.1:11883 --advertise-port 11883
```

Opzioni: `--config file.json` (stesse chiavi), `--udp-port`, `--udp-bind`, `--peer`,
`--no-broadcast`, `--admin-port` (solo Core), `--site`, `--remote host[:porta]`, `--fed-port`;
variabili `GAIA_MESH_*` (in testa al file).

## Prova

`python common/test_gaia_mesh.py` con tre mosquitto di prova su 127.0.0.1:21881-21883 (come si
avviano è in testa al file). I gaia-mesh di prova ascoltano solo su 127.0.0.1, niente broadcast.
Prova: elezione, Pi → tutti una volta sola, Core → foglie, retained a chi arriva dopo,
`gaia/local/#` fermo, hub che se ne va e torna, raffica di 300 messaggi senza doppioni, due nodi che
si credono l'uno l'hub dell'altro. 16/16 il 23/12.

`python common/test_gaia_mesh_siti.py` (fase 4) con quattro mosquitto su 127.0.0.1:21881-21884:
tre siti (casa: core 100; genova: ops 80 + pi mai hub; terzo: t3 60), distinti dal nome. Prova:
super-hub core con ops e t3 collegati, il pi senza collegamenti tra siti, messaggi da foglia, da un
altro sito e dal super-hub a tutti una volta sola, retained tra siti, `gaia/local/#` fermo, core che
se ne va (super-hub ops, t3 si collega a lui) e torna, raffica di 300 senza doppioni. 13/13 il
23/12, anche con paho 1.6 (`GAIA_MESH_TEST_PY`) come per l'altra prova.

## Fasi

1. **Fatto (23/12):** `gaia_mesh.py`, prova con tre broker, questo documento.
2. **Fatto (23/12): touring e Core.**
   - **Core:** `gaia-mesh.service` (systemd, utente core) con
     `~/core-node-0/venv/bin/python ~/gaia-mesh/gaia_mesh.py --node core --prio 100 --mqtt 127.0.0.1:1883 --admin-port 8765`.
     Il file sta fuori dal repo del Core (`~/gaia-mesh/`, copiato con scp: niente pull). Al suo
     posto `gaia-beacon.service` è spento e disabilitato (si torna indietro con
     `systemctl disable --now gaia-mesh && systemctl enable --now gaia-beacon`).
   - **touring:** servizio `mesh` dell'agent (`ops/agent/services.json`, opzioni nelle variabili
     `GAIA_MESH_*` perché l'agent vuole lo script come ultimo argomento; nodo e priorità del touring
     in `services.local.json`). Tolto il ponte `core-gaia` dalla config mosquitto
     (`C:\gaia-docker-cfg\gaia-portable\mosquitto\config`, copia in
     `mosquitto.conf.before-mesh-20261223`). Python311 aveva già la regola del firewall.
   - Provato: il touring trova il Core in un secondo, messaggi nei due versi una volta sola
     (orologio dello show e stato del Pi DMX su tutti e due), nessun giro. Gli annunci partono da
     ogni interfaccia (su Windows il broadcast esce da una sola). Un riavvio del touring fa scartare
     i suoi retained che il Core gli rimanda (contati come `loop`, è giusto).
   - Il Pi DMX ha ancora il suo bridge mosquitto verso il Core: funziona insieme (non rimanda
     indietro), si cambia nella fase 3.
   - Resta: device della LAN sul broker del touring quando il Core non c'è (TCP 11883 in ingresso
     verso Docker, da provare in tournée).
3. **Pi fatto (23/12), OPS da fare.**
   - **Pi DMX (pi-fd75d8):** `gaia-mesh.service` con `--node pi-fd75d8 --prio 10 --no-hub`,
     `/usr/bin/python3` di sistema (paho 1.6.1, che serve anche a gaia-dmx: `gaia_mesh.py` va con
     paho 1.6 e 2.x, provato con tutti e due). Tolto il bridge `gaia-core-bridge` da
     `/etc/mosquitto/conf.d/gaia-dmx-broker.conf` (copia in `~/gaia-backup/mesh-20261223`).
     `--no-hub`: il broker del Pi ascolta solo su 127.0.0.1, quindi il Pi non è mai hub e non
     risponde ai DISCOVER dei device; due Pi da soli restano ognuno per conto suo.
     `pi/dmx/install.sh` mette gaia-mesh al posto del bridge (nome = DEVICE_ID dell'agent);
     `pi/dmx/gaia_mesh.py` è la copia di `common/` (`scripts/sync_common.py`).
   - Provato: touring → Pi e stato del Pi → touring, una volta sola; Core, touring e Pi si vedono
     tutti e tre, hub Core.
   - **OPS** (spento il 23/12): `ops/agent/services.json` ha già il servizio `mesh` (ops, 80).
     Quando è acceso: pull del repo, riavvio dell'agent, `enable mesh`, togliere eventuali bridge
     dalla config mosquitto di OPS, spegnere `beacon` (stessa porta). È a Genova: sulla sua rete
     sarà l'hub per conto suo.
4. **Siti lontani via Tailscale: codice e prova fatti (23/12), da installare.** Scelto: passa tutto
   `gaia/#`. Da fare: il nuovo `gaia_mesh.py` su Core, touring e Pi (stessa versione, il Pi non ha
   collegamenti tra siti ma va tenuto uguale), poi sul Core `--remote 100.91.251.83` (OPS) quando
   OPS è acceso; sul Core la porta TCP 8898 in ingresso da Tailscale.

## Da decidere

- **Deciso (23/12): passa tutto `gaia/#`**, in LAN e tra siti; resta fuori solo `gaia/local/#`.
- **Deciso: priorità** Core 100, OPS 80, touring 60, Pi 10.
- **Deciso: un cervello per rete**, il Node-RED portable resta spento quando c'è il Core.
- **Un cervello tra siti.** Con i siti collegati, il Node-RED del Core e quello di OPS (Genova)
  vedono gli stessi messaggi e risponderebbero tutti e due (doppie risposte, doppio TTS). Prima di
  collegare OPS: o i flow che agiscono lavorano solo se il loro nodo è il super-hub
  (`gaia/mesh/<nodo>/state`, `fed.target` vuoto), o i comandi a Gaia di ogni sito restano sotto
  `gaia/local/#`.
- **Show lontani:** con tutto `gaia/#` tra i siti, i comandi DMX di uno show arrivano anche
  all'altro sito: chi non deve uscire dallo show va sotto `gaia/local/#` (o in `exclude`).
