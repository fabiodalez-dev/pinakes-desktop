//! What is spent on the library, month by month, against what was meant to be spent. Something counts in the month it
//! came into the house, by the day `figures::CAME` gives it, for what `figures::PAID` says it cost, every copy of it:
//! a wish does not count until it arrives, what is in the bin does not, what has left since still does. The counts beside
//! the amounts are what the collection lists with the same question (`q`): what is still here and says a price.
use crate::{catalog::{self, rows}, db, figures::{CAME, PAID}, leave::TOLD, orders, text, Error, Req, Res};
use chrono::Datelike;
use rusqlite::{types::Value as Sql, Connection};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// The two amounts, of the library and not of this computer: what is meant to be spent in a month, and in a year.
pub const KEYS: [&str; 2] = ["budget_mese", "budget_anno"];
/// The shop as it is compared: the same however its capitals and accents were written.
pub const SHOP: &str = "piega(trim(coalesce(l.from_where, '')))";
pub fn shop(s: &str) -> String { text::fold(text::trim(s)) }

/// A budget is nothing, or an amount.
pub fn valid(k: &str, v: &str) -> bool { !KEYS.contains(&k) || catalog::price(v).is_ok() }
fn amount(c: &Connection, k: &str) -> Res<Option<f64>> {
    Ok(db::setting(c, k)?.and_then(|v| catalog::price(&v).ok().flatten()).filter(|v| *v > 0.0))
}

/// Everything that counts, each with the day it came and what it cost: what is in the house, what was in it until it left,
/// and the copies that left alone, on the day their item had come.
fn counted() -> String {
    let named = "trim(coalesce(l.from_where, ''))";
    format!("WITH t AS MATERIALIZED (SELECT l.id, {CAME} AS giorno, {PAID} AS pagato, l.deleted_at IS NULL AS qui, {named} AS negozio, {SHOP} AS bottega, l.tipo_media AS tipo FROM libri l WHERE l.is_desiderata = 0 AND {TOLD} \
        UNION ALL SELECT l.id, coalesce(json_extract(u.copia, '$.entrato'), {CAME}), u.pagato, 0, {named}, {SHOP}, l.tipo_media FROM uscite u JOIN libri l ON l.id = u.libro_id WHERE u.pagato > 0 AND l.is_desiderata = 0 AND {TOLD})")
}
fn cents(v: f64) -> f64 { (v * 100.0).round() / 100.0 }

