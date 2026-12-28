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
5. **Find anything.** Press Cmd+K (Ctrl+K on Windows and Linux) and type: pages, items and things to do answer from one field. Cmd+Z or Ctrl+Z takes back the last thing done, and `?` lists the keys of the page you are on.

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

The program also makes copies by itself, reads each one back as a restore would, and says on the Overview when the last good copy is old or one failed. A copy can be protected with a passphrase: it is then a standard [age](https://age-encryption.org/v1) file that opens without Pinakes Desktop too. The library file on the computer is not encrypted. The kinds of copy, where they are, how to verify one and how to open an encrypted one by hand are in [docs/BACKUPS.md](docs/BACKUPS.md).

## Notifications

The page *Notices*, behind the bell beside the mark, lists what needs attention today: loans about to be due or overdue, things borrowed from others to give back, a booking whose item is back at home, subscriptions at their end, issues of a periodical that did not arrive. Each one opens what it is about, offers what there is to do (renew, send a reminder, lend) and can be set aside.

*Settings → Notices* can show the same as notifications of the operating system. This is off until turned on, and notifications arrive while Pinakes Desktop is open: there is no service in the background. With [the icon beside the clock](#the-icon-beside-the-clock) it can stay open after its window is closed.

- **macOS**: the first notification makes the system ask whether Pinakes Desktop may show them; afterwards *System Settings → Notifications → Pinakes Desktop* decides. While the window is in front macOS may put a notification only in Notification Centre. A click on a notification does not lead to the page of the notice: the bell does.
- **Windows**: installed with either installer, notifications carry the name and the icon of Pinakes Desktop, and a click on one that is on screen opens the page of the notice. Run without installing, they appear under the name of Windows PowerShell.
- **Linux**: any desktop with a notification service (`org.freedesktop.Notifications`). A click opens the page of the notice where the desktop gives the click back; without a service the notices stay on their page and nothing fails.

The macOS part was tried on a development build. Windows and Linux follow the documentation of those systems and still wait for a trial on a real desktop.

## The lock

*Settings → Lock* sets a password that Pinakes Desktop asks for when it opens, after the minutes you choose without touching it, and whenever you choose *Lock now*. While it is locked the window shows nothing of the library, not even in its title, and notifications say only that there is something to read.

The lock keeps the other people of the house out of the window. It is not encryption: the library file on the disk stays readable by whoever can open your folders. The home network and the API keys keep their own passwords and go on working behind a locked window.

**A forgotten password cannot be recovered.** To take the lock away, close Pinakes Desktop and run the command of your system in a terminal of the same computer. It saves a copy of the library first, prints its name, and changes nothing else.

- macOS: `"/Applications/Pinakes Desktop.app/Contents/MacOS/pinakes-desktop" unlock`
- Windows, in the Command Prompt: `"%LOCALAPPDATA%\Pinakes Desktop\pinakes-desktop.exe" unlock` (installed with the `.msi`: `"%ProgramFiles%\Pinakes Desktop\pinakes-desktop.exe" unlock`)
- Linux: `pinakes-desktop unlock` (with the AppImage, the name of its file followed by `unlock`)

## The icon beside the clock

*Settings → Menu bar* (*Notification area* on Windows, *System tray* on Linux) shows an icon of Pinakes Desktop beside the clock. It is off until turned on. Its menu opens the window, opens a small window that tells whether you already own a title and adds it if you do not, starts and stops the timer of what you are reading, shows how many notices wait, locks, and quits.

With the icon on, two more choices are offered: leaving Pinakes Desktop open behind its icon when the window is closed, so that notifications keep arriving, and opening it at login, behind its icon. Without the icon neither is possible, and closing the window ends the program as it always did.

- **macOS**: the icon is in the menu bar and takes its colour from it. The icon of the Dock stays, and a click on it brings the window back; Cmd+Q quits. Opening at login is a file in `~/Library/LaunchAgents`, which macOS lists under *System Settings → General → Login Items*; turning the switch off removes it.
- **Windows**: the icon is in the notification area, or under the arrow beside it. The left button opens the window, the right one the menu. Opening at login is an entry of the current user, listed in *Settings → Apps → Startup*.
- **Linux**: the icon needs `libayatana-appindicator3`, which the `.deb` and `.rpm` packages ask for and the AppImage carries, and a desktop that shows such icons: KDE Plasma does, GNOME only with an extension such as AppIndicator. Where nothing shows them the settings say so, and closing the window ends the program. Opening at login is a file in `~/.config/autostart`.

On macOS I ran a development build and read what it wrote, without seeing its icon on a screen. Windows and Linux follow the sources of the libraries used and still wait for a trial on a real desktop.

## Build

Pinakes Desktop uses Rust, Tauri 2, SQLite and plain JavaScript.

Rust 1.89 or later, plus the [Tauri system libraries](https://tauri.app/start/prerequisites/) on Linux, `libayatana-appindicator3-dev` among them: the icon beside the clock needs it, and the packages cannot be built without it.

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
