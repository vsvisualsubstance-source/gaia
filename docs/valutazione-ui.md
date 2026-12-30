# Valutazione: interfaccia della Regia, mosse per Gaia, elenco brani

29/12/2026. Analisi e proposte. La Regia è stata guardata in finestre di prova a
1920×1040, 1366×728 e 2560×1400 (l'ultima tagliata dal monitor di touring, che è 1080p). Non provato: schermi oltre il
Full HD, ridimensionamento di Windows al 125-150%, tocco.

> **Stato, 29/12 sera:** fatti i punti 1 e 2 dell'ordine consigliato (difetti, lista lunga e Prossimi della
> Console: `docs/console-nativa.md`).
> **30/12:** fps dell'uscita e preset dalla Regia web (0.9.19); **Protezione fps** e punto 3, le 8 manopole con la
> scheda *Suona* e il MIDI (0.9.20): `docs/regia-standalone.md`. Delle proposte del §2 mancano le miniature dei look, il
> campo Cerca, Blocca e A/B. Fatto anche il punto 4, la disposizione (0.9.22); del §1 mancano il layout Show e le miniature
> dei look. Resta il punto 5.

## In breve

| Tema | Problema principale | Proposta |
|---|---|---|
| **Regia, disposizione** | Le cose che servono dal vivo finiscono sotto il bordo | Tre misure di interfaccia e layout che si adattano |
| **Regia, Tessuti** | Circa 80 cursori ciascuno, tutti con lo stesso peso | 8 **manopole** uguali per tutti, il resto un livello sotto |
| **Gaia** | Ha 364 look, ma non sa modificarli | Un catalogo di **mosse** fatto con le stesse 8 manopole |
| **Console, elenco** | 7 righe visibili circa su 6.032 brani | Vista **lunga** e lista corta **Prossimi** |

Le manopole servono a tutti e tre: a chi suona col mouse, al controller MIDI e a Gaia. Conviene partire da lì.

## 1. Regia: disposizione

### Cosa si vede oggi

| Layout | 1920×1040 | 1366×728 |
|---|---|---|
| **Completo** | 5 canali e mezzo su 10. "Mix e transizioni" tagliato in fondo. Un quarto dello schermo vuoto a sinistra | 3 canali e mezzo. Mix fuori schermo, canale selezionato tagliato |
| **Timeline e montaggio** | **La timeline non si vede**: è sotto, dopo i due bus | Uguale |
| **Teatro + visual** | GO, scaletta e programma bene. Canali tagliati in fondo | Non guardato |
| **VJ, griglia** | Bene | 5 righe di comandi prima delle clip: si vedono 7 layer e mezzo su 10, e quelli usati (L1, L2) sono sotto il bordo |

### Perché

- **Misure fisse.** Una striscia di canale occupa 178 px su 500, qualunque sia lo schermo.
- **I bus A e B prendono circa 290 px** anche quando sono neri perché tutto va diretto (T).
- **La barra in alto mescola** comandi da preparazione (Nuovo set, Set di prova, Salva con nome) e stato del motore. A
  1366 lo stato del motore diventa "…".
- **Ogni pannello ha 5 pulsanti** per spostarlo e chiuderlo, sempre in vista: servono solo quando si prepara il layout.
- **Bordo rosso IN ONDA su tutti i canali**, compresi quelli vuoti: non dice più che cosa è davvero in onda.
- **Scaletta: le colonne non sono allineate** all'intestazione, e cambiano da una riga all'altra (difetto da correggere).

### Proposte

**A. Tre misure, scelte da sole in base alla finestra** (con scelta a mano):

| Misura | Larghezza utile | Canali | Pannelli |
|---|---|---|---|
| **Compatta** | sotto 1500 | Striscia stretta (circa 105 px): miniatura, fader, A/B/T, FX. Fusione e adattamento nel canale selezionato | Una colonna di schede a destra |
| **Normale** | 1500-2400 | Striscia media (circa 130 px) | Due colonne, come oggi |
| **Larga** | oltre 2400 | 10 canali interi | Tre colonne: canali, Tessuto aperto, programma |

