//! Catalogue answers recorded from the real services (core/examples/record.rs).
mod common;
use common::*;
use pinakes_core::scrape::{self, Fetch, Key, Keys, Page};
use serde_json::{json, Value};

/// Answers made by hand, by piece of address.
struct Fake(Vec<(&'static str, u16, &'static str)>);
impl Fetch for Fake {
    fn get(&self, url: &str, _: Key) -> Result<Page, String> {
        match self.0.iter().find(|(k, _, _)| url.contains(k)) {
            Some((_, 0, _)) => Err("down".into()),
            Some((_, s, b)) => Ok(Page { status: *s, bytes: b.as_bytes().to_vec() }),
            None => Ok(Page { status: 404, bytes: vec![] }),
        }
    }
}

/// Wikidata gives ten answers a minute to a program that does not say where it comes from.
#[test]
fn the_program_says_who_it_is() {
    assert!(scrape::UA.starts_with("PinakesDesktop/") && scrape::UA.contains("(https://"), "{}", scrape::UA);
}

/// A catalogue that asks for patience is no broken connection: the person is told to wait.
#[test]
fn too_many_requests() {
    let film = Fake(vec![("wikidata.org", 429, "")]);
    let e = pinakes_core::items::search(&film, "dvd", "Metropolis", &Keys::default()).unwrap_err();
    assert_eq!((e.status, e.msg.as_str()), (429, "Troppe ricerche ravvicinate per questo catalogo: riprova tra un minuto."));
    let off = Fake(vec![("wikidata.org", 0, "")]);
    let e = pinakes_core::items::search(&off, "dvd", "Metropolis", &Keys::default()).unwrap_err();
    assert_eq!(e.status, 502);
}

// scraping-*, issue-74-scraping-authors, sbn-client, open-library
#[test]
fn real_answers() {
    let l = lib();
    let b = |i: &str| l.get(&format!("/api/lookup?isbn={i}"))["libro"].clone();
    let has = |b: &Value, n: &str, r: &str| b["autori"].as_array().unwrap().iter().any(|a| a["nome"] == n && a["ruolo"] == r);
    let p = b("88-07-90038-6");
    assert!(p["titolo"] == "Il fu Mattia Pascal" && p["editori"][0] == "Feltrinelli" && p["anno_pubblicazione"] == 2019 && p["luogo_pubblicazione"] == "Milano" && p["lingua"] == "Italiano" && p["isbn13"] == "9788807900389", "{p}");
    assert!(has(&p, "Luigi Pirandello", "principale") && has(&p, "Antonio Gagliardi", "curatore"), "{p}");
    let c = b("9782070360024");
    assert!(c["titolo"].as_str().unwrap().to_lowercase().contains("tranger") && has(&c, "Albert Camus", "principale") && c["lingua"] == "Français", "{c}");
    let f = b("9783518368541");
    assert!(f["titolo"] == "Homo faber" && f["sottotitolo"] == "ein Bericht" && has(&f, "Max Frisch", "principale") && f["lingua"] == "Deutsch", "{f}");
    assert_eq!(b("9780141439518")["titolo"], "Pride and Prejudice");
    let s = l.get("/api/lookup/search?q=nome%20della%20rosa%20eco");
    assert!(s["items"].as_array().unwrap().len() > 5);
}

#[test]
fn what_is_looked_up_can_be_saved() {
    let l = lib();
    let r = l.get("/api/lookup?isbn=9788806219352");
    let mut b = r["libro"].clone();
    b.as_object_mut().unwrap().remove("copertina_url");
    let id = l.book(b);
    assert_eq!(l.titles("/api/books?q=levi").len(), 1);
    assert_eq!(l.get("/api/lookup?isbn=9788806219352")["posseduto"]["id"], id, "the second time it says I have it");
}

