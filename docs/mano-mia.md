# MANO MIA e PANIC

Riprendere il controllo dello show in un colpo (29/12/2026, fase 4 di [Gaia fa uno show da sola](brief-gaia-show-autonomo.md)).
La logica sta in un posto solo, nel bridge: `plancia/mano-mia.js`. La usano la Plancia (`src/51c-mano.js`), l'app Show
(`show-native/src/mano.rs`) e i pad MIDI (`control-map.js`, `midi-in.js`).

## MANO MIA

Le tracce che stanno in TIMELINE vanno in LIVE. **Quello che è in onda resta.** Un tocco, senza conferma.
Ci si ricorda quali tracce seguivano: RIPRENDI rimette solo quelle.

| Reparto | Cosa passa in LIVE |
|---|---|
| Luci | `show_active` di DMX Master (scene, sequenze, effetti) e teste mobili |
| Laser | traccia LASER; i cubi armati restano armati |
| Video | tracce REGIA e PATCHDECK, e `vtl.follow` del motore |
| Musica | traccia AUDIO e autoplay; il brano in onda continua |
| Voce di Gaia | traccia GAIA |

- RIPRENDI: la timeline riapplica subito, senza dissolvenza, il punto in cui è l'orologio.
- Una traccia rimessa in TIMELINE a mano, o un altro show caricato, chiude MANO MIA per quel reparto.
- Un reparto alla volta: pulsante ▾ nella Plancia, pad MIDI, o l'interruttore della traccia nell'app Show.

## PANIC

Nero **subito** su luci, laser, motore video e PatchDeck, più MANO MIA di tutto tranne la musica, che continua.
Nella Plancia e nell'app Show servono **due tocchi** entro 3 secondi (deciso il 29/12). Dal pad MIDI basta una pressione.

- **Togliere il nero** è un comando a parte: luci, video e i deck di PatchDeck che erano accesi. Le tracce restano in LIVE
  finché non si preme RIPRENDI. Il laser resta disarmato: lo riarma una persona.
- **Vale finché non lo si toglie.** Se riparte il motore video, il bridge o il broker, il nero si rimanda. Un PANIC salvato da
  più di 6 ore non si riprende. Se una persona toglie il nero a mano da un reparto, il programma lo dice e non insiste.
- **Com'è andata**, reparto per reparto: `nero`, `acceso`, `attesa`, `assente` (non risponde).
- **Senza bridge:** l'app Show manda il nero direttamente a tutti, ferma le sue tracce e lo dice al bridge quando torna.
  La pagina della Plancia raggiunge luci, laser e PatchDeck dal broker, **non il video**.

## Comandi

- `GET /api/show/mano`: stato. `POST /api/show/mano {on, reparti}`: prende o ridà; senza `reparti` = tutti.
- `POST /api/show/panic {}`: nero. `{on: false}`: via il nero.
- WS `{type: 'mano', state}`. MQTT retained `gaia/show/mano {panic, mano: [reparti], ts}`: chi agisce da fuori
  (Node-RED di Gaia, il futuro Regista) lì legge cosa non deve toccare. **Oggi nessuno lo legge ancora.**
- Funzioni per i pad: `panic`, `panic.off`, `mano`, `mano.luci`, `mano.laser`, `mano.video`, `mano.audio`, `mano.riprendi`.

## Limiti

- Il PANIC sulle luci lo esegue DMX Master: se TouchDesigner è bloccato, il nero non arriva e l'esito dice "non risponde".
- Il laser: resta indispensabile l'E-Stop vicino a chi lo arma. Il PANIC non lo sostituisce.
- Gaia VJ e luci da mood sul Core non leggono ancora `gaia/show/mano`.
