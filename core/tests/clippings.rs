//! What was highlighted on a Kindle or on a Kobo comes into the diary of who is reading, once.
mod common;
use common::*;
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const LOOK: &str = "/api/import/clippings/look";
const TAKE: &str = "/api/import/clippings";
/// One entry as a Kindle writes it: the lines end as on Windows.
fn entry(title: &str, meta: &str, words: &str) -> String { format!("{title}\r\n- {meta}\r\n\r\n{words}\r\n==========\r\n") }
/// The file of a Kindle, which begins with the mark of its alphabet.
fn kindle(dir: &Path, entries: &[String]) -> PathBuf {
    let p = dir.join("My Clippings.txt");
    std::fs::write(&p, format!("\u{feff}{}", entries.concat())).unwrap();
    p
}
fn look(l: &Lib, p: &Path) -> Value { l.post(LOOK, json!({ "percorso": p })) }
fn book<'a>(v: &'a Value, title: &str) -> &'a Value { v["libri"].as_array().unwrap().iter().find(|b| b["titolo"] == title).unwrap_or_else(|| panic!("{title} is not in {v}")) }
/// Every book goes where the preview proposes; the others stay out.
fn proposed(v: &Value) -> Value {
    let picks: Map<String, Value> = v["libri"].as_array().unwrap().iter().filter(|b| b["scheda"].is_object()).map(|b| (b["chiave"].as_str().unwrap().to_string(), json!({ "scheda": b["scheda"]["id"] }))).collect();
    json!({ "fonte": v["fonte"], "scelte": picks })
}
fn notes(l: &Lib, book: i64) -> Vec<Value> { l.get(&format!("/api/books/{book}/diary"))["appunti"].as_array().unwrap().clone() }
fn note<'a>(all: &'a [Value], words: &str) -> &'a Value { all.iter().find(|n| n["testo"] == words).unwrap_or_else(|| panic!("«{words}» is not in {all:?}")) }
fn today() -> String { chrono::Local::now().format("%Y-%m-%d").to_string() }
const DUNE: &str = "Dune (Dune Chronicles Book 1) (Herbert, Frank)";
fn dune(l: &Lib) -> i64 { l.book(json!({ "titolo": "Dune", "autori": [{ "nome": "Frank Herbert" }] })) }

#[test]
fn a_kindle_file_is_read_whatever_language_the_reader_speaks() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let ids: Vec<i64> = [("Dune", "Frank Herbert"), ("Il nome della rosa", "Umberto Eco"), ("L'Étranger", "Albert Camus"), ("Der Zauberberg", "Thomas Mann"), ("Rayuela", "Julio Cortázar")]
        .iter().map(|(t, a)| l.book(json!({ "titolo": t, "autori": [{ "nome": a }] }))).collect();
    let p = kindle(d.path(), &[
        entry(DUNE, "Your Highlight on page 12 | Location 150-152 | Added on Monday, March 3, 2014 10:15:22 AM", "Fear is the mind-killer."),
        entry(DUNE, "Your Bookmark on page 40 | Location 600 | Added on Tuesday, March 4, 2014 8:01:00 AM", ""),
        entry("Il nome della rosa (Eco, Umberto)", "La tua evidenziazione a pagina 45 | posizione 678-680 | Aggiunto in data sabato 4 gennaio 2020 21:30:15", "Stat rosa pristina nomine."),
        entry("Il nome della rosa (Eco, Umberto)", "Il tuo segnalibro alla posizione 700 | Aggiunto in data sabato 4 gennaio 2020 21:31:00", ""),
        entry("L'Étranger (Albert Camus)", "Votre surlignement sur la page 9 | emplacement 101-103 | Ajouté le dimanche 2 février 2020 08:05:00", "Aujourd'hui, maman est morte."),
        entry("Der Zauberberg (Mann, Thomas)", "Ihre Markierung auf Seite 7 | Position 88-90 | Hinzugefügt am Samstag, 14. März 2020 21:30:15", "Ein einfacher junger Mensch reiste."),
        entry("Rayuela (Julio Cortázar)", "Tu subrayado en la página 33 | posición 500-503 | Añadido el sábado, 5 de diciembre de 2020 21:30:15", "¿Encontraría a la Maga?"),
        entry("Rayuela (Julio Cortázar)", "Tu nota en la posición 900 | Añadido el domingo, 6 de diciembre de 2020 9:00:00", "Volver a leer"),
    ]);
    let v = look(&l, &p);
    assert!(v["tipo"] == "kindle" && v["libri"].as_array().unwrap().len() == 5, "{v}");
    assert!(v["totali"]["segnalibri"] == 2 && v["totali"]["senza_data"] == 0 && v["totali"]["illeggibili"] == 0 && v["totali"]["nuove"] == 6, "{v}");
    for (i, t) in ["Dune (Dune Chronicles Book 1)", "Il nome della rosa", "L'Étranger", "Der Zauberberg", "Rayuela"].iter().enumerate() {
        let b = book(&v, t);
        assert!(b["scheda"]["id"] == ids[i] && b["certezza"] == "titolo_autore" && b["presenti"] == 0, "{b}");
    }
    assert!(book(&v, "Rayuela")["evidenziazioni"] == 1 && book(&v, "Rayuela")["note"] == 1 && book(&v, "Der Zauberberg")["autore"] == "Mann, Thomas", "{v}");
    // nothing is written by looking
    assert!(ids.iter().all(|i| notes(&l, *i).is_empty()));

    let done = l.post(TAKE, proposed(&v));
    assert!(done["aggiunte"] == 6 && done["presenti"] == 0 && done["schede"] == 0, "{done}");
    let n = notes(&l, ids[0]);
    assert!(n.len() == 1 && n[0]["testo"] == "Fear is the mind-killer." && n[0]["citazione"] == 1 && n[0]["da_file"] == 1 && n[0]["pagina"] == "12" && n[0]["quando"] == "2014-03-03", "{n:?}");
    for (i, when, page) in [(1, "2020-01-04", "45"), (2, "2020-02-02", "9"), (3, "2020-03-14", "7")] {
        let n = notes(&l, ids[i]);
        assert!(n.len() == 1 && n[0]["quando"] == when && n[0]["pagina"] == page && n[0]["citazione"] == 1, "{n:?}");
    }
    let n = notes(&l, ids[4]);
    let (quote, alone) = (note(&n, "¿Encontraría a la Maga?"), note(&n, "Volver a leer"));
    assert!(quote["quando"] == "2020-12-05" && quote["pagina"] == "33" && alone["quando"] == "2020-12-06" && alone["citazione"] == 0 && alone["pagina"] == "pos. 900", "a place without a page is said as the reader says it: {n:?}");
}

