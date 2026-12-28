//! The history of an item: each field that was changed, how it was before and after, where the change came from, and the way back.
//! Whoever changes an item wraps the change in `around`: the item is looked at before and after, and what differs is written.
use crate::{catalog::{self, rows}, exchange, fields, readers, services, tags, text, Error, Req, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::{cell::RefCell, collections::BTreeMap, path::Path};

/// How many rows an item keeps: the oldest go when new ones are written.
const KEPT: i64 = 300;
/// What is told, in the order it is shown in. What is worked out (`cerca`, the orders, the days of the row), what is counted (copies, the place in
/// the row) and what is of each person (`readers::OWN`: the diary tells that) is not here.
const TOLD: [&str; 52] = ["titolo", "sottotitolo", "autori", "editori", "anno_pubblicazione", "luogo_pubblicazione", "edizione", "collana", "numero_serie", "altre_collane", "genere", "lingua", "original_languages",
    "numero_pagine", "formato", "tipo_media", "isbn13", "isbn10", "ean", "issn", "classificazione_dewey", "descrizione", "parole_chiave", "tag", "copertina", "posizione", "durata_minuti", "interpreti", "tracce", "numero_catalogo",
    "paese", "sottotitoli", "classificazione_eta", "codice_regione", "piattaforma", "giocatori", "personaggi", "arco", "dimensioni", "peso", "prezzo", "value", "data_acquisizione", "from_where", "tipo_acquisizione", "condition_lt",
    "proprietario", "firmata", "dedica", "non_prestare", "non_pubblicare", "da_ricontrollare"];
/// Yes or no: «no» and nothing written are the same.
const YES_NO: [&str; 4] = ["firmata", "non_prestare", "non_pubblicare", "da_ricontrollare"];
/// What a save may carry without touching anything that is told.
const QUIET: [&str; 7] = ["copie_totali", "posizione_progressiva", "is_desiderata", "copertina_url", "copertina_scritta", "collana_volumi", "fonti"];
/// Between a genre and the one inside it.
const IN: &str = " › ";

struct Open { source: String, group: Option<i64>, watched: Vec<i64> }
thread_local!(static NOW: RefCell<Option<Open>> = const { RefCell::new(None) });

/// One operation: all that changes while it is open is told together, under one number and one source. Opened inside another, it is that other one.
pub struct Op(bool);
impl Op {
    pub fn new(source: &str) -> Op {
        NOW.with(|n| {
            let mut n = n.borrow_mut();
            let first = n.is_none();
            if first { *n = Some(Open { source: source.into(), group: None, watched: vec![] }); }
            Op(first)
        })
    }
}
impl Drop for Op {
    fn drop(&mut self) { if self.0 { NOW.with(|n| *n.borrow_mut() = None); } }
}
/// Says where the changes of the operation that is going on come from.
pub fn from(source: &str) { NOW.with(|n| if let Some(o) = n.borrow_mut().as_mut() { o.source = source.into(); }) }
/// They come from these catalogues. Their names are written by others: a few short words each, and not many of them.
pub fn found<'a>(names: impl IntoIterator<Item = &'a str>) {
    let mut all: Vec<String> = vec![];
    for n in names.into_iter().map(|n| text::collapse(n).chars().take(60).collect::<String>()) { if !n.is_empty() && !all.contains(&n) && all.len() < 6 { all.push(n); } }
    if !all.is_empty() { from(&format!("catalogo:{}", all.join(", "))); }
}
/// The number of the operation that is going on, when something it wrote is still there: what a preview took back is not.
pub fn written(c: &Connection) -> Option<i64> {
    let g = NOW.with(|n| n.borrow().as_ref().and_then(|o| o.group))?;
    c.query_row("SELECT EXISTS (SELECT 1 FROM main.storia WHERE gruppo = ?)", [g], |r| r.get::<_, bool>(0)).ok().filter(|x| *x).map(|_| g)
}
/// Whether a save with these fields can change what is told: a page turned and a vote given cost nothing more.
pub fn tells(input: &Value) -> bool {
    input.as_object().is_some_and(|o| o.keys().any(|k| !QUIET.contains(&k.as_str()) && !readers::OWN.iter().any(|(own, _)| own == k)))
}

