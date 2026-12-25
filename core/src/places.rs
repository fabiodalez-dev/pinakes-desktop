//! Where things stand: a tree of places, to any depth. Room, bookcase and shelf, as the spreadsheets know them,
//! are written again from the tree each time it changes.
use crate::{catalog::{entity_get, rows}, text, Error, Res};
use rusqlite::{params, types::Value as Sql, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashMap;

/// House, room, bookcase, shelf, box.
pub const KINDS: [&str; 5] = ["casa", "stanza", "scaffale", "mensola", "scatola"];
/// No house is deeper: the limit is for files made to do harm.
const DEEP: i64 = 12;
/// Between two places that fall in the same column: a house and a room, a shelf and the box on it.
const IN: &str = " › ";
const COLUMNS: [&str; 3] = ["stanza", "scaffale", "mensola"];

fn bad(m: &str, field: &str) -> Error { Error::new(422, m).with(json!({ "field": field })) }
fn twin() -> Error { Error::new(409, "Esiste già un elemento con questo nome.") }

/// Which of the three columns a kind of place is written in.
fn column(kind: &str) -> usize { match kind { "casa" | "stanza" => 0, "scaffale" => 1, _ => 2 } }

type Way = (String, [String; 3]);
fn step((way, cols): &Way, kind: &str, name: &str) -> Way {
    let join = |a: &str, sep: &str| if a.is_empty() { name.to_string() } else { format!("{a}{sep}{name}") };
    let mut c = cols.clone();
    c[column(kind)] = join(&cols[column(kind)], IN);
    (join(way, " · "), c)
}

/// Writes again the way to a place and to all that stands inside it.
pub fn down(c: &Connection, id: i64) -> Res<()> {
    let above = c.query_row("SELECT p.percorso, p.stanza, p.scaffale, p.mensola FROM posizioni x JOIN posizioni p ON p.id = x.parent_id WHERE x.id = ?", [id], |r| Ok((r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?]))).optional()?;
    let mut left: Vec<(i64, Way)> = vec![(id, above.unwrap_or_default())];
    while let Some((id, above)) = left.pop() {
        let (kind, name): (String, String) = c.query_row("SELECT tipo, nome FROM posizioni WHERE id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let way = step(&above, &kind, &name);
        let [a, b, d] = &way.1;
        c.execute("UPDATE main.posizioni SET percorso = ?, stanza = ?, scaffale = ?, mensola = ? WHERE id = ?", params![way.0, a, b, d, id])?;
        for k in c.prepare_cached("SELECT id FROM posizioni WHERE parent_id = ?")?.query_map([id], |r| r.get(0))? { left.push((k?, way.clone())); }
    }
    Ok(())
}

/// A file made by others: no ring, no bottomless well, and the ways are the ones the tree says.
pub fn mend(c: &Connection) -> Res<()> {
    let lost = format!("id NOT IN (WITH RECURSIVE t(id, n) AS (SELECT id, 1 FROM posizioni WHERE parent_id IS NULL UNION ALL SELECT g.id, n + 1 FROM posizioni g JOIN t ON g.parent_id = t.id WHERE n < {DEEP}) SELECT id FROM t)");
    c.execute_batch(&format!("UPDATE OR IGNORE main.posizioni SET parent_id = NULL WHERE {lost}; DELETE FROM main.posizioni WHERE {lost};"))?;
    let tops: Vec<i64> = c.prepare("SELECT id FROM posizioni WHERE parent_id IS NULL")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    tops.into_iter().try_for_each(|i| down(c, i))
}

/// The three names of version 5 become a place each. A shelf keeps its number, so that what stands on it stays there;
/// rooms, and bookcases known only by their shelves, take new ones.
pub fn convert(c: &Connection) -> Res<()> {
    let old = rows(c, "SELECT * FROM prima_posizioni ORDER BY ordine, id", &[])?;
    let mut next = old.iter().filter_map(|p| p["id"].as_i64()).max().unwrap_or(0);
    let s = |p: &Value, k: &str| p[k].as_str().unwrap_or("").to_string();
    // the first one that stands in a room, in the order of before, says where the room comes
    let (mut rooms, mut cases): (HashMap<String, i64>, HashMap<(String, String), i64>) = Default::default();
    let mut put = |id: i64, up: Option<i64>, kind: &str, name: &str, genre: Option<i64>, n: i64| -> Res<i64> {
        let id = if id > 0 { id } else { next += 1; next };
        c.execute("INSERT INTO main.posizioni (id, parent_id, tipo, nome, genere_id, ordine) VALUES (?,?,?,?,?,?)", params![id, up, kind, name, genre, n])?;
        Ok(id)
    };
    for p in &old {
        let (room, case) = (s(p, "stanza"), s(p, "scaffale"));
        if !text::trim(&room).is_empty() && !rooms.contains_key(&room) { let id = put(0, None, "stanza", &room, None, p["ordine"].as_i64().unwrap_or(0))?; rooms.insert(room.clone(), id); }
        let key = (room.clone(), case.clone());
        if let std::collections::hash_map::Entry::Vacant(e) = cases.entry(key) {
            let own = old.iter().find(|x| s(x, "stanza") == room && s(x, "scaffale") == case && text::trim(&s(x, "mensola")).is_empty());
            let id = put(own.and_then(|o| o["id"].as_i64()).unwrap_or(0), rooms.get(&room).copied(), "scaffale", &case, own.and_then(|o| o["genere_id"].as_i64()), own.unwrap_or(p)["ordine"].as_i64().unwrap_or(0))?;
            e.insert(id);
        }
    }
    for p in old.iter().filter(|p| !text::trim(&s(p, "mensola")).is_empty()) {
        put(p["id"].as_i64().unwrap_or(0), cases.get(&(s(p, "stanza"), s(p, "scaffale"))).copied(), "mensola", &s(p, "mensola"), p["genere_id"].as_i64(), p["ordine"].as_i64().unwrap_or(0))?;
    }
    mend(c)
}

/// Every place, each one followed by what stands inside it.
pub fn order(c: &Connection) -> Res<Vec<i64>> {
    let mut inside: HashMap<i64, Vec<i64>> = HashMap::new();
    for p in rows(c, "SELECT id, coalesce(parent_id, 0) AS su FROM posizioni ORDER BY ordine, in_ordine(nome), id", &[])? { inside.entry(p["su"].as_i64().unwrap_or(0)).or_default().push(p["id"].as_i64().unwrap_or(0)); }
    let (mut out, mut left) = (vec![], vec![0]);
    while let Some(i) = left.pop() {
        if i > 0 { out.push(i); }
        left.extend(inside.remove(&i).into_iter().flatten().rev());
    }
    Ok(out)
}

fn within(c: &Connection, top: i64, x: i64) -> Res<bool> {
    Ok(c.query_row("WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT g.id FROM posizioni g JOIN t ON g.parent_id = t.id) SELECT EXISTS (SELECT 1 FROM t WHERE id = ?2)", [top, x], |r| r.get(0))?)
}
fn height(c: &Connection, id: i64) -> Res<i64> {
    Ok(c.query_row("WITH RECURSIVE t(id, n) AS (SELECT ?, 1 UNION ALL SELECT g.id, n + 1 FROM posizioni g JOIN t ON g.parent_id = t.id WHERE n < 50) SELECT max(n) FROM t", [id], |r| r.get(0))?)
}
fn depth(c: &Connection, id: i64) -> Res<i64> {
    Ok(c.query_row("WITH RECURSIVE t(id, n) AS (SELECT ?, 1 UNION ALL SELECT g.parent_id, n + 1 FROM posizioni g JOIN t ON g.id = t.id WHERE g.parent_id IS NOT NULL AND n < 50) SELECT max(n) FROM t", [id], |r| r.get(0))?)
}
/// `what`: how many levels are going inside `up`.
fn fits(c: &Connection, up: Option<i64>, what: i64) -> Res<()> {
    if up.map(|p| depth(c, p)).transpose()?.unwrap_or(0) + what > DEEP { return Err(bad("Troppi posti uno dentro l’altro: al massimo dodici.", "parent_id")); }
    Ok(())
}
fn clash<T>(r: rusqlite::Result<T>) -> Res<T> {
    match r { Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => Err(twin()), r => Ok(r?) }
}
fn add(c: &Connection, up: Option<i64>, kind: &str, name: &str) -> Res<i64> {
    fits(c, up, 1)?;
    clash(c.execute("INSERT INTO main.posizioni (parent_id, tipo, nome) VALUES (?, ?, ?)", params![up, kind, name]))?;
    let id = c.last_insert_rowid();
    down(c, id)?;
    Ok(id)
}

/// The place a row of a spreadsheet names, if it is here.
fn known(c: &Connection, n: &[String; 3]) -> Res<Option<i64>> {
    if let Some(i) = c.prepare_cached("SELECT id FROM posizioni WHERE stanza = ? AND scaffale = ? AND mensola = ? ORDER BY id LIMIT 1")?.query_row([&n[0], &n[1], &n[2]], |r| r.get(0)).optional()? { return Ok(Some(i)); }
    let low = n.each_ref().map(|s| s.to_lowercase());
    let mut st = c.prepare_cached("SELECT id, stanza, scaffale, mensola FROM posizioni ORDER BY id")?;
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, [r.get::<_, String>(1)?, r.get(2)?, r.get(3)?])))? { let (i, x) = r?; if x.each_ref().map(|s| s.to_lowercase()) == low { return Ok(Some(i)); } }
    Ok(None)
}
/// The place with this room, bookcase and shelf; what is missing of the way to it is made.
pub fn find(c: &Connection, names: &[String; 3]) -> Res<Option<i64>> {
    let (mut at, mut so_far) = (None, <[String; 3]>::default());
    if let Some(i) = known(c, names)? { return Ok(Some(i)).map(|x| x.filter(|_| names.iter().any(|n| !n.is_empty()))); }
    for (k, n) in names.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
        so_far[k] = n.clone();
        if let Some(i) = known(c, &so_far)? { at = Some(i); continue; }
        let parts: Vec<&str> = n.split(IN).map(text::trim).filter(|s| !s.is_empty()).collect();
        for (i, one) in parts.iter().enumerate() {
            let kind = match k { 0 if i + 1 < parts.len() => "casa", 0 => "stanza", 1 => "scaffale", _ if i == 0 => "mensola", _ => "scatola" };
            let there = c.query_row("SELECT id FROM posizioni WHERE parent_id IS ? AND nome = ? ORDER BY tipo <> ?, id LIMIT 1", params![at, one, kind], |r| r.get(0)).optional()?;
            // the same name in another column is another place
            let there = match there { Some(i) if column(entity_get(c, "shelves", i)?["tipo"].as_str().unwrap_or("")) == k => Some(i), _ => None };
            at = Some(match there { Some(i) => i, None => add(c, at, kind, one)? });
        }
    }
    Ok(at)
}

