//! News gathered in an issue: what comes from a feed, what is left out, and when an issue goes.
mod common;
use common::*;
use pinakes_core::{scrape::{recorded_name, Recorded}, App, Reply, Req};
use serde_json::{json, Value};
use std::{io::Read, path::{Path, PathBuf}};

const RSS: &str = "https://giornale.example/feed.xml";
/// A library whose network is a folder: what is written in it is what the sites answer.
struct News { l: Lib, web: tempfile::TempDir }
fn news() -> News {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let web = tempfile::tempdir().unwrap();
    let d = std::env::temp_dir().join(format!("pinakes-news-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    let l = Lib(App::with(&d, Box::new(Recorded(web.path().into()))).unwrap(), d);
    l.put("/api/settings", json!({ "lingua": "it" }));
    News { l, web }
}
impl News {
    fn site(&self, url: &str, b: impl AsRef<[u8]>) { std::fs::write(self.web.path().join(recorded_name(url)), b).unwrap(); }
    fn follow(&self, url: &str) -> Value { self.l.post("/api/news/sources", json!({ "indirizzo": url })) }
    fn make(&self) -> Value { self.l.post("/api/news/issues", Value::Null) }
    fn db(&self) -> rusqlite::Connection { rusqlite::Connection::open(self.l.1.join("biblioteca.db")).unwrap() }
    fn files(&self) -> Vec<PathBuf> { std::fs::read_dir(self.l.1.join("notizie")).into_iter().flatten().map(|f| f.unwrap().path()).collect() }
}
fn item(n: usize, body: &str) -> String { format!("<item><title>Articolo {n}</title><link>https://giornale.example/{n}</link><guid>g{n}</guid><pubDate>Fri, 25 Dec 2026 {:02}:{:02}:00 +0100</pubDate><description><![CDATA[{body}]]></description></item>", n / 60, n % 60) }
fn rss(items: &str) -> String { format!("<?xml version=\"1.0\"?><rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\" xmlns:media=\"http://search.yahoo.com/mrss/\"><channel><title>Il Giornale &amp; altri</title><language>it</language>{items}</channel></rss>") }
fn inside(p: &Path) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(p).unwrap()).unwrap();
    (0..z.len()).map(|i| { let mut f = z.by_index(i).unwrap(); let mut b = vec![]; f.read_to_end(&mut b).unwrap(); (f.name().unwrap().to_string(), b) }).collect()
}
fn words(p: &Path) -> String { inside(p).into_iter().filter(|f| f.0.ends_with(".xhtml")).map(|f| String::from_utf8(f.1).unwrap()).collect() }
fn png(w: u32, h: u32) -> Vec<u8> { let mut o = std::io::Cursor::new(vec![]); image::RgbImage::from_pixel(w, h, image::Rgb([200, 30, 90])).write_to(&mut o, image::ImageFormat::Png).unwrap(); o.into_inner() }

