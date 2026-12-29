# Brief: Gaia fa uno show da sola

Bozza del 24/12/2026, aggiornata il 26/12 con le prime decisioni (sezione 0).
Segni: **[C]** verificato nel codice del repo · **[D]** solo da documenti o note · **[?]** non verificato.

## 0. Decisioni del 26/12

| Tema | Deciso | Cosa comporta |
|---|---|---|
| **Primo show vero** | **Tutto preparato** | Gaia scrive, una persona approva, l'app Show esegue. Niente scelte dal vivo: il Regista non serve per il primo show |
| **Musica** | **La sceglie Gaia dalla libreria** | La fase Musica passa prima dello show. La scelta dei brani c'è già (`planAudio`); mancano la mappa delle sezioni e i passaggi sulle battute |
| **Dove girano le scelte dal vivo** | **Programma nuovo sul PC dello show** (`gaia-regista`) | Si fa dopo il primo show preparato |
| **Reparti autonomi** | **Regia, PatchDeck, luci e laser** | Laser: solo scene approvate, con una persona presente. Arma e strobo restano sempre umani |

**Confermato il 29/12, laser nello show preparato.** Le scene laser si approvano una per una insieme alla timeline;
in scena una persona arma il laser e può toglierlo in ogni momento. La conferma a ogni cambio vale per l'improvvisazione.

## 1. In breve

**Obiettivo.** Gaia conduce uno show dal vivo con tutto quello che c'è: Regia, PatchDeck, luci, laser, audio, voce.

**Direzione consigliata.** Dividere chi *pensa* da chi *suona*:

- **Il modello linguistico (LLM) prepara.** Scrive la scaletta e propone le intenzioni ("salire", "più freddo"). È lento e sbaglia: non tocca mai i motori.
- **Un programma nuovo, il "Regista", esegue.** È codice normale, sul PC dello show, a tempo con la musica. Sceglie solo da un **catalogo di azioni permesse**, con limiti fissi.
- **Una persona può riprendere tutto subito**, con un gesto solo.

Si arriva prima allo **show preparato** (Gaia scrive la timeline, una persona la approva), poi all'**improvvisazione**.

**Primo passo.** Il catalogo dei look e delle azioni, e con quello migliorare la "Timeline da descrizione" che c'è già, così Gaia sceglie anche i generatori e i preset della Regia. Si prova senza palco.

## 2. Cosa c'è oggi

Buona parte dei pezzi esiste. Manca chi li tiene insieme.

