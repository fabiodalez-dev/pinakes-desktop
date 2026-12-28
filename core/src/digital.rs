//! The files one reads or listens to, beside the item they are of. They are kept in a folder of their own, or left where
//! they are and only pointed to. They may be large: nothing here holds a whole one in memory.
use crate::{archives::{safe_title, said}, catalog::{self, rows}, copies, db, ebook, rewrite, App, Error, Reply, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs::File, io::{Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}, time::{Duration, SystemTime}};

pub const DIR: &str = "digitali";
/// One file: an audiobook in one piece is one or two of these.
pub const LARGEST: u64 = 8 << 30;
/// So many for one item: an audiobook may come as a file for each chapter.
const MOST: i64 = 300;
/// A file comes in pieces of this size at most.
const PIECE: usize = 16 << 20;

/// What of a file who only looks may ask for, when its owner says so: the files, and never where the reading got to.
pub const GUESTS: [&str; 8] = ["chapters", "file", "book", "part", "asset", "page", "words", "find"];

pub(crate) fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
fn missing() -> Error { Error::new(404, "File non trovato: è stato spostato o il disco non è collegato.") }
fn big() -> Error { Error::new(413, "Il file è troppo grande.") }

/// Whether a name is one this program gives to the files it keeps.
pub fn is_file(n: &str) -> bool { re!(r"\Ae\d{1,19}-\d{1,20}\.[a-z0-9]{2,4}\z").is_match(n) }
pub fn folder(app: &App) -> PathBuf { app.dir.join(DIR) }
/// Where the file of a row is.
pub fn place(app: &App, f: &Value) -> Res<PathBuf> {
    let p = f["posto"].as_str().ok_or_else(gone)?;
    if f["collegato"] == 2 { return Err(Error::new(409, "File collegato in un’altra biblioteca: scegli di nuovo il file su questo computer.")); }
    if f["collegato"] == 1 { return Ok(PathBuf::from(p)); }
    if is_file(p) { Ok(folder(app).join(p)) } else { Err(gone()) }
}
/// The same, when it is there and still is what it was when it came in: somebody may have put something else in its place.
pub fn there(app: &App, f: &Value) -> Res<PathBuf> {
    let (p, k) = (place(app, f)?, f["formato"].as_str().unwrap_or(""));
    if !p.is_file() { return Err(missing()); }
    if ebook::kind(&p, &format!("x.{k}")).is_ok_and(|x| x == k) { Ok(p) } else { Err(Error::new(422, "Il contenuto del file non corrisponde più al suo formato.")) }
}
/// A name that ends as its format does: the system chooses the program by it.
fn called(name: &str, kind: &str) -> String {
    let n = Some(said(name)).filter(|n| !n.is_empty()).unwrap_or_else(|| "file".into());
    if ends(Path::new(&n), kind) { n } else { format!("{n}.{kind}") }
}
fn ends(p: &Path, kind: &str) -> bool { p.extension().and_then(|e| e.to_str()).map(str::to_lowercase).is_some_and(|e| e == kind || e == "azw" && ["azw3", "mobi"].contains(&kind)) }
/// Where a path really leads, written as people and the other programs write it: Windows answers with `\\?\C:\…`, which here
/// would look like a device and nobody would recognise.
pub fn real(p: &Path) -> std::io::Result<PathBuf> { Ok(plain(p.canonicalize()?)) }
fn plain(p: PathBuf) -> PathBuf {
    let Some(rest) = p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) else { return p };
    if let Some(share) = rest.strip_prefix(r"UNC\") { return format!(r"\\{share}").into(); }
    if re!(r"\A[A-Za-z]:\\").is_match(rest) { rest.into() } else { p }
}
/// Not a file but a device, or a name that goes around the rules of the system.
fn device(p: &Path) -> bool { let p = p.to_string_lossy().replace('\\', "/"); ["//./", "//?/", "/dev/", "/proc/", "/sys/"].iter().any(|x| p.starts_with(x)) }
/// The place of a file that is only linked, as it is written in the library.
fn linked(p: &Path) -> Res<String> { Ok(std::path::absolute(p)?.to_str().ok_or_else(|| Error::new(422, "Il nome del file contiene caratteri non validi: cambialo e riprova."))?.to_string()) }