#[test]
fn an_issue_has_what_is_new_and_only_once() {
    let n = news();
    assert_eq!(n.l.no("POST", "/api/news/issues", Value::Null).0, 422);
    n.site(RSS, rss(&(item(1, "<p>Primo</p>") + &item(2, "<p>Secondo</p>"))));
    let v = n.follow(RSS);
    assert_eq!((&v["fonti"][0]["nome"], &v["fonti"][0]["indirizzo"]), (&json!("Il Giornale & altri"), &json!(RSS)));
    assert_eq!(n.l.no("POST", "/api/news/sources", json!({ "indirizzo": RSS })).0, 409);
    // a page that says where its feed is; an Atom one, with its articles in XHTML
    n.site("https://blog.example/", "<html><head><link rel=\"alternate\" type=\"application/atom+xml\" href=\"/atom\"></head><body>ciao</body></html>");
    n.site("https://blog.example/atom", "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:lang=\"en\"><title>Un blog</title><entry><title type=\"html\">Uno &lt;b&gt;due&lt;/b&gt;</title><id>tag:1</id><link rel=\"edit\" href=\"/no\"/><link href=\"/uno\"/><updated>2026-12-24T10:00:00Z</updated><author><name>Ada</name></author><content type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\"><p>In <em>inglese</em></p></div></content></entry></feed>");
    assert_eq!(n.follow("blog.example")["fonti"][1]["indirizzo"], "https://blog.example/atom");
    let v = n.make();
    assert_eq!((&v["articoli"], &v["errori"]), (&json!(3), &json!(0)));
    let id = v["numero"].as_i64().unwrap();
    // it is read as a book is, by the same reader, and it is not one
    let b = n.l.get(&format!("/api/digital/-{id}/book"));
    assert!(b["titolo"].as_str().unwrap().starts_with("Notizie del ") && b["indice"].as_array().unwrap().iter().any(|x| x["titolo"] == "Un blog" || x["nome"] == "Un blog"), "{b}");
    assert_eq!(b["parti"].as_array().unwrap().len(), 4);
    let read: String = (0..4).map(|i| n.l.get(&format!("/api/digital/-{id}/part/{i}"))["html"].as_str().unwrap().to_string()).collect();
    for w in ["Articolo 1", "Secondo", "Uno due", "Ada", "<em>inglese</em>"] { assert!(read.contains(w), "{w}: {read}"); }
    // the last one comes first
    assert!(read.find("<h1>Articolo 2").unwrap() < read.find("<h1>Articolo 1").unwrap());
    assert_eq!((n.l.get("/api/books")["total"].as_i64(), n.l.get("/api/digital")["file"].as_i64()), (Some(0), Some(0)));
    // where one is stays; the diary knows nothing, and nothing is marked in it
    n.l.put(&format!("/api/digital/-{id}/place"), json!({ "punto": { "parte": 1, "da": 3 }, "fatto": 0.4, "secondi": 90 }));
    assert_eq!(n.l.get(&format!("/api/digital/-{id}/marks"))["punto"]["parte"], 1);
    assert_eq!(n.l.get("/api/news")["numeri"][0]["fatto"], 0.4);
    assert_eq!(n.l.no("POST", &format!("/api/digital/-{id}/marks"), json!({ "tipo": "segnalibro", "punto": { "parte": 1 } })).0, 404);
    // nothing new, no issue; then only what is new; an empty feed does not make all begin again
    assert_eq!(n.make()["numero"], Value::Null);
    n.site(RSS, rss(""));
    n.make();
    n.site(RSS, rss(&(item(2, "Secondo") + &item(3, "Terzo"))));
    assert_eq!(n.make()["articoli"], 1);
    // a source that is silent is said, and the others are taken; one that is off is not asked
    std::fs::remove_file(n.web.path().join(recorded_name("https://blog.example/atom"))).unwrap();
    n.site(RSS, rss(&item(4, "Quarto")));
    let v = n.make();
    assert_eq!((&v["articoli"], &v["errori"]), (&json!(1), &json!(1)));
    let s = n.l.get("/api/news");
    assert_eq!((&s["fonti"][0]["esito"], &s["fonti"][1]["esito"]), (&Value::Null, &json!("La fonte non risponde.")));
    n.l.put(&format!("/api/news/sources/{}", s["fonti"][1]["id"]), json!({ "attiva": false }));
    assert_eq!(n.make()["errori"], 0);
    for (m, p) in [("GET", "/api/digital/-99/book"), ("DELETE", "/api/digital/-1"), ("DELETE", "/api/news/issues/99"), ("DELETE", "/api/news/sources/99")] { assert_eq!(n.l.no(m, p, Value::Null).0, 404, "{m} {p}"); }
}

