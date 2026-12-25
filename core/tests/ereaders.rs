//! A book on a reader: with a cable, where a folder stands for the disk, and by e-mail, where a small server listens here.
mod common;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use common::*;
use serde_json::{json, Value};
use std::{io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::{Path, PathBuf}, sync::OnceLock};

/// The folder that stands for where the disks are, the same for the whole program of tests; no Calibre is found.
fn disks() -> &'static Path {
    static D: OnceLock<tempfile::TempDir> = OnceLock::new();
    D.get_or_init(|| {
        let d = tempfile::tempdir().unwrap();
        for p in ["Kindle/documents", "Kindle/system", "KOBOeReader/.kobo", "Chiavetta/documents", "Altro"] { std::fs::create_dir_all(d.path().join(p)).unwrap(); }
        std::env::set_var("PINAKES_DISKS", d.path());
        std::env::set_var("PINAKES_CALIBRE", "/nessuno");
        d
    }).path()
}
fn open() -> Lib { disks(); lib() }
fn item(l: &Lib, file: &str) -> i64 { l.post("/api/digital/new", json!({ "percorso": fixtures().join(file) }))["id"].as_i64().unwrap() }
fn ways(l: &Lib, b: i64) -> Vec<Value> { l.get(&format!("/api/books/{b}/send"))["lettori"].as_array().unwrap().clone() }
fn on(p: PathBuf) -> Vec<String> { let mut v: Vec<_> = std::fs::read_dir(p).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|n| n != ".kobo").collect(); v.sort(); v }

#[test]
fn a_reader_with_a_cable_takes_what_it_opens() {
    let l = open();
    let (epub, pdf) = (item(&l, "pinocchio.epub"), item(&l, "dante.pdf"));
    // a stick with a folder of documents is not a Kindle
    let mut names: Vec<String> = ways(&l, epub).iter().map(|r| r["nome"].as_str().unwrap().into()).collect();
    names.sort();
    assert_eq!(names, ["Kindle", "Kobo"]);
    let id = |b, n: &str| ways(&l, b).into_iter().find(|r| r["nome"] == n).unwrap();
    // an EPUB is of no use to a Kindle on a cable, and it is said before
    assert_eq!((&id(epub, "Kindle")["file"], &id(epub, "Kobo")["file"]["formato"]), (&Value::Null, &json!("epub")));
    assert_eq!(l.no("POST", &format!("/api/books/{epub}/send"), json!({ "a": id(epub, "Kindle")["id"] })).0, 422);
    let kobo = json!({ "a": id(epub, "Kobo")["id"] });
    let v = l.post(&format!("/api/books/{epub}/send"), kobo.clone());
    assert_eq!((&v["lettore"], &v["formato"], v["invii"].as_array().unwrap().len()), (&json!("Kobo"), &json!("epub"), 1));
    assert_eq!(on(disks().join("KOBOeReader")), ["Le avventure di Pinocchio - Carlo Collodi.epub"]);
    assert_eq!(std::fs::read(disks().join("KOBOeReader/Le avventure di Pinocchio - Carlo Collodi.epub")).unwrap(), std::fs::read(fixtures().join("pinocchio.epub")).unwrap());
    // twice is once, and something else by that name is not covered
    assert_eq!(l.no("POST", &format!("/api/books/{epub}/send"), kobo.clone()).0, 409);
    std::fs::write(disks().join("KOBOeReader/Le avventure di Pinocchio - Carlo Collodi.epub"), "del lettore").unwrap();
    l.post(&format!("/api/books/{epub}/send"), kobo);
    assert_eq!(on(disks().join("KOBOeReader")), ["Le avventure di Pinocchio - Carlo Collodi (2).epub", "Le avventure di Pinocchio - Carlo Collodi.epub"]);
    l.post(&format!("/api/books/{pdf}/send"), json!({ "a": id(pdf, "Kindle")["id"] }));
    assert_eq!(on(disks().join("Kindle/documents")).len(), 1);
    // only what is really connected, never a path somebody writes
    for a in ["cavo:/etc", "cavo:", "posta:1", "", "/tmp"] { assert_eq!(l.no("POST", &format!("/api/books/{pdf}/send"), json!({ "a": a })).0, 409, "{a}"); }
    // it stays with the item, also when two become one, and can be taken away
    l.post("/api/books/merge", json!({ "tieni": pdf, "altri": [epub] }));
    let sent = l.get(&format!("/api/books/{pdf}"))["invii"].as_array().unwrap().clone();
    assert_eq!(sent.len(), 3);
    l.del(&format!("/api/books/{pdf}/send/{}", sent[0]["id"]));
    assert_eq!(l.get(&format!("/api/books/{pdf}"))["invii"].as_array().unwrap().len(), 2);
}