#[test]
fn a_note_goes_with_its_highlight_and_of_two_wordings_the_longer_stays() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let b = l.book(json!({ "titolo": "Walden", "autori": [{ "nome": "Henry David Thoreau" }] }));
    let t = "Walden (Thoreau, Henry David)";
    let p = kindle(d.path(), &[
        entry(t, "Your Highlight on Location 100-101 | Added on Friday, May 1, 2015 7:00:00 PM", "I went to the woods"),
        // made longer on the reader: the file keeps both
        entry(t, "Your Highlight on Location 100-103 | Added on Friday, May 1, 2015 7:01:00 PM", "I went to the woods because I wished to live deliberately"),
        entry(t, "Your Note on Location 103 | Added on Friday, May 1, 2015 7:02:00 PM", "Why I read this"),
        entry(t, "Your Highlight on Location 100-100 | Added on Saturday, May 2, 2015 7:00:00 PM", "Another sentence of the same place"),
        entry(t, "Your Highlight on Location 300-310 | Added on Saturday, May 2, 2015 7:05:00 PM", " <You have reached the clipping limit for this item>"),
        entry(t, "Your Note on Location 5000 | Added on Sunday, May 3, 2015 7:05:00 PM", "A note alone\r\non two lines"),
        // the first Kindles wrote the end of a place with its last figures only
        entry(t, "Highlight Loc. 1210-12 | Added on Sunday, May 15, 2011, 09:12 PM", "Simplify, simplify."),
        entry(t, "Note Loc. 1212 | Added on Sunday, May 15, 2011, 09:13 PM", "Twice"),
        "A line that is not an entry\r\n==========\r\n".to_string(),
    ]);
    let v = look(&l, &p);
    let k = book(&v, "Walden");
    assert!(k["evidenziazioni"] == 3 && k["note"] == 3 && k["nuove"] == 6 && v["totali"]["doppie"] == 1 && v["totali"]["limite"] == 1 && v["totali"]["illeggibili"] == 1, "{v}");
    l.post(TAKE, proposed(&v));
    let n = notes(&l, b);
    assert!(n.len() == 6 && !n.iter().any(|x| x["testo"] == "I went to the woods"), "{n:?}");
    let (long, with, other, alone, old, twice) = (note(&n, "I went to the woods because I wished to live deliberately"), note(&n, "Why I read this"), note(&n, "Another sentence of the same place"), note(&n, "A note alone\non two lines"), note(&n, "Simplify, simplify."), note(&n, "Twice"));
    assert!(long["citazione"] == 1 && long["pagina"] == "pos. 100" && long["quando"] == "2015-05-01" && other["citazione"] == 1, "{n:?}");
    // the note stands beside what it was written on, and is a note
    assert!(with["citazione"] == 0 && with["da_file"] == 1 && with["pagina"] == "pos. 100" && with["quando"] == "2015-05-01", "{with}");
    assert!(alone["citazione"] == 0 && alone["pagina"] == "pos. 5000" && old["pagina"] == "pos. 1210" && old["quando"] == "2011-05-15" && twice["pagina"] == "pos. 1210", "{n:?}");
}

