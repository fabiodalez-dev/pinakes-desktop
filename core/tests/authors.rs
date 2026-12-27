//! An author asked of Wikidata, Wikipedia and Commons. The answers are made up in the shape of the real ones.
mod common;
use common::*;
use serde_json::{json, Value};

fn eco(l: &Lib) -> i64 {
    l.book(json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }] }));
    l.get("/api/authors?q=eco")["items"][0]["id"].as_i64().unwrap()
}
/// Takes all that was found, as the page does when everything is accepted.
fn fill(l: &Lib, id: i64) -> Value { let v = l.get(&format!("/api/authors/{id}/people/Q12807")); l.put(&format!("/api/authors/{id}"), v) }
fn picture(l: &Lib, a: &Value) -> Vec<u8> { let n = a["ritratto"].as_str().unwrap(); l.file(&format!("/api/covers/{}?v={n}", n.split('-').next().unwrap())) }

#[test]
fn the_people_with_a_name_are_told_apart_and_only_looking_changes_nothing() {
    let l = lib();
    let id = eco(&l);
    let r = l.get(&format!("/api/authors/{id}/people"));
    assert_eq!(r["items"], json!([{ "id": "Q12807", "nome": "Umberto Eco", "descrizione": "semiologo, filosofo e scrittore (1932–2016)" }, { "id": "Q2143481", "nome": "Umberto Eco", "descrizione": "German writer" }]));
    let v = l.get(&format!("/api/authors/{id}/people/Q12807"));
    assert_eq!((&v["data_nascita"], &v["data_morte"], &v["nazionalita"], &v["sito_web"]), (&json!("1932-01-05"), &json!("2016-02-19"), &json!("Italia"), &json!("http://umbertoeco.it")));
    assert_eq!((&v["biografia_fonte"], &v["biografia_licenza"]), (&json!("https://it.wikipedia.org/wiki/Umberto_Eco"), &json!("CC BY-SA 4.0")));
    assert_eq!((&v["ritratto_licenza"], &v["ritratto_autore"], &v["ritratto_fonte"]), (&json!("CC BY-SA 3.0"), &json!("Anna Prova"), &json!("https://commons.wikimedia.org/wiki/File:Umberto_Eco_prova.jpg")));
    let a = l.get(&format!("/api/authors/{id}"));
    assert!(["biografia", "ritratto", "data_nascita", "wikidata"].iter().all(|k| a[k].is_null()));
    let other = l.post("/api/authors", json!({ "nome": "Nome Vero", "pseudonimo": "Umberto Eco" }))["id"].clone();
    assert_eq!(l.get(&format!("/api/authors/{other}/people"))["items"].as_array().unwrap().len(), 2);
    assert_eq!(l.no("GET", &format!("/api/authors/{id}/people/Q1%26x"), Value::Null).0, 404);
}

#[test]
fn a_portrait_is_kept_with_where_it_comes_from_and_goes_with_it() {
    let l = lib();
    let id = eco(&l);
    let a = fill(&l, id);
    assert!(a["biografia"].as_str().unwrap().starts_with("Testo di prova") && !picture(&l, &a).is_empty());
    let file = l.1.join("copertine").join(a["ritratto"].as_str().unwrap());
    assert!(file.exists());
    // one's own words stay under the text they began from; an empty text has no source
    assert_eq!(l.put(&format!("/api/authors/{id}"), json!({ "biografia": "Riscritta" }))["biografia_licenza"], "CC BY-SA 4.0");
    let a = l.put(&format!("/api/authors/{id}"), json!({ "biografia": "", "ritratto": "" }));
    for k in ["biografia_fonte", "biografia_licenza", "ritratto", "ritratto_fonte", "ritratto_licenza", "ritratto_autore"] { assert!(a[k].is_null(), "{k}"); }
    assert!(!file.exists());
    // the name of a file is not something to choose, and a picture that does not come changes nothing
    assert_eq!(l.no("PUT", &format!("/api/authors/{id}"), json!({ "ritratto": "../biblioteca.db" })).0, 422);
    assert_eq!(l.no("PUT", &format!("/api/authors/{id}"), json!({ "ritratto": "1-2.jpg" })).0, 422);
    assert_eq!(l.no("PUT", &format!("/api/authors/{id}"), json!({ "ritratto_url": "https://example.org/x.jpg", "pseudonimo": "Dedalus" })).0, 422);
    assert!(l.get(&format!("/api/authors/{id}"))["pseudonimo"].is_null());
}

#[test]
fn it_survives_a_backup_and_a_merge() {
    let l = lib();
    let id = eco(&l);
    let a = fill(&l, id);
    let zip = l.file("/api/backup");
    let new = lib();
    assert_eq!(new.send("/api/restore", &zip).0, 200);
    let b = new.get(&format!("/api/authors/{id}"));
    assert_eq!((&b["ritratto"], &b["ritratto_autore"]), (&a["ritratto"], &json!("Anna Prova")));
    assert_eq!(picture(&new, &b), picture(&l, &a));
    // what was written by hand keeps being mine: only the picture comes from the other one
    let other = l.post("/api/authors", json!({ "nome": "U. Eco", "biografia": "Scritta da me" }))["id"].as_i64().unwrap();
    let m = l.post("/api/authors/merge", json!({ "tieni": other, "altri": [id] }));
    assert_eq!((&m["biografia"], &m["biografia_fonte"], &m["ritratto"], &m["ritratto_licenza"], &m["data_nascita"]), (&json!("Scritta da me"), &Value::Null, &a["ritratto"], &json!("CC BY-SA 3.0"), &json!("1932-01-05")));
    assert_eq!(picture(&l, &m), picture(&new, &b));
    // and another change does not lose the picture that has the name of the author who is gone
    assert_eq!(l.put(&format!("/api/authors/{other}"), json!({ "pseudonimo": "Dedalus" }))["ritratto"], a["ritratto"]);
}

#[test]
fn local_author_and_publisher_images_survive_restore_and_reject_bad_replacements() {
    let l = lib();
    let author = eco(&l);
    fill(&l, author);
    let publisher = l.post("/api/publishers", json!({ "nome": "Casa" }))["id"].as_i64().unwrap();
    let png = include_bytes!("../../ui/icon.png");
    for (kind, id, key) in [("authors", author, "ritratto"), ("publishers", publisher, "logo")] {
        let path = format!("/api/{kind}/{id}");
        let url = format!("{path}/photo");
        let (status, record) = l.send(&url, png);
        assert_eq!(status, 200, "{record}");
        assert!(record["ritratto_fonte"].is_null());
        let name = record[key].as_str().unwrap();
        let image = format!("/api/covers/{}?v={name}", name.split('-').next().unwrap());
        let bytes = l.file(&image);
        assert!(!bytes.is_empty());
        if kind == "publishers" { assert!(bytes.starts_with(b"\x89PNG")); }
        assert_eq!(l.send(&url, b"not a photo").0, 422);
        assert_eq!(l.get(&path)[key], name);
        let other = lib();
        assert_eq!(other.send("/api/restore", &l.file("/api/backup")).0, 200);
        assert_eq!(other.file(&image), bytes);
        assert_eq!(other.get(&path)[key], name);
    }
}