type Seen = BTreeMap<String, String>;
fn word(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => String::new() } }
/// Where a field stands among the others: those of the form, the details, the numbers on other sites, the fields made at home.
fn place(k: &str) -> usize {
    let detail = |d: &str| catalog::DETAILS.iter().position(|x| *x == d).unwrap_or(catalog::DETAILS.len());
    TOLD.iter().position(|x| *x == k).unwrap_or_else(|| TOLD.len() + match k.split_once(['.', ':']) { Some(("extra", d)) => detail(d), Some(("identificatori", _)) => 1000, _ => 2000 })
}

/// An item as the history tells it: every field that has something in it, in words. What refers to something else is told by its name, as it
/// will still be read when that number is of another row or of none; of a list, a line for each, with a tab before the role or the number.
fn seen(c: &Connection, id: i64) -> Res<Seen> {
    let b = catalog::get_any(c, id)?;
    if !b["deleted_at"].is_null() { return Err(Error::new(404, "Libro non trovato.")); }
    let (mut s, n) = (Seen::new(), [Sql::Integer(id)]);
    let mut put = |k: String, v: String| if !v.is_empty() { s.insert(k, v); };
    for k in TOLD { put(k.into(), if YES_NO.contains(&k) { if b[k] == 1 { "1".into() } else { String::new() } } else { word(&b[k]) }); }
    let lines = |all: &[Value], more: &str| all.iter().map(|x| match x[more].as_str() { Some(m) if m != "principale" => format!("{}\t{m}", word(&x["nome"])), _ => word(&x["nome"]) }).collect::<Vec<_>>().join("\n");
    for k in ["autori", "editori"] { put(k.into(), lines(b[k].as_array().map_or(&[], |a| a.as_slice()), "ruolo")); }
    put("altre_collane".into(), lines(&rows(c, "SELECT s.nome, j.numero_serie FROM libri_collane j JOIN collane s ON s.id = j.collana_id WHERE j.libro_id = ? ORDER BY in_ordine(s.nome), s.id", &n)?, "numero_serie"));
    put("tag".into(), lines(&tags::of(c, id)?, ""));
    if let Some(g) = b["genere_id"].as_i64() {
        let way = rows(c, "WITH RECURSIVE t(nome, parent_id, n) AS (SELECT nome, parent_id, 0 FROM generi WHERE id = ?1 UNION ALL SELECT g.nome, g.parent_id, n + 1 FROM generi g JOIN t ON g.id = t.parent_id WHERE n < 20) SELECT nome FROM t ORDER BY n DESC", &[Sql::Integer(g)])?;
        put("genere".into(), way.iter().map(|x| word(&x["nome"])).collect::<Vec<_>>().join(IN));
    }
    for k in catalog::DETAILS { put(format!("extra.{k}"), word(&b["extra"][k])); }
    for (k, v) in services::numbers(c, id)?.as_object().into_iter().flatten() { put(format!("identificatori.{k}"), word(v)); }
    for f in rows(c, "SELECT f.nome, v.valore FROM campi_valori v JOIN campi f ON f.id = v.campo_id WHERE v.libro_id = ?", &n)? { put(format!("campo:{}", word(&f["nome"])), word(&f["valore"])); }
    Ok(s)
}

/// Writes what differs between an item as it was and as it is, as rows of the operation that is going on.
fn note(c: &Connection, book: i64, before: &Seen, after: &Seen) -> Res<()> {
    let mut changed: Vec<&String> = before.keys().chain(after.keys()).filter(|k| before.get(*k) != after.get(*k)).collect();
    changed.sort_by(|a, b| (place(a), a).cmp(&(place(b), b)));
    changed.dedup();
    if changed.is_empty() { return Ok(()); }
    let (group, source) = NOW.with(|n| -> Res<(i64, String)> {
        let mut n = n.borrow_mut();
        let o = n.get_or_insert_with(|| Open { source: "mano".into(), group: None, watched: vec![] });
        // the moment it began: no other operation has it, here or in a library this one is joined to one day
        if o.group.is_none() { o.group = Some(c.query_row("SELECT max(?, coalesce(max(gruppo), 0) + 1) FROM main.storia", [chrono::Utc::now().timestamp_micros()], |r| r.get(0))?); }
        Ok((o.group.unwrap_or(0), o.source.clone()))
    })?;
    let mut st = c.prepare_cached("INSERT INTO main.storia (libro_id, gruppo, campo, prima, dopo, fonte, lettore_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, (SELECT id FROM main.lettori WHERE id = ?7))")?;
    for k in changed { st.execute(params![book, group, k, before.get(k), after.get(k), source, readers::id()])?; }
    c.execute("DELETE FROM main.storia WHERE libro_id = ?1 AND id <= (SELECT id FROM main.storia WHERE libro_id = ?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)", params![book, KEPT])?;
    Ok(())
}

