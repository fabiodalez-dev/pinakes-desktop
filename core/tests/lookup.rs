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

/// A catalogue that says when it is first asked, and answers when it is told to: time enough to change the record meanwhile.
struct Waits(std::sync::Mutex<Option<(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>)>>);
impl Fetch for Waits {
    fn get(&self, url: &str, k: Key) -> Result<Page, String> {
        let first = self.0.lock().unwrap().take();
        if let Some((asked, go)) = first { let _ = asked.send(()); let _ = go.recv(); }
        scrape::Recorded(fixtures()).get(url, k)
    }
}

/// The catalogues take seconds: a record that got another code meanwhile is not filled with the book of the old one.
#[test]
fn what_was_found_for_a_code_does_not_fill_a_record_that_has_another_now() {
    let ((asked, was_asked), (go, may_go)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
    let d = std::env::temp_dir().join(format!("pinakes-test-{}-altro-codice", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let l = Lib(pinakes_core::App::with(&d, Box::new(Waits(std::sync::Mutex::new(Some((asked, may_go)))))).unwrap(), d);
    let id = l.book(json!({ "titolo": "Da completare", "isbn13": "9788807900389" }));
    let (typed, r) = std::thread::scope(|s| {
        let t = s.spawn(|| l.call("POST", &format!("/api/books/{id}/enrich"), Value::Null));
        was_asked.recv().unwrap();
        // the number was the wrong one: the right one is typed while the catalogues are still answering
        let typed = l.call("PUT", &format!("/api/books/{id}"), json!({ "isbn13": "9788806219352" }));
        go.send(()).unwrap();
        (typed, t.join().unwrap())
    });
    assert_eq!(typed.0, 200, "{}", typed.1);
    assert_eq!((r.0, r.1["error"].as_str()), (409, Some("La scheda è cambiata. Riaprila e riprova.")), "{}", r.1);
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["isbn13"] == "9788806219352" && b["anno_pubblicazione"].is_null() && b["editori"] == json!([]) && b["cercato_il"].is_null(), "nothing of the other book is in it: {b}");
    // asked again, it is filled with what is its own
    l.post(&format!("/api/books/{id}/enrich"), Value::Null);
    assert_eq!(l.get(&format!("/api/books/{id}"))["editori"][0]["nome"], "Einaudi");
}

/// A book that comes in without its picture is in all the same. Nobody typed an address: what there is to say is that the cover was not found.
#[test]
fn a_cover_that_is_not_there_is_said_in_a_few_words() {
    let l = lib();
    let b = l.post("/api/books", l.get("/api/lookup?isbn=9788806219352")["libro"].clone());
    assert!(b["titolo"] == "Se questo è un uomo" && b["copertina"].is_null(), "{b}");
    assert_eq!(b["avviso"], "Copertina non trovata.");
    // an address somebody wrote themselves is spoken of as an address: the form says so with `copertina_scritta`
    let id = b["id"].as_i64().unwrap();
    assert_eq!(l.put(&format!("/api/books/{id}"), json!({ "copertina_url": "https://example.org/copertina.jpg", "copertina_scritta": true }))["avviso"], "L'indirizzo non contiene un'immagine utilizzabile.");
    assert_eq!(l.no("POST", &format!("/api/books/{id}/cover-url"), json!({ "url": "https://example.org/copertina.jpg" })), (422, "L'indirizzo non contiene un'immagine utilizzabile.".into()));
    assert_eq!(l.call("GET", "/api/covers/remote?url=https://example.org/copertina.jpg", Value::Null).1["error"], "L'indirizzo non contiene un'immagine utilizzabile.");
    // the portrait Wikimedia has for an author is not an address of somebody's either
    let a = l.get(&format!("/api/books/{id}"))["autori"][0]["id"].clone();
    assert_eq!(l.no("PUT", &format!("/api/authors/{a}"), json!({ "ritratto_url": "https://upload.wikimedia.org/ritratto.jpg" })), (422, "Ritratto non trovato.".into()));
}

fn own() -> Keys { Keys { custom_url: Some("https://books.example.org/{isbn}".into()), ..Keys::default() } }
/// A library whose catalogues are the answers written here.
fn lib_of(name: &str, answers: Vec<(&'static str, u16, &'static str)>) -> Lib {
    let d = std::env::temp_dir().join(format!("pinakes-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let l = Lib(pinakes_core::App::with(&d, Box::new(Fake(answers))).unwrap(), d);
    l.put("/api/settings", json!({ "lingua": "it" }));
    l
}

/// The number is the place a book has in one series: beside the name another catalogue gave it is a place the book never had.
#[test]
fn a_number_is_of_the_series_it_was_given_with() {
    let two = |mine: &'static str, theirs: &'static str| scrape::by_isbn(&Fake(vec![("books.example.org/97", 200, mine), ("openlibrary.org/isbn", 200, theirs)]), "9780306406157", &own()).unwrap()["libro"].clone();
    let b = two(r#"{"title":"T","series":"Oscar"}"#, r#"{"title":"T","series":["Biblioteca Adelphi ; 3"]}"#);
    assert!(b["collana"] == "Oscar" && b["numero_serie"].is_null(), "{b}");
    // who names the same series may know the number the first did not
    let b = two(r#"{"title":"T","series":"Oscar"}"#, r#"{"title":"T","series":["OSCAR. ; 3"]}"#);
    assert!(b["collana"] == "Oscar" && b["numero_serie"] == "3", "{b}");
    // and who gave the name is believed for the number too
    let b = two(r#"{"title":"T","series":"Oscar","series_number":7}"#, r#"{"title":"T","series":["Oscar ; 3"]}"#);
    assert!(b["collana"] == "Oscar" && b["numero_serie"] == "7", "{b}");
    // the same for a record that already names its series: what is filled in is of that one
    let l = lib_of("collana", vec![("openlibrary.org/isbn", 200, r#"{"title":"T","series":["Biblioteca Adelphi ; 3"],"number_of_pages":120}"#)]);
    let id = l.book(json!({ "titolo": "T", "isbn13": "9780306406157", "collana": "Oscar" }));
    let r = l.post(&format!("/api/books/{id}/enrich"), Value::Null);
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["collana"] == "Oscar" && b["numero_serie"].is_null() && b["numero_pagine"] == 120, "{r} {b}");
    let id = l.book(json!({ "titolo": "T", "isbn13": "9780141439518", "collana": "biblioteca adelphi" }));
    l.post(&format!("/api/books/{id}/enrich"), Value::Null);
    assert_eq!(l.get(&format!("/api/books/{id}"))["numero_serie"], "3");
}

/// What is said of an edition is of one printing: a year beside the date of another year reads as a mistake. And a list that is too long ends with a whole entry.
#[test]
fn the_year_and_the_date_agree_and_nothing_is_cut_inside_a_word() {
    let l = lib();
    let b = l.get("/api/lookup?isbn=9788806219352")["libro"].clone();
    assert!(b["anno_pubblicazione"] == 2025 && b["extra"]["data_pubblicazione"].is_null(), "SBN has the 2025 printing, Open Library the one of 2014: {b}");
    let s = b["extra"]["soggetti"].as_str().unwrap();
    assert!(s.chars().count() <= 500 && s.ends_with("World war, 1939-1945"), "{s}");
    let p = l.get("/api/lookup?isbn=9788807900389")["libro"].clone();
    assert!(p["anno_pubblicazione"] == 2019 && p["extra"]["data_pubblicazione"].is_null(), "{p}");
    let two = |mine: &'static str, theirs: &'static str| scrape::by_isbn(&Fake(vec![("books.example.org/97", 200, mine), ("openlibrary.org/isbn", 200, theirs)]), "9780306406157", &own()).unwrap()["libro"].clone();
    // who says both is believed for both, and the day of the same year is welcome
    let b = two(r#"{"title":"T","year":2001}"#, r#"{"title":"T","publish_date":"May 3, 2001"}"#);
    assert!(b["anno_pubblicazione"] == 2001 && b["extra"]["data_pubblicazione"] == "May 3, 2001", "{b}");
    // a date that came alone brings its year: the one of a later catalogue is of another printing
    let b = two(r#"{"title":"T","extra":{"data_pubblicazione":"2001-05-03"}}"#, r#"{"title":"T","publish_date":"1999"}"#);
    assert!(b["anno_pubblicazione"] == 2001 && b["extra"]["data_pubblicazione"] == "2001-05-03", "{b}");
    // a date nobody can read says nothing against a year
    let b = two(r#"{"title":"T","extra":{"data_pubblicazione":"s.d."}}"#, r#"{"title":"T","publish_date":"1999"}"#);
    assert!(b["anno_pubblicazione"] == 1999 && b["extra"]["data_pubblicazione"] == "s.d.", "{b}");
    // a record with its year is not given the date of another one, nor a record with its date another year
    let l = lib_of("anno", vec![("openlibrary.org/isbn", 200, r#"{"title":"T","publish_date":"March 2014","number_of_pages":120}"#)]);
    let id = l.book(json!({ "titolo": "T", "isbn13": "9780306406157", "anno_pubblicazione": 2025 }));
    l.post(&format!("/api/books/{id}/enrich"), Value::Null);
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["anno_pubblicazione"] == 2025 && b["extra"]["data_pubblicazione"].is_null() && b["numero_pagine"] == 120, "{b}");
    let id = l.book(json!({ "titolo": "T", "isbn13": "9780141439518", "extra": { "data_pubblicazione": "12 maggio 2025" } }));
    l.post(&format!("/api/books/{id}/enrich"), Value::Null);
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["anno_pubblicazione"].is_null() && b["extra"]["data_pubblicazione"] == "12 maggio 2025" && b["numero_pagine"] == 120, "{b}");
    // a long text ends where a word ends, a long list where an entry ends
    let long: &'static str = Box::leak(format!(r#"{{"title":"T","extra":{{"soggetti":"{}","physical_description":"{}","pubblico":"{}"}}}}"#, "Storia contemporanea, ".repeat(30), "parola ".repeat(90), "x".repeat(600)).into_boxed_str());
    let b = scrape::by_isbn(&Fake(vec![("books.example.org/97", 200, long)]), "9780306406157", &own()).unwrap()["libro"]["extra"].clone();
    let n = |k: &str| b[k].as_str().unwrap_or("").chars().count();
    assert!(b["soggetti"].as_str().unwrap().ends_with("Storia contemporanea") && n("soggetti") <= 500 && n("soggetti") > 470, "{b}");
    assert!(b["physical_description"].as_str().unwrap().ends_with(" parola") && n("physical_description") <= 500 && n("physical_description") > 490, "{b}");
    assert_eq!(n("pubblico"), 500, "one word longer than the room there is cannot end anywhere else");
}

const EN: &str = "This book describes the experiences of the author in the camp during the war. It is the story of how he and the others were kept there, and of what they had to do to stay alive.";
const IT: &str = "Il racconto della prigionia dell'autore nel campo, tra il 1944 e il 1945: una testimonianza che non è solo memoria, ma anche una riflessione sulla natura degli uomini.";

/// An Italian edition told in English reads as two books in one record: where a catalogue writes in the language of the edition, or else
/// of who reads, its words come before those of the first that answered. Nothing is thrown away because its language is not clear.
#[test]
fn the_words_in_the_language_of_the_edition_come_first() {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let mine = leak(format!(r#"{{"title":"T","description":"{EN}","subjects":["World War, 1939-1945","Personal narratives"],"extra":{{"soggetti":"World War, 1939-1945, Personal narratives"}}}}"#));
    let theirs = |tongue: &str, text: &str| leak(format!(r#"{{"title":"T","description":"{text}","subjects":["Guerra mondiale 1939-1945","Deportati"]{}}}"#, if tongue.is_empty() { String::new() } else { format!(r#","languages":[{{"key":"/languages/{tongue}"}}]"#) }));
    let ask = |mine: &'static str, theirs: &'static str, reads: &str| scrape::by_isbn(&Fake(vec![("books.example.org/97", 200, mine), ("openlibrary.org/isbn", 200, theirs)]), "9780306406157", &Keys { lingua: reads.into(), ..own() }).unwrap();
    let v = ask(mine, theirs("ita", IT), "en");
    assert!(v["libro"]["lingua"] == "Italiano" && v["libro"]["descrizione"] == IT && v["fonte_descrizione"] == "Open Library", "{v}");
    // the subjects are of who wrote the description beside them; the keywords only one catalogue gave stay, whatever they are written in
    assert!(v["libro"]["extra"]["soggetti"] == "Guerra mondiale 1939-1945, Deportati" && v["libro"]["parole_chiave"] == "World War, 1939-1945, Personal narratives", "{v}");
    let v = ask(mine, theirs("eng", IT), "it");
    assert!(v["libro"]["descrizione"] == EN && v["fonte_descrizione"] == "Fonte personale" && v["libro"]["extra"]["soggetti"] == "World War, 1939-1945, Personal narratives", "an English edition: {v}");
    // nobody says what the edition is written in: the language of who reads decides, and where no text is in it the first one stays, as it always did
    for (reads, text, from) in [("it", IT, "Open Library"), ("en", EN, "Fonte personale"), ("de", EN, "Fonte personale")] {
        let v = ask(mine, theirs("", IT), reads);
        assert!(v["libro"]["descrizione"] == text && v["fonte_descrizione"] == from, "{reads}: {v}");
    }
    // three words say nothing of their language: they are not put behind a text for that
    let v = ask(r#"{"title":"T","description":"Romanzo."}"#, theirs("ita", EN), "it");
    assert!(v["libro"]["descrizione"] == "Romanzo." && v["fonte_descrizione"] == "Fonte personale", "{v}");
    // a national library writes its subjects in its own language
    let v = scrape::by_isbn(&scrape::Recorded(fixtures()), "9788806219352", &Keys { lingua: "it".into(), ..Keys::default() }).unwrap();
    assert!(v["libro"]["descrizione"].as_str().unwrap().starts_with("This book describes") && v["fonte_descrizione"] == "Open Library", "the only one there is: {v}");
}

/// What is proposed for a record says which language it is in, and the language the record itself names counts more than the one of the catalogues.
#[test]
fn a_proposed_text_says_its_language() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Se questo è un uomo", "isbn13": "9788806219352" }));
    let c = l.get(&format!("/api/books/{id}/compare"));
    let row = |c: &Value, k: &str| c["campi"].as_array().unwrap().iter().find(|r| r["campo"] == k).cloned().unwrap_or_default();
    assert_eq!(row(&c, "descrizione")["lingua"], "English", "{c}");
    assert!(row(&c, "titolo").get("lingua").is_none() && row(&c, "parole_chiave")["lingua"].is_null(), "a title and a few nouns are not asked what they are written in: {c}");
    let d = l.get(&format!("/api/books/{id}/description"));
    assert!(d["lingua"] == "English" && d["alternative"][0]["lingua"] == "English" && d["alternative"][0]["fonte"] == "Open Library", "{d}");
    // the record is of a translation the catalogues do not tell apart: its own language chooses among what they wrote
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let wiki = leak(format!(r#"{{"query":{{"pages":{{"1":{{"extract":"Il libro di Ada Neri. {IT}"}}}}}}}}"#));
    let l = lib_of("lingue", vec![("books.example.org/97", 200, leak(format!(r#"{{"title":"T","description":"{IT}"}}"#))), ("openlibrary.org/isbn", 200, leak(format!(r#"{{"title":"T","description":"{EN}","languages":[{{"key":"/languages/ita"}}]}}"#))), ("it.wikipedia.org/w/api.php", 200, wiki)]);
    l.put("/api/settings", json!({ "custom_url": "https://books.example.org/{isbn}" }));
    let english = l.book(json!({ "titolo": "T", "isbn13": "9780306406157", "lingua": "English", "autori": [{ "nome": "Ada Neri" }] }));
    let d = l.get(&format!("/api/books/{english}/description"));
    assert!(d["descrizione"] == EN && d["lingua"] == "English" && d["fonte"] == "Open Library", "{d}");
    // the others are still there to choose, each with its language
    assert!(d["alternative"][1]["fonte"] == "Wikipedia" && d["alternative"][1]["lingua"] == "Italiano", "{d}");
    let r = l.post(&format!("/api/books/{english}/enrich"), Value::Null);
    assert_eq!(r["libro"]["descrizione"], EN, "{r}");
    // without a language of its own the record follows the catalogues, and among texts in that language the catalogue's comes before the article
    let plain = l.book(json!({ "titolo": "T", "isbn13": "9780141439518", "autori": [{ "nome": "Ada Neri" }] }));
    let d = l.get(&format!("/api/books/{plain}/description"));
    assert!(d["descrizione"] == IT && d["lingua"] == "Italiano" && d["fonte"] == "Fonte personale" && d["alternative"][1]["fonte"] == "Wikipedia", "{d}");
}

/// The guess is made on the little words a language is full of, and is given only when they leave no doubt.
#[test]
fn the_language_of_a_text_is_told_by_its_little_words() {
    use pinakes_core::lang::{guess, native};
    for (l, t) in [
        ("it", IT), ("en", EN),
        ("it", "Nel 1327 il frate Guglielmo da Baskerville e il novizio Adso da Melk arrivano in un'abbazia benedettina dell'Italia settentrionale, dove una serie di morti misteriose turba la vita dei monaci."),
        ("en", "Levi's memoir of the camp. It's the author's own account of what he saw, and of the men who didn't come back."),
        ("fr", "En 1327, le frère Guillaume de Baskerville et le novice Adso de Melk arrivent dans une abbaye bénédictine du nord de l'Italie, où une série de morts mystérieuses trouble la vie des moines."),
        ("de", "Im Jahr 1327 kommen der Mönch William von Baskerville und der Novize Adson von Melk in eine Benediktinerabtei in Norditalien, wo eine Reihe rätselhafter Todesfälle das Leben der Mönche erschüttert."),
        ("es", "En 1327 el fraile Guillermo de Baskerville y el novicio Adso de Melk llegan a una abadía benedictina del norte de Italia, donde una serie de muertes misteriosas turba la vida de los monjes."),
        ("ca", "El 1327 el frare Guillem de Baskerville i el novici Adso de Melk arriben a una abadia benedictina del nord d'Itàlia, on una sèrie de morts misterioses torba la vida dels monjos."),
        ("da", "Romanen handler om en ung kvinde, der rejser fra sin landsby til København for at finde arbejde. Her møder hun en verden, som er meget anderledes end den, hun kom fra, og hun må lære at klare sig selv uden hjælp af sin familie."),
        // the neighbours are told apart, or a Norwegian novel would be Danish and a Portuguese one Spanish
        ("no", "Romanen handler om en ung kvinne som reiser fra landsbyen sin til Oslo for å finne arbeid. Der møter hun en verden som er svært annerledes enn den hun kom fra, og hun må lære å klare seg selv uten hjelp av familien sin."),
        ("sv", "Romanen handlar om en ung kvinna som reser från sin by till Stockholm för att hitta arbete. Där möter hon en värld som är mycket annorlunda än den hon kom ifrån, och hon måste lära sig att klara sig själv utan hjälp av sin familj."),
        ("pt", "Em 1327 o frade Guilherme de Baskerville e o noviço Adso de Melk chegam a uma abadia beneditina do norte da Itália, onde uma série de mortes misteriosas perturba a vida dos monges."),
        ("nl", "In 1327 komen de monnik William van Baskerville en de novice Adso van Melk aan in een benedictijnenabdij in Noord-Italië, waar een reeks raadselachtige sterfgevallen het leven van de monniken verstoort."),
    ] {
        assert_eq!(guess(t), Some(l), "{t}");
    }
    // too little to say, or nothing a language is told by
    for t in ["", "Romanzo.", "Primo Levi", "Roman", "Auschwitz (Concentration camp), World War, 1939-1945, Italian Personal narratives, Biography", "Narrativa italiana, Romanzo storico, Medioevo",
        "Van der Waals, De Gaulle, De Sica, Van Gogh", "Война и мир — роман-эпопея Льва Николаевича Толстого, описывающий русское общество в эпоху войн против Наполеона."] {
        assert_eq!(guess(t), None, "{t}");
    }
    assert_eq!((native("it"), native("da"), native("xx")), (Some("Italiano"), Some("Dansk"), None));
}
