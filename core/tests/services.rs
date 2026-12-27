//! The other services: numbers on other sites, films from TMDB, votes from OMDb, the account on Discogs.
//! TMDB, OMDb and Discogs answer only to who has a key: their answers here are written from their documentation.
mod common;
use common::*;
use pinakes_core::{items, scrape::{Fetch, Key, Keys, Page, Recorded}, services, App};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

type Asked = Arc<Mutex<Vec<(String, String)>>>;
/// Answers by piece of address, the first that fits; what is not in the list is asked to the recorded catalogues.
struct Net(Vec<(&'static str, u16, Value)>, Asked);
impl Fetch for Net {
    fn get(&self, url: &str, k: Key) -> Result<Page, String> {
        self.1.lock().unwrap().push((url.into(), k.map(|(a, b)| format!("{a}={b}")).unwrap_or_default()));
        match self.0.iter().find(|(p, _, _)| url.contains(p)) {
            Some((_, 0, _)) => Err("down".into()),
            Some((_, status, Value::String(xml))) if xml.starts_with('<') => Ok(Page {status:*status,bytes:xml.as_bytes().to_vec()}),
            Some((_, s, b)) => Ok(Page { status: *s, bytes: b.to_string().into_bytes() }),
            None => Recorded(fixtures()).get(url, None),
        }
    }
}
fn with(a: Vec<(&'static str, u16, Value)>, set: Value) -> (Lib, Asked) {
    let asked = Asked::default();
    let mut l = lib();
    l.0 = App::with(&l.1, Box::new(Net(a, asked.clone()))).unwrap();
    l.put("/api/settings", set);
    (l, asked)
}
fn movie() -> Value {
    json!({ "id": 439, "title": "La dolce vita", "original_language": "it", "overview": "Un giornalista a Roma.", "release_date": "1960-02-05", "runtime": 174, "poster_path": "/p.jpg",
        "genres": [{ "name": "Dramma" }, { "name": "Commedia" }], "production_companies": [{ "name": "Riama Film" }], "belongs_to_collection": null,
        "credits": { "cast": [{ "name": "Marcello Mastroianni" }, { "name": "Anita Ekberg" }], "crew": [{ "name": "Ennio Flaiano", "job": "Writer" }, { "name": "Federico Fellini", "job": "Director" }] },
        "release_dates": { "results": [{ "iso_3166_1": "US", "release_dates": [{ "certification": "NR" }] }, { "iso_3166_1": "IT", "release_dates": [{ "certification": "" }, { "certification": "14+" }] }] },
        "external_ids": { "imdb_id": "tt0053779", "wikidata_id": "Q18407" } })
}
fn found() -> Value { json!({ "results": [{ "media_type": "person", "id": 1, "name": "Dolce Vita" }, { "media_type": "movie", "id": 439, "title": "La dolce vita", "release_date": "1960-02-05" }] }) }
fn votes() -> Value {
    json!({ "Title": "La Dolce Vita", "imdbID": "tt0053779", "imdbVotes": "80,123", "Response": "True", "Ratings": [{ "Source": "Internet Movie Database", "Value": "8.0/10" }, { "Source": "Rotten Tomatoes", "Value": "95%" }, { "Source": "Metacritic", "Value": "93/100" }] })
}
fn dolce() -> Value { json!({ "titolo": "la dolce vita", "tipo_media": "dvd", "anno_pubblicazione": 1960, "autori": [{ "nome": "Federico Fellini" }] }) }
fn from(b: &Value) -> Vec<(String, f64)> { b["valutazioni"].as_array().unwrap().iter().map(|v| (v["fonte"].as_str().unwrap().into(), v["valore"].as_f64().unwrap())).collect() }

// ---- numbers ---------------------------------------------------------------
#[test]
fn a_number_or_the_address_of_its_page() {
    for (site, typed, is) in [
        ("imdb", "tt0053779", Some("tt0053779")), ("imdb", "https://www.imdb.com/it/title/tt0053779/?ref_=x", Some("tt0053779")), ("imdb", "0053779", None), ("imdb", "https://example.org/title/tt0053779", None),
        ("tmdb", "https://www.themoviedb.org/movie/439-la-dolce-vita", Some("movie/439")), ("tmdb", "tv/1396", Some("tv/1396")), ("tmdb", "439", None),
        ("rotten", "https://www.rottentomatoes.com/m/la_dolce_vita", Some("m/la_dolce_vita")), ("rotten", "m/../../x", None), ("metacritic", "movie/la-dolce-vita-re-release", Some("movie/la-dolce-vita-re-release")),
        ("letterboxd", "https://letterboxd.com/film/la-dolce-vita/", Some("la-dolce-vita")), ("discogs_release", "https://www.discogs.com/it/release/249504-Rick-Astley", Some("249504")), ("discogs_release", " 249504 ", Some("249504")),
        ("mb_release", "https://musicbrainz.org/release/072c3aaf-ec1a-45cb-9c01-6bd791dbc2c6", Some("072c3aaf-ec1a-45cb-9c01-6bd791dbc2c6")), ("ol_opera", "OL27448W", Some("OL27448W")), ("wikidata", "Q18407\" onclick", None), ("altro", "1", None),
    ] { assert_eq!(services::number(site, typed).as_deref(), is, "{site} {typed}"); }
}
#[test]
fn the_numbers_of_an_item_are_written_changed_and_taken_away() {
    let (l, _) = with(vec![], json!({}));
    let id = l.book(json!({ "titolo": "X", "tipo_media": "dvd", "identificatori": { "imdb": "https://www.imdb.com/title/tt0053779/", "letterboxd": "la-dolce-vita" } }));
    let b = l.put(&format!("/api/books/{id}"), json!({ "identificatori": { "letterboxd": "" , "tmdb": "movie/439" } }));
    assert_eq!(b["identificatori"], json!({ "imdb": "tt0053779", "tmdb": "movie/439" }));
    assert_eq!(b["collegamenti"], json!([{ "schema": "imdb", "nome": "IMDb", "url": "https://www.imdb.com/title/tt0053779/" }, { "schema": "tmdb", "nome": "TMDB", "url": "https://www.themoviedb.org/movie/439" }]));
    let (s, v) = l.call("PUT", &format!("/api/books/{id}"), json!({ "titolo": "Y", "identificatori": { "imdb": "javascript:alert(1)" } }));
    assert!(s == 422 && v["data"]["field"] == "id_imdb", "{v}");
    assert_eq!(l.get(&format!("/api/books/{id}"))["titolo"], "X");
    // an edit that does not name them leaves them
    assert_eq!(l.put(&format!("/api/books/{id}"), json!({ "titolo": "Y" }))["identificatori"]["imdb"], "tt0053779");
    // gone from the bin, gone with everything
    l.del(&format!("/api/books/{id}")); l.del("/api/trash");
    assert_eq!(l.book(json!({ "titolo": "Z" })), id + 1);
}
#[test]
fn a_film_and_a_record_come_with_their_numbers() {
    let k = Keys { lingua: "it".into(), ..Default::default() };
    let v = items::by_ref(&Recorded(fixtures()), "wikidata:Q18407", &k).unwrap();
    // the address of Rotten Tomatoes that Wikidata marks as wrong is not the one taken
    assert_eq!(v["libro"]["identificatori"], json!({ "wikidata": "Q18407", "imdb": "tt0053779", "tmdb": "movie/439", "rotten": "m/la_dolce_vita", "metacritic": "movie/la-dolce-vita-re-release", "letterboxd": "la-dolce-vita" }));
    let d = items::from_discogs(&json!({ "id": 7, "master_id": 0, "title": "X" })).unwrap();
    assert_eq!(d["identificatori"], json!({ "discogs_release": "7" }));
    let m = items::from_musicbrainz(&json!({ "id": "072c3aaf-ec1a-45cb-9c01-6bd791dbc2c6", "title": "Animals", "release-group": { "id": "f5093c06-23e3-404f-aeaa-40f72885ee3a" } })).unwrap();
    assert_eq!(m["identificatori"], json!({ "mb_release": "072c3aaf-ec1a-45cb-9c01-6bd791dbc2c6", "mb_gruppo": "f5093c06-23e3-404f-aeaa-40f72885ee3a" }));
}
#[test]
fn an_item_already_here_takes_the_numbers_it_lacks() {
    let (l, _) = with(vec![], json!({}));
    let id = l.book(dolce());
    l.put(&format!("/api/books/{id}"), json!({ "identificatori": { "letterboxd": "mio" } }));
    let r = l.post(&format!("/api/books/{id}/enrich?titolo=1"), json!({}));
    assert!(r["completati"].as_array().unwrap().contains(&json!("identificatori")), "{r}");
    assert!(r["libro"]["identificatori"]["imdb"] == "tt0053779" && r["libro"]["identificatori"]["letterboxd"] == "mio", "{r}");
}
#[test]
fn two_items_made_one_keep_numbers_and_votes() {
    let (l, _) = with(vec![("omdbapi", 200, votes())], json!({ "omdb_key": "k" }));
    let (a, b) = (l.book(json!({ "titolo": "La dolce vita", "tipo_media": "dvd" })), l.book(json!({ "titolo": "La dolce vita", "tipo_media": "dvd", "identificatori": { "imdb": "tt0053779" } })));
    let v = l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    assert!(v["identificatori"]["imdb"] == "tt0053779" && from(&v).len() == 3, "{v}");
}

// ---- TMDB ------------------------------------------------------------------
#[test]
fn a_film_from_tmdb() {
    let net = Net(vec![("/search/multi", 200, found()), ("/movie/439", 200, movie())], Asked::default());
    let k = Keys { tmdb: Some("lungo".into()), lingua: "it".into(), ..Default::default() };
    let l = items::search(&net, "dvd", "la dolce vita", &k).unwrap();
    assert_eq!(l["items"], json!([{ "rif": "tmdb:movie/439", "titolo": "La dolce vita", "autore": "Federico Fellini", "anno": 1960, "fonte": "TMDB" }]));
    let v = items::by_ref(&net, "tmdb:movie/439", &k).unwrap();
    let b = &v["libro"];
    assert!(b["autori"] == json!([{ "nome": "Federico Fellini", "ruolo": "principale" }]) && b["durata_minuti"] == 174 && b["classificazione_eta"] == "14+" && b["tipo_media"] == "dvd", "{b}");
    assert!(b["interpreti"] == "Marcello Mastroianni, Anita Ekberg" && b["parole_chiave"] == "Dramma, Commedia" && b["original_languages"] == "Italiano" && b["editori"] == json!(["Riama Film"]), "{b}");
    assert!(b["descrizione"] == "Un giornalista a Roma. (TMDB)" && b["copertina_url"] == "https://image.tmdb.org/t/p/w780/p.jpg" && v["fonti"] == json!(["TMDB"]), "{b}");
    // Wikidata adds the country in the language of the reader and the other sites
    assert!(b["paese"].as_str().unwrap().contains("Italia") && b["identificatori"]["rotten"] == "m/la_dolce_vita" && b["identificatori"]["tmdb"] == "movie/439", "{b}");
    let asked = net.1.lock().unwrap();
    assert!(asked.iter().filter(|a| a.0.contains("themoviedb")).all(|a| a.1 == "Authorization=Bearer lungo" && a.0.contains("https://api.themoviedb.org/3/")) && asked.iter().filter(|a| !a.0.contains("themoviedb")).all(|a| a.1.is_empty()), "{asked:?}");
}
#[test]
fn a_series_and_a_plot_only_in_english() {
    let tv = json!({ "id": 1396, "name": "Breaking Bad", "original_language": "en", "overview": "", "first_air_date": "2008-01-20", "created_by": [{ "name": "Vince Gilligan" }], "networks": [{ "name": "AMC" }], "content_ratings": { "results": [{ "iso_3166_1": "IT", "rating": "VM14" }] }, "external_ids": { "imdb_id": "tt0903747", "wikidata_id": null } });
    let net = Net(vec![("/tv/1396?language=it-IT", 200, tv), ("/tv/1396?language=en-US", 200, json!({ "overview": "A teacher." }))], Asked::default());
    let b = items::by_ref(&net, "tmdb:tv/1396", &Keys { tmdb: Some("k".into()), ..Default::default() }).unwrap()["libro"].take();
    assert!(b["titolo"] == "Breaking Bad" && b["autori"][0]["nome"] == "Vince Gilligan" && b["editori"][0] == "AMC" && b["classificazione_eta"] == "VM14" && b["anno_pubblicazione"] == 2008 && b["descrizione"] == "A teacher. (TMDB)", "{b}");
    assert_eq!(b["identificatori"], json!({ "tmdb": "tv/1396", "imdb": "tt0903747" }));
}
#[test]
fn a_wrong_key_of_tmdb_still_finds_the_film() {
    let k = Keys { tmdb: Some("0123456789abcdef0123456789abcdef".into()), lingua: "it".into(), ..Default::default() };
    let net = Net(vec![("themoviedb", 401, json!({ "status_code": 7 }))], Asked::default());
    let v = items::search(&net, "dvd", "la dolce vita", &k).unwrap();
    assert!(v["items"][0]["rif"] == "wikidata:Q18407" && v["avviso"].as_str().unwrap().contains("TMDB rifiuta"), "{v}");
    // the short key travels in the address, added as it leaves: the address asked never shows it
    assert!(net.1.lock().unwrap().iter().filter(|a| a.0.contains("themoviedb")).all(|a| a.1.starts_with("?api_key=") && !a.0.contains("0123456789abcdef")));
    let off = Net(vec![("themoviedb", 0, json!({}))], Asked::default());
    assert!(items::search(&off, "dvd", "la dolce vita", &k).unwrap()["avviso"].is_null());
}

// ---- votes -----------------------------------------------------------------
#[test]
fn the_votes_of_a_film() {
    let (l, asked) = with(vec![("omdbapi", 200, votes())], json!({ "omdb_key": "segreta" }));
    let id = l.book(json!({ "titolo": "La dolce vita", "tipo_media": "dvd", "identificatori": { "imdb": "tt0053779" } }));
    let b = l.get(&format!("/api/books/{id}"));
    assert_eq!(from(&b), [("imdb".into(), 8.0), ("rotten".into(), 95.0), ("metacritic".into(), 93.0)]);
    assert!(b["valutazioni"][0]["voti"] == 80123 && b["valutazioni"][0]["scala"] == 10.0 && b["valutazioni"][1]["voti"].is_null() && b["valutazioni"][0]["letto_il"].as_str().unwrap().len() == 10, "{b}");
    let a = asked.lock().unwrap().iter().find(|a| a.0.contains("omdb")).unwrap().clone();
    assert_eq!(a, ("https://www.omdbapi.com/?i=tt0053779".into(), "?apikey=segreta".into()));
    // another film has other votes
    let b = l.put(&format!("/api/books/{id}"), json!({ "identificatori": { "imdb": "tt0111161" } }));
    assert_eq!(from(&b), []);
}
#[test]
fn a_film_without_its_number_is_recognised_first() {
    let (l, _) = with(vec![("omdbapi", 200, votes())], json!({ "omdb_key": "k" }));
    let id = l.book(dolce());
    let b = l.post(&format!("/api/books/{id}/ratings"), json!({}));
    assert!(from(&b).len() == 3 && b["identificatori"]["imdb"] == "tt0053779" && b["interpreti"].is_null(), "{b}");
    // a title nobody knows is not guessed
    let x = l.book(json!({ "titolo": "Vacanze del 1987", "tipo_media": "dvd" }));
    assert_eq!(l.no("POST", &format!("/api/books/{x}/ratings"), json!({})).0, 404);
}
#[test]
fn a_vote_that_is_missing_is_left_out_and_one_that_makes_no_sense_too() {
    let few = json!({ "Response": "True", "imdbVotes": "N/A", "Ratings": [{ "Source": "Internet Movie Database", "Value": "7.1/10" }, { "Source": "Metacritic", "Value": "930/100" }, { "Source": "Altro", "Value": "3/5" }, { "Source": "Rotten Tomatoes", "Value": "N/A" }] });
    let v = services::read_votes(&Net(vec![("omdbapi", 200, few)], Asked::default()), "tt1", "k").unwrap();
    assert!(v.len() == 1 && v[0].from == "imdb" && v[0].count.is_none());
}
#[test]
fn what_omdb_refuses_is_said_and_nothing_is_lost() {
    for (s, e, st, word, state) in [(401, "Request limit reached!", 429, "domani", "finito"), (401, "Invalid API key!", 502, "chiave", "rifiutato"), (200, "Error getting data.", 404, "non conosce", "muto"), (500, "", 502, "non risponde", "muto")] {
        let a = || vec![("omdbapi", s, json!({ "Response": "False", "Error": e }))];
        let (l, _) = with(a(), json!({ "omdb_key": "segreta" }));
        let id = l.book(json!({ "titolo": "La dolce vita", "tipo_media": "dvd", "identificatori": { "imdb": "tt0053779" } }));
        let (code, v) = l.call("POST", &format!("/api/books/{id}/ratings"), json!({}));
        assert!(code == st && v["error"].as_str().unwrap().contains(word) && !v.to_string().contains("segreta"), "{v}");
        assert_eq!(l.get("/api/settings/omdb")["stato"], state);
    }
    let (l, _) = with(vec![], json!({}));
    let id = l.book(dolce());
    assert_eq!(l.no("POST", &format!("/api/books/{id}/ratings"), json!({})).0, 422);
}
#[test]
fn votes_come_with_the_rest_and_put_the_films_in_order() {
    let (l, asked) = with(vec![("omdbapi", 200, votes())], json!({}));
    let (id, other) = (l.book(dolce()), l.book(json!({ "titolo": "Altro", "tipo_media": "dvd" })));
    l.post(&format!("/api/books/{id}/enrich?titolo=1"), json!({}));
    assert!(from(&l.get(&format!("/api/books/{id}"))).is_empty(), "no key, no votes");
    l.put("/api/settings", json!({ "omdb_key": "k" }));
    let all = |l: &Lib| l.get("/api/books/incomplete?tutti=1")["ids"].as_array().unwrap().contains(&json!(id));
    assert!(all(&l));
    let r = l.post(&format!("/api/books/{id}/enrich?titolo=1"), json!({}));
    assert!(r["completati"].as_array().unwrap().contains(&json!("valutazioni")) && r["libro"]["valutazioni"].as_array().unwrap().len() == 3, "{r}");
    let n = || asked.lock().unwrap().iter().filter(|a| a.0.contains("omdb")).count();
    let before = n();
    l.post(&format!("/api/books/{id}/enrich?titolo=1"), json!({}));
    assert_eq!(n(), before, "read today: not asked again");
    assert_eq!(l.titles("/api/books?sort=imdb&dir=desc"), ["la dolce vita", "Altro"]);
    let _ = other;
}

// ---- the services turned on and off ----------------------------------------
#[test]
fn a_service_turned_off_is_never_asked() {
    let (l, asked) = with(vec![("omdbapi", 200, votes())], json!({ "omdb_key": "k", "tmdb_key": "t", "servizi_spenti": "wikidata, inventato,omdb,deezer,tmdb" }));
    assert_eq!(l.get("/api/settings")["servizi_spenti"], "deezer,tmdb,wikidata,omdb");
    let on: Vec<Value> = l.get("/api/services")["items"].as_array().unwrap().iter().filter(|s| s["attivo"] == false).map(|s| s["id"].clone()).collect();
    assert_eq!(on, ["deezer", "tmdb", "wikidata", "omdb"]);
    let id = l.book(dolce());
    let (s, _) = l.call("POST", &format!("/api/books/{id}/enrich?titolo=1"), json!({}));
    assert_eq!(s, 404);
    assert_eq!(l.no("POST", &format!("/api/books/{id}/ratings"), json!({})).0, 422);
    assert!(asked.lock().unwrap().is_empty(), "{asked:?}");
    l.put("/api/settings", json!({ "servizi_spenti": "" }));
    l.post(&format!("/api/books/{id}/ratings"), json!({}));
    assert!(!asked.lock().unwrap().is_empty());
}
#[test]
fn the_new_keys_stay_in_this_computer() {
    let (l, _) = with(vec![], json!({ "librarything_key": "chiave-librarything", "omdb_key": "chiave-omdb", "tmdb_key": "chiave-tmdb", "nome": "Casa" }));
    let zip = l.file("/api/backup");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&zip)).unwrap();
    for i in 0..z.len() {
        let mut b = vec![];
        std::io::Read::read_to_end(&mut z.by_index(i).unwrap(), &mut b).unwrap();
        assert!(!b.windows(7).any(|w| w == b"chiave-"), "a key in the backup");
    }
    // and a backup of somebody else does not take them away
    assert_eq!(l.send("/api/restore", &zip).0, 200);
    assert!(l.get("/api/settings")["omdb_key"] == "chiave-omdb" && l.get("/api/settings")["tmdb_key"] == "chiave-tmdb");
}

// ---- Discogs ---------------------------------------------------------------
fn info(id: i64, title: &str, who: &str, no: &str) -> Value {
    json!({ "id": id, "rating": 0, "date_added": "2020-01-01T00:00:00-08:00", "basic_information": { "id": id, "master_id": 9, "title": title, "year": 1973, "artists": [{ "name": who }], "labels": [{ "name": "Harvest", "catno": no }], "formats": [{ "name": "Vinyl", "qty": "1", "descriptions": ["LP"] }], "genres": ["Rock"], "styles": [], "cover_image": "https://i.discogs.com/a.jpg" } })
}
fn account() -> Vec<(&'static str, u16, Value)> {
    let mut voted = info(7, "The Dark Side Of The Moon", "Pink Floyd", "SHVL 804");
    voted["rating"] = json!(4);
    vec![
        ("oauth/identity", 200, json!({ "username": "casa" })),
        ("collection/folders/0/releases", 200, json!({ "pagination": { "pages": 1, "items": 4 }, "releases": [voted, info(7, "The Dark Side Of The Moon", "Pink Floyd", "SHVL 804"), info(8, "Animals", "Pink Floyd", "SHVL 815"), info(9, "Kind Of Blue", "Miles Davis", "CL 1355")] })),
        ("/users/casa/wants", 200, json!({ "pagination": { "pages": 1, "items": 2 }, "wants": [info(8, "Animals", "Pink Floyd", "SHVL 815"), info(10, "Blue Train", "John Coltrane", "BLP 1577")] })),
        ("/users/casa", 200, json!({ "num_collection": 4, "num_wantlist": 2 })),
    ]
}
#[test]
fn the_collection_of_discogs_comes_in_and_never_erases() {
    let (l, asked) = with(account(), json!({ "discogs_token": "segreto" }));
    // one already here, written by hand, and one that was only wished for
    let mine = l.book(json!({ "titolo": "Animals", "tipo_media": "disco", "numero_catalogo": "shvl-815", "descrizione": "La mia nota", "rating": 2 }));
    let wish = l.book(json!({ "titolo": "Kind Of Blue", "tipo_media": "disco", "is_desiderata": 1, "identificatori": { "discogs_release": "9" } }));
    assert_eq!(l.get("/api/import/discogs"), json!({ "utente": "casa", "collezione": 4, "desideri": 2 }));
    let r = l.post("/api/import/discogs?cosa=collezione&pagina=1", json!({}));
    assert!(r["nuovi"] == 1 && r["completati"] == 2 && r["uguali"] == 0 && r["errori"] == json!([]) && r["pagine"] == 1, "{r}");
    let dark = l.get(&format!("/api/books/{}", r["ids"][0]));
    assert!(dark["copie_totali"] == 2 && dark["rating"] == 4 && dark["autori"][0]["nome"] == "Pink Floyd" && dark["identificatori"] == json!({ "discogs_release": "7", "discogs_master": "9" }) && dark["formato"] == "Vinyl, LP", "{dark}");
    let m = l.get(&format!("/api/books/{mine}"));
    assert!(m["identificatori"]["discogs_release"] == "8" && m["descrizione"] == "La mia nota" && m["rating"] == 2 && m["numero_catalogo"] == "shvl-815" && m["anno_pubblicazione"] == 1973, "{m}");
    let w = l.get(&format!("/api/books/{wish}"));
    assert!(w["is_desiderata"] == 0 && w["copie_totali"] == 1, "{w}");
    // a second time there is nothing left to do
    let r = l.post("/api/import/discogs?cosa=collezione&pagina=1", json!({}));
    assert!(r["nuovi"] == 0 && r["completati"] == 0 && r["uguali"] == 3, "{r}");
    assert_eq!(l.get(&format!("/api/books/{}", dark["id"]))["copie_totali"], 2);
    // what I have is not a wish
    let r = l.post("/api/import/discogs?cosa=desideri&pagina=1&utente=casa", json!({}));
    assert!(r["nuovi"] == 1 && l.titles("/api/books?desiderata=1") == ["Blue Train"], "{r}");
    assert!(l.get(&format!("/api/books/{mine}"))["is_desiderata"] == 0);
    assert!(l.get("/api/copies")["items"].as_array().unwrap().iter().any(|c| c["motivo"] == "importazione"));
    assert!(asked.lock().unwrap().iter().all(|a| a.1 == "Authorization=Discogs token=segreto" && !a.0.contains("segreto")));
}
#[test]
fn the_import_of_discogs_wants_its_token() {
    let (l, _) = with(vec![("discogs", 401, json!({}))], json!({}));
    assert_eq!(l.no("GET", "/api/import/discogs", json!(null)).0, 422);
    l.put("/api/settings", json!({ "discogs_token": "x" }));
    assert!(l.no("GET", "/api/import/discogs", json!(null)).1.contains("rifiuta il token"));
}
#[test]
fn what_a_record_is_worth_is_shown_and_not_kept() {
    let r = json!({ "id": 7, "lowest_price": 20.0, "num_for_sale": 12, "community": { "have": 900, "want": 300, "rating": { "average": 4.6, "count": 210 } } });
    let p = json!({ "Mint (M)": { "currency": "EUR", "value": 88.456 }, "Very Good (VG)": { "currency": "EUR", "value": 30.0 } });
    let (l, asked) = with(vec![("price_suggestions", 200, p), ("database/search", 200, json!({ "results": [{ "id": 7 }] })), ("/releases/7", 200, r)], json!({ "discogs_token": "t" }));
    let id = l.book(json!({ "titolo": "X", "tipo_media": "disco", "ean": "5099902987613" }));
    let m = l.get(&format!("/api/books/{id}/market"));
    assert!(m["voto"] == 4.6 && m["voti"] == 210 && m["possessori"] == 900 && m["desiderata"] == 300 && m["minimo"] == 20.0 && m["in_vendita"] == 12 && m["valuta"] == "EUR", "{m}");
    assert_eq!(m["prezzi"], json!([{ "stato": "Mint (M)", "prezzo": 88.46, "valuta": "EUR" }, { "stato": "Very Good (VG)", "prezzo": 30.0, "valuta": "EUR" }]));
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["value"].is_null() && b["valutazioni"] == json!([]) && b["identificatori"]["discogs_release"] == "7", "{b}");
    // the number is known now: the search is not needed any more
    let n = |a: &Asked| a.lock().unwrap().iter().filter(|a| a.0.contains("database/search")).count();
    let before = n(&asked);
    l.get(&format!("/api/books/{id}/market"));
    assert_eq!(n(&asked), before);
}
#[test]
fn two_editions_with_one_barcode_are_not_guessed() {
    let (l, _) = with(vec![("database/search", 200, json!({ "results": [{ "id": 7 }, { "id": 8 }] })), ("price_suggestions", 404, json!({}))], json!({ "discogs_token": "t" }));
    let id = l.book(json!({ "titolo": "X", "tipo_media": "disco", "ean": "5099902987613" }));
    assert_eq!(l.no("GET", &format!("/api/books/{id}/market"), json!(null)).0, 404);
}

