//! Calibre as another program on this computer: here a small script stands in its place, because it is not on every machine.
#![cfg(unix)]
mod common;
use common::*;
use serde_json::{json, Value};
use std::{os::unix::fs::PermissionsExt, path::{Path, PathBuf}};

/// A folder with programs that answer as those of Calibre do. `script` is what the conversion does with "$1" and "$2".
fn calibre(script: &str) -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let at = pinakes_core::digital::real(d.path()).unwrap();
    for (n, s) in [("ebook-convert", format!("#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'ebook-convert (calibre 7.0)'; exit 0; fi\n{script}\n")), ("ebook-edit", "#!/bin/sh\nprintf x > \"$1.aperto\"\n".into())] {
        std::fs::write(at.join(n), s).unwrap();
        std::fs::set_permissions(at.join(n), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    (d, at)
}
/// A library that finds no Calibre by itself, whoever runs the tests.
fn bare() -> Lib { static ONE: std::sync::Once = std::sync::Once::new(); ONE.call_once(|| std::env::set_var("PINAKES_CALIBRE", "/nessuno")); lib() }
fn item(l: &Lib, file: &str) -> (i64, i64) { let b = l.post("/api/digital/new", json!({ "percorso": fixtures().join(file) })); (b["id"].as_i64().unwrap(), b["digitali"][0]["id"].as_i64().unwrap()) }
fn with(l: &Lib, script: &str) -> tempfile::TempDir { let (d, at) = calibre(script); l.put("/api/program", json!({ "percorso": at })); d }
fn left(l: &Lib) -> Vec<String> { std::fs::read_dir(l.1.join("digitali")).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|n| !n.starts_with('e')).collect() }

#[test]
fn it_is_there_or_it_is_said() {
    let l = bare();
    let (_, f) = item(&l, "dante.pdf");
    assert_eq!(l.get("/api/program")["trovato"], false);
    assert_eq!(l.no("POST", &format!("/api/digital/{f}/convert"), json!({ "formato": "epub" })).0, 409);
    let other = tempfile::tempdir().unwrap();
    std::fs::write(other.path().join("ebook-convert"), "#!/bin/sh\necho altro\n").unwrap();
    std::fs::set_permissions(other.path().join("ebook-convert"), std::fs::Permissions::from_mode(0o755)).unwrap();
    for bad in ["/nessuno".into(), PathBuf::from("ebook-convert"), other.path().to_path_buf()] { assert_eq!(l.no("PUT", "/api/program", json!({ "percorso": bad })).0, 422, "{bad:?}"); }
    // nothing that came into the library is run, whatever it is called
    let (_d, at) = calibre("exit 0");
    std::fs::copy(at.join("ebook-convert"), l.1.join("digitali/ebook-convert")).unwrap();
    assert_eq!(l.no("PUT", "/api/program", json!({ "percorso": l.1.join("digitali") })).0, 422);
    // chosen by one of its programs, and it stays of this computer
    let v = l.put("/api/program", json!({ "percorso": at.join("ebook-convert") }));
    assert_eq!((&v["trovato"], &v["percorso"], &v["editor"]), (&json!(true), &json!(at), &json!(true)));
    let two = bare();
    assert_eq!(two.send("/api/restore", &l.file("/api/backup")).0, 200);
    assert_eq!(two.get("/api/program")["trovato"], false);
}

#[test]
fn a_file_becomes_another_and_the_first_stays() {
    let l = bare();
    let (b, f) = item(&l, "dante.pdf");
    let _d = with(&l, &format!("echo '1% Converting'; echo '67% Running'; cp '{}' \"$2\"", fixtures().join("pinocchio.epub").display()));
    let new = l.post(&format!("/api/digital/{f}/convert"), json!({ "formato": "epub" }));
    assert_eq!((&new["nome"], &new["formato"], &new["collegato"]), (&json!("dante.epub"), &json!("epub"), &json!(0)));
    assert_eq!(l.get(&format!("/api/books/{b}"))["digitali"].as_array().unwrap().len(), 2);
    assert_eq!((left(&l), &l.get("/api/program")["lavoro"]), (vec![], &Value::Null));
    for bad in ["pdf", "exe", "../x"] { assert_eq!(l.no("POST", &format!("/api/digital/{f}/convert"), json!({ "formato": bad })).0, 422); }
}

