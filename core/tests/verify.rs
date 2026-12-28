//! A copy is good when it reads back: each is opened as a restore would open it, and the outcome is kept and said.
mod common;
use common::*;
use pinakes_core::{copies, verify};
use serde_json::{json, Value};
use std::io::{Cursor, Read, Write};

fn library() -> Lib {
    let l = lib();
    for t in ["Uno", "Due", "Tre"] { let i = l.book(json!({ "titolo": t, "autori": [{ "nome": "Qualcuno" }] })); l.send(&format!("/api/books/{i}/cover"), PNG); }
    // the first change of a day finds an empty library, which has nothing to copy: here the day begins now
    copies::make(&l.0, &l.0.db(), "giornaliera").unwrap();
    l
}
fn unzip(z: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(z)).unwrap();
    (0..z.len()).map(|i| { let mut f = z.by_index(i).unwrap(); let mut v = vec![]; f.read_to_end(&mut v).unwrap(); (f.name().unwrap().to_string(), v) }).collect()
}
fn rezip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    for (n, b) in files {
        let o = zip::write::SimpleFileOptions::default().compression_method(if n.ends_with(".db") { zip::CompressionMethod::Deflated } else { zip::CompressionMethod::Stored });
        z.start_file(n.as_str(), o).unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap().into_inner()
}
/// The outcome of the verification of what is in `bytes`, written beside nothing in a folder of its own.
fn found(l: &Lib, bytes: &[u8]) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("copia.zip");
    std::fs::write(&f, bytes).unwrap();
    verify::file(&l.0, &f, None).unwrap()
}
fn leftovers(l: &Lib) -> Vec<String> {
    std::fs::read_dir(&l.1).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|n| n.contains(".tmp") || n.ends_with(".parte")).collect()
}
fn kept(l: &Lib) -> Vec<Value> { l.get("/api/copies")["items"].as_array().unwrap().clone() }

#[test]
fn the_copy_of_the_day_is_read_again_as_soon_as_it_is_made() {
    let l = library();
    let all = kept(&l);
    assert_eq!(all.len(), 1, "{all:?}");
    let v = &all[0]["verifica"];
    assert_eq!((&v["ok"], &v["conteggi"]["libri"], &v["versione"], &v["tipo"]), (&json!(true), &json!(3), &json!(10), &json!("automatica")), "{v}");
    assert!(v["quando"].as_str().unwrap().starts_with(&chrono::Local::now().format("%Y-%m-%d").to_string()) && v["byte"].as_u64().unwrap() > 4096);
    let h = l.get("/api/copies/health");
    assert_eq!((&h["stato"], &h["avviso"], &h["giorni"], &h["limite"], &h["ultima"]["nome"], &h["ultima"]["libri"]), (&json!("ok"), &Value::Null, &json!(0), &json!(14), &all[0]["nome"], &json!(3)), "{h}");
    assert_eq!(h, copies::health(&l.0.db()).unwrap(), "the page and whoever asks the function are told the same");
    assert_eq!(leftovers(&l), Vec::<String>::new());
}

#[test]
fn a_library_with_nothing_in_it_has_no_copy_and_nothing_is_said_of_it() {
    let l = lib();
    let v = l.post("/api/copies/verify", json!({}));
    assert_eq!((&v["nome"], &v["esito"], &v["salute"]["stato"], &v["salute"]["avviso"]), (&Value::Null, &Value::Null, &json!("nessuna"), &Value::Null), "{v}");
    assert_eq!((kept(&l).len(), l.get("/api/copies/health")["stato"].clone()), (0, json!("nessuna")));
    // with something in it, asking for the newest makes the copy of the day and reads it back
    l.book(json!({ "titolo": "Il primo" }));
    let v = l.post("/api/copies/verify", json!({}));
    assert_eq!((&v["tipo"], &v["esito"]["ok"], &v["esito"]["conteggi"]["libri"], &v["salute"]["stato"]), (&json!("automatica"), &json!(true), &json!(1), &json!("ok")), "{v}");
    assert!(v["nome"].as_str().unwrap().ends_with("-giornaliera.db") && kept(&l).len() == 1, "{v}");
    assert_eq!(leftovers(&l), Vec::<String>::new());
}

