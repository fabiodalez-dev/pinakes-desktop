//! A library of Calibre that comes in, and stays as it was.
mod common;
use common::*;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn jpeg() -> Vec<u8> { let mut v = std::io::Cursor::new(vec![]); image::DynamicImage::new_rgb8(40, 60).write_to(&mut v, image::ImageFormat::Jpeg).unwrap(); v.into_inner() }
/// Three books as Calibre keeps them, with a cover, four files and the columns somebody made.
fn shelf(at: &Path) -> PathBuf {
    let r = at.join("Biblioteca di Calibre");
    let put = |dir: &str, n: &str, from: &str| { std::fs::create_dir_all(r.join(dir)).unwrap(); std::fs::copy(fixtures().join(from), r.join(dir).join(n)).unwrap(); };
    put("Carlo Collodi/Pinocchio (1)", "Pinocchio - Carlo Collodi.epub", "pinocchio.epub");
    put("Carlo Collodi/Pinocchio (1)", "Pinocchio - Carlo Collodi.pdf", "dante.pdf");
    put("Italo Svevo/La coscienza di Zeno (2)", "La coscienza di Zeno - Italo Svevo.m4b", "zeno.m4b");
    std::fs::write(r.join("Carlo Collodi/Pinocchio (1)/cover.jpg"), jpeg()).unwrap();
    std::fs::write(at.join("segreto.epub"), std::fs::read(fixtures().join("pinocchio.epub")).unwrap()).unwrap();
    let c = Connection::open(r.join("metadata.db")).unwrap();
    c.execute_batch(r#"
        CREATE TABLE books (id INTEGER PRIMARY KEY, title TEXT, sort TEXT, timestamp TIMESTAMP, pubdate TIMESTAMP, series_index REAL, author_sort TEXT, path TEXT, uuid TEXT, has_cover BOOL);
        CREATE TABLE authors (id INTEGER PRIMARY KEY, name TEXT); CREATE TABLE books_authors_link (id INTEGER PRIMARY KEY, book INTEGER, author INTEGER);
        CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT); CREATE TABLE books_tags_link (id INTEGER PRIMARY KEY, book INTEGER, tag INTEGER);
        CREATE TABLE series (id INTEGER PRIMARY KEY, name TEXT); CREATE TABLE books_series_link (id INTEGER PRIMARY KEY, book INTEGER, series INTEGER);
        CREATE TABLE publishers (id INTEGER PRIMARY KEY, name TEXT); CREATE TABLE books_publishers_link (id INTEGER PRIMARY KEY, book INTEGER, publisher INTEGER);
        CREATE TABLE ratings (id INTEGER PRIMARY KEY, rating INTEGER); CREATE TABLE books_ratings_link (id INTEGER PRIMARY KEY, book INTEGER, rating INTEGER);
        CREATE TABLE languages (id INTEGER PRIMARY KEY, lang_code TEXT); CREATE TABLE books_languages_link (id INTEGER PRIMARY KEY, book INTEGER, lang_code INTEGER);
        CREATE TABLE comments (id INTEGER PRIMARY KEY, book INTEGER, text TEXT); CREATE TABLE identifiers (id INTEGER PRIMARY KEY, book INTEGER, type TEXT, val TEXT);
        CREATE TABLE data (id INTEGER PRIMARY KEY, book INTEGER, format TEXT, uncompressed_size INTEGER, name TEXT);
        CREATE TABLE custom_columns (id INTEGER PRIMARY KEY, label TEXT, name TEXT, datatype TEXT, mark_for_delete BOOL, display TEXT, is_multiple BOOL, normalized BOOL);
        CREATE TABLE custom_column_1 (id INTEGER PRIMARY KEY, value TEXT); CREATE TABLE books_custom_column_1_link (id INTEGER PRIMARY KEY, book INTEGER, value INTEGER);
        CREATE TABLE custom_column_2 (id INTEGER PRIMARY KEY, book INTEGER, value BOOL); CREATE TABLE custom_column_4 (id INTEGER PRIMARY KEY, book INTEGER, value TIMESTAMP);
        CREATE TABLE custom_column_3 (id INTEGER PRIMARY KEY, value TEXT); CREATE TABLE books_custom_column_3_link (id INTEGER PRIMARY KEY, book INTEGER, value INTEGER);
        INSERT INTO books VALUES (1, 'Pinocchio', '', '2020-01-01', '1883-02-01 00:00:00+00:00', 2.0, '', 'Carlo Collodi/Pinocchio (1)', '', 1),
            (2, 'La coscienza di Zeno', '', '2020-01-01', '0101-01-01 00:00:00+00:00', 1.0, '', 'Italo Svevo/La coscienza di Zeno (2)', '', 0), (3, 'Furbo', '', '2020-01-01', '2001-01-01', 1.0, '', '..', '', 0);
        INSERT INTO authors VALUES (1, 'Carlo Collodi'), (2, 'Italo Svevo'), (3, 'Mazzanti| Enrico'); INSERT INTO books_authors_link (book, author) VALUES (1, 1), (1, 3), (2, 2);
        INSERT INTO tags VALUES (1, 'Ragazzi'), (2, 'Classici'); INSERT INTO books_tags_link (book, tag) VALUES (1, 1), (1, 2);
        INSERT INTO series VALUES (1, 'Classici per ragazzi'); INSERT INTO books_series_link (book, series) VALUES (1, 1);
        INSERT INTO publishers VALUES (1, 'Paggi'); INSERT INTO books_publishers_link (book, publisher) VALUES (1, 1);
        INSERT INTO ratings VALUES (1, 9); INSERT INTO books_ratings_link (book, rating) VALUES (1, 1);
        INSERT INTO languages VALUES (1, 'ita'); INSERT INTO books_languages_link (book, lang_code) VALUES (1, 1);
        INSERT INTO comments VALUES (1, 1, '<p>Un <b>burattino</b></p>'); INSERT INTO identifiers (book, type, val) VALUES (1, 'isbn', '9788804668237'), (1, 'goodreads', '12345'), (1, 'mobi-asin', 'B00');
        INSERT INTO data (book, format, name) VALUES (1, 'EPUB', 'Pinocchio - Carlo Collodi'), (1, 'PDF', 'Pinocchio - Carlo Collodi'), (1, 'DOCX', 'x'), (1, 'ORIGINAL_EPUB', 'x'), (2, 'M4B', 'La coscienza di Zeno - Italo Svevo'), (3, 'EPUB', 'segreto');
        INSERT INTO custom_columns VALUES (1, 'umore', 'Umore', 'enumeration', 0, '{"enum_values":["Allegro","Triste"]}', 0, 1), (2, 'letto', 'Letto in classe', 'bool', 0, '{}', 0, 0),
            (3, 'luoghi', 'Luoghi', 'text', 0, '{}', 1, 1), (4, 'dato', 'Regalato', 'datetime', 0, '{}', 0, 0), (5, 'calc', 'Calcolata', 'composite', 0, '{}', 0, 0);
        INSERT INTO custom_column_1 VALUES (1, 'Allegro'); INSERT INTO books_custom_column_1_link (book, value) VALUES (1, 1);
        INSERT INTO custom_column_2 (book, value) VALUES (1, 1); INSERT INTO custom_column_3 VALUES (1, 'Collodi'), (2, 'Firenze'); INSERT INTO books_custom_column_3_link (book, value) VALUES (1, 1), (1, 2);
        INSERT INTO custom_column_4 (book, value) VALUES (1, '2019-05-04 22:00:00+00:00');
    "#).unwrap();
    r
}
/// Everything in the folder, by name and content.
fn all(at: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut v = vec![];
    for f in std::fs::read_dir(at).unwrap().flatten() { if f.path().is_dir() { v.extend(all(&f.path())); } else { v.push((f.path(), std::fs::read(f.path()).unwrap())); } }
    v.sort();
    v
}
fn bring(l: &Lib, at: &Path, with: &str) -> Value {
    let s = l.post("/api/import/calibre/look", json!({ "cartella": at }));
    let cols: Vec<Value> = s["colonne"].as_array().unwrap().iter().map(|c| c["id"].clone()).collect();
    // Follow the same cursor as the importer, even on a slow disk.
    let mut total = json!({ "da": 0, "errori": [] });
    loop {
        let page = l.post("/api/import/calibre", json!({ "cartella": at, "arrivo": s["arrivo"], "file": with, "colonne": cols, "da": total["da"] }));
        for key in ["nuovi", "completati", "uguali", "file"] {
            total[key] = json!(total[key].as_u64().unwrap_or(0) + page[key].as_u64().unwrap());
        }
        total["errori"].as_array_mut().unwrap().extend_from_slice(page["errori"].as_array().unwrap());
        if page["finito"] == true {
            total["finito"] = page["finito"].clone();
            return total;
        }
        assert!(page["da"].as_i64().unwrap() > total["da"].as_i64().unwrap(), "{page}");
        total["da"] = page["da"].clone();
    }
}
fn called(l: &Lib, title: &str) -> Value { let v = l.get("/api/books?per=100"); let i = v["items"].as_array().unwrap().iter().find(|b| b["titolo"] == title).unwrap()["id"].clone(); l.get(&format!("/api/books/{i}")) }

