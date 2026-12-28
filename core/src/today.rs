//! In questo giorno: a quotation of the diary for the day, and what happened on this day in other years.
//! All of it is of who looks: their quotations, their readings, and of the library only the items they see.
use crate::{catalog, db, figures::CAME, readers, Error, Res};
use chrono::{Datelike, NaiveDate};
use rusqlite::{types::Value as Sql, Connection};
use serde_json::{json, Value};

/// "0" when somebody does not want the card on their overview.
const SHOWN: &str = "in_questo_giorno";
/// The quotation of the day, the day it is of, and the ones that have had their day since they last began again.
const TURN: &str = "citazione_giorno";
/// The memories a card has room for.
const MOST: usize = 3;
const QUOTES: &str = "FROM appunti a JOIN libri l ON l.id = a.libro_id WHERE a.lettore_id IS ?1 AND a.citazione = 1 AND l.deleted_at IS NULL";

fn me() -> Sql { readers::id().map_or(Sql::Null, Sql::Integer) }
/// A number out of some words, the same on every computer: the quotation of a day is not drawn again at every look.
fn mix(s: &str) -> u64 { s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) }

/// Whether somebody wants the card: each one says it for themselves.
pub fn keep(c: &Connection, yes: bool) -> Res<()> {
    let k = readers::mine(c, SHOWN)?;
    if yes { c.execute("DELETE FROM main.impostazioni WHERE chiave = ?", [&k])?; Ok(()) } else { db::set_setting(c, &k, "0") }
}

/// The quotation `day` has: the one already chosen for it, or one that has not had its day yet. When all have had
/// one they begin again, and not from the last. `next` asks for another one for the same day.
fn turn(c: &Connection, day: &str, next: bool) -> Res<Option<(i64, usize)>> {
    let all: Vec<i64> = c.prepare(&format!("SELECT a.id {QUOTES} ORDER BY a.id"))?.query_map([me()], |r| r.get(0))?.collect::<Result<_, _>>()?;
    if all.is_empty() { return Ok(None); }
    let key = readers::mine(c, TURN)?;
    let was = db::setting(c, &key)?.and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(Value::Null);
    let last = was["id"].as_i64();
    if let Some(i) = last.filter(|i| !next && was["giorno"] == day && all.contains(i)) { return Ok(Some((i, all.len()))); }
    // what was taken away meanwhile has no turn to keep
    let mut seen: Vec<i64> = was["visti"].as_array().map(|l| l.iter().filter_map(Value::as_i64).filter(|i| all.contains(i)).collect()).unwrap_or_default();
    let mut left: Vec<i64> = all.iter().copied().filter(|i| !seen.contains(i)).collect();
    if left.is_empty() { seen.clear(); left = all.iter().copied().filter(|i| all.len() == 1 || Some(*i) != last).collect(); }
    let i = left[(mix(&format!("{day} {}", seen.len())) % left.len() as u64) as usize];
    seen.push(i);
    db::set_setting(c, &key, &json!({ "giorno": day, "id": i, "visti": seen }).to_string())?;
    Ok(Some((i, all.len())))
}

/// What happened on this day in the years before: a reading finished or begun, a loan, what came into the
/// library. One of each kind before a second of any, and of each kind the oldest first. The items that came on
/// one day are one memory: `n` of them, as the catalogue lists them for that day.
fn memories(c: &Connection, day: NaiveDate) -> Res<Vec<Value>> {
    let on = day.format("%m-%d").to_string();
    // the 29th of February has no day of its own in the other years: it is remembered on the 28th
    let leap = if on == "02-28" && NaiveDate::from_ymd_opt(day.year(), 2, 29).is_none() { "02-29" } else { "" };
    let p = [me(), Sql::Text(on), Sql::Text(leap.into()), Sql::Text(format!("{:04}", day.year()))];
    let then = |d: &str| format!("length({d}) = 10 AND substr({d}, 6, 5) IN (?2, ?3) AND substr({d}, 1, 4) < ?4");
    let item = "l.id AS libro_id, l.titolo, l.tipo_media";
    let read = "FROM letture x JOIN libri l ON l.id = x.libro_id WHERE x.lettore_id IS ?1 AND l.deleted_at IS NULL";
    let kinds = [
        ("finito", format!("SELECT x.fine AS giorno, {item} {read} AND x.abbandonata = 0 AND {} ORDER BY 1, x.id", then("x.fine"))),
        // a reading of one day is the day it was finished
        ("iniziato", format!("SELECT x.inizio AS giorno, {item} {read} AND NOT (x.abbandonata = 0 AND x.fine IS x.inizio) AND {} ORDER BY 1, x.id", then("x.inizio"))),
        ("prestato", format!("SELECT x.data_prestito AS giorno, {item}, x.persona, x.id AS prestito_id FROM prestiti x JOIN libri l ON l.id = x.libro_id WHERE l.deleted_at IS NULL AND {} ORDER BY 1, x.id", then("x.data_prestito"))),
        // of the ones of a day, the first that was written stands for all
        ("arrivato", format!("SELECT x.giorno, count(*) AS n, min(x.id) AS libro_id, x.titolo, x.tipo_media FROM (SELECT l.id, l.titolo, l.tipo_media, {CAME} AS giorno FROM libri l WHERE l.deleted_at IS NULL AND l.is_desiderata = 0) x WHERE {} GROUP BY x.giorno ORDER BY 1", then("x.giorno"))),
    ];
    let mut of: Vec<std::vec::IntoIter<Value>> = vec![];
    for (kind, sql) in kinds {
        let mut l = catalog::rows(c, &sql, &p)?;
        for x in &mut l { x["tipo"] = json!(kind); x["anni"] = json!(day.year() as i64 - x["giorno"].as_str().and_then(|d| d.get(..4)?.parse::<i64>().ok()).unwrap_or(0)); }
        of.push(l.into_iter());
    }
    let mut out = vec![];
    while out.len() < MOST {
        let before = out.len();
        for l in &mut of { if out.len() < MOST { out.extend(l.next()); } }
        if out.len() == before { break; }
    }
    Ok(out)
}

/// The card of a day: the quotation with the item it is of, and the memories. Nothing at all for who put it away.
pub fn show(c: &Connection, day: NaiveDate) -> Res<Value> { card(c, day, false) }
/// «Un’altra»: another quotation for the same day.
pub fn another(c: &Connection, day: NaiveDate) -> Res<Value> { card(c, day, true) }

fn card(c: &Connection, day: NaiveDate, next: bool) -> Res<Value> {
    let now = day.to_string();
    if db::setting(c, &readers::mine(c, SHOWN)?)?.as_deref() == Some("0") { return Ok(json!({ "mostra": false, "giorno": now, "citazione": null, "ricordi": [] })); }
    let quote = match turn(c, &now, next)? {
        None => Value::Null,
        Some((id, all)) => {
            let mut q = catalog::rows(c, &format!("SELECT a.id, a.testo, a.pagina, l.id AS libro_id, l.titolo, l.tipo_media, (SELECT au.nome FROM libri_autori la JOIN autori au ON au.id = la.autore_id WHERE la.libro_id = l.id ORDER BY la.ordine, au.id LIMIT 1) AS autore {QUOTES} AND a.id = ?2"), &[me(), Sql::Integer(id)])?.pop().ok_or_else(|| Error::new(404, "Elemento non trovato."))?;
            q["altre"] = json!(all - 1);
            q
        }
    };
    Ok(json!({ "mostra": true, "giorno": now, "citazione": quote, "ricordi": memories(c, day)? }))
}