#[test]
fn a_good_copy_says_what_it_holds_and_the_library_is_not_touched() {
    let l = library();
    l.del("/api/books/3");
    let before = (std::fs::read(l.1.join("biblioteca.db")).unwrap(), l.titles("/api/books"));
    // the one made by itself, asked by name and without one
    let name = kept(&l)[0]["nome"].as_str().unwrap().to_string();
    for b in [json!({}), json!({ "nome": name })] {
        let v = l.post("/api/copies/verify", b);
        assert_eq!((&v["nome"], &v["tipo"], &v["esito"]["ok"], &v["rifatta"], &v["salute"]["stato"]), (&json!(name), &json!("automatica"), &json!(true), &Value::Null, &json!("ok")), "{v}");
    }
    // the whole one: every file read to its end, the library opened, each picture found
    let v = found(&l, &l.file("/api/backup"));
    assert_eq!((&v["ok"], &v["voci"], &v["immagini"], &v["immagini_assenti"], &v["versione"]), (&json!(true), &json!(4), &json!(3), &json!(0), &json!(10)), "{v}");
    assert_eq!((&v["conteggi"]["libri"], &v["conteggi"]["autori"], &v["conteggi"]["copie"]), (&json!(2), &json!(1), &json!(3)), "what is in the bin is not counted: {v}");
    assert_eq!(l.no("POST", "/api/copies/verify", json!({ "nome": "../biblioteca.db" })).0, 404);
    assert_eq!((std::fs::read(l.1.join("biblioteca.db")).unwrap() == before.0, l.titles("/api/books")), (true, before.1));
    assert_eq!(leftovers(&l), Vec::<String>::new());
}

#[test]
fn a_copy_cut_short_is_said_bad_and_another_is_made_at_once() {
    let l = library();
    let name = kept(&l)[0]["nome"].as_str().unwrap().to_string();
    let file = l.1.join("copie").join(&name);
    let whole = std::fs::read(&file).unwrap();
    std::fs::write(&file, &whole[..whole.len() / 2]).unwrap();
    let v = l.post("/api/copies/verify", json!({ "nome": name }));
    assert_eq!((&v["esito"]["ok"], v["esito"]["errore"].as_str().unwrap()), (&json!(false), "La biblioteca dentro la copia è danneggiata."), "{v}");
    let new = v["rifatta"].as_str().unwrap().to_string();
    assert!(new.ends_with("-verifica.db") && new != name, "{v}");
    assert_eq!(v["salute"]["stato"], "ok", "the new one reads back: {v}");
    let all = kept(&l);
    let of = |n: &str| all.iter().find(|c| c["nome"] == n).unwrap()["verifica"].clone();
    assert_eq!((of(&name)["ok"].clone(), of(&new)["ok"].clone(), of(&new)["conteggi"]["libri"].clone()), (json!(false), json!(true), json!(3)));
    // one that is not a library at all, and one of a program that does not exist yet
    std::fs::write(&file, b"non sono una biblioteca").unwrap();
    assert_eq!(l.post("/api/copies/verify", json!({ "nome": name }))["esito"]["errore"], "La biblioteca dentro la copia è danneggiata.");
    std::fs::write(&file, &whole).unwrap();
    rusqlite::Connection::open(&file).unwrap().pragma_update(None, "user_version", 99).unwrap();
    assert_eq!(l.post("/api/copies/verify", json!({ "nome": name }))["esito"]["errore"], "Questa biblioteca è stata creata con una versione più recente di Pinakes Desktop. Aggiorna il programma.");
    assert_eq!(leftovers(&l), Vec::<String>::new());
}

