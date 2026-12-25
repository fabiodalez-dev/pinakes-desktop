//! The library open at home, asked through a real connection.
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
fn it_is_shut_until_it_is_opened_and_shut_again() {
    let (app, dir) = library(18471);
    assert!(TcpStream::connect(("127.0.0.1", 18471)).is_err());
    let s = ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    assert!(s["accesa"] == true && s["aperta"] == true && s["password"] == false);
    let (n, h, b) = wire(18471, "GET / HTTP/1.1\r\nHost: 127.0.0.1:18471\r\n\r\n");
    assert!(n == 200 && b == b"<h1>" && h.contains("Content-Security-Policy") && h.contains("X-Frame-Options: DENY"));
    // another port: the first is left
    ask(&app, "PUT", "/api/net", json!({ "porta": 18472 }));
    assert_eq!(wire(18472, "GET / HTTP/1.1\r\nHost: 127.0.0.1:18472\r\n\r\n").0, 200);
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(TcpStream::connect(("127.0.0.1", 18471)).is_err());
    // a taken port is said, and nothing changes
    let _other = std::net::TcpListener::bind(("0.0.0.0", 18473)).unwrap();
    let Reply::Json(409, e) = app.handle(Req::new("PUT", "/api/net", br#"{"porta":18473}"#.to_vec())) else { panic!() };
    assert_eq!(e["data"]["field"], "porta");
    assert_eq!(ask(&app, "GET", "/api/net", Value::Null)["porta"], 18472);
    // open when the program starts again
    ask(&app, "PUT", "/api/net", json!({ "accesa": false }));
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(TcpStream::connect(("127.0.0.1", 18472)).is_err());
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    ask(&app, "PUT", "/api/net", json!({ "accesa": false }));
    pinakes_core::db::set_setting(&app.db(), "rete_accesa", "1").unwrap();
    drop(app);
    let again = Arc::new(App::with(dir.path(), Box::new(Recorded("x".into()))).unwrap());
    home::attach(&again, Box::new(|_| None));
    assert_eq!(ask(&again, "GET", "/api/net", Value::Null)["aperta"], true);
}

#[test]
fn a_stranger_gets_nothing() {
    let (app, _dir) = library(18474);
    ask(&app, "POST", "/api/books", json!({ "titolo": "Segreto" }));
    ask(&app, "PUT", "/api/net", json!({ "accesa": true, "password": "lunga abbastanza" }));
    let out = Phone { port: 18474, cookie: String::new() };
    for (m, p) in [("GET", "/api/books"), ("GET", "/api/settings"), ("GET", "/api/net"), ("GET", "/api/backup"), ("GET", "/api/covers/1"), ("POST", "/api/scan"), ("DELETE", "/api/books/1")] {
        let (s, v, _) = out.send(m, p, Value::Null);
        assert!(s == 401 && !v.to_string().contains("Segreto") && !v.to_string().contains("segreto"), "{m} {p}: {s} {v}");
    }
    assert_eq!(out.send("GET", "/api/books", Value::Null).1["data"], json!({ "lingua": "it", "nome": "", "password": true }));
    assert_eq!(Phone { port: 18474, cookie: format!("pinakes={}", "a".repeat(64)) }.get("/api/books").0, 401);
    // a name given to this address by a site, another site in the same browser, a page that is not there
    let bad = |h: &str| wire(18474, h).0;
    assert_eq!(bad("GET / HTTP/1.1\r\nHost: cattivo.example:18474\r\n\r\n"), 403);
    assert_eq!(bad("GET / HTTP/1.1\r\nHost: 8.8.8.8:18474\r\n\r\n"), 403);
    assert_eq!(bad("GET / HTTP/1.1\r\n\r\n"), 403);
    assert_eq!(bad("POST /api/net/enter HTTP/1.1\r\nHost: 127.0.0.1:18474\r\nOrigin: http://cattivo.example\r\nContent-Length: 0\r\n\r\n"), 403);
    assert_eq!(bad("POST /api/net/enter HTTP/1.1\r\nHost: 127.0.0.1:18474\r\nContent-Length: 0\r\n\r\n"), 403);
    assert_eq!(bad("GET / HTTP/1.1\r\nHost: 127.0.0.1:18474\r\nHost: 127.0.0.1:18474\r\n\r\n"), 400);
    assert_eq!(bad("GET /../Cargo.toml HTTP/1.1\r\nHost: 127.0.0.1:18474\r\n\r\n"), 404);
}

#[test]
fn a_wrong_password_waits_after_five_times() {
    let (app, dir) = library(18475);
    let Reply::Json(422, _) = app.handle(Req::new("PUT", "/api/net", br#"{"password":"corta"}"#.to_vec())) else { panic!("a short password") };
    ask(&app, "PUT", "/api/net", json!({ "accesa": true, "password": "quella giusta" }));
    let kept: String = app.db().query_row("SELECT valore FROM impostazioni WHERE chiave = 'rete_password'", [], |r| r.get(0)).unwrap();
    assert!(!kept.contains("giusta"));
    // the right one opens, and only to look
    let p = Phone::enter(18475, json!({ "password": "quella giusta", "nome": " Telefono  di Anna " })).ok().unwrap();
    assert_eq!(p.get("/api/settings").1["rete"], "guarda");
    let d = ask(&app, "GET", "/api/net", Value::Null)["dispositivi"].clone();
    assert!(d[0]["nome"] == "Telefono di Anna" && d[0]["gestisce"] == false && d[0]["chiave"].is_null() && d.as_array().unwrap().len() == 1, "{d}");
    for _ in 0..5 { assert_eq!(Phone::enter(18475, json!({ "password": "sbagliata" })).err().unwrap().0, 403); }
    assert_eq!(Phone::enter(18475, json!({ "password": "quella giusta" })).err().unwrap().0, 429);
    // who is in stays in; without a password nobody enters by leaving it empty
    assert_eq!(p.get("/api/books").0, 200);
    // nothing of this goes in a copy
    ask(&app, "POST", "/api/books", json!({ "titolo": "Per la copia" }));
    let zip = dir.path().join("fuori.zip");
    pinakes_core::exchange::backup_to(&app, &zip).unwrap();
    let mut z = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
    for i in 0..z.len() {
        let mut b = vec![]; z.by_index(i).unwrap().read_to_end(&mut b).unwrap();
        let s = String::from_utf8_lossy(&b);
        assert!(!s.contains("rete_password") && !s.contains("Telefono di Anna"));
    }
}

#[test]
fn an_empty_password_is_no_password() {
    let (app, _dir) = library(18476);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    for b in [json!({ "password": "" }), json!({}), json!({ "codice": "" }), json!({ "codice": "x" })] { assert_eq!(Phone::enter(18476, b).err().unwrap().0, 403); }
}

#[test]
fn who_looks_does_not_touch_and_does_not_see_what_is_private() {
    let (app, _dir) = library(18477);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let b = ask(&app, "POST", "/api/books", json!({ "titolo": "Il nome della rosa", "private_comment": "NASCOSTO", "prezzo": 12.5, "value": 80, "from_where": "NASCOSTO", "review": "Bello", "autori": [{ "nome": "Umberto Eco" }] }))["id"].clone();
    ask(&app, "POST", &format!("/api/books/{b}/notes"), json!({ "testo": "NASCOSTO" }));
    ask(&app, "POST", &format!("/api/books/{b}/notes"), json!({ "testo": "Stat rosa", "citazione": true }));
    ask(&app, "POST", &format!("/api/books/{b}/readings"), json!({ "fine": "2026-01-02", "nota": "NASCOSTO" }));
    ask(&app, "POST", "/api/loans", json!({ "libro_id": b, "persona": "NASCOSTO", "contatto": "NASCOSTO", "note": "NASCOSTO" }));
    let shut = ask(&app, "POST", "/api/archives/units", json!({ "level": "fonds", "reference_code": "R", "constructed_title": "NASCOSTO", "published": 0 }))["id"].clone();
    ask(&app, "POST", "/api/archives/units", json!({ "level": "fonds", "reference_code": "A", "constructed_title": "Carte aperte", "published": 1 }));
    let png = include_bytes!("../../app/icons/32x32.png").to_vec();
    let Reply::Json(201, f) = app.handle(Req::new("POST", &format!("/api/archives/units/{shut}/files?nome=riservato.png"), png)) else { panic!() };

    let p = invited(&app, 18477, false);
    for g in ["/api/books", "/api/books?sort=titolo", "/api/books/near?q=il+nome+della+rossa", &format!("/api/books/{b}"), &format!("/api/books/{b}/diary"), &format!("/api/loans?libro={b}"), "/api/overview", "/api/overview/autore", "/api/collections", "/api/series/tree", "/api/parts", "/api/archives/units", "/api/archives/units?tutti=1&pubblici=0", "/api/archives/agents", "/api/settings"] {
        let (s, v) = p.get(g);
        assert!(s == 200 && !v.to_string().contains("NASCOSTO") && !v.to_string().contains("segreto") && !v.to_string().contains("12.5"), "{g}: {s} {v}");
    }
    let v = p.get(&format!("/api/books/{b}")).1;
    assert!(v["titolo"] == "Il nome della rosa" && v["review"] == "Bello" && v.get("private_comment").is_none() && v.get("value").is_none());
    assert_eq!(p.get(&format!("/api/books/{b}/diary")).1["appunti"][0]["testo"], "Stat rosa");
    // the name of who has it cannot be guessed by searching
    assert_eq!(p.get("/api/loans?q=NASCOSTO").1["items"].as_array().unwrap().len(), p.get("/api/loans?q=altro").1["items"].as_array().unwrap().len());
    assert_eq!(p.get("/api/archives/units").1["total"], 1);
    assert_eq!(p.get(&format!("/api/archives/units/{shut}")).0, 404);
    assert_eq!(p.get(&format!("/api/archives/files/{}", f["id"])).0, 404);
    for (m, u) in [("POST", "/api/books"), ("PUT", "/api/books/1"), ("DELETE", "/api/books/1"), ("DELETE", "/api/trash"), ("GET", "/api/books?cestino=1"), ("GET", "/api/export"), ("GET", "/api/backup"), ("POST", "/api/restore"), ("GET", "/api/copies"), ("GET", "/api/net"), ("POST", "/api/net/invite"), ("PUT", "/api/net"), ("GET", "/api/services"), ("GET", "/api/settings/discogs"), ("GET", "/api/update"), ("GET", "/api/covers/remote?url=http://127.0.0.1/"), ("GET", "/api/labels"), ("GET", "/api/archives/export"), ("GET", "/api/loans/people"), ("GET", "/api/import/discogs"), ("GET", "/api/books/1/market"), ("POST", "/api/books/1/ratings")] {
        assert_eq!(p.send(m, u, json!({})).0, 403, "{m} {u}");
    }
    // how the pages look on the computer is not decided from a phone
    assert_eq!(p.send("PUT", "/api/settings", json!({ "vista": "lista", "lingua": "de" })).0, 200);
    assert_eq!(ask(&app, "GET", "/api/settings", Value::Null)["lingua"], "it");
}

#[test]
fn who_is_allowed_manages_the_items_and_nothing_else() {
    let (app, _dir) = library(18478);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let p = invited(&app, 18478, true);
    assert_eq!(p.get("/api/settings").1["rete"], "gestisce");
    let (s, b, _) = p.send("POST", "/api/books", json!({ "titolo": "Dal telefono" }));
    assert!(s < 300, "{b}");
    assert_eq!(ask(&app, "GET", "/api/books", Value::Null)["total"], 1);
    for (m, u) in [("GET", "/api/backup"), ("POST", "/api/restore"), ("GET", "/api/copies"), ("PUT", "/api/net"), ("GET", "/api/net"), ("POST", "/api/net/invite"), ("GET", "/api/services"), ("GET", "/api/settings/custom"), ("POST", "/api/import"), ("GET", "/api/export")] {
        assert_eq!(p.send(m, u, json!({})).0, 403, "{m} {u}");
    }
    assert!(!p.get("/api/settings").1.to_string().contains("segreto"));
    // a code is good once
    let c = code(&app, false);
    assert!(Phone::enter(18478, json!({ "codice": c })).is_ok());
    assert_eq!(Phone::enter(18478, json!({ "codice": c })).err().unwrap().0, 403);
    // what is allowed changes at once, and so does being let in
    let id = |n: usize| ask(&app, "GET", "/api/net", Value::Null)["dispositivi"][n]["id"].as_str().unwrap().to_string();
    let first = id(0);
    ask(&app, "PUT", &format!("/api/net/devices/{first}"), json!({ "gestisce": false, "nome": "Tavoletta" }));
    assert_eq!(p.send("DELETE", "/api/books/1", Value::Null).0, 403);
    assert_eq!(ask(&app, "GET", "/api/net", Value::Null)["dispositivi"][0]["nome"], "Tavoletta");
    ask(&app, "DELETE", &format!("/api/net/devices/{first}"), Value::Null);
    assert_eq!(p.get("/api/books").0, 401);
}

#[test]
fn who_looks_never_meets_the_people() {
    let (app, _dir) = library(18483);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let b = ask(&app, "POST", "/api/books", json!({ "titolo": "Prestato" }))["id"].clone();
    let s = ask(&app, "POST", "/api/shelves", json!({ "scaffale": "A" }))["id"].clone();
    let p = ask(&app, "POST", "/api/people", json!({ "nome": "Zenobia", "contatti": "333 777", "nota": "Riservata" }))["id"].clone();
    ask(&app, "POST", "/api/loans", json!({ "libro_id": b, "persona_id": p }));
    let mut png = vec![];
    image::DynamicImage::new_rgb8(4, 4).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let Reply::Json(200, v) = app.handle(Req::new("POST", &format!("/api/people/{p}/photo"), png)) else { panic!("the photograph") };
    let face = format!("/api/covers/p{p}?v={}", v["foto"].as_str().unwrap());
    let (looks, manages) = (invited(&app, 18483, false), invited(&app, 18483, true));
    // the address, the card, the face: as if nobody were there
    for a in ["/api/people".to_string(), format!("/api/people/{p}"), "/api/loans/people".into(), format!("/api/codes?c=TES-{p}"), face.clone(), format!("{face}&mini=1"), "/api/export/loans?formato=csv".into(), "/api/labels?cosa=tessere&ids=1".into()] {
        let (s, v) = looks.get(&a);
        assert!(s == 403 || s == 404, "{a}: {s} {v}");
    }
    for (m, a) in [("POST", "/api/desk"), ("POST", "/api/moves"), ("POST", "/api/moves/undo"), ("POST", "/api/people")] { assert_eq!(looks.send(m, a, json!({ "codice": "TES-1", "nome": "x" })).0, 403, "{a}"); }
    for a in ["/api/loans".to_string(), format!("/api/loans?persona={p}"), format!("/api/books/{b}"), "/api/books".into(), "/api/overview".into(), format!("/api/shelves/{s}"), format!("/api/books/{b}/diary")] {
        let (s, v) = looks.get(&a);
        let v = v.to_string();
        assert!(s == 200 && !["Zenobia", "333 777", "Riservata", "\"persona\"", "persona_id"].iter().any(|w| v.contains(w)), "{a}: {v}");
    }
    // a label opens its page, for who looks too
    assert_eq!(looks.get(&format!("/api/codes?c=LIB-{b}")).1["id"], b);
    assert_eq!(looks.get(&format!("/api/codes?c=POS-{s}")).1["id"], s);
    // who manages the library has them, but takes no file of the history away
    assert_eq!(manages.get(&format!("/api/people/{p}")).1["contatti"], "333 777");
    assert_eq!(manages.get(&format!("/api/codes?c=TES-{p}")).1["tipo"], "persona");
    assert_eq!(manages.get("/api/export/loans").0, 403);
}

#[test]
fn a_square_code_opens_the_page_from_home() {
    let (app, _dir) = library(18484);
    let s = ask(&app, "POST", "/api/shelves", json!({ "scaffale": "A" }))["id"].clone();
    let of = |app: &App| match app.handle(Req::new("GET", "/api/labels?cosa=scaffali&misura=50x25&codice=qr", vec![])) { Reply::File { bytes, .. } => bytes.len(), _ => panic!("no label") };
    let shut = of(&app);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    assert!(of(&app) > shut, "with the network on there is an address in it");
    // what is in it opens here too
    let url = format!("{}#/c/POS-{s}", ask(&app, "GET", "/api/net", Value::Null)["indirizzi"][0].as_str().unwrap());
    assert_eq!(ask(&app, "GET", &format!("/api/codes?c={}", url.replace(':', "%3A").replace('/', "%2F").replace('#', "%23")), Value::Null)["id"], s);
}

#[test]
fn the_same_phone_does_not_become_two() {
    let (app, _dir) = library(18479);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true, "password": "lunga abbastanza" }));
    let p = Phone::enter(18479, json!({ "password": "lunga abbastanza" })).ok().unwrap();
    let (s, _, h) = p.send("POST", "/api/net/enter", json!({ "password": "lunga abbastanza" }));
    assert_eq!(s, 200);
    let d = ask(&app, "GET", "/api/net", Value::Null)["dispositivi"].clone();
    assert!(d.as_array().unwrap().len() == 1 && d[0]["nome"] == "iPhone", "{d}");
    assert_eq!(p.get("/api/books").0, 401);
    let now = Phone { port: 18479, cookie: h.split("Set-Cookie: ").nth(1).unwrap().split(';').next().unwrap().into() };
    assert_eq!(now.get("/api/books").0, 200);
    assert_eq!(now.send("POST", "/api/net/leave", Value::Null).0, 200);
    assert_eq!(now.get("/api/books").0, 401);
}

#[test]
fn what_is_kept_back_does_not_show_through() {
    let (app, dir) = library(18480);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let png = || include_bytes!("../../app/icons/32x32.png").to_vec();
    let send = |p: &str| { let Reply::Json(s, v) = app.handle(Req::new("POST", p, png())) else { panic!() }; assert!(s < 300, "{p}: {v}"); v };
    let unit = |code: &str, up: &Value, open: i32| ask(&app, "POST", "/api/archives/units", json!({ "parent_id": up, "level": "file", "reference_code": code, "constructed_title": code, "published": open, "acquisition_source": "COMPRATO" }))["id"].clone();
    let top = unit("Aperto", &Value::Null, 1);
    let shut = unit("Chiuso", &top, 0);
    let who = ask(&app, "POST", "/api/archives/agents", json!({ "type": "person", "authorised_form": "PERSONA SEGRETA" }))["id"].clone();
    let both = ask(&app, "POST", "/api/archives/agents", json!({ "type": "person", "authorised_form": "Persona nota" }))["id"].clone();
    ask(&app, "PUT", &format!("/api/archives/units/{shut}"), json!({ "soggetti": [{ "id": who, "role": "creator" }, { "id": both, "role": "creator" }] }));
    ask(&app, "PUT", &format!("/api/archives/units/{top}"), json!({ "soggetti": [{ "id": both, "role": "creator" }] }));
    ask(&app, "POST", "/api/archives/relations", json!({ "da_tipo": "soggetti", "da_id": both, "a_tipo": "soggetti", "a_id": who, "ric_predicate": "isRelatedTo" }));
    let (f, g) = (send(&format!("/api/archives/units/{shut}/files?nome=a.png")), send(&format!("/api/archives/units/{top}/files?nome=b.png")));
    let b = ask(&app, "POST", "/api/books", json!({ "titolo": "Con copertina", "editore": "Casa" }))["id"].clone();
    let photo = send(&format!("/api/books/{b}/photos"));
    let c = ask(&app, "POST", "/api/collections", json!({ "nome": "Mare", "libri": [b] }))["id"].clone();
    ask(&app, "PUT", &format!("/api/collections/{c}/books/{b}"), json!({ "nota": "SOLO MIO" }));

    let a = ask(&app, "POST", "/api/authors", json!({ "nome": "Umberto Eco" }))["id"].as_i64().unwrap();
    let known = ask(&app, "GET", &format!("/api/authors/{a}/people/Q12807"), Value::Null);
    let face = ask(&app, "PUT", &format!("/api/authors/{a}"), known)["ritratto"].as_str().unwrap().to_string();
    std::fs::write(dir.path().join("copertine/r1-2.png"), png()).unwrap();

    let p = invited(&app, 18480, false);
    let seen = |u: &str| { let (s, v) = p.get(u); (s, v.to_string()) };
    // the portrait of an author is seen, a picture nobody has any more is not; and nobody asks Wikidata from outside
    assert_eq!((seen(&format!("/api/covers/r{a}?v={face}")).0, seen("/api/covers/r1?v=r1-2.png").0), (200, 404));
    assert_eq!(seen(&format!("/api/authors/{a}/people")).0, 403);
    for u in ["/api/archives/agents".to_string(), format!("/api/archives/agents/{both}"), format!("/api/archives/units/{top}"), "/api/archives/units?tutti=1".into(), format!("/api/collections/{c}")] {
        let (s, v) = seen(&u);
        assert!(s == 200 && !["SEGRETA", "COMPRATO", "Chiuso", "SOLO MIO"].iter().any(|x| v.contains(x)), "{u}: {s} {v}");
    }
    assert_eq!(seen(&format!("/api/archives/agents/{who}")).0, 404);
    assert_eq!(p.get("/api/archives/units").1["items"][0]["dentro"], 0);
    assert_eq!(p.get("/api/archives/agents").1["items"][0]["unita"], 1);
    let cover = |at: &Value, f: &Value| seen(&format!("/api/covers/a{at}?v={}", f["file"].as_str().unwrap())).0;
    assert_eq!((cover(&shut, &f), cover(&top, &g), cover(&top, &f)), (404, 200, 404));
    let pic = format!("/api/covers/f{b}?v={}", photo["file"].as_str().unwrap_or_else(|| panic!("{photo}")));
    assert_eq!((seen(&pic).0, seen(&format!("/api/books/{b}/diary")).0), (200, 200));
    // the owner still sees all of it
    assert_eq!(ask(&app, "GET", "/api/archives/agents", Value::Null)["total"], 2);
    assert_eq!(ask(&app, "GET", "/api/archives/units", Value::Null)["items"][0]["dentro"], 1);
    // in the bin, it is gone for the others
    ask(&app, "DELETE", &format!("/api/books/{b}"), Value::Null);
    assert_eq!((seen(&pic).0, seen(&format!("/api/books/{b}/diary")).0, seen(&format!("/api/covers/{b}")).0), (404, 404, 404));

    // who manages does not take the archives away, nor empty the bin, nor name a file as a program
    let m = invited(&app, 18480, true);
    for (a, u) in [("GET", "/api/archives/export?formato=ead3"), ("POST", "/api/archives/import?esegui=1"), ("DELETE", "/api/trash"), ("DELETE", "/api/trash/1")] { assert_eq!(m.send(a, u, json!({})).0, 403, "{u}"); }
    for (name, want) in [("Lettera.bat", "Lettera.bat.png"), ("Foto.PNG", "Foto.PNG"), ("a.png.exe. ", "a.png.exe.png"), ("x.png:y.cmd", "x.png_y.cmd.png")] {
        assert_eq!(m.send("PUT", &format!("/api/archives/files/{}", g["id"]), json!({ "nome": name })).0, 200);
        let Reply::File { name, .. } = app.handle(Req::new("GET", &format!("/api/archives/files/{}", g["id"]), vec![])) else { panic!() };
        assert_eq!(name, want);
    }
    drop(dir);
}

#[test]
fn a_crowd_with_the_password_does_not_send_away_who_manages() {
    let (app, _dir) = library(18481);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let m = invited(&app, 18481, true);
    // fifty more, as the password would let in, written where they are kept: trying the password fifty times is slow
    let mut l: Vec<Value> = serde_json::from_str(&app.db().query_row("SELECT valore FROM impostazioni WHERE chiave = 'rete_dispositivi'", [], |r| r.get::<_, String>(0)).unwrap()).unwrap();
    l[0]["visto"] = json!("2020-01-01T00:00:00");
    for i in 0..49 { l.push(json!({ "id": format!("x{i}"), "nome": "x", "gestisce": false, "chiave": "", "creato": "", "visto": "2026-01-01T00:00:00", "ip": "" })); }
    pinakes_core::db::set_setting(&app.db(), "rete_dispositivi", &json!(l).to_string()).unwrap();
    for _ in 0..3 { invited(&app, 18481, false); }
    assert_eq!(m.get("/api/books").0, 200);
    assert_eq!(ask(&app, "GET", "/api/net", Value::Null)["dispositivi"].as_array().unwrap().len(), 50);
}

#[test]
fn a_byte_now_and_then_does_not_hold_the_place() {
    let (app, _dir) = library(18482);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    let mut s = TcpStream::connect(("127.0.0.1", 18482)).unwrap();
    s.write_all(b"GET / HTTP/1.1\r\nX: ").unwrap();
    let from = std::time::Instant::now();
    s.set_read_timeout(Some(std::time::Duration::from_secs(1))).unwrap();
    let ended = loop {
        if from.elapsed().as_secs() > 40 { break false; }
        if s.write_all(b"a").is_err() { break true; }
        match s.read(&mut [0; 16]) { Ok(0) => break true, Err(e) if !matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => break true, _ => {} }
    };
    assert!(ended);
}

#[test]
fn tags_fields_and_attachments_are_for_the_owner() {
    let (app, _dir) = library(18499);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let f = ask(&app, "POST", "/api/fields", json!({ "nome": "Pagato", "tipo": "testo" }))["id"].clone();
    let k = ask(&app, "POST", "/api/types", json!({ "nome": "Francobollo" }))["codice"].clone();
    for (t, v) in [("Alfa", "tantissimo"), ("Beta", "poco")] { ask(&app, "POST", "/api/books", json!({ "titolo": t, "tipo_media": k, "tag": [format!("Segreto di {t}")], "campi": { f.to_string(): v } })); }
    let Reply::Json(201, a) = app.handle(Req::new("POST", "/api/books/1/attachments?nome=scontrino.txt", b"ciao".to_vec())) else { panic!() };
    let p = invited(&app, 18499, false);
    for g in ["/api/books", "/api/books/1", "/api/overview", "/api/options", "/api/types"] {
        let (s, v) = p.get(g);
        let said = v.to_string();
        assert!(s == 200 && !said.contains("Segreto") && !said.contains("tantissimo") && !said.contains("scontrino") && !said.contains("Pagato"), "{g}: {v}");
    }
    assert!(p.get("/api/types").1["items"].as_array().unwrap().iter().any(|t| t["codice"] == k), "a kind is how an item looks, it is no secret");
    for g in ["/api/tags".to_string(), "/api/fields".into(), "/api/overview/tag".into(), format!("/api/attachments/{}", a["id"]), format!("/api/covers/{}", a["file"].as_str().unwrap())] { assert!(p.get(&g).0 >= 400, "{g}"); }
    // nor by asking, and reading the answer in how many there are or in what order
    for (q, n) in [("q=Segreto", 0), ("q=tantissimo", 0), ("tag=1", 2), ("campo_1=poco", 2), ("q=tantissimo&pubblici=0", 0)] { assert_eq!(p.get(&format!("/api/books?{q}")).1["total"], n, "{q}"); }
    assert_eq!(p.get("/api/books?sort=campo_1").1["items"], p.get("/api/books").1["items"]);
}
#[test]
fn how_somebody_reads_is_not_for_guests() {
    let (app, _dir) = library(18541);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let b = ask(&app, "POST", "/api/books", json!({ "titolo": "Lungo", "numero_pagine": 900 }))["id"].clone();
    ask(&app, "POST", &format!("/api/books/{b}/sessions"), json!({ "minuti": 40, "pagine": 20, "nota": "NASCOSTO" }));
    let p = invited(&app, 18541, false);
    let d = p.get(&format!("/api/books/{b}/diary")).1;
    assert!(d["sedute"] == json!([]) && d.get("tempo").is_none(), "{d}");
    // the hours it takes would tell the pace
    assert_eq!(p.get("/api/books?ore=1").1["total"], 1);
    for (m, u) in [("GET", "/api/timer"), ("POST", "/api/timer"), ("POST", "/api/books/1/sessions"), ("PUT", "/api/sessions/1"), ("DELETE", "/api/sessions/1"), ("GET", "/api/stats/reading")] {
        assert_eq!(p.send(m, u, json!({})).0, 403, "{m} {u}");
    }
    // the colours of the library go to the phones; light or dark, and how large the text is, they know by themselves
    ask(&app, "PUT", "/api/settings", json!({ "accento": "#1f5fc4", "tema": "scuro" }));
    let s = p.get("/api/settings").1;
    assert!(s["accento"] == "#1f5fc4" && s.get("tema").is_none(), "{s}");
    let m = invited(&app, 18541, true);
    assert_eq!(m.get(&format!("/api/books/{b}/diary")).1["sedute"][0]["pagine"], 20);
}

fn named(app: &App, port: u16, person: &Value) -> Phone {
    let c = ask(app, "POST", "/api/net/invite", json!({ "lettore": person["id"] }))["codici"][0]["url"].as_str().unwrap().rsplit('/').next().unwrap().to_string();
    let p = Phone::enter(port, json!({ "codice": c })).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(Phone::enter(port, json!({ "codice": c })).err().unwrap().0, 403, "a link opens once");
    p
}

#[test]
fn a_person_does_from_their_phone_what_they_were_told_they_may() {
    let (app, _dir) = library(18551);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let new = |b: Value| ask(&app, "POST", "/api/books", b)["id"].clone();
    let a = new(json!({ "titolo": "Per tutti", "rating": 5, "private_comment": "Mio", "prezzo": 10, "tag": ["Mio tag"] }));
    let hidden = new(json!({ "titolo": "Solo per grandi" }));
    let film = new(json!({ "titolo": "Un film", "tipo_media": "dvd", "classificazione_eta": "VM18" }));
    let tagged = new(json!({ "titolo": "Con il tag", "tag": ["Riservati"] }));
    let tag = ask(&app, "GET", "/api/tags", Value::Null)["items"].as_array().unwrap().iter().find(|t| t["nome"] == "Riservati").unwrap()["id"].clone();
    let child = ask(&app, "POST", "/api/readers", json!({ "nome": "Leo", "eta": 12, "tag": [tag] }));
    ask(&app, "PUT", &format!("/api/books/{hidden}/hidden"), json!({ "lettori": [child["id"]] }));
    ask(&app, "POST", "/api/loans", json!({ "libro_id": hidden, "persona": "Marta" }));
    let p = named(&app, 18551, &child);
    assert!(p.get("/api/settings").1["rete"] == "guarda" && p.get("/api/settings").1["persona"] == "Leo");
    // what is kept from them is nowhere: not in the lists, not by its number, not in the figures, not as a picture
    let l = p.get("/api/books").1;
    assert!(l["total"] == 1 && l["items"][0]["titolo"] == "Per tutti", "{l}");
    assert!(l["items"][0]["rating"].is_null() && !l.to_string().contains("Mio") && !l.to_string().contains("prezzo"), "{l}");
    assert_eq!(p.get("/api/overview").1["totali"]["libri"], 1);
    assert!(p.get("/api/stats").1["totali"]["libri"] == 1 && p.get("/api/stats").1["totali"]["valore"].is_null());
    for b in [&hidden, &film, &tagged] {
        for u in [format!("/api/books/{b}"), format!("/api/books/{b}/diary"), format!("/api/covers/{b}")] { assert_eq!(p.get(&u).0, 404, "{u}"); }
        for (m, u) in [("POST", format!("/api/books/{b}/readings")), ("PUT", format!("/api/books/{b}")), ("PUT", format!("/api/books/{b}/wish"))] { assert_eq!(p.send(m, &u, json!({ "fine": "2025-01-01" }).clone()).0 / 100, 4, "{m} {u}"); }
    }
    // their own reading they write, and it is theirs alone
    assert_eq!(p.send("PUT", &format!("/api/books/{a}"), json!({ "rating": 3, "stato_lettura": "in_lettura", "private_comment": "Di Leo" })).0, 200);
    assert_eq!(p.send("POST", &format!("/api/books/{a}/notes"), json!({ "testo": "Che bello" })).0, 201);
    assert!(p.get(&format!("/api/books/{a}")).1["private_comment"] == "Di Leo" && p.get(&format!("/api/books/{a}/diary")).1["appunti"][0]["testo"] == "Che bello");
    let mine = ask(&app, "GET", &format!("/api/books/{a}"), Value::Null);
    assert!(mine["rating"] == 5 && mine["private_comment"] == "Mio", "{mine}");
    // and nothing else, even hidden among what they may
    for (m, u, b) in [("PUT", format!("/api/books/{a}"), json!({ "rating": 3, "titolo": "Altro" })), ("DELETE", format!("/api/books/{a}"), Value::Null), ("GET", "/api/readers".into(), Value::Null), ("PUT", "/api/readers/now".into(), json!({ "id": null })),
        ("PUT", format!("/api/books/{a}/hidden"), json!({ "lettori": [] })), ("GET", "/api/people".into(), Value::Null), ("POST", "/api/loans".into(), json!({ "libro_id": a, "persona": "X" })), ("PUT", format!("/api/readers/{}", child["id"]), json!({ "livello": "gestisce" }))] {
        assert_eq!(p.send(m, &u, b).0, 403, "{m} {u}");
    }
    // a wish is all they add
    let (s, w, _) = p.send("POST", "/api/books", json!({ "titolo": "Un sogno", "is_desiderata": 0, "prezzo": 3, "posizione_id": 1 }));
    assert!(s == 201 && w["is_desiderata"] == 1, "{w}");
    assert!(p.get("/api/books?desiderata=1").1["total"] == 1 && ask(&app, "GET", "/api/books?desiderata=casa", Value::Null)["total"] == 1 && ask(&app, "GET", "/api/books?desiderata=1", Value::Null)["total"] == 0);
    assert!(ask(&app, "GET", &format!("/api/books/{}", w["id"]), Value::Null)["prezzo"].is_null());
    // the same person may lend from now on, on the phone they already have
    ask(&app, "PUT", &format!("/api/readers/{}", child["id"]), json!({ "livello": "presta" }));
    assert_eq!(p.get("/api/settings").1["rete"], "presta");
    let (s, v, _) = p.send("POST", "/api/loans", json!({ "libro_id": a, "persona": "Marta" }));
    assert_eq!(s, 201, "{v}");
    assert_eq!(p.send("POST", "/api/loans", json!({ "libro_id": tagged, "persona": "Marta" })).0, 404);
    let loans = p.get("/api/loans").1;
    assert!(loans["items"].as_array().unwrap().len() == 1 && loans["items"][0]["persona"] == "Marta", "{loans}");
    let other = ask(&app, "GET", "/api/loans", Value::Null)["items"].as_array().unwrap().iter().find(|x| x["libro_id"] == hidden).unwrap()["id"].clone();
    assert_eq!(p.send("POST", &format!("/api/loans/{other}/return"), json!({})).0, 404);
    assert_eq!(p.send("POST", &format!("/api/loans/{}/return", v["id"]), json!({})).0, 200);
    assert_eq!(p.send("DELETE", &format!("/api/loans/{}", v["id"]), Value::Null).0, 403, "it is history");
    let wrong = p.send("POST", "/api/loans", json!({ "libro_id": a, "persona": "Sbagliata" })).1["id"].clone();
    assert_eq!(p.send("DELETE", &format!("/api/loans/{wrong}"), Value::Null).0, 200);
    assert_eq!(p.send("PUT", &format!("/api/books/{a}"), json!({ "titolo": "Altro" })).0, 403);
    // who may change everything sees everything, still with votes of their own
    ask(&app, "PUT", &format!("/api/readers/{}", child["id"]), json!({ "livello": "gestisce" }));
    assert!(p.get("/api/books?desiderata=0").1["total"] == 4 && p.get(&format!("/api/books/{a}")).1["rating"] == 3);
    let (s, v, _) = p.send("POST", "/api/books", json!({ "titolo": "Portato da Leo", "rating": 4 }));
    assert_eq!(s, 201, "{v}");
    assert!(ask(&app, "GET", &format!("/api/books/{}", v["id"]), Value::Null)["rating"].is_null());
    for (m, u) in [("GET", "/api/readers"), ("GET", "/api/backup"), ("PUT", "/api/net")] { assert_eq!(p.send(m, u, json!({})).0, 403, "{m} {u}"); }
    // sent away with the person
    ask(&app, "DELETE", &format!("/api/readers/{}", child["id"]), Value::Null);
    assert_eq!(p.get("/api/books").0, 401);
    assert_eq!(ask(&app, "GET", "/api/net", Value::Null)["dispositivi"], json!([]));
}

#[test]
fn the_link_of_one_does_not_spoil_the_link_of_another() {
    let (app, _dir) = library(18552);
    ask(&app, "PUT", "/api/net", json!({ "accesa": true }));
    if alone(&app) { return; }
    let person = |n: &str| ask(&app, "POST", "/api/readers", json!({ "nome": n }));
    let (a, b) = (person("Anna"), person("Bruno"));
    let link = |w: &Value| { let v = ask(&app, "POST", "/api/net/invite", json!({ "lettore": w["id"], "giorno": true })); assert_eq!(v["minuti"], 1440); v["codici"][0]["url"].as_str().unwrap().rsplit('/').next().unwrap().to_string() };
    let (first, two, again) = (link(&a), link(&b), link(&a));
    // the code of a device comes and goes without touching them
    invited(&app, 18552, false);
    ask(&app, "DELETE", "/api/net/invite", Value::Null);
    assert_eq!(Phone::enter(18552, json!({ "codice": first })).err().unwrap().0, 403, "a new link for the same person takes the place of the old one");
    let name = |c: &str| Phone::enter(18552, json!({ "codice": c })).ok().unwrap().get("/api/settings").1["persona"].clone();
    assert!(name(&two) == "Bruno" && name(&again) == "Anna");
    // a person of a library put back from elsewhere is not somebody else with the same number
    let p = { let c = link(&a); Phone::enter(18552, json!({ "codice": c })).ok().unwrap() };
    app.db().execute("UPDATE lettori SET codice = 'altro' WHERE nome = 'Anna'", []).unwrap();
    assert_eq!(p.get("/api/books").0, 401);
}
