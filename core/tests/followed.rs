//! Folders that are only read: what is new in them, what has moved, what is missing.
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

/// A folder outside the library, with these books in it.
fn shelf(l: &Lib, books: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let at = d.path().canonicalize().unwrap();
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
