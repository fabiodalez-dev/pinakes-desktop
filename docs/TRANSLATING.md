# Translating Pinakes Desktop

The program is written in Italian and translated in one file for each language, `ui/i18n/<code>.json`: on the left the Italian sentence, on the right the same sentence in that language. A text editor is enough to translate; Node is needed for the check, and Rust only to see the result in the application.

## A language that is not there yet

1. `node tools/translations.mjs pt --fill` makes `ui/i18n/pt.json` with every sentence and an empty translation beside it. The code is the one of ISO 639: `pt`, `nl`, `ar`.
2. Translate. An empty sentence appears in Italian, so the file can be tried when it is half done.
3. `node tools/translations.mjs pt` lists what is still missing, with the English beside, and the sentences whose blanks do not match.

The language then needs its name in these places. `node --test e2e/i18n.test.mjs` fails until they agree:

- `LANGS` in `ui/js/lib.js` and `LANGS` in `core/src/words.rs`, in the same order;
- `sheet` in `core/src/words.rs`, beside the others;
- `core/data/genres.json`, the genres a new library starts with, and `core/data/genres_more.json`, the groups that can be added: there the order of the languages is the one of `tongue` in `core/src/catalog.rs`;
- `app/lang/<code>.strings` and its line in `app/tauri.conf.json`: what macOS asks before the camera and the home network.

`words` in `core/src/loans.rs` holds the few words of the receipt and of the calendar, `day` and `money` in `core/src/words.rs` the way dates and amounts are written, `tongue` in `core/src/tmdb.rs` the language asked to TMDB. A language that is not named there gets the ones of the default.

## A language that is there

`node tools/translations.mjs` says how many sentences each language lacks. After a change in the program `--fill` adds the new sentences, empty, and takes out the ones nobody uses any more; what is already translated is not touched.

## How the sentences are

- What is between braces is filled in by the program: `{n}`, `{t}`, `{d}`. Keep each of them, in the place the language wants it.
- The program never speaks of itself in the first person and is never chatty: "The full copy is saved there; the last four stay available." Whoever reads may be addressed informally. Only a message sent to somebody else, such as the reminder of a loan, speaks as the person who sends it.
- A button says what it does, with the verb the language uses for commands. Labels stay short: many stand in a narrow column.
- Quotation marks, apostrophes and spaces before punctuation are the ones of the language.
- One word for each thing, always the same: *collana* is a series, *raccolta* a list the person puts together, *collezione* the whole of what is owned, *testata* a periodical, *fascicolo* one of its issues, *scheda* the record of an item, *copia* one of its copies.

## Right to left

Arabic, Hebrew, Persian and the others written from right to left turn the page by themselves: the style sheet says *start* and *end* instead of left and right, and the arrows, of the page and of the keyboard, change side. New rules must do the same (`margin-inline-start`, `inset-inline-end`, `text-align:start`); what cannot be said that way goes with the `[dir=rtl]` rules at the end of `ui/app.css`. Covers keep their side: they are pictures of real objects.
