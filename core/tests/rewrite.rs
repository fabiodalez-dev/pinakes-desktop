//! What the library knows of a book, written into its file: the file that was there stays until somebody lets it go.
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;

fn digest(p: &Path) -> Vec<u8> { std::fs::read(p).unwrap() }
fn part(p: &Path, name: &str) -> Vec<u8> { use std::io::Read; let mut z = zip::ZipArchive::new(std::fs::File::open(p).unwrap()).unwrap(); let mut b = vec![]; z.by_name(name).unwrap().read_to_end(&mut b).unwrap(); b }
fn names(p: &Path) -> Vec<String> { zip::ZipArchive::new(std::fs::File::open(p).unwrap()).unwrap().file_names().map(|n| n.unwrap().to_string()).collect() }
/// An item with this file, linked where it is outside the library.
fn linked(l: &Lib, file: &str) -> (tempfile::TempDir, std::path::PathBuf, Value) {
    let d = tempfile::tempdir().unwrap();
    let p = pinakes_core::digital::real(d.path()).unwrap().join(file);
    std::fs::copy(fixtures().join(file), &p).unwrap();
    let b = l.post("/api/digital/new", json!({ "percorso": p, "collega": true }));
    (d, p, b)
}
fn row<'a>(v: &'a Value, k: &str) -> &'a Value { v["campi"].as_array().unwrap().iter().find(|x| x["campo"] == k).unwrap_or(&Value::Null) }
/// The files of the library that belong to something: what is no longer named goes away an hour later.
fn kept(l: &Lib) -> Vec<std::path::PathBuf> {
    let c = l.0.db();
    let v: Vec<String> = c.prepare("SELECT posto FROM digitali WHERE collegato = 0 UNION ALL SELECT originale FROM digitali WHERE originale LIKE 'e%'").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap();
    v.iter().map(|n| l.1.join("digitali").join(n)).inspect(|p| assert!(p.exists())).collect()
}

#[test]
fn what_is_written_is_what_the_file_says_and_the_original_is_not_touched() {
    let l = lib();
    let (_d, p, b) = linked(&l, "pinocchio.epub");
    let (was, id, f) = (digest(&p), b["id"].as_i64().unwrap(), b["digitali"][0]["id"].as_i64().unwrap());
    let u = format!("/api/digital/{f}/data");
    assert!(l.get(&u)["campi"].as_array().unwrap().iter().all(|x| x["uguale"] == true), "{}", l.get(&u));
    l.put(&format!("/api/books/{id}"), json!({ "titolo": "Pinocchio & <altri>", "sottotitolo": "Nuovo", "autori": [{ "nome": "Collodi, Carlo", "ruolo": "principale" }, { "nome": "Anna Bianchi", "ruolo": "traduttore" }],
        "collana": "Burattini", "numero_serie": "3", "parole_chiave": "legno, balena", "anno_pubblicazione": 1901, "lingua": "English", "isbn13": "9788804671893", "descrizione": "Riga uno.\n\nRiga due." }));
    let v = l.get(&u);
    for k in ["titolo", "sottotitolo", "autori", "collana", "parole_chiave", "anno_pubblicazione", "lingua", "isbn", "descrizione"] { assert_eq!(row(&v, k)["uguale"], false, "{k}: {}", row(&v, k)); }
    let all = ["titolo", "sottotitolo", "autori", "collana", "parole_chiave", "anno_pubblicazione", "lingua", "isbn", "descrizione"];
    let v = l.post(&u, json!({ "nel_file": all }));
    for k in all { assert_eq!(row(&v, k)["uguale"], true, "{k}: {}", row(&v, k)); }
    assert_eq!((&v["originale"], &v["collegato"]), (&json!(true), &json!(0)));
    assert_eq!(digest(&p), was, "the file of the owner is where it was, as it was");
    // the new one holds everything else as it was
    let now = kept(&l);
    assert_eq!(now.len(), 1);
    assert_eq!(names(&now[0])[0], "mimetype");
    for n in names(&p).iter().filter(|n| !n.ends_with(".opf")) { assert_eq!(part(&now[0], n), part(&p, n), "{n}"); }
    // written twice, the original is still the first one, and nothing is left behind
    l.put(&format!("/api/books/{id}"), json!({ "titolo": "Ancora" }));
    l.post(&u, json!({ "nel_file": ["titolo"] }));
    assert_eq!(kept(&l).len(), 1);
    let copy = pinakes_core::copies::write(&l.1, &l.0.db(), "prova").unwrap();
    assert!(!digest(&l.1.join("copie").join(copy)).windows(12).any(|w| p.to_str().unwrap().as_bytes().starts_with(w)), "a copy does not say where it was");
    l.post(&format!("/api/digital/{f}/original"), Value::Null);
    let x = l.get(&format!("/api/books/{id}"))["digitali"][0].clone();
    assert_eq!((&x["collegato"], &x["originale"], kept(&l).len()), (&json!(1), &json!(false), 0));
    assert_eq!(row(&l.get(&u), "titolo")["file"], "Le avventure di Pinocchio");
}

