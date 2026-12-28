//! Whether a copy can be read back. It is opened the way a restore opens it, on a file of its own and never on the
//! library in use, and what it holds is counted; of a whole copy every file is read to its end.
//!
//! A copy that is bad is an outcome, kept and shown. An error is only what stopped the verification itself: a passphrase
//! that is missing or wrong, a disk without room.
use crate::{archives, attachments, copies::{self, Temp}, db, digital, exchange, sealed, App, Error, Res};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, io::{Read, Write}, path::Path, sync::atomic::{AtomicU64, Ordering}, time::{Duration, Instant, SystemTime}};

/// What is counted in a copy to say what it holds: the table, and which of its rows.
const COUNTED: [(&str, &str); 13] = [("libri", "WHERE deleted_at IS NULL"), ("copie", ""), ("autori", ""), ("editori", ""), ("collane", ""), ("posizioni", ""), ("raccolte", ""),
    ("letture", ""), ("appunti", ""), ("prestiti", ""), ("persone", ""), ("foto", ""), ("archivio_unita", "")];
/// How the files made here for a verification are called: `verifica-…` holds a library, `copia-aperta-…` a copy taken out of its seal.
const MINE: [&str; 2] = ["verifica", "copia-aperta"];

fn cut(d: impl std::fmt::Display) -> Error { Error::new(422, "Il file è incompleto o danneggiato: non si legge fino in fondo.").with(json!({ "detail": d.to_string() })) }
fn other() -> Error { Error::new(422, "Il file non è una copia di sicurezza di Pinakes Desktop.") }
fn big() -> Error { Error::new(413, "Il file è troppo grande.") }

/// A file of its own in the folder of the data: two verifications may run at the same time, and neither waits for the other.
pub(crate) fn temp(dir: &Path, what: &str) -> Temp {
    static N: AtomicU64 = AtomicU64::new(0);
    Temp(dir.join(format!("{what}-{}-{}.tmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed))))
}

/// What a verification that was cut off left behind, a day later: the program was closed in the middle of it.
fn sweep(dir: &Path) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let mine = MINE.iter().any(|m| name.strip_prefix(m).is_some_and(|n| n.starts_with('-'))) && name.contains(".tmp");
        let old = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d > Duration::from_secs(86400));
        if mine && old { let _ = std::fs::remove_file(f.path()); }
    }
}

/// Opens the library in `file` as a restore does: sound, of this program, brought to the tables of today.
/// `file` is written: it is a copy made for this, never the one somebody keeps.
fn inside(file: &Path) -> Res<(Connection, i64)> {
    let read = || Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY);
    let version = read().and_then(|c| c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))).unwrap_or(0);
    match db::open_existing(file) {
        Ok(c) => Ok((c, version)),
        // made by a newer program: it says so itself
        Err(e) if e.status == 409 => Err(e),
        Err(e) => {
            // why it was refused: a file that is broken, or one that is whole and is not a library of this program
            let sound = read().and_then(|c| c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)));
            match sound {
                Ok(s) if s == "ok" => Err(e),
                Ok(s) => Err(Error::new(422, "La biblioteca dentro la copia è danneggiata.").with(json!({ "detail": s.lines().next().unwrap_or("") }))),
                Err(x) => Err(Error::new(422, "La biblioteca dentro la copia è danneggiata.").with(json!({ "detail": x.to_string() }))),
            }
        }
    }
}

fn counts(c: &Connection) -> Res<Map<String, Value>> {
    let mut v = Map::new();
    for (t, which) in COUNTED {
        let n: i64 = c.query_row(&format!("SELECT count(*) FROM main.\"{t}\" {which}"), [], |r| r.get(0))?;
        v.insert(t.into(), json!(n));
    }
    Ok(v)
}

