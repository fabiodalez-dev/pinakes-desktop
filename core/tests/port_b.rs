//! Cases carried over from the PHP tests of Pinakes, second part (docs/TEST-MATRIX.md, PARTIAL, first 75 files).
//! Inputs and expected values are those of the originals, named above each test.
mod common;
use common::*;
use pinakes_core::{catalog, isbn, media, names};
use serde_json::{json, Value};
use std::fmt::Debug;

/// Checks everything, then fails with all that was wrong: one defect must not hide the next.
#[derive(Default)]
struct Seen(Vec<String>);
impl Seen {
    fn same<A: PartialEq<B> + Debug, B: Debug>(&mut self, got: A, want: B, what: &str) {
        if got != want { self.0.push(format!("{what}: got {got:?}, want {want:?}")) }
    }
    fn ok(&mut self, yes: bool, what: &str) { self.same(yes, true, what) }
    fn end(self) { assert!(self.0.is_empty(), "\n{}", self.0.join("\n")) }
}
fn enc(q: &str) -> String { url::form_urlencoded::byte_serialize(q.as_bytes()).collect() }
/// Titles found, in alphabetical order.
fn hits(l: &Lib, q: &str) -> Vec<String> { l.titles(&format!("/api/books?sort=titolo&per=200&q={}", enc(q))) }
fn named(l: &Lib, kind: &str, q: &str) -> Vec<String> {
    l.get(&format!("/api/{kind}?q={}", enc(q)))["items"].as_array().unwrap().iter()
        .map(|x| x[if kind == "shelves" { "scaffale" } else { "nome" }].as_str().unwrap().to_string()).collect()
}
fn new(l: &Lib, kind: &str, b: Value) -> i64 { l.post(&format!("/api/{kind}"), b)["id"].as_i64().unwrap() }
fn at(l: &Lib, id: i64) -> Value { l.get(&format!("/api/books/{id}")) }
fn import(l: &Lib, q: &str, src: &str) -> Value {
    let (s, v) = l.send(&format!("/api/import?esegui=1{q}"), src.as_bytes());
    assert_eq!(s, 200, "{v}");
    v
}
fn counts(r: &Value) -> (i64, i64, usize) { (r["nuovi"].as_i64().unwrap(), r["aggiornati"].as_i64().unwrap(), r["errori"].as_array().unwrap().len()) }
fn people(b: &Value) -> Vec<String> {
    b["autori"].as_array().unwrap().iter().map(|a| format!("{}:{}", a["nome"].as_str().unwrap(), a["ruolo"].as_str().unwrap())).collect()
}
/// The writers and the publisher of a book saved with these names.
fn saved(l: &Lib, author: &str, publisher: &str) -> (Value, Value) {
    let b = at(l, l.book(json!({ "titolo": "Prova", "autori": [{ "nome": author }], "editori": [publisher] })));
    (b["autori"][0]["nome"].clone(), b["editori"][0]["nome"].clone())
}
fn total(l: &Lib) -> i64 { l.get("/api/books")["total"].as_i64().unwrap() }
fn covers(l: &Lib) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(l.1.join("copertine")).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

// ---- codes -----------------------------------------------------------------

// bookclub-isbn-equivalence.unit.php, bookclub-uq-bcbooks-and-isbn-checksum.unit.php
#[test]
fn isbn_equivalence() {
    let mut s = Seen::default();
    let v = |a: Option<&str>, b: Option<&str>| (a.map(String::from), b.map(String::from));
    for i in ["0306406152", "0-306-40615-2", " 0 306 40615 2 ", "9780306406157", "978-0-306-40615-7", " 978 0 306 40615 7 "] {
        s.same(isbn::variants(i), v(Some("0306406152"), Some("9780306406157")), i);
    }
    for i in ["080442957x", "080442957X", "9780804429573"] { s.same(isbn::variants(i), v(Some("080442957X"), Some("9780804429573")), i); }
    s.same(isbn::variants("9791090636071"), v(None, Some("9791090636071")), "979 has no ISBN-10");
    for i in ["0306406153", "9780306406158", "978X0306406157", "0720642442524", "CDP 0306406152", "ISBN 0306406152", "", "1111111111111", "1234567890", "978030640615"] {
        s.same(isbn::variants(i), v(None, None), i);
    }
    s.end()
}

// advisory-lock-contract.unit.php
#[test]
fn the_same_code_in_any_field_is_the_same_edition() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Uno", "ean": "9780306406157" }));
    assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "Due", "isbn13": "9780306406157" })).0, 409);
    l.book(json!({ "titolo": "Tre", "isbn10": "080442957x" }));
    for x in ["080442957X", "0-8044-2957-X"] { assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "Quattro", "isbn10": x })).0, 409, "{x}"); }
    // one code in common is enough, whatever the other says
    assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "Cinque", "isbn13": "9780804429573", "ean": "5099749534728" })).0, 409);
    assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "Sei", "isbn10": "0306406152" })).0, 409, "the ISBN-10 of a barcode");
    assert_eq!((total(&l), at(&l, a)["titolo"].as_str()), (2, Some("Uno")));
}

// issue-75-issn-series-volumes.spec.js, book-form-comprehensive.spec.js
#[test]
fn issn_year_and_series_mates() {
    let l = lib();
    let mut s = Seen::default();
    for i in ["1234-5678", "1234-567X"] { s.same(&at(&l, l.book(json!({ "titolo": i, "issn": i })))["issn"], &json!(i), i); }
    for i in ["123-4567", "ABCD-EFGH", "1234-56789"] { s.same(l.call("POST", "/api/books", json!({ "titolo": "No", "issn": i })).0, 422, i); }
    s.same(&at(&l, l.book(json!({ "titolo": "Anno", "anno_pubblicazione": "2024" })))["anno_pubblicazione"], &json!(2024), "year");
    s.same(&at(&l, l.book(json!({ "titolo": "Antico", "anno_pubblicazione": -9999 })))["anno_pubblicazione"], &json!(-9999), "before Christ");
    for y in [10000, -10000] { s.same(l.call("POST", "/api/books", json!({ "titolo": "Anno", "anno_pubblicazione": y })).0, 422, &format!("the form takes -9999..9999, not {y}")); }
    for i in 1..=3 { l.book(json!({ "titolo": format!("E2E Series Book {i}"), "collana": "E2E Saga", "numero_serie": i.to_string() })); }
    let c = l.get("/api/series?q=E2E")["items"][0]["id"].clone();
    s.same(l.titles(&format!("/api/books?collana={c}&sort=collana")), ["E2E Series Book 1", "E2E Series Book 2", "E2E Series Book 3"], "mates in order");
    s.end()
}

// ---- saving ----------------------------------------------------------------

// atomic-book-create-356.spec.js, atomic-book-create-356.unit.php, extra-features.spec.js, issue-237-regression.unit.php
#[test]
fn a_book_is_saved_whole_or_not_at_all() {
    let l = lib();
    let (one, three) = (l.book(json!({ "titolo": "Una", "copie_totali": 1 })), l.book(json!({ "titolo": "Tre", "copie_totali": 3 })));
    assert_eq!((at(&l, one)["copie_totali"].as_i64(), at(&l, three)["copie_totali"].as_i64()), (Some(1), Some(3)));
    assert_eq!(at(&l, l.book(json!({ "titolo": "Boh", "copie_totali": "abc" })))["copie_totali"], 1, "not a number: the default");
    assert_eq!(l.put(&format!("/api/books/{one}"), json!({ "copie_totali": 3 }))["copie_totali"], 3);
    // the last thing saved fails: nothing of the rest stays, new names included
    for bad in [json!({ "autori": [{ "nome": "Orfano Uno" }, { "id": 999999999 }] }), json!({ "autori": [{ "nome": "Orfano Uno" }], "editori": ["Orfana", 999999999] }), json!({ "autori": [{ "nome": "Orfano Uno" }], "collana": 999999999 })] {
        let mut b = json!({ "titolo": "Orfano", "collana": "Orfana" });
        b.as_object_mut().unwrap().extend(bad.as_object().unwrap().clone());
        l.no("POST", "/api/books", b.clone());
        l.no("PUT", &format!("/api/books/{one}"), b);
        assert!(hits(&l, "orfan").is_empty() && at(&l, one)["titolo"] == "Una", "{bad}");
        for k in ["authors", "publishers", "series"] { assert!(named(&l, k, "orfan").is_empty(), "{k}: {bad}"); }
    }
}

