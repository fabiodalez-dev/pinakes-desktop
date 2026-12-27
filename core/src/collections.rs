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
    chosen(c, "s.parent_id IS ?", &[top.map_or(Sql::Null, Sql::Integer)])
}
/// All of them, the ones inside others too.
pub fn every_series(c: &Connection) -> Res<Vec<Value>> { chosen(c, "1", &[]) }
fn chosen(c: &Connection, w: &str, p: &[Sql]) -> Res<Vec<Value>> {
    let mut v = rows(c, &format!("SELECT s.id, s.nome, s.descrizione, s.tipo, s.volumi, s.indice_volumi, s.indice_online, s.ordine, s.gruppo, s.ciclo, s.ordine_ciclo, s.conclusa, s.parent_id, (SELECT nome FROM collane g WHERE g.id = s.parent_id) AS sopra_nome, (SELECT count(*) FROM collane g WHERE g.parent_id = s.id) AS dentro FROM collane s WHERE {w} ORDER BY s.ordine, in_ordine(s.nome)"), p)?;
    for x in &mut v {
        let id = x["id"].as_i64().unwrap_or(0);
        let (n, f) = inside(c, id)?;
        x["libri"] = json!(n);
        x["facce"] = f;
        let mut v=volumes(c,id)?;
        crate::series_index::infer(x,&mut v)?;
        progress(x, &v)?;
        if let Some(x)=x.as_object_mut() { x.remove("indice_online"); }
    }
    Ok(v)
}

/// A reference list supplied by the owner. Lines starting with a minus are intentionally skipped.
pub fn reference(raw: &str) -> Res<std::collections::BTreeMap<i64, Option<String>>> {
    let mut list = std::collections::BTreeMap::new();
    for (i, line) in raw.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() { continue; }
        let wrong = || Error::new(422, "Controlla il numero e il titolo nell’indice della collana.").with(json!({ "field": "indice_volumi", "riga": i + 1 }));
        let (n, title) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let n = n.trim_end_matches(['.', ':']).parse::<i64>().map_err(|_| wrong())?;
        let title = title.trim();
        if !(-9999..=9999).contains(&n) || n == 0 || (n > 0 && title.is_empty()) || title.len() > 2000 { return Err(wrong()); }
        if list.insert(n.abs(), (n > 0).then(|| title.to_owned())).is_some() { return Err(wrong()); }
    }
    Ok(list)
}

