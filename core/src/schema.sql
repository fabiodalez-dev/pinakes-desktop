CREATE TABLE editori (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (trim(nome) <> ''),
  sito_web TEXT, note TEXT, logo TEXT,
  indirizzo TEXT, telefono TEXT, email TEXT, referente_nome TEXT, referente_telefono TEXT, referente_email TEXT, codice_fiscale TEXT
);
CREATE TABLE autori (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL CHECK (trim(nome) <> ''), pseudonimo TEXT,
  data_nascita TEXT, data_morte TEXT, nazionalita TEXT, biografia TEXT, sito_web TEXT,
  -- who they are on Wikidata; where the text and the picture come from, and under which licence they may be shown
  wikidata TEXT, biografia_fonte TEXT, biografia_licenza TEXT,
  ritratto TEXT, ritratto_fonte TEXT, ritratto_licenza TEXT, ritratto_autore TEXT,
  chiave TEXT NOT NULL -- names::search_form with sorted words: "Levi, Primo" = "Primo Levi"
);
CREATE INDEX autori_chiave ON autori(chiave);
CREATE TABLE generi (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL CHECK (trim(nome) <> ''),
  parent_id INTEGER REFERENCES generi(id) ON DELETE CASCADE CHECK (parent_id IS NULL OR parent_id <> id)
);
CREATE INDEX generi_parent ON generi(parent_id);
CREATE UNIQUE INDEX generi_nome ON generi(coalesce(parent_id, 0), nome COLLATE NOCASE);
CREATE TABLE collane (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (trim(nome) <> ''), descrizione TEXT,
  -- a universe holds series, a series holds cycles: each stands inside at most one other, at its place
  tipo TEXT NOT NULL DEFAULT 'collana' CHECK (tipo IN ('collana','serie','universo','ciclo','stagione','spin_off','arco','opera','altro')),
  parent_id INTEGER REFERENCES collane(id) ON DELETE SET NULL CHECK (parent_id IS NULL OR parent_id <> id), ordine INTEGER NOT NULL DEFAULT 0,
  -- how many volumes it has in all, when one knows: what is missing is worked out from here
  volumi INTEGER CHECK (volumi IS NULL OR volumi BETWEEN 1 AND 9999),
  indice_volumi TEXT, indice_online TEXT,
  -- series of one world that stand side by side share the group; a cycle has a name and a place among the others
  gruppo TEXT, ciclo TEXT, ordine_ciclo INTEGER CHECK (ordine_ciclo IS NULL OR ordine_ciclo BETWEEN 0 AND 65535),
  -- it is over: no other volume will come out
  conclusa INTEGER NOT NULL DEFAULT 0 CHECK (conclusa IN (0,1))
);
CREATE INDEX collane_parent ON collane(parent_id);
-- Places inside places: a house, its rooms, a bookcase, a shelf, a box on it. Two with the same name never stand side by side.
CREATE TABLE posizioni (
  id INTEGER PRIMARY KEY AUTOINCREMENT, parent_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL CHECK (parent_id IS NULL OR parent_id <> id),
  tipo TEXT NOT NULL CHECK (tipo IN ('casa','stanza','scaffale','mensola','scatola')), nome TEXT NOT NULL CHECK (trim(nome) <> ''),
  genere_id INTEGER REFERENCES generi(id) ON DELETE SET NULL, ordine INTEGER NOT NULL DEFAULT 0,
  -- written by places::down whenever the tree changes: the way to here, and the same as room, bookcase and shelf
  percorso TEXT NOT NULL DEFAULT '', stanza TEXT NOT NULL DEFAULT '', scaffale TEXT NOT NULL DEFAULT '', mensola TEXT NOT NULL DEFAULT '',
  -- how many centimetres of spines it holds, when somebody measured it; and the last time what stands here was checked
  -- against what should (places::conclude): the day, and the counts as a small JSON
  larghezza_cm REAL CHECK (larghezza_cm IS NULL OR larghezza_cm > 0), riscontro_il TEXT, riscontro_esito TEXT
);
CREATE UNIQUE INDEX posizioni_nome ON posizioni(coalesce(parent_id, 0), tipo, nome);
CREATE INDEX posizioni_parent ON posizioni(parent_id);
CREATE INDEX posizioni_colonne ON posizioni(stanza, scaffale, mensola);
-- The kinds of items. The first ones come with the program (types.rs writes them), the others are made at home:
-- `mostra` are the fields that an item of the kind shows when they are empty too.
CREATE TABLE tipi (
  codice TEXT PRIMARY KEY CHECK (codice <> ''), nome TEXT NOT NULL CHECK (trim(nome) <> ''), icona TEXT NOT NULL DEFAULT 'scatola',
  forma TEXT NOT NULL DEFAULT 'alta' CHECK (forma IN ('alta','quadra','larga')), mostra TEXT NOT NULL DEFAULT '[]',
  ordine INTEGER NOT NULL DEFAULT 0, di_serie INTEGER NOT NULL DEFAULT 0 CHECK (di_serie IN (0,1))
) WITHOUT ROWID;
CREATE TABLE libri (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  titolo TEXT NOT NULL CHECK (trim(titolo) <> ''), sottotitolo TEXT,
  isbn10 TEXT, isbn13 TEXT, ean TEXT, issn TEXT,
  anno_pubblicazione INTEGER, lingua TEXT, original_languages TEXT, edizione TEXT, luogo_pubblicazione TEXT,
  numero_pagine INTEGER CHECK (numero_pagine IS NULL OR numero_pagine >= 0),
  genere_id INTEGER REFERENCES generi(id) ON DELETE SET NULL,
  classificazione_dewey TEXT, formato TEXT,
  tipo_media TEXT NOT NULL DEFAULT 'libro' REFERENCES tipi(codice),
  collana_id INTEGER REFERENCES collane(id) ON DELETE SET NULL, numero_serie TEXT,
  descrizione TEXT, parole_chiave TEXT, copertina TEXT,
  posizione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL, posizione_progressiva INTEGER,
  copie_totali INTEGER NOT NULL DEFAULT 1 CHECK (copie_totali BETWEEN 0 AND 2000),
  is_desiderata INTEGER NOT NULL DEFAULT 0 CHECK (is_desiderata IN (0,1)),
  -- whether who keeps the library is among those who want it: the others say so in `personali`
  desidera INTEGER NOT NULL DEFAULT 1 CHECK (desidera IN (0,1)),
  prezzo REAL CHECK (prezzo IS NULL OR prezzo >= 0), value REAL CHECK (value IS NULL OR value >= 0),
  data_acquisizione TEXT, from_where TEXT, tipo_acquisizione TEXT, condition_lt TEXT,
  peso REAL, dimensioni TEXT,
  stato_lettura TEXT NOT NULL DEFAULT 'da_leggere' CHECK (stato_lettura IN ('da_leggere','in_lettura','letto','abbandonato')),
  date_started TEXT, date_read TEXT,
  -- where one is: a page, a percentage or a minute, as avanzamento_in says
  pagina_corrente INTEGER, avanzamento_in TEXT NOT NULL DEFAULT 'pagine' CHECK (avanzamento_in IN ('pagine','percento','minuti')),
  -- from half a star to five, by halves; a whole vote is kept as a whole number
  rating NUMERIC CHECK (rating IS NULL OR (rating BETWEEN 0.5 AND 5 AND rating * 2 = CAST(rating * 2 AS INTEGER))),
  review TEXT, private_comment TEXT, preferito INTEGER NOT NULL DEFAULT 0,
  durata_minuti INTEGER, interpreti TEXT, sottotitoli TEXT, classificazione_eta TEXT, codice_regione TEXT,
  -- records and films: one track a line, "A1. So What (9:22)"
  tracce TEXT, numero_catalogo TEXT, paese TEXT,
  -- games: on what they run and how many play; comics: who is in it and the story it is a part of
  piattaforma TEXT, giocatori TEXT, personaggi TEXT, arco TEXT,
  -- LibraryThing columns the interface does not edit, kept so an import and an export lose nothing
  extra TEXT NOT NULL DEFAULT '{}',
  -- the day the catalogues last had nothing for it, and whether what they gave was only a guess
  -- whose it is at home, whether it is signed and by whom, and whether it never leaves
  proprietario TEXT, firmata INTEGER NOT NULL DEFAULT 0 CHECK (firmata IN (0,1)), dedica TEXT, non_prestare INTEGER NOT NULL DEFAULT 0 CHECK (non_prestare IN (0,1)),
  -- kept out of the pages made for others (site.rs)
  non_pubblicare INTEGER NOT NULL DEFAULT 0 CHECK (non_pubblicare IN (0,1)),
  uscito INTEGER NOT NULL DEFAULT 0 CHECK (uscito IN (0,1)), acquisto TEXT NOT NULL DEFAULT '' CHECK (acquisto IN ('','ordinato','in_arrivo')), ordinato_il TEXT, atteso_il TEXT, nota_ordine TEXT, -- gone for good (leave.rs: put aside as the bin does, and never listed there); a wish that was ordered and is on its way (orders.rs)
  cercato_il TEXT, da_ricontrollare INTEGER NOT NULL DEFAULT 0 CHECK (da_ricontrollare IN (0,1)),
  opera TEXT NOT NULL DEFAULT '', opera_fissa TEXT CHECK (opera_fissa IS NULL OR opera_fissa GLOB 'unita:????????' OR opera_fissa GLOB 'sola:????????'),
  cerca TEXT NOT NULL DEFAULT '', cerca_fold TEXT NOT NULL DEFAULT '', ordine_autore TEXT NOT NULL DEFAULT '', ordine_titolo TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (datetime('now')), updated_at TEXT NOT NULL DEFAULT (datetime('now')), deleted_at TEXT
);
-- A deleted book gives its identifiers back, so the same edition can be added again.
CREATE UNIQUE INDEX libri_isbn13 ON libri(isbn13) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX libri_isbn10 ON libri(isbn10) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX libri_ean ON libri(ean) WHERE deleted_at IS NULL;
CREATE INDEX libri_posizione ON libri(posizione_id, posizione_progressiva);
CREATE INDEX libri_genere ON libri(genere_id);
CREATE INDEX libri_collana ON libri(collana_id);
CREATE INDEX libri_tipo ON libri(tipo_media);
CREATE INDEX libri_opera ON libri(opera);
CREATE INDEX libri_opera_fissa ON libri(opera_fissa) WHERE opera_fissa IS NOT NULL;
CREATE INDEX libri_titolo ON libri(titolo COLLATE NOCASE);
-- the lists by title and by author are read in their order, with no sorting of every item for one page
CREATE INDEX libri_ordine_titolo ON libri(ordine_titolo, id);
CREATE INDEX libri_ordine_autore ON libri(ordine_autore = '', ordine_autore, ordine_titolo, id);
CREATE TABLE libri_autori (
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  autore_id INTEGER NOT NULL REFERENCES autori(id) ON DELETE CASCADE,
  ruolo TEXT NOT NULL CHECK (ruolo IN ('principale','co-autore','traduttore','illustratore','curatore','colorista','sceneggiatore','disegnatore','inchiostratore','letterista')),
  ordine INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (libro_id, autore_id, ruolo)
) WITHOUT ROWID;
CREATE INDEX libri_autori_autore ON libri_autori(autore_id);
CREATE TABLE libri_editori (
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  editore_id INTEGER NOT NULL REFERENCES editori(id) ON DELETE CASCADE,
  ordine INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (libro_id, editore_id)
) WITHOUT ROWID;
CREATE INDEX libri_editori_editore ON libri_editori(editore_id);
-- The other series of an item: the first one is in the item itself.
CREATE TABLE libri_collane (
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  collana_id INTEGER NOT NULL REFERENCES collane(id) ON DELETE CASCADE,
  numero_serie TEXT, PRIMARY KEY (libro_id, collana_id)
) WITHOUT ROWID;
CREATE INDEX libri_collane_collana ON libri_collane(collana_id);
-- One row for each copy at home. Where the first one stands, and what is told of it, is in the item itself:
-- who has a single copy of everything never meets this table.
CREATE TABLE copie (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  numero INTEGER NOT NULL CHECK (numero > 0),
  etichetta TEXT COLLATE NOCASE UNIQUE CHECK (etichetta IS NULL OR trim(etichetta) <> ''),
  stato TEXT NOT NULL DEFAULT '' CHECK (stato IN ('','danneggiata','persa')), nota TEXT,
  posizione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL, condizione TEXT, proprietario TEXT,
  prezzo REAL CHECK (prezzo IS NULL OR prezzo >= 0), data_acquisizione TEXT, UNIQUE (libro_id, numero)
);
CREATE INDEX copie_posizione ON copie(posizione_id);
-- What left the library for good: sold, given, donated, lost. A whole item is put aside as the bin does and marked `uscito`;
-- of an item with several copies one may leave alone: `copia` keeps what was written of it, to put it back as it was, and
-- `pagato` what it had cost, which goes on counting in what was spent. `copia` is NULL when the whole item left.
CREATE TABLE uscite (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  motivo TEXT NOT NULL CHECK (motivo IN ('venduto','regalato','donato','perso','altro')), giorno TEXT NOT NULL,
  -- to whom, as it was written that day, and the person when it is one of `persone`
  a_chi TEXT, persona_id INTEGER REFERENCES persone(id) ON DELETE SET NULL,
  prezzo REAL CHECK (prezzo IS NULL OR prezzo >= 0), nota TEXT, copia TEXT, pagato REAL,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX uscite_libro ON uscite(libro_id);
CREATE INDEX uscite_persona ON uscite(persona_id);
-- Collections made by hand: an item may be in more than one, in the order one likes.
CREATE TABLE raccolte (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (trim(nome) <> ''), nota TEXT,
  ordine INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL DEFAULT (datetime('now')),
  -- a dynamic collection: the filters of the list of items, as its address writes them (stato=da_leggere&editore=12).
  -- NULL is a list made by hand, whose items are in raccolte_libri
  regole TEXT CHECK (regole IS NULL OR trim(regole) <> '')
);
CREATE TABLE raccolte_libri (
  raccolta_id INTEGER NOT NULL REFERENCES raccolte(id) ON DELETE CASCADE,
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  ordine INTEGER NOT NULL DEFAULT 0, nota TEXT, PRIMARY KEY (raccolta_id, libro_id)
) WITHOUT ROWID;
CREATE INDEX raccolte_libri_libro ON raccolte_libri(libro_id);
-- Tags are for who lives here: the keywords are what the catalogues say, and these are not among them.
CREATE TABLE tag (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (trim(nome) <> ''),
  colore TEXT NOT NULL DEFAULT 'grigio' CHECK (colore IN ('grigio','rosso','arancio','giallo','verde','azzurro','blu','viola','rosa')),
  -- what has it is kept out of the pages made for others (site.rs)
  fuori_pagina INTEGER NOT NULL DEFAULT 0 CHECK (fuori_pagina IN (0,1))
);
CREATE TABLE libri_tag (
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  tag_id INTEGER NOT NULL REFERENCES tag(id) ON DELETE CASCADE, PRIMARY KEY (libro_id, tag_id)
) WITHOUT ROWID;
CREATE INDEX libri_tag_tag ON libri_tag(tag_id);
-- Fields made at home, for every item or for those of one kind.
CREATE TABLE campi (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (trim(nome) <> ''),
  tipo TEXT NOT NULL CHECK (tipo IN ('testo','numero','data','si_no','scelta')), scelte TEXT NOT NULL DEFAULT '[]',
  tipo_media TEXT REFERENCES tipi(codice), ordine INTEGER NOT NULL DEFAULT 0
);
-- `valore` has no type of its own: numbers stay numbers and sort as such.
CREATE TABLE campi_valori (
  campo_id INTEGER NOT NULL REFERENCES campi(id) ON DELETE CASCADE,
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  valore NOT NULL, PRIMARY KEY (campo_id, libro_id)
) WITHOUT ROWID;
CREATE INDEX campi_valori_libro ON campi_valori(libro_id);
-- Receipts, booklets, scans: files of any kind, never opened but when somebody asks for it.
CREATE TABLE allegati (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  file TEXT NOT NULL UNIQUE, nome TEXT NOT NULL, dimensione INTEGER NOT NULL, quando TEXT NOT NULL DEFAULT (date('now', 'localtime'))
);
CREATE INDEX allegati_libro ON allegati(libro_id);
-- What is read or heard on a screen: more than one file for an item, which may be on the shelf as well. `posto` is a name in
-- the folder of the library, or the whole path of a file that stays where it is. `punto` is where the reading got to.
CREATE TABLE digitali (
  id INTEGER PRIMARY KEY AUTOINCREMENT, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  -- collegato: 0 kept here, 1 left where it is, 2 left somewhere by another library: nothing touches it until it is chosen here
  posto TEXT NOT NULL, collegato INTEGER NOT NULL DEFAULT 0 CHECK (collegato IN (0,1,2)),
  -- originale: the file as it was before somebody corrected it here, or where the linked one still is
  originale TEXT,
  nome TEXT NOT NULL, formato TEXT NOT NULL, dimensione INTEGER NOT NULL, impronta TEXT NOT NULL,
  protetto INTEGER NOT NULL DEFAULT 0 CHECK (protetto IN (0,1)), durata INTEGER,
  punto TEXT, fatto REAL CHECK (fatto IS NULL OR fatto BETWEEN 0 AND 1), letto_il TEXT, secondi INTEGER NOT NULL DEFAULT 0,
  seduta_id INTEGER REFERENCES sedute(id) ON DELETE SET NULL, quando TEXT NOT NULL DEFAULT (date('now', 'localtime'))
);
CREATE INDEX digitali_libro ON digitali(libro_id);
CREATE INDEX digitali_impronta ON digitali(impronta);
-- Where a file of an item was sent, and how: with a cable or by e-mail.
CREATE TABLE invii (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE, lettore TEXT NOT NULL,
  modo TEXT NOT NULL CHECK (modo IN ('cavo','posta')), formato TEXT NOT NULL, quando TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);
CREATE INDEX invii_libro ON invii(libro_id);
-- What each Kobo was given: the print of it and the turn it went out in (see kobo.rs). `accesso` is in the settings.
CREATE TABLE consegne (
  accesso TEXT NOT NULL, voce TEXT NOT NULL CHECK (voce IN ('libro','lista','stato')), numero INTEGER NOT NULL,
  impronta TEXT NOT NULL, giro INTEGER NOT NULL, PRIMARY KEY (accesso, voce, numero)
) WITHOUT ROWID;
-- The news one follows, which articles were already taken, and the issues made of them (see news.rs): not books, and not in the copies.
CREATE TABLE notizie_fonti (
  id INTEGER PRIMARY KEY AUTOINCREMENT, nome TEXT NOT NULL CHECK (trim(nome) <> ''), indirizzo TEXT NOT NULL UNIQUE,
  attiva INTEGER NOT NULL DEFAULT 1 CHECK (attiva IN (0,1)), esito TEXT, quando TEXT
);
CREATE TABLE notizie_viste (
  fonte_id INTEGER NOT NULL REFERENCES notizie_fonti(id) ON DELETE CASCADE, chiave TEXT NOT NULL, PRIMARY KEY (fonte_id, chiave)
) WITHOUT ROWID;
CREATE TABLE notizie_numeri (
  id INTEGER PRIMARY KEY AUTOINCREMENT, posto TEXT NOT NULL UNIQUE, titolo TEXT NOT NULL, articoli INTEGER NOT NULL, dimensione INTEGER NOT NULL,
  punto TEXT, fatto REAL CHECK (fatto IS NULL OR fatto BETWEEN 0 AND 1), letto_il TEXT, quando TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);
-- The files seen in the folders one follows: those not in the library are proposed, unless they were set aside.
CREATE TABLE seguiti (
  percorso TEXT PRIMARY KEY, dimensione INTEGER NOT NULL, modificato INTEGER NOT NULL, impronta TEXT NOT NULL,
  ignorato INTEGER NOT NULL DEFAULT 0 CHECK (ignorato IN (0,1))
) WITHOUT ROWID;
CREATE INDEX seguiti_impronta ON seguiti(impronta);
-- Bookmarks and highlights of a file. A highlight is a quotation of the diary, and what is written about it a note there:
-- the two stay when the file goes, and take the highlight away when they are deleted.
CREATE TABLE segni (
  id INTEGER PRIMARY KEY, digitale_id INTEGER NOT NULL REFERENCES digitali(id) ON DELETE CASCADE,
  appunto_id INTEGER REFERENCES appunti(id) ON DELETE CASCADE, nota_id INTEGER REFERENCES appunti(id) ON DELETE SET NULL,
  tipo TEXT NOT NULL CHECK (tipo IN ('segnalibro','evidenza')), punto TEXT NOT NULL, testo TEXT NOT NULL DEFAULT '',
  colore TEXT, quando TEXT NOT NULL DEFAULT (date('now', 'localtime')), lettore_id INTEGER REFERENCES lettori(id) ON DELETE CASCADE
);
-- Where each of the people of the house got to in a file. Same names as in `digitali`, which has the place of who keeps the library.
CREATE TABLE digitali_lettori (
  digitale_id INTEGER NOT NULL REFERENCES digitali(id) ON DELETE CASCADE, lettore_id INTEGER NOT NULL REFERENCES lettori(id) ON DELETE CASCADE,
  punto TEXT, fatto REAL CHECK (fatto IS NULL OR fatto BETWEEN 0 AND 1), letto_il TEXT, secondi INTEGER NOT NULL DEFAULT 0,
  seduta_id INTEGER REFERENCES sedute(id) ON DELETE SET NULL, PRIMARY KEY (digitale_id, lettore_id)
) WITHOUT ROWID;
CREATE INDEX digitali_lettori_lettore ON digitali_lettori(lettore_id);
CREATE INDEX digitali_lettori_seduta ON digitali_lettori(seduta_id);
CREATE INDEX segni_lettore ON segni(lettore_id);
CREATE INDEX segni_digitale ON segni(digitale_id);
CREATE INDEX segni_appunto ON segni(appunto_id);
CREATE INDEX segni_nota ON segni(nota_id);
-- Who borrows. The key is the name without capitals and accents: the same name is the same person.
CREATE TABLE persone (
  id INTEGER PRIMARY KEY AUTOINCREMENT, nome TEXT NOT NULL CHECK (trim(nome) <> ''), chiave TEXT NOT NULL UNIQUE,
  contatti TEXT, nota TEXT, foto TEXT UNIQUE, created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE gruppi (id INTEGER PRIMARY KEY, nome TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (trim(nome) <> ''));
CREATE TABLE persone_gruppi (
  persona_id INTEGER NOT NULL REFERENCES persone(id) ON DELETE CASCADE,
  gruppo_id INTEGER NOT NULL REFERENCES gruppi(id) ON DELETE CASCADE, PRIMARY KEY (persona_id, gruppo_id)
) WITHOUT ROWID;
CREATE INDEX persone_gruppi_gruppo ON persone_gruppi(gruppo_id);
CREATE TABLE prestiti (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  copia_id INTEGER REFERENCES copie(id) ON DELETE SET NULL,
  -- the person, and the name and the contact as they were written that day
  persona_id INTEGER REFERENCES persone(id) ON DELETE SET NULL,
  persona TEXT NOT NULL CHECK (trim(persona) <> ''), contatto TEXT,
  data_prestito TEXT NOT NULL, data_scadenza TEXT CHECK (data_scadenza IS NULL OR data_scadenza >= data_prestito),
  data_restituzione TEXT CHECK (data_restituzione IS NULL OR data_restituzione >= data_prestito), note TEXT,
  -- how it was when it left and when it came back
  stato_uscita TEXT, stato_rientro TEXT, nota_rientro TEXT,
  -- the last day somebody was reminded of it
  sollecitato TEXT,
  -- when it was written here and when it was closed, and by whom of the house: not to be changed by hand, unlike the days above
  created_at TEXT DEFAULT (datetime('now')), chiuso_il TEXT, lettore_id INTEGER REFERENCES lettori(id) ON DELETE SET NULL
);
CREATE INDEX prestiti_libro ON prestiti(libro_id);
CREATE INDEX prestiti_persona ON prestiti(persona_id);
-- a copy is with one person at a time
CREATE UNIQUE INDEX prestiti_copia ON prestiti(copia_id) WHERE data_restituzione IS NULL;
-- Every time the day of the return was moved further on.
CREATE TABLE rinnovi (
  id INTEGER PRIMARY KEY, prestito_id INTEGER NOT NULL REFERENCES prestiti(id) ON DELETE CASCADE,
  giorno TEXT NOT NULL, da TEXT, a TEXT NOT NULL
);
CREATE INDEX rinnovi_prestito ON rinnovi(prestito_id);
-- Who waits for an item, in the order they asked. The loan that ends the wait is kept, so that undoing it brings the wait back.
CREATE TABLE prenotazioni (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  persona_id INTEGER NOT NULL REFERENCES persone(id) ON DELETE CASCADE,
  giorno TEXT NOT NULL, dal TEXT, nota TEXT, ordine INTEGER NOT NULL DEFAULT 0,
  prestito_id INTEGER REFERENCES prestiti(id) ON DELETE SET NULL, UNIQUE (libro_id, persona_id)
);
CREATE INDEX prenotazioni_persona ON prenotazioni(persona_id);
CREATE INDEX prenotazioni_prestito ON prenotazioni(prestito_id);
-- What is in this house and belongs to somebody else: it is not in the collection.
CREATE TABLE presi (
  id INTEGER PRIMARY KEY, titolo TEXT NOT NULL CHECK (trim(titolo) <> ''), autore TEXT,
  persona_id INTEGER REFERENCES persone(id) ON DELETE SET NULL, persona TEXT NOT NULL CHECK (trim(persona) <> ''),
  dal TEXT NOT NULL, entro TEXT CHECK (entro IS NULL OR entro >= dal), reso TEXT CHECK (reso IS NULL OR reso >= dal), nota TEXT
);
CREATE INDEX presi_persona ON presi(persona_id);
-- What somebody who borrows has asked from their own page: more time for a loan, or an item. `nome`: who asks without being
-- one of the people above.
CREATE TABLE richieste (
  id INTEGER PRIMARY KEY, persona_id INTEGER REFERENCES persone(id) ON DELETE CASCADE, nome TEXT,
  tipo TEXT NOT NULL CHECK (tipo IN ('proroga','prestito')), prestito_id INTEGER REFERENCES prestiti(id) ON DELETE CASCADE,
  libro_id INTEGER REFERENCES libri(id) ON DELETE CASCADE, fino TEXT, testo TEXT,
  stato TEXT NOT NULL DEFAULT 'aperta' CHECK (stato IN ('aperta','accolta','rifiutata')), risposta TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now')), chiusa TEXT
);
CREATE INDEX richieste_persona ON richieste(persona_id);
CREATE INDEX richieste_libro ON richieste(libro_id);
CREATE INDEX richieste_prestito ON richieste(prestito_id);
-- The libraries of others that are searched from here (friends.rs). The code of a link is not here: it stays on this computer.
CREATE TABLE amici (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL CHECK (trim(nome) <> ''), indirizzo TEXT NOT NULL UNIQUE,
  tipo TEXT NOT NULL CHECK (tipo IN ('collegamento','pagina')), created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
-- The other people of the house. Who keeps the library is not one of them: what is theirs is in the item itself, and
-- has no `lettore_id` in the tables below. `codice` is what a device at home is known by.
CREATE TABLE lettori (
  id INTEGER PRIMARY KEY AUTOINCREMENT, codice TEXT NOT NULL UNIQUE, nome TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (trim(nome) <> ''),
  livello TEXT NOT NULL DEFAULT 'guarda' CHECK (livello IN ('guarda','presta','gestisce')),
  eta INTEGER CHECK (eta IS NULL OR eta BETWEEN 0 AND 99), created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
-- What each of them has read, thinks and wants. Same names and same rules as in `libri`.
CREATE TABLE personali (
  lettore_id INTEGER NOT NULL REFERENCES lettori(id) ON DELETE CASCADE,
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  stato_lettura TEXT NOT NULL DEFAULT 'da_leggere' CHECK (stato_lettura IN ('da_leggere','in_lettura','letto','abbandonato')),
  date_started TEXT, date_read TEXT, pagina_corrente INTEGER, avanzamento_in TEXT CHECK (avanzamento_in IS NULL OR avanzamento_in IN ('pagine','percento','minuti')),
  rating NUMERIC CHECK (rating IS NULL OR (rating BETWEEN 0.5 AND 5 AND rating * 2 = CAST(rating * 2 AS INTEGER))),
  review TEXT, private_comment TEXT, preferito INTEGER NOT NULL DEFAULT 0, desidera INTEGER NOT NULL DEFAULT 0 CHECK (desidera IN (0,1)),
  PRIMARY KEY (lettore_id, libro_id)
) WITHOUT ROWID;
CREATE INDEX personali_libro ON personali(libro_id);
-- The items a person does not see from their devices, one by one or by a tag.
CREATE TABLE nascosti (
  lettore_id INTEGER NOT NULL REFERENCES lettori(id) ON DELETE CASCADE,
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE, PRIMARY KEY (lettore_id, libro_id)
) WITHOUT ROWID;
CREATE INDEX nascosti_libro ON nascosti(libro_id);
CREATE TABLE nascosti_tag (
  lettore_id INTEGER NOT NULL REFERENCES lettori(id) ON DELETE CASCADE,
  tag_id INTEGER NOT NULL REFERENCES tag(id) ON DELETE CASCADE, PRIMARY KEY (lettore_id, tag_id)
) WITHOUT ROWID;
CREATE INDEX nascosti_tag_tag ON nascosti_tag(tag_id);
-- Every time an item was read. The last one is also in the dates of the item itself.
CREATE TABLE letture (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  inizio TEXT, fine TEXT CHECK (fine IS NULL OR inizio IS NULL OR fine >= inizio),
  abbandonata INTEGER NOT NULL DEFAULT 0 CHECK (abbandonata IN (0,1)),
  voto NUMERIC CHECK (voto IS NULL OR (voto BETWEEN 0.5 AND 5 AND voto * 2 = CAST(voto * 2 AS INTEGER))), nota TEXT,
  lettore_id INTEGER REFERENCES lettori(id) ON DELETE CASCADE
);
CREATE INDEX letture_libro ON letture(libro_id);
CREATE INDEX letture_fine ON letture(fine);
CREATE INDEX letture_lettore ON letture(lettore_id);
-- One sitting with an item: the day, and how many pages and minutes it took.
CREATE TABLE sedute (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  giorno TEXT NOT NULL, pagine INTEGER CHECK (pagine IS NULL OR pagine >= 0), minuti INTEGER CHECK (minuti IS NULL OR minuti BETWEEN 0 AND 1440), nota TEXT,
  lettore_id INTEGER REFERENCES lettori(id) ON DELETE CASCADE,
  CHECK (coalesce(pagine, 0) + coalesce(minuti, 0) > 0)
);
CREATE INDEX sedute_libro ON sedute(libro_id);
CREATE INDEX sedute_giorno ON sedute(giorno);
CREATE INDEX sedute_lettore ON sedute(lettore_id);
CREATE TABLE appunti (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  quando TEXT NOT NULL, pagina TEXT, testo TEXT NOT NULL CHECK (trim(testo) <> ''), citazione INTEGER NOT NULL DEFAULT 0 CHECK (citazione IN (0,1)),
  -- it comes from a highlight: it is said here, because it stays when the file and its marks are gone
  da_file INTEGER NOT NULL DEFAULT 0 CHECK (da_file IN (0,1)),
  lettore_id INTEGER REFERENCES lettori(id) ON DELETE CASCADE,
  -- what it was on the reader it came from (clippings.rs): the same highlight read again from a Kindle or a Kobo is not written twice
  origine TEXT
);
CREATE INDEX appunti_libro ON appunti(libro_id);
CREATE INDEX appunti_lettore ON appunti(lettore_id);
CREATE UNIQUE INDEX appunti_origine ON appunti(libro_id, origine) WHERE origine IS NOT NULL;
-- Photographs of the copy at home; some belong to a loan, taken as it left or as it came back.
CREATE TABLE foto (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  prestito_id INTEGER REFERENCES prestiti(id) ON DELETE SET NULL, momento TEXT NOT NULL DEFAULT '' CHECK (momento IN ('','uscita','rientro')),
  file TEXT NOT NULL UNIQUE, didascalia TEXT, quando TEXT NOT NULL DEFAULT (date('now', 'localtime'))
);
CREATE INDEX foto_libro ON foto(libro_id);
CREATE INDEX foto_prestito ON foto(prestito_id);
CREATE TABLE impostazioni (chiave TEXT PRIMARY KEY, valore TEXT NOT NULL) WITHOUT ROWID;
-- What was said about a notice: when the system was told, when the person set it aside. The notices themselves are
-- worked out each time; a key is kind, id and the day it is about.
CREATE TABLE avvisi (chiave TEXT PRIMARY KEY, inviato_il TEXT, visto_il TEXT) WITHOUT ROWID;
-- The number the item has on other sites: IMDb, Discogs, MusicBrainz...
CREATE TABLE identificatori (
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  schema TEXT NOT NULL, valore TEXT NOT NULL,
  PRIMARY KEY (libro_id, schema)
) WITHOUT ROWID;
CREATE INDEX i_identificatori ON identificatori(schema, valore);
-- What others think of it, with the day it was read.
CREATE TABLE valutazioni (
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  fonte TEXT NOT NULL, valore REAL NOT NULL, scala REAL NOT NULL, voti INTEGER, letto_il TEXT NOT NULL,
  PRIMARY KEY (libro_id, fonte)
) WITHOUT ROWID;
-- What was changed in an item, a row for each field: how it was and how it is, in words and not in numbers of other rows.
-- The rows of one operation share `gruppo`; `fonte` says where the change came from: mano, catalogo:<names>, sostituzione, importazione, fusione, ripristino.
CREATE TABLE storia (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE, gruppo INTEGER NOT NULL,
  campo TEXT NOT NULL, prima TEXT, dopo TEXT, fonte TEXT NOT NULL DEFAULT 'mano',
  lettore_id INTEGER REFERENCES lettori(id) ON DELETE SET NULL, quando TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);
CREATE INDEX storia_libro ON storia(libro_id, id);
CREATE INDEX storia_gruppo ON storia(gruppo);
-- Archives, after ISAD(G): a fonds holds series, a series files, a file items. The columns have the names Pinakes web gives them.
CREATE TABLE archivio_unita (
  id INTEGER PRIMARY KEY AUTOINCREMENT, parent_id INTEGER REFERENCES archivio_unita(id) ON DELETE CASCADE CHECK (parent_id IS NULL OR parent_id <> id),
  ordine INTEGER NOT NULL DEFAULT 0,
  reference_code TEXT NOT NULL COLLATE NOCASE CHECK (trim(reference_code) <> ''), institution_code TEXT NOT NULL DEFAULT 'PINAKES' COLLATE NOCASE,
  level TEXT NOT NULL CHECK (level IN ('fonds','series','file','item')),
  constructed_title TEXT NOT NULL CHECK (trim(constructed_title) <> ''), formal_title TEXT,
  date_start INTEGER, date_end INTEGER CHECK (date_end IS NULL OR date_start IS NULL OR date_end >= date_start), predominant_dates TEXT, date_gaps TEXT,
  extent TEXT, scope_content TEXT, appraisal TEXT, accruals TEXT CHECK (accruals IS NULL OR accruals IN ('none','completed','ongoing','irregular')),
  arrangement_system TEXT, access_conditions TEXT, reproduction_rules TEXT, language_codes TEXT, finding_aids TEXT,
  originals_location TEXT, copies_location TEXT, related_units TEXT, archival_history TEXT, acquisition_source TEXT, physical_location TEXT,
  material_status TEXT NOT NULL DEFAULT 'unclassified' CHECK (material_status IN ('unclassified','cataloguing','completed')), registration_date TEXT,
  specific_material TEXT NOT NULL DEFAULT 'text' CHECK (specific_material IN ('text','photograph','poster','postcard','drawing','audio','video','other','map','picture','object','film','microform','electronic','mixed')),
  dimensions TEXT, color_mode TEXT CHECK (color_mode IS NULL OR color_mode IN ('bw','color','mixed')),
  photographer TEXT, publisher TEXT, collection_name TEXT, local_classification TEXT,
  iiif_manifest_url TEXT, rights_statement_url TEXT, ark_identifier TEXT, version_note TEXT,
  published INTEGER NOT NULL DEFAULT 1 CHECK (published IN (0,1)),
  cerca TEXT NOT NULL DEFAULT '', cerca_fold TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (datetime('now')), updated_at TEXT NOT NULL DEFAULT (datetime('now')), UNIQUE (institution_code, reference_code)
);
CREATE INDEX archivio_unita_parent ON archivio_unita(parent_id, ordine);
-- People, bodies and families, after ISAAR(CPF); one of them may be an author of the library.
CREATE TABLE archivio_soggetti (
  id INTEGER PRIMARY KEY, type TEXT NOT NULL CHECK (type IN ('person','corporate','family')),
  authorised_form TEXT NOT NULL CHECK (trim(authorised_form) <> ''), parallel_forms TEXT, other_forms TEXT, identifiers TEXT,
  dates_of_existence TEXT, birth_date TEXT, death_date TEXT, place_of_origin TEXT, history TEXT, places TEXT, legal_status TEXT,
  functions TEXT, mandates TEXT, internal_structure TEXT, general_context TEXT,
  gender TEXT CHECK (gender IS NULL OR gender IN ('female','male','other','unknown')), external_refs TEXT,
  autore_id INTEGER REFERENCES autori(id) ON DELETE SET NULL, cerca TEXT NOT NULL DEFAULT '', cerca_fold TEXT NOT NULL DEFAULT ''
);
CREATE INDEX archivio_soggetti_autore ON archivio_soggetti(autore_id);
CREATE TABLE archivio_ruoli (
  unita_id INTEGER NOT NULL REFERENCES archivio_unita(id) ON DELETE CASCADE,
  soggetto_id INTEGER NOT NULL REFERENCES archivio_soggetti(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('creator','subject','recipient','custodian','associated')), PRIMARY KEY (unita_id, soggetto_id, role)
) WITHOUT ROWID;
CREATE INDEX archivio_ruoli_soggetto ON archivio_ruoli(soggetto_id);
-- Scans, documents and recordings; the first picture is the face of the unit.
CREATE TABLE archivio_file (
  id INTEGER PRIMARY KEY, unita_id INTEGER NOT NULL REFERENCES archivio_unita(id) ON DELETE CASCADE,
  file TEXT NOT NULL UNIQUE, nome TEXT NOT NULL DEFAULT '', mime TEXT NOT NULL, ordine INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX archivio_file_unita ON archivio_file(unita_id, ordine);
-- What was done and where, after RiC.
CREATE TABLE archivio_attivita (
  id INTEGER PRIMARY KEY, title TEXT NOT NULL CHECK (trim(title) <> ''), description TEXT,
  activity_type TEXT NOT NULL DEFAULT 'activity' CHECK (activity_type IN ('function','activity','transaction','task','mandate')),
  parent_id INTEGER REFERENCES archivio_attivita(id) ON DELETE SET NULL CHECK (parent_id IS NULL OR parent_id <> id),
  date_start TEXT, date_end TEXT, is_ongoing INTEGER NOT NULL DEFAULT 0 CHECK (is_ongoing IN (0,1)),
  agent_id INTEGER REFERENCES archivio_soggetti(id) ON DELETE SET NULL, source_ref TEXT, cerca TEXT NOT NULL DEFAULT '', cerca_fold TEXT NOT NULL DEFAULT ''
);
CREATE TABLE archivio_luoghi (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL CHECK (trim(name) <> ''),
  place_type TEXT NOT NULL DEFAULT 'locality' CHECK (place_type IN ('country','region','province','municipality','locality','building','room','geographic_feature','other')),
  parent_id INTEGER REFERENCES archivio_luoghi(id) ON DELETE SET NULL CHECK (parent_id IS NULL OR parent_id <> id),
  latitude REAL CHECK (latitude IS NULL OR latitude BETWEEN -90 AND 90), longitude REAL CHECK (longitude IS NULL OR longitude BETWEEN -180 AND 180),
  geonames_id TEXT, wikidata_id TEXT, tgn_id TEXT, description TEXT, date_start TEXT, date_end TEXT, cerca TEXT NOT NULL DEFAULT '', cerca_fold TEXT NOT NULL DEFAULT ''
);
-- Any of the four with any other. The two ends are of different tables: what goes takes its relations with it, by hand.
CREATE TABLE archivio_relazioni (
  id INTEGER PRIMARY KEY, da_tipo TEXT NOT NULL CHECK (da_tipo IN ('unita','soggetti','attivita','luoghi')), da_id INTEGER NOT NULL,
  a_tipo TEXT NOT NULL CHECK (a_tipo IN ('unita','soggetti','attivita','luoghi')), a_id INTEGER NOT NULL,
  ric_predicate TEXT NOT NULL, qualifier TEXT, certainty TEXT NOT NULL DEFAULT 'certain' CHECK (certainty IN ('certain','probable','uncertain')),
  date_start TEXT, date_end TEXT, source_ref TEXT, UNIQUE (da_tipo, da_id, a_tipo, a_id, ric_predicate)
);
CREATE INDEX archivio_relazioni_a ON archivio_relazioni(a_tipo, a_id);
-- ---- Periodicals: a masthead has years, a year has issues; articles are described on their own. ----
-- `precedente_id`: the masthead this one goes on from. `supplemento_di`: the one it came out with.
CREATE TABLE emeroteca_testate (
  id INTEGER PRIMARY KEY, titolo TEXT NOT NULL CHECK (trim(titolo) <> ''), sottotitolo TEXT,
  issn TEXT, e_issn TEXT, issn_l TEXT, codice_base TEXT,
  tipo TEXT NOT NULL DEFAULT 'rivista' CHECK (tipo IN ('rivista','giornale','magazine','bollettino','fanzine')),
  periodicita TEXT CHECK (periodicita IS NULL OR periodicita IN ('quotidiano','settimanale','quindicinale','mensile','bimestrale','trimestrale','semestrale','annuale','irregolare')),
  stato TEXT NOT NULL DEFAULT 'attiva' CHECK (stato IN ('attiva','chiusa','dismessa')),
  lingua TEXT, luogo TEXT, direttore TEXT, crediti TEXT, registrazione TEXT, anno_inizio INTEGER, anno_fine INTEGER,
  precedente_id INTEGER REFERENCES emeroteca_testate(id) ON DELETE SET NULL CHECK (precedente_id IS NULL OR precedente_id <> id),
  supplemento_di INTEGER REFERENCES emeroteca_testate(id) ON DELETE SET NULL CHECK (supplemento_di IS NULL OR supplemento_di <> id),
  genere_id INTEGER REFERENCES generi(id) ON DELETE SET NULL, classificazione_dewey TEXT, parole_chiave TEXT, descrizione TEXT, sito_web TEXT,
  logo TEXT, posizione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL, prezzo_copertina REAL CHECK (prezzo_copertina IS NULL OR prezzo_copertina >= 0), note_private TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now')), cerca TEXT NOT NULL DEFAULT '', cerca_fold TEXT NOT NULL DEFAULT ''
);
CREATE INDEX emeroteca_testate_genere ON emeroteca_testate(genere_id);
CREATE TABLE emeroteca_testate_editori (
  testata_id INTEGER NOT NULL REFERENCES emeroteca_testate(id) ON DELETE CASCADE,
  editore_id INTEGER NOT NULL REFERENCES editori(id) ON DELETE CASCADE, ordine INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (testata_id, editore_id)
) WITHOUT ROWID;
CREATE INDEX emeroteca_testate_editori_editore ON emeroteca_testate_editori(editore_id);
CREATE TABLE emeroteca_annate (
  id INTEGER PRIMARY KEY, testata_id INTEGER NOT NULL REFERENCES emeroteca_testate(id) ON DELETE CASCADE,
  anno INTEGER NOT NULL, volume TEXT NOT NULL DEFAULT '', serie TEXT, rilegata INTEGER NOT NULL DEFAULT 0 CHECK (rilegata IN (0,1)),
  posizione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL, consistenza TEXT, note_private TEXT, UNIQUE (testata_id, anno, volume)
);
-- `numero` is what is printed; an issue without one is told by its title or its date.
CREATE TABLE emeroteca_fascicoli (
  id INTEGER PRIMARY KEY, annata_id INTEGER NOT NULL REFERENCES emeroteca_annate(id) ON DELETE CASCADE,
  numero TEXT NOT NULL DEFAULT '', progressivo INTEGER, titolo TEXT,
  tipo TEXT NOT NULL DEFAULT 'normale' CHECK (tipo IN ('normale','doppio','speciale','supplemento')), supplementi TEXT,
  data_copertina TEXT, data_pubblicazione TEXT, pagine INTEGER, copertina TEXT, pdf TEXT, codice TEXT, inventario TEXT,
  stato TEXT NOT NULL DEFAULT 'posseduto' CHECK (stato IN ('posseduto','atteso','mancante','reclamato','prestato','smarrito','scartato')),
  condizione TEXT CHECK (condizione IS NULL OR condizione IN ('buono','discreto','danneggiato','in_restauro')),
  acquisizione TEXT CHECK (acquisizione IS NULL OR acquisizione IN ('abbonamento','acquisto','dono','scambio')), prezzo REAL CHECK (prezzo IS NULL OR prezzo >= 0),
  posizione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL, prestato_a TEXT, reclamato_il TEXT, reclami INTEGER NOT NULL DEFAULT 0, note_private TEXT
);
CREATE UNIQUE INDEX emeroteca_fascicoli_numero ON emeroteca_fascicoli(annata_id, numero) WHERE numero <> '';
CREATE INDEX emeroteca_fascicoli_annata ON emeroteca_fascicoli(annata_id);
CREATE INDEX emeroteca_fascicoli_codice ON emeroteca_fascicoli(codice);
CREATE TABLE emeroteca_abbonamenti (
  id INTEGER PRIMARY KEY, testata_id INTEGER NOT NULL REFERENCES emeroteca_testate(id) ON DELETE CASCADE,
  fornitore TEXT NOT NULL CHECK (trim(fornitore) <> ''), costo REAL CHECK (costo IS NULL OR costo >= 0), inizio TEXT, scadenza TEXT,
  automatico INTEGER NOT NULL DEFAULT 0 CHECK (automatico IN (0,1)), attivo INTEGER NOT NULL DEFAULT 1 CHECK (attivo IN (0,1)), note_private TEXT
);
CREATE INDEX emeroteca_abbonamenti_testata ON emeroteca_abbonamenti(testata_id);
-- An article may be of an issue at home, of a masthead only, or of something that is not here: then `contenitore` names it.
CREATE TABLE emeroteca_articoli (
  id INTEGER PRIMARY KEY, titolo TEXT NOT NULL CHECK (trim(titolo) <> ''), sottotitolo TEXT,
  tipo TEXT NOT NULL DEFAULT 'articolo' CHECK (tipo IN ('articolo','editoriale','recensione','intervista','dossier','rubrica')),
  testata_id INTEGER REFERENCES emeroteca_testate(id) ON DELETE SET NULL, fascicolo_id INTEGER REFERENCES emeroteca_fascicoli(id) ON DELETE SET NULL,
  contenitore TEXT, issn TEXT, anno INTEGER, data TEXT, volume TEXT, numero TEXT, pagine TEXT,
  lingua TEXT, doi TEXT, url TEXT, parole_chiave TEXT, abstract TEXT, pdf TEXT, note_private TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now')), cerca TEXT NOT NULL DEFAULT '', cerca_fold TEXT NOT NULL DEFAULT ''
);
CREATE INDEX emeroteca_articoli_testata ON emeroteca_articoli(testata_id);
CREATE INDEX emeroteca_articoli_fascicolo ON emeroteca_articoli(fascicolo_id);
CREATE TABLE emeroteca_articoli_autori (
  articolo_id INTEGER NOT NULL REFERENCES emeroteca_articoli(id) ON DELETE CASCADE,
  autore_id INTEGER NOT NULL REFERENCES autori(id) ON DELETE CASCADE,
  ruolo TEXT NOT NULL DEFAULT 'principale' CHECK (ruolo IN ('principale','co-autore','traduttore','illustratore','curatore')), ordine INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (articolo_id, autore_id)
) WITHOUT ROWID;
CREATE INDEX emeroteca_articoli_autori_autore ON emeroteca_articoli_autori(autore_id);
-- Moving house: a move, its boxes, and what went into each one. A box is a place of kind `scatola`: what is in it is
-- what stands there, and a row of `traslochi_voci` remembers where it came from.
CREATE TABLE traslochi (
  id INTEGER PRIMARY KEY AUTOINCREMENT, nome TEXT NOT NULL CHECK (trim(nome) <> ''), iniziato TEXT NOT NULL, finito TEXT, nota TEXT,
  -- how many centimetres of spines a box holds, to say how many boxes a shelf needs
  larghezza_scatola INTEGER NOT NULL DEFAULT 35 CHECK (larghezza_scatola BETWEEN 5 AND 300),
  posizione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL
);
CREATE TABLE traslochi_scatole (
  id INTEGER PRIMARY KEY AUTOINCREMENT, trasloco_id INTEGER NOT NULL REFERENCES traslochi(id) ON DELETE CASCADE, numero INTEGER NOT NULL CHECK (numero > 0),
  posizione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL, destinazione TEXT, destinazione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL,
  chiusa TEXT, arrivata TEXT, svuotata TEXT, UNIQUE (trasloco_id, numero)
);
CREATE INDEX traslochi_scatole_posizione ON traslochi_scatole(posizione_id);
-- `copia_id` is always written; `da_percorso` is the way to the old place in words, for when the place is no longer there.
CREATE TABLE traslochi_voci (
  id INTEGER PRIMARY KEY AUTOINCREMENT, scatola_id INTEGER NOT NULL REFERENCES traslochi_scatole(id) ON DELETE CASCADE,
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE, copia_id INTEGER REFERENCES copie(id) ON DELETE CASCADE,
  da_posizione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL, da_progressiva INTEGER, da_percorso TEXT, tolta TEXT
);
CREATE INDEX traslochi_voci_scatola ON traslochi_voci(scatola_id);
CREATE INDEX traslochi_voci_libro ON traslochi_voci(libro_id);
CREATE INDEX traslochi_voci_copia ON traslochi_voci(copia_id);
-- The authors and the series whose new titles one wants to hear of («Segui»), and what the catalogues said of them.
-- `seguiti` is another thing: the files seen in the folders that are watched.
CREATE TABLE osservati (
  id INTEGER PRIMARY KEY,
  autore_id INTEGER UNIQUE REFERENCES autori(id) ON DELETE CASCADE,
  collana_id INTEGER UNIQUE REFERENCES collane(id) ON DELETE CASCADE,
  dal TEXT NOT NULL DEFAULT (date('now')), lingue TEXT, controllato_il TEXT, provato_il TEXT, esito TEXT, noti TEXT,
  CHECK ((autore_id IS NULL) <> (collana_id IS NULL))
);
-- `data` is as precise as the catalogue was: a year, a month or a day. `opera` is the key of `libri.opera`.
CREATE TABLE novita (
  id INTEGER PRIMARY KEY,
  osservato_id INTEGER NOT NULL REFERENCES osservati(id) ON DELETE CASCADE,
  opera TEXT NOT NULL, titolo TEXT NOT NULL, autori TEXT NOT NULL DEFAULT '', data TEXT, isbn TEXT, numero TEXT, lingua TEXT,
  fonte TEXT NOT NULL, indirizzo TEXT,
  stato TEXT NOT NULL DEFAULT 'nuova' CHECK (stato IN ('nuova','vista','ignorata','desiderata')),
  libro_id INTEGER REFERENCES libri(id) ON DELETE SET NULL, trovata_il TEXT NOT NULL DEFAULT (datetime('now')),
  UNIQUE (osservato_id, opera)
);