/// The files of an item as the page wants them.
pub fn of(c: &Connection, book: i64) -> Res<Vec<Value>> {
    Ok(rows(c, "SELECT id, libro_id, posto, collegato, originale IS NOT NULL AS originale, nome, formato, dimensione, protetto, durata, punto, fatto, letto_il, quando FROM digitali WHERE libro_id = ? ORDER BY in_ordine(nome), id", &[Sql::Integer(book)])?.into_iter().map(told).collect())
}
pub(crate) fn told(mut v: Value) -> Value {
    // the path of another computer is not even looked for: on a network that alone would call somebody
    let wait = v["collegato"] == 2;
    v["da_confermare"] = json!(wait);
    if wait { v["percorso"] = v["posto"].clone(); }
    if v["collegato"] == 1 { let p = v["posto"].clone(); v["manca"] = json!(!Path::new(p.as_str().unwrap_or("")).is_file()); v["percorso"] = p; }
    v["punto"] = v["punto"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
    let k = v["formato"].as_str().unwrap_or("").to_string();
    v["ascolto"] = json!(ebook::heard(&k));
    // of the others the page says how they can be read
    v["si_legge"] = json!(!wait && v["protetto"] == 0 && ["epub", "pdf", "cbz"].contains(&k.as_str()));
    v["originale"] = json!(v["originale"] == 1 || v["originale"].is_string());
    v.as_object_mut().map(|o| o.remove("posto"));
    v
}
/// The row as it is, with its place.
pub fn one(c: &Connection, id: i64) -> Res<Value> {
    rows(c, "SELECT d.* FROM digitali d JOIN libri l ON l.id = d.libro_id WHERE d.id = ? AND l.deleted_at IS NULL", &[Sql::Integer(id)])?.pop().ok_or_else(gone)
}

/// Enough of a file to know it again under another name: its size, its beginning, its middle and its end.
pub fn print_of(path: &Path) -> Res<(String, u64)> {
    const PART: u64 = 64 << 10;
    let mut f = File::open(path)?;
    let n = f.metadata()?.len();
    let mut h = Sha256::new();
    h.update(n.to_le_bytes());
    for at in [0, n / 2, n.saturating_sub(PART)] {
        f.seek(SeekFrom::Start(at))?;
        let mut b = vec![];
        Read::by_ref(&mut f).take(PART).read_to_end(&mut b)?;
        h.update(&b);
    }
    Ok((h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect(), n))
}

/// A name for a new file of an item.
pub fn fresh(book: i64, kind: &str) -> String { format!("e{book}-{}.{kind}", chrono::Utc::now().timestamp_micros()) }
/// Copies a file into the library a piece at a time. Its name is taken only when all of it has arrived.
pub fn keep(app: &App, book: i64, kind: &str, from: &Path) -> Res<String> {
    let n = std::fs::metadata(from)?.len();
    if n > LARGEST { return Err(big()); }
    let name = fresh(book, kind);
    let (to, part) = (folder(app).join(&name), folder(app).join(format!("{name}.parte")));
    let done = (|| -> Res<()> {
        let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
        std::io::copy(&mut File::open(from)?, &mut out)?;
        out.sync_all()?;
        if out.metadata()?.len() != n { return Err(Error::new(500, "Errore di lettura o scrittura su disco.")); }
        Ok(std::fs::rename(&part, &to)?)
    })();
    if done.is_err() { let _ = std::fs::remove_file(&part); }
    done.map(|_| name)
}

/// What is known of a file before it belongs to anything.
pub struct Seen { pub kind: &'static str, pub info: ebook::Info, pub print: String, pub size: u64 }
pub fn look(path: &Path, name: &str) -> Res<Seen> {
    let path = &plain(path.to_path_buf());
    if device(path) || !path.is_file() { return Err(missing()); }
    let kind = ebook::kind(path, name)?;
    let (print, size) = print_of(path)?;
    if size > LARGEST { return Err(big()); }
    Ok(Seen { kind, info: ebook::read(path, kind, name), print, size })
}

pub enum From<'a> { /** Copied into the library. */ Copy(&'a Path), /** Moved into it: it was here only to come in. */ Take(&'a Path), /** Left where it is. */ Link(&'a Path) }
/// Puts a file with an item.
pub fn add(app: &App, book: i64, name: &str, from: From, seen: &Seen) -> Res<Value> {
    catalog::get(&app.db(), book)?;
    let (posto, link) = match from {
        From::Copy(p) => (keep(app, book, seen.kind, p)?, false),
        From::Take(p) => { let n = fresh(book, seen.kind); std::fs::rename(p, folder(app).join(&n))?; (n, false) }
        From::Link(p) => (linked(p)?, true),
    };
    let c = app.db();
    let done = c.execute("INSERT INTO main.digitali (libro_id, posto, collegato, nome, formato, dimensione, impronta, protetto, durata) SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9 WHERE (SELECT count(*) FROM digitali WHERE libro_id = ?1) < ?10",
        params![book, posto, link, called(name, seen.kind), seen.kind, seen.size as i64, seen.print, seen.info.locked, seen.info.secs, MOST]);
    match done {
        Ok(1) => { let id = c.last_insert_rowid(); if ebook::heard(seen.kind) { hours(&c, book, seen.info.secs.unwrap_or(0))?; } one(&c, id).map(told) }
        r => { if !link { let _ = std::fs::remove_file(folder(app).join(&posto)); } Err(r.err().map_or_else(|| Error::new(409, "Numero massimo di file per elemento raggiunto."), Error::from)) }
    }
}

