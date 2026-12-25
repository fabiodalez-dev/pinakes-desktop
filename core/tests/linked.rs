//! What the owner links outside: a Jellyfin server, read, and a Mastodon account, written to only when asked. Both are small
//! servers on this computer that keep what they were asked.
mod common;
use common::*;
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpListener, sync::{Arc, Mutex}};

type Asked = Arc<Mutex<Vec<String>>>;
/// Answers by the beginning of the address; what it does not know is a 404.
fn server(answers: Vec<(&'static str, &'static str, Value)>) -> (String, Asked) {
    let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let (at, seen) = (format!("http://127.0.0.1:{}", l.local_addr().unwrap().port()), Asked::default());
    let s = seen.clone();
    std::thread::spawn(move || for mut c in l.incoming().flatten() {
        let (mut all, mut b) = (vec![], [0; 4096]);
        loop {
            let n = c.read(&mut b).unwrap_or(0);
            all.extend(&b[..n]);
            let t = String::from_utf8_lossy(&all).to_string();
            let Some((head, body)) = t.split_once("\r\n\r\n") else { if n == 0 { break } else { continue } };
            let long = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|n| n.parse().ok())).unwrap_or(0);
            if body.len() >= long || n == 0 { break; }
        }
        let t = String::from_utf8_lossy(&all).to_string();
        let to = t.split(' ').take(2).collect::<Vec<_>>().join(" ");
        let (status, body) = answers.iter().find(|a| to.starts_with(a.0)).map_or(("404 Not Found", Value::Null), |a| (a.1, a.2.clone()));
        s.lock().unwrap().push(t);
        let body = body.to_string();
        let _ = c.write_all(format!("HTTP/1.1 {status}\r\nLocation: https://example.org/\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
    });
    (at, seen)
}
const KEY: &str = "0123456789abcdef0123456789abcdef";
fn id(n: u8) -> String { format!("{n:032x}") }

#[test]
fn what_is_on_the_server_is_matched_and_joined_only_when_chosen() {
    let item = |n: u8, t: &str, name: &str, year: i64, more: Value| { let mut v = json!({ "Id": id(n), "Type": t, "Name": name, "ProductionYear": year }); v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); v };
    let (at, seen) = server(vec![
        ("GET /jf/System/Info/Public", "200 OK", json!({ "Id": id(255), "ServerName": "Salotto\u{1b}[2J" })),
        ("GET /jf/Items", "200 OK", json!({ "Items": [
            item(1, "Movie", "La Dolce Vita", 1960, json!({ "ProviderIds": { "Imdb": "tt0053779" } })),
            item(2, "Movie", "Solaris", 1972, json!({})), item(3, "Movie", "Solaris", 2002, json!({})),
            item(4, "MusicAlbum", "Kind of Blue", 1997, json!({ "AlbumArtist": "Miles Davis" })),
            item(5, "Series", "Emma", 2009, json!({})), item(6, "Audio", "Dune", 1965, json!({})),
            json!({ "Id": "../../evil", "Type": "Movie", "Name": "Dune" }), json!(null)] })),
    ]);
    let l = lib();
    assert_eq!(l.no("GET", "/api/jellyfin/matches", Value::Null).0, 409);
    assert_eq!(l.no("PUT", "/api/jellyfin", json!({ "indirizzo": at, "chiave": "a\r\nb" })).0, 422);
    let s = l.put("/api/jellyfin", json!({ "indirizzo": format!("{at}/jf/web/index.html#/home"), "chiave": KEY }));
    assert_eq!((s["indirizzo"].as_str(), s["nome"].as_str()), (Some(format!("{at}/jf/").as_str()), Some("Salotto[2J")));
    assert!(!s.to_string().contains(KEY) && !l.get("/api/settings").to_string().contains(KEY));
    let film = l.book(json!({ "titolo": "La dolce vita (edizione restaurata)", "tipo_media": "dvd", "identificatori": { "imdb": "tt0053779" } }));
    let sol = l.book(json!({ "titolo": "SOLARIS", "tipo_media": "dvd", "anno_pubblicazione": 2002 }));
    let blue = l.book(json!({ "titolo": "Kind of blue", "tipo_media": "disco", "anno_pubblicazione": 1959, "autori": [{ "nome": "Miles Davis" }] }));
    let emma = l.book(json!({ "titolo": "Emma", "tipo_media": "dvd" }));
    l.book(json!({ "titolo": "Dune", "tipo_media": "dvd" })); l.book(json!({ "titolo": "Emma" }));
    let m = l.get("/api/jellyfin/matches");
    let said: Vec<(i64, String, &str)> = m["items"].as_array().unwrap().iter().map(|x| (x["libro"].as_i64().unwrap(), x["la"]["id"].as_str().unwrap().into(), x["certezza"].as_str().unwrap())).collect();
    assert_eq!(said, [(emma, id(5), "dubbio"), (blue, id(4), "titolo"), (film, id(1), "numero"), (sol, id(3), "titolo")]);
    // looking has written nothing
    assert_eq!(l.get("/api/jellyfin")["collegati"], 0);
    l.post("/api/jellyfin/links", json!({ "items": [{ "libro": film, "id": id(1) }, { "libro": sol, "id": id(3) }] }));
    let b = l.get(&format!("/api/books/{film}"));
    let page = b["collegamenti"].as_array().unwrap().iter().find(|c| c["schema"] == "jellyfin").unwrap()["url"].clone();
    assert_eq!(page, format!("{at}/jf/web/#/details?id={}&serverId={}", id(1), id(255)));
    let m = l.get("/api/jellyfin/matches");
    assert_eq!((m["gia"].as_i64(), m["items"].as_array().unwrap().len()), (Some(2), 2));
    assert_eq!(l.no("POST", "/api/jellyfin/links", json!({ "items": [{ "libro": film, "id": "../x" }] })).0, 422);
    // the address of its page can be pasted by hand too
    l.put(&format!("/api/books/{emma}"), json!({ "identificatori": { "jellyfin": page } }));
    assert_eq!(l.get(&format!("/api/books/{emma}"))["identificatori"]["jellyfin"], id(1));
    // the key goes in a header, never in an address; and it leaves the computer in no file
    assert!(seen.lock().unwrap().iter().all(|r| !r.lines().next().unwrap().contains(KEY)) && seen.lock().unwrap()[1].contains(&format!("Token=\"{KEY}\"")));
    assert!(!String::from_utf8_lossy(&l.file("/api/export/json")).contains(KEY));
    l.del("/api/jellyfin");
    assert!(!l.get(&format!("/api/books/{film}"))["collegamenti"].to_string().contains("jellyfin"));
}

