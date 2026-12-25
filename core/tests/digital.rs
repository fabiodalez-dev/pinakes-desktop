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

fn read(l: &Lib, n: &str) -> Value { l.post("/api/digital/read", json!({ "percorso": fix(n) })) }

#[test]
fn a_file_says_what_it_is() {
    let l = lib();
    let v = read(&l, "pinocchio.epub");
    let b = &v["libro"];
    assert_eq!((&b["titolo"], &b["sottotitolo"], &b["isbn13"], &b["anno_pubblicazione"], &b["collana"], &b["numero_serie"]), (&json!("Le avventure di Pinocchio"), &json!("Storia di un burattino"), &json!("9788807900082"), &json!(1883), &json!("Classici"), &json!("2")), "{b}");
    assert_eq!((&b["autori"], &b["descrizione"]), (&json!([{ "nome": "Carlo Collodi", "ruolo": "principale" }, { "nome": "Enrico Mazzanti", "ruolo": "illustratore" }]), &json!("Un pezzo di legno che parla.")));
    assert!(v["anteprima"].as_str().unwrap().starts_with("data:image/jpeg;base64,") && v["protetto"] == false && v["gia"] == json!([]));
    let b = read(&l, "fumetto.cbz")["libro"].clone();
    assert_eq!((&b["titolo"], &b["collana"], &b["numero_serie"], &b["numero_pagine"], &b["tipo_media"]), (&json!("La luna di carta"), &json!("Notturni"), &json!("4"), &json!(4), &json!("fumetto")));
    let b = read(&l, "dante.pdf")["libro"].clone();
    assert_eq!((&b["titolo"], &b["autori"][0]["nome"], &b["isbn13"], &b["numero_pagine"]), (&json!("La divina commedia"), &json!("Dante Alighieri"), &json!("9788804671893"), &json!(5)), "{b}");
    let b = read(&l, "pascal.mobi")["libro"].clone();
    assert_eq!((&b["titolo"], &b["autori"][0]["nome"], &b["isbn13"], &b["anno_pubblicazione"]), (&json!("Il fu Mattia Pascal"), &json!("Luigi Pirandello"), &json!("9788804671862"), &json!(1904)), "{b}");
    let b = read(&l, "canne.fb2")["libro"].clone();
    assert_eq!((&b["titolo"], &b["autori"][0]["nome"], &b["collana"], &b["editori"][0]["nome"]), (&json!("Canne al vento"), &json!("Grazia Deledda"), &json!("Sardegna"), &json!("Treves")), "{b}");
    assert_eq!(l.get("/api/books?desiderata=")["total"], 0, "looking adds nothing");
}

#[test]
fn a_file_becomes_an_item_with_its_cover() {
    let l = lib();
    let b = l.post("/api/digital/new", json!({ "arrivo": arrive(&l, &std::fs::read(fix("pinocchio.epub")).unwrap()), "nome": "pinocchio.epub" }));
    assert!(b["titolo"] == "Le avventure di Pinocchio" && b["copertina"].is_string() && b["editori"][0]["nome"] == "Felice Paggi" && b["digitali"][0]["formato"] == "epub", "{b}");
    assert!(kept(&l).len() == 1);
    // the same file again, the same book in another format, and a book that is not here
    let v = read(&l, "pinocchio.epub")["gia"].clone();
    assert_eq!((&v[0]["id"], &v[0]["perche"], v.as_array().unwrap().len()), (&b["id"], &json!("file"), 1), "{v}");
    let paper = l.book(json!({ "titolo": "Canne al vento", "autori": [{ "nome": "Grazia Deledda" }] }));
    assert_eq!((&read(&l, "canne.fb2")["gia"][0]["id"], &read(&l, "canne.fb2")["gia"][0]["perche"]), (&json!(paper), &json!("libro")));
    assert_eq!(read(&l, "fumetto.cbz")["gia"], json!([]));
    // the description beside a book is enough to make the item, and is no file to read
    let opf = l.1.join("metadata.opf");
    std::fs::write(&opf, r#"<package><metadata><dc:title>Solo carta</dc:title><dc:creator opf:role="aut">Ada Neri</dc:creator><meta name="calibre:series" content="Prove"/><meta name="calibre:series_index" content="1.5"/></metadata></package>"#).unwrap();
    let b = l.post("/api/digital/new", json!({ "percorso": opf }));
    assert_eq!((&b["titolo"], &b["collana"], &b["numero_serie"], &b["digitali"]), (&json!("Solo carta"), &json!("Prove"), &json!("1.5"), &json!([])), "{b}");
    assert!(opf.is_file());
}

/// A zip with these parts.
fn pack(to: &Path, parts: &[(&str, &[u8])]) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(to).unwrap());
    for (n, b) in parts { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); std::io::Write::write_all(&mut z, b).unwrap(); }
    z.finish().unwrap();
}

