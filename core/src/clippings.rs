//! What was highlighted on a Kindle or on a Kobo comes into the diary of who is reading. The file of the reader is only read;
//! book by book the page is told where each highlight would go before anything is written; and nothing comes in twice.
use crate::{catalog, copies, digital, ereaders, isbn, readers, routes::tx, text, App, Error, Req, Res};
use rusqlite::{params, types::ValueRef, Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Years of reading make a file of a few megabytes; the database of a Kobo holds its whole shop.
const TEXT_MOST: u64 = 64 << 20;
const DB_MOST: u64 = 2 << 30;
/// The marks of one file, and the letters of each: as many as a highlight made in the program may have.
const MARKS: usize = 200_000;
const LONG: usize = 10_000;

#[derive(Clone, Copy, PartialEq)]
enum Kind { Quote, Note }
/// The note written on a highlight. Where it stood on the reader stays its own: it is known again also when the highlight changes.
struct Beside { words: String, when: Option<String>, at: String }
/// `at` is the place as the reader gives it, for telling the same mark again; `page` is what a person reads.
struct Mark { kind: Kind, page: Option<String>, from: Option<i64>, to: Option<i64>, when: Option<String>, words: String, at: String, note: Option<Beside> }
struct Volume { title: String, author: String, isbn: Option<String>, marks: Vec<Mark> }
#[derive(Default)]
struct Seen { kind: &'static str, books: Vec<Volume>, bookmarks: usize, odd: usize, cut: usize, twice: usize }

fn not_this() -> Error { Error::new(422, "Nel file non ci sono evidenziazioni: serve «My Clippings.txt» di un Kindle o «KoboReader.sqlite» di un Kobo.") }
fn words(s: &str) -> Vec<String> { text::fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() }
fn cut(s: &str) -> String { text::trim(s).chars().take(LONG).collect() }
/// A title or a name without what changes from one writing to another: capitals, accents, signs.
fn key(s: &str) -> String { words(s).join(" ") }

// ---- Kindle ----------------------------------------------------------------------
// "My Clippings.txt": entries closed by a line of equals signs; the title with the author in brackets, a line that begins
// with a dash and says what, where and when with bars between, an empty line, the words. The bars, the numbers and the
// order are the same on every Kindle; the words are those of its language.

/// None is a bookmark, which is not taken.
const KINDS: [(&[&str], Option<Kind>); 3] = [
    (&["bookmark", "segnalibro", "signet", "lesezeichen", "marcador"], None),
    (&["note", "nota", "notiz"], Some(Kind::Note)),
    (&["highlight", "evidenziazione", "surlignement", "surlignage", "markierung", "subrayado", "resaltado"], Some(Kind::Quote)),
];
const PAGE: [&str; 3] = ["page", "pagina", "seite"];
const PLACE: [&str; 6] = ["location", "loc", "posizione", "emplacement", "position", "posicion"];
/// English, Italian, French, German and Spanish, as `text::fold` leaves them.
const MONTHS: [&[&str]; 12] = [
    &["january", "gennaio", "janvier", "januar", "enero"], &["february", "febbraio", "fevrier", "februar", "febrero"], &["march", "marzo", "mars", "marz"],
    &["april", "aprile", "avril", "abril"], &["may", "maggio", "mai", "mayo"], &["june", "giugno", "juin", "juni", "junio"],
    &["july", "luglio", "juillet", "juli", "julio"], &["august", "agosto", "aout"], &["september", "settembre", "septembre", "septiembre", "setiembre"],
    &["october", "ottobre", "octobre", "oktober", "octubre"], &["november", "novembre", "noviembre"], &["december", "dicembre", "decembre", "dezember", "diciembre"],
];

/// The day in "Added on Monday, March 3, 2014 10:15:22 AM". A date of numbers alone can be read two ways, and is not read at all,
/// unless the year comes first.
fn day(s: &str) -> Option<String> {
    let good = |y: &str, m: usize, d: &str| -> Option<String> { let d: u32 = d.parse().ok()?; Some(format!("{y}-{m:02}-{d:02}")).filter(|x| catalog::is_date(x)) };
    if let Some(m) = re!(r"((?:19|20)\d{2})\s*(?:-|年)\s*(\d{1,2})\s*(?:-|月)\s*(\d{1,2})").captures(s) { return good(&m[1], m[2].parse().ok()?, &m[3]); }
    let w = words(&re!(r"\d{1,2}:\d{2}(?::\d{2})?").replace_all(s, " "));
    let month = w.iter().find_map(|x| MONTHS.iter().position(|m| m.contains(&x.as_str())))? + 1;
    let mut numbers = w.iter().filter(|x| x.bytes().all(|b| b.is_ascii_digit()));
    let year = numbers.clone().find(|x| x.len() == 4)?;
    good(year, month, numbers.find(|x| x.len() <= 2)?)
}

/// "Title (Author)": the author is the last pair of brackets, which may hold others.
fn named(line: &str) -> (String, String) {
    let s = text::collapse(&line.replace('\u{feff}', ""));
    if s.ends_with(')') {
        let (mut deep, mut open) = (0, None);
        for (i, c) in s.char_indices().rev() {
            if c == ')' { deep += 1; } else if c == '(' { deep -= 1; if deep == 0 { open = Some(i); break; } }
        }
        if let Some(i) = open.filter(|i| !s[..*i].trim().is_empty()) { return (s[..i].trim().into(), s[i + 1..s.len() - 1].trim().into()); }
    }
    (s, String::new())
}

struct Told { kind: Option<Kind>, page: Option<String>, place: Option<(i64, i64)>, when: Option<String> }
/// The line that begins with a dash. `empty`: with no words under it, what nobody can name is a bookmark.
fn told(meta: &str, empty: bool) -> Told {
    let mut parts: Vec<&str> = meta.trim_start_matches(['-', ' ']).split('|').map(str::trim).collect();
    // the last piece is the day when it has an hour, or a date that can be read: a place may look like a year
    let dated = parts.len() > 1 && parts.last().is_some_and(|p| re!(r"\d{1,2}:\d{2}").is_match(p) || day(p).is_some());
    let when = if dated { parts.pop().and_then(day) } else { None };
    let first = words(parts[0]);
    let kind = KINDS.iter().find(|k| first.iter().any(|w| k.0.contains(&w.as_str()))).map_or(if empty { None } else { Some(Kind::Quote) }, |k| k.1);
    let (mut page, mut place) = (None, None);
    for (i, p) in parts.iter().enumerate() {
        let Some(m) = re!(r"(\d{1,9})(?:\s*[-\u{2013}]\s*(\d{1,9}))?").captures(p) else { continue };
        let w = words(p);
        let has = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
        // of two places the first is the page: so it is in every language
        if has(&PAGE) || (!has(&PLACE) && parts.len() > 1 && i == 0) { page.get_or_insert_with(|| m[1].to_string()); continue; }
        if place.is_some() { continue; }
        let a: i64 = m[1].parse().unwrap_or(0);
        let mut b = m.get(2).and_then(|x| x.as_str().parse().ok()).unwrap_or(a);
        // "1210-12" is how the first Kindles wrote 1210-1212
        if b < a { let (x, y) = (a.to_string(), b.to_string()); if y.len() < x.len() { b = format!("{}{y}", &x[..x.len() - y.len()]).parse().unwrap_or(a); } }
        place = Some((a, b.max(a)));
    }
    Told { kind, page, place, when }
}

fn kindle(s: &str) -> Seen {
    let mut seen = Seen { kind: "kindle", ..Default::default() };
    let (mut index, mut entry, mut n): (HashMap<(String, String), usize>, Vec<&str>, usize) = (HashMap::new(), vec![], 0);
    for line in s.lines().chain(std::iter::once("==========")) {
        if line.len() < 8 || !line.bytes().all(|b| b == b'=') { entry.push(line); continue; }
        let lines: Vec<&str> = std::mem::take(&mut entry).into_iter().skip_while(|l| l.replace('\u{feff}', "").trim().is_empty()).collect();
        if lines.is_empty() { continue; }
        n += 1;
        if n > MARKS { break; }
        let Some(meta) = lines.get(1).map(|m| m.trim()).filter(|m| m.starts_with('-')) else { seen.odd += 1; continue };
        let said = cut(&lines[2..].join("\n"));
        let t = told(meta, said.is_empty());
        let Some(kind) = t.kind else { seen.bookmarks += 1; continue };
        // a picture, or nothing at all
        if said.is_empty() { seen.odd += 1; continue; }
        // what the publisher does not let out comes as a sentence of the reader between angle brackets
        if kind == Kind::Quote && said.starts_with('<') && said.ends_with('>') && !said.contains('\n') { seen.cut += 1; continue; }
        let (title, author) = named(lines[0]);
        if title.is_empty() { seen.odd += 1; continue; }
        let i = *index.entry((key(&title), key(&author))).or_insert_with(|| { seen.books.push(Volume { title, author, isbn: None, marks: vec![] }); seen.books.len() - 1 });
        let at = match (&t.place, &t.page) { (Some(p), _) => format!("l{}", p.0), (None, Some(p)) => format!("p{p}"), _ => String::new() };
        seen.books[i].marks.push(Mark { kind, page: t.page, from: t.place.map(|p| p.0), to: t.place.map(|p| p.1), when: t.when, words: said, at, note: None });
    }
    for b in &mut seen.books { b.marks = settle(std::mem::take(&mut b.marks), &mut seen.twice); }
    seen.books.retain(|b| !b.marks.is_empty());
    seen
}

/// A highlight made longer stays in the file as it was and comes again as it is: of two at the same place, the one that holds
/// the other is kept. A note is of the highlight it was written on, and its last wording is the one that counts.
fn settle(marks: Vec<Mark>, twice: &mut usize) -> Vec<Mark> {
    let (mut out, mut plain): (Vec<Option<Mark>>, Vec<String>) = (vec![], vec![]);
    let (mut at, mut notes): (HashMap<String, Vec<usize>>, HashMap<String, usize>) = (HashMap::new(), HashMap::new());
    for m in marks {
        let f = key(&m.words);
        if m.kind == Kind::Note && !m.at.is_empty() {
            if let Some(&i) = notes.get(&m.at) { out[i] = Some(m); plain[i] = f; *twice += 1; continue; }
            notes.insert(m.at.clone(), out.len());
        }
        let keys: Vec<String> = match (m.kind, m.from, m.to, &m.page) {
            (Kind::Quote, Some(a), Some(b), _) => vec![format!("s{a}"), format!("e{b}")],
            (Kind::Quote, _, _, Some(p)) => vec![format!("p{p}")],
            _ => vec![],
        };
        let old = keys.iter().flat_map(|k| at.get(k).into_iter().flatten().copied()).find(|&i| !f.is_empty() && !plain[i].is_empty() && (plain[i].contains(&f) || f.contains(&plain[i])));
        if let Some(i) = old {
            *twice += 1;
            if f.len() >= plain[i].len() {
                for k in keys { let v = at.entry(k).or_default(); if !v.contains(&i) { v.push(i); } }
                out[i] = Some(m);
                plain[i] = f;
            }
            continue;
        }
        for k in keys { at.entry(k).or_default().push(out.len()); }
        out.push(Some(m));
        plain.push(f);
    }
    // the highlights by where they begin, to find the one a note stands in
    let mut spans: Vec<(i64, i64, usize)> = out.iter().enumerate().filter_map(|(i, m)| { let m = m.as_ref()?; (m.kind == Kind::Quote).then_some((m.from?, m.to?, i)) }).collect();
    spans.sort();
    for i in 0..out.len() {
        let (place, page) = match &out[i] { Some(m) if m.kind == Kind::Note => (m.from, m.page.clone()), _ => continue };
        let host = match (place, page) {
            // a Kindle writes the note at the end of what was highlighted
            (Some(l), _) => { let end = spans.partition_point(|s| s.0 <= l); let near = &spans[end.saturating_sub(64)..end]; near.iter().rev().find(|s| s.1 == l).or_else(|| near.iter().rev().find(|s| s.1 >= l)).map(|s| s.2) }
            (None, Some(p)) => at.get(&format!("p{p}")).filter(|v| v.len() == 1).map(|v| v[0]),
            _ => None,
        };
        let Some(h) = host.filter(|&h| out[h].as_ref().is_some_and(|q| q.note.is_none())) else { continue };
        if let (Some(n), Some(q)) = (out[i].take(), out[h].as_mut()) { q.note = Some(Beside { words: n.words, when: n.when, at: n.at }); }
    }
    out.into_iter().flatten().collect()
}

// ---- Kobo ------------------------------------------------------------------------
// ".kobo/KoboReader.sqlite": `Bookmark` has a row for each highlight (`Text`), with the note written on it (`Annotation`),
// and for each folded corner; `content` has the title, the author and the ISBN of the volume a row names.

fn word(r: &rusqlite::Row, i: usize) -> String {
    match r.get_ref(i) { Ok(ValueRef::Text(t)) => String::from_utf8_lossy(t).into_owned(), Ok(ValueRef::Integer(n)) => n.to_string(), _ => String::new() }
}
/// Reads a database that is a copy of one's own: nothing is written beside it, whatever the way the reader keeps it.
fn kobo(copy: &Path) -> Res<Seen> {
    let odd = || Error::new(422, "Il database del Kobo è illeggibile o danneggiato.");
    let url = url::Url::from_file_path(std::path::absolute(copy)?).map_err(|_| odd())?;
    let c = Connection::open_with_flags(format!("{url}?immutable=1"), OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_URI).map_err(|_| odd())?;
    let read = || -> rusqlite::Result<Option<Seen>> {
        c.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA query_only = ON;")?;
        // tables, and not questions made to look like them
        let cols = |t: &str| -> rusqlite::Result<Vec<String>> { c.prepare("SELECT lower(p.name) FROM sqlite_master m JOIN pragma_table_info(m.name) p WHERE m.type = 'table' AND lower(m.name) = lower(?)")?.query_map([t], |r| r.get(0))?.collect() };
        let (marks, content) = (cols("Bookmark")?, cols("content")?);
        let has = |l: &[String], k: &str| l.iter().any(|x| x == &k.to_lowercase());
        if !["VolumeID", "Text"].iter().all(|k| has(&marks, k)) || !["ContentID", "Title"].iter().all(|k| has(&content, k)) { return Ok(None); }
        // a reader of some years ago lacks some of the columns
        let col = |k: &str, or: &str| if has(&marks, k) { format!("b.{k}") } else { or.to_string() };
        let of = |k: &'static str| if has(&content, k) { k } else { "NULL" };
        let mut info = c.prepare(&format!("SELECT substr(Title, 1, 500), substr({}, 1, 500), substr({}, 1, 40) FROM content WHERE ContentID = ?1{} LIMIT 1", of("Attribution"), of("ISBN"), if has(&content, "ContentType") { " AND ContentType IN (6, '6')" } else { "" }))?;
        let date = col("DateCreated", "''");
        let mut st = c.prepare(&format!("SELECT b.VolumeID, substr(b.Text, 1, {n}), substr({}, 1, {n}), substr({date}, 1, 10), {}, substr({}, 1, 200), substr({}, 1, 2000), substr({}, 1, 2000), {} FROM Bookmark b ORDER BY b.VolumeID, {date}, b.rowid LIMIT {MARKS}",
            col("Annotation", "''"), col("Hidden", "0"), col("BookmarkID", "''"), col("ContentID", "''"), col("StartContainerPath", "''"), col("StartOffset", "''"), n = LONG))?;
        let mut seen = Seen { kind: "kobo", ..Default::default() };
        let mut index: HashMap<(String, String, Option<String>), usize> = HashMap::new();
        let mut of_volume: HashMap<String, usize> = HashMap::new();
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let (vol, said, note, hidden) = (word(r, 0), cut(&word(r, 1)), cut(&word(r, 2)), word(r, 4));
            if vol.is_empty() || hidden == "1" || hidden.eq_ignore_ascii_case("true") { continue; }
            // a folded corner, or a drawing of the pen
            if said.is_empty() && note.is_empty() { seen.bookmarks += 1; continue; }
            let i = match of_volume.get(&vol) {
                Some(&i) => i,
                None => {
                    let (mut title, author, code) = info.query_row([&vol], |r| Ok((text::collapse(&word(r, 0)), text::collapse(&word(r, 1)), word(r, 2)))).optional()?.unwrap_or_default();
                    // a book that is no longer on the reader: its file had a name
                    if title.is_empty() { title = digital_name(&vol); }
                    let code = match isbn::variants(&code) { (_, Some(x)) | (Some(x), None) => Some(x), _ => None };
                    let i = *index.entry((key(&title), key(&author), code.clone())).or_insert_with(|| { seen.books.push(Volume { title, author, isbn: code, marks: vec![] }); seen.books.len() - 1 });
                    of_volume.insert(vol.clone(), i);
                    i
                }
            };
            let (id, part, path, offset) = (word(r, 5), word(r, 6), word(r, 7), word(r, 8));
            let at = if path.is_empty() && offset.is_empty() { id } else { format!("{}|{path}|{offset}", part.strip_prefix(&vol).unwrap_or(&part)) };
            let when = Some(word(r, 3)).filter(|d| catalog::is_date(d));
            let whole = |kind, words: String, note| Mark { kind, page: None, from: None, to: None, when: when.clone(), words, at: at.clone(), note };
            seen.books[i].marks.push(if said.is_empty() { whole(Kind::Note, note, None) } else { let beside = (!note.is_empty()).then(|| Beside { words: note, when: when.clone(), at: at.clone() }); whole(Kind::Quote, said, beside) });
        }
        Ok(Some(seen))
    };
    read().map_err(|_| odd())?.ok_or_else(not_this)
}
/// "file:///mnt/onboard/Dir/My%20book.epub" is "My book".
fn digital_name(volume: &str) -> String {
    let b = volume.rsplit('/').next().unwrap_or(volume).as_bytes();
    let (mut plain, mut i) = (vec![], 0);
    while i < b.len() {
        match b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()).filter(|_| b[i] == b'%') { Some(x) => { plain.push(x); i += 3; } None => { plain.push(b[i]); i += 1; } }
    }
    let name = String::from_utf8_lossy(&plain).into_owned();
    let name = match name.rfind('.') { Some(i) if i > 0 && name.len() - i <= 6 => name[..i].to_string(), _ => name };
    text::collapse(&name)
}