#[test]
fn a_date_nobody_can_read_becomes_the_day_of_the_import_and_the_preview_says_so() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let b = l.book(json!({ "titolo": "Kokoro", "autori": [{ "nome": "Natsume Sōseki" }] }));
    let t = "Kokoro (Natsume Soseki)";
    let p = kindle(d.path(), &[
        // a language the program does not know: the bars and the numbers are enough for the rest
        entry(t, "Sayfa 3'teki vurgunuz | konum 30-31 | Eklenme tarihi: 3 Ocak 2020 Cuma 21:30:15", "Ben o kişiye her zaman sensei derdim."),
        entry(t, "Sayfa 9'daki yer işaretiniz | konum 90 | Eklenme tarihi: 3 Ocak 2020 Cuma 21:40:00", ""),
        entry(t, "5ページ|位置No. 50-52 |作成日: 2020年1月4日土曜日 21:30:15", "私はその人を常に先生と呼んでいた。"),
        entry(t, "Your Highlight on page 7 | Location 70-71 | Added on 03/04/2014 10:15", "Day or month first, nobody knows."),
    ]);
    let v = look(&l, &p);
    let k = book(&v, "Kokoro");
    assert!(k["evidenziazioni"] == 3 && k["senza_data"] == 2 && v["totali"]["senza_data"] == 2 && v["totali"]["segnalibri"] == 1 && k["certezza"] == "titolo_autore", "{v}");
    l.post(TAKE, proposed(&v));
    let n = notes(&l, b);
    let (tr, ja, en) = (note(&n, "Ben o kişiye her zaman sensei derdim."), note(&n, "私はその人を常に先生と呼んでいた。"), note(&n, "Day or month first, nobody knows."));
    assert!(tr["quando"] == today() && tr["pagina"] == "3" && ja["quando"] == "2020-01-04" && ja["pagina"] == "5" && en["quando"] == today() && en["pagina"] == "7", "{n:?}");
}

#[test]
fn the_same_file_twice_adds_nothing_and_an_import_can_be_undone() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let b = dune(&l);
    l.post(&format!("/api/books/{b}/notes"), json!({ "testo": "Written by hand" }));
    let p = kindle(d.path(), &[
        entry(DUNE, "Your Highlight on page 12 | Location 150-152 | Added on Monday, March 3, 2014 10:15:22 AM", "Fear is the mind-killer."),
        entry(DUNE, "Your Highlight on page 14 | Location 180-181 | Added on Monday, March 3, 2014 10:20:00 AM", "A beginning is a very delicate time."),
        entry("Solaris (Lem, Stanisław)", "Your Highlight on Location 10-11 | Added on Monday, March 3, 2014 11:00:00 AM", "We have no need of other worlds."),
    ]);
    let v = look(&l, &p);
    let solaris = book(&v, "Solaris");
    assert!(solaris["scheda"].is_null() && solaris["certezza"].is_null() && solaris["candidate"] == json!([]) && solaris["autore"] == "Lem, Stanisław", "a book nobody has stays out until somebody says where it goes: {v}");
    // as proposed, the book without a record is left out
    let mut picks = proposed(&v);
    assert_eq!(l.post(TAKE, json!({ "fonte": v["fonte"], "scelte": {} }))["aggiunte"], 0);
    // one book goes into its record, the other becomes a new one
    picks["scelte"][solaris["chiave"].as_str().unwrap()] = json!({ "nuova": true });
    let done = l.post(TAKE, picks);
    assert!(done["aggiunte"] == 3 && done["schede"] == 1 && done["annulla"]["appunti"].as_array().unwrap().len() == 3 && done["annulla"]["libri"].as_array().unwrap().len() == 1, "{done}");
    let new = done["annulla"]["libri"][0].as_i64().unwrap();
    let s = l.get(&format!("/api/books/{new}"));
    assert!(s["titolo"] == "Solaris" && s["autori"][0]["nome"] == "Stanisław Lem" && notes(&l, new).len() == 1, "{s}");
    // again: everything is here already, and the book is found where its highlights went
    let again = look(&l, &p);
    assert!(book(&again, "Dune (Dune Chronicles Book 1)")["nuove"] == 0 && book(&again, "Dune (Dune Chronicles Book 1)")["presenti"] == 2 && again["totali"]["nuove"] == 0 && again["totali"]["presenti"] == 3, "{again}");
    l.put(&format!("/api/books/{new}"), json!({ "titolo": "Solaris, il romanzo" }));
    let again = look(&l, &p);
    assert!(book(&again, "Solaris")["scheda"]["id"] == new && book(&again, "Solaris")["certezza"] == "gia", "{again}");
    let twice = l.post(TAKE, proposed(&again));
    assert!(twice["aggiunte"] == 0 && twice["presenti"] == 3 && twice["annulla"]["appunti"] == json!([]) && notes(&l, b).len() == 3, "{twice}");
    // undone: what came in goes, what was written by hand stays, the record that was made goes to the trash
    let undone = l.post("/api/import/clippings/undo", done["annulla"].clone());
    assert!(undone["tolte"] == 3 && undone["schede"] == 1, "{undone}");
    let left = notes(&l, b);
    assert!(left.len() == 1 && left[0]["testo"] == "Written by hand", "{left:?}");
    assert_eq!(l.no("GET", &format!("/api/books/{new}"), Value::Null).0, 404);
    assert_eq!(l.post("/api/import/clippings/undo", done["annulla"].clone())["tolte"], 0);
    // and it can all come in again
    assert_eq!(look(&l, &p)["totali"]["nuove"], 3);
}