#[test]
fn a_folder_chosen_by_hand_is_a_reader_too() {
    let l = open();
    let b = item(&l, "pinocchio.epub");
    assert_eq!(l.no("PUT", "/api/ereaders/folder", json!({ "cartella": l.1.join("digitali") })).0, 422);
    let d = tempfile::tempdir().unwrap();
    let v = l.put("/api/ereaders/folder", json!({ "cartella": d.path() }));
    assert!(v["cavo"].as_array().unwrap().iter().any(|r| r["id"] == "cavo:scelta" && r["libero"].as_u64().unwrap() > 0));
    l.post(&format!("/api/books/{b}/send"), json!({ "a": "cavo:scelta" }));
    assert_eq!(on(d.path().into()).len(), 1);
}

/// A server that listens to one message and gives back what it heard. `size` is the most it takes.
fn server(size: u64, password: &'static str) -> (u16, std::thread::JoinHandle<String>) {
    let s = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = s.local_addr().unwrap().port();
    (port, std::thread::spawn(move || {
        let (c, _) = s.accept().unwrap();
        let (mut r, mut w, mut all) = (BufReader::new(c.try_clone().unwrap()), c, String::new());
        w.write_all(b"220 qui\r\n").unwrap();
        loop {
            let mut l = String::new();
            if r.read_line(&mut l).unwrap_or(0) == 0 { return all; }
            all.push_str(&l);
            let say = match l.split([' ', '\r']).next().unwrap() {
                "EHLO" => format!("250-qui\r\n250-SIZE {size}\r\n250 AUTH PLAIN LOGIN\r\n"),
                "AUTH" => if l.trim().ends_with(&B64.encode(format!("\0io\0{password}"))) { "235 bene\r\n".into() } else { "535 no\r\n".into() },
                "DATA" => {
                    w.write_all(b"354 avanti\r\n").unwrap();
                    loop { let mut l = String::new(); r.read_line(&mut l).unwrap(); if l == ".\r\n" { break; } all.push_str(&l); }
                    "250 preso\r\n".into()
                }
                "QUIT" => { let _ = w.write_all(b"221 ciao\r\n"); let _ = r.read_to_string(&mut String::new()); return all; }
                _ => "250 bene\r\n".into(),
            };
            w.write_all(say.as_bytes()).unwrap();
        }
    }))
}

#[test]
fn a_reader_by_mail_gets_the_whole_file() {
    let l = open();
    let b = item(&l, "pinocchio.epub");
    l.put(&format!("/api/books/{b}"), json!({ "titolo": "Perché\r\nBcc: altri@example.com" }));
    for bad in ["x", "a@b", "a@b.it\r\nRCPT TO:<c@d.it>", "a b@c.it", "<a@b.it>"] { assert_eq!(l.no("POST", "/api/ereaders/mail", json!({ "nome": "x", "indirizzo": bad, "formato": "epub" })).0, 422, "{bad:?}"); }
    l.post("/api/ereaders/mail", json!({ "nome": "Kindle di casa", "indirizzo": "casa_12@kindle.com", "formato": "pdf" }));
    assert_eq!(l.no("POST", "/api/ereaders/mail", json!({ "nome": "x", "indirizzo": "CASA_12@kindle.com", "formato": "epub" })).0, 422);
    // without a server there is no button that does nothing
    assert!(ways(&l, b).iter().all(|r| r["modo"] == "cavo"));
    let send = |port: u16, password: Value| l.put("/api/ereaders/server", json!({ "server": "127.0.0.1", "porta": port, "utente": "io", "password": password, "mittente": "io@example.com" }));
    let (port, heard) = server(50_000_000, "segreta1");
    let v = send(port, json!("segreta1"));
    assert!(v["server"]["password"] == true && !v.to_string().contains("segreta1"));
    let v = l.post(&format!("/api/books/{b}/send"), json!({ "a": "posta:1" }));
    assert_eq!((&v["lettore"], &v["invii"][0]["modo"]), (&json!("Kindle di casa"), &json!("posta")));
    let heard = heard.join().unwrap();
    assert!(heard.contains("RCPT TO:<casa_12@kindle.com>\r\n") && !heard.lines().any(|x| x.starts_with("Bcc")), "{}", &heard[..900]);
    let body = heard.split("Content-Disposition: attachment").nth(1).unwrap();
    let file: String = body.split("\r\n\r\n").nth(1).unwrap().split("--=").next().unwrap().split_whitespace().collect();
    assert_eq!(B64.decode(file).unwrap(), std::fs::read(fixtures().join("pinocchio.epub")).unwrap());

    // too large is known before a byte leaves
    let (port, heard) = server(1000, "segreta1");
    send(port, Value::Null);
    assert_eq!(l.no("POST", &format!("/api/books/{b}/send"), json!({ "a": "posta:1" })).0, 413);
    assert!(!heard.join().unwrap().contains("DATA"));
    // a wrong password is said, and never written in the log
    let (port, heard) = server(1000, "altra");
    send(port, Value::Null);
    assert_eq!(l.no("POST", "/api/ereaders/server/test", Value::Null).0, 422);
    drop(heard);
    assert!(!std::fs::read_to_string(l.1.join("pinakes.log")).unwrap_or_default().contains("segreta1"));
    // a password is never handed to another server, nor does it leave with a copy
    let v = l.put("/api/ereaders/server", json!({ "server": "altro.example.com", "porta": 465, "utente": "io", "mittente": "io@example.com" }));
    assert_eq!(v["server"]["password"], false);
    send(port, json!("segreta1"));
    let two = open();
    assert_eq!(two.send("/api/restore", &l.file("/api/backup")).0, 200);
    let v = two.get("/api/ereaders");
    assert_eq!((&v["posta"], &v["server"]["server"]), (&json!([]), &json!("")));
}