// atomic-book-create-356.*, home-available-count-288.unit.php, loan-reservation-complete.spec.js
#[test]
fn a_book_has_at_least_one_copy() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Zero", "copie_totali": 0 }));
    // unlike Pinakes: a book of mine is at least one, and one I do not have is a wish
    assert_eq!(at(&l, id)["copie_totali"], 1);
    let wish = l.book(json!({ "titolo": "Zero", "is_desiderata": 1 }));
    assert_eq!((at(&l, wish)["copie_totali"].as_i64(), l.call("POST", "/api/loans", json!({ "libro_id": wish, "persona": "Anna" })).0), (Some(0), 409));
}

// bookclub-publisher-dedup.unit.php, core-entity-hooks-140.unit.php
#[test]
fn a_publisher_is_found_or_created_once() {
    let l = lib();
    let of = |n: &str| at(&l, l.book(json!({ "titolo": "X", "editori": [n] })))["editori"][0]["id"].as_i64().unwrap();
    let a = of("Casa Prova");
    assert_eq!((of("Casa Prova"), named(&l, "publishers", "casa prova").len()), (a, 1));
    let b = of("Altra Casa");
    assert_ne!(a, b);
    // a file from elsewhere can hold the same name twice: the oldest wins
    l.0.db().execute_batch("DROP INDEX IF EXISTS editori_nome").unwrap();
    if l.0.db().execute("INSERT INTO editori (nome) VALUES ('casa prova ')", []).is_ok() { assert_eq!(of("Casa Prova"), a); }
    let id = l.book(json!({ "titolo": "Y", "editori": [b, a] }));
    l.post("/api/publishers/merge", json!({ "tieni": a, "altri": [b] }));
    assert_eq!(at(&l, id)["editori"].as_array().unwrap().iter().map(|e| e["id"].as_i64().unwrap()).collect::<Vec<_>>(), [a]);
    assert_eq!(l.no("GET", &format!("/api/publishers/{b}"), Value::Null).0, 404);
    let alone = new(&l, "publishers", json!({ "nome": "Sola" }));
    l.del(&format!("/api/publishers/{alone}"));
    let shelf = new(&l, "shelves", json!({ "scaffale": "A", "mensola": "1" }));
    let case = l.get(&format!("/api/shelves/{shelf}"))["parent_id"].clone();
    l.del(&format!("/api/shelves/{shelf}"));
    l.del(&format!("/api/shelves/{case}"));
    assert!(named(&l, "shelves", "").is_empty() && named(&l, "publishers", "sola").is_empty());
}

// author-merge-integrity-pr323.unit.php
#[test]
fn merging_authors_keeps_every_credit_once() {
    let l = lib();
    let (p, d) = (new(&l, "authors", json!({ "nome": "Prima Persona" })), new(&l, "authors", json!({ "nome": "Doppia Identita" })));
    let id = l.book(json!({ "titolo": "Libro", "autori": [{ "id": p }, { "id": d, "ruolo": "co-autore" }, { "id": d, "ruolo": "traduttore" }, { "id": p, "ruolo": "traduttore" }] }));
    l.post("/api/authors/merge", json!({ "tieni": p, "altri": [d, p] }));
    let mut roles = people(&at(&l, id));
    roles.sort();
    assert_eq!(roles, ["Prima Persona:principale", "Prima Persona:traduttore"]);
    assert_eq!(l.no("GET", &format!("/api/authors/{d}"), Value::Null).0, 404);
    assert_eq!((hits(&l, "prima persona").len(), hits(&l, "doppia").len()), (1, 0), "found under the name that stays");
    let before = l.get(&format!("/api/authors/{p}"));
    assert!(l.no("POST", "/api/authors/merge", json!({ "tieni": p, "altri": [p, p] })).0 >= 400);
    assert_eq!(before, l.get(&format!("/api/authors/{p}")));
}

// author-merge-integrity-pr323.unit.php: "accepts unordered/de-duplicated ids"
#[test]
fn an_author_named_twice_is_merged_once() {
    let l = lib();
    let (p, d) = (new(&l, "authors", json!({ "nome": "Prima Persona" })), new(&l, "authors", json!({ "nome": "Doppia Identita" })));
    assert_eq!(l.call("POST", "/api/authors/merge", json!({ "tieni": p, "altri": [d, p, d] })).0, 200);
    assert_eq!(named(&l, "authors", ""), ["Prima Persona"]);
}

// book-change-stamp.integration.php
#[test]
fn renaming_marks_the_books_as_changed() {
    let l = lib();
    let mut s = Seen::default();
    let g = new(&l, "genres", json!({ "nome": "Genere prova" }));
    let sub = new(&l, "genres", json!({ "nome": "Sotto prova", "parent_id": g }));
    let mk = |t: &str, g: i64| l.book(json!({ "titolo": t, "autori": [{ "nome": "Vecchio Nome" }], "editori": ["Vecchia Casa"], "genere_id": g }));
    let (live, by_sub, gone, other) = (mk("Vivo", g), mk("Sotto", sub), mk("Archiviato", g), l.book(json!({ "titolo": "Altro", "autori": [{ "nome": "Un Altro" }] })));
    l.del(&format!("/api/books/{gone}"));
    let old = "2001-01-01 00:00:00";
    let moved = || -> Vec<i64> {
        let c = l.0.db();
        let v = catalog::rows(&c, "SELECT id FROM libri WHERE updated_at <> '2001-01-01 00:00:00' ORDER BY id", &[]).unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect();
        c.execute("UPDATE libri SET updated_at = ?", [old]).unwrap();
        v
    };
    moved();
    let (a, e) = (at(&l, live)["autori"][0]["id"].clone(), at(&l, live)["editori"][0]["id"].clone());
    l.put(&format!("/api/authors/{a}"), json!({ "nome": "Nuovo Nome" }));
    s.same(moved(), [live, by_sub], "author");
    l.put(&format!("/api/publishers/{e}"), json!({ "nome": "Nuova Casa" }));
    s.same(moved(), [live, by_sub], "publisher");
    l.put(&format!("/api/genres/{sub}"), json!({ "nome": "Sotto nuovo", "parent_id": g }));
    s.same(moved(), [by_sub], "genre below");
    l.put(&format!("/api/genres/{g}"), json!({ "nome": "Genere nuovo" }));
    s.same(moved(), [live, by_sub], "genre");
    let _ = other;
    s.end()
}

// book-delete-live-queue.unit.php
#[test]
fn a_returned_loan_does_not_hold_a_book() {
    let l = lib();
    let (lent, back, free) = (l.book(json!({ "titolo": "Fuori" })), l.book(json!({ "titolo": "Rientrato" })), l.book(json!({ "titolo": "Libero" })));
    for i in [lent, back] { l.post("/api/loans", json!({ "libro_id": i, "persona": "Anna", "data_prestito": "2026-01-01" })); }
    let x = l.get(&format!("/api/loans?libro={back}"))["items"][0]["id"].clone();
    l.post(&format!("/api/loans/{x}/return"), json!({}));
    assert_eq!(l.no("DELETE", &format!("/api/books/{lent}"), Value::Null).0, 409);
    let r = l.post("/api/books/bulk", json!({ "ids": [back, free], "elimina": true }));
    assert_eq!((r["fatti"].as_i64(), total(&l)), (Some(2), 1));
    let r = l.post("/api/books/bulk", json!({ "ids": [back, free], "elimina": true }));
    assert_eq!(r["fatti"], 0, "already in the trash");
    let r = l.post("/api/books/bulk", json!({ "ids": [lent], "elimina": true }));
    assert!(r["fatti"] == 0 && r["errori"][0]["id"] == lent && total(&l) == 1, "the refusal says which: {r}");
    assert_eq!(l.no("POST", "/api/books/bulk", json!({ "ids": [], "elimina": true })).0, 422);
}

// ---- backup ----------------------------------------------------------------

