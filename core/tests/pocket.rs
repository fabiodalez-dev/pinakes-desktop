//! The list of the library in one file, for the phone away from home.
use pinakes_core::{home, scrape::Recorded, App, Reply, Req};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpStream, sync::Arc};

fn library() -> (Arc<App>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    (Arc::new(App::with(dir.path(), Box::new(Recorded("tests/fixtures".into()))).unwrap()), dir)
}
fn ask(app: &App, m: &str, p: &str, b: Value) -> Value {
    match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v } _ => panic!("a file") }
}
fn file(app: &App) -> String { match app.handle(Req::new("GET", "/api/pocket", vec![])) { Reply::File { bytes, .. } => String::from_utf8(bytes).unwrap(), Reply::Json(_, v) => panic!("{v}"), Reply::Disk { .. } => panic!("a file on the disk") } }

#[test]
fn it_reads_without_anything_else_and_tells_nothing_private() {
    let (app, _dir) = library();
    assert!(matches!(app.handle(Req::new("GET", "/api/pocket", vec![])), Reply::Json(422, _)));
    let s = ask(&app, "POST", "/api/shelves", json!({ "stanza": "Studio", "scaffale": "Alta", "mensola": "2" }))["id"].clone();
    let b = ask(&app, "POST", "/api/books", json!({ "titolo": "Dune </script><script>alert(1)</script>", "autori": [{ "nome": "Frank Herbert" }], "isbn13": "9788806219352", "posizione_id": s, "private_comment": "Segreta", "prezzo": 77.5, "review": "Recensita" }))["id"].clone();
    ask(&app, "POST", "/api/books", json!({ "titolo": "Emma", "is_desiderata": 1 }));
    ask(&app, "POST", "/api/loans", json!({ "libro_id": b, "persona": "Marta" }));
    let f = file(&app);
    for w in ["Dune", "Frank Herbert", "9788806219352", "Studio", "In prestito", "Emma", "Desiderato"] { assert!(f.contains(w), "{w}"); }
    for w in ["Segreta", "77", "Recensita", "Marta", "<script>alert"] { assert!(!f.contains(w), "{w}"); }
    // nothing is fetched from anywhere
    for w in ["src=", "url(", "@import", "http-equiv=\"refresh"] { assert!(!f.contains(w), "{w}"); }
    assert!(f.contains("default-src 'none'") && f.contains("\"home\":null"), "with the house shut there is nowhere to go");
}

#[test]
fn from_the_phone_of_a_person_only_what_they_see() {
    let (app, _dir) = library();
    home::attach(&app, Box::new(|_| None));
    ask(&app, "POST", "/api/books", json!({ "titolo": "Per tutti" }));
    let hidden = ask(&app, "POST", "/api/books", json!({ "titolo": "Riservato", "autori": [{ "nome": "Autrice Nascosta" }] }))["id"].clone();
    let anna = ask(&app, "POST", "/api/readers", json!({ "nome": "Anna", "livello": "guarda" }))["id"].clone();
    ask(&app, "PUT", &format!("/api/books/{hidden}/hidden"), json!({ "lettori": [anna] }));
    ask(&app, "PUT", "/api/net", json!({ "porta": 18564, "accesa": true }));
    let code = ask(&app, "POST", "/api/net/invite", json!({ "lettore": anna }))["codici"][0]["url"].as_str().unwrap_or("").rsplit('/').next().unwrap().to_string();
    if code.is_empty() { return; } // a machine without a network has no address to invite to
    let send = |more: &str, m: &str, p: &str, b: &str| {
        let mut s = TcpStream::connect(("127.0.0.1", 18564)).unwrap();
        s.write_all(format!("{m} {p} HTTP/1.1\r\nHost: 127.0.0.1:18564\r\nOrigin: http://127.0.0.1:18564\r\n{more}Content-Length: {}\r\n\r\n{b}", b.len()).as_bytes()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    };
    assert!(send("", "GET", "/api/pocket", "").starts_with("HTTP/1.1 401"));
    let inside = send("", "POST", "/api/net/enter", &json!({ "codice": code }).to_string());
    let cookie = inside.split("Set-Cookie: ").nth(1).unwrap().split(';').next().unwrap();
    let f = send(&format!("Cookie: {cookie}\r\n"), "GET", "/api/pocket", "");
    assert!(f.starts_with("HTTP/1.1 200") && f.contains("Per tutti") && !f.contains("Riservato") && !f.contains("Autrice Nascosta"));
    assert!(f.contains(":18564/"), "it knows the way home");
}
