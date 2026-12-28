//! The digital books as an OPDS 1.2 catalogue: pages of Atom that reading programs know how to walk. It only looks.
use crate::{catalog::{self, rows}, digital, ebook, home, lang, text, words::Words, App, Reply, Req, Res};
use rusqlite::types::Value as Sql;
use serde_json::Value;

/// The items with a file a reader can open: not locked, and not one left where another computer had it.
pub const HAS: &str = "EXISTS (SELECT 1 FROM digitali d WHERE d.libro_id = l.id AND d.protetto = 0 AND d.collegato < 2 AND d.formato IN ('epub','pdf','mobi','azw3','cbz','fb2'))";
const PER: i64 = 50;
const FOLDER: &str = "application/atom+xml;profile=opds-catalog;kind=navigation";
const BOOKS: &str = "application/atom+xml;profile=opds-catalog;kind=acquisition";

/// The ways in: address, name, the filter of the catalogue and its order, how each is called, and where they are.
struct Way { at: &'static str, name: &'static str, filter: &'static str, sort: &'static str, called: &'static str, from: &'static str }
const WAYS: [Way; 5] = [
    Way { at: "authors", name: "Autori", filter: "autore", sort: "titolo", called: "nome", from: "autori x JOIN libri_autori j ON j.autore_id = x.id JOIN libri l ON l.id = j.libro_id" },
    Way { at: "series", name: "Collane", filter: "collana", sort: "collana", called: "nome", from: "collane x JOIN (SELECT collana_id, id AS libro_id FROM libri UNION SELECT collana_id, libro_id FROM libri_collane) j ON j.collana_id = x.id JOIN libri l ON l.id = j.libro_id" },
    Way { at: "tags", name: "Tag", filter: "tag", sort: "titolo", called: "nome", from: "tag x JOIN libri_tag j ON j.tag_id = x.id JOIN libri l ON l.id = j.libro_id" },
    Way { at: "collections", name: "Raccolte", filter: "raccolta", sort: "raccolta", called: "nome", from: "raccolte x JOIN raccolte_libri j ON j.raccolta_id = x.id JOIN libri l ON l.id = j.libro_id" },
    Way { at: "shelves", name: "Scaffali", filter: "posizione", sort: "titolo", called: "percorso", from: "posizioni x JOIN libri l ON l.posizione_id = x.id" },
];

/// What can be written in a page of XML; the signs that cannot are left out.
pub(crate) fn x(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).filter(|c| !matches!(c, '\u{fffe}' | '\u{ffff}')).collect();
    quick_xml::escape::escape(&s).into_owned()
}
/// Kept in UTC as SQLite writes it, told as Atom wants it.
fn when(s: &Value) -> String { format!("{}Z", s.as_str().filter(|s| s.len() >= 19).unwrap_or("2000-01-01 00:00:00")[..19].replace(' ', "T")) }
fn link(rel: &str, kind: &str, to: &str) -> String { format!("<link rel=\"{rel}\" type=\"{kind}\" href=\"{}\"/>", x(to)) }
fn sheet(mime: &str, s: String) -> Reply { Reply::File { name: String::new(), mime: mime.into(), bytes: s.into_bytes() } }

fn feed(w: &Words, at: &str, title: &str, kind: &str, next: Option<String>, inside: &str) -> Reply {
    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    sheet(&format!("{kind};charset=utf-8"), format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\" xmlns:dc=\"http://purl.org/dc/terms/\" xmlns:opds=\"http://opds-spec.org/2010/catalog\" xml:lang=\"{}\"><id>urn:pinakes:{}</id><title>{}</title><updated>{now}</updated><author><name>Pinakes</name></author>{}{}{}{}{}{inside}</feed>",
        w.lang, x(at), x(title), link("self", kind, at), link("start", FOLDER, "/opds"), link("search", "application/opensearchdescription+xml", "/opds/search"), link("search", "application/atom+xml", "/opds/books?q={searchTerms}"), next.map(|n| link("next", kind, &n)).unwrap_or_default()))
}
/// A door of the catalogue that leads to another page.
fn door(at: &str, title: &str, kind: &str) -> String { format!("<entry><id>urn:pinakes:{0}</id><title>{1}</title><updated>2000-01-01T00:00:00Z</updated><content type=\"text\">{1}</content>{2}</entry>", x(at), x(title), link("subsection", kind, at)) }

