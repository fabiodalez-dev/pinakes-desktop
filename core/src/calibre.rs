//! The library of Calibre: a folder with a database and, for each book, its cover and its files. It is only read. The
//! database is copied first, and the copy is what is opened: nothing is ever written, not even a lock, beside the original.
use crate::{catalog::{self, rows}, copies, digital, ebook, exchange, fields, routes, services, tags, text, App, Error, Req, Res};
use rusqlite::{types::Value as Sql, Connection, OpenFlags};
use serde_json::{json, Map, Value};
use std::{collections::HashSet, path::{Component, Path, PathBuf}, time::{Duration, Instant}};

/// A database of more than this is no list of books.
const LARGEST: u64 = 2 << 30;
/// Books for each request, and how long one goes on: the page asks again and says how far it is.
const BATCH: usize = 50;
const TURN: Duration = Duration::from_secs(3);

fn none() -> Error { Error::new(404, "In questa cartella non c’è una biblioteca di Calibre: serve quella che contiene il file metadata.db.") }

fn root(b: &Value) -> Res<PathBuf> {
    let p = PathBuf::from(b["cartella"].as_str().unwrap_or("").trim());
    if p.is_absolute() && p.join("metadata.db").is_file() { Ok(digital::real(&p)?) } else { Err(none()) }
}
/// A file the database names, only when it really is inside the folder of the library.
fn inside(root: &Path, dir: &str, name: &str) -> Option<PathBuf> {
    let p = Path::new(dir).join(name);
    if name.contains(['/', '\\']) || !p.components().all(|c| matches!(c, Component::Normal(_))) { return None; }
    digital::real(&root.join(p)).ok().filter(|p| p.starts_with(root) && p.is_file())
}

/// The copy of the database, and which of its names are tables and not questions made to look like one.
struct Books { c: Connection, tables: HashSet<String> }
impl Books {
    fn open(copy: &Path) -> Res<Books> {
        let odd = |_| Error::new(422, "Il database di Calibre è illeggibile o danneggiato.");
        let c = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(odd)?;
        c.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA query_only = ON;").map_err(odd)?;
        let tables: HashSet<String> = rows(&c, "SELECT name FROM sqlite_master WHERE type = 'table'", &[]).map_err(|_| Error::new(422, "Il database di Calibre è illeggibile o danneggiato."))?.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect();
        if !["books", "authors", "books_authors_link", "data"].iter().all(|t| tables.contains(*t)) { return Err(none()); }
        Ok(Books { c, tables })
    }
    /// The rows of a question about one book; a library too old or too new to have these tables has none.
    fn of(&self, tables: &[&str], sql: &str, book: i64) -> Vec<Value> {
        if !tables.iter().all(|t| self.tables.contains(*t)) { return vec![]; }
        rows(&self.c, sql, &[Sql::Integer(book)]).unwrap_or_default()
    }
    fn names(&self, thing: &str, book: i64) -> Vec<String> {
        let (link, col) = (format!("books_{thing}_link"), if thing == "series" { "series" } else { &thing[..thing.len() - 1] });
        self.of(&[thing, &link], &format!("SELECT v.name AS n FROM {link} k JOIN {thing} v ON v.id = k.{col} WHERE k.book = ? ORDER BY k.id"), book).iter().filter_map(|x| x["n"].as_str().map(text::collapse)).filter(|s| !s.is_empty()).collect()
    }