| Pezzo | Dove gira | Cosa fa | Fonte |
|---|---|---|---|
| **Gaia VJ** | Node-RED del Core (.142) | Ogni 60 s (regolabile 3-600) sceglie dall'umore una palette luci, una patch PatchDeck (un deck alla volta) e gli effetti PatchDeck. Regole e caso pesato, **nessun LLM**. Due interruttori, spenti di base | [C] `node-red/flows.json`, nodo `vj_mood_fn` |
| **Luci d'ambiente** | Node-RED del Core | Luci di casa dall'umore (`MoodSceneSync`, via OpenHAB). Non è il palco | [C] in parte |
| **Traccia GAIA** | Bridge della Plancia, poi Node-RED | 5 azioni a tempo: parla, umore, sogno, ricorda, evento per TD. **Non comanda** luci, video o laser | [C] `plancia/gaia-timeline.js`, tab Show |
| **Timeline da descrizione** | Plancia + Ollama | Dal testo a una scaletta a sezioni con energia 0-100, poi luci, laser, PatchDeck, video, battute. Il codice corregge il modello e sceglie i brani | [C] `plancia/stage-ai.js`, `plancia/src/65-timeline-ai.js` |
| **Controllo dello show** | Plancia | Trova errori in timeline, montaggio e palco; correzioni a pulsante decise dal codice | [C] `65-timeline-ai.js` |
| **Chat Gaia** | Node-RED | Conversazione, più luci di casa riconosciute da parole chiave | [C] nodo "Prepara prompt chat" |
| **Chat Show e gaia-mcp** | Bridge + `gaia-mcp` | Legge progetti, Regia, motori. **Sola lettura** | [C] `plancia/show-assistant.js`, `docs/gaia-mcp.md` |
| **Motore video** | PC dello show, WS 8791 | Canali, effetti, crossfader, scene, scaletta, timeline. Generatori con decine di parametri, limitati dal motore | [C] `video-engine/src/engine.rs` |
| **App Show** | PC dello show | Esegue video PatchDeck, laser, teste, audio, montaggio Regia; se si chiude riprende il bridge entro 10 s | [C] `show-native/src/engines/` · [D] `docs/show-nativo.md` |
| **Motore audio** | PC dello show, WS 8790 | Due deck, mixer, orologio dello show. Analisi: BPM, griglia, tonalità, volume | [C] `audio-engine/src/` |
| **Musica da descrizione** | Plancia | Sceglie i brani dalla libreria analizzata per energia, BPM e tonalità, senza ripetere; cambia brano ai confini di sezione con 4 s di dissolvenza. **Lo decide il codice**, non l'LLM | [C] `planAudio` in `plancia/src/65-timeline-ai.js` |
| **Autoplay** | Bridge | Suona una playlist o la libreria con dissolvenze, con un orologio **suo** | [C] `plancia/audio-auto.js` |
| **Controller MIDI** | Bridge | Un elenco di funzioni con tipo e limiti che va già a luci, laser e video: **un piccolo catalogo** | [C] `plancia/control-map.js` |
| **Voce** | Core; dal 24/12 anche il PC della Plancia | Piper, italiano | [C] `plancia/gaia-voice.js` |
| **Memoria degli show** | Core | Racconto a fine show, ultimi 50 nello storico | [C] tab Show, "Show State" |

### I collegamenti che mancano o ingannano

1. **La Regia è fuori dal giro di Gaia.** Gaia VJ non manda niente al motore video. [C]
2. **La Timeline da descrizione propone solo 8 generatori semplici** (oltre alle clip). Mancano Spectra e tutti i Tessuto (`EV_GENS` in `plancia/src/54-engine-video-timeline.js`), che dal 26/12 sono nel motore, tutti e nove. [C]
3. **Una clip della timeline Regia non porta i parametri del generatore.** Valgono quelli del canale. Le automazioni coprono fader, velocità, tinta, effetti, crossfader e master (`video-engine/src/engine/vtl.rs`, `regia-native/src/tl.rs`). [C]
4. ~~Dall'app Show i parametri dei generatori si perdono.~~ **Corretto il 24/12** (`CH_PARTS` in `gaia-link/src/regia.rs`). [C]
5. **I preset stanno nella Regia, non nel motore** (`regia-native/src/crs_preset.rs`, `pagina.rs`). Nessun altro può dire "Lava, preset X". [C]
6. **Le 8 scene del motore** non salvano né la sorgente né i parametri del generatore. [C]
7. **La modalità show spegne Ollama e il Node-RED portatile** (`ops/agent/services.local.json`). In tour, senza Core, in quel momento Gaia perde LLM, VJ e l'esecuzione della sua traccia. [C]
8. **"In scena" ha due significati.** Per Node-RED: l'orologio suona, o ha suonato da meno di 2 minuti. Per gaia-mcp e chat: show caricato o modalità show accesa. Con l'autoplay l'orologio dello show resta fermo: Gaia VJ non si zittisce. [C]
9. **PANIC spegneva luci e laser, non il video.** Dal 29/12 è completo: nero immediato anche su video e PatchDeck ([mano-mia.md](mano-mia.md)). [C]

**Non verificato.** I flussi vivi sul Core possono essere diversi dal repo: non so se gli interruttori del VJ sono accesi. Non ho provato niente dal vivo e non ho guardato dentro TouchDesigner.

## 3. Cosa manca

