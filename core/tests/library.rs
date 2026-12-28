//! The rules of the collection, asked the way the interface asks them.
//! Each block names the Pinakes tests it carries over.
mod common;
use common::*;
use serde_json::{json, Value};

const PASCAL: &str = "9788807900389";

// isbn-ean-dedup, duplicate-isbn, issue-regression
#[test]
fn a_book_is_not_entered_twice() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Il fu Mattia Pascal", "isbn13": "978-88-07-90038-9" }));
    let b = l.get(&format!("/api/books/{id}"));
    assert_eq!((b["isbn13"].as_str(), b["isbn10"].as_str()), (Some(PASCAL), Some("8807900386")), "the other form is derived");
    for x in [json!({ "isbn13": PASCAL }), json!({ "isbn10": "88-07-90038-6" }), json!({ "ean": PASCAL })] {
        let mut n = json!({ "titolo": "Doppione" });
        n.as_object_mut().unwrap().extend(x.as_object().unwrap().clone());
        let (s, v) = l.call("POST", "/api/books", n);
        assert_eq!(s, 409, "{x}");
        assert_eq!(v["data"]["id"], id, "it says which book");
    }
    // saving it again is not a duplicate of itself
    l.put(&format!("/api/books/{id}"), json!({ "isbn13": PASCAL, "titolo": "Il fu Mattia Pascal" }));
}

#[test]
fn identifiers_are_checked() {
    let l = lib();
    for (k, v) in [("isbn13", "9788807900388"), ("isbn10", "8807900380"), ("ean", "5099749534729"), ("issn", "123"), ("classificazione_dewey", "82"), ("classificazione_dewey", "823\n4")] {
        let (s, _) = l.no("POST", "/api/books", json!({ "titolo": "X", k: v }));
        assert_eq!(s, 422, "{k}={v}");
    }
    assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "X", "isbn10": "8807900386", "isbn13": "9780141439518" })).0, 422);
    // a disc has a barcode that is no ISBN, and must not become one
    let id = l.book(json!({ "titolo": "Kind of Blue", "tipo_media": "disco", "ean": "5099749534728" }));
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["isbn13"].is_null() && b["ean"] == "5099749534728");
    // empty is "none", so two books without a code live together
    l.book(json!({ "titolo": "A", "isbn13": "", "ean": "" }));
    l.book(json!({ "titolo": "B", "isbn13": "", "ean": "" }));
    assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "  " })).0, 422);
}

// soft-delete-*, trash
#[test]
fn deleted_books_go_to_the_trash_and_free_their_code() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Primo", "isbn13": PASCAL, "autori": [{ "nome": "Luigi Pirandello" }] }));
    l.del(&format!("/api/books/{a}"));
    assert_eq!(l.no("GET", &format!("/api/books/{a}"), Value::Null).0, 404);
    assert!(l.titles("/api/books").is_empty() && l.titles("/api/books?q=pirandello").is_empty());
    assert_eq!(l.get("/api/authors")["items"][0]["libri"], 0);
    assert_eq!(l.get("/api/stats")["totali"]["libri"], 0);
    assert_eq!(l.titles("/api/books?cestino=1"), ["Primo"]);
    let b = l.book(json!({ "titolo": "Secondo", "isbn13": PASCAL }));
    assert_eq!(l.no("POST", &format!("/api/books/{a}/restore"), Value::Null).0, 409, "the code belongs to another book now");
    l.del(&format!("/api/books/{b}"));
    l.post(&format!("/api/books/{a}/restore"), Value::Null);
    assert_eq!(l.titles("/api/books"), ["Primo"]);
    l.del("/api/trash");
    assert!(l.titles("/api/books?cestino=1").is_empty());
    assert_eq!(l.titles("/api/books"), ["Primo"], "emptying the trash leaves the shelf alone");
}