    /// The columns somebody made. Those that Calibre works out by itself hold nothing.
    fn columns(&self) -> Vec<Column> {
        if !self.tables.contains("custom_columns") { return vec![]; }
        rows(&self.c, "SELECT * FROM custom_columns ORDER BY id LIMIT 100", &[]).unwrap_or_default().into_iter().filter(|x| x["mark_for_delete"] != 1).filter_map(|x| {
            let (id, name) = (x["id"].as_i64()?, text::collapse(x["name"].as_str()?));
            let (type_, own) = (x["datatype"].as_str()?.to_string(), format!("custom_column_{id}"));
            let link = Some(format!("books_{own}_link")).filter(|l| self.tables.contains(l));
            let kind = match type_.as_str() { "text" | "comments" | "series" => "testo", "enumeration" => "scelta", "int" | "float" | "rating" => "numero", "datetime" => "data", "bool" => "si_no", _ => return None };
            if name.is_empty() || !self.tables.contains(&own) { return None; }
            let mut choices: Vec<String> = vec![];
            if kind == "scelta" {
                // those the column allows, and those left on some book from before
                let listed = x["display"].as_str().and_then(|d| serde_json::from_str::<Value>(d).ok()).map(|d| d["enum_values"].clone()).unwrap_or_default();
                let used = rows(&self.c, &format!("SELECT DISTINCT value AS v FROM {own} LIMIT 200"), &[]).unwrap_or_default();
                for s in listed.as_array().into_iter().flatten().chain(used.iter().map(|u| &u["v"])).filter_map(Value::as_str).map(text::collapse) { if !s.is_empty() && !choices.contains(&s) && choices.len() < 200 { choices.push(s); } }
                if choices.is_empty() { return None; }
            }
            Some(Column { id, choices, name: name.chars().take(48).collect(), kind, own, link, type_ })
        }).collect()
    }
    /// What a column says of a book, as a field of this library writes it.
    fn cell(&self, k: &Column, book: i64) -> Option<String> {
        let own = &k.own;
        let all = match &k.link {
            Some(l) => self.of(&[own, l], &format!("SELECT v.value AS v, {} AS n FROM {l} k JOIN {own} v ON v.id = k.value WHERE k.book = ? ORDER BY k.id", if k.type_ == "series" { "k.extra" } else { "NULL" }), book),
            None => self.of(&[own], &format!("SELECT value AS v, NULL AS n FROM {own} WHERE book = ? ORDER BY id"), book),
        };
        let said: Vec<String> = all.iter().filter_map(|x| {
            let s = match &x["v"] { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => return None };
            Some(match k.type_.as_str() {
                "comments" => text::html_to_plain(&s),
                "series" => x["n"].as_f64().map_or(s.clone(), |n| format!("{s} {n}")),
                // Calibre counts half stars
                "rating" => (s.parse::<f64>().ok()? / 2.0).to_string(),
                "datetime" => day(&s)?,
                _ => s,
            })
        }).filter(|s| !s.trim().is_empty()).collect();
        Some(said.join(", ")).filter(|s| !s.is_empty())
    }

