<p align="center">
  <img src="ui/icon.png" width="86" alt="">
</p>
<h1 align="center">Pinakes Desktop</h1>
<p align="center"><strong>Your home library, in your language.</strong></p>
<p align="center">
  <a href="https://github.com/fabiodalez-dev/pinakes-desktop/releases/latest"><strong>Download for macOS, Windows or Linux</strong></a> ·
  <a href="#first-steps">First steps</a> ·
  <a href="docs/FEATURES.md">All features</a> ·
  <a href="#build">Build from source</a>
</p>

![Pinakes Desktop showing a six-column home catalogue with a book in progress, its shelf location and filters](docs/screenshots/catalogue.webp)

Where did I put that book? Who borrowed my copy? Which page was I on?

I built Pinakes Desktop for people who asked for a home edition of [Pinakes](https://github.com/fabiodalez-dev/Pinakes). The web edition serves libraries with a shared catalogue and a circulation desk. This edition runs on your computer, keeps everything in a local SQLite database and works offline. You can start with one shelf, without an account or a server.

## First steps

1. **[Download the latest release](https://github.com/fabiodalez-dev/pinakes-desktop/releases/latest)** and choose the installer for your computer.

   | System | Package |
   | --- | --- |
   | macOS | `.dmg` for Apple silicon (`aarch64`) or Intel (`x64`). Drag Pinakes Desktop to Applications. |
   | Windows x64 | `-setup.exe` or `.msi` |
   | Linux x86-64 | `.deb`, `.rpm` or an executable `.AppImage` |

2. **Choose your language** on first launch. You can change it later in Settings.
3. **Add a book** by title or ISBN, scan a barcode, or import an existing collection from a spreadsheet, Calibre, Goodreads, LibraryThing or StoryGraph.
4. **Give it a home.** Add a room, a bookcase and a shelf. Record where each copy lives, even when you own the same book twice.

> **Updates.** From version 0.6.0, open Settings and check for updates. Automatic checks at startup are optional and run at most once a day. After confirmation, Pinakes Desktop verifies the signed package and backs up the database before installing. Older versions require one manual upgrade. The release includes `SHA256SUMS.txt`. The updater signature is separate from operating system code signing, so macOS or Windows may ask you to confirm the first launch.

## A closer look

| Find a shelf | Remember a loan |
| --- | --- |
| [![Rooms, bookcases and shelves with item counts](docs/screenshots/shelves.webp)](docs/screenshots/shelves.webp) | [![Loan list showing borrowers, due dates and an overdue book](docs/screenshots/loans.webp)](docs/screenshots/loans.webp) |
| Browse by location, keep the order of the physical shelf and print QR labels. | Record a loan, renew it or mark the copy as returned. See what is due and what you borrowed. |
| **Pick up where you left off** | **Make your own collections** |
| [![Reading progress at page 63, start date and rating](docs/screenshots/reading.webp)](docs/screenshots/reading.webp) | [![Six themed collections with illustrated covers](docs/screenshots/collections.webp)](docs/screenshots/collections.webp) |
| Track pages, percentages or minutes. Save a quotation, keep a reading diary and revisit earlier readings. | Group books, records and films by theme. Compare series against an online index to spot possible gaps. |

### On the shelf and on screen

- **Books, records and films** have their own fields. Search by author, artist, director or barcode. Fill in missing covers and descriptions in batches, or compare sources field by field.
- **Digital editions** sit alongside physical copies. Read EPUB, PDF and CBZ files, listen to audiobooks and keep your place. Send books to an e-reader by cable or over the home network.
- **At home** each reader can keep separate ratings, progress and wishes. Turn on local sharing to browse from a phone. Online catalogues and [LibraryThing](docs/LIBRARYTHING.md) are optional.
- **Moving to a shared library?** Use the Pinakes web export to transfer your catalogue and personal reading data. Other formats include [JSON](docs/json.md) and [Markdown for Obsidian](docs/markdown.md).

### Nine languages

Italiano · English · Français · Español · Deutsch · العربية · 简体中文 · Català · Dansk

The interface follows the selected language, including right-to-left navigation in Arabic. Search the built-in selection of 1,321 Dewey codes offline. Your titles, notes and authors stay as you entered them. [Translation guide](docs/TRANSLATING.md)

<details>
<summary>View the Arabic catalogue</summary>

![The same collection in the right-to-left Arabic interface](docs/screenshots/arabic.webp)

</details>


## Your library and backups

One folder, with the database `biblioteca.db` and the covers:

- macOS: `~/Library/Application Support/it.fabiodalez.pinakes.desktop`
- Windows: `%APPDATA%\it.fabiodalez.pinakes.desktop`
- Linux: `~/.local/share/it.fabiodalez.pinakes.desktop`

*Import and export → Save a copy* writes everything in one file, to keep elsewhere or to move to another computer. Personal API keys, and the address of your own service, are left out of it.

## Build

Pinakes Desktop uses Rust, Tauri 2, SQLite and plain JavaScript.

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

## Project notes

[docs/HANDOFF.md](docs/HANDOFF.md) tells what was asked, what was done and why, how to release, and what is still open.

## Sources

<img src="ui/tmdb.svg" alt="TMDB" width="150">

This product uses the TMDB API but is not endorsed or certified by TMDB. Film ratings are read through [OMDb](https://www.omdbapi.com) (CC BY-NC 4.0). This application uses Discogs' API but is not affiliated with, sponsored or endorsed by Discogs. IMDb, Rotten Tomatoes and Metacritic are trademarks of their owners, with whom this project has no affiliation.

## License

GPL-3.0-or-later, like Pinakes.
