//! Folders that are only read: what is new in them, what has moved, what is missing.
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

/// A folder outside the library, with these books in it.
fn shelf(l: &Lib, books: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let at = pinakes_core::digital::real(d.path()).unwrap();
    for (n, from) in books { let p = at.join(n); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::copy(fixtures().join(from), p).unwrap(); }
    l.put("/api/folders", json!({ "cartelle": [at] }));
    (d, at)
}
fn scan(l: &Lib) -> Value { l.post("/api/folders/scan", Value::Null) }
fn new(l: &Lib) -> Vec<String> { l.get("/api/folders/new")["items"].as_array().unwrap().iter().map(|x| x["nome"].as_str().unwrap().to_string()).collect() }

#[test]
fn what_is_new_is_proposed_once() {
    let l = lib();
    let (_d, at) = shelf(&l, &[("a/pinocchio.epub", "pinocchio.epub"), ("a/copia.epub", "pinocchio.epub"), ("b/c/dante.pdf", "dante.pdf"), ("b/.nascosto.pdf", "dante.pdf"), ("appunti.txt", "pinocchio.epub")]);
    assert_eq!((&scan(&l)["nuovi"], &scan(&l)["letti"]), (&json!(2), &json!(0)), "the same file twice is one, and what has not changed is not opened again");
    assert_eq!(new(&l), ["copia.epub", "dante.pdf"]);
    assert_eq!(l.get("/api/books")["total"], 0, "nothing comes in by itself");
    let p = l.get("/api/folders/new")["items"][0].clone();
    assert_eq!(p["libro"]["titolo"], "Le avventure di Pinocchio");
    let b = l.post("/api/digital/new", json!({ "percorso": p["percorso"], "collega": true }));
    assert_eq!((&b["digitali"][0]["collegato"], new(&l)), (&json!(1), vec!["dante.pdf".to_string()]));
    // set aside, also when it changes place
    l.post("/api/folders/ignore", json!({ "percorsi": [at.join("b/c/dante.pdf")] }));
    std::fs::rename(at.join("b/c/dante.pdf"), at.join("dante.pdf")).unwrap();
    assert_eq!((&scan(&l)["nuovi"], &l.get("/api/folders")["ignorati"]), (&json!(0), &json!(1)));
    l.del("/api/folders/ignore");
    assert_eq!(scan(&l)["nuovi"], 1);
    // a folder no longer followed proposes nothing, and the books stay
    l.put("/api/folders", json!({ "cartelle": [] }));
    assert!(new(&l).is_empty() && l.get("/api/books")["total"] == 1);
}

#[test]
fn what_moves_is_found_and_what_is_missing_is_said() {
    let l = lib();
    let (_d, at) = shelf(&l, &[("pinocchio.epub", "pinocchio.epub"), ("dante.pdf", "dante.pdf")]);
    scan(&l);
    let id = |n: &str| l.post("/api/digital/new", json!({ "percorso": at.join(n), "collega": true }))["id"].as_i64().unwrap();
    let (a, b) = (id("pinocchio.epub"), id("dante.pdf"));
    std::fs::create_dir(at.join("Collodi")).unwrap();
    std::fs::rename(at.join("pinocchio.epub"), at.join("Collodi/Le avventure.epub")).unwrap();
    std::fs::remove_file(at.join("dante.pdf")).unwrap();
    assert_eq!((&scan(&l)["spostati"], &l.get("/api/folders")["mancanti"][0]["libro_id"]), (&json!(1), &json!(b)));
    let f = l.get(&format!("/api/books/{a}"))["digitali"][0].clone();
    assert!(f["manca"] == false && f["percorso"].as_str().unwrap().ends_with("Le avventure.epub"), "{f}");
    assert_eq!(l.get(&format!("/api/books/{b}"))["digitali"].as_array().unwrap().len(), 1, "the item and what is known of its file stay");
    // one corrected by another program is the same, and is found again after
    let mut x = std::fs::read(at.join("Collodi/Le avventure.epub")).unwrap();
    x.extend([0; 10]);
    std::fs::write(at.join("Collodi/Le avventure.epub"), x).unwrap();
    assert_eq!(scan(&l)["nuovi"], 0);
    std::fs::rename(at.join("Collodi/Le avventure.epub"), at.join("x.epub")).unwrap();
    assert_eq!(scan(&l)["spostati"], 1);
}

#[test]
fn a_disk_that_is_away_is_not_a_loss() {
    let l = lib();
    let (d, at) = shelf(&l, &[("pinocchio.epub", "pinocchio.epub"), ("dante.pdf", "dante.pdf")]);
    scan(&l);
    l.post("/api/digital/new", json!({ "percorso": at.join("dante.pdf"), "collega": true }));
    let away = l.1.parent().unwrap().join(format!("{}-via", at.file_name().unwrap().to_string_lossy()));
    std::fs::rename(&at, &away).unwrap();
    assert_eq!(scan(&l)["finito"], true);
    let s = l.get("/api/folders");
    assert!(s["cartelle"][0]["raggiungibile"] == false && s["mancanti"] == json!([]) && s["nuovi"] == 1, "{s}");
    std::fs::rename(&away, &at).unwrap();
    assert_eq!((&scan(&l)["letti"], new(&l)), (&json!(0), vec!["pinocchio.epub".to_string()]));
    drop(d);
}

