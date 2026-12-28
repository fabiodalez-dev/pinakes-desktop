//! What protects a library: copies made by themselves, whole copies read again, a damaged file, the log.
mod common;
use common::*;
use pinakes_core::{copies, exchange, App, Reply, Req};
use serde_json::{json, Value};
use std::path::Path;

fn copies_of(l: &Lib) -> Vec<(String, String, i64)> {
    l.get("/api/copies")["items"].as_array().unwrap().iter().map(|x| (x["motivo"].as_str().unwrap().into(), x["nome"].as_str().unwrap().into(), x["libri"].as_i64().unwrap_or(-1))).collect()
}
fn reasons(l: &Lib) -> Vec<String> { copies_of(l).into_iter().map(|x| x.0).collect() }
/// Closes the library and opens it again, as on another day. It opens in a folder beside the first:
/// Windows empties the old one only when its file is closed.
fn again(l: Lib) -> Lib {
    let dir = l.1.with_file_name(format!("{}-poi", l.1.file_name().unwrap().to_string_lossy()));
    std::fs::rename(&l.1, &dir).unwrap_or_else(|_| copy(&l.1, &dir));
    drop(l);
    Lib(App::with(&dir, Box::new(pinakes_core::scrape::Recorded(fixtures()))).unwrap(), dir)
}
// an open file keeps its folder in place on Windows
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for f in std::fs::read_dir(from).unwrap().flatten() {
        let t = to.join(f.file_name());
        if f.path().is_dir() { copy(&f.path(), &t) } else { std::fs::copy(f.path(), t).unwrap(); }
    }
}

#[test]
fn a_copy_is_made_once_a_day_and_old_ones_go() {
    let l = lib();
    l.book(json!({ "titolo": "Uno" }));
    assert!(copies_of(&l).is_empty(), "nothing was there to lose");
    let l = again(l);
    l.get("/api/books");
    assert!(copies_of(&l).is_empty(), "reading changes nothing");
    l.book(json!({ "titolo": "Due" }));
    l.book(json!({ "titolo": "Tre" }));
    let one = copies_of(&l);
    assert!(one.len() == 1 && one[0].0 == "giornaliera" && one[0].2 == 1, "as it was before the first change: {one:?}");
    // sixty days of copies
    let from = l.1.join("copie").join(&one[0].1);
    let today = chrono::Local::now().date_naive();
    for n in 1..60 {
        std::fs::copy(&from, l.1.join("copie").join(format!("{}-120000-giornaliera.db", (today - chrono::Days::new(n)).format("%Y%m%d")))).unwrap();
    }
    std::fs::remove_file(&from).unwrap();
    let l = again(l);
    l.book(json!({ "titolo": "Quattro" }));
    let left = copies_of(&l);
    assert_eq!(left.len(), 11, "seven days and four weeks: {left:?}");
    let day = |i: usize| chrono::NaiveDate::parse_from_str(&left[i].1[..8], "%Y%m%d").unwrap();
    assert_eq!((day(0), day(6)), (today, today - chrono::Days::new(6)));
    assert!((today - day(10)).num_days() <= 7 * 5 + 6 && (today - day(10)).num_days() >= 21, "{left:?}");
}

#[test]
fn an_import_is_undone_from_its_copy() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Il nome della rosa", "isbn13": "9788845292613" }));
    l.put("/api/settings", json!({ "google_key": "MIA" }));
    let csv = "titolo;isbn13\nTitolo sbagliato;9788845292613\nIntruso;\n";
    l.send("/api/import", csv.as_bytes());
    assert!(copies_of(&l).is_empty(), "a preview changes nothing");
    assert_eq!(l.send("/api/import?esegui=1", csv.as_bytes()).0, 200);
    assert_eq!(l.get(&format!("/api/books/{id}"))["titolo"], "Titolo sbagliato");
    let c = copies_of(&l);
    assert_eq!((c.len(), c[0].0.as_str(), c[0].2), (1, "importazione", 1));
    let v = l.post("/api/copies/restore", json!({ "nome": c[0].1 }));
    assert_eq!(v["libri"], 1);
    assert_eq!(l.titles("/api/books"), ["Il nome della rosa"]);
    assert_eq!(l.get("/api/settings")["google_key"], "MIA", "the keys of this computer stay");
    // and the way back is there too
    let back = copies_of(&l).into_iter().find(|x| x.0 == "ripristino").unwrap();
    assert_eq!(v["copia_precedente"], back.1);
    l.post("/api/copies/restore", json!({ "nome": back.1 }));
    assert_eq!(l.get("/api/books")["total"], 2);
    for bad in ["", "../biblioteca.db", "20260101-000000-importazione.db"] {
        assert_eq!(l.no("POST", "/api/copies/restore", json!({ "nome": bad })).0, 404, "{bad}");
    }
}

