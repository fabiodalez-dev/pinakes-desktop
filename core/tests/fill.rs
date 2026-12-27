mod common;
use common::*;
use pinakes_core::{
    scrape::{Fetch, Key, Page, Recorded},
    App,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Barrier,
};

const LIST: &str = "/api/books/missing-media";
const FILL: &str = "/api/books/1/fill-media";
fn options(l: &Lib) -> Value {
    json!({"profilo":l.get(LIST)["profilo"],"descrizione":true,"copertina":true})
}

struct Images {
    calls: Arc<AtomicUsize>,
    wait: Option<Arc<Barrier>>,
}
impl Fetch for Images {
    fn get(&self, url: &str, key: Key) -> Result<Page, String> {
        if url.starts_with("https://openlibrary.org/search.json?title=Lessico+famigliare&author=") {
            let d = json!({"docs":[{"key":"/works/OL1449798W","author_name":["Natalia Ginzburg"],"editions":{"docs":[{"title":"Lessico famigliare","publisher":["Einaudi"]}]}}]});
            return Ok(Page {
                status: 200,
                bytes: d.to_string().into_bytes(),
            });
        }
        if url == "https://openlibrary.org/works/OL1449798W/editions.json?limit=100" {
            let d = json!({"entries":[
                {"title":"Lessico famigliare","publishers":["Einaudi"],"publish_date":"1963","languages":[{"key":"/languages/ita"}],"covers":[104]},
                {"title":"Lessico famigliare","publishers":["Einaudi"],"publish_date":"1999","languages":[{"key":"/languages/ita"}],"covers":[105]}
            ]});
            return Ok(Page {
                status: 200,
                bytes: d.to_string().into_bytes(),
            });
        }
        if url.starts_with("https://openlibrary.org/search.json?title=Il+barone+rampante&author=Italo+Calvino&publisher=Einaudi&fields=") {
            let editions=json!({"docs":[{"author_name":["Italo Calvino"],"editions":{"docs":[
                {"title":"Der Baron auf den Bäumen","publisher":["Einaudi"],"language":["ger"],"cover_i":101},
                {"title":"Il barone rampante","publisher":["Einaudi"],"language":["ger"],"cover_i":102},
                {"title":"Il barone rampante","publisher":["Altro"],"language":["ita"],"cover_i":103},
                {"title":"Il Barone Rampante","publisher":["Einaudi"],"language":["ita"],"cover_i":104}
            ]}}]});
            return Ok(Page{status:200,bytes:editions.to_string().into_bytes()});
        }
        if url.starts_with("https://covers.openlibrary.org/b/") {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if url.contains("/isbn/") || url.ends_with("/id/104-L.jpg") {
                if let Some(b) = &self.wait {
                    b.wait();
                    b.wait();
                }
                let mut v = std::io::Cursor::new(vec![]);
                image::DynamicImage::new_rgb8(80, 120)
                    .write_to(&mut v, image::ImageFormat::Jpeg)
                    .unwrap();
                return Ok(Page {
                    status: 200,
                    bytes: v.into_inner(),
                });
            }
            return Ok(Page {
                status: 200,
                bytes: vec![0; 800],
            });
        }
        Recorded(fixtures()).get(url, key)
    }
}
fn library(wait: Option<Arc<Barrier>>) -> (Lib, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let dir = tempfile::tempdir().unwrap().keep();
    let app = App::with(
        &dir,
        Box::new(Images {
            calls: calls.clone(),
            wait,
        }),
    )
    .unwrap();
    let l = Lib(app, dir);
    l.put("/api/settings", json!({"lingua":"it"}));
    l.book(json!({"titolo":"Se questo è un uomo","isbn13":"9788806219352","rating":4}));
    (l, calls)
}

#[test]
fn fills_only_selected_gaps_including_the_cover_if_the_first_url_is_bad() {
    let (l, calls) = library(None);
    let mut opts = options(&l);
    opts["copertina"] = json!(false);
    let r = l.post(FILL, opts);
    assert_eq!(r["descrizione"], true, "{r}");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(l.get(LIST)["items"][0]["descrizione"], false);
    l.put("/api/books/1", json!({"descrizione":"Parole mie"}));
    let r = l.post(FILL, options(&l));
    assert_eq!(r["copertina"], true, "{r}");
    assert_eq!(r["descrizione"], false);
    let b = l.get("/api/books/1");
    assert_eq!(b["rating"], 4);
    assert_eq!(b["descrizione"], "Parole mie");
    assert_eq!(b["autori"], json!([]));
    let path = l.1.join("copertine").join(b["copertina"].as_str().unwrap());
    assert_eq!(image::image_dimensions(path).unwrap(), (80, 120));
    assert_eq!(l.get(LIST)["items"], json!([]));
    let n = calls.load(Ordering::SeqCst);
    assert!(n >= 2);
    assert_eq!(l.post(FILL, options(&l))["copertina"], false);
    assert_eq!(calls.load(Ordering::SeqCst), n);
}