| Area | C'è | Manca |
|---|---|---|
| **Regia: scegliere** | Comandi del motore per sorgente e parametri | Elenco unico di generatori, clip e preset, con etichette: energia, colore, peso sulla GPU |
| **Regia: mixare** | Fader, crossfader, dissolvenze fatte dal motore | Regola di chi possiede un canale. Preparare sul canale nascosto, aspettare "pronto", poi dissolvere |
| **Regia: effetti** | Effetti e reattività audio per canale | "Gesti" pronti (apri, stringi, sporca, riposa) invece di cursori liberi |
| **Luci** | Scene, chase, effetti, movimenti, palette | Una sola mano alla volta. Oggi VJ, timeline e tablet possono scrivere insieme |
| **Audio / deck** | Autoplay, scelta per BPM, tonalità ed energia | Dissolvenze sulle battute e non solo a secondi. Voce di Gaia nell'impianto: non ho trovato una strada verso il mixer |
| **Capire la musica** | BPM, griglia, primo battito, livelli e colpo di cassa dal vivo | Mappa del brano: intro, break, drop. L'analisi calcola i cambi di energia per trovare il battito 1, ma non li salva come sezioni. Con musica esterna si hanno solo bande e colpi |
| **Memoria** | Storico e racconto dello show | Registro delle scelte: cosa, quando, su quale brano, se è stato corretto a mano |
| **Valutare** | Anteprime dell'uscita, stato dei motori, controllo dello show | Verifiche semplici: schermo nero, immagine ferma, fotogrammi persi, troppo uguale a prima. Voto umano a fine show |

**Peso sulla GPU.** Durante questo studio il motore sulla touring era a 4K, con circa 15 fotogrammi al secondo su uno schermo a 59 Hz. È una lettura sola, con altri lavori in corso sul PC. Conferma però che Gaia deve sapere quanto pesa ogni generatore e non accenderne due pesanti insieme.

## 4. Architettura proposta

### Tre velocità

| Livello | Chi | Ogni quanto | Cosa decide |
|---|---|---|---|
| **Riflessi** | Motori, come oggi | Ogni fotogramma | Reattività audio, dissolvenze |
| **Regista** | Codice nuovo, senza LLM | Battuta o frase musicale | Quale azione adesso, dal catalogo |
| **Autrice** | LLM | Prima dello show, o ogni qualche minuto | Scaletta, intenzioni, battute |

Il motivo: sulla touring il modello da 3 miliardi di parametri impiega circa 30 s per la scaletta e 45 s per i reparti [D, `plancia/README.md`]. Inoltre sbaglia, e per questo `stage-ai.js` è pieno di correzioni. Se l'LLM tace, il Regista va avanti con l'ultima intenzione.

### Il catalogo delle azioni

Un file unico, letto da chat, timeline, Regista, controller e gaia-mcp. Un esempio di voce:

| Campo | Esempio |
|---|---|
| Nome | `regia.look` |
| Cosa fa | Porta in onda un generatore con un preset |
| Scelte | Solo preset esistenti e approvati |
| Limiti | Dissolvenza 1-16 s; non più di una ogni 8 battute |
| Etichette | Energia 40-70, colori freddi, peso GPU medio |
| Livello minimo | Con conferma |
| Come si torna indietro | Look precedente |

Chi chiede un'azione non parla mai con i motori: la chiede al Regista, che controlla i limiti, esegue e scrive nel registro.

### Preparato e improvvisato

- **Show preparato.** Gaia scrive tracce normali di Plancia e Regia. Si leggono, si correggono e si eseguono con l'app Show. È la strada più sicura e quasi tutta già fatta.
- **Improvvisazione.** Il Regista sceglie dal vivo dal catalogo, guidato da energia e battute.
- **Misto (la meta).** La scaletta fa da ossatura. In alcune sezioni, segnate "libere", Gaia improvvisa.

### Dove sta il Regista

| | A. Node-RED del Core | B. Bridge della Plancia | C. Programma sul PC dello show |
|---|---|---|---|
| Riuso | Gaia VJ, umore, memoria | Timeline da descrizione, autoplay, catalogo MIDI | `gaia-link`: orologio, broker, montaggio |
| Tempo musicale | Debole: passa dalla rete | Buono | Buono |
| In tour senza Core | No; il Node-RED portatile si spegne in modalità show | Sì | Sì |
| Rischio | Dipende dalla casa | Un blocco del bridge ferma anche Gaia (è già successo il 2/12, dalle note) | Un programma in più da curare |
| Direzione "dal vivo = app native" | Contro | Contro | A favore |