// ---- the file --------------------------------------------------------------------

/// Where the highlights are, as the request names it: a reader on the cable, a file that has just been sent, a file of this
/// computer. With it its name, and whether it is a copy of one's own (which goes away when it has done its work).
fn source(app: &App, b: &Value) -> Res<(PathBuf, String, bool, Value)> {
    if let Some(id) = b["lettore"].as_str() {
        let (_, name, path) = ereaders::highlights(app)?.into_iter().find(|r| r.0 == id).ok_or_else(|| Error::new(409, "Il lettore non è collegato."))?;
        return Ok((path, name, false, json!({ "lettore": id })));
    }
    if let Some(t) = b["arrivo"].as_str() {
        let name: String = text::collapse(b["nome"].as_str().unwrap_or("")).chars().take(200).collect();
        return Ok((digital::part(app, t)?, name.clone(), true, json!({ "arrivo": t, "nome": name })));
    }
    let p = PathBuf::from(b["percorso"].as_str().filter(|s| !s.is_empty()).ok_or_else(digital::gone)?);
    if !p.is_absolute() || !p.is_file() { return Err(digital::gone()); }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok((p.clone(), name, false, json!({ "percorso": p })))
}

fn read(app: &App, path: &Path, came: bool) -> Res<Seen> {
    use std::io::Read;
    let n = std::fs::metadata(path)?.len();
    let mut head = vec![];
    std::fs::File::open(path)?.take(16).read_to_end(&mut head)?;
    if head != b"SQLite format 3\0" {
        if n > TEXT_MOST { return Err(Error::new(413, "Il file è troppo grande.")); }
        let bytes = std::fs::read(path)?;
        let words = match encoding_rs::Encoding::for_bom(&bytes) { Some((e, _)) => e.decode(&bytes).0.into_owned(), None => String::from_utf8_lossy(&bytes).into_owned() };
        let seen = kindle(&words);
        return if seen.books.is_empty() && seen.bookmarks == 0 && seen.cut == 0 { Err(not_this()) } else { Ok(seen) };
    }
    if n > DB_MOST { return Err(Error::new(413, "Il file è troppo grande.")); }
    // what was sent is already a copy of one's own
    if came { return kobo(path); }
    // the reader may still be writing: what it has not put in its database yet stands beside it
    let busy = |end: &str| { let mut p = path.as_os_str().to_owned(); p.push(end); std::fs::metadata(p).is_ok_and(|m| m.len() > 0) };
    if busy("-wal") || busy("-journal") { return Err(Error::new(409, "Il database del Kobo è in uso: scollega il lettore, ricollegalo e riprova.")); }
    digital::room(&app.dir, n)?;
    let token = digital::begin(app)?;
    let copy = digital::part(app, token["id"].as_str().unwrap_or(""))?;
    let seen = std::fs::copy(path, &copy).map_err(Error::from).and_then(|_| kobo(&copy));
    let _ = std::fs::remove_file(&copy);
    seen
}