#[test]
fn an_undo_touches_only_what_an_import_brought() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let b = dune(&l);
    let mine = l.post(&format!("/api/books/{b}/notes"), json!({ "testo": "Written by hand" }))["id"].clone();
    let p = kindle(d.path(), &[entry(DUNE, "Your Highlight on Location 150-152 | Added on Monday, March 3, 2014 10:15:22 AM", "Fear is the mind-killer.")]);
    let done = l.post(TAKE, proposed(&look(&l, &p)));
    // a list somebody made up: a note written by hand, and a record that holds something
    let undone = l.post("/api/import/clippings/undo", json!({ "appunti": [mine], "libri": [b] }));
    assert!(undone["tolte"] == 0 && undone["schede"] == 0 && notes(&l, b).len() == 2 && l.get(&format!("/api/books/{b}"))["titolo"] == "Dune", "{undone}");
    // what another person of the house brought is theirs to undo
    let anna = l.post("/api/readers", json!({ "nome": "Anna" }))["id"].as_i64().unwrap();
    l.put("/api/readers/now", json!({ "id": anna }));
    assert_eq!(l.post("/api/import/clippings/undo", done["annulla"].clone())["tolte"], 0);
    l.put("/api/readers/now", json!({ "id": null }));
    assert_eq!(notes(&l, b).len(), 2);
}

#[test]
fn two_records_that_fit_are_never_chosen_between() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let one = dune(&l);
    let two = l.book(json!({ "titolo": "Dune", "autori": [{ "nome": "Herbert, Frank" }], "anno_pubblicazione": 1984 }));
    // the same title by somebody else is another book: it is shown, never taken
    let poems = l.book(json!({ "titolo": "Poesie", "autori": [{ "nome": "Eugenio Montale" }] }));
    // a title alone, or a title that goes on, is a guess: said as one
    let alone = l.book(json!({ "titolo": "Sapiens", "autori": [{ "nome": "Yuval Noah Harari" }] }));
    let bare = l.book(json!({ "titolo": "Lessico famigliare" }));
    let p = kindle(d.path(), &[
        entry(DUNE, "Your Highlight on Location 150-152 | Added on Monday, March 3, 2014 10:15:22 AM", "Fear is the mind-killer."),
        entry("Poesie (Leopardi, Giacomo)", "La tua evidenziazione alla posizione 20-21 | Aggiunto in data sabato 4 gennaio 2020 21:30:15", "Sempre caro mi fu quest'ermo colle"),
        entry("Sapiens: A Brief History of Humankind (Harari, Yuval Noah)", "Your Highlight on Location 30-31 | Added on Monday, March 3, 2014 10:15:22 AM", "History began when humans invented gods."),
        entry("Lessico famigliare (Italian Edition) (Ginzburg, Natalia)", "La tua evidenziazione alla posizione 40-41 | Aggiunto in data sabato 4 gennaio 2020 21:30:15", "Nella mia casa paterna"),
    ]);
    let v = look(&l, &p);
    let k = book(&v, "Dune (Dune Chronicles Book 1)");
    let ids = |b: &Value| b["candidate"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect::<Vec<_>>();
    assert!(k["scheda"].is_null() && k["certezza"].is_null() && ids(k) == [one, two], "{k}");
    let other = book(&v, "Poesie");
    assert!(other["scheda"].is_null() && ids(other) == [poems], "{other}");
    assert!(book(&v, "Sapiens: A Brief History of Humankind")["scheda"]["id"] == alone && book(&v, "Sapiens: A Brief History of Humankind")["certezza"] == "da_controllare", "{v}");
    assert!(book(&v, "Lessico famigliare (Italian Edition)")["scheda"]["id"] == bare && book(&v, "Lessico famigliare (Italian Edition)")["certezza"] == "da_controllare", "{v}");
    // taken as proposed, the two that nobody chose stay out
    let done = l.post(TAKE, proposed(&v));
    assert!(done["aggiunte"] == 2 && done["saltati"] == 2 && notes(&l, one).is_empty() && notes(&l, two).is_empty() && notes(&l, poems).is_empty(), "{done}");
    // chosen by hand, it goes where it was sent
    let done = l.post(TAKE, json!({ "fonte": v["fonte"], "scelte": { k["chiave"].as_str().unwrap(): { "scheda": two } } }));
    assert!(done["aggiunte"] == 1 && notes(&l, two).len() == 1 && notes(&l, one).is_empty(), "{done}");
    let again = look(&l, &p);
    assert!(book(&again, "Dune (Dune Chronicles Book 1)")["scheda"]["id"] == two && book(&again, "Dune (Dune Chronicles Book 1)")["certezza"] == "gia", "{again}");
    // a record that is not there is said, and nothing of the file comes in
    assert_eq!(l.no("POST", TAKE, json!({ "fonte": v["fonte"], "scelte": { other["chiave"].as_str().unwrap(): { "scheda": 999_999 } } })).0, 404);
    assert!(notes(&l, poems).is_empty());
}

