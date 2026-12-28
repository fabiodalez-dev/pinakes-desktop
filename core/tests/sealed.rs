//! Copies that only a passphrase opens: the age format (age-encryption.org/v1), written and read in a stream.
mod common;
use common::*;
use pinakes_core::{copies, exchange, sealed};
use serde_json::{json, Value};
use std::io::Cursor;

const WORD: &str = "cavallo pila graffetta è";

fn seal(plain: &[u8], word: &str) -> Vec<u8> { sealed::seal(&mut Cursor::new(plain), vec![], word).unwrap() }
fn open(file: &[u8], word: &str) -> Result<Vec<u8>, pinakes_core::Error> { let mut out = vec![]; sealed::open(Cursor::new(file), &mut out, word).map(|_| out) }
/// Something that is not the same twice in any of its 64 KiB pieces.
fn noise(n: usize) -> Vec<u8> { (0..n).map(|i| (i * 31 + i / 251) as u8).collect() }
/// Where the pieces sealed one by one begin: after the header and the sixteen bytes that follow it.
fn body(file: &[u8]) -> usize { file.windows(5).position(|w| w == b"\n--- ").map(|i| i + file[i + 1..].iter().position(|b| *b == b'\n').unwrap() + 2).unwrap() + 16 }

#[test]
fn what_is_sealed_comes_back_letter_by_letter() {
    for n in [0, 1, 65536, 65537, 200_000] {
        let (plain, file) = (noise(n), seal(&noise(n), WORD));
        assert!(sealed::is(&file) && file.starts_with(b"age-encryption.org/v1\n-> scrypt "), "{n}: the header everybody reads");
        assert!(n < 64 || !file.windows(64).any(|w| w == &plain[..64]), "{n}: nothing of it in clear");
        assert_eq!(open(&file, WORD).unwrap(), plain, "{n}");
    }
    assert!(!sealed::is(b"PK\x03\x04") && !sealed::is(b"") && !sealed::is(b"age-encryption.org/v2\n"));
    // the same words twice are two files that have nothing in common after the header
    let (a, b) = (seal(b"uno", WORD), seal(b"uno", WORD));
    assert_ne!(a[a.len() - 16..], b[b.len() - 16..]);
}

#[test]
fn a_wrong_passphrase_is_not_a_damaged_file() {
    let file = seal(&noise(200_000), WORD);
    let said = |r: Result<Vec<u8>, pinakes_core::Error>| { let e = r.unwrap_err(); (e.status, e.msg, e.data["parola"].clone()) };
    for w in ["cavallo pila graffetta e", "Cavallo pila graffetta è", " cavallo pila graffetta è", "altra cosa del tutto"] {
        assert_eq!(said(open(&file, w)), (422, "La parola non è quella giusta.".into(), json!("errata")), "{w}");
    }
    assert_eq!(said(open(&file, "")).2, json!("manca"));
    // a letter changed in what was sealed: the passphrase is right, the file is not
    let mut bad = file.clone();
    let at = body(&file) + 70_000;
    bad[at] ^= 1;
    let e = open(&bad, WORD).unwrap_err();
    assert_eq!((e.status, e.msg.as_str(), &e.data["parola"]), (422, "La copia cifrata è danneggiata o incompleta.", &Value::Null));
    // the same letters composed in the other way a keyboard may give them are the same passphrase
    assert!(open(&seal(b"x", "la citta\u{300} vecchia"), "la citt\u{e0} vecchia").is_ok());
    // too short a one is not taken
    assert_eq!(sealed::seal(&mut Cursor::new(b"x"), vec![], "corta").unwrap_err().status, 422);
}