/// Saves a place, told either by name, kind and what it stands in, or by room, bookcase and shelf.
pub fn save(c: &Connection, id: Option<i64>, b: &Value) -> Res<i64> {
    let old = id.map(|i| entity_get(c, "shelves", i)).transpose()?;
    let n = |k: &str| b[k].as_i64().or_else(|| b[k].as_str().and_then(|s| s.trim().parse().ok()));
    let id = if COLUMNS.iter().any(|k| b.get(*k).is_some()) || (old.is_none() && b.get("nome").is_none()) { by_columns(c, old.as_ref(), b)? } else { by_name(c, old.as_ref(), b, n("parent_id"))? };
    for k in ["genere_id", "ordine"] {
        if b.get(k).is_some() { c.execute(&format!("UPDATE main.posizioni SET {k} = coalesce(?, CASE '{k}' WHEN 'ordine' THEN 0 END) WHERE id = ?"), params![n(k), id])?; }
    }
    Ok(id)
}

fn by_name(c: &Connection, old: Option<&Value>, b: &Value, up: Option<i64>) -> Res<i64> {
    let s = |k: &str| match b.get(k) { Some(v) => text::collapse(v.as_str().unwrap_or("")), None => old.and_then(|o| o[k].as_str()).unwrap_or("").to_string() };
    let (name, kind) = (s("nome"), s("tipo"));
    if name.is_empty() { return Err(bad("Il nome è obbligatorio.", "nome")); }
    let kind = if kind.is_empty() { "scaffale" } else { KINDS.into_iter().find(|k| *k == kind).ok_or_else(|| bad("Valore non valido.", "tipo"))? };
    let up = if b.get("parent_id").is_some() { up } else { old.and_then(|o| o["parent_id"].as_i64()) };
    let own = old.and_then(|o| o["id"].as_i64());
    if let Some(p) = up {
        entity_get(c, "shelves", p).map_err(|_| bad("Elemento non trovato.", "parent_id"))?;
        if let Some(i) = own { if within(c, i, p)? { return Err(bad("Un posto non può stare dentro sé stesso.", "parent_id")); } }
    }
    let Some(i) = own else { return add(c, up, kind, &name) };
    fits(c, up, height(c, i)?)?;
    clash(c.execute("UPDATE main.posizioni SET parent_id = ?, tipo = ?, nome = ? WHERE id = ?", params![up, kind, name, i]))?;
    down(c, i)?;
    Ok(i)
}

