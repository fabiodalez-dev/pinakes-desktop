Pinakes Desktop 0.7.0 makes the library faster to reach and safer to change, tells you what needs attention, and adds the tools a home library was missing: moving house, budget, works and editions, a habit of reading.

**Before opening an existing library**, keep a backup. This version upgrades the library file and sets a copy aside first. Earlier versions cannot open an upgraded library.

**Updating from 0.6.** Open Settings, check for updates, then choose Install and restart. Pinakes verifies the download and backs up the library database before installation.

**One key to go anywhere.** Cmd+K, or Ctrl+K on Windows and Linux, finds pages, items and things to do. Cmd+Z or Ctrl+Z takes back the last thing done, the last twenty are listed, and `?` shows the keys of the page you are on.

**What needs attention.** A bell collects loans, things to give back, bookings, subscriptions, missing issues, late orders, a copy that failed and the reading of the day. You can have the same as notifications of your system.

**Copies you can trust.** Each copy is read back after it is made. A full backup can be sealed with a password in the [age](https://age-encryption.org) format, which other programs open too. The password of the weekly sealed copies is kept in the library file, so that they can be made without asking: whoever has that file has the password.

**The history of an item.** Every change field by field, with what there was before; one field or a whole operation is put back with a click.

**Moving house.** Numbered and labelled boxes, filled by reading codes or a whole shelf at a time, and emptied in the right place on arrival. Shelves can say how much room is left.

**Works and editions.** Adding a title says if you already own or have read it in another edition. Follow an author or a series and look at the new titles once a week.

**What leaves, what is ordered, what is spent.** Sold, given, donated or lost items, wishes that are ordered, late or arrived, and a budget for the month and the year.

**Reading.** A goal for the day with a reminder, highlights from Kindle and Kobo as quotations on the right items, and search inside the text of your EPUBs and PDFs. Collections can fill themselves from a set of filters.

**A lock on the window**, with a password. It keeps other people out of the window; it does not encrypt the library file. A forgotten password is taken away with `pinakes-desktop unlock` in a terminal.

**Beside the clock.** An icon, off until you turn it on, with a small window to look up or add a title. The program can stay open behind it and open at login.

**Speed and corrections.** Lists, searches and the shelf are faster on libraries of thousands of items. I corrected the defects found in a full review of the program: among them, two open loans on the same copy, spaces lost in the search of the collection, long forms lost by leaving the page, and digits lost while a page was drawn again after a save.

**On the home network.** Somebody who opens the library from a phone without choosing a name no longer sees when you started and finished a book, nor the page you reached.

**Libraries underneath.** SQLite, the XML reader and the D-Bus library are updated to the versions that close RUSTSEC-2026-0459, RUSTSEC-2026-0194, RUSTSEC-2026-0195 and RUSTSEC-2026-0724.

Not tried on the real thing: the notifications, the icon beside the clock and the opening at login on Windows and Linux, and Google Books with a personal key. If something does not work with yours, open an issue.

The installers are not signed with a paid certificate: on macOS use *System Settings → Privacy & Security → Open Anyway*, on Windows *More info → Run anyway*.