#[test]
fn a_program_never_hears_the_name_of_a_file() {
    let l = bare();
    let own = tempfile::tempdir().unwrap();
    let (seen, at) = (own.path().join("visti"), own.path().join("cattivo.recipe"));
    // the program chooses what to do from the ending: a recipe would be run
    std::fs::copy(fixtures().join("pinocchio.epub"), &at).unwrap();
    let f = l.post("/api/digital/new", json!({ "percorso": at, "collega": true }))["digitali"][0].clone();
    assert_eq!((&f["formato"], &f["collegato"]), (&json!("epub"), &json!(1)));
    let id = f["id"].as_i64().unwrap();
    let _d = with(&l, &format!("echo \"$1\" >> '{0}'; echo \"$2\" >> '{0}'; cmp -s \"$1\" '{1}' || exit 1; cp '{2}' \"$2\"", seen.display(), at.display(), fixtures().join("dante.pdf").display()));
    assert_eq!(l.post(&format!("/api/digital/{id}/convert"), json!({ "formato": "pdf" }))["formato"], "pdf");
    let said = std::fs::read_to_string(&seen).unwrap();
    let names: Vec<_> = said.lines().map(|x| Path::new(x).file_name().unwrap().to_str().unwrap().to_string()).collect();
    assert_eq!(names, [format!("converte-{id}-in.epub"), format!("converte-{id}.pdf")]);
    assert!(at.exists() && left(&l).is_empty(), "{:?}", left(&l));
    // the same when it goes wrong
    let _d = with(&l, "exit 1");
    assert_eq!(l.no("POST", &format!("/api/digital/{id}/convert"), json!({ "formato": "pdf" })).0, 422);
    assert!(left(&l).is_empty(), "{:?}", left(&l));
}

#[test]
fn what_goes_wrong_leaves_nothing_behind() {
    let l = bare();
    let (b, f) = item(&l, "dante.pdf");
    for script in ["echo rotto; exit 1", "exit 0", "echo 'non è un libro' > \"$2\""] {
        let _d = with(&l, script);
        assert_eq!(l.no("POST", &format!("/api/digital/{f}/convert"), json!({ "formato": "epub" })).0, 422, "{script}");
    }
    // one that never ends is stopped by who is waiting
    let _d = with(&l, "echo '34% Running'; exec sleep 600");
    std::thread::scope(|s| {
        let job = s.spawn(|| l.no("POST", &format!("/api/digital/{f}/convert"), json!({ "formato": "epub" })));
        while l.get("/api/program")["lavoro"]["percento"] != 34 { std::thread::yield_now(); }
        assert_eq!(l.no("POST", &format!("/api/digital/{f}/convert"), json!({ "formato": "epub" })), (409, "Un’altra conversione è in corso.".into()));
        l.del(&format!("/api/digital/{f}/convert"));
        assert_eq!(job.join().unwrap(), (409, "Conversione interrotta.".into()));
    });
    assert_eq!((left(&l), l.get(&format!("/api/books/{b}"))["digitali"].as_array().unwrap().len()), (vec![], 1));
}