/// The database of a Kobo with the tables and the columns that the programs reading it describe. No reader made this one.
fn kobo(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir.join(".kobo")).unwrap();
    let p = dir.join(".kobo/KoboReader.sqlite");
    let c = Connection::open(&p).unwrap();
    c.execute_batch(r#"
        CREATE TABLE content (ContentID TEXT NOT NULL, ContentType TEXT NOT NULL, MimeType TEXT NOT NULL, BookID TEXT, BookTitle TEXT, ImageId TEXT, Title TEXT COLLATE NOCASE, Attribution TEXT COLLATE NOCASE,
            Description TEXT, DateCreated TEXT, ISBN TEXT, ___PercentRead INTEGER, PRIMARY KEY (ContentID));
        CREATE TABLE Bookmark (BookmarkID TEXT NOT NULL, VolumeID TEXT NOT NULL, ContentID TEXT NOT NULL, StartContainerPath TEXT NOT NULL, StartContainerChildIndex INTEGER NOT NULL, StartOffset INTEGER NOT NULL,
            EndContainerPath TEXT NOT NULL, EndContainerChildIndex INTEGER NOT NULL, EndOffset INTEGER NOT NULL, Text TEXT, Annotation TEXT, ExtraAnnotationData BLOB, DateCreated TEXT, ChapterProgress REAL NOT NULL DEFAULT 0,
            Hidden BOOL NOT NULL DEFAULT 0, Version TEXT, DateModified TEXT, Creator TEXT, UUID TEXT, UserID TEXT, SyncTime TEXT, Published BIT DEFAULT false, ContextString TEXT, Type TEXT, PRIMARY KEY (BookmarkID));
        INSERT INTO content (ContentID, ContentType, MimeType, Title, Attribution, ISBN) VALUES
            ('a3a06c7c-5e0e-4b3f-9d2c-000000000001', '6', 'application/x-kobo-epub+zip', 'Le città invisibili', 'Italo Calvino', '978-88-06-21935-2'),
            ('a3a06c7c-5e0e-4b3f-9d2c-000000000001!OEBPS!c1.xhtml', '9', 'application/xhtml+xml', 'Le città e la memoria', NULL, NULL),
            ('file:///mnt/onboard/Thoreau/Walden.epub', '6', 'application/epub+zip', 'Walden', 'Henry David Thoreau', NULL);
    "#).unwrap();
    let (city, walden) = ("a3a06c7c-5e0e-4b3f-9d2c-000000000001", "file:///mnt/onboard/Thoreau/Walden.epub");
    let mut put = c.prepare("INSERT INTO Bookmark (BookmarkID, VolumeID, ContentID, StartContainerPath, StartContainerChildIndex, StartOffset, EndContainerPath, EndContainerChildIndex, EndOffset, Text, Annotation, DateCreated, Hidden, Type) VALUES (?1, ?2, ?2 || ?3, ?4, 0, ?5, ?4, 0, ?5 + 30, ?6, ?7, ?8, ?9, ?10)").unwrap();
    type Row<'a> = (&'a str, &'a str, &'a str, i64, Option<&'a str>, Option<&'a str>, &'a str, &'a str, &'a str);
    let rows: [Row; 7] = [
        ("b1", city, "!OEBPS!c1.xhtml", 10, Some("Le città come i sogni sono costruite di desideri e di paure."), None, "2021-05-04T10:11:12.000", "false", "highlight"),
        ("b2", city, "!OEBPS!c1.xhtml", 90, Some("D'una città non godi le sette o le settantasette meraviglie."), Some("Da citare"), "2021-05-05T08:00:00Z", "false", "note"),
        ("b3", city, "!OEBPS!c2.xhtml", 0, None, None, "2021-05-06T08:00:00Z", "false", "dogear"),
        ("b4", walden, "#(3)OEBPS/ch01.xhtml", 5, Some("I went to the woods because I wished to live deliberately."), Some(""), "", "false", "highlight"),
        // thrown away on the reader, and still in its database
        ("b5", city, "!OEBPS!c1.xhtml", 200, Some("Deleted on the reader"), None, "2021-05-07T08:00:00Z", "true", "highlight"),
        // a book the reader no longer has: its name is that of its file
        ("b6", "file:///mnt/onboard/Senza%20scheda.epub", "#(1)c.xhtml", 1, Some("Of a book that is gone."), None, "2021-05-08T08:00:00Z", "false", "highlight"),
        ("b7", walden, "#(4)OEBPS/ch02.xhtml", 7, None, Some("A note on nothing"), "2021-05-09T08:00:00Z", "false", "note"),
    ];
    for r in rows { put.execute(rusqlite::params![r.0, r.1, r.2, "span#kobo.1.1", r.3, r.4, r.5, r.6, r.7, r.8]).unwrap(); }
    p
}