#[test]
fn a_bad_book_does_no_harm() {
    let l = lib();
    let at = |n: &str| l.1.join(n);
    let go = |p: &Path| match l.0.handle(Req::new("POST", "/api/digital/read", json!({ "percorso": p }).to_string().into_bytes())) { Reply::Json(s, v) => (s, v), _ => panic!() };
    let cont = |p: &str| format!(r#"<container><rootfiles><rootfile full-path="{p}"/></rootfiles></container>"#);
    // a way out of the pack leads nowhere, and what is locked is said
    let opf = r#"<package><metadata><dc:title>Furbo</dc:title><meta name="cover" content="c"/></metadata><manifest><item id="c" href="../../../biblioteca.db" media-type="image/png"/></manifest></package>"#;
    let enc = r#"<encryption><EncryptedData><EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/></EncryptedData></encryption>"#;
    pack(&at("furbo.epub"), &[("META-INF/container.xml", cont("a/b.opf").as_bytes()), ("a/b.opf", opf.as_bytes()), ("META-INF/encryption.xml", enc.as_bytes())]);
    let (s, v) = go(&at("furbo.epub"));
    assert!(s == 200 && v["libro"]["titolo"] == "Furbo" && v["anteprima"].is_null() && v["protetto"] == true, "{v}");
    // a few bytes that unfold into hundreds of megabytes stop at the limit
    let zeros = vec![b' '; 60 << 20];
    pack(&at("bomba.epub"), &[("META-INF/container.xml", cont("b.opf").as_bytes()), ("b.opf", &zeros)]);
    let (s, v) = go(&at("bomba.epub"));
    assert!(s == 200 && v["libro"]["titolo"] == "bomba", "what cannot be understood keeps the name of its file: {s} {v}");
    // cut in two, or full of brackets
    let whole = std::fs::read(fix("dante.pdf")).unwrap();
    std::fs::write(at("rotto.pdf"), &whole[..whole.len() / 2]).unwrap();
    std::fs::write(at("tante.fb2"), format!("<FictionBook>{}", "<a>".repeat(200_000))).unwrap();
    for n in ["rotto.pdf", "tante.fb2"] { let (s, v) = go(&at(n)); assert!(s < 500, "{n}: {s} {v}"); }
}

#[test]
fn what_is_opened_is_named_for_what_it_is() {
    let l = lib();
    let b = l.book(json!({ "titolo": "A" }));
    // a book under the name of a program
    let id = l.post("/api/digital", json!({ "libro_id": b, "arrivo": arrive(&l, &std::fs::read(fix("dante.pdf")).unwrap()), "nome": "dante.exe" }));
    assert_eq!(id["nome"], "dante.exe.pdf");
    let out = l.1.join("dante.exe");
    std::fs::copy(fix("dante.pdf"), &out).unwrap();
    let id = link(&l, b, &out)["id"].as_i64().unwrap();
    assert_eq!(digital::file(&l.0, id).unwrap_err().status, 422, "the system goes by the name");
    // and a program that took the place of a book
    let own = l.1.join("fuori.pdf");
    std::fs::copy(fix("dante.pdf"), &own).unwrap();
    let id = link(&l, b, &own)["id"].as_i64().unwrap();
    assert_eq!(digital::file(&l.0, id).unwrap().1, own);
    std::fs::write(&own, b"MZ un programma").unwrap();
    assert_eq!(digital::file(&l.0, id).unwrap_err().status, 422);
    assert_eq!(l.no("GET", &format!("/api/digital/{id}/file"), Value::Null).0, 422);
    assert_eq!(l.no("POST", &format!("/api/digital/{id}/keep"), Value::Null).0, 422);
}

#[test]
fn a_path_from_another_library_waits_for_who_sits_here() {
    let l = lib();
    let b = l.book(json!({ "titolo": "A" }));
    let own = l.1.join("fuori.pdf");
    std::fs::copy(fix("dante.pdf"), &own).unwrap();
    let id = link(&l, b, &own)["id"].clone();
    let kept = put(&l, b, "pinocchio.epub")["id"].clone();
    for p in [r"\\server\libri\a.pdf", r"\\.\pipe\a.pdf", r"\\?\C:\a.pdf", "//server/a.pdf", "/dev/zero", "a.pdf"] {
        l.0.db().execute("INSERT INTO digitali (libro_id, posto, collegato, nome, formato, dimensione, impronta) VALUES (?1, ?2, 1, 'z.pdf', 'pdf', 1, 'x')", (b, p)).unwrap();
    }
    l.0.db().execute("UPDATE digitali SET nome = 'pinocchio.exe' WHERE id = ?", [kept.as_i64()]).unwrap();
    std::fs::create_dir(l.1.join("altrove")).unwrap();
    let zip = l.1.join("altrove/copia.zip");
    exchange::backup_to(&l.0, &zip).unwrap();
    let new = lib();
    exchange::restore_file(&new.0, &zip).unwrap();
    let f = new.get(&format!("/api/books/{b}"))["digitali"].clone();
    assert_eq!(f.as_array().unwrap().len(), 8, "every record is still there");
    assert_eq!(f.as_array().unwrap().iter().filter(|x| x["da_confermare"] == true && x["si_legge"] == false).count(), 7, "{f}");
    assert_eq!(f.as_array().unwrap().iter().find(|x| x["id"] == kept).unwrap()["nome"], "pinocchio.exe.epub");
    for x in f.as_array().unwrap().iter().filter(|x| x["id"] != kept) {
        assert_eq!(new.no("GET", &format!("/api/digital/{}/file", x["id"]), Value::Null).0, 409, "the file is there, and nobody chose it here");
        assert_eq!(new.no("POST", &format!("/api/digital/{}/keep", x["id"]), Value::Null).0, 409);
        assert!(digital::file(&new.0, x["id"].as_i64().unwrap()).is_err());
    }
    // chosen again, it is a linked file like any other
    assert_eq!(new.no("POST", &format!("/api/digital/{id}/link"), json!({ "percorso": "/dev/zero" })).0, 404);
    new.post(&format!("/api/digital/{id}/link"), json!({ "percorso": own }));
    assert_eq!(new.file(&format!("/api/digital/{id}/file")), std::fs::read(&own).unwrap());
    // where it was chosen the same path stays good, and only that
    exchange::restore_file(&l.0, &zip).unwrap();
    assert_eq!(l.file(&format!("/api/digital/{id}/file")), std::fs::read(&own).unwrap());
    assert_eq!(l.get(&format!("/api/books/{b}"))["digitali"].as_array().unwrap().iter().filter(|x| x["da_confermare"] == true).count(), 6);
}

/// Where the central directory of a small archive says that `name` begins, and how long it says it is.
fn entry(z: &[u8], name: &str) -> (usize, usize) {
    let at = (0..z.len()).filter(|i| z[*i..].starts_with(b"PK\x01\x02") && z[*i + 46..].starts_with(name.as_bytes())).next_back().unwrap();
    (at + 42, at + 20)
}
#[test]
fn a_copy_cannot_fill_the_disk() {
    let l = lib();
    let b = l.book(json!({ "titolo": "A" }));
    put(&l, b, "pinocchio.epub"); put(&l, b, "dante.pdf");
    std::fs::create_dir(l.1.join("altrove")).unwrap();
    let zip = l.1.join("altrove/copia.zip");
    exchange::backup_to(&l.0, &zip).unwrap();
    let good = std::fs::read(&zip).unwrap();
    let n: Vec<String> = kept(&l).iter().map(|n| format!("digitali/{n}")).collect();
    let try_it = |bytes: &[u8]| { let new = lib(); let r = new.0.handle(Req::new("POST", "/api/restore", bytes.to_vec())); let Reply::Json(s, _) = r else { panic!() }; (s, kept(&new).len()) };
    assert_eq!(try_it(&good), (200, 2));
    // two names for the same bytes: written twice, weighed once
    let mut same = good.clone();
    let ((a, sa), (z, sz)) = (entry(&good, &n[0]), entry(&good, &n[1]));
    same.copy_within(a..a + 4, z); same.copy_within(sa - 4..sa + 8, sz - 4);
    assert_eq!(try_it(&same), (422, 0));
    // more than the whole archive
    let mut long = good.clone();
    let more = (good.len() as u32 - 10).to_le_bytes();
    for at in [sa, sz] { long[at..at + 4].copy_from_slice(&more); long[at + 4..at + 8].copy_from_slice(&more); }
    let (s, left) = try_it(&long);
    assert!(s >= 400 && left == 0, "{s} {left}");
    // and what does not fit is not begun
    assert_eq!(digital::room(&l.1, u64::MAX / 2).unwrap_err().status, 507);
    digital::room(&l.1, 1).unwrap();
}