// ---- which record ----------------------------------------------------------------

/// Without what a shop adds in brackets at the end: "(Italian Edition)", the name of the series.
fn bare(s: &str) -> &str {
    let mut s = s.trim();
    while let Some(open) = s.ends_with(')').then(|| s.rfind('(')).or_else(|| s.ends_with(']').then(|| s.rfind('['))).flatten().filter(|i| *i > 0) { s = s[..open].trim(); }
    s
}
/// Before the subtitle. A point closes a title only after a word of some length: "Mr. Mercedes" is one title.
fn head(s: &str) -> &str {
    match [": ", " - ", " \u{2013} ", " \u{2014} ", ". "].iter().filter_map(|x| s.find(x)).min() { Some(i) if s[..i].chars().filter(|c| c.is_alphanumeric()).count() >= 4 => &s[..i], _ => s }
}
/// The same person in both, whatever the order of the names: "Eco, Umberto", "Umberto Eco", "N. Gaiman; T. Pratchett".
fn agree(of_reader: &str, of_record: &[String]) -> Option<bool> {
    let mine = words(&of_reader.replace('.', " "));
    if mine.is_empty() || of_record.is_empty() { return None; }
    Some(of_record.iter().any(|a| { let w = words(&a.replace('.', " ")); !w.is_empty() && (w.iter().all(|x| mine.contains(x)) || mine.iter().all(|x| w.contains(x))) }))
}