// ---- found by reading the code again ---------------------------------------
#[test]
fn a_record_known_by_number_is_not_guessed_when_its_catalogue_is_busy() {
    let other = json!({ "results": [{ "id": 99, "title": "Altri - X" }] });
    let (l, asked) = with(vec![("/releases/7", 429, json!({})), ("database/search", 200, other), ("/releases/99", 200, json!({ "id": 99, "title": "X", "year": 2001 }))], json!({ "discogs_token": "t" }));
    let id = l.book(json!({ "titolo": "X", "tipo_media": "disco", "numero_catalogo": "PR 1", "identificatori": { "discogs_release": "7" } }));
    let (s, v) = l.call("POST", &format!("/api/books/{id}/enrich?titolo=1"), json!({}));
    assert!(s == 429 && v["data"]["attesa"] == 60, "{s} {v}");
    assert!(l.get(&format!("/api/books/{id}"))["anno_pubblicazione"].is_null() && !asked.lock().unwrap().iter().any(|a| a.0.contains("search")));
}
#[test]
fn a_film_whose_votes_could_not_be_read_is_asked_again() {
    let (l, _) = with(vec![("omdbapi", 401, json!({ "Response": "False", "Error": "Request limit reached!" }))], json!({ "omdb_key": "k" }));
    let id = l.book(dolce());
    let r = l.post(&format!("/api/books/{id}/enrich?titolo=1"), json!({}));
    assert!(r["completati"].as_array().unwrap().len() > 3 && r["avviso"].as_str().unwrap().contains("domani"), "{r}");
    let left = |l: &Lib| l.get("/api/books/incomplete")["ids"].as_array().unwrap().contains(&json!(id));
    assert!(left(&l));
}
#[test]
fn a_title_alone_does_not_give_a_film_the_number_of_another() {
    let one = json!({ "results": [{ "media_type": "movie", "id": 439, "title": "Solaris", "release_date": "2002-11-27" }] });
    let mut m = movie();
    m["title"] = json!("Solaris");
    let (l, _) = with(vec![("/search/multi", 200, one), ("/movie/439", 200, m), ("omdbapi", 200, votes())], json!({ "omdb_key": "k", "tmdb_key": "t" }));
    let id = l.book(json!({ "titolo": "Solaris", "tipo_media": "dvd", "anno_pubblicazione": 1972 }));
    assert_eq!(l.no("POST", &format!("/api/books/{id}/ratings"), json!({})).0, 404);
    l.post(&format!("/api/books/{id}/enrich?titolo=1"), json!({}));
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["identificatori"] == json!({}) && b["valutazioni"] == json!([]) && b["da_ricontrollare"] == 1, "{b}");
}
#[test]
fn a_number_with_a_dot_can_be_saved_twice() {
    let (l, _) = with(vec![], json!({}));
    let id = l.book(json!({ "titolo": "E.T.", "tipo_media": "dvd", "identificatori": { "metacritic": "https://www.metacritic.com/movie/e.t.-the-extra-terrestrial/" } }));
    let n = l.get(&format!("/api/books/{id}"))["identificatori"].clone();
    assert_eq!(n["metacritic"], "movie/e.t.-the-extra-terrestrial");
    l.put(&format!("/api/books/{id}"), json!({ "identificatori": n }));
}
#[test]
fn the_import_of_discogs_keeps_a_number_written_by_hand() {
    let (l, _) = with(account(), json!({ "discogs_token": "t" }));
    let id = l.book(json!({ "titolo": "Animals", "tipo_media": "disco", "numero_catalogo": "SHVL 815", "identificatori": { "discogs_master": "4321" } }));
    l.post("/api/import/discogs?cosa=collezione&pagina=1", json!({}));
    assert_eq!(l.get(&format!("/api/books/{id}"))["identificatori"], json!({ "discogs_release": "8", "discogs_master": "4321" }));
}
#[test]
fn a_restore_does_not_switch_a_service_on_again() {
    let (other, _) = with(vec![], json!({ "servizi_spenti": "deezer" }));
    let zip = other.file("/api/backup");
    let (l, _) = with(vec![], json!({ "servizi_spenti": "tmdb,omdb" }));
    assert_eq!(l.send("/api/restore", &zip).0, 200);
    assert_eq!(l.get("/api/settings")["servizi_spenti"], "tmdb,omdb");
}

