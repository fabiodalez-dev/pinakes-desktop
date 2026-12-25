//! Reading a digital book inside the program: its chapters made harmless, its pages, its contents, the search, and
//! where one is. What a book holds comes from anywhere: of its pages only words, pictures of its own and a few measures
//! of style are kept, never a script, an address, or a way out of the frame it is shown in.
use crate::{catalog::{self, rows}, diary, digital::{self, gone}, ebook::{self, Epub, Pack}, markup::{self, El, Node}, news, pdf, readers, routes::tx, text, App, Error, Reply, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Mutex, time::SystemTime};

/// How many places a search shows, and how much of a book it reads to find them.
const FOUND: usize = 200;
const SEARCHED: u64 = 64 << 20;

pub fn locked() -> Error { Error::new(422, "Protetto da DRM: si apre solo con il programma del venditore.") }

/// A file of a book, or an issue of the news: those have a number below zero.
fn one(c: &Connection, id: i64) -> Res<Value> { if id < 0 { news::one(c, -id) } else { digital::one(c, id) } }
fn there(app: &App, f: &Value) -> Res<PathBuf> { if f["id"].as_i64().is_some_and(|n| n < 0) { news::there(app, f) } else { digital::there(app, f) } }

// ---- a page made harmless --------------------------------------------------------

pub const KEEP: &[&str] = &["a", "abbr", "article", "aside", "b", "bdi", "bdo", "big", "blockquote", "br", "caption", "center", "cite", "code", "col", "colgroup", "dd", "del", "dfn", "div", "dl", "dt", "em", "figcaption", "figure", "footer", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "i", "img", "ins", "kbd", "li", "main", "mark", "ol", "p", "pre", "q", "rp", "rt", "ruby", "s", "samp", "section", "small", "span", "strong", "sub", "sup", "table", "tbody", "td", "tfoot", "th", "thead", "tr", "u", "ul", "var", "wbr"];
/// These go with all they hold; of any other the words stay.
pub const DROP: &[&str] = &["script", "style", "iframe", "frame", "frameset", "object", "embed", "applet", "video", "audio", "source", "track", "canvas", "template", "noscript", "head", "title", "select", "textarea", "button", "input", "option", "link", "meta", "base"];

/// What a chapter becomes, and where its links lead: `{parte, ancora}` inside the book, `{fuori}` elsewhere.
struct Page<'a> { base: &'a str, at: &'a HashMap<String, usize>, links: Vec<Value> }
impl Page<'_> {
    fn clean(&mut self, from: &El, to: &mut El) {
        for k in &from.kids {
            let e = match k { Node::Text(t) => { to.kids.push(Node::Text(t.clone())); continue } Node::Raw(_) => continue, Node::El(e) => e };
            let n = markup::local(&e.name).to_ascii_lowercase();
            if DROP.contains(&n.as_str()) { continue; }
            // a drawing is often only the frame of a cover
            if n == "svg" { for i in e.all("image") { if let Some(p) = i.attr("href") { self.picture(p, i.attr("title").unwrap_or(""), to); } } continue; }
            if n == "img" { self.picture(e.attr("src").unwrap_or(""), e.attr("alt").unwrap_or(""), to); continue; }
            if !KEEP.contains(&n.as_str()) { self.clean(e, to); continue; }
            let mut o = El::new(&n);
            if let Some(i) = e.attrs.iter().find(|a| a.0 == "id").or(e.attrs.iter().find(|a| a.0 == "name" && n == "a")) { o.put("id", &mark(&i.1)); }
            for (k, v) in &e.attrs {
                match k.as_str() {
                    "class" | "lang" | "dir" | "title" => o.put(k, v),
                    "xml:lang" => o.put("lang", v),
                    "colspan" | "rowspan" | "start" | "value" if v.parse::<u16>().is_ok() => o.put(k, v),
                    "style" => { let s = rules(v); if !s.is_empty() { o.put("style", &s); } }
                    _ => {}
                }
            }
            self.clean(e, &mut o);
            // a link becomes a box to tick: the page outside sees it without a script in here, and nothing goes anywhere by itself
            if n == "a" { if let Some(go) = e.attr("href").and_then(|h| self.leads(h)) {
                o.name = "label".into();
                o.put("class", "vai");
                o.kids.insert(0, Node::El(El::new("input").set("type", "checkbox").set("value", &self.links.len().to_string())));
                self.links.push(go);
            } }
            to.kids.push(Node::El(o));
        }
    }
    fn picture(&self, src: &str, alt: &str, to: &mut El) {
        let Some(p) = ebook::joined(self.base, src) else { return };
        // the page puts here the address of the place it runs in
        to.kids.push(Node::El(El::new("img").set("src", &format!("libro-dentro:{}", url::form_urlencoded::byte_serialize(p.as_bytes()).collect::<String>())).set("alt", alt)));
    }
    fn leads(&self, h: &str) -> Option<Value> {
        let h = h.trim();
        if h.starts_with("http://") || h.starts_with("https://") { return Some(json!({ "fuori": h.chars().take(2000).collect::<String>() })); }
        let (file, a) = h.split_once('#').unwrap_or((h, ""));
        let part = if file.is_empty() { self.at.get(self.base) } else { self.at.get(&ebook::joined(self.base, file)?) }?;
        Some(json!({ "parte": part, "ancora": if a.is_empty() { Value::Null } else { json!(mark(&ebook::url_plain(a))) } }))
    }
}
/// The names inside a book cannot be mistaken for those of the program.
fn mark(id: &str) -> String { format!("k-{id}") }

