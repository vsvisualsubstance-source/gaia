# Controller MIDI: mappature dello show (16/12/2026)

Fader, pad e tasti di un controller MIDI comandano le funzioni dello show. Pensato per gli Akai
APC40, APC40 mkII, APC20, APC mini e APC mini mk2 (profili con nomi dei controlli e LED), funziona
con qualsiasi controller MIDI tramite **Impara**.

La **Regia Standalone** ha le sue mappature, senza bridge: `docs/regia-standalone.md`, "Controller MIDI".

## Dove

Plancia → ⋯ → Impostazioni → Controller MIDI e schede audio → **🎛 Mappature controller**.

- **＋ Impara:** muovi un fader o premi un tasto, poi scegli la funzione nella riga nuova.
- **Mappa di partenza:** per un APC (collegato o no) prepara tutte le righe; sostituisce solo
  quelle di quel controller.
- **⇩ Esporta / ⇪ Importa:** file `<progetto>.controller.json`; all'import si sceglie se
  aggiungere o sostituire.
- Le mappature stanno **nel progetto** (`layout.control.maps`): viaggiano con lo show.
- Le esegue il **bridge** (`control-map.js`, `control-live.js`), una volta sola e anche con i tablet
  chiusi.

## Funzioni

| Area | Funzioni |
|---|---|
| Show (orologio) | GO, BACK, play/pausa, play, pausa, stop (`gaia/show/clock/command`) |
| Luci (DMX Master, OSC) | master, gruppi, tempo di fade, blackout, strobo, ogni scena della scaletta |
| Regia (motore video 8791) | fader CH1-16, crossfader A/B, master, blackout, cue GO/BACK, scene 1-8, tutto a zero |
| Widget | qualsiasi fader, manopola o pulsante della Plancia (il suo indirizzo OSC) |
| Emergenza | PANIC (nero luci, laser, video e PatchDeck), togli il nero, MANO MIA (tutto o un reparto), riprendi: vedi [mano-mia.md](mano-mia.md) |

Audio escluso per ora (la Console Audio ha già Z1 e LPD8).

**Opzioni di riga:**
- **presa** (di serie): un fader agisce solo dopo aver raggiunto il valore di adesso, così non
  salta se il valore è stato cambiato da un tablet o dalla Regia;
- **inverti**;
- blackout e strobo: **premi = acceso/spento** oppure **acceso finché premi**;
- **colore del LED** sui pad RGB.

## LED

All'avvio il bridge mette gli APC40/APC20/APC40 mkII nel modo "Alternate Ableton Live": tutti i
pulsanti sono momentanei e tutti i LED li comanda Gaia.

| LED | Significato |
|---|---|
| giallo (o fioco) | mappato |
| verde (o il colore scelto) | attivo: scena in onda, valore sopra metà |
| lampeggiante | blackout acceso, scena della Regia in corso |
| spento | non mappato |

- Gli anelli delle manopole dell'APC40 mostrano il valore.
- L'uscita MIDI di un APC non viene mai usata come "MIDI out" generico del bridge.

## Mappa di partenza

**APC40 / APC40 mkII / APC20:**
- fader 1-8 → Regia CH1-8, master → Regia master, crossfader → A/B;
- griglia 5×8 → prime 40 scene DMX della scaletta (col colore della scena);
- scene launch 1-5 → scene 1-5 della Regia;
- track select 1-4 → Show BACK / GO, Regia cue BACK / GO;
- stop all clips → blackout luci; play/stop → Show GO / BACK;
- manopole di traccia → gruppi luci; device 1 → master luci, device 2 → fade.

**APC mini / mini mk2:**
- fader 1-8 → gruppi luci, fader 9 → master luci;
- righe 1-7 della griglia → scene DMX, riga 8 → scene della Regia;
- pulsanti a destra → Show GO / BACK, Regia GO / BACK, blackout, strobo, blackout Regia.

## Da verificare con gli apparecchi veri

**Fonti:**
- APC40/APC20: protocollo Akai rev 1 (2009);
- APC40 mkII: protocollo Akai v1.2 (2015);
- APC mini mk2: tabella letta sull'apparecchio da Bome (2022).

**Non verificato:**
- il product id dell'APC20 (0x7B);
- l'orientamento della griglia dell'APC mini (riga in basso = note 0-7);
- i CC dei fader della mini (48-56);
- i nomi delle porte su Windows, tranne l'APC40 mkII.

**Verificato** con la Regia Standalone su msi (28/12/2026): APC40 mkII, porta "APC40 mkII", griglia,
manopole e LED.

Se qualcosa non torna, **Impara** funziona lo stesso: il messaggio vero viene salvato e la riga
porta il nome corretto appena il profilo è corretto.

## Dopo

- **pagine/banchi:** lo stesso controller per più funzioni con shift;
- **OSC** in ingresso con ritorno (TouchOSC / Open Stage Control);
- proposta di mappatura con **Ollama**, sempre da confermare;
- LED di play dello Show (oggi solo scene, blackout, valori e Regia).
