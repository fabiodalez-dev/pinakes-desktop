# Extensions

An extension is one JSON file, installed from Settings, Extensions. It is a description and never a program: the application reads it, refuses it whole if it finds a word it does not know, and does only the things listed below. Every part asks for a permission, all of them are off when the file is installed, and each can be given or taken away on its own. What is installed stays on that computer: it does not go into backups, exports or other people's libraries.

Three files to start from are in [`docs/extensions`](extensions): `bibtex.json` (a way out), `sepia.json` (a theme) and `catalogue.json` (a catalogue with a key, and a way in).

## The file

```json
{
  "formato": "pinakes-estensione",
  "versione": 1,
  "id": "my-extension",
  "nome": "My extension",
  "autore": "Who wrote it",
  "descrizione": "What it is for",
  "sito": "https://example.org",
  "rilascio": "1.2",
  "parti": []
}
```

`id` has small letters, digits and hyphens. Installing a file with the same `id` replaces the older one; permissions and keys are kept only for the parts that have not changed at all. A file is at most 1 MB and has at most 10 parts. When a file is refused, the message says where, for example `parti[0].campi.prezzo`.

## A catalogue: `"tipo": "catalogo"`

It is asked for the data of a book by its ISBN, after the catalogues of the program, and fills in only what they left empty.

- `nome`: the name shown with the results. It cannot be that of a catalogue of the program.
- `indirizzo`: a public `https` address with `{isbn}` in the path or in the query. The code is the only thing that is sent, and an answer that leads to another machine is not followed.
- `chiave` (optional): `intestazione` is the header that carries the key, `Authorization` or one that starts with `X-`; `prefisso` is a word before it, such as `"Bearer "`. The key itself is never in the file: whoever installs it writes it in the page.
- `radice` (optional): where the record is in the answer, as a JSON pointer such as `/result/0`.
- `campi`: which field is at which pointer. `*` stands for every element of a list: `/authors/*/name`. The fields are `titolo` (required), `sottotitolo`, `autori`, `curatori`, `traduttore`, `illustratore`, `editore`, `anno`, `numero_pagine`, `lingua`, `edizione`, `luogo`, `descrizione`, `formato`, `dimensioni`, `argomenti`, `copertina_url`.
- `copertine` (optional): up to three other machines the pictures come from. Downloading covers is a permission of its own. A picture that sends on to a machine not named here is not downloaded.

## A way in: `"tipo": "importazione"`

It reads a CSV, TSV, Excel or OpenDocument list written by another program. It is chosen in Import and export, and shows the same preview as every other list before anything is added.

- `colonne`: the name of each column in the file, and the field it fills. One of them must be `titolo`, `isbn13`, `isbn10` or `ean`. Columns that are not named are left out. The names of the fields are those in the first row of the full spreadsheet the program exports.
- `valori` (optional): for a field, what a value of the file becomes: `{"stato_lettura": {"Y": "letto"}}`.
- `fissi` (optional): a field that has the same value in every row.

## A way out: `"tipo": "esportazione"`

It writes a text file with the items chosen, and appears among the formats of Export.

- `estensione`: `bib`, `ris`, `txt`, `csv`, `tsv`, `json`, `xml`, `md`, `tex` or `yaml`.
- `righe`: the pieces written for each item, one after the other. `%titolo%` is replaced by the title, and a piece with a blank that has nothing to put in it is left out. `%%` is a percent sign. Line ends are written as `\n`.
- `inizio`, `tra`, `fine` (optional): what goes before the first item, between two, and after the last.
- `protezione` (optional): how the values are made safe in that kind of file: `xml`, `json`, `csv`, `bibtex` or `nessuna`. In `csv` and `tsv` it is always on, and cannot be turned off: a value that a spreadsheet would take for a calculation gets an apostrophe in front.
- In a `csv` every value stands in quotes that begin its cell (`"%titolo%"`), and in a `tsv` there are no quotes. No cell begins with `=`, `+`, `-` or `@`. A piece for each cell and one for each separator keep the columns in their place when a value is missing.
- `unione` (optional): what goes between two names; `"; "` when it is not said.

The blanks are `numero`, `titolo`, `sottotitolo`, `autori`, `primo_autore`, `traduttori`, `illustratori`, `curatori`, `editore`, `anno`, `isbn`, `isbn13`, `isbn10`, `ean`, `issn`, `lingua`, `genere`, `collana`, `numero_serie`, `luogo`, `edizione`, `pagine`, `formato`, `descrizione`, `parole_chiave`, `dewey`, `tipo`, `prezzo`, `valore`, `posizione`, `stato_lettura`, `voto`, `recensione`. Private notes and loans cannot be written.

## A theme: `"tipo": "tema"`

`chiaro` and `scuro` hold the colours of the light and of the dark page, as `#rrggbb`: `fondo` (page), `barra` (menu), `tenue`, `scheda` (cards), `bordo`, `campo` (edge of the fields), `titoli`, `forte`, `testo`, `minore`, `accento`. What is left out keeps the colour of the program. Every colour of text must reach a contrast of 4.5 to 1 on `fondo`, `barra`, `tenue` and `scheda`, and `campo` 3 to 1 on `fondo`: a theme that cannot be read is refused, and the message says which pair is wrong. One theme is active at a time, and an accent chosen in the settings comes before that of the theme.

## A language: `"tipo": "lingua"`

`codice` is the code of the language, two or three letters, not one the program already has; `nome` is the name of the language in that language; `frasi` holds the sentences, with the Italian ones as keys, as in `ui/i18n/en.json`. The words in braces must stay as they are, and `/`, `\`, `<` and `>` are accepted only where the Italian sentence has them. Sentences that are missing are shown in English, and the page turns by itself for the languages written from right to left. To have a language included in the program, see [TRANSLATING.md](TRANSLATING.md).
