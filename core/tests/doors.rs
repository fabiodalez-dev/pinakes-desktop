//! The catalogue for reading programs, asked through a real connection.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use pinakes_core::{home, scrape::Recorded, App, Reply, Req};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpStream, path::PathBuf, sync::Arc};

struct House { app: Arc<App>, dir: tempfile::TempDir, port: u16 }
fn fixture(n: &str) -> PathBuf { PathBuf::from("tests/fixtures").canonicalize().unwrap().join(n) }
fn house(port: u16) -> House {
    std::env::set_var("PINAKES_DISKS", "/nessuno");
    let dir = tempfile::tempdir().unwrap();
    let app = Arc::new(App::with(dir.path(), Box::new(Recorded("tests/fixtures".into()))).unwrap());
    home::attach(&app, Box::new(|p| (p == "index.html").then(|| b"<h1>".to_vec())));
    let h = House { app, dir, port };
    h.ask("PUT", "/api/net", json!({ "porta": port, "accesa": true }));
    h
}
impl House {
    fn raw(&self, m: &str, p: &str, b: Value) -> (u16, Value) {
        match self.app.handle(Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(s, v) => (s, v), _ => panic!("a file") }
    }
    fn ask(&self, m: &str, p: &str, b: Value) -> Value { let (s, v) = self.raw(m, p, b); assert!(s < 300, "{m} {p}: {v}"); v }
    fn item(&self, file: &str, more: Value) -> i64 {
        let id = self.ask("POST", "/api/digital/new", json!({ "percorso": fixture(file) }))["id"].as_i64().unwrap();
        if !more.is_null() { self.ask("PUT", &format!("/api/books/{id}"), more); }
        id
    }
    fn wire(&self, m: &str, p: &str, head: &str) -> (u16, String, Vec<u8>) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        write!(s, "{m} {p} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{head}\r\n", self.port).unwrap();
        let mut out = vec![];
        s.read_to_end(&mut out).unwrap();
        let at = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&out[..at]).to_string();
        (head.split(' ').nth(1).unwrap().parse().unwrap(), head, out[at + 4..].to_vec())
    }
    fn page(&self, key: &str, p: &str) -> (u16, String) { let (s, _, b) = self.wire("GET", p, &basic(key)); (s, String::from_utf8_lossy(&b).into_owned()) }
    fn key(&self, name: &str) -> (String, String) {
        let v = self.ask("POST", "/api/ereaders/access", json!({ "nome": name }));
        (v["chiave"].as_str().unwrap().into(), v["accessi"].as_array().unwrap().last().unwrap()["id"].as_str().unwrap().into())
    }
}
fn basic(key: &str) -> String { format!("Authorization: Basic {}\r\n", B64.encode(format!("pinakes:{key}"))) }

#[test]
fn the_catalogue_is_shut_until_a_reader_has_a_key_and_again_when_it_is_taken_back() {
    let h = house(18641);
    assert_eq!(h.wire("GET", "/opds", "").0, 404);
    assert_eq!(h.raw("POST", "/api/ereaders/access", json!({ "nome": " " })).0, 422);
    let (key, id) = h.key("KOReader");
    let (s, head, _) = h.wire("GET", "/opds", "");
    assert!(s == 401 && head.contains("WWW-Authenticate: Basic"), "{head}");
    assert_eq!(h.page("abcd-abcd-abcd", "/opds").0, 401);
    // typed with capitals and no dashes it is the same key
    for k in [key.clone(), key.replace('-', "").to_uppercase()] { assert_eq!(h.page(&k, "/opds").0, 200); }
    assert_eq!(h.page(&key, "/opds/").0, 200);
    // another site open in a browser that knows the key gets nothing, and nothing is changed from here
    assert_eq!(h.wire("GET", "/opds", &(basic(&key) + "Origin: http://altrove.example\r\n")).0, 403);
    for m in ["POST", "PUT", "DELETE"] { assert_eq!(h.wire(m, "/opds/books", &basic(&key)).0, 404); }
    for p in ["/opds//books", "/opds/../api/settings", "/opds/%2e%2e", "/opds/file/../1", "/opds/niente", "/opds/authors/x", "/opds/file/99"] { assert_eq!(h.page(&key, p).0, 404, "{p}"); }
    // the key opens this door and no other
    assert_eq!(h.wire("GET", "/api/books", &basic(&key)).0, 401);
    // the page knows who came, and the key is written nowhere
    let v = h.ask("GET", "/api/ereaders", Value::Null);
    assert!(v["accessi"][0]["visto"].is_string() && v["accessi"][0].get("chiave").is_none() && v.get("chiave").is_none(), "{v}");
    for f in std::fs::read_dir(h.dir.path()).unwrap().flatten().filter(|f| f.path().is_file()) {
        let b = std::fs::read(f.path()).unwrap();
        for k in [key.clone(), key.replace('-', "")] { assert!(!b.windows(k.len()).any(|w| w == k.as_bytes()), "{:?}", f.path()); }
    }
    h.ask("DELETE", &format!("/api/ereaders/access/{id}"), Value::Null);
    assert_eq!(h.page(&key, "/opds").0, 404);
}