// backup-partial-restore.unit.php, backup-restore.spec.js
#[test]
fn a_damaged_backup_replaces_nothing() {
    use std::io::{Cursor, Write};
    let (from, l) = (lib(), lib());
    for t in ["Uno", "Due"] { let i = from.book(json!({ "titolo": t })); from.send(&format!("/api/books/{i}/cover"), PNG); }
    let good = from.file("/api/backup");
    let mine = l.book(json!({ "titolo": "Mio" }));
    l.send(&format!("/api/books/{mine}/cover"), PNG);
    let before = covers(&l);
    // the last cover is rotten: everything before it reads well
    let mut bad = good.clone();
    let last = bad.windows(PNG.len()).rposition(|w| w == PNG).unwrap();
    bad[last + PNG.len() - 1] ^= 0xff;
    assert!(l.send("/api/restore", &bad).0 >= 400);
    assert_eq!((l.titles("/api/books"), l.file(&format!("/api/covers/{mine}"))), (vec!["Mio".to_string()], PNG.to_vec()));
    // a library that is no library
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    z.start_file("biblioteca.db", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(b"SQLite format 3\0rotto").unwrap();
    let (s, v) = l.send("/api/restore", &z.finish().unwrap().into_inner());
    assert!(s >= 400 && !v["error"].as_str().unwrap().is_empty(), "{v}");
    assert_eq!(l.titles("/api/books"), ["Mio"]);
    // a good one brings everything
    let two = lib();
    assert_eq!(two.send("/api/restore", &good).0, 200);
    assert_eq!((hits(&two, "").len(), covers(&two).len()), (2, 2));
    assert_eq!(covers(&l), before, "a refused backup leaves no covers behind");
}

// backup-restore-origins.unit.php
#[cfg(unix)]
#[test]
fn no_safety_copy_no_restore() {
    use std::os::unix::fs::PermissionsExt;
    let (from, l) = (lib(), lib());
    from.book(json!({ "titolo": "Dalla copia" }));
    let z = from.file("/api/backup");
    l.book(json!({ "titolo": "Mio" }));
    std::fs::write(l.1.join(format!("ripristino-{}.tmp", std::process::id())), b"").unwrap(); // room for the file read, none for the safety copy
    let lock = |m| std::fs::set_permissions(&l.1, std::fs::Permissions::from_mode(m)).unwrap();
    lock(0o555);
    let (s, v) = l.send("/api/restore", &z);
    lock(0o755);
    assert!(s >= 400, "{v}");
    assert_eq!(l.titles("/api/books"), ["Mio"]);
}

// ---- exact and tolerant search ---------------------------------------------

// exact-search-backend-501.unit.php, issue-501-admin-lists.spec.js, issue-501-exact-quoted-search.spec.js, issue-501-search-fields.spec.js
#[test]
fn quotes_keep_the_accents_in_every_list() {
    let l = lib();
    let mut s = Seen::default();
    for (n, t) in [("T Haffner", "T Haffner libro"), ("T Häffner", "T Häffner libro")] {
        let g = new(&l, "genres", json!({ "nome": n }));
        new(&l, "shelves", json!({ "scaffale": n }));
        l.book(json!({ "titolo": t, "autori": [{ "nome": format!("\"{n}\"") }], "collana": n, "genere_id": g })); // in quotes: two people, not one
        new(&l, "publishers", json!({ "nome": n }));
    }
    l.book(json!({ "titolo": "T 50% Rabatt", "editori": ["Verlag T 50% Rabatt"] }));
    for k in ["authors", "publishers", "series", "genres", "shelves"] {
        for (q, want) in [("T Haffner", &["T Haffner", "T Häffner"][..]), ("T Häffner", &["T Haffner", "T Häffner"]), ("\"T Häffner\"", &["T Häffner"]), ("\"t haffner\"", &["T Haffner"]), ("T \"häffner\"", &["T Häffner"]), ("\"häffner\" T", &["T Häffner"])] {
            let mut got = named(&l, k, q);
            got.sort();
            s.same(got, want, &format!("{k} {q}"));
        }
        s.same(named(&l, k, "\""), named(&l, k, ""), &format!("{k}: a lone quote is no search"));
    }
    s.same(named(&l, "publishers", "50% r"), ["Verlag T 50% Rabatt"], "% is a character");
    s.same(named(&l, "publishers", "T%Häffner").len(), 0, "% is no wildcard");
    for (q, want) in [("T Haffner", 2), ("\"T Häffner\"", 1), ("T \"häffner\"", 1), ("\"häffner\" T", 1), ("\"", 3), ("T%Haffner", 0), ("T_Haffner", 0)] {
        let r = l.get(&format!("/api/books?q={}", enc(q)));
        s.same((r["total"].as_i64().unwrap(), r["items"].as_array().unwrap().len() as i64), (want, want), &format!("books {q}"));
        for f in ["csv", "librarything"] {
            let n = String::from_utf8(l.file(&format!("/api/export?formato={f}&q={}", enc(q)))).unwrap().lines().count() as i64 - 1;
            s.same(n, want, &format!("{f} {q}"));
        }
    }
    s.end()
}

// exact-search-backend-501.unit.php (ISBN filter, series and Dewey suggestions)
#[test]
fn suggestions_and_codes_with_quotes() {
    let l = lib();
    let mut s = Seen::default();
    l.book(json!({ "titolo": "Codice", "isbn13": "9780306406157" }));
    for q in ["9780306406157", "\"9780306406157\"", "97803064"] { s.same(hits(&l, q), ["Codice"], q); }
    for q in ["9780306%", "%"] { s.same(hits(&l, q).len(), 0, q); }
    for n in ["T Zebra", "T Ärger", "T Haffner", "T HAFFNER", "T Häffner"] { l.book(json!({ "titolo": n, "collana": n })); }
    s.same(named(&l, "series", "T"), ["T Ärger", "T Haffner", "T Häffner", "T Zebra"], "case variants are one, Ä sorts with A");
    let n = |q: &str| l.get(&format!("/api/dewey?q={}", enc(q)))["items"].as_array().unwrap().len();
    s.ok(n("attivita") > 0, "Dewey attivita finds attività");
    s.same(n("attivita"), n("attività"), "Dewey is tolerant");
    s.same((n("\"attività\"") > 0, n("\"attivita\"")), (true, 0), "Dewey with quotes");
    s.end()
}

// exact-search-fulltext-501.unit.php
#[test]
fn a_quoted_word_starts_a_word() {
    let l = lib();
    let mut s = Seen::default();
    for t in ["1 Die Brücke Rolf Haffner", "2 Gedichte Anna Häffner", "3 Der Zauberberg Thomas Mann", "4 Mann ohne Eigenschaften Thomas Bernhard", "5 Müller Lexikon", "6 Schaffner Werke", "7 L'orologio di Häffner", "8 C++ für Haffner"] { l.book(json!({ "titolo": t })); }
    let n = |q: &str| -> Vec<String> { let mut v: Vec<String> = hits(&l, q).iter().map(|t| t[..1].to_string()).collect(); v.sort(); v };
    for (q, want) in [
        ("\"haffner\"", &["1", "8"][..]), ("\"Häffner\"", &["2", "7"]), ("\"HAFFNER\"", &["1", "8"]), ("\"haff", &["1", "8"]), ("\"häff\"", &["2", "7"]), ("„Häffner“", &["2", "7"]),
        ("\"thomas mann\"", &["3"]), ("thomas mann", &["3", "4"]), ("\"thomas man\"", &["3"]), ("muller", &["5"]), ("\"muller\"", &[]), ("\"müller\"", &["5"]),
        ("gedichte \"häffner\"", &["2"]), ("brücke \"häffner\"", &[]), ("\"l'orologio\"", &["7"]), ("\"c++ für\"", &["8"]), ("\u{fffd}\u{fffd}", &[]),
    ] { s.same(n(q), want, q); }
    // without quotes a piece of a word is enough here
    s.same(n("haffner"), ["1", "2", "6", "7", "8"], "tolerant");
    s.same(n("\"").len(), 8, "a lone quote is no condition");
    s.end()
}

// issue-501-name-pages.spec.js, catalog-articles-controller-412.unit.php, catalog-articles-412.unit.php
#[test]
fn the_books_of_one_person_only() {
    let l = lib();
    let t = |n: &str| json!({ "nome": n, "ruolo": "traduttore" });
    for (titolo, anno, a) in [("Scritto 1990", 1990, json!([{ "nome": "Rolf Haffner" }])), ("Tradotto 2010", 2010, json!([{ "nome": "Altro" }, t("rolf haffner")])), ("Omonimo", 2005, json!([{ "nome": "\"Rolf Häffner\"" }])), ("Cancellato", 2001, json!([{ "nome": "Rolf Haffner" }]))] {
        l.book(json!({ "titolo": titolo, "anno_pubblicazione": anno, "autori": a, "editori": ["Haffner"] }));
    }
    let id = l.get("/api/books?q=cancellato")["items"][0]["id"].clone();
    l.del(&format!("/api/books/{id}"));
    let a = l.get("/api/authors?q=%22rolf+haffner%22")["items"][0].clone();
    assert_eq!(l.titles(&format!("/api/books?autore={}&sort=anno&dir=desc", a["id"])), ["Tradotto 2010", "Scritto 1990"]);
    assert_eq!((a["libri"].as_i64(), l.get("/api/publishers?q=haffner")["items"][0]["libri"].as_i64()), (Some(2), Some(3)), "the trash is not counted");
}

// exact-search-dedup-501.unit.php
#[test]
fn a_name_goes_to_its_own_spelling() {
    let l = lib();
    let mut s = Seen::default();
    for n in ["Given Haffner", "Given Häffner"] { new(&l, "authors", json!({ "nome": format!("\"{n}\"") })); new(&l, "publishers", json!({ "nome": format!("Verlag {n}") })); }
    for (n, want) in [("Given Häffner", "Given Häffner"), ("Given Haffner", "Given Haffner"), ("given häffner", "Given Häffner"), ("GIVEN HÄFFNER", "Given Häffner"), ("Häffner, Given", "Given Häffner"), ("Haffner, Given", "Given Haffner")] {
        s.same(saved(&l, n, "X").0, want, &format!("author {n}"));
    }
    for (n, want) in [("Verlag Given Häffner", "Verlag Given Häffner"), ("Verlag Given Haffner", "Verlag Given Haffner"), ("verlag given häffner", "Verlag Given Häffner")] {
        s.same(saved(&l, "X", n).1, want, &format!("publisher {n}"));
    }
    s.end()
}

// exact-search-dedup-501.unit.php (only Haffner on file)
#[test]
fn quotes_make_another_person() {
    let l = lib();
    let mut s = Seen::default();
    new(&l, "authors", json!({ "nome": "Given Haffner" }));
    for (n, want) in [("Given Häffner", "Given Haffner"), ("Given Hoffner", "Given Hoffner"), ("\"given haffner\"", "Given Haffner"), ("\"Given Häffner\"", "Given Häffner"), ("\"Häffner, Given\"", "Given Häffner"), ("Given Häffner", "Given Häffner")] {
        s.same(saved(&l, n, "X").0, want, n);
    }
    let p = new(&l, "authors", json!({ "nome": "Given | Hüffner Gruppe" }));
    s.same(&l.put(&format!("/api/authors/{p}"), json!({ "nome": "Given | Hüffner Gruppe" }))["nome"], &json!("Given | Hüffner Gruppe"), "a | is kept");
    s.same(&l.put(&format!("/api/authors/{p}"), json!({ "nome": "\"Hüffner Gruppe, Given\"" }))["nome"], &json!("Given Hüffner Gruppe"), "quotes go when renaming");
    s.end()
}

// exact-search-dedup-501.unit.php
#[test]
fn quotes_make_another_publisher() {
    let l = lib();
    let mut s = Seen::default();
    new(&l, "publishers", json!({ "nome": "Verlag Given Haffner" }));
    for (n, want) in [("Verlag Given Häffner", "Verlag Given Haffner"), ("\"Verlag Given Haffner\"", "Verlag Given Haffner"), ("\"Verlag Given Häffner\"", "Verlag Given Häffner"), ("\"verlag given häffner\"", "Verlag Given Häffner")] {
        s.same(saved(&l, "X", n).1, want, n);
    }
    for src in ["titolo;editore\nA;\"\"\"Verlag Given Höffner\"\"\"\nB;\"\"\"Verlag Given Höffner\"\"\"\n", "Book Id\tTitle\tPrimary Author\tISBNs\tPublication\n\tC\tX\t\t\"\"\"Verlag Given Hüffner\"\"\"\n\tD\tX\t\t\"\"\"Verlag Given Hüffner\"\"\"\n"] { import(&l, "", src); }
    for n in ["Höffner", "Hüffner"] { s.same(named(&l, "publishers", &format!("\"{n}")), [format!("Verlag Given {n}")], "imported once, without quotes"); }
    s.end()
}

// exact-search-dedup-501.unit.php (CSV and LibraryThing)
#[test]
fn quoted_people_in_a_file() {
    let l = lib();
    let mut s = Seen::default();
    let id = l.book(json!({ "titolo": "Quoted dedup", "autori": [{ "nome": "Given Haffner" }] }));
    for (a, same) in [("Given Haffner", true), ("Given Häffner", true), ("\"\"\"Given Haffner\"\"\"", true), ("\"\"\"Haffner, Given\"\"\"", true), ("\"\"\"Given Häffner\"\"\"", false)] {
        let r = l.send("/api/import", format!("titolo;autori\nQuoted dedup;{a}\n").as_bytes()).1;
        s.same(counts(&r), if same { (0, 1, 0) } else { (1, 0, 0) }, a);
    }
    let src = "Book Id\tTitle\tPrimary Author\tSecondary Author\tSecondary Author Roles\tISBNs\n\tQuoted names\t\"\"\"Höffner, Given\"\"\"\t\"\"\"Hüffner, Given\"\"\"\tTranslator\t\n";
    s.same(counts(&import(&l, "", src)), (1, 0, 0), "first");
    s.same(counts(&import(&l, "", src)), (0, 1, 0), "again");
    let q = l.get("/api/books?q=quoted+names")["items"][0].clone();
    s.same(people(&q), ["Given Höffner:principale", "Given Hüffner:traduttore"], "canonical, without quotes");
    s.same(at(&l, id)["autori"][0]["nome"].as_str().unwrap(), "Given Haffner", "the first book is untouched");
    s.end()
}

// ---- names -----------------------------------------------------------------

// issue-237-regression.unit.php, catalog-materialization-db.unit.php
#[test]
fn names_in_a_cell_and_on_a_cover() {
    let mut s = Seen::default();
    for (c, want) in [
        ("D&#039;Annunzio; Costa e Silva | Robert E Howard; Simon &amp; Schuster", &["D'Annunzio", "Costa e Silva", "Robert E Howard", "Simon & Schuster"][..]),
        ("Mario Rossi; Mario Rossi;  ,  ; ", &["Mario Rossi"]), ("  ,  ", &[]),
    ] {
        s.same(names::split(c), want, c);
        let l = lib();
        import(&l, "", &format!("titolo;autori\nX;\"{c}\"\n"));
        let b = at(&l, l.get("/api/books")["items"][0]["id"].as_i64().unwrap());
        s.same(b["autori"].as_array().unwrap().iter().map(|a| a["nome"].as_str().unwrap()).collect::<Vec<_>>(), want, &format!("imported: {c}"));
    }
    // a comma never splits
    for c in ["García Márquez, Gabriel José", "Mario Rossi, Luigi Bianchi"] { s.same(names::split(c).len(), 1, c); }
    for (n, p, want) in [("Charles Dodgson", "Lewis Carroll", "Lewis Carroll (Charles Dodgson)"), ("Mario Rossi", "", "Mario Rossi"), ("Mario Rossi", "Mario Rossi", "Mario Rossi"), ("", "Banksy", "Banksy"), ("MARIO ROSSI", "Mario Rossi", &names::display("MARIO ROSSI", "Mario Rossi"))] {
        s.same(names::display(n, p), want, n);
    }
    s.end()
}

// contributor-plugin-compatibility-237.unit.php, issue-237-contributors.spec.js
#[test]
fn a_pen_name_is_searched_but_never_guessed() {
    let l = lib();
    let id = new(&l, "authors", json!({ "nome": "Charles Dodgson", "pseudonimo": "Lewis Carroll" }));
    assert_eq!(named(&l, "authors", "carroll"), ["Charles Dodgson"]);
    import(&l, "", "titolo;autori\nAlice;Lewis Carroll\n");
    let a = l.get("/api/books?q=alice")["items"][0]["autori"][0].clone();
    assert!(a["nome"] == "Lewis Carroll" && a["id"] != id, "a file says a name, not who is behind it: {a}");
    // the credits come back as they were
    let b = l.book(json!({ "titolo": "Due", "autori": [{ "nome": "Prima" }, { "nome": "Seconda", "ruolo": "co-autore" }, { "nome": "Terzo", "ruolo": "illustratore" }] }));
    let who = at(&l, b)["autori"].clone();
    l.put(&format!("/api/books/{b}"), json!({ "titolo": "Due bis", "autori": who }));
    assert_eq!(people(&at(&l, b)), ["Prima:principale", "Seconda:co-autore", "Terzo:illustratore"]);
}

// issue-237-regression.unit.php (import roles)
#[test]
fn an_imported_role_replaces_the_one_before() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Import", "isbn13": "9780306406157", "autori": [{ "nome": "Chi Scrive" }, { "nome": "Chi Disegna", "ruolo": "illustratore" }] }));
    for t in ["Trad A", "Trad B"] { import(&l, "", &format!("titolo;isbn13;traduttore\nImport;9780306406157;{t}\n")); }
    assert_eq!(people(&at(&l, id)), ["Chi Scrive:principale", "Trad B:traduttore", "Chi Disegna:illustratore"]);
    // promoted to author, the same person is not listed twice
    let c = l.book(json!({ "titolo": "Ruolo", "isbn10": "080442957X", "autori": [{ "nome": "Prima" }, { "nome": "Seconda", "ruolo": "co-autore" }] }));
    import(&l, "", "titolo;isbn10;autori\nRuolo;080442957X;Seconda\n");
    assert_eq!(people(&at(&l, c)), ["Seconda:principale"]);
}

