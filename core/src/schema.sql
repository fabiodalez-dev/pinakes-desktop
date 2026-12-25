CREATE TABLE editori (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (trim(nome) <> ''),
  sito_web TEXT, note TEXT
);
CREATE TABLE autori (
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL CHECK (trim(nome) <> ''), pseudonimo TEXT,
  data_nascita TEXT, data_morte TEXT, nazionalita TEXT, biografia TEXT, sito_web TEXT,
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
  id INTEGER PRIMARY KEY, nome TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (trim(nome) <> ''), descrizione TEXT
);
CREATE TABLE posizioni (
  id INTEGER PRIMARY KEY, stanza TEXT NOT NULL DEFAULT '', scaffale TEXT NOT NULL CHECK (trim(scaffale) <> ''),
  mensola TEXT NOT NULL DEFAULT '',
  genere_id INTEGER REFERENCES generi(id) ON DELETE SET NULL, ordine INTEGER NOT NULL DEFAULT 0, UNIQUE (stanza, scaffale, mensola)
);
CREATE TABLE libri (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  titolo TEXT NOT NULL CHECK (trim(titolo) <> ''), sottotitolo TEXT,
  isbn10 TEXT, isbn13 TEXT, ean TEXT, issn TEXT,
  anno_pubblicazione INTEGER, lingua TEXT, original_languages TEXT, edizione TEXT, luogo_pubblicazione TEXT,
  numero_pagine INTEGER CHECK (numero_pagine IS NULL OR numero_pagine >= 0),
  genere_id INTEGER REFERENCES generi(id) ON DELETE SET NULL,
  classificazione_dewey TEXT, formato TEXT,
  tipo_media TEXT NOT NULL DEFAULT 'libro' CHECK (tipo_media IN ('libro','disco','audiolibro','dvd','altro')),
  collana_id INTEGER REFERENCES collane(id) ON DELETE SET NULL, numero_serie TEXT,
  descrizione TEXT, parole_chiave TEXT, copertina TEXT,
  posizione_id INTEGER REFERENCES posizioni(id) ON DELETE SET NULL, posizione_progressiva INTEGER,
  copie_totali INTEGER NOT NULL DEFAULT 1 CHECK (copie_totali BETWEEN 0 AND 2000),
  is_desiderata INTEGER NOT NULL DEFAULT 0 CHECK (is_desiderata IN (0,1)),
  prezzo REAL CHECK (prezzo IS NULL OR prezzo >= 0), value REAL CHECK (value IS NULL OR value >= 0),
  data_acquisizione TEXT, from_where TEXT, tipo_acquisizione TEXT, condition_lt TEXT,
  peso REAL, dimensioni TEXT,
  stato_lettura TEXT NOT NULL DEFAULT 'da_leggere' CHECK (stato_lettura IN ('da_leggere','in_lettura','letto','abbandonato')),
  date_started TEXT, date_read TEXT, pagina_corrente INTEGER,
  rating INTEGER CHECK (rating IS NULL OR rating BETWEEN 1 AND 5),
  review TEXT, private_comment TEXT, preferito INTEGER NOT NULL DEFAULT 0,
  durata_minuti INTEGER, interpreti TEXT, sottotitoli TEXT, classificazione_eta TEXT, codice_regione TEXT,
  -- records and films: one track a line, "A1. So What (9:22)"
  tracce TEXT, numero_catalogo TEXT, paese TEXT,
  -- LibraryThing columns the interface does not edit, kept so an import and an export lose nothing
  extra TEXT NOT NULL DEFAULT '{}',
  -- the day the catalogues last had nothing for it, and whether what they gave was only a guess
  -- whose it is at home, whether it is signed and by whom, and whether it never leaves
  proprietario TEXT, firmata INTEGER NOT NULL DEFAULT 0 CHECK (firmata IN (0,1)), dedica TEXT, non_prestare INTEGER NOT NULL DEFAULT 0 CHECK (non_prestare IN (0,1)),
  cercato_il TEXT, da_ricontrollare INTEGER NOT NULL DEFAULT 0 CHECK (da_ricontrollare IN (0,1)),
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
CREATE INDEX libri_titolo ON libri(titolo COLLATE NOCASE);
CREATE TABLE libri_autori (
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  autore_id INTEGER NOT NULL REFERENCES autori(id) ON DELETE CASCADE,
  ruolo TEXT NOT NULL CHECK (ruolo IN ('principale','co-autore','traduttore','illustratore','curatore','colorista')),
  ordine INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (libro_id, autore_id, ruolo)
) WITHOUT ROWID;
CREATE INDEX libri_autori_autore ON libri_autori(autore_id);
CREATE TABLE libri_editori (
  libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  editore_id INTEGER NOT NULL REFERENCES editori(id) ON DELETE CASCADE,
  ordine INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (libro_id, editore_id)
) WITHOUT ROWID;
CREATE INDEX libri_editori_editore ON libri_editori(editore_id);
CREATE TABLE prestiti (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  persona TEXT NOT NULL CHECK (trim(persona) <> ''), contatto TEXT,
  data_prestito TEXT NOT NULL, data_scadenza TEXT CHECK (data_scadenza IS NULL OR data_scadenza >= data_prestito),
  data_restituzione TEXT CHECK (data_restituzione IS NULL OR data_restituzione >= data_prestito), note TEXT,
  -- how it was when it left and when it came back
  stato_uscita TEXT, stato_rientro TEXT, nota_rientro TEXT
);
CREATE INDEX prestiti_libro ON prestiti(libro_id);
-- Every time an item was read. The last one is also in the dates of the item itself.
CREATE TABLE letture (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  inizio TEXT, fine TEXT CHECK (fine IS NULL OR inizio IS NULL OR fine >= inizio),
  abbandonata INTEGER NOT NULL DEFAULT 0 CHECK (abbandonata IN (0,1)),
  voto INTEGER CHECK (voto IS NULL OR voto BETWEEN 1 AND 5), nota TEXT
);
CREATE INDEX letture_libro ON letture(libro_id);
CREATE INDEX letture_fine ON letture(fine);
CREATE TABLE appunti (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  quando TEXT NOT NULL, pagina TEXT, testo TEXT NOT NULL CHECK (trim(testo) <> ''), citazione INTEGER NOT NULL DEFAULT 0 CHECK (citazione IN (0,1))
);
CREATE INDEX appunti_libro ON appunti(libro_id);
-- Photographs of the copy at home; some belong to a loan, taken as it left or as it came back.
CREATE TABLE foto (
  id INTEGER PRIMARY KEY, libro_id INTEGER NOT NULL REFERENCES libri(id) ON DELETE CASCADE,
  prestito_id INTEGER REFERENCES prestiti(id) ON DELETE SET NULL, momento TEXT NOT NULL DEFAULT '' CHECK (momento IN ('','uscita','rientro')),
  file TEXT NOT NULL UNIQUE, didascalia TEXT, quando TEXT NOT NULL DEFAULT (date('now', 'localtime'))
);
CREATE INDEX foto_libro ON foto(libro_id);
CREATE INDEX foto_prestito ON foto(prestito_id);
CREATE TABLE impostazioni (chiave TEXT PRIMARY KEY, valore TEXT NOT NULL) WITHOUT ROWID;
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
