# Orologio dello show

Un solo orologio per tutto lo show: luci (TD DMX), video (PatchDeck,
Resolume), laser, audio, Plancia. Le macchine possono essere tutte diverse
(Win, Mac, Pi): ognuna segue l'orologio via MQTT sul broker di OPS.

## Chi comanda

| prio | chi | dove | quando |
|---|---|---|---|
| 2 | motore audio `gaia-audio --clock ID` | OPS (o touring) | se il servizio audio gira con `--clock` |
| 1 | TD DMX con `Clockrole = master` | dove gira la DMX Master | sempre: e' anche la **riserva** |
| - | tutti gli altri | follower | |

- Il motore audio conta il tempo col contatore ad alta precisione di
  Windows, corretto lentamente sul clock della scheda audio (campioni
  prodotti / tempo, finestra di 30 s, al massimo 500 ppm). Musica e show
  non si allontanano anche in ore di show. Senza scheda la correzione e' 1.
- TD DMX con `Clockrole = master`, quando riceve battiti vivi da un
  orologio con priorita' piu' alta, diventa **riserva**: la sua timeline
  (`show_logic`) segue l'orologio (`clock_follow`), Play e Time cambiati a
  mano in TD diventano comandi per il master. Se il master tace per 3,5 s
  la riserva riprende il comando dalla posizione che ha, senza salti.
- Il motore, quando parte, aspetta 2 s: se c'e' un master vivo (la
  riserva) riprende esattamente da lui; se trova il proprio stato rimasto
  nel broker (riavvio) riprende in corsa se e' piu' giovane di 2 minuti;
  altrimenti riparte fermo dalla posizione rimasta.
- "Vivo" = almeno due `seq` diversi dallo stesso master. Lo stato
  retained ridato dal broker alla connessione (forse vecchio di ore) da
  solo non guida niente.

## Contratto MQTT

Topic sotto `gaia/show/clock/`:

| topic | da -> a | contenuto |
|---|---|---|
| `state` | master -> tutti, retained, a ogni cambio e almeno 1/s | `v, master, prio, kind, seq, sent_ms, playing, pos, rate, length, loop, active, timeline, name, bpm, cue{index,count,label,scene,time,track}, cmd{seq,action,cue}` |
| `command` | chiunque -> master | `{"action": "play"/"pause"/"toggle"/"stop"/"seek"/"go"/"back"/"cue", "value", "from"}` |
| `ping` / `pong/<from>` | follower -> master -> follower | eco del ping, per la latenza |
| `timeline` | TD DMX -> master, retained, a ogni cambio e ogni 10 s | `v, from, timeline, name, bpm, length, loop, active, track, cues[{time,label,scene,fade}]` (traccia principale) |
| `report/<id>` | ogni follower -> Plancia, ogni 2 s (non retained) | salute: `id, name, kind, master, age_ms, rtt_ms, rtt_min_ms, jitter_ms, err_ms, err_max_ms, n, gap_max_ms, rate_hz` (`plancia/src/31-clock-health.js`; pannello ⏱ della Plancia). Lo mandano tablet e bridge; TD DMX e PatchDeck ancora no |

### Stato in UDP (dal 26/11/2026)

Il motore audio manda lo **stesso JSON** di `state` anche in UDP, **50 volte al secondo**, con in
piu' `u` (contatore dei pacchetti, cresce sempre) e `"via":"udp"`. Niente broker in mezzo: chi lo
riceve ha la posizione col solo ritardo della rete. Destinazioni di default (`--clock-udp`):
`127.0.0.1:47810` e il gruppo multicast `239.255.42.99:47810` (TTL 1, resta nella LAN); `--clock-udp
none` lo spegne, oppure una lista `IP:porta,...` (anche unicast verso un PC preciso).

- Sulla stessa macchina ogni pacchetto arriva due volte (unicast e multicast): si tiene il primo
  `u` e si scartano quelli non nuovi.
- Per riceverlo da un'altra macchina: ascoltare UDP 47810 ed entrare nel gruppo 239.255.42.99;
  sul PC che riceve il firewall deve lasciar entrare UDP 47810.
- `seq` resta quello di MQTT (cambia ~1 volta al secondo): per i calcoli usare `u`.
- Il bridge della Plancia lo ascolta e manda il rapporto "Bridge · UDP" nel pannello ⏱, accanto a
  quello MQTT.