#[test]
fn unknown_wrong_and_unreachable_are_three_answers() {
    let l = lib();
    assert_eq!(l.no("GET", "/api/lookup?isbn=9788807900388", Value::Null).0, 422);
    assert_eq!(l.no("GET", "/api/lookup?isbn=9791259920553", Value::Null).0, if pinakes_core::isbn::is_isbn13("9791259920553") { 404 } else { 422 });
    assert_eq!(l.no("GET", "/api/lookup?isbn=9780306406157", Value::Null).0, 404);
    let e = scrape::by_isbn(&Fake(vec![("", 0, "")]), "9780306406157", &Keys::default()).unwrap_err();
    assert_eq!(e.status, 502);
    // one service down does not hide what another one knows
    let v = scrape::by_isbn(&Fake(vec![("opac.sbn.it", 0, ""), ("openlibrary.org/isbn", 200, r#"{"title":"Error Correction","publish_date":"May 1981","number_of_pages":320,"physical_format":"Mass Market Paperback"}"#)]), "9780306406157", &Keys::default()).unwrap();
    assert!(v["libro"]["titolo"] == "Error Correction" && v["libro"]["anno_pubblicazione"] == 1981 && !v["errori"].as_array().unwrap().is_empty(), "{v}");
}

// api-book-scraper-identifiers, api-book-scraper-settings
#[test]
fn a_source_of_ones_own() {
    let k = || Keys { custom_url: Some("https://books.example.org/{isbn}".into()), custom_key: Some("segreta".into()), ..Default::default() };
    struct Strict;
    impl Fetch for Strict {
        fn get(&self, url: &str, key: Key) -> Result<Page, String> {
            if url.starts_with("https://books.example.org") {
                assert_eq!(key, Some(("X-API-Key", "segreta")));
                assert_eq!(url, "https://books.example.org/9780306406157");
                let b = r#"{"success":true,"data":{"titolo":"Codici","autori":["Rossi, Mario"],"traduttore":["Anna Bianchi","Altro"],"numero_pagine":"120","edition":2,"prezzo":"12,50"}}"#;
                return Ok(Page { status: 200, bytes: b.into() });
            }
            assert!(key.is_none(), "the key goes to nobody else");
            Ok(Page { status: 404, bytes: vec![] })
        }
    }
    let b = scrape::by_isbn(&Strict, "9780306406157", &k()).unwrap()["libro"].clone();
    assert!(b["titolo"] == "Codici" && b["autori"][0]["nome"] == "Mario Rossi" && b["numero_pagine"] == 120 && b["prezzo"] == 12.5 && b["lingua"].is_null(), "{b}");
    for no in [r#"{"error":"x"}"#, r#"{"success":false,"data":{"title":"A"}}"#, "[]", r#"{"data":{}}"#] {
        let f = Fake(vec![("books.example.org", 200, no)]);
        assert_eq!(scrape::by_isbn(&f, "9780306406157", &k()).unwrap_err().status, 404, "{no}");
    }
}

#[test]
fn completing_fills_gaps_and_changes_nothing_else() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Il mio titolo", "isbn13": "9788807900389", "numero_pagine": 1 }));
    let r = l.post(&format!("/api/books/{id}/enrich"), Value::Null);
    assert!(!r["completati"].as_array().unwrap().is_empty());
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["titolo"] == "Il mio titolo" && b["numero_pagine"] == 1 && b["anno_pubblicazione"] == 2019 && b["editori"][0]["nome"] == "Feltrinelli", "{b}");
    let id = l.book(json!({ "titolo": "Senza codice" }));
    assert_eq!(l.no("POST", &format!("/api/books/{id}/enrich"), Value::Null).0, 422);
}

// ssrf-guard-*
#[test]
fn covers_never_come_from_the_home_network() {
    for u in ["http://127.0.0.1/a.png", "http://localhost/a.png", "http://192.168.1.1/a.png", "http://10.0.0.1/", "http://169.254.169.254/latest", "http://[::1]/", "http://[::ffff:127.0.0.1]/", "http://2130706433/", "http://0x7f.1/", "file:///etc/passwd", "http://user:p@example.org/", "http://example.org:22/", "http://100.64.0.1/", "http://[64:ff9b::7f00:1]/"] {
        let r = scrape::Web::new().get(u, None);
        assert!(r.is_err(), "{u}");
    }
}

/// A new Italian edition: only SBN knows it, and SBN has no pictures.
#[test]
fn a_cover_that_no_catalogue_has_is_looked_for_by_isbn() {
    let sbn = std::fs::read_to_string(common::fixtures().join("opac.sbn.it_opacmobilegw_search.json_isbn_9788807900389_rows_1")).unwrap();
    let sbn: &'static str = Box::leak(sbn.into_boxed_str());
    let picture: &'static str = Box::leak(format!("GIF89a{}", "x".repeat(600)).into_boxed_str());
    let at = "https://images-eu.ssl-images-amazon.com/images/P/8807900386.01.LZZZZZZZ.jpg";
    let b = scrape::by_isbn(&Fake(vec![("opac.sbn.it/opacmobilegw/search", 200, sbn), ("images-amazon.com", 200, picture)]), "9788807900389", &Keys::default()).unwrap();
    assert!(b["copertine"] == json!([at]) && b["libro"]["copertina_url"] == at, "{b}");
    // "no cover" is a picture of 43 bytes: it is not offered
    let b = scrape::by_isbn(&Fake(vec![("opac.sbn.it/opacmobilegw/search", 200, sbn), ("images-amazon.com", 200, "GIF89a")]), "9788807900389", &Keys::default()).unwrap();
    assert!(b["copertine"] == json!([]) && b["libro"]["copertina_url"].is_null(), "{b}");
}

/// The settings can say whether the key of Google Books is good, as they do for Discogs.
#[test]
fn the_key_of_google_is_tried() {
    let is = |s: u16, b: &'static str| scrape::google_state(&Fake(vec![("googleapis.com/books", s, b)]), "chiave");
    assert_eq!((is(200, r#"{"totalItems":1}"#), is(400, "{}"), is(403, "{}"), is(429, "{}"), is(0, "")), ("ok", "rifiutato", "rifiutato", "muto", "muto"));
    let l = lib();
    assert_eq!((l.get("/api/settings/google")["stato"].clone(), l.no("GET", "/api/settings/altro", Value::Null).0), (json!("assente"), 404));
}

/// Two catalogues: Open Library answers at once, the national one after `0`.
struct OneIsSlow(std::time::Duration, bool);
impl Fetch for OneIsSlow {
    fn get(&self, url: &str, _: Key) -> Result<Page, String> {
        let page = |b: &str| Ok(Page { status: 200, bytes: b.as_bytes().to_vec() });
        if url.contains("sbn.it") { std::thread::sleep(self.0); return Err("late".into()); }
        if url.contains("openlibrary.org/isbn") || url.contains("openlibrary.org/api") {
            return page(if self.1 { r#"{"title":"Pronto","publishers":["Casa"],"publish_date":"2001","authors":[{"key":"/authors/OL1A"}]}"# } else { r#"{"title":"Pronto"}"# });
        }
        if url.contains("/authors/OL1A") { return page(r#"{"name":"Ada Neri"}"#); }
        Ok(Page { status: 404, bytes: vec![] })
    }
}

#[test]
fn a_complete_answer_does_not_wait_for_a_slow_catalogue() {
    use std::{sync::Arc, time::{Duration, Instant}};
    let ask = |full: bool| {
        let t = Instant::now();
        let v = scrape::by_isbn(&scrape::Hurried::new(Arc::new(OneIsSlow(Duration::from_secs(3), full)), Duration::from_millis(200)), "9788807900389", &Keys::default()).unwrap();
        (v, t.elapsed())
    };
    let ((full, soon), (half, late)) = std::thread::scope(|s| { let (a, b) = (s.spawn(|| ask(true)), s.spawn(|| ask(false))); (a.join().unwrap(), b.join().unwrap()) });
    assert_eq!((full["libro"]["titolo"].as_str(), full["errori"][0]["nome"].as_str()), (Some("Pronto"), Some("SBN")));
    assert!(soon < late && soon < Duration::from_millis(2900), "{soon:?} {late:?}");
    // what is still missing is worth the wait
    assert!(late >= Duration::from_secs(3) && half["libro"]["titolo"] == "Pronto", "{late:?}");
}