    /// A book as this library saves it: `tipo_media` only when all of it is to be listened to.
    fn read(&self, b: &Value) -> Book {
        let id = b["id"].as_i64().unwrap_or(0);
        let mut m = Map::new();
        m.insert("titolo".into(), json!(text::collapse(b["title"].as_str().unwrap_or(""))));
        // a comma inside a name is written there as a bar
        let authors: Vec<String> = self.names("authors", id).iter().map(|n| n.replace('|', ",")).filter(|n| n != "Unknown").collect();
        m.insert("autori".into(), ebook::who(authors.into_iter().map(|n| (n, "principale"))));
        m.insert("editori".into(), json!(self.names("publishers", id).iter().map(|n| json!({ "nome": n })).collect::<Vec<_>>()));
        m.insert("anno_pubblicazione".into(), ebook::year(b["pubdate"].as_str().unwrap_or("")));
        if let Some(s) = self.names("series", id).pop() {
            m.insert("collana".into(), json!(s));
            m.insert("numero_serie".into(), json!(b["series_index"].as_f64().map(|n| n.to_string())));
        }
        if let Some(v) = self.of(&["ratings", "books_ratings_link"], "SELECT v.rating AS n FROM books_ratings_link k JOIN ratings v ON v.id = k.rating WHERE k.book = ?", id).first().and_then(|x| x["n"].as_f64()).filter(|n| *n >= 1.0 && *n <= 10.0) { m.insert("rating".into(), json!(v / 2.0)); }
        let l: Vec<String> = self.of(&["languages", "books_languages_link"], "SELECT v.lang_code AS n FROM books_languages_link k JOIN languages v ON v.id = k.lang_code WHERE k.book = ? ORDER BY k.id", id).iter().filter_map(|x| x["n"].as_str().filter(|n| *n != "und").map(String::from)).collect();
        if !l.is_empty() { m.insert("lingua".into(), json!(crate::lang::normalize(&l.join(",")))); }
        if let Some(t) = self.of(&["comments"], "SELECT text AS n FROM comments WHERE book = ?", id).first().and_then(|x| x["n"].as_str()) { m.insert("descrizione".into(), json!(text::html_to_plain(t))); }
        let mut numbers = Map::new();
        for x in self.of(&["identifiers"], "SELECT type AS t, val AS v FROM identifiers WHERE book = ? ORDER BY id", id) {
            let (Some(t), Some(v)) = (x["t"].as_str(), x["v"].as_str()) else { continue };
            if t == "isbn" { ebook::code(&mut m, v); } else if t == "goodreads" && v.len() < 13 && v.bytes().all(|b| b.is_ascii_digit()) { numbers.insert(t.into(), json!(v)); }
        }
        if !numbers.is_empty() { m.insert("identificatori".into(), Value::Object(numbers)); }
        let dir = b["path"].as_str().unwrap_or("").to_string();
        let files: Vec<(String, String)> = self.of(&["data"], "SELECT format AS f, name AS n FROM data WHERE book = ? ORDER BY id LIMIT 300", id).iter().filter_map(|x| { let f = x["f"].as_str()?.to_lowercase(); Some((format!("{}.{f}", x["n"].as_str()?), f)) }).collect();
        if !files.is_empty() && files.iter().all(|f| ebook::heard(&f.1)) { m.insert("tipo_media".into(), json!("audiolibro")); }
        m.retain(|_, v| !(v.is_null() || v.as_str().is_some_and(str::is_empty) || v.as_array().is_some_and(Vec::is_empty)));
        Book { item: m, tags: self.names("tags", id), dir, files }
    }
}
struct Column { id: i64, name: String, kind: &'static str, choices: Vec<String>, own: String, link: Option<String>, type_: String }
struct Book { item: Map<String, Value>, tags: Vec<String>, dir: String, files: Vec<(String, String)> }

/// The day of "2019-05-04 22:00:00+00:00". The year 101 is how Calibre says that it knows none.
fn day(s: &str) -> Option<String> { s.get(..10).filter(|d| !d.starts_with("0101") && chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok()).map(String::from) }
/// ORIGINAL_EPUB is the file as it was before Calibre changed it: the other is the one that is read.
fn kept(format: &str) -> bool { ebook::FORMATS.iter().any(|f| f.0 == format) || format == "azw" }
/// The item here that this book is.
fn here(c: &Connection, b: &Book) -> Res<Option<i64>> {
    let authors = b.item.get("autori").and_then(Value::as_array).into_iter().flatten().filter_map(|a| a["nome"].as_str().map(String::from)).collect();
    exchange::find(c, &exchange::Row { book: b.item.clone(), authors, ..Default::default() })
}

/// What there is in the library somebody chose, before anything of it comes in.
pub fn look(app: &App, b: &Value) -> Res<Value> {
    let root = root(b)?;
    let db = root.join("metadata.db");
    let busy = |end: &str| std::fs::metadata(root.join(format!("metadata.db-{end}"))).is_ok_and(|m| m.len() > 0);
    if busy("wal") || busy("journal") { return Err(Error::new(409, "La biblioteca di Calibre è in uso: chiudi Calibre e riprova.")); }
    let n = std::fs::metadata(&db)?.len();
    if n > LARGEST { return Err(Error::new(413, "Il file è troppo grande.")); }
    digital::room(&app.dir, n)?;
    let token = digital::begin(app)?;
    let copy = digital::part(app, token["id"].as_str().unwrap_or(""))?;
    let seen = (|| -> Res<Value> {
        std::fs::copy(&db, &copy)?;
        let k = Books::open(&copy)?;
        let (mut n, mut new, mut files, mut bytes, mut lost, mut other) = (0, 0, 0, 0, 0, std::collections::BTreeMap::<String, i64>::new());
        let c = app.db();
        for b in rows(&k.c, "SELECT * FROM books ORDER BY id", &[])? {
            let b = k.read(&b);
            n += 1;
            // two codes of two different items: it is said when its turn comes
            if matches!(here(&c, &b), Ok(None)) { new += 1; }
            for (name, f) in &b.files {
                if f.starts_with("original_") { continue; }
                if !kept(f) { *other.entry(f.to_uppercase()).or_default() += 1; continue; }
                match inside(&root, &b.dir, name).and_then(|p| std::fs::metadata(p).ok()) { Some(m) => { files += 1; bytes += m.len(); } None => lost += 1 }
            }
        }
        Ok(json!({ "arrivo": token["id"], "cartella": root, "nome": root.file_name().map(|n| n.to_string_lossy()), "libri": n, "nuovi": new, "file": files, "byte": bytes, "mancanti": lost, "altri": other,
            "spazio": digital::room(&app.dir, bytes).is_ok(), "colonne": k.columns().iter().map(|c| json!({ "id": c.id, "nome": c.name, "tipo": c.kind })).collect::<Vec<_>>() }))
    })();
    if seen.is_err() { let _ = std::fs::remove_file(&copy); }
    seen
}

/// The field of this library a column goes into: one with its name and its kind, or a new one.
fn field(c: &Connection, col: &Column) -> Res<i64> {
    let all = fields::list(c)?;
    for name in [col.name.clone(), format!("{} (Calibre)", col.name)] {
        if exchange::known(&name) { continue; }
        match all.iter().find(|f| f["nome"].as_str().unwrap_or("").to_lowercase() == name.to_lowercase()) {
            Some(f) if f["tipo"] != col.kind => continue,
            Some(f) => {
                let had: Vec<String> = f["scelte"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
                let more: Vec<&String> = col.choices.iter().filter(|u| !had.iter().any(|h| h.to_lowercase() == u.to_lowercase())).collect();
                if !more.is_empty() { fields::save(c, f["id"].as_i64(), &json!({ "scelte": had.iter().chain(more).collect::<Vec<_>>() }))?; }
                return f["id"].as_i64().ok_or_else(none);
            }
            None => return fields::save(c, None, &json!({ "nome": name, "tipo": col.kind, "scelte": col.choices })),
        }
    }
    Err(Error::new(409, "Esiste già un elemento con questo nome."))
}

/// Some books, from the one after `da`. What is already here is only filled where it is empty.
pub fn import(app: &App, b: &Value) -> Res<Value> {
    let (root, copy) = (root(b)?, digital::part(app, b["arrivo"].as_str().unwrap_or(""))?);
    let (k, from) = (Books::open(&copy)?, b["da"].as_i64().unwrap_or(0));
    let with = b["file"].as_str().unwrap_or("copia");
    if from == 0 { copies::make(app, &app.db(), "importazione")?; }
    let want: Vec<i64> = b["colonne"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
    let mut cols = vec![];
    for col in k.columns().into_iter().filter(|c| want.contains(&c.id)) { let f = routes::tx(app, |c| field(c, &col))?; cols.push((f, col)); }
    let (mut last, mut done, mut new, mut filled, mut same, mut files, mut ids, mut wrong) = (from, 0, 0, 0, 0, 0, vec![], vec![]);
    let batch = rows(&k.c, "SELECT * FROM books WHERE id > ? ORDER BY id LIMIT ?", &[Sql::Integer(from), Sql::Integer(BATCH as i64)])?;
    let whole = batch.len() < BATCH;
    // the copy may have taken long, and a request that brings nothing would be made again for ever
    let start = Instant::now();
    for b in &batch {
        if done > 0 && start.elapsed() > TURN { break; }
        last = b["id"].as_i64().unwrap_or(i64::MAX);
        done += 1;
        let x = k.read(b);
        let title = x.item.get("titolo").cloned().unwrap_or(json!("?"));
        let mut own = Map::new();
        for (f, col) in &cols { if let Some(v) = k.cell(col, last) { own.insert(f.to_string(), json!(v)); } }
        let saved = routes::tx(app, |c| {
            let old = here(c, &x)?.map(|i| catalog::get(c, i)).transpose()?;
            let mut set = x.item.clone();
            if let Some(o) = &old {
                let numbers = set.remove("identificatori").map(|n| services::missing(&o["identificatori"], &n)).filter(|n| n.as_object().is_some_and(|n| !n.is_empty()));
                set.retain(|k, _| k != "tipo_media" && (o[k.as_str()].is_null() || o[k.as_str()].as_array().is_some_and(Vec::is_empty)));
                // the number belongs to the series it was given in
                if !o["collana"].is_null() { set.remove("numero_serie"); }
                if let Some(n) = numbers { set.insert("identificatori".into(), n); }
                own.retain(|k, _| o["campi"][k.as_str()].is_null());
            }
            let had = |t: &String| old.as_ref().is_some_and(|o| o["tag"].as_array().into_iter().flatten().any(|x| x["nome"].as_str().is_some_and(|n| n.to_lowercase() == t.to_lowercase())));
            let tag: Vec<&String> = x.tags.iter().filter(|t| !had(t)).collect();
            let some = !set.is_empty() || !own.is_empty() || !tag.is_empty();
            if !own.is_empty() { set.insert("campi".into(), Value::Object(own.clone())); }
            let old = old.and_then(|o| o["id"].as_i64().map(|i| (i, o["copertina"].is_null())));
            let id = if old.is_none() || !set.is_empty() { catalog::save(c, old.map(|o| o.0), &Value::Object(set))? } else { old.map_or(0, |o| o.0) };
            tags::put(c, id, &json!(tag))?;
            Ok((id, old.is_none(), old.is_none_or(|o| o.1), some))
        });
        let (id, fresh, bare, mut some) = match saved { Ok(s) => s, Err(e) => { wrong.push(json!({ "titolo": title, "errore": e.msg })); continue; } };
        let mut cover = inside(&root, &x.dir, "cover.jpg").filter(|p| bare && std::fs::metadata(p).is_ok_and(|m| m.len() <= ebook::PICTURE)).and_then(|p| std::fs::read(p).ok());
        for (name, f) in x.files.iter().filter(|f| with != "no" && kept(&f.1)) {
            let put = || -> Res<Option<Option<Vec<u8>>>> {
                let p = inside(&root, &x.dir, name).ok_or_else(|| Error::new(404, "File non trovato: è stato spostato o il disco non è collegato."))?;
                let seen = digital::look(&p, name)?;
                if app.db().query_row("SELECT EXISTS (SELECT 1 FROM digitali WHERE libro_id = ? AND impronta = ?)", rusqlite::params![id, seen.print], |r| r.get(0))? { return Ok(None); }
                if with != "collega" { digital::room(&app.dir, seen.size)?; }
                digital::add(app, id, name, if with == "collega" { digital::From::Link(&p) } else { digital::From::Copy(&p) }, &seen)?;
                Ok(Some(seen.info.cover))
            };
            match put() {
                Ok(None) => {}
                Ok(Some(own)) => { files += 1; some = true; if bare && cover.is_none() { cover = own; } }
                // with the disk full the others would fail too, and one by one
                Err(e) if e.status == 507 => return Err(e),
                Err(e) => wrong.push(json!({ "titolo": format!("{} ({})", title.as_str().unwrap_or("?"), f.to_uppercase()), "errore": e.msg })),
            }
        }
        if let Some(i) = cover { some |= routes::set_cover(app, id, &i).is_ok(); }
        if fresh { new += 1; ids.push(id); } else if some { filled += 1 } else { same += 1 }
    }
    let end = whole && done == batch.len();
    if end { let _ = std::fs::remove_file(&copy); }
    Ok(json!({ "da": last, "letti": done, "finito": end, "nuovi": new, "completati": filled, "uguali": same, "file": files, "ids": ids, "errori": wrong }))
}

pub fn route(app: &App, p: &[&str], r: &Req) -> Res<Value> {
    match p { ["look"] => look(app, &r.json()?), [] => import(app, &r.json()?), _ => Err(Error::new(404, "Elemento non trovato.")) }
}