// issue-237-regression.unit.php (bulk enrichment), bulk-enrich.spec.js
#[test]
fn completing_adds_the_author_to_a_lone_translator() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Il mio", "isbn13": "9788807900389", "ean": "9788807900389", "autori": [{ "nome": "Anna Rossi", "ruolo": "traduttore" }] }));
    let isbn = |b: &Value| (b["isbn13"].clone(), b["ean"].clone(), b["tipo_media"].clone());
    let before = isbn(&at(&l, id));
    l.post(&format!("/api/books/{id}/enrich"), Value::Null);
    let b = at(&l, id);
    assert_eq!(isbn(&b), before);
    let p = people(&b);
    assert!(p.contains(&"Anna Rossi:traduttore".into()) && p.iter().any(|x| x.ends_with(":principale")), "{p:?}");
}

// bulk-enrich.spec.js, flows-d3-import-rules-and-routes.unit.php
#[test]
fn what_is_left_to_complete() {
    let l = lib();
    let full = |t: &str| json!({ "titolo": t, "autori": [{ "nome": "A" }], "editori": ["E"], "anno_pubblicazione": 2000, "descrizione": "Mia" });
    let (done, gone, gap) = (l.book(full("Completo")), l.book(full("Cancellato")), l.book(json!({ "titolo": "Manca", "isbn13": "9788807900389", "descrizione": "Mia" })));
    for i in [done, gap] { l.send(&format!("/api/books/{i}/cover"), PNG); }
    l.del(&format!("/api/books/{gone}"));
    assert_eq!(l.get("/api/books/incomplete")["ids"], json!([gap]));
    let had = at(&l, gap)["copertina"].clone();
    let r = l.post(&format!("/api/books/{gap}/enrich"), Value::Null);
    let b = at(&l, gap);
    assert!(b["copertina"] == had && b["descrizione"] == "Mia" && r["avviso"].is_null(), "what is there stays: {b}");
    let id = l.book(json!({ "titolo": "Ignoto", "isbn13": "9791090636071" }));
    assert!(l.no("POST", &format!("/api/books/{id}/enrich"), Value::Null).0 >= 400);
    assert_eq!(at(&l, id)["titolo"], "Ignoto");
}

