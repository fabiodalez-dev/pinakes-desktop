//! Files one reads or listens to, beside the item they are of.
mod common;
use common::*;
use pinakes_core::{digital, exchange, Req, Reply};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn fix(n: &str) -> PathBuf { fixtures().join(n) }
/// Sends a file as the page does: in pieces, then with its item.
fn arrive(l: &Lib, bytes: &[u8]) -> Value {
    let t = l.post("/api/digital/arrivals", Value::Null)["id"].clone();
    let mut at = 0;
    for p in bytes.chunks(1000) { assert_eq!(l.send(&format!("/api/digital/arrivals/{}?da={at}", t.as_str().unwrap()), p).0, 200); at += p.len(); }
    t
}
fn put(l: &Lib, book: i64, n: &str) -> Value { l.post("/api/digital", json!({ "libro_id": book, "arrivo": arrive(l, &std::fs::read(fix(n)).unwrap()), "nome": n })) }
fn link(l: &Lib, book: i64, p: &Path) -> Value { l.post("/api/digital", json!({ "libro_id": book, "percorso": p, "collega": true })) }
fn kept(l: &Lib) -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(l.1.join("digitali")).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect(); v.sort(); v }

#[test]
fn a_book_on_the_shelf_has_its_files_too() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Pinocchio", "formato": "Brossura" }));
    for n in ["pinocchio.epub", "dante.pdf", "pascal.mobi", "canne.fb2", "fumetto.cbz"] { put(&l, b, n); }
    let v = l.get(&format!("/api/books/{b}"));
    let f = v["digitali"].as_array().unwrap();
    assert_eq!(f.iter().map(|x| x["formato"].as_str().unwrap()).collect::<Vec<_>>(), ["fb2", "pdf", "cbz", "mobi", "epub"], "in the order of their names");
    assert!(f.iter().all(|x| x["posto"].is_null() && x["protetto"] == 0));
    assert_eq!(v["formato"], "Brossura", "the paper one is still there");
    for x in f { assert_eq!(l.file(&format!("/api/digital/{}/file", x["id"])), std::fs::read(fix(x["nome"].as_str().unwrap())).unwrap()); }
    // nothing is left of the way they came
    assert!(kept(&l).len() == 5 && kept(&l).iter().all(|n| digital::is_file(n)));
    // the ending says what it is, whatever the name
    l.put(&format!("/api/digital/{}", f[4]["id"]), json!({ "nome": "../il mio.exe" }));
    assert_eq!(l.get(&format!("/api/digital/{}", f[4]["id"]))["nome"], "il mio.exe.epub");
}

#[test]
fn a_linked_file_stays_where_it_is() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Dante" }));
    let own = l.1.join("fuori.pdf");
    std::fs::copy(fix("dante.pdf"), &own).unwrap();
    let id = link(&l, b, &own)["id"].clone();
    assert!(kept(&l).is_empty());
    assert_eq!(l.get(&format!("/api/books/{b}"))["digitali"][0]["percorso"], own.to_str().unwrap());
    // brought in, it no longer needs the one outside; let go of, it stays there
    let other = link(&l, b, &own)["id"].clone();
    l.post(&format!("/api/digital/{id}/keep"), Value::Null);
    l.del(&format!("/api/digital/{other}"));
    assert!(own.is_file(), "a file of somebody is never deleted");
    let last = link(&l, b, &own)["id"].clone();
    std::fs::remove_file(&own).unwrap();
    assert_eq!(l.file(&format!("/api/digital/{id}/file")), std::fs::read(fix("dante.pdf")).unwrap());
    assert_eq!(l.no("GET", &format!("/api/digital/{last}/file"), Value::Null).0, 404);
    let f = l.get(&format!("/api/books/{b}"))["digitali"].clone();
    assert_eq!(f.as_array().unwrap().iter().filter(|x| x["manca"] == true).count(), 1, "{f}");
}

#[test]
fn what_is_not_a_book_does_not_come_in() {
    let l = lib();
    let b = l.book(json!({ "titolo": "A" }));
    for (n, x) in [("a.epub", &b"MZ un programma"[..]), ("a.pdf", b"ciao"), ("a.zip", b"PK\x03\x04rotto"), ("vuoto.epub", b"")] {
        assert_eq!(l.no("POST", "/api/digital", json!({ "libro_id": b, "arrivo": arrive(&l, x), "nome": n })).0, 422, "{n}");
    }
    assert!(kept(&l).is_empty(), "what is refused leaves nothing on the disk");
    let t = arrive(&l, b"0123456789");
    let at = |n: &str| l.send(&format!("/api/digital/arrivals/{}?da={n}", t.as_str().unwrap()), b"x").0;
    assert_eq!((at("0"), at("11"), at("boh"), at("10")), (409, 409, 409, 200), "a piece out of its place");
    for p in ["/api/digital/arrivals/../../biblioteca.db", "/api/digital/arrivals/ABC"] { assert_eq!(l.no("DELETE", p, Value::Null).0, 404); }
    for p in ["biblioteca.db", "../x.pdf", ""] { assert_eq!(l.no("POST", "/api/digital", json!({ "libro_id": b, "percorso": p })).0, 404); }
    assert_eq!(l.get(&format!("/api/books/{b}"))["digitali"], json!([]));
}