/// An audiobook lasts as long as its files together, unless somebody wrote something else.
fn hours(c: &Connection, book: i64, new: i64) -> Res<()> {
    let all = seconds(c, book)?;
    let mins = |s: i64| if s > 0 { ((s + 30) / 60).max(1) } else { 0 };
    c.execute("UPDATE main.libri SET durata_minuti = ? WHERE id = ? AND tipo_media = 'audiolibro' AND coalesce(durata_minuti, 0) = ? AND ? > 0", params![mins(all), book, mins(all - new), all])?;
    Ok(())
}
fn seconds(c: &Connection, book: i64) -> Res<i64> {
    Ok(rows(c, "SELECT formato, durata FROM digitali WHERE libro_id = ?", &[Sql::Integer(book)])?.iter().filter(|f| ebook::heard(f["formato"].as_str().unwrap_or(""))).filter_map(|f| f["durata"].as_i64()).sum())
}
/// Where a second of a file falls in the whole recording, and how long that is.
pub fn whole_of(c: &Connection, f: &Value, at: i64) -> Res<(i64, i64)> {
    let before: i64 = of(c, f["libro_id"].as_i64().unwrap_or(0))?.iter().filter(|x| x["ascolto"] == true).take_while(|x| x["id"] != f["id"]).filter_map(|x| x["durata"].as_i64()).sum();
    Ok((before + at, seconds(c, f["libro_id"].as_i64().unwrap_or(0))?))
}

/// The items that have this very file, and those that are the same book by code or by title and author.
pub fn twins(c: &Connection, seen: &Seen) -> Res<Vec<Value>> {
    let mut v = rows(c, "SELECT DISTINCT l.id, l.titolo, 'file' AS perche FROM digitali d JOIN libri l ON l.id = d.libro_id WHERE d.impronta = ? AND l.deleted_at IS NULL", &[Sql::Text(seen.print.clone())])?;
    let authors = seen.info.item.get("autori").and_then(Value::as_array).into_iter().flatten().filter(|a| a["ruolo"] == "principale").filter_map(|a| a["nome"].as_str().map(String::from)).collect();
    let row = crate::exchange::Row { book: seen.info.item.clone(), authors, ..Default::default() };
    if let Ok(Some(i)) = crate::exchange::find(c, &row) {
        if !v.iter().any(|x| x["id"] == i) { let b = catalog::get(c, i)?; v.push(json!({ "id": i, "titolo": b["titolo"], "perche": "libro" })); }
    }
    Ok(v)
}