/// Of a style only what says how words stand on the page; nothing that moves, covers or calls.
fn rules(s: &str) -> String {
    const OK: &[&str] = &["text-align", "text-indent", "font-style", "font-weight", "font-variant", "text-transform", "text-decoration", "list-style-type", "vertical-align", "letter-spacing", "white-space", "border-collapse", "width", "max-width", "font-size", "float", "clear", "display"];
    s.split(';').filter_map(|d| d.split_once(':')).filter_map(|(k, v)| {
        let (k, v) = (k.trim().to_lowercase(), v.trim().to_lowercase());
        let plain = !v.is_empty() && v.len() < 80 && v.chars().all(|c| c.is_ascii_alphanumeric() || " .,%#+-!".contains(c));
        // a name that only begins well could close the sheet and open something else
        let good = OK.contains(&k.as_str()) || re!(r"\A((margin|padding)(-(top|right|bottom|left))?|border(-(top|right|bottom|left))?(-(width|style|color))?)\z").is_match(&k);
        // letters as large as somebody else's screen would not follow the size chosen here
        let sized = match k.as_str() { "font-size" | "width" | "max-width" => v.trim_end_matches("!important").trim().ends_with(['%']) || v.contains("em") || v.chars().all(|c| c.is_ascii_alphabetic() || c == '-'), "display" => ["none", "block", "inline", "inline-block", "table", "table-row", "table-cell", "list-item"].contains(&v.as_str()), _ => true };
        // nothing hangs out of the page
        let inside = !(k.starts_with("margin") && v.contains('-'));
        (plain && good && sized && inside).then(|| format!("{k}:{v}"))
    }).collect::<Vec<_>>().join(";")
}
/// A sheet of style, a rule at a time; the ones that hold others, or call for files, are left out.
fn sheet(s: &str, out: &mut String) {
    let s = re!(r"(?s)/\*.*?\*/").replace_all(s, "");
    let mut rest = &s[..];
    while let Some(i) = rest.find('{') {
        if out.len() > 300_000 { break; }
        let head = rest[..i].rsplit([';', '}']).next().unwrap_or("").trim();
        let (mut deep, mut end) = (0, rest.len());
        for (j, c) in rest[i..].char_indices() { match c { '{' => deep += 1, '}' => { deep -= 1; if deep == 0 { end = i + j; break; } } _ => {} } }
        let body = &rest[i + 1..end.max(i + 1)];
        rest = rest.get(end + 1..).unwrap_or("");
        if head.is_empty() || head.starts_with('@') || body.contains('{') || !head.chars().all(|c| c.is_alphanumeric() || " .,#:>*+~_-()\n\r\t".contains(c)) { continue; }
        let body = rules(body);
        if body.is_empty() { continue; }
        let who: Vec<String> = head.split(',').map(str::trim).filter(|x| !x.is_empty()).map(|x| if ["body", "html"].contains(&x) { ".libro".into() } else { format!(".libro {}", x.replace('#', "#k-")) }).collect();
        out.push_str(&format!("{}{{{body}}}\n", who.join(",")));
    }
}

pub fn spine(e: &Epub) -> HashMap<String, usize> { let mut m = HashMap::new(); for (n, i) in e.spine.iter().enumerate() { m.entry(e.parts[*i].path.clone()).or_insert(n); } m }
/// The chapter `n`, as it may be shown.
fn chapter(e: &mut Epub, at: &HashMap<String, usize>, n: usize, styled: bool) -> Res<(El, String, Vec<Value>)> {
    let path = e.parts[*e.spine.get(n).ok_or_else(gone)?].path.clone();
    // a chapter that is missing or broken does not close the others
    let doc = markup::parse(&e.pack.words(&path).unwrap_or_default(), true);
    Ok(made(e, at, &path, &doc, styled))
}
fn made(e: &mut Epub, at: &HashMap<String, usize>, path: &str, doc: &El, styled: bool) -> (El, String, Vec<Value>) {
    let mut css = String::new();
    if styled {
        for l in doc.all("link").into_iter().filter(|l| l.attr("rel").is_some_and(|r| r.eq_ignore_ascii_case("stylesheet"))).take(20) {
            if let Some(s) = l.attr("href").and_then(|h| ebook::joined(path, h)).and_then(|p| e.pack.words(&p).ok()) { sheet(&s, &mut css); }
        }
        for s in doc.all("style") { sheet(&s.inside(), &mut css); }
        // whatever got through, a sheet is not a page
        if css.contains('<') { css.clear(); }
    }
    let body = doc.find("body").unwrap_or(doc);
    let mut out = El::new("div").set("class", &format!("libro {}", body.attr("class").unwrap_or("")));
    let mut p = Page { base: path, at, links: vec![] };
    p.clean(body, &mut out);
    (out, css, p.links)
}
fn html(e: El) -> String { let mut o = El::default(); o.kids.push(Node::El(e)); o.inside() }