#[test]
fn a_library_comes_in_whole_and_is_not_touched() {
    let l = lib();
    let at = shelf(&l.1);
    let before = all(&at);
    let s = l.post("/api/import/calibre/look", json!({ "cartella": at }));
    assert_eq!((&s["libri"], &s["nuovi"], &s["file"], &s["mancanti"], &s["altri"]), (&json!(3), &json!(3), &json!(3), &json!(1), &json!({ "DOCX": 1 })));
    assert_eq!(s["colonne"].as_array().unwrap().iter().map(|c| c["tipo"].as_str().unwrap()).collect::<Vec<_>>(), ["scelta", "si_no", "testo", "data"], "what Calibre works out by itself is not here");
    let r = bring(&l, &at, "copia");
    assert_eq!((&r["nuovi"], &r["file"], &r["finito"]), (&json!(3), &json!(3), &json!(true)));
    // the one whose path leads out of the library is said, and its file stays out
    assert!(r["errori"].as_array().unwrap().len() == 1 && r["errori"][0]["titolo"] == "Furbo (EPUB)" && called(&l, "Furbo")["digitali"] == json!([]), "{r}");
    let b = called(&l, "Pinocchio");
    assert_eq!((&b["collana"], &b["numero_serie"], &b["rating"], &b["lingua"], &b["anno_pubblicazione"], &b["isbn13"]), (&json!("Classici per ragazzi"), &json!("2"), &json!(4.5), &json!("Italiano"), &json!(1883), &json!("9788804668237")));
    assert!(b["autori"].as_array().unwrap().len() == 2 && b["editori"][0]["nome"] == "Paggi" && b["descrizione"] == "Un burattino" && b["identificatori"]["goodreads"] == "12345" && b["copertina"].is_string(), "{b}");
    assert_eq!(b["tag"].as_array().unwrap().len(), 2);
    assert_eq!(b["digitali"].as_array().unwrap().iter().map(|f| f["collegato"].clone()).collect::<Vec<_>>(), [0, 0]);
    let own: Vec<(Value, Value)> = l.get("/api/fields")["items"].as_array().unwrap().iter().map(|f| (f["nome"].clone(), b["campi"][f["id"].to_string()].clone())).collect();
    assert_eq!(json!(own), json!([["Umore", "Allegro"], ["Letto in classe", 1], ["Luoghi", "Collodi, Firenze"], ["Regalato", "2019-05-04"]]));
    let z = called(&l, "La coscienza di Zeno");
    assert!(z["tipo_media"] == "audiolibro" && z["anno_pubblicazione"].is_null(), "the year 101 is no year");
    assert_eq!(all(&at), before, "not a file more, and none changed");
    // once more: there is nothing to add
    let r = bring(&l, &at, "copia");
    assert_eq!((&r["nuovi"], &r["completati"], &r["uguali"], &r["file"]), (&json!(0), &json!(0), &json!(3), &json!(0)), "{r}");
    assert_eq!(l.get("/api/fields")["items"].as_array().unwrap().len(), 4);
}