#[test]
fn the_database_of_a_kobo_is_read_and_left_as_it_was() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    // found by its number: the title here is not the one of the reader
    let city = l.book(json!({ "titolo": "Città invisibili, edizione Einaudi", "isbn13": "9788806219352" }));
    let walden = l.book(json!({ "titolo": "Walden", "autori": [{ "nome": "Thoreau, Henry David" }] }));
    let p = kobo(d.path());
    let before = std::fs::read(&p).unwrap();
    let v = look(&l, &p);
    assert!(v["tipo"] == "kobo" && v["libri"].as_array().unwrap().len() == 3 && v["totali"]["segnalibri"] == 1 && v["totali"]["senza_data"] == 1, "{v}");
    let (a, b, c) = (book(&v, "Le città invisibili"), book(&v, "Walden"), book(&v, "Senza scheda"));
    assert!(a["scheda"]["id"] == city && a["certezza"] == "isbn" && a["evidenziazioni"] == 2 && a["note"] == 1 && a["autore"] == "Italo Calvino" && a["isbn"] == "9788806219352", "{a}");
    assert!(b["scheda"]["id"] == walden && b["certezza"] == "titolo_autore" && b["evidenziazioni"] == 1 && b["note"] == 1 && b["senza_data"] == 1 && c["scheda"].is_null(), "{v}");
    let done = l.post(TAKE, proposed(&v));
    assert!(done["aggiunte"] == 5 && done["saltati"] == 1, "{done}");
    let n = notes(&l, city);
    let (first, second, said) = (note(&n, "Le città come i sogni sono costruite di desideri e di paure."), note(&n, "D'una città non godi le sette o le settantasette meraviglie."), note(&n, "Da citare"));
    assert!(n.len() == 3 && first["quando"] == "2021-05-04" && first["citazione"] == 1 && first["pagina"].is_null() && second["quando"] == "2021-05-05" && said["citazione"] == 0 && said["da_file"] == 1, "{n:?}");
    let n = notes(&l, walden);
    assert!(n.len() == 2 && note(&n, "I went to the woods because I wished to live deliberately.")["quando"] == today() && note(&n, "A note on nothing")["citazione"] == 0, "{n:?}");
    assert_eq!(look(&l, &p)["totali"]["nuove"], 1, "only the book that was left out is still to come");
    // the file of the reader is as it was, with nothing beside it, and nothing is left in the library
    let beside: Vec<String> = std::fs::read_dir(p.parent().unwrap()).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(std::fs::read(&p).unwrap() == before && beside == ["KoboReader.sqlite"], "{beside:?}");
    let left: Vec<String> = std::fs::read_dir(l.1.join("digitali")).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(left.is_empty(), "{left:?}");

    // a reader that writes ahead of its database is read all the same, once it has put everything in it
    let c = Connection::open(&p).unwrap();
    let mode: String = c.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0)).unwrap();
    c.execute("UPDATE Bookmark SET Hidden = 'true' WHERE BookmarkID = 'b6'", []).unwrap();
    drop(c);
    assert_eq!(mode, "wal");
    let v = look(&l, &p);
    assert!(v["libri"].as_array().unwrap().len() == 2 && v["totali"]["nuove"] == 0, "{v}");
    assert!(std::fs::read_dir(l.1.join("digitali")).unwrap().next().is_none());
    // while the reader is still writing, nothing is read
    std::fs::write(p.with_file_name("KoboReader.sqlite-wal"), b"not empty").unwrap();
    assert_eq!(l.no("POST", LOOK, json!({ "percorso": p })).0, 409);
}

