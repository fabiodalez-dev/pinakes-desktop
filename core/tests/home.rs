//! What a home library has more than Pinakes on the web: records, films, spreadsheets, shelves in
//! order, labels.
mod common;
use common::*;
use pinakes_core::scrape::{self, Fetch, Key, Keys, Page};
use pinakes_core::{items, App};
use serde_json::{json, Value};
use std::sync::Mutex;

/// Answers by piece of address, and remembers what was asked with which key.
struct Fake(Vec<(&'static str, u16, Value)>, Mutex<Vec<(String, String)>>);
impl Fetch for Fake {
    fn get(&self, url: &str, k: Key) -> Result<Page, String> {
        self.1.lock().unwrap().push((url.into(), k.map(|k| k.1.to_string()).unwrap_or_default()));
        match self.0.iter().find(|(p, _, _)| url.contains(p)) {
            Some((_, 0, _)) => Err("down".into()),
            Some((_, s, b)) => Ok(Page { status: *s, bytes: b.to_string().into_bytes() }),
            None => Ok(Page { status: 404, bytes: vec![] }),
        }
    }
}
fn fake(a: Vec<(&'static str, u16, Value)>) -> Fake {
    Fake(a, Mutex::default())
}
fn token() -> Keys {
    Keys { discogs: Some("segreto".into()), lingua: "it".into(), ..Default::default() }
}
fn release() -> Value {
    json!({ "id": 7, "title": "The Dark Side Of The Moon", "year": 1973, "country": "UK", "uri": "https://www.discogs.com/release/7",
        "artists": [{ "name": "Pink Floyd (2)" }], "labels": [{ "name": "Harvest", "catno": "SHVL 804" }], "series": [],
        "formats": [{ "name": "Vinyl", "qty": "2", "descriptions": ["LP", "Album"] }], "genres": ["Rock"], "styles": ["Prog Rock", "Rock"],
        "identifiers": [{ "type": "Matrix", "value": "x" }, { "type": "Barcode", "value": "5 099902 987613" }],
        "images": [{ "type": "secondary", "uri": "https://i.discogs.com/b.jpg" }, { "type": "primary", "uri": "https://i.discogs.com/a.jpg" }],
        "extraartists": [{ "name": "Alan Parsons (2)", "role": "Engineer" }],
        "tracklist": [{ "type_": "heading", "title": "Lato uno" }, { "type_": "track", "position": "A1", "title": "Speak To Me", "duration": "1:30" }, { "type_": "track", "position": "A2", "title": "Breathe <b>", "duration": "2:43" }], "lowest_price": 20.0 })
}

// discogs-plugin, discogs-advanced, discogs-catno, musicbrainz-*, multisource-scraping
#[test]
fn a_record_from_discogs() {
    let w = fake(vec![("database/search", 200, json!({ "results": [{ "id": 7 }] })), ("/releases/7", 200, release())]);
    let v = items::by_code(&w, "5099902987613", &token()).unwrap();
    let b = &v["libro"];
    assert_eq!(b["titolo"], "The Dark Side Of The Moon");
    assert_eq!(b["autori"], json!([{ "nome": "Pink Floyd", "ruolo": "principale" }]));
    assert!(b["editori"][0] == "Harvest" && b["numero_catalogo"] == "SHVL 804" && b["paese"] == "UK" && b["anno_pubblicazione"] == 1973, "{b}");
    assert!(b["tipo_media"] == "disco" && b["formato"] == "2 × Vinyl, LP, Album" && b["parole_chiave"] == "Rock, Prog Rock", "{b}");
    assert_eq!(b["tracce"], "Lato uno\nA1. Speak To Me (1:30)\nA2. Breathe <b> (2:43)");
    assert!(b["durata_minuti"] == 4 && b["interpreti"] == "Alan Parsons (Engineer)" && b["ean"] == "5099902987613", "{b}");
    assert!(b["copertina_url"] == "https://i.discogs.com/a.jpg" && b["prezzo"].is_null(), "{b}");
    let asked = w.1.lock().unwrap();
    assert!(asked[0].0.contains("barcode=5099902987613") && asked.iter().all(|a| a.1 == "Discogs token=segreto" && !a.0.contains("segreto")), "{asked:?}");
}

#[test]
fn a_wrong_token_or_none_still_finds_the_record() {
    let mb = || vec![("api.discogs.com", 401, json!({})), ("release?query", 200, json!({ "releases": [{ "id": "072c3aaf-ec1a-45cb-9c01-6bd791dbc2c6" }] })), ("release/072c", 200, json!({ "id": "072c3aaf-ec1a-45cb-9c01-6bd791dbc2c6", "title": "Animals", "media": [{ "position": 1, "format": "CD", "tracks": [] }] })), ("deezer", 200, json!({ "data": [{ "title": "animals", "cover_xl": "https://e.dzcdn.net/x.jpg", "artist": { "name": "?" } }] }))];
    let w = fake(mb());
    let v = items::by_code(&w, "SHVL 815", &Keys::default()).unwrap();
    assert!(v["libro"]["titolo"] == "Animals" && v["libro"]["copertina_url"] == "https://e.dzcdn.net/x.jpg" && v["fonti"] == json!(["MusicBrainz", "Deezer"]), "{v}");
    assert!(w.1.lock().unwrap().iter().all(|a| !a.0.contains("discogs")), "without a token Discogs is not asked");
    assert_eq!(items::by_code(&fake(mb()), "SHVL 815", &token()).unwrap()["libro"]["titolo"], "Animals");
    // nobody knows it, and the token is why
    let e = items::by_code(&fake(vec![("api.discogs.com", 401, json!({})), ("musicbrainz", 200, json!({ "releases": [] }))]), "5099902987613", &token()).unwrap_err();
    assert!(e.status == 502 && e.msg.contains("token"), "{}", e.msg);
    assert_eq!(items::by_code(&fake(vec![("musicbrainz", 200, json!({ "releases": [] }))]), "5099902987613", &Keys::default()).unwrap_err().status, 404);
    assert_eq!(items::by_ref(&fake(vec![]), "wikidata:Q1|Q2", &Keys::default()).unwrap_err().status, 404, "only a plain reference reaches an address");
}

#[test]
fn records_and_films_as_the_services_answer_today() {
    let l = lib();
    let v = l.get("/api/lookup?isbn=074646493526");
    let b = &v["libro"];
    assert!(b["titolo"] == "Kind of Blue" && b["autori"][0]["nome"] == "Miles Davis" && b["editori"][0] == "Columbia" && b["durata_minuti"] == 55 && b["ean"] == "0074646493526", "{b}");
    assert_eq!(b["tracce"].as_str().unwrap().lines().next(), Some("1. So What (9:25)"));
    assert!(b["copertina_url"].as_str().unwrap().starts_with("https://coverartarchive.org/"));
    let mut save = b.clone();
    save.as_object_mut().unwrap().remove("copertina_url");
    let id = l.book(save);
    assert_eq!(l.get("/api/lookup?isbn=074646493526")["posseduto"]["id"], id, "the same barcode says I have it");
    assert_eq!(l.get(&format!("/api/books/{id}"))["tracce"].as_str().unwrap().lines().count(), 6);
    assert_eq!(l.titles("/api/books?q=flamenco"), ["Kind of Blue"], "a track finds its record");
    assert_eq!(l.titles("/api/books?media=disco"), ["Kind of Blue"]);

    let s = l.get("/api/lookup/search?tipo=dvd&q=la%20dolce%20vita");
    assert!(s["items"][0]["autore"] == "Federico Fellini" && s["items"][0]["anno"] == 1960, "{s}");
    let f = l.get(&format!("/api/lookup?rif={}", s["items"][0]["rif"].as_str().unwrap()))["libro"].clone();
    assert!(f["tipo_media"] == "dvd" && f["durata_minuti"] == 174 && f["interpreti"].as_str().unwrap().starts_with("Marcello Mastroianni") && f["paese"] == "Francia, Italia", "{f}");
    let d = l.get("/api/lookup/search?tipo=disco&q=pink%20floyd%20animals");
    assert!(d["items"].as_array().unwrap().iter().any(|x| x["titolo"] == "Animals" && x["autore"] == "Pink Floyd"), "{d}");
}

#[test]
fn the_libraries_asked_last() {
    let l = lib();
    let v = l.get("/api/lookup?isbn=9788205389823");
    assert_eq!(v["fonti"], json!(["BIBSYS"]), "{v}");
}

#[test]
fn the_edition_is_chosen_with_care() {
    let i = |t: &str, a: &str, e: &str, y: i64| json!({ "titolo": t, "autore": a, "editore": e, "anno": y, "isbn": "x" });
    let l = [i("Il nome della rosa: guida", "Altri", "X", 1990), i("Il nome della rosa", "Eco, Umberto", "Bompiani", 1980), i("Il nome della rosa", "Umberto Eco", "Mondadori", 2002)];
    let p = |e: Option<&str>, y| scrape::pick(&l, "Il Nome della Rosa", Some("Umberto Eco"), e, y).map(|(x, s)| (x["anno"].as_i64().unwrap(), s));
    assert_eq!(p(None, None), Some((1980, false)), "the first, to be checked");
    assert_eq!(p(Some("A. Mondadori"), None), Some((2002, true)));
    assert_eq!(p(None, Some(1980)), Some((1980, true)));
    assert!(scrape::pick(&l, "Il nome della rosa", Some("Marco Rossi"), None, None).is_none());
    assert!(scrape::pick(&l, "Il nome", None, None, None).is_none());
}

fn sheet(n: &str) -> Vec<u8> {
    std::fs::read(fixtures().join(n)).unwrap()
}

#[test]
fn a_spreadsheet_kept_by_hand() {
    for f in ["casa.xlsx", "casa.xls", "casa.ods"] {
        let l = lib();
        let (s, dry) = l.send("/api/import", &sheet(f));
        assert_eq!((s, l.get("/api/books")["total"].as_i64()), (200, Some(0)), "{f}: a preview keeps nothing: {dry}");
        let (s, v) = l.send("/api/import?esegui=1", &sheet(f));
        assert_eq!(s, 200, "{f}: {v}");
        assert!(v["nuovi"] == 7 && v["senza_titolo"] == 1 && v["isbn_errati"].as_array().unwrap().len() == 1 && v["errori"].as_array().unwrap().is_empty(), "{f}: {v}");
        let one = |q: &str| { let i = l.get(&format!("/api/books?q={q}"))["items"][0]["id"].clone(); l.get(&format!("/api/books/{i}")) };
        let p = one("pascal");
        assert!(p["isbn13"] == "9788807900389" && p["stato_lettura"] == "letto" && p["rating"] == 5 && p["date_read"] == "2020-03-01" && p["private_comment"] == "Regalo di Anna" && p["prezzo"] == 9.5, "{f}: {p}");
        assert_eq!(p["posizione"], one("9788806219352")["posizione"], "{f}");
        assert_eq!(one("prejudice")["isbn10"], "0141439513", "{f}: the zero the sheet lost");
        assert!(one("blue")["tipo_media"] == "disco" && one("vita")["tipo_media"] == "dvd", "{f}");
        // the four places of the sheet; their rooms and bookcases hold nothing by themselves
        let shelves = l.get("/api/shelves")["items"].as_array().unwrap().clone();
        assert_eq!(shelves.iter().filter(|s| !shelves.iter().any(|x| x["parent_id"] == s["id"])).count(), 4, "{f}");
        // twice the same file, and nothing twice
        let (_, v) = l.send("/api/import?esegui=1", &sheet(f));
        assert_eq!(l.get("/api/books?q=pascal")["total"], 1, "{f}: {v}");
    }
}

#[test]
fn then_the_catalogues_complete_it() {
    let l = lib();
    l.send("/api/import?esegui=1", &sheet("casa.xlsx"));
    let todo = l.get("/api/books/incomplete")["ids"].clone();
    assert_eq!(todo.as_array().unwrap().len(), 7);
    for i in todo.as_array().unwrap() {
        l.call("POST", &format!("/api/books/{i}/enrich?titolo=1"), Value::Null);
    }
    let one = |q: &str| { let i = l.get(&format!("/api/books?q={q}"))["items"][0]["id"].clone(); l.get(&format!("/api/books/{i}")) };
    let b = one("9788806219352");
    assert!(b["titolo"].as_str().unwrap().contains("uomo") && b["autori"][0]["nome"] == "Primo Levi" && b["posizione"].as_str().unwrap().contains("Libreria grande"), "the code became a title: {b}");
    let r = one("blue");
    assert!(r["tracce"].as_str().unwrap().contains("So What") && r["numero_catalogo"] == "CK 64935" && r["posizione"].as_str().unwrap().contains("Dischi"), "{r}");
    let p = one("pascal");
    assert!(p["private_comment"] == "Regalo di Anna" && p["prezzo"] == 9.5 && p["luogo_pubblicazione"] == "Milano", "what I wrote stays: {p}");
}

#[test]
fn a_list_of_codes_and_a_file_that_is_no_list() {
    let l = lib();
    assert_eq!(l.send("/api/import?esegui=1", &sheet("codici.xlsx")).1["nuovi"], 2);
    let l = lib();
    assert_eq!(l.send("/api/import?esegui=1", b"9788807900389\n978-88-06-21935-2\n").1["nuovi"], 2, "one code a line, from a scanner");
    assert_eq!(l.send("/api/import?esegui=1", b"PK\x03\x04 broken").0, 422);
    assert_eq!(l.send("/api/import?esegui=1", b"una cosa\nqualunque\n").0, 422);
    let (_, v) = l.send("/api/import", &l.file("/api/export?formato=modello"));
    assert!(v["nuovi"] == 1 && v["errori"].as_array().unwrap().is_empty(), "the example given can be imported: {v}");
}

#[test]
fn everything_out_and_back() {
    let l = lib();
    let s = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "Dischi", "mensola": "1" }))["id"].clone();
    l.book(json!({ "titolo": "Animals", "tipo_media": "disco", "formato": "LP", "numero_catalogo": "SHVL 815", "paese": "UK", "tracce": "A1. Pigs (1:25)\nA2. Dogs (17:04)", "durata_minuti": 41, "posizione_id": s, "stato_lettura": "letto", "rating": 4, "date_read": "2020-01-02", "private_comment": "graffiato", "preferito": 1 }));
    let f = l.file("/api/export?formato=completo");
    let m = lib();
    assert_eq!(m.send("/api/import?esegui=1", &f).1["nuovi"], 1);
    let (a, b) = (l.get("/api/books/1"), m.get("/api/books/1"));
    for k in ["titolo", "tipo_media", "formato", "numero_catalogo", "paese", "tracce", "durata_minuti", "posizione", "stato_lettura", "rating", "date_read", "private_comment", "preferito"] {
        assert_eq!(a[k], b[k], "{k}");
    }
}

