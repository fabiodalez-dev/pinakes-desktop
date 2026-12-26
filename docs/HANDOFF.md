# Handoff

For whoever takes this project over, person or agent, without having seen how it was made. Written on 25 December 2026, at version 0.4.0. Read this first, then [README.md](../README.md), then the part of [PLAN.md](PLAN.md) about what you are changing.

## In one minute

- **What it is.** Pinakes Desktop, a personal library for the computer at home: books, records, films, shelves, labels, loans, wishes, reading. It is the home edition of [Pinakes](https://github.com/fabiodalez-dev/Pinakes), a library system for the web in PHP, rewritten in Rust.
- **Where it is.** Repository `fabiodalez-dev/pinakes-desktop` (public since 25 December 2026). It is complete on its own: it shares no files with the web project and needs none of them to build, test or release.
- **Where the web project is.** Repository `fabiodalez-dev/Pinakes` (public). It has its own rules, in its `CLAUDE.md` and `updater.md`: do not carry the habits of one over to the other, releases above all.
- **State.** Working and released for macOS (Apple silicon and Intel), Windows and Linux. See "Where things stand" for what is not finished.

## What was asked

The owner asked for a version of Pinakes to install at home, on Mac, Windows and Linux, in Rust, in a repository of its own. In their words, turned into requirements:

1. Adapted to one person and their own collection, not to a public library.
2. Keep the lookup of books in the public catalogues, and Google Books through its API.
3. Keep shelves and everything about organising, and the labels.
4. Remove everything that is called from outside: public site, logins, protocol servers, APIs, mobile app.
5. An export that can be loaded into Pinakes on the web.
6. Import an Excel file and let the catalogues complete the books.
7. Records and other items too, better than on the web, with Discogs and other sources.
8. The user can set their own Discogs token.
9. All the tests of Pinakes that fit the idea must pass.
10. Defects found in the web version on the way are reported and corrected there, with pull requests.

## What was done

- **The rules came first.** `tools/golden.php` ran the original PHP functions and recorded their answers in `core/tests/golden.json`; the Rust port of ISBN, names, search, formats, prices, Dewey and text is compared with them.
- **The tests were classified one by one.** Of the 922 test files of Pinakes 0.9.9, 75 apply whole, 138 in part and 709 do not (logins, circulation of a public library, plugins, protocol servers, MySQL migrations…). They could not run as they are, because they are PHP on MySQL, so the behaviour they describe was written again in Rust and Playwright. [TEST-MATRIX.md](TEST-MATRIX.md) says for each file where it is checked now or why it is not.
- **Then the application**, and after it records and films, the spreadsheet import, labels, five languages, installers.
- **Versions.** 0.1.0 the first; 0.1.1 the search suggestions that stopped when a field was entered again; 0.1.2 "too many searches" told apart from "no connection"; 0.1.3 the Discogs token checked when saved, and a busy Wikidata asked again; 0.1.4 the overview with kinds and filters, the import services laid out one by one in the settings, and a cover for the new books that the catalogues know without a picture; 0.1.5 the place of an item chosen, added and corrected from its own page, which said nothing when there was none; 0.1.6 the genre a shelf is kept for searched by writing; 0.1.7 the genre of an item searched the same way, and the server of one's own brought level with the "API Book Scraper" plugin; 0.1.8 the copies the program makes by itself, the full backup streamed and read back, the way out of a damaged library, and the catalogue on a page of its own; 0.2.0 the page to look at an item, the reading diary with notes, quotations and photographs, fuller loans, the page of what is to be sorted out, adding many at a time, Goodreads and StoryGraph, the goal for the year.

## How it is made

| part | what it holds |
|---|---|
| `core/` | all of the logic: SQLite, catalogues, imports, exports, labels. No interface, no window |
| `app/` | the Tauri 2 window: a few commands (`api`, `upload`, `save`, `backup`, `restore`, `choose_folder`, `open_folder`, `open_link`) and the `cover:` address for the pictures |
| `ui/` | the interface: plain JavaScript modules, no framework and no build step |
| `devserver/` | serves `ui/` and `core/` over HTTP to the browser tests. Never shipped |
| `e2e/` | the browser tests |
| `tools/` | golden answers, sample library, screenshots, check of the export |

A request goes from `ui/js/lib.js` to the `api` command, to `core/src/routes.rs`, which answers like a small REST API though no port is opened unless the owner turns on the home network (`home.rs`). The test server sends the same requests over HTTP, so the tests go through the same code as the application, except for `app/src/main.rs`, whose commands have tests of their own on Tauri's mock window. The ones that open a system dialog (`save`, `backup`, `restore`, `choose_folder`) are not covered by any.

In `core/src`: `routes.rs` the addresses; `catalog.rs` books, authors, genres, shelves, loans; `scrape.rs` the catalogues of books and the rules on which addresses may be called; `items.rs` records and films; `services.rs` the register of the services (hosts, pauses, keys, switches), the numbers an item has on other sites and the votes; `tmdb.rs` films and series; `discogs.rs` prices and the import of an account; `exchange.rs` import, export, backup and restore; `copies.rs` the copies the program makes by itself, which ones it keeps, and the rescue of a damaged library; `diary.rs` readings, notes and photographs; `tidy.rs` duplicates and names to merge; `labels.rs` the PDF; `schema.sql` the tables, with Italian names as in Pinakes; `db.rs` opening and version of the file.

In `ui/js`: `app.js` the pages and the menu, `catalogue.js` the whole collection and `view.js` one item, both without the menu and only to look at, `books.js` the collection and the page that manages a book, `places.js` the shelves and moving things by code, `people.js` who borrows and the desk, `diary.js` readings, notes and photographs on it, `tidy.js` what is to be sorted out and adding many at a time, `services.js` votes, links, Discogs and the switches, `rest.js` the other pages, `lib.js` the shared pieces.

## Working on it

```bash
cargo test --workspace
```

```bash
cargo build -p pinakes-devserver && npm ci && npx playwright install chromium webkit && npm test
```

To look at it in a browser with a library full of books (this one does use the network):

```bash
target/debug/pinakes-devserver 8460 /tmp/sample-library ui
```

```bash
python3 tools/sample-library.py
```

```bash
node tools/screenshots.js /tmp
```

`cargo tauri build` makes the installer of the system it runs on. Two variables help: `PINAKES_DATA_DIR` opens the application on another folder, so the real library is not touched, and `PINAKES_FIXTURES=core/tests/fixtures` answers from the recorded catalogues.

`tools/web-import.php` imports the archive "for Pinakes web" with the real controllers of a Pinakes checkout, twice, and writes what arrived. Run it when `exchange.rs` or the importers of the web change.

### How changes are made here

- For a defect: first a test that fails because of it, then the correction.
- A new text of the interface is written in Italian in the code and translated in every file of `ui/i18n`. `e2e/i18n.test.mjs` fails when one is missing, `tools/translations.mjs` says which: see `docs/TRANSLATING.md`.
- The look is that of Pinakes. New pages use the classes already in `ui/app.css`.
- A new catalogue answer goes in `core/tests/fixtures`, so the tests never need the network.
- Commits, release notes and documents are in English, in the first person singular, and signed by the owner only.
- What was learnt here about imports, exports and search should be checked in the web version too, and the other way round.

## Releasing

Here a tag is the right way (on the web project it is forbidden):

1. Write the version in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, and rewrite the first paragraph of `docs/RELEASE-NOTES.md`.
2. Commit, push, wait for CI.
3. `git tag -a v0.2.0 -m "Pinakes Desktop 0.2.0"` and `git push origin v0.2.0`. `release.yml` checks that the tag is the version, tests, builds the four targets and publishes with the checksums.
4. `gh workflow run smoke.yml -f tag=v0.2.0`. It installs the published packages and opens them on Windows (exe and msi), macOS Intel, Ubuntu, Debian and Fedora, on macOS Apple silicon too, and leaves screenshots.

The macOS runners for Apple silicon sometimes never start and the job ends as `cancelled`: `gh run rerun <id> --failed` is enough.

## Decisions, and why

- **No account, no telemetry, and no open port unless asked for.** The application goes out only to ask the catalogues. Since 0.4.0 the owner can open it to the phones at home, which they asked for: see below.
- **A change that cannot be undone makes a copy first** (`copies::make`), and stops if the copy fails. The copy of the day is made before the first change of any kind, and a failure there is only logged. Copies hold no pictures: a cover file is deleted only when no copy names it.
- **Personal keys never leave the computer in a backup, and are never taken from one.** The same holds for the address of the user's own catalogue: a backup made by someone else could otherwise send the key somewhere else.
- **A restored file must have exactly the schema of this program.** It could carry triggers or views. So a change of schema has to bring an old library to the same schema as a new one, letter by letter, and raise `VERSION` in `db.rs`, now 6: version 6 made the places a tree and the borrowers people, version 5 added copies, collections, series and archives; version 4 added the numbers on other sites and the votes, version 2 added the order of names and titles, version 3 the readings, notes, photographs and the fields of loans and copies. A copy of the library is set aside before it is updated, and `core/tests/update.rs` does it on libraries written by the earlier versions.
- **Import never erases.** An empty cell changes nothing, and the catalogues fill in only what is missing. The web version differs on purpose.
- **The export for the web is two files, to be imported in order.** No single format of Pinakes web carries everything. Covers do not travel: the web looks them up again by ISBN.
- **The requests to the catalogues carry the public address of Pinakes** (`https://github.com/fabiodalez-dev/Pinakes`), with the owner's consent. Without a contact address Wikidata allows about ten requests a minute.
- **The installers are not signed**, because a certificate is paid. The README says how to open them.

The other differences from the web are in [TEST-MATRIX.md](TEST-MATRIX.md), under "What Pinakes Desktop does differently, on purpose".

## Two choices of 0.1.4

- **Covers.** Open Library, Google Books (with a key) and Goodreads come first. If none has one, `shop_cover` in `scrape.rs` asks Amazon for the picture of the ISBN-10; its "no picture" is a 43-byte GIF, which `cover` refuses. Google's pictures without a key were left out: too many are placeholders. A book with a 979 ISBN has no ISBN-10, so it cannot use this source.
- **Two areas.** *Consulta* (`/catalogo`, `/scheda/<id>`, `body.pieno`) only shows; *Gestisci* is every other page, with the menu. The switch and the search of the first area live in `#area`, outside the pages, so they keep the focus and their place (`area` and `follow` in `app.js`). The owner asked for the areas to stay apart: no page without the menu inside the area to manage, and no field or link to edit in the other. The application opens on *Consulta* when there is something in the library, unless one was managing it (setting `area`).
- **Motion** is all in `ui/js/motion.js`: the colour of a cover (read through a canvas, which is why the `cover:` scheme answers with a CORS header), the cover that travels to its page (View Transitions, skipped where missing), the covers that find their new place after a filter. All of it stops with `prefers-reduced-motion`.
- **Catalogue.** `ui/js/catalogue.js`, the front page. Short filters come with `/overview`; authors, publishers, series and genres are asked to `/overview/<filter>` when their box is opened, sixty at a time, narrowed by what is typed. Going back from an item finds the same covers at the same height. `disponibili=1` on `/books` and `/api/v1/books` counts titles with at least one copy left at home. A title with several copies can match both `disponibili` and `prestati`.
- **Looking and managing.** Covers lead to `#/scheda/<id>` (`view.js`) in the first area and to `#/libro/<id>` in the second. `neighbours` in `catalogue.js` gives the item before and after, in the order the catalogue was last seen in.
- **Overview.** `catalog::overview` counts every choice under the other filters, never under its own, so a choice can be changed without removing it first. The selection lives in the address (`#/?media=disco&stato=letto`), and the collection opens on the same one.

## The other services (0.3.0)

- **The keys are the user's.** None is in the program. TMDB takes the long token in a header, the short key only in the address; OMDb only in the address. A key whose name begins with `?` is added in `scrape.rs` as the request leaves, on the first host only, and is taken out of any error.
- **A service switched off** (`servizi_spenti`) is behind `services::Chosen`, which answers for it as if it knew nothing. Lookups use `web(app)` in `routes.rs`. The personal server has no fixed host, so `keys(app)` withholds its address when `custom` is off. A disabled service returns `spento` from its settings test without making an external request.
- **Settings** live in `ui/js/settings.js`. Appearance changes are saved in order as they happen. The main Save button retries a failed appearance change and sends only the other fields that changed. The service switches in `ui/js/services.js` must match `/services`.
- **Votes** stay in the library with the day they were read; they are read again with the rest after a week, or with their button. Without a number on IMDb the film is looked for by title, and taken only if the director or the year agree; one marked *to be checked again* waits for its owner.
- **Prices of Discogs are never kept**, only shown when asked: their terms limit what may be stored, and I could not read them in full. Only the owner's own choice, *Set as the value*, writes one.
- **The import of Discogs** is one request per page of a hundred; the page carries `visti`, how many times each record was met, so two copies on two pages are two copies.
- **The answers of TMDB, OMDb and Discogs in the tests are made up** from their documentation, since they answer only to a key. They were never tried with a real one.
- The owner asked to remove no source for now. To be weighed one day: Deezer's terms on copies, Goodreads read from its pages, the pictures of Amazon.

## Authors, publishers, genres and the fields of the form (0.4.1)

- `ui/js/names.js`: the lists of authors and publishers in both areas (`/archivio/autori`, `/catalogo/autori`) and `heading()`, the box above a collection narrowed to one of them (`/libri?autore=ID`, `/catalogo?autore=ID`; `/autore/ID` only leads there). The library file is version 6 since the contacts of publishers. `ui/js/genres.js` does the same for genres. `ui/js/pick.js` is the drop-down with a search that filters the collection and the wishes.
- The tree Pinakes installs has 181 genres and is only about literature. `core/data/genres_more.json` holds five more groups (non-fiction, comics, children, music, films), added only when asked, never to a library on its own. `DELETE /genres/ID` refuses a genre with others below; `?tutto=1` takes the whole branch, and the books stay without a genre.
- `ui/js/classify.js`: the part of the form with genre by levels, Dewey by levels, series and keywords, and the details of a catalogue. These details live in the JSON column `extra`, only the keys in `catalog::DETAILS`; addresses must be http or https. In the full CSV the label's own barcode is called `barcode_etichetta`, because `barcode` means EAN in what other programs export.
- Who only looks can read authors, publishers and genres; a publisher's note is not sent.

## Copies, collections, archives, camera, home network (0.4.0)

- **Copies** (`exemplars.rs`). An item with one copy has no row of its own for it: its place and state are those of the item, as before. The rows begin with the second. The spreadsheet of everything has the other copies in a column to be read; an import does not read it back.
- **Collections and series** (`collections.rs`, `ui/js/groups.js`). Lists made by hand keep their own order. Series follow the web version: one can stand inside another, and an item can be in more than one.
- **Archives** (`archives.rs`, `archive_xml.rs`, `ui/js/archives.js`). The model is that of the archives plugin of the web, and so are the formats. Thirteen defects of the plugin were found while porting it: issues 575 to 587 there, corrected in pull request 588.
- **Periodicals** (`emeroteca.rs`, `emeroteca_io.rs`, `ui/js/emeroteca.js`). The model is that of the emeroteca plugin of the web: masthead, year, issue, and articles that may belong to an issue, to a masthead or to a paper that is not here.
  - **Missing** has one meaning everywhere (`mancante`, `smarrito`, `reclamato`, or `atteso` with its date gone by): the badge, the filter, the list and the summary must go on giving the same number. An issue still to come is not missing.
  - Being damaged is a condition, not a state: a damaged issue is owned. A lent one is owned too.
  - An article in an issue takes year, volume and number from it; when the issue or the masthead goes, those words are written into the article.
  - The pictures and PDFs are in `copertine` with the other covers (`et`, `ef`, `ep`, `ea` before the id). A deleted one goes with the sweep, when no copy names it any more.
- **Camera** (`scan.rs`, `ui/js/camera.js`). The picture is read by the core, not by the page, because the web view of macOS has no reader of its own. A page opened over plain http has no live camera: a phone at home takes a photograph instead.
- **Home network** (`home.rs`, `ui/js/home.js`). Off by default. `App::handle` trusts whoever calls it, so everything that comes from the network goes through `home.rs` first:
  - who only looks reaches a short list of GET addresses, and `hush` takes the private fields out of the answers. **A new address is closed to them until it is added there; a new private field must be added to `hush`.**
  - who manages reaches the items, never settings, keys, copies, import, export or the network itself.
  - only addresses of the house are answered, and only when the request names one in `Host`: a page elsewhere cannot reach the library through the browser of somebody at home.
  - nothing is encrypted: a home computer has no certificate a phone would trust. The settings say so.
  - devices, password (PBKDF2 with SHA-512) and port are in `exchange::KEYS`: they never enter a backup and are never taken from one.

## Types, fields, tags, attachments (library file 6)

- **Types are a table** (`tipi`, `core/src/types.rs`). The eight of the program are put back at each opening and cannot be changed; the ones made at home have a code that starts with `mio_`, so a type added by the program later never meets one of them. A type says its icon, the shape of its cover and which of the fourteen special fields it shows (`SHOWS`): the form shows the ones of the type; what was written in the others stays in the item, and comes back with the type. The interface keeps them in `TYPES` (`lib.js`), read once at the start and after each change; the name to show comes from `kindName`, never from `MEDIA`.
- **Outside, types travel by name.** The spreadsheet says "Francobollo", not `mio_…`; one that does not exist here is told in the preview and not created. Pinakes on the web knows five types and fewer roles: comics leave as books, games and own types as "altro", writers as co-authors, pencillers, inkers and letterers as illustrators.
- **Own fields** (`campi`, `campi_valori`, `fields.rs`) are `campo_<id>` in forms, filters and `sort`. In the CSV they are columns with their name, escaped like the cells: a field may be called `=1+1`. The type of a field stays once something is written in it; a choice taken off the list stays on the items that have it.
- **Tags** (`tag`, `libri_tag`, `tags.rs`) are neither keywords (`parole_chiave`, which come from catalogues and are searched) nor the printed labels, nor `copie.etichetta`.
- **Attachments** (`allegati`, `attachments.rs`) share the storing and the naming with the files of the archives (`archives::keep`, `said`, `safe_title`). They can be anything, so on the disk they are `d<item>-<time>.dat`, and only the kinds in `OPENS` are handed to the system to open; the others are only saved.
- **On the home network** tags, own fields and attachments are private: `hush` takes them out, and only `/types` is open.
- **Games come from Wikidata**, like films, without a key. **Comics come from Comic Vine** with the key of the user, sent as a parameter that `scrape.rs` adds at the last moment, so that no address, log or recorded file holds it. Its answers in the tests are made up from its documentation: nobody has tried it with a real key yet.

## Places, people, codes (0.5.0)

- **Places** (`places.rs`, `ui/js/places.js`). `posizioni` is a tree: `parent_id`, `tipo` (casa, stanza, scaffale, mensola, scatola) and `nome` are what is written; `percorso`, `stanza`, `scaffale` and `mensola` are worked out from them by `mend`, which runs after every change, so that lists, spreadsheets and the export for the web read the three columns as before. The filter `posizione` takes everything inside a place, `posto` only what stands right there. At most twelve levels. An old place keeps its number; its room and bookcase become places of their own.
- **People** (`people.rs`, `ui/js/people.js`). `persone.chiave` is the name without capitals and accents, and is what makes two names the same person. A loan keeps the name and the contact as written that day, and points to the person with `persona_id`; the name shown is the person's. Contacts, notes, faces and cards never reach who only looks: `home.rs` closes the addresses, `hush` the fields.
- **Codes** (`desk.rs`). `LIB-`, `POS-` and `TES-` are the item, the place and the person. A square code holds `http://address:port/#/c/CODE` while the home network is on, and only the code otherwise. Here only what follows `#/c/` counts, so a label printed with an old address is still read by this program; a phone needs the address to be still the right one.
- **Moving and lending by code** (`/scaffali/sposta`, `/banco`). Each code is done as it arrives, one after the other, and each answer carries what is needed to undo it.
- **History of loans** (`history.rs`). A period means the loans that began in it.

## Reading and looks (0.5.0)

- **Votes** are REAL, by halves, from ½ to 5 (`catalog::vote`, `HALVES` in `lib.js`). Pinakes web takes whole stars: its export rounds down (never below 1), and the page says so.
- **The point reached** is always `pagina_corrente`; `avanzamento_in` says whether it counts pages, percent or minutes. Changing the unit converts it.
- **Sessions** are the table `sedute`. The pace is the item's own from half an hour of sessions on, then the reader's, then 40 pages an hour, and the page says which. Sound and film take their minutes. All of it is in `core/src/reading.rs`, the filter `ore` too. The timer is one, in the setting `cronometro`, which goes in no copy. Sessions are in copies, not in the spreadsheet; guests on the network see neither them nor the pace.
- **Charts** (`ui/js/charts.js`) are SVG with a table of their numbers; the second series is striped, so that no colour is needed.
- **The theme** is decided by `ui/js/theme.js`, a plain script in the head, before the first drawing; it keeps the last choice in `localStorage`. Every colour is a variable of `ui/app.css`: what is written on `--ink` takes `--page`, a lighter box `--card`, a veil on the colour of a cover `--velo`. The colour of a cover has the lightness `--lume`. A new page must pass `e2e/access.spec.js` in both themes.
- **Sizes of text** are written `calc(14px*var(--t))`; `e2e/look.spec.js` fails on a bare one and has the command that puts them right.
- **Near results** (`core/src/near.rs`) come only with five exact results or fewer and never with quotes: one letter wrong in words up to 6 letters, two in longer ones, none in a number; a word of 3 letters or fewer is near only to another small one, and looks for nothing by itself.

## Codes, comparisons, authors, exports (0.5.0)

- `isbn::in_text` finds codes in any text; `POST codes` says which are wrong, repeated or owned, and the page of *To tidy up* hands the rest to its queue.
- `GET books/{id}/compare` puts present and found side by side; `ui/js/changes.js` has the dialog (`pickFields`), used for authors too. Filling the gaps (`enrich`) is another road and has not changed.
- `replace.rs` tries the change inside a transaction and rolls it back for the preview. Fields made at home that hold words can be chosen too, as `campo_ID`. Authors, publishers and series are not among its fields: they are renamed in *Authors and genres*.
- `authors.rs` asks Wikidata, Wikipedia and Commons. Text and portrait are kept with source and licence, and a portrait without a known licence is not offered. The button is in the box above a collection narrowed to that author (`heading` in `ui/js/names.js`). Portraits are files `r<id>-….jpg` in the folder of the covers.
- `services::links` makes the links to Goodreads, WorldCat, LibraryThing and Google Books from the numbers or the ISBN. Europeana (`europeana.rs`) needs a key and is asked last; its fixtures are made up from the documentation.
- `whole.rs` is the library as JSON, read from the schema: see `docs/json.md`. A new table is in it by itself, and `core/tests/whole.rs` fails until that test puts a row in it, or the table is named in `LEFT_OUT`. A new column that is worked out from others goes in `DERIVED`. A new column that names a file in the folder of the covers goes in `copies::PICTURES`, from which copies, restore and JSON all read. References that are not foreign keys, as in `archivio_relazioni`, need a line of their own in `join`.
- `markdown.rs` writes the notes: see `docs/markdown.md`. `print.rs` makes catalogue and inventory, laid on pages first and drawn after; the letters are those of the labels, which have no Chinese or Japanese.
- `words.rs` gives the library the translations of `ui/i18n` for what it writes itself. Use `.say("…")` with the sentence in full: the test on the languages looks for it.

## Series, loans, statistics (library file 7)

- **Series** (`collections.rs`, `ui/js/groups.js`). `gruppo`, `ciclo` and `ordine_ciclo` only bring series side by side; the tree stays `parent_id`. `progress` counts numbers from 1 to the greater of `volumi` and the last one owned; a wish does not fill a gap, but is no longer proposed. Numbers are written all together by `PUT /series/ID/numbers`, or none.
- **Loans** (`loans.rs`, `ui/js/loans.js`). `rinnovi` holds one row for each time the due date moved later, whichever page moved it. `prenotazioni` is a queue for each item, and lending to somebody in it closes their booking. `presi` is what belongs to others: it touches no other table but the people, and is never counted in the collection.
- **Statistics** (`figures.rs`, `ui/js/figures.js`). Every row carries `q`, the filter of `/books` or `/loans` that finds what it counted; the page only turns it into a link, and `e2e/figures.spec.js` clicks all of them. A new figure needs its filter first. An item comes in on its purchase date, or else on the day its record was made.
- A looker on the home network sees the series with their gaps; loans, bookings, borrowed things and figures stay closed, and so do the filters on prices.

## Digital books (library file 7)

- **Files** (`digital.rs`, `ui/js/digital.js`, folder `digitali/`). A row of `digitali` for each file of an item. `collegato` is 0 for a file copied here, 1 for one that stays where it is, 2 for one that was linked on another computer and has to be found again; `originale` names the copy kept before a file was changed, or where a linked one still is. A file with DRM is recognised, said and never opened. The full copy holds the copied files unless `copia_digitali` is `no`; the weekly one never does; linked files are in none, and a restore tells how many are missing.
- **Reading a file** (`markup.rs`, `ebook.rs`). Every archive goes through `Pack`, which counts entries, bytes and paths. `markup` never fails and never follows anything. CBR is not read: there is no free reader of RAR.
- **The reader** (`reader.rs`, `ui/js/reader.js`). The page of a book goes in a frame with `sandbox="allow-same-origin"` and no scripts; what reaches it is only what `KEEP` lists, and the style only what a list of names lets through. PDF pages are drawn by `hayro`. Highlights and position are in `segni`; what is written in a book is also a note of the diary, marked with `da_file`, that a looker on the network does not see. Each person has their own place (`digitali_lettori`) and marks (`segni.lettore_id`); the columns in `digitali` are of who keeps the library.
- **Audiobooks** (`audio.rs`, `ui/js/player.js`): sound goes by ranges, in the window through the scheme `libro`.
- **From elsewhere**: `calibre.rs` reads the library of Calibre without writing in it; `followed.rs` looks at folders and never writes in them. The paths of this computer leave neither with a copy nor with an export.
- **Changing a file** (`edit.rs`, `ui/js/edit.js`): only when asked, and with the first original kept beside. **Conversion** (`program.rs`) needs Calibre installed: its `ebook-convert` gets a copy, never a path chosen from outside.
- **Readers** (`ereaders.rs`, `mail.rs`): by cable, or by mail with the server of the owner. **OPDS and Kobo** (`doors.rs`, `opds.rs`, `kobo.rs`): each device has its own access, revocable, told once; `lettori_accessi` keeps only fingerprints. An access can be of a person: then `doors::answer` runs with their eyes (`readers::As`), so what is kept from them is in no list, file or cover, and what a Kobo reports is their reading. Without a person it sees every item. They pass before the check on who is asking, in `home.rs`, and see only what `opds::HAS` and `kobo::wanted` give: **a new rule on who may see what must be added there too.**
- **Whatever is written on a reader goes through `crate::anew`**, which never follows a link.
- **News** (`news.rs`, `ui/js/news.js`, folder `notizie/`). Issues are EPUB with a negative number for the reader, in no copy and in no export; the sources are in both. Every letter is counted before it is copied (`Broom`), and what is thrown away counts too.

## People of the house, sharing, extensions (library file 7)

- **People of the house** (`readers.rs`). Each has a level: looks, lends, manages. What one person must not see is filtered by temporary views with the names of the tables, set by `see()` for the thread of the request: whoever reads needs nothing, whoever writes must name `main.<table>`. A new table with `libro_id` is filtered by itself; one that joins names to other things wants a line in `papers`. Settings of one person go through `readers::mine(c, key)`. At the computer nobody is limited.
- **The network** (`home.rs`). `answer()` is the only door and the roles are decided there. An address that makes the computer call another machine (friends, Jellyfin, Mastodon, extensions) is closed to phones. `outside.rs` is the way to addresses chosen by the owner, which may be at home: with limits, and no redirect to another host.
- **API** (`api.rs`). Off until turned on; the keys are kept as hashes, shown once, and act as somebody who is far away.
- **Mastodon** (`mastodon.rs`): the text opens by itself when a book is started or finished, if asked in the settings, but nothing is published without the button. A choice, not a gap: what is public cannot be taken back.
- **Public page** (`site.rs`) and **the list on the phone** (`pocket.rs`) are files: a page in clear on the home network cannot run a service worker, so the list is of the day it was saved, on iPhone and iPad it can only be read, and what is added there comes back with a link or by pasting it. The public page never touches a folder it did not make, and follows no links in it.
- **Extensions** (`extensions.rs`, [EXTENSIONS.md](EXTENSIONS.md)) are descriptions, never programs. Everything is in the setting `estensioni`, which stays on this computer. A translation can come from one of them: escape `w.say()` as if it were written by a stranger, and use `w.file()` in the name of a file. The address of a cover carries `#solo=host,host`, and `scrape::walk` holds every redirect to it.
- **Photograph of a shelf** (`spines.rs`). The words are read by Vision, on macOS only; elsewhere `eyes::ready()` says no and the page asks for the titles. Windows has an OCR of its own that I have not been able to try, so it is not there. The picture of the tests is drawn, not taken.

## Traps already met

- `autofocus` on what a page inserts is followed late by WebKit, after somebody may have begun to write elsewhere. The field to begin from is marked `data-primo`, and `render` in `app.js` goes there only if nobody has chosen one.
- A Mac with its screen locked stops the animations of the window: a photograph of it taken then shows pages half drawn.
- An Enter pressed twice reached the button *Add* when the catalogues answered at once, and added the book. The button ignores the keyboard for its first half second.
- A lookup waits at most three seconds more once a catalogue has given a complete record (`Hurried` in `scrape.rs`).
- Wikidata, when busy, answers 200 with an error inside (`cirrussearch-too-busy-error`). It is not "no results".
- K10plus often does not answer in time. The lookup goes on without it, and the check in `smoke.yml` only warns.
- The test server gives each connection a thread. With a pool, a connection opened by the browser and left idle kept a real request waiting, and tests failed at random.
- `linuxdeploy` leaves AppImages of its own in the folder of the packages: `release.yml` skips them.

## A server of one's own

`scrape::custom` speaks the contract of the plugin `storage/plugins/api-book-scraper` of Pinakes on the web, which has the full description. It is a GET to the address in the settings, with the code in place of `{isbn}` (or added as `?isbn=`) and the key, if any, in the header `X-API-Key`. The answer is `{"success": true, "data": {…}}`, or the fields alone; 404 or `"success": false` mean "not known".

- Fields read: `title`, `subtitle`, `authors`, `translator`, `illustrator`, `curator`, `publisher`, `publish_date`, `pages`, `language`, `description`, `cover_url` (also as a path of the server), `series`, `series_number`, `format`, `tipo_media`, `price`, `dimensions`, `subjects`, `genres` (both into the keywords), `edition`, and their Italian names.
- It is asked first, for ISBNs and for the barcodes of records; what it leaves out, the title included, comes from the catalogues. Its cover wins if it can be downloaded.
- Address and covers must be public https without a port: `scrape::allowed` refuses the rest, so that a page cannot make the program call the home network.

## Where things stand

Not finished or not verified:

- **0.1.8** is published, and `smoke.yml` opened all its packages, Apple silicon included. 0.2.0 is published. 0.3.0 has no release: its checks found a defect (the cursor taken away from who was already writing), corrected in 0.4.0, which holds all of it. For 0.4.0 see the releases page and the last run of `smoke.yml`. The tags v0.1.4, v0.1.5 and v0.1.6 have no release: their builds were stopped because the next version followed with all of it.
- **Discogs, TMDB and OMDb with a real key** were never tried: only the owner can enter theirs. A wrong one is refused correctly.
- **Digital books outside the tests**: no real Kobo, Kindle or OPDS application was ever connected, no mail left through a real provider, and the real `ebook-convert` was never run. Sound through the scheme `libro` was not heard on Linux.
- **The dialogs of the system** (choosing a file or a folder, saving a backup) were never pressed in the real window, nor were two restores at the same instant.
- **The camera and the home network in the installed application**: the system asks for its permission the first time, and only the owner can give it. The reading of codes and the network itself are tested, the first with a made-up camera, the second with a browser as narrow as a phone. No real phone was used.
- **StoryGraph**: its columns are written from what is published about them, and were never tried on a file somebody really exported.
- **Updates**: the program says when there is a newer version. It does not install it: that needs a signed updater, which can be made now that the repository is public.
- **One security alert stays open**: `glib` 0.18 comes with the window of Tauri on Linux, which has no newer one yet. The part at fault (`VariantStrIter`) is not used here.
- **The catalogues** are asked for real once a week by `sources.yml`. On 25 December 2026 K10plus was not answering.

In the web project, born from this work:

- [571](https://github.com/fabiodalez-dev/Pinakes/pull/571), merged: the defects of import, export, ISBN lookup, Dewey and genre pages found while porting them.
- [572](https://github.com/fabiodalez-dev/Pinakes/pull/572), merged: the author filter of the catalogue finds every author (issue 569), and the requests to SBN carry the right address.
- [570](https://github.com/fabiodalez-dev/Pinakes/pull/570), merged: an update of a frontend library that also closes a security alert.
- [574](https://github.com/fabiodalez-dev/Pinakes/pull/574), merged on 2026-12-25: covers, authors and series number in the plugin API Book Scraper. It is on main, not yet in a published release.
- [588](https://github.com/fabiodalez-dev/Pinakes/pull/588), open: the thirteen defects of the archives (issues 575 to 587).
- No release of the web version was started for these: that is the owner's decision.

## What it looks like

The library in these pictures is made up by `tools/sample-library.py`, with loans added by hand.

### Overview

![Overview](screenshots/01-panoramica.webp)

### Collection

![Collection](screenshots/02-collezione.webp)

### A book

![A book](screenshots/03-libro.webp)

### A record

![A record](screenshots/04-disco.webp)

### A film

![A film](screenshots/05-film.webp)

### Looking for a record

![Looking for a record](screenshots/06-cerca-un-disco.webp)

### Loans

![Loans](screenshots/07-prestiti.webp)

### A shelf

![A shelf](screenshots/08-mensola.webp)

### Import and export

![Import and export](screenshots/09-importa-esporta.webp)

### Settings: the import services

![Settings: the import services](screenshots/10-impostazioni-token.webp)