#[test]
fn a_file_cut_short_is_refused_wherever_it_is_cut() {
    let (plain, piece) = (noise(200_000), 65536 + 16);
    let file = seal(&plain, WORD);
    let start = body(&file);
    assert_eq!(file.len(), start + plain.len() + 16 * 4, "three whole pieces and a last one");
    // in the header, after it, inside a piece, right at the end of one, a byte before the end
    for cut in [10, start - 20, start - 1, start, start + 1000, start + piece, start + 2 * piece, start + 3 * piece, file.len() - 1] {
        let mut out = vec![];
        let e = sealed::open(Cursor::new(&file[..cut]), &mut out, WORD).unwrap_err();
        assert_eq!((e.status, e.msg.as_str()), (422, "La copia cifrata è danneggiata o incompleta."), "cut at {cut}");
    }
    // and one with something added after its end
    let mut more = file.clone();
    more.extend_from_slice(b"ancora");
    assert!(open(&more, WORD).is_err());
}

/// `fixtures/age-1.3.1.age` was written by the reference tool, `age` 1.3.1: what it writes is read here.
#[test]
fn a_file_of_the_age_tool_is_read() {
    let file = std::fs::read(fixtures().join("age-1.3.1.age")).unwrap();
    assert_eq!(open(&file, "una parola per le prove").unwrap(), b"Scritto da age 1.3.1, letto da Pinakes Desktop.\n");
    assert_eq!(open(&file, "un'altra").unwrap_err().msg, "La parola non è quella giusta.");
}

/// The other way round needs the tool on this computer: `cargo test -p pinakes-core --test sealed -- --ignored`.
#[test]
#[ignore = "needs age and age-plugin-batchpass installed"]
fn the_age_tool_reads_a_file_written_here() {
    let dir = tempfile::tempdir().unwrap();
    let (f, plain) = (dir.path().join("prova.age"), noise(150_000));
    std::fs::write(&f, seal(&plain, WORD)).unwrap();
    let out = std::process::Command::new("age").args(["-d", "-j", "batchpass"]).arg(&f).env("AGE_PASSPHRASE", WORD).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.stdout, plain);
}

// ---- whole copies ------------------------------------------------------------

fn library() -> Lib {
    let l = lib();
    for t in ["Uno", "Due"] { let i = l.book(json!({ "titolo": t })); l.send(&format!("/api/books/{i}/cover"), PNG); }
    l
}
fn word(w: &str) -> String { url::form_urlencoded::byte_serialize(w.as_bytes()).collect() }
/// The whole copy, sealed: asked as the page asks it, with the passphrase in what is sent.
fn sealed_copy(l: &Lib, w: &str) -> Vec<u8> {
    match l.0.handle(pinakes_core::Req::new("POST", "/api/backup", json!({ "parola": w, "digitali": true }).to_string().into_bytes())) {
        pinakes_core::Reply::File { name, bytes, .. } => { assert!(name.ends_with(".zip.age"), "{name}"); bytes }
        pinakes_core::Reply::Json(s, v) => panic!("{s} {v}"),
        _ => panic!(),
    }
}

#[test]
fn a_sealed_copy_brings_everything_back_and_only_with_its_passphrase() {
    let (l, new) = (library(), lib());
    let file = sealed_copy(&l, WORD);
    assert!(sealed::is(&file) && !file.windows(4).any(|w| w == b"PK\x03\x04") && !file.windows(13).any(|w| w == b"biblioteca.db"), "nothing says what is inside");
    assert_eq!(open(&file, WORD).unwrap()[..4], *b"PK\x03\x04", "inside there is the copy as it has always been");
    new.book(json!({ "titolo": "Mio" }));
    // without the passphrase, and with another: this library stays as it is, and the answer says which of the two
    for (q, said) in [("", "manca"), ("?parola=sbagliata+del+tutto", "errata")] {
        let (s, v) = new.send(&format!("/api/restore{q}"), &file);
        assert_eq!((s, &v["data"]["parola"]), (422, &json!(said)), "{v}");
        assert_eq!(new.titles("/api/books"), ["Mio"]);
    }
    assert!(!std::fs::read_dir(&new.1).unwrap().flatten().any(|f| f.file_name().to_string_lossy().ends_with(".tmp")), "nothing is left behind");
    let (s, v) = new.send(&format!("/api/restore?parola={}", word(WORD)), &file);
    assert_eq!((s, &v["libri"]), (200, &json!(2)), "{v}");
    let mut got = new.titles("/api/books");
    got.sort();
    assert_eq!(got, ["Due", "Uno"]);
    assert_eq!(new.file("/api/covers/1"), PNG);
    assert!(!std::fs::read_dir(&new.1).unwrap().flatten().any(|f| f.file_name().to_string_lossy().ends_with(".tmp")));
}