/// What a file would become in the library: its data, its cover, and what is already here.
pub fn proposal(app: &App, path: &Path, name: &str) -> Res<Value> {
    let seen = describe(path, name)?;
    Ok(json!({ "nome": said(name), "formato": seen.kind, "dimensione": seen.size, "protetto": seen.info.locked, "durata": seen.info.secs,
        "libro": seen.info.item, "anteprima": seen.info.cover.as_deref().and_then(crate::pictures::preview), "gia": twins(&app.db(), &seen)? }))
}
/// As `look`, and also the description Calibre and others leave beside a book, which is no book itself.
fn describe(path: &Path, name: &str) -> Res<Seen> {
    if !name.to_lowercase().ends_with(".opf") { return look(path, name); }
    let (print, size) = print_of(path)?;
    let item = if size > ebook::WORDS { return Err(big()) } else { ebook::opf_item(&crate::markup::parse(&crate::markup::decode(&std::fs::read(path)?), false)) };
    if item.get("titolo").and_then(Value::as_str).is_none_or(str::is_empty) { return Err(Error::new(422, "Il file è illeggibile o danneggiato.")); }
    Ok(Seen { kind: "opf", info: ebook::Info { item, ..Default::default() }, print, size })
}
/// Makes the item a file speaks of, with its cover and the file itself.
pub fn create(app: &App, path: &Path, name: &str, from: From) -> Res<Value> {
    let seen = describe(path, name)?;
    let id = crate::routes::save_book(app, None, &Value::Object(seen.info.item.clone()))?["id"].as_i64().unwrap_or(0);
    if seen.kind != "opf" {
        // without its file the item would be one more thing to undo by hand
        if let Err(e) = add(app, id, name, from, &seen) { let c = app.db(); c.execute("DELETE FROM main.libri WHERE id = ?", [id])?; return Err(e); }
    }
    // a cover that cannot be used does not stop the rest
    if let Some(b) = &seen.info.cover { let _ = crate::routes::set_cover(app, id, b); }
    catalog::get(&app.db(), id)
}

// ---- files on their way in -----------------------------------------------------

pub(crate) fn part(app: &App, token: &str) -> Res<PathBuf> {
    if !re!(r"\A[0-9a-f]{32}\z").is_match(token) { return Err(gone()); }
    let p = folder(app).join(format!("arrivo-{token}.parte"));
    if p.is_file() { Ok(p) } else { Err(gone()) }
}
pub(crate) fn begin(app: &App) -> Res<Value> {
    // what was left halfway a day ago nobody will finish
    let mut n = 0;
    for f in std::fs::read_dir(folder(app))?.flatten().filter(|f| f.file_name().to_string_lossy().ends_with(".parte")) {
        if aged(&f, 24 * 3600) { let _ = std::fs::remove_file(f.path()); } else { n += 1; }
    }
    if n >= 1000 { return Err(Error::new(409, "Troppi file in caricamento.")); }
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| Error::new(500, "Errore imprevisto. I dettagli sono nel registro, nella cartella dei dati.").with(json!({ "detail": e.to_string() })))?;
    let token: String = b.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::OpenOptions::new().write(true).create_new(true).open(folder(app).join(format!("arrivo-{token}.parte")))?;
    Ok(json!({ "id": token }))
}
fn aged(f: &std::fs::DirEntry, secs: u64) -> bool { f.metadata().and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d > Duration::from_secs(secs)) }
fn piece(app: &App, token: &str, at: &str, bytes: &[u8]) -> Res<Value> {
    if bytes.len() > PIECE { return Err(big()); }
    let mut f = std::fs::OpenOptions::new().append(true).open(part(app, token)?)?;
    let n = f.metadata()?.len();
    // a piece sent twice, or out of its place, would spoil the file
    if at.parse() != Ok(n) { return Err(Error::new(409, "Caricamento incompleto: riprova.")); }
    if n + bytes.len() as u64 > LARGEST { return Err(big()); }
    f.write_all(bytes)?;
    Ok(json!({ "arrivati": n + bytes.len() as u64 }))
}
/// The file a request speaks of: one that has just come in pieces, or one on this computer.
fn source(app: &App, b: &Value) -> Res<(PathBuf, String, bool)> {
    if let Some(t) = b["arrivo"].as_str() { return Ok((part(app, t)?, b["nome"].as_str().unwrap_or("").into(), true)); }
    let p = PathBuf::from(b["percorso"].as_str().filter(|s| !s.is_empty()).ok_or_else(gone)?);
    if !p.is_absolute() { return Err(gone()); }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok((p, name, false))
}
/// Puts a file with an item, as the request says: `collega` leaves it where it is.
fn put(app: &App, book: i64, b: &Value) -> Res<Value> {
    let (p, name, came) = source(app, b)?;
    let done = look(&p, &name).and_then(|seen| add(app, book, &name, if came { From::Take(&p) } else if b["collega"] == true { From::Link(&p) } else { From::Copy(&p) }, &seen));
    // what was sent and is not wanted does not stay on the disk; a file of this computer is never touched
    if came && done.is_err() { let _ = std::fs::remove_file(&p); }
    done
}