`cmd` (solo dal motore) e' l'ultimo comando applicato: la riserva lo usa
per la parte locale di GO/BACK/cue (richiamo della scena con la sua
dissolvenza quando la timeline non e' Active).

## Follower

Ogni follower ancora lo stato al **suo** orologio monotono ed estrapola:
`pos + (adesso - ricevuto + latenza) * rate`. Nessuna sincronizzazione
dell'ora di Windows serve.

- **Volano.** Se il master tace, uno stato vivo continua a contare per 10
  minuti (TD `show_clock.py`, Plancia, follower del bridge). Lo show va
  avanti; il prossimo stato riallinea.
- **TD.** TD consegna i messaggi MQTT una volta per frame, quindi stati e
  pong arrivano fino a un frame in ritardo. Dalla latenza misurata col ping
  si toglie un frame, e la posizione usa la migliore previsione fra gli
  stati degli ultimi 10 s (un messaggio in ritardo puo' solo prevedere una
  posizione piu' piccola). La riserva corregge Time oltre 5 ms di scarto.
- **Plancia** (`src/30-show-engine.js`): accetta il TD DMX scelto o un
  master con `prio > 1`.
- **Bridge** (`video-timeline.js`: `clockReceive`, `clockAlive`,
  `clockUsable`): timeline audio, laser, video e movimento teste.

## Timecode esterno: MTC, LTC, Art-Net (dal 14/12/2026)

L'orologio può **inseguire** un timecode invece di andare da solo
(`audio-engine/src/timecode.rs` decodifica e logica, `tc_io.rs` ingressi).
Tutto il resto non cambia: video, bridge e TD seguono lo stato come sempre.

| sorgente | da dove | note |
|---|---|---|
| `internal` | — | default |
| `mtc` | porta MIDI (`port`: parte del nome, vuoto = la prima) | quarter frame + full frame (locate) |
| `ltc` | ingresso audio di Windows (`device`, `channel` 1 = L, 2 = R, 0 = somma) | biphase mark, fps dal segnale, 29,97 dal bit di drop frame |
| `artnet` | UDP 6454 (riuso della porta, la usa anche TD) | ArtTimeCode 0x9700 |

Comando (su `command`):
`{"action":"source","value":{"kind":"ltc","device":"Z1","channel":1,"offset":"01:00:00:00","freewheel":1}}`
(oppure solo `"value":"mtc"`; i campi assenti restano quelli di prima).
- `offset`: timecode che vale lo show a 0 (`hh:mm:ss:ff` o secondi); prima dell'offset lo show resta a 0.
- `freewheel`: secondi in cui si continua a correre se il segnale cade; poi si ferma sull'ultimo timecode ricevuto.
- Timecode che avanza = play (e si risalta se lo scarto supera 80 ms, altrimenti correzione di velocità
  entro ±1000 ppm, senza salti); timecode fermo = locate da fermo.
- Mentre insegue, `play/pause/toggle/stop/seek/go/back/cue` sono **rifiutati** (comanda il timecode).
- La scelta è salvata in `<cache>/clock-source.json` e torna al riavvio. Un ingresso assente
  (porta, scheda) riprova ogni 2 s.
- `{"action":"inputs"}` pubblica su `inputs` (non retained) `{midi_in:[...], audio_in:[{name,channels,default}], kinds}`.

Nello stato (MQTT e UDP) c'è `source`: `{kind, label, open, err, ok, running, tc, fps, age_ms, offset, freewheel}`
(`ok` = lettura più giovane di 0,5 s; con `internal` solo `{kind}`).

### Timecode in uscita

`audio-engine/src/tc_gen.rs`, spento di default. Segue la posizione dello show (+ offset), anche
quando l'orologio insegue un timecode in ingresso.
`{"action":"output","value":{"mtc_port":"loopMIDI","midi_clock":true,"ltc_device":"CABLE Input","ltc_channel":1,"fps":"25","offset":"01:00:00:00"}}`
(porta / scheda vuota = spenta; i campi assenti restano).
- MTC: 4 quarter frame per frame mentre corre, full frame (locate) da fermo o quando salta.
- MIDI clock (stessa porta): 24 ppqn dal BPM della timeline, Song Position + Continue (Start da 0) al play, Stop alla pausa.
- LTC: su un canale di un'uscita audio di Windows (WASAPI; non la scheda ASIO del motore), -12 dBFS,
  silenzio da fermo.
- Salvato in `<cache>/clock-output.json`; nello stato `output`: `{mtc_port, midi_clock, ltc_device, ltc_channel, fps, offset, mtc{on,open,err}, ltc{on,open,err}}`.
- `inputs` elenca anche `midi_out` e `audio_out`.

### App Show: scheda TC

Quarta scheda a destra (CUE · SCENE · SHOW · TC): sorgente (INTERNO / MTC / LTC / ART-NET) con
porta o ingresso, canale, offset, freewheel, timecode letto e spia; uscite MTC / MIDI clock / LTC
con fps e offset. APPLICA chiede conferma. Con un timecode in ingresso la barra in alto mostra
`TC <tipo> <timecode>` e PLAY / STOP / GO / righello avvisano invece di comandare.

Prova completa senza toccare l'orologio vero: un motore di prova con `--no-audio --port 8797
--cache <cartella di prova> --clock tc-test --clock-topic gaia/test/clock --clock-udp none`
e i pacchetti Art-Net da `scratch/tc/artnet_e2e.py` (non nel repo).

## Precisione misurata

Prova `clock_sim.py` (motore vero + `show_clock.py` e `clock_follow` veri
in un TD simulato a 30 fps, broker di OPS, topic di prova): riserva entro
3-7 ms dall'orologio, passaggio motore -> TD e TD -> motore senza salti,
GO/cue/pausa/seek da Plancia e da TD corretti.

## Avvio

In `ops/agent/services.local.json` (servizio audio) si aggiunge
`--clock ops-audio` (sulla touring `--clock touring-audio`). Broker di
default `127.0.0.1:11883` (`--clock-broker H:P`). `--clock-topic` cambia il
prefisso dei topic, solo per le prove.

## Prossimi passi

0. (fatto 26/11) Salute dell'orologio: rapporto `report/<id>` e pannello ⏱ nella Plancia; da fare il rapporto da TD (DMX, PatchDeck).

1. Flusso UDP a 50 Hz sulla LAN per chi vuole precisione al millisecondo.
2. Follower leggero per TD DMX su Pi.
3. (inseguimento fatto 14/12: MTC / LTC / Art-Net, vedi sopra) (fatto 14/12) MTC / MIDI clock / LTC in uscita, scheda TC nell'app Show.
4. (fatto 11/12, start/stop e tempo) Ableton Link nell'app Show: vedi `docs/show-nativo.md`, "Ableton Link".
