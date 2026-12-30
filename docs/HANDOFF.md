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

1. Write the version in `Cargo.toml`, run `cargo update --workspace --offline` so that `Cargo.lock` follows without building anything, and rewrite the first paragraph of `docs/RELEASE-NOTES.md`.
2. Commit, push, wait for CI.
3. `git tag -a v0.2.0 -m "Pinakes Desktop 0.2.0"` and `git push origin v0.2.0`. `release.yml` checks that the tag is the version, tests, builds the four targets and publishes with the checksums.
4. `gh workflow run smoke.yml -f tag=v0.2.0`. It installs the published packages and opens them on Windows (exe and msi), macOS Intel, Ubuntu, Debian and Fedora, on macOS Apple silicon too, and leaves screenshots.

The macOS runners for Apple silicon sometimes never start and the job ends as `cancelled`: `gh run rerun <id> --failed` is enough.

Since the icon beside the clock, a Linux build needs `libayatana-appindicator3-dev` (it is in `ci.yml` and `release.yml`), and the `.deb` and `.rpm` ask for the library when they are installed. `smoke.yml` opens the window and nothing more: it does not turn the icon on, and no workflow tries the menu, the small window or the opening at login. Before a release that changes them, try by hand on each system: the icon and its menu, closing the window with «Lascia aperto» on and off, a second launch, the switch of the login on and off and what it leaves behind.

## Decisions, and why