/// What this person has already taken, and the record it is in. What stands in a record of the trash can come in again.
fn held(c: &Connection) -> Res<HashMap<String, i64>> {
    let mut st = c.prepare("SELECT a.origine, a.libro_id FROM appunti a JOIN libri l ON l.id = a.libro_id WHERE a.origine IS NOT NULL AND l.deleted_at IS NULL")?;
    let all = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(all)
}
struct Record { authors: Vec<String>, shown: Value }
/// The records one may see, read once: by what their titles become, and by their numbers.
struct Shelf { all: HashMap<i64, Record>, titles: HashMap<String, Vec<(i64, bool)>>, codes: HashMap<String, Vec<i64>>, held: HashMap<String, i64> }
impl Shelf {
    fn load(c: &Connection) -> Res<Shelf> {
        let mut s = Shelf { all: HashMap::new(), titles: HashMap::new(), codes: HashMap::new(), held: HashMap::new() };
        for b in catalog::rows(c, "SELECT id, titolo, sottotitolo, isbn10, isbn13, ean, copertina, tipo_media, anno_pubblicazione FROM libri WHERE deleted_at IS NULL ORDER BY id", &[])? {
            let (Some(id), title, sub) = (b["id"].as_i64(), b["titolo"].as_str().unwrap_or(""), b["sottotitolo"].as_str().unwrap_or("")) else { continue };
            let mut put = |k: String, whole: bool| if !k.is_empty() { let v = s.titles.entry(k).or_default(); if !v.iter().any(|x| x.0 == id) { v.push((id, whole)); } };
            put(key(title), true);
            if !sub.is_empty() { put(key(&format!("{title} {sub}")), true); }
            put(key(bare(title)), true);
            put(key(head(bare(title))), false);
            for k in ["isbn10", "isbn13", "ean"] {
                let (ten, thirteen) = isbn::variants(b[k].as_str().unwrap_or(""));
                for code in [ten, thirteen].into_iter().flatten() { let v = s.codes.entry(code).or_default(); if !v.contains(&id) { v.push(id); } }
            }
            s.all.insert(id, Record { authors: vec![], shown: b });
        }
        for a in catalog::rows(c, "SELECT j.libro_id, a.nome FROM libri_autori j JOIN autori a ON a.id = j.autore_id ORDER BY j.libro_id, j.ordine", &[])? {
            if let (Some(r), Some(n)) = (a["libro_id"].as_i64().and_then(|i| s.all.get_mut(&i)), a["nome"].as_str()) { r.authors.push(n.to_string()); }
        }
        for r in s.all.values_mut() { r.shown["autore"] = json!(r.authors.join(", ")); }
        s.held = held(c)?;
        Ok(s)
    }
    fn shown(&self, ids: &[i64]) -> Vec<Value> { ids.iter().filter_map(|i| self.all.get(i).map(|r| r.shown.clone())).collect() }
    /// The record a book of the reader is, how sure, and the others it could be. Two that fit as well as each other are
    /// both shown and neither is chosen.
    fn find(&self, v: &Volume, prints: &[String]) -> (Option<i64>, Option<&'static str>, Vec<i64>) {
        let mut already: Vec<i64> = prints.iter().filter_map(|p| self.held.get(p).copied()).collect();
        already.sort();
        already.dedup();
        if let [one] = already[..] { return (Some(one), Some("gia"), vec![]); }
        if let Some(code) = &v.isbn {
            let (ten, thirteen) = isbn::variants(code);
            let mut ids: Vec<i64> = [ten, thirteen].iter().flatten().filter_map(|k| self.codes.get(k)).flatten().copied().collect();
            ids.sort();
            ids.dedup();
            match ids[..] { [one] => return (Some(one), Some("isbn"), vec![]), [] => {} _ => return (None, None, ids) }
        }
        let (full, short) = (key(&v.title), key(bare(&v.title)));
        // sure: the whole title and the author; to be looked at: the title without an author to compare, or only its beginning
        let (mut sure, mut maybe, mut other): (Vec<i64>, Vec<i64>, Vec<i64>) = (vec![], vec![], vec![]);
        for (k, mine) in [(&full, true), (&short, true), (&key(head(bare(&v.title))), false)] {
            for &(id, theirs) in self.titles.get(k).into_iter().flatten() {
                if sure.contains(&id) || maybe.contains(&id) || other.contains(&id) { continue; }
                match (mine && theirs, agree(&v.author, &self.all[&id].authors)) { (true, Some(true)) => sure.push(id), (true, None) | (false, Some(true)) => maybe.push(id), (true, Some(false)) => other.push(id), _ => {} }
            }
        }
        for l in [&mut sure, &mut maybe, &mut other] { l.sort(); }
        match (sure.len(), maybe.len()) {
            (1, _) => (Some(sure[0]), Some("titolo_autore"), vec![]),
            (0, 1) => (Some(maybe[0]), Some("da_controllare"), other),
            (0, _) => (None, None, maybe.into_iter().chain(other).collect()),
            _ => (None, None, sure),
        }
    }
}

