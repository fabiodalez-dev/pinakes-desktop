//! Collections: the ones made by hand, in the order one likes, and the series with what stands inside them.
use crate::{catalog::{self, rows}, text, Error, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

fn missing() -> Error { Error::new(404, "Elemento non trovato.") }
fn name(b: &Value) -> Res<Option<String>> {
    let Some(n) = b.get("nome") else { return Ok(None) };
    let n = text::collapse(n.as_str().unwrap_or(""));
    let wrong = |m: &str| Err(Error::new(422, m).with(json!({ "field": "nome" })));
    if n.is_empty() { return wrong("Il nome è obbligatorio."); }
    if n.chars().count() > 200 { return wrong("Il nome può avere al massimo 200 caratteri."); }
    Ok(Some(n))
}
/// The first covers of a group, to give it a face. `from` is a subselect of (libro_id, at).
fn faces(c: &Connection, from: &str, id: i64) -> Res<Value> {
    Ok(json!(rows(c, &format!("SELECT l.id, l.titolo, l.tipo_media, l.copertina FROM ({from}) j JOIN libri l ON l.id = j.libro_id WHERE l.deleted_at IS NULL ORDER BY l.copertina IS NULL, j.at, l.id LIMIT 4"), &[Sql::Integer(id)])?))
}

pub fn list(c: &Connection) -> Res<Value> {
    let mut v = rows(c, "SELECT r.id, r.nome, r.nota, (SELECT count(*) FROM raccolte_libri j JOIN libri l ON l.id = j.libro_id WHERE j.raccolta_id = r.id AND l.deleted_at IS NULL) AS libri FROM raccolte r ORDER BY r.ordine, r.id", &[])?;
    for x in &mut v { x["facce"] = faces(c, "SELECT libro_id, ordine AS at FROM raccolte_libri WHERE raccolta_id = ?", x["id"].as_i64().unwrap_or(0))?; }
    Ok(json!({ "items": v }))
}
pub fn get(c: &Connection, id: i64) -> Res<Value> {
    let mut v = rows(c, "SELECT id, nome, nota FROM raccolte WHERE id = ?", &[Sql::Integer(id)])?.pop().ok_or_else(missing)?;
    v["note"] = Value::Object(c.prepare("SELECT libro_id, nota FROM raccolte_libri WHERE raccolta_id = ? AND nota IS NOT NULL")?.query_map([id], |r| Ok((r.get::<_, i64>(0)?.to_string(), json!(r.get::<_, String>(1)?))))?.collect::<Result<_, _>>()?);
    Ok(v)
}
pub fn save(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    let n = name(b)?;
    if id.is_none() && n.is_none() { name(&json!({ "nome": "" }))?; }
    if let Some(n) = &n {
        // the column folds only plain letters
        if rows(c, "SELECT nome FROM raccolte WHERE id <> ?", &[Sql::Integer(id.unwrap_or(0))])?.iter().any(|x| x["nome"].as_str().unwrap_or("").to_lowercase() == n.to_lowercase()) {
            return Err(Error::new(409, "Esiste già un elemento con questo nome.").with(json!({ "field": "nome" })));
        }
    }
    let id = match id {
        Some(i) => { get(c, i)?; if let Some(n) = n { c.execute("UPDATE main.raccolte SET nome = ? WHERE id = ?", params![n, i])?; } i }
        None => { c.execute("INSERT INTO main.raccolte (nome, ordine) VALUES (?, (SELECT coalesce(max(ordine), 0) + 1 FROM raccolte))", [n])?; c.last_insert_rowid() }
    };
    if let Some(t) = b.get("nota") { c.execute("UPDATE main.raccolte SET nota = ? WHERE id = ?", params![t.as_str().map(text::trim).filter(|t| !t.is_empty()), id])?; }
    Ok(id)
}
pub fn delete(c: &Connection, id: i64) -> Res<()> {
    if c.execute("DELETE FROM main.raccolte WHERE id = ?", [id])? == 0 { return Err(missing()); }
    Ok(())
}
pub fn order(c: &Connection, ids: &[i64]) -> Res<()> {
    for (n, i) in ids.iter().enumerate() { c.execute("UPDATE main.raccolte SET ordine = ? WHERE id = ?", params![n as i64 + 1, i])?; }
    Ok(())
}
/// Puts items at the end; the ones already there stay where they are. Says how many are new.
pub fn put(c: &Connection, id: i64, books: &[i64]) -> Res<usize> {
    get(c, id)?;
    let mut n = 0;
    for b in books { n += c.execute("INSERT OR IGNORE INTO main.raccolte_libri (raccolta_id, libro_id, ordine) SELECT ?1, id, (SELECT coalesce(max(ordine), 0) + 1 FROM raccolte_libri WHERE raccolta_id = ?1) FROM libri WHERE id = ?2 AND deleted_at IS NULL", [id, *b])?; }
    Ok(n)
}
pub fn take(c: &Connection, id: i64, books: &[i64]) -> Res<()> {
    get(c, id)?;
    for b in books { c.execute("DELETE FROM main.raccolte_libri WHERE raccolta_id = ? AND libro_id = ?", [id, *b])?; }
    Ok(())
}
/// The order of the items: the ones not named follow as they were.
pub fn arrange(c: &Connection, id: i64, ids: &[i64]) -> Res<()> {
    let here: Vec<i64> = c.prepare("SELECT libro_id FROM raccolte_libri WHERE raccolta_id = ? ORDER BY ordine, libro_id")?.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut all: Vec<i64> = vec![];
    for i in ids.iter().filter(|i| here.contains(i)).chain(&here) { if !all.contains(i) { all.push(*i) } }
    for (n, i) in all.iter().enumerate() { c.execute("UPDATE main.raccolte_libri SET ordine = ? WHERE raccolta_id = ? AND libro_id = ?", [n as i64 + 1, id, *i])?; }
    Ok(())
}
pub fn note(c: &Connection, id: i64, book: i64, b: &Value) -> Res<()> {
    let t = b["nota"].as_str().map(text::trim).filter(|t| !t.is_empty());
    if c.execute("UPDATE main.raccolte_libri SET nota = ? WHERE raccolta_id = ? AND libro_id = ?", params![t, id, book])? == 0 { return Err(missing()); }
    Ok(())
}
/// The collections an item is in, all at once.
pub fn of_book(c: &Connection, book: i64, ids: &[i64]) -> Res<()> {
    catalog::get(c, book)?;
    for r in rows(c, "SELECT raccolta_id AS id FROM raccolte_libri WHERE libro_id = ?", &[Sql::Integer(book)])? {
        if let Some(i) = r["id"].as_i64().filter(|i| !ids.contains(i)) { take(c, i, &[book])?; }
    }
    for i in ids { put(c, *i, &[book])?; }
    Ok(())
}

// ---- series ----------------------------------------------------------------

const MEMBERS: &str = "SELECT id AS libro_id, collana_id, numero_serie FROM libri WHERE collana_id IS NOT NULL UNION ALL SELECT libro_id, collana_id, numero_serie FROM libri_collane";
fn inside(c: &Connection, id: i64) -> Res<(i64, Value)> {
    let all = format!("SELECT m.libro_id, min(CAST(m.numero_serie AS REAL)) AS at FROM ({MEMBERS}) m WHERE m.collana_id IN (WITH RECURSIVE t(id) AS (SELECT ? UNION SELECT g.id FROM collane g JOIN t ON g.parent_id = t.id) SELECT id FROM t) GROUP BY 1");
    let n = c.query_row(&format!("SELECT count(*) FROM ({all}) j JOIN libri l ON l.id = j.libro_id WHERE l.deleted_at IS NULL"), [id], |r| r.get(0))?;
    Ok((n, faces(c, &all, id)?))
}
/// The series that stand by themselves (`top` = None) or inside another one.
pub fn series(c: &Connection, top: Option<i64>) -> Res<Vec<Value>> {
    let mut v = rows(c, "SELECT id, nome, descrizione, tipo, volumi, ordine, (SELECT count(*) FROM collane g WHERE g.parent_id = s.id) AS dentro FROM collane s WHERE parent_id IS ? ORDER BY ordine, in_ordine(nome)", &[top.map_or(Sql::Null, Sql::Integer)])?;
    for x in &mut v {
        let (n, f) = inside(c, x["id"].as_i64().unwrap_or(0))?;
        x["libri"] = json!(n);
        x["facce"] = f;
        x["mancano_n"] = json!(volumes(c, x["id"].as_i64().unwrap_or(0), x["volumi"].as_i64())?.1.len());
    }
    Ok(v)
}
/// The volumes of a series in their order, and the numbers nobody has at home.
fn volumes(c: &Connection, id: i64, whole: Option<i64>) -> Res<(Vec<Value>, Vec<i64>)> {
    let v = rows(c, &format!("SELECT m.libro_id AS id, m.numero_serie, l.is_desiderata FROM ({MEMBERS}) m JOIN libri l ON l.id = m.libro_id WHERE m.collana_id = ? AND l.deleted_at IS NULL \
        ORDER BY CASE WHEN m.numero_serie GLOB '[0-9]*' THEN 0 WHEN coalesce(m.numero_serie, '') <> '' THEN 1 ELSE 2 END, CAST(m.numero_serie AS REAL), m.numero_serie, l.ordine_titolo, l.id"), &[Sql::Integer(id)])?;
    // "12", "12 bis" and "12-13" all say that number twelve is there; a year is not a number to count from one
    let mut has = std::collections::BTreeSet::new();
    for x in v.iter().filter(|x| x["is_desiderata"] == 0) {
        let n: Vec<i64> = re!(r"\d+").find_iter(x["numero_serie"].as_str().unwrap_or("")).filter_map(|m| m.as_str().parse().ok()).take(2).collect();
        match n[..] { [a, b] if a < b && b - a < 100 && re!(r"\A\s*\d+\s*[-–]\s*\d+\s*\z").is_match(x["numero_serie"].as_str().unwrap_or("")) => has.extend(a..=b), [a, ..] => { has.insert(a); } _ => {} }
    }
    let last = has.last().copied().unwrap_or(0);
    let to = whole.unwrap_or(if last <= 400 && has.len() as i64 * 4 >= last { last } else { 0 });
    let gaps: Vec<i64> = (1..=to).filter(|n| !has.contains(n)).collect();
    Ok((v, gaps))
}
/// One series: where it stands, what stands in it, its volumes in order and the numbers that are missing.
pub fn one_series(c: &Connection, id: i64) -> Res<Value> {
    let mut s = catalog::entity_get(c, "series", id)?;
    s["sopra"] = json!(rows(c, "WITH RECURSIVE t(id, nome, parent_id, n) AS (SELECT id, nome, parent_id, 0 FROM collane WHERE id = ? UNION ALL SELECT g.id, g.nome, g.parent_id, n + 1 FROM collane g JOIN t ON g.id = t.parent_id WHERE n < 50) SELECT id, nome FROM t WHERE n > 0 ORDER BY n DESC", &[Sql::Integer(id)])?);
    s["dentro"] = json!(series(c, Some(id))?);
    let (v, gaps) = volumes(c, id, s["volumi"].as_i64())?;
    s["mancano_n"] = json!(gaps.len());
    s["mancano"] = json!(gaps.into_iter().take(200).collect::<Vec<_>>());
    s["elementi"] = json!(v);
    Ok(s)
}
/// Sets the number an item has in this series, whichever of its series this is; `None` takes it out.
pub fn number(c: &Connection, id: i64, book: i64, n: Option<&str>) -> Res<()> {
    let first: Option<i64> = c.query_row("SELECT collana_id FROM libri WHERE id = ? AND deleted_at IS NULL", [book], |r| r.get(0)).optional()?.ok_or_else(missing)?;
    catalog::entity_get(c, "series", id)?;
    let v = n.map(text::trim).filter(|s| !s.is_empty());
    match (n, first) {
        (None, Some(f)) if f == id => { catalog::save(c, Some(book), &json!({ "collana_id": null, "numero_serie": null }))?; }
        (None, _) => { c.execute("DELETE FROM main.libri_collane WHERE libro_id = ? AND collana_id = ?", [book, id])?; catalog::reindex(c, book)?; }
        (Some(_), f) if f.is_none_or(|f| f == id) => { catalog::save(c, Some(book), &json!({ "collana_id": id, "numero_serie": v }))?; }
        _ => { c.execute("INSERT INTO main.libri_collane VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET numero_serie = ?3", params![book, id, v])?; catalog::reindex(c, book)?; }
    }
    Ok(())
}
/// The order of the series that stand in the same place.
pub fn order_series(c: &Connection, ids: &[i64]) -> Res<()> {
    for (n, i) in ids.iter().enumerate() { c.execute("UPDATE main.collane SET ordine = ? WHERE id = ?", params![n as i64 + 1, i])?; }
    Ok(())
}