// ---- files on their way out ----------------------------------------------------

/// The part of a file a player asks for: from where, how long. None when it asks for what is not there.
pub fn span(range: &str, size: u64, most: u64) -> Option<(u64, u64)> {
    let (a, z) = range.trim().strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    let (from, to) = match (a.trim().parse::<u64>().ok(), z.trim().parse::<u64>().ok()) {
        (Some(a), z) => (a, z.unwrap_or(u64::MAX).min(size.checked_sub(1)?)),
        (None, Some(n)) if a.trim().is_empty() && n > 0 => (size.saturating_sub(n), size.checked_sub(1)?),
        _ => return None,
    };
    (from <= to).then(|| (from, (to - from + 1).min(most)))
}
/// The head and the part of a file for a page that asked with `range`: what the window, the tests and the home network all send.
pub struct Sent { pub status: u16, pub head: String, pub from: u64, pub len: u64 }
pub fn sent(path: &Path, range: &str, most: u64) -> std::io::Result<Sent> {
    let size = std::fs::metadata(path)?.len();
    Ok(if range.is_empty() { Sent { status: 200, head: "Accept-Ranges: bytes\r\n".into(), from: 0, len: size } } else {
        match span(range, size, most) {
            Some((from, len)) => Sent { status: 206, head: format!("Accept-Ranges: bytes\r\nContent-Range: bytes {from}-{}/{size}\r\n", from + len - 1), from, len },
            None => Sent { status: 416, head: format!("Content-Range: bytes */{size}\r\n"), from: 0, len: 0 },
        }
    })
}
pub fn pour(path: &Path, s: &Sent, to: &mut impl Write) -> std::io::Result<()> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(s.from))?;
    std::io::copy(&mut f.take(s.len), to).map(|_| ())
}
/// The name somebody finds the file with when it is saved.
pub fn nice(f: &Value) -> String { safe_title(f["nome"].as_str().unwrap_or(""), "file") }
/// The file and its name, for the window that opens it with the program of this computer. The system chooses the program
/// by the name: a linked file whose own name says something else, also behind a link of the disk, is not opened.
pub fn file(app: &App, id: i64) -> Res<(String, PathBuf, bool)> {
    let f = one(&app.db(), id)?;
    let (p, k, link) = (there(app, &f)?, f["formato"].as_str().unwrap_or(""), f["collegato"] == 1);
    if link && !(ends(&p, k) && ends(&real(&p)?, k)) { return Err(Error::new(422, "Il nome del file non corrisponde al suo formato: copialo nella biblioteca per aprirlo.")); }
    Ok((called(&nice(&f), k), p, link))
}

