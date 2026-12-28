//! Who borrows: a directory with contacts, a note, a photograph and groups. The same name, whatever its capitals and accents, is the same person.
use crate::{catalog::rows, diary, pictures, text, App, Error, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }

pub fn key(name: &str) -> String { text::collapse(&text::fold(name)) }
/// What is printed on a card.
pub fn code(id: i64) -> String { format!("TES-{id:06}") }

/// The person with this name, new if there is none.
pub fn named(c: &Connection, name: &str) -> Res<i64> {
    let (name, k) = (text::collapse(name), key(name));
    if name.is_empty() { return Err(bad("Scrivi a chi presti il libro.", "persona")); }
    if let Some(i) = c.prepare_cached("SELECT id FROM persone WHERE chiave = ?")?.query_row([&k], |r| r.get(0)).optional()? { return Ok(i); }
    c.execute("INSERT INTO persone (nome, chiave) VALUES (?, ?)", [name, k])?;
    Ok(c.last_insert_rowid())
}

/// Adds lines to a text, the ones it does not have yet.
fn joined(old: Option<&str>, more: &str) -> Option<String> {
    let mut l: Vec<&str> = old.unwrap_or("").lines().filter(|x| !text::trim(x).is_empty()).collect();
    for x in more.lines().map(text::trim).filter(|x| !x.is_empty()) { if !l.iter().any(|o| text::fold(text::trim(o)) == text::fold(x)) { l.push(x); } }
    (!l.is_empty()).then(|| l.join("\n"))
}
/// A contact written in a loan is one more way to reach the person.
pub fn reach(c: &Connection, id: i64, contact: Option<&str>) -> Res<()> {
    let Some(more) = contact else { return Ok(()) };
    let old: Option<String> = c.query_row("SELECT contatti FROM persone WHERE id = ?", [id], |r| r.get(0))?;
    let new = joined(old.as_deref(), more);
    if new != old { c.execute("UPDATE persone SET contatti = ? WHERE id = ?", params![new, id])?; }
    Ok(())
}

/// The names in the loans of version 5 become people, each written as the last time; every contact is kept.
pub fn convert(c: &Connection) -> Res<()> {
    for l in rows(c, "SELECT id, persona, contatto FROM prestiti WHERE persona_id IS NULL ORDER BY id DESC", &[])? {
        let who = l["persona"].as_str().unwrap_or("");
        if text::collapse(who).is_empty() { continue; }
        let p = named(c, who)?;
        reach(c, p, l["contatto"].as_str())?;
        c.execute("UPDATE main.prestiti SET persona_id = ? WHERE id = ?", params![p, l["id"].as_i64()])?;
    }
    Ok(())
}

const SHOWN: &str = "SELECT p.*, (SELECT count(*) FROM prestiti x JOIN libri l ON l.id = x.libro_id WHERE x.persona_id = p.id AND l.deleted_at IS NULL AND x.data_restituzione IS NULL) AS fuori, \
    (SELECT count(*) FROM prestiti x JOIN libri l ON l.id = x.libro_id WHERE x.persona_id = p.id AND l.deleted_at IS NULL) AS prestiti, \
    (SELECT json_group_array(nome) FROM (SELECT g.nome FROM persone_gruppi j JOIN gruppi g ON g.id = j.gruppo_id WHERE j.persona_id = p.id ORDER BY in_ordine(g.nome))) AS gruppi FROM persone p";