**Consiglio: C.** Un programma piccolo, `gaia-regista`, avviato dall'agente come gli altri servizi.

- **Core** resta il carattere di Gaia: umore, memoria, conversazione. Manda intenzioni, non comandi.
- **Plancia** resta il posto dove si prepara e si approva.
- **App Show** resta chi esegue lo show scritto. Il Regista prende solo le tracce in LIVE o le sezioni libere, con lo stesso permesso a scadenza già usato tra app Show e bridge.
- **Gaia VJ** si spegne quando c'è il Regista. Le sue regole buone (non ripetersi, pause, tetto al feedback) passano nel catalogo.

**Senza Core.** Il Regista usa umore neutro e l'energia della musica, la voce Piper locale e tiene il registro sul PC. Al rientro il registro va nella memoria del Core.

## 5. Sicurezza in scena

### Livelli di autonomia

| Livello | Cosa succede |
|---|---|
| 0. Spenta | Gaia non tocca niente |
| 1. Suggerisce | Mostra la prossima mossa; la fa una persona |
| 2. Con conferma | Prepara tutto; parte con un tocco, altrimenti si annulla |
| 3. Autonoma | Esegue nei limiti e avvisa |

Il livello si sceglie **per reparto**: per esempio Regia 3, luci 2, laser 0. A ogni avvio si riparte da 0.

### Riprendere il controllo

- **Tocco su un comando:** quel canale o gruppo torna subito alla persona. Gaia lo riprende solo se glielo si ridà.
- **Tasto "MANO MIA":** ferma tutte le azioni di Gaia; quello che è in onda resta.
- **PANIC completo:** luci, laser **e video**, nero immediato senza dissolvenza (deciso il 29/12), e Regista a livello 0.

MANO MIA e PANIC sono fatti: [mano-mia.md](mano-mia.md).

### Limiti, scritti nel codice e non nel prompt

| Cosa | Regola proposta |
|---|---|
| **Strobo** | Spento di base. Mai più di 3 lampi al secondo, durata breve, pausa obbligatoria. Il generatore Strobo fa circa 6 lampi al secondo a velocità 1 e fino a 24 a velocità 4: escluso dal catalogo |
| **Laser** | L'**arma** resta sempre manuale, come oggi. Gaia sceglie solo scene approvate; mai zone, potenza o allineamento |
| **Luminosità** | Tetto per reparto; niente salti da buio a pieno |
| **Blackout** | Gaia può solo sfumare, con un tempo massimo di buio. Il blackout secco è umano |
| **Proiettore e uscite** | Mai: niente accensioni, mapping o risoluzione |
| **Audio** | Dissolvenze sì; volume generale no |
| **Ritmo** | Numero massimo di cambi al minuto, per reparto |

Il tetto di 3 lampi al secondo è una soglia prudente di uso comune per l'epilessia fotosensibile. Va confrontata con le regole del luogo.

### Se qualcosa si ferma

| Si ferma | Cosa succede |
|---|---|
| LLM | Il Regista continua con scaletta o ultima intenzione |
| Rete / Core | Umore neutro, voce locale |
| Regista | I motori restano sull'ultimo stato; il permesso scade e riprende chi c'era prima |
| Motore video | Niente comandi video finché non torna; luci avanti |
| Musica o orologio | Look calmo di riserva, nessun cambio |

**Registro.** Ogni azione su file: ora, brano, motivo, chi l'ha chiesta, esito. Serve anche per la memoria e per il voto.

## 6. Fasi

Ogni fase si prova senza palco, sul progetto "Demo completo (prova)" e con motori di prova su porte separate.

Ordine rivisto il 26/12: prima lo show preparato con la musica scelta da Gaia, poi il Regista dal vivo.