/// One entry of the contents: where it leads, and how deep it is. One that leads nowhere has no path.
pub struct Entry { pub title: String, pub path: String, pub anchor: String, pub deep: usize }
/// The contents a book gives of itself: the ones of EPUB 3, or the older ones. Nothing when it has none.
pub fn outline(e: &mut Epub) -> Vec<Entry> {
    fn add(v: &mut Vec<Entry>, base: &str, name: String, href: &str, deep: usize) {
        let (f, a) = href.split_once('#').unwrap_or((href, ""));
        let path = if f.is_empty() && !a.is_empty() { base.into() } else { ebook::joined(base, f).filter(|_| !f.is_empty()).unwrap_or_default() };
        if !name.is_empty() && v.len() < 5000 { v.push(Entry { title: name.chars().take(300).collect(), path, anchor: ebook::url_plain(a), deep }); }
    }
    fn list(l: &El, v: &mut Vec<Entry>, base: &str, deep: usize) {
        for li in l.els().filter(|x| x.is("li")) {
            if let Some(a) = li.els().find(|x| x.is("a")).or(li.find("a").filter(|_| li.find("ol").is_none())) { add(v, base, a.said(), a.attr("href").unwrap_or(""), deep); }
            else if let Some(s) = li.els().find(|x| x.is("span")) { add(v, base, s.said(), "", deep); }
            for ol in li.els().filter(|x| x.is("ol")) { list(ol, v, base, deep + 1); }
        }
    }
    fn points(p: &El, v: &mut Vec<Entry>, base: &str, deep: usize) {
        for n in p.els().filter(|x| x.is("navPoint")) {
            add(v, base, n.els().find(|x| x.is("navLabel")).map(El::said).unwrap_or_default(), n.els().find(|x| x.is("content")).and_then(|c| c.attr("src")).unwrap_or(""), deep);
            points(n, v, base, deep + 1);
        }
    }
    let mut v = vec![];
    if let Some(p) = e.parts.iter().find(|p| p.props.split_whitespace().any(|x| x == "nav")).map(|p| p.path.clone()) {
        if let Ok(s) = e.pack.words(&p) {
            let d = markup::parse(&s, true);
            let navs = d.all("nav");
            if let Some(ol) = navs.iter().find(|n| n.attr("type").is_some_and(|t| t.split_whitespace().any(|x| x == "toc"))).or(navs.first()).and_then(|n| n.find("ol")) { list(ol, &mut v, &p, 0); }
        }
    }
    if v.is_empty() {
        if let Some(p) = e.parts.iter().find(|p| p.mime == "application/x-dtbncx+xml").map(|p| p.path.clone()) {
            if let Ok(s) = e.pack.words(&p) { if let Some(m) = markup::parse(&s, false).find("navMap") { points(m, &mut v, &p, 0); } }
        }
    }
    v
}
fn contents(e: &mut Epub, at: &HashMap<String, usize>) -> Vec<Value> {
    outline(e).iter().filter_map(|x| Some(json!({ "titolo": x.title, "parte": at.get(&x.path)?, "ancora": if x.anchor.is_empty() { Value::Null } else { json!(mark(&x.anchor)) }, "livello": x.deep }))).collect()
}
/// A chapter as it would be read, for who is correcting it.
pub fn show(e: &mut Epub, path: &str) -> Res<Value> {
    if !e.parts.iter().any(|p| p.path == path) { return Err(gone()); }
    let (at, doc) = (spine(e), markup::parse(&e.pack.words(path)?, true));
    let (body, css, links) = made(e, &at, path, &doc, true);
    Ok(json!({ "html": html(body), "css": css, "vai": links }))
}
/// The letters of a chapter, as places in it are counted.
pub fn letters(e: &mut Epub, path: &str) -> Option<Vec<char>> {
    let (at, doc) = (spine(e), markup::parse(&e.pack.words(path).ok()?, true));
    Some(made(e, &at, path, &doc, false).0.text().chars().filter(|c| !blank(*c)).collect())
}

// ---- the pages of a PDF -----------------------------------------------------------

/// The last one opened stays at hand: its pages are asked for one after the other.
fn at_hand(path: &Path) -> Res<pdf::Bytes> {
    static LAST: Mutex<Option<(PathBuf, Option<SystemTime>, pdf::Bytes)>> = Mutex::new(None);
    let when = std::fs::metadata(path)?.modified().ok();
    let mut l = LAST.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((p, w, b)) = &*l { if p == path && *w == when { return Ok(b.clone()); } }
    let b = pdf::load(path)?;
    *l = Some((path.into(), when, b.clone()));
    Ok(b)
}
/// A file made to break its reader breaks only this page.
fn safely<T>(f: impl FnOnce() -> Res<T>) -> Res<T> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(Error::new(422, "Il file è illeggibile o danneggiato."))) }

// ---- what the page asks -------------------------------------------------------------

