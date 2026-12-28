//! Everything about a loan besides lending and giving back: finding them, moving the day of the return, who waits,
//! the days of a month, the receipt; and what this house has borrowed from others.
use crate::{catalog::{is_date, rows, today}, people, text, Error, Reply, Req, Res};
use chrono::{Days, Months, NaiveDate};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Value};

fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }
fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
fn date(s: &str) -> Option<NaiveDate> { if is_date(s) { NaiveDate::parse_from_str(s, "%Y-%m-%d").ok() } else { None } }
/// A day somebody wrote, or nothing.
fn written(b: &Value, k: &str) -> Res<Option<String>> {
    match b[k].as_str().map(text::trim).filter(|s| !s.is_empty()) { Some(d) if !is_date(d) => Err(bad("Data non valida.", k)), d => Ok(d.map(String::from)) }
}
fn word(b: &Value, k: &str) -> Option<String> { b[k].as_str().map(text::trim).filter(|s| !s.is_empty()).map(String::from) }

/// WHERE clause of the page of the loans, of its spreadsheet and of its figures: a number and the list behind it are the same question.
/// Every mark is a plain `?`, for whoever has parameters of their own before these.
pub(crate) fn filter(r: &Req) -> Res<(String, Vec<Sql>)> {
    let mut w = String::from("WHERE l.deleted_at IS NULL");
    let mut p = vec![];
    match r.q("stato") {
        "aperti" => w += " AND x.data_restituzione IS NULL",
        "scaduti" => { w += " AND x.data_restituzione IS NULL AND x.data_scadenza < ?"; p.push(Sql::Text(today())) }
        "chiusi" => w += " AND x.data_restituzione IS NOT NULL",
        // came back after the day it was expected
        "tardi" => w += " AND x.data_restituzione > x.data_scadenza",
        _ => {}
    }
    if !r.q("q").is_empty() {
        // a person, a title, or a word of the notes, folded as the search of the collection folds them: «elite» finds «Élite»
        w += " AND (instr(piega(coalesce(pe.nome, x.persona)), ?) OR instr(l.cerca_fold, ?) OR instr(piega(coalesce(x.note, '')), ?))";
        for _ in 0..3 { p.push(Sql::Text(text::fold(text::trim(r.q("q"))))); }
    }
    for (k, sql) in [("persona", "x.persona_id = ?"), ("libro", "x.libro_id = ?"), ("gruppo", "x.persona_id IN (SELECT persona_id FROM persone_gruppi WHERE gruppo_id = ?)")] {
        if r.q(k).is_empty() { continue; }
        w += &format!(" AND {sql}");
        p.push(Sql::Integer(r.q(k).parse().map_err(|_| gone())?));
    }
    if !r.q("media").is_empty() { w += " AND l.tipo_media = ?"; p.push(Sql::Text(r.q("media").into())); }
    for (k, sql) in [("dal", "x.data_prestito >= ?"), ("al", "x.data_prestito <= ?"), ("rientro_dal", "x.data_scadenza >= ?"), ("rientro_al", "x.data_scadenza <= ?")] {
        if r.q(k).is_empty() { continue; }
        if !is_date(r.q(k)) { return Err(bad("Data non valida.", k)); }
        w += &format!(" AND {sql}");
        p.push(Sql::Text(r.q(k).into()));
    }
    Ok((w, p))
}
pub(crate) const FROM: &str = "FROM prestiti x JOIN libri l ON l.id = x.libro_id LEFT JOIN copie k ON k.id = x.copia_id LEFT JOIN persone pe ON pe.id = x.persona_id";

