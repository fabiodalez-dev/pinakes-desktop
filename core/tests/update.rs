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
        let cols: Vec<String> = st.column_names().map(|s| s.to_string()).collect();
        let rows = st.query_map([], |r| Ok(cols.iter().enumerate().map(|(i, n)| (n.clone(), format!("{:?}", r.get::<_, Sql>(i).unwrap()))).collect())).unwrap().map(|x| x.unwrap()).collect();
        (t, rows)
    }).collect()
}
/// The rows that were there before: the rooms and the bookcases that became places of their own are new ones.
fn kept(was: &BTreeMap<String, Vec<BTreeMap<String, String>>>, mut is: BTreeMap<String, Vec<BTreeMap<String, String>>>) -> BTreeMap<String, Vec<BTreeMap<String, String>>> {
    for (t, k) in [("posizioni", "id"), ("sqlite_sequence", "name")] { is.get_mut(t).unwrap().retain(|r| was[t].iter().any(|w| w[k] == r[k])); }
    is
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
    let is = kept(&was, is);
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
    let is = kept(&was, is);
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
    let is = kept(&was, is);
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
    let is = kept(&was, is);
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
fn a_library_of_0_4_0_loses_nothing() {
    let f = fixtures().join("library-0.4.0.db");
    let (l, new) = (opened_from(&f), lib());
    let live = l.1.join("biblioteca.db");
    assert_eq!(shape(&live), shape(&new.1.join("biblioteca.db")));
    let (was, is) = (all(&f), all(&live));
    let is = kept(&was, is);
    for (t, rows) in &was {
        assert_eq!(rows.len(), is[t].len(), "{t}");
        for (a, b) in rows.iter().zip(&is[t]) { for (k, v) in a { assert_eq!(Some(v), b.get(k), "{t}.{k}"); } }
    }
    // votes were whole, and stay the same whole numbers; the bookmark was a page; nobody had written a sitting
    assert!(is["libri"].iter().all(|b| b["avanzamento_in"] == "Text(\"pagine\")") && is["sedute"].is_empty());
    assert!(is["libri"].iter().any(|b| b["rating"].starts_with("Integer")), "the file has a vote in it");
    let id = l.get("/api/books?desiderata=0")["items"][0]["id"].clone();
    assert_eq!(l.put(&format!("/api/books/{id}"), json!({ "rating": 4.5 }))["rating"], 4.5);
    l.post(&format!("/api/books/{id}/sessions"), json!({ "pagine": 12 }));
    // the loans were never moved on, nobody waits, and no series is over until somebody says so
    assert!(is["rinnovi"].is_empty() && is["prenotazioni"].is_empty() && is["presi"].is_empty());
    assert!(is["prestiti"].iter().all(|x| x["sollecitato"] == "Null") && is["collane"].iter().all(|x| x["conclusa"] == "Integer(0)" && x["gruppo"] == "Null"));
    // every place answers with the same number and the same words, and stands inside the ones it named
    let shelves = l.get("/api/shelves")["items"].as_array().unwrap().clone();
    let word = |r: &BTreeMap<String, String>, k: &str| r[k].strip_prefix("Text(\"").and_then(|s| s.strip_suffix("\")")).unwrap_or("").to_string();
    assert!(!was["posizioni"].is_empty());
    for p in &was["posizioni"] {
        let now = shelves.iter().find(|s| p["id"] == format!("Integer({})", s["id"])).unwrap();
        let names: Vec<String> = ["stanza", "scaffale", "mensola"].iter().map(|k| word(p, k)).filter(|s| !s.is_empty()).collect();
        assert_eq!(now["percorso"], names.join(" · "));
        let mut up = vec![];
        let mut at = Some(now);
        while let Some(x) = at { up.insert(0, x["nome"].as_str().unwrap().to_string()); at = shelves.iter().find(|s| !x["parent_id"].is_null() && s["id"] == x["parent_id"]); }
        assert_eq!(up, names);
    }
    // whoever had something is somebody now, with every contact that was written
    assert!(!was["prestiti"].is_empty());
    for x in l.get("/api/loans")["items"].as_array().unwrap() {
        let p = l.get(&format!("/api/people/{}", x["persona_id"]));
        assert_eq!(p["nome"].as_str().unwrap().to_lowercase(), x["persona"].as_str().unwrap().to_lowercase());
        if let Some(c) = x["contatto"].as_str() { assert!(p["contatti"].as_str().unwrap().contains(c), "{p}"); }
    }
}
/// What was fixed in the program is a table now: every item keeps its kind, and the kinds are all there.
#[test]
fn a_library_of_0_4_0_has_the_kinds_and_the_roles_of_today() {
    let f = fixtures().join("library-0.4.0.db");
    let l = opened_from(&f);
    let kinds: Vec<String> = l.get("/api/types")["items"].as_array().unwrap().iter().map(|t| t["codice"].as_str().unwrap().into()).collect();
    assert_eq!(kinds, pinakes_core::media::TYPES);
    let c = Connection::open(l.1.join("biblioteca.db")).unwrap();
    assert_eq!(c.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    let id = l.get("/api/books")["items"][0]["id"].clone();
    let b = l.put(&format!("/api/books/{id}"), serde_json::json!({ "tipo_media": "fumetto", "tag": ["Nuovo"], "autori": [{ "nome": "Ada Neri", "ruolo": "letterista" }] }));
    assert_eq!((&b["tipo_media"], &b["tag"][0]["nome"], &b["autori"][0]["ruolo"]), (&"fumetto".into(), &"Nuovo".into(), &"letterista".into()));
}
#[test]
fn a_backup_of_every_version_is_restored() {
    for (n, old) in ["library-0.1.7.db", "library-0.1.8.db", "library-0.2.0.db", "library-0.3.0.db", "library-0.4.0.db", "library-0.4.1.db", "library-0.5.0.db", "library-schema-8.db", "library-schema-9.db"].iter().enumerate() {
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
        if n == 7 { assert_eq!(l.get("/api/series/1")["indice_volumi"], "2 Secondo"); }
        if n == 8 { assert_eq!(l.get("/api/series/1/inside")["online"]["codice"], "Q3791080"); assert_eq!(v + 1, pinakes_core::db::VERSION, "add here the library of the version before this one"); }
    }
}

/// Version 10 only has indexes more: every row is where it was, and the lists are read in the order of the new indexes.
#[test]
fn a_library_of_version_9_keeps_every_row_and_has_the_indexes_of_today() {
    let f = fixtures().join("library-schema-9.db");
    let (l, new) = (opened_from(&f), lib());
    let live = l.1.join("biblioteca.db");
    assert_eq!(shape(&live), shape(&new.1.join("biblioteca.db")));
    let (was, is) = (all(&f), all(&live));
    let is = kept(&was, is);
    assert!(["libri", "copie", "collane", "libri_collane", "posizioni", "prestiti", "rinnovi", "prenotazioni", "presi", "persone", "letture", "sedute", "appunti", "tag", "libri_tag", "raccolte_libri", "campi_valori", "identificatori"].iter().all(|t| !was[*t].is_empty()), "the file has a row of each thing");
    for (t, rows) in &was {
        assert_eq!(rows.len(), is[t].len(), "{t}");
        for (a, b) in rows.iter().zip(&is[t]) { for (k, v) in a { assert_eq!(Some(v), b.get(k), "{t}.{k}"); } }
    }
    let c = Connection::open(&live).unwrap();
    assert_eq!(c.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    let before = Connection::open_with_flags(&f, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let index = |c: &Connection, n: &str| c.query_row("SELECT count(*) FROM sqlite_master WHERE type = 'index' AND name = ?", [n], |r| r.get::<_, i64>(0)).unwrap();
    for n in ["libri_ordine_titolo", "libri_ordine_autore"] { assert_eq!((index(&before, n), index(&c, n)), (0, 1), "{n}"); }
    // the order by title and by author comes from the index: nothing is sorted
    let select = "SELECT l.id FROM libri l WHERE l.deleted_at IS NULL AND l.is_desiderata = 0 ORDER BY";
    for (order, by) in [("l.ordine_titolo ASC, l.id ASC", "libri_ordine_titolo"), ("l.ordine_titolo DESC, l.id DESC", "libri_ordine_titolo"), ("l.ordine_autore = '', l.ordine_autore ASC, l.ordine_titolo, l.id", "libri_ordine_autore")] {
        let plan: Vec<String> = c.prepare(&format!("EXPLAIN QUERY PLAN {select} {order} LIMIT 48")).unwrap().query_map([], |r| r.get(3)).unwrap().map(|x| x.unwrap()).collect();
        assert!(plan.iter().any(|p| p.contains(by)) && !plan.iter().any(|p| p.contains("TEMP B-TREE")), "{order}: {plan:?}");
    }
    // the library as it was stays among the copies, of its own version; what it held answers as before
    let k = l.get("/api/copies")["items"].clone();
    assert_eq!((k.as_array().unwrap().len(), &k[0]["motivo"]), (1, &json!("aggiornamento")));
    assert_eq!(shape(&l.1.join("copie").join(k[0]["nome"].as_str().unwrap())), shape(&f));
    assert_eq!(l.titles("/api/books?desiderata=0&sort=titolo&per=3"), ["Il barone rampante", "Le città invisibili", "La coscienza di Zeno"]);
    assert_eq!(l.titles("/api/books?desiderata=0&sort=autore&per=3"), ["Il deserto dei Tartari", "Il barone rampante", "Le città invisibili"]);
    let loans = l.get("/api/loans")["items"].clone();
    assert_eq!((loans.as_array().unwrap().len(), &loans[0]["titolo"], &loans[0]["data_scadenza"], &loans[0]["rinnovi"]), (2, &json!("Il nome della rosa"), &json!("2027-01-10"), &json!(1)));
    let inside = l.get("/api/series/2/inside");
    assert_eq!((&inside["dentro"][0]["nome"], &inside["dentro"][0]["libri"], &inside["libri"]), (&json!("Gli struzzi"), &json!(1), &json!(5)));
    assert_eq!(l.get("/api/shelves/4")["libri"], 3);
}

#[test]
fn a_library_of_0_4_1_keeps_how_to_reach_its_publishers() {
    let f = fixtures().join("library-0.4.1.db");
    let l = opened_from(&f);
    let (was, is) = (all(&f), all(&l.1.join("biblioteca.db")));
    assert_eq!(shape(&l.1.join("biblioteca.db")), shape(&lib().1.join("biblioteca.db")));
    assert!(was["editori"].iter().any(|e| e["indirizzo"].contains("Biancamano")));
    let mut expected = was["editori"].clone();
    for row in &mut expected { row.insert("logo".into(), "Null".into()); }
    assert_eq!(expected, is["editori"]);
    // an author of before says nothing of where the text comes from, and has no portrait
    assert!(is["autori"].iter().all(|a| ["wikidata", "biografia_fonte", "ritratto"].iter().all(|k| a[*k] == "Null")));
    // the places and the people are made into what they are today from here too
    assert_eq!(was["posizioni"].is_empty(), is["posizioni"].is_empty());
    assert!(!was["prestiti"].is_empty() && !is["persone"].is_empty());
}

#[test]
fn a_library_of_before_has_room_for_files() {
    for v in ["library-0.4.0.db", "library-0.4.1.db"] {
        let l = opened_from(&fixtures().join(v));
        // nothing is there by itself, and its items take files and marks like new ones
        let b = l.get("/api/books")["items"][0]["id"].clone();
        assert_eq!(l.get(&format!("/api/books/{b}"))["digitali"], serde_json::json!([]), "{v}");
        let f = l.post("/api/digital", serde_json::json!({ "libro_id": b, "percorso": fixtures().join("dante.pdf") }));
        let m = l.post(&format!("/api/digital/{}/marks", f["id"]), serde_json::json!({ "tipo": "segnalibro", "punto": { "parte": 1 }, "testo": "" }));
        assert_eq!(m["segni"].as_array().unwrap().len(), 1, "{v}");
    }
}

#[test]
fn an_old_library_is_of_its_owner_alone() {
    let l = opened_from(&fixtures().join("library-0.4.1.db"));
    assert_eq!(l.get("/api/readers"), json!({ "items": [], "ora": null }));
    // every wish that was there is still a wish, and the diary has nobody else's name
    assert_eq!(l.get("/api/books?desiderata=1")["total"], l.get("/api/books?desiderata=casa")["total"]);
    let of_others: i64 = l.0.db().query_row("SELECT (SELECT count(*) FROM letture WHERE lettore_id IS NOT NULL) + (SELECT count(*) FROM sedute WHERE lettore_id IS NOT NULL) + (SELECT count(*) FROM appunti WHERE lettore_id IS NOT NULL) + (SELECT count(*) FROM libri WHERE desidera != 1)", [], |r| r.get(0)).unwrap();
    assert_eq!(of_others, 0);
    // nor is a loan of then taken for one written today
    let dated: i64 = l.0.db().query_row("SELECT count(*) FROM prestiti WHERE created_at IS NOT NULL OR chiuso_il IS NOT NULL OR lettore_id IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert!(dated == 0 && !l.get("/api/loans")["items"].as_array().unwrap().is_empty());
    // somebody else comes: what was read stays where it was
    let before = l.get("/api/stats");
    l.post("/api/readers", json!({ "nome": "Anna" }));
    assert_eq!(l.get("/api/stats"), before);
}
