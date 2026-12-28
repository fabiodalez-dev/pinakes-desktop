# Backups

How Pinakes Desktop copies a library, how it checks that a copy can be read back, and how to open a copy without the program. The code is in `core/src/copies.rs`, `core/src/exchange.rs`, `core/src/verify.rs` and `core/src/sealed.rs`.

## The kinds of copy

| Kind | Where | Name | What is in it |
| --- | --- | --- | --- |
| Automatic | `copie/` inside the data folder | `YYYYMMDD-HHMMSS-<reason>.db` | the library alone: a SQLite file, no pictures, no digital files |
| Weekly | the folder chosen in *Import and export → Every week in another folder* | `pinakes-automatica-YYYY-MM-DD.zip`, or `.zip.age` when encrypted | everything: library, pictures, digital files |
| By hand | wherever *Import and export → Save a copy* is told to write | `pinakes-backup-YYYY-MM-DD.zip`, or `.zip.age` when protected with a passphrase | everything: library, pictures, digital files |

The data folder is `~/Library/Application Support/it.fabiodalez.pinakes.desktop` on macOS, `%APPDATA%\it.fabiodalez.pinakes.desktop` on Windows and `~/.local/share/it.fabiodalez.pinakes.desktop` on Linux.

**Automatic copies** are made before the first change of each day and before every change that cannot be undone: an import, a merge, a deletion, an edit of several books at once, emptying the trash, a restore, an update of the program. The reason is the last part of the name (`giornaliera`, `importazione`, `modifica`, `unione`, `eliminazione`, `cestino`, `ripristino`, `aggiornamento`, and `verifica` for the copy made at once when another one turned out bad). The program keeps the last 7 copies of the day, then one a week for 4 weeks, and the last 5 for each kind of change. They hold no pictures: a picture file is deleted from the data folder only when no copy names it any more. They sit on the same disk as the library, so they protect from a mistake, not from a lost disk.

**Weekly copies** are whole copies written in a folder outside the data folder, meant to be on another disk or in a synchronised folder. The last four are kept. When they are not encrypted, the digital files are written once in a `digitali` folder beside them instead of once a week inside each archive; when they are encrypted, the digital files go inside each archive, because beside it they would be readable by anybody. Turning encryption on does not touch a `digitali` folder already written in clear: I delete it by hand if I do not want it there.

**The copy by hand** is one file to keep elsewhere or to move to another computer.

A whole copy is a ZIP archive with `biblioteca.db` (the SQLite library), `copertine/` (covers, portraits, photographs, attachments and the files of archives and periodicals) and `digitali/` (books and audiobooks the library keeps itself; files that are only linked from a folder of the computer are never copied).

## What is not in a copy

No copy of any kind, encrypted or not, holds what belongs to one computer. The settings listed in `exchange::KEYS` are removed when a copy is written and ignored when one is restored. The ones that matter most:

- personal API keys and tokens (Google Books, Discogs, TMDB, OMDb, ComicVine, Europeana, BoardGameGeek, LibraryThing, Jellyfin, Mastodon) and the address and key of a custom service;
- the mail account used to send books to an e-reader, password included;
- the home network: port, password, the devices allowed, the keys of the API and of friends;
- paths of this computer: the folder of the weekly copies, followed folders, the Calibre program, the folder of e-readers, the folder of notes, the folder of the public page;
- the state of the copies themselves: when the last ones were made, the outcomes of the verifications (`copie_verifica`), whether weekly copies are encrypted (`copie_cifrate`) and their passphrase (`copie_parola`);
- a few switches of this computer: which services and extensions are on, the timers of a reading in progress.

After restoring on a new computer I enter the keys again and choose the folders again.

## Verification

A copy counts as good only after it has been read back the way a restore would read it. A verification:

1. copies the library inside the copy to a temporary file in the data folder (for a whole copy it first reads every entry of the archive to its end, which checks each length and each CRC-32; for an encrypted one it first decrypts the whole file, which authenticates every 64 KiB of it);
2. opens that temporary file exactly as a restore does: SQLite's `integrity_check`, the comparison of the schema with the one this program writes, the update from an older version of the library file when needed;
3. counts what it holds (titles, copies, authors, publishers, series, shelves, collections, readings, notes, loans, people, photographs, archive units);
4. for a whole copy, checks that every picture the library names is in the archive and can be used, and counts the digital files;
5. deletes its temporary files, also when it fails.

The library in use is never written by a verification. A picture that the library names but that is not in the data folder either is counted and reported, and does not make the copy bad: the copy holds all there is. A picture that is in the data folder and not in the copy makes the copy bad.

When verifications happen:

- every automatic copy is verified as soon as it is made. A copy that does not read back is deleted and made again once; if the second is bad too, the change that asked for the copy is refused. The copy of the day is the exception: its failure is recorded and shown on the Overview, and the change goes on, because without room for a copy one must still be able to note who has a book;
- a whole copy, by hand or weekly, is written under a temporary name in its destination, verified there, and only then given its name: one that does not read back is deleted, the save fails with a message, and a good copy of the same name already there is left alone. The one exception is a copy that lacks a picture which could not be read from the data folder: it is kept, because it holds everything else, and it is shown as bad with what it lacks;
- the newest weekly copy is looked at again each time the program checks whether a weekly copy is due (at start and about every six hours): its size is compared with the one recorded, and after seven days it is read again in full. A missing or bad one is written again at once;
- *Import and export* has a **Verify** button beside every copy, and **Trial restore**, which opens any copy file as a restore would, replaces nothing, and says in plain words what was done and what was found.