struct Watched(i64);
impl Drop for Watched {
    fn drop(&mut self) { NOW.with(|n| if let Some(o) = n.borrow_mut().as_mut() { o.watched.retain(|b| *b != self.0); }) }
}
/// Runs a change of an item and writes down what it changed. Inside another look at the same item it only runs the change: the outer one sees it all.
/// An item that is not there, or is kept from who asks, is the business of the change. The caller owns the transaction.
pub fn around<T>(c: &Connection, book: i64, change: impl FnOnce() -> Res<T>) -> Res<T> {
    let _op = Op::new("mano");
    let first = NOW.with(|n| n.borrow_mut().as_mut().is_some_and(|o| !o.watched.contains(&book) && { o.watched.push(book); true }));
    if !first { return change(); }
    let _watched = Watched(book);
    let before = match seen(c, book) { Ok(s) => s, Err(e) if e.status == 404 => return change(), Err(e) => return Err(e) };
    let v = change()?;
    match seen(c, book) { Ok(after) => note(c, book, &before, &after)?, Err(e) if e.status == 404 => {}, Err(e) => return Err(e) }
    Ok(v)
}

/// The history of an item, the newest operation first. A field that is no longer as a row left it says how it is now.
pub fn list(c: &Connection, book: i64, r: &Req) -> Res<Value> {
    let now = seen(c, book)?;
    let (page, per) = (r.q("page").parse::<i64>().unwrap_or(1).clamp(1, 1_000_000), r.q("per").parse::<i64>().unwrap_or(20).clamp(1, 100));
    let total: i64 = c.query_row("SELECT count(DISTINCT gruppo) FROM storia WHERE libro_id = ?", [book], |r| r.get(0))?;
    let mut items = vec![];
    for g in rows(c, "SELECT gruppo FROM storia WHERE libro_id = ? GROUP BY gruppo ORDER BY max(id) DESC LIMIT ? OFFSET ?", &[book, per, (page - 1) * per].map(Sql::Integer))? {
        let all = rows(c, "SELECT s.id, s.campo, s.prima, s.dopo, s.fonte, s.quando, (SELECT nome FROM lettori WHERE id = s.lettore_id) AS lettore FROM storia s WHERE s.libro_id = ? AND s.gruppo = ? ORDER BY s.id", &[Sql::Integer(book), Sql::Integer(g["gruppo"].as_i64().unwrap_or(0))])?;
        let fields: Vec<Value> = all.iter().map(|x| {
            let (mut f, is) = (json!({ "id": x["id"], "campo": x["campo"], "prima": x["prima"], "dopo": x["dopo"] }), now.get(x["campo"].as_str().unwrap_or("")));
            if is.map(String::as_str) != x["dopo"].as_str() { f["ora"] = json!(is); }
            f
        }).collect();
        items.push(json!({ "gruppo": g["gruppo"], "quando": all[0]["quando"], "fonte": all[0]["fonte"], "lettore": all[0]["lettore"], "campi": fields }));
    }
    Ok(json!({ "total": total, "page": page, "per": per, "items": items }))
}

