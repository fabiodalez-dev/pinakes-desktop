//! Tests carried over from Pinakes (docs/TEST-MATRIX.md, "PORT (75 files)"). Every block names
//! the original file; inputs and expected values are the original's.
mod common;
use common::*;
use pinakes_core::{dewey, exchange, isbn, names, scrape::{self, Fetch, Key, Keys, Page}, search::tokenize, text, App};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn enc(s: &str) -> String { url::form_urlencoded::byte_serialize(s.as_bytes()).collect() }
fn found(l: &Lib, q: &str) -> Vec<String> {
    let mut t = l.titles(&format!("/api/books?per=200&q={}", enc(q)));
    t.sort();
    t
}
fn import(l: &Lib, q: &str, file: &str) -> Value {
    let (s, v) = l.send(&format!("/api/import?esegui=1{q}"), file.as_bytes());
    assert_eq!(s, 200, "{v}");
    v
}
fn clean(l: &Lib, q: &str, file: &str) -> Value {
    let v = import(l, q, file);
    assert_eq!(v["errori"], json!([]), "{v}");
    v
}
fn at(l: &Lib, id: i64) -> Value { l.get(&format!("/api/books/{id}")) }
fn by_isbn(l: &Lib, i: &str) -> Value {
    let v = l.get(&format!("/api/owned?isbn={i}"))["libro"]["id"].as_i64().unwrap_or_else(|| panic!("{i} not here"));
    at(l, v)
}
fn role(b: &Value, r: &str) -> Vec<String> {
    b["autori"].as_array().unwrap().iter().filter(|a| a["ruolo"] == r).map(|a| a["nome"].as_str().unwrap().into()).collect()
}
fn list(l: &Lib, kind: &str, q: &str) -> Vec<Value> { l.get(&format!("/api/{kind}?q={}", enc(q)))["items"].as_array().unwrap().clone() }
fn nomi(v: &[Value]) -> Vec<&str> { v.iter().map(|x| x["nome"].as_str().unwrap()).collect() }
fn new(l: &Lib, kind: &str, b: Value) -> i64 { l.post(&format!("/api/{kind}"), b)["id"].as_i64().unwrap() }
fn publishers(b: &Value) -> Vec<&str> { nomi(b["editori"].as_array().unwrap()) }
fn data(n: &str) -> String { std::fs::read_to_string(fixtures().join("port_a").join(n)).unwrap() }
fn pictures(l: &Lib) -> usize { std::fs::read_dir(l.1.join("copertine")).unwrap().count() }

