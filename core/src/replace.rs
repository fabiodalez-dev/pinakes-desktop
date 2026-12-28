//! Finds a piece of text in one field of many items and puts another in its place.
use crate::{catalog, copies, text, App, Error, Res};
use rusqlite::{types::Value as Sql, Connection};
use serde_json::{json, Value};

/// Where words are written by hand or copied from a catalogue. Codes, votes, dates and what refers to something
/// else are not here: a piece of a number is never what one wants to change in all of them.
const FIELDS: [&str; 23] = ["titolo", "sottotitolo", "descrizione", "parole_chiave", "edizione", "luogo_pubblicazione", "formato", "original_languages", "paese", "interpreti", "tracce", "sottotitoli", "dimensioni",
    "from_where", "condition_lt", "proprietario", "dedica", "review", "private_comment", "personaggi", "arco", "piattaforma", "giocatori"];

/// The part of a long text around its first difference: that is what has to be read.
fn around(s: &str, at: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    let (from, to) = (at.saturating_sub(80), c.len().min(at + 220));
    if c.len() <= 300 { return s.into(); }
    format!("{}{}{}", if from > 0 { "…" } else { "" }, c[from..to].iter().collect::<String>(), if to < c.len() { "…" } else { "" })
}

/// `prova`: every change as it would be, and nothing is kept. What is shown has gone through the same rules as what is saved.
/// `ids`: only these items; without it, all of them.
pub fn run(app: &App, b: &Value) -> Res<Value> {
    let bad = |m: &str, f: &str| Error::new(422, m).with(json!({ "field": f }));
    let field = b["campo"].as_str().unwrap_or("");
    let own: Option<i64> = field.strip_prefix("campo_").and_then(|n| n.parse().ok());
    // a field made at home, as long as it holds words
    let known = match own { Some(n) => crate::fields::list(&app.db())?.iter().any(|f| f["id"] == n && f["tipo"] == "testo"), None => FIELDS.contains(&field) };
    if !known { return Err(bad("In questo campo non si può sostituire.", "campo")); }
    let (find, put) = (b["cerca"].as_str().unwrap_or(""), b["metti"].as_str().unwrap_or(""));
    if find.is_empty() { return Err(bad("Scrivi il testo da cercare.", "cerca")); }
    if find.chars().count() > 500 || put.chars().count() > 5000 { return Err(bad("Il testo è troppo lungo.", "cerca")); }
    let on = |k: &str| b[k] == 1 || b[k] == true;
    let edge = |c: Option<char>| if on("parola") && c.is_some_and(|c| c.is_alphanumeric()) { r"\b" } else { "" };
    let re = regex::Regex::new(&format!("{}{}{}{}", if on("maiuscole") { "" } else { "(?i)" }, edge(find.chars().next()), regex::escape(find), edge(find.chars().last()))).map_err(|_| bad("Il testo è troppo lungo.", "cerca"))?;
    let c = app.db();
    let trial = on("prova");
    if !trial { copies::make(app, &c, "modifica")?; }
    let t = c.unchecked_transaction()?;
    crate::story::from("sostituzione");
    let r = each(&t, field, own, b["ids"].as_array(), |s| re.replace_all(s, regex::NoExpand(put)).into_owned())?;
    if trial { t.rollback()? } else { t.commit()? }
    Ok(r)
}

fn each(c: &Connection, field: &str, own: Option<i64>, only: Option<&Vec<Value>>, change: impl Fn(&str) -> String) -> Res<Value> {
    let only: Option<std::collections::HashSet<i64>> = only.map(|v| v.iter().filter_map(|i| i.as_i64()).collect());
    let (mut done, mut errors) = (vec![], vec![]);
    let from = match own { Some(n) => format!("(SELECT valore FROM campi_valori v WHERE v.campo_id = {n} AND v.libro_id = libri.id)"), None => field.to_string() };
    let read = |id: i64| -> Res<String> { Ok(c.prepare_cached(&format!("SELECT coalesce({from}, '') FROM libri WHERE id = ?"))?.query_row([id], |r| r.get(0))?) };
    for b in catalog::rows(c, &format!("SELECT id, titolo, {from} AS v FROM libri WHERE deleted_at IS NULL AND {from} IS NOT NULL ORDER BY ordine_titolo, id"), &[] as &[Sql])? {
        let (id, old) = (b["id"].as_i64().unwrap_or(0), b["v"].as_str().unwrap_or(""));
        if only.as_ref().is_some_and(|o| !o.contains(&id)) { continue; }
        let mut new = change(old);
        if new == old { continue; }
        if field == "parole_chiave" {
            // a word taken away leaves no empty place, one that was already there does not come twice
            let mut all: Vec<String> = vec![];
            for p in new.split(',').map(text::collapse) { if !p.is_empty() && !all.iter().any(|x| x.to_lowercase() == p.to_lowercase()) { all.push(p); } }
            new = all.join(", ");
        }
        c.execute_batch("SAVEPOINT uno")?;
        match catalog::save(c, Some(id), &match own { Some(n) => json!({ "campi": { n.to_string(): new } }), None => json!({ field: new }) }) {
            Ok(_) => {
                let now = read(id)?;
                let at = old.chars().zip(now.chars()).take_while(|(a, b)| a == b).count();
                if now != old { done.push(json!({ "id": id, "titolo": b["titolo"], "prima": around(old, at), "dopo": around(&now, at) })); }
            }
            Err(e) => { c.execute_batch("ROLLBACK TO uno")?; errors.push(json!({ "id": id, "titolo": b["titolo"], "errore": e.msg })); }
        }
        c.execute_batch("RELEASE uno")?;
    }
    Ok(json!({ "cambiati": done, "errori": errors }))
}