// collocazione, shelf-*
#[test]
fn books_stand_in_order_on_their_shelf() {
    let l = lib();
    let shelf = |s: &str| l.post("/api/shelves", json!({ "scaffale": s }))["id"].as_i64().unwrap();
    let (a, b) = (shelf("Zeta"), shelf("Alfa"));
    let new = |t: &str, w: &str| l.book(json!({ "titolo": t, "posizione_id": a, "autori": [{ "nome": w, "ruolo": "principale" }] }));
    let (x, y, z) = (new("C", "Bruno Uno"), new("A", "Carlo Due"), new("B", "Anna Tre"));
    let n = |i: i64| l.get(&format!("/api/books/{i}"))["posizione_progressiva"].as_i64();
    assert_eq!([n(x), n(y), n(z)], [Some(1), Some(2), Some(3)]);
    l.put(&format!("/api/shelves/{a}/order"), json!({ "ids": [z, x] }));
    assert_eq!([n(z), n(x), n(y)], [Some(1), Some(2), Some(3)]);
    l.put(&format!("/api/shelves/{a}/order"), json!({ "per": "titolo" }));
    assert_eq!([n(y), n(z), n(x)], [Some(1), Some(2), Some(3)]);
    l.put(&format!("/api/books/{y}"), json!({ "posizione_id": b }));
    assert_eq!(n(y), Some(1), "first on the other shelf");
    l.put(&format!("/api/books/{y}"), json!({ "posizione_id": "" }));
    assert_eq!(n(y), None);
    l.put(&format!("/api/books/{x}"), json!({ "titolo": "C2" }));
    assert_eq!(n(x), Some(3), "an edit does not move it");
    let names = || l.get("/api/shelves")["items"].as_array().unwrap().iter().map(|s| s["scaffale"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(names(), ["Alfa", "Zeta"]);
    l.put("/api/shelves/order", json!({ "ids": [a, b] }));
    assert_eq!(names(), ["Zeta", "Alfa"]);
    assert_eq!(l.no("PUT", "/api/shelves/999/order", json!({ "per": "titolo" })).0, 404);
}

#[test]
fn a_shelf_for_a_genre() {
    let l = lib();
    let g = |n: &str, p: Value| l.post("/api/genres", json!({ "nome": n, "parent_id": p }))["id"].as_i64().unwrap();
    let top = g("Musica di prova", Value::Null);
    let sub = g("Jazz di prova", json!(top));
    let other = g("Altro di prova", Value::Null);
    let s = l.post("/api/shelves", json!({ "scaffale": "Dischi", "genere_id": top }))["id"].as_i64().unwrap();
    let plain = l.post("/api/shelves", json!({ "scaffale": "Billy" }))["id"].as_i64().unwrap();
    let ask = |g: i64| l.get(&format!("/api/shelves/suggest?genere={g}"))["posizione"]["id"].as_i64();
    assert_eq!((ask(sub), ask(other)), (Some(s), None));
    l.book(json!({ "titolo": "Uno", "genere_id": other, "posizione_id": plain }));
    assert_eq!(ask(other), Some(plain), "where the others like it already are");
    l.put(&format!("/api/shelves/{plain}"), json!({ "scaffale": "Billy 2" }));
    assert!(l.get(&format!("/api/shelves/{s}"))["genere_id"] == top);
}

// etichette, label-*
#[test]
fn labels_in_millimetres() {
    let l = lib();
    let s = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "Billy", "mensola": "2" }))["id"].clone();
    l.book(json!({ "titolo": "Il fu Mattia Pascal", "isbn13": "9788807900389", "copie_totali": 3, "posizione_id": s, "classificazione_dewey": "853.912", "autori": [{ "nome": "Luigi Pirandello", "ruolo": "principale" }] }));
    l.book(json!({ "titolo": "Ælfred ’s très long Über-titel ".repeat(6) }));
    l.book(json!({ "titolo": "Desiderio", "is_desiderata": 1 }));
    let pages = |p: &str| { let b = l.file(p); assert!(b.starts_with(b"%PDF-")); String::from_utf8_lossy(&b).matches("/MediaBox").count() };
    assert_eq!(pages("/api/labels"), 2, "one each, none for what I do not have");
    assert_eq!(pages("/api/labels?copie=1&misura=50x25"), 4);
    assert_eq!(pages("/api/labels?ids=1&misura=altra&larghezza=30,5&altezza=20"), 1);
    assert_eq!(pages("/api/labels?misura=a4-3x7&copie=1"), 1);
    assert_eq!(pages("/api/labels?misura=a4-3x7&copie=1&salta=19"), 2, "the sheet was already begun");
    assert_eq!(pages("/api/labels?cosa=scaffali&misura=70x36"), 1);
    assert_eq!(l.no("GET", "/api/labels?misura=altra&larghezza=5&altezza=20", Value::Null).0, 422);
    assert_eq!(l.no("GET", "/api/labels?misura=boh", Value::Null).0, 422);
    assert_eq!(l.no("GET", "/api/labels?ids=99", Value::Null).0, 422);
}