// catalog-materialization-db.unit.php
#[test]
fn the_order_by_author_follows_the_people() {
    let l = lib();
    let mut s = Seen::default();
    let a = new(&l, "authors", json!({ "nome": "Charles Dodgson", "pseudonimo": "Lewis Carroll" }));
    let id = l.book(json!({ "titolo": "Alice", "autori": [{ "nome": "Backup Writer", "ruolo": "co-autore" }, { "id": a }] }));
    l.book(json!({ "titolo": "Bb", "autori": [{ "nome": "Zoe Bruni" }] }));
    l.book(json!({ "titolo": "Dd", "autori": [{ "nome": "Zoe Doria" }] }));
    let o = || l.titles("/api/books?sort=autore").iter().position(|t| t == "Alice").unwrap();
    s.same(o(), 1, "Carroll stands between Bruni and Doria");
    l.put(&format!("/api/authors/{a}"), json!({ "pseudonimo": "Carroll Updated" }));
    s.same(o(), 2, "Updated comes last");
    let co = at(&l, id)["autori"][0]["id"].clone();
    l.put(&format!("/api/books/{id}"), json!({ "autori": [{ "id": co, "ruolo": "co-autore" }] }));
    s.same(o(), 2, "then the co-author, Writer");
    l.put(&format!("/api/books/{id}"), json!({ "autori": [] }));
    s.same((o(), hits(&l, "writer").len()), (2, 0), "nobody: last, and no longer found by name");
    s.end()
}

// ---- lists -----------------------------------------------------------------

// catalog-articles-412.unit.php, books-list-wanted-columns-558.unit.php, catalog-facets.spec.js
#[test]
fn lists_in_order_without_holes() {
    let l = lib();
    let mut s = Seen::default();
    for i in 0..17 { l.book(json!({ "titolo": format!("Probe {i:02}"), "anno_pubblicazione": if i == 0 { Value::Null } else if i == 16 { json!(2020) } else { json!(1999) } })); }
    for q in ["sort=titolo", "sort=anno&dir=desc", "sort=autore", ""] {
        let mut all: Vec<String> = (1..=2).flat_map(|p| l.titles(&format!("/api/books?{q}&per=12&page={p}"))).collect();
        s.same(all.len(), 17, q);
        all.sort();
        all.dedup();
        s.same(all.len(), 17, &format!("{q}: each once"));
    }
    let y = l.titles("/api/books?sort=anno&dir=desc");
    s.same([&y[0], &y[1], &y[15], &y[16]], ["Probe 16", "Probe 01", "Probe 15", "Probe 00"], "newest first, same year by title, undated last");
    s.same(l.titles("/api/books?sort=anno&dir=asc").last().unwrap(), "Probe 00", "undated last here too");
    s.same(l.titles("/api/books?sort=titolo&dir=desc")[0].as_str(), "Probe 16", "titles backwards");
    s.same(l.titles("/api/books?sort=anno&dir=desc,%20l.id"), l.titles("/api/books?sort=anno"), "a strange direction is ascending");
    s.same(l.titles("/api/books?sort=l.titolo;%20DROP%20TABLE%20libri"), l.titles("/api/books"), "a strange column is the usual order");
    s.same(l.get("/api/books?anno_da=2000")["total"].as_i64(), Some(1), "years");
    s.same(l.get("/api/books?per=-1")["total"].as_i64(), Some(17), "a negative size is answered");
    s.end()
}

// books-list-wanted-columns-558.unit.php
#[test]
fn series_and_places_count_like_numbers() {
    let l = lib();
    let mut s = Seen::default();
    let sh: Vec<i64> = ["10", "2"].iter().map(|m| new(&l, "shelves", json!({ "stanza": "Studio", "scaffale": "A", "mensola": m }))).collect();
    l.book(json!({ "titolo": "Dieci", "collana": "Serie & co", "numero_serie": "10", "posizione_id": sh[0] }));
    l.book(json!({ "titolo": "Due", "collana": "Serie & co", "numero_serie": "2", "posizione_id": sh[1] }));
    l.book(json!({ "titolo": "Senza" }));
    s.same(l.titles("/api/books?sort=collana"), ["Due", "Dieci", "Senza"], "series");
    s.same(l.titles("/api/books?sort=collana&dir=desc"), ["Dieci", "Due", "Senza"], "series backwards");
    s.same(&l.get("/api/books?q=dieci")["items"][0]["collana"], &json!("Serie & co"), "as written");
    s.same(l.titles("/api/books?sort=posizione"), ["Due", "Dieci", "Senza"], "shelf 2 before shelf 10");
    s.same(l.titles("/api/books?sort=posizione&dir=desc"), ["Dieci", "Due", "Senza"], "places backwards");
    s.end()
}