// ---- games and comics --------------------------------------------------------
fn quantity(n: &str, unit: &str) -> Value { json!([{ "rank": "normal", "mainsnak": { "datavalue": { "value": { "amount": n, "unit": unit } } } }]) }
fn things(v: &[&str]) -> Value { v.iter().map(|i| json!({ "rank": "normal", "mainsnak": { "datavalue": { "value": { "id": i } } } })).collect() }
fn named(v: &[(&str, &str)]) -> Value { json!({ "entities": v.iter().map(|(i, n)| (i.to_string(), json!({ "labels": { "it": { "value": n } } }))).collect::<serde_json::Map<_, _>>() }) }
fn when(y: &str) -> Value { json!([{ "rank": "normal", "mainsnak": { "datavalue": { "value": { "time": format!("+{y}-00-00T00:00:00Z") } } } }]) }

#[test]
fn a_board_game_and_a_video_game_from_wikidata() {
    let minutes = "http://www.wikidata.org/entity/Q7727";
    let board = json!({ "entities": { "Q1": { "labels": { "it": { "value": "I coloni" } }, "sitelinks": {}, "claims": {
        "P31": things(&["Q131436"]), "P178": things(&["Q9"]), "P287": things(&["Q2"]), "P123": things(&["Q3"]), "P1872": quantity("+3", "1"), "P1873": quantity("+4", "1"),
        "P2047": quantity("+75", minutes), "P2899": quantity("+10", "http://www.wikidata.org/entity/Q24564698"), "P577": when("1995"), "P2339": [{ "rank": "normal", "mainsnak": { "datavalue": { "value": "13" } } }] } } } });
    let video = json!({ "entities": { "Q5": { "labels": { "it": { "value": "La leggenda" } }, "sitelinks": {}, "claims": {
        "P31": things(&["Q7889"]), "P178": things(&["Q6"]), "P123": things(&["Q6"]), "P400": things(&["Q7", "Q8"]), "P1873": quantity("+1", "1"), "P2047": quantity("+2", "http://www.wikidata.org/entity/Q25235"), "P577": when("1998") } } } });
    let (l, asked) = with(vec![
        ("list=search", 200, json!({ "query": { "search": [{ "title": "Q1" }] } })),
        ("ids=Q1&", 200, board), ("ids=Q5&", 200, video),
        ("ids=Q2%7CQ3&", 200, named(&[("Q2", "Ada Neri"), ("Q3", "Casa Giochi")])), ("ids=Q2&", 200, named(&[("Q2", "Ada Neri")])),
        ("ids=Q6%7CQ6%7CQ7%7CQ8&", 200, named(&[("Q6", "Studio Uno"), ("Q7", "Nintendo 64"), ("Q8", "GameCube")])),
    ], json!({ "lingua": "it" }));
    let v = l.get("/api/lookup/search?tipo=gioco&q=coloni");
    assert_eq!((&v["items"][0]["rif"], &v["items"][0]["autore"], &v["items"][0]["anno"]), (&json!("wikidata:Q1"), &json!("Ada Neri"), &json!(1995)), "{v}");
    assert!(asked.lock().unwrap().iter().any(|(u, _)| u.contains("Q131436") && !u.contains("Q11424")), "films are not asked for");
    let b = l.get("/api/lookup?rif=wikidata:Q1")["libro"].clone();
    assert_eq!((&b["tipo_media"], &b["giocatori"], &b["durata_minuti"], &b["classificazione_eta"]), (&json!("gioco"), &json!("3-4"), &json!(75), &json!("10+")), "{b}");
    assert_eq!((&b["autori"][0]["nome"], &b["editori"], &b["identificatori"]), (&json!("Ada Neri"), &json!(["Casa Giochi"]), &json!({ "wikidata": "Q1", "bgg": "13" })));
    let g = l.get("/api/lookup?rif=wikidata:Q5")["libro"].clone();
    assert_eq!((&g["tipo_media"], &g["piattaforma"], &g["giocatori"], &g["durata_minuti"]), (&json!("videogioco"), &json!("Nintendo 64, GameCube"), &json!("1"), &json!(120)), "{g}");
}

