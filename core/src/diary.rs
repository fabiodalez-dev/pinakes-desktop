//! What happens to an item over the years: every time it was read, the notes taken, the photographs.
use crate::{browse, catalog, pictures, readers, text, App, Error, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};

fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }
fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
fn word(b: &Value, k: &str) -> Option<String> { b[k].as_str().map(text::trim).filter(|s| !s.is_empty()).map(String::from) }
fn yes(v: &Value) -> bool { *v == 1 || *v == true || *v == "1" }

fn date(b: &Value, k: &str) -> Res<Option<String>> {
    match word(b, k) {
        Some(d) if !catalog::is_date(&d) => Err(bad("Data non valida.", k)),
        d => Ok(d),
    }
}

/// The reading an item shows as its own: the one going on, else the last that ended.
const LAST: &str = " ORDER BY (fine IS NULL AND abbandonata = 0) DESC, coalesce(fine, inizio) DESC, id DESC LIMIT 1";

/// After an item was saved: its state and its dates are those of its last reading, or begin another one.
pub fn follow(c: &Connection, id: i64, old: Option<&Value>, voted: bool) -> Res<()> {
    type Now = (String, Option<String>, Option<String>, Option<f64>);
    let (state, from, to, vote): Now = c.query_row("SELECT stato_lettura, date_started, date_read, rating FROM libri WHERE id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    let was = old.map(|o| o["stato_lettura"].as_str().unwrap_or("")).unwrap_or("da_leggere");
    let same = old.is_some_and(|o| was == state && o["date_started"].as_str() == from.as_deref() && o["date_read"].as_str() == to.as_deref());
    if same && !(voted && old.is_some_and(|o| o["rating"].as_f64() != vote)) { return Ok(()); }
    let last: Option<(i64, bool)> = c.query_row(&format!("SELECT id, fine IS NULL AND abbandonata = 0 FROM letture WHERE libro_id = ? {LAST}"), [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if state == "da_leggere" {
        // begun by mistake: unless something was written about it, it never happened
        if let Some((l, true)) = last { c.execute("DELETE FROM main.letture WHERE id = ? AND nota IS NULL", [l])?; }
        return Ok(());
    }
    // an end that comes before the beginning is of an older file: it is not a reading
    let to = to.filter(|t| state != "in_lettura" && from.as_ref().is_none_or(|f| t >= f));
    // what ended stays as it was: this is another time
    let again = was != state && (state == "in_lettura" || was == "da_leggere");
    let known = |c: &Connection| -> Res<bool> { Ok(c.query_row("SELECT EXISTS (SELECT 1 FROM letture WHERE libro_id = ? AND inizio IS ? AND fine IS ?)", params![id, from, to], |r| r.get(0))?) };
    // nor is the one going on a row that has ended: put in already begun, it has no row yet
    match last.filter(|(_, open)| *open || !(again || was == "in_lettura")) {
        Some((l, _)) => { c.execute("UPDATE main.letture SET inizio = ?, fine = ?, abbandonata = ?, voto = CASE WHEN ? THEN ? ELSE voto END WHERE id = ?", params![from, to, state == "abbandonato", voted, vote, l])?; }
        None if (from.is_some() || to.is_some()) && !known(c)? => { c.execute("INSERT INTO main.letture (libro_id, inizio, fine, abbandonata, voto, lettore_id) VALUES (?,?,?,?,?,?)", params![id, from, to, state == "abbandonato", if state == "in_lettura" { None } else { vote }, readers::id()])?; }
        None => {}
    }
    Ok(())
}

/// The state of an item said by one button. The answer, given to `take_back`, puts everything as it was: a reading that begins or
/// ends writes its dates, a row of the diary and leaves the lists, and the old state alone would undo none of that.
pub fn choose(c: &Connection, id: i64, b: &Value) -> Res<Value> {
    let own = catalog::get(c, id)?;
    let rows = || catalog::rows(c, "SELECT id, inizio, fine, abbandonata, voto, nota FROM letture WHERE libro_id = ? ORDER BY id", &[Sql::Integer(id)]);
    let (was, places) = (rows()?, browse::places(c, id)?);
    catalog::save(c, Some(id), &json!({ "stato_lettura": b["stato_lettura"].as_str().ok_or_else(|| bad("Valore non valido.", "stato_lettura"))? }))?;
    let now = rows()?;
    let same = |l: &[Value], r: &Value| l.iter().any(|x| x["id"] == r["id"]);
    Ok(json!({
        "ora": b["stato_lettura"], "stato_lettura": own["stato_lettura"], "date_started": own["date_started"], "date_read": own["date_read"], "pagina_corrente": own["pagina_corrente"], "liste": places,
        "nuove": now.iter().filter(|r| !same(&was, r)).map(|r| r["id"].clone()).collect::<Vec<_>>(),
        "letture": was.iter().filter(|r| !now.contains(r)).collect::<Vec<_>>(),
    }))
}

/// Puts back what `choose` said. What came after it is not thrown away: then nothing is touched.
pub fn take_back(c: &Connection, id: i64, b: &Value) -> Res<()> {
    let late = || Error::new(409, "Nel frattempo la lettura è cambiata.");
    if catalog::get(c, id)?["stato_lettura"] != b["ora"] { return Err(late()); }
    let state = b["stato_lettura"].as_str().filter(|s| ["da_leggere", "in_lettura", "letto", "abbandonato"].contains(s)).ok_or_else(|| bad("Valore non valido.", "stato_lettura"))?;
    for r in b["nuove"].as_array().into_iter().flatten().filter_map(Value::as_i64) {
        // something was written about it: it is no longer only the touch of a button
        if c.execute("DELETE FROM main.letture WHERE id = ?1 AND nota IS NULL AND id IN (SELECT id FROM letture WHERE libro_id = ?2)", [r, id])? == 0 { return Err(late()); }
    }
    for r in b["letture"].as_array().into_iter().flatten() {
        let (from, to, left, vote) = (date(r, "inizio")?, date(r, "fine")?, yes(&r["abbandonata"]), catalog::vote(&r["voto"], "voto")?);
        let there = c.execute("UPDATE main.letture SET inizio = ?1, fine = ?2, abbandonata = ?3, voto = ?4 WHERE id = ?5 AND id IN (SELECT id FROM letture WHERE libro_id = ?6)", params![from, to, left, vote, r["id"].as_i64(), id])?;
        if there == 0 { c.execute("INSERT INTO main.letture (libro_id, inizio, fine, abbandonata, voto, nota, lettore_id) VALUES (?,?,?,?,?,?,?)", params![id, from, to, left, vote, word(r, "nota"), readers::id()])?; }
    }
    readers::write(c, id, &["stato_lettura", "date_started", "date_read", "pagina_corrente"], vec![state.to_string().into(), date(b, "date_started")?.into(), date(b, "date_read")?.into(), b["pagina_corrente"].as_i64().into()])?;
    browse::put_back(c, id, &b["liste"])
}

/// An item put in as already begun, of which nobody said when, is being read with nothing in the diary: the day it
/// was put in, before which no reading that ended can be this one. Asked before the diary changes.
pub fn unwritten(c: &Connection, book: i64) -> Res<Option<String>> {
    Ok(c.query_row("SELECT CASE WHEN stato_lettura = 'in_lettura' AND NOT EXISTS (SELECT 1 FROM letture x WHERE x.libro_id = l.id AND x.fine IS NULL AND x.abbandonata = 0) THEN date(l.created_at, 'localtime') END FROM libri l WHERE l.id = ?", [book], |r| r.get(0))?)
}

/// After the diary changed: the item shows its last reading. `going` is what `unwritten` said before the change.
pub fn show(c: &Connection, book: i64, going: Option<&str>) -> Res<()> {
    type Last = (Option<String>, Option<String>, bool, Option<f64>);
    let last: Option<Last> = c.query_row(&format!("SELECT inizio, fine, abbandonata, voto FROM letture WHERE libro_id = ? {LAST}"), [book], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()?;
    match last {
        // what ended before the item was here is another time: the reading going on goes on
        Some((from, to, left, _)) if going.is_some_and(|d| (left || to.is_some()) && to.as_deref().or(from.as_deref()).is_some_and(|e| e < d)) => {}
        None if going.is_some() => {}
        Some((from, to, left, vote)) => {
            let state = if left { "abbandonato" } else if to.is_some() { "letto" } else { "in_lettura" };
            let (mut cols, mut vals) = (vec!["stato_lettura", "date_started", "date_read"], vec![Sql::from(state.to_string()), from.into(), to.into()]);
            if let Some(v) = vote { cols.push("rating"); vals.push(v.into()); }
            readers::write(c, book, &cols, vals)?;
        }
        // a book may be read without anybody knowing when
        None => {
            let state: String = c.query_row("SELECT CASE stato_lettura WHEN 'in_lettura' THEN 'da_leggere' ELSE stato_lettura END FROM libri WHERE id = ?", [book], |r| r.get(0))?;
            readers::write(c, book, &["stato_lettura", "date_started", "date_read"], vec![state.into(), Sql::Null, Sql::Null])?;
        }
    }
    Ok(())
}

pub fn of(c: &Connection, book: i64) -> Res<Value> {
    catalog::get_any(c, book)?;
    let id = [Sql::Integer(book)];
    Ok(json!({
        "letture": catalog::rows(c, "SELECT * FROM letture WHERE libro_id = ? ORDER BY (fine IS NULL AND abbandonata = 0) DESC, coalesce(fine, inizio) DESC, id DESC", &id)?,
        "appunti": catalog::rows(c, "SELECT a.*, s.id AS segno_id, s.digitale_id FROM appunti a LEFT JOIN segni s ON s.appunto_id = a.id WHERE a.libro_id = ? ORDER BY a.quando DESC, a.id DESC", &id)?,
        "sedute": crate::reading::of(c, book)?,
        "tempo": crate::reading::time(c, book)?,
        "foto": catalog::rows(c, "SELECT f.*, coalesce(pe.nome, p.persona) AS persona FROM foto f LEFT JOIN prestiti p ON p.id = f.prestito_id LEFT JOIN persone pe ON pe.id = p.persona_id WHERE f.libro_id = ? ORDER BY f.id", &id)?,
    }))
}

/// Adds a reading to `book`, or changes the reading `id`: the fields that are not named stay.
pub fn reading(c: &Connection, book: Option<i64>, id: Option<i64>, b: &Value) -> Res<i64> {
    let old = id.map(|i| one(c, "letture", i)).transpose()?;
    let book = old.as_ref().and_then(|o| o["libro_id"].as_i64()).or(book).ok_or_else(gone)?;
    let kept = |k: &str| old.as_ref().map(|o| &o[k]);
    if catalog::get(c, book)?["is_desiderata"] == 1 { return Err(Error::new(409, "Un desiderio non ha ancora un diario di lettura.")); }
    let going = unwritten(c, book)?;
    let when = |k: &str| if b.get(k).is_some() { date(b, k) } else { Ok(kept(k).and_then(|v| v.as_str()).map(String::from)) };
    let (from, to) = (when("inizio")?, when("fine")?);
    let left = if b.get("abbandonata").is_some() { yes(&b["abbandonata"]) } else { kept("abbandonata").is_some_and(yes) };
    let vote = match b.get("voto") {
        None => kept("voto").and_then(|v| v.as_f64()),
        Some(v) => catalog::vote(v, "voto")?,
    };
    let note = if b.get("nota").is_some() { word(b, "nota") } else { kept("nota").and_then(|v| v.as_str()).map(String::from) };
    if from.is_none() && to.is_none() { return Err(bad("Scrivi quando l’hai iniziato o finito.", "fine")); }
    if let (Some(a), Some(z)) = (&from, &to) { if z < a { return Err(bad("La data di fine lettura precede quella di inizio.", "fine")); } }
    if to.is_none() && !left {
        let other: i64 = c.query_row("SELECT count(*) FROM letture WHERE libro_id = ? AND fine IS NULL AND abbandonata = 0 AND id IS NOT ?", params![book, id], |r| r.get(0))?;
        if other > 0 { return Err(bad("C’è già una lettura in corso: scrivi quando è finita questa.", "fine")); }
    }
    let id = match id {
        Some(i) => { c.execute("UPDATE main.letture SET inizio = ?, fine = ?, abbandonata = ?, voto = ?, nota = ? WHERE id = ?", params![from, to, left, vote, note, i])?; i }
        None => { c.execute("INSERT INTO main.letture (libro_id, inizio, fine, abbandonata, voto, nota, lettore_id) VALUES (?,?,?,?,?,?,?)", params![book, from, to, left, vote, note, readers::id()])?; c.last_insert_rowid() }
    };
    show(c, book, going.as_deref())?;
    Ok(id)
}

pub fn forget_reading(c: &Connection, id: i64) -> Res<()> {
    let book = one(c, "letture", id)?["libro_id"].as_i64().unwrap_or(0);
    let going = unwritten(c, book)?;
    c.execute("DELETE FROM main.letture WHERE id = ?", [id])?;
    show(c, book, going.as_deref())
}

/// Adds a note to `book`, or changes the note `id`.
pub fn note(c: &Connection, book: Option<i64>, id: Option<i64>, b: &Value) -> Res<i64> {
    let old = id.map(|i| one(c, "appunti", i)).transpose()?;
    if let Some(i) = book { catalog::get(c, i)?; }
    let kept = |k: &str| if b.get(k).is_some() { word(b, k) } else { old.as_ref().and_then(|o| o[k].as_str().map(String::from)) };
    let words = kept("testo").ok_or_else(|| bad("Scrivi la nota.", "testo"))?;
    let page = kept("pagina").map(|p| p.chars().take(20).collect::<String>());
    let when = if b.get("quando").is_some() { date(b, "quando")? } else { old.as_ref().and_then(|o| o["quando"].as_str().map(String::from)) }.unwrap_or_else(catalog::today);
    let quote = b.get("citazione").or(old.as_ref().map(|o| &o["citazione"])).is_some_and(yes);
    Ok(match id {
        Some(i) => { c.execute("UPDATE main.appunti SET testo = ?, pagina = ?, quando = ?, citazione = ? WHERE id = ?", params![words, page, when, quote, i])?; i }
        None => { c.execute("INSERT INTO main.appunti (libro_id, testo, pagina, quando, citazione, lettore_id) VALUES (?,?,?,?,?,?)", params![book.ok_or_else(gone)?, words, page, when, quote, readers::id()])?; c.last_insert_rowid() }
    })
}

pub fn one(c: &Connection, table: &str, id: i64) -> Res<Value> {
    catalog::rows(c, &format!("SELECT * FROM {table} WHERE id = ?"), &[Sql::Integer(id)])?.into_iter().next().ok_or_else(gone)
}

pub fn drop_row(c: &Connection, table: &str, id: i64) -> Res<()> {
    // looked for as this person sees it, taken from where it is
    one(c, table, id)?;
    c.execute(&format!("DELETE FROM main.{table} WHERE id = ?"), [id])?;
    Ok(())
}

/// Keeps a photograph of an item, or of an item on the day it was lent or came back.
pub fn photo(app: &App, book: i64, loan: Option<i64>, when: &str, words: &str, bytes: &[u8]) -> Res<Value> {
    if !["", "uscita", "rientro"].contains(&when) { return Err(bad("Valore non valido.", "momento")); }
    {
        let c = app.db();
        catalog::get(&c, book)?;
        if let Some(l) = loan { if one(&c, "prestiti", l)?["libro_id"] != book { return Err(gone()); } }
    }
    let img = pictures::photo(bytes).ok_or_else(|| Error::new(422, "Il file non è un'immagine JPEG, PNG, GIF o WebP."))?;
    let name = format!("f{book}-{}.jpg", chrono::Utc::now().timestamp_micros());
    let file = app.dir.join("copertine").join(&name);
    // two photographs in the same instant must not become one
    std::io::Write::write_all(&mut std::fs::OpenOptions::new().write(true).create_new(true).open(&file)?, &img)?;
    let c = app.db();
    let words = Some(text::trim(words)).filter(|s| !s.is_empty());
    if let Err(e) = c.execute("INSERT INTO main.foto (libro_id, prestito_id, momento, file, didascalia) VALUES (?,?,?,?,?)", params![book, loan, when, name, words]) {
        let _ = std::fs::remove_file(&file);
        return Err(e.into());
    }
    one(&c, "foto", c.last_insert_rowid())
}