#[test]
fn a_whole_copy_that_does_not_read_to_its_end_is_bad() {
    let l = library();
    let z = l.file("/api/backup");
    assert_eq!(found(&l, &z)["ok"], true);
    let cut = found(&l, &z[..z.len() / 2]);
    assert_eq!((&cut["ok"], cut["errore"].as_str().unwrap()), (&json!(false), "Il file è incompleto o danneggiato: non si legge fino in fondo."), "{cut}");
    // one byte of a picture: its sum is no longer the one written beside it
    let at = z.windows(PNG.len()).position(|w| w == PNG).unwrap() + PNG.len() / 2;
    let mut bad = z.clone();
    bad[at] ^= 1;
    let sum = found(&l, &bad);
    assert_eq!((&sum["ok"], sum["errore"].as_str().unwrap()), (&json!(false), "Il file è incompleto o danneggiato: non si legge fino in fondo."), "{sum}");
    assert!(sum["dettaglio"].as_str().unwrap().starts_with("copertine/"), "{sum}");
    // the library in it damaged, with the sum of the archive made right again
    let mut files = unzip(&z);
    // a whole page with its header: damage in the room a page has left is no damage, and where the middle of the file
    // falls changes with every table added
    let page = u16::from_be_bytes([files[0].1[16], files[0].1[17]]) as usize;
    let at = files[0].1.len() / 2 / page * page;
    files[0].1[at..at + page].fill(0xff);
    assert_eq!(found(&l, &rezip(&files))["errore"], "La biblioteca dentro la copia è danneggiata.");
    // anything else, and an archive of something else
    assert_eq!(found(&l, b"ciao")["errore"], "Il file non è una copia di sicurezza di Pinakes Desktop.");
    assert_eq!(found(&l, &rezip(&[("altro.txt".into(), b"ciao".to_vec())]))["errore"], "Il file non è una copia di sicurezza di Pinakes Desktop.");
    assert_eq!(leftovers(&l), Vec::<String>::new());
}

#[test]
fn a_copy_without_a_picture_of_the_library_is_bad() {
    let l = library();
    let files = unzip(&l.file("/api/backup"));
    let gone = files.iter().find(|(n, _)| n.starts_with("copertine/")).unwrap().0.clone();
    let less: Vec<(String, Vec<u8>)> = files.iter().filter(|(n, _)| *n != gone).cloned().collect();
    let v = found(&l, &rezip(&less));
    assert_eq!((&v["ok"], v["errore"].as_str().unwrap(), &v["mancanti"], &v["immagini"], &v["conteggi"]["libri"]), (&json!(false), "Nella copia mancano immagini che la biblioteca ha.", &json!(1), &json!(2), &json!(3)), "{v}");
    // a picture that is not one, where a restore would leave the book without
    let mut fake = files.clone();
    fake.iter_mut().find(|(n, _)| *n == gone).unwrap().1 = b"non sono una immagine".to_vec();
    assert_eq!(found(&l, &rezip(&fake))["errore"], "La copia contiene immagini che non si possono usare.");
    // where the library has lost it too, the copy lacks nothing that is there: it says how many, and is good
    std::fs::remove_file(l.1.join("copertine").join(gone.strip_prefix("copertine/").unwrap())).unwrap();
    let v = found(&l, &l.file("/api/backup"));
    assert_eq!((&v["ok"], &v["immagini"], &v["immagini_assenti"], &v["voci"]), (&json!(true), &json!(2), &json!(1), &json!(3)), "{v}");
    assert_eq!(l.get("/api/copies")["mano"]["immagini_assenti"], 1, "and the page of the copies knows");
}