/// Who wrote it; the others only when nobody is said to have.
pub(crate) fn writers(b: &Value) -> Vec<&str> {
    let all: Vec<&Value> = b["autori"].as_array().into_iter().flatten().collect();
    let first: Vec<&Value> = all.iter().filter(|a| a["ruolo"] == "principale" || a["ruolo"] == "co-autore").copied().collect();
    let mut v: Vec<&str> = if first.is_empty() { all } else { first }.iter().filter_map(|a| a["nome"].as_str()).collect();
    v.dedup();
    v
}
fn entry(c: &rusqlite::Connection, b: &Value) -> Res<String> {
    let id = b["id"].as_i64().unwrap_or(0);
    let s = |k: &str| b[k].as_str().unwrap_or("");
    let names = |k: &str| b[k].as_array().into_iter().flatten().filter_map(|a| a["nome"].as_str()).map(x).collect::<Vec<_>>();
    let mut e = format!("<entry><id>urn:pinakes:item:{id}</id><title>{}</title><updated>{}</updated>", x(s("titolo")), when(&b["updated_at"]));
    for a in writers(b) { e += &format!("<author><name>{}</name></author>", x(a)); }
    for p in names("editori") { e += &format!("<dc:publisher>{p}</dc:publisher>"); }
    if let Some(l) = s("lingua").split(", ").next().filter(|l| !l.is_empty()) { e += &format!("<dc:language>{}</dc:language>", x(&lang::code(l))); }
    if let Some(y) = b["anno_pubblicazione"].as_i64() { e += &format!("<dc:issued>{y:04}</dc:issued>"); }
    if !s("isbn13").is_empty() { e += &format!("<dc:identifier>urn:isbn:{}</dc:identifier>", x(s("isbn13"))); }
    if !s("genere").is_empty() { e += &format!("<category term=\"{0}\" label=\"{0}\"/>", x(s("genere"))); }
    let number = if s("numero_serie").is_empty() { String::new() } else { format!(" {}", s("numero_serie")) };
    let about = [if s("collana").is_empty() { String::new() } else { format!("{}{number}", s("collana")) }, s("descrizione").into()].into_iter().filter(|t: &String| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
    if !about.is_empty() { e += &format!("<summary type=\"text\">{}</summary>", x(&about)); }
    if !s("copertina").is_empty() { e += &format!("<link rel=\"http://opds-spec.org/image\" type=\"image/jpeg\" href=\"/opds/cover/{id}\"/><link rel=\"http://opds-spec.org/image/thumbnail\" type=\"image/jpeg\" href=\"/opds/cover/{id}?mini=1\"/>"); }
    for f in digital::of(c, id)?.iter().filter(|f| good(f)) {
        e += &format!("<link rel=\"http://opds-spec.org/acquisition\" type=\"{}\" title=\"{}\" length=\"{}\" href=\"/opds/file/{}\"/>", ebook::mime(f["formato"].as_str().unwrap_or("")), x(f["nome"].as_str().unwrap_or("")), f["dimensione"], f["id"]);
    }
    Ok(e + "</entry>")
}
/// One of the files the catalogue gives: `HAS`, and it is still there.
fn good(f: &Value) -> bool { f["collegato"] != 2 && f["protetto"] != 1 && f["manca"] != true && f["da_confermare"] != true && f["formato"].as_str().is_some_and(|k| HAS.contains(&format!("'{k}'"))) }

/// A file, whole, by the name of its item.
pub(crate) fn give(app: &App, id: i64) -> Res<Reply> {
    let (f, book) = { let c = app.db(); let f = digital::one(&c, id)?; let b = catalog::get(&c, f["libro_id"].as_i64().unwrap_or(0))?; (f, b) };
    if !good(&f) { return Err(home::gone()); }
    let k = f["formato"].as_str().unwrap_or("");
    let stem: String = crate::markdown::safe(book["titolo"].as_str().unwrap_or("")).chars().take(100).collect();
    Ok(Reply::Disk { name: format!("{}.{k}", stem.trim()), mime: ebook::mime(k).into(), path: digital::there(app, &f)? })
}
pub fn route(app: &App, p: &[&str], r: &Req) -> Res<Reply> {
    let num = |s: &str| s.parse::<i64>().map_err(|_| home::gone());
    let page = r.q("page").parse::<i64>().unwrap_or(1).clamp(1, 100_000);
    match p {
        ["cover", id] => {
            // the cover of what the catalogue does not show is not there
            let there: bool = app.db().query_row(&format!("SELECT EXISTS (SELECT 1 FROM libri l WHERE l.id = ? AND l.deleted_at IS NULL AND {HAS})"), [num(id)?], |r| r.get(0))?;
            if !there { return Err(home::gone()); }
            return Ok(app.handle_as(crate::readers::who(), Req::new("GET", &format!("/api/covers/{}{}", num(id)?, if r.q("mini") == "1" { "?mini=1" } else { "" }), vec![])));
        }
        ["file", id] => return give(app, num(id)?),
        ["search"] => return Ok(sheet("application/opensearchdescription+xml;charset=utf-8", format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<OpenSearchDescription xmlns=\"http://a9.com/-/spec/opensearch/1.1/\"><ShortName>Pinakes</ShortName><Description>Pinakes</Description><InputEncoding>UTF-8</InputEncoding><Url type=\"{BOOKS}\" template=\"/opds/books?q={{searchTerms}}\"/></OpenSearchDescription>"))),
        _ => {}
    }
    let c = app.db();
    let w = Words::of(&c)?;
    // who only looks is told here what their phone is told (home.rs): no tags, and nothing found by what somebody wrote for themselves
    let looks = crate::readers::who().limited;
    let ways = || WAYS.iter().filter(|g| !looks || g.at != "tags");
    // a list of items, as the pages of the program would find it
    let books = |at: &str, title: &str, filter: &[(&str, &str)]| -> Res<Reply> {
        let mut ask = Req::new("GET", "", vec![]);
        for (k, v) in filter.iter().chain(&[("per_lettore", "1"), ("riservati", if looks { "0" } else { "" }), ("per", &*PER.to_string()), ("page", &*page.to_string())]) { ask.query.insert(k.to_string(), v.to_string()); }
        let v = catalog::list(&c, &ask, false)?;
        let mut inside = String::new();
        for b in v["items"].as_array().into_iter().flatten() { inside += &entry(&c, b)?; }
        let next = (v["total"].as_i64().unwrap_or(0) > page * PER).then(|| format!("{at}{}page={}", if at.contains('?') { '&' } else { '?' }, page + 1));
        Ok(feed(&w, at, title, BOOKS, next, &inside))
    };
    match p {
        [] => {
            let name = crate::db::setting(&c, "nome")?.filter(|n| !n.is_empty()).unwrap_or_else(|| "Pinakes".into());
            let mut inside = door("/opds/recent", &w.say("Ultimi arrivi"), BOOKS) + &door("/opds/books", &w.say("Tutti i titoli"), BOOKS);
            for g in ways() { inside += &door(&format!("/opds/{}", g.at), &w.say(g.name), FOLDER); }
            Ok(feed(&w, "/opds", &name, FOLDER, None, &inside))
        }
        ["recent"] => books("/opds/recent", &w.say("Ultimi arrivi"), &[]),
        ["books"] if r.q("q").is_empty() => books("/opds/books", &w.say("Tutti i titoli"), &[("sort", "titolo")]),
        ["books"] => {
            let q: String = text::collapse(r.q("q")).chars().take(200).collect();
            books(&format!("/opds/books?q={}", url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>()), &q, &[("q", &q), ("sort", "titolo")])
        }
        [at] => {
            let g = ways().find(|g| g.at == *at).ok_or_else(home::gone)?;
            let l = rows(&c, &format!("SELECT DISTINCT x.id, x.{0} AS nome FROM {1} WHERE l.deleted_at IS NULL AND {HAS} ORDER BY in_ordine(x.{0}), x.id LIMIT ? OFFSET ?", g.called, g.from), &[Sql::Integer(PER + 1), Sql::Integer((page - 1) * PER)])?;
            let inside: String = l.iter().take(PER as usize).map(|v| door(&format!("/opds/{at}/{}", v["id"]), v["nome"].as_str().unwrap_or(""), BOOKS)).collect();
            let here = format!("/opds/{at}");
            Ok(feed(&w, &here, &w.say(g.name), FOLDER, (l.len() as i64 > PER).then(|| format!("{here}?page={}", page + 1)), &inside))
        }
        [at, id] => {
            let (g, id) = (ways().find(|g| g.at == *at).ok_or_else(home::gone)?, num(id)?);
            let table = g.from.split(' ').next().unwrap_or("");
            let v = rows(&c, &format!("SELECT {} AS nome FROM {table} WHERE id = ?", g.called), &[Sql::Integer(id)])?.pop().ok_or_else(home::gone)?;
            books(&format!("/opds/{at}/{id}"), v["nome"].as_str().unwrap_or(""), &[(g.filter, &id.to_string()), ("sort", g.sort)])
        }
        _ => Err(home::gone()),
    }
}