The outcomes are shown beside each copy. The Overview shows one line, `Last backup: today 09:12 · verified`, or a warning when the newest copy that reads back is more than 14 days old, or when the last copy could not be made or does not read back. Before warning, the program tries once to put things right: it makes the copy of the day and verifies it, and after a copy that could not be made it makes a new one. The warning stays only when that did not work. A copy that could not be made is said until a new copy of the same kind succeeds: reading an older copy again does not end it. A weekly folder that is given up is no longer counted. The same number of days is shown on the Overview and in *Import and export*.

To check a copy by hand, without the program:

```sh
unzip -t pinakes-backup-2026-12-28.zip
unzip -o pinakes-backup-2026-12-28.zip biblioteca.db -d check
sqlite3 check/biblioteca.db "PRAGMA integrity_check; SELECT count(*) FROM libri WHERE deleted_at IS NULL;"
```

An automatic copy is already a SQLite file: `sqlite3 copie/20261228-091200-giornaliera.db "PRAGMA integrity_check;"`.

## Encrypted copies

An encrypted copy is the same ZIP archive, encrypted in the open [age](https://age-encryption.org/v1) format, version 1, for one passphrase (the `scrypt` recipient, work factor 18). The file starts with the line `age-encryption.org/v1`; the body is ChaCha20-Poly1305 in pieces of 64 KiB, each authenticated. Nothing in the format is my own: any program that reads age files reads these, and Pinakes Desktop reads a file written by the `age` tool for a passphrase.

Where encryption applies:

- the copy by hand, with **Protect with a passphrase**. The passphrase is asked twice and is not kept anywhere;
- the weekly copies, with **Encrypt the backups**. The passphrase is kept on this computer, inside the library file, so that the copies can be written without asking each week. It is never shown again, never written in a copy and never sent to the interface. It protects from whoever reads the folder of the copies, not from whoever uses this computer.

What is not encrypted: the library file on the computer (`biblioteca.db` in the data folder), the pictures and digital files beside it, and the automatic copies in `copie/`. Whoever can read the data folder reads the library. A disk encrypted by the operating system (FileVault, BitLocker, LUKS) is what protects those.

A passphrase has at least 8 characters; four or five random words are better than one word with symbols. It is used exactly as typed, spaces included, after Unicode normalisation to NFC. **A lost passphrase cannot be recovered by anybody**, me included: the copy stays closed.

A copy is first written in clear in the data folder and verified there, then encrypted in a stream to the destination, then decrypted again and compared byte by byte with what was encrypted. Only after that does it take its name. The clear file never touches the destination.

Restoring recognises an encrypted copy by its first line and asks for the passphrase. The copy is decrypted to a temporary file in the data folder, and from there the restore goes on as for any other copy: a copy of the library in use is made first, and nothing is replaced unless the whole copy opens. A wrong passphrase is told apart from a damaged file as far as the format allows: damage inside the few header lines that hold the key looks like a wrong passphrase.

### Opening an encrypted copy by hand

With [age](https://github.com/FiloSottile/age) (or [rage](https://github.com/str4d/rage)) installed:

```sh
age -d -o pinakes-backup-2026-12-28.zip pinakes-backup-2026-12-28.zip.age
unzip pinakes-backup-2026-12-28.zip -d pinakes-backup
sqlite3 pinakes-backup/biblioteca.db "SELECT titolo FROM libri LIMIT 5;"
```

`age -d` asks for the passphrase on the terminal. I tested both directions with age 1.3.1: it opens a copy written by Pinakes Desktop, and Pinakes Desktop opens a file written by it (`core/tests/sealed.rs`).

## For who works on the code

- `copies::health(c: &Connection) -> Res<Value>` says whether the copies are healthy without reading the disk: `{ "stato": "ok" | "vecchia" | "fallita" | "nessuna", "avviso": null | sentence, "errore": null | sentence, "giorni": n | null, "limite": 14, "ultima": { "nome", "tipo", "fatta", "verificata", "libri", "cifrata" } | null }`. `GET /copies/health` answers the same.
- `POST /copies/verify` with `{ "nome"?, "parola"? }` verifies one copy, or the newest when no name is given (the copy of the day is made first when today has none, and a new copy when the last one could not be made), and answers `{ nome, tipo, esito, rifatta | non_rifatta, salute }`; `nome` is null for a library with nothing in it.
- `POST /backup` with `{ "digitali", "parola" }` answers an encrypted copy; `POST /restore?prova=1` opens a copy and replaces nothing; `PUT /copies/secret` with `{ "parola" }` turns the encryption of weekly copies on, and off with an empty passphrase.
- The outcomes live in the setting `copie_verifica`, a JSON object: `esiti` by file name, `mano` for the last copy by hand, `fallite` for the last failure of each kind.
- The tests are `core/tests/verify.rs`, `core/tests/sealed.rs` and `e2e/copies.spec.js`.
