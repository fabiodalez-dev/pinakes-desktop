//! Cases carried over from Pinakes on the web: the second half of the PARTIAL files of
//! docs/TEST-MATRIX.md and the Rust cases of full-test.spec.js. The original is named above each test.
mod common;
use common::*;
use pinakes_core::{catalog, exchange, isbn, lang, names, scrape::{self, Fetch, Key, Keys, Page}, text, App};
use serde_json::{json, Value};
use std::io::Write;

struct Fake(Vec<(&'static str, u16, Vec<u8>)>);
impl Fetch for Fake {
    fn get(&self, url: &str, _: Key) -> Result<Page, String> {
        match self.0.iter().find(|(k, _, _)| url.contains(k)) {
            Some((_, 0, _)) => Err("down".into()),
            Some((_, s, b)) => Ok(Page { status: *s, bytes: b.clone() }),
            None => Ok(Page { status: 404, bytes: vec![] }),
        }
    }
}
/// A new library whose catalogues answer what the test says, in the language it says.
fn web(lingua: &str, a: Vec<(&'static str, u16, Vec<u8>)>) -> Lib {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!("pinakes-port-c-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let l = Lib(App::with(&d, Box::new(Fake(a))).unwrap(), d);
    l.put("/api/settings", json!({ "lingua": lingua }));
    l
}
fn enc(s: &str) -> String { url::form_urlencoded::byte_serialize(s.as_bytes()).collect() }
fn find(l: &Lib, q: &str) -> Vec<String> { let mut v = l.titles(&format!("/api/books?per=200&q={}", enc(q))); v.sort(); v }
fn import(l: &Lib, csv: &str) -> Value { let (s, v) = l.send("/api/import?esegui=1", csv.as_bytes()); assert_eq!(s, 200, "{v}"); v }
fn one(l: &Lib, id: i64) -> Value { l.get(&format!("/api/books/{id}")) }
fn id(v: &Value) -> i64 { v["id"].as_i64().unwrap() }
fn count(l: &Lib) -> i64 { l.get("/api/books")["total"].as_i64().unwrap() }
fn who(b: &Value) -> Vec<String> { b["autori"].as_array().into_iter().flatten().map(|a| format!("{}/{}", a["nome"].as_str().unwrap(), a["ruolo"].as_str().unwrap())).collect() }
fn pubs(b: &Value) -> Vec<&str> { b["editori"].as_array().unwrap().iter().map(|e| e["nome"].as_str().unwrap()).collect() }
fn a(n: &str, r: &str) -> Value { json!({ "nome": n, "ruolo": r }) }
fn day(n: i64) -> String { (chrono::Local::now().date_naive() + chrono::Duration::days(n)).format("%Y-%m-%d").to_string() }
fn picture() -> Vec<u8> { let mut v = PNG.to_vec(); v.resize(900, 0); v }

// ---- lending ---------------------------------------------------------------

// loan-reservation-real-world-25, overdue-copy-invariant-366, overdue-copy-read-models-366, loan-state-model,
// loans-120-lifecycle L03 L13 L14 L28, multiple-copy-loans-238, loan-review-0764.unit, full-test 14.5 16.2
#[test]
fn a_loan_past_its_date_keeps_its_copy_until_it_comes_back() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Prestato", "copie_totali": 2 }));
    let lend = |p: &str, due: &str| json!({ "libro_id": b, "persona": p, "data_prestito": day(-30), "data_scadenza": due });
    let late = id(&l.post("/api/loans", lend("Anna", &day(-1))));
    let open = |s: &str| l.get(&format!("/api/loans?stato={s}&libro={b}"))["items"].as_array().unwrap().len();
    assert_eq!((one(&l, b)["prestate"].as_i64(), open("aperti"), open("scaduti")), (Some(1), 1, 1), "due yesterday is late and still out");
    // the free copy goes to the same person too, due today is not late
    let today = id(&l.post("/api/loans", lend("Anna", &day(0))));
    assert_eq!((one(&l, b)["prestate"].as_i64(), open("aperti"), open("scaduti")), (Some(2), 2, 1));
    // both out: a third is refused, whoever asks, and nothing is written
    for p in ["Anna", "Bea"] { assert_eq!(l.no("POST", "/api/loans", lend(p, &day(9))).0, 409); }
    assert_eq!(open("aperti"), 2);
    // back late: closed, never late again, its copy goes out again the same day
    l.post(&format!("/api/loans/{late}/return"), json!({}));
    let x = l.get(&format!("/api/loans?stato=chiusi&libro={b}"))["items"][0].clone();
    assert!(x["data_restituzione"] == day(0) && x["scaduto"] == 0 && x["data_scadenza"] == day(-1), "{x}");
    assert_eq!((one(&l, b)["prestate"].as_i64(), open("scaduti")), (Some(1), 0));
    l.post("/api/loans", lend("Bea", &day(9)));
    assert_eq!(l.no("POST", "/api/loans", lend("Carlo", "")).0, 409);
    // changing a closed loan does not open it again
    assert_eq!(l.call("PUT", &format!("/api/loans/{late}"), json!({ "data_scadenza": day(5) })).0, 409);
    assert_eq!((open("chiusi"), open("aperti")), (1, 2));
    l.post(&format!("/api/loans/{today}/return"), json!({}));
    assert_eq!(one(&l, b)["prestate"], 1);
}

// loan-review-0764.spec: valid new date kept, a date before the start refused and nothing changed, a late loan saved as it is
#[test]
fn the_due_date_of_a_loan_changes_with_care() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Uno" }));
    let x = id(&l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna", "data_prestito": day(-20), "data_scadenza": day(-5), "note": "copertina rovinata" })));
    let at = format!("/api/loans/{x}");
    let now = || l.get("/api/loans")["items"][0].clone();
    let whole = |d: &str| json!({ "data_scadenza": d, "note": "copertina rovinata", "contatto": "" });
    assert_eq!(l.no("PUT", &at, whole(&day(-21))).0, 422);
    assert_eq!(l.no("PUT", &at, whole("2026-02-30")).0, 422);
    assert_eq!(now()["data_scadenza"], day(-5));
    l.put(&at, whole(&day(-5)));
    assert_eq!(now()["scaduto"], 1);
    l.put(&at, whole(&day(14)));
    assert!(now()["data_scadenza"] == day(14) && now()["scaduto"] == 0);
    assert_eq!(l.call("PUT", "/api/loans/999", whole(&day(1))).0, 404);
    // loans-120-lifecycle L21: the note stays after the return
    l.post(&format!("{at}/return"), json!({}));
    assert_eq!(now()["note"], "copertina rovinata");
}

// mobile-api-staff.spec "saving one field leaves the other columns untouched", for a loan
#[test]
fn a_loan_field_that_is_not_sent_stays() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Uno" }));
    let x = id(&l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna", "contatto": "333", "data_prestito": day(-2), "data_scadenza": day(5), "note": "fragile" })));
    l.put(&format!("/api/loans/{x}"), json!({ "data_scadenza": day(9) }));
    let v = l.get("/api/loans")["items"][0].clone();
    assert!(v["data_scadenza"] == day(9) && v["note"] == "fragile" && v["contatto"] == "333", "{v}");
}

// ---- books -----------------------------------------------------------------

// migration-0.7.31-rating-cleanup
#[test]
fn stars_out_of_scale_become_none() {
    let l = lib();
    import(&l, "titolo;autori;rating\nA;X;0\nB;X;6\nC;X;1\nD;X;5\nE;X;9\nF;X;\n");
    let v = l.get("/api/books?sort=titolo");
    let got: Vec<_> = v["items"].as_array().unwrap().iter().map(|b| b["rating"].as_i64()).collect();
    assert_eq!(got, [None, None, Some(1), Some(5), None, None]);
}

// migration-0.7.31: what the index holds
#[test]
fn every_part_of_a_book_is_searched() {
    let l = lib();
    l.book(json!({ "titolo": "Se questo è un uomo", "sottotitolo": "Racconto", "isbn13": "9788806219352", "parole_chiave": "memoria testimonianza", "editori": ["Einaudi", "Adelphi"], "autori": [a("Primo Levi", "principale")] }));
    let two = l.book(json!({ "titolo": "Le città invisibili", "editori": ["Adelphi"], "autori": [a("Italo Calvino", "principale")], "descrizione": "<p>L&#039;orologio di Tom &amp; Jerry</p>" }));
    for q in ["se questo", "racconto", "primo levi", "einaudi", "9788806219352", "memoria"] { assert_eq!(find(&l, q), ["Se questo è un uomo"], "{q}"); }
    assert_eq!(find(&l, "adelphi").len(), 2, "the second publisher too");
    for q in ["calvino", "citta", "orologio", "\"tom & jerry\""] { assert_eq!(find(&l, q), ["Le città invisibili"], "{q}"); }
    for q in ["039", "amp;"] { assert!(find(&l, q).is_empty(), "{q}"); }
    l.del(&format!("/api/books/{two}"));
    assert!(find(&l, "calvino").is_empty());
}

// migration-0.7.31, 13-17: entities in a subtitle that comes from a file
#[test]
fn entities_in_an_imported_title_are_read() {
    let l = lib();
    import(&l, "titolo;sottotitolo;autori\nLibro Quattro;\"L&#039;orologio\";X\nLibro Cinque;\"Tom &amp; Jerry\";Y\n");
    assert_eq!(find(&l, "orologio"), ["Libro Quattro"]);
    assert_eq!(find(&l, "\"tom & jerry\""), ["Libro Cinque"]);
    assert!(find(&l, "039").is_empty() && find(&l, "amp").is_empty(), "the letters of an entity are not words");
}

// mobile-api-staff.unit, mobile-api-staff.spec: rules on input, absent keeps, null clears
#[test]
fn what_is_sent_changes_and_the_rest_stays() {
    let l = lib();
    let b = |k: &str, v: Value| { let mut x = json!({ "titolo": "x" }); x[k] = v; x };
    for (k, v) in [("titolo", json!("")), ("isbn13", json!("9788804668238")), ("isbn10", json!("0140328727")), ("data_acquisizione", json!("2026-02-30")), ("sottotitolo", json!(["array"]))] {
        let (s, e) = l.call("POST", "/api/books", b(k, v));
        assert!(s == 422 && e["data"]["field"] == k || e["field"] == k, "{k}: {s} {e}");
    }
    assert_eq!(count(&l), 0);
    let s1 = id(&l.post("/api/shelves", json!({ "scaffale": "A" })));
    let s2 = id(&l.post("/api/shelves", json!({ "scaffale": "B" })));
    l.book(json!({ "titolo": "Già lì", "posizione_id": s2 }));
    let n = l.book(json!({ "titolo": " Il nome ", "isbn13": "978-88-04-66823-7", "copie_totali": "3", "anno_pubblicazione": "2020", "sottotitolo": "Vecchio", "peso": 1.5, "collana": "Oscar", "posizione_id": s1,
        "autori": [a("Primo Levi", "principale"), a("Levi, Primo", "principale"), a("Anna Neri", "traduttore")], "editori": ["Mondadori"] }));
    let v = one(&l, n);
    assert!(v["titolo"] == "Il nome" && v["isbn13"] == "9788804668237" && v["isbn10"] == "8804668237" && v["copie_totali"] == 3 && v["anno_pubblicazione"] == 2020, "{v}");
    assert_eq!(who(&v), ["Primo Levi/principale", "Anna Neri/traduttore"], "one entry per person");
    let v = l.put(&format!("/api/books/{n}"), json!({ "sottotitolo": "Nuovo" }));
    assert!(v["sottotitolo"] == "Nuovo" && v["titolo"] == "Il nome" && v["peso"] == 1.5 && v["collana"] == "Oscar" && v["posizione_id"] == s1 && v["posizione_progressiva"] == 1 && who(&v).len() == 2 && pubs(&v) == ["Mondadori"], "{v}");
    let v = l.put(&format!("/api/books/{n}"), json!({ "sottotitolo": null, "collana": null, "editori": [], "posizione_id": s2 }));
    assert!(v["sottotitolo"].is_null() && v["collana"].is_null() && pubs(&v).is_empty() && v["posizione_progressiva"] == 2, "a new shelf gives a new place: {v}");
    let v = l.put(&format!("/api/books/{n}"), json!({ "autori": [{ "id": v["autori"][0]["id"], "ruolo": "principale" }, a("Nuovo", "principale")] }));
    assert_eq!(who(&v), ["Primo Levi/principale", "Nuovo/principale"]);
    // duplicate: refused, and it names the book that is there
    let (s, e) = l.call("POST", "/api/books", json!({ "titolo": "Doppio", "isbn10": "8804668237" }));
    assert!(s == 409 && e.to_string().contains("Il nome"), "{e}");
}

// mobile-api-staff.unit, 136: a title has at most 255 letters (what the web importer can store)
#[test]
fn a_title_is_not_endless() {
    let l = lib();
    l.book(json!({ "titolo": "a".repeat(255) }));
    assert_eq!(l.call("POST", "/api/books", json!({ "titolo": "a".repeat(256) })).0, 422);
}

// openurl-isbn-forms, mobile-api-staff.unit 192-202
#[test]
fn a_book_is_owned_under_any_form_of_its_isbn() {
    let l = lib();
    let t = |i: &str| l.get(&format!("/api/owned?isbn={}", enc(i)))["libro"]["titolo"].as_str().map(String::from);
    l.book(json!({ "titolo": "A", "isbn10": "8804668237" }));
    l.book(json!({ "titolo": "B", "isbn13": "9780306406157" }));
    // a book that only has the bare barcode, as its ISBN-10 or in full
    l.book(json!({ "titolo": "C", "ean": "9788807900389" }));
    for i in ["9788807900389", "8807900386"] { assert_eq!(t(i).as_deref(), Some("C"), "{i}"); }
    let gone = l.book(json!({ "titolo": "D", "isbn13": "9788806219352" }));
    l.del(&format!("/api/books/{gone}"));
    for i in ["9788804668237", "8804668237", "978-88-04-66823-7", "ISBN 978 88 04 66823 7"] { assert_eq!(t(i).as_deref(), Some("A"), "{i}"); }
    for i in ["0306406152", "9780306406157"] { assert_eq!(t(i).as_deref(), Some("B"), "{i}"); }
    for i in ["9788806219352", "8806219359", "9788804668238", "", "ciao"] { assert_eq!(t(i), None, "{i}"); }
    assert_eq!(isbn::variants("979-12-5992-055-3").0, None, "979 has no ISBN-10");
    assert_eq!(isbn::variants("0720642442524"), (None, None), "a record is no book");
    assert_eq!(isbn::variants("080442957X").1.as_deref(), Some("9780804429573"));
}

// full-test 18.10: 0, negative, empty and words are no number of pages
#[test]
fn a_book_has_at_least_one_page_or_none_said() {
    let l = lib();
    let n = l.book(json!({ "titolo": "Pagine" }));
    let p = |v: Value| { l.call("PUT", &format!("/api/books/{n}"), json!({ "numero_pagine": v })); one(&l, n)["numero_pagine"].clone() };
    assert_eq!((p(json!(1)), p(json!("350"))), (json!(1), json!(350)));
    assert!(p(json!("")).is_null());
    assert!(p(json!(0)).is_null(), "0 is not a number of pages");
}

// full-test 18.17 18.19 24.1 24.5 24.6 24.7
#[test]
fn empty_is_not_a_value() {
    let l = lib();
    let x = |t: &str, k: &str, v: &str| { let mut b = json!({ "titolo": t }); b[k] = json!(v); b };
    let (m, n) = (l.book(x("Uno", "ean", "")), l.book(x("Due", "ean", "")));
    assert!(one(&l, m)["ean"].is_null() && one(&l, n)["ean"].is_null() && one(&l, n)["isbn10"].is_null());
    l.put(&format!("/api/books/{m}"), json!({ "ean": "0720642442524", "isbn10": "8804668237" }));
    assert_eq!(l.no("POST", "/api/books", x("Tre", "ean", "0720642442524")).0, 409);
    assert_eq!(l.no("POST", "/api/books", x("Tre", "isbn10", "8804668237")).0, 409);
    l.del(&format!("/api/books/{m}"));
    l.book(json!({ "titolo": "Tre", "ean": "0720642442524", "isbn10": "8804668237" }));
    let place = |v: &str| l.put(&format!("/api/books/{n}"), json!({ "luogo_pubblicazione": v }))["luogo_pubblicazione"].clone();
    assert_eq!(place("   Malmö   "), "Malmö");
    assert_eq!(place("København & 's-Hertogenbosch"), "København & 's-Hertogenbosch");
    assert_eq!(place(&"x".repeat(255)), "x".repeat(255));
    assert!(place("   ").is_null());
}

// pr100-review-fixes: a record keeps its barcode apart from the ISBN; the bin frees both
#[test]
fn a_record_is_not_a_book() {
    let l = lib();
    let n = l.book(json!({ "titolo": "Nevermind", "tipo_media": "disco", "ean": "0720642442524", "numero_catalogo": "DGCD-24425", "parole_chiave": "grunge, rock", "anno_pubblicazione": 1991, "formato": "cd_audio" }));
    let v = l.put(&format!("/api/books/{n}"), json!({ "titolo": "Nevermind!" }));
    assert!(v["tipo_media"] == "disco" && v["ean"] == "0720642442524" && v["isbn13"].is_null() && v["isbn10"].is_null() && v["parole_chiave"] == "grunge, rock" && v["anno_pubblicazione"] == 1991, "{v}");
    // pr100-media-types
    for t in ["libro", "audiolibro", "dvd", "altro"] { assert_eq!(l.get(&format!("/api/books/{}", l.book(json!({ "titolo": t, "tipo_media": t }))))["tipo_media"], t); }
    assert_eq!(l.titles("/api/books?media=disco"), ["Nevermind!"]);
    assert!(!l.titles("/api/books?media=libro").contains(&"Nevermind!".to_string()));
}

// ---- search, order, filters ------------------------------------------------

// stack-090-review-fixes E1-E3 E5
#[test]
fn each_word_keeps_its_own_rule() {
    let l = lib();
    let e = id(&l.post("/api/publishers", json!({ "nome": "Casa" })));
    for t in ["Müller Bücherei", "Muller Bucherei", "Rossi", "Brücke", "Brucke", "Brücke senza"] {
        l.book(json!({ "titolo": t, "editori": if t.starts_with('B') && !t.ends_with("senza") { json!([e]) } else { json!([]) } }));
    }
    let both = ["Muller Bucherei", "Müller Bücherei"];
    for (q, want) in [("muller", &both[..]), ("MÜLLER", &both), ("\"Müller\"", &both[1..]), ("\"muller\"", &both[..1]), ("“müller bücherei”", &both[1..]), ("bucherei \"Muller\"", &both[..1]), ("\"Rossi\" muller", &[])] {
        assert_eq!(find(&l, q), want, "{q}");
    }
    assert_eq!(find(&l, "\"\"").len(), 6, "quotes alone filter nothing");
    let f = |q: &str| { let mut v = l.titles(&format!("/api/books?editore={e}&q={}", enc(q))); v.sort(); v };
    assert_eq!(f("\"Brücke\""), ["Brücke"]);
    assert_eq!(f("brucke"), ["Brucke", "Brücke"]);
}

// security-hardening-plugins (LIKE escaping): signs of the database are letters like the others
#[test]
fn percent_and_underscore_are_letters() {
    let l = lib();
    for t in ["100% cotone", "100 modi", "a_b", "axb", r"C:\libri"] { l.book(json!({ "titolo": t })); }
    assert_eq!(find(&l, "100%"), ["100% cotone"]);
    assert_eq!(find(&l, "a_b"), ["a_b"]);
    assert_eq!(find(&l, r"c:\lib"), [r"C:\libri"]);
    assert_eq!(find(&l, "%").len(), 1);
}

// mobile-api-staff-book-filters, mobile-api.spec: wanted, owned and reading state combine; unknown id is not found
#[test]
fn filters_combine() {
    let l = lib();
    let w = l.book(json!({ "titolo": "Voluto", "is_desiderata": 1 }));
    l.book(json!({ "titolo": "Letto", "stato_lettura": "letto", "lingua": "inglese" }));
    let mine = l.book(json!({ "titolo": "Mio" }));
    let t = |q: &str| { let mut v = l.titles(&format!("/api/books?{q}")); v.sort(); v };
    assert_eq!(t("stato=letto"), ["Letto"]);
    assert_eq!(t("stato="), ["Letto", "Mio", "Voluto"]);
    assert_eq!(t("desiderata=1"), ["Voluto"]);
    assert_eq!(t("desiderata=0&stato=letto"), ["Letto"]);
    assert!(t("desiderata=1&stato=letto").is_empty());
    assert_eq!(t("lingua=English"), ["Letto"]);
    assert_eq!(l.no("GET", "/api/books/99999", Value::Null).0, 404);
    l.del(&format!("/api/books/{w}"));
// asked twice, it is in the bin once; what never was is not found
    l.call("DELETE", &format!("/api/books/{w}"), Value::Null);
    assert_eq!(l.get("/api/books?cestino=1")["total"], 1);
    assert_eq!(l.no("DELETE", "/api/books/99999", Value::Null).0, 404);
    assert_eq!(l.no("GET", &format!("/api/books/{w}"), Value::Null).0, 404);
    l.post("/api/loans", json!({ "libro_id": mine, "persona": "Anna" }));
    assert_eq!(t("prestati=1"), ["Mio"]);
}

// full-test 18.12, migration-0.7.71-rc.1: by surname, no author last both ways, the pen name leads
#[test]
fn books_stand_by_the_surname_of_the_author() {
    let l = lib();
    let p = id(&l.post("/api/authors", json!({ "nome": "Charles Dodgson", "pseudonimo": "Lewis Carroll" })));
    l.book(json!({ "titolo": "Alice", "autori": [a("Zed Coauthor", "co-autore"), { "id": p, "ruolo": "principale" }] }));
    l.book(json!({ "titolo": "Zeta", "autori": [a("Anna Abate", "principale")] }));
    l.book(json!({ "titolo": "Beta", "autori": [a("Dario Bo", "principale")] }));
    l.book(json!({ "titolo": "Nessuno" }));
    assert_eq!(l.titles("/api/books?sort=autore"), ["Zeta", "Beta", "Alice", "Nessuno"]);
    assert_eq!(l.titles("/api/books?sort=autore&dir=desc"), ["Alice", "Beta", "Zeta", "Nessuno"]);
    assert_eq!(names::display("Charles Dodgson", "Lewis Carroll"), "Lewis Carroll (Charles Dodgson)");
    for q in ["carroll", "dodgson"] { assert_eq!(find(&l, q), ["Alice"]); }
}

// migration-0.7.71-rc.1 (row 2), resource-sync-canonical-loc C D F: the first credited author decides
#[test]
fn the_first_credited_author_decides_the_order() {
    let l = lib();
    let (first, second) = (id(&l.post("/api/authors", json!({ "nome": "Alfa Primo" }))), id(&l.post("/api/authors", json!({ "nome": "Beta Secondo" }))));
    l.book(json!({ "titolo": "Due principali", "autori": [{ "id": second, "ruolo": "principale" }, { "id": first, "ruolo": "principale" }] }));
    l.book(json!({ "titolo": "Quasi", "autori": [a("Rino Rana", "principale")] }));
    assert_eq!(l.titles("/api/books?sort=autore"), ["Quasi", "Due principali"], "Rana, then Secondo: the credit order, not the number");
    l.book(json!({ "titolo": "Solo coautori", "autori": [a("First Choice", "co-autore"), a("Second Aaa", "co-autore")] }));
    assert_eq!(l.titles("/api/books?sort=autore")[0], "Solo coautori", "Choice");
}

// mobile-collections: a book with a translator only has no author
#[test]
fn a_translator_is_not_the_author() {
    let l = lib();
    let n = l.book(json!({ "titolo": "Anonimo", "autori": [a("Aldo Abate", "traduttore")] }));
    l.book(json!({ "titolo": "Firmato", "autori": [a("Zoe Zeta", "principale")] }));
    assert_eq!(find(&l, "abate"), ["Anonimo"]);
    assert_eq!(who(&one(&l, n)), ["Aldo Abate/traduttore"]);
    assert_eq!(l.titles("/api/books?sort=autore"), ["Firmato", "Anonimo"], "it stands with the books without an author");
}

// migration-0.7.71-rc.1 row 2: a translator listed before a co-author does not take the co-author's place
#[test]
fn a_co_author_comes_before_a_translator() {
    let l = lib();
    l.book(json!({ "titolo": "A più mani", "autori": [a("Aldo Abate", "traduttore"), a("Zoe Zeta", "co-autore")] }));
    l.book(json!({ "titolo": "Metà", "autori": [a("Mario Mari", "principale")] }));
    assert_eq!(l.titles("/api/books?sort=autore"), ["Metà", "A più mani"]);
}

// quick-search-order-463: the alphabetical part
#[test]
fn numbers_in_titles_stand_in_their_order() {
    let l = lib();
    for t in ["Øresund", "Bog 10", "Aarhus", "Bog 2", "Zeitschrift"] { l.book(json!({ "titolo": t })); }
    assert_eq!(l.titles("/api/books?sort=titolo"), ["Aarhus", "Bog 2", "Bog 10", "Øresund", "Zeitschrift"]);
}
#[test]
fn danish_letters_stand_after_z_in_danish() {
    let l = lib();
    l.put("/api/settings", json!({ "lingua": "da" }));
    for t in ["Øresund", "Bog", "Aarhus", "Zeitschrift"] { l.book(json!({ "titolo": t })); }
    assert_eq!(l.titles("/api/books?sort=titolo"), ["Bog", "Zeitschrift", "Øresund", "Aarhus"]);
}

// full-test 18.7 17.4 18.16, mobile-collections genre
#[test]
fn a_genre_answers_for_its_branch_and_goes_only_when_empty() {
    let l = lib();
    let g = |n: &str, p: Value| id(&l.post("/api/genres", json!({ "nome": n, "parent_id": p })));
    let r = g("Radice prova", Value::Null);
    let (k, o) = (g("Figlio prova", json!(r)), g("Altro prova", Value::Null));
    let b = l.book(json!({ "titolo": "Nel figlio", "genere_id": k }));
    l.book(json!({ "titolo": "Nella radice", "genere_id": r }));
    let t = |i: i64| { let mut v = l.titles(&format!("/api/books?genere={i}")); v.sort(); v };
    assert_eq!((t(k), t(r), t(o).len()), (vec!["Nel figlio".to_string()], vec!["Nel figlio".into(), "Nella radice".into()], 0));
    let del = |i: i64| l.call("DELETE", &format!("/api/genres/{i}"), Value::Null).0;
    assert_eq!((del(k), del(r)), (409, 409), "in use");
    l.del(&format!("/api/books/{b}"));
    assert_eq!(del(k), 200, "a book in the bin does not hold it");
    assert_eq!(l.post(&format!("/api/books/{b}/restore"), Value::Null)["genere_id"], Value::Null);
    // mobile-api-copies-series: a genre is not put into its own descendant
    let c = g("Nipote prova", json!(o));
    assert_eq!(l.no("PUT", &format!("/api/genres/{o}"), json!({ "parent_id": c })).0, 422);
    assert_eq!(l.no("POST", "/api/genres/merge", json!({ "tieni": c, "altri": [o] })).0, 422);
}

// ---- people, publishers, series, shelves -----------------------------------

// migration-0.7.36-rc.1 B
#[test]
fn a_cell_of_names_is_split_where_it_says() {
    let s = |c: &str| names::split(c);
    assert_eq!(s("Mario Rossi"), ["Mario Rossi"]);
    assert_eq!(s("García Márquez, Gabriel José"), ["García Márquez, Gabriel José"]);
    assert_eq!(s("Mario Rossi, Gianni Verdi"), ["Mario Rossi, Gianni Verdi"]);
    assert_eq!(s("A; B | C"), ["A", "B", "C"]);
    assert_eq!(s("Costa e Silva"), ["Costa e Silva"]);
    assert_eq!(s("Robert E Howard; Simon &amp; Schuster"), ["Robert E Howard", "Simon & Schuster"]);
    assert_eq!(s("  ;  | "), [""; 0]);
}
// migration-0.7.36-rc.1 C: the same through a file; a known illustrator is reused, twice changes nothing
#[test]
fn contributors_of_a_file() {
    let l = lib();
    let known = id(&l.post("/api/authors", json!({ "nome": "Anna Nota", "pseudonimo": "Volpe" })));
    let f = "titolo;autori;illustratore;colorista\nFumetto;Costa e Silva;Anna Nota; Bruno Nuovo |;Carla Tinta\n".replace("Anna Nota; Bruno Nuovo |", "\"Anna Nota; Bruno Nuovo |\"");
    for _ in 0..2 { import(&l, &f); }
    let v = l.get("/api/books")["items"][0].clone();
    assert_eq!(who(&v), ["Costa e Silva/principale", "Anna Nota/illustratore", "Bruno Nuovo/illustratore", "Carla Tinta/colorista"]);
    assert_eq!((v["autori"][1]["id"].as_i64().unwrap(), count(&l), find(&l, "volpe").len()), (known, 1, 1));
}
#[test]
fn an_ampersand_written_as_entity_does_not_cut_a_name() {
    let l = lib();
    import(&l, "titolo;autori\nMarchio;\"Robert E Howard; Simon &amp; Schuster\"\n");
    assert_eq!(who(&l.get("/api/books")["items"][0]), ["Robert E Howard/principale", "Simon & Schuster/principale"]);
}

// full-test 7.4 8.3, mobile-api-copies-series: merging moves the books, joins double links and is searchable at once
#[test]
fn merging_people_and_publishers() {
    let l = lib();
    let mk = |k: &str, n: &str| id(&l.post(&format!("/api/{k}"), json!({ "nome": n })));
    let (x, y, z) = (mk("authors", "Autore Alfa"), mk("authors", "Autore Beta"), mk("authors", "Autore Gamma"));
    let (p, q) = (mk("publishers", "Casa Alfa"), mk("publishers", "Casa Beta"));
    let solo = l.book(json!({ "titolo": "Di Beta", "autori": [{ "id": y, "ruolo": "principale" }], "editori": [q] }));
    let both = l.book(json!({ "titolo": "Di tutti e due", "autori": [{ "id": x, "ruolo": "principale" }, { "id": y, "ruolo": "principale" }], "editori": [q, p] }));
    l.post("/api/authors/merge", json!({ "tieni": x, "altri": [y] }));
    l.post("/api/publishers/merge", json!({ "tieni": p, "altri": [q] }));
    assert_eq!(l.no("GET", &format!("/api/authors/{y}"), Value::Null).0, 404);
    l.get(&format!("/api/authors/{z}"));
    for b in [solo, both] { assert_eq!((who(&one(&l, b)), pubs(&one(&l, b))), (vec!["Autore Alfa/principale".into()], vec!["Casa Alfa"])); }
    assert_eq!((find(&l, "alfa").len(), find(&l, "beta")), (2, vec!["Di Beta".to_string()]), "only the title still says Beta");
    // 7.5: the new name and the biography are kept, and found
    let v = l.put(&format!("/api/authors/{x}"), json!({ "nome": "Autore Unito", "biografia": "E2E merged author biography." }));
    assert!(v["nome"] == "Autore Unito" && v["biografia"] == "E2E merged author biography." && find(&l, "unito").len() == 2);
}
// mobile-api-staff.spec: author duplicates
#[test]
fn two_authors_do_not_take_the_same_name() {
    let l = lib();
    let (_, y) = (l.post("/api/authors", json!({ "nome": "Primo Levi" })), id(&l.post("/api/authors", json!({ "nome": "Italo Calvino" }))));
    assert_eq!(l.call("PUT", &format!("/api/authors/{y}"), json!({ "nome": "Levi, Primo" })).0, 409);
}

// full-test 23.1-23.9, persistent-seed-crud, pr323 (one row per title)
#[test]
fn several_authors_and_publishers() {
    let l = lib();
    let n = l.book(json!({ "titolo": "Libro due editori", "autori": [a("Autore Uno", "principale")], "editori": ["P Uno", "P Due"] }));
    let t = l.book(json!({ "titolo": "Libro tre autori", "autori": [a("Autore Uno", "principale"), a("Autore Due", "principale"), a("Autore Tre", "principale")], "editori": ["P Uno"] }));
    assert_eq!(pubs(&one(&l, n)), ["P Uno", "P Due"]);
    assert_eq!(who(&one(&l, t)), ["Autore Uno/principale", "Autore Due/principale", "Autore Tre/principale"]);
    let v = one(&l, n);
    let ids: Vec<Value> = v["editori"].as_array().unwrap().iter().map(|e| e["id"].clone()).collect();
    let v = l.put(&format!("/api/books/{n}"), json!({ "editori": [ids[0], ids[1], "P Tre"] }));
    assert_eq!(pubs(&v), ["P Uno", "P Due", "P Tre"]);
    let third = v["editori"][2]["id"].as_i64().unwrap();
    let v = l.put(&format!("/api/books/{n}"), json!({ "editori": [ids[1], third] }));
    assert_eq!(pubs(&v), ["P Due", "P Tre"], "the second is the main one now");
    assert_eq!(l.titles(&format!("/api/books?editore={third}")), ["Libro due editori"]);
    assert!(l.titles(&format!("/api/books?editore={third}&q=tre%20autori")).is_empty());
}
// pr323: an author with two roles on a title is one row in the list
#[test]
fn a_title_is_listed_once() {
    let l = lib();
    l.book(json!({ "titolo": "Doppio ruolo", "autori": [a("Bruno Munari", "principale"), a("Bruno Munari", "illustratore")] }));
    let v = l.get("/api/books")["items"][0]["autori"][0]["id"].clone();
    let r = l.get(&format!("/api/books?autore={v}"));
    assert!(r["total"] == 1 && r["items"].as_array().unwrap().len() == 1 && l.get(&format!("/api/authors/{v}"))["libri"] == 1);
}

// mobile-api-copies-series, persistent-seed-crud, pr132-fix-regressions
#[test]
fn series_and_numbers() {
    let l = lib();
    let n = l.book(json!({ "titolo": "Primo volume", "collana": "Gialli", "numero_serie": "0" }));
    let m = l.book(json!({ "titolo": "Dieci", "collana": "gialli", "numero_serie": "10" }));
    l.book(json!({ "titolo": "Due", "collana": "Gialli", "numero_serie": "2" }));
    let v = one(&l, n);
    assert!(v["collana"] == "Gialli" && v["numero_serie"] == "0" && one(&l, m)["collana_id"] == v["collana_id"], "{v}");
    let s = v["collana_id"].as_i64().unwrap();
    assert_eq!(l.titles("/api/books?sort=collana"), ["Primo volume", "Due", "Dieci"]);
    assert_eq!(l.no("POST", "/api/series", json!({ "nome": "GIALLI" })).0, 409);
    assert_eq!(l.put(&format!("/api/series/{s}"), json!({ "nome": "GIALLI" }))["libri"], 3, "only the letters change");
    l.put(&format!("/api/books/{m}"), json!({ "collana": null }));
    assert_eq!(l.get(&format!("/api/series/{s}"))["libri"], 2);
    l.del(&format!("/api/series/{s}"));
    assert!(one(&l, n)["collana"].is_null() && count(&l) == 3);
}

// full-test 13.1 13.2 18.18
#[test]
fn shelves_take_words() {
    let l = lib();
    let v = l.post("/api/shelves", json!({ "scaffale": "E2ESHELF", "mensola": "Terzo ripiano, sinistra" }));
    assert_eq!(v["mensola"], "Terzo ripiano, sinistra");
    assert_eq!(l.no("POST", "/api/shelves", json!({ "scaffale": "E2ESHELF", "mensola": "Terzo ripiano, sinistra" })).0, 409);
    let b = l.book(json!({ "titolo": "Sul ripiano", "posizione_id": v["id"] }));
    assert_eq!(one(&l, b)["posizione"], "E2ESHELF · Terzo ripiano, sinistra");
}

// ---- text and languages ----------------------------------------------------

// pr323-behavioral-contracts A; full-test 18.11
#[test]
fn descriptions_become_plain() {
    for (i, o) in [("", ""), ("<p>Hello&nbsp; world &amp; friends</p>", "Hello world & friends"), ("<div>One<br>Two</div><p>Three</p>", "One\nTwo\n\nThree"), ("Alpha   Beta\t Gamma", "Alpha Beta Gamma"), ("<strong>Bold</strong> and <em>clear</em>", "Bold and clear")] {
        assert_eq!(text::html_to_plain(i), o, "{i}");
    }
    let l = lib();
    let n = l.book(json!({ "titolo": "Descritto", "descrizione": "<p>desc<strong> 1789</strong></p>" }));
    assert_eq!(one(&l, n)["descrizione"], "desc 1789");
    assert_eq!(find(&l, "\"desc 1789\""), ["Descritto"]);
    assert!(l.put(&format!("/api/books/{n}"), json!({ "descrizione": null }))["descrizione"].is_null());
}
// seo-audit B
#[test]
fn languages_by_any_name() {
    for (i, o) in [("italiano", "Italiano"), ("Inglese", "English"), ("italiano, inglese", "Italiano, English"), ("ita", "Italiano"), ("", "")] { assert_eq!(lang::normalize(i), o, "{i}"); }
}
#[test]
fn two_languages_joined_by_and() {
    assert_eq!(lang::normalize("Italiano e Francese"), "Italiano, Français");
}

// ---- files in and out ------------------------------------------------------

// review-0.9.7-beta4-imports A: a number in a file never decides alone
#[test]
fn a_number_in_a_file_never_decides_alone() {
    let l = lib();
    for h in ["Book Id", "codice", "code", "id"] {
        let m = l.book(json!({ "titolo": format!("Mio {h}") }));
        let n = count(&l);
        let r = import(&l, &format!("{h};titolo;autori\n{m};Da un altro programma {h};Autore {h}\n"));
        assert!(one(&l, m)["titolo"] == format!("Mio {h}") && count(&l) == n + 1 && r["nuovi"] == 1, "{h}: {r}");
    }
    let m = l.book(json!({ "titolo": "Stesso titolo" }));
    let n = count(&l);
    import(&l, &format!("Book Id;titolo;anno_pubblicazione\n{m};Stesso titolo;1999\n"));
    assert!(count(&l) == n && one(&l, m)["anno_pubblicazione"] == 1999);
    // title and ISBN both of another book
    let m = l.book(json!({ "titolo": "Altra installazione", "isbn13": "9788807900389" }));
    import(&l, &format!("id;isbn13;titolo\n{m};9788806219352;Libro di un altro\n"));
    assert!(one(&l, m)["isbn13"] == "9788807900389" && one(&l, m)["titolo"] == "Altra installazione" && count(&l) == n + 2);
    // the ISBN wins over the number
    let (d, o) = (l.book(json!({ "titolo": "Esca" })), l.book(json!({ "titolo": "Padrone", "isbn13": "9780306406157" })));
    import(&l, &format!("id;isbn13;titolo\n{d};9780306406157;Padrone nuovo\n"));
    assert!(one(&l, d)["titolo"] == "Esca" && one(&l, o)["titolo"] == "Padrone nuovo");
}
// the same, "without an ISBN on either side the authors tell"
#[test]
fn the_same_title_by_somebody_else_is_another_book() {
    let l = lib();
    let m = l.book(json!({ "titolo": "Poesie", "autori": [a("Jane Austen", "principale")] }));
    import(&l, &format!("id;titolo;autori\n{m};Poesie;Frank Herbert\n"));
    assert_eq!(who(&one(&l, m)), ["Jane Austen/principale"], "my book keeps its author");
    assert_eq!(count(&l), 2);
}
// A2: my own list, corrected in a spreadsheet, comes back on the same books
#[test]
fn a_corrected_title_comes_back_on_its_book() {
    let l = lib();
    let m = l.book(json!({ "titolo": "Tipo con codice", "isbn13": "9788807900389" }));
    import(&l, &format!("id;isbn13;titolo\n{m};9788807900389;Typo con codice\n"));
    assert!(one(&l, m)["titolo"] == "Typo con codice" && count(&l) == 1);
    let m = l.book(json!({ "titolo": "Tipo con autore", "autori": [a("Giulia Verdi", "principale")] }));
    import(&l, &format!("id;titolo;autori\n{m};Typo con autore;\"Giulia Verdi;Un Altro\"\n"));
    assert_eq!((one(&l, m)["titolo"].as_str().unwrap(), count(&l)), ("Tipo con autore", 3), "unlike Pinakes: number and author are not enough, or one Murakami would overwrite another");
}
#[test]
fn another_isbn_is_another_edition() {
    let l = lib();
    let m = l.book(json!({ "titolo": "ISBN sbagliato", "isbn13": "9788807900389" }));
    import(&l, &format!("id;isbn13;titolo\n{m};9788806219352;ISBN sbagliato\n"));
    assert_eq!((one(&l, m)["isbn13"].as_str().unwrap(), count(&l)), ("9788807900389", 2), "unlike Pinakes: a number in a file is not trusted against a code");
}

// review-0.9.7-beta4-imports B, pr166-167-coverage (covers): completing keeps the cover, fills a missing one
#[test]
fn covers_from_the_web() {
    let ol = br#"{"title":"Fantastic Mr. Fox","covers":[8739161]}"#.to_vec();
    let mut big = picture();
    big.resize(10 * 1024 * 1024 + 1, 0);
    let l = web("it", vec![("openlibrary.org/isbn", 200, ol), ("covers.openlibrary.org", 200, picture()), ("img.example/tiny", 200, PNG.to_vec()), ("img.example/svg", 200, b"<svg xmlns='http://www.w3.org/2000/svg'/>".repeat(20)), ("img.example/big", 200, big), ("img.example/down", 0, vec![])]);
    let n = l.book(json!({ "titolo": "Volpe", "isbn13": "9780140328721" }));
    let r = l.post(&format!("/api/books/{n}/enrich"), Value::Null);
    assert!(r["completati"].as_array().unwrap().contains(&json!("copertina_url")) && l.file(&format!("/api/covers/{n}")) == picture(), "{r}");
    let (s, v) = l.send(&format!("/api/books/{n}/cover"), PNG);
    assert_eq!(s, 200);
    let mine = v["copertina"].clone();
    l.post(&format!("/api/books/{n}/enrich"), Value::Null);
    assert_eq!(one(&l, n)["copertina"], mine, "the picture put by hand stays");
    // a refused address keeps the old cover and leaves nothing behind
    for u in ["https://img.example/tiny", "https://img.example/svg", "https://img.example/big", "https://img.example/down", "https://img.example/none", "javascript:alert(1)", ""] {
        assert!(l.call("POST", &format!("/api/books/{n}/cover-url"), json!({ "url": u })).0 >= 400, "{u}");
        assert_eq!((&one(&l, n)["copertina"], l.file(&format!("/api/covers/{n}"))), (&mine, PNG.to_vec()), "{u}");
    }
    assert_eq!(std::fs::read_dir(l.1.join("copertine")).unwrap().count(), 1);
    // swal-books: a book without ISBN says why it has no cover
    let m = l.book(json!({ "titolo": "Senza codice" }));
    assert_eq!(l.no("POST", &format!("/api/books/{m}/enrich"), Value::Null), (422, "Il libro non ha un ISBN.".into()));
    assert_eq!(l.get("/api/books?senza_copertina=1")["total"], 1);
}

// mobile-api-imports: the line of the file, also after a cell of several lines, also at the end
#[test]
fn a_wrong_row_says_its_line() {
    let l = lib();
    let r = import(&l, "titolo;autori;isbn13;descrizione\nUno;A;9788807900389;\"riga\nriga\nriga\"\n;Senza Titolo;;\nDue;B;9788806219352;\n;Ultima;;\n");
    let e = r["errori"].as_array().unwrap();
    assert!(r["nuovi"] == 2 && e.len() == 2, "{r}");
    assert_eq!((e[0]["riga"].as_i64(), e[1]["riga"].as_i64()), (Some(5), Some(7)), "{r}");
    assert!(l.send("/api/import?esegui=1", b"%PDF-1.4 \x00\x01").0 >= 400);
    assert!(l.send("/api/import?esegui=1", b"").0 >= 400);
    // the preview writes nothing
    let (s, p) = l.send("/api/import", b"titolo;autori\nTre;C\n");
    assert!(s == 200 && p["nuovi"] == 1 && count(&l) == 2);
}

// user-import: Windows-1252, and a file whose cells hold more commas than semicolons
#[test]
fn files_of_old_spreadsheets() {
    let l = lib();
    let (s, r) = l.send("/api/import?esegui=1", b"titolo;autori\nCaff\xe8;Latino\n");
    assert!(s == 200 && r["nuovi"] == 1 && l.titles("/api/books") == ["Caffè"], "{r}");
    import(&l, "titolo;autori;editore;descrizione\nViale;Uno;Casa;Via Roma 1, int. 3, scala B, piano 2, 00100 Roma, RM\nPiazza;Due;Casa;Piazza Dante 5, int. 1, scala A, piano 1, 20100 Milano, MI\n");
    assert_eq!(l.get("/api/books?q=viale")["items"][0]["descrizione"], "Via Roma 1, int. 3, scala B, piano 2, 00100 Roma, RM");
    assert_eq!(count(&l), 3);
}

/// Records of a CSV as a person's spreadsheet counts them.
fn records(b: &[u8]) -> Vec<csv::StringRecord> {
    csv::ReaderBuilder::new().delimiter(b';').has_headers(false).from_reader(b.strip_prefix(b"\xef\xbb\xbf").expect("BOM")).into_records().map(|r| r.unwrap()).collect()
}
// full-test 10.4 18.6, pr100-review-fixes, pr100-media-types: one record per book chosen
#[test]
fn the_export_holds_the_books_chosen() {
    let l = lib();
    let ids: Vec<i64> = ["Uno", "Due", "Tre"].iter().map(|t| l.book(json!({ "titolo": t, "tipo_media": if *t == "Due" { "disco" } else { "libro" }, "descrizione": "prima riga\nseconda \"tra virgolette\"; fine" }))).collect();
    let some = records(&l.file(&format!("/api/export?formato=csv&ids={},{}", ids[0], ids[1])));
    let all = records(&l.file("/api/export?formato=csv"));
    assert_eq!((some.len(), all.len()), (3, 4));
    let (t, m) = (some[0].iter().position(|h| h == "titolo").unwrap(), some[0].iter().position(|h| h == "tipo_media").unwrap());
    let mut got: Vec<(&str, &str)> = some[1..].iter().map(|r| (&r[t], &r[m])).collect();
    got.sort();
    assert_eq!(got, [("Due", "disco"), ("Uno", "libro")]);
}

// security-hardening-files-updater: formulas are defused on the way out and restored on the way in
#[test]
fn formulas_go_out_as_text_and_come_back() {
    let l = lib();
    for (t, w) in [("=SUM(A1)", "-Anon"), ("'Twas the night", "Flann O'Brien"), ("@note", "+Uno")] { l.book(json!({ "titolo": t, "autori": [a(w, "principale")] })); }
    let tsv = l.file("/api/export?formato=librarything");
    let s = String::from_utf8(tsv.clone()).unwrap();
    assert!(s.contains("'=SUM(A1)") && s.contains("'-Anon") && !s.contains("''Twas"), "{s}");
    for f in [tsv, l.file("/api/export?formato=csv")] {
        let m = lib();
        let (st, r) = m.send("/api/import?esegui=1", &f);
        assert!(st == 200 && r["nuovi"] == 3, "{r}");
        let mut v: Vec<String> = m.get("/api/books")["items"].as_array().unwrap().iter().map(|b| format!("{} {}", b["titolo"].as_str().unwrap(), b["autori"][0]["nome"].as_str().unwrap())).collect();
        v.sort();
        assert_eq!(v, ["'Twas the night Flann O'Brien", "=SUM(A1) -Anon", "@note +Uno"]);
    }
}

// pr166-167-coverage, security-hardening-files-updater, security-hardening-plugins: copies of the library
#[test]
fn a_copy_that_is_not_one_changes_nothing() {
    let l = lib();
    let n = l.book(json!({ "titolo": "Resta" }));
    l.send(&format!("/api/books/{n}/cover"), PNG);
    let zip = |files: &[(&str, &[u8])]| {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        for (k, v) in files { z.start_file(*k, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(v).unwrap(); }
        z.finish().unwrap().into_inner()
    };
    for bad in [b"".to_vec(), b"PK\x03\x04rotto".to_vec(), zip(&[]), zip(&[("altro.txt", b"x")]), zip(&[("biblioteca.db", b"non e' un database")])] {
        let (s, v) = l.send("/api/restore", &bad);
        assert!((400..500).contains(&s), "{s} {v}");
        assert_eq!((l.titles("/api/books"), l.file(&format!("/api/covers/{n}"))), (vec!["Resta".to_string()], PNG.to_vec()));
    }
    // names that leave the folder of the covers
    let good = l.file("/api/backup");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(good)).unwrap();
    let mut db = vec![];
    std::io::Read::read_to_end(&mut z.by_name("biblioteca.db").unwrap(), &mut db).unwrap();
    // two books name the two pictures: one is a picture, the other is not
    let f = l.1.join("prova.db");
    std::fs::write(&f, &db).unwrap();
    {
        let c = rusqlite::Connection::open(&f).unwrap();
        c.execute("UPDATE libri SET copertina = 'ok-1.png'", []).unwrap();
        c.execute("INSERT INTO libri (titolo, copertina) VALUES ('Finta', 'finta.png'), ('Fuori', '../sopra.png')", []).unwrap();
    }
    let db = std::fs::read(&f).unwrap();
    let (s, _) = l.send("/api/restore", &zip(&[("biblioteca.db", &db), ("copertine/../fuori.png", PNG), ("../sopra.png", PNG), ("copertine/ok-1.png", PNG), ("copertine/finta.png", b"<script>")]));
    assert_eq!(s, 200);
    assert!(l.1.join("copertine/ok-1.png").exists() && !l.1.join("fuori.png").exists() && !l.1.parent().unwrap().join("sopra.png").exists() && !l.1.join("copertine/finta.png").exists());
    for bad in ["", ".", "..", "../x.png", "a/b.png", "x.zip", "x.png\n", "copertine-altre/../x.png"] { assert!(!exchange::safe_name(bad), "{bad:?}"); }
}

// plugin-settings-save-failure-reported, settings-themes-hardening: kept whole or not at all; empty goes back to none
#[test]
fn settings_are_never_half_saved() {
    let l = lib();
    let s = |k: &str| l.get("/api/settings")[k].as_str().unwrap_or("").to_string();
    assert_eq!(s("google_key"), "");
    l.put("/api/settings", json!({ "google_key": " AIza-1 ", "custom_key": "k1" }));
    assert_eq!((s("google_key"), s("custom_key")), ("AIza-1".into(), "k1".into()));
    assert_eq!(l.no("PUT", "/api/settings", json!({ "custom_key": "k2", "custom_url": "http://example.org", "google_key": "AIza-2" })).0, 422);
    assert_eq!((s("google_key"), s("custom_key"), s("custom_url")), ("AIza-1".into(), "k1".into(), "".into()));
    l.put("/api/settings", json!({ "google_key": "" }));
    assert_eq!((s("google_key"), s("custom_key")), ("".into(), "k1".into()));
}

// ---- catalogues ------------------------------------------------------------

const M21: &str = r#"<record xmlns="http://www.loc.gov/MARC21/slim">
<datafield tag="245"><subfield code="a">Se questo è un uomo /</subfield></datafield>
<datafield tag="100"><subfield code="a">Levi, Primo,</subfield></datafield>
<datafield tag="250"><subfield code="a">2. ed. /</subfield></datafield>
<datafield tag="264"><subfield code="a">Torino :</subfield><subfield code="b">Einaudi,</subfield><subfield code="c">2014</subfield></datafield>
<datafield tag="700"><subfield code="a">Segre, Cesare,</subfield><subfield code="e">editor.</subfield></datafield>
<datafield tag="700"><subfield code="a">Rossi, Mario,</subfield><subfield code="4">trl</subfield></datafield>
<datafield tag="700"><subfield code="a">Bianchi, Anna,</subfield><subfield code="e">illustrator</subfield></datafield>
<datafield tag="700"><subfield code="a">Verdi, Luca,</subfield></datafield>
<datafield tag="700"><subfield code="a">Neri, Paola,</subfield><subfield code="e">joint author.</subfield></datafield></record>"#;

// scrape-edition-editor-alignment: SBN with the role in brackets, Open Library, a service of one's own
#[test]
fn sbn_and_open_library_name_the_roles() {
    let b = scrape::sbn_full(&json!({ "titolo": "Libro / Autore", "pubblicazione": "Torino : Einaudi, 2014", "edizione": "3. ed.", "nomi": ["[Autore]  Hugo, Victor <1802-1885>", "[Curatore]  Gagliardi, Antonio <1943- >", "[Autore dell'introduzione]  Perrella, Silvio", "[Traduttore]  Picchi, Mario <1927-1996>, anche introduzione", "[Illustratore] Doré, Gustave"] }));
    assert_eq!(who(&json!(b)), ["Victor Hugo/principale", "Antonio Gagliardi/curatore", "Mario Picchi/traduttore", "Gustave Doré/illustratore"]);
    assert!(b["edizione"] == "3. ed." && b["luogo_pubblicazione"] == "Torino" && b["editori"] == json!(["Einaudi"]));
    let b = scrape::sbn_full(&json!({ "titolo": "Libro", "pubblicazione": "[S.l.] : Einaudi, 2014" }));
    assert!(!b.contains_key("luogo_pubblicazione") && b["anno_pubblicazione"] == 2014);
    for u in ["[S.l.]", "S.l. :", "[Place of publication not identified] :", "[Luogo di pubblicazione non identificato]", "sine loco", "[o.O.]"] { assert_eq!(text::clean_place(u), "", "{u}"); }
    assert_eq!(text::clean_place("[Torino] :"), "Torino");
    assert_eq!(text::places(&["Roma", "Roma", "[s.l.]", "Bari"].map(String::from)), "Roma, Bari");
    let e = br#"{"title":"Libro","publish_places":["Torino",{"name":"Milano"}," "],"contributions":["Tony Ross (Illustrator)","Segre, Cesare, writer of supplementary textual content"],"contributors":[{"role":"Editor","name":"Anna Bianchi"},{"role":"Translator","name":"Mario Rossi"},{"role":"Printer","name":"Ugo Tipo"}]}"#;
    let b = scrape::open_library(&Fake(vec![("/isbn/", 200, e.to_vec())]), "9780306406157").unwrap().unwrap();
    let mut p = who(&json!(b));
    p.sort();
    assert_eq!(p, ["Anna Bianchi/curatore", "Mario Rossi/traduttore", "Tony Ross/illustratore"]);
    assert_eq!(b["luogo_pubblicazione"], "Torino, Milano");
}
#[test]
fn a_service_of_ones_own_in_two_languages() {
    let ask = |b: &str| scrape::by_isbn(&Fake(vec![("api.example.org", 200, b.as_bytes().to_vec())]), "9788807900389", &Keys { custom_url: Some("https://api.example.org".into()), ..Default::default() }).unwrap()["libro"].clone();
    let b = ask(r#"{"data":{"titolo":"Libro","edizione":"2","luogo_pubblicazione":"Lund","curatori":["Anna Bianchi"],"traduttore":"Mario Rossi","copertina_url":"https://example.org/c.jpg","data_pubblicazione":"2013"}}"#);
    assert!(b["edizione"] == "2" && b["luogo_pubblicazione"] == "Lund" && b["copertina_url"] == "https://example.org/c.jpg" && b["anno_pubblicazione"] == 2013, "{b}");
    assert_eq!(who(&b), ["Anna Bianchi/curatore", "Mario Rossi/traduttore"]);
    // one publisher, editor in English, a name that is no name
    let b = ask(r#"{"data":{"title":"Book","edition":2,"editor":["Anna Bianchi",7,["x"]," "],"translator":["Mario \t  Rossi"],"illustrator":{"x":3}}}"#);
    assert!(b["edizione"] == "2" && who(&b) == ["Anna Bianchi/curatore", "Mario Rossi/traduttore"], "{b}");
}
// the same file, MARC part: the national libraries are asked here too
#[test]
fn marc_records_name_the_roles() {
    let b = json!(scrape::marc21(M21.as_bytes()).unwrap().unwrap());
    let mut p = who(&b);
    p.sort();
    assert_eq!(p, ["Anna Bianchi/illustratore", "Cesare Segre/curatore", "Luca Verdi/principale", "Mario Rossi/traduttore", "Paola Neri/principale", "Primo Levi/principale"], "{b}");
    assert!(b["edizione"] == "2. ed." && b["luogo_pubblicazione"] == "Torino" && b["titolo"] == "Se questo è un uomo");
}
#[test]
fn an_unknown_place_leaves_the_other_field() {
    let r = r#"<record><datafield tag="245"><subfield code="a">X</subfield></datafield><datafield tag="264"><subfield code="a">[S.l.] :</subfield></datafield><datafield tag="260"><subfield code="a">Torino :</subfield></datafield></record>"#;
    assert_eq!(scrape::marc21(r.as_bytes()).unwrap().unwrap().get("luogo_pubblicazione"), Some(&json!("Torino")));
    let r = r#"<record><datafield tag="200"><subfield code="a">X</subfield></datafield><datafield tag="214"><subfield code="a">[S.l.]</subfield></datafield><datafield tag="210"><subfield code="a">Milano</subfield></datafield></record>"#;
    assert_eq!(scrape::unimarc(r.as_bytes()).unwrap().unwrap().get("luogo_pubblicazione"), Some(&json!("Milano")));
}
#[test]
fn unimarc_codes() {
    let f = |t: &str, a: &str, b: &str, c: &str| format!(r#"<datafield tag="{t}"><subfield code="a">{a}</subfield><subfield code="b">{b}</subfield>{}</datafield>"#, if c.is_empty() { String::new() } else { format!(r#"<subfield code="4">{c}</subfield>"#) });
    let r = |people: String| json!(scrape::unimarc(format!(r#"<record><datafield tag="200"><subfield code="a">Il fu Mattia Pascal</subfield></datafield><datafield tag="205"><subfield code="a">13. ed.</subfield></datafield><datafield tag="210"><subfield code="a">Milano</subfield><subfield code="c">Feltrinelli</subfield><subfield code="d">2013</subfield></datafield>{people}</record>"#).as_bytes()).unwrap().unwrap());
    let b = r(f("700", "Pirandello", "Luigi", "070") + &f("702", "Gagliardi", "Antonio", "340") + &f("702", "Rossi", "Mario", "730") + &f("702", "Neri", "Ugo", "080"));
    assert_eq!(who(&b), ["Luigi Pirandello/principale", "Antonio Gagliardi/curatore", "Mario Rossi/traduttore"]);
    assert!(b["edizione"] == "13. ed." && b["luogo_pubblicazione"] == "Milano" && b["anno_pubblicazione"] == 2013);
}
// the same file: a composer (UNIMARC 230) stays an author
#[test]
fn a_composer_is_an_author() {
    let r = r#"<record><datafield tag="200"><subfield code="a">Musiche</subfield></datafield><datafield tag="701"><subfield code="a">Rota</subfield><subfield code="b">Nino</subfield><subfield code="4">230</subfield></datafield></record>"#;
    assert_eq!(who(&json!(scrape::unimarc(r.as_bytes()).unwrap().unwrap())), ["Nino Rota/principale"]);
}

// security-hardening-network 7 8 88, security-audit-proxy-image, plugin-audit-hardening-regressions
#[test]
fn answers_of_strangers_are_read_with_care() {
    struct Spy(std::sync::Mutex<Vec<String>>, String);
    impl Fetch for Spy {
        fn get(&self, u: &str, _: Key) -> Result<Page, String> {
            self.0.lock().unwrap().push(u.into());
            Ok(if u.contains("/isbn/") { Page { status: 200, bytes: json!({ "title": "X", "authors": [{ "key": self.1 }] }).to_string().into_bytes() } } else { Page { status: 200, bytes: br#"{"name":"Roald Dahl"}"#.to_vec() } })
        }
    }
    let asked = |k: &str| { let s = Spy(Default::default(), k.into()); let b = scrape::open_library(&s, "9780140328721").unwrap().unwrap(); (s.0.into_inner().unwrap().len(), who(&json!(b))) };
    assert_eq!(asked("/authors/OL23919A"), (2, vec!["Roald Dahl/principale".to_string()]));
    for bad in ["@evil.example/x", "/authors/OL1A/../../admin", "/authors/OL1A?x=1", "/authors/OL1A\n", "/works/OL1W", ""] { assert_eq!(asked(bad), (1, vec![]), "{bad:?}"); }
    for no in ["64:ff9b::7f00:1", "100.64.0.1", "127.0.0.1", "10.0.0.1", "::ffff:10.0.0.1", "fe80::1", "fd00::1", "169.254.169.254", "0.0.0.0"] { assert!(!scrape::public(no.parse().unwrap()), "{no}"); }
    for yes in ["93.184.216.34", "2606:2800:220:1:248:1893:25c8:1946"] { assert!(scrape::public(yes.parse().unwrap()), "{yes}"); }
    for no in ["https://example.org:8443/a", "https://u:p@example.org/", "ftp://example.org/", "http://10.0.0.1/"] { assert!(scrape::allowed(&url::Url::parse(no).unwrap()).is_err(), "{no}"); }
    // no file of this computer enters through a record
    let l = lib();
    let secret = l.1.join("segreto.txt");
    std::fs::write(&secret, "SEGRETO").unwrap();
    let x = format!(r#"<!DOCTYPE r [<!ENTITY s SYSTEM "file://{}">]><record><datafield tag="200"><subfield code="a">Titolo &s;</subfield></datafield></record>"#, secret.display());
    if let Ok(Some(b)) = scrape::unimarc(x.as_bytes()) { assert!(!json!(b).to_string().contains("SEGRETO")); }
    let ok = scrape::unimarc(br#"<record><datafield tag="200"><subfield code="a">Titolo</subfield></datafield></record>"#).unwrap().unwrap();
    assert_eq!(ok["titolo"], "Titolo");
    assert!(scrape::image_kind(b"<svg xmlns='http://www.w3.org/2000/svg'>").is_none() && scrape::image_kind(PNG).unwrap().1 == "image/png");
}

const FOX: &str = r#"{"title":"Fantastic Mr. Fox","publishers":["Puffin Books"],"publish_date":"October 1, 2007","authors":[{"key":"/authors/OL34184A"}],"covers":[8739161],"isbn_13":["9780140328721"]}"#;
// multisource-scraping 2 3 8, full-test 4.1-4.3 5.3 5.4: looked up, saved, there; the second time refused
#[test]
fn looked_up_saved_and_not_twice() {
    let l = web("it", vec![("/isbn/9780140328721", 200, FOX.into()), ("/authors/OL34184A", 200, br#"{"name":"Roald Dahl"}"#.to_vec()), ("covers.openlibrary.org", 200, picture()),
        ("search.json?isbn=9788804671664", 200, br#"{"briefRecords":[{"codiceIdentificativo":"IT1","titolo":"E2E Italian catalogue fixture / E2E Author"}]}"#.to_vec()),
        ("full.json?bid=IT1", 200, br#"{"titolo":"E2E Italian catalogue fixture / E2E Author","autorePrincipale":"Author, E2E","pubblicazione":"Milano : E2E Editore, 2016","classificazioneDewey":"188 (21.) STOICISMO","nomi":[]}"#.to_vec())]);
    let v = l.get("/api/lookup?isbn=9780140328721")["libro"].clone();
    assert!(v["titolo"] == "Fantastic Mr. Fox" && who(&v) == ["Roald Dahl/principale"] && v["editori"][0] == "Puffin Books" && v["anno_pubblicazione"] == 2007 && v["isbn13"] == "9780140328721" && v["copertina_url"].is_string(), "{v}");
    let n = l.book(v.clone());
    assert!(one(&l, n)["tipo_media"] == "libro" && l.file(&format!("/api/covers/{n}")) == picture());
    assert_eq!(l.no("POST", "/api/books", v).0, 409);
    let v = l.get("/api/lookup?isbn=9788804671664")["libro"].clone();
    assert!(v["titolo"] == "E2E Italian catalogue fixture" && v["editori"][0] == "E2E Editore" && v["anno_pubblicazione"] == 2016 && v["classificazione_dewey"] == "188" && who(&v) == ["E2E Author/principale"], "{v}");
    l.book(v);
    assert_eq!(l.titles("/api/books?dewey=188"), ["E2E Italian catalogue fixture"]);
    assert_eq!(count(&l), 2);
}

// loans-120-boundaries B03: ninety days across New Year
#[test]
fn ninety_days_across_the_year() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Lungo" }));
    l.post("/api/loans", json!({ "libro_id": b, "persona": "Anna", "data_prestito": "2026-11-15", "data_scadenza": "2027-02-13" }));
    let v = l.get("/api/loans")["items"][0].clone();
    assert!(v["data_prestito"] == "2026-11-15" && v["data_scadenza"] == "2027-02-13" && catalog::is_date("2028-02-29") && !catalog::is_date("2027-02-29"), "{v}");
}

// multilang-install-i18n: the genres of a new library are in the language chosen first
#[test]
fn a_new_library_has_genres_in_its_language() {
    for (l, want) in [("it", ["Prosa", "Poesia", "Teatro", "Narrativa", "Divulgativa"]), ("en", ["Prose", "Poetry", "Theatre", "Narrative", "Non-fiction"]), ("de", ["Prosa", "Lyrik", "Theater", "Erzählung", "Sachbuch"]), ("fr", ["Prose", "Poésie", "Théâtre", "Récit", "Essai"]), ("da", ["Prosa", "Poesi", "Teater", "Skønlitteratur", "Faglitteratur"]), ("es", ["Prosa", "Poesía", "Teatro", "Narrativa", "Divulgativa"]), ("ca", ["Prosa", "Poesia", "Teatre", "Narrativa", "Divulgativa"])] {
        let x = web(l, vec![]);
        for (i, n) in want.iter().enumerate() { assert_eq!(x.get(&format!("/api/genres/{}", i + 1))["nome"], *n, "{l}"); }
        // and so are the groups that can be added, and the page made to be printed
        let comics = x.get("/api/genres/groups")["items"].as_array().unwrap().iter().find(|g| g["id"] == "fumetti").unwrap()["nome"].clone();
        assert_eq!(comics, match l { "it" => "Fumetti", "en" => "Comics", "fr" => "Bandes dessinées", "de" => "Comics", "da" => "Tegneserier", "es" => "Cómics", _ => "Còmics" });
    }
}