#[test]
fn only_a_folder_that_is_there_and_not_our_own() {
    let l = lib();
    let (_d, at) = shelf(&l, &[("a/dante.pdf", "dante.pdf")]);
    for bad in ["relativa".into(), l.1.join("digitali"), at.join("non c'è"), at.join("a/dante.pdf")] { assert_eq!(l.no("PUT", "/api/folders", json!({ "cartelle": [bad] })).0, 422); }
    assert_eq!(l.no("PUT", "/api/folders", json!({ "cartelle": [at, at.join("a")] })).0, 409);
    // the folders of this computer do not go into a copy, nor come from one
    let copy = l.file("/api/backup");
    let two = lib();
    assert_eq!(two.send("/api/restore", &copy).0, 200);
    assert_eq!(two.get("/api/folders")["cartelle"], json!([]));
}

/// The library as it is inside a copy, opened.
fn inside(bytes: &[u8]) -> (tempfile::TempDir, rusqlite::Connection) {
    let d = tempfile::tempdir().unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    std::io::copy(&mut z.by_name("biblioteca.db").unwrap(), &mut std::fs::File::create(d.path().join("x.db")).unwrap()).unwrap();
    let c = rusqlite::Connection::open(d.path().join("x.db")).unwrap();
    (d, c)
}
fn has(b: &[u8], what: &str) -> bool { b.windows(what.len()).any(|w| w == what.as_bytes()) }

#[test]
fn no_copy_says_what_is_in_the_folders_of_this_computer() {
    let l = lib();
    let (_d, at) = shelf(&l, &[("segreto/pinocchio.epub", "pinocchio.epub"), ("segreto/dante.pdf", "dante.pdf")]);
    l.book(json!({ "titolo": "Uno" }));
    scan(&l);
    l.post("/api/folders/ignore", json!({ "percorsi": [at.join("segreto/dante.pdf")] }));
    let path = at.to_str().unwrap();
    // the file as it is on the disk, with its empty pages too
    let (d, c) = inside(&l.file("/api/backup"));
    assert!(!has(&std::fs::read(d.path().join("x.db")).unwrap(), path));
    assert_eq!(c.query_row("SELECT count(*) FROM seguiti", [], |r| r.get::<_, i64>(0)).unwrap(), 1, "what was set aside is remembered by what it holds");
    assert!(!has(&l.file("/api/export/json"), path));
    let kept = pinakes_core::copies::write(&l.1, &l.0.db(), "prova").unwrap();
    assert!(!has(&std::fs::read(l.1.join("copie").join(kept)).unwrap(), path));
    // and it is still set aside in the library that comes out of the copy
    assert_eq!(l.send("/api/restore", &l.file("/api/backup")).0, 200);
    l.put("/api/folders", json!({ "cartelle": [at] }));
    scan(&l);
    assert_eq!((new(&l), &l.get("/api/folders")["ignorati"]), (vec!["pinocchio.epub".to_string()], &json!(1)));
    l.del("/api/folders/ignore");
    scan(&l);
    assert_eq!((new(&l).len(), &l.get("/api/folders")["nuovi"]), (2, &json!(2)));
}

#[test]
fn a_library_from_elsewhere_opens_no_file_here() {
    let l = lib();
    let (_d, at) = shelf(&l, &[("a/dante.pdf", "dante.pdf")]);
    let out = tempfile::tempdir().unwrap();
    let secret = pinakes_core::digital::real(out.path()).unwrap().join("segreto.epub");
    std::fs::copy(fixtures().join("pinocchio.epub"), &secret).unwrap();
    scan(&l);
    let round = format!("{}/../{}/segreto.epub", at.display(), secret.parent().unwrap().file_name().unwrap().to_string_lossy());
    let put = |c: &rusqlite::Connection| for (i, (p, off)) in [(secret.to_str().unwrap(), 1), (round.as_str(), 0), ("\\\\server\\x.epub", 1)].iter().enumerate() {
        c.execute("INSERT INTO seguiti (percorso, dimensione, modificato, impronta, ignorato) VALUES (?1, 1, 1, ?2, ?3)", rusqlite::params![p, format!("{i:032x}"), off]).unwrap();
    };
    // a path that is there by any way is neither counted nor opened
    put(&l.0.db());
    l.del("/api/folders/ignore");
    assert_eq!((new(&l), &l.get("/api/folders")["nuovi"], &scan(&l)["nuovi"]), (vec!["dante.pdf".to_string()], &json!(1), &json!(1)));
    // and a copy made by somebody else brings none
    let (d, c) = inside(&l.file("/api/backup"));
    c.execute("DELETE FROM seguiti", []).unwrap();
    put(&c);
    c.execute("INSERT INTO seguiti (percorso, dimensione, modificato, impronta, ignorato) VALUES ('/etc/x.epub', 1, 1, '/etc/passwd', 1)", []).unwrap();
    drop(c);
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    z.start_file("biblioteca.db", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut z, &std::fs::read(d.path().join("x.db")).unwrap()).unwrap();
    assert_eq!(l.send("/api/restore", &z.finish().unwrap().into_inner()).0, 200);
    let left: Vec<String> = l.0.db().prepare("SELECT percorso || impronta FROM seguiti").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert!(left.len() == 2 && left.iter().all(|p| !p.contains('/') && !p.contains('\\')), "{left:?}");
}