/// Brings a file beside the library, to be opened there. What cannot be read is the fault of the copy, and the copy is
/// bad; what cannot be written is the fault of this disk, and then nothing has been learnt of the copy.
fn bring(from: &Path, to: &Path) -> Res<u64> {
    let mut src = std::fs::File::open(from).map_err(cut)?;
    let mut out = crate::anew(to)?;
    let (mut piece, mut n) = (vec![0u8; 64 * 1024], 0u64);
    loop {
        let got = match src.read(&mut piece) { Ok(0) => break, Ok(g) => g, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue, Err(e) => return Err(cut(e)) };
        out.write_all(&piece[..got])?;
        n += got as u64;
    }
    out.flush()?;
    Ok(n)
}

/// A copy the program made by itself: the file of the library alone. Its pictures are those of the folder.
fn library(app: &App, file: &Path) -> Res<Value> {
    let tmp = temp(&app.dir, MINE[0]);
    let bytes = bring(file, &tmp.0)?;
    let (c, version) = inside(&tmp.0)?;
    let named = copies::covers_of(&c)?;
    let here = named.iter().filter(|n| app.dir.join("copertine").join(n).is_file()).count();
    Ok(json!({ "byte": bytes, "versione": version, "aggiornata": version < db::VERSION, "conteggi": counts(&c)?, "immagini": here, "immagini_assenti": named.len() - here }))
}

/// A whole copy: every file in it read to its end, the library opened, and each picture it names looked for.
/// `beside`: the folder where the file is, in which the files to read and listen to may be.
fn archive(app: &App, file: &Path, beside: Option<&Path>) -> Res<Value> {
    let weighs = std::fs::metadata(file)?.len();
    let mut first = [0u8; 4];
    let zipped = std::fs::File::open(file)?.read(&mut first).is_ok_and(|n| n == 4) && &first == b"PK\x03\x04";
    // an archive without its end is one that was not written whole; anything else is another kind of file
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(file)?)).map_err(|e| if zipped { cut(e) } else { other() })?;
    let tmp = temp(&app.dir, MINE[0]);
    let (mut pictures, mut own) = (HashMap::<String, (u64, Vec<u8>)>::new(), HashMap::<String, bool>::new());
    let (mut found, mut piece) = (false, vec![0u8; 64 * 1024]);
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(cut)?;
        let name = f.name().map_err(cut)?.to_string();
        let is_db = name == exchange::DB_NAME;
        if is_db && f.size() > exchange::LIMIT { return Err(big()); }
        let mut out = if is_db { found = true; Some(std::io::BufWriter::new(crate::anew(&tmp.0)?)) } else { None };
        // the end of each file checks its sum: here it is read to that end, and its length is the one it declares
        let (mut n, mut head) = (0u64, vec![]);
        loop {
            let got = match f.read(&mut piece) { Ok(0) => break, Ok(g) => g, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue, Err(e) => return Err(cut(format!("{name}: {e}"))) };
            if n == 0 { head = piece[..got.min(64)].to_vec(); }
            if let Some(o) = out.as_mut() { o.write_all(&piece[..got])?; }
            n += got as u64;
        }
        if n != f.size() { return Err(cut(name)); }
        if let Some(mut o) = out { o.flush()?; }
        if let Some(p) = name.strip_prefix("copertine/") { pictures.insert(p.into(), (n, head)); }
        // these are restored only as they were written: whole, not packed
        else if let Some(p) = name.strip_prefix(&format!("{}/", digital::DIR)) { own.insert(p.into(), n <= digital::LARGEST && f.size() == f.compressed_size() && f.compression() == zip::CompressionMethod::Stored); }
    }
    if !found { return Err(other()); }
    let (c, version) = inside(&tmp.0)?;
    exchange::tidy_up(&c)?;
    let mut left = exchange::LIMIT - std::fs::metadata(&tmp.0)?.len().min(exchange::LIMIT);
    let (mut good, mut absent, mut missing, mut unusable) = (0u64, 0u64, 0u64, 0u64);
    for n in copies::covers_of(&c)? {
        let Some((size, head)) = pictures.get(&n) else {
            // one that the library does not have either was not there to be copied; one that it has should be in the copy
            if app.dir.join("copertine").join(&n).is_file() { missing += 1 } else { absent += 1 }
            continue;
        };
        let (whole, any) = (archives::is_file(&n) || crate::emeroteca::is_file(&n), attachments::is_file(&n));
        let most = if whole || any { archives::LARGEST as u64 } else { exchange::COVER }.min(left);
        if *size > most { return Err(big()); }
        left -= size;
        if any || crate::scrape::image_kind(head).is_some() || whole && archives::file_kind(head).is_some() { good += 1 } else { unusable += 1 }
    }
    let (mut files, mut near, mut out) = (0u64, 0u64, 0u64);
    for n in exchange::own_files(&c)? {
        match own.get(&n) {
            Some(true) => files += 1,
            Some(false) => return Err(big()),
            None if beside.is_some_and(|b| b.join(digital::DIR).join(&n).is_file()) => near += 1,
            None => out += 1,
        }
    }
    if files > 0 && z.has_overlapping_entries().map_err(cut)? { return Err(other()); }
    let told = json!({ "byte": weighs, "voci": z.len(), "versione": version, "aggiornata": version < db::VERSION, "conteggi": counts(&c)?, "immagini": good, "immagini_assenti": absent, "digitali": files, "digitali_accanto": near, "digitali_fuori": out });
    if missing > 0 { return Err(Error::new(422, "Nella copia mancano immagini che la biblioteca ha.").with(json!({ "mancanti": missing, "trovato": told }))); }
    if unusable > 0 { return Err(Error::new(422, "La copia contiene immagini che non si possono usare.").with(json!({ "mancanti": unusable, "trovato": told }))); }
    Ok(told)
}