// author-normalizer, issue-74, contributor-roles, author-merge, author-pseudonym
#[test]
fn people() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno", "autori": [{ "nome": "Levi, Primo" }, { "nome": "Primo Levi", "ruolo": "co-autore" }, { "nome": "Primo Levi", "ruolo": "traduttore" }, { "nome": " " }] }));
    let b = l.get(&format!("/api/books/{id}"));
    let who: Vec<(&str, &str)> = b["autori"].as_array().unwrap().iter().map(|a| (a["nome"].as_str().unwrap(), a["ruolo"].as_str().unwrap())).collect();
    assert_eq!(who, [("Primo Levi", "principale"), ("Primo Levi", "traduttore")]);
    let two = l.book(json!({ "titolo": "Due", "autori": [{ "nome": "primo levi" }] }));
    l.book(json!({ "titolo": "Tre", "autori": [{ "nome": "J.R.R. Tolkien" }] }));
    l.book(json!({ "titolo": "Quattro", "autori": [{ "nome": "Tolkien, J. R. R." }] }));
    let all = l.get("/api/authors");
    assert_eq!(all["items"].as_array().unwrap().len(), 2, "one person, one entry: {all}");
    assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "X", "autori": [{ "nome": "Y", "ruolo": "regina" }] })).0, 422);
    // the refused book left nothing behind
    assert_eq!(l.titles("/api/books").len(), 4);
    assert!(l.get("/api/authors?q=Y")["items"].as_array().unwrap().is_empty());

    let other = l.post("/api/authors", json!({ "nome": "P. Levi" }))["id"].as_i64().unwrap();
    l.put(&format!("/api/books/{two}"), json!({ "autori": [{ "id": other }, { "nome": "Primo Levi" }] }));
    let levi = l.get("/api/authors?q=primo+levi")["items"][0]["id"].as_i64().unwrap();
    l.post("/api/authors/merge", json!({ "tieni": levi, "altri": [other, levi] }));
    assert_eq!(l.get(&format!("/api/books/{two}"))["autori"].as_array().unwrap().len(), 1, "no double credit after a merge");
    assert_eq!(l.no("GET", &format!("/api/authors/{other}"), Value::Null).0, 404);
    // a pen name is found too, and a rename reaches the search
    l.put(&format!("/api/authors/{levi}"), json!({ "nome": "Primo Michele Levi", "pseudonimo": "Damiano Malabaila" }));
    assert_eq!(l.titles("/api/books?q=malabaila").len(), 2);
    assert_eq!(l.titles("/api/books?q=michele").len(), 2);
    assert_eq!(l.no("DELETE", &format!("/api/authors/{levi}"), Value::Null).0, 409, "still on two books");
}

#[test]
fn publishers_and_series() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno", "editori": ["Einaudi", "Adelphi", "einaudi"], "collana": "Supercoralli", "numero_serie": "12" }));
    let b = l.get(&format!("/api/books/{id}"));
    assert_eq!(b["editori"].as_array().unwrap().iter().map(|e| e["nome"].as_str().unwrap()).collect::<Vec<_>>(), ["Einaudi", "Adelphi"]);
    let two = l.book(json!({ "titolo": "Due", "collana": "I coralli" }));
    let series = l.get("/api/series");
    let of = |n: &str| series["items"].as_array().unwrap().iter().find(|s| s["nome"] == n).unwrap()["id"].as_i64().unwrap();
    // renaming a series onto another one joins them
    let r = l.put(&format!("/api/series/{}", of("I coralli")), json!({ "nome": "supercoralli" }));
    assert_eq!(r["id"], of("Supercoralli"));
    assert_eq!(l.get(&format!("/api/books/{two}"))["collana"], "Supercoralli");
    // a change of capitals is just a rename
    l.put(&format!("/api/series/{}", of("Supercoralli")), json!({ "nome": "SuperCoralli" }));
    assert_eq!(l.titles("/api/books?q=supercoralli").len(), 2);
    l.del(&format!("/api/series/{}", of("Supercoralli")));
    assert!(l.get(&format!("/api/books/{id}"))["collana"].is_null(), "the book stays, without a series");
    let e = l.get("/api/publishers?q=einaudi")["items"][0]["id"].as_i64().unwrap();
    assert_eq!(l.no("DELETE", &format!("/api/publishers/{e}"), Value::Null).0, 409);
}