#[test]
fn a_wrong_key_or_another_server_is_said_and_nothing_is_kept() {
    let l = lib();
    let refuse = server(vec![("GET /System", "200 OK", json!({ "Id": id(1), "ServerName": "X" })), ("GET /Items", "401 Unauthorized", Value::Null)]).0;
    let other = server(vec![("GET /", "302 Found", Value::Null)]);
    for (at, field) in [(refuse, "chiave"), (other.0, "indirizzo")] {
        let r = l.call("PUT", "/api/jellyfin", json!({ "indirizzo": at, "chiave": KEY }));
        assert_eq!((r.0, &r.1["data"]["field"]), (422, &json!(field)));
    }
    assert_eq!(other.1.lock().unwrap().len(), 1, "a redirect is not followed");
    assert!(l.get("/api/jellyfin")["indirizzo"].is_null());
}

#[test]
fn a_book_is_told_on_mastodon_only_when_asked_and_once() {
    let (at, seen) = server(vec![("GET /api/v1/accounts/verify_credentials", "200 OK", json!({ "username": "lia<b>" })), ("GET /api/v2/instance", "200 OK", json!({ "configuration": { "statuses": { "max_characters": 20 } } })), ("POST /api/v1/statuses", "200 OK", json!({ "url": "https://ladro.example.org/1" }))]);
    let l = lib();
    assert!(l.get("/api/mastodon")["conto"].is_null());
    assert_eq!(l.no("POST", "/api/mastodon/posts", json!({ "testo": "x" })).0, 409);
    let k = l.put("/api/mastodon", json!({ "indirizzo": at, "chiave": "segreto-1" }))["conto"].clone();
    assert_eq!((&k["nome"], &k["massimo"], &k["proponi"], &k["visibilita"]), (&json!("@liab@127.0.0.1"), &json!(20), &json!(false), &json!("unlisted")));
    assert!(!k.to_string().contains("segreto") && !l.get("/api/settings").to_string().contains("segreto") && !String::from_utf8_lossy(&l.file("/api/export/json")).contains("segreto"));
    l.put("/api/mastodon/options", json!({ "proponi": true, "visibilita": "private" }));
    // beginning and finishing a book sends nothing by itself
    let b = l.book(json!({ "titolo": "Dune", "stato_lettura": "in_lettura" }));
    l.put(&format!("/api/books/{b}"), json!({ "stato_lettura": "letto" }));
    let posts = || seen.lock().unwrap().iter().filter(|r| r.starts_with("POST")).cloned().collect::<Vec<_>>();
    assert!(posts().is_empty());
    let p = |t: &str, v: &str| json!({ "testo": t, "visibilita": v, "volta": "prova-0001" });
    for (b, f) in [(p(" ", "public"), "testo"), (p("abcdefghijklmnopqrstu", "public"), "testo"), (p("Finito", "tutti"), "visibilita"), (json!({ "testo": "x", "visibilita": "public", "volta": "a\r\nb-12345" }), "volta")] {
        let r = l.call("POST", "/api/mastodon/posts", b); assert_eq!((r.0, &r.1["data"]["field"]), (422, &json!(f)));
    }
    assert!(posts().is_empty());
    // an address of somebody else is not given back to be opened
    assert!(l.post("/api/mastodon/posts", p("Finito «Dune» 📚", "private"))["url"].is_null());
    let r = posts().pop().unwrap();
    assert!(r.to_lowercase().contains("idempotency-key: prova-0001") && r.contains("Bearer segreto-1") && r.contains("\"visibility\":\"private\"") && r.contains("Finito «Dune» 📚"), "{r}");
    // each person has their own account
    let anna = l.post("/api/readers", json!({ "nome": "Anna", "livello": "guarda" }))["id"].clone();
    l.put("/api/readers/now", json!({ "id": anna }));
    assert!(l.get("/api/mastodon")["conto"].is_null());
    l.put("/api/mastodon", json!({ "indirizzo": at, "chiave": "segreto-2" }));
    assert!(!String::from_utf8_lossy(&l.file("/api/export/json")).contains("segreto"));
    l.put("/api/readers/now", json!({ "id": null }));
    l.del("/api/mastodon");
    assert!(l.get("/api/mastodon")["conto"].is_null());
}