#[test]
fn while_the_network_is_busy_an_edit_and_a_personal_cover_survive() {
    let barrier = Arc::new(Barrier::new(2));
    let (l, _) = library(Some(barrier.clone()));
    let opts = options(&l);
    std::thread::scope(|s| {
        let run = s.spawn(|| l.post(FILL, opts));
        barrier.wait();
        l.put(
            "/api/books/1",
            json!({"descrizione":"Aggiunta durante la ricerca"}),
        );
        l.send("/api/books/1/cover", PNG);
        let before = l.get("/api/books/1");
        barrier.wait();
        let r = run.join().unwrap();
        assert_eq!(r["copertina"], false);
        assert_eq!(r["descrizione"], false);
        assert_eq!(l.get("/api/books/1")["copertina"], before["copertina"]);
        assert_eq!(
            l.get("/api/books/1")["descrizione"],
            "Aggiunta durante la ricerca"
        );
    });
}

#[test]
fn scope_is_books_only_and_the_automatic_preference_follows_the_reader() {
    let l = lib();
    l.book(json!({"titolo":"La casa rossa","autori":[{"nome":"Ada Neri"}]}));
    l.book(json!({"titolo":"Film","tipo_media":"dvd"}));
    l.book(json!({"titolo":"Desiderato","is_desiderata":1}));
    l.book(json!({"titolo":"Cestino"}));
    l.del("/api/books/4");
    let q = l.get(LIST);
    assert_eq!(q["items"].as_array().unwrap().len(), 2);
    assert_eq!(q["items"][1]["desiderio"], true);
    let mut opts = options(&l);
    assert_eq!(l.no("POST", "/api/books/3/fill-media", opts.clone()).0, 422);
    assert_eq!(l.no("POST", "/api/books/2/fill-media", opts.clone()).0, 422);
    opts["automatico"] = json!(true);
    assert_eq!(l.no("POST", FILL, opts.clone()).0, 409);
    l.put("/api/settings", json!({"completa_automatico":"1"}));
    assert_eq!(l.post(FILL, opts.clone())["descrizione"], true);
    assert_eq!(
        l.get("/api/books/1")["descrizione"],
        "Una ragazza torna nella casa dove è cresciuta."
    );
    let other = l.post("/api/readers", json!({"nome":"Anna"}));
    l.put("/api/readers/now", json!({"id":other["id"]}));
    assert_ne!(l.get("/api/settings")["completa_automatico"], "1");
    assert_eq!(l.no("POST", FILL, opts).0, 409);
}

#[test]
fn disabled_providers_cannot_supply_a_cover() {
    let (l, calls) = library(None);
    l.put("/api/settings", json!({"servizi_spenti":"openlibrary"}));
    let r = l.post(FILL, options(&l));
    assert_eq!(r["copertina"], false);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(l.get("/api/books/1")["copertina"].is_null());
}

#[test]
fn without_a_code_an_edition_must_match_the_author_title_language_and_publisher() {
    let (l, calls) = library(None);
    let id=l.book(json!({"titolo":"Il barone rampante","autori":[{"nome":"Italo Calvino"}],"editori":["Einaudi"],"lingua":"Italiano","descrizione":"Di casa"}));
    let r = l.post(&format!("/api/books/{id}/fill-media"), options(&l));
    assert_eq!(r["copertina"], true, "{r}");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let wrong=l.book(json!({"titolo":"Il barone rampante","autori":[{"nome":"Italo Calvino"}],"editori":["Einaudi"],"lingua":"English","descrizione":"Di casa"}));
    let r = l.post(&format!("/api/books/{wrong}/fill-media"), options(&l));
    assert_eq!(r["copertina"], false);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn the_print_year_distinguishes_two_editions_when_the_search_has_no_picture() {
    let (l, calls) = library(None);
    let id=l.book(json!({"titolo":"Lessico famigliare","autori":[{"nome":"Natalia Ginzburg"}],"editori":["Einaudi"],"anno_pubblicazione":1963,"lingua":"Italiano","descrizione":"Di casa"}));
    let r = l.post(&format!("/api/books/{id}/fill-media"), options(&l));
    assert_eq!(r["copertina"], true, "{r}");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
