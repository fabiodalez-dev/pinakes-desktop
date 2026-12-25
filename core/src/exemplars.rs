//! The single copies of an item. The first one is told by the item itself (its shelf, its condition, its owner,
//! its price); each other has a row that says only in what it differs.
use crate::{catalog::{self, is_date, price, rows}, text, Error, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

fn bad(msg: &str, field: &str) -> Error { Error::new(422, msg).with(json!({ "field": field })) }

/// What is printed under the bars and read back by the search: the item, then which of its copies.
pub fn code(book: i64, number: i64) -> String { format!("LIB-{book:06}-{number}") }

/// Every copy of an item, the first with what the item says of it.
pub fn list(c: &Connection, book: i64) -> Res<Vec<Value>> {
    let first = "k.numero = (SELECT min(numero) FROM copie WHERE libro_id = l.id)";
    let mut v = rows(c, &format!("SELECT k.id, k.numero, k.etichetta, k.stato, k.nota, {first} AS prima, \
        CASE WHEN {first} THEN l.condition_lt ELSE k.condizione END AS condizione, CASE WHEN {first} THEN l.proprietario ELSE k.proprietario END AS proprietario, \
        CASE WHEN {first} THEN l.prezzo ELSE k.prezzo END AS prezzo, CASE WHEN {first} THEN l.data_acquisizione ELSE k.data_acquisizione END AS data_acquisizione, \
        k.posizione_id AS propria, coalesce(k.posizione_id, l.posizione_id) AS posizione_id, p.stanza, p.scaffale, p.mensola, p.percorso, \
        x.id AS prestito, coalesce(pe.nome, x.persona) AS persona, x.data_scadenza FROM copie k JOIN libri l ON l.id = k.libro_id LEFT JOIN posizioni p ON p.id = coalesce(k.posizione_id, l.posizione_id) \
        LEFT JOIN prestiti x ON x.copia_id = k.id AND x.data_restituzione IS NULL LEFT JOIN persone pe ON pe.id = x.persona_id WHERE l.id = ? ORDER BY k.numero"), &[Sql::Integer(book)])?;
    for k in &mut v {
        k["codice"] = json!(code(book, k["numero"].as_i64().unwrap_or(1)));
        let s = |f: &str| k[f].as_str().unwrap_or("").to_string();
        let place = if k["posizione_id"].is_null() { Value::Null } else { json!({ "stanza": s("stanza"), "scaffale": s("scaffale"), "mensola": s("mensola"), "percorso": s("percorso") }) };
        k["scaffale_"] = place;
        for f in ["stanza", "scaffale", "mensola", "percorso"] { k.as_object_mut().unwrap().remove(f); }
    }
    Ok(v)
}

/// Makes the rows as many as the copies said to be there. The ones that leave are the last, and first those of which
/// nothing is written; one that is out with somebody never leaves.
pub fn fit(c: &Connection, book: i64, copies: i64) -> Res<()> {
    let (n, top): (i64, i64) = c.query_row("SELECT count(*), coalesce(max(numero), 0) FROM copie WHERE libro_id = ?", [book], |r| Ok((r.get(0)?, r.get(1)?)))?;
    for i in 1..=(copies - n) { c.execute("INSERT INTO main.copie (libro_id, numero) VALUES (?, ?)", [book, top + i])?; }
    if copies < n {
        let ids: Vec<i64> = c.prepare("SELECT id FROM copie k WHERE libro_id = ?1 AND NOT EXISTS (SELECT 1 FROM prestiti x WHERE x.copia_id = k.id AND x.data_restituzione IS NULL) \
            ORDER BY k.numero = (SELECT min(numero) FROM copie WHERE libro_id = ?1), k.etichetta IS NOT NULL OR k.stato <> '' OR k.nota IS NOT NULL OR k.posizione_id IS NOT NULL OR k.condizione IS NOT NULL OR k.proprietario IS NOT NULL OR k.prezzo IS NOT NULL OR k.data_acquisizione IS NOT NULL, numero DESC LIMIT ?2")?
            .query_map([book, n - copies], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for i in ids { remove(c, book, i)?; }
    }
    Ok(())
}

/// When the first one goes, the next takes its place in the item, with what was written of it.
fn remove(c: &Connection, book: i64, id: i64) -> Res<()> {
    let first = c.query_row("SELECT min(numero) = (SELECT numero FROM copie WHERE id = ?1) FROM copie WHERE libro_id = ?2", [id, book], |r| r.get::<_, bool>(0))?;
    c.execute("DELETE FROM main.copie WHERE id = ?", [id])?;
    let next: Option<i64> = if first { c.query_row("SELECT id FROM copie WHERE libro_id = ? ORDER BY numero LIMIT 1", [book], |r| r.get(0)).optional()? } else { None };
    if let Some(n) = next {
        c.execute("UPDATE main.libri SET (condition_lt, proprietario, prezzo, data_acquisizione) = (SELECT condizione, proprietario, prezzo, data_acquisizione FROM copie WHERE id = ?1) WHERE id = ?2", [n, book])?;
        if let Some(p) = c.query_row("SELECT posizione_id FROM copie WHERE id = ?", [n], |r| r.get::<_, Option<i64>>(0))? {
            c.execute("UPDATE main.libri SET posizione_id = ?, posizione_progressiva = ? WHERE id = ?", params![p, catalog::end_of(c, p)?, book])?;
        }
        c.execute("UPDATE main.copie SET posizione_id = NULL, condizione = NULL, proprietario = NULL, prezzo = NULL, data_acquisizione = NULL WHERE id = ?", [n])?;
    }
    Ok(())
}

fn owner(c: &Connection, id: i64) -> Res<(i64, bool)> {
    c.query_row("SELECT k.libro_id, k.numero = (SELECT min(numero) FROM copie WHERE libro_id = k.libro_id) FROM copie k JOIN libri l ON l.id = k.libro_id WHERE k.id = ? AND l.deleted_at IS NULL", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?.ok_or_else(|| Error::new(404, "Copia non trovata."))
}

/// One more copy, with what is said of it.
pub fn add(c: &Connection, book: i64, b: &Value) -> Res<i64> {
    let l = catalog::get(c, book)?;
    let n = l["copie_totali"].as_i64().unwrap_or(0);
    if l["is_desiderata"] == 1 { return Err(Error::new(409, "È ancora un desiderio: segna prima che l’hai comprato.")); }
    catalog::save(c, Some(book), &json!({ "copie_totali": n + 1 }))?;
    let id = c.query_row("SELECT id FROM copie WHERE libro_id = ? ORDER BY numero DESC LIMIT 1", [book], |r| r.get(0))?;
    edit(c, id, b)?;
    Ok(id)
}

/// Changes one copy: absent keys are left alone.
pub fn edit(c: &Connection, id: i64, b: &Value) -> Res<()> {
    let (book, first) = owner(c, id)?;
    let s = |k: &str| match &b[k] { Value::String(s) => Some(text::trim(s).to_string()).filter(|s| !s.is_empty()), Value::Number(n) => Some(n.to_string()), _ => None };
    let has = |k: &str| b.get(k).is_some();
    if let Some(d) = s("data_acquisizione") { if !is_date(&d) { return Err(bad("Data non valida.", "data_acquisizione")); } }
    if let Some(w) = s("stato") { if !["danneggiata", "persa"].contains(&w.as_str()) { return Err(bad("Valore non valido.", "stato")); } }
    let shelf = s("posizione_id").map(|p| p.parse::<i64>().map_err(|_| bad("Elemento non trovato.", "posizione_id"))).transpose()?;
    if let Some(p) = shelf {
        if !c.query_row("SELECT EXISTS (SELECT 1 FROM posizioni WHERE id = ?)", [p], |r| r.get::<_, bool>(0))? { return Err(bad("Elemento non trovato.", "posizione_id")); }
    }
    let cost = s("prezzo").map(|p| price(&p)).transpose()?.flatten();
    if s("stato").as_deref() == Some("persa") && c.query_row("SELECT EXISTS (SELECT 1 FROM prestiti WHERE copia_id = ? AND data_restituzione IS NULL)", [id], |r| r.get::<_, bool>(0))? {
        return Err(Error::new(409, "Questa copia è in prestito: registra prima la restituzione.").with(json!({ "field": "stato" })));
    }
    if let Some(e) = s("etichetta").map(|e| text::collapse(&e)) {
        if e.chars().count() > 40 { return Err(bad("Il codice può avere al massimo 40 caratteri.", "etichetta")); }
        // the codes printed here are never given to something else
        if crate::desk::ours(&e) { return Err(bad("I codici che iniziano con LIB-, POS- e TES- sono riservati al programma.", "etichetta")); }
        if let Some(t) = c.query_row("SELECT l.titolo FROM copie k JOIN libri l ON l.id = k.libro_id WHERE k.etichetta = ? AND k.id <> ?", params![e, id], |r| r.get::<_, String>(0)).optional()? {
            return Err(Error::new(409, "Questo codice è già di un’altra copia.").with(json!({ "field": "etichetta", "titolo": t })));
        }
    }
    let mut set = vec![];
    for (k, v) in [("etichetta", s("etichetta").map(|e| text::collapse(&e))), ("nota", s("nota"))] { if has(k) { set.push((k, v.map_or(Sql::Null, Sql::Text))); } }
    if has("stato") { set.push(("stato", Sql::Text(s("stato").unwrap_or_default()))); }
    if first {
        let mut l = json!({});
        for (k, to) in [("condizione", "condition_lt"), ("proprietario", "proprietario"), ("prezzo", "prezzo"), ("data_acquisizione", "data_acquisizione"), ("posizione_id", "posizione_id")] { if has(k) { l[to] = b[k].clone(); } }
        if !l.as_object().unwrap().is_empty() { catalog::save(c, Some(book), &l)?; }
    } else {
        for k in ["condizione", "proprietario", "data_acquisizione"] { if has(k) { set.push((k, s(k).map_or(Sql::Null, Sql::Text))); } }
        if has("prezzo") { set.push(("prezzo", cost.map_or(Sql::Null, Sql::Real))); }
        if has("posizione_id") { set.push(("posizione_id", shelf.map_or(Sql::Null, Sql::Integer))); }
    }
    for (k, v) in set { c.execute(&format!("UPDATE main.copie SET {k} = ? WHERE id = ?"), params![v, id])?; }
    catalog::reindex(c, book)
}

pub fn delete(c: &Connection, id: i64) -> Res<()> {
    let (book, _) = owner(c, id)?;
    if c.query_row("SELECT EXISTS (SELECT 1 FROM prestiti WHERE copia_id = ? AND data_restituzione IS NULL)", [id], |r| r.get::<_, bool>(0))? {
        return Err(Error::new(409, "Questa copia è in prestito: registra prima la restituzione."));
    }
    let n: i64 = c.query_row("SELECT count(*) FROM copie WHERE libro_id = ?", [book], |r| r.get(0))?;
    if n < 2 { return Err(Error::new(409, "È l’unica copia: per toglierla elimina la scheda.")); }
    remove(c, book, id)?;
    catalog::save(c, Some(book), &json!({ "copie_totali": n - 1 }))?;
    Ok(())
}

/// The copy to lend: the one asked for, or the first at home, a sound one before a damaged one.
pub fn free(c: &Connection, book: i64, asked: Option<i64>) -> Res<i64> {
    const HOME: &str = "k.stato <> 'persa' AND NOT EXISTS (SELECT 1 FROM prestiti x WHERE x.copia_id = k.id AND x.data_restituzione IS NULL)";
    if let Some(k) = asked {
        return c.query_row(&format!("SELECT id FROM copie k WHERE k.id = ? AND k.libro_id = ? AND {HOME}"), [k, book], |r| r.get(0)).optional()?
            .ok_or_else(|| Error::new(409, "Questa copia non è in casa.").with(json!({ "field": "copia_id" })));
    }
    // a loan of before the copies were told apart may not say which one is out: it still takes one
    let unsaid: i64 = c.query_row("SELECT count(*) FROM prestiti WHERE libro_id = ? AND copia_id IS NULL AND data_restituzione IS NULL", [book], |r| r.get(0))?;
    c.query_row(&format!("SELECT id FROM copie k WHERE k.libro_id = ? AND {HOME} ORDER BY k.stato <> '', k.numero LIMIT 1 OFFSET ?"), [book, unsaid], |r| r.get(0)).optional()?
        .ok_or_else(|| Error::new(409, "Tutte le copie sono già in prestito."))
}

/// The copies of `from` become copies of `to`, each with what its own record said of it.
pub fn moved(c: &Connection, from: i64, to: i64) -> Res<()> {
    c.execute("UPDATE main.copie SET (posizione_id, condizione, proprietario, prezzo, data_acquisizione) = (SELECT posizione_id, condition_lt, proprietario, prezzo, data_acquisizione FROM libri WHERE id = ?1) WHERE libro_id = ?1 AND numero = (SELECT min(numero) FROM copie WHERE libro_id = ?1)", [from])?;
    c.execute("UPDATE main.copie SET posizione_id = coalesce(posizione_id, (SELECT posizione_id FROM libri WHERE id = ?1)) WHERE libro_id = ?1", [from])?;
    let ids: Vec<i64> = c.prepare("SELECT id FROM copie WHERE libro_id = ? ORDER BY numero")?.query_map([from], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let top: i64 = c.query_row("SELECT coalesce(max(numero), 0) FROM copie WHERE libro_id = ?", [to], |r| r.get(0))?;
    for (n, i) in ids.iter().enumerate() { c.execute("UPDATE main.copie SET libro_id = ?, numero = ? WHERE id = ?", [to, top + 1 + n as i64, *i])?; }
    // the first copy of something only wished for: its record already takes what the other said
    if top == 0 { c.execute("UPDATE main.copie SET posizione_id = NULL, condizione = NULL, proprietario = NULL, prezzo = NULL, data_acquisizione = NULL WHERE libro_id = ? AND numero = 1", [to])?; }
    Ok(())
}