fn find(c: &Connection, w: &str, p: &[Sql], order: &str) -> Res<Vec<Value>> {
    let mut all = vec![Sql::Text(today())];
    all.extend_from_slice(p);
    let mut v = rows(c, &format!("SELECT x.*, coalesce(pe.nome, x.persona) AS persona, pe.contatti, l.titolo, l.copertina, l.tipo_media, l.copie_totali, k.numero AS copia, (x.data_restituzione IS NULL AND x.data_scadenza < ?1) AS scaduto, \
        coalesce(k.etichetta, CASE WHEN l.copie_totali > 1 AND k.numero IS NOT NULL THEN printf('LIB-%06d-%d', l.id, k.numero) ELSE printf('LIB-%06d', l.id) END) AS codice, \
        CAST(max(0, julianday(coalesce(x.data_restituzione, ?1)) - julianday(x.data_prestito)) AS INTEGER) AS giorni, \
        CAST(max(0, julianday(coalesce(x.data_restituzione, ?1)) - julianday(x.data_scadenza)) AS INTEGER) AS ritardo, \
        (SELECT count(*) FROM rinnovi n WHERE n.prestito_id = x.id) AS rinnovi, \
        (SELECT count(*) FROM prenotazioni o WHERE o.libro_id = l.id AND o.prestito_id IS NULL) AS attesa, \
        (SELECT count(*) FROM foto f WHERE f.prestito_id = x.id) AS foto {FROM} {w} ORDER BY {order}"), &all)?;
    for x in &mut v { if x["ritardo"].is_null() { x["ritardo"] = json!(0); } }
    Ok(v)
}

pub fn list(c: &Connection, r: &Req) -> Res<Value> {
    let (w, p) = filter(r)?;
    let order = match r.q("sort") {
        "uscita" => "x.data_prestito DESC, x.id DESC",
        "persona" => "in_ordine(coalesce(pe.nome, x.persona)), coalesce(x.data_scadenza, '9999'), x.id DESC",
        "titolo" => "l.ordine_titolo, x.id DESC",
        "ritardo" => "ritardo DESC, coalesce(x.data_scadenza, '9999'), x.id DESC",
        "durata" => "giorni DESC, x.id DESC",
        "rientrato" => "x.data_restituzione IS NULL, x.data_restituzione DESC, x.id DESC",
        _ => "x.data_restituzione IS NOT NULL, coalesce(x.data_scadenza, '9999'), x.id DESC",
    };
    Ok(json!({ "items": find(c, &w, &p, order)? }))
}
/// One loan with everything about it: the days it was moved to, the photographs, who waits for the same item.
pub fn one(c: &Connection, id: i64) -> Res<Value> {
    let mut x = find(c, "WHERE x.id = ?2", &[Sql::Integer(id)], "1")?.pop().ok_or_else(gone)?;
    let of = |sql: &str, k: &str| rows(c, sql, &[match &x[k] { Value::Null => Sql::Null, v => Sql::Integer(v.as_i64().unwrap_or(0)) }]);
    let (moved, photos, before, theirs, waiting) = (
        of("SELECT id, giorno, da, a FROM rinnovi WHERE prestito_id = ? ORDER BY id", "id")?,
        of("SELECT id, libro_id, file, didascalia, momento, prestito_id FROM foto WHERE prestito_id = ? ORDER BY id", "id")?,
        of("SELECT count(*) AS n FROM prestiti WHERE libro_id = ?", "libro_id")?[0]["n"].clone(),
        of("SELECT count(*) AS n FROM prestiti x JOIN libri l ON l.id = x.libro_id WHERE x.persona_id = ? AND l.deleted_at IS NULL", "persona_id")?[0]["n"].clone(),
        bookings(c, "o.libro_id = ?", &[Sql::Integer(x["libro_id"].as_i64().unwrap_or(0))])?,
    );
    x["storia"] = json!(moved);
    x["immagini"] = json!(photos);
    x["volte"] = before;
    x["volte_persona"] = theirs;
    x["aspettano"] = json!(waiting);
    Ok(x)
}

// ---- a later day -----------------------------------------------------------------