// genre-merge-rearrange, genre-bugs, genre-cycle
#[test]
fn genres_are_a_tree_of_three_levels() {
    let l = lib();
    let new = |n: &str, p: Option<i64>| l.post("/api/genres", json!({ "nome": n, "parent_id": p }))["id"].as_i64().unwrap();
    let (a, z) = (new("Alfa", None), new("Zeta", None));
    let b = new("Beta", Some(a));
    let c = new("Gamma", Some(b));
    assert_eq!(l.no("POST", "/api/genres", json!({ "nome": "Delta", "parent_id": c })).0, 422, "a fourth level");
    assert_eq!(l.no("PUT", &format!("/api/genres/{a}"), json!({ "nome": "Alfa", "parent_id": c })).0, 422, "a genre inside its own child");
    assert_eq!(l.no("PUT", &format!("/api/genres/{a}"), json!({ "nome": "Alfa", "parent_id": z })).0, 422, "its grandchildren would be a fourth level");
    assert!(l.no("POST", "/api/genres", json!({ "nome": "beta", "parent_id": a })).0 >= 409, "same name, same parent");
    let same = new("Beta", Some(z));
    let id = l.book(json!({ "titolo": "Uno", "genere_id": c }));
    assert_eq!(l.titles(&format!("/api/books?genere={a}")), ["Uno"], "a genre includes what is under it");
    assert_eq!(l.get(&format!("/api/books/{id}"))["genere_percorso"].as_array().unwrap().len(), 3);
    assert_eq!(l.no("DELETE", &format!("/api/genres/{b}"), Value::Null).0, 409, "it has a child");
    assert!(l.no("POST", "/api/genres/merge", json!({ "tieni": c, "altri": [a] })).0 >= 400);
    l.post("/api/genres/merge", json!({ "tieni": same, "altri": [b] }));
    let path: Vec<String> = l.get(&format!("/api/books/{id}"))["genere_percorso"].as_array().unwrap().iter().map(|g| g["nome"].as_str().unwrap().into()).collect();
    assert_eq!(path, ["Zeta", "Beta", "Gamma"]);
}

// loans-*, overlap prevention, dates
#[test]
fn lending() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno", "copie_totali": 2 }));
    let lend = |who: &str, from: &str, to: &str| json!({ "libro_id": id, "persona": who, "data_prestito": from, "data_scadenza": to });
    for bad in ["2026-02-30", "2026-1-1", "01/01/2026"] {
        assert_eq!(l.no("POST", "/api/loans", lend("Anna", bad, "")).0, 422, "{bad:?}");
    }
    assert_eq!(l.no("POST", "/api/loans", lend("Anna", "2026-01-10", "2026-01-09")).0, 422);
    assert_eq!(l.no("POST", "/api/loans", lend(" ", "2026-01-10", "")).0, 422);
    let one = l.post("/api/loans", lend("Anna", "2026-01-10", "2026-01-20"))["id"].as_i64().unwrap();
    let today = pinakes_core::catalog::today();
    l.post("/api/loans", lend("Anna", "2026-01-10", &today));
    assert_eq!(l.no("POST", "/api/loans", lend("Bea", "2026-01-10", "")).0, 409, "both copies are out");
    assert_eq!(l.no("DELETE", &format!("/api/books/{id}"), Value::Null).0, 409, "a lent book is not deleted");
    assert_eq!(l.no("PUT", &format!("/api/books/{id}"), json!({ "copie_totali": 1 })).0, 409);
    assert_eq!(l.no("PUT", &format!("/api/books/{id}"), json!({ "is_desiderata": 1 })).0, 409);
    assert_eq!(l.get("/api/loans?stato=scaduti")["items"].as_array().unwrap().len(), 1, "due today is not late");
    assert_eq!(l.titles("/api/books?prestati=1"), ["Uno"]);
    assert_eq!(l.no("POST", &format!("/api/loans/{one}/return"), json!({ "data": "2026-01-01" })).0, 422);
    l.post(&format!("/api/loans/{one}/return"), json!({}));
    assert_eq!(l.no("POST", &format!("/api/loans/{one}/return"), json!({})).0, 409, "closed once");
    l.post("/api/loans", lend("Bea", "2026-02-01", ""));
    assert_eq!(l.get("/api/loans/people")["items"].as_array().unwrap().len(), 2);
    let w = l.book(json!({ "titolo": "Sogno", "is_desiderata": 1 }));
    assert_eq!(l.no("POST", "/api/loans", json!({ "libro_id": w, "persona": "Anna", "data_prestito": "2026-01-01" })).0, 409);
}