La larghezza utile è quella dopo il ridimensionamento di Windows: un portatile 1920 al 125% vale 1536.

**B. Una fascia fissa in basso, in tutti i layout:** crossfader, transizione, master, nero. Oggi per arrivarci si scorre.

**C. Bloccare i pannelli.** Pulsante "Modifica layout": i 5 pulsanti compaiono solo lì. Più spazio e niente chiusure per
sbaglio in scena.

**D. Bus A e B:** visibili solo se almeno un canale li usa, altrimenti due miniature.

**E. Layout pronti rivisti:**

| Layout | Cosa cambia |
|---|---|
| Timeline e montaggio | Programma piccolo in alto a destra, **timeline a tutta larghezza sempre in vista** |
| VJ | Comandi su due righe, il resto in "Altro"; i layer partono da L1 in basso, sempre visibile |
| **Tessuto** (nuovo) | Programma grande, manopole e look del canale scelto accanto: per creare un look |
| **Show** (nuovo) | Solo programma, cosa c'è adesso e dopo, manopole, MANO MIA e PANIC: per quando guida Gaia |

**F. Miniature dei look** al posto dell'elenco a testo dei preset: le immagini ci sono già in `plancia/catalogo/img`.

## 2. Tessuti: dalle opzioni alle manopole

### I numeri

- 21 Tessuti nel motore, da **39 a 113** parametri l'uno: 1.641 in tutto (1.713 con gli altri generatori).
- Le chiavi diverse sono 641, e solo una ventina torna in quasi tutti (audio, palette, bagliore). Imparare un Tessuto
  aiuta poco col successivo.
- I look pronti però ne muovono pochi: quelli cambiati in almeno un terzo dei look sono **fra 2 e 21**, di solito una
  decina.

Quindi una decina di parametri fa quasi tutto il carattere, e gli altri 70 sono rifinitura.

Il pannello ha già schede, gruppi, preferiti ☆ e "Modificati". Manca un punto di partenza: i preferiti nascono vuoti.

### Le 8 manopole

Uguali per nome e posizione su ogni Tessuto. Ognuna muove 1-4 parametri veri, entro limiti scelti a mano.

| # | Manopola | Che cosa muove, di solito |
|---|---|---|
| 1 | **Energia** | Velocità generale, ampiezza, impulsi |
| 2 | **Densità** | Numero di linee, celle, nodi, copie |
| 3 | **Forma** | Fusione fra forma A e B, deformazione |
| 4 | **Camera** | Distanza, orbita, inclinazione |
| 5 | **Luce** | Intensità, bagliore, nucleo |
| 6 | **Colore** | Mix fra palette A e B, giro della tinta |
| 7 | **Scia** | Scia, zoom della scia, sfocatura |
| 8 | **Disturbo** | Separazione RGB, mosh, grana |

- **A metà corsa c'è il look com'è.** Verso sinistra si toglie, verso destra si spinge: caricare un look non fa salti.
- Se un Tessuto non ha una voce (per esempio la camera), la manopola resta spenta: le altre non cambiano posto.
- 8 manopole = una fila dell'APC40 o dell'APC mini mk2: la stessa mappa vale per tutti i Tessuti.

**Tre livelli nel pannello:** *Suona* (miniature dei look e 8 manopole) → *Regola* (i gruppi di oggi) → *Tutto*, con un
campo **Cerca** ("bagliore").

Più due comandi: **Blocca** (lucchetto su un gruppo, il casuale non lo tocca) e **A/B** (confronto col look di partenza).

## 3. Mosse per Gaia

### Cosa c'è già

Il [catalogo](catalogo-gaia.md) ha 364 look misurati (energia, colori, peso, lampi), 7 gesti, 16 effetti di canale con tetti, e
`controlla()` che rifiuta le richieste fuori limite. I gesti muovono solo gli **effetti del canale** (zoom, saturazione,
sfocatura): dentro un Tessuto Gaia oggi non cambia niente.

### Cosa aggiungere

