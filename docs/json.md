# The library as JSON

*Import and export → Export → The whole library (JSON)* writes one UTF-8 file with everything the library knows. It is an open format: any program can read it, and any program can write one to be imported here.

```json
{
  "formato": "pinakes-desktop",
  "versione": 1,
  "schema": 6,
  "programma": "0.5.0",
  "quando": "2026-12-25",
  "tabelle": {
    "autori": [{ "id": 4, "nome": "Umberto Eco", "…": null }],
    "libri": [{ "id": 7, "titolo": "Il nome della rosa", "…": null }],
    "libri_autori": [{ "libro_id": 7, "autore_id": 4, "ruolo": "principale", "ordine": 0 }]
  },
  "numeri": { "libri": 9 },
  "immagini": { "7-1735142400.jpg": "base64…" }
}
```

- `formato` is always `pinakes-desktop`. `versione` is the version of this description, `schema` that of the tables. A file with a higher one than the program knows is refused.
- `tabelle` has one entry for each table of the library, and each row is an object with the names of the columns. The tables, their columns and what they accept are in [`core/src/schema.sql`](../core/src/schema.sql): the export reads them from the library itself, so a table added later is in the file by itself.
- `numeri` holds the highest number ever given to an item, so that one of an item thrown away is not used again. Optional.
- `immagini` holds covers, photographs, portraits and files of the archives by their name, in base64. It is there only when asked for, up to 300 MB in all: beyond that, use the backup.

Dates are `YYYY-MM-DD`, moments `YYYY-MM-DD HH:MM:SS` in UTC, yes and no are `1` and `0`.

## What is left out

The keys of the services, the settings that belong to one computer (folders, home network, services switched off), and the columns worked out from the others: `cerca`, `cerca_fold`, `libri.ordine_autore`, `libri.ordine_titolo`, `autori.chiave`. They are made again when the file is read.

## Reading it back

The file is first built into a library of its own, where every rule of the tables holds. If a row breaks one, nothing is imported and the answer names the table and the row. Tables and columns that are not known are ignored, and named. A picture that is neither in the file nor in this library is taken off its item, and counted.

- **Into an empty library** everything comes back as it was, with the same numbers. The settings chosen here stay where the file says nothing.
- **Into one that is not empty** only what is missing is added, after a copy of the library. A book is the same when a code is the same, or title and author; an author by name; a genre by name and place in the tree; the rest by what the table keeps unique, or by a row that is the same. What is already here is not changed, and nothing of the file is hung on it: its copies, notes and loans are not doubled. What is new gets new numbers. A label of a copy that is already used here stays with the one that has it. The bin and the settings of the file are left out.

The same file imported twice adds nothing the second time.

## Writing one by hand

Only what has no default is needed: a title for a book, a name for an author. `copie_totali` alone makes that many copies. This is a whole library:

```json
{ "formato": "pinakes-desktop", "tabelle": { "libri": [{ "titolo": "Baudolino", "copie_totali": 2 }] } }
```