#[test]
fn a_copy_of_an_older_version_is_opened_as_a_restore_would() {
    let l = library();
    for (old, version) in [("library-0.2.0.db", None), ("library-schema-8.db", Some(8)), ("library-schema-9.db", Some(9))] {
        let had: i64 = rusqlite::Connection::open(fixtures().join(old)).unwrap().query_row("SELECT count(*) FROM libri WHERE deleted_at IS NULL", [], |r| r.get(0)).unwrap();
        let was: i64 = rusqlite::Connection::open(fixtures().join(old)).unwrap().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert!(was < 10 && version.is_none_or(|v| v == was));
        // beside the library, as the program of then left it
        let name = "20200102-030405-aggiornamento.db";
        std::fs::copy(fixtures().join(old), l.1.join("copie").join(name)).unwrap();
        let v = l.post("/api/copies/verify", json!({ "nome": name }));
        assert_eq!((&v["esito"]["ok"], &v["esito"]["versione"], &v["esito"]["conteggi"]["libri"]), (&json!(true), &json!(was), &json!(had)), "{old}: {v}");
        // the file itself is still the one of then: what was brought to today was a copy of it
        assert_eq!(std::fs::read(l.1.join("copie").join(name)).unwrap(), std::fs::read(fixtures().join(old)).unwrap(), "{old}");
        // and in a whole copy
        let v = found(&l, &rezip(&[("biblioteca.db".into(), std::fs::read(fixtures().join(old)).unwrap())]));
        assert_eq!((&v["ok"], &v["versione"], &v["conteggi"]["libri"]), (&json!(true), &json!(was), &json!(had)), "{old}: {v}");
    }
    assert_eq!(leftovers(&l), Vec::<String>::new());
}

#[test]
fn a_trial_of_restore_replaces_nothing() {
    let (l, new) = (library(), lib());
    new.book(json!({ "titolo": "Mio" }));
    let z = l.file("/api/backup");
    let (s, v) = new.send("/api/restore?prova=1", &z);
    assert_eq!((s, &v["ok"], &v["conteggi"]["libri"], &v["immagini"], &v["voci"]), (200, &json!(true), &json!(3), &json!(3), &json!(4)), "{v}");
    assert_eq!(new.titles("/api/books"), ["Mio"]);
    assert!(kept(&new).iter().all(|c| c["motivo"] != "ripristino") && !new.1.join("copertine").read_dir().unwrap().flatten().any(|_| true), "nothing of the copy stays here");
    let (s, v) = new.send("/api/restore?prova=1", &z[..z.len() - 30]);
    assert_eq!((s, &v["ok"], v["errore"].as_str().unwrap()), (200, &json!(false), "Il file è incompleto o danneggiato: non si legge fino in fondo."), "{v}");
    assert_eq!((new.titles("/api/books"), leftovers(&new)), (vec!["Mio".to_string()], vec![]));
}

#[test]
fn the_copy_of_the_week_is_verified_and_looked_at_again() {
    let l = library();
    let out = tempfile::tempdir().unwrap();
    l.put("/api/settings", json!({ "cartella_copie": out.path() }));
    let made = l.post("/api/copies/external", json!({ "ora": true }));
    let name = made["nome"].as_str().unwrap().to_string();
    assert_eq!((&made["esito"]["ok"], &made["esito"]["conteggi"]["libri"], &made["esito"]["immagini"]), (&json!(true), &json!(3), &json!(3)), "{made}");
    let week = |l: &Lib| l.get("/api/copies")["esterne"].as_array().unwrap().clone();
    assert_eq!((week(&l).len(), &week(&l)[0]["nome"], &week(&l)[0]["verifica"]["ok"], &week(&l)[0]["cifrata"]), (1, &json!(name), &json!(true), &json!(false)));
    // within the week nothing is written and nothing is read: the file is the one that was verified
    assert_eq!(l.post("/api/copies/external", json!({})), json!({ "file": null }));
    // somebody, or a program that keeps folders in step, leaves half of it
    let file = out.path().join(&name);
    let whole = std::fs::read(&file).unwrap();
    std::fs::write(&file, &whole[..whole.len() / 2]).unwrap();
    let again = l.post("/api/copies/external", json!({}));
    assert_eq!((&again["rifatta"], &again["esito"]["ok"], &again["nome"]), (&json!(true), &json!(true), &json!(name)), "{again}");
    assert_eq!((found(&l, &std::fs::read(&file).unwrap())["ok"].clone(), l.get("/api/copies/health")["stato"].clone()), (json!(true), json!("ok")));
    // or takes it away
    std::fs::remove_file(&file).unwrap();
    assert_eq!(l.post("/api/copies/external", json!({}))["rifatta"], true);
    assert!(file.is_file());
    // asked by hand, a bad one is made again as well
    std::fs::write(&file, &whole[..whole.len() - 9]).unwrap();
    let v = l.post("/api/copies/verify", json!({ "nome": name }));
    assert_eq!((&v["tipo"], &v["esito"]["ok"], &v["rifatta"], &v["salute"]["stato"]), (&json!("esterna"), &json!(false), &json!(name), &json!("ok")), "{v}");
    // a folder that is no longer there: the copy of the week cannot be made, and it is said until one is
    let (gone, back) = (out.path().join("via"), out.path().join("qui"));
    for d in [&gone, &back] { std::fs::create_dir(d).unwrap(); }
    l.put("/api/settings", json!({ "cartella_copie": gone }));
    std::fs::remove_dir_all(&gone).unwrap();
    assert_eq!(l.no("POST", "/api/copies/external", json!({ "ora": true })).1, "La cartella delle copie non è raggiungibile.");
    let h = l.get("/api/copies/health");
    assert_eq!((h["stato"].as_str().unwrap(), h["avviso"].as_str().unwrap(), h["errore"].as_str().unwrap()), ("fallita", "L’ultima copia di sicurezza non è riuscita.", "La cartella delle copie non è raggiungibile."), "{h}");
    // given up, the folder is not missed any more; taken up again, the copy that could not be made is still wanted
    l.put("/api/settings", json!({ "cartella_copie": "" }));
    assert_eq!(l.get("/api/copies/health")["stato"], "ok");
    l.put("/api/settings", json!({ "cartella_copie": back }));
    assert_eq!(l.get("/api/copies/health")["stato"], "fallita");
    l.post("/api/copies/external", json!({ "ora": true }));
    assert_eq!(l.get("/api/copies/health")["stato"], "ok");
}

