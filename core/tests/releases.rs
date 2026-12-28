//! What is new from the authors and the series one follows. The catalogues are the recorded ones: Open Library as it
//! answered on 28 December 2026 for Stephen King (cut short), Google Books as its documentation says it answers.
mod common;
use common::*;
use pinakes_core::{scrape::{Fetch, Key, Page, Recorded}, App};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// Each address asked, with the key sent with it.
type Asked = Arc<Mutex<Vec<(String, String)>>>;
/// The recorded catalogues, and what was asked of them with which key.
struct Heard(Asked, bool);
impl Fetch for Heard {
    fn get(&self, url: &str, k: Key) -> Result<Page, String> {
        self.0.lock().unwrap().push((url.into(), k.map(|k| format!("{}={}", k.0, k.1)).unwrap_or_default()));
        if self.1 { return Err("no network".into()); }
        Recorded(fixtures()).get(url, k)
    }
}
fn heard(name: &str, down: bool) -> (Lib, Asked) {
    let asked: Asked = Arc::new(Mutex::new(vec![]));
    let dir = std::env::temp_dir().join(format!("pinakes-novita-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let l = Lib(App::with(&dir, Box::new(Heard(asked.clone(), down))).unwrap(), dir);
    l.put("/api/settings", json!({ "lingua": "it" }));
    (l, asked)
}
fn king(l: &Lib, more: Value) -> i64 {
    let mut b = json!({ "titolo": "It", "autori": [{ "nome": "Stephen King" }], "lingua": "Italiano" });
    for (k, v) in more.as_object().unwrap() { b[k] = v.clone(); }
    let id = l.book(b);
    l.get(&format!("/api/books/{id}"))["autori"][0]["id"].as_i64().unwrap()
}
fn titles(v: &Value) -> Vec<String> { v["novita"].as_array().unwrap().iter().map(|x| format!("{} {}", x["titolo"].as_str().unwrap(), x["data"].as_str().unwrap_or("?"))).collect() }
fn sql(l: &Lib, s: &str) { l.0.db().execute_batch(s).unwrap(); }

#[test]
fn nothing_is_asked_until_somebody_is_followed() {
    let (l, asked) = heard("nessuno", false);
    king(&l, json!({}));
    assert_eq!(l.post("/api/releases/due", Value::Null), json!({ "controllati": 0, "restano": 0, "nuove": 0 }));
    assert_eq!(l.post("/api/releases/check", json!({})), json!({ "controllati": 0, "restano": 0, "nuove": 0 }));
    let v = l.get("/api/releases");
    assert!(v["seguiti"] == json!([]) && v["nuove"] == 0 && v["automatico"] == true, "{v}");
    assert_eq!(l.get("/api/releases/count"), json!({ "nuove": 0, "seguiti": 0 }));
    assert!(asked.lock().unwrap().is_empty(), "{:?}", asked.lock().unwrap());
}

#[test]
fn an_author_is_followed_in_the_languages_one_reads_them_in() {
    let (l, asked) = heard("autore", false);
    let a = king(&l, json!({}));
    assert_eq!(l.get(&format!("/api/releases/follow?autore={a}")), json!({ "id": null, "nuove": 0 }));
    let f = l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2025-03-01" }));
    let id = f["id"].as_i64().unwrap();
    assert!(f["tipo"] == "autore" && f["nome"] == "Stephen King" && f["dal"] == "2025-03-01" && f["lingue"] == json!(["Italiano"]) && f["controllato_il"].is_null(), "{f}");
    // following twice is following once
    assert_eq!(l.post("/api/releases/follow", json!({ "autore_id": a }))["id"], id);
    assert_eq!(l.get(&format!("/api/releases/follow?autore={a}"))["id"], id);
    assert!(asked.lock().unwrap().is_empty(), "to follow is not yet to ask");
    let r = l.post("/api/releases/check", json!({ "id": id }));
    assert_eq!(r, json!({ "controllati": 1, "restano": 0, "nuove": 1 }));
    {
        let asked = asked.lock().unwrap();
        assert!(asked.len() == 1 && asked[0].0.starts_with("https://openlibrary.org/search.json?q=author%3A%22Stephen+King%22&sort=new&lang=it&") && asked[0].1.is_empty(), "without a key of one's own Google Books is not asked: {asked:?}");
    }
    let v = l.get("/api/releases");
    let s = &v["seguiti"][0];
    // of fifty works only one has an edition in Italian that says so: the year of that edition, and no day
    assert_eq!(titles(s), ["Holly 2024"]);
    let n = &s["novita"][0];
    assert!(n["stato"] == "nuova" && n["autori"] == "Stephen King" && n["isbn"] == "9788855442954" && n["lingua"] == "Italiano" && n["fonte"] == "Open Library" && n["indirizzo"] == "https://openlibrary.org/works/OL34057778W", "{n}");
    assert!(v["nuove"] == 1 && s["nuove"] == 1 && s["controllato_il"].is_string(), "{v}");
    assert_eq!(s["esito"]["fonti"], json!([{ "nome": "Open Library", "stato": "ok" }, { "nome": "Google Books", "stato": "senza_chiave" }]));
    assert_eq!(l.get("/api/releases/count"), json!({ "nuove": 1, "seguiti": 1 }));
    assert_eq!(l.get(&format!("/api/releases/follow?autore={a}")), json!({ "id": id, "nuove": 1 }));
    // asked again, what was found is not found twice
    assert_eq!(l.post("/api/releases/check", json!({ "id": id }))["nuove"], 0);
    assert_eq!(titles(&l.get("/api/releases")["seguiti"][0]), ["Holly 2024"]);
    // in English too, when one says so: the day when the catalogue writes one that can be read, else the year
    l.put(&format!("/api/releases/follow/{id}"), json!({ "lingue": "Italiano, English" }));
    assert_eq!(l.post("/api/releases/check", json!({ "id": id }))["nuove"], 18);
    let all = titles(&l.get("/api/releases")["seguiti"][0]);
    for t in ["Apt Pupil 2026", "Talisman 2026", "Hansel and Gretel 2025-09-02", "Never Flinch 2025-05-20", "You Like It Darker 2024-05-21", "Holly 2024", "Skeleton Crew 2025"] { assert!(all.contains(&t.to_string()), "{t}: {all:?}"); }
    // one work for each title, whatever the catalogue files apart; nothing in Spanish, in French, in Polish or in no
    // language at all; nothing older than the year before one began to follow
    for t in ["Hansel and Gretel", "Never Flinch", "You Like It Darker", "Holly"] { assert_eq!(all.iter().filter(|x| x.starts_with(&format!("{t} 20"))).count(), 1, "{t}: {all:?}"); }
    for t in ["Ne jamais trembler", "Otros Mundos", "Full Dark", "Thinner", "Później"] { assert!(!all.iter().any(|x| x.contains(t)), "{t}: {all:?}"); }
    // the catalogue names the author among those of a book about them and of a calendar: nothing here can tell, and
    // «Ignora» is for that
    for t in ["King Noir 2025", "2025 Stephen King Calendar 2024"] { assert!(all.contains(&t.to_string()), "{t}: {all:?}"); }
    assert_eq!(all.len(), 19);
    // the newest first
    assert!(all[0].ends_with("2026") && all.last().unwrap().ends_with("2024"), "{all:?}");
}

#[test]
fn what_is_in_the_library_is_not_new() {
    let (l, _) = heard("posseduti", false);
    let a = king(&l, json!({ "titolo": "Holly", "anno_pubblicazione": 2023 }));
    let id = l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2025-03-01" }))["id"].as_i64().unwrap();
    assert_eq!(l.post("/api/releases/check", json!({ "id": id })), json!({ "controllati": 1, "restano": 0, "nuove": 0 }));
    assert!(l.get("/api/releases")["seguiti"][0]["novita"].as_array().unwrap().is_empty());
    // nor what comes in afterwards, by whatever way
    let (l, _) = heard("arrivati", false);
    let a = king(&l, json!({}));
    let id = l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2025-03-01" }))["id"].as_i64().unwrap();
    assert_eq!(l.post("/api/releases/check", json!({ "id": id }))["nuove"], 1);
    let b = l.book(json!({ "titolo": "Holly", "autori": [{ "nome": "King, Stephen" }], "is_desiderata": 1 }));
    let v = l.get("/api/releases");
    assert!(v["nuove"] == 0 && v["seguiti"][0]["novita"] == json!([]), "{v}");
    l.del(&format!("/api/books/{b}"));
    assert_eq!(l.get("/api/releases")["nuove"], 1, "a mistake put in the bin is not in the library");
    // who began to follow later is not told of what came out long before
    let (l, _) = heard("tardi", false);
    let a = king(&l, json!({}));
    let id = l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2026-06-01" }))["id"].as_i64().unwrap();
    assert_eq!(l.post("/api/releases/check", json!({ "id": id }))["nuove"], 0, "the year one began in and the one before: 2024 is not");
    let (l, _) = heard("oggi", false);
    let a = king(&l, json!({}));
    let f = l.post("/api/releases/follow", json!({ "autore_id": a }));
    assert_eq!(f["dal"].as_str().unwrap().len(), 10, "today, when no day is given: {f}");
    assert_eq!(l.no("POST", "/api/releases/follow", json!({ "autore_id": a, "dal": "ieri" })).0, 422);
    assert_eq!(l.no("POST", "/api/releases/follow", json!({ "autore_id": 99999 })).0, 404);
    assert_eq!(l.no("POST", "/api/releases/follow", json!({})).0, 422);
}

#[test]
fn with_a_key_google_books_is_asked_too_and_the_key_stays_in_its_header() {
    let (l, asked) = heard("google", false);
    let a = king(&l, json!({}));
    l.put("/api/settings", json!({ "google_key": "SEGRETA" }));
    let id = l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2025-03-01" }))["id"].as_i64().unwrap();
    assert_eq!(l.post("/api/releases/check", json!({ "id": id }))["nuove"], 2);
    let asked = asked.lock().unwrap();
    assert!(asked.len() == 2 && asked[1].0 == "https://www.googleapis.com/books/v1/volumes?q=inauthor%3A%22Stephen+King%22&orderBy=newest&langRestrict=it&printType=books&maxResults=40" && asked[1].1 == "X-Goog-Api-Key=SEGRETA", "{asked:?}");
    assert!(asked.iter().all(|a| !a.0.contains("SEGRETA")));
    let s = l.get("/api/releases")["seguiti"][0].clone();
    // the edition Open Library has without a language, Google Books has with its day; the one both have is one
    assert_eq!(titles(&s), ["Never Flinch 2025-05-27", "Holly 2024"]);
    let n = &s["novita"][0];
    assert!(n["fonte"] == "Google Books" && n["isbn"] == "9788820082079" && n["indirizzo"].as_str().unwrap().starts_with("https://books.google.com/"), "{n}");
    assert_eq!(s["esito"]["fonti"], json!([{ "nome": "Open Library", "stato": "ok" }, { "nome": "Google Books", "stato": "ok" }]));
    assert!(!l.get("/api/releases").to_string().contains("SEGRETA"));
}

#[test]
fn a_catalogue_turned_off_or_out_of_reach_is_said_and_tried_again() {
    let (l, asked) = heard("spenti", false);
    let a = king(&l, json!({}));
    l.put("/api/settings", json!({ "servizi_spenti": "openlibrary,google" }));
    let id = l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2025-03-01" }))["id"].as_i64().unwrap();
    assert_eq!(l.post("/api/releases/check", json!({ "id": id })), json!({ "controllati": 1, "restano": 0, "nuove": 0 }));
    assert!(asked.lock().unwrap().is_empty());
    let s = l.get("/api/releases")["seguiti"][0].clone();
    assert!(s["esito"]["fonti"] == json!([{ "nome": "Open Library", "stato": "spenta" }, { "nome": "Google Books", "stato": "spenta" }]) && s["controllato_il"].is_null(), "{s}");
    // no network: nothing is lost, and it is not taken for an answer
    let (l, asked) = heard("giu", true);
    let a = king(&l, json!({}));
    let id = l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2025-03-01" }))["id"].as_i64().unwrap();
    assert_eq!(l.post("/api/releases/check", json!({ "id": id })), json!({ "controllati": 1, "restano": 0, "nuove": 0 }));
    let s = l.get("/api/releases")["seguiti"][0].clone();
    assert!(s["esito"]["fonti"][0] == json!({ "nome": "Open Library", "stato": "errore" }) && s["controllato_il"].is_null(), "{s}");
    assert_eq!(asked.lock().unwrap().len(), 1);
    // by itself it is tried again after an hour, not at every turn of the clock
    assert_eq!(l.post("/api/releases/due", Value::Null), json!({ "controllati": 0, "restano": 0, "nuove": 0 }));
    sql(&l, "UPDATE osservati SET provato_il = datetime('now', '-61 minutes')");
    assert_eq!(l.post("/api/releases/due", Value::Null)["controllati"], 1);
    assert_eq!(asked.lock().unwrap().len(), 2);
}

#[test]
fn once_a_week_by_itself_a_few_at_a_time_unless_turned_off() {
    let (l, asked) = heard("settimana", false);
    let a = king(&l, json!({}));
    let mut ids = vec![l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2025-03-01" }))["id"].as_i64().unwrap()];
    for n in ["Italo Calvino", "Elsa Morante", "Primo Levi", "Natalia Ginzburg"] {
        let b = l.book(json!({ "titolo": format!("Un libro di {n}"), "autori": [{ "nome": n }], "lingua": "Italiano" }));
        let a = l.get(&format!("/api/books/{b}"))["autori"][0]["id"].clone();
        ids.push(l.post("/api/releases/follow", json!({ "autore_id": a }))["id"].as_i64().unwrap());
    }
    // turned off, it waits to be asked
    l.put("/api/settings", json!({ "novita_automatiche": "0" }));
    assert_eq!(l.post("/api/releases/due", Value::Null), json!({ "spento": true, "controllati": 0, "restano": 0, "nuove": 0 }));
    assert!(asked.lock().unwrap().is_empty() && l.get("/api/releases")["automatico"] == false);
    assert_eq!(l.no("PUT", "/api/settings", json!({ "novita_automatiche": "forse" })).0, 422);
    l.put("/api/settings", json!({ "novita_automatiche": "1" }));
    // three at a turn, the ones that waited longest first
    let r = l.post("/api/releases/due", Value::Null);
    assert_eq!(r, json!({ "controllati": 3, "restano": 2, "nuove": 1 }));
    assert_eq!(l.post("/api/releases/due", Value::Null), json!({ "controllati": 2, "restano": 0, "nuove": 0 }));
    assert_eq!(l.post("/api/releases/due", Value::Null), json!({ "controllati": 0, "restano": 0, "nuove": 0 }));
    assert_eq!(asked.lock().unwrap().len(), 5);
    // six days later nothing; on the seventh, again
    sql(&l, "UPDATE osservati SET controllato_il = datetime('now', '-6 days'), provato_il = datetime('now', '-6 days')");
    assert_eq!(l.post("/api/releases/due", Value::Null)["controllati"], 0);
    sql(&l, &format!("UPDATE osservati SET controllato_il = datetime('now', '-8 days'), provato_il = datetime('now', '-8 days') WHERE id = {}", ids[2]));
    assert_eq!(l.post("/api/releases/due", Value::Null), json!({ "controllati": 1, "restano": 0, "nuove": 0 }));
    // asked by hand, all of them are asked now: a few at each call, until none is left
    let r = l.post("/api/releases/check", json!({}));
    assert_eq!((r["controllati"].as_i64(), r["restano"].as_i64()), (Some(3), Some(1)), "the one asked a moment ago is not asked again: {r}");
    assert_eq!(l.post("/api/releases/check", json!({}))["restano"], 0);
    assert_eq!(l.post("/api/releases/check", json!({})), json!({ "controllati": 0, "restano": 0, "nuove": 0 }));
    assert_eq!(l.no("POST", "/api/releases/check", json!({ "id": 99999 })).0, 404);
}

#[test]
fn seen_ignored_or_wished_for() {
    let (l, _) = heard("stati", false);
    let a = king(&l, json!({}));
    let id = l.post("/api/releases/follow", json!({ "autore_id": a, "dal": "2025-03-01", "lingue": "Italiano, English" }))["id"].as_i64().unwrap();
    l.post("/api/releases/check", json!({ "id": id }));
    let all = l.get("/api/releases")["seguiti"][0]["novita"].clone();
    let of = |t: &str| all.as_array().unwrap().iter().find(|x| x["titolo"] == t).unwrap()["id"].as_i64().unwrap();
    let (holly, pupil, talisman) = (of("Holly"), of("Apt Pupil"), of("Talisman"));
    // «Già visto»: it stays in the list, and is no longer counted
    assert_eq!(l.put(&format!("/api/releases/{pupil}"), json!({ "stato": "vista" }))["stato"], "vista");
    // «Ignora»: it is not counted and not found again; it stays in the list, said as ignored, to be brought back
    l.put(&format!("/api/releases/{talisman}"), json!({ "stato": "ignorata" }));
    let v = l.get("/api/releases");
    let s = &v["seguiti"][0];
    let states = |s: &Value, what: &str| s["novita"].as_array().unwrap().iter().filter(|n| n["stato"] == what).count();
    assert!(v["nuove"] == 17 && s["nuove"] == 17 && (states(s, "nuova"), states(s, "vista"), states(s, "ignorata")) == (17, 1, 1), "{v}");
    assert_eq!(l.post("/api/releases/check", json!({ "id": id }))["nuove"], 0);
    assert_eq!(l.get("/api/releases")["seguiti"][0]["novita"].as_array().unwrap().len(), 19);
    assert_eq!(l.no("PUT", &format!("/api/releases/{pupil}"), json!({ "stato": "boh" })).0, 422);
    assert_eq!(l.no("PUT", "/api/releases/99999", json!({ "stato": "vista" })).0, 404);
    // «Aggiungi ai desideri»: a wish with what is known, which the catalogues can complete by its code
    let w = l.post(&format!("/api/releases/{holly}/wish"), Value::Null);
    let b = l.get(&format!("/api/books/{}", w["libro"]));
    assert!(w["isbn"] == true && b["is_desiderata"] == 1 && b["titolo"] == "Holly" && b["autori"][0]["nome"] == "Stephen King" && b["isbn13"] == "9788855442954" && b["anno_pubblicazione"] == 2024 && b["lingua"] == "Italiano", "{b}");
    let v = l.get("/api/releases");
    let n = v["seguiti"][0]["novita"].as_array().unwrap().iter().find(|x| x["id"] == holly).unwrap().clone();
    assert!(n["stato"] == "desiderata" && n["libro_id"] == w["libro"] && v["nuove"] == 16, "{n}");
    // asked twice, it is one wish
    assert_eq!(l.post(&format!("/api/releases/{holly}/wish"), Value::Null)["libro"], w["libro"]);
    // the wish thrown away, the novelty is a novelty again
    l.del(&format!("/api/books/{}", w["libro"]));
    assert_eq!(l.get("/api/releases")["nuove"], 17);
    // «Non seguire più» takes with it what was found, and says what it takes to follow again from the same day
    let was = l.del(&format!("/api/releases/follow/{id}"));
    assert_eq!(was, json!({ "autore_id": a, "collana_id": null, "dal": "2025-03-01", "lingue": "Italiano, English" }));
    assert!(l.get("/api/releases")["seguiti"] == json!([]) && l.get("/api/releases/count") == json!({ "nuove": 0, "seguiti": 0 }));
    let again = l.post("/api/releases/follow", was);
    assert!(again["dal"] == "2025-03-01" && again["lingue"] == json!(["Italiano", "English"]) && again["lingue_scelte"] == true, "{again}");
    l.del(&format!("/api/releases/follow/{}", again["id"]));
    assert_eq!(l.no("DELETE", &format!("/api/releases/follow/{}", again["id"]), Value::Null).0, 404);
}

#[test]
fn a_series_says_what_its_index_did_not_have_before() {
    let (l, asked) = heard("collana", false);
    let b = l.book(json!({ "titolo": "Il barone rampante", "collana": "I nostri antenati", "numero_serie": "2", "autori": [{ "nome": "Italo Calvino" }], "lingua": "Italiano" }));
    let s = l.get(&format!("/api/books/{b}"))["collana_id"].as_i64().unwrap();
    let f = l.post("/api/releases/follow", json!({ "collana_id": s }));
    let id = f["id"].as_i64().unwrap();
    assert!(f["tipo"] == "collana" && f["nome"] == "I nostri antenati" && f["collana_id"] == s, "{f}");
    assert_eq!(l.get(&format!("/api/releases/follow?collana={s}"))["id"], id);
    // what the index has on the day one begins to follow is what is missing, not what is new
    assert_eq!(l.post("/api/releases/check", json!({ "id": id })), json!({ "controllati": 1, "restano": 0, "nuove": 0 }));
    assert!(asked.lock().unwrap().iter().any(|a| a.0.contains("wikidata.org")));
    let x = l.get("/api/releases")["seguiti"][0].clone();
    assert!(x["esito"]["fonti"] == json!([{ "nome": "Wikidata", "stato": "ok" }]) && x["novita"] == json!([]), "{x}");
    // as if the third had been added to the index since then
    sql(&l, "UPDATE osservati SET noti = '[1,2]'");
    assert_eq!(l.post("/api/releases/check", json!({ "id": id }))["nuove"], 1);
    let n = l.get("/api/releases")["seguiti"][0]["novita"][0].clone();
    assert!(n["titolo"] == "Il cavaliere inesistente" && n["numero"] == "3" && n["data"].is_null() && n["autori"] == "Italo Calvino" && n["fonte"] == "Wikidata" && n["indirizzo"].as_str().unwrap().starts_with("https://www.wikidata.org/wiki/Q"), "{n}");
    // wished for, it takes its place in the series
    let w = l.post(&format!("/api/releases/{}/wish", n["id"]), Value::Null);
    let book = l.get(&format!("/api/books/{}", w["libro"]));
    assert!(w["isbn"] == false && book["collana_id"] == s && book["numero_serie"] == "3" && book["is_desiderata"] == 1 && book["autori"][0]["nome"] == "Italo Calvino", "{book}");
    // a volume one already has, in the series or out of it, is not new
    sql(&l, "DELETE FROM novita; UPDATE osservati SET noti = '[2]'");
    l.del(&format!("/api/books/{}", w["libro"]));
    l.book(json!({ "titolo": "Il cavaliere inesistente", "autori": [{ "nome": "Calvino, Italo" }] }));
    l.book(json!({ "titolo": "Il visconte dimezzato", "collana": "I nostri antenati", "numero_serie": "1" }));
    assert_eq!(l.post("/api/releases/check", json!({ "id": id }))["nuove"], 0);
    assert_eq!(l.get("/api/releases")["seguiti"][0]["esito"]["fonti"], json!([{ "nome": "Wikidata", "stato": "ok" }]), "the index was read, and had nothing one does not have");
    // an index that does not agree with the volumes one has is not trusted: it is chosen on the page of the series
    l.book(json!({ "titolo": "Tutt’altro", "collana": "I nostri antenati", "numero_serie": "3" }));
    sql(&l, "UPDATE osservati SET noti = '[1]'");
    assert_eq!(l.post("/api/releases/check", json!({ "id": id }))["nuove"], 0);
    let x = l.get("/api/releases")["seguiti"][0].clone();
    assert!(x["esito"]["fonti"][0] == json!({ "nome": "Wikidata", "stato": "da_scegliere" }) && x["controllato_il"].is_string(), "{x}");
    // without an index, it is said
    let c = l.book(json!({ "titolo": "Primo", "collana": "Una collana che nessuno conosce", "numero_serie": "1" }));
    let s2 = l.get(&format!("/api/books/{c}"))["collana_id"].clone();
    let id2 = l.post("/api/releases/follow", json!({ "collana_id": s2 }))["id"].as_i64().unwrap();
    l.post("/api/releases/check", json!({ "id": id2 }));
    let x = l.get("/api/releases")["seguiti"].as_array().unwrap().iter().find(|x| x["id"] == id2).unwrap().clone();
    assert!(x["esito"]["fonti"] == json!([{ "nome": "Wikidata", "stato": "nessun_indice" }, { "nome": "Open Library", "stato": "nessun_indice" }]) && x["controllato_il"].is_string(), "{x}");
}

#[test]
fn who_is_followed_stays_followed_when_two_names_become_one() {
    let (l, _) = heard("unione", false);
    let a = king(&l, json!({}));
    let b = l.book(json!({ "titolo": "Carrie", "autori": [{ "nome": "Stephen Edwin King" }] }));
    let other = l.get(&format!("/api/books/{b}"))["autori"][0]["id"].as_i64().unwrap();
    let id = l.post("/api/releases/follow", json!({ "autore_id": other }))["id"].as_i64().unwrap();
    l.post("/api/authors/merge", json!({ "tieni": a, "altri": [other] }));
    let v = l.get("/api/releases");
    assert!(v["seguiti"][0]["id"] == id && v["seguiti"][0]["autore_id"] == a && v["seguiti"][0]["nome"] == "Stephen King", "{v}");
}