/// Whether so many bytes fit where they are going, and something is left for the rest.
pub fn room(to: &Path, bytes: u64) -> Res<()> {
    // a disk that does not say how much is free is tried
    if fs4::available_space(to).is_ok_and(|n| n < bytes.saturating_add(64 << 20)) { return Err(Error::new(507, "Spazio su disco insufficiente.")); }
    Ok(())
}

// ---- keeping house ---------------------------------------------------------------

/// The files of its own a library names. The copies of older versions have no such table.
pub fn names(c: &Connection, into: &mut HashSet<String>) -> Res<()> {
    if c.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'digitali'", [], |r| r.get::<_, i64>(0))? == 0 { return Ok(()); }
    for n in c.prepare("SELECT posto FROM main.digitali WHERE collegato = 0")?.query_map([], |r| r.get::<_, String>(0))? { into.insert(n?); }
    if c.query_row("SELECT count(*) FROM pragma_table_info('digitali', 'main') WHERE name = 'originale'", [], |r| r.get::<_, i64>(0))? == 0 { return Ok(()); }
    for n in c.prepare("SELECT originale FROM main.digitali WHERE originale IS NOT NULL")?.query_map([], |r| r.get::<_, String>(0))? { let n = n?; if is_file(&n) { into.insert(n); } }
    Ok(())
}
/// The same after something that has already been done: a copy that cannot be read does not make it a failure.
pub fn tidy(app: &App, c: &Connection) { if let Err(e) = sweep(app, c) { app.log(&format!("digital files not swept: {} {}", e.msg, e.data)); } }
/// Deletes the files neither the library nor any of its copies names. Never one that is only linked. The tables are those of the
/// library itself: what is hidden from who is asking is not left without an owner.
pub fn sweep(app: &App, c: &Connection) -> Res<()> {
    let mut used = HashSet::new();
    names(c, &mut used)?;
    copies::each(app, |c| names(c, &mut used))?;
    for f in std::fs::read_dir(folder(app))?.flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        // one just written may belong to something that is being saved
        if is_file(&n) && !used.contains(&n) && aged(&f, 3600) { let _ = std::fs::remove_file(f.path()); }
        // what another program was working on goes with the file it came from
        if let Some(m) = re!(r"\A(converte|modifica)-(\d{1,18})(?:-in)?\.[a-z0-9]+\z").captures(&n) {
            let there = &m[1] == "modifica" && c.query_row("SELECT count(*) FROM main.digitali WHERE id = ?", [&m[2]], |r| r.get::<_, i64>(0))? > 0;
            if !there && aged(&f, 86_400) { let _ = std::fs::remove_file(f.path()); }
        }
    }
    Ok(())
}
/// A library that comes from elsewhere names only files of its own folder; the linked ones stay written, and wait to be chosen here.
pub fn tidy_up(c: &Connection) -> Res<()> {
    crate::followed::strip(c)?;
    crate::news::strip(c)?;
    own_originals(c)?;
    for x in rows(c, "SELECT id, posto, collegato, nome, formato FROM digitali", &[])? {
        let (id, k, link) = (x["id"].as_i64(), x["formato"].as_str().unwrap_or(""), x["collegato"] != 0);
        if !ebook::FORMATS.iter().any(|f| f.0 == k) || !link && !is_file(x["posto"].as_str().unwrap_or("")) { c.execute("DELETE FROM main.digitali WHERE id = ?", [id])?; continue; }
        c.execute("UPDATE main.digitali SET nome = ?, collegato = ? WHERE id = ?", params![called(x["nome"].as_str().unwrap_or(""), k), if link { 2 } else { 0 }, id])?;
    }
    Ok(())
}
/// Where a corrected file was linked from is of this computer only: no copy says it, and none is believed.
pub fn own_originals(c: &Connection) -> Res<()> {
    if c.query_row("SELECT count(*) FROM pragma_table_info('digitali', 'main') WHERE name = 'originale'", [], |r| r.get::<_, i64>(0))? == 0 { return Ok(()); }
    for x in rows(c, "SELECT id, originale FROM digitali WHERE originale IS NOT NULL", &[])? { if !is_file(x["originale"].as_str().unwrap_or("")) { c.execute("UPDATE main.digitali SET originale = NULL WHERE id = ?", [x["id"].as_i64()])?; } }
    Ok(())
}
/// The paths that who sits here had already chosen, in the library that is being replaced, need not be chosen again.
pub fn known(here: &Connection, from: &Connection) -> Res<()> {
    for x in rows(here, "SELECT DISTINCT posto, formato FROM digitali WHERE collegato = 1", &[])? {
        let p = x["posto"].as_str().unwrap_or("");
        if !Path::new(p).is_absolute() || p.starts_with("\\\\") || p.starts_with("//") || device(Path::new(p)) { continue; }
        from.execute("UPDATE main.digitali SET collegato = 1 WHERE collegato = 2 AND posto = ? AND formato = ?", params![p, x["formato"].as_str()])?;
    }
    Ok(())
}
/// How many files there are and how much they weigh: those kept here, and those only pointed to.
pub fn weight(c: &Connection) -> Res<Value> {
    Ok(c.query_row("SELECT coalesce(sum(collegato = 0), 0), coalesce(sum(dimensione) FILTER (WHERE collegato = 0), 0), coalesce(sum(collegato <> 0), 0) FROM digitali", [], |r| Ok(json!({ "file": r.get::<_, i64>(0)?, "byte": r.get::<_, i64>(1)?, "collegati": r.get::<_, i64>(2)? })))?)
}

