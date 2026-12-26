//! The library for the programs of whoever keeps it, asked through a real connection as a program does.
use pinakes_core::{home, scrape::Recorded, App, Reply, Req};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpStream, sync::Arc};

fn library(port: u16) -> (Arc<App>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let app = Arc::new(App::with(dir.path(), Box::new(Recorded("tests/fixtures".into()))).unwrap());
    home::attach(&app, Box::new(|p| (p == "index.html").then(|| b"<h1>".to_vec())));
    ask(&app, "PUT", "/api/net", json!({ "porta": port }));
    (app, dir)
}
fn call(app: &App, m: &str, p: &str, b: Value) -> (u16, Value) {
    match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => (s, v), _ => panic!("a file") }
}
fn ask(app: &App, m: &str, p: &str, b: Value) -> Value { let (s, v) = call(app, m, p, b); assert!(s < 300, "{m} {p}: {v}"); v }
/// The status, the body and the head; nothing when nobody listens.
fn send(port: u16, more: &str, m: &str, p: &str, b: Value) -> Option<(u16, Value, String)> {
    let b = if b.is_null() { String::new() } else { b.to_string() };
    let mut s = TcpStream::connect(("127.0.0.1", port)).ok()?;
    s.write_all(format!("{m} {p} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{more}Content-Length: {}\r\n\r\n{b}", b.len()).as_bytes()).ok()?;
    let mut out = vec![];
    s.read_to_end(&mut out).ok()?;
    let at = out.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&out[..at]).to_string();
    Some((head.split(' ').nth(1)?.parse().ok()?, serde_json::from_slice(&out[at + 4..]).unwrap_or(Value::Null), head))
}
fn with(port: u16, key: &str, m: &str, p: &str, b: Value) -> (u16, Value) { let (s, v, _) = send(port, &format!("Authorization: Bearer {key}\r\n"), m, p, b).unwrap(); (s, v) }
fn key(app: &App, name: &str, writes: bool) -> String { ask(app, "POST", "/api/api/tokens", json!({ "nome": name, "scrive": writes }))["nuova"].as_str().unwrap().into() }

#[test]
fn nothing_listens_until_it_is_turned_on_and_then_only_a_key_opens() {
    let (app, _dir) = library(18581);
    assert!(send(18581, "", "GET", "/api/v1/books", Value::Null).is_none());
    let k = key(&app, "Script", false);
    assert!(send(18581, "", "GET", "/api/v1/books", Value::Null).is_none(), "a key alone opens nothing");
    ask(&app, "PUT", "/api/api", json!({ "accesa": true }));
    ask(&app, "POST", "/api/books", json!({ "titolo": "Dune" }));
    let (s, _, h) = send(18581, "", "GET", "/api/v1/books", Value::Null).unwrap();
    assert!(s == 401 && h.contains("WWW-Authenticate: Bearer"), "{h}");
    assert_eq!(with(18581, &k, "GET", "/api/v1/books?q=dune", Value::Null).1["total"], 1);
    // shown once, kept only as a digest
    let seen = ask(&app, "GET", "/api/api", Value::Null);
    let kept: String = app.db().query_row("SELECT valore FROM impostazioni WHERE chiave = 'api_chiavi'", [], |r| r.get(0)).unwrap();
    assert!(!seen.to_string().contains(&k) && !kept.contains(&k) && seen["chiavi"][0]["visto"].is_string() && seen["chiavi"][0]["chiave"].is_null(), "{seen}");
    // with the house shut the pages and the devices are not there, and nobody else in the house reaches the door
    assert_eq!(send(18581, "", "GET", "/", Value::Null).unwrap().0, 404);
    assert_eq!(send(18581, "Origin: http://127.0.0.1:18581\r\n", "POST", "/api/net/enter", json!({ "password": "x" })).unwrap().0, 404);
    assert!(ask(&app, "GET", "/api/net", Value::Null)["aperta"] == false);
    if let Some(u) = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| { s.connect("192.0.2.1:9")?; s.local_addr() }).ok().filter(|a| !a.ip().is_loopback()) {
        assert!(TcpStream::connect_timeout(&(u.ip(), 18581).into(), std::time::Duration::from_secs(2)).is_err(), "only this computer");
    }
    // the house opens and shuts around it
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    assert!(send(18581, "", "GET", "/", Value::Null).unwrap().0 == 200 && with(18581, &k, "GET", "/api/v1/tags", Value::Null).0 == 200);
    ask(&app, "PUT", "/api/net", json!({ "accesa": false }));
    assert!(send(18581, "", "GET", "/", Value::Null).unwrap().0 == 404 && with(18581, &k, "GET", "/api/v1/tags", Value::Null).0 == 200);
    // revoked, it opens nothing more; turned off, nobody listens
    ask(&app, "DELETE", &format!("/api/api/tokens/{}", seen["chiavi"][0]["id"].as_str().unwrap()), Value::Null);
    assert_eq!(with(18581, &k, "GET", "/api/v1/books", Value::Null).0, 401);
    ask(&app, "PUT", "/api/api", json!({ "accesa": false }));
    assert!(send(18581, "", "GET", "/api/v1/books", Value::Null).is_none());
}