fn dress(mut p: Value) -> Value {
    p["gruppi"] = p["gruppi"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(json!([]));
    p["codice"] = json!(code(p["id"].as_i64().unwrap_or(0)));
    p.as_object_mut().map(|o| o.remove("chiave"));
    p
}

/// Everybody, or the ones of a group, or the ones whose name or contacts have these words.
pub fn list(c: &Connection, r: &Req) -> Res<Value> {
    let mut v: Vec<Value> = rows(c, &format!("{SHOWN} ORDER BY in_ordine(p.nome)"), &[])?.into_iter().map(dress).collect();
    let words: Vec<String> = text::fold(r.q("q")).split_whitespace().map(String::from).collect();
    v.retain(|p| {
        let all = text::fold(&format!("{} {} {}", p["nome"].as_str().unwrap_or(""), p["contatti"].as_str().unwrap_or(""), p["codice"].as_str().unwrap_or("")));
        words.iter().all(|w| all.contains(w.as_str())) && (r.q("gruppo").is_empty() || p["gruppi"].as_array().is_some_and(|g| g.iter().any(|g| g.as_str() == Some(r.q("gruppo")))))
    });
    let groups = rows(c, "SELECT g.id, g.nome, (SELECT count(*) FROM persone_gruppi j WHERE j.gruppo_id = g.id) AS n FROM gruppi g ORDER BY in_ordine(g.nome)", &[])?;
    Ok(json!({ "items": v, "gruppi": groups }))
}
pub fn get(c: &Connection, id: i64) -> Res<Value> {
    rows(c, &format!("{SHOWN} WHERE p.id = ?"), &[Sql::Integer(id)])?.into_iter().next().map(dress).ok_or_else(|| Error::new(404, "Elemento non trovato."))
}

/// Adds a person or changes one: absent keys are left alone.
pub fn save(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    let old = id.map(|i| get(c, i)).transpose()?;
    if b.get("nome").is_some() || old.is_none() {
        let name = text::collapse(b["nome"].as_str().unwrap_or(""));
        if name.is_empty() { return Err(bad("Il nome è obbligatorio.", "nome")); }
        if name.chars().count() > 200 { return Err(bad("Il nome può avere al massimo 200 caratteri.", "nome")); }
        let other: Option<i64> = c.query_row("SELECT id FROM persone WHERE chiave = ?1 AND id IS NOT ?2", params![key(&name), id], |r| r.get(0)).optional()?;
        if let Some(o) = other { return Err(Error::new(409, "C’è già una persona con questo nome.").with(json!({ "field": "nome", "id": o }))); }
        if let Some(i) = id { c.execute("UPDATE persone SET nome = ?, chiave = ? WHERE id = ?", params![name, key(&name), i])?; }
    }
    let id = match id { Some(i) => i, None => named(c, b["nome"].as_str().unwrap_or(""))? };
    for k in ["contatti", "nota"] {
        if b.get(k).is_some() { c.execute(&format!("UPDATE persone SET {k} = ? WHERE id = ?"), params![b[k].as_str().map(text::lines).filter(|s| !s.is_empty()), id])?; }
    }
    if let Some(l) = b["gruppi"].as_array() {
        c.execute("DELETE FROM persone_gruppi WHERE persona_id = ?", [id])?;
        for g in l.iter().filter_map(Value::as_str).map(text::collapse).filter(|g| !g.is_empty()) {
            c.execute("INSERT OR IGNORE INTO gruppi (nome) VALUES (?)", [&g])?;
            c.execute("INSERT OR IGNORE INTO persone_gruppi SELECT ?, id FROM gruppi WHERE nome = ?", params![id, g])?;
        }
        tidy(c)?;
    }
    Ok(id)
}
/// A group is there as long as somebody is in it.
fn tidy(c: &Connection) -> Res<()> { c.execute("DELETE FROM gruppi WHERE id NOT IN (SELECT gruppo_id FROM persone_gruppi)", [])?; Ok(()) }

/// The others are other spellings of `keep`: all they had is of one person now. Gives back the photographs nobody has any more.
pub fn merge(c: &Connection, keep: i64, others: &[i64]) -> Res<Vec<Value>> {
    let mut gone = vec![];
    get(c, keep)?;
    for o in others.iter().filter(|o| **o != keep) {
        let (k, x) = (get(c, keep)?, get(c, *o)?);
        for t in ["main.prestiti", "main.richieste", "main.presi", "main.uscite"] { c.execute(&format!("UPDATE {} SET persona_id = ? WHERE persona_id = ?", t), [keep, *o])?; }
        crate::loans::join(c, "persona_id", *o, keep)?;
        c.execute("INSERT OR IGNORE INTO persone_gruppi SELECT ?, gruppo_id FROM persone_gruppi WHERE persona_id = ?", [keep, *o])?;
        c.execute("DELETE FROM persone WHERE id = ?", [o])?;
        let both = |f: &str| joined(k[f].as_str(), x[f].as_str().unwrap_or(""));
        let face = if k["foto"].is_null() { &x["foto"] } else { if !x["foto"].is_null() { gone.push(x["foto"].clone()); } &k["foto"] };
        c.execute("UPDATE persone SET contatti = ?, nota = ?, foto = ? WHERE id = ?", params![both("contatti"), both("nota"), face.as_str(), keep])?;
    }
    Ok(gone)
}

/// Takes a person away. What came back stays written, with the name alone.
pub fn delete(c: &Connection, id: i64) -> Res<Value> {
    let p = get(c, id)?;
    // in the bin too: an item put back would be with nobody
    if c.query_row("SELECT EXISTS (SELECT 1 FROM prestiti WHERE persona_id = ? AND data_restituzione IS NULL)", [id], |r| r.get(0))? { return Err(Error::new(409, "Ha ancora qualcosa in prestito: registra prima la restituzione.")); }
    if c.query_row("SELECT EXISTS (SELECT 1 FROM presi WHERE persona_id = ? AND reso IS NULL)", [id], |r| r.get(0))? { return Err(Error::new(409, "Restano elementi da restituire a questa persona: registra prima la restituzione.")); }
    c.execute("UPDATE main.prestiti SET persona = ?, contatto = NULL WHERE persona_id = ?", params![p["nome"].as_str(), id])?;
    c.execute("UPDATE main.presi SET persona = ? WHERE persona_id = ?", params![p["nome"].as_str(), id])?;
    diary::drop_row(c, "persone", id)?;
    tidy(c)?;
    Ok(p["foto"].clone())
}

/// Keeps the photograph of a person and gives back the one of before.
pub fn face(app: &App, id: i64, bytes: &[u8]) -> Res<Value> {
    get(&app.db(), id)?;
    let img = pictures::photo(bytes).ok_or_else(|| Error::new(422, "Il file non è un'immagine JPEG, PNG, GIF o WebP."))?;
    let name = format!("p{id}-{}.jpg", chrono::Utc::now().timestamp_micros());
    let file = app.dir.join("copertine").join(&name);
    std::io::Write::write_all(&mut std::fs::OpenOptions::new().write(true).create_new(true).open(&file)?, &img)?;
    let c = app.db();
    let old = get(&c, id).and_then(|p| { c.execute("UPDATE persone SET foto = ? WHERE id = ?", params![name, id])?; Ok(p["foto"].clone()) });
    if old.is_err() { let _ = std::fs::remove_file(&file); }
    old
}