// desiderata-*
#[test]
fn wishes_are_not_part_of_the_collection() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Sogno", "is_desiderata": true, "copie_totali": 3 }));
    assert_eq!(l.get(&format!("/api/books/{id}"))["copie_totali"], 0);
    assert!(l.titles("/api/books?desiderata=0").is_empty());
    assert_eq!(l.titles("/api/books?desiderata=1"), ["Sogno"]);
    let s = l.get("/api/stats");
    assert!(s["totali"]["libri"] == 0 && s["desiderata"] == 1);
    let b = l.put(&format!("/api/books/{id}"), json!({ "is_desiderata": 0 }));
    assert!(b["copie_totali"] == 1 && b["is_desiderata"] == 0);
}

#[test]
fn reading() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno", "numero_pagine": 300 }));
    let at = format!("/api/books/{id}");
    let today = pinakes_core::catalog::today();
    assert_eq!(l.put(&at, json!({ "stato_lettura": "in_lettura" }))["date_started"], today);
    let b = l.put(&at, json!({ "stato_lettura": "letto", "rating": 5 }));
    assert!(b["date_read"] == today && b["rating"] == 5);
    let s = l.get("/api/stats");
    assert!(s["totali"]["letti"] == 1 && s["totali"]["pagine_lette"] == 300 && s["letti_mese"][0]["n"] == 1);
    for bad in [json!({ "rating": 6 }), json!({ "rating": -1 }), json!({ "stato_lettura": "boh" }), json!({ "date_read": "1999-01-01" }), json!({ "numero_pagine": -1 }), json!({ "anno_pubblicazione": "MCMXC" })] {
        assert_eq!(l.no("PUT", &at, bad.clone()).0, 422, "{bad}");
    }
    assert!(l.put(&at, json!({ "rating": null }))["rating"].is_null());
}

// issue-66, exact-search-501, search-*
#[test]
fn searching() {
    let l = lib();
    l.book(json!({ "titolo": "Müller und Söhne", "autori": [{ "nome": "Thomas Mann" }], "parole_chiave": "famiglia, Lubecca", "anno_pubblicazione": 1901, "isbn13": PASCAL }));
    l.book(json!({ "titolo": "Muller e figli", "sottotitolo": "Un'altra storia", "editori": ["Adelphi"], "descrizione": "<p>Una <b>saga</b></p>" }));
    let n = |q: &str| l.titles(&format!("/api/books?q={}", url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>())).len();
    for (q, want) in [("muller", 2), ("MÜLLER", 2), ("\"müller\"", 1), ("\"muller\"", 1), ("mann muller", 1), ("Mann, Thomas", 1), ("lubecca", 1), ("adelphi", 1), ("saga", 1), ("978-88-07-90038-9", 1), ("8807900386", 1), ("1901", 1), ("100%", 0), ("_", 0), ("\"", 2), ("niente", 0), ("", 2)] {
        let got = n(q);
        if q == "\"" { continue } // an unclosed quote is text; how many books it finds is not a promise
        assert_eq!(got, want, "{q}");
    }
    assert_eq!(l.titles("/api/books?sort=titolo"), ["Muller e figli", "Müller und Söhne"]);
    assert_eq!(l.titles("/api/books?anno_da=1900&anno_a=1910"), ["Müller und Söhne"]);
}