#[test]
fn a_key_does_what_it_says_and_only_what_is_described() {
    let (app, _dir) = library(18582);
    ask(&app, "PUT", "/api/api", json!({ "accesa": true }));
    let (r, w) = (key(&app, "Legge", false), key(&app, "Scrive", true));
    let go = |k: &str, m: &str, p: &str, b: Value| with(18582, k, m, &format!("/api/v1{p}"), b);
    assert_eq!(go(&r, "POST", "/books", json!({ "titolo": "Emma" })).0, 403);
    let (s, b) = go(&w, "POST", "/books", json!({ "titolo": "Emma", "autori": [{ "nome": "Jane Austen" }] }));
    assert!(s == 201 && b["autori"][0]["nome"] == "Jane Austen", "{b}");
    let one = format!("/books/{}", b["id"]);
    assert_eq!(go(&w, "PUT", &one, json!({ "anno_pubblicazione": 1815 })).1["anno_pubblicazione"], 1815);
    assert!(go(&r, "PUT", &one, json!({ "titolo": "x" })).0 == 403 && go(&r, "DELETE", &one, Value::Null).0 == 403);
    let l = go(&w, "POST", "/loans", json!({ "libro_id": b["id"], "persona": "Marta" }));
    assert_eq!(l.0, 201, "{}", l.1);
    assert_eq!(go(&r, "GET", "/loans?stato=aperti", Value::Null).1["items"][0]["persona"], "Marta");
    let available = || go(&r, "GET", "/books?disponibili=1", Value::Null).1["total"].clone();
    assert_eq!(available(), 0);
    assert_eq!(go(&w, "POST", &format!("/loans/{}/return", l.1["id"]), json!({})).0, 200);
    assert_eq!(available(), 1);
    assert_eq!(go(&w, "DELETE", &one, Value::Null).0, 200);
    // what the table does not have does not exist, written in whatever way
    for u in ["/settings", "/net", "/api", "/backup", "/trash", "/people", "/copies", "/export/json", "/books/", "//books", "/books/1/", "/books/%31", "/books/../settings", "/services", "/readers", "/restore"] {
        for m in ["GET", "POST", "PUT", "DELETE"] { let s = go(&w, m, u, json!({})).0; assert!(s == 404, "{m} {u}: {s}"); }
    }
    assert_eq!(go(&w, "PATCH", "/books", json!({})).0, 405);
    assert_eq!(go(&r, "GET", "/books?cestino=1", Value::Null).1["total"], 0, "the bin is not described, so it is not asked for");
    // the key does not open the rest of the door, and what opens the rest is not a key
    assert_eq!(with(18582, &w, "GET", "/api/books", Value::Null).0, 404);
    // every address of the description answers, and says no to who has no key
    let d = go(&r, "GET", "/openapi.json", Value::Null).1;
    let paths = d["paths"].as_object().unwrap();
    assert!(paths["/books"]["get"]["parameters"].as_array().unwrap().iter().any(|q| q["name"] == "disponibili"));
    assert!(d["openapi"] == "3.1.0" && paths.len() > 15 && d["components"]["schemas"]["Item"]["properties"]["titolo"]["type"] == "string", "{d}");
    for (p, o) in paths {
        for m in o.as_object().unwrap().keys() {
            let u = p.replace("{id}", "1");
            assert_eq!(send(18582, "", &m.to_uppercase(), &format!("/api/v1{u}"), json!({})).unwrap().0, 401, "{m} {u}");
            assert_ne!(go(&w, &m.to_uppercase(), &u, json!({})).0, 405, "{m} {u}");
        }
    }
}

