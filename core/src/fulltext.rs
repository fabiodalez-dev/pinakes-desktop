//! The words of the books one has as files, so that a sentence can be looked for in them. They stand in a file of their own
//! beside the library, `testi.db`, which is in no copy and in no export: it is made again from the files whenever it is
//! missing, of another version or of another library. The files are read a few at a time, a protected one never, and
//! what somebody may not see is not among the answers.
use crate::{catalog, db, digital, ebook::{self, Epub}, markup::{self, El, Node}, pdf, reader, search, text, App, Error, Req, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const FILE: &str = "testi.db";
/// "0": no file is read and nothing is kept.
pub const SETTING: &str = "indice_testi";
/// Raised when the tables or the way of reading change: an index of another number is thrown away.
const VERSION: i64 = 1;
/// How long one step reads before it says how much is left.
const TURN: Duration = Duration::from_secs(2);
/// A chapter or a page has the number of its file and its own in one: so many parts a file may have.
const PARTS: i64 = 1 << 20;
/// More words than these no book has: a file made to fill the disk stops here.
const MOST: i64 = 64 << 20;
/// The formats whose words can be read with what the program has.
const READ: [&str; 3] = ["epub", "pdf", "fb2"];
/// Around the words that were found: two letters that no book brings in, taken out of what is read.
const OPEN: char = '\u{e000}';
const CLOSE: char = '\u{e001}';
/// The rows looked at for one question, the records of a page, the passages of a record.
const FOUND: usize = 5000;
const PER: usize = 20;
const PASSAGES: usize = 3;
/// A word this long may be the beginning of a longer one.
const GOES_ON: usize = 4;

// ---- the file of the words -------------------------------------------------------

/// Throws the index away, with what SQLite keeps beside it.
pub fn forget(dir: &Path) {
    for end in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(dir.join(format!("{FILE}{end}"))); }
}
fn open(dir: &Path) -> Res<Connection> {
    let make = || -> rusqlite::Result<Connection> {
        let c = Connection::open(dir.join(FILE))?;
        c.busy_timeout(Duration::from_secs(10))?;
        // who looks for a word does not wait for who is reading the files
        c.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        let (v, tables): (i64, i64) = (c.query_row("PRAGMA user_version", [], |r| r.get(0))?, c.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?);
        if v == 0 && tables == 0 {
            c.execute_batch(&format!("BEGIN;
                CREATE TABLE file (id INTEGER PRIMARY KEY, impronta TEXT NOT NULL, esito TEXT NOT NULL DEFAULT '', parte INTEGER NOT NULL DEFAULT 0, parti INTEGER NOT NULL DEFAULT 0, finito INTEGER NOT NULL DEFAULT 0, byte INTEGER NOT NULL DEFAULT 0);
                CREATE VIRTUAL TABLE testo USING fts5(corpo, tokenize = \"unicode61 remove_diacritics 2\");
                PRAGMA user_version = {VERSION}; COMMIT;"))?;
        } else if v != VERSION { return Err(rusqlite::Error::InvalidQuery); }
        Ok(c)
    };
    // of another version, or spoiled: nothing in it that the files do not have
    match make() { Ok(c) => Ok(c), Err(_) => { forget(dir); Ok(make()?) } }
}
fn on(app: &App) -> Res<bool> { Ok(db::setting(&app.db(), SETTING)?.as_deref() != Some("0")) }

/// One reading at a time for each library: a second one would only wait for the first.
static BUSY: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
struct Turn(PathBuf);
impl Turn {
    fn take(dir: &Path) -> Option<Turn> {
        let mut b = BUSY.lock().unwrap_or_else(|p| p.into_inner());
        if b.iter().any(|p| p == dir) { return None; }
        b.push(dir.into());
        Some(Turn(dir.into()))
    }
}
impl Drop for Turn { fn drop(&mut self) { BUSY.lock().unwrap_or_else(|p| p.into_inner()).retain(|p| p != &self.0); } }

// ---- reading ---------------------------------------------------------------------

/// Between these a word goes on; any other element ends it.
const INLINE: [&str; 30] = ["a", "abbr", "b", "bdi", "bdo", "big", "cite", "code", "del", "dfn", "em", "emphasis", "font", "i", "ins", "kbd", "mark", "q", "rp", "rt", "ruby", "s", "samp", "small", "span", "strong", "sub", "sup", "tt", "u"];
fn gather(e: &El, page: bool, out: &mut String) {
    for k in &e.kids {
        match k {
            Node::Text(t) => out.push_str(t),
            Node::El(x) => {
                let n = markup::local(&x.name).to_lowercase();
                // what the reader does not show is not found either
                if page && reader::DROP.contains(&n.as_str()) { continue; }
                let apart = !INLINE.contains(&n.as_str());
                if apart { out.push(' '); }
                gather(x, page, out);
                if apart { out.push(' '); }
            }
            Node::Raw(_) => {}
        }
    }
}
fn said(e: &El, page: bool) -> String { let mut s = String::new(); gather(e, page, &mut s); s }

fn protected() -> Error { Error::new(422, "Il file è protetto.").with(json!({ "protetto": true })) }
/// The parts of a file from `from` on, each given to `put`, until `until`. Answers where it got to, how many parts there are
/// and whether the file is finished.
fn parts(path: &Path, kind: &str, from: usize, until: Instant, put: &mut dyn FnMut(usize, &str) -> Res<bool>) -> Res<(usize, usize, bool)> {
    match kind {
        "epub" => {
            let mut e = Epub::open(path)?;
            if e.locked { return Err(protected()); }
            let (all, mut n) = (e.spine.len(), from);
            while n < all {
                let name = e.parts[e.spine[n]].path.clone();
                // a chapter that is missing or broken does not close the others
                let b = e.pack.get(&name, ebook::WORDS).unwrap_or_default();
                let doc = markup::parse(&markup::decode(&b), true);
                let more = put(n, &said(doc.find("body").unwrap_or(&doc), true))?;
                n += 1;
                if !more { return Ok((n, all, true)); }
                if Instant::now() >= until { break; }
            }
            Ok((n, all, n >= all))
        }
        "pdf" => {
            let b = pdf::load(path)?;
            let all = pdf::pages(&b)?;
            let (mut n, mut stop, mut wrong) = (from, false, None);
            pdf::each_from(&b, from, |i, w| {
                n = i + 1;
                match put(i, &w.text) { Ok(more) => stop = !more, Err(e) => wrong = Some(e) }
                !stop && wrong.is_none() && Instant::now() < until
            })?;
            if let Some(e) = wrong { return Err(e); }
            Ok((n, all, stop || n >= all))
        }
        _ => {
            // a FictionBook is one sheet: read whole, a section at a time
            let doc = markup::parse(&ebook::fb2_words(path)?, false);
            let all: Vec<&El> = doc.all("body").into_iter().flat_map(|b| { let s: Vec<&El> = b.els().filter(|e| e.is("section")).collect(); if s.is_empty() { vec![b] } else { s } }).collect();
            for (n, s) in all.iter().enumerate().skip(from) { if !put(n, &said(s, false))? { break; } }
            Ok((all.len(), all.len(), true))
        }
    }
}

fn drop_file(c: &Connection, id: i64) -> Res<()> {
    c.execute("DELETE FROM testo WHERE rowid >= ?1 AND rowid < ?2", params![id * PARTS, (id + 1) * PARTS])?;
    c.execute("DELETE FROM file WHERE id = ?", [id])?;
    Ok(())
}
/// Reads on in one file and writes down where it got to. Whatever goes wrong is of this file alone, and is said of it.
fn one(app: &App, c: &Connection, f: &Value, until: Instant) -> Res<()> {
    let (id, print, kind) = (f["id"].as_i64().unwrap_or(0), f["impronta"].as_str().unwrap_or(""), f["formato"].as_str().unwrap_or(""));
    let (from, mut bytes): (i64, i64) = c.query_row("SELECT parte, byte FROM file WHERE id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.unwrap_or((0, 0));
    let mut read = || -> Res<(usize, usize, bool)> {
        // a protected file is not even opened
        if f["protetto"] == 1 { return Err(protected()); }
        let path = digital::there(app, f).map_err(|_| digital::gone())?;
        let mut st = c.prepare("INSERT OR REPLACE INTO testo (rowid, corpo) VALUES (?, ?)")?;
        let mut put = |n: usize, words: &str| -> Res<bool> {
            if n as i64 >= PARTS { return Ok(false); }
            let words = text::collapse(&words.replace([OPEN, CLOSE, '\0'], " "));
            if !words.is_empty() { st.execute(params![id * PARTS + n as i64, words])?; bytes += words.len() as i64; }
            Ok(bytes < MOST)
        };
        // a file made to break its reader breaks only itself
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| parts(&path, kind, from as usize, until, &mut put))).unwrap_or_else(|_| Err(Error::new(422, "Il file è illeggibile o danneggiato.")))
    };
    let (next, all, done, outcome) = match read() {
        Ok((next, all, done)) => (next as i64, all as i64, done, if done && bytes == 0 { "vuoto" } else { "" }),
        Err(e) => (from, 0, true, if e.data["protetto"] == true { "protetto" } else if matches!(e.status, 404 | 409) { "manca" } else { "errore" }),
    };
    c.execute("INSERT INTO file (id, impronta, esito, parte, parti, finito, byte) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT (id) DO UPDATE SET impronta = ?2, esito = ?3, parte = ?4, parti = max(parti, ?5), finito = ?6, byte = ?7", params![id, print, outcome, next, all, done, bytes])?;
    Ok(())
}

/// The files of the library, whoever is asking: the words are of everybody, and who may see what is decided when they are looked for.
fn files(app: &App) -> Res<Vec<Value>> { catalog::rows(&app.db(), "SELECT * FROM main.digitali ORDER BY id", &[]) }
fn readable(f: &Value) -> bool { READ.contains(&f["formato"].as_str().unwrap_or("")) }

/// Reads a few files and says how many are left. Called again and again by the window and by the page, it never keeps anybody
/// waiting: the library is asked only for the list of its files.
pub fn step(app: &App) -> Res<Value> {
    if !on(app)? { return state(app); }
    let Some(_turn) = Turn::take(&app.dir) else { return Ok(json!({ "acceso": true, "finito": false, "letti": 0, "occupato": true })) };
    let all = files(app)?;
    let c = open(&app.dir)?;
    let until = Instant::now() + TURN;
    let t = c.unchecked_transaction()?;
    // what is no longer in the library, or is another file by now, goes; what was not found is looked for again
    let now: HashMap<i64, &Value> = all.iter().filter_map(|f| Some((f["id"].as_i64()?, f))).collect();
    let had: Vec<(i64, String, String, bool)> = t.prepare("SELECT id, impronta, esito, finito FROM file")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut done: HashMap<i64, bool> = HashMap::new();
    for (id, print, outcome, finished) in had {
        let same = now.get(&id).is_some_and(|f| f["impronta"] == print.as_str() && !(outcome == "manca" && digital::there(app, f).is_ok()));
        if same { done.insert(id, finished); } else { drop_file(&t, id)?; }
    }
    let mut read = 0;
    for f in all.iter().filter(|f| readable(f)) {
        if done.get(&f["id"].as_i64().unwrap_or(0)) == Some(&true) { continue; }
        if Instant::now() >= until { break; }
        one(app, &t, f, until)?;
        read += 1;
    }
    t.commit()?;
    let mut s = told(app, &c, &all)?;
    s["letti"] = json!(read);
    Ok(s)
}

fn told(app: &App, c: &Connection, all: &[Value]) -> Res<Value> {
    let mut n: HashMap<String, i64> = HashMap::new();
    let ids: HashMap<i64, &str> = all.iter().filter(|f| readable(f)).filter_map(|f| Some((f["id"].as_i64()?, f["impronta"].as_str()?))).collect();
    let mut st = c.prepare("SELECT id, impronta, esito FROM file WHERE finito = 1")?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let (id, print, outcome): (i64, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        if ids.get(&id) == Some(&print.as_str()) { *n.entry(outcome).or_default() += 1; }
    }
    let (total, done) = (ids.len() as i64, n.values().sum::<i64>());
    let of = |k: &str| n.get(k).copied().unwrap_or(0);
    // books in formats nobody can read here; what is listened to has no words to look for
    let other = all.iter().filter(|f| !readable(f) && !ebook::heard(f["formato"].as_str().unwrap_or(""))).count();
    let weight: u64 = ["", "-wal"].iter().filter_map(|e| std::fs::metadata(app.dir.join(format!("{FILE}{e}"))).ok()).map(|m| m.len()).sum();
    Ok(json!({ "acceso": true, "finito": done >= total, "totale": total, "fatti": done, "restano": total - done, "cercabili": of(""), "protetti": of("protetto"), "illeggibili": of("errore"), "senza_testo": of("vuoto"), "mancanti": of("manca"), "altri_formati": other, "byte": weight }))
}
/// How far the reading is. Switched off, the index is not kept.
pub fn state(app: &App) -> Res<Value> {
    if !on(app)? {
        if let Some(_turn) = Turn::take(&app.dir) { forget(&app.dir); }
        return Ok(json!({ "acceso": false, "finito": true, "letti": 0, "totale": 0, "fatti": 0, "restano": 0, "byte": 0 }));
    }
    let all = files(app)?;
    told(app, &open(&app.dir)?, &all)
}
/// Throws everything away: the next steps read the files again.
pub fn rebuild(app: &App) -> Res<Value> {
    let Some(turn) = Turn::take(&app.dir) else { return Err(Error::new(409, "L’indice è in costruzione: riprova tra poco.")) };
    forget(&app.dir);
    drop(turn);
    state(app)
}
/// A file that left the library takes its words with it.
pub fn left(app: &App, id: i64) {
    if !app.dir.join(FILE).is_file() { return; }
    if let Err(e) = open(&app.dir).and_then(|c| drop_file(&c, id)) { app.log(&format!("words of file {id} not removed: {} {}", e.msg, e.data)); }
}

// ---- looking for words -----------------------------------------------------------

/// What is asked, as the index wants it: a word may go on ("legn" finds "legno"), what is between quotes is found as it is
/// written, and all of it must be in the same chapter or page. A word of three letters or fewer is itself alone, unless a star
/// follows it: "di" that also found "diranno" would light half of every page. Nothing of what was typed is taken as a command.
fn asked(q: &str) -> Option<String> {
    let (mut all, mut letters) = (vec![], 0);
    for t in search::tokenize(q).into_iter().take(search::MAX_TERMS) {
        let w = text::collapse(&t.term.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>());
        if w.is_empty() { continue; }
        let n = w.chars().filter(|c| !c.is_whitespace()).count();
        letters += n;
        all.push(format!("\"{w}\"{}", if !t.exact && (n >= GOES_ON || t.term.ends_with('*')) { "*" } else { "" }));
    }
    (letters >= 3).then(|| all.join(" AND "))
}
/// A passage in pieces, the found ones marked: the page writes each piece as text, never as a page of its own. Found words
/// that follow one another are one piece, and the longest piece is what the reader is asked to look for in the chapter.
fn pieces(s: &str) -> (Vec<Value>, String) {
    let (mut out, mut now, mut lit): (Vec<(bool, String)>, String, bool) = (vec![], String::new(), false);
    for c in s.chars().chain(std::iter::once(CLOSE)) {
        if c != OPEN && c != CLOSE { now.push(c); continue; }
        if !now.is_empty() { out.push((lit, std::mem::take(&mut now))); }
        lit = c == OPEN;
    }
    let mut joined: Vec<(bool, String)> = vec![];
    for (lit, words) in out {
        let n = joined.len();
        // "pezzo", a space, "di": the space between two found words is found with them
        if lit && n >= 2 && joined[n - 2].0 && !joined[n - 1].0 && joined[n - 1].1.trim().is_empty() { let gap = joined.pop().unwrap().1; let last = &mut joined[n - 2].1; last.push_str(&gap); last.push_str(&words); }
        else if n >= 1 && joined[n - 1].0 == lit { joined[n - 1].1.push_str(&words); }
        else { joined.push((lit, words)); }
    }
    let best = joined.iter().filter(|p| p.0).map(|p| text::collapse(&p.1)).fold(String::new(), |a, b| if b.chars().count() > a.chars().count() { b } else { a });
    (joined.into_iter().map(|(lit, words)| json!([lit, words])).collect(), best.chars().take(200).collect())
}

/// The records in whose files the words are, each with its best passages, best first; only what who is asking may see.
/// `conta=1`: only how many.
pub fn search(app: &App, r: &Req) -> Res<Value> {
    let (q, page) = (r.q("q"), r.q("page").parse::<usize>().unwrap_or(1).max(1));
    let empty = |on: bool| json!({ "q": q, "total": 0, "page": 1, "per": PER, "items": [], "acceso": on });
    if !on(app)? { return Ok(empty(false)); }
    let Some(want) = asked(q) else { return Ok(empty(true)) };
    if !app.dir.join(FILE).is_file() { return Ok(empty(true)); }
    let c = open(&app.dir)?;
    let hits: Vec<i64> = c.prepare("SELECT rowid FROM testo WHERE testo MATCH ?1 ORDER BY rank LIMIT ?2")?.query_map(params![want, FOUND as i64], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let known: HashMap<i64, (String, i64)> = c.prepare("SELECT id, impronta, parti FROM file")?.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<Result<_, _>>()?;
    // the files as this person sees them; one that changed since it was read is not shown with the words it had
    let seen: HashMap<i64, Value> = catalog::rows(&app.db(), "SELECT d.id, d.libro_id, d.nome, d.formato, d.impronta, d.protetto, d.collegato FROM digitali d JOIN libri l ON l.id = d.libro_id WHERE l.deleted_at IS NULL", &[])?
        .into_iter().filter_map(|f| Some((f["id"].as_i64()?, f))).filter(|(id, f)| known.get(id).is_some_and(|k| f["impronta"] == k.0.as_str())).collect();
    let (mut order, mut of): (Vec<i64>, HashMap<i64, Vec<i64>>) = (vec![], HashMap::new());
    for row in &hits {
        let Some(book) = seen.get(&(row / PARTS)).and_then(|f| f["libro_id"].as_i64()) else { continue };
        let l = of.entry(book).or_insert_with(|| { order.push(book); vec![] });
        if l.len() < PASSAGES { l.push(*row); }
    }
    let more = hits.len() >= FOUND;
    if r.q("conta") == "1" { return Ok(json!({ "total": order.len(), "altri": more })); }
    let mut items = vec![];
    let mut cut = c.prepare("SELECT snippet(testo, 0, ?2, ?3, '…', 32) FROM testo WHERE testo MATCH ?1 AND rowid = ?4")?;
    for book in order.iter().skip((page - 1) * PER).take(PER) {
        let lib = app.db();
        let Some(mut b) = catalog::rows(&lib, "SELECT l.id, l.titolo, l.sottotitolo, l.copertina, l.tipo_media, l.anno_pubblicazione,
            (SELECT au.nome FROM libri_autori la JOIN autori au ON au.id = la.autore_id WHERE la.libro_id = l.id ORDER BY la.ordine, au.id LIMIT 1) AS autore FROM libri l WHERE l.id = ?", &[rusqlite::types::Value::Integer(*book)])?.pop() else { continue };
        drop(lib);
        let mut passages = vec![];
        for row in &of[book] {
            let (file, part) = (row / PARTS, row % PARTS);
            let f = &seen[&file];
            let words: String = cut.query_row(params![want, OPEN.to_string(), CLOSE.to_string(), row], |r| r.get(0))?;
            let (shown, first) = pieces(&words);
            passages.push(json!({ "file": file, "nome": f["nome"], "formato": f["formato"], "parte": part, "parti": known.get(&file).map(|k| k.1), "testo": shown, "trova": first,
                "si_legge": f["protetto"] == 0 && f["collegato"] != 2 && ["epub", "pdf"].contains(&f["formato"].as_str().unwrap_or("")) }));
        }
        b["passi"] = json!(passages);
        items.push(b);
    }
    Ok(json!({ "q": q, "total": order.len(), "page": page, "per": PER, "items": items, "altri": more, "acceso": true }))
}

pub fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Value> {
    match (m, p) {
        ("GET", ["search"]) => search(app, r),
        ("GET", ["index"]) => state(app),
        ("POST", ["index", "step"]) => step(app),
        ("POST", ["index", "rebuild"]) => rebuild(app),
        _ => Err(digital::gone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{readers::Who, Reply};

    fn fixture(n: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(n) }
    fn ask(app: &App, who: Who, m: &str, p: &str, b: Value) -> Value {
        match app.handle_as(who, Req::new(m, p, if b.is_null() { vec![] } else { b.to_string().into_bytes() })) { Reply::Json(200 | 201, v) => v, Reply::Json(s, v) => panic!("{m} {p}: {s} {v}"), _ => panic!("{p} answered with a file") }
    }

    /// On a phone of the house the words are not looked for at all (home.rs); were they, the views of the person would
    /// still keep back what is kept from them.
    #[test]
    fn what_is_kept_from_somebody_is_not_among_the_answers() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::open(dir.path()).unwrap();
        let me = crate::readers::OWNER;
        let with = |title: &str, n: &str| { let b = ask(&app, me, "POST", "/api/books", json!({ "titolo": title }))["id"].as_i64().unwrap(); ask(&app, me, "POST", "/api/digital", json!({ "libro_id": b, "percorso": fixture(n) })); b };
        let (open, kept) = (with("Pinocchio", "pinocchio.epub"), with("Canne al vento", "canne.fb2"));
        let anna = ask(&app, me, "POST", "/api/readers", json!({ "nome": "Anna" }))["id"].as_i64().unwrap();
        ask(&app, me, "PUT", &format!("/api/books/{kept}/hidden"), json!({ "lettori": [anna] }));
        while ask(&app, me, "POST", "/api/digital/index/step", Value::Null)["finito"] != true {}
        let found = |who: Who, q: &str| { let v = ask(&app, who, "GET", &format!("/api/digital/search?q={q}"), Value::Null); (v["total"].as_i64().unwrap(), v["items"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect::<Vec<_>>(), v.to_string()) };
        let guest = Who { id: anna, limited: true, away: false };
        assert_eq!((found(me, "efix").1, found(me, "legno").1), (vec![kept], vec![open]));
        let seen = found(guest, "efix");
        assert!(seen.0 == 0 && seen.1.is_empty() && !seen.2.contains("Efix"), "{}", seen.2);
        assert_eq!(ask(&app, guest, "GET", "/api/digital/search?q=efix&conta=1", Value::Null)["total"], 0);
        assert_eq!(found(guest, "legno").1, vec![open]);
        // at the computer nothing is kept from anybody
        assert_eq!(found(Who { id: anna, limited: false, away: false }, "efix").1, vec![kept]);
    }

    /// A book too long for one turn is taken up again where it was left, and no part is read twice or left out.
    #[test]
    fn a_long_file_is_read_in_more_than_one_sitting() {
        for (n, kind) in [("pinocchio.epub", "epub"), ("dante.pdf", "pdf"), ("canne.fb2", "fb2")] {
            let (mut whole, mut pieces) = (vec![], vec![]);
            let far = Instant::now() + Duration::from_secs(600);
            let (next, all, done) = parts(&fixture(n), kind, 0, far, &mut |i, w| { whole.push((i, w.to_string())); Ok(true) }).unwrap();
            assert!(done && next == all && all > 0 && !whole.is_empty(), "{n}: {next} of {all}");
            let (mut from, mut sittings) = (0, 0);
            loop {
                // no time left: one part, and where to start again
                let (next, parts_of, done) = parts(&fixture(n), kind, from, Instant::now(), &mut |i, w| { pieces.push((i, w.to_string())); Ok(true) }).unwrap();
                assert!(parts_of == all && next > from, "{n}: from {from} to {next}");
                (from, sittings) = (next, sittings + 1);
                if done { break; }
            }
            assert_eq!(pieces, whole, "{n}");
            assert!(kind == "fb2" || sittings == all, "{n}: {sittings} sittings for {all} parts");
        }
        // a book that never ends stops at the measure
        let mut read = 0;
        let (next, all, done) = parts(&fixture("pinocchio.epub"), "epub", 0, Instant::now() + Duration::from_secs(600), &mut |_, _| { read += 1; Ok(false) }).unwrap();
        assert!(done && next == 1 && read == 1 && all > 1);
    }

    #[test]
    fn what_was_typed_is_only_words() {
        assert_eq!(asked("pezzo di legno").as_deref(), Some("\"pezzo\"* AND \"di\" AND \"legno\"*"));
        assert_eq!(asked("\"pezzo di legno\" naso").as_deref(), Some("\"pezzo di legno\" AND \"naso\"*"));
        assert_eq!(asked("l'albero NEAR(a b) corpo:x*").as_deref(), Some("\"l albero\"* AND \"NEAR a\"* AND \"b\" AND \"corpo x\"*"));
        assert_eq!((asked("per").as_deref(), asked("per*").as_deref()), (Some("\"per\""), Some("\"per\"*")));
        assert_eq!((asked("ab"), asked("\" \" - *"), asked("")), (None, None, None));
    }

    #[test]
    fn found_words_that_follow_one_another_are_one_passage() {
        let marked = |s: &str| s.replace('[', &OPEN.to_string()).replace(']', &CLOSE.to_string());
        let (shown, find) = pieces(&marked("…un [pezzo] [di] [legno]. Non era un [legno] di lusso"));
        assert_eq!(json!(shown), json!([[false, "…un "], [true, "pezzo di legno"], [false, ". Non era un "], [true, "legno"], [false, " di lusso"]]));
        assert_eq!(find, "pezzo di legno");
        assert_eq!(pieces(&marked("[uno][due] tre")), (vec![json!([true, "unodue"]), json!([false, " tre"])], "unodue".to_string()));
        assert_eq!(pieces("niente"), (vec![json!([false, "niente"])], String::new()));
        assert_eq!(pieces(""), (vec![], String::new()));
    }
}