#[test]
fn a_copy_that_could_not_be_made_is_said_until_another_is_made() {
    let l = library();
    let name = kept(&l)[0]["nome"].as_str().unwrap().to_string();
    // the times are kept to the second: what fails must fail after the copy that is there
    std::thread::sleep(std::time::Duration::from_millis(1100));
    // where the copies go nothing can be written: a file stands in the place of the folder
    let (dir, aside) = (l.1.join("copie"), l.1.join("copie-da-parte"));
    std::fs::rename(&dir, &aside).unwrap();
    std::fs::write(&dir, b"").unwrap();
    assert!(copies::make(&l.0, &l.0.db(), "importazione").is_err());
    let h = l.get("/api/copies/health");
    assert_eq!((h["stato"].as_str().unwrap(), h["avviso"].as_str().unwrap(), h["errore"].is_string()), ("fallita", "L’ultima copia di sicurezza non è riuscita.", true), "{h}");
    std::fs::remove_file(&dir).unwrap();
    std::fs::rename(&aside, &dir).unwrap();
    // reading the copy of before once more does not make up for the one that is missing
    let v = l.post("/api/copies/verify", json!({ "nome": name }));
    assert_eq!((&v["esito"]["ok"], &v["salute"]["stato"]), (&json!(true), &json!("fallita")), "{v}");
    // asked for the newest, another is made at once, and that ends it
    let v = l.post("/api/copies/verify", json!({}));
    assert!(v["nome"].as_str().unwrap().ends_with("-verifica.db") && v["nome"] != name, "{v}");
    assert_eq!((&v["esito"]["ok"], &v["salute"]["stato"], &v["salute"]["errore"]), (&json!(true), &json!("ok"), &Value::Null), "{v}");
    assert_eq!(leftovers(&l), Vec::<String>::new());
}

