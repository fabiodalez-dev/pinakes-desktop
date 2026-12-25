# The library as Markdown notes

*Import and export → Export → Notes for Obsidian and the like (Markdown)* writes one file for each item in a folder of your choice, with its cover beside it as `pinakes-<number>.jpg`.

```markdown
---
pinakes: "7-20261225161644"
titolo: "Il nome della rosa"
autori: ["Umberto Eco"]
anno: 1980
voto: 5
tags: [medieval]
---
<!-- pinakes:inizio · … -->

![](pinakes-7.jpg)

# Il nome della rosa

<!-- pinakes:fine -->

Whatever I write here stays.
```

## What belongs to whom

- Of the header, these keys belong to the program and are written again each time: `pinakes`, `titolo`, `sottotitolo`, `autori`, `traduttori`, `illustratori`, `curatori`, `coloristi`, `editori`, `anno`, `tipo`, `isbn`, `ean`, `lingua`, `pagine`, `durata`, `genere`, `collane`, `raccolte`, `posizione`, `copie`, `parole_chiave`, `stato`, `voto`, `iniziato`, `finito`, `preferito`, `desiderio`, `aggiunto`, `copertina`. Every other key stays, with its lines, `tags` and `aliases` among them. The keys are the same in every language, so that a query keeps working.
- Of the text, what stands between the two marks belongs to the program: description, tracks, review, private comment, readings, quotations and notes. What is above and below stays. If the marks are taken away the text is left alone, and only the header is updated.
- `pinakes` says which item a file is about. Files can be renamed and moved to folders inside the chosen one: they are found by it. Folders whose name begins with a dot are not looked into, and links are not followed.
- A file with the same name that does not carry the mark is somebody else's: the new one gets the number of the item in its name.
- An item deleted from the library leaves its file where it is. A file that would not change is not written.

Loans are not in the notes.
