//! News to read as a book: the feeds one follows (RSS, Atom), gathered in an EPUB on request or on chosen days. The
//! issues are not books of the library: they have a folder of their own, a time after which they go, and no place in the
//! copies. What a feed says comes from anywhere: of an article only words, links and pictures remain, the pictures drawn
//! again here, so that opening an issue asks nothing of anybody.
use crate::{catalog::rows, db, digital::gone, ebook, ereaders, home, markup::{self, El, Node}, pictures, reader, routes, scrape, text, words::Words, App, Error, Reply, Req, Res};
use chrono::{DateTime, Datelike, Local, NaiveDate, Utc};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Value};
use std::{collections::HashSet, io::Write, path::{Path, PathBuf}, sync::TryLockError};

const DIR: &str = "notizie";
const SOURCES: i64 = 50;
/// Of one source in one issue: so many articles, the last ones first.
const TAKEN: usize = 30;
/// Looked at in one feed.
const READ: usize = 1000;
/// Letters of one article, and of a whole issue.
const LONG: usize = 500_000;
const ALL: usize = 20_000_000;
/// As they come, before anything is read in them: one article, and all of them together.
const RAW: usize = 2 * LONG;
const RAWS: usize = 2 * ALL;
/// What may be gone through to clean one article, and a whole issue: also what is then thrown away counts.
const EFFORT: usize = 2 * LONG;
const EFFORTS: usize = 3 * ALL;
const PICTURES: usize = 80;
const KEEP: [&str; 6] = ["1", "3", "7", "14", "30", "0"];

pub fn folder(app: &App) -> PathBuf { app.dir.join(DIR) }
/// The rows of the issues say nothing without their files, which are in no copy.
pub fn strip(c: &Connection) -> Res<()> {
    // a copy of before has not even the table
    if c.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'notizie_numeri'", [], |r| r.get::<_, i64>(0))? > 0 { c.execute("DELETE FROM notizie_numeri", [])?; }
    Ok(())
}

// ---- reading a feed ---------------------------------------------------------------

struct Article { key: String, title: String, by: String, link: Option<url::Url>, when: Option<DateTime<Utc>>, /** As it came: it is read only when the article is taken. */ body: String, base: url::Url }
struct Feed { name: String, lang: String, items: Vec<Article> }