#[test]
fn a_page_of_another_site_and_a_guess_get_nothing() {
    let (app, _dir) = library(18583);
    ask(&app, "PUT", "/api/api", json!({ "accesa": true }));
    let k = key(&app, "Script", true);
    let as_site = |o: &str| send(18583, &format!("Authorization: Bearer {k}\r\nOrigin: {o}\r\n"), "POST", "/api/v1/books", json!({ "titolo": "x" })).unwrap();
    let (s, _, h) = as_site("http://example.com");
    assert!(s == 403 && !h.contains("Access-Control"), "{h}");
    // a name of the internet that points here
    let mut c = TcpStream::connect(("127.0.0.1", 18583)).unwrap();
    c.write_all(format!("GET /api/v1/books HTTP/1.1\r\nHost: evil.example:18583\r\nAuthorization: Bearer {k}\r\n\r\n").as_bytes()).unwrap();
    let mut out = String::new();
    c.read_to_string(&mut out).unwrap();
    assert!(out.starts_with("HTTP/1.1 403"), "{out}");
    for _ in 0..5 { assert_eq!(with(18583, &format!("pnk_{}", "0".repeat(64)), "GET", "/api/v1/books", Value::Null).0, 401); }
    assert_eq!(with(18583, &k, "GET", "/api/v1/books", Value::Null).0, 429);
}

#[test]
fn turned_off_the_house_stays_shut_even_when_the_door_of_the_programs_does_not_open() {
    let (app, dir) = library(18584);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    ask(&app, "PUT", "/api/api", json!({ "accesa": true }));
    // another program has the narrow place: only where a system lets both be there
    let Ok(_other) = std::net::TcpListener::bind(("127.0.0.1", 18584)) else { return };
    let (s, v) = call(&app, "PUT", "/api/net", json!({ "accesa": false }));
    assert_eq!(s, 409, "it is said: {v}");
    let kept: String = app.db().query_row("SELECT valore FROM impostazioni WHERE chiave = 'rete_accesa'", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, "", "off is kept, whatever happens next");
    let n = ask(&app, "GET", "/api/net", Value::Null);
    assert!(n["accesa"] == false && n["aperta"] == false, "{n}");
    // from the rest of the house nobody answers any more
    let out = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| { s.connect("192.0.2.1:9")?; s.local_addr() }).unwrap().ip();
    if !out.is_loopback() {
        let shut = (0..100).any(|_| { std::thread::sleep(std::time::Duration::from_millis(20)); TcpStream::connect_timeout(&(out, 18584).into(), std::time::Duration::from_secs(1)).is_err() });
        assert!(shut, "the wide door is gone");
    }
    // nor at the next start
    drop(app);
    let app = Arc::new(App::with(dir.path(), Box::new(Recorded("tests/fixtures".into()))).unwrap());
    home::attach(&app, Box::new(|_| None));
    assert!(ask(&app, "GET", "/api/net", Value::Null)["aperta"] == false);
}