#[test]
fn the_label_of_a_book_without_isbn_is_found_by_the_scanner() {
    let l = lib();
    let i = l.book(json!({ "titolo": "Quaderno di ricette" }));
    l.book(json!({ "titolo": "Un altro" }));
    let (code, bars) = pinakes_core::labels::bars(&l.get(&format!("/api/books/{i}")));
    assert!(code == format!("LIB-{i:06}") && !bars.is_empty());
    assert_eq!(l.titles(&format!("/api/books?q={code}")), ["Quaderno di ricette"]);
    assert_eq!(l.titles(&format!("/api/books?q={}", code.to_lowercase())), ["Quaderno di ricette"]);
    // every ean has 95 modules
    assert_eq!(pinakes_core::labels::bars(&json!({ "id": 1, "isbn10": "8807900386" })).1.len(), 95);
    assert_eq!(pinakes_core::labels::bars(&json!({ "id": 1, "isbn10": "8807900386" })).0, "9788807900389");
}

#[test]
fn keys_stay_in_this_computer() {
    let l = lib();
    l.put("/api/settings", json!({ "discogs_token": "segreto", "nome": "Casa Rossi" }));
    assert_eq!(l.get("/api/settings")["nome"], "Casa Rossi");
    let _ = App::open(&l.1).unwrap();
}
/// Wikidata says "too busy" inside an answer that looks good: that is not a film nobody knows.
struct Busy(Mutex<u32>, u32);
impl Fetch for Busy {
    fn get(&self, url: &str, _: Key) -> Result<Page, String> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        let v = if *n <= self.1 { json!({ "error": { "code": "cirrussearch-too-busy-error", "info": "Search is currently too busy." } }) }
            else if url.contains("list=search") { json!({ "query": { "search": [{ "title": "Q596623" }] } }) }
            else { json!({ "entities": { "Q596623": { "labels": { "it": { "value": "Il Gattopardo" } }, "claims": {} } } }) };
        Ok(Page { status: 200, bytes: v.to_string().into_bytes() })
    }
}
#[test]
fn a_busy_wikidata_is_asked_again() {
    let v = items::search(&Busy(Mutex::new(0), 1), "dvd", "Il gattopardo", &Keys::default()).unwrap();
    assert_eq!(v["items"][0]["titolo"], "Il Gattopardo", "{v}");
    let e = items::search(&Busy(Mutex::new(0), 99), "dvd", "Il gattopardo", &Keys::default()).unwrap_err();
    assert_eq!(e.status, 502);
}
#[test]
fn a_token_is_tried() {
    let is = |a: Vec<(&'static str, u16, Value)>| items::token_state(&fake(a), "segreto");
    assert_eq!(is(vec![("api.discogs.com", 200, json!({ "results": [] }))]), "ok");
    assert_eq!(is(vec![("api.discogs.com", 401, json!({}))]), "rifiutato");
    for s in [0, 429, 500] { assert_eq!(is(vec![("api.discogs.com", s, json!({}))]), "muto"); }
    let w = fake(vec![("api.discogs.com", 200, json!({}))]);
    items::token_state(&w, "segreto");
    let asked = w.1.lock().unwrap();
    assert!(asked.iter().all(|a| a.1 == "Discogs token=segreto" && !a.0.contains("segreto")), "never in the address: {asked:?}");
}
#[test]
fn deezer_answers_when_musicbrainz_is_busy() {
    let album: Value = serde_json::from_slice(&std::fs::read(fixtures().join("api.deezer.com_album_upc_5099749534728")).unwrap()).unwrap();
    let w = fake(vec![("musicbrainz", 503, json!({})), ("album/upc:5099749534728", 200, album.clone()), ("search/album", 200, json!({ "data": [{ "id": 6856704, "title": "London Calling", "artist": { "name": "The Clash" } }] })), ("album/6856704", 200, album)]);
    let v = items::by_code(&w, "5099749534728", &Keys::default()).unwrap();
    let b = &v["libro"];
    assert!(b["titolo"] == "London Calling (Remastered)" && b["autori"][0]["nome"] == "The Clash" && b["editori"][0] == "Sony Music UK" && b["ean"] == "5099749534728" && b["durata_minuti"] == 65, "{b}");
    assert!(b["tracce"].as_str().unwrap().starts_with("1. London Calling (Remastered) (3:19)\n") && b["anno_pubblicazione"].is_null() && v["fonti"] == json!(["Deezer"]), "{v}");
    let r = items::search(&w, "disco", "clash london calling", &Keys::default()).unwrap();
    assert_eq!(r["items"][0]["rif"], "deezer:6856704");
    assert_eq!(items::by_ref(&w, "deezer:6856704", &Keys::default()).unwrap()["libro"]["titolo"], "London Calling (Remastered)");
    // a code nobody knows is still the busy catalogue's fault, not the code's
    assert_eq!(items::by_code(&fake(vec![("musicbrainz", 503, json!({})), ("deezer", 200, json!({ "error": { "code": 800 } }))]), "5099749534728", &Keys::default()).unwrap_err().status, 502);
}
#[test]
fn a_record_without_cover_takes_that_of_the_same_album() {
    let mb = |ean: &str| (json!({ "releases": [{ "id": "072c3aaf-ec1a-45cb-9c01-6bd791dbc2c6" }] }), json!({ "id": "072c3aaf-ec1a-45cb-9c01-6bd791dbc2c6", "title": "London Calling", "barcode": ean, "artist-credit": [{ "name": "The Clash" }], "media": [] }));
    let (q, r) = mb("5099749534728");
    let w = fake(vec![("release?query", 200, q.clone()), ("release/072c", 200, r), ("album/upc", 200, json!({ "title": "x", "cover_xl": "https://e.dzcdn.net/upc.jpg" }))]);
    assert_eq!(items::by_code(&w, "5099749534728", &Keys::default()).unwrap()["libro"]["copertina_url"], "https://e.dzcdn.net/upc.jpg");
    let (_, r) = mb("");
    let w = fake(vec![("release?query", 200, q), ("release/072c", 200, r), ("search/album", 200, json!({ "data": [{ "title": "Live", "cover_xl": "https://e.dzcdn.net/no.jpg", "artist": { "name": "The Clash" } }, { "title": "London Calling (Remastered)", "cover_xl": "https://e.dzcdn.net/si.jpg", "artist": { "name": "The Clash" } }] }))]);
    assert_eq!(items::by_ref(&w, "musicbrainz:072c3aaf-ec1a-45cb-9c01-6bd791dbc2c6", &Keys::default()).unwrap()["libro"]["copertina_url"], "https://e.dzcdn.net/si.jpg");
}

#[test]
fn the_overview_counts_by_kind_and_every_choice_leads_somewhere() {
    let l = lib();
    let g = |n: &str, p: Value| l.post("/api/genres", json!({ "nome": n, "parent_id": p }))["id"].clone();
    let (root, other) = (g("Radice panoramica", Value::Null), g("Altra radice", Value::Null));
    let leaf = g("Foglia panoramica", root.clone());
    let shelf = l.post("/api/shelves", json!({ "stanza": "Studio", "scaffale": "Z", "mensola": "1" }))["id"].clone();
    let a = l.book(json!({ "titolo": "Uno", "genere_id": leaf, "lingua": "Italiano, Inglese", "anno_pubblicazione": 1984, "stato_lettura": "letto", "posizione_id": shelf }));
    l.book(json!({ "titolo": "Due", "genere_id": other, "lingua": "Italiano", "anno_pubblicazione": 1989, "preferito": 1 }));
    l.book(json!({ "titolo": "Tre", "tipo_media": "disco", "anno_pubblicazione": 1959, "stato_lettura": "letto" }));
    l.book(json!({ "titolo": "Quattro", "is_desiderata": 1, "genere_id": leaf }));
    l.post("/api/loans", json!({ "libro_id": a, "persona": "Anna" }));
    let n = |v: &Value, k: &str, x: Value| v[k].as_array().unwrap().iter().find(|i| i["id"] == x).map(|i| i["n"].as_i64().unwrap());
    let v = l.get("/api/overview");
    assert!(v["totali"]["libri"] == 3 && v["totali"]["letti"] == 2 && v["totali"]["da_leggere"] == 1 && v["totali"]["prestati"] == 1 && v["totali"]["preferiti"] == 1 && v["totali"]["desiderata"] == 1, "{v}");
    assert_eq!((n(&v, "tipi", json!("libro")), n(&v, "tipi", json!("disco")), n(&v, "tipi", json!("dvd"))), (Some(2), Some(1), None));
    // the leaf counts for its root, a wish for nobody
    assert_eq!((n(&v, "generi", root.clone()), n(&v, "generi", leaf), n(&v, "posizioni", shelf)), (Some(1), None, Some(1)));
    assert_eq!((n(&v, "lingue", json!("Italiano")), n(&v, "lingue", json!("English")), n(&v, "epoche", json!(1980)), n(&v, "epoche", json!(1950))), (Some(2), Some(1), Some(2), Some(1)));
    // a choice narrows the others and not itself
    assert_eq!(l.get("/api/overview?q=zzzz")["tipi_presenti"].as_array().unwrap().len(), 2, "the kinds there are, whatever the filters");
    let v = l.get("/api/overview?media=libro&stato=letto");
    assert!(v["totali"]["libri"] == 1 && v["totali"]["desiderata"] == 1, "{v}");
    assert_eq!((n(&v, "tipi", json!("disco")), n(&v, "stati", json!("da_leggere")), n(&v, "generi", other), n(&v, "epoche", json!(1980))), (Some(1), Some(1), None, Some(1)));
    let v = l.get("/api/overview?anno_da=1950&anno_a=1959");
    assert_eq!((v["totali"]["libri"].clone(), n(&v, "epoche", json!(1980))), (json!(1), Some(2)));
    // what is counted is what the list finds
    for (k, p) in [("tipi", "media"), ("stati", "stato"), ("generi", "genere"), ("posizioni", "posizione"), ("lingue", "lingua")] {
        for x in l.get("/api/overview")[k].as_array().unwrap() {
            let id = x["id"].as_str().map(String::from).unwrap_or_else(|| x["id"].to_string());
            assert_eq!(l.get(&format!("/api/books?desiderata=0&{p}={id}"))["total"], x["n"], "{p}={id}");
        }
    }
    assert_eq!(l.get("/api/overview?stato=abbandonato")["totali"]["libri"], 0);
}

#[test]
fn the_figures_of_the_first_page_are_what_their_links_find() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Uno", "stato_lettura": "letto", "copie_totali": 2 }));
    l.book(json!({ "titolo": "Due", "stato_lettura": "letto", "tipo_media": "disco" }));
    l.book(json!({ "titolo": "Tre" }));
    for who in ["Anna", "Bruno"] { l.post("/api/loans", json!({ "libro_id": a, "persona": who })); }
    // read and to read stand in the place of the state chosen: each is counted under the other choices, as its link finds it
    for chosen in ["", "&stato=da_leggere", "&stato=letto&media=libro", "&stato=in_lettura&prestati=1"] {
        let t = l.get(&format!("/api/overview?{}", chosen.trim_start_matches('&')))["totali"].clone();
        let rest: String = chosen.split('&').filter(|p| !p.is_empty() && !p.starts_with("stato=")).map(|p| format!("&{p}")).collect();
        for (k, s) in [("letti", "letto"), ("da_leggere", "da_leggere")] { assert_eq!(t[k], l.get(&format!("/api/books?desiderata=0{rest}&stato={s}"))["total"], "{chosen} {k}"); }
        assert_eq!(t["prestati"], l.get(&format!("/api/books?desiderata=0{chosen}&prestati=1"))["total"], "{chosen}");
    }
    // out with two people it is one title and two loans: the page of the loans has the number of the loans
    assert_eq!((l.get("/api/overview")["totali"]["prestati"].clone(), l.get("/api/stats")["prestati"].clone(), l.get("/api/loans?stato=aperti")["items"].as_array().unwrap().len()), (json!(1), json!(2), 2));
}