#[test]
fn an_article_is_made_harmless_and_well_formed() {
    let n = news();
    let bad = "<h1>Grande</h1><script>alert(1)</script><p onclick=\"x()\" style=\"background:url(https://spia.example)\">Testo\u{b} &nbsp; <a href=\"javascript:x()\">male</a> <a href=\"/bene?a=1&b=2\">bene</a><br>poi<iframe src=\"https://spia.example\"></iframe><form action=\"https://spia.example\"><input name=a>dentro</form>\
        <img src=\"/foto.png\" alt=\"Una &quot;foto&quot;\" onerror=\"x()\"><img src=\"https://spia.example/punto.png\"><img src=\"http://192.168.1.1/casa.png\"><img src=\"/finta.png\"><svg onload=\"x()\"><text>s</text></svg><table><tr><td colspan=\"2\">cella<td>due</table><p>non chiuso <b>mai";
    n.site(RSS, rss(&item(1, bad)));
    n.site("https://giornale.example/foto.png", png(3000, 1500));
    n.site("https://spia.example/punto.png", png(1, 1));
    n.site("http://192.168.1.1/casa.png", png(300, 300));
    n.site("https://giornale.example/finta.png", "<svg onload='x()'/>");
    n.follow(RSS);
    n.make();
    let f = n.files();
    assert_eq!(f.len(), 1);
    let all = inside(&f[0]);
    assert_eq!((all[0].0.as_str(), all[0].1.as_slice()), ("mimetype", &b"application/epub+zip"[..]));
    // every page is one that a strict reader opens
    for (name, b) in all.iter().filter(|x| [".xhtml", ".opf", ".ncx", ".xml"].iter().any(|e| x.0.ends_with(e))) {
        let mut r = quick_xml::Reader::from_reader(&b[..]);
        let mut buf = vec![];
        loop { match r.read_event_into(&mut buf) { Ok(quick_xml::events::Event::Eof) => break, Ok(_) => buf.clear(), Err(e) => panic!("{name}: {e}") } }
    }
    let s = words(&f[0]);
    for w in ["script", "alert", "onclick", "onerror", "onload", "style=\"", "spia.example", "javascript", "iframe", "<form", "<input", "192.168", "\u{b}"] { assert!(!s.contains(w), "{w}"); }
    for w in ["<h2>Grande</h2>", "male", "dentro", "href=\"https://giornale.example/bene?a=1&amp;b=2\"", "colspan=\"2\"", "alt=\"Una &quot;foto&quot;\""] { assert!(s.contains(w), "{w}: {s}"); }
    // one picture remains: the dot that counts who reads, the one of the house and the false one are not there
    let pictures: Vec<_> = all.iter().filter(|x| x.0.contains("figure/")).collect();
    assert_eq!((pictures.len(), s.matches("<img").count()), (1, 1));
    let i = image::load_from_memory(&pictures[0].1).unwrap();
    assert_eq!((i.width(), i.height()), (1200, 600));
    // without pictures when one does not want them
    n.l.put("/api/news/settings", json!({ "immagini": false }));
    n.site(RSS, rss(&item(2, bad)));
    n.make();
    assert_eq!(n.files().iter().filter(|p| words(p).contains("<img")).count(), 1);
}

#[test]
fn a_feed_as_large_as_it_likes_is_only_so_much_and_a_wrong_address_is_refused() {
    let n = news();
    for a in ["", "http://localhost/feed", "http://router.local/feed", "http://nas/feed", "http://127.0.0.1/feed", "http://192.168.1.1/feed", "http://[::1]/feed", "file:///etc/passwd", "https://chi:chiave@giornale.example/feed", "https://giornale.example:8080/feed"] {
        if !a.is_empty() { n.site(a, rss(&item(1, "x"))); }
        assert_eq!(n.l.no("POST", "/api/news/sources", json!({ "indirizzo": a })).0, 422, "{a}");
    }
    assert_eq!(n.l.no("POST", "/api/news/sources", json!({ "indirizzo": "https://nessuno.example/" })).0, 502);
    n.site("https://pagina.example/", "<html><body>solo una pagina</body></html>");
    assert_eq!(n.l.no("POST", "/api/news/sources", json!({ "indirizzo": "https://pagina.example/" })).0, 422);
    // a page that sends to a machine of the house is not followed
    n.site("https://furbo.example/", "<link rel=alternate type=\"application/rss+xml\" href=\"http://192.168.1.1/feed\">");
    n.site("http://192.168.1.1/feed", rss(&item(1, "casa")));
    assert_eq!(n.l.no("POST", "/api/news/sources", json!({ "indirizzo": "https://furbo.example/" })).0, 422);
    let long = "a".repeat(600_000);
    n.site(RSS, rss(&(0..200).map(|i| item(i, if i == 199 { &long } else { "corto" })).collect::<String>()));
    n.follow(RSS);
    assert_eq!(n.make()["articoli"], 30);
    let s = words(&n.files()[0]);
    assert!(s.contains("<h1>Articolo 199</h1>") && !s.contains(&long[..1000]) && s.contains("href=\"https://giornale.example/199\"") && !s.contains("Articolo 100"));
    assert_eq!(n.make()["numero"], Value::Null, "the older ones are not dragged along for days");
}

