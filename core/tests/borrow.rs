//! The page of who borrows, asked through a real connection as their phone does.
use pinakes_core::{home, scrape::Recorded, App, Reply, Req};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpStream, sync::Arc};

fn library(port: u16) -> (Arc<App>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let app = Arc::new(App::with(dir.path(), Box::new(Recorded("tests/fixtures".into()))).unwrap());
    home::attach(&app, Box::new(|p| (p == "prestito.html").then(|| b"<h1>".to_vec())));
    ask(&app, "PUT", "/api/settings", json!({ "lingua": "it", "nome": "Casa" }));
    ask(&app, "PUT", "/api/net", json!({ "porta": port }));
    (app, dir)
}
fn call(app: &App, m: &str, p: &str, b: Value) -> (u16, Value) {
    match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => (s, v), _ => panic!("a file") }
}
fn ask(app: &App, m: &str, p: &str, b: Value) -> Value { let (s, v) = call(app, m, p, b); assert!(s < 300, "{m} {p}: {v}"); v }
fn send(port: u16, cookie: &str, origin: &str, m: &str, p: &str, b: Value) -> (u16, Value, String) {
    let b = if b.is_null() { String::new() } else { b.to_string() };
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(format!("{m} {p} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {origin}\r\nCookie: {cookie}\r\nContent-Length: {}\r\n\r\n{b}", b.len()).as_bytes()).unwrap();
    let mut out = vec![];
    s.read_to_end(&mut out).unwrap();
    let at = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&out[..at]).to_string();
    (head.split(' ').nth(1).unwrap().parse().unwrap(), serde_json::from_slice(&out[at + 4..]).unwrap_or(Value::Null), head)
}
struct Link { port: u16, cookie: String }
impl Link {
    fn send(&self, m: &str, p: &str, b: Value) -> (u16, Value) { let (s, v, _) = send(self.port, &self.cookie, &format!("http://127.0.0.1:{}", self.port), m, p, b); (s, v) }
    fn get(&self, p: &str) -> (u16, Value) { self.send("GET", p, Value::Null) }
}
fn code(app: &App, person: &Value, searches: bool) -> String {
    ask(app, "POST", &format!("/api/people/{person}/link"), json!({ "catalogo": searches }))["codici"][0]["url"].as_str().unwrap().split("prestito.html#").nth(1).unwrap().into()
}
fn enter(port: u16, code: &str) -> Result<Link, u16> {
    let (s, _, h) = send(port, "", &format!("http://127.0.0.1:{port}"), "POST", "/api/borrower/enter", json!({ "codice": code }));
    if s != 200 { return Err(s); }
    assert!(h.contains("HttpOnly") && h.contains("SameSite=Strict") && h.contains("Path=/api/borrower;"), "{h}");
    Ok(Link { port, cookie: h.split("Set-Cookie: ").nth(1).unwrap().split(';').next().unwrap().into() })
}
fn alone(app: &App) -> bool { ask(app, "GET", "/api/net", Value::Null)["indirizzi"].as_array().unwrap().is_empty() }