#[test]
fn a_long_filter_gives_its_choices_with_their_figures() {
    let l = lib();
    let g = |n: &str, p: Value| l.post("/api/genres", json!({ "nome": n, "parent_id": p }))["id"].clone();
    let root = g("Radice", Value::Null);
    let leaf = g("Foglia", root.clone());
    let by = |n: &str| json!([{ "nome": n, "ruolo": "principale" }]);
    l.book(json!({ "titolo": "Uno", "genere_id": leaf, "autori": by("Élise Ährlich"), "editori": ["Sellerio"], "collana": "La memoria" }));
    l.book(json!({ "titolo": "Due", "genere_id": root, "autori": by("Élise Ährlich"), "editori": ["Adelphi"], "stato_lettura": "letto" }));
    l.book(json!({ "titolo": "Tre", "autori": by("Zeno Rossi"), "editori": ["Adelphi"], "stato_lettura": "letto" }));
    l.book(json!({ "titolo": "Un desiderio", "is_desiderata": 1, "autori": by("Zeno Rossi") }));
    let of = |k: &str, q: &str| -> Vec<(String, i64)> { l.get(&format!("/api/overview/{k}?{q}"))["items"].as_array().unwrap().iter().map(|x| (x["nome"].as_str().unwrap().into(), x["n"].as_i64().unwrap())).collect() };
    let v = |x: &[(&str, i64)]| x.iter().map(|(a, b)| (a.to_string(), *b)).collect::<Vec<_>>();
    assert_eq!(of("autore", ""), v(&[("Élise Ährlich", 2), ("Zeno Rossi", 1)]), "a wish counts for nobody");
    assert_eq!(of("autore", "nome=elise"), v(&[("Élise Ährlich", 2)]), "whatever the accents");
    assert_eq!(of("editore", "stato=letto"), v(&[("Adelphi", 2)]));
    assert_eq!(of("collana", ""), v(&[("La memoria", 1)]));
    assert_eq!(of("genere", ""), v(&[("Radice", 2), ("Foglia", 1)]), "a genre counts what is under it");
    assert_eq!(l.get("/api/overview/genere?nome=foglia")["items"][0]["sopra"], "Radice › ");
    // what is counted is what the list finds, and a choice does not narrow its own list
    for k in ["autore", "editore", "collana", "genere"] {
        let one = l.get(&format!("/api/overview/{k}"))["items"].clone();
        for x in one.as_array().unwrap() {
            assert_eq!(l.get(&format!("/api/books?desiderata=0&{k}={}", x["id"]))["total"], x["n"]);
            assert_eq!(l.get(&format!("/api/overview/{k}?{k}={}", x["id"]))["items"], one);
        }
    }
    assert_eq!(l.no("GET", "/api/overview/altro", Value::Null).0, 404);
    for i in 0..70 { l.book(json!({ "titolo": format!("Libro {i}"), "autori": by(&format!("Autore numero{i}")) })); }
    let many = l.get("/api/overview/autore");
    assert_eq!((many["items"].as_array().unwrap().len(), many["total"].clone()), (60, json!(72)));
}