| Mossa | Cosa fa | Esempio |
|---|---|---|
| **Spingi / Calma** | Porta una manopola a un valore in N battute | Energia al 70% in 8 battute prima del drop |
| **Passa** | Da un look a un altro dello **stesso** Tessuto, senza stacco | Lava normale → Lava fredda in 16 battute |
| **Varia** | Piccolo spostamento a caso attorno al look, ripetibile | Ogni 32 battute, per non restare fermi |
| **Colpo** | Va e torna entro 1-2 battute | Disturbo sul primo battito del ritornello |
| **Reagisci** | Quale banda muove quale manopola, e quanto | Cassa → Luce, 30% |
| **Colora** | Palette del momento, uguale su tutti i canali | Palette dell'umore |

Ogni mossa porta: Tessuti ammessi, durata minima, ampiezza massima, energia che aggiunge o toglie, peso, ritorno.

### Le ricette

Gaia sceglie una **ricetta** per tipo di sezione, non i singoli cursori:

| Sezione | Ricetta |
|---|---|
| Intro | Look calmo, Densità bassa, Varia lento |
| Salita | Spingi Energia e Densità fino al cambio, Camera che si avvicina |
| Drop | Look nuovo sul primo battito, Colpo di Luce, Reagisci alla cassa |
| Break | Calma, Scia lunga, colori freddi |
| Uscita | Calma tutto, Passa al look del brano dopo |

Le sezioni ci sono già ([mappa-brani.md](mappa-brani.md)). Restano validi i divieti di oggi: niente strobo, niente inversione
secca, al massimo 3 lampi al secondo.

### Cosa serve per farle

1. **Una tabella delle manopole** per ogni Tessuto: proposta calcolata dai look, poi rivista a occhio.
2. **Rampe nel motore: fatte** (30/12, 0.9.23). "Porta questi valori lì in N secondi", per numeri e colori; gli elenchi
   (Forma, Tipo) scattano. Dettagli in [motore-video.md](motore-video.md), "Rampe dei Tessuti".
3. **Parametri che non si possono sfumare.** Seme, qualità e quantità possono ricostruire la scena e fare uno
   scatto: vanno trovati e tolti dalle manopole.
4. **Misure agli estremi.** Ogni manopola al minimo e al massimo con lo strumento che misura i look, per avere
   lampi e peso veri: un look leggero può diventare pesante con la Densità al massimo.
5. **Approvazione** nella pagina del catalogo, con anteprima del prima e del dopo.

## 4. Console Audio: elenco brani

### Cosa non va

- **Righe visibili:** 3 con la finestra a 1366×863, circa 7 a schermo pieno 1080p. La libreria ha **6.032 brani**. Onde,
  deck e mixer prendono due terzi dell'altezza e non si riducono.
- **Riga alta 40 px** con titolo e artista uno sopra l'altro; 140 px se ne vanno in tre pulsanti A, B, ＋.
- **Intestazione sbagliata:** Titolo, Artista e Cartella sono tre colonne, ma la riga ne ha una sola. "Artista" e
  "Cartella" stanno sopra il vuoto (difetto da correggere).