#[test]
fn issues_go_after_their_time_and_come_on_the_days_chosen() {
    let n = news();
    n.site(RSS, rss(&item(1, "uno")));
    n.follow(RSS);
    let due = || n.l.post("/api/news/due", Value::Null)["numero"].clone();
    assert_eq!(due(), Value::Null, "no day was chosen");
    let s = n.l.put("/api/news/settings", json!({ "giorni": [1, 2, 3, 4, 5, 6, 7, 9], "durata": 3 }));
    assert_eq!((&s["giorni"], &s["durata"]), (&json!([1, 2, 3, 4, 5, 6, 7]), &json!(3)));
    assert_eq!(n.l.no("PUT", "/api/news/settings", json!({ "durata": 5 })).0, 422);
    // the network is not there yet: it is tried again
    let feed = n.web.path().join(recorded_name(RSS));
    std::fs::rename(&feed, n.web.path().join("via")).unwrap();
    assert_eq!(due(), Value::Null);
    std::fs::rename(n.web.path().join("via"), &feed).unwrap();
    let id = due();
    assert!(id.is_i64());
    n.site(RSS, rss(&item(2, "due")));
    assert_eq!(due(), Value::Null, "once a day");
    let two = n.make()["numero"].clone();
    // a file left behind is cleared, and one that is not of ours is not
    std::fs::write(n.l.1.join("notizie/20200101-000000-00000000.epub"), "x").unwrap();
    std::fs::write(n.l.1.join("notizie/mio.epub"), "x").unwrap();
    n.db().execute("UPDATE notizie_numeri SET quando = datetime('now', 'localtime', '-4 days') WHERE id = ?", [id.as_i64()]).unwrap();
    due();
    let v = n.l.get("/api/news")["numeri"].as_array().unwrap().iter().map(|x| x["id"].clone()).collect::<Vec<_>>();
    assert_eq!(v, std::slice::from_ref(&two));
    assert_eq!(n.files().len(), 2);
    // kept for good, when one wants; taken away by hand with its file
    n.db().execute("UPDATE notizie_numeri SET quando = '2000-01-01 00:00:00'", []).unwrap();
    n.l.put("/api/news/settings", json!({ "durata": 0 }));
    due();
    assert_eq!(n.l.get("/api/news")["numeri"][0]["scade"], Value::Null);
    n.l.del(&format!("/api/news/issues/{two}"));
    assert_eq!(n.files().len(), 1);
}

#[test]
fn the_sources_are_in_a_copy_and_the_issues_are_not() {
    let n = news();
    n.site(RSS, rss(&item(1, "uno")));
    n.follow(RSS);
    let id = n.make()["numero"].clone();
    match n.l.0.handle(Req::new("GET", &format!("/api/news/issues/{id}/file"), vec![])) { Reply::Disk { name, path, .. } => assert!(name.starts_with("Notizie del") && name.ends_with(".epub") && path.is_file()), _ => panic!() }
    // a reader takes it
    let d = tempfile::tempdir().unwrap();
    n.l.put("/api/ereaders/folder", json!({ "cartella": d.path() }));
    assert!(n.l.get(&format!("/api/news/issues/{id}/send"))["lettori"].as_array().unwrap().iter().any(|r| r["id"] == "cavo:scelta"));
    n.l.post(&format!("/api/news/issues/{id}/send"), json!({ "a": "cavo:scelta" }));
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    let copy = d.path().join("copia.zip");
    pinakes_core::exchange::backup_to(&n.l.0, &copy).unwrap();
    assert!(!inside(&copy).iter().any(|f| f.0.contains("notizie")));
    let two = lib();
    pinakes_core::exchange::restore_file(&two.0, &copy).unwrap();
    let v = two.get("/api/news");
    assert_eq!((v["fonti"].as_array().unwrap().len(), v["numeri"].as_array().unwrap().len()), (1, 0));
}