#[test]
fn the_original_comes_before_its_covers() {
    let r = |id: u8, t: &str, a: &str| json!({ "id": format!("{id:08}-0000-0000-0000-000000000000"), "title": t, "artist-credit": [{ "name": a }] });
    let order = |q: &str, rel: Vec<Value>| -> Vec<String> {
        let f = fake(vec![("musicbrainz.org", 200, json!({ "releases": rel }))]);
        items::search(&f, "disco", q, &Keys::default()).unwrap()["items"].as_array().unwrap().iter().map(|x| format!("{} / {}", x["autore"].as_str().unwrap(), x["titolo"].as_str().unwrap())).collect()
    };
    let moon = || vec![r(1, "Dark Side of the Moon", "Dune"), r(2, "The Dark Side of the Moon", "The Tribute Players"), r(3, "The Dark Side of the Moon", "Pink Floyd"), r(4, "Dub Side of the Moon", "Easy Star All-Stars"), r(5, "The Dark Side of the Moon", "Pink Floyd"), r(6, "The Dark Side of the Moon (Karaoke)", "Pink Floyd")];
    let o = order("dark side of the moon", moon());
    assert_eq!(o[..3], ["Pink Floyd / The Dark Side of the Moon", "Pink Floyd / The Dark Side of the Moon", "Dune / Dark Side of the Moon"], "{o:?}");
    assert!(o[4..].iter().all(|x| x.contains("Tribute") || x.contains("Karaoke")), "{o:?}");
    assert_eq!(order("dune dark side of the moon", moon())[0], "Dune / Dark Side of the Moon");
    assert_eq!(order("tribute dark side of the moon", moon())[0], "The Tribute Players / The Dark Side of the Moon");
    // a word of the title that is also somebody's name does not make him the artist asked for
    let o = order("london calling", vec![r(1, "Calling the Sea", "London Symphony Orchestra"), r(2, "London Calling", "The Clash")]);
    assert_eq!(o[0], "The Clash / London Calling");
}