fn by_columns(c: &Connection, old: Option<&Value>, b: &Value) -> Res<i64> {
    let mut n = COLUMNS.map(|k| match b.get(k) { Some(v) => text::collapse(v.as_str().unwrap_or("")), None => old.and_then(|o| o[k].as_str()).unwrap_or("").to_string() });
    if n[1].is_empty() { return Err(bad("Il nome è obbligatorio.", "scaffale")); }
    let Some(o) = old else {
        if c.query_row("SELECT EXISTS (SELECT 1 FROM posizioni WHERE stanza = ? AND scaffale = ? AND mensola = ?)", [&n[0], &n[1], &n[2]], |r| r.get(0))? { return Err(twin()); }
        return find(c, &n)?.ok_or_else(twin);
    };
    let id = o["id"].as_i64().unwrap_or(0);
    if COLUMNS.iter().zip(&n).all(|(k, v)| o[*k] == *v) { return Ok(id); }
    if !["scaffale", "mensola"].iter().any(|k| o["tipo"] == *k) { return Err(bad("Questo posto si cambia dal suo nome.", "nome")); }
    // its last name is its own; what comes before is the way to it
    let k = if n[2].is_empty() { 1 } else { 2 };
    let own = std::mem::take(&mut n[k]);
    let up = o["parent_id"].as_i64();
    // out of the way while the new way is looked for, or it would be found as its own bookcase
    c.execute("UPDATE main.posizioni SET nome = char(31) || id, percorso = '', stanza = char(31), scaffale = char(31) || id, mensola = char(31) WHERE id = ?", [id])?;
    let to = find(c, &n)?;
    if let Some(t) = to { if within(c, id, t)? { return Err(bad("Un posto non può stare dentro sé stesso.", "stanza")); } }
    // a bookcase that becomes one of its own shelves leaves the others to the new one
    if o["tipo"] == "scaffale" && k == 2 { clash(c.execute("UPDATE main.posizioni SET parent_id = ? WHERE parent_id = ?", params![to, id]))?; }
    let bare = "NOT EXISTS (SELECT 1 FROM libri WHERE posizione_id = p.id) AND NOT EXISTS (SELECT 1 FROM copie WHERE posizione_id = p.id) AND p.genere_id IS NULL";
    // a shelf that becomes the bookcase it stood in takes the place of one that only held its name
    if k == 1 {
        if let Some(t) = c.query_row(&format!("SELECT id FROM posizioni p WHERE parent_id IS ? AND tipo = 'scaffale' AND nome = ? AND id = ? AND {bare}"), params![to, own, up], |r| r.get::<_, i64>(0)).optional()? {
            c.execute("UPDATE main.posizioni SET parent_id = ? WHERE id = ?", params![to, id])?;
            clash(c.execute("UPDATE main.posizioni SET parent_id = ? WHERE parent_id = ?", params![id, t]))?;
            c.execute("DELETE FROM main.posizioni WHERE id = ?", [t])?;
        }
    }
    fits(c, to, height(c, id)?)?;
    clash(c.execute("UPDATE main.posizioni SET parent_id = ?, tipo = ?, nome = ? WHERE id = ?", params![to, COLUMNS[k], own, id]))?;
    down(c, id)?;
    if let Some(t) = to { down(c, t)?; }
    // a room or a bookcase that was there only for this one goes with its old name
    let mut at = up;
    while let Some(p) = at {
        at = c.query_row("SELECT parent_id FROM posizioni WHERE id = ?", [p], |r| r.get(0)).optional()?.flatten();
        if c.execute(&format!("DELETE FROM main.posizioni AS p WHERE id = ? AND tipo IN ('stanza', 'scaffale') AND NOT EXISTS (SELECT 1 FROM posizioni x WHERE x.parent_id = p.id) AND {bare}"), [p])? == 0 { break; }
    }
    Ok(id)
}

