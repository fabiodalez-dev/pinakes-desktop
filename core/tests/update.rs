//! A library written by an older version opens in this one as if it had always been here.
mod common;
use common::*;
use pinakes_core::{scrape::Recorded, App, Reply, Req};
use rusqlite::{types::Value as Sql, Connection};
use serde_json::{json, Value};
use std::{collections::BTreeMap, io::Write, path::Path};

/// Everything a file holds: table, then its rows with the name of each column.
fn all(f: &Path) -> BTreeMap<String, Vec<BTreeMap<String, String>>> {
    let c = Connection::open_with_flags(f, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let names: Vec<String> = c.prepare("SELECT name FROM sqlite_master WHERE type = 'table'").unwrap().query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
    names.into_iter().map(|t| {
        let mut st = c.prepare(&format!("SELECT * FROM {t} ORDER BY 1")).unwrap();
        let cols: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
        let rows = st.query_map([], |r| Ok(cols.iter().enumerate().map(|(i, n)| (n.clone(), format!("{:?}", r.get::<_, Sql>(i).unwrap()))).collect())).unwrap().map(|x| x.unwrap()).collect();
        (t, rows)
    }).collect()
}
fn shape(f: &Path) -> Vec<String> {
    let c = Connection::open_with_flags(f, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let v = c.prepare("SELECT type || name || tbl_name || coalesce(sql, '') FROM sqlite_master ORDER BY 1").unwrap().query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
    v
}
fn old() -> std::path::PathBuf { fixtures().join("library-0.1.7.db") }
/// A folder with the old library in it, opened by this version.
fn opened() -> Lib { opened_from(&old()) }
fn opened_from(f: &Path) -> Lib {
    let l = lib();
    let dir = l.1.with_file_name(format!("{}-vecchia", l.1.file_name().unwrap().to_string_lossy()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(f, dir.join("biblioteca.db")).unwrap();
    Lib(App::with(&dir, Box::new(Recorded(fixtures()))).unwrap(), dir)
}

#[test]
fn a_library_of_0_1_7_becomes_letter_by_letter_a_new_one() {
    let (l, new) = (opened(), lib());
    let live = l.1.join("biblioteca.db");
    assert_eq!(shape(&live), shape(&new.1.join("biblioteca.db")), "an updated library and a new one cannot be told apart");
    let (was, is) = (all(&old()), all(&live));
    for (t, rows) in &was {
        assert_eq!(rows.len(), is[t].len(), "{t}");
        for (a, b) in rows.iter().zip(&is[t]) {
            for (k, v) in a { assert_eq!(Some(v), b.get(k), "{t}.{k}"); }
        }
    }
    // the reading already noted opens the diary
    let r = &is["letture"];
    assert!(r.len() == 1 && r[0]["libro_id"] == "Integer(1)" && r[0]["inizio"].contains("2025-01-02") && r[0]["fine"].contains("2025-02-14") && r[0]["voto"] == "Integer(5)", "{r:?}");
    // the library as it was stays among the copies, still of its own version
    let c = l.get("/api/copies")["items"].clone();
    assert_eq!((c.as_array().unwrap().len(), &c[0]["motivo"], &c[0]["libri"]), (1, &json!("aggiornamento"), &json!(l.get("/api/books?desiderata=")["total"].as_i64().unwrap())));
    assert_eq!(shape(&l.1.join("copie").join(c[0]["nome"].as_str().unwrap())), shape(&old()));
    // it works, and the number of an item that is gone is not used again
    let next: i64 = Connection::open(old()).unwrap().query_row("SELECT seq FROM sqlite_sequence", [], |r| r.get(0)).unwrap();
    assert_eq!(l.book(json!({ "titolo": "Dopo" })), next + 1);
    assert_eq!(l.no("DELETE", "/api/authors/1", Value::Null).0, 409);
    // opened again it is not updated twice, and the copy can be put back
    let dir = l.1.clone();
    App::with(&dir, Box::new(Recorded(fixtures()))).unwrap();
    assert_eq!(l.get("/api/copies")["items"].as_array().unwrap().iter().filter(|x| x["motivo"] == "aggiornamento").count(), 1);
    l.post("/api/copies/restore", json!({ "nome": c[0]["nome"] }));
    assert!(l.titles("/api/books?desiderata=").iter().all(|t| t != "Dopo"));
    assert_eq!(shape(&live), shape(&new.1.join("biblioteca.db")));
}

#[test]
fn a_backup_of_0_1_7_is_restored() {
    let zip = |db: &[u8]| {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        z.start_file("biblioteca.db", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(db).unwrap();
        z.finish().unwrap().into_inner()
    };
    let l = lib();
    l.book(json!({ "titolo": "Quello che c’era" }));
    let (s, v) = l.send("/api/restore", &zip(&std::fs::read(old()).unwrap()));
    assert_eq!(s, 200, "{v}");
    let b = l.get("/api/books/1");
    assert!(b["titolo"] == "Il nome della rosa" && b["autori"].as_array().unwrap().len() == 2 && b["rating"] == 5, "{b}");
    assert_eq!(shape(&l.1.join("biblioteca.db")), shape(&lib().1.join("biblioteca.db")));
    // an old file with something of somebody else in it is still refused
    let f = l.1.join("prova.db");
    std::fs::copy(old(), &f).unwrap();
    Connection::open(&f).unwrap().execute_batch("CREATE TRIGGER t AFTER INSERT ON libri BEGIN DELETE FROM autori; END").unwrap();
    let (s, _) = l.send("/api/restore", &zip(&std::fs::read(&f).unwrap()));
    assert_eq!(s, 422);
    assert_eq!(l.get("/api/books/1")["titolo"], "Il nome della rosa");
}

#[test]
fn a_library_of_a_later_version_is_left_alone() {
    let l = lib();
    let dir = l.1.with_file_name(format!("{}-futura", l.1.file_name().unwrap().to_string_lossy()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("biblioteca.db");
    { let c = Connection::open(&f).unwrap(); c.execute_batch("CREATE TABLE domani (x); PRAGMA user_version = 99").unwrap(); }
    assert_eq!(App::with(&dir, Box::new(Recorded(fixtures()))).err().unwrap().status, 409);
    assert!(all(&f).contains_key("domani") && !dir.join("copie").exists());
    std::fs::remove_dir_all(dir).unwrap();
    let _: Reply = l.0.handle(Req::new("GET", "/api/books", vec![]));
}

#[test]
fn a_library_of_0_1_8_keeps_its_loans_and_begins_its_diary() {
    let f = fixtures().join("library-0.1.8.db");
    let (l, new) = (opened_from(&f), lib());
    let live = l.1.join("biblioteca.db");
    assert_eq!(shape(&live), shape(&new.1.join("biblioteca.db")));
    let (was, is) = (all(&f), all(&live));
    for (t, rows) in &was {
        for (a, b) in rows.iter().zip(&is[t]) { for (k, v) in a { assert_eq!(Some(v), b.get(k), "{t}.{k}"); } }
        assert_eq!(rows.len() + usize::from(t == "letture"), is[t].len(), "{t}");
    }
    let r = &is["letture"][0];
    assert!(r["inizio"].contains("2025-01-02") && r["fine"].contains("2025-02-14") && r["voto"] == "Integer(5)", "{r:?}");
    assert_eq!(l.get("/api/loans")["items"].as_array().unwrap().len(), 2);
    let c = l.get("/api/copies")["items"][0].clone();
    assert_eq!(shape(&l.1.join("copie").join(c["nome"].as_str().unwrap())), shape(&f));
}

#[test]
fn a_library_of_0_2_0_has_room_for_numbers_and_votes() {
    let f = fixtures().join("library-0.2.0.db");
    let (l, new) = (opened_from(&f), lib());
    let live = l.1.join("biblioteca.db");
    assert_eq!(shape(&live), shape(&new.1.join("biblioteca.db")));
    let (was, is) = (all(&f), all(&live));
    for (t, rows) in &was {
        assert_eq!(rows.len(), is[t].len(), "{t}");
        for (a, b) in rows.iter().zip(&is[t]) { for (k, v) in a { assert_eq!(Some(v), b.get(k), "{t}.{k}"); } }
    }
    assert!(is["identificatori"].is_empty() && is["valutazioni"].is_empty());
    assert_eq!(l.put("/api/books/2", serde_json::json!({ "identificatori": { "imdb": "tt0053779" } }))["identificatori"]["imdb"], "tt0053779");
}

#[test]
fn a_library_of_0_3_0_has_a_row_for_each_copy() {
    let f = fixtures().join("library-0.3.0.db");
    let (l, new) = (opened_from(&f), lib());
    let live = l.1.join("biblioteca.db");
    assert_eq!(shape(&live), shape(&new.1.join("biblioteca.db")));
    let (was, is) = (all(&f), all(&live));
    for (t, rows) in &was {
        assert_eq!(rows.len(), is[t].len(), "{t}");
        for (a, b) in rows.iter().zip(&is[t]) { for (k, v) in a { assert_eq!(Some(v), b.get(k), "{t}.{k}"); } }
    }
    // three copies, one, none for the wish, one for the item in the bin
    let n = |b: i64| is["copie"].iter().filter(|k| k["libro_id"] == format!("Integer({b})")).count();
    assert_eq!([n(1), n(2), n(3), n(4)], [3, 1, 0, 1]);
    // the two that are out are the first and the second; the loan already closed was of the only copy there is
    let k = l.get("/api/books/1")["esemplari"].clone();
    assert_eq!((&k[0]["persona"], &k[1]["persona"], &k[2]["persona"]), (&json!("Bruno"), &json!("Carla"), &Value::Null));
    assert_eq!((&k[0]["condizione"], &k[0]["proprietario"], &k[0]["prezzo"], &k[1]["condizione"], &k[1]["propria"], &k[1]["scaffale_"]["stanza"]), (&json!("Buono"), &json!("Anna"), &json!(10.0), &Value::Null, &Value::Null, &json!("Studio")));
    assert_ne!(is["prestiti"][2]["copia_id"], "Null");
    assert_eq!(l.get("/api/stats")["totali"]["copie"], 4);
    assert_eq!(l.no("POST", "/api/loans", json!({ "libro_id": 1, "persona": "Elio", "copia_id": k[0]["id"] })).0, 409);
    l.post("/api/loans", json!({ "libro_id": 1, "persona": "Elio" }));
    assert_eq!(l.get("/api/books/1")["esemplari"][2]["persona"], "Elio");
}

#[test]
fn a_backup_of_every_version_is_restored() {
    for (n, old) in ["library-0.1.7.db", "library-0.1.8.db", "library-0.2.0.db", "library-0.3.0.db", "library-0.4.0.db"].iter().enumerate() {
        let f = fixtures().join(old);
        let v: i64 = Connection::open_with_flags(&f, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, n as i64 + 1, "one library for each version of the file");
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        z.start_file("biblioteca.db", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&std::fs::read(&f).unwrap()).unwrap();
        let l = lib();
        let (s, x) = l.send("/api/restore", &z.finish().unwrap().into_inner());
        assert_eq!(s, 200, "{old}: {x}");
        assert_eq!(shape(&l.1.join("biblioteca.db")), shape(&lib().1.join("biblioteca.db")), "{old}");
        if n == 4 { assert_eq!(v + 1, pinakes_core::db::VERSION, "add here the library of the version before this one"); }
    }
}
