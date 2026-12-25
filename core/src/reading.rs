//! Sittings with an item: pages and minutes of a day, the timer that counts them, the pace of who reads,
//! how long an item takes at that pace, and what the years of reading look like.
use crate::{catalog, db, diary, readers, text, Error, Res};
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Map, Value};

/// Pages an hour of somebody who has not measured their own: the page says it is only a guess.
pub const USUAL: f64 = 40.0;
/// Pages a minute: the ones of this item, or of its reader, after half an hour in all, for less than that says nothing.
const PACE: &str = "coalesce((SELECT CASE WHEN sum(minuti) >= 30 THEN sum(pagine) * 1.0 / sum(minuti) END FROM sedute WHERE libro_id = l.id AND pagine > 0 AND minuti > 0), (SELECT CASE WHEN sum(minuti) >= 30 THEN sum(pagine) * 1.0 / sum(minuti) END FROM sedute WHERE pagine > 0 AND minuti > 0), 40.0 / 60)";

fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }
fn gone() -> Error { Error::new(404, "Elemento non trovato.") }

/// How much of an item is done, from 0 to 1, in the unit its reader chose.
const DONE: &str = "min(1.0, max(0.0, coalesce(CASE l.avanzamento_in WHEN 'percento' THEN l.pagina_corrente / 100.0 WHEN 'minuti' THEN l.pagina_corrente * 1.0 / nullif(l.durata_minuti, 0) ELSE l.pagina_corrente * 1.0 / nullif(l.numero_pagine, 0) END, 0)))";
/// Minutes an item takes from the first page to the last. What is heard or seen lasts what it lasts.
fn whole() -> String { format!("CASE WHEN l.tipo_media IN ('audiolibro','disco','dvd') THEN nullif(l.durata_minuti, 0) * 1.0 ELSE nullif(l.numero_pagine, 0) / {PACE} END") }
/// Minutes still to go: all of them, unless the item is being read.
pub fn left() -> String { format!("({}) * (1.0 - CASE WHEN l.stato_lettura = 'in_lettura' THEN {DONE} ELSE 0 END)", whole()) }

/// How long an item takes, how long is left, and whose pace that is.
pub fn time(c: &Connection, book: i64) -> Res<Value> {
    let mut v = catalog::rows(c, &format!("SELECT CAST(round({}) AS INTEGER) AS totale, CAST(round({}) AS INTEGER) AS resta, {DONE} AS fatto, l.tipo_media IN ('audiolibro','disco','dvd') AS durata FROM libri l WHERE l.id = ?", whole(), left()), &[Sql::Integer(book)])?.pop().ok_or_else(gone)?;
    // some are slower than others
    let own = pace(c, Some(book))?;
    let here = own["stimato"] == false;
    let p = if here { own } else { pace(c, None)? };
    v["qui"] = json!(here);
    v["pagine_ora"] = p["pagine_ora"].clone();
    v["stimato"] = p["stimato"].clone();
    Ok(v)
}