| Fase | Cosa si fa | Cosa vedi alla fine | Come si verifica |
|---|---|---|---|
| **1. Catalogo** (29/12, [catalogo-gaia.md](catalogo-gaia.md)) | File unico con look (generatore + preset), azioni, limiti, etichette: energia, colore, peso GPU. I preset della Regia diventano leggibili da tutti | Una pagina "Cosa può fare Gaia": guardi i look e approvi quelli che ti piacciono | Test: ogni preset e parametro esiste nel motore; un'azione fuori limite viene rifiutata |
| **2. Gaia scrive con la Regia** (29/12, [catalogo-gaia.md](catalogo-gaia.md)) | Le clip della timeline Regia portano il loro look (punto 3 della sezione 2); Timeline da descrizione con tutti i look approvati | Descrivi lo show e compare un montaggio con Tessuto, Lava… | Stesso montaggio da Regia e da app Show: immagini uguali |
| **3. Musica** (29/12, [mappa-brani.md](mappa-brani.md), da ascoltare) | Mappa dei brani (intro, break, drop); passaggi sulle battute; luci e video agganciati alle sezioni vere dei brani scelti | Il cambio cade sul drop | Confronto con sezioni segnate a mano su alcuni brani; passaggi ascoltati |
| **4. Show preparato** (in corso: fatti MANO MIA e PANIC, [mano-mia.md](mano-mia.md), e il comando unico "Prepara tutto", [../plancia/README.md](../plancia/README.md); manca la pagina di approvazione) | Un comando solo: musica, luci, laser, PatchDeck e Regia insieme; pagina di approvazione; "MANO MIA" e PANIC completo (anche video) | **Il primo show vero**, approvato da te, eseguito dall'app Show | Controllo dello show senza errori; prova intera con guasti provocati, poi con una persona al laser |
| **5. Regista in prova** | `gaia-regista` ascolta musica e orologio e decide, ma **non manda niente** | Un diario: "alle 1:32 avrei messo Lava fredda" | Stesso brano e stesso seme = stesse scelte; nessun limite superato |
| **6. Regista su Regia, PatchDeck e luci** | Livelli 1-2-3 per reparto; le regole di Gaia VJ passano al Regista; una sola mano per reparto | Video e luci cambiano insieme, dal vivo | Tocco umano a metà dissolvenza; Regista chiuso di colpo; broker di prova, nessun comando doppio |
| **7. Voce, laser, memoria** | Voce nel mixer, scene laser approvate, registro e voto | Gaia racconta cosa ha fatto e cosa cambierebbe | Laser con gateway simulato, poi con una persona presente |
| **8. Show con sezioni libere** | Scaletta scritta, con parti improvvisate | Uno show completo da sola, in studio | Prova lunga, poi pubblico piccolo con operatore |

**Un cambio di metodo nella fase 3.** Oggi si scrivono prima le sezioni e poi si cercano brani che ci stiano. Meglio il
contrario: dalla descrizione una curva di energia, da quella i brani, e dalle sezioni vere dei brani i punti dove
cambiano luci e video.

Dopo la fase 2 c'è già un risultato utile anche se ci si ferma lì.

## 7. Domande

| # | Domanda | Stato |
|---|---|---|
| 1 | Il primo show vero è preparato o improvvisato? | **Deciso: tutto preparato** |
| 2 | Chi sceglie la musica? | **Deciso: Gaia dalla libreria** |
| 3 | Dove gira l'LLM durante lo show? | Risolta per il primo show: **da nessuna parte**, si pianifica prima |
| 4 | Si può usare Claude per preparare? | Aperta. Suggerito: **sì, solo prima dello show**, come già fa la chat; in scena mai |
| 5 | Quali reparti possono arrivare all'autonomia? | **Deciso: Regia, PatchDeck, luci**; laser al massimo con conferma, strobo solo umano |
| 6 | Gaia deve avere un gusto suo? | Aperta. Suggerito: **sì, ma scelto da te**: approvi tu look e palette, lei varia lì dentro |
| 7 | Serve sempre un operatore? | Aperta. Suggerito: **sì**, finché non ci sono diverse prove intere pulite; col laser sempre |
| 8 | Gaia VJ a casa resta com'è? | Aperta. Suggerito: **sì**, finché il Regista non fa le stesse cose; poi uno solo dei due alla volta |