#[test]
fn the_editor_works_on_a_copy() {
    let l = bare();
    let (_, f) = item(&l, "pinocchio.epub");
    let _d = with(&l, "exit 0");
    let u = format!("/api/digital/{f}/editor");
    l.post(&u, Value::Null);
    let copy = l.1.join(format!("digitali/modifica-{f}.epub"));
    assert!(copy.exists() && l.get(&format!("/api/digital/{f}/data"))["in_modifica"] == true);
    assert_eq!(l.no("PUT", &u, Value::Null).0, 409, "nothing has changed yet");
    // as the editor would leave it
    change(&copy);
    l.put(&u, Value::Null);
    let d = l.get(&format!("/api/digital/{f}/data"));
    assert_eq!((&d["originale"], &d["in_modifica"]), (&json!(true), &json!(false)));
    assert!(l.get(&format!("/api/digital/{f}/part/0"))["html"].as_str().unwrap().contains("Cambiato fuori"));
    // what is no longer a book does not come back
    l.post(&u, Value::Null);
    std::fs::write(&copy, b"niente").unwrap();
    assert_eq!(l.no("PUT", &u, Value::Null).0, 422);
    l.del(&u);
    assert!(!copy.exists());
}
#[test]
fn a_correction_made_here_is_not_lost_under_the_copy_of_the_editor() {
    let l = bare();
    let (_, f) = item(&l, "pinocchio.epub");
    let _d = with(&l, "exit 0");
    let (u, d) = (format!("/api/digital/{f}/editor"), format!("/api/digital/{f}"));
    let copy = l.1.join(format!("digitali/modifica-{f}.epub"));
    let correct = |word: &str| {
        let s = l.get(&format!("{d}/source"));
        let p = s["parti"][0]["percorso"].as_str().unwrap().to_string();
        let t = l.get(&format!("{d}/source?p={p}"))["testo"].as_str().unwrap().replacen("<p", &format!("<p>{word}</p><p"), 1);
        l.post(&format!("{d}/source"), json!({ "impronta": s["impronta"], "parti": { p: t } }));
    };
    let read = || l.get(&format!("{d}/part/0"))["html"].as_str().unwrap().to_string();
    l.post(&u, Value::Null);
    correct("Corretto qui");
    // the copy was never touched: there is nothing to bring back, and opened again it starts from what is here now
    assert_eq!(l.no("PUT", &u, Value::Null).0, 409);
    assert!(read().contains("Corretto qui"));
    l.post(&u, Value::Null);
    // a highlight goes along with its words when the whole file changes
    let hit = l.get(&format!("{d}/find?q=pezzo%20di%20legno"))["items"][0].clone();
    l.post(&format!("{d}/marks"), json!({ "tipo": "evidenza", "punto": { "parte": hit["parte"], "da": hit["da"], "a": hit["a"] }, "testo": hit["trovato"] }));
    change(&copy);
    l.put(&u, Value::Null);
    assert!(read().contains("Corretto qui") && read().contains("Cambiato fuori"));
    let same = || { let (m, h) = (l.get(&format!("{d}/marks"))["segni"][0].clone(), l.get(&format!("{d}/find?q=pezzo%20di%20legno"))["items"][0].clone()); assert_eq!(m["punto"]["da"], h["da"]); h["da"].clone() };
    let after = same();
    // changed on both sides: the one here stays, and the copy too
    l.post(&u, Value::Null);
    correct("Ancora qui");
    change_to(&copy, "Cambiato fuori</h1>", "Due volte</h1>");
    assert_eq!(l.no("PUT", &u, Value::Null).0, 409);
    assert!(copy.exists() && read().contains("Ancora qui") && !read().contains("Due volte"));
    l.del(&u);
    assert!(!l.1.join(format!("digitali/modifica-{f}.da")).exists() && !copy.exists());
    l.post(&format!("{d}/original"), Value::Null);
    assert_ne!(same(), after);
}
fn change(p: &Path) { change_to(p, "Capitolo primo</h1>", "Cambiato fuori</h1>") }
fn change_to(p: &Path, from: &str, to: &str) {
    use std::io::{Read, Write};
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(std::fs::read(p).unwrap())).unwrap();
    let mut out = zip::ZipWriter::new(std::fs::File::create(p).unwrap());
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let (n, mut s) = (f.name().unwrap().to_string(), vec![]);
        f.read_to_end(&mut s).unwrap();
        if n.ends_with("uno.xhtml") { s = String::from_utf8(s).unwrap().replacen(from, to, 1).into_bytes(); }
        out.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&s).unwrap();
    }
    out.finish().unwrap();
}
