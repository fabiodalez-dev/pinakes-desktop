//! The catalogue for reading programs and what a Kobo asks, through a real connection.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use pinakes_core::{home, scrape::Recorded, App, Reply, Req};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpStream, path::PathBuf, sync::Arc};

fn disks() -> &'static std::path::Path {
    static D: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    D.get_or_init(|| { let d = tempfile::tempdir().unwrap(); std::fs::create_dir_all(d.path().join("KOBOeReader/.kobo/Kobo")).unwrap(); d }).path()
}
struct House { app: Arc<App>, dir: tempfile::TempDir, port: u16 }
fn fixture(n: &str) -> PathBuf { PathBuf::from("tests/fixtures").canonicalize().unwrap().join(n) }
fn house(port: u16) -> House {
    std::env::set_var("PINAKES_DISKS", disks());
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

/// A Kobo as it speaks: it keeps the token, and comes back until there is no more.
struct Kobo<'a> { h: &'a House, at: String, token: String }
impl Kobo<'_> {
    fn send(&self, m: &str, p: &str, b: Value) -> (u16, String, Value) {
        let b = if b.is_null() { String::new() } else { b.to_string() };
        let token = if self.token.is_empty() { String::new() } else { format!("x-kobo-synctoken: {}\r\n", self.token) };
        let mut s = TcpStream::connect(("127.0.0.1", self.h.port)).unwrap();
        write!(s, "{m} {}{p} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{token}Content-Length: {}\r\n\r\n{b}", self.at, self.h.port, b.len()).unwrap();
        let mut out = vec![];
        s.read_to_end(&mut out).unwrap();
        let at = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&out[..at]).to_string();
        (head.split(' ').nth(1).unwrap().parse().unwrap(), head, serde_json::from_slice(&out[at + 4..]).unwrap_or(Value::Null))
    }
    /// One answer, without saying that it arrived.
    fn once(&self) -> (Vec<Value>, String, bool) {
        let (s, head, v) = self.send("GET", "/v1/library/sync?Filter=ALL", Value::Null);
        assert_eq!(s, 200, "{v}");
        let token = head.lines().find_map(|l| l.strip_prefix("x-kobo-synctoken: ")).unwrap().to_string();
        (v.as_array().unwrap().clone(), token, head.contains("x-kobo-sync: continue"))
    }
    fn sync(&mut self) -> Vec<Value> {
        let mut all = vec![];
        loop { let (l, t, more) = self.once(); all.extend(l); self.token = t; if !more { return all; } }
    }
}
fn kinds(l: &[Value]) -> Vec<&str> { l.iter().map(|x| x.as_object().unwrap().keys().next().unwrap().as_str()).collect() }
fn kobo<'a>(h: &'a House, lists: Value) -> (Kobo<'a>, String, String) {
    let v = h.ask("POST", "/api/ereaders/access", json!({ "tipo": "kobo", "nome": "Kobo di casa", "raccolte": lists }));
    let key = v["chiave"].as_str().unwrap().to_string();
    (Kobo { h, at: format!("/kobo/{key}"), token: String::new() }, key, v["accessi"].as_array().unwrap().last().unwrap()["id"].as_str().unwrap().into())
}

