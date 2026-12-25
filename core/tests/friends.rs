//! The libraries of others, asked through real connections: another library of this program, and a page on a small server.
mod common;
use common::*;
use pinakes_core::{home, scrape::Recorded, App, Reply, Req};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpListener, sync::{Arc, Mutex}};

fn ask(app: &App, m: &str, p: &str, b: Value) -> Value {
    match app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => { assert!(s < 300, "{m} {p}: {v}"); v } _ => panic!("a file") }
}
/// Gives the same answer to everybody, and keeps what was asked.
fn server(head: &str, body: String) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let (at, seen, head) = (format!("http://127.0.0.1:{}", l.local_addr().unwrap().port()), Arc::new(Mutex::new(vec![])), head.to_string());
    let s = seen.clone();
    std::thread::spawn(move || for c in l.incoming().flatten() {
        let mut c = c;
        let mut b = [0; 4096];
        let n = c.read(&mut b).unwrap_or(0);
        s.lock().unwrap().push(String::from_utf8_lossy(&b[..n]).to_string());
        let _ = c.write_all(format!("HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
    });
    (at, seen)
}

#[test]
fn a_link_searches_the_other_library_asks_for_an_item_and_sees_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let other = Arc::new(App::with(dir.path(), Box::new(Recorded(fixtures()))).unwrap());
    home::attach(&other, Box::new(|_| None));
    ask(&other, "PUT", "/api/settings", json!({ "lingua": "it", "nome": "Casa di Lia" }));
    ask(&other, "PUT", "/api/net", json!({ "porta": 18586, "accesa": true }));
    ask(&other, "POST", "/api/books", json!({ "titolo": "Dune", "autori": [{ "nome": "Frank Herbert" }], "prezzo": 77.5, "private_comment": "Segreta" }));
    let me = ask(&other, "POST", "/api/people", json!({ "nome": "Io" }))["id"].clone();
    let url = ask(&other, "POST", &format!("/api/people/{me}/link"), json!({ "catalogo": true }))["codici"][0]["url"].as_str().unwrap_or("").to_string();
    let code = url.split_once('#').unwrap().1.to_string();
    let link = format!("http://127.0.0.1:18586/prestito.html#{code}");

    let l = lib();
    assert_eq!(l.no("POST", "/api/friends", json!({ "indirizzo": "http://127.0.0.1:18586/prestito.html" })).0, 422);
    assert_eq!(l.no("POST", "/api/friends", json!({ "indirizzo": format!("http://127.0.0.1:18586/prestito.html#{}", "0".repeat(32)) })).0, 409);
    let id = l.post("/api/friends", json!({ "indirizzo": link }))["id"].clone();
    let all = l.get("/api/friends");
    assert_eq!((&all["items"][0]["nome"], &all["items"][0]["tipo"], &all["items"][0]["manca"]), (&json!("Casa di Lia"), &json!("collegamento"), &json!(false)));
    assert!(!all.to_string().contains(&code), "the code is not told again");
    let r = l.get("/api/friends/search?q=dune");
    let x = &r["items"][0]["items"][0];
    assert_eq!((&x["titolo"], &x["autori"], &x["disponibile"]), (&json!("Dune"), &json!("Frank Herbert"), &json!(true)));
    assert!(!r.to_string().contains("Segreta") && !r.to_string().contains("77"));
    l.post(&format!("/api/friends/{id}/ask"), json!({ "libro": x["id"], "testo": "Fino a maggio?" }));
    assert_eq!(l.no("POST", &format!("/api/friends/{id}/ask"), json!({ "libro": x["id"] })), (409, "La richiesta c’è già.".into()));
    let asked = ask(&other, "GET", "/api/requests", Value::Null);
    assert_eq!((&asked["items"][0]["testo"], &asked["items"][0]["persona"]), (&json!("Fino a maggio?"), &json!("Io")));
    ask(&other, "PUT", &format!("/api/requests/{}", asked["items"][0]["id"]), json!({ "accetta": true, "risposta": "Volentieri" }));
    let s = l.get(&format!("/api/friends/{id}"));
    assert_eq!((&s["prestiti"][0]["titolo"], &s["richieste"][0]["stato"], &s["richieste"][0]["risposta"]), (&json!("Dune"), &json!("accolta"), &json!("Volentieri")));

    // the code stays on this computer: a copy has the friend, and says what is missing
    assert!(!String::from_utf8(l.file("/api/export/json")).unwrap().contains(&code));
    // the link taken back there no longer opens, and the search of the others goes on
    ask(&other, "DELETE", &format!("/api/people/{me}/link"), Value::Null);
    assert_eq!(l.get("/api/friends/search?q=dune")["items"][0]["errore"], "Il collegamento non è più valido: ne serve uno nuovo.");
    ask(&other, "PUT", "/api/net", json!({ "accesa": false }));
    assert_eq!(l.get("/api/friends/search?q=dune")["items"][0]["total"], 0);
    l.del(&format!("/api/friends/{id}"));
    assert_eq!(l.get("/api/friends")["items"], json!([]));
}

#[test]
fn a_public_page_is_searched_and_what_it_says_is_only_text() {
    let list = json!({ "formato": "pinakes-pagina", "nome": "Libri di Ugo", "titoli": [
        { "id": 3, "titolo": "Perché no\u{1b}[2J", "autori": "Jane Austen", "anno": 1815, "isbn": "9788806219352" },
        { "id": "../../x", "titolo": "Perché sì", "anno": "javascript:alert(1)" }, { "id": 5, "titolo": "Perché mai", "desiderato": true }, 7, { "titolo": ["no"] }] });
    let (at, seen) = server("200 OK", list.to_string());
    let l = lib();
    l.post("/api/friends", json!({ "indirizzo": format!("{at}/libri/schede/3.html?da=io"), "nome": "Ugo" }));
    let r = l.get("/api/friends/search?q=PERCHE")["items"][0].clone();
    assert_eq!((&r["amico"]["nome"], r["total"].as_i64()), (&json!("Ugo"), Some(2)));
    assert_eq!((&r["items"][0]["titolo"], &r["items"][0]["pagina"]), (&json!("Perché no[2J"), &json!(format!("{at}/libri/schede/3.html"))));
    assert_eq!((&r["items"][1]["pagina"], &r["items"][1]["anno"], &r["items"][1]["id"]), (&Value::Null, &Value::Null, &Value::Null));
    assert_eq!(l.get("/api/friends/search?q=978-88-06-21935-2")["items"][0]["total"], 1);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1, "the list is asked once for a while");
    assert!(seen[0].starts_with("GET /libri/catalogo.json ") && !seen[0].to_lowercase().contains("cookie"), "{}", seen[0]);
}

#[test]
fn nobody_is_followed_elsewhere_and_what_is_not_a_library_is_refused() {
    let (hidden, seen) = server("200 OK", json!({ "formato": "pinakes-pagina", "titoli": [] }).to_string());
    let (at, _) = server(&format!("302 Found\r\nLocation: {hidden}/catalogo.json"), String::new());
    let (page, _) = server("200 OK", "<html>".into());
    let l = lib();
    for a in [at.as_str(), page.as_str(), "http://169.254.169.254/", "http://8.8.8.8/", "file:///etc/passwd", ""] { assert_eq!(l.no("POST", "/api/friends", json!({ "indirizzo": a })).0, 422, "{a}"); }
    assert!(seen.lock().unwrap().is_empty());
    assert_eq!(l.get("/api/friends")["items"], json!([]));
}