#[test]
fn a_sealed_copy_cut_short_replaces_nothing() {
    let (l, new) = (library(), lib());
    let file = sealed_copy(&l, WORD);
    let mine = new.book(json!({ "titolo": "Mio" }));
    new.send(&format!("/api/books/{mine}/cover"), PNG);
    let before: Vec<String> = { let mut v: Vec<String> = std::fs::read_dir(new.1.join("copertine")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
    let mut bad = file.clone();
    let at = bad.len() - 40;
    bad[at] ^= 0x10;
    for f in [&file[..file.len() / 2], &file[..file.len() - 1], &bad[..]] {
        let (s, v) = new.send(&format!("/api/restore?parola={}", word(WORD)), f);
        assert_eq!((s, v["error"].as_str().unwrap()), (422, "La copia cifrata è danneggiata o incompleta."), "{v}");
        assert_eq!(new.titles("/api/books"), ["Mio"]);
    }
    let after: Vec<String> = { let mut v: Vec<String> = std::fs::read_dir(new.1.join("copertine")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
    assert_eq!(after, before, "no picture of the copy is left here");
    assert!(new.get("/api/copies")["items"].as_array().unwrap().iter().all(|c| c["motivo"] != "ripristino"), "nothing was about to be replaced");
}

#[test]
fn a_library_of_an_older_version_comes_back_through_a_sealed_copy() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    for old in ["library-0.2.0.db", "library-0.5.0.db", "library-schema-9.db"] {
        // as that version wrote it: the file of the library in an archive, sealed afterwards
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        z.start_file("biblioteca.db", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&std::fs::read(fixtures().join(old)).unwrap()).unwrap();
        let f = dir.path().join(format!("{old}.zip.age"));
        std::fs::write(&f, seal(&z.finish().unwrap().into_inner(), WORD)).unwrap();
        let had: i64 = rusqlite::Connection::open(fixtures().join(old)).unwrap().query_row("SELECT count(*) FROM libri WHERE deleted_at IS NULL", [], |r| r.get(0)).unwrap();
        let l = lib();
        assert_eq!(exchange::restore_file_with(&l.0, &f, None).unwrap_err().data["parola"], "manca", "{old}");
        let v = exchange::restore_file_with(&l.0, &f, Some(WORD)).unwrap();
        assert_eq!(v["libri"], had, "{old}");
        assert_eq!(l.get("/api/books?per=1")["total"], had, "{old}");
        // and it is a library of today: a new book goes in
        l.book(json!({ "titolo": "Dopo il ritorno" }));
    }
}

/// What belongs to this computer is not in a sealed copy either, and is not taken from one prepared elsewhere.
#[test]
fn the_keys_of_this_computer_are_not_taken_from_a_sealed_copy() {
    use std::io::Write;
    let other = lib();
    other.book(json!({ "titolo": "Di un altro" }));
    other.put("/api/settings", json!({ "google_key": "SUA" }));
    other.put("/api/copies/secret", json!({ "parola": "la parola di un altro" }));
    // made by the program, it does not have them
    let file = sealed_copy(&other, WORD);
    let zip = open(&file, WORD).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("dentro.db");
    std::io::copy(&mut zip::ZipArchive::new(Cursor::new(&zip)).unwrap().by_name("biblioteca.db").unwrap(), &mut std::fs::File::create(&db).unwrap()).unwrap();
    let inside: Vec<String> = rusqlite::Connection::open(&db).unwrap().prepare("SELECT chiave FROM impostazioni").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    for k in ["google_key", "copie_parola", "copie_cifrate", "copie_verifica"] { assert!(!inside.contains(&k.to_string()), "{k} left with the copy: {inside:?}"); }
    // prepared by somebody else, it has: where to ask, with which key, and the passphrase of their copies
    copies::clean(&other.0.db(), &dir.path().join("sua.db")).unwrap();
    rusqlite::Connection::open(dir.path().join("sua.db")).unwrap().execute_batch("INSERT INTO impostazioni (chiave, valore) VALUES ('custom_url', 'https://altrove.example/{isbn}'), ('google_key', 'SUA'), ('rete_password', 'sua'), ('copie_parola', 'la loro'), ('copie_cifrate', '1'), ('copie_verifica', '{\"esiti\":{}}')").unwrap();
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    z.start_file("biblioteca.db", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(&std::fs::read(dir.path().join("sua.db")).unwrap()).unwrap();
    let theirs = seal(&z.finish().unwrap().into_inner(), WORD);
    let keys = |l: &Lib| -> Vec<(String, String)> { l.0.db().prepare("SELECT chiave, valore FROM impostazioni WHERE chiave IN ('custom_url', 'google_key', 'rete_password', 'copie_parola', 'copie_cifrate') ORDER BY chiave").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect() };
    let l = lib();
    l.put("/api/settings", json!({ "google_key": "MIA" }));
    assert_eq!(l.send(&format!("/api/restore?parola={}", word(WORD)), &theirs).0, 200);
    assert_eq!((l.titles("/api/books"), keys(&l)), (vec!["Di un altro".to_string()], vec![("google_key".to_string(), "MIA".to_string())]));
    // and the one who seals their own copies keeps their own passphrase
    let l = lib();
    l.put("/api/copies/secret", json!({ "parola": "la mia parola lunga" }));
    assert_eq!(l.send(&format!("/api/restore?parola={}", word(WORD)), &theirs).0, 200);
    assert_eq!(keys(&l), [("copie_cifrate".to_string(), "1".to_string()), ("copie_parola".to_string(), "la mia parola lunga".to_string())]);
    assert!(!l.get("/api/settings").to_string().contains("la mia parola lunga") && !l.get("/api/copies").to_string().contains("la mia parola lunga"), "never shown again");
}

#[test]
fn the_copies_of_the_week_are_sealed_when_asked() {
    let l = library();
    let out = tempfile::tempdir().unwrap();
    l.put("/api/settings", json!({ "cartella_copie": out.path() }));
    let names = || { let mut v: Vec<String> = std::fs::read_dir(out.path()).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    l.post("/api/copies/external", json!({ "ora": true }));
    assert_eq!(names(), [format!("pinakes-automatica-{today}.zip")]);
    // too short, or not the same twice as the page asks: nothing changes
    assert_eq!(l.no("PUT", "/api/copies/secret", json!({ "parola": "corta" })).0, 422);
    assert_eq!(l.get("/api/copies")["cifrate"], false);
    assert_eq!(l.put("/api/copies/secret", json!({ "parola": WORD }))["cifrate"], true);
    let made = l.post("/api/copies/external", json!({ "ora": true }));
    assert_eq!(names(), [format!("pinakes-automatica-{today}.zip.age")], "the one in clear of the same day goes: {made}");
    let file = std::fs::read(out.path().join(&names()[0])).unwrap();
    assert!(sealed::is(&file) && open(&file, WORD).is_ok());
    assert!(!std::fs::read_dir(&l.1).unwrap().flatten().any(|f| f.file_name().to_string_lossy().ends_with(".tmp")), "the one in clear made on the way is gone");
    // it comes back with the passphrase kept here, and with none from elsewhere
    let new = lib();
    assert_eq!(exchange::restore_file_with(&new.0, &out.path().join(&names()[0]), Some(WORD)).unwrap()["libri"], 2);
    // switched off, the next one is in clear again; the sealed ones stay what they are
    assert_eq!(l.put("/api/copies/secret", json!({ "parola": "" }))["cifrate"], false);
    assert!(l.0.db().query_row("SELECT count(*) FROM impostazioni WHERE chiave IN ('copie_parola', 'copie_cifrate') AND valore <> ''", [], |r| r.get::<_, i64>(0)).unwrap() == 0, "the passphrase is forgotten");
    l.post("/api/copies/external", json!({ "ora": true }));
    assert_eq!(names(), [format!("pinakes-automatica-{today}.zip")]);
}
