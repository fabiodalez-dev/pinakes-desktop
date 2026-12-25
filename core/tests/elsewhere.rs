//! The page of a book on the sites of readers and libraries, and Europeana, asked last and only with a key.
//! The answers of Europeana are made up from the documentation of its Search API.
mod common;
use common::*;
use pinakes_core::{scrape::{Fetch, Key, Page}, services, App};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

type Asked = Arc<Mutex<Vec<(String, String)>>>;
/// Europeana answers as told; every other catalogue knows nothing, but for one title when asked to.
struct Net { europeana: (u16, Value), sbn: Option<&'static str>, asked: Asked }
impl Fetch for Net {
    fn get(&self, url: &str, k: Key) -> Result<Page, String> {
        self.asked.lock().unwrap().push((url.into(), k.map(|(a, b)| format!("{a}={b}")).unwrap_or_default()));
        let page = |status, v: String| Ok(Page { status, bytes: v.into_bytes() });
        if url.contains("api.europeana.eu") { return page(self.europeana.0, self.europeana.1.to_string()); }
        match self.sbn { Some(b) if url.contains("opacmobilegw/search") => page(200, b.into()), _ => page(404, String::new()) }
    }
}
fn net(europeana: (u16, Value), sbn: Option<&'static str>, key: bool) -> (Lib, Asked) {
    let (mut l, asked) = (lib(), Asked::default());
    l.0 = App::with(&l.1, Box::new(Net { europeana, sbn, asked: asked.clone() })).unwrap();
    if key { l.put("/api/settings", json!({ "europeana_key": "chiave" })); }
    (l, asked)
}
fn calls(a: &Asked) -> Vec<(String, String)> { a.lock().unwrap().iter().filter(|c| c.0.contains("europeana")).cloned().collect() }
fn found() -> (u16, Value) {
    (200, json!({ "apikey": "chiave", "success": true, "requestNumber": 999, "itemsCount": 2, "totalResults": 2, "items": [
        { "id": "/9200365/BibliographicResource_1000054835908", "type": "TEXT", "title": ["Le rime"], "dcCreator": ["http://data.europeana.eu/agent/1", "Petrarca, Francesco"], "dcPublisher": ["Giolito"], "year": ["1547"], "dcLanguage": ["ita"], "dcDescription": ["In Venetia"], "edmPreview": ["https://api.europeana.eu/thumbnail/v2/url.json?uri=x"] },
        { "id": "javascript:alert(1)", "type": "TEXT", "title": ["Non si apre"] },
        { "id": "/1/senza_titolo", "type": "TEXT", "dcCreator": ["Nessuno"] }] }))
}

#[test]
fn a_book_with_an_isbn_has_its_pages_and_a_number_written_by_hand_wins() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Il Signore degli Anelli", "isbn13": "9788845292613" }));
    let urls = |b: &Value| b["collegamenti"].as_array().unwrap().iter().map(|x| (x["schema"].as_str().unwrap().to_string(), x["url"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(urls(&l.get(&format!("/api/books/{id}"))), [
        pair("goodreads", "https://www.goodreads.com/book/isbn/9788845292613"), pair("worldcat", "https://search.worldcat.org/search?q=bn%3A9788845292613"),
        pair("librarything", "https://www.librarything.com/isbn/9788845292613"), pair("google_books", "https://books.google.com/books?vid=ISBN9788845292613")]);
    let b = l.put(&format!("/api/books/{id}"), json!({ "identificatori": { "goodreads": "https://www.goodreads.com/book/show/9661681-il-signore-degli-anelli" } }));
    assert_eq!(urls(&b)[0], pair("goodreads", "https://www.goodreads.com/book/show/9661681"));
    // without a code there is nothing to compute, and nothing is made up
    let plain = l.book(json!({ "titolo": "Senza codice" }));
    assert_eq!(l.get(&format!("/api/books/{plain}"))["collegamenti"], json!([]));
}
#[test]
fn the_address_of_a_page_gives_its_number() {
    for (site, typed, is) in [
        ("goodreads", "https://www.goodreads.com/it/book/show/18133.Lolita", Some("18133")), ("goodreads", "18133", Some("18133")), ("goodreads", "https://example.org/book/show/1", None),
        ("worldcat", "https://search.worldcat.org/it/title/lolita/oclc/8954772", Some("8954772")), ("worldcat", "https://www.worldcat.org/title/8954772?oclcNum=1", Some("8954772")), ("worldcat", "ocm1", None),
        ("librarything", "https://www.librarything.it/work/1386/book/2", Some("1386")), ("google_books", "https://books.google.it/books?hl=it&id=zyTCAlFPjgYC&pg=PA1", Some("zyTCAlFPjgYC")),
        ("google_books", "https://www.google.com/books/edition/Lolita/zyTCAlFPjgYC?hl=it", Some("zyTCAlFPjgYC")), ("google_books", "\"><script>", None),
    ] { assert_eq!(services::number(site, typed).as_deref(), is, "{site} {typed}"); }
}
#[test]
fn europeana_is_asked_only_with_a_key_and_only_when_nobody_knows() {
    let (l, asked) = net(found(), None, false);
    assert_eq!(l.call("GET", "/api/lookup?isbn=9780306406157", json!({})).0, 404);
    assert!(calls(&asked).is_empty(), "no key, no question");
    let (l, asked) = net(found(), None, true);
    let v = l.get("/api/lookup?isbn=9780306406157");
    assert_eq!((v["libro"]["titolo"].as_str(), v["libro"]["autori"][0]["nome"].as_str(), v["libro"]["editori"][0].as_str(), v["libro"]["anno_pubblicazione"].as_i64()), (Some("Le rime"), Some("Francesco Petrarca"), Some("Giolito"), Some(1547)));
    assert_eq!(v["fonti"], json!(["Europeana"]));
    let c = calls(&asked);
    assert!(!c.is_empty() && c.iter().all(|(u, k)| k.is_empty() && !u.contains("chiave") || k == "?wskey=chiave"), "the key never stands in the address: {c:?}");
    let all: Vec<String> = asked.lock().unwrap().iter().map(|c| c.0.clone()).collect();
    let first = all.iter().position(|u| u.contains("europeana")).unwrap();
    assert!(["sbn.it", "openlibrary", "k10plus"].iter().all(|s| !all[first..].iter().any(|u| u.contains(s))), "last of all: {all:?}");
    let (l, asked) = net(found(), Some(r#"{"briefRecords":[{"titolo":"Noto / a tutti","isbn":"9780306406157"}]}"#), true);
    assert_eq!(l.get("/api/lookup?isbn=9780306406157")["libro"]["titolo"], "Noto");
    assert!(calls(&asked).is_empty(), "somebody knew it");
}
#[test]
fn a_title_nobody_knows_is_looked_for_there_and_opened() {
    let (l, _) = net(found(), None, true);
    let v = l.get("/api/lookup/search?q=rime+petrarca");
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "what has no title or no address that can be trusted is left out: {v}");
    assert_eq!(items[0]["rif"], "europeana:/9200365/BibliographicResource_1000054835908");
    let full = l.get("/api/lookup?rif=europeana:/9200365/BibliographicResource_1000054835908");
    assert_eq!((full["libro"]["titolo"].as_str(), full["fonti"][0].as_str()), (Some("Le rime"), Some("Europeana")));
    assert_eq!(l.call("GET", "/api/lookup?rif=europeana:/../x", json!({})).0, 404);
}
#[test]
fn a_key_that_is_refused_says_so() {
    let (l, _) = net((401, json!({ "success": false, "error": "Unauthorized", "code": "invalid_apikey" })), None, true);
    assert_eq!(l.get("/api/settings/europeana")["stato"], "rifiutato");
    let (l, _) = net(found(), None, true);
    assert_eq!(l.get("/api/settings/europeana")["stato"], "ok");
    l.put("/api/settings", json!({ "europeana_key": "" }));
    assert_eq!(l.get("/api/settings/europeana")["stato"], "assente");
}
