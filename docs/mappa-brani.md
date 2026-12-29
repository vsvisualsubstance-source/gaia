# Mappa dei brani e timeline sulla musica

Fase 3 di [brief-gaia-show-autonomo.md](brief-gaia-show-autonomo.md), 29/12/2026. Dalla libreria della Console Audio si
ricavano le sezioni vere di ogni brano (intro, pieno, break, salita, drop, uscita); "Timeline da descrizione" ci
appoggia i cambi di luci, laser, PatchDeck e video.

## La mappa

- **`plancia/song-map.js`** (funzioni pure): legge la forma d'onda dell'analisi (bassi, medi, alti) e la griglia. Non serve
  rianalizzare e il motore audio non c'entra: 655 brani in circa 5 secondi.
- **Come decide:** un valore per battuta e per banda, rispetto alla parte forte del brano; poi il taglio migliore in assoluto
  (programmazione dinamica), con un piccolo premio alle sezioni di 8 battute. I nomi vengono dalla cassa e dall'energia:
  break = cassa via o energia giù; salita = fine di un break che cresce; drop = la parte piena che segue.
- **Quando non è sicura:** tempo che cambia o griglia incerta (sotto 0,3). La mappa c'è lo stesso, con l'avviso, e il piano
  preferisce altri brani.
- **Pagina `/brani/`** (dalla Plancia: Timeline da descrizione, "Mappa dei brani"): si ascolta dal browser, non dai deck.
  I confini si trascinano e si agganciano alla battuta. "Va bene così" salva in `<cache>/<id>.sezioni.json`; una nuova analisi
  non tocca questo file.
- **API:** `GET/POST /api/brani/mappa?id=`, `POST /api/brani/mappe {ids}`, `GET /api/brani/fatte`.

## La timeline sulla musica

`plancia/src/64-timeline-music.js`, passo 2 (facoltativo) della finestra:

1. la scaletta di Ollama dà la curva di energia, con colori e umore;
2. il codice sceglie i brani (energia, BPM, tonalità, come prima);
3. il brano nuovo entra dove quello prima ha l'uscita: la sua prima battuta cade sul confine. Un salto di energia di 40 o
   più nella scaletta cambia brano al confine più vicino;
4. le sezioni dei brani diventano quelle dello show: sotto i 12 s si uniscono, i tratti lunghi si dividono ogni 32 battute,
   al massimo 60. L'energia è quella della scaletta modellata dal brano;
5. sul drop video e PatchDeck tagliano netti (0,25 s).

Con più di 12 sezioni Ollama lavora a blocchi di circa 10 (`stage-ai.js`), circa 2-3 secondi a sezione e reparto col modello 3B.

## I passaggi

- **8 o 4 battute sovrapposte** solo se i due brani hanno lo stesso BPM (entro 0,4%) e battiti sicuri; se no una o due battute.
- **Allineamento:** `audio-timeline.js` e l'app Show (`engines/audio.rs`) spostano il brano che entra, ancora muto, sul battito
  dell'altro. Misurato col motore senza scheda: da 234 e 29 ms di scarto a 13 e 9 ms.
- **Non fatto:** cambiare il tempo di un brano per mixarlo con uno di BPM diverso. La timeline va a tempo naturale.

## Da verificare a orecchio

Le mappe non sono ancora state confrontate con sezioni segnate a mano: serve chi ascolta. Bastano 10 o 15 brani.