/// Made up on the documentation of Comic Vine.
fn issue() -> Value {
    json!({ "status_code": 1, "results": { "id": 42, "name": "Capitolo uno", "issue_number": "12", "cover_date": "2013-08-01", "description": "<p>Una <b>fuga</b>.</p>", "image": { "super_url": "https://comicvine.gamespot.com/a/x.jpg" }, "volume": { "id": 7, "name": "Saga" },
        "person_credits": [{ "name": "Ada Neri", "role": "writer" }, { "name": "Bruno Blu", "role": "penciler, inker, cover" }, { "name": "Carla Verdi", "role": "letterer" }, { "name": "Dino Rosa", "role": "colorist" }],
        "character_credits": [{ "name": "Alana" }, { "name": "Marko" }], "story_arc_credits": [{ "name": "La fuga" }] } })
}
#[test]
fn a_comic_from_comic_vine() {
    let (l, asked) = with(vec![
        ("/search/", 200, json!({ "status_code": 1, "results": [issue()["results"], { "id": 43, "volume": {} }] })), ("/issue/4000-42/", 200, issue()),
        ("/volume/4050-7/", 200, json!({ "status_code": 1, "results": { "id": 7, "count_of_issues": 60, "publisher": { "name": "Image" } } })),
        ("/publishers/", 200, json!({ "status_code": 1, "results": [] })),
    ], json!({ "comicvine_key": "segreta" }));
    assert_eq!(l.get("/api/settings/comicvine")["stato"], "ok");
    let v = l.get("/api/lookup/search?tipo=fumetto&q=saga+12");
    assert_eq!((v["items"].as_array().unwrap().len(), &v["items"][0]["titolo"], &v["items"][0]["anno"]), (1, &json!("Saga #12: Capitolo uno"), &json!(2013)), "{v}");
    let b = l.get("/api/lookup?rif=comicvine:4000-42")["libro"].clone();
    let who = |r: &str| b["autori"].as_array().unwrap().iter().filter(|a| a["ruolo"] == r).map(|a| a["nome"].as_str().unwrap()).collect::<Vec<_>>();
    assert_eq!((who("sceneggiatore"), who("disegnatore"), who("inchiostratore"), who("letterista"), who("colorista")), (vec!["Ada Neri"], vec!["Bruno Blu"], vec!["Bruno Blu"], vec!["Carla Verdi"], vec!["Dino Rosa"]));
    assert_eq!((&b["collana"], &b["numero_serie"], &b["collana_volumi"], &b["arco"], &b["personaggi"], &b["editori"]), (&json!("Saga"), &json!("12"), &json!(60), &json!("La fuga"), &json!("Alana, Marko"), &json!(["Image"])));
    assert_eq!((&b["descrizione"], &b["identificatori"]), (&json!("Una fuga. (Comic Vine)"), &json!({ "comicvine": "4000-42" })));
    // saved, its series knows how many there are
    let id = l.book(b);
    assert_eq!(l.get("/api/series")["items"][0]["volumi"], 60);
    let x = l.get(&format!("/api/books/{id}"));
    assert!(x["collegamenti"].as_array().unwrap().iter().any(|c| c["url"] == "https://comicvine.gamespot.com/issue/4000-42/"), "{x}");
    // what only a comic has is compared too
    l.put(&format!("/api/books/{id}"), json!({ "arco": "Altro", "personaggi": "" }));
    let v = l.get(&format!("/api/books/{id}/compare"));
    let row = |k: &str| v["campi"].as_array().unwrap().iter().find(|c| c["campo"] == k).cloned().unwrap_or_default();
    assert_eq!((&row("arco")["ora"], &row("arco")["trovato"], &row("personaggi")["trovato"]), (&json!("Altro"), &json!("La fuga"), &json!("Alana, Marko")), "{v}");
    let a = asked.lock().unwrap();
    assert!(a.iter().all(|(u, k)| !u.contains("segreta") && (k == "?api_key=segreta") == u.contains("comicvine.gamespot.com/api/")), "the key is in no address, and goes nowhere else: {a:?}");
}
#[test]
fn comic_vine_without_a_key_or_with_a_wrong_one() {
    let (l, asked) = with(vec![], json!({}));
    assert_eq!(l.get("/api/settings/comicvine")["stato"], "assente");
    assert!(!asked.lock().unwrap().iter().any(|(u, _)| u.contains("comicvine")));
    let (l, _) = with(vec![("comicvine", 200, json!({ "status_code": 100, "error": "Invalid API Key" }))], json!({ "comicvine_key": "x" }));
    assert_eq!(l.get("/api/settings/comicvine")["stato"], "rifiutato");
    assert_eq!(l.no("GET", "/api/lookup/search?tipo=fumetto&q=saga", Value::Null).0, 502);
    let (l, _) = with(vec![("comicvine", 200, json!({ "status_code": 107 }))], json!({ "comicvine_key": "x" }));
    assert_eq!((l.get("/api/settings/comicvine")["stato"].clone(), l.no("GET", "/api/lookup/search?tipo=fumetto&q=saga", Value::Null).0), (json!("muto"), 429));
    let (l, _) = with(vec![("comicvine", 0, json!({}))], json!({ "comicvine_key": "x" }));
    assert_eq!(l.no("GET", "/api/lookup/search?tipo=fumetto&q=saga", Value::Null).0, 502);
}
#[test]
fn a_stamp_is_not_taken_for_the_book_of_the_same_name() {
    let (l, asked) = with(vec![], json!({}));
    let k = l.post("/api/types", json!({ "nome": "Francobollo" }))["codice"].clone();
    let id = l.book(json!({ "titolo": "Il nome della rosa", "tipo_media": k }));
    l.call("POST", &format!("/api/books/{id}/enrich?titolo=1"), json!({}));
    let b = l.get(&format!("/api/books/{id}"));
    assert!(b["autori"].as_array().unwrap().is_empty() && b["isbn13"].is_null() && asked.lock().unwrap().is_empty(), "{b}");
}