#[test]
fn a_sealed_copy_of_the_week_is_verified_with_the_passphrase_kept_here() {
    let l = library();
    let out = tempfile::tempdir().unwrap();
    l.put("/api/settings", json!({ "cartella_copie": out.path() }));
    l.put("/api/copies/secret", json!({ "parola": "una parola lunga e mia" }));
    let made = l.post("/api/copies/external", json!({ "ora": true }));
    let name = made["nome"].as_str().unwrap().to_string();
    assert!(name.ends_with(".zip.age"), "{made}");
    assert_eq!((&made["esito"]["ok"], &made["esito"]["cifrata"], &made["esito"]["conteggi"]["libri"]), (&json!(true), &json!(true), &json!(3)), "{made}");
    let v = l.post("/api/copies/verify", json!({ "nome": name }));
    assert_eq!((&v["esito"]["ok"], &v["esito"]["cifrata"], &v["esito"]["immagini"]), (&json!(true), &json!(true), &json!(3)), "{v}");
    // the passphrase changes: the copy written before is asked for its own, and until then nothing is said of it
    l.put("/api/copies/secret", json!({ "parola": "un'altra parola lunga" }));
    let (s, e) = l.call("POST", "/api/copies/verify", json!({ "nome": name }));
    assert_eq!((s, &e["data"]["parola"]), (422, &json!("errata")), "{e}");
    assert_eq!(l.get("/api/copies")["esterne"][0]["verifica"]["ok"], true, "what was found before stays");
    assert_eq!(l.post("/api/copies/verify", json!({ "nome": name, "parola": "una parola lunga e mia" }))["esito"]["ok"], true);
    // cut short, it is bad whoever asks, and it is made again with the passphrase of now
    let file = out.path().join(&name);
    let whole = std::fs::read(&file).unwrap();
    std::fs::write(&file, &whole[..whole.len() - 100]).unwrap();
    let v = l.post("/api/copies/verify", json!({ "nome": name, "parola": "una parola lunga e mia" }));
    assert_eq!((&v["esito"]["ok"], v["esito"]["errore"].as_str().unwrap(), &v["rifatta"]), (&json!(false), "La copia cifrata è danneggiata o incompleta.", &json!(name)), "{v}");
    assert_eq!(l.post("/api/copies/verify", json!({ "nome": name }))["esito"]["ok"], true);
    assert_eq!(leftovers(&l), Vec::<String>::new());
}

#[test]
fn an_old_copy_and_a_failed_one_are_said() {
    let l = library();
    assert_eq!(lib().get("/api/copies/health")["stato"], "nessuna", "an empty library has nothing to copy, and nothing to be told");
    // three weeks without a change: the newest copy that reads back is of then
    let shift = |l: &Lib, days: i64| {
        let c = l.0.db();
        let mut rec: Value = serde_json::from_str(&c.query_row("SELECT valore FROM impostazioni WHERE chiave = 'copie_verifica'", [], |r| r.get::<_, String>(0)).unwrap()).unwrap();
        for (_, v) in rec["esiti"].as_object_mut().unwrap() { v["fatta"] = json!((chrono::Local::now().naive_local() - chrono::Duration::days(days)).format("%Y-%m-%dT%H:%M:%S").to_string()); }
        c.execute("UPDATE impostazioni SET valore = ? WHERE chiave = 'copie_verifica'", [rec.to_string()]).unwrap();
    };
    shift(&l, 14);
    assert_eq!(l.get("/api/copies/health")["stato"], "ok", "fourteen days are not more than fourteen");
    shift(&l, 21);
    let h = l.get("/api/copies/health");
    assert_eq!((h["stato"].as_str().unwrap(), h["avviso"].as_str().unwrap(), &h["giorni"], &h["errore"]), ("vecchia", "L’ultima copia verificata ha più di 14 giorni.", &json!(21), &Value::Null), "{h}");
    // the outcomes stay on this computer: they are not in a copy, and a library that comes back does not bring its own
    let z = l.file("/api/backup");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("b.db"), &unzip(&z)[0].1).unwrap();
    assert_eq!(rusqlite::Connection::open(dir.path().join("b.db")).unwrap().query_row("SELECT count(*) FROM impostazioni WHERE chiave LIKE 'copie_%'", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    let h = l.get("/api/copies/health");
    assert_eq!((h["stato"].as_str().unwrap(), h["ultima"]["tipo"].as_str().unwrap(), &h["giorni"]), ("ok", "mano", &json!(0)), "the one just saved by hand reads back: {h}");
    assert_eq!(l.send("/api/restore", &z).0, 200);
    assert_eq!(l.get("/api/copies/health")["stato"], "ok");
}