- **No account, no telemetry, and no open port unless asked for.** The application goes out only to ask the catalogues. Since 0.4.0 the owner can open it to the phones at home, which they asked for: see below.
- **A change that cannot be undone makes a copy first** (`copies::make`), and stops if the copy fails. The copy of the day is made before the first change of any kind, and a failure there is only logged. Copies hold no pictures: a cover file is deleted only when no copy names it.
- **A copy is good only after it has been read back as a restore would read it** (`verify.rs`), and an encrypted copy is a plain [age](https://age-encryption.org/v1) file for a passphrase (`sealed.rs`), so that it opens without this program. The library file on the computer is not encrypted. `copies::health` says whether the copies are healthy; the outcomes are in the local setting `copie_verifica`. Everything is in [BACKUPS.md](BACKUPS.md).
- **Personal keys never leave the computer in a backup, and are never taken from one.** The same holds for the address of the user's own catalogue: a backup made by someone else could otherwise send the key somewhere else.
- **A restored file must have exactly the schema of this program.** It could carry triggers or views. So a change of schema has to bring an old library to the same schema as a new one, letter by letter, and raise `VERSION` in `db.rs`, now 10: version 10 added the two indexes the lists by title and by author are read in, `libri_ordine_titolo` and `libri_ordine_autore`, and changed no table; version 6 made the places a tree and the borrowers people, version 5 added copies, collections, series and archives; version 4 added the numbers on other sites and the votes, version 2 added the order of names and titles, version 3 the readings, notes, photographs and the fields of loans and copies. A copy of the library is set aside before it is updated, and `core/tests/update.rs` does it on libraries written by the earlier versions.
- **Import never erases.** An empty cell changes nothing, and the catalogues fill in only what is missing. The web version differs on purpose.
- **The export for the web is two files, to be imported in order.** No single format of Pinakes web carries everything. Covers do not travel: the web looks them up again by ISBN.
- **The requests to the catalogues carry the public address of Pinakes** (`https://github.com/fabiodalez-dev/Pinakes`), with the owner's consent. Without a contact address Wikidata allows about ten requests a minute.
- **The installers are not signed**, because a certificate is paid. The README says how to open them.

The other differences from the web are in [TEST-MATRIX.md](TEST-MATRIX.md), under "What Pinakes Desktop does differently, on purpose".

## Two choices of 0.1.4

- **Covers.** Open Library, Google Books (with a key) and Goodreads come first. If none has one, `shop_cover` in `scrape.rs` asks Amazon for the picture of the ISBN-10; its "no picture" is a 43-byte GIF, which `cover` refuses. Google's pictures without a key were left out: too many are placeholders. A book with a 979 ISBN has no ISBN-10, so it cannot use this source.
- **Two areas.** *Consulta* (`/catalogo`, `/scheda/<id>`, `body.pieno`) shows, and marks what is one's own: the state, the vote, the heart, the queue, a collection, a loan; *Gestisci* is every other page, with the menu. The switch and the search of the first area live in `#area`, outside the pages, so they keep the focus and their place (`area` and `follow` in `app.js`). The owner asked for the areas to stay apart: no page without the menu inside the area to manage, and no field or link that edits what an item is in the other. The application opens on *Consulta* when there is something in the library, unless one was managing it (setting `area`).
- **Motion** is all in `ui/js/motion.js`: the colour of a cover (read through a canvas, which is why the `cover:` scheme answers with a CORS header), the cover that travels to its page (View Transitions, skipped where missing), the covers that find their new place after a filter. All of it stops with `prefers-reduced-motion`.
- **Catalogue.** `ui/js/catalogue.js`, the front page. Short filters come with `/overview`; authors, publishers, series and genres are asked to `/overview/<filter>` when their box is opened, sixty at a time, narrowed by what is typed. Going back from an item finds the same covers at the same height. `disponibili=1` on `/books` and `/api/v1/books` counts titles with at least one copy left at home. A title with several copies can match both `disponibili` and `prestati`.
- **Looking and managing.** Covers lead to `#/scheda/<id>` (`view.js`) in the first area and to `#/libro/<id>` in the second. `neighbours` in `catalogue.js` gives the item before and after, in the order the catalogue was last seen in.
- **Overview.** `catalog::overview` counts every choice under the other filters, never under its own, so a choice can be changed without removing it first. The selection lives in the address (`#/?media=disco&stato=letto`), and the collection opens on the same one.

## The other services (0.3.0)

- **The keys are the user's.** None is in the program. TMDB takes the long token in a header, the short key only in the address; OMDb only in the address. A key whose name begins with `?` is added in `scrape.rs` as the request leaves, on the first host only, and is taken out of any error.
- **A service switched off** (`servizi_spenti`) is behind `services::Chosen`, which answers for it as if it knew nothing. Lookups use `web(app)` in `routes.rs`. The personal server has no fixed host, so `keys(app)` withholds its address when `custom` is off. A disabled service returns `spento` from its settings test without making an external request.
- **Settings** live in `ui/js/settings.js`, one entry of `SECTIONS` per section. A choice is saved as it changes (`c.instant`): one key per request, in order; a refused one goes back and says why beside it. Typed fields are saved by the button of their form (`c.written`) and are marked «Da salvare»; `books.unsaved` asks before leaving. There is no page-wide Save. The address keeps the open section (`#/impostazioni?s=id`). The service switches in `ui/js/services.js` must match `/services`.
- **The page of an item and its form** share `ui/js/sections.js`: the index that follows the page (`follow`, the one of Settings too), the sections that close (`fold`), the menu «Altro» (`menu`). On `#/libro/ID` every `<section class="blocco" id>` with an `h2` gets a title that opens and closes it and a name in the index; one with nothing in it (`bare` in `show`) is one line with what adds to it, one seldom looked at (`rare`) waits closed. What is opened and closed by hand is kept for the items of the same kind in `localStorage` (`pinakes-sezioni`), «Tieni tutto aperto» in `pinakes-tutto-aperto`: the tests keep everything open (`e2e/lib.js`), except the ones about what closes. Another module adds a section with `recordSection({ id, title, draw, … })`, described where it is defined, and not by writing into `show`. The form keeps what every item has in `#essenziali`; each other `fieldset` with an id is a group that opens and counts its filled fields, and a field the library refuses opens its group before the keyboard goes there.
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
- **Checking a shelf** (`places::check`, page `#/scaffali/ID/riscontro`). `POST /shelves/ID/check {codici}` compares what was read with what stands in the place and in everything inside it, and writes nothing: `giusti`, `mancanti`, `fuori_posto`, `sconosciuti`, `doppi` and `conti`. The codes read live in the session storage of the page (`pinakes-riscontro-ID`). What the page changes goes through addresses that already existed, each with its way back: `POST /moves` and `/moves/undo`, `PUT /exemplars/ID {stato}`, `PUT /scan/queue`. Only «Concludi» (`PUT /shelves/ID/check`) writes on the place, `riscontro_il` and `riscontro_esito`, and answers what was there before (`prima`) so that it can be put back with `{ripristina}`.
- **Room on a shelf.** `posizioni.larghezza_cm` is optional and only for what holds spines. `places::thick` estimates one copy from `dimensioni` (`places::spine`: the smallest of three measures), else from pages and binding, else from the table `SIZES` by kind; files take no room. `GET /shelves/ID/room` adds up the copies that stand there (periodicals are told apart, not counted) and says on what the sum stands; `GET /shelves/fit?libro=ID` (or `cm=`, or the fields of a record not saved yet) lists the places with room enough, the one kept for the genre first, then where the series or the author stand. Everything shown says «circa». The width is hidden from who only looks (`hush`).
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

- **Series** (`collections.rs`, `ui/js/groups.js`). `gruppo`, `ciclo` and `ordine_ciclo` only bring series side by side; the tree stays `parent_id`. `progress` uses the declared count, explicit positions and exclusions. In the absence of both a count and titles it estimates gaps only in plausible numbering. The estimate never proves completeness. A wish does not fill a gap. Numbers are written all together by `PUT /series/ID/numbers`, or none.
- **Library files 8 and 9.** Publisher logos and manual series corrections live in `editori.logo` and `collane.indice_volumi`. `collane.indice_online` stores a separate snapshot, null for a new series and an empty string after explicit unlinking. See `core/src/series_index.rs` and `ui/js/series-index.js`. A desktop visit can ask `POST /series/ID/index` for numbered works from Wikidata and Open Library. Only consistent matches may be saved automatically. The review dialog uses `PUT` with the original version. Local overrides win, inferred numbers remain transient, and an online list without a declared total stays partial. The setting `indici_automatici` and the provider switches control requests.
- **Descriptions.** `GET /books/ID/description` previews the available texts. `PUT` checks the previous description before changing that field alone. `python3 tools/seed-demo.py 8460` fills an empty local devserver library with a fixed set of examples. Use `PINAKES_FIXTURES=core/tests/fixtures` on the devserver for offline API tests. See `core/tests/series_index.rs` and `e2e/series.spec.js`.
- **Period review.** `GET /stats/review?dal=2024-02-01&al=2024-02-29` uses the current reader's views. `solo_totali=1` returns just the comparison counts. `ui/js/review.js` uses calendar periods or equal day counts for a custom interval. `ui/js/share.js` draws a local image of the visible page or a selected quotation. See `core/tests/review.rs` and `e2e/figures.spec.js`.
- **Catalogue navigation.** Consultation keeps its top navigation in all views. `ui/js/phrases.js` offers explicit search filters alongside literal matches. `/browse/quotes?conta=1` counts the current reader's quotations. The selection and open inspector belong to a catalogue query and reset on a reader change. The management list keeps its own layout preference.
- **Marking an item** (`ui/js/marks.js`: the page of an item and the panel of the shelf). Buttons only, never fields: whatever is on has `aria-pressed` and is magenta, as are the active filters. A state goes through `POST /books/ID/state`, not `PUT /books/ID`: beginning or ending a reading also writes dates, a row of the diary and leaves the queue, and the answer (`annulla`) is what `PUT /books/ID/state` needs to put all of it back. The way back is refused (409) when the state changed again or somebody wrote on the new reading. Who came in without a name has none of these buttons when they only look, and no queue. See `diary::choose`, `diary::take_back`, `core/tests/diary.rs` and `e2e/marks.spec.js`.
- **The menu «Lettura»** (`paint` and `lit` in `ui/js/shelf.js`) has filters and places, each under its title. A filter is on when the address has it, however it got there; touching it again takes away that one alone, touching one that is off starts anew, so that it gives as many items as the menu says. The button takes the name of the filter, of the saved search (same parameters in any order) or of the page. Below 600 pixels, and always on the shelf, the boxes of the filters are folded behind «Filtri», and stay as they were left from one choice to the next.
- **Missing descriptions and covers.** `ui/js/fill.js` runs a serial queue across page changes in the desktop window. `GET /books/missing-media` returns the active reader’s missing fields. `POST /books/ID/fill-media` rechecks the reader, source settings, book identity and blank fields after network access. The optional daily run excludes wishes and stores the last processed ID per reader in local storage. Manual runs can include wishes. See `core/src/routes/fill.rs`, `core/tests/fill.rs` and `e2e/fill.spec.js`.
- **Dynamic collections** (`collections.rs`, `ui/js/groups.js`). `raccolte.regole` is null for a list made by hand; otherwise it holds the query of `/books`, checked when saved (`collections::rules`). `catalog::filter` takes the connection and turns `raccolta=ID` of a dynamic collection into its rule, so lists, counts, exports, print and statistics need nothing of their own; `collections::members` gives the ids to who cannot filter (the full export, Kobo). Its rows are never in `raccolte_libri` until `POST /collections/ID/fix` writes them and forgets the rule. The rules are edited on the collection page itself (`dynamicBar`, state in the session storage). A rule may name a list made by hand, never another dynamic one; `rotte` says which filter names something deleted.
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

## After the review of December 2026 (0.7.0, library file 10)

[REVIEW-2026-12-28.md](REVIEW-2026-12-28.md) lists the defects, the remarks on the interface and the twenty proposals this work answers. All of it is in library file 10, which 0.7.0 is the first release to carry: a library of version 9 or lower is rebuilt from `schema.sql` by `db::update`, so `VERSION` was raised once and every table below came with it. A library written at version 10 by a build of the middle of this work lacks the later tables, and nothing adds them: such files exist only as test libraries, and are to be thrown away.

- **Words that count.** `plural(n, one, many, p)` in `ui/js/lib.js` chooses the form for the number, in Arabic among six. A sentence with a number in it goes through it, never through a string put together.
- **Long pages have an index.** The settings are a list, `SECTIONS` in `ui/js/settings.js`: `{ id, icon, title, draw(box, c), open? }`, where `c.instant`, `c.written` and `c.chip` save a field and say so beside it. A new group of settings is a new entry; `e2e/services.spec.js` keeps the closed page short on a telephone. The page of an item is made the same way with `recordSection` in `ui/js/sections.js`. What is done less often on an item is under *Altro* (`#altro`): a test opens it before pressing what is inside.
- **Undo is one mechanism.** `undoable(label, calls, after, more)` in `ui/js/lib.js` says what was done in a notice with *Annulla*, keeps it among the last twenty operations (*Ultime operazioni* in the palette), and takes it back with Cmd/Ctrl+Z. `calls` are the requests that undo it, as data: `[['PUT', '/series/3/books/7', { numero_serie }]]`. A new thing that can be taken back calls it, and never draws a notice with a button of its own.
- **The palette** (`ui/js/palette.js`, Cmd/Ctrl+K). `PAGES()` names every page that opens without a number, with the words it is found by; a test fails when a route has no name. `COMPUTER` are the pages a telephone is not offered. `command({ id, title, hint, words, run, when })` adds something to do, from the module that does it. `?` lists the keys, page by page.
- **How full a shelf is** (`places.rs`, `posizioni.larghezza_cm`). `places::thick(&book)` is the one estimate of a spine: the measures when they can be read, else pages and binding, else what things of that kind take. The boxes of a move use it too. A shelf can be checked against what stands on it (`#/scaffali/ID/riscontro`, `riscontro_il`, `riscontro_esito`).
- **Collections that fill themselves** (`collections.rs`, `raccolte.regole`): the filters of the collection, kept as JSON and applied when the collection is read. They are not shown to limited readers nor in OPDS yet.
- **Highlights of an e-reader** (`clippings.rs`, `#/aggiungi/evidenziazioni`): `My Clippings.txt` of a Kindle and `KoboReader.sqlite` of a Kobo, matched with the items and kept as quotations with `appunti.origine`. The import is undone as one operation.
- **Words inside the books** (`fulltext.rs`, `#/testo`, `#/catalogo/testo`). The index is a file of its own beside the library, `testi.db`, built a little at a time (`POST /digital/index/step`) and thrown away without loss; `indice_testi` turns it off. It is of the computer only.
- **Copies that are read back, and sealed** (`verify.rs`, `sealed.rs`): [BACKUPS.md](BACKUPS.md) has all of it.
- **A habit of reading** (`reading.rs`: `habit`, `aim`, `reminder`; `today.rs`; `ui/js/habit.js`, `ui/js/today.js`). A goal for the day in pages or minutes, the days in a row, the hour of a reminder; on the overview a quotation of the diary for the day, and what happened on this day in other years. The three choices are of each person of the house (`abitudine`, `citazione_giorno`, `in_questo_giorno`): they are of the library, not of the computer, so they are not in `exchange::KEYS`.
- **Moving house** (`moving.rs`, `ui/js/moving.js`, `#/trasloco`). A box is a place of kind `scatola` under a room named after the move, so the record, the catalogue and the search say «Nella scatola 12» with no change to them; `traslochi_voci` remembers where each thing stood, and brings it back. `moving::moved`, `settle`, `lost` and `joined` are called by `/moves` and by `places.rs` when a place is moved, deleted or merged: they must stay there.
- **The history of an item** (`story.rs`, `ui/js/story.js`, table `storia`). A save through `catalog::save` is told by itself, field by field. A direct `UPDATE` of what describes an item must be wrapped in `story::around(c, book, || …)`; `story::from("…")` and `story::found(names)` say where the change came from. One request is one operation (`story::Op`), and `withUndo(what, answers, book)` offers to take it back. At most 300 rows an item; closed to everybody on the home network, though what is changed from there is written.
- **Works and editions** (`works.rs`, `libri.opera`, `libri.opera_fissa`). `opera` is worked out by `catalog::reindex` from title, first author and kind (it is in `DERIVED`); `opera_fissa` is what the person said by hand, and wins. Records of the same work show each other as editions, and leave the doubles of *Da sistemare*.
- **What is new from who is followed** (`releases.rs`, `ui/js/releases.js`, `#/novita`, tables `osservati` and `novita`). Open Library is asked once a week for each author or series (`POST /releases/due`, from the round of the window), Google Books only with the person's key. Everything under `/releases` is of the computer only.
- **The kinds of notice** are now eleven: the six of the loans and the periodicals, then `copia` (a copy that failed, or the last good one older than 14 days), `lettura` (the reminder of the goal of the day), `novita`, `arrivo` and `ritardo` (an order expected today, or late). `e2e/notices.spec.js` has their order.
- **Faster.** The indexes the lists are sorted by are in `schema.sql`; `core/tests/thousands.rs` keeps the time of the common requests on a library of ten thousand items, and `moving.rs` has its own (`a_whole_library_in_boxes_keeps_nobody_waiting`).
- **What a guest sees** is a list of addresses in `home.rs`, never «all but one»: a new address under a known word is closed until it is written there. `no_address_tells_a_guest_what_is_private` reads every GET of the sources (`core/tests/common/table.rs`), asks it as somebody without a name, and looks for words planted in the private fields.
- **No `:has()` for what depends on what a page contains.** WebKit now and then leaves it unanswered when a whole page comes in at once (three to eight times in two hundred, on a busy computer), and the records stood off the line of the books. `put()` in `lib.js` writes `misto`, `con-foto` and `data-forma` by itself; what is appended without `put()` calls `level()`.
- **The dates in the tests.** The Linux engine Playwright uses without a window (WPE) leaves the box of a date empty, so the tests that write one by hand are skipped there, and the CI runs them once more with a window, where the engine is the WebKitGTK of the program. Dates written by hand in a test have the same day and month: the order depends on the system.

## Notifications (library file 10)

- **What there is to say** (`notices.rs`, `ui/js/notices.js`, page `#/avvisi` and the bell in the menu). Nothing is kept about a notice but two dates: the table `avvisi` has its key (`kind:id:day`), when the system was told and when the person set it aside. The list is worked out again each time from the loans, `presi`, the bookings and the emeroteca, with the clock as a parameter: what was put right is gone by itself, and a thing gone by gets a new key the day after and then every seven days, so it is said again. `avvisi` is in every copy and in no JSON export (`LEFT_OUT`); a key that is no longer true is forgotten after 90 days. The page shows every kind; `avvisi_tipi` only chooses what the system is told.
- **A new kind** is one function and one line in `KINDS`, in `core/src/notices.rs`; the list, the page, the choices in the settings and the system follow by themselves. The function gets the day and gives the notices, each made by `d.notice((kind, id, day), title, text, page, more)`: the first three are its key:

  ```rust
  fn orders(d: &Day) -> Res<Vec<Value>> {
      Ok(rows(d.c, "SELECT id, titolo, atteso FROM ordini WHERE arrivato IS NULL AND atteso <= ?1 ORDER BY atteso, id", &[iso(d.today)])?.iter().filter_map(|x| {
          let day = date(&x["atteso"])?;
          Some(d.notice(("ordine", x["id"].as_i64()?, d.again(day)), &x["titolo"], d.w.say("Atteso il {d}: non è ancora arrivato.").replace("{d}", &d.w.day(&day.to_string())), "/ordini".into(), json!({ "ordine": x["id"] })))
      }).collect())
  }
  // in KINDS:
  Kind { id: "ordine", name: |w| w.say("Ordini in ritardo"), on: true, find: orders },
  ```

  `id` goes in the keys and in `avvisi_tipi`: never change it afterwards. `on: false` is a kind the system is told about only when somebody ticks it. The day in the key decides when it is new again: the day itself for something that is about to happen, `d.again(day)` for something gone by, a fixed day for what is said once. `v["urgente"] = json!(true)` is for what cannot wait for `avvisi_ora`. The texts go through `d.w.say("…")` and in the eight language files. A button of its own on the page is one line of `DO` in `ui/js/notices.js`; without it the row has «Apri». A test in `core/tests/notices.rs` with the clock moved shows when it appears, when it is said again and when it stops.
- **The system** (`app/src/notify.rs`, `app/src/notify/system.rs`). `notify-rust` 4.18 used directly and not `tauri-plugin-notification`: the plugin asks for a newer Rust and Tauri than the ones pinned here, says the permission is always granted on a computer, and has no way to set the name, the icon and the `desktop-entry` a Linux desktop wants. 4.19 would bring a second D-Bus stack. The thread of `ready` asks `POST /api/notices/due` a minute after the start and then every five; what comes back goes through the trait `Sender` (the tests use one that only remembers), more than three as a single notification that opens `#/avvisi`, and only what the system took is marked with `POST /api/notices/sent`: the rest is tried again. Nothing leaves while `avvisi` is off, and the switch stays on this computer (`exchange::KEYS`). A failure is written in `pinakes.log`, once until it changes, and never shown as an error. The four addresses are closed to the home network (`home.rs`).
- **macOS**: the old `NSUserNotification` way, which needs no entitlement and no signature: the bundle id is given once (`set_application`), a development run speaks as Terminal because LaunchServices does not know it. The system asks for the permission at the first notification and gives no way to read the answer, so the settings say where to look instead of pretending to know. Nobody waits for the click: waiting keeps a thread polling Notification Centre for as long as the notification sits there, which I measured at about half a second of processor a minute between the window and the system. Tried here: a development run with a temporary library, the round a minute after the start, the mark in `avvisi`, nothing in the log. Not tried: the installed bundle, the question of the system, the banner with the window in front.
- **Windows**: the toast carries the AppUserModelID of the installers (the bundle id) only while the shortcut they make is in the Start menu; otherwise Windows would drop it, so a portable or development run uses the id of PowerShell. The default sound is asked for, or a toast is silent. A click on the body opens the page while the toast is on screen. Read in the sources of `tauri-winrt-notification` and of the Tauri bundler; this branch is compiled for the first time by `release.yml` and was never run.
- **Linux**: D-Bus through the `zbus` that `tauri-plugin-single-instance` already brings, so no new system package. Name, icon and `desktop-entry` are the ones of the `.desktop` file Tauri installs; `& < >` are escaped for a server that reads markup; the handle is kept by a waiting thread (at most 16) because GNOME drops the notifications of a connection that closed, and the action `default` is the click. No service is not an error: it is logged once and the settings say so. Compiled and linted for a Unix target that is not macOS; never run on a desktop, and Wayland may refuse to bring the window forward.

## The lock, the icon beside the clock, the small window (no change to the library file)

Five settings and nothing else in the library file: `blocco` (the password, stretched), `blocco_dopo`, `blocco_nascosta`, `icona_barra`, `resta_aperto`. All five are of this computer: they are in `exchange::KEYS`, so they are in no copy, no export and no import, and a library restored from elsewhere neither brings a lock nor takes away the one that is here. `VERSION` did not grow.

- **What the lock is** (`core/src/lock.rs`, `ui/js/lock.js`, *Settings → Lock*). A password of at least 8 characters, asked when the program opens, again after the chosen minutes without a key or a pointer, when the window goes behind its icon if that is ticked, and on *Lock now* (a command of the palette, a button of the settings, a line of the menu of the icon). It is kept as the home network keeps its own, by the same functions (`home::seal`, `home::opens`: PBKDF2, compared in constant time), and wrong attempts are slowed down by the same count: the fifth wrong one in a row starts a wait of a minute that doubles up to sixteen, and the screen says how long. Whether the window is shut is kept in memory alone, so a program that starts on a library with a lock starts shut.
- **The gate is in the core, before the table of the routes** (`lock::gate`, called by `App::handle`). While the window is shut the door of this computer answers `GET /api/lock`, `POST /api/lock/open` and `POST /api/lock/close`, and 423 to everything else, so an address added tomorrow is closed without anybody remembering it. `GET /api/lock` gives a shut window only what the screen needs to draw itself: language, theme, accent, the seconds still to wait. In the window the same holds for the commands (`behind_the_lock` in `app/src/main.rs` refuses every one but `api`, `set_theme` and `quick_close`; a test reads the list of the commands from the source, so a new one is refused too) and for the schemes `cover:` and `libro:`, which answer 423 with no body. The test server sends everything through `App::handle`, so `e2e/lock.spec.js` goes through the same gate.
- **What it protects, and what it does not.** It keeps the other people of the house out of the window. It is not a safe: `biblioteca.db` is not encrypted, and whoever can read the folder of the library can read the library. The page says so in these words. Three doors are deliberately not behind it. The home network and the keys of the API have passwords of their own and go on answering behind a shut window (`handle_as` is not gated; `/lock` is closed to guests with 403). The commands of a terminal (`search`, `add`, `export`) are not behind it either: who has a terminal of this computer has the file. And what the program does by itself goes on through `App::own`: the copies, the scan of the folders, the step of the search index, the news of the periodicals, the round of the notices. None of them shows anything to who sits at the window.
- **Notifications behind a shut lock** say nothing of the library: whatever is due, the system is told one line, «Ci sono avvisi nuovi: per leggerli apri Pinakes.», and the click opens the page of the notices behind the screen of the lock. The notices are marked as told, as they would be with their titles.
- **Where the password is kept out**, with a test for each door in `core/tests/lock.rs` (`the_password_never_leaves_this_computer`): `GET /api/settings` and `GET /api/lock`; `PUT /api/settings` (it is not among `SETTINGS`, so it changes only through `PUT /api/lock`, which asks for the present one); the whole copy (`/api/backup`); the copies the program makes by itself; the JSON export; the lists for other programs; a restore and a JSON import, which neither bring a lock nor remove the one here, even from a file written by hand to bring one.
- **A forgotten password is not recoverable**, and the screen says so and points to the README. The way out is `pinakes-desktop unlock` in a terminal of the same computer, with the program closed: it makes a copy of the library first (reason `blocco`), writes its name, and deletes the setting. By hand, with the program closed: `sqlite3 biblioteca.db "DELETE FROM impostazioni WHERE chiave = 'blocco'"`. A lock taken away while the program runs opens the waiting window by itself at its next question. I did not add a recovery question, a hint or a second password: each would be a weaker password beside the real one.
- **The screen** is drawn before anything else is asked (`door()` is the first line of `start()` in `app.js`): on a cold start the only request that left is `GET /api/lock`, the title is «Pinakes» and the address `#/`, in the language and the theme of the library. On a lock in the middle of a session the page that was open is not thrown away: it is hidden (`body.chiusa` hides everything but the dialog, which is modal, so nothing behind it takes the keyboard) and comes back as it was, with a form half written still half written. That is a convenience and not the protection: nothing new can be asked while the core is shut, but what the page had already drawn is still in the memory of the window. Whoever wants nothing left there closes the program.
- **Touch ID** was left out on purpose. It needs `objc2-local-authentication` and a second way in that is only as strong as the password of the Mac account, for a lock whose honest purpose is modest.
- **The icon** (`app/src/tray.rs`, `ui/js/quick.js`, *Settings → Menu bar*, called *Notification area* on Windows and *System tray* on Linux). Off until turned on. Its menu is made from what the library answers through the door of the window, in the language of the library (`t("…")` in the Rust source, read by `tools/translations.mjs`): open, add or search, the timer of what one is reading, the notices not yet seen, lock, quit. Behind a shut lock it has only «Apri Pinakes», «Aggiungi o cerca…» and «Esci da Pinakes». It is written again after every change made from a window and every half a minute. The sign of the menu bar is `app/icons/tray.rgba`, made from `app/icons/source.png` by `tools/tray-icon.py`.
- **The program never stays where nobody can bring it back** (`tray::stays`). Closing the window puts it away only if the person asked for it, the icon was really made, and it is in sight; in every other case closing ends the program as it always did. macOS: in sight always, and the icon of the Dock stays too, so a click there brings the window back (`RunEvent::Reopen`); Cmd+Q quits. Windows: in sight always (in the notification area or under its arrow); the left button opens the window, the right one the menu. Linux: only if the desktop answers that somebody shows such icons (`IsStatusNotifierHostRegistered` of `org.kde.StatusNotifierWatcher`, asked with `gdbus`); GNOME without an extension shows none, and there the window simply closes. A second launch always brings the window forward, also from behind the icon.
- **Linux needs a library for the icon**, `libayatana-appindicator3` (or the older `libappindicator3`), and `libappindicator-sys` stops the whole program when it is missing. So the program looks for it first (`LD_LIBRARY_PATH`, then `ldconfig -p`) and, without it, makes no icon and says which package is missing. The builds need `libayatana-appindicator3-dev`: the Tauri bundler panics without it once the feature `tray-icon` is on, so it is now in `ci.yml` and `release.yml`. The bundler then adds `libayatana-appindicator3-1` to the dependencies of the `.deb`, the file name of the library to the requirements of the `.rpm`, and the library itself to the AppImage.
- **The small window** (label `rapida`, page `#/rapida`, 420 by 520, always on top, Esc closes it). One field: words are answered while they are written, from the library alone; a code on Enter, and only a code that is not here is asked to the catalogues. It has its own capability file (`app/capabilities/rapida.json`) and respects the lock like the large one. What it points to opens in the large window (`show_main`). The page has no number and is left out of the palette on purpose: in the large window it would be a search page without the menu.
- **Opening at login** is `tauri-plugin-autostart` 2.5.1, with the word `--nascosto` so the window starts behind the icon; it is offered only while the icon is on, and turning the icon off removes it. Nothing about it is kept in the library: the switch shows what the system says. macOS: a file `it.fabiodalez.pinakes.desktop.plist` in `~/Library/LaunchAgents`, with the path of the program and `RunAtLoad`; the plugin writes it and does not load it, so it counts from the next login, and the path is written as it is, without escaping what XML would want escaped. Windows: a value `Pinakes Desktop` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, which the plugin writes without quotes, so from a folder with a space in its path the word may not arrive: the window then opens in full view, which is the safe side. Linux: `~/.config/autostart/Pinakes Desktop.desktop`.
- **Tried, and not.** macOS, a development build with a home and a library made for it (`HOME`, `CFFIXED_USER_HOME` and `PINAKES_DATA_DIR`, all three: the window keeps its size and WebKit its data under the home). The program starts with its window made in `setup`; a second launch ends at once and leaves the first one running; with the icon turned on, the system makes it (the log says «the icon beside the clock is there»); a start with `--nascosto` leaves the window behind it, and without an icon shows it (the log says which); `search` answers on a locked library and `unlock` takes the lock away after a copy. The entry of the login was written and removed by the real plugin, through the test `the_entry_of_the_login_is_written_and_taken_away`, which runs only when asked for by name with a home made for it. I could not look at the screen or press anything, so the menu itself, the click on the Dock, the small window and the lock inside the real window were never seen: they are tested on Tauri's mock window and, for the pages, in Chromium and WebKit. Windows and Linux were not compiled here and never run: what is said of them comes from the sources of `tray-icon`, `libappindicator-sys`, `auto-launch` and the Tauri bundler.

## What leaves, what is ordered, what is spent (library file 10)

- **What leaves for good** (`leave.rs`, `ui/js/left.js`, pages `#/usciti` and `#/usciti/ID`). Something sold, given away, donated or lost is put aside as the bin puts it (`deleted_at`), marked `libri.uscito = 1`, and a row of `uscite` says why, when, to whom and for how much. So everything that reads the collection leaves it out by itself, lists, exports and the bundle for Pinakes web included, and its codes are free for another record. The bin knows nothing of it: `cestino=1`, `restore` and the emptying all ask `uscito = 0`. Of several copies one can leave: the record stays, `uscite.copia` keeps the copy as JSON, and `uscite.pagato` what it had cost. `leave::TOLD` is the condition of the places that must still count it (the spending of its year). `DELETE /books/ID/leave` brings it back as it was, and refuses with the record that now holds its code (`data.id`). Only `DELETE /left/ID` removes one, after `copies::make`. The JSON of `whole.rs` carries it; a library that already has something takes neither what is in the bin nor what left.
- **From a wish to a purchase** (`orders.rs`, `ui/js/orders.js`). `libri.acquisto` is `''`, `ordinato` or `in_arrivo`, with `ordinato_il`, `atteso_il` and `nota_ordine`; shop and price are `from_where` and `prezzo`, which belong to the record and stay when the order is cancelled. They are not in the answer of a book: `GET /books/ID/order` and `GET /orders` give them, and the list is narrowed with `acquisto=ordinato|in_arrivo|ritardo|tutti|nessuno` (ordered by the expected day). `catalog::stored` clears the state when something stops being a wish, so «È arrivato» is the ordinary change of `is_desiderata`. The page of the wishes is drawn by `books.js` and dressed afterwards by `wishOrders`. Two kinds of notice, `arrivo` and `ritardo`.
- **The budget** (`budget.rs`, `ui/js/budget.js`, chapter `#/statistiche/spesa`). Settings `budget_mese` and `budget_anno`, of the library and not of the computer. `GET /stats/budget?anno=` counts something in the month it came (`figures::CAME`) for what it cost (`figures::PAID`), what has left since included; the numbers beside the amounts are what the collection lists with the same `q`. Orders are committed, not spent.
- **Nobody who only looks is told any of it**: `/left`, `/orders`, `/stats/left`, `/stats/budget` and the three filters are closed in `home.rs`, `a_chi` and `nota_ordine` are in `hush`. A manager on a telephone sees them and cannot delete for good.

## Traps already met

- `autofocus` on what a page inserts is followed late by WebKit, after somebody may have begun to write elsewhere. The field to begin from is marked `data-primo`, and `render` in `app.js` goes there only if nobody has chosen one.
- A Mac with its screen locked stops the animations of the window: a photograph of it taken then shows pages half drawn.
- An Enter pressed twice reached the button *Add* when the catalogues answered at once, and added the book. The button ignores the keyboard for its first half second.
- A lookup waits at most three seconds more once a catalogue has given a complete record (`Hurried` in `scrape.rs`).
- Wikidata, when busy, answers 200 with an error inside (`cirrussearch-too-busy-error`). It is not "no results".
- K10plus often does not answer in time. The lookup goes on without it, and the check in `smoke.yml` only warns.
- The test server gives each connection a thread. With a pool, a connection opened by the browser and left idle kept a real request waiting, and tests failed at random.
- `linuxdeploy` leaves AppImages of its own in the folder of the packages: `release.yml` skips them.
- The page of an item is drawn again when a save answers, and the new page takes some tens of milliseconds to be ready. Somebody who had gone back to writing in the same field meanwhile lost the digits just pressed. A key pressed in a field after its save has left (`wrote` in `books.js`) makes the redraw wait until the field is left: it is asked when the answer comes, and again when the new page is ready, through `render(unless)` in `app.js`, which throws the new page away and keeps the old one. The tests hold back the save, then the reading that follows it, with `route`: the order does not depend on how busy the computer is.
- Damage in the room a page of SQLite has left is no damage, and `PRAGMA integrity_check` rightly says nothing. A test that ruins a library ruins a whole page with its header (`core/tests/verify.rs`): where the middle of the file falls changes with every table added.
- The bell asks for the notices after every page, so a test that reloads at once cuts that request short. WebKit calls it refused «due to access control checks», and Playwright hands it over as an error of the page (`pageerror`), not of the console: at times of a request it never reported, and late on a busy computer. `e2e/lib.js` knows it by the library's own address in the message, which no access check can refuse.
- `waitFocus` gives the keyboard back to a control after the page is drawn again, some milliseconds later. It took it away from who had already gone on to another control of the page, or to the search at the top, where the letters written next were lost: now it leaves it there (`elsewhere` in `lib.js`). The test stops the clock of the page (`page.clock`) to put the two in the order that fails.
- A page is put in the window some time after it is asked for, seconds on a busy computer, and until then the old one is there. Who came back to the list before the page of an item was drawn, and scrolled, was taken back to where the list stood at the click: `render` now reads the scroll when the pages are exchanged, and keeps it when the page in the window is already the one of that address (`inWindow` in `app.js`). A test that goes somewhere and comes back waits for the page it went to: the address changes at once, the page does not.
- A test that ends on a choice saved in the background may close its page before the choice has left. `menu.spec.js` puts the menu back before each test.

## A server of one's own

`scrape::custom` speaks the contract of the plugin `storage/plugins/api-book-scraper` of Pinakes on the web, which has the full description. It is a GET to the address in the settings, with the code in place of `{isbn}` (or added as `?isbn=`) and the key, if any, in the header `X-API-Key`. The answer is `{"success": true, "data": {…}}`, or the fields alone; 404 or `"success": false` mean "not known".

- Fields read: `title`, `subtitle`, `authors`, `translator`, `illustrator`, `curator`, `publisher`, `publish_date`, `pages`, `language`, `description`, `cover_url` (also as a path of the server), `series`, `series_number`, `format`, `tipo_media`, `price`, `dimensions`, `subjects`, `genres` (both into the keywords), `edition`, and their Italian names.
- It is asked first, for ISBNs and for the barcodes of records; what it leaves out, the title included, comes from the catalogues. Its cover wins if it can be downloaded.
- Address and covers must be public https without a port: `scrape::allowed` refuses the rest, so that a page cannot make the program call the home network.

## Where things stand

Not finished or not verified:

- **0.1.8** is published, and `smoke.yml` opened all its packages, Apple silicon included. 0.2.0 is published. 0.3.0 has no release: its checks found a defect (the cursor taken away from who was already writing), corrected in 0.4.0, which holds all of it. For 0.4.0 see the releases page and the last run of `smoke.yml`. The tags v0.1.4, v0.1.5 and v0.1.6 have no release: their builds were stopped because the next version followed with all of it.
- **0.7.0** is published. It carries everything after 0.6.1: the section on the review of December 2026, the notifications, the lock and the icon, what leaves and what is spent. `quick-xml` stays at 0.41, the first version with the corrections: 0.42 reads text instead of bytes, and every reader of XML here would have to be rewritten.
- **0.7.1** carries what came after 0.7.0, on the same library file: the active filters in sight, the buttons to mark an item while looking at it, names of the authors as written in the lists of what to read, Arabic and Chinese read through from the first entry to the last, and numbers said with the plural of each language. No native speaker has read the two languages.
- **Notifications of the system**: seen on macOS with a development build only. The packages of 0.7.0 carry them for Windows and Linux and open there, but nobody has seen a notification on either.
- **The password of the sealed weekly copies** is kept in the library file, as it must be to make them unattended: who has the file has the password. [BACKUPS.md](BACKUPS.md) says it.
- **What is new from who is followed**: Open Library was asked for real; Google Books with a key never was, and its test answer is written from the documentation.
- **Discogs, TMDB and OMDb with a real key** were never tried: only the owner can enter theirs. A wrong one is refused correctly.
- **Digital books outside the tests**: no real Kobo, Kindle or OPDS application was ever connected, no mail left through a real provider, and the real `ebook-convert` was never run. Sound through the scheme `libro` was not heard on Linux.
- **The icon beside the clock, the small window and the opening at login** were never seen on a screen: on macOS the program was run and its log read, on Windows and Linux nothing was run (see the section on the lock and the icon). On Windows the entry of the login is written without quotes around a path that has a space in it, in the default folder of both installers too: the word `--nascosto` is looked for among all the words for this reason, but only a real Windows can say that the program starts at all.
- **The dialogs of the system** (choosing a file or a folder, saving a backup) were never pressed in the real window, nor were two restores at the same instant.
- **The camera and the home network in the installed application**: the system asks for its permission the first time, and only the owner can give it. The reading of codes and the network itself are tested, the first with a made-up camera, the second with a browser as narrow as a phone. No real phone was used.
- **StoryGraph**: its columns are written from what is published about them, and were never tried on a file somebody really exported.
- **Updates.** Install 0.6.0 manually once if you are upgrading from an earlier version. In Settings, check for updates on demand or enable automatic checks on startup, at most once a day. Checks are off by default. Once you confirm an update, Pinakes verifies the package signature and version, backs up the library database, then installs and restarts. A failed verification or backup stops installation.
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