#[test]
fn a_file_that_is_not_what_it_says_is_refused_without_harm() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let odd = |name: &str, make: &dyn Fn(&Connection)| { let p = d.path().join(name); make(&Connection::open(&p).unwrap()); l.no("POST", LOOK, json!({ "percorso": p })) };
    // a database of something else, and one whose tables are questions made to look like tables
    assert_eq!(odd("altro.sqlite", &|c| c.execute_batch("CREATE TABLE libri (id INTEGER)").unwrap()).0, 422);
    assert_eq!(odd("finto.sqlite", &|c| c.execute_batch("CREATE TABLE t (VolumeID, Text, ContentID, Title); CREATE VIEW Bookmark AS SELECT * FROM t; CREATE VIEW content AS SELECT * FROM t").unwrap()).0, 422);
    // what is in the columns is not what the reader would write
    let p = d.path().join("strano.sqlite");
    let c = Connection::open(&p).unwrap();
    c.execute_batch("CREATE TABLE content (ContentID TEXT, Title TEXT); CREATE TABLE Bookmark (BookmarkID, VolumeID, ContentID, Text, Annotation, DateCreated);
        INSERT INTO content VALUES ('v', 'Strano');
        INSERT INTO Bookmark VALUES (1, 'v', 2, x'00ff00', NULL, 20210504), (2, 'v', NULL, 7, 8, 'yesterday'), ('3', 'v', 'v!x', NULL, NULL, NULL);").unwrap();
    c.execute("INSERT INTO Bookmark VALUES ('4', 'v', 'v!y', ?, NULL, '2021-13-45T00:00:00')", ["lungo ".repeat(400_000)]).unwrap();
    drop(c);
    let v = look(&l, &p);
    let b = book(&v, "Strano");
    assert!(b["evidenziazioni"] == 2 && b["note"] == 1 && b["senza_data"] == 3 && v["totali"]["segnalibri"] == 2, "{v}");
    let new = l.post(TAKE, json!({ "fonte": v["fonte"], "scelte": { b["chiave"].as_str().unwrap(): { "nuova": true } } }));
    let n = notes(&l, new["annulla"]["libri"][0].as_i64().unwrap());
    assert!(n.len() == 3 && n.iter().all(|x| x["testo"].as_str().unwrap().chars().count() <= 10_000), "a highlight is as long as one of the program may be");
    // neither a database nor a file of highlights
    for (name, bytes) in [("My Clippings.txt", &b"Only some words\r\nand others\r\n"[..]), ("vuoto.txt", b""), ("a.sqlite", b"SQLite format 3\0 and then nothing that a database has")] {
        let p = d.path().join(name);
        std::fs::write(&p, bytes).unwrap();
        assert_eq!(l.no("POST", LOOK, json!({ "percorso": p })).0, 422, "{name}");
    }
    assert_eq!(l.no("POST", LOOK, json!({ "percorso": d.path().join("manca.txt") })).0, 404);
    assert_eq!(l.no("POST", LOOK, json!({ "percorso": "My Clippings.txt" })).0, 404);
    assert_eq!(l.no("POST", TAKE, json!({ "fonte": { "arrivo": "0".repeat(32) }, "scelte": {} })).0, 404);
}

#[test]
fn a_file_sent_from_the_window_is_read_and_thrown_away_when_it_has_come_in() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let b = dune(&l);
    let p = kindle(d.path(), &[entry(DUNE, "Your Highlight on Location 150-152 | Added on Monday, March 3, 2014 10:15:22 AM", "Fear is the mind-killer.")]);
    let parts = || std::fs::read_dir(l.1.join("digitali")).unwrap().count();
    let send = |bytes: &[u8]| { let t = l.post("/api/digital/arrivals", Value::Null)["id"].as_str().unwrap().to_string(); assert_eq!(l.send(&format!("/api/digital/arrivals/{t}?da=0"), bytes).0, 200); t };
    let t = send(&std::fs::read(&p).unwrap());
    let v = l.post(LOOK, json!({ "arrivo": t, "nome": "My Clippings.txt" }));
    assert!(v["fonte"]["arrivo"] == t.as_str() && v["nome"] == "My Clippings.txt" && v["totali"]["nuove"] == 1 && parts() == 1, "{v}");
    assert_eq!(l.post(TAKE, proposed(&v))["aggiunte"], 1);
    assert!(notes(&l, b).len() == 1 && parts() == 0, "the file has done its work");
    // a Kobo sent the same way, and a file that is neither: what is of no use does not stay
    let t = send(&std::fs::read(kobo(d.path())).unwrap());
    let v = l.post(LOOK, json!({ "arrivo": t, "nome": "KoboReader.sqlite" }));
    assert!(v["tipo"] == "kobo" && v["libri"].as_array().unwrap().len() == 3 && parts() == 1, "{v}");
    l.del(&format!("/api/digital/arrivals/{t}"));
    let t = send(b"nothing of a reader");
    assert!(l.no("POST", LOOK, json!({ "arrivo": t, "nome": "x.txt" })).0 == 422 && parts() == 0);
}