// flows-d4-cms-reviews-misc.unit.php, catalog-articles-412.unit.php, flows-d3-catalogue-queries.unit.php, issues-301-306.unit.php
#[test]
fn genres_hold_what_is_below_them() {
    let l = lib();
    let g = |n: &str, p: Value| new(&l, "genres", json!({ "nome": n, "parent_id": p }));
    let root = g("Radice", Value::Null);
    let (sub, sib) = (g("Sotto", json!(root)), g("Fratello", json!(root)));
    let leaf = g("Foglia", json!(sub));
    for (t, x) in [("Nella radice", root), ("Nel sotto", sub), ("Nella foglia", leaf), ("Nel fratello", sib), ("Cancellato", leaf)] { l.book(json!({ "titolo": t, "genere_id": x })); }
    let id = l.get("/api/books?q=cancellato")["items"][0]["id"].clone();
    l.del(&format!("/api/books/{id}"));
    let n = |x: i64| l.get(&format!("/api/books?genere={x}"))["total"].as_i64().unwrap();
    assert_eq!((n(root), n(sub), n(leaf), n(sib)), (4, 2, 1, 1));
    // merged into the genre above, its books belong there and the others do not move
    l.post("/api/genres/merge", json!({ "tieni": root, "altri": [sub] }));
    assert_eq!((n(root), n(sib), l.get("/api/books?q=nel+sotto")["items"][0]["genere_id"].as_i64()), (4, 1, Some(root)));
    // a tree that bites its tail does not hang anything
    l.0.db().execute("UPDATE generi SET parent_id = ? WHERE id = ?", [leaf, root]).unwrap();
    assert_eq!(n(leaf), 4);
    l.get("/api/genres");
    at(&l, l.get("/api/books?q=foglia")["items"][0]["id"].as_i64().unwrap());
}

// issues-301-306.unit.php: "genre counts roll up the tree"
#[test]
fn the_count_of_a_genre_includes_its_children() {
    let l = lib();
    let root = new(&l, "genres", json!({ "nome": "Radice" }));
    let sub = new(&l, "genres", json!({ "nome": "Sotto", "parent_id": root }));
    l.book(json!({ "titolo": "Uno", "genere_id": sub }));
    let n = |id: i64| l.get("/api/genres")["items"].as_array().unwrap().iter().find(|g| g["id"] == id).unwrap()["libri"].as_i64().unwrap();
    assert_eq!((n(sub), n(root)), (1, 1), "the list opened from that number shows one book");
}

// flows-d3-catalogue-queries.unit.php
#[test]
fn looking_creates_nothing_and_the_trash_is_left_alone() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Senza autore", "editori": ["Casa"], "collana": "Vera" }));
    let e = at(&l, id)["editori"][0]["id"].clone();
    assert_eq!(l.titles(&format!("/api/books?editore={e}")), ["Senza autore"]);
    assert_eq!(l.no("GET", "/api/series/999", Value::Null).0, 404);
    assert!(named(&l, "series", "fantasma").is_empty() && named(&l, "series", "").len() == 1);
    l.send(&format!("/api/books/{id}/cover"), PNG);
    let before = covers(&l);
    l.del(&format!("/api/books/{id}"));
    assert_eq!(l.send(&format!("/api/books/{id}/cover"), PNG).0, 404);
    assert_eq!(l.no("PUT", &format!("/api/books/{id}"), json!({ "titolo": "Altro" })).0, 404);
    assert_eq!(l.no("DELETE", &format!("/api/books/{id}/cover"), Value::Null).0, 404);
    assert_eq!((covers(&l), l.titles("/api/books?cestino=1")), (before, vec!["Senza autore".to_string()]));
}

// issue-501-search-fields.spec.js: nationality and website of a person, website of a publisher
#[test]
fn people_and_publishers_by_what_is_written_on_them() {
    let l = lib();
    let mut s = Seen::default();
    new(&l, "authors", json!({ "nome": "Rolf Uno", "pseudonimo": "Gärtner", "nazionalita": "österreichisch", "sito_web": "https://uno.example" }));
    new(&l, "publishers", json!({ "nome": "Casa Uno", "sito_web": "https://casa.example" }));
    for (k, q, n) in [("authors", "gartner", 1), ("authors", "\"gartner\"", 0), ("authors", "\"gärtner\"", 1), ("authors", "osterreichisch", 1), ("authors", "uno.example", 1), ("publishers", "casa.example", 1)] { s.same(named(&l, k, q).len(), n, &format!("{k} {q}")); }
    s.end()
}

// ---- records and films -----------------------------------------------------

// film-cataloguing-539.unit.php
#[test]
fn what_is_a_film() {
    let mut s = Seen::default();
    for f in ["dvd", "DVD", "Blu-ray", "bluray", "Blu-ray Disc", "VHS", "VHS videocassette", "videocassetta PAL", "videocassetta", "4K UHD", "movie", "Film", "film e video"] { s.same(media::resolve(f, ""), "dvd", f); }
    s.same((media::resolve("libro", "dvd"), media::resolve("DVD", "libro")), ("dvd", "libro"), "the type wins over the format");
    for (f, want) in [("Audiobook CD", "audiolibro"), ("audio cassette", "disco"), ("audiocassetta", "disco"), ("cdrom", "libro"), ("CD", "disco"), ("Vinile", "disco"), ("Cartaceo", "libro"), ("help", "libro"), ("video game", "videogioco")] { s.same(media::infer(f), want, f); }
    s.end()
}

// film-cataloguing-539.unit.php, film-cataloguing-539.spec.js
#[test]
fn the_facts_of_a_film() {
    let l = lib();
    let mut s = Seen::default();
    let id = l.book(json!({ "titolo": "Film", "tipo_media": "dvd", "durata_minuti": " 95 ", "interpreti": "  Ana de Armas\r\nDaniel Craig\n\n\n\nRami Malek ", "sottotitoli": "  italiano,\n inglese  ", "classificazione_eta": "15", "codice_regione": " B " }));
    let u = format!("/api/books/{id}");
    let b = at(&l, id);
    s.same(b["durata_minuti"].as_i64(), Some(95), "minutes");
    s.same(b["interpreti"].as_str().unwrap(), "Ana de Armas\nDaniel Craig\n\nRami Malek", "one name per line, one empty line at most");
    s.same(b["sottotitoli"].as_str().unwrap(), "italiano, inglese", "one line");
    s.same(b["codice_regione"].as_str().unwrap(), "B", "region");
    for bad in ["0", "-5", "65536", "1.5", "abc"] {
        let (st, _) = l.call("PUT", &u, json!({ "durata_minuti": bad }));
        s.same((st, at(&l, id)["durata_minuti"].as_i64()), (422, Some(95)), &format!("minutes {bad}"));
        l.put(&u, json!({ "durata_minuti": 95 }));
    }
    // another type hides them, it does not lose them
    l.put(&u, json!({ "tipo_media": "libro" }));
    s.same(at(&l, id)["interpreti"].is_string(), true, "kept");
    let b = l.put(&u, json!({ "tipo_media": "dvd", "classificazione_eta": "  " }));
    s.ok(b["classificazione_eta"].is_null() && b["codice_regione"] == "B", "an empty field clears, an absent one does not");
    let b = l.put(&u, json!({ "classificazione_eta": "é".repeat(80) }));
    s.same(b["classificazione_eta"].as_str().unwrap().chars().count(), 50, "a short field stays short");
    s.end()
}

// discogs-advanced.spec.js
#[test]
fn a_record_stays_a_record() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Disco", "tipo_media": "disco", "formato": "cd_audio" }));
    l.book(json!({ "titolo": "Libro" }));
    assert_eq!(l.titles("/api/books?media=disco"), ["Disco"]);
    let f = String::from_utf8(l.file("/api/export?formato=csv&media=disco")).unwrap();
    let mut r = f.trim_start_matches('\u{feff}').lines().map(|x| x.split(';').map(String::from).collect::<Vec<_>>());
    let i = r.next().unwrap().iter().position(|h| h == "tipo_media").unwrap();
    assert_eq!(r.map(|x| x[i].clone()).collect::<Vec<_>>(), ["disco"]);
    assert_eq!(l.put(&format!("/api/books/{id}"), json!({ "titolo": "Disco bis" }))["tipo_media"], "disco");
}

