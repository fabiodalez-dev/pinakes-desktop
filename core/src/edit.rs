//! Correcting an EPUB: the words, the style and the contents, seen before they are written and looked over for what no longer
//! holds together. What is written is a new file, by the same way as its description: the original stays.
use crate::{catalog::rows, digital::{self, gone}, ebook::{self, Epub}, markup::{self, El, Node}, reader::{self, Entry}, rewrite, routes::tx, App, Error, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// How much of a book is read to look it over, and how much is said about it.
const READ: u64 = 64 << 20;
const SAID: usize = 200;

fn open(app: &App, id: i64) -> Res<(Value, Epub)> {
    let f = digital::one(&app.db(), id)?;
    if f["formato"] != "epub" { return Err(Error::new(422, "Solo gli EPUB possono essere modificati.")); }
    let e = Epub::open(&digital::there(app, &f)?)?;
    if e.locked { return Err(reader::locked()); }
    Ok((f, e))
}
/// The words of a book somebody may change: its chapters in their order, then the pages out of it, then the styles.
fn texts(e: &Epub) -> Vec<(String, &'static str)> {
    let (mut seen, there) = (HashSet::new(), e.pack.names.iter().collect::<HashSet<_>>());
    let page = |m: &str| ["application/xhtml+xml", "text/html"].contains(&m);
    e.spine.iter().map(|i| &e.parts[*i]).chain(e.parts.iter().filter(|p| page(&p.mime))).filter(|p| page(&p.mime)).map(|p| (p, "testo")).chain(e.parts.iter().filter(|p| p.mime == "text/css").map(|p| (p, "stile")))
        .filter(|(p, _)| there.contains(&p.path) && seen.insert(p.path.clone())).map(|(p, k)| (p.path.clone(), k)).collect()
}
/// Puts what somebody wrote in the place of what the file has, without writing anything.
fn lay(e: &mut Epub, b: &Value) -> Res<()> {
    let may: HashSet<String> = texts(e).into_iter().map(|x| x.0).collect();
    for (p, s) in b["parti"].as_object().into_iter().flatten() {
        let s = s.as_str().filter(|_| may.contains(p)).ok_or_else(gone)?;
        if s.len() as u64 > ebook::WORDS { return Err(Error::new(413, "Il file è troppo grande.")); }
        // it is written in UTF-8, whatever it was before
        let s = re!(r#"\A(\s*<\?xml[^>]*?encoding\s*=\s*)["'][^"']*["']"#).replace(s, "$1\"UTF-8\"");
        let s = re!(r#"\A\s*@charset\s+"[^"]*""#).replace(&s, "@charset \"UTF-8\"");
        e.pack.over.insert(p.clone(), s.into_owned().into_bytes());
    }
    if let Some(l) = b["indice"].as_array() { write_contents(e, l)?; }
    Ok(())
}

// ---- the contents ---------------------------------------------------------------

/// The way from one file of a book to another, as it is written in a link.
fn leads(from: &str, to: &str, anchor: &str) -> String {
    let dir: Vec<&str> = from.rsplit_once('/').map_or(vec![], |d| d.0.split('/').collect());
    let way: Vec<&str> = to.split('/').collect();
    let same = dir.iter().zip(&way[..way.len() - 1]).take_while(|(a, b)| a == b).count();
    let safe = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/._-~!$&'()*+,;=:@".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    let p = safe(&["../".repeat(dir.len() - same), way[same..].join("/")].concat());
    let p = if to == from { String::new() } else { p };
    if anchor.is_empty() { p } else { format!("{p}#{}", safe(anchor)) }
}
/// Entries one inside the other, by how deep they are. `one` makes one of them out of what is inside it.
fn tree<'a>(l: &'a [Entry], one: &mut impl FnMut(&'a Entry, Vec<El>) -> El) -> Vec<El> {
    let (mut v, mut i) = (vec![], 0);
    while i < l.len() {
        let end = l[i + 1..].iter().position(|x| x.deep <= l[i].deep).map_or(l.len(), |n| i + 1 + n);
        let inside = tree(&l[i + 1..end], one);
        v.push(one(&l[i], inside));
        i = end;
    }
    v
}
fn write_contents(e: &mut Epub, l: &[Value]) -> Res<()> {
    let bad = || Error::new(422, "Valore non valido.");
    if l.len() > 5000 { return Err(bad()); }
    let mut last = 0;
    let list: Vec<Entry> = l.iter().map(|x| {
        let title = crate::text::collapse(x["titolo"].as_str().unwrap_or("")).chars().take(300).collect::<String>();
        let path = x["percorso"].as_str().unwrap_or("").to_string();
        if title.is_empty() || !path.is_empty() && !e.parts.iter().any(|p| p.path == path) { return Err(bad().with(json!({ "field": "indice" }))); }
        // one step deeper at a time, and never so deep that the page cannot show it
        let deep = (x["livello"].as_u64().unwrap_or(0) as usize).min(if last == 0 && x == &l[0] { 0 } else { last + 1 }).min(20);
        last = deep;
        Ok(Entry { title, path, anchor: x["ancora"].as_str().unwrap_or("").chars().take(300).collect(), deep })
    }).collect::<Res<_>>()?;
    let mut done = false;
    if let Some(p) = e.parts.iter().find(|p| p.props.split_whitespace().any(|x| x == "nav")).map(|p| p.path.clone()) {
        let mut d = rewrite::whole(&e.pack.words(&p)?, false)?;
        fn toc(e: &mut El) -> Option<&mut El> {
            for x in e.els_mut() {
                if x.is("nav") && x.attr("type").is_some_and(|t| t.split_whitespace().any(|x| x == "toc")) { return Some(x); }
                if let Some(x) = toc(x) { return Some(x); }
            }
            None
        }
        let nav = toc(&mut d).ok_or_else(rewrite::old)?;
        let ol = |v: Vec<El>| { let mut o = El::new("ol"); o.kids = v.into_iter().map(Node::El).collect(); Node::El(o) };
        let v = tree(&list, &mut |x, inside| {
            let mut li = El::new("li");
            li.kids.push(Node::El(if x.path.is_empty() { El::with("span", &x.title) } else { El::with("a", &x.title).set("href", &leads(&p, &x.path, &x.anchor)) }));
            if !inside.is_empty() { li.kids.push(ol(inside)); }
            li
        });
        let at = nav.kids.iter().position(|k| matches!(k, Node::El(e) if e.is("ol"))).unwrap_or(nav.kids.len());
        nav.kids.retain(|k| !matches!(k, Node::El(e) if e.is("ol")));
        nav.kids.insert(at, ol(v));
        e.pack.over.insert(p, rewrite::written(&d));
        done = true;
    }
    if let Some(p) = e.parts.iter().find(|p| p.mime == "application/x-dtbncx+xml").map(|p| p.path.clone()) {
        let mut d = rewrite::whole(&e.pack.words(&p)?, false)?;
        let mut n = 0;
        // an entry without a place leads where the first one inside it does
        fn first(l: &El) -> String { l.find("content").and_then(|c| c.attr("src")).unwrap_or("").into() }
        let v = tree(&list, &mut |x, inside| {
            n += 1;
            let src = if x.path.is_empty() { inside.first().map(first).unwrap_or_default() } else { leads(&p, &x.path, &x.anchor) };
            let mut o = El::new("navPoint").set("id", &format!("pk-{n}"));
            let mut label = El::new("navLabel");
            label.kids.push(Node::El(El::with("text", &x.title)));
            o.kids = [label, El::new("content").set("src", &src)].into_iter().chain(inside).map(Node::El).collect();
            o
        });
        let map = d.find_mut("navMap").ok_or_else(rewrite::old)?;
        map.kids = v.into_iter().map(Node::El).collect();
        fn count(e: &mut El, n: &mut usize) { for x in e.els_mut().filter(|x| x.is("navPoint")) { *n += 1; x.put("playOrder", &n.to_string()); count(x, n); } }
        count(map, &mut 0);
        e.pack.over.insert(p, rewrite::written(&d));
        done = true;
    }
    if done { Ok(()) } else { Err(Error::new(422, "Questo EPUB non contiene un indice da modificare.")) }
}

// ---- looking it over --------------------------------------------------------------

/// Where a document stops being one, and what is wrong there. A reader that is strict shows nothing of it from there on.
fn broken(s: &str) -> Option<Value> {
    use quick_xml::events::Event;
    let s = s.trim_start_matches('\u{feff}');
    let line = |n: u64| s.as_bytes()[..(n as usize).min(s.len())].iter().filter(|b| **b == b'\n').count() + 1;
    let mut r = quick_xml::Reader::from_str(s);
    let (mut deep, mut typed) = (0, false);
    loop {
        let wrong = match r.read_event() {
            Err(_) => Some(("xml", String::new(), r.error_position())),
            Ok(Event::Start(e)) => { deep += 1; e.attributes().find_map(Result::err).map(|_| ("xml", String::new(), r.buffer_position())) }
            Ok(Event::Empty(e)) => e.attributes().find_map(Result::err).map(|_| ("xml", String::new(), r.buffer_position())),
            Ok(Event::End(_)) => { deep -= 1; None }
            Ok(Event::DocType(t)) => { let t = String::from_utf8_lossy(&t).into_owned(); typed = t.contains("PUBLIC") || t.contains("SYSTEM") || t.contains('['); None }
            // names such as &nbsp; are known only by the documents that say where they come from
            Ok(Event::GeneralRef(n)) => { let n = String::from_utf8_lossy(&n).into_owned(); (!typed && !n.starts_with('#') && !["amp", "lt", "gt", "quot", "apos"].contains(&n.as_str())).then(|| ("nome", format!("&{n};"), r.buffer_position())) }
            Ok(Event::Eof) => return (deep != 0).then(|| json!({ "cosa": "xml", "riga": line(s.len() as u64), "che": "" })),
            Ok(_) => None,
        };
        if let Some((what, name, at)) = wrong { return Some(json!({ "cosa": what, "riga": line(at), "che": name })); }
    }
}
/// What does not hold together in a book: each with the part it is in.
fn problems(e: &mut Epub) -> Vec<Value> {
    let from = e.pack.spent;
    let mut v: Vec<Value> = vec![];
    let mut say = |p: &str, what: &str, which: &str| if v.len() < SAID { v.push(json!({ "percorso": p, "cosa": what, "che": which })) };
    let there: HashSet<String> = e.pack.names.iter().cloned().collect();
    let item = Value::Object(ebook::opf_item(&e.opf));
    for k in ["titolo", "lingua"] { if item[k].as_str().is_none_or(str::is_empty) { say("", "dato", k); } }
    if e.spine.is_empty() { say("", "vuoto", ""); }
    for p in &e.parts { if !there.contains(&p.path) { say("", "assente", &p.path); } }
    let (mut ids, mut refs, mut wrong) = (HashMap::<String, HashSet<String>>::new(), Vec::<(String, String)>::new(), Vec::<Value>::new());
    let mut cut = false;
    for (p, kind) in texts(e) {
        let left = READ.saturating_sub(e.pack.spent - from).min(ebook::WORDS);
        let Ok(s) = e.pack.get(&p, left).map(|b| markup::decode(&b)) else { cut |= e.pack.spent - from >= READ; continue };
        if kind == "stile" {
            let s = re!(r"(?s)/\*.*?\*/").replace_all(&s, "");
            if s.matches('{').count() != s.matches('}').count() { say(&p, "graffe", ""); }
            continue;
        }
        if let Some(mut x) = broken(&s) { x["percorso"] = json!(p); wrong.push(x); }
        let d = markup::parse(&s, false);
        let mine = ids.entry(p.clone()).or_default();
        d.walk(&mut |x| {
            for (k, a) in &x.attrs {
                match markup::local(k) { "id" | "name" => { mine.insert(a.clone()); } "href" | "src" if refs.len() < 100_000 && !a.contains(':') && !a.starts_with("//") && !a.is_empty() => refs.push((p.clone(), a.clone())), _ => {} }
            }
        });
    }
    let mut told = HashSet::new();
    for (p, a) in &refs {
        let (f, anchor) = a.split_once('#').unwrap_or((a, ""));
        let to = if f.is_empty() { Some(p.clone()) } else { ebook::joined(p, f) };
        let Some(to) = to.filter(|t| there.contains(t)) else { if told.insert((p, a)) { say(p, "manca", a); } continue };
        // the anchors of a drawing or of a page not looked at are its own affair
        if !anchor.is_empty() && ids.get(&to).is_some_and(|i| !i.contains(&ebook::url_plain(anchor)) && !i.contains(anchor)) && told.insert((p, a)) { say(p, "ancora", a); }
    }
    for x in reader::outline(e) { if !x.path.is_empty() && !there.contains(&x.path) { say("", "indice", &x.title); } }
    if cut { say("", "troppo", ""); }
    wrong.truncate(SAID);
    wrong.extend(v);
    wrong
}

// ---- the page --------------------------------------------------------------------

fn told(f: &Value, e: &mut Epub) -> Value {
    let contents = reader::outline(e);
    let mut name: HashMap<&str, &str> = HashMap::new();
    for x in &contents { name.entry(&x.path).or_insert(&x.title); }
    let parts: Vec<Value> = texts(e).iter().map(|(p, k)| json!({ "percorso": p, "tipo": k, "titolo": name.get(p.as_str()), "capitolo": e.spine.iter().any(|i| e.parts[*i].path == *p) })).collect();
    let can = e.parts.iter().any(|p| p.props.split_whitespace().any(|x| x == "nav") || p.mime == "application/x-dtbncx+xml");
    json!({ "nome": f["nome"], "libro_id": f["libro_id"], "impronta": f["impronta"], "parti": parts, "con_indice": can, "indice": contents.iter().map(|x| json!({ "titolo": x.title, "percorso": x.path, "ancora": x.anchor, "livello": x.deep })).collect::<Vec<_>>(), "problemi": problems(e) })
}
/// Highlights are kept by where they are and by what they say: when the words before them change, they are looked for nearby.
fn follow(c: &Connection, id: i64, words: &HashMap<usize, Vec<char>>) -> Res<()> {
    const NEAR: usize = 20_000;
    for m in rows(c, "SELECT id, punto, testo FROM main.segni WHERE digitale_id = ? AND tipo = 'evidenza'", &[Sql::Integer(id)])? {
        let mut p: Value = serde_json::from_str(m["punto"].as_str().unwrap_or("")).unwrap_or_default();
        let (Some(now), Some(at)) = (p["parte"].as_u64().and_then(|n| words.get(&(n as usize))), p["da"].as_u64().map(|n| n as usize)) else { continue };
        let want: Vec<char> = m["testo"].as_str().unwrap_or("").chars().filter(|c| !reader::blank(*c)).collect();
        if want.is_empty() || want.len() > now.len() { continue; }
        let is = |i: usize| now[i..].starts_with(&want);
        let last = now.len() - want.len();
        let Some(new) = (0..=NEAR).flat_map(|d| [at.checked_sub(d), Some(at + d)]).flatten().filter(|i| *i <= last).find(|i| is(*i)) else { continue };
        if new == at { continue; }
        p["da"] = json!(new); p["a"] = json!(new + want.len());
        c.execute("UPDATE main.segni SET punto = ? WHERE id = ?", params![p.to_string(), m["id"].as_i64()])?;
    }
    Ok(())
}

/// The same for a file that has changed as a whole: every chapter is looked at again. The file is already in its place, so what goes wrong here is only noted.
pub fn realign(app: &App, id: i64) {
    let done = (|| {
        let (_, mut e) = open(app, id)?;
        let at = reader::spine(&e);
        let words = at.iter().filter_map(|(p, n)| Some((*n, reader::letters(&mut e, p)?))).collect();
        tx(app, |c| follow(c, id, &words))
    })();
    if let Err(e) = done { app.log(&format!("highlights not moved: {} {}", e.msg, e.data)); }
}

pub fn route(app: &App, m: &str, id: i64, what: &str, r: &Req) -> Res<Value> {
    let (f, mut e) = open(app, id)?;
    match (m, what, r.q("p")) {
        ("GET", "source", "") => Ok(told(&f, &mut e)),
        ("GET", "source", p) => { if !texts(&e).iter().any(|x| x.0 == p) { return Err(gone()); } Ok(json!({ "testo": e.pack.words(p)? })) }
        ("POST", "check", _) => { lay(&mut e, &r.json()?)?; Ok(json!({ "problemi": problems(&mut e) })) }
        ("POST", "preview", _) => { let b = r.json()?; lay(&mut e, &b)?; reader::show(&mut e, b["percorso"].as_str().unwrap_or("")) }
        ("POST", "source", _) => {
            let b = r.json()?;
            if b["impronta"] != f["impronta"] { return Err(Error::new(409, "Il file è stato modificato nel frattempo: riapri la pagina.")); }
            lay(&mut e, &b)?;
            // a page that does not hold is not written: a book reader would stop there
            for (p, k) in texts(&e) { if k == "testo" { if let Some(x) = e.pack.over.get(&p).and_then(|b| broken(&markup::decode(b))) { return Err(Error::new(422, "Il testo contiene un errore: correggilo prima di salvare.").with(json!({ "percorso": p, "problema": x }))); } } }
            let mut parts: Vec<(String, Vec<u8>)> = e.pack.over.clone().into_iter().collect();
            if parts.is_empty() { return Ok(told(&f, &mut e)); }
            if let Some(b) = rewrite::dated(&e) { parts.push((e.opf_path.clone(), b)); }
            let at = reader::spine(&e);
            let changed: Vec<String> = e.pack.over.keys().filter(|p| at.contains_key(*p)).cloned().collect();
            let words = changed.iter().filter_map(|p| Some((at[p], reader::letters(&mut e, p)?))).collect();
            rewrite::save(app, &f, &parts)?;
            tx(app, |c| follow(c, id, &words))?;
            let (f, mut e) = open(app, id)?;
            Ok(told(&f, &mut e))
        }
        _ => Err(gone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_link_is_written_from_where_it_is() {
        assert_eq!(leads("a/nav.xhtml", "a/testo/uno due.xhtml", "à"), "testo/uno%20due.xhtml#%C3%A0");
        assert_eq!(leads("a/b/toc.ncx", "a/c/x.xhtml", ""), "../c/x.xhtml");
        assert_eq!(leads("nav.xhtml", "x.xhtml", ""), "x.xhtml");
    }
    #[test]
    fn a_document_says_where_it_breaks() {
        assert!(broken("<?xml version=\"1.0\"?><a b=\"1\">x &amp; &#160;<br/></a>").is_none());
        assert!(broken("<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.1//EN\" \"x\"><a>&nbsp;</a>").is_none());
        for (s, n) in [("<a>\n<b></a>", 2), ("<a>\n\n<b>", 3), ("<a>\n&nbsp;</a>", 2), ("<!DOCTYPE html>\n<a>&nbsp;</a>", 2), ("<a>\n<b c=1/></a>", 2), ("<a>\n<b", 2)] { assert_eq!(broken(s).unwrap()["riga"], n, "{s}"); }
    }
}