#[test]
fn disabled_catalogues_keep_their_keys_and_explain_why_they_cannot_be_tested() {
    let (l, asked) = with(vec![], json!({ "servizi_spenti": "google,discogs,tmdb,omdb,comicvine,europeana,custom", "google_key": "test", "custom_url": "https://books.example.org/{isbn}" }));
    for s in ["google", "discogs", "tmdb", "omdb", "comicvine", "europeana", "custom"] {
        assert_eq!(l.get(&format!("/api/settings/{s}"))["stato"], "spento", "{s}");
    }
    assert!(asked.lock().unwrap().is_empty());
    assert_eq!(l.get("/api/settings")["google_key"], "test");
    l.put("/api/settings", json!({ "servizi_spenti": "" }));
    assert_eq!(l.get("/api/settings/omdb")["stato"], "assente");
}

#[test]
fn automatic_specific_data_respects_the_reader_edits_and_provider_switch() {
    let (l, asked) = with(vec![("/movie/439?", 200, movie())], json!({"tmdb_key":"test"}));
    let id = l.book(json!({"tipo_media":"dvd","titolo":"La dolce vita","identificatori":{"tmdb":"movie/439"},
        "extra":{"generi":"Personale","note_varie":"Riservato"}}));
    let path=format!("/api/books/{id}/specific");
    let profile=json!({"profilo":"metadati_automatici"});
    assert_eq!(l.no("POST",&path,profile.clone()).0,409);
    assert!(asked.lock().unwrap().is_empty());
    l.put("/api/settings",json!({"metadati_automatici":"1"}));
    assert_eq!(l.get("/api/books/specific")["ids"],json!([id]));
    let result=l.post(&path,profile.clone());
    assert!(result["completati"].as_array().unwrap().contains(&json!("sceneggiatura")),"{result}");
    let b=l.get(&format!("/api/books/{id}"));
    assert_eq!(b["extra"]["sceneggiatura"],"Ennio Flaiano");
    assert_eq!(b["extra"]["prima_uscita"],"1960-02-05");
    assert_eq!(b["extra"]["generi"],"Personale");
    assert_eq!(b["extra"]["note_varie"],"Riservato");
    assert_eq!(l.post(&path,profile)["completati"],json!([]));
    assert_eq!(l.titles("/api/books?q=Flaiano").len(),1);
    let diff=l.get(&format!("/api/books/{id}/compare"));
    let x=diff["campi"].as_array().unwrap().iter().find(|r|r["campo"]=="extra").unwrap();
    assert_eq!(x["trovato"],json!({"generi":"Dramma, Commedia"}));
    assert_eq!(l.no("POST",&path,json!({"profilo":"altro"})).0,409);
}