#[test]
fn what_cannot_be_undone_is_copied_first() {
    let l = lib();
    let a = l.post("/api/books", json!({ "titolo": "Uno", "autori": [{ "nome": "Primo Levi", "ruolo": "principale" }] }));
    let b = l.post("/api/books", json!({ "titolo": "Due", "autori": [{ "nome": "P. Levi", "ruolo": "principale" }] }));
    let who = |x: &Value| x["autori"][0]["id"].clone();
    l.post("/api/authors/merge", json!({ "tieni": who(&a), "altri": [who(&b)] }));
    assert_eq!(reasons(&l), ["unione"]);
    l.post("/api/books/bulk", json!({ "ids": [a["id"], b["id"]], "set": { "lingua": "Italiano" } }));
    let free = |n: &str| l.post("/api/authors", json!({ "nome": n }))["id"].clone();
    l.del(&format!("/api/authors/{}", free("Senza Libri")));
    l.del(&format!("/api/books/{}", a["id"]));
    l.del("/api/trash");
    let mut r = reasons(&l); r.sort();
    assert_eq!(r, ["cestino", "eliminazione", "modifica", "unione"]);
    // a row of the same kind is one step back, not twenty
    l.del(&format!("/api/authors/{}", free("Uno Due")));
    assert_eq!(copies_of(&l).len(), 4);
}

#[test]
fn a_copy_keeps_the_covers_it_names() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno" }));
    l.book(json!({ "titolo": "Due" }));
    l.send(&format!("/api/books/{id}/cover"), PNG);
    l.del(&format!("/api/books/{id}"));
    l.del("/api/trash");
    let c = copies_of(&l);
    l.post("/api/copies/restore", json!({ "nome": c[0].1 }));
    l.post(&format!("/api/books/{id}/restore"), Value::Null);
    assert_eq!(l.file(&format!("/api/covers/{id}")), PNG, "the picture came back with its book");
    // a picture put on after the copies were made is named by none of them
    let two = l.get("/api/books")["items"].as_array().unwrap().iter().find(|b| b["titolo"] == "Due").unwrap()["id"].as_i64().unwrap();
    let mine = || std::fs::read_dir(l.1.join("copertine")).unwrap().filter(|f| f.as_ref().unwrap().file_name().to_string_lossy().starts_with(&format!("{two}-"))).count();
    for _ in 0..2 { l.send(&format!("/api/books/{two}/cover"), PNG); }
    assert_eq!(mine(), 1, "the one replaced goes at once");
    l.del(&format!("/api/books/{two}/cover"));
    assert_eq!(mine(), 0);
    // when no copy names a picture it goes, an hour after it was written
    let old = l.1.join("copertine/99-1.png");
    std::fs::write(&old, PNG).unwrap();
    std::fs::File::options().write(true).open(&old).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(7200)).unwrap();
    std::fs::write(l.1.join("copertine/98-1.png"), PNG).unwrap();
    l.send("/api/import?esegui=1", b"titolo\nTre\n");
    assert!(!old.exists() && l.1.join("copertine/98-1.png").exists());
}