/// How a book is made: its chapters with their weight, or how many pages; and its contents.
fn book(app: &App, id: i64) -> Res<Value> {
    let (f, title, lang) = { let c = app.db(); let f = one(&c, id)?; if id < 0 { let t = f["titolo"].clone(); (f, t, Value::Null) } else { let b = catalog::get(&c, f["libro_id"].as_i64().unwrap_or(0))?; (f, b["titolo"].clone(), b["lingua"].clone()) } };
    let path = there(app, &f)?;
    let mut v = json!({ "id": id, "libro_id": f["libro_id"], "titolo": title, "lingua": lang, "nome": f["nome"], "formato": f["formato"], "indice": [] });
    match f["formato"].as_str().unwrap_or("") {
        "epub" => {
            let mut e = Epub::open(&path)?;
            if e.locked { return Err(locked()); }
            let at = spine(&e);
            v["indice"] = json!(contents(&mut e, &at));
            if let Some(l) = e.opf.find("language").map(El::said).filter(|l| re!(r"\A[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*\z").is_match(l)) { v["codice"] = json!(l); }
            let names: Vec<String> = e.spine.iter().map(|i| e.parts[*i].path.clone()).collect();
            v["parti"] = json!(names.iter().map(|n| e.pack.size(n).max(1)).collect::<Vec<_>>());
        }
        "cbz" => v["pagine"] = json!(Pack::open(&path)?.pictures().len()),
        "pdf" => { let b = at_hand(&path)?; v["pagine"] = json!(safely(|| pdf::pages(&b))?); }
        _ => return Err(Error::new(422, "Questo formato non si legge nel programma: aprilo con un altro programma o convertilo in EPUB.")),
    }
    Ok(v)
}

/// Words with nothing between them but one space, each letter with its place among the letters of the page.
/// `spaces`: whether the spaces count too, as in the words of a PDF.
fn flat(s: &str, spaces: bool) -> Vec<(char, char, usize)> {
    let (mut v, mut n): (Vec<(char, char, usize)>, usize) = (vec![], 0);
    for c in s.chars() {
        if blank(c) { if v.last().is_some_and(|l| l.0 != ' ') { v.push((' ', ' ', n)); }
            if spaces { n += 1; }
            continue;
        }
        v.push((text::fold(c.encode_utf8(&mut [0; 4])).chars().next().unwrap_or(c), c, n));
        n += 1;
    }
    v
}
/// The same letters the page leaves out when it counts.
pub fn blank(c: char) -> bool { c.is_whitespace() || c == '\u{feff}' }
fn seek(v: &[(char, char, usize)], want: &[char], mut hit: impl FnMut(Value) -> bool) -> bool {
    let mut i = 0;
    while i + want.len() <= v.len() {
        if v[i].0 != want[0] || !v[i..].iter().zip(want).all(|(a, b)| a.0 == *b) { i += 1; continue; }
        let end = i + want.len();
        let say = |a: usize, z: usize| v[a..z].iter().map(|x| x.1).collect::<String>();
        if !hit(json!({ "da": v[i].2, "a": v[end - 1].2 + 1, "prima": say(i.saturating_sub(40), i), "trovato": say(i, end), "dopo": say(end, (end + 60).min(v.len())) })) { return false; }
        i = end;
    }
    true
}
fn find(app: &App, id: i64, q: &str) -> Res<Value> {
    let want: Vec<char> = flat(q, false).iter().map(|x| x.0).collect();
    let want: Vec<char> = { let mut w = want; while w.last() == Some(&' ') { w.pop(); } w.truncate(200); w };
    if want.len() < 2 { return Err(Error::new(422, "Scrivi almeno due lettere.").with(json!({ "field": "q" }))); }
    let f = one(&app.db(), id)?;
    let path = there(app, &f)?;
    let (mut out, mut cut) = (vec![], false);
    match f["formato"].as_str() {
        Some("epub") => {
            let mut e = Epub::open(&path)?;
            if e.locked { return Err(locked()); }
            let at = spine(&e);
            let from = e.pack.spent;
            for n in 0..e.spine.len() {
                let path = e.parts[e.spine[n]].path.clone();
                // what counts is what had to be opened, before it is taken apart: a chapter can be all but words
                let left = SEARCHED.saturating_sub(e.pack.spent - from);
                let s = e.pack.get(&path, ebook::WORDS.min(left)).unwrap_or_default();
                if e.pack.spent - from > SEARCHED { cut = true; break; }
                let s = made(&mut e, &at, &path, &markup::parse(&markup::decode(&s), true), false).0.text();
                if !seek(&flat(&s, false), &want, |mut x| { x["parte"] = json!(n); out.push(x); out.len() < FOUND }) { break; }
            }
        }
        Some("pdf") => { let b = at_hand(&path)?; safely(|| pdf::each(&b, |n, w| seek(&flat(&w.text, true), &want, |mut x| { x["parte"] = json!(n); out.push(x); out.len() < FOUND })))?; }
        _ => {}
    }
    Ok(json!({ "items": out, "altri": cut || out.len() >= FOUND }))
}

