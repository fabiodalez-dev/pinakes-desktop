# Metadati per tipo di elemento

In Gestisci, la sezione **Dati specifici** si adatta al tipo scelto sia in inserimento sia in modifica. Se cambi tipo, i campi già compilati restano visibili e modificabili. In Consulta compaiono solo i valori presenti nella scheda.

## Recupero dai cataloghi

La ricerca online durante l’inserimento importa i dettagli disponibili. Per una scheda esistente puoi confrontare i dati o completare i campi vuoti. Per automatizzare la procedura seleziona **Impostazioni → Servizi interrogati → Dati specifici → Completa i dati specifici all’avvio e dopo il salvataggio**. La scelta vale per il lettore attivo ed è inizialmente disattivata perché le ricerche trasmettono ai servizi abilitati identificativi o dati bibliografici.

All’avvio Pinakes scorre la biblioteca in ordine di inserimento, escludendo cestino e desideri. Memorizza il punto raggiunto e, concluso il giro, attende il giorno successivo. Dopo un salvataggio controlla la singola scheda. Scarta le corrispondenze ambigue o di tipo incompatibile e conserva i valori inseriti a mano. Il recupero di descrizioni e copertine ha una preferenza separata.

## Campi aggiunti

Le voci sotto elencano i campi disponibili nei moduli. Uno stesso campo può riguardare più tipi. Le fonti indicate possono fornire solo una parte delle informazioni e alcune richiedono una chiave. Ad esempio, BoardGameGeek richiede un token e il codice del gioco, inserito nella scheda oppure trovato su Wikidata. Il numero di serie del singolo oggetto, la variante di una copertina e le caratteristiche della propria copia spesso richiedono una verifica manuale.

### Libri

Titolo originale · Prima pubblicazione · Soggetti · Ambientazione · Periodo storico · Indice dei contenuti · Legatura · Illustrazioni · Autore della copertina · Codice SBN · Numero BNI · DOI · Pubblico di riferimento

Fonti principali — SBN, Open Library, Google Books e cataloghi MARC.

### Audiolibri

Titolo originale · Prima pubblicazione · Soggetti · Ambientazione · Periodo storico · Indice dei contenuti · Autore della copertina · Codice SBN · Numero BNI · DOI · Pubblico di riferimento · Generi · Numero di supporti · Canali audio · Produttori · Formato audio · Versione integrale o ridotta · Numero di capitoli · Studio di registrazione · Lingue audio

Fonti principali — Cataloghi bibliografici e metadati dei file audio.

### Dischi

Prima pubblicazione · Generi · Stili musicali · Tipo di pubblicazione · Numero di supporti · Velocità di riproduzione · Canali audio · Matrice e incisioni · Confezione · Stabilimento di stampa · Produttori

Fonti principali — MusicBrainz, Discogs e Deezer.

### Film e serie

Titolo originale · Prima pubblicazione · Ambientazione · Periodo storico · Pubblico di riferimento · Generi · Numero di supporti · Canali audio · Confezione · Produttori · Formato audio · Sceneggiatura · Direzione della fotografia · Montaggio · Musiche · Lingue audio · Formato video · Rapporto d’aspetto · Stagioni · Episodi · Colore o bianco e nero · Distributore

Fonti principali — TMDB e Wikidata.

### Fumetti

Titolo originale · Prima pubblicazione · Soggetti · Ambientazione · Periodo storico · Legatura · Illustrazioni · Autore della copertina · Codice SBN · Numero BNI · DOI · Pubblico di riferimento · Data di copertina · Gruppi di personaggi · Luoghi della storia · Variante di copertina · Colore o bianco e nero

Fonti principali — Comic Vine e cataloghi bibliografici.

### Videogiochi

Titolo originale · Prima pubblicazione · Soggetti · Ambientazione · Pubblico di riferimento · Generi · Confezione · Produttori · Sceneggiatura · Musiche · Lingue audio · Modalità di gioco · Motore grafico · Distributore · Requisiti di sistema · Meccaniche di gioco · Espansioni · Gioco base

Fonti principali — Wikidata.

### Giochi da tavolo