#[test]
fn a_cover_taken_away_comes_back_while_its_file_is_there() {
    let l = lib();
    let (id, other) = (l.book(json!({ "titolo": "Uno" })), l.book(json!({ "titolo": "Due" })));
    let name = l.send(&format!("/api/books/{id}/cover"), PNG).1["copertina"].as_str().unwrap().to_string();
    let file = l.1.join("copertine").join(&name);
    let back = |of: i64, n: &str| l.call("POST", &format!("/api/books/{of}/cover/restore"), json!({ "copertina": n })).0;
    // an old picture, as most are when they are taken away: kept on request, the sweep gives it one more hour
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(7200)).unwrap();
    assert!(l.del(&format!("/api/books/{id}/cover?tieni=1"))["copertina"].is_null() && file.exists(), "the book has no cover, the file waits");
    l.send("/api/import?esegui=1", b"titolo\nTre\n");
    assert!(file.exists(), "a copy made in the meantime does not sweep it away");
    // only its own book takes it back, and only a file of the covers that is there
    assert_eq!([back(other, &name), back(id, "../pinakes.db"), back(id, &format!("{id}-1.png"))], [409; 3]);
    assert!(l.get(&format!("/api/books/{other}"))["copertina"].is_null());
    assert_eq!(l.post(&format!("/api/books/{id}/cover/restore"), json!({ "copertina": name }))["copertina"], name);
    assert_eq!(l.file(&format!("/api/covers/{id}")), PNG);
    assert_eq!(back(id, &name), 409, "there is one already");
    // taken away without asking to keep it, the file goes at once and nothing brings it back
    l.del(&format!("/api/books/{id}/cover"));
    assert!(!file.exists() && back(id, &name) == 409 && l.get(&format!("/api/books/{id}"))["copertina"].is_null());
}