/// Writes that the day of the return was moved.
pub(crate) fn noted(c: &Connection, id: i64, from: Option<&str>, to: &str) -> Res<()> {
    c.execute("INSERT INTO main.rinnovi (prestito_id, giorno, da, a) VALUES (?, ?, ?, ?)", params![id, today(), from, to])?;
    Ok(())
}
/// Moves the day of the return of several loans: to a day, or some days further than each has. From today, when its day has gone by.
pub fn renew(c: &Connection, ids: &[i64], b: &Value) -> Res<Value> {
    let to = written(b, "scadenza")?;
    let days = b["giorni"].as_i64().or_else(|| word(b, "giorni").and_then(|s| s.parse().ok()));
    if to.is_none() && !days.is_some_and(|d| (1..=3650).contains(&d)) { return Err(bad("Valore non valido.", "giorni")); }
    let (mut done, mut left, mut waited, mut why) = (vec![], vec![], vec![], None);
    for id in ids {
        let x = one(c, *id)?;
        let old = x["data_scadenza"].as_str();
        let new = match &to { Some(d) => d.clone(), None => {
            let from = old.and_then(date).unwrap_or_default().max(date(&today()).unwrap_or_default());
            from.checked_add_days(Days::new(days.unwrap_or(0) as u64)).unwrap_or(from).format("%Y-%m-%d").to_string()
        } };
        if !x["data_restituzione"].is_null() { why = Some(bad("Il prestito è già chiuso.", "scadenza")); }
        else if old.is_some_and(|o| *new <= *o) || *new < *x["data_prestito"].as_str().unwrap_or("") { why = Some(bad("La nuova data deve essere successiva a quella attuale.", "scadenza")); }
        else {
            noted(c, *id, old, &new)?;
            c.execute("UPDATE main.prestiti SET data_scadenza = ? WHERE id = ?", params![new, id])?;
            if x["attesa"].as_i64().unwrap_or(0) > 0 { waited.push(x["titolo"].clone()); }
            done.push(json!({ "id": id, "scadenza": new }));
            continue;
        }
        left.push(json!({ "id": id, "titolo": x["titolo"], "errore": why.as_ref().map(|e| e.msg.clone()) }));
    }
    if done.is_empty() { return Err(why.unwrap_or_else(|| bad("Nessun prestito selezionato.", "scadenza"))); }
    Ok(json!({ "rinnovati": done, "saltati": left, "attesi": waited }))
}
/// Takes back the last time the day was moved.
pub fn unrenew(c: &Connection, id: i64) -> Res<()> {
    let x = one(c, id)?;
    if !x["data_restituzione"].is_null() { return Err(Error::new(409, "Il prestito è già chiuso.")); }
    let last = x["storia"].as_array().and_then(|l| l.last()).ok_or_else(gone)?.clone();
    // moved again by hand meanwhile: that day stays, only the line goes
    if last["a"] == x["data_scadenza"] { c.execute("UPDATE main.prestiti SET data_scadenza = ? WHERE id = ?", params![last["da"].as_str(), id])?; }
    c.execute("DELETE FROM main.rinnovi WHERE id = ?", [last["id"].as_i64()])?;
    Ok(())
}
/// Notes that somebody was reminded today. The message is sent by the person, not from here.
pub fn reminded(c: &Connection, ids: &[i64]) -> Res<()> {
    for i in ids { c.execute("UPDATE main.prestiti SET sollecitato = ? WHERE id = ? AND data_restituzione IS NULL", params![today(), i])?; }
    Ok(())
}
/// Takes a loan away from the history. One that came back does not make anybody wait again.
pub fn delete(c: &Connection, id: i64) -> Res<()> {
    c.execute("DELETE FROM main.prenotazioni WHERE prestito_id = (SELECT id FROM prestiti WHERE id = ? AND data_restituzione IS NOT NULL)", [id])?;
    if c.execute("DELETE FROM main.prestiti WHERE id = ?", [id])? == 0 { return Err(gone()); }
    Ok(())
}

// ---- who waits -------------------------------------------------------------------