/// What a mark was on the reader, in few letters: the same one read again from the same reader has the same.
fn print(kind: &str, who: &str, v: &Volume, what: &str, at: &str, said: &str) -> String {
    // the place is enough for a note, whose words change; two highlights may begin at the same place of a Kindle
    let said: String = if at.is_empty() { key(said) } else if what == "n" { String::new() } else { key(said).chars().take(48).collect() };
    let mut h = Sha256::new();
    h.update(format!("1\n{kind}\n{who}\n{}\n{}\n{what}\n{at}\n{said}", key(&v.title), key(&v.author)));
    h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}
/// A mark as a row of the diary: what it was on the reader, whether it is a quotation, its words, its day.
struct Line<'a> { print: String, quote: bool, words: &'a str, when: &'a Option<String> }
fn lines<'a>(kind: &str, who: &str, v: &'a Volume, m: &'a Mark) -> Vec<Line<'a>> {
    let what = if m.kind == Kind::Quote { "q" } else { "n" };
    let mut l = vec![Line { print: print(kind, who, v, what, &m.at, &m.words), quote: m.kind == Kind::Quote, words: &m.words, when: &m.when }];
    if let Some(n) = &m.note { l.push(Line { print: print(kind, who, v, "n", &n.at, &n.words), quote: false, words: &n.words, when: &n.when }); }
    l
}
/// The name by which the choices of the page call a book of the reader.
fn name_of(v: &Volume) -> String {
    let mut h = Sha256::new();
    h.update(format!("{}\n{}\n{}", key(&v.title), key(&v.author), v.isbn.as_deref().unwrap_or("")));
    h.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect()
}
fn code(c: &Connection) -> Res<String> {
    Ok(match readers::id() { Some(i) => c.query_row("SELECT codice FROM main.lettori WHERE id = ?", [i], |r| r.get(0))?, None => String::new() })
}