/// One year of purchases.
pub fn year(c: &Connection, r: &Req) -> Res<Value> {
    let today = chrono::Local::now().date_naive();
    let y: i32 = if r.q("anno").is_empty() { today.year() } else { r.q("anno").parse().ok().filter(|y| (1000..=9999).contains(y)).ok_or_else(|| Error::new(422, "Valore non valido.").with(json!({ "field": "anno" })))? };
    let (a, z) = (format!("{y}-01-01"), format!("{y}-12-31"));
    let within = [Sql::Text(a.clone()), Sql::Text(z.clone())];
    let t = counted();
    let ask = |from: &str, to: &str| json!({ "entrati_da": from, "entrati_a": to, "con_prezzo": 1 });
    let found = rows(c, &format!("{t} SELECT substr(giorno, 1, 7) AS nome, sum(pagato) AS speso, coalesce(sum(qui AND pagato > 0), 0) AS n, coalesce(sum(CASE WHEN NOT qui THEN pagato END), 0) AS usciti FROM t WHERE giorno BETWEEN ?1 AND ?2 GROUP BY 1"), &within)?;
    let (mut months, mut spent, mut n, mut left) = (vec![], 0.0, 0, 0.0);
    for m in 1..=12u32 {
        let name = format!("{y}-{m:02}");
        let x = found.iter().find(|x| x["nome"] == name.as_str());
        let of = |k: &str| x.and_then(|x| x[k].as_f64()).unwrap_or(0.0);
        let last = chrono::NaiveDate::from_ymd_opt(if m == 12 { y + 1 } else { y }, m % 12 + 1, 1).and_then(|d| d.pred_opt()).map_or(format!("{name}-31"), |d| d.to_string());
        spent += of("speso"); n += of("n") as i64; left += of("usciti");
        months.push(json!({ "nome": name, "speso": cents(of("speso")), "n": of("n") as i64, "q": ask(&format!("{name}-01"), &last) }));
    }
    // where and on what: the largest first; what says no shop closes the list, so that the rows make the whole
    let group = |by: &str, name: &str| rows(c, &format!("{t} SELECT {by} AS k, {name} AS nome, min(id) AS primo, round(sum(pagato), 2) AS speso, coalesce(sum(qui AND pagato > 0), 0) AS n FROM t WHERE giorno BETWEEN ?1 AND ?2 GROUP BY {by} HAVING sum(pagato) > 0 ORDER BY speso DESC, in_ordine({name})"), &within);
    let row = |x: &Value, k: &str, v: Value| { let mut q = ask(&a, &z); q[k] = v; json!({ "nome": x["nome"], "n": x["n"], "speso": x["speso"], "q": q }) };
    let shops = group("bottega", "negozio")?;
    let mut by_shop = json!({ "righe": shops.iter().filter(|x| x["k"] != "").map(|x| row(x, "negozio", x["nome"].clone())).collect::<Vec<_>>() });
    if let Some(x) = shops.iter().find(|x| x["k"] == "") { let mut none = row(x, "senza_negozio", json!(1)); none.as_object_mut().map(|o| o.remove("nome")); by_shop["senza"] = none; }
    let kinds: Vec<Value> = group("tipo", "tipo")?.iter().map(|x| row(x, "media", x["nome"].clone())).collect();
    // what each thing finished in the year cost: what was spent on them, whenever it was, by how many they are
    let (read, on_read): (i64, f64) = c.query_row(&format!("SELECT count(*), coalesce(sum({PAID}), 0) FROM libri l WHERE l.is_desiderata = 0 AND {TOLD} AND l.id IN (SELECT libro_id FROM letture WHERE abbandonata = 0 AND fine BETWEEN ?1 AND ?2)"), [&a, &z], |x| Ok((x.get(0)?, x.get(1)?)))?;
    let (gone, got): (i64, f64) = c.query_row(&format!("SELECT count(*), coalesce(sum(u.prezzo), 0) FROM uscite u JOIN libri l ON l.id = u.libro_id WHERE {TOLD} AND u.giorno BETWEEN ?1 AND ?2"), [&a, &z], |x| Ok((x.get(0)?, x.get(1)?)))?;
    let now = today.format("%Y-%m").to_string();
    let this: f64 = c.query_row(&format!("{t} SELECT coalesce(sum(pagato), 0) FROM t WHERE substr(giorno, 1, 7) = ?"), [&now], |x| x.get(0))?;
    let mut years: BTreeSet<i64> = c.prepare(&format!("{t} SELECT CAST(substr(giorno, 1, 4) AS INTEGER) FROM t WHERE pagato > 0 UNION SELECT CAST(substr(u.giorno, 1, 4) AS INTEGER) FROM uscite u JOIN libri l ON l.id = u.libro_id WHERE {TOLD}"))?.query_map([], |x| x.get(0))?.collect::<Result<_, _>>()?;
    years.insert(today.year() as i64);
    Ok(json!({ "anno": y, "anni": years.into_iter().rev().collect::<Vec<_>>(), "budget_mese": amount(c, KEYS[0])?, "budget_anno": amount(c, KEYS[1])?,
        "mesi": months, "totali": { "speso": cents(spent), "n": n, "usciti": cents(left), "q": ask(&a, &z) },
        "negozi": by_shop, "tipi": { "righe": kinds }, "ordini": orders::summary(c, false)?,
        "ricavato": { "n": gone, "ricavato": cents(got), "q": { "anno": y } },
        "letti": { "n": read, "speso": cents(on_read), "per_letto": if read > 0 { json!(cents(on_read / read as f64)) } else { Value::Null } },
        "mese": { "nome": now, "speso": cents(this) } }))
}
