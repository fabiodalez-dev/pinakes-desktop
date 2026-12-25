//! Files of any kind kept with an item: a receipt, a booklet, a scan. They stand in the folder of the library beside
//! the ones of the archives, under a name that says nothing of what they are, and nothing here ever runs them.
use crate::{archives, catalog::{self, rows}, App, Error, Res};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Value};

/// So many for one item.
const MOST: i64 = 100;
/// The system may open these when somebody asks: things to read, to look at and to listen to. All the others, programs
/// and pages with scripts among them, can only be saved.
const OPENS: [&str; 37] = ["pdf", "jpg", "jpeg", "png", "gif", "webp", "tif", "tiff", "bmp", "heic", "txt", "csv", "md", "rtf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "epub", "mobi", "cbz", "cbr", "mp3", "m4a", "wav", "ogg", "flac", "mp4", "m4v", "mov", "webm", "mkv"];

fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
/// Whether a file of this name is one of these: any content, so it is told apart by its name only.
pub fn is_file(name: &str) -> bool { re!(r"\Ad\d{1,19}-\d{1,20}\.dat\z").is_match(name) }
pub fn opens(name: &str) -> bool { name.rsplit_once('.').is_some_and(|(_, e)| OPENS.contains(&e.to_lowercase().as_str())) }

fn told(mut v: Value) -> Value { v["apribile"] = json!(opens(v["nome"].as_str().unwrap_or(""))); v }
pub fn of(c: &Connection, book: i64) -> Res<Vec<Value>> {
    Ok(rows(c, "SELECT id, libro_id, file, nome, dimensione, quando FROM allegati WHERE libro_id = ? ORDER BY id", &[Sql::Integer(book)])?.into_iter().map(told).collect())
}
pub fn one(c: &Connection, id: i64) -> Res<Value> { rows(c, "SELECT * FROM allegati WHERE id = ?", &[Sql::Integer(id)])?.pop().map(told).ok_or_else(gone) }

pub fn add(app: &App, book: i64, name: &str, bytes: &[u8]) -> Res<Value> {
    if bytes.is_empty() { return Err(Error::new(422, "Il file è vuoto.")); }
    if bytes.len() > archives::LARGEST { return Err(Error::new(413, "Il file supera i 100 MB.")); }
    catalog::get(&app.db(), book)?;
    let file = archives::keep(app, &format!("d{book}"), "dat", bytes)?;
    let c = app.db();
    let said = Some(archives::said(name)).filter(|n| !n.is_empty()).unwrap_or_else(|| "file".into());
    match c.execute("INSERT INTO main.allegati (libro_id, file, nome, dimensione) SELECT ?1, ?2, ?3, ?4 WHERE (SELECT count(*) FROM allegati WHERE libro_id = ?1) < ?5", params![book, file, said, bytes.len() as i64, MOST]) {
        Ok(1) => one(&c, c.last_insert_rowid()),
        r => {
            let _ = std::fs::remove_file(app.dir.join("copertine").join(&file));
            Err(r.err().map_or_else(|| Error::new(409, "Questo elemento ha già troppi allegati."), Error::from))
        }
    }
}
pub fn rename(c: &Connection, id: i64, name: &str) -> Res<()> {
    let old = one(c, id)?;
    let mut new = archives::said(name);
    if new.is_empty() { return Err(Error::new(422, "Il nome è obbligatorio.").with(json!({ "field": "nome" }))); }
    // another title does not make another kind of file of it
    if let Some((_, e)) = old["nome"].as_str().and_then(|n| n.rsplit_once('.')) {
        if !new.to_lowercase().ends_with(&format!(".{}", e.to_lowercase())) { new = format!("{new}.{e}"); }
    }
    c.execute("UPDATE main.allegati SET nome = ? WHERE id = ?", params![new, id])?;
    Ok(())
}
/// The file with the name it came with, for whoever saves it.
pub fn read(app: &App, id: i64) -> Res<(String, Vec<u8>)> {
    let f = one(&app.db(), id)?;
    let own = f["file"].as_str().filter(|n| is_file(n)).ok_or_else(gone)?;
    let bytes = std::fs::read(app.dir.join("copertine").join(own)).map_err(|_| gone())?;
    Ok((archives::safe_title(f["nome"].as_str().unwrap_or(""), "file"), bytes))
}