#[test]
fn who_borrows_sees_what_they_have_and_nothing_else() {
    let (app, _dir) = library(18561);
    let book = |t: &str| ask(&app, "POST", "/api/books", json!({ "titolo": t, "autori": [{ "nome": "Autore" }], "private_comment": "Segreto", "prezzo": 10, "tag": ["Segreto"] }))["id"].clone();
    let (a, b) = (book("Dune"), book("Emma"));
    let loan = |x: &Value, p: &str| ask(&app, "POST", "/api/loans", json!({ "libro_id": x, "persona": p, "data_prestito": "2025-01-01", "data_scadenza": "2025-02-01", "note": "Segreto" }))["id"].clone();
    let (mine, other) = (loan(&a, "Marta"), loan(&b, "Luca"));
    let marta = ask(&app, "GET", "/api/people?q=marta", Value::Null)["items"][0]["id"].clone();
    ask(&app, "PUT", &format!("/api/people/{marta}"), json!({ "nota": "Segreto", "contatti": "Segreto" }));
    assert_eq!(call(&app, "POST", &format!("/api/people/{marta}/link"), json!({})).0, 409, "with the network off a link would open nothing");
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let k = code(&app, &marta, false);
    assert!(!ask(&app, "GET", &format!("/api/people/{marta}/link"), Value::Null).to_string().contains(&k) && !app.db().query_row("SELECT valore FROM impostazioni WHERE chiave = 'prestiti_collegamenti'", [], |r| r.get::<_, String>(0)).unwrap().contains(&k), "the code is shown once and never kept");
    let p = enter(18561, &k).unwrap();
    let (s, v) = p.get("/api/borrower");
    assert!(s == 200 && v["nome"] == "Marta" && v["biblioteca"] == "Casa" && v["prestiti"].as_array().unwrap().len() == 1, "{v}");
    assert!(v["prestiti"][0]["titolo"] == "Dune" && v["prestiti"][0]["scaduto"] == 1 && v["prestiti"][0]["data_scadenza"] == "2025-02-01", "{v}");
    assert!(!v.to_string().contains("Segreto") && !v.to_string().contains("Luca") && !v.to_string().contains("Emma"), "{v}");
    // the rest of the library does not know this link, and this link does not know the rest
    for u in ["/api/books", "/api/people", "/api/settings", &format!("/api/covers/{a}"), "/api/net", "/api/backup"] { assert_eq!(p.get(u).0, 401, "{u}"); }
    for u in ["/api/borrower/books?q=emma", "/api/borrower/", "/api/borrower/../books", "/api/borrower//ask", &format!("/api/borrower/covers/{b}"), "/api/borrower/people"] { assert_eq!(p.get(u).0, 404, "{u}"); }
    // more time for their own loan, for nobody else's, and only a later day
    let time = |x: &Value, d: &str| p.send("POST", "/api/borrower/ask", json!({ "prestito": x, "fino": d })).0;
    let later = (chrono::Local::now() + chrono::Duration::days(30)).format("%Y-%m-%d").to_string();
    assert!(time(&other, &later) == 404 && time(&mine, "2025-01-15") == 422 && time(&mine, "domani") == 422);
    assert!(time(&mine, &later) == 200 && time(&mine, &later) == 200);
    let w = ask(&app, "GET", "/api/requests", Value::Null);
    assert!(w["items"].as_array().unwrap().len() == 1 && w["items"][0]["persona"] == "Marta" && w["items"][0]["tipo"] == "proroga" && w["items"][0]["fino"] == later.as_str(), "asked twice, it is one question: {w}");
    assert_eq!(p.get("/api/borrower").1["prestiti"][0]["data_scadenza"], "2025-02-01", "asking changes nothing");
    ask(&app, "PUT", &format!("/api/requests/{}", w["items"][0]["id"]), json!({ "accetta": true, "risposta": "Va bene" }));
    let v = p.get("/api/borrower").1;
    assert!(v["prestiti"][0]["data_scadenza"] == later.as_str() && v["richieste"][0]["stato"] == "accolta" && v["richieste"][0]["risposta"] == "Va bene", "{v}");
    assert_eq!(call(&app, "PUT", &format!("/api/requests/{}", w["items"][0]["id"]), json!({ "accetta": false })).0, 404, "answered once");
    // words are enough to ask for something else; many are too many
    assert_eq!(p.send("POST", "/api/borrower/ask", json!({ "testo": " " })).0, 422);
    assert_eq!(p.send("POST", "/api/borrower/ask", json!({ "testo": "x".repeat(501) })).0, 422);
    assert_eq!(p.send("POST", "/api/borrower/ask", json!({ "libro_id": b })).0, 404);
    let mut last = 200;
    for i in 0..25 { last = p.send("POST", "/api/borrower/ask", json!({ "testo": format!("Titolo {i}") })).0; }
    assert_eq!(last, 409);
    assert_eq!(ask(&app, "GET", "/api/requests", Value::Null)["items"].as_array().unwrap().len(), 20);
    // another site cannot ask in their name
    assert_eq!(send(18561, &p.cookie, "http://example.com", "POST", "/api/borrower/ask", json!({ "testo": "x" })).0, 403);
    // when the library breaks they are told that it did, not which of its tables
    app.db().execute("UPDATE libri SET copertina = x'00ff' WHERE id = ?", [a.as_i64()]).unwrap();
    let (s, v) = p.get(&format!("/api/borrower/covers/{a}"));
    assert!(s == 500 && v["data"].is_null() && !v.to_string().contains("copertina"), "{v}");
}

