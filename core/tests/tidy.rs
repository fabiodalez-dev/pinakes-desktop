//! What is left to put in order: guessed editions, gaps that no catalogue fills, the same item twice.
mod common;
use common::*;
use pinakes_core::{scrape::{Fetch, Page, Recorded}, App};
use serde_json::{json, Value};
use std::sync::{atomic::{AtomicU32, AtomicU8, Ordering::Relaxed}, Arc};

/// A catalogue that knows nothing, or is too busy, and counts how often it is asked.
struct Dull(Arc<AtomicU32>, Arc<AtomicU8>);
impl Fetch for Dull {
    fn get(&self, url: &str, _: Option<(&str, &str)>) -> Result<Page, String> {
        self.0.fetch_add(1, Relaxed);
        if self.1.load(Relaxed) == 1 { return Err("HTTP 503".into()); }
        // a library with nothing to give says so with an empty list
        if url.contains("searchRetrieve") { return Ok(Page { status: 200, bytes: b"<searchRetrieveResponse><numberOfRecords>0</numberOfRecords></searchRetrieveResponse>".to_vec() }); }
        Ok(Page { status: 404, bytes: vec![] })
    }
}
/// Whatever the title, the answer recorded for one that has many editions; whatever the code, one book.
struct Many;
impl Fetch for Many {
    fn get(&self, url: &str, k: Option<(&str, &str)>) -> Result<Page, String> {
        if !url.contains("opac.sbn.it") { return Ok(Page { status: 404, bytes: vec![] }); }
        let q = if url.contains("any=") { "any=nome+della+rosa+eco&rows=12" } else { "isbn=9788807900389&rows=1" };
        Recorded(fixtures()).get(&format!("https://opac.sbn.it/opacmobilegw/search.json?{q}"), k)
    }
}
fn with(name: &str, web: Box<dyn Fetch>) -> Lib {
    let dir = std::env::temp_dir().join(format!("pinakes-tidy-{name}-{}", std::process::id()));
    Lib(App::with(&dir, web).unwrap(), dir)
}
fn todo(l: &Lib) -> (usize, i64) {
    let v = l.get("/api/books/incomplete");
    (v["ids"].as_array().unwrap().len(), v["recenti"].as_i64().unwrap())
}

#[test]
fn what_no_catalogue_knows_is_not_asked_again_at_once() {
    let (n, busy) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU8::new(1)));
    let l = with("muti", Box::new(Dull(n.clone(), busy.clone())));
    let id = l.book(json!({ "titolo": "Ignoto a tutti", "isbn13": "9788807900389" }));
    let ask = || l.call("POST", &format!("/api/books/{id}/enrich"), Value::Null).0;
    // who does not answer has not said no
    assert!(ask() >= 400);
    assert_eq!(todo(&l), (1, 0));
    busy.store(0, Relaxed);
    assert_eq!(ask(), 404);
    assert_eq!(todo(&l), (0, 1));
    assert_eq!(l.get("/api/books/incomplete?tutti=1")["ids"], json!([id]));
    // asked by hand it is always asked
    let before = n.load(Relaxed);
    ask();
    assert!(n.load(Relaxed) > before);
    // a note changes nothing for the catalogues; another code does
    l.put(&format!("/api/books/{id}"), json!({ "private_comment": "mio", "titolo": "Ignoto a tutti" }));
    assert_eq!(todo(&l), (0, 1));
    l.put(&format!("/api/books/{id}"), json!({ "isbn13": "9780306406157", "isbn10": "" }));
    assert_eq!(todo(&l), (1, 0));
    ask();
    // after a month it is worth another try
    l.0.db().execute("UPDATE libri SET cercato_il = date('now', '-31 days')", []).unwrap();
    assert_eq!(todo(&l), (1, 0));
}

#[test]
fn a_guessed_edition_stays_marked() {
    let l = with("tanti", Box::new(Many));
    l.book(json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }] }));
    let ids = l.get("/api/books/incomplete")["ids"].clone();
    let guessed: Vec<i64> = ids.as_array().unwrap().iter().filter(|i| { let (s, v) = l.call("POST", &format!("/api/books/{i}/enrich?titolo=1"), Value::Null); s == 200 && v["sicuro"] == false && !v["completati"].as_array().unwrap().is_empty() }).filter_map(|i| i.as_i64()).collect();
    assert!(!guessed.is_empty(), "several editions, and nothing to tell them apart");
    let marked = || l.get("/api/books?da_ricontrollare=1&sort=primi")["items"].as_array().unwrap().iter().map(|b| b["id"].as_i64().unwrap()).collect::<Vec<_>>();
    assert_eq!(marked(), guessed);
    assert_eq!(l.get("/api/tidy")["da_ricontrollare"], guessed.len());
    // an edit does not take the mark away; saying so does
    l.put(&format!("/api/books/{}", guessed[0]), json!({ "private_comment": "x" }));
    assert_eq!(marked(), guessed);
    for i in &guessed { l.put(&format!("/api/books/{i}"), json!({ "da_ricontrollare": 0 })); }
    assert!(marked().is_empty());
}