/// The first of these names, as they are written: a `media:title` is not the title.
fn child<'a>(e: &'a El, names: &[&str]) -> Option<&'a El> { names.iter().find_map(|n| e.els().find(|x| x.name.eq_ignore_ascii_case(n))) }
/// Words that may hold a page inside, on one line.
fn line(e: Option<&El>, most: usize) -> String { e.map(|e| markup::parse(&e.text(), true).said().chars().take(most).collect()).unwrap_or_default() }
fn web_address(s: &str, base: &url::Url) -> Option<url::Url> { base.join(s.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https") && u.as_str().len() < 2000) }
fn date(s: &str) -> Option<DateTime<Utc>> { let s = s.trim(); DateTime::parse_from_rfc2822(s).or_else(|_| DateTime::parse_from_rfc3339(s)).ok().map(|d| d.to_utc()) }

fn not_public() -> Error { Error::new(422, "Serve un indirizzo Internet pubblico che inizia con https:// o http://.") }
fn silent() -> Error { Error::new(502, "La fonte non risponde.") }
/// A name of the house is refused here with its reason; one that only leads there is refused where the connection is made.
fn outside(at: &url::Url) -> bool { scrape::allowed(at).is_ok() && at.domain().is_none_or(|d| { let d = d.trim_end_matches('.'); d.contains('.') && ![".local", ".localhost", ".internal", ".lan", ".home.arpa"].iter().any(|e| d.ends_with(e)) }) }
fn ask(web: &dyn scrape::Fetch, at: &url::Url) -> Res<Vec<u8>> {
    if !outside(at) { return Err(not_public()); }
    let p = web.get_within(at.as_str(), None, 20).map_err(|_| silent())?;
    if p.status == 200 { Ok(p.bytes) } else { Err(silent()) }
}
fn parse(s: &str, at: &url::Url) -> Option<Feed> {
    let d = markup::parse(s, false);
    let root = d.els().find(|e| ["rss", "feed", "RDF"].iter().any(|n| e.is(n)))?;
    let atom = root.is("feed");
    let head = if atom { root } else { child(root, &["channel"])? };
    let lang = head.attr("lang").map(String::from).or_else(|| child(head, &["language", "dc:language"]).map(El::said)).filter(|l| re!(r"\A[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*\z").is_match(l)).unwrap_or_default();
    // in the oldest kind the articles stand beside the channel
    let list = if atom { root.els().filter(|e| e.is("entry")).take(READ).collect::<Vec<_>>() } else { head.els().chain(root.els()).filter(|e| e.is("item")).take(READ).collect() };
    let items = list.into_iter().filter_map(|e| {
        let link = if atom { e.els().filter(|l| l.is("link")).find(|l| l.attr("rel").is_none_or(|r| r == "alternate")).and_then(|l| l.attr("href")).map(String::from) } else { child(e, &["link"]).map(El::text).or_else(|| child(e, &["guid"]).filter(|g| g.attr("isPermaLink") != Some("false")).map(El::text)) }
            .filter(|l| !l.trim().is_empty()).and_then(|l| web_address(&l, at));
        let inside = child(e, &["content:encoded"]).or_else(|| child(e, &["content", "atom:content"]).filter(|c| atom && c.attr("src").is_none())).or_else(|| child(e, &["description", "summary"]));
        let body = inside.map(|b| if b.attr("type") == Some("xhtml") { b.inside() } else { b.text() }).filter(|b| b.len() <= RAW).unwrap_or_default();
        let mut title = line(child(e, &["title", "atom:title"]), 300);
        // some have only the words
        if title.is_empty() { title = markup::parse(&body.chars().take(4000).collect::<String>(), true).said().chars().take(80).collect(); }
        if title.is_empty() { return None; }
        let id = child(e, &["guid", "id"]).map(El::said).filter(|s| !s.is_empty()).or_else(|| link.as_ref().map(|l| l.to_string())).unwrap_or_else(|| title.clone());
        let by = line(child(e, &["dc:creator"]).or_else(|| child(e, &["author"]).map(|a| child(a, &["name"]).unwrap_or(a))), 200);
        let when = child(e, &["pubDate", "published", "dc:date", "updated"]).and_then(|d| date(&d.text()));
        Some(Article { key: home::digest(&id), title, by, base: link.clone().unwrap_or_else(|| at.clone()), link, when, body })
    }).collect();
    Some(Feed { name: line(child(head, &["title", "atom:title"]), 200), lang, items })
}
/// The feed at an address, or the one that a page says it has.
fn read(web: &dyn scrape::Fetch, at: &str) -> Res<(url::Url, Feed)> {
    let at = url::Url::parse(at).map_err(|_| not_public())?;
    let s = markup::decode(&ask(web, &at)?);
    if let Some(f) = parse(&s, &at) { return Ok((at, f)); }
    let none = || Error::new(422, "L’indirizzo non contiene un feed RSS o Atom.");
    let page = markup::parse(&s, true);
    let to = page.all("link").into_iter().find(|l| l.attr("rel").is_some_and(|r| r.eq_ignore_ascii_case("alternate")) && l.attr("type").is_some_and(|t| ["application/rss+xml", "application/atom+xml"].contains(&t.to_lowercase().as_str())))
        .and_then(|l| web_address(l.attr("href")?, &at)).ok_or_else(none)?;
    let f = parse(&markup::decode(&ask(web, &to)?), &to).ok_or_else(none)?;
    Ok((to, f))
}

// ---- making an issue --------------------------------------------------------------

/// What is left to spend: letters written in this article, letters gone through for it, and for the whole issue.
struct Broom { seen: Vec<url::Url>, left: usize, effort: usize, efforts: usize }
/// An article that goes over what it may take: it is left where it is.
struct Over;
/// Never less than what it takes once written.
fn weight(s: &str) -> usize { s.len() + 5 * s.bytes().filter(|b| b"&<>\"".contains(b)).count() }
impl Broom {
    fn work(&mut self, n: usize) -> Result<(), Over> {
        if n > self.effort || n > self.efforts { return Err(Over); }
        self.effort -= n; self.efforts -= n;
        Ok(())
    }
    /// Counted before it is copied, so that nothing grows past its measure.
    fn write(&mut self, n: usize) -> Result<(), Over> { self.work(n)?; self.left = self.left.checked_sub(n).ok_or(Over)?; Ok(()) }
    /// A short address may become long: also one that is then refused was put together.
    fn address(&mut self, s: &str, base: &url::Url) -> Result<Option<url::Url>, Over> { self.work(s.len() + base.as_str().len())?; Ok(web_address(s, base)) }
    /// What remains of an article: words, links to the web, and pictures by number.
    fn clean(&mut self, from: &El, to: &mut El, base: &url::Url) -> Result<(), Over> {
        for k in &from.kids {
            self.work(1)?;
            let e = match k { Node::Text(t) => { self.write(weight(t))?; to.kids.push(Node::Text(t.clone())); continue } Node::Raw(_) => continue, Node::El(e) => e };
            let n = markup::local(&e.name).to_ascii_lowercase();
            if reader::DROP.contains(&n.as_str()) || n == "svg" { continue; }
            if n == "img" {
                let Some(s) = e.attr("src").filter(|s| !s.starts_with("data:")).or(e.attr("data-src")) else { continue };
                let Some(u) = self.address(s, base)? else { continue };
                let i = match self.seen.iter().position(|x| *x == u) {
                    Some(i) => i,
                    // there is no room for another: it is not even remembered
                    None if self.seen.len() >= PICTURES => continue,
                    None => { self.seen.push(u); self.seen.len() - 1 }
                };
                let alt = e.attr("alt").unwrap_or("");
                self.write(50 + weight(alt))?;
                to.kids.push(Node::El(El::new("img").set("src", &format!("figure/{i}.jpg")).set("alt", alt)));
                continue;
            }
            if !reader::KEEP.contains(&n.as_str()) { self.clean(e, to, base)?; continue; }
            // the title of the article is the only one of its size
            let mut o = El::new(if n == "h1" { "h2" } else { &n });
            for (k, v) in &e.attrs { if ["colspan", "rowspan"].contains(&k.as_str()) && v.parse::<u8>().is_ok() || k == "dir" && ["ltr", "rtl"].contains(&v.as_str()) { self.write(k.len() + weight(v) + 4)?; o.put(k, v); } }
            if n == "a" {
                let u = match e.attr("href") { Some(h) => self.address(h, base)?, None => None };
                let Some(u) = u else { self.clean(e, to, base)?; continue };
                self.write(8 + weight(u.as_str()))?;
                o.put("href", u.as_str());
            }
            self.write(2 * n.len() + 5)?;
            self.clean(e, &mut o, base)?;
            to.kids.push(Node::El(o));
        }
        Ok(())
    }
}
type Group = (String, String, Vec<Article>);
/// Every article cleaned, with the number of its group, and the pictures to ask for.
fn sweep(groups: &[Group]) -> (Vec<(usize, &Article, &str, El)>, Broom) {
    let (mut b, mut room, mut pages) = (Broom { seen: vec![], left: 0, effort: 0, efforts: EFFORTS }, ALL, vec![]);
    for (g, (_, lang, items)) in groups.iter().enumerate() {
        for a in items {
            let (mut o, before, may) = (El::new("div"), b.seen.len(), LONG.min(room));
            (b.left, b.effort) = (may, EFFORT);
            // one that is too long stays with its title and its address, and takes no place from the others
            match b.clean(&markup::parse(&a.body, true), &mut o, &a.base) { Ok(()) => room -= may - b.left, Err(Over) => { o = El::new("div"); b.seen.truncate(before); } }
            pages.push((g, a, lang.as_str(), o));
        }
    }
    (pages, b)
}
fn without(e: &mut El, there: &HashSet<String>) {
    e.kids.retain(|k| !matches!(k, Node::El(i) if i.is("img") && !i.attr("src").is_some_and(|s| there.contains(s))));
    for x in e.els_mut() { without(x, there); }
}
/// The letters that XML does not know are left out: one is enough for a reader to refuse the book.
fn x(s: &str) -> String { s.chars().filter(|c| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
fn sheet(lang: &str, title: &str, body: &str) -> String {
    let body: String = body.chars().filter(|c| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)).collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"{lang}\" xml:lang=\"{lang}\"><head><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"stile.css\"/></head><body>{body}</body></html>", x(title))
}
const STYLE: &str = "body{line-height:1.5}h1{font-size:1.5em;line-height:1.25}h2{font-size:1.2em}img{max-width:100%;height:auto}.di{font-size:.85em;margin-bottom:1.5em}blockquote{margin:1em 1.5em}pre{white-space:pre-wrap}";

/// Six at a time: a source that is slow does not hold the others.
fn together<T: Sync, R: Send>(l: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    l.chunks(6).flat_map(|six| std::thread::scope(|s| six.iter().map(|x| s.spawn(|| f(x))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>())).collect()
}
fn picture(web: &dyn scrape::Fetch, at: &url::Url) -> Option<Vec<u8>> {
    if !outside(at) { return None; }
    let p = web.get_within(at.as_str(), None, 10).ok().filter(|p| p.status == 200)?;
    pictures::figure(&p.bytes)
}

struct Source { id: i64, name: String, at: String }
/// Writes an issue in a file. The articles are in groups, each with the name of its source.
fn write(to: &Path, w: &Words, title: &str, groups: &[Group], web: Option<&dyn scrape::Fetch>) -> Res<()> {
    let (mut pages, Broom { seen, .. }) = sweep(groups);
    let got: Vec<(String, Vec<u8>)> = web.map(|web| together(&seen, |u| picture(web, u))).unwrap_or_default().into_iter().enumerate().filter_map(|(i, b)| Some((format!("figure/{i}.jpg"), b?))).collect();
    let there: HashSet<String> = got.iter().map(|x| x.0.clone()).collect();
    let lang = &w.lang;
    let mut files: Vec<(String, Vec<u8>)> = vec![("stile.css".into(), STYLE.into())];
    let (mut nav, mut ncx, mut first, mut order) = (String::new(), String::new(), String::new(), 1);
    for (g, (name, _, items)) in groups.iter().enumerate() {
        let from = pages.iter().position(|p| p.0 == g).unwrap_or(0);
        first += &format!("<li><a href=\"a{from}.xhtml\">{}</a> ({})</li>", x(name), items.len());
        nav += &format!("<li><a href=\"a{from}.xhtml\">{}</a><ol>", x(name));
        let point = |n: usize, name: &str, order: usize| format!("<navPoint id=\"p{order}\" playOrder=\"{order}\"><navLabel><text>{}</text></navLabel><content src=\"a{n}.xhtml\"/>", x(name));
        order += 1;
        ncx += &point(from, name, order);
        for (i, a) in items.iter().enumerate() {
            order += 1;
            nav += &format!("<li><a href=\"a{}.xhtml\">{}</a></li>", from + i, x(&a.title));
            ncx += &(point(from + i, &a.title, order) + "</navPoint>");
        }
        nav += "</ol></li>";
        ncx += "</navPoint>";
    }
    for (i, (g, a, l, body)) in pages.iter_mut().enumerate() {
        without(body, &there);
        let day = a.when.map(|d| w.day(&d.with_timezone(&Local).date_naive().to_string()));
        let of = [Some(groups[*g].0.clone()), Some(a.by.clone()).filter(|b| !b.is_empty()), day].into_iter().flatten().map(|s| x(&s)).collect::<Vec<_>>().join(" · ");
        let end = a.link.as_ref().map(|u| format!("<p><a href=\"{}\">{}</a></p>", x(u.as_str()), x(&w.say("Articolo sul sito")))).unwrap_or_default();
        files.push((format!("a{i}.xhtml"), sheet(if l.is_empty() { lang } else { l }, &a.title, &format!("<h1>{}</h1><p class=\"di\">{of}</p><div>{}</div>{end}", x(&a.title), body.inside())).into()));
    }
    let contents = x(&w.say("Indice"));
    files.push(("inizio.xhtml".into(), sheet(lang, title, &format!("<h1>{}</h1><ul>{first}</ul>", x(title))).into()));
    files.push(("nav.xhtml".into(), sheet(lang, title, &format!("<nav epub:type=\"toc\"><h1>{contents}</h1><ol><li><a href=\"inizio.xhtml\">{}</a></li>{nav}</ol></nav>", x(title))).into()));
    let id = format!("urn:pinakes:notizie:{}", home::hex(&home::random::<8>()?));
    files.push(("toc.ncx".into(), format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\"><head><meta name=\"dtb:uid\" content=\"{id}\"/></head><docTitle><text>{0}</text></docTitle><navMap><navPoint id=\"p1\" playOrder=\"1\"><navLabel><text>{0}</text></navLabel><content src=\"inizio.xhtml\"/></navPoint>{ncx}</navMap></ncx>", x(title)).into()));
    let mut list = String::from("<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/><item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/><item id=\"stile\" href=\"stile.css\" media-type=\"text/css\"/><item id=\"inizio\" href=\"inizio.xhtml\" media-type=\"application/xhtml+xml\"/>");
    let mut spine = String::from("<itemref idref=\"inizio\"/>");
    for i in 0..pages.len() { list += &format!("<item id=\"a{i}\" href=\"a{i}.xhtml\" media-type=\"application/xhtml+xml\"/>"); spine += &format!("<itemref idref=\"a{i}\"/>"); }
    for (i, (n, _)) in got.iter().enumerate() { list += &format!("<item id=\"f{i}\" href=\"{n}\" media-type=\"image/jpeg\"/>"); }
    let now = Utc::now();
    files.push(("libro.opf".into(), format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"id\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"id\">{id}</dc:identifier><dc:title>{}</dc:title><dc:language>{lang}</dc:language><dc:creator>Pinakes</dc:creator><dc:date>{}</dc:date><meta property=\"dcterms:modified\">{}</meta></metadata><manifest>{list}</manifest><spine toc=\"ncx\">{spine}</spine></package>", x(title), now.format("%Y-%m-%d"), now.format("%Y-%m-%dT%H:%M:%SZ")).into()));
    files.extend(got);
    let bad = |e: zip::result::ZipError| Error::new(500, "Errore di lettura o scrittura su disco.").with(json!({ "detail": e.to_string() }));
    let mut z = zip::ZipWriter::new(crate::anew(to)?);
    let how = |m| zip::write::SimpleFileOptions::default().compression_method(m);
    // who reads an EPUB looks for this first, and not compressed
    z.start_file("mimetype", how(zip::CompressionMethod::Stored)).map_err(bad)?;
    z.write_all(b"application/epub+zip")?;
    z.start_file("META-INF/container.xml", how(zip::CompressionMethod::Deflated)).map_err(bad)?;
    z.write_all(b"<?xml version=\"1.0\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/libro.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>")?;
    for (n, b) in &files { z.start_file(format!("OEBPS/{n}"), how(zip::CompressionMethod::Deflated)).map_err(bad)?; z.write_all(b)?; }
    z.finish().map_err(bad)?.sync_all()?;
    Ok(())
}

/// Takes what is new from every source that is on, and makes an issue of it. When nothing is new there is no issue.
fn make(app: &App) -> Res<Value> {
    let (sources, w, with_pictures) = {
        let c = app.db();
        let l: Vec<Source> = rows(&c, "SELECT id, nome, indirizzo FROM notizie_fonti WHERE attiva = 1 ORDER BY in_ordine(nome), id", &[])?.iter().map(|r| Source { id: r["id"].as_i64().unwrap_or(0), name: r["nome"].as_str().unwrap_or("").into(), at: r["indirizzo"].as_str().unwrap_or("").into() }).collect();
        (l, Words::of(&c)?, db::setting(&c, "notizie_immagini")?.as_deref() != Some("no"))
    };
    if sources.is_empty() { return Err(Error::new(422, "Aggiungi prima una fonte.")); }
    let web = routes::web(app)?;
    let (mut groups, mut keys, mut wrong, mut raws) = (vec![], vec![], 0, RAWS);
    // of each six only what is taken stays in memory
    for (s, f) in sources.chunks(6).flat_map(|six| six.iter().zip(together(six, |s| read(&*web, &s.at)))) {
        let c = app.db();
        c.execute("UPDATE notizie_fonti SET esito = ?, quando = datetime('now', 'localtime') WHERE id = ?", params![f.as_ref().err().map(|e| e.msg.clone()), s.id])?;
        let Ok((_, f)) = f else { wrong += 1; continue };
        let had: HashSet<String> = c.prepare("SELECT chiave FROM notizie_viste WHERE fonte_id = ?")?.query_map([s.id], |r| r.get(0))?.collect::<Result<_, _>>()?;
        // empty for a moment, it does not begin again
        if !f.items.is_empty() { keys.push((s.id, f.items.iter().map(|a| a.key.clone()).collect::<Vec<_>>())); }
        let mut once = HashSet::new();
        let mut new: Vec<Article> = f.items.into_iter().filter(|a| !had.contains(&a.key) && once.insert(a.key.clone())).collect();
        // those without a day stay in the order of the source
        new.sort_by_key(|a| std::cmp::Reverse(a.when));
        new.truncate(TAKEN);
        for a in &mut new { match raws.checked_sub(a.body.len()) { Some(n) => raws = n, None => a.body = String::new() } }
        if !new.is_empty() { groups.push((s.name.clone(), f.lang, new)); }
    }
    let n: usize = groups.iter().map(|g| g.2.len()).sum();
    if n == 0 { return Ok(json!({ "numero": null, "articoli": 0, "errori": wrong })); }
    let now = Local::now();
    let title = w.say("Notizie del {d}").replace("{d}", &w.day(&now.date_naive().to_string()));
    let name = format!("{}-{}.epub", now.format("%Y%m%d-%H%M%S"), home::hex(&home::random::<4>()?));
    let (to, part) = (folder(app).join(&name), folder(app).join(format!("{name}.parte")));
    std::fs::create_dir_all(folder(app))?;
    let done = write(&part, &w, &title, &groups, with_pictures.then_some(&*web)).and_then(|_| Ok(std::fs::rename(&part, &to)?)).and_then(|_| {
        let mut c = app.db();
        let t = c.transaction()?;
        t.execute("INSERT INTO notizie_numeri (posto, titolo, articoli, dimensione) VALUES (?, ?, ?, ?)", params![name, title, n as i64, std::fs::metadata(&to)?.len() as i64])?;
        let id = t.last_insert_rowid();
        // only what a feed still holds has to be remembered
        for (s, l) in &keys {
            t.execute("DELETE FROM notizie_viste WHERE fonte_id = ?", [s])?;
            // a source taken away in the meantime remembers nothing
            for k in l { t.execute("INSERT OR IGNORE INTO notizie_viste (fonte_id, chiave) SELECT id, ? FROM notizie_fonti WHERE id = ?", params![k, s])?; }
        }
        t.commit()?;
        Ok(id)
    });
    if done.is_err() { for p in [&part, &to] { let _ = std::fs::remove_file(p); } }
    Ok(json!({ "numero": done?, "articoli": n, "errori": wrong }))
}

/// Takes away the issues whose time is over, and the files that belong to none.
fn tidy(app: &App) -> Res<()> {
    let c = app.db();
    let days: i64 = keep(&c)?.parse().unwrap_or(14);
    if days > 0 { c.execute("DELETE FROM notizie_numeri WHERE quando < datetime('now', 'localtime', ?)", [format!("-{days} days")])?; }
    let mine: HashSet<String> = c.prepare("SELECT posto FROM notizie_numeri")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for f in std::fs::read_dir(folder(app)).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if re!(r"\A\d{8}-\d{6}-[0-9a-f]{8}\.epub(\.parte)?\z").is_match(&n) && !mine.contains(&n) { let _ = std::fs::remove_file(f.path()); }
    }
    Ok(())
}
fn keep(c: &Connection) -> Res<String> { Ok(db::setting(c, "notizie_durata")?.filter(|d| KEEP.contains(&d.as_str())).unwrap_or_else(|| "14".into())) }
fn days(c: &Connection) -> Res<Vec<u32>> { Ok(db::setting(c, "notizie_giorni")?.unwrap_or_default().split(',').filter_map(|d| d.parse().ok()).filter(|d| (1..=7).contains(d)).collect()) }
/// Whether a chosen day has come since the last time, also one on which the program was closed.
fn is_due(days: &[u32], last: Option<NaiveDate>, today: NaiveDate) -> bool {
    let from = last.filter(|d| *d <= today).unwrap_or(today - chrono::Days::new(1));
    from.iter_days().skip(1).take_while(|d| *d <= today).take(7).any(|d| days.contains(&d.weekday().number_from_monday()))
}
/// One issue at a time: whoever comes second is told, not queued.
fn alone<T>(app: &App, f: impl FnOnce() -> Res<T>) -> Res<T> {
    let _one = match app.news.try_lock() { Ok(g) => g, Err(TryLockError::Poisoned(p)) => p.into_inner(), Err(TryLockError::WouldBlock) => return Err(Error::new(409, "La raccolta delle notizie è già in corso.")) };
    f()
}

