Pinakes Desktop 0.6.0 brings a multilingual catalogue, new ways to complete your collection, and tools for digital books, periodicals and loans.

**Language and classification.** Choose Italian, English, French, Spanish, German, Arabic, Simplified Chinese, Catalan or Danish at first launch. Change it later in Settings. Arabic uses a right-to-left layout. Search and browse 1,321 Dewey codes offline in all nine languages. Item pages show the subject next to the code. Your existing codes and catalogue text stay unchanged.

**Updates.** Install 0.6.0 manually once if you are upgrading from an earlier version. In Settings, check for updates on demand or enable automatic checks on startup, at most once a day. Checks are off by default. Once you confirm an update, Pinakes verifies the package signature and version, backs up the library database, then installs and restarts. A failed verification or backup stops installation.

**Your collection.** Browse covers, cards or lists, search with filters and view authors, publishers, collections and series. Add portraits and publisher logos. Compare a series with its online index to find missing volumes, check uncertain matches and correct the index locally. Review your reading over a chosen period.

**Filling gaps.** Find missing covers and descriptions in batches without replacing existing entries. The item editor includes specialist fields for different media. You can connect LibraryThing with your own developer token in the import settings. Availability of online results depends on the catalogue and the edition.

**Before opening an existing library**, keep a backup. This version upgrades the library file. Keep the original backup if you plan to use an earlier version again.

**Ebooks and audiobooks.** EPUB, PDF, CBZ and audio files sit next to the paper copy of the same title, or on their own. They open in the program, with your place, highlights and bookmarks kept and a voice that reads aloud; audiobooks have a player with chapters. Title, authors and cover are read from the file. A library made with Calibre comes in without being touched, and a folder can be followed for new files. The data can be written back into an EPUB, whose text can also be edited: the first original is always kept. Files go to a reader by cable, by mail, over OPDS or by Kobo sync. Conversion between formats needs Calibre installed. Books with DRM are kept and never opened; CBR files are kept and not read.

**News as ebooks.** Pick your feeds, and get an EPUB with the new articles.

**More people in the same house**, each with their own reading, votes, wishes and marks, and a level: look, lend, manage. An item can be hidden from somebody.

**Periodicals**: titles with their issues, held, expected and missing, and the articles in them.

**Loans.** A directory of people with groups and cards, lending and returning by scanning, bookings, renewals, a calendar, what you borrowed from others, and the history as a file. Whoever borrows can have a page of their own.

**Order.** Types of item and fields of your own, personal tags, places inside places to any depth, moving items and taking stock by scanning, find and replace in many items, attachments. Comics, video games and board games have their own fields. A list of ISBNs can be pasted, and on a Mac the spines in a photograph of the shelf are read. When an item is updated from the catalogues you choose field by field what to take.

**Reading.** Half stars, progress in pages or percentage, a log of sessions, your pace, and how long a book will take.

**Authors, publishers, genres and series** have their pages, with portrait and life from Wikipedia, to search, change, join and clean up. The form has the fields that were missing compared with Pinakes on the web.

**Sharing.** A picture for a finished book, a post on Mastodon, a public page of the library to put on any web space, search in the libraries of friends, links to Jellyfin, and the library on the phone without a connection.

**The look.** The reading area is a front page with covers, search and filters, without a sidebar, and every item has a page to look at, apart from the one to edit it. Dark theme, colours, text size. Settings have an index and a search. Statistics open the list behind every number.

**Search** forgives a typing error. **Languages**: Spanish and Catalan join Italian, English, French, German and Danish; these two were not checked by a native speaker. **For your programs**: a documented API, export as JSON, HTML and Markdown for Obsidian, a printed catalogue, and extensions, which describe a catalogue, a format, a theme or a language and never run code.

Not tried on the real thing: Kobo, Kindle, a mail provider, Jellyfin and Mastodon were tested only against stand-ins. If something does not work with yours, open an issue.

### New in 0.4.0

**On the phones at home.** Turn it on in the settings, point a phone at the QR code, and the library opens in its browser, with nothing to install. Whoever comes in can only look, and does not see private notes, prices or who has a book; you choose which devices can also add and make changes. It is off until you turn it on, works while the program is open, and is meant for the network of your home: the data travel unencrypted.

**The camera reads the codes**, wherever a code can be typed. Without a camera, a photograph of the code will do.

**Each copy on its own**: place, state, code, label and note for every copy of the same item. A loan says which one left.

**Collections**: lists made by hand, in your order, and series with the volumes that are missing.

**Archives**, as in Pinakes on the web: letters, photographs and papers described from the fonds down to the item, with the people, places and activities they speak of, and their files. MARCXML, EAD3, EAC-CPF, METS, RiC-O and Dublin Core come in and go out.

On a slow start the cursor no longer jumps back to the title while you are writing in another field.

### Also new since 0.2.0

Version 0.3.0 was never published: what it held is here.

**Films and series from TMDB**, with plot, cast, poster and age rating in your language. Without a key they still come from Wikidata, as before. **The votes of others**: IMDb, Rotten Tomatoes and Metacritic on the page of every film, read through OMDb, with the day they were read; films can be sorted by their vote on IMDb. **Links** from an item to its page on IMDb, Rotten Tomatoes, Metacritic, Letterboxd, TMDB, Discogs, MusicBrainz, Open Library and Wikidata: these need no key, and a wrong one is corrected by pasting the right address.

**Discogs in full.** *Import and export* brings in your collection and your wantlist, page by page; it can be stopped and resumed, counts a record you own twice as two copies, and never changes what you wrote here. On the page of a record, a button reads the vote of its owners, how many copies are for sale and the suggested prices, and a price can be set as the value of yours.

**Who is asked.** The settings list every service, say what each group receives, and let you switch any of them off. The keys stay on your computer and never enter a backup.

A library made by an earlier version is updated the first time it opens, after a copy of it has been set aside.

Pinakes Desktop is a personal library for books, records and films, on macOS, Windows and Linux.

- Add by ISBN, barcode, catalogue number or title; the public catalogues fill in the rest.
- Import Excel, OpenDocument, CSV, LibraryThing, Goodreads and StoryGraph files, then complete them from the catalogues.
- Collections, series, single copies and archives.
- Shelves with the order of the books, PDF labels with barcode, loans, wishes, reading, statistics.
- Export to Pinakes on the web, with personal data.
- Italian, English, French, German, Danish, Spanish and Catalan.

The installers are not signed with a paid certificate: on macOS use *System Settings → Privacy & Security → Open Anyway*, on Windows *More info → Run anyway*.