fn asset(app: &App, id: i64, name: &str) -> Res<Reply> {
    let f = one(&app.db(), id)?;
    let mut e = Epub::open(&there(app, &f)?)?;
    let b = e.pack.get(name, ebook::PICTURE)?;
    // by what it is, not by what the book says; a drawing cannot run anything inside an <img>
    let mime = match crate::scrape::image_kind(&b) { Some((_, m)) => m, None if name.to_lowercase().ends_with(".svg") => "image/svg+xml", None => return Err(gone()) };
    Ok(Reply::File { name: name.rsplit('/').next().unwrap_or("figura").into(), mime: mime.into(), bytes: b })
}
fn page(app: &App, id: i64, n: usize, wide: u32) -> Res<Reply> {
    let f = one(&app.db(), id)?;
    let path = there(app, &f)?;
    if f["formato"] == "pdf" { let b = at_hand(&path)?; return Ok(Reply::File { name: format!("{}.png", n + 1), mime: "image/png".into(), bytes: safely(|| pdf::page(&b, n, wide))? }); }
    let mut z = Pack::open(&path)?;
    let name = z.pictures().get(n).cloned().ok_or_else(gone)?;
    let b = z.get(&name, ebook::PICTURE)?;
    let (ext, mime) = crate::scrape::image_kind(&b).ok_or_else(|| Error::new(422, "Il file è illeggibile o danneggiato."))?;
    Ok(Reply::File { name: format!("{}.{ext}", n + 1), mime: mime.into(), bytes: b })
}

// ---- where one is ------------------------------------------------------------------

