# Pinakes Desktop

Your own library, on your own computer: books, records and films, the shelves they stand on, who has borrowed them, what you have read. It is the home edition of [Pinakes](https://github.com/fabiodalez-dev/Pinakes), the library system for the web, rewritten in Rust as an application for macOS, Windows and Linux.

There is no server, no account and no database to install. The library works offline. Optional services include online catalogues and update checks on GitHub. It opens no network port, unless you turn on *On the phones at home* in the settings.

## What it does

- **Add by code or by title.** Type or scan an ISBN and the public catalogues fill in the rest: the Italian union catalogue (SBN), Open Library, the national libraries of France, Germany and Sweden, then the Library of Congress, K10plus and BIBSYS. Google Books joins them if you enter your own API key, and so does any service of yours that answers in JSON.
- **A whole shelf from a photograph.** On macOS the titles are read from the spines on this computer, with what the system offers; elsewhere they are typed or pasted. Each line is matched with the catalogues, with how certain the match is, and a book is added only when you confirm it, on the shelf of the photograph.
- **Records and films too.** Records by barcode, catalogue number or title, with label, format and track list, from MusicBrainz and Deezer, or from Discogs first if you enter a personal token. Films by title, from Wikidata and Wikipedia.
- **[LibraryThing](docs/LIBRARYTHING.md).** Find other editions and similar titles from an item, or describe a book, film or album in Discover. The personal developer token is optional.
- **More, with keys of your own.** Films and series from TMDB in your language; the votes of IMDb, Rotten Tomatoes and Metacritic through OMDb; your whole Discogs collection and wantlist, with the prices of each record. All these keys are free for personal use. Every service can be switched off in the settings.
- **A page to look at each item.** Cover, description, tracks, quotations, photographs, the rest of the series: nothing to fill in, and arrows to turn to the next one. What changes an item is on a page of its own.
- **An area to browse, an area to manage.** The first is the front page of the library: covers that turn, a large search that takes ISBNs too, filters by author, publisher, genre, series, place, language, decade, reading and rating, and a page for each item with nothing to fill in. The second has the menu and every tool. A switch in the top right corner goes from one to the other.
- **Import a spreadsheet, then let it complete itself.** Excel, OpenDocument or CSV, with titles or just a column of ISBNs. A preview shows what will happen; afterwards the catalogues fill in covers and missing data, and never overwrite what you wrote.
- **Not only books.** Comics, video games and board games have fields of their own, and you can add the types you need, stamps or tools, with their icon, the shape of their cover and what they show.
- **Your own fields, tags and files.** Fields of text, number, date, yes or no and choice, to filter and to sort by; coloured tags on one item or on many; receipts, booklets and scans kept with the item and in the full backup.
- **Digital books.** EPUB, PDF, comics and audiobooks kept with the item, copied or left where they are; read and listened to here, with highlights and the place where you stopped. A Calibre library can be imported and a folder followed. Files with DRM are recognised, not opened.
- **To the e-reader.** By cable or by mail, or taken by the reader itself at home through OPDS or the sync of Kobo. Conversion between formats uses Calibre, if it is installed.
- **News as a book.** The new articles of the sites you follow, gathered in an EPUB when you ask or on the days you choose, and deleted after a while.
- **Shelves.** House, room, bookcase, shelf, box, one inside the other to any depth you need; move a box and everything in it moves; read the label of a shelf and then the books, and they are there in that order; the order of the books on each one, by hand or sorted; a shelf set aside for a genre is suggested when you add a book of that genre.
- **Labels.** PDF labels with barcode or QR code for books and shelves, and cards for the people who borrow, on label printers or on A4 sheets.
- **Each copy on its own.** Two copies of a book each have their place, state, code and note; a loan says which one left.
- **Collections.** Lists of your own, in the order you give them, and series with the volumes you still miss. Volumes are numbered in one go, two series joined, a missing number becomes a wish with one click.
- **Archives.** Letters, photographs and family papers, described from the fonds down to the single item, with people, places, activities and files. They come and go as MARCXML, EAD3, EAC-CPF, METS, RiC-O and Dublin Core, like those of Pinakes on the web.
- **Periodicals.** Magazines and newspapers with their years and issues: prepare the numbers of a year from how often they come out, mark each one arrived with a click, see what is missing, be warned before a subscription ends, and index the articles with their authors, PDF, citations and RIS.
- **The camera reads the codes.** Hold a barcode in front of it, or choose a photograph of one.
- **On the phones at home.** Phones and tablets on the same network open the library in their browser, with a QR code or a password. They only look, unless you let one of them make changes. It is off until you turn it on. The first time, the system may ask whether to accept incoming connections: allow it, or the phones find nothing.
- **A public page.** The library as a folder of plain pages with search and covers, choosing what stays out. The program only writes the files; publishing them is up to you.
- **Libraries of friends.** With a personal link on the same network, or the address of their public page, another library is searched together with yours and asked for a loan.
- **Jellyfin and Mastodon.** Films, series, records and audiobooks that are also on your Jellyfin server open there with a click, after you confirm each match; the start and the end of a book can be told on your Mastodon account, with words you see and change before they leave.
- **Extensions.** A file adds a catalogue, a list of another program to import, a format to export, a theme or a language. It holds no program: each thing it does is a permission, given one at a time. [How to write one](docs/EXTENSIONS.md).
- **In your pocket.** The whole list in one file to keep on the phone, readable and searchable without a connection; what is noted in a bookshop is brought home and confirmed there. On iPhone and iPad the file can only be read.
- **For your own programs.** An API with keys that only read or also write, off until you turn it on, described in the OpenAPI format. From a terminal the program also answers to `search`, `add` and `export`: `pinakes-desktop help` lists them. On a Mac the program is at `/Applications/Pinakes Desktop.app/Contents/MacOS/pinakes-desktop`.
- **Loans and wishes.** Who has a book and since when, how it left and came back; the people with their contacts and groups; a page to lend and take back by reading codes; the whole history as a spreadsheet; what you want to buy. Renewals, a queue of who asked for it, reminders for the mail program, a calendar, a receipt as PDF, and what you borrowed from others.
- **A reading diary.** Every reading with its dates, vote and note; quotations with their page; a goal for the year; photographs of your copy.
- **How it goes.** The point one has reached by page, percentage or minutes, sessions written by hand or timed, how long is left at your own pace, and statistics drawn by month, week and year.
- **What there is, in figures.** By genre, Dewey class, language, decade, author, publisher and shelf; arrivals and spending; loans; what the records lack. Every number opens the list of what it counts.
- **To show around.** A picture of a book just finished, the card of an item as HTML or Markdown: saved or copied, never sent.
- **As you like it.** Light or dark, larger text and covers, closer lists, a colour of your own.
- **Order.** Duplicates to merge, names written in two ways, missing covers and places, all on one page.
- **From elsewhere.** LibraryThing, Goodreads and StoryGraph exports.
- **A list of ISBNs, pasted.** In any form, with words around them: it says which are wrong, repeated or already yours, and looks up the rest.
- **Compare and correct.** What the catalogues say beside what you have, field by field; find and replace a text in many items, seeing every change first.
- **Pages of the authors.** Life, dates and portrait from Wikipedia when you ask, with source and licence, and all their works you own or want.
- **On paper.** A PDF catalogue by author, place or genre, and an inventory with the values for an insurer.
- **Open formats.** The whole library as [JSON](docs/json.md), there and back; a page to read or print; [Markdown notes](docs/markdown.md) for Obsidian, where what you add stays.
- **Search** by title, author, keyword, code or shelf, whatever the accents; put words in quotes for an exact match. A slip of the fingers is forgiven: the nearest titles and authors are offered, apart from the results.
- **Nine interface languages.** Choose Italian, English, French, Spanish, German, Arabic, Simplified Chinese, Catalan or Danish at first launch. Change it in Settings at any time. Browse and search 1,321 Dewey codes offline in all nine languages. Item and periodical pages show the subject in the selected language. [How to add a language](docs/TRANSLATING.md).

## Moving to Pinakes on the web

*Import and export → Export → CSV and personal data for Pinakes web* writes an archive with two files and the instructions for importing them in order. Authors and roles, copies, genres, series, ratings, reviews, reading dates and private notes arrive on the other side. Tested against Pinakes 0.9.9.

## Install

If you are upgrading from a version older than 0.6.0, install the latest release manually once. In Settings, check for updates on demand or enable automatic checks on startup, at most once a day. Checks are off by default. Once you confirm an update, Pinakes verifies the package signature and version, backs up the library database, then installs and restarts. A failed verification or backup stops installation.

Installers are on the [releases page](https://github.com/fabiodalez-dev/pinakes-desktop/releases). They are not signed with a paid certificate, so the first time the system asks for confirmation:

- **macOS:** open the `.dmg` (`aarch64` for Apple silicon, `x64` for Intel) and drag the application to Applications. If macOS refuses to open it, go to *System Settings → Privacy & Security* and press *Open Anyway*.
- **Windows:** run the `-setup.exe`. If SmartScreen appears, press *More info → Run anyway*.
- **Linux:** install the `.deb` or the `.rpm`, or make the `.AppImage` executable and run it.

`SHA256SUMS.txt` lists the checksums.

## Where the data are

One folder, with the database `biblioteca.db` and the covers:

- macOS: `~/Library/Application Support/it.fabiodalez.pinakes.desktop`
- Windows: `%APPDATA%\it.fabiodalez.pinakes.desktop`
- Linux: `~/.local/share/it.fabiodalez.pinakes.desktop`

*Import and export → Save a copy* writes everything in one file, to keep elsewhere or to move to another computer. Personal API keys, and the address of your own service, are left out of it.

## Build

Rust 1.89 or later, plus the [Tauri system libraries](https://tauri.app/start/prerequisites/) on Linux.

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

- `core`: the library itself, SQLite, catalogues, imports, labels. No interface.
- `app`: the desktop window.
- `ui`: the interface, plain JavaScript modules without a build step.
- `devserver`: serves the interface to the browser tests; it is not part of the application.

## Tests

```bash
cargo test --workspace
```

```bash
cargo build -p pinakes-devserver && npm ci && npx playwright install chromium webkit && npm test
```

The tests use recorded answers of the catalogues and need no network. [docs/TEST-MATRIX.md](docs/TEST-MATRIX.md) says what became of each test of Pinakes.

## Taking it over

[docs/HANDOFF.md](docs/HANDOFF.md) tells what was asked, what was done and why, how to release, and what is still open.

## Sources

<img src="ui/tmdb.svg" alt="TMDB" width="150">

This product uses the TMDB API but is not endorsed or certified by TMDB. Film ratings are read through [OMDb](https://www.omdbapi.com) (CC BY-NC 4.0). This application uses Discogs' API but is not affiliated with, sponsored or endorsed by Discogs. IMDb, Rotten Tomatoes and Metacritic are trademarks of their owners, with whom this project has no affiliation.

## License

GPL-3.0-or-later, like Pinakes.