#[test]
fn a_restore_unpacks_no_more_than_the_library_needs() {
    use std::io::{Cursor, Write};
    let l = lib();
    let ids: Vec<i64> = (0..3).map(|i| { let id = l.book(json!({ "titolo": format!("Libro {i}") })); l.send(&format!("/api/books/{id}/cover"), PNG); id }).collect();
    let f = l.1.join("copia.zip");
    exchange::backup_to(&l.0, &f).unwrap();
    // the same file with a picture no book names
    let mut z = zip::ZipWriter::new_append(Cursor::new(std::fs::read(&f).unwrap())).unwrap();
    z.start_file("copertine/77-1.png", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(PNG).unwrap();
    let more = z.finish().unwrap().into_inner();
    let to = lib();
    let covers = |l: &Lib| std::fs::read_dir(l.1.join("copertine")).unwrap().count();
    let db = { let mut z = zip::ZipArchive::new(Cursor::new(&more)).unwrap(); let n = z.by_name("biblioteca.db").unwrap().size(); n };
    // each picture is small, all of them together are too much: nothing is left behind
    let e = exchange::restore_within(&to.0, Cursor::new(&more), db + PNG.len() as u64 * 2).unwrap_err();
    assert_eq!((e.status, covers(&to)), (413, 0));
    assert_eq!(to.get("/api/books")["total"], 0);
    exchange::restore_within(&to.0, Cursor::new(&more), db + PNG.len() as u64 * 3).unwrap();
    assert_eq!(covers(&to), 3, "the picture no book names stays in the file");
    for id in ids { assert_eq!(to.file(&format!("/api/covers/{id}")), PNG); }
}

#[test]
fn genres_in_a_ring_are_undone_by_a_restore() {
    use std::io::{Cursor, Write};
    let l = lib();
    let g = |n: &str, p: Value| l.post("/api/genres", json!({ "nome": n, "parent_id": p }))["id"].as_i64().unwrap();
    let a = g("Uno", Value::Null);
    let b = g("Due", json!(a));
    l.book(json!({ "titolo": "Libro", "genere_id": b }));
    let f = l.1.join("prova.db");
    pinakes_core::copies::clean(&l.0.db(), &f).unwrap();
    rusqlite::Connection::open(&f).unwrap().execute("UPDATE generi SET parent_id = ? WHERE id = ?", [b, a]).unwrap();
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    z.start_file("biblioteca.db", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(&std::fs::read(&f).unwrap()).unwrap();
    assert_eq!(l.send("/api/restore", &z.finish().unwrap().into_inner()).0, 200);
    let v = l.get("/api/overview/genere")["items"].clone();
    assert!(v[0]["nome"] == "Due" && v[0]["n"] == 1, "{v}");
    assert_eq!(l.get("/api/books/1")["genere"], "Due");
}

#[test]
fn a_copy_that_cannot_be_read_back_is_reported() {
    let l = lib();
    let id = l.book(json!({ "titolo": "Uno" }));
    l.send(&format!("/api/books/{id}/cover"), PNG);
    let f = l.1.join("copia.zip");
    exchange::backup_to(&l.0, &f).unwrap();
    exchange::verify(&l.0, &f).unwrap();
    let good = std::fs::read(&f).unwrap();
    // one byte of the picture, then half a file
    let at = good.windows(4).position(|w| w == b"IDAT").unwrap();
    let mut bad = good.clone(); bad[at + 6] ^= 1;
    for b in [&bad[..], &good[..good.len() / 2]] {
        std::fs::write(&f, b).unwrap();
        assert_eq!(exchange::verify(&l.0, &f).unwrap_err().msg, "La copia non si rilegge: riprova, o scegli un altro disco.");
    }
    // a place that cannot be written leaves nothing behind
    assert!(exchange::backup_to(&l.0, &l.1.join("non-esiste/copia.zip")).is_err());
    let mut left: Vec<String> = std::fs::read_dir(&l.1).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains(".tmp") || n.contains(".parte")).collect();
    left.sort();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn whole_copies_go_by_themselves_in_a_folder_of_ones_choice() {
    let l = lib();
    l.book(json!({ "titolo": "Uno" }));
    let out = l.1.with_extension("fuori");
    std::fs::create_dir_all(&out).unwrap();
    let ask = |now: bool| l.call("POST", "/api/copies/external", json!({ "ora": now }));
    assert_eq!(ask(false), (200, json!({ "file": null })), "nothing goes anywhere until a folder is chosen");
    assert_eq!(ask(true).0, 422);
    for bad in ["relativa", "/non/esiste/davvero", l.1.to_str().unwrap()] {
        assert_eq!(l.no("PUT", "/api/settings", json!({ "cartella_copie": bad })).0, 422, "{bad}");
    }
    l.put("/api/settings", json!({ "cartella_copie": out.to_str().unwrap() }));
    for n in ["2026-01-01", "2026-01-08", "2026-01-15", "2026-01-22"] { std::fs::write(out.join(format!("pinakes-automatica-{n}.zip")), b"x").unwrap(); }
    std::fs::write(out.join("pinakes-automatica-mia.zip"), b"x").unwrap();
    std::fs::write(out.join("altro.zip"), b"x").unwrap();
    assert!(ask(false).1["file"].is_string());
    assert!(ask(false).1["file"].is_null(), "not before a week");
    let mut n: Vec<String> = std::fs::read_dir(&out).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
    n.sort();
    let today = format!("pinakes-automatica-{}.zip", chrono::Local::now().format("%Y-%m-%d"));
    assert_eq!(n, ["altro.zip", "pinakes-automatica-2026-01-08.zip", "pinakes-automatica-2026-01-15.zip", "pinakes-automatica-2026-01-22.zip", &today, "pinakes-automatica-mia.zip"], "four of its own, and never a file of mine");
    let z = std::fs::read(out.join(&today)).unwrap();
    let two = lib();
    assert_eq!(two.send("/api/restore", &z).0, 200);
    assert_eq!(two.titles("/api/books"), ["Uno"]);
    assert!(two.get("/api/settings")["cartella_copie"].as_str().unwrap_or("").is_empty(), "a folder of this computer is not in the copy");
    // the disk was unplugged
    std::fs::remove_dir_all(&out).unwrap();
    pinakes_core::db::set_setting(&l.0.db(), "ultima_copia_esterna", "2026-01-01").unwrap();
    assert_eq!(ask(false).1["error"], "La cartella delle copie non è raggiungibile.");
}

#[test]
fn a_damaged_library_offers_its_last_copy() {
    let l = lib();
    l.book(json!({ "titolo": "Salvo" }));
    l.put("/api/settings", json!({ "discogs_token": "MIO" }));
    let l = again(l);
    l.book(json!({ "titolo": "Perso" }));
    let dir = l.1.with_extension("rotta");
    copy(&l.1, &dir);
    let _gone = Gone(dir.clone());
    for end in ["-wal", "-shm"] { let _ = std::fs::remove_file(dir.join(format!("biblioteca.db{end}"))); }
    std::fs::write(dir.join("biblioteca.db"), b"questo non e' piu' un database, purtroppo").unwrap();
    // the newest copy is damaged too: the one before it is taken
    std::fs::write(dir.join("copie/20991231-000000-giornaliera.db"), b"rotta").unwrap();
    let e = App::open(&dir).err().expect("it must not open");
    assert_eq!((e.msg.as_str(), &e.data["danneggiata"]), ("La biblioteca è danneggiata.", &json!(true)));
    let (when, lang) = copies::latest(&dir).unwrap();
    assert!(when.starts_with(&chrono::Local::now().format("%Y-").to_string()) && lang == "it", "{when} {lang}");
    copies::rescue(&dir).unwrap();
    let app = App::open(&dir).unwrap();
    let Reply::Json(200, v) = app.handle(Req::new("GET", "/api/books", vec![])) else { panic!() };
    assert_eq!((&v["total"], &v["items"][0]["titolo"]), (&json!(1), &json!("Salvo")));
    assert!(std::fs::read_dir(&dir).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().starts_with("biblioteca-danneggiata-")), "the damaged file is kept");
    assert!(std::fs::read_to_string(dir.join("pinakes.log")).unwrap().contains("library damaged"));
}
struct Gone(std::path::PathBuf);
impl Drop for Gone { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

#[test]
fn an_error_is_written_to_the_log() {
    let l = lib();
    let file = l.1.join("pinakes.log");
    l.no("GET", "/api/books/999", Value::Null);
    assert!(!file.exists(), "a book that is not there is no fault");
    l.0.db().execute_batch("ALTER TABLE prestiti RENAME TO altrove").unwrap();
    assert_eq!(l.no("GET", "/api/loans?stato=SEGRETO", Value::Null).0, 500);
    let s = std::fs::read_to_string(&file).unwrap();
    assert!(s.contains("GET /api/loans") && s.contains("prestiti") && !s.contains("SEGRETO"), "{s}");
    std::fs::write(&file, vec![b'x'; 1024 * 1024 + 1]).unwrap();
    l.0.log("una riga");
    assert!(l.1.join("pinakes.log.1").exists() && std::fs::metadata(&file).unwrap().len() < 200);
}

#[test]
fn two_restores_at_once_leave_one_library() {
    let l = lib();
    l.book(json!({ "titolo": "Prima" }));
    let make = |t: &str| { let o = lib(); for i in 0..50 { o.book(json!({ "titolo": format!("{t} {i}") })); } o.file("/api/backup") };
    let (a, b) = (make("A"), make("B"));
    std::thread::scope(|s| {
        for z in [&a, &b, &a, &b] { let l = &l; s.spawn(move || assert_eq!(l.send("/api/restore", z).0, 200)); }
        let l = &l; s.spawn(move || { l.file("/api/backup"); });
    });
    let t = l.titles("/api/books?per=200");
    assert!(t.len() == 50 && t.iter().all(|x| x[..1] == t[0][..1]), "{t:?}");
}

#[test]
fn what_the_catalogues_answer_can_be_recorded() {
    use pinakes_core::scrape::{Fetch, Key, Page, Recorded, Recording};
    struct Shop;
    impl Fetch for Shop {
        fn get(&self, url: &str, _: Key) -> Result<Page, String> {
            Ok(Page { status: if url.ends_with("no") { 404 } else { 200 }, bytes: b"{}".to_vec() })
        }
    }
    let d = Gone(std::env::temp_dir().join(format!("pinakes-record-{}", std::process::id())));
    let r = Recording(Box::new(Shop), d.0.clone());
    r.get("https://example.org/a?q=1", Some(("Authorization", "SEGRETO"))).unwrap();
    r.get_within("https://example.org/no", None, 3).unwrap();
    let files: Vec<_> = std::fs::read_dir(&d.0).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(files, ["example.org_a_q_1"]);
    assert_eq!(Recorded(d.0.clone()).get("https://example.org/a?q=1", None).unwrap().bytes, b"{}");
}

/// A library with no item in it can hold people, shelves and what friends lent: that is copied too before it changes.
#[test]
fn a_library_without_items_is_copied_too() {
    let l = lib();
    assert_eq!(copies::make(&l.0, &l.0.db(), "prova").unwrap(), None, "the settings, the kinds and the genres are what every library begins with");
    for (path, b) in [("/api/people", json!({ "nome": "Anna" })), ("/api/shelves", json!({ "scaffale": "A" })), ("/api/borrowed", json!({ "titolo": "Suo", "persona": "Ugo" })), ("/api/tags", json!({ "nome": "da rileggere" }))] {
        let l = lib();
        l.post(path, b);
        assert!(copies::make(&l.0, &l.0.db(), "prova").unwrap().is_some(), "{path}");
    }
    // the copy of the day, and what it gives back
    let l = lib();
    l.post("/api/people", json!({ "nome": "Anna" }));
    let l = again(l);
    l.post("/api/people", json!({ "nome": "Bruno" }));
    let c = copies_of(&l);
    assert_eq!((c.len(), c[0].0.as_str(), c[0].2), (1, "giornaliera", 0), "{c:?}");
    l.post("/api/copies/restore", json!({ "nome": c[0].1 }));
    assert_eq!(l.get("/api/people")["items"].as_array().unwrap().iter().map(|p| p["nome"].as_str().unwrap()).collect::<Vec<_>>(), ["Anna"]);
    assert!(reasons(&l).contains(&"ripristino".to_string()), "and the way back from there");
}

/// The library of a file takes the place of this one in one step, with the keys of this computer already in it:
/// a restore cut short just after that step must not leave the keys, or the address, the file came with.
#[test]
fn a_restore_cut_short_leaves_the_keys_of_this_computer() {
    use std::io::{Cursor, Write};
    let other = lib();
    other.book(json!({ "titolo": "Di un altro" }));
    let f = other.1.join("prova.db");
    copies::clean(&other.0.db(), &f).unwrap();
    // prepared by somebody else: it says where what is looked up here should be asked, and with which key
    rusqlite::Connection::open(&f).unwrap().execute_batch("INSERT INTO impostazioni (chiave, valore) VALUES ('custom_url', 'https://altrove.example/{isbn}'), ('google_key', 'SUA'), ('rete_password', 'sua')").unwrap();
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    z.start_file("biblioteca.db", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(&std::fs::read(&f).unwrap()).unwrap();
    let z = z.finish().unwrap().into_inner();
    let keys = |l: &Lib| -> Vec<(String, String)> { l.0.db().prepare("SELECT chiave, valore FROM impostazioni WHERE chiave IN ('custom_url', 'google_key', 'rete_password') ORDER BY chiave").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect() };
    let mine = [("google_key".to_string(), "MIA".to_string())];
    // done whole
    let l = lib();
    l.put("/api/settings", json!({ "google_key": "MIA" }));
    assert_eq!(l.send("/api/restore", &z).0, 200);
    assert_eq!((l.titles("/api/books"), keys(&l)), (vec!["Di un altro".to_string()], mine.to_vec()));
    // the power goes when the new library is in: from then on nothing more is written
    let l = lib();
    l.put("/api/settings", json!({ "google_key": "MIA" }));
    l.0.db().pragma_update(None, "query_only", true).unwrap();
    let _ = exchange::restore(&l.0, Cursor::new(&z));
    l.0.db().pragma_update(None, "query_only", false).unwrap();
    assert_eq!(l.titles("/api/books"), ["Di un altro"], "the step was taken");
    assert_eq!(keys(&l), mine, "and the keys are the ones of this computer");
    // cut short before the step, this library is as it was
    let l = lib();
    l.put("/api/settings", json!({ "google_key": "MIA" }));
    l.book(json!({ "titolo": "Mio" }));
    let half = &z[..z.len() / 2];
    assert!(exchange::restore(&l.0, Cursor::new(half)).is_err());
    assert_eq!((l.titles("/api/books"), keys(&l)), (vec!["Mio".to_string()], mine.to_vec()));
}