#[test]
fn whoever_tries_keys_has_to_wait() {
    let h = house(18642);
    let (key, _) = h.key("Thorium");
    for _ in 0..5 { assert_eq!(h.page("abcd-abcd-abcd", "/opds").0, 401); }
    assert_eq!(h.page(&key, "/opds").0, 429);
}

#[test]
fn the_books_are_found_from_every_side_and_taken() {
    let h = house(18643);
    let epub = h.item("pinocchio.epub", json!({ "titolo": "Pinocchio <& amici>", "collana": "Classici", "numero_serie": "2", "tag": ["da rileggere"], "private_comment": "segreto mio" }));
    h.item("dante.pdf", Value::Null);
    let paper = h.ask("POST", "/api/books", json!({ "titolo": "Solo di carta" }))["id"].clone();
    let list = h.ask("POST", "/api/collections", json!({ "nome": "Per il mare" }))["id"].clone();
    h.ask("POST", &format!("/api/collections/{list}/books"), json!({ "ids": [epub, paper] }));
    let (key, _) = h.key("Moon+");
    let get = |p: &str| { let (s, b) = h.page(&key, p); assert_eq!(s, 200, "{p}: {b}"); let mut r = quick_xml::Reader::from_str(&b); while !matches!(r.read_event().unwrap_or_else(|e| panic!("{p}: {e}")), quick_xml::events::Event::Eof) {} b };
    let links = |b: &str, kind: &str| regex::Regex::new(&format!(r#"rel="{kind}" type="[^"]*"[^>]* href="([^"]+)""#)).unwrap().captures_iter(b).map(|m| m[1].replace("&amp;", "&")).collect::<Vec<_>>();
    // from the first page every way leads to the book, following only the links
    let first = get("/opds");
    let ways = links(&first, "subsection");
    assert_eq!(ways, ["/opds/recent", "/opds/books", "/opds/authors", "/opds/series", "/opds/tags", "/opds/collections", "/opds/shelves"]);
    for w in &ways[..2] { let b = get(w); assert!(b.contains("Pinocchio &lt;&amp; amici&gt;") && !b.contains("Solo di carta") && !b.contains("segreto mio"), "{w}: {b}"); }
    for (w, name) in [(2, "Carlo Collodi"), (3, "Classici"), (4, "da rileggere"), (5, "Per il mare")] {
        let b = get(&ways[w]);
        assert!(b.contains(name), "{b}");
        let at = b.find(name).unwrap();
        let inside = get(&links(&b[at..], "subsection")[0]);
        assert_eq!((inside.matches("<entry>").count(), inside.contains("Pinocchio")), (1, true), "{name}");
    }
    let found = get("/opds/books?q=pinocchio");
    assert_eq!((found.matches("<entry>").count(), get("/opds/books?q=nessuno+mai").matches("<entry>").count()), (1, 0));
    assert!(get("/opds/search").contains("{searchTerms}"));
    // the file is the one of the library, whole or from where one stopped
    let file = &links(&found, "http://opds-spec.org/acquisition")[0];
    let (s, head, b) = h.wire("GET", file, &basic(&key));
    let whole = std::fs::read(fixture("pinocchio.epub")).unwrap();
    assert!(s == 200 && head.contains("application/epub+zip") && b == whole, "{head}");
    let (s, _, b) = h.wire("GET", file, &(basic(&key) + "Range: bytes=100-\r\n"));
    assert!(s == 206 && b == whole[100..]);
    // the cover too
    for c in links(&found, "http://opds-spec.org/image") { let (s, head, _) = h.wire("GET", &c, &basic(&key)); assert!(s == 200 && head.contains("Content-Type: image/"), "{head}"); }
    // what goes in the bin is no longer there
    h.ask("DELETE", &format!("/api/books/{epub}"), Value::Null);
    assert_eq!(h.page(&key, file).0, 404);
    assert!(!get("/opds/recent").contains("Pinocchio"));
}

#[test]
fn a_long_list_goes_on_page_after_page() {
    let h = house(18644);
    let id = h.item("pinocchio.epub", Value::Null);
    let c = rusqlite::Connection::open(h.dir.path().join("biblioteca.db")).unwrap();
    for i in 0..60 {
        let n = h.ask("POST", "/api/books", json!({ "titolo": format!("Volume {i:02}") }))["id"].as_i64().unwrap();
        c.execute("INSERT INTO digitali (libro_id, posto, nome, formato, dimensione, impronta) SELECT ?, posto, nome, formato, dimensione, impronta FROM digitali WHERE libro_id = ?", [n, id]).unwrap();
    }
    let (key, _) = h.key("KOReader");
    let (_, one) = h.page(&key, "/opds/books");
    assert!(one.matches("<entry>").count() == 50 && one.contains("rel=\"next\"") && one.contains("/opds/books?page=2"));
    let (_, two) = h.page(&key, "/opds/books?page=2");
    assert!(two.matches("<entry>").count() == 11 && !two.contains("rel=\"next\""));
}
