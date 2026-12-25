//! Series are for who looks too; loans, the queue, what is of others and the figures are not.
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
fn who_looks_sees_the_series_and_neither_loans_nor_money() {
    let (app, _dir) = library(18531);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let b = ask(&app, "POST", "/api/books", json!({ "titolo": "Uno", "collana": "Saga", "numero_serie": "2", "prezzo": 12.5 }))["id"].clone();
    let x = ask(&app, "POST", "/api/loans", json!({ "libro_id": b, "persona": "NASCOSTO", "data_scadenza": "2030-01-01" }))["id"].clone();
    ask(&app, "POST", "/api/bookings", json!({ "libro_id": b, "persona": "NASCOSTO DUE", "nota": "NASCOSTO" }));
    ask(&app, "POST", "/api/borrowed", json!({ "titolo": "NASCOSTO", "persona": "Carla" }));
    let id = ask(&app, "GET", "/api/series/tree?tutte=1", Value::Null)["items"][0]["id"].clone();
    ask(&app, "PUT", &format!("/api/series/{id}"), json!({ "gruppo": "Mondo", "volumi": 3 }));
    let p = invited(&app, 18531, false);
    for g in ["/api/series/tree?tutte=1", &format!("/api/series/{id}/inside")] {
        let (s, v) = p.get(g);
        assert!(s == 200 && v.to_string().contains("Mondo") && !v.to_string().contains("NASCOSTO"), "{g}: {s} {v}");
    }
    // the filters and the order of the loans do not tell what the answer hides
    for q in ["stato=scaduti", "persona=1", "sort=persona", "dal=2031-01-01", "gruppo=1"] { assert_eq!(p.get(&format!("/api/loans?{q}")).1, p.get("/api/loans").1, "{q}"); }
    // nor does a filter of the list tell what was paid
    assert_eq!(p.get("/api/books?con_prezzo=1").1["total"], p.get("/api/books").1["total"]);
    for (m, u) in [("GET", format!("/api/loans/{x}")), ("GET", "/api/loans/calendar".into()), ("GET", format!("/api/loans/receipt?ids={x}")), ("POST", "/api/loans/renew".into()), ("POST", "/api/loans/reminded".into()), ("GET", "/api/bookings".into()), ("GET", format!("/api/bookings?libro={b}")), ("POST", "/api/bookings".into()), ("PUT", "/api/bookings/order".into()), ("GET", "/api/borrowed".into()), ("POST", "/api/borrowed".into()), ("GET", "/api/stats/collection".into()), ("GET", "/api/stats/loans".into()), ("GET", "/api/export/stats".into()), ("GET", "/api/export/loans?formato=ics".into()), ("PUT", format!("/api/series/{id}/numbers")), ("POST", format!("/api/series/{id}/books")), ("POST", format!("/api/series/{id}/wishes")), ("DELETE", format!("/api/loans/{x}/renewals"))] {
        assert_eq!(p.send(m, &u, json!({})).0, 403, "{m} {u}");
    }
    // who manages from a phone has them all, but not the files, which stay with the computer of the library
    let q = invited(&app, 18531, true);
    for g in [format!("/api/loans/{x}"), "/api/bookings".into(), "/api/borrowed".into(), "/api/stats/collection".into(), "/api/stats/loans".into(), "/api/loans/calendar".into()] { assert_eq!(q.get(&g).0, 200, "{g}"); }
    for g in ["/api/export/stats", "/api/export/loans?formato=ics"] { assert_eq!(q.get(g).0, 403, "{g}"); }
}