/// A place inside a book: the chapter or the page, and the letters from and to. Only numbers go in.
fn point(v: &Value) -> Value {
    let mut m = Map::new();
    for k in ["parte", "da", "a", "secondo"] { if let Some(n) = v[k].as_f64().filter(|n| (0.0..1e9).contains(n)) { m.insert(k.into(), json!(n as i64)); } }
    Value::Object(m)
}
/// Writes where the person of now got to: beside the file for who keeps the library, on their own for the others.
fn settle(c: &Connection, id: i64, what: &str, v: &[&dyn rusqlite::ToSql]) -> Res<()> {
    let at = match readers::id() {
        None => format!("main.digitali SET {what} WHERE id = {id}"),
        Some(p) => { c.execute("INSERT OR IGNORE INTO digitali_lettori (digitale_id, lettore_id) VALUES (?, ?)", [id, p])?; format!("digitali_lettori SET {what} WHERE digitale_id = {id} AND lettore_id = {p}") }
    };
    c.execute(&format!("UPDATE {at}"), v)?;
    Ok(())
}
/// Remembers where one is, counts the minutes and moves the bookmark of the diary. `secondi` are those spent since the last time.
pub fn arrive(c: &Connection, f: &Value, b: &Value) -> Res<Value> {
    let (id, book) = (f["id"].as_i64().unwrap_or(0), f["libro_id"].as_i64().unwrap_or(0));
    let part = b["fatto"].as_f64().filter(|x| x.is_finite()).unwrap_or(0.0).clamp(0.0, 1.0);
    let at = point(&b["punto"]);
    // the news are not in the diary
    if id < 0 { news::arrive(c, -id, &at, part)?; return Ok(json!({})); }
    let heard = ebook::heard(f["formato"].as_str().unwrap_or(""));
    // some files do not say how long they last: who plays them knows
    if heard && f["durata"].is_null() { if let Some(n) = b["durata"].as_f64().filter(|n| (1.0..1e7).contains(n)) { c.execute("UPDATE main.digitali SET durata = ? WHERE id = ?", params![n.round() as i64, id])?; } }
    // a page left open does not read by itself: a beat is never longer than two minutes
    let timer = crate::reading::counts(c, book)?;
    // while the timer goes the minutes are its own
    let secs = if timer { 0 } else { b["secondi"].as_i64().unwrap_or(0).clamp(0, 120) };
    let (item, today) = (catalog::get(c, book)?, catalog::today());
    let mut say = json!({});
    let (mut all, mut sitting) = (secs, None);
    if item["is_desiderata"] != 1 {
        // the same sitting goes on for the whole day, unless somebody took it away
        let old = f["seduta_id"].as_i64().map(|s| rows(c, "SELECT id, minuti FROM sedute WHERE id = ? AND giorno = ?", &[Sql::Integer(s), Sql::Text(today.clone())])).transpose()?.and_then(|mut v| v.pop());
        let same = old.is_some() || f["seduta_id"].is_null() && f["letto_il"].as_str().is_some_and(|d| d.starts_with(&today));
        if same { all += f["secondi"].as_i64().unwrap_or(0); }
        sitting = old.as_ref().and_then(|o| o["id"].as_i64());
        let (now, was) = (all / 60, if same { f["secondi"].as_i64().unwrap_or(0) / 60 } else { 0 });
        match sitting {
            // the minutes somebody corrected by hand are not written over
            Some(s) if now > was => { c.execute("UPDATE main.sedute SET minuti = min(1440, coalesce(minuti, 0) + ?) WHERE id = ?", params![now - was, s])?; }
            None if now > 0 => { c.execute("INSERT INTO main.sedute (libro_id, giorno, minuti, lettore_id) VALUES (?, ?, ?, ?)", params![book, today, now.min(1440), readers::id()])?; sitting = Some(c.last_insert_rowid()); }
            _ => {}
        }
        // opening a book is not reading it: it begins after a minute, or when it had already begun
        let state = item["stato_lettura"].as_str().unwrap_or("");
        if state == "in_lettura" || state == "da_leggere" && (timer || all >= 60) { if let Some(m) = if heard { listened(c, &item, f, &at, secs)? } else { bookmark(&item, f, &at, part) } { say["segnalibro"] = m["pagina_corrente"].clone(); say["in"] = m.get("avanzamento_in").cloned().unwrap_or(item["avanzamento_in"].clone()); catalog::save(c, Some(book), &Value::Object(m))?; } }
    }
    settle(c, id, "punto = ?, fatto = ?, letto_il = ?, secondi = ?, seduta_id = ?", params![at.to_string(), part, now(), all, sitting])?;
    Ok(say)
}
/// How far one got on a reader. The place, when the chapter it names is in the book. Who had finished stays so.
pub fn reported(c: &Connection, f: &Value, part: f64, ended: bool, place: Option<Value>, when: &str) -> Res<()> {
    let (item, book) = (catalog::get(c, f["libro_id"].as_i64().unwrap_or(0))?, f["libro_id"].as_i64());
    // near the end is not the end, until the reader says so
    let part = if ended { 1.0 } else { part.clamp(0.0, 0.99) };
    if item["is_desiderata"] != 1 && ["da_leggere", "in_lettura"].contains(&item["stato_lettura"].as_str().unwrap_or("")) {
        let mut f = f.clone();
        f["fatto"] = json!(part);
        if let Some(m) = bookmark(&item, &f, &json!({}), part) { catalog::save(c, book, &Value::Object(m))?; }
    }
    settle(c, f["id"].as_i64().unwrap_or(0), "punto = coalesce(?, punto), fatto = ?, letto_il = ?", params![place.map(|p| p.to_string()), part, when])?;
    Ok(())
}
/// The place so far inside the chapter another program calls by its file.
pub fn place(app: &App, f: &Value, file: &str, part: f64) -> Option<Value> {
    let mut e = Epub::open(&there(app, f).ok()?).ok()?;
    let name = ebook::url_plain(file.split('#').next()?);
    let mut good = (0..e.spine.len()).filter(|n| { let p = &e.parts[e.spine[*n]].path; *p == name || p.ends_with(&format!("/{name}")) || name.ends_with(&format!("/{p}")) });
    // two by the same name say nothing
    let (n, None) = (good.next()?, good.next()) else { return None };
    drop(good);
    let path = e.parts[e.spine[n]].path.clone();
    let at = (letters(&mut e, &path)?.len() as f64 * part.clamp(0.0, 1.0)) as i64;
    Some(json!({ "parte": n, "da": at, "a": at }))
}
/// The day comes first: the last file listened to is the one with the latest moment.
fn now() -> String { chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string() }
/// As `bookmark`, for what is heard: a recording in more files is one recording.
fn listened(c: &Connection, item: &Value, f: &Value, at: &Value, secs: i64) -> Res<Option<Map<String, Value>>> {
    let second = at["secondo"].as_i64().unwrap_or(0);
    let (here, all) = digital::whole_of(c, f, second)?;
    if all == 0 { return Ok(None); }
    let part = (here as f64 / all as f64).min(1.0);
    // the end counts when one got there by listening, at most three times as fast
    let was = f["punto"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).and_then(|p| p["secondo"].as_i64()).unwrap_or(0);
    let mut f = f.clone();
    f["fatto"] = json!(if second - was <= secs * 3 + 30 { 1.0 } else { 0.0 });
    let mut m = bookmark(item, &f, &json!({ "secondo": here }), part);
    if let Some(m) = &mut m { if item["avanzamento_in"] == "minuti" { if let (Some(n), Some(d)) = (m.get("pagina_corrente").and_then(Value::as_i64), item["durata_minuti"].as_i64()) { m.insert("pagina_corrente".into(), json!(n.min(d))); } } }
    Ok(m)
}
/// The bookmark in the unit its reader chose; None when it is already there.
fn bookmark(item: &Value, f: &Value, at: &Value, part: f64) -> Option<Map<String, Value>> {
    let n = |k: &str| item[k].as_i64().filter(|n| *n > 0);
    let mut m = Map::new();
    let share = |all: i64| (part * all as f64).round() as i64;
    let to = match item["avanzamento_in"].as_str().unwrap_or("pagine") {
        "percento" => share(100),
        "minuti" => at["secondo"].as_i64().map(|s| s / 60).or(n("durata_minuti").map(share))?,
        // with no pages to count, how much of it is the only thing to say
        _ => match n("numero_pagine") {
            Some(all) if f["formato"] == "pdf" || f["formato"] == "cbz" => (at["parte"].as_i64().unwrap_or(0) + 1).min(all),
            Some(all) => share(all).max(1),
            None if item["pagina_corrente"].is_null() => { m.insert("avanzamento_in".into(), json!("percento")); share(100) }
            None => return None,
        },
    };
    let all = match item["avanzamento_in"].as_str() { _ if m.contains_key("avanzamento_in") => Some(100), Some("percento") => Some(100), Some("minuti") => n("durata_minuti"), _ => n("numero_pagine") };
    // whoever jumps to the end has not read it: one gets there from a little before
    if part >= 0.995 && f["fatto"].as_f64().is_some_and(|x| x >= 0.9) {
        m.insert("stato_lettura".into(), json!("letto"));
        m.insert("date_read".into(), json!(catalog::today()));
        m.insert("pagina_corrente".into(), json!(all.unwrap_or(to)));
        return Some(m);
    }
    if item["stato_lettura"] == "da_leggere" { m.insert("stato_lettura".into(), json!("in_lettura")); m.insert("date_started".into(), json!(catalog::today())); } else if item["pagina_corrente"] == to { return None; }
    m.insert("pagina_corrente".into(), json!(to));
    Some(m)
}