#[test]
fn record_and_book_specific_data_are_merged_field_by_field() {
    let disc=items::from_discogs(&json!({"title":"Disco","genres":["Jazz"],"styles":["Bop"],"released":"1959",
        "formats":[{"name":"Vinyl","qty":"2","descriptions":["LP","33 ⅓ RPM","Stereo"]}],
        "identifiers":[{"type":"Matrix / Runout","value":"A 001"}]})).unwrap();
    assert_eq!(disc["extra"]["matrice"],"A 001");
    assert_eq!(disc["extra"]["canali"],"Stereo");
    assert_eq!(disc["extra"]["supporti"],"2");
    let mb=items::from_musicbrainz(&json!({"title":"Disco","packaging":"Jewel Case","release-group":{"primary-type":"Album"}})).unwrap();
    assert_eq!(mb["extra"]["confezione"],"Jewel Case");
    let (l,_) = with(vec![
        ("openlibrary.org/isbn/",200,json!({"title":"Libro","publish_date":"2001","physical_format":"hardcover","table_of_contents":[{"title":"Premessa"},{"title":"Conclusioni"}]})),
        ("googleapis.com/books",200,json!({"items":[{"volumeInfo":{"title":"Libro","categories":["Storia"]}}]})),
        ("catalogue.example",200,json!({"title":"Libro","extra":{"bid":"TEST001","note_varie":"non importare","inventato":"x"}})),
    ],json!({"custom_url":"https://catalogue.example/{isbn}","google_key":"test"}));
    let b=l.get("/api/lookup?isbn=9780306406157")["libro"].clone();
    assert_eq!(b["extra"]["indice"],"Premessa\nConclusioni","{b}");
    assert_eq!(b["extra"]["bid"],"TEST001");
    assert_eq!(b["extra"]["soggetti"],"Storia");
    assert!(b["extra"]["note_varie"].is_null() && b["extra"]["inventato"].is_null());
    let id=l.book(json!({"titolo":"Libro","isbn13":"9780306406157","extra":{"legatura":"Tela","indice":"Manuale"}}));
    let updated=l.post(&format!("/api/books/{id}/enrich"),Value::Null);
    assert_eq!(updated["libro"]["extra"]["legatura"],"Tela");
    assert_eq!(updated["libro"]["extra"]["indice"],"Manuale");
    assert_eq!(updated["libro"]["extra"]["soggetti"],"Storia");
}