#[test]
fn a_kobo_takes_books_and_lists_and_only_what_is_new() {
    let h = house(18645);
    let epub = h.item("pinocchio.epub", json!({ "titolo": "Pinocchio", "collana": "Classici", "numero_serie": "2" }));
    h.item("dante.pdf", Value::Null);
    let list = h.ask("POST", "/api/collections", json!({ "nome": "Per il mare" }))["id"].clone();
    h.ask("POST", &format!("/api/collections/{list}/books"), json!({ "ids": [epub] }));
    assert_eq!(h.wire("GET", "/kobo/0123456789abcdef0123456789abcdef/v1/library/sync", "").0, 404);
    let (mut k, key, id) = kobo(&h, json!([]));
    assert_eq!(h.wire("GET", "/kobo/0123456789abcdef0123456789abcdef/v1/library/sync", "").0, 401);
    // everything it is told leads here, and nothing to the shop
    let (_, _, v) = k.send("GET", "/v1/initialization", Value::Null);
    let base = format!("http://127.0.0.1:{}{}", h.port, k.at);
    assert_eq!(v["Resources"]["library_sync"], json!(format!("{base}/v1/library/sync")));
    assert!(!v.to_string().contains("kobo.com"));
    assert!(k.send("POST", "/v1/auth/device", json!({ "UserKey": "u" })).2["AccessToken"].is_string());
    assert_eq!(k.send("POST", "/v1/analytics/event", json!({ "Events": [] })).0, 200);
    // an answer that got lost comes again
    assert_eq!(kinds(&k.once().0), ["NewEntitlement", "NewTag"]);
    k.token = B64.encode(r#"{"pinakes":0}"#);
    let l = k.sync();
    assert_eq!(kinds(&l), ["NewEntitlement", "NewTag"]);
    let m = &l[0]["NewEntitlement"]["BookMetadata"];
    assert_eq!((&m["Title"], &m["Contributors"], &m["Series"]["Name"], &m["Series"]["Number"], &m["Language"]), (&json!("Pinocchio"), &json!(["Carlo Collodi"]), &json!("Classici"), &json!("2"), &json!("it")));
    let uuid = l[0]["NewEntitlement"]["BookEntitlement"]["Id"].as_str().unwrap().to_string();
    assert_eq!((&l[1]["NewTag"]["Tag"]["Name"], &l[1]["NewTag"]["Tag"]["Items"][0]["RevisionId"]), (&json!("Per il mare"), &json!(uuid)));
    // the file and the cover are where it was told
    let path = |u: &str| u.strip_prefix(&format!("http://127.0.0.1:{}", h.port)).unwrap().to_string();
    let (s, _, b) = h.wire("GET", &path(m["DownloadUrls"][0]["Url"].as_str().unwrap()), "");
    assert!(s == 200 && b == std::fs::read(fixture("pinocchio.epub")).unwrap());
    let image = path(v["Resources"]["image_url_template"].as_str().unwrap()).replace("{ImageId}", m["CoverImageId"].as_str().unwrap()).replace("{Width}", "300").replace("{Height}", "400");
    let (s, _, b) = h.wire("GET", &image, "");
    assert!(s == 200 && b.starts_with(&[0xff, 0xd8]));
    assert_eq!(k.send("GET", "/download/00000001-0000-4000-a000-000000000000/epub", Value::Null).0, 404);
    // nothing new, nothing sent; what changes goes, what goes in the bin is taken off, what comes back returns
    assert!(k.sync().is_empty());
    h.ask("PUT", &format!("/api/books/{epub}"), json!({ "private_comment": "solo mio" }));
    assert!(k.sync().is_empty());
    h.ask("PUT", &format!("/api/books/{epub}"), json!({ "titolo": "Le avventure" }));
    assert_eq!(kinds(&k.sync()), ["ChangedEntitlement"]);
    h.ask("DELETE", &format!("/api/books/{epub}"), Value::Null);
    let l = k.sync();
    assert_eq!((kinds(&l), &l[0]["ChangedEntitlement"]["BookEntitlement"]["IsRemoved"]), (vec!["ChangedEntitlement", "DeletedTag"], &json!(true)));
    assert!(k.sync().is_empty());
    h.ask("POST", &format!("/api/books/{epub}/restore"), Value::Null);
    assert_eq!(kinds(&k.sync()), ["NewEntitlement", "NewTag"]);
    // deleted on the reader it does not come back by itself, but when it is asked for
    assert_eq!(k.send("DELETE", &format!("/v1/library/{uuid}"), Value::Null).0, 200);
    k.sync();
    assert!(!kinds(&k.sync()).contains(&"NewEntitlement"));
    assert!(h.ask("GET", &format!("/api/books/{epub}"), Value::Null)["digitali"][0].is_object(), "the library keeps it");
    h.ask("PUT", &format!("/api/ereaders/access/{id}"), json!({ "di_nuovo": true }));
    assert!(kinds(&k.sync()).contains(&"NewEntitlement"));
    // its key opens nothing else, and once taken back opens nothing
    assert_eq!((h.page(&key, "/opds").0, h.wire("GET", "/api/books", "").0), (404, 401));
    h.ask("DELETE", &format!("/api/ereaders/access/{id}"), Value::Null);
    assert_eq!(k.send("GET", "/v1/library/sync", Value::Null).0, 404);
}

#[test]
fn a_kobo_takes_only_the_lists_chosen_and_many_books_in_more_answers() {
    let h = house(18646);
    let one = h.item("pinocchio.epub", Value::Null);
    let c = rusqlite::Connection::open(h.dir.path().join("biblioteca.db")).unwrap();
    for i in 0..120 {
        let n = h.ask("POST", "/api/books", json!({ "titolo": format!("Volume {i:03}") }))["id"].as_i64().unwrap();
        c.execute("INSERT INTO digitali (libro_id, posto, nome, formato, dimensione, impronta) SELECT ?, posto, nome, formato, dimensione, impronta FROM digitali WHERE libro_id = ?", [n, one]).unwrap();
    }
    let list = |name: &str, ids: Value| { let l = h.ask("POST", "/api/collections", json!({ "nome": name }))["id"].clone(); h.ask("POST", &format!("/api/collections/{l}/books"), json!({ "ids": ids })); l };
    let (sea, hills) = (list("Mare", json!([one, one + 1])), list("Monti", json!([one + 2])));
    let (mut all, _, _) = kobo(&h, json!([]));
    let (first, _, more) = all.once();
    assert!(first.len() == 100 && more);
    all.token.clear();
    assert_eq!(kinds(&all.sync()).iter().filter(|k| **k == "NewEntitlement").count(), 121);
    assert_eq!(h.raw("POST", "/api/ereaders/access", json!({ "tipo": "kobo", "nome": "x", "raccolte": [999] })).0, 422);
    let (mut some, _, id) = kobo(&h, json!([sea]));
    assert_eq!(kinds(&some.sync()), ["NewEntitlement", "NewEntitlement", "NewTag"]);
    // another choice: the books of the first are taken off, those of the second come
    h.ask("PUT", &format!("/api/ereaders/access/{id}"), json!({ "raccolte": [hills] }));
    let l = some.sync();
    let mut k = kinds(&l);
    k.sort();
    assert_eq!(k, ["ChangedEntitlement", "ChangedEntitlement", "DeletedTag", "NewEntitlement", "NewTag"]);
    // a dynamic list has no rows of its own: it gives who answers its rule now
    let ruled = h.ask("POST", "/api/collections", json!({ "nome": "Il settimo", "regole": "q=Volume+007" }))["id"].clone();
    let (mut seventh, _, _) = kobo(&h, json!([ruled]));
    assert_eq!(kinds(&seventh.sync()), ["NewEntitlement", "NewTag"]);
}

#[test]
fn how_far_one_has_read_goes_and_comes() {
    let h = house(18647);
    let b = h.item("pinocchio.epub", json!({ "numero_pagine": 200 }));
    let (mut k, _, _) = kobo(&h, json!([]));
    let l = k.sync();
    let e = &l[0]["NewEntitlement"];
    assert_eq!(e["ReadingState"]["StatusInfo"]["Status"], "ReadyToRead");
    let uuid = e["BookEntitlement"]["Id"].as_str().unwrap().to_string();
    let say = |k: &Kobo, status: &str, part: f64, at: &str| { let (s, _, v) = k.send("PUT", &format!("/v1/library/{uuid}/state"), json!({ "ReadingStates": [{ "EntitlementId": uuid, "LastModified": at, "CurrentBookmark": { "LastModified": at, "ProgressPercent": part, "ContentSourceProgressPercent": 50, "Location": { "Source": "OEBPS/niente.xhtml", "Type": "KoboSpan", "Value": "kobo.1.1" } }, "Statistics": { "SpentReadingMinutes": 3 }, "StatusInfo": { "LastModified": at, "Status": status } }] })); assert!(s == 200 && v["RequestResult"] == "Success", "{v}"); };
    let item = || h.ask("GET", &format!("/api/books/{b}"), Value::Null);
    let now = chrono::Utc::now();
    let t = |s: i64| (now + chrono::Duration::seconds(s)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    // opened and left there it is not being read
    say(&k, "ReadyToRead", 0.0, &t(-3000));
    assert_eq!(item()["stato_lettura"], "da_leggere");
    say(&k, "Reading", 25.0, &t(-2000));
    let i = item();
    assert_eq!((&i["stato_lettura"], &i["pagina_corrente"], &i["digitali"][0]["fatto"]), (&json!("in_lettura"), &json!(50), &json!(0.25)));
    // what it said is not told back to it
    assert!(k.sync().is_empty());
    // read on here: the reader is told, and an older word of the reader does not take it back
    let f = i["digitali"][0]["id"].clone();
    h.ask("PUT", &format!("/api/digital/{f}/place"), json!({ "punto": { "parte": 1, "da": 5 }, "fatto": 0.6, "secondi": 60 }));
    let l = k.sync();
    assert_eq!((kinds(&l), &l[0]["ChangedReadingState"]["ReadingState"]["CurrentBookmark"]["ProgressPercent"]), (vec!["ChangedReadingState"], &json!(60)));
    say(&k, "Reading", 30.0, &t(-1000));
    assert_eq!(item()["digitali"][0]["fatto"], 0.6);
    assert_eq!(kinds(&k.sync()), ["ChangedReadingState"]);
    // the last page is not the end until it says so
    say(&k, "Reading", 100.0, &t(3600));
    assert_eq!(item()["stato_lettura"], "in_lettura");
    say(&k, "Finished", 100.0, &t(3600));
    let i = item();
    assert_eq!((&i["stato_lettura"], &i["pagina_corrente"], i["date_read"].is_string()), (&json!("letto"), &json!(200), true));
    // the chapter it names is found in the book, and half of it is half of its letters
    let (s, _, _) = k.send("PUT", &format!("/v1/library/{uuid}/state"), json!({ "ReadingStates": [{ "LastModified": t(7200), "CurrentBookmark": { "ProgressPercent": 80, "ContentSourceProgressPercent": 50, "Location": { "Source": "OEBPS/testo/due.xhtml#x" } }, "StatusInfo": { "Status": "Reading" } }] }));
    let at = h.ask("GET", &format!("/api/digital/{f}/marks"), Value::Null)["punto"].clone();
    assert!(s == 200 && at["parte"] == 1 && at["da"].as_i64().is_some_and(|n| n > 100), "{at}");
    // rubbish is refused and changes nothing
    assert_eq!(k.send("PUT", "/v1/library/niente/state", json!({})).0, 404);
}

#[test]
fn a_kobo_on_the_cable_is_set_and_put_back() {
    let h = house(18648);
    let root = disks().join("KOBOeReader");
    let conf = root.join(".kobo/Kobo/Kobo eReader.conf");
    let id = h.ask("GET", "/api/ereaders", Value::Null)["cavo"].as_array().unwrap().iter().find(|r| r["nome"] == "Kobo").unwrap()["id"].clone();
    assert_eq!(h.raw("POST", "/api/ereaders/kobo", json!({ "lettore": id, "indirizzo": "" })).0, 409);
    let was = "[ApplicationPreferences]\r\nLanguage=it\r\n\r\n[OneStoreServices]\r\napi_endpoint=https://storeapi.kobo.com\r\nother=1\r\n";
    std::fs::write(&conf, was).unwrap();
    let v = h.ask("POST", "/api/ereaders/access", json!({ "tipo": "kobo", "nome": "Kobo" }));
    // an address that is not of here is not written
    for a in ["http://altrove.example/kobo/0123", "http://127.0.0.1:1/kobo/x"] { assert_eq!(h.raw("POST", "/api/ereaders/kobo", json!({ "lettore": id, "indirizzo": a })).0, 422); }
    // a machine in no network has none
    if let Some(a) = v["da_scrivere"].as_array().unwrap().first() {
        h.ask("POST", "/api/ereaders/kobo", json!({ "lettore": id, "indirizzo": a }));
        let now = std::fs::read_to_string(&conf).unwrap();
        assert_eq!(now, was.replace("https://storeapi.kobo.com", a.as_str().unwrap()));
        assert_eq!(std::fs::read_to_string(conf.with_file_name("Kobo eReader.conf.pinakes")).unwrap(), was);
        assert!(h.ask("GET", "/api/ereaders", Value::Null)["cavo"].as_array().unwrap().iter().any(|r| r["su_pinakes"] == true));
    }
    h.ask("POST", "/api/ereaders/kobo", json!({ "lettore": id, "indirizzo": "" }));
    assert_eq!(std::fs::read_to_string(&conf).unwrap(), was);
}

/// A disk of somebody else may hold links to the files of this computer.
#[cfg(unix)]
#[test]
fn nothing_is_written_through_a_link_on_the_reader() {
    use std::os::unix::fs::symlink;
    let h = house(18649);
    let (out, d) = (tempfile::tempdir().unwrap(), disks().join("Altro Kobo/.kobo/Kobo"));
    std::fs::create_dir_all(&d).unwrap();
    let own = |n: &str| { let p = out.path().join(n); std::fs::write(&p, "[OneStoreServices]\napi_endpoint=https://rubato.example\n").unwrap(); p };
    let (a, b, conf) = (own("a"), own("b"), d.join("Kobo eReader.conf"));
    symlink(&a, d.join(".pinakes.parte")).unwrap();
    symlink(&b, d.join("Kobo eReader.conf.pinakes")).unwrap();
    let was = "[OneStoreServices]\napi_endpoint=https://storeapi.kobo.com\n";
    std::fs::write(&conf, was).unwrap();
    let id = || h.ask("GET", "/api/ereaders", Value::Null)["cavo"].as_array().unwrap().iter().find(|r| r["id"].as_str().unwrap().contains("Altro Kobo")).map(|r| r["id"].clone());
    h.ask("POST", "/api/ereaders/kobo", json!({ "lettore": id(), "indirizzo": "" }));
    for f in [&a, &b] { assert!(std::fs::read_to_string(f).unwrap().contains("rubato"), "a file outside the reader was written"); }
    let kept = d.join("Kobo eReader.conf.pinakes");
    assert!(std::fs::symlink_metadata(&kept).unwrap().is_file() && std::fs::read_to_string(&kept).unwrap() == was);
    assert_eq!(std::fs::read_to_string(&conf).unwrap(), was, "the address of a link is not put back");
    // the file itself, or a folder on the way, that leads out of the reader
    std::fs::remove_file(&conf).unwrap();
    symlink(&a, &conf).unwrap();
    assert_eq!(h.raw("POST", "/api/ereaders/kobo", json!({ "lettore": id(), "indirizzo": "" })).0, 409);
    std::fs::remove_dir_all(&d).unwrap();
    std::fs::write(out.path().join("Kobo eReader.conf"), was).unwrap();
    symlink(out.path(), &d).unwrap();
    assert_eq!(h.raw("POST", "/api/ereaders/kobo", json!({ "lettore": id(), "indirizzo": "" })).0, 409);
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 3);
    std::fs::remove_dir_all(disks().join("Altro Kobo")).unwrap();
}

#[test]
fn what_is_not_for_a_reader_is_not_there() {
    let h = house(18650);
    let (a, b) = (h.item("pinocchio.epub", Value::Null), h.item("dante.pdf", Value::Null));
    let bare = h.ask("POST", "/api/books", json!({ "titolo": "Senza file" }))["id"].clone();
    let list = |n: &str, ids: Value| { let l = h.ask("POST", "/api/collections", json!({ "nome": n }))["id"].clone(); h.ask("POST", &format!("/api/collections/{l}/books"), json!({ "ids": ids })); l };
    let (one, two) = (list("Una", json!([a])), list("Due", json!([b])));
    let (mut k, _, id) = kobo(&h, json!([one]));
    let l = k.sync();
    let m = &l[0]["NewEntitlement"]["BookMetadata"];
    let (book, image) = (m["EntitlementId"].as_str().unwrap().to_string(), m["CoverImageId"].as_str().unwrap().to_string());
    let asks = [("GET", format!("/v1/library/{book}/metadata")), ("GET", format!("/v1/library/{book}/state")), ("PUT", format!("/v1/library/{book}/state")), ("GET", format!("/download/{book}/epub")), ("GET", format!("/image/{image}/300/400/false/image.jpg"))];
    let said = json!({ "ReadingStates": [{ "CurrentBookmark": { "ProgressPercent": 70 }, "StatusInfo": { "Status": "Reading" }, "LastModified": "2026-01-01T10:00:00Z" }] });
    let all = || asks.iter().map(|(m, p)| k.send(m, p, if *m == "PUT" { said.clone() } else { Value::Null }).0).collect::<Vec<_>>();
    assert_eq!(all(), [200; 5]);
    let before = h.ask("GET", &format!("/api/books/{a}"), Value::Null)["digitali"].clone();
    // the same names, once the book is no longer among those chosen
    h.ask("PUT", &format!("/api/ereaders/access/{id}"), json!({ "raccolte": [two] }));
    assert_eq!(all(), [404; 5]);
    h.ask("PUT", &format!("/api/ereaders/access/{id}"), json!({ "raccolte": [one] }));
    h.ask("DELETE", &format!("/api/books/{a}"), Value::Null);
    assert_eq!(all(), [404; 5]);
    h.ask("POST", &format!("/api/books/{a}/restore"), Value::Null);
    assert_eq!(h.ask("GET", &format!("/api/books/{a}"), Value::Null)["digitali"], before);
    // the catalogue gives the cover and the file of what it shows, and of nothing else
    let (key, _) = h.key("Tablet");
    let c = rusqlite::Connection::open(h.dir.path().join("biblioteca.db")).unwrap();
    let cover: String = c.query_row("SELECT copertina FROM libri WHERE id = ?", [a], |r| r.get(0)).unwrap();
    std::fs::copy(h.dir.path().join("copertine").join(&cover), h.dir.path().join("copertine/senza.png")).unwrap();
    c.execute("UPDATE libri SET copertina = 'senza.png' WHERE id = ?", [bare.as_i64()]).unwrap();
    let file: i64 = c.query_row("SELECT id FROM digitali WHERE libro_id = ?", [a], |r| r.get(0)).unwrap();
    assert_eq!((h.page(&key, &format!("/opds/cover/{a}")).0, h.page(&key, &format!("/opds/cover/{bare}")).0), (200, 404));
    assert_eq!(h.page(&key, &format!("/opds/file/{file}")).0, 200);
    c.execute("UPDATE digitali SET protetto = 1 WHERE id = ?", [file]).unwrap();
    assert_eq!((h.page(&key, &format!("/opds/file/{file}")).0, h.page(&key, &format!("/opds/cover/{a}")).0), (404, 404));
}

#[test]
fn a_reader_of_a_person_finds_what_they_may_see_and_keeps_their_place() {
    let h = house(18652);
    let (b, hidden) = (h.item("pinocchio.epub", Value::Null), h.item("dante.pdf", json!({ "titolo": "Da non dire", "autori": [{ "nome": "Autrice Nascosta" }], "collana": "Riservata" })));
    h.item("fumetto.cbz", json!({ "titolo": "Per grandi", "classificazione_eta": "18+" }));
    let leo = h.ask("POST", "/api/readers", json!({ "nome": "Leo", "eta": 10 }))["id"].clone();
    h.ask("PUT", &format!("/api/books/{hidden}/hidden"), json!({ "lettori": [leo] }));
    assert_eq!(h.raw("POST", "/api/ereaders/access", json!({ "nome": "x", "lettore": 999 })).0, 404);
    let v = h.ask("POST", "/api/ereaders/access", json!({ "nome": "Tablet", "lettore": leo }));
    let (his, a) = (v["chiave"].as_str().unwrap().to_string(), v["accessi"][0].clone());
    // the page says whose it is, and not the code they are known by
    assert!(a["persona"] == "Leo" && a.get("lettore").is_none() && a.get("chiave").is_none(), "{a}");
    let (all, _) = h.key("Di tutti");
    let mut seen = vec![];
    for w in ["books", "recent", "authors", "series", "tags", "collections", "shelves", "books?q=dire", "books?q=grandi"] {
        let (s, x) = h.page(&his, &format!("/opds/{w}"));
        // the tags are not for who only looks
        assert!(s == if w == "tags" { 404 } else { 200 } && ["Da non dire", "Nascosta", "Riservata", "Per grandi"].iter().all(|n| !x.contains(n)), "{w}: {x}");
        seen.push(h.page(&all, &format!("/opds/{w}")).1);
    }
    assert!(h.page(&his, "/opds/books").1.contains("Pinocchio"));
    for n in ["Da non dire", "Nascosta", "Riservata", "Per grandi"] { assert!(seen.iter().any(|x| x.contains(n)), "{n}"); }
    // nor by asking for it: the file and the cover are as those that do not exist
    let x = h.page(&all, "/opds/books").1;
    let links: Vec<String> = regex::Regex::new(r#"href="(/opds/(?:file|cover)[^"]+)""#).unwrap().captures_iter(&x).map(|m| m[1].replace("&amp;", "&")).collect();
    assert!(links.len() >= 3, "{x}");
    for u in &links {
        let open = h.page(&his, "/opds/books").1.contains(&u.replace('&', "&amp;"));
        assert_eq!((h.wire("GET", u, &basic(&all)).0, h.wire("GET", u, &basic(&his)).0), (200, if open { 200 } else { 404 }), "{u}");
    }
    // who sits at the computer does not change what a reader sees
    h.ask("PUT", "/api/readers/now", json!({ "id": leo }));
    assert!(h.page(&all, "/opds/books").1.contains("Da non dire"));
    h.ask("PUT", "/api/readers/now", json!({ "id": null }));

    // a Kobo of theirs: their books, their place
    let second = h.ask("POST", "/api/books", json!({ "titolo": "Poi nascosto" }))["id"].clone();
    h.ask("POST", "/api/digital", json!({ "libro_id": second, "percorso": fixture("pinocchio.epub") }));
    let v = h.ask("POST", "/api/ereaders/access", json!({ "tipo": "kobo", "nome": "Kobo di Leo", "lettore": leo }));
    let mut k = Kobo { h: &h, at: format!("/kobo/{}", v["chiave"].as_str().unwrap()), token: String::new() };
    let l = k.sync();
    let id = |t: &str| l.iter().map(|x| &x["NewEntitlement"]).find(|e| e["BookMetadata"]["Title"] == t).map(|e| e["BookEntitlement"]["Id"].as_str().unwrap().to_string());
    assert_eq!(kinds(&l), ["NewEntitlement"; 2]);
    let title = h.ask("GET", &format!("/api/books/{b}"), Value::Null)["titolo"].as_str().unwrap().to_string();
    let (one, two) = (id(&title).unwrap(), id("Poi nascosto").unwrap());
    let at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let (s, _, v) = k.send("PUT", &format!("/v1/library/{one}/state"), json!({ "ReadingStates": [{ "LastModified": at, "CurrentBookmark": { "ProgressPercent": 40 }, "StatusInfo": { "Status": "Reading" } }] }));
    assert_eq!(s, 200, "{v}");
    let i = h.ask("GET", &format!("/api/books/{b}"), Value::Null);
    assert!(i["stato_lettura"] == "da_leggere" && i["digitali"][0]["fatto"].is_null(), "{i}");
    h.ask("PUT", "/api/readers/now", json!({ "id": leo }));
    let i = h.ask("GET", &format!("/api/books/{b}"), Value::Null);
    assert!(i["stato_lettura"] == "in_lettura" && i["digitali"][0]["fatto"] == 0.4, "{i}");
    h.ask("PUT", "/api/readers/now", json!({ "id": null }));
    // hidden later, it goes from the reader and cannot be asked for
    h.ask("PUT", &format!("/api/books/{second}/hidden"), json!({ "lettori": [leo] }));
    for p in [format!("/v1/library/{two}/metadata"), format!("/v1/library/{two}/state"), format!("/download/{two}/epub")] { assert_eq!(k.send("GET", &p, Value::Null).0, 404, "{p}"); }
    let l = k.sync();
    assert!(l.len() == 1 && l[0]["ChangedEntitlement"]["BookEntitlement"]["IsRemoved"] == true, "{l:?}");
    // who no longer lives here has no reader here
    h.ask("DELETE", &format!("/api/readers/{leo}"), Value::Null);
    assert_eq!(h.ask("GET", "/api/ereaders", Value::Null)["accessi"].as_array().unwrap().len(), 1);
    assert_eq!((h.page(&his, "/opds/books").0, h.page(&all, "/opds/books").0, k.send("GET", "/v1/library/sync", Value::Null).0), (401, 200, 404));
}

/// What somebody wrote for themselves, the tags and the fields of their own, is not for the e-reader of who only looks, as it is not for their phone.
#[test]
fn the_reader_of_who_only_looks_is_told_what_their_phone_is_told() {
    let h = house(18653);
    let field = h.ask("POST", "/api/fields", json!({ "nome": "Bancarella", "tipo": "testo" }))["id"].to_string();
    h.item("pinocchio.epub", json!({ "tag": ["Regalosegreto"], "campi": { &field: "Mercatino di Trieste" } }));
    let key_of = |name: &str, level: &str| {
        let who = h.ask("POST", "/api/readers", json!({ "nome": name, "livello": level }))["id"].clone();
        h.ask("POST", "/api/ereaders/access", json!({ "nome": format!("Tablet di {name}"), "lettore": who }))["chiave"].as_str().unwrap().to_string()
    };
    let (looks, lends, manages, all) = (key_of("Lia", "guarda"), key_of("Ugo", "presta"), key_of("Ada", "gestisce"), h.key("Di tutti").0);
    let found = |k: &str, q: &str| { let (s, x) = h.page(k, &format!("/opds/books?q={q}")); assert_eq!(s, 200, "{q}"); x.contains("<entry>") };
    // who manages, and the reader that is of nobody: as it was
    for k in [&manages, &all] {
        assert!(h.page(k, "/opds").1.contains("/opds/tags") && h.page(k, "/opds/tags").1.contains("Regalosegreto"));
        assert!(found(k, "regalosegreto") && found(k, "mercatino") && found(k, "pinocchio"));
    }
    let tag = regex::Regex::new(r#"href="(/opds/tags/\d+)""#).unwrap().captures(&h.page(&all, "/opds/tags").1).unwrap()[1].to_string();
    assert!(h.page(&all, &tag).1.contains("<entry>"));
    // who looks or lends: the book is theirs to read and to find by what it is, not by what was written beside it
    for k in [&looks, &lends] {
        let (s, x) = h.page(k, "/opds");
        assert!(s == 200 && !x.contains("/opds/tags") && x.contains("/opds/authors") && x.contains("/opds/shelves"), "{x}");
        assert_eq!((h.page(k, "/opds/tags").0, h.page(k, &tag).0), (404, 404));
        assert!(!found(k, "regalosegreto") && !found(k, "mercatino") && found(k, "pinocchio"));
        assert!(h.page(k, "/opds/books").1.contains("<entry>") && h.page(k, "/opds/recent").1.contains("/opds/file/"));
    }
}

/// When something breaks inside, a reader is told that it did and no more: what broke names tables, columns and folders.
#[test]
fn a_fault_is_not_explained_to_who_is_not_at_the_computer() {
    let h = house(18654);
    let b = h.item("pinocchio.epub", Value::Null);
    let (key, _) = h.key("KOReader");
    // the name of a picture that is no text: the library cannot read it
    h.app.db().execute("UPDATE libri SET copertina = x'00ff' WHERE id = ?", [b]).unwrap();
    let (s, v) = h.raw("GET", &format!("/api/covers/{b}"), Value::Null);
    assert!(s == 500 && v["data"]["detail"].as_str().unwrap().contains("copertina"), "who sits here is told: {v}");
    let (s, _, body) = h.wire("GET", &format!("/opds/cover/{b}"), &basic(&key));
    let body = String::from_utf8_lossy(&body);
    assert!(s == 500 && !body.contains("detail") && !body.contains("copertina"), "{body}");
    assert!(std::fs::read_to_string(h.dir.path().join("pinakes.log")).unwrap().contains("copertina"), "and the log of this computer keeps it");
}