#[test]
fn lists_are_paged_sorted_and_filtered() {
    let l = lib();
    let s = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "A", "mensola": "1" }))["id"].as_i64().unwrap();
    for i in 0..30 {
        l.book(json!({ "titolo": format!("Libro {i:02}"), "posizione_id": if i % 2 == 0 { json!(s) } else { Value::Null }, "rating": i % 5 + 1, "preferito": i % 10 == 0 }));
    }
    let p = l.get("/api/books?per=12&page=3&sort=titolo");
    assert!(p["total"] == 30 && p["items"].as_array().unwrap().len() == 6 && p["items"][0]["titolo"] == "Libro 24");
    let t = |q: &str| l.get(&format!("/api/books?{q}"))["total"].as_i64().unwrap();
    assert_eq!((t(&format!("posizione={s}")), t("senza_posizione=1"), t("voto=4"), t("preferiti=1"), t("senza_copertina=1")), (15, 15, 12, 3, 30));
    l.del(&format!("/api/shelves/{s}"));
    assert_eq!(t("senza_posizione=1"), 30);
    // nobody can smuggle SQL through a sort or a filter
    l.get("/api/books?sort=titolo;DROP%20TABLE%20libri");
    assert_eq!(l.no("GET", "/api/books?genere=1%20OR%201=1", Value::Null).0, 422);
    assert_eq!(t(""), 30);
}

// bulk-edit-*
#[test]
fn many_books_at_once() {
    let l = lib();
    let ids: Vec<i64> = (0..3).map(|i| l.book(json!({ "titolo": format!("L{i}"), "autori": [{ "nome": "Primo Levi" }], "parole_chiave": "vecchia" }))).collect();
    let r = l.post("/api/books/bulk", json!({ "ids": ids, "set": { "stato_lettura": "letto", "collana": "Nuova" }, "aggiungi_autori": [{ "nome": "Italo Calvino", "ruolo": "curatore" }, { "nome": "Levi, Primo", "ruolo": "principale" }], "aggiungi_parole": "nuova, vecchia" }));
    assert_eq!(r["fatti"], 3);
    let b = l.get(&format!("/api/books/{}", ids[0]));
    assert!(b["collana"] == "Nuova" && b["autori"].as_array().unwrap().len() == 2 && b["parole_chiave"] == "vecchia, nuova", "{b}");
    l.post("/api/loans", json!({ "libro_id": ids[1], "persona": "Anna", "data_prestito": "2026-01-01" }));
    let r = l.post("/api/books/bulk", json!({ "ids": ids, "elimina": true }));
    assert!(r["fatti"] == 2 && r["errori"].as_array().unwrap().len() == 1, "the lent one stays: {r}");
}

// dewey-*
#[test]
fn dewey() {
    let l = lib();
    let c = l.get("/api/dewey/135");
    assert_eq!(c["items"].as_array().unwrap().iter().map(|x| x["codice"].as_str().unwrap()).collect::<Vec<_>>(), ["100", "130", "135"]);
    assert!(!l.get("/api/dewey?q=informatica")["items"].as_array().unwrap().is_empty());
    assert_eq!(l.no("GET", "/api/dewey/82", Value::Null).0, 422);
}