#[test]
fn each_person_takes_their_highlights_into_their_own_diary() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let b = dune(&l);
    let p = kindle(d.path(), &[entry(DUNE, "Your Highlight on Location 150-152 | Added on Monday, March 3, 2014 10:15:22 AM", "Fear is the mind-killer.")]);
    let anna = l.post("/api/readers", json!({ "nome": "Anna" }))["id"].as_i64().unwrap();
    l.put("/api/readers/now", json!({ "id": anna }));
    assert_eq!(l.post(TAKE, proposed(&look(&l, &p)))["aggiunte"], 1);
    assert!(notes(&l, b).len() == 1 && look(&l, &p)["totali"]["nuove"] == 0);
    l.put("/api/readers/now", json!({ "id": null }));
    assert!(notes(&l, b).is_empty(), "what Anna took is in her diary");
    let v = look(&l, &p);
    assert_eq!(v["totali"]["nuove"], 1, "and whoever keeps the library has not taken it yet");
    assert_eq!(l.post(TAKE, proposed(&v))["aggiunte"], 1);
    assert_eq!(notes(&l, b).len(), 1);
}

#[test]
fn a_reader_on_the_cable_offers_what_was_highlighted_on_it() {
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("PINAKES_DISKS", d.path());
    for f in ["Kindle/documents", "Kindle/system", "Vuoto/documents", "Vuoto/system", "Altro/documents"] { std::fs::create_dir_all(d.path().join(f)).unwrap(); }
    kindle(&d.path().join("Kindle/documents"), &[entry(DUNE, "Your Highlight on Location 150-152 | Added on Monday, March 3, 2014 10:15:22 AM", "Fear is the mind-killer.")]);
    kindle(&d.path().join("Altro/documents"), &[entry(DUNE, "Your Highlight on Location 1-2 | Added on Monday, March 3, 2014 10:15:22 AM", "Not a Kindle.")]);
    kobo(&d.path().join("KOBOeReader"));
    let l = lib();
    let s = l.get(TAKE);
    let mut names: Vec<&str> = s["lettori"].as_array().unwrap().iter().map(|r| r["nome"].as_str().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["Kindle", "Kobo"], "a Kindle with nothing highlighted and a disk that is not a reader offer nothing: {s}");
    for r in s["lettori"].as_array().unwrap() {
        let v = l.post(LOOK, json!({ "lettore": r["id"] }));
        assert!(v["fonte"]["lettore"] == r["id"] && v["tipo"] == r["nome"].as_str().unwrap().to_lowercase().as_str() && v["totali"]["nuove"].as_i64() >= Some(1), "{v}");
        assert!(l.post(TAKE, json!({ "fonte": v["fonte"], "scelte": {} }))["aggiunte"] == 0);
    }
    assert_eq!(l.no("POST", LOOK, json!({ "lettore": "cavo:/nessuno" })).0, 409);
}

#[test]
fn two_records_with_the_same_highlight_become_one() {
    let (l, d) = (lib(), tempfile::tempdir().unwrap());
    let one = dune(&l);
    let p = kindle(d.path(), &[entry(DUNE, "Your Highlight on Location 150-152 | Added on Monday, March 3, 2014 10:15:22 AM", "Fear is the mind-killer.")]);
    l.post(TAKE, proposed(&look(&l, &p)));
    // thrown away, the record no longer holds what came in: the file brings it again, into another
    l.del(&format!("/api/books/{one}"));
    let two = l.book(json!({ "titolo": "Dune", "autori": [{ "nome": "Frank Herbert" }], "anno_pubblicazione": 1965 }));
    let v = look(&l, &p);
    assert!(v["totali"]["nuove"] == 1 && book(&v, "Dune (Dune Chronicles Book 1)")["scheda"]["id"] == two, "{v}");
    l.post(TAKE, proposed(&v));
    l.post(&format!("/api/books/{one}/restore"), json!({}));
    l.post("/api/books/merge", json!({ "tieni": one, "altri": [two] }));
    assert_eq!(notes(&l, one).len(), 2, "nothing of a diary is lost by putting two records together");
    assert_eq!(look(&l, &p)["totali"]["nuove"], 0);
}

#[test]
fn a_library_of_before_has_the_column_too() {
    // what was written by hand in a library of version 9 has no origin, and the same highlight still cannot come in twice
    let d = tempfile::tempdir().unwrap();
    std::fs::copy(fixtures().join("library-schema-9.db"), d.path().join("biblioteca.db")).unwrap();
    let app = pinakes_core::App::open(d.path()).unwrap();
    let c = app.db();
    assert_eq!(c.query_row("SELECT count(*) FROM pragma_table_info('appunti') WHERE name = 'origine'", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    assert_eq!(c.query_row("SELECT count(*) FROM main.appunti WHERE origine IS NOT NULL", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    assert_eq!(c.query_row("SELECT count(*) FROM main.sqlite_master WHERE name = 'appunti_origine'", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
}