Titolo originale · Prima pubblicazione · Soggetti · Generi · Confezione · Modalità di gioco · Meccaniche di gioco · Espansioni · Gioco base · Componenti · Lingua del regolamento

Fonti principali — Wikidata e BoardGameGeek.

### Altri oggetti

Soggetti · Periodo storico · Tipo di oggetto · Materiali · Tecnica · Fabbricante · Modello · Numero di serie dell’oggetto · Luogo di origine · Diritti e licenza

Fonti principali — Wikidata tramite identificativo Q e server personale.

## Server API personale

Per una ricerca tramite ISBN o EAN, oltre al titolo puoi restituire un oggetto `extra` con le chiavi riportate sotto. Pinakes accetta testo, numeri e liste di nomi. Ignora le chiavi sconosciute e non importa nei dettagli note private, indirizzi di file o dati di provenienza della copia.

```json
{"title":"Titolo di esempio","extra":{"legatura":"Tela","soggetti":["Viaggi","Città"],"indice":"Introduzione\nCapitolo primo"}}
```

| Campo | Chiave in `extra` |
|---|---|
| Titolo originale | `titolo_originale` |
| Prima pubblicazione | `prima_uscita` |
| Soggetti | `soggetti` |
| Ambientazione | `ambientazione` |
| Periodo storico | `periodo` |
| Indice dei contenuti | `indice` |
| Legatura | `legatura` |
| Illustrazioni | `illustrazioni` |
| Autore della copertina | `copertinista` |
| Codice SBN | `bid` |
| Numero BNI | `bni` |
| DOI | `doi` |
| Pubblico di riferimento | `pubblico` |
| Generi | `generi` |
| Stili musicali | `stili` |
| Tipo di pubblicazione | `tipo_uscita` |
| Numero di supporti | `supporti` |
| Velocità di riproduzione | `velocita` |
| Canali audio | `canali` |
| Matrice e incisioni | `matrice` |
| Confezione | `confezione` |
| Stabilimento di stampa | `stampa` |
| Produttori | `produttori` |
| Formato audio | `formato_audio` |
| Versione integrale o ridotta | `versione_audio` |
| Numero di capitoli | `capitoli` |
| Studio di registrazione | `studio_audio` |
| Sceneggiatura | `sceneggiatura` |
| Direzione della fotografia | `fotografia` |
| Montaggio | `montaggio` |
| Musiche | `musiche` |
| Lingue audio | `lingue_audio` |
| Formato video | `formato_video` |
| Rapporto d’aspetto | `proporzioni` |
| Stagioni | `stagioni` |
| Episodi | `episodi` |
| Data di copertina | `data_copertina` |
| Gruppi di personaggi | `squadre` |
| Luoghi della storia | `luoghi` |
| Variante di copertina | `variante` |
| Colore o bianco e nero | `colore` |
| Modalità di gioco | `modalita` |
| Motore grafico | `motore` |
| Distributore | `distributore` |
| Requisiti di sistema | `requisiti` |
| Meccaniche di gioco | `meccaniche` |
| Espansioni | `espansioni` |
| Gioco base | `gioco_base` |
| Componenti | `componenti` |
| Lingua del regolamento | `regole` |
| Tipo di oggetto | `categoria` |
| Materiali | `materiale` |
| Tecnica | `tecnica` |
| Fabbricante | `fabbricante` |
| Modello | `modello` |
| Numero di serie dell’oggetto | `seriale` |
| Luogo di origine | `origine` |
| Diritti e licenza | `diritti` |

## Libro di esempio

Lo script `tools/seed-demo.py` legge `tools/sample-calvino.json`. La scheda dimostrativa di *Le città invisibili* riprende la [notizia bibliografica MIL0115335](https://www.librinlinea.it/search/public/appl/dettaglio.php?bid=MIL0115335&clean_preferiti=y) e le informazioni sulla [prima edizione nei Supercoralli](https://diacritica.it/letture-critiche/il-privilegio-della-leggerezza-per-una-lettura-di-le-citta-invisibili.html). La descrizione, i soggetti e il riepilogo dell’indice sono redazionali. Dati di acquisto, valore, collocazione, stato della copia, dedica, recensione e avanzamento sono esempi.