/// What there is in a file, book by book, before anything of it comes in.
fn look(app: &App, b: &Value) -> Res<Value> {
    let (path, name, came, from) = source(app, b)?;
    let seen = match read(app, &path, came) { Ok(s) => s, Err(e) => { if came { let _ = std::fs::remove_file(&path); } return Err(e); } };
    let c = app.db();
    let (shelf, who) = (Shelf::load(&c)?, code(&c)?);
    let mut sum = [0usize; 5];
    let mut books: Vec<(Option<String>, Value)> = vec![];
    for v in &seen.books {
        let all: Vec<Line> = v.marks.iter().flat_map(|m| lines(seen.kind, &who, v, m)).collect();
        let prints: Vec<String> = all.iter().map(|l| l.print.clone()).collect();
        let (quotes, here, undated) = (all.iter().filter(|l| l.quote).count(), prints.iter().filter(|p| shelf.held.contains_key(*p)).count(), all.iter().filter(|l| l.when.is_none()).count());
        let (found, sure, others) = shelf.find(v, &prints);
        for (i, n) in [quotes, all.len() - quotes, all.len() - here, here, undated].into_iter().enumerate() { sum[i] += n; }
        let sample: String = v.marks.iter().find(|m| m.kind == Kind::Quote).or(v.marks.first()).map(|m| text::collapse(&m.words).chars().take(160).collect()).unwrap_or_default();
        books.push((v.marks.iter().filter_map(|m| m.when.clone()).max(), json!({ "chiave": name_of(v), "titolo": v.title, "autore": v.author, "isbn": v.isbn, "evidenziazioni": quotes, "note": all.len() - quotes, "nuove": all.len() - here, "presenti": here, "senza_data": undated,
            "esempio": sample, "scheda": found.and_then(|i| shelf.shown(&[i]).pop()), "certezza": sure, "candidate": shelf.shown(&others) })));
    }
    // what was read last comes first
    books.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(json!({ "fonte": from, "tipo": seen.kind, "nome": name, "libri": books.into_iter().map(|b| b.1).collect::<Vec<_>>(),
        "totali": { "evidenziazioni": sum[0], "note": sum[1], "nuove": sum[2], "presenti": sum[3], "senza_data": sum[4], "segnalibri": seen.bookmarks, "illeggibili": seen.odd, "limite": seen.cut, "doppie": seen.twice } }))
}