#[test]
fn bgg_token_only_travels_in_a_header() {
    let (l, asked) = with(vec![("boardgamegeek.com", 401, json!({}))], json!({"bgg_token":"privato"}));
    assert_eq!(l.get("/api/settings/bgg")["stato"], "rifiutato");
    let calls = asked.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert!(!calls[0].0.contains("privato"));
    assert_eq!(calls[0].1, "Authorization=Bearer privato");
}

#[test]
fn the_personal_catalogue_can_fill_every_specialist_key() {
    let mut extra = json!({});
    for key in pinakes_core::catalog::DETAILS.into_iter().skip_while(|key| *key != "titolo_originale") {
        extra[key] = json!(format!("Dato {key}"));
    }
    assert_eq!(extra.as_object().unwrap().len(), 58);
    let (library, _) = with(
        vec![("catalogue.example", 200, json!({"title":"Prova","extra":extra}))],
        json!({"custom_url":"https://catalogue.example/{isbn}", "metadati_automatici":"1"}),
    );
    let id = library.book(json!({"titolo":"Prova", "isbn13":"9780306406157"}));
    let path = format!("/api/books/{id}");
    library.post(&format!("{path}/specific"), json!({"profilo":"metadati_automatici"}));
    let saved = library.get(&path);
    for (key, value) in extra.as_object().unwrap() {
        assert_eq!(&saved["extra"][key], value, "{key}");
    }
}