- **Cartelle in un menu a tendina** piatto, con 530 voci.
- **BPM e tonalità compatibili solo colorati in verde**, non filtrabili. Mancano energia, voto, data, Ingresso e Uscita.
- **Analisi incompleta:** i 5.377 brani su D: (l'89%) non hanno tonalità né volume. Il filtro armonico li nasconderebbe
  quasi tutti. Il disco D: adesso non è collegato: va attaccato e rianalizzato.
- **Doppioni:** circa 1.490 righe hanno stesso titolo, artista e durata di un'altra (lo stesso brano in più cartelle).
- **Per playlist e analisi si apre un pannello** che toglie altre righe all'elenco.

### Proposta: tre viste

| Vista | A cosa serve | Com'è |
|---|---|---|
| **Mix** (oggi) | Suonare | Deck interi, sotto **Prossimi** e poche righe |
| **Lista lunga** | Cercare, preparare | Deck ridotti a due strisce con onda, tempo e play. Righe da 26 px: circa 28 a 1080p (stima) |
| **Lista corta: Prossimi** | Avere pronti i prossimi brani | 8-20 brani scelti, sempre in vista a lato, in ordine, da trascinare |

**Lista lunga**
- Colonne vere, da allargare, spostare e nascondere: titolo, artista, BPM, tonalità, energia, durata, voto, ultima volta.
- A sinistra l'**albero** delle cartelle e le playlist, richiudibile.
- **Doppioni raggruppati** in una riga sola, con le cartelle in cui si trovano.
- Filtri a un tocco: *BPM ±6%*, *tonalità compatibile*, *non suonati*, *con Ingresso e Uscita*, *analizzati*.
- Tastiera: frecce, Invio = deck libero, A / B, Spazio = preascolto in cuffia, lettere = cerca.
- Doppio clic o trascinamento sul deck: i pulsanti A, B e ＋ compaiono solo sulla riga sotto il mouse.

**Prossimi**
- Si riempie a mano, oppure con **Suggerisci**: BPM entro il margine dello show, tonalità compatibile, energia vicina, non
  ancora suonati.
- Mostra come entra ogni brano rispetto a quello in onda: differenza di BPM, tonalità, durata del passaggio.
- È anche il posto dove **Gaia propone** e una persona conferma, e da dove l'Autoplay pesca.

L'analisi non calcola ancora un'energia per brano: si può ricavare da volume, sezioni e densità dei colpi. Voto e
data vanno aggiunti ai dati salvati.

## 5. Ordine consigliato

| # | Lavoro | Perché prima | Peso |
|---|---|---|---|
| 1 | Difetti: colonne di Scaletta e Console, timeline fuori schermo, bordo rosso sui canali vuoti | Si vedono ogni giorno | Piccolo |
| 2 | Console: lista lunga e Prossimi | Utile subito, e prima del set di un'ora da registrare | Medio |
| 3 | Manopole: tabella, scheda *Suona*, MIDI | Base per Gaia | Medio |
| 4 | Regia: fascia fissa, blocco pannelli, tre misure | Va provato su msi e OPS | Medio |
| 5 | Rampe nel motore (fatte, 0.9.23), mosse e ricette per Gaia (da fare) | Dopo le manopole | Grande |

**Prima del punto 2:** completare l'analisi dei brani su D:.

Restano in coda la pagina di approvazione dello show e le prove coi guasti (fase 4 del
[brief](brief-gaia-show-autonomo.md)).

## 6. Da decidere

| Domanda | Suggerimento |
|---|---|
| Le 8 manopole vanno bene, o ne vuoi altre? | Partire da queste su 3 Tessuti (Lava, Linee, Wireframe), poi estendere |
| Su quali schermi si lavora davvero? | 1920 sul portatile e 1080p esterno: da confermare |
| Si usa anche col tocco? | Se sì, righe e pulsanti non sotto i 36 px, con una scelta apposta |
| La Regia web segue le stesse modifiche? | Manopole sì, disposizione no: la pagina è di Mauro |

## 7. Nota: riaprire TD e Gaia TD (YOLO, MediaPipe)

Da riprendere come progetto a sé, non toccato oggi. Punti di partenza trovati:

- **Tre progetti TD su OPS:** DMX, Herbarium e Yolo (`Documents/td/yolo/Yolo.toe`). DMX non gira insieme agli altri due.
- **Webcam contesa:** Yolo.toe la apre da solo e si scontra con i servizi `yolo` e `mediapipe` del repo, che passano
  dalla memoria condivisa di `gaia-camera`.
- **MediaPipe verso TD:** punti grezzi di viso, mani e corpo via OSC sulla **7010** (`OSC_LANDMARKS=1`, README in
  `pi/mediapipe`). Oggetti YOLO, umore e presenze arrivano dal feed "TD Canvas" sulla **7001**.
- **TD4Gaia:** la copia su touring è ferma all'8/12. Aggiornarla e rileggere `GAIA_INTERFACE.md` prima di tutto.
- **Da verificare:** che cosa gira ancora, su quale macchina, con quale versione di TD e quale camera.
- **Da decidere:** tenere il riconoscimento in TD o solo nei servizi Gaia (consiglio: solo nei servizi, TD riceve i dati), e
  se corpo e mani devono muovere anche i Tessuti della Regia. Con le 8 manopole il collegamento diventa semplice.
