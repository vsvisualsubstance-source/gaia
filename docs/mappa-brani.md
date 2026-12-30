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

## Ingresso e Uscita

Dove un brano entra e dove lascia il posto al prossimo. Sono separati dal CUE e dagli hot cue, che restano di chi suona.

- **Un solo archivio:** `<cache>/<id>.mix.json` (`{mano: {in, out}, prove: [{in, out, at}]}`), scritto solo dal bridge
  (`audio-lib.js`). Lo usano la pagina `/brani/`, la Console web, la Console nativa e Gaia: non c'è niente da sincronizzare,
  e chi ha il brano aperto si aggiorna da solo (messaggio `audio_mix`).
- **Quale vale** (`song-points.js`, un punto per volta): a mano, poi imparato dal vivo, poi calcolato dalla mappa. Fra i due
  devono restare almeno 20 secondi.
- **A mano:** nella pagina si trascina la bandierina; nelle Console i tasti INGRESSO e USCITA funzionano come gli hot cue
  (tocco = salva qui, o salta se è messo a mano; tenuto = toglie quello a mano). Si agganciano alla battuta; con SNAP spento
  o griglia incerta restano dove sono. Colori: ambra a mano, azzurro imparato, grigio calcolato.
- **Imparati dal vivo** (`audio-learn.js`): solo quando mixa una persona, mai con timeline AUDIO, app Show o autoplay. Conta il
  brano sentito almeno 60 secondi: l'Ingresso è dove si apre, l'Uscita è dove entra il brano dopo (un assaggio non conta).
  Un punto vale quando torna almeno 3 volte (entro 4 battute) e in almeno metà delle ultime 12.
- **Nelle cue della timeline** i punti sono copiati: `in` sul brano, `src.punti = {id: [ingresso, uscita]}` sulla playlist. Se
  l'archivio cambia dopo, uno show già fatto non si sposta. Le cue vecchie, senza `in`, partono da 0 come prima.
- **API:** `POST /api/brani/mix?id= {in, out, libero, scorda}` (null = toglie), `POST /api/brani/punti {ids}`; i punti sono in
  `mix` nelle risposte di `mappa` e `mappe`.
- L'autoplay della Console suona ancora i brani interi.

## La timeline sulla musica

`plancia/src/64-timeline-music.js`, passo 2 (facoltativo) della finestra:

1. la scaletta di Ollama dà la curva di energia, con colori e umore;
2. il codice sceglie i brani per energia, BPM dello show e tonalità;
3. il brano nuovo entra dove quello prima ha l'Uscita, e parte dal suo Ingresso. Un salto di energia di 40 o
   più nella scaletta cambia brano al confine più vicino, ma un'Uscita a mano o imparata non si sposta;
4. le sezioni dei brani diventano quelle dello show: sotto i 12 s si uniscono, i tratti lunghi si dividono ogni 32 battute,
   al massimo 60. L'energia è quella della scaletta modellata dal brano;
5. sul drop video e PatchDeck tagliano netti (0,25 s).

Con più di 12 sezioni Ollama lavora a blocchi di circa 10 (`stage-ai.js`), circa 2-3 secondi a sezione e reparto col modello 3B.

## I passaggi

- **BPM dello show** (29/12/2026): un tempo solo per tutto lo show, nella finestra "Timeline da descrizione" e in quella delle cue
  audio (`layout.audioTimeline.bpm`). Ogni brano suona a quel tempo, anche contato a metà o al doppio. Si scelgono solo brani
  che ci arrivano **entro il 25%**, prima i più vicini; oltre il 6% la finestra avvisa. Senza BPM la timeline va a velocità
  naturale con dissolvenza semplice, come le timeline fatte prima.
- **La tonalità cambia col tempo.** Nel motore audio KEY è solo la scelta salvata: non tiene ferma l'intonazione (circa un semitono
  ogni 6%). La scelta dei brani confronta la tonalità che si sentirà davvero.
- Bridge e app Show mettono la velocità esatta sul deck, non il SYNC: così la posizione nel brano segue l'orologio dello show, come
  luci e video.
- **Sovrapposte tante battute quante ne vuole lo stile**: un'Uscita calcolata si anticipa finché ci stanno, una a mano o imparata no
  (allora 32, 16, 8 o 4, con lo stile in proporzione); con battiti incerti una o due.
- **Allineamento:** il brano che entra, ancora muto, va sul battito dell'altro (tolleranza 12 ms). Col motore senza scheda: scarti
  da 4 a 11 ms, con velocità da −0,8% a +8,5%.
- La traccia audio della Regia non cambia velocità: esportando uno show coi BPM, il resoconto conta i brani che andranno fuori col video.

## Come mixi

Fader, alti, medi, bassi e filtro dei due canali durante il passaggio (`plancia/song-mix.js`).

- **Schema di partenza**, 16 battute: chi entra ha solo i medi; dalla 4 alla 8 si scambiano gli alti; alla 8, in una battuta, i
  bassi; dalla 12 si chiude il fader di chi esce.
- **Imparato dal vivo:** quando mixa una persona (`audio-learn.js`) il bridge registra le curve da quando il secondo brano si apre a
  quando il primo si chiude. Legge lo stato del motore, quindi vale per Z1, Console e ogni controller. Con 3 passaggi simili
  (il più lungo non oltre una volta e mezza il più corto) lo stile diventa quello: per ogni **battuta**, contata da quando si apre il
  secondo brano, il valore di mezzo degli ultimi 12. Uno scambio alla 23 resta alla 23 anche se i passaggi sono lunghi 31 e 45. Un brano fatto entrare 3 volte ha il suo stile.
  Assaggi, passaggi sotto 2 battute o sopra 64, timeline e autoplay non contano.
- **Scambio dei bassi** (30/12, da 39 passaggi suonati): in 33 su 39 almeno uno dei due bassi si muove su un multiplo di 8 battute del
  brano che **entra**. Il piano dalla descrizione lo rispetta (`tmScambio` in 64-timeline-music.js): fra 24, 32 e 40 preferisce
  dove i bassi di chi esce finiscono o quelli di chi entra arrivano (`bassi` della mappa); se no 24 o 32, la più vicina a come si
  mixa; nei passaggi corti il multiplo di 8 che ci sta. Si scrive nella cue (`mix`). Con "Decido io" non si tocca niente. Cue messe
  a mano e playlist usano ancora lo stile generale.
- **A mano:** pagina `/brani/`, pulsante "Come mixi": si vedono le curve e si sceglie fra "Impara da come mixo" e "Decido io" (lunghezza,
  battuta degli alti, battuta dei bassi, scambio netto o graduale). "Decido io" vale per tutti i brani.
- **Nella timeline** lo stile è copiato (`audioTimeline.mix`, o `mix` in una cue): uno show già fatto non cambia, finché non si salva di
  nuovo dalla finestra delle cue. Serve un passaggio di almeno 4 battute fra due brani a tempo.
- **La mano vince:** una manopola mossa durante il passaggio resta a chi l'ha mossa fino al brano dopo. Fuori dai passaggi la timeline
  non tocca le manopole.
- **Archivio:** `plancia/data/come-mixi.json`, ultimi 60 passaggi. **API:** `GET /api/brani/stile`, `POST {mano, scorda}`.

## Da verificare a orecchio

Le mappe non sono ancora state confrontate con sezioni segnate a mano: serve chi ascolta. Bastano 10 o 15 brani.