/// Takes the books the page chose, each into the record it named or into a new one; the others stay out. What is already
/// in the diary is not written again. The answer has what `undo` needs to take everything back.
fn import(app: &App, b: &Value) -> Res<Value> {
    let (path, _, came, _) = source(app, &b["fonte"])?;
    let seen = read(app, &path, came)?;
    let picks = b["scelte"].as_object().cloned().unwrap_or_default();
    copies::make(app, &app.db(), "importazione")?;
    let today = catalog::today();
    let done = tx(app, |c| {
        let (who, mut held) = (code(c)?, held(c)?);
        let (mut notes, mut made, mut new, mut here, mut skipped): (Vec<i64>, Vec<i64>, usize, usize, usize) = (vec![], vec![], 0, 0, 0);
        let mut put = c.prepare("INSERT INTO main.appunti (libro_id, testo, pagina, quando, citazione, da_file, lettore_id, origine) VALUES (?, ?, ?, ?, ?, 1, ?, ?)")?;
        for v in &seen.books {
            let pick = picks.get(&name_of(v)).unwrap_or(&Value::Null);
            let book = if pick["nuova"] == true {
                let authors: Vec<Value> = crate::names::split(&v.author).iter().map(|a| json!({ "nome": a })).collect();
                let mut item = json!({ "titolo": bare(&v.title), "autori": authors });
                if let Some(code) = &v.isbn { item[if code.len() == 13 { "isbn13" } else { "isbn10" }] = json!(code); }
                let id = catalog::save(c, None, &item)?;
                made.push(id);
                id
            } else if let Some(id) = pick["scheda"].as_i64() {
                catalog::get(c, id)?;
                id
            } else { skipped += 1; continue };
            for m in &v.marks {
                // a Kindle without pages says where with a number of its own
                let page = m.page.clone().or(m.from.map(|l| format!("pos. {l}")));
                for l in lines(seen.kind, &who, v, m) {
                    if held.contains_key(&l.print) { here += 1; continue; }
                    put.execute(params![book, l.words, page, l.when.as_deref().unwrap_or(&today), l.quote, readers::id(), l.print])?;
                    notes.push(c.last_insert_rowid());
                    held.insert(l.print, book);
                    new += 1;
                }
            }
        }
        Ok(json!({ "aggiunte": new, "presenti": here, "saltati": skipped, "schede": made.len(), "annulla": { "appunti": notes, "libri": made } }))
    })?;
    if came { let _ = std::fs::remove_file(&path); }
    Ok(done)
}