/// What a save must be told for a field to be again as a row says it was. What it named and is no longer there is not made again.
fn back(c: &Connection, set: &mut Map<String, Value>, k: &str, to: Option<&str>) -> Res<()> {
    let gone = || Error::new(410, "Quello che c’era prima non esiste più.").with(json!({ "campo": k }));
    let lines = |one: &dyn Fn(&str, Option<&str>) -> Value| json!(to.unwrap_or("").lines().map(|l| match l.split_once('\t') { Some((n, m)) => one(n, Some(m)), None => one(l, None) }).collect::<Vec<_>>());
    let mut inside = |of: &str, key: String| { set.entry(of).or_insert(json!({}))[key] = json!(to.unwrap_or("")); };
    match k.split_once(['.', ':']) {
        Some(("extra", d)) => inside("extra", d.into()),
        Some(("identificatori", site)) => inside("identificatori", site.into()),
        Some(("campo", name)) => inside("campi", fields::called(c, name)?.ok_or_else(gone)?.to_string()),
        _ => {
            let v = match k {
                "autori" => lines(&|n, role| json!({ "nome": n, "ruolo": role.unwrap_or("principale") })),
                "altre_collane" => lines(&|n, number| json!({ "nome": n, "numero_serie": number })),
                "editori" | "tag" => lines(&|n, _| json!(n)),
                "genere" => {
                    let mut at: Option<i64> = None;
                    for n in to.unwrap_or("").split(IN).filter(|n| !n.is_empty()) { at = Some(c.query_row("SELECT id FROM generi WHERE parent_id IS ? AND nome = ? ORDER BY id LIMIT 1", params![at, n], |r| r.get(0)).optional()?.ok_or_else(gone)?); }
                    json!(at)
                }
                "posizione" => json!(to.map(|p| c.query_row("SELECT id FROM posizioni WHERE percorso = ? ORDER BY id LIMIT 1", [p], |r| r.get::<_, i64>(0)).optional()?.ok_or_else(gone)).transpose()?),
                _ if TOLD.contains(&k) => json!(to),
                _ => return Err(gone()),
            };
            set.insert(match k { "genere" => "genere_id", "posizione" => "posizione_id", k => k }.into(), v);
        }
    }
    Ok(())
}

/// Puts back what the rows chosen changed, each field as it was before the first of them: all of it or nothing, the caller owns the transaction.
/// `which` is a row (`id`) or an operation (`gruppo`), of one item or of all those it touched. A field that is no longer as the last row left it
/// stops everything, unless `anyway`. Gives how many fields went back and the pictures left without an item, to be kept a while for who thinks again.
pub fn restore(c: &Connection, dir: &Path, book: Option<i64>, which: (&str, i64), anyway: bool) -> Res<(i64, Vec<String>)> {
    let all = rows(c, &format!("SELECT id, libro_id, campo, prima, dopo FROM storia WHERE {} = ?1 AND (?2 IS NULL OR libro_id = ?2) ORDER BY id", if which.0 == "id" { "id" } else { "gruppo" }), &[Sql::Integer(which.1), book.map_or(Sql::Null, Sql::Integer)])?;
    if all.is_empty() { return Err(Error::new(404, "Elemento non trovato.")); }
    from("ripristino");
    let mut of: BTreeMap<i64, Vec<&Value>> = BTreeMap::new();
    for r in &all { of.entry(r["libro_id"].as_i64().unwrap_or(0)).or_default().push(r); }
    let (mut changed, mut plans, mut done, mut spare) = (vec![], vec![], 0, vec![]);
    for (book, all) in of {
        let now = seen(c, book)?;
        // of each field the first row says how it was, the last how it was left
        let mut each: Vec<(&str, &Value, &Value)> = vec![];
        for r in all {
            let k = r["campo"].as_str().unwrap_or("");
            match each.iter_mut().find(|f| f.0 == k) { Some(f) => f.2 = r, None => each.push((k, r, r)) }
        }
        let (mut set, mut cover) = (Map::new(), None);
        for (k, first, last) in each {
            let (to, left, is) = (first["prima"].as_str(), last["dopo"].as_str(), now.get(k).map(String::as_str));
            if is == to { continue; }
            if is != left && !anyway { changed.push(json!({ "id": first["id"], "libro_id": book, "campo": k, "ora": is })); continue; }
            done += 1;
            if k == "copertina" { cover = Some(to.map(String::from)); } else { back(c, &mut set, k, to)?; }
        }
        plans.push((book, set, cover, now.get("copertina").cloned()));
    }
    if !changed.is_empty() {
        changed.truncate(50);
        return Err(Error::new(409, "Questo dato è stato cambiato di nuovo.").with(json!({ "cambiati": changed })));
    }
    for (book, set, cover, had) in plans {
        if set.is_empty() && cover.is_none() { continue; }
        around(c, book, || {
            if let Some(to) = &cover {
                // a picture comes back while its file is there: only one of this item, as `cover/restore` wants it
                if to.as_ref().is_some_and(|n| !(n.starts_with(&format!("{book}-")) && exchange::safe_name(n) && dir.join("copertine").join(n).is_file())) { return Err(Error::new(410, "La copertina non c'è più.")); }
                c.execute("UPDATE main.libri SET copertina = ?, updated_at = datetime('now') WHERE id = ?", params![to, book])?;
                spare.extend(had);
            }
            if !set.is_empty() { catalog::save(c, Some(book), &Value::Object(set))?; }
            Ok(())
        })?;
    }
    Ok((done, spare))
}