/// Only a stated total or a supplied index can say that the series is complete.
fn progress(x: &mut Value, l: &[Value]) -> Res<Vec<i64>> {
    use std::collections::BTreeSet;
    let own: Vec<&Value> = l.iter().filter(|b| b["is_desiderata"] == 0).collect();
    let numbers: BTreeSet<i64> = own.iter().flat_map(|b| said(b["numero_serie"].as_str().unwrap_or(""))).filter(|n| *n > 0).collect();
    let last = numbers.last().copied().unwrap_or(0);
    let list = crate::series_index::combined(x)?;
    crate::series_index::info(x);
    let total = x["volumi"].as_i64();
    let listed = list.values().any(Option::is_some);
    let guessed = total.is_none() && !listed;
    let mut expected = BTreeSet::new();
    if let Some(total) = total {
        expected.extend(1..=total);
    } else if guessed && last <= 400 && numbers.len() as i64 * 4 >= last {
        expected.extend(1..=last);
    }
    for (n, title) in &list {
        if title.is_some() { expected.insert(*n); } else { expected.remove(n); }
    }
    let gaps: Vec<i64> = expected.difference(&numbers).copied().collect();
    x["in_casa"] = json!(own.len());
    x["finiti"] = json!(own.iter().filter(|b| b["stato_lettura"] == "letto").count());
    x["stima"] = json!(guessed);
    x["stima_fino_a"] = json!(guessed && !expected.is_empty());
    x["numeri_stimati"] = json!(expected.len());
    x["ultimo_numero"] = json!(last);
    x["mancano_n"] = json!(gaps.len());
    x["numeri"] = if guessed { Value::Null } else { json!(expected.len()) };
    x["presenti"] = if guessed { Value::Null } else { json!(numbers.intersection(&expected).count()) };
    x["titoli_mancanti"] = json!(gaps.iter().filter_map(|n| Some((n.to_string(), list.get(n)?.as_ref()?))).collect::<std::collections::BTreeMap<_, _>>());
    Ok(gaps)
}
/// The numbers written for one volume: "12" and "12 bis" say twelve, "12-13" both.
pub(crate) fn said(s: &str) -> Vec<i64> {
    if re!(r"\d[.,]\d").is_match(s) { return vec![]; }
    let n: Vec<i64> = re!(r"\d+").find_iter(s).filter_map(|m| m.as_str().parse().ok()).take(2).collect();
    match n[..] { [a, b] if a < b && b - a < 100 && re!(r"\A\s*\d+\s*[-–]\s*\d+\s*\z").is_match(s) => (a..=b).collect(), [a, ..] => vec![a], _ => vec![] }
}
/// The volumes of a series in their order, and the numbers nobody has at home.
pub(crate) fn volumes(c: &Connection, id: i64) -> Res<Vec<Value>> {
    let v = rows(c, &format!("SELECT m.libro_id AS id, m.numero_serie, l.is_desiderata, l.stato_lettura, l.titolo, l.tipo_media FROM ({MEMBERS}) m JOIN libri l ON l.id = m.libro_id WHERE m.collana_id = ? AND l.deleted_at IS NULL \
        ORDER BY CASE WHEN m.numero_serie GLOB '[0-9]*' THEN 0 WHEN coalesce(m.numero_serie, '') <> '' THEN 1 ELSE 2 END, CAST(m.numero_serie AS REAL), m.numero_serie, l.ordine_titolo, l.id"), &[Sql::Integer(id)])?;
    Ok(v)
}
/// One series: where it stands, what stands in it, its volumes in order and the numbers that are missing.
pub fn one_series(c: &Connection, id: i64) -> Res<Value> {
    let mut s = catalog::entity_get(c, "series", id)?;
    s["sopra"] = json!(rows(c, "WITH RECURSIVE t(id, nome, parent_id, n) AS (SELECT id, nome, parent_id, 0 FROM collane WHERE id = ? UNION ALL SELECT g.id, g.nome, g.parent_id, n + 1 FROM collane g JOIN t ON g.id = t.parent_id WHERE n < 50) SELECT id, nome FROM t WHERE n > 0 ORDER BY n DESC", &[Sql::Integer(id)])?);
    s["dentro"] = json!(series(c, Some(id))?);
    // the ones of the same group, and the ones that stand beside it in the same place
    let near = "s.id <> ?1 AND ((s.gruppo IS NOT NULL AND s.gruppo = ?2 COLLATE NOCASE) OR s.parent_id = ?3)";
    let mut near = chosen(c, near, &[Sql::Integer(id), s["gruppo"].as_str().map_or(Sql::Null, |g| Sql::Text(g.into())), s["parent_id"].as_i64().map_or(Sql::Null, Sql::Integer)])?;
    near.sort_by_key(|x| x["ordine_ciclo"].as_i64().unwrap_or(i64::MAX));
    s["accanto"] = json!(near);
    let mut v = volumes(c, id)?;
    crate::series_index::infer(&s,&mut v)?;
    let gaps = progress(&mut s, &v)?;
    // the first one at home still to read, where the reader has arrived: not one skipped long ago
    let last = v.iter().rposition(|x| x["stato_lettura"] == "letto" && x["is_desiderata"] == 0).map_or(0, |i| i + 1);
    let todo = |x: &&Value| x["is_desiderata"] == 0 && ["da_leggere", "in_lettura"].contains(&x["stato_lettura"].as_str().unwrap_or(""));
    s["prossimo"] = v.iter().find(|x| x["is_desiderata"] == 0 && x["stato_lettura"] == "in_lettura").or(v[last..].iter().find(todo)).or(v.iter().find(todo)).map_or(Value::Null, |x| x["id"].clone());
    // the same number on two items: a second edition, or a mistake
    let mut twice = std::collections::BTreeMap::<String, i64>::new();
    for x in v.iter().filter(|x| x["is_desiderata"] == 0) { if let Some(n) = x["numero_serie"].as_str().map(|n| text::fold(text::trim(n))).filter(|n| !n.is_empty()) { *twice.entry(n).or_default() += 1; } }
    s["doppi"] = json!(twice.into_iter().filter(|x| x.1 > 1).map(|x| x.0).collect::<Vec<_>>());
    // the missing ones already among the wishes
    let wished: std::collections::BTreeSet<i64> = v.iter().filter(|x| x["is_desiderata"] == 1).flat_map(|x| said(x["numero_serie"].as_str().unwrap_or(""))).collect();
    s["desiderati"] = json!(wished.into_iter().filter(|n| gaps.contains(n)).collect::<Vec<_>>());
    s["mancano"] = json!(gaps);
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
/// Puts items in a series. With a number to begin from, each has the next one; without, who is in already stays as it is.
pub fn assign(c: &Connection, id: i64, books: &[i64], from: Option<i64>) -> Res<usize> {
    let here: Vec<i64> = volumes(c, id)?.iter().filter_map(|x| x["id"].as_i64()).collect();
    let mut n = 0;
    for b in books {
        match from {
            Some(f) => number(c, id, *b, Some(&(f + n as i64).to_string()))?,
            None if here.contains(b) => continue,
            None => number(c, id, *b, Some(""))?,
        }
        n += 1;
    }
    Ok(n)
}
/// All the numbers of a series in one go, as `[item, number]`. Only of the ones that are in it.
pub fn renumber(c: &Connection, id: i64, list: &[Value]) -> Res<()> {
    let here: std::collections::HashMap<i64, Value> = volumes(c, id)?.into_iter().filter_map(|x| Some((x["id"].as_i64()?, x["numero_serie"].clone()))).collect();
    for x in list {
        let (book, n) = (x[0].as_i64().ok_or_else(missing)?, text::trim(x[1].as_str().unwrap_or("")).to_string());
        let was = here.get(&book).ok_or_else(missing)?;
        if was.as_str().unwrap_or("") != n { number(c, id, book, Some(&n))?; }
    }
    Ok(())
}
/// Makes wishes of the missing volumes. Each has what all the ones at home share: the kind, the authors, the publisher, the language.
pub fn wish(c: &Connection, id: i64, numbers: &[i64]) -> Res<Vec<i64>> {
    let s = one_series(c, id)?;
    let l = s["elementi"].as_array().unwrap();
    let index = crate::series_index::combined(&s)?;
    let gaps: std::collections::BTreeSet<_> = s["mancano"].as_array().unwrap().iter().filter_map(Value::as_i64).collect();
    let mut own = vec![];
    for x in l.iter().filter(|x| x["is_desiderata"] == 0) { own.push(catalog::get(c, x["id"].as_i64().unwrap_or(0))?); }
    let shared = |k: &str| own.first().map(|b| b[k].clone()).filter(|v| own.iter().all(|b| b[k] == *v)).unwrap_or(Value::Null);
    let names = |k: &str| -> Vec<Value> { own.first().and_then(|b| b[k].as_array()).into_iter().flatten().filter(|a| own.iter().all(|b| b[k].as_array().is_some_and(|l| l.iter().any(|x| x["id"] == a["id"] && x["ruolo"] == a["ruolo"])))).map(|a| json!({ "nome": a["nome"], "ruolo": a["ruolo"] })).collect() };
    let mut out = vec![];
    for n in numbers.iter().copied().collect::<std::collections::BTreeSet<_>>().into_iter().filter(|n| gaps.contains(n) && !s["desiderati"].as_array().is_some_and(|d| d.contains(&json!(n)))) {
        let mut b = json!({ "titolo": index.get(&n).cloned().flatten().unwrap_or_else(|| format!("{} {n}", s["nome"].as_str().unwrap_or(""))), "is_desiderata": 1, "collana_id": id, "numero_serie": n.to_string(), "autori": names("autori"), "editori": names("editori") });
        for k in ["tipo_media", "lingua", "genere_id"] { if !shared(k).is_null() { b[k] = shared(k); } }
        out.push(catalog::save(c, None, &b)?);
    }
    Ok(out)
}
