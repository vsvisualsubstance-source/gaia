# Catalogo di Gaia

Fase 1 dello show autonomo ([brief](brief-gaia-show-autonomo.md)), 29/12/2026. Un elenco unico di quello che Gaia può
usare in uno show, con etichette, limiti e approvazioni. **Il catalogo non comanda niente**: elenca, fa approvare e
dice se una richiesta è lecita.

## La pagina

`/catalogo/` sul bridge della Plancia, oppure ⋯ → Cosa può fare Gaia. Una scheda per reparto (Regia, PatchDeck, Luci,
Laser), poi gli umori e l'elenco delle azioni coi loro limiti. Gaia userà solo le voci approvate con Sì.

- Effetti, transizioni, fusioni e gesti valgono da subito: hanno già i loro limiti. Con No si tolgono.
- Le patch curate in Admin per il Gaia VJ partono approvate.
- Quello che fa strobo o spegne di colpo è segnato "Mai" e non si può approvare.
- Sequenze, effetti luci, movimenti e laser sono quelli del progetto aperto nella Plancia.

## Da dove vengono i dati

| File | Chi lo scrive | Cosa contiene |
|---|---|---|
| `plancia/catalogo/regia.json` | `gaia-regia --catalogo plancia/catalogo/regia.json` | Generatori, parametri con limiti, preset, palette, effetti, transizioni, fusioni |
| `plancia/catalogo/misure.json`, `img/` | `node plancia/tools/misura-catalogo.js` | Luce, movimento, colori, lampi, peso sulla scheda video e miniatura di ogni look |
| `plancia/catalogo/luci.json` | A mano | Palette di partenza di DMX Master e della stanza, umori del Gaia VJ |
| `plancia/data/catalogo.json` | Il bridge | Approvazioni, patch curate, ultimo stato visto di PatchDeck e DMX Master (fuori da git) |

I nomi veri delle patch, le miniature, le scene e le palette arrivano dal broker (`patchdeck_matrix`, `patch_thumb`,
`show_scenes`, `dmx_palettes`) e restano salvati anche a TouchDesigner spento.

**Se cambia un preset della Regia:** riscrivere `regia.json` (il test `file_allineato` di gaia-regia fallisce finché non
lo si fa), poi rifare le misure. Il test `catalogo_e_motore` di gaia-video controlla che il motore accetti ogni valore.

## Etichette

- **Misure:** ogni look è disegnato fuori schermo a 1920×1080 con un battito finto a 120 bpm; si guardano 2 secondi dopo
  3 di avvio.
- **Energia** 0-100: movimento (78%) e luce (22%).
- **Colori:** quelli che coprono almeno il 15% del colore dell'immagine; caldo o freddo sopra il 60%.
- **Peso:** leggero sotto 4 ms per fotogramma, medio fino a 9, pesante oltre. Vale per la scheda che ha misurato (touring).
  Sopra 16,7 ms la voce porta l'avviso "scatta": da sola non regge i 60 al secondo. Non viene
  proposta per gli umori e "Approva tutte" la salta: si approva solo a mano. Le misure si fanno a 1/60 e a PC
  libero: una compilazione in corso le raddoppia.
- **Lampi:** sopra 3 al secondo il look è escluso.

## Azioni e limiti

`AZIONI` in `plancia/catalogo.js`: ogni azione ha i campi ammessi, i limiti e il tempo minimo fra due uguali. `RITMO` è il
massimo al minuto per reparto. `MAI` elenca quello che resta alle persone: armare il laser, zone e potenza, strobo,
blackout secco, uscite e proiettore, volume generale, PANIC.

`controlla(richiesta, {storia, t, persona, inOnda})` risponde `{ok, errori}`. Due look pesanti insieme sono rifiutati.

| Rotta | Cosa fa |
|---|---|
| `GET /api/catalogo` | Tutto: voci, scelte, azioni, umori |
| `GET /api/catalogo/voce?id=` | Una voce coi valori da mandare al motore |
| `POST /api/catalogo/scelte` | `{scelte: {id: "si" \| "no" \| null}}` |
| `POST /api/catalogo/controlla` | `{richiesta: {azione, …}, storia, t, persona, inOnda}` |

## Umori

L'umore sceglie che cosa, l'energia quanto: la regola del Gaia VJ (Node-RED del Core), estesa ai look della Regia. Le
palette sono le stesse del VJ; un test fallisce se `luci.json` e `node-red/flows.json` si separano. Il VJ sul Core non è
stato toccato.

Da decidere: "Tesa" usa la palette *Fire Inverted*, che nel catalogo di DMX Master è **azzurra e ciano**, non fuoco.

## Cosa manca (fase 2)

La Timeline da descrizione non legge ancora il catalogo, e una clip della timeline Regia non porta ancora il suo look.