// ---- the issues, read as a file is -------------------------------------------------

/// An issue as the reader wants a file: its number is below zero, which no file of a book has.
pub fn one(c: &Connection, id: i64) -> Res<Value> {
    rows(c, "SELECT -id AS id, posto, titolo, titolo AS nome, 'epub' AS formato, dimensione, punto, fatto, letto_il, 0 AS protetto FROM notizie_numeri WHERE id = ?", &[Sql::Integer(id)])?.pop().ok_or_else(gone)
}
pub fn there(app: &App, f: &Value) -> Res<PathBuf> {
    let p = folder(app).join(f["posto"].as_str().ok_or_else(gone)?);
    if p.is_file() { Ok(p) } else { Err(gone()) }
}
pub fn arrive(c: &Connection, id: i64, at: &Value, part: f64) -> Res<()> {
    c.execute("UPDATE notizie_numeri SET punto = ?, fatto = ?, letto_il = datetime('now', 'localtime') WHERE id = ?", params![at.to_string(), part, id])?;
    Ok(())
}

fn state(app: &App) -> Res<Value> {
    let c = app.db();
    let life: i64 = keep(&c)?.parse().unwrap_or(14);
    Ok(json!({ "fonti": rows(&c, "SELECT id, nome, indirizzo, attiva, esito, quando FROM notizie_fonti ORDER BY in_ordine(nome), id", &[])?,
        "numeri": rows(&c, "SELECT id, titolo, articoli, dimensione, fatto, letto_il, quando, CASE WHEN ?1 > 0 THEN date(quando, '+' || ?1 || ' days') END AS scade FROM notizie_numeri ORDER BY id DESC", &[Sql::Integer(life)])?,
        "giorni": days(&c)?, "durata": life, "immagini": db::setting(&c, "notizie_immagini")?.as_deref() != Some("no") }))
}