#[test]
fn what_is_counted_to_check_again_is_what_the_list_shows() {
    let l = lib();
    l.book(json!({ "titolo": "In casa", "da_ricontrollare": 1 }));
    l.book(json!({ "titolo": "Desiderio", "is_desiderata": 1, "da_ricontrollare": 1 }));
    // the page opens the collection, and a wish is not there
    assert_eq!((l.get("/api/tidy")["da_ricontrollare"].clone(), l.get("/api/books?da_ricontrollare=1&desiderata=0")["total"].clone()), (json!(1), json!(1)));
}

#[test]
fn the_same_item_written_twice_becomes_one() {
    let l = lib();
    let shelf = l.post("/api/shelves", json!({ "scaffale": "A" }))["id"].clone();
    let one = l.book(json!({ "titolo": "Il barone rampante", "autori": [{ "nome": "Italo Calvino" }], "editori": ["Einaudi"], "private_comment": "mia nota", "numero_pagine": 300 }));
    let two = l.book(json!({ "titolo": "Barone rampante", "autori": [{ "nome": "Calvino, Italo" }], "isbn13": "9780306406157", "numero_pagine": 250, "rating": 4, "stato_lettura": "letto", "date_started": "2024-01-01", "date_read": "2024-02-01", "posizione_id": shelf, "preferito": 1 }));
    l.send(&format!("/api/books/{two}/cover"), PNG);
    let loan = l.post("/api/loans", json!({ "libro_id": two, "persona": "Marta" }));
    // another edition, another volume, another kind, another book: none of these is a double
    l.book(json!({ "titolo": "Il barone rampante", "autori": [{ "nome": "Italo Calvino" }], "tipo_media": "audiolibro" }));
    for n in ["1", "2"] { l.book(json!({ "titolo": "Opere", "autori": [{ "nome": "Italo Calvino" }], "numero_serie": n })); }
    for i in ["9788807900389", "9788806219352"] { l.book(json!({ "titolo": "Fiabe", "autori": [{ "nome": "Italo Calvino" }], "isbn13": i })); }
    let v = l.get("/api/tidy");
    assert!(v["doppioni"] == 1 && v["gruppi"][0].as_array().unwrap().iter().map(|b| b["id"].as_i64().unwrap()).eq([one, two]), "{v}");

    let b = l.post("/api/books/merge", json!({ "tieni": one, "altri": [two] }));
    assert!(b["titolo"] == "Il barone rampante" && b["numero_pagine"] == 300 && b["private_comment"] == "mia nota", "what it had stays: {b}");
    assert!(b["isbn13"] == "9780306406157" && b["isbn10"] == "0306406152" && b["rating"] == 4 && b["stato_lettura"] == "letto" && b["date_read"] == "2024-02-01" && b["posizione_id"] == shelf && b["posizione_progressiva"].is_i64() && b["preferito"] == 1 && b["copie_totali"] == 1, "what it lacked arrives: {b}");
    assert_eq!((b["autori"].as_array().unwrap().len(), &b["prestate"]), (1, &json!(1)));
    l.post(&format!("/api/loans/{}/return", loan["id"]), json!({}));
    // the cover is one of its own: the other record can go for good
    assert_eq!(l.del("/api/trash")["eliminati"], 1);
    assert_eq!(l.file(&format!("/api/covers/{one}")), PNG);
    assert_eq!(l.get("/api/tidy")["doppioni"], 0);
    assert!(l.get("/api/copies")["items"].as_array().unwrap().iter().any(|c| c["motivo"] == "unione"), "the library as it was is kept");
}

#[test]
fn twins_that_are_not_the_same_are_left_alone() {
    let l = lib();
    let mut ids: Vec<i64> = (0..3).map(|_| l.book(json!({ "titolo": "Poesie", "copie_totali": 2 }))).collect();
    assert_eq!(l.get("/api/tidy")["gruppi"][0].as_array().unwrap().len(), 3);
    l.post("/api/tidy/apart", json!({ "ids": [ids[0], ids[1]] }));
    assert_eq!(l.get("/api/tidy")["doppioni"], 1, "the third is still like the first");
    l.post("/api/tidy/apart", json!({ "ids": ids }));
    assert_eq!(l.get("/api/tidy")["doppioni"], 0);
    ids.push(l.book(json!({ "titolo": "Poesie", "is_desiderata": 1 })));
    assert_eq!(l.get("/api/tidy")["doppioni"], 1, "a new one is looked at again");
    // a wish and what one owns make something one owns; the copies are as many as one says
    let b = l.post("/api/books/merge", json!({ "tieni": ids[3], "altri": [ids[0]], "copie": 3 }));
    assert_eq!((&b["is_desiderata"], &b["copie_totali"]), (&json!(0), &json!(3)));
    for bad in [json!({ "tieni": ids[1], "altri": [] }), json!({ "tieni": ids[1], "altri": [ids[1]] })] { assert_eq!(l.no("POST", "/api/books/merge", bad).0, 422); }
    let disc = l.book(json!({ "titolo": "Poesie", "tipo_media": "disco" }));
    assert_eq!(l.no("POST", "/api/books/merge", json!({ "tieni": ids[1], "altri": [disc] })).0, 422);
    assert_eq!(l.get(&format!("/api/books/{disc}"))["titolo"], "Poesie", "refused, nothing moved");
}