#[test]
fn librarything_is_opt_in_and_the_token_never_returns_to_the_interface() {
    let xml = json!("<isbnlist><isbn>0441172717</isbn><isbn>9780441172719</isbn><isbn>bad</isbn></isbnlist>");
    let (l, asked) = with(vec![("thingISBN/", 200, xml), ("thingTitle/", 200, json!("<isbnlist link=\"https://www.librarything.com/work/12\"><isbn>0441172717</isbn></isbnlist>"))], json!({}));
    assert_eq!(l.get("/api/settings/librarything")["stato"], "assente");
    assert_eq!(l.no("PUT","/api/settings",json!({"librarything_key":"../invalid?token"})).0,422);
    let v = l.put("/api/settings", json!({"librarything_key": "  private-test  "}));
    assert_eq!(v["librarything_key"], "••••••••");
    assert!(!l.get("/api/settings").to_string().contains("private-test"));
    l.put("/api/settings", json!({"librarything_key":v["librarything_key"], "servizi_spenti":"librarything"}));
    assert_eq!(l.post("/api/librarything/editions",json!({"q":"Dune"}))["stato"],"spento");
    assert!(asked.lock().unwrap().is_empty());
    l.put("/api/settings", json!({"servizi_spenti":""}));
    assert_eq!(l.get("/api/settings/librarything")["stato"],"ok");
    let a = l.post("/api/librarything/editions",json!({"q":"0-441-17271-7"}));
    assert_eq!(a["items"],json!([{"codice":"9780441172719","locale":null}]));
    assert_eq!(l.post("/api/librarything/editions",json!({"q":"Dune / #?"}))["opera"],"12");
    let calls=asked.lock().unwrap();
    assert_eq!(calls.len(),3);
    assert!(calls.iter().all(|(url,k)| !url.contains("private-test") && k=="@librarything=private-test"));
    assert!(calls[2].0.ends_with("thingTitle/Dune+%2F+%23%3F"));
    drop(calls);
    l.put("/api/settings",json!({"librarything_key":""}));
    assert_eq!(l.get("/api/settings/librarything")["stato"],"assente");
}

#[test]
fn librarything_mixed_media_and_talpa_only_expose_validated_identifiers() {
    let rec=json!({"request":[{"work":"15000922"}],"recommendations":[{"work":16361323,"isbns":["0385537840"]},{"work":8752,"upcs":["024543391937"]}]});
    let talpa=json!({"request":{"token":"private"},"response":{"resultlist":[{"title":"debug","work_id":13265773,"isbns":["9780306406157"]},{"work_id":"bad"}]}});
    let (l, asked)=with(vec![("talpa.php",200,talpa),("multirecommendations",200,rec)],json!({"librarything_key":"private"}));
    assert_eq!(l.post("/api/librarything/recommend",json!({"q":"bad-code"}))["stato"],"codici");
    let r=l.post("/api/librarything/recommend",json!({"q":"0300178727,024543391937"}));
    assert_eq!(r["opera"],"15000922");
    assert_eq!(r["items"][0]["codice"],"0385537840");
    assert_eq!(r["items"][1]["codice"],"0024543391937");
    let a=l.post("/api/librarything/talpa",json!({"q":"an astronaut"}));
    assert_eq!(a["items"],json!([{"opera":"13265773","codice":"9780306406157","locale":null}]));
    assert!(!a.to_string().contains("private"));
    let calls=asked.lock().unwrap();
    assert!(calls[0].0.contains("isbns=0300178727&upcs=024543391937"));
    assert_eq!(calls[0].1,"?apiKey=private");
    assert_eq!(calls[1].1,"?token=private");
}

#[test]
fn librarything_handles_bad_tokens_limits_and_malformed_replies() {
    for (status, data, want) in [(200,json!({"error":{"code":101}}),"finito"),(429,json!({}),"finito"),(403,json!({}),"rifiutato"),(0,json!({}),"muto"),(200,json!({}),"strano")] {
        let (l,_)=with(vec![("talpa.php",status,data)],json!({"librarything_key":"test"}));
        assert_eq!(l.post("/api/librarything/talpa",json!({"q":"test"}))["stato"],want);
    }
    for (xml,want) in [("<error>Token issue: invalid or over quota.</error>","token"),("<html/>","strano"),("<isbnlist>","strano")] {
        let (l,_)=with(vec![("thingISBN",200,json!(xml))],json!({"librarything_key":"test"}));
        assert_eq!(l.get("/api/settings/librarything")["stato"],want);
    }
}

#[test]
fn librarything_resolves_titles_by_identifier_when_requested_and_enabled() {
    let (l, calls) = with(vec![
        ("talpa.php", 200, json!({"response":{"resultlist":[{"work_id":123,"isbns":["9780441172719"]}]}})),
        ("openlibrary.org/search", 200, json!({"docs":[{"isbn":["9780306406157"],"title":"Wrong"},{"isbn":["0441172717"],"title":"Dune","author_name":["Frank Herbert"]}]})),
    ], json!({"librarything_key":"secret"}));
    let ask = || l.post("/api/librarything/talpa", json!({"q":"sand","titoli":true}));
    let v = ask();
    assert_eq!(v["items"][0]["titolo"],"Dune");
    assert_eq!(v["items"][0]["autore"],"Frank Herbert");
    l.put("/api/settings", json!({"servizi_spenti":"openlibrary"}));
    assert!(ask()["items"][0]["titolo"].is_null());
    let sent = calls.lock().unwrap();
    assert_eq!(sent.len(),3);
    assert!(sent[1].0.contains("9780441172719") && sent[1].1.is_empty());
}

#[test]
fn an_alternative_cover_never_replaces_one_saved_in_the_meantime() {
    let l = lib();
    let id = l.post("/api/books", json!({"titolo":"Dune"}))["id"].as_i64().unwrap();
    let path = format!("/api/books/{id}/cover-url");
    let request = json!({"url":"https://notizie.example/porto.png", "mancante":true});
    let before = l.post(&path, request.clone());
    assert!(before["copertina"].is_string());
    let after = l.post(&path, request);
    assert_eq!(before["copertina"],after["copertina"]);
}