pub fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Reply> {
    let num = |s: &str| s.parse::<i64>().map_err(|_| gone());
    let bad = |m: &str, f: &str| Err(Error::new(422, m).with(json!({ "field": f })));
    let name = |b: &Value| text::collapse(b["nome"].as_str().unwrap_or("")).chars().take(200).collect::<String>();
    match (m, p) {
        ("GET", []) => {}
        ("POST", ["sources"]) => {
            let b = r.json()?;
            let at = text::trim(b["indirizzo"].as_str().unwrap_or(""));
            if at.is_empty() || at.len() > 2000 { return bad("Scrivi l’indirizzo.", "indirizzo"); }
            let at = if at.contains("://") { at.to_string() } else { format!("https://{at}") };
            if app.db().query_row("SELECT count(*) FROM notizie_fonti", [], |r| r.get::<_, i64>(0))? >= SOURCES { return Err(Error::new(422, "Le fonti sono già 50, il numero massimo.")); }
            let (at, f) = read(&*routes::web(app)?, &at).map_err(|e| e.with(json!({ "field": "indirizzo" })))?;
            let called = [name(&b), f.name, at.host_str().unwrap_or("").into()].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
            if app.db().execute("INSERT INTO notizie_fonti (nome, indirizzo) VALUES (?, ?) ON CONFLICT (indirizzo) DO NOTHING", params![called, at.as_str()])? == 0 { return Err(Error::new(409, "La fonte è già nell’elenco.").with(json!({ "field": "indirizzo" }))); }
        }
        ("PUT", ["sources", id]) => {
            let b = r.json()?;
            let c = app.db();
            if b["nome"].is_string() && name(&b).is_empty() { return bad("Scrivi il nome.", "nome"); }
            if b["nome"].is_string() && c.execute("UPDATE notizie_fonti SET nome = ? WHERE id = ?", params![name(&b), num(id)?])? == 0 { return Err(gone()); }
            if let Some(on) = b["attiva"].as_bool() { if c.execute("UPDATE notizie_fonti SET attiva = ? WHERE id = ?", params![on, num(id)?])? == 0 { return Err(gone()); } }
        }
        ("DELETE", ["sources", id]) => { if app.db().execute("DELETE FROM notizie_fonti WHERE id = ?", [num(id)?])? == 0 { return Err(gone()); } }
        ("PUT", ["settings"]) => {
            let b = r.json()?;
            {
                let c = app.db();
                if let Some(l) = b["giorni"].as_array() {
                    let mut l: Vec<u64> = l.iter().filter_map(Value::as_u64).filter(|d| (1..=7).contains(d)).collect();
                    l.sort(); l.dedup();
                    // from now on: the days gone by are not made up for
                    if days(&c)?.is_empty() { db::set_setting(&c, "notizie_ultimo", &(Local::now().date_naive() - chrono::Days::new(1)).to_string())?; }
                    db::set_setting(&c, "notizie_giorni", &l.iter().map(u64::to_string).collect::<Vec<_>>().join(","))?;
                }
                if !b["durata"].is_null() {
                    let d = b["durata"].as_str().map(String::from).unwrap_or_else(|| b["durata"].to_string());
                    if !KEEP.contains(&d.as_str()) { return bad("Valore non valido.", "durata"); }
                    db::set_setting(&c, "notizie_durata", &d)?;
                }
                if let Some(on) = b["immagini"].as_bool() { db::set_setting(&c, "notizie_immagini", if on { "" } else { "no" })?; }
            }
            // while an issue is being made, the old ones go when it is done
            match alone(app, || tidy(app)) { Err(e) if e.status == 409 => {} x => x? }
        }
        ("POST", ["issues"]) => { let v = alone(app, || { let v = make(app)?; tidy(app)?; Ok(v) })?; return Ok(Reply::Json(201, v)); }
        // called by the program every hour: the page never has to be open
        ("POST", ["due"]) => {
            let v = alone(app, || {
                tidy(app)?;
                let today = Local::now().date_naive();
                let due = { let c = app.db(); is_due(&days(&c)?, db::setting(&c, "notizie_ultimo")?.and_then(|d| d.parse().ok()), today) && c.query_row("SELECT EXISTS (SELECT 1 FROM notizie_fonti WHERE attiva = 1)", [], |r| r.get(0))? };
                if !due { return Ok(json!({ "numero": null })); }
                let v = make(app)?;
                // nobody answered: perhaps the network is not there yet, and it is tried again in an hour
                let some: bool = app.db().query_row("SELECT EXISTS (SELECT 1 FROM notizie_fonti WHERE attiva = 1 AND esito IS NULL)", [], |r| r.get(0))?;
                if some { db::set_setting(&app.db(), "notizie_ultimo", &today.to_string())?; }
                Ok(v)
            })?;
            return Ok(Reply::Json(200, v));
        }
        ("GET", ["issues", id, "file"]) => {
            let f = one(&app.db(), num(id)?)?;
            return Ok(Reply::Disk { name: format!("{}.epub", crate::markdown::safe(f["titolo"].as_str().unwrap_or(""))), mime: ebook::mime("epub").into(), path: there(app, &f)? });
        }
        ("GET", ["issues", id, "send"]) => { one(&app.db(), num(id)?)?; return Ok(Reply::Json(200, ereaders::takers(app, "epub")?)); }
        ("POST", ["issues", id, "send"]) => {
            let f = one(&app.db(), num(id)?)?;
            let to = r.json()?;
            return Ok(Reply::Json(200, json!({ "lettore": ereaders::hand(app, to["a"].as_str().unwrap_or(""), &there(app, &f)?, "epub", f["titolo"].as_str().unwrap_or(""), "")? })));
        }
        ("DELETE", ["issues", id]) => {
            let c = app.db();
            let f = one(&c, num(id)?)?;
            c.execute("DELETE FROM notizie_numeri WHERE id = ?", [num(id)?])?;
            let _ = std::fs::remove_file(folder(app).join(f["posto"].as_str().unwrap_or("")));
        }
        _ => return Err(gone()),
    }
    Ok(Reply::Json(200, state(app)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn article(body: String) -> Article { let at = url::Url::parse(&format!("https://a.example/{}/", "x".repeat(1500))).unwrap(); Article { key: String::new(), title: "t".into(), by: String::new(), link: None, when: None, body, base: at } }
    fn group(l: Vec<Article>) -> Vec<Group> { vec![(String::new(), String::new(), l)] }
    #[test]
    fn pictures_past_the_limit_are_not_remembered() {
        let many: String = (0..400).map(|i| format!("<img src=\"{i}.png\">")).collect();
        // the first ones, met again at the end, are still found
        let g = group(vec![article(many + "<p>fine</p><img src=\"3.png\"><img src=\"999.png\">")]);
        let (pages, b) = sweep(&g);
        assert_eq!((b.seen.len(), pages[0].3.all("img").len()), (PICTURES, PICTURES + 1));
    }
    #[test]
    fn an_article_too_long_is_left_as_soon_as_it_is_known() {
        let mut b = Broom { seen: vec![], left: LONG, effort: EFFORT, efforts: EFFORTS };
        let mut o = El::new("div");
        // short addresses that become long ones: ten times the measure, had it been written whole
        assert!(b.clean(&markup::parse(&"<a href=x>y</a>".repeat(3000), true), &mut o, &article(String::new()).base).is_err());
        assert!(o.inside().len() <= LONG, "{}", o.inside().len());
        // what was written is never more than what was counted
        let mut b = Broom { seen: vec![], left: LONG, effort: EFFORT, efforts: EFFORTS };
        let mut o = El::new("div");
        assert!(b.clean(&markup::parse("<h1 dir=ltr>a &amp; \"b\" &lt;</h1><p>c<br><a href=\"x?a=1&b=2\">d</a><img src=y alt='&quot;&amp;'></p><table><tr><td colspan=2>e</table>", true), &mut o, &article(String::new()).base).is_ok());
        assert!(o.inside().len() <= LONG - b.left);
    }
    #[test]
    fn what_is_thrown_away_takes_nothing_from_the_rest_but_counts() {
        let bad = || article((0..100).map(|i| format!("<img src=\"cattiva{i}.png\">")).collect::<String>() + &"b".repeat(LONG));
        let g = group(vec![bad(), article("<p>buono</p><img src=\"buona.png\">".into())]);
        let (pages, b) = sweep(&g);
        assert!(pages[0].3.kids.is_empty());
        assert_eq!((b.seen.len(), pages[1].3.all("img").len(), pages[1].3.said()), (1, 1, "buono".into()));
        // many of them, each just over: at some point nothing else is gone through
        let g = group((0..200).map(|_| article("<a href=x>y</a>".repeat(3000))).collect());
        assert!(sweep(&g).1.efforts < EFFORT);
    }
    #[test]
    fn a_body_too_large_is_not_even_read() {
        let feed = |n: usize| parse(&format!("<rss><channel><item><title>t</title><description>{}</description></item></channel></rss>", "a".repeat(n)), &article(String::new()).base).unwrap().items.remove(0).body.len();
        assert_eq!((feed(RAW), feed(RAW + 1)), (RAW, 0));
        // however deep, what comes out can be gone through
        let g = group(vec![article("<b>".repeat(100_000) + "fondo")]);
        assert_eq!(sweep(&g).0.len(), 1);
    }
    #[test]
    fn the_days_chosen_come_once_and_are_made_up_for() {
        let d = |s: &str| s.parse::<NaiveDate>().unwrap();
        // the 25th of December 2026 is a Friday
        let today = d("2026-12-25");
        assert!(is_due(&[5], Some(d("2026-12-24")), today) && is_due(&[5], None, today));
        assert!(!is_due(&[5], Some(today), today), "once a day");
        assert!(!is_due(&[], None, today) && !is_due(&[1], Some(d("2026-12-24")), today));
        // on Wednesday the program was closed
        assert!(is_due(&[3], Some(d("2026-12-22")), today) && !is_due(&[3], Some(d("2026-12-23")), today));
        assert!(is_due(&[5], Some(d("2030-01-01")), today), "a day to come was a wrong clock");
        assert!(is_due(&[1], Some(d("2020-01-01")), today));
    }
    #[test]
    fn a_day_is_read_in_both_ways_of_writing_it() {
        assert_eq!(date("Fri, 25 Dec 2026 08:30:00 +0100"), date("2026-12-25T07:30:00Z"));
        assert!(date("ieri").is_none());
    }
}