/// Takes back an import: the rows it wrote, of who is asking, and the records it made, unless something else is in them by now.
/// A record goes to the trash, from where it can come back.
fn undo(app: &App, b: &Value) -> Res<Value> {
    let numbers = |v: &Value| v.as_array().into_iter().flatten().filter_map(Value::as_i64).take(MARKS * 2).collect::<Vec<_>>();
    let (notes, books) = (numbers(&b["appunti"]), numbers(&b["libri"]));
    tx(app, |c| {
        let (mut n, mut gone) = (0, 0);
        for part in notes.chunks(500) {
            n += c.execute(&format!("DELETE FROM main.appunti WHERE origine IS NOT NULL AND lettore_id IS ?1 AND id IN ({})", part.iter().map(i64::to_string).collect::<Vec<_>>().join(",")), [readers::id()])?;
        }
        for id in books {
            let empty: bool = c.query_row("SELECT EXISTS (SELECT 1 FROM libri WHERE id = ?1 AND deleted_at IS NULL) AND NOT EXISTS (SELECT 1 FROM main.appunti WHERE libro_id = ?1) AND NOT EXISTS (SELECT 1 FROM main.letture WHERE libro_id = ?1)
                AND NOT EXISTS (SELECT 1 FROM main.sedute WHERE libro_id = ?1) AND NOT EXISTS (SELECT 1 FROM main.digitali WHERE libro_id = ?1) AND NOT EXISTS (SELECT 1 FROM main.prestiti WHERE libro_id = ?1)", [id], |r| r.get(0))?;
            if empty && catalog::delete(c, id)? { gone += 1; }
        }
        Ok(json!({ "tolte": n, "schede": gone }))
    })
}

pub fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Value> {
    match (m, p) {
        ("GET", []) => Ok(json!({ "lettori": ereaders::highlights(app)?.into_iter().map(|r| json!({ "id": r.0, "nome": r.1 })).collect::<Vec<_>>() })),
        ("POST", ["look"]) => look(app, &r.json()?),
        ("POST", []) => import(app, &r.json()?),
        ("POST", ["undo"]) => undo(app, &r.json()?),
        _ => Err(digital::gone()),
    }
}