// ---- files -----------------------------------------------------------------

// csv-formula-escape-roundtrip.unit.php
#[test]
fn a_file_gives_back_what_was_written() {
    let values = ["'Twas the night before Christmas", "'Salem's Lot", "''Two apostrophes", "=SUM(A1)", "+39 02 1234567", "-Anon", "@note", "Plain title", "O'Brien, Flann"];
    let mut s = Seen::default();
    let l = lib();
    for v in values { l.book(json!({ "titolo": v })); }
    for (f, sep) in [("csv", ';'), ("librarything", '\t')] {
        let out = String::from_utf8(l.file(&format!("/api/export?formato={f}"))).unwrap();
        for v in values {
            let q = if v.starts_with(['=', '+', '-', '@']) { format!("{sep}'{v}{sep}") } else { format!("{sep}{v}{sep}") };
            s.ok(out.contains(&q), &format!("{f} writes {q:?}"));
        }
        let two = lib();
        s.same(counts(&import(&two, "", &out)), (values.len() as i64, 0, 0), f);
        let mut got = two.titles("/api/books?per=200");
        got.sort();
        let mut want = values.map(String::from);
        want.sort();
        s.same(got, want, f);
    }
    // files of before, or of others
    import(&l, "", "titolo;autori\n''Edizione storica;\n'Il catalogo;\n'=SUM(A9);\n");
    for t in ["''Edizione storica", "'Il catalogo", "=SUM(A9)"] { s.ok(l.titles("/api/books?per=200").contains(&t.to_string()), t); }
    s.end()
}

// desiderata-csv-affirmative.unit.php
#[test]
fn headers_and_yes_in_five_languages() {
    let mut s = Seen::default();
    for (h, want) in [("RECHERCHÉ", "is_desiderata"), ("Recherché", "is_desiderata"), ("ØNSKET", "is_desiderata"), ("WUNSCHBUCH", "is_desiderata"), ("TÍTULO", "titolo"), ("AÑO", "anno_pubblicazione"), ("NUMÉRO DE SÉRIE", "numero_serie"), ("MOTS-CLÉS", "parole_chiave"), ("SCHLAGWÖRTER", "parole_chiave"), ("ÜBERSETZER", "traduttore"), ("EDICIÓN", "edizione"), ("COLONNA IGNOTA À MOI", "COLONNA IGNOTA À MOI")] {
        s.same(pinakes_core::exchange::header(h), want, h);
    }
    let l = lib();
    let wanted = |c: &str| { let t = format!("P{}", total(&l)); import(&l, "", &format!("titolo;desiderata\n{t};\"{c}\"\n")); l.get(&format!("/api/books?q={t}&sort=titolo&dir=desc"))["items"][0]["is_desiderata"] == 1 };
    for c in ["si", "Si", "SI", "sI", "sì", "Sì", "SÌ", "sÌ", "1", "true", "TRUE", "True", "yes", "YES", "Yes", "y", "Y", " si ", "\tSÌ\n", "sí", "SÍ", "oui", "OUI", "Oui", "ja", "JA", "Ja"] { s.ok(wanted(c), &format!("{c:?} is yes")); }
    for c in ["", " ", "0", "no", "NO", "No", "false", "FALSE", "n", "N", "forse", "siamo", "nein", "non", "nej", "jamais"] { s.ok(!wanted(c), &format!("{c:?} is no")); }
    s.end()
}

/// A LibraryThing file with these columns, in the layout of the export.
fn lt(rows: &[&[(&str, &str)]]) -> String {
    let head = ["Book Id", "Title", "Primary Author", "Secondary Author", "Secondary Author Roles", "Publication", "ISBNs", "Barcode", "ISSN", "Series", "Summary"];
    let mut f = head.join("\t") + "\n";
    for r in rows { f += &(head.map(|h| r.iter().find(|x| x.0 == h).map(|x| x.1).unwrap_or("")).join("\t") + "\n"); }
    f
}

// branch-fix-consistency.spec.js, helpers/branch-fix-harness.php
#[test]
fn a_librarything_row_and_back() {
    let l = lib();
    let mut s = Seen::default();
    let row = |t: &str, series: &str, d: &str| lt(&[&[("Title", t), ("Primary Author", "Orwell, George"), ("Secondary Author", "Jane Austen; Barbara Pym"), ("Secondary Author Roles", "; Translator"), ("ISBNs", "[9780306406157]"), ("ISSN", "1234-567x"), ("Series", series), ("Summary", d)]]);
    import(&l, "", &row("Uno", "Branch Saga ; 7", "<p>Alpha &amp; <b>Omega</b></p>"));
    let id = l.get("/api/books")["items"][0]["id"].as_i64().unwrap();
    let b = at(&l, id);
    s.same((b["descrizione"].as_str(), b["collana"].as_str(), b["numero_serie"].as_str(), b["issn"].as_str()), (Some("Alpha & Omega"), Some("Branch Saga"), Some("7"), Some("1234-567X")), "read");
    s.same(people(&b), ["George Orwell:principale", "Jane Austen:principale", "Barbara Pym:traduttore"], "each with its role");
    s.same(hits(&l, "omega").len(), 1, "found by its summary");
    let out = String::from_utf8(l.file("/api/export?formato=librarything")).unwrap();
    s.ok(out.contains("\tJane Austen; Barbara Pym\t; Translator\t"), "the roles stay paired");
    import(&l, "", &row("Uno", "Branch Saga Updated ; 7", "Alpha & Omega"));
    s.same(at(&l, id)["collana"].as_str(), Some("Branch Saga Updated"), "updated");
    l.del(&format!("/api/books/{id}"));
    s.same(counts(&import(&l, "", &row("Uno", "Altra", "after"))), (1, 0, 0), "one in the trash is not touched");
    s.same(l.get("/api/books?cestino=1")["items"][0]["descrizione"].as_str(), Some("Alpha & Omega"), "in the trash");
    s.end()
}

// flows-d3-librarything-import-matching.unit.php, sections 1, 2, 4, 4d, 4e, 4f, 4c
#[test]
fn a_number_of_librarything_never_overwrites_a_stranger() {
    let l = lib();
    let mut s = Seen::default();
    let id = |v: i64| v.to_string();
    // 9780306406157/0306406152, 9780804429573/080442957X, 9788807900389/8807900386, 9780141439518
    let local = l.book(json!({ "titolo": "Local", "isbn13": "9780306406157" }));
    s.same(counts(&import(&l, "", &lt(&[&[("Book Id", &id(local)), ("Title", "Foreign work"), ("Primary Author", "A"), ("ISBNs", "[9780804429573]")]]))), (1, 0, 0), "1. a foreign book");
    s.same((at(&l, local)["titolo"].as_str(), at(&l, local)["isbn13"].as_str()), (Some("Local"), Some("9780306406157")), "1. the local one stays");
    let other = l.book(json!({ "titolo": "OtherId" }));
    let has = l.book(json!({ "titolo": "HasIsbn", "isbn13": "9788807900389" }));
    s.same(counts(&import(&l, "", &lt(&[&[("Book Id", &id(other)), ("Title", "Retitled by import"), ("Primary Author", "A"), ("ISBNs", "[9788807900389]")]]))), (0, 1, 0), "2. the ISBN decides");
    s.same((at(&l, has)["titolo"].as_str(), at(&l, other)["titolo"].as_str()), (Some("Retitled by import"), Some("OtherId")), "2. the right one");
    let n = total(&l);
    let out = String::from_utf8(l.file("/api/export?formato=librarything")).unwrap();
    s.same((counts(&import(&l, "", &out)), total(&l)), ((0, n, 0), n), "4. an export read again adds nothing");
    s.same(counts(&import(&l, "", &lt(&[&[("Book Id", &id(other)), ("Title", " OTHERID "), ("ISBNs", "[9780141439518]")]]))), (0, 1, 0), "4. same number, same title");
    s.same(at(&l, other)["isbn13"].as_str(), Some("9780141439518"), "4. it takes the code");
    // another edition: same number and title, another ISBN
    for (sect, code) in [("4d", "[9791090636071]"), ("4e", "[0195153448]")] {
        let was = total(&l);
        s.same(counts(&import(&l, "", &lt(&[&[("Book Id", &id(local)), ("Title", "Local"), ("Primary Author", sect), ("ISBNs", code)]]))), (1, 0, 0), sect);
        s.same((total(&l), at(&l, local)["isbn13"].as_str()), (was + 1, Some("9780306406157")), sect);
    }
    for code in [("ISBNs", "[9780306406157]"), ("ISBNs", "[0306406152]"), ("Barcode", "978-0306406157")] {
        s.same(counts(&import(&l, "", &lt(&[&[("Book Id", &id(local)), ("Title", "Local"), code]]))), (0, 1, 0), &format!("4f. {code:?} is the same book"));
    }
    s.end()
}