#[test]
fn a_copied_file_keeps_its_original_until_it_is_let_go() {
    let l = lib();
    let b = l.post("/api/digital/new", json!({ "percorso": fixtures().join("pinocchio.epub") }));
    let (id, f) = (b["id"].as_i64().unwrap(), b["digitali"][0]["id"].as_i64().unwrap());
    l.put(&format!("/api/books/{id}"), json!({ "titolo": "Altro" }));
    l.post(&format!("/api/digital/{f}/data"), json!({ "nel_file": ["titolo"] }));
    assert_eq!(kept(&l).len(), 2);
    // a copy of the library carries both
    let z = l.1.join("copia.zip");
    pinakes_core::exchange::backup_to(&l.0, &z).unwrap();
    assert_eq!(names(&z).iter().filter(|n| n.starts_with("digitali/")).count(), 2);
    l.del(&format!("/api/digital/{f}/original"));
    assert_eq!((kept(&l).len(), l.get(&format!("/api/digital/{f}/data"))["originale"].clone()), (1, json!(false)));
    assert_eq!(l.call("POST", &format!("/api/digital/{f}/original"), Value::Null).0, 404);
}

#[test]
fn the_file_may_be_right() {
    let l = lib();
    let (_d, _p, b) = linked(&l, "pinocchio.epub");
    let (id, f) = (b["id"].as_i64().unwrap(), b["digitali"][0]["id"].as_i64().unwrap());
    l.put(&format!("/api/books/{id}"), json!({ "titolo": "Sbagliato", "autori": [{ "nome": "Chi Colora", "ruolo": "colorista" }], "collana": null, "numero_serie": null }));
    l.post(&format!("/api/digital/{f}/data"), json!({ "nella_biblioteca": ["titolo", "autori", "collana", "copertina"] }));
    let b = l.get(&format!("/api/books/{id}"));
    assert_eq!((&b["titolo"], &b["collana"], &b["numero_serie"]), (&json!("Le avventure di Pinocchio"), &json!("Classici"), &json!("2")));
    let who: Vec<_> = b["autori"].as_array().unwrap().iter().map(|a| a["ruolo"].as_str().unwrap()).collect();
    assert!(who.contains(&"principale") && who.contains(&"illustratore") && who.contains(&"colorista"), "{who:?}");
    assert!(kept(&l).is_empty(), "the file is only read");
    assert_eq!(l.call("POST", &format!("/api/digital/{f}/data"), json!({ "nel_file": ["titolo"], "nella_biblioteca": ["titolo"] })).0, 422);
}

#[test]
fn a_cover_goes_into_the_file_in_the_kind_it_expects() {
    let l = lib();
    let (_d, p, b) = linked(&l, "pinocchio.epub");
    let f = b["digitali"][0]["id"].as_i64().unwrap();
    let was = part(&p, &names(&p).into_iter().find(|n| n.ends_with("copertina.png")).unwrap());
    let mut img = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(60, 90, image::Rgb([10, 200, 30]))).write_to(&mut img, image::ImageFormat::Jpeg).unwrap();
    l.send(&format!("/api/books/{}/cover", b["id"]), &img.into_inner());
    let v = l.post(&format!("/api/digital/{f}/data"), json!({ "nel_file": ["copertina"] }));
    let n = names(&kept(&l)[0]).into_iter().find(|n| n.ends_with("copertina.png")).unwrap();
    let now = part(&kept(&l)[0], &n);
    assert!(now != was && now.starts_with(b"\x89PNG"), "{v}");
}

#[test]
fn what_cannot_be_written_is_said_and_a_description_can_stand_beside() {
    let l = lib();
    let b = l.post("/api/digital/new", json!({ "percorso": fixtures().join("dante.pdf") }));
    let f = b["digitali"][0]["id"].as_i64().unwrap();
    assert_eq!(l.get(&format!("/api/digital/{f}/data"))["modificabile"], false);
    assert_eq!(l.call("POST", &format!("/api/digital/{f}/data"), json!({ "nel_file": ["titolo"] })).0, 422);
    let bytes = l.file(&format!("/api/digital/{f}/opf"));
    // the program itself reads it back
    let p = l.1.join("x.opf");
    std::fs::write(&p, bytes).unwrap();
    let r = l.post("/api/digital/read", json!({ "percorso": p }));
    for k in ["titolo", "isbn13"] { assert_eq!(r["libro"][k], b[k], "{k}"); }
    assert_eq!(r["libro"]["autori"][0]["nome"], b["autori"][0]["nome"]);
}