pub fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Reply> {
    let ok = |v: Value| Ok(Reply::Json(200, v));
    let num = |s: &str| s.parse::<i64>().map_err(|_| gone());
    match (m, p) {
        ("GET", []) => ok(weight(&app.db())?),
        ("POST", ["arrivals"]) => Ok(Reply::Json(201, begin(app)?)),
        ("POST", ["arrivals", t]) => ok(piece(app, t, r.q("da"), &r.body)?),
        ("DELETE", ["arrivals", t]) => { std::fs::remove_file(part(app, t)?)?; ok(json!({})) }
        ("POST", []) => { let b = r.json()?; Ok(Reply::Json(201, put(app, b["libro_id"].as_i64().ok_or_else(gone)?, &b)?)) }
        // a file that has just come in, or one of this computer: first what it says, then an item of its own
        ("POST", ["read"]) => { let (p, n, _) = source(app, &r.json()?)?; ok(proposal(app, &p, &n)?) }
        ("POST", ["new"]) => {
            let b = r.json()?;
            let (p, n, came) = source(app, &b)?;
            let done = create(app, &p, &n, if came { From::Take(&p) } else if b["collega"] == true { From::Link(&p) } else { From::Copy(&p) })?;
            if came { let _ = std::fs::remove_file(&p); }
            Ok(Reply::Json(201, done))
        }
        // the words inside the files: looked for, and read a little at a time
        (_, ["search"] | ["index", ..]) => ok(crate::fulltext::route(app, m, p, r)?),
        ("GET", [id]) => { let c = app.db(); let mut f = one(&c, num(id)?)?; f["titolo"] = catalog::get(&c, f["libro_id"].as_i64().unwrap_or(0))?["titolo"].clone(); ok(told(f)) }
        ("PUT", [id]) => {
            let (c, b) = (app.db(), r.json()?);
            let f = one(&c, num(id)?)?;
            let n = said(b["nome"].as_str().unwrap_or(""));
            if n.is_empty() { return Err(Error::new(422, "Il nome è obbligatorio.").with(json!({ "field": "nome" }))); }
            c.execute("UPDATE main.digitali SET nome = ? WHERE id = ?", params![called(&n, f["formato"].as_str().unwrap_or("")), num(id)?])?;
            ok(json!({}))
        }
        // a linked one is only let go of; one of ours stays until no copy of the library names it
        ("DELETE", [id]) => { let c = app.db(); let f = one(&c, num(id)?)?; copies::make(app, &c, "eliminazione")?; c.execute("DELETE FROM main.digitali WHERE id = ?", [f["id"].as_i64()])?; tidy(app, &c); drop(c); crate::fulltext::left(app, f["id"].as_i64().unwrap_or(0)); ok(json!({})) }
        // a linked file that is elsewhere now, or was of another computer: where the reading got to stays
        ("POST", [id, "link"]) => {
            let (p, name, came) = source(app, &r.json()?)?;
            let (f, seen) = (one(&app.db(), num(id)?)?, look(&p, &name)?);
            if came || f["collegato"] == 0 { return Err(Error::new(409, "Questo file è già nella biblioteca.")); }
            if f["formato"] != seen.kind { return Err(Error::new(422, "Il file scelto ha un formato diverso.")); }
            app.db().execute("UPDATE main.digitali SET posto = ?, collegato = 1, dimensione = ?, impronta = ?, protetto = ?, durata = ? WHERE id = ?", params![linked(&p)?, seen.size as i64, seen.print, seen.info.locked, seen.info.secs, num(id)?])?;
            ok(json!({}))
        }
        // a linked file comes to stay
        ("POST", [id, "keep"]) => {
            let f = one(&app.db(), num(id)?)?;
            if f["collegato"] == 0 { return Err(Error::new(409, "Questo file è già nella biblioteca.")); }
            let n = keep(app, f["libro_id"].as_i64().unwrap_or(0), f["formato"].as_str().unwrap_or(""), &there(app, &f)?)?;
            app.db().execute("UPDATE main.digitali SET posto = ?, collegato = 0 WHERE id = ?", params![n, num(id)?])?;
            ok(json!({}))
        }
        // what the file and the library say of the same book, and which of the two is right
        ("GET", [id, "data"]) => { let f = one(&app.db(), num(id)?)?; ok(rewrite::compare(app, &f)?) }
        ("POST", [id, "data"]) => { let f = one(&app.db(), num(id)?)?; ok(rewrite::settle(app, &f, &r.json()?)?) }
        ("GET", [id, "opf"]) => { let f = one(&app.db(), num(id)?)?; rewrite::beside(app, &f) }
        ("POST" | "DELETE", [id, "original"]) => { let f = one(&app.db(), num(id)?)?; rewrite::original(app, &f, m == "POST")?; ok(json!({})) }
        (_, [_, "convert" | "editor"]) => ok(crate::program::route(app, m, &[&["digital"], p].concat(), r)?),
        (_, [id, "source" | "check" | "preview"]) => ok(crate::edit::route(app, m, num(id)?, p[1], r)?),
        ("GET", [id, "file"]) => { let f = one(&app.db(), num(id)?)?; Ok(Reply::Disk { name: nice(&f), mime: ebook::mime(f["formato"].as_str().unwrap_or("")).into(), path: there(app, &f)? }) }
        (_, [id, rest @ ..]) => crate::reader::route(app, m, num(id)?, rest, r),
        _ => Err(gone()),
    }
}

/// Whether the whole copies carry these files too: yes, until somebody says no.
pub fn in_copies(c: &Connection) -> Res<bool> { Ok(db::setting(c, "copia_digitali")?.as_deref() != Some("no")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_path_is_written_as_the_others_write_it() {
        for (a, b) in [(r"\\?\C:\Libri\a.epub", r"C:\Libri\a.epub"), (r"\\?\UNC\nas\Libri\a.epub", r"\\nas\Libri\a.epub"), (r"\\?\Volume{1-2}\a", r"\\?\Volume{1-2}\a"), ("/Users/a.epub", "/Users/a.epub")] { assert_eq!(plain(a.into()), PathBuf::from(b)); }
        assert!(!device(&plain(r"\\?\C:\Libri\a.epub".into())) && device(Path::new(r"\\?\Volume{1-2}\a")) && device(Path::new(r"\\.\COM1")));
    }
}