#[test]
fn a_server_that_is_not_closed_is_not_spoken_to() {
    let l = open();
    let b = item(&l, "pinocchio.epub");
    l.post("/api/ereaders/mail", json!({ "nome": "x", "indirizzo": "a@example.com", "formato": "epub" }));
    // this one offers a closed line and then has no certificate anybody knows: the password never leaves
    let s = TcpListener::bind("127.0.0.1:0").unwrap();
    l.put("/api/ereaders/server", json!({ "server": "127.0.0.1", "porta": s.local_addr().unwrap().port(), "utente": "io", "password": "segreta1", "mittente": "io@example.com" }));
    let heard = std::thread::spawn(move || {
        let (mut c, _) = s.accept().unwrap();
        c.write_all(b"220 qui\r\n").unwrap();
        let mut r = BufReader::new(c.try_clone().unwrap());
        let mut all = String::new();
        r.read_line(&mut all).unwrap();
        c.write_all(b"250-qui\r\n250-AUTH PLAIN\r\n250 STARTTLS\r\n").unwrap();
        r.read_line(&mut all).unwrap();
        c.write_all(b"220 avanti\r\nnon sono parole in codice\r\n").unwrap();
        let mut rest = vec![];
        let _ = r.read_to_end(&mut rest);
        all + &String::from_utf8_lossy(&rest)
    });
    assert_eq!(l.no("POST", &format!("/api/books/{b}/send"), json!({ "a": "posta:1" })).0, 502);
    assert!(!heard.join().unwrap().contains("AUTH"));
    assert_eq!(l.get(&format!("/api/books/{b}"))["invii"], json!([]));
}

/// On a disk of somebody else, or in a folder others write to, a name may be a link to a file of this computer.
#[cfg(unix)]
#[test]
fn nothing_is_written_through_a_link() {
    use std::os::unix::fs::symlink;
    let l = open();
    let b = item(&l, "pinocchio.epub");
    let (d, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let own = out.path().join("mio");
    std::fs::write(&own, "mio").unwrap();
    let (f, today) = (l.get(&format!("/api/books/{b}"))["digitali"][0].clone(), chrono::Local::now().date_naive());
    let (name, print): (String, String) = rusqlite::Connection::open(l.1.join("biblioteca.db")).unwrap().query_row("SELECT posto, impronta FROM digitali WHERE id = ?", [f["id"].as_i64()], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    std::fs::create_dir_all(d.path().join("digitali")).unwrap();
    let zip = std::fs::read_dir(d.path()).unwrap().count();
    assert_eq!(zip, 1);
    for n in [format!(".pinakes-{print}.parte"), format!("digitali/{name}.parte"), format!(".pinakes-{}.tmp", std::process::id())] { symlink(&own, d.path().join(n)).unwrap(); }
    l.put("/api/ereaders/folder", json!({ "cartella": d.path() }));
    l.post(&format!("/api/books/{b}/send"), json!({ "a": "cavo:scelta" }));
    l.put("/api/settings", json!({ "cartella_copie": d.path() }));
    let made = l.post("/api/copies/external", json!({ "ora": true }))["file"].as_str().map(String::from);
    if let Some(p) = made { std::fs::remove_file(&p).unwrap(); symlink(&own, format!("{p}.parte")).unwrap(); l.post("/api/copies/external", json!({ "ora": true })); assert!(p.contains(&today.to_string())); }
    assert_eq!(std::fs::read_to_string(&own).unwrap(), "mio");
    // a folder of books that leads nowhere, or out of the disk, is not offered
    let t = disks().join("Tolino");
    std::fs::create_dir_all(t.join(".tolino")).unwrap();
    let seen = || ways(&l, b).iter().any(|r| r["nome"] == "Tolino");
    assert!(seen());
    for to in [out.path().join("niente"), out.path().into()] { symlink(to, t.join("Books")).unwrap(); assert!(!seen()); std::fs::remove_file(t.join("Books")).unwrap(); }
    std::fs::remove_dir_all(t).unwrap();
}