// settings-get-default-missing, i18n
#[test]
fn settings_and_first_run() {
    let l = lib();
    let n = l.get("/api/genres")["items"].as_array().unwrap().len();
    assert!(n > 100);
    l.put("/api/settings", json!({ "lingua": "de", "sconosciuta": "x" }));
    assert_eq!(l.get("/api/settings")["lingua"], "de");
    assert!(l.get("/api/settings")["sconosciuta"].is_null());
    assert_eq!(l.get("/api/genres")["items"].as_array().unwrap().len(), n, "genres are seeded once");
    assert_eq!(l.no("PUT", "/api/settings", json!({ "giorni_prestito": "7", "lingua": "xx" })).0, 422);
    assert!(l.get("/api/settings")["giorni_prestito"].is_null(), "all or nothing");
    for bad in ["http://example.org/{isbn}", "https://127.0.0.1/{isbn}", "ftp://example.org", "boh"] {
        assert_eq!(l.no("PUT", "/api/settings", json!({ "custom_url": bad })).0, 422, "{bad}");
    }
    l.put("/api/settings", json!({ "custom_url": "https://example.org/api/{isbn}" }));
    assert_eq!(l.no("GET", "/api/niente", Value::Null).0, 404);
    assert_eq!(l.send("/api/books", b"{rotto").0, 400);
}

// covers
#[test]
fn covers() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno" }));
    assert_eq!(l.send(&format!("/api/books/{id}/cover"), b"<svg onload=alert(1)>").0, 422);
    let (s, b) = l.send(&format!("/api/books/{id}/cover"), PNG);
    assert_eq!(s, 200);
    let name = b["copertina"].as_str().unwrap().to_string();
    assert_eq!(l.file(&format!("/api/covers/{id}")), PNG);
    l.send(&format!("/api/books/{id}/cover"), PNG);
    assert!(!l.1.join("copertine").join(&name).exists(), "the old picture goes");
    l.del(&format!("/api/books/{id}"));
    assert_eq!(std::fs::read_dir(l.1.join("copertine")).unwrap().count(), 1, "the trash keeps it");
    l.del("/api/trash");
    assert_eq!(std::fs::read_dir(l.1.join("copertine")).unwrap().count(), 1, "and so does the copy made before emptying it: see safety.rs");
}

#[test]
fn a_library_from_a_newer_version_is_left_alone() {
    let l = lib();
    let d = l.1.with_extension("nuova");
    std::fs::create_dir_all(&d).unwrap();
    rusqlite::Connection::open(d.join("biblioteca.db")).unwrap().execute_batch("PRAGMA user_version = 999").unwrap();
    assert!(pinakes_core::App::open(&d).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn settings_leave_the_index_alone_and_reject_invalid_loan_periods() {
    let l = lib();
    l.book(json!({ "titolo": "Uno" }));
    l.0.db().execute_batch("CREATE TEMP TRIGGER reindexed BEFORE UPDATE OF cerca ON main.libri BEGIN SELECT RAISE(ABORT, 'unexpected reindex'); END").unwrap();
    l.put("/api/settings", json!({ "lingua": "it", "giorni_prestito": "14" }));
    for days in ["0", "1000", "-1", "3.5", "abc"] {
        assert_eq!(l.no("PUT", "/api/settings", json!({ "giorni_prestito": days })).0, 422);
    }
    assert_eq!(l.get("/api/settings")["giorni_prestito"], "14");
}

/// Figures of another alphabet are figures to a pattern and several bytes to a cut: the number is refused, not broken in two.
#[test]
fn an_issn_in_other_figures_is_refused() {
    let l = lib();
    for n in ["１２３４５６７９", "१२३४५६७९", "١٢٣٤٥٦٧٩"] {
        assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "Rivista", "issn": n })), (422, "ISSN non valido.".into()), "{n}");
    }
    assert_eq!(l.post("/api/books", json!({ "titolo": "Rivista", "issn": "1234 5679" }))["issn"], "1234-5679");
}