#[test]
fn a_player_gets_the_part_it_asks_for() {
    for (r, want) in [("bytes=0-", Some((0, 100))), ("bytes=10-19", Some((10, 10))), ("bytes=90-500", Some((90, 10))), ("bytes=-5", Some((95, 5))), ("bytes=-500", Some((0, 100))), ("bytes=100-", None), ("bytes=5-2", None), ("bytes=-0", None), ("righe=1-2", None), ("bytes=a-b", None), ("bytes=18446744073709551615-", None)] {
        assert_eq!(digital::span(r, 100, u64::MAX), want, "{r}");
    }
    assert_eq!(digital::span("bytes=0-", 0, 9), None);
    assert_eq!(digital::span("bytes=3-", 100, 9), Some((3, 9)));
}

#[test]
fn the_copy_has_the_files_or_says_that_it_has_not() {
    let l = lib();
    let b = l.book(json!({ "titolo": "A" }));
    let id = put(&l, b, "pinocchio.epub")["id"].clone();
    let bytes = std::fs::read(fix("pinocchio.epub")).unwrap();
    assert_eq!(l.get("/api/digital"), json!({ "file": 1, "byte": bytes.len(), "collegati": 0 }));
    // in a folder of its own: the files beside a copy count as part of it
    std::fs::create_dir(l.1.join("altrove")).unwrap();
    let zip = l.1.join("altrove/copia.zip");
    exchange::backup_to(&l.0, &zip).unwrap();
    let new = lib();
    assert_eq!(exchange::restore_file(&new.0, &zip).unwrap()["digitali_mancanti"], 0);
    assert_eq!(new.file(&format!("/api/digital/{id}/file")), bytes);
    // without them the copy is light, and who restores it is told
    l.put("/api/settings", json!({ "copia_digitali": "no" }));
    exchange::backup_to(&l.0, &zip).unwrap();
    let bare = lib();
    assert_eq!(exchange::restore_file(&bare.0, &zip).unwrap()["digitali_mancanti"], 1);
    // the copy of every week keeps one of each beside it
    l.put("/api/settings", json!({ "copia_digitali": "si" }));
    let to = bare.1.join("fuori");
    std::fs::create_dir(&to).unwrap();
    l.put("/api/settings", json!({ "cartella_copie": to }));
    let week = l.post("/api/copies/external", json!({ "ora": true }))["file"].as_str().unwrap().to_string();
    assert_eq!(std::fs::read_dir(to.join("digitali")).unwrap().count(), 1);
    let third = lib();
    assert_eq!(exchange::restore_file(&third.0, Path::new(&week)).unwrap()["digitali_mancanti"], 0);
    assert_eq!(third.file(&format!("/api/digital/{id}/file")), bytes);
}

#[test]
fn a_library_made_by_others_reads_nothing_outside() {
    let l = lib();
    let b = l.book(json!({ "titolo": "A" }));
    put(&l, b, "pinocchio.epub");
    let c = rusqlite::Connection::open(l.1.join("biblioteca.db")).unwrap();
    c.execute("UPDATE digitali SET posto = '../biblioteca.db'", []).unwrap();
    assert_eq!(l.no("GET", "/api/digital/1/file", Value::Null).0, 404);
    let zip = l.file("/api/backup");
    let new = lib();
    assert_eq!(new.send("/api/restore", &zip).0, 200);
    assert_eq!(new.get("/api/books/1")["digitali"], json!([]));
}

#[test]
fn files_follow_their_item() {
    let l = lib();
    let (a, b) = (l.book(json!({ "titolo": "A" })), l.book(json!({ "titolo": "A" })));
    let id = put(&l, b, "pinocchio.epub")["id"].clone();
    let v = l.post("/api/books/merge", json!({ "tieni": a, "altri": [b] }));
    assert_eq!(v["digitali"][0]["id"], id);
    // in the bin nobody reads it; out of the bin it is whole
    l.del(&format!("/api/books/{a}"));
    assert_eq!(l.no("GET", &format!("/api/digital/{id}/file"), Value::Null).0, 404);
    assert_eq!(l.post(&format!("/api/books/{a}/restore"), Value::Null)["digitali"][0]["id"], id);
    // taken off, a copy of the library can still bring it back
    l.del(&format!("/api/digital/{id}"));
    assert_eq!(l.get(&format!("/api/books/{a}"))["digitali"], json!([]));
    let copy = l.get("/api/copies")["items"][0]["nome"].clone();
    l.post("/api/copies/restore", json!({ "nome": copy }));
    assert!(matches!(l.0.handle(Req::new("GET", &format!("/api/digital/{id}/file"), vec![])), Reply::Disk { .. }));
}