/// A whole copy on the disk, sealed or not. A sealed one is taken out of its seal into a file of its own, and that is verified.
fn whole(app: &App, file: &Path, word: Option<&str>) -> Res<Value> {
    let Some(plain) = exchange::opened(app, file, word)? else { return archive(app, file, file.parent()) };
    let weighs = std::fs::metadata(file)?.len();
    let seal = |mut v: Value| { v["cifrata"] = json!(true); v["byte"] = json!(weighs); v };
    archive(app, &plain.0, file.parent()).map(seal).map_err(|mut e| { if e.data["trovato"].is_object() { e.data["trovato"] = seal(e.data["trovato"].take()); } e })
}

/// The outcome as it is kept and shown. `ok` false is a copy that must not be counted on, with what failed in `errore`.
fn outcome(done: Res<Value>, since: Instant) -> Res<Value> {
    let (when, took) = (chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(), since.elapsed().as_millis() as u64);
    match done {
        Ok(mut v) => { v["ok"] = json!(true); v["quando"] = json!(when); v["millisecondi"] = json!(took); Ok(v) }
        Err(e) if e.status < 500 && !sealed::asks(&e) => {
            let mut v = if e.data["trovato"].is_object() { e.data["trovato"].clone() } else { json!({}) };
            v["ok"] = json!(false); v["quando"] = json!(when); v["millisecondi"] = json!(took);
            v["errore"] = json!(e.msg);
            if !e.data["detail"].is_null() { v["dettaglio"] = e.data["detail"].clone(); }
            if !e.data["mancanti"].is_null() { v["mancanti"] = e.data["mancanti"].clone(); }
            Ok(v)
        }
        Err(e) => Err(e),
    }
}

/// Verifies one of the copies the program keeps beside the library.
pub fn kept(app: &App, file: &Path) -> Res<Value> {
    sweep(&app.dir);
    let since = Instant::now();
    outcome(library(app, file), since)
}

/// Verifies a whole copy wherever it is. `word`: its passphrase, when it is sealed.
pub fn file(app: &App, file: &Path, word: Option<&str>) -> Res<Value> {
    sweep(&app.dir);
    let since = Instant::now();
    outcome(whole(app, file, word), since)
}