// flows-d3-librarything-import-matching.unit.php, section 3
#[test]
fn a_row_with_the_code_of_another_book_is_refused() {
    let l = lib();
    let mut s = Seen::default();
    let a = l.book(json!({ "titolo": "OwnerOfIsbn13", "isbn13": "9780306406157" }));
    let b = l.book(json!({ "titolo": "OwnerOfIsbn10", "isbn10": "080442957X" }));
    let c = l.book(json!({ "titolo": "OwnerOfEan", "ean": "5099749534728" }));
    let r = import(&l, "", &lt(&[&[("Title", "Mixed identifiers"), ("Primary Author", "Nuovo Autore"), ("Publication", "Nuova Casa"), ("ISBNs", "[9780306406157, 080442957X]"), ("Barcode", "5099749534728")]]));
    s.same(counts(&r), (0, 0, 1), "reported");
    s.same(at(&l, a)["titolo"].as_str(), Some("OwnerOfIsbn13"), "not half updated");
    s.same((at(&l, b)["isbn10"].as_str(), at(&l, c)["ean"].as_str()), (Some("080442957X"), Some("5099749534728")), "the others keep their codes");
    s.same((named(&l, "authors", "nuovo").len(), named(&l, "publishers", "nuova").len()), (0, 0), "4c. a refused row creates nobody");
    s.end()
}

// flows-d3-librarything-import-matching.unit.php, sections 4b and 4c
#[test]
fn the_same_number_with_another_title_is_another_book() {
    let l = lib();
    let id = l.book(json!({ "titolo": "NoIdentifiers" }));
    let r = import(&l, "", &lt(&[&[("Book Id", &id.to_string()), ("Title", "Typo fixed in the sheet"), ("Primary Author", "Brand new author"), ("Publication", "Brand new publisher")]]));
    assert_eq!((counts(&r), total(&l), at(&l, id)["titolo"].as_str()), ((1, 0, 0), 2, Some("NoIdentifiers")), "unlike Pinakes: the files written here carry no numbers, so a number is another program's: {r}");
}

// flows-d3-import-rules-and-routes.unit.php
#[test]
fn import_errors_carry_the_text_as_it_is() {
    let l = lib();
    let r = import(&l, "", "titolo;autori;prezzo\nO'Brien & Sons <b>;A;-3\n");
    assert_eq!((r["errori"][0]["titolo"].as_str(), total(&l)), (Some("O'Brien & Sons <b>"), 0), "{r}");
}

// ---- loans -----------------------------------------------------------------

// loan-edge-cases.unit.php, loan-overlap.spec.js, loan-reservation-complete.spec.js, loan-notification-availability.unit.php, home-available-count-288.unit.php,
// catalog-reserved-category.spec.js, book-field-types-static.spec.js
#[test]
fn copies_out_and_copies_here() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Multi", "copie_totali": 3, "prestate": 9 }));
    let free = || { let b = at(&l, id); b["copie_totali"].as_i64().unwrap() - b["prestate"].as_i64().unwrap() };
    let lend = |due: &str| l.call("POST", "/api/loans", json!({ "libro_id": id, "persona": "Anna", "data_prestito": "2026-01-01", "data_scadenza": due }));
    assert_eq!(free(), 3, "what is out comes from the loans, not from the form");
    let mut n = vec![];
    for left in [2, 1, 0] {
        let (s, v) = lend(if left == 2 { "2026-01-10" } else { "2999-01-01" });
        assert_eq!((s, free()), (201, left));
        n.push(v["id"].as_i64().unwrap());
    }
    assert_eq!(lend("").0, 409, "none left, late or not");
    assert_eq!(l.get("/api/loans?stato=scaduti")["items"].as_array().unwrap().len(), 1);
    l.put(&format!("/api/books/{id}"), json!({ "prestate": 0, "titolo": "Multi bis" }));
    assert_eq!(free(), 0);
    l.post(&format!("/api/loans/{}/return", n[0]), json!({}));
    assert_eq!((free(), lend("").0, free()), (1, 201, 0), "a copy back goes out again");
    assert_eq!(l.no("POST", &format!("/api/loans/{}/return", n[0]), json!({})).0, 409);
    assert_eq!(free(), 0, "twice returned is once");
    l.book(json!({ "titolo": "Libero" }));
    assert_eq!((l.titles("/api/books?prestati=1"), total(&l)), (vec!["Multi bis".to_string()], 2));
    let s = l.get("/api/loans?stato=scaduti");
    assert!(s["items"].as_array().unwrap().is_empty(), "a returned loan is no longer late: {s}");
}

// loan-extension-281.unit.php, loan-bulk-extend-ui-281.spec.js
#[test]
fn a_new_due_date() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno" }));
    let x = l.post("/api/loans", json!({ "libro_id": id, "persona": "Anna", "contatto": "a@example.org", "note": "Mia", "data_prestito": "2026-01-01", "data_scadenza": "2026-01-10" }))["id"].as_i64().unwrap();
    let late = || l.get("/api/loans?stato=scaduti")["items"].as_array().unwrap().len();
    let put = |d: &str| l.put(&format!("/api/loans/{x}"), json!({ "data_scadenza": d, "contatto": "a@example.org", "note": "Mia" }));
    assert_eq!(late(), 1);
    put("2999-01-01");
    assert_eq!((late(), l.get("/api/loans")["items"][0]["scaduto"].as_i64()), (0, Some(0)));
    put("2026-02-01");
    assert_eq!(late(), 1);
    put("2026-02-01");
    let i = l.get("/api/loans")["items"][0].clone();
    assert!(late() == 1 && i["contatto"] == "a@example.org" && i["note"] == "Mia", "{i}");
}

// loan-extension-281.unit.php: "returned (attivo=0) loan untouched"
#[test]
fn a_returned_loan_keeps_its_dates() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno" }));
    let x = l.post("/api/loans", json!({ "libro_id": id, "persona": "Anna", "data_prestito": "2026-01-01", "data_scadenza": "2026-01-10" }))["id"].as_i64().unwrap();
    l.post(&format!("/api/loans/{x}/return"), json!({ "data": "2026-01-20" }));
    l.call("PUT", &format!("/api/loans/{x}"), json!({ "data_scadenza": "2999-01-01" }));
    assert_eq!(l.get("/api/loans")["items"][0]["data_scadenza"], "2026-01-10");
}

// loan-extension-281.unit.php: an extension moves the date and nothing else
#[test]
fn moving_the_date_keeps_the_notes() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno" }));
    let x = l.post("/api/loans", json!({ "libro_id": id, "persona": "Anna", "contatto": "a@example.org", "note": "Mia", "data_prestito": "2026-01-01", "data_scadenza": "2026-01-10" }))["id"].as_i64().unwrap();
    l.put(&format!("/api/loans/{x}"), json!({ "data_scadenza": "2026-03-01" }));
    let i = l.get("/api/loans")["items"][0].clone();
    assert!(i["data_scadenza"] == "2026-03-01" && i["contatto"] == "a@example.org" && i["note"] == "Mia", "an absent key is left alone, as for books: {i}");
}

// loan-notification-availability.unit.php
#[test]
fn a_day_is_written_one_way() {
    let mut s = Seen::default();
    s.ok(catalog::is_date("2028-02-29"), "a leap day");
    for d in ["2026-02-30", "2026-13-01", "2026-01-01\n", " 2026-01-01", "2026-01-01\0", "2026- 1- 1", "2026-1-01", "+026-01-01", "2026/01/01"] { s.ok(!catalog::is_date(d), &format!("{d:?} is no date")); }
    s.end()
}
