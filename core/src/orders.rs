//! From a wish to a purchase: ordered, on its way, arrived. The state, the day of the order and the day it is expected
//! are of a wish only; the shop and the price are the ones of the record (`from_where`, `prezzo`), and stay with it when
//! it arrives. Nothing of this is in the answers of the lists: it is asked here.
use crate::{budget, catalog::{self, is_date, rows, today}, routes::tx, text, App, Error, Reply, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Value};

pub const STATES: [&str; 2] = ["ordinato", "in_arrivo"];
/// The wishes that were ordered and are not here yet, and among them the ones that should already be.
pub const OPEN: &str = "l.is_desiderata = 1 AND l.acquisto <> ''";
pub const LATE: &str = "l.is_desiderata = 1 AND l.acquisto <> '' AND l.atteso_il < date('now', 'localtime')";

fn bad(msg: &str, field: &str) -> Error { Error::new(422, msg).with(json!({ "field": field })) }
fn gone() -> Error { Error::new(404, "Elemento non trovato.") }
fn num(s: &str) -> Res<i64> { s.parse().map_err(|_| gone()) }
fn ok(v: Value) -> Res<Reply> { Ok(Reply::Json(200, v)) }

pub fn route(app: &App, m: &str, p: &[&str], r: &Req) -> Res<Reply> {
    match (m, p) {
        ("GET", ["orders"]) => ok(list(&app.db(), r.q("desiderata") == "1")?),
        ("GET", ["books", id, "order"]) => ok(one(&app.db(), num(id)?)?),
        ("PUT", ["books", id, "order"]) => {
            let (id, b) = (num(id)?, r.json()?);
            tx(app, |c| change(c, id, &b))?;
            ok(one(&app.db(), id)?)
        }
        _ => Err(gone()),
    }
}

const SHOWN: &str = "SELECT l.id, l.titolo, l.is_desiderata, l.acquisto, l.ordinato_il, l.atteso_il, l.nota_ordine, l.from_where, l.prezzo, l.acquisto <> '' AND coalesce(l.atteso_il < date('now', 'localtime'), 0) AS in_ritardo FROM libri l WHERE l.deleted_at IS NULL";
fn dress(mut x: Value) -> Value {
    x["in_ritardo"] = json!(x["in_ritardo"] == 1);
    x
}

/// How the purchase of one item stands.
pub fn one(c: &Connection, id: i64) -> Res<Value> {
    rows(c, &format!("{SHOWN} AND l.id = ?"), &[Sql::Integer(id)])?.into_iter().next().map(dress).ok_or_else(|| Error::new(404, "Libro non trovato."))
}

/// How many are on their way and what they will cost. `mine`: only the wishes of who asks, as the page of the wishes lists them.
pub fn summary(c: &Connection, mine: bool) -> Res<Value> {
    let own = if mine { " AND l.desidera = 1" } else { "" };
    Ok(c.query_row(&format!("SELECT count(*), coalesce(sum(l.acquisto = 'ordinato'), 0), coalesce(sum(l.acquisto = 'in_arrivo'), 0), coalesce(sum(l.atteso_il < date('now', 'localtime')), 0), round(coalesce(sum(l.prezzo), 0), 2) FROM libri l WHERE l.deleted_at IS NULL AND {OPEN}{own}"), [],
        |r| Ok(json!({ "n": r.get::<_, i64>(0)?, "ordinati": r.get::<_, i64>(1)?, "in_arrivo": r.get::<_, i64>(2)?, "in_ritardo": r.get::<_, i64>(3)?, "impegnato": r.get::<_, f64>(4)? })))?)
}

/// The orders on their way, the one expected first at the top; what they add up to; the shops already written, the most used first.
pub fn list(c: &Connection, mine: bool) -> Res<Value> {
    let own = if mine { " AND l.desidera = 1" } else { "" };
    let mut v = summary(c, mine)?;
    v["items"] = rows(c, &format!("{SHOWN} AND {OPEN}{own} ORDER BY l.atteso_il IS NULL, l.atteso_il, l.ordinato_il IS NULL, l.ordinato_il, l.id"), &[])?.into_iter().map(dress).collect();
    v["negozi"] = json!(shops(c)?);
    Ok(v)
}
/// Each shop once, as it was written the first time.
pub fn shops(c: &Connection) -> Res<Vec<String>> {
    Ok(c.prepare(&format!("SELECT trim(l.from_where), min(l.id), count(*) AS n FROM libri l WHERE l.deleted_at IS NULL AND {} <> '' GROUP BY {} ORDER BY n DESC, in_ordine(trim(l.from_where)) LIMIT 200", budget::SHOP, budget::SHOP))?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)
}

/// Writes what is said of an order, and only that: the state, the two days, the note; the shop and the price go to the
/// record as any change of it. Only a wish has an order.
pub fn change(c: &Connection, id: i64, b: &Value) -> Res<()> {
    let l = catalog::get(c, id)?;
    if l["is_desiderata"] != 1 { return Err(Error::new(409, "Non è più un desiderio: è già nella collezione.")); }
    let old = one(c, id)?;
    let has = |k: &str| b.get(k).is_some();
    let s = |k: &str| b[k].as_str().map(text::trim).filter(|s| !s.is_empty()).map(String::from);
    let now = |k: &str| if has(k) { s(k) } else { old[k].as_str().map(String::from) };
    let state = now("acquisto").unwrap_or_default();
    if !state.is_empty() && !STATES.contains(&state.as_str()) { return Err(bad("Valore non valido.", "acquisto")); }
    for k in ["ordinato_il", "atteso_il"] { if now(k).is_some_and(|d| !is_date(&d)) { return Err(bad("Data non valida.", k)); } }
    // an order was made on some day: today, when nobody says which
    let ordered = now("ordinato_il").or_else(|| (!state.is_empty()).then(today));
    let expected = now("atteso_il");
    if let (Some(a), Some(z)) = (&ordered, &expected) { if z < a { return Err(bad("La data attesa precede quella dell’ordine.", "atteso_il")); } }
    let note = now("nota_ordine").map(|n| text::collapse(&n));
    if note.as_ref().is_some_and(|n| n.chars().count() > 500) { return Err(bad("Valore non valido.", "nota_ordine")); }
    let mut record = json!({});
    for k in ["from_where", "prezzo"] { if has(k) { record[k] = b[k].clone(); } }
    if record.as_object().is_some_and(|o| !o.is_empty()) { catalog::save(c, Some(id), &record)?; }
    c.execute("UPDATE main.libri SET acquisto = ?, ordinato_il = ?, atteso_il = ?, nota_ordine = ?, updated_at = datetime('now') WHERE id = ?", params![state, ordered, expected, note, id])?;
    Ok(())
}