/// The people who wait, item by item in the order they asked. `pronto`: a copy is at home and it is their turn.
fn bookings(c: &Connection, w: &str, p: &[Sql]) -> Res<Vec<Value>> { bookings_on(c, &today(), w, p) }
/// Whose turn has come on a given day: what the notices say.
pub(crate) fn ready(c: &Connection, day: &str) -> Res<Vec<Value>> { Ok(bookings_on(c, day, "1", &[])?.into_iter().filter(|x| x["pronto"] == 1).collect()) }
fn bookings_on(c: &Connection, day: &str, w: &str, p: &[Sql]) -> Res<Vec<Value>> {
    let mut all = vec![Sql::Text(day.into())];
    all.extend_from_slice(p);
    rows(c, &format!("SELECT o.id, o.libro_id, o.persona_id, o.giorno, o.dal, o.nota, l.titolo, l.copertina, l.tipo_media, pe.nome AS persona, pe.contatti, \
        (SELECT count(*) FROM prenotazioni a WHERE a.libro_id = o.libro_id AND a.prestito_id IS NULL AND (a.ordine, a.id) <= (o.ordine, o.id)) AS posto, \
        (SELECT min(data_scadenza) FROM prestiti x WHERE x.libro_id = l.id AND x.data_restituzione IS NULL) AS rientro, \
        (coalesce(o.dal, '') <= ?1 AND (SELECT count(*) FROM copie k WHERE k.libro_id = l.id AND k.stato <> 'persa') - (SELECT count(*) FROM prestiti x WHERE x.libro_id = l.id AND x.data_restituzione IS NULL) \
            > (SELECT count(*) FROM prenotazioni a WHERE a.libro_id = o.libro_id AND a.prestito_id IS NULL AND coalesce(a.dal, '') <= ?1 AND (a.ordine, a.id) < (o.ordine, o.id))) AS pronto \
        FROM prenotazioni o JOIN libri l ON l.id = o.libro_id JOIN persone pe ON pe.id = o.persona_id WHERE o.prestito_id IS NULL AND l.deleted_at IS NULL AND {w} ORDER BY pronto DESC, l.ordine_titolo, l.id, o.ordine, o.id"), &all)
}
pub fn waiting(c: &Connection, r: &Req) -> Res<Value> {
    let (mut w, mut p) = (vec!["1".to_string()], vec![]);
    for (k, col) in [("libro", "o.libro_id"), ("persona", "o.persona_id")] {
        if !r.q(k).is_empty() { w.push(format!("{col} = ?")); p.push(Sql::Integer(r.q(k).parse().map_err(|_| gone())?)); }
    }
    Ok(json!({ "items": bookings(c, &w.join(" AND "), &p)? }))
}
/// Whose turn it is, now that a copy is at home: told when it comes back.
pub fn next(c: &Connection, book: i64) -> Res<Value> {
    Ok(bookings(c, "o.libro_id = ?", &[Sql::Integer(book)])?.into_iter().find(|x| x["pronto"] == 1).unwrap_or(Value::Null))
}
pub fn book(c: &Connection, b: &Value) -> Res<i64> {
    let item = b["libro_id"].as_i64().ok_or_else(|| bad("Scegli un libro.", "libro_id"))?;
    let l = crate::catalog::get(c, item)?;
    if l["is_desiderata"] == 1 { return Err(Error::new(409, "Un libro dei desideri non si può prestare.")); }
    if l["non_prestare"] == 1 { return Err(Error::new(409, "Hai segnato di non prestarlo: per farlo, toglilo dalla scheda.")); }
    let who = match b["persona_id"].as_i64() { Some(i) => people::get(c, i)?["id"].as_i64().unwrap_or(i), None => people::named(c, b["persona"].as_str().unwrap_or(""))? };
    people::reach(c, who, word(b, "contatto").as_deref())?;
    if c.query_row("SELECT EXISTS (SELECT 1 FROM prestiti WHERE libro_id = ? AND persona_id = ? AND data_restituzione IS NULL)", [item, who], |r| r.get(0))? { return Err(bad("L’elemento è già in prestito a questa persona.", "persona")); }
    // the wait that ended with a loan is no wait
    c.execute("DELETE FROM main.prenotazioni WHERE libro_id = ? AND persona_id = ? AND prestito_id IS NOT NULL", [item, who])?;
    if c.query_row("SELECT EXISTS (SELECT 1 FROM prenotazioni WHERE libro_id = ? AND persona_id = ?)", [item, who], |r| r.get(0))? { return Err(Error::new(409, "Questa persona ha già una prenotazione.").with(json!({ "field": "persona" }))); }
    c.execute("INSERT INTO main.prenotazioni (libro_id, persona_id, giorno, dal, nota, ordine) VALUES (?1, ?2, ?3, ?4, ?5, (SELECT coalesce(max(ordine), 0) + 1 FROM prenotazioni WHERE libro_id = ?1))", params![item, who, today(), written(b, "dal")?, word(b, "nota")])?;
    Ok(c.last_insert_rowid())
}
pub fn book_edit(c: &Connection, id: i64, b: &Value) -> Res<()> {
    let old = crate::diary::one(c, "prenotazioni", id)?;
    let day = if b.get("dal").is_some() { written(b, "dal")? } else { old["dal"].as_str().map(String::from) };
    let note = if b.get("nota").is_some() { word(b, "nota") } else { old["nota"].as_str().map(String::from) };
    c.execute("UPDATE main.prenotazioni SET dal = ?, nota = ? WHERE id = ?", params![day, note, id])?;
    Ok(())
}
pub fn unbook(c: &Connection, id: i64) -> Res<()> {
    if c.execute("DELETE FROM main.prenotazioni WHERE id = ? AND prestito_id IS NULL", [id])? == 0 { return Err(gone()); }
    Ok(())
}
/// Who comes first: the ones not named follow as they were.
pub fn queue(c: &Connection, ids: &[i64]) -> Res<()> {
    let Some(first) = ids.first() else { return Ok(()) };
    let here: Vec<i64> = c.prepare("SELECT id FROM prenotazioni WHERE libro_id = (SELECT libro_id FROM prenotazioni WHERE id = ?) ORDER BY ordine, id")?.query_map([first], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut all: Vec<i64> = vec![];
    for i in ids.iter().filter(|i| here.contains(i)).chain(&here) { if !all.contains(i) { all.push(*i) } }
    for (n, i) in all.iter().enumerate() { c.execute("UPDATE main.prenotazioni SET ordine = ? WHERE id = ?", [n as i64 + 1, *i])?; }
    Ok(())
}
/// Two records of one item (`libro_id`) or two names of one person (`persona_id`) become one. Who waited on both
/// sides waits once: a wait still open stays before one that ended with a loan, then the one that comes first.
pub(crate) fn join(c: &Connection, col: &str, from: i64, to: i64) -> Res<()> {
    let (other, first) = if col == "libro_id" { ("persona_id", "giorno") } else { ("libro_id", "ordine") };
    c.execute(&format!("DELETE FROM main.prenotazioni WHERE id IN (SELECT CASE WHEN (a.prestito_id IS NOT NULL, a.{first}, a.id) < (b.prestito_id IS NOT NULL, b.{first}, b.id) THEN b.id ELSE a.id END \
        FROM main.prenotazioni a JOIN main.prenotazioni b ON b.{other} = a.{other} WHERE a.{col} = ?1 AND b.{col} = ?2)"), [to, from])?;
    if col != "libro_id" { c.execute("UPDATE main.prenotazioni SET persona_id = ? WHERE persona_id = ?", [to, from])?; return Ok(()); }
    // two queues into one: each keeps its order, and of the two in front the one who asked first goes first
    let line = |i: i64| -> Res<Vec<(String, i64)>> { Ok(c.prepare("SELECT giorno, id FROM main.prenotazioni WHERE libro_id = ? ORDER BY ordine, id")?.query_map([i], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?) };
    let (a, b) = (line(to)?, line(from)?);
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let id = if j == b.len() || (i < a.len() && a[i] <= b[j]) { i += 1; a[i - 1].1 } else { j += 1; b[j - 1].1 };
        c.execute("UPDATE main.prenotazioni SET libro_id = ?, ordine = ? WHERE id = ?", [to, (i + j) as i64, id])?;
    }
    Ok(())
}

// ---- what is of others -----------------------------------------------------------

pub fn borrowed(c: &Connection, r: &Req) -> Res<Value> {
    let (mut w, mut p) = (vec!["1"], vec![Sql::Text(today())]);
    match r.q("stato") { "aperti" => w.push("x.reso IS NULL"), "chiusi" => w.push("x.reso IS NOT NULL"), _ => {} }
    if !r.q("persona").is_empty() { w.push("x.persona_id = ?"); p.push(Sql::Integer(r.q("persona").parse().map_err(|_| gone())?)); }
    Ok(json!({ "items": rows(c, &format!("SELECT x.*, coalesce(pe.nome, x.persona) AS persona, pe.contatti, (x.reso IS NULL AND x.entro < ?1) AS scaduto FROM presi x LEFT JOIN persone pe ON pe.id = x.persona_id WHERE {} ORDER BY x.reso IS NOT NULL, x.reso DESC, coalesce(x.entro, '9999'), x.id DESC", w.join(" AND ")), &p)? }))
}
/// Writes something borrowed, or changes it: absent keys are left alone. `reso` is the day it was given back.
pub fn borrow(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    let old = id.map(|i| crate::diary::one(c, "presi", i)).transpose()?.unwrap_or(Value::Null);
    let now = |k: &str| if b.get(k).is_some() { word(b, k) } else { old[k].as_str().map(String::from) };
    let title = now("titolo").ok_or_else(|| bad("Il titolo è obbligatorio.", "titolo"))?;
    let who = now("persona").ok_or_else(|| bad("Indica il proprietario.", "persona"))?;
    let person = match old["persona_id"].as_i64() { Some(p) if b.get("persona").is_none() => p, _ => people::named(c, &who)? };
    let from = now("dal").unwrap_or_else(today);
    let (by, back) = (now("entro"), now("reso"));
    for (k, d) in [("dal", Some(&from)), ("entro", by.as_ref()), ("reso", back.as_ref())] {
        if d.is_some_and(|d| !is_date(d) || *d < from) { return Err(bad("Data non valida.", k)); }
    }
    let all = params![title, now("autore"), person, who, from, by, back, now("nota"), id];
    c.execute(if id.is_some() { "UPDATE main.presi SET titolo = ?1, autore = ?2, persona_id = ?3, persona = ?4, dal = ?5, entro = ?6, reso = ?7, nota = ?8 WHERE id = ?9" } else { "INSERT INTO main.presi (titolo, autore, persona_id, persona, dal, entro, reso, nota, id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)" }, all)?;
    Ok(id.unwrap_or_else(|| c.last_insert_rowid()))
}

// ---- the days --------------------------------------------------------------------

/// What happens between two days: out, expected, back, wanted, to be given back to others.
fn days(c: &Connection, from: &str, to: &str) -> Res<Vec<Value>> {
    let loan = |kind: &str, col: &str, more: &str| format!("SELECT x.{col} AS giorno, '{kind}' AS tipo, x.id AS prestito, x.libro_id, l.titolo, x.persona_id, coalesce(pe.nome, x.persona) AS persona, x.data_restituzione IS NOT NULL AS chiuso FROM prestiti x JOIN libri l ON l.id = x.libro_id LEFT JOIN persone pe ON pe.id = x.persona_id WHERE l.deleted_at IS NULL AND x.{col} BETWEEN ?1 AND ?2 {more}");
    rows(c, &format!("SELECT * FROM ({} UNION ALL {} UNION ALL {} \
        UNION ALL SELECT o.dal, 'prenotazione', NULL, o.libro_id, l.titolo, o.persona_id, pe.nome, 0 FROM prenotazioni o JOIN libri l ON l.id = o.libro_id JOIN persone pe ON pe.id = o.persona_id WHERE l.deleted_at IS NULL AND o.prestito_id IS NULL AND o.dal BETWEEN ?1 AND ?2 \
        UNION ALL SELECT x.entro, 'preso', x.id, NULL, x.titolo, x.persona_id, coalesce(pe.nome, x.persona), 0 FROM presi x LEFT JOIN persone pe ON pe.id = x.persona_id WHERE x.reso IS NULL AND x.entro BETWEEN ?1 AND ?2) \
        ORDER BY giorno, CASE tipo WHEN 'scadenza' THEN 0 WHEN 'preso' THEN 1 WHEN 'prenotazione' THEN 2 WHEN 'uscita' THEN 3 ELSE 4 END, titolo",
        // what has come back is no longer expected
        loan("uscita", "data_prestito", ""), loan("scadenza", "data_scadenza", "AND x.data_restituzione IS NULL"), loan("rientro", "data_restituzione", "")), &[Sql::Text(from.into()), Sql::Text(to.into())])
}
pub fn calendar(c: &Connection, month: &str) -> Res<Value> {
    let now = today();
    let first = date(&format!("{}-01", if month.is_empty() { &now[..7] } else { month })).ok_or_else(|| bad("Data non valida.", "mese"))?;
    let last = first.checked_add_months(Months::new(1)).and_then(|d| d.pred_opt()).ok_or_else(|| bad("Data non valida.", "mese"))?;
    let f = |d: NaiveDate| d.format("%Y-%m-%d").to_string();
    Ok(json!({ "mese": first.format("%Y-%m").to_string(), "eventi": days(c, &f(first), &f(last))? }))
}

/// The words of what leaves the program as a file: it is read without the pages that translate.
fn words(c: &Connection) -> Res<[&'static str; 14]> {
    Ok(match crate::db::setting(c, "lingua")?.as_deref() {
        Some("en") => ["Due back", "Wanted", "To give back", "Loan receipt", "Lent to", "Out on", "Back by", "Returned on", "Copy", "Condition", "Notes", "Signature of the borrower", "Signature of the lender", "%-d %b %Y"],
        Some("fr") => ["Retour prévu", "Réservé", "À rendre", "Reçu de prêt", "Prêté à", "Sorti le", "Retour avant le", "Rendu le", "Exemplaire", "État", "Notes", "Signature de l’emprunteur", "Signature du prêteur", "%d/%m/%Y"],
        Some("de") => ["Rückgabe fällig", "Vorgemerkt", "Zurückzugeben", "Leihschein", "Verliehen an", "Verliehen am", "Rückgabe bis", "Zurückgegeben am", "Exemplar", "Zustand", "Notizen", "Unterschrift des Entleihers", "Unterschrift des Verleihers", "%d.%m.%Y"],
        Some("es") => ["Vence", "Reservado", "Por devolver", "Recibo de préstamo", "Prestado a", "Salió el", "Devolución antes del", "Devuelto el", "Ejemplar", "Estado", "Notas", "Firma de quien recibe", "Firma de quien presta", "%d/%m/%Y"],
        Some("ar") => ["موعد الإرجاع", "محجوز", "للإرجاع", "إيصال إعارة", "المستعير", "تاريخ الإعارة", "موعد الإرجاع", "تاريخ الإرجاع", "النسخة", "الحالة", "ملاحظات", "توقيع المستعير", "توقيع المُعير", "%d/%m/%Y"],
        Some("zh") => ["到期日", "已预约", "待归还", "借阅凭证", "借阅人", "借出日期", "应还日期", "归还日期", "复本", "品相", "备注", "借阅人签名", "出借人签名", "%Y年%m月%d日"],
        Some("ca") => ["Venç", "Reservat", "Per tornar", "Rebut de préstec", "Prestat a", "Sortit el", "Devolució abans del", "Tornat el", "Exemplar", "Estat", "Notes", "Signatura de qui rep", "Signatura de qui presta", "%d/%m/%Y"],
        Some("da") => ["Skal tilbage", "Reserveret", "Skal afleveres", "Lånekvittering", "Udlånt til", "Udlånt den", "Tilbage senest", "Afleveret den", "Eksemplar", "Stand", "Noter", "Låntagers underskrift", "Udlåners underskrift", "%d.%m.%Y"],
        _ => ["Scadenza", "Prenotato", "Da restituire", "Ricevuta di prestito", "Prestato a", "Uscito il", "Rientro entro il", "Restituito il", "Copia", "Condizioni", "Note", "Firma di chi prende", "Firma di chi presta", "%d/%m/%Y"],
    })
}
/// A calendar for the other programs: what is expected back, what is wanted for a day, what is to be given back.
pub fn ics(c: &Connection) -> Res<Reply> {
    let w = words(c)?;
    let clean = |s: &str| s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace(['\n', '\r'], "\\n").chars().filter(|c| !c.is_control()).collect::<String>();
    let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Pinakes Desktop//IT\r\nCALSCALE:GREGORIAN\r\n");
    let mut line = |s: String| {
        // no line longer than 75 bytes, and never cut inside a letter
        let (mut n, mut l) = (0, String::new());
        for ch in s.chars() { if n + ch.len_utf8() > 73 { l += "\r\n "; n = 1; } l.push(ch); n += ch.len_utf8(); }
        out += &l;
        out += "\r\n";
    };
    let now = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    for x in days(c, "0000-01-01", "9999-12-31")? {
        let (k, said) = match x["tipo"].as_str().unwrap_or("") { "scadenza" => ("prestito", w[0]), "prenotazione" => ("prenotazione", w[1]), "preso" => ("preso", w[2]), _ => continue };
        let Some(d) = x["giorno"].as_str().and_then(date) else { continue };
        let id = if k == "prenotazione" { format!("{}-{}", x["libro_id"], x["persona_id"]) } else { x["prestito"].to_string() };
        for s in ["BEGIN:VEVENT".into(), format!("UID:{k}-{id}@pinakes-desktop"), format!("DTSTAMP:{now}"), format!("DTSTART;VALUE=DATE:{}", d.format("%Y%m%d")), format!("DTEND;VALUE=DATE:{}", d.succ_opt().unwrap_or(d).format("%Y%m%d")),
            format!("SUMMARY:{}", clean(&format!("{said}: {} ({})", x["titolo"].as_str().unwrap_or(""), x["persona"].as_str().unwrap_or("")))), "TRANSP:TRANSPARENT".into(), "END:VEVENT".into()] { line(s); }
    }
    line("END:VCALENDAR".into());
    Ok(Reply::File { name: format!("pinakes-prestiti-{}.ics", today()), mime: "text/calendar; charset=utf-8".into(), bytes: out.into_bytes() })
}

/// A receipt to print or to keep: one sheet for each person, with all that is asked for.
pub fn receipt(c: &Connection, ids: &[i64]) -> Res<Reply> {
    if ids.is_empty() || ids.len() > 200 { return Err(Error::new(422, "Nessun prestito selezionato.")); }
    let w = words(c)?;
    let day = |v: &Value| v.as_str().and_then(date).map(|d| d.format(w[13]).to_string()).unwrap_or_default();
    let home = crate::db::setting(c, "nome")?.map(|n| text::collapse(&n)).unwrap_or_default();
    let mut people: Vec<(String, Vec<Value>)> = vec![];
    for i in ids {
        let x = one(c, *i)?;
        let who = x["persona"].as_str().unwrap_or("").to_string();
        match people.iter_mut().find(|p| p.0 == who) { Some(p) => p.1.push(x), None => people.push((who, vec![x])) }
    }
    let sheets: Vec<Vec<crate::labels::Line>> = people.into_iter().map(|(who, l)| {
        let mut s = vec![];
        if !home.is_empty() { s.push((home.clone(), true, 11.0, 0.0)); }
        s.push((w[3].into(), true, 20.0, 10.0));
        s.push((format!("{} {who}", w[4]), false, 13.0, 10.0));
        for x in l {
            s.push((x["titolo"].as_str().unwrap_or("").into(), true, 12.0, 18.0));
            let copy = if x["copie_totali"].as_i64().unwrap_or(1) > 1 && !x["copia"].is_null() { format!("{} {} · ", w[8], x["copia"]) } else { String::new() };
            s.push((format!("{copy}{}", x["codice"].as_str().unwrap_or("")), false, 9.0, 3.0));
            let mut when = format!("{} {}", w[5], day(&x["data_prestito"]));
            for (k, i) in [("data_scadenza", 6), ("data_restituzione", 7)] { if !x[k].is_null() { when += &format!("   ·   {} {}", w[i], day(&x[k])); } }
            s.push((when, false, 11.0, 4.0));
            for (k, i) in [("stato_uscita", 9), ("note", 10)] { if let Some(t) = x[k].as_str() { s.push((format!("{}: {t}", w[i]), false, 10.0, 3.0)); } }
        }
        for i in [11, 12] { s.push((format!("{}  ______________________________", w[i]), false, 10.0, 34.0)); }
        s
    }).collect();
    Ok(Reply::File { name: format!("ricevuta-{}.pdf", today()), mime: "application/pdf".into(), bytes: crate::labels::paper(&sheets)? })
}
