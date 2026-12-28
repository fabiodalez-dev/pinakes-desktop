//! The editions of a work and the new titles of who is followed, asked from a phone at home. Its port is its own: 18620.
use pinakes_core::{home, scrape::Recorded, App, Reply, Req};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpStream, sync::Arc};

fn library(port: u16) -> (Arc<App>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let app = Arc::new(App::with(dir.path(), Box::new(Recorded("tests/fixtures".into()))).unwrap());
    home::attach(&app, Box::new(|p| (p == "index.html").then(|| b"<h1>".to_vec())));
    ask(&app, "PUT", "/api/settings", json!({ "lingua": "it" }));
    let s = ask(&app, "PUT", "/api/net", json!({ "porta": port }));
    assert!(s["accesa"] == false && s["porta"] == port);
    (app, dir)
}
fn ask(app: &App, m: &str, p: &str, b: Value) -> Value {
    match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v } _ => panic!("a file") }
}
fn wire(port: u16, text: &str) -> (u16, String, Vec<u8>) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(text.as_bytes()).unwrap();
    let mut out = vec![];
    s.read_to_end(&mut out).unwrap();
    let at = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(out.len());
    let head = String::from_utf8_lossy(&out[..at]).to_string();
    (head.split(' ').nth(1).and_then(|n| n.parse().ok()).unwrap_or(0), head, out.get(at + 4..).unwrap_or(&[]).to_vec())
}
struct Phone { port: u16, cookie: String }
impl Phone {
    fn send(&self, m: &str, p: &str, b: Value) -> (u16, Value, String) {
        let b = if b.is_null() { String::new() } else { b.to_string() };
        let (port, c) = (self.port, &self.cookie);
        let (s, h, v) = wire(port, &format!("{m} {p} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nUser-Agent: Mozilla/5.0 (iPhone; x)\r\nCookie: {c}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
        (s, serde_json::from_slice(&v).unwrap_or(Value::Null), h)
    }
    fn get(&self, p: &str) -> (u16, Value) { let (s, v, _) = self.send("GET", p, Value::Null); (s, v) }
    fn enter(port: u16, b: Value) -> Result<Phone, (u16, Value)> {
        let (s, v, h) = Phone { port, cookie: String::new() }.send("POST", "/api/net/enter", b);
        if s != 200 { return Err((s, v)); }
        Ok(Phone { port, cookie: h.split("Set-Cookie: ").nth(1).unwrap().split(';').next().unwrap().into() })
    }
}
fn invited(app: &App, port: u16, manages: bool) -> Phone {
    let v = ask(app, "POST", "/api/net/invite", json!({ "gestisce": manages }));
    let code = v["codici"][0]["url"].as_str().unwrap().rsplit('/').next().unwrap().to_string();
    Phone::enter(port, json!({ "codice": code })).unwrap_or_else(|e| panic!("{e:?}"))
}
/// A machine that is in no network at all has no address to write in a code.
fn alone(app: &App) -> bool { ask(app, "GET", "/api/net", Value::Null)["indirizzi"].as_array().unwrap().is_empty() }

#[test]
fn a_phone_sees_the_other_editions_and_never_has_the_catalogues_asked() {
    let (app, _dir) = library(18620);
    let id = |v: Value| v["id"].as_i64().unwrap();
    let a = id(ask(&app, "POST", "/api/books", json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Umberto Eco" }], "editori": ["Bompiani"], "anno_pubblicazione": 1980 })));
    let b = id(ask(&app, "POST", "/api/books", json!({ "titolo": "Il nome della rosa", "autori": [{ "nome": "Eco, Umberto" }], "editori": ["La nave di Teseo"], "anno_pubblicazione": 2020 })));
    ask(&app, "POST", &format!("/api/books/{a}/readings"), json!({ "inizio": "2019-01-01", "fine": "2019-02-01" }));
    let author = ask(&app, "GET", &format!("/api/books/{a}"), Value::Null)["autori"][0]["id"].clone();
    let f = id(ask(&app, "POST", "/api/releases/follow", json!({ "autore_id": author })));
    let v = ask(&app, "GET", &format!("/api/books/{b}/editions"), Value::Null);
    assert!(v["letta"]["id"] == a && v["items"][0]["letto"] == true && v["items"][0]["letto_il"] == "2019-02-01", "{v}");
    if alone(&app) { return; }
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    let (looks, manages) = (invited(&app, 18620, false), invited(&app, 18620, true));
    // who only looks sees that there is another edition, not that somebody read it nor when
    let (s, v) = looks.get(&format!("/api/books/{b}/editions"));
    assert!(s == 200 && v["items"][0]["id"] == a && v["items"][0]["editori"][0] == "Bompiani" && v["letta"].is_null(), "{s} {v}");
    assert!(v["items"][0].get("letto").is_none() && v["items"][0].get("letto_il").is_none() && !v.to_string().contains("2019"), "{v}");
    // and decides nothing about what is one work
    assert_eq!(looks.send("PUT", &format!("/api/books/{b}/work"), json!({ "sola": true })).0, 403);
    assert_eq!(looks.get("/api/works/known?titolo=Il%20nome%20della%20rosa&autore=Umberto%20Eco").0, 403);
    // who manages does as at the computer
    let (s, v) = manages.get(&format!("/api/books/{b}/editions"));
    assert!(s == 200 && v["letta"]["id"] == a, "{s} {v}");
    let (s, v) = manages.get("/api/works/known?titolo=Il%20nome%20della%20rosa&autore=Umberto%20Eco");
    assert!(s == 200 && v["items"].as_array().unwrap().len() == 2, "{s} {v}");
    assert_eq!(manages.send("PUT", &format!("/api/books/{b}/work"), json!({ "sola": true })).0, 200);
    // whom the catalogues are asked about is chosen at the computer: no phone follows, asks, or reads what was found
    for p in [&looks, &manages] {
        for (m, x, body) in [("GET", "/api/releases".to_string(), Value::Null), ("GET", "/api/releases/count".into(), Value::Null), ("GET", format!("/api/releases/follow?autore={author}"), Value::Null),
            ("POST", "/api/releases/follow".into(), json!({ "autore_id": author })), ("PUT", format!("/api/releases/follow/{f}"), json!({ "lingue": "English" })), ("DELETE", format!("/api/releases/follow/{f}"), Value::Null),
            ("POST", "/api/releases/check".into(), json!({})), ("POST", "/api/releases/due".into(), Value::Null), ("PUT", "/api/releases/1".into(), json!({ "stato": "vista" })), ("POST", "/api/releases/1/wish".into(), Value::Null)] {
            assert_eq!(p.send(m, &x, body).0, 403, "{m} {x}");
        }
    }
    assert_eq!(ask(&app, "GET", "/api/releases/count", Value::Null), json!({ "nuove": 0, "seguiti": 1 }));
}
