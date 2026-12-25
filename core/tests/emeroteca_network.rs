//! The periodicals asked from a phone at home.
use pinakes_core::{home, scrape::Recorded, App, Reply, Req};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpStream, sync::Arc};

fn library(port: u16) -> (Arc<App>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let app = Arc::new(App::with(dir.path(), Box::new(Recorded("tests/fixtures".into()))).unwrap());
    home::attach(&app, Box::new(|p| (p == "index.html").then(|| b"<h1>".to_vec())));
    ask(&app, "PUT", "/api/settings", json!({ "lingua": "it", "discogs_token": "segreto" }));
    let s = ask(&app, "PUT", "/api/net", json!({ "porta": port }));
    assert!(s["accesa"] == false && s["porta"] == port);
    (app, dir)
}
fn ask(app: &App, m: &str, p: &str, b: Value) -> Value {
    match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v } _ => panic!("a file") }
}
/// What comes back: the number, the headers and the body.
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
        assert!(h.contains("HttpOnly") && h.contains("SameSite=Strict"), "{h}");
        Ok(Phone { port, cookie: h.split("Set-Cookie: ").nth(1).unwrap().split(';').next().unwrap().into() })
    }
}
fn invited(app: &App, port: u16, manages: bool) -> Phone {
    Phone::enter(port, json!({ "codice": code(app, manages) })).unwrap_or_else(|e| panic!("{e:?}"))
}
/// The code of an invitation, for a machine with no network too.
fn code(app: &App, manages: bool) -> String {
    let v = ask(app, "POST", "/api/net/invite", json!({ "gestisce": manages }));
    let c = &v["codici"][0];
    assert!(c["disegno"].as_str().unwrap().starts_with("M0 0"), "the corner of a QR code is black");
    c["url"].as_str().unwrap().rsplit('/').next().unwrap().to_string()
}
/// A machine that is in no network at all has no address to write in a code.
fn alone(app: &App) -> bool { ask(app, "GET", "/api/net", Value::Null)["indirizzi"].as_array().unwrap().is_empty() }

#[test]
fn who_only_looks_sees_the_magazines_and_not_what_is_private() {
    let (app, _dir) = library(18496);
    let id = |v: Value| v["id"].as_i64().unwrap();
    let m = id(ask(&app, "POST", "/api/periodicals", json!({ "titolo": "Onde", "note_private": "TOP", "prezzo_copertina": 3, "periodicita": "mensile" })));
    let f = id(ask(&app, "POST", "/api/periodicals/issues", json!({ "testata_id": m, "anno": 2000, "numero": "1", "prezzo": 5, "stato": "prestato", "prestato_a": "Bruno", "note_private": "TOP", "inventario": "I-9" })));
    let a = id(ask(&app, "POST", "/api/periodicals/articles", json!({ "titolo": "Il molo", "fascicolo_id": f, "note_private": "TOP" })));
    let s = id(ask(&app, "POST", "/api/periodicals/subscriptions", json!({ "testata_id": m, "fornitore": "Edicola", "costo": 40 })));
    app.handle(Req::new("POST", &format!("/api/periodicals/articles/{a}/pdf"), b"%PDF-1.4".to_vec()));
    if alone(&app) { return; }
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    let p = invited(&app, 18496, false);
    for x in [String::new(), format!("/{m}"), "/issues".into(), format!("/issues/{f}"), "/articles".into(), format!("/articles/{a}"), "/summary".into()] {
        let (n, v) = p.get(&format!("/api/periodicals{x}"));
        assert_eq!(n, 200, "{x} {v}");
        let t = v.to_string();
        for k in ["TOP", "Bruno", "Edicola", "I-9", "\"prezzo\"", "prezzo_copertina", "abbonamenti", "fornitore", "costo"] { assert!(!t.contains(k), "{x} says {k}: {t}"); }
    }
    for x in [format!("/articles/{a}/pdf"), format!("/articles/{a}/ris")] { assert_eq!(p.get(&format!("/api/periodicals{x}")).0, 200, "{x}"); }
    for x in ["/subscriptions", "/export?cosa=testate", "/code?v=9771234567003"] { assert_eq!(p.get(&format!("/api/periodicals{x}")).0, 403, "{x}"); }
    for (n, x) in [("DELETE", format!("/{m}")), ("PUT", format!("/issues/{f}")), ("POST", format!("/subscriptions/{s}/renew")), ("PUT", "/issues/state".into())] { assert_eq!(p.send(n, &format!("/api/periodicals{x}"), json!({ "ids": [f], "stato": "mancante" })).0, 403, "{x}"); }
    // a picture nothing names is of nobody
    assert_eq!(p.get("/api/covers/et1?v=et1-1.jpg").0, 404);
    // who manages does everything but take the whole away
    let h = invited(&app, 18496, true);
    assert_eq!(h.get("/api/periodicals/subscriptions").1["items"][0]["fornitore"], "Edicola");
    assert_eq!(h.send("PUT", "/api/periodicals/issues/state", json!({ "ids": [f], "stato": "posseduto" })).0, 200);
    assert_eq!(h.get("/api/periodicals/export?cosa=testate").0, 403);
}