/// Takes a place away: what stood inside it stands where it stood, what lay on it has no place.
pub fn delete(c: &Connection, id: i64) -> Res<()> {
    let up = entity_get(c, "shelves", id)?["parent_id"].as_i64();
    let kids: Vec<i64> = c.prepare("SELECT id FROM posizioni WHERE parent_id = ?")?.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    clash(c.execute("UPDATE main.posizioni SET parent_id = ? WHERE parent_id = ?", params![up, id])).map_err(|_| Error::new(409, "Un posto contenuto ha lo stesso nome di uno del livello superiore: rinominane uno prima di eliminare."))?;
    c.execute("DELETE FROM main.posizioni WHERE id = ?", [id])?;
    kids.into_iter().try_for_each(|k| down(c, k))
}

/// Everything in `o` goes to `keep`; places of the same kind and name become one too.
pub fn merge(c: &Connection, keep: i64, o: i64) -> Res<()> {
    if within(c, o, keep)? { return Err(Error::new(422, "Un posto non può essere unito a uno che sta al suo interno.")); }
    fits(c, Some(keep), height(c, o)? - 1)?;
    for k in rows(c, "SELECT a.id AS da, b.id AS a FROM posizioni a JOIN posizioni b ON b.nome = a.nome AND b.tipo = a.tipo AND b.parent_id = ?1 WHERE a.parent_id = ?2 AND b.id <> ?2", &[Sql::Integer(keep), Sql::Integer(o)])? { merge(c, k["a"].as_i64().unwrap_or(0), k["da"].as_i64().unwrap_or(0))?; }
    for t in ["libri", "copie", "emeroteca_testate", "emeroteca_annate", "emeroteca_fascicoli"] { c.execute(&format!("UPDATE main.{t} SET posizione_id = ? WHERE posizione_id = ?"), [keep, o])?; }
    clash(c.execute("UPDATE main.posizioni SET parent_id = ? WHERE parent_id = ?", [keep, o]))?;
    c.execute("DELETE FROM main.posizioni WHERE id = ?", [o])?;
    down(c, keep)
}