// ---- marks and highlights --------------------------------------------------------------

const COLOURS: [&str; 4] = ["giallo", "verde", "azzurro", "rosa"];
fn marks(c: &Connection, id: i64) -> Res<Vec<Value>> {
    // the words are those of the diary, where they may have been corrected
    Ok(rows(c, "SELECT s.id, s.tipo, s.punto, coalesce(a.testo, s.testo) AS testo, s.colore, n.testo AS nota, s.quando, s.appunto_id FROM segni s LEFT JOIN appunti a ON a.id = s.appunto_id LEFT JOIN appunti n ON n.id = s.nota_id WHERE s.digitale_id = ? ORDER BY json_extract(s.punto, '$.parte'), json_extract(s.punto, '$.da'), json_extract(s.punto, '$.secondo'), s.id", &[Sql::Integer(id)])?
        .into_iter().map(|mut m| { m["punto"] = serde_json::from_str(m["punto"].as_str().unwrap_or("")).unwrap_or(Value::Null); m }).collect())
}
fn colour(b: &Value) -> Res<&str> { match b["colore"].as_str() { None => Ok(COLOURS[0]), Some(k) if COLOURS.contains(&k) => Ok(k), _ => Err(Error::new(422, "Valore non valido.").with(json!({ "field": "colore" }))) } }
/// Marks a place, or highlights words: those become a quotation of the diary, and what is written about them a note beside it.
fn put(c: &Connection, f: &Value, b: &Value) -> Res<i64> {
    let (id, book, at) = (f["id"].as_i64().unwrap_or(0), f["libro_id"].as_i64(), point(&b["punto"]));
    if c.query_row("SELECT count(*) FROM segni WHERE digitale_id = ?", [id], |r| r.get::<_, i64>(0))? >= 5000 { return Err(Error::new(409, "Numero massimo di segni per file raggiunto.")); }
    let words: String = b["testo"].as_str().map(text::trim).unwrap_or("").chars().take(10_000).collect();
    if b["tipo"] == "segnalibro" { c.execute("INSERT INTO main.segni (digitale_id, tipo, punto, testo, lettore_id) VALUES (?, 'segnalibro', ?, ?, ?)", params![id, at.to_string(), words, readers::id()])?; return Ok(c.last_insert_rowid()); }
    if words.is_empty() || !at["da"].is_i64() || at["a"].as_i64() <= at["da"].as_i64() { return Err(Error::new(422, "Seleziona il testo da evidenziare.")); }
    let page = if f["formato"] == "pdf" { json!((at["parte"].as_i64().unwrap_or(0) + 1).to_string()) } else { Value::Null };
    let quote = diary::note(c, book, None, &json!({ "testo": words, "pagina": page, "citazione": 1 }))?;
    c.execute("UPDATE main.appunti SET da_file = 1 WHERE id = ?", [quote])?;
    c.execute("INSERT INTO main.segni (digitale_id, appunto_id, tipo, punto, testo, colore, lettore_id) VALUES (?, ?, 'evidenza', ?, ?, ?, ?)", params![id, quote, at.to_string(), words, colour(b)?, readers::id()])?;
    let m = c.last_insert_rowid();
    if b["nota"].is_string() { note(c, m, b)?; }
    Ok(m)
}
fn note(c: &Connection, m: i64, b: &Value) -> Res<()> {
    let (old, quote, book, page): (Option<i64>, Option<i64>, i64, Option<String>) = c.query_row("SELECT s.nota_id, s.appunto_id, d.libro_id, a.pagina FROM segni s JOIN digitali d ON d.id = s.digitale_id LEFT JOIN appunti a ON a.id = s.appunto_id WHERE s.id = ?", [m], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    if quote.is_none() { return Err(gone()); }
    match (old, text::trim(b["nota"].as_str().unwrap_or(""))) {
        (Some(n), "") => diary::drop_row(c, "appunti", n)?,
        (None, "") => {}
        (Some(n), s) => { diary::note(c, None, Some(n), &json!({ "testo": s }))?; }
        (None, s) => { let n = diary::note(c, Some(book), None, &json!({ "testo": s, "pagina": page }))?; c.execute("UPDATE main.appunti SET da_file = 1 WHERE id = ?", [n])?; c.execute("UPDATE main.segni SET nota_id = ? WHERE id = ?", [n, m])?; }
    }
    Ok(())
}
fn drop_mark(c: &Connection, m: i64) -> Res<()> {
    for (n,) in c.prepare("SELECT appunto_id FROM segni WHERE id = ?1 AND appunto_id IS NOT NULL UNION SELECT nota_id FROM segni WHERE id = ?1 AND nota_id IS NOT NULL")?.query_map([m], |r| Ok((r.get::<_, i64>(0)?,)))?.collect::<Result<Vec<_>, _>>()? { diary::drop_row(c, "appunti", n)?; }
    c.execute("DELETE FROM main.segni WHERE id = ?", [m])?;
    Ok(())
}

pub fn route(app: &App, m: &str, id: i64, p: &[&str], r: &Req) -> Res<Reply> {
    let ok = |v: Value| Ok(Reply::Json(200, v));
    let num = |s: &str| s.parse::<usize>().map_err(|_| gone());
    match (m, p) {
        ("GET", ["book"]) => ok(book(app, id)?),
        ("GET", ["part", n]) => {
            let f = one(&app.db(), id)?;
            if f["formato"] != "epub" { return Err(gone()); }
            let mut e = Epub::open(&there(app, &f)?)?;
            if e.locked { return Err(locked()); }
            let at = spine(&e);
            let (body, css, links) = chapter(&mut e, &at, num(n)?, true)?;
            ok(json!({ "html": html(body), "css": css, "vai": links }))
        }
        ("GET", ["chapters"]) => {
            let f = one(&app.db(), id)?;
            let kind = f["formato"].as_str().unwrap_or("").to_string();
            if !ebook::heard(&kind) { return Err(gone()); }
            ok(json!({ "items": crate::audio::chapters(&there(app, &f)?, &kind)? }))
        }
        ("GET", ["asset"]) => asset(app, id, r.q("p")),
        ("GET", ["page", n]) => page(app, id, num(n)?, r.q("w").parse().unwrap_or(1200)),
        ("GET", ["words", n]) => {
            let f = one(&app.db(), id)?;
            if f["formato"] != "pdf" { return ok(json!({ "testo": "", "punti": [] })); }
            let (b, n) = (at_hand(&there(app, &f)?)?, num(n)?);
            let w = safely(|| pdf::words(&b, n))?;
            ok(json!({ "testo": w.text, "punti": w.at }))
        }
        ("GET", ["find"]) => ok(find(app, id, r.q("q"))?),
        // where one is and what was marked: never for who only looks from the network
        ("GET", ["marks"]) => { let c = app.db(); let f = one(&c, id)?; ok(json!({ "punto": f["punto"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()), "fatto": f["fatto"], "segni": marks(&c, id)? })) }
        ("PUT", ["place"]) => { let b = r.json()?; ok(tx(app, |c| arrive(c, &one(c, id)?, &b))?) }
        ("POST", ["marks"]) if id > 0 => { let b = r.json()?; let new = tx(app, |c| put(c, &one(c, id)?, &b))?; Ok(Reply::Json(201, json!({ "id": new, "segni": marks(&app.db(), id)? }))) }
        ("PUT" | "DELETE", ["marks", n]) => {
            let (n, b) = (num(n)? as i64, if m == "PUT" { r.json()? } else { Value::Null });
            tx(app, |c| {
                c.query_row("SELECT 1 FROM segni WHERE id = ? AND digitale_id = ?", [n, id], |_| Ok(())).map_err(|_| gone())?;
                if m == "DELETE" { return drop_mark(c, n); }
                if b["colore"].is_string() { c.execute("UPDATE main.segni SET colore = ? WHERE id = ?", params![colour(&b)?, n])?; }
                if b["nota"].is_string() { note(c, n, &b)?; }
                Ok(())
            })?;
            ok(json!({ "segni": marks(&app.db(), id)? }))
        }
        _ => Err(gone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_style_only_says_how_words_stand() {
        let mut o = String::new();
        sheet("@import url(http://x/a.css); body{margin:1em;background:url(http://x)} p.a, #x > b {text-align:center;position:fixed;color:red;behavior:url(a)} @media print{p{display:none}} a[href]{float:left} </style><script>{text-align:left} i{width:300px;font-size:2em;margin:-9em}", &mut o);
        assert_eq!(o, ".libro{margin:1em}\n.libro p.a,.libro #k-x > b{text-align:center}\n.libro i{font-size:2em}\n");
    }
    #[test]
    fn letters_are_found_where_they_are() {
        let v = flat("Un  pèzzo\n di\u{a0}LEGNO", false);
        let mut at = vec![];
        seek(&v, &"pezzo di legno".chars().collect::<Vec<_>>(), |x| { at.push((x["da"].clone(), x["a"].clone(), x["trovato"].clone())); true });
        assert_eq!(at, [(json!(2), json!(14), json!("pèzzo di LEGNO"))]);
    }
}