/// Pages an hour: `mie` measured, or null; `pagine_ora` the ones to reckon with; `stimato` when they are nobody's.
pub fn pace(c: &Connection, book: Option<i64>) -> Res<Value> {
    let (pages, mins): (i64, i64) = c.query_row("SELECT coalesce(sum(pagine), 0), coalesce(sum(minuti), 0) FROM sedute WHERE pagine > 0 AND minuti > 0 AND (?1 IS NULL OR libro_id = ?1)", [book], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let mine = (mins >= 30).then(|| (pages as f64 * 60.0 / mins as f64).round().max(1.0));
    Ok(json!({ "mie": mine, "pagine_ora": mine.unwrap_or(USUAL), "stimato": mine.is_none() }))
}

pub fn of(c: &Connection, book: i64) -> Res<Vec<Value>> {
    catalog::rows(c, "SELECT * FROM sedute WHERE libro_id = ? ORDER BY giorno DESC, id DESC", &[Sql::Integer(book)])
}

/// A whole number the person wrote, or nothing.
fn number(b: &Value, k: &str, most: i64) -> Res<Option<i64>> {
    let n = match &b[k] {
        Value::Null => return Ok(None),
        Value::String(s) if text::trim(s).is_empty() => return Ok(None),
        Value::String(s) => text::trim(s).parse().ok(),
        v => v.as_i64(),
    };
    n.filter(|n| (0..=most).contains(n)).map(Some).ok_or_else(|| bad("Valore non valido.", k))
}

/// Adds a sitting to `book`, or changes the sitting `id`. `arrivo` is the point reached, in the unit of the
/// item: it moves the bookmark, and says how many pages or minutes went by when nobody wrote them.
pub fn sitting(c: &Connection, book: Option<i64>, id: Option<i64>, b: &Value) -> Res<i64> {
    let old = id.map(|i| diary::one(c, "sedute", i)).transpose()?;
    let book = old.as_ref().and_then(|o| o["libro_id"].as_i64()).or(book).ok_or_else(gone)?;
    let item = catalog::get(c, book)?;
    if item["is_desiderata"] == 1 { return Err(Error::new(409, "Un desiderio non ha ancora un diario di lettura.")); }
    let kept = |k: &str| old.as_ref().map_or(Value::Null, |o| o[k].clone());
    let day = match b.get("giorno").and_then(|v| v.as_str()).map(text::trim).filter(|s| !s.is_empty()) {
        Some(d) if !catalog::is_date(d) => return Err(bad("Data non valida.", "giorno")),
        Some(d) => d.to_string(),
        None => kept("giorno").as_str().map_or_else(catalog::today, String::from),
    };
    let field = |k: &str, most: i64| if b.get(k).is_some() { number(b, k, most) } else { Ok(kept(k).as_i64()) };
    let (mut pages, mut mins) = (field("pagine", 20_000)?, field("minuti", 1440)?);
    let note = if b.get("nota").is_some() { b["nota"].as_str().map(text::trim).filter(|s| !s.is_empty()).map(String::from) } else { kept("nota").as_str().map(String::from) };
    let unit = item["avanzamento_in"].as_str().unwrap_or("pagine");
    let at = if id.is_none() { number(b, "arrivo", if unit == "percento" { 100 } else { 1_000_000 })? } else { None };
    if let Some(at) = at {
        let gone_by = (at - item["pagina_corrente"].as_i64().unwrap_or(0)).max(0);
        match unit {
            "minuti" => mins = mins.or(Some(gone_by.min(1440))),
            "percento" => pages = pages.or(item["numero_pagine"].as_i64().map(|n| (gone_by as f64 * n as f64 / 100.0).round() as i64)),
            _ => pages = pages.or(Some(gone_by.min(20_000))),
        }
    }
    if pages.unwrap_or(0) == 0 && mins.unwrap_or(0) == 0 { return Err(bad("Scrivi quante pagine o quanti minuti.", "pagine")); }
    let id = match id {
        Some(i) => { c.execute("UPDATE main.sedute SET giorno = ?, pagine = ?, minuti = ?, nota = ? WHERE id = ?", params![day, pages, mins, note, i])?; i }
        None => { c.execute("INSERT INTO main.sedute (libro_id, giorno, pagine, minuti, nota, lettore_id) VALUES (?,?,?,?,?,?)", params![book, day, pages, mins, note, readers::id()])?; c.last_insert_rowid() }
    };
    if old.is_none() {
        let mut set = Map::new();
        if item["stato_lettura"] == "da_leggere" { set.insert("stato_lettura".into(), json!("in_lettura")); set.insert("date_started".into(), json!(day)); }
        if let Some(at) = at {
            set.insert("pagina_corrente".into(), json!(at));
            let all = match unit { "percento" => Some(100), "minuti" => item["durata_minuti"].as_i64(), _ => item["numero_pagine"].as_i64().filter(|n| *n > 0) };
            if all.is_some_and(|n| at >= n) && ["da_leggere", "in_lettura"].contains(&item["stato_lettura"].as_str().unwrap_or("")) {
                set.insert("stato_lettura".into(), json!("letto"));
                set.insert("date_read".into(), json!(item["date_started"].as_str().map_or(day.clone(), |d| day.clone().max(d.into()))));
            }
        }
        if !set.is_empty() { catalog::save(c, Some(book), &Value::Object(set))?; }
        if b["cronometro"] == 1 && clock(c)?.is_some_and(|t| t["libro_id"] == book) { stop(c)?; }
    }
    Ok(id)
}

// ---- the timer: it is in the library, so that it goes on from one page to another and after a restart ----

/// Everybody has a timer of their own.
fn clock_of(c: &Connection) -> Res<String> { readers::mine(c, "cronometro") }
fn now() -> i64 { chrono::Utc::now().timestamp() }
fn stop(c: &Connection) -> Res<()> { c.execute("DELETE FROM impostazioni WHERE chiave = ?", [clock_of(c)?])?; Ok(()) }
fn clock(c: &Connection) -> Res<Option<Value>> { Ok(db::setting(c, &clock_of(c)?)?.and_then(|s| serde_json::from_str(&s).ok())) }
/// Whether the timer is counting the minutes of this item.
pub fn counts(c: &Connection, book: i64) -> Res<bool> { Ok(clock(c)?.is_some_and(|t| t["libro_id"] == book && t["da"].is_i64())) }
fn seconds(t: &Value) -> i64 { t["prima"].as_i64().unwrap_or(0) + t["da"].as_i64().map_or(0, |d| (now() - d).max(0)) }

/// The timer that is going, or stands still, with the item it is for.
pub fn timer(c: &Connection) -> Res<Value> {
    let Some(t) = clock(c)? else { return Ok(json!({ "cronometro": null })) };
    // the library may have been put back from a copy where that number is another item
    let Some(b) = catalog::get(c, t["libro_id"].as_i64().unwrap_or(0)).ok().filter(|b| b["created_at"] == t["creato"]) else { return Ok(json!({ "cronometro": null })) };
    let mut item = Map::new();
    for k in ["id", "titolo", "tipo_media", "avanzamento_in", "pagina_corrente", "numero_pagine", "durata_minuti"] { item.insert(k.into(), b[k].clone()); }
    Ok(json!({ "cronometro": { "libro": item, "secondi": seconds(&t), "corre": t["da"].is_i64() } }))
}

pub fn turn(c: &Connection, b: &Value) -> Res<Value> {
    let going = if timer(c)?["cronometro"].is_null() { None } else { clock(c)? };
    match (b["azione"].as_str().unwrap_or(""), going) {
        ("avvia", going) => {
            let item = catalog::get(c, b["libro_id"].as_i64().ok_or_else(gone)?)?;
            if item["is_desiderata"] == 1 { return Err(Error::new(409, "Un desiderio non ha ancora un diario di lettura.")); }
            if going.is_some_and(|t| t["libro_id"] != item["id"]) { return Err(Error::new(409, "Il cronometro è già di un altro titolo: prima fermalo.")); }
            db::set_setting(c, &clock_of(c)?, &json!({ "libro_id": item["id"], "creato": item["created_at"], "prima": 0, "da": now() }).to_string())?;
        }
        ("pausa", Some(mut t)) => { t["prima"] = json!(seconds(&t)); t["da"] = Value::Null; db::set_setting(c, &clock_of(c)?, &t.to_string())?; }
        ("riprendi", Some(mut t)) => if t["da"].is_null() { t["da"] = json!(now()); db::set_setting(c, &clock_of(c)?, &t.to_string())?; },
        ("butta", _) => stop(c)?,
        // paused in one window and thrown away in another
        (_, None) => return Err(gone()),
        _ => return Err(Error::new(422, "Valore non valido.")),
    }
    timer(c)
}

// ---- what the years look like ----

/// The figures behind the charts: the months and the weeks of a year, and all the years.
pub fn figures(c: &Connection, year: i32) -> Res<Value> {
    let y = [Sql::Text(year.to_string())];
    // what was left has often no last day: it counts when it was begun
    let ends = "(SELECT x.libro_id, x.abbandonata, coalesce(x.fine, CASE WHEN x.abbandonata = 1 THEN x.inizio END) AS quando, x.inizio, x.fine FROM letture x JOIN libri l ON l.id = x.libro_id WHERE l.deleted_at IS NULL)";
    let sat = "sedute s JOIN libri l ON l.id = s.libro_id AND l.deleted_at IS NULL";
    // the ones with most in them, and what they had in each year
    let over = |who: &str, join: &str| -> Res<Vec<Value>> {
        let list = catalog::rows(c, &format!("SELECT {who}, substr(e.quando, 1, 4) AS anno, count(DISTINCT e.rowid_) AS n FROM (SELECT row_number() OVER () AS rowid_, * FROM {ends}) e {join} WHERE e.abbandonata = 0 AND e.quando IS NOT NULL GROUP BY 1, 2, 3 ORDER BY 2, 3"), &[])?;
        let mut all: Vec<Value> = vec![];
        for x in list {
            let n = x["n"].as_i64().unwrap_or(0);
            let i = all.iter().position(|a| a["id"] == x["id"]).unwrap_or_else(|| { all.push(json!({ "id": x["id"], "nome": x["nome"], "n": 0, "anni": {} })); all.len() - 1 });
            all[i]["n"] = json!(all[i]["n"].as_i64().unwrap_or(0) + n);
            all[i]["anni"][x["anno"].as_str().unwrap_or("")] = json!(n);
        }
        all.sort_by_key(|a| -a["n"].as_i64().unwrap_or(0));
        all.truncate(8);
        Ok(all)
    };
    let mut pace = pace(c, None)?;
    let days = catalog::rows(c, &format!("SELECT count(DISTINCT s.giorno) AS giorni, coalesce(sum(s.minuti), 0) AS minuti, coalesce(sum(s.pagine), 0) AS pagine, count(*) AS sedute FROM {sat} WHERE substr(s.giorno, 1, 4) = ?"), &y)?.remove(0);
    for k in ["giorni", "minuti", "pagine", "sedute"] { pace[k] = days[k].clone(); }
    pace["giorni_libro"] = catalog::rows(c, &format!("SELECT round(avg(julianday(fine) - julianday(inizio) + 1)) AS n FROM {ends} WHERE abbandonata = 0 AND inizio IS NOT NULL AND substr(fine, 1, 4) = ?"), &y)?[0]["n"].clone();
    Ok(json!({
        "anno": year,
        "ritmo": pace,
        "storia": catalog::rows(c, &format!("SELECT substr(quando, 1, 7) AS mese, sum(abbandonata = 0) AS finiti, sum(abbandonata = 1) AS lasciati FROM {ends} WHERE quando IS NOT NULL GROUP BY 1 ORDER BY 1"), &[])?,
        // a week is of the year of its days: the first and the last may be short
        "settimane": catalog::rows(c, &format!("SELECT (strftime('%j', s.giorno) + (strftime('%w', substr(s.giorno, 1, 4) || '-01-01') + 6) % 7 - 1) / 7 + 1 AS n, min(s.giorno) AS dal, coalesce(sum(s.pagine), 0) AS pagine, coalesce(sum(s.minuti), 0) AS minuti FROM {sat} WHERE substr(s.giorno, 1, 4) = ? GROUP BY 1 ORDER BY 1"), &y)?,
        "autori": over("a.id AS id, coalesce(nullif(a.pseudonimo, ''), a.nome) AS nome", "JOIN libri_autori j ON j.libro_id = e.libro_id AND j.ruolo = 'principale' JOIN autori a ON a.id = j.autore_id")?,
        "generi": over("t.root AS id, t.nome AS nome", "JOIN libri b ON b.id = e.libro_id JOIN (WITH RECURSIVE t(id, root, nome) AS (SELECT id, id, nome FROM generi WHERE parent_id IS NULL UNION ALL SELECT g.id, t.root, t.nome FROM generi g JOIN t ON g.parent_id = t.id) SELECT * FROM t) t ON t.id = b.genere_id")?,
    }))
}