/// Answers by piece of address (status 0: unreachable), and the addresses asked.
#[derive(Clone, Default)]
struct Fake(Vec<(&'static str, u16, Vec<u8>)>, Arc<Mutex<Vec<String>>>);
impl Fake {
    fn new(a: &[(&'static str, u16, &str)]) -> Self { Fake(a.iter().map(|(k, s, b)| (*k, *s, b.as_bytes().to_vec())).collect(), Default::default()) }
    fn asked(&self) -> Vec<String> { self.1.lock().unwrap().clone() }
    fn lib(&self) -> Lib {
        let d = lib().1.with_extension("web");
        let l = Lib(App::with(&d, Box::new(self.clone())).unwrap(), d);
        l.put("/api/settings", json!({ "lingua": "it" }));
        l
    }
}
impl Fetch for Fake {
    fn get(&self, url: &str, _: Key) -> Result<Page, String> {
        self.1.lock().unwrap().push(url.into());
        match self.0.iter().find(|(k, _, _)| url.contains(k)) {
            Some((_, 0, b)) => Err(String::from_utf8_lossy(b).into_owned()),
            Some((_, s, b)) => Ok(Page { status: *s, bytes: b.clone() }),
            None => Ok(Page { status: 404, bytes: vec![] }),
        }
    }
}
fn own() -> Keys { Keys { custom_url: Some("https://books.example.org/{isbn}".into()), custom_key: Some("k".into()), ..Default::default() } }
fn picture() -> Vec<u8> { [PNG, &[0; 600]].concat() }

// ---- identifiers and catalogues ---------------------------------------------

// api-book-scraper-identifiers.unit.php, scraping-service-pipeline.unit.php
#[test]
fn a_code_becomes_isbns_only_when_it_is_one() {
    for i in ["0306406152", "0-306-40615-2", "9780306406157", "978-0-306-40615-7", "ISBN 978-0-306-40615-7", "ISBN-10 0-306-40615-2", "ISBN-10: 0-306-40615-2", "978.0306406157", "0.306.40615.2",
        "978\u{2011}0\u{2011}306\u{2011}40615\u{2011}7", "978\u{2013}0\u{2013}306\u{2013}40615\u{2013}7", "978\u{a0}0306406157", "978\u{202f}0306406157"] {
        let t = isbn::typed(i).unwrap_or_else(|| panic!("{i} refused"));
        assert_eq!(isbn::variants(&t), (Some("0306406152".into()), Some("9780306406157".into())), "{i}");
    }
    assert_eq!(isbn::variants("9791090636071"), (None, Some("9791090636071".into())), "979 has no short form");
    for i in ["0720642442524", "720642442524", "0306406153", "9780306406158", "0720642442525", "CDP 7912682", "prefix9780306406157", "9780306406157suffix", "ISBN CDP7912682", "ABC 9780306406157",
        "9780306406157X", "ISBN 0720642442524", "ISBN", "ISBN 978-0-306-40615-8", "not-an-isbn", ""] {
        assert_eq!(isbn::typed(i), None, "{i}");
        let f = Fake::default();
        assert_eq!(scrape::by_isbn(&f, i, &own()).unwrap_err().status, 422, "{i}");
        assert!(f.asked().is_empty(), "{i}: refused before asking anybody");
    }
    assert_eq!(isbn::normalize_ean("720642442524").as_deref(), Some("0720642442524"), "a barcode stays a barcode");
    assert_eq!(isbn::variants("ISBN 0306406152"), (None, None), "stored values stay strict");
}

// scraping-service-pipeline.unit.php
#[test]
fn every_catalogue_is_asked_for_the_same_code() {
    let f = Fake::new(&[("books.example.org", 200, r#"{"title":"  A\u0088   title  ","authors":["Rossi, Mario","Mario Rossi"]}"#), ("opac.sbn.it", 0, "down")]);
    let v = scrape::by_isbn(&f, "0-306-40615-2", &own()).unwrap();
    assert_eq!(v["libro"]["titolo"], "A title");
    assert_eq!(v["libro"]["autori"], json!([{ "nome": "Mario Rossi", "ruolo": "principale" }]));
    assert_eq!((&v["libro"]["isbn10"], &v["libro"]["isbn13"]), (&json!("0306406152"), &json!("9780306406157")));
    assert_eq!(v["errori"].as_array().unwrap().len(), 1, "the one that is down is named, the others count: {v}");
    assert!(f.asked().contains(&"https://books.example.org/9780306406157".to_string()), "{:?}", f.asked());
    assert_eq!(scrape::by_isbn(&Fake::default(), "9780306406157", &own()).unwrap_err().status, 404);
}

// api-book-scraper-identifiers.unit.php: what the source says of its own book wins over the request
#[test]
fn the_codes_a_source_gives_are_its_own() {
    let ids = |b: &str| { let v = scrape::by_isbn(&Fake::new(&[("books.example.org", 200, b)]), "9780306406157", &own()).unwrap(); (v["libro"]["isbn10"].clone(), v["libro"]["isbn13"].clone()) };
    for bad in [r#"{"title":"T","isbn13":"","isbn10":" "}"#, r#"{"title":"T","isbn13":"9780306406158","isbn10":"boh"}"#] {
        assert_eq!(ids(bad), (json!("0306406152"), json!("9780306406157")), "{bad}");
    }
    assert_eq!(ids(r#"{"title":"T","isbn13":"9780140328721","isbn10":"0140328726"}"#), (json!("0306406152"), json!("9780306406157")), "unlike Pinakes: the code on the book in one's hand stays, a source of one's own answers about another edition");
}

// api-book-scraper-settings.unit.php
#[test]
fn a_source_of_ones_own_speaks_https() {
    let l = lib();
    l.put("/api/settings", json!({ "custom_url": "https://books.example.org/v1" }));
    for bad in ["http://books.example.org/v1", "http://other.example.org", "invalid"] {
        assert_eq!(l.no("PUT", "/api/settings", json!({ "custom_url": bad, "custom_key": "nuova" })).0, 422, "{bad}");
        assert!(l.get("/api/settings")["custom_url"] == "https://books.example.org/v1" && l.get("/api/settings")["custom_key"].is_null(), "a refused save changes nothing");
    }
    // an address kept from before the rule can still be taken away
    pinakes_core::db::set_setting(&l.0.db(), "custom_url", "http://legacy.example.org").unwrap();
    l.put("/api/settings", json!({ "nome": "Casa" }));
    assert_eq!(l.get("/api/settings")["custom_url"], "http://legacy.example.org");
    l.put("/api/settings", json!({ "custom_url": "" }));
    assert_eq!(l.get("/api/settings")["custom_url"], "");
}

// settings-get-default-missing.unit.php
#[test]
fn a_setting_never_written_is_not_an_empty_one() {
    let l = lib();
    let get = |k: &str| pinakes_core::db::setting(&l.0.db(), k).unwrap();
    assert_eq!(get("mai_scritta"), None);
    l.put("/api/settings", json!({ "nome": "Casa", "vista": "" }));
    assert_eq!((get("nome").as_deref(), get("vista").as_deref()), (Some("Casa"), Some("")));
}

// import-upc-normalization-348.unit.php, import-upc-348.spec.js
#[test]
fn a_twelve_digit_barcode_gets_its_zero() {
    for (i, want) in [("036000291452", Some("0036000291452")), ("0 36000 29145 2", Some("0036000291452")), ("0-36000-29145-2", Some("0036000291452")), ("9788804763178", Some("9788804763178")), ("978-88-04-76317-8", Some("9788804763178")),
        ("036000291453", None), ("01234567890", None), ("01234567890123", None), ("", None), ("not-a-barcode", None), ("ABC036000291452", None), ("\t036000291452", None)] {
        assert_eq!(isbn::normalize_ean(i).as_deref(), want, "{i:?}");
    }
    for sep in [';', '\t'] {
        let l = lib();
        clean(&l, "", &"titolo;autori;ean\nUPC;Prova;036000291452\n".replace(';', &sep.to_string()));
        assert_eq!(l.get("/api/books")["items"][0]["ean"], "0036000291452", "{sep:?}");
    }
}

// security-audit-ssrf-ip-ranges.unit.php
#[test]
fn only_public_addresses_are_public() {
    for i in ["100.64.0.1", "100.100.100.200", "100.127.255.254", "198.18.0.1", "198.19.255.1", "192.0.0.170", "224.0.0.1", "239.255.255.250", "fec0::1", "feff::1", "64:ff9b:1::a9fe:a9fe", "64:ff9b:1:ffff::1",
        "2002:7f00:1::", "2002:808:808::1", "3fff::1", "ff02::1", "127.0.0.1", "10.0.0.1", "172.16.5.4", "192.168.1.1", "169.254.169.254", "0.0.0.0", "::1", "fe80::1", "fc00::1", "::ffff:127.0.0.1", "::ffff:100.64.0.1",
        "64:ff9b::a00:1", "64:ff9b::6440:1"] {
        assert!(!scrape::public(i.parse().unwrap()), "{i}");
    }
    for i in ["8.8.8.8", "93.184.216.34", "100.63.255.255", "100.128.0.1", "198.17.255.255", "198.20.0.1", "2606:4700:4700::1111", "2a00:1450:4001:80b::200e"] {
        assert!(scrape::public(i.parse().unwrap()), "{i}");
    }
}
// same file: a network that only speaks IPv6 reaches public hosts through 64:ff9b::/96
#[test]
fn a_public_address_behind_nat64_is_public() {
    assert!(scrape::public("64:ff9b::808:808".parse().unwrap()));
}

// security-audit-ssrf-hop-port.unit.php, z39-ssrf-protocols.unit.php (every redirect passes the same gate)
#[test]
fn only_the_web_on_its_own_ports() {
    let ok = |u: &str| scrape::allowed(&url::Url::parse(u).unwrap()).is_ok();
    for u in ["https://covers.example.com:8443/c.jpg", "http://covers.example.com:8099/c.jpg", "file:///etc/passwd", "gopher://example.com/", "dict://example.com/", "https://u:p@example.com/", "http://169.254.169.254/", "http://[::1]/"] {
        assert!(!ok(u), "{u}");
    }
    for u in ["https://covers.example.com:443/c.jpg", "https://covers.example.com/c.jpg", "http://covers.example.com/c.jpg"] { assert!(ok(u), "{u}"); }
}

// plugin-goodreads-cover.unit.php
#[test]
fn a_goodreads_cover() {
    let of = |h: &str| scrape::goodreads_cover(&Fake::new(&[("goodreads.com", 200, h)]), "9788845292613");
    let good = "https://m.media-amazon.com/images/S/a.jpg";
    for h in [r#"<meta property="og:image" content="https://m.media-amazon.com/images/S/a.jpg">"#, r#"<meta content="https://m.media-amazon.com/images/S/a.jpg" property="og:image"/>"#, "<meta property='og:image' content='https://m.media-amazon.com/images/S/a.jpg'>"] {
        assert_eq!(of(h).as_deref(), Some(good), "{h}");
    }
    assert_eq!(of(r#"<meta property="og:image" content="https://i.gr-assets.com/a.jpg?x=1&amp;y=2">"#).as_deref(), Some("https://i.gr-assets.com/a.jpg?x=1&y=2"));
    for u in ["https://evil.example.com/a.jpg", "https://media-amazon.com.evil.com/a.jpg", "https://evilgr-assets.com/a.jpg", "http://i.gr-assets.com/a.jpg", "ftp://i.gr-assets.com/a.jpg", "not-a-valid-url", ""] {
        assert_eq!(of(&format!(r#"<meta property="og:image" content="{u}">"#)), None, "{u}");
    }
    assert!(of("").is_none() && of("<html><head></head></html>").is_none());
    for i in ["abc", "123", "", "97888452926131234"] {
        let f = Fake::default();
        assert!(scrape::by_isbn(&f, i, &Keys::default()).is_err() && f.asked().is_empty(), "{i:?} is no ISBN: nobody is asked");
    }
}

// ---- covers -----------------------------------------------------------------

// issue-165-cover-replace.spec.js, issue-173-cover-save.spec.js, upload-served-url.spec.js
#[test]
fn a_cover_is_replaced_kept_and_removed() {
    let mut f = Fake::new(&[("nothing.example.org", 404, "")]);
    f.0.push(("covers.example.org", 200, picture()));
    let l = f.lib();
    let id = l.post("/api/books", json!({ "titolo": "Copertina", "copertina_url": "https://covers.example.org/a.png" }))["id"].as_i64().unwrap();
    let first = at(&l, id)["copertina"].as_str().unwrap().to_string();
    assert!(!first.contains("://") && l.1.join("copertine").join(&first).exists(), "a file of this library, not an address: {first}");
    assert_eq!(l.put(&format!("/api/books/{id}"), json!({ "titolo": "Titolo nuovo" }))["copertina"], first, "saving something else leaves it");
    let two = l.send(&format!("/api/books/{id}/cover"), PNG).1["copertina"].as_str().unwrap().to_string();
    assert!(two != first && pictures(&l) == 1, "the old file goes");
    let b = l.put(&format!("/api/books/{id}"), json!({ "copertina_url": "https://nothing.example.org/x.png" }));
    assert!(b["copertina"] == two && b["avviso"].is_string(), "a picture that does not arrive takes nothing away: {b}");
    l.del(&format!("/api/books/{id}/cover"));
    assert!(at(&l, id)["copertina"].is_null() && pictures(&l) == 0);
    assert!(l.put(&format!("/api/books/{id}"), json!({ "titolo": "Ancora" }))["copertina"].is_null(), "removed stays removed");
    l.send(&format!("/api/books/{id}/cover"), PNG);
    assert_eq!(l.file(&format!("/api/covers/{id}")), PNG);
}
// issue-173-cover-save.spec.js, the addresses inside the house
#[test]
fn a_cover_from_inside_the_house_writes_no_file() {
    let d = lib().1.with_extension("casa");
    let l = Lib(App::with(&d, Box::new(scrape::Web::new())).unwrap(), d);
    for u in ["http://127.0.0.1/x.jpg", "http://169.254.169.254/latest/meta-data/", "http://10.0.0.1/x.jpg", "http://[::1]/x.jpg"] {
        let b = l.post("/api/books", json!({ "titolo": u, "copertina_url": u }));
        assert!(b["copertina"].is_null() && b["avviso"].is_string(), "{b}");
        assert!(l.no("POST", &format!("/api/books/{}/cover-url", b["id"]), json!({ "url": u })).0 >= 400);
    }
    assert_eq!(pictures(&l), 0);
}

// flows-d3-cover-download-size-cap.unit.php (the cap here is 10 MB)
#[test]
fn a_cover_too_large_says_so() {
    let l = Fake::new(&[("large", 0, "too large"), ("lost", 0, "connection refused")]).lib();
    let id = l.book(json!({ "titolo": "X" }));
    let say = |u: &str| l.no("POST", &format!("/api/books/{id}/cover-url"), json!({ "url": u })).1;
    let (large, lost) = (say("https://example.org/large.jpg"), say("https://example.org/lost.jpg"));
    assert!(l.send(&format!("/api/books/{id}/cover"), &[PNG, &vec![0; 10 << 20]].concat()).0 == 413 && pictures(&l) == 0);
    assert!(large != lost && large.contains("10 MB"), "too large: {large:?}, unreachable: {lost:?}");
}

// flows-d3-bulk-enrichment-fairness.unit.php, bookrepository-scraped-precedence.spec.js
#[test]
fn completing_keeps_what_is_there() {
    let mut f = Fake::new(&[("books.example.org/9780306406157", 200, r#"{"title":"Suo","authors":["Levi, Primo"],"translator":"Tradotto Da Altri","year":1975,"cover_url":"https://covers.example.org/a.png"}"#),
        ("books.example.org/9780140328721", 200, r#"{"title":"B","authors":["Natalia Ginzburg"]}"#), ("books.example.org/9780261103252", 200, r#"{"title":"C","year":1999,"cover_url":"https://broken.example.org/a.png"}"#), ("broken", 404, "")]);
    f.0.push(("covers.example.org", 200, picture()));
    let l = f.lib();
    l.put("/api/settings", json!({ "custom_url": "https://books.example.org/{isbn}", "custom_key": "k" }));
    let levi = new(&l, "authors", json!({ "nome": "Primo Levi" }));
    let enrich = |id: i64| l.post(&format!("/api/books/{id}/enrich"), Value::Null);
    let a = l.book(json!({ "titolo": "Mio", "isbn13": "9780306406157" }));
    l.send(&format!("/api/books/{a}/cover"), PNG);
    let cover = at(&l, a)["copertina"].clone();
    enrich(a);
    let b = at(&l, a);
    assert!(b["titolo"] == "Mio" && b["anno_pubblicazione"] == 1975 && b["copertina"] == cover, "{b}");
    assert_eq!(b["autori"][0]["id"], levi, "'Levi, Primo' is the Primo Levi already here");
    // people written by hand are not joined by the catalogue's
    let m = l.book(json!({ "titolo": "A mano", "isbn13": "9780306406157", "autori": [{ "nome": "Mio Traduttore", "ruolo": "traduttore" }] }).as_object().map(|o| { let mut o = o.clone(); o.remove("isbn13"); Value::Object(o) }).unwrap());
    l.del(&format!("/api/books/{a}"));
    l.put(&format!("/api/books/{m}"), json!({ "isbn13": "9780306406157" }));
    enrich(m);
    assert_eq!(role(&at(&l, m), "traduttore"), ["Mio Traduttore"]);
    let only = l.book(json!({ "titolo": "B", "isbn13": "9780140328721", "anno_pubblicazione": 1988 }));
    enrich(only);
    assert_eq!(role(&at(&l, only), "principale"), ["Natalia Ginzburg"], "authors alone are worth saving");
    let c = l.book(json!({ "titolo": "C", "isbn13": "9780261103252" }));
    enrich(c);
    assert!(at(&l, c)["anno_pubblicazione"] == 1999 && at(&l, c)["copertina"].is_null(), "a lost cover does not lose the rest");
}

// ---- books ------------------------------------------------------------------

// book-create-edit-351.spec.js, book-fields-form.spec.js, book-field-types.unit.php
#[test]
fn a_book_comes_back_as_it_was_written() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Nuovo", "anno_pubblicazione": "2024", "lingua": "Italiano", "tipo_acquisizione": "  Fondo privato  ", "stato": "prestato", "copie_disponibili": 9 }));
    let b = at(&l, id);
    assert!(b["titolo"] == "Nuovo" && b["anno_pubblicazione"] == 2024 && b["lingua"] == "Italiano" && b["tipo_acquisizione"] == "Fondo privato" && b["prestate"] == 0 && b["copie_totali"] == 1, "{b}");
    l.put(&format!("/api/books/{id}"), json!({ "sottotitolo": "Un sottotitolo" }));
    let b = at(&l, id);
    assert!(b["sottotitolo"] == "Un sottotitolo" && b["tipo_acquisizione"] == "Fondo privato" && b["anno_pubblicazione"] == 2024 && b["prestate"] == 0);
    assert_eq!(at(&l, l.book(json!({ "titolo": "Tre", "copie_totali": 3 })))["copie_totali"], 3);
}

// catalog-borrowed-count-empty-copies.spec.js
#[test]
fn only_a_lent_book_is_lent() {
    let l = lib();
    let lent = l.book(json!({ "titolo": "Prestato" }));
    for (t, w) in [("Libero", 0), ("Senza copie 1", 1), ("Senza copie 2", 1)] { l.book(json!({ "titolo": t, "is_desiderata": w })); }
    l.post("/api/loans", json!({ "libro_id": lent, "persona": "Anna", "data_prestito": "2026-01-01" }));
    let n = |q: &str| l.get(&format!("/api/books?{q}"))["total"].clone();
    assert_eq!((n("prestati=1"), n("desiderata=0"), n("")), (json!(1), json!(2), json!(4)));
}

// book-repository-delete-archived.unit.php
#[test]
fn deleting_twice_is_deleting_once() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Via" }));
    l.del(&format!("/api/books/{id}"));
    l.0.db().execute("UPDATE libri SET deleted_at = '2020-01-01 10:00:00' WHERE id = ?", [id]).unwrap();
    let (s, v) = l.call("DELETE", &format!("/api/books/{id}"), Value::Null);
    let when: String = l.0.db().query_row("SELECT deleted_at FROM libri WHERE id = ?", [id], |r| r.get(0)).unwrap();
    assert_eq!(when, "2020-01-01 10:00:00");
    assert_eq!(s, 200, "a second click finds it done: {v}");
}

// bulk-field-edit-380.unit.php, issue-380-bulk-edit.spec.js
#[test]
fn many_books_change_together_or_not_at_all() {
    let l = lib();
    let g = new(&l, "genres", json!({ "nome": "Genere bulk" }));
    let ids: Vec<i64> = (0..3).map(|i| l.book(json!({ "titolo": format!("Bulk {i}"), "autori": [{ "nome": "Autore Vecchio" }], "editori": ["Primo Editore"] }))).collect();
    let bulk = |b: Value| { let mut b = b; b["ids"] = json!(ids); l.post("/api/books/bulk", b) };
    for _ in 0..2 { assert_eq!(bulk(json!({ "aggiungi_autori": [{ "nome": "Illustratrice Unica", "ruolo": "illustratore" }] }))["fatti"], 3); }
    assert_eq!(list(&l, "authors", "Illustratrice Unica").len(), 1, "one person for the whole batch");
    for i in &ids {
        let b = at(&l, *i);
        assert_eq!((role(&b, "principale"), role(&b, "illustratore")), (vec!["Autore Vecchio".to_string()], vec!["Illustratrice Unica".to_string()]), "twice adds nothing");
    }
    bulk(json!({ "aggiungi_editori": ["Secondo Editore"] }));
    assert_eq!(publishers(&at(&l, ids[0])), ["Primo Editore", "Secondo Editore"], "the first stays first");
    bulk(json!({ "set": { "autori": [{ "nome": "Autore Nuovo" }], "editori": ["Terzo Editore"], "genere_id": g } }));
    assert_eq!((found(&l, "Autore Nuovo").len(), found(&l, "Autore Vecchio").len(), found(&l, "Terzo Editore").len(), found(&l, "Primo Editore").len()), (3, 0, 3, 0), "the search follows");
    let r = bulk(json!({ "set": { "genere_id": 999999, "titolo": "Rovinato" }, "aggiungi_autori": [{ "nome": "Mai Nato" }] }));
    assert!(r["fatti"] == 0 && r["errori"].as_array().unwrap().len() == 3, "{r}");
    assert!(found(&l, "Rovinato").is_empty() && list(&l, "authors", "Mai Nato").is_empty() && at(&l, ids[0])["genere_id"] == g);
    assert_eq!(l.no("POST", "/api/books/bulk", json!({ "ids": [], "set": { "genere_id": g } })).0, 422);
    l.del(&format!("/api/books/{}", ids[2]));
    let r = bulk(json!({ "set": { "collana": "Dopo" } }));
    assert!(r["fatti"] == 2 && r["errori"][0]["id"] == ids[2], "the deleted one is reported: {r}");
}

// mobile-language-filter-282.unit.php
#[test]
fn languages_and_the_order_by_author() {
    let l = lib();
    let g = new(&l, "genres", json!({ "nome": "Genere lingua" }));
    let b = |t: &str, who: &str, lang: Value| l.book(json!({ "titolo": t, "lingua": lang, "genere_id": g, "autori": if who.is_empty() { json!([]) } else { json!([{ "nome": who }]) }, "editori": ["Casa Lingua"] }));
    b("Uno", "Anna Zeta", json!("Italiano"));
    b("Due", "Zoe Alfa", json!(" italiano "));
    b("Tre", "", json!("English"));
    b("Quattro", "", Value::Null);
    b("Cinque", "", json!("  "));
    let gone = b("Sei", "", json!("Deutsch"));
    l.del(&format!("/api/books/{gone}"));
    assert_eq!(nomi(l.get("/api/options")["lingue_usate"].as_array().unwrap()), ["English", "Italiano"]);
    let n = |q: String| l.get(&format!("/api/books?{q}"))["total"].clone();
    let (who, ed) = (list(&l, "authors", "Zoe")[0]["id"].clone(), list(&l, "publishers", "Casa Lingua")[0]["id"].clone());
    assert_eq!((n("lingua=Italiano".into()), n(format!("lingua=Italiano&genere={g}")), n(format!("lingua=Italiano&autore={who}")), n(format!("lingua=English&editore={ed}"))), (json!(2), json!(2), json!(1), json!(1)));
    let order = |d: &str| l.titles(&format!("/api/books?sort=autore{d}"));
    assert_eq!((&order("")[..2], &order("&dir=desc")[..2]), (&["Due".to_string(), "Uno".into()][..], &["Uno".to_string(), "Due".into()][..]), "by surname, the authorless last both ways");
}
// same file: capitals and spaces do not make another language, not even of one without a list entry
#[test]
fn a_language_has_one_spelling() {
    let l = lib();
    for x in ["Klingon", " klingon ", "KLINGON"] { l.book(json!({ "titolo": x, "lingua": x })); }
    let used = l.get("/api/options")["lingue_usate"].clone();
    assert_eq!(used, json!([{ "nome": "Klingon" }]));
    assert_eq!(l.get("/api/books?lingua=Klingon")["total"], 3);
}

// bookdescription-render-313.unit.php, richtext-nl2br-313.unit.php, html-sanitizer.unit.php (descriptions are plain text here)
#[test]
fn descriptions_keep_their_paragraphs() {
    let l = lib();
    let d = |s: Value| at(&l, l.book(json!({ "titolo": "D", "descrizione": s })))["descrizione"].clone();
    assert!(d(Value::Null).is_null() && d(json!("")).is_null());
    assert_eq!(d(json!("Prima riga\r\nSeconda riga")), "Prima riga\nSeconda riga");
    assert_eq!(d(json!("Uno\nDue\nTre")), "Uno\nDue\nTre");
    for (h, parts) in [("<p>Америка&hellip;</p>\n<p>Однако&hellip;</p>", vec!["Америка…", "Однако…"]), ("<p class=\"x\">Uno</p><p>Due</p><p>Tre</p>", vec!["Uno", "Due", "Tre"]), ("Uno<br>Due<br/>Tre", vec!["Uno", "Due", "Tre"]), ("<ul><li>a</li><li>b</li></ul>", vec!["a", "b"])] {
        let p = text::html_to_plain(h);
        let got: Vec<&str> = p.lines().map(|x| x.trim_start_matches(['-', '•', ' '])).filter(|x| !x.is_empty()).collect();
        assert_eq!(got, parts, "{h}");
    }
    for h in ["<p onclick=\"x()\">Ciao</p>", "<iframe src=\"https://evil\"></iframe>Ciao", "<a href=\"javascript:alert(1)\">Ciao</a>", "<strong>Ciao</strong>", "<style>p{}</style>Ciao"] {
        assert!(!text::html_to_plain(h).contains('<') && text::html_to_plain(h).ends_with("Ciao"), "{h}: {:?}", text::html_to_plain(h));
    }
}
// not in the originals: found while porting html-sanitizer.unit.php. A sign that is no tag is text
#[test]
fn less_than_is_not_a_tag() {
    let l = lib();
    for s in ["se x < y e y > z", "2 <3 e 5> 4"] {
        assert_eq!(at(&l, l.book(json!({ "titolo": "D", "descrizione": s })))["descrizione"], s);
    }
}

// dewey-validator.unit.php, dewey-cascade-404.spec.js
#[test]
fn dewey_codes() {
    for (c, n) in [("823.91409", 8), ("973.0496073", 10), ("616.8588200", 10), ("599.93", 5), ("800", 1), ("810", 2), ("813", 3), ("813.123456789012", 15)] { assert_eq!((dewey::is_valid(c), dewey::level(c)), (true, Some(n)), "{c}"); }
    for c in ["82", "823.", "823.a1", "1234", "823.1234567890123", "", "8a3", " 823"] { assert!(!dewey::is_valid(c), "{c:?}"); }
    assert_eq!((dewey::parent("973.0496073").as_deref(), dewey::parent("823.9").as_deref()), (Some("973.049607"), Some("823")));
    for loc in pinakes_core::words::LANGS {
        let e = dewey::entries(loc);
        let all: std::collections::HashSet<&str> = e.iter().map(|e| e.code.as_ref()).collect();
        assert_eq!(all.len(), 1321, "{loc}");
        assert_eq!(all.len(), e.len());
        assert!(e.iter().all(|x| !x.name.trim().is_empty()), "{loc}");
        assert!(e.iter().map(|x| &x.code).eq(dewey::entries("it").iter().map(|x| &x.code)), "{loc}");
        let mut pending = dewey::inside("", loc);
        assert_eq!(pending.len(), 10);
        let mut seen = std::collections::HashSet::new();
        while let Some(node) = pending.pop() {
            pending.extend(dewey::inside(&node.code, loc));
            assert!(seen.insert(node.code), "{loc}");
        }
        assert_eq!(seen.len(), e.len(), "{loc}");
        for e in e {
            assert!(dewey::is_valid(&e.code), "{loc} {}", e.code);
            // the tables skip some steps after the point, never the three figures before it
            assert!(all.contains(&e.code[..3]) && all.contains(format!("{}0", &e.code[..2]).as_str()) && all.contains(format!("{}00", &e.code[..1]).as_str()), "{loc}: {} hangs from nothing", e.code);
        }
    }
    for (lang, term) in [("it", "mammiferi"), ("en", "mammals"), ("fr", "mammiferes"), ("es", "mamiferos"), ("de", "Säugetiere"), ("ar", "الثَّدْيِيَّات"), ("zh", "哺乳动物"), ("ca", "mamífers"), ("da", "pattedyr")] {
        assert!(dewey::search(term, lang).iter().any(|e| e.code == "599"), "{lang}: {term}");
    }
    assert_eq!(dewey::name("641.5945", "zh-CN").as_deref(), Some("意大利烹饪"));
    // a code deeper than the bundled tables
    let l = lib();
    let id = l.book(json!({ "titolo": "Donne", "classificazione_dewey": "305.42097" }));
    assert_eq!(at(&l, id)["classificazione_dewey"], "305.42097");
    let c = l.get("/api/dewey/305.42097");
    assert_eq!(c["items"].as_array().unwrap().last().unwrap()["codice"], "305.42097", "{c}");
}

// ---- search -----------------------------------------------------------------

// exact-quoted-search-501.unit.php, exact-search-core-501.unit.php: the tokenizer (its other cases are in golden.rs)
#[test]
fn quotes_make_a_term_exact() {
    let t = |s: &str| tokenize(s).into_iter().map(|t| (t.term, t.exact)).collect::<Vec<_>>();
    let (e, p) = (|s: &str| (s.to_string(), true), |s: &str| (s.to_string(), false));
    assert_eq!(t("„Häffner“"), [e("Häffner")]);
    assert_eq!(t("«Häffner»"), [e("Häffner")]);
    assert_eq!(t("24” monitor \"Häffner\""), [p("24\""), p("monitor"), e("Häffner")]);
    assert_eq!(t("5\" floppy"), [p("5\""), p("floppy")]);
    assert_eq!(t("\"1984\" orwell"), [e("1984"), p("orwell")]);
    assert_eq!(t("\"Thomas\" \"Mann\""), [e("Thomas"), e("Mann")]);
    assert_eq!(t("\"\""), []);
}

// exact-quoted-search-501.unit.php, exact-search-core-501.unit.php: what is found
#[test]
fn quoted_and_unquoted_searches() {
    let l = lib();
    for (t, a, p) in [("Die Brücke", "Rolf Haffner", ""), ("Gedichte", "Anna Häffner", ""), ("Der Zauberberg", "Thomas Mann", ""), ("Mann ohne Eigenschaften", "Thomas Bernhard", ""), ("Müller Lexikon", "", ""), ("Sconto del 50% a_b", "", "C:\\dir")] {
        l.book(json!({ "titolo": t, "autori": if a.is_empty() { json!([]) } else { json!([{ "nome": a }]) }, "parole_chiave": p }));
    }
    let who = list(&l, "authors", "Rolf")[0]["id"].clone();
    l.put(&format!("/api/authors/{who}"), json!({ "pseudonimo": "H. Mueller" }));
    for (q, want) in [("haffner", vec!["Die Brücke", "Gedichte"]), ("\"haffner\"", vec!["Die Brücke"]), ("\"HÄFFNER\"", vec!["Gedichte"]), ("\"muller\"", vec![]), ("\"thomas mann\"", vec!["Der Zauberberg"]), ("thomas mann", vec!["Der Zauberberg", "Mann ohne Eigenschaften"]),
        ("brücke \"häffner\"", vec![]), ("\"mann\" \"thomas\"", vec!["Der Zauberberg", "Mann ohne Eigenschaften"]), ("mueller", vec!["Die Brücke"]), ("50%", vec!["Sconto del 50% a_b"]), ("a_b", vec!["Sconto del 50% a_b"]), ("aXb", vec![]), ("c:\\dir", vec!["Sconto del 50% a_b"])] {
        assert_eq!(found(&l, q), want, "{q}");
    }
}

// search-index-builder.unit.php
#[test]
fn small_words_and_signs_are_searched() {
    let l = lib();
    for t in ["The Hobbit", "A Feast for Crows", "C++ Primer", "Q&A handbook", "Il nome della rosa"] { l.book(json!({ "titolo": t })); }
    for (q, want) in [("The Hobbit", "The Hobbit"), ("for Crows", "A Feast for Crows"), ("C++ Primer", "C++ Primer"), ("C++", "C++ Primer"), ("Q&A handbook", "Q&A handbook"), ("Q&A", "Q&A handbook"), ("nome della rosa", "Il nome della rosa"), ("the", "The Hobbit")] {
        assert_eq!(found(&l, q), [want], "{q}");
    }
}

// search-relevance-weighting.unit.php, mobile-search-relevance.unit.php (the order by relevance is dropped)
#[test]
fn every_field_is_searched() {
    let l = lib();
    let mut n = vec![];
    for b in [json!({ "titolo": "Zanzibar uno" }), json!({ "titolo": "Due", "autori": [{ "nome": "Anna Zanzibar" }] }), json!({ "titolo": "Tre", "sottotitolo": "Verso Zanzibar" }), json!({ "titolo": "Quattro", "editori": ["Altro", "Zanzibar Press"] }),
        json!({ "titolo": "Cinque", "parole_chiave": "zanzibar" }), json!({ "titolo": "Sei", "descrizione": "Parla di Zanzibar." })] { n.push(l.book(b)); }
    l.book(json!({ "titolo": "Sette" }));
    assert_eq!(found(&l, "zanzibar").len(), 6);
    let mut seen: Vec<Value> = (1..=3).flat_map(|p| l.get(&format!("/api/books?q=zanzibar&per=2&page={p}"))["items"].as_array().unwrap().iter().map(|b| b["id"].clone()).collect::<Vec<_>>()).collect();
    seen.sort_by_key(|x| x.as_i64()); seen.dedup();
    assert_eq!(seen.len(), 6, "no book on two pages");
    let p = list(&l, "publishers", "Zanzibar")[0]["id"].clone();
    assert_eq!(l.titles(&format!("/api/books?editore={p}")), ["Quattro"], "a second publisher counts");
    assert!(l.get("/api/books?per=100000")["items"].as_array().unwrap().len() == 7);
    l.book(json!({ "titolo": "Q&amp;A per tutti" }));
    assert_eq!(found(&l, "Q&A").len(), 1);
}
// same files: a star alone asks for nothing
#[test]
fn a_star_alone_is_not_a_word() {
    let l = lib();
    l.book(json!({ "titolo": "Zanzibar" }));
    for q in ["zanzibar".into(), format!("{}zanzibar", "* ".repeat(30)), "**".into()] { assert_eq!(found(&l, &q), ["Zanzibar"], "{q:?}"); }
}

// security-audit-search-term-cap.unit.php
#[test]
fn a_repeated_word_counts_once() {
    let l = lib();
    l.book(json!({ "titolo": "Il nome della rosa xy" }));
    l.book(json!({ "titolo": "Il nome della rosa" }));
    assert_eq!(found(&l, "nome rosa xy"), ["Il nome della rosa xy"]);
    assert_eq!(found(&l, &"e ".repeat(4000)).len(), 2);
    let q = format!("{}{}xy", "nome ".repeat(15), "NOME ".repeat(15));
    assert_eq!(found(&l, &q), ["Il nome della rosa xy"], "thirty times 'nome' is one word: the last one still counts");
}

// ---- people, publishers, genres, series, shelves ----------------------------

// contributor-roles-237.unit.php, exact-quoted-search-501.unit.php (AuthorNormalizer)
#[test]
fn names_are_read_as_people() {
    let split = |s: &str| names::split(s);
    assert_eq!(split("Levi, Primo").len(), 1);
    assert_eq!(split("García Márquez, Gabriel José").len(), 1);
    assert_eq!(split("Levi, Primo; Eco, Umberto").len(), 2);
    assert_eq!(split("O&#039;Brien, Flann; Rossi, Mario").len(), 2);
    assert_eq!(names::unquoted("\"Häffner, Rolf\""), "Rolf Häffner");
    assert_eq!(names::unquoted("\"Pippo\" Inzaghi"), "\"Pippo\" Inzaghi");
}

// contributor-roles-237.unit.php
#[test]
fn a_pen_name_finds_but_does_not_stand_in() {
    let l = lib();
    let id = new(&l, "authors", json!({ "nome": "Mario Reale", "pseudonimo": "Penna Finta" }));
    let b = l.book(json!({ "titolo": "Uno", "autori": [{ "id": id }] }));
    assert_eq!((nomi(&list(&l, "authors", "Penna")), found(&l, "penna finta")), (vec!["Mario Reale"], vec!["Uno".to_string()]));
    clean(&l, "", "titolo;autori\nDue;Penna Finta\n");
    assert_eq!(list(&l, "authors", "Penna").len(), 2, "a file that says 'Penna Finta' means somebody of that name");
    let at_b = format!("/api/books/{b}");
    // a refused person undoes the whole save
    for bad in [json!(9223372036854775807i64), json!(0), json!(-1)] {
        assert_eq!(l.no("PUT", &at_b, json!({ "titolo": "Cambiato", "autori": [{ "id": bad }] })).0, 422, "{bad}");
        assert_eq!(l.no("POST", "/api/books", json!({ "titolo": "Mai", "autori": [{ "id": bad }] })).0, 422, "{bad}");
        assert!(at(&l, b)["titolo"] == "Uno" && at(&l, b)["autori"][0]["id"] == id && found(&l, "Mai").is_empty());
    }
    l.put(&at_b, json!({ "autori": [{ "id": id }, { "nome": "Co Autore", "ruolo": "co-autore" }, { "nome": "Illo Stratore", "ruolo": "illustratore" }] }));
    let seen = at(&l, b);
    l.put(&at_b, json!({ "titolo": "Uno", "autori": seen["autori"] }));
    assert_eq!(role(&at(&l, b), "co-autore"), ["Co Autore"], "sent back as it was read");
    l.put(&at_b, json!({ "titolo": "Solo titolo" }));
    assert_eq!(at(&l, b)["autori"].as_array().unwrap().len(), 3);
    l.put(&at_b, json!({ "autori": [{ "id": id }] }));
    assert!(role(&at(&l, b), "illustratore").is_empty() && found(&l, "Illo Stratore").is_empty(), "removed from the search too");
    for n in ["Wild_Author", "WildXAuthor", "Cento%Author"] { l.book(json!({ "titolo": n, "autori": [{ "nome": n }] })); }
    assert_eq!(list(&l, "authors", "Wild_Author").len(), 1);
}
// contributor-autocomplete-config.unit.php: a list opened with the name as catalogues write it
#[test]
fn an_author_is_found_surname_first() {
    let l = lib();
    new(&l, "authors", json!({ "nome": "Primo Levi" }));
    for q in ["pri", "lev", "Levi Primo", "Levi, Primo"] { assert_eq!(nomi(&list(&l, "authors", q)), ["Primo Levi"], "{q}"); }
}

// issue-501-quoted-new-author.spec.js, issue-74-author-selection.spec.js
#[test]
fn quotes_tell_two_authors_apart() {
    let l = lib();
    let add = |t: &str, n: &str| at(&l, l.book(json!({ "titolo": t, "autori": [{ "nome": n }] })))["autori"][0].clone();
    let one = add("Uno", "Haffner");
    assert_eq!(add("Due", "Häffner")["id"], one["id"], "accents alone do not make another person");
    let two = add("Tre", "\"Häffner\"");
    assert!(two["id"] != one["id"] && two["nome"] == "Häffner", "{two}");
    assert_eq!((add("Quattro", "Häffner")["id"].clone(), add("Cinque", "Haffner")["id"].clone()), (two["id"].clone(), one["id"].clone()), "now each finds its own");
    assert_eq!(list(&l, "authors", "haffner").len(), 2);
}

// flows-d3-author-publisher-merge-delete.unit.php, data-integrity-audit.spec.js (an author in two roles counts once)
#[test]
fn merging_and_deleting_people_and_publishers() {
    let l = lib();
    for (kind, field) in [("authors", "autori"), ("publishers", "editori")] {
        let id: Vec<i64> = ["Tieni", "Doppio", "Libero"].iter().map(|n| new(&l, kind, json!({ "nome": n }))).collect();
        let b = l.book(json!({ "titolo": kind, field: [{ "id": id[1] }] }));
        let merge = |k: Value, o: Value| l.no("POST", &format!("/api/{kind}/merge"), json!({ "tieni": k, "altri": o })).0;
        assert_eq!(merge(json!(999999), json!([id[1]])), 404);
        for bad in [json!([id[0]]), json!({}), json!("abc"), json!(true), json!(1.5), json!(0), json!(-1)] { merge(bad, json!([id[1]])); }
        assert_eq!((merge(json!(id[0]), json!([id[0]])), merge(json!(id[0]), json!([]))), (422, 422), "two different ones are needed");
        assert_eq!(at(&l, b)[field][0]["id"], id[1], "nothing moved");
        l.post(&format!("/api/{kind}/merge"), json!({ "tieni": id[0], "altri": [id[1]] }));
        assert_eq!(at(&l, b)[field][0]["id"], id[0]);
        assert_eq!(l.no("DELETE", &format!("/api/{kind}/{}", id[0]), Value::Null).0, 409, "in use");
        l.del(&format!("/api/{kind}/{}", id[2]));
        l.del(&format!("/api/books/{b}"));
        l.del(&format!("/api/{kind}/{}", id[0]));
    }
    l.book(json!({ "titolo": "Due ruoli", "autori": [{ "nome": "Doppio Ruolo" }, { "nome": "Doppio Ruolo", "ruolo": "illustratore" }] }));
    assert_eq!(list(&l, "authors", "Doppio Ruolo")[0]["libri"], 1);
}
// same file: a duplicate that is already gone does not stop the others
#[test]
fn a_missing_duplicate_does_not_stop_a_merge() {
    let l = lib();
    let id: Vec<i64> = ["Tieni", "Doppio"].iter().map(|n| new(&l, "authors", json!({ "nome": n }))).collect();
    let (s, v) = l.call("POST", "/api/authors/merge", json!({ "tieni": id[0], "altri": [id[1], 999999] }));
    assert_eq!(s, 200, "{v}");
    assert_eq!(nomi(&list(&l, "authors", "")), ["Tieni"]);
}

// flows-d3-publisher-form-fields.unit.php, swal-publishers.spec.js, swal-authors.spec.js
#[test]
fn a_publisher_card() {
    let l = lib();
    let id = new(&l, "publishers", json!({ "nome": "Casa", "sito_web": "https://casa.example", "note": "Nota" }));
    let p = format!("/api/publishers/{id}");
    l.put(&p, json!({ "nome": "Casa Editrice" }));
    let v = l.get(&p);
    assert!(v["nome"] == "Casa Editrice" && v["sito_web"] == "https://casa.example" && v["note"] == "Nota", "{v}");
    assert_eq!(l.no("PUT", &p, json!({ "nome": "Altro", "sito_web": "not-a-url" })).0, 422);
    assert_eq!(l.no("PUT", &p, json!({ "nome": " " })).0, 422);
    assert_eq!(l.get(&p), v, "refused: nothing written");
    for kind in ["publishers", "authors", "series", "genres"] { assert_eq!(l.no("POST", &format!("/api/{kind}"), json!({ "nome": "" })).0, 422, "{kind}"); }
    assert_eq!(l.no("POST", "/api/publishers", json!({ "nome": "casa editrice" })).0, 409);
}
// swal-authors.spec.js: "Date Non Valide"
#[test]
fn nobody_dies_before_being_born() {
    let l = lib();
    let (s, v) = l.call("POST", "/api/authors", json!({ "nome": "Date Non Valide", "data_nascita": "2000-01-01", "data_morte": "1990-01-01" }));
    assert_eq!(s, 422, "{v}");
    assert!(list(&l, "authors", "Date Non Valide").is_empty());
}

// multi-publisher.spec.js, data-integrity-audit.spec.js
#[test]
fn several_publishers() {
    let l = lib();
    let have = new(&l, "publishers", json!({ "nome": "Esistente" }));
    let id = l.book(json!({ "titolo": "Multi", "editori": ["Primo Ed", "Secondo Ed", "Terzo Ed"] }));
    assert_eq!(publishers(&at(&l, id)), ["Primo Ed", "Secondo Ed", "Terzo Ed"]);
    let two = l.book(json!({ "titolo": "Due", "editori": ["esistente", "Esistente", { "id": have }] }));
    assert_eq!((at(&l, two)["editori"].as_array().unwrap().len(), at(&l, two)["editori"][0]["id"].as_i64(), list(&l, "publishers", "esistente").len()), (1, Some(have), 1));
    l.put(&format!("/api/books/{id}"), json!({ "editori": ["Primo Ed", "Terzo Ed", "Quarto Ed"] }));
    assert_eq!(publishers(&at(&l, id)), ["Primo Ed", "Terzo Ed", "Quarto Ed"]);
}

// genre-cascade-delete.unit.php, genre-bugs.spec.js, genre-merge-rearrange.spec.js, data-integrity-audit.spec.js
#[test]
fn genres_move_merge_and_go() {
    let l = lib();
    let g = |n: &str, p: Option<i64>| new(&l, "genres", json!({ "nome": n, "parent_id": p }));
    let (a, b) = (g("ParentA", None), g("ParentB", None));
    let c = g("ChildX", Some(a));
    let shelf = new(&l, "shelves", json!({ "stanza": "Studio", "scaffale": "G1", "mensola": "1", "genere_id": c }));
    let id = l.book(json!({ "titolo": "Dentro", "genere_id": c, "posizione_id": shelf }));
    assert_eq!(l.no("DELETE", &format!("/api/genres/{a}"), Value::Null).0, 409, "a group is not deleted with what it holds");
    l.put(&format!("/api/genres/{c}"), json!({ "parent_id": b }));
    assert_eq!((l.titles(&format!("/api/books?genere={a}")).len(), l.titles(&format!("/api/books?genere={b}")).len(), l.titles(&format!("/api/books?genere={c}")).len()), (0, 1, 1));
    l.put(&format!("/api/genres/{c}"), json!({ "nome": "ChildY" }));
    assert!(at(&l, id)["genere"] == "ChildY" && list(&l, "genres", "hildY").len() == 1, "a rename keeps the place, part of a name finds it");
    let t = g("Target", Some(b));
    l.post("/api/genres/merge", json!({ "tieni": t, "altri": [c] }));
    assert!(at(&l, id)["genere_id"] == t && at(&l, id)["posizione_id"] == shelf && l.get(&format!("/api/shelves/{shelf}"))["genere_id"] == t, "the shelf follows");
    assert_eq!(l.no("GET", &format!("/api/genres/{c}"), Value::Null).0, 404);
}
// genre-cascade-delete.unit.php: a genre with a shelf of its own
#[test]
fn a_genre_with_a_shelf_can_go() {
    let l = lib();
    let g = new(&l, "genres", json!({ "nome": "Con scaffale" }));
    let s = new(&l, "shelves", json!({ "scaffale": "G1", "genere_id": g }));
    // unlike Pinakes: here the genre of a shelf is only a suggestion, and the shelf stays
    l.del(&format!("/api/genres/{g}"));
    assert!(l.get(&format!("/api/shelves/{s}"))["genere_id"].is_null());
}

// issue-153-scaffale-multichar.spec.js
#[test]
fn bookcases_with_long_codes() {
    let l = lib();
    let id: Vec<i64> = ["L1", "L2", "ZT1", "ZT2"].iter().map(|s| new(&l, "shelves", json!({ "scaffale": s }))).collect();
    assert_eq!(list(&l, "shelves", "").iter().map(|s| s["scaffale"].as_str().unwrap()).collect::<Vec<_>>(), ["L1", "L2", "ZT1", "ZT2"]);
    assert!(id.windows(2).all(|w| w[0] != w[1]));
}

// series-collane-crud.spec.js, series-cycles.spec.js, collane-management.spec.js, seeds/books-seed.sql (volumes of a series)
#[test]
fn a_series_and_its_books() {
    let l = lib();
    let s = new(&l, "series", json!({ "nome": "I Mondi di Aldebarano", "descrizione": "Leo" }));
    let ids: Vec<i64> = (1..=5).map(|n| l.book(json!({ "titolo": format!("Aldebaran {n}"), "collana": "I Mondi di Aldebarano", "numero_serie": n.to_string() }))).collect();
    let n = || l.get(&format!("/api/series/{s}"))["libri"].clone();
    assert_eq!(n(), 5);
    l.del(&format!("/api/books/{}", ids[4]));
    assert_eq!(n(), 4, "a deleted book is not counted");
    l.put(&format!("/api/books/{}", ids[0]), json!({ "collana": Value::Null }));
    assert_eq!((n(), at(&l, ids[0])["titolo"].clone()), (json!(3), json!("Aldebaran 1")));
    l.put(&format!("/api/books/{}", ids[1]), json!({ "numero_serie": "7" }));
    assert!(at(&l, ids[1])["numero_serie"] == "7" && at(&l, ids[1])["collana_id"] == s);
    l.put(&format!("/api/series/{s}"), json!({ "descrizione": "Nuova descrizione" }));
    assert!(l.get(&format!("/api/series/{s}"))["descrizione"] == "Nuova descrizione" && n() == 3);
    l.post("/api/books/bulk", json!({ "ids": [ids[0], ids[1]], "set": { "collana": "Altra Saga" } }));
    let other = list(&l, "series", "Altra Saga")[0].clone();
    assert_eq!((other["libri"].clone(), n()), (json!(2), json!(2)));
    l.post("/api/series/merge", json!({ "tieni": s, "altri": [other["id"]] }));
    assert_eq!(n(), 4);
    l.del(&format!("/api/series/{s}"));
    assert!(ids[..4].iter().all(|i| at(&l, *i)["collana"].is_null()) && list(&l, "series", "").is_empty());
    for name in ["🐉 series 𩸽", "O'Brien 100% _ chars", "<img src=x onerror=alert(1)>", "Zorro"] {
        let id = l.book(json!({ "titolo": name, "collana": name }));
        assert_eq!(at(&l, id)["collana"], name);
        assert_eq!(nomi(&list(&l, "series", name)), [name]);
    }
    assert_eq!(nomi(&list(&l, "series", "100%")), ["O'Brien 100% _ chars"]);
}
// series-collane-crud.spec.js: the order of names and numbers
#[test]
fn series_are_in_alphabetical_order() {
    let l = lib();
    for n in ["Zorro", "Èvent", "Álfa"] { l.book(json!({ "titolo": n, "collana": n })); }
    assert_eq!(nomi(&list(&l, "series", "")), ["Álfa", "Èvent", "Zorro"]);
    assert_eq!(l.titles("/api/books?sort=collana"), ["Álfa", "Èvent", "Zorro"]);
}
#[test]
fn volumes_go_by_number_then_by_word() {
    let l = lib();
    for n in ["Vol. 5", "10", "2", "5b", "1", ""] { l.book(json!({ "titolo": format!("N{n}"), "collana": "Saga", "numero_serie": n })); }
    let s = list(&l, "series", "Saga")[0]["id"].clone();
    let t = l.titles(&format!("/api/books?collana={s}&sort=collana"));
    let at = |n: &str| t.iter().position(|x| x == &format!("N{n}")).unwrap();
    assert!(at("1") < at("2") && at("2") < at("10"), "{t:?}");
    assert!(at("10") < at("Vol. 5"), "plain numbers first: {t:?}");
}

// series-rename-same-row.unit.php
#[test]
fn renaming_a_series() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Uno", "collana": "Foo Saga", "numero_serie": "3" }));
    let s = at(&l, b)["collana_id"].as_i64().unwrap();
    let p = format!("/api/series/{s}");
    for n in ["foo saga", "Föo Saga"] {
        assert_eq!(l.put(&p, json!({ "nome": n }))["id"], s);
        let x = at(&l, b);
        assert!(x["collana"] == n && x["collana_id"] == s && x["numero_serie"] == "3", "{x}");
    }
    let two = l.book(json!({ "titolo": "Due", "collana": "Bar Saga" }));
    let bar = at(&l, two)["collana_id"].clone();
    assert_eq!(l.put(&format!("/api/series/{bar}"), json!({ "nome": "Föo Saga" }))["id"], s, "joined to the one of that name");
    assert_eq!((at(&l, two)["collana_id"].clone(), list(&l, "series", "").len()), (json!(s), 1));
}

// ---- files in and out -------------------------------------------------------

const HEAD: &str = "titolo;isbn13;autori;traduttore;genere;editore;parole_chiave;descrizione\n";
// import-csv-e2e.spec.js
#[test]
fn an_import_changes_only_the_chosen_fields() {
    let l = lib();
    let i = "9788804671664";
    clean(&l, "", &format!("{HEAD}Titolo A;{i};Autore Alfa;Trad Alfa;Genere Alfa;Editore Alfa;kw a;Desc A\n"));
    let two = format!("{HEAD}Titolo B;{i};Autore Beta;Trad Beta;Genere Beta;Editore Beta;kw b;Desc B\n");
    let none = |k: &str, n: &str| list(&l, k, n).is_empty();
    let nothing = by_isbn(&l, i);
    clean(&l, "&campi=", &two);
    let b = by_isbn(&l, i);
    assert!(["titolo", "autori", "editori", "genere", "parole_chiave", "descrizione"].iter().all(|k| b[*k] == nothing[*k]), "nothing chosen, nothing changed: {b}");
    assert!(none("authors", "Beta") && none("genres", "Genere Beta") && none("publishers", "Beta"), "and nothing left lying around");
    clean(&l, "&campi=contributori,genere,editore,parole_chiave,descrizione,titolo", &two);
    let b = by_isbn(&l, i);
    assert!(b["titolo"] == "Titolo B" && b["genere"] == "Genere Beta" && publishers(&b) == ["Editore Beta"] && b["parole_chiave"] == "kw b" && b["descrizione"] == "Desc B", "{b}");
    assert_eq!((role(&b, "principale"), role(&b, "traduttore"), none("authors", "Autore Beta")), (vec!["Autore Alfa".to_string()], vec!["Trad Beta".to_string()], true));
    clean(&l, "", &two);
    assert_eq!(role(&by_isbn(&l, i), "principale"), ["Autore Beta"]);
    assert_eq!(found(&l, "Autore Alfa").len(), 0);
}
#[test]
fn an_import_leaves_the_year_alone_and_needs_no_title() {
    let l = lib();
    clean(&l, "", "titolo;isbn13;anno;edizione\nX;9788804671664;1999;Prima edizione\n");
    clean(&l, "&campi=edizione", "titolo;isbn13;anno;edizione\nX;9788804671664;2005;Seconda edizione\n");
    let b = by_isbn(&l, "9788804671664");
    assert!(b["anno_pubblicazione"] == 1999 && b["edizione"] == "Seconda edizione", "{b}");
    clean(&l, "&campi=edizione", "titolo;isbn13;edizione\n;9788804671664;Terza edizione\n");
    let b = by_isbn(&l, "9788804671664");
    assert!(b["titolo"] == "X" && b["edizione"] == "Terza edizione", "{b}");
}
// import-csv-e2e.spec.js: a CSV, then a TSV with every field different
#[test]
fn a_tsv_overwrites_every_family() {
    let l = lib();
    let head = "isbn13;titolo;sottotitolo;autori;editore;anno_pubblicazione;lingua;edizione;numero_pagine;genere;descrizione;formato;prezzo;collana;numero_serie;traduttore;parole_chiave;classificazione_dewey\n";
    clean(&l, "", &format!("{head}9788804671664;T1;S1;Primo Autore;E1;1990;Italiano;1. ed.;100;G uno;D1;brossura;15.50;C1;1;Trad Uno;k1;853\n"));
    clean(&l, "", &format!("{head}9788804671664;T2;S2;Secondo Autore;E2;2001;English;2. ed.;200;G due;D2;rilegato;21.90;C2;2;Trad Due;k2;823.912\n").replace(';', "\t"));
    let b = by_isbn(&l, "9788804671664");
    for (k, v) in [("titolo", json!("T2")), ("sottotitolo", json!("S2")), ("anno_pubblicazione", json!(2001)), ("lingua", json!("English")), ("edizione", json!("2. ed.")), ("numero_pagine", json!(200)), ("genere", json!("G due")), ("descrizione", json!("D2")),
        ("formato", json!("rilegato")), ("prezzo", json!(21.9)), ("collana", json!("C2")), ("numero_serie", json!("2")), ("parole_chiave", json!("k2")), ("classificazione_dewey", json!("823.912"))] {
        assert_eq!(b[k], v, "{k}");
    }
    assert_eq!((role(&b, "principale"), role(&b, "traduttore"), publishers(&b)), (vec!["Secondo Autore".to_string()], vec!["Trad Due".to_string()], vec!["E2"]));
    assert_eq!(l.get("/api/books")["total"], 1);
}

// contributor-roundtrip-roles.unit.php
#[test]
fn roles_out_and_back() {
    for (h, want) in [("autori", "autori"), ("co-authors", "co_autori"), ("colorist", "colorista")] { assert_eq!(exchange::header(h), want); }
    let l = lib();
    let id = l.book(json!({ "titolo": "Ruoli", "isbn13": "9788804671664", "autori": [{ "nome": "Primary Person" }, { "nome": "Second Principal" }, { "nome": "Co Person", "ruolo": "co-autore" }, { "nome": "Translator Person", "ruolo": "traduttore" },
        { "nome": "Illustrator Person", "ruolo": "illustratore" }, { "nome": "Editor Person", "ruolo": "curatore" }, { "nome": "Color Person", "ruolo": "colorista" }] }));
    clean(&l, "", "titolo;isbn13;autori\nRuoli;9788804671664;Primary Person;\n");
    assert_eq!(role(&at(&l, id), "colorista"), ["Color Person"], "a file without the column says nothing of it");
    l.put(&format!("/api/books/{id}"), json!({ "autori": [{ "nome": "Primary Person" }, { "nome": "Second Principal" }, { "nome": "Co Person", "ruolo": "co-autore" }, { "nome": "Translator Person", "ruolo": "traduttore" },
        { "nome": "Illustrator Person", "ruolo": "illustratore" }, { "nome": "Editor Person", "ruolo": "curatore" }, { "nome": "Color Person", "ruolo": "colorista" }] }));
    let f = String::from_utf8(l.file("/api/export?formato=librarything")).unwrap();
    let mut rd = csv::ReaderBuilder::new().delimiter(b'\t').from_reader(f.trim_start_matches('\u{feff}').as_bytes());
    let h = rd.headers().unwrap().clone();
    let r = rd.records().next().unwrap().unwrap();
    let cell = |n: &str| r[h.iter().position(|x| x == n).unwrap()].to_string();
    assert_eq!(cell("Primary Author"), "Primary Person");
    assert_eq!(cell("Secondary Author"), "Second Principal; Co Person; Translator Person; Illustrator Person; Editor Person; Color Person");
    assert_eq!(cell("Secondary Author Roles"), "; Co-author; Translator; Illustrator; Editor; Colorist");
    let two = lib();
    clean(&two, "", &f);
    let (a, b) = (at(&l, id), by_isbn(&two, "9788804671664"));
    for k in ["principale", "co-autore", "traduttore", "illustratore", "curatore", "colorista"] { assert_eq!(role(&a, k), role(&b, k), "{k}"); }
    // the model file is as wide as its header
    let m = String::from_utf8(l.file("/api/export?formato=modello")).unwrap();
    let w: Vec<usize> = csv::ReaderBuilder::new().delimiter(b';').has_headers(false).flexible(true).from_reader(m.as_bytes()).records().map(|r| r.unwrap().len()).collect();
    assert!(w.len() > 1 && w.iter().all(|n| *n == w[0]), "{w:?}");
}

// data-integrity-audit.spec.js, issue-83-90-csv-genre.spec.js
#[test]
fn a_csv_goes_out_whole_and_comes_back() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Integro", "isbn13": "9788804671664", "copie_totali": 150, "classificazione_dewey": "853.914", "editori": ["A Editore", "B Editore"], "descrizione": "First paragraph.\nIt goes on; with a separator.\nSecond paragraph.",
        "autori": [{ "nome": "Paolo Princi" }, { "nome": "Cora Coautrice", "ruolo": "co-autore" }, { "nome": "Ilaria Illus", "ruolo": "illustratore" }, { "nome": "Carlo Cura", "ruolo": "curatore" }, { "nome": "Colo Rista", "ruolo": "colorista" }] }));
    l.book(json!({ "titolo": "Altro" }));
    let f = String::from_utf8(l.file(&format!("/api/export?formato=csv&ids={id}"))).unwrap();
    assert!(!f.contains('\r'));
    let rows: Vec<csv::StringRecord> = csv::ReaderBuilder::new().delimiter(b';').has_headers(false).from_reader(f.trim_start_matches('\u{feff}').as_bytes()).records().map(|r| r.expect("as many fields as the header")).collect();
    assert_eq!(rows.len(), 2, "only the chosen book");
    let cell = |n: &str| rows[1][rows[0].iter().position(|h| h == n).unwrap_or_else(|| panic!("{n}"))].to_string();
    assert_eq!((cell("illustratore"), cell("curatore"), cell("classificazione_dewey"), cell("editore")), ("Ilaria Illus".into(), "Carlo Cura".into(), "853.914".into(), "A Editore;B Editore".into()));
    let two = lib();
    clean(&two, "", &f);
    let (a, b) = (at(&l, id), by_isbn(&two, "9788804671664"));
    for k in ["principale", "co-autore", "illustratore", "curatore", "colorista"] { assert_eq!(role(&a, k), role(&b, k), "{k}"); }
    assert!(b["copie_totali"] == 150 && b["descrizione"] == a["descrizione"] && publishers(&b) == publishers(&a), "{b}");
    assert!(list(&two, "publishers", "").len() == 2, "no publisher called 'A;B'");
}
#[test]
fn columns_with_the_same_meaning() {
    let l = lib();
    clean(&l, "", "titolo;ISBN;ISBNs;Tags;Subjects;illustratore;curatore;dewey;genere;copie_totali\n'=SUM(1+1);;9788804671664;alpha-first;beta-second;Ilaria Illus;Carlo Cura;823.912;Genere mai visto;150\n");
    let b = by_isbn(&l, "9788804671664");
    assert!(b["titolo"] == "=SUM(1+1)" && b["parole_chiave"] == "alpha-first" && b["genere"] == "Genere mai visto" && b["copie_totali"] == 150 && b["classificazione_dewey"] == "823.912", "{b}");
    assert_eq!((role(&b, "illustratore"), role(&b, "curatore")), (vec!["Ilaria Illus".to_string()], vec!["Carlo Cura".to_string()]));
}
// contributor-roles-237.unit.php, exact-quoted-search-501.unit.php: names in a file are people too
#[test]
fn entities_in_a_name_are_decoded() {
    let l = lib();
    clean(&l, "", "titolo;autori;traduttore\nAt Swim;\"O&#039;Brien, Flann; Rossi, Mario\";\"Rossi, Mario\"\n");
    let b = l.get("/api/books")["items"][0]["id"].as_i64().unwrap();
    assert_eq!(role(&at(&l, b), "principale"), ["Flann O'Brien", "Mario Rossi"]);
    assert_eq!(role(&at(&l, b), "traduttore"), ["Mario Rossi"]);
}

// fixtures/test_import_languages.csv
#[test]
fn a_csv_in_many_languages() {
    let l = lib();
    let r = clean(&l, "", &data("test_import_languages.csv"));
    let rows = csv::ReaderBuilder::new().delimiter(b';').from_reader(data("test_import_languages.csv").as_bytes()).records().count();
    assert_eq!(r["nuovi"].as_u64().unwrap() + r["aggiornati"].as_u64().unwrap(), rows as u64, "{r}");
    let b = by_isbn(&l, "9788804562627");
    assert!(b["isbn10"] == "8804562625" && b["titolo"] == "Il nome della rosa" && b["sottotitolo"] == "Un romanzo storico" && b["anno_pubblicazione"] == 1980 && b["prezzo"] == 12.5 && b["copie_totali"] == 2
        && b["collana"] == "Oscar Bestsellers" && b["numero_serie"] == "1" && b["parole_chiave"] == "medioevo, giallo" && b["classificazione_dewey"] == "853", "{b}");
    for (t, lang) in [("Der Prozess", "Deutsch"), ("L'Étranger", "Français"), ("Don Quijote de la Mancha", "Español"), ("1984", "English")] {
        let id = l.get(&format!("/api/books?q={}", enc(t)))["items"][0]["id"].as_i64().unwrap_or_else(|| panic!("{t}"));
        assert_eq!(at(&l, id)["lingua"], lang, "{t}");
    }
}
// fixtures/test_import_languages.tsv
#[test]
fn a_librarything_file_in_many_languages() {
    let l = lib();
    let r = clean(&l, "", &data("test_import_languages.tsv"));
    assert_eq!(r["formato"], "librarything");
    let b = by_isbn(&l, "9788804562627");
    assert!(role(&b, "principale") == ["Umberto Eco"] && b["lingua"] == "Italiano" && b["numero_pagine"] == 503 && b["copie_totali"] == 2 && b["rating"] == 4 && b["classificazione_dewey"] == "853" && b["parole_chiave"] == "medieval, mystery", "{b}");
    let b = l.get("/api/books?q=1984")["items"][0]["id"].as_i64().unwrap();
    assert!(at(&l, b)["prezzo"] == 9.99 && at(&l, b)["rating"] == 5 && at(&l, b)["lingua"] == "English");
}
// seeds/books-general.csv, seeds/import-csv-20books.csv, seeds/import-librarything-20books.tsv, import-librarything-e2e.spec.js, import-csv-e2e.spec.js
#[test]
fn whole_libraries_come_in_without_errors() {
    for (f, n) in [("books-general.csv", 15), ("import-csv-20books.csv", 20), ("import-librarything-20books.tsv", 20)] {
        let l = lib();
        assert_eq!(clean(&l, "", &data(f))["nuovi"], n, "{f}");
        let again = clean(&l, "", &data(f));
        assert_eq!((again["nuovi"].clone(), l.get("/api/books")["total"].clone()), (json!(0), json!(n)), "{f} twice");
        if f == "books-general.csv" {
            let b = by_isbn(&l, "9788845295492");
            assert!(role(&b, "principale") == ["J.R.R. Tolkien"] && b["collana"] == "Il Signore degli Anelli" && b["numero_serie"] == "1" && b["numero_pagine"] == 576, "{b}");
        } else if f.starts_with("import-csv") {
            let b = by_isbn(&l, "9788804707059");
            assert!(b["parole_chiave"] == "medioevo, giallo" && b["prezzo"] == 14.0 && b["copie_totali"] == 2, "{b}");
        } else {
            let b = by_isbn(&l, "9788817061186");
            assert_eq!((role(&b, "principale"), b["editori"].as_array().unwrap().len(), b["classificazione_dewey"].clone()), (vec!["Luigi Meneghello".to_string(), "Maria Corti".into()], 1, json!("853.914")), "{b}");
        }
    }
}
// seeds/import-librarything-20books.tsv: LibraryThing writes "(No name)" where nobody has the book
#[test]
fn a_librarything_file_lends_only_what_is_lent() {
    let l = lib();
    clean(&l, "", &data("import-librarything-20books.tsv"));
    let open = l.get("/api/loans?stato=aperti")["items"].as_array().unwrap().clone();
    let who: Vec<_> = open.iter().map(|x| x["persona"].as_str().unwrap()).collect();
    assert_eq!(who, ["la gatta, Misu"; 3], "three rows say 'Checked out', seventeen say '(No name)' and nothing else");
}
// seeds/librarything-aldebaran.tsv
#[test]
fn a_librarything_series() {
    let l = lib();
    assert_eq!(clean(&l, "", &data("librarything-aldebaran.tsv"))["nuovi"], 18);
    let b = l.get(&format!("/api/books?q={}", enc("La Catastrofe")))["items"][0]["id"].as_i64().unwrap();
    let b = at(&l, b);
    assert!(b["collana"] == "I Mondi di Aldebarano - Aldebarano" && b["numero_serie"] == "1" && b["rating"] == 4.5 && role(&b, "principale") == ["Leo Aldebaran"], "{b}");
}
// librarything-search-index-conflicts.unit.php
#[test]
fn a_librarything_row_and_two_books() {
    let l = lib();
    let x = l.book(json!({ "titolo": "Libro X", "isbn13": "9788804671664" }));
    let y = l.book(json!({ "titolo": "Libro Y" }));
    let head = "Book Id\tTitle\tPrimary Author\tISBNs\n";
    clean(&l, "", &format!("{head}{y}\tLibro X nuovo\tAutore X\t[9788804671664]\n"));
    assert!(at(&l, x)["titolo"] == "Libro X nuovo" && at(&l, y)["titolo"] == "Libro Y" && at(&l, y)["isbn13"].is_null(), "the ISBN decides, not the number");
}
// same file: the two codes of a row belong to two different books
#[test]
fn a_row_with_the_codes_of_two_books_is_refused() {
    let l = lib();
    let x = l.book(json!({ "titolo": "Libro X", "isbn13": "9788804671664" }));
    let z = l.book(json!({ "titolo": "Libro Z", "isbn13": "9780306406157" }));
    let r = import(&l, "", "Book Id\tTitle\tPrimary Author\tISBNs\n1\tMisto\tNessuno\t[9788804671664, 0306406152]\n");
    assert_eq!((at(&l, x)["titolo"].clone(), at(&l, z)["titolo"].clone()), (json!("Libro X"), json!("Libro Z")), "{r}");
    assert_eq!(r["errori"].as_array().unwrap().len(), 1, "{r}");
}

// ---- a server of one's own: the plugin "API Book Scraper" ---------------------

/// Covers and descriptions alone are worth having: the title comes from the catalogues.
#[test]
fn a_server_may_know_only_the_cover_and_the_text() {
    let f = |mine: &str| { let mut f = Fake::new(&[("books.example.org/97", 200, mine), ("openlibrary.org/isbn", 200, r#"{"title":"Dal catalogo","covers":[77],"publish_date":"1981"}"#)]); f.0.push(("img.example.org/buona", 200, picture())); f };
    let mine = r#"{"success":true,"data":{"description":"La mia trama.","cover_url":"https://img.example.org/buona.png"}}"#;
    let v = scrape::by_isbn(&f(mine), "9780306406157", &own()).unwrap();
    assert!(v["libro"]["titolo"] == "Dal catalogo" && v["libro"]["descrizione"] == "La mia trama.", "{v}");
    assert_eq!(v["libro"]["copertina_url"], "https://img.example.org/buona.png", "one's own picture comes before Open Library's");
    assert_eq!(v["fonti"], json!(["Fonte personale", "Open Library"]));
    // a picture that is not there leaves the place to the others
    let v = scrape::by_isbn(&f(r#"{"title":"Mio","cover_url":"https://img.example.org/persa.png"}"#), "9780306406157", &own()).unwrap();
    assert!(v["libro"]["titolo"] == "Mio" && v["libro"]["copertina_url"].as_str().unwrap().contains("covers.openlibrary.org"), "{v}");
    // nobody else knows the book: what the server says is kept, without a title
    let v = scrape::by_isbn(&Fake::new(&[("books.example.org/97", 200, r#"{"descrizione":"Solo testo"}"#)]), "9780306406157", &own()).unwrap();
    assert!(v["libro"]["descrizione"] == "Solo testo" && v["libro"]["titolo"].is_null(), "{v}");
}

#[test]
fn every_field_of_the_contract_arrives() {
    let mut f = Fake::new(&[("books.example.org/97", 200, r#"{"data":{"titolo":"T","autori":[{"nome":"Primo Levi"}],"pages":"503 pagine","series":"Oscar","series_number":4,"genres":["Giallo"],"subjects":["Medioevo","giallo"],"cover_url":"/covers/a.png","format":"CD audio","tipo_media":"audiobook"}}"#)]);
    f.0.push(("books.example.org/covers/a.png", 200, picture()));
    let b = scrape::by_isbn(&f, "9780306406157", &own()).unwrap()["libro"].clone();
    assert!(b["numero_pagine"] == 503 && b["collana"] == "Oscar" && b["numero_serie"] == "4" && b["parole_chiave"] == "Medioevo, giallo" && b["tipo_media"] == "audiolibro", "{b}");
    assert!(b["copertina_url"] == "https://books.example.org/covers/a.png" && b["autori"][0]["nome"] == "Primo Levi", "{b}");
}

/// The plugin sends the barcodes of records too.
#[test]
fn a_server_is_asked_for_barcodes() {
    let mine = Fake::new(&[("books.example.org/720642442524", 200, r#"{"title":"Nevermind","authors":["Nirvana"],"description":"Un disco."}"#)]);
    let v = pinakes_core::items::by_code(&mine, "720642442524", &own()).unwrap();
    assert!(v["libro"]["titolo"] == "Nevermind" && v["libro"]["ean"] == "0720642442524" && v["libro"]["tipo_media"].is_null() && v["fonti"] == json!(["Fonte personale"]), "{v}");
    let both = Fake::new(&[("books.example.org", 200, r#"{"description":"Il mio testo"}"#), ("api.deezer.com/album/upc", 200, r#"{"id":1,"title":"Nevermind","artist":{"name":"Nirvana"},"cover_xl":"https://e-cdns-images.dzcdn.net/a.jpg"}"#)]);
    let v = pinakes_core::items::by_code(&both, "720642442524", &own()).unwrap();
    assert!(v["libro"]["titolo"] == "Nevermind" && v["libro"]["descrizione"] == "Il mio testo" && v["libro"]["tipo_media"] == "disco" && v["libro"]["copertina_url"].is_string(), "{v}");
    assert_eq!(pinakes_core::items::by_code(&Fake::default(), "720642442524", &own()).unwrap_err().status, 404);
}

#[test]
fn a_server_is_tried_and_says_what_it_gave() {
    let st = |s: u16, b: &'static str| { let l = Fake::new(&[("books.example.org", s, b)]).lib(); l.put("/api/settings", json!({ "custom_url": "https://books.example.org/{isbn}", "custom_key": "k" })); l.get("/api/settings/custom") };
    let v = st(200, r#"{"title":"T","description":"D"}"#);
    assert!(v["stato"] == "ok" && v["titolo"] == true && v["descrizione"] == true && v["copertina"] == false && v["codice"] == "9788807900389", "{v}");
    assert_eq!(st(404, r#"{"success":false,"error":{"code":"NOT_FOUND"}}"#)["stato"], "sconosciuto");
    assert_eq!(st(200, r#"{"success":false,"error":"x"}"#)["stato"], "sconosciuto");
    for s in [401, 403] { assert_eq!(st(s, "{}")["stato"], "rifiutato"); }
    for (s, b) in [(404, "<html>"), (200, "<html>")] { assert_eq!(st(s, b)["stato"], "strano", "{s} {b}"); }
    for s in [0, 500] { assert_eq!(st(s, "")["stato"], "muto"); }
    // the server need not know the last book one has added
    let l = Fake::new(&[("books.example.org/9780306406157", 200, r#"{"title":"T"}"#)]).lib();
    l.put("/api/settings", json!({ "custom_url": "https://books.example.org/{isbn}" }));
    l.post("/api/books", json!({ "titolo": "Mio", "isbn13": "9788804820246" }));
    let v = l.get("/api/settings/custom");
    assert!(v["stato"] == "ok" && v["codice"] == "9780306406157", "{v}");
    let l = Fake::default().lib();
    assert_eq!(l.get("/api/settings/custom")["stato"], "assente");
    for bad in ["4", "61", "abc"] { assert_eq!(l.no("PUT", "/api/settings", json!({ "custom_timeout": bad })).0, 422, "{bad}"); }
    for good in ["5", "60", ""] { l.put("/api/settings", json!({ "custom_timeout": good })); }
}

/// Only one's own server is given the time one has chosen.
#[test]
fn a_slow_server_has_its_own_time() {
    struct Slow(Mutex<Vec<(String, u64)>>);
    impl Fetch for Slow {
        fn get(&self, url: &str, _: Key) -> Result<Page, String> { assert!(!url.contains("books.example.org"), "{url}"); Ok(Page { status: 404, bytes: vec![] }) }
        fn get_within(&self, url: &str, _: Key, secs: u64) -> Result<Page, String> { self.0.lock().unwrap().push((url.into(), secs)); Ok(Page { status: 200, bytes: br#"{"title":"T"}"#.to_vec() }) }
    }
    let s = Slow(Mutex::default());
    scrape::by_isbn(&s, "9780306406157", &Keys { custom_timeout: Some(45), ..own() }).unwrap();
    scrape::by_isbn(&s, "9780306406157", &own()).unwrap();
    assert_eq!(s.0.lock().unwrap().iter().map(|x| x.1).collect::<Vec<_>>(), [45, 10]);
}