#[test]
fn a_link_that_searches_asks_for_what_it_finds_and_closes_when_told() {
    let (app, _dir) = library(18562);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let book = |b: Value| ask(&app, "POST", "/api/books", b)["id"].clone();
    let (a, _) = (book(json!({ "titolo": "Dune", "private_comment": "Segreto", "tag": ["Segreto"], "prezzo": 5 })), book(json!({ "titolo": "Dune da comprare", "is_desiderata": 1 })));
    let kept = book(json!({ "titolo": "Dune prezioso", "non_prestare": 1 }));
    // the only copy is lost: not at home here either, as in the catalogue
    let lost = book(json!({ "titolo": "Dune perduto" }));
    ask(&app, "PUT", &format!("/api/exemplars/{}", ask(&app, "GET", &format!("/api/books/{lost}"), Value::Null)["esemplari"][0]["id"]), json!({ "stato": "persa" }));
    let marta = ask(&app, "POST", "/api/people", json!({ "nome": "Marta" }))["id"].clone();
    let old = code(&app, &marta, false);
    let k = code(&app, &marta, true);
    assert_eq!(enter(18562, &old).err(), Some(401), "a new link takes the place of the old one");
    let p = enter(18562, &k).unwrap();
    assert!(enter(18562, &k).is_ok(), "it is not used up: they come back to it");
    let v = p.get("/api/borrower/books?q=dune").1;
    let of = |i: &Value| v["items"].as_array().unwrap().iter().find(|x| x["id"] == *i).cloned();
    assert!(v["total"] == 3 && of(&a).unwrap()["disponibile"] == 1 && of(&kept).unwrap()["disponibile"] == 0 && of(&lost).unwrap()["disponibile"] == 0, "{v}");
    assert_eq!(ask(&app, "GET", "/api/books?q=dune&disponibili=1", Value::Null)["items"].as_array().unwrap().iter().filter(|x| x["id"] == lost).count(), 0);
    assert!(!v.to_string().contains("Segreto") && !v.to_string().contains("prezzo"), "{v}");
    assert_eq!(p.get("/api/borrower/books?q=segreto").1["total"], 0);
    assert_eq!(p.send("POST", "/api/borrower/ask", json!({ "libro_id": a })).0, 200);
    assert_eq!(p.send("POST", "/api/borrower/ask", json!({ "libro_id": a })).0, 409);
    let r = ask(&app, "GET", "/api/requests", Value::Null)["items"][0]["id"].clone();
    ask(&app, "PUT", &format!("/api/requests/{r}"), json!({ "accetta": true, "data_scadenza": "2099-01-01" }));
    let v = p.get("/api/borrower").1;
    assert!(v["prestiti"][0]["titolo"] == "Dune" && v["prestiti"][0]["data_scadenza"] == "2099-01-01", "{v}");
    // a question can be taken back, only one's own and only while it waits
    let q = p.send("POST", "/api/borrower/ask", json!({ "testo": "Emma" })).1["id"].clone();
    assert!(p.send("DELETE", &format!("/api/borrower/ask/{q}"), Value::Null).0 == 200 && p.send("DELETE", &format!("/api/borrower/ask/{r}"), Value::Null).0 == 404);
    // it is not in a copy, and a person with the same number in another library is not this one
    app.db().execute("UPDATE persone SET created_at = '2001-01-01 00:00:00'", []).unwrap();
    assert_eq!(p.get("/api/borrower").0, 401);
    let k = code(&app, &marta, true);
    let p = enter(18562, &k).unwrap();
    ask(&app, "DELETE", &format!("/api/people/{marta}/link"), Value::Null);
    assert_eq!(p.get("/api/borrower").0, 401);
}

#[test]
fn codes_are_not_guessed() {
    let (app, _dir) = library(18563);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let marta = ask(&app, "POST", "/api/people", json!({ "nome": "Marta" }))["id"].clone();
    let k = code(&app, &marta, false);
    for _ in 0..5 { assert_eq!(enter(18563, &"0".repeat(32)).err(), Some(401)); }
    assert_eq!(enter(18563, &k).err(), Some(429));
}