#[test]
fn what_is_here_is_only_filled_where_it_is_empty() {
    let l = lib();
    let at = shelf(&l.1);
    let b = l.book(json!({ "titolo": "Pinocchio", "autori": [{ "nome": "Collodi, Carlo", "ruolo": "principale" }], "collana": "La mia collana", "rating": 3, "tag": ["ragazzi"] }));
    // a field with the same name and another meaning stays what it is
    l.post("/api/fields", json!({ "nome": "Umore", "tipo": "numero" }));
    let r = bring(&l, &at, "collega");
    assert_eq!((&r["nuovi"], &r["completati"]), (&json!(2), &json!(1)));
    let v = l.get(&format!("/api/books/{b}"));
    assert_eq!((&v["collana"], &v["numero_serie"], &v["rating"], &v["editori"][0]["nome"]), (&json!("La mia collana"), &Value::Null, &json!(3), &json!("Paggi")));
    assert!(v["autori"].as_array().unwrap().len() == 1 && v["tag"].as_array().unwrap().len() == 2 && v["digitali"].as_array().unwrap().iter().all(|f| f["collegato"] == 1), "{v}");
    assert!(l.get("/api/fields")["items"].as_array().unwrap().iter().any(|f| f["nome"] == "Umore (Calibre)" && f["tipo"] == "scelta"));
}

#[test]
fn a_folder_that_is_no_library_says_so() {
    let l = lib();
    let go = |p: &Path| l.send("/api/import/calibre/look", json!({ "cartella": p }).to_string().as_bytes());
    assert_eq!(go(&l.1).0, 404);
    let odd = l.1.join("strana");
    std::fs::create_dir(&odd).unwrap();
    std::fs::write(odd.join("metadata.db"), "non un database, ma parole").unwrap();
    assert_eq!(go(&odd).0, 422);
    // a question made to look like a table could go on for ever
    std::fs::remove_file(odd.join("metadata.db")).unwrap();
    Connection::open(odd.join("metadata.db")).unwrap().execute_batch("CREATE TABLE authors (id); CREATE TABLE books_authors_link (id); CREATE TABLE data (id); CREATE VIEW books AS WITH RECURSIVE n(id) AS (SELECT 1 UNION ALL SELECT id + 1 FROM n) SELECT id FROM n;").unwrap();
    assert_eq!(go(&odd).0, 404);
    let at = shelf(&l.1);
    std::fs::write(at.join("metadata.db-journal"), "si sta scrivendo").unwrap();
    assert_eq!(go(&at).0, 409);
    assert!(std::fs::read_dir(l.1.join("digitali")).unwrap().next().is_none(), "nothing is left of them");
}
