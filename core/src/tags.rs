//! Tags: a word and a colour somebody puts on their own items. The keywords are another thing, they say what an item is about.
use crate::{catalog::{self, rows}, text, Error, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

pub const COLOURS: [&str; 9] = ["grigio", "rosso", "arancio", "giallo", "verde", "azzurro", "blu", "viola", "rosa"];

fn missing() -> Error { Error::new(404, "Elemento non trovato.") }

pub fn list(c: &Connection, q: &str) -> Res<Value> {
    Ok(json!({ "items": rows(c, "SELECT t.id, t.nome, t.colore, (SELECT count(*) FROM libri_tag j JOIN libri l ON l.id = j.libro_id WHERE j.tag_id = t.id AND l.deleted_at IS NULL) AS libri FROM tag t WHERE instr(piega(t.nome), piega(?)) > 0 ORDER BY in_ordine(t.nome)", &[Sql::Text(text::trim(q).into())])? }))
}
pub fn of(c: &Connection, book: i64) -> Res<Vec<Value>> {
    rows(c, "SELECT t.id, t.nome, t.colore FROM libri_tag j JOIN tag t ON t.id = j.tag_id WHERE j.libro_id = ? ORDER BY in_ordine(t.nome)", &[Sql::Integer(book)])
}
pub fn one(c: &Connection, id: i64) -> Res<Value> { rows(c, "SELECT * FROM tag WHERE id = ?", &[Sql::Integer(id)])?.pop().ok_or_else(missing) }
/// The tag with this name, whatever its capitals.
fn called(c: &Connection, name: &str) -> Res<Option<i64>> {
    Ok(c.prepare_cached("SELECT id FROM tag WHERE minuscole(nome) = ?")?.query_row([name.to_lowercase()], |r| r.get(0)).optional()?)
}

pub fn save(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    let bad = |s: u16, m: &str, f: &str| Err(Error::new(s, m).with(json!({ "field": f })));
    if let Some(i) = id { one(c, i)?; }
    let name = b.get("nome").map(|n| text::collapse(n.as_str().unwrap_or("")));
    if id.is_none() || name.is_some() {
        let n = name.as_deref().unwrap_or("");
        if n.is_empty() { return bad(422, "Il nome è obbligatorio.", "nome"); }
        if n.chars().count() > 60 { return bad(422, "Il nome può avere al massimo 60 caratteri.", "nome"); }
        // in a spreadsheet it parts one tag from the next
        if n.contains(';') { return bad(422, "Il nome non può contenere un punto e virgola.", "nome"); }
        if called(c, n)?.is_some_and(|x| Some(x) != id) { return bad(409, "Esiste già un elemento con questo nome.", "nome"); }
    }
    let colour = b.get("colore").map(|v| v.as_str().unwrap_or(""));
    if colour.is_some_and(|v| !COLOURS.contains(&v)) { return bad(422, "Valore non valido.", "colore"); }
    Ok(match id {
        Some(i) => { c.execute("UPDATE main.tag SET nome = coalesce(?, nome), colore = coalesce(?, colore) WHERE id = ?", params![name, colour, i])?; i }
        None => { c.execute("INSERT INTO main.tag (nome, colore) VALUES (?, ?)", params![name, colour.unwrap_or(COLOURS[0])])?; c.last_insert_rowid() }
    })
}
pub fn delete(c: &Connection, id: i64) -> Res<()> {
    // who does not see it does not take it away
    one(c, id)?;
    // from whom it kept its items they are still kept, one by one; and so out of the public page
    c.execute("INSERT OR IGNORE INTO main.nascosti (lettore_id, libro_id) SELECT n.lettore_id, j.libro_id FROM main.nascosti_tag n JOIN main.libri_tag j ON j.tag_id = n.tag_id WHERE n.tag_id = ?", [id])?;
    c.execute("UPDATE main.libri SET non_pubblicare = 1 WHERE id IN (SELECT j.libro_id FROM main.libri_tag j JOIN main.tag t ON t.id = j.tag_id WHERE t.id = ? AND t.fuori_pagina)", [id])?;
    if c.execute("DELETE FROM main.tag WHERE id = ?", [id])? == 0 { Err(missing()) } else { Ok(()) }
}
/// Makes one tag of several: the items of the others take the one kept.
pub fn merge(c: &Connection, keep: i64, others: &[i64]) -> Res<()> {
    one(c, keep)?;
    if others.is_empty() || others.contains(&keep) { return Err(Error::new(422, "Scegli almeno due tag da unire.")); }
    for o in others {
        c.execute("INSERT OR IGNORE INTO main.libri_tag SELECT libro_id, ? FROM main.libri_tag WHERE tag_id = ?", [keep, *o])?;
        // from whom it kept things it still does
        c.execute("INSERT OR IGNORE INTO main.nascosti_tag SELECT lettore_id, ? FROM main.nascosti_tag WHERE tag_id = ?", [keep, *o])?;
        c.execute("UPDATE main.tag SET fuori_pagina = max(fuori_pagina, (SELECT fuori_pagina FROM main.tag WHERE id = ?2)) WHERE id = ?1", [keep, *o])?;
        if c.execute("DELETE FROM main.tag WHERE id = ?", [*o])? == 0 { return Err(missing()); }
    }
    Ok(())
}
/// Puts tags on an item, by number or by name; a name nobody used yet is a new tag.
pub fn put(c: &Connection, book: i64, all: &Value) -> Res<()> {
    for t in all.as_array().into_iter().flatten() {
        let t = if t["id"].is_i64() { &t["id"] } else if t["nome"].is_string() { &t["nome"] } else { t };
        let id = match t.as_i64() {
            Some(i) => { one(c, i)?; i }
            None => {
                let n = text::collapse(t.as_str().unwrap_or(""));
                if n.is_empty() { continue; }
                match called(c, &n)? { Some(i) => i, None => save(c, None, &json!({ "nome": n }))? }
            }
        };
        c.execute("INSERT OR IGNORE INTO main.libri_tag (libro_id, tag_id) VALUES (?, ?)", [book, id])?;
    }
    Ok(())
}
pub fn take(c: &Connection, book: i64, ids: &[i64]) -> Res<()> {
    crate::readers::firm(c, Some(book), || {
        for i in ids { c.execute("DELETE FROM main.libri_tag WHERE libro_id = ? AND tag_id = ?", [book, *i])?; }
        Ok(())
    })
}
/// The tags of an item, all at once.
pub fn set(c: &Connection, book: i64, all: &Value) -> Res<()> {
    catalog::get(c, book)?;
    crate::readers::firm(c, Some(book), || {
        c.execute("DELETE FROM main.libri_tag WHERE libro_id = ?", [book])?;
        put(c, book, all)
    })
}
